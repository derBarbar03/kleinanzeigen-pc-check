//! Hintergrund-Überwachung: Suche abrufen, neue Anzeigen lesen, erkennen, bewerten, melden.

use crate::extract::extract;
use crate::kleinanzeigen::{self, AdSummary};
use crate::market::MarketService;
use crate::net::{FetchError, Fetcher};
use crate::store::{AdRecord, Settings, Store};
use crate::valuation::{evaluate, Valuation, VALUATION_VERSION};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Cmd {
    Start,
    Stop,
    CheckNow,
    Reevaluate,
    Settings(Settings),
    ClearCache,
    Shutdown,
}

pub enum Event {
    Log(String),
    Status(String),
    Ad(Box<AdRecord>),
    Running(bool),
    Busy(bool),
}

pub struct Worker {
    pub tx: Sender<Cmd>,
    pub rx: Receiver<Event>,
    pub abort: Arc<AtomicBool>,
}

struct State {
    settings: Settings,
    store: Store,
    market: Arc<MarketService>,
    fetcher: Arc<Fetcher>,
    location: Option<(String, String, String)>,
    events: Sender<Event>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    abort: Arc<AtomicBool>,
}

impl State {
    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
        (self.repaint)();
    }
    fn log(&self, s: impl Into<String>) {
        let line = format!("{} {}", chrono::Local::now().format("%H:%M:%S"), s.into());
        self.emit(Event::Log(line));
    }

    fn search_urls(&mut self) -> Result<Vec<String>, String> {
        let s = &self.settings;
        let need = self.location.as_ref().map(|(q, _, _)| q != &s.location).unwrap_or(true);
        if need {
            let (id, name) = kleinanzeigen::resolve_location(&self.fetcher, &s.location)?;
            self.log(format!("Ort: {name} (ID {id}), Umkreis {} km", s.radius_km));
            self.location = Some((s.location.clone(), id, name));
        }
        let id = self.location.as_ref().unwrap().1.clone();
        Ok((1..=s.pages.max(1)).map(|p| kleinanzeigen::search_url(&s.category_slug, s.category_id, &id, s.radius_km, p)).collect())
    }

    fn evaluate_record(&self, rec: &mut AdRecord, reextract: bool) {
        if reextract {
            rec.extraction = extract(&rec.title, &rec.description);
        }
        rec.valuation = evaluate(&rec.extraction, rec.price, rec.negotiable, &self.market, &self.settings.deal, true);
    }

    fn notify(&self, rec: &AdRecord) -> bool {
        let s = &self.settings;
        if !s.telegram_enabled || s.telegram_token.is_empty() || s.telegram_chat.is_empty() {
            return false;
        }
        let text = telegram_text(rec);
        let url = format!("https://api.telegram.org/bot{}/sendMessage", s.telegram_token);
        match ureq::post(&url).send_form(&[("chat_id", s.telegram_chat.as_str()), ("text", text.as_str()), ("parse_mode", "HTML"), ("disable_web_page_preview", "true")]) {
            Ok(_) => true,
            Err(e) => {
                self.log(format!("Telegram-Fehler: {e}"));
                false
            }
        }
    }

    fn cycle(&mut self) -> Result<usize, FetchError> {
        self.market.reset_budget();
        let urls = self.search_urls().map_err(FetchError::Other)?;
        let mut items: Vec<AdSummary> = Vec::new();
        for u in &urls {
            let page = kleinanzeigen::fetch_search(&self.fetcher, u)?;
            if page.is_empty() {
                self.log("Keine Anzeigen gefunden – Seitenaufbau geändert oder Suche leer?");
            }
            for it in page {
                if !items.iter().any(|x| x.id == it.id) {
                    items.push(it);
                }
            }
        }
        let new: Vec<AdSummary> = items.into_iter().filter(|i| !self.store.seen(&i.id)).collect();
        self.log(format!("{} neue Anzeigen", new.len()));
        let mut done = 0;
        // Ergebnisliste ist neueste zuerst; älteste zuerst verarbeiten, damit die neueste oben landet
        let mut batch: Vec<AdSummary> = new.into_iter().take(self.settings.max_new_per_cycle).collect();
        batch.reverse();
        for it in batch {
            if self.abort.load(Ordering::SeqCst) {
                break;
            }
            self.emit(Event::Status(format!("Lese Anzeige: {}", it.title)));
            let detail = match self.fetcher.get(&it.url) {
                Ok(html) => kleinanzeigen::parse_ad_page(&html),
                Err(FetchError::NotFound) => continue,
                Err(e @ FetchError::Blocked(_)) => return Err(e),
                Err(e) => {
                    self.log(format!("Anzeige {} nicht lesbar: {e}", it.id));
                    continue;
                }
            };
            let title = if detail.title.is_empty() { it.title.clone() } else { detail.title.clone() };
            let price_text = if detail.price_text.is_empty() { it.price_text.clone() } else { detail.price_text.clone() };
            let (price, vb) = kleinanzeigen::parse_price(&price_text);
            let mut rec = AdRecord {
                id: it.id.clone(),
                url: it.url.clone(),
                extraction: extract(&title, &detail.description),
                title,
                price_text,
                price,
                negotiable: vb,
                location: if it.location.is_empty() { detail.location.clone() } else { it.location.clone() },
                posted: if it.date_text.is_empty() { detail.date_text.clone() } else { it.date_text.clone() },
                description: detail.description,
                first_seen: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                valuation: Valuation::default(),
                notified: false,
            };
            self.emit(Event::Status(format!("Marktpreise für: {}", rec.title)));
            self.evaluate_record(&mut rec, false);
            let v = &rec.valuation;
            self.log(format!(
                "{} | Preis {} | Worst Case {:.0} € | möglich {:.0} €{}{}",
                rec.title.chars().take(60).collect::<String>(),
                rec.price.map(|p| format!("{p:.0} €")).unwrap_or_else(|| rec.price_text.clone()),
                v.worst,
                v.possible,
                if v.pending > 0 { format!(" ({} Teile folgen)", v.pending) } else { String::new() },
                if v.is_deal { "  ★ DEAL" } else if v.possible_deal { "  ☆ möglicher Deal" } else { "" }
            ));
            if rec.valuation.is_deal && self.notify(&rec) {
                rec.notified = true;
            }
            self.store.upsert(rec.clone());
            self.store.save();
            self.emit(Event::Ad(Box::new(rec)));
            done += 1;
        }
        // Teile, deren Marktpreis wegen des Abfragebudgets noch fehlt, nachholen
        let pending: Vec<String> = self.store.ads.iter().filter(|a| a.valuation.pending > 0).map(|a| a.id.clone()).take(30).collect();
        for id in pending {
            if self.abort.load(Ordering::SeqCst) {
                break;
            }
            let Some(mut rec) = self.store.ads.iter().find(|a| a.id == id).cloned() else { continue };
            self.emit(Event::Status(format!("Marktpreise nachholen: {}", rec.title)));
            let was_deal = rec.valuation.is_deal;
            self.evaluate_record(&mut rec, false);
            if rec.valuation.is_deal && !was_deal && !rec.notified && self.notify(&rec) {
                rec.notified = true;
            }
            self.store.upsert(rec.clone());
            self.emit(Event::Ad(Box::new(rec)));
        }
        self.store.save();
        Ok(done)
    }

    fn reevaluate_all(&mut self) {
        self.market.reset_budget();
        let ids: Vec<String> = self.store.ads.iter().map(|a| a.id.clone()).collect();
        self.log(format!("Bewerte {} gespeicherte Anzeigen neu …", ids.len()));
        for id in ids {
            if self.abort.load(Ordering::SeqCst) {
                break;
            }
            let Some(mut rec) = self.store.ads.iter().find(|a| a.id == id).cloned() else { continue };
            self.emit(Event::Status(format!("Neu bewerten: {}", rec.title)));
            self.evaluate_record(&mut rec, true);
            self.store.upsert(rec.clone());
            self.emit(Event::Ad(Box::new(rec)));
        }
        self.store.save();
        self.log("Neubewertung fertig (fehlende Marktpreise werden in den nächsten Runden nachgeholt).");
    }
}

