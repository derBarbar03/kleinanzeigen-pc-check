//! Mainboard (Chipsatz, Sockel, Hersteller/Modell) und Netzteil (Watt, Effizienz, Serie).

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

pub const CHIPSETS: &[&str] = &[
    "a320", "a520", "a620", "b350", "b450", "b550", "b650", "b650e", "b840", "b850", "x370", "x470", "x570", "x670",
    "x670e", "x870", "x870e", "h55", "h57", "p55", "h61", "h67", "p67", "z68", "h77", "b75", "z77", "q77", "h81", "b85",
    "h87", "h97", "z87", "z97", "q87", "h110", "b150", "h170", "z170", "q170", "b250", "h270", "z270", "q270", "h310",
    "b360", "b365", "h370", "z370", "z390", "q370", "h410", "b460", "h470", "z490", "q470", "h510", "b560", "h570",
    "z590", "q570", "h610", "b660", "h670", "z690", "q670", "b760", "h770", "z790", "b860", "z890", "h810", "x58",
    "x79", "x99", "x299", "trx40", "trx50", "wrx80", "a88x", "a68h", "a78", "970", "990fx", "990x",
];

static CHIPSET: LazyLock<Regex> = re!(r"\b([abhpqxz]\d{2,3}|trx\d0|wrx80)(e|x|h)?[a-z]{0,3}\b");
static ASUS_P8: LazyLock<Regex> = re!(r"\bp[5-9]([hzpbq]\d{2})\b");
static AMD_OLD: LazyLock<Regex> = re!(r"\b(990fx|990x|970a?)\b");
static SOCKET: LazyLock<Regex> = re!(
    r"\b(?:sockel\s*|socket\s*)?(am[2-5]\+?|fm2\+?|lga\s*-?\s*(775|1150|1151|1155|1156|1200|1366|1700|1851|2011(?:-?v?3)?|2066)|sockel\s*(775|1150|1151|1155|1156|1200|1700|1851))\b"
);
static BRAND: LazyLock<Regex> = re!(r"\b(asus|msi|gigabyte|asrock|biostar|evga|nzxt|fujitsu|dell|lenovo|hp)\b");

pub fn find_boards(doc: &Doc) -> Vec<Cand> {
    let t = &doc.text;
    let mut out = Vec::new();
    for c in CHIPSET.captures_iter(t) {
        let m = c.get(0).unwrap();
        let base = c[1].to_string();
        let with_e = format!("{base}{}", c.get(2).map(|x| x.as_str()).unwrap_or(""));
        let cs = if CHIPSETS.contains(&with_e.as_str()) {
            with_e
        } else if CHIPSETS.contains(&base.as_str()) {
            base
        } else {
            continue;
        };
        // "970" nur mit Board-Kontext (sonst GTX 970 / 970 EVO)
        if cs == "970" {
            continue;
        }
        let seg = doc.seg_text(m.start());
        // "Netzteil 650 W ... B650"? Chipsätze sind eindeutig genug; aber "H110" in Lüfter-/Modellnamen meiden
        if doc.label_at(m.start()) == Some(Label::Cat(Category::Cooler))
            || seg.contains("kraken")
            || (cs.starts_with('h') && (seg.contains("corsair") || seg.contains("aio") || seg.contains("wasser")))
        {
            continue;
        }
        let brand = BRAND.captures(seg).map(|b| b[1].to_string());
        let attrs = Attrs { chipset: Some(cs.clone()), brand: brand.clone(), socket: socket_of_chipset(&cs).map(String::from), ..Default::default() };
        let label = match &brand {
            Some(b) => format!("Mainboard {} {}", crate::extract::cap(b), cs.to_uppercase()),
            None => format!("Mainboard {}", cs.to_uppercase()),
        };
        let mut cand = Cand::new(doc, Part::new(Category::Mainboard, format!("chipset:{cs}"), label, attrs), m.start(), m.end());
        if doc.label_at(m.start()) == Some(Label::Cat(Category::Mainboard)) {
            cand.score += 3.0;
        }
        out.push(cand);
    }
    for c in ASUS_P8.captures_iter(t) {
        let m = c.get(0).unwrap();
        let cs = c[1].to_string();
        if !CHIPSETS.contains(&cs.as_str()) || out.iter().any(|o: &Cand| o.part.attrs.chipset.as_deref() == Some(cs.as_str())) {
            continue;
        }
        let attrs = Attrs { chipset: Some(cs.clone()), brand: Some("asus".into()), socket: socket_of_chipset(&cs).map(String::from), ..Default::default() };
        out.push(Cand::new(doc, Part::new(Category::Mainboard, format!("chipset:{cs}"), format!("Mainboard Asus {}", cs.to_uppercase()), attrs), m.start(), m.end()));
    }
    for c in AMD_OLD.captures_iter(t) {
        let m = c.get(0).unwrap();
        let seg = doc.seg_text(m.start());
        if !(seg.contains("board") || seg.contains("chipsatz") || doc.label_at(m.start()) == Some(Label::Cat(Category::Mainboard))) {
            continue;
        }
        let cs = c[1].to_string();
        let attrs = Attrs { chipset: Some(cs.clone()), socket: Some("am3".into()), ..Default::default() };
        out.push(Cand::new(doc, Part::new(Category::Mainboard, format!("chipset:{cs}"), format!("Mainboard {}", cs.to_uppercase()), attrs), m.start(), m.end()));
    }
    // Nur Sockel genannt ("Mainboard: MSI AM4")
    if out.is_empty() {
        for c in SOCKET.captures_iter(t) {
            let m = c.get(0).unwrap();
            if doc.label_at(m.start()) != Some(Label::Cat(Category::Mainboard)) && !doc.seg_text(m.start()).contains("board") {
                continue;
            }
            let sock = normalize_socket(m.as_str());
            let attrs = Attrs { socket: Some(sock.clone()), partial: true, ..Default::default() };
            out.push(Cand::new(
                doc,
                Part::new(Category::Mainboard, format!("socket:{sock}"), format!("Mainboard Sockel {} (Chipsatz nicht angegeben)", sock.to_uppercase()), attrs),
                m.start(),
                m.end(),
            ));
        }
    }
    out
}

