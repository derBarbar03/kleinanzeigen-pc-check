"""Kleinanzeigen-Suchergebnisse und Anzeigenseiten auslesen."""
from __future__ import annotations

import json
import re
from dataclasses import dataclass, field
from urllib.parse import quote

from bs4 import BeautifulSoup

BASE = "https://www.kleinanzeigen.de"


@dataclass
class AdSummary:
    id: str
    url: str
    title: str
    price_text: str = ""
    location: str = ""
    date_text: str = ""
    snippet: str = ""
    topad: bool = False


@dataclass
class AdDetail:
    title: str
    price_text: str
    description: str
    location: str = ""
    date_text: str = ""
    details: dict = field(default_factory=dict)


# --------------------------------------------------------------------------- URLs

def resolve_location_id(fetcher, query: str) -> tuple[str, str]:
    """'71083 Herrenberg' -> ('9354', '71083 Herrenberg') über die Orts-Vorschläge der Seite."""
    raw = fetcher.get(f"{BASE}/s-ort-empfehlungen.json?query={quote(query)}")
    data = json.loads(raw)
    if not data:
        raise ValueError(f"Ort nicht gefunden: {query}")
    def norm(x):
        return re.sub(r"[^a-z0-9äöüß]+", " ", x.lower()).strip()

    items = [(k.lstrip("_"), v) for k, v in data.items() if k.lstrip("_").isdigit() and k.lstrip("_") != "0"]
    if not items:
        raise ValueError(f"Ort nicht gefunden: {query}")
    q = set(norm(query).split())
    best = max(items, key=lambda it: len(q & set(norm(it[1]).split())))
    return best


def search_url(category_slug: str, category_id: int, location_id: str, radius_km: int, page: int = 1) -> str:
    page_part = f"seite:{page}/" if page > 1 else ""
    return f"{BASE}/{category_slug}/anzeige:angebote/{page_part}c{category_id}l{location_id}r{radius_km}"


def market_search_url(query: str) -> str:
    """Bundesweite Suche in 'PC-Zubehör & Software' (c225), nur Angebote."""
    slug = re.sub(r"[^a-z0-9]+", "-", query.lower()).strip("-")
    return f"{BASE}/s-pc-zubehoer-software/anzeige:angebote/{slug}/k0c225"


# --------------------------------------------------------------------------- Parsing

def _text(el) -> str:
    return re.sub(r"\s+", " ", el.get_text(" ", strip=True)).strip() if el else ""


def parse_price(text: str) -> tuple[float | None, bool]:
    """'1.250 € VB' -> (1250.0, True); 'VB' -> (None, True); 'Zu verschenken' -> (0.0, False)."""
    t = (text or "").strip().lower()
    negotiable = "vb" in t
    if "verschenken" in t:
        return 0.0, False
    m = re.search(r"(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{1,2}))?\s*€", t)
    if not m:
        return None, negotiable
    value = float(m.group(1).replace(".", "") + ("." + m.group(2) if m.group(2) else ""))
    return value, negotiable


PRICE_RE = re.compile(r"^(\d[\d.]*(,\d+)?\s*€(\s*VB)?|VB|Zu verschenken)$", re.I)
DATE_RE = re.compile(r"^(Heute|Gestern|\d{2}\.\d{2}\.\d{4})")


def parse_search_results(html: str) -> list[AdSummary]:
    soup = BeautifulSoup(html, "lxml")
    out = []
    for art in soup.select("article[data-adid]"):
        ad_id = art.get("data-adid")
        a = art.select_one("h2 a, h3 a, a.ellipsis")
        href = art.get("data-href") or (a.get("href", "") if a else "")
        if not ad_id or not href:
            continue
        ld = {}
        script = art.select_one('script[type="application/ld+json"]')
        if script and script.string:
            try:
                ld = json.loads(script.string)
            except ValueError:
                pass
        texts = [_text(p) for p in art.find_all("p")]
        price = next((t for t in texts if PRICE_RE.match(t)), "")
        spans = [_text(sp) for sp in art.find_all("span")]
        location = next((t for t in spans if re.match(r"^\d{5}\s", t)), "")
        if location:
            i = spans.index(location)
            if i + 1 < len(spans) and re.match(r"^\(.*km\)$", spans[i + 1]):
                location += " " + spans[i + 1]
        date = next((t for t in spans if DATE_RE.match(t)), "")
        # altes Layout als Rückfall
        price = price or _text(art.select_one(".aditem-main--middle--price-shipping--price"))
        location = location or _text(art.select_one(".aditem-main--top--left"))
        date = date or _text(art.select_one(".aditem-main--top--right"))
        out.append(AdSummary(
            id=ad_id,
            url=href if href.startswith("http") else BASE + href,
            title=_text(a) or ld.get("title", ""),
            price_text=price,
            location=location,
            date_text=date,
            snippet=ld.get("description", "") or next((t for t in texts if len(t) > 40), ""),
            topad=not date,   # hochgeschobene Top-Anzeigen haben kein Datum
        ))
    return out


def parse_ad_page(html: str) -> AdDetail:
    soup = BeautifulSoup(html, "lxml")

    def meta(prop):
        el = soup.select_one(f'meta[property="{prop}"]')
        return el.get("content", "").strip() if el else ""

    title = _text(soup.select_one("#viewad-title")) or meta("og:title")
    title = re.sub(r"^(Reserviert|Gelöscht)\s*•\s*", "", title)
    price = _text(soup.select_one("#viewad-price"))
    desc_el = soup.select_one("#viewad-description-text")
    if desc_el:
        for br in desc_el.find_all("br"):
            br.replace_with("\n")
        description = re.sub(r"[ \t]+", " ", desc_el.get_text()).strip()
        description = re.sub(r"\n\s*\n+", "\n", description)
    else:
        description = meta("og:description")
    details = {}
    for li in soup.select("li.addetailslist--detail"):
        val = li.select_one(".addetailslist--detail--value")
        v = _text(val)
        if val:
            val.extract()
        details[_text(li)] = v
    date_el = soup.select_one("#viewad-extra-info span")
    return AdDetail(
        title=title,
        price_text=price,
        description=description,
        location=_text(soup.select_one("#viewad-locality")),
        date_text=_text(date_el),
        details=details,
    )
