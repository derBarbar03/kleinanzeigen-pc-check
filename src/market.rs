//! Marktpreise aus Kleinanzeigen (aktuelle Angebote) und eBay (verkaufte Artikel, sonst Angebote über die eBay-API),
//! Neupreise als Obergrenze von Geizhals und Amazon.
//!
//! Für jedes Teil wird eine Suchanfrage gebaut. Aus den Treffern zählen nur Titel, die genau dieses Teil
//! beschreiben (gleiche Modellnummer, keine Komplett-PCs/Bundles/Gesuche/Defekte). Wert = robuster Median.

use crate::extract::{board, cpu, extract};
use crate::model::{Category, Extraction, Part, RamKind, StorageKind};
use crate::net::{FetchError, Fetcher};
use crate::ebay_api::EbayApi;
use crate::{amazon, ebay, geizhals, kleinanzeigen};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Matcher {
    Key {
        category: Category,
        key: String,
        vram: Option<u32>,
        /// weitere gleichwertige Schlüssel (z.B. Ryzen 5 3600 für 3600X)
        #[serde(default)]
        alt: Vec<String>,
    },
    Ram { gb: u32, kind: RamKind, sodimm: bool },
    Storage { gb: u32, kind: StorageKind },
    Chipset(String),
    Socket(String),
    Psu { watt: u32 },
    Tokens(Vec<String>),
    Aio(String),
    CaseGeneric,
}

