#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! PC-Check – Oberfläche (egui).

use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};
use std::time::{Duration, Instant};
use pc_check::extract::extract;
use pc_check::market::{MarketService, PriceBasis};
use pc_check::model::Extraction;
use pc_check::monitor::{self, Cmd, Event, Stats, Worker};
use pc_check::net::Fetcher;
use pc_check::bestand::{self, Bestand, Status};
use pc_check::store::{data_dir, AdRecord, Settings};
use pc_check::travel::{fmt_minutes, TravelSettings};
use pc_check::valuation::{art, evaluate, Art, Origin, PartValue, Valuation};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

// Unveränderte Kopie aus dem Plugin rust-app-umgebung: Start als Tab in der App-Umgebung und Design Minimal Dark
mod umgebung;
use umgebung::theme::{self, BLUE, PROGRESS as GREEN, RED, YELLOW as AMBER};

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Ads,
    Bestand,
    Preise,
    Analyze,
    Settings,
    Log,
}

/// Ergebnis einer Marktwert-Abfrage für ein Teil im Bestand
struct Marktwert {
    id: u64,
    wert: Option<f64>,
    /// Erkannte Kategorie, für Teile von Hand ohne Kategorie
    kategorie: Option<pc_check::model::Category>,
    link: Option<String>,
    ka_link: Option<String>,
    quelle: String,
    detail: String,
}

#[derive(PartialEq, Clone, Copy)]
enum Filter {
    All,
    SuperDeals,
    Deals,
    PossibleDeals,
    Priced,
    Complete,
    Starred,
    PriceDrop,
    Neu,
    Suche,
    Teile,
    Gone,
    Hidden,
}

impl Filter {
    const ALL: [Filter; 13] = [
        Filter::All,
        Filter::SuperDeals,
        Filter::Deals,
        Filter::PossibleDeals,
        Filter::Priced,
        Filter::Complete,
        Filter::Starred,
        Filter::PriceDrop,
        Filter::Neu,
        Filter::Suche,
        Filter::Teile,
        Filter::Gone,
        Filter::Hidden,
    ];
    fn name(self) -> &'static str {
        match self {
            Filter::All => "Alle",
            Filter::SuperDeals => "Super Deals",
            Filter::Deals => "Deals",
            Filter::PossibleDeals => "Mögliche Deals",
            Filter::Priced => "Mit Teilewert",
            Filter::Complete => "Komplett-PCs",
            Filter::Starred => "Gemerkt",
            Filter::PriceDrop => "Preis gesenkt",
            Filter::Neu => "Neu seit dem letzten Start",
            Filter::Suche => "Suchaufträge",
            Filter::Teile => "Einzelteile und Bundles",
            Filter::Gone => "Offline",
            Filter::Hidden => "Ausgeblendet",
        }
    }
}

use pc_check::melden::preis_vorher;

#[derive(PartialEq, Clone, Copy)]
enum Sort {
    Newest,
    Savings,
    Ratio,
    PriceAsc,
    Ausschlachten,
}

impl Sort {
    const ALL: [Sort; 5] = [Sort::Newest, Sort::Savings, Sort::Ratio, Sort::PriceAsc, Sort::Ausschlachten];
    fn name(self) -> &'static str {
        match self {
            Sort::Newest => "Neueste",
            Sort::Savings => "Größte Ersparnis",
            Sort::Ratio => "Bester Faktor",
            Sort::PriceAsc => "Günstigste",
            Sort::Ausschlachten => "Ausschlachten",
        }
    }
}

/// Was ein Klick oder Ziehen auf einen Spaltenkopf auslöst
enum KopfAktion {
    /// nach dieser Spalte sortieren (Spalten-Nummer)
    Sortieren(usize),
    /// Spalte von Position zu Position verschieben
    Verschieben(usize, usize),
    /// Spalten wieder in der ursprünglichen Reihenfolge
    SpaltenZuruecksetzen,
}

/// Spaltenkopf einer Tabelle: Klick sortiert, Ziehen verschiebt die Spalte. `vorher` sind die Kopfbereiche des
/// letzten Frames, `rects` sammelt die dieses Frames.
#[allow(clippy::too_many_arguments)]
fn kopf_zelle(
    ui: &mut egui::Ui,
    tabelle: &str,
    pos: usize,
    spalte: usize,
    text: &str,
    tip: &str,
    sort: Option<(usize, bool)>,
    accent: Color32,
    vorher: &[egui::Rect],
    rects: &mut Vec<egui::Rect>,
    aktion: &mut Option<KopfAktion>,
) {
    let rect = ui.max_rect();
    rects.push(rect);
    let resp = ui.interact(rect, egui::Id::unique(("spaltenkopf", tabelle, spalte)), egui::Sense::click_and_drag());
    let aktiv = sort.filter(|(s, _)| *s == spalte);
    let pfeil = match aktiv {
        Some((_, true)) => " ▼",
        Some((_, false)) => " ▲",
        None => "",
    };
    ui.label(RichText::new(format!("{text}{pfeil}")).color(if aktiv.is_some() { accent } else { theme::TEXT_STRONG }));
    let rechts: Vec<f32> = vorher.iter().map(|r| r.right()).collect();
    if resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some(p) = ui.ctx().pointer_latest_pos() {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("spaltenkopf_ziehen", tabelle))));
            // Markierung, wo die Spalte landet: links oder rechts der Zielspalte
            if let Some(ziel) = pc_check::ansicht::ziel_position(&rechts, p.x).filter(|z| *z != pos) {
                let z = vorher[ziel];
                let x = if ziel < pos { z.left() } else { z.right() };
                painter.line_segment([egui::pos2(x, z.top()), egui::pos2(x, z.bottom() + 6.0)], egui::Stroke::new(3.0, accent));
            }
            painter.text(p + egui::vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(14.0), accent);
        }
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.drag_stopped() {
        if let Some(ziel) = ui.ctx().pointer_latest_pos().and_then(|p| pc_check::ansicht::ziel_position(&rechts, p.x)) {
            if ziel != pos {
                *aktion = Some(KopfAktion::Verschieben(pos, ziel));
            }
        }
    } else if resp.clicked() {
        *aktion = Some(KopfAktion::Sortieren(spalte));
    }
    resp.context_menu(|ui| {
        if ui.button("Spaltenreihenfolge zurücksetzen").clicked() {
            *aktion = Some(KopfAktion::SpaltenZuruecksetzen);
            ui.close();
        }
    });
    let hilfe = "Klicken sortiert, ziehen verschiebt die Spalte, Rechtsklick setzt die Reihenfolge zurück";
    resp.on_hover_text(if tip.is_empty() { hilfe.to_string() } else { format!("{tip}\n{hilfe}") });
}

/// Spalten der Anzeigenliste: Name und Hinweis
const ANZEIGEN_SPALTEN: [(&str, &str); 6] = [
    ("Anzeige", ""),
    ("Preis", ""),
    ("Worst Case", "Genannte Teile mit Marktpreis"),
    ("Möglich", "Worst Case plus Schätzungen"),
    ("Differenz", "Worst Case minus Preis und Fahrt"),
    ("Status", ""),
];

/// Anzeigen nach einer Spalte sortieren; fehlende Werte stehen immer am Ende
fn anzeigen_sortieren(v: &mut [&AdRecord], spalte: usize, absteigend: bool) {
    use pc_check::ansicht::zahl_vergleich;
    let rang = |a: &AdRecord| {
        if a.gone_since.is_some() {
            -1.0
        } else if a.valuation.super_deal {
            3.0
        } else if a.valuation.is_deal {
            2.0
        } else if a.valuation.possible_deal {
            1.0
        } else {
            0.0
        }
    };
    let worst = |a: &AdRecord| (a.valuation.worst > 0.0).then_some(a.valuation.worst);
    v.sort_by(|a, b| match spalte {
        0 => {
            let (x, y) = (a.title.to_lowercase(), b.title.to_lowercase());
            if absteigend {
                y.cmp(&x)
            } else {
                x.cmp(&y)
            }
        }
        1 => zahl_vergleich(a.price, b.price, absteigend),
        2 => zahl_vergleich(worst(a), worst(b), absteigend),
        3 => zahl_vergleich((a.valuation.possible > 0.0).then_some(a.valuation.possible), (b.valuation.possible > 0.0).then_some(b.valuation.possible), absteigend),
        4 => zahl_vergleich(a.valuation.diff.filter(|_| worst(a).is_some()), b.valuation.diff.filter(|_| worst(b).is_some()), absteigend),
        _ => zahl_vergleich(Some(rang(a)), Some(rang(b)), absteigend).then(zahl_vergleich(a.valuation.diff, b.valuation.diff, true)),
    });
}

fn basis_name(b: PriceBasis) -> &'static str {
    match b {
        PriceBasis::EbayFirst => "eBay bevorzugt",
        PriceBasis::KleinanzeigenFirst => "Kleinanzeigen bevorzugt",
        PriceBasis::Average => "Mittelwert",
        PriceBasis::Lower => "Niedrigerer Wert",
    }
}

