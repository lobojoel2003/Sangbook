//! A realistic, entirely fictional demo ledger for training, screenshots and
//! end-to-end tests. Every name, ID number and phone number is made up
//! (phone numbers use the reserved 555-01xx range).

use crate::api::App;
use crate::dates::season_for;
use crate::error::{Error, Result};
use crate::units::lb_to_mg;
use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use serde_json::{json, Value};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (self.next() % 10_000) as f64 / 10_000.0 * (hi - lo)
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next() % items.len() as u64) as usize]
    }
}

const DIGGERS: &[(&str, &str, &str, &str, &str, &str)] = &[
    // first, last, street, city, zip, county
    ("Wendell", "Asher", "44 Clear Creek Rd", "Hyden", "41749", "Leslie"),
    ("Opal", "Sizemore", "1290 Hwy 699", "Hindman", "41822", "Knott"),
    ("Ray", "Hensley", "7 Bull Creek Hollow", "Hazard", "41701", "Perry"),
    ("June", "Caudill", "310 Rockhouse Rd", "Whitesburg", "41858", "Letcher"),
    ("Boone", "Fugate", "88 Quicksand Rd", "Jackson", "41339", "Breathitt"),
    ("Lettie", "Napier", "15 Lost Creek Rd", "Hazard", "41701", "Perry"),
    ("Corbin", "Ritchie", "2201 Troublesome Creek Rd", "Hindman", "41822", "Knott"),
    ("Mavis", "Gayheart", "506 Carr Fork Rd", "Hazard", "41701", "Perry"),
    ("Arlie", "Begley", "61 Cutshin Rd", "Hyden", "41749", "Leslie"),
    ("Nell", "Couch", "903 Big Creek Rd", "Manchester", "40962", "Clay"),
    ("Harlan", "Noble", "17 Booneville Pike", "Booneville", "41314", "Owsley"),
    ("Ivy", "Turner", "430 Frozen Creek Rd", "Jackson", "41339", "Breathitt"),
    ("Ezra", "Bowling", "12 Laurel Fork Rd", "Hyden", "41749", "Leslie"),
    ("Clyde", "Holbrook", "75 Line Fork Rd", "Whitesburg", "41858", "Letcher"),
];

const LANDOWNERS: &[&str] =
    &["Estill Combs", "Verna Smith", "Hollis Brashear", "Dorothy Cornett", "Pearl Stacy", "Odell Spencer", "Ruby Amburgey", "Otis Feltner"];

fn ok(app: &App, cmd: &str, args: Value) -> Result<Value> {
    app.call(cmd, args).map_err(|e| Error::Invalid(format!("demo seed: {cmd}: {}", e.message)))
}