impl Matcher {
    /// Kategorie des gesuchten Teils, soweit eindeutig
    pub fn kategorie(&self) -> Option<Category> {
        match self {
            Matcher::Key { category, .. } => Some(*category),
            Matcher::Ram { .. } => Some(Category::Ram),
            Matcher::Storage { .. } => Some(Category::Storage),
            Matcher::Chipset(_) | Matcher::Socket(_) => Some(Category::Mainboard),
            Matcher::Psu { .. } => Some(Category::Psu),
            Matcher::Aio(_) => Some(Category::Cooler),
            Matcher::CaseGeneric => Some(Category::Case),
            Matcher::Tokens(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Query {
    /// Cache-Schlüssel
    pub key: String,
    /// Suchbegriff
    pub text: String,
    pub matcher: Matcher,
    /// Hinweis für die Anzeige, z.B. "über typisches Modell i5-8500"
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stats {
    pub median: f64,
    pub n: usize,
    pub low: f64,
    pub high: f64,
    /// einige Beispieltreffer (Titel, Preis) – nicht gespeichert, um Platz zu sparen
    #[serde(skip)]
    pub examples: Vec<(String, f64)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Entry {
    pub ka: Option<Stats>,
    pub ebay: Option<Stats>,
    pub ka_seen: usize,
    pub ebay_seen: usize,
    pub ka_error: Option<String>,
    pub ebay_error: Option<String>,
    #[serde(default)]
    pub ka_used: bool,
    #[serde(default)]
    pub ebay_used: bool,
    /// Geizhals: niedrigster Neupreis je passendem Produkt
    #[serde(default)]
    pub gh: Option<Stats>,
    #[serde(default)]
    pub gh_seen: usize,
    #[serde(default)]
    pub gh_error: Option<String>,
    #[serde(default)]
    pub gh_used: bool,
    /// eBay-Werte kamen über die eBay-API: Angebotspreise statt Verkäufe
    #[serde(default)]
    pub ebay_api: bool,
    /// Suchbegriff und Kategorie, für die Seite "Teilepreise"
    #[serde(default)]
    pub suche: String,
    #[serde(default)]
    pub kategorie: Option<Category>,
    /// Amazon.de: Neupreise je passendem Produkt
    #[serde(default)]
    pub amz: Option<Stats>,
    #[serde(default)]
    pub amz_seen: usize,
    #[serde(default)]
    pub amz_error: Option<String>,
    #[serde(default)]
    pub amz_used: bool,
    /// Version der Treffer-Regeln, mit der der Wert ermittelt wurde
    #[serde(default)]
    pub rules: u32,
    pub fetched: i64,
    /// älter als die eingestellte Merkdauer – wird bei Gelegenheit aufgefrischt
    #[serde(skip)]
    pub stale: bool,
    /// Kleinanzeigen verkauft: von PC-Check beobachtete, vermutlich verkaufte Einzelteile (nicht im Cache, kommt frisch dazu)
    #[serde(skip)]
    pub kv: Option<Stats>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PriceBasis {
    /// eBay-Verkaufspreise, sonst Kleinanzeigen-Angebote
    EbayFirst,
    /// Kleinanzeigen-Angebote, sonst eBay
    KleinanzeigenFirst,
    /// Mittelwert, wenn beide vorhanden
    Average,
    /// jeweils der niedrigere Wert (vorsichtig)
    Lower,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MarketSettings {
    pub use_kleinanzeigen: bool,
    pub use_ebay: bool,
    /// Neupreise von Geizhals abfragen
    pub use_geizhals: bool,
    /// Gebrauchtwert höchstens so hoch wie der günstigste Neupreis
    pub new_price_cap: bool,
    pub basis: PriceBasis,
    pub min_samples: usize,
    /// Neupreise auch von Amazon.de
    pub use_amazon: bool,
    /// eBay-API: App-ID (Client ID) eines eigenen Schlüssels von developer.ebay.com
    pub ebay_app_id: String,
    /// Cert-ID (Client Secret), nur im Speicher. Gespeichert wird sie verschlüsselt in `ebay_cert_gespeichert`
    #[serde(skip)]
    pub ebay_cert_id: String,
    pub ebay_cert_gespeichert: String,
    pub cache_days: f64,
    pub max_lookups_per_cycle: usize,
    /// Abschlag in Prozent auf Kleinanzeigen-Preise: Das sind Angebotspreise, verkauft wird oft darunter
    #[serde(default)]
    pub ka_abschlag: f64,
}

impl Default for MarketSettings {
    fn default() -> Self {
        MarketSettings {
            use_kleinanzeigen: true,
            use_ebay: true,
            use_geizhals: true,
            new_price_cap: true,
            basis: PriceBasis::EbayFirst,
            min_samples: 4,
            cache_days: 3.0,
            max_lookups_per_cycle: 120,
            ka_abschlag: 0.0,
            use_amazon: true,
            ebay_app_id: String::new(),
            ebay_cert_id: String::new(),
            ebay_cert_gespeichert: String::new(),
        }
    }
}

// ------------------------------------------------------------------ Suchanfragen

fn cap_text(gb: u32) -> String {
    if gb >= 1000 && gb.is_multiple_of(1000) {
        format!("{}tb", gb / 1000)
    } else if gb >= 1000 {
        format!("{}tb", crate::extract::storage::fmt_tb(gb).replace(',', "."))
    } else {
        format!("{gb}gb")
    }
}

/// Suchanfrage für ein erkanntes Teil. `None`, wenn das Teil zu ungenau beschrieben ist.
pub fn query_for(p: &Part) -> Option<Query> {
    let a = &p.attrs;
    match p.category {
        Category::Cpu => {
            if a.partial {
                let rep = cpu::representative(a)?;
                let text = rep.split(':').nth(1)?.replace("ryzen-", "ryzen ").replace('-', " ");
                return Some(Query {
                    key: rep.clone(),
                    text: text.clone(),
                    matcher: Matcher::Key { category: Category::Cpu, key: rep.clone(), vram: None, alt: vec![] },
                    note: Some(format!("Geschätzt über {}", model_name(&rep))),
                });
            }
            let fam = a.family.as_deref()?;
            let text = match fam {
                "core" => {
                    let suf = if a.mobile { a.suffix.clone().unwrap_or_default() } else { String::new() };
                    format!("i{} {}{}", a.tier?, a.model.as_deref()?, suf)
                }
                "ultra" => format!("ultra {} {}{}", a.tier?, a.model.as_deref()?, a.suffix.clone().unwrap_or_default()),
                "ryzen" => {
                    let s = a.suffix.clone().unwrap_or_default();
                    let keep = if matches!(s.as_str(), "x3d" | "xt" | "g" | "hs" | "hx" | "h" | "u") { s } else { String::new() };
                    format!("ryzen {} {}{}", a.tier?, a.model.as_deref()?, keep)
                }
                _ => p.key.split(':').nth(1)?.replace('-', " "),
            };
            // Ryzen "X" und Basismodell liegen preislich eng beieinander -> gemeinsam werten
            let alt = if fam == "ryzen" && a.suffix.as_deref() == Some("x") { vec![p.key.trim_end_matches('x').to_string()] } else if fam == "ryzen" && a.suffix.as_deref() == Some("") { vec![format!("{}x", p.key)] } else { vec![] };
            Some(Query { key: p.key.clone(), text, matcher: Matcher::Key { category: Category::Cpu, key: p.key.clone(), vram: None, alt }, note: None })
        }
        Category::Gpu => {
            let name = p.key.split(':').nth(1)?.to_string();
            let mut text = name.replace('-', " ");
            if p.key.starts_with("nvidia:a") || p.key.starts_with("nvidia:t") && !p.key.contains("titan") {
                text = format!("nvidia {text}");
            }
            let key = match a.vram {
                Some(v) => format!("{}@{v}gb", p.key),
                None => p.key.clone(),
            };
            Some(Query { key, text, matcher: Matcher::Key { category: Category::Gpu, key: p.key.clone(), vram: a.vram, alt: vec![] }, note: None })
        }
        Category::Ram => {
            let kind = a.ram_kind?;
            let gb = a.gb?;
            let so = if a.sodimm { " so-dimm" } else { "" };
            Some(Query {
                key: format!("ram:{}:{gb}{}", kind.lower(), if a.sodimm { ":so" } else { "" }),
                text: format!("{gb}gb {}{so}", kind.lower()),
                matcher: Matcher::Ram { gb, kind, sodimm: a.sodimm },
                note: if a.ram_kind_inferred { Some(format!("{} aus Plattform", kind.name())) } else { None },
            })
        }
        Category::Storage => {
            let kind = a.storage_kind?;
            let gb = nominal_capacity(a.gb?);
            let t = match kind {
                StorageKind::Nvme => "nvme",
                StorageKind::Ssd => "ssd",
                StorageKind::Hdd => "hdd",
            };
            Some(Query {
                key: format!("storage:{t}:{gb}"),
                text: format!("{} {t}", cap_text(gb)),
                matcher: Matcher::Storage { gb, kind },
                note: if a.guessed { Some("Typ unbekannt".into()) } else { None },
            })
        }
        Category::Mainboard => {
            if let Some(cs) = &a.chipset {
                return Some(Query { key: format!("board:{cs}"), text: format!("{cs} mainboard"), matcher: Matcher::Chipset(cs.clone()), note: None });
            }
            let s = a.socket.as_ref()?;
            socket_query(s, Some("Chipsatz unklar".into()))
        }
        Category::Psu => {
            let w = a.watt?;
            Some(Query { key: format!("psu:{w}"), text: format!("netzteil {w}w"), matcher: Matcher::Psu { watt: w }, note: None })
        }
        Category::Case | Category::Cooler => {
            if p.category == Category::Cooler && a.partial {
                let size = a.model.as_deref()?.trim_start_matches("aio ").to_string();
                let note = Some("Modell unklar".to_string());
                return Some(Query {
                    key: format!("cooler:aio-{size}"),
                    text: format!("aio wasserkühlung {size}"),
                    matcher: Matcher::Aio(size),
                    note,
                });
            }
            if a.partial {
                return None;
            }
            let model = a.model.as_deref()?;
            let tokens: Vec<String> = model
                .replace('!', "")
                .split_whitespace()
                .filter(|w| !matches!(*w, "design" | "rgb" | "a-rgb" | "argb" | "white" | "black" | "weiß"))
                .map(String::from)
                .collect();
            if tokens.len() < 2 {
                return None;
            }
            Some(Query { key: format!("{}:{}", if p.category == Category::Case { "case" } else { "cooler" }, tokens.join("-")), text: tokens.join(" "), matcher: Matcher::Tokens(tokens), note: None })
        }
    }
}

/// Anzeigename aus einem Schlüssel: "intel:i5-8500" -> "i5-8500", "amd:ryzen-5-3600" -> "Ryzen 5 3600"
fn model_name(key: &str) -> String {
    let name = key.split(':').nth(1).unwrap_or(key);
    match name.strip_prefix("ryzen-") {
        Some(rest) => format!("Ryzen {}", rest.replace('-', " ").to_uppercase()),
        None => name.to_string(),
    }
}

/// Formatierte Kapazität (z.B. 932 GB, 465 GB, 1863 GB) auf die Nenngröße der Platte runden.
pub fn nominal_capacity(gb: u32) -> u32 {
    const NOMINAL: &[u32] = &[120, 128, 240, 250, 256, 480, 500, 512, 960, 1000, 2000, 3000, 4000, 6000, 8000, 10000, 12000, 16000, 18000, 20000];
    if NOMINAL.contains(&gb) {
        return gb;
    }
    // Windows zeigt GiB: 1 TB = 931 GB, 500 GB = 465 GB
    let decimal = (gb as f64 * 1.073_741_824).round() as u32;
    *NOMINAL
        .iter()
        .min_by(|a, b| {
            let da = (**a as f64 - decimal as f64).abs() / **a as f64;
            let db = (**b as f64 - decimal as f64).abs() / **b as f64;
            da.partial_cmp(&db).unwrap()
        })
        .unwrap_or(&gb)
}

fn socket_query(s: &str, note: Option<String>) -> Option<Query> {
    let text = match s {
        "am4" | "am5" | "am3" | "fm2" => format!("{s} mainboard"),
        x if x.starts_with("lga") => {
            let num = x.trim_start_matches("lga").trim_end_matches("v2");
            format!("{num} mainboard")
        }
        _ => return None,
    };
    Some(Query { key: format!("socket:{s}"), text, matcher: Matcher::Socket(s.to_string()), note })
}

/// Schätz-Anfragen für Teile, die ein Komplett-PC haben muss, die aber nicht genannt sind.
pub fn estimate_queries(e: &Extraction, include_psu_case: bool) -> Vec<(Category, String, Query)> {
    let mut out = Vec::new();
    if !e.flags.complete_pc || e.flags.integrated {
        return out;
    }
    let has = |c| e.has(c) || e.flags.absent.contains(&c);
    if !has(Category::Mainboard) {
        if let Some(sock) = e.first(Category::Cpu).and_then(|c| cpu::socket_for(&c.attrs)) {
            if let Some(q) = socket_query(sock, Some("Nicht genannt".into())) {
                out.push((Category::Mainboard, format!("Mainboard {}", sock.to_uppercase()), q));
            }
        }
    }
    if include_psu_case && !has(Category::Psu) {
        let w = psu_watt_for(e);
        out.push((
            Category::Psu,
            format!("Netzteil {w} W"),
            Query { key: format!("psu:{w}"), text: format!("netzteil {w}w"), matcher: Matcher::Psu { watt: w }, note: Some("Nicht genannt".into()) },
        ));
    }
    if include_psu_case && !has(Category::Case) {
        out.push((
            Category::Case,
            "Gehäuse".into(),
            Query { key: "case:generic".into(), text: "pc gehäuse".into(), matcher: Matcher::CaseGeneric, note: Some("Nicht genannt".into()) },
        ));
    }
    out
}

fn psu_watt_for(e: &Extraction) -> u32 {
    let Some(g) = e.first(Category::Gpu) else { return 400 };
    let digits: String = g.key.chars().filter(|c| c.is_ascii_digit()).collect();
    let n: u32 = digits.parse().unwrap_or(0);
    // NVIDIA: Zehnerstelle (3070 -> 7), AMD: Hunderterstelle (6700 -> 7)
    let tier = if g.key.starts_with("amd:rx-") {
        if n >= 1000 { (n / 100) % 10 } else { 5 }
    } else {
        (n / 10) % 10
    };
    match tier {
        0..=5 => 450,
        6 => 550,
        7 => 650,
        8 => 750,
        _ => 850,
    }
}

// ------------------------------------------------------------------ Titelprüfung

static PART_CPU: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"prozessor|\bcpu\b|\btray\b|\bboxed\b").unwrap());
static PART_GPU: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"grafikkarte|\bgpu\b|graphics card").unwrap());
static PART_RAM: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"arbeitsspeicher|\bram\b|dimm|riegel|\bkit\b").unwrap());
static PART_STORAGE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\bssd\b|\bhdd\b|festplatte|nvme|m\.2").unwrap());
static PART_BOARD: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"mainboard|motherboard").unwrap());
static SERVER_RAM: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\becc\b|rdimm|lrdimm|registered|\bserver\b|\breg\b").unwrap());
static BAD_TITLE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"defekt|bastler|kaputt|suche|tausch|ankauf|für teile|ohne funktion|nur karton|ovp leer|nur ovp|leerkarton|backplate|halterung|kühler für|wasserblock|waterblock|lüfter für|nur lüfter|ersatzlüfter|kabel|adapter|riser|bracket|attrappe|dummy|gesucht|reserviert|notebook|laptop").unwrap()
});

