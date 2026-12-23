//! Arbeitsspeicher: Gesamtgröße, Module (2x8 GB), Typ (DDR2–5), Takt, SO-DIMM.

use super::Cand;
use crate::model::{Attrs, Category, Part, RamKind};
use crate::text::{Doc, Label};
use regex::Regex;
use std::sync::LazyLock;

pub const RAM_SIZES: &[u32] = &[1, 2, 3, 4, 6, 8, 12, 16, 20, 24, 32, 40, 48, 64, 96, 128, 192, 256];

static MODULES: LazyLock<Regex> = re!(r"\b(\d)\s*x\s*(\d{1,3})\s*(?:gb|g)\b");
static AMOUNT: LazyLock<Regex> = re!(r"\b(\d{1,3})\s*(?:gb|gigabyte|g)\b");
static DDR: LazyLock<Regex> = re!(r"(?:^|[^g\w])ddr\s*-?\s*([2-5])(?:\s*-?\s*(\d{3,4}))?");
static MHZ: LazyLock<Regex> = re!(r"\b(\d{3,4})\s*(?:mhz|mt/s|mts)\b");
static RAM_WORD: LazyLock<Regex> = re!(r"\b(ram|arbeitsspeicher|memory|dimm|so-?dimm|riegel|module?|kit)\b|(?:^|[^g\w])ddr\s*[2-5]");
static MAX_BEFORE: LazyLock<Regex> = re!(
    r"(auf|bis|bis zu|max\.?|maximal|erweiterbar|aufrüstbar|unterstützt|unterstuetzt|slots?|steckplätze|freie?|frei|weitere|zusätzlich|zusaetzlich)\s*(zu\s*)?(\S+\s*)?$"
);
static GPU_BEFORE: LazyLock<Regex> = re!(r"(rtx|gtx|rx|gt|arc|quadro|radeon|ti|super|xt|xtx)\s*[\w\s]{0,6}$");
static STORAGE_WORD: LazyLock<Regex> = re!(r"ssd|hdd|nvme|festplatte|m\.2");
static GPU_IN_SEG: LazyLock<Regex> = re!(r"\b(rtx|gtx|rx|gt|arc|radeon|geforce|quadro)\s*-?\s*\d|grafikkarte|gddr|\bvram\b|\bmech\b|\bwindforce\b|\bventus\b");
static SODIMM: LazyLock<Regex> = re!(r"so-?dimm|sodimm|notebook[\s-]?ram|laptop[\s-]?ram");

/// Wörter, die zwischen "16GB" und "RAM/DDR4" stehen dürfen (Marke, Serie, Farbe).
fn only_filler(s: &str) -> bool {
    s.split_whitespace().count() <= 6
        && s.split_whitespace().all(|w| w.chars().all(|c| c.is_alphabetic() || c == '.' || c == '-' || c == '(' || c == ')'))
}

/// "16 GB DDR4-3200, 2x8 GB"
pub fn ram_label(a: &Attrs) -> String {
    let mut s = format!("{} GB", a.gb.unwrap_or(0));
    if let Some(k) = a.ram_kind {
        s.push(' ');
        s.push_str(k.name());
        if let Some(m) = a.mhz {
            s.push_str(&format!("-{m}"));
        }
    }
    if let Some((n, p)) = a.modules {
        if n > 1 {
            s.push_str(&format!(", {n}x{p} GB"));
        }
    }
    if a.sodimm {
        s.push_str(" SO-DIMM");
    }
    s
}

struct RamCand {
    pos: usize,
    end: usize,
    gb: u32,
    kind: Option<RamKind>,
    modules: Option<(u32, u32)>,
    labeled: bool,
    strong: bool,
}

