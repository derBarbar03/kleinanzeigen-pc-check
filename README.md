# PC-Check – Kleinanzeigen PC-Bewertung

Windows-Programm (Rust, eigene Oberfläche), das neue Anzeigen in der Kategorie **PCs** im Umkreis von **35 km um Herrenberg**
überwacht. Es liest die verbauten Komponenten aus der Beschreibung, ermittelt für jedes Teil den aktuellen Marktwert und vergleicht die
Summe mit dem Verkaufspreis. Die Teilepreise stammen **nur aus Kleinanzeigen und eBay**. Gibt es zu wenige Vergleichspreise, zeigt die App
**„keine Daten“** an. Die App braucht keine KI: Die Erkennung läuft komplett über eigene Algorithmen.

## Start

1. `pc-check.exe` herunterladen und starten. Eine Installation ist nicht nötig.
2. **▶ Überwachung starten** drücken. Beim ersten Mal durchsucht die App **alle** Ergebnisseiten (Komplett-Durchlauf) und liest
   die gefundenen Anzeigen nach und nach (60 pro Runde, danach geht es nach 1 Minute weiter). Danach prüft sie alle 10 Minuten nur
   die neuesten Seiten, bis eine Seite keine neuen Anzeigen mehr enthält. Einmal am Tag läuft wieder ein Komplett-Durchlauf. Er
   erkennt auch verkaufte oder gelöschte Anzeigen und markiert sie als „nicht mehr online“; nach 14 Tagen werden sie gelöscht.
3. Eine Anzeige in der Liste anklicken. Rechts stehen die erkannten Teile, ihr Wert, die Quelle mit Links zur Suche, die Textstelle
   der Erkennung sowie die **Fahrt** (Dauer, Strecke, Kosten für Hin- und Rückfahrt).
4. Eine bestimmte Anzeige prüfen: den **Kleinanzeigen-Link oben ins Feld einfügen** und „Bewerten“ drücken (oder Enter). Das geht
   auch während einer laufenden Runde und auch für Anzeigen außerhalb des Suchgebiets.

Einstellungen, Anzeigen und Teilepreise liegen in `%APPDATA%\PC-Check`. Gespeichert wird **platzsparend** (gzip-komprimiert, nur
Rohdaten der Anzeigen; Erkennung und Bewertung werden beim Laden neu berechnet). Beim Start sind alle Anzeigen und Preise sofort
da, es muss nichts erneut abgerufen werden. Teilepreise, die älter als die Merkdauer (3 Tage) sind, bleiben in Gebrauch und werden
im Hintergrund aufgefrischt. Die Einstellungen zeigen, wie viele Anzeigen und Preise gespeichert sind und wie groß die Dateien sind.

| Reiter | Inhalt |
|---|---|
| Anzeigen | Liste mit Preis, Worst Case, möglichem Wert, Differenz (Worst Case minus Preis) und Status. Filter: Deals, mögliche Deals, Komplett-PCs |
| Text prüfen | Beliebigen Anzeigentext einfügen und bewerten, zum Testen der Erkennung (Links gehören ins Feld oben) |
| Einstellungen | Ort, Umkreis, Intervall, Preisquellen, Preisbasis, Deal-Schwellen, Telegram |
| Protokoll | Was die App gerade tut |

## So kommen die Preise zustande

Für jedes erkannte Teil baut die App eine Suche (z.B. „rtx 3060“, „16gb ddr4“, „1tb nvme“, „b550 mainboard“, „netzteil 650w“):

- **Kleinanzeigen**: aktuelle Angebote bundesweit in *PC-Zubehör & Software*
- **eBay**: verkaufte, gebrauchte Artikel, also tatsächlich gezahlte Preise

Gibt es auf der ersten Ergebnisseite weniger als 8 passende Angebote, liest die App die zweite Seite dazu. Formatierte Kapazitäten
werden auf die Nenngröße gerundet (932 GB → 1 TB, 465 GB → 500 GB).

Gezählt werden nur Treffer, deren Titel **genau dieses Teil** beschreibt. Aussortiert werden andere Modelle (RTX 3070 Ti bei Suche nach
RTX 3070), Komplett-PCs, Bundles, Gesuche, Tauschangebote, Defekte und Zubehör wie Backplates. Der Wert ist der Median nach Entfernen von
Ausreißern. Unter den Standard-Einstellungen gilt:

- Es braucht mindestens 4 passende Treffer, sonst steht dort „keine Daten“.
- Bei vorhandenen eBay-Verkaufspreisen haben diese Vorrang, sonst gelten die Kleinanzeigen-Angebote.
- Zur Auswahl stehen auch: Kleinanzeigen bevorzugen, Mittelwert beider Quellen oder der jeweils niedrigere Wert.

Jede Anzeige bekommt **zwei Werte**:

