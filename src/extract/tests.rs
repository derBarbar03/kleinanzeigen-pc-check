use super::extract;
use crate::model::{Category, RamKind, StorageKind};

fn key(title: &str, desc: &str, cat: Category) -> Option<String> {
    extract(title, desc).first(cat).map(|p| p.key.clone())
}

#[test]
fn single_parts() {
    let cases = [
        ("Intel Core i5-12400F", Category::Cpu, "intel:i5-12400"),
        ("i7 4790k", Category::Cpu, "intel:i7-4790k"),
        ("i9-13900KF", Category::Cpu, "intel:i9-13900k"),
        ("Core Ultra 7 265K", Category::Cpu, "intel:ultra-7-265k"),
        ("AMD Ryzen 7 5800X3D", Category::Cpu, "amd:ryzen-7-5800x3d"),
        ("R5 3600", Category::Cpu, "amd:ryzen-5-3600"),
        ("Prozessor: 7800X3D", Category::Cpu, "amd:ryzen-7-7800x3d"),
        ("Ryzen 5 7500F", Category::Cpu, "amd:ryzen-5-7500"),
        ("Ryzen 7 9850X3D", Category::Cpu, "amd:ryzen-7-9850x3d"),
        ("Xeon E3-1231 v3", Category::Cpu, "intel:xeon-e3-1231-v3"),
        ("Intel Core i5-1135G7", Category::Cpu, "intel:i5-1135g7"),
        ("Intel N100 Mini PC", Category::Cpu, "intel:n100"),
        ("RTX 3060 Ti", Category::Gpu, "nvidia:rtx-3060-ti"),
        ("gtx1080ti", Category::Gpu, "nvidia:gtx-1080-ti"),
        ("RTX 4070 Ti Super", Category::Gpu, "nvidia:rtx-4070-ti-super"),
        ("RX 6700 XT", Category::Gpu, "amd:rx-6700-xt"),
        ("Radeon RX 7900 XTX", Category::Gpu, "amd:rx-7900-xtx"),
        ("Grafikkarte: Palit 3070 GamingPro", Category::Gpu, "nvidia:rtx-3070"),
        ("Intel Arc A770", Category::Gpu, "intel:arc-a770"),
        ("Quadro P2000", Category::Gpu, "nvidia:quadro-p2000"),
        ("NVIDIA RTX A2000 12GB", Category::Gpu, "nvidia:a2000"),
        ("MSI B550-A Pro", Category::Mainboard, "chipset:b550"),
        ("Asus TUF Z790-Plus", Category::Mainboard, "chipset:z790"),
        ("MSI Z170A Gaming M5", Category::Mainboard, "chipset:z170"),
        ("Gigabyte B650E Aorus", Category::Mainboard, "chipset:b650e"),
        ("Corsair RM750x", Category::Psu, "psu:750"),
        ("Netzteil: be quiet! Pure Power 11 600W", Category::Psu, "psu:600"),
        ("Gehäuse: Fractal Design Meshify C", Category::Case, "case:fractal-design-meshify-c"),
        ("Kühler: Noctua NH-D15", Category::Cooler, "cooler:noctua-nh-d15"),
        ("Arctic Liquid Freezer II 280", Category::Cooler, "cooler:arctic-liquid-freezer-ii-280"),
    ];
    for (text, cat, want) in cases {
        assert_eq!(key("", text, cat).as_deref(), Some(want), "{text}");
    }
}

#[test]
fn full_listing() {
    let e = extract(
        "Gaming PC",
        "CPU: Ryzen 5 5600X\nGrafikkarte: MSI RTX 3070 Gaming X Trio 8GB\nRAM: 16GB DDR4 3200MHz (2x8GB)\nSSD: 1TB NVMe Samsung 970 Evo Plus\nHDD: 2TB Seagate\nNetzteil: be quiet! Pure Power 11 600W 80+ Gold\nAufrüstbar bis RTX 4090, keine Defekte.",
    );
    assert_eq!(e.first(Category::Gpu).unwrap().key, "nvidia:rtx-3070");
    let ram = e.first(Category::Ram).unwrap();
    assert_eq!((ram.attrs.gb, ram.attrs.ram_kind, ram.attrs.mhz, ram.attrs.modules), (Some(16), Some(RamKind::Ddr4), Some(3200), Some((2, 8))));
    let psu = e.first(Category::Psu).unwrap();
    assert_eq!((psu.attrs.watt, psu.attrs.rating.as_deref()), (Some(600), Some("gold")));
    let mut st: Vec<_> = e.all(Category::Storage).map(|p| (p.attrs.storage_kind.unwrap(), p.attrs.gb.unwrap())).collect();
    st.sort_by_key(|x| x.1);
    assert_eq!(st, vec![(StorageKind::Nvme, 1000), (StorageKind::Hdd, 2000)]);
    assert!(!e.flags.defect);
    assert!(e.flags.complete_pc);
}

