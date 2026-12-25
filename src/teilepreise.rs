//! Seite "Teilepreise": alle abgefragten Teile mit ihren Marktpreisen, durchsuchbar.
//!
//! Die Daten kommen aus dem Preis-Cache. Der Marktwert ist der Median der passenden Angebote oder Verkäufe nach
//! Entfernen von Ausreißern, also ein robuster Durchschnitt.

use crate::market::{self, Entry, MarketService, Stats};
use crate::model::Category;

#[derive(Clone, Debug, Default)]
pub struct Zeile {
    /// Cache-Schlüssel, etwa "nvidia:gtx-1080"
    pub key: String,
    /// Anzeigename, etwa "GTX 1080"
    pub name: String,
    /// Suchbegriff für Kleinanzeigen, eBay und Co., etwa "gtx 1080"
    pub suche: String,
    pub kategorie: Option<Category>,
    /// Wert, mit dem PC-Check rechnet, und seine Quelle
    pub wert: Option<f64>,
    pub quelle: String,
    pub ka: Option<Stats>,
    pub ebay: Option<Stats>,
    pub ebay_api: bool,
    pub kv: Option<Stats>,
    /// günstigster Neupreis von Geizhals oder Amazon
    pub neu: Option<f64>,
    /// abgefragt (Unix-Zeit)
    pub stand: i64,
}

/// Alle Teile im Preis-Cache, mit beobachteten Verkäufen und dem Wert nach den Einstellungen
pub fn zeilen(m: &MarketService) -> Vec<Zeile> {
    let settings = m.settings.lock().unwrap().clone();
    m.eintraege()
        .into_iter()
        .map(|(key, mut e)| {
            let suche = if e.suche.is_empty() { suche_aus_key(&key) } else { e.suche.clone() };
            e.kv = m.verkauft(&suche);
            zeile(&key, &suche, &e, &settings)
        })
        .collect()
}

fn zeile(key: &str, suche: &str, e: &Entry, settings: &market::MarketSettings) -> Zeile {
    let wert = market::value(e, settings);
    Zeile {
        key: key.to_string(),
        name: name_aus_key(key),
        suche: suche.to_string(),
        kategorie: e.kategorie.or_else(|| kategorie_aus_key(key)),
        wert: wert.as_ref().map(|w| w.0),
        quelle: wert.map(|w| w.1).unwrap_or_default(),
        ka: e.ka.clone(),
        ebay: e.ebay.clone(),
        ebay_api: e.ebay_api,
        kv: e.kv.clone(),
        neu: [e.gh.as_ref(), e.amz.as_ref()].into_iter().flatten().map(|s| s.low).min_by(f64::total_cmp),
        stand: e.fetched,
    }
}

/// Kategorie aus dem Schlüssel, für Einträge aus älteren Versionen
pub fn kategorie_aus_key(key: &str) -> Option<Category> {
    let (art, rest) = key.split_once(':')?;
    Some(match art {
        "ram" => Category::Ram,
        "storage" => Category::Storage,
        "board" => Category::Mainboard,
        "psu" => Category::Psu,
        "cooler" => Category::Cooler,
        "nvidia" => Category::Gpu,
        "amd" if rest.starts_with("rx") || rest.starts_with("radeon") || rest.starts_with("vega") => Category::Gpu,
        "intel" if rest.starts_with("arc") || rest.starts_with('a') && rest[1..].starts_with(|c: char| c.is_ascii_digit()) => Category::Gpu,
        "amd" | "intel" => Category::Cpu,
        _ => return None,
    })
}

/// Lesbarer Name aus dem Schlüssel: "nvidia:gtx-1080" -> "GTX 1080", "ram:ddr4:16" -> "16 GB DDR4"
pub fn name_aus_key(key: &str) -> String {
    let teile: Vec<&str> = key.split(':').collect();
    match teile.as_slice() {
        ["ram", art, gb, ..] => {
            let so = gb.contains("so") || teile.len() > 3;
            let zahl: String = gb.chars().take_while(|c| c.is_ascii_digit()).collect();
            format!("{zahl} GB {}{}", art.to_uppercase(), if so { " SO-DIMM" } else { "" })
        }
        ["storage", art, gb] => {
            let gb: u32 = gb.parse().unwrap_or(0);
            let groesse = if gb >= 1000 && gb.is_multiple_of(1000) { format!("{} TB", gb / 1000) } else { format!("{gb} GB") };
            let art = match *art {
                "nvme" => "NVMe".to_string(),
                "ssd" => "SSD".to_string(),
                "hdd" => "HDD".to_string(),
                a => a.to_uppercase(),
            };
            format!("{groesse} {art}")
        }
        ["board", cs] => format!("{} Mainboard", cs.to_uppercase()),
        ["psu", w] => format!("Netzteil {w} W"),
        ["cooler", rest] => format!("AIO {} mm", rest.trim_start_matches("aio-")),
        // Grafikkarte mit Speichergröße: "rtx-3060@12gb" -> "RTX 3060 12GB"
        [_, modell] => {
            let (modell, speicher) = modell.split_once('@').unwrap_or((modell, ""));
            let name = modell.split('-').map(wort).collect::<Vec<_>>().join(" ");
            if speicher.is_empty() {
                name
            } else {
                format!("{name} {}", speicher.to_uppercase())
            }
        }
        _ => key.to_string(),
    }
}

