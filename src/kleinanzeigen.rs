//! Kleinanzeigen: Suche (Kategorie PCs, Ort, Umkreis), Ergebnislisten und Anzeigenseiten auslesen.

use crate::net::Fetcher;
use regex::Regex;
use scraper::{ElementRef, Html, Node, Selector};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

pub const BASE: &str = "https://www.kleinanzeigen.de";
/// Kategorie "PC-Zubehör & Software": Einzelteile und Bundles
pub const TEILE_SLUG: &str = "s-pc-zubehoer-software";
pub const TEILE_ID: u32 = 225;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AdSummary {
    pub id: String,
    pub url: String,
    pub title: String,
    pub price_text: String,
    pub location: String,
    pub date_text: String,
    pub snippet: String,
    pub topad: bool,
    /// Verkäufer bietet Versand an ("Versand möglich")
    #[serde(default)]
    pub versand: bool,
    /// Aus der Suche nach Einzelteilen und Bundles
    #[serde(default)]
    pub teil: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AdDetail {
    pub title: String,
    pub price_text: String,
    pub description: String,
    pub location: String,
    pub date_text: String,
    pub details: Vec<(String, String)>,
    /// ungefähre Lage des Angebots (aus den Seiten-Metadaten)
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// Versand angeboten, aus den Seitendaten ("Versand":"ja")
    #[serde(default)]
    pub versand: bool,
    /// Zustand, den der Verkäufer gewählt hat, auf Deutsch: neu, sehr gut, gut, in Ordnung, defekt
    #[serde(default)]
    pub zustand: String,
    /// Gewerblicher Verkäufer ("Verkaeufer":"gewerblich"): selten ein Schnäppchen, dafür Gewährleistung
    #[serde(default)]
    pub haendler: bool,
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).unwrap()
}

pub(crate) fn text_of(el: ElementRef) -> String {
    let t: String = el.text().collect::<Vec<_>>().join(" ");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text mit Zeilenumbrüchen an <br>, <p>, <li>.
fn text_with_breaks(el: ElementRef) -> String {
    let mut out = String::new();
    for node in el.descendants() {
        match node.value() {
            Node::Text(t) => out.push_str(t),
            Node::Element(e) if matches!(e.name(), "br" | "p" | "li" | "div") => out.push('\n'),
            _ => {}
        }
    }
    let lines: Vec<String> = out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect();
    lines.join("\n")
}

/// "1.250 € VB" -> (Some(1250.0), true); "VB" -> (None, true); "Zu verschenken" -> (Some(0.0), false)
pub fn parse_price(text: &str) -> (Option<f64>, bool) {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{1,2}))?\s*(?:€|eur)").unwrap());
    let t = text.to_lowercase();
    let vb = t.contains("vb");
    if t.contains("verschenken") {
        return (Some(0.0), false);
    }
    match RE.captures(&t) {
        Some(c) => {
            let whole = c[1].replace('.', "");
            let v: f64 = format!("{}.{}", whole, c.get(2).map(|m| m.as_str()).unwrap_or("0")).parse().unwrap_or(0.0);
            (Some(v), vb)
        }
        None => (None, vb),
    }
}

pub fn search_url(category_slug: &str, category_id: u32, location_id: &str, radius_km: u32, page: u32) -> String {
    search_url_price(category_slug, category_id, location_id, radius_km, page, None)
}

/// Suche mit optionalem Preisbereich (von, bis; bis = None für "ab").
pub fn search_url_price(category_slug: &str, category_id: u32, location_id: &str, radius_km: u32, page: u32, price: Option<(u32, Option<u32>)>) -> String {
    let page_part = if page > 1 { format!("seite:{page}/") } else { String::new() };
    let price_part = match price {
        Some((lo, Some(hi))) => format!("preis:{lo}:{hi}/"),
        Some((lo, None)) => format!("preis:{lo}:/"),
        None => String::new(),
    };
    format!("{BASE}/{category_slug}/anzeige:angebote/{price_part}{page_part}c{category_id}l{location_id}r{radius_km}")
}

/// Gesamtzahl der Treffer ("1 - 25 von 1.575").
pub fn parse_total(html: &str) -> Option<usize> {
    static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+\s*-\s*\d+\s+von\s+([\d.]+)").unwrap());
    let text = TAGS.replace_all(html, " ");
    RE.captures(&text).and_then(|c| c[1].replace('.', "").parse().ok())
}

