#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! PC-Check – Oberfläche (egui).

use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};
use pc_check::extract::extract;
use pc_check::market::{MarketService, PriceBasis};
use pc_check::model::Extraction;
use pc_check::monitor::{self, Cmd, Event, Stats, Worker};
use pc_check::net::Fetcher;
use pc_check::travel::fmt_minutes;
use pc_check::store::{data_dir, AdRecord, Settings};
use pc_check::valuation::{evaluate, Origin, PartValue, Valuation};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

const GREEN: Color32 = Color32::from_rgb(46, 160, 87);
const RED: Color32 = Color32::from_rgb(210, 70, 60);
const AMBER: Color32 = Color32::from_rgb(214, 158, 46);
/// Farbe für Schätzungen (mögliche Teile)
const BLUE: Color32 = Color32::from_rgb(110, 160, 230);

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Ads,
    Analyze,
    Settings,
    Log,
}

#[derive(PartialEq, Clone, Copy)]
enum Filter {
    All,
    Gone,
    Deals,
    PossibleDeals,
    Priced,
    Complete,
}

#[derive(PartialEq, Clone, Copy)]
enum Sort {
    Newest,
    Savings,
    Ratio,
    PriceAsc,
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
    sort: Sort,
    search: String,
    status: String,
    running: bool,
    busy: bool,
    log: Vec<String>,
    url_input: String,
    url_error: Option<String>,
    /// Anzeigen, für die Preise schon mit Vorrang angefordert wurden
    refresh_requested: std::collections::HashSet<String>,
    stats: Stats,
    // Text prüfen
    a_title: String,
    a_price: String,
    a_desc: String,
    a_result: Option<(Extraction, Valuation)>,
    a_rx: Option<Receiver<(Extraction, Valuation)>>,
    a_busy: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let dir = data_dir();
        let settings = Settings::load(&dir);
        let fetcher = Arc::new(Fetcher::new((settings.delay_min, settings.delay_max)));
        let market = Arc::new(MarketService::new(fetcher.clone(), settings.market.clone(), Some(dir.join("market_cache.json.gz"))));
        let ctx = cc.egui_ctx.clone();
        let repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx.request_repaint());
        let worker = monitor::spawn(settings.clone(), dir.clone(), market.clone(), fetcher, repaint);
        cc.egui_ctx.all_styles_mut(|style| style.spacing.item_spacing = egui::vec2(8.0, 6.0));
        if settings.autostart {
            let _ = worker.tx.send(Cmd::Start);
        }
        App {
            dir,
            edit: settings.clone(),
            settings,
            ads: Vec::new(),
            selected: None,
            worker,
            market,
            tab: Tab::Ads,
            filter: Filter::All,
            sort: Sort::Newest,
            search: String::new(),
            status: "Bereit – „Überwachung starten“ drücken".into(),
            running: false,
            busy: false,
            log: Vec::new(),
            url_input: String::new(),
            url_error: None,
            refresh_requested: Default::default(),
            stats: Stats::default(),
            a_title: String::new(),
            a_price: String::new(),
            a_desc: String::new(),
            a_result: None,
            a_rx: None,
            a_busy: false,
        }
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
                    if let Some(i) = self.ads.iter().position(|a| a.id == ad.id) {
                        self.ads[i] = *ad;
                    } else {
                        self.ads.insert(0, *ad);
                    }
                }
                Event::Loaded(ads) => self.ads = ads,
                Event::Removed(ids) => self.ads.retain(|a| !ids.contains(&a.id)),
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
        if let Some(rx) = &self.a_rx {
            if let Ok(r) = rx.try_recv() {
                self.a_result = Some(r);
                self.a_busy = false;
                self.a_rx = None;
            }
        }
    }

    fn visible(&self) -> Vec<&AdRecord> {
        let q = self.search.to_lowercase();
        let mut v: Vec<&AdRecord> = self
            .ads
            .iter()
            .filter(|a| match self.filter {
                Filter::All => a.gone_since.is_none(),
                Filter::Gone => a.gone_since.is_some(),
                Filter::Deals => a.valuation.is_deal && a.gone_since.is_none(),
                Filter::PossibleDeals => a.valuation.is_deal || a.valuation.possible_deal,
                Filter::Priced => a.price.is_some() && a.valuation.possible > 0.0,
                Filter::Complete => a.extraction.flags.complete_pc,
            })
            .filter(|a| q.is_empty() || a.title.to_lowercase().contains(&q) || a.description.to_lowercase().contains(&q))
            .collect();
        match self.sort {
            Sort::Newest => v.sort_by(|a, b| b.posted_ts.cmp(&a.posted_ts).then(b.first_seen.cmp(&a.first_seen))),
            Sort::Savings => v.sort_by(|a, b| b.valuation.diff.unwrap_or(-1e9).partial_cmp(&a.valuation.diff.unwrap_or(-1e9)).unwrap()),
            Sort::Ratio => v.sort_by(|a, b| b.valuation.ratio.unwrap_or(0.0).partial_cmp(&a.valuation.ratio.unwrap_or(0.0)).unwrap()),
            Sort::PriceAsc => v.sort_by(|a, b| a.price.unwrap_or(1e9).partial_cmp(&b.price.unwrap_or(1e9)).unwrap()),
        }
        v
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("PC-Check").strong());
            ui.label(RichText::new(format!("Kleinanzeigen · {} · {} km", self.settings.location, self.settings.radius_km)).weak());
            ui.separator();
            if self.running {
                if ui.button("■ Überwachung stoppen").clicked() {
                    self.worker.abort.store(true, std::sync::atomic::Ordering::SeqCst);
                    let _ = self.worker.tx.send(Cmd::Stop);
                }
            } else if ui.button(RichText::new("▶ Überwachung starten").strong()).clicked() {
                let _ = self.worker.tx.send(Cmd::Start);
            }
            if ui.add_enabled(!self.busy, egui::Button::new("Jetzt prüfen")).clicked() {
                let _ = self.worker.tx.send(Cmd::CheckNow);
            }
            if ui.add_enabled(!self.busy, egui::Button::new("Alle Angebote durchsuchen")).on_hover_text("Alle Ergebnisseiten der Suche durchgehen (Komplett-Durchlauf)").clicked() {
                let _ = self.worker.tx.send(Cmd::FullScan);
            }
            if ui.add_enabled(!self.busy, egui::Button::new("Alle neu bewerten")).on_hover_text("Erkennung und Marktpreise für alle gespeicherten Anzeigen neu berechnen").clicked() {
                let _ = self.worker.tx.send(Cmd::Reevaluate);
            }
            if self.busy {
                ui.spinner();
                if ui.small_button("Abbrechen").clicked() {
                    self.worker.abort.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
            ui.label(&self.status);
        });
        ui.horizontal(|ui| {
            for (t, name) in [(Tab::Ads, "Anzeigen"), (Tab::Analyze, "Text prüfen"), (Tab::Settings, "Einstellungen"), (Tab::Log, "Protokoll")] {
                if ui.selectable_label(self.tab == t, name).clicked() {
                    self.tab = t;
                }
            }
            ui.separator();
            let online: Vec<&AdRecord> = self.ads.iter().filter(|a| a.gone_since.is_none()).collect();
            let deals = online.iter().filter(|a| a.valuation.is_deal).count();
            let possible = online.iter().filter(|a| a.valuation.possible_deal).count();
            ui.label(format!("{} Anzeigen online · ", online.len()));
            ui.label(RichText::new(format!("{deals} Deals")).color(GREEN).strong());
            if possible > 0 {
                ui.label(RichText::new(format!("· {possible} mögliche")).color(BLUE));
            }
            ui.separator();
            // Link zu einer bestimmten Anzeige bewerten
            let resp = ui.add(egui::TextEdit::singleline(&mut self.url_input).hint_text("Kleinanzeigen-Link einfügen …").desired_width(320.0));
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button("Bewerten").on_hover_text("Diese Anzeige lesen und bewerten").clicked() || enter) && !self.url_input.trim().is_empty() {
                let _ = self.worker.tx.send(Cmd::AnalyzeUrl(self.url_input.trim().to_string()));
                self.url_error = None;
                self.status = "Link wird geprüft …".into();
            }
            if let Some(e) = &self.url_error {
                ui.label(RichText::new(e).color(RED));
            }
        });
    }

    fn ads_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("filter")
                .selected_text(match self.filter {
                    Filter::All => "Alle (online)",
                    Filter::Gone => "Nicht mehr online",
                    Filter::Deals => "Nur Deals (Worst Case)",
                    Filter::PossibleDeals => "Deals und mögliche Deals",
                    Filter::Priced => "Mit Preis und Teilewert",
                    Filter::Complete => "Nur Komplett-PCs",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.filter, Filter::All, "Alle (online)");
                    ui.selectable_value(&mut self.filter, Filter::Deals, "Nur Deals (Worst Case)");
                    ui.selectable_value(&mut self.filter, Filter::PossibleDeals, "Deals und mögliche Deals");
                    ui.selectable_value(&mut self.filter, Filter::Priced, "Mit Preis und Teilewert");
                    ui.selectable_value(&mut self.filter, Filter::Complete, "Nur Komplett-PCs");
                    ui.selectable_value(&mut self.filter, Filter::Gone, "Nicht mehr online");
                });
            egui::ComboBox::from_id_salt("sort")
                .selected_text(match self.sort {
                    Sort::Newest => "Neueste zuerst",
                    Sort::Savings => "Größte Ersparnis",
                    Sort::Ratio => "Bester Faktor",
                    Sort::PriceAsc => "Günstigste zuerst",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.sort, Sort::Newest, "Neueste zuerst");
                    ui.selectable_value(&mut self.sort, Sort::Savings, "Größte Ersparnis");
                    ui.selectable_value(&mut self.sort, Sort::Ratio, "Bester Faktor");
                    ui.selectable_value(&mut self.sort, Sort::PriceAsc, "Günstigste zuerst");
                });
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Suchen …").desired_width(220.0));
        });
        ui.add_space(4.0);
        let rows: Vec<AdRecord> = self.visible().into_iter().cloned().collect();
        let mut clicked: Option<String> = None;
        let title_w = (ui.available_width() - 470.0).max(260.0);
        // Text in der Liste nicht markierbar, sonst schluckt die Textauswahl den Klick auf die Zeile
        ui.style_mut().interaction.selectable_labels = false;
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .sense(egui::Sense::click())
            .column(Column::initial(title_w).at_least(200.0).clip(true))
            .column(Column::initial(85.0))
            .column(Column::initial(90.0))
            .column(Column::initial(90.0))
            .column(Column::initial(80.0))
            .column(Column::remainder().at_least(120.0).clip(true))
            .header(22.0, |mut h| {
                for (t, tip) in [
                    ("Anzeige", ""),
                    ("Preis", ""),
                    ("Worst Case", "Nur genau genannte Teile mit Marktdaten (ohne Netzteil, Gehäuse, HDD)"),
                    ("Möglich", "Worst Case plus Schätzungen für mögliche Teile"),
                    ("Differenz", "Worst Case minus Preis"),
                    ("Status", ""),
                ] {
                    h.col(|ui| {
                        let r = ui.strong(t);
                        if !tip.is_empty() {
                            r.on_hover_text(tip);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(40.0, rows.len(), |mut row| {
                    let a = &rows[row.index()];
                    let v = &a.valuation;
                    row.set_selected(self.selected.as_deref() == Some(a.id.as_str()));
                    row.col(|ui| {
                        ui.vertical(|ui| {
                            let t = RichText::new(&a.title).strong();
                            ui.label(if v.is_deal { t.color(GREEN) } else if v.possible_deal { t.color(BLUE) } else { t });
                            ui.label(RichText::new(format!("{} · {}", a.location, a.posted)).small().weak());
                        });
                    });
                    row.col(|ui| {
                        ui.label(price_text(a));
                    });
                    row.col(|ui| {
                        if v.worst > 0.0 {
                            let lower = v.parts.iter().any(|p| p.origin == Origin::Listed && p.value.is_none());
                            ui.label(RichText::new(format!("{}{}", if lower { "≥ " } else { "" }, eur(v.worst))).strong());
                        } else {
                            ui.label(RichText::new("keine Daten").weak());
                        }
                    });
                    row.col(|ui| {
                        if v.possible > v.worst {
                            ui.label(RichText::new(eur(v.possible)).color(BLUE));
                        } else if v.possible > 0.0 {
                            ui.label(RichText::new("–").weak());
                        }
                    });
                    row.col(|ui| {
                        if let (Some(d), true) = (v.diff, v.worst > 0.0) {
                            ui.label(RichText::new(format!("{:+.0} €", d)).color(if d >= 0.0 { GREEN } else { RED }));
                        }
                    });
                    row.col(|ui| {
                        if a.gone_since.is_some() {
                            ui.label(RichText::new("nicht mehr online").color(RED));
                        } else if v.is_deal {
                            ui.label(RichText::new("★ Deal").color(GREEN).strong());
                        } else if v.possible_deal {
                            ui.label(RichText::new("◇ möglicher Deal").color(BLUE).strong());
                        } else if a.extraction.flags.defect {
                            ui.label(RichText::new("defekt?").color(RED));
                        } else if a.extraction.flags.integrated {
                            ui.label(RichText::new("Komplettgerät").weak());
                        } else if a.extraction.flags.wanted {
                            ui.label(RichText::new("Gesuch").weak());
                        } else if v.pending > 0 {
                            ui.label(RichText::new(format!("{} Preise folgen", v.pending)).color(AMBER));
                        } else if v.no_data > 0 {
                            ui.label(RichText::new(format!("{} ohne Daten", v.no_data)).weak());
                        }
                    });
                    if row.response().clicked() {
                        clicked = Some(a.id.clone());
                    }
                });
            });
        if let Some(id) = clicked {
            // Die Detailansicht wird vor der Liste gezeichnet -> neu zeichnen, damit sie sofort erscheint
            self.selected = Some(id);
            ui.ctx().request_repaint();
        }
    }

    fn detail(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selected.clone() else {
            ui.add_space(20.0);
            ui.label(RichText::new("Anzeige in der Liste anklicken, um die Bewertung zu sehen.").weak());
            return;
        };
        let Some(a) = self.ads.iter().find(|a| a.id == id).cloned() else { return };
        // Fehlende Preise sofort abfragen, sobald die Anzeige angesehen wird
        if a.valuation.pending > 0 && self.refresh_requested.insert(a.id.clone()) {
            let _ = self.worker.tx.send(Cmd::RefreshAd { id: a.id.clone(), force: false });
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.heading(&a.title);
            ui.label(RichText::new(format!("{} · {} · gefunden {}", a.location, a.posted, a.first_seen)).weak());
            ui.horizontal(|ui| {
                if ui.button("Anzeige auf Kleinanzeigen öffnen ↗").clicked() {
                    let _ = open::that(&a.url);
                }
                if ui.button("Preise neu abfragen").on_hover_text("Alle Teilepreise dieser Anzeige jetzt frisch bei Kleinanzeigen/eBay abfragen").clicked() {
                    let _ = self.worker.tx.send(Cmd::RefreshAd { id: a.id.clone(), force: true });
                    self.status = "Preise werden abgefragt …".into();
                }
            });
            if a.valuation.pending > 0 {
                ui.label(
                    RichText::new(format!(
                        "{} Preis(e) werden gerade abgefragt – die App fragt nacheinander mit Pausen ab, das dauert pro Teil einige Sekunden.",
                        a.valuation.pending
                    ))
                    .color(AMBER),
                );
            }
            if a.gone_since.is_some() {
                ui.label(RichText::new("Nicht mehr online (verkauft oder gelöscht)").color(RED));
            }
            ui.add_space(6.0);
            valuation_view(ui, &a.valuation, Some(price_text(&a)));
            ui.add_space(8.0);
            self.travel_view(ui, &a);
            ui.add_space(6.0);
            egui::CollapsingHeader::new("Beschreibung").default_open(false).show(ui, |ui| {
                ui.label(&a.description);
            });
        });
    }

    fn travel_view(&self, ui: &mut egui::Ui, a: &AdRecord) {
        let ts = &self.settings.travel;
        if !ts.enabled {
            return;
        }
        ui.label(RichText::new("Fahrt").strong());
        let Some(t) = a.travel else {
            ui.label(RichText::new("Noch nicht berechnet – wird bei „Alle neu bewerten“ ergänzt.").weak());
            return;
        };
        let cost = ts.round_trip_cost(&t);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Einfach: {:.0} km · {}", t.km, fmt_minutes(t.minutes)));
            ui.separator();
            ui.label(RichText::new(format!("Hin und zurück: {:.0} km · {}", 2.0 * t.km, fmt_minutes(2.0 * t.minutes))).strong());
            ui.separator();
            ui.label(RichText::new(format!("Kosten ca. {}", eur_cents(cost))).strong());
        });
        ui.label(
            RichText::new(format!(
                "{} · {:.1} l/100 km × {:.2} €/l{}",
                if t.routed { "Strecke per Straßen-Routing (OpenStreetMap)" } else { "Strecke geschätzt (Luftlinie × 1,3, 60 km/h)" },
                ts.consumption_l_100km,
                ts.fuel_price_eur_l,
                if ts.extra_eur_km > 0.0 { format!(" + {:.2} €/km", ts.extra_eur_km) } else { String::new() }
            ))
            .small()
            .weak(),
        );
        if let Some(p) = a.price {
            ui.label(format!("Preis inklusive Fahrt: {}", eur(p + cost)));
            let d = a.valuation.worst - p - cost;
            if a.valuation.worst > 0.0 {
                ui.label(RichText::new(format!("Differenz Worst Case inklusive Fahrt: {:+.0} €", d)).color(if d >= 0.0 { GREEN } else { RED }));
            }
        }
        let home = match (ts.home_lat, ts.home_lon) {
            (Some(la), Some(lo)) => Some((la, lo)),
            _ => self.stats.home,
        };
        if let (Some(h), Some(la), Some(lo)) = (home, a.lat, a.lon) {
            let url = format!("https://www.openstreetmap.org/directions?engine=fossgis_osrm_car&route={:.5}%2C{:.5}%3B{:.5}%2C{:.5}", h.0, h.1, la, lo);
            ui.hyperlink_to(RichText::new("Route auf OpenStreetMap ansehen ↗").small(), url);
        }
    }

    fn analyze_tab(&mut self, ui: &mut egui::Ui) {
        ui.label("Beliebigen Anzeigentext einfügen und bewerten lassen – zum Testen der Erkennung.");
        ui.horizontal(|ui| {
            ui.label("Titel");
            ui.add(egui::TextEdit::singleline(&mut self.a_title).desired_width(420.0));
            ui.label("Preis €");
            ui.add(egui::TextEdit::singleline(&mut self.a_price).desired_width(80.0));
        });
        ui.add(egui::TextEdit::multiline(&mut self.a_desc).desired_rows(10).desired_width(f32::INFINITY).hint_text("Beschreibung …"));
        ui.horizontal(|ui| {
            let price: Option<f64> = self.a_price.replace(',', ".").trim().parse().ok();
            if ui.button("Auswerten (nur gespeicherte Preise)").clicked() {
                let e = extract(&self.a_title, &self.a_desc);
                let v = evaluate(&e, price, false, &self.market, &self.settings.deal, false);
                self.a_result = Some((e, v));
            }
            if ui.add_enabled(!self.a_busy, egui::Button::new("Mit aktuellen Marktpreisen")).clicked() {
                let (tx, rx) = channel();
                let (t, d, m, deal) = (self.a_title.clone(), self.a_desc.clone(), self.market.clone(), self.settings.deal.clone());
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    m.reset_budget();
                    let e = extract(&t, &d);
                    let v = evaluate(&e, price, false, &m, &deal, true);
                    let _ = tx.send((e, v));
                    ctx.request_repaint();
                });
                self.a_rx = Some(rx);
                self.a_busy = true;
            }
            if self.a_busy {
                ui.spinner();
                ui.label("Marktpreise werden abgefragt (mit Pausen, kann etwas dauern) …");
            }
        });
        ui.separator();
        if let Some((_, v)) = &self.a_result {
            let v = v.clone();
            egui::ScrollArea::vertical().show(ui, |ui| valuation_view(ui, &v, None));
        }
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            settings_grid(&mut self.edit, ui);
            self.settings_buttons(ui);
        });
    }

    fn settings_buttons(&mut self, ui: &mut egui::Ui) {
        {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Speichern und übernehmen").strong()).clicked() {
                    self.settings = self.edit.clone();
                    self.settings.save(&self.dir);
                    let _ = self.worker.tx.send(Cmd::Settings(self.settings.clone()));
                    self.status = "Einstellungen gespeichert".into();
                }
                if ui.button("Verwerfen").clicked() {
                    self.edit = self.settings.clone();
                }
                if ui.button(format!("Preis-Cache leeren ({} Einträge)", self.market.cache_len())).clicked() {
                    let _ = self.worker.tx.send(Cmd::ClearCache);
                }
                if ui.button("Datenordner öffnen").clicked() {
                    let _ = open::that(&self.dir);
                }
            });
            ui.add_space(6.0);
            let st = &self.stats;
            ui.label(format!(
                "Gespeichert: {} Anzeigen online, {} nicht mehr online, {} in der Warteschlange – {} · Teilepreise: {} Einträge – {}",
                st.ads,
                st.gone,
                st.queue,
                kb(st.store_bytes),
                st.cache_entries,
                kb(st.cache_bytes)
            ));
            ui.label(if st.last_full_scan > 0 {
                format!("Letzter Komplett-Durchlauf: {}", chrono::DateTime::from_timestamp(st.last_full_scan, 0).map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string()).unwrap_or_default())
            } else {
                "Noch kein Komplett-Durchlauf – startet automatisch mit der Überwachung".into()
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Teilewerte stammen ausschließlich aus Kleinanzeigen-Angeboten und verkauften eBay-Artikeln. Gibt es zu wenige passende Vergleichspreise, steht dort „keine Daten“.").weak());
        }
    }
}

