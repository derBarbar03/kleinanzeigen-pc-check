"""Kommandozeile: python -m pcdeal {run,once,analyze,report,serve}"""
from __future__ import annotations

import argparse
import http.server
import logging
import os
import random
import sys
import time

from . import config
from .net import Blocked


def main(argv=None):
    ap = argparse.ArgumentParser(prog="pcdeal", description="Kleinanzeigen PC-Check")
    ap.add_argument("-c", "--config", default="config.yaml")
    ap.add_argument("-v", "--verbose", action="store_true")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("run", help="Dauerbetrieb: alle N Minuten neue Anzeigen prüfen")
    sub.add_parser("once", help="Einen Durchlauf ausführen")
    a = sub.add_parser("analyze", help="Text offline bewerten (zum Testen/Feinjustieren)")
    a.add_argument("text", nargs="?", help="Anzeigentext (sonst --file oder stdin)")
    a.add_argument("--title", default="")
    a.add_argument("--file")
    a.add_argument("--price", type=float)
    a.add_argument("--market", action="store_true", help="Marktabfrage verwenden (Internet)")
    r = sub.add_parser("report", help="report.html neu erzeugen")
    r.add_argument("--reeval", action="store_true", help="Alle gespeicherten Anzeigen neu bewerten")
    s = sub.add_parser("serve", help="report.html im Browser/Netzwerk bereitstellen")
    s.add_argument("--port", type=int, default=8080)
    s.add_argument("--lan", action="store_true", help="auch im Heimnetz erreichbar machen (z.B. fürs Handy)")
    args = ap.parse_args(argv)

    logging.basicConfig(level=logging.DEBUG if args.verbose else logging.INFO,
                        format="%(asctime)s %(levelname)s %(message)s", datefmt="%H:%M:%S")
    logging.getLogger("urllib3").setLevel(logging.WARNING)
    cfg = config.load(args.config)

    from .pipeline import App

    if args.cmd == "analyze":
        text = args.text or (open(args.file, encoding="utf-8").read() if args.file else sys.stdin.read())
        app = App(cfg, offline=not args.market)
        ext = app.analyze(args.title, text)
        val = app.evaluate(ext, args.price, False)
        for p in val.parts:
            v = "–" if p.value is None else f"{p.value:.0f} €"
            print(f"{p.category:10} {p.label:55} {v:>8}  {p.source}")
        print(f"{'':10} {'Summe Teilewert':55} {val.total:>6.0f} €")
        if val.price is not None:
            print(f"{'':10} {'Preis':55} {val.price:>6.0f} €   Differenz {val.diff:+.0f} €"
                  + (f", Faktor {val.ratio:.2f}" if val.ratio else "") + ("  => DEAL" if val.is_deal else ""))
        for w in val.warnings:
            print("Hinweis:", w)
        return

    if args.cmd == "serve":
        report_path = os.path.abspath(cfg["report"])

        class OnlyReport(http.server.BaseHTTPRequestHandler):
            """Liefert ausschließlich den Report aus (nicht config.yaml oder die Datenbank)."""

            def do_GET(self):
                if self.path.split("?")[0] not in ("/", "/report.html"):
                    self.send_error(404)
                    return
                try:
                    body = open(report_path, "rb").read()
                except FileNotFoundError:
                    self.send_error(404, "Noch kein Report – erst 'once' oder 'run' starten")
                    return
                self.send_response(200)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *a):
                pass

        host = "0.0.0.0" if args.lan else "127.0.0.1"
        print(f"http://localhost:{args.port}/" + ("  (auch im WLAN über die IP dieses Rechners)" if args.lan else "")
              + "  – Strg+C beendet")
        http.server.ThreadingHTTPServer((host, args.port), OnlyReport).serve_forever()
        return

    app = App(cfg)
    if args.cmd == "report":
        if args.reeval:
            app.reevaluate()
        app.write_report()
        print(os.path.abspath(cfg["report"]))
    elif args.cmd == "once":
        app.poll_once()
        print(os.path.abspath(cfg["report"]))
    elif args.cmd == "run":
        backoff = 1
        while True:
            try:
                app.poll_once()
                backoff = 1
            except Blocked as e:
                backoff = min(backoff * 2, 8)
                logging.warning("Zugriff blockiert (%s) – nächste Runde in %d min", e, cfg["poll_minutes"] * backoff)
            except Exception:  # noqa: BLE001
                logging.exception("Fehler im Durchlauf")
            wait = cfg["poll_minutes"] * 60 * backoff * random.uniform(0.85, 1.15)
            time.sleep(wait)


if __name__ == "__main__":
    main()
