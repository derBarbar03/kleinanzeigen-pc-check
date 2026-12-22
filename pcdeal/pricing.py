"""Bewertung erkannter Komponenten und Vergleich mit dem Angebotspreis."""
from __future__ import annotations

import logging
import statistics
from dataclasses import asdict, dataclass, field

import yaml

from .extract import Component, Extraction, extract_title_only

log = logging.getLogger(__name__)


@dataclass
class PartValue:
    category: str
    label: str
    key: str
    value: float | None
    source: str
    assumed: bool = False


@dataclass
class Valuation:
    parts: list[PartValue] = field(default_factory=list)
    total: float = 0.0
    price: float | None = None
    negotiable: bool = False
    diff: float | None = None
    ratio: float | None = None
    is_deal: bool = False
    warnings: list[str] = field(default_factory=list)

    def to_dict(self) -> dict:
        return asdict(self)


def platform(cpu: Component | None) -> tuple[str | None, str | None]:
    """(Sockel, RAM-Typ) aus der CPU ableiten."""
    if not cpu:
        return None, None
    a = cpu.attrs
    fam = a.get("family")
    if fam == "core":
        g = a.get("gen") or 0
        if g <= 3:
            return "lga1155", "ddr3"
        if g <= 5:
            return "lga1150", "ddr3"
        if g <= 7:
            return "lga1151", "ddr4"
        if g <= 9:
            return "lga1151v2", "ddr4"
        if g <= 11:
            return "lga1200", "ddr4"
        return "lga1700", "ddr4"   # 12.-14. Gen gibt es mit DDR4 und DDR5; DDR4 ist die vorsichtige Annahme
    if fam == "ultra":
        return "lga1851", "ddr5"
    if fam == "ryzen":
        return ("am5", "ddr5") if a.get("series", 0) in (7000, 8000, 9000) else ("am4", "ddr4")
    if fam == "fx":
        return "am3", "ddr3"
    if fam == "xeon":
        v = a.get("v") or 3
        return ("lga1150", "ddr3") if v <= 4 else ("lga1151", "ddr4")
    return None, None


