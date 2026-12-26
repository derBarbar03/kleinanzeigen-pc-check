//! Hintergrund-Überwachung.
//!
//! - Komplett-Durchlauf: alle Ergebnisseiten der Suche (beim ersten Start und danach alle `full_scan_hours`).
//!   Bekannte Anzeigen werden nur als "gesehen" markiert, neue kommen in eine Warteschlange.
//!   Anzeigen, die im Komplett-Durchlauf fehlen, gelten als "nicht mehr online" und werden später gelöscht.
//! - Normale Runde: nur die ersten Seiten, bis eine Seite keine neuen Anzeigen mehr enthält.
//! - Warteschlange abarbeiten: Anzeigenseite lesen, erkennen, bewerten, Fahrt berechnen, speichern.
//! - Beim Start wird nichts erneut abgerufen: Anzeigen und Preise kommen aus dem Speicher.

use crate::extract::extract;
use crate::kleinanzeigen::{self, AdSummary};
use crate::market::MarketService;
use crate::model::Category;
use crate::net::{FetchError, Fetcher};
use crate::store::{now_ts, posted_ts, AdRecord, Settings, Store};
use crate::travel::{estimate, route_key, Router, Travel};
use crate::valuation::{evaluate, Valuation};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub enum Cmd {
    Start,
    Stop,
    CheckNow,
    FullScan,
    Reevaluate,
    /// Kleinanzeigen-Link bewerten
    AnalyzeUrl(String),
    /// Preise einer Anzeige sofort abfragen (force = auch vorhandene Werte neu holen)
    RefreshAd { id: String, force: bool },
    /// Merken, ausblenden oder Notiz ändern. `None` lässt den Wert, wie er ist.
    Mark { id: String, starred: Option<bool>, hidden: Option<bool>, note: Option<String> },
    Settings(Box<Settings>),
    /// Testnachricht über Telegram mit diesen, auch ungespeicherten Einstellungen
    TestNachricht(Box<Settings>),
    ClearCache,
    Shutdown,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub ads: usize,
    pub gone: usize,
    pub queue: usize,
    pub store_bytes: u64,
    pub cache_bytes: u64,
    pub cache_entries: usize,
    pub last_full_scan: i64,
    /// Startpunkt für die Fahrt (Suchort-Mittelpunkt oder eigener)
    pub home: Option<(f64, f64)>,
}

pub enum Event {
    Log(String),
    Status(String),
    /// alle gespeicherten Anzeigen (beim Start)
    Loaded(Vec<AdRecord>),
    Ad(Box<AdRecord>),
    Removed(Vec<String>),
    /// Anzeige in der Oberfläche auswählen (nach Link-Prüfung)
    Select(String),
    UrlError(String),
    Running(bool),
    Busy(bool),
    Stats(Stats),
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
    router: Router,
    location: Option<(String, u32, String)>,
    events: Sender<Event>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    abort: Arc<AtomicBool>,
    cmds: Receiver<Cmd>,
    deferred: Vec<Cmd>,
    running: bool,
    shutdown: bool,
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
    fn status(&self, s: impl Into<String>) {
        self.emit(Event::Status(s.into()));
    }
    fn stats(&self) {
        self.emit(Event::Stats(Stats {
            ads: self.store.ads.iter().filter(|a| a.gone_since.is_none()).count(),
            gone: self.store.ads.iter().filter(|a| a.gone_since.is_some()).count(),
            queue: self.store.queue.len(),
            store_bytes: self.store.file_size(),
            cache_bytes: self.market.file_size(),
            cache_entries: self.market.cache_len(),
            last_full_scan: self.store.last_full_scan,
            home: self.home(),
        }));
    }
    fn save(&self) {
        self.store.save();
        self.market.flush();
    }
    fn stop_requested(&self) -> bool {
        self.abort.load(Ordering::SeqCst) || self.shutdown
    }

    /// Befehle auch während einer laufenden Runde annehmen (Link-Prüfung, Stopp).
    fn poll_commands(&mut self) {
        while let Ok(cmd) = self.cmds.try_recv() {
            match cmd {
                Cmd::AnalyzeUrl(u) => self.analyze_url(&u),
                Cmd::RefreshAd { id, force } => self.refresh_ad(&id, force),
                Cmd::Mark { id, starred, hidden, note } => self.mark(&id, starred, hidden, note),
                Cmd::Stop => {
                    self.running = false;
                    self.abort.store(true, Ordering::SeqCst);
                    self.emit(Event::Running(false));
                }
                Cmd::Shutdown => {
                    self.shutdown = true;
                    self.abort.store(true, Ordering::SeqCst);
                }
                other => self.deferred.push(other),
            }
        }
    }