struct App {
    dir: PathBuf,
    settings: Settings,
    edit: Settings,
    ads: Vec<AdRecord>,
    selected: Option<String>,
    worker: Worker,
    market: Arc<MarketService>,
    tab: Tab,
    filter: Filter,
    /// Nur Anzeigen mit dieser Teileart, etwa nur Grafikkarten
    teil_art: Option<pc_check::model::Category>,
    sort: Sort,
    search: String,
    status: String,
    running: bool,
    busy: bool,
    log: Vec<String>,
    url_input: String,
    url_error: Option<String>,
    /// Anzeigen, deren fehlende Preise schon mit Vorrang angefordert wurden
    refresh_requested: HashSet<String>,
    /// Anzeigen mit Ausschlusswörtern. Neu berechnet, wenn sich Anzeigen (Zähler) oder Wörter ändern
    ausgeschlossen: HashSet<String>,
    ausschluss_fuer: (u64, String),
    ads_stand: u64,
    stats: Stats,
    /// Eingabe Startpunkt Breite, Länge
    home_text: [String; 2],
    accent: Color32,
    // Text prüfen
    a_title: String,
    a_price: String,
    a_desc: String,
    a_result: Option<Valuation>,
    a_rx: Option<Receiver<(Extraction, Valuation)>>,
    a_busy: bool,
    /// Notiz der gewählten Anzeige während der Eingabe: Anzeigen-ID und Text
    notiz: (String, String),
    /// Start davor, im Format von `first_seen`. Leer beim allerersten Start
    neu_ab: String,
    /// Gewählte Anzeige und seit wann, für die verzögerte Preisabfrage
    gewaehlt: Option<(String, Instant)>,
    /// Zuletzt gesetzter Fenstertitel. Die App-Umgebung zeigt ihn im Tab und auf der Kachel.
    fenstertitel: String,
    /// Gekaufte PCs und ihre Teile für den Wiederverkauf
    bestand: Bestand,
    /// Welche Teile die Bestandsseite zeigt
    bestand_ansicht: bestand::Ansicht,
    /// Suche im Bestand nach Teil oder Kauf
    bestand_suche: String,
    /// Reihenfolge der Käufe
    bestand_sort: bestand::KaufSort,
    /// Für ein gemeinsames Inserat ausgewählte Teile, auch aus verschiedenen Käufen
    auswahl: HashSet<u64>,
    /// Seit wann der Bestand ungespeicherte Änderungen hat
    bestand_geaendert: Option<Instant>,
    /// Zeitstempel von bestand.json nach dem letzten eigenen Laden oder Speichern: Ändert ein anderes
    /// Programm die Datei, etwa die App Verkauf, liest PC-Check sie neu ein
    bestand_stand: Option<std::time::SystemTime>,
    bestand_geprueft: Instant,
    /// Kauf, dessen Entfernen noch bestätigt werden muss
    kauf_entfernen: Option<u64>,
    /// Laufende Abfrage von Marktwerten für Teile im Bestand: Teil-ID, Wert, eBay-Link, Quelle
    wert_rx: Option<Receiver<Vec<Marktwert>>>,
    /// Seite Teilepreise: Zeilen aus dem Preis-Cache, alle paar Sekunden neu gelesen
    preise: Vec<pc_check::teilepreise::Zeile>,
    preise_stand: Option<Instant>,
    preise_suche: String,
    preise_kategorie: Option<pc_check::model::Category>,
    /// Kaufpreis im Rechtsklick-Menü der Teilepreise und für welche Zeile er vorbelegt wurde
    preise_kaufpreis: f64,
    preise_menue: String,
    /// Spaltenköpfe im letzten Frame, als Ziel beim Ziehen
    preise_kopf: Vec<egui::Rect>,
    anzeigen_kopf: Vec<egui::Rect>,
    /// Reihenfolge der Spalten und Sortierung, gespeichert in ansicht.json
    ansicht: pc_check::ansicht::Ansicht,
    /// laufende Abfrage auf der Seite Teilepreise: Ergebnis als Text und gefundener Suchbegriff
    preise_rx: Option<Receiver<(String, Option<String>)>>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let dir = data_dir();
        let ansicht = pc_check::ansicht::Ansicht::laden(&dir);
        let mut settings = Settings::load(&dir);
        // Was seit dem letzten Start gefunden wurde, gilt als neu
        let neu_ab = std::mem::replace(&mut settings.letzter_start, chrono::Local::now().format("%Y-%m-%d %H:%M").to_string());
        settings.save(&dir);
        let fetcher = Arc::new(Fetcher::new((settings.delay_min, settings.delay_max)));
        let market = Arc::new(MarketService::new(fetcher.clone(), settings.market.clone(), Some(dir.join("market_cache.json.gz"))));
        let ctx = cc.egui_ctx.clone();
        let repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx.request_repaint());
        let worker = monitor::spawn(settings.clone(), dir.clone(), market.clone(), fetcher, repaint);
        let accent = theme::accent(settings.accent);
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, accent);
        if settings.autostart {
            let _ = worker.tx.send(Cmd::Start);
        }
        App {
            dir,
            accent,
            home_text: [coord_text(settings.travel.home_lat), coord_text(settings.travel.home_lon)],
            edit: settings.clone(),
            settings,
            ads: Vec::new(),
            selected: None,
            worker,
            market,
            tab: Tab::Ads,
            filter: Filter::All,
            teil_art: None,
            sort: Sort::ALL.get(ansicht.anzeigen_auswahl).copied().unwrap_or(Sort::Newest),
            search: String::new(),
            status: "Bereit".into(),
            running: false,
            busy: false,
            log: Vec::new(),
            url_input: String::new(),
            url_error: None,
            refresh_requested: HashSet::new(),
            ausgeschlossen: HashSet::new(),
            ausschluss_fuer: (u64::MAX, String::new()),
            ads_stand: 0,
            stats: Stats::default(),
            a_title: String::new(),
            a_price: String::new(),
            a_desc: String::new(),
            a_result: None,
            a_rx: None,
            a_busy: false,
            notiz: (String::new(), String::new()),
            neu_ab,
            gewaehlt: None,
            fenstertitel: String::new(),
            bestand: Bestand::laden(&data_dir()),
            bestand_ansicht: bestand::Ansicht::Offen,
            bestand_suche: String::new(),
            bestand_sort: bestand::KaufSort::Neueste,
            auswahl: HashSet::new(),
            bestand_geaendert: None,
            bestand_stand: std::fs::metadata(data_dir().join("bestand.json")).and_then(|m| m.modified()).ok(),
            bestand_geprueft: Instant::now(),
            kauf_entfernen: None,
            wert_rx: None,
            preise: Vec::new(),
            preise_stand: None,
            preise_suche: String::new(),
            preise_kategorie: None,
            preise_kaufpreis: 0.0,
            preise_menue: String::new(),
            preise_kopf: Vec::new(),
            anzeigen_kopf: Vec::new(),
            ansicht,
            preise_rx: None,
        }
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.worker.tx.send(cmd);
    }

    fn poll_events(&mut self) {
        while let Ok(ev) = self.worker.rx.try_recv() {
            match ev {
                Event::Log(l) => {
                    self.log.push(l);
                    if self.log.len() > 2000 {
                        self.log.drain(..500);
                    }
                }
                Event::Status(s) => self.status = s,
                Event::Running(r) => self.running = r,
                Event::Busy(b) => self.busy = b,
                Event::Ad(ad) => {
                    if ad.valuation.pending == 0 {
                        self.refresh_requested.remove(&ad.id);
                    }
                    match self.ads.iter().position(|a| a.id == ad.id) {
                        Some(i) => self.ads[i] = *ad,
                        None => self.ads.insert(0, *ad),
                    }
                    self.ads_stand += 1;
                }
                Event::Loaded(ads) => {
                    self.ads = ads;
                    self.ads_stand += 1;
                }
                Event::Removed(ids) => {
                    self.ads.retain(|a| !ids.contains(&a.id));
                    self.ads_stand += 1;
                }
                Event::Select(id) => {
                    self.selected = Some(id);
                    self.tab = Tab::Ads;
                    self.filter = Filter::All;
                    self.url_error = None;
                    self.url_input.clear();
                }
                Event::UrlError(e) => self.url_error = Some(e),
                Event::Stats(s) => self.stats = s,
            }
        }
        if let Some(rx) = &self.preise_rx {
            if let Ok((text, gefunden)) = rx.try_recv() {
                self.status = text;
                // "rtx 1080" gibt es nicht, gefunden wurde "gtx 1080": Suche anpassen, damit die Zeile zu sehen ist
                if let Some(g) = gefunden {
                    self.preise_suche = g;
                }
                self.preise_rx = None;
                self.preise_stand = None;
            }
        }
        if let Some(rx) = &self.wert_rx {
            if let Ok(werte) = rx.try_recv() {
                let mut n = 0;
                for m in werte {
                    if let Some(t) = self.bestand.kaeufe.iter_mut().flat_map(|k| k.teile.iter_mut()).find(|t| t.id == m.id) {
                        if let Some(w) = m.wert {
                            n += usize::from(t.schaetzung != Some(w));
                            t.marktwert_setzen(w);
                            t.quelle = m.quelle;
                            t.marktdetail = m.detail;
                        }
                        if t.kategorie.is_none() {
                            t.kategorie = m.kategorie;
                        }
                        if t.link.is_none() {
                            t.link = m.link;
                        }
                        if t.ka_link.is_none() {
                            t.ka_link = m.ka_link;
                        }
                    }
                }
                self.wert_rx = None;
                self.bestand_speichern();
                self.status = format!("Marktwerte abgefragt · {n} geändert");
            }
        }
        if let Some(rx) = &self.a_rx {
            if let Ok((_, v)) = rx.try_recv() {
                self.a_result = Some(v);
                self.a_busy = false;
                self.a_rx = None;
            }
        }
    }

    /// Gefunden nach dem vorigen Start der App
    fn ist_neu(&self, a: &AdRecord) -> bool {
        !self.neu_ab.is_empty() && a.first_seen > self.neu_ab
    }

    /// Ausgeblendet von Hand oder durch ein Ausschlusswort. Gemerkte bleiben sichtbar.
    fn versteckt(&self, a: &AdRecord) -> bool {
        a.hidden || (!a.starred && self.ausgeschlossen.contains(&a.id))
    }

    fn ausschluss_aktualisieren(&mut self) {
        let schluessel = (self.ads_stand, self.settings.exclude_words.clone());
        if self.ausschluss_fuer != schluessel {
            self.ausgeschlossen = self.ads.iter().filter(|a| self.settings.ausgeschlossen(a)).map(|a| a.id.clone()).collect();
            self.ausschluss_fuer = schluessel;
        }
    }

    fn visible(&self) -> Vec<&AdRecord> {
        let q = self.search.to_lowercase();
        let mut v: Vec<&AdRecord> = self
            .ads
            .iter()
            // Ausgeblendete nur unter "Ausgeblendet", Gemerkte auch offline
            .filter(|a| (self.filter == Filter::Hidden) == self.versteckt(a))
            .filter(|a| match self.filter {
                Filter::Starred | Filter::Hidden => true,
                f => (f == Filter::Gone) == a.gone_since.is_some(),
            })
            .filter(|a| match self.filter {
                Filter::All | Filter::Gone | Filter::Hidden => true,
                Filter::Starred => a.starred,
                Filter::Neu => self.ist_neu(a),
                Filter::Suche => pc_check::suchauftrag::treffer(&self.settings.suchauftraege, a).is_some(),
                Filter::Teile => matches!(art(&a.extraction), Art::Einzelteil | Art::Bundle),
                Filter::PriceDrop => preis_vorher(a).is_some(),
                Filter::SuperDeals => a.valuation.super_deal,
                Filter::Deals => a.valuation.is_deal,
                Filter::PossibleDeals => a.valuation.possible_deal,
                Filter::Priced => a.price.is_some() && a.valuation.possible > 0.0,
                Filter::Complete => a.extraction.flags.complete_pc,
            })
            .filter(|a| self.teil_art.is_none_or(|c| a.extraction.has(c)))
            .filter(|a| q.is_empty() || a.title.to_lowercase().contains(&q) || a.description.to_lowercase().contains(&q))
            .collect();
        let num = |x: Option<f64>, default: f64| x.unwrap_or(default);
        match self.sort {
            Sort::Newest => v.sort_by(|a, b| b.posted_ts.cmp(&a.posted_ts).then(b.first_seen.cmp(&a.first_seen))),
            Sort::Savings => v.sort_by(|a, b| num(b.valuation.diff, -1e9).total_cmp(&num(a.valuation.diff, -1e9))),
            Sort::Ratio => v.sort_by(|a, b| num(b.valuation.ratio, 0.0).total_cmp(&num(a.valuation.ratio, 0.0))),
            Sort::PriceAsc => v.sort_by(|a, b| num(a.price, 1e9).total_cmp(&num(b.price, 1e9))),
            // Gewinn beim Einzelverkauf nach Kosten je Teil, dazu Netzteil, Gehäuse und HDDs
            Sort::Ausschlachten => {
                let k = self.settings.verkauf_kosten;
                let wert = |a: &AdRecord| bestand::einzelverkauf(&a.valuation, k).map(|e| e.gewinn + e.zubrot).unwrap_or(-1e9);
                v.sort_by(|a, b| wert(b).total_cmp(&wert(a)));
            }
        }
        // Sortierung per Spaltenkopf geht vor
        if let Some((spalte, absteigend)) = self.ansicht.anzeigen_sort {
            anzeigen_sortieren(&mut v, spalte, absteigend);
        }
        v
    }

    /// Leiste oben: Aktionen links, Link-Prüfung rechts
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Hauptaktion: Starten in Läuft-Grün, Stoppen in Rot
            if self.running {
                if theme::action_button(ui, "Überwachung stoppen", RED).clicked() {
                    self.worker.abort.store(true, Ordering::SeqCst);
                    self.send(Cmd::Stop);
                }
            } else if theme::action_button(ui, "Überwachung starten", theme::RUNNING).clicked() {
                self.send(Cmd::Start);
            }
            if ui.add_enabled(!self.busy, egui::Button::new("Jetzt prüfen")).on_hover_text("Neueste Anzeigen abrufen").clicked() {
                self.send(Cmd::CheckNow);
            }
            if ui.add_enabled(!self.busy, egui::Button::new("Alle Angebote durchsuchen")).on_hover_text("Alle Ergebnisseiten der Suche").clicked() {
                self.send(Cmd::FullScan);
            }
            if ui.add_enabled(!self.busy, egui::Button::new("Alle neu bewerten")).on_hover_text("Erkennung und Preise neu berechnen").clicked() {
                self.send(Cmd::Reevaluate);
            }
            if self.busy && ui.button("Abbrechen").clicked() {
                self.worker.abort.store(true, Ordering::SeqCst);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let go = ui.button("Bewerten").clicked();
                let resp = ui.add(egui::TextEdit::singleline(&mut self.url_input).hint_text("Kleinanzeigen-Link einfügen").desired_width(340.0));
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (go || enter) && !self.url_input.trim().is_empty() {
                    self.send(Cmd::AnalyzeUrl(self.url_input.trim().to_string()));
                    self.url_error = None;
                    self.status = "Link wird geprüft".into();
                }
                if let Some(e) = &self.url_error {
                    ui.label(RichText::new(e).color(RED));
                }
            });
        });
    }

    /// Seitenleiste wie in Millennium: Name in Akzentfarbe, Navigation, Zähler, Status
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("PC-Check").size(17.0).strong().color(self.accent));
        });
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{} · {} km", self.settings.location, self.settings.radius_km)).small().color(theme::TEXT_MUTED));
        });
        ui.add_space(14.0);
        ui.spacing_mut().item_spacing.y = 4.0;
        for (t, name) in [(Tab::Ads, "Anzeigen"), (Tab::Bestand, "Bestand"), (Tab::Preise, "Teilepreise"), (Tab::Analyze, "Text prüfen"), (Tab::Settings, "Einstellungen"), (Tab::Log, "Protokoll")] {
            if theme::nav_item(ui, self.tab == t, name, self.accent).clicked() {
                self.tab = t;
            }
        }
        ui.add_space(18.0);
        let online: Vec<&AdRecord> = self.ads.iter().filter(|a| a.gone_since.is_none() && !self.versteckt(a)).collect();
        let super_deals = online.iter().filter(|a| a.valuation.super_deal).count();
        let deals = online.iter().filter(|a| a.valuation.is_deal).count();
        let possible = online.iter().filter(|a| a.valuation.possible_deal).count();
        let gemerkt = self.ads.iter().filter(|a| a.starred && !a.hidden).count();
        let count = |ui: &mut egui::Ui, n: usize, text: &str, color: Color32| {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(n.to_string()).strong().color(color));
                ui.label(RichText::new(text).color(theme::TEXT_MUTED));
            });
        };
        // Klick auf einen Zähler zeigt genau diese Anzeigen; der aktive leuchtet in der Akzentfarbe
        let mut gewaehlt: Option<Filter> = None;
        ui.scope(|ui| {
            ui.style_mut().interaction.selectable_labels = false;
            let aktiv_filter = (self.tab == Tab::Ads).then_some(self.filter);
            let accent = self.accent;
            let mut zaehler = |ui: &mut egui::Ui, n: usize, text: &str, color: Color32, f: Filter, tip: &str| {
                let aktiv = aktiv_filter == Some(f);
                // Platz für den Hover-Verlauf unter dem Text reservieren
                let unter = ui.painter().add(egui::Shape::Noop);
                let r = ui
                    .horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(RichText::new(n.to_string()).strong().color(color));
                        ui.label(RichText::new(text).color(if aktiv { accent } else { theme::TEXT_MUTED }));
                    })
                    .response;
                let r = ui.interact(r.rect, egui::Id::unique(("zaehler", text)), egui::Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    ui.painter().set(unter, theme::fade_mesh(r.rect, theme::SURFACE));
                }
                if r.on_hover_text(tip).clicked() {
                    gewaehlt = Some(f);
                }
            };
            zaehler(ui, online.len(), "online", theme::TEXT, Filter::All, "Alle Anzeigen, die online sind");
            zaehler(ui, super_deals, "Super Deals", GREEN, Filter::SuperDeals, "Beide Schwellen erreicht: Mindestersparnis und Mindestfaktor");
            zaehler(ui, deals, "Deals", GREEN, Filter::Deals, "Mindestens eine der beiden Schwellen erreicht, Super Deals eingeschlossen");
            zaehler(ui, possible, "Mögliche Deals", BLUE, Filter::PossibleDeals, "Deal nur mit geschätzten Teilen, Netzteil, Gehäuse und Kühler");
            if gemerkt > 0 {
                zaehler(ui, gemerkt, "gemerkt", theme::PRESENT, Filter::Starred, "Gemerkte Anzeigen, auch offline");
            }
        });
        if let Some(f) = gewaehlt {
            self.tab = Tab::Ads;
            self.filter = f;
            // Damit die Liste genau die gezählten Anzeigen zeigt
            self.search.clear();
            self.teil_art = None;
        }
        // Bestand auf einen Blick: was liegt, was ist inseriert, was wartet zu lange
        let (lager, inseriert, lange, uebergabe) = self.bestand.lage(chrono::Utc::now().timestamp());
        if lager + inseriert + uebergabe > 0 {
            ui.add_space(8.0);
            if lager > 0 {
                count(ui, lager, "im Lager", theme::TEXT);
            }
            if inseriert > 0 {
                count(ui, inseriert, "inseriert", BLUE);
            }
            if lange > 0 {
                count(ui, lange, "lange inseriert", theme::YELLOW);
            }
            if uebergabe > 0 {
                count(ui, uebergabe, "zu versenden", theme::YELLOW);
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(6.0);
                if self.busy {
                    ui.spinner();
                }
                ui.label(RichText::new(&self.status).small().color(theme::TEXT_MUTED));
            });
        });
    }

    fn ads_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("filter").selected_text(self.filter.name()).show_ui(ui, |ui| {
                for f in Filter::ALL {
                    ui.selectable_value(&mut self.filter, f, f.name());
                }
            });
            // Teileart: etwa nur Anzeigen mit Grafikkarte, für die Jagd nach Einzelteilen
            let art_text = self.teil_art.map(|c| c.name()).unwrap_or("Alle Teile");
            egui::ComboBox::from_id_salt("teil_art").selected_text(art_text).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.teil_art, None, "Alle Teile");
                for c in [
                    pc_check::model::Category::Gpu,
                    pc_check::model::Category::Cpu,
                    pc_check::model::Category::Mainboard,
                    pc_check::model::Category::Ram,
                    pc_check::model::Category::Storage,
                    pc_check::model::Category::Psu,
                ] {
                    ui.selectable_value(&mut self.teil_art, Some(c), c.name());
                }
            });
            // Sortiert gerade ein Spaltenkopf, zeigt die Auswahl ihn; eine Auswahl hier hebt ihn wieder auf
            let sort_text = match self.ansicht.anzeigen_sort {
                Some((s, ab)) => format!("{} {}", ANZEIGEN_SPALTEN.get(s).map_or("Spalte", |x| x.0), if ab { "▼" } else { "▲" }),
                None => self.sort.name().to_string(),
            };
            egui::ComboBox::from_id_salt("sort").selected_text(sort_text).show_ui(ui, |ui| {
                for (i, s) in Sort::ALL.into_iter().enumerate() {
                    if ui.selectable_label(self.ansicht.anzeigen_sort.is_none() && self.sort == s, s.name()).clicked() {
                        self.sort = s;
                        self.ansicht.anzeigen_sort = None;
                        self.ansicht.anzeigen_auswahl = i;
                        self.ansicht.speichern(&self.dir);
                    }
                }
            });
            // Sortierung bleibt über Neustarts; zurück auf "Neueste"
            let geaendert = self.sort != Sort::Newest || self.ansicht.anzeigen_sort.is_some();
            if ui.add_enabled(geaendert, egui::Button::new("Zurücksetzen")).on_hover_text("Sortierung zurücksetzen: Neueste zuerst").clicked() {
                self.sort = Sort::Newest;
                self.ansicht.anzeigen_sort = None;
                self.ansicht.anzeigen_auswahl = 0;
                self.ansicht.speichern(&self.dir);
            }
            let suche = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Suchen · Strg+F").desired_width(220.0));
            // Strg+F springt in die Suche, Esc leert sie
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                suche.request_focus();
            }
            if (suche.has_focus() || suche.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.search.clear();
                suche.surrender_focus();
            }
            if ui.button("Als CSV").on_hover_text("Die angezeigte Liste für Excel, gespeichert unter Downloads").clicked() {
                self.csv_exportieren();
            }
        });
        ui.add_space(4.0);
        let rows: Vec<AdRecord> = self.visible().into_iter().cloned().collect();
        // Pfeiltasten wählen die nächste oder vorige Anzeige, Enter öffnet sie. Nicht, solange ein Textfeld tippt.
        let mut scroll_zu = None;
        if !rows.is_empty() && !ui.ctx().egui_wants_keyboard_input() {
            let (runter, hoch, enter) = ui.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::Enter)));
            let pos = self.selected.as_ref().and_then(|s| rows.iter().position(|a| &a.id == s));
            if runter || hoch {
                let neu = match pos {
                    None => 0,
                    Some(p) if runter => (p + 1).min(rows.len() - 1),
                    Some(p) => p.saturating_sub(1),
                };
                self.selected = Some(rows[neu].id.clone());
                scroll_zu = Some(neu);
                ui.ctx().request_repaint();
            }
            if let (true, Some(p)) = (enter, pos) {
                let _ = open::that(&rows[p].url);
            }
        }
        let mut clicked: Option<String> = None;
        let mut markiert: Option<(String, Option<bool>, Option<bool>)> = None;
        let mut gekauft: Option<String> = None;
        let mut neuer_auftrag: Option<pc_check::suchauftrag::Suchauftrag> = None;
        let im_bestand: std::collections::HashSet<String> = self.bestand.kaeufe.iter().map(|k| k.anzeige_id.clone()).filter(|i| !i.is_empty()).collect();
        let title_w = (ui.available_width() - 470.0).max(260.0);
        // Text in der Liste nicht markierbar, sonst schluckt die Textauswahl den Klick auf die Zeile
        ui.style_mut().interaction.selectable_labels = false;
        // Hover wie im Theme als Ausblend-Verlauf statt fester Fläche
        ui.visuals_mut().table.hovered_row_fill = Some(Color32::TRANSPARENT);
        let clip = ui.clip_rect();
        // Spalten in der gespeicherten Reihenfolge: Klick auf den Kopf sortiert, Ziehen verschiebt die Spalte
        let order = pc_check::ansicht::reihenfolge(&self.ansicht.anzeigen_spalten, ANZEIGEN_SPALTEN.len());
        let mut tabelle = TableBuilder::new(ui).id_salt(("anzeigen", &order)).striped(true).resizable(true).sense(egui::Sense::click());
        for (i, &s) in order.iter().enumerate() {
            let (breite, mindest) = match s {
                0 => (title_w, 200.0),
                1 => (85.0, 60.0),
                2 | 3 => (90.0, 60.0),
                4 => (80.0, 60.0),
                _ => (120.0, 90.0),
            };
            tabelle = tabelle.column(if i + 1 == order.len() { Column::remainder().at_least(mindest).clip(true) } else { Column::initial(breite).at_least(mindest).clip(true) });
        }
        let tabelle = match scroll_zu {
            Some(r) => tabelle.scroll_to_row(r, None),
            None => tabelle,
        };
        let vorher = std::mem::take(&mut self.anzeigen_kopf);
        let mut kopf_rects = Vec::new();
        let mut kopf_aktion = None;
        let (sort, accent) = (self.ansicht.anzeigen_sort, self.accent);
        tabelle
            .header(22.0, |mut h| {
                for (pos, &s) in order.iter().enumerate() {
                    let (t, tip) = ANZEIGEN_SPALTEN[s];
                    h.col(|ui| kopf_zelle(ui, "anzeigen", pos, s, t, tip, sort, accent, &vorher, &mut kopf_rects, &mut kopf_aktion));
                }
            })
            .body(|body| {
                body.rows(40.0, rows.len(), |mut row| {
                    let a = &rows[row.index()];
                    let v = &a.valuation;
                    row.set_selected(self.selected.as_deref() == Some(a.id.as_str()));
                    let mut fade_slot = None;
                    for (pos, &s) in order.iter().enumerate() {
                        row.col(|ui| {
                            // Platz für den Hover-Verlauf unter dem Zeileninhalt reservieren, in der ersten Spalte
                            if pos == 0 {
                                fade_slot = Some((ui.painter().with_clip_rect(clip), ui.painter().add(egui::Shape::Noop)));
                            }
                            match s {
                                0 => {
                                    ui.vertical(|ui| {
                                        let titel = if a.starred { format!("★ {}", a.title) } else { a.title.clone() };
                                        let t = RichText::new(titel).strong();
                                        ui.label(if a.gone_since.is_some() {
                                            t.color(theme::TEXT_MUTED)
                                        } else if v.is_deal {
                                            t.color(GREEN)
                                        } else if v.possible_deal {
                                            t.color(BLUE)
                                        } else {
                                            t
                                        });
                                        let mut zeile = format!("{} · {}", a.location, a.posted);
                                        if let Some(alt) = preis_vorher(a) {
                                            zeile.push_str(&format!(" · vorher {alt:.0} €"));
                                        }
                                        // Anfang der eigenen Notiz, etwa "Samstag anrufen", vorn in Gelb
                                        let notiz = a.note.split_whitespace().collect::<Vec<_>>().join(" ");
                                        let notiz = (!notiz.is_empty()).then(|| {
                                            let kurz: String = notiz.chars().take(24).collect();
                                            if notiz.chars().count() > 24 { format!("{kurz} …") } else { kurz }
                                        });
                                        ui.horizontal(|ui| {
                                            if self.ist_neu(a) {
                                                ui.label(RichText::new("Neu").small().color(self.accent));
                                            }
                                            if im_bestand.contains(a.id.as_str()) {
                                                ui.label(RichText::new("Bestand").small().color(GREEN));
                                            }
                                            // Einzelteil oder Bundle, Versand: wichtig für Teilehändler
                                            let art = art(&a.extraction);
                                            if matches!(art, Art::Einzelteil | Art::Bundle) {
                                                ui.label(RichText::new(art.name()).small().color(BLUE));
                                            } else if art == Art::KomplettPc && !a.valuation.missing.is_empty() {
                                                // Unvollständiger PC, etwa ohne Grafikkarte: oft gut zum Ausschlachten
                                                let fehlt: Vec<&str> = a.valuation.missing.iter().map(|c| c.short()).collect();
                                                ui.label(RichText::new(format!("ohne {}", fehlt.join(", "))).small().color(BLUE));
                                            }
                                            if a.versand {
                                                ui.label(RichText::new("Versand").small().color(theme::TEXT_MUTED)).on_hover_text("Versand möglich: zählt Versandkosten statt Fahrt, wenn günstiger");
                                            }
                                            if a.valuation.verdaechtig {
                                                ui.label(RichText::new("Vorsicht").small().color(theme::YELLOW))
                                                    .on_hover_text("Verdächtig günstig, unter einem Drittel des Marktwerts: oft Betrug, Defekt oder Tausch. Beschreibung genau lesen, nur bei Abholung bar zahlen");
                                            }
                                            // OVP, Rechnung, Restgarantie: mehr Wert beim Weiterverkauf
                                            let belege: Vec<&str> = a.extraction.flags.extras.iter().map(String::as_str).filter(|x| matches!(*x, "OVP" | "Rechnung" | "Garantie")).collect();
                                            if !belege.is_empty() {
                                                ui.label(RichText::new(belege.join(" · ")).small().color(GREEN)).on_hover_text("Steigert den Wiederverkaufswert");
                                            }
                                            if let Some(n) = &notiz {
                                                ui.label(RichText::new(n).small().color(theme::YELLOW)).on_hover_text(&a.note);
                                            }
                                            ui.label(RichText::new(zeile).small().weak());
                                        });
                                    });
                                }
                                1 => {
                                    ui.label(price_text(a));
                                }
                                2 => {
                                    if v.worst > 0.0 {
                                        let lower = v.parts.iter().any(|p| p.origin == Origin::Listed && p.value.is_none());
                                        ui.label(RichText::new(format!("{}{}", if lower { "≥ " } else { "" }, eur(v.worst))).strong());
                                    } else {
                                        ui.label(RichText::new("–").weak());
                                    }
                                }
                                3 => {
                                    if v.possible > v.worst {
                                        ui.label(RichText::new(eur(v.possible)).color(BLUE));
                                    }
                                }
                                4 => {
                                    if let (Some(d), true) = (v.diff, v.worst > 0.0) {
                                        ui.label(RichText::new(signed_eur(d)).color(if d >= 0.0 { GREEN } else { RED }));
                                    }
                                }
                                _ => status_label(ui, a),
                            }
                        });
                    }
                    let resp = row.response();
                    if let (Some((painter, idx)), true) = (fade_slot, resp.hovered()) {
                        painter.set(idx, theme::fade_mesh(resp.rect, theme::SURFACE));
                    }
                    if resp.clicked() {
                        clicked = Some(a.id.clone());
                    }
                    // Rechtsklick: schnell sortieren, ohne die Detailansicht
                    resp.context_menu(|ui| {
                        if ui.button("Anzeige öffnen").clicked() {
                            let _ = open::that(&a.url);
                            ui.close();
                        }
                        if ui.button("Link kopieren").clicked() {
                            ui.ctx().copy_text(a.url.clone());
                            ui.close();
                        }
                        if ui.button(if a.starred { "Nicht mehr merken" } else { "Merken" }).clicked() {
                            markiert = Some((a.id.clone(), Some(!a.starred), None));
                            ui.close();
                        }
                        if ui.button(if a.hidden { "Einblenden" } else { "Ausblenden" }).clicked() {
                            markiert = Some((a.id.clone(), None, Some(!a.hidden)));
                            ui.close();
                        }
                        if !im_bestand.contains(a.id.as_str()) && ui.button("Gekauft · in den Bestand").clicked() {
                            gekauft = Some(a.id.clone());
                            ui.close();
                        }
                        // Mehr davon finden: Suchauftrag für das wichtigste Teil, bundesweit mit Versand
                        if let Some(s) = pc_check::suchauftrag::aus_anzeige(a) {
                            if ui.button(format!("Suchauftrag: {}", s.text())).on_hover_text("Bundesweit mit Versand, bis 75 % des Marktwerts. Ändern unter Einstellungen").clicked() {
                                neuer_auftrag = Some(s);
                                ui.close();
                            }
                        }
                    });
                });
            });
        self.anzeigen_kopf = kopf_rects;
        match kopf_aktion {
            Some(KopfAktion::Sortieren(s)) => {
                self.ansicht.anzeigen_sort = Some(pc_check::ansicht::sort_klick(self.ansicht.anzeigen_sort, s, s >= 2));
                self.ansicht.speichern(&self.dir);
            }
            Some(KopfAktion::Verschieben(von, nach)) => {
                let mut o = order.clone();
                pc_check::ansicht::verschieben(&mut o, von, nach);
                self.ansicht.anzeigen_spalten = o;
                self.ansicht.speichern(&self.dir);
            }
            Some(KopfAktion::SpaltenZuruecksetzen) => {
                self.ansicht.anzeigen_spalten.clear();
                self.ansicht.speichern(&self.dir);
            }
            None => {}
        }
        if let Some((id, starred, hidden)) = markiert {
            self.send(Cmd::Mark { id, starred, hidden, note: None });
        }
        if let Some(s) = neuer_auftrag {
            if self.settings.suchauftraege.iter().any(|x| x.begriff.eq_ignore_ascii_case(&s.begriff)) {
                self.status = format!("Suchauftrag {} gibt es schon", s.begriff);
            } else {
                self.status = format!("Suchauftrag {} angelegt", s.text());
                self.settings.suchauftraege.push(s.clone());
                self.edit.suchauftraege.push(s);
                self.settings.save(&self.dir);
                self.send(Cmd::Settings(Box::new(self.settings.clone())));
            }
        }
        if let Some(a) = gekauft.and_then(|id| self.ads.iter().find(|a| a.id == id).cloned()) {
            self.bestand.aus_anzeige(&a, chrono::Utc::now().timestamp());
            self.bestand_speichern();
            self.status = format!("{} im Bestand", a.title);
        }
        if let Some(id) = clicked {
            // Die Detailansicht wird vor der Liste gezeichnet -> neu zeichnen, damit sie sofort erscheint
            self.selected = Some(id);
            ui.ctx().request_repaint();
        }
    }

    /// Bestand zum Speichern vormerken. Geschrieben wird höchstens einmal je Sekunde und beim Beenden,
    /// nicht bei jedem Tastendruck in einem Namen.
    fn bestand_speichern(&mut self) {
        self.bestand_geaendert.get_or_insert_with(Instant::now);
    }

    /// Einmal am Tag per Windows-Meldung erinnern, was im Bestand ansteht. Nicht in der Ruhezeit.
    fn bestand_erinnern(&mut self) {
        let jetzt = chrono::Local::now();
        let heute = jetzt.format("%Y-%m-%d").to_string();
        if self.settings.bestand_erinnert == heute || !self.settings.windows_notify || self.settings.ruhezeit(chrono::Timelike::hour(&jetzt)) {
            return;
        }
        if let Some(text) = self.bestand.erinnerung(jetzt.timestamp()) {
            pc_check::melden::windows_text("PC-Check · Bestand", &text, "");
        }
        self.settings.bestand_erinnert = heute.clone();
        self.edit.bestand_erinnert = heute;
        self.settings.save(&self.dir);
    }

    fn bestand_schreiben(&mut self, sofort: bool) {
        if let Some(seit) = self.bestand_geaendert {
            if sofort || seit.elapsed() >= Duration::from_secs(1) {
                self.bestand_geaendert = None;
                if let Err(e) = self.bestand.speichern(&self.dir) {
                    self.status = format!("Bestand nicht gespeichert · {e}");
                }
                self.bestand_stand = self.bestand_zeit();
            }
        }
    }

    fn bestand_zeit(&self) -> Option<std::time::SystemTime> {
        std::fs::metadata(self.dir.join("bestand.json")).and_then(|m| m.modified()).ok()
    }

    /// Alle 2 Sekunden: Hat ein anderes Programm den Bestand geändert, etwa die App Verkauf beim Inserieren,
    /// neu einlesen. Eigene ungespeicherte Änderungen gehen vor.
    fn bestand_von_aussen(&mut self) {
        if self.bestand_geprueft.elapsed() < Duration::from_secs(2) || self.bestand_geaendert.is_some() {
            return;
        }
        self.bestand_geprueft = Instant::now();
        let stand = self.bestand_zeit();
        if stand.is_some() && stand != self.bestand_stand {
            self.bestand = Bestand::laden(&self.dir);
            self.bestand_stand = stand;
            self.status = "Bestand von außen geändert, neu eingelesen".into();
        }
    }

    /// Gekaufte PCs und ihre Teile: Lager, inseriert, verkauft, behalten. Mit Gewinn je Kauf und gesamt.
    fn bestand_tab(&mut self, ui: &mut egui::Ui) {
        let summe = self.bestand.summe();
        ui.horizontal(|ui| {
            let block = |ui: &mut egui::Ui, wert: String, text: &str, farbe: Color32| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(wert).size(20.0).color(farbe));
                    ui.label(RichText::new(text).small().color(theme::TEXT_MUTED));
                });
                ui.add_space(22.0);
            };
            block(ui, euro(summe.investiert), "investiert", theme::TEXT);
            block(ui, euro(summe.erloes), "erlöst nach Kosten", theme::TEXT);
            block(ui, euro_vz(summe.gewinn), "Gewinn bisher", if summe.gewinn >= 0.0 { GREEN } else { theme::RED });
            block(ui, euro(summe.restwert), "Wert im Lager", BLUE);
            if summe.gebunden > 0.0 {
                block(ui, euro(summe.gebunden), "noch gebunden", theme::TEXT_MUTED);
            }
            block(ui, format!("{} / {}", summe.verkauft, summe.offen), "Teile verkauft / offen", theme::TEXT);
            if let Some(t) = summe.tage_bis_verkauf {
                block(ui, format!("{t:.0} Tage"), "bis zum Verkauf im Schnitt", theme::TEXT);
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Kauf von Hand").on_hover_text("Für einen Kauf außerhalb von PC-Check").clicked() {
                let id = self.bestand.neue_id();
                self.bestand.kaeufe.push(bestand::Kauf { id, titel: "Neuer Kauf".into(), datum: chrono::Utc::now().timestamp(), ..Default::default() });
                self.bestand_speichern();
            }
            if ui.button("Als CSV").on_hover_text("Alle Teile mit Status und Erlös, gespeichert unter Downloads").clicked() {
                let dir = dirs::download_dir().unwrap_or_else(|| self.dir.clone());
                let pfad = dir.join(format!("pc-check-bestand-{}.csv", chrono::Local::now().format("%Y-%m-%d")));
                self.status = match std::fs::write(&pfad, bestand::csv(&self.bestand)) {
                    Ok(()) => {
                        let _ = open::that(&dir);
                        format!("CSV gespeichert · {}", pfad.display())
                    }
                    Err(e) => format!("CSV nicht gespeichert · {e}"),
                };
            }
            egui::ComboBox::from_id_salt("bestand_ansicht").selected_text(self.bestand_ansicht.name()).show_ui(ui, |ui| {
                for a in bestand::Ansicht::ALLE {
                    ui.selectable_value(&mut self.bestand_ansicht, a, a.name());
                }
            });
            egui::ComboBox::from_id_salt("bestand_sort").selected_text(self.bestand_sort.name()).show_ui(ui, |ui| {
                for s in bestand::KaufSort::ALLE {
                    ui.selectable_value(&mut self.bestand_sort, s, s.name());
                }
            });
            let suche = ui.add(egui::TextEdit::singleline(&mut self.bestand_suche).hint_text("Teil suchen · Strg+F").desired_width(200.0));
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                suche.request_focus();
            }
            if (suche.has_focus() || suche.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.bestand_suche.clear();
            }
            // Auswahl für ein Paket-Inserat, etwa einen PC aus Teilen verschiedener Käufe. In derselben Zeile,
            // damit die Liste beim ersten Haken nicht nach unten rutscht
            let offen: Vec<&bestand::Teil> = self.bestand.kaeufe.iter().flat_map(|k| k.teile.iter()).filter(|t| t.status.offen()).collect();
            self.auswahl.retain(|id| offen.iter().any(|t| t.id == *id));
            if !self.auswahl.is_empty() {
                let gewaehlt: Vec<&bestand::Teil> = offen.iter().copied().filter(|t| self.auswahl.contains(&t.id)).collect();
                let (titel, text, preis) = bestand::inserat_paket(&gewaehlt, "Paket", &self.settings.inserat_fuss, &self.settings.location);
                ui.add_space(12.0);
                let n = gewaehlt.len();
                let mut info = if n == 1 { "1 Teil gewählt".to_string() } else { format!("{n} Teile gewählt") };
                if let Some(p) = preis {
                    info.push_str(&format!(" · {}", euro(p)));
                }
                ui.label(RichText::new(info).color(self.accent));
                let r = theme::action_button(ui, "Paket-Inserat kopieren", self.accent).on_hover_text("Für Kleinanzeigen. Rechtsklick: für eBay");
                if r.clicked() {
                    ui.ctx().copy_text(format!("{titel}\n\n{text}"));
                    self.status = format!("Paket-Inserat mit {n} Teilen kopiert");
                }
                let mut ebay = false;
                r.context_menu(|ui| {
                    if ui.button("Für eBay kopieren").clicked() {
                        ebay = true;
                        ui.close();
                    }
                });
                if ebay {
                    let (titel, text, _) = bestand::inserat_paket_fuer(&gewaehlt, "Paket", &self.settings.inserat_fuss, &self.settings.location, bestand::Plattform::Ebay);
                    ui.ctx().copy_text(format!("{titel}\n\n{text}"));
                    self.status = format!("Paket-Inserat mit {n} Teilen für eBay kopiert");
                }
                if ui.small_button("×").on_hover_text("Auswahl leeren").clicked() {
                    self.auswahl.clear();
                }
            }
        });
        ui.add_space(10.0);
        if self.bestand.kaeufe.is_empty() {
            ui.label(RichText::new("Noch nichts im Bestand").size(15.0));
            ui.label(RichText::new("In der Detailansicht einer Anzeige \"Gekauft · in den Bestand\" wählen. Die Teile kommen mit ihrem Marktwert mit.").color(theme::TEXT_MUTED));
            return;
        }
        let jetzt = chrono::Utc::now().timestamp();
        let mut geaendert = false;
        let mut kopieren: Option<(String, String)> = None;
        let mut entfernen: Option<u64> = None;
        let ort = self.settings.location.clone();
        let fuss = self.settings.inserat_fuss.clone();
        let verkauf_kosten = self.settings.verkauf_kosten;
        let ansicht = self.bestand_ansicht;
        let auswahl = &mut self.auswahl;
        let such = self.bestand_suche.trim().to_lowercase();
        // Teil passt zu Ansicht und Suche. Passt der Kauf selbst zur Suche, zählen alle seine Teile der Ansicht
        let teil_passt = |k: &bestand::Kauf, t: &bestand::Teil| {
            ansicht.zeigt(t, jetzt) && (such.is_empty() || t.name.to_lowercase().contains(&such) || k.titel.to_lowercase().contains(&such))
        };
        let anzeigen = &self.ads;
        let wert_laeuft = self.wert_rx.is_some();
        let mut abfragen: Vec<(u64, Option<pc_check::model::Category>, String)> = Vec::new();
        if wert_laeuft {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Marktwerte werden abgefragt …").color(theme::TEXT_MUTED));
            });
        }
        let mut frage = self.kauf_entfernen;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let reihe = self.bestand_sort.reihenfolge(&self.bestand.kaeufe);
            for i in reihe {
                let k = &mut self.bestand.kaeufe[i];
                let passt = if such.is_empty() {
                    ansicht.zeigt_kauf(k, jetzt)
                } else {
                    k.teile.iter().any(|t| teil_passt(k, t)) || (k.teile.is_empty() && k.titel.to_lowercase().contains(&such))
                };
                if !passt {
                    continue;
                }
                egui::Frame::new().fill(theme::CARD).stroke(egui::Stroke::new(1.0, theme::BORDER)).corner_radius(theme::RADIUS).inner_margin(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.push_id(k.id, |ui| {
                        ui.horizontal(|ui| {
                            geaendert |= ui.add(egui::TextEdit::singleline(&mut k.titel).desired_width(280.0).font(egui::TextStyle::Body)).changed();
                            if !k.url.is_empty() {
                                ui.hyperlink_to("Anzeige ->", &k.url);
                            }
                            geaendert |= datum_feld(ui, &mut k.datum, egui::Id::unique(("kaufdatum", k.id))).on_hover_text("Kaufdatum, TT.MM.JJJJ").changed();
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if frage == Some(k.id) {
                                    if ui.button("Abbrechen").clicked() {
                                        frage = None;
                                    }
                                    if theme::action_button(ui, "Wirklich entfernen", theme::RED).clicked() {
                                        entfernen = Some(k.id);
                                    }
                                } else if ui.small_button("Entfernen").clicked() {
                                    frage = Some(k.id);
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Kaufpreis");
                            geaendert |= ui.add(euro_feld(&mut k.preis)).changed();
                            ui.label("Fahrt");
                            geaendert |= ui.add(euro_feld(&mut k.fahrt)).changed();
                            ui.add_space(12.0);
                            let g = k.gewinn();
                            ui.label(RichText::new(format!("Gewinn bisher {}", euro_vz(g))).color(if g >= 0.0 { GREEN } else { theme::RED }));
                            let rendite = |g: f64| if k.kosten() > 0.0 { format!(" ({:+.0} %)", g / k.kosten() * 100.0) } else { String::new() };
                            if k.fertig() {
                                if let Some(r) = k.rendite() {
                                    ui.label(RichText::new(format!("· Rendite {r:+.0} %")).color(theme::TEXT_MUTED)).on_hover_text("Gewinn im Verhältnis zu Kaufpreis und Fahrt");
                                }
                            } else {
                                ui.label(RichText::new(format!("· erwartet {}{}", euro_vz(k.erwartet()), rendite(k.erwartet()))).color(theme::TEXT_MUTED))
                                    .on_hover_text("Wenn die offenen Teile zum Angebot oder Marktwert verkauft werden, in Klammern die Rendite auf Kaufpreis und Fahrt");
                            }
                            let kit = k.aufruestkit();
                            if !kit.is_empty() {
                                let namen: Vec<&str> = kit.iter().map(|t| t.name.as_str()).collect();
                                let r = ui.small_button("Aufrüstkit").on_hover_text(format!("Inserat für {} zusammen in die Zwischenablage. Rechtsklick: für eBay", namen.join(", ")));
                                if r.clicked() {
                                    let (titel, text, _) = bestand::inserat_paket(&kit, "Aufrüstkit", &fuss, &ort);
                                    kopieren = Some(("das Aufrüstkit".into(), format!("{titel}\n\n{text}")));
                                }
                                r.context_menu(|ui| {
                                    if ui.button("Für eBay kopieren").clicked() {
                                        let (titel, text, _) = bestand::inserat_paket_fuer(&kit, "Aufrüstkit", &fuss, &ort, bestand::Plattform::Ebay);
                                        kopieren = Some(("das Aufrüstkit (eBay)".into(), format!("{titel}\n\n{text}")));
                                        ui.close();
                                    }
                                });
                            }
                            if ui
                                .add_enabled(!wert_laeuft, egui::Button::new("Marktwerte abfragen").small())
                                .on_hover_text("Aktuelle Marktwerte der offenen Teile, wie unter Text prüfen. Sonst die Werte aus der Anzeige")
                                .clicked()
                            {
                                // Schnell aus der Anzeige, dann im Hintergrund frisch vom Markt
                                if let Some(a) = anzeigen.iter().find(|a| !k.anzeige_id.is_empty() && a.id == k.anzeige_id) {
                                    geaendert |= bestand::marktwerte_uebernehmen(k, a) > 0;
                                }
                                abfragen = k.teile.iter().filter(|t| t.status.offen()).map(|t| (t.id, t.kategorie, t.name.replace(" (nicht genau genannt)", ""))).collect();
                            }
                        });
                        geaendert |= ui.add(egui::TextEdit::singleline(&mut k.notiz).id_salt(("notiz", k.id)).desired_width(f32::INFINITY).hint_text("Notiz zum Kauf")).changed();
                        ui.add_space(4.0);
                        egui::Grid::new("teile").num_columns(9).spacing([10.0, 4.0]).striped(true).show(ui, |ui| {
                            for t in ["Teil", "Zustand", "Marktwert", "Status", "Angebot", "Erlös", "Kosten", "", ""] {
                                ui.label(RichText::new(t).small().color(theme::TEXT_MUTED));
                            }
                            ui.end_row();
                            let mut weg = None;
                            let zeigen: Vec<bool> = k.teile.iter().map(|t| teil_passt(k, t)).collect();
                            let kaufdatum = k.datum;
                            for (t, _) in k.teile.iter_mut().zip(zeigen).filter(|(_, z)| *z) {
                                ui.horizontal(|ui| {
                                    if t.status.offen() {
                                        let mut an = auswahl.contains(&t.id);
                                        if ui.checkbox(&mut an, "").on_hover_text("Für ein gemeinsames Paket-Inserat auswählen").changed() {
                                            if an {
                                                auswahl.insert(t.id);
                                            } else {
                                                auswahl.remove(&t.id);
                                            }
                                        }
                                    } else {
                                        ui.add_space(22.0);
                                    }
                                    geaendert |= ui.add(egui::TextEdit::singleline(&mut t.name).id_salt(("teil", t.id)).min_size(egui::vec2(200.0, 0.0)).desired_width(200.0)).changed();
                                });
                                geaendert |= ui
                                    .add(egui::TextEdit::singleline(&mut t.zustand).id_salt(("zustand", t.id)).min_size(egui::vec2(130.0, 0.0)).desired_width(130.0).hint_text("fürs Inserat"))
                                    .changed();
                                ui.horizontal(|ui| {
                                    let r = euro_optional_r(ui, &mut t.schaetzung);
                                    if r.changed() {
                                        geaendert = true;
                                        // Von Hand eingetragen: erster Wert gilt als Wert beim Kauf
                                        if t.wert_kauf.is_none() {
                                            t.wert_kauf = t.schaetzung;
                                        }
                                    }
                                    let mut hinweis = Vec::new();
                                    if !t.quelle.is_empty() {
                                        hinweis.push(format!("Marktwert aus {}", t.quelle));
                                    }
                                    if let Some(w) = t.wert_kauf {
                                        hinweis.push(format!("beim Kauf {}", euro(w)));
                                    }
                                    let mut text = hinweis.join(" · ");
                                    // Spanne und Zahl der Angebote: zum Einordnen des eigenen Preises
                                    if !t.marktdetail.trim().is_empty() {
                                        text.push_str(&format!("\n{}", t.marktdetail.trim()));
                                    }
                                    if !text.is_empty() {
                                        r.on_hover_text(text);
                                    }
                                    // Marktwert seit dem Kauf gefallen oder gestiegen: fällt er, lieber bald verkaufen
                                    if let Some(p) = t.trend().filter(|_| t.status.offen()) {
                                        ui.label(RichText::new(format!("{p:+.0} %")).small().color(if p < 0.0 { theme::YELLOW } else { GREEN }))
                                            .on_hover_text("Veränderung des Marktwerts seit dem Kauf");
                                    }
                                });
                                ui.horizontal(|ui| {
                                    let mut neu = t.status;
                                    egui::ComboBox::from_id_salt(("status", t.id)).width(100.0).selected_text(t.status.name()).show_ui(ui, |ui| {
                                        for st in Status::ALLE {
                                            ui.selectable_value(&mut neu, st, st.name());
                                        }
                                    });
                                    if neu != t.status {
                                        // Inseriert und Verkauft belegen Preis, Datum und Kosten vor, ändern lässt sich alles
                                        t.status_setzen(neu, jetzt, verkauf_kosten);
                                        geaendert = true;
                                    }
                                    if t.status == Status::Verkauft {
                                        if t.uebergabe_offen
                                            && ui
                                                .add(egui::Button::new(RichText::new("Übergeben").small().color(theme::YELLOW)))
                                                .on_hover_text("Noch zu versenden oder abzuholen. Klick, wenn erledigt")
                                                .clicked()
                                        {
                                            t.uebergabe_offen = false;
                                            geaendert = true;
                                        }
                                        let mut am = t.verkauft_am.unwrap_or(jetzt);
                                        if datum_feld(ui, &mut am, egui::Id::unique(("verkauft", t.id))).on_hover_text("Verkauft am, TT.MM.JJJJ").changed() {
                                            t.verkauft_am = Some(am);
                                            geaendert = true;
                                        }
                                        egui::ComboBox::from_id_salt(("kanal", t.id)).width(62.0).selected_text(t.kanal.kurz()).show_ui(ui, |ui| {
                                            for k in bestand::Kanal::ALLE {
                                                geaendert |= ui.selectable_value(&mut t.kanal, k, k.name()).changed();
                                            }
                                        });
                                    }
                                    // Liegt es lange ohne Inserat, ist das totes Kapital
                                    if let Some(tage) = t.tage_im_lager(kaufdatum, jetzt).filter(|d| *d > 0) {
                                        let lange = tage >= bestand::LANGE_IM_LAGER_TAGE;
                                        let r = ui.label(RichText::new(format!("{tage} T.")).small().color(if lange { theme::YELLOW } else { theme::TEXT_MUTED }));
                                        r.on_hover_text(if lange { format!("Seit {tage} Tagen im Lager · inserieren?") } else { format!("Seit {tage} Tagen im Lager") });
                                    }
                                    if let Some(tage) = t.tage_inseriert(jetzt) {
                                        let lange = tage >= bestand::LANGE_INSERIERT_TAGE;
                                        let r = ui.label(RichText::new(format!("{tage} T.")).small().color(if lange { theme::YELLOW } else { theme::TEXT_MUTED }));
                                        if lange {
                                            r.on_hover_text(format!("Seit {tage} Tagen inseriert · Preis senken?"));
                                        } else {
                                            r.on_hover_text(format!("Seit {tage} Tagen inseriert"));
                                        }
                                    }
                                });
                                geaendert |= euro_optional(ui, &mut t.angebot);
                                geaendert |= euro_optional(ui, &mut t.erloes);
                                geaendert |= ui.add(euro_feld(&mut t.kosten)).changed();
                                ui.horizontal(|ui| {
                                    let r = ui.small_button("Inserat").on_hover_text("Titel, Text und Preisvorschlag für Kleinanzeigen in die Zwischenablage. Rechtsklick: für eBay");
                                    if r.clicked() {
                                        let (titel, text, _) = bestand::inserat(t, &fuss, &ort);
                                        kopieren = Some((t.name.clone(), format!("{titel}\n\n{text}")));
                                        // Wer das Inserat kopiert, stellt es gleich ein: aus dem Lager nach Inseriert
                                        if t.status == Status::Lager {
                                            t.status_setzen(Status::Inseriert, jetzt, verkauf_kosten);
                                            geaendert = true;
                                        }
                                    }
                                    r.context_menu(|ui| {
                                        // Preisstrategie: setzt das Angebot und kopiert gleich das Inserat
                                        if t.schaetzung.is_some() {
                                            if ui.button("Schnell verkaufen: 10 % unter Marktwert").clicked() {
                                                t.angebot_vom_markt(0.9);
                                                geaendert = true;
                                                if t.status == Status::Lager {
                                                    t.status_setzen(Status::Inseriert, jetzt, verkauf_kosten);
                                                }
                                                let (titel, text, _) = bestand::inserat(t, &fuss, &ort);
                                                kopieren = Some((t.name.clone(), format!("{titel}\n\n{text}")));
                                                ui.close();
                                            }
                                            if ui.button("Mit Luft zum Verhandeln: 10 % über Marktwert").clicked() {
                                                t.angebot_vom_markt(1.1);
                                                geaendert = true;
                                                if t.status == Status::Lager {
                                                    t.status_setzen(Status::Inseriert, jetzt, verkauf_kosten);
                                                }
                                                let (titel, text, _) = bestand::inserat(t, &fuss, &ort);
                                                kopieren = Some((t.name.clone(), format!("{titel}\n\n{text}")));
                                                ui.close();
                                            }
                                            ui.separator();
                                        }
                                        if ui.button("Für eBay kopieren").clicked() {
                                            if t.status == Status::Lager {
                                                t.status_setzen(Status::Inseriert, jetzt, verkauf_kosten);
                                                geaendert = true;
                                            }
                                            let (titel, text, _) = bestand::inserat_fuer(t, &fuss, &ort, bestand::Plattform::Ebay);
                                            kopieren = Some((format!("{} (eBay)", t.name), format!("{titel}\n\n{text}")));
                                            ui.close();
                                        }
                                    });
                                    if let Some(l) = &t.link {
                                        ui.hyperlink_to(RichText::new("eBay").small(), l).on_hover_text("Verkaufte Angebote auf eBay, zum Prüfen des Preises");
                                    }
                                    if let Some(l) = &t.ka_link {
                                        ui.hyperlink_to(RichText::new("KA").small(), l).on_hover_text("Was andere auf Kleinanzeigen gerade verlangen");
                                    }
                                    if let Some(p) = t.ueber_markt() {
                                        ui.label(RichText::new("über Markt").small().color(theme::YELLOW))
                                            .on_hover_text(format!("Angebot {p:.0} % über dem Marktwert · vielleicht zu teuer"));
                                    }
                                    // Lange inseriert oder über Markt: Preis mit einem Klick senken
                                    let lange = t.tage_inseriert(jetzt).is_some_and(|d| d >= bestand::LANGE_INSERIERT_TAGE);
                                    if (lange || t.ueber_markt().is_some())
                                        && ui.small_button("-10 %").on_hover_text("Angebot um 10 % senken, glatt gerundet. Im Inserat auch ändern").clicked()
                                    {
                                        t.preis_senken();
                                        geaendert = true;
                                    }
                                });
                                if ui.small_button("×").on_hover_text("Teil entfernen").clicked() {
                                    weg = Some(t.id);
                                }
                                ui.end_row();
                            }
                            if let Some(id) = weg {
                                k.teile.retain(|t| t.id != id);
                                geaendert = true;
                            }
                        });
                        if ui.small_button("+ Teil").clicked() {
                            // Die ID vergibt der Bestand nach der Schleife, hier nur ein Platzhalter
                            k.teile.push(bestand::Teil { id: 0, name: "Neues Teil".into(), ..Default::default() });
                            geaendert = true;
                        }
                    });
                });
                ui.add_space(8.0);
            }
            // Verkäufe dieses Jahr gegen die Meldegrenze der Plattformen, dazu je Monat
            let monate = bestand::monate(&self.bestand);
            if !monate.is_empty() {
                ui.add_space(10.0);
                theme::section_title(ui, "Verkäufe", self.accent);
                let dieses = chrono::Local::now().format("%Y").to_string();
                // Die Meldegrenze gilt je Plattform, also je Kanal zählen
                for (kanal, n, umsatz) in bestand::jahr_je_kanal(&self.bestand, &dieses) {
                    let nah = n * 10 >= bestand::MELDEGRENZE_VERKAEUFE * 8 || umsatz >= bestand::MELDEGRENZE_UMSATZ * 0.8;
                    let text = if kanal == bestand::Kanal::Andere {
                        format!("{dieses} · {}: {n} Verkäufe · {} Umsatz", kanal.name(), euro(umsatz))
                    } else {
                        format!(
                            "{dieses} · {}: {n} von {} Verkäufen · {} von {} Umsatz",
                            kanal.name(),
                            bestand::MELDEGRENZE_VERKAEUFE,
                            euro(umsatz),
                            euro(bestand::MELDEGRENZE_UMSATZ)
                        )
                    };
                    ui.label(RichText::new(text).color(if nah && kanal != bestand::Kanal::Andere { theme::YELLOW } else { theme::TEXT })).on_hover_text(
                        "Plattformen wie Kleinanzeigen und eBay melden Verkäufer ab 30 Verkäufen oder 2.000 € Umsatz im Kalenderjahr an das \
                         Finanzamt (Plattformen-Steuertransparenzgesetz). Die Grenze gilt je Plattform. Gezählt wird hier nur, was im Bestand steht. \
                         Keine Steuerberatung.",
                    );
                }
                egui::Grid::new("monate").num_columns(3).spacing([24.0, 2.0]).show(ui, |ui| {
                    for (monat, anzahl, summe) in monate.iter().take(12) {
                        ui.label(RichText::new(monat).color(theme::TEXT_MUTED));
                        ui.label(format!("{anzahl} verkauft"));
                        ui.label(euro(*summe));
                        ui.end_row();
                    }
                });
            }
            // Was sich je Kategorie verkauft: Preis zum Marktwert und Dauer, hilft beim Ansetzen der nächsten Preise
            let stat = bestand::statistik(&self.bestand);
            if !stat.is_empty() {
                ui.add_space(10.0);
                theme::section_title(ui, "Verkauft nach Kategorie", self.accent);
                egui::Grid::new("statistik").num_columns(4).spacing([24.0, 4.0]).show(ui, |ui| {
                    for t in ["Kategorie", "verkauft", "zum Marktwert", "Tage bis Verkauf"] {
                        ui.label(RichText::new(t).small().color(theme::TEXT_MUTED));
                    }
                    ui.end_row();
                    for st in stat {
                        ui.label(st.kategorie.name());
                        ui.label(st.verkauft.to_string());
                        match st.zum_marktwert {
                            Some(v) => {
                                let p = (v - 1.0) * 100.0;
                                ui.label(RichText::new(format!("{p:+.0} %")).color(if p >= 0.0 { GREEN } else { theme::YELLOW }));
                            }
                            None => {
                                ui.label("–");
                            }
                        }
                        ui.label(st.tage.map(|t| format!("{t:.0}")).unwrap_or_else(|| "–".into()));
                        ui.end_row();
                    }
                });
            }
        });
        self.kauf_entfernen = frage;
        if let Some(id) = entfernen {
            self.bestand.kaeufe.retain(|k| k.id != id);
            self.kauf_entfernen = None;
            geaendert = true;
        }
        // Neuen Teilen eine eigene ID geben
        let ohne_id: usize = self.bestand.kaeufe.iter().map(|k| k.teile.iter().filter(|t| t.id == 0).count()).sum();
        for _ in 0..ohne_id {
            let id = self.bestand.neue_id();
            if let Some(t) = self.bestand.kaeufe.iter_mut().flat_map(|k| k.teile.iter_mut()).find(|t| t.id == 0) {
                t.id = id;
            }
        }
        if !abfragen.is_empty() {
            let (tx, rx) = channel();
            let (m, deal, ctx) = (self.market.clone(), self.settings.deal.clone(), ui.ctx().clone());
            std::thread::spawn(move || {
                m.set_priority(true);
                let werte = abfragen
                    .into_iter()
                    .map(|(id, kategorie, name)| {
                        let v = evaluate(&extract(&name, ""), None, false, None, &m, &deal, true);
                        let p = v.parts.iter().find(|p| kategorie.is_none_or(|c| c == p.category));
                        Marktwert {
                            id,
                            wert: p.and_then(|p| p.value),
                            kategorie: p.map(|p| p.category),
                            link: p.and_then(|p| p.ebay_url.clone()),
                            ka_link: p.and_then(|p| p.ka_url.clone()),
                            quelle: p.map(|p| p.source.clone()).unwrap_or_default(),
                            detail: p.map(|p| p.detail.clone()).unwrap_or_default(),
                        }
                    })
                    .collect();
                m.set_priority(false);
                let _ = tx.send(werte);
                ctx.request_repaint();
            });
            self.wert_rx = Some(rx);
            self.status = "Marktwerte werden abgefragt".into();
        }
        if let Some((name, text)) = kopieren {
            ui.ctx().copy_text(text);
            self.status = format!("Inserat für {name} kopiert · Titel, Text und Preis");
        }
        if geaendert {
            self.bestand_speichern();
        }
    }

    /// Seite Teilepreise: alle abgefragten Teile mit Marktwert, durchsuchbar, fehlende per "Abfragen".
    /// Klick auf einen Spaltenkopf sortiert, Ziehen verschiebt die Spalte, Rechtsklick legt ein Teil in den Bestand.
    fn preise_tab(&mut self, ui: &mut egui::Ui) {
        use pc_check::ansicht::{reihenfolge, sort_klick, verschieben};
        use pc_check::model::Category;
        use pc_check::teilepreise::{self as tp, Zeile, SPALTEN};
        if self.preise_stand.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            self.preise = tp::zeilen(&self.market);
            self.preise_stand = Some(Instant::now());
        }
        let laeuft = self.preise_rx.is_some();
        // (Eingabe, vorhandene Werte verwerfen)
        let mut abfragen: Option<(String, bool)> = None;
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.preise_suche).hint_text("Teil suchen, etwa gtx 1080").desired_width(240.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.preise_suche.trim().is_empty() && !laeuft {
                abfragen = Some((self.preise_suche.clone(), false));
            }
            let art = self.preise_kategorie.map(|c| c.name()).unwrap_or("Alle Teile");
            egui::ComboBox::from_id_salt("preise_kat").selected_text(art).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.preise_kategorie, None, "Alle Teile");
                for c in Category::ALL {
                    ui.selectable_value(&mut self.preise_kategorie, Some(c), c.name());
                }
            });
            if ui
                .add_enabled(!laeuft && !self.preise_suche.trim().is_empty(), egui::Button::new("Abfragen"))
                .on_hover_text("Preise für den Suchbegriff holen: aus dem Speicher, wenn aktuell, sonst frisch von Kleinanzeigen, eBay und den Neupreis-Quellen. Enter geht auch")
                .clicked()
            {
                abfragen = Some((self.preise_suche.clone(), false));
            }
            if ui
                .add_enabled(self.ansicht.preise_sort.is_some_and(|s| s != (0, false)), egui::Button::new("Sortierung zurücksetzen"))
                .on_hover_text("Wieder nach Name sortieren")
                .clicked()
            {
                self.ansicht.preise_sort = None;
                self.ansicht.speichern(&self.dir);
            }
            if laeuft {
                ui.spinner();
                ui.label(RichText::new("Wird abgefragt …").small().color(theme::TEXT_MUTED));
            }
        });
        let sort = self.ansicht.preise_sort.unwrap_or((0, false));
        let mut rows: Vec<&Zeile> =
            self.preise.iter().filter(|z| self.preise_kategorie.is_none_or(|c| z.kategorie == Some(c)) && tp::passt(z, &self.preise_suche)).collect();
        tp::sortieren(&mut rows, sort.0, sort.1);
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "{} von {} Teilen · Marktwert: Median der passenden Angebote oder Verkäufe ohne Ausreißer · Spaltenkopf klicken sortiert, ziehen verschiebt",
                rows.len(),
                self.preise.len()
            ))
            .small()
            .color(theme::TEXT_MUTED),
        );
        ui.add_space(6.0);
        if rows.is_empty() {
            let text = if self.preise.is_empty() {
                "Noch keine Preise. Sie entstehen beim Bewerten von Anzeigen oder hier mit „Abfragen“.".to_string()
            } else {
                format!("Nichts gefunden für „{}“. Enter oder „Abfragen“ holt die Preise.", self.preise_suche.trim())
            };
            ui.label(RichText::new(text).color(theme::TEXT_MUTED));
        } else {
            let stats = |s: &Option<pc_check::market::Stats>, einheit: &str| match s {
                Some(s) => {
                    let mut tip = format!("Median {} · {} {einheit} · {:.0}–{:.0} €", euro(s.median), s.n, s.low, s.high);
                    // Beispieltreffer der letzten Abfrage, solange die App läuft: zeigt, was gezählt wurde
                    for (titel, preis) in s.examples.iter().take(6) {
                        tip.push_str(&format!("\n{} · {}", euro(*preis), titel.chars().take(70).collect::<String>()));
                    }
                    (format!("{} · {}", euro(s.median), s.n), tip)
                }
                None => ("–".to_string(), "Keine passenden Treffer".to_string()),
            };
            const TIPS: [&str; 8] = [
                "",
                "",
                "Wert, mit dem PC-Check rechnet, und seine Quelle",
                "Angebote bundesweit: Median · Anzahl",
                "Verkaufte Artikel, oder Angebote über die eBay-API: Median · Anzahl",
                "Von PC-Check beobachtete, vermutlich verkaufte Kleinanzeigen: Median · Anzahl",
                "Günstigster Neupreis bei Geizhals oder Amazon",
                "",
            ];
            let order = reihenfolge(&self.ansicht.preise_spalten, SPALTEN.len());
            let mut neu_abfragen: Option<String> = None;
            let mut in_bestand: Option<(Zeile, f64)> = None;
            let mut kaufpreis = self.preise_kaufpreis;
            let mut menue_fuer = self.preise_menue.clone();
            let vorher = std::mem::take(&mut self.preise_kopf);
            let mut kopf_rects = Vec::new();
            let mut kopf_aktion = None;
            let accent = self.accent;
            // Text nicht markierbar, sonst schluckt die Textauswahl das Ziehen der Spaltenköpfe
            ui.style_mut().interaction.selectable_labels = false;
            let mut tabelle = TableBuilder::new(ui).id_salt(("teilepreise", &order)).striped(true).resizable(true).sense(egui::Sense::click());
            for (i, &s) in order.iter().enumerate() {
                let breite = [190.0, 110.0, 150.0, 120.0, 120.0, 110.0, 80.0, 90.0][s];
                tabelle = tabelle.column(if i + 1 == order.len() { Column::remainder().at_least(80.0).clip(true) } else { Column::initial(breite).at_least(60.0).clip(true) });
            }
            tabelle
                .header(22.0, |mut h| {
                    for (pos, &s) in order.iter().enumerate() {
                        h.col(|ui| kopf_zelle(ui, "teilepreise", pos, s, SPALTEN[s], TIPS[s], Some(sort), accent, &vorher, &mut kopf_rects, &mut kopf_aktion));
                    }
                })
                .body(|body| {
                    body.rows(24.0, rows.len(), |mut row| {
                        let z = rows[row.index()];
                        for &s in &order {
                            row.col(|ui| match s {
                                0 => {
                                    ui.label(RichText::new(&z.name).color(theme::TEXT_STRONG));
                                }
                                1 => {
                                    ui.label(RichText::new(z.kategorie.map(|c| c.name()).unwrap_or("–")).color(theme::TEXT_MUTED));
                                }
                                2 => match z.wert {
                                    Some(w) => {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(euro(w)).color(theme::TEXT_STRONG));
                                            ui.label(RichText::new(&z.quelle).small().color(theme::TEXT_MUTED));
                                        })
                                        .response
                                        .on_hover_text(format!("Quelle: {}", z.quelle));
                                    }
                                    None => {
                                        ui.label(RichText::new("Keine Daten").color(theme::TEXT_MUTED));
                                    }
                                },
                                3 => {
                                    let (t, tip) = stats(&z.ka, "Angebote");
                                    ui.label(t).on_hover_text(tip);
                                }
                                4 => {
                                    let (t, tip) = stats(&z.ebay, if z.ebay_api { "Angebote über die API" } else { "Verkäufe" });
                                    ui.label(t).on_hover_text(tip);
                                }
                                5 => {
                                    let (t, tip) = stats(&z.kv, "beobachtet");
                                    ui.label(t).on_hover_text(tip);
                                }
                                6 => {
                                    ui.label(z.neu.map(euro).unwrap_or_else(|| "–".into()));
                                }
                                _ => {
                                    let stand = chrono::DateTime::from_timestamp(z.stand, 0)
                                        .map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y").to_string())
                                        .unwrap_or_default();
                                    ui.label(RichText::new(stand).color(theme::TEXT_MUTED));
                                }
                            });
                        }
                        let resp = row.response();
                        // Bleibt offen, wenn man ins Preisfeld klickt; die Knöpfe schließen das Menü selbst
                        egui::Popup::context_menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                            // Kaufpreis beim Öffnen für diese Zeile mit dem Marktwert vorbelegen
                            if menue_fuer != z.key {
                                menue_fuer = z.key.clone();
                                kaufpreis = z.wert.unwrap_or(0.0).round();
                            }
                            ui.label(RichText::new(format!("{} in den Bestand", z.name)).color(theme::TEXT_STRONG));
                            ui.horizontal(|ui| {
                                ui.label("Kaufpreis");
                                ui.add(egui::DragValue::new(&mut kaufpreis).range(0.0..=20_000.0).speed(1.0).suffix(" €"))
                                    .on_hover_text("Was du bezahlt hast. Vorbelegt mit dem Marktwert; klicken und tippen zum Ändern");
                            });
                            if ui.button("In den Bestand").clicked() {
                                in_bestand = Some((z.clone(), kaufpreis));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Neu abfragen").clicked() {
                                neu_abfragen = Some(z.suche.clone());
                                ui.close();
                            }
                            let links = [
                                ("Kleinanzeigen", pc_check::kleinanzeigen::market_search_url(&z.suche)),
                                ("eBay verkauft", pc_check::ebay::sold_url(&z.suche)),
                                ("Geizhals", pc_check::geizhals::search_url(&z.suche)),
                                ("Amazon", pc_check::amazon::search_url(&z.suche)),
                            ];
                            for (name, url) in links {
                                if ui.button(format!("{name} öffnen")).clicked() {
                                    let _ = open::that(&url);
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button("Name und Marktwert kopieren").clicked() {
                                ui.ctx().copy_text(format!("{}: {}", z.name, z.wert.map(euro).unwrap_or_else(|| "keine Daten".into())));
                                ui.close();
                            }
                        });
                    });
                });
            self.preise_kopf = kopf_rects;
            self.preise_kaufpreis = kaufpreis;
            self.preise_menue = menue_fuer;
            match kopf_aktion {
                Some(KopfAktion::Sortieren(s)) => {
                    self.ansicht.preise_sort = Some(sort_klick(Some(sort), s, tp::absteigend_zuerst(s)));
                    self.ansicht.speichern(&self.dir);
                }
                Some(KopfAktion::Verschieben(von, nach)) => {
                    let mut o = order.clone();
                    verschieben(&mut o, von, nach);
                    self.ansicht.preise_spalten = o;
                    self.ansicht.speichern(&self.dir);
                }
                Some(KopfAktion::SpaltenZuruecksetzen) => {
                    self.ansicht.preise_spalten.clear();
                    self.ansicht.speichern(&self.dir);
                }
                None => {}
            }
            if let Some((z, preis)) = in_bestand {
                let link = Some(pc_check::ebay::sold_url(&z.suche));
                let ka_link = Some(pc_check::kleinanzeigen::market_search_url(&z.suche));
                self.bestand.teil_kaufen(&z.name, z.kategorie, preis, z.wert, &z.quelle, link, ka_link, chrono::Utc::now().timestamp());
                self.bestand_speichern();
                self.status = format!("{} für {} im Bestand", z.name, euro(preis));
            }
            if let Some(s) = neu_abfragen {
                abfragen = Some((s, true));
            }
        }
        if let Some((eingabe, neu)) = abfragen.filter(|_| !laeuft) {
            let (tx, rx) = channel();
            let (m, deal, ctx) = (self.market.clone(), self.settings.deal.clone(), ui.ctx().clone());
            let anzeige = eingabe.trim().to_string();
            std::thread::spawn(move || {
                m.set_priority(true);
                let mut ergebnis = (format!("Kein Teil erkannt in „{}“, etwa „gtx 1080“, „ryzen 5 5600x“ oder „16gb ddr4“", eingabe.trim()), None);
                for v in tp::varianten(&eingabe) {
                    let e = extract(&v, "");
                    let Some(q) = e.parts.iter().find_map(pc_check::market::query_for) else { continue };
                    if neu {
                        m.invalidate(std::slice::from_ref(&q.key));
                    }
                    let bewertung = evaluate(&e, None, false, None, &m, &deal, true);
                    let name = tp::name_aus_key(&q.key);
                    let text = match bewertung.parts.iter().find_map(|p| p.value.map(|w| (w, p.source.clone()))) {
                        Some((w, quelle)) => format!("{name}: {} ({quelle})", euro(w)),
                        None => format!("{name}: keine passenden Preise gefunden"),
                    };
                    // Andere Schreibweise gefunden ("rtx 1080" -> "gtx 1080"): Suche darauf umstellen
                    let gefunden = (v != eingabe.trim().to_lowercase()).then(|| v.clone());
                    ergebnis = (text, gefunden);
                    break;
                }
                m.set_priority(false);
                m.flush();
                let _ = tx.send(ergebnis);
                ctx.request_repaint();
            });
            self.preise_rx = Some(rx);
            self.status = format!("Preise für „{anzeige}“ werden abgefragt");
        }
    }

    /// Angezeigte Liste als CSV unter Downloads, danach den Ordner öffnen
    fn csv_exportieren(&mut self) {
        let csv = pc_check::export::anzeigen_csv(self.visible());
        let dir = dirs::download_dir().unwrap_or_else(|| self.dir.clone());
        let pfad = dir.join(format!("pc-check-anzeigen-{}.csv", chrono::Local::now().format("%Y-%m-%d")));
        self.status = match std::fs::write(&pfad, csv) {
            Ok(()) => {
                let _ = open::that(&dir);
                format!("CSV gespeichert · {}", pfad.display())
            }
            Err(e) => format!("CSV nicht gespeichert · {e}"),
        };
    }

    fn detail(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selected.clone() else {
            ui.add_space(20.0);
            ui.label(RichText::new("Anzeige auswählen").weak());
            return;
        };
        let Some(a) = self.ads.iter().find(|a| a.id == id).cloned() else { return };
        // Fehlende Preise abfragen, sobald die Anzeige angesehen wird. Kurz warten, damit schnelles
        // Durchblättern mit den Pfeiltasten nicht für jede Anzeige eine Abfrage startet.
        if self.gewaehlt.as_ref().map(|(i, _)| i) != Some(&a.id) {
            self.gewaehlt = Some((a.id.clone(), Instant::now()));
        }
        let lange_genug = self.gewaehlt.as_ref().is_some_and(|(_, t)| t.elapsed() >= Duration::from_millis(600));
        if a.valuation.pending > 0 && !lange_genug {
            ui.ctx().request_repaint_after(Duration::from_millis(650));
        }
        if a.valuation.pending > 0 && lange_genug && self.refresh_requested.insert(a.id.clone()) {
            self.send(Cmd::RefreshAd { id: a.id.clone(), force: false });
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.heading(&a.title);
            let mut zustand = if a.zustand.is_empty() { String::new() } else { format!(" · Zustand {}", a.zustand) };
            if a.haendler {
                zustand.push_str(" · Händler");
            }
            ui.label(RichText::new(format!("{} · {} · gefunden {}{zustand}", a.location, a.posted, fmt_seen(&a.first_seen))).weak());
            ui.horizontal(|ui| {
                ui.hyperlink_to("Anzeige öffnen ->", &a.url);
                if theme::action_button(ui, "Preise neu abfragen", BLUE).clicked() {
                    self.send(Cmd::RefreshAd { id: a.id.clone(), force: true });
                    self.status = "Preise werden abgefragt".into();
                }
                let merken = if a.starred { "★ Gemerkt" } else { "Merken" };
                if ui.add(egui::Button::new(merken).selected(a.starred)).clicked() {
                    self.send(Cmd::Mark { id: a.id.clone(), starred: Some(!a.starred), hidden: None, note: None });
                }
                let ausblenden = if a.hidden { "Einblenden" } else { "Ausblenden" };
                if ui.button(ausblenden).on_hover_text("Ausgeblendete stehen nur unter dem Filter Ausgeblendet").clicked() {
                    self.send(Cmd::Mark { id: a.id.clone(), starred: None, hidden: Some(!a.hidden), note: None });
                }
            });
            // Wiederverkauf: gekauften PC mit seinen Teilen in den Bestand
            ui.horizontal(|ui| {
                if self.bestand.hat_anzeige(&a.id) {
                    ui.label(RichText::new("Im Bestand").color(GREEN));
                    if ui.button("Bestand öffnen").clicked() {
                        self.tab = Tab::Bestand;
                    }
                } else if ui
                    .button("Gekauft · in den Bestand")
                    .on_hover_text("Kaufpreis, Fahrtkosten und alle erkannten Teile mit ihrem Marktwert übernehmen")
                    .clicked()
                {
                    self.bestand.aus_anzeige(&a, chrono::Utc::now().timestamp());
                    self.bestand_speichern();
                    self.status = format!("{} im Bestand", a.title);
                }
            });
            if !a.price_history.is_empty() {
                let mut verlauf: Vec<String> = a.price_history.iter().map(|(_, p)| p.clone()).collect();
                verlauf.push(a.price_text.clone());
                let seit = a.price_history.last().map(|(t, _)| fmt_datum(*t)).unwrap_or_default();
                let farbe = if preis_vorher(&a).is_some() { GREEN } else { theme::TEXT_MUTED };
                ui.label(RichText::new(format!("Preis · {} · zuletzt geändert {seit}", verlauf.join(" -> "))).color(farbe));
            }
            // Eigene Notiz, gespeichert mit der Anzeige
            if self.notiz.0 != a.id {
                self.notiz = (a.id.clone(), a.note.clone());
            }
            let r = ui.add(egui::TextEdit::multiline(&mut self.notiz.1).hint_text("Notiz, etwa Termin oder Gegenangebot").desired_rows(2).desired_width(f32::INFINITY));
            if r.lost_focus() && self.notiz.1 != a.note {
                self.send(Cmd::Mark { id: a.id.clone(), starred: None, hidden: None, note: Some(self.notiz.1.clone()) });
            }
            if a.gone_since.is_some() {
                ui.label(RichText::new("Offline").color(RED));
            }
            if a.valuation.pending > 0 {
                ui.label(RichText::new("Preise werden abgefragt …").color(AMBER));
            }
            ui.add_space(6.0);
            // Verhandeln: höchstens so viel bieten, dass der Mindestgewinn aus den Deal-Einstellungen bleibt
            // Mindestgewinn wie beim Deal: für Einzelteile und Bundles der niedrigere aus den Teile-Einstellungen
            let teile_anzeige = matches!(art(&a.extraction), Art::Einzelteil | Art::Bundle);
            let ziel = if teile_anzeige { self.settings.deal.teile_min_savings_eur } else { self.settings.deal.min_savings_eur };
            if let Some(gebot) = bestand::hoechstgebot(&a.valuation, self.settings.verkauf_kosten, ziel) {
                ui.horizontal(|ui| {
                    let r = ui.label(RichText::new(format!("Höchstens bieten {}", euro(gebot))).color(theme::TEXT));
                    r.on_hover_text(format!(
                        "Marktwert der genannten Teile minus Versand oder Fahrt, Kosten je Teil und {} € Mindestgewinn (Einstellungen, Deal)",
                        ziel
                    ));
                    // Bei VB 90 % vom Preis, sonst der Preis, nie über dem Höchstgebot
                    let angebot = match a.price {
                        Some(p) if a.negotiable => (p * 0.9).min(gebot),
                        Some(p) => p.min(gebot),
                        None => gebot,
                    };
                    if ui
                        .small_button("Nachricht kopieren")
                        .on_hover_text(format!("Anfrage mit {} Angebot an den Verkäufer, in die Zwischenablage", euro((angebot / 10.0).floor() * 10.0)))
                        .clicked()
                    {
                        ui.ctx().copy_text(bestand::nachricht_an_verkaeufer(&a.title, angebot));
                        self.status = "Nachricht an den Verkäufer kopiert".into();
                    }
                });
            }
            // Einzelteil oder Bundle: was der Weiterverkauf bringt, nach Einkauf mit Versand oder Fahrt und Kosten je Teil
            if matches!(art(&a.extraction), Art::Einzelteil | Art::Bundle) {
                if let Some((erloes, bleibt)) = bestand::weiterverkauf(&a.valuation, self.settings.verkauf_kosten) {
                    ui.label(RichText::new(format!("Weiterverkauf für etwa {} · bleibt etwa {}", euro(erloes), euro_vz(bleibt))).color(if bleibt > 0.0 { GREEN } else { theme::TEXT_MUTED }))
                        .on_hover_text("Glatte Verkaufspreise der genannten Teile minus Preis, Versand oder Fahrt und Kosten je Teil (Einstellungen, Wiederverkauf)");
                }
            }
            // Schon im Lager? Vorsicht, wenn sich dieselben Teile stapeln
            let lager = self.bestand.schon_im_lager(&a);
            if !lager.is_empty() {
                let teile: Vec<String> = lager
                    .iter()
                    .map(|(c, n, gleich)| if *gleich > 0 { format!("{n}× {} (davon {gleich}× dasselbe Modell)", c.name()) } else { format!("{n}× {}", c.name()) })
                    .collect();
                let gleich = lager.iter().any(|(_, _, g)| *g > 0);
                ui.label(RichText::new(format!("Schon im Lager: {}", teile.join(", "))).color(if gleich { theme::YELLOW } else { theme::TEXT_MUTED }))
                    .on_hover_text("Offene Teile im Bestand in den Kategorien dieser Anzeige");
            }
            // Lohnt sich das Ausschlachten? Nach Kosten je Teil, dazu was nicht eingerechnet ist
            if let Some(e) = bestand::einzelverkauf(&a.valuation, self.settings.verkauf_kosten) {
                if e.teile > 0 && (self.settings.verkauf_kosten > 0.0 || e.zubrot > 0.0) {
                    let mut text = format!("Einzelverkauf nach Kosten {}", euro_vz(e.gewinn));
                    if e.gewinn_moeglich > e.gewinn {
                        text.push_str(&format!(" · mit Schätzungen {}", euro_vz(e.gewinn_moeglich)));
                    }
                    if e.zubrot > 0.0 {
                        text.push_str(&format!(" · dazu nicht eingerechnete Teile etwa {}", euro(e.zubrot)));
                    }
                    ui.label(RichText::new(text).color(if e.gewinn >= 0.0 { GREEN } else { theme::TEXT_MUTED })).on_hover_text(format!(
                        "Marktwert der Teile minus Preis, Fahrt und {} € je verkauftem Teil (Einstellungen, Wiederverkauf)",
                        self.settings.verkauf_kosten
                    ));
                }
            }
            ui.add_space(4.0);
            valuation_view(ui, &a.valuation, Some(price_text(&a)));
            ui.add_space(8.0);
            travel_view(ui, &a, &self.settings.travel, self.home());
            ui.add_space(6.0);
            egui::CollapsingHeader::new("Beschreibung").default_open(false).show(ui, |ui| {
                ui.label(&a.description);
            });
        });
    }

    fn home(&self) -> Option<(f64, f64)> {
        match (self.settings.travel.home_lat, self.settings.travel.home_lon) {
            (Some(la), Some(lo)) => Some((la, lo)),
            _ => self.stats.home,
        }
    }

    fn analyze_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Titel");
            ui.add(egui::TextEdit::singleline(&mut self.a_title).desired_width(420.0));
            ui.label("Preis");
            ui.add(egui::TextEdit::singleline(&mut self.a_price).desired_width(80.0).hint_text("€"));
        });
        ui.add(egui::TextEdit::multiline(&mut self.a_desc).desired_rows(10).desired_width(f32::INFINITY).hint_text("Beschreibung"));
        ui.horizontal(|ui| {
            let price: Option<f64> = self.a_price.replace(',', ".").trim().parse().ok();
            if ui.button("Auswerten").on_hover_text("Nur gespeicherte Preise").clicked() {
                let e = extract(&self.a_title, &self.a_desc);
                self.a_result = Some(evaluate(&e, price, false, None, &self.market, &self.settings.deal, false));
            }
            if ui.add_enabled(!self.a_busy, egui::Button::new("Mit Marktpreisen")).clicked() {
                let (tx, rx) = channel();
                let (t, d, m, deal) = (self.a_title.clone(), self.a_desc.clone(), self.market.clone(), self.settings.deal.clone());
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    m.set_priority(true);
                    let e = extract(&t, &d);
                    let v = evaluate(&e, price, false, None, &m, &deal, true);
                    m.set_priority(false);
                    let _ = tx.send((e, v));
                    ctx.request_repaint();
                });
                self.a_rx = Some(rx);
                self.a_busy = true;
            }
            if self.a_busy {
                ui.spinner();
                ui.label("Preise werden abgefragt …");
            }
        });
        ui.separator();
        if let Some(v) = self.a_result.clone() {
            // Gekauft außerhalb der Suche, etwa auf eBay: Ergebnis mit Teilen und Marktwerten in den Bestand
            if !v.parts.is_empty()
                && ui
                    .button("Gekauft · in den Bestand")
                    .on_hover_text("Titel, Preis und die erkannten Teile mit Marktwert als Kauf übernehmen")
                    .clicked()
            {
                let titel = if self.a_title.trim().is_empty() { "Kauf aus Text prüfen".to_string() } else { self.a_title.trim().to_string() };
                let a = AdRecord { title: titel.clone(), price: v.price, valuation: v.clone(), ..Default::default() };
                self.bestand.aus_anzeige(&a, chrono::Utc::now().timestamp());
                self.bestand_speichern();
                self.status = format!("{titel} im Bestand");
            }
            egui::ScrollArea::vertical().show(ui, |ui| valuation_view(ui, &v, None));
        }
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Aktionen als breite, flache Schaltflächen
            ui.horizontal(|ui| {
                let w = ((ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0).clamp(120.0, 260.0);
                if theme::action_button_sized(ui, "Speichern", self.accent, Some(w)).clicked() {
                    self.settings = self.edit.clone();
                    self.settings.save(&self.dir);
                    self.send(Cmd::Settings(Box::new(self.settings.clone())));
                    self.accent = theme::accent(self.settings.accent);
                    theme::apply(ui.ctx(), self.accent);
                    self.status = "Einstellungen gespeichert".into();
                }
                if theme::wide_button(ui, "Verwerfen", w).clicked() {
                    self.edit = self.settings.clone();
                    self.home_text = [coord_text(self.edit.travel.home_lat), coord_text(self.edit.travel.home_lon)];
                }
                if theme::wide_button(ui, "Preis-Cache leeren", w).clicked() {
                    self.send(Cmd::ClearCache);
                }
                if theme::wide_button(ui, "Datenordner öffnen", w).clicked() {
                    let _ = open::that(&self.dir);
                }
            });
            ui.add_space(12.0);
            if settings_grid(&mut self.edit, &mut self.home_text, self.accent, ui) {
                self.send(Cmd::TestNachricht(Box::new(self.edit.clone())));
                self.status = "Testnachricht wird gesendet · Ergebnis im Protokoll".into();
            }
            ui.add_space(8.0);
            let st = &self.stats;
            ui.label(format!("Anzeigen: {} online · {} offline · {} in Warteschlange · {}", st.ads, st.gone, st.queue, kb(st.store_bytes)));
            ui.label(format!("Preise: {} · {}", st.cache_entries, kb(st.cache_bytes)));
            ui.label(if st.last_full_scan > 0 { format!("Letzter Durchlauf: {}", fmt_ts(st.last_full_scan)) } else { "Noch kein Durchlauf".into() });
        });
    }

    fn log_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            for l in &self.log {
                ui.label(RichText::new(l).monospace().small());
            }
        });
    }
}

