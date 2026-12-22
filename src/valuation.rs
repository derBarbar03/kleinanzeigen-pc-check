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
pub const VALUATION_VERSION: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Origin {
    /// in der Anzeige genau genannt – zählt zum Worst Case
    Listed,
    /// Schätzung für ein mögliches Teil – zählt nur zum möglichen Wert
    Estimated,
    /// erkannt, aber bewusst nicht eingerechnet (Netzteil, Gehäuse, HDD)
    Excluded,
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
    /// Netzteil, Gehäuse und HDDs nicht einrechnen
    pub exclude_psu_case_hdd: bool,
}

impl Default for DealSettings {
    fn default() -> Self {
        DealSettings { min_savings_eur: 100.0, min_ratio: 1.25, estimate_missing: true, exclude_psu_case_hdd: true }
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
    /// Worst Case minus Preis
    pub diff: Option<f64>,
    /// Möglicher Wert minus Preis
    pub diff_possible: Option<f64>,
    /// Worst Case / Preis
    pub ratio: Option<f64>,
    /// Deal schon im Worst Case
    pub is_deal: bool,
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
}

fn describe(entry: &market::Entry) -> String {
    let mut parts = Vec::new();
    if entry.ka_used {
        parts.push(match (&entry.ka, &entry.ka_error) {
            (Some(s), _) => format!("Kleinanzeigen: {:.0} € (n={}, {:.0}–{:.0} €)", s.median, s.n, s.low, s.high),
            (None, Some(e)) => format!("Kleinanzeigen: Fehler ({e})"),
            (None, None) => format!("Kleinanzeigen: keine passenden Angebote ({} Treffer geprüft)", entry.ka_seen),
        });
    } else {
        parts.push("Kleinanzeigen: nicht abgefragt".into());
    }
    if entry.ebay_used {
        parts.push(match (&entry.ebay, &entry.ebay_error) {
            (Some(s), _) => format!("eBay verkauft: {:.0} € (n={}, {:.0}–{:.0} €)", s.median, s.n, s.low, s.high),
            (None, Some(e)) => format!("eBay: Fehler ({e})"),
            (None, None) => format!("eBay: keine passenden Verkäufe ({} Treffer geprüft)", entry.ebay_seen),
        });
    } else {
        parts.push("eBay: nicht abgefragt".into());
    }
    parts.join(" · ")
}

/// Einordnung eines erkannten Teils.
fn classify(p: &Part, deal: &DealSettings) -> (Origin, Option<String>) {
    if deal.exclude_psu_case_hdd {
        match p.category {
            Category::Psu => return (Origin::Excluded, Some("Netzteile werden nicht eingerechnet".into())),
            Category::Case => return (Origin::Excluded, Some("Gehäuse werden nicht eingerechnet".into())),
            Category::Storage if p.attrs.storage_kind == Some(StorageKind::Hdd) => {
                return (Origin::Excluded, Some("HDDs werden nicht eingerechnet".into()))
            }
            _ => {}
        }
    }
    if p.attrs.partial {
        return (Origin::Estimated, Some("Modell nicht genau angegeben – Schätzung".into()));
    }
    if p.category == Category::Storage && p.attrs.guessed {
        return (Origin::Estimated, Some("Speichertyp nicht angegeben (könnte auch eine HDD sein) – Schätzung".into()));
    }
    (Origin::Listed, None)
}

fn priced(market: &MarketService, category: Category, label: String, origin: Origin, reason: Option<String>, evidence: String, q: Option<Query>, allow_fetch: bool) -> (PartValue, bool) {
    let mut pv = PartValue { category, label, origin, value: None, source: String::new(), detail: String::new(), note: reason, evidence, query: None, ka_url: None, ebay_url: None, stale: false };
    let Some(q) = q else {
        pv.source = "keine Daten – Modell zu ungenau angegeben".into();
        return (pv, false);
    };
    let settings = market.settings.lock().unwrap().clone();
    if settings.use_kleinanzeigen {
        pv.ka_url = Some(kleinanzeigen::market_search_url(&q.text));
    }
    if settings.use_ebay {
        pv.ebay_url = Some(ebay::sold_url(&q.text));
    }
    pv.query = Some(q.text.clone());
    // Der Hinweis der Suchanfrage ist genauer ("geschätzt über typisches Modell i5-8500"), außer beim Speichertyp
    if q.note.is_some() && category != Category::Storage {
        pv.note = q.note.clone();
    }
    match market.lookup(&q, allow_fetch) {
        Lookup::Pending => {
            pv.source = "Preis wird noch abgefragt (Warteschlange)".into();
            (pv, true)
        }
        Lookup::Found(entry) => {
            pv.detail = describe(&entry);
            pv.stale = entry.stale;
            if entry.stale {
                let days = ((chrono::Utc::now().timestamp() - entry.fetched) as f64 / 86400.0).round();
                pv.detail = format!("{} · Stand vor {days:.0} Tagen, wird aufgefrischt", pv.detail);
            }
            match market::choose(&entry, settings.basis) {
                Some((v, src)) => {
                    pv.value = Some(v);
                    pv.source = src;
                }
                None => pv.source = "keine Daten".into(),
            }
            (pv, false)
        }
    }
}

pub fn evaluate(e: &Extraction, price: Option<f64>, negotiable: bool, market: &MarketService, deal: &DealSettings, allow_fetch: bool) -> Valuation {
    let mut v = Valuation { version: VALUATION_VERSION, price, negotiable, ..Default::default() };
    for p in &e.parts {
        let (origin, reason) = classify(p, deal);
        if origin == Origin::Excluded {
            v.parts.push(PartValue {
                category: p.category,
                label: p.label.clone(),
                origin,
                value: None,
                source: "nicht eingerechnet".into(),
                detail: String::new(),
                note: reason,
                evidence: p.evidence.clone(),
                query: None,
                ka_url: None,
                ebay_url: None,
                stale: false,
            });
            continue;
        }
        let (pv, pending) = priced(market, p.category, p.label.clone(), origin, reason, p.evidence.clone(), market::query_for(p), allow_fetch);
        if pending {
            v.pending += 1;
        } else if pv.value.is_none() {
            v.no_data += 1;
        }
        if pv.stale {
            v.stale += 1;
        }
        v.parts.push(pv);
    }
    if deal.estimate_missing {
        for (cat, label, q) in market::estimate_queries(e, !deal.exclude_psu_case_hdd) {
            let (pv, pending) = priced(market, cat, label, Origin::Estimated, Some("Nicht in der Anzeige genannt".into()), String::new(), Some(q), allow_fetch);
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
    v.possible = v.worst + sum(Origin::Estimated);

    let f = &e.flags;
    if f.wanted {
        v.warnings.push("Gesuch – keine Verkaufsanzeige".into());
    }
    if f.trade {
        v.warnings.push("Tauschangebot".into());
    }
    if f.defect {
        v.warnings.push(format!("Möglicherweise defekt: {}", f.defect_hint.clone().unwrap_or_default()));
    } else if let Some(h) = &f.defect_hint {
        v.warnings.push(format!("Hinweis prüfen: {h}"));
    }
    if f.integrated {
        v.warnings.push(format!("{} – Teilewert nur bedingt aussagekräftig", f.integrated_reason.clone().unwrap_or_else(|| "Komplettgerät".into())));
    }
    if f.multi {
        v.warnings.push("Mehrere Geräte in einer Anzeige".into());
    }
    if !f.absent.is_empty() {
        v.warnings.push(format!("Laut Anzeige nicht enthalten: {}", f.absent.iter().map(|c| c.name()).collect::<Vec<_>>().join(", ")));
    }
    if f.complete_pc && !f.integrated {
        for c in [Category::Cpu, Category::Gpu, Category::Ram, Category::Storage] {
            if e.has(c) || f.absent.contains(&c) || (c == Category::Gpu && (f.igpu || e.first(Category::Cpu).map(|p| p.label.ends_with('G')).unwrap_or(false))) {
                continue;
            }
            v.missing.push(c);
        }
        if !v.missing.is_empty() {
            v.warnings.push(format!("Nicht angegeben: {}", v.missing.iter().map(|c| c.name()).collect::<Vec<_>>().join(", ")));
        }
    }
    if e.parts.is_empty() {
        v.warnings.push("Keine Komponenten erkannt – Beschreibung ohne technische Angaben".into());
    }
    if !f.extras.is_empty() {
        v.warnings.push(format!("Extras (nicht bewertet): {}", f.extras.join(", ")));
    }
    if let Some(p) = price {
        v.diff = Some((v.worst - p).round() + 0.0);
        v.diff_possible = Some((v.possible - p).round() + 0.0);
        v.ratio = if p > 0.0 { Some(((v.worst / p) * 100.0).round() / 100.0) } else { None };
    }
    let core_priced = v.parts.iter().any(|p| matches!(p.origin, Origin::Listed | Origin::Estimated) && matches!(p.category, Category::Cpu | Category::Gpu) && p.value.is_some());
    let core_listed = v.parts.iter().any(|p| p.origin == Origin::Listed && matches!(p.category, Category::Cpu | Category::Gpu) && p.value.is_some());
    let blocked = f.wanted || f.trade || f.defect || f.integrated || f.multi;
    let meets = |total: f64, p: f64| total - p >= deal.min_savings_eur && (p == 0.0 || total / p >= deal.min_ratio);
    if let (Some(p), false) = (price, blocked) {
        v.is_deal = core_listed && meets(v.worst, p);
        v.possible_deal = !v.is_deal && core_priced && v.possible > v.worst && meets(v.possible, p);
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
        let v = evaluate(&e, Some(400.0), false, &m, &DealSettings::default(), false);
        // Netzteil, Gehäuse, HDD nicht eingerechnet; Mainboard nur geschätzt
        assert_eq!(v.worst, 540.0);
        assert_eq!(v.possible, 610.0);
        let excluded: Vec<Category> = v.parts.iter().filter(|p| p.origin == Origin::Excluded).map(|p| p.category).collect();
        assert_eq!(excluded, vec![Category::Storage, Category::Psu, Category::Case]);
        let est = v.parts.iter().find(|p| p.origin == Origin::Estimated).unwrap();
        assert_eq!(est.category, Category::Mainboard);
        assert!(v.is_deal);
        // Links zu den Suchen, auch ohne Treffer
        let gpu = v.parts.iter().find(|p| p.category == Category::Gpu).unwrap();
        assert!(gpu.ka_url.as_deref().unwrap().contains("/rtx-3070/k0c225"));
        assert!(gpu.ebay_url.as_deref().unwrap().contains("_nkw=rtx+3070"));
    }

    #[test]
    fn possible_deal_only_with_estimates() {
        let m = market(&[("intel:i5-8500", 40.0), ("ram:ddr4:16", 80.0), ("storage:ssd:500", 50.0), ("socket:lga1151v2", 90.0)]);
        let e = extract("Office PC", "Intel Core i5 der 8. Generation, 16GB RAM, 500GB SSD");
        let v = evaluate(&e, Some(60.0), false, &m, &DealSettings::default(), false);
        // CPU-Modell unbekannt -> Schätzung; Worst Case nur RAM + SSD
        assert_eq!(v.worst, 130.0);
        assert_eq!(v.possible, 260.0);
        assert!(!v.is_deal && v.possible_deal);
    }

    #[test]
    fn no_data_shows_links() {
        let m = market(&[]);
        let e = extract("PC", "RTX 3070");
        let v = evaluate(&e, Some(100.0), false, &m, &DealSettings::default(), false);
        let gpu = &v.parts[0];
        assert!(gpu.value.is_none() && gpu.ka_url.is_some() && gpu.ebay_url.is_some());
    }
}
