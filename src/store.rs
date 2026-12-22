//! Einstellungen und gesehene Anzeigen als JSON im App-Datenordner (%APPDATA%\PC-Check unter Windows).

use crate::market::MarketSettings;
use crate::model::Extraction;
use crate::valuation::{DealSettings, Valuation};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("PC_CHECK_DIR") {
        let d = PathBuf::from(d);
        let _ = std::fs::create_dir_all(&d);
        return d;
    }
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("PC-Check");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn write_atomic(path: &Path, data: &str) {
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, data).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub location: String,
    pub radius_km: u32,
    pub category_slug: String,
    pub category_id: u32,
    pub pages: u32,
    pub interval_min: u32,
    pub delay_min: f64,
    pub delay_max: f64,
    pub max_new_per_cycle: usize,
    pub deal: DealSettings,
    pub market: MarketSettings,
    pub telegram_enabled: bool,
    pub telegram_token: String,
    pub telegram_chat: String,
    pub autostart: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            location: "71083 Herrenberg".into(),
            radius_km: 35,
            category_slug: "s-pcs".into(),
            category_id: 228,
            pages: 2,
            interval_min: 10,
            delay_min: 3.0,
            delay_max: 7.0,
            max_new_per_cycle: 40,
            deal: DealSettings { min_savings_eur: 100.0, min_ratio: 1.25, estimate_missing: true },
            market: MarketSettings::default(),
            telegram_enabled: false,
            telegram_token: String::new(),
            telegram_chat: String::new(),
            autostart: false,
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read_to_string(dir.join("settings.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) {
        write_atomic(&dir.join("settings.json"), &serde_json::to_string_pretty(self).unwrap_or_default());
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AdRecord {
    pub id: String,
    pub url: String,
    pub title: String,
    pub price_text: String,
    pub price: Option<f64>,
    pub negotiable: bool,
    pub location: String,
    pub posted: String,
    pub description: String,
    pub first_seen: String,
    pub extraction: Extraction,
    pub valuation: Valuation,
    pub notified: bool,
}

pub struct Store {
    path: PathBuf,
    pub ads: Vec<AdRecord>,
}

impl Store {
    pub fn load(dir: &Path) -> Store {
        let path = dir.join("ads.json");
        let ads = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Store { path, ads }
    }

    pub fn save(&self) {
        write_atomic(&self.path, &serde_json::to_string(&self.ads).unwrap_or_default());
    }

    pub fn seen(&self, id: &str) -> bool {
        self.ads.iter().any(|a| a.id == id)
    }

    pub fn upsert(&mut self, ad: AdRecord) {
        if let Some(i) = self.ads.iter().position(|a| a.id == ad.id) {
            self.ads[i] = ad;
        } else {
            self.ads.insert(0, ad);
            self.ads.truncate(3000);
        }
    }
}
