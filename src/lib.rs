//! Kleinanzeigen PC-Check: bewertet PC-Anzeigen anhand der Einzelteilwerte.

/// Regex einmalig beim ersten Gebrauch kompilieren.
macro_rules! re {
    ($s:expr) => {
        std::sync::LazyLock::new(|| regex::Regex::new($s).unwrap())
    };
}

pub mod amazon;
pub mod ansicht;
pub mod bestand;
pub mod ebay;
pub mod ebay_api;
pub mod export;
pub mod extract;
pub mod geizhals;
pub mod kleinanzeigen;
pub mod market;
pub mod melden;
pub mod model;
pub mod monitor;
pub mod net;
pub mod schutz;
pub mod store;
pub mod suchauftrag;
pub mod teilepreise;
pub mod text;
pub mod travel;
pub mod valuation;
