//! opendocx core: business rules shared by every platform.
//!
//! This crate has no Tauri dependency so that the rules (money, numbering,
//! immutability of issued invoices) can be tested with plain `cargo test`.

pub mod ai;
pub mod audit;
pub mod billing;
pub mod blobs;
pub mod clients;
pub mod dates;
pub mod db;
pub mod documents;
pub mod error;
pub mod hlc;
pub mod lists;
pub mod lock;
pub mod messages;
pub mod model;
pub mod money;
pub mod numbering;
pub mod password;
pub mod portable;
pub mod privacy;
pub mod settings;
pub mod sheet;
pub mod templates;
pub mod validate;

use serde::Serialize;

/// Notice that must be shown in Ajustes and in the README (docs/COMPLIANCE.md §2).
pub const VERIFACTU_NOTICE_ES: &str =
    "opendocx genera plantillas. Consulta con tu gestor su uso para facturar.";

/// Static information about the running build.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub license: &'static str,
}

pub fn app_info() -> AppInfo {
    AppInfo {
        name: "opendocx",
        version: env!("CARGO_PKG_VERSION"),
        license: "GPL-3.0-or-later",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_is_consistent() {
        let info = app_info();
        assert_eq!(info.name, "opendocx");
        assert!(!info.version.is_empty());
        assert_eq!(info.license, "GPL-3.0-or-later");
    }

    #[test]
    fn notice_makes_no_certification_claim() {
        let lower = VERIFACTU_NOTICE_ES.to_lowercase();
        for banned in ["certificad", "homologad", "garantizad"] {
            assert!(!lower.contains(banned), "banned claim: {banned}");
        }
    }
}
