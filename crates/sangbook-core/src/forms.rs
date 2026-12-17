//! Renders form layouts with ledger data into PDF pages.

use crate::model::{DealerProfile, Digger, Permission, Purchase, WeightSource};
use crate::pdf::{self, Align, Color, Document, Font, Page};
use crate::rules::form::{Element, FormLayout, Format, TextAlign};
use crate::rules::StateRules;
use crate::units;
use chrono::{NaiveDate, NaiveDateTime};
use serde_json::{json, Map, Value};

const MONTH_NAMES: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn insert(obj: &mut Value, key: &str, v: Value) {
    if let Value::Object(m) = obj {
        m.insert(key.to_string(), v);
    }
}

pub fn digger_context(g: &Digger) -> Value {
    let mut v = serde_json::to_value(g).unwrap_or(Value::Null);
    insert(&mut v, "full_name", json!(g.full_name()));
    insert(&mut v, "address", json!(g.address_line()));
    insert(&mut v, "id_type_label", json!(g.id_type.label()));
    let st = match (&g.id_state, g.id_expires) {
        (Some(s), Some(e)) => format!("{s} / {}", e.format("%m/%d/%Y")),
        (Some(s), None) => s.clone(),
        (None, Some(e)) => format!("expires {}", e.format("%m/%d/%Y")),
        (None, None) => String::new(),
    };
    insert(&mut v, "id_state_expires", json!(st));
    v
}

pub fn dealer_context(d: &DealerProfile) -> Value {
    let mut v = serde_json::to_value(d).unwrap_or(Value::Null);
    insert(&mut v, "address", json!(d.address_line()));
    v
}

/// The `SANGBOOK|...` text encoded in receipt and form QR codes.
pub fn qr_payload(p: &Purchase, dealer_license: &str) -> String {
    format!(
        "SANGBOOK|1|{}|{}|{}|{}|{:.3}lb|{}|{}",
        p.dealer_state,
        dealer_license,
        p.serial,
        p.purchased_at.format("%Y-%m-%d"),
        units::mg_to_lb(p.weight_mg),
        p.condition.as_str(),
        p.verification_code
    )
}

pub fn purchase_context(p: &Purchase, dealer: &DealerProfile) -> Value {
    let mut v = serde_json::to_value(p).unwrap_or(Value::Null);
    insert(
        &mut v,
        "harvest_month_name",
        json!(p.harvest_month.and_then(|m| MONTH_NAMES.get((m as usize).wrapping_sub(1))).copied().unwrap_or("")),
    );
    insert(&mut v, "condition_label", json!(p.condition.label()));
    insert(&mut v, "root_type_label", json!(p.root_type.label()));
    insert(&mut v, "land_kind_label", json!(p.land_kind.label()));
    let scale = match p.weight_source {
        WeightSource::Scale => format!("Scale ({})", p.scale_raw.clone().unwrap_or_default()),
        WeightSource::Manual => "Entered by hand from the scale".into(),
    };
    insert(&mut v, "weight_source_label", json!(scale));
    let mut notes: Vec<String> = Vec::new();
    if let Some(n) = &p.notes {
        notes.push(n.clone());
    }
    for o in &p.overrides {
        notes.push(format!("Override {}: {}", o.code, o.reason));
    }
    if p.voided {
        notes.insert(0, format!("VOID — {}", p.void_reason.clone().unwrap_or_default()));
    }
    insert(&mut v, "notes_and_overrides", json!(notes.join(" · ")));
    insert(&mut v, "qr", json!(qr_payload(p, &dealer.license_no)));
    v
}

pub fn attestation(rules: &StateRules) -> String {
    format!(
        "I certify that the ginseng sold here was dug by me (or the person named) {} with the landowner's permission, during the open digging season, from plants at least {} years old with {} or more prongs{}, and that the information on this record is true.",
        "in the state and county shown",
        rules.plant.min_age_years,
        rules.plant.min_prongs,
        if rules.plant.plant_seeds { ", and that the ripe berries were planted near the parent plant" } else { "" }
    )
}

pub fn rules_context(rules: &StateRules) -> Value {
    json!({
        "state": rules.state,
        "name": rules.name,
        "version": rules.version,
        "agency": rules.agency.name,
        "retention_years": rules.records.retention_years,
    })
}

