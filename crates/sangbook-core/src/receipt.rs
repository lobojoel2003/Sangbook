//! Digger receipts: printed at the buying table or texted.

use crate::db::SeasonTotals;
use crate::model::{DealerProfile, Purchase};
use crate::rules::StateRules;
use crate::units;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ReceiptLine {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Receipt {
    pub purchase_id: i64,
    pub serial: String,
    pub voided: bool,
    pub dealer_name: String,
    pub dealer_address: String,
    pub dealer_license: String,
    pub dealer_phone: Option<String>,
    pub state_name: String,
    pub digger_name: String,
    pub digger_id_masked: Option<String>,
    pub digger_phone: Option<String>,
    pub date: String,
    pub lines: Vec<ReceiptLine>,
    pub weight: String,
    pub price_per_lb: Option<String>,
    pub total: String,
    pub season_label: String,
    pub season_lines: Vec<ReceiptLine>,
    pub verification_code: String,
    pub qr_payload: String,
    pub qr_svg: String,
    pub footer: String,
    pub sms_text: String,
}

/// Renders `data` as a compact SVG QR code (no external fonts or scripts).
pub fn qr_svg(data: &str) -> String {
    let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else { return String::new() };
    let n = code.width();
    let q = 2;
    let size = n + 2 * q;
    let mut path = String::new();
    for (i, c) in code.to_colors().iter().enumerate() {
        if *c == qrcode::Color::Dark {
            path.push_str(&format!("M{} {}h1v1h-1z", i % n + q, i / n + q));
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"Receipt QR code\"><rect width=\"{size}\" height=\"{size}\" fill=\"#fff\"/><path d=\"{path}\" fill=\"#000\"/></svg>"
    )
}

fn line(label: &str, value: impl Into<String>) -> ReceiptLine {
    ReceiptLine { label: label.into(), value: value.into() }
}

pub fn build(rules: &StateRules, dealer: &DealerProfile, p: &Purchase, totals: &SeasonTotals, footer: Option<&str>) -> Receipt {
    let weight = format!("{} ({:.1} g)", units::format_lb(p.weight_mg), p.weight_mg as f64 / 1000.0);
    let harvest = format!(
        "{}{} · {}",
        p.harvest_county.as_deref().map(|c| format!("{c} County, ")).unwrap_or_default(),
        p.harvest_state,
        p.harvest_year
    );
    let mut lines = vec![
        line("Record no.", &p.serial),
        line("Roots", format!("{} · {}", p.condition.label(), p.root_type.label())),
        line("Dug in", harvest),
    ];
    if let Some(s) = &p.permission_summary {
        lines.push(line("Land", s));
    }
    if let Some(b) = &p.batch_number {
        lines.push(line("Batch", b));
    }
    let season_label = crate::dates::season_label(p.season);
    let season_lines = vec![
        line("Sales this season", totals.purchases.to_string()),
        line("Green sold", units::format_lb(totals.green_mg)),
        line("Dry sold", units::format_lb(totals.dry_mg)),
        line("Paid to date", units::format_money(totals.paid_cents)),
    ];
    let qr_payload = crate::forms::qr_payload(p, &dealer.license_no);
    let total = units::format_money(p.total_cents);
    let footer = footer.map(str::to_string).unwrap_or_else(|| {
        format!(
            "Keep this receipt with your records. {} dealers keep purchase records for {} years.",
            rules.name, rules.records.retention_years
        )
    });
    let sms_text = format!(
        "{}: receipt {} {}. {} {} {}{}. Season {}: {} sold, {} paid. Code {}",
        dealer.business_name,
        p.serial,
        p.purchased_at.format("%m/%d/%y"),
        units::format_lb(p.weight_mg),
        p.condition.label().to_lowercase(),
        total,
        if p.voided { " (VOID)" } else { "" },
        season_label,
        totals.purchases,
        units::format_money(totals.paid_cents),
        p.verification_code
    );
    Receipt {
        purchase_id: p.id,
        serial: p.serial.clone(),
        voided: p.voided,
        dealer_name: dealer.business_name.clone(),
        dealer_address: dealer.address_line(),
        dealer_license: dealer.license_no.clone(),
        dealer_phone: dealer.phone.clone(),
        state_name: rules.name.clone(),
        digger_name: p.digger.full_name(),
        digger_id_masked: p.digger.id_masked(),
        digger_phone: p.digger.phone.clone(),
        date: p.purchased_at.format("%b %-d, %Y · %-I:%M %p").to_string(),
        lines,
        weight,
        price_per_lb: p.price_per_lb_cents.map(|c| format!("{}/lb", units::format_money(c))),
        total,
        season_label,
        season_lines,
        verification_code: p.verification_code.clone(),
        qr_svg: qr_svg(&qr_payload),
        qr_payload,
        footer,
        sms_text,
    }
}

/// `+15025551234` from common US formats.
pub fn normalize_us_phone(s: &str) -> Option<String> {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    match digits.len() {
        10 => Some(format!("+1{digits}")),
        11 if digits.starts_with('1') => Some(format!("+{digits}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones() {
        assert_eq!(normalize_us_phone("(606) 555-0142").as_deref(), Some("+16065550142"));
        assert_eq!(normalize_us_phone("1-606-555-0142").as_deref(), Some("+16065550142"));
        assert_eq!(normalize_us_phone("555-0142"), None);
    }

    #[test]
    fn qr_svg_is_self_contained() {
        let svg = qr_svg("SANGBOOK|1|KY|D|10451");
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<path d=\"M"));
        assert!(!svg.contains("<script"));
    }
}
