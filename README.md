# PC-Check – Kleinanzeigen PC-Bewertung

Windows-Programm (Rust, eigene Oberfläche), das neue Anzeigen in der Kategorie **PCs** im Umkreis von **35 km um Herrenberg**
überwacht. Es liest die verbauten Komponenten aus der Beschreibung, ermittelt für jedes Teil den aktuellen Marktwert und vergleicht die
Summe mit dem Verkaufspreis. Die Gebrauchtwerte stammen **nur aus Kleinanzeigen und eBay**, Geizhals und Amazon liefern den Neupreis als
Obergrenze. Gibt es zu wenige Vergleichspreise, zeigt die App **„Keine Daten“** an. Die App braucht keine KI: Die Erkennung läuft komplett über eigene Algorithmen.

## Start

1. `pc-check.exe` herunterladen und starten. Eine Installation ist nicht nötig.
2. **Überwachung starten** drücken. Beim ersten Mal durchsucht die App **alle** Ergebnisseiten (Komplett-Durchlauf) und liest
   die gefundenen Anzeigen nach und nach (60 pro Runde, danach geht es nach 1 Minute weiter). Danach prüft sie alle 10 Minuten nur
   die neuesten Seiten, bis eine Seite keine neuen Anzeigen mehr enthält. Einmal am Tag läuft wieder ein Komplett-Durchlauf. Er
   erkennt auch verkaufte oder gelöschte Anzeigen und markiert sie als „Offline“; nach 14 Tagen werden sie gelöscht.
3. Eine Anzeige in der Liste anklicken. Rechts stehen die erkannten Teile, ihr Wert, die Quelle mit Links zur Suche, die Textstelle
   der Erkennung sowie die **Fahrt** (Dauer, Strecke, Kosten für Hin- und Rückfahrt).
4. Eine bestimmte Anzeige prüfen: den **Kleinanzeigen-Link oben ins Feld einfügen** und „Bewerten“ drücken (oder Enter). Das geht
   auch während einer laufenden Runde und auch für Anzeigen außerhalb des Suchgebiets.

Einstellungen, Anzeigen und Teilepreise liegen in `%APPDATA%\PC-Check`. Gespeichert wird **platzsparend** (gzip-komprimiert, nur
Rohdaten der Anzeigen; Erkennung und Bewertung werden beim Laden neu berechnet). Beim Start sind alle Anzeigen und Preise sofort
da, es muss nichts erneut abgerufen werden. Teilepreise, die älter als die Merkdauer (3 Tage) sind, bleiben in Gebrauch und werden
im Hintergrund aufgefrischt. Die Einstellungen zeigen, wie viele Anzeigen und Preise gespeichert sind und wie groß die Dateien sind.

**Merken, Ausblenden, Notiz**: In der Detailansicht lässt sich eine Anzeige merken, ausblenden oder mit einer Notiz versehen, etwa
Termin oder Gegenangebot. Der Anfang der Notiz steht in der Liste gelb vor dem Ort, ganz beim Darüberfahren. Gemerkte Anzeigen tragen ★ und stehen unter dem Filter „Gemerkt“, auch wenn sie offline sind.
Ausgeblendete erscheinen nur noch unter „Ausgeblendet“. Unter Einstellungen → Deal → **Ausschließen** stehen Wörter wie
`defekt, bastler, suche`: Anzeigen mit einem davon in Titel oder Beschreibung gelten als ausgeblendet und werden nicht gemeldet,
gemerkte bleiben sichtbar. Schneller geht es mit Rechtsklick auf eine Zeile der Liste: Öffnen, Link kopieren,
Merken, Ausblenden. Mit den Pfeiltasten wechselt die Auswahl zur nächsten oder vorigen Anzeige, Enter
öffnet sie im Browser.

**Preis gesenkt**: Ändert der Verkäufer den Preis, merkt sich die App den alten. Die Liste zeigt „vorher 500 €“, die Detailansicht
den Verlauf, der Filter „Preis gesenkt“ alle Anzeigen, die billiger geworden sind. Wird eine Anzeige dadurch zum Deal, meldet die
App sie. Wird eine gemerkte Anzeige billiger, kommt eine eigene Meldung „Preis gesenkt“.

**Meldungen**: Deals kommen als Windows-Benachrichtigung, ein Klick öffnet die Anzeige. Dazu auf Wunsch über Telegram, „Testnachricht senden“ prüft Bot-Token und Chat-ID, das Ergebnis steht im Protokoll.

