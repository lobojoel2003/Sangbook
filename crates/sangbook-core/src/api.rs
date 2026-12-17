//! One command dispatcher for every front end.
//!
//! The desktop app forwards `invoke("call", { cmd, args })` here, and the
//! developer HTTP bridge forwards `POST /api/<cmd>`; both get the same JSON.

use crate::aamva;
use crate::audit;
use crate::compliance::{self, CheckInput, Severity};
use crate::dates::{season_for, season_label, Window};
use crate::db::keyring::KdfParams;
use crate::db::{self, NewPurchase, SmsConfig, Store};
use crate::error::{ApiError, Error, Result};
use crate::forms;
use crate::model::*;
use crate::outbox;
use crate::pdf::Document;
use crate::receipt;
use crate::reports;
use crate::rules::{RulesRegistry, StateRules};
use crate::scale::{ScaleConfig, ScaleManager};
use crate::units;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use chrono::{NaiveDate, NaiveDateTime};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, RwLock};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub data_dir: PathBuf,
    pub kdf: KdfParams,
    /// Pins the clock (developer bridge, demos and end-to-end tests only).
    pub fixed_now: Option<NaiveDateTime>,
    /// Name of the front end, shown in About.
    pub shell: String,
}

impl AppConfig {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        AppConfig { data_dir: data_dir.into(), kdf: KdfParams::default(), fixed_now: None, shell: "desktop".into() }
    }
}

/// A purchase draft checked against the dealer's state rules.
struct Evaluated {
    rules: StateRules,
    digger: Digger,
    permission: Option<Permission>,
    findings: Vec<compliance::Finding>,
    total_cents: i64,
    season: i32,
    at: NaiveDateTime,
}

pub struct App {
    config: AppConfig,
    rules: RwLock<RulesRegistry>,
    store: Mutex<Option<Store>>,
    pub scale: ScaleManager,
    last_activity: Mutex<Instant>,
    auto_lock_minutes: AtomicU32,
}

/// Commands that do not count as user activity for auto-lock.
const PASSIVE: &[&str] = &["app_info", "scale_status", "season_info", "outbox_list"];

fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T> {
    let v = args.get(key).cloned().unwrap_or(Value::Null);
    serde_json::from_value(v).map_err(|e| Error::invalid(format!("`{key}`: {e}")))
}

fn opt<T: DeserializeOwned>(args: &Value, key: &str) -> Result<Option<T>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(|e| Error::invalid(format!("`{key}`: {e}"))),
    }
}

