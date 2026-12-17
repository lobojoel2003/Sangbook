//! Month-day windows (seasons that may wrap past New Year) and season years.

use chrono::{Datelike, NaiveDate, Weekday};
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS_IN_MONTH: [u32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// A calendar day without a year, written `MM-DD` in rules files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonthDay {
    pub month: u32,
    pub day: u32,
}

impl MonthDay {
    pub fn new(month: u32, day: u32) -> Option<Self> {
        (1..=12).contains(&month).then_some(())?;
        (1..=DAYS_IN_MONTH[(month - 1) as usize]).contains(&day).then_some(())?;
        Some(MonthDay { month, day })
    }

    pub fn of(date: NaiveDate) -> Self {
        MonthDay { month: date.month(), day: date.day() }
    }

    /// The date of this month-day in `year`; Feb 29 falls back to Feb 28.
    pub fn in_year(self, year: i32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, self.month, self.day)
            .or_else(|| NaiveDate::from_ymd_opt(year, self.month, self.day - 1))
            .expect("valid month-day")
    }

    /// `Sep 1`
    pub fn label(self) -> String {
        format!("{} {}", MONTHS[(self.month - 1) as usize], self.day)
    }
}

impl fmt::Display for MonthDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}-{:02}", self.month, self.day)
    }
}

impl FromStr for MonthDay {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (m, d) = s.trim().split_once('-').ok_or_else(|| format!("`{s}` is not MM-DD"))?;
        let m: u32 = m.parse().map_err(|_| format!("`{s}` is not MM-DD"))?;
        let d: u32 = d.parse().map_err(|_| format!("`{s}` is not MM-DD"))?;
        MonthDay::new(m, d).ok_or_else(|| format!("`{s}` is not a calendar day"))
    }
}

impl Serialize for MonthDay {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for MonthDay {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(de::Error::custom)
    }
}

const WEEKDAYS: [(&str, Weekday); 7] = [
    ("mon", Weekday::Mon),
    ("tue", Weekday::Tue),
    ("wed", Weekday::Wed),
    ("thu", Weekday::Thu),
    ("fri", Weekday::Fri),
    ("sat", Weekday::Sat),
    ("sun", Weekday::Sun),
];

/// A day of the year, written in rules files as:
///
/// * `09-01` — a fixed date;
/// * `sat>=09-01` — the first Saturday on or after Sep 1;
/// * `sat>=09-01+14` — two weeks after that Saturday (offsets may be negative).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DayRule {
    pub weekday: Option<Weekday>,
    pub base: MonthDay,
    pub offset_days: i32,
}

impl DayRule {
    pub fn fixed(base: MonthDay) -> Self {
        DayRule { weekday: None, base, offset_days: 0 }
    }

    pub fn resolve(&self, year: i32) -> NaiveDate {
        let mut d = self.base.in_year(year);
        if let Some(wd) = self.weekday {
            while d.weekday() != wd {
                d = d.succ_opt().expect("date");
            }
        }
        d + chrono::Duration::days(self.offset_days as i64)
    }

    pub fn label(&self) -> String {
        let mut s = match self.weekday {
            None => self.base.label(),
            Some(wd) => format!("1st {} on/after {}", weekday_label(wd), self.base.label()),
        };
        if self.offset_days != 0 {
            s.push_str(&format!(" {:+} days", self.offset_days));
        }
        s
    }
}

fn weekday_label(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

impl fmt::Display for DayRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(wd) = self.weekday {
            let name = WEEKDAYS.iter().find(|(_, w)| *w == wd).map(|(n, _)| *n).unwrap_or("sat");
            write!(f, "{name}>=")?;
        }
        write!(f, "{}", self.base)?;
        if self.offset_days != 0 {
            write!(f, "{:+}", self.offset_days)?;
        }
        Ok(())
    }
}

