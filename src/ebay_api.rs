//! eBay über die offizielle Browse API, mit einem eigenen kostenlosen Schlüssel von developer.ebay.com.
//!
//! Die Browse API liefert aktuelle Angebote, keine verkauften Artikel. Gezählt werden gebrauchte Artikel
//! mit Sofortkauf aus Deutschland, also Angebotspreise wie bei Kleinanzeigen. Die Seite mit verkauften
//! Artikeln bleibt die erste Wahl; sperrt eBay sie, springt die API ein.

use crate::kleinanzeigen::urlencode;
use crate::net::{FetchError, Fetcher};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const TOKEN_URL: &str = "https://api.ebay.com/identity/v1/oauth2/token";
const SCOPE: &str = "https://api.ebay.com/oauth/api_scope";

pub struct EbayApi {
    pub app_id: String,
    cert_id: String,
    token: Mutex<Option<(String, Instant)>>,
}

/// Anfrage für gebrauchte Sofortkauf-Artikel aus Deutschland auf ebay.de
pub fn search_url(query: &str) -> String {
    let filter = "conditionIds:{3000},buyingOptions:{FIXED_PRICE},itemLocationCountry:DE";
    format!("https://api.ebay.com/buy/browse/v1/item_summary/search?q={}&filter={}&limit=100", urlencode(query), urlencode(filter))
}

/// Base64 für die Anmeldung mit App-ID und Cert-ID
pub fn base64(daten: &[u8]) -> String {
    const Z: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in daten.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(Z[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Zugangsschlüssel und Gültigkeit in Sekunden aus der Antwort der Anmeldung
pub fn parse_token(json: &str) -> Option<(String, u64)> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    Some((v["access_token"].as_str()?.to_string(), v["expires_in"].as_u64().unwrap_or(7200)))
}

/// Titel und Preis je Angebot, nur Euro
pub fn parse_search(json: &str) -> Vec<(String, f64)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let Some(items) = v["itemSummaries"].as_array() else { return Vec::new() };
    items
        .iter()
        .filter(|it| it["price"]["currency"].as_str() == Some("EUR"))
        .filter_map(|it| Some((it["title"].as_str()?.to_string(), it["price"]["value"].as_str()?.parse::<f64>().ok()?)))
        .collect()
}

/// Verständliche Meldung zu einem Fehler der Anmeldung
fn fehlertext(e: &FetchError) -> String {
    let s = e.to_string();
    if s.contains("invalid_client") || s.contains("HTTP 401") {
        "App-ID oder Cert-ID falsch".into()
    } else if s.contains("nicht erreichbar") {
        "api.ebay.com nicht erreichbar".into()
    } else {
        s
    }
}

impl EbayApi {
    /// `None`, solange App-ID oder Cert-ID fehlt
    pub fn new(app_id: &str, cert_id: &str) -> Option<EbayApi> {
        let (a, c) = (app_id.trim(), cert_id.trim());
        (!a.is_empty() && !c.is_empty()).then(|| EbayApi { app_id: a.to_string(), cert_id: c.to_string(), token: Mutex::new(None) })
    }

    pub fn gleich(&self, app_id: &str, cert_id: &str) -> bool {
        self.app_id == app_id.trim() && self.cert_id == cert_id.trim()
    }

    fn token(&self, f: &Fetcher) -> Result<String, String> {
        if let Some((t, bis)) = self.token.lock().unwrap().as_ref() {
            if Instant::now() < *bis {
                return Ok(t.clone());
            }
        }
        let basic = format!("Basic {}", base64(format!("{}:{}", self.app_id, self.cert_id).as_bytes()));
        let body = f
            .post_form(TOKEN_URL, &[("Authorization", &basic)], &[("grant_type", "client_credentials"), ("scope", SCOPE)])
            .map_err(|e| fehlertext(&e))?;
        let (t, sek) = parse_token(&body).ok_or("Antwort von eBay unverständlich")?;
        // Eine Minute vor Ablauf neu anmelden
        *self.token.lock().unwrap() = Some((t.clone(), Instant::now() + Duration::from_secs(sek.saturating_sub(60))));
        Ok(t)
    }

    /// Gebrauchte Sofortkauf-Angebote zur Suche
    pub fn search(&self, f: &Fetcher, query: &str) -> Result<Vec<(String, f64)>, String> {
        for versuch in 0..2 {
            let t = self.token(f)?;
            let auth = format!("Bearer {t}");
            match f.get_with(&search_url(query), &[("Authorization", &auth), ("X-EBAY-C-MARKETPLACE-ID", "EBAY_DE"), ("Accept", "application/json")]) {
                Ok(body) => return Ok(parse_search(&body)),
                // Abgelaufener Zugang: einmal neu anmelden
                Err(FetchError::Blocked(_)) if versuch == 0 => *self.token.lock().unwrap() = None,
                Err(e) => return Err(fehlertext(&e)),
            }
        }
        Err("eBay-API verweigert".into())
    }

    /// Schlüssel prüfen: anmelden und eine Suche abschicken. Gibt die Zahl der Treffer zurück.
    pub fn testen(&self, f: &Fetcher) -> Result<usize, String> {
        *self.token.lock().unwrap() = None;
        self.search(f, "rtx 3060").map(|v| v.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_wie_ueblich() {
        assert_eq!(base64(b"app:cert"), "YXBwOmNlcnQ=");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"abc"), "YWJj");
        assert_eq!(base64(b"a"), "YQ==");
    }

    #[test]
    fn antworten_lesen() {
        assert_eq!(
            parse_token(r#"{"access_token":"v^1.1#i^1","expires_in":7200,"token_type":"Application Access Token"}"#),
            Some(("v^1.1#i^1".to_string(), 7200))
        );
        assert_eq!(parse_token(r#"{"error":"invalid_client","error_description":"client authentication failed"}"#), None);
        let json = r#"{"total":2,"itemSummaries":[
            {"itemId":"v1|1|0","title":"MSI GeForce RTX 3060 Ventus 2X 12G","price":{"value":"199.00","currency":"EUR"},"conditionId":"3000"},
            {"itemId":"v1|2|0","title":"RTX 3060 aus der Schweiz","price":{"value":"210.00","currency":"CHF"}},
            {"itemId":"v1|3|0","title":"Gigabyte RTX 3060 Gaming OC","price":{"value":"215.5","currency":"EUR"}}]}"#;
        assert_eq!(parse_search(json), vec![("MSI GeForce RTX 3060 Ventus 2X 12G".to_string(), 199.0), ("Gigabyte RTX 3060 Gaming OC".to_string(), 215.5)]);
        assert!(parse_search(r#"{"total":0}"#).is_empty());
        assert!(search_url("rtx 3060").contains("filter=conditionIds%3A%7B3000%7D%2CbuyingOptions%3A%7BFIXED_PRICE%7D%2CitemLocationCountry%3ADE"), "{}", search_url("rtx 3060"));
    }

    #[test]
    fn ohne_schluessel_keine_api() {
        assert!(EbayApi::new("", "x").is_none());
        assert!(EbayApi::new("app", " ").is_none());
        assert!(EbayApi::new(" app ", "cert").unwrap().gleich("app", "cert"));
    }
}
