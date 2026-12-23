---
name: minimal-dark-design
description: Das Hausdesign des Nutzers für jede Oberfläche, "Minimal Dark" nach dem gleichnamigen Steam-Theme von SaiyajinK im Millennium-Look. Flach, fast schwarz, 1-px-Linien, eine Akzentfarbe, die bei Hover Rahmen und Text färbt. Nutze diesen Skill immer, wenn eine Oberfläche gebaut, umgebaut oder neu gestaltet wird, also Desktop-App, GUI, Web-Frontend, Dashboard, Tool, Einstellungsseite, Artifact oder Mockup, in egui, Tauri, Electron, Qt, WPF, Tkinter, HTML/CSS, React oder Tailwind. Das gilt auch, wenn der Nutzer das Design nicht erwähnt, solange er keinen anderen Stil vorgibt. Enthält Farben, Zustände, Layout mit Seitenleiste, Komponentenregeln, Textstil für Oberflächen und fertigen Code für egui und CSS.
---

# Minimal Dark

Vorbild ist das Steam-Theme **Minimal Dark** von SaiyajinK (github.com/SaiyajinK/Minimal-Dark-for-Steam, Version 6.8), wie es in Steam mit Millennium aussieht. Der Nutzer will dieses Aussehen in allen seinen Programmen wiederfinden. Eine neue App soll sich neben seinem Steam-Client anfühlen wie aus einem Guss.

Alle Werte unten stammen aus dem CSS des Themes, mit den Standard-Optionen aus `skin.json`. Wo eine Regel für Apps abgeleitet ist und im Theme kein direktes Vorbild hat, steht **abgeleitet** dabei.

Der Charakter in einem Satz: fast schwarze Flächen in wenigen Stufen, 1-px-Linien in `#262626` statt Schatten, und eine Akzentfarbe, die erst bei Hover, Fokus oder Auswahl auftaucht, dann aber an Rahmen und Text zugleich.

## Wann nicht

Gibt der Nutzer einen anderen Stil, ein Firmen-Design oder ein helles Theme vor, gilt seine Vorgabe. Bei reinen Kommandozeilen-Programmen ohne Oberfläche ist der Skill nicht gemeint, der Abschnitt "Texte" passt aber auch dort.

## Farben

Die Theme-Variablen heißen `--minimal_dark_*`. Der Name steht dabei, damit sich Werte im Original nachschlagen lassen.

| Rolle | Wert | Theme-Variable | Einsatz |
|---|---|---|---|
| Hintergrund | `#121212` | `blacker_alt` | Inhalt, Seitenleiste, Dialoge, Schaltflächen in Ruhe |
| Leiste | `#191919` | `blacker` | Kopfleiste, aktiver Navigationspunkt, Hover von Menüeinträgen, Eingabe mit Fokus |
| Fläche | `#1e1e1e` | `black` | Hover von Schaltflächen, Listen-Hover |
| Linie | `#262626` | `be_grey` | Rahmen, Trennlinien, Eingabefelder, Menüfläche, Scroll-Griff |
| Hover hell | `#2e2e2f` | `greyblack` | Eingabe bei Hover, Fläche der Hauptaktion |
| Menürahmen | `#393939` | | Rahmen um Menüs und Kontextmenüs |
| Tief | `#101010`, `#0c0c0c` | `blacker_alt1`, `blacker_alt2` | Vertiefungen, selten |
| Text | `#dcdcdc` | `less_white` | Fließtext |
| Text Eingabe | `#dfe3e6` | | Text in Eingabefeldern |
| Text hell | `#ffffff` | | Listenzeile bei Hover, gedrückte Elemente |
| Text weich | `#b9bec4` | `topgrey1` | nicht aktive Navigation |
| Text leise | `#8b929a` | `topgrey` | Menüs der Kopfleiste, Nebeninfos, Platzhalter |
| Vorhanden | `#d6cab7` | `installed_games` | Listeneinträge, die da oder einsatzbereit sind |
| Läuft | `#06e39d` | `status_green` | läuft, online, Starten |
| Fortschritt | `#21d083` | `progress_bar` | Fortschrittsbalken, Sync, Erfolg |
| Blau | `#2699ff` | | Laden, Aktualisieren, Information |
| Rot | `#f12446` | `red2` | Stoppen, Fehler, negativ |
| Gelb | `#ffc82c` | | Hinweise, Warnungen |