**Bestand und Wiederverkauf**: Wer einen PC kauft und die Teile einzeln verkauft, wählt in der Detailansicht oder per Rechtsklick
in der Liste „Gekauft · in den Bestand“. Für Käufe außerhalb der Suche, etwa auf eBay, den Text unter „Text prüfen“
einfügen, auswerten und dort „Gekauft · in den Bestand“ wählen. Solche Anzeigen tragen in der Liste ein grünes „Bestand“. Kaufpreis, Fahrtkosten und alle erkannten Teile mit ihrem Marktwert landen auf der Seite **Bestand**. Dort hat jedes Teil
einen Status (im Lager, inseriert, verkauft, behalten), ein Angebot, den Erlös und die Kosten beim Verkauf. Oben stehen investiert,
erlöst, Gewinn bisher, Wert im Lager, verkaufte und offene Teile und wie viele Tage ein Teil im Schnitt bis zum Verkauf braucht.
Kopieren eines Inserats setzt ein Teil aus dem Lager auf „Inseriert“. „Inseriert“ schlägt einen glatten Preis aus dem Marktwert vor und zählt die Tage im Inserat, ab 21 Tagen gelb als Hinweis, den
Preis zu senken. „Verkauft“ belegt Datum, Erlös (Angebot oder glatter Marktwert) und die Kosten je Teil aus den Einstellungen vor.
„Marktwerte abfragen“ holt für die offenen Teile eines Kaufs aktuelle Marktwerte wie unter „Text prüfen“, auch für Käufe von
Hand, und ergänzt bei Teilen von Hand die erkannte Kategorie. Beim Darüberfahren über den Marktwert steht, woher er kommt, der Wert beim Kauf und die Spanne mit der Zahl der Angebote, etwa
„11 Angebote · 150–200 €“. Sind CPU und Mainboard
eines Kaufs noch offen, kopiert „Aufrüstkit“ ein gemeinsames Inserat für CPU, Mainboard und RAM mit Gesamtpreis. Frei zusammenstellen
geht mit den Haken vor den Teilen, auch über mehrere Käufe hinweg, etwa für einen PC aus dem Lager: „Paket-Inserat kopieren“ oben
nimmt alle gewählten Teile mit Gesamtpreis. Je Kauf steht die
erwartete Rendite, unten auf der Seite je Kategorie, wie viele Teile verkauft sind, zu wie viel Prozent vom Marktwert und nach wie
vielen Tagen: So lassen sich die nächsten Preise besser ansetzen. Gehäuse bekommen im Inserat „nur Abholung“. Unter „Verkäufe“ stehen die Verkäufe je Monat und für das laufende Jahr
je Plattform Anzahl und Umsatz neben der Meldegrenze der Plattformen an das Finanzamt (30 Verkäufe oder 2.000 € im Jahr, je Plattform, laut
Plattformen-Steuertransparenzgesetz), ab 80 % gelb. Gezählt wird nur, was im Bestand steht, keine Steuerberatung. „Inserat“ kopiert (Rechtsklick: „Schnell verkaufen“ 10 % unter Marktwert, „Mit Luft zum Verhandeln“ 10 % darüber, oder für
eBay mit längerem Titel und Preisvorschlägen statt VB)
Titel, Text mit dem eingetragenen Zustand (etwa „mit OVP“) und Preisvorschlag für Kleinanzeigen in die Zwischenablage, der Text unter jedem Inserat steht in den Einstellungen unter
Wiederverkauf. „eBay“ öffnet die verkauften Angebote zum Teil, „KA“ die aktuellen Angebote auf Kleinanzeigen, also die Konkurrenz. Liegt ein
Angebot mehr als 15 % über dem Marktwert, steht daneben gelb „über Markt“. Bei solchen und lange inserierten Teilen senkt „-10 %“
das Angebot glatt gerundet. Oben steht zusätzlich, wie viel Geld noch in Käufen gebunden ist. Neben dem Marktwert steht, wie er sich seit dem Kauf bewegt hat,
fallend gelb: dann lieber bald verkaufen. Kaufdatum und Verkaufsdatum lassen sich als TT.MM.JJJJ ändern, etwa für
nachgetragene Verkäufe. Verkaufte Teile bekommen den Kanal (Kleinanzeigen, eBay, anderswo), die Suche über der
Liste findet Teile und Käufe, Strg+F springt hinein. „Als CSV“ speichert den ganzen Bestand für Excel. Die Auswahl über der Liste zeigt offene Teile, nur Lager, nur inserierte, lange
inserierte (ab 21 Tagen), verkaufte oder alles. Teile im Lager zeigen, seit wie vielen Tagen sie dort liegen, ab 14 Tagen gelb als Hinweis zu
inserieren. Die Käufe lassen sich nach neuesten, ältesten offenen oder dem höchsten erwarteten Gewinn sortieren. Verkaufte Teile stehen als „zu versenden“ in der Seitenleiste und unter den offenen Teilen, bis „Übergeben“ sie
abhakt. Die Seitenleiste zählt Teile im Lager, inserierte, lange inserierte und noch zu versendende. Einmal am Tag erinnert eine
Windows-Meldung, wenn etwas zu versenden ist, lange inseriert oder lange im Lager liegt, nicht in der Ruhezeit. Gespeichert wird
in `bestand.json` im Datenordner, vor dem ersten Speichern eines Tages liegt der alte Stand als Sicherung in `sicherung/`, die
letzten 14 Tage bleiben.