fn settings_grid(s: &mut Settings, ui: &mut egui::Ui) {
    {
            egui::Grid::new("settings").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.strong("Suche");
                ui.end_row();
                ui.label("Ort (PLZ und Name)");
                ui.text_edit_singleline(&mut s.location);
                ui.end_row();
                ui.label("Umkreis");
                egui::ComboBox::from_id_salt("radius").selected_text(format!("{} km", s.radius_km)).show_ui(ui, |ui| {
                    for r in [5, 10, 20, 30, 35, 50, 100, 150, 200] {
                        ui.selectable_value(&mut s.radius_km, r, format!("{r} km"));
                    }
                });
                ui.end_row();
                ui.label("Seiten pro normaler Runde (max.)");
                ui.add(egui::DragValue::new(&mut s.pages).range(1..=20)).on_hover_text("Die Runde hört früher auf, sobald eine Seite nur bekannte Anzeigen enthält");
                ui.end_row();
                ui.label("Komplett-Durchlauf alle (Stunden)");
                ui.add(egui::DragValue::new(&mut s.full_scan_hours).range(1..=168)).on_hover_text("Alle Ergebnisseiten durchsuchen; erkennt auch verkaufte/gelöschte Anzeigen");
                ui.end_row();
                ui.label("Neue Anzeigen pro Runde lesen (max.)");
                ui.add(egui::DragValue::new(&mut s.max_new_per_cycle).range(5..=500));
                ui.end_row();
                ui.label("Nicht mehr online: löschen nach (Tagen)");
                ui.add(egui::DragValue::new(&mut s.keep_gone_days).range(1..=365));
                ui.end_row();
                ui.label("Abstand zwischen Runden (Minuten)");
                ui.add(egui::DragValue::new(&mut s.interval_min).range(3..=240));
                ui.end_row();
                ui.label("Pause zwischen Seitenabrufen (Sekunden)");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut s.delay_min).range(1.0..=30.0).speed(0.1));
                    ui.label("bis");
                    ui.add(egui::DragValue::new(&mut s.delay_max).range(1.0..=60.0).speed(0.1));
                });
                ui.end_row();
                ui.label("Beim Start automatisch überwachen");
                ui.checkbox(&mut s.autostart, "");
                ui.end_row();

                ui.strong("Preise");
                ui.end_row();
                ui.label("Quellen");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut s.market.use_kleinanzeigen, "Kleinanzeigen (Angebote)");
                    ui.checkbox(&mut s.market.use_ebay, "eBay (verkaufte Artikel)");
                });
                ui.end_row();
                ui.label("Preisbasis");
                egui::ComboBox::from_id_salt("basis")
                    .selected_text(basis_name(s.market.basis))
                    .show_ui(ui, |ui| {
                        for b in [PriceBasis::EbayFirst, PriceBasis::KleinanzeigenFirst, PriceBasis::Average, PriceBasis::Lower] {
                            ui.selectable_value(&mut s.market.basis, b, basis_name(b));
                        }
                    });
                ui.end_row();
                ui.label("Mindestanzahl Vergleichspreise");
                ui.add(egui::DragValue::new(&mut s.market.min_samples).range(1..=20));
                ui.end_row();
                ui.label("Marktpreise merken (Tage)");
                ui.add(egui::DragValue::new(&mut s.market.cache_days).range(0.5..=30.0).speed(0.1));
                ui.end_row();
                ui.label("Max. Preisabfragen pro Runde");
                ui.add(egui::DragValue::new(&mut s.market.max_lookups_per_cycle).range(5..=200));
                ui.end_row();
                ui.label("Nicht genannte Teile schätzen");
                ui.checkbox(&mut s.deal.estimate_missing, "Mainboard schätzen, wenn es nicht genannt ist (nur im möglichen Wert)");
                ui.end_row();
                ui.label("Netzteil, Gehäuse, HDDs");
                ui.checkbox(&mut s.deal.exclude_psu_case_hdd, "nicht einrechnen");
                ui.end_row();

                ui.strong("Fahrt");
                ui.end_row();
                ui.label("Fahrt anzeigen");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut s.travel.enabled, "");
                    ui.checkbox(&mut s.travel.use_routing, "Straßen-Routing (OSRM/OpenStreetMap), sonst Schätzung");
                });
                ui.end_row();
                ui.label("Verbrauch (l/100 km)");
                ui.add(egui::DragValue::new(&mut s.travel.consumption_l_100km).range(1.0..=30.0).speed(0.1));
                ui.end_row();
                ui.label("Spritpreis (€/l)");
                ui.add(egui::DragValue::new(&mut s.travel.fuel_price_eur_l).range(0.5..=5.0).speed(0.01));
                ui.end_row();
                ui.label("Weitere Kosten (€/km)");
                ui.add(egui::DragValue::new(&mut s.travel.extra_eur_km).range(0.0..=2.0).speed(0.01)).on_hover_text("z.B. Verschleiß; 0 = nur Sprit");
                ui.end_row();
                ui.label("Eigener Startpunkt (optional)");
                ui.horizontal(|ui| {
                    let mut lat = s.travel.home_lat.map(|v| v.to_string()).unwrap_or_default();
                    let mut lon = s.travel.home_lon.map(|v| v.to_string()).unwrap_or_default();
                    ui.label("Breite");
                    ui.add(egui::TextEdit::singleline(&mut lat).desired_width(80.0).hint_text("48.5879"));
                    ui.label("Länge");
                    ui.add(egui::TextEdit::singleline(&mut lon).desired_width(80.0).hint_text("8.8793"));
                    s.travel.home_lat = lat.replace(',', ".").trim().parse().ok();
                    s.travel.home_lon = lon.replace(',', ".").trim().parse().ok();
                    ui.label(RichText::new("leer = Mittelpunkt des Suchorts").small().weak());
                });
                ui.end_row();

                ui.strong("Deal");
                ui.end_row();
                ui.label("Mindest-Ersparnis (€)");
                ui.add(egui::DragValue::new(&mut s.deal.min_savings_eur).range(0.0..=5000.0));
                ui.end_row();
                ui.label("Mindest-Faktor Teilewert/Preis");
                ui.add(egui::DragValue::new(&mut s.deal.min_ratio).range(1.0..=5.0).speed(0.01));
                ui.end_row();

                ui.strong("Telegram (optional)");
                ui.end_row();
                ui.label("Deals per Telegram melden");
                ui.checkbox(&mut s.telegram_enabled, "");
                ui.end_row();
                ui.label("Bot-Token");
                ui.add(egui::TextEdit::singleline(&mut s.telegram_token).password(true));
                ui.end_row();
                ui.label("Chat-ID");
                ui.text_edit_singleline(&mut s.telegram_chat);
                ui.end_row();
            });
    }
}