#[test]
fn vram_not_ram() {
    let e = extract("", "RTX 3060 12GB, 16GB RAM DDR4");
    assert_eq!(e.first(Category::Gpu).unwrap().attrs.vram, Some(12));
    assert_eq!(e.first(Category::Ram).unwrap().attrs.gb, Some(16));
}

#[test]
fn vram_before_gpu_and_long_ram_line() {
    let e = extract(
        "HighEnd PC RTX 5080 16GB",
        "16GB Gigabyte GeForce RTX 5080 Gaming OC\nAMD Ryzen 7 9850X3D\n32GB Corsair Vengeance RGB weiß DDR5-6000 DIMM Kit\n2TB Samsung 990 Pro M.2",
    );
    assert_eq!(e.first(Category::Cpu).unwrap().key, "amd:ryzen-7-9850x3d");
    let ram = e.first(Category::Ram).unwrap();
    assert_eq!((ram.attrs.gb, ram.attrs.ram_kind), (Some(32), Some(RamKind::Ddr5)));
    assert_eq!(e.first(Category::Gpu).unwrap().attrs.vram, Some(16));
}

#[test]
fn title_only_specs() {
    let e = extract("Gaming PC | i5-12400F | RX 6700 XT | 32GB | 1TB", "Siehe Titel");
    assert_eq!(e.first(Category::Ram).unwrap().attrs.gb, Some(32));
    assert_eq!(e.first(Category::Storage).unwrap().attrs.gb, Some(1000));
    assert_eq!(e.first(Category::Gpu).unwrap().attrs.vram, None);
}

#[test]
fn flags() {
    assert!(extract("Suche Gaming PC", "mit RTX 3060").flags.wanted);
    assert!(extract("PC", "startet nicht").flags.defect);
    assert!(!extract("PC", "Ideal für Bastler, ungetestet").flags.defect);
    assert!(!extract("PC", "nicht defekt, läuft super").flags.defect);
    assert!(!extract("PC", "Keine Defekte, keine Probleme").flags.defect);
    let e = extract("PC", "Ryzen 7 2700X, 32GB RAM, ohne Grafikkarte (RX 580 war früher drin)");
    assert!(e.first(Category::Gpu).is_none());
    assert!(e.flags.absent.contains(&Category::Gpu));
}

#[test]
fn upgrade_hint_ignored() {
    assert!(extract("PC", "i5 12400F, Netzteil reicht für RTX 4080").first(Category::Gpu).is_none());
    assert!(extract("PC", "i5 12400F, RTX 4070 gegen Aufpreis möglich").first(Category::Gpu).is_none());
}

#[test]
fn max_ram_ignored() {
    assert_eq!(extract("PC", "16 GB RAM, erweiterbar auf 64 GB").first(Category::Ram).unwrap().attrs.gb, Some(16));
}

#[test]
fn without_cooler_is_not_without_cpu() {
    let e = extract("Mainboard + CPU Bundle", "MSI Z170A, Intel Core i7-6700K. Ohne Arbeitsspeicher und ohne CPU-Kühler.");
    assert_eq!(e.first(Category::Cpu).unwrap().key, "intel:i7-6700k");
    assert!(e.flags.absent.contains(&Category::Ram));
    assert!(!e.flags.absent.contains(&Category::Cpu));
    assert!(!e.flags.complete_pc);
}

#[test]
fn upgrade_options_not_counted() {
    let e = extract(
        "Office PC",
        "Festplatte: 500 GB NVMe SSD\nOptionale Upgrades:\n* 1 TB NVMe SSD statt 500 GB für 40 € Aufpreis\nSchnelle 500 GB NVMe SSD",
    );
    let st: Vec<_> = e.all(Category::Storage).map(|p| (p.attrs.storage_kind.unwrap(), p.attrs.gb.unwrap())).collect();
    assert_eq!(st, vec![(StorageKind::Nvme, 500)]);
}

