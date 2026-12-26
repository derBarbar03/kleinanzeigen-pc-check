//! Teilewert berechnen und mit dem Angebotspreis vergleichen.
//!
//! Zwei Werte:
//! - **Worst Case**: nur Teile, die in der Anzeige genau genannt sind und Marktdaten haben.
//! - **Möglich**: zusätzlich Schätzungen (ungenaue Modellangaben, nicht genannte Pflichtteile, angenommener Speichertyp).
//!
//! Netzteil, Gehäuse und HDDs werden (Standard) nicht eingerechnet.

use crate::market::{self, Lookup, MarketService, Query};
use crate::model::{Category, Extraction, Part, StorageKind};
use crate::{ebay, kleinanzeigen};
use serde::{Deserialize, Serialize};

/// Bei Änderungen an der Bewertung erhöhen: gespeicherte Anzeigen werden dann beim Start neu berechnet.
pub const VALUATION_VERSION: u32 = 5;

/// Unter diesem Anteil am Marktwert gilt ein Preis als verdächtig günstig
pub const VERDAECHTIG_ANTEIL: f64 = 0.35;

/// Was eine Anzeige anbietet
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    KomplettPc,
    /// Mehrere Teile ohne kompletten PC, etwa CPU, Mainboard und RAM
    Bundle,
    Einzelteil,
    /// Keine Teile erkannt
    Unbekannt,
}

impl Art {
    pub fn name(self) -> &'static str {
        match self {
            Art::KomplettPc => "Komplett-PC",
            Art::Bundle => "Bundle",
            Art::Einzelteil => "Einzelteil",
            Art::Unbekannt => "",
        }
    }
}

/// Für Teile-Anzeigen: nur Teilearten, die der Titel nennt. Grafikkarten-Anzeigen erwähnen oft das Testsystem
/// ("lief mit Ryzen 5 und 32 GB RAM"), das darf nicht als mitverkauft zählen. Bundles bleiben, wie sie sind.
pub fn nur_titel_teile(e: &mut Extraction) {
    if e.flags.bundle {
        return;
    }
    let im_titel: std::collections::HashSet<Category> = e.parts.iter().filter(|p| p.from_title).map(|p| p.category).collect();
    if !im_titel.is_empty() {
        e.parts.retain(|p| im_titel.contains(&p.category));
        // Komplett-PC nur, wenn der Titel selbst danach aussieht, wie in der Erkennung
        let c = |x: Category| im_titel.contains(&x);
        e.flags.complete_pc = (e.flags.pc_title && (c(Category::Cpu) || c(Category::Gpu))) || (c(Category::Cpu) && (c(Category::Storage) || c(Category::Gpu)));
    }
}

