"""Benachrichtigung über Telegram (optional)."""
from __future__ import annotations

import html
import logging

import requests

log = logging.getLogger(__name__)


def format_deal(ad: dict, val: dict) -> str:
    price = f"{ad['price']:.0f} €" if ad.get("price") is not None else ad.get("price_text") or "?"
    if ad.get("negotiable"):
        price += " VB"
    lines = [
        f"<b>{html.escape(ad['title'])}</b>",
        f"Preis: {price} | Teilewert: {val['total']:.0f} € (+{val['diff']:.0f} €"
        + (f", {val['ratio']:.2f}x)" if val.get("ratio") else ")"),
    ]
    for p in val["parts"]:
        if p["value"] and not p["assumed"]:
            lines.append(f"• {html.escape(p['label'])}: {p['value']:.0f} €")
    if ad.get("location"):
        lines.append(html.escape(ad["location"]))
    lines.append(ad["url"])
    return "\n".join(lines)


class Telegram:
    def __init__(self, token: str, chat_id: str):
        self.token, self.chat_id = token, chat_id

    def send(self, text: str) -> bool:
        try:
            r = requests.post(f"https://api.telegram.org/bot{self.token}/sendMessage",
                              data={"chat_id": self.chat_id, "text": text, "parse_mode": "HTML",
                                    "disable_web_page_preview": "true"}, timeout=15)
            if r.status_code != 200:
                log.warning("Telegram-Fehler %s: %s", r.status_code, r.text[:200])
            return r.status_code == 200
        except requests.RequestException as e:
            log.warning("Telegram nicht erreichbar: %s", e)
            return False
