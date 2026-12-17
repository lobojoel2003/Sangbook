//! Certification packets, the state annual report, digger season records and
//! CSV exports.

use crate::dates::{season_bounds, season_label};
use crate::db::Store;
use crate::error::Result;
use crate::forms;
use crate::model::*;
use crate::pdf::{self, Align, Color, Document, Font, Page};
use crate::rules::{RulesRegistry, StateRules};
use crate::units::{format_lb, format_money, mg_to_lb};
use chrono::NaiveDate;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Default)]
pub struct CountyRow {
    pub harvest_state: String,
    pub county: String,
    pub purchases: i64,
    pub diggers: i64,
    pub green_mg: i64,
    pub dry_mg: i64,
    pub paid_cents: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct MonthRow {
    pub month: String,
    pub purchases: i64,
    pub green_mg: i64,
    pub dry_mg: i64,
    pub paid_cents: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Totals {
    pub purchases: i64,
    pub diggers: i64,
    pub green_mg: i64,
    pub dry_mg: i64,
    pub paid_cents: i64,
    pub voided: i64,
    pub out_of_state_mg: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Inventory {
    pub certified_mg: i64,
    pub weight_receipt_mg: i64,
    pub sold_mg: i64,
    pub exported_mg: i64,
    pub uncertified_green_mg: i64,
    pub uncertified_dry_mg: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnnualReport {
    pub state: String,
    pub state_name: String,
    pub agency: String,
    pub season: i32,
    pub season_label: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub due: Option<NaiveDate>,
    pub report_name: String,
    pub dealer: DealerProfile,
    pub rules_version: String,
    pub counties: Vec<CountyRow>,
    pub months: Vec<MonthRow>,
    pub totals: Totals,
    pub batches: Vec<Batch>,
    pub sales: Vec<Sale>,
    pub inventory: Inventory,
    pub generated_at: String,
}

pub fn season_purchases(store: &Store, season: i32, include_voided: bool) -> Result<Vec<Purchase>> {
    let (items, _) =
        store.purchases(&PurchaseFilter { season: Some(season), include_voided, limit: Some(10_000), ..Default::default() })?;
    Ok(items)
}

pub fn annual_report(store: &Store, rules: &StateRules, season: i32) -> Result<AnnualReport> {
    let dealer = store.dealer()?;
    let all = season_purchases(store, season, true)?;
    let (from, to) = season_bounds(season, rules.season.start());
    let mut counties: BTreeMap<(String, String), (CountyRow, BTreeSet<i64>)> = BTreeMap::new();
    let mut months: BTreeMap<String, MonthRow> = BTreeMap::new();
    let mut totals = Totals::default();
    let mut diggers = BTreeSet::new();
    for p in &all {
        if p.voided {
            totals.voided += 1;
            continue;
        }
        let key = (p.harvest_state.clone(), p.harvest_county.clone().unwrap_or_else(|| "Unknown".into()));
        let (row, set) = counties
            .entry(key.clone())
            .or_insert_with(|| (CountyRow { harvest_state: key.0.clone(), county: key.1.clone(), ..Default::default() }, BTreeSet::new()));
        row.purchases += 1;
        set.insert(p.digger_id);
        let month = months
            .entry(p.purchased_at.format("%Y-%m").to_string())
            .or_insert_with(|| MonthRow { month: p.purchased_at.format("%Y-%m").to_string(), ..Default::default() });
        month.purchases += 1;
        match p.condition {
            Condition::Green => {
                row.green_mg += p.weight_mg;
                month.green_mg += p.weight_mg;
                totals.green_mg += p.weight_mg;
            }
            Condition::Dry => {
                row.dry_mg += p.weight_mg;
                month.dry_mg += p.weight_mg;
                totals.dry_mg += p.weight_mg;
            }
        }
        row.paid_cents += p.total_cents;
        month.paid_cents += p.total_cents;
        totals.paid_cents += p.total_cents;
        totals.purchases += 1;
        if !p.harvest_state.eq_ignore_ascii_case(&rules.state) {
            totals.out_of_state_mg += p.weight_mg;
        }
        diggers.insert(p.digger_id);
    }
    totals.diggers = diggers.len() as i64;
    let counties: Vec<CountyRow> = counties
        .into_values()
        .map(|(mut r, set)| {
            r.diggers = set.len() as i64;
            r
        })
        .collect();
    let batches = store.batches(Some(season), rules.certification.drying_ratio)?;
    let sales = store.sales(Some(season))?;
    let mut inv = Inventory::default();
    for b in &batches {
        match b.status {
            BatchStatus::Certified => inv.certified_mg += b.certified_weight_mg.unwrap_or(0),
            BatchStatus::WeightReceipt => inv.weight_receipt_mg += b.dried_weight_mg.unwrap_or(b.stats.expected_dry_mg),
            _ => {}
        }
    }
    for s in &sales {
        inv.sold_mg += s.weight_mg;
        if s.export {
            inv.exported_mg += s.weight_mg;
        }
    }
    for p in all.iter().filter(|p| !p.voided) {
        let certified = p
            .batch_id
            .and_then(|id| batches.iter().find(|b| b.id == id))
            .is_some_and(|b| matches!(b.status, BatchStatus::Certified | BatchStatus::WeightReceipt));
        if !certified {
            match p.condition {
                Condition::Green => inv.uncertified_green_mg += p.weight_mg,
                Condition::Dry => inv.uncertified_dry_mg += p.weight_mg,
            }
        }
    }
    let due = rules.reporting.annual_report_due.map(|md| {
        let d = md.in_year(season + 1);
        if d < from {
            md.in_year(season + 2)
        } else {
            d
        }
    });
    Ok(AnnualReport {
        state: rules.state.clone(),
        state_name: rules.name.clone(),
        agency: rules.agency.name.clone(),
        season,
        season_label: season_label(season),
        from,
        to,
        due,
        report_name: rules.reporting.annual_report_name.clone().unwrap_or_else(|| "Annual dealer report".into()),
        dealer,
        rules_version: rules.version.clone(),
        counties,
        months: months.into_values().collect(),
        totals,
        batches,
        sales,
        inventory: inv,
        generated_at: crate::db::now().format("%b %-d, %Y %-I:%M %p").to_string(),
    })
}

// ----- PDF layout helpers ---------------------------------------------------

const LEFT: f64 = 15.0;
const RIGHT: f64 = 200.9;
const BOTTOM: f64 = 262.0;

struct Col {
    title: &'static str,
    width: f64,
    align: Align,
}

fn col(title: &'static str, width: f64, align: Align) -> Col {
    Col { title, width, align }
}

/// Paginates tables and keeps headers/footers consistent.
struct Writer {
    doc: Document,
    page: Option<Page>,
    y: f64,
    title: String,
    subtitle: String,
    page_no: usize,
}

impl Writer {
    fn new(title: &str, subtitle: &str) -> Self {
        let mut w = Writer { doc: Document::new(title), page: None, y: 0.0, title: title.into(), subtitle: subtitle.into(), page_no: 0 };
        w.new_page();
        w
    }

    fn new_page(&mut self) {
        if let Some(p) = self.page.take() {
            self.doc.push(p);
        }
        self.page_no += 1;
        let mut p = Page::letter();
        p.rect(0.0, 0.0, 215.9, 6.0, None, Some(Color::FOREST));
        p.text(LEFT, 16.0, &self.title, Font::Bold, 15.0, Color::FOREST, Align::Left);
        p.text(LEFT, 22.0, &self.subtitle, Font::Regular, 9.0, Color::MUTED, Align::Left);
        p.line(LEFT, 25.5, RIGHT, 25.5, 0.8, Color::FOREST);
        p.text(RIGHT, 271.0, &format!("Page {}", self.page_no), Font::Regular, 7.5, Color::MUTED, Align::Right);
        p.text(
            LEFT,
            271.0,
            &format!("Sangbook {} · {}", crate::version::VERSION, crate::db::now().format("%b %-d, %Y")),
            Font::Regular,
            7.5,
            Color::MUTED,
            Align::Left,
        );
        self.page = Some(p);
        self.y = 33.0;
    }

    fn page(&mut self) -> &mut Page {
        self.page.as_mut().expect("page")
    }

    fn ensure(&mut self, h: f64) {
        if self.y + h > BOTTOM {
            self.new_page();
        }
    }

    /// A section heading, kept on the same page as the start of what follows.
    fn heading(&mut self, text: &str) {
        self.ensure(34.0);
        self.y += 3.0;
        let y = self.y;
        self.page().text(LEFT, y, text, Font::Bold, 11.0, Color::FOREST, Align::Left);
        self.y += 6.0;
    }

    fn para(&mut self, text: &str, size: f64) {
        for l in pdf::wrap(text, Font::Regular, size, RIGHT - LEFT) {
            self.ensure(5.0);
            let y = self.y;
            self.page().text(LEFT, y, &l, Font::Regular, size, Color::INK, Align::Left);
            self.y += size * 0.3528 * 1.4;
        }
        self.y += 1.5;
    }

    fn kv(&mut self, pairs: &[(&str, String)]) {
        let col_w = (RIGHT - LEFT) / 2.0;
        for chunk in pairs.chunks(2) {
            self.ensure(10.0);
            let y = self.y;
            for (i, (k, v)) in chunk.iter().enumerate() {
                let x = LEFT + i as f64 * col_w;
                let p = self.page();
                p.text(x, y, &k.to_uppercase(), Font::Regular, 6.5, Color::MUTED, Align::Left);
                p.text(x, y + 4.6, &pdf::fit(v, Font::Regular, 10.0, col_w - 4.0), Font::Regular, 10.0, Color::INK, Align::Left);
            }
            self.y += 10.5;
        }
    }

    fn stats(&mut self, items: &[(&str, String)]) {
        self.ensure(20.0);
        let n = items.len().max(1) as f64;
        let w = (RIGHT - LEFT - (n - 1.0) * 3.0) / n;
        let y = self.y;
        for (i, (k, v)) in items.iter().enumerate() {
            let x = LEFT + i as f64 * (w + 3.0);
            let p = self.page();
            p.rect(x, y, w, 16.0, None, Some(Color::TINT));
            p.text(x + 3.0, y + 5.5, &k.to_uppercase(), Font::Regular, 6.5, Color::MUTED, Align::Left);
            p.text(x + 3.0, y + 12.5, &pdf::fit(v, Font::Bold, 12.0, w - 5.0), Font::Bold, 12.0, Color::INK, Align::Left);
        }
        self.y += 21.0;
    }

    fn table(&mut self, cols: &[Col], rows: &[Vec<String>], total: Option<Vec<String>>) {
        let draw_header = |w: &mut Writer| {
            let y = w.y;
            let mut x = LEFT;
            let p = w.page();
            p.rect(LEFT, y - 4.2, RIGHT - LEFT, 6.0, None, Some(Color::TINT));
            for c in cols {
                let tx = match c.align {
                    Align::Left => x + 1.0,
                    Align::Center => x + c.width / 2.0,
                    Align::Right => x + c.width - 1.0,
                };
                p.text(tx, y, c.title, Font::Bold, 7.0, Color::FOREST, c.align);
                x += c.width;
            }
            w.y += 6.0;
        };
        self.ensure(14.0);
        draw_header(self);
        let draw_row = |w: &mut Writer, row: &[String], bold: bool| {
            let y = w.y;
            let mut x = LEFT;
            let font = if bold { Font::Bold } else { Font::Regular };
            let p = w.page();
            for (c, v) in cols.iter().zip(row) {
                let tx = match c.align {
                    Align::Left => x + 1.0,
                    Align::Center => x + c.width / 2.0,
                    Align::Right => x + c.width - 1.0,
                };
                p.text(tx, y, &pdf::fit(v, font, 8.0, c.width - 2.0), font, 8.0, Color::INK, c.align);
                x += c.width;
            }
            p.line(LEFT, y + 1.8, RIGHT, y + 1.8, 0.25, Color::RULE);
            w.y += 5.2;
        };
        for row in rows {
            if self.y + 5.2 > BOTTOM {
                self.new_page();
                draw_header(self);
            }
            draw_row(self, row, false);
        }
        if rows.is_empty() {
            self.ensure(6.0);
            let y = self.y;
            self.page().text(LEFT + 1.0, y, "None", Font::Regular, 8.0, Color::MUTED, Align::Left);
            self.y += 5.2;
        }
        if let Some(t) = total {
            self.ensure(6.0);
            draw_row(self, &t, true);
        }
        self.y += 3.0;
    }

    fn finish(mut self) -> Document {
        if let Some(p) = self.page.take() {
            self.doc.push(p);
        }
        self.doc
    }
}

fn lb(mg: i64) -> String {
    format!("{:.3}", mg_to_lb(mg))
}

fn date(d: Option<NaiveDate>) -> String {
    d.map(|d| d.format("%m/%d/%Y").to_string()).unwrap_or_default()
}

pub fn annual_report_pdf(r: &AnnualReport) -> Vec<u8> {
    let mut w = Writer::new(
        &format!("{} — {}", r.report_name, r.state_name),
        &format!("Season {} ({} – {}) · {}", r.season_label, r.from.format("%b %-d, %Y"), r.to.format("%b %-d, %Y"), r.agency),
    );
    w.kv(&[
        ("Dealer", r.dealer.business_name.clone()),
        ("License no.", r.dealer.license_no.clone()),
        ("Address", r.dealer.address_line()),
        (
            "Contact",
            [r.dealer.contact_name.clone(), r.dealer.phone.clone().unwrap_or_default()]
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" · "),
        ),
        ("Report due", r.due.map(|d| d.format("%b %-d, %Y").to_string()).unwrap_or_else(|| "See state program".into())),
        ("Rules version", format!("{} {}", r.state, r.rules_version)),
    ]);
    w.stats(&[
        ("Purchases", r.totals.purchases.to_string()),
        ("Diggers", r.totals.diggers.to_string()),
        ("Green", format_lb(r.totals.green_mg)),
        ("Dry", format_lb(r.totals.dry_mg)),
        ("Paid", format_money(r.totals.paid_cents)),
    ]);
    w.heading("Purchases by county of harvest");
    let rows: Vec<Vec<String>> = r
        .counties
        .iter()
        .map(|c| {
            vec![
                c.county.clone(),
                c.harvest_state.clone(),
                c.purchases.to_string(),
                c.diggers.to_string(),
                lb(c.green_mg),
                lb(c.dry_mg),
                format_money(c.paid_cents),
            ]
        })
        .collect();
    w.table(
        &[
            col("County", 50.0, Align::Left),
            col("State", 15.0, Align::Left),
            col("Purchases", 22.0, Align::Right),
            col("Diggers", 20.0, Align::Right),
            col("Green lb", 25.0, Align::Right),
            col("Dry lb", 25.0, Align::Right),
            col("Paid", 28.9, Align::Right),
        ],
        &rows,
        Some(vec![
            "Total".into(),
            String::new(),
            r.totals.purchases.to_string(),
            r.totals.diggers.to_string(),
            lb(r.totals.green_mg),
            lb(r.totals.dry_mg),
            format_money(r.totals.paid_cents),
        ]),
    );
    w.heading("Purchases by month");
    let rows: Vec<Vec<String>> = r
        .months
        .iter()
        .map(|m| vec![m.month.clone(), m.purchases.to_string(), lb(m.green_mg), lb(m.dry_mg), format_money(m.paid_cents)])
        .collect();
    w.table(
        &[
            col("Month", 50.0, Align::Left),
            col("Purchases", 30.0, Align::Right),
            col("Green lb", 35.0, Align::Right),
            col("Dry lb", 35.0, Align::Right),
            col("Paid", 35.9, Align::Right),
        ],
        &rows,
        None,
    );
    w.heading("Certification and weight receipts");
    let rows: Vec<Vec<String>> = r
        .batches
        .iter()
        .map(|b| {
            vec![
                b.number.clone(),
                b.status.label().into(),
                b.certify_as.label().into(),
                b.certificate_no.clone().or(b.weight_receipt_no.clone()).unwrap_or_default(),
                date(b.certified_on.or(b.weight_receipt_on)),
                lb(b.stats.green_mg),
                lb(b.stats.dry_mg),
                b.certified_weight_mg.map(lb).unwrap_or_default(),
            ]
        })
        .collect();
    w.table(
        &[
            col("Batch", 30.0, Align::Left),
            col("Status", 22.0, Align::Left),
            col("As", 13.0, Align::Left),
            col("Certificate", 36.0, Align::Left),
            col("Date", 20.0, Align::Left),
            col("Green lb", 21.0, Align::Right),
            col("Dry lb", 21.0, Align::Right),
            col("Cert. lb", 22.9, Align::Right),
        ],
        &rows,
        None,
    );
    w.heading("Sales and exports");
    let rows: Vec<Vec<String>> = r
        .sales
        .iter()
        .map(|s| {
            vec![
                date(Some(s.sold_on)),
                s.buyer_name.clone(),
                s.buyer_state.clone().unwrap_or_default(),
                s.certificate_no.clone().unwrap_or_default(),
                s.condition.label().into(),
                lb(s.weight_mg),
                if s.export { "Yes".into() } else { "No".into() },
            ]
        })
        .collect();
    w.table(
        &[
            col("Date", 22.0, Align::Left),
            col("Buyer", 52.0, Align::Left),
            col("State", 14.0, Align::Left),
            col("Certificate", 38.0, Align::Left),
            col("Cond.", 15.0, Align::Left),
            col("lb", 22.0, Align::Right),
            col("Export", 22.9, Align::Left),
        ],
        &rows,
        None,
    );
    w.heading("Inventory at the end of the period");
    w.stats(&[
        ("Certified", format_lb(r.inventory.certified_mg)),
        ("Sold", format_lb(r.inventory.sold_mg)),
        ("Uncertified green", format_lb(r.inventory.uncertified_green_mg)),
        ("Uncertified dry", format_lb(r.inventory.uncertified_dry_mg)),
    ]);
    if r.totals.voided > 0 || r.totals.out_of_state_mg > 0 {
        w.para(
            &format!(
                "{} voided record(s) are excluded from these totals. {} of the roots bought were dug outside {}.",
                r.totals.voided,
                format_lb(r.totals.out_of_state_mg),
                r.state_name
            ),
            8.5,
        );
    }
    w.y += 10.0;
    w.ensure(20.0);
    let y = w.y + 8.0;
    let p = w.page();
    p.line(LEFT, y, LEFT + 88.0, y, 0.6, Color::INK);
    p.text(LEFT, y + 3.6, "DEALER'S SIGNATURE", Font::Regular, 6.5, Color::MUTED, Align::Left);
    p.line(LEFT + 98.0, y, RIGHT, y, 0.6, Color::INK);
    p.text(LEFT + 98.0, y + 3.6, "DATE", Font::Regular, 6.5, Color::MUTED, Align::Left);
    w.finish().finish()
}

pub fn annual_report_csv(r: &AnnualReport) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(["season", "harvest_state", "county", "purchases", "diggers", "green_lb", "dry_lb", "paid_usd"]).map_err(csv_err)?;
    for c in &r.counties {
        w.write_record([
            r.season_label.clone(),
            c.harvest_state.clone(),
            c.county.clone(),
            c.purchases.to_string(),
            c.diggers.to_string(),
            lb(c.green_mg),
            lb(c.dry_mg),
            format!("{:.2}", c.paid_cents as f64 / 100.0),
        ])
        .map_err(csv_err)?;
    }
    w.write_record([
        r.season_label.clone(),
        "TOTAL".into(),
        String::new(),
        r.totals.purchases.to_string(),
        r.totals.diggers.to_string(),
        lb(r.totals.green_mg),
        lb(r.totals.dry_mg),
        format!("{:.2}", r.totals.paid_cents as f64 / 100.0),
    ])
    .map_err(csv_err)?;
    Ok(String::from_utf8(w.into_inner().map_err(|e| crate::Error::invalid(e.to_string()))?).unwrap_or_default())
}

fn csv_err(e: csv::Error) -> crate::Error {
    crate::Error::invalid(e.to_string())
}

/// One row per purchase, for spreadsheets and the state's records.
pub fn purchases_csv(items: &[Purchase]) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record([
        "serial",
        "purchased_at",
        "season",
        "digger_name",
        "digger_address",
        "photo_id_type",
        "photo_id_number",
        "photo_id_state",
        "harvest_license",
        "harvest_state",
        "harvest_county",
        "harvest_year",
        "harvest_month",
        "condition",
        "root_type",
        "weight_lb",
        "weight_g",
        "price_per_lb_usd",
        "total_usd",
        "land",
        "permission",
        "origin_certificate",
        "batch",
        "verification_code",
        "voided",
        "void_reason",
        "overrides",
    ])
    .map_err(csv_err)?;
    for p in items {
        w.write_record([
            p.serial.clone(),
            p.purchased_at.format("%Y-%m-%d %H:%M").to_string(),
            p.season.to_string(),
            p.digger.full_name(),
            p.digger.address_line(),
            p.digger.id_type.label().to_string(),
            p.digger.id_number.clone().unwrap_or_default(),
            p.digger.id_state.clone().unwrap_or_default(),
            p.digger.license_no.clone().unwrap_or_default(),
            p.harvest_state.clone(),
            p.harvest_county.clone().unwrap_or_default(),
            p.harvest_year.to_string(),
            p.harvest_month.map(|m| m.to_string()).unwrap_or_default(),
            p.condition.as_str().to_string(),
            p.root_type.label().to_string(),
            lb(p.weight_mg),
            format!("{:.1}", p.weight_mg as f64 / 1000.0),
            p.price_per_lb_cents.map(|c| format!("{:.2}", c as f64 / 100.0)).unwrap_or_default(),
            format!("{:.2}", p.total_cents as f64 / 100.0),
            p.land_kind.label().to_string(),
            p.permission_summary.clone().unwrap_or_default(),
            p.origin_certificate.clone().unwrap_or_default(),
            p.batch_number.clone().unwrap_or_default(),
            p.verification_code.clone(),
            if p.voided { "yes".into() } else { "no".into() },
            p.void_reason.clone().unwrap_or_default(),
            p.overrides.iter().map(|o| format!("{}: {}", o.code, o.reason)).collect::<Vec<_>>().join("; "),
        ])
        .map_err(csv_err)?;
    }
    Ok(String::from_utf8(w.into_inner().map_err(|e| crate::Error::invalid(e.to_string()))?).unwrap_or_default())
}

/// The certification packet: summary, ledger and the state copy of every form.
pub fn packet_pdf(store: &Store, registry: &RulesRegistry, rules: &StateRules, batch: &Batch) -> Result<Vec<u8>> {
    let dealer = store.dealer()?;
    let (purchases, _) = store.purchases(&PurchaseFilter { batch_id: Some(batch.id), limit: Some(10_000), ..Default::default() })?;
    let mut w = Writer::new(
        &format!("Certification packet — batch {}", batch.number),
        &format!("{} · season {} · certify as {}", rules.name, season_label(batch.season), batch.certify_as.label().to_lowercase()),
    );
    w.kv(&[
        ("Dealer", dealer.business_name.clone()),
        ("License no.", dealer.license_no.clone()),
        ("Address", dealer.address_line()),
        ("Phone", dealer.phone.clone().unwrap_or_default()),
        ("Certifying agency", rules.certification.certified_by.clone().unwrap_or_else(|| rules.agency.name.clone())),
        ("Status", batch.status.label().to_string()),
    ]);
    let s = &batch.stats;
    w.stats(&[
        ("Purchases", s.purchases.to_string()),
        ("Diggers", s.diggers.to_string()),
        ("Green bought", format_lb(s.green_mg)),
        ("Dry bought", format_lb(s.dry_mg)),
        ("Paid", format_money(s.paid_cents)),
    ]);
    w.stats(&[
        ("Expected dry", format_lb(s.expected_dry_mg)),
        ("Dried weight", batch.dried_weight_mg.map(format_lb).unwrap_or_else(|| "—".into())),
        (
            "Green:dry ratio",
            s.observed_ratio
                .map(|r| format!("{r:.2} : 1"))
                .unwrap_or_else(|| format!("{:.1} : 1 (state)", rules.certification.drying_ratio)),
        ),
        ("Certified", batch.certified_weight_mg.map(format_lb).unwrap_or_else(|| "—".into())),
    ]);
    if let Some(sub) = &rules.certification.submission {
        w.para(sub, 8.5);
    }
    if !s.counties.is_empty() {
        w.para(&format!("Counties of harvest: {}.", s.counties.join(", ")), 8.5);
    }
    w.heading("Purchase records in this batch");
    let rows: Vec<Vec<String>> = purchases
        .iter()
        .map(|p| {
            vec![
                p.serial.clone(),
                p.purchased_at.format("%m/%d/%Y").to_string(),
                p.digger.full_name(),
                p.digger.id_number.clone().unwrap_or_default(),
                p.harvest_county
                    .clone()
                    .map(|c| if p.harvest_state == rules.state { c } else { format!("{c}, {}", p.harvest_state) })
                    .unwrap_or_default(),
                p.harvest_year.to_string(),
                p.condition.label().into(),
                lb(p.weight_mg),
            ]
        })
        .collect();
    let green: i64 = purchases.iter().filter(|p| p.condition == Condition::Green).map(|p| p.weight_mg).sum();
    let dry: i64 = purchases.iter().filter(|p| p.condition == Condition::Dry).map(|p| p.weight_mg).sum();
    w.table(
        &[
            col("Record", 22.0, Align::Left),
            col("Date", 20.0, Align::Left),
            col("Seller", 42.0, Align::Left),
            col("Photo ID", 28.0, Align::Left),
            col("County", 28.0, Align::Left),
            col("Year", 11.0, Align::Right),
            col("Cond.", 13.0, Align::Left),
            col("lb", 21.9, Align::Right),
        ],
        &rows,
        Some(vec![
            "Total".into(),
            String::new(),
            String::new(),
            String::new(),
            format!("green {}", lb(green)),
            String::new(),
            "dry".into(),
            lb(dry),
        ]),
    );
    w.y += 8.0;
    w.ensure(18.0);
    let y = w.y + 8.0;
    let p = w.page();
    p.line(LEFT, y, LEFT + 88.0, y, 0.6, Color::INK);
    p.text(LEFT, y + 3.6, "DEALER'S SIGNATURE", Font::Regular, 6.5, Color::MUTED, Align::Left);
    p.line(LEFT + 98.0, y, RIGHT, y, 0.6, Color::INK);
    p.text(LEFT + 98.0, y + 3.6, "INSPECTOR / DATE", Font::Regular, 6.5, Color::MUTED, Align::Left);
    let mut doc = w.finish();
    if let Some(layout) = registry.form(&rules.records.purchase_form) {
        let copy = layout.copies.get(1).or(layout.copies.first()).cloned().unwrap_or_default();
        for pch in &purchases {
            let ctx = forms::purchase_record_context(rules, &dealer, pch);
            doc.push(forms::render_page(layout, &ctx, &copy));
        }
    }
    Ok(doc.finish())
}

/// A digger's own record of the season's sales.
pub fn digger_record_pdf(store: &Store, rules: &StateRules, digger: &Digger, season: i32) -> Result<Vec<u8>> {
    let dealer = store.dealer()?;
    let (purchases, _) = store.purchases(&PurchaseFilter {
        season: Some(season),
        digger_id: Some(digger.id),
        include_voided: true,
        limit: Some(10_000),
        ..Default::default()
    })?;
    let totals = store.digger_season_totals(digger.id, season)?;
    let mut w = Writer::new(
        &format!("Season record — {}", digger.full_name()),
        &format!("Ginseng sold to {} · {} season {}", dealer.business_name, rules.name, season_label(season)),
    );
    w.kv(&[
        ("Seller", digger.full_name()),
        ("Address", digger.address_line()),
        ("Photo ID", digger.id_masked().unwrap_or_default()),
        ("Harvest license", digger.license_no.clone().unwrap_or_else(|| "—".into())),
        ("Dealer", dealer.business_name.clone()),
        ("Dealer license", dealer.license_no.clone()),
    ]);
    w.stats(&[
        ("Sales", totals.purchases.to_string()),
        ("Green", format_lb(totals.green_mg)),
        ("Dry", format_lb(totals.dry_mg)),
        ("Paid", format_money(totals.paid_cents)),
    ]);
    let rows: Vec<Vec<String>> = purchases
        .iter()
        .map(|p| {
            vec![
                p.purchased_at.format("%m/%d/%Y").to_string(),
                format!("{}{}", p.serial, if p.voided { " (void)" } else { "" }),
                p.condition.label().into(),
                p.harvest_county.clone().unwrap_or_default(),
                lb(p.weight_mg),
                p.price_per_lb_cents.map(format_money).unwrap_or_default(),
                format_money(p.total_cents),
                p.verification_code.clone(),
            ]
        })
        .collect();
    w.heading("Sales");
    w.table(
        &[
            col("Date", 22.0, Align::Left),
            col("Record", 28.0, Align::Left),
            col("Cond.", 15.0, Align::Left),
            col("County", 30.0, Align::Left),
            col("lb", 20.0, Align::Right),
            col("Price/lb", 22.0, Align::Right),
            col("Paid", 24.0, Align::Right),
            col("Code", 24.9, Align::Left),
        ],
        &rows,
        None,
    );
    w.para("Each record's code can be checked against the dealer's ledger. Keep this statement with your own records.", 8.0);
    Ok(w.finish().finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_report_renders() {
        let (_d, store) = crate::db::tests::new_store();
        let reg = RulesRegistry::embedded().unwrap();
        let rules = reg.get("NC").unwrap();
        let r = annual_report(&store, rules, 2026).unwrap();
        assert_eq!(r.totals.purchases, 0);
        assert_eq!(r.due, NaiveDate::from_ymd_opt(2027, 4, 30));
        crate::pdf::tests::assert_valid_pdf(&annual_report_pdf(&r));
        assert!(annual_report_csv(&r).unwrap().starts_with("season,"));
    }
}
