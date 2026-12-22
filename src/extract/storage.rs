//! Massenspeicher: NVMe/M.2, SATA-SSD, HDD mit Kapazität, Anzahl und bekannten Modellnamen.

use super::Cand;
use crate::model::{Attrs, Category, Part, StorageKind};
use crate::text::{upgrade_context, Doc, Label};
use regex::Regex;
use std::sync::LazyLock;

macro_rules! re {
    ($s:expr) => {
        LazyLock::new(|| Regex::new($s).unwrap())
    };
}

static SUBSET: LazyLock<Regex> = re!(r"(davon|insgesamt|gesamt|total|zusammen|summe|~|ca\.|bestehend aus|aufgeteilt)\s*[:(]?\s*$");
static TIMES: LazyLock<Regex> = re!(r"\b([2-8])\s*x\b");
static CAP: LazyLock<Regex> = re!(r"\b(?:(\d)\s*x\s*)?(\d+(?:[.,]\d+)?)\s*(tb|gb|terabyte|gigabyte)\b");

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kw {
    Nvme,
    Ssd,
    Hdd,
    HddWeak,
    Ram,
    Gpu,
    Skip,
}

static KEYWORDS: LazyLock<Vec<(Kw, Regex)>> = LazyLock::new(|| {
    vec![
        (Kw::Nvme, Regex::new(r"nvme|nvmi|\bnvm\b|ssd\s?9[789]0|m\.\s?2\b|\bm2\b|pcie|pci-e|gen\s?[345]\s?x4|\b9[789]0\s?(evo|pro)|\b970\b|\bsn\d{3,4}x?\b|\bp[1235]\s?(plus)?\b|\bt[57]00\b|\bnv[123]\b|kc[23]000|\bmp[5-7]00|firecuda\s?5[23]0|\bnm\d{3}\b|sx[68][02]00|\bpm9[89]1|\bpm9a1|renegade|\bxpg\b|\b980\b|\b990\b|\bp41\b|\bkc3000|\bspatium").unwrap()),
        (Kw::Ssd, Regex::new(r"\bssd|solid\s?state|8[5-7]0\s?(evo|qvo|pro)|\bmx[15]00|\bbx500|\ba400\b|ssd\s?plus|\bsu[6-8]\d0|\bultra\s?3d|\bwd\s?green\s?ssd").unwrap()),
        (Kw::HddWeak, Regex::new(r"festplatten?|festplate|datenträger").unwrap()),
        (Kw::Hdd, Regex::new(r"\bhdds?\b|barracuda|ironwolf|wd\s?(blue|red|green|purple)|seagate|toshiba|hitachi|\d{4}\s?(rpm|u/min|upm)|\b3[.,]5\s?(zoll|\x22)|magnet").unwrap()),
        (Kw::Ram, Regex::new(r"\bram\b|arbeitsspeicher|(?:^|[^g\w])ddr\s?[2-5]|\bdimm|\bmhz|\bcl\d{2}\b|riegel").unwrap()),
        (Kw::Gpu, Regex::new(r"\b(rtx|gtx|rx|gt|arc)\s?-?\d|vram|gddr|grafik|geforce|radeon|quadro").unwrap()),
        (Kw::Skip, Regex::new(r"extern|usb|stick|speicherkarte|sd-?karte|micro\s?sd|cloud|icloud|onedrive|dropbox|nas\b|frei\b|verfügbar|belegt|daten\b|datenvolumen|max\.|maximal|cache|l[23][\s-]?cache|download|internet|dsl|leitung|mbit|gbit").unwrap()),
    ]
});