/// Beschreibt der Titel genau dieses Teil?
pub fn title_matches(m: &Matcher, title: &str) -> bool {
    match_title(m, title).is_ok()
}

/// Wie `title_matches`, aber mit Begründung bei Ablehnung (für die Fehlersuche und die Anzeige).
pub fn match_title(m: &Matcher, title: &str) -> Result<(), String> {
    let tl = title.to_lowercase();
    if let Some(b) = BAD_TITLE.find(&tl) {
        return Err(format!("Ausschlusswort „{}“", b.as_str()));
    }
    let e = extract(title, "");
    let f = &e.flags;
    if f.wanted || f.trade || f.defect || f.multi || f.integrated {
        return Err("Gesuch/Tausch/Defekt/mehrere/Komplettgerät".into());
    }
    let main: Vec<&Part> = e.parts.iter().filter(|p| matches!(p.category, Category::Cpu | Category::Gpu | Category::Ram | Category::Mainboard) && !p.attrs.guessed).collect();
    // "PC" im Titel heißt nicht immer Komplett-PC: "Ryzen 7 5700G Prozessor … PC Gaming", "32GB DDR4 – Gaming PC Arbeitsspeicher".
    // Steht das Teil samt Teile-Wort vor dem PC-Wort, ist es ein Einzelteil-Angebot.
    let part_word = match m {
        Matcher::Key { category: Category::Cpu, .. } => PART_CPU.is_match(&tl),
        Matcher::Key { category: Category::Gpu, .. } => PART_GPU.is_match(&tl),
        Matcher::Ram { .. } => PART_RAM.is_match(&tl),
        Matcher::Storage { .. } => PART_STORAGE.is_match(&tl),
        Matcher::Chipset(_) | Matcher::Socket(_) => PART_BOARD.is_match(&tl),
        Matcher::Psu { .. } => tl.contains("netzteil"),
        _ => false,
    };
    let norm = crate::text::normalize(title);
    let part_first = match (main.first().map(|p| p.pos).or_else(|| e.parts.first().map(|p| p.pos)), crate::extract::misc::pc_word_pos(&norm)) {
        (Some(pp), Some(pw)) => pp < pw,
        _ => false,
    };
    let pc_like = f.pc_title && !matches!(m, Matcher::CaseGeneric | Matcher::Tokens(_)) && !(part_word && part_first);
    if pc_like {
        return Err("Komplett-PC".into());
    }
    let names = || main.iter().map(|p| p.key.clone()).collect::<Vec<_>>().join(", ");
    let ok = |cond: bool, why: &str| if cond { Ok(()) } else { Err(why.to_string()) };
    match m {
        Matcher::Key { category, key, vram, alt } => {
            if main.is_empty() {
                return Err("kein Modell im Titel erkannt".into());
            }
            if main.len() > 1 {
                return Err(format!("mehrere Teile im Titel ({})", names()));
            }
            if main[0].category != *category || (&main[0].key != key && !alt.contains(&main[0].key)) {
                return Err(format!("anderes Modell ({})", main[0].key));
            }
            match (vram, main[0].attrs.vram) {
                (Some(want), Some(got)) if *want != got => Err(format!("andere Speichergröße ({got} GB)")),
                _ => Ok(()),
            }
        }
        Matcher::Ram { gb, kind, sodimm } => {
            if main.len() != 1 || main[0].category != Category::Ram {
                return Err(if main.is_empty() { "keine RAM-Angabe erkannt".into() } else { format!("andere/mehrere Teile ({})", names()) });
            }
            let r = &main[0].attrs;
            ok(!SERVER_RAM.is_match(&tl), "Server-RAM (ECC/Registered)")?;
            ok(r.gb == Some(*gb), "andere Größe")?;
            ok(r.ram_kind.map(|k| k == *kind).unwrap_or(false), "anderer oder fehlender DDR-Typ")?;
            ok(r.sodimm == *sodimm, if *sodimm { "kein SO-DIMM" } else { "SO-DIMM (Notebook)" })
        }
        Matcher::Storage { gb, kind } => {
            ok(main.is_empty(), "weitere Teile im Titel")?;
            ok(!tl.contains("extern") && !tl.contains("usb"), "externe Platte/USB")?;
            let st: Vec<&Part> = e.all(Category::Storage).collect();
            ok(st.len() == 1, if st.is_empty() { "keine Speicherangabe erkannt" } else { "mehrere Laufwerke" })?;
            ok(!st[0].attrs.guessed, "Typ (SSD/HDD/NVMe) nicht erkennbar")?;
            let g = st[0].attrs.gb.unwrap_or(0) as f64;
            ok((g - *gb as f64).abs() / (*gb as f64) <= 0.1, "andere Kapazität")?;
            ok(st[0].attrs.storage_kind == Some(*kind), "anderer Typ (SSD/NVMe/HDD)")
        }
        Matcher::Chipset(cs) => {
            ok(main.len() == 1 && main[0].category == Category::Mainboard, if main.is_empty() { "kein Chipsatz erkannt" } else { "Bundle oder anderes Teil" })?;
            ok(main[0].attrs.chipset.as_deref() == Some(cs.as_str()), "anderer Chipsatz")
        }
        Matcher::Socket(sock) => {
            ok(main.len() == 1 && main[0].category == Category::Mainboard, "kein einzelnes Mainboard")?;
            let b = &main[0].attrs;
            ok(b.socket.as_deref() == Some(sock.as_str()) || b.chipset.as_deref().and_then(board::socket_of_chipset) == Some(sock.as_str()), "anderer Sockel")
        }
        Matcher::Psu { watt } => {
            ok(main.is_empty(), "weitere Teile im Titel")?;
            match e.first(Category::Psu) {
                None => Err("keine Wattangabe mit Netzteil-Bezug".into()),
                Some(p) => ok(p.attrs.watt == Some(*watt), "andere Leistung"),
            }
        }
        Matcher::Tokens(tokens) => {
            ok(main.is_empty() && !f.pc_title, "weitere Teile im Titel")?;
            let compact = tl.replace([' ', '-', '!'], "");
            ok(tokens.iter().all(|t| tl.contains(t.as_str()) || compact.contains(&t.replace('-', ""))), "Modellname nicht vollständig im Titel")
        }
        Matcher::Aio(size) => {
            ok(main.is_empty() && !f.pc_title, "weitere Teile im Titel")?;
            ok(tl.contains(size.as_str()) && ["aio", "wasserkühlung", "liquid", "wakü", "all in one", "all-in-one"].iter().any(|w| tl.contains(w)), "keine AIO dieser Größe")
        }
        Matcher::CaseGeneric => {
            ok(main.is_empty() && e.first(Category::Psu).is_none(), "weitere Teile im Titel")?;
            ok(tl.contains("gehäuse") || tl.contains("case") || tl.contains("tower"), "kein Gehäuse")?;
            ok(
                !["lüfter", "festplatte", "mainboard", "netzteil", "board", "cpu", "ram", "ssd", "kit", "halter", "pc mit", "inkl", "mit "].iter().any(|w| tl.contains(w)),
                "Zubehör oder Bundle",
            )
        }
    }
}

