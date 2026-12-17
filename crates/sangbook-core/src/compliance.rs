//! Purchase checks run live at the buying table.
//!
//! Every check produces a [`Finding`]. Blocking findings stop a purchase from
//! being recorded unless they are overridable and the dealer gives a written
//! reason, which is stored with the purchase and in the audit log.

use crate::dates::{age_on, season_for, Window};
use crate::model::{Condition, DealerProfile, Digger, LandKind, Override, Permission, PurchaseDraft, WeightSource};
use crate::rules::{Access, RecordField, StateRules, VerificationStatus};
use crate::scale::ScaleConfig;
use crate::units;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warn,
    Block,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Finding {
    pub code: String,
    pub severity: Severity,
    pub title: String,
    pub detail: String,
    /// A blocking finding the dealer may override with a written reason.
    pub overridable: bool,
    /// Where in the rules file this comes from, e.g. `season.dry_purchase`.
    #[serde(default)]
    pub rule: Option<String>,
}

pub struct CheckInput<'a> {
    pub rules: &'a StateRules,
    pub dealer: &'a DealerProfile,
    pub digger: Option<&'a Digger>,
    pub permission: Option<&'a Permission>,
    pub scale: &'a ScaleConfig,
    pub draft: &'a PurchaseDraft,
    /// Date of the purchase.
    pub on: NaiveDate,
    /// Today's date (purchases cannot be in the future).
    pub today: NaiveDate,
    /// State-issued form numbers left, when the state issues them.
    pub serials_left: Option<i64>,
}

struct Out<'a> {
    rules: &'a StateRules,
    list: Vec<Finding>,
}

impl Out<'_> {
    fn add(
        &mut self,
        code: &str,
        severity: Severity,
        overridable: bool,
        rule: Option<&str>,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) {
        let severity = self.rules.severity_overrides.get(code).copied().unwrap_or(severity);
        self.list.push(Finding {
            code: code.to_string(),
            severity,
            title: title.into(),
            detail: detail.into(),
            overridable: overridable || severity != Severity::Block,
            rule: rule.map(str::to_string),
        });
    }
    fn block(&mut self, code: &str, overridable: bool, rule: Option<&str>, title: impl Into<String>, detail: impl Into<String>) {
        self.add(code, Severity::Block, overridable, rule, title, detail);
    }
    fn warn(&mut self, code: &str, rule: Option<&str>, title: impl Into<String>, detail: impl Into<String>) {
        self.add(code, Severity::Warn, true, rule, title, detail);
    }
    fn info(&mut self, code: &str, rule: Option<&str>, title: impl Into<String>, detail: impl Into<String>) {
        self.add(code, Severity::Info, true, rule, title, detail);
    }
}

fn fmt_date(d: NaiveDate) -> String {
    d.format("%b %-d, %Y").to_string()
}

fn blank(s: &str) -> bool {
    s.trim().is_empty()
}

fn blank_opt(s: &Option<String>) -> bool {
    s.as_deref().is_none_or(blank)
}

