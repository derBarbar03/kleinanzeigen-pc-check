//! Prozessor-Erkennung: Intel Core (Desktop/Mobil), Core Ultra, N-Serie, Pentium/Celeron, Xeon, Core 2,
//! AMD Ryzen (inkl. Mobil, Threadripper, Ryzen AI), Athlon, FX, A-Serie, Phenom.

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

static INTEL_CORE: LazyLock<Regex> = re!(r"\b(?:intel\s*)?(?:core\s*)?i([3579])\s*-?\s*(\d{3,5})([a-z]{0,2}\d?)\b");
static INTEL_GEN_A: LazyLock<Regex> =
    re!(r"\bi([3579])\b[^\n\d]{0,25}?\b(\d{1,2})\s*\.?\s*(?:gen\b|generation|generationen|th\b|nd\b|rd\b)");
static INTEL_GEN_B: LazyLock<Regex> = re!(r"\b(\d{1,2})\s*\.?\s*(?:gen\b|generation)[^\n\d]{0,20}?\bi([3579])\b");
static INTEL_TIER_ONLY: LazyLock<Regex> = re!(r"\b(?:intel\s*)?core\s*i([3579])\b|\bintel\s*i([3579])\b");
static ULTRA: LazyLock<Regex> = re!(r"\b(?:intel\s*)?(?:core\s*)?ultra\s*([579])\s*-?\s*(\d{3})([a-z]{0,2})\b");
static INTEL_N: LazyLock<Regex> = re!(r"\b(?:intel\s*(?:processor\s*)?|prozessor\s*)?n(50|95|97|100|150|200|250|300|305|350|355)\b");
static PENTIUM: LazyLock<Regex> =
    re!(r"\b(pentium|celeron)\s*(?:gold\s*|silver\s*|dual[\s-]?core\s*)?((?:g|j|n|e|t)\s?\d{3,4}[a-z]?|\d{4}[a-z]?)?");
static CORE2: LazyLock<Regex> = re!(r"\bcore\s*2\s*(duo|quad|extreme)\s*([eqtpx]\s?\d{4})?");
static XEON_E: LazyLock<Regex> = re!(r"\bxeon\s*(?:cpu\s*)?(e[357])\s*-?\s*(\d{4})\s*(?:v\s*(\d))?");
static XEON_W: LazyLock<Regex> = re!(r"\bxeon\s*(?:cpu\s*)?(w|x|e|l)\s*-?\s*(\d{4,5})([a-z]?)\b");
static XEON_SP: LazyLock<Regex> = re!(r"\bxeon\s*(silver|gold|bronze|platinum)\s*(\d{4})");
static RYZEN: LazyLock<Regex> =
    re!(r"\bryzen\s*(?:threadripper\s*)?([3579])\s*(?:pro\s*)?(\d{4})\s*(x3d|xt|x|ge|g|f|hs|hx|h|u)?\b");
static RYZEN_PRO: LazyLock<Regex> = re!(r"\bryzen\s*pro\s*(\d{4})\s*(ge|g|u|h)?\b");
static RYZEN_AI: LazyLock<Regex> = re!(r"\bryzen\s*ai\s*(?:max\+?\s*)?([3579])\s*(?:pro\s*)?(?:hx\s*)?(\d{3})\b");
static RYZEN_SHORT: LazyLock<Regex> = re!(r"\br([3579])\s*-?\s*(\d{4})\s*(x3d|xt|x|g|f)?\b");
static RYZEN_TIER_ONLY: LazyLock<Regex> = re!(r"\bryzen\s*([3579])\b(?:[^\n\d]{0,20}?\b([1-9])\d{3}\s*(?:er|serie))?");
static RYZEN_BARE: LazyLock<Regex> = re!(r"\b([1-9]\d[0-9]0)(x3d|x|g)\b");
static THREADRIPPER: LazyLock<Regex> = re!(r"\bthreadripper\s*(?:pro\s*)?(\d{4})(wx|x)?\b");
static ATHLON: LazyLock<Regex> = re!(r"\bathlon\s*(?:ii\s*|64\s*)?(?:x[234]\s*|silver\s*|gold\s*|pro\s*)?(\d{3,4})(ge|g|u)?\b");
static FX: LazyLock<Regex> = re!(r"\bfx\s*-?\s*(\d{4})e?\b");
static A_APU: LazyLock<Regex> = re!(r"\b(a[468]|a1[02])\s*-\s*(\d{4})(k|b)?\b");
static PHENOM: LazyLock<Regex> = re!(r"\bphenom\s*(?:ii\s*)?x([2346])\s*(\d{3,4})t?\b");

