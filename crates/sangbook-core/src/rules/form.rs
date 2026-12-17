//! Printable form layouts (`rules/forms/*.json`).
//!
//! A layout places labels, bound fields, boxes, checkboxes, signature lines
//! and QR codes on a page in millimetres from the top-left corner, so a state
//! coordinator can line Sangbook's output up with the state's own form.

use super::{Issue, IssueLevel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FormLayout {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub id: String,
    pub version: String,
    pub title: String,
    pub kind: FormKind,
    #[serde(default)]
    pub state: Option<String>,
    pub page: PageSpec,
    /// One page per copy (e.g. dealer, state and digger copies of a triplicate).
    pub copies: Vec<String>,
    pub elements: Vec<Element>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FormKind {
    PurchaseRecord,
    LandownerPermission,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PageSize {
    Letter,
    Legal,
    HalfLetter,
    A4,
}

impl PageSize {
    pub fn mm(self) -> (f64, f64) {
        match self {
            PageSize::Letter => (215.9, 279.4),
            PageSize::Legal => (215.9, 355.6),
            PageSize::HalfLetter => (215.9, 139.7),
            PageSize::A4 => (210.0, 297.0),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PageSpec {
    pub size: PageSize,
    #[serde(default)]
    pub landscape: bool,
}

impl PageSpec {
    pub fn dims(&self) -> (f64, f64) {
        let (w, h) = self.size.mm();
        if self.landscape {
            (h, w)
        } else {
            (w, h)
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// How a bound value is printed.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    #[default]
    Text,
    Upper,
    /// ISO date to `MM/DD/YYYY`.
    Date,
    /// ISO date to the month name (`October`).
    Month,
    /// Milligrams to pounds, 3 decimals.
    Lb,
    /// Milligrams to `L lb O.O oz`.
    LbOz,
    /// Milligrams to grams, 1 decimal.
    Grams,
    /// Cents to `$1,234.56`.
    Money,
    /// `true`/`false` to `Yes`/`No`.
    YesNo,
}

fn default_size() -> f64 {
    10.0
}
fn default_label_size() -> f64 {
    6.5
}
fn default_line() -> f64 {
    0.6
}
fn default_box() -> f64 {
    3.5
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Element {
    /// Static text. `{copy}` is replaced with the copy name.
    Text {
        x: f64,
        y: f64,
        text: String,
        #[serde(default = "default_size")]
        size: f64,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        align: TextAlign,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        max_width: Option<f64>,
    },
    /// A labelled field: small caption above a rule with the bound value on it.
    Field {
        x: f64,
        y: f64,
        w: f64,
        label: String,
        bind: String,
        #[serde(default)]
        format: Format,
        #[serde(default = "default_size")]
        size: f64,
        #[serde(default = "default_label_size")]
        label_size: f64,
        #[serde(default)]
        align: TextAlign,
        #[serde(default)]
        mono: bool,
    },
    /// A value with no caption or rule (for lining up with pre-printed stock).
    Value {
        x: f64,
        y: f64,
        bind: String,
        #[serde(default)]
        format: Format,
        #[serde(default = "default_size")]
        size: f64,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        align: TextAlign,
        #[serde(default)]
        max_width: Option<f64>,
    },
    Box {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        #[serde(default = "default_line")]
        line: f64,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        #[serde(default = "default_line")]
        width: f64,
        #[serde(default)]
        color: Option<String>,
    },
    /// Ticked when the bound value equals `equals`.
    Checkbox {
        x: f64,
        y: f64,
        label: String,
        bind: String,
        equals: String,
        #[serde(default = "default_box")]
        size: f64,
    },
    Signature {
        x: f64,
        y: f64,
        w: f64,
        label: String,
    },
    /// Multi-line text wrapped to `w`: static `text`, or a bound value.
    Paragraph {
        x: f64,
        y: f64,
        w: f64,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        bind: Option<String>,
        #[serde(default = "default_label_size")]
        size: f64,
    },
    Qr {
        x: f64,
        y: f64,
        size: f64,
        bind: String,
    },
}

impl FormLayout {
    pub fn validate(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        let e = |path: String, message: String| Issue { level: IssueLevel::Error, path, message };
        if self.copies.is_empty() {
            out.push(e("copies".into(), "give at least one copy name".into()));
        }
        if super::parse_version(&self.version).map(|v| v.len()) != Some(3) {
            out.push(e("version".into(), "use CalVer YYYY.MM.PATCH".into()));
        }
        let (pw, ph) = self.page.dims();
        for (i, el) in self.elements.iter().enumerate() {
            let (x, y, w, h) = match el {
                Element::Text { x, y, .. } | Element::Value { x, y, .. } => (*x, *y, 0.0, 0.0),
                Element::Field { x, y, w, .. } | Element::Signature { x, y, w, .. } | Element::Paragraph { x, y, w, .. } => {
                    (*x, *y, *w, 0.0)
                }
                Element::Box { x, y, w, h, .. } => (*x, *y, *w, *h),
                Element::Line { x1, y1, x2, y2, .. } => (x1.min(*x2), y1.min(*y2), (x2 - x1).abs(), (y2 - y1).abs()),
                Element::Checkbox { x, y, size, .. } => (*x, *y, *size, *size),
                Element::Qr { x, y, size, .. } => (*x, *y, *size, *size),
            };
            if x < 0.0 || y < 0.0 || x + w > pw + 0.01 || y + h > ph + 0.01 {
                out.push(e(format!("elements[{i}]"), format!("falls outside the {pw}×{ph} mm page")));
            }
            let bind = match el {
                Element::Field { bind, .. } | Element::Value { bind, .. } | Element::Checkbox { bind, .. } | Element::Qr { bind, .. } => {
                    Some(bind)
                }
                Element::Paragraph { bind, text, .. } => {
                    if bind.is_none() == text.is_none() {
                        out.push(e(format!("elements[{i}]"), "a paragraph needs either `text` or `bind`".into()));
                    }
                    bind.as_ref()
                }
                _ => None,
            };
            if let Some(b) = bind {
                let root = b.split('.').next().unwrap_or("");
                if !["purchase", "digger", "dealer", "permission", "form", "rules"].contains(&root) {
                    out.push(e(
                        format!("elements[{i}].bind"),
                        format!("`{b}` must start with purchase., digger., dealer., permission., form. or rules."),
                    ));
                }
            }
            if let Element::Text { color: Some(c), .. } | Element::Box { fill: Some(c), .. } = el {
                if crate::pdf::Color::hex(c).is_none() {
                    out.push(e(format!("elements[{i}]"), format!("`{c}` is not a #rrggbb colour")));
                }
            }
        }
        out
    }
}
