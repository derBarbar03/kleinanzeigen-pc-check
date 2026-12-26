//! Bestand für den Wiederverkauf: gekaufte PCs und ihre Teile, vom Lager bis zum Verkauf.
//! Gespeichert als `bestand.json` im Datenordner.

use crate::model::Category;
use crate::store::AdRecord;
use crate::valuation::{Origin, Valuation};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    /// Liegt da, noch nicht inseriert
    #[default]
    Lager,
    /// Inseriert, wartet auf einen Käufer
    Inseriert,
    Verkauft,
    /// Selbst behalten, zählt mit dem Schätzwert als Gegenwert
    Behalten,
}

impl Status {
    pub const ALLE: [Status; 4] = [Status::Lager, Status::Inseriert, Status::Verkauft, Status::Behalten];

    pub fn name(self) -> &'static str {
        match self {
            Status::Lager => "Im Lager",
            Status::Inseriert => "Inseriert",
            Status::Verkauft => "Verkauft",
            Status::Behalten => "Behalten",
        }
    }

    /// Noch zu verkaufen
    pub fn offen(self) -> bool {
        matches!(self, Status::Lager | Status::Inseriert)
    }
}

/// Wo ein Teil verkauft wurde. Die Meldegrenze an das Finanzamt gilt je Plattform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kanal {
    #[default]
    Kleinanzeigen,
    Ebay,
    Andere,
}

impl Kanal {
    pub const ALLE: [Kanal; 3] = [Kanal::Kleinanzeigen, Kanal::Ebay, Kanal::Andere];

    pub fn name(self) -> &'static str {
        match self {
            Kanal::Kleinanzeigen => "Kleinanzeigen",
            Kanal::Ebay => "eBay",
            Kanal::Andere => "Anderswo",
        }
    }

    /// Kurz für enge Spalten
    pub fn kurz(self) -> &'static str {
        match self {
            Kanal::Kleinanzeigen => "KA",
            Kanal::Ebay => "eBay",
            Kanal::Andere => "sonst",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Teil {
    pub id: u64,
    pub kategorie: Option<Category>,
    pub name: String,
    /// Marktwert beim Kauf, aus den Preisen der Anzeige
    pub schaetzung: Option<f64>,
    pub status: Status,
    /// Preis im eigenen Inserat
    pub angebot: Option<f64>,
    /// Tatsächlich bekommen
    pub erloes: Option<f64>,
    /// Kosten beim Verkauf: Versand, Verpackung, Gebühren
    pub kosten: f64,
    /// Unix-Zeit des Verkaufs
    pub verkauft_am: Option<i64>,
    /// Suche nach verkauften Angeboten auf eBay, zum Prüfen des Preises vor dem Inserieren
    pub link: Option<String>,
    /// Unix-Zeit, seit der das Teil inseriert ist
    pub inseriert_am: Option<i64>,
    /// Woher der Marktwert kommt, etwa "eBay verkauft (n=14)"
    pub quelle: String,
    /// Suche auf Kleinanzeigen: was die Konkurrenz gerade verlangt
    pub ka_link: Option<String>,
    /// Zustand fürs Inserat, etwa "mit OVP und Rechnung"
    pub zustand: String,
    /// Verkauft über
    pub kanal: Kanal,
    /// Marktwert zum Zeitpunkt des Kaufs, zum Vergleich mit dem heutigen
    pub wert_kauf: Option<f64>,
    /// Verkauft, aber noch nicht versendet oder abgeholt
    pub uebergabe_offen: bool,
    /// Einzelheiten zum Marktwert, etwa "Kleinanzeigen 110 € · 11 Angebote · 85–150 €"
    pub marktdetail: String,
}

/// Ab so vielen Tagen im Inserat lohnt es sich, den Preis zu senken
pub const LANGE_INSERIERT_TAGE: i64 = 21;
/// Ab so vielen Tagen im Lager ohne Inserat ist es Zeit zu inserieren
pub const LANGE_IM_LAGER_TAGE: i64 = 14;

impl Teil {
    /// Status setzen und dazu passend vorbelegen: Inseriert merkt sich das Datum und schlägt einen
    /// glatten Preis vor, Verkauft das Verkaufsdatum, den Erlös und die Kosten je Teil.
    pub fn status_setzen(&mut self, neu: Status, jetzt: i64, kosten_je_teil: f64) {
        if neu == self.status {
            return;
        }
        self.status = neu;
        match neu {
            Status::Inseriert => {
                self.inseriert_am.get_or_insert(jetzt);
                if self.angebot.is_none() {
                    self.angebot = self.schaetzung.map(glatter_preis);
                }
                self.verkauft_am = None;
            }
            Status::Verkauft => {
                self.uebergabe_offen = true;
                self.verkauft_am.get_or_insert(jetzt);
                if self.erloes.is_none() {
                    self.erloes = self.angebot.or(self.schaetzung.map(glatter_preis));
                }
                if self.kosten == 0.0 {
                    self.kosten = kosten_je_teil;
                }
            }
            Status::Lager | Status::Behalten => {
                self.verkauft_am = None;
                self.inseriert_am = None;
            }
        }
        if neu != Status::Verkauft {
            self.uebergabe_offen = false;
        }
    }

    /// Angebot aus dem Marktwert setzen: 0,9 für einen schnellen Verkauf, 1,1 mit Luft zum Verhandeln. Glatt gerundet.
    pub fn angebot_vom_markt(&mut self, faktor: f64) {
        if let Some(w) = self.schaetzung.filter(|w| *w > 0.0) {
            self.angebot = Some(glatter_preis(w * faktor));
        }
    }

    /// Angebot um 10 % senken, glatt gerundet. Ohne Angebot vom Marktwert aus.
    pub fn preis_senken(&mut self) {
        if let Some(basis) = self.angebot.or(self.schaetzung) {
            let neu = glatter_preis(basis * 0.9);
            // Bei kleinen Preisen rundet glatter_preis manchmal wieder hoch: dann einen Schritt tiefer
            self.angebot = Some(if neu >= basis { (basis - 1.0).max(1.0) } else { neu });
        }
    }

    /// Neuen Marktwert setzen. Der erste bekannte Wert bleibt als Wert beim Kauf stehen.
    pub fn marktwert_setzen(&mut self, wert: f64) {
        self.wert_kauf.get_or_insert(wert);
        self.schaetzung = Some(wert);
    }

    /// Veränderung des Marktwerts seit dem Kauf in Prozent, nur wenn er sich spürbar bewegt hat
    pub fn trend(&self) -> Option<f64> {
        let (alt, neu) = (self.wert_kauf.filter(|w| *w > 0.0)?, self.schaetzung?);
        let p = (neu / alt - 1.0) * 100.0;
        (p.abs() >= 1.0).then_some(p)
    }

    /// Angebot liegt mehr als 15 % über dem Marktwert: Preis vermutlich zu hoch
    pub fn ueber_markt(&self) -> Option<f64> {
        let (a, w) = (self.angebot?, self.schaetzung.filter(|w| *w > 0.0)?);
        (self.status.offen() && a > w * 1.15).then(|| (a / w - 1.0) * 100.0)
    }

    /// Tage seit dem Kauf, solange das Teil im Lager liegt
    pub fn tage_im_lager(&self, kaufdatum: i64, jetzt: i64) -> Option<i64> {
        (self.status == Status::Lager).then(|| (jetzt - kaufdatum).max(0) / 86_400)
    }

    /// Tage im Inserat, nur solange es inseriert ist
    pub fn tage_inseriert(&self, jetzt: i64) -> Option<i64> {
        (self.status == Status::Inseriert).then_some(())?;
        self.inseriert_am.map(|t| ((jetzt - t).max(0)) / 86_400)
    }
}

/// Reihenfolge der Käufe auf der Bestandsseite
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KaufSort {
    #[default]
    Neueste,
    AeltesteOffen,
    Erwartet,
}

impl KaufSort {
    pub const ALLE: [KaufSort; 3] = [KaufSort::Neueste, KaufSort::AeltesteOffen, KaufSort::Erwartet];

    pub fn name(self) -> &'static str {
        match self {
            KaufSort::Neueste => "Neueste zuerst",
            KaufSort::AeltesteOffen => "Älteste offene zuerst",
            KaufSort::Erwartet => "Höchster erwarteter Gewinn",
        }
    }

    /// Indizes der Käufe in dieser Reihenfolge
    pub fn reihenfolge(self, kaeufe: &[Kauf]) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..kaeufe.len()).collect();
        match self {
            KaufSort::Neueste => idx.sort_by_key(|&i| std::cmp::Reverse((kaeufe[i].datum, i))),
            // Abgeschlossene ans Ende, sonst ältester Kauf zuerst
            KaufSort::AeltesteOffen => idx.sort_by_key(|&i| (kaeufe[i].fertig(), kaeufe[i].datum, i)),
            KaufSort::Erwartet => idx.sort_by(|&a, &b| kaeufe[b].erwartet().total_cmp(&kaeufe[a].erwartet())),
        }
        idx
    }
}