**Akzent**: Das Theme nimmt die Systemfarbe, die Millennium als `--SystemAccentColor` liefert, unter Windows also die Windows-Akzentfarbe. Mach es genauso: unter Windows aus der Registry lesen (`HKCU\Software\Microsoft\Windows\DWM`, Wert `AccentColor`, Format 0xAABBGGRR), im Web als CSS-Variable. Rückfall ist Orange `#ca5010`, die Farbe aus dem Referenz-Screenshot des Nutzers. Biete in den Einstellungen "Windows-Farbe" oder eine eigene Farbe an.

Der Akzent erscheint im Theme an diesen Stellen: Hover-Rahmen und Hover-Text fast aller Elemente, aktiver Navigationspunkt, Dialog- und Seitentitel, App-Name, Links, Fokus-Kante von Eingaben, Haken von Checkboxen, Scroll-Griff bei Hover, obere Kante von Meldungen, Unterstrich des aktiven Tabs, Icons in Menüs bei Hover. Große Akzentflächen gibt es nicht. Einzige Ausnahme ist der gedrückte Zustand von Segment-Schaltern.

**OLED-Variante**, wenn der Nutzer sie will: Hintergrund `#000000`, Leiste `#080808`, Fläche `#141414`, Linie `#181818`.

## Zustände

Das ist der Kern des Themes. Fast jedes bedienbare Element folgt derselben Grammatik:

| Zustand | Fläche | Rahmen 1 px | Text |
|---|---|---|---|
| Ruhe | `#121212` | `#262626` | `#dcdcdc` |
| Hover | eine Stufe heller, `#191919` oder `#1e1e1e` | Akzent | Akzent |
| Gedrückt | wie Hover | Akzent | weiß, dazu innerer Schatten `inset 0 0 8px #000000c2` |
| Ausgewählt | `#191919` | Akzent | Akzent |
| Deaktiviert, **abgeleitet** | wie Ruhe | `#262626` | `#8b929a`, Deckkraft etwa 45 % |

Jeder Wechsel hat einen Übergang von **0,25 s ease-out**. Im Theme steht `transition: .25s ease-out` über 700-mal.

## Form

- **Ecken**: eine einzige Variable. Der Theme-Standard "Rounded" ist **5 px**, die Optionen sind "Square" 0 px und "More rounded" 10 px. Nimm 5 px, außer der Nutzer will es eckig. Fortschrittsbalken haben immer 2 px.
- **Schatten**: Flächen haben keinen. Es gibt nur den inneren Schatten beim Drücken und einen weichen Schatten unter aufgeklappten Listen und Popups, etwa `1px 8px 32px 1px #0009`.
- **Verläufe**: Flächen sind flach. Ausnahme sind Listen: Hover und Auswahl einer Zeile sind ein waagerechter Ausblend-Verlauf, links `#1e1e1e` voll bis zur Hälfte, dann nach rechts durchsichtig. Gruppenköpfe in Listen ebenso, mit `#262626` voll bis 40 %.
- **Über Bildern**: halbdurchsichtiges Grau `rgba(45,45,45,.25)` mit 8 px Weichzeichner, Hover mit Rahmen `#262626` oder Akzent.
- **Schrift**: "Motiva Sans" wie Steam, sonst Segoe UI, sonst die Systemschrift. Motiva Sans gehört Valve, also nicht mitliefern, sondern nur nutzen, wenn sie installiert ist. Eingabefelder in Gewicht 300. Größen: Dialog- und Seitentitel 20 bis 22 px, Abschnittstitel 15 px, Text 13 bis 14 px, Kopfleiste 12 bis 13 px, Listenzeilen 12 px, Nebeninfos 11 px.

## Komponenten