pub fn normalize_socket(s: &str) -> String {
    let s = s.replace("sockel", "").replace("socket", "").replace([' ', '-'], "");
    if s.starts_with("am") || s.starts_with("fm") || s.starts_with("lga") {
        s.replace("v3", "-3")
    } else {
        format!("lga{s}")
    }
}

/// Sockel zum Chipsatz (für Plausibilität und Schätzungen).
pub fn socket_of_chipset(cs: &str) -> Option<&'static str> {
    Some(match cs {
        "a320" | "b350" | "x370" | "b450" | "x470" | "a520" | "b550" | "x570" => "am4",
        "a620" | "b650" | "b650e" | "x670" | "x670e" | "b840" | "b850" | "x870" | "x870e" => "am5",
        "h55" | "h57" | "p55" => "lga1156",
        "h61" | "h67" | "p67" | "z68" | "h77" | "b75" | "z77" | "q77" => "lga1155",
        "h81" | "b85" | "h87" | "h97" | "z87" | "z97" | "q87" => "lga1150",
        "h110" | "b150" | "h170" | "z170" | "q170" | "b250" | "h270" | "z270" | "q270" => "lga1151",
        "h310" | "b360" | "b365" | "h370" | "z370" | "z390" | "q370" => "lga1151v2",
        "h410" | "b460" | "h470" | "z490" | "q470" | "h510" | "b560" | "h570" | "z590" | "q570" => "lga1200",
        "h610" | "b660" | "h670" | "z690" | "q670" | "b760" | "h770" | "z790" => "lga1700",
        "b860" | "z890" | "h810" => "lga1851",
        "x99" => "lga2011-3",
        "x299" => "lga2066",
        _ => return None,
    })
}

// ------------------------------------------------------------------ Netzteil

static WATT: LazyLock<Regex> = re!(r"\b(\d{3,4})\s*(?:w|watt|wat)\b");
static PSU_MODEL: LazyLock<Regex> = re!(
    r"\b(rm(?:e|x|i)?|cx(?:m|f)?|cv|hx(?:i)?|sf|tx(?:m)?|ax(?:i)?|rmx)\s*-?\s*(\d{3,4})\s*(x|e|i|m|f)?\b|\b(mwe|v|gx|gm|px|tx|focus\s*gx|focus\s*gm|focus\s*px|prime\s*tx|prime\s*px|core\s*gx|core\s*gm|a\s*-?\s*bronze)\s*-?\s*(\d{3,4})\b"
);
static PSU_SERIES: LazyLock<Regex> = re!(
    r"\b(pure\s*power\s*\d{1,2}(?:\s*m)?|straight\s*power\s*\d{1,2}|dark\s*power\s*(?:pro\s*)?\d{1,2}|system\s*power\s*(?:b)?\d{1,2}|power\s*zone\s*\d?|rm\d{3,4}x?|cx\d{3}m?|mwe\s*(?:gold\s*)?(?:v2\s*)?\d{3}|focus\s*(?:gx|gm|px)?-?\d{3,4}|toughpower|smart\s*(?:bx1|rgb)|bitfenix|xilence|lc-?power|enermax|thermaltake|deepcool|fsp|super\s*flower|chieftec|antec|sharkoon|seasonic|be\s*quiet|corsair|cooler\s*master|evga|nzxt|msi\s*mag\s*a\d{3}|asus\s*(?:rog|tuf)\s*(?:thor|loki|gaming)?)"
);
static PSU_KW: LazyLock<Regex> = re!(
    r"netzteil|\bpsu\b|80\s*\+|80\s*plus|\bbronze\b|\bgold\b|platin|titan|seasonic|be\s*quiet|straight\s*power|pure\s*power|system\s*power|dark\s*power|corsair\s*(rm|cx|hx|tx|sf)|\bnt\b|modular|atx\s*3"
);
static RATING: LazyLock<Regex> = re!(r"(?:80\s*\+?\s*(?:plus)?\s*)?\b(white|bronze|silber|silver|gold|platin(?:um)?|titan(?:ium)?)\b");
static NOT_PSU: LazyLock<Regex> = re!(r"tdp|verbrauch|leistungsaufnahme|monitor|lautsprecher|boxen|soundsystem|rms|stromverbrauch|zieht|unter last|im idle|idle|cpu\s*kühler|kühlleistung|\bladegerät|usb-c|pd\b");

