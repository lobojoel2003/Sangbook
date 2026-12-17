//! Build identity shown in the About screen, receipts metadata and the CLI.

use serde::Serialize;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD_NUMBER: &str = env!("SANGBOOK_BUILD_NUMBER");
pub const COMMIT: &str = env!("SANGBOOK_COMMIT");
pub const CHANNEL: &str = env!("SANGBOOK_CHANNEL");
pub const BUILD_DATE: &str = env!("SANGBOOK_BUILD_DATE");

#[derive(Debug, Clone, Serialize)]
pub struct BuildInfo {
    pub version: &'static str,
    pub build_number: &'static str,
    pub commit: &'static str,
    pub channel: &'static str,
    pub build_date: &'static str,
    /// `1.2.3+build.45.abcdef1234`
    pub full: String,
}

pub fn info() -> BuildInfo {
    BuildInfo { version: VERSION, build_number: BUILD_NUMBER, commit: COMMIT, channel: CHANNEL, build_date: BUILD_DATE, full: full() }
}

pub fn full() -> String {
    format!("{VERSION}+build.{BUILD_NUMBER}.{COMMIT}")
}
