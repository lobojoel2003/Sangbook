//! Parser for the PDF417 barcode on the back of US and Canadian driver's
//! licenses and ID cards (AAMVA Card Design Standard, versions 1–10).
//!
//! USB and Bluetooth 2D scanners usually work as keyboard wedges: they type
//! the decoded barcode into whatever field has focus. Control characters are
//! often mangled on the way (record separators dropped, carriage returns
//! turned into newlines), so the parser locates data elements by their
//! three-letter IDs rather than trusting the header offsets.

use crate::error::{Error, Result};
use chrono::NaiveDate;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct IdCard {
    /// Issuer identification number from the header, e.g. `636046`.
    pub issuer_iin: Option<String>,
    /// Two-letter jurisdiction that issued the card.
    pub issuer_state: Option<String>,
    pub aamva_version: Option<u32>,
    /// `DL` (driver's license) or `ID` (identification card).
    pub document_type: Option<String>,
    pub id_number: Option<String>,
    pub first_name: Option<String>,
    pub middle_name: Option<String>,
    pub last_name: Option<String>,
    pub suffix: Option<String>,
    pub dob: Option<NaiveDate>,
    pub issued: Option<NaiveDate>,
    pub expires: Option<NaiveDate>,
    pub sex: Option<String>,
    pub street: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub zip: Option<String>,
    pub country: Option<String>,
    /// Every element found, keyed by element ID (`DAQ`, `DCS`, ...).
    pub elements: BTreeMap<String, String>,
}

/// Element IDs we recognise when splitting a mangled scan.
const KNOWN: &[&str] = &[
    "DAA", "DAB", "DAC", "DAD", "DAE", "DAF", "DAG", "DAH", "DAI", "DAJ", "DAK", "DAL", "DAM", "DAN", "DAO", "DAP", "DAQ", "DAR", "DAS",
    "DAT", "DAU", "DAV", "DAW", "DAX", "DAY", "DAZ", "DBA", "DBB", "DBC", "DBD", "DBE", "DBF", "DBG", "DBH", "DBI", "DBJ", "DBK", "DBL",
    "DBM", "DBN", "DBO", "DBP", "DBQ", "DBR", "DBS", "DCA", "DCB", "DCD", "DCE", "DCF", "DCG", "DCH", "DCI", "DCJ", "DCK", "DCL", "DCM",
    "DCN", "DCO", "DCP", "DCQ", "DCR", "DCS", "DCT", "DCU", "DDA", "DDB", "DDC", "DDD", "DDE", "DDF", "DDG", "DDH", "DDI", "DDJ", "DDK",
    "DDL",
];

/// AAMVA issuer identification numbers for US jurisdictions.
const IIN: &[(&str, &str)] = &[
    ("636000", "VA"),
    ("636001", "NY"),
    ("636002", "MA"),
    ("636003", "MD"),
    ("636004", "NC"),
    ("636005", "SC"),
    ("636006", "CT"),
    ("636007", "LA"),
    ("636008", "MT"),
    ("636009", "NM"),
    ("636010", "FL"),
    ("636011", "DE"),
    ("636014", "CA"),
    ("636015", "TX"),
    ("636018", "IA"),
    ("636020", "CO"),
    ("636021", "AR"),
    ("636022", "KS"),
    ("636023", "OH"),
    ("636024", "VT"),
    ("636025", "PA"),
    ("636026", "AZ"),
    ("636029", "OR"),
    ("636030", "MO"),
    ("636031", "WI"),
    ("636032", "MI"),
    ("636033", "AL"),
    ("636034", "ND"),
    ("636035", "IL"),
    ("636036", "NJ"),
    ("636037", "IN"),
    ("636038", "MN"),
    ("636039", "NH"),
    ("636040", "UT"),
    ("636041", "ME"),
    ("636042", "SD"),
    ("636043", "DC"),
    ("636045", "WA"),
    ("636046", "KY"),
    ("636047", "HI"),
    ("636049", "NV"),
    ("636050", "ID"),
    ("636051", "MS"),
    ("636052", "RI"),
    ("636053", "TN"),
    ("636054", "NE"),
    ("636055", "GA"),
    ("636058", "OK"),
    ("636059", "AK"),
    ("636060", "WY"),
    ("636061", "WV"),
];

pub fn state_for_iin(iin: &str) -> Option<&'static str> {
    IIN.iter().find(|(k, _)| *k == iin).map(|(_, v)| *v)
}

/// Quick test used by the UI to decide whether typed input is a barcode scan.
pub fn looks_like_scan(raw: &str) -> bool {
    raw.contains("ANSI ") || raw.contains("AAMVA") || (raw.contains("DAQ") && (raw.contains("DCS") || raw.contains("DAA")))
}

