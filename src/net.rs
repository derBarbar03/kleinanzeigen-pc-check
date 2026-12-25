//! HTTP-Abruf mit Pausen zwischen den Anfragen und Backoff, damit die Seiten nicht belastet werden.

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug)]
pub enum FetchError {
    /// Zugriff verweigert (403/Captcha) – längere Pause nötig
    Blocked(String),
    NotFound,
    Other(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::Blocked(_) => write!(f, "gesperrt"),
            FetchError::NotFound => write!(f, "nicht gefunden"),
            FetchError::Other(s) => write!(f, "{s}"),
        }
    }
}

/// Seite einer Bot-Prüfung (Captcha, Cloudflare, Akamai)? Geprüft wird nur der Anfang der Seite.
pub fn ist_pruefung(body: &str) -> bool {
    let head = body.get(..6000.min(body.len())).unwrap_or("").to_lowercase();
    PRUEFUNG.iter().any(|c| head.contains(c))
}

const PRUEFUNG: [&str; 9] = [
    "captcha",
    "access denied",
    "pardon our interruption",
    "enable javascript and cookies",
    "sichere verbindung wird überprüft",
    "just a moment",
    // Bot-Prüfung von Akamai, etwa bei Amazon
    "bm-verify",
    "triggerinterstitialchallenge",
    "api-services-support@amazon.com",
];

pub struct Fetcher {
    agent: ureq::Agent,
    /// Mindest- und Höchstpause zwischen zwei Anfragen (Sekunden)
    pub delay: Mutex<(f64, f64)>,
    last: Mutex<Option<Instant>>,
}

fn jitter(lo: f64, hi: f64) -> f64 {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    lo + (hi - lo).max(0.0) * (nanos as f64 / 1e9)
}

impl Fetcher {
    pub fn new(delay: (f64, f64)) -> Fetcher {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(25))
            .user_agent(UA)
            .try_proxy_from_env(true)
            .redirects(5)
            .build();
        Fetcher { agent, delay: Mutex::new(delay), last: Mutex::new(None) }
    }

    fn wait_turn(&self) {
        let (lo, hi) = *self.delay.lock().unwrap();
        let mut last = self.last.lock().unwrap();
        if let Some(t) = *last {
            let want = Duration::from_secs_f64(jitter(lo, hi));
            let elapsed = t.elapsed();
            if elapsed < want {
                std::thread::sleep(want - elapsed);
            }
        }
        *last = Some(Instant::now());
    }

    pub fn get(&self, url: &str) -> Result<String, FetchError> {
        self.get_with(url, &[])
    }

    /// POST mit Formulardaten, für Anmeldungen an offiziellen Schnittstellen (eBay-API). Ein Versuch;
    /// bei 4xx kommt die Antwort des Servers mit, etwa "invalid_client".
    pub fn post_form(&self, url: &str, headers: &[(&str, &str)], form: &[(&str, &str)]) -> Result<String, FetchError> {
        self.wait_turn();
        let mut req = self.agent.post(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        match req.send_form(form) {
            Ok(r) => r.into_string().map_err(|e| FetchError::Other(e.to_string())),
            Err(ureq::Error::Status(code, r)) => {
                let body = r.into_string().unwrap_or_default();
                Err(FetchError::Other(format!("HTTP {code} {}", body.chars().take(200).collect::<String>())))
            }
            Err(e) => Err(FetchError::Other(format!("nicht erreichbar, {e}"))),
        }
    }

    /// GET mit zusätzlichen Kopfzeilen, etwa `Authorization` für eine API oder die Währung als Cookie.
    pub fn get_with(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, FetchError> {
        let mut last_err = String::new();
        for attempt in 0..3u64 {
            self.wait_turn();
            let mut req = self
                .agent
                .get(url)
                .set("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,application/json;q=0.8,*/*;q=0.7")
                .set("Accept-Language", "de-DE,de;q=0.9,en;q=0.5");
            for (k, v) in headers {
                req = req.set(k, v);
            }
            let resp = req.call();
            match resp {
                Ok(r) => {
                    let body = r.into_string().map_err(|e| FetchError::Other(e.to_string()))?;
                    // Browser-Prüfungen (Captcha, Cloudflare bei Geizhals, Akamai bei Amazon) erkennen, nicht umgehen
                    if ist_pruefung(&body)
                        && !body.contains("data-adid")
                        && !body.contains("s-item")
                        && !body.contains("s-card")
                        && !body.contains("viewad")
                        && !body.contains("listview__")
                    {
                        return Err(FetchError::Blocked("Captcha".into()));
                    }
                    return Ok(body);
                }
                Err(ureq::Error::Status(code, _)) if code == 403 || code == 401 => {
                    return Err(FetchError::Blocked(format!("HTTP {code}")));
                }
                Err(ureq::Error::Status(404, _)) => return Err(FetchError::NotFound),
                // Zu viele Anfragen: nicht nachhaken, sondern als Sperre behandeln
                Err(ureq::Error::Status(429, _)) => return Err(FetchError::Blocked("HTTP 429".into())),
                // 503 mit Bot-Prüfung (etwa Amazon) ist eine Sperre, kein Serverfehler
                Err(ureq::Error::Status(503, r)) => {
                    if ist_pruefung(&r.into_string().unwrap_or_default()) {
                        return Err(FetchError::Blocked("HTTP 503".into()));
                    }
                    last_err = "HTTP 503".into();
                    std::thread::sleep(Duration::from_secs(20 * (attempt + 1)));
                }
                Err(ureq::Error::Status(code, _)) => {
                    last_err = format!("HTTP {code}");
                    std::thread::sleep(Duration::from_secs(20 * (attempt + 1)));
                }
                Err(e) => {
                    last_err = e.to_string();
                    std::thread::sleep(Duration::from_secs(8 * (attempt + 1)));
                }
            }
        }
        Err(FetchError::Other(format!("nicht erreichbar, {last_err}")))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pruefseiten_erkennen() {
        assert!(super::ist_pruefung("<html><title>Robot Check</title><form action=\"/errors/validateCaptcha\">"));
        assert!(super::ist_pruefung("<script>xhr.send(JSON.stringify({\"bm-verify\": \"AAQ\"}))</script>"));
        assert!(!super::ist_pruefung("<html><h1 id=\"viewad-title\">RTX 3070</h1></html>"));
    }
}