impl App {
    fn log_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            for l in &self.log {
                ui.label(RichText::new(l).monospace().small());
            }
        });
    }
}

fn basis_name(b: PriceBasis) -> &'static str {
    match b {
        PriceBasis::EbayFirst => "eBay-Verkaufspreise bevorzugen",
        PriceBasis::KleinanzeigenFirst => "Kleinanzeigen-Angebote bevorzugen",
        PriceBasis::Average => "Mittelwert aus beiden",
        PriceBasis::Lower => "Niedrigeren Wert nehmen (vorsichtig)",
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

fn kb(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0).replace('.', ",")
    } else {
        format!("{} KB", (bytes as f64 / 1000.0).ceil())
    }
}

fn eur_cents(v: f64) -> String {
    format!("{:.2} €", v).replace('.', ",")
}

fn price_text(a: &AdRecord) -> String {
    match a.price {
        Some(p) => format!("{}{}", eur(p), if a.negotiable { " VB" } else { "" }),
        None => if a.price_text.is_empty() { "–".into() } else { a.price_text.clone() },
    }
}

fn valuation_view(ui: &mut egui::Ui, v: &Valuation, price: Option<String>) {
    ui.horizontal_wrapped(|ui| {
        if let Some(p) = price.or_else(|| v.price.map(eur)) {
            ui.label("Preis");
            ui.label(RichText::new(p).size(20.0).strong());
            ui.add_space(14.0);
        }
        ui.label("Worst Case").on_hover_text("Nur genau genannte Teile mit Marktdaten");
        ui.label(RichText::new(eur(v.worst)).size(20.0).strong());
        if let Some(d) = v.diff {
            ui.label(RichText::new(format!("{:+.0} €", d)).size(15.0).color(if d >= 0.0 { GREEN } else { RED }));
        }
        if v.possible > v.worst {
            ui.add_space(14.0);
            ui.label(RichText::new("Möglich").color(BLUE)).on_hover_text("Worst Case plus Schätzungen für mögliche Teile");
            ui.label(RichText::new(eur(v.possible)).size(20.0).color(BLUE));
            if let Some(d) = v.diff_possible {
                ui.label(RichText::new(format!("{:+.0} €", d)).size(15.0).color(BLUE));
            }
        }
    });
    if v.is_deal {
        ui.label(RichText::new("★ DEAL – schon im Worst Case").color(GREEN).strong());
    } else if v.possible_deal {
        ui.label(RichText::new("◇ Möglicher Deal – nur mit den Schätzungen").color(BLUE).strong());
    }
    let unpriced = v.parts.iter().filter(|p| p.origin == Origin::Listed && p.value.is_none()).count();
    if unpriced > 0 {
        ui.label(RichText::new(format!("{unpriced} genannte(s) Teil(e) ohne Marktdaten{} – der Worst Case ist eine Untergrenze.", if v.pending > 0 { ", Abfrage folgt" } else { "" })).color(AMBER));
    }
    for w in &v.warnings {
        ui.label(RichText::new(format!("⚠ {w}")).color(AMBER));
    }
    let sections = [
        (Origin::Listed, "Eingerechnet (Worst Case)", None),
        (Origin::Estimated, "◇ Schätzungen für mögliche Teile – nur im möglichen Wert", Some(BLUE)),
        (Origin::Excluded, "Nicht eingerechnet", None),
    ];
    let text_w = (ui.available_width() - 110.0).max(160.0);
    for (origin, title, color) in sections {
        let parts: Vec<&PartValue> = v.parts.iter().filter(|p| p.origin == origin).collect();
        if parts.is_empty() {
            continue;
        }
        ui.add_space(8.0);
        let t = RichText::new(title).strong();
        ui.label(match color {
            Some(c) => t.color(c),
            None => t,
        });
        egui::Grid::new(ui.next_auto_id()).striped(true).num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            for p in parts {
                ui.vertical(|ui| {
                    ui.set_width(text_w);
                    let label = RichText::new(format!("{}{} · {}", if origin == Origin::Estimated { "◇ " } else { "" }, p.category.short(), p.label));
                    let label = match origin {
                        Origin::Listed => label.strong(),
                        Origin::Estimated => label.strong().italics().color(BLUE),
                        Origin::Excluded => label.weak(),
                    };
                    ui.add(egui::Label::new(label).wrap());
                    if origin != Origin::Excluded {
                        ui.add(egui::Label::new(RichText::new(&p.source).small()).wrap());
                    }
                    if !p.detail.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&p.detail).small().weak()).wrap());
                    }
                    if let Some(n) = &p.note {
                        ui.add(egui::Label::new(RichText::new(n).small().color(if origin == Origin::Estimated { BLUE } else { AMBER })).wrap());
                    }
                    if p.ka_url.is_some() || p.ebay_url.is_some() {
                        ui.horizontal_wrapped(|ui| {
                            if let Some(q) = &p.query {
                                ui.label(RichText::new(format!("Suche „{q}“:")).small().weak());
                            }
                            if let Some(u) = &p.ka_url {
                                ui.hyperlink_to(RichText::new("Kleinanzeigen ↗").small(), u).on_hover_text(u);
                            }
                            if let Some(u) = &p.ebay_url {
                                ui.hyperlink_to(RichText::new("eBay verkauft ↗").small(), u).on_hover_text(u);
                            }
                        });
                    }
                    if !p.evidence.is_empty() {
                        ui.add(egui::Label::new(RichText::new(format!("erkannt aus „{}“", p.evidence)).small().weak()).wrap());
                    }
                });
                match (origin, p.value) {
                    (Origin::Excluded, _) => ui.label(RichText::new("–").weak()),
                    (Origin::Estimated, Some(x)) => ui.label(RichText::new(format!("≈ {}", eur(x))).color(BLUE).size(15.0)),
                    (_, Some(x)) => ui.label(RichText::new(eur(x)).strong().size(15.0)),
                    (_, None) => ui.label(RichText::new("keine Daten").weak()),
                };
                ui.end_row();
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_events();
        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            self.top_bar(ui);
            ui.add_space(2.0);
        });
        if self.tab == Tab::Ads {
            egui::Panel::right("detail").resizable(true).default_size(520.0).min_size(320.0).show(ui, |ui| self.detail(ui));
        }
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Ads => self.ads_tab(ui),
            Tab::Analyze => self.analyze_tab(ui),
            Tab::Settings => self.settings_tab(ui),
            Tab::Log => self.log_tab(ui),
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.worker.tx.send(Cmd::Shutdown);
    }
}

