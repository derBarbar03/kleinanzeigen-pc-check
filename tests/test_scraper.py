from pathlib import Path

from pcdeal.scraper import market_search_url, parse_ad_page, parse_price, parse_search_results, search_url

FIX = Path(__file__).parent / "fixtures"


def test_parse_price():
    assert parse_price("1.250 € VB") == (1250.0, True)
    assert parse_price("450 €") == (450.0, False)
    assert parse_price("VB") == (None, True)
    assert parse_price("Zu verschenken") == (0.0, False)
    assert parse_price("99,50 €") == (99.5, False)


def test_search_results():
    items = parse_search_results((FIX / "search.html").read_text())
    assert [i.id for i in items] == ["1111111111", "2222222222"]
    assert items[1].title == "Gaming PC Ryzen 5 5600X RTX 3070"
    assert items[1].price_text == "1.050 € VB"
    assert items[1].url.startswith("https://www.kleinanzeigen.de/s-anzeige/")
    assert "Holzgerlingen" in items[1].location


def test_ad_page():
    ad = parse_ad_page((FIX / "ad.html").read_text())
    assert ad.title == "Gaming PC Ryzen 5 5600X RTX 3070"
    assert ad.description.splitlines() == ["CPU: AMD Ryzen 5 5600X", "Grafikkarte: RTX 3070", "RAM: 16GB DDR4"]
    assert ad.details == {"Art": "PCs"}
    assert ad.date_text == "22.12.2026"


def test_urls():
    assert search_url("s-pcs", 228, "9354", 20) == "https://www.kleinanzeigen.de/s-pcs/anzeige:angebote/c228l9354r20"
    assert "seite:2/" in search_url("s-pcs", 228, "9354", 20, page=2)
    assert market_search_url("rtx 3060 ti").endswith("/rtx-3060-ti/k0c225")


def test_search_results_2026_layout():
    items = parse_search_results((FIX / "search_2026.html").read_text())
    top, ad = items
    assert top.topad and top.price_text == "490 € VB" and top.location == "72184 Eutingen (16 km)"
    assert top.snippet == "Beschreibung Top"
    assert not ad.topad and ad.date_text == "Heute, 15:20" and ad.price_text == "499 €"
    assert ad.title.startswith("Gaming PC | RX 6600 XT") and ad.url.endswith("3000000002-228-8209")