**Einzelteile und Bundles**: Neben PCs durchsucht PC-Check auch „PC-Zubehör & Software“ im Umkreis. Geöffnet werden nur Anzeigen,
deren Titel eine CPU, Grafikkarte, ein Mainboard, RAM, eine SSD oder ein Bundle/Aufrüstkit nennt, Drucker, Monitore und Zubehör bleiben
draußen, ebenso Leerkartons und Teile von Teilen wie ein einzelner Grafikkarten-Kühler (mit „mit“ oder „inkl.“ davor gehört er zum Teil). Einzelteile und Bundles haben eigene Deal-Schwellen (Standard 40 € Ersparnis und Faktor 1,3), weil ein RAM-Kit selten 100 €
spart, und jedes Teil mit Marktwert zählt, nicht nur CPU oder Grafikkarte. Bei „Versand möglich“ zählen die Versandkosten (Standard
6,50 €) statt der Fahrt, wenn sie günstiger sind. In der Liste stehen „Einzelteil“, „Bundle“ und „Versand“, unvollständige PCs tragen etwa „ohne GPU“, Anzeigen mit Originalverpackung, Rechnung oder Restgarantie grün „OVP ·
Rechnung · Garantie“ (verneinte Angaben wie „ohne OVP“ zählen nicht). Wird so ein Einzelteil gekauft, steht das gleich als Zustand
im Bestand und damit im Inserat, der Filter „Einzelteile
und Bundles“ zeigt nur diese, die Auswahl daneben nur Anzeigen mit einer Teileart, etwa nur Grafikkarten. Abschalten lässt sich die Suche unter Einstellungen → Suche.

**Abschlag auf Kleinanzeigen-Preise**: Standard ist eBay zuerst, also echte Verkaufspreise. Fehlen die, kommt der Wert von
Kleinanzeigen, das sind Angebotspreise. Unter Einstellungen → Preise lässt sich darauf ein Abschlag setzen, etwa 10 %, die Quelle
heißt dann „Kleinanzeigen -10 %“.

**Vorsicht bei Schnäppchen**: Liegt der Preis unter 35 % des Marktwerts, steht in Liste und Detailansicht gelb „Vorsicht“, Windows-
und Telegram-Meldungen sagen es dazu. Gerade bei Grafikkarten sind solche Anzeigen oft Betrug, defekt oder verkappte Tauschangebote,
ausgeschlossen werden sie trotzdem nicht.

**Suchaufträge**: Unter Einstellungen → Suchaufträge stehen gesuchte Teile mit Höchstpreis, etwa „RTX 3080“ bis 500 €. Mit
„bundesweit mit Versand“ sucht PC-Check zusätzlich in ganz Deutschland nach dem Begriff, nur Anzeigen mit Versand: Einzelteile werden
meist verschickt, der Umkreis spielt dann keine Rolle. Am schnellsten geht ein Suchauftrag per Rechtsklick auf eine Anzeige:
„Suchauftrag: RTX 3080 bis 300 €“ nimmt das wichtigste Teil, bis 75 % seines Marktwerts, bundesweit mit Versand. Neue
Anzeigen, in denen alle Wörter vorkommen und die nicht mehr kosten, kommen als Meldung über Windows und Telegram, mit Ruhezeit und
Ausschlusswörtern wie bei Deals. Der Filter „Suchaufträge“ zeigt alle Treffer.

**Zustand laut Verkäufer**: Den Zustand, den der Verkäufer bei Kleinanzeigen gewählt hat (neu, sehr gut, gut, in Ordnung, defekt),
liest PC-Check aus der Anzeigenseite und zeigt ihn in der Detailansicht, gewerbliche Verkäufer dort mit „Händler“. „Defekt“ zählt wie ein Defekt in der Beschreibung, also kein
Deal. Beim Kauf eines Einzelteils steht er mit OVP und Rechnung gleich als Zustand im Bestand.

