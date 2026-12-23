---
name: minimal-dark-design
description: Das Hausdesign des Nutzers für jede Oberfläche, "Minimal Dark" nach dem gleichnamigen Steam-Theme von SaiyajinK im Millennium-Look. Flach, eckig, fast schwarz, eine Akzentfarbe. Nutze diesen Skill immer, wenn eine Oberfläche gebaut, umgebaut oder neu gestaltet wird, also Desktop-App, GUI, Web-Frontend, Dashboard, Tool, Einstellungsseite, Artifact oder Mockup, in egui, Tauri, Electron, Qt, WPF, Tkinter, HTML/CSS, React oder Tailwind. Das gilt auch, wenn der Nutzer das Design nicht erwähnt, solange er keinen anderen Stil vorgibt. Enthält Farben, Layout mit Seitenleiste, Komponentenregeln, Textstil für Oberflächen und fertigen Code für egui und CSS.
---

# Minimal Dark

Vorbild ist das Steam-Theme **Minimal Dark** von SaiyajinK (github.com/SaiyajinK/Minimal-Dark-for-Steam), wie es in Steam mit Millennium aussieht. Der Nutzer mag dieses Aussehen und will es in allen seinen Programmen wiederfinden. Ziel ist, dass sich eine neue App neben seinem Steam-Client anfühlt wie aus einem Guss.

Der Charakter in einem Satz: fast schwarze Flächen in drei feinen Abstufungen, 1-px-Linien statt Schatten, eckige Kanten, und eine einzige Akzentfarbe für alles, was aktiv, ausgewählt oder wichtig ist.

## Wann nicht

Gibt der Nutzer einen anderen Stil, ein Firmen-Design oder ein helles Theme vor, gilt seine Vorgabe. Bei reinen Kommandozeilen-Programmen ohne Oberfläche ist der Skill nicht gemeint, der Abschnitt "Texte" passt aber auch dort.

## Farben

| Rolle | Wert | Einsatz |
|---|---|---|
| Hintergrund | `#121212` | Inhaltsflächen, Seitenleiste |
| Leiste | `#191919` | Kopfleiste, aktive Navigation, Tabellenkopf, Hover von Zeilen |
| Fläche | `#1e1e1e` | Schaltflächen, Karten, Scroll-Griff |
| Linie | `#262626` | Rahmen, Trennlinien, Navigationskästen |
| Hover | `#2e2e2f` | Fläche unter der Maus |
| Eingabe | `#0c0c0c` | Textfelder |
| Text | `#dcdcdc` | Fließtext |
| Text hell | `#f2f2f2` | Werte, Schaltflächen bei Hover |
| Text weich | `#b9bec4` | nicht aktive Navigation |
| Text leise | `#8b929a` | Nebeninfos, Ort, Datum, Status |
| Grün | `#21d083` | Erfolg, positiv, Haken, Deal |
| Rot | `#f12446` | Fehler, negativ |
| Blau | `#428fd8` | Schätzung, Information, zweite Kategorie |
| Gelb | `#e3b341` | Hinweise, Warnungen |

**Akzent**: Das Theme übernimmt die Windows-Akzentfarbe. Mach es genauso: unter Windows aus der Registry lesen (`HKCU\Software\Microsoft\Windows\DWM`, Wert `AccentColor`, Format 0xAABBGGRR), im Web als CSS-Variable. Rückfall ist Orange `#ca5010`, die Farbe aus dem Referenz-Screenshot des Nutzers. Biete in den Einstellungen "Windows-Farbe" oder eine eigene Farbe an.

Der Akzent kommt nur dorthin, wo er Bedeutung trägt: App-Name, Seitentitel, Abschnittstitel, aktiver Navigationspunkt, Links, Hover-Rahmen, Textcursor, ausgewählte Zeile als dunkle Tönung (Akzent zu etwa 22 % über `#121212`), die Hauptaktion als Akzentrahmen. Große Akzentflächen widersprechen dem minimalen Charakter.

## Form

- **Ecken: 0 px.** Das Theme setzt fast überall `border-radius: 0`. Einzige Ausnahme sind die Navigationskästen mit etwa 3 px und der Scroll-Griff.
- **Keine Schatten, keine Verläufe** auf Flächen. Tiefe entsteht nur durch die drei Grautöne und 1-px-Linien in `#262626`. Popups dürfen einen weichen dunklen Schatten haben.
- **Schaltflächen flach**: Fläche `#1e1e1e`, kein Rahmen, Text `#dcdcdc`. Bei Hover Fläche `#2e2e2f` und 1-px-Rahmen im Akzent. Gedrückt: Fläche leicht zum Akzent getönt.
- **Übergänge** 0,2 bis 0,25 s ease-out.
- **Schrift**: "Motiva Sans" wie Steam, sonst Segoe UI, sonst die Systemschrift. Motiva Sans gehört Valve, also nicht mitliefern, sondern nur nutzen, wenn sie installiert ist. Seitentitel etwa 22 px, Abschnittstitel 15 px, Text 13 bis 14 px, Nebeninfos 11 px.
- **Scrollbalken**: schmal, Spur transparent, Griff `#1e1e1e`, bei Hover im Akzent.