/// Welche Teile die Bestandsseite zeigt
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ansicht {
    #[default]
    Offen,
    Lager,
    Inseriert,
    LangeInseriert,
    Verkauft,
    Alle,
}

impl Ansicht {
    pub const ALLE: [Ansicht; 6] = [Ansicht::Offen, Ansicht::Lager, Ansicht::Inseriert, Ansicht::LangeInseriert, Ansicht::Verkauft, Ansicht::Alle];

    pub fn name(self) -> &'static str {
        match self {
            Ansicht::Offen => "Offene Teile",
            Ansicht::Lager => "Nur im Lager",
            Ansicht::Inseriert => "Nur inseriert",
            Ansicht::LangeInseriert => "Lange inseriert",
            Ansicht::Verkauft => "Verkauft",
            Ansicht::Alle => "Alles",
        }
    }

    pub fn zeigt(self, t: &Teil, jetzt: i64) -> bool {
        match self {
            // Verkauft, aber noch nicht versendet oder abgeholt, ist auch noch offen
            Ansicht::Offen => t.status.offen() || (t.status == Status::Verkauft && t.uebergabe_offen),
            Ansicht::Lager => t.status == Status::Lager,
            Ansicht::Inseriert => t.status == Status::Inseriert,
            Ansicht::LangeInseriert => t.tage_inseriert(jetzt).is_some_and(|d| d >= LANGE_INSERIERT_TAGE),
            Ansicht::Verkauft => t.status == Status::Verkauft,
            Ansicht::Alle => true,
        }
    }

    /// Ein Kauf erscheint, wenn eines seiner Teile passt. Käufe ohne Teile nur bei Offen und Alles, sonst fänden neue nie hinein.
    pub fn zeigt_kauf(self, k: &Kauf, jetzt: i64) -> bool {
        if k.teile.is_empty() {
            return matches!(self, Ansicht::Offen | Ansicht::Alle);
        }
        k.teile.iter().any(|t| self.zeigt(t, jetzt))
    }
}

/// Marktwerte eines Kaufs aus der Anzeige auffrischen: Die Preise kommen oft erst nach dem Kauf.
/// Zuordnung über Kategorie und Name. Gibt die Zahl der geänderten Teile zurück.
pub fn marktwerte_uebernehmen(kauf: &mut Kauf, a: &AdRecord) -> usize {
    let mut n = 0;
    for t in kauf.teile.iter_mut() {
        let name = t.name.replace(" (nicht genau genannt)", "");
        let treffer = a.valuation.parts.iter().find(|p| Some(p.category) == t.kategorie && p.label == name);
        if let (Some(p), Some(wert)) = (treffer, treffer.and_then(|p| p.value)) {
            t.quelle = p.source.clone();
            t.marktdetail = p.detail.clone();
            if t.schaetzung != Some(wert) {
                t.marktwert_setzen(wert);
                n += 1;
            }
        }
    }
    n
}