    fn home(&self) -> Option<(f64, f64)> {
        match (self.settings.travel.home_lat, self.settings.travel.home_lon) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => self.store.home,
        }
    }

    fn compute_travel(&mut self, rec: &AdRecord) -> Option<Travel> {
        if !self.settings.travel.enabled {
            return None;
        }
        if let (Some(lat), Some(lon), Some(home)) = (rec.lat, rec.lon, self.home()) {
            let key = route_key(home, (lat, lon));
            if let Some(t) = self.store.routes.get(&key) {
                if t.routed || !self.settings.travel.use_routing {
                    return Some(*t);
                }
            }
            let t = self.router.route(home, (lat, lon), self.settings.travel.use_routing);
            self.store.routes.insert(key, t);
            return Some(t);
        }
        // ohne Koordinaten: Entfernung aus der Ergebnisliste (Luftlinie ab Suchort)
        kleinanzeigen::list_km(&rec.location).map(estimate)
    }

    fn evaluate_record(&self, rec: &mut AdRecord, reextract: bool, allow_fetch: bool) {
        let (p, vb) = kleinanzeigen::parse_price(&rec.price_text);
        rec.price = p;
        rec.negotiable = vb;
        if reextract {
            rec.extraction = extract(&rec.title, &rec.description);
            if rec.teil {
                crate::valuation::nur_titel_teile(&mut rec.extraction);
            }
        }
        // Zustand "defekt" vom Verkäufer gewählt: wie ein Defekt in der Beschreibung, kein Deal
        if rec.zustand == "defekt" && !rec.extraction.flags.defect {
            rec.extraction.flags.defect = true;
            rec.extraction.flags.defect_hint = Some("Zustand defekt".into());
        }
        let fahrt = rec.travel.filter(|_| self.settings.travel.enabled).map(|t| self.settings.travel.round_trip_cost(&t));
        // Mit Versand: Versandkosten statt Fahrt, wenn günstiger. Bei Einzelteilen meist der Fall
        let versand = self.settings.versandkosten;
        let travel_cost = if rec.versand { Some(fahrt.map_or(versand, |f| f.min(versand))) } else { fahrt };
        rec.valuation = evaluate(&rec.extraction, rec.price, rec.negotiable, travel_cost, &self.market, &self.settings.deal, allow_fetch);
    }

    /// Startpunkt aus der ersten Suchseite holen, falls er noch fehlt (z.B. Link-Prüfung vor der ersten Runde).
    fn ensure_home(&mut self) {
        if self.home().is_some() {
            return;
        }
        if let Ok(url) = self.page_url(1, None) {
            if let Ok(html) = self.fetcher.get(&url) {
                self.store.home = kleinanzeigen::parse_search_center(&html);
            }
        }
    }

    /// Alle Anzeigen mit gespeicherten Preisen neu bewerten (ohne Netzabruf), z.B. nach geänderten Einstellungen.
    fn reevaluate_offline(&mut self) {
        let mut ads = std::mem::take(&mut self.store.ads);
        for rec in ads.iter_mut() {
            self.evaluate_record(rec, false, false);
        }
        self.store.ads = ads;
        self.emit(Event::Loaded(self.store.ads.clone()));
    }

    fn location_id(&mut self) -> Result<String, String> {
        let s = self.settings.clone();
        let need = self.location.as_ref().map(|(q, r, _)| q != &s.location || *r != s.radius_km).unwrap_or(true);
        if need {
            let (id, name) = kleinanzeigen::resolve_location(&self.fetcher, &s.location)?;
            self.log(format!("Ort {name}, {} km", s.radius_km));
            self.location = Some((s.location.clone(), s.radius_km, id));
        }
        Ok(self.location.as_ref().unwrap().2.clone())
    }

    fn page_url(&mut self, page: u32, price: Option<(u32, Option<u32>)>) -> Result<String, FetchError> {
        let id = self.location_id().map_err(FetchError::Other)?;
        let s = &self.settings;
        Ok(kleinanzeigen::search_url_price(&s.category_slug, s.category_id, &id, s.radius_km, page, price))
    }

    /// Eine Suche (optional mit Preisbereich) seitenweise durchgehen.
    /// `full`: bis zur letzten Seite; sonst Stopp bei der ersten Seite ohne neue Anzeigen.
    fn scan_segment(&mut self, price: Option<(u32, Option<u32>)>, full: bool, max_pages: u32, seen: &mut HashSet<String>, changed: &mut Vec<String>) -> Result<(usize, Option<usize>), FetchError> {
        let mut seg_seen: HashSet<String> = HashSet::new();
        let mut new_total = 0;
        let mut total = None;
        let label = match price {
            Some((lo, Some(hi))) => format!(" {lo}–{hi} €"),
            Some((lo, None)) => format!(" ab {lo} €"),
            None => String::new(),
        };
        for page in 1..=max_pages {
            self.poll_commands();
            if self.stop_requested() {
                break;
            }
            self.status(format!("{}{label} · Seite {page}{}", if full { "Durchlauf" } else { "Suche" }, total.map(|t: usize| format!("/{}", t.div_ceil(25).min(50))).unwrap_or_default()));
            let url = self.page_url(page, price)?;
            let html = self.fetcher.get(&url)?;
            if page == 1 {
                total = kleinanzeigen::parse_total(&html);
                if price.is_none() {
                    if let Some(c) = kleinanzeigen::parse_search_center(&html) {
                        self.store.home = Some(c);
                    }
                }
            }
            let items = kleinanzeigen::parse_search_results(&html);
            if items.is_empty() || items.iter().all(|i| seg_seen.contains(&i.id)) {
                break; // letzte Seite überschritten
            }
            let mut page_new = 0;
            let now = now_ts();
            for it in items {
                seg_seen.insert(it.id.clone());
                if !seen.insert(it.id.clone()) {
                    continue;
                }
                if let Some(a) = self.store.get_mut(&it.id) {
                    a.last_seen = now;
                    a.gone_since = None;
                    // Preisänderung aus der Liste übernehmen (ohne die Anzeige neu zu lesen), alten Preis merken
                    if !it.price_text.is_empty() && a.price_text != it.price_text {
                        let alt = std::mem::replace(&mut a.price_text, it.price_text.clone());
                        if !alt.is_empty() {
                            a.price_history.push((now, alt));
                            let zu_viel = a.price_history.len().saturating_sub(10);
                            a.price_history.drain(..zu_viel);
                        }
                        changed.push(it.id.clone());
                    }
                } else if !self.store.queue.iter().any(|q| q.id == it.id) {
                    // Vorschautext wird nicht gebraucht (die Anzeigenseite wird ohnehin gelesen) – spart Platz
                    self.store.queue.push(AdSummary { snippet: String::new(), ..it });
                    page_new += 1;
                }
            }
            new_total += page_new;
            if !full && page_new == 0 {
                break; // nur noch bekannte Anzeigen
            }
            if let Some(t) = total {
                if page as usize * 25 >= t {
                    break;
                }
            }
        }
        Ok((new_total, total))
    }

    /// Suchergebnisse durchgehen. Gibt die Zahl neuer Anzeigen zurück.
    fn scan(&mut self, full: bool) -> Result<usize, FetchError> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut changed: Vec<String> = Vec::new();
        let max_pages = if full { 50 } else { self.settings.pages.max(1) };
        // Ohne Preisfilter: neueste Anzeigen (und Anzeigen ohne Preisangabe)
        let (mut new_total, total) = self.scan_segment(None, full, max_pages, &mut seen, &mut changed)?;
        // Mehr Treffer als Kleinanzeigen zeigt (50 Seiten)? Dann nach Preisbereichen aufteilen, bis jeder darunter liegt.
        if full && total.unwrap_or(0) > kleinanzeigen::MAX_RESULTS {
            let mut ranges: Vec<(u32, Option<u32>)> = vec![(0, Some(150)), (151, None)];
            let mut guard = 0;
            while let Some(r) = ranges.pop() {
                guard += 1;
                if guard > 40 || self.stop_requested() {
                    break;
                }
                // Größe des Bereichs vorab prüfen und ggf. teilen
                let url = self.page_url(1, Some(r))?;
                let t = kleinanzeigen::parse_total(&self.fetcher.get(&url)?).unwrap_or(0);
                let splittable = match r {
                    (lo, Some(hi)) => hi > lo + 1,
                    (_, None) => true,
                };
                if t > kleinanzeigen::MAX_RESULTS && splittable {
                    let (lo, hi) = r;
                    let mid = match hi {
                        Some(hi) => (lo + hi) / 2,
                        None => lo * 2 + 150,
                    };
                    ranges.push((lo, Some(mid)));
                    ranges.push((mid + 1, hi));
                    continue;
                }
                let (n, _) = self.scan_segment(Some(r), true, 50, &mut seen, &mut changed)?;
                new_total += n;
            }
        }
        if self.settings.teile_suchen && !self.stop_requested() {
            new_total += self.scan_teile(&mut changed)?;
        }
        if !self.stop_requested() {
            new_total += self.scan_versand()?;
        }
        if !self.stop_requested() {
            self.pruefe_teile()?;
        }
        if full && !self.stop_requested() {
            let now = now_ts();
            let mut gone = 0;
            for a in self.store.ads.iter_mut() {
                // Teile-Anzeigen kommen aus einer eigenen Suche, ihr Offline-Stand entsteht dort
                if !a.manual && !a.teil && !seen.contains(&a.id) && a.gone_since.is_none() {
                    a.gone_since = Some(now);
                    gone += 1;
                }
            }
            let before: Vec<String> = self.store.ads.iter().map(|a| a.id.clone()).collect();
            let pruned = self.store.prune_gone(self.settings.keep_gone_days);
            if pruned > 0 {
                let left: HashSet<String> = self.store.ads.iter().map(|a| a.id.clone()).collect();
                self.emit(Event::Removed(before.into_iter().filter(|id| !left.contains(id)).collect()));
            }
            self.store.last_full_scan = now;
            self.log(format!("Durchlauf: {} online, {new_total} neu, {gone} offline, {pruned} gelöscht", seen.len()));
            // Status "nicht mehr online" in der Oberfläche aktualisieren
            for a in self.store.ads.iter().filter(|a| a.gone_since == Some(now)) {
                self.emit(Event::Ad(Box::new(a.clone())));
            }
        }
        for id in changed {
            if let Some(mut rec) = self.store.ads.iter().find(|a| a.id == id).cloned() {
                self.evaluate_record(&mut rec, false, false);
                // Gemerkte Anzeige billiger geworden: melden, das ist der Moment zum Zuschlagen
                if rec.starred && !rec.hidden {
                    if let Some(alt) = crate::melden::preis_vorher(&rec) {
                        self.log(format!("Preis gesenkt: {} · {alt:.0} € -> {}", rec.title, rec.price_text));
                        self.preis_gesenkt_melden(&rec, alt);
                    }
                }
                self.store.upsert(rec.clone());
                self.emit(Event::Ad(Box::new(rec)));
            }
        }
        self.save();
        self.stats();
        Ok(new_total)
    }

    /// Einzelteile und Bundles aus "PC-Zubehör & Software": nur die neuesten Seiten, und nur Anzeigen, deren Titel
    /// ein Teil nennt. Drucker, Monitore und Stühle werden gar nicht erst geöffnet.
    fn scan_teile(&mut self, changed: &mut Vec<String>) -> Result<usize, FetchError> {
        let id = self.location_id().map_err(FetchError::Other)?;
        let (radius, pages) = (self.settings.radius_km, self.settings.pages.max(1));
        let now = now_ts();
        let mut neu = 0;
        for page in 1..=pages {
            self.poll_commands();
            if self.stop_requested() {
                break;
            }
            self.status(format!("Einzelteile und Bundles · Seite {page}"));
            let url = kleinanzeigen::search_url(kleinanzeigen::TEILE_SLUG, kleinanzeigen::TEILE_ID, &id, radius, page);
            let items = kleinanzeigen::parse_search_results(&self.fetcher.get(&url)?);
            if items.is_empty() {
                break;
            }
            let mut page_neu = 0;
            for it in items {
                if let Some(a) = self.store.get_mut(&it.id) {
                    a.last_seen = now;
                    a.gone_since = None;
                    if !it.price_text.is_empty() && a.price_text != it.price_text {
                        let alt = std::mem::replace(&mut a.price_text, it.price_text.clone());
                        if !alt.is_empty() {
                            a.price_history.push((now, alt));
                            let zu_viel = a.price_history.len().saturating_sub(10);
                            a.price_history.drain(..zu_viel);
                        }
                        changed.push(it.id.clone());
                    }
                    continue;
                }
                if self.store.queue.iter().any(|q| q.id == it.id) || !teil_im_titel(&it.title) {
                    continue;
                }
                self.store.queue.push(AdSummary { snippet: String::new(), teil: true, ..it });
                page_neu += 1;
            }
            neu += page_neu;
            if page_neu == 0 {
                break; // nur noch Bekanntes oder Unpassendes
            }
        }
        // Diese Suche sieht nur die neuesten Seiten: wer eine Woche nicht mehr auftaucht, gilt als weg
        for a in self.store.ads.iter_mut().filter(|a| a.teil && !a.manual && a.gone_since.is_none() && now - a.last_seen > 7 * 86_400) {
            a.gone_since = Some(now);
        }
        if neu > 0 {
            self.log(format!("{neu} neue Einzelteile und Bundles"));
        }
        Ok(neu)
    }

    /// Teile-Anzeigen, die in der Suche nicht mehr auftauchen, direkt aufrufen. Ist eine weg, war sie meist verkauft:
    /// Einzelteile, die höchstens 30 Tage online waren, zählen als beobachteter Verkauf. Höchstens 6 Abrufe je Runde,
    /// jede Anzeige höchstens alle 2 Tage, nur die der letzten 45 Tage.
    fn pruefe_teile(&mut self) -> Result<(), FetchError> {
        let now = now_ts();
        let mut kandidaten: Vec<(i64, String, String)> = self
            .store
            .ads
            .iter()
            .filter(|a| a.teil && a.gone_since.is_none() && now - a.last_seen > 86_400 && now - a.geprueft > 2 * 86_400 && now - a.posted_ts < 45 * 86_400)
            .map(|a| (a.geprueft, a.id.clone(), a.url.clone()))
            .collect();
        kandidaten.sort();
        let mut verkauft = Vec::new();
        let mut weg_ids = Vec::new();
        for (_, id, url) in kandidaten.into_iter().take(6) {
            self.poll_commands();
            if self.stop_requested() {
                break;
            }
            let weg = match self.fetcher.get(&url) {
                Ok(html) => kleinanzeigen::anzeige_weg(&html),
                Err(FetchError::NotFound) => true,
                Err(e @ FetchError::Blocked(_)) => return Err(e),
                Err(_) => continue,
            };
            if let Some(a) = self.store.get_mut(&id) {
                a.geprueft = now;
                if weg {
                    a.gone_since = Some(now);
                    verkauft.extend(crate::store::verkauf_aus(a, now));
                    weg_ids.push(id.clone());
                } else {
                    // Noch online, nur in der Suche weiter unten
                    a.last_seen = now;
                }
            }
        }
        // Status "nicht mehr online" in der Oberfläche aktualisieren
        for id in weg_ids {
            if let Some(a) = self.store.ads.iter().find(|a| a.id == id) {
                self.emit(Event::Ad(Box::new(a.clone())));
            }
        }
        if !verkauft.is_empty() {
            self.log(format!("{} Einzelteile vermutlich verkauft: {}", verkauft.len(), verkauft.iter().map(|v| format!("{} {:.0} €", v.suche, v.preis)).collect::<Vec<_>>().join(", ")));
            self.store.verkaeufe_merken(verkauft);
            self.market.verkaeufe_setzen(&self.store.verkaeufe);
        }
        Ok(())
    }

    /// Suchaufträge mit "bundesweit mit Versand": je Auftrag die neueste Seite der bundesweiten Suche. Treffer kommen in die
    /// Warteschlange wie Teile aus dem Umkreis und werden bei passendem Preis gemeldet.
    fn scan_versand(&mut self) -> Result<usize, FetchError> {
        let auftraege: Vec<crate::suchauftrag::Suchauftrag> = self.settings.suchauftraege.iter().filter(|s| s.bundesweit && !s.begriff.trim().is_empty()).cloned().collect();
        let mut neu = 0;
        for s in auftraege {
            self.poll_commands();
            if self.stop_requested() {
                break;
            }
            self.status(format!("Bundesweit mit Versand · {}", s.begriff.trim()));
            let items = kleinanzeigen::parse_search_results(&self.fetcher.get(&kleinanzeigen::versand_suche_url(&s.begriff))?);
            let now = now_ts();
            for it in items {
                if let Some(a) = self.store.get_mut(&it.id) {
                    a.last_seen = now;
                    continue;
                }
                // Preis aus der Liste reicht zum Vorsortieren: zu teuer heißt gar nicht erst öffnen
                let preis = kleinanzeigen::parse_price(&it.price_text).0;
                let zu_teuer = s.max_preis > 0.0 && preis.is_some_and(|p| p > s.max_preis);
                if zu_teuer || !teil_im_titel(&it.title) || self.store.queue.iter().any(|q| q.id == it.id) {
                    continue;
                }
                self.store.queue.push(AdSummary { snippet: String::new(), teil: true, versand: true, ..it });
                neu += 1;
            }
        }
        if neu > 0 {
            self.log(format!("{neu} neue Anzeigen aus bundesweiten Suchaufträgen"));
        }
        Ok(neu)
    }

    /// Anzeigenseite lesen und vollständig bewerten.
    fn read_ad(&mut self, it: &AdSummary, manual: bool) -> Result<AdRecord, FetchError> {
        let html = self.fetcher.get(&it.url)?;
        let d = kleinanzeigen::parse_ad_page(&html);
        if d.title.is_empty() && d.description.is_empty() {
            return Err(FetchError::Other("gelöscht".into()));
        }
        let first_seen = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let posted = if it.date_text.is_empty() { d.date_text.clone() } else { it.date_text.clone() };
        let mut rec = AdRecord {
            id: it.id.clone(),
            url: it.url.clone(),
            title: if d.title.is_empty() { it.title.clone() } else { d.title.clone() },
            price_text: if d.price_text.is_empty() { it.price_text.clone() } else { d.price_text.clone() },
            location: if it.location.is_empty() { d.location.clone() } else { it.location.clone() },
            posted_ts: posted_ts(&posted, Some(&first_seen)),
            posted,
            description: d.description,
            first_seen,
            last_seen: now_ts(),
            manual,
            lat: d.lat,
            lon: d.lon,
            valuation: Valuation::default(),
            // Teile-Anzeige auch, wenn sie per Link kommt: Die Kategorie steht in der Adresse
            teil: it.teil || kleinanzeigen::ist_teile_url(&it.url),
            versand: it.versand || d.versand,
            zustand: d.zustand.clone(),
            haendler: d.haendler,
            ..Default::default()
        };
        rec.travel = self.compute_travel(&rec);
        self.evaluate_record(&mut rec, true, true);
        Ok(rec)
    }

    fn process_queue(&mut self) -> Result<usize, FetchError> {
        let mut done = 0;
        let total = self.store.queue.len().min(self.settings.max_new_per_cycle);
        for i in 0..total {
            self.poll_commands();
            if self.stop_requested() || self.store.queue.is_empty() {
                break;
            }
            // Eine Anzeige braucht bis zu ~8 Preisabfragen; ohne genug Budget lieber warten, statt sie ohne Preise anzuzeigen
            if self.market.budget_left() < 8 {
                self.log(format!("Abfragelimit erreicht, {} Anzeigen warten", self.store.queue.len()));
                break;
            }
            let it = self.store.queue[0].clone();
            self.status(format!("Anzeige {}/{total}: {}", i + 1, it.title));
            match self.read_ad(&it, false) {
                Ok(mut rec) => {
                    let v = &rec.valuation;
                    self.log(format!(
                        "{} · {} · Worst Case {:.0} € · Möglich {:.0} €{}",
                        rec.title.chars().take(60).collect::<String>(),
                        rec.price.map(|p| format!("{p:.0} €")).unwrap_or_else(|| rec.price_text.clone()),
                        v.worst,
                        v.possible,
                        if v.super_deal {
                            " · ★★ Super Deal"
                        } else if v.is_deal {
                            " · ★ Deal"
                        } else if v.possible_deal {
                            " · ◇ Möglicher Deal"
                        } else {
                            ""
                        }
                    ));
                    if self.melden_wert(&rec) && self.notify(&rec) {
                        rec.notified = true;
                    }
                    // Suchauftrag: nur melden, wenn die Anzeige nicht schon als Deal gemeldet wurde
                    if !rec.notified {
                        if let Some(s) = crate::suchauftrag::treffer(&self.settings.suchauftraege, &rec).cloned() {
                            self.such_melden(&rec, &s);
                        }
                    }
                    self.store.upsert(rec.clone());
                    self.emit(Event::Ad(Box::new(rec)));
                    done += 1;
                }
                Err(e @ FetchError::Blocked(_)) => return Err(e),
                Err(FetchError::NotFound) => {
                    self.store.queue.remove(0);
                }
                Err(e) => {
                    self.log(format!("Anzeige {}: {e}", it.id));
                    self.store.queue.remove(0);
                }
            }
            if done % 10 == 0 {
                self.save();
                self.stats();
            }
        }
        self.save();
        self.stats();
        Ok(done)
    }

    /// Fehlende und veraltete Teilepreise nachholen, solange das Abfragebudget reicht.
    fn catch_up(&mut self) {
        let ids: Vec<String> = self
            .store
            .ads
            .iter()
            .filter(|a| a.gone_since.is_none() && (a.valuation.pending > 0 || a.valuation.stale > 0))
            .map(|a| a.id.clone())
            .collect();
        let mut ids = ids;
        // Anzeigen mit ganz fehlenden Preisen vor solchen mit nur veralteten
        ids.sort_by_key(|id| self.store.ads.iter().find(|a| &a.id == id).map(|a| a.valuation.pending == 0).unwrap_or(true));
        ids.truncate(80);
        let reserve = self.market.budget_left() / 2;
        for id in ids {
            self.poll_commands();
            if self.stop_requested() || self.market.budget_left() <= reserve {
                break;
            }
            let Some(mut rec) = self.store.ads.iter().find(|a| a.id == id).cloned() else { continue };
            let (was_deal, before) = (self.melden_wert(&rec), (rec.valuation.pending, rec.valuation.stale));
            self.status(format!("Preise: {}", rec.title));
            self.evaluate_record(&mut rec, false, true);
            if (rec.valuation.pending, rec.valuation.stale) == before {
                continue; // Budget erschöpft, nichts Neues
            }
            if self.melden_wert(&rec) && !was_deal && !rec.notified && self.notify(&rec) {
                rec.notified = true;
            }
            self.store.upsert(rec.clone());
            self.emit(Event::Ad(Box::new(rec)));
        }
        self.save();
    }

    /// Preise einer einzelnen Anzeige mit Vorrang abfragen (ohne Rundenbudget).
    fn refresh_ad(&mut self, id: &str, force: bool) {
        let Some(mut rec) = self.store.ads.iter().find(|a| a.id == id).cloned() else { return };
        self.status(format!("Preise: {}", rec.title));
        if force {
            let mut keys: Vec<String> = rec.extraction.parts.iter().filter_map(crate::market::query_for).map(|q| q.key).collect();
            keys.extend(crate::market::estimate_queries(&rec.extraction, true).into_iter().map(|(_, _, q)| q.key));
            self.market.invalidate(&keys);
        }
        self.market.set_priority(true);
        if rec.travel.is_none() {
            rec.travel = self.compute_travel(&rec);
        }
        self.evaluate_record(&mut rec, true, true);
        self.market.set_priority(false);
        self.store.upsert(rec.clone());
        self.save();
        self.emit(Event::Ad(Box::new(rec)));
        self.status("Preise aktualisiert");
    }

    fn analyze_url(&mut self, input: &str) {
        let Some(url) = kleinanzeigen::normalize_ad_url(input) else {
            self.emit(Event::UrlError("Kein Kleinanzeigen-Link".into()));
            return;
        };
        let id = kleinanzeigen::parse_ad_id(&url).unwrap_or_default();
        self.status("Link wird geprüft");
        self.ensure_home();
        let summary = AdSummary { id: id.clone(), url: url.clone(), ..Default::default() };
        self.market.set_priority(true);
        let result = self.read_ad(&summary, true);
        self.market.set_priority(false);
        match result {
            Ok(mut rec) => {
                if let Some(old) = self.store.ads.iter().find(|a| a.id == id) {
                    rec.first_seen = old.first_seen.clone();
                    rec.manual = old.manual;
                    rec.notified = old.notified;
                    if rec.posted.is_empty() {
                        rec.posted = old.posted.clone();
                        rec.posted_ts = old.posted_ts;
                    }
                }
                self.log(format!("Link: {} · Worst Case {:.0} € · Möglich {:.0} €", rec.title, rec.valuation.worst, rec.valuation.possible));
                self.store.upsert(rec.clone());
                self.save();
                self.emit(Event::Ad(Box::new(rec)));
                self.emit(Event::Select(id));
                self.status("Link geprüft");
                self.stats();
            }
            Err(e) => {
                self.emit(Event::UrlError(format!("Anzeige {e}")));
                self.status("Link fehlgeschlagen");
            }
        }
    }

    /// Merken, Ausblenden und Notiz des Nutzers: sofort speichern und an die Oberfläche melden.
    fn mark(&mut self, id: &str, starred: Option<bool>, hidden: Option<bool>, note: Option<String>) {
        let Some(a) = self.store.get_mut(id) else { return };
        if let Some(s) = starred {
            a.starred = s;
        }
        if let Some(h) = hidden {
            a.hidden = h;
        }
        if let Some(n) = note {
            a.note = n;
        }
        let rec = a.clone();
        self.store.save();
        self.emit(Event::Ad(Box::new(rec)));
    }

    /// Meldet einen Deal als Windows-Benachrichtigung und über Telegram. `true`, wenn mindestens ein Weg geklappt hat.
    fn ruhe(&self) -> bool {
        self.settings.ruhezeit(chrono::Timelike::hour(&chrono::Local::now()))
    }

    /// Treffer eines Suchauftrags über Windows und Telegram melden, mit Ruhezeit und Ausschlusswörtern wie bei Deals
    fn such_melden(&self, rec: &AdRecord, s: &crate::suchauftrag::Suchauftrag) {
        self.log(format!("Suchauftrag {} · {}", s.text(), rec.title));
        if self.settings.ausgeschlossen(rec) || self.ruhe() {
            return;
        }
        let mut kopf = format!("Suchauftrag {} · {}", s.text(), rec.price_text);
        // Marktwert und Differenz gleich mitschicken: entscheiden ohne die App zu öffnen
        let v = &rec.valuation;
        if v.worst > 0.0 {
            kopf.push_str(&format!(" · Marktwert {:.0} €", v.worst));
            if let Some(d) = v.diff {
                kopf.push_str(&format!(", {d:+.0} €"));
            }
        }
        if v.verdaechtig {
            kopf.push_str(" · Vorsicht, sehr günstig");
        }
        let text = format!("{}\n{}", rec.title, rec.location);
        if self.settings.windows_notify {
            crate::melden::windows_text(&kopf, &text, &rec.url);
        }
        if self.settings.telegram_enabled {
            if let Err(e) = telegram_senden(&self.settings, &format!("{kopf}\n{text}\n{}", rec.url), false) {
                self.log(format!("Telegram: {e}"));
            }
        }
    }

    /// Ist die Anzeige eine Meldung wert? Super Deals immer, einfache Deals nur, wenn eingestellt
    fn melden_wert(&self, rec: &AdRecord) -> bool {
        rec.valuation.super_deal || rec.valuation.is_deal && self.settings.einfache_deals_melden
    }

    fn notify(&self, rec: &AdRecord) -> bool {
        if self.settings.ausgeschlossen(rec) {
            return false;
        }
        if self.ruhe() {
            self.log(format!("Ruhezeit · Deal nicht gemeldet: {}", rec.title));
            return false;
        }
        let windows = self.settings.windows_notify && crate::melden::windows(rec);
        windows | self.telegram(rec)
    }

    /// Preissenkung einer gemerkten Anzeige über Windows und Telegram melden
    fn preis_gesenkt_melden(&self, rec: &AdRecord, alt: f64) {
        if self.ruhe() {
            return;
        }
        let kopf = format!("Preis gesenkt · {alt:.0} € -> {}", rec.price_text);
        if self.settings.windows_notify {
            crate::melden::windows_text(&kopf, &format!("{}\n{}", rec.title, rec.location), &rec.url);
        }
        let s = &self.settings;
        if s.telegram_enabled && !s.telegram_token.is_empty() && !s.telegram_chat.is_empty() {
            let text = format!("{kopf}\n{}\n{}", rec.title, rec.url);
            let url = format!("https://api.telegram.org/bot{}/sendMessage", s.telegram_token);
            if let Err(e) = ureq::post(&url).send_form(&[("chat_id", s.telegram_chat.as_str()), ("text", text.as_str())]) {
                self.log(format!("Telegram: {e}"));
            }
        }
    }

    fn telegram(&self, rec: &AdRecord) -> bool {
        let s = &self.settings;
        if !s.telegram_enabled || s.telegram_token.is_empty() || s.telegram_chat.is_empty() {
            return false;
        }
        match telegram_senden(s, &telegram_text(rec, s), true) {
            Ok(()) => true,
            Err(e) => {
                self.log(format!("Telegram: {e}"));
                false
            }
        }
    }

    fn cycle(&mut self, force_full: bool) -> Result<(), FetchError> {
        self.market.reset_budget();
        let full = force_full || now_ts() - self.store.last_full_scan > self.settings.full_scan_hours.max(1) as i64 * 3600;
        let n = self.scan(full)?;
        if !full {
            self.log(format!("{n} neue Anzeigen"));
        }
        // Zuerst fehlende/veraltete Preise bereits gelesener Anzeigen, dann neue Anzeigen
        self.catch_up();
        self.process_queue()?;
        Ok(())
    }

    fn reevaluate_all(&mut self) {
        self.market.reset_budget();
        let ids: Vec<String> = self.store.ads.iter().map(|a| a.id.clone()).collect();
        self.log(format!("Bewerte {} Anzeigen neu", ids.len()));
        for id in ids {
            self.poll_commands();
            if self.stop_requested() {
                break;
            }
            let Some(mut rec) = self.store.ads.iter().find(|a| a.id == id).cloned() else { continue };
            self.status(format!("Bewerten: {}", rec.title));
            if rec.travel.is_none() {
                rec.travel = self.compute_travel(&rec);
            }
            self.evaluate_record(&mut rec, true, true);
            self.store.upsert(rec.clone());
            self.emit(Event::Ad(Box::new(rec)));
        }
        self.save();
        self.log("Neubewertung fertig");
    }
}