/// Komplett-PC, Bundle oder Einzelteil, aus den erkannten Teilen
pub fn art(e: &Extraction) -> Art {
    if e.flags.complete_pc {
        return Art::KomplettPc;
    }
    let kategorien: std::collections::HashSet<Category> = e.parts.iter().map(|p| p.category).collect();
    match kategorien.len() {
        0 => Art::Unbekannt,
        1 if !e.flags.bundle => Art::Einzelteil,
        _ => Art::Bundle,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Origin {
    /// in der Anzeige genau genannt – zählt zum Worst Case
    Listed,
    /// Schätzung für ein mögliches Teil – zählt nur zum möglichen Wert
    Estimated,
    /// erkannt, aber bewusst nicht eingerechnet (HDD, wenn eingestellt)
    Excluded,
    /// genannt und bewertet, zählt aber nur zum möglichen Wert, nicht zum Worst Case: Gehäuse, Netzteil, CPU-Kühler
    NurMoeglich,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartValue {
    pub category: Category,
    pub label: String,
    pub origin: Origin,
    pub value: Option<f64>,
    /// "eBay verkauft (n=14)" oder Grund für fehlende Daten
    pub source: String,
    /// Kleinanzeigen- und eBay-Werte im Detail
    pub detail: String,
    pub note: Option<String>,
    pub evidence: String,
    pub query: Option<String>,
    /// Direktlinks zu den durchgeführten Suchen
    #[serde(default)]
    pub ka_url: Option<String>,
    #[serde(default)]
    pub ebay_url: Option<String>,
    #[serde(default)]
    pub gh_url: Option<String>,
    /// Preis älter als die Merkdauer (wird im Hintergrund aufgefrischt)
    #[serde(default)]
    pub stale: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DealSettings {
    pub min_savings_eur: f64,
    pub min_ratio: f64,
    /// Schätzungen für nicht genannte Pflichtteile (Mainboard) berechnen
    pub estimate_missing: bool,
    /// HDDs nicht einrechnen. Netzteil, Gehäuse und CPU-Kühler zählen ohnehin nur zum möglichen Wert.
    /// Der Name stammt aus älteren Versionen, als die Einstellung auch Netzteil und Gehäuse betraf.
    pub exclude_psu_case_hdd: bool,
    /// Für Einzelteile und Bundles: eigene, niedrigere Schwellen, ein RAM-Kit spart keine 100 €
    pub teile_min_savings_eur: f64,
    pub teile_min_ratio: f64,
}

impl Default for DealSettings {
    fn default() -> Self {
        DealSettings { min_savings_eur: 100.0, min_ratio: 1.25, estimate_missing: true, exclude_psu_case_hdd: true, teile_min_savings_eur: 40.0, teile_min_ratio: 1.3 }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Valuation {
    pub version: u32,
    pub parts: Vec<PartValue>,
    /// Summe der genau genannten Teile mit Marktdaten
    pub worst: f64,
    /// Worst Case plus Schätzungen
    pub possible: f64,
    pub price: Option<f64>,
    pub negotiable: bool,
    /// Kosten für Hin- und Rückfahrt
    pub travel_cost: Option<f64>,
    /// Preis plus Fahrtkosten
    pub price_worst: Option<f64>,
    /// Worst Case minus Preis plus Fahrt
    pub diff: Option<f64>,
    /// Möglicher Wert minus Preis
    pub diff_possible: Option<f64>,
    /// Worst Case / (Preis plus Fahrt)
    pub ratio: Option<f64>,
    /// Deal schon im Worst Case: mindestens eine der beiden Schwellen (Ersparnis, Faktor) erreicht
    pub is_deal: bool,
    /// Super Deal: beide Schwellen erreicht
    pub super_deal: bool,
    /// Deal nur mit den Schätzungen
    pub possible_deal: bool,
    /// Teile ohne Marktdaten
    pub no_data: usize,
    /// noch nicht abgefragt (kommt in der nächsten Runde)
    pub pending: usize,
    /// Teile mit veralteten Preisen
    pub stale: usize,
    pub missing: Vec<Category>,
    pub warnings: Vec<String>,
    /// Preis unter 35 % des Marktwerts: oft Betrug, Defekt oder ein verkapptes Tauschangebot
    pub verdaechtig: bool,
}

/// Kurze Übersicht der Quellen, eine Zeile je Quelle.
fn describe(entry: &market::Entry) -> String {
    let mut lines = Vec::new();
    let line = |name: &str, stats: &Option<market::Stats>, error: &Option<String>, unit: &str| match (stats, error) {
        (Some(s), _) if s.low < s.high => format!("{name} {:.0} € · {} {unit} · {:.0}–{:.0} €", s.median, s.n, s.low, s.high),
        (Some(s), _) => format!("{name} {:.0} € · {} {unit}", s.median, s.n),
        (None, Some(e)) if e.contains("gesperrt") => format!("{name} gesperrt"),
        (None, Some(e)) if e.starts_with("API") => format!("{name} {e}"),
        (None, Some(_)) => format!("{name} nicht erreichbar"),
        (None, None) => format!("{name} keine Treffer"),
    };
    if let Some(kv) = &entry.kv {
        lines.push(format!("Kleinanzeigen verkauft {:.0} € · {} beobachtet · {:.0}–{:.0} €", kv.median, kv.n, kv.low, kv.high));
    }
    if entry.ka_used {
        lines.push(line("Kleinanzeigen", &entry.ka, &entry.ka_error, "Angebote"));
    }
    if entry.ebay_used {
        if entry.ebay_api {
            lines.push(line("eBay-API", &entry.ebay, &entry.ebay_error, "Angebote"));
        } else {
            lines.push(line("eBay", &entry.ebay, &entry.ebay_error, "Verkäufe"));
        }
    }
    let neu = |name: &str, stats: &Option<market::Stats>, error: &Option<String>| match (stats, error) {
        (Some(s), _) => format!("{name} neu ab {:.0} € · {} {}", s.low, s.n, if s.n == 1 { "Produkt" } else { "Produkte" }),
        (None, Some(e)) if e.contains("gesperrt") => format!("{name} gesperrt"),
        (None, Some(_)) => format!("{name} nicht erreichbar"),
        (None, None) => format!("{name} keine Treffer"),
    };
    if entry.gh_used {
        lines.push(neu("Geizhals", &entry.gh, &entry.gh_error));
    }
    if entry.amz_used {
        lines.push(neu("Amazon", &entry.amz, &entry.amz_error));
    }
    if entry.stale {
        let days = ((chrono::Utc::now().timestamp() - entry.fetched) as f64 / 86400.0).round().max(1.0);
        lines.push(format!("Stand vor {days:.0} Tagen"));
    }
    lines.join("\n")
}

/// Einordnung eines erkannten Teils und kurzer Hinweis.
fn classify(p: &Part, deal: &DealSettings, einzelteil: bool) -> (Origin, Option<String>) {
    let hdd = p.category == Category::Storage && p.attrs.storage_kind == Some(StorageKind::Hdd);
    if deal.exclude_psu_case_hdd && hdd {
        (Origin::Excluded, None)
    } else if !einzelteil && matches!(p.category, Category::Psu | Category::Case | Category::Cooler) {
        // Gehäuse, Netzteil, CPU-Kühler: Verkaufswert zählt zum möglichen Wert, nicht zum Worst Case.
        // Wird so ein Teil allein angeboten, zählt es wie jedes Einzelteil.
        (Origin::NurMoeglich, Some("Nur im möglichen Wert".into()))
    } else if p.attrs.partial {
        (Origin::Estimated, Some("Modell unklar".into()))
    } else if p.category == Category::Storage && p.attrs.guessed {
        (Origin::Estimated, Some("Typ unbekannt".into()))
    } else {
        (Origin::Listed, None)
    }
}

/// Ein zu bewertendes Teil.
struct Item {
    category: Category,
    label: String,
    origin: Origin,
    note: Option<String>,
    evidence: String,
    query: Option<Query>,
}

fn priced(market: &MarketService, item: Item, allow_fetch: bool) -> (PartValue, bool) {
    let mut pv = PartValue {
        category: item.category,
        label: item.label,
        origin: item.origin,
        value: None,
        source: String::new(),
        detail: String::new(),
        note: item.note,
        evidence: item.evidence,
        query: None,
        ka_url: None,
        ebay_url: None,
        gh_url: None,
        stale: false,
    };
    let Some(q) = item.query else {
        pv.source = "Modell unklar".into();
        return (pv, false);
    };
    let settings = market.settings.lock().unwrap().clone();
    if settings.use_kleinanzeigen {
        pv.ka_url = Some(kleinanzeigen::market_search_url(&q.text));
    }
    if settings.use_ebay {
        pv.ebay_url = Some(ebay::sold_url(&q.text));
    }
    if settings.use_geizhals {
        pv.gh_url = Some(crate::geizhals::search_url(&q.text));
    }
    pv.query = Some(q.text.clone());
    // Der Hinweis der Suchanfrage ist genauer ("Geschätzt über i5-8500"), außer beim Speichertyp
    if q.note.is_some() && item.category != Category::Storage {
        pv.note = q.note.clone();
    }
    match market.lookup(&q, allow_fetch) {
        Lookup::Pending => {
            pv.source = "Wird abgefragt".into();
            (pv, true)
        }
        Lookup::Found(entry) => {
            let mut entry = *entry;
            entry.kv = market.verkauft(&q.text);
            pv.detail = describe(&entry);
            pv.stale = entry.stale;
            match market::value(&entry, &settings) {
                Some((v, src)) => {
                    pv.value = Some(v);
                    pv.source = src;
                }
                None => pv.source = "Keine Daten".into(),
            }
            (pv, false)
        }
    }
}

/// Bewertet eine Anzeige. `travel_cost` = Kosten für Hin- und Rückfahrt; sie zählen zum Worst Case.
pub fn evaluate(e: &Extraction, price: Option<f64>, negotiable: bool, travel_cost: Option<f64>, market: &MarketService, deal: &DealSettings, allow_fetch: bool) -> Valuation {
    let mut v = Valuation { version: VALUATION_VERSION, price, negotiable, travel_cost, ..Default::default() };
    let count = |v: &mut Valuation, pv: &PartValue, pending: bool| {
        if pending || pv.value.is_none() && pv.origin != Origin::Excluded {
            v.no_data += 1;
        }
        if pending {
            v.pending += 1;
        }
        if pv.stale {
            v.stale += 1;
        }
    };
    let einzelteil = art(e) == Art::Einzelteil;
    for p in &e.parts {
        let (origin, note) = classify(p, deal, einzelteil);
        if origin == Origin::Excluded {
            v.parts.push(PartValue {
                category: p.category,
                label: p.label.clone(),
                origin,
                value: None,
                source: "Nicht eingerechnet".into(),
                detail: String::new(),
                note,
                evidence: p.evidence.clone(),
                query: None,
                ka_url: None,
                ebay_url: None,
                gh_url: None,
                stale: false,
            });
            continue;
        }
        let item = Item { category: p.category, label: p.label.clone(), origin, note, evidence: p.evidence.clone(), query: market::query_for(p) };
        let (pv, pending) = priced(market, item, allow_fetch);
        // Schätzungen ohne Daten zählen nicht als "ohne Daten" – sie sind ohnehin unsicher
        if origin == Origin::Listed {
            count(&mut v, &pv, pending);
        } else if pending {
            v.pending += 1;
        }
        v.parts.push(pv);
    }
    if deal.estimate_missing {
        // Fehlende Netzteile und Gehäuse eines Komplett-PCs mit schätzen: Sie lassen sich beim Ausschlachten verkaufen
        for (category, label, q) in market::estimate_queries(e, true) {
            let item = Item { category, label, origin: Origin::Estimated, note: None, evidence: String::new(), query: Some(q) };
            let (pv, pending) = priced(market, item, allow_fetch);
            if pending {
                v.pending += 1;
            }
            if pv.stale {
                v.stale += 1;
            }
            v.parts.push(pv);
        }
    }
    let sum = |o: Origin| -> f64 { v.parts.iter().filter(|p| p.origin == o).filter_map(|p| p.value).sum::<f64>().round() + 0.0 };
    v.worst = sum(Origin::Listed);
    v.possible = v.worst + sum(Origin::Estimated) + sum(Origin::NurMoeglich);

    let f = &e.flags;
    let mut notes: Vec<String> = Vec::new();
    if f.wanted {
        notes.push("Gesuch".into());
    }
    if f.trade {
        notes.push("Tausch".into());
    }
    if f.defect {
        notes.push(match &f.defect_hint {
            Some(h) => format!("Defekt: {h}"),
            None => "Defekt".into(),
        });
    }
    if f.integrated {
        notes.push(format!("Komplettgerät: {}", f.integrated_reason.clone().unwrap_or_default()));
    }
    if f.multi {
        notes.push("Mehrere Geräte".into());
    }
    if let Some(z) = &f.zubehoer {
        notes.push(format!("Nur Zubehör: {z}"));
    }
    // "ohne Netzteil" und "Speicher nicht angegeben" zusammen als eine Meldung
    let mut missing: Vec<Category> = f.absent.clone();
    if f.complete_pc && !f.integrated {
        for c in [Category::Cpu, Category::Gpu, Category::Ram, Category::Storage] {
            let igpu = c == Category::Gpu && (f.igpu || e.first(Category::Cpu).map(|p| p.label.ends_with('G')).unwrap_or(false));
            if !e.has(c) && !missing.contains(&c) && !igpu {
                missing.push(c);
                v.missing.push(c);
            }
        }
    }
    if !missing.is_empty() {
        missing.sort();
        notes.push(format!("Fehlt: {}", missing.iter().map(|c| c.name()).collect::<Vec<_>>().join(", ")));
    }
    if e.parts.is_empty() {
        notes.push("Keine Teile erkannt".into());
    }
    if !f.extras.is_empty() {
        notes.push(format!("Extras: {}", f.extras.join(", ")));
    }
    v.warnings = notes;

    if let Some(p) = price {
        let p_worst = p + travel_cost.unwrap_or(0.0);
        v.price_worst = Some((p_worst * 100.0).round() / 100.0);
        v.diff = Some((v.worst - p_worst).round() + 0.0);
        v.diff_possible = Some((v.possible - p).round() + 0.0);
        v.ratio = if p_worst > 0.0 { Some(((v.worst / p_worst) * 100.0).round() / 100.0) } else { None };
    }
    // Komplett-PC: CPU oder GPU muss dabei sein. Einzelteile und Bundles: jedes Teil mit Marktwert zählt,
    // mit eigenen Schwellen, damit auch ein günstiges RAM-Kit oder Mainboard ein Deal sein kann
    let komplett = art(e) == Art::KomplettPc;
    let core = |origins: &[Origin]| v.parts.iter().any(|p| origins.contains(&p.origin) && (!komplett || matches!(p.category, Category::Cpu | Category::Gpu)) && p.value.is_some());
    let (core_listed, core_any) = (core(&[Origin::Listed]), core(&[Origin::Listed, Origin::Estimated]));
    let blocked = f.wanted || f.trade || f.defect || f.integrated || f.multi || f.zubehoer.is_some();
    let (min_savings, min_ratio) = if komplett { (deal.min_savings_eur, deal.min_ratio) } else { (deal.teile_min_savings_eur, deal.teile_min_ratio) };
    // Die zwei Schwellen: Ersparnis in Euro und Faktor Wert/Preis
    let schwellen = |total: f64, p: f64| (total - p >= min_savings, total > p && (p == 0.0 || total / p >= min_ratio));
    // Zu gut, um wahr zu sein? Bei 1 € oder 0 € ("zu verschenken", Tausch) nicht, das ist eine andere Geschichte
    if let Some(p) = price.filter(|p| *p >= 5.0) {
        if v.worst > 0.0 && p < v.worst * VERDAECHTIG_ANTEIL {
            v.verdaechtig = true;
            v.warnings.push(format!("Vorsicht: nur {:.0} % vom Marktwert, Betrug, Defekt oder Tausch möglich", p / v.worst * 100.0));
        }
    }
    if let (Some(p), Some(pw), false) = (price, v.price_worst, blocked) {
        // Worst Case: genannte Teile gegen Preis plus Fahrt; Möglich: mit Schätzungen gegen den reinen Preis
        // Deal: eine der beiden Schwellen erreicht, Super Deal: beide
        let (ersparnis, faktor) = schwellen(v.worst, pw);
        v.is_deal = core_listed && (ersparnis || faktor);
        v.super_deal = v.is_deal && ersparnis && faktor;
        let (ersparnis, faktor) = schwellen(v.possible, p);
        v.possible_deal = !v.is_deal && core_any && (ersparnis || faktor);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract::extract;
    use crate::market::{Entry, MarketSettings, Stats};
    use std::sync::Arc;

    fn entry(v: f64) -> Entry {
        Entry { ka: Some(Stats { median: v, n: 10, low: v, high: v, examples: vec![] }), ka_used: true, ebay_used: true, fetched: chrono::Utc::now().timestamp(), ..Default::default() }
    }

    fn market(prices: &[(&str, f64)]) -> MarketService {
        let m = MarketService::new(Arc::new(crate::net::Fetcher::new((0.0, 0.0))), MarketSettings::default(), None);
        for (k, v) in prices {
            m.insert_cached(k, entry(*v));
        }
        m
    }

    #[test]
    fn deal_und_super_deal() {
        let m = market(&[("nvidia:rtx-3070", 300.0)]);
        let e = extract("RTX 3070", "");
        let d = DealSettings { teile_min_savings_eur: 40.0, teile_min_ratio: 1.3, ..DealSettings::default() };
        // 300 gegen 200: 100 € und Faktor 1,5, beide Schwellen
        let v = evaluate(&e, Some(200.0), false, None, &m, &d, false);
        assert!(v.is_deal && v.super_deal);
        // 300 gegen 250: 50 € reichen, Faktor 1,2 nicht: Deal, kein Super Deal
        let v = evaluate(&e, Some(250.0), false, None, &m, &d, false);
        assert!(v.is_deal && !v.super_deal);
        // Faktor allein: 300 gegen 225 wäre beides; mit höherer Euro-Schwelle nur der Faktor
        let d2 = DealSettings { teile_min_savings_eur: 100.0, ..d.clone() };
        let v = evaluate(&e, Some(225.0), false, None, &m, &d2, false);
        assert!(v.is_deal && !v.super_deal);
        // Keine Schwelle
        let v = evaluate(&e, Some(290.0), false, None, &m, &d, false);
        assert!(!v.is_deal && !v.super_deal);
    }

    #[test]
    fn kuehler_netzteil_gehaeuse_nur_moeglich() {
        let m = market(&[("amd:ryzen-5-5600x", 100.0), ("nvidia:rtx-3070", 300.0), ("psu:650", 50.0), ("case:generic", 30.0)]);
        let e = extract("Gaming PC", "CPU: Ryzen 5 5600X\nGPU: RTX 3070\nRAM: 16GB DDR4\nSSD: 1TB NVMe\nKühler: be quiet Dark Rock 4");
        let v = evaluate(&e, Some(300.0), false, None, &m, &DealSettings::default(), false);
        // Kühler genannt, aber nicht im Worst Case; Netzteil und Gehäuse fehlen und werden geschätzt
        assert!(v.parts.iter().any(|p| p.category == Category::Cooler && p.origin == Origin::NurMoeglich), "{:?}", v.parts);
        assert_eq!(v.worst, 400.0);
        let geschaetzt: Vec<Category> = v.parts.iter().filter(|p| p.origin == Origin::Estimated).map(|p| p.category).collect();
        assert!(geschaetzt.contains(&Category::Psu) && geschaetzt.contains(&Category::Case), "{geschaetzt:?}");
        assert!(v.possible >= 400.0 + 30.0);
        // Ein Netzteil allein angeboten zählt wie jedes Einzelteil
        let e = extract("be quiet Pure Power 11 650W Netzteil", "");
        let v = evaluate(&e, Some(20.0), false, None, &m, &DealSettings::default(), false);
        assert!(v.parts.iter().all(|p| p.origin == Origin::Listed), "{:?}", v.parts);
        assert_eq!(v.worst, 50.0);
    }

    #[test]
    fn new_price_caps_used_value() {
        let m = market(&[]);
        let mut e = entry(300.0);
        e.gh_used = true;
        e.gh = Some(Stats { median: 260.0, n: 3, low: 249.0, high: 280.0, examples: vec![] });
        m.insert_cached("nvidia:rtx-4060", e);
        let x = extract("PC", "RTX 4060");
        let v = evaluate(&x, Some(100.0), false, None, &m, &DealSettings::default(), false);
        let gpu = v.parts.iter().find(|p| p.category == Category::Gpu).unwrap();
        assert_eq!((gpu.value, gpu.source.as_str()), (Some(249.0), "Neupreis"));
        assert!(gpu.detail.contains("Geizhals neu ab 249 €"));
        assert!(gpu.gh_url.as_deref().unwrap().starts_with("https://geizhals.de/?fs=rtx+4060"));
        // Ohne Obergrenze bleibt der Gebrauchtwert
        m.settings.lock().unwrap().new_price_cap = false;
        let v = evaluate(&x, Some(100.0), false, None, &m, &DealSettings::default(), false);
        assert_eq!(v.parts.iter().find(|p| p.category == Category::Gpu).unwrap().value, Some(300.0));
    }

    #[test]
    fn verdaechtig_guenstig() {
        let m = market(&[("nvidia:rtx-4090", 1500.0)]);
        let e = extract("RTX 4090 Founders Edition", "");
        let v = evaluate(&e, Some(300.0), false, None, &m, &DealSettings::default(), false);
        assert!(v.verdaechtig && v.warnings.iter().any(|w| w.starts_with("Vorsicht: nur 20 %")), "{:?}", v.warnings);
        assert!(!evaluate(&e, Some(900.0), false, None, &m, &DealSettings::default(), false).verdaechtig);
        assert!(!evaluate(&e, Some(1.0), false, None, &m, &DealSettings::default(), false).verdaechtig, "1 € ist kein Preis");
    }

    #[test]
    fn testsystem_zaehlt_nicht() {
        let mut e = extract("ASUS RTX 3080 OC 12GB", "Lief stabil in meinem System mit Ryzen 5 5600X und 32GB DDR4. Ohne OVP.");
        assert!(e.has(Category::Cpu), "die Erkennung sieht die CPU in der Beschreibung");
        nur_titel_teile(&mut e);
        assert!(e.has(Category::Gpu) && !e.has(Category::Cpu) && !e.has(Category::Ram));
        assert_eq!(art(&e), Art::Einzelteil);
        // Bundle im Titel: alles bleibt
        let mut kit = extract("Aufrüstkit Bundle", "Ryzen 5 5600X, B550, 16GB DDR4");
        let vorher = kit.parts.len();
        nur_titel_teile(&mut kit);
        assert_eq!(kit.parts.len(), vorher);
    }

    #[test]
    fn einzelteile_und_bundles() {
        let m = market(&[("ram:ddr4:32", 110.0), ("amd:ryzen-5-5600x", 100.0), ("socket:am4", 70.0), ("nvidia:rtx-3070", 300.0)]);
        // Ein RAM-Kit für 60 € bei 110 € Marktwert: 50 € gespart, Faktor 1,8. Als Einzelteil ein Deal, ohne CPU oder GPU
        let ram = extract("32GB DDR4 RAM Arbeitsspeicher", "");
        assert_eq!(art(&ram), Art::Einzelteil);
        let v = evaluate(&ram, Some(60.0), false, None, &m, &DealSettings::default(), false);
        assert!(v.is_deal, "{v:?}");
        assert!(v.super_deal);
        // Mit den PC-Schwellen (100 € Ersparnis) reicht nur noch der Faktor: Deal, aber kein Super Deal
        let streng = DealSettings { teile_min_savings_eur: 100.0, ..DealSettings::default() };
        let v = evaluate(&ram, Some(60.0), false, None, &m, &streng, false);
        assert!(v.is_deal && !v.super_deal);
        // Aufrüstkit: Bundle, keine geschätzten Teile
        let kit = extract("Aufrüstkit Ryzen 5 5600X B550 16GB", "");
        assert_eq!(art(&kit), Art::Bundle);
        let v = evaluate(&kit, Some(100.0), false, None, &m, &DealSettings::default(), false);
        assert!(v.parts.iter().all(|p| p.origin != Origin::Estimated));
        // Komplett-PC bleibt Komplett-PC, mit den PC-Schwellen
        let pc = extract("Gaming PC", "Ryzen 5 5600X, RTX 3070, 16GB DDR4");
        assert_eq!(art(&pc), Art::KomplettPc);
        assert_eq!(art(&extract("Drucker HP LaserJet", "")), Art::Unbekannt);
    }

    #[test]
    fn worst_and_possible() {
        let m = market(&[
            ("amd:ryzen-5-5600x", 100.0),
            ("nvidia:rtx-3070", 300.0),
            ("ram:ddr4:16", 80.0),
            ("storage:nvme:1000", 60.0),
            ("storage:hdd:2000", 40.0),
            ("psu:650", 50.0),
            ("socket:am4", 70.0),
        ]);
        let e = extract("Gaming PC", "CPU: Ryzen 5 5600X\nGPU: RTX 3070\nRAM: 16GB DDR4\nSSD: 1TB NVMe\nHDD: 2TB\nNetzteil: 650W be quiet\nGehäuse: Fractal Meshify C");
        let v = evaluate(&e, Some(400.0), false, None, &m, &DealSettings::default(), false);
        // HDD nicht eingerechnet; Netzteil und Gehäuse nur im möglichen Wert; Mainboard nur geschätzt
        assert_eq!(v.worst, 540.0);
        assert_eq!(v.possible, 540.0 + 70.0 + 50.0);
        let excluded: Vec<Category> = v.parts.iter().filter(|p| p.origin == Origin::Excluded).map(|p| p.category).collect();
        assert_eq!(excluded, vec![Category::Storage]);
        let nur: Vec<Category> = v.parts.iter().filter(|p| p.origin == Origin::NurMoeglich).map(|p| p.category).collect();
        assert_eq!(nur, vec![Category::Psu, Category::Case]);
        let est = v.parts.iter().find(|p| p.origin == Origin::Estimated).unwrap();
        assert_eq!(est.category, Category::Mainboard);
        // 140 € Ersparnis und Faktor 1,35: beide Schwellen, also Super Deal
        assert!(v.is_deal && v.super_deal);
        // Fahrtkosten zählen zum Worst Case
        let v2 = evaluate(&e, Some(400.0), false, Some(60.0), &m, &DealSettings::default(), false);
        assert_eq!((v2.price_worst, v2.diff), (Some(460.0), Some(80.0)));
        // 80 € Ersparnis und Faktor 1,17: keine Schwelle, aber mit Mainboard und Netzteil möglich
        assert!(!v2.is_deal && !v2.super_deal && v2.possible_deal);
        assert!(v.warnings.iter().all(|w| !w.contains('(')));
        // Links zu den Suchen, auch ohne Treffer
        let gpu = v.parts.iter().find(|p| p.category == Category::Gpu).unwrap();
        assert!(gpu.ka_url.as_deref().unwrap().contains("/rtx-3070/k0c225"));
        assert!(gpu.ebay_url.as_deref().unwrap().contains("_nkw=rtx+3070"));
    }

    #[test]
    fn possible_deal_only_with_estimates() {
        let m = market(&[("intel:i5-8500", 40.0), ("ram:ddr4:16", 80.0), ("storage:ssd:500", 50.0), ("socket:lga1151v2", 90.0)]);
        let e = extract("Office PC", "Intel Core i5 der 8. Generation, 16GB RAM, 500GB SSD");
        let v = evaluate(&e, Some(60.0), false, None, &m, &DealSettings::default(), false);
        // CPU-Modell unbekannt -> Schätzung; Worst Case nur RAM + SSD
        assert_eq!(v.worst, 130.0);
        assert_eq!(v.possible, 260.0);
        assert!(!v.is_deal && v.possible_deal);
    }

    #[test]
    fn no_data_shows_links() {
        let m = market(&[]);
        let e = extract("PC", "RTX 3070");
        let v = evaluate(&e, Some(100.0), false, None, &m, &DealSettings::default(), false);
        let gpu = &v.parts[0];
        assert!(gpu.value.is_none() && gpu.ka_url.is_some() && gpu.ebay_url.is_some());
    }
}