- **Schaltfläche**: Ruhe `#121212` mit Rahmen `#262626`. Hover `#1e1e1e`, Text und Rahmen im Akzent. Gedrückt Text weiß mit innerem Schatten. Übergang hier 0,2 s.
- **Hauptaktion** wie Spielen, Installieren oder Stoppen: Fläche `#2e2e2f`, kein Rahmen, Text und Icon in der Statusfarbe, also Läuft-Grün zum Starten, Blau zum Laden oder Aktualisieren, Rot zum Stoppen. Bei Hover füllt sich die Fläche mit der Statusfarbe, Text wird weiß. Für eine allgemeine Hauptaktion wie "Speichern" dasselbe mit dem Akzent, **abgeleitet**.
- **Eingabefeld**: Fläche `#262626`, kein Rahmen, Text `#dfe3e6` in Gewicht 300, Platzhalter `#8b929a`. Hover `#2e2e2f`. Fokus: Fläche `#191919` und eine 1-px-Kante links im Akzent. Suchfelder mit Lupe links, bei Hover 2 px Akzentkante links.
- **Dropdown**: wie Eingabefeld, bei Hover Fläche `#191919` und Text im Akzent. Aufgeklappte Liste `#1e1e1e` mit weichem Schatten.
- **Checkbox**: 14 px, durchsichtig, Rahmen `#262626`. Hover Rahmen im Akzent, Fläche `#090909`. Angehakt Rahmen und Haken im Akzent, Fläche bleibt durchsichtig. Die Beschriftung färbt sich bei Hover im Akzent.
- **Navigationspunkt** wie die Einstellungs-Tabs: Kasten mit Rahmen `#262626`, Ecken wie überall, Innenabstand 10 px 8 px, Text `#b9bec4`. Hover: Fläche `#121212`, Rahmen und Text im Akzent, Kasten rückt 2 px ein. Aktiv: Fläche `#191919`, Rahmen und Text im Akzent, Kasten rückt 6 px ein. Gedrückt: Text weiß. Die Leiste dahinter ist `#121212` mit Rahmen `#262626`.
- **Menü und Kontextmenü**: Fläche `#262626`, Rahmen `#393939`, Ecken wie überall. Einträge kompakt mit 4 px 10 px Innenabstand und einer 1-px-Kante links in `#1e1e1e`. Hover: Fläche `#191919`, Text und linke Kante im Akzent. Kleine Icons links, bei Hover im Akzent. Öffnen: von links aufdecken, 420 ms, `cubic-bezier(.2,.8,.2,1)`.
- **Kopfleiste**: Leiste `#191919`, Knöpfe darin `#121212`. Menüpunkte 12 px in `#8b929a`, bei Hover Fläche `#191919`, Rahmen und Text im Akzent. Tabs 13 px und 30 px hoch, aneinandergereiht mit Linien `#262626`. Der aktive Tab hat eine dünne Akzentlinie darunter, gedrückt einen inneren Schatten.
- **Listenzeile** wie die Spieleliste: 12 px, Text `#dcdcdc`, Einträge, die vorhanden sind, in `#d6cab7`, nicht vorhandene in `#a3aab9` mit 70 % Deckkraft und dünner. Hover: Text weiß, Ausblend-Verlauf. Ausgewählt: Text fett im Akzent. Zustand als Kante links: läuft gerade 1 px Läuft-Grün plus grüne Tönung von 12 % im Verlauf, Aktualisierung ausstehend 2 px Läuft-Grün, bei Hover 5 px.
- **Karte oder Kachel**: Fläche `#121212` oder `#141414`, Rahmen `#262626`. Hover: Fläche `#181818`, Rahmen im Akzent, Titel im Akzent.
- **Dialog**: Fläche `#121212`, 20 px Innenabstand, Titel im Akzent.
- **Meldung**: Fläche `#121212`, oben eine 1-px-Linie im Akzent, sonst ohne Rahmen. Nur die Ecke oben links ist gerundet.
- **Scrollbalken**: 12 px breit, Spur durchsichtig, Griff `#262626` mit 2 px durchsichtigem Rand, sichtbar also 8 px, Ecken wie überall. Hover: Griff im Akzent. Beim Ziehen im Akzent, und der Rand schrumpft auf 1 px, der Griff wird also breiter.
- **Fortschrittsbalken**: `#21d083`, Ecken 2 px, Spur `#262626`.
- **Tabelle**, **abgeleitet**, das Theme hat keine: Kopf `#191919` mit Text weiß, Trennlinien `#262626`, Zeilen-Hover mit Ausblend-Verlauf, Auswahl als Akzent-Tönung von etwa 22 % über `#121212`. Zahlen rechtsbündig, farbig nur bei Bedeutung.