fn to_value<T: Serialize>(v: T) -> Result<Value> {
    Ok(serde_json::to_value(v)?)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WindowStatus {
    open: bool,
    label: String,
    closes_on: Option<NaiveDate>,
    opens_on: Option<NaiveDate>,
}

fn window_status(windows: &[Window], today: NaiveDate) -> WindowStatus {
    let label = windows.iter().map(|w| w.label()).collect::<Vec<_>>().join("; ");
    match windows.iter().find(|w| w.contains(today)) {
        Some(w) => WindowStatus { open: true, label, closes_on: w.closes_on(today), opens_on: None },
        None => WindowStatus { open: false, label, closes_on: None, opens_on: windows.iter().map(|w| w.next_opening(today)).min() },
    }
}

impl App {
    pub fn new(config: AppConfig) -> Result<App> {
        std::fs::create_dir_all(&config.data_dir)?;
        let rules = RulesRegistry::with_installed(&config.data_dir.join("rules"))?;
        Ok(App {
            config,
            rules: RwLock::new(rules),
            store: Mutex::new(None),
            scale: ScaleManager::new(),
            last_activity: Mutex::new(Instant::now()),
            auto_lock_minutes: AtomicU32::new(15),
        })
    }

    pub fn config(&self) -> &AppConfig {
        &self.config
    }

    pub fn now(&self) -> NaiveDateTime {
        self.config.fixed_now.unwrap_or_else(db::now)
    }

    pub fn today(&self) -> NaiveDate {
        self.now().date()
    }

    /// Runs a command and converts failures for the UI.
    pub fn call(&self, cmd: &str, args: Value) -> std::result::Result<Value, ApiError> {
        let result = self.dispatch(cmd, &args);
        if let Err(e) = &result {
            log::debug!("{cmd} failed: {e}");
        }
        result.map_err(ApiError::from)
    }

    fn store(&self) -> Result<MutexGuard<'_, Option<Store>>> {
        let guard = self.store.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_none() {
            return Err(if db::ledger_exists(&self.config.data_dir) { Error::Locked } else { Error::NotSetUp });
        }
        Ok(guard)
    }

    fn with_store<T>(&self, f: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        let mut guard = self.store()?;
        f(guard.as_mut().expect("checked"))
    }

    fn rules_for(&self, state: &str) -> Result<StateRules> {
        Ok(self.rules.read().unwrap().require(state)?.clone())
    }

    fn dealer_rules(&self, store: &Store) -> Result<(DealerProfile, StateRules)> {
        let dealer = store.dealer()?;
        if dealer.license_state.is_empty() {
            return Err(Error::invalid("finish your dealer profile first"));
        }
        let rules = self.rules_for(&dealer.license_state)?;
        Ok((dealer, rules))
    }

    fn touch(&self, cmd: &str) -> Result<()> {
        if PASSIVE.contains(&cmd) {
            return Ok(());
        }
        let mut last = self.last_activity.lock().unwrap();
        let minutes = self.auto_lock_minutes.load(Ordering::Relaxed);
        if minutes > 0 && last.elapsed().as_secs() > minutes as u64 * 60 {
            let mut guard = self.store.lock().unwrap_or_else(|p| p.into_inner());
            if guard.is_some() && !matches!(cmd, "unlock" | "setup" | "restore_backup") {
                if let Some(s) = guard.as_ref() {
                    let _ = s.audit("ledger.auto_locked", "ledger", None, json!({ "idle_minutes": minutes }));
                }
                *guard = None;
                *last = Instant::now();
                return Err(Error::Locked);
            }
        }
        *last = Instant::now();
        Ok(())
    }

    fn after_unlock(&self, store: &Store) -> Result<()> {
        let prefs = store.preferences()?;
        self.auto_lock_minutes.store(prefs.auto_lock_minutes, Ordering::Relaxed);
        let scale = store.scale_config()?;
        if let Err(e) = self.scale.apply(scale) {
            log::warn!("scale: {e}");
        }
        Ok(())
    }

    fn season_now(&self, rules: &StateRules) -> i32 {
        season_for(self.today(), rules.season.start())
    }

    fn file_out(&self, bytes: Vec<u8>, file_name: &str, mime: &str, path: Option<String>) -> Result<Value> {
        match path.filter(|p| !p.trim().is_empty()) {
            Some(p) => {
                let pb = PathBuf::from(&p);
                if let Some(parent) = pb.parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent)?;
                    }
                }
                std::fs::write(&pb, &bytes)?;
                Ok(json!({ "path": p, "bytes": bytes.len(), "file_name": file_name, "mime": mime }))
            }
            None => Ok(json!({ "file_name": file_name, "mime": mime, "bytes": bytes.len(), "data_base64": B64.encode(&bytes) })),
        }
    }

    fn evaluate(&self, store: &Store, draft: &mut PurchaseDraft) -> Result<Evaluated> {
        let (dealer, rules) = self.dealer_rules(store)?;
        let at = draft.purchased_at.unwrap_or_else(|| self.now());
        draft.purchased_at = Some(at);
        if draft.harvest_state.trim().is_empty() {
            draft.harvest_state = rules.state.clone();
        }
        draft.harvest_state = draft.harvest_state.trim().to_ascii_uppercase();
        let season = season_for(at.date(), rules.season.start());
        if draft.harvest_year == 0 {
            draft.harvest_year = season;
        }
        let digger = store.digger(draft.digger_id).ok();
        let permission = match draft.permission_id {
            Some(id) => Some(store.permission(id)?),
            None => None,
        };
        let scale = store.scale_config()?;
        let serials_left = store.serials_left(&rules)?;
        let findings = compliance::check(&CheckInput {
            rules: &rules,
            dealer: &dealer,
            digger: digger.as_ref(),
            permission: permission.as_ref(),
            scale: &scale,
            draft,
            on: at.date(),
            today: self.today(),
            serials_left,
        });
        let total_cents = draft.price_per_lb_cents.map(|p| units::total_cents(draft.weight_mg, p)).unwrap_or(0);
        Ok(Evaluated { rules, digger: digger.unwrap_or_default(), permission, findings, total_cents, season, at })
    }

    fn dispatch(&self, cmd: &str, a: &Value) -> Result<Value> {
        self.touch(cmd)?;
        match cmd {
            // ----- app & ledger lifecycle ---------------------------------
            "app_info" => {
                let unlocked = self.store.lock().unwrap_or_else(|p| p.into_inner()).is_some();
                Ok(json!({
                    "build": crate::version::info(),
                    "shell": self.config.shell,
                    "data_dir": self.config.data_dir,
                    "ledger_exists": db::ledger_exists(&self.config.data_dir),
                    "unlocked": unlocked,
                    "now": self.now(),
                    "clock_pinned": self.config.fixed_now.is_some(),
                    "states": self.rules.read().unwrap().summaries().len(),
                    "os": std::env::consts::OS,
                    "arch": std::env::consts::ARCH,
                }))
            }
            "setup" => {
                let passphrase: String = arg(a, "passphrase")?;
                let dealer: DealerProfile = arg(a, "dealer")?;
                self.rules_for(&dealer.license_state)?;
                let mut guard = self.store.lock().unwrap_or_else(|p| p.into_inner());
                if db::ledger_exists(&self.config.data_dir) {
                    return Err(Error::AlreadySetUp);
                }
                let (store, recovery) = Store::create(&self.config.data_dir, &passphrase, self.config.kdf)?;
                let dealer = store.set_dealer(dealer)?;
                if let Some(prefs) = opt::<Preferences>(a, "preferences")? {
                    store.set_preferences(&prefs)?;
                }
                self.after_unlock(&store)?;
                *guard = Some(store);
                Ok(json!({ "recovery_key": recovery, "dealer": dealer }))
            }
            "unlock" => {
                let secret: String = arg(a, "secret")?;
                let mut guard = self.store.lock().unwrap_or_else(|p| p.into_inner());
                let (store, via) = Store::open(&self.config.data_dir, &secret)?;
                self.after_unlock(&store)?;
                *guard = Some(store);
                *self.last_activity.lock().unwrap() = Instant::now();
                Ok(json!({ "via": via }))
            }
            "lock" => {
                let mut guard = self.store.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(s) = guard.as_ref() {
                    let _ = s.audit("ledger.locked", "ledger", None, json!({}));
                }
                *guard = None;
                self.scale.disconnect();
                Ok(json!({ "locked": true }))
            }
            "restore_backup" => {
                let secret: String = arg(a, "secret")?;
                let bytes = match opt::<String>(a, "data_base64")? {
                    Some(b) => B64.decode(b).map_err(|_| Error::invalid("the backup file could not be read"))?,
                    None => std::fs::read(arg::<String>(a, "path")?)?,
                };
                let mut guard = self.store.lock().unwrap_or_else(|p| p.into_inner());
                let (store, via) = Store::restore(&self.config.data_dir, &bytes, &secret)?;
                self.after_unlock(&store)?;
                *guard = Some(store);
                Ok(json!({ "via": via }))
            }
            "change_passphrase" => {
                let current: String = arg(a, "current")?;
                let new: String = arg(a, "new")?;
                let kdf = self.config.kdf;
                self.with_store(|s| s.change_passphrase(&current, &new, kdf))?;
                Ok(json!({ "ok": true }))
            }
            "rotate_recovery_key" => {
                let current: String = arg(a, "current")?;
                let key = self.with_store(|s| s.rotate_recovery_key(&current))?;
                Ok(json!({ "recovery_key": key }))
            }
            "backup_create" => {
                let path: Option<String> = opt(a, "path")?;
                let name = format!("sangbook-{}.sangbook-backup", self.now().format("%Y%m%d-%H%M"));
                self.with_store(|s| match path {
                    Some(p) => {
                        let bytes = s.backup(std::path::Path::new(&p))?;
                        Ok(json!({ "path": p, "bytes": bytes, "file_name": name }))
                    }
                    None => {
                        let tmp = s.dir().join(".backup.tmp");
                        s.backup(&tmp)?;
                        let bytes = std::fs::read(&tmp)?;
                        let _ = std::fs::remove_file(&tmp);
                        self.file_out(bytes, &name, "application/octet-stream", None)
                    }
                })
            }

            // ----- rules ---------------------------------------------------
            "rules_list" => to_value(self.rules.read().unwrap().summaries()),
            "rules_get" => {
                let state: String = arg(a, "state")?;
                let reg = self.rules.read().unwrap();
                let r = reg.require(&state)?;
                Ok(json!({ "rules": r, "summary": reg.summary(&state) }))
            }
            "rules_import" => {
                let json_text: String = arg(a, "json")?;
                let summary = self.rules.write().unwrap().install(&json_text)?;
                if let Ok(g) = self.store() {
                    if let Some(s) = g.as_ref() {
                        s.audit("rules.installed", "rules", None, json!({ "state": summary.state, "version": summary.version }))?;
                    }
                }
                to_value(summary)
            }
            "rules_reset" => {
                let state: String = arg(a, "state")?;
                self.rules.write().unwrap().reset(&state)?;
                if let Ok(g) = self.store() {
                    if let Some(s) = g.as_ref() {
                        s.audit("rules.reset", "rules", None, json!({ "state": state }))?;
                    }
                }
                to_value(self.rules.read().unwrap().summary(&state))
            }
            "forms_list" => {
                let reg = self.rules.read().unwrap();
                Ok(Value::Array(reg.forms().values().map(|f| json!({ "id": f.id, "title": f.title, "kind": f.kind, "state": f.state, "copies": f.copies, "version": f.version })).collect()))
            }

            // ----- dealer & preferences -----------------------------------
            "dealer_get" => self.with_store(|s| to_value(s.dealer()?)),
            "dealer_update" => {
                let d: DealerProfile = arg(a, "dealer")?;
                self.rules_for(&d.license_state)?;
                self.with_store(|s| to_value(s.set_dealer(d)?))
            }
            "preferences_get" => self.with_store(|s| to_value(s.preferences()?)),
            "preferences_update" => {
                let p: Preferences = arg(a, "preferences")?;
                self.with_store(|s| s.set_preferences(&p))?;
                self.auto_lock_minutes.store(p.auto_lock_minutes, Ordering::Relaxed);
                to_value(p)
            }

            // ----- season & dashboard -------------------------------------
            "season_info" => self.with_store(|s| {
                let (_, rules) = self.dealer_rules(s)?;
                self.season_info(&rules)
            }),
            "dashboard" => self.with_store(|s| self.dashboard(s)),

            // ----- diggers --------------------------------------------------
            "id_parse" => {
                let raw: String = arg(a, "raw")?;
                let card = aamva::parse(&raw)?;
                let matched = self.with_store(|s| s.find_digger_by_document(card.issuer_state.as_deref(), card.id_number.as_deref().unwrap_or("")))?;
                Ok(json!({ "card": card, "match": matched }))
            }
            "digger_from_scan" => {
                let raw: String = arg(a, "raw")?;
                let card = aamva::parse(&raw)?;
                self.with_store(|s| {
                    let existing = s.find_digger_by_document(card.issuer_state.as_deref(), card.id_number.as_deref().unwrap_or(""))?;
                    let created = existing.is_none();
                    let mut g = existing.unwrap_or_default();
                    let title = |v: &Option<String>| v.as_deref().map(title_case).unwrap_or_default();
                    g.first_name = title(&card.first_name);
                    g.last_name = title(&card.last_name);
                    g.middle_name = card.middle_name.as_deref().map(title_case);
                    g.suffix = card.suffix.clone();
                    g.dob = card.dob.or(g.dob);
                    g.street = title(&card.street);
                    g.city = title(&card.city);
                    g.state = card.state.clone().unwrap_or_default();
                    g.zip = card.zip.clone().unwrap_or_default();
                    g.id_type = if card.document_type.as_deref() == Some("ID") { IdType::StateId } else { IdType::DriversLicense };
                    g.id_number = card.id_number.clone();
                    g.id_state = card.issuer_state.clone();
                    g.id_expires = card.expires;
                    let saved = s.upsert_digger(g)?;
                    Ok(json!({ "digger": saved, "created": created, "card": card }))
                })
            }
            "diggers_list" => {
                let search: Option<String> = opt(a, "search")?;
                self.with_store(|s| {
                    let season = match opt::<i32>(a, "season")? {
                        Some(x) => x,
                        None => self.season_now(&self.dealer_rules(s)?.1),
                    };
                    to_value(s.list_diggers(search.as_deref(), season)?)
                })
            }
            "digger_get" => {
                let id: i64 = arg(a, "id")?;
                self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let season = opt::<i32>(a, "season")?.unwrap_or_else(|| self.season_now(&rules));
                    let digger = s.digger(id)?;
                    let (purchases, _) = s.purchases(&PurchaseFilter { digger_id: Some(id), include_voided: true, limit: Some(200), ..Default::default() })?;
                    Ok(json!({
                        "digger": digger,
                        "permissions": s.permissions(id)?,
                        "totals": s.digger_season_totals(id, season)?,
                        "season": season,
                        "purchases": purchases,
                    }))
                })
            }
            "digger_save" => {
                let d: Digger = arg(a, "digger")?;
                self.with_store(|s| to_value(s.upsert_digger(d)?))
            }

            // ----- permissions ---------------------------------------------
            "permission_add" => {
                let p: Permission = arg(a, "permission")?;
                let doc = match a.get("document").filter(|v| !v.is_null()) {
                    Some(d) => {
                        let name: String = arg(d, "name")?;
                        let mime: String = arg(d, "mime")?;
                        let data: String = arg(d, "data_base64")?;
                        Some((name, mime, B64.decode(data).map_err(|_| Error::invalid("the attached file could not be read"))?))
                    }
                    None => None,
                };
                self.with_store(|s| to_value(s.add_permission(p, doc)?))
            }
            "permission_revoke" => {
                let id: i64 = arg(a, "id")?;
                let reason: String = opt(a, "reason")?.unwrap_or_default();
                self.with_store(|s| to_value(s.revoke_permission(id, &reason)?))
            }
            "permission_document" => {
                let id: i64 = arg(a, "id")?;
                let path: Option<String> = opt(a, "path")?;
                let (name, mime, bytes) = self.with_store(|s| s.permission_document(id))?;
                self.file_out(bytes, &name, &mime, path)
            }
            "permission_form_pdf" => {
                let digger_id: Option<i64> = opt(a, "digger_id")?;
                let permission_id: Option<i64> = opt(a, "permission_id")?;
                let path: Option<String> = opt(a, "path")?;
                let bytes = self.with_store(|s| {
                    let (dealer, rules) = self.dealer_rules(s)?;
                    let digger = digger_id.map(|id| s.digger(id)).transpose()?;
                    let perm = permission_id.map(|id| s.permission(id)).transpose()?;
                    let reg = self.rules.read().unwrap();
                    let layout_id = rules.records.permission_form.clone().unwrap_or_else(|| "landowner-permission".into());
                    let layout = reg.form(&layout_id).ok_or_else(|| Error::Rules(format!("no form `{layout_id}`")))?;
                    let ctx = forms::permission_context(&rules, &dealer, digger.as_ref(), perm.as_ref());
                    let mut doc = Document::new(&layout.title);
                    forms::render_into(&mut doc, layout, &ctx);
                    Ok(doc.finish())
                })?;
                self.file_out(bytes, "landowner-permission.pdf", "application/pdf", path)
            }

            // ----- purchases -------------------------------------------------
            "purchase_check" => {
                let mut draft: PurchaseDraft = arg(a, "draft")?;
                self.with_store(|s| {
                    let Evaluated { rules, digger, findings, total_cents: total, season, at, .. } = self.evaluate(s, &mut draft)?;
                    let overrides: Vec<Override> = opt(a, "overrides")?.unwrap_or_default();
                    let unresolved = compliance::unresolved(&findings, &overrides).len();
                    let totals = if digger.id > 0 { Some(s.digger_season_totals(digger.id, season)?) } else { None };
                    Ok(json!({
                        "findings": findings,
                        "unresolved": unresolved,
                        "total_cents": total,
                        "season": season,
                        "season_label": season_label(season),
                        "purchased_at": at,
                        "serial_preview": s.peek_serial(&rules, season)?,
                        "digger_totals": totals,
                        "draft": draft,
                    }))
                })
            }
            "purchase_create" => {
                let mut draft: PurchaseDraft = arg(a, "draft")?;
                let overrides: Vec<Override> = opt(a, "overrides")?.unwrap_or_default();
                self.with_store(|s| {
                    let Evaluated { rules, digger, permission: perm, findings, total_cents: total, season, at } = self.evaluate(s, &mut draft)?;
                    let blocking = compliance::unresolved(&findings, &overrides);
                    if !blocking.is_empty() {
                        return Err(Error::Blocked(format!(
                            "this purchase cannot be recorded yet: {}",
                            blocking.iter().map(|f| f.title.clone()).collect::<Vec<_>>().join("; ")
                        )));
                    }
                    let used: Vec<Override> = overrides
                        .into_iter()
                        .filter(|o| findings.iter().any(|f| f.code == o.code && f.severity == Severity::Block))
                        .map(|o| Override { code: o.code, reason: o.reason.trim().to_string() })
                        .collect();
                    let p = s.record_purchase(NewPurchase { rules: &rules, season, purchased_at: at, digger: &digger, permission: perm.as_ref(), draft: &draft, total_cents: total, findings, overrides: used })?;
                    to_value(p)
                })
            }
            "purchases_list" => {
                let f: PurchaseFilter = opt(a, "filter")?.unwrap_or_default();
                self.with_store(|s| {
                    let (items, total) = s.purchases(&f)?;
                    Ok(json!({ "items": items, "total": total }))
                })
            }
            "purchase_get" => {
                let id: i64 = arg(a, "id")?;
                self.with_store(|s| to_value(s.purchase(id)?))
            }
            "purchase_void" => {
                let id: i64 = arg(a, "id")?;
                let reason: String = arg(a, "reason")?;
                self.with_store(|s| to_value(s.void_purchase(id, &reason)?))
            }
            "purchase_form_pdf" => {
                let ids: Vec<i64> = match opt::<Vec<i64>>(a, "ids")? {
                    Some(v) => v,
                    None => vec![arg(a, "id")?],
                };
                let copies: Option<Vec<String>> = opt(a, "copies")?;
                let path: Option<String> = opt(a, "path")?;
                let (bytes, name) = self.with_store(|s| {
                    let (dealer, rules) = self.dealer_rules(s)?;
                    let reg = self.rules.read().unwrap();
                    let mut doc = Document::new("Ginseng purchase records");
                    let mut name = "purchase-records.pdf".to_string();
                    for id in &ids {
                        let p = s.purchase(*id)?;
                        let prules = if p.dealer_state == rules.state { rules.clone() } else { reg.require(&p.dealer_state)?.clone() };
                        let layout = reg.form(&prules.records.purchase_form).ok_or_else(|| Error::Rules("missing purchase form".into()))?;
                        let ctx = forms::purchase_record_context(&prules, &dealer, &p);
                        for copy in &layout.copies {
                            if copies.as_ref().is_none_or(|c| c.contains(copy)) {
                                doc.push(forms::render_page(layout, &ctx, copy));
                            }
                        }
                        if ids.len() == 1 {
                            name = format!("purchase-{}.pdf", p.serial);
                        }
                    }
                    Ok((doc.finish(), name))
                })?;
                self.file_out(bytes, &name, "application/pdf", path)
            }
            "receipt_get" => {
                let id: i64 = arg(a, "id")?;
                self.with_store(|s| {
                    let p = s.purchase(id)?;
                    let dealer = s.dealer()?;
                    let rules = self.rules_for(&p.dealer_state)?;
                    let totals = s.digger_season_totals(p.digger_id, p.season)?;
                    let prefs = s.preferences()?;
                    to_value(receipt::build(&rules, &dealer, &p, &totals, prefs.receipt_footer.as_deref()))
                })
            }
            "receipt_text" => {
                let id: i64 = arg(a, "id")?;
                let phone: String = arg(a, "phone")?;
                let to = receipt::normalize_us_phone(&phone).ok_or_else(|| Error::invalid("enter a 10-digit US mobile number"))?;
                self.with_store(|s| {
                    let p = s.purchase(id)?;
                    let dealer = s.dealer()?;
                    let rules = self.rules_for(&p.dealer_state)?;
                    let totals = s.digger_season_totals(p.digger_id, p.season)?;
                    let r = receipt::build(&rules, &dealer, &p, &totals, None);
                    let item = s.queue_message("sms", &to, &r.sms_text, Some(p.id))?;
                    let cfg = s.sms_config()?;
                    let report = if cfg.enabled { outbox::send_pending(s, &outbox::Twilio).ok() } else { None };
                    Ok(json!({ "message": s.outbox_item(item.id)?, "delivery": report, "sms_enabled": cfg.enabled }))
                })
            }
            "receipt_verify" => {
                let serial: String = arg(a, "serial")?;
                let code: String = arg(a, "code")?;
                self.with_store(|s| {
                    let p = s.purchase_by_serial(&serial)?;
                    let norm = |c: &str| c.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase();
                    Ok(match p {
                        Some(p) => {
                            let recomputed = s.verification_code(&p.serial, p.purchased_at, p.digger_id, p.condition, p.weight_mg, p.total_cents)?;
                            let valid = norm(&recomputed) == norm(&code) && norm(&p.verification_code) == norm(&code);
                            json!({ "found": true, "valid": valid, "voided": p.voided, "serial": p.serial, "date": p.purchased_at, "digger": p.digger.full_name(), "weight_mg": p.weight_mg, "condition": p.condition, "total_cents": p.total_cents })
                        }
                        None => json!({ "found": false, "valid": false }),
                    })
                })
            }
            "serial_books" => self.with_store(|s| {
                let (_, rules) = self.dealer_rules(s)?;
                Ok(json!({ "source": rules.records.serial_source, "format": rules.records.serial_format, "books": s.serial_books(&rules.state)?, "left": s.serials_left(&rules)? }))
            }),
            "serial_book_add" => {
                let first: i64 = arg(a, "first")?;
                let last: i64 = arg(a, "last")?;
                let issued_on: Option<NaiveDate> = opt(a, "issued_on")?;
                let note: Option<String> = opt(a, "note")?;
                self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    to_value(s.add_serial_book(&rules.state, first, last, issued_on, note)?)
                })
            }

            // ----- batches ---------------------------------------------------
            "batches_list" => self.with_store(|s| {
                let (_, rules) = self.dealer_rules(s)?;
                let season: Option<i32> = opt(a, "season")?;
                to_value(s.batches(season, rules.certification.drying_ratio)?)
            }),
            "batch_create" => {
                let certify_as: Condition = opt(a, "certify_as")?.unwrap_or(Condition::Dry);
                let label: Option<String> = opt(a, "label")?;
                let notes: Option<String> = opt(a, "notes")?;
                self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let season = opt::<i32>(a, "season")?.unwrap_or_else(|| self.season_now(&rules));
                    to_value(s.create_batch(&rules, season, certify_as, label, notes)?)
                })
            }
            "batch_get" => {
                let id: i64 = arg(a, "id")?;
                self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let b = s.batch(id, rules.certification.drying_ratio)?;
                    let (purchases, _) = s.purchases(&PurchaseFilter { batch_id: Some(id), limit: Some(10_000), ..Default::default() })?;
                    let (eligible, _) = s.purchases(&PurchaseFilter { season: Some(b.season), unbatched: true, limit: Some(10_000), ..Default::default() })?;
                    let eligible: Vec<Purchase> = eligible.into_iter().filter(|p| p.dealer_state == b.state).collect();
                    Ok(json!({ "batch": b, "purchases": purchases, "eligible": eligible, "drying_ratio": rules.certification.drying_ratio, "certified_by": rules.certification.certified_by, "submission": rules.certification.submission }))
                })
            }
            "batch_assign" | "batch_unassign" => {
                let id: i64 = arg(a, "id")?;
                let ids: Vec<i64> = arg(a, "purchase_ids")?;
                let n = self.with_store(|s| if cmd == "batch_assign" { s.assign_to_batch(id, &ids) } else { s.unassign_from_batch(id, &ids) })?;
                Ok(json!({ "changed": n }))
            }
            "batch_seal" => {
                let id: i64 = arg(a, "id")?;
                self.with_store(|s| s.seal_batch(id))?;
                Ok(json!({ "ok": true }))
            }
            "batch_reopen" => {
                let id: i64 = arg(a, "id")?;
                self.with_store(|s| s.reopen_batch(id))?;
                Ok(json!({ "ok": true }))
            }
            "batch_drying" => {
                let id: i64 = arg(a, "id")?;
                let mg: i64 = arg(a, "dried_weight_mg")?;
                let on: NaiveDate = opt(a, "dried_on")?.unwrap_or_else(|| self.today());
                self.with_store(|s| s.record_drying(id, mg, on))?;
                Ok(json!({ "ok": true }))
            }
            "batch_certify" => {
                let id: i64 = arg(a, "id")?;
                let cert: String = arg(a, "certificate_no")?;
                let mg: i64 = arg(a, "certified_weight_mg")?;
                let on: NaiveDate = opt(a, "certified_on")?.unwrap_or_else(|| self.today());
                let inspector: Option<String> = opt(a, "inspector")?;
                self.with_store(|s| s.certify_batch(id, &cert, on, mg, inspector))?;
                Ok(json!({ "ok": true }))
            }
            "batch_weight_receipt" => {
                let id: i64 = arg(a, "id")?;
                let no: String = arg(a, "receipt_no")?;
                let on: NaiveDate = opt(a, "on")?.unwrap_or_else(|| self.today());
                self.with_store(|s| s.weight_receipt(id, &no, on))?;
                Ok(json!({ "ok": true }))
            }
            "batch_packet_pdf" => {
                let id: i64 = arg(a, "id")?;
                let path: Option<String> = opt(a, "path")?;
                let (bytes, name) = self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let b = s.batch(id, rules.certification.drying_ratio)?;
                    let reg = self.rules.read().unwrap();
                    let bytes = reports::packet_pdf(s, &reg, &rules, &b)?;
                    s.audit("batch.packet_exported", "batch", Some(id), json!({ "format": "pdf" }))?;
                    Ok((bytes, format!("certification-packet-{}.pdf", b.number)))
                })?;
                self.file_out(bytes, &name, "application/pdf", path)
            }
            "batch_packet_csv" => {
                let id: i64 = arg(a, "id")?;
                let path: Option<String> = opt(a, "path")?;
                let (text, name) = self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let b = s.batch(id, rules.certification.drying_ratio)?;
                    let (items, _) = s.purchases(&PurchaseFilter { batch_id: Some(id), limit: Some(10_000), ..Default::default() })?;
                    Ok((reports::purchases_csv(&items)?, format!("certification-packet-{}.csv", b.number)))
                })?;
                self.file_out(text.into_bytes(), &name, "text/csv", path)
            }

            // ----- sales -------------------------------------------------------
            "sales_list" => self.with_store(|s| to_value(s.sales(opt(a, "season")?)?)),
            "sale_create" => {
                let input: SaleInput = arg(a, "sale")?;
                self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let season = season_for(input.sold_on.unwrap_or_else(|| self.today()), rules.season.start());
                    to_value(s.record_sale(input, season, rules.certification.drying_ratio)?)
                })
            }

            // ----- reports -------------------------------------------------------
            "report_annual" | "report_annual_pdf" | "report_annual_csv" => {
                let path: Option<String> = opt(a, "path")?;
                let report = self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let season = opt::<i32>(a, "season")?.unwrap_or_else(|| self.season_now(&rules));
                    reports::annual_report(s, &rules, season)
                })?;
                match cmd {
                    "report_annual" => to_value(report),
                    "report_annual_pdf" => {
                        let name = format!("annual-report-{}-{}.pdf", report.state, report.season);
                        self.file_out(reports::annual_report_pdf(&report), &name, "application/pdf", path)
                    }
                    _ => {
                        let name = format!("annual-report-{}-{}.csv", report.state, report.season);
                        self.file_out(reports::annual_report_csv(&report)?.into_bytes(), &name, "text/csv", path)
                    }
                }
            }
            "ledger_csv" => {
                let path: Option<String> = opt(a, "path")?;
                let (text, name) = self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let season = opt::<i32>(a, "season")?.unwrap_or_else(|| self.season_now(&rules));
                    let items = reports::season_purchases(s, season, true)?;
                    s.audit("ledger.exported", "ledger", None, json!({ "season": season, "rows": items.len() }))?;
                    Ok((reports::purchases_csv(&items)?, format!("ledger-{}-{}.csv", rules.state, season)))
                })?;
                self.file_out(text.into_bytes(), &name, "text/csv", path)
            }
            "digger_record_pdf" => {
                let id: i64 = arg(a, "digger_id")?;
                let path: Option<String> = opt(a, "path")?;
                let (bytes, name) = self.with_store(|s| {
                    let (_, rules) = self.dealer_rules(s)?;
                    let season = opt::<i32>(a, "season")?.unwrap_or_else(|| self.season_now(&rules));
                    let g = s.digger(id)?;
                    Ok((reports::digger_record_pdf(s, &rules, &g, season)?, format!("season-record-{}-{}.pdf", g.last_name.to_lowercase(), season)))
                })?;
                self.file_out(bytes, &name, "application/pdf", path)
            }

            // ----- scale ------------------------------------------------------------
            "scale_ports" => to_value(ScaleManager::list_ports()),
            "scale_status" => to_value(self.scale.status()),
            "scale_config_get" => self.with_store(|s| to_value(s.scale_config()?)),
            "scale_config_set" => {
                let c: ScaleConfig = arg(a, "config")?;
                self.with_store(|s| s.set_scale_config(&c))?;
                self.scale.apply(c.clone())?;
                to_value(self.scale.status())
            }
            "scale_simulate" => {
                let mg: i64 = arg(a, "weight_mg")?;
                self.scale.simulate(mg)?;
                to_value(self.scale.status())
            }

            // ----- texting ------------------------------------------------------------
            "sms_config_get" => self.with_store(|s| {
                let mut c = s.sms_config()?;
                let has_token = c.auth_token.as_deref().is_some_and(|t| !t.is_empty());
                c.auth_token = None;
                Ok(json!({ "config": c, "has_token": has_token, "can_send": cfg!(feature = "net") }))
            }),
            "sms_config_set" => {
                let mut c: SmsConfig = arg(a, "config")?;
                self.with_store(|s| {
                    if c.auth_token.as_deref().is_none_or(str::is_empty) {
                        c.auth_token = s.sms_config()?.auth_token;
                    }
                    c.provider = "twilio".into();
                    s.set_sms_config(&c)?;
                    s.audit("sms.configured", "settings", None, json!({ "enabled": c.enabled }))?;
                    Ok(json!({ "ok": true }))
                })
            }
            "outbox_list" => self.with_store(|s| to_value(s.outbox(opt(a, "pending")?.unwrap_or(false))?)),
            "outbox_send" => self.with_store(|s| to_value(outbox::send_pending(s, &outbox::Twilio)?)),
            "outbox_cancel" => {
                let id: i64 = arg(a, "id")?;
                self.with_store(|s| s.cancel_message(id))?;
                Ok(json!({ "ok": true }))
            }

            // ----- audit -----------------------------------------------------------------
            "audit_verify" => self.with_store(|s| to_value(audit::verify(s.conn())?)),
            "audit_recent" => {
                let limit: i64 = opt(a, "limit")?.unwrap_or(100);
                self.with_store(|s| to_value(audit::recent(s.conn(), limit.clamp(1, 1000))?))
            }

            other => Err(Error::UnknownCommand(other.to_string())),
        }
    }

    fn season_info(&self, rules: &StateRules) -> Result<Value> {
        let today = self.today();
        let season = self.season_now(rules);
        let mut deadlines = Vec::new();
        let mut push = |label: String, md: Option<crate::dates::MonthDay>| {
            if let Some(md) = md {
                let mut d = md.in_year(today.year_ce_i32());
                if d < today {
                    d = md.in_year(today.year_ce_i32() + 1);
                }
                deadlines.push(json!({ "label": label, "date": d, "days": (d - today).num_days() }));
            }
        };
        push(rules.reporting.annual_report_name.clone().unwrap_or_else(|| "Annual report due".into()), rules.reporting.annual_report_due);
        push("Certification deadline".into(), rules.certification.deadline);
        push("Weight receipts needed after".into(), rules.certification.weight_receipt_after);
        push("Dealer license expires".into(), rules.dealer.license_expires);
        deadlines.sort_by_key(|d| d["days"].as_i64().unwrap_or(0));
        Ok(json!({
            "today": today,
            "season": season,
            "season_label": season_label(season),
            "state": rules.state,
            "state_name": rules.name,
            "rules_version": rules.version,
            "verification": rules.verification.status,
            "agency": rules.agency,
            "harvest": window_status(std::slice::from_ref(&rules.season.harvest), today),
            "green": window_status(&rules.season.green_purchase, today),
            "dry": window_status(&rules.season.dry_purchase, today),
            "deadlines": deadlines,
            "counties": rules.counties,
            "required_fields": rules.records.required_fields,
            "plant": rules.plant,
            "digger": rules.digger,
            "land": rules.land,
            "drying_ratio": rules.certification.drying_ratio,
            "serial_source": rules.records.serial_source,
            "portal": rules.reporting.portal,
        }))
    }

    fn dashboard(&self, s: &Store) -> Result<Value> {
        let (_, rules) = self.dealer_rules(s)?;
        let today = self.today();
        let season = self.season_now(&rules);
        let (today_items, _) =
            s.purchases(&PurchaseFilter { from: Some(today), to: Some(today), limit: Some(1000), ..Default::default() })?;
        let (recent, _) = s.purchases(&PurchaseFilter { season: Some(season), limit: Some(8), ..Default::default() })?;
        let sum = |items: &[Purchase], c: Condition| items.iter().filter(|p| p.condition == c).map(|p| p.weight_mg).sum::<i64>();
        let report = reports::annual_report(s, &rules, season)?;
        let batches = s.batches(Some(season), rules.certification.drying_ratio)?;
        let open_batches = batches.iter().filter(|b| matches!(b.status, BatchStatus::Open | BatchStatus::Sealed)).count();
        let (unbatched, unbatched_count) =
            s.purchases(&PurchaseFilter { season: Some(season), unbatched: true, limit: Some(10_000), ..Default::default() })?;
        let pending = s.outbox(true)?.len();
        // Weekly purchase weights for the season sparkline.
        let mut weeks: std::collections::BTreeMap<String, (i64, i64)> = std::collections::BTreeMap::new();
        for p in reports::season_purchases(s, season, false)? {
            let wk = p.purchased_at.date().format("%G-W%V").to_string();
            let e = weeks.entry(wk).or_default();
            match p.condition {
                Condition::Green => e.0 += p.weight_mg,
                Condition::Dry => e.1 += p.weight_mg,
            }
        }
        Ok(json!({
            "today": {
                "purchases": today_items.len(),
                "green_mg": sum(&today_items, Condition::Green),
                "dry_mg": sum(&today_items, Condition::Dry),
                "paid_cents": today_items.iter().map(|p| p.total_cents).sum::<i64>(),
            },
            "season": report.totals,
            "season_label": season_label(season),
            "inventory": report.inventory,
            "counties": report.counties,
            "weeks": weeks.into_iter().map(|(k, (g, d))| json!({ "week": k, "green_mg": g, "dry_mg": d })).collect::<Vec<_>>(),
            "recent": recent,
            "open_batches": open_batches,
            "unbatched": unbatched_count,
            "unbatched_green_mg": sum(&unbatched, Condition::Green),
            "unbatched_dry_mg": sum(&unbatched, Condition::Dry),
            "outbox_pending": pending,
            "serials_left": s.serials_left(&rules)?,
            "info": self.season_info(&rules)?,
        }))
    }
}

