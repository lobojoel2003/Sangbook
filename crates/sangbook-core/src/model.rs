//! Records kept in the ledger.

use crate::compliance::Finding;
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct DealerProfile {
    pub business_name: String,
    pub contact_name: String,
    /// The state the dealer is licensed in; its rules govern every purchase.
    pub license_state: String,
    pub license_no: String,
    pub license_expires: Option<NaiveDate>,
    pub street: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub county: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

impl DealerProfile {
    pub fn address_line(&self) -> String {
        join_address(&self.street, &self.city, &self.state, &self.zip)
    }
}

pub fn join_address(street: &str, city: &str, state: &str, zip: &str) -> String {
    let city_state = [city.trim(), state.trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
    let tail = [city_state, zip.trim().to_string()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
    [street.trim().to_string(), tail].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ")
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum IdType {
    #[default]
    DriversLicense,
    StateId,
    Passport,
    Military,
    Tribal,
    Other,
}

impl IdType {
    pub fn label(self) -> &'static str {
        match self {
            IdType::DriversLicense => "Driver's license",
            IdType::StateId => "State ID",
            IdType::Passport => "Passport",
            IdType::Military => "Military ID",
            IdType::Tribal => "Tribal ID",
            IdType::Other => "Other photo ID",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Digger {
    pub id: i64,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub last_name: String,
    pub suffix: Option<String>,
    pub dob: Option<NaiveDate>,
    pub street: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub county: Option<String>,
    pub phone: Option<String>,
    pub id_type: IdType,
    pub id_number: Option<String>,
    pub id_state: Option<String>,
    pub id_expires: Option<NaiveDate>,
    /// Harvester / collector license or permit, where the state issues one.
    pub license_no: Option<String>,
    pub license_expires: Option<NaiveDate>,
    pub notes: Option<String>,
    pub created_at: Option<NaiveDateTime>,
    pub updated_at: Option<NaiveDateTime>,
}

impl Digger {
    pub fn full_name(&self) -> String {
        [Some(self.first_name.as_str()), self.middle_name.as_deref(), Some(self.last_name.as_str()), self.suffix.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn address_line(&self) -> String {
        join_address(&self.street, &self.city, &self.state, &self.zip)
    }

    /// `•••• 5678`, for receipts and screens where the full number is not needed.
    pub fn id_masked(&self) -> Option<String> {
        self.id_number.as_ref().map(|n| {
            let tail: String = n.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
            format!("•••• {tail}")
        })
    }
}

/// A digger with season totals, for lists.
#[derive(Debug, Clone, Serialize)]
pub struct DiggerRow {
    #[serde(flatten)]
    pub digger: Digger,
    pub season_purchases: i64,
    pub season_weight_mg: i64,
    pub season_paid_cents: i64,
    pub last_purchase: Option<NaiveDateTime>,
    pub active_permissions: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LandKind {
    /// Someone else's land, with the landowner's permission.
    #[default]
    Private,
    /// The digger's own land.
    Own,
    /// Public land under a permit (e.g. a national forest permit).
    Public,
}

impl LandKind {
    pub fn label(self) -> &'static str {
        match self {
            LandKind::Private => "Private land (landowner permission)",
            LandKind::Own => "Digger's own land",
            LandKind::Public => "Public land (permit)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Permission {
    pub id: i64,
    pub digger_id: i64,
    pub kind: LandKind,
    pub landowner_name: Option<String>,
    pub landowner_phone: Option<String>,
    pub property: Option<String>,
    pub county: Option<String>,
    pub state: String,
    pub valid_from: Option<NaiveDate>,
    pub valid_to: Option<NaiveDate>,
    pub written: bool,
    pub permit_no: Option<String>,
    pub document_name: Option<String>,
    pub document_mime: Option<String>,
    pub has_document: bool,
    pub revoked: bool,
    pub notes: Option<String>,
    pub created_at: Option<NaiveDateTime>,
}

impl Permission {
    pub fn covers(&self, date: NaiveDate) -> bool {
        self.valid_from.is_none_or(|f| f <= date) && self.valid_to.is_none_or(|t| date <= t)
    }

    pub fn summary(&self) -> String {
        match self.kind {
            LandKind::Own => "Digger's own land".into(),
            LandKind::Public => format!("Public land permit {}", self.permit_no.clone().unwrap_or_default()).trim().to_string(),
            LandKind::Private => {
                let who = self.landowner_name.clone().unwrap_or_else(|| "Landowner".into());
                match &self.county {
                    Some(c) => format!("{who} ({c} County)"),
                    None => who,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    #[default]
    Green,
    Dry,
}

impl Condition {
    pub fn label(self) -> &'static str {
        match self {
            Condition::Green => "Green",
            Condition::Dry => "Dry",
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Condition::Green => "green",
            Condition::Dry => "dry",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "green" => Some(Condition::Green),
            "dry" => Some(Condition::Dry),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RootType {
    #[default]
    Wild,
    WildSimulated,
    Woodsgrown,
    Cultivated,
}

impl RootType {
    pub fn label(self) -> &'static str {
        match self {
            RootType::Wild => "Wild",
            RootType::WildSimulated => "Wild-simulated",
            RootType::Woodsgrown => "Woodsgrown",
            RootType::Cultivated => "Cultivated",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum WeightSource {
    Scale,
    #[default]
    Manual,
}

/// What the buying table submits for checking and recording.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct PurchaseDraft {
    pub digger_id: i64,
    /// Local date-time of the purchase; defaults to now.
    pub purchased_at: Option<NaiveDateTime>,
    pub harvest_state: String,
    pub harvest_county: Option<String>,
    pub harvest_year: i32,
    pub harvest_month: Option<u32>,
    pub land_kind: LandKind,
    pub permission_id: Option<i64>,
    pub condition: Condition,
    pub root_type: RootType,
    pub weight_mg: i64,
    pub weight_source: WeightSource,
    pub scale_raw: Option<String>,
    pub scale_stable: Option<bool>,
    pub price_per_lb_cents: Option<i64>,
    pub attested: bool,
    /// Certificate number from the state of origin, for out-of-state roots.
    pub origin_certificate: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Override {
    pub code: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Purchase {
    pub id: i64,
    pub serial: String,
    pub season: i32,
    pub purchased_at: NaiveDateTime,
    pub dealer_state: String,
    pub digger_id: i64,
    /// The digger's details as they were at the time of purchase.
    pub digger: Digger,
    pub harvest_state: String,
    pub harvest_county: Option<String>,
    pub harvest_year: i32,
    pub harvest_month: Option<u32>,
    pub land_kind: LandKind,
    pub permission_id: Option<i64>,
    pub permission_summary: Option<String>,
    pub condition: Condition,
    pub root_type: RootType,
    pub weight_mg: i64,
    pub weight_source: WeightSource,
    pub scale_raw: Option<String>,
    pub scale_stable: Option<bool>,
    pub price_per_lb_cents: Option<i64>,
    pub total_cents: i64,
    pub attested: bool,
    pub origin_certificate: Option<String>,
    pub findings: Vec<Finding>,
    pub overrides: Vec<Override>,
    pub batch_id: Option<i64>,
    pub batch_number: Option<String>,
    pub rules_version: String,
    pub verification_code: String,
    pub notes: Option<String>,
    pub voided: bool,
    pub void_reason: Option<String>,
    pub voided_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BatchStatus {
    /// Accepting purchases.
    Open,
    /// Closed to new purchases; waiting for drying or certification.
    Sealed,
    /// Weighed and certified by the state.
    Certified,
    /// Held past the season with a state weight receipt.
    WeightReceipt,
}

impl BatchStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            BatchStatus::Open => "open",
            BatchStatus::Sealed => "sealed",
            BatchStatus::Certified => "certified",
            BatchStatus::WeightReceipt => "weight_receipt",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "sealed" => BatchStatus::Sealed,
            "certified" => BatchStatus::Certified,
            "weight_receipt" => BatchStatus::WeightReceipt,
            _ => BatchStatus::Open,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            BatchStatus::Open => "Open",
            BatchStatus::Sealed => "Sealed",
            BatchStatus::Certified => "Certified",
            BatchStatus::WeightReceipt => "Weight receipt",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct BatchStats {
    pub purchases: i64,
    pub diggers: i64,
    pub green_mg: i64,
    pub dry_mg: i64,
    pub paid_cents: i64,
    /// Dry purchases plus green purchases divided by the state's drying ratio.
    pub expected_dry_mg: i64,
    /// Green-to-dry ratio actually achieved, once the dried weight is recorded.
    pub observed_ratio: Option<f64>,
    /// Measured dried weight minus expected, in mg.
    pub variance_mg: Option<i64>,
    pub sold_mg: i64,
    pub counties: Vec<String>,
    pub first_purchase: Option<NaiveDateTime>,
    pub last_purchase: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Batch {
    pub id: i64,
    pub number: String,
    pub state: String,
    pub season: i32,
    pub status: BatchStatus,
    /// Condition the lot will be certified in.
    pub certify_as: Condition,
    pub label: Option<String>,
    pub dried_weight_mg: Option<i64>,
    pub dried_on: Option<NaiveDate>,
    pub certificate_no: Option<String>,
    pub certified_on: Option<NaiveDate>,
    pub certified_weight_mg: Option<i64>,
    pub inspector: Option<String>,
    pub weight_receipt_no: Option<String>,
    pub weight_receipt_on: Option<NaiveDate>,
    pub notes: Option<String>,
    pub created_at: NaiveDateTime,
    pub sealed_at: Option<NaiveDateTime>,
    pub stats: BatchStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct SaleInput {
    pub sold_on: Option<NaiveDate>,
    pub buyer_name: String,
    pub buyer_license: Option<String>,
    pub buyer_state: Option<String>,
    pub batch_id: Option<i64>,
    pub certificate_no: Option<String>,
    pub condition: Condition,
    pub weight_mg: i64,
    pub total_cents: Option<i64>,
    pub export: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sale {
    pub id: i64,
    pub sold_on: NaiveDate,
    pub season: i32,
    pub buyer_name: String,
    pub buyer_license: Option<String>,
    pub buyer_state: Option<String>,
    pub batch_id: Option<i64>,
    pub batch_number: Option<String>,
    pub certificate_no: Option<String>,
    pub condition: Condition,
    pub weight_mg: i64,
    pub total_cents: Option<i64>,
    pub export: bool,
    pub notes: Option<String>,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct PurchaseFilter {
    pub season: Option<i32>,
    pub digger_id: Option<i64>,
    pub batch_id: Option<i64>,
    pub unbatched: bool,
    pub condition: Option<Condition>,
    pub search: Option<String>,
    pub include_voided: bool,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Preferences stored in the encrypted ledger.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub display_unit: crate::units::WeightUnit,
    pub default_green_price_cents: Option<i64>,
    pub default_dry_price_cents: Option<i64>,
    pub auto_lock_minutes: u32,
    pub receipt_footer: Option<String>,
    pub receipt_width: ReceiptWidth,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            display_unit: crate::units::WeightUnit::Lb,
            default_green_price_cents: None,
            default_dry_price_cents: None,
            auto_lock_minutes: 15,
            receipt_footer: None,
            receipt_width: ReceiptWidth::Thermal80,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptWidth {
    #[default]
    Thermal80,
    Letter,
}
