"""HTTP-Abruf mit Pausen und Backoff, damit die Seite nicht belastet wird."""
from __future__ import annotations

import logging
import random
import time

import requests

log = logging.getLogger(__name__)

UA = ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
      "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")


class Blocked(Exception):
    """Seite verweigert den Zugriff (403/Captcha) – längere Pause nötig."""


class Fetcher:
    def __init__(self, delay: tuple[float, float] = (3, 7), timeout: float = 20):
        self.delay = delay
        self.timeout = timeout
        self.last = 0.0
        self.s = requests.Session()
        self.s.headers.update({
            "User-Agent": UA,
            "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            "Accept-Language": "de-DE,de;q=0.9,en;q=0.5",
        })

    def _wait(self):
        pause = random.uniform(*self.delay) - (time.time() - self.last)
        if pause > 0:
            time.sleep(pause)

    def get(self, url: str, retries: int = 3) -> str:
        for attempt in range(retries):
            self._wait()
            self.last = time.time()
            try:
                r = self.s.get(url, timeout=self.timeout)
            except requests.RequestException as e:
                log.warning("Netzwerkfehler %s: %s", url, e)
                time.sleep(10 * (attempt + 1))
                continue
            if r.status_code == 200:
                if "captcha" in r.text[:5000].lower() and "viewad" not in r.text and "aditem" not in r.text:
                    raise Blocked(f"Captcha bei {url}")
                return r.text
            if r.status_code in (403, 401):
                raise Blocked(f"HTTP {r.status_code} bei {url}")
            if r.status_code == 404:
                raise FileNotFoundError(url)
            wait = 30 * (attempt + 1)
            log.warning("HTTP %s bei %s – warte %ss", r.status_code, url, wait)
            time.sleep(wait)
        raise RuntimeError(f"Abruf fehlgeschlagen: {url}")