**Weiterverkauf**: Bei Einzelteilen und Bundles steht in der Detailansicht, was der Weiterverkauf zu glatten Preisen bringt und was
nach Einkauf, Versand oder Fahrt und Kosten je Teil bleibt. Das Höchstgebot rechnet bei Teilen mit dem Mindestgewinn für Teile.

**Schon im Lager**: Liegen Teile derselben Kategorie noch offen im Bestand, nennt die Detailansicht sie, gelb, wenn es dasselbe
Modell ist: So stapeln sich nicht dieselben schwer verkäuflichen Teile.

**Verhandeln**: Die Detailansicht zeigt, wie viel man höchstens bieten sollte, damit nach Fahrt und Kosten je Teil der
Mindestgewinn aus den Deal-Einstellungen bleibt. „Nachricht kopieren“ legt eine freundliche Anfrage mit Angebot in die
Zwischenablage: bei VB 90 % vom Preis, sonst der Preis, nie mehr als das Höchstgebot.

**Einzelverkauf**: Die Sortierung „Ausschlachten“ ordnet die Liste nach dem Gewinn beim Einzelverkauf inklusive Netzteil, Gehäuse
und CPU-Kühler. In der Detailansicht steht, was der Einzelverkauf nach Preis, Fahrt und Kosten je Teil bringt, mit und ohne
Schätzungen, dazu der Marktwert von Netzteil, Gehäuse und CPU-Kühler, die nicht zum Worst Case zählen, beim Verkauf aber Geld
bringen.

**Neu**: Anzeigen, die seit dem letzten Start der App gefunden wurden, tragen ein „Neu“ in der Akzentfarbe, der Filter „Neu seit
dem letzten Start“ zeigt nur sie.

**Ruhezeit**: Unter Meldungen, etwa von 22 bis 7 Uhr: keine Windows-Meldungen und Telegram-Nachrichten, die Überwachung läuft
weiter und Deals stehen in der Liste.

**CSV**: „Als CSV“ über der Liste speichert die angezeigten Anzeigen mit Preis, Werten, Differenz, Status, Notiz und Link unter
Downloads, mit Semikolon für Excel.

| Reiter | Inhalt |
|---|---|
| Anzeigen | Liste mit Preis, Worst Case, möglichem Wert, Differenz und Status. Filter: Super Deals, Deals, mögliche Deals, Komplett-PCs, Offline |
| Text prüfen | Beliebigen Anzeigentext einfügen und bewerten, zum Testen der Erkennung. Links gehören ins Feld oben |
| Einstellungen | Ort, Umkreis, Intervall, Preisquellen, Preisbasis, Deal-Schwellen, Telegram |
| Protokoll | Was die App gerade tut |

## Zusammen mit der App Verkauf

Die App **Verkauf** (eigenes Repo `derBarbar03/Ebay-Kleinanzeigen-Selling`) liest den Bestand und baut daraus Inserate für eBay und Kleinanzeigen.
Markiert sie ein Teil als inseriert, liest PC-Check den Bestand innerhalb von zwei Sekunden neu ein, auch während es läuft.
Eigene ungespeicherte Änderungen im Bestand gehen dabei vor.

## Teilepreise

Die Seite **Teilepreise** in der Seitenleiste listet alle Teile, deren Preise PC-Check schon abgefragt hat: Marktwert mit Quelle,
Kleinanzeigen-Angebote, eBay, beobachtete Verkäufe und günstigster Neupreis, jeweils als Median mit Anzahl der Treffer. Der
Marktwert ist der Median nach Entfernen von Ausreißern, also ein robuster Durchschnitt, und genau der Wert, mit dem PC-Check rechnet.

- **Suchen**: „gtx 1080“, „5600x“ oder „ddr4“. Marken und „rtx“/„gtx“ dürfen fehlen oder anders lauten: „rtx 1080“ findet die
  GTX 1080 und die GTX 1080 Ti. Dazu ein Filter nach Kategorie.
- **Sortieren**: Klick auf einen Spaltenkopf, etwa „Marktwert“, sortiert danach, ein zweiter Klick dreht die Richtung. Teile ohne
  Wert stehen immer unten.
- **Abfragen**: Fehlt ein Teil, holt Enter oder „Abfragen“ die Preise, aus dem Speicher oder frisch. Gibt es das Teil unter dem
  Namen nicht, versucht PC-Check die andere Schreibweise („rtx 1080“ wird „gtx 1080“).
- **Rechtsklick** auf eine Zeile: **in den Bestand** mit Kaufpreis (vorbelegt mit dem Marktwert, ins Feld klicken und tippen),
  neu abfragen, die Suche bei Kleinanzeigen, eBay, Geizhals oder Amazon öffnen, Name und Marktwert kopieren.