pub fn robust_stats(mut prices: Vec<(String, f64)>) -> Option<Stats> {
    if prices.is_empty() {
        return None;
    }
    prices.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    let vals: Vec<f64> = prices.iter().map(|p| p.1).collect();
    let q = |f: f64| -> f64 {
        let idx = f * (vals.len() - 1) as f64;
        let (lo, hi) = (idx.floor() as usize, idx.ceil() as usize);
        vals[lo] + (vals[hi] - vals[lo]) * (idx - lo as f64)
    };
    let kept: Vec<(String, f64)> = if vals.len() >= 5 {
        let (q1, q3) = (q(0.25), q(0.75));
        let iqr = q3 - q1;
        let (lo, hi) = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
        prices.into_iter().filter(|p| p.1 >= lo && p.1 <= hi).collect()
    } else {
        prices
    };
    let v: Vec<f64> = kept.iter().map(|p| p.1).collect();
    let n = v.len();
    let median = if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 };
    let step = (n / 6).max(1);
    let examples = kept.iter().step_by(step).take(6).cloned().collect();
    Some(Stats { median: median.round(), n, low: v[0], high: v[n - 1], examples })
}

// ------------------------------------------------------------------ Dienst mit Cache

/// Bei Änderungen an Suchanfragen/Titelprüfung erhöhen: ältere Werte werden dann im Hintergrund neu ermittelt.
pub const MATCH_RULES: u32 = 3;

