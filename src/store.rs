//! Einstellungen und gespeicherte Anzeigen im App-Datenordner (%APPDATA%\PC-Check unter Windows).
//!
//! Platzsparend: Gespeichert werden nur die Rohdaten der Anzeigen (Titel, Preis, Ort, Beschreibung, Koordinaten, Fahrt),
//! gzip-komprimiert. Erkennung und Bewertung werden beim Laden aus dem Text und dem gespeicherten Preis-Cache neu
//! berechnet – ohne Netzabruf und immer mit den aktuellen Algorithmen.

use crate::kleinanzeigen::AdSummary;
use crate::market::MarketSettings;
use crate::model::Extraction;
use crate::travel::{Travel, TravelSettings};
use crate::valuation::{DealSettings, Valuation};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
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

pub(crate) fn write_atomic(path: &Path, data: &[u8]) {
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, data).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Als gzip-komprimiertes JSON speichern.
pub fn save_gz<T: Serialize>(path: &Path, value: &T) {
    let json = serde_json::to_vec(value).unwrap_or_default();
    let mut enc = GzEncoder::new(Vec::new(), flate2::Compression::best());
    if enc.write_all(&json).is_ok() {
        if let Ok(bytes) = enc.finish() {
            write_atomic(path, &bytes);
        }
    }
}

