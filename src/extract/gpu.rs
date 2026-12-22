//! Grafikkarten: GeForce GT/GTX/RTX, Titan, Quadro/RTX A/T, Radeon RX/Vega/VII/R9/HD/Pro WX, Intel Arc.

use super::Cand;
use crate::model::{Attrs, Category, Part};
use crate::text::{Doc, Label};
use regex::Regex;
use std::sync::LazyLock;

macro_rules! re {
    ($s:expr) => {
        LazyLock::new(|| Regex::new($s).unwrap())
    };
}

static NV: LazyLock<Regex> =
    re!(r"\b(?:nvidia\s*)?(?:geforce\s*)?(rtx|gtx|gts|gt)\s*-?\s*(\d{3,4})\s*(ti\s*super|super|ti|ultra|se)?\b");
static NV_BARE: LazyLock<Regex> =
    re!(r"\b(10[5-8]0|16[56]0|20[5-8]0|30[5-9]0|40[6-9]0|50[5-9]0)\s*(ti\s*super|super|ti)?\b");
static TITAN: LazyLock<Regex> = re!(r"\b(?:geforce\s*)?(?:gtx\s*)?titan\s*(rtx|xp|x|v|black|z)?\b");
static QUADRO: LazyLock<Regex> = re!(r"\bquadro\s*(?:rtx\s*)?([kmptp]?\d{3,4})\b");
static NV_WS: LazyLock<Regex> = re!(r"\b(?:nvidia\s*)?(?:rtx\s*)?(a(?:2000|4000|4500|5000|6000)|t(?:400|600|1000|1200))\b");
static RTX_ADA: LazyLock<Regex> = re!(r"\brtx\s*(2000|4000|4500|5000|6000)\s*(?:ada|sff)");
static AMD: LazyLock<Regex> = re!(r"\b(?:amd\s*)?(?:radeon\s*)?rx\s*-?\s*(\d{3,4})\s*(xtx|xt|gre|x)?\b");
static AMD_BARE: LazyLock<Regex> = re!(r"\b(5[5-7]00|6[4-9][05]0|7[6-9]00|90[67]0)\s*(xtx|xt|gre)\b");
static VEGA: LazyLock<Regex> = re!(r"\b(?:radeon\s*)?(?:rx\s*)?vega\s*(56|64)\b|\bradeon\s*(vii|7)\b");
static R9: LazyLock<Regex> = re!(r"\b(?:radeon\s*)?r([579])\s*-?\s*(2[3-9]0x?|3[6-9]0x?|fury\s*x?|nano)\b");
static RADEON_HD: LazyLock<Regex> = re!(r"\bradeon\s*hd\s*([5-8]\d{3})\b");
static PRO_WX: LazyLock<Regex> = re!(r"\b(?:radeon\s*)?pro\s*(wx\s*\d{4}|w\d{4})\b");
static ARC: LazyLock<Regex> = re!(r"\barc\s*([ab])\s*-?\s*(\d{3})\b");
static IGPU: LazyLock<Regex> = re!(
    r"\b(intel\s*(u?hd|iris)(\s*xe)?(\s*graphics)?(\s*\d{3,4})?|radeon\s*(graphics|vega\s*\d{1,2}\b|r[57]\s*graphics|\d{3}m)|onboard[\s-]?grafik|integrierte[nr]?\s*grafik|prozessorgrafik|igpu|grafik\s*(ist\s*)?(im|in der)\s*(cpu|prozessor)|onboard[\s-]?gpu)"
);
static BOARD_PARTNER: LazyLock<Regex> = re!(
    r"\b(zotac|palit|gainward|evga|pny|inno3d|kfa2|galax|sapphire|powercolor|xfx|founders|eagle|ventus|windforce|aorus|strix|tuf|phantom|jetstream|twin\s*edge|pulse|nitro|red\s*devil|hellhound|gaming\s*x|gaming\s*oc|dual|amp|trinity|suprim|vision|aero|fighter|challenger|merc|swft|qick)\b"
);
static VRAM_AFTER: LazyLock<Regex> = re!(r"^[\s(,]*(?:mit\s*|with\s*)?(\d{1,2})\s*(?:gb|g\b)");
static VRAM_BEFORE: LazyLock<Regex> = re!(r"\b(\d{1,2})\s*gb\s*(?:[a-z0-9.\-]+\s+){0,4}$");
static GDDR: LazyLock<Regex> = re!(r"(\d{1,2})\s*gb\s*g?ddr\s*[5-7]x?|\b(\d{1,2})\s*gb\s*vram|vram\s*:?\s*(\d{1,2})\s*gb|gddr\s*[5-7]x?\s*(\d{1,2})\s*gb");