| Wert | Was zählt |
|---|---|
| **Worst Case** | Nur Teile, die in der Anzeige genau genannt sind und Marktdaten haben |
| **Möglich** (blau) | Worst Case plus Schätzungen für mögliche Teile |

**Nicht eingerechnet** werden Netzteil, Gehäuse und HDDs. Sie stehen in der Detailansicht unter „Nicht eingerechnet“; für sie fragt
die App auch keine Preise ab. Das lässt sich in den Einstellungen abschalten.

**Schätzungen für mögliche Teile** sind blau mit ◇ markiert und zählen nur zum möglichen Wert:

- Teile mit ungenauer Angabe („i5 8. Gen“) über ein typisches Modell der Generation (i5-8500)
- Speicher ohne Typangabe („| 1TB |“), weil es auch eine HDD sein könnte
- ein nicht genanntes Mainboard in einem Komplett-PC: Durchschnitt aller Boards für den Sockel der CPU
- Fehlen RAM oder SSD, steht „Nicht angegeben“ beim Hinweis. Fehlt einem genannten Teil der Marktpreis, ist der Worst Case eine
  Untergrenze („≥ 450 €“).

Unter jedem bewerteten Teil stehen der Suchbegriff und **Direktlinks zur Kleinanzeigen- und zur eBay-Suche**, auch wenn dort nichts
gefunden wurde. So lässt sich jeder Wert nachprüfen.

**„Preis wird noch abgefragt“** heißt: Für dieses Teil wurde noch nicht gesucht (nicht: nichts gefunden). Die App fragt nacheinander
mit Pausen ab, höchstens 120 Preise pro Runde. Fehlende Preise schon gelesener Anzeigen kommen in jeder Runde zuerst dran; neue
Anzeigen liest die App nur, solange Abfragen übrig sind, damit sie nicht ohne Preise erscheinen. Wird eine Anzeige mit fehlenden
Preisen geöffnet, fragt die App diese sofort ab. **„Preise neu abfragen“** in der Detailansicht holt alle Preise einer Anzeige frisch.

**Deal** (Standard): Worst Case mindestens 100 € **und** 25 % über dem Preis. Reicht es nur mit den Schätzungen, zeigt die Liste
„◇ möglicher Deal“. Gesuche, Tauschangebote, mögliche Defekte, Komplettgeräte (Apple, All-in-One, Laptop, Mini-PC mit Mobil-CPU) und
Sammelanzeigen zählen nie als Deal.

## Fahrt zum Angebot

Jede Anzeigenseite enthält die ungefähre Lage des Angebots (Postleitzahl-Bereich). Startpunkt ist der Mittelpunkt des Suchorts
(Herrenberg) oder ein eigener Startpunkt aus den Einstellungen.

- **Strecke und Dauer** berechnet der freie Routingdienst OSRM auf Basis von OpenStreetMap (höchstens eine Anfrage pro Sekunde;
  Ergebnisse werden gespeichert). Ist er nicht erreichbar, schätzt die App aus der Luftlinie (× 1,3, 60 km/h) und schreibt das dazu.
- **Kosten** für Hin- und Rückfahrt = 2 × Strecke × Verbrauch × Spritpreis (Standard 7 l/100 km und 1,75 €/l, beides einstellbar,
  optional weitere Kosten pro km). Die Detailansicht zeigt außerdem den Preis inklusive Fahrt, die Differenz zum Worst Case
  inklusive Fahrt und einen Link zur Route auf OpenStreetMap.

## Erkennung ohne KI

Die Beschreibung wird normalisiert und in Segmente zerlegt (Zeilen, Aufzählungen, `|`). Feld-Labels wie „CPU:“, „Grafikkarte“,
„Arbeitsspeicher:“ oder „Netzteil“ erkennt die App, auch wenn der Wert erst in der nächsten Zeile steht. Danach laufen eigene Erkenner je
Kategorie:

- **CPU**: Intel Core i3–i9 aller Generationen (Desktop und Mobil, z.B. 1135G7), Core Ultra, N100, Pentium/Celeron, Xeon, Core 2,
  AMD Ryzen (auch Pro, X3D, Mobil, Threadripper, Ryzen AI), Athlon, FX, A-Serie, Phenom sowie Angaben wie „i5 der 8. Generation“
- **Grafikkarte**: GeForce GT/GTX/RTX inkl. Ti/Super, Titan, Quadro, RTX A/T, Radeon RX/Vega/VII/R9/HD/Pro, Intel Arc. Dazu der
  VRAM, auch wenn er vor dem Namen steht („16GB Gigabyte RTX 5080“). Ohne Präfix („Palit 3070 GamingPro“) zählt eine Nummer nur mit
  Boardpartner- oder Grafik-Kontext.
