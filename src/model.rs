//! Gemeinsame Datentypen.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Category {
    Cpu,
    Gpu,
    Ram,
    Storage,
    Mainboard,
    Psu,
    Case,
    Cooler,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Category::Cpu,
        Category::Gpu,
        Category::Ram,
        Category::Storage,
        Category::Mainboard,
        Category::Psu,
        Category::Case,
        Category::Cooler,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Category::Cpu => "Prozessor",
            Category::Gpu => "Grafikkarte",
            Category::Ram => "Arbeitsspeicher",
            Category::Storage => "Speicher",
            Category::Mainboard => "Mainboard",
            Category::Psu => "Netzteil",
            Category::Case => "Gehäuse",
            Category::Cooler => "CPU-Kühler",
        }
    }

    pub fn short(&self) -> &'static str {
        match self {
            Category::Cpu => "CPU",
            Category::Gpu => "GPU",
            Category::Ram => "RAM",
            Category::Storage => "SSD/HDD",
            Category::Mainboard => "Board",
            Category::Psu => "Netzteil",
            Category::Case => "Gehäuse",
            Category::Cooler => "Kühler",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RamKind {
    Ddr2,
    Ddr3,
    Ddr4,
    Ddr5,
}

impl RamKind {
    pub fn from_digit(d: u32) -> Option<RamKind> {
        match d {
            2 => Some(RamKind::Ddr2),
            3 => Some(RamKind::Ddr3),
            4 => Some(RamKind::Ddr4),
            5 => Some(RamKind::Ddr5),
            _ => None,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            RamKind::Ddr2 => "DDR2",
            RamKind::Ddr3 => "DDR3",
            RamKind::Ddr4 => "DDR4",
            RamKind::Ddr5 => "DDR5",
        }
    }
    pub fn lower(&self) -> &'static str {
        match self {
            RamKind::Ddr2 => "ddr2",
            RamKind::Ddr3 => "ddr3",
            RamKind::Ddr4 => "ddr4",
            RamKind::Ddr5 => "ddr5",
        }
    }
    /// Typ aus Taktfrequenz ableiten (MHz bzw. MT/s).
    pub fn from_mhz(mhz: u32) -> Option<RamKind> {
        match mhz {
            533..=1066 => Some(RamKind::Ddr2),
            1067..=2000 => Some(RamKind::Ddr3),
            2133..=4799 => Some(RamKind::Ddr4),
            4800..=9600 => Some(RamKind::Ddr5),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StorageKind {
    Nvme,
    Ssd,
    Hdd,
}

impl StorageKind {
    pub fn name(&self) -> &'static str {
        match self {
            StorageKind::Nvme => "NVMe-SSD",
            StorageKind::Ssd => "SATA-SSD",
            StorageKind::Hdd => "HDD",
        }
    }
}

/// Strukturierte Eigenschaften eines erkannten Teils (je nach Kategorie befüllt).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attrs {
    pub brand: Option<String>,
    pub family: Option<String>,
    pub tier: Option<u8>,
    pub gen: Option<u16>,
    pub series: Option<u16>,
    pub model: Option<String>,
    pub suffix: Option<String>,
    pub mobile: bool,
    pub vram: Option<u32>,
    pub gb: Option<u32>,
    pub ram_kind: Option<RamKind>,
    pub ram_kind_inferred: bool,
    pub mhz: Option<u32>,
    pub modules: Option<(u32, u32)>,
    pub sodimm: bool,
    pub storage_kind: Option<StorageKind>,
    pub chipset: Option<String>,
    pub socket: Option<String>,
    pub watt: Option<u32>,
    pub rating: Option<String>,
    /// Modell nicht exakt bekannt (z.B. "i5 8. Gen")
    pub partial: bool,
    /// ohne Schlüsselwort aus einer Aufzählung erraten (z.B. "| 16GB |")
    pub guessed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub category: Category,
    /// eindeutiger Schlüssel, z.B. "nvidia:rtx-3070" oder "ram:ddr4:16"
    pub key: String,
    pub label: String,
    pub attrs: Attrs,
    /// Textstelle, aus der das Teil erkannt wurde
    pub evidence: String,
    pub pos: usize,
    pub from_title: bool,
}

impl Part {
    pub fn new(category: Category, key: impl Into<String>, label: impl Into<String>, attrs: Attrs) -> Part {
        Part { category, key: key.into(), label: label.into(), attrs, evidence: String::new(), pos: 0, from_title: false }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flags {
    pub wanted: bool,
    pub trade: bool,
    pub defect: bool,
    pub defect_hint: Option<String>,
    /// ausdrücklich nicht enthaltene Teile ("ohne Grafikkarte")
    pub absent: Vec<Category>,
    pub extras: Vec<String>,
    pub complete_pc: bool,
    pub bundle: bool,
    pub integrated: bool,
    pub integrated_reason: Option<String>,
    /// Nur Zubehör zu einem Teil, etwa Leerkarton oder Kühler einer Grafikkarte: Der Titel nennt das Modell, verkauft wird es nicht
    pub zubehoer: Option<String>,
    pub multi: bool,
    pub igpu: bool,
    pub pc_title: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extraction {
    pub parts: Vec<Part>,
    pub flags: Flags,
}

impl Extraction {
    pub fn first(&self, c: Category) -> Option<&Part> {
        self.parts.iter().find(|p| p.category == c)
    }
    pub fn all(&self, c: Category) -> impl Iterator<Item = &Part> {
        self.parts.iter().filter(move |p| p.category == c)
    }
    pub fn has(&self, c: Category) -> bool {
        self.first(c).is_some()
    }
}