pub fn parse(raw: &str) -> Result<IdCard> {
    if raw.trim().is_empty() {
        return Err(Error::invalid("the ID scan was empty"));
    }
    let mut card = IdCard::default();

    // Header: "ANSI " or "AAMVA" + IIN(6) + version(2) [+ jurisdiction version(2) + entries(2)].
    let header_at = raw.find("ANSI ").map(|i| i + 5).or_else(|| raw.find("AAMVA").map(|i| i + 5));
    if let Some(at) = header_at {
        let rest: String = raw[at..].chars().take(8).collect();
        if rest.len() >= 6 && rest[..6].chars().all(|c| c.is_ascii_digit()) {
            card.issuer_iin = Some(rest[..6].to_string());
            card.issuer_state = state_for_iin(&rest[..6]).map(str::to_string);
            if rest.len() >= 8 {
                card.aamva_version = rest[6..8].parse().ok();
            }
        }
    }

    // Normalise separators, then walk the text finding element IDs at line starts
    // (or glued to the "DL"/"ID" subfile designator).
    let text: String = raw.replace("\r\n", "\n").replace(['\r', '\u{1e}', '\u{1c}', '\u{1d}'], "\n");
    for line in text.split('\n') {
        let line = line.trim_end();
        if line.len() < 4 {
            continue;
        }
        let candidate = subfile_start(line).unwrap_or(line);
        if candidate.len() >= 3 && candidate.is_char_boundary(3) {
            let id = &candidate[..3];
            if KNOWN.contains(&id) {
                let value = candidate[3..].trim().to_string();
                if !value.is_empty() {
                    card.elements.entry(id.to_string()).or_insert(value);
                }
            }
        }
        if card.document_type.is_none() {
            if line.contains("DLDAQ") || line.contains("DLDCA") || line.contains("DLDCS") {
                card.document_type = Some("DL".into());
            } else if line.contains("IDDAQ") || line.contains("IDDCS") {
                card.document_type = Some("ID".into());
            }
        }
    }

    if card.elements.is_empty() {
        return Err(Error::invalid("that scan did not contain AAMVA ID data; scan the PDF417 barcode on the back of the card"));
    }

    let get = |k: &str| card.elements.get(k).map(|s| clean(s)).filter(|s| !s.is_empty() && !is_none(s));

    card.id_number = get("DAQ");
    card.last_name = get("DCS").or_else(|| get("DAB"));
    card.first_name = get("DAC").or_else(|| get("DCT").map(|v| v.split([',', ' ']).next().unwrap_or("").to_string()));
    card.middle_name = get("DAD")
        .or_else(|| get("DCT").and_then(|v| v.split_once([',', ' ']).map(|(_, m)| m.trim().to_string())).filter(|m| !m.is_empty()));
    card.suffix = get("DCU").or_else(|| get("DAE"));
    if card.last_name.is_none() {
        // Version 1 cards carry the full name in DAA as "LAST,FIRST,MIDDLE".
        if let Some(full) = get("DAA") {
            let parts: Vec<&str> = full.split([',', '$']).map(str::trim).collect();
            card.last_name = parts.first().map(|s| s.to_string());
            card.first_name = card.first_name.take().or_else(|| parts.get(1).map(|s| s.to_string()));
            card.middle_name = card.middle_name.take().or_else(|| parts.get(2).map(|s| s.to_string()));
        }
    }
    card.street = get("DAG");
    card.city = get("DAI");
    card.state = get("DAJ");
    card.zip = get("DAK").map(|z| {
        let digits: String = z.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if digits.len() == 9 && digits.chars().all(|c| c.is_ascii_digit()) && digits.ends_with("0000") {
            digits[..5].to_string()
        } else if digits.len() == 9 && digits.chars().all(|c| c.is_ascii_digit()) {
            format!("{}-{}", &digits[..5], &digits[5..])
        } else {
            digits
        }
    });
    card.country = get("DCG");
    card.sex = get("DBC").map(|s| match s.as_str() {
        "1" | "M" => "M".to_string(),
        "2" | "F" => "F".to_string(),
        "9" | "X" => "X".to_string(),
        other => other.to_string(),
    });
    let canada = card.country.as_deref() == Some("CAN");
    let iso_dates = card.aamva_version == Some(1) || canada;
    card.dob = get("DBB").and_then(|v| parse_date(&v, iso_dates));
    card.expires = get("DBA").and_then(|v| parse_date(&v, iso_dates));
    card.issued = get("DBD").and_then(|v| parse_date(&v, iso_dates));
    if card.issuer_state.is_none() {
        card.issuer_state = card.state.clone();
    }
    if card.document_type.is_none() {
        card.document_type = Some("DL".into());
    }
    if card.id_number.is_none() {
        return Err(Error::invalid("the ID scan has no customer ID number (DAQ)"));
    }
    Ok(card)
}

fn subfile_start(line: &str) -> Option<&str> {
    for tag in ["DL", "ID"] {
        let mut from = 0;
        while let Some(pos) = line[from..].find(tag) {
            let at = from + pos + 2;
            if line.len() >= at + 3 && line.is_char_boundary(at + 3) && KNOWN.contains(&&line[at..at + 3]) {
                // The header line has subfile designators like "DL00410278"; the
                // data starts at the last DL/ID that is followed by an element ID.
                return Some(&line[at..]);
            }
            from = from + pos + 1;
        }
    }
    None
}

