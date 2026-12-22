//! eBay.de: verkaufte, gebrauchte Artikel (tatsächlich erzielte Preise).

use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use std::sync::LazyLock;

pub fn sold_url(query: &str) -> String {
    let q: String = query.split_whitespace().collect::<Vec<_>>().join("+");
    // LH_Sold/LH_Complete = verkauft, LH_ItemCondition=3000 = gebraucht, _ipg = Treffer pro Seite
    format!("https://www.ebay.de/sch/i.html?_nkw={}&LH_Sold=1&LH_Complete=1&LH_ItemCondition=3000&_ipg=120&rt=nc", crate::kleinanzeigen::urlencode(&q).replace("%2B", "+"))
}

#[derive(Clone, Debug)]
pub struct SoldItem {
    pub title: String,
    pub price: f64,
    pub sold: String,
}

fn text_of(el: ElementRef) -> String {
    el.text().collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_eur(s: &str) -> Option<f64> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d{1,3}(?:\.\d{3})+|\d+),(\d{2})").unwrap());
    if s.contains(" bis ") || s.contains(" to ") {
        return None;
    }
    let c = RE.captures(s)?;
    format!("{}.{}", c[1].replace('.', ""), &c[2]).parse().ok()
}

/// Liest Treffer aus der Ergebnisliste (altes "s-item"- und neues "s-card"-Layout).
pub fn parse_sold(html: &str) -> Vec<SoldItem> {
    let doc = Html::parse_document(html);
    let items = Selector::parse("li.s-item, li.s-card, div.s-item, div.s-card").unwrap();
    let title_sel = Selector::parse(".s-item__title, .s-card__title, [role=heading]").unwrap();
    let price_sel = Selector::parse(".s-item__price, .s-card__price").unwrap();
    let sold_sel = Selector::parse(".s-item__caption--signal, .s-item__title--tagblock .POSITIVE, .s-card__caption, .s-item__caption, span.POSITIVE").unwrap();
    let mut out = Vec::new();
    for it in doc.select(&items) {
        let Some(t) = it.select(&title_sel).next() else { continue };
        let mut title = text_of(t);
        for p in ["Neues Angebot ", "New listing ", "Neues Angebot"] {
            if let Some(r) = title.strip_prefix(p) {
                title = r.to_string();
            }
        }
        title = title.replace("Wird in neuem Fenster oder Tab geöffnet", "").trim().to_string();
        if title.is_empty() || title.starts_with("Shop on eBay") || title.starts_with("Bei eBay einkaufen") {
            continue;
        }
        let Some(p) = it.select(&price_sel).next() else { continue };
        let Some(price) = parse_eur(&text_of(p)) else { continue };
        let sold = it.select(&sold_sel).map(text_of).find(|s| s.contains("Verkauft") || s.contains("Sold")).unwrap_or_default();
        out.push(SoldItem { title, price, sold });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eur() {
        assert_eq!(parse_eur("EUR 1.234,50"), Some(1234.5));
        assert_eq!(parse_eur("250,00 €"), Some(250.0));
        assert_eq!(parse_eur("EUR 20,00 bis EUR 30,00"), None);
    }

    #[test]
    fn layouts() {
        let html = r#"<ul>
          <li class="s-item"><div class="s-item__title"><span>Shop on eBay</span></div><span class="s-item__price">EUR 20,00</span></li>
          <li class="s-item"><div class="s-item__title"><span>Neues Angebot MSI RTX 3070 Gaming X Trio</span></div>
            <span class="s-item__price">EUR 289,00</span><span class="s-item__caption--signal POSITIVE">Verkauft 12. Dez 2026</span></li>
          <li class="s-card"><div class="s-card__title"><span>Zotac RTX 3070 Twin Edge</span></div>
            <div class="s-card__caption">Verkauft 11. Dez. 2026</div><span class="s-card__price">265,00 €</span></li>
        </ul>"#;
        let items = parse_sold(html);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "MSI RTX 3070 Gaming X Trio");
        assert_eq!(items[0].price, 289.0);
        assert_eq!(items[1].price, 265.0);
        assert!(items[1].sold.contains("Verkauft"));
    }
}
