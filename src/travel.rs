//! Fahrt zum Angebot: Strecke, Dauer und Kosten für Hin- und Rückfahrt.
//!
//! Strecke und Dauer kommen vom freien OSRM-Routingdienst (OpenStreetMap-Daten). Ist er nicht erreichbar,
//! wird aus der Luftlinie geschätzt (× 1,3 Umwegfaktor, 60 km/h im Schnitt) und das so gekennzeichnet.

use crate::net::{FetchError, Fetcher};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Travel {
    /// einfache Strecke in km
    pub km: f64,
    /// einfache Fahrtdauer in Minuten
    pub minutes: f64,
    /// true = per Straßen-Routing berechnet, false = aus der Luftlinie geschätzt
    pub routed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TravelSettings {
    pub enabled: bool,
    pub use_routing: bool,
    /// Verbrauch in Litern pro 100 km
    pub consumption_l_100km: f64,
    /// Spritpreis in Euro pro Liter
    pub fuel_price_eur_l: f64,
    /// weitere Kosten pro km (Verschleiß), Standard 0
    pub extra_eur_km: f64,
    /// eigener Startpunkt; leer = Mittelpunkt des Suchorts
    pub home_lat: Option<f64>,
    pub home_lon: Option<f64>,
}

impl Default for TravelSettings {
    fn default() -> Self {
        TravelSettings { enabled: true, use_routing: true, consumption_l_100km: 7.0, fuel_price_eur_l: 1.75, extra_eur_km: 0.0, home_lat: None, home_lon: None }
    }
}

impl TravelSettings {
    pub fn cost_per_km(&self) -> f64 {
        self.consumption_l_100km / 100.0 * self.fuel_price_eur_l + self.extra_eur_km
    }
    /// Kosten für Hin- und Rückfahrt
    pub fn round_trip_cost(&self, t: &Travel) -> f64 {
        2.0 * t.km * self.cost_per_km()
    }
}

/// Luftlinie in km.
pub fn haversine(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la1, lo1, la2, lo2) = (a.0.to_radians(), a.1.to_radians(), b.0.to_radians(), b.1.to_radians());
    let h = ((la2 - la1) / 2.0).sin().powi(2) + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().asin()
}

/// Schätzung aus der Luftlinie.
fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

pub fn estimate(air_km: f64) -> Travel {
    let km = air_km * 1.3;
    Travel { km: round1(km), minutes: round1(km / 60.0 * 60.0 + 3.0), routed: false }
}

pub fn osrm_url(from: (f64, f64), to: (f64, f64)) -> String {
    format!("https://router.project-osrm.org/route/v1/driving/{:.5},{:.5};{:.5},{:.5}?overview=false", from.1, from.0, to.1, to.0)
}

pub fn parse_osrm(body: &str) -> Option<Travel> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    if v["code"].as_str() != Some("Ok") {
        return None;
    }
    let r = &v["routes"][0];
    Some(Travel { km: round1(r["distance"].as_f64()? / 1000.0), minutes: round1(r["duration"].as_f64()? / 60.0), routed: true })
}

/// Cache-Schlüssel: Ziel auf ca. 100 m gerundet (viele Anzeigen teilen sich den Postleitzahl-Mittelpunkt).
pub fn route_key(from: (f64, f64), to: (f64, f64)) -> String {
    format!("{:.3},{:.3}>{:.3},{:.3}", from.0, from.1, to.0, to.1)
}

pub struct Router {
    fetcher: Fetcher,
    blocked: std::sync::atomic::AtomicBool,
}

impl Router {
    pub fn new() -> Router {
        // OSRM-Demoserver: höchstens eine Anfrage pro Sekunde
        Router { fetcher: Fetcher::new((1.1, 1.6)), blocked: std::sync::atomic::AtomicBool::new(false) }
    }

    /// Strecke per Routing, sonst Schätzung aus der Luftlinie.
    pub fn route(&self, from: (f64, f64), to: (f64, f64), use_routing: bool) -> Travel {
        if use_routing && !self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
            match self.fetcher.get(&osrm_url(from, to)) {
                Ok(body) => {
                    if let Some(t) = parse_osrm(&body) {
                        return t;
                    }
                }
                Err(FetchError::Blocked(_)) => self.blocked.store(true, std::sync::atomic::Ordering::SeqCst),
                Err(_) => {}
            }
        }
        estimate(haversine(from, to))
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}

pub fn fmt_minutes(m: f64) -> String {
    let m = m.round() as i64;
    if m >= 60 {
        format!("{} h {:02} min", m / 60, m % 60)
    } else {
        format!("{m} min")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_and_cost() {
        // Herrenberg -> Böblingen ca. 18 km Luftlinie
        let d = haversine((48.5879, 8.8793), (48.6833, 9.0115));
        assert!((14.0..20.0).contains(&d), "{d}");
        let t = estimate(d);
        assert!(!t.routed && t.km > d);
        let s = TravelSettings::default();
        let cost = s.round_trip_cost(&Travel { km: 20.0, minutes: 20.0, routed: true });
        assert!((cost - 4.9).abs() < 0.01, "{cost}");
        assert_eq!(fmt_minutes(75.4), "1 h 15 min");
    }

    #[test]
    fn osrm_parsing() {
        let body = r#"{"code":"Ok","routes":[{"distance":23456.7,"duration":1500.0,"legs":[]}],"waypoints":[]}"#;
        let t = parse_osrm(body).unwrap();
        assert!((t.km - 23.5).abs() < 0.01 && (t.minutes - 25.0).abs() < 0.01 && t.routed);
        assert!(parse_osrm(r#"{"code":"NoRoute"}"#).is_none());
        assert!(osrm_url((48.5879, 8.8793), (48.7, 9.1)).contains("/driving/8.87930,48.58790;9.10000,48.70000"));
    }
}