impl FromStr for DayRule {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        let (weekday, rest) = match s.split_once(">=") {
            Some((wd, rest)) => {
                let wd = wd.trim().to_ascii_lowercase();
                let found = WEEKDAYS.iter().find(|(n, _)| *n == wd).map(|(_, w)| *w);
                (Some(found.ok_or_else(|| format!("`{wd}` is not a weekday (mon..sun)"))?), rest)
            }
            None => (None, s),
        };
        // The month-day is always 5 characters; anything after it is the offset.
        if rest.len() < 5 || !rest.is_char_boundary(5) {
            return Err(format!("`{s}` is not MM-DD"));
        }
        let base: MonthDay = rest[..5].parse()?;
        let offset_days = match &rest[5..] {
            "" => 0,
            off => off.parse::<i32>().map_err(|_| format!("`{off}` is not a day offset like +14"))?,
        };
        if offset_days.abs() > 120 {
            return Err(format!("offset {offset_days} is too large"));
        }
        Ok(DayRule { weekday, base, offset_days })
    }
}

impl Serialize for DayRule {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for DayRule {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(de::Error::custom)
    }
}

/// An inclusive window of days. When `end` falls before `start` in the
/// calendar the window wraps past New Year (for example a buying window of
/// Sep 15 – Mar 31).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub start: DayRule,
    pub end: DayRule,
}

impl Window {
    pub fn new(start: MonthDay, end: MonthDay) -> Self {
        Window { start: DayRule::fixed(start), end: DayRule::fixed(end) }
    }

    pub fn wraps(&self) -> bool {
        self.end.base < self.start.base
    }

    /// The concrete occurrence of this window that starts in `year`.
    pub fn occurrence(&self, year: i32) -> (NaiveDate, NaiveDate) {
        let end_year = if self.wraps() { year + 1 } else { year };
        (self.start.resolve(year), self.end.resolve(end_year))
    }

    fn containing(&self, date: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
        [date.year() - 1, date.year()].into_iter().map(|y| self.occurrence(y)).find(|(a, b)| *a <= date && date <= *b)
    }

    pub fn contains(&self, date: NaiveDate) -> bool {
        self.containing(date).is_some()
    }

    /// The last day of the occurrence of this window that contains `date`.
    pub fn closes_on(&self, date: NaiveDate) -> Option<NaiveDate> {
        self.containing(date).map(|(_, end)| end)
    }

    /// The first day on or after `date` on which this window is open.
    pub fn next_opening(&self, date: NaiveDate) -> NaiveDate {
        if self.contains(date) {
            return date;
        }
        let this_year = self.start.resolve(date.year());
        if this_year >= date {
            this_year
        } else {
            self.start.resolve(date.year() + 1)
        }
    }

    /// `Sep 1 – Mar 31 (next year)`
    pub fn label(&self) -> String {
        if self.wraps() {
            format!("{} – {} (next year)", self.start.label(), self.end.label())
        } else {
            format!("{} – {}", self.start.label(), self.end.label())
        }
    }
}

/// The season (harvest year) that `date` belongs to: the year of the most
/// recent season start on or before `date`.
pub fn season_for(date: NaiveDate, season_start: MonthDay) -> i32 {
    if MonthDay::of(date) >= season_start {
        date.year()
    } else {
        date.year() - 1
    }
}

/// First and last day of `season`.
pub fn season_bounds(season: i32, season_start: MonthDay) -> (NaiveDate, NaiveDate) {
    let first = season_start.in_year(season);
    let last = season_start.in_year(season + 1).pred_opt().expect("date");
    (first, last)
}

/// `2026–27`
pub fn season_label(season: i32) -> String {
    format!("{}–{:02}", season, (season + 1) % 100)
}