/// Kommazahl mit deutschem Dezimalzeichen
fn dec(v: &mut f64, decimals: usize) -> egui::DragValue<'_> {
    egui::DragValue::new(v)
        .fixed_decimals(decimals)
        .custom_formatter(move |n, _| format!("{n:.decimals$}").replace('.', ","))
        .custom_parser(|t| t.trim().replace(',', ".").parse().ok())
}

fn coord_text(v: Option<f64>) -> String {
    v.map(|x| x.to_string().replace('.', ",")).unwrap_or_default()
}

/// Einstellungen als Raster. `true`, wenn "Testnachricht senden" gedrückt wurde.
fn settings_grid(s: &mut Settings, home: &mut [String; 2], accent: Color32, ui: &mut egui::Ui) -> bool {
    let mut test = false;
    egui::Grid::new("settings").num_columns(2).spacing([24.0, 8.0]).min_col_width(220.0).show(ui, |ui| {
        let head = |ui: &mut egui::Ui, t: &str| {
            // Leerzeile als Abstand vor jedem weiteren Abschnitt: add_space ist im Grid nicht erlaubt
            if t != "Suche" {
                ui.label("");
                ui.end_row();
            }
            theme::section_title(ui, t, accent);
            ui.end_row();
        };
        head(ui, "Suche");
        ui.label("Ort");
        ui.text_edit_singleline(&mut s.location);
        ui.end_row();
        ui.label("Umkreis");
        egui::ComboBox::from_id_salt("radius").selected_text(format!("{} km", s.radius_km)).show_ui(ui, |ui| {
            for r in [5, 10, 20, 30, 35, 50, 100, 150, 200] {
                ui.selectable_value(&mut s.radius_km, r, format!("{r} km"));
            }
        });
        ui.end_row();
        ui.label("Intervall");
        ui.add(egui::DragValue::new(&mut s.interval_min).range(3..=240).suffix(" min"));
        ui.end_row();
        ui.label("Seiten pro Runde");
        ui.add(egui::DragValue::new(&mut s.pages).range(1..=20)).on_hover_text("Endet früher, wenn eine Seite nur bekannte Anzeigen enthält");
        ui.end_row();
        ui.label("Einzelteile und Bundles");
        ui.checkbox(&mut s.teile_suchen, "Auch PC-Zubehör durchsuchen: Grafikkarten, CPUs, Mainboards, RAM, SSDs, Aufrüstkits")
            .on_hover_text("Nur Anzeigen, deren Titel ein Teil nennt, werden geöffnet. Drucker, Monitore und Zubehör bleiben draußen");
        ui.end_row();
        ui.label("Neue Anzeigen pro Runde");
        ui.add(egui::DragValue::new(&mut s.max_new_per_cycle).range(5..=500));
        ui.end_row();
        ui.label("Komplett-Durchlauf alle");
        ui.add(egui::DragValue::new(&mut s.full_scan_hours).range(1..=168).suffix(" h"));
        ui.end_row();
        ui.label("Offline löschen nach");
        ui.add(egui::DragValue::new(&mut s.keep_gone_days).range(1..=365).suffix(" Tagen"));
        ui.end_row();
        ui.label("Pause zwischen Abrufen");
        ui.horizontal(|ui| {
            ui.add(dec(&mut s.delay_min, 1).range(1.0..=30.0).speed(0.1).suffix(" s"));
            ui.label("bis");
            ui.add(dec(&mut s.delay_max, 1).range(1.0..=60.0).speed(0.1).suffix(" s"));
        });
        ui.end_row();
        ui.label("Automatisch starten");
        ui.checkbox(&mut s.autostart, "");
        ui.end_row();

        head(ui, "Preise");
        ui.label("Quellen");
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.market.use_kleinanzeigen, "Kleinanzeigen");
            ui.checkbox(&mut s.market.use_ebay, "eBay verkauft");
            ui.checkbox(&mut s.market.use_geizhals, "Geizhals neu");
            ui.checkbox(&mut s.market.use_amazon, "Amazon neu");
        });
        ui.end_row();
        // eBay-API: offizieller Weg, wenn eBay die Seite mit verkauften Artikeln sperrt
        ui.label("eBay-API").on_hover_text(
            "Kostenloser Schlüssel von developer.ebay.com: Konto anlegen, unter Application Keys ein Production-Schlüsselpaar erzeugen, App ID und Cert ID hier eintragen. \
             Springt ein, wenn eBay die Seite mit verkauften Artikeln sperrt, und liefert dann gebrauchte Sofortkauf-Angebote aus Deutschland",
        );
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut s.market.ebay_app_id).hint_text("App ID (Client ID)").desired_width(200.0));
            ui.add(egui::TextEdit::singleline(&mut s.market.ebay_cert_id).hint_text("Cert ID (Client Secret)").password(true).desired_width(170.0))
                .on_hover_text("Wird unter Windows verschlüsselt gespeichert, nur dein Windows-Konto kann sie lesen");
            let ergebnis = ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<std::sync::Arc<std::sync::Mutex<Option<String>>>>(egui::Id::unique("ebay_test")).clone());
            if ui.add_enabled(!s.market.ebay_app_id.trim().is_empty() && !s.market.ebay_cert_id.trim().is_empty(), egui::Button::new("Testen")).clicked() {
                let (id, cert) = (s.market.ebay_app_id.clone(), s.market.ebay_cert_id.clone());
                let (e, ctx) = (ergebnis.clone(), ui.ctx().clone());
                *e.lock().unwrap() = Some("Prüfe …".into());
                std::thread::spawn(move || {
                    let f = pc_check::net::Fetcher::new((0.0, 0.0));
                    let text = match pc_check::ebay_api::EbayApi::new(&id, &cert).map(|a| a.testen(&f)) {
                        Some(Ok(n)) => format!("Funktioniert, {n} Angebote zu „rtx 3060“"),
                        Some(Err(e)) => e,
                        None => "App ID und Cert ID eintragen".into(),
                    };
                    *e.lock().unwrap() = Some(text);
                    ctx.request_repaint();
                });
            }
            let anzeige = ergebnis.lock().unwrap().clone();
            if let Some(t) = anzeige {
                ui.label(RichText::new(&t).small().color(if t.starts_with("Funktioniert") { GREEN } else { theme::TEXT_MUTED }));
            }
        });
        ui.end_row();
        ui.label("Abschlag auf Angebotspreise");
        ui.add(egui::DragValue::new(&mut s.market.ka_abschlag).range(0.0..=40.0).speed(0.5).suffix(" %")).on_hover_text(
            "Kleinanzeigen-Preise und eBay-Angebote über die API sind Angebotspreise, verkauft wird oft darunter. eBay-Verkaufspreise bleiben, wie sie sind, etwa 10 %",
        );
        ui.end_row();
        ui.label("Neupreis als Obergrenze");
        ui.add_enabled(s.market.use_geizhals || s.market.use_amazon, egui::Checkbox::without_text(&mut s.market.new_price_cap))
            .on_hover_text("Gebrauchtwert höchstens so hoch wie der günstigste Neupreis bei Geizhals oder Amazon");
        ui.end_row();
        ui.label("Preisbasis");
        egui::ComboBox::from_id_salt("basis").selected_text(basis_name(s.market.basis)).show_ui(ui, |ui| {
            for b in [PriceBasis::EbayFirst, PriceBasis::KleinanzeigenFirst, PriceBasis::Average, PriceBasis::Lower] {
                ui.selectable_value(&mut s.market.basis, b, basis_name(b));
            }
        });
        ui.end_row();
        ui.label("Mindestanzahl Treffer");
        ui.add(egui::DragValue::new(&mut s.market.min_samples).range(1..=20));
        ui.end_row();
        ui.label("Preise merken");
        ui.add(dec(&mut s.market.cache_days, 1).range(0.5..=30.0).speed(0.1).suffix(" Tage"));
        ui.end_row();
        ui.label("Abfragen pro Runde");
        ui.add(egui::DragValue::new(&mut s.market.max_lookups_per_cycle).range(5..=500));
        ui.end_row();
        ui.label("Mainboard schätzen");
        ui.checkbox(&mut s.deal.estimate_missing, "").on_hover_text("Fehlendes Mainboard bei Komplett-PCs, nur im möglichen Wert");
        ui.end_row();
        ui.label("HDDs ignorieren");
        ui.checkbox(&mut s.deal.exclude_psu_case_hdd, "").on_hover_text(
            "Festplatten gar nicht bewerten. Netzteil, Gehäuse und CPU-Kühler zählen immer nur zum möglichen Wert, nicht zum Worst Case",
        );
        ui.end_row();

        head(ui, "Fahrt");
        ui.label("Fahrt berechnen");
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.travel.enabled, "");
            ui.checkbox(&mut s.travel.use_routing, "Routing über OpenStreetMap");
        });
        ui.end_row();
        ui.label("Verbrauch");
        ui.add(dec(&mut s.travel.consumption_l_100km, 1).range(1.0..=30.0).speed(0.1).suffix(" l/100 km"));
        ui.end_row();
        ui.label("Spritpreis");
        ui.add(dec(&mut s.travel.fuel_price_eur_l, 2).range(0.5..=5.0).speed(0.01).suffix(" €/l"));
        ui.end_row();
        ui.label("Zusatzkosten");
        ui.add(dec(&mut s.travel.extra_eur_km, 2).range(0.0..=2.0).speed(0.01).suffix(" €/km"))
            .on_hover_text("Zum Beispiel Verschleiß, 0 = nur Sprit");
        ui.end_row();
        ui.label("Startpunkt");
        ui.horizontal(|ui| {
            let [lat, lon] = home;
            ui.add(egui::TextEdit::singleline(lat).desired_width(80.0).hint_text("Breite"));
            ui.add(egui::TextEdit::singleline(lon).desired_width(80.0).hint_text("Länge"));
            s.travel.home_lat = lat.replace(',', ".").trim().parse().ok();
            s.travel.home_lon = lon.replace(',', ".").trim().parse().ok();
            ui.label(RichText::new("leer = Suchort").small().weak());
        });
        ui.end_row();
        ui.label("Versandkosten");
        ui.add(dec(&mut s.versandkosten, 2).range(0.0..=50.0).speed(0.1).suffix(" €"))
            .on_hover_text("Bei \"Versand möglich\" zählen diese statt der Fahrt, wenn sie günstiger sind");
        ui.end_row();

        head(ui, "Deal");
        ui.label("");
        ui.label(RichText::new("Deal: eine der beiden Schwellen erreicht · Super Deal: beide").small().color(theme::TEXT_MUTED));
        ui.end_row();
        ui.label("Mindestersparnis");
        ui.add(egui::DragValue::new(&mut s.deal.min_savings_eur).range(0.0..=5000.0).suffix(" €")).on_hover_text("Für Komplett-PCs");
        ui.end_row();
        ui.label("Mindestfaktor");
        ui.add(dec(&mut s.deal.min_ratio, 2).range(1.0..=5.0).speed(0.01)).on_hover_text("Worst Case geteilt durch Preis und Fahrt, für Komplett-PCs");
        ui.end_row();
        ui.label("Teile: Mindestersparnis");
        ui.add(egui::DragValue::new(&mut s.deal.teile_min_savings_eur).range(0.0..=5000.0).suffix(" €"))
            .on_hover_text("Für Einzelteile und Bundles. Ein RAM-Kit spart selten 100 €, ist aber trotzdem ein guter Kauf");
        ui.end_row();
        ui.label("Teile: Mindestfaktor");
        ui.add(dec(&mut s.deal.teile_min_ratio, 2).range(1.0..=5.0).speed(0.01)).on_hover_text("Für Einzelteile und Bundles");
        ui.end_row();

        ui.label("Ausschließen");
        ui.add(egui::TextEdit::singleline(&mut s.exclude_words).hint_text("z. B. defekt, bastler, suche").desired_width(260.0))
            .on_hover_text("Wörter durch Komma getrennt. Anzeigen mit einem davon in Titel oder Beschreibung landen unter Ausgeblendet und werden nicht gemeldet. Gemerkte bleiben sichtbar.");
        ui.end_row();

        head(ui, "Wiederverkauf");
        ui.label("Kosten je Teil");
        ui.add(dec(&mut s.verkauf_kosten, 2).range(0.0..=50.0).speed(0.1).suffix(" €"))
            .on_hover_text("Versand und Verpackung, die du selbst trägst. Wird beim Verkauf eines Teils im Bestand vorbelegt");
        ui.end_row();
        ui.label("Text unter Inseraten");
        ui.add(egui::TextEdit::multiline(&mut s.inserat_fuss).desired_rows(2).desired_width(420.0))
            .on_hover_text("Steht unter jedem kopierten Inserat. {ort} wird durch deinen Ort ersetzt");
        ui.end_row();

        head(ui, "Suchaufträge");
        ui.label("Gesucht");
        ui.vertical(|ui| {
            let mut weg = None;
            for (i, a) in s.suchauftraege.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut a.begriff).id_salt(("such", i)).hint_text("z. B. RTX 3080").desired_width(200.0));
                    ui.label("bis");
                    ui.add(
                        egui::DragValue::new(&mut a.max_preis)
                            .range(0.0..=10_000.0)
                            .speed(5.0)
                            .custom_formatter(|n, _| if n <= 0.0 { "egal".into() } else { format!("{n:.0} €") })
                            .custom_parser(|t| if t.trim() == "egal" { Some(0.0) } else { t.trim().trim_end_matches('€').trim().replace(',', ".").parse().ok() }),
                    );
                    ui.checkbox(&mut a.bundesweit, "bundesweit mit Versand")
                        .on_hover_text("Zusätzlich ganz Deutschland durchsuchen, nur Anzeigen mit Versand. Einzelteile werden meist verschickt");
                    if ui.small_button("×").clicked() {
                        weg = Some(i);
                    }
                });
            }
            if let Some(i) = weg {
                s.suchauftraege.remove(i);
            }
            if ui
                .small_button("+ Suchauftrag")
                .on_hover_text("Neue Anzeigen, in denen alle Wörter vorkommen und die nicht mehr kosten, werden gemeldet. Filter Suchaufträge zeigt alle Treffer")
                .clicked()
            {
                s.suchauftraege.push(Default::default());
            }
        });
        ui.end_row();

        head(ui, "Darstellung");
        ui.label("Akzentfarbe");
        ui.horizontal(|ui| {
            let mut system = s.accent.is_none();
            if ui.checkbox(&mut system, "Windows-Farbe").changed() {
                s.accent = if system { None } else { Some(theme::accent(None).to_array()[..3].try_into().unwrap()) };
            }
            if let Some(c) = s.accent.as_mut() {
                ui.color_edit_button_srgb(c);
            }
            if umgebung::eingebettet() {
                ui.label(RichText::new("In der App-Umgebung gilt deren Farbe").small().color(theme::TEXT_MUTED));
            }
        });
        ui.end_row();

        head(ui, "Meldungen");
        ui.label("Windows");
        ui.checkbox(&mut s.windows_notify, "Deals als Benachrichtigung · Klick öffnet die Anzeige");
        ui.end_row();
        ui.label("Einfache Deals");
        ui.checkbox(&mut s.einfache_deals_melden, "Auch melden, nicht nur Super Deals")
            .on_hover_text("Super Deals erreichen beide Schwellen und werden immer gemeldet. Einfache Deals erreichen nur eine, das sind deutlich mehr");
        ui.end_row();
        ui.label("Ruhezeit");
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.ruhe_an, "von");
            ui.add_enabled(s.ruhe_an, egui::DragValue::new(&mut s.ruhe_von).range(0..=23).suffix(" Uhr"));
            ui.label("bis");
            ui.add_enabled(s.ruhe_an, egui::DragValue::new(&mut s.ruhe_bis).range(0..=23).suffix(" Uhr"));
        })
        .response
        .on_hover_text("Keine Windows-Meldungen und Telegram-Nachrichten. Die Überwachung läuft weiter, Deals stehen in der Liste");
        ui.end_row();
        ui.label("Telegram");
        ui.checkbox(&mut s.telegram_enabled, "Deals an einen Telegram-Bot schicken");
        ui.end_row();
        ui.label("Bot-Token");
        ui.add(egui::TextEdit::singleline(&mut s.telegram_token).password(true));
        ui.end_row();
        ui.label("Chat-ID");
        ui.text_edit_singleline(&mut s.telegram_chat);
        ui.end_row();
        ui.label("");
        test = ui.button("Testnachricht senden").on_hover_text("Mit den Angaben oben, auch ungespeichert. Ergebnis im Protokoll").clicked();
        ui.end_row();
    });
    test
}