## Layout

Aufbau wie die Millennium-Einstellungen im Referenz-Screenshot:

```
┌──────────────────────────────────────────────────────────────┐
│ Kopfleiste #191919: Aktionen links, Suche/Eingabe rechts     │
├────────────┬─────────────────────────────────────────────────┤
│ App-Name   │ Seitentitel im Akzent                           │
│ (Akzent)   │                                                 │
│            │ [ Breite Aktion ] [ Breite Aktion ]             │
│ ▢ Seite 1  │                                                 │
│ ▣ Seite 2  │ Inhalt: Listen, Tabellen, Formulare             │
│ ▢ Seite 3  │                                                 │
│            │                                                 │
│ Zähler     │                                                 │
│ Status     │                                                 │
└────────────┴─────────────────────────────────────────────────┘
```

- **Seitenleiste** etwa 200 px, Hintergrund `#121212`, rechts eine 1-px-Linie. Oben der App-Name im Akzent, darunter klein eine Kontextzeile in Text leise.
- **Navigationspunkte** über die volle Breite, je ein Kasten mit 1-px-Linie `#262626` und 4 px Abstand. Aktiv: Fläche `#191919`, Rahmen und Schrift im Akzent. Nicht aktiv: Schrift `#b9bec4`.
- **Seitentitel** im Inhaltsbereich oben links im Akzent, ohne Unterstreichung.
- **Breite Aktionen** wie "Install a theme" im Screenshot: mehrere gleich breite, flache Schaltflächen nebeneinander über die Inhaltsbreite.
- **Detailansicht** bei Listen als rechte Spalte, abgetrennt durch eine 1-px-Linie.
- **Tabellen**: Kopf `#191919`, Zeilen sehr dezent gestreift, Hover `#191919`, Auswahl als Akzent-Tönung. Zahlen rechtsbündig oder in eigener Spalte, farbig nur bei Bedeutung, also grün oder rot.
- **Formulare** zweispaltig: Beschriftung links in Text, Feld rechts. Abschnitte mit Titel im Akzent.
- **Listeneinträge** wie im Theme-Eintrag des Screenshots: Titel hell, darunter eine Zeile Beschreibung, darunter Nebeninfo leise, Aktionen rechts.

## Texte

Der Nutzer will Oberflächentexte wie in einem normalen Programm, kurz und prägnant:

- Status und Meldungen in wenigen Wörtern: "eBay gesperrt", nicht "eBay: Fehler (eBay blockiert den Zugriff – pausiert bis zum Neustart)".
- Keine Klammern in sichtbaren Texten. Zusatzinfos mit " · " trennen oder in eine eigene Zeile setzen.
- Keine Emojis. Links dürfen mit dem ASCII-Pfeil "->" enden. Ein Zeichen wie ★ oder ◇ nur für den einen oder zwei wichtigsten Zustände.
- Gleichartige Meldungen zusammenfassen: "Fehlt: Netzteil, Speicher" statt zwei Warnzeilen.
- Keine Wiederholung derselben Info an zwei Stellen.
- Bei deutscher Oberfläche Dezimalkomma und Tausenderpunkt: "1.600 €", "3,5 s". Einheiten als Suffix am Feld statt "(Minuten)" in der Beschriftung.

## Umsetzung

Lies die Datei für das Framework des Projekts, bevor du Code schreibst:

- **egui / eframe (Rust)**: `references/egui.md`. Fertiges Modul `theme.rs` mit Farben, Stil, Schrift, Windows-Akzent und Bausteinen für Navigation, Seitentitel und breite Schaltflächen.
- **Web** (HTML/CSS, React, Vue, Svelte, Tailwind, Tauri, Electron, Artifacts): `references/web.md`. CSS-Variablen, Grundstile aller Komponenten, Tailwind-Erweiterung.
- **Andere** (Qt/PySide, WPF, Tkinter, Flutter, SwiftUI …): `references/other.md`. Zuordnung der Farben auf die jeweiligen Stilsysteme.

Lege die Farben immer an einer Stelle als Konstanten oder Variablen ab, damit eine spätere Änderung, etwa eine andere Akzentfarbe, nur eine Datei betrifft.

## Prüfen

Wenn sich die Oberfläche starten oder rendern lässt, mach einen Screenshot und prüfe:

1. Sind alle Ecken eckig, gibt es keine bunten Flächen außer der Auswahl-Tönung?
2. Ist der Akzent nur an den genannten Stellen, und ist genau ein Navigationspunkt aktiv?
3. Heben sich Kopfleiste `#191919`, Hintergrund `#121212` und Schaltflächen `#1e1e1e` sichtbar, aber leise voneinander ab?
4. Sind alle Texte kurz, ohne Klammern und ohne Emojis?
