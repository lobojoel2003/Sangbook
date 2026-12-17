//! # sangbook-core
//!
//! The domain core of Sangbook, a purchase ledger and certification tool for
//! licensed wild American ginseng dealers.
//!
//! * [`db`] — an encrypted (SQLCipher) store with envelope-wrapped keys, so a
//!   dealer can unlock with a passphrase or a printed recovery key.
//! * [`rules`] — versioned, data-driven state rules and printable form layouts.
//! * [`compliance`] — checks a purchase against the dealer's state rules at the
//!   buying table (season, ID, landowner permission, scale, harvest year).
//! * [`aamva`] and [`scale`] — read a digger's ID barcode and a legal-for-trade
//!   scale.
//! * [`reports`], [`forms`], [`pdf`] — certification packets, the state annual
//!   report, purchase forms, digger season records and receipts.
//! * [`api`] — one command dispatcher shared by the desktop app and the
//!   developer HTTP bridge.

pub mod aamva;
pub mod api;
pub mod audit;
pub mod compliance;
pub mod dates;
pub mod db;
pub mod demo;
pub mod error;
pub mod forms;
pub mod model;
pub mod outbox;
pub mod pdf;
pub mod receipt;
pub mod reports;
pub mod rules;
pub mod scale;
pub mod units;
pub mod version;

pub use error::{Error, Result};