## Layout

Aufbau wie die Millennium-Einstellungen im Referenz-Screenshot des Nutzers:

```
┌──────────────────────────────────────────────────────────────┐
│ Kopfleiste #191919: Aktionen links, Suche/Eingabe rechts     │
├────────────┬─────────────────────────────────────────────────┤
│ App-Name   │ Seitentitel im Akzent                           │
│ (Akzent)   │                                                 │
│            │ [ Breite Aktion ] [ Breite Aktion ]             │
│ ▢ Seite 1  │                                                 │
│  ▣ Seite 2 │ Inhalt: Listen, Tabellen, Formulare             │
│ ▢ Seite 3  │                                                 │
│            │                                                 │
│ Zähler     │                                                 │
│ Status     │                                                 │
└────────────┴─────────────────────────────────────────────────┘
```

- **Seitenleiste** etwa 200 px, Hintergrund `#121212`, rechts eine 1-px-Linie `#262626`. Oben der App-Name im Akzent, darunter klein eine Kontextzeile in Text leise.
- **Navigationspunkte** über die volle Breite, wie unter Komponenten beschrieben, mit 4 px Abstand. Der aktive Punkt rückt ein.
- **Tabs statt Seitenleiste** für kleine Dialoge und Einstellungsfenster: Das Theme stellt die Millennium-Tabs standardmäßig waagerecht oben dar, mit 3 px Abstand und 12 px 16 px Innenabstand der Leiste. Gleiche Kästen wie die Navigationspunkte.
- **Seitentitel** im Inhaltsbereich oben links im Akzent, ohne Unterstreichung.
- **Breite Aktionen** wie "Install a theme" im Screenshot: mehrere gleich breite Schaltflächen nebeneinander über die Inhaltsbreite.
- **Detailansicht** bei Listen als rechte Spalte, abgetrennt durch eine 1-px-Linie.
- **Formulare** zweispaltig: Beschriftung links, Feld rechts. Abschnitte mit Titel im Akzent.
- **Listeneinträge** wie im Theme-Manager: Titel hell, darunter eine Zeile Beschreibung, darunter Nebeninfo leise, Aktionen rechts.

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

- **egui / eframe (Rust)**: `references/egui.md`. Fertiges Modul `theme.rs` mit Farben, Stil, Schrift, Windows-Akzent und Bausteinen für Navigation, Titel, Hauptaktion, breite Schaltflächen und Listenzeilen mit Verlauf.
- **Web** (HTML/CSS, React, Vue, Svelte, Tailwind, Tauri, Electron, Artifacts): `references/web.md`. CSS-Variablen, Grundstile aller Komponenten, Tailwind-Erweiterung.
- **Andere** (Qt/PySide, WPF, Tkinter, Flutter, SwiftUI …): `references/other.md`. Zuordnung der Farben auf die jeweiligen Stilsysteme.

Lege Farben und den Eckenradius immer an einer Stelle als Konstanten oder Variablen ab, damit eine spätere Änderung, etwa eine andere Akzentfarbe oder eckige Kanten, nur eine Datei betrifft.

## Prüfen

Wenn sich die Oberfläche starten oder rendern lässt, mach einen Screenshot und prüfe:

1. Haben alle Rahmen 1 px in `#262626`, und ist der Eckenradius überall derselbe?
2. Färbt Hover bei Schaltflächen, Navigation und Menüs Rahmen und Text im Akzent, und ist genau ein Navigationspunkt aktiv?
3. Gibt es keine Akzentflächen, keine Schatten auf Flächen und Verläufe nur in Listenzeilen?
4. Sind Eingabefelder `#262626` ohne Rahmen, mit Akzentkante links bei Fokus?
5. Heben sich Kopfleiste `#191919` und Hintergrund `#121212` sichtbar, aber leise voneinander ab?
6. Sind alle Texte kurz, ohne Klammern und ohne Emojis?
