//! Komponenten-Erkennung aus Titel und Beschreibung – ohne KI, nur Regeln und Kontextanalyse.
//!
//! Ablauf:
//! 1. Normalisieren und in Segmente zerlegen (Zeilen, Aufzählungen, "|"), Feld-Labels erkennen ("CPU:", "Grafikkarte").
//! 2. Je Kategorie Kandidaten suchen (eigene Erkenner in cpu/gpu/memory/storage/board/misc).
//! 3. Kandidaten verwerfen, die im Kontext nicht verkauft werden (Upgrade, "früher", "optional", "statt", Optionsblock).
//! 4. Bestbewerteten Kandidaten wählen (Label > Bestätigung im Titel > Position); Beschreibung vor Titel.
//! 5. Hinweise auswerten ("ohne Grafikkarte", defekt, Gesuch, Bundle, Komplettgerät) und Plattform ableiten.

pub mod board;
pub mod cpu;
pub mod gpu;
pub mod memory;
pub mod misc;
pub mod storage;

use crate::model::{Attrs, Category, Extraction, Part, RamKind, StorageKind};
use crate::text::{upgrade_context, Doc};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug)]
pub struct Cand {
    pub part: Part,
    pub start: usize,
    pub end: usize,
    pub score: f32,
    pub multi: bool,
}

impl Cand {
    pub fn new(doc: &Doc, mut part: Part, start: usize, end: usize) -> Cand {
        part.pos = start;
        part.from_title = doc.is_title;
        part.evidence = doc.snippet(start);
        Cand { part, start, end, score: 0.0, multi: false }
    }
}

pub fn cap(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn finders(cat: Category, doc: &Doc) -> Vec<Cand> {
    match cat {
        Category::Cpu => cpu::find(doc),
        Category::Gpu => gpu::find(doc),
        Category::Ram => memory::find(doc),
        Category::Storage => storage::find(doc),
        Category::Mainboard => board::find_boards(doc),
        Category::Psu => board::find_psus(doc),
        Category::Case => misc::find_cases(doc),
        Category::Cooler => misc::find_coolers(doc),
    }
}

/// Kandidaten, die laut Kontext nicht zum Angebot gehören, entfernen.
fn keep(doc: &Doc, c: &Cand) -> bool {
    if doc.optional_at(c.start) {
        return false;
    }
    // Gehäuse/Kühler werden über Markennamen erkannt: in einer Zeile mit anderem Feld-Label ("Netzteil: Endorfy …") verwerfen
    if matches!(c.part.category, Category::Case | Category::Cooler) {
        if let Some(crate::text::Label::Cat(l)) = doc.label_at(c.start) {
            if l != c.part.category {
                return false;
            }
        }
    }
    // Speicher prüft den Kontext selbst (dort zählt auch "statt 500 GB")
    if c.part.category != Category::Storage && upgrade_context(doc, c.start, c.end) {
        return false;
    }
    true
}

fn best(mut cands: Vec<Cand>, confirm: &[Cand]) -> Option<Cand> {
    for c in cands.iter_mut() {
        if confirm.iter().any(|o| o.part.key == c.part.key) {
            c.score += 1.5;
        }
        // genaue Modellangabe schlägt Teilangabe
        if !c.part.attrs.partial {
            c.score += 0.5;
        }
    }
    cands.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap().then(a.start.cmp(&b.start)));
    cands.into_iter().next()
}

static BARE_GB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\d{1,4})\s*gb\b").unwrap());
static BARE_TB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\d{1,2}(?:[.,]\d{1,2})?)\s*tb\b").unwrap());
static GPU_NEAR_BEFORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(rtx|gtx|rx|gt|arc|ti|super|xtx?|gre|vram|grafikkarte|quadro)[\w ]{0,8}$").unwrap());
static GPU_NEAR_AFTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\n|,]{0,30}?(rtx|gtx|geforce|radeon|\brx\s*\d|\barc\b|grafikkarte|vram|gddr)").unwrap());

/// Aufzählungen ohne Schlüsselwörter ("Gaming PC | i5 | RX 6600 | 16GB | 1TB"): 16GB -> RAM, 512GB/1TB -> SSD.
fn bare_specs(doc: &Doc, need_ram: bool, need_storage: bool) -> Vec<Cand> {
    let t = &doc.text;
    let mut out: Vec<Cand> = Vec::new();
    for c in BARE_GB.captures_iter(t) {
        let m = c.get(0).unwrap();
        if GPU_NEAR_BEFORE.is_match(doc.before(m.start(), 20)) || GPU_NEAR_AFTER.is_match(doc.after(m.end(), 40)) {
            continue;
        }
        if doc.optional_at(m.start()) || upgrade_context(doc, m.start(), m.end()) {
            continue;
        }
        let gb: u32 = c[1].parse().unwrap_or(0);
        if need_ram && memory::RAM_SIZES.contains(&gb) && (4..=128).contains(&gb) && !out.iter().any(|x| x.part.category == Category::Ram) {
            let attrs = Attrs { gb: Some(gb), guessed: true, ..Default::default() };
            out.push(Cand::new(doc, Part::new(Category::Ram, format!("ram:unknown:{gb}"), format!("{gb} GB (aus Aufzählung)"), attrs), m.start(), m.end()));
        } else if need_storage && gb >= 120 && gb <= 8000 {
            let attrs = Attrs { gb: Some(gb), storage_kind: Some(StorageKind::Ssd), guessed: true, ..Default::default() };
            out.push(Cand::new(
                doc,
                Part::new(Category::Storage, format!("storage:ssd:{gb}"), format!("{gb} GB SSD (Typ angenommen)"), attrs),
                m.start(),
                m.end(),
            ));
        }
    }
    if need_storage {
        for c in BARE_TB.captures_iter(t) {
            let m = c.get(0).unwrap();
            if doc.optional_at(m.start()) || upgrade_context(doc, m.start(), m.end()) {
                continue;
            }
            let v: f64 = c[1].replace(',', ".").parse().unwrap_or(0.0);
            if (0.25..=20.0).contains(&v) {
                let gb = (v * 1000.0).round() as u32;
                let kind = if gb >= 3000 { StorageKind::Hdd } else { StorageKind::Ssd };
                let attrs = Attrs { gb: Some(gb), storage_kind: Some(kind), guessed: true, ..Default::default() };
                out.push(Cand::new(
                    doc,
                    Part::new(
                        Category::Storage,
                        format!("storage:{:?}:{gb}", kind).to_lowercase(),
                        format!("{} TB {} (Typ angenommen)", storage::fmt_tb(gb), kind.name()),
                        attrs,
                    ),
                    m.start(),
                    m.end(),
                ));
            }
        }
    }
    out
}

