# Drachenhauch 2026.59

*Die Notizen zu dieser Fassung. Drei neue Module für Spiele: **glow**
rechnet Licht und Schatten in 2D, **items** Rucksack, Beute und Rezepte,
**hop** die Welt eines Jump-and-Runs. Der Notensatz lernt Partituren,
Schlagzeug und Tabulatur, und die IDE zeigt in einem eigenen Menü, welche
Module installiert sind.*

## Was sich für bestehende Programme ändert

* **`CHAR_SET_VX` wirkt jetzt** (Modul `controller`). Bisher überschrieb
  `CHAR_UPDATE` den Wert in jedem Bild, der Stoß blieb ohne Folge. Nun gilt er
  sofort und klingt zur Laufgeschwindigkeit ab (nach 0,1 s etwa die Hälfte; ein
  Stoß von 4 trägt knapp 40 Pixel, eine Wand beendet ihn). Wer den Befehl schon
  aufruft, sieht jetzt eine Wirkung; `CHAR_SET_VX(c, 0)` im Laufen bremst die
  Figur kurz. Ohne `CHAR_SET_VX` ändert sich nichts.
* **Modul `score`:** Ein Auftakt aus einer MusicXML-Datei wird nicht mehr
  mit Pausen zum vollen Takt aufgefüllt; er bleibt ein kurzer Takt, und der
  letzte wird um ihn kürzer. `SCORE_PART_EXTRACT` fasst mehrere Pausentakte zu
  einer Mehrtaktpause zusammen, und `SCORE_EVENTS` nennt bei einem einzeln
  geladenen MusicXML-Teil eines transponierenden Instruments den klingenden Ton.
  Stichnoten (`<cue/>`) aus MusicXML stehen jetzt klein und stumm im Satz; bisher
  wurden sie übersprungen. Beim Abspielen einer MusicXML-Datei zählen jetzt auch
  Wiederholungen mit Anzahl und Klammern für mehrere Durchgänge, und ein rit.
  oder accel. mit gestrichelter Linie ändert das Tempo. Wechselt das Tempo im
  Stück, steht jetzt auch das erste im Notenbild. Das gilt erst mit dem Modul aus
  diesem Release.

## Neu in dieser Fassung

**Licht und Schatten: glow** ([Handbuch](../modul-glow.md)) -- Lampen, deren
Licht an Wänden endet und weiche Schatten wirft, Lichtkegel, und die Frage
jedes Schleichspiels: Wie hell ist es an diesem Punkt? 31 Befehle, Beispiel
`examples/nachtmuseum`.

**Gegenstände: items** ([Handbuch](../modul-items.md)) -- Behälter mit
Plätzen und Gewicht, Ausrüstung mit Bedingungen, Beutetafeln mit festem
Keim, Rezepte und der Spielstand als Text; alles steht in einer kleinen
Textdatei. 55 Befehle, Beispiel `examples/kramladen` (zusammen mit `story`).

**Jump-and-Run: hop** ([Handbuch](../modul-hop.md)) -- Schrägen, Flächen zum
Durchspringen, fahrende Plattformen, Leitern, Wasser und eine Figur mit
verzeihendem Sprung; dazu Gegner, Türen, Schalter und der Spielstand als Text.
Eine ruhige Kamera folgt der Figur, auch von Raum zu Raum, und der schnellste
Lauf kommt beim nächsten Mal als Geist mit. Level kommen aus einer Textdatei
oder aus Tiled. 65 Befehle, Beispiel `examples/laternenwald`.

**Notensatz: score, vierte bis zehnte Stufe**
([Handbuch](../eigene-module.md)) -- Akkordsymbole, Crescendo-Gabeln,
Fingersatz, Triller, Arpeggio, Oktavierung und Pedal; Auftakt,
Tempowechsel, Übungszeichen und Taktzahlen; `SCORE_TRANSPOSE`; Partituren
mit mehreren Instrumenten und bis zu 16 Systemen; Schlagzeug,
Mehrtaktpausen, Verzierungen und transponierende Instrumente; Tabulatur,
Griffbilder und Generalbass; Taktarten, Balken und Hälse von Hand; die Umrisse
der Musikzeichen für ein PDF-Notenblatt. Neu liest das Modul auch
ABC-Notation, die Schrift der meisten Volkslied-Sammlungen, und fügt ganze
Takte ein, löscht und kopiert sie (`SCORE_MEASURE_INSERT`, `_DELETE`, `_COPY`).
Gespeichert wird als MusicXML, MIDI oder SVG-Bild, gespielt wird, was dasteht.

**IDE: Menü „Module“** ([Handbuch](../ide.md)) -- die Module, die `IMPORT`
findet, mit einem Satz dazu. Ein Klick fügt die `IMPORT`-Zeile ein, öffnet
die Anleitung oder den Modulordner. Plugins erweitern die IDE, Module die
Sprache; bisher gab es nur das Menü für Plugins. Auf der Kommandozeile:
`dhrt modul liste` und `dhrt modul ordner`.

Alle eigenen Module hängen als ZIP an diesem Release und stehen im
[Paketverzeichnis](https://hasoschno70.github.io/Drachenhauch/de/paketverzeichnis.html):
`dhrt paket suche licht` findet glow, `dhrt paket suche inventar` items,
`dhrt paket suche jump` hop.

## Unter der Haube

**Zahlen.** 2947 Befehle der Laufzeit (unverändert) in 57 Modulen, dazu
13 eigene Module mit 526 Befehlen (zehn mit 348); 241
Beispiele auf der obersten Ebene von `examples/`, **6678 Fälle in
562 Prüfsammlungen** (6646 in 556) und 1210 Rust-Testfunktionen
(1037).

* Ein Pull Request, der nur Pakete, eigene Module oder das Handbuch ändert,
  nimmt in der CI einen kurzen Weg: Allein Linux baut `dhrt` und prüft, was
  davon betroffen ist.

## Was offen bleibt

* Die GTK-Laufzeit für Windows liegt keinem Paket bei (Lizenzfrage); wer
  `gtk` oder `gtk4` nutzt, installiert GTK selbst (etwa aus gvsbuild) oder
  legt es als Beilage neben das Modul.
* Die Module sind unter Windows gebaut und geprüft; Linux und macOS baut
  die CI, mit Fenstern geprüft sind sie dort nicht.
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).