pub fn check(input: &CheckInput) -> Vec<Finding> {
    let r = input.rules;
    let d = input.draft;
    let on = input.on;
    let mut out = Out { rules: r, list: Vec::new() };
    // Season-window findings stay overridable until a state signs off on its rules.
    let soft = r.verification.status != VerificationStatus::Verified;
    let agency = r.agency.program.clone().unwrap_or_else(|| r.agency.name.clone());

    if on > input.today {
        out.block("DATE_IN_FUTURE", false, None, "Purchase date is in the future", format!("{} is after today.", fmt_date(on)));
    }

    match input.serials_left {
        Some(0) => out.block(
            "NO_FORM_NUMBERS",
            false,
            Some("records.serial_source"),
            format!("No {} form numbers left", r.state),
            format!("Add the next block of serial-numbered forms {agency} issued you in Settings → Forms."),
        ),
        Some(n) if n <= 5 => out.info(
            "FORM_NUMBERS_LOW",
            Some("records.serial_source"),
            format!("{n} form number(s) left"),
            format!("Request more serial-numbered forms from {agency}."),
        ),
        _ => {}
    }

    // Dealer license.
    if r.dealer.license_required && blank(&input.dealer.license_no) {
        out.block(
            "DEALER_LICENSE_MISSING",
            false,
            Some("dealer.license_required"),
            "Your dealer license number is missing",
            "Add it in Settings → Dealer profile before buying.",
        );
    }
    if let Some(exp) = input.dealer.license_expires {
        if exp < on {
            out.block(
                "DEALER_LICENSE_EXPIRED",
                false,
                Some("dealer.license_expires"),
                "Your dealer license has expired",
                format!("It expired {}. Renew with {agency} and update your profile.", fmt_date(exp)),
            );
        } else if (exp - on).num_days() <= 30 {
            out.info(
                "DEALER_LICENSE_EXPIRING",
                Some("dealer.license_expires"),
                "Dealer license expires soon",
                format!("Your license expires {}.", fmt_date(exp)),
            );
        }
    }

    // Buying window for this condition.
    let (windows, rule_path): (&[Window], &str) = match d.condition {
        Condition::Green => (&r.season.green_purchase, "season.green_purchase"),
        Condition::Dry => (&r.season.dry_purchase, "season.dry_purchase"),
    };
    let cond = d.condition.label().to_lowercase();
    if windows.is_empty() {
        out.block(
            "NO_BUYING_WINDOW",
            soft,
            Some(rule_path),
            format!("{} does not allow buying {cond} roots from diggers", r.name),
            format!("The {} rules give no buying window for {cond} roots.", r.name),
        );
    } else if let Some(open) = windows.iter().find(|w| w.contains(on)) {
        if let Some(close) = open.closes_on(on) {
            let left = (close - on).num_days();
            if left <= 14 {
                out.info(
                    "WINDOW_CLOSING",
                    Some(rule_path),
                    format!("Buying window for {cond} roots closes {}", fmt_date(close)),
                    format!("{left} day(s) left. Plan certification or a weight receipt for roots you still hold."),
                );
            }
        }
    } else {
        let next = windows.iter().map(|w| w.next_opening(on)).min().expect("non-empty");
        let spans = windows.iter().map(|w| w.label()).collect::<Vec<_>>().join("; ");
        out.block(
            "OUTSIDE_BUYING_WINDOW",
            soft,
            Some(rule_path),
            format!("{} season is closed for {cond} roots", r.name),
            format!("{} dealers may buy {cond} roots {spans}. Next opening: {}.", r.name, fmt_date(next)),
        );
    }

    // Harvest year and month.
    let season = season_for(on, r.season.start());
    if d.harvest_year > season || d.harvest_year > on.year() {
        out.block(
            "HARVEST_YEAR_FUTURE",
            false,
            None,
            "Harvest year is in the future",
            format!("Harvest year {} is after the current season ({season}).", d.harvest_year),
        );
    } else if d.harvest_year < 1990 {
        out.block(
            "HARVEST_YEAR_INVALID",
            false,
            None,
            "Harvest year looks wrong",
            format!("{} is not a plausible harvest year.", d.harvest_year),
        );
    } else if d.harvest_year < season {
        if d.condition == Condition::Green {
            out.block(
                "GREEN_FROM_PRIOR_SEASON",
                true,
                Some("season.harvest"),
                "Green roots from a past season",
                format!("Green roots dug in {} should not still be fresh in the {season} season. Check the harvest year.", d.harvest_year),
            );
        } else {
            out.warn(
                "PRIOR_SEASON_ROOTS",
                None,
                "Roots from a past season",
                format!(
                    "Dug in {}. Roots held over a season usually need a state weight receipt or certificate; record it in the notes.",
                    d.harvest_year
                ),
            );
        }
    }
    if let Some(m) = d.harvest_month {
        if !(1..=12).contains(&m) {
            out.block("HARVEST_MONTH_INVALID", false, None, "Harvest month is invalid", format!("{m} is not a month."));
        } else {
            let first = NaiveDate::from_ymd_opt(d.harvest_year, m, 1).expect("date");
            let last = first.checked_add_months(chrono::Months::new(1)).and_then(|x| x.pred_opt()).expect("date");
            if first > on {
                out.block(
                    "HARVEST_AFTER_PURCHASE",
                    false,
                    None,
                    "Harvest month is after the purchase date",
                    "Roots cannot be bought before they were dug.",
                );
            } else if d.harvest_state.eq_ignore_ascii_case(&r.state) {
                let in_season = first.iter_days().take_while(|x| *x <= last).any(|x| r.season.harvest.contains(x));
                if !in_season {
                    out.block(
                        "HARVESTED_OUT_OF_SEASON",
                        soft,
                        Some("season.harvest"),
                        "Dug outside the harvest season",
                        format!("{} digging season is {}; the digger reports {}.", r.name, r.season.harvest.label(), first.format("%B %Y")),
                    );
                }
            }
        }
    }

    // Required record fields.
    let digger = input.digger;
    for field in &r.records.required_fields {
        let missing = match field {
            RecordField::DiggerName => digger.is_none_or(|g| blank(&g.first_name) || blank(&g.last_name)),
            RecordField::DiggerAddress => digger.is_none_or(|g| blank(&g.street) || blank(&g.city) || blank(&g.state)),
            RecordField::PhotoIdNumber => digger.is_none_or(|g| blank_opt(&g.id_number)),
            RecordField::DiggerLicense => digger.is_none_or(|g| blank_opt(&g.license_no)) && d.land_kind != LandKind::Own,
            RecordField::HarvestCounty => blank_opt(&d.harvest_county),
            RecordField::HarvestState => blank(&d.harvest_state),
            RecordField::HarvestMonth => d.harvest_month.is_none(),
            RecordField::Price => d.price_per_lb_cents.is_none(),
            RecordField::LandownerPermission => d.land_kind == LandKind::Private && d.permission_id.is_none(),
            RecordField::HarvestYear
            | RecordField::RootType
            | RecordField::Condition
            | RecordField::Weight
            | RecordField::PurchaseDate
            | RecordField::DiggerSignature => false,
        };
        if missing {
            let (code, label) = match field {
                RecordField::DiggerName => ("MISSING_DIGGER_NAME", "Digger's full name"),
                RecordField::DiggerAddress => ("MISSING_DIGGER_ADDRESS", "Digger's address"),
                RecordField::PhotoIdNumber => ("MISSING_PHOTO_ID", "Photo ID number"),
                RecordField::DiggerLicense => ("MISSING_DIGGER_LICENSE", "Digger's harvest license or permit number"),
                RecordField::HarvestCounty => ("MISSING_HARVEST_COUNTY", "County of harvest"),
                RecordField::HarvestState => ("MISSING_HARVEST_STATE", "State of harvest"),
                RecordField::HarvestMonth => ("MISSING_HARVEST_MONTH", "Month harvested"),
                RecordField::Price => ("MISSING_PRICE", "Price paid"),
                RecordField::LandownerPermission => ("MISSING_PERMISSION", "Landowner permission"),
                _ => ("MISSING_FIELD", "A required field"),
            };
            out.block(
                code,
                *field == RecordField::Price,
                Some("records.required_fields"),
                format!("{label} is required"),
                format!("{} purchase records must include this.", r.name),
            );
        }
    }

    // Digger identity.
    match digger {
        None => out.block("NO_DIGGER", false, None, "No digger selected", "Scan the digger's ID or pick them from the list."),
        Some(g) => {
            if r.digger.photo_id_required && blank_opt(&g.id_number) && !r.records.required_fields.contains(&RecordField::PhotoIdNumber) {
                out.block(
                    "MISSING_PHOTO_ID",
                    false,
                    Some("digger.photo_id_required"),
                    "Photo ID number is required",
                    "Scan or type the number from the digger's government photo ID.",
                );
            }
            if let Some(exp) = g.id_expires {
                if exp < on {
                    out.block(
                        "ID_EXPIRED",
                        true,
                        Some("digger.photo_id_required"),
                        "Digger's ID has expired",
                        format!("The ID on file expired {}. Ask for a current photo ID.", fmt_date(exp)),
                    );
                }
            }
            if let Some(min) = r.digger.min_age {
                match g.dob {
                    Some(dob) if age_on(dob, on) < min as i32 => out.block(
                        "DIGGER_UNDERAGE",
                        false,
                        Some("digger.min_age"),
                        "Digger is under the minimum age",
                        format!("{} requires diggers to be at least {min}.", r.name),
                    ),
                    None => out.warn(
                        "DOB_MISSING",
                        Some("digger.min_age"),
                        "Date of birth not recorded",
                        format!("{} has a minimum digger age of {min}.", r.name),
                    ),
                    _ => {}
                }
            }
            if r.digger.license_required && d.land_kind != LandKind::Own {
                let label = r.digger.license_label.clone().unwrap_or_else(|| "harvest license".into());
                if blank_opt(&g.license_no) && !r.records.required_fields.contains(&RecordField::DiggerLicense) {
                    out.block(
                        "MISSING_DIGGER_LICENSE",
                        true,
                        Some("digger.license_required"),
                        format!("Digger needs a {label}"),
                        format!("{} requires diggers to hold a {label}. Record the number on the digger's profile.", r.name),
                    );
                } else if let Some(exp) = g.license_expires {
                    if exp < on {
                        out.block(
                            "DIGGER_LICENSE_EXPIRED",
                            true,
                            Some("digger.license_required"),
                            format!("Digger's {label} has expired"),
                            format!("It expired {}.", fmt_date(exp)),
                        );
                    }
                }
            }
        }
    }

    // Where the roots were dug.
    let harvest_date_hint = on;
    match d.land_kind {
        LandKind::Private => {
            if r.land.landowner_permission_required {
                match input.permission {
                    None => {
                        if !r.records.required_fields.contains(&RecordField::LandownerPermission) {
                            out.block(
                                "MISSING_PERMISSION",
                                !r.land.written_permission_required,
                                Some("land.landowner_permission_required"),
                                "Landowner permission is required",
                                "Attach the landowner's permission to the digger's profile, or mark the roots as from the digger's own land.",
                            );
                        }
                    }
                    Some(p) => check_permission(&mut out, r, d, p, harvest_date_hint),
                }
            }
        }
        LandKind::Own => out.info("OWN_LAND", None, "Dug on the digger's own land", "Keep proof of ownership on file if the state asks."),
        LandKind::Public => {
            let closed = r.land.state_land == Access::Prohibited && r.land.national_forest == Access::Prohibited;
            if closed {
                out.block(
                    "PUBLIC_LAND_CLOSED",
                    true,
                    Some("land"),
                    format!("Public land in {} is closed to digging", r.name),
                    r.land.notes.clone().unwrap_or_else(|| "State and national forest land are closed to ginseng harvest.".into()),
                );
            } else {
                match input.permission {
                    Some(p) if p.kind == LandKind::Public && !blank_opt(&p.permit_no) => {
                        check_permission(&mut out, r, d, p, harvest_date_hint)
                    }
                    _ => out.block(
                        "PUBLIC_LAND_PERMIT_MISSING",
                        true,
                        Some("land"),
                        "Public land permit not on file",
                        "Record the digger's permit (e.g. a national forest ginseng permit) on their profile.",
                    ),
                }
            }
        }
    }

    // Origin.
    if !d.harvest_state.is_empty() && !d.harvest_state.eq_ignore_ascii_case(&r.state) {
        if r.out_of_state.origin_certificate_required && blank_opt(&d.origin_certificate) {
            out.block(
                "ORIGIN_CERTIFICATE_MISSING",
                soft,
                Some("out_of_state.origin_certificate_required"),
                format!("Roots from {} need that state's certificate", d.harvest_state.to_uppercase()),
                format!("{} does not accept ginseng dug in another state unless the state of origin has certified it. Enter the certificate number.", r.name),
            );
        } else {
            out.info(
                "OUT_OF_STATE",
                Some("out_of_state"),
                "Out-of-state roots",
                if r.out_of_state.keep_separate {
                    "Keep these roots physically separate from in-state roots."
                } else {
                    "These roots will be reported under their state of origin."
                },
            );
        }
    } else if let Some(county) = d.harvest_county.as_deref().filter(|c| !blank(c)) {
        if !r.counties.is_empty() && !r.counties.iter().any(|c| c.eq_ignore_ascii_case(county.trim())) {
            out.warn(
                "UNKNOWN_COUNTY",
                Some("counties"),
                format!("“{county}” is not a {} county", r.name),
                "Check the spelling; reports group weights by county.",
            );
        }
    }

    // Weight and scale.
    if d.weight_mg <= 0 {
        out.block("WEIGHT_INVALID", false, None, "No weight", "Place the roots on the scale or enter the weight.");
    } else {
        if d.weight_mg > units::lb_to_mg(50.0) {
            out.warn(
                "LARGE_LOT",
                None,
                "Unusually large lot",
                format!("{} from one digger. Double-check the reading.", units::format_lb(d.weight_mg)),
            );
        }
        match d.weight_source {
            WeightSource::Manual => {
                if r.scale.legal_for_trade_required {
                    out.warn(
                        "MANUAL_WEIGHT",
                        Some("scale.legal_for_trade_required"),
                        "Weight typed by hand",
                        "Confirm it was read from a legal-for-trade scale.",
                    );
                }
            }
            WeightSource::Scale => {
                if d.scale_stable == Some(false) {
                    out.block(
                        "WEIGHT_UNSTABLE",
                        true,
                        None,
                        "Scale reading was not stable",
                        "Wait for the stable indicator and capture again.",
                    );
                }
                if r.scale.legal_for_trade_required && !input.scale.legal_for_trade {
                    out.block(
                        "SCALE_NOT_LEGAL_FOR_TRADE",
                        true,
                        Some("scale.legal_for_trade_required"),
                        "Scale is not marked legal-for-trade",
                        format!("{} requires a legal-for-trade scale. Record its NTEP certificate in Settings → Scale.", r.name),
                    );
                }
            }
        }
        if let Some(exp) = input.scale.inspection_expires {
            if exp < on {
                out.warn(
                    "SCALE_INSPECTION_DUE",
                    Some("scale"),
                    "Scale inspection has lapsed",
                    format!("The seal/inspection on file expired {}.", fmt_date(exp)),
                );
            }
        }
    }

    // Plant rules attestation.
    if r.plant.attestation_required && !d.attested {
        out.block(
            "ATTESTATION_MISSING",
            true,
            Some("plant"),
            "Digger has not confirmed the plant rules",
            format!(
                "Ask the digger to confirm the roots came from plants at least {} years old with {} or more prongs{}.",
                r.plant.min_age_years,
                r.plant.min_prongs,
                if r.plant.plant_seeds { ", and that the berries were planted" } else { "" }
            ),
        );
    }

    // Price.
    match d.price_per_lb_cents {
        None if !r.records.required_fields.contains(&RecordField::Price) => {
            out.warn("PRICE_MISSING", None, "No price entered", "The receipt will show no total.")
        }
        Some(p) if p <= 0 => out.block("PRICE_INVALID", false, None, "Price must be positive", ""),
        Some(p) if p > 300_000 => out.warn(
            "PRICE_UNUSUAL",
            None,
            "Price looks high",
            format!("{} per lb is far above typical wild prices.", units::format_money(p)),
        ),
        _ => {}
    }

    if r.verification.status == VerificationStatus::Draft {
        out.info(
            "RULES_DRAFT",
            None,
            format!("{} rules are a draft (v{})", r.name, r.version),
            format!(
                "Compiled from public sources and last reviewed {}. Confirm dates with {agency}.",
                fmt_date(r.verification.last_reviewed)
            ),
        );
    }

    out.list.sort_by_key(|f| std::cmp::Reverse(f.severity));
    out.list
}