pub fn find_psus(doc: &Doc) -> Vec<Cand> {
    let t = &doc.text;
    let mut out: Vec<Cand> = Vec::new();
    let mk = |doc: &Doc, start: usize, end: usize, w: u32, model: Option<String>| -> Option<Cand> {
        if !(200..=2000).contains(&w) {
            return None;
        }
        let seg = doc.seg_text(start);
        if NOT_PSU.is_match(seg) && doc.label_at(start) != Some(Label::Cat(Category::Psu)) {
            return None;
        }
        let rating = RATING.captures(seg).map(|c| {
            let r = &c[1];
            match r {
                "silber" => "silver".to_string(),
                x if x.starts_with("platin") => "platinum".into(),
                x if x.starts_with("titan") => "titanium".into(),
                x => x.to_string(),
            }
        });
        let series = model.or_else(|| PSU_SERIES.find(seg).map(|m| m.as_str().split_whitespace().collect::<Vec<_>>().join(" ")));
        let attrs = Attrs { watt: Some(w), rating: rating.clone(), model: series.clone(), ..Default::default() };
        let label = format!(
            "Netzteil {w} W{}{}",
            rating.as_ref().map(|r| format!(" 80+ {}", crate::extract::cap(r))).unwrap_or_default(),
            series.as_ref().map(|s| format!(" ({s})")).unwrap_or_default()
        );
        let mut c = Cand::new(doc, Part::new(Category::Psu, format!("psu:{w}"), label, attrs), start, end);
        if doc.label_at(start) == Some(Label::Cat(Category::Psu)) {
            c.score += 3.0;
        }
        Some(c)
    };
    for c in PSU_MODEL.captures_iter(t) {
        let m = c.get(0).unwrap();
        let (series, num) = match (c.get(1), c.get(2), c.get(4), c.get(5)) {
            (Some(s), Some(n), _, _) => (s.as_str(), n.as_str()),
            (_, _, Some(s), Some(n)) => (s.as_str(), n.as_str()),
            _ => continue,
        };
        // "RX 580"/"GTX 1060"-Verwechslungen ausschließen: nur mit Netzteil-Kontext oder typischer Serie
        let seg = doc.seg_text(m.start());
        let typical = matches!(series, "rm" | "rme" | "rmx" | "rmi" | "cx" | "cxm" | "cxf" | "hx" | "hxi" | "sf" | "mwe" | "ax" | "axi");
        if !(typical || PSU_KW.is_match(seg) || doc.label_at(m.start()) == Some(Label::Cat(Category::Psu))) {
            continue;
        }
        let w: u32 = num.parse().unwrap_or(0);
        let model = Some(m.as_str().split_whitespace().collect::<Vec<_>>().join(" "));
        if let Some(cand) = mk(doc, m.start(), m.end(), w, model) {
            out.push(cand);
        }
    }
    for c in WATT.captures_iter(t) {
        let m = c.get(0).unwrap();
        if out.iter().any(|o| o.start <= m.start() && m.end() <= o.end + 20 && doc.seg_bounds(o.start) == doc.seg_bounds(m.start())) {
            continue;
        }
        let seg = doc.seg_text(m.start());
        let labeled = doc.label_at(m.start()) == Some(Label::Cat(Category::Psu));
        if !(labeled || PSU_KW.is_match(seg)) {
            continue;
        }
        let w: u32 = c[1].parse().unwrap_or(0);
        if let Some(cand) = mk(doc, m.start(), m.end(), w, None) {
            out.push(cand);
        }
    }
    out
}