- **Darüberfahren** zeigt Spanne und einige der gezählten Angebote, solange die App seit der Abfrage läuft.

## Spalten anordnen

In der Anzeigenliste und in Teilepreise lassen sich die Spalten per Ziehen am Spaltenkopf umordnen, etwa „Preis“ ganz nach vorn.
Eine Linie zeigt beim Ziehen, wo die Spalte landet; Rechtsklick auf einen Spaltenkopf setzt die Reihenfolge zurück. Ein Klick auf
einen Spaltenkopf sortiert danach; in der Anzeigenliste hebt eine Auswahl unter „Sortierung“ das wieder auf. **Zurücksetzen**
neben der Sortierung stellt wieder „Neueste“ ein. Reihenfolge und Sortierung, auch die Auswahl unter „Sortierung“, stehen in
`ansicht.json` im Datenordner und gelten auch nach einem Neustart.

## So kommen die Preise zustande

Für jedes erkannte Teil baut die App eine Suche (z.B. „rtx 3060“, „16gb ddr4“, „1tb nvme“, „b550 mainboard“, „netzteil 650w“):

- **Kleinanzeigen**: aktuelle Angebote bundesweit in *PC-Zubehör & Software*
- **eBay**: verkaufte, gebrauchte Artikel, also tatsächlich gezahlte Preise. Sperrt eBay diese Seite und ist ein Schlüssel für die
  eBay-API eingetragen (siehe unten), kommen stattdessen gebrauchte Sofortkauf-Angebote aus Deutschland über die offizielle API.
  Die Quelle heißt dann „eBay-Angebote“, und der Abschlag auf Angebotspreise gilt auch für sie.
- **Kleinanzeigen verkauft**: von PC-Check selbst beobachtet. Taucht eine Teile-Anzeige in der Suche nicht mehr auf, ruft die App
  sie direkt auf (höchstens 6 je Runde, jede höchstens alle 2 Tage). Ist sie gelöscht und war sie höchstens 30 Tage online, gilt
  ihr letzter Preis als vermutlicher Verkauf. Ab 3 solchen Verkäufen eines Teils im letzten halben Jahr ersetzt deren Median die
  Angebotspreise von Kleinanzeigen, ohne Abschlag. Ob eine gelöschte Anzeige wirklich verkauft wurde, weiß die App nicht; gezählt
  werden nur Einzelteile ohne Tausch, Defekt oder Zubehör. Die Werte sammeln sich mit der Zeit, am Anfang gibt es noch keine.
- **Amazon.de**: günstigster Neupreis je passendem Produkt, ohne Werbung, generalüberholte und gebrauchte Ware. Für ältere Teile
  sind die Preise oft absurd hoch, das schadet als Obergrenze nicht, es zählt immer der niedrigere Neupreis.
- **Geizhals**: günstigster Neupreis je passendem Produkt bei Händlern in Deutschland. Ein gebrauchtes Teil ist höchstens so viel
  wert wie das günstigste neue: Liegt der Gebrauchtwert darüber, gilt der Neupreis, und die Quelle heißt „Neupreis“. Ohne
  Gebrauchtpreise bleibt es bei „Keine Daten“, ein Neupreis allein sagt nichts über den Gebrauchtwert. Beides lässt sich in den
  Einstellungen abschalten.

### eBay-API einrichten

Die Seite mit verkauften Artikeln weist Programme teilweise mit HTTP 403 ab. Der offizielle Weg ist die eBay Browse API mit einem
eigenen, kostenlosen Schlüssel:

1. Auf developer.ebay.com ein Entwicklerkonto anlegen.
2. Unter „Application Keys“ ein **Production**-Schlüsselpaar erzeugen. Vermutlich verlangt eBay dabei eine Angabe zu
   „Marketplace Account Deletion“; für ein privates Programm, das keine eBay-Nutzerdaten speichert, gibt es dort eine Ausnahme.
   Das habe ich nicht selbst durchgespielt.
3. **App ID** (Client ID) und **Cert ID** (Client Secret) in PC-Check unter Einstellungen → Preise → eBay-API eintragen und
   „Testen“ drücken.

Die Cert ID wird unter Windows mit DPAPI verschlüsselt gespeichert, nur das eigene Windows-Konto kann sie lesen. Die Browse API
liefert aktuelle Angebote, keine verkauften Artikel: Verkaufte Artikel gibt eBay nur ausgewählten Partnern heraus. Deshalb bleibt
die Seite mit verkauften Artikeln die erste Wahl, die API springt nur ein, wenn eBay sperrt.