/// Creates the demo ledger in an empty data folder and returns the recovery key.
pub fn seed(app: &App, passphrase: &str) -> Result<String> {
    let setup = ok(
        app,
        "setup",
        json!({
            "passphrase": passphrase,
            "dealer": {
                "business_name": "Laurel Fork Root Co.",
                "contact_name": "Della Ritchie",
                "license_state": "KY",
                "license_no": "KY-GD-0417",
                "license_expires": "2027-08-31",
                "street": "PO Box 117",
                "city": "Hindman",
                "state": "KY",
                "zip": "41822",
                "county": "Knott",
                "phone": "(606) 555-0117",
            },
            "preferences": { "default_green_price_cents": 18_500, "default_dry_price_cents": 62_000, "auto_lock_minutes": 0 }
        }),
    )?;
    // Seven blocks of 25 serial-numbered forms, as a state might issue them.
    for (i, first) in [10451, 10476, 11826, 11851, 12601, 12626, 13976].iter().enumerate() {
        ok(app, "serial_book_add", json!({ "first": first, "last": first + 24, "note": format!("Demo block {}", i + 1) }))?;
    }
    ok(
        app,
        "scale_config_set",
        json!({ "config": { "mode": "simulated", "legal_for_trade": true, "make_model": "Demo bench scale", "ntep_cc": "DEMO-000", "inspection_expires": "2027-06-30" } }),
    )?;

    let today = app.today();
    let rules_start = crate::dates::MonthDay::new(9, 1).expect("date");
    let season = season_for(today, rules_start);
    let first_day = NaiveDate::from_ymd_opt(season, 9, 2).expect("date");
    let last_day = (today - Duration::days(1)).min(NaiveDate::from_ymd_opt(season, 12, 20).expect("date"));

    let mut rng = Rng(0x5A16_B00C_2026);
    let mut digger_ids = Vec::new();
    for (i, (first, last, street, city, zip, county)) in DIGGERS.iter().enumerate() {
        let dob = NaiveDate::from_ymd_opt(1950 + (i as i32 * 3) % 50, 1 + (i as u32 * 5) % 12, 1 + (i as u32 * 7) % 27).expect("date");
        let expires = if i == 6 {
            NaiveDate::from_ymd_opt(season, 10, 1)
        } else {
            NaiveDate::from_ymd_opt(season + 2 + (i as i32 % 4), 1 + (i as u32 % 12), 15)
        };
        let d = ok(
            app,
            "digger_save",
            json!({ "digger": {
                "first_name": first, "last_name": last, "street": street, "city": city, "state": "KY", "zip": zip, "county": county,
                "dob": dob, "phone": format!("(606) 555-01{:02}", 20 + i), "id_type": "drivers_license",
                "id_number": format!("K{:08}", 31_000_000 + (i as u64 * 7_919_317 + 104_729) % 9_000_000), "id_state": "KY", "id_expires": expires,
            }}),
        )?;
        let id = d["id"].as_i64().expect("id");
        if i % 5 == 4 {
            ok(
                app,
                "permission_add",
                json!({ "permission": { "digger_id": id, "kind": "own", "state": "KY", "county": county, "property": format!("{street}, {city}") } }),
            )?;
        } else {
            ok(
                app,
                "permission_add",
                json!({ "permission": {
                    "digger_id": id, "kind": "private", "landowner_name": LANDOWNERS[i % LANDOWNERS.len()], "landowner_phone": format!("(606) 555-01{:02}", 60 + i),
                    "property": format!("Ridge tract off {street}"), "county": county, "state": "KY", "valid_from": first_day, "valid_to": NaiveDate::from_ymd_opt(season, 12, 31),
                    "written": true,
                }}),
            )?;
        }
        digger_ids.push((id, county.to_string()));
    }

    // Purchases across the season, busiest in October.
    let mut purchase_ids: Vec<(i64, NaiveDate, &'static str)> = Vec::new();
    let mut day = first_day;
    while day <= last_day {
        let weekday = day.weekday().num_days_from_monday();
        let busy = match day.month() {
            9 => 1.4,
            10 => 2.6,
            11 => 1.8,
            _ => 1.1,
        };
        let n = if weekday == 6 { 0 } else { (rng.range(0.0, busy * 1.6)) as usize };
        // Sellers arrive through the day, so form numbers follow the clock.
        let mut minute = 8 * 60 + 40 + (rng.next() % 40) as u32;
        for _ in 0..n {
            let (gid, county) = rng.pick(&digger_ids).clone();
            let perms = ok(app, "digger_get", json!({ "id": gid }))?;
            let perm = &perms["permissions"][0];
            let dry_ok = day >= NaiveDate::from_ymd_opt(season, 9, 15).expect("date");
            let dry = dry_ok && rng.range(0.0, 1.0) < if day.month() >= 11 { 0.7 } else { 0.4 };
            let month_factor = (day.month() as f64 - 9.0) * 0.04;
            let (weight, price) = if dry {
                (rng.range(0.12, 1.4), rng.range(0.92 + month_factor, 1.08 + month_factor) * 620.0)
            } else {
                (rng.range(0.4, 3.8), rng.range(0.9, 1.1) * 185.0)
            };
            minute = (minute + 25 + (rng.next() % 110) as u32).min(17 * 60 + 50);
            let at = day.and_time(NaiveTime::from_hms_opt(minute / 60, minute % 60, 0).expect("time"));
            let harvest_month = if day.month() >= 9 && day.month() <= 11 { day.month() } else { 11 };
            let mg = lb_to_mg((weight * 1000.0).round() / 1000.0);
            let kind = perm["kind"].as_str().unwrap_or("private");
            let mut draft = json!({
                "digger_id": gid, "purchased_at": at, "harvest_county": county, "harvest_year": season, "harvest_month": harvest_month,
                "land_kind": kind, "permission_id": perm["id"], "condition": if dry { "dry" } else { "green" },
                "root_type": if rng.range(0.0, 1.0) < 0.08 { "woodsgrown" } else { "wild" },
                "weight_mg": mg, "weight_source": "scale", "scale_stable": true,
                "scale_raw": format!("ST,GS,+{:09.3} lb", crate::units::mg_to_lb(mg)),
                "price_per_lb_cents": ((price * 100.0) / 500.0).round() as i64 * 500, "attested": true,
            });
            if kind == "own" {
                draft["permission_id"] = Value::Null;
            }
            let mut overrides = vec![];
            // Corbin's license expired Oct 1: the dealer saw the renewal receipt.
            if gid == digger_ids[6].0 && day > NaiveDate::from_ymd_opt(season, 10, 1).expect("date") {
                overrides.push(json!({ "code": "ID_EXPIRED", "reason": "Saw DMV renewal receipt; new card in the mail" }));
            }
            match app.call("purchase_create", json!({ "draft": draft, "overrides": overrides })) {
                Ok(p) => purchase_ids.push((p["id"].as_i64().expect("id"), day, if dry { "dry" } else { "green" })),
                Err(e) if e.code == "BLOCKED" => log::debug!("demo: skipped a blocked purchase: {}", e.message),
                Err(e) => return Err(Error::Invalid(format!("demo seed: purchase_create: {}", e.message))),
            }
        }
        day += Duration::days(1);
    }

    if let Some((vid, _, _)) = purchase_ids.iter().find(|(_, d, _)| d.month() == 10).copied() {
        ok(app, "purchase_void", json!({ "id": vid, "reason": "Keyed the wrong digger; re-entered on the next form" }))?;
        purchase_ids.retain(|(id, _, _)| *id != vid);
    }

    // Batch 1: September–October dry roots, certified.
    let oct_end = NaiveDate::from_ymd_opt(season, 10, 31).expect("date");
    let b1 = ok(app, "batch_create", json!({ "certify_as": "dry", "label": "Early dry lot" }))?;
    let b1_ids: Vec<i64> = purchase_ids.iter().filter(|(_, d, c)| *c == "dry" && *d <= oct_end).map(|(id, _, _)| *id).collect();
    if !b1_ids.is_empty() {
        ok(app, "batch_assign", json!({ "id": b1["id"], "purchase_ids": b1_ids }))?;
        let b = ok(app, "batch_get", json!({ "id": b1["id"] }))?;
        let dry_mg = b["batch"]["stats"]["dry_mg"].as_i64().unwrap_or(0);
        ok(
            app,
            "batch_drying",
            json!({ "id": b1["id"], "dried_weight_mg": dry_mg - dry_mg / 200, "dried_on": NaiveDate::from_ymd_opt(season, 11, 6) }),
        )?;
        ok(
            app,
            "batch_certify",
            json!({ "id": b1["id"], "certificate_no": format!("KY-{season}-EC-0318"), "certified_weight_mg": dry_mg - dry_mg / 200, "certified_on": NaiveDate::from_ymd_opt(season, 11, 12), "inspector": "KDA inspector (demo)" }),
        )?;
        ok(
            app,
            "sale_create",
            json!({ "sale": { "sold_on": NaiveDate::from_ymd_opt(season, 11, 20), "buyer_name": "Blue Ridge Root Exports (demo)", "buyer_license": "NC-D-0000", "buyer_state": "NC", "batch_id": b1["id"], "condition": "dry", "weight_mg": (dry_mg - dry_mg / 200) * 3 / 5, "total_cents": 1_980_000, "export": true } }),
        )?;
    }

    // Batch 2: September–October green roots, dried and sealed for certification.
    let b2 = ok(app, "batch_create", json!({ "certify_as": "dry", "label": "Green roots, dried on racks" }))?;
    let b2_ids: Vec<i64> = purchase_ids.iter().filter(|(_, d, c)| *c == "green" && *d <= oct_end).map(|(id, _, _)| *id).collect();
    if !b2_ids.is_empty() {
        ok(app, "batch_assign", json!({ "id": b2["id"], "purchase_ids": b2_ids }))?;
        let b = ok(app, "batch_get", json!({ "id": b2["id"] }))?;
        let green_mg = b["batch"]["stats"]["green_mg"].as_i64().unwrap_or(0);
        ok(
            app,
            "batch_drying",
            json!({ "id": b2["id"], "dried_weight_mg": (green_mg as f64 / 3.12) as i64, "dried_on": NaiveDate::from_ymd_opt(season, 11, 28) }),
        )?;
        ok(app, "batch_seal", json!({ "id": b2["id"] }))?;
    }

    // Batch 3: November dry roots, still open.
    let b3 = ok(app, "batch_create", json!({ "certify_as": "dry", "label": "November dry" }))?;
    let b3_ids: Vec<i64> = purchase_ids.iter().filter(|(_, d, c)| *c == "dry" && d.month() == 11).map(|(id, _, _)| *id).collect();
    if !b3_ids.is_empty() {
        ok(app, "batch_assign", json!({ "id": b3["id"], "purchase_ids": b3_ids }))?;
    }

    if let Some((pid, _, _)) = purchase_ids.last() {
        ok(app, "receipt_text", json!({ "id": pid, "phone": "(606) 555-0120" }))?;
    }
    Ok(setup["recovery_key"].as_str().unwrap_or_default().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::AppConfig;
    use crate::db::keyring::KdfParams;

    #[test]
    fn demo_ledger_seeds_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::new(dir.path());
        cfg.kdf = KdfParams::fast();
        cfg.fixed_now = chrono::NaiveDateTime::parse_from_str("2026-12-17 14:20:00", "%Y-%m-%d %H:%M:%S").ok();
        let app = App::new(cfg).unwrap();
        seed(&app, "demo passphrase").unwrap();
        let dash = app.call("dashboard", json!({})).unwrap();
        assert!(dash["season"]["purchases"].as_i64().unwrap() > 60, "{}", dash["season"]);
        assert!(dash["season"]["diggers"].as_i64().unwrap() >= 12);
        let batches = app.call("batches_list", json!({})).unwrap();
        let statuses: Vec<&str> = batches.as_array().unwrap().iter().map(|b| b["status"].as_str().unwrap()).collect();
        assert!(statuses.contains(&"certified") && statuses.contains(&"sealed") && statuses.contains(&"open"), "{statuses:?}");
        assert!(app.call("audit_verify", json!({})).unwrap()["intact"].as_bool().unwrap());
        // The demo should never run out of form numbers mid-season.
        assert!(dash["serials_left"].as_i64().unwrap() > 0, "{}", dash["serials_left"]);
        let recent = &dash["recent"][0]["purchased_at"];
        assert!(recent.as_str().unwrap().starts_with("2026-12-1"), "{recent}");
    }
}