pub fn form_context(rules: &StateRules, extra: &[(&str, Value)]) -> Value {
    let mut m = Map::new();
    m.insert("subtitle".into(), json!(format!("{} · wild American ginseng (Panax quinquefolius)", rules.name)));
    m.insert("rules_version".into(), json!(format!("{} {}", rules.state, rules.version)));
    m.insert("attestation".into(), json!(attestation(rules)));
    m.insert(
        "footer".into(),
        json!(format!(
            "Recorded with Sangbook {} using {} rules v{} ({}). Keep this record at least {} years. This layout carries the fields the state requires; it is not issued by {}.",
            crate::version::VERSION,
            rules.name,
            rules.version,
            match rules.verification.status {
                crate::rules::VerificationStatus::Verified => "verified by the state program",
                crate::rules::VerificationStatus::Reviewed => "reviewed",
                crate::rules::VerificationStatus::Draft => "draft",
            },
            rules.records.retention_years,
            rules.agency.name
        )),
    );
    m.insert(
        "permission_statement".into(),
        json!(format!(
            "I, the undersigned owner (or authorized agent) of the property described below, give the harvester named below permission to dig wild American ginseng on that property between the dates shown. The harvester agrees to follow {} ginseng law, including the digging season ({}) and plant rules (plants at least {} years old with {} or more prongs{}).",
            rules.name,
            rules.season.harvest.label(),
            rules.plant.min_age_years,
            rules.plant.min_prongs,
            if rules.plant.plant_seeds { "; ripe berries planted near the parent plant" } else { "" }
        )),
    );
    let limits = match rules.land.permission_max_days {
        Some(d) => format!("{} limits written permission to {d} days. ", rules.name),
        None => String::new(),
    };
    m.insert(
        "permission_limits".into(),
        json!(format!("{limits}If no dates are given, this permission covers the current digging season only.")),
    );
    for (k, v) in extra {
        m.insert((*k).to_string(), v.clone());
    }
    Value::Object(m)
}

fn lookup<'a>(ctx: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = ctx;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    Some(cur)
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&s[..s.len().min(10)], "%Y-%m-%d").ok()
}

/// Formats a bound value for printing.
pub fn format_value(v: Option<&Value>, fmt: Format) -> String {
    let Some(v) = v else { return String::new() };
    let raw = match v {
        Value::Null => return String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    };
    let as_i64 = || v.as_i64().or_else(|| raw.parse::<i64>().ok());
    match fmt {
        Format::Text => raw,
        Format::Upper => raw.to_uppercase(),
        Format::Date => parse_date(&raw).map(|d| d.format("%m/%d/%Y").to_string()).unwrap_or(raw),
        Format::Month => parse_date(&raw).map(|d| d.format("%B %Y").to_string()).unwrap_or(raw),
        Format::Lb => as_i64().map(|mg| format!("{:.3}", units::mg_to_lb(mg))).unwrap_or_default(),
        Format::LbOz => as_i64()
            .map(|mg| {
                let oz_total = units::from_mg(mg, units::WeightUnit::Oz);
                let lb = (oz_total / 16.0).floor();
                format!("{} lb {:.1} oz", lb as i64, oz_total - lb * 16.0)
            })
            .unwrap_or_default(),
        Format::Grams => as_i64().map(|mg| format!("{:.1}", mg as f64 / 1000.0)).unwrap_or_default(),
        Format::Money => as_i64().map(units::format_money).unwrap_or_default(),
        Format::YesNo => match raw.as_str() {
            "true" => "Yes".into(),
            "false" => "No".into(),
            other => other.into(),
        },
    }
}

fn align(a: TextAlign) -> Align {
    match a {
        TextAlign::Left => Align::Left,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Right,
    }
}

fn color(c: &Option<String>, default: Color) -> Color {
    c.as_deref().and_then(Color::hex).unwrap_or(default)
}