Gibt es auf der ersten Ergebnisseite weniger als 8 passende Angebote, liest die App die zweite Seite dazu. Formatierte Kapazitäten
werden auf die Nenngröße gerundet, z.B. 932 GB auf 1 TB.

Gezählt werden nur Treffer, deren Titel **genau dieses Teil** beschreibt. Aussortiert werden andere Modelle, etwa eine RTX 3070 Ti bei der Suche nach
RTX 3070, Komplett-PCs, Bundles, Gesuche, Tauschangebote, Defekte und Zubehör wie Backplates. Der Wert ist der Median nach Entfernen von
Ausreißern. Unter den Standard-Einstellungen gilt:

- Es braucht mindestens 4 passende Treffer, sonst steht dort „Keine Daten“.
- Bei vorhandenen eBay-Verkaufspreisen haben diese Vorrang, sonst gelten die Kleinanzeigen-Angebote.
- Zur Auswahl stehen auch: Kleinanzeigen bevorzugen, Mittelwert beider Quellen oder der jeweils niedrigere Wert.

Jede Anzeige bekommt **zwei Werte**:

| Wert | Was zählt | Verglichen mit |
|---|---|---|
| **Worst Case** | Nur Teile, die in der Anzeige genau genannt sind und Marktdaten haben | Preis plus Hin- und Rückfahrt |
| **Möglich**, blau | Worst Case plus Schätzungen plus Netzteil, Gehäuse und CPU-Kühler | Preis |

Die Spalte **Differenz** ist Worst Case minus Preis minus Fahrtkosten.

**Netzteil, Gehäuse und CPU-Kühler** bewertet die App mit ihrem Verkaufspreis, sie zählen aber nur zum möglichen Wert, nicht
zum Worst Case. In der Detailansicht stehen sie blau unter „Nur im möglichen Wert“. Fehlen Netzteil oder Gehäuse in einem
Komplett-PC, schätzt die App sie mit. Wird so ein Teil allein verkauft, etwa nur ein Netzteil, zählt es wie jedes Einzelteil.

**HDDs** werden standardmäßig gar nicht bewertet (Einstellungen → Preise → „HDDs ignorieren“).

**Schätzungen** stehen blau unter „Geschätzt“ und zählen nur zum möglichen Wert:

- ungenaue Angaben wie „i5 8. Gen“, bewertet über ein typisches Modell der Generation, hier i5-8500
- Speicher ohne Typangabe wie „1TB“, weil es auch eine HDD sein könnte
- ein nicht genanntes Mainboard in einem Komplett-PC: Durchschnitt aller Boards für den Sockel der CPU

Fehlen Teile oder sind sie laut Anzeige nicht enthalten, steht das gesammelt als „Fehlt: Netzteil, Speicher“ in der Detailansicht.
Fehlt einem genannten Teil der Marktpreis, ist der Worst Case eine Untergrenze und steht mit „≥“ in der Liste.

Unter jedem bewerteten Teil stehen der Suchbegriff und **Direktlinks zur Kleinanzeigen- und zur eBay-Suche**, auch wenn dort nichts
gefunden wurde. So lässt sich jeder Wert nachprüfen.

**„Wird abgefragt“** heißt: Für dieses Teil wurde noch nicht gesucht, nicht: nichts gefunden. Die App fragt nacheinander
mit Pausen ab, höchstens 120 Preise pro Runde. Fehlende Preise schon gelesener Anzeigen kommen in jeder Runde zuerst dran; neue
Anzeigen liest die App nur, solange Abfragen übrig sind, damit sie nicht ohne Preise erscheinen. Wird eine Anzeige mit fehlenden
Preisen geöffnet, fragt die App diese sofort ab. **„Preise neu abfragen“** in der Detailansicht holt alle Preise einer Anzeige frisch.

Zwei Schwellen, Standard für Komplett-PCs: Worst Case mindestens **100 €** und mindestens **25 %** über Preis plus Fahrt.

- **★★ Super Deal**: beide Schwellen erreicht
- **★ Deal**: mindestens eine der beiden
- **◇ Möglicher Deal**: eine Schwelle nur mit dem möglichen Wert

Gemeldet werden standardmäßig nur Super Deals (Einstellungen → Meldungen → „Einfache Deals“ für alle). Gesuche, Tauschangebote, Defekte, Komplettgeräte wie Apple, All-in-One, Laptop oder Mini-PC mit Mobil-CPU
und Sammelanzeigen zählen nie als Deal.

Die Spalte **Status** zeigt nur „★★ Super Deal“, „★ Deal“, „◇ Möglicher Deal“, „Defekt“ oder die Anzahl der Teile ohne Preisdaten.