- **RAM**: Größe, Module (2x8 GB), DDR-Typ, Takt, SO-DIMM. Fehlt der Typ, leitet die App ihn aus Takt oder Plattform ab
  (z.B. AM5 → DDR5). Angaben wie „erweiterbar auf 64 GB“ werden ignoriert.
- **Speicher**: NVMe/M.2, SATA-SSD, HDD über die nächstgelegenen Schlüsselwörter und bekannte Modelle (970 Evo, SN850X, MX500,
  Barracuda …). Mehrfachangaben („2x 1 TB“, „jeweils“), Teilmengen („davon“) und Summen („insgesamt“) werden erkannt.
- **Mainboard** (Chipsatz/Sockel), **Netzteil** (Watt, 80+, Serien wie RM750x), **Gehäuse** und **CPU-Kühler** (bekannte Modelle)

Kontextregeln verwerfen Teile, die nicht verkauft werden: „aufrüstbar bis RTX 4090“, „Netzteil reicht für …“, „statt“, „früher“,
„gegen Aufpreis“, Options- und Upgrade-Blöcke sowie „ohne Grafikkarte“ oder „RAM fehlt“. „Defekt“ zählt nur bei eindeutigen
Formulierungen („startet nicht“, „kein Bild“). Haftungsausschlüsse, „ideal für Bastler“ und behobene Probleme zählen nicht.

Die Regeln sind an 101 echten Anzeigen aus dem 35-km-Umkreis abgeglichen. In den 64 Komplett-PCs fand die App die CPU in 63
Anzeigen, den RAM in 62 und den Speicher in 57. Die übrigen Anzeigen enthalten entweder keine technischen Angaben oder sind Komplettgeräte.

## Grenzen

- **eBay** sperrt automatisierte Abrufe teilweise (HTTP 403). In diesem Fall pausiert die App eBay bis zum nächsten Start und arbeitet
  nur mit Kleinanzeigen. Die Detailansicht zeigt das als „eBay blockiert den Zugriff“ an.
- Die AGB von Kleinanzeigen und eBay untersagen automatisierte Abrufe. Die App ist nur für den privaten Gebrauch gedacht. Sie wartet
  3–7 Sekunden zwischen Seitenabrufen, macht höchstens 40 Preisabfragen pro Runde und merkt sich Preise 3 Tage. Bei Sperren verlängert
  sie die Wartezeit. Eine IP-Sperre ist trotzdem möglich. Der erste Komplett-Durchlauf liest alle Anzeigen im Umkreis und dauert
  entsprechend länger (je nach Anzahl eine bis mehrere Stunden im Hintergrund).
- Der Spritpreis ist ein Standardwert ohne Gewähr; bitte in den Einstellungen an den aktuellen Preis anpassen.
- Ändert Kleinanzeigen das Seitenlayout, muss `src/kleinanzeigen.rs` angepasst werden. Zuletzt geprüft am 22.12.2026.
- Kleinanzeigen-Werte sind Angebotspreise. Tatsächliche Verkaufspreise liegen oft darunter.
- Startet die Oberfläche nicht (alte Grafiktreiber), versucht die App automatisch OpenGL. Erzwingen lässt sich das mit der
  Umgebungsvariable `PC_CHECK_RENDERER=glow`.

## Download

Jeder Push baut über GitHub Actions eine Windows-Exe (Artefakt `pc-check-windows`): unter **Actions → Windows build → neueste
Ausführung → Artifacts** herunterladen (GitHub-Anmeldung nötig, Artefakte werden 90 Tage aufbewahrt).

## Selbst bauen

```bash
cargo build --release
```

Cross-Compile für Windows unter Linux (MinGW):

```bash
rustup target add x86_64-pc-windows-gnu
```
```bash
cargo build --release --target x86_64-pc-windows-gnu --bin pc-check
```

Tests und Kommandozeilen-Werkzeug:

```bash
cargo test
```
```bash
echo "CPU: Ryzen 5 5600X, RTX 3070, 16GB DDR4, 1TB NVMe" | cargo run --bin pccheck-cli -- analyze "Gaming PC"
```

| Pfad | Inhalt |
|---|---|
| `src/text.rs` | Normalisierung, Segmente, Feld-Labels, Kontextregeln |
| `src/extract/` | Erkenner je Kategorie und Zusammenführung |
| `src/market.rs` | Suchanfragen, Titelprüfung, Median, Cache |
| `src/kleinanzeigen.rs`, `src/ebay.rs` | Seiten lesen |
| `src/valuation.rs` | Teilewert, Schätzung fehlender Teile, Deal |
| `src/monitor.rs` | Hintergrund-Überwachung (Komplett-Durchlauf, Warteschlange, Link-Prüfung), Telegram |
| `src/travel.rs` | Fahrtdauer, Strecke, Kosten (OSRM, Schätzung) |
| `src/store.rs` | Einstellungen, komprimierter Speicher |
| `src/main.rs` | Oberfläche (egui) |
