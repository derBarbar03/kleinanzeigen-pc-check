//! Gehäuse, CPU-Kühler, Extras und Hinweise (Gesuch, Tausch, Defekt, "ohne …", Bundle, Komplettgerät).

use super::Cand;
use crate::model::{Attrs, Category, Flags, Part};
use crate::text::{negated, Doc, Label};
use regex::Regex;
use std::sync::LazyLock;

static CASE: LazyLock<Regex> = re!(
    r"\b(fractal(?:\s*design)?\s*(?:meshify\s*(?:2|c|s2)?(?:\s*compact|\s*mini|\s*xl|\s*lite|\s*rgb)*|define\s*(?:7|r[4-6]|c|s2|mini\s*c)?(?:\s*compact|\s*xl|\s*mini)*|north(?:\s*xl)?|pop\s*(?:air|silent|mini)?|torrent(?:\s*compact|\s*nano)?|focus\s*g?2?|node\s*\d{3}|ridge|terra|era|core\s*\d{4}|vector\s*rs)|nzxt\s*h\s?\d{1,3}(?:\s*(?:flow|elite|i|v2|rgb))*|lian\s*li\s*(?:o11\s*(?:dynamic|air|vision)?(?:\s*evo|\s*mini|\s*xl|\s*rgb)*|lancool\s*(?:ii|iii|\d{3})?(?:\s*mesh)?|a4-h2o|pc-o11|vector\s*v\d{3})|be\s*quiet!?\s*(?:pure\s*base|silent\s*base|dark\s*base|shadow\s*base|light\s*base)\s*\d{3}\s*(?:dx|fx|lx)?|corsair\s*(?:\d{3,4}[dxrt](?:\s*airflow|\s*rgb)*|icue\s*\d{3,4}[dxrt]?(?:\s*rgb)?|carbide\s*\w+|crystal\s*\w+|obsidian\s*\w+|frame\s*\d{4}d?)|phanteks\s*(?:eclipse\s*\w+|p[3-6]00a?|enthoo\s*\w+|evolv\s*\w+|nv[579]|xt\s*\w+)|cooler\s*master\s*(?:nr\s?200p?|td\s?500\w*|h500\w*|masterbox\s*\w+|mastercase\s*\w+|cosmos\s*\w*|qube\s*\d{3}|haf\s*\w+)|thermaltake\s*(?:core\s*\w+|view\s*\d{2}|versa\s*\w+|s\d{3}|ceres\s*\d{3}|tower\s*\d{3}|ah\s*t\d{3})|hyte\s*y\s?\d{2}|montech\s*(?:air\s*\d{3}|x3|sky\s*two|king\s*95)|jonsbo\s*\w+|deepcool\s*(?:ch\d{3}|cc\d{3}|matrexx\s*\d{2}|cg\d{3}|ck\d{3}|morpheus|macube\s*\d{3})|sharkoon\s*(?:rebel\s*\w+|tg\d|vs\d|m\d{2}|rgb\s*\w+|elite\s*shark\s*\w+)|aerocool\s*\w+|kolink\s*\w+|antec\s*(?:p\d{2,3}|df\d{3}|nx\d{3}|c8|flux\s*\w*)|ssupd\s*meshlicious|formd\s*t1|dan\s*a4|silverstone\s*\w+|xigmatek\s*\w+|asus\s*(?:rog\s*)?(?:hyperion|helios|tuf\s*gaming\s*gt\d{3}|prime\s*ap201|a21|a31)|msi\s*mag\s*(?:forge|vampiric|shield|pano)\s*\w*|endorfy\s*(?:signum|ventum|regnum|arx|thock)\s*\w*|zalman\s*(?:z\d|i\d|t\d|s\d)\w*)"
);
static CASE_BRAND: LazyLock<Regex> = re!(
    r"\b(fractal|nzxt|lian\s*li|be\s*quiet|corsair|phanteks|cooler\s*master|thermaltake|hyte|montech|jonsbo|deepcool|sharkoon|aerocool|kolink|antec|silverstone|xigmatek|endorfy|zalman|inter-?tech|cougar|bitfenix|gamdias|darkflash|sama|asus|msi)\b"
);
static COOLER: LazyLock<Regex> = re!(
    r"\b(noctua\s*nh-?\s*(?:[dulc]\d{1,2}\w*|l9[ia]\w*)(?:\s*chromax(?:\.black)?)?|be\s*quiet!?\s*(?:dark\s*rock\s*(?:pro\s*|slim\s*|elite\s*|tf\s*)?\d|pure\s*rock\s*(?:slim\s*|pro\s*)?\d|shadow\s*rock\s*(?:slim\s*|lp\s*)?\d|pure\s*loop\s*(?:2\s*)?(?:fx\s*)?\d{3}|silent\s*loop\s*(?:2\s*)?\d{3}|light\s*loop\s*\d{3})|arctic\s*(?:freezer\s*(?:34|36|33|7x?|i35|a35|4u)(?:\s*esports|\s*duo|\s*co|\s*a-?rgb)*|liquid\s*freezer\s*(?:ii|iii|3)?\s*(?:pro\s*)?\d{3}(?:\s*a-?rgb)?)|nzxt\s*kraken\s*(?:x|z|elite|plus)?\s*\d{2,3}|corsair\s*(?:icue\s*(?:link\s*)?)?(?:h\d{2,3}i|titan\s*\d{3}|nautilus\s*\d{3}|a\d{3})|deepcool\s*(?:ak\d{3}|ag\d{3}|ls\d{3}|le\d{3}|lt\d{3}|assassin\s*\w+|gammaxx\s*\w+|castle\s*\d{3})|thermalright\s*(?:peerless\s*assassin\s*\d{3}|phantom\s*spirit\s*\d{3}|assassin\s*\w+|frozen\s*\w+|aqua\s*elite\s*\d{3})|cooler\s*master\s*(?:hyper\s*\d{3}\w*|masterliquid\s*\w*\s*\d{3}|ml\d{3}\w*|ma\d{3}\w*)|lian\s*li\s*galahad\s*\w*\s*\d{3}|msi\s*mag\s*coreliquid\s*\w*\s*\d{3}|asus\s*(?:rog\s*)?(?:ryujin|ryuo|strix\s*lc)\s*\w*\s*\d{3}|alpenföhn\s*\w+|scythe\s*\w+|id-?cooling\s*\w+|endorfy\s*(?:spartan|fortis|navis)\s*\w*)"
);
static CORSAIR_AIO: LazyLock<Regex> = re!(r"h\d{2,3}i");
static AIO_GENERIC: LazyLock<Regex> = re!(r"\b(?:aio|wasserkühlung|all[\s-]?in[\s-]?one[\s-]?(?:wasser)?kühlung|wakü|liquid\s*cooler)\b[^\n]{0,25}?\b(120|140|240|280|360|420)\s*(?:mm|er)?\b|\b(120|140|240|280|360|420)\s*(?:mm|er)?\s*(?:aio|wasserkühlung|radiator|wakü)\b");

fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

pub fn find_cases(doc: &Doc) -> Vec<Cand> {
    let mut out = Vec::new();
    for m in CASE.find_iter(&doc.text) {
        let model = tidy(m.as_str());
        let label = format!("Gehäuse {}", title_words(&model));
        // "Aerocool Kompaktgehäuse" ist kein Modell: ohne Ziffer nur bekannte Serien als genaues Modell werten
        let named_series = ["meshify", "define", "north", "torrent", "ridge", "terra", "pop", "era", "hyperion", "helios", "meshlicious", "dynamic", "lancool", "evolv", "enthoo", "eclipse"];
        let partial = !model.chars().any(|c| c.is_ascii_digit()) && !named_series.iter().any(|s| model.contains(s));
        let attrs = Attrs { model: Some(model.clone()), partial, ..Default::default() };
        let mut c = Cand::new(doc, Part::new(Category::Case, format!("case:{}", model.replace(' ', "-")), label, attrs), m.start(), m.end());
        if doc.label_at(m.start()) == Some(Label::Cat(Category::Case)) {
            c.score += 3.0;
        }
        out.push(c);
    }
    if out.is_empty() {
        // "Gehäuse: Sharkoon XY" mit unbekanntem Modell -> Marke + 2 Wörter
        for (i, seg) in doc.segs.iter().enumerate() {
            if seg.label != Some(Label::Cat(Category::Case)) {
                continue;
            }
            let st = &doc.text[seg.start..seg.end];
            if st.contains("lüfter") || st.contains("fan") || st.contains("kühl") {
                continue;
            }
            if let Some(b) = CASE_BRAND.find(st) {
                let rest: Vec<&str> = st[b.start()..]
                    .split_whitespace()
                    .take_while(|w| !matches!(*w, "und" | "mit" | "in" | "inkl." | "inklusive" | "schwarz" | "weiß" | "weiss" | "tower"))
                    .take(3)
                    .collect();
                let model = tidy(&rest.join(" "));
                if model.split_whitespace().count() >= 2 {
                    let attrs = Attrs { model: Some(model.clone()), partial: true, ..Default::default() };
                    let pos = seg.start + b.start();
                    let _ = i;
                    out.push(Cand::new(doc, Part::new(Category::Case, format!("case:{}", model.replace(' ', "-")), format!("Gehäuse {}", title_words(&model)), attrs), pos, pos + b.len()));
                }
            }
        }
    }
    out
}