/// Kleinanzeigen zeigt höchstens 50 Seiten à 25 Anzeigen.
pub const MAX_RESULTS: usize = 1250;

/// Bundesweite Suche in "PC-Zubehör & Software" nach einem Begriff, nur Angebote mit Versand, neueste zuerst.
/// Für Einzelteile: Die werden meist verschickt, der Umkreis spielt dann keine Rolle.
pub fn versand_suche_url(begriff: &str) -> String {
    format!("{BASE}/{TEILE_SLUG}/anzeige:angebote/{}/k0c{TEILE_ID}+pc_zubehoer_software.versand_s:ja", slug(begriff))
}

/// Bundesweite Suche in "PC-Zubehör & Software" (c225), nur Angebote.
pub fn market_search_url(query: &str) -> String {
    market_search_url_page(query, 1)
}

pub fn market_search_url_page(query: &str, page: u32) -> String {
    let page_part = if page > 1 { format!("seite:{page}/") } else { String::new() };
    format!("{BASE}/s-pc-zubehoer-software/anzeige:angebote/{page_part}{}/k0c225", slug(query))
}

pub fn slug(q: &str) -> String {
    let mut s = String::new();
    let mut dash = false;
    let q = q.to_lowercase().replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss");
    for ch in q.chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch);
            dash = false;
        } else if !dash && !s.is_empty() {
            s.push('-');
            dash = true;
        }
    }
    s.trim_end_matches('-').to_string()
}

/// "71083 Herrenberg" -> ("8097", "71083 - Herrenberg") über die Orts-Vorschläge der Seite.
pub fn resolve_location(fetcher: &Fetcher, query: &str) -> Result<(String, String), String> {
    let url = format!("{BASE}/s-ort-empfehlungen.json?query={}", urlencode(query));
    let raw = fetcher.get(&url).map_err(|e| e.to_string())?;
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&raw).map_err(|e| format!("Ortsantwort unlesbar: {e}"))?;
    let norm = |s: &str| s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>();
    let q: Vec<String> = norm(query).split_whitespace().map(String::from).collect();
    let mut best: Option<(usize, String, String)> = None;
    for (k, v) in map {
        let id = k.trim_start_matches('_').to_string();
        if id == "0" || !id.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let name = v.as_str().unwrap_or("").to_string();
        let words: Vec<String> = norm(&name).split_whitespace().map(String::from).collect();
        let score = q.iter().filter(|w| words.contains(w)).count();
        if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
            best = Some((score, id, name));
        }
    }
    best.map(|(_, id, name)| (id, name)).ok_or_else(|| format!("Ort nicht gefunden: {query}"))
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

static PRICE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\d[\d.]*(,\d+)?\s*€(\s*VB)?|VB|Zu verschenken)$").unwrap());
static DATE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(Heute|Gestern|\d{2}\.\d{2}\.\d{4})").unwrap());
static PLZ_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{5}\s").unwrap());
static KM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\(.*km\)$").unwrap());

