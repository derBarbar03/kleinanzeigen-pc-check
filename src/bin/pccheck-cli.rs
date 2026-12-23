//! Kommandozeilen-Werkzeug zum Testen: Erkennung auf Text/Korpus, Marktabfragen, ein Durchlauf.
use pc_check::extract::extract;
use std::io::Read;

fn print_extraction(title: &str, desc: &str) {
    let e = extract(title, desc);
    for p in &e.parts {
        println!("    {:<9} {:<55} [{}]  \"{}\"", p.category.short(), p.label, p.key, p.evidence.chars().take(70).collect::<String>());
    }
    let f = &e.flags;
    let mut fl = vec![];
    if f.complete_pc { fl.push("komplett".to_string()); }
    if f.bundle { fl.push("bundle".into()); }
    if f.wanted { fl.push("GESUCH".into()); }
    if f.trade { fl.push("TAUSCH".into()); }
    if f.defect { fl.push(format!("Defekt: {}", f.defect_hint.clone().unwrap_or_default())); }
    if f.integrated { fl.push(format!("integriert: {}", f.integrated_reason.clone().unwrap_or_default())); }
    if f.multi { fl.push("mehrere".into()); }
    if f.igpu { fl.push("iGPU".into()); }
    if !f.absent.is_empty() { fl.push(format!("ohne {:?}", f.absent)); }
    if !f.extras.is_empty() { fl.push(format!("extras {:?}", f.extras)); }
    println!("    -> {}", fl.join(" | "));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("analyze") => {
            let title = args.get(2).cloned().unwrap_or_default();
            let mut desc = String::new();
            std::io::stdin().read_to_string(&mut desc).unwrap();
            print_extraction(&title, &desc);
        }
        Some("corpus") => {
            let raw = std::fs::read_to_string(&args[2]).expect("Datei");
            let ads: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
            let filter = args.get(3).cloned();
            for a in ads {
                let id = a["id"].as_str().unwrap_or("");
                if let Some(f) = &filter { if f != id { continue; } }
                let title = a["title"].as_str().unwrap_or("");
                println!("== {} | {} | {}", id, title, a["price"].as_str().unwrap_or(""));
                print_extraction(title, a["description"].as_str().unwrap_or(""));
            }
        }
        Some("value") => {
            // value <ads.json> <id> [cache.json]
            let raw = std::fs::read_to_string(&args[2]).expect("Datei");
            let ads: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
            let fetcher = std::sync::Arc::new(pc_check::net::Fetcher::new((2.5, 4.5)));
            let ms = pc_check::market::MarketSettings { use_ebay: std::env::var("NO_EBAY").is_err(), ..Default::default() };
            let market = pc_check::market::MarketService::new(fetcher, ms, args.get(4).map(std::path::PathBuf::from));
            let deal = pc_check::valuation::DealSettings::default();
            for a in ads.iter().filter(|a| a["id"].as_str() == Some(args[3].as_str()) || args[3] == "all") {
                let title = a["title"].as_str().unwrap_or("");
                let (price, vb) = pc_check::kleinanzeigen::parse_price(a["price"].as_str().unwrap_or(""));
                let e = extract(title, a["description"].as_str().unwrap_or(""));
                let v = pc_check::valuation::evaluate(&e, price, vb, None, &market, &deal, true);
                println!("== {title} | Preis {:?}", price);
                for p in &v.parts {
                    println!("  {:?} {:<52} {:>8}  {}  [{}]", p.origin, p.label, p.value.map(|x| format!("{x:.0} €")).unwrap_or("–".into()), p.source, p.query.clone().unwrap_or_default());
                    if !p.detail.is_empty() { println!("        {}", p.detail); }
                    if let Some(u) = &p.ka_url { println!("        {u}"); }
                    if let Some(u) = &p.ebay_url { println!("        {u}"); }
                    if let Some(n) = &p.note { println!("        Hinweis: {n}"); }
                }
                println!("  Worst Case {:.0} € · möglich {:.0} € · Differenz {:?} / {:?} · Deal {} · möglicher Deal {}", v.worst, v.possible, v.diff, v.diff_possible, v.is_deal, v.possible_deal);
                for w in &v.warnings { println!("  ! {w}"); }
            }
        }
        Some("once") => {
            // Ein Überwachungsdurchlauf ohne Oberfläche (Datenordner: PC_CHECK_DIR oder Standard)
            let dir = pc_check::store::data_dir();
            let mut s = pc_check::store::Settings::load(&dir);
            if let Some(n) = args.get(2).and_then(|x| x.parse().ok()) { s.max_new_per_cycle = n; }
            if let Some(p) = args.get(3).and_then(|x| x.parse().ok()) { s.pages = p; }
            s.save(&dir);
            let fetcher = std::sync::Arc::new(pc_check::net::Fetcher::new((s.delay_min, s.delay_max)));
            let market = std::sync::Arc::new(pc_check::market::MarketService::new(fetcher.clone(), s.market.clone(), Some(dir.join("market_cache.json.gz"))));
            let w = pc_check::monitor::spawn(s, dir, market, fetcher, std::sync::Arc::new(|| {}));
            let full = args.get(4).map(|x| x == "full").unwrap_or(false);
            w.tx.send(if full { pc_check::monitor::Cmd::FullScan } else { pc_check::monitor::Cmd::CheckNow }).unwrap();
            let mut started = false;
            loop {
                match w.rx.recv() {
                    Ok(pc_check::monitor::Event::Log(l)) => println!("{l}"),
                    Ok(pc_check::monitor::Event::Busy(b)) => { if b { started = true } else if started { break } }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            let _ = w.tx.send(pc_check::monitor::Cmd::Shutdown);
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        Some("url") => {
            // Einen Kleinanzeigen-Link so bewerten wie das Feld in der Oberfläche
            let dir = pc_check::store::data_dir();
            let s = pc_check::store::Settings::load(&dir);
            let fetcher = std::sync::Arc::new(pc_check::net::Fetcher::new((s.delay_min, s.delay_max)));
            let market = std::sync::Arc::new(pc_check::market::MarketService::new(fetcher.clone(), s.market.clone(), Some(dir.join("market_cache.json.gz"))));
            let w = pc_check::monitor::spawn(s.clone(), dir, market, fetcher, std::sync::Arc::new(|| {}));
            w.tx.send(pc_check::monitor::Cmd::AnalyzeUrl(args[2].clone())).unwrap();
            let mut last: Option<pc_check::store::AdRecord> = None;
            loop {
                match w.rx.recv() {
                    Ok(pc_check::monitor::Event::Log(l)) => println!("{l}"),
                    Ok(pc_check::monitor::Event::Ad(a)) => last = Some(*a),
                    Ok(pc_check::monitor::Event::UrlError(e)) => { println!("FEHLER: {e}"); break }
                    Ok(pc_check::monitor::Event::Select(id)) => {
                        if let Some(a) = last.as_ref().filter(|a| a.id == id) {
                            let v = &a.valuation;
                            println!("{} · {} · Preis {:?} · mit Fahrt {:?} · Worst Case {:.0} € · Differenz {:?} · Möglich {:.0} €", a.id, a.location, v.price, v.price_worst, v.worst, v.diff, v.possible);
                            if let Some(t) = a.travel { println!("Fahrt {:.1} km · {:.0} min · Route {} · hin und zurück {:.2} €", t.km, t.minutes, t.routed, s.travel.round_trip_cost(&t)); }
                            for w in &v.warnings { println!("  ! {w}"); }
                            for p in &v.parts {
                                println!("  {:?} {} = {:?} · {} · {}", p.origin, p.label, p.value, p.source, p.note.clone().unwrap_or_default());
                                for l in p.detail.lines() { println!("      {l}"); }
                            }
                        }
                        break;
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            let _ = w.tx.send(pc_check::monitor::Cmd::Shutdown);
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        Some("probe") => {
            // probe "<Teile-Text>" : zeigt je Teil die Kleinanzeigen-Treffer und ob/warum sie zählen
            let e = extract("", &args[2]);
            let fetcher = pc_check::net::Fetcher::new((2.5, 4.0));
            for p in &e.parts {
                let Some(q) = pc_check::market::query_for(p) else { println!("== {}: keine Suchanfrage", p.label); continue };
                let url = pc_check::kleinanzeigen::market_search_url(&q.text);
                println!("== {} -> „{}“ {}", p.label, q.text, url);
                let html = fetcher.get(&url).unwrap_or_default();
                let mut ok = 0;
                for it in pc_check::kleinanzeigen::parse_search_results(&html) {
                    let (price, _) = pc_check::kleinanzeigen::parse_price(&it.price_text);
                    let r = pc_check::market::match_title(&q.matcher, &it.title);
                    if r.is_ok() && price.unwrap_or(0.0) >= 5.0 { ok += 1; }
                    println!("   {} {:>10}  {:<70} {}", if r.is_ok() { "OK" } else { "--" }, it.price_text, it.title.chars().take(70).collect::<String>(), r.err().unwrap_or_default());
                }
                println!("   => {ok} passende Angebote");
            }
        }
        _ => eprintln!("Benutzung: pccheck-cli analyze <titel> < beschreibung | corpus <ads.json> [id]"),
    }
}