pub fn find_coolers(doc: &Doc) -> Vec<Cand> {
    let mut out = Vec::new();
    for m in COOLER.find_iter(&doc.text) {
        let model = tidy(m.as_str());
        let aio = model.contains("loop") || model.contains("liquid") || model.contains("kraken") || model.contains("galahad")
            || model.contains("coreliquid") || model.contains("ryujin") || model.contains("ryuo") || CORSAIR_AIO.is_match(&model)
            || model.contains("ls") && model.contains("deepcool");
        let attrs = Attrs { model: Some(model.clone()), family: Some(if aio { "aio".into() } else { "luft".into() }), ..Default::default() };
        let label = format!("{} {}", if aio { "AIO-Wasserkühlung" } else { "CPU-Kühler" }, title_words(&model));
        out.push(Cand::new(doc, Part::new(Category::Cooler, format!("cooler:{}", model.replace(' ', "-")), label, attrs), m.start(), m.end()));
    }
    if out.is_empty() {
        if let Some(c) = AIO_GENERIC.captures(&doc.text) {
            let m = c.get(0).unwrap();
            let size = c.get(1).or(c.get(2)).unwrap().as_str().to_string();
            let attrs = Attrs { model: Some(format!("aio {size}")), family: Some("aio".into()), partial: true, ..Default::default() };
            out.push(Cand::new(
                doc,
                Part::new(Category::Cooler, format!("cooler:aio-{size}"), format!("AIO-Wasserkühlung {size} mm"), attrs),
                m.start(),
                m.end(),
            ));
        }
    }
    out
}