/// Schreibweise eines Modellworts: "gtx" -> "GTX", "ti" -> "Ti", "ryzen" -> "Ryzen", "5600x" -> "5600X", "i7" bleibt
fn wort(w: &str) -> String {
    const GROSS: [&str; 10] = ["gtx", "rtx", "rx", "gt", "xt", "xtx", "gre", "hd", "fe", "oc"];
    if w == "ti" {
        "Ti".into()
    } else if GROSS.contains(&w) {
        w.to_uppercase()
    } else if w.len() == 2 && w.starts_with('i') && w[1..].chars().all(|c| c.is_ascii_digit()) {
        w.into()
    } else if w.chars().any(|c| c.is_ascii_digit()) {
        w.to_uppercase()
    } else {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }
}

/// Suchbegriff aus dem Schlüssel, für Einträge aus älteren Versionen ohne gespeicherten Suchbegriff
pub fn suche_aus_key(key: &str) -> String {
    match key.split_once(':') {
        Some(("nvidia" | "amd" | "intel", modell)) => modell.split('@').next().unwrap_or(modell).replace('-', " "),
        _ => name_aus_key(key).to_lowercase(),
    }
}

/// Spalten der Tabelle, in der Standardreihenfolge
pub const SPALTEN: [&str; 8] = ["Teil", "Kategorie", "Marktwert", "Kleinanzeigen", "eBay", "Verkauft", "Neu ab", "Stand"];

/// Zahlen-Spalten sortieren zuerst absteigend, Text-Spalten aufsteigend
pub fn absteigend_zuerst(spalte: usize) -> bool {
    spalte >= 2
}

/// Zeilen nach einer Spalte sortieren; fehlende Werte stehen immer am Ende
pub fn sortieren(zeilen: &mut [&Zeile], spalte: usize, absteigend: bool) {
    use crate::ansicht::zahl_vergleich;
    let median = |s: &Option<Stats>| s.as_ref().map(|s| s.median);
    zeilen.sort_by(|a, b| {
        let text = |x: &str, y: &str| if absteigend { y.cmp(x) } else { x.cmp(y) };
        match spalte {
            0 => text(&a.name.to_lowercase(), &b.name.to_lowercase()),
            1 => text(a.kategorie.map(|c| c.name()).unwrap_or("~"), b.kategorie.map(|c| c.name()).unwrap_or("~")).then(a.name.cmp(&b.name)),
            2 => zahl_vergleich(a.wert, b.wert, absteigend),
            3 => zahl_vergleich(median(&a.ka), median(&b.ka), absteigend),
            4 => zahl_vergleich(median(&a.ebay), median(&b.ebay), absteigend),
            5 => zahl_vergleich(median(&a.kv), median(&b.kv), absteigend),
            6 => zahl_vergleich(a.neu, b.neu, absteigend),
            _ => zahl_vergleich(Some(a.stand as f64), Some(b.stand as f64), absteigend),
        }
    });
}

/// Wörter, die in der Suche fehlen oder anders lauten dürfen: "rtx 1080" findet "GTX 1080"
const OPTIONAL: [&str; 9] = ["rtx", "gtx", "geforce", "nvidia", "radeon", "amd", "intel", "core", "grafikkarte"];

/// Passt die Zeile zur Suche? Jedes Wort der Suche muss im Namen, Suchbegriff oder Schlüssel stehen; Marken und
/// "rtx"/"gtx" sind optional, solange noch ein anderes Wort übrig bleibt.
pub fn passt(z: &Zeile, suche: &str) -> bool {
    let woerter: Vec<String> = suche.to_lowercase().split_whitespace().map(str::to_string).collect();
    if woerter.is_empty() {
        return true;
    }
    let text = format!("{} {} {}", z.name.to_lowercase(), z.suche, z.key.replace(['-', ':'], " "));
    let pflicht: Vec<&String> = woerter.iter().filter(|w| !OPTIONAL.contains(&w.as_str())).collect();
    let pruefen: Vec<&String> = if pflicht.is_empty() { woerter.iter().collect() } else { pflicht };
    // Wortanfang reicht ("108" findet "1080"), damit beim Tippen schon etwas erscheint
    pruefen.iter().all(|w| text.split_whitespace().any(|t| t.starts_with(w.as_str())))
}