fn valid_nv(fam: &str, num: &str) -> bool {
    let b = num.as_bytes();
    match fam {
        "rtx" => num.len() == 4 && (b'2'..=b'5').contains(&b[0]) && b[1] == b'0' && (b'5'..=b'9').contains(&b[2]) && b[3] == b'0',
        "gtx" => {
            let n: u32 = num.parse().unwrap_or(0);
            (n % 10 == 0) && ((450..=790).contains(&n) && n % 100 >= 50 || (950..=980).contains(&n) || (1050..=1080).contains(&n) || n == 1650 || n == 1660)
        }
        "gt" => matches!(num, "210" | "220" | "240" | "430" | "440" | "520" | "610" | "620" | "630" | "640" | "710" | "720" | "730" | "740" | "1030"),
        "gts" => matches!(num, "250" | "450"),
        _ => false,
    }
}

fn valid_amd(n: u32) -> bool {
    matches!(n, 460 | 470 | 480 | 550 | 560 | 570 | 580 | 590 | 640)
        || (5300..=5700).contains(&n) && n % 100 == 0
        || (6300..=6950).contains(&n) && n % 50 == 0
        || (7600..=7900).contains(&n) && n % 100 == 0
        || matches!(n, 9060 | 9070)
}

fn suffix_norm(s: &str) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| if w.len() <= 3 && w != "ultra" { w.to_uppercase() } else { crate::extract::cap(w) })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn has_igpu_hint(doc: &Doc) -> bool {
    IGPU.is_match(&doc.text)
}

fn vram_near(doc: &Doc, start: usize, end: usize) -> Option<u32> {
    let after = doc.after(end, 24);
    if let Some(c) = VRAM_AFTER.captures(after) {
        let rest = &after[c.get(0).unwrap().end()..];
        let rest = rest.trim_start();
        let is_ram = rest.starts_with("ram") || rest.starts_with("ddr") || rest.starts_with("arbeits") || rest.starts_with("speicher") || rest.starts_with("dimm");
        let v: u32 = c[1].parse().unwrap_or(0);
        if !is_ram && (2..=32).contains(&v) {
            return Some(v);
        }
    }
    let before = doc.before(start, 40);
    if let Some(c) = VRAM_BEFORE.captures(before) {
        let mid = &before[c.get(0).unwrap().start()..];
        let v: u32 = c[1].parse().unwrap_or(0);
        if !mid.contains("ram") && !mid.contains("ddr") && (2..=32).contains(&v) {
            return Some(v);
        }
    }
    let seg = doc.seg_text(start);
    if let Some(c) = GDDR.captures(seg) {
        let v: u32 = c.iter().skip(1).flatten().next().and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
        if (2..=32).contains(&v) {
            return Some(v);
        }
    }
    None
}