pub fn title_words(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            if w.chars().any(|c| c.is_ascii_digit()) || w.len() <= 3 {
                w.to_uppercase()
            } else {
                crate::extract::cap(w)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ------------------------------------------------------------------ Hinweise

static WANTED: LazyLock<Regex> = re!(r"^\s*(suche|gesucht|ankauf|kaufe|wir kaufen|ich kaufe|biete geld)\b|\bsuche\b|\bgesucht\b|\bankauf\b");
static TRADE: LazyLock<Regex> = re!(r"\btausch(e|en)?\b|\bnur tausch|\btausche gegen");
/// Nur ausdrückliche Defekt-Aussagen ("defekt", "startet nicht" …), keine Vermutungen wie "für Bastler".
static DEFECT: LazyLock<Regex> = re!(
    r"defekt|kaputt|funktioniert (leider |derzeit |aktuell |nicht mehr )?nicht|startet nicht|bootet nicht|fährt nicht (mehr )?hoch|geht nicht (mehr )?an|kein bild|nicht (mehr )?funktionsfähig|ohne funktion|wasserschaden|brandschaden"
);
/// Satz beschreibt einen behobenen Fehler oder ist ein Haftungsausschluss
static RESOLVED: LazyLock<Regex> = re!(
    r"behoben|gelöst|repariert|beseitigt|ausgetauscht|ersetzt|getauscht|vergangenheit|früher|hatte|\bwar\b|waren|gewesen|neu gekauft|gewährleistung|haftung|garantie|rücknahme|rückgabe|übernehme ich keine|ausschluss"
);
static PC_TITLE: LazyLock<Regex> = re!(
    r"\b(pc|pcs|computer|rechner|workstation|desktop|komplettsystem|komplett[\s-]?pc|optiplex|thinkcentre|thinkstation|elitedesk|prodesk|esprimo|celsius|precision|vostro|gamer|gaming[\s-]?pc|mini[\s-]?pc|htpc|server|system|setup)\b"
);
static INTEGRATED: LazyLock<Regex> = re!(
    r"\b(imac|mac\s?mini|mac\s?studio|mac\s?pro|macbook|all[\s-]in[\s-]one[\s-]?pc|aio[\s-]pc|surface|raspberry|thin\s?client|notebook|laptop|tablet|chromebook|nuc|touch[\s-]?panel|panel[\s-]?pc|kassensystem|playstation|xbox|steam\s?deck|nas)\b"
);
static BUNDLE: LazyLock<Regex> = re!(r"bundle|aufrüst|aufruest|\bkit\b|\bset\b|kombi|paket|\+\s*(cpu|ram|prozessor|mainboard)");
static MULTI: LazyLock<Regex> = re!(r"\b([2-9]|zwei|drei|vier|fünf)\s*(x\s*)?(pcs|rechner|computer|stück|gaming\s?pcs|geräte)\b|\bkonvolut\b|\bposten\b|\bsammlung\b");
/// "x2" / "X 2" als Mengenangabe – aber nicht "4 x 8 GB"
static TIMES_N: LazyLock<Regex> = re!(r"(\d\s*)?\bx\s?([2-9])\b(\s*(gb|tb|g\b|mb))?");
static EXTRAS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    vec![
        ("Monitor", Regex::new(r"\b(monitor|bildschirm|display)\b").unwrap()),
        ("Tastatur", Regex::new(r"\btastatur\b").unwrap()),
        ("Maus", Regex::new(r"\bmaus\b|\bmouse\b").unwrap()),
        ("Headset", Regex::new(r"\bheadset\b|kopfhörer").unwrap()),
        ("Lautsprecher", Regex::new(r"\blautsprecher\b|\bboxen\b|soundbar").unwrap()),
        ("Windows-Lizenz", Regex::new(r"windows\s*1[01]\s*(pro|home)?\s*(lizenz|key|aktiviert|vollversion)|lizenz\s*(für\s*)?windows|\bwin\s*1[01]\s*(pro|home)?\b").unwrap()),
        ("WLAN", Regex::new(r"\bwlan\b|\bwifi\b|wi-fi").unwrap()),
        ("Controller", Regex::new(r"\bcontroller\b|gamepad").unwrap()),
    ]
});

/// Leerer Karton oder nur Verpackung: verkauft wird nicht das Teil
const NUR_VERPACKUNG: [&str; 12] = [
    "leerkarton", "leere ovp", "leere verpackung", "leerer karton", "nur ovp", "nur karton", "nur verpackung", "nur die ovp",
    "nur die verpackung", "ovp ohne", "karton ohne", "verpackung ohne",
];
/// Teile eines Teils: allein verkauft Zubehör, mit "mit", "inkl." oder "+" davor gehören sie zum Teil
const TEIL_ZUBEHOER: [&str; 11] = ["kühler", "backplate", "wasserkühler", "waterblock", "wasserblock", "kühlblock", "halterung", "stütze", "riser", "bracket", "kühlkörper"];

/// Verkauft der Titel nur Zubehör zu einem Teil? Dann der Grund, etwa "Leerkarton" oder "Kühler".
pub fn nur_zubehoer(titel: &str) -> Option<String> {
    if let Some(w) = NUR_VERPACKUNG.iter().find(|w| titel.contains(**w)) {
        return Some(if w.contains("karton") { "Leerkarton".into() } else { "nur Verpackung".into() });
    }
    for w in TEIL_ZUBEHOER {
        for (i, _) in titel.match_indices(w) {
            let davor: String = titel[..i].chars().rev().take(30).collect::<Vec<_>>().into_iter().rev().collect();
            let gehoert_dazu = ["mit ", "inkl", "+", " und ", "samt ", "incl", "plus "].iter().any(|x| davor.contains(x));
            if !gehoert_dazu {
                let mut grund = w.to_string();
                if let Some(c) = grund.get_mut(0..1) {
                    c.make_ascii_uppercase();
                }
                return Some(grund);
            }
        }
    }
    None
}