/// Status in der Liste: nur Deal, möglicher Deal, Defekt oder fehlende Daten.
fn status_label(ui: &mut egui::Ui, a: &AdRecord) {
    let v = &a.valuation;
    if v.super_deal {
        ui.label(RichText::new("★★ Super Deal").color(GREEN).strong()).on_hover_text("Beide Schwellen erreicht: Mindestersparnis und Mindestfaktor");
    } else if v.is_deal {
        ui.label(RichText::new("★ Deal").color(GREEN)).on_hover_text("Eine der beiden Schwellen erreicht: Mindestersparnis oder Mindestfaktor");
    } else if v.possible_deal {
        ui.label(RichText::new("◇ Möglicher Deal").color(BLUE).strong());
    } else if a.extraction.flags.defect {
        ui.label(RichText::new("Defekt").color(RED));
    } else if v.no_data > 0 {
        ui.label(RichText::new(format!("{} ohne Daten", v.no_data)).weak());
    }
}

fn eur(v: f64) -> String {
    let s = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("{}{} €", if v < 0.0 { "-" } else { "" }, out)
}

fn signed_eur(v: f64) -> String {
    if v > 0.0 {
        format!("+{}", eur(v))
    } else {
        eur(v)
    }
}

fn eur_cents(v: f64) -> String {
    format!("{v:.2} €").replace('.', ",")
}

