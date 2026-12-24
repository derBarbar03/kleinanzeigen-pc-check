//! Windows-Benachrichtigung für Deals. Ein Klick auf die Meldung öffnet die Anzeige im Browser.

use crate::store::AdRecord;

/// Kopfzeile, etwa "Deal · 450 € VB · Differenz +180 €"
pub fn kopfzeile(rec: &AdRecord) -> String {
    let preis = rec.price.map(|p| format!("{p:.0} €")).unwrap_or_else(|| rec.price_text.clone());
    let vb = if rec.negotiable { " VB" } else { "" };
    match rec.valuation.diff {
        Some(d) => format!("Deal · {preis}{vb} · Differenz {d:+.0} €"),
        None => format!("Deal · {preis}{vb}"),
    }
}

/// Zeigt die Meldung. `true`, wenn Windows sie angenommen hat.
#[cfg(windows)]
pub fn windows(rec: &AdRecord) -> bool {
    let text = format!("{}\n{}", rec.title, rec.location);
    match notify_rust::Notification::new().appname("PC-Check").summary(&kopfzeile(rec)).body(&text).show() {
        Ok(handle) => {
            let url = rec.url.clone();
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
pub fn windows(_rec: &AdRecord) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