pub fn age_on(dob: NaiveDate, on: NaiveDate) -> i32 {
    let mut age = on.year() - dob.year();
    if (on.month(), on.day()) < (dob.month(), dob.day()) {
        age -= 1;
    }
    age
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    fn md(s: &str) -> MonthDay {
        s.parse().unwrap()
    }

    #[test]
    fn parses_month_days() {
        assert_eq!(md("09-01"), MonthDay { month: 9, day: 1 });
        assert!("13-01".parse::<MonthDay>().is_err());
        assert!("02-30".parse::<MonthDay>().is_err());
        assert!("02-29".parse::<MonthDay>().is_ok());
        assert!("0901".parse::<MonthDay>().is_err());
        assert_eq!(md("02-29").in_year(2027), d(2027, 2, 28));
    }

    #[test]
    fn plain_window() {
        let w = Window::new(md("09-01"), md("12-01"));
        assert!(!w.wraps());
        assert!(w.contains(d(2026, 9, 1)));
        assert!(w.contains(d(2026, 12, 1)));
        assert!(!w.contains(d(2026, 12, 2)));
        assert!(!w.contains(d(2026, 8, 31)));
        assert_eq!(w.closes_on(d(2026, 10, 10)), Some(d(2026, 12, 1)));
        assert_eq!(w.next_opening(d(2026, 12, 5)), d(2027, 9, 1));
        assert_eq!(w.next_opening(d(2026, 3, 5)), d(2026, 9, 1));
        assert_eq!(w.label(), "Sep 1 – Dec 1");
    }

    #[test]
    fn wrapping_window() {
        let w = Window::new(md("09-15"), md("03-31"));
        assert!(w.wraps());
        assert!(w.contains(d(2026, 9, 15)));
        assert!(w.contains(d(2026, 12, 31)));
        assert!(w.contains(d(2027, 1, 1)));
        assert!(w.contains(d(2027, 3, 31)));
        assert!(!w.contains(d(2027, 4, 1)));
        assert!(!w.contains(d(2026, 9, 14)));
        assert_eq!(w.closes_on(d(2026, 11, 1)), Some(d(2027, 3, 31)));
        assert_eq!(w.closes_on(d(2027, 2, 1)), Some(d(2027, 3, 31)));
        assert_eq!(w.label(), "Sep 15 – Mar 31 (next year)");
    }

    #[test]
    fn weekday_anchored_rules() {
        // Illinois: harvest opens the first Saturday in September; buying two weeks later.
        let open: DayRule = "sat>=09-01".parse().unwrap();
        assert_eq!(open.resolve(2026), d(2026, 9, 5));
        assert_eq!(open.resolve(2027), d(2027, 9, 4));
        let buy: DayRule = "sat>=09-01+14".parse().unwrap();
        assert_eq!(buy.resolve(2026), d(2026, 9, 19));
        assert_eq!(buy.to_string(), "sat>=09-01+14");
        assert_eq!("09-01-3".parse::<DayRule>().unwrap().resolve(2026), d(2026, 8, 29));
        assert!("fun>=09-01".parse::<DayRule>().is_err());
        assert!("09-01+x".parse::<DayRule>().is_err());
        let w = Window { start: buy, end: DayRule::fixed(md("03-01")) };
        assert!(!w.contains(d(2026, 9, 18)));
        assert!(w.contains(d(2026, 9, 19)));
        assert!(w.contains(d(2027, 3, 1)));
        assert!(!w.contains(d(2027, 3, 2)));
        assert_eq!(w.label(), "1st Sat on/after Sep 1 +14 days – Mar 1 (next year)");
        let json = serde_json::to_string(&w).unwrap();
        assert_eq!(json, r#"{"start":"sat>=09-01+14","end":"03-01"}"#);
    }

    #[test]
    fn seasons() {
        let start = md("09-01");
        assert_eq!(season_for(d(2026, 9, 1), start), 2026);
        assert_eq!(season_for(d(2027, 3, 31), start), 2026);
        assert_eq!(season_for(d(2026, 8, 31), start), 2025);
        assert_eq!(season_bounds(2026, start), (d(2026, 9, 1), d(2027, 8, 31)));
        assert_eq!(season_label(2026), "2026–27");
        assert_eq!(season_label(2099), "2099–00");
    }

    #[test]
    fn ages() {
        assert_eq!(age_on(d(2008, 10, 15), d(2026, 10, 14)), 17);
        assert_eq!(age_on(d(2008, 10, 15), d(2026, 10, 15)), 18);
    }
}