pub fn find(doc: &Doc) -> Vec<Cand> {
    let t = &doc.text;
    let mut cands: Vec<RamCand> = Vec::new();

    let seg_is_ram = |pos: usize| -> (bool, bool) {
        let label = doc.label_at(pos);
        let seg = doc.seg_text(pos);
        let labeled = label == Some(Label::Cat(Category::Ram))
            || label == Some(Label::Speicher) && (seg.contains("ddr") || seg.contains("ram") || seg.contains("mhz"));
        (labeled, RAM_WORD.is_match(seg))
    };

    // 2x8GB
    for c in MODULES.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (labeled, ramword) = seg_is_ram(m.start());
        let n: u32 = c[1].parse().unwrap_or(0);
        let per: u32 = c[2].parse().unwrap_or(0);
        // "1x16 GB" ist auch ohne Schlüsselwort RAM, solange kein Speicher-Wort im Teilsatz steht
        let (cs, ce) = doc.clause_bounds(m.start());
        let storage_word = STORAGE_WORD.is_match(&t[cs..ce]);
        // "RX 6600 XT MECH 2X 8GB" ist VRAM, kein RAM
        let gpu_context = GPU_IN_SEG.is_match(doc.seg_text(m.start()));
        let module_like = per <= 64 && !storage_word && !gpu_context;
        if !(labeled || ramword || module_like) || doc.optional_at(m.start()) {
            continue;
        }
        if n == 0 || n > 8 || !RAM_SIZES.contains(&per) {
            continue;
        }
        let gb = n * per;
        if !RAM_SIZES.contains(&gb) {
            continue;
        }
        if MAX_BEFORE.is_match(doc.before(m.start(), 22)) {
            continue;
        }
        cands.push(RamCand { pos: m.start(), end: m.end(), gb, kind: None, modules: Some((n, per)), labeled, strong: true });
    }
    // 16GB … RAM / DDR4 bzw. "RAM: … 16GB"
    for c in AMOUNT.captures_iter(t) {
        let m = c.get(0).unwrap();
        let gb: u32 = c[1].parse().unwrap_or(0);
        if !RAM_SIZES.contains(&gb) || doc.optional_at(m.start()) {
            continue;
        }
        // Teil eines "2x8GB" -> schon erfasst
        let before = doc.before(m.start(), 6);
        if before.trim_end().ends_with('x') {
            continue;
        }
        if MAX_BEFORE.is_match(doc.before(m.start(), 22)) {
            continue;
        }
        let after = doc.after(m.end(), 60);
        let (labeled, _) = seg_is_ram(m.start());
        // Schlüsselwort danach (nur Füllwörter dazwischen)
        let mut strong = false;
        let mut kind = None;
        if let Some(rw) = RAM_WORD.find(after) {
            let between = &after[..rw.start()];
            if only_filler(between) {
                strong = true;
            }
        }
        if let Some(d) = DDR.captures(after) {
            let between = &after[..d.get(0).unwrap().start()];
            if only_filler(between) {
                kind = d[1].parse().ok().and_then(RamKind::from_digit);
                strong = true;
            }
        }
        // Schlüsselwort davor ("RAM: 16GB", "DDR4 16GB")
        let pre = doc.before(m.start(), 40);
        if let Some(rw) = RAM_WORD.find_iter(pre).last() {
            let between = &pre[rw.end()..];
            let between = between.trim_start_matches([':', ' ', '-', '=']);
            if only_filler(between) && !between.contains(',') {
                strong = true;
                if kind.is_none() {
                    if let Some(d) = DDR.captures(&pre[rw.start()..]) {
                        kind = d[1].parse().ok().and_then(RamKind::from_digit);
                    }
                }
            }
        }
        // VRAM ("RTX 3060 12GB", "8GB GDDR6") ausschließen
        let a = after.trim_start();
        if a.starts_with("gddr") || a.starts_with("vram") || pre.trim_end().ends_with("mit") && pre.contains("rtx") {
            continue;
        }
        if !labeled && GPU_BEFORE.is_match(pre) {
            continue;
        }
        if labeled || strong {
            cands.push(RamCand { pos: m.start(), end: m.end(), gb, kind, modules: None, labeled, strong });
        }
    }
    if cands.is_empty() {
        return Vec::new();
    }
    // Auswahl: gelabelt > stark > früheste Position; Modulsumme gleich Gesamtgröße stützt sich gegenseitig
    cands.sort_by_key(|c| (!c.labeled, !c.strong, c.pos));
    let best = &cands[0];
    let gb = best.gb;
    let modules = best.modules.or_else(|| cands.iter().find(|c| c.gb == gb && c.modules.is_some()).and_then(|c| c.modules));
    let seg_start = doc.seg_bounds(best.pos).0;
    let seg_end = doc.seg_bounds(best.pos).1;
    let seg = &t[seg_start..seg_end];
    let mut kind = best.kind.or_else(|| cands.iter().find(|c| c.gb == gb && c.kind.is_some()).and_then(|c| c.kind));
    if kind.is_none() {
        kind = DDR.captures(seg).and_then(|d| d[1].parse().ok()).and_then(RamKind::from_digit);
    }
    let mut mhz = MHZ.captures(seg).and_then(|c| c[1].parse::<u32>().ok());
    if mhz.is_none() {
        mhz = DDR.captures(seg).and_then(|d| d.get(2)).and_then(|x| x.as_str().parse().ok());
    }
    let mut inferred = false;
    if kind.is_none() {
        // irgendwo im Text "DDR4"?
        let all: Vec<RamKind> = DDR
            .captures_iter(t)
            .filter_map(|d| d[1].parse().ok().and_then(RamKind::from_digit))
            .collect();
        if let Some(k) = all.first() {
            if all.iter().all(|x| x == k) {
                kind = Some(*k);
            }
        }
    }
    if kind.is_none() {
        if let Some(k) = mhz.and_then(RamKind::from_mhz) {
            kind = Some(k);
            inferred = true;
        }
    }
    let sodimm = SODIMM.is_match(seg);
    let attrs = Attrs {
        gb: Some(gb),
        ram_kind: kind,
        ram_kind_inferred: inferred,
        mhz,
        modules,
        sodimm,
        ..Default::default()
    };
    let label = ram_label(&attrs);
    let key = format!("ram:{}:{gb}", kind.map(|k| k.lower()).unwrap_or("unknown"));
    let mut c = Cand::new(doc, Part::new(Category::Ram, key, label, attrs), best.pos, best.end);
    if best.labeled {
        c.score += 3.0;
    }
    vec![c]
}