fn check_permission(out: &mut Out, r: &StateRules, d: &PurchaseDraft, p: &Permission, on: NaiveDate) {
    if p.digger_id != d.digger_id {
        out.block(
            "PERMISSION_OTHER_DIGGER",
            false,
            None,
            "Permission belongs to another digger",
            "Pick a permission from this digger's profile.",
        );
        return;
    }
    if p.revoked {
        out.block("PERMISSION_REVOKED", false, Some("land"), "Landowner permission was revoked", p.summary());
        return;
    }
    if !p.covers(on) {
        let span = match (p.valid_from, p.valid_to) {
            (Some(a), Some(b)) => format!("{} – {}", fmt_date(a), fmt_date(b)),
            (None, Some(b)) => format!("until {}", fmt_date(b)),
            (Some(a), None) => format!("from {}", fmt_date(a)),
            (None, None) => String::new(),
        };
        out.block(
            "PERMISSION_EXPIRED",
            true,
            Some("land"),
            "Permission does not cover this date",
            format!("{} is valid {span}.", p.summary()),
        );
    }
    if r.land.written_permission_required && p.kind == LandKind::Private && !p.written {
        out.block(
            "PERMISSION_NOT_WRITTEN",
            true,
            Some("land.written_permission_required"),
            format!("{} requires written permission", r.name),
            "Record that you have seen the signed permission, or attach a scan.",
        );
    }
    if let (Some(max), Some(from), Some(to)) = (r.land.permission_max_days, p.valid_from, p.valid_to) {
        if (to - from).num_days() > max as i64 {
            out.warn(
                "PERMISSION_TOO_LONG",
                Some("land.permission_max_days"),
                "Permission runs longer than the state allows",
                format!("{} limits written permission to {max} days.", r.name),
            );
        }
    }
    if let (Some(pc), Some(hc)) = (p.county.as_deref(), d.harvest_county.as_deref()) {
        if !pc.trim().eq_ignore_ascii_case(hc.trim()) {
            out.warn(
                "PERMISSION_COUNTY_MISMATCH",
                None,
                "Permission is for a different county",
                format!("The permission covers {pc} County; the roots are recorded from {hc} County."),
            );
        }
    }
}