pub fn load_gz<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = std::fs::read(path).ok()?;
    let mut s = String::new();
    GzDecoder::new(&raw[..]).read_to_string(&mut s).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn now_ts() -> i64 {
    chrono::Utc::now().timestamp()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub location: String,
    pub radius_km: u32,
    pub category_slug: String,
    pub category_id: u32,
    /// Seiten, die eine normale Runde höchstens prüft (sie hört früher auf, wenn nur noch bekannte Anzeigen kommen)
    pub pages: u32,
    pub interval_min: u32,
    pub delay_min: f64,
    pub delay_max: f64,
    pub max_new_per_cycle: usize,
    /// Alle Ergebnisseiten durchsuchen, wenn der letzte Komplett-Durchlauf so lange her ist
    pub full_scan_hours: u32,
    /// Anzeigen löschen, die so viele Tage nicht mehr online sind
    pub keep_gone_days: u32,
    pub deal: DealSettings,
    pub market: MarketSettings,
    pub travel: TravelSettings,
    pub telegram_enabled: bool,
    pub telegram_token: String,
    pub telegram_chat: String,
    /// Deals als Windows-Benachrichtigung melden, Klick öffnet die Anzeige
    pub windows_notify: bool,
    /// Auch einfache Deals melden (eine der beiden Schwellen), sonst nur Super Deals (beide)
    pub einfache_deals_melden: bool,
    /// Wörter, durch Komma getrennt: Anzeigen mit einem davon in Titel oder Beschreibung gelten als ausgeblendet
    pub exclude_words: String,
    /// Ruhezeit von `ruhe_von` bis `ruhe_bis` Uhr: keine Windows-Meldungen und Telegram-Nachrichten
    pub ruhe_an: bool,
    pub ruhe_von: u32,
    pub ruhe_bis: u32,
    /// Zeitpunkt des letzten Starts im Format von `first_seen`: Was danach gefunden wurde, gilt als neu
    pub letzter_start: String,
    /// Wiederverkauf: Kosten je verkauftem Teil (Versand, Verpackung), vorbelegt beim Verkauf
    pub verkauf_kosten: f64,
    /// Wiederverkauf: Text unter jedem Inserat, `{ort}` steht für den eigenen Ort
    pub inserat_fuss: String,
    /// Auch Einzelteile und Bundles aus "PC-Zubehör & Software" durchsuchen
    pub teile_suchen: bool,
    /// Versandkosten für Anzeigen mit "Versand möglich", statt der Fahrt, wenn günstiger
    pub versandkosten: f64,
    /// Gezielte Suche nach Teilen mit Höchstpreis, Treffer werden gemeldet
    pub suchauftraege: Vec<crate::suchauftrag::Suchauftrag>,
    /// Tag der letzten Erinnerung an den Bestand, "JJJJ-MM-TT"
    pub bestand_erinnert: String,
    pub autostart: bool,
    /// Eigene Akzentfarbe, sonst Windows-Akzentfarbe
    pub accent: Option<[u8; 3]>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            location: "71083 Herrenberg".into(),
            radius_km: 35,
            category_slug: "s-pcs".into(),
            category_id: 228,
            pages: 5,
            interval_min: 10,
            delay_min: 3.0,
            delay_max: 7.0,
            max_new_per_cycle: 60,
            full_scan_hours: 24,
            keep_gone_days: 14,
            deal: DealSettings::default(),
            market: MarketSettings::default(),
            travel: TravelSettings::default(),
            telegram_enabled: false,
            telegram_token: String::new(),
            telegram_chat: String::new(),
            windows_notify: true,
            einfache_deals_melden: false,
            exclude_words: String::new(),
            ruhe_an: false,
            ruhe_von: 22,
            ruhe_bis: 7,
            letzter_start: String::new(),
            verkauf_kosten: 0.0,
            inserat_fuss: crate::bestand::INSERAT_FUSS.to_string(),
            teile_suchen: true,
            versandkosten: 6.5,
            suchauftraege: Vec::new(),
            bestand_erinnert: String::new(),
            autostart: false,
            accent: None,
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        let mut s: Settings = std::fs::read_to_string(dir.join("settings.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        s.market.ebay_cert_id = crate::schutz::auspacken(&s.market.ebay_cert_gespeichert);
        s
    }
    /// Speichert die Einstellungen; die Cert-ID der eBay-API nur verschlüsselt
    pub fn save(&self, dir: &Path) {
        let mut s = self.clone();
        s.market.ebay_cert_gespeichert = crate::schutz::verpacken(&self.market.ebay_cert_id);
        write_atomic(&dir.join("settings.json"), serde_json::to_string_pretty(&s).unwrap_or_default().as_bytes());
    }
}

/// Eine Anzeige. Felder mit `skip_serializing` werden nicht gespeichert, sondern beim Laden neu berechnet.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AdRecord {
    pub id: String,
    pub url: String,
    pub title: String,
    pub price_text: String,
    pub location: String,
    pub posted: String,
    pub description: String,
    pub first_seen: String,
    /// Einstellzeitpunkt (Unix-Zeit, aus "Heute, 15:20" / "Gestern" / Datum abgeleitet) zum Sortieren
    pub posted_ts: i64,
    /// zuletzt in den Suchergebnissen gesehen (Unix-Zeit)
    pub last_seen: i64,
    /// seit wann nicht mehr in den Suchergebnissen (verkauft/gelöscht)
    pub gone_since: Option<i64>,
    /// per Link hinzugefügt (wird nicht als "nicht mehr online" markiert)
    pub manual: bool,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub travel: Option<Travel>,
    pub notified: bool,
    /// Aus der Suche nach Einzelteilen und Bundles (PC-Zubehör)
    pub teil: bool,
    /// Verkäufer bietet Versand an: dann zählen Versandkosten statt Fahrt, wenn günstiger
    pub versand: bool,
    /// Zustand laut Verkäufer: neu, sehr gut, gut, in Ordnung, defekt
    pub zustand: String,
    /// Gewerblicher Verkäufer
    pub haendler: bool,
    /// zuletzt direkt aufgerufen, um zu prüfen, ob die Anzeige noch online ist (Teile-Anzeigen)
    pub geprueft: i64,
    /// Vom Nutzer gemerkt
    pub starred: bool,
    /// Vom Nutzer ausgeblendet: erscheint nur noch unter "Ausgeblendet"
    pub hidden: bool,
    /// Eigene Notiz zur Anzeige
    pub note: String,
    /// Frühere Preise aus der Suchliste, ältester zuerst: Unix-Zeit der Änderung und alter Preistext
    pub price_history: Vec<(i64, String)>,
    #[serde(skip_serializing)]
    pub price: Option<f64>,
    #[serde(skip_serializing)]
    pub negotiable: bool,
    #[serde(skip_serializing)]
    pub extraction: Extraction,
    #[serde(skip_serializing)]
    pub valuation: Valuation,
}

impl Settings {
    /// Wörter aus "Ausschließen", klein geschrieben
    pub fn ausschluss_woerter(&self) -> Vec<String> {
        self.exclude_words.split(',').map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect()
    }

    /// Liegt die Stunde (0 bis 23, Ortszeit) in der eingeschalteten Ruhezeit? Auch über Mitternacht.
    pub fn ruhezeit(&self, stunde: u32) -> bool {
        let (von, bis) = (self.ruhe_von, self.ruhe_bis);
        self.ruhe_an
            && match von.cmp(&bis) {
                std::cmp::Ordering::Equal => false,
                std::cmp::Ordering::Less => (von..bis).contains(&stunde),
                std::cmp::Ordering::Greater => stunde >= von || stunde < bis,
            }
    }

