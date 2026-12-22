//! Textnormalisierung und Zerlegung in Segmente (Zeilen / Aufzählungspunkte) mit Feld-Labels.

use crate::model::Category;
use regex::Regex;
use std::sync::LazyLock;

/// Kleinschreibung, einheitliche Sonderzeichen, Leerraum zusammenfassen. Zeilenumbrüche bleiben.
pub fn normalize(raw: &str) -> String {
    let mut s = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let mapped: &str = match ch {
            '×' | '✕' | '✖' => "x",
            '–' | '—' | '−' | '‑' | '‒' => "-",
            '″' | '“' | '”' | '„' | '«' | '»' => "\"",
            '’' | '‘' | '´' | '`' => "'",
            '\u{a0}' | '\u{2009}' | '\u{202f}' | '\t' => " ",
            '®' | '™' | '©' => "",
            '•' | '●' | '▪' | '■' | '◆' | '►' | '▶' | '➤' | '➔' | '→' | '✓' | '✔' | '☑' | '✅' | '🔹' | '🔸' | '⭐' | '💥' => "\n",
            '\r' => "",
            _ => "",
        };
        if mapped.is_empty() && !matches!(ch, '®' | '™' | '©' | '\r') {
            for lc in ch.to_lowercase() {
                s.push(lc);
            }
        } else {
            s.push_str(mapped);
        }
    }
    let s = s.replace("(r)", "").replace("(tm)", "");
    static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ ]{2,}").unwrap());
    WS.replace_all(&s, " ").into_owned()
}

/// Rückt einen Byte-Index auf die nächste Zeichengrenze zurück.
pub fn floor_cb(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn ceil_cb(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    Cat(Category),
    /// "Speicher:" – RAM oder SSD, Inhalt entscheidet
    Speicher,
    /// Überschriften wie "Optional", "Upgrades", "Neupreis" – Inhalt ist kein Lieferumfang
    Option,
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub start: usize,
    pub end: usize,
    pub label: Option<Label>,
    /// Segment liegt unter einer Überschrift wie "Optionale Upgrades:"
    pub optional_block: bool,
}

/// Ein normalisierter Text (Titel oder Beschreibung) mit Segmenten.
pub struct Doc {
    pub text: String,
    pub segs: Vec<Segment>,
    pub is_title: bool,
}

static LABEL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)^[-\s*>·:\#~+]*(?:\d{1,2}[.)]\s*)?(?:\*\*)?
        (cpu[\s-]?kühler|cpu[\s-]?kühlung|cpu[\s-]?lüfter|cpu[\s-]?fan|prozessorkühler|wasserkühlung|aio|kühler|kühlung
        |cpu|prozessor|processor|prozesor|proz
        |grafikkarten?|grafikchip|grafik|graka|gpu|videokarte|vga
        |arbeitsspeicher|ram[\s-]?speicher|ram|memory|speicher\s*\(ram\)
        |festplatten?|ssds?|hdds?|nvme|m\.2|massenspeicher|datenspeicher|speicherplatz|laufwerke?|speicher
        |mainboard|motherboard|mobo|hauptplatine|board
        |netzteil|psu|stromversorgung|power\s*supply|nt
        |gehäuse|case|tower
        |optional\w*|upgrades?|aufrüstoptionen|extras?\s*gegen\s*aufpreis|neupreis\w*|np|zubehör\s*gegen\s*aufpreis)
        (?:\*\*)?\s*(?:[:=]|-\s|\s)",
    )
    .unwrap()
});

fn label_from_word(w: &str) -> Option<Label> {
    let w = w.trim();
    Some(match w {
        _ if w.contains("kühl") || w.contains("lüfter") || w.contains("fan") || w == "aio" => Label::Cat(Category::Cooler),
        "cpu" | "prozessor" | "processor" | "prozesor" | "proz" => Label::Cat(Category::Cpu),
        _ if w.starts_with("grafik") || w == "graka" || w == "gpu" || w == "videokarte" || w == "vga" => {
            Label::Cat(Category::Gpu)
        }
        _ if w.starts_with("arbeitsspeicher") || w.starts_with("ram") || w == "memory" || w.starts_with("speicher (") => {
            Label::Cat(Category::Ram)
        }
        "speicher" => Label::Speicher,
        _ if w.starts_with("festplatte")
            || w.starts_with("ssd")
            || w.starts_with("hdd")
            || w == "nvme"
            || w == "m.2"
            || w.starts_with("massen")
            || w.starts_with("daten")
            || w.starts_with("speicherplatz")
            || w.starts_with("laufwerk") =>
        {
            Label::Cat(Category::Storage)
        }
        "mainboard" | "motherboard" | "mobo" | "hauptplatine" | "board" => Label::Cat(Category::Mainboard),
        "netzteil" | "psu" | "stromversorgung" | "nt" => Label::Cat(Category::Psu),
        _ if w.starts_with("power") => Label::Cat(Category::Psu),
        "gehäuse" | "case" | "tower" => Label::Cat(Category::Case),
        _ if w.starts_with("optional")
            || w.starts_with("upgrade")
            || w.starts_with("aufrüst")
            || w.starts_with("extra")
            || w.starts_with("neupreis")
            || w == "np"
            || w.starts_with("zubehör") =>
        {
            Label::Option
        }
        _ => return None,
    })
}