/// Blocking findings that still stand after the dealer's overrides.
pub fn unresolved<'a>(findings: &'a [Finding], overrides: &[Override]) -> Vec<&'a Finding> {
    findings
        .iter()
        .filter(|f| f.severity == Severity::Block)
        .filter(|f| !(f.overridable && overrides.iter().any(|o| o.code == f.code && o.reason.trim().len() >= 5)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RootType;
    use crate::rules::RulesRegistry;
    use crate::scale::ScaleMode;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn fixture() -> (StateRules, DealerProfile, Digger, Permission, ScaleConfig, PurchaseDraft) {
        let rules = RulesRegistry::embedded().unwrap().get("KY").unwrap().clone();
        let dealer = DealerProfile {
            business_name: "Ridge Root Buyers".into(),
            license_state: "KY".into(),
            license_no: "KY-D-0042".into(),
            license_expires: Some(d(2027, 8, 31)),
            ..Default::default()
        };
        let digger = Digger {
            id: 1,
            first_name: "Jane".into(),
            last_name: "Digger".into(),
            street: "100 Hollow Rd".into(),
            city: "Hazard".into(),
            state: "KY".into(),
            zip: "41701".into(),
            id_number: Some("K12345678".into()),
            id_expires: Some(d(2030, 10, 15)),
            dob: Some(d(1984, 10, 15)),
            ..Default::default()
        };
        let permission = Permission {
            id: 7,
            digger_id: 1,
            kind: LandKind::Private,
            landowner_name: Some("Earl Combs".into()),
            county: Some("Perry".into()),
            state: "KY".into(),
            valid_from: Some(d(2026, 9, 1)),
            valid_to: Some(d(2026, 12, 31)),
            written: true,
            ..Default::default()
        };
        let scale = ScaleConfig { mode: ScaleMode::Serial, legal_for_trade: true, ..Default::default() };
        let draft = PurchaseDraft {
            digger_id: 1,
            harvest_state: "KY".into(),
            harvest_county: Some("Perry".into()),
            harvest_year: 2026,
            harvest_month: Some(10),
            land_kind: LandKind::Private,
            permission_id: Some(7),
            condition: Condition::Dry,
            root_type: RootType::Wild,
            weight_mg: units::lb_to_mg(1.25),
            weight_source: WeightSource::Scale,
            scale_stable: Some(true),
            price_per_lb_cents: Some(60_800),
            attested: true,
            ..Default::default()
        };
        (rules, dealer, digger, permission, scale, draft)
    }

    fn run(
        rules: &StateRules,
        dealer: &DealerProfile,
        digger: Option<&Digger>,
        perm: Option<&Permission>,
        scale: &ScaleConfig,
        draft: &PurchaseDraft,
        on: NaiveDate,
    ) -> Vec<Finding> {
        check(&CheckInput { rules, dealer, digger, permission: perm, scale, draft, on, today: on, serials_left: Some(20) })
    }

    fn codes(f: &[Finding]) -> Vec<&str> {
        f.iter().map(|x| x.code.as_str()).collect()
    }

    #[test]
    fn a_clean_in_season_purchase_has_no_blocks() {
        let (r, dl, g, p, s, dr) = fixture();
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert!(unresolved(&f, &[]).is_empty(), "{:?}", codes(&f));
    }

    #[test]
    fn closed_season_blocks_dry_roots_before_sep_15_in_kentucky() {
        let (r, dl, g, mut p, s, mut dr) = fixture();
        dr.harvest_month = Some(9);
        p.valid_from = Some(d(2026, 9, 1));
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 9, 10));
        let block = f.iter().find(|x| x.code == "OUTSIDE_BUYING_WINDOW").expect("window block");
        assert!(block.detail.contains("Sep 15"), "{}", block.detail);
        // The same day is fine for green roots.
        dr.condition = Condition::Green;
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 9, 10));
        assert!(!codes(&f).contains(&"OUTSIDE_BUYING_WINDOW"));
    }

    #[test]
    fn april_purchases_are_blocked() {
        let (r, dl, g, mut p, s, dr) = fixture();
        p.valid_to = None;
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2027, 4, 2));
        assert!(codes(&unresolved(&f, &[]).into_iter().cloned().collect::<Vec<_>>()).contains(&"OUTSIDE_BUYING_WINDOW"));
    }

    #[test]
    fn missing_permission_and_expired_id_block() {
        let (r, dl, mut g, _p, s, mut dr) = fixture();
        dr.permission_id = None;
        g.id_expires = Some(d(2026, 1, 1));
        let f = run(&r, &dl, Some(&g), None, &s, &dr, d(2026, 10, 14));
        let c = codes(&f);
        assert!(c.contains(&"MISSING_PERMISSION"), "{c:?}");
        assert!(c.contains(&"ID_EXPIRED"), "{c:?}");
    }

    #[test]
    fn overrides_need_a_reason_and_an_overridable_finding() {
        let (r, dl, mut g, p, s, dr) = fixture();
        g.id_expires = Some(d(2026, 1, 1));
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert_eq!(unresolved(&f, &[]).len(), 1);
        let short = Override { code: "ID_EXPIRED".into(), reason: "ok".into() };
        assert_eq!(unresolved(&f, &[short]).len(), 1);
        let good = Override { code: "ID_EXPIRED".into(), reason: "Renewal receipt shown, new card mailed".into() };
        assert!(unresolved(&f, &[good]).is_empty());
        // Weight cannot be overridden.
        let mut zero = dr.clone();
        zero.weight_mg = 0;
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &zero, d(2026, 10, 14));
        let ov = Override { code: "WEIGHT_INVALID".into(), reason: "trust me, it is fine".into() };
        assert!(unresolved(&f, &[ov]).iter().any(|x| x.code == "WEIGHT_INVALID"));
    }

    #[test]
    fn harvest_checks() {
        let (r, dl, g, p, s, mut dr) = fixture();
        dr.harvest_year = 2027;
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert!(codes(&f).contains(&"HARVEST_YEAR_FUTURE"));
        dr.harvest_year = 2026;
        dr.harvest_month = Some(8);
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert!(codes(&f).contains(&"HARVESTED_OUT_OF_SEASON"));
        dr.harvest_month = Some(11);
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert!(codes(&f).contains(&"HARVEST_AFTER_PURCHASE"));
        dr.harvest_month = Some(10);
        dr.condition = Condition::Green;
        dr.harvest_year = 2025;
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert!(codes(&f).contains(&"GREEN_FROM_PRIOR_SEASON"));
    }

    #[test]
    fn out_of_state_roots_need_an_origin_certificate_in_kentucky() {
        let (r, dl, g, p, s, mut dr) = fixture();
        dr.harvest_state = "WV".into();
        dr.harvest_county = Some("Pocahontas".into());
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert!(codes(&f).contains(&"ORIGIN_CERTIFICATE_MISSING"));
        dr.origin_certificate = Some("WV-2026-0091".into());
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert!(codes(&f).contains(&"OUT_OF_STATE"));
    }

    #[test]
    fn scale_and_attestation() {
        let (r, dl, g, p, mut s, mut dr) = fixture();
        s.legal_for_trade = false;
        dr.scale_stable = Some(false);
        dr.attested = false;
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        let c = codes(&f);
        assert!(c.contains(&"SCALE_NOT_LEGAL_FOR_TRADE"));
        assert!(c.contains(&"WEIGHT_UNSTABLE"));
        assert!(c.contains(&"ATTESTATION_MISSING"));
        dr.weight_source = WeightSource::Manual;
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert!(codes(&f).contains(&"MANUAL_WEIGHT"));
    }

    #[test]
    fn expired_dealer_license_is_a_hard_stop() {
        let (r, mut dl, g, p, s, dr) = fixture();
        dl.license_expires = Some(d(2026, 8, 31));
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        let b = f.iter().find(|x| x.code == "DEALER_LICENSE_EXPIRED").unwrap();
        assert!(!b.overridable);
    }

    #[test]
    fn findings_are_sorted_most_severe_first() {
        let (r, dl, g, p, s, mut dr) = fixture();
        dr.weight_mg = 0;
        let f = run(&r, &dl, Some(&g), Some(&p), &s, &dr, d(2026, 10, 14));
        assert_eq!(f[0].severity, Severity::Block);
        assert!(f.windows(2).all(|w| w[0].severity >= w[1].severity));
    }
}