pub const RYZEN_MODELS: &[&str] = &[
    "1200", "1300", "1400", "1500", "1600", "1700", "1800", "1900", "1920", "1950", "2200", "2300", "2400", "2500",
    "2600", "2700", "2920", "2950", "2970", "2990", "3100", "3200", "3300", "3400", "3500", "3600", "3700", "3800",
    "3900", "3950", "3960", "3970", "3990", "4100", "4300", "4500", "4600", "4650", "4700", "5300", "5500", "5600",
    "5700", "5800", "5900", "5950", "7500", "7600", "7700", "7800", "7900", "7950", "8300", "8400", "8500", "8600",
    "8700", "9500", "9600", "9700", "9800", "9850", "9900", "9950",
];

fn intel_gen(num: &str, suffix: &str) -> Option<u16> {
    match num.len() {
        5 => {
            let g: u16 = num[..2].parse().ok()?;
            (10..=14).contains(&g).then_some(g)
        }
        4 if num.starts_with('1') => {
            // Mobil 10.-14. Gen: 1035G1, 1135G7, 1235U, 1335U
            let second: u16 = num[1..2].parse().ok()?;
            let mobile = suffix.chars().any(|c| matches!(c, 'g' | 'u' | 'h' | 'p' | 'y'));
            (mobile && second <= 4).then_some(10 + second)
        }
        4 => {
            let g: u16 = num[..1].parse().ok()?;
            (2..=9).contains(&g).then_some(g)
        }
        3 => Some(1),
        _ => None,
    }
}

/// Sockel aus der CPU ableiten.
pub fn socket_for(a: &Attrs) -> Option<&'static str> {
    let fam = a.family.as_deref()?;
    if a.mobile {
        return None;
    }
    Some(match fam {
        "core" => match a.gen? {
            1 => "lga1156",
            2 | 3 => "lga1155",
            4 | 5 => "lga1150",
            6 | 7 => "lga1151",
            8 | 9 => "lga1151v2",
            10 | 11 => "lga1200",
            12..=14 => "lga1700",
            _ => return None,
        },
        "ultra" => "lga1851",
        "ryzen" => match a.series? {
            7000 | 8000 | 9000 => "am5",
            _ => "am4",
        },
        "fx" | "phenom" => "am3",
        "apu" => "fm2",
        "xeon" => match a.gen {
            Some(3) | Some(4) => "lga1150",
            Some(2) => "lga1155",
            Some(5) | Some(6) => "lga1151",
            _ => return None,
        },
        "core2" => "lga775",
        _ => return None,
    })
}