pub enum Lookup {
    Found(Box<Entry>),
    /// noch nicht abgefragt (Abfrage-Budget dieser Runde erschöpft oder offline)
    Pending,
}

pub struct MarketService {
    pub fetcher: Arc<Fetcher>,
    pub settings: Mutex<MarketSettings>,
    cache: Mutex<HashMap<String, Entry>>,
    path: Option<PathBuf>,
    used: AtomicUsize,
    /// Vorrang: Abfragen ohne Rundenbudget (für eine einzelne, gerade angesehene Anzeige)
    priority: std::sync::atomic::AtomicBool,
    /// ungespeicherte Änderungen (gespeichert wird gesammelt, nicht nach jeder Abfrage)
    dirty: std::sync::atomic::AtomicBool,
    /// gesetzt, wenn eine Quelle uns blockiert – dann pausiert die Quelle bis zum nächsten Start
    pub ka_blocked: Mutex<bool>,
    pub ebay_blocked: Mutex<bool>,
    pub gh_blocked: Mutex<bool>,
    /// Amazon prüft nur ab und zu: nach einer Prüfung 30 Minuten Pause statt bis zum nächsten Start
    pub amz_blocked: Mutex<Option<std::time::Instant>>,
    /// eBay-API mit angemeldetem Zugang, neu gebaut, wenn sich der Schlüssel ändert
    ebay_api: Mutex<Option<Arc<EbayApi>>>,
    /// beobachtete Verkäufe je Suchbegriff: Titel und Preis, das letzte halbe Jahr
    verkauft: Mutex<HashMap<String, Vec<(String, f64)>>>,
}

/// Ab so vielen beobachteten Verkäufen gilt deren Median statt der Angebotspreise von Kleinanzeigen
pub const MIN_VERKAEUFE: usize = 3;

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

impl MarketService {
    pub fn new(fetcher: Arc<Fetcher>, settings: MarketSettings, path: Option<PathBuf>) -> MarketService {
        // gzip-komprimiert; ältere Versionen speicherten unkomprimiert als .json
        let cache = path
            .as_ref()
            .and_then(|p| {
                crate::store::load_gz::<HashMap<String, Entry>>(p).or_else(|| {
                    std::fs::read_to_string(p.with_extension("")).ok().and_then(|s| serde_json::from_str(&s).ok())
                })
            })
            .unwrap_or_default();
        MarketService {
            fetcher,
            settings: Mutex::new(settings),
            cache: Mutex::new(cache),
            path,
            used: AtomicUsize::new(0),
            dirty: std::sync::atomic::AtomicBool::new(false),
            priority: std::sync::atomic::AtomicBool::new(false),
            ka_blocked: Mutex::new(false),
            ebay_blocked: Mutex::new(false),
            gh_blocked: Mutex::new(false),
            amz_blocked: Mutex::new(None),
            ebay_api: Mutex::new(None),
            verkauft: Mutex::new(HashMap::new()),
        }
    }

    /// Beobachtete Verkäufe übernehmen, nur das letzte halbe Jahr
    pub fn verkaeufe_setzen(&self, v: &[crate::store::Verkauf]) {
        let grenze = now() - 182 * 86_400;
        let mut m: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        for x in v.iter().filter(|x| x.datum > grenze) {
            m.entry(x.suche.clone()).or_default().push((x.titel.clone(), x.preis));
        }
        *self.verkauft.lock().unwrap() = m;
    }

    /// Median der beobachteten Verkäufe zum Suchbegriff, ab `MIN_VERKAEUFE`
    pub fn verkauft(&self, suche: &str) -> Option<Stats> {
        let v = self.verkauft.lock().unwrap().get(suche).cloned()?;
        robust_stats(v).filter(|s| s.n >= MIN_VERKAEUFE)
    }

    /// eBay-API zum eingestellten Schlüssel, `None` ohne Schlüssel
    fn ebay_api(&self, s: &MarketSettings) -> Option<Arc<EbayApi>> {
        let mut api = self.ebay_api.lock().unwrap();
        if !api.as_ref().is_some_and(|a| a.gleich(&s.ebay_app_id, &s.ebay_cert_id)) {
            *api = EbayApi::new(&s.ebay_app_id, &s.ebay_cert_id).map(Arc::new);
        }
        api.clone()
    }

    pub fn set_priority(&self, on: bool) {
        self.priority.store(on, Ordering::SeqCst);
    }

    /// Wie viele Abfragen in dieser Runde noch möglich sind.
    pub fn budget_left(&self) -> usize {
        let max = self.settings.lock().unwrap().max_lookups_per_cycle;
        max.saturating_sub(self.used.load(Ordering::SeqCst))
    }

    /// Einträge verwerfen, damit sie neu abgefragt werden.
    pub fn invalidate(&self, keys: &[String]) {
        let mut c = self.cache.lock().unwrap();
        for k in keys {
            if let Some(e) = c.get_mut(k) {
                e.fetched = 0;
            }
        }
    }

    /// Speichert den Cache, falls sich etwas geändert hat.
    pub fn flush(&self) {
        if self.dirty.swap(false, Ordering::SeqCst) {
            self.save();
        }
    }

    pub fn reset_budget(&self) {
        self.used.store(0, Ordering::SeqCst);
    }

    pub fn clear_cache(&self) {
        self.cache.lock().unwrap().clear();
        self.save();
    }

    /// Eintrag direkt in den Cache legen (für Tests).
    pub fn insert_cached(&self, key: &str, entry: Entry) {
        self.cache.lock().unwrap().insert(key.to_string(), entry);
    }

    /// Alle Einträge des Preis-Caches mit Schlüssel, für die Seite "Teilepreise"
    pub fn eintraege(&self) -> Vec<(String, Entry)> {
        self.cache.lock().unwrap().iter().map(|(k, e)| (k.clone(), e.clone())).collect()
    }