/// Draws one copy of `layout` filled from `ctx`.
pub fn render_page(layout: &FormLayout, ctx: &Value, copy: &str) -> Page {
    let (w, h) = layout.page.dims();
    let mut page = Page::new(w, h);
    for el in &layout.elements {
        match el {
            Element::Text { x, y, text, size, bold, align: a, color: c, max_width } => {
                let t = text.replace("{copy}", copy);
                let font = if *bold { Font::Bold } else { Font::Regular };
                let t = match max_width {
                    Some(mw) => pdf::fit(&t, font, *size, *mw),
                    None => t,
                };
                page.text(*x, *y, &t, font, *size, color(c, Color::INK), align(*a));
            }
            Element::Field { x, y, w, label, bind, format, size, label_size, align: a, mono } => {
                page.text(*x, *y - 5.2, &label.to_uppercase(), Font::Regular, *label_size, Color::MUTED, Align::Left);
                page.line(*x, *y + 1.2, *x + *w, *y + 1.2, 0.5, Color::RULE);
                let font = if *mono { Font::Mono } else { Font::Regular };
                let val = pdf::fit(&format_value(lookup(ctx, bind), *format), font, *size, *w - 1.0);
                let tx = match a {
                    TextAlign::Left => *x + 0.5,
                    TextAlign::Center => *x + *w / 2.0,
                    TextAlign::Right => *x + *w - 0.5,
                };
                page.text(tx, *y, &val, font, *size, Color::INK, align(*a));
            }
            Element::Value { x, y, bind, format, size, bold, align: a, max_width } => {
                let font = if *bold { Font::Bold } else { Font::Regular };
                let mut val = format_value(lookup(ctx, bind), *format);
                if let Some(mw) = max_width {
                    val = pdf::fit(&val, font, *size, *mw);
                }
                page.text(*x, *y, &val, font, *size, Color::INK, align(*a));
            }
            Element::Box { x, y, w, h, line, fill, stroke } => {
                let stroke = (*line > 0.0).then(|| (*line, color(stroke, Color::INK)));
                page.rect(*x, *y, *w, *h, stroke, fill.as_deref().and_then(Color::hex));
            }
            Element::Line { x1, y1, x2, y2, width, color: c } => page.line(*x1, *y1, *x2, *y2, *width, color(c, Color::INK)),
            Element::Checkbox { x, y, label, bind, equals, size } => {
                page.rect(*x, *y, *size, *size, Some((0.6, Color::INK)), Some(Color::WHITE));
                let v = format_value(lookup(ctx, bind), Format::Text);
                if v.eq_ignore_ascii_case(equals) {
                    let s = *size;
                    page.line(*x + s * 0.2, *y + s * 0.55, *x + s * 0.42, *y + s * 0.8, 1.4, Color::FOREST);
                    page.line(*x + s * 0.42, *y + s * 0.8, *x + s * 0.85, *y + s * 0.18, 1.4, Color::FOREST);
                }
                page.text(*x + *size + 1.5, *y + *size * 0.82, label, Font::Regular, 8.5, Color::INK, Align::Left);
            }
            Element::Signature { x, y, w, label } => {
                page.line(*x, *y, *x + *w, *y, 0.6, Color::INK);
                page.text(*x, *y + 3.6, &label.to_uppercase(), Font::Regular, 6.5, Color::MUTED, Align::Left);
            }
            Element::Paragraph { x, y, w, text, bind, size } => {
                let body = match (text, bind) {
                    (Some(t), _) => t.clone(),
                    (None, Some(b)) => format_value(lookup(ctx, b), Format::Text),
                    _ => String::new(),
                };
                let lh = size * 0.3528 * 1.35;
                for (i, l) in pdf::wrap(&body, Font::Regular, *size, *w).iter().enumerate() {
                    page.text(*x, *y + i as f64 * lh, l, Font::Regular, *size, Color::INK, Align::Left);
                }
            }
            Element::Qr { x, y, size, bind } => {
                let data = format_value(lookup(ctx, bind), Format::Text);
                if !data.is_empty() {
                    page.qr(*x, *y, *size, &data);
                }
            }
        }
    }
    page
}

/// All copies of a filled form, appended to `doc`.
pub fn render_into(doc: &mut Document, layout: &FormLayout, ctx: &Value) {
    for copy in &layout.copies {
        doc.push(render_page(layout, ctx, copy));
    }
}

/// The full context for a purchase record.
pub fn purchase_record_context(rules: &StateRules, dealer: &DealerProfile, p: &Purchase) -> Value {
    json!({
        "purchase": purchase_context(p, dealer),
        "digger": digger_context(&p.digger),
        "dealer": dealer_context(dealer),
        "permission": {},
        "rules": rules_context(rules),
        "form": form_context(rules, &[]),
    })
}