/// Typisches Modell für Angaben wie "i5 8. Gen" oder "Ryzen 5 3000er" (für die Preisabfrage).
pub fn representative(a: &Attrs) -> Option<String> {
    let tier = a.tier?;
    match a.family.as_deref()? {
        "core" => {
            let gen = a.gen?;
            let m = match (tier, gen) {
                (3, 2) => "2120", (5, 2) => "2400", (7, 2) => "2600",
                (3, 3) => "3220", (5, 3) => "3470", (7, 3) => "3770",
                (3, 4) => "4160", (5, 4) => "4590", (7, 4) => "4790",
                (3, 6) => "6100", (5, 6) => "6500", (7, 6) => "6700",
                (3, 7) => "7100", (5, 7) => "7500", (7, 7) => "7700",
                (3, 8) => "8100", (5, 8) => "8500", (7, 8) => "8700",
                (3, 9) => "9100", (5, 9) => "9400", (7, 9) => "9700", (9, 9) => "9900",
                (3, 10) => "10100", (5, 10) => "10400", (7, 10) => "10700", (9, 10) => "10900",
                (5, 11) => "11400", (7, 11) => "11700", (9, 11) => "11900",
                (3, 12) => "12100", (5, 12) => "12400", (7, 12) => "12700", (9, 12) => "12900",
                (3, 13) => "13100", (5, 13) => "13400", (7, 13) => "13700", (9, 13) => "13900",
                (3, 14) => "14100", (5, 14) => "14400", (7, 14) => "14700", (9, 14) => "14900",
                _ => return None,
            };
            Some(format!("intel:i{tier}-{m}"))
        }
        "ryzen" => {
            let m = match (tier, a.series?) {
                (3, 1000) => "1200", (5, 1000) => "1600", (7, 1000) => "1700",
                (3, 2000) => "2200g", (5, 2000) => "2600", (7, 2000) => "2700",
                (3, 3000) => "3100", (5, 3000) => "3600", (7, 3000) => "3700x", (9, 3000) => "3900x",
                (5, 5000) => "5600", (7, 5000) => "5800x", (9, 5000) => "5900x",
                (5, 7000) => "7600", (7, 7000) => "7700", (9, 7000) => "7900",
                (5, 9000) => "9600", (7, 9000) => "9700x", (9, 9000) => "9900x",
                _ => return None,
            };
            Some(format!("amd:ryzen-{tier}-{m}"))
        }
        _ => None,
    }
}

fn ryzen(tier: &str, num: &str, suf: Option<&str>, strict: bool) -> Option<Part> {
    let known = RYZEN_MODELS.contains(&num);
    let plausible = matches!(&num[..1], "1" | "2" | "3" | "4" | "5" | "7" | "8" | "9") && num.ends_with('0');
    if !known && (strict || !plausible) {
        return None;
    }
    let raw = suf.unwrap_or("");
    let mobile = matches!(raw, "h" | "hs" | "hx" | "u");
    let s = match raw {
        "ge" => "g",
        "f" => "",
        x => x,
    };
    let series: u16 = num[..1].parse::<u16>().ok()? * 1000;
    let attrs = Attrs {
        brand: Some("amd".into()),
        family: Some("ryzen".into()),
        tier: tier.parse().ok(),
        series: Some(series),
        model: Some(num.to_string()),
        suffix: Some(s.to_string()),
        mobile,
        ..Default::default()
    };
    Some(Part::new(
        Category::Cpu,
        format!("amd:ryzen-{tier}-{num}{s}"),
        format!("AMD Ryzen {tier} {num}{}", s.to_uppercase()),
        attrs,
    ))
}

fn ryzen_tier_from_num(num: &str) -> &'static str {
    let n: u32 = num[1..3].parse().unwrap_or(0);
    if n >= 90 {
        "9"
    } else if n >= 70 {
        "7"
    } else if n >= 40 {
        "5"
    } else {
        "3"
    }
}