pub fn find(doc: &Doc) -> Vec<Cand> {
    let t = &doc.text;
    let mut out: Vec<Cand> = Vec::new();
    let add = |out: &mut Vec<Cand>, start: usize, end: usize, key: String, label: String, brand: &str| {
        if out.iter().any(|c| c.start < end && start < c.end) {
            return;
        }
        let mut attrs = Attrs { brand: Some(brand.into()), ..Default::default() };
        attrs.vram = vram_near(doc, start, end);
        out.push(Cand::new(doc, Part::new(Category::Gpu, key, label, attrs), start, end));
    };

    for c in RTX_ADA.captures_iter(t) {
        let m = c.get(0).unwrap();
        add(&mut out, m.start(), m.end(), format!("nvidia:rtx-{}-ada", &c[1]), format!("NVIDIA RTX {} Ada", &c[1]), "nvidia");
    }
    for c in NV.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (fam, num) = (&c[1], &c[2]);
        if !valid_nv(fam, num) {
            continue;
        }
        let suf = c.get(3).map(|x| suffix_norm(x.as_str())).unwrap_or_default();
        let key = format!("nvidia:{fam}-{num}{}", if suf.is_empty() { String::new() } else { format!("-{}", suf.replace(' ', "-")) });
        let label = format!("NVIDIA GeForce {} {num}{}", fam.to_uppercase(), if suf.is_empty() { String::new() } else { format!(" {}", title_case(&suf)) });
        add(&mut out, m.start(), m.end(), key, label, "nvidia");
    }
    for c in TITAN.captures_iter(t) {
        let m = c.get(0).unwrap();
        let v = c.get(1).map(|x| x.as_str()).unwrap_or("");
        add(&mut out, m.start(), m.end(), format!("nvidia:titan-{v}"), format!("NVIDIA Titan {}", v.to_uppercase()), "nvidia");
    }
    for c in QUADRO.captures_iter(t) {
        let m = c.get(0).unwrap();
        let v = &c[1];
        add(&mut out, m.start(), m.end(), format!("nvidia:quadro-{v}"), format!("NVIDIA Quadro {}", v.to_uppercase()), "nvidia");
    }
    for c in NV_WS.captures_iter(t) {
        let m = c.get(0).unwrap();
        let v = &c[1];
        // "a2000" nur mit NVIDIA/RTX/Grafik-Kontext (Kingston A2000 ist eine SSD)
        let seg = doc.seg_text(m.start());
        if !(m.as_str().contains("nvidia") || m.as_str().contains("rtx") || seg.contains("grafik") || seg.contains("gpu") || seg.contains("quadro")
            || doc.label_at(m.start()) == Some(Label::Cat(Category::Gpu)))
        {
            continue;
        }
        add(&mut out, m.start(), m.end(), format!("nvidia:{v}"), format!("NVIDIA RTX {}", v.to_uppercase()), "nvidia");
    }
    for c in AMD.captures_iter(t) {
        let m = c.get(0).unwrap();
        let n: u32 = c[1].parse().unwrap_or(0);
        if !valid_amd(n) {
            continue;
        }
        let suf = c.get(2).map(|x| x.as_str()).unwrap_or("");
        let key = format!("amd:rx-{n}{}", if suf.is_empty() { String::new() } else { format!("-{suf}") });
        let label = format!("AMD Radeon RX {n}{}", if suf.is_empty() { String::new() } else { format!(" {}", suf.to_uppercase()) });
        add(&mut out, m.start(), m.end(), key, label, "amd");
    }
    for c in VEGA.captures_iter(t) {
        let m = c.get(0).unwrap();
        if let Some(v) = c.get(1) {
            add(&mut out, m.start(), m.end(), format!("amd:vega-{}", v.as_str()), format!("AMD Radeon RX Vega {}", v.as_str()), "amd");
        } else {
            add(&mut out, m.start(), m.end(), "amd:radeon-vii".into(), "AMD Radeon VII".into(), "amd");
        }
    }
    for c in R9.captures_iter(t) {
        let m = c.get(0).unwrap();
        let v = c[2].replace(' ', "");
        add(&mut out, m.start(), m.end(), format!("amd:r{}-{v}", &c[1]), format!("AMD Radeon R{} {}", &c[1], v.to_uppercase()), "amd");
    }
    for c in RADEON_HD.captures_iter(t) {
        let m = c.get(0).unwrap();
        add(&mut out, m.start(), m.end(), format!("amd:hd-{}", &c[1]), format!("AMD Radeon HD {}", &c[1]), "amd");
    }
    for c in PRO_WX.captures_iter(t) {
        let m = c.get(0).unwrap();
        let v = c[1].replace(' ', "");
        add(&mut out, m.start(), m.end(), format!("amd:pro-{v}"), format!("AMD Radeon Pro {}", v.to_uppercase()), "amd");
    }
    for c in ARC.captures_iter(t) {
        let m = c.get(0).unwrap();
        add(&mut out, m.start(), m.end(), format!("intel:arc-{}{}", &c[1], &c[2]), format!("Intel Arc {}{}", c[1].to_uppercase(), &c[2]), "intel");
    }
    // Ohne Präfix ("Palit 3070 GamingPro"): nur mit Suffix, GPU-Label oder Boardpartner im Segment
    for c in NV_BARE.captures_iter(t) {
        let m = c.get(0).unwrap();
        let num = &c[1];
        let suf = c.get(2).map(|x| suffix_norm(x.as_str())).unwrap_or_default();
        let seg = doc.seg_text(m.start());
        let before = doc.before(m.start(), 8);
        if before.contains("ryzen") || before.contains("ddr") || before.contains("i5") || before.contains("i7") {
            continue;
        }
        let ctx = doc.label_at(m.start()) == Some(Label::Cat(Category::Gpu))
            || BOARD_PARTNER.is_match(seg)
            || seg.contains("grafik")
            || seg.contains("geforce")
            || seg.contains("nvidia");
        if suf.is_empty() && !ctx {
            continue;
        }
        let fam = if num.starts_with("10") || num.starts_with("16") { "gtx" } else { "rtx" };
        let key = format!("nvidia:{fam}-{num}{}", if suf.is_empty() { String::new() } else { format!("-{}", suf.replace(' ', "-")) });
        let label = format!("NVIDIA GeForce {} {num}{}", fam.to_uppercase(), if suf.is_empty() { String::new() } else { format!(" {}", title_case(&suf)) });
        add(&mut out, m.start(), m.end(), key, label, "nvidia");
    }
    for c in AMD_BARE.captures_iter(t) {
        let m = c.get(0).unwrap();
        let before = doc.before(m.start(), 8);
        if before.contains("ryzen") {
            continue;
        }
        add(&mut out, m.start(), m.end(), format!("amd:rx-{}-{}", &c[1], &c[2]), format!("AMD Radeon RX {} {}", &c[1], c[2].to_uppercase()), "amd");
    }
    for c in out.iter_mut() {
        if doc.label_at(c.start) == Some(Label::Cat(Category::Gpu)) {
            c.score += 3.0;
        }
    }
    out
}