    /// Enthält die Anzeige eines der Ausschlusswörter?
    pub fn ausgeschlossen(&self, rec: &AdRecord) -> bool {
        let woerter = self.ausschluss_woerter();
        if woerter.is_empty() {
            return false;
        }
        let titel = rec.title.to_lowercase();
        let text = rec.description.to_lowercase();
        woerter.iter().any(|w| titel.contains(w.as_str()) || text.contains(w.as_str()))
    }
}

/// "Heute, 15:20" / "Gestern, 22:41" / "21.12.2026" in Unix-Zeit (Bezug: `reference`, sonst jetzt).
pub fn posted_ts(posted: &str, reference: Option<&str>) -> i64 {
    use chrono::{Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
    let base: NaiveDate = reference
        .and_then(|r| NaiveDateTime::parse_from_str(r, "%Y-%m-%d %H:%M").ok())
        .map(|d| d.date())
        .unwrap_or_else(|| Local::now().date_naive());
    let p = posted.trim();
    let time_of = |s: &str| s.split(',').nth(1).and_then(|t| NaiveTime::parse_from_str(t.trim(), "%H:%M").ok()).unwrap_or(NaiveTime::from_hms_opt(12, 0, 0).unwrap());
    let dt = if p.starts_with("Heute") {
        base.and_time(time_of(p))
    } else if p.starts_with("Gestern") {
        (base - Duration::days(1)).and_time(time_of(p))
    } else if let Ok(d) = NaiveDate::parse_from_str(p, "%d.%m.%Y") {
        d.and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap())
    } else {
        return 0;
    };
    Local.from_local_datetime(&dt).single().map(|d| d.timestamp()).unwrap_or(0)
}

/// Vermutlich verkauftes Einzelteil: Die Anzeige verschwand höchstens 30 Tage nach dem Einstellen
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Verkauf {
    /// Suchbegriff des Teils, etwa "rtx 3070 ti"
    pub suche: String,
    /// letzter Preis der Anzeige
    pub preis: f64,
    /// als verschwunden erkannt (Unix-Zeit)
    pub datum: i64,
    /// Tage online
    pub tage: i64,
    pub titel: String,
}

/// Höchstens so lange online, damit das Verschwinden als Verkauf zählt
pub const VERKAUF_MAX_TAGE: i64 = 30;