class PriceBook:
    def __init__(self, data: dict, market=None, assume_missing: bool = True):
        self.d = data
        self.market = market
        self.assume_missing = assume_missing

    @classmethod
    def load(cls, path: str, market=None, assume_missing: bool = True) -> "PriceBook":
        with open(path, encoding="utf-8") as f:
            return cls(yaml.safe_load(f), market, assume_missing)

    # ------------------------------------------------------------ Katalogwerte

    def catalog_cpu(self, c: Component) -> float | None:
        cd = self.d["cpu"]
        if c.key in cd.get("models", {}):
            return float(cd["models"][c.key])
        a = c.attrs
        fam = a.get("family")
        if fam == "core":
            row = cd["intel_core"].get(a.get("gen"))
            if not row:
                return None
            v = row[[3, 5, 7, 9].index(a["tier"])]
            if v is None:
                return None
            return round(v * (cd["intel_k_factor"] if a.get("k") else 1.0))
        if fam == "ultra":
            return float(cd["intel_ultra"].get(a.get("tier"), 0)) or None
        if fam == "ryzen":
            row = cd["ryzen"].get(a.get("series"))
            if not row:
                return None
            v = row[[3, 5, 7, 9].index(a["tier"])]
            if v is None:
                return None
            return round(v * (cd["ryzen_x_factor"] if a.get("suffix", "").startswith("x") else 1.0))
        if fam == "xeon":
            return float(cd["default_xeon"])
        return float(cd["default_other"])

    def catalog_gpu(self, c: Component) -> float | None:
        v = self.d["gpu"].get(c.key)
        if isinstance(v, dict):
            return float(v.get(c.attrs.get("vram"), v["default"]))
        return float(v) if v is not None else None

    def ram_type(self, c: Component, ext: Extraction) -> str:
        return c.attrs.get("type") or platform(ext.first("cpu"))[1] or "ddr4"

    def catalog_ram(self, c: Component, ext: Extraction) -> tuple[float, str]:
        t = self.ram_type(c, ext)
        per = self.d["ram_per_gb"][t]
        note = "" if c.attrs.get("type") else f", Typ {t.upper()} angenommen"
        return round(c.attrs["gb"] * per), f"Formel {per:.2f} €/GB{note}"

    def storage_value(self, c: Component) -> tuple[float, str]:
        s = self.d["storage"]
        kind, tb = c.attrs["type"], c.attrs["gb"] / 1000
        per = s[f"{kind}_per_tb"]
        mn = s["hdd_min"] if kind == "hdd" else s["ssd_min"]
        return round(max(mn, per * tb)), f"Formel {per} €/TB"

    def psu_value(self, c: Component) -> tuple[float, str]:
        p = self.d["psu"]
        w = c.attrs["watt"]
        v = next(val for lim, val in p["brackets"] if w <= lim)
        if c.attrs.get("efficient"):
            v *= p["efficient_factor"]
        return round(v), "Formel nach Watt"

    # ------------------------------------------------------------ Gesamtbewertung

    def value_component(self, c: Component, ext: Extraction) -> PartValue:
        val, src = None, "unbekannt"
        if self.market and c.category in ("cpu", "gpu", "ram"):
            mk = self.market_key(c, ext)
            res = self.market.lookup(mk) if mk else None
            if res:
                val, src = res[0], f"Markt (n={res[1]})"
        if val is None:
            if c.category == "cpu":
                val = self.catalog_cpu(c)
                src = "Katalog" if val is not None else "unbekannt"
            elif c.category == "gpu":
                val = self.catalog_gpu(c)
                src = "Katalog" if val is not None else "nicht im Katalog"
            elif c.category == "ram":
                val, src = self.catalog_ram(c, ext)
            elif c.category == "storage":
                val, src = self.storage_value(c)
            elif c.category == "mainboard":
                v = self.d["mainboard"].get(c.attrs.get("chipset"))
                val, src = (float(v), "Katalog (Chipsatz)") if v is not None else (None, "unbekannt")
            elif c.category == "psu":
                val, src = self.psu_value(c)
        label = c.label
        if c.category == "ram" and not c.attrs.get("type"):
            label = f"{label} ({self.ram_type(c, ext).upper()}?)"
        return PartValue(c.category, label, c.key, val, src, c.assumed)

    def market_key(self, c: Component, ext: Extraction) -> str | None:
        if c.category in ("cpu", "gpu"):
            if "-gen" in c.key or c.key.startswith(("intel:pentium", "intel:celeron", "amd:athlon", "intel:xeon")):
                return None
            return c.key
        if c.category == "ram":
            return f"ram:{self.ram_type(c, ext)}:{c.attrs['gb']}"
        return None

    def assumed_parts(self, ext: Extraction) -> list[PartValue]:
        if not (self.assume_missing and ext.flags.get("complete_pc")) or ext.flags.get("integrated"):
            return []
        a = self.d["assumed"]
        cats = {c.category for c in ext.components}
        out = []
        sock = platform(ext.first("cpu"))[0]
        if "mainboard" not in cats and sock and sock in a["platform_mainboard"]:
            out.append(PartValue("mainboard", f"Mainboard (nicht genannt, Sockel {sock.upper()})", f"assumed:{sock}",
                                 float(a["platform_mainboard"][sock]), "Annahme", True))
        if "psu" not in cats and "psu" not in ext.flags.get("without", []):
            out.append(PartValue("psu", "Netzteil (nicht genannt)", "assumed:psu", float(a["psu"]), "Annahme", True))
        out.append(PartValue("case", "Gehäuse/Kühler/Lüfter (Pauschale)", "assumed:case",
                             float(a["case_cooler"]), "Annahme", True))
        return out

    def evaluate(self, ext: Extraction, price: float | None, negotiable: bool = False,
                 deal_cfg: dict | None = None) -> Valuation:
        deal_cfg = deal_cfg or {}
        parts = [self.value_component(c, ext) for c in ext.components]
        parts += self.assumed_parts(ext)
        total = round(sum(p.value or 0 for p in parts))
        v = Valuation(parts, total, price, negotiable)
        f = ext.flags
        if f.get("wanted"):
            v.warnings.append("Gesuch (keine Verkaufsanzeige)")
        if f.get("trade"):
            v.warnings.append("Tauschangebot")
        if f.get("defect"):
            v.warnings.append("Möglicherweise defekt / für Bastler")
        if f.get("integrated"):
            v.warnings.append("Apple/All-in-One/Kleinstrechner – Teilewert nicht aussagekräftig")
        if f.get("without"):
            v.warnings.append("Ohne: " + ", ".join(f["without"]))
        if not ext.components:
            v.warnings.append("Keine Komponenten erkannt – Beschreibung prüfen")
        unknown = [p.label for p in parts if p.value is None]
        if unknown:
            v.warnings.append("Nicht bewertet: " + ", ".join(unknown))
        cats = {c.category for c in ext.components}
        if f.get("complete_pc"):
            missing = [c for c in ("cpu", "gpu", "ram", "storage") if c not in cats and c not in f.get("without", [])]
            if "gpu" in missing:
                missing.remove("gpu")   # iGPU / Office-PC ist normal
            if missing:
                v.warnings.append("Nicht erkannt: " + ", ".join(missing).upper())
        if f.get("extras"):
            v.warnings.append("Extras (nicht bewertet): " + ", ".join(f["extras"]))
        if price is not None:
            v.diff = round(total - price)
            v.ratio = round(total / price, 2) if price > 0 else None
        has_core_value = any(p.value for p in parts if p.category in ("cpu", "gpu") and not p.assumed)
        blocked = f.get("wanted") or f.get("trade") or f.get("defect") or f.get("integrated")
        if price is not None and has_core_value and not blocked:
            min_sav = deal_cfg.get("min_savings_eur", 100)
            min_ratio = deal_cfg.get("min_ratio", 1.25)
            v.is_deal = v.diff >= min_sav and (price == 0 or v.ratio >= min_ratio)
        return v