pub fn parse_search_results(html: &str) -> Vec<AdSummary> {
    let doc = Html::parse_document(html);
    let s_art = sel("article[data-adid]");
    let s_title = sel("h2 a, h3 a, a.ellipsis");
    let s_p = sel("p");
    let s_span = sel("span");
    let s_ld = sel(r#"script[type="application/ld+json"]"#);
    let s_old_price = sel(".aditem-main--middle--price-shipping--price");
    let s_old_loc = sel(".aditem-main--top--left");
    let s_old_date = sel(".aditem-main--top--right");
    let mut out = Vec::new();
    for art in doc.select(&s_art) {
        let id = art.value().attr("data-adid").unwrap_or("").to_string();
        let a = art.select(&s_title).next();
        let href = art.value().attr("data-href").map(String::from).or_else(|| a.and_then(|a| a.value().attr("href").map(String::from))).unwrap_or_default();
        if id.is_empty() || href.is_empty() {
            continue;
        }
        let ld: serde_json::Value = art
            .select(&s_ld)
            .next()
            .and_then(|s| serde_json::from_str(&s.text().collect::<String>()).ok())
            .unwrap_or(serde_json::Value::Null);
        let texts: Vec<String> = art.select(&s_p).map(text_of).collect();
        let mut price = texts.iter().find(|t| PRICE_RE.is_match(t)).cloned().unwrap_or_default();
        let spans: Vec<String> = art.select(&s_span).map(text_of).collect();
        let mut location = String::new();
        if let Some(i) = spans.iter().position(|t| PLZ_RE.is_match(t)) {
            location = spans[i].clone();
            if let Some(km) = spans.get(i + 1).filter(|s| KM_RE.is_match(s)) {
                location = format!("{location} {km}");
            }
        }
        let mut date = spans.iter().find(|t| DATE_RE.is_match(t)).cloned().unwrap_or_default();
        if price.is_empty() {
            price = art.select(&s_old_price).next().map(text_of).unwrap_or_default();
        }
        if location.is_empty() {
            location = art.select(&s_old_loc).next().map(text_of).unwrap_or_default();
        }
        if date.is_empty() {
            date = art.select(&s_old_date).next().map(text_of).unwrap_or_default();
        }
        let title = a.map(text_of).filter(|t| !t.is_empty()).unwrap_or_else(|| ld["title"].as_str().unwrap_or("").to_string());
        let snippet = ld["description"].as_str().map(String::from).unwrap_or_else(|| texts.iter().find(|t| t.len() > 40).cloned().unwrap_or_default());
        out.push(AdSummary {
            id,
            url: if href.starts_with("http") { href } else { format!("{BASE}{href}") },
            title,
            price_text: price,
            location,
            topad: date.is_empty(),
            date_text: date,
            snippet,
            versand: art.text().collect::<String>().contains("Versand möglich"),
            teil: false,
        });
    }
    out
}

pub fn parse_ad_page(html: &str) -> AdDetail {
    let doc = Html::parse_document(html);
    let one = |s: &str| doc.select(&sel(s)).next();
    let meta = |p: &str| doc.select(&sel(&format!(r#"meta[property="{p}"]"#))).next().and_then(|m| m.value().attr("content").map(String::from)).unwrap_or_default();
    let mut title = one("#viewad-title").map(text_of).unwrap_or_default();
    if title.is_empty() {
        title = meta("og:title");
    }
    for prefix in ["Reserviert • ", "Gelöscht • ", "Verkauft • "] {
        if let Some(rest) = title.strip_prefix(prefix) {
            title = rest.to_string();
        }
    }
    let description = one("#viewad-description-text").map(text_with_breaks).unwrap_or_else(|| meta("og:description"));
    let mut details = Vec::new();
    for li in doc.select(&sel("li.addetailslist--detail")) {
        let val = li.select(&sel(".addetailslist--detail--value")).next().map(text_of).unwrap_or_default();
        let all = text_of(li);
        let key = all.strip_suffix(&val).unwrap_or(&all).trim().to_string();
        details.push((key, val));
    }
    AdDetail {
        lat: meta("og:latitude").parse().ok(),
        lon: meta("og:longitude").parse().ok(),
        title,
        price_text: one("#viewad-price").map(text_of).unwrap_or_default(),
        description,
        location: one("#viewad-locality").map(text_of).unwrap_or_default(),
        date_text: one("#viewad-extra-info span").map(text_of).unwrap_or_default(),
        details,
        versand: html.contains(r#""Versand":"ja""#),
        zustand: zustand_aus_seite(html),
        haendler: html.contains(r#""Verkaeufer":"gewerblich""#),
    }
}

/// Zustand aus den Seitendaten ("Zustand":"like_new") als deutscher Text, leer, wenn keiner angegeben ist
pub fn zustand_aus_seite(html: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""Zustand":"([a-z_]+)""#).unwrap());
    let Some(code) = RE.captures(html).map(|c| c[1].to_string()) else { return String::new() };
    match code.as_str() {
        "new" => "neu".into(),
        "like_new" => "sehr gut".into(),
        "ok" | "good" => "gut".into(),
        "alright" => "in Ordnung".into(),
        "defect" => "defekt".into(),
        _ => code.replace('_', " "),
    }
}

/// Ist die Anzeige weg? Kleinanzeigen leitet gelöschte Anzeigen auf die Suche der Kategorie um: Die Seite enthält
/// dann Suchtreffer, aber keine Anzeige. Andere unerwartete Seiten zählen nicht als weg.
pub fn anzeige_weg(html: &str) -> bool {
    !html.contains("viewad-title") && html.contains("data-adid")
}

/// Liegt die Anzeige in "PC-Zubehör & Software"? Die Kategorie steht in der Adresse: ".../3607067249-225-9268"
pub fn ist_teile_url(url: &str) -> bool {
    url.contains(&format!("-{TEILE_ID}-"))
}

/// Mittelpunkt des Suchorts aus der Ergebnisseite ("lat":"48.5879","lon":"8.8793").
pub fn parse_search_center(html: &str) -> Option<(f64, f64)> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""lat":"(\d{1,2}\.\d+)","lon":"(\d{1,3}\.\d+)""#).unwrap());
    let c = RE.captures(html)?;
    Some((c[1].parse().ok()?, c[2].parse().ok()?))
}

/// Anzeigen-ID aus einem Kleinanzeigen-Link ("…/s-anzeige/titel/3605798768-228-8209") oder einer reinen ID.
pub fn parse_ad_id(input: &str) -> Option<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:/s-anzeige/[^/?#]*/|^\s*)(\d{8,12})(?:[-?#/]|\s*$)").unwrap());
    let s = input.trim();
    if s.starts_with("http") && !s.contains("kleinanzeigen.de") {
        return None;
    }
    RE.captures(s).map(|c| c[1].to_string())
}

/// Link für eine Anzeige normalisieren (Tracking-Parameter entfernen).
pub fn normalize_ad_url(input: &str) -> Option<String> {
    let s = input.trim();
    let id = parse_ad_id(s)?;
    if s.contains("/s-anzeige/") {
        let base = s.split(['?', '#']).next().unwrap_or(s);
        let base = base.replace("http://", "https://").replace("https://kleinanzeigen.de", BASE).replace("https://m.kleinanzeigen.de", BASE);
        return Some(if base.starts_with("http") { base } else { format!("https://{base}") });
    }
    Some(format!("{BASE}/s-anzeige/{id}"))
}

/// Entfernung aus der Ergebnisliste ("72184 Eutingen (16 km)" -> 16.0); Kleinanzeigen misst ab dem Suchort.
pub fn list_km(location: &str) -> Option<f64> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\((?:ca\.\s*)?(\d{1,3})\s*km\)").unwrap());
    RE.captures(location).and_then(|c| c[1].parse().ok())
}

#[cfg(test)]
mod tests {
    #[test]
    fn versand_und_kategorie_der_anzeige() {
        let html = r#"<html><script>var x = {"Art":"grafikkarten","Zustand":"like_new","Versand":"ja"};</script><h1 id="viewad-title">RTX 3070 Ti</h1></html>"#;
        assert!(parse_ad_page(html).versand);
        assert_eq!(parse_ad_page(html).zustand, "sehr gut");
        assert!(!parse_ad_page(html).haendler);
        assert!(parse_ad_page(r#"<html>{"Verkaeufer":"gewerblich"}<h1 id="viewad-title">x</h1></html>"#).haendler);
        assert_eq!(zustand_aus_seite(r#"{"Zustand":"defect"}"#), "defekt");
        assert_eq!(zustand_aus_seite("<html></html>"), "");
        assert!(!parse_ad_page("<html><h1 id=\"viewad-title\">PC</h1></html>").versand);
        assert!(ist_teile_url("https://www.kleinanzeigen.de/s-anzeige/rtx-3070-ti/3607067249-225-9268"));
        assert!(!anzeige_weg(html));
        assert!(anzeige_weg(r#"<html><article class="aditem" data-adid="1">RTX</article></html>"#));
        assert!(!anzeige_weg("<html>Wartungsarbeiten</html>"), "nur mit Beweis als weg");
        assert!(!ist_teile_url("https://www.kleinanzeigen.de/s-anzeige/gaming-pc/3605798768-228-8209"));
    }

    #[test]
    fn versand_suche() {
        assert_eq!(
            versand_suche_url("RTX 3080"),
            "https://www.kleinanzeigen.de/s-pc-zubehoer-software/anzeige:angebote/rtx-3080/k0c225+pc_zubehoer_software.versand_s:ja"
        );
    }

    #[test]
    fn versand_aus_der_suche() {
        let html = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/search_2026.html")).unwrap();
        let items = parse_search_results(&html);
        assert!(items.iter().any(|i| i.versand), "eine Anzeige mit Versand möglich");
        assert!(items.iter().any(|i| !i.versand));
    }

    use super::*;

    #[test]
    fn prices() {
        assert_eq!(parse_price("1.250 € VB"), (Some(1250.0), true));
        assert_eq!(parse_price("450 €"), (Some(450.0), false));
        assert_eq!(parse_price("VB"), (None, true));
        assert_eq!(parse_price("Zu verschenken"), (Some(0.0), false));
        assert_eq!(parse_price("99,50 €"), (Some(99.5), false));
    }

    #[test]
    fn urls() {
        assert_eq!(search_url("s-pcs", 228, "8097", 35, 1), "https://www.kleinanzeigen.de/s-pcs/anzeige:angebote/c228l8097r35");
        assert!(search_url("s-pcs", 228, "8097", 35, 2).contains("/seite:2/"));
        assert!(market_search_url("RTX 3060 Ti").ends_with("/rtx-3060-ti/k0c225"));
    }

    #[test]
    fn search_page_2026_layout() {
        let html = include_str!("../tests/fixtures/search_2026.html");
        let items = parse_search_results(html);
        assert_eq!(items.len(), 2);
        assert!(items[0].topad && items[0].price_text == "490 € VB" && items[0].location == "72184 Eutingen (16 km)");
        assert_eq!(items[1].date_text, "Heute, 15:20");
        assert_eq!(items[1].price_text, "499 €");
        assert!(items[1].url.ends_with("3000000002-228-8209"));
    }

    #[test]
    fn search_page_old_layout() {
        let items = parse_search_results(include_str!("../tests/fixtures/search.html"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].price_text, "1.050 € VB");
        assert!(items[1].location.contains("Holzgerlingen"));
    }

    #[test]
    fn ids_and_center() {
        assert_eq!(parse_ad_id("https://www.kleinanzeigen.de/s-anzeige/gaming-pc-rx-6600/3605798768-228-8209?utm=x").as_deref(), Some("3605798768"));
        assert_eq!(parse_ad_id("3605798768").as_deref(), Some("3605798768"));
        assert_eq!(parse_ad_id("https://www.ebay.de/itm/3605798768"), None);
        assert_eq!(
            normalize_ad_url("https://www.kleinanzeigen.de/s-anzeige/gaming-pc/3605798768-228-8209?utm_source=app").as_deref(),
            Some("https://www.kleinanzeigen.de/s-anzeige/gaming-pc/3605798768-228-8209")
        );
        assert_eq!(parse_search_center(r#"x,"lat":"48.5879","lon":"8.8793","radius":"38.53""#), Some((48.5879, 8.8793)));
        assert_eq!(list_km("72184 Eutingen (16 km)"), Some(16.0));
        assert_eq!(list_km("70563 Vaihingen (ca. 20 km)"), Some(20.0));
        assert_eq!(parse_total("<span>1 - 25</span> von <b>1.575</b> Ergebnissen"), Some(1575));
        assert_eq!(
            search_url_price("s-pcs", 228, "8097", 35, 2, Some((151, None))),
            "https://www.kleinanzeigen.de/s-pcs/anzeige:angebote/preis:151:/seite:2/c228l8097r35"
        );
        assert!(search_url_price("s-pcs", 228, "8097", 35, 1, Some((0, Some(150)))).contains("/preis:0:150/c228"));
    }

    #[test]
    fn ad_page() {
        let html = include_str!("../tests/fixtures/ad.html");
        let ad = parse_ad_page(html);
        assert_eq!(ad.title, "Gaming PC Ryzen 5 5600X RTX 3070");
        assert_eq!(ad.description.lines().collect::<Vec<_>>(), vec!["CPU: AMD Ryzen 5 5600X", "Grafikkarte: RTX 3070", "RAM: 16GB DDR4"]);
        assert_eq!(ad.details, vec![("Art".to_string(), "PCs".to_string())]);
        assert_eq!(ad.date_text, "22.12.2026");
        assert_eq!(ad.price_text, "1.050 € VB");
        assert_eq!((ad.lat, ad.lon), (Some(48.6851), Some(9.0118)));
    }
}
