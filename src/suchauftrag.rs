//! Suchaufträge: gezielt nach Teilen suchen, etwa "RTX 3080" bis 500 €. Passt eine neue Anzeige, kommt eine Meldung.

use crate::store::AdRecord;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suchauftrag {
    /// Alle Wörter müssen in Titel oder Beschreibung stehen, Groß- und Kleinschreibung egal
    pub begriff: String,
    /// Höchstpreis der Anzeige, 0 heißt egal
    pub max_preis: f64,
    /// Zusätzlich bundesweit suchen, nur Anzeigen mit Versand
    pub bundesweit: bool,
}

impl Suchauftrag {
    pub fn passt(&self, rec: &AdRecord) -> bool {
        let woerter: Vec<String> = self.begriff.split_whitespace().map(str::to_lowercase).collect();
        if woerter.is_empty() {
            return false;
        }
        let text = format!("{} {}", rec.title, rec.description).to_lowercase();
        woerter.iter().all(|w| text.contains(w.as_str())) && (self.max_preis <= 0.0 || rec.price.is_some_and(|p| p <= self.max_preis))
    }

    /// Kurz für Meldungen: "RTX 3080 bis 500 €"
    pub fn text(&self) -> String {
        if self.max_preis > 0.0 { format!("{} bis {:.0} €", self.begriff.trim(), self.max_preis) } else { self.begriff.trim().to_string() }
    }
}

/// Suchauftrag aus dem wichtigsten Teil einer Anzeige: Grafikkarte vor CPU vor Mainboard vor RAM vor Speicher,
/// Höchstpreis 75 % des Marktwerts, glatt gerundet, bundesweit mit Versand. `None` ohne passendes Teil mit Wert.
pub fn aus_anzeige(rec: &AdRecord) -> Option<Suchauftrag> {
    use crate::model::Category::*;
    let p = [Gpu, Cpu, Mainboard, Ram, Storage]
        .iter()
        .find_map(|c| rec.valuation.parts.iter().find(|p| p.category == *c && p.value.is_some() && p.origin == crate::valuation::Origin::Listed))?;
    let wert = p.value?;
    Some(Suchauftrag { begriff: p.label.clone(), max_preis: crate::bestand::glatter_preis(wert * 0.75), bundesweit: true })
}

/// Erster passender Suchauftrag
pub fn treffer<'a>(auftraege: &'a [Suchauftrag], rec: &AdRecord) -> Option<&'a Suchauftrag> {
    auftraege.iter().find(|s| s.passt(rec))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn woerter_und_preis() {
        let rec = AdRecord { title: "Gaming PC mit RTX 3080".into(), description: "Ryzen 7 5800X, 32 GB".into(), price: Some(650.0), ..Default::default() };
        let s = |b: &str, p: f64| Suchauftrag { begriff: b.into(), max_preis: p, bundesweit: false };
        assert!(s("rtx 3080", 0.0).passt(&rec));
        assert!(s("3080 5800x", 700.0).passt(&rec), "Wörter aus Titel und Beschreibung, Reihenfolge egal");
        assert!(!s("rtx 3080", 600.0).passt(&rec), "zu teuer");
        assert!(!s("rtx 3090", 0.0).passt(&rec));
        assert!(!s("  ", 0.0).passt(&rec), "leerer Begriff passt nie");
        let ohne_preis = AdRecord { price: None, ..rec.clone() };
        assert!(!s("rtx", 500.0).passt(&ohne_preis), "mit Höchstpreis nur Anzeigen mit Preis");
        let auftraege = [s("rtx 3090", 0.0), s("3080", 0.0)];
        assert_eq!(treffer(&auftraege, &rec).map(|a| a.begriff.as_str()), Some("3080"));
        assert_eq!(s("RTX 3080 ", 500.0).text(), "RTX 3080 bis 500 €");
        // Aus einer Anzeige: das wichtigste Teil mit Wert
        let mut a = AdRecord::default();
        let pv = |c: crate::model::Category, label: &str, v: f64| crate::valuation::PartValue {
            category: c,
            label: label.into(),
            origin: crate::valuation::Origin::Listed,
            value: Some(v),
            source: String::new(),
            detail: String::new(),
            note: None,
            evidence: String::new(),
            query: None,
            ka_url: None,
            ebay_url: None,
            gh_url: None,
            stale: false,
        };
        a.valuation.parts = vec![pv(crate::model::Category::Ram, "16 GB DDR4", 40.0), pv(crate::model::Category::Gpu, "NVIDIA GeForce RTX 3080", 400.0)];
        assert_eq!(aus_anzeige(&a), Some(Suchauftrag { begriff: "NVIDIA GeForce RTX 3080".into(), max_preis: 300.0, bundesweit: true }));
        assert_eq!(aus_anzeige(&AdRecord::default()), None);
    }
}
