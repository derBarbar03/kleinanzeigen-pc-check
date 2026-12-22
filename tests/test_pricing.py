from pathlib import Path

from pcdeal.extract import extract
from pcdeal.pricing import PriceBook, market_query, robust_median, title_matches

PB = PriceBook.load(str(Path(__file__).parents[1] / "data" / "prices.yaml"))
DEAL = {"min_savings_eur": 100, "min_ratio": 1.25}


def test_deal_detection():
    e = extract("Gaming PC", "Ryzen 5 5600X, RTX 3070, 16GB DDR4 RAM, 1TB NVMe SSD")
    v = PB.evaluate(e, 350, True, DEAL)
    assert v.total > 450 and v.is_deal
    assert not PB.evaluate(e, 900, False, DEAL).is_deal


def test_defect_never_deal():
    e = extract("Gaming PC defekt", "Ryzen 5 5600X, RTX 3070, startet nicht")
    assert not PB.evaluate(e, 50, False, DEAL).is_deal


def test_ram_type_from_platform():
    e = extract("PC", "Ryzen 5 7600, 32GB RAM")
    ram = [p for p in PB.evaluate(e, None).parts if p.category == "ram"][0]
    assert "DDR5" in ram.label


def test_intel_formula_and_k():
    e = extract("PC", "i5-9400F")
    assert PB.evaluate(e, None).parts[0].value == 40
    e = extract("PC", "i3-10100K")   # kein Einzelwert -> Tabelle * K-Faktor
    assert PB.evaluate(e, None).parts[0].value == 42


def test_market_helpers():
    assert market_query("amd:ryzen-5-5600x") == "ryzen 5 5600x"
    assert market_query("nvidia:rtx-3060-ti") == "rtx 3060 ti"
    assert market_query("ram:ddr4:16") == "16gb ddr4"
    assert title_matches("nvidia:rtx-3070", "MSI RTX 3070 Gaming X Trio 8GB")
    assert not title_matches("nvidia:rtx-3070", "MSI RTX 3070 Ti Suprim")
    assert not title_matches("nvidia:rtx-3070", "Gaming PC Ryzen 5 RTX 3070")
    assert not title_matches("nvidia:rtx-3070", "Suche RTX 3070")
    assert not title_matches("amd:ryzen-5-5600x", "Ryzen 5 5600X + B550 Bundle")
    assert title_matches("ram:ddr4:16", "Corsair Vengeance 16GB DDR4 3200")
    assert robust_median([100, 110, 120, 130, 140, 900]) == 120  # Ausreißer 900 fliegt raus


def test_imac_never_deal():
    e = extract("Apple iMac 27 Retina, i7-7700K, 64GB RAM", "")
    v = PB.evaluate(e, 50, False, DEAL)
    assert not v.is_deal and any("Apple" in w for w in v.warnings)