/// Varianten einer Eingabe für die Abfrage: "rtx 1080" gibt es nicht, "gtx 1080" schon
pub fn varianten(eingabe: &str) -> Vec<String> {
    let e = eingabe.trim().to_lowercase();
    let mut v = vec![e.clone()];
    if e.contains("rtx") {
        v.push(e.replace("rtx", "gtx"));
    } else if e.contains("gtx") {
        v.push(e.replace("gtx", "rtx"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen_aus_schluesseln() {
        assert_eq!(name_aus_key("nvidia:gtx-1080"), "GTX 1080");
        assert_eq!(name_aus_key("nvidia:rtx-3070-ti"), "RTX 3070 Ti");
        assert_eq!(name_aus_key("amd:ryzen-5-5600x"), "Ryzen 5 5600X");
        assert_eq!(name_aus_key("intel:i7-8700k"), "i7 8700K");
        assert_eq!(name_aus_key("amd:rx-6800-xt"), "RX 6800 XT");
        assert_eq!(name_aus_key("ram:ddr4:16"), "16 GB DDR4");
        assert_eq!(name_aus_key("storage:nvme:1000"), "1 TB NVMe");
        assert_eq!(name_aus_key("storage:ssd:500"), "500 GB SSD");
        assert_eq!(name_aus_key("board:b550"), "B550 Mainboard");
        assert_eq!(name_aus_key("psu:650"), "Netzteil 650 W");
        assert_eq!(kategorie_aus_key("amd:rx-6800-xt"), Some(Category::Gpu));
        assert_eq!(kategorie_aus_key("amd:ryzen-5-5600x"), Some(Category::Cpu));
        assert_eq!(kategorie_aus_key("intel:arc-a770"), Some(Category::Gpu));
        assert_eq!(kategorie_aus_key("intel:i7-8700k"), Some(Category::Cpu));
        assert_eq!(suche_aus_key("nvidia:gtx-1080"), "gtx 1080");
        assert_eq!(name_aus_key("nvidia:rtx-3060@12gb"), "RTX 3060 12GB");
        assert_eq!(suche_aus_key("nvidia:rtx-3060@12gb"), "rtx 3060");
    }

    #[test]
    fn nach_spalten_sortieren() {
        let z = |name: &str, wert: Option<f64>| Zeile { name: name.into(), wert, ..Default::default() };
        let (a, b, c) = (z("GTX 1080", Some(140.0)), z("RTX 3060", Some(350.0)), z("B550 Mainboard", None));
        let mut v = vec![&a, &b, &c];
        sortieren(&mut v, 2, true);
        assert_eq!(v.iter().map(|z| z.name.as_str()).collect::<Vec<_>>(), ["RTX 3060", "GTX 1080", "B550 Mainboard"]);
        sortieren(&mut v, 2, false);
        assert_eq!(v.iter().map(|z| z.name.as_str()).collect::<Vec<_>>(), ["GTX 1080", "RTX 3060", "B550 Mainboard"], "ohne Wert hinten");
        sortieren(&mut v, 0, false);
        assert_eq!(v.iter().map(|z| z.name.as_str()).collect::<Vec<_>>(), ["B550 Mainboard", "GTX 1080", "RTX 3060"]);
        assert!(!absteigend_zuerst(0) && absteigend_zuerst(2));
    }

    #[test]
    fn suche_verzeiht_rtx_statt_gtx() {
        let z = Zeile { key: "nvidia:gtx-1080".into(), name: "GTX 1080".into(), suche: "gtx 1080".into(), ..Default::default() };
        let ti = Zeile { key: "nvidia:gtx-1080-ti".into(), name: "GTX 1080 Ti".into(), suche: "gtx 1080 ti".into(), ..Default::default() };
        let r = Zeile { key: "amd:ryzen-5-5600x".into(), name: "Ryzen 5 5600X".into(), suche: "ryzen 5 5600".into(), ..Default::default() };
        assert!(passt(&z, "rtx 1080"));
        assert!(passt(&z, "GTX 1080"));
        assert!(passt(&z, "108"));
        assert!(passt(&ti, "rtx 1080"), "1080 Ti gehört zur Suche nach 1080 dazu");
        assert!(!passt(&z, "1080 ti"));
        assert!(!passt(&r, "rtx 1080"));
        assert!(passt(&r, "5600x"));
        assert!(passt(&r, ""));
        assert_eq!(varianten(" RTX 1080 "), vec!["rtx 1080".to_string(), "gtx 1080".to_string()]);
        assert_eq!(varianten("ryzen 5 5600"), vec!["ryzen 5 5600".to_string()]);
    }
}