    pub fn cache_len(&self) -> usize {
        self.cache.lock().unwrap().len()
    }

    pub fn save(&self) {
        if let Some(p) = &self.path {
            crate::store::save_gz(p, &*self.cache.lock().unwrap());
            let legacy = p.with_extension("");
            if legacy.exists() && legacy != *p {
                let _ = std::fs::remove_file(legacy);
            }
        }
    }

    pub fn file_size(&self) -> u64 {
        self.path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0)
    }

    /// Eintrag aus dem Cache; `stale` gesetzt, wenn er älter als die Merkdauer ist.
    pub fn cached(&self, q: &Query) -> Option<Entry> {
        let s = self.settings.lock().unwrap().clone();
        let c = self.cache.lock().unwrap();
        let mut e = c.get(&q.key)?.clone();
        // Leere Ergebnisse und Einträge mit Abruffehlern (z.B. eBay-Sperre) nur einen Tag merken
        let short = (e.ka.is_none() && e.ebay.is_none()) || e.ka_error.is_some() || e.ebay_error.is_some() || e.gh_error.is_some() || e.amz_error.is_some();
        let ttl = if short { s.cache_days.min(1.0) } else { s.cache_days };
        e.stale = (now() - e.fetched) as f64 > ttl * 86400.0 || e.rules < MATCH_RULES;
        Some(e)
    }

    /// Wert aus dem Cache oder (wenn erlaubt und Budget übrig) frisch abfragen.
    /// Veraltete Werte werden weiter benutzt, bis eine Abfrage sie ersetzt – beim Start muss also nichts neu laufen.
    pub fn lookup(&self, q: &Query, allow_fetch: bool) -> Lookup {
        let cached = self.cached(q);
        if let Some(e) = &cached {
            if !e.stale {
                return Lookup::Found(Box::new(e.clone()));
            }
        }
        let s = self.settings.lock().unwrap().clone();
        let priority = self.priority.load(Ordering::SeqCst);
        if !allow_fetch || (!priority && self.used.fetch_add(1, Ordering::SeqCst) >= s.max_lookups_per_cycle) {
            return match cached {
                Some(e) => Lookup::Found(Box::new(e)),
                None => Lookup::Pending,
            };
        }
        let mut entry = Entry { fetched: now(), ..Default::default() };
        entry.ka_used = s.use_kleinanzeigen;
        entry.ebay_used = s.use_ebay;
        entry.gh_used = s.use_geizhals;
        entry.amz_used = s.use_amazon;
        entry.rules = MATCH_RULES;
        entry.suche = q.text.clone();
        entry.kategorie = q.matcher.kategorie();
        if s.use_kleinanzeigen && *self.ka_blocked.lock().unwrap() {
            entry.ka_error = Some("gesperrt".into());
        }
        if s.use_ebay && *self.ebay_blocked.lock().unwrap() {
            entry.ebay_error = Some("gesperrt".into());
        }
        // Neupreise: Zubehör wie Kühler oder Halterungen zum Modell zählt nicht
        let neu_passt = |t: &str| title_matches(&q.matcher, t) && crate::extract::misc::nur_zubehoer(&t.to_lowercase()).is_none();
        if s.use_kleinanzeigen && !*self.ka_blocked.lock().unwrap() {
            match self.fetcher.get(&kleinanzeigen::market_search_url(&q.text)) {
                Ok(html) => {
                    let mut items = kleinanzeigen::parse_search_results(&html);
                    let matching = |items: &[kleinanzeigen::AdSummary]| -> Vec<(String, f64)> {
                        items
                            .iter()
                            .filter_map(|it| {
                                let (p, _) = kleinanzeigen::parse_price(&it.price_text);
                                p.filter(|p| *p >= 5.0 && title_matches(&q.matcher, &it.title)).map(|p| (it.title.clone(), p))
                            })
                            .collect()
                    };
                    // Wenige passende Treffer auf Seite 1, aber es gibt mehr? Dann Seite 2 dazunehmen.
                    if matching(&items).len() < 8 && items.len() >= 25 {
                        if let Ok(h2) = self.fetcher.get(&kleinanzeigen::market_search_url_page(&q.text, 2)) {
                            for it in kleinanzeigen::parse_search_results(&h2) {
                                if !items.iter().any(|x| x.id == it.id) {
                                    items.push(it);
                                }
                            }
                        }
                    }
                    entry.ka_seen = items.len();
                    entry.ka = robust_stats(matching(&items)).filter(|st| st.n >= s.min_samples);
                }
                Err(e) => {
                    if matches!(e, FetchError::Blocked(_)) {
                        *self.ka_blocked.lock().unwrap() = true;
                    }
                    entry.ka_error = Some(e.to_string());
                }
            }
        }
        if s.use_ebay && !*self.ebay_blocked.lock().unwrap() {
            match self.fetcher.get(&ebay::sold_url(&q.text)) {
                Ok(html) => {
                    let items = ebay::parse_sold(&html);
                    entry.ebay_seen = items.len();
                    let prices: Vec<(String, f64)> = items
                        .into_iter()
                        .filter(|it| it.price >= 5.0 && title_matches(&q.matcher, &it.title))
                        .map(|it| (it.title, it.price))
                        .collect();
                    entry.ebay = robust_stats(prices).filter(|st| st.n >= s.min_samples);
                }
                Err(e) => {
                    if matches!(e, FetchError::Blocked(_)) {
                        *self.ebay_blocked.lock().unwrap() = true;
                    }
                    entry.ebay_error = Some(e.to_string());
                }
            }
        }
        // Sperrt eBay die Seite mit verkauften Artikeln, springt die offizielle API ein, wenn ein Schlüssel eingetragen ist
        if s.use_ebay && *self.ebay_blocked.lock().unwrap() {
            if let Some(api) = self.ebay_api(&s) {
                match api.search(&self.fetcher, &q.text) {
                    Ok(items) => {
                        entry.ebay_seen = items.len();
                        let prices: Vec<(String, f64)> = items.into_iter().filter(|(t, p)| *p >= 5.0 && title_matches(&q.matcher, t)).collect();
                        entry.ebay = robust_stats(prices).filter(|st| st.n >= s.min_samples);
                        entry.ebay_api = true;
                        entry.ebay_error = None;
                    }
                    Err(e) => entry.ebay_error = Some(format!("API: {e}")),
                }
            }
        }
        if s.use_geizhals {
            if *self.gh_blocked.lock().unwrap() {
                entry.gh_error = Some("gesperrt".into());
            } else {
                match self.fetcher.get(&geizhals::search_url(&q.text)) {
                    Ok(html) => {
                        let items = geizhals::parse_results(&html);
                        entry.gh_seen = items.len();
                        let prices: Vec<(String, f64)> = items.into_iter().filter(|(t, p)| *p >= 5.0 && neu_passt(t)).collect();
                        // Neupreise schwanken wenig: schon ein passendes Produkt reicht
                        entry.gh = robust_stats(prices);
                    }
                    Err(e) => {
                        if matches!(e, FetchError::Blocked(_)) {
                            *self.gh_blocked.lock().unwrap() = true;
                        }
                        entry.gh_error = Some(e.to_string());
                    }
                }
            }
        }
        if s.use_amazon {
            let pause = self.amz_blocked.lock().unwrap().is_some_and(|bis| std::time::Instant::now() < bis);
            if pause {
                entry.amz_error = Some("gesperrt".into());
            } else {
                match self.fetcher.get_with(&amazon::search_url(&q.text), &[amazon::WAEHRUNG]) {
                    Ok(html) => {
                        let items = amazon::parse_results(&html);
                        entry.amz_seen = items.len();
                        entry.amz = robust_stats(items.into_iter().filter(|(t, p)| *p >= 5.0 && neu_passt(t)).collect());
                    }
                    Err(e) => {
                        if matches!(e, FetchError::Blocked(_)) {
                            *self.amz_blocked.lock().unwrap() = Some(std::time::Instant::now() + std::time::Duration::from_secs(30 * 60));
                        }
                        entry.amz_error = Some(e.to_string());
                    }
                }
            }
        }
        // Netzwerkfehler nicht als "keine Daten" speichern; dann lieber den alten Wert behalten
        let failed = (entry.ka_error.is_some() || !s.use_kleinanzeigen)
            && (entry.ebay_error.is_some() || !s.use_ebay)
            && (entry.gh_error.is_some() || !s.use_geizhals)
            && (entry.amz_error.is_some() || !s.use_amazon);
        if failed {
            if let Some(old) = cached {
                return Lookup::Found(Box::new(old));
            }
        } else {
            self.cache.lock().unwrap().insert(q.key.clone(), entry.clone());
            self.dirty.store(true, Ordering::SeqCst);
        }
        Lookup::Found(Box::new(entry))
    }
}