/// Nachricht an den eingestellten Telegram-Chat. `html`: Text enthält <b> und Links.
pub fn telegram_senden(s: &Settings, text: &str, html: bool) -> Result<(), String> {
    if s.telegram_token.trim().is_empty() || s.telegram_chat.trim().is_empty() {
        return Err("Bot-Token und Chat-ID fehlen".into());
    }
    let url = format!("https://api.telegram.org/bot{}/sendMessage", s.telegram_token.trim());
    let mut felder = vec![("chat_id", s.telegram_chat.trim()), ("text", text), ("disable_web_page_preview", "true")];
    if html {
        felder.push(("parse_mode", "HTML"));
    }
    ureq::post(&url).send_form(&felder).map(|_| ()).map_err(|e| e.to_string())
}

pub fn telegram_text(rec: &AdRecord, s: &Settings) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let v = &rec.valuation;
    let mut lines = vec![
        format!("<b>{}</b>", esc(&rec.title)),
        format!(
            "Preis {}{} · Worst Case {:.0} € · Differenz {:+.0} € · Möglich {:.0} €",
            rec.price.map(|p| format!("{p:.0} €")).unwrap_or_else(|| rec.price_text.clone()),
            if rec.negotiable { " VB" } else { "" },
            v.worst,
            v.diff.unwrap_or(0.0),
            v.possible
        ),
    ];
    for p in &v.parts {
        if let Some(val) = p.value {
            let mark = match p.origin {
                crate::valuation::Origin::Estimated => ", geschätzt",
                crate::valuation::Origin::NurMoeglich => ", nur im möglichen Wert",
                _ => "",
            };
            lines.push(format!("- {}: {:.0} €{mark}", esc(&p.label), val));
        }
    }
    if let Some(t) = &rec.travel {
        lines.push(format!("Fahrt {:.0} km · {} · hin und zurück {:.2} €", t.km, crate::travel::fmt_minutes(t.minutes), s.travel.round_trip_cost(t)));
    }
    // Hinweise wie "Vorsicht: nur 20 % vom Marktwert" oder "Nur Zubehör" gehören in die Nachricht
    for w in v.warnings.iter().filter(|w| w.starts_with("Vorsicht") || w.starts_with("Nur Zubehör")) {
        lines.push(format!("⚠ {}", esc(w)));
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
        let mut st = State {
            settings,
            store: Store::load(&dir),
            market,
            fetcher,
            router: Router::new(),
            location: None,
            events: ev_tx,
            repaint,
            abort: abort2,
            cmds: cmd_rx,
            deferred: Vec::new(),
            running: false,
            shutdown: false,
        };
        st.market.verkaeufe_setzen(&st.store.verkaeufe);
        // Gespeicherte Anzeigen mit gespeicherten Preisen bewerten – ohne Netzabruf
        let mut ads = std::mem::take(&mut st.store.ads);
        for rec in ads.iter_mut() {
            st.evaluate_record(rec, true, false);
            if rec.posted_ts == 0 {
                rec.posted_ts = posted_ts(&rec.posted, Some(&rec.first_seen));
            }
        }
        st.store.ads = ads;
        st.emit(Event::Loaded(st.store.ads.clone()));
        st.stats();
        if !st.store.ads.is_empty() {
            st.log(format!("{} Anzeigen geladen, {} in Warteschlange", st.store.ads.len(), st.store.queue.len()));
        }
        let mut next: Option<Instant> = None;
        let mut backoff = 1u32;
        loop {
            if st.shutdown {
                break;
            }
            let cmd = if !st.deferred.is_empty() {
                Some(st.deferred.remove(0))
            } else {
                let timeout = match (st.running, next) {
                    (true, Some(t)) => t.saturating_duration_since(Instant::now()),
                    _ => Duration::from_secs(3600),
                };
                match st.cmds.recv_timeout(timeout) {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            };
            let mut run: Option<bool> = None; // Some(komplett)
            match cmd {
                Some(Cmd::Start) => {
                    st.running = true;
                    run = Some(false);
                    st.emit(Event::Running(true));
                }
                Some(Cmd::Stop) => {
                    st.running = false;
                    next = None;
                    st.emit(Event::Running(false));
                    st.status("Gestoppt");
                }
                Some(Cmd::CheckNow) => run = Some(false),
                Some(Cmd::FullScan) => run = Some(true),
                Some(Cmd::Reevaluate) => {
                    st.abort.store(false, Ordering::SeqCst);
                    st.emit(Event::Busy(true));
                    st.reevaluate_all();
                    st.emit(Event::Busy(false));
                    st.status("Bereit");
                }
                Some(Cmd::AnalyzeUrl(u)) => {
                    st.emit(Event::Busy(true));
                    st.analyze_url(&u);
                    st.emit(Event::Busy(false));
                }
                Some(Cmd::RefreshAd { id, force }) => {
                    st.emit(Event::Busy(true));
                    st.refresh_ad(&id, force);
                    st.emit(Event::Busy(false));
                }
                Some(Cmd::Settings(s)) => {
                    *st.fetcher.delay.lock().unwrap() = (s.delay_min, s.delay_max);
                    *st.market.settings.lock().unwrap() = s.market.clone();
                    st.settings = *s;
                    st.reevaluate_offline();
                    st.log("Einstellungen gespeichert");
                }
                Some(Cmd::Mark { id, starred, hidden, note }) => st.mark(&id, starred, hidden, note),
                Some(Cmd::TestNachricht(s)) => match telegram_senden(&s, "PC-Check · Testnachricht: Telegram ist richtig eingerichtet", false) {
                    Ok(()) => st.log("Telegram: Testnachricht gesendet"),
                    Err(e) => st.log(format!("Telegram: Testnachricht fehlgeschlagen · {e}")),
                },
                Some(Cmd::ClearCache) => {
                    st.market.clear_cache();
                    st.log("Preis-Cache geleert");
                    st.stats();
                }
                Some(Cmd::Shutdown) => break,
                None => {
                    if st.running {
                        run = Some(false);
                    }
                }
            }
            if let Some(full) = run {
                st.abort.store(false, Ordering::SeqCst);
                st.emit(Event::Busy(true));
                match st.cycle(full) {
                    Ok(()) => backoff = 1,
                    Err(FetchError::Blocked(e)) => {
                        backoff = (backoff * 2).min(8);
                        st.log(format!("Gesperrt, {e}, Pause {} min", st.settings.interval_min * backoff));
                    }
                    Err(e) => st.log(format!("Fehler: {e}")),
                }
                st.save();
                st.emit(Event::Busy(false));
                if st.running {
                    // Warteschlange nicht leer -> bald weitermachen
                    let mins = if !st.store.queue.is_empty() && backoff == 1 { 1 } else { st.settings.interval_min.max(1) * backoff };
                    next = Some(Instant::now() + Duration::from_secs(mins as u64 * 60));
                    let left = st.store.queue.len();
                    st.status(format!(
                        "Nächste Runde {}{}",
                        (chrono::Local::now() + chrono::Duration::minutes(mins as i64)).format("%H:%M"),
                        if left > 0 { format!(" · {left} warten") } else { String::new() }
                    ));
                } else {
                    st.status("Bereit");
                }
            }
        }
        st.save();
    });
    Worker { tx, rx, abort }
}

/// Nennt der Titel ein Teil, das sich lohnt (CPU, Grafikkarte, Mainboard, RAM, Speicher) oder ein Bundle? Gesuche nicht.
pub fn teil_im_titel(titel: &str) -> bool {
    let e = extract(titel, "");
    !e.flags.wanted && e.flags.zubehoer.is_none() && (e.flags.bundle || e.parts.iter().any(|p| matches!(p.category, Category::Cpu | Category::Gpu | Category::Mainboard | Category::Ram | Category::Storage)))
}

#[cfg(test)]
mod teile_tests {
    #[test]
    fn teile_im_titel_erkennen() {
        assert!(super::teil_im_titel("ASUS TUF Gaming GeForce RTX 3080 OC 12GB (OVP)"));
        assert!(super::teil_im_titel("32GB DDR4-2666 RAM Arbeitsspeicher"));
        assert!(super::teil_im_titel("AMD Ryzen 9 7950X3D Prozessor mit OVP"));
        assert!(!super::teil_im_titel("HP Color LaserJet CP4525DN Drucker"));
        assert!(!super::teil_im_titel("Iiyama G-Master Gaming Monitor"));
        assert!(!super::teil_im_titel("Suche RTX 3080"), "Gesuche nicht");
    }
}