#[test]
fn partial_cpu() {
    let e = extract("Office PC", "Intel Core i5 der 8. Generation, 16GB RAM");
    let c = e.first(Category::Cpu).unwrap();
    assert!(c.attrs.partial);
    assert_eq!((c.attrs.tier, c.attrs.gen), (Some(5), Some(8)));
    assert_eq!(e.first(Category::Ram).unwrap().attrs.ram_kind, Some(RamKind::Ddr4));
}

#[test]
fn ram_type_from_speed_and_platform() {
    let e = extract("PC", "Ryzen 5 7600, 32GB RAM");
    assert_eq!(e.first(Category::Ram).unwrap().attrs.ram_kind, Some(RamKind::Ddr5));
    let e = extract("PC", "Arbeitsspeicher: 16 GB 3600 MHz");
    assert_eq!(e.first(Category::Ram).unwrap().attrs.ram_kind, Some(RamKind::Ddr4));
}

#[test]
fn integrated_and_mobile() {
    assert!(extract("Apple iMac 27 Zoll i7 64GB RAM", "").flags.integrated);
    assert!(extract("Mini PC", "Intel Core i5-1235U, 16GB").flags.integrated);
}

#[test]
fn times_sign_and_multiplier_storage() {
    assert_eq!(extract("PC", "Arbeitsspeicher: 16 GB G.Skill DDR4-3000 (2 × 8 GB)").first(Category::Ram).unwrap().attrs.gb, Some(16));
    let e = extract("PC", "Ryzen 5 3600, 2x 1TB SSD");
    assert_eq!(e.all(Category::Storage).count(), 2);
}

#[test]
fn label_on_next_line() {
    let e = extract("PC", "Grafikkarte:\nGigabyte 3060 Eagle OC\nProzessor:\nRyzen 5 5600");
    assert_eq!(e.first(Category::Gpu).unwrap().key, "nvidia:rtx-3060");
    assert_eq!(e.first(Category::Cpu).unwrap().key, "amd:ryzen-5-5600");
}

#[test]
fn corpus_regressions() {
    // "Festplatte:" als Label ist kein Typ-Hinweis
    let e = extract("PC", "Festplatte: 1 TB SATA SSD Silicon Power");
    assert_eq!(e.first(Category::Storage).unwrap().attrs.storage_kind, Some(StorageKind::Ssd));
    // Teilmenge und Summe nicht doppelt
    let e = extract("PC", "Speicher: 2 x Lexar mit jeweils 1 TB SSD (insgesamt 2 TB)");
    assert_eq!(e.all(Category::Storage).count(), 2);
    let e = extract("PC", "Speicher (~2,86 TB gesamt):\n500 GB SSD\n1 TB HDD");
    assert_eq!(e.all(Category::Storage).count(), 2);
    // NVMe-Modell im selben Teilsatz
    assert_eq!(extract("PC", "Samsung 980 Pro 2TB SSD").first(Category::Storage).unwrap().attrs.storage_kind, Some(StorageKind::Nvme));
    // "ideal für Bastler" und Haftungsausschluss sind kein Defekt, behobene Probleme auch nicht
    assert!(!extract("Mini PC", "Ideal für Bastler und als Home-Server").flags.defect);
    assert!(!extract("PC", "Für eventuelle Mängel, Defekte übernehme ich keine Haftung").flags.defect);
    assert!(!extract("PC", "Bluescreens hatte ich früher, wurden behoben").flags.defect);
    assert!(extract("PC", "Der PC ist derzeit nicht funktionsfähig").flags.defect);
    assert!(extract("PC defekt", "").flags.defect);
    // "keine Grafik" (iGPU fehlt) ist nicht "ohne Grafikkarte"
    let e = extract("PC", "Der Chip hat keine Grafik, daher steckt eine Radeon RX 6600 drin");
    assert_eq!(e.first(Category::Gpu).unwrap().key, "amd:rx-6600");
    // Markenname im Netzteil-/Kühlerfeld ist kein Gehäuse
    let e = extract("PC", "Netzteil: Endorfy Vero L6 650W\nCPU-Kühler: Endorfy Spartan 5");
    assert!(e.first(Category::Case).is_none());
    assert_eq!(e.first(Category::Cooler).unwrap().key, "cooler:endorfy-spartan-5");
    // Ryzen Pro ohne Stufe, Module ohne RAM-Wort
    let e = extract("HP EliteDesk 805 G8 - 16GB / 256GB", "Mit AMD Ryzen Pro 5650G\n16 GB (1x16 GB)\n250GB nvme SSD");
    assert_eq!(e.first(Category::Cpu).unwrap().key, "amd:ryzen-5-5650g");
    assert_eq!(e.first(Category::Ram).unwrap().attrs.gb, Some(16));
    // Asus P8H61 -> H61
    assert_eq!(extract("PC", "Mainboard Asus P8H61-M LE").first(Category::Mainboard).unwrap().key, "chipset:h61");
    // Bundle ohne Netzteil/Gehäuse ist kein Komplett-PC
    let e = extract("PC-Bundle Intel Core i7-7700, ASUS H170M-PLUS", "i7-7700, H170M-Plus, 16GB DDR4");
    assert!(e.flags.bundle && !e.flags.complete_pc);
    // "ohne RAM" gilt nicht, wenn RAM ausdrücklich als Feld genannt ist
    let e = extract("PC", "Arbeitsspeicher: 8 GB DDR3 RAM\nDie extra RAM Riegel fehlen");
    assert_eq!(e.first(Category::Ram).unwrap().attrs.gb, Some(8));
    // Mehrere Geräte
    assert!(extract("T530 Mini PC X2 zwei PCs", "").flags.multi);
}