fn kb(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0).replace('.', ",")
    } else {
        format!("{} KB", (bytes as f64 / 1000.0).ceil())
    }
}

fn fmt_ts(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0).map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string()).unwrap_or_default()
}

/// "2026-12-22 21:46" -> "22.12.2026 21:46"
/// Unix-Zeit als "24.12. 14:30"
fn fmt_datum(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0).map(|d| d.with_timezone(&chrono::Local).format("%d.%m. %H:%M").to_string()).unwrap_or_default()
}

fn fmt_seen(s: &str) -> String {
    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").map(|d| d.format("%d.%m.%Y %H:%M").to_string()).unwrap_or_else(|_| s.to_string())
}

fn price_text(a: &AdRecord) -> String {
    match a.price {
        Some(p) => format!("{}{}", eur(p), if a.negotiable { " VB" } else { "" }),
        None if a.price_text.is_empty() => "–".into(),
        None => a.price_text.clone(),
    }
}

fn valuation_view(ui: &mut egui::Ui, v: &Valuation, price: Option<String>) {
    egui::Grid::new(ui.next_auto_id()).num_columns(3).spacing([16.0, 4.0]).show(ui, |ui| {
        if let Some(p) = price.or_else(|| v.price.map(eur)) {
            ui.label("Preis");
            ui.label(RichText::new(p).size(18.0).strong());
            ui.end_row();
            if let (Some(pw), Some(_)) = (v.price_worst, v.travel_cost) {
                ui.label("Mit Fahrt/Versand").on_hover_text("Preis plus Fahrt hin und zurück, bei Versand die Versandkosten, wenn günstiger");
                ui.label(RichText::new(eur(pw)).size(18.0));
                ui.end_row();
            }
        }
        ui.label("Worst Case").on_hover_text("Genannte Teile mit Marktpreis, verglichen mit Preis und Fahrt");
        ui.label(RichText::new(eur(v.worst)).size(18.0).strong());
        if let Some(d) = v.diff {
            ui.label(RichText::new(signed_eur(d)).size(15.0).color(if d >= 0.0 { GREEN } else { RED }));
        }
        ui.end_row();
        if v.possible > v.worst {
            ui.label(RichText::new("Möglich").color(BLUE)).on_hover_text("Worst Case plus Schätzungen, verglichen mit dem Preis");
            ui.label(RichText::new(eur(v.possible)).size(18.0).color(BLUE));
            if let Some(d) = v.diff_possible {
                ui.label(RichText::new(signed_eur(d)).size(15.0).color(BLUE));
            }
            ui.end_row();
        }
    });
    if v.super_deal {
        ui.label(RichText::new("★★ Super Deal · Mindestersparnis und Mindestfaktor erreicht").color(GREEN).strong());
    } else if v.is_deal {
        ui.label(RichText::new("★ Deal · eine der beiden Schwellen erreicht").color(GREEN).strong());
    } else if v.possible_deal {
        ui.label(RichText::new("◇ Möglicher Deal").color(BLUE).strong());
    }
    for w in &v.warnings {
        ui.label(RichText::new(w).color(AMBER));
    }
    let text_w = (ui.available_width() - 110.0).max(160.0);
    for (origin, title, color) in [
        (Origin::Listed, "Eingerechnet", None),
        (Origin::Estimated, "Geschätzt", Some(BLUE)),
        (Origin::NurMoeglich, "Nur im möglichen Wert", Some(BLUE)),
        (Origin::Excluded, "Nicht eingerechnet", None),
    ] {
        let parts: Vec<&PartValue> = v.parts.iter().filter(|p| p.origin == origin).collect();
        if parts.is_empty() {
            continue;
        }
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(15.0).color(color.unwrap_or(theme::TEXT_STRONG)));
        egui::Grid::new(ui.next_auto_id()).striped(true).num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            for p in parts {
                ui.vertical(|ui| {
                    ui.set_width(text_w);
                    part_view(ui, p);
                });
                match (origin, p.value) {
                    (Origin::Excluded, _) => ui.label(RichText::new("–").weak()),
                    (Origin::Estimated, Some(x)) => ui.label(RichText::new(format!("ca. {}", eur(x))).color(BLUE).size(15.0)),
                    (Origin::NurMoeglich, Some(x)) => ui.label(RichText::new(format!("+{}", eur(x))).color(BLUE).size(15.0))
                        .on_hover_text("Gehäuse, Netzteil und CPU-Kühler: Verkaufswert, zählt zum möglichen Wert, nicht zum Worst Case"),
                    (_, Some(x)) => ui.label(RichText::new(eur(x)).strong().size(15.0)),
                    (_, None) => ui.label(RichText::new("Keine Daten").weak()),
                };
                ui.end_row();
            }
        });
    }
}

