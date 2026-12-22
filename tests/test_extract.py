import pytest

from pcdeal.extract import extract


def keys(title, desc=""):
    return {c.category: c.key for c in extract(title, desc).components if c.category != "storage"}


@pytest.mark.parametrize("text,cat,key", [
    ("Intel Core i5-12400F", "cpu", "intel:i5-12400"),
    ("i7 4790k", "cpu", "intel:i7-4790k"),
    ("i9-13900KF", "cpu", "intel:i9-13900k"),
    ("Core Ultra 7 265K", "cpu", "intel:ultra-7-265k"),
    ("AMD Ryzen 7 5800X3D", "cpu", "amd:ryzen-7-5800x3d"),
    ("R5 3600", "cpu", "amd:ryzen-5-3600"),
    ("Prozessor: 7800X3D", "cpu", "amd:ryzen-7-7800x3d"),
    ("Ryzen 5 7500F", "cpu", "amd:ryzen-5-7500"),
    ("Xeon E3-1231 v3", "cpu", "intel:xeon-e3-1231-v3"),
    ("RTX 3060 Ti", "gpu", "nvidia:rtx-3060-ti"),
    ("gtx1080ti", "gpu", "nvidia:gtx-1080-ti"),
    ("RTX 4070 Ti Super", "gpu", "nvidia:rtx-4070-ti-super"),
    ("RX 6700 XT", "gpu", "amd:rx-6700-xt"),
    ("Radeon RX 7900 XTX", "gpu", "amd:rx-7900-xtx"),
    ("Grafikkarte: Palit 3070 GamingPro", "gpu", "nvidia:rtx-3070"),
    ("Intel Arc A770", "gpu", "intel:arc-a770"),
    ("MSI B550-A Pro", "mainboard", "chipset:b550"),
    ("Asus TUF Z790-Plus", "mainboard", "chipset:z790"),
])
def test_single(text, cat, key):
    assert keys("", text).get(cat) == key


def test_full_listing():
    e = extract("Gaming PC", """CPU: Ryzen 5 5600X
Grafikkarte: MSI RTX 3070 Gaming X Trio 8GB
RAM: 16GB DDR4 3200MHz (2x8GB)
SSD: 1TB NVMe Samsung 970 Evo Plus
HDD: 2TB Seagate
Netzteil: be quiet! Pure Power 11 600W 80+ Gold
Aufrüstbar bis RTX 4090, keine Defekte.""")
    by = {c.category: c for c in e.components if c.category != "storage"}
    assert by["gpu"].key == "nvidia:rtx-3070"
    assert by["ram"].attrs == {"gb": 16, "type": "ddr4"}
    assert by["psu"].attrs == {"watt": 600, "efficient": True}
    assert sorted((c.attrs["type"], c.attrs["gb"]) for c in e.get("storage")) == [("hdd", 2000), ("nvme", 1000)]
    assert not e.flags["defect"]


def test_vram_not_ram():
    e = extract("", "RTX 3060 12GB, 16GB RAM DDR4")
    assert e.first("gpu").attrs.get("vram") == 12
    assert e.first("ram").attrs["gb"] == 16


def test_title_only_specs():
    e = extract("Gaming PC | i5-12400F | RX 6700 XT | 32GB | 1TB", "Siehe Titel")
    assert e.first("ram").attrs["gb"] == 32
    assert e.first("storage").attrs["gb"] == 1000
    assert e.first("gpu").attrs.get("vram") is None


def test_flags():
    assert extract("Suche Gaming PC", "mit RTX 3060").flags["wanted"]
    assert extract("PC", "startet nicht, für Bastler").flags["defect"]
    assert not extract("PC", "nicht defekt, läuft super").flags["defect"]
    e = extract("PC", "Ryzen 7 2700X, 32GB RAM, ohne Grafikkarte (RX 580 war drin)")
    assert e.first("gpu") is None and "gpu" in e.flags["without"]


def test_upgrade_hint_ignored():
    assert extract("PC", "i5 12400F, Netzteil reicht für RTX 4080").first("gpu") is None


def test_max_ram_ignored():
    assert extract("PC", "16 GB RAM, erweiterbar auf 64 GB").first("ram").attrs["gb"] == 16


def test_vram_before_gpu_and_long_ram_line():
    e = extract("HighEnd PC RTX 5080 16GB", """16GB Gigabyte GeForce RTX 5080 Gaming OC
AMD Ryzen 7 9850X3D
32GB Corsair Vengeance RGB weiß DDR5-6000 DIMM Kit
2TB Samsung 990 Pro M.2""")
    assert e.first("cpu").key == "amd:ryzen-7-9850x3d"
    assert e.first("ram").attrs == {"gb": 32, "type": "ddr5"}
    assert e.first("gpu").key == "nvidia:rtx-5080"


def test_times_sign_modules():
    assert extract("PC", "Arbeitsspeicher: 16 GB G.Skill DDR4-3000 (2 × 8 GB)").first("ram").attrs["gb"] == 16


def test_without_cooler_is_not_without_cpu():
    e = extract("Mainboard + CPU Bundle", "MSI Z170A, Intel Core i7-6700K. Ohne Arbeitsspeicher und ohne CPU-Kühler.")
    assert e.first("cpu").key == "intel:i7-6700k"
    assert e.flags["without"] == ["ram"]


def test_upgrade_options_not_counted():
    e = extract("Office PC", "Festplatte: 500 GB NVMe SSD\nOptionale Upgrades:\n* 1 TB NVMe SSD statt 500 GB für 40 € Aufpreis\nSchnelle 500 GB NVMe SSD")
    assert [(c.attrs["type"], c.attrs["gb"]) for c in e.get("storage")] == [("nvme", 500)]


def test_chipset_with_suffix():
    for text, cs in [("MSI Z170A Gaming M5", "z170"), ("Asus B450M-A", "b450"), ("X570S Aorus", "x570"), ("B650E-F", "b650e")]:
        assert extract("", text).first("mainboard").attrs["chipset"] == cs


def test_integrated_devices():
    assert extract("Apple iMac 27 Zoll i7 64GB RAM", "").flags["integrated"]


def test_bundle_is_not_complete_pc():
    assert not extract("MSI Z170A Mainboard + Intel Core i7-6700K (Bundle)", "Z170A, i7-6700K, 16GB DDR4").flags["complete_pc"]
    assert extract("Ryzen 5 3600 / GTX 1660 / 16GB / 500GB SSD", "").flags["complete_pc"]
