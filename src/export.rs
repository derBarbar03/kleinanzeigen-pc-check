//! Anzeigenliste als CSV, so dass Excel sie in deutscher Einstellung direkt öffnet:
//! Semikolon als Trenner, Dezimalkomma, mit BOM für Umlaute und €.

use crate::store::AdRecord;

fn feld(s: &str) -> String {
    let s = s.replace(['\r', '\n'], " ");
    if s.contains([';', '"']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

fn zahl(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.0}")).unwrap_or_default()
}

fn status(a: &AdRecord) -> &'static str {
    let v = &a.valuation;
    if a.gone_since.is_some() {
        "Offline"
    } else if v.super_deal {
        "Super Deal"
    } else if v.is_deal {
        "Deal"
    } else if v.possible_deal {
        "Möglicher Deal"
    } else {
        ""
    }
}

/// Eine Zeile je Anzeige, in der gegebenen Reihenfolge. Mit BOM am Anfang.
pub fn anzeigen_csv<'a>(ads: impl IntoIterator<Item = &'a AdRecord>) -> String {
    let mut out = String::from("\u{feff}Titel;Preis €;VB;Worst Case €;Möglich €;Differenz €;Status;Ort;Eingestellt;Gemerkt;Notiz;Link\r\n");
    for a in ads {
        let v = &a.valuation;
        let worst = (v.worst > 0.0).then_some(v.worst);
        let moeglich = (v.possible > 0.0).then_some(v.possible);
        let zeile = [
            feld(&a.title),
            zahl(a.price),
            if a.negotiable { "VB".into() } else { String::new() },
            zahl(worst),
            zahl(moeglich),
            zahl(v.diff.filter(|_| worst.is_some())),
            status(a).into(),
            feld(&a.location),
            feld(&a.posted),
            if a.starred { "ja".into() } else { String::new() },
            feld(&a.note),
            a.url.clone(),
        ];
        out.push_str(&zeile.join(";"));
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_fuer_excel() {
        let mut a = AdRecord {
            title: "Gaming PC; RTX \"3060\"".into(),
            price: Some(450.0),
            negotiable: true,
            location: "71083 Herrenberg".into(),
            starred: true,
            note: "Samstag\nanrufen".into(),
            url: "https://www.kleinanzeigen.de/s-anzeige/x/1".into(),
            ..Default::default()
        };
        a.valuation.worst = 610.4;
        a.valuation.possible = 700.0;
        a.valuation.diff = Some(160.4);
        a.valuation.is_deal = true;
        let csv = anzeigen_csv([&a]);
        let zeilen: Vec<&str> = csv.split("\r\n").collect();
        assert!(zeilen[0].starts_with("\u{feff}Titel;Preis €"));
        assert_eq!(
            zeilen[1],
            "\"Gaming PC; RTX \"\"3060\"\"\";450;VB;610;700;160;Deal;71083 Herrenberg;;ja;Samstag anrufen;https://www.kleinanzeigen.de/s-anzeige/x/1"
        );
    }
}