pub fn find(doc: &Doc) -> Vec<Cand> {
    let t = &doc.text;
    let mut out: Vec<Cand> = Vec::new();
    let push = |m: regex::Match, p: Part, out: &mut Vec<Cand>| {
        if out.iter().any(|c| c.start < m.end() && m.start() < c.end) {
            return;
        }
        out.push(Cand::new(doc, p, m.start(), m.end()));
    };

    for c in INTEL_CORE.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (tier, num, suf) = (&c[1], &c[2], &c[3]);
        let Some(gen) = intel_gen(num, suf) else { continue };
        if matches!(suf, "gb" | "tb" | "mb" | "gh" | "mh" | "w") {
            continue;
        }
        // 1. Generation (i7-920, i5-750) nur ohne Suffix und mit plausibler Nummer
        if num.len() == 3 && (!matches!(tier, "3" | "5" | "7") || !matches!(suf, "" | "k" | "x") || num.as_bytes()[0] < b'5') {
            continue;
        }
        let k = suf.contains('k');
        let mobile = gen >= 10 && num.len() == 4 || suf.chars().any(|c| matches!(c, 'u' | 'h' | 'y' | 'g' | 'm' | 'q'));
        let keep: String = if k {
            "k".into()
        } else if mobile {
            suf.to_string()
        } else {
            String::new()
        };
        let attrs = Attrs {
            brand: Some("intel".into()),
            family: Some("core".into()),
            tier: tier.parse().ok(),
            gen: Some(gen),
            model: Some(num.to_string()),
            suffix: Some(keep.clone()),
            mobile,
            ..Default::default()
        };
        let p = Part::new(
            Category::Cpu,
            format!("intel:i{tier}-{num}{keep}"),
            format!("Intel Core i{tier}-{num}{}", suf.to_uppercase()),
            attrs,
        );
        push(m, p, &mut out);
    }
    for c in ULTRA.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (tier, num, suf) = (&c[1], &c[2], &c[3]);
        if !matches!(&num[..1], "1" | "2" | "3") {
            continue;
        }
        let k = if suf.contains('k') { "k" } else { suf };
        let mobile = num.starts_with('1') || matches!(suf, "h" | "u" | "v" | "hx");
        let attrs = Attrs {
            brand: Some("intel".into()),
            family: Some("ultra".into()),
            tier: tier.parse().ok(),
            series: Some(if num.starts_with('1') { 1 } else { 2 }),
            model: Some(num.into()),
            suffix: Some(k.into()),
            mobile,
            ..Default::default()
        };
        let p = Part::new(
            Category::Cpu,
            format!("intel:ultra-{tier}-{num}{k}"),
            format!("Intel Core Ultra {tier} {num}{}", suf.to_uppercase()),
            attrs,
        );
        push(m, p, &mut out);
    }
    for c in XEON_E.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (e, num) = (&c[1], &c[2]);
        let v = c.get(3).map(|x| x.as_str().to_string());
        let key = format!("intel:xeon-{e}-{num}{}", v.as_ref().map(|v| format!("-v{v}")).unwrap_or_default());
        let gen = v.as_ref().and_then(|v| v.parse::<u16>().ok()).map(|v| v + 1).or(Some(2));
        let attrs = Attrs {
            brand: Some("intel".into()),
            family: Some("xeon".into()),
            gen: if e == "e3" { gen } else { None },
            model: Some(num.into()),
            ..Default::default()
        };
        let label = format!(
            "Intel Xeon {}-{num}{}",
            e.to_uppercase(),
            v.map(|v| format!(" v{v}")).unwrap_or_default()
        );
        push(m, Part::new(Category::Cpu, key, label, attrs), &mut out);
    }
    for re in [&*XEON_W, &*XEON_SP] {
        for c in re.captures_iter(t) {
            let m = c.get(0).unwrap();
            let (a, num) = (&c[1], &c[2]);
            let suf = c.get(3).map(|x| x.as_str()).unwrap_or("");
            let attrs = Attrs { brand: Some("intel".into()), family: Some("xeon".into()), model: Some(num.into()), ..Default::default() };
            let label = if a.len() == 1 { format!("Intel Xeon {}-{num}{}", a.to_uppercase(), suf.to_uppercase()) } else { format!("Intel Xeon {} {num}", crate::extract::cap(a)) };
            push(m, Part::new(Category::Cpu, format!("intel:xeon-{a}{num}{suf}"), label, attrs), &mut out);
        }
    }
    for c in INTEL_N.captures_iter(t) {
        let m = c.get(0).unwrap();
        // "N100" nur mit Kontext (Intel/Prozessor/Mini-PC) oder als eigenes Wort
        let ctx = doc.seg_text(m.start());
        if !(ctx.contains("intel") || ctx.contains("prozessor") || ctx.contains("cpu") || ctx.contains("mini") || m.as_str().starts_with("intel")) {
            continue;
        }
        let num = &c[1];
        let attrs = Attrs { brand: Some("intel".into()), family: Some("n".into()), model: Some(num.into()), mobile: true, ..Default::default() };
        push(m, Part::new(Category::Cpu, format!("intel:n{num}"), format!("Intel N{num}"), attrs), &mut out);
    }
    for c in CORE2.captures_iter(t) {
        let m = c.get(0).unwrap();
        let kind = &c[1];
        let model = c.get(2).map(|x| x.as_str().replace(' ', ""));
        let attrs = Attrs { brand: Some("intel".into()), family: Some("core2".into()), model: model.clone(), partial: model.is_none(), ..Default::default() };
        let key = match &model {
            Some(md) => format!("intel:core2-{md}"),
            None => format!("intel:core2-{kind}"),
        };
        let label = format!("Intel Core 2 {}{}", kind, model.map(|m| format!(" {}", m.to_uppercase())).unwrap_or_default());
        push(m, Part::new(Category::Cpu, key, label, attrs), &mut out);
    }
    for c in THREADRIPPER.captures_iter(t) {
        let m = c.get(0).unwrap();
        let num = &c[1];
        let suf = c.get(2).map(|x| x.as_str()).unwrap_or("");
        let attrs = Attrs { brand: Some("amd".into()), family: Some("threadripper".into()), model: Some(num.into()), ..Default::default() };
        push(
            m,
            Part::new(
                Category::Cpu,
                format!("amd:threadripper-{num}{suf}"),
                format!("AMD Ryzen Threadripper {num}{}", suf.to_uppercase()),
                attrs,
            ),
            &mut out,
        );
    }
    for c in RYZEN_AI.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (tier, num) = (&c[1], &c[2]);
        let attrs = Attrs {
            brand: Some("amd".into()),
            family: Some("ryzen-ai".into()),
            tier: tier.parse().ok(),
            model: Some(num.into()),
            mobile: true,
            ..Default::default()
        };
        push(m, Part::new(Category::Cpu, format!("amd:ryzen-ai-{tier}-{num}"), format!("AMD Ryzen AI {tier} {num}"), attrs), &mut out);
    }
    for re in [&*RYZEN, &*RYZEN_SHORT] {
        for c in re.captures_iter(t) {
            let m = c.get(0).unwrap();
            if let Some(p) = ryzen(&c[1], &c[2], c.get(3).map(|x| x.as_str()), false) {
                push(m, p, &mut out);
            }
        }
    }
    for c in RYZEN_PRO.captures_iter(t) {
        let m = c.get(0).unwrap();
        let num = &c[1];
        if let Some(p) = ryzen(ryzen_tier_from_num(num), num, c.get(2).map(|x| x.as_str()), false) {
            push(m, p, &mut out);
        }
    }
    if !out.iter().any(|c| c.part.attrs.family.as_deref() == Some("ryzen")) {
        for c in RYZEN_BARE.captures_iter(t) {
            let m = c.get(0).unwrap();
            let before = doc.before(m.start(), 10);
            if before.ends_with("rx ") || before.ends_with("rx") || before.contains("radeon") || before.contains("rtx")
                || before.contains("gtx") || before.contains("ddr") || before.contains("evo") || before.contains("sn")
            {
                continue;
            }
            let num = &c[1];
            if let Some(p) = ryzen(ryzen_tier_from_num(num), num, Some(&c[2]), true) {
                push(m, p, &mut out);
            }
        }
    }
    for c in ATHLON.captures_iter(t) {
        let m = c.get(0).unwrap();
        let num = &c[1];
        let suf = c.get(2).map(|x| x.as_str()).unwrap_or("");
        let attrs = Attrs { brand: Some("amd".into()), family: Some("athlon".into()), model: Some(num.into()), ..Default::default() };
        push(m, Part::new(Category::Cpu, format!("amd:athlon-{num}{suf}"), format!("AMD Athlon {num}{}", suf.to_uppercase()), attrs), &mut out);
    }
    for c in FX.captures_iter(t) {
        let m = c.get(0).unwrap();
        let num = &c[1];
        let attrs = Attrs { brand: Some("amd".into()), family: Some("fx".into()), model: Some(num.into()), ..Default::default() };
        push(m, Part::new(Category::Cpu, format!("amd:fx-{num}"), format!("AMD FX-{num}"), attrs), &mut out);
    }
    for c in A_APU.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (a, num) = (&c[1], &c[2]);
        let k = c.get(3).map(|x| x.as_str()).unwrap_or("");
        let attrs = Attrs { brand: Some("amd".into()), family: Some("apu".into()), model: Some(num.into()), ..Default::default() };
        push(m, Part::new(Category::Cpu, format!("amd:{a}-{num}{k}"), format!("AMD {}-{num}{}", a.to_uppercase(), k.to_uppercase()), attrs), &mut out);
    }
    for c in PHENOM.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (x, num) = (&c[1], &c[2]);
        let attrs = Attrs { brand: Some("amd".into()), family: Some("phenom".into()), model: Some(num.into()), ..Default::default() };
        push(m, Part::new(Category::Cpu, format!("amd:phenom-x{x}-{num}"), format!("AMD Phenom II X{x} {num}"), attrs), &mut out);
    }
    for c in PENTIUM.captures_iter(t) {
        let m = c.get(0).unwrap();
        let fam = &c[1];
        let model = c.get(2).map(|x| x.as_str().replace(' ', ""));
        let attrs = Attrs { brand: Some("intel".into()), family: Some(fam.to_string()), model: model.clone(), partial: model.is_none(), ..Default::default() };
        let key = match &model {
            Some(md) => format!("intel:{fam}-{md}"),
            None => format!("intel:{fam}"),
        };
        let label = format!("Intel {}{}", capitalize(fam), model.map(|m| format!(" {}", m.to_uppercase())).unwrap_or_default());
        push(m, Part::new(Category::Cpu, key, label, attrs), &mut out);
    }

    // Unvollständige Angaben nur, wenn kein genaues Modell gefunden wurde
    if out.is_empty() {
        for (re, tier_first) in [(&*INTEL_GEN_A, true), (&*INTEL_GEN_B, false)] {
            for c in re.captures_iter(t) {
                let m = c.get(0).unwrap();
                let (tier, gen) = if tier_first { (&c[1], &c[2]) } else { (&c[2], &c[1]) };
                let gen: u16 = gen.parse().unwrap_or(0);
                if !(2..=14).contains(&gen) {
                    continue;
                }
                let attrs = Attrs {
                    brand: Some("intel".into()),
                    family: Some("core".into()),
                    tier: tier.parse().ok(),
                    gen: Some(gen),
                    partial: true,
                    ..Default::default()
                };
                push(
                    m,
                    Part::new(Category::Cpu, format!("intel:i{tier}-gen{gen}"), format!("Intel Core i{tier} ({gen}. Gen, Modell nicht angegeben)"), attrs),
                    &mut out,
                );
            }
        }
    }
    if out.is_empty() {
        for c in RYZEN_TIER_ONLY.captures_iter(t) {
            let m = c.get(0).unwrap();
            let tier = &c[1];
            let series: Option<u16> = c.get(2).and_then(|x| x.as_str().parse::<u16>().ok()).map(|s| s * 1000);
            let attrs = Attrs {
                brand: Some("amd".into()),
                family: Some("ryzen".into()),
                tier: tier.parse().ok(),
                series,
                partial: true,
                ..Default::default()
            };
            let (key, label) = match series {
                Some(s) => (format!("amd:ryzen-{tier}-s{s}"), format!("AMD Ryzen {tier} ({s}er Serie, Modell nicht angegeben)")),
                None => (format!("amd:ryzen-{tier}"), format!("AMD Ryzen {tier} (Modell nicht angegeben)")),
            };
            push(m, Part::new(Category::Cpu, key, label, attrs), &mut out);
        }
        for c in INTEL_TIER_ONLY.captures_iter(t) {
            let m = c.get(0).unwrap();
            let tier = c.get(1).or(c.get(2)).unwrap().as_str();
            let attrs = Attrs { brand: Some("intel".into()), family: Some("core".into()), tier: tier.parse().ok(), partial: true, ..Default::default() };
            push(m, Part::new(Category::Cpu, format!("intel:i{tier}"), format!("Intel Core i{tier} (Modell nicht angegeben)"), attrs), &mut out);
        }
    }
    // Label "CPU:" verstärkt
    for c in out.iter_mut() {
        if doc.label_at(c.start) == Some(Label::Cat(Category::Cpu)) {
            c.score += 3.0;
        }
        if c.part.attrs.partial {
            c.score -= 1.0;
        }
    }
    out
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