fn part_view(ui: &mut egui::Ui, p: &PartValue) {
    let label = RichText::new(format!("{} · {}", p.category.short(), p.label));
    let label = match p.origin {
        Origin::Listed => label.strong(),
        Origin::Estimated => label.strong().italics().color(BLUE),
        Origin::NurMoeglich => label.color(BLUE),
        Origin::Excluded => label.weak(),
    };
    ui.add(egui::Label::new(label).wrap());
    let small = |ui: &mut egui::Ui, text: &str, color: Option<Color32>| {
        let t = RichText::new(text).small();
        ui.add(egui::Label::new(match color {
            Some(c) => t.color(c),
            None => t.weak(),
        })
        .wrap());
    };
    if p.origin != Origin::Excluded {
        // Die Quelle steht schon in den Detailzeilen; sonst Status wie "Wird abgefragt"
        let mut head: Vec<String> = p.note.clone().into_iter().collect();
        if p.detail.is_empty() {
            head.insert(0, p.source.clone());
        }
        if !head.is_empty() {
            small(ui, &head.join(" · "), if matches!(p.origin, Origin::Estimated | Origin::NurMoeglich) { Some(BLUE) } else { None });
        }
    }
    for line in p.detail.lines() {
        small(ui, line, None);
    }
    if p.ka_url.is_some() || p.ebay_url.is_some() || p.gh_url.is_some() {
        ui.horizontal_wrapped(|ui| {
            if let Some(q) = &p.query {
                ui.label(RichText::new(format!("Suche „{q}“")).small().weak());
            }
            if let Some(u) = &p.ka_url {
                ui.hyperlink_to(RichText::new("Kleinanzeigen ->").small(), u).on_hover_text(u);
            }
            if let Some(u) = &p.ebay_url {
                ui.hyperlink_to(RichText::new("eBay ->").small(), u).on_hover_text(u);
            }
            if let Some(u) = &p.gh_url {
                ui.hyperlink_to(RichText::new("Geizhals ->").small(), u).on_hover_text(u);
            }
            if let Some(q) = &p.query {
                let u = pc_check::amazon::search_url(q);
                ui.hyperlink_to(RichText::new("Amazon ->").small(), &u).on_hover_text(&u);
            }
        });
    }
    if !p.evidence.is_empty() {
        small(ui, &format!("Aus „{}“", p.evidence.trim_start_matches(|c: char| !c.is_alphanumeric())), None);
    }
}