pub fn permission_context(rules: &StateRules, dealer: &DealerProfile, digger: Option<&Digger>, permission: Option<&Permission>) -> Value {
    json!({
        "purchase": {},
        "digger": digger.map(digger_context).unwrap_or_else(|| json!({})),
        "dealer": dealer_context(dealer),
        "permission": permission.map(|p| serde_json::to_value(p).unwrap_or(Value::Null)).unwrap_or_else(|| json!({ "state": rules.state })),
        "rules": rules_context(rules),
        "form": form_context(rules, &[]),
    })
}

pub fn generated_stamp(at: NaiveDateTime) -> String {
    at.format("%b %-d, %Y %-I:%M %p").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use crate::rules::RulesRegistry;

    pub fn sample_purchase() -> Purchase {
        let at = NaiveDateTime::parse_from_str("2026-10-14 13:05:00", "%Y-%m-%d %H:%M:%S").unwrap();
        Purchase {
            id: 1,
            serial: "10451".into(),
            season: 2026,
            purchased_at: at,
            dealer_state: "KY".into(),
            digger_id: 1,
            digger: Digger {
                id: 1,
                first_name: "Jane".into(),
                last_name: "Digger".into(),
                street: "100 Hollow Rd".into(),
                city: "Hazard".into(),
                state: "KY".into(),
                zip: "41701".into(),
                id_number: Some("K12345678".into()),
                id_state: Some("KY".into()),
                ..Default::default()
            },
            harvest_state: "KY".into(),
            harvest_county: Some("Perry".into()),
            harvest_year: 2026,
            harvest_month: Some(10),
            land_kind: LandKind::Private,
            permission_id: Some(1),
            permission_summary: Some("Earl Combs (Perry County)".into()),
            condition: Condition::Dry,
            root_type: RootType::Wild,
            weight_mg: units::lb_to_mg(1.25),
            weight_source: WeightSource::Scale,
            scale_raw: Some("ST,GS,+0001.250 lb".into()),
            scale_stable: Some(true),
            price_per_lb_cents: Some(60_800),
            total_cents: 76_000,
            attested: true,
            origin_certificate: None,
            findings: vec![],
            overrides: vec![Override { code: "ID_EXPIRED".into(), reason: "Renewal receipt shown".into() }],
            batch_id: None,
            batch_number: None,
            rules_version: "2026.12.0".into(),
            verification_code: "ABCD-EFGH".into(),
            notes: None,
            voided: false,
            void_reason: None,
            voided_at: None,
            created_at: at,
        }
    }

    #[test]
    fn formats_values() {
        assert_eq!(format_value(Some(&json!(units::lb_to_mg(1.25))), Format::Lb), "1.250");
        assert_eq!(format_value(Some(&json!(units::lb_to_mg(1.25))), Format::LbOz), "1 lb 4.0 oz");
        assert_eq!(format_value(Some(&json!(76_000)), Format::Money), "$760.00");
        assert_eq!(format_value(Some(&json!("2026-10-14T13:05:00")), Format::Date), "10/14/2026");
        assert_eq!(format_value(Some(&json!("2026-10-14")), Format::Month), "October 2026");
        assert_eq!(format_value(Some(&json!(true)), Format::YesNo), "Yes");
        assert_eq!(format_value(None, Format::Text), "");
    }

    #[test]
    fn renders_every_embedded_form() {
        let reg = RulesRegistry::embedded().unwrap();
        let rules = reg.get("KY").unwrap();
        let dealer = DealerProfile {
            business_name: "Ridge Root Buyers".into(),
            license_no: "D-0042".into(),
            license_state: "KY".into(),
            ..Default::default()
        };
        let p = sample_purchase();
        let ctx = purchase_record_context(rules, &dealer, &p);
        assert_eq!(lookup(&ctx, "digger.full_name"), Some(&json!("Jane Digger")));
        assert_eq!(format_value(lookup(&ctx, "purchase.notes_and_overrides"), Format::Text), "Override ID_EXPIRED: Renewal receipt shown");
        for layout in reg.forms().values() {
            let mut doc = Document::new(&layout.title);
            render_into(&mut doc, layout, &ctx);
            assert_eq!(doc.page_count(), layout.copies.len());
            let bytes = doc.finish();
            crate::pdf::tests::assert_valid_pdf(&bytes);
            if layout.id == "ky-purchase-record" {
                let text = String::from_utf8_lossy(&bytes);
                assert!(text.contains("(10451)"), "serial printed");
                assert!(text.contains("KDA copy"));
            }
        }
    }
}
