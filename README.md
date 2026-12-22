# Kleinanzeigen PC-Check

Prüft alle paar Minuten neue Anzeigen in der Kategorie **PCs** im Umkreis von **Herrenberg**.
Die App liest die Komponenten aus der Beschreibung, schätzt den aktuellen Gebrauchtwert jedes Teils
und vergleicht die Summe mit dem Verkaufspreis. Gute Angebote landen im HTML-Report und auf Wunsch per Telegram auf dem Handy.

```
cpu        Intel Core i5-10400F                         50 €  Markt (n=17)
gpu        AMD Radeon RX 6600 XT                       252 €  Markt (n=22)
ram        16 GB RAM DDR4                               73 €  Markt (n=19)
storage    480 GB SSD                                   22 €  Formel 45 €/TB
storage    2 TB HDD                                     24 €  Formel 12 €/TB
mainboard  Mainboard B560                               50 €  Katalog (Chipsatz)
psu        Netzteil 600 W                               35 €  Formel nach Watt
case       Gehäuse/Kühler/Lüfter (Pauschale)            25 €  Annahme
           Summe Teilewert                             531 €
           Preis                                       499 €   Differenz +32 €, Faktor 1.06
```

## Installation

Python 3.10 oder neuer.

```bash
python -m venv .venv
.venv\Scripts\activate          # Windows
source .venv/bin/activate       # Linux/macOS
pip install -r requirements.txt
cp config.example.yaml config.yaml   # Windows: copy config.example.yaml config.yaml
```

## Benutzung

```bash
python -m pcdeal once                 # ein Durchlauf, schreibt report.html
python -m pcdeal run                  # Dauerbetrieb (Standard: alle 10 Minuten)
python -m pcdeal serve --lan          # Report unter http://localhost:8080/ (mit --lan auch vom Handy im WLAN)
python -m pcdeal report --reeval      # alle gespeicherten Anzeigen neu bewerten (z.B. nach Änderung der Preise)
python -m pcdeal analyze --price 450 "i5-12400F, RTX 3060, 16GB DDR4, 1TB NVMe"   # Text offline testen
```

Beim ersten Lauf werden alle Anzeigen auf der ersten Ergebnisseite (ca. 25) bewertet, danach nur noch neue.

## So wird bewertet

1. **Erkennung:** Regeln für CPU (Intel Core/Ultra/Xeon, Ryzen, FX), GPU (GeForce, Radeon, Arc), RAM (Größe und DDR-Typ),
   SSD/NVMe/HDD, Mainboard-Chipsatz und Netzteil (Watt, 80+ Gold). Erkannt werden auch Upgrade-Hinweise wie
   "aufrüstbar bis RTX 4090", "ohne Grafikkarte", Gesuche, Tauschangebote, Defekte, Bundles und Apple/All-in-One-Geräte.
2. **Marktwert (Standard, `market_lookup: true`):** Für CPU, GPU und RAM sucht die App bundesweit in
   *PC-Zubehör & Software* nach genau diesem Teil. Sie nimmt nur Angebote, deren Titel genau diese eine Komponente nennt
   (keine Komplett-PCs, Ti-Varianten, Bundles, Gesuche oder Defekte). Wert = Median × 0,9, weil Angebotspreise meist über den
   Verkaufspreisen liegen. Der Faktor 0,9 ist eine Annahme. Die Ergebnisse werden 3 Tage zwischengespeichert.
3. **Katalog (`data/prices.yaml`):** Rückfall, wenn zu wenige Angebote gefunden werden. Außerdem Formeln für SSD/HDD (€/TB),
   Mainboard (nach Chipsatz) und Netzteil (nach Watt). **Die Katalogwerte sind Schätzungen ohne Quelle.** Bei Bedarf anpassen.
4. **Annahmen bei Komplett-PCs:** Nicht genannte Teile, die verbaut sein müssen (Mainboard nach Sockel, Netzteil, Gehäuse/Kühler),
   werden pauschal und niedrig angesetzt und im Report kursiv markiert (`assume_missing: false` schaltet das ab).

**Deal**, wenn der Teilewert mindestens `min_savings_eur` (100 €) **und** `min_ratio` (25 %) über dem Preis liegt.
Gesuche, Tausch, Defekte und Apple/All-in-One-Geräte zählen nie als Deal. Nicht erkannte Teile erhöhen den Wert nicht.
Der Teilewert ist bei unvollständigen Beschreibungen also eher eine Untergrenze.

## Telegram-Benachrichtigung

1. In Telegram `@BotFather` anschreiben, `/newbot`, Token kopieren.
2. Dem eigenen Bot eine Nachricht schicken, dann `https://api.telegram.org/bot<TOKEN>/getUpdates` öffnen und `chat.id` ablesen.
3. In `config.yaml` unter `notify.telegram` eintragen (oder als Umgebungsvariablen `TELEGRAM_BOT_TOKEN` / `TELEGRAM_CHAT_ID`)
   und `enabled: true` setzen.

## Optional: Erkennung mit Claude

Frei formulierte Beschreibungen ("i5 der 8. Gen", "Speicher: 2x 1 TB") erkennt Claude zuverlässiger als die Regeln.
Claude liest nur die Komponenten aus, die Preise kommen weiter aus Marktabfrage und Katalog.

```bash
pip install "anthropic>=2.25"
ant auth login   # or set ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart
```

Danach in `config.yaml` `llm.enabled: true` setzen. Standardmodell ist `claude-opus-5-6` (setzt 30 Tage Datenaufbewahrung
bei Anthropic voraus, sonst `claude-opus-5-5` eintragen). Lehnt das Modell eine Anfrage ab, springt automatisch ein anderes Modell
ein (serverseitige `fallbacks`). Grobe Kostenschätzung: etwa 1–3 Cent pro Anzeige. Schlägt die Anfrage fehl, nutzt die App die Regeln.
`report --reeval` übernimmt bereits per KI erkannte Anzeigen, ohne die API erneut aufzurufen.

## Dauerbetrieb

- **Windows:** Aufgabenplanung → Aufgabe bei Anmeldung: `C:\pfad\.venv\Scripts\python.exe -m pcdeal run`,
  "Starten in" = Projektordner.
- **Linux/Raspberry Pi:** z.B. `screen`/`tmux` oder ein systemd-Dienst mit `ExecStart=/pfad/.venv/bin/python -m pcdeal run`
  und `WorkingDirectory=/pfad`.

## Grenzen

- Die Kleinanzeigen-AGB untersagen automatisierte Abrufe. Die App ist nur für den privaten Gebrauch gedacht und arbeitet mit
  Pausen (3–7 s pro Seite, 10 min pro Runde, max. 6 Marktabfragen pro Runde). Bei Sperren (403/Captcha) verlängert sie die
  Wartezeit automatisch. Eine IP-Sperre ist trotzdem möglich.
- Ändert Kleinanzeigen das HTML-Layout, muss `pcdeal/scraper.py` angepasst werden. Zuletzt geprüft am 22.12.2026.
- Ohne Modellnummer ("i7 CPU", "Lenovo PC") kann die App nichts bewerten. Solche Anzeigen bekommen einen Hinweis im Report.

## Tests

```bash
pip install pytest
python -m pytest
```