fn travel_view(ui: &mut egui::Ui, a: &AdRecord, ts: &TravelSettings, home: Option<(f64, f64)>) {
    if !ts.enabled {
        return;
    }
    ui.label(RichText::new("Fahrt").strong());
    let Some(t) = a.travel else {
        ui.label(RichText::new("Unbekannt").weak());
        return;
    };
    ui.label(format!("Einfach {:.0} km · {}", t.km, fmt_minutes(t.minutes)));
    ui.label(RichText::new(format!("Hin und zurück {:.0} km · {} · {}", 2.0 * t.km, fmt_minutes(2.0 * t.minutes), eur_cents(ts.round_trip_cost(&t)))).strong());
    let mut basis = vec![
        if t.routed { "Route OpenStreetMap".to_string() } else { "Luftlinie geschätzt".to_string() },
        format!("{:.1} l/100 km", ts.consumption_l_100km).replace('.', ","),
        format!("{:.2} €/l", ts.fuel_price_eur_l).replace('.', ","),
    ];
    if ts.extra_eur_km > 0.0 {
        basis.push(format!("{:.2} €/km", ts.extra_eur_km).replace('.', ","));
    }
    ui.label(RichText::new(basis.join(" · ")).small().weak());
    if let (Some(h), Some(la), Some(lo)) = (home, a.lat, a.lon) {
        let url = format!("https://www.openstreetmap.org/directions?engine=fossgis_osrm_car&route={:.5}%2C{:.5}%3B{:.5}%2C{:.5}", h.0, h.1, la, lo);
        ui.hyperlink_to(RichText::new("Route ->").small(), url);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_events();
        self.ausschluss_aktualisieren();
        self.bestand_erinnern();
        self.bestand_schreiben(false);
        self.bestand_von_aussen();
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        if self.bestand_geaendert.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(1100));
        }
        // Deals im Titel, etwa "PC-Check · 2 Deals"
        let deals = self.ads.iter().filter(|a| a.valuation.is_deal && a.gone_since.is_none() && !self.versteckt(a)).count();
        let titel = match deals {
            0 => "PC-Check".to_string(),
            1 => "PC-Check · 1 Deal".to_string(),
            n => format!("PC-Check · {n} Deals"),
        };
        if titel != self.fenstertitel {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(titel.clone()));
            self.fenstertitel = titel;
        }
        let bar = egui::Frame::new().fill(theme::BAR).inner_margin(egui::Margin::symmetric(10, 6));
        egui::Panel::top("top").frame(bar).show(ui, |ui| self.top_bar(ui));
        let side = egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(8, 0));
        egui::Panel::left("nav").frame(side).resizable(false).exact_size(200.0).show(ui, |ui| self.sidebar(ui));
        if self.tab == Tab::Ads {
            let detail = egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 14, right: 10, top: 14, bottom: 10 });
            egui::Panel::right("detail").frame(detail).resizable(true).default_size(500.0).min_size(320.0).show(ui, |ui| self.detail(ui));
        }
        let central = egui::Frame::central_panel(&ui.ctx().global_style()).inner_margin(egui::Margin { left: 20, right: 16, top: 14, bottom: 10 });
        egui::CentralPanel::default().frame(central).show(ui, |ui| {
            let title = match self.tab {
                Tab::Ads => "Anzeigen",
                Tab::Bestand => "Bestand",
                Tab::Preise => "Teilepreise",
                Tab::Analyze => "Text prüfen",
                Tab::Settings => "Einstellungen",
                Tab::Log => "Protokoll",
            };
            theme::page_title(ui, title, self.accent);
            ui.add_space(8.0);
            match self.tab {
                Tab::Ads => self.ads_tab(ui),
                Tab::Bestand => self.bestand_tab(ui),
                Tab::Preise => self.preise_tab(ui),
                Tab::Analyze => self.analyze_tab(ui),
                Tab::Settings => self.settings_tab(ui),
                Tab::Log => self.log_tab(ui),
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.bestand_schreiben(true);
        self.send(Cmd::Shutdown);
    }
}

/// Programmsymbol: grüner Balken-Chart auf dunklem Grund.
fn icon() -> egui::IconData {
    let (w, h) = (64u32, 64u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let r = 12i32;
            let (cx, cy) = (x as i32, y as i32);
            let corner = |ax: i32, ay: i32| (cx - ax).pow(2) + (cy - ay).pow(2) > r * r;
            let outside = (cx < r && cy < r && corner(r, r))
                || (cx >= 64 - r && cy < r && corner(63 - r, r))
                || (cx < r && cy >= 64 - r && corner(r, 63 - r))
                || (cx >= 64 - r && cy >= 64 - r && corner(63 - r, 63 - r));
            if outside {
                continue;
            }
            let mut px = [28u8, 34, 44, 255];
            for (x0, x1, top) in [(12, 22, 40), (26, 36, 28), (40, 50, 16)] {
                if (x0..x1).contains(&cx) && (top..52).contains(&cy) {
                    px = [46, 190, 100, 255];
                }
            }
            rgba[i..i + 4].copy_from_slice(&px);
        }
    }
    egui::IconData { rgba, width: w, height: h }
}

