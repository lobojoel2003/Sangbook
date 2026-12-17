//! The encrypted ledger (SQLCipher).

pub mod keyring;
mod schema;

use crate::audit;
use crate::compliance::Finding;
use crate::error::{Error, Result};
use crate::model::*;
use crate::rules::{SerialSource, StateRules};
use chrono::{NaiveDate, NaiveDateTime};
use hmac::{Hmac, Mac};
use keyring::{DataKey, KdfParams, Keyring, SlotKind};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};

/// File name, MIME type and bytes of an attached document.
type DocumentRow = (Option<String>, Option<String>, Option<Vec<u8>>);

pub const DB_FILE: &str = "sangbook.db";
pub const KEYRING_FILE: &str = "keyring.json";
const BACKUP_MAGIC: &[u8] = b"SANGBOOK-BACKUP-1\n";

/// Local wall-clock time, to the second.
pub fn now() -> NaiveDateTime {
    let n = chrono::Local::now().naive_local();
    n.with_nanosecond_trunc()
}

trait Trunc {
    fn with_nanosecond_trunc(self) -> Self;
}
impl Trunc for NaiveDateTime {
    fn with_nanosecond_trunc(self) -> Self {
        use chrono::Timelike;
        self.with_nanosecond(0).unwrap_or(self)
    }
}

fn enum_str<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|x| x.as_str().map(str::to_string)).unwrap_or_default()
}

fn enum_parse<T: DeserializeOwned + Default>(s: &str) -> T {
    serde_json::from_value(serde_json::Value::String(s.to_string())).unwrap_or_default()
}

