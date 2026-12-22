//! Teilewert berechnen und mit dem Angebotspreis vergleichen.

use crate::market::{self, Lookup, MarketService, Query};
use crate::model::{Category, Extraction};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Origin {
    /// in der Anzeige genannt
    Listed,
    /// nicht genannt, aber in einem Komplett-PC zwingend vorhanden – Schätzung aus Marktdaten
    Estimated,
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
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DealSettings {
    pub min_savings_eur: f64,
    pub min_ratio: f64,
    pub estimate_missing: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Valuation {
    pub parts: Vec<PartValue>,
    pub total_listed: f64,
    pub total_estimated: f64,
    pub total: f64,
    pub price: Option<f64>,
    pub negotiable: bool,
    pub diff: Option<f64>,
    pub ratio: Option<f64>,
    pub is_deal: bool,
    /// Teile ohne Marktdaten
    pub no_data: usize,
    /// noch nicht abgefragt (kommt in der nächsten Runde)
    pub pending: usize,
    pub missing: Vec<Category>,
    pub warnings: Vec<String>,
}

fn describe(entry: &market::Entry) -> String {
    let mut parts = Vec::new();
    if !entry.ka_used {
        parts.push("Kleinanzeigen: nicht abgefragt".to_string());
    } else {
    match &entry.ka {
        Some(s) => parts.push(format!("Kleinanzeigen: {:.0} € (n={}, {:.0}–{:.0} €)", s.median, s.n, s.low, s.high)),
        None => match &entry.ka_error {
            Some(e) => parts.push(format!("Kleinanzeigen: Fehler ({e})")),
            None => parts.push(format!("Kleinanzeigen: keine passenden Angebote ({} Treffer geprüft)", entry.ka_seen)),
        },
    }
    }
    if !entry.ebay_used {
        parts.push("eBay: nicht abgefragt".to_string());
        return parts.join(" · ");
    }
    match &entry.ebay {
        Some(s) => parts.push(format!("eBay verkauft: {:.0} € (n={}, {:.0}–{:.0} €)", s.median, s.n, s.low, s.high)),
        None => match &entry.ebay_error {
            Some(e) => parts.push(format!("eBay: Fehler ({e})")),
            None => parts.push(format!("eBay: keine passenden Verkäufe ({} Treffer geprüft)", entry.ebay_seen)),
        },
    }
    parts.join(" · ")
}

fn price_part(market: &MarketService, q: Option<Query>, allow_fetch: bool) -> (Option<f64>, String, String, Option<String>, Option<String>, bool) {
    let Some(q) = q else {
        return (None, "keine Daten – Modell zu ungenau angegeben".into(), String::new(), None, None, false);
    };
    let basis = market.settings.lock().unwrap().basis;
    match market.lookup(&q, allow_fetch) {
        Lookup::Pending => (None, "noch nicht abgefragt".into(), String::new(), q.note.clone(), Some(q.text), true),
        Lookup::Found(entry) => match market::choose(&entry, basis) {
            Some((v, src)) => (Some(v), src, describe(&entry), q.note.clone(), Some(q.text), false),
            None => (None, "keine Daten".into(), describe(&entry), q.note.clone(), Some(q.text), false),
        },
    }
}

pub fn evaluate(e: &Extraction, price: Option<f64>, negotiable: bool, market: &MarketService, deal: &DealSettings, allow_fetch: bool) -> Valuation {
    let mut v = Valuation { price, negotiable, ..Default::default() };
    for p in &e.parts {
        let (value, source, detail, note, query, pending) = price_part(market, market::query_for(p), allow_fetch);
        if pending {
            v.pending += 1;
        } else if value.is_none() {
            v.no_data += 1;
        }
        v.parts.push(PartValue { category: p.category, label: p.label.clone(), origin: Origin::Listed, value, source, detail, note, evidence: p.evidence.clone(), query });
    }
    if deal.estimate_missing {
        for (cat, label, q) in market::estimate_queries(e) {
            let (value, source, detail, note, query, pending) = price_part(market, Some(q), allow_fetch);
            if pending {
                v.pending += 1;
            }
            v.parts.push(PartValue { category: cat, label, origin: Origin::Estimated, value, source, detail, note, evidence: String::new(), query });
        }
    }
    v.total_listed = v.parts.iter().filter(|p| p.origin == Origin::Listed).filter_map(|p| p.value).sum::<f64>().round();
    v.total_estimated = v.parts.iter().filter(|p| p.origin == Origin::Estimated).filter_map(|p| p.value).sum::<f64>().round();
    v.total = v.total_listed + v.total_estimated + 0.0;
    v.total_estimated += 0.0;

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
        v.diff = Some((v.total - p).round());
        v.ratio = if p > 0.0 { Some(((v.total / p) * 100.0).round() / 100.0) } else { None };
    }
    let core_priced = v.parts.iter().any(|p| p.origin == Origin::Listed && matches!(p.category, Category::Cpu | Category::Gpu) && p.value.is_some());
    let blocked = f.wanted || f.trade || f.defect || f.integrated || f.multi;
    if let (Some(p), Some(diff)) = (price, v.diff) {
        if core_priced && !blocked {
            v.is_deal = diff >= deal.min_savings_eur && (p == 0.0 || v.ratio.unwrap_or(0.0) >= deal.min_ratio);
        }
    }
    v
}
