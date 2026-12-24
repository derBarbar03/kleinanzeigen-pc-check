//! Geizhals.de: günstigste Neupreise je Produkt, als Obergrenze für Gebrauchtwerte.
//!
//! Geizhals schützt sich mit einer Browser-Prüfung. Kommt sie, gilt die Abfrage als gesperrt
//! und Geizhals pausiert bis zum nächsten Start. Die Prüfung wird nicht umgangen.

use crate::kleinanzeigen::{text_of, urlencode};
use scraper::{Html, Selector};

/// Produktsuche, nur Angebote aus Deutschland.
pub fn search_url(query: &str) -> String {
    let q: String = query.split_whitespace().collect::<Vec<_>>().join("+");
    format!("https://geizhals.de/?fs={}&hloc=de", urlencode(&q).replace("%2B", "+"))
}

/// Deutscher Preis: "€ 1.082,00", "ab € 299,-", "289,90 €".
pub fn parse_price(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let amount: String = text[start..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
    let amount = amount.trim_end_matches(['-', '.', ',']);
    amount.replace('.', "").replace(',', ".").parse().ok()
}

/// Produktname und niedrigster Preis je Treffer der Ergebnisliste.
/// Führt die Suche direkt auf eine Produktseite, gilt deren Name und niedrigster Preis.
pub fn parse_results(html: &str) -> Vec<(String, f64)> {
    let doc = Html::parse_document(html);
    let sel = |s: &str| Selector::parse(s).unwrap();
    // Listen- und Kachelansicht; Geizhals ändert das Markup gelegentlich, daher mehrere Varianten
    let items = sel(".listview__item, .galleryview__item, .productlist__product");
    let name = sel(".listview__name-link, .galleryview__name-link, .productlist__link, [class*=name-link]");
    let price = sel(".listview__price .price, .galleryview__price .price, .productlist__price .price, .price, .gh_price");
    let mut out = Vec::new();
    for it in doc.select(&items) {
        let Some(n) = it.select(&name).next() else { continue };
        let title = text_of(n);
        let Some(p) = it.select(&price).find_map(|p| parse_price(&text_of(p))) else { continue };
        if !title.is_empty() {
            out.push((title, p));
        }
    }
    if out.is_empty() {
        if let (Some(h1), Some(low)) = (doc.select(&sel("h1")).next().map(text_of), low_price(html)) {
            if !h1.is_empty() {
                out.push((h1, low));
            }
        }
    }
    out
}

/// Niedrigster Preis einer Produktseite aus den eingebetteten Produktdaten ("lowPrice").
fn low_price(html: &str) -> Option<f64> {
    html.match_indices("lowPrice")
        .filter_map(|(i, k)| {
            let v = html[i + k.len()..].trim_start_matches(['"', '\'', ':', ' ']);
            let end = v.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(v.len());
            v[..end].parse().ok()
        })
        .min_by(f64::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract::extract;
    use crate::market::{query_for, title_matches};

    #[test]
    fn prices() {
        assert_eq!(parse_price("ab € 289,00"), Some(289.0));
        assert_eq!(parse_price("€ 1.082,00"), Some(1082.0));
        assert_eq!(parse_price("ab € 299,-"), Some(299.0));
        assert_eq!(parse_price("kein Preis"), None);
    }

    #[test]
    fn list_and_product_page() {
        let list = std::fs::read_to_string("tests/fixtures/geizhals_list.html").unwrap();
        let r = parse_results(&list);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0], ("MSI GeForce RTX 4060 Ventus 2X Black 8G OC, 8GB GDDR6, HDMI, 3x DP (V516-004R)".to_string(), 289.0));
        assert_eq!(r[2].1, 1082.0);
        let page = r#"<html><h1>AMD Ryzen 7 5700X, 8C/16T, 3.40-4.60GHz, boxed ohne Kühler</h1>
            <script type="application/ld+json">{"@type":"Product","offers":{"lowPrice":"139.90","highPrice":"180.00"}}</script></html>"#;
        assert_eq!(parse_results(page), vec![("AMD Ryzen 7 5700X, 8C/16T, 3.40-4.60GHz, boxed ohne Kühler".to_string(), 139.9)]);
        assert!(parse_results("<html><title>Sichere Verbindung wird überprüft</title></html>").is_empty());
    }

    /// Typische Geizhals-Produktnamen müssen zur Suchanfrage passen, Verwandte nicht.
    #[test]
    fn product_names_match() {
        let q = |text: &str| query_for(&extract("PC", text).parts[0]).unwrap();
        let gpu = q("RTX 4060");
        assert!(title_matches(&gpu.matcher, "MSI GeForce RTX 4060 Ventus 2X Black 8G OC, 8GB GDDR6, HDMI, 3x DP (V516-004R)"));
        assert!(!title_matches(&gpu.matcher, "ASUS Dual GeForce RTX 4060 Ti OC, 8GB GDDR6, HDMI, 3x DP (90YV0J49-M0NA00)"));
        assert!(!title_matches(&gpu.matcher, "Captiva Advanced Gaming I81-213, Ryzen 5 5600, 32GB RAM, 1TB SSD, GeForce RTX 4060"));
        let board = q("Mainboard: MSI B550-A Pro");
        assert!(title_matches(&board.matcher, "MSI B550-A PRO (7C56-002R)"));
        let cpu = q("Ryzen 7 5700X");
        assert!(title_matches(&cpu.matcher, "AMD Ryzen 7 5700X, 8C/16T, 3.40-4.60GHz, boxed ohne Kühler (100-100000926WOF)"));
        assert!(!title_matches(&cpu.matcher, "AMD Ryzen 7 5700X3D, 8C/16T, 3.00-4.10GHz, boxed ohne Kühler (100-100001503WOF)"));
        let ram = q("RAM: 32GB DDR4");
        assert!(title_matches(&ram.matcher, "Kingston FURY Beast DIMM Kit 32GB, DDR4-3200, CL16-18-18 (KF432C16BBK2/32)"));
        assert!(!title_matches(&ram.matcher, "Kingston FURY Beast DIMM Kit 32GB, DDR5-6000, CL36-38-38 (KF560C36BBEK2-32)"));
        let ssd = q("SSD: 1TB NVMe");
        assert!(title_matches(&ssd.matcher, "Samsung SSD 990 PRO 1TB, M.2 / NVMe 2.0 / PCIe 4.0 x4 (MZ-V9P1T0BW)"));
        assert!(!title_matches(&ssd.matcher, "Samsung SSD 990 PRO 2TB, M.2 / NVMe 2.0 / PCIe 4.0 x4 (MZ-V9P2T0BW)"));
    }
}