/// Originalverpackung, Rechnung, Restgarantie. "Keine Garantie" steht in fast jeder Privatanzeige,
/// deshalb bei Garantie nur eindeutige Wendungen.
const BELEGE: [(&str, &[&str]); 3] = [
    ("OVP", &["ovp", "originalverpackung", "original verpackung", "originalkarton"]),
    ("Rechnung", &["rechnung", "kaufbeleg", "kaufquittung"]),
    ("Garantie", &["restgarantie", "garantie bis", "noch garantie", "garantie noch", "herstellergarantie", "garantie vorhanden"]),
];

/// Kommt das Wort als Wortanfang vor, ohne "ohne", "kein" oder "nicht" kurz davor?
fn belegt(text: &str, wort: &str) -> bool {
    text.match_indices(wort).any(|(i, _)| {
        let davor = &text[..i];
        let wortanfang = davor.chars().last().is_none_or(|c| !c.is_alphanumeric());
        let nah: String = davor.chars().rev().take(14).collect::<Vec<_>>().into_iter().rev().collect();
        wortanfang && !["ohne", "kein", "nicht"].iter().any(|n| nah.contains(n))
    })
}

/// Wörter, die nach "ohne"/"kein" eine Kategorie bezeichnen.
fn absent_category(word: &str) -> Option<Category> {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '.');
    Some(match w {
        _ if w.contains("kühl") || w.contains("lüfter") || w == "aio" => Category::Cooler,
        "cpu" | "prozessor" | "cpus" => Category::Cpu,
        _ if w.starts_with("grafikkarte") || w == "gpu" || w == "graka" || w == "dedizierte" => Category::Gpu,
        "ram" | "arbeitsspeicher" | "speicherriegel" => Category::Ram,
        _ if w.starts_with("festplatte") || w == "ssd" || w == "hdd" || w.starts_with("speichermedi") || w == "m.2" || w == "nvme" || w == "datenträger" => Category::Storage,
        "netzteil" | "nt" | "psu" => Category::Psu,
        "mainboard" | "motherboard" | "board" => Category::Mainboard,
        "gehäuse" => Category::Case,
        _ => return None,
    })
}

static OHNE: LazyLock<Regex> = re!(r"\b(ohne|kein|keine|keinen|exklusive|exkl\.?|abzüglich)\s+((?:\S+\s+){0,2}?)(\S+)");
static FEHLT: LazyLock<Regex> = re!(
    r"\b(cpu|prozessor|grafikkarte|gpu|graka|ram|arbeitsspeicher|festplatte|ssd|hdd|netzteil|mainboard|gehäuse)\b[^\n.,]{0,25}?\b(fehlt|fehlen|nicht\s+(?:mehr\s+)?(?:enthalten|dabei|inklusive|inbegriffen|vorhanden|verbaut|im\s+lieferumfang|im\s+preis)|ausgebaut|separat|wurde\s+verkauft|bereits\s+verkauft|wird\s+nicht\s+mitverkauft|gehört\s+nicht\s+dazu)"
);

/// Anzeigename für Komplettgeräte ("imac" -> "iMac")
fn device_name(w: &str) -> String {
    let w = w.replace(['-', ' '], "");
    match w.as_str() {
        "imac" => "iMac".into(),
        "macmini" => "Mac mini".into(),
        "macstudio" => "Mac Studio".into(),
        "macpro" => "Mac Pro".into(),
        "macbook" => "MacBook".into(),
        "allinonepc" | "aiopc" => "All-in-One-PC".into(),
        "nuc" | "nas" => w.to_uppercase(),
        "thinclient" => "Thin Client".into(),
        "touchpanel" | "panelpc" => "Panel-PC".into(),
        "steamdeck" => "Steam Deck".into(),
        "playstation" => "PlayStation".into(),
        other => crate::extract::cap(other),
    }
}

