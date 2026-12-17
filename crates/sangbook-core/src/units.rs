//! Exact weight and money arithmetic.
//!
//! Weights are stored as whole milligrams and money as whole cents so that a
//! purchase total never drifts through floating point.

use serde::{Deserialize, Serialize};

/// Milligrams in one avoirdupois pound (453 592.37 mg), scaled by 100.
const MG_PER_LB_X100: i128 = 45_359_237;
pub const MG_PER_LB: f64 = 453_592.37;
pub const MG_PER_OZ: f64 = 28_349.523_125;
pub const MG_PER_G: f64 = 1_000.0;
pub const MG_PER_KG: f64 = 1_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WeightUnit {
    #[default]
    Lb,
    Oz,
    G,
    Kg,
}

impl WeightUnit {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "lb" | "lbs" | "#" | "pound" | "pounds" => Some(WeightUnit::Lb),
            "oz" | "ounce" | "ounces" => Some(WeightUnit::Oz),
            "g" | "gr" | "gram" | "grams" => Some(WeightUnit::G),
            "kg" | "kilogram" | "kilograms" => Some(WeightUnit::Kg),
            _ => None,
        }
    }

    pub fn mg_per_unit(self) -> f64 {
        match self {
            WeightUnit::Lb => MG_PER_LB,
            WeightUnit::Oz => MG_PER_OZ,
            WeightUnit::G => MG_PER_G,
            WeightUnit::Kg => MG_PER_KG,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            WeightUnit::Lb => "lb",
            WeightUnit::Oz => "oz",
            WeightUnit::G => "g",
            WeightUnit::Kg => "kg",
        }
    }
}

/// Converts a quantity in `unit` to whole milligrams (rounded half away from zero).
pub fn to_mg(value: f64, unit: WeightUnit) -> i64 {
    (value * unit.mg_per_unit()).round() as i64
}

pub fn from_mg(mg: i64, unit: WeightUnit) -> f64 {
    mg as f64 / unit.mg_per_unit()
}

pub fn mg_to_lb(mg: i64) -> f64 {
    from_mg(mg, WeightUnit::Lb)
}

pub fn lb_to_mg(lb: f64) -> i64 {
    to_mg(lb, WeightUnit::Lb)
}

/// Price for `weight_mg` at `price_per_lb_cents`, rounded half up to the cent.
pub fn total_cents(weight_mg: i64, price_per_lb_cents: i64) -> i64 {
    let num = weight_mg as i128 * price_per_lb_cents as i128 * 100;
    let den = MG_PER_LB_X100;
    let q = if num >= 0 { (2 * num + den) / (2 * den) } else { -((-2 * num + den) / (2 * den)) };
    q as i64
}

/// `1.234 lb` (three decimals, the resolution ginseng scales usually show).
pub fn format_lb(mg: i64) -> String {
    format!("{:.3} lb", mg_to_lb(mg))
}

pub fn format_weight(mg: i64, unit: WeightUnit) -> String {
    let decimals = match unit {
        WeightUnit::Lb | WeightUnit::Kg => 3,
        WeightUnit::Oz => 2,
        WeightUnit::G => 1,
    };
    format!("{:.*} {}", decimals, from_mg(mg, unit), unit.symbol())
}

/// `$1,234.56`
pub fn format_money(cents: i64) -> String {
    let neg = cents < 0;
    let c = cents.unsigned_abs();
    let dollars = (c / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in dollars.chars().enumerate() {
        if i > 0 && (dollars.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{}${}.{:02}", if neg { "-" } else { "" }, grouped, c % 100)
}

/// Parses `$1,234.56`, `1234.5` or `608` into cents.
pub fn parse_money(s: &str) -> Option<i64> {
    let t: String = s.trim().chars().filter(|c| *c != '$' && *c != ',' && !c.is_whitespace()).collect();
    if t.is_empty() {
        return None;
    }
    let (neg, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest.to_string()),
        None => (false, t),
    };
    let mut parts = t.splitn(2, '.');
    let whole: i64 = parts.next()?.parse().ok()?;
    let frac = match parts.next() {
        None | Some("") => 0,
        Some(f) if f.len() == 1 && f.chars().all(|c| c.is_ascii_digit()) => f.parse::<i64>().ok()? * 10,
        Some(f) if f.len() == 2 && f.chars().all(|c| c.is_ascii_digit()) => f.parse::<i64>().ok()?,
        _ => return None,
    };
    let v = whole.checked_mul(100)?.checked_add(frac)?;
    Some(if neg { -v } else { v })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_pound_at_608_is_608() {
        assert_eq!(total_cents(lb_to_mg(1.0), 60_800), 60_800);
    }

    #[test]
    fn totals_round_half_up_to_the_cent() {
        // 0.1 lb at $608.00/lb = $60.80
        assert_eq!(total_cents(lb_to_mg(0.1), 60_800), 6_080);
        // 1 g at $608/lb = 608 / 453.59237 = $1.3404... -> $1.34
        assert_eq!(total_cents(1_000, 60_800), 134);
        // 0.735 lb is stored as 333 390 mg (0.73499914 lb) -> $135.97, not $135.98:
        // the total follows the weight actually recorded.
        assert_eq!(total_cents(lb_to_mg(0.735), 18_500), 13_597);
        // Just under half a cent rounds down, just over rounds up.
        assert_eq!(total_cents(1, 226_796), 0);
        assert_eq!(total_cents(1, 226_797), 1);
        assert_eq!(total_cents(0, 60_800), 0);
    }

    #[test]
    fn unit_conversions_round_trip() {
        assert_eq!(to_mg(1.0, WeightUnit::Lb), 453_592);
        assert_eq!(to_mg(16.0, WeightUnit::Oz), 453_592);
        assert_eq!(to_mg(12.34, WeightUnit::G), 12_340);
        assert!((from_mg(453_592, WeightUnit::Lb) - 1.0).abs() < 1e-5);
        assert_eq!(WeightUnit::parse("LBS"), Some(WeightUnit::Lb));
        assert_eq!(WeightUnit::parse("stone"), None);
    }

    #[test]
    fn money_formats_and_parses() {
        assert_eq!(format_money(123_456_789), "$1,234,567.89");
        assert_eq!(format_money(5), "$0.05");
        assert_eq!(format_money(-60_800), "-$608.00");
        assert_eq!(parse_money("$1,234.5"), Some(123_450));
        assert_eq!(parse_money("608"), Some(60_800));
        assert_eq!(parse_money("6.075"), None);
        assert_eq!(parse_money("abc"), None);
        assert_eq!(format_lb(lb_to_mg(1.2345)), "1.235 lb");
    }
}