**Zähler links**: „online“, „Super Deals“, „Deals“, „Mögliche Deals“ und „gemerkt“ lassen sich anklicken und zeigen dann genau
diese Anzeigen. Der aktive Zähler leuchtet in der Akzentfarbe.

## Fahrt zum Angebot

Jede Anzeigenseite enthält die ungefähre Lage des Angebots auf Ebene des Postleitzahl-Bereichs. Startpunkt ist der Mittelpunkt des
Suchorts Herrenberg oder ein eigener Startpunkt aus den Einstellungen.

- **Strecke und Dauer** berechnet der freie Routingdienst OSRM auf Basis von OpenStreetMap, höchstens eine Anfrage pro Sekunde.
  Ergebnisse werden gespeichert. Ist er nicht erreichbar, schätzt die App aus der Luftlinie mal 1,3 bei 60 km/h und schreibt
  „Luftlinie geschätzt“ dazu.
- **Kosten** für Hin- und Rückfahrt = 2 × Strecke × Verbrauch × Spritpreis. Standard sind 7 l/100 km und 1,75 €/l, beides
  einstellbar, dazu optional Kosten pro km. Die Kosten zählen zum Worst Case. Die Detailansicht zeigt den Preis mit Fahrt und einen
  Link zur Route auf OpenStreetMap.

## Erkennung ohne KI

Die Beschreibung wird normalisiert und in Segmente zerlegt (Zeilen, Aufzählungen, `|`). Feld-Labels wie „CPU:“, „Grafikkarte“,
„Arbeitsspeicher:“ oder „Netzteil“ erkennt die App, auch wenn der Wert erst in der nächsten Zeile steht. Danach laufen eigene Erkenner je
Kategorie:

- **CPU**: Intel Core i3–i9 aller Generationen, Desktop und Mobil wie 1135G7, Core Ultra, N100, Pentium/Celeron, Xeon, Core 2,
  AMD Ryzen inklusive Pro, X3D, Mobil, Threadripper und Ryzen AI, Athlon, FX, A-Serie, Phenom sowie Angaben wie „i5 der 8. Generation“
- **Grafikkarte**: GeForce GT/GTX/RTX inkl. Ti/Super, Titan, Quadro, RTX A/T, Radeon RX/Vega/VII/R9/HD/Pro, Intel Arc. Dazu der
  VRAM, auch wenn er vor dem Namen steht wie in „16GB Gigabyte RTX 5080“. Ohne Präfix wie in „Palit 3070 GamingPro“ zählt eine
  Nummer nur mit Boardpartner- oder Grafik-Kontext.
- **RAM**: Größe, Module wie 2x8 GB, DDR-Typ, Takt, SO-DIMM. Fehlt der Typ, leitet die App ihn aus Takt oder Plattform ab,
  etwa DDR5 bei AM5, und schreibt „DDR5 aus Plattform“ dazu. Angaben wie „erweiterbar auf 64 GB“ werden ignoriert.
- **Speicher**: NVMe/M.2, SATA-SSD, HDD über die nächstgelegenen Schlüsselwörter und bekannte Modelle wie 970 Evo, SN850X, MX500
  oder Barracuda. Mehrfachangaben wie „2x 1 TB“ oder „jeweils“, Teilmengen mit „davon“ und Summen mit „insgesamt“ werden erkannt.
- **Mainboard** mit Chipsatz oder Sockel, **Netzteil** mit Watt, 80+ und Serien wie RM750x, **Gehäuse** und **CPU-Kühler**

Kontextregeln verwerfen Teile, die nicht verkauft werden: „aufrüstbar bis RTX 4090“, „Netzteil reicht für …“, „statt“, „früher“,
„gegen Aufpreis“, Options- und Upgrade-Blöcke sowie „ohne Grafikkarte“ oder „RAM fehlt“. „Defekt“ zählt nur, wenn die Anzeige
selbst einen Defekt nennt, etwa „defekt“, „startet nicht“ oder „kein Bild“. Vermutungen wie „für Bastler“ oder „ungetestet“,
Haftungsausschlüsse und behobene Probleme zählen nicht.

Die Regeln sind an 101 echten Anzeigen aus dem 35-km-Umkreis abgeglichen. In den 64 Komplett-PCs fand die App die CPU in 63
Anzeigen, den RAM in 62 und den Speicher in 57. Die übrigen Anzeigen enthalten entweder keine technischen Angaben oder sind Komplettgeräte.

## Grenzen