fn main() -> eframe::Result {
    let options = |renderer: eframe::Renderer| eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("PC-Check").with_inner_size([1360.0, 820.0]).with_min_inner_size([900.0, 560.0]).with_icon(icon()),
        renderer,
        ..Default::default()
    };
    // Standard: wgpu (DirectX 12/Vulkan). Falls die Grafik dafür nicht reicht: OpenGL.
    let prefer_glow = std::env::var("PC_CHECK_RENDERER").map(|v| v == "glow").unwrap_or(false);
    let first = if prefer_glow { eframe::Renderer::Glow } else { eframe::Renderer::Wgpu };
    match umgebung::run_native("PC-Check", options(first), Box::new(|cc| Ok(Box::new(App::new(cc))))) {
        Ok(()) => Ok(()),
        Err(e) if !prefer_glow => {
            eprintln!("wgpu nicht verfügbar: {e}, starte mit OpenGL");
            umgebung::run_native("PC-Check", options(eframe::Renderer::Glow), Box::new(|cc| Ok(Box::new(App::new(cc)))))
        }
        Err(e) => Err(e),
    }
}

/// Betrag ohne Nachkommastellen: "1.234 €"
fn euro(v: f64) -> String {
    let n = v.round() as i64;
    let ziffern = n.unsigned_abs().to_string();
    let mut mit = String::new();
    for (i, c) in ziffern.chars().enumerate() {
        if i > 0 && (ziffern.len() - i).is_multiple_of(3) {
            mit.push('.');
        }
        mit.push(c);
    }
    format!("{}{mit} €", if n < 0 { "-" } else { "" })
}

/// Betrag mit Vorzeichen: "+120 €", "-35 €"
fn euro_vz(v: f64) -> String {
    if v.round() > 0.0 { format!("+{}", euro(v)) } else { euro(v) }
}

/// Datum ohne Uhrzeit
fn fmt_tag(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0).map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y").to_string()).unwrap_or_default()
}

fn euro_feld(v: &mut f64) -> egui::DragValue<'_> {
    egui::DragValue::new(v).range(0.0..=20_000.0).speed(1.0).max_decimals(2).suffix(" €")
}

/// Betrag, der fehlen darf: 0 heißt "nicht gesetzt" und zeigt "–"
fn euro_optional(ui: &mut egui::Ui, v: &mut Option<f64>) -> bool {
    euro_optional_r(ui, v).changed()
}

fn euro_optional_r(ui: &mut egui::Ui, v: &mut Option<f64>) -> egui::Response {
    let mut x = v.unwrap_or(0.0);
    let r = ui.add(
        egui::DragValue::new(&mut x)
            .range(0.0..=20_000.0)
            .speed(1.0)
            .max_decimals(2)
            .custom_formatter(|n, _| if n <= 0.0 { "–".into() } else { format!("{n:.0} €") })
            .custom_parser(|t| t.trim().trim_end_matches('€').trim().replace(',', ".").parse::<f64>().ok()),
    );
    if r.changed() {
        *v = (x > 0.0).then_some(x);
    }
    r
}

/// Datumsfeld "TT.MM.JJJJ": Beim Tippen bleibt der Text, beim Verlassen wird er gelesen. Ungültiges verfällt.
/// Die Antwort meldet `changed`, wenn sich das Datum geändert hat.
fn datum_feld(ui: &mut egui::Ui, ts: &mut i64, id: egui::Id) -> egui::Response {
    let puffer = id.with("text");
    let mut text = ui.data_mut(|d| d.get_temp::<String>(puffer)).unwrap_or_else(|| fmt_tag(*ts));
    let mut r = ui.add(egui::TextEdit::singleline(&mut text).id(id).min_size(egui::vec2(96.0, 0.0)).desired_width(96.0));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(puffer, text.clone()));
    }
    let mut neu = false;
    if r.lost_focus() {
        if let Some(t) = bestand::datum_lesen(&text).filter(|t| *t != *ts) {
            *ts = t;
            neu = true;
        }
        ui.data_mut(|d| d.remove::<String>(puffer));
    }
    // Nur eine echte Datumsänderung zählt, nicht jeder Tastendruck
    if neu {
        r.mark_changed();
    } else if r.changed() {
        r.flags.remove(egui::response::Flags::CHANGED);
    }
    r
}