/// Position des ersten Komplett-PC-Worts im (normalisierten) Text.
pub fn pc_word_pos(t: &str) -> Option<usize> {
    PC_TITLE.find(t).map(|m| m.start())
}

/// Kurzer Ausschnitt um eine Fundstelle, an Wortgrenzen ("Lüfter defekt").
fn short_context(doc: &Doc, start: usize, end: usize) -> String {
    let before = doc.before(start, 24);
    let before = before.split_once(' ').filter(|_| before.len() >= 24).map(|(_, r)| r).unwrap_or(before);
    let after = doc.after(end, 16);
    let after = after.rsplit_once(' ').filter(|_| after.len() >= 16).map(|(l, _)| l).unwrap_or(after);
    format!("{}{}{}", before, &doc.text[start..end], after).trim().trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

fn sentence_at(t: &str, pos: usize) -> &str {
    let s = t[..pos].rfind(['.', '!', '?', '\n']).map(|i| i + 1).unwrap_or(0);
    let e = t[pos..].find(['.', '!', '?', '\n']).map(|i| pos + i).unwrap_or(t.len());
    &t[s..e]
}

pub fn flags(title: &Doc, desc: &Doc) -> Flags {
    let tt = &title.text;
    let full = format!("{}\n{}", title.text, desc.text);
    let mut f = Flags { wanted: WANTED.is_match(tt), trade: TRADE.is_match(tt), pc_title: PC_TITLE.is_match(tt), ..Default::default() };

    for doc in [title, desc] {
        for m in DEFECT.find_iter(&doc.text) {
            if negated(doc, m.start()) || (!doc.is_title && RESOLVED.is_match(sentence_at(&doc.text, m.start()))) {
                continue;
            }
            f.defect = true;
            if f.defect_hint.is_none() {
                f.defect_hint = Some(short_context(doc, m.start(), m.end()));
            }
        }
    }
    for doc in [title, desc] {
        for c in OHNE.captures_iter(&doc.text) {
            let words: Vec<&str> = c[2].split_whitespace().chain(std::iter::once(&c[3])).collect();
            // "ohne CPU-Kühler" ist der Kühler, nicht die CPU
            if let Some(cat) = words.iter().rev().find_map(|w| absent_category(w)) {
                let joined = words.join(" ");
                let cat = if (joined.contains("cpu-kühler") || joined.contains("cpu kühler") || joined.contains("cpu-lüfter")) && cat == Category::Cpu {
                    Category::Cooler
                } else {
                    cat
                };
                // "ohne Probleme mit der Grafikkarte" o.ä. vermeiden: Kategorie-Wort muss nah folgen
                if words.len() <= 3 && !f.absent.contains(&cat) {
                    f.absent.push(cat);
                }
            }
        }
        for c in FEHLT.captures_iter(&doc.text) {
            if let Some(cat) = absent_category(&c[1]) {
                if !f.absent.contains(&cat) {
                    f.absent.push(cat);
                }
            }
        }
    }
    for (name, rx) in EXTRAS.iter() {
        if rx.is_match(&full) {
            f.extras.push(name.to_string());
        }
    }
    // Verpackung und Belege: beim Weiterverkauf einzelner Teile bares Geld wert. Verneinungen zählen nicht
    for (name, woerter) in BELEGE {
        if woerter.iter().any(|w| belegt(&full, w)) {
            f.extras.push(name.to_string());
        }
    }
    f.zubehoer = nur_zubehoer(tt);
    if let Some(m) = INTEGRATED.find(tt) {
        f.integrated = true;
        f.integrated_reason = Some(device_name(m.as_str()));
    }
    f.bundle = BUNDLE.is_match(tt);
    let times_n = TIMES_N.captures_iter(tt).any(|c| c.get(1).is_none() && c.get(3).is_none());
    f.multi = MULTI.is_match(tt) || times_n || (desc.text.contains("pc 1") && desc.text.contains("pc 2"));
    f
}
