//! Versioned, data-driven state rules.
//!
//! Each state's rules live in `rules/states/XX.json` (Apache-2.0) and are
//! embedded into the binary at build time. A state ginseng coordinator — or a
//! dealer acting on a coordinator's correction — can install a newer file;
//! it replaces the embedded one only when its `version` is newer.

pub mod form;

use crate::compliance::Severity;
use crate::dates::{MonthDay, Window};
use crate::error::{Error, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use form::FormLayout;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_rules.rs"));
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StateRules {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// Two-letter postal code.
    pub state: String,
    pub name: String,
    /// CalVer `YYYY.MM.PATCH`; a higher version supersedes a lower one.
    pub version: String,
    pub effective_from: NaiveDate,
    pub agency: Agency,
    pub verification: Verification,
    pub sources: Vec<Source>,
    pub season: Season,
    #[serde(default)]
    pub digger: DiggerRules,
    #[serde(default)]
    pub land: LandRules,
    #[serde(default)]
    pub plant: PlantRules,
    pub records: RecordRules,
    #[serde(default)]
    pub scale: ScaleRules,
    #[serde(default)]
    pub certification: CertificationRules,
    #[serde(default)]
    pub reporting: ReportingRules,
    #[serde(default)]
    pub dealer: DealerRules,
    #[serde(default)]
    pub out_of_state: OutOfStateRules,
    /// Per-check severity overrides, keyed by finding code.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub severity_overrides: BTreeMap<String, Severity>,
    /// Counties (or county-equivalents) for harvest-location pick lists.
    #[serde(default)]
    pub counties: Vec<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Agency {
    pub name: String,
    #[serde(default)]
    pub program: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    /// Confirmed by the state program (coordinator sign-off).
    Verified,
    /// Checked against primary sources by a maintainer.
    Reviewed,
    /// Compiled from public sources; not yet checked against the primary text.
    Draft,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Verification {
    pub status: VerificationStatus,
    pub last_reviewed: NaiveDate,
    #[serde(default)]
    pub reviewed_by: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub retrieved: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Season {
    /// When roots may be dug.
    pub harvest: Window,
    /// Start of the season year used for reports (defaults to `harvest.start`).
    #[serde(default)]
    pub season_start: Option<MonthDay>,
    /// When a dealer may buy uncertified green (fresh) roots from diggers.
    pub green_purchase: Vec<Window>,
    /// When a dealer may buy uncertified dry roots from diggers.
    pub dry_purchase: Vec<Window>,
    #[serde(default)]
    pub notes: Option<String>,
}

impl Season {
    pub fn start(&self) -> MonthDay {
        self.season_start.unwrap_or(self.harvest.start.base)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct DiggerRules {
    pub license_required: bool,
    pub license_label: Option<String>,
    pub min_age: Option<u32>,
    pub photo_id_required: bool,
    pub photo_id_copy_required: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Allowed,
    Permit,
    Prohibited,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct LandRules {
    pub landowner_permission_required: bool,
    pub written_permission_required: bool,
    /// Longest a written permission may run, if the state limits it.
    pub permission_max_days: Option<u32>,
    pub state_land: Access,
    pub national_forest: Access,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct PlantRules {
    pub min_age_years: u32,
    pub min_prongs: u32,
    pub plant_seeds: bool,
    /// Digger attests to the plant rules on the purchase record.
    pub attestation_required: bool,
    pub notes: Option<String>,
}

impl Default for PlantRules {
    fn default() -> Self {
        PlantRules { min_age_years: 5, min_prongs: 3, plant_seeds: true, attestation_required: true, notes: None }
    }
}

/// Fields a state requires on each purchase record.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RecordField {
    DiggerName,
    DiggerAddress,
    PhotoIdNumber,
    DiggerLicense,
    HarvestCounty,
    HarvestState,
    HarvestYear,
    HarvestMonth,
    RootType,
    Condition,
    Weight,
    Price,
    PurchaseDate,
    LandownerPermission,
    DiggerSignature,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RecordRules {
    pub retention_years: u32,
    /// Form layout id in `rules/forms/`.
    pub purchase_form: String,
    #[serde(default)]
    pub permission_form: Option<String>,
    /// Template for serial numbers: `{state}`, `{season}`, `{yy}`, `{seq:N}`.
    pub serial_format: String,
    /// Who issues purchase-record serial numbers.
    #[serde(default)]
    pub serial_source: SerialSource,
    pub required_fields: Vec<RecordField>,
    #[serde(default)]
    pub separate_green_and_dry_forms: bool,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SerialSource {
    /// Sangbook numbers records itself, per state and season.
    #[default]
    Dealer,
    /// The state issues blocks of form numbers that must be used in order.
    StateIssued,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct ScaleRules {
    pub legal_for_trade_required: bool,
    pub notes: Option<String>,
}

impl Default for ScaleRules {
    fn default() -> Self {
        ScaleRules { legal_for_trade_required: true, notes: None }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct CertificationRules {
    pub required_before_export: bool,
    pub certified_by: Option<String>,
    pub appointment_required: bool,
    /// Purchase records or certification due by this date after the season.
    pub deadline: Option<MonthDay>,
    /// Uncertified roots still held after this date need a weight receipt.
    pub weight_receipt_after: Option<MonthDay>,
    pub fee_note: Option<String>,
    /// How to submit records (e.g. scanned copies by email before the appointment).
    pub submission: Option<String>,
    /// Typical green-to-dry weight ratio used to estimate dried yield.
    pub drying_ratio: f64,
    pub notes: Option<String>,
}

impl Default for CertificationRules {
    fn default() -> Self {
        CertificationRules {
            required_before_export: true,
            certified_by: None,
            appointment_required: false,
            deadline: None,
            weight_receipt_after: None,
            fee_note: None,
            submission: None,
            drying_ratio: 3.0,
            notes: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Portal {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct ReportingRules {
    pub annual_report_due: Option<MonthDay>,
    pub annual_report_name: Option<String>,
    pub periodic: Option<String>,
    pub portal: Option<Portal>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct DealerRules {
    pub license_required: bool,
    pub license_label: Option<String>,
    pub license_expires: Option<MonthDay>,
    pub fee_note: Option<String>,
}

impl Default for DealerRules {
    fn default() -> Self {
        DealerRules { license_required: true, license_label: None, license_expires: None, fee_note: None }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct OutOfStateRules {
    pub origin_certificate_required: bool,
    pub keep_separate: bool,
    pub notes: Option<String>,
}

/// A problem found while validating a rules or form file.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Issue {
    pub level: IssueLevel,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IssueLevel {
    Error,
    Warning,
}

fn err(path: &str, message: impl Into<String>) -> Issue {
    Issue { level: IssueLevel::Error, path: path.into(), message: message.into() }
}
fn warn(path: &str, message: impl Into<String>) -> Issue {
    Issue { level: IssueLevel::Warning, path: path.into(), message: message.into() }
}

/// Parses `YYYY.MM.PATCH` (or any dotted numeric version) for comparison.
pub fn parse_version(v: &str) -> Option<Vec<u64>> {
    let parts: Option<Vec<u64>> = v.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| !p.is_empty())
}

pub fn version_newer(a: &str, b: &str) -> bool {
    match (parse_version(a), parse_version(b)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

impl StateRules {
    pub fn parse(json: &str) -> Result<Self> {
        serde_json::from_str(json).map_err(|e| Error::Rules(format!("{e}")))
    }

    /// Semantic checks beyond the JSON shape.
    pub fn validate(&self, forms: &BTreeMap<String, FormLayout>) -> Vec<Issue> {
        let mut out = Vec::new();
        if self.state.len() != 2 || !self.state.chars().all(|c| c.is_ascii_uppercase()) {
            out.push(err("state", "use the two-letter postal code, e.g. KY"));
        }
        match parse_version(&self.version) {
            Some(v) if v.len() == 3 => {}
            _ => out.push(err("version", "use CalVer YYYY.MM.PATCH, e.g. 2026.12.0")),
        }
        if self.sources.is_empty() {
            out.push(err("sources", "cite at least one primary source"));
        }
        for (i, s) in self.sources.iter().enumerate() {
            if !s.url.starts_with("https://") && !s.url.starts_with("http://") {
                out.push(err(&format!("sources[{i}].url"), "must be an http(s) URL"));
            }
        }
        if self.season.green_purchase.is_empty() && self.season.dry_purchase.is_empty() {
            out.push(err("season", "give at least one green or dry purchase window"));
        }
        for (i, w) in self.season.green_purchase.iter().enumerate() {
            if !w.contains(self.season.harvest.start.resolve(2024)) && !self.season.harvest.contains(w.start.resolve(2024)) {
                out.push(warn(&format!("season.green_purchase[{i}]"), "green buying window does not overlap the harvest season"));
            }
        }
        if !forms.contains_key(&self.records.purchase_form) {
            out.push(err("records.purchase_form", format!("no form layout `{}` in rules/forms", self.records.purchase_form)));
        }
        if let Some(pf) = &self.records.permission_form {
            if !forms.contains_key(pf) {
                out.push(err("records.permission_form", format!("no form layout `{pf}` in rules/forms")));
            }
        }
        if !self.records.serial_format.contains("{seq") {
            out.push(err("records.serial_format", "must contain a {seq} or {seq:N} placeholder"));
        }
        if self.records.retention_years == 0 || self.records.retention_years > 50 {
            out.push(err("records.retention_years", "must be between 1 and 50"));
        }
        if !(1.5..=6.0).contains(&self.certification.drying_ratio) {
            out.push(warn("certification.drying_ratio", "green:dry ratios are usually between 2.5 and 4"));
        }
        if self.plant.min_prongs > 6 {
            out.push(err("plant.min_prongs", "ginseng plants rarely exceed 5 prongs"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for c in &self.counties {
            if !seen.insert(c.to_lowercase()) {
                out.push(err("counties", format!("`{c}` is listed twice")));
            }
        }
        if self.counties.is_empty() {
            out.push(warn("counties", "no county list; harvest county will be free text"));
        }
        out
    }

    /// Formats a serial number from the state's template.
    pub fn format_serial(&self, season: i32, seq: i64) -> String {
        format_serial(&self.records.serial_format, &self.state, season, seq)
    }
}

pub fn format_serial(template: &str, state: &str, season: i32, seq: i64) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let token = &rest[open + 1..open + close];
        match token.split_once(':') {
            Some(("seq", w)) => {
                let width: usize = w.parse().unwrap_or(1);
                out.push_str(&format!("{seq:0width$}"));
            }
            _ => match token {
                "seq" => out.push_str(&seq.to_string()),
                "state" => out.push_str(state),
                "season" => out.push_str(&season.to_string()),
                "yy" => out.push_str(&format!("{:02}", season % 100)),
                other => {
                    out.push('{');
                    out.push_str(other);
                    out.push('}');
                }
            },
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Embedded,
    Installed,
}

#[derive(Debug, Clone, Serialize)]
pub struct RulesSummary {
    pub state: String,
    pub name: String,
    pub version: String,
    pub embedded_version: Option<String>,
    pub origin: Origin,
    pub verification: VerificationStatus,
    pub last_reviewed: NaiveDate,
    pub agency: String,
    pub harvest: String,
    pub green_purchase: Vec<String>,
    pub dry_purchase: Vec<String>,
    pub retention_years: u32,
}

#[derive(Debug, Clone)]
struct Loaded {
    rules: StateRules,
    origin: Origin,
    embedded_version: Option<String>,
}

/// All known state rules and form layouts.
#[derive(Debug, Clone)]
pub struct RulesRegistry {
    states: BTreeMap<String, Loaded>,
    forms: BTreeMap<String, FormLayout>,
    install_dir: Option<PathBuf>,
}

impl RulesRegistry {
    /// The rules compiled into this build.
    pub fn embedded() -> Result<Self> {
        let mut forms = BTreeMap::new();
        for (name, json) in embedded::EMBEDDED_FORMS {
            let f: FormLayout = serde_json::from_str(json).map_err(|e| Error::Rules(format!("forms/{name}: {e}")))?;
            forms.insert(f.id.clone(), f);
        }
        let mut states = BTreeMap::new();
        for (name, json) in embedded::EMBEDDED_STATES {
            let r = StateRules::parse(json).map_err(|e| Error::Rules(format!("states/{name}: {e}")))?;
            let v = r.version.clone();
            states.insert(r.state.clone(), Loaded { rules: r, origin: Origin::Embedded, embedded_version: Some(v) });
        }
        Ok(RulesRegistry { states, forms, install_dir: None })
    }

    /// Embedded rules plus any newer files installed in `dir`.
    pub fn with_installed(dir: &Path) -> Result<Self> {
        let mut reg = Self::embedded()?;
        reg.install_dir = Some(dir.to_path_buf());
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
            paths.sort();
            for p in paths.iter().filter(|p| p.extension().is_some_and(|e| e == "json")) {
                match std::fs::read_to_string(p).map_err(Error::from).and_then(|s| StateRules::parse(&s)) {
                    Ok(r) => {
                        let newer = reg
                            .states
                            .get(&r.state)
                            .and_then(|l| l.embedded_version.clone())
                            .is_none_or(|ev| version_newer(&r.version, &ev));
                        if newer && !r.validate(&reg.forms).iter().any(|i| i.level == IssueLevel::Error) {
                            let ev = reg.states.get(&r.state).and_then(|l| l.embedded_version.clone());
                            reg.states.insert(r.state.clone(), Loaded { rules: r, origin: Origin::Installed, embedded_version: ev });
                        } else {
                            log::warn!("ignoring installed rules {} (older than built-in or invalid)", p.display());
                        }
                    }
                    Err(e) => log::warn!("ignoring installed rules {}: {e}", p.display()),
                }
            }
        }
        Ok(reg)
    }

    pub fn get(&self, state: &str) -> Option<&StateRules> {
        self.states.get(&state.to_ascii_uppercase()).map(|l| &l.rules)
    }

    pub fn require(&self, state: &str) -> Result<&StateRules> {
        self.get(state).ok_or_else(|| Error::Rules(format!("no rules for state `{state}`")))
    }

    pub fn form(&self, id: &str) -> Option<&FormLayout> {
        self.forms.get(id)
    }

    pub fn forms(&self) -> &BTreeMap<String, FormLayout> {
        &self.forms
    }

    pub fn states(&self) -> impl Iterator<Item = &StateRules> {
        self.states.values().map(|l| &l.rules)
    }

    pub fn summaries(&self) -> Vec<RulesSummary> {
        self.states
            .values()
            .map(|l| {
                let r = &l.rules;
                RulesSummary {
                    state: r.state.clone(),
                    name: r.name.clone(),
                    version: r.version.clone(),
                    embedded_version: l.embedded_version.clone(),
                    origin: l.origin,
                    verification: r.verification.status,
                    last_reviewed: r.verification.last_reviewed,
                    agency: r.agency.name.clone(),
                    harvest: r.season.harvest.label(),
                    green_purchase: r.season.green_purchase.iter().map(|w| w.label()).collect(),
                    dry_purchase: r.season.dry_purchase.iter().map(|w| w.label()).collect(),
                    retention_years: r.records.retention_years,
                }
            })
            .collect()
    }

    pub fn summary(&self, state: &str) -> Option<RulesSummary> {
        self.summaries().into_iter().find(|s| s.state.eq_ignore_ascii_case(state))
    }

    /// Validates and installs a rules file, returning its summary.
    pub fn install(&mut self, json: &str) -> Result<RulesSummary> {
        let r = StateRules::parse(json)?;
        let issues = r.validate(&self.forms);
        if let Some(e) = issues.iter().find(|i| i.level == IssueLevel::Error) {
            return Err(Error::Rules(format!("{}: {}", e.path, e.message)));
        }
        if let Some(current) = self.get(&r.state) {
            if !version_newer(&r.version, &current.version) {
                return Err(Error::Rules(format!(
                    "version {} is not newer than the {} rules in use ({})",
                    r.version, r.state, current.version
                )));
            }
        }
        if let Some(dir) = &self.install_dir {
            std::fs::create_dir_all(dir)?;
            std::fs::write(dir.join(format!("{}.json", r.state)), json)?;
        }
        let ev = self.states.get(&r.state).and_then(|l| l.embedded_version.clone());
        let state = r.state.clone();
        self.states.insert(state.clone(), Loaded { rules: r, origin: Origin::Installed, embedded_version: ev });
        Ok(self.summary(&state).expect("just inserted"))
    }

    /// Removes an installed file and falls back to the built-in rules.
    pub fn reset(&mut self, state: &str) -> Result<()> {
        let state = state.to_ascii_uppercase();
        if let Some(dir) = &self.install_dir {
            let p = dir.join(format!("{state}.json"));
            if p.exists() {
                std::fs::remove_file(p)?;
            }
        }
        let fresh = Self::embedded()?;
        match fresh.states.get(&state) {
            Some(l) => {
                self.states.insert(state, l.clone());
            }
            None => {
                self.states.remove(&state);
            }
        }
        Ok(())
    }
}

/// Validates every state and form file in a `rules/` directory (used by the CLI and CI).
pub fn validate_dir(dir: &Path) -> Result<Vec<(String, Vec<Issue>)>> {
    let mut forms = BTreeMap::new();
    let mut report = Vec::new();
    let read_jsons = |sub: &str| -> Result<Vec<(String, String)>> {
        let mut v = Vec::new();
        for e in std::fs::read_dir(dir.join(sub))? {
            let p = e?.path();
            if p.extension().is_some_and(|x| x == "json") {
                v.push((format!("{sub}/{}", p.file_name().unwrap().to_string_lossy()), std::fs::read_to_string(&p)?));
            }
        }
        v.sort();
        Ok(v)
    };
    for (name, json) in read_jsons("forms")? {
        match serde_json::from_str::<FormLayout>(&json) {
            Ok(f) => {
                let issues = f.validate();
                if !name.ends_with(&format!("{}.json", f.id)) {
                    report.push((name.clone(), vec![err("id", format!("file name should be {}.json", f.id))]));
                }
                report.push((name, issues));
                forms.insert(f.id.clone(), f);
            }
            Err(e) => report.push((name, vec![err("", e.to_string())])),
        }
    }
    for (name, json) in read_jsons("states")? {
        match StateRules::parse(&json) {
            Ok(r) => {
                let mut issues = r.validate(&forms);
                if !name.ends_with(&format!("/{}.json", r.state)) {
                    issues.push(err("state", format!("file name should be {}.json", r.state)));
                }
                report.push((name, issues));
            }
            Err(e) => report.push((name, vec![err("", e.to_string())])),
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_rules_load_and_validate() {
        let reg = RulesRegistry::embedded().expect("embedded rules parse");
        assert!(reg.states().count() >= 19, "all 19 export states ship");
        for r in reg.states() {
            let errors: Vec<_> = r.validate(reg.forms()).into_iter().filter(|i| i.level == IssueLevel::Error).collect();
            assert!(errors.is_empty(), "{}: {:?}", r.state, errors);
        }
        let ky = reg.get("ky").unwrap();
        assert_eq!(ky.name, "Kentucky");
        assert_eq!(ky.records.retention_years, 5);
    }

    #[test]
    fn rules_dir_validates_clean() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules");
        for (file, issues) in validate_dir(&dir).unwrap() {
            let errors: Vec<_> = issues.iter().filter(|i| i.level == IssueLevel::Error).collect();
            assert!(errors.is_empty(), "{file}: {errors:?}");
        }
    }

    #[test]
    fn serials() {
        assert_eq!(format_serial("{state}-{season}-{seq:06}", "KY", 2026, 42), "KY-2026-000042");
        assert_eq!(format_serial("{yy}{seq:5}", "IN", 2026, 7), "2600007");
        assert_eq!(format_serial("{seq}", "IN", 2026, 7), "7");
        assert_eq!(format_serial("X{nope}", "IN", 2026, 7), "X{nope}");
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(version_newer("2026.12.1", "2026.12.0"));
        assert!(version_newer("2026.12.0", "2026.9.4"));
        assert!(!version_newer("2026.12.0", "2026.12.0"));
        assert!(!version_newer("draft", "2026.12.0"));
    }

    #[test]
    fn install_requires_newer_valid_version() {
        let tmp = tempfile::tempdir().unwrap();
        let mut reg = RulesRegistry::with_installed(tmp.path()).unwrap();
        let mut ky = reg.get("KY").unwrap().clone();
        let same = serde_json::to_string(&ky).unwrap();
        assert!(reg.install(&same).is_err(), "same version refused");
        ky.version = "2099.1.0".into();
        ky.records.retention_years = 6;
        let summary = reg.install(&serde_json::to_string(&ky).unwrap()).unwrap();
        assert_eq!(summary.origin, Origin::Installed);
        assert_eq!(reg.get("KY").unwrap().records.retention_years, 6);
        // Survives a reload from disk.
        let reloaded = RulesRegistry::with_installed(tmp.path()).unwrap();
        assert_eq!(reloaded.get("KY").unwrap().version, "2099.1.0");
        reg.reset("KY").unwrap();
        assert_eq!(reg.get("KY").unwrap().records.retention_years, 5);
        let mut bad = ky.clone();
        bad.version = "2100.1.0".into();
        bad.records.purchase_form = "missing".into();
        assert!(reg.install(&serde_json::to_string(&bad).unwrap()).is_err());
    }
}
