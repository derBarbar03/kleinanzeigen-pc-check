"""Konfiguration laden (config.yaml) mit Standardwerten."""
from __future__ import annotations

import copy
import os

import yaml

DEFAULTS = {
    "search": {"location": "71083 Herrenberg", "radius_km": 20, "category_slug": "s-pcs",
               "category_id": 228, "url": "", "pages": 1},
    "poll_minutes": 10,
    "request_delay_seconds": [3, 7],
    "max_ads_per_cycle": 30,
    "deal": {"min_savings_eur": 100, "min_ratio": 1.25},
    "pricing": {"file": "data/prices.yaml", "assume_missing": True, "market_lookup": True,
                "market": {"cache_days": 3, "min_samples": 5, "asking_to_sold_factor": 0.9,
                           "max_lookups_per_cycle": 6}},
    "llm": {"enabled": False, "model": "claude-opus-5-6", "effort": "low"},
    "notify": {"telegram": {"enabled": False, "bot_token": "", "chat_id": ""}},
    "database": "data/pcdeal.sqlite",
    "report": "report.html",
}


def _merge(base: dict, over: dict) -> dict:
    out = copy.deepcopy(base)
    for k, v in (over or {}).items():
        out[k] = _merge(out[k], v) if isinstance(v, dict) and isinstance(out.get(k), dict) else v
    return out


def load(path: str = "config.yaml") -> dict:
    cfg = DEFAULTS
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            cfg = _merge(DEFAULTS, yaml.safe_load(f) or {})
    tg = cfg["notify"]["telegram"]
    tg["bot_token"] = os.environ.get("TELEGRAM_BOT_TOKEN", tg["bot_token"])
    tg["chat_id"] = os.environ.get("TELEGRAM_CHAT_ID", tg["chat_id"])
    return cfg