fn opt_trim(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

pub fn ledger_exists(dir: &Path) -> bool {
    dir.join(DB_FILE).exists() && dir.join(KEYRING_FILE).exists()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct SmsConfig {
    pub provider: String,
    pub account_sid: Option<String>,
    pub auth_token: Option<String>,
    pub from_number: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OutboxItem {
    pub id: i64,
    pub created_at: NaiveDateTime,
    pub channel: String,
    pub recipient: String,
    pub body: String,
    pub purchase_id: Option<i64>,
    pub status: String,
    pub attempts: i64,
    pub last_error: Option<String>,
    pub sent_at: Option<NaiveDateTime>,
}

/// Everything needed to write a purchase once the checks have passed.
pub struct NewPurchase<'a> {
    pub rules: &'a StateRules,
    pub season: i32,
    pub purchased_at: NaiveDateTime,
    pub digger: &'a Digger,
    pub permission: Option<&'a Permission>,
    pub draft: &'a PurchaseDraft,
    pub total_cents: i64,
    pub findings: Vec<Finding>,
    pub overrides: Vec<Override>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SerialBook {
    pub id: i64,
    pub state: String,
    pub first: i64,
    pub last: i64,
    pub next: i64,
    pub remaining: i64,
    pub issued_on: Option<NaiveDate>,
    pub note: Option<String>,
    pub added_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SeasonTotals {
    pub purchases: i64,
    pub green_mg: i64,
    pub dry_mg: i64,
    pub paid_cents: i64,
}

pub struct Store {
    conn: Connection,
    dir: PathBuf,
    data_key: DataKey,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("dir", &self.dir).finish_non_exhaustive()
    }
}

fn open_conn(path: &Path, key: &DataKey) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", hex::encode(key.as_ref())))?;
    // Fails with "file is not a database" when the key is wrong.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).map_err(|_| Error::BadCredentials)?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = DELETE;
         PRAGMA synchronous = FULL;
         PRAGMA secure_delete = ON;",
    )?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in schema::MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

impl Store {
    /// Creates a new encrypted ledger in `dir`. Returns the store and the recovery key to show once.
    pub fn create(dir: &Path, passphrase: &str, kdf: KdfParams) -> Result<(Store, String)> {
        if ledger_exists(dir) || dir.join(DB_FILE).exists() {
            return Err(Error::AlreadySetUp);
        }
        std::fs::create_dir_all(dir)?;
        let (ring, key, recovery) = Keyring::create(passphrase, kdf)?;
        let mut conn = open_conn(&dir.join(DB_FILE), &key)?;
        migrate(&mut conn)?;
        ring.save(&dir.join(KEYRING_FILE))?;
        let store = Store { conn, dir: dir.to_path_buf(), data_key: key };
        let secret: [u8; 32] = keyring::random();
        store.set_setting("receipt_secret", &hex::encode(secret))?;
        store.audit("ledger.created", "ledger", None, json!({ "version": crate::version::full() }))?;
        Ok((store, recovery))
    }

    /// Opens the ledger in `dir` with a passphrase or recovery key.
    pub fn open(dir: &Path, secret: &str) -> Result<(Store, SlotKind)> {
        if !ledger_exists(dir) {
            return Err(Error::NotSetUp);
        }
        let ring = Keyring::load(&dir.join(KEYRING_FILE))?;
        let (key, via) = ring.unlock(secret)?;
        let mut conn = open_conn(&dir.join(DB_FILE), &key)?;
        migrate(&mut conn)?;
        let store = Store { conn, dir: dir.to_path_buf(), data_key: key };
        store.audit("ledger.unlocked", "ledger", None, json!({ "via": via }))?;
        Ok((store, via))
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn audit(&self, action: &str, entity: &str, id: Option<i64>, details: serde_json::Value) -> Result<String> {
        audit::append(&self.conn, action, entity, id, details)
    }

    pub fn change_passphrase(&mut self, current: &str, new: &str, kdf: KdfParams) -> Result<()> {
        let path = self.dir.join(KEYRING_FILE);
        let mut ring = Keyring::load(&path)?;
        let (key, _) = ring.unlock(current)?;
        if *key != *self.data_key {
            return Err(Error::BadCredentials);
        }
        ring.set_passphrase(&key, new, kdf)?;
        ring.save(&path)?;
        self.audit("ledger.passphrase_changed", "ledger", None, json!({}))?;
        Ok(())
    }

    pub fn rotate_recovery_key(&mut self, current: &str) -> Result<String> {
        let path = self.dir.join(KEYRING_FILE);
        let mut ring = Keyring::load(&path)?;
        let (key, _) = ring.unlock(current)?;
        let rec = ring.rotate_recovery(&key)?;
        ring.save(&path)?;
        self.audit("ledger.recovery_key_rotated", "ledger", None, json!({}))?;
        Ok(rec)
    }

    /// Writes an encrypted backup (keyring + ledger) to `dest`.
    pub fn backup(&self, dest: &Path) -> Result<u64> {
        let ring = std::fs::read(self.dir.join(KEYRING_FILE))?;
        // With journal_mode=DELETE and no open transaction the file is consistent.
        let db = std::fs::read(self.dir.join(DB_FILE))?;
        let mut out = Vec::with_capacity(db.len() + ring.len() + 64);
        out.extend_from_slice(BACKUP_MAGIC);
        out.extend_from_slice(&(ring.len() as u64).to_le_bytes());
        out.extend_from_slice(&ring);
        out.extend_from_slice(&db);
        let tmp = dest.with_extension("partial");
        std::fs::write(&tmp, &out)?;
        std::fs::rename(&tmp, dest)?;
        self.audit(
            "ledger.backup",
            "ledger",
            None,
            json!({ "bytes": out.len(), "file": dest.file_name().map(|f| f.to_string_lossy().to_string()) }),
        )?;
        Ok(out.len() as u64)
    }

    /// Restores a backup into an empty data folder after proving `secret` opens it.
    pub fn restore(dir: &Path, backup: &[u8], secret: &str) -> Result<(Store, SlotKind)> {
        if ledger_exists(dir) {
            return Err(Error::AlreadySetUp);
        }
        let body = backup.strip_prefix(BACKUP_MAGIC).ok_or_else(|| Error::invalid("that file is not a Sangbook backup"))?;
        if body.len() < 8 {
            return Err(Error::invalid("the backup is truncated"));
        }
        let ring_len = u64::from_le_bytes(body[..8].try_into().unwrap()) as usize;
        let ring_bytes = body.get(8..8 + ring_len).ok_or_else(|| Error::invalid("the backup is truncated"))?;
        let db = &body[8 + ring_len..];
        let ring: Keyring = serde_json::from_slice(ring_bytes)?;
        ring.unlock(secret)?;
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join(DB_FILE), db)?;
        std::fs::write(dir.join(KEYRING_FILE), ring_bytes)?;
        let (store, via) = Store::open(dir, secret)?;
        store.audit("ledger.restored", "ledger", None, json!({}))?;
        Ok((store, via))
    }

    // ----- settings -------------------------------------------------------

    pub fn setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let v: Option<String> = self.conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
        Ok(match v {
            Some(s) => Some(serde_json::from_str(&s)?),
            None => None,
        })
    }

    pub fn set_setting<T: Serialize + ?Sized>(&self, key: &str, value: &T) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, serde_json::to_string(value)?],
        )?;
        Ok(())
    }

    pub fn dealer(&self) -> Result<DealerProfile> {
        Ok(self.setting("dealer")?.unwrap_or_default())
    }

    pub fn set_dealer(&self, mut p: DealerProfile) -> Result<DealerProfile> {
        p.license_state = p.license_state.trim().to_ascii_uppercase();
        if p.business_name.trim().is_empty() {
            return Err(Error::invalid("enter the business name on your dealer license"));
        }
        if p.license_state.len() != 2 {
            return Err(Error::invalid("choose the state you are licensed in"));
        }
        self.set_setting("dealer", &p)?;
        self.audit("dealer.updated", "dealer", None, json!({ "license_state": p.license_state, "license_no": p.license_no }))?;
        Ok(p)
    }

    pub fn preferences(&self) -> Result<Preferences> {
        Ok(self.setting("preferences")?.unwrap_or_default())
    }

    pub fn set_preferences(&self, p: &Preferences) -> Result<()> {
        self.set_setting("preferences", p)
    }

    pub fn scale_config(&self) -> Result<crate::scale::ScaleConfig> {
        Ok(self.setting("scale")?.unwrap_or_default())
    }

    pub fn set_scale_config(&self, c: &crate::scale::ScaleConfig) -> Result<()> {
        self.set_setting("scale", c)?;
        self.audit(
            "scale.configured",
            "scale",
            None,
            json!({ "mode": c.mode, "legal_for_trade": c.legal_for_trade, "ntep_cc": c.ntep_cc }),
        )?;
        Ok(())
    }

    pub fn sms_config(&self) -> Result<SmsConfig> {
        Ok(self.setting("sms")?.unwrap_or_default())
    }

    pub fn set_sms_config(&self, c: &SmsConfig) -> Result<()> {
        self.set_setting("sms", c)
    }

    fn receipt_secret(&self) -> Result<Vec<u8>> {
        let s: String = self.setting("receipt_secret")?.ok_or_else(|| Error::Crypto("missing receipt secret".into()))?;
        hex::decode(s).map_err(|e| Error::Crypto(e.to_string()))
    }

    /// `ABCD-EFGH`: an HMAC over the purchase's key facts, printed on receipts.
    pub fn verification_code(
        &self,
        serial: &str,
        at: NaiveDateTime,
        digger_id: i64,
        condition: Condition,
        weight_mg: i64,
        total_cents: i64,
    ) -> Result<String> {
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&self.receipt_secret()?).map_err(|e| Error::Crypto(e.to_string()))?;
        mac.update(
            format!("{serial}|{}|{digger_id}|{}|{weight_mg}|{total_cents}", at.format("%Y-%m-%dT%H:%M:%S"), condition.as_str()).as_bytes(),
        );
        let tag = mac.finalize().into_bytes();
        let code = data_encoding::BASE32_NOPAD.encode(&tag[..5]);
        Ok(format!("{}-{}", &code[..4], &code[4..8]))
    }

    // ----- diggers --------------------------------------------------------

    pub fn upsert_digger(&self, mut g: Digger) -> Result<Digger> {
        g.first_name = g.first_name.trim().to_string();
        g.last_name = g.last_name.trim().to_string();
        if g.first_name.is_empty() || g.last_name.is_empty() {
            return Err(Error::invalid("enter the digger's first and last name"));
        }
        g.id_number = opt_trim(g.id_number).map(|s| s.to_ascii_uppercase());
        g.id_state = opt_trim(g.id_state).map(|s| s.to_ascii_uppercase());
        g.state = g.state.trim().to_ascii_uppercase();
        g.middle_name = opt_trim(g.middle_name);
        g.suffix = opt_trim(g.suffix);
        g.county = opt_trim(g.county);
        g.phone = opt_trim(g.phone);
        g.license_no = opt_trim(g.license_no);
        g.notes = opt_trim(g.notes);
        if let Some(num) = &g.id_number {
            let existing: Option<(i64, String, String)> = self
                .conn
                .query_row(
                    "SELECT id, first_name, last_name FROM diggers WHERE id_number = ?1 AND IFNULL(id_state, '') = IFNULL(?2, '') AND id <> ?3",
                    params![num, g.id_state, g.id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            if let Some((_, f, l)) = existing {
                return Err(Error::Conflict(format!("{f} {l} already has ID {num} on file")));
            }
        }
        let ts = now();
        if g.id == 0 {
            self.conn.execute(
                "INSERT INTO diggers (first_name, middle_name, last_name, suffix, dob, street, city, state, zip, county, phone, id_type, id_number, id_state, id_expires, license_no, license_expires, notes, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?19)",
                params![g.first_name, g.middle_name, g.last_name, g.suffix, g.dob, g.street.trim(), g.city.trim(), g.state, g.zip.trim(), g.county, g.phone, enum_str(&g.id_type), g.id_number, g.id_state, g.id_expires, g.license_no, g.license_expires, g.notes, ts],
            )?;
            let id = self.conn.last_insert_rowid();
            self.audit("digger.created", "digger", Some(id), json!({ "name": g.full_name() }))?;
            self.digger(id)
        } else {
            let n = self.conn.execute(
                "UPDATE diggers SET first_name = ?1, middle_name = ?2, last_name = ?3, suffix = ?4, dob = ?5, street = ?6, city = ?7, state = ?8, zip = ?9, county = ?10, phone = ?11, id_type = ?12, id_number = ?13, id_state = ?14, id_expires = ?15, license_no = ?16, license_expires = ?17, notes = ?18, updated_at = ?19 WHERE id = ?20",
                params![g.first_name, g.middle_name, g.last_name, g.suffix, g.dob, g.street.trim(), g.city.trim(), g.state, g.zip.trim(), g.county, g.phone, enum_str(&g.id_type), g.id_number, g.id_state, g.id_expires, g.license_no, g.license_expires, g.notes, ts, g.id],
            )?;
            if n == 0 {
                return Err(Error::not_found(format!("digger {}", g.id)));
            }
            self.audit("digger.updated", "digger", Some(g.id), json!({ "name": g.full_name() }))?;
            self.digger(g.id)
        }
    }

    const DIGGER_COLS: &'static str = "id, first_name, middle_name, last_name, suffix, dob, street, city, state, zip, county, phone, id_type, id_number, id_state, id_expires, license_no, license_expires, notes, created_at, updated_at";

    fn row_digger(r: &Row) -> rusqlite::Result<Digger> {
        Ok(Digger {
            id: r.get(0)?,
            first_name: r.get(1)?,
            middle_name: r.get(2)?,
            last_name: r.get(3)?,
            suffix: r.get(4)?,
            dob: r.get(5)?,
            street: r.get(6)?,
            city: r.get(7)?,
            state: r.get(8)?,
            zip: r.get(9)?,
            county: r.get(10)?,
            phone: r.get(11)?,
            id_type: enum_parse(&r.get::<_, String>(12)?),
            id_number: r.get(13)?,
            id_state: r.get(14)?,
            id_expires: r.get(15)?,
            license_no: r.get(16)?,
            license_expires: r.get(17)?,
            notes: r.get(18)?,
            created_at: r.get(19)?,
            updated_at: r.get(20)?,
        })
    }

    pub fn digger(&self, id: i64) -> Result<Digger> {
        self.conn
            .query_row(&format!("SELECT {} FROM diggers WHERE id = ?1", Self::DIGGER_COLS), [id], Self::row_digger)
            .optional()?
            .ok_or_else(|| Error::not_found(format!("digger {id}")))
    }

    pub fn find_digger_by_document(&self, id_state: Option<&str>, id_number: &str) -> Result<Option<Digger>> {
        Ok(self
            .conn
            .query_row(
                &format!(
                    "SELECT {} FROM diggers WHERE id_number = ?1 AND (?2 IS NULL OR IFNULL(id_state, '') = ?2) ORDER BY id LIMIT 1",
                    Self::DIGGER_COLS
                ),
                params![id_number.trim().to_ascii_uppercase(), id_state.map(|s| s.to_ascii_uppercase())],
                Self::row_digger,
            )
            .optional()?)
    }

    pub fn list_diggers(&self, search: Option<&str>, season: i32) -> Result<Vec<DiggerRow>> {
        let pattern = search.map(|s| format!("%{}%", s.trim())).filter(|s| s.len() > 2);
        let sql = format!(
            "SELECT {cols},
                (SELECT count(*) FROM purchases p WHERE p.digger_id = d.id AND p.season = ?2 AND p.voided = 0),
                (SELECT IFNULL(sum(weight_mg), 0) FROM purchases p WHERE p.digger_id = d.id AND p.season = ?2 AND p.voided = 0),
                (SELECT IFNULL(sum(total_cents), 0) FROM purchases p WHERE p.digger_id = d.id AND p.season = ?2 AND p.voided = 0),
                (SELECT max(purchased_at) FROM purchases p WHERE p.digger_id = d.id AND p.voided = 0),
                (SELECT count(*) FROM permissions m WHERE m.digger_id = d.id AND m.revoked = 0)
             FROM diggers d
             WHERE ?1 IS NULL OR (first_name || ' ' || last_name) LIKE ?1 OR IFNULL(id_number, '') LIKE ?1 OR IFNULL(phone, '') LIKE ?1 OR IFNULL(county, '') LIKE ?1
             ORDER BY last_name COLLATE NOCASE, first_name COLLATE NOCASE",
            cols = Self::DIGGER_COLS.split(", ").map(|c| format!("d.{c}")).collect::<Vec<_>>().join(", ")
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![pattern, season], |r| {
            Ok(DiggerRow {
                digger: Self::row_digger(r)?,
                season_purchases: r.get(21)?,
                season_weight_mg: r.get(22)?,
                season_paid_cents: r.get(23)?,
                last_purchase: r.get(24)?,
                active_permissions: r.get(25)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn digger_season_totals(&self, digger_id: i64, season: i32) -> Result<SeasonTotals> {
        Ok(self.conn.query_row(
            "SELECT count(*),
                    IFNULL(sum(CASE WHEN condition = 'green' THEN weight_mg END), 0),
                    IFNULL(sum(CASE WHEN condition = 'dry' THEN weight_mg END), 0),
                    IFNULL(sum(total_cents), 0)
             FROM purchases WHERE digger_id = ?1 AND season = ?2 AND voided = 0",
            params![digger_id, season],
            |r| Ok(SeasonTotals { purchases: r.get(0)?, green_mg: r.get(1)?, dry_mg: r.get(2)?, paid_cents: r.get(3)? }),
        )?)
    }

    // ----- permissions ----------------------------------------------------

    const PERMISSION_COLS: &'static str = "id, digger_id, kind, landowner_name, landowner_phone, property, county, state, valid_from, valid_to, written, permit_no, document_name, document_mime, document IS NOT NULL, revoked, notes, created_at";

    fn row_permission(r: &Row) -> rusqlite::Result<Permission> {
        Ok(Permission {
            id: r.get(0)?,
            digger_id: r.get(1)?,
            kind: enum_parse(&r.get::<_, String>(2)?),
            landowner_name: r.get(3)?,
            landowner_phone: r.get(4)?,
            property: r.get(5)?,
            county: r.get(6)?,
            state: r.get(7)?,
            valid_from: r.get(8)?,
            valid_to: r.get(9)?,
            written: r.get(10)?,
            permit_no: r.get(11)?,
            document_name: r.get(12)?,
            document_mime: r.get(13)?,
            has_document: r.get(14)?,
            revoked: r.get(15)?,
            notes: r.get(16)?,
            created_at: r.get(17)?,
        })
    }

    pub fn add_permission(&self, mut p: Permission, document: Option<(String, String, Vec<u8>)>) -> Result<Permission> {
        self.digger(p.digger_id)?;
        p.state = p.state.trim().to_ascii_uppercase();
        if p.state.len() != 2 {
            return Err(Error::invalid("choose the state the land is in"));
        }
        if p.kind == LandKind::Private && opt_trim(p.landowner_name.clone()).is_none() {
            return Err(Error::invalid("enter the landowner's name"));
        }
        if p.kind == LandKind::Public && opt_trim(p.permit_no.clone()).is_none() {
            return Err(Error::invalid("enter the public land permit number"));
        }
        if let (Some(a), Some(b)) = (p.valid_from, p.valid_to) {
            if b < a {
                return Err(Error::invalid("the permission ends before it starts"));
            }
        }
        if let Some((_, _, bytes)) = &document {
            if bytes.len() > 15 * 1024 * 1024 {
                return Err(Error::invalid("attach a scan smaller than 15 MB"));
            }
        }
        let (dname, dmime, dbytes) = match document {
            Some((n, m, b)) => (Some(n), Some(m), Some(b)),
            None => (None, None, None),
        };
        self.conn.execute(
            "INSERT INTO permissions (digger_id, kind, landowner_name, landowner_phone, property, county, state, valid_from, valid_to, written, permit_no, document_name, document_mime, document, revoked, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0, ?15, ?16)",
            params![
                p.digger_id,
                enum_str(&p.kind),
                opt_trim(p.landowner_name),
                opt_trim(p.landowner_phone),
                opt_trim(p.property),
                opt_trim(p.county),
                p.state,
                p.valid_from,
                p.valid_to,
                p.written || dbytes.is_some(),
                opt_trim(p.permit_no),
                dname,
                dmime,
                dbytes,
                opt_trim(p.notes),
                now()
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        let saved = self.permission(id)?;
        self.audit(
            "permission.added",
            "permission",
            Some(id),
            json!({ "digger_id": saved.digger_id, "summary": saved.summary(), "document": saved.has_document }),
        )?;
        Ok(saved)
    }

    pub fn permission(&self, id: i64) -> Result<Permission> {
        self.conn
            .query_row(&format!("SELECT {} FROM permissions WHERE id = ?1", Self::PERMISSION_COLS), [id], Self::row_permission)
            .optional()?
            .ok_or_else(|| Error::not_found(format!("permission {id}")))
    }

    pub fn permissions(&self, digger_id: i64) -> Result<Vec<Permission>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {} FROM permissions WHERE digger_id = ?1 ORDER BY revoked, IFNULL(valid_to, '9999') DESC, id DESC",
            Self::PERMISSION_COLS
        ))?;
        let rows = stmt.query_map([digger_id], Self::row_permission)?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn revoke_permission(&self, id: i64, reason: &str) -> Result<Permission> {
        self.permission(id)?;
        self.conn.execute("UPDATE permissions SET revoked = 1 WHERE id = ?1", [id])?;
        self.audit("permission.revoked", "permission", Some(id), json!({ "reason": reason }))?;
        self.permission(id)
    }

    pub fn permission_document(&self, id: i64) -> Result<(String, String, Vec<u8>)> {
        let row: Option<DocumentRow> = self
            .conn
            .query_row("SELECT document_name, document_mime, document FROM permissions WHERE id = ?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        match row {
            Some((n, m, Some(b))) => {
                Ok((n.unwrap_or_else(|| "permission".into()), m.unwrap_or_else(|| "application/octet-stream".into()), b))
            }
            _ => Err(Error::not_found("permission document")),
        }
    }

    // ----- purchases ------------------------------------------------------

    fn allocate(tx: &Transaction, state: &str, season: i32, kind: &str) -> Result<i64> {
        let next: Option<i64> = tx
            .query_row("SELECT next FROM serials WHERE state = ?1 AND season = ?2 AND kind = ?3", params![state, season, kind], |r| {
                r.get(0)
            })
            .optional()?;
        let seq = next.unwrap_or(1);
        tx.execute(
            "INSERT INTO serials (state, season, kind, next) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (state, season, kind) DO UPDATE SET next = excluded.next",
            params![state, season, kind, seq + 1],
        )?;
        Ok(seq)
    }

    /// The serial number the next purchase will get, if one is available.
    pub fn peek_serial(&self, rules: &StateRules, season: i32) -> Result<Option<String>> {
        match rules.records.serial_source {
            SerialSource::Dealer => {
                let next: Option<i64> = self
                    .conn
                    .query_row(
                        "SELECT next FROM serials WHERE state = ?1 AND season = ?2 AND kind = 'purchase'",
                        params![rules.state, season],
                        |r| r.get(0),
                    )
                    .optional()?;
                Ok(Some(rules.format_serial(season, next.unwrap_or(1))))
            }
            SerialSource::StateIssued => {
                let next: Option<i64> = self
                    .conn
                    .query_row("SELECT next FROM serial_books WHERE state = ?1 AND next <= last ORDER BY id LIMIT 1", [&rules.state], |r| {
                        r.get(0)
                    })
                    .optional()?;
                Ok(next.map(|n| rules.format_serial(season, n)))
            }
        }
    }

    /// How many state-issued form numbers remain (None when the dealer numbers records).
    pub fn serials_left(&self, rules: &StateRules) -> Result<Option<i64>> {
        if rules.records.serial_source == SerialSource::Dealer {
            return Ok(None);
        }
        Ok(Some(self.conn.query_row(
            "SELECT IFNULL(sum(last - next + 1), 0) FROM serial_books WHERE state = ?1 AND next <= last",
            [&rules.state],
            |r| r.get(0),
        )?))
    }

    fn allocate_purchase_serial(tx: &Transaction, rules: &StateRules, season: i32) -> Result<String> {
        match rules.records.serial_source {
            SerialSource::Dealer => Ok(rules.format_serial(season, Self::allocate(tx, &rules.state, season, "purchase")?)),
            SerialSource::StateIssued => {
                let book: Option<(i64, i64)> = tx
                    .query_row(
                        "SELECT id, next FROM serial_books WHERE state = ?1 AND next <= last ORDER BY id LIMIT 1",
                        [&rules.state],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let (id, next) = book.ok_or_else(|| {
                    Error::Blocked(format!(
                        "no {} form numbers left; add the next block the state issued you in Settings → Forms",
                        rules.state
                    ))
                })?;
                tx.execute("UPDATE serial_books SET next = next + 1 WHERE id = ?1", [id])?;
                Ok(rules.format_serial(season, next))
            }
        }
    }

    pub fn add_serial_book(
        &self,
        state: &str,
        first: i64,
        last: i64,
        issued_on: Option<NaiveDate>,
        note: Option<String>,
    ) -> Result<SerialBook> {
        let state = state.trim().to_ascii_uppercase();
        if first <= 0 || last < first || last - first > 100_000 {
            return Err(Error::invalid("enter the first and last form numbers of the block"));
        }
        let overlap: i64 = self.conn.query_row(
            "SELECT count(*) FROM serial_books WHERE state = ?1 AND NOT (last < ?2 OR first > ?3)",
            params![state, first, last],
            |r| r.get(0),
        )?;
        if overlap > 0 {
            return Err(Error::Conflict(format!("form numbers {first}–{last} overlap a block already entered")));
        }
        self.conn.execute(
            "INSERT INTO serial_books (state, first, last, next, issued_on, note, added_at) VALUES (?1, ?2, ?3, ?2, ?4, ?5, ?6)",
            params![state, first, last, issued_on, opt_trim(note), now()],
        )?;
        let id = self.conn.last_insert_rowid();
        self.audit("serials.added", "serial_book", Some(id), json!({ "state": state, "first": first, "last": last }))?;
        Ok(self.serial_books(&state)?.into_iter().find(|b| b.id == id).expect("inserted"))
    }

    pub fn serial_books(&self, state: &str) -> Result<Vec<SerialBook>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, state, first, last, next, issued_on, note, added_at FROM serial_books WHERE state = ?1 ORDER BY id")?;
        let rows = stmt.query_map([state.to_ascii_uppercase()], |r| {
            let last: i64 = r.get(3)?;
            let next: i64 = r.get(4)?;
            Ok(SerialBook {
                id: r.get(0)?,
                state: r.get(1)?,
                first: r.get(2)?,
                last,
                next,
                remaining: (last - next + 1).max(0),
                issued_on: r.get(5)?,
                note: r.get(6)?,
                added_at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn record_purchase(&mut self, n: NewPurchase) -> Result<Purchase> {
        let code_secret = self.receipt_secret()?;
        let tx = self.conn.transaction()?;
        let serial = Self::allocate_purchase_serial(&tx, n.rules, n.season)?;
        let d = n.draft;
        let verification_code = {
            let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&code_secret).map_err(|e| Error::Crypto(e.to_string()))?;
            mac.update(
                format!(
                    "{serial}|{}|{}|{}|{}|{}",
                    n.purchased_at.format("%Y-%m-%dT%H:%M:%S"),
                    n.digger.id,
                    d.condition.as_str(),
                    d.weight_mg,
                    n.total_cents
                )
                .as_bytes(),
            );
            let tag = mac.finalize().into_bytes();
            let code = data_encoding::BASE32_NOPAD.encode(&tag[..5]);
            format!("{}-{}", &code[..4], &code[4..8])
        };
        tx.execute(
            "INSERT INTO purchases (serial, season, purchased_at, dealer_state, digger_id, digger_json, harvest_state, harvest_county, harvest_year, harvest_month,
                land_kind, permission_id, permission_summary, condition, root_type, weight_mg, weight_source, scale_raw, scale_stable, price_per_lb_cents,
                total_cents, attested, origin_certificate, findings_json, overrides_json, rules_version, verification_code, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29)",
            params![
                serial,
                n.season,
                n.purchased_at,
                n.rules.state,
                n.digger.id,
                serde_json::to_string(n.digger)?,
                d.harvest_state.trim().to_ascii_uppercase(),
                opt_trim(d.harvest_county.clone()),
                d.harvest_year,
                d.harvest_month,
                enum_str(&d.land_kind),
                n.permission.map(|p| p.id),
                n.permission.map(|p| p.summary()),
                d.condition.as_str(),
                enum_str(&d.root_type),
                d.weight_mg,
                enum_str(&d.weight_source),
                opt_trim(d.scale_raw.clone()),
                d.scale_stable,
                d.price_per_lb_cents,
                n.total_cents,
                d.attested,
                opt_trim(d.origin_certificate.clone()),
                serde_json::to_string(&n.findings)?,
                serde_json::to_string(&n.overrides)?,
                n.rules.version,
                verification_code,
                opt_trim(d.notes.clone()),
                now()
            ],
        )?;
        let id = tx.last_insert_rowid();
        audit::append(
            &tx,
            "purchase.recorded",
            "purchase",
            Some(id),
            json!({
                "serial": serial,
                "digger_id": n.digger.id,
                "condition": d.condition,
                "weight_mg": d.weight_mg,
                "total_cents": n.total_cents,
                "overrides": n.overrides,
                "rules_version": n.rules.version,
            }),
        )?;
        tx.commit()?;
        self.purchase(id)
    }

    const PURCHASE_COLS: &'static str = "p.id, p.serial, p.season, p.purchased_at, p.dealer_state, p.digger_id, p.digger_json, p.harvest_state, p.harvest_county, p.harvest_year, p.harvest_month, p.land_kind, p.permission_id, p.permission_summary, p.condition, p.root_type, p.weight_mg, p.weight_source, p.scale_raw, p.scale_stable, p.price_per_lb_cents, p.total_cents, p.attested, p.origin_certificate, p.findings_json, p.overrides_json, p.batch_id, b.number, p.rules_version, p.verification_code, p.notes, p.voided, p.void_reason, p.voided_at, p.created_at";

    fn row_purchase(r: &Row) -> rusqlite::Result<Purchase> {
        let json_err = |e: serde_json::Error| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e));
        Ok(Purchase {
            id: r.get(0)?,
            serial: r.get(1)?,
            season: r.get(2)?,
            purchased_at: r.get(3)?,
            dealer_state: r.get(4)?,
            digger_id: r.get(5)?,
            digger: serde_json::from_str(&r.get::<_, String>(6)?).map_err(json_err)?,
            harvest_state: r.get(7)?,
            harvest_county: r.get(8)?,
            harvest_year: r.get(9)?,
            harvest_month: r.get(10)?,
            land_kind: enum_parse(&r.get::<_, String>(11)?),
            permission_id: r.get(12)?,
            permission_summary: r.get(13)?,
            condition: Condition::parse(&r.get::<_, String>(14)?).unwrap_or_default(),
            root_type: enum_parse(&r.get::<_, String>(15)?),
            weight_mg: r.get(16)?,
            weight_source: enum_parse(&r.get::<_, String>(17)?),
            scale_raw: r.get(18)?,
            scale_stable: r.get(19)?,
            price_per_lb_cents: r.get(20)?,
            total_cents: r.get(21)?,
            attested: r.get(22)?,
            origin_certificate: r.get(23)?,
            findings: serde_json::from_str(&r.get::<_, String>(24)?).map_err(json_err)?,
            overrides: serde_json::from_str(&r.get::<_, String>(25)?).map_err(json_err)?,
            batch_id: r.get(26)?,
            batch_number: r.get(27)?,
            rules_version: r.get(28)?,
            verification_code: r.get(29)?,
            notes: r.get(30)?,
            voided: r.get(31)?,
            void_reason: r.get(32)?,
            voided_at: r.get(33)?,
            created_at: r.get(34)?,
        })
    }

    pub fn purchase(&self, id: i64) -> Result<Purchase> {
        self.conn
            .query_row(
                &format!("SELECT {} FROM purchases p LEFT JOIN batches b ON b.id = p.batch_id WHERE p.id = ?1", Self::PURCHASE_COLS),
                [id],
                Self::row_purchase,
            )
            .optional()?
            .ok_or_else(|| Error::not_found(format!("purchase {id}")))
    }

    pub fn purchase_by_serial(&self, serial: &str) -> Result<Option<Purchase>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {} FROM purchases p LEFT JOIN batches b ON b.id = p.batch_id WHERE p.serial = ?1", Self::PURCHASE_COLS),
                [serial.trim()],
                Self::row_purchase,
            )
            .optional()?)
    }

    pub fn purchases(&self, f: &PurchaseFilter) -> Result<(Vec<Purchase>, i64)> {
        let mut clauses: Vec<String> = Vec::new();
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        let mut push = |clause: &str, v: Box<dyn rusqlite::ToSql>| {
            args.push(v);
            clauses.push(clause.replace('?', &format!("?{}", args.len())));
        };
        if let Some(s) = f.season {
            push("p.season = ?", Box::new(s));
        }
        if let Some(d) = f.digger_id {
            push("p.digger_id = ?", Box::new(d));
        }
        if let Some(b) = f.batch_id {
            push("p.batch_id = ?", Box::new(b));
        }
        if let Some(c) = f.condition {
            push("p.condition = ?", Box::new(c.as_str()));
        }
        if let Some(from) = f.from {
            push("date(p.purchased_at) >= ?", Box::new(from.to_string()));
        }
        if let Some(to) = f.to {
            push("date(p.purchased_at) <= ?", Box::new(to.to_string()));
        }
        if let Some(q) = f.search.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            // Every `?` in the template binds the same pattern.
            push(
                "(p.serial LIKE ? OR (json_extract(p.digger_json, '$.first_name') || ' ' || json_extract(p.digger_json, '$.last_name')) LIKE ? OR IFNULL(p.harvest_county, '') LIKE ?)",
                Box::new(format!("%{q}%")),
            );
        }
        if f.unbatched {
            clauses.push("p.batch_id IS NULL".into());
        }
        if !f.include_voided {
            clauses.push("p.voided = 0".into());
        }
        let where_sql = if clauses.is_empty() { String::new() } else { format!("WHERE {}", clauses.join(" AND ")) };
        let arg_refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
        let total: i64 =
            self.conn.query_row(&format!("SELECT count(*) FROM purchases p {where_sql}"), arg_refs.as_slice(), |r| r.get(0))?;
        let sql = format!(
            "SELECT {} FROM purchases p LEFT JOIN batches b ON b.id = p.batch_id {where_sql} ORDER BY p.purchased_at DESC, p.id DESC LIMIT {} OFFSET {}",
            Self::PURCHASE_COLS,
            f.limit.unwrap_or(500).clamp(1, 10_000),
            f.offset.unwrap_or(0).max(0)
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(arg_refs.as_slice(), Self::row_purchase)?;
        Ok((rows.collect::<std::result::Result<Vec<_>, _>>()?, total))
    }

    pub fn void_purchase(&self, id: i64, reason: &str) -> Result<Purchase> {
        let p = self.purchase(id)?;
        if p.voided {
            return Err(Error::Conflict(format!("{} is already void", p.serial)));
        }
        if reason.trim().len() < 5 {
            return Err(Error::invalid("give a reason for voiding (at least 5 characters)"));
        }
        if let Some(bid) = p.batch_id {
            let status: String = self.conn.query_row("SELECT status FROM batches WHERE id = ?1", [bid], |r| r.get(0))?;
            if BatchStatus::parse(&status) != BatchStatus::Open {
                return Err(Error::Conflict(format!(
                    "{} is in batch {} which is {}; reopen the batch first",
                    p.serial,
                    p.batch_number.unwrap_or_default(),
                    status
                )));
            }
        }
        self.conn.execute(
            "UPDATE purchases SET voided = 1, void_reason = ?1, voided_at = ?2, batch_id = NULL WHERE id = ?3",
            params![reason.trim(), now(), id],
        )?;
        self.audit("purchase.voided", "purchase", Some(id), json!({ "serial": p.serial, "reason": reason.trim() }))?;
        self.purchase(id)
    }

    // ----- batches --------------------------------------------------------

    const BATCH_COLS: &'static str = "id, number, state, season, status, certify_as, label, dried_weight_mg, dried_on, certificate_no, certified_on, certified_weight_mg, inspector, weight_receipt_no, weight_receipt_on, notes, created_at, sealed_at";

    fn row_batch(r: &Row) -> rusqlite::Result<Batch> {
        Ok(Batch {
            id: r.get(0)?,
            number: r.get(1)?,
            state: r.get(2)?,
            season: r.get(3)?,
            status: BatchStatus::parse(&r.get::<_, String>(4)?),
            certify_as: Condition::parse(&r.get::<_, String>(5)?).unwrap_or(Condition::Dry),
            label: r.get(6)?,
            dried_weight_mg: r.get(7)?,
            dried_on: r.get(8)?,
            certificate_no: r.get(9)?,
            certified_on: r.get(10)?,
            certified_weight_mg: r.get(11)?,
            inspector: r.get(12)?,
            weight_receipt_no: r.get(13)?,
            weight_receipt_on: r.get(14)?,
            notes: r.get(15)?,
            created_at: r.get(16)?,
            sealed_at: r.get(17)?,
            stats: BatchStats::default(),
        })
    }

    fn fill_stats(&self, mut b: Batch, drying_ratio: f64) -> Result<Batch> {
        let (purchases, diggers, green, dry, paid, first, last): (i64, i64, i64, i64, i64, Option<NaiveDateTime>, Option<NaiveDateTime>) =
            self.conn.query_row(
                "SELECT count(*), count(DISTINCT digger_id),
                    IFNULL(sum(CASE WHEN condition = 'green' THEN weight_mg END), 0),
                    IFNULL(sum(CASE WHEN condition = 'dry' THEN weight_mg END), 0),
                    IFNULL(sum(total_cents), 0), min(purchased_at), max(purchased_at)
             FROM purchases WHERE batch_id = ?1 AND voided = 0",
                [b.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )?;
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT CASE WHEN harvest_state = dealer_state THEN IFNULL(harvest_county, '?') ELSE IFNULL(harvest_county, '?') || ' (' || harvest_state || ')' END
             FROM purchases WHERE batch_id = ?1 AND voided = 0 ORDER BY 1",
        )?;
        let counties = stmt.query_map([b.id], |r| r.get::<_, String>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
        let sold: i64 = self.conn.query_row("SELECT IFNULL(sum(weight_mg), 0) FROM sales WHERE batch_id = ?1", [b.id], |r| r.get(0))?;
        let ratio = if drying_ratio > 0.0 { drying_ratio } else { 3.0 };
        let expected = dry + (green as f64 / ratio).round() as i64;
        let (observed, variance) = match b.dried_weight_mg {
            Some(dw) if green > 0 && dw > dry => (Some(green as f64 / (dw - dry) as f64), Some(dw - expected)),
            Some(dw) => (None, Some(dw - expected)),
            None => (None, None),
        };
        b.stats = BatchStats {
            purchases,
            diggers,
            green_mg: green,
            dry_mg: dry,
            paid_cents: paid,
            expected_dry_mg: expected,
            observed_ratio: observed,
            variance_mg: variance,
            sold_mg: sold,
            counties,
            first_purchase: first,
            last_purchase: last,
        };
        Ok(b)
    }

    pub fn create_batch(
        &mut self,
        rules: &StateRules,
        season: i32,
        certify_as: Condition,
        label: Option<String>,
        notes: Option<String>,
    ) -> Result<Batch> {
        let tx = self.conn.transaction()?;
        let seq = Self::allocate(&tx, &rules.state, season, "batch")?;
        let number = format!("{}-{}-B{:02}", rules.state, season, seq);
        tx.execute(
            "INSERT INTO batches (number, state, season, status, certify_as, label, notes, created_at) VALUES (?1, ?2, ?3, 'open', ?4, ?5, ?6, ?7)",
            params![number, rules.state, season, certify_as.as_str(), opt_trim(label), opt_trim(notes), now()],
        )?;
        let id = tx.last_insert_rowid();
        audit::append(&tx, "batch.created", "batch", Some(id), json!({ "number": number, "certify_as": certify_as }))?;
        tx.commit()?;
        self.batch(id, rules.certification.drying_ratio)
    }

    pub fn batch(&self, id: i64, drying_ratio: f64) -> Result<Batch> {
        let b = self
            .conn
            .query_row(&format!("SELECT {} FROM batches WHERE id = ?1", Self::BATCH_COLS), [id], Self::row_batch)
            .optional()?
            .ok_or_else(|| Error::not_found(format!("batch {id}")))?;
        self.fill_stats(b, drying_ratio)
    }

    pub fn batches(&self, season: Option<i32>, drying_ratio: f64) -> Result<Vec<Batch>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {} FROM batches WHERE ?1 IS NULL OR season = ?1 ORDER BY season DESC, id DESC", Self::BATCH_COLS))?;
        let rows = stmt.query_map([season], Self::row_batch)?.collect::<std::result::Result<Vec<_>, _>>()?;
        rows.into_iter().map(|b| self.fill_stats(b, drying_ratio)).collect()
    }

    fn require_open(&self, batch_id: i64) -> Result<(String, i32, String)> {
        let row: Option<(String, i32, String, String)> = self
            .conn
            .query_row("SELECT status, season, state, number FROM batches WHERE id = ?1", [batch_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()?;
        let (status, season, state, number) = row.ok_or_else(|| Error::not_found(format!("batch {batch_id}")))?;
        if BatchStatus::parse(&status) != BatchStatus::Open {
            return Err(Error::Conflict(format!("batch {number} is {status}; reopen it to change its purchases")));
        }
        Ok((number, season, state))
    }

    pub fn assign_to_batch(&mut self, batch_id: i64, purchase_ids: &[i64]) -> Result<usize> {
        let (number, season, state) = self.require_open(batch_id)?;
        let tx = self.conn.transaction()?;
        let mut n = 0;
        for pid in purchase_ids {
            let row: Option<(String, i32, String, bool, Option<i64>)> = tx
                .query_row("SELECT serial, season, dealer_state, voided, batch_id FROM purchases WHERE id = ?1", [pid], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })
                .optional()?;
            let (serial, p_season, p_state, voided, current) = row.ok_or_else(|| Error::not_found(format!("purchase {pid}")))?;
            if voided {
                return Err(Error::Conflict(format!("{serial} is void")));
            }
            if p_season != season || p_state != state {
                return Err(Error::Conflict(format!("{serial} belongs to the {p_state} {p_season} season, not batch {number}")));
            }
            if let Some(c) = current {
                if c != batch_id {
                    return Err(Error::Conflict(format!("{serial} is already in another batch")));
                }
                continue;
            }
            tx.execute("UPDATE purchases SET batch_id = ?1 WHERE id = ?2", params![batch_id, pid])?;
            n += 1;
        }
        audit::append(&tx, "batch.assigned", "batch", Some(batch_id), json!({ "purchase_ids": purchase_ids }))?;
        tx.commit()?;
        Ok(n)
    }

    pub fn unassign_from_batch(&mut self, batch_id: i64, purchase_ids: &[i64]) -> Result<usize> {
        self.require_open(batch_id)?;
        let tx = self.conn.transaction()?;
        let mut n = 0;
        for pid in purchase_ids {
            n += tx.execute("UPDATE purchases SET batch_id = NULL WHERE id = ?1 AND batch_id = ?2", params![pid, batch_id])?;
        }
        audit::append(&tx, "batch.unassigned", "batch", Some(batch_id), json!({ "purchase_ids": purchase_ids }))?;
        tx.commit()?;
        Ok(n)
    }

    fn set_status(&self, id: i64, status: BatchStatus, action: &str, details: serde_json::Value) -> Result<()> {
        self.conn.execute("UPDATE batches SET status = ?1 WHERE id = ?2", params![status.as_str(), id])?;
        self.audit(action, "batch", Some(id), details)?;
        Ok(())
    }

    pub fn seal_batch(&self, id: i64) -> Result<()> {
        self.require_open(id)?;
        let count: i64 = self.conn.query_row("SELECT count(*) FROM purchases WHERE batch_id = ?1 AND voided = 0", [id], |r| r.get(0))?;
        if count == 0 {
            return Err(Error::invalid("add purchases to the batch before sealing it"));
        }
        self.conn.execute("UPDATE batches SET sealed_at = ?1 WHERE id = ?2", params![now(), id])?;
        self.set_status(id, BatchStatus::Sealed, "batch.sealed", json!({ "purchases": count }))
    }

    pub fn reopen_batch(&self, id: i64) -> Result<()> {
        let status: String = self
            .conn
            .query_row("SELECT status FROM batches WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| Error::not_found(format!("batch {id}")))?;
        match BatchStatus::parse(&status) {
            BatchStatus::Sealed => self.set_status(id, BatchStatus::Open, "batch.reopened", json!({})),
            BatchStatus::Open => Ok(()),
            other => Err(Error::Conflict(format!("a {} batch cannot be reopened", other.label().to_lowercase()))),
        }
    }

    pub fn record_drying(&self, id: i64, dried_weight_mg: i64, dried_on: NaiveDate) -> Result<()> {
        if dried_weight_mg <= 0 {
            return Err(Error::invalid("enter the dried weight"));
        }
        let status: String = self
            .conn
            .query_row("SELECT status FROM batches WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| Error::not_found(format!("batch {id}")))?;
        if BatchStatus::parse(&status) == BatchStatus::Certified {
            return Err(Error::Conflict("this batch is already certified".into()));
        }
        self.conn
            .execute("UPDATE batches SET dried_weight_mg = ?1, dried_on = ?2 WHERE id = ?3", params![dried_weight_mg, dried_on, id])?;
        self.audit("batch.dried", "batch", Some(id), json!({ "dried_weight_mg": dried_weight_mg, "dried_on": dried_on }))?;
        Ok(())
    }

    pub fn certify_batch(
        &self,
        id: i64,
        certificate_no: &str,
        certified_on: NaiveDate,
        weight_mg: i64,
        inspector: Option<String>,
    ) -> Result<()> {
        if certificate_no.trim().is_empty() {
            return Err(Error::invalid("enter the certificate number"));
        }
        if weight_mg <= 0 {
            return Err(Error::invalid("enter the certified weight"));
        }
        let status: String = self
            .conn
            .query_row("SELECT status FROM batches WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| Error::not_found(format!("batch {id}")))?;
        match BatchStatus::parse(&status) {
            BatchStatus::Certified => return Err(Error::Conflict("this batch is already certified".into())),
            BatchStatus::Open => self.seal_batch(id)?,
            _ => {}
        }
        self.conn.execute(
            "UPDATE batches SET certificate_no = ?1, certified_on = ?2, certified_weight_mg = ?3, inspector = ?4 WHERE id = ?5",
            params![certificate_no.trim(), certified_on, weight_mg, opt_trim(inspector), id],
        )?;
        self.set_status(
            id,
            BatchStatus::Certified,
            "batch.certified",
            json!({ "certificate_no": certificate_no.trim(), "weight_mg": weight_mg, "certified_on": certified_on }),
        )
    }

    pub fn weight_receipt(&self, id: i64, receipt_no: &str, on: NaiveDate) -> Result<()> {
        if receipt_no.trim().is_empty() {
            return Err(Error::invalid("enter the weight receipt number"));
        }
        let status: String = self
            .conn
            .query_row("SELECT status FROM batches WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| Error::not_found(format!("batch {id}")))?;
        match BatchStatus::parse(&status) {
            BatchStatus::Certified => return Err(Error::Conflict("this batch is already certified".into())),
            BatchStatus::Open => self.seal_batch(id)?,
            _ => {}
        }
        self.conn.execute(
            "UPDATE batches SET weight_receipt_no = ?1, weight_receipt_on = ?2 WHERE id = ?3",
            params![receipt_no.trim(), on, id],
        )?;
        self.set_status(id, BatchStatus::WeightReceipt, "batch.weight_receipt", json!({ "receipt_no": receipt_no.trim(), "on": on }))
    }

    // ----- sales ----------------------------------------------------------

    const SALE_COLS: &'static str = "s.id, s.sold_on, s.season, s.buyer_name, s.buyer_license, s.buyer_state, s.batch_id, b.number, s.certificate_no, s.condition, s.weight_mg, s.total_cents, s.export, s.notes, s.created_at";

    fn row_sale(r: &Row) -> rusqlite::Result<Sale> {
        Ok(Sale {
            id: r.get(0)?,
            sold_on: r.get(1)?,
            season: r.get(2)?,
            buyer_name: r.get(3)?,
            buyer_license: r.get(4)?,
            buyer_state: r.get(5)?,
            batch_id: r.get(6)?,
            batch_number: r.get(7)?,
            certificate_no: r.get(8)?,
            condition: Condition::parse(&r.get::<_, String>(9)?).unwrap_or(Condition::Dry),
            weight_mg: r.get(10)?,
            total_cents: r.get(11)?,
            export: r.get(12)?,
            notes: r.get(13)?,
            created_at: r.get(14)?,
        })
    }

    pub fn record_sale(&self, input: SaleInput, season: i32, drying_ratio: f64) -> Result<Sale> {
        if input.buyer_name.trim().is_empty() {
            return Err(Error::invalid("enter the buyer's name"));
        }
        if input.weight_mg <= 0 {
            return Err(Error::invalid("enter the weight sold"));
        }
        let mut certificate = opt_trim(input.certificate_no.clone());
        if let Some(bid) = input.batch_id {
            let b = self.batch(bid, drying_ratio)?;
            if b.status != BatchStatus::Certified {
                return Err(Error::Conflict(format!("batch {} is not certified yet", b.number)));
            }
            let available = b.certified_weight_mg.unwrap_or(0) - b.stats.sold_mg;
            if input.weight_mg > available {
                return Err(Error::Conflict(format!(
                    "only {} of batch {} is left to sell",
                    crate::units::format_lb(available.max(0)),
                    b.number
                )));
            }
            certificate = certificate.or(b.certificate_no);
        }
        let sold_on = input.sold_on.unwrap_or_else(|| now().date());
        self.conn.execute(
            "INSERT INTO sales (sold_on, season, buyer_name, buyer_license, buyer_state, batch_id, certificate_no, condition, weight_mg, total_cents, export, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                sold_on,
                season,
                input.buyer_name.trim(),
                opt_trim(input.buyer_license),
                opt_trim(input.buyer_state).map(|s| s.to_ascii_uppercase()),
                input.batch_id,
                certificate,
                input.condition.as_str(),
                input.weight_mg,
                input.total_cents,
                input.export,
                opt_trim(input.notes),
                now()
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        self.audit(
            "sale.recorded",
            "sale",
            Some(id),
            json!({ "buyer": input.buyer_name.trim(), "weight_mg": input.weight_mg, "batch_id": input.batch_id }),
        )?;
        self.sale(id)
    }

    pub fn sale(&self, id: i64) -> Result<Sale> {
        self.conn
            .query_row(
                &format!("SELECT {} FROM sales s LEFT JOIN batches b ON b.id = s.batch_id WHERE s.id = ?1", Self::SALE_COLS),
                [id],
                Self::row_sale,
            )
            .optional()?
            .ok_or_else(|| Error::not_found(format!("sale {id}")))
    }

    pub fn sales(&self, season: Option<i32>) -> Result<Vec<Sale>> {
        let mut stmt = self.conn.prepare(&format!("SELECT {} FROM sales s LEFT JOIN batches b ON b.id = s.batch_id WHERE ?1 IS NULL OR s.season = ?1 ORDER BY s.sold_on DESC, s.id DESC", Self::SALE_COLS))?;
        let rows = stmt.query_map([season], Self::row_sale)?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    // ----- outbox ---------------------------------------------------------

    fn row_outbox(r: &Row) -> rusqlite::Result<OutboxItem> {
        Ok(OutboxItem {
            id: r.get(0)?,
            created_at: r.get(1)?,
            channel: r.get(2)?,
            recipient: r.get(3)?,
            body: r.get(4)?,
            purchase_id: r.get(5)?,
            status: r.get(6)?,
            attempts: r.get(7)?,
            last_error: r.get(8)?,
            sent_at: r.get(9)?,
        })
    }

    pub fn queue_message(&self, channel: &str, recipient: &str, body: &str, purchase_id: Option<i64>) -> Result<OutboxItem> {
        self.conn.execute(
            "INSERT INTO outbox (created_at, channel, recipient, body, purchase_id, status) VALUES (?1, ?2, ?3, ?4, ?5, 'queued')",
            params![now(), channel, recipient, body, purchase_id],
        )?;
        let id = self.conn.last_insert_rowid();
        self.audit("outbox.queued", "outbox", Some(id), json!({ "channel": channel, "purchase_id": purchase_id }))?;
        self.outbox_item(id)
    }

    pub fn outbox_item(&self, id: i64) -> Result<OutboxItem> {
        self.conn
            .query_row("SELECT id, created_at, channel, recipient, body, purchase_id, status, attempts, last_error, sent_at FROM outbox WHERE id = ?1", [id], Self::row_outbox)
            .optional()?
            .ok_or_else(|| Error::not_found(format!("message {id}")))
    }

    pub fn outbox(&self, only_pending: bool) -> Result<Vec<OutboxItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, created_at, channel, recipient, body, purchase_id, status, attempts, last_error, sent_at FROM outbox
             WHERE ?1 = 0 OR status IN ('queued', 'failed') ORDER BY id DESC LIMIT 200",
        )?;
        let rows = stmt.query_map([only_pending], Self::row_outbox)?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn mark_message(&self, id: i64, sent: bool, error: Option<&str>) -> Result<()> {
        if sent {
            self.conn.execute(
                "UPDATE outbox SET status = 'sent', attempts = attempts + 1, sent_at = ?1, last_error = NULL WHERE id = ?2",
                params![now(), id],
            )?;
        } else {
            self.conn.execute(
                "UPDATE outbox SET status = 'failed', attempts = attempts + 1, last_error = ?1 WHERE id = ?2",
                params![error, id],
            )?;
        }
        Ok(())
    }

    pub fn cancel_message(&self, id: i64) -> Result<()> {
        self.conn.execute("UPDATE outbox SET status = 'cancelled' WHERE id = ?1 AND status <> 'sent'", [id])?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::rules::RulesRegistry;
    use crate::units::lb_to_mg;

    pub fn new_store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let (store, rec) = Store::create(dir.path(), "test passphrase", KdfParams::fast()).unwrap();
        assert!(keyring::normalize_recovery_key(&rec).is_some());
        (dir, store)
    }

    fn digger(store: &Store) -> Digger {
        store
            .upsert_digger(Digger {
                first_name: "Roy".into(),
                last_name: "Woods".into(),
                street: "1 Ridge".into(),
                city: "Hazard".into(),
                state: "ky".into(),
                id_number: Some("k123".into()),
                id_state: Some("KY".into()),
                ..Default::default()
            })
            .unwrap()
    }

    fn buy(store: &mut Store, rules: &StateRules, g: &Digger, cond: Condition, lb: f64, at: &str) -> Purchase {
        let draft = PurchaseDraft {
            digger_id: g.id,
            harvest_state: "KY".into(),
            harvest_county: Some("Perry".into()),
            harvest_year: 2026,
            condition: cond,
            weight_mg: lb_to_mg(lb),
            price_per_lb_cents: Some(60_000),
            attested: true,
            ..Default::default()
        };
        let at = NaiveDateTime::parse_from_str(at, "%Y-%m-%d %H:%M").unwrap();
        let total = crate::units::total_cents(draft.weight_mg, 60_000);
        store
            .record_purchase(NewPurchase {
                rules,
                season: 2026,
                purchased_at: at,
                digger: g,
                permission: None,
                draft: &draft,
                total_cents: total,
                findings: vec![],
                overrides: vec![],
            })
            .unwrap()
    }

    #[test]
    fn wrong_passphrase_is_refused_and_right_one_opens() {
        let (dir, store) = new_store();
        drop(store);
        assert!(matches!(Store::open(dir.path(), "nope nope nope"), Err(Error::BadCredentials)));
        let (_s, via) = Store::open(dir.path(), "test passphrase").unwrap();
        assert_eq!(via, SlotKind::Passphrase);
        assert!(matches!(Store::create(dir.path(), "another passphrase", KdfParams::fast()), Err(Error::AlreadySetUp)));
    }

    #[test]
    fn database_file_is_encrypted_at_rest() {
        let (dir, store) = new_store();
        let g = digger(&store);
        assert_eq!(g.id_number.as_deref(), Some("K123"));
        drop(store);
        let bytes = std::fs::read(dir.path().join(DB_FILE)).unwrap();
        assert!(!bytes.starts_with(b"SQLite format 3"));
        assert!(!bytes.windows(5).any(|w| w == b"Woods"));
        // A plain connection cannot read it.
        let plain = Connection::open(dir.path().join(DB_FILE)).unwrap();
        assert!(plain.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err());
    }

    #[test]
    fn purchases_get_sequential_serials_and_cannot_be_deleted_or_edited() {
        let (_dir, mut store) = new_store();
        let rules = RulesRegistry::embedded().unwrap().get("KY").unwrap().clone();
        let g = digger(&store);
        // Kentucky issues serial-numbered forms; none are loaded yet.
        assert_eq!(store.peek_serial(&rules, 2026).unwrap(), None);
        store.add_serial_book("KY", 10451, 10452, None, Some("KDA block".into())).unwrap();
        assert!(store.add_serial_book("KY", 10452, 10460, None, None).is_err(), "overlapping block");
        assert_eq!(store.serials_left(&rules).unwrap(), Some(2));
        assert_eq!(store.peek_serial(&rules, 2026).unwrap().as_deref(), Some("10451"));
        let a = buy(&mut store, &rules, &g, Condition::Dry, 1.0, "2026-10-01 10:00");
        let b = buy(&mut store, &rules, &g, Condition::Green, 2.0, "2026-10-02 10:00");
        assert_eq!(a.serial, "10451");
        assert_eq!(b.serial, "10452");
        assert_eq!(store.serials_left(&rules).unwrap(), Some(0));
        let draft =
            PurchaseDraft { digger_id: g.id, harvest_state: "KY".into(), harvest_year: 2026, weight_mg: 1000, ..Default::default() };
        let at = NaiveDateTime::parse_from_str("2026-10-03 10:00", "%Y-%m-%d %H:%M").unwrap();
        let none_left = store.record_purchase(NewPurchase {
            rules: &rules,
            season: 2026,
            purchased_at: at,
            digger: &g,
            permission: None,
            draft: &draft,
            total_cents: 0,
            findings: vec![],
            overrides: vec![],
        });
        assert!(matches!(none_left, Err(Error::Blocked(_))));
        assert_eq!(a.digger.last_name, "Woods");
        assert_eq!(a.verification_code.len(), 9);
        assert!(store.conn().execute("DELETE FROM purchases WHERE id = ?1", [a.id]).is_err());
        assert!(store.conn().execute("UPDATE purchases SET weight_mg = 1 WHERE id = ?1", [a.id]).is_err());
        let v = store.void_purchase(a.id, "keyed the wrong digger").unwrap();
        assert!(v.voided);
        let (list, total) = store.purchases(&PurchaseFilter { season: Some(2026), ..Default::default() }).unwrap();
        assert_eq!((list.len(), total), (1, 1));
        let (list, _) =
            store.purchases(&PurchaseFilter { search: Some("woods".into()), include_voided: true, ..Default::default() }).unwrap();
        assert_eq!(list.len(), 2);
        let t = store.digger_season_totals(g.id, 2026).unwrap();
        assert_eq!((t.purchases, t.green_mg), (1, lb_to_mg(2.0)));
        assert!(crate::audit::verify(store.conn()).unwrap().intact);
    }

    #[test]
    fn duplicate_id_documents_are_refused() {
        let (_dir, store) = new_store();
        digger(&store);
        let dup = store.upsert_digger(Digger {
            first_name: "Other".into(),
            last_name: "Person".into(),
            id_number: Some("K123".into()),
            id_state: Some("KY".into()),
            ..Default::default()
        });
        assert!(matches!(dup, Err(Error::Conflict(_))));
        let found = store.find_digger_by_document(Some("KY"), "k123").unwrap().unwrap();
        assert_eq!(found.first_name, "Roy");
    }

    #[test]
    fn batches_track_green_to_dry_and_certification() {
        let (_dir, mut store) = new_store();
        let rules = RulesRegistry::embedded().unwrap().get("KY").unwrap().clone();
        store.add_serial_book("KY", 1, 25, None, None).unwrap();
        let g = digger(&store);
        let p1 = buy(&mut store, &rules, &g, Condition::Green, 3.0, "2026-10-01 10:00");
        let p2 = buy(&mut store, &rules, &g, Condition::Dry, 1.0, "2026-10-02 10:00");
        let b = store.create_batch(&rules, 2026, Condition::Dry, Some("Fall dry lot".into()), None).unwrap();
        assert_eq!(b.number, "KY-2026-B01");
        assert_eq!(store.assign_to_batch(b.id, &[p1.id, p2.id]).unwrap(), 2);
        let ratio = rules.certification.drying_ratio;
        let b = store.batch(b.id, ratio).unwrap();
        assert_eq!(b.stats.purchases, 2);
        assert_eq!(b.stats.expected_dry_mg, lb_to_mg(1.0) + (lb_to_mg(3.0) as f64 / ratio).round() as i64);
        store.record_drying(b.id, lb_to_mg(1.0) + lb_to_mg(1.0), NaiveDate::from_ymd_opt(2026, 11, 1).unwrap()).unwrap();
        let b = store.batch(b.id, ratio).unwrap();
        assert!((b.stats.observed_ratio.unwrap() - 3.0).abs() < 1e-3);
        assert!(store.void_purchase(p1.id, "oops").is_err(), "short reason");
        store.seal_batch(b.id).unwrap();
        assert!(store.void_purchase(p1.id, "keyed wrong weight").is_err(), "sealed batch protects purchases");
        store
            .certify_batch(
                b.id,
                "KY-EC-2026-0042",
                NaiveDate::from_ymd_opt(2027, 1, 15).unwrap(),
                lb_to_mg(2.0),
                Some("Inspector Hall".into()),
            )
            .unwrap();
        let b = store.batch(b.id, ratio).unwrap();
        assert_eq!(b.status, BatchStatus::Certified);
        assert!(store.reopen_batch(b.id).is_err());
        let sale = store
            .record_sale(
                SaleInput {
                    buyer_name: "Blue Ridge Exports".into(),
                    batch_id: Some(b.id),
                    condition: Condition::Dry,
                    weight_mg: lb_to_mg(1.5),
                    export: true,
                    ..Default::default()
                },
                2026,
                ratio,
            )
            .unwrap();
        assert_eq!(sale.certificate_no.as_deref(), Some("KY-EC-2026-0042"));
        let over = store.record_sale(
            SaleInput { buyer_name: "X".into(), batch_id: Some(b.id), weight_mg: lb_to_mg(1.0), ..Default::default() },
            2026,
            ratio,
        );
        assert!(matches!(over, Err(Error::Conflict(_))));
    }

    #[test]
    fn backup_and_restore_round_trip() {
        let (_dir, store) = new_store();
        digger(&store);
        let out = tempfile::tempdir().unwrap();
        let file = out.path().join("ledger.sangbook-backup");
        store.backup(&file).unwrap();
        let target = tempfile::tempdir().unwrap();
        let bytes = std::fs::read(&file).unwrap();
        assert!(matches!(Store::restore(target.path(), &bytes, "bad bad bad bad"), Err(Error::BadCredentials)));
        let (restored, _) = Store::restore(target.path(), &bytes, "test passphrase").unwrap();
        assert_eq!(restored.list_diggers(None, 2026).unwrap().len(), 1);
        assert!(Store::restore(target.path(), &bytes, "test passphrase").is_err());
    }

    #[test]
    fn permissions_and_documents() {
        let (_dir, store) = new_store();
        let g = digger(&store);
        assert!(store
            .add_permission(Permission { digger_id: g.id, kind: LandKind::Private, state: "KY".into(), ..Default::default() }, None)
            .is_err());
        let p = store
            .add_permission(
                Permission {
                    digger_id: g.id,
                    kind: LandKind::Private,
                    landowner_name: Some("Earl".into()),
                    county: Some("Perry".into()),
                    state: "ky".into(),
                    ..Default::default()
                },
                Some(("permission.pdf".into(), "application/pdf".into(), b"%PDF-1.4 scan".to_vec())),
            )
            .unwrap();
        assert!(p.has_document && p.written);
        assert_eq!(store.permission_document(p.id).unwrap().2, b"%PDF-1.4 scan");
        let r = store.revoke_permission(p.id, "landowner sold farm").unwrap();
        assert!(r.revoked);
        assert_eq!(store.permissions(g.id).unwrap().len(), 1);
    }

    #[test]
    fn passphrase_change_and_recovery() {
        let (dir, mut store) = new_store();
        store.change_passphrase("test passphrase", "a better passphrase", KdfParams::fast()).unwrap();
        let rec = store.rotate_recovery_key("a better passphrase").unwrap();
        drop(store);
        assert!(Store::open(dir.path(), "test passphrase").is_err());
        let (_, via) = Store::open(dir.path(), &rec).unwrap();
        assert_eq!(via, SlotKind::Recovery);
    }
}