fn clean(s: &str) -> String {
    s.trim().trim_end_matches(',').split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_none(s: &str) -> bool {
    matches!(s.to_ascii_uppercase().as_str(), "NONE" | "UNAVL" | "UNKNOWN" | "N/A")
}

fn parse_date(v: &str, iso_first: bool) -> Option<NaiveDate> {
    let digits: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 8 {
        return None;
    }
    let iso = || NaiveDate::parse_from_str(&digits, "%Y%m%d").ok().filter(|d| (1900..=2200).contains(&chrono::Datelike::year(d)));
    let us = || NaiveDate::parse_from_str(&digits, "%m%d%Y").ok();
    if iso_first {
        iso().or_else(us)
    } else {
        us().or_else(iso)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AAMVA 2016 sample card, as a keyboard wedge scanner types it.
    const SAMPLE_V8: &str = "@\n\u{1e}\rANSI 636046080002DL00410278ZK03190008DLDAQK12345678\nDCSDIGGER\nDDEN\nDACJANE\nDDFN\nDADMARIE\nDDGN\nDCAD\nDCBNONE\nDCDNONE\nDBD06062022\nDBB10151984\nDBA10152030\nDBC2\nDAU065 in\nDAYBRO\nDAG100 HOLLOW RD\nDAIHAZARD\nDAJKY\nDAK417010000  \nDCF0123456789\nDCGUSA\nDDAF\nDDB12102018\rZKZKA\r";

    #[test]
    fn parses_a_modern_kentucky_card() {
        let c = parse(SAMPLE_V8).unwrap();
        assert_eq!(c.issuer_iin.as_deref(), Some("636046"));
        assert_eq!(c.issuer_state.as_deref(), Some("KY"));
        assert_eq!(c.aamva_version, Some(8));
        assert_eq!(c.document_type.as_deref(), Some("DL"));
        assert_eq!(c.id_number.as_deref(), Some("K12345678"));
        assert_eq!(c.first_name.as_deref(), Some("JANE"));
        assert_eq!(c.middle_name.as_deref(), Some("MARIE"));
        assert_eq!(c.last_name.as_deref(), Some("DIGGER"));
        assert_eq!(c.dob, NaiveDate::from_ymd_opt(1984, 10, 15));
        assert_eq!(c.expires, NaiveDate::from_ymd_opt(2030, 10, 15));
        assert_eq!(c.issued, NaiveDate::from_ymd_opt(2022, 6, 6));
        assert_eq!(c.sex.as_deref(), Some("F"));
        assert_eq!(c.street.as_deref(), Some("100 HOLLOW RD"));
        assert_eq!(c.city.as_deref(), Some("HAZARD"));
        assert_eq!(c.state.as_deref(), Some("KY"));
        assert_eq!(c.zip.as_deref(), Some("41701"));
        assert_eq!(c.country.as_deref(), Some("USA"));
    }

    #[test]
    fn survives_scanners_that_drop_control_characters() {
        let mangled = SAMPLE_V8.replace(['\u{1e}', '\r'], "");
        let c = parse(&mangled).unwrap();
        assert_eq!(c.id_number.as_deref(), Some("K12345678"));
        assert_eq!(c.last_name.as_deref(), Some("DIGGER"));
    }

    #[test]
    fn parses_version_one_full_name_and_iso_dates() {
        let v1 = "@\n\u{1e}\rANSI 6360370101DL00290187DLDAAWOODS,ROY,LEE\nDAG22 RIDGE LN\nDAIBLOOMINGTON\nDAJIN\nDAK47401\nDAQ1234-56-7890\nDBA20290101\nDBB19700315\nDBC1\r";
        let c = parse(v1).unwrap();
        assert_eq!(c.aamva_version, Some(1));
        assert_eq!(c.issuer_state.as_deref(), Some("IN"));
        assert_eq!(c.last_name.as_deref(), Some("WOODS"));
        assert_eq!(c.first_name.as_deref(), Some("ROY"));
        assert_eq!(c.middle_name.as_deref(), Some("LEE"));
        assert_eq!(c.dob, NaiveDate::from_ymd_opt(1970, 3, 15));
        assert_eq!(c.expires, NaiveDate::from_ymd_opt(2029, 1, 1));
        assert_eq!(c.sex.as_deref(), Some("M"));
    }

    #[test]
    fn rejects_non_id_input() {
        assert!(parse("").is_err());
        assert!(parse("hello world").is_err());
        assert!(looks_like_scan(SAMPLE_V8));
        assert!(!looks_like_scan("Jane Digger"));
    }

    #[test]
    fn nine_digit_zip_is_formatted() {
        let s = SAMPLE_V8.replace("DAK417010000  ", "DAK417011234");
        assert_eq!(parse(&s).unwrap().zip.as_deref(), Some("41701-1234"));
    }
}