/// Einfaches Programmsymbol: grüner Balken-Chart auf dunklem Grund.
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
            let (mut cr, mut cg, mut cb) = (28u8, 34u8, 44u8);
            let bars = [(12, 22, 40), (26, 36, 28), (40, 50, 16)];
            for (x0, x1, top) in bars {
                if (x0..x1).contains(&cx) && cy >= top && cy < 52 {
                    (cr, cg, cb) = (46, 190, 100);
                }
            }
            rgba[i..i + 4].copy_from_slice(&[cr, cg, cb, 255]);
        }
    }
    egui::IconData { rgba, width: w, height: h }
}

fn main() -> eframe::Result {
    let options = |renderer: eframe::Renderer| eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("PC-Check – Kleinanzeigen").with_inner_size([1360.0, 820.0]).with_min_inner_size([900.0, 560.0]).with_icon(icon()),
        renderer,
        ..Default::default()
    };
    // Standard: wgpu (DirectX 12/Vulkan). Falls die Grafik dafür nicht reicht: OpenGL.
    let prefer_glow = std::env::var("PC_CHECK_RENDERER").map(|v| v == "glow").unwrap_or(false);
    let first = if prefer_glow { eframe::Renderer::Glow } else { eframe::Renderer::Wgpu };
    match eframe::run_native("PC-Check", options(first), Box::new(|cc| Ok(Box::new(App::new(cc))))) {
        Ok(()) => Ok(()),
        Err(e) if !prefer_glow => {
            eprintln!("wgpu nicht verfügbar ({e}), starte mit OpenGL");
            eframe::run_native("PC-Check", options(eframe::Renderer::Glow), Box::new(|cc| Ok(Box::new(App::new(cc)))))
        }
        Err(e) => Err(e),
    }
}