- **eBay** sperrt automatisierte Abrufe teilweise mit HTTP 403. Dann pausiert die App die Seite bis zum nächsten Start und nimmt,
  wenn eingetragen, die eBay-API, sonst nur Kleinanzeigen. Die Detailansicht zeigt „eBay gesperrt“ oder „eBay-API“ mit den Angeboten.
  Die API ist nur mit Beispielantworten aus der Dokumentation getestet, nicht mit einem echten Schlüssel.
- **Amazon** zeigt ab und zu eine Bot-Prüfung. Die App umgeht sie nicht, sondern pausiert Amazon dann 30 Minuten.
- **Geizhals** schützt sich mit einer Browser-Prüfung, die Programme ohne Browser abweist. Die App umgeht sie nicht: Kommt die
  Prüfung, pausiert Geizhals bis zum nächsten Start, und die Detailansicht zeigt „Geizhals gesperrt“. Der Link „Geizhals ->“ öffnet
  die Suche dann im Browser. Ob Geizhals Abrufe von einem privaten Anschluss durchlässt, ist nicht getestet.
- Die AGB von Kleinanzeigen, eBay, Geizhals und Amazon untersagen automatisierte Abrufe der Webseiten. Die App ist nur für den privaten Gebrauch gedacht. Sie wartet
  3–7 Sekunden zwischen Seitenabrufen, macht höchstens 120 Preisabfragen pro Runde und merkt sich Preise 3 Tage. Bei Sperren verlängert
  sie die Wartezeit. Eine IP-Sperre ist trotzdem möglich. Der erste Komplett-Durchlauf liest alle Anzeigen im Umkreis und dauert
  entsprechend länger, je nach Anzahl eine bis mehrere Stunden im Hintergrund.
- Der Spritpreis ist ein Standardwert ohne Gewähr; bitte in den Einstellungen an den aktuellen Preis anpassen.
- Ändert Kleinanzeigen das Seitenlayout, muss `src/kleinanzeigen.rs` angepasst werden. Zuletzt geprüft am 22.12.2026.
- Kleinanzeigen-Werte sind Angebotspreise. Tatsächliche Verkaufspreise liegen oft darunter.
- Startet die Oberfläche wegen alter Grafiktreiber nicht, versucht die App automatisch OpenGL. Erzwingen lässt sich das mit der
  Umgebungsvariable `PC_CHECK_RENDERER=glow`.

## Design

Die Oberfläche folgt dem Steam-Theme **Minimal Dark** von SaiyajinK im Millennium-Look: fast schwarze Flächen, 1-px-Linien,
Ecken mit 5 px und eine Akzentfarbe, die bei Hover Rahmen und Text färbt. Wie im Theme kommt der Akzent aus der Windows-Akzentfarbe; ohne sie gilt Orange. In den
Einstellungen unter **Darstellung** lässt sich eine eigene Farbe wählen. Als Schrift nutzt die App Segoe UI, wenn vorhanden.
Farben und Stil kommen aus `src/umgebung.rs`, Modul `theme`, die Regeln als Skill in `.claude/skills/minimal-dark-design`.

## App-Umgebung

PC-Check läuft allein und als Tab in der [App-Umgebung](https://github.com/derBarbar03/Rust-App-Umgebung). Dort auf der Startseite
"Von GitHub hinzufügen" mit `derBarbar03/kleinanzeigen-pc-check` wählen: Die Umgebung lädt PC-Check und holt bei jedem Start das neueste
Release. `src/umgebung.rs` ist eine unveränderte Kopie des SDK der Umgebung und wird nicht bearbeitet. In der Umgebung
gilt deren Akzentfarbe, und Strg+Tab wechselt auch aus PC-Check heraus den Tab.

## Download

Jeder Push auf `main` baut über GitHub Actions eine Windows-Exe und legt ein Release `build-<Nummer>` mit `pc-check.exe` an.
Herunterladen unter **Releases**, die App-Umgebung holt es von selbst. Jeder Push baut außerdem das Artefakt `pc-check-windows`
unter **Actions**.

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
| `src/kleinanzeigen.rs`, `src/ebay.rs`, `src/geizhals.rs` | Seiten lesen |
| `src/valuation.rs` | Teilewert, Schätzung fehlender Teile, Deal |
| `src/monitor.rs` | Hintergrund-Überwachung, Komplett-Durchlauf, Warteschlange, Link-Prüfung, Telegram |
| `src/travel.rs` | Fahrtdauer, Strecke, Kosten über OSRM oder Schätzung |
| `src/store.rs` | Einstellungen, komprimierter Speicher |
| `src/main.rs` | Oberfläche (egui) |
| `src/umgebung.rs` | SDK der App-Umgebung: Start als Tab, Design Minimal Dark mit Farben, Stil, Akzentfarbe |
