"""Ein Durchlauf: neue Anzeigen holen, erkennen, bewerten, speichern, melden."""
from __future__ import annotations

import logging
import os

from . import report
from .extract import Extraction, extract
from .net import Blocked, Fetcher
from .notify import Telegram, format_deal
from .pricing import MarketLookup, PriceBook
from .scraper import parse_ad_page, parse_price, parse_search_results, resolve_location_id, search_url
from .storage import Store

log = logging.getLogger(__name__)


class App:
    def __init__(self, cfg: dict, offline: bool = False):
        self.cfg = cfg
        db = cfg["database"]
        os.makedirs(os.path.dirname(db) or ".", exist_ok=True)
        self.store = Store(db)
        self.fetcher = Fetcher(tuple(cfg["request_delay_seconds"]))
        p = cfg["pricing"]
        self.market = None if offline or not p["market_lookup"] else MarketLookup(self.fetcher, self.store, p["market"])
        self.prices = PriceBook.load(p["file"], self.market, p["assume_missing"])
        self.llm = None
        if cfg["llm"]["enabled"]:
            from .llm import LLMExtractor
            self.llm = LLMExtractor(cfg["llm"]["model"], cfg["llm"]["effort"])
        tg = cfg["notify"]["telegram"]
        self.telegram = Telegram(tg["bot_token"], tg["chat_id"]) if tg["enabled"] and tg["bot_token"] else None
        self._search_urls: list[str] | None = None

    # ------------------------------------------------------------ Bausteine

    def search_urls(self) -> list[str]:
        if self._search_urls is None:
            s = self.cfg["search"]
            if s.get("url"):
                self._search_urls = [s["url"]]
            else:
                loc_id, name = resolve_location_id(self.fetcher, s["location"])
                log.info("Ort: %s (ID %s), Umkreis %s km", name, loc_id, s["radius_km"])
                self._search_urls = [search_url(s["category_slug"], s["category_id"], loc_id, s["radius_km"], p)
                                     for p in range(1, s.get("pages", 1) + 1)]
        return self._search_urls

    def analyze(self, title: str, description: str) -> Extraction:
        if self.llm:
            try:
                return self.llm.extract(title, description)
            except Exception as e:  # noqa: BLE001
                log.warning("KI-Erkennung fehlgeschlagen, nutze Regeln: %s", e)
        return extract(title, description)

    def evaluate(self, ext: Extraction, price, negotiable):
        return self.prices.evaluate(ext, price, negotiable, self.cfg["deal"])

    # ------------------------------------------------------------ Durchlauf

    def poll_once(self) -> int:
        if self.market:
            self.market.reset_budget()
        items = []
        for url in self.search_urls():
            items += parse_search_results(self.fetcher.get(url))
        if not items:
            log.warning("Keine Anzeigen gefunden – Seitenaufbau geändert oder Suche leer?")
        new = [i for i in dict((i.id, i) for i in items).values() if not self.store.seen(i.id)]
        log.info("%d Anzeigen auf der Seite, %d neu", len(items), len(new))
        done = 0
        for item in new[: self.cfg["max_ads_per_cycle"]]:
            try:
                detail = parse_ad_page(self.fetcher.get(item.url))
            except FileNotFoundError:
                continue
            except Blocked:
                raise
            except Exception as e:  # noqa: BLE001
                log.warning("Anzeige %s nicht lesbar: %s", item.id, e)
                continue
            title = detail.title or item.title
            price, vb = parse_price(detail.price_text or item.price_text)
            ext = self.analyze(title, detail.description)
            val = self.evaluate(ext, price, vb)
            ad = {
                "id": item.id, "url": item.url, "title": title, "price": price, "negotiable": int(vb),
                "price_text": detail.price_text or item.price_text, "location": detail.location or item.location,
                "posted": detail.date_text or item.date_text, "description": detail.description,
                "extraction": ext.to_dict(), "valuation": val.to_dict(), "total": val.total,
                "diff": val.diff, "ratio": val.ratio, "is_deal": int(val.is_deal),
            }
            self.store.save_ad(ad)
            done += 1
            log.info("%s | %s | Preis %s | Wert %s%s", item.id, title[:60], price, val.total,
                     " | DEAL" if val.is_deal else "")
            if val.is_deal and self.telegram and self.telegram.send(format_deal(ad, ad["valuation"])):
                self.store.mark_notified(item.id)
        self.write_report()
        return done

    def reevaluate(self):
        """Gespeicherte Anzeigen neu erkennen und bewerten (z.B. nach Änderung an prices.yaml).
        KI-Ergebnisse werden übernommen, damit keine neuen API-Kosten entstehen."""
        for ad in self.store.latest(10_000):
            ext = Extraction.from_dict(ad["extraction"])
            if not ext.flags.get("llm"):
                ext = extract(ad["title"] or "", ad["description"] or "")
                self.store.update_extraction(ad["id"], ext.to_dict())
            val = self.evaluate(ext, ad["price"], bool(ad["negotiable"]))
            self.store.update_valuation(ad["id"], val.to_dict())

    def write_report(self):
        report.write(self.store.latest(300), self.cfg["report"])