/// Nächstes Schlüsselwort zur Kapazität: zuerst im Teilsatz (Komma), dann im Segment.
fn classify(doc: &Doc, start: usize, end: usize) -> Option<(Kw, usize)> {
    let t = &doc.text;
    let mut best: Option<(usize, Kw)> = None;
    for (lo, hi) in [doc.clause_bounds(start), doc.seg_bounds(start)] {
        for (kw, rx) in KEYWORDS.iter() {
            for km in rx.find_iter(&t[lo..hi]) {
                let (ks, ke) = (lo + km.start(), lo + km.end());
                if ks < end && ke > start {
                    continue;
                }
                let mut d = if ks >= end { ks - end } else { start - ke + 2 };
                if *kw == Kw::HddWeak {
                    d += 25;
                }
                if best.map(|(bd, _)| d < bd).unwrap_or(true) {
                    best = Some((d, *kw));
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    // Titel wie "Crucial MX500 - 500GB - SATA SSD": Kapazität und Typ in verschiedenen Abschnitten.
    // Im kurzen Titel zählt dann das Schlüsselwort irgendwo im Titel (wenn es nur eine Kapazität gibt).
    if best.is_none() && doc.is_title && CAP.find_iter(t).count() == 1 {
        for (kw, rx) in KEYWORDS.iter() {
            if let Some(km) = rx.find(t) {
                let d = 30; // gilt als "nah genug", aber schwächer als im selben Abschnitt
                let prio = matches!(kw, Kw::Ram | Kw::Gpu | Kw::Skip);
                if best.map(|(bd, bk): (usize, Kw)| prio && !matches!(bk, Kw::Ram | Kw::Gpu | Kw::Skip) || d < bd).unwrap_or(true) {
                    let _ = km;
                    best = Some((d, *kw));
                }
            }
        }
    }
    best.map(|(d, k)| (k, d))
}

pub fn find(doc: &Doc) -> Vec<Cand> {
    let t = &doc.text;
    let mut out: Vec<Cand> = Vec::new();
    for c in CAP.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (s, e) = (m.start(), m.end());
        if doc.optional_at(s) || upgrade_context(doc, s, e) {
            continue;
        }
        let after = doc.after(e, 12);
        if after.trim_start().starts_with("gesamt") || after.trim_start().starts_with("insgesamt") || after.trim_start().starts_with("total") {
            continue;
        }
        let before = doc.before(s, 24);
        if SUBSET.is_match(before) {
            continue;
        }
        let mut count: u32 = c.get(1).and_then(|x| x.as_str().parse().ok()).unwrap_or(1).clamp(1, 8);
        if before.contains("jeweils") || before.ends_with("je ") {
            let (ss, _) = doc.seg_bounds(s);
            if let Some(n) = TIMES.captures(&t[ss..s]).and_then(|m| m[1].parse::<u32>().ok()) {
                count = n.clamp(1, 8);
            }
        }
        let val: f64 = c[2].replace(',', ".").parse().unwrap_or(0.0);
        let unit = &c[3];
        let gb = if unit.starts_with('t') { val * 1000.0 } else { val };
        if !(60.0..=30000.0).contains(&gb) {
            continue;
        }
        let label = doc.label_at(s);
        let kind = match classify(doc, s, e) {
            Some((Kw::Nvme, d)) if d <= 45 => Some(StorageKind::Nvme),
            Some((Kw::Ssd, d)) if d <= 45 => Some(StorageKind::Ssd),
            Some((Kw::Hdd, d)) if d <= 45 => Some(StorageKind::Hdd),
            Some((Kw::HddWeak, d)) if d <= 70 => Some(StorageKind::Hdd),
            Some((Kw::Ram, _)) | Some((Kw::Gpu, _)) | Some((Kw::Skip, _)) => continue,
            _ => None,
        };
        let mut guessed = false;
        let kind = match kind {
            Some(k) => k,
            None => {
                // Segment mit Label "Festplatte/SSD/Speicher" ohne Typangabe
                if matches!(label, Some(Label::Cat(Category::Storage)) | Some(Label::Speicher)) {
                    guessed = true;
                    if gb >= 3000.0 { StorageKind::Hdd } else { StorageKind::Ssd }
                } else {
                    continue;
                }
            }
        };
        let kind = if kind == StorageKind::Ssd {
            let (cs, ce) = doc.clause_bounds(s);
            if KEYWORDS[0].1.is_match(&t[cs..ce]) { StorageKind::Nvme } else { kind }
        } else {
            kind
        };
        // kleine Werte sind eher RAM/VRAM
        if kind != StorageKind::Hdd && gb < 100.0 {
            continue;
        }
        let gb = gb.round() as u32;
        let cap = if gb >= 1000 { format!("{} TB", fmt_tb(gb)) } else { format!("{gb} GB") };
        let attrs = Attrs { gb: Some(gb), storage_kind: Some(kind), guessed, ..Default::default() };
        let lab = format!("{cap} {}{}", kind.name(), if guessed { " (Typ angenommen)" } else { "" });
        for i in 0..count {
            let mut cand = Cand::new(doc, Part::new(Category::Storage, format!("storage:{:?}:{gb}", kind).to_lowercase(), lab.clone(), attrs.clone()), s, e);
            cand.multi = i > 0 || count > 1;
            out.push(cand);
        }
    }
    // Dieselbe Platte mehrfach erwähnt -> einmal (außer bei "2x 1TB")
    let mut unique: Vec<Cand> = Vec::new();
    for c in out {
        if !c.multi && unique.iter().any(|u| u.part.key == c.part.key) {
            continue;
        }
        unique.push(c);
    }
    // Geschätzte Platte mit fast gleicher Größe wie eine genau erkannte (500 GB vs. 512 GB) ist dieselbe
    let exact: Vec<u32> = unique.iter().filter(|c| !c.part.attrs.guessed).filter_map(|c| c.part.attrs.gb).collect();
    unique.retain(|c| {
        !c.part.attrs.guessed || !exact.iter().any(|&g| {
            let x = c.part.attrs.gb.unwrap_or(0) as f64;
            (x - g as f64).abs() / (g as f64) < 0.1
        })
    });
    unique.truncate(8);
    unique
}

pub fn fmt_tb(gb: u32) -> String {
    let tb = gb as f64 / 1000.0;
    let s = format!("{:.2}", tb);
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}
