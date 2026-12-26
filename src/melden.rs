//! Windows-Benachrichtigung für Deals. Ein Klick auf die Meldung öffnet die Anzeige im Browser.

use crate::store::AdRecord;

/// Kopfzeile, etwa "Deal · 450 € VB · Differenz +180 €"
pub fn kopfzeile(rec: &AdRecord) -> String {
    let preis = rec.price.map(|p| format!("{p:.0} €")).unwrap_or_else(|| rec.price_text.clone());
    let vb = if rec.negotiable { " VB" } else { "" };
    let kopf = match rec.valuation.diff {
        Some(d) => format!("{} · {preis}{vb} · Differenz {d:+.0} €", if rec.valuation.super_deal { "Super Deal" } else { "Deal" }),
        None => format!("{} · {preis}{vb}", if rec.valuation.super_deal { "Super Deal" } else { "Deal" }),
    };
    // Verdächtig günstig: gleich in der Meldung sagen
    if rec.valuation.verdaechtig { format!("{kopf} · Vorsicht, sehr günstig") } else { kopf }
}

/// Früherer, höherer Preis, wenn der Verkäufer zuletzt gesenkt hat
pub fn preis_vorher(a: &AdRecord) -> Option<f64> {
    let (_, alt) = a.price_history.last()?;
    let alt = crate::kleinanzeigen::parse_price(alt).0?;
    (alt > a.price?).then_some(alt)
}

/// Zeigt die Meldung zu einem Deal. `true`, wenn Windows sie angenommen hat.
pub fn windows(rec: &AdRecord) -> bool {
    windows_text(&kopfzeile(rec), &format!("{}\n{}", rec.title, rec.location), &rec.url)
}

/// Zeigt eine Meldung, ein Klick öffnet `url`. `true`, wenn Windows sie angenommen hat.
#[cfg(windows)]
pub fn windows_text(kopf: &str, text: &str, url: &str) -> bool {
    match notify_rust::Notification::new().appname("PC-Check").summary(kopf).body(text).show() {
        Ok(handle) => {
            let url = url.to_string();
            // Wartet auf Klick, Schließen oder Ablauf der Meldung, dann endet der Faden
            std::thread::spawn(move || {
                let _ = handle.wait_for_response(move |r: &notify_rust::NotificationResponse| {
                    if matches!(r, notify_rust::NotificationResponse::Default) {
                        let _ = open::that(&url);
                    }
                });
            });
            true
        }
        Err(_) => false,
    }
}

#[cfg(not(windows))]
pub fn windows_text(_kopf: &str, _text: &str, _url: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preis_gesenkt_erkennen() {
        let mut r = AdRecord { price: Some(450.0), price_history: vec![(1, "500 € VB".into())], ..Default::default() };
        assert_eq!(preis_vorher(&r), Some(500.0));
        r.price = Some(550.0);
        assert_eq!(preis_vorher(&r), None, "teurer ist keine Senkung");
        r.price_history.clear();
        assert_eq!(preis_vorher(&r), None);
    }

    #[test]
    fn kopfzeile_mit_differenz() {
        let mut r = AdRecord { price: Some(450.0), negotiable: true, ..Default::default() };
        assert_eq!(kopfzeile(&r), "Deal · 450 € VB");
        r.valuation.diff = Some(180.4);
        assert_eq!(kopfzeile(&r), "Deal · 450 € VB · Differenz +180 €");
        r.price = None;
        r.negotiable = false;
        r.price_text = "Zu verschenken".into();
        assert!(kopfzeile(&r).starts_with("Deal · Zu verschenken"));
        r.valuation.super_deal = true;
        assert!(kopfzeile(&r).starts_with("Super Deal · "));
    }
}
