"""SQLite-Speicher für gesehene Anzeigen und Marktpreise."""
from __future__ import annotations

import json
import sqlite3
from datetime import datetime, timedelta

SCHEMA = """
CREATE TABLE IF NOT EXISTS ads (
  id TEXT PRIMARY KEY,
  url TEXT, title TEXT, price REAL, negotiable INTEGER, price_text TEXT,
  location TEXT, posted TEXT, description TEXT, first_seen TEXT,
  extraction TEXT, valuation TEXT, total REAL, diff REAL, ratio REAL,
  is_deal INTEGER, notified INTEGER DEFAULT 0
);
CREATE TABLE IF NOT EXISTS market_cache (
  key TEXT PRIMARY KEY, value REAL, n INTEGER, fetched_at TEXT
);
"""


class Store:
    def __init__(self, path: str):
        self.db = sqlite3.connect(path)
        self.db.row_factory = sqlite3.Row
        self.db.executescript(SCHEMA)

    def seen(self, ad_id: str) -> bool:
        return self.db.execute("SELECT 1 FROM ads WHERE id=?", (ad_id,)).fetchone() is not None

    def save_ad(self, ad: dict):
        cols = ["id", "url", "title", "price", "negotiable", "price_text", "location", "posted",
                "description", "first_seen", "extraction", "valuation", "total", "diff", "ratio", "is_deal"]
        row = dict(ad)
        row.setdefault("first_seen", datetime.now().isoformat(timespec="seconds"))
        for k in ("extraction", "valuation"):
            if not isinstance(row.get(k), str):
                row[k] = json.dumps(row.get(k), ensure_ascii=False)
        self.db.execute(
            f"INSERT OR REPLACE INTO ads ({','.join(cols)}) VALUES ({','.join('?' * len(cols))})",
            [row.get(c) for c in cols])
        self.db.commit()

    def update_valuation(self, ad_id: str, valuation: dict):
        self.db.execute("UPDATE ads SET valuation=?, total=?, diff=?, ratio=?, is_deal=? WHERE id=?",
                        (json.dumps(valuation, ensure_ascii=False), valuation["total"], valuation["diff"],
                         valuation["ratio"], int(valuation["is_deal"]), ad_id))
        self.db.commit()

    def update_extraction(self, ad_id: str, extraction: dict):
        self.db.execute("UPDATE ads SET extraction=? WHERE id=?", (json.dumps(extraction, ensure_ascii=False), ad_id))
        self.db.commit()

    def mark_notified(self, ad_id: str):
        self.db.execute("UPDATE ads SET notified=1 WHERE id=?", (ad_id,))
        self.db.commit()

    def latest(self, limit: int = 300) -> list[dict]:
        rows = self.db.execute("SELECT * FROM ads ORDER BY first_seen DESC, id DESC LIMIT ?", (limit,)).fetchall()
        out = []
        for r in rows:
            d = dict(r)
            d["extraction"] = json.loads(d["extraction"] or "{}")
            d["valuation"] = json.loads(d["valuation"] or "{}")
            out.append(d)
        return out

    def market_get(self, key: str, ttl_days: float):
        r = self.db.execute("SELECT value, n, fetched_at FROM market_cache WHERE key=?", (key,)).fetchone()
        if not r:
            return None
        if datetime.fromisoformat(r["fetched_at"]) < datetime.now() - timedelta(days=ttl_days):
            return None
        return r["value"], r["n"]

    def market_put(self, key: str, value: float | None, n: int):
        self.db.execute("INSERT OR REPLACE INTO market_cache VALUES (?,?,?,?)",
                        (key, value, n, datetime.now().isoformat(timespec="seconds")))
        self.db.commit()