/// Gebrauchtwert gemäß Preisbasis, auf Wunsch begrenzt auf den günstigsten Neupreis von Geizhals.
/// Ohne Gebrauchtpreise gibt es keinen Wert: Ein Neupreis allein sagt nichts über den Gebrauchtwert.
pub fn value(entry: &Entry, settings: &MarketSettings) -> Option<(f64, String)> {
    let (v, src) = choose_mit_abschlag(entry, settings.basis, settings.ka_abschlag)?;
    // Günstigster Neupreis von Geizhals oder Amazon als Obergrenze
    let neu = [entry.gh.as_ref(), entry.amz.as_ref()].into_iter().flatten().map(|s| s.low).min_by(f64::total_cmp);
    match neu {
        Some(n) if settings.new_price_cap && n < v => Some((n.round(), "Neupreis".into())),
        _ => Some((v, src)),
    }
}

/// Wert gemäß Preisbasis aus einem Cache-Eintrag.
pub fn choose(entry: &Entry, basis: PriceBasis) -> Option<(f64, String)> {
    choose_mit_abschlag(entry, basis, 0.0)
}

/// Wie `choose`, Angebotspreise (Kleinanzeigen, eBay über die API) um `abschlag` Prozent abgewertet.
/// eBay-Verkaufspreise bleiben, wie sie sind.
pub fn choose_mit_abschlag(entry: &Entry, basis: PriceBasis, abschlag: f64) -> Option<(f64, String)> {
    let angebot = |median: f64, name: &str| {
        if abschlag > 0.0 {
            ((median * (1.0 - abschlag / 100.0)).round(), format!("{name} -{abschlag:.0} %"))
        } else {
            (median, name.to_string())
        }
    };
    // Beobachtete Verkäufe schlagen Angebotspreise
    let ka = match &entry.kv {
        Some(kv) => Some((kv.median, "Kleinanzeigen verkauft".to_string())),
        None => entry.ka.as_ref().map(|s| angebot(s.median, "Kleinanzeigen")),
    };
    let eb = entry.ebay.as_ref().map(|s| if entry.ebay_api { angebot(s.median, "eBay-Angebote") } else { (s.median, "eBay".to_string()) });
    match (ka, eb, basis) {
        (None, None, _) => None,
        (Some(k), None, _) => Some(k),
        (None, Some(e), _) => Some(e),
        (Some(_), Some(e), PriceBasis::EbayFirst) => Some(e),
        (Some(k), Some(_), PriceBasis::KleinanzeigenFirst) => Some(k),
        (Some(k), Some(e), PriceBasis::Average) => Some((((k.0 + e.0) / 2.0).round(), "Mittelwert".into())),
        (Some(k), Some(e), PriceBasis::Lower) => Some(if k.0 <= e.0 { k } else { e }),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn abschlag_auf_kleinanzeigen() {
        let e = Entry { ka: Some(Stats { median: 200.0, n: 10, low: 150.0, high: 250.0, examples: vec![] }), ..Default::default() };
        let mut s = MarketSettings { new_price_cap: false, ..MarketSettings::default() };
        assert_eq!(value(&e, &s), Some((200.0, "Kleinanzeigen".into())));
        s.ka_abschlag = 10.0;
        assert_eq!(value(&e, &s), Some((180.0, "Kleinanzeigen -10 %".into())));
        // eBay-Verkaufspreise bleiben, wie sie sind
        let eb = Entry { ebay: Some(Stats { median: 190.0, n: 8, low: 170.0, high: 210.0, examples: vec![] }), ..e };
        assert_eq!(value(&eb, &s), Some((190.0, "eBay".into())));
        // eBay über die API: Angebotspreise, also auch mit Abschlag
        let api = Entry { ebay_api: true, ..eb.clone() };
        assert_eq!(value(&api, &s), Some((171.0, "eBay-Angebote -10 %".into())));
        // Neupreis von Amazon als Obergrenze
        let s2 = MarketSettings { new_price_cap: true, ..MarketSettings::default() };
        let amz = Entry { amz: Some(Stats { median: 179.0, n: 3, low: 165.0, high: 199.0, examples: vec![] }), ..eb };
        assert_eq!(value(&amz, &s2), Some((165.0, "Neupreis".into())));
        // Beobachtete Verkäufe gehen vor Kleinanzeigen-Angeboten, ohne Abschlag
        let kv = Entry { ka: Some(Stats { median: 200.0, n: 10, low: 150.0, high: 250.0, examples: vec![] }), kv: Some(Stats { median: 160.0, n: 4, low: 140.0, high: 175.0, examples: vec![] }), ..Default::default() };
        assert_eq!(value(&kv, &s), Some((160.0, "Kleinanzeigen verkauft".into())));
    }

    use super::*;

    #[test]
    fn queries() {
        let e = extract("PC", "Ryzen 5 5600X, RTX 3060 12GB, 16GB DDR4, 1TB NVMe, B550, 650W Netzteil");
        let q: Vec<String> = e.parts.iter().filter_map(query_for).map(|q| q.text).collect();
        assert!(q.contains(&"ryzen 5 5600".to_string()));
        assert!(q.contains(&"rtx 3060".to_string()));
        assert!(q.contains(&"16gb ddr4".to_string()));
        assert!(q.contains(&"1tb nvme".to_string()));
        assert!(q.contains(&"b550 mainboard".to_string()));
        assert!(q.contains(&"netzteil 650w".to_string()));
        let p = extract("PC", "Intel Core i5 der 8. Generation").parts;
        let q = query_for(&p[0]).unwrap();
        assert_eq!(q.key, "intel:i5-8500");
    }

    #[test]
    fn matching() {
        let gpu = Matcher::Key { category: Category::Gpu, key: "nvidia:rtx-3070".into(), vram: None, alt: vec![] };
        assert!(title_matches(&gpu, "MSI RTX 3070 Gaming X Trio 8GB"));
        assert!(!title_matches(&gpu, "MSI RTX 3070 Ti Suprim"));
        assert!(!title_matches(&gpu, "Gaming PC Ryzen 5 RTX 3070"));
        assert!(!title_matches(&gpu, "Suche RTX 3070"));
        assert!(!title_matches(&gpu, "RTX 3070 defekt"));
        assert!(!title_matches(&gpu, "Backplate für RTX 3070"));
        let g12 = Matcher::Key { category: Category::Gpu, key: "nvidia:rtx-3060".into(), vram: Some(12), alt: vec![] };
        assert!(title_matches(&g12, "Gigabyte RTX 3060 12GB Eagle"));
        assert!(!title_matches(&g12, "RTX 3060 8GB"));
        let cpu = Matcher::Key { category: Category::Cpu, key: "intel:i5-12600k".into(), vram: None, alt: vec![] };
        assert!(title_matches(&cpu, "Intel Core i5-12600KF"));
        assert!(!title_matches(&cpu, "i5 12600K + Z690 Bundle"));
        let ram = Matcher::Ram { gb: 16, kind: RamKind::Ddr4, sodimm: false };
        assert!(title_matches(&ram, "Corsair Vengeance 16GB DDR4 3200 (2x8GB)"));
        assert!(!title_matches(&ram, "16GB DDR4 SO-DIMM Notebook"));
        assert!(!title_matches(&ram, "32GB DDR4"));
        let st = Matcher::Storage { gb: 1000, kind: StorageKind::Nvme };
        assert!(title_matches(&st, "Samsung 970 Evo Plus 1TB M.2 NVMe"));
        assert!(!title_matches(&st, "Samsung 870 Evo 1TB SATA SSD"));
        let cs = Matcher::Chipset("b550".into());
        assert!(title_matches(&cs, "MSI B550-A Pro Mainboard AM4"));
        assert!(!title_matches(&cs, "B550 + Ryzen 5 5600X Bundle"));
        let psu = Matcher::Psu { watt: 650 };
        assert!(title_matches(&psu, "be quiet! Pure Power 11 650W Netzteil"));
        assert!(!title_matches(&psu, "Netzteil 750W"));
        let sock = Matcher::Socket("am4".into());
        assert!(title_matches(&sock, "Asus Prime B450M-A Mainboard"));
    }

    #[test]
    fn corpus_false_negatives() {
        let ram = Matcher::Ram { gb: 32, kind: RamKind::Ddr4, sodimm: false };
        assert!(title_matches(&ram, "G.Skill Ripjaws V DDR4 3200 MHz 32GB (4 x 8 GB) CL16-18-18-38"));
        assert!(title_matches(&ram, "32GB DDR4 RAM 3200 MHz (2x16GB) – Gaming PC Arbeitsspeicher"));
        assert!(!title_matches(&ram, "1x 32GB DDR4 ECC RAM von Samsung (2400T)"));
        assert!(!title_matches(&ram, "32GB DDR4 RAM 3200 MHz – Gaming PC Ryzen 5 3600"));
        let cpu = Matcher::Key { category: Category::Cpu, key: "amd:ryzen-7-5700g".into(), vram: None, alt: vec![] };
        assert!(title_matches(&cpu, "AMD Ryzen 7 5700G Prozessor CPU AM4 PC Gaming Cezanne Family Vega"));
        assert!(!title_matches(&cpu, "Gaming PC AMD Ryzen 7 5700G Prozessor"));
        assert_eq!(nominal_capacity(932), 1000);
        assert_eq!(nominal_capacity(465), 500);
        assert_eq!(nominal_capacity(1863), 2000);
        assert_eq!(nominal_capacity(238), 256);
        assert_eq!(nominal_capacity(512), 512);
        let e = extract("PC", "Speicher: 932 GB");
        assert_eq!(query_for(e.first(Category::Storage).unwrap()).unwrap().text, "1tb ssd");
    }

    #[test]
    fn stats() {
        let v: Vec<(String, f64)> = [100.0, 110.0, 120.0, 130.0, 140.0, 900.0].iter().map(|p| (String::new(), *p)).collect();
        let s = robust_stats(v).unwrap();
        assert_eq!((s.median, s.n), (120.0, 5));
    }
}
