//! Amazon.de: günstigste Neupreise als zweite Quelle neben Geizhals, für die Obergrenze des Gebrauchtwerts.
//!
//! Gesponserte Treffer, generalüberholte und gebrauchte Angebote zählen nicht. Kommt eine Prüfung (Captcha),
//! gilt Amazon als gesperrt bis zum nächsten Start. Die Prüfung wird nicht umgangen.

use crate::kleinanzeigen::{text_of, urlencode};
use scraper::{Html, Selector};

/// Suche in "Computer & Zubehör"
pub fn search_url(query: &str) -> String {
    let q: String = query.split_whitespace().collect::<Vec<_>>().join("+");
    format!("https://www.amazon.de/s?k={}&i=computers", urlencode(&q).replace("%2B", "+"))
}

/// Preise in Euro anzeigen lassen, auch wenn Amazon sonst nach dem Standort eine andere Währung wählt
pub const WAEHRUNG: (&str, &str) = ("Cookie", "i18n-prefs=EUR");

/// Titel und Preis je Treffer, nur Euro-Preise, ohne Werbung und ohne generalüberholte oder gebrauchte Ware.
pub fn parse_results(html: &str) -> Vec<(String, f64)> {
    let doc = Html::parse_document(html);
    let sel = |s: &str| Selector::parse(s).unwrap();
    let items = sel(r#"[data-component-type="s-search-result"]"#);
    let titel = sel("h2");
    // Der erste Preis ist der aktuelle, durchgestrichene "Statt"-Preise stehen in .a-text-price
    let preis = sel(".a-price:not(.a-text-price) .a-offscreen");
    let mut out = Vec::new();
    for it in doc.select(&items) {
        let html_it = it.html();
        if html_it.contains("AdHolder") || html_it.contains("puis-sponsored") || html_it.contains(">Gesponsert<") {
            continue;
        }
        let t = it.select(&titel).next().map(|h| h.value().attr("aria-label").map(str::to_string).unwrap_or_else(|| text_of(h))).unwrap_or_default();
        let tl = t.to_lowercase();
        if t.is_empty() || ["generalüberholt", "refurbished", "gebraucht", "renewed"].iter().any(|w| tl.contains(w)) {
            continue;
        }
        let Some(p) = it.select(&preis).next().map(text_of) else { continue };
        if !p.contains('€') {
            continue;
        }
        if let Some(v) = crate::geizhals::parse_price(&p) {
            out.push((t, v));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suche_und_treffer() {
        assert_eq!(search_url("ryzen 7 5800x3d"), "https://www.amazon.de/s?k=ryzen+7+5800x3d&i=computers");
        let html = r#"<div class="s-main-slot">
<div role="listitem" data-asin="B1" data-component-type="s-search-result"><h2 aria-label="AMD Ryzen 7 5800X3D Prozessor"><span>AMD Ryzen 7 5800X3D Prozessor</span></h2>
  <span class="a-price"><span class="a-offscreen">289,90&nbsp;€</span></span>
  <span class="a-price a-text-price"><span class="a-offscreen">Statt: 349,00&nbsp;€</span></span></div>
<div role="listitem" data-asin="B2" data-component-type="s-search-result" class="AdHolder"><h2 aria-label="Gesponsert: AMD Ryzen 7 5800X3D"></h2>
  <span class="a-price"><span class="a-offscreen">199,00&nbsp;€</span></span></div>
<div role="listitem" data-asin="B3" data-component-type="s-search-result"><h2><span>(Generalüberholt) AMD Ryzen 7 5800X3D</span></h2>
  <span class="a-price"><span class="a-offscreen">219,00&nbsp;€</span></span></div>
<div role="listitem" data-asin="B4" data-component-type="s-search-result"><h2><span>AMD Ryzen 7 5800X3D Tray</span></h2>
  <span class="a-price"><span class="a-offscreen">378,57 USD</span></span></div>
<div role="listitem" data-asin="B5" data-component-type="s-search-result"><h2><span>AMD Ryzen 7 5800X3D Box</span></h2></div>
</div>"#;
        assert_eq!(parse_results(html), vec![("AMD Ryzen 7 5800X3D Prozessor".to_string(), 289.9)]);
    }
}