# --------------------------------------------------------------------------- Marktpreise

def market_query(key: str) -> str:
    """Suchbegriff für einen Komponentenschlüssel."""
    if key.startswith("ram:"):
        _, t, gb = key.split(":")
        return f"{gb}gb {t}"
    _, name = key.split(":", 1)
    name = name.replace("ryzen-", "ryzen ").replace("ultra-", "ultra ")
    return name.replace("-", " ")


def title_matches(key: str, title: str) -> bool:
    """Titel muss genau diese eine Komponente beschreiben (keine Bundles, keine Komplett-PCs)."""
    ext = extract_title_only(title)
    f = ext.flags
    if f["wanted"] or f["trade"] or f["defect"] or f["pc_title"]:
        return False
    main = [c for c in ext.components if c.category in ("cpu", "gpu", "ram", "mainboard") and not c.attrs.get("guessed")]
    if len(main) != 1:
        return False
    c = main[0]
    if key.startswith("ram:"):
        _, t, gb = key.split(":")
        return c.category == "ram" and str(c.attrs.get("gb")) == gb and c.attrs.get("type") in (t, None)
    return c.key == key


def robust_median(values: list[float]) -> float:
    values = sorted(values)
    if len(values) >= 6:
        q1, _, q3 = statistics.quantiles(values, n=4)
        iqr = q3 - q1
        values = [v for v in values if q1 - 1.5 * iqr <= v <= q3 + 1.5 * iqr] or values
    return statistics.median(values)


class MarketLookup:
    """Ermittelt Gebrauchtpreise aus aktuellen Kleinanzeigen-Angeboten (bundesweit)."""

    def __init__(self, fetcher, store, cfg: dict):
        self.fetcher = fetcher
        self.store = store
        self.ttl_days = cfg.get("cache_days", 3)
        self.min_samples = cfg.get("min_samples", 5)
        self.factor = cfg.get("asking_to_sold_factor", 0.9)
        self.budget = cfg.get("max_lookups_per_cycle", 6)
        self.used = 0

    def reset_budget(self):
        self.used = 0

    def lookup(self, key: str) -> tuple[float, int] | None:
        cached = self.store.market_get(key, self.ttl_days)
        if cached is not None:
            value, n = cached
            return (value, n) if value is not None else None
        if self.used >= self.budget:
            return None
        self.used += 1
        from .scraper import market_search_url, parse_search_results, parse_price
        try:
            html = self.fetcher.get(market_search_url(market_query(key)))
        except Exception as e:  # noqa: BLE001
            log.warning("Marktabfrage %s fehlgeschlagen: %s", key, e)
            return None
        prices = []
        for item in parse_search_results(html):
            price, _ = parse_price(item.price_text)
            if price and price >= 5 and title_matches(key, item.title):
                prices.append(price)
        if len(prices) < self.min_samples:
            log.info("Marktabfrage %s: nur %d passende Angebote", key, len(prices))
            self.store.market_put(key, None, len(prices))
            return None
        value = round(robust_median(prices) * self.factor)
        self.store.market_put(key, value, len(prices))
        log.info("Marktwert %s: %s € (n=%d)", key, value, len(prices))
        return value, len(prices)