/// Vermutlich verkauft? Einzelteil mit Preis und einem Teil mit Suchbegriff, ohne Gesuch, Tausch, Defekt oder Zubehör,
/// höchstens `VERKAUF_MAX_TAGE` online. Dann der Verkauf.
pub fn verkauf_aus(a: &AdRecord, jetzt: i64) -> Option<Verkauf> {
    let f = &a.extraction.flags;
    if !a.teil || f.wanted || f.trade || f.defect || f.multi || f.zubehoer.is_some() || a.posted_ts <= 0 {
        return None;
    }
    if crate::valuation::art(&a.extraction) != crate::valuation::Art::Einzelteil {
        return None;
    }
    let teile: Vec<_> = a.valuation.parts.iter().filter(|p| p.origin == crate::valuation::Origin::Listed && p.query.is_some()).collect();
    let tage = (jetzt - a.posted_ts) / 86_400;
    if teile.len() != 1 || !(0..=VERKAUF_MAX_TAGE).contains(&tage) {
        return None;
    }
    Some(Verkauf { suche: teile[0].query.clone()?, preis: a.price.filter(|p| *p >= 5.0)?, datum: jetzt, tage, titel: a.title.clone() })
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct StoreFile {
    version: u32,
    ads: Vec<AdRecord>,
    verkaeufe: Vec<Verkauf>,
    queue: Vec<AdSummary>,
    last_full_scan: i64,
    home: Option<(f64, f64)>,
    routes: HashMap<String, Travel>,
}

pub struct Store {
    path: PathBuf,
    pub ads: Vec<AdRecord>,
    /// gefundene, aber noch nicht gelesene Anzeigen
    pub queue: Vec<AdSummary>,
    pub last_full_scan: i64,
    /// Mittelpunkt des Suchorts
    pub home: Option<(f64, f64)>,
    pub routes: HashMap<String, Travel>,
    /// vermutlich verkaufte Einzelteile, das letzte Jahr
    pub verkaeufe: Vec<Verkauf>,
}

impl Store {
    pub fn load(dir: &Path) -> Store {
        let path = dir.join("ads.json.gz");
        let file: StoreFile = match load_gz(&path) {
            Some(f) => f,
            None => {
                // ältere Versionen: unkomprimierte Liste in ads.json
                let ads: Vec<AdRecord> = std::fs::read_to_string(dir.join("ads.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
                StoreFile { ads, ..Default::default() }
            }
        };
        Store { path, ads: file.ads, queue: file.queue, last_full_scan: file.last_full_scan, home: file.home, routes: file.routes, verkaeufe: file.verkaeufe }
    }

    pub fn save(&self) {
        let file = StoreFile {
            version: 3,
            ads: self.ads.clone(),
            queue: self.queue.clone(),
            last_full_scan: self.last_full_scan,
            home: self.home,
            routes: self.routes.clone(),
            verkaeufe: self.verkaeufe.clone(),
        };
        save_gz(&self.path, &file);
        // alte unkomprimierte Datei nach erfolgreicher Umstellung entfernen
        let legacy = self.path.with_file_name("ads.json");
        if legacy.exists() && self.path.exists() {
            let _ = std::fs::remove_file(legacy);
        }
    }

    pub fn file_size(&self) -> u64 {
        std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0)
    }

    pub fn seen(&self, id: &str) -> bool {
        self.ads.iter().any(|a| a.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut AdRecord> {
        self.ads.iter_mut().find(|a| a.id == id)
    }

    pub fn upsert(&mut self, ad: AdRecord) {
        self.queue.retain(|q| q.id != ad.id);
        if let Some(i) = self.ads.iter().position(|a| a.id == ad.id) {
            self.ads[i] = ad;
        } else {
            self.ads.insert(0, ad);
        }
    }

    /// Verkäufe merken, höchstens ein Jahr und 3000 Stück
    pub fn verkaeufe_merken(&mut self, neu: Vec<Verkauf>) {
        self.verkaeufe.extend(neu);
        let grenze = now_ts() - 365 * 86_400;
        self.verkaeufe.retain(|v| v.datum > grenze);
        let zu_viel = self.verkaeufe.len().saturating_sub(3000);
        self.verkaeufe.drain(..zu_viel);
    }

    /// Anzeigen löschen, die länger als `days` nicht mehr online sind.
    pub fn prune_gone(&mut self, days: u32) -> usize {
        let limit = now_ts() - days as i64 * 86400;
        let before = self.ads.len();
        self.ads.retain(|a| a.gone_since.map(|g| g > limit).unwrap_or(true));
        before - self.ads.len()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn verschwundenes_einzelteil_als_verkauf() {
        use crate::valuation::{Origin, PartValue};
        let jetzt = 1_800_000_000;
        let mut a = AdRecord { teil: true, title: "RTX 3070 Ti FE".into(), price: Some(320.0), posted_ts: jetzt - 5 * 86_400, ..Default::default() };
        a.extraction = crate::extract::extract("RTX 3070 Ti Founders Edition", "");
        crate::valuation::nur_titel_teile(&mut a.extraction);
        a.valuation.parts = vec![PartValue {
            category: crate::model::Category::Gpu,
            label: "NVIDIA GeForce RTX 3070 Ti".into(),
            origin: Origin::Listed,
            value: Some(380.0),
            source: String::new(),
            detail: String::new(),
            note: None,
            evidence: String::new(),
            query: Some("rtx 3070 ti".into()),
            ka_url: None,
            ebay_url: None,
            gh_url: None,
            stale: false,
        }];
        let v = verkauf_aus(&a, jetzt).expect("Verkauf");
        assert_eq!((v.suche.as_str(), v.preis, v.tage), ("rtx 3070 ti", 320.0, 5));
        // Zu lange online: eher abgelaufen als verkauft
        assert!(verkauf_aus(&AdRecord { posted_ts: jetzt - 40 * 86_400, ..a.clone() }, jetzt).is_none());
        // Tausch, ohne Preis, keine Teile-Anzeige
        let mut t = a.clone();
        t.extraction.flags.trade = true;
        assert!(verkauf_aus(&t, jetzt).is_none());
        assert!(verkauf_aus(&AdRecord { price: None, ..a.clone() }, jetzt).is_none());
        assert!(verkauf_aus(&AdRecord { teil: false, ..a.clone() }, jetzt).is_none());
        // Bundle mit zwei Teilen zählt nicht
        let mut b = a.clone();
        b.extraction = crate::extract::extract("Ryzen 5 5600X + RTX 3070 Ti Bundle", "");
        assert!(verkauf_aus(&b, jetzt).is_none());
    }

    #[test]
    fn cert_id_nicht_im_klartext_unter_windows() {
        let dir = std::env::temp_dir().join(format!("pc-check-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Settings::default();
        s.market.ebay_app_id = "App-PRD-1".into();
        s.market.ebay_cert_id = "PRD-geheim".into();
        s.save(&dir);
        let json = std::fs::read_to_string(dir.join("settings.json")).unwrap();
        assert!(!json.contains("\"ebay_cert_id\""), "Klarfeld gespeichert");
        if cfg!(windows) {
            assert!(!json.contains("PRD-geheim"));
        }
        let l = Settings::load(&dir);
        assert_eq!((l.market.ebay_app_id.as_str(), l.market.ebay_cert_id.as_str()), ("App-PRD-1", "PRD-geheim"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn ruhezeit_ueber_mitternacht() {
        let mut s = Settings::default();
        assert!(!s.ruhezeit(23));
        s.ruhe_an = true;
        assert!(s.ruhezeit(22) && s.ruhezeit(0) && s.ruhezeit(6) && !s.ruhezeit(7) && !s.ruhezeit(21));
        s.ruhe_von = 9;
        s.ruhe_bis = 17;
        assert!(s.ruhezeit(9) && s.ruhezeit(16) && !s.ruhezeit(17) && !s.ruhezeit(8));
    }

    #[test]
    fn ausschlusswoerter() {
        let mut s = Settings::default();
        let rec = AdRecord { title: "SUCHE Gaming PC".into(), description: "Grafikkarte defekt".into(), ..Default::default() };
        assert!(!s.ausgeschlossen(&rec), "ohne Wörter nichts ausgeschlossen");
        s.exclude_words = " Bastler , ,suche".into();
        assert_eq!(s.ausschluss_woerter(), vec!["bastler", "suche"]);
        assert!(s.ausgeschlossen(&rec), "Titel, Groß- und Kleinschreibung egal");
        s.exclude_words = "defekt".into();
        assert!(s.ausgeschlossen(&rec), "auch in der Beschreibung");
        s.exclude_words = "tausche".into();
        assert!(!s.ausgeschlossen(&rec));
    }

    #[test]
    fn merken_und_preisverlauf_bleiben_gespeichert() {
        let a = AdRecord {
            id: "1".into(),
            starred: true,
            hidden: true,
            note: "Samstag anrufen".into(),
            price_history: vec![(1_700_000_000, "500 € VB".into())],
            price: Some(450.0),
            ..Default::default()
        };
        let json = serde_json::to_string(&a).unwrap();
        let b: AdRecord = serde_json::from_str(&json).unwrap();
        assert!(b.starred && b.hidden);
        assert_eq!(b.note, "Samstag anrufen");
        assert_eq!(b.price_history, a.price_history);
        // Berechnete Felder werden nicht gespeichert
        assert_eq!(b.price, None);
        // Alte Dateien ohne die neuen Felder lassen sich lesen
        let alt: AdRecord = serde_json::from_str(r#"{"id":"2","title":"PC"}"#).unwrap();
        assert!(!alt.starred && alt.note.is_empty() && alt.price_history.is_empty());
    }

    #[test]
    fn compact_roundtrip_and_legacy() {
        let dir = std::env::temp_dir().join(format!("pccheck-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // Altformat mit Bewertung im Klartext
        std::fs::write(dir.join("ads.json"), r#"[{"id":"1","url":"u","title":"PC","price_text":"100 €","location":"x","posted":"","description":"Ryzen 5 3600","first_seen":"","extraction":{"parts":[],"flags":{}},"valuation":{"worst":5.0},"notified":false}]"#).unwrap();
        let mut st = Store::load(&dir);
        assert_eq!(st.ads.len(), 1);
        st.ads[0].valuation.worst = 123.0;
        st.queue.push(AdSummary { id: "2".into(), ..Default::default() });
        st.save();
        assert!(!dir.join("ads.json").exists());
        let raw = String::from_utf8_lossy(&std::fs::read(dir.join("ads.json.gz")).unwrap()).to_string();
        assert!(!raw.contains("Ryzen"), "Datei muss komprimiert sein");
        let st2 = Store::load(&dir);
        assert_eq!((st2.ads.len(), st2.queue.len()), (1, 1));
        // Bewertung wird nicht gespeichert, sondern beim Laden neu berechnet
        assert_eq!(st2.ads[0].valuation.worst, 0.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
