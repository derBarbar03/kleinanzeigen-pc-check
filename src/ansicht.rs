//! Ansicht der Tabellen: Reihenfolge der Spalten und Sortierung, gespeichert in `ansicht.json`.
//!
//! Getrennt von den Einstellungen, damit Umordnen und Sortieren nichts im Hintergrund neu bewerten lässt.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ansicht {
    /// Spalten der Anzeigenliste in Anzeigereihenfolge, als Spalten-Nummern
    pub anzeigen_spalten: Vec<usize>,
    /// Sortierung der Anzeigenliste per Spaltenkopf: Spalte und absteigend; `None` = Auswahl "Sortierung"
    pub anzeigen_sort: Option<(usize, bool)>,
    pub preise_spalten: Vec<usize>,
    pub preise_sort: Option<(usize, bool)>,
    /// Auswahl unter "Sortierung" in der Anzeigenliste, als Nummer (0 = Neueste)
    pub anzeigen_auswahl: usize,
}

impl Ansicht {
    pub fn laden(dir: &Path) -> Ansicht {
        std::fs::read_to_string(dir.join("ansicht.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn speichern(&self, dir: &Path) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            crate::store::write_atomic(&dir.join("ansicht.json"), s.as_bytes());
        }
    }
}

/// Gültige Reihenfolge von `n` Spalten: die gespeicherte, ohne unbekannte und doppelte Nummern, fehlende hinten
/// angehängt (etwa eine Spalte, die ein Update neu bringt).
pub fn reihenfolge(gespeichert: &[usize], n: usize) -> Vec<usize> {
    let mut v: Vec<usize> = Vec::with_capacity(n);
    for &s in gespeichert {
        if s < n && !v.contains(&s) {
            v.push(s);
        }
    }
    v.extend((0..n).filter(|s| !gespeichert.contains(s)));
    v
}

/// Spalte an Position `von` an Position `nach` verschieben
pub fn verschieben(v: &mut Vec<usize>, von: usize, nach: usize) {
    if von < v.len() && nach < v.len() && von != nach {
        let s = v.remove(von);
        v.insert(nach, s);
    }
}

/// Zielposition beim Ziehen eines Spaltenkopfs: die Spalte, über der der Zeiger steht. Links von allen die erste,
/// rechts von allen die letzte. `rechts` sind die rechten Kanten der Köpfe in Anzeigereihenfolge.
pub fn ziel_position(rechts: &[f32], x: f32) -> Option<usize> {
    if rechts.is_empty() {
        return None;
    }
    Some(rechts.iter().position(|r| x < *r).unwrap_or(rechts.len() - 1))
}

/// Klick auf einen Spaltenkopf: dieselbe Spalte dreht die Richtung, eine neue beginnt mit ihrer Standardrichtung
pub fn sort_klick(aktuell: Option<(usize, bool)>, spalte: usize, absteigend_zuerst: bool) -> (usize, bool) {
    match aktuell {
        Some((s, ab)) if s == spalte => (s, !ab),
        _ => (spalte, absteigend_zuerst),
    }
}

/// Vergleich zweier optionaler Zahlen; fehlende Werte immer ans Ende, egal in welcher Richtung
pub fn zahl_vergleich(a: Option<f64>, b: Option<f64>, absteigend: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    match (a, b) {
        (Some(x), Some(y)) => {
            if absteigend {
                y.total_cmp(&x)
            } else {
                x.total_cmp(&y)
            }
        }
        (Some(_), None) => Less,
        (None, Some(_)) => Greater,
        (None, None) => Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spalten_ordnen() {
        assert_eq!(reihenfolge(&[], 4), vec![0, 1, 2, 3]);
        assert_eq!(reihenfolge(&[1, 0, 3, 2], 4), vec![1, 0, 3, 2]);
        // Unbekannte und doppelte raus, fehlende hinten dran
        assert_eq!(reihenfolge(&[2, 9, 2, 0], 4), vec![2, 0, 1, 3]);
        let mut v = vec![0, 1, 2, 3, 4, 5];
        verschieben(&mut v, 1, 0);
        assert_eq!(v, vec![1, 0, 2, 3, 4, 5], "Preis ganz nach vorn");
        verschieben(&mut v, 0, 5);
        assert_eq!(v, vec![0, 2, 3, 4, 5, 1]);
        verschieben(&mut v, 7, 0);
        assert_eq!(v, vec![0, 2, 3, 4, 5, 1], "ungültig: nichts ändern");
    }

    #[test]
    fn ziel_beim_ziehen() {
        let rechts = [300.0, 385.0, 475.0];
        assert_eq!(ziel_position(&rechts, 10.0), Some(0));
        assert_eq!(ziel_position(&rechts, 350.0), Some(1));
        assert_eq!(ziel_position(&rechts, 900.0), Some(2));
        assert_eq!(ziel_position(&[], 10.0), None);
    }

    #[test]
    fn sortieren_per_klick() {
        assert_eq!(sort_klick(None, 2, true), (2, true));
        assert_eq!(sort_klick(Some((2, true)), 2, true), (2, false));
        assert_eq!(sort_klick(Some((2, false)), 0, false), (0, false));
        let mut v = vec![Some(3.0), None, Some(1.0), Some(2.0)];
        v.sort_by(|a, b| zahl_vergleich(*a, *b, true));
        assert_eq!(v, vec![Some(3.0), Some(2.0), Some(1.0), None]);
        v.sort_by(|a, b| zahl_vergleich(*a, *b, false));
        assert_eq!(v, vec![Some(1.0), Some(2.0), Some(3.0), None], "fehlende Werte bleiben hinten");
    }

    #[test]
    fn speichern_und_laden() {
        let dir = std::env::temp_dir().join(format!("pc-check-ansicht-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = Ansicht {
            anzeigen_spalten: vec![1, 0, 2, 3, 4, 5],
            anzeigen_sort: Some((1, false)),
            preise_spalten: vec![2, 0, 1],
            preise_sort: Some((2, true)),
            anzeigen_auswahl: 4,
        };
        a.speichern(&dir);
        assert_eq!(Ansicht::laden(&dir), a);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
