//! Kleinanzeigen PC-Check: bewertet PC-Anzeigen anhand der Einzelteilwerte.

/// Regex einmalig beim ersten Gebrauch kompilieren.
macro_rules! re {
    ($s:expr) => {
        std::sync::LazyLock::new(|| regex::Regex::new($s).unwrap())
    };
}

pub mod bestand;
pub mod ebay;
pub mod export;
pub mod extract;
pub mod geizhals;
pub mod kleinanzeigen;
pub mod market;
pub mod melden;
pub mod model;
pub mod monitor;
pub mod net;
pub mod store;
pub mod suchauftrag;
pub mod text;
pub mod travel;
pub mod valuation;