pub fn extract(title: &str, description: &str) -> Extraction {
    let td = Doc::new(title, true);
    let dd = Doc::new(description, false);
    let mut flags = misc::flags(&td, &dd);
    let mut parts: Vec<Part> = Vec::new();

    for cat in Category::ALL {
        let dc: Vec<Cand> = finders(cat, &dd).into_iter().filter(|c| keep(&dd, c)).collect();
        let tc: Vec<Cand> = finders(cat, &td).into_iter().filter(|c| keep(&td, c)).collect();
        if flags.absent.contains(&cat) {
            let labeled = dc.iter().any(|c| c.score >= 3.0);
            if !labeled {
                continue;
            }
            flags.absent.retain(|a| *a != cat);
        }
        if cat == Category::Storage {
            let chosen = if !dc.is_empty() { dc } else { tc };
            parts.extend(chosen.into_iter().map(|c| c.part));
            continue;
        }
        let pick = if !dc.is_empty() { best(dc, &tc) } else { best(tc, &[]) };
        if let Some(c) = pick {
            parts.push(c.part);
        }
    }

    let has = |parts: &Vec<Part>, c: Category| parts.iter().any(|p| p.category == c);
    // Aufzählungen ohne Schlüsselwörter
    let need_ram = !has(&parts, Category::Ram) && !flags.absent.contains(&Category::Ram);
    let need_sto = !has(&parts, Category::Storage) && !flags.absent.contains(&Category::Storage);
    if (need_ram || need_sto) && (has(&parts, Category::Cpu) || flags.pc_title) {
        for doc in [&td, &dd] {
            let extra = bare_specs(doc, need_ram, need_sto);
            if !extra.is_empty() {
                parts.extend(extra.into_iter().map(|c| c.part));
                break;
            }
        }
    }

    flags.igpu = gpu::has_igpu_hint(&dd) || gpu::has_igpu_hint(&td);
    let cpu = parts.iter().find(|p| p.category == Category::Cpu).cloned();
    if let Some(c) = &cpu {
        if c.attrs.mobile && !flags.integrated {
            flags.integrated = true;
            flags.integrated_reason = Some(format!("Mobil-Prozessor {} (fest verlötet)", c.label));
        }
    }
    // Plattform: Sockel ins Mainboard, RAM-Typ ableiten
    let socket = cpu.as_ref().and_then(|c| cpu::socket_for(&c.attrs)).map(String::from);
    let board_socket = parts.iter().find(|p| p.category == Category::Mainboard).and_then(|b| b.attrs.socket.clone());
    let platform_socket = socket.clone().or(board_socket);
    for p in parts.iter_mut() {
        if p.category == Category::Ram && p.attrs.ram_kind.is_none() {
            let kind = match platform_socket.as_deref() {
                Some("am5") | Some("lga1851") => Some(RamKind::Ddr5),
                Some("am4") | Some("lga1151") | Some("lga1151v2") | Some("lga1200") | Some("lga2011-3") | Some("lga2066") => Some(RamKind::Ddr4),
                Some("lga1150") | Some("lga1155") | Some("lga1156") | Some("am3") | Some("fm2") => Some(RamKind::Ddr3),
                Some("lga775") => Some(RamKind::Ddr2),
                _ => None,
            };
            if let Some(k) = kind {
                let gb = p.attrs.gb.unwrap_or(0);
                p.attrs.ram_kind = Some(k);
                p.attrs.ram_kind_inferred = true;
                p.key = format!("ram:{}:{gb}", k.lower());
                p.label = format!("{} ({} angenommen, Plattform {})", p.label.replace(" (aus Aufzählung)", ""), k.name(), platform_socket.as_deref().unwrap_or("").to_uppercase());
            }
        }
    }
    let cats: Vec<Category> = parts.iter().map(|p| p.category).collect();
    let c = |x: Category| cats.contains(&x);
    // "Bundle"/"Aufrüstkit" im Titel: Teilepaket, außer es sind Netzteil oder Gehäuse dabei (dann Komplett-PC)
    if flags.bundle && (c(Category::Psu) || c(Category::Case)) && flags.pc_title {
        flags.bundle = false;
    }
    flags.complete_pc = !flags.bundle
        && ((flags.pc_title && (c(Category::Cpu) || c(Category::Gpu))) || (c(Category::Cpu) && (c(Category::Storage) || c(Category::Gpu))));
    Extraction { parts, flags }
}

#[cfg(test)]
mod tests;