#[test]
fn title_storage_and_gpu_modules() {
    let st = |t: &str| extract(t, "").first(Category::Storage).map(|p| (p.attrs.storage_kind.unwrap(), p.attrs.gb.unwrap()));
    assert_eq!(st("Festplatte SSD | Samsung 860 EVO | 500GB"), Some((StorageKind::Ssd, 500)));
    assert_eq!(st("Crucial MX500 - 500GB - SATA SSD - 2,5 Zoll"), Some((StorageKind::Ssd, 500)));
    assert_eq!(st("Samsung SSD980 500GB"), Some((StorageKind::Nvme, 500)));
    assert!(extract("MSI Radeon RX 6600 XT MECH 2X 8GB – Voll funktionsfähig", "").first(Category::Ram).is_none());
    assert_eq!(extract("Corsair Vengeance 2x 8GB", "").first(Category::Ram).unwrap().attrs.gb, Some(16));
}

#[test]
fn ovp_rechnung_garantie() {
    let e = extract("RTX 3070 mit OVP", "Rechnung vorhanden, Restgarantie bis 2027.");
    for x in ["OVP", "Rechnung", "Garantie"] {
        assert!(e.flags.extras.iter().any(|v| v == x), "{x} fehlt: {:?}", e.flags.extras);
    }
    let ohne = extract("RTX 3070", "Ohne OVP, keine Rechnung. Privatverkauf, keine Garantie und Rücknahme.");
    for x in ["OVP", "Rechnung", "Garantie"] {
        assert!(!ohne.flags.extras.iter().any(|v| v == x), "{x} verneint: {:?}", ohne.flags.extras);
    }
}

#[test]
fn nur_zubehoer_erkennen() {
    let z = |t: &str| extract(t, "").flags.zubehoer;
    assert_eq!(z("LEERKARTON – MSI GeForce RTX 3080 Ventus 3X Plus OC OVP").as_deref(), Some("Leerkarton"));
    assert_eq!(z("EVGA GeForce RTX 3080 FTW3 Kühler inkl. Backplate").as_deref(), Some("Kühler"));
    assert_eq!(z("Nur OVP für RTX 4070"), Some("nur Verpackung".to_string()));
    // Teil mit Zubehör bleibt ein Teil
    assert_eq!(z("EVGA RTX 3080 FTW3 Ultra mit Watercool Heatkiller Block"), None);
    assert_eq!(z("Ryzen 7 5800X3D + Kühler"), None);
    assert_eq!(z("Gigabyte GeForce RTX 3080 Gaming OC"), None);
    assert_eq!(z("Nvidia GeForce RTX 3080 Ti Founders Edition 12GB inkl. OVP"), None);
}