impl Teil {
    /// Was der Verkauf nach Kosten gebracht hat
    pub fn netto(&self) -> f64 {
        if self.status == Status::Verkauft {
            self.erloes.unwrap_or(0.0) - self.kosten
        } else {
            0.0
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kauf {
    pub id: u64,
    pub titel: String,
    pub url: String,
    /// ID der Anzeige in PC-Check, leer bei Hand eingetragenen Käufen
    pub anzeige_id: String,
    /// Unix-Zeit des Kaufs
    pub datum: i64,
    pub preis: f64,
    /// Fahrtkosten zum Abholen
    pub fahrt: f64,
    pub notiz: String,
    pub teile: Vec<Teil>,
}

impl Kauf {
    pub fn kosten(&self) -> f64 {
        self.preis + self.fahrt
    }

    /// Erlös aller verkauften Teile nach ihren Kosten
    pub fn erloes(&self) -> f64 {
        self.teile.iter().map(Teil::netto).sum()
    }

    /// Schätzwert der Teile, die noch verkauft werden sollen
    pub fn restwert(&self) -> f64 {
        self.teile.iter().filter(|t| t.status.offen()).filter_map(|t| t.angebot.or(t.schaetzung)).sum()
    }

    /// Schätzwert der behaltenen Teile
    pub fn behalten(&self) -> f64 {
        self.teile.iter().filter(|t| t.status == Status::Behalten).filter_map(|t| t.schaetzung).sum()
    }

    /// Schon verdient: Erlös und behaltene Teile minus Kaufpreis und Fahrt
    pub fn gewinn(&self) -> f64 {
        self.erloes() + self.behalten() - self.kosten()
    }

    /// Erwartet, wenn der Rest zum Angebot oder Schätzwert weggeht
    pub fn erwartet(&self) -> f64 {
        self.gewinn() + self.restwert()
    }

    /// Gewinn bisher im Verhältnis zu Kaufpreis und Fahrt, in Prozent
    pub fn rendite(&self) -> Option<f64> {
        (self.kosten() > 0.0).then(|| self.gewinn() / self.kosten() * 100.0)
    }

    /// Offene CPU, Mainboard und RAM: zusammen als Aufrüstkit verkaufbar
    pub fn aufruestkit(&self) -> Vec<&Teil> {
        let offen = |c: Category| self.teile.iter().find(|t| t.status.offen() && t.kategorie == Some(c));
        match (offen(Category::Cpu), offen(Category::Mainboard)) {
            (Some(cpu), Some(board)) => [Some(cpu), Some(board), offen(Category::Ram)].into_iter().flatten().collect(),
            _ => Vec::new(),
        }
    }

    pub fn fertig(&self) -> bool {
        !self.teile.is_empty() && self.teile.iter().all(|t| !t.status.offen())
    }
}

/// Zahlen über den ganzen Bestand
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summe {
    pub investiert: f64,
    pub erloes: f64,
    pub gewinn: f64,
    pub restwert: f64,
    /// Kaufpreis und Fahrt, die noch nicht durch Verkäufe zurück sind
    pub gebunden: f64,
    pub verkauft: usize,
    pub offen: usize,
    /// Durchschnittliche Tage vom Kauf bis zum Verkauf eines Teils
    pub tage_bis_verkauf: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bestand {
    pub kaeufe: Vec<Kauf>,
    pub naechste_id: u64,
}

impl Bestand {
    fn pfad(dir: &Path) -> std::path::PathBuf {
        dir.join("bestand.json")
    }

    pub fn laden(dir: &Path) -> Bestand {
        std::fs::read_to_string(Self::pfad(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    /// Erst in eine Hilfsdatei, dann umbenennen: Ein Absturz beim Schreiben zerstört den Bestand nicht.
    /// Vor dem ersten Speichern eines Tages wandert der alte Stand nach `sicherung/`.
    pub fn speichern(&self, dir: &Path) -> std::io::Result<()> {
        sichern(dir, &chrono::Local::now().format("%Y-%m-%d").to_string());
        let tmp = dir.join("bestand.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, Self::pfad(dir))
    }

    pub fn neue_id(&mut self) -> u64 {
        self.naechste_id += 1;
        self.naechste_id
    }

    /// Ist diese Anzeige schon im Bestand?
    pub fn hat_anzeige(&self, anzeige_id: &str) -> bool {
        !anzeige_id.is_empty() && self.kaeufe.iter().any(|k| k.anzeige_id == anzeige_id)
    }

    /// Kauf eines einzelnen Teils von Hand, etwa aus der Seite Teilepreise: Name, Kategorie, Kaufpreis und Marktwert.
    #[allow(clippy::too_many_arguments)]
    pub fn teil_kaufen(
        &mut self,
        name: &str,
        kategorie: Option<Category>,
        preis: f64,
        marktwert: Option<f64>,
        quelle: &str,
        link: Option<String>,
        ka_link: Option<String>,
        jetzt: i64,
    ) -> u64 {
        let teil = Teil {
            id: self.neue_id(),
            kategorie,
            name: name.to_string(),
            schaetzung: marktwert,
            wert_kauf: marktwert,
            quelle: quelle.to_string(),
            link,
            ka_link,
            ..Default::default()
        };
        let id = self.neue_id();
        self.kaeufe.push(Kauf { id, titel: name.to_string(), datum: jetzt, preis, teile: vec![teil], ..Default::default() });
        id
    }

    /// Kauf aus einer Anzeige: Preis, Fahrtkosten und alle erkannten Teile mit ihrem Marktwert.
    /// Geschätzte Teile (nicht genau genannt) kommen mit, der Name sagt es dazu.
    pub fn aus_anzeige(&mut self, a: &AdRecord, jetzt: i64) -> u64 {
        let mut teile = Vec::new();
        for p in &a.valuation.parts {
            let name = match p.origin {
                Origin::Estimated => format!("{} (nicht genau genannt)", p.label),
                _ => p.label.clone(),
            };
            teile.push(Teil {
                id: self.neue_id(),
                kategorie: Some(p.category),
                name,
                schaetzung: p.value,
                wert_kauf: p.value,
                link: p.ebay_url.clone(),
                ka_link: p.ka_url.clone(),
                quelle: p.source.clone(),
                marktdetail: p.detail.clone(),
                ..Default::default()
            });
        }
        // Einzelteil mit OVP, Rechnung oder Restgarantie: gleich als Zustand fürs spätere Inserat
        if teile.len() == 1 {
            // Zustand laut Verkäufer, dazu OVP, Rechnung, Restgarantie
            let mut angaben = Vec::new();
            if !a.zustand.is_empty() && a.zustand != "defekt" {
                angaben.push(a.zustand.clone());
            }
            let extras = zustand_aus_extras(&a.extraction.flags.extras);
            if !extras.is_empty() {
                angaben.push(extras);
            }
            teile[0].zustand = angaben.join(", ");
        }
        let id = self.neue_id();
        self.kaeufe.push(Kauf {
            id,
            titel: a.title.clone(),
            url: a.url.clone(),
            anzeige_id: a.id.clone(),
            datum: jetzt,
            preis: a.price.unwrap_or(0.0),
            fahrt: a.valuation.travel_cost.unwrap_or(0.0),
            notiz: a.note.clone(),
            teile,
        });
        id
    }

    /// Für die Seitenleiste: Teile im Lager, inseriert, davon lange inseriert, und verkauft, aber noch nicht übergeben
    pub fn lage(&self, jetzt: i64) -> (usize, usize, usize, usize) {
        let teile = || self.kaeufe.iter().flat_map(|k| k.teile.iter());
        (
            teile().filter(|t| t.status == Status::Lager).count(),
            teile().filter(|t| t.status == Status::Inseriert).count(),
            teile().filter(|t| t.tage_inseriert(jetzt).is_some_and(|d| d >= LANGE_INSERIERT_TAGE)).count(),
            teile().filter(|t| t.status == Status::Verkauft && t.uebergabe_offen).count(),
        )
    }

    /// Text der täglichen Erinnerung: was zu versenden ist, lange inseriert oder lange im Lager liegt. `None`, wenn nichts ansteht.
    pub fn erinnerung(&self, jetzt: i64) -> Option<String> {
        let mut versenden = 0;
        let mut lange_inseriert = 0;
        let mut lange_lager = 0;
        for k in &self.kaeufe {
            for t in &k.teile {
                versenden += usize::from(t.status == Status::Verkauft && t.uebergabe_offen);
                lange_inseriert += usize::from(t.tage_inseriert(jetzt).is_some_and(|d| d >= LANGE_INSERIERT_TAGE));
                lange_lager += usize::from(t.tage_im_lager(k.datum, jetzt).is_some_and(|d| d >= LANGE_IM_LAGER_TAGE));
            }
        }
        let teile = |n: usize| if n == 1 { "1 Teil".to_string() } else { format!("{n} Teile") };
        let mut teile_text = Vec::new();
        if versenden > 0 {
            teile_text.push(format!("{} zu versenden", teile(versenden)));
        }
        if lange_inseriert > 0 {
            teile_text.push(format!("{} seit {LANGE_INSERIERT_TAGE}+ Tagen inseriert, Preis senken?", teile(lange_inseriert)));
        }
        if lange_lager > 0 {
            teile_text.push(format!("{} seit {LANGE_IM_LAGER_TAGE}+ Tagen im Lager, inserieren?", teile(lange_lager)));
        }
        (!teile_text.is_empty()).then(|| teile_text.join("\n"))
    }

    /// Offene Teile im Bestand je Kategorie der Anzeige: (Kategorie, Anzahl, davon gleiches Modell).
    /// Hilft beim Kauf, nicht dasselbe Teil immer wieder einzulagern.
    pub fn schon_im_lager(&self, a: &AdRecord) -> Vec<(Category, usize, usize)> {
        let mut out: Vec<(Category, usize, usize)> = Vec::new();
        let offen: Vec<&Teil> = self.kaeufe.iter().filter(|k| k.anzeige_id.is_empty() || k.anzeige_id != a.id).flat_map(|k| k.teile.iter()).filter(|t| t.status.offen()).collect();
        for p in &a.valuation.parts {
            if out.iter().any(|(c, _, _)| *c == p.category) {
                continue;
            }
            let gleiche_kategorie: Vec<&&Teil> = offen.iter().filter(|t| t.kategorie == Some(p.category)).collect();
            if gleiche_kategorie.is_empty() {
                continue;
            }
            let modell = gleiche_kategorie.iter().filter(|t| t.name.replace(" (nicht genau genannt)", "") == p.label).count();
            out.push((p.category, gleiche_kategorie.len(), modell));
        }
        out
    }

    pub fn summe(&self) -> Summe {
        let mut s = Summe::default();
        let mut tage = Vec::new();
        for k in &self.kaeufe {
            s.investiert += k.kosten();
            s.erloes += k.erloes();
            s.gewinn += k.gewinn();
            s.restwert += k.restwert();
            s.gebunden += (k.kosten() - k.erloes()).max(0.0);
            for t in &k.teile {
                match t.status {
                    Status::Verkauft => {
                        s.verkauft += 1;
                        if let Some(am) = t.verkauft_am {
                            tage.push(((am - k.datum).max(0) as f64) / 86_400.0);
                        }
                    }
                    st if st.offen() => s.offen += 1,
                    _ => {}
                }
            }
        }
        s.tage_bis_verkauf = (!tage.is_empty()).then(|| tage.iter().sum::<f64>() / tage.len() as f64);
        s
    }
}

/// Rechnung für den Einzelverkauf einer Anzeige, nach Kaufpreis, Fahrt und Kosten je verkauftem Teil
#[derive(Clone, Debug, PartialEq)]
pub struct Einzelverkauf {
    /// Genannte Teile mit Marktwert
    pub teile: usize,
    /// Gewinn mit den genannten Teilen
    pub gewinn: f64,
    /// Gewinn mit genannten und geschätzten Teilen
    pub gewinn_moeglich: f64,
    /// Marktwert von Netzteil, Gehäuse und CPU-Kühler nach Kosten je Teil: Zubrot beim Verkauf, nicht im Worst Case
    pub zubrot: f64,
}

/// `None` ohne Preis
pub fn einzelverkauf(v: &Valuation, kosten_je_teil: f64) -> Option<Einzelverkauf> {
    let einstand = v.price_worst.or(v.price)?;
    let mit_wert = |o: Origin| v.parts.iter().filter(move |p| p.origin == o && p.value.is_some());
    let genannt = mit_wert(Origin::Listed).count();
    let geschaetzt = mit_wert(Origin::Estimated).count();
    let nebenbei = mit_wert(Origin::NurMoeglich).count();
    let zubrot = mit_wert(Origin::NurMoeglich).filter_map(|p| p.value).sum::<f64>() - nebenbei as f64 * kosten_je_teil;
    Some(Einzelverkauf {
        teile: genannt,
        gewinn: v.worst - einstand - genannt as f64 * kosten_je_teil,
        gewinn_moeglich: v.possible - einstand - (genannt + geschaetzt + nebenbei) as f64 * kosten_je_teil,
        zubrot: zubrot.max(0.0),
    })
}

/// So viele Tagessicherungen bleiben liegen
pub const SICHERUNGEN: usize = 14;

/// Tagessicherung des alten Stands als `sicherung/bestand-<tag>.json`, ältere als die letzten 14 werden gelöscht
fn sichern(dir: &Path, tag: &str) {
    let alt = dir.join("bestand.json");
    let ordner = dir.join("sicherung");
    let ziel = ordner.join(format!("bestand-{tag}.json"));
    if !alt.exists() || ziel.exists() || std::fs::create_dir_all(&ordner).is_err() {
        return;
    }
    let _ = std::fs::copy(&alt, &ziel);
    let mut alle: Vec<_> = std::fs::read_dir(&ordner)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("bestand-") && n.ends_with(".json")))
        .collect();
    alle.sort();
    while alle.len() > SICHERUNGEN {
        let _ = std::fs::remove_file(alle.remove(0));
    }
}

/// "mit OVP, Rechnung vorhanden, Restgarantie" aus den erkannten Extras der Anzeige
pub fn zustand_aus_extras(extras: &[String]) -> String {
    let hat = |x: &str| extras.iter().any(|e| e == x);
    let mut teile = Vec::new();
    if hat("OVP") {
        teile.push("mit OVP");
    }
    if hat("Rechnung") {
        teile.push("Rechnung vorhanden");
    }
    if hat("Garantie") {
        teile.push("Restgarantie");
    }
    teile.join(", ")
}

/// Weiterverkauf einer Teile-Anzeige: Summe der glatten Verkaufspreise der genannten Teile und was nach Einkauf
/// (Preis plus Versand oder Fahrt) und Kosten je Teil bleibt. `None` ohne Preis oder ohne Teil mit Wert.
pub fn weiterverkauf(v: &Valuation, kosten_je_teil: f64) -> Option<(f64, f64)> {
    let einstand = v.price_worst.or(v.price)?;
    let werte: Vec<f64> = v.parts.iter().filter(|p| p.origin == Origin::Listed).filter_map(|p| p.value).collect();
    if werte.is_empty() {
        return None;
    }
    let erloes: f64 = werte.iter().map(|w| glatter_preis(*w)).sum();
    Some((erloes, erloes - einstand - werte.len() as f64 * kosten_je_teil))
}

/// Höchstes Gebot für eine Anzeige, damit nach Fahrt und Kosten je Teil noch `ziel` Euro Gewinn bleiben.
/// Gerechnet mit den genau genannten Teilen. `None`, wenn kein Teil einen Marktwert hat oder nichts übrig bleibt.
pub fn hoechstgebot(v: &Valuation, kosten_je_teil: f64, ziel: f64) -> Option<f64> {
    let genannt = v.parts.iter().filter(|p| p.origin == Origin::Listed && p.value.is_some()).count();
    if genannt == 0 {
        return None;
    }
    let gebot = v.worst - v.travel_cost.unwrap_or(0.0) - genannt as f64 * kosten_je_teil - ziel;
    (gebot >= 1.0).then(|| (gebot / 5.0).floor() * 5.0)
}

/// Nachricht an den Verkäufer mit einem Angebot, abgerundet auf glatte 10 €
pub fn nachricht_an_verkaeufer(titel: &str, gebot: f64) -> String {
    let gebot = ((gebot / 10.0).floor() * 10.0).max(10.0);
    format!(
        "Hallo,\n\nist der {} noch zu haben? Ich würde {gebot:.0} € bieten und könnte ihn zeitnah abholen, bar bei Abholung.\n\nViele Grüße",
        titel.trim()
    )
}

/// Datum "TT.MM.JJJJ" oder "TT.MM.JJ" als Unix-Zeit, 12 Uhr Ortszeit
pub fn datum_lesen(text: &str) -> Option<i64> {
    let t = text.trim();
    let d = chrono::NaiveDate::parse_from_str(t, "%d.%m.%Y").ok().filter(|d| chrono::Datelike::year(d) >= 2000).or_else(|| chrono::NaiveDate::parse_from_str(t, "%d.%m.%y").ok())?;
    d.and_hms_opt(12, 0, 0)?.and_local_timezone(chrono::Local).single().map(|z| z.timestamp())
}

/// Glatter Angebotspreis: unter 20 € auf ganze Euro, unter 100 € auf 5 €, darüber auf 10 €
pub fn glatter_preis(wert: f64) -> f64 {
    let schritt = if wert < 20.0 {
        1.0
    } else if wert < 100.0 {
        5.0
    } else {
        10.0
    };
    ((wert / schritt).round() * schritt).max(1.0)
}

/// Standardtext unter jedem Inserat. `{ort}` wird durch den eigenen Ort ersetzt.
pub const INSERAT_FUSS: &str = "Privatverkauf, daher keine Garantie, Gewährleistung oder Rücknahme.\nVersand gegen Aufpreis möglich, Abholung in {ort}.";

/// Wofür der Inseratstext ist: Kleinanzeigen erlaubt kürzere Titel und kennt "VB", eBay hat Preisvorschläge
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plattform {
    Kleinanzeigen,
    Ebay,
}

impl Plattform {
    fn titel_laenge(self) -> usize {
        match self {
            Plattform::Kleinanzeigen => 65,
            Plattform::Ebay => 80,
        }
    }

    fn preis_zeile(self, anfang: &str, p: f64) -> String {
        match self {
            Plattform::Kleinanzeigen => format!("\n{anfang}: {p:.0} € VB\n"),
            Plattform::Ebay => format!("\n{anfang}: {p:.0} €, Preisvorschläge willkommen\n"),
        }
    }
}

/// Titel, Text und Preisvorschlag für ein Inserat auf Kleinanzeigen
pub fn inserat(teil: &Teil, fuss: &str, ort: &str) -> (String, String, Option<f64>) {
    inserat_fuer(teil, fuss, ort, Plattform::Kleinanzeigen)
}

/// Titel, Text und Preisvorschlag für ein Inserat auf der Plattform
pub fn inserat_fuer(teil: &Teil, fuss: &str, ort: &str, plattform: Plattform) -> (String, String, Option<f64>) {
    let name = teil.name.replace(" (nicht genau genannt)", "");
    let preis = teil.angebot.or(teil.schaetzung.map(glatter_preis));
    let titel: String = name.chars().take(plattform.titel_laenge()).collect();
    let art = match teil.kategorie {
        Some(Category::Gpu) => "Grafikkarte",
        Some(Category::Cpu) => "Prozessor",
        Some(Category::Ram) => "Arbeitsspeicher",
        Some(Category::Storage) => "Speicher",
        Some(Category::Mainboard) => "Mainboard",
        Some(Category::Psu) => "Netzteil",
        Some(Category::Case) => "Gehäuse",
        Some(Category::Cooler) => "Kühler",
        None => "Teil",
    };
    let mut text = format!("Verkaufe {name}.\n\n{art} aus einem PC ausgebaut, gebraucht und voll funktionsfähig.\n");
    if !teil.zustand.trim().is_empty() {
        text.push_str(&format!("Zustand: {}\n", teil.zustand.trim()));
    }
    if teil.kategorie == Some(Category::Case) {
        text.push_str("Wegen der Größe nur Abholung.\n");
    }
    if let Some(p) = preis {
        text.push_str(&plattform.preis_zeile("Preis", p));
    }
    let fuss = fuss.replace("{ort}", ort.trim());
    if !fuss.trim().is_empty() {
        text.push('\n');
        text.push_str(fuss.trim());
        text.push('\n');
    }
    (titel, text, preis)
}

/// Inserat für mehrere Teile zusammen, etwa CPU, Mainboard und RAM als Aufrüstkit.
/// Preis: Summe der Einzelpreise, glatt gerundet.
/// `art` steht vor dem Titel, etwa "Aufrüstkit" oder "Paket".
pub fn inserat_paket(teile: &[&Teil], art: &str, fuss: &str, ort: &str) -> (String, String, Option<f64>) {
    inserat_paket_fuer(teile, art, fuss, ort, Plattform::Kleinanzeigen)
}

pub fn inserat_paket_fuer(teile: &[&Teil], art: &str, fuss: &str, ort: &str, plattform: Plattform) -> (String, String, Option<f64>) {
    let namen: Vec<String> = teile.iter().map(|t| t.name.replace(" (nicht genau genannt)", "")).collect();
    let titel: String = format!("{art} {}", namen.join(" + ")).chars().take(plattform.titel_laenge()).collect();
    let einzeln: Vec<Option<f64>> = teile.iter().map(|t| t.angebot.or(t.schaetzung.map(glatter_preis))).collect();
    let preis = einzeln.iter().all(Option::is_some).then(|| glatter_preis(einzeln.iter().flatten().sum()));
    // Nur das Aufrüstkit stammt sicher aus einem PC und passt zusammen
    let kit = art == "Aufrüstkit";
    let mut text = String::from(if kit {
        "Verkaufe als Paket, zusammen aus einem PC ausgebaut und gebraucht, voll funktionsfähig:\n\n"
    } else {
        "Verkaufe als Paket, gebraucht und voll funktionsfähig:\n\n"
    });
    for n in &namen {
        text.push_str(&format!("- {n}\n"));
    }
    if kit {
        text.push_str("\nPassen zusammen, einfach einbauen und loslegen.\n");
    }
    if let Some(p) = preis {
        text.push_str(&plattform.preis_zeile("Preis für alles", p));
    }
    let fuss = fuss.replace("{ort}", ort.trim());
    if !fuss.trim().is_empty() {
        text.push('\n');
        text.push_str(fuss.trim());
        text.push('\n');
    }
    (titel, text, preis)
}

/// Verkäufe je Kategorie: wie viele, Erlös im Verhältnis zum Marktwert, Tage bis zum Verkauf
#[derive(Clone, Debug, PartialEq)]
pub struct KategorieStat {
    pub kategorie: Category,
    pub verkauft: usize,
    /// Durchschnitt Erlös durch Marktwert, 1,0 heißt zum Marktwert verkauft
    pub zum_marktwert: Option<f64>,
    pub tage: Option<f64>,
}

pub fn statistik(b: &Bestand) -> Vec<KategorieStat> {
    let mut out = Vec::new();
    for c in Category::ALL {
        let mut verhaeltnis = Vec::new();
        let mut tage = Vec::new();
        let mut n = 0;
        for k in &b.kaeufe {
            for t in k.teile.iter().filter(|t| t.status == Status::Verkauft && t.kategorie == Some(c)) {
                n += 1;
                if let (Some(e), Some(w)) = (t.erloes, t.schaetzung.filter(|w| *w > 0.0)) {
                    verhaeltnis.push(e / w);
                }
                if let Some(am) = t.verkauft_am {
                    tage.push(((am - k.datum).max(0) as f64) / 86_400.0);
                }
            }
        }
        let schnitt = |v: &[f64]| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
        if n > 0 {
            out.push(KategorieStat { kategorie: c, verkauft: n, zum_marktwert: schnitt(&verhaeltnis), tage: schnitt(&tage) });
        }
    }
    out
}

/// Meldegrenze der Plattformen an das Finanzamt (Plattformen-Steuertransparenzgesetz, DAC7), je Plattform und Kalenderjahr
pub const MELDEGRENZE_VERKAEUFE: usize = 30;
pub const MELDEGRENZE_UMSATZ: f64 = 2000.0;

/// Verkäufe je Monat in Ortszeit: ("2026-12", Anzahl, Umsatz ohne Abzug der Kosten), neueste zuerst
pub fn monate(b: &Bestand) -> Vec<(String, usize, f64)> {
    let mut m: std::collections::BTreeMap<String, (usize, f64)> = std::collections::BTreeMap::new();
    for t in b.kaeufe.iter().flat_map(|k| k.teile.iter()).filter(|t| t.status == Status::Verkauft) {
        let Some(monat) = t.verkauft_am.and_then(|s| chrono::DateTime::from_timestamp(s, 0)).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m").to_string()) else {
            continue;
        };
        let e = m.entry(monat).or_default();
        e.0 += 1;
        e.1 += t.erloes.unwrap_or(0.0);
    }
    m.into_iter().rev().map(|(k, (n, u))| (k, n, u)).collect()
}

/// Verkäufe und Umsatz in einem Kalenderjahr je Kanal, nur Kanäle mit Verkäufen
pub fn jahr_je_kanal(b: &Bestand, jahr: &str) -> Vec<(Kanal, usize, f64)> {
    let mut m: std::collections::BTreeMap<Kanal, (usize, f64)> = std::collections::BTreeMap::new();
    for t in b.kaeufe.iter().flat_map(|k| k.teile.iter()).filter(|t| t.status == Status::Verkauft) {
        let im_jahr = t.verkauft_am.and_then(|s| chrono::DateTime::from_timestamp(s, 0)).is_some_and(|d| d.with_timezone(&chrono::Local).format("%Y").to_string() == jahr);
        if im_jahr {
            let e = m.entry(t.kanal).or_default();
            e.0 += 1;
            e.1 += t.erloes.unwrap_or(0.0);
        }
    }
    m.into_iter().map(|(k, (n, u))| (k, n, u)).collect()
}

/// Verkäufe und Umsatz in einem Kalenderjahr, etwa "2026"
pub fn jahr(b: &Bestand, jahr: &str) -> (usize, f64) {
    monate(b).iter().filter(|(m, _, _)| m.starts_with(jahr)).fold((0, 0.0), |(n, u), (_, mn, mu)| (n + mn, u + mu))
}

/// Bestand als CSV für Excel: eine Zeile je Teil
pub fn csv(b: &Bestand) -> String {
    let feld = |s: &str| {
        let s = s.replace(['\r', '\n'], " ");
        if s.contains([';', '"']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let zahl = |v: Option<f64>| v.map(|x| format!("{x:.2}").replace('.', ",")).unwrap_or_default();
    let datum = |t: Option<i64>| {
        t.and_then(|t| chrono::DateTime::from_timestamp(t, 0)).map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y").to_string()).unwrap_or_default()
    };
    let mut out = String::from("\u{feff}Kauf;Kaufdatum;Kaufpreis €;Fahrt €;Teil;Kategorie;Zustand;Marktwert beim Kauf €;Marktwert €;Status;Angebot €;Erlös €;Kosten €;Verkauft am;Kanal\r\n");
    for k in &b.kaeufe {
        for t in &k.teile {
            let zeile = [
                feld(&k.titel),
                datum(Some(k.datum)),
                zahl(Some(k.preis)),
                zahl(Some(k.fahrt)),
                feld(&t.name),
                t.kategorie.map(|c| c.name().to_string()).unwrap_or_default(),
                feld(&t.zustand),
                zahl(t.wert_kauf),
                zahl(t.schaetzung),
                t.status.name().to_string(),
                zahl(t.angebot),
                zahl(t.erloes),
                zahl(Some(t.kosten)),
                datum(t.verkauft_am),
                if t.status == Status::Verkauft { t.kanal.name().to_string() } else { String::new() },
            ];
            out.push_str(&zeile.join(";"));
            out.push_str("\r\n");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn teil_von_hand_kaufen() {
        let mut b = Bestand::default();
        let id = b.teil_kaufen("GTX 1080", Some(Category::Gpu), 110.0, Some(140.0), "Kleinanzeigen", None, None, 1_800_000_000);
        let k = b.kaeufe.iter().find(|k| k.id == id).unwrap();
        assert_eq!((k.titel.as_str(), k.preis, k.teile.len()), ("GTX 1080", 110.0, 1));
        let t = &k.teile[0];
        assert_eq!((t.kategorie, t.schaetzung, t.wert_kauf, t.status), (Some(Category::Gpu), Some(140.0), Some(140.0), Status::Lager));
        assert_ne!(t.id, k.id);
    }

    use super::*;
    use crate::valuation::PartValue;

    fn teil(name: &str, schaetzung: f64, status: Status, erloes: Option<f64>) -> Teil {
        Teil { name: name.into(), schaetzung: Some(schaetzung), status, erloes, ..Default::default() }
    }

    #[test]
    fn gewinn_und_restwert() {
        let mut k = Kauf { preis: 300.0, fahrt: 20.0, datum: 0, ..Default::default() };
        k.teile = vec![
            Teil { kosten: 5.0, verkauft_am: Some(4 * 86_400), ..teil("RTX 3060", 220.0, Status::Verkauft, Some(230.0)) },
            teil("Ryzen 5 5600", 90.0, Status::Inseriert, None),
            Teil { angebot: Some(45.0), ..teil("16 GB DDR4", 40.0, Status::Lager, None) },
            teil("Netzteil", 30.0, Status::Behalten, None),
        ];
        assert_eq!(k.erloes(), 225.0);
        assert_eq!(k.restwert(), 135.0, "Angebot vor Schätzung");
        assert_eq!(k.gewinn(), 225.0 + 30.0 - 320.0);
        assert_eq!(k.erwartet(), k.gewinn() + 135.0);
        assert!(!k.fertig());
        let b = Bestand { kaeufe: vec![k], naechste_id: 0 };
        let s = b.summe();
        assert_eq!((s.verkauft, s.offen), (1, 2));
        assert_eq!(s.tage_bis_verkauf, Some(4.0));
        assert_eq!(s.investiert, 320.0);
    }

    #[test]
    fn kauf_aus_anzeige() {
        let mut a = AdRecord { id: "42".into(), title: "Gaming PC".into(), price: Some(450.0), ..Default::default() };
        a.valuation.travel_cost = Some(12.0);
        let pv = |c: Category, label: &str, v: f64, origin: Origin| PartValue {
            category: c,
            label: label.into(),
            origin,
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
        a.valuation.parts = vec![pv(Category::Gpu, "RTX 3060", 220.0, Origin::Listed), pv(Category::Mainboard, "B550", 70.0, Origin::Estimated)];
        let mut b = Bestand::default();
        let id = b.aus_anzeige(&a, 1000);
        let k = b.kaeufe.iter().find(|k| k.id == id).unwrap();
        assert_eq!((k.preis, k.fahrt, k.teile.len()), (450.0, 12.0, 2));
        assert_eq!(k.teile[1].name, "B550 (nicht genau genannt)");
        assert!(b.hat_anzeige("42") && !b.hat_anzeige(""));
        let ids: std::collections::HashSet<u64> = k.teile.iter().map(|t| t.id).chain([k.id]).collect();
        assert_eq!(ids.len(), 3, "IDs eindeutig");
    }

    #[test]
    fn aufruestkit_und_statistik() {
        let mut k = Kauf { preis: 200.0, datum: 0, ..Default::default() };
        k.teile = vec![
            Teil { kategorie: Some(Category::Cpu), name: "i7-9700K".into(), schaetzung: Some(112.0), ..Default::default() },
            Teil { kategorie: Some(Category::Mainboard), name: "Z390 (nicht genau genannt)".into(), schaetzung: Some(68.0), ..Default::default() },
            Teil { kategorie: Some(Category::Ram), name: "16 GB DDR4".into(), schaetzung: Some(28.0), ..Default::default() },
            Teil { kategorie: Some(Category::Gpu), status: Status::Verkauft, schaetzung: Some(200.0), erloes: Some(220.0), verkauft_am: Some(6 * 86_400), ..Default::default() },
        ];
        let kit = k.aufruestkit();
        assert_eq!(kit.len(), 3);
        let (titel, text, preis) = inserat_paket(&kit, "Aufrüstkit", "", "");
        assert_eq!(titel, "Aufrüstkit i7-9700K + Z390 + 16 GB DDR4");
        assert_eq!(preis, Some(210.0), "110 + 70 + 28 = 208, glatt 210");
        assert!(text.contains("- Z390\n") && text.contains("Passen zusammen"));
        let (titel, text, _) = inserat_paket(&kit, "Paket", "", "");
        assert!(titel.starts_with("Paket i7-9700K") && !text.contains("Passen zusammen") && !text.contains("aus einem PC"));
        assert_eq!(k.rendite().map(|r| r.round()), Some(10.0), "220 - 200 = +20 auf 200");
        let s = statistik(&Bestand { kaeufe: vec![k], naechste_id: 0 });
        assert_eq!(s, vec![KategorieStat { kategorie: Category::Gpu, verkauft: 1, zum_marktwert: Some(1.1), tage: Some(6.0) }]);
    }

    #[test]
    fn monate_und_jahr() {
        let zeit = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap().and_local_timezone(chrono::Local).unwrap().timestamp();
        let verkauft = |am: &str, e: f64| Teil { status: Status::Verkauft, erloes: Some(e), verkauft_am: Some(zeit(am)), ..Default::default() };
        let k = Kauf { teile: vec![verkauft("2026-11-03 12:00", 100.0), verkauft("2026-12-01 12:00", 50.0), verkauft("2026-12-20 12:00", 30.0), verkauft("2025-12-20 12:00", 10.0)], ..Default::default() };
        let b = Bestand { kaeufe: vec![k], naechste_id: 0 };
        let m = monate(&b);
        assert_eq!(m[0], ("2026-12".to_string(), 2, 80.0));
        assert_eq!(m.len(), 3);
        assert_eq!(jahr(&b, "2026"), (3, 180.0));
    }

    #[test]
    fn schon_im_lager_zaehlt() {
        let pv = |c: Category, label: &str| PartValue {
            category: c,
            label: label.into(),
            origin: Origin::Listed,
            value: Some(100.0),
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
        let mut a = AdRecord { id: "neu".into(), ..Default::default() };
        a.valuation.parts = vec![pv(Category::Gpu, "RTX 3060"), pv(Category::Cpu, "Ryzen 5 5600")];
        let gpu = |name: &str, st: Status| Teil { kategorie: Some(Category::Gpu), name: name.into(), status: st, ..Default::default() };
        let b = Bestand {
            kaeufe: vec![Kauf { anzeige_id: "alt".into(), teile: vec![gpu("RTX 3060", Status::Lager), gpu("RTX 2060", Status::Inseriert), gpu("RTX 3060", Status::Verkauft)], ..Default::default() }],
            naechste_id: 0,
        };
        assert_eq!(b.schon_im_lager(&a), vec![(Category::Gpu, 2, 1)], "verkaufte zählen nicht, CPU nicht im Lager");
    }

    #[test]
    fn lagerzeit_und_sortierung() {
        let t = Teil::default();
        assert_eq!(t.tage_im_lager(0, 20 * 86_400), Some(20));
        assert_eq!(Teil { status: Status::Inseriert, ..Default::default() }.tage_im_lager(0, 20 * 86_400), None);
        let kauf = |datum: i64, preis: f64, fertig: bool| Kauf {
            datum,
            preis,
            teile: vec![Teil { status: if fertig { Status::Verkauft } else { Status::Lager }, schaetzung: Some(100.0), erloes: Some(100.0), ..Default::default() }],
            ..Default::default()
        };
        let k = vec![kauf(10, 50.0, true), kauf(30, 80.0, false), kauf(20, 10.0, false)];
        assert_eq!(KaufSort::Neueste.reihenfolge(&k), vec![1, 2, 0]);
        assert_eq!(KaufSort::AeltesteOffen.reihenfolge(&k), vec![2, 1, 0]);
        assert_eq!(KaufSort::Erwartet.reihenfolge(&k), vec![2, 0, 1], "90, 50, 20");
    }

    #[test]
    fn tagliche_erinnerung() {
        let jetzt = 100 * 86_400;
        assert_eq!(Bestand::default().erinnerung(jetzt), None);
        let k = Kauf {
            datum: jetzt - 20 * 86_400,
            teile: vec![
                Teil { status: Status::Verkauft, uebergabe_offen: true, ..Default::default() },
                Teil { status: Status::Inseriert, inseriert_am: Some(jetzt - 30 * 86_400), ..Default::default() },
                Teil { status: Status::Lager, ..Default::default() },
                Teil { status: Status::Lager, ..Default::default() },
            ],
            ..Default::default()
        };
        let text = Bestand { kaeufe: vec![k], naechste_id: 0 }.erinnerung(jetzt).unwrap();
        assert_eq!(text, "1 Teil zu versenden\n1 Teil seit 21+ Tagen inseriert, Preis senken?\n2 Teile seit 14+ Tagen im Lager, inserieren?");
    }

    #[test]
    fn inserat_fuer_ebay() {
        let t = Teil { kategorie: Some(Category::Gpu), name: "x".repeat(90), schaetzung: Some(100.0), ..Default::default() };
        let (titel_ka, text_ka, _) = inserat(&t, "", "");
        let (titel_eb, text_eb, _) = inserat_fuer(&t, "", "", Plattform::Ebay);
        assert_eq!((titel_ka.chars().count(), titel_eb.chars().count()), (65, 80));
        assert!(text_ka.contains("100 € VB") && !text_eb.contains("VB") && text_eb.contains("Preisvorschläge willkommen"));
    }

    #[test]
    fn datum() {
        let t = datum_lesen(" 03.11.2026 ").unwrap();
        let d = chrono::DateTime::from_timestamp(t, 0).unwrap().with_timezone(&chrono::Local);
        assert_eq!(d.format("%d.%m.%Y %H:%M").to_string(), "03.11.2026 12:00");
        assert_eq!(datum_lesen("3.11.26"), Some(t));
        assert_eq!(datum_lesen("31.02.2026"), None);
        assert_eq!(datum_lesen("gestern"), None);
    }

    #[test]
    fn zustand_beim_kauf_eines_einzelteils() {
        let mut a = AdRecord { id: "1".into(), zustand: "sehr gut".into(), price: Some(300.0), ..Default::default() };
        a.extraction.flags.extras = vec!["OVP".into()];
        a.valuation.parts = vec![PartValue {
            category: Category::Gpu,
            label: "RTX 3070 Ti".into(),
            origin: Origin::Listed,
            value: Some(400.0),
            source: String::new(),
            detail: String::new(),
            note: None,
            evidence: String::new(),
            query: None,
            ka_url: None,
            ebay_url: None,
            gh_url: None,
            stale: false,
        }];
        let mut b = Bestand::default();
        b.aus_anzeige(&a, 0);
        assert_eq!(b.kaeufe[0].teile[0].zustand, "sehr gut, mit OVP");
    }

    #[test]
    fn zustand_aus_der_anzeige() {
        let extras: Vec<String> = ["Monitor", "OVP", "Rechnung"].iter().map(|s| s.to_string()).collect();
        assert_eq!(zustand_aus_extras(&extras), "mit OVP, Rechnung vorhanden");
        assert_eq!(zustand_aus_extras(&[]), "");
    }

    #[test]
    fn angebot_aus_marktwert() {
        let mut t = Teil { schaetzung: Some(200.0), ..Default::default() };
        t.angebot_vom_markt(0.9);
        assert_eq!(t.angebot, Some(180.0));
        t.angebot_vom_markt(1.1);
        assert_eq!(t.angebot, Some(220.0));
        let mut ohne = Teil::default();
        ohne.angebot_vom_markt(1.1);
        assert_eq!(ohne.angebot, None);
    }

    #[test]
    fn preis_senken_und_gebunden() {
        let mut t = Teil { angebot: Some(120.0), ..Default::default() };
        t.preis_senken();
        assert_eq!(t.angebot, Some(110.0), "108 glatt auf 110");
        let mut klein = Teil { angebot: Some(10.0), ..Default::default() };
        klein.preis_senken();
        assert_eq!(klein.angebot, Some(9.0));
        let mut ohne = Teil { schaetzung: Some(50.0), ..Default::default() };
        ohne.preis_senken();
        assert_eq!(ohne.angebot, Some(45.0));
        let k = Kauf { preis: 300.0, fahrt: 20.0, teile: vec![Teil { status: Status::Verkauft, erloes: Some(120.0), ..Default::default() }], ..Default::default() };
        assert_eq!(Bestand { kaeufe: vec![k], naechste_id: 0 }.summe().gebunden, 200.0);
    }

    #[test]
    fn kanal_und_trend() {
        let zeit = chrono::NaiveDate::from_ymd_opt(2026, 6, 1).unwrap().and_hms_opt(12, 0, 0).unwrap().and_local_timezone(chrono::Local).unwrap().timestamp();
        let v = |k: Kanal, e: f64| Teil { status: Status::Verkauft, kanal: k, erloes: Some(e), verkauft_am: Some(zeit), ..Default::default() };
        let b = Bestand { kaeufe: vec![Kauf { teile: vec![v(Kanal::Ebay, 50.0), v(Kanal::Kleinanzeigen, 20.0), v(Kanal::Ebay, 30.0)], ..Default::default() }], naechste_id: 0 };
        assert_eq!(jahr_je_kanal(&b, "2026"), vec![(Kanal::Kleinanzeigen, 1, 20.0), (Kanal::Ebay, 2, 80.0)]);
        assert!(jahr_je_kanal(&b, "2025").is_empty());
        let mut t = Teil::default();
        t.marktwert_setzen(200.0);
        t.marktwert_setzen(184.0);
        assert_eq!((t.wert_kauf, t.schaetzung), (Some(200.0), Some(184.0)));
        assert_eq!(t.trend().map(|p| p.round()), Some(-8.0));
        t.marktwert_setzen(201.0);
        assert_eq!(t.trend(), None, "unter 1 % keine Bewegung");
    }

    #[test]
    fn angebot_ueber_markt() {
        let t = Teil { angebot: Some(130.0), schaetzung: Some(100.0), status: Status::Inseriert, ..Default::default() };
        assert_eq!(t.ueber_markt().map(|p| p.round()), Some(30.0));
        assert_eq!(Teil { angebot: Some(110.0), ..t.clone() }.ueber_markt(), None, "bis 15 % ist in Ordnung");
        assert_eq!(Teil { status: Status::Verkauft, ..t }.ueber_markt(), None, "nur offene Teile");
    }

    #[test]
    fn ansichten() {
        let jetzt = 100 * 86_400;
        let lange = Teil { status: Status::Inseriert, inseriert_am: Some(jetzt - 30 * 86_400), ..Default::default() };
        let frisch = Teil { status: Status::Inseriert, inseriert_am: Some(jetzt - 2 * 86_400), ..Default::default() };
        assert!(Ansicht::LangeInseriert.zeigt(&lange, jetzt) && !Ansicht::LangeInseriert.zeigt(&frisch, jetzt));
        assert!(Ansicht::Offen.zeigt(&frisch, jetzt) && !Ansicht::Verkauft.zeigt(&frisch, jetzt));
        let zu_versenden = Teil { status: Status::Verkauft, uebergabe_offen: true, ..Default::default() };
        assert!(Ansicht::Offen.zeigt(&zu_versenden, jetzt) && !Ansicht::Offen.zeigt(&Teil { uebergabe_offen: false, ..zu_versenden.clone() }, jetzt));
        let leer = Kauf::default();
        assert!(Ansicht::Offen.zeigt_kauf(&leer, jetzt) && !Ansicht::Verkauft.zeigt_kauf(&leer, jetzt));
    }

    #[test]
    fn status_belegt_vor() {
        let mut t = Teil { schaetzung: Some(87.0), ..Default::default() };
        t.status_setzen(Status::Inseriert, 1000, 3.0);
        assert_eq!((t.angebot, t.inseriert_am), (Some(85.0), Some(1000)));
        assert_eq!(t.tage_inseriert(1000 + 22 * 86_400), Some(22));
        t.status_setzen(Status::Verkauft, 5000, 3.0);
        assert_eq!((t.erloes, t.kosten, t.verkauft_am), (Some(85.0), 3.0, Some(5000)));
        assert!(t.uebergabe_offen, "verkauft heißt: noch versenden oder übergeben");
        assert_eq!(t.tage_inseriert(9000), None);
        t.status_setzen(Status::Lager, 6000, 3.0);
        assert_eq!((t.verkauft_am, t.inseriert_am), (None, None));
        assert!(!t.uebergabe_offen);
    }

    #[test]
    fn marktwerte_aus_anzeige() {
        let mut a = AdRecord::default();
        a.valuation.parts = vec![PartValue {
            category: Category::Gpu,
            label: "RTX 3060".into(),
            origin: Origin::Estimated,
            value: Some(215.0),
            source: String::new(),
            detail: String::new(),
            note: None,
            evidence: String::new(),
            query: None,
            ka_url: None,
            ebay_url: None,
            gh_url: None,
            stale: false,
        }];
        let mut k = Kauf {
            teile: vec![
                Teil { kategorie: Some(Category::Gpu), name: "RTX 3060 (nicht genau genannt)".into(), ..Default::default() },
                Teil { kategorie: Some(Category::Cpu), name: "RTX 3060".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        assert_eq!(marktwerte_uebernehmen(&mut k, &a), 1);
        assert_eq!((k.teile[0].schaetzung, k.teile[1].schaetzung), (Some(215.0), None));
    }

    #[test]
    fn einzelverkauf_rechnet_kosten_ein() {
        let pv = |c: Category, v: f64, origin: Origin| PartValue {
            category: c,
            label: String::new(),
            origin,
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
        let v = Valuation {
            parts: vec![pv(Category::Gpu, 220.0, Origin::Listed), pv(Category::Cpu, 90.0, Origin::Listed), pv(Category::Mainboard, 60.0, Origin::Estimated), pv(Category::Psu, 30.0, Origin::NurMoeglich)],
            worst: 310.0,
            possible: 400.0,
            price: Some(250.0),
            price_worst: Some(262.0),
            ..Default::default()
        };
        let e = einzelverkauf(&v, 4.0).unwrap();
        assert_eq!(e.teile, 2);
        assert_eq!(e.gewinn, 310.0 - 262.0 - 8.0);
        // Netzteil zählt nur zum möglichen Gewinn, mit Kosten je Teil
        assert_eq!(e.gewinn_moeglich, 400.0 - 262.0 - 16.0);
        assert_eq!(e.zubrot, 26.0);
        assert!(einzelverkauf(&Valuation::default(), 4.0).is_none());
    }

    #[test]
    fn weiterverkauf_rechnet() {
        let pv = |v: f64| PartValue {
            category: Category::Gpu,
            label: String::new(),
            origin: Origin::Listed,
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
        let v = Valuation { parts: vec![pv(226.0)], price: Some(150.0), price_worst: Some(156.5), ..Default::default() };
        assert_eq!(weiterverkauf(&v, 3.0), Some((230.0, 230.0 - 156.5 - 3.0)));
        assert_eq!(weiterverkauf(&Valuation::default(), 3.0), None);
    }

    #[test]
    fn hoechstgebot_und_nachricht() {
        let pv = |v: f64, origin: Origin| PartValue {
            category: Category::Gpu,
            label: String::new(),
            origin,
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
        let v = Valuation { parts: vec![pv(220.0, Origin::Listed), pv(90.0, Origin::Listed), pv(60.0, Origin::Estimated)], worst: 310.0, travel_cost: Some(12.0), ..Default::default() };
        assert_eq!(hoechstgebot(&v, 3.0, 100.0), Some(190.0), "310 - 12 - 6 - 100 = 192, auf 5 € abgerundet");
        assert_eq!(hoechstgebot(&v, 3.0, 400.0), None);
        assert_eq!(hoechstgebot(&Valuation::default(), 0.0, 0.0), None);
        let n = nachricht_an_verkaeufer(" Gaming PC ", 197.0);
        assert!(n.contains("ist der Gaming PC noch zu haben? Ich würde 190 € bieten"), "{n}");
    }

    #[test]
    fn preise_und_inserat() {
        assert_eq!(glatter_preis(13.4), 13.0);
        assert_eq!(glatter_preis(87.0), 85.0);
        assert_eq!(glatter_preis(226.0), 230.0);
        let t = Teil {
            kategorie: Some(Category::Gpu),
            name: "NVIDIA GeForce RTX 3060 (nicht genau genannt)".into(),
            schaetzung: Some(226.0),
            zustand: " mit OVP ".into(),
            ..Default::default()
        };
        let (titel, text, preis) = inserat(&t, INSERAT_FUSS, " 71083 Herrenberg ");
        assert_eq!(titel, "NVIDIA GeForce RTX 3060");
        assert_eq!(preis, Some(230.0));
        assert!(text.contains("Grafikkarte aus einem PC ausgebaut"));
        assert!(text.contains("Zustand: mit OVP\n"));
        assert!(text.contains("Preis: 230 € VB"));
        assert!(text.contains("Abholung in 71083 Herrenberg."));
    }

    #[test]
    fn tagessicherung() {
        let dir = std::env::temp_dir().join(format!("pc-check-sicherung-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sicherung")).unwrap();
        for i in 0..20 {
            std::fs::write(dir.join("sicherung").join(format!("bestand-2026-01-{i:02}.json")), "{}").unwrap();
        }
        std::fs::write(dir.join("bestand.json"), "{\"naechste_id\":7}").unwrap();
        sichern(&dir, "2026-12-24");
        assert_eq!(std::fs::read_to_string(dir.join("sicherung/bestand-2026-12-24.json")).unwrap(), "{\"naechste_id\":7}");
        assert_eq!(std::fs::read_dir(dir.join("sicherung")).unwrap().count(), SICHERUNGEN);
        assert!(!dir.join("sicherung/bestand-2026-01-00.json").exists(), "älteste gelöscht");
        std::fs::write(dir.join("bestand.json"), "{\"naechste_id\":8}").unwrap();
        sichern(&dir, "2026-12-24");
        assert!(std::fs::read_to_string(dir.join("sicherung/bestand-2026-12-24.json")).unwrap().contains(":7"), "nur einmal am Tag");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn speichern_und_laden() {
        let dir = std::env::temp_dir().join(format!("pc-check-bestand-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = Bestand::default();
        let id = b.neue_id();
        b.kaeufe.push(Kauf { id, titel: "PC; \"alt\"".into(), teile: vec![teil("RAM", 30.0, Status::Lager, None)], ..Default::default() });
        b.speichern(&dir).unwrap();
        let geladen = Bestand::laden(&dir);
        assert_eq!(geladen.kaeufe.len(), 1);
        assert_eq!(geladen.naechste_id, 1);
        let c = csv(&geladen);
        assert!(c.lines().nth(1).unwrap().starts_with("\"PC; \"\"alt\"\"\";"), "{c}");
        let einfach = csv(&Bestand { kaeufe: vec![Kauf { titel: "PC".into(), teile: vec![teil("RAM", 30.0, Status::Verkauft, Some(30.0))], ..Default::default() }], naechste_id: 0 });
        assert_eq!(einfach.lines().next().unwrap().split(';').count(), einfach.lines().nth(1).unwrap().split(';').count(), "gleich viele Spalten");
        assert!(einfach.lines().nth(1).unwrap().ends_with(";Kleinanzeigen"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