trait YearCe {
    fn year_ce_i32(&self) -> i32;
}
impl YearCe for NaiveDate {
    fn year_ce_i32(&self) -> i32 {
        chrono::Datelike::year(self)
    }
}

/// `MCINTOSH` → `McIntosh`, `O'BRIEN` → `O'Brien`, `SMITH-JONES` → `Smith-Jones`.
pub fn title_case(s: &str) -> String {
    fn word(w: &str) -> String {
        let lower = w.to_lowercase();
        let mut out = String::with_capacity(lower.len());
        let mut upper_next = true;
        for (i, c) in lower.chars().enumerate() {
            if upper_next {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
            upper_next = c == '-' || c == '\'' || (i == 1 && out == "Mc");
        }
        out
    }
    s.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCAN: &str = "@\n\u{1e}\rANSI 636046080002DL00410278ZK03190008DLDAQK12345678\nDCSDIGGER\nDACJANE\nDADMARIE\nDBD06062022\nDBB10151984\nDBA10152030\nDBC2\nDAG100 HOLLOW RD\nDAIHAZARD\nDAJKY\nDAK417010000  \nDCGUSA\r";

    fn app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::new(dir.path());
        cfg.kdf = KdfParams::fast();
        cfg.fixed_now = NaiveDateTime::parse_from_str("2026-10-14 10:30:00", "%Y-%m-%d %H:%M:%S").ok();
        (dir, App::new(cfg).unwrap())
    }

    fn ok(app: &App, cmd: &str, args: Value) -> Value {
        app.call(cmd, args).unwrap_or_else(|e| panic!("{cmd}: {e}"))
    }

    #[test]
    fn full_buying_table_flow() {
        let (_d, app) = app();
        assert_eq!(app.call("dashboard", json!({})).unwrap_err().code, "NOT_SET_UP");
        let setup = ok(
            &app,
            "setup",
            json!({ "passphrase": "buying table 2026", "dealer": { "business_name": "Laurel Fork Root Co.", "license_state": "KY", "license_no": "KY-GD-0417", "license_expires": "2027-08-31" } }),
        );
        assert!(setup["recovery_key"].as_str().unwrap().contains('-'));
        ok(&app, "serial_book_add", json!({ "first": 10451, "last": 10475 }));
        ok(&app, "scale_config_set", json!({ "config": { "mode": "simulated", "legal_for_trade": true, "ntep_cc": "13-095" } }));

        let scanned = ok(&app, "digger_from_scan", json!({ "raw": SCAN }));
        assert_eq!(scanned["created"], true);
        assert_eq!(scanned["digger"]["first_name"], "Jane");
        assert_eq!(scanned["digger"]["city"], "Hazard");
        let gid = scanned["digger"]["id"].as_i64().unwrap();
        let again = ok(&app, "digger_from_scan", json!({ "raw": SCAN }));
        assert_eq!(again["created"], false);
        assert_eq!(again["digger"]["id"].as_i64().unwrap(), gid);

        let perm = ok(
            &app,
            "permission_add",
            json!({ "permission": { "digger_id": gid, "kind": "private", "landowner_name": "Earl Combs", "county": "Perry", "state": "KY", "valid_from": "2026-09-01", "valid_to": "2026-12-31", "written": true } }),
        );
        let draft = json!({
            "digger_id": gid, "harvest_county": "Perry", "harvest_month": 10, "land_kind": "private", "permission_id": perm["id"],
            "condition": "dry", "root_type": "wild", "weight_mg": units::lb_to_mg(1.25), "weight_source": "scale", "scale_stable": true,
            "price_per_lb_cents": 60_800, "attested": true
        });
        let check = ok(&app, "purchase_check", json!({ "draft": draft }));
        assert_eq!(check["unresolved"], 0, "{}", check["findings"]);
        assert_eq!(check["serial_preview"], "10451");
        assert_eq!(check["total_cents"], 76_000);
        let p = ok(&app, "purchase_create", json!({ "draft": draft }));
        assert_eq!(p["serial"], "10451");
        assert_eq!(p["harvest_year"], 2026);

        // Blocked without attestation unless overridden with a reason.
        let mut d2 = draft.clone();
        d2["attested"] = json!(false);
        let err = app.call("purchase_create", json!({ "draft": d2 })).unwrap_err();
        assert_eq!(err.code, "BLOCKED");
        let p2 = ok(
            &app,
            "purchase_create",
            json!({ "draft": d2, "overrides": [{ "code": "ATTESTATION_MISSING", "reason": "Digger confirmed verbally, signed paper copy" }] }),
        );
        assert_eq!(p2["overrides"][0]["code"], "ATTESTATION_MISSING");

        let receipt = ok(&app, "receipt_get", json!({ "id": p["id"] }));
        assert!(receipt["qr_svg"].as_str().unwrap().starts_with("<svg"));
        assert!(receipt["sms_text"].as_str().unwrap().contains("10451"));
        let v = ok(&app, "receipt_verify", json!({ "serial": "10451", "code": p["verification_code"] }));
        assert_eq!(v["valid"], true);
        let bad = ok(&app, "receipt_verify", json!({ "serial": "10451", "code": "AAAA-AAAA" }));
        assert_eq!(bad["valid"], false);

        let texted = ok(&app, "receipt_text", json!({ "id": p["id"], "phone": "(606) 555-0142" }));
        assert_eq!(texted["message"]["status"], "queued");
        assert_eq!(ok(&app, "outbox_list", json!({ "pending": true })).as_array().unwrap().len(), 1);

        let pdf = ok(&app, "purchase_form_pdf", json!({ "id": p["id"] }));
        assert_eq!(pdf["file_name"], "purchase-10451.pdf");
        assert!(pdf["data_base64"].as_str().unwrap().len() > 1000);

        let batch = ok(&app, "batch_create", json!({ "certify_as": "dry", "label": "October dry" }));
        let bid = batch["id"].as_i64().unwrap();
        let got = ok(&app, "batch_get", json!({ "id": bid }));
        assert_eq!(got["eligible"].as_array().unwrap().len(), 2);
        ok(&app, "batch_assign", json!({ "id": bid, "purchase_ids": [p["id"], p2["id"]] }));
        ok(&app, "batch_certify", json!({ "id": bid, "certificate_no": "KY-2026-0042", "certified_weight_mg": units::lb_to_mg(2.5) }));
        let packet = ok(&app, "batch_packet_pdf", json!({ "id": bid }));
        assert!(packet["data_base64"].as_str().unwrap().len() > 2000);
        ok(
            &app,
            "sale_create",
            json!({ "sale": { "buyer_name": "Blue Ridge Exports", "batch_id": bid, "condition": "dry", "weight_mg": units::lb_to_mg(2.0), "export": true } }),
        );

        let report = ok(&app, "report_annual", json!({}));
        assert_eq!(report["totals"]["purchases"], 2);
        assert_eq!(report["counties"][0]["county"], "Perry");
        assert_eq!(report["inventory"]["certified_mg"], units::lb_to_mg(2.5));
        let dash = ok(&app, "dashboard", json!({}));
        assert_eq!(dash["today"]["purchases"], 2);
        assert_eq!(dash["serials_left"], 23);
        assert_eq!(dash["info"]["dry"]["open"], true);
        assert!(ok(&app, "audit_verify", json!({}))["intact"].as_bool().unwrap());

        ok(&app, "lock", json!({}));
        assert_eq!(app.call("dashboard", json!({})).unwrap_err().code, "LOCKED");
        assert_eq!(app.call("unlock", json!({ "secret": "nope nope nope" })).unwrap_err().code, "BAD_CREDENTIALS");
        ok(&app, "unlock", json!({ "secret": setup["recovery_key"] }));
        assert_eq!(app.call("bogus", json!({})).unwrap_err().code, "UNKNOWN_COMMAND");
    }

    #[test]
    fn names_from_id_cards_are_title_cased() {
        assert_eq!(title_case("DARLA JEAN MCINTOSH"), "Darla Jean McIntosh");
        assert_eq!(title_case("o'brien"), "O'Brien");
        assert_eq!(title_case("SMITH-JONES"), "Smith-Jones");
        assert_eq!(title_case("418 CANEY FORK RD"), "418 Caney Fork Rd");
        assert_eq!(title_case("MC"), "Mc");
    }

    #[test]
    fn season_closed_in_april() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::new(dir.path());
        cfg.kdf = KdfParams::fast();
        cfg.fixed_now = NaiveDateTime::parse_from_str("2027-04-10 10:30:00", "%Y-%m-%d %H:%M:%S").ok();
        let app = App::new(cfg).unwrap();
        ok(
            &app,
            "setup",
            json!({ "passphrase": "buying table 2026", "dealer": { "business_name": "Test", "license_state": "NC", "license_no": "NC-1", "license_expires": "2027-06-30" } }),
        );
        let info = ok(&app, "season_info", json!({}));
        assert_eq!(info["green"]["open"], false);
        assert_eq!(info["green"]["opens_on"], "2027-09-01");
        assert_eq!(info["season"], 2026);
    }
}