static OPTION_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"aufpreis|optional|auf wunsch|wahlweise|upgrade-?möglichkeit|upgrade-?option|aufrüstoption|kann (gegen|auf wunsch)|gegen\s+\d+\s*€").unwrap()
});

static SPLIT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\n|\s\|\s?|\|\s|\||;|\s-\s|\s/\s|\s\+\s|\s{0,1}\*\s|\s#\s").unwrap());

impl Doc {
    pub fn new(raw: &str, is_title: bool) -> Doc {
        let text = normalize(raw);
        let mut segs = Vec::new();
        let mut last = 0;
        let mut cuts: Vec<(usize, usize)> = SPLIT_RE.find_iter(&text).map(|m| (m.start(), m.end())).collect();
        cuts.push((text.len(), text.len()));
        for (s, e) in cuts {
            if s > last {
                let seg_text = &text[last..s];
                if !seg_text.trim().is_empty() {
                    segs.push(Segment { start: last, end: s, label: None, optional_block: false });
                }
            }
            last = e;
        }
        // Labels erkennen; ein Segment, das nur aus einem Label besteht, gibt es an das nächste weiter.
        let mut carry: Option<Label> = None;
        let mut optional_block = false;
        for i in 0..segs.len() {
            let st = text[segs[i].start..segs[i].end].to_string();
            let mut label = None;
            if let Some(c) = LABEL_RE.captures(&st) {
                let w = c.get(1).unwrap().as_str();
                label = label_from_word(w);
                // Label ohne Inhalt ("Grafikkarte:") -> nächstes Segment
                let rest = st[c.get(0).unwrap().end()..].trim();
                let header = rest.is_empty()
                    || rest == ":"
                    || (label == Some(Label::Option) && rest.ends_with(':') && rest.split_whitespace().count() <= 3);
                if header {
                    if label == Some(Label::Option) {
                        optional_block = true;
                    } else {
                        carry = label;
                    }
                    segs[i].label = label;
                    continue;
                }
            }
            if label.is_none() {
                label = carry.take();
            } else {
                carry = None;
            }
            if let Some(Label::Option) = label {
                segs[i].optional_block = true;
            }
            // Eine neue Feld-Zeile beendet einen Optionsblock
            if matches!(label, Some(Label::Cat(_)) | Some(Label::Speicher)) {
                optional_block = false;
            }
            segs[i].label = label;
            segs[i].optional_block |= optional_block;
            // Zeilen ohne Feld-Label, die Optionen beschreiben ("1 TB statt 500 GB gegen Aufpreis")
            if !matches!(label, Some(Label::Cat(_))) && OPTION_LINE.is_match(&st) {
                segs[i].optional_block = true;
            }
        }
        Doc { text, segs, is_title }
    }

    pub fn seg_index(&self, pos: usize) -> Option<usize> {
        self.segs.iter().position(|s| s.start <= pos && pos < s.end.max(s.start + 1))
    }

    pub fn seg(&self, pos: usize) -> Option<&Segment> {
        self.seg_index(pos).map(|i| &self.segs[i])
    }

    pub fn seg_text(&self, pos: usize) -> &str {
        match self.seg(pos) {
            Some(s) => &self.text[s.start..s.end],
            None => "",
        }
    }

    pub fn seg_bounds(&self, pos: usize) -> (usize, usize) {
        match self.seg(pos) {
            Some(s) => (s.start, s.end),
            None => (pos, pos),
        }
    }

    pub fn label_at(&self, pos: usize) -> Option<Label> {
        self.seg(pos).and_then(|s| s.label)
    }

    pub fn optional_at(&self, pos: usize) -> bool {
        self.seg(pos).map(|s| s.optional_block).unwrap_or(false)
    }

    /// Text vor `pos` innerhalb des Segments, höchstens `n` Bytes.
    pub fn before(&self, pos: usize, n: usize) -> &str {
        let (s, _) = self.seg_bounds(pos);
        let from = floor_cb(&self.text, pos.saturating_sub(n).max(s));
        &self.text[from..pos]
    }