pub fn telegram_text(rec: &AdRecord) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let v = &rec.valuation;
    let mut lines = vec![
        format!("<b>{}</b>", esc(&rec.title)),
        format!(
            "Preis: {}{} | Worst Case: {:.0} € ({:+.0} €) | möglich: {:.0} €",
            rec.price.map(|p| format!("{p:.0} €")).unwrap_or_else(|| rec.price_text.clone()),
            if rec.negotiable { " VB" } else { "" },
            v.worst,
            v.diff.unwrap_or(0.0),
            v.possible
        ),
    ];
    for p in &v.parts {
        if let Some(val) = p.value {
            let mark = if p.origin == crate::valuation::Origin::Estimated { " (Schätzung)" } else { "" };
            lines.push(format!("• {}: {:.0} €{mark}", esc(&p.label), val));
        }
    }
    lines.push(esc(&rec.location));
    lines.push(rec.url.clone());
    lines.join("\n")
}

/// Startet den Hintergrund-Thread. `repaint` weckt die Oberfläche bei neuen Ereignissen.
pub fn spawn(settings: Settings, dir: PathBuf, market: Arc<MarketService>, fetcher: Arc<Fetcher>, repaint: Arc<dyn Fn() + Send + Sync>) -> Worker {
    let (tx, cmd_rx) = channel::<Cmd>();
    let (ev_tx, rx) = channel::<Event>();
    let abort = Arc::new(AtomicBool::new(false));
    let abort2 = abort.clone();
    std::thread::spawn(move || {
        let mut st = State { settings, store: Store::load(&dir), market, fetcher, location: None, events: ev_tx, repaint, abort: abort2 };
        let outdated: Vec<usize> = st.store.ads.iter().enumerate().filter(|(_, a)| a.valuation.version < VALUATION_VERSION).map(|(i, _)| i).collect();
        if !outdated.is_empty() {
            for i in outdated {
                let mut rec = st.store.ads[i].clone();
                rec.extraction = extract(&rec.title, &rec.description);
                rec.valuation = evaluate(&rec.extraction, rec.price, rec.negotiable, &st.market, &st.settings.deal, false);
                st.store.ads[i] = rec.clone();
                st.emit(Event::Ad(Box::new(rec)));
            }
            st.store.save();
            st.log("Gespeicherte Anzeigen auf die neue Bewertung umgestellt (fehlende Preise folgen in der nächsten Runde)");
        }
        let mut running = false;
        let mut next: Option<Instant> = None;
        let mut backoff = 1u32;
        let busy_lock = Mutex::new(());
        loop {
            let timeout = match (running, next) {
                (true, Some(t)) => t.saturating_duration_since(Instant::now()),
                _ => Duration::from_secs(3600),
            };
            let cmd = match cmd_rx.recv_timeout(timeout) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let mut run_now = false;
            match cmd {
                Some(Cmd::Start) => {
                    running = true;
                    run_now = true;
                    st.emit(Event::Running(true));
                }
                Some(Cmd::Stop) => {
                    running = false;
                    next = None;
                    st.emit(Event::Running(false));
                    st.emit(Event::Status("Überwachung gestoppt".into()));
                }
                Some(Cmd::CheckNow) => run_now = true,
                Some(Cmd::Reevaluate) => {
                    let _g = busy_lock.lock();
                    st.abort.store(false, Ordering::SeqCst);
                    st.emit(Event::Busy(true));
                    st.reevaluate_all();
                    st.emit(Event::Busy(false));
                    st.emit(Event::Status("Bereit".into()));
                }
                Some(Cmd::Settings(s)) => {
                    *st.fetcher.delay.lock().unwrap() = (s.delay_min, s.delay_max);
                    *st.market.settings.lock().unwrap() = s.market.clone();
                    st.settings = s;
                    st.log("Einstellungen übernommen");
                }
                Some(Cmd::ClearCache) => {
                    st.market.clear_cache();
                    st.log("Preis-Cache geleert");
                }
                Some(Cmd::Shutdown) => break,
                None => run_now = running,
            }
            if run_now {
                st.abort.store(false, Ordering::SeqCst);
                st.emit(Event::Busy(true));
                st.emit(Event::Status("Suche läuft …".into()));
                match st.cycle() {
                    Ok(n) => {
                        backoff = 1;
                        st.emit(Event::Status(format!("Runde fertig: {n} neue Anzeigen bewertet")));
                    }
                    Err(FetchError::Blocked(e)) => {
                        backoff = (backoff * 2).min(8);
                        st.log(format!("Zugriff blockiert ({e}) – nächste Runde in {} min", st.settings.interval_min * backoff));
                        st.emit(Event::Status("Blockiert – warte länger".into()));
                    }
                    Err(e) => {
                        st.log(format!("Fehler: {e}"));
                        st.emit(Event::Status(format!("Fehler: {e}")));
                    }
                }
                st.emit(Event::Busy(false));
                if running {
                    let mins = st.settings.interval_min.max(1) * backoff;
                    next = Some(Instant::now() + Duration::from_secs(mins as u64 * 60));
                    st.emit(Event::Status(format!("Nächste Runde um {}", (chrono::Local::now() + chrono::Duration::minutes(mins as i64)).format("%H:%M"))));
                }
            }
        }
        st.store.save();
    });
    Worker { tx, rx, abort }
}