    /// Text nach `end` innerhalb des Segments, höchstens `n` Bytes.
    pub fn after(&self, end: usize, n: usize) -> &str {
        let (_, e) = self.seg_bounds(end.saturating_sub(1));
        let to = ceil_cb(&self.text, (end + n).min(e.max(end)));
        &self.text[end.min(to)..to]
    }

    /// Teilsatz (durch Komma getrennt) um `pos`.
    pub fn clause_bounds(&self, pos: usize) -> (usize, usize) {
        let (s, e) = self.seg_bounds(pos);
        let seg = &self.text[s..e];
        let rel = pos - s;
        let mut cs = 0;
        let mut ce = seg.len();
        for (i, _) in seg.match_indices(", ") {
            if i < rel {
                cs = i + 2;
            } else {
                ce = i;
                break;
            }
        }
        (s + cs, s + ce)
    }

    /// Kurzer Ausschnitt für die Anzeige ("woher stammt die Erkennung").
    pub fn snippet(&self, pos: usize) -> String {
        let t = self.seg_text(pos).trim();
        if t.chars().count() > 90 {
            let rel = pos.saturating_sub(self.seg_bounds(pos).0);
            let from = floor_cb(t, rel.saturating_sub(30));
            let to = ceil_cb(t, (from + 90).min(t.len()));
            format!("…{}…", &t[from..to])
        } else {
            t.to_string()
        }
    }
}

/// Liegt vor der Fundstelle ein Hinweis, dass das Teil NICHT verkauft wird (Upgrade, früher, Suche …)?
static UPGRADE_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(aufrüstbar|aufrüsten|aufrüstung|upgrade|nachrüst|bis zu|bis max|unterstützt|kompatibel|passt|reicht für|reicht locker|reicht auch für|ausreichend für|geeignet für|für eine|statt|anstelle|anstatt|ersetzt|ersetzt durch|getauscht gegen|vorher|früher|ehemals|ursprünglich|vorherige|alte|alten|suche|gesucht|tausche gegen|tausch gegen|wahlweise|optional|empfohlen|empfehle|vergleichbar mit|leistung wie|wie eine|schneller als|besser als|ähnlich|zukünftig|später)[^\n]{0,28}$",
    )
    .unwrap()
});
static UPGRADE_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[^\n\d]{0,30}?(gegen aufpreis|aufpreis|optional|auf wunsch|auf anfrage|wahlweise|nachrüstbar|möglich\b|verbaubar|einbaubar|nicht enthalten|nicht dabei|fehlt|ausgebaut|separat|nicht im lieferumfang|nicht im preis|wurde verkauft|bereits verkauft)").unwrap()
});

pub fn upgrade_context(doc: &Doc, start: usize, end: usize) -> bool {
    UPGRADE_BEFORE.is_match(doc.before(start, 48)) || UPGRADE_AFTER.is_match(doc.after(end, 40))
}

/// Verneinung direkt davor ("kein Defekt", "nicht defekt", "ohne Mängel").
static NEG_BEFORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(nicht|kein|keine|keinen|keinerlei|ohne|nichts|null|frei von|weder)\s*(\S+\s*){0,2}$").unwrap());

pub fn negated(doc: &Doc, start: usize) -> bool {
    NEG_BEFORE.is_match(doc.before(start, 30))
}

pub fn contains_any(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_and_labels() {
        let d = Doc::new("Gaming PC\nCPU: Ryzen 5 3600 | Grafikkarte: RTX 3060\nArbeitsspeicher:\n16 GB DDR4", false);
        let labels: Vec<_> = d.segs.iter().map(|s| (d.text[s.start..s.end].trim().to_string(), s.label)).collect();
        assert_eq!(labels[1].1, Some(Label::Cat(Category::Cpu)));
        assert_eq!(labels[2].1, Some(Label::Cat(Category::Gpu)));
        assert_eq!(labels[4].1, Some(Label::Cat(Category::Ram)));
    }

    #[test]
    fn optional_block() {
        let d = Doc::new("Festplatte: 500 GB\nOptionale Upgrades:\n1 TB statt 500 GB\nNetzteil: 500W", false);
        let p = d.text.find("1 tb").unwrap();
        assert!(d.optional_at(p));
        let q = d.text.find("500w").unwrap();
        assert!(!d.optional_at(q));
    }

    #[test]
    fn normalize_chars() {
        assert_eq!(normalize("2 × 8 GB – DDR4™"), "2 x 8 gb - ddr4");
    }
}
