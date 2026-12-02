# Drachenhauch 2026.57

*Die Notizen zu dieser Fassung. Sie ist die Fassung **der Spielmodule**:
Was die Schnittstelle aus 2026.56 möglich gemacht hat, ist jetzt da --
fünf eigene Module für Spiele (Spielfelder, Karten, Kachelsynthese,
Dialoge, Verhaltensbäume), GTK 3 und GTK 4 als Module und ein Notensatz.
Die Laufzeit selbst hat sich kaum geändert; was neu ist, holt
`dhrt paket hole` aus diesem Release. Die Entwürfe liegen in
`docs/intern/entwurf-modul-*.md`.*

## Was sich für bestehende Programme ändert

* **Ein Ereignis eines Moduls weckt `WINDOW_WAIT_EVENTS`:** Meldet ein
  eigenes Modul aus seinem Faden ein Ereignis (`MODULE_EVENT_NEXT`), kehrt
  ein wartendes `FLIP` jetzt gleich zurück, statt bis zur Frist zu warten.
  Das zählt nicht als Eingabe: danach wartet `FLIP` gleich wieder, ohne
  die kurze Zeit ohne Warten, die einer Eingabe folgt.
* **`dhrt --export` nimmt die Beilagen eines Moduls mit:** Nennt die
  `paket.json` eines Moduls unter `"beilagen"` Ordner oder Dateien (die
  GTK-Laufzeit für `gtk` und `gtk4`), legt der Export sie neben die Exe.
  Eine fehlende Beilage ist ein Hinweis, ein Pfad mit `..` oder ein
  absoluter Pfad eine Warnung.

## Neu in dieser Fassung

Alle Module dieser Fassung sind [eigene Module](../eigene-module.md):
Bibliotheken, die `IMPORT` lädt. Bis auf `score` hängt jedes als ZIP an
diesem Release und steht auch im
[Paketverzeichnis](https://hasoschno70.github.io/Drachenhauch/de/paketverzeichnis.html):
`dhrt paket suche spiel` findet die fünf Spielmodule, `dhrt paket suche gtk`
die beiden GTK-Module, `dhrt paket hole` legt sie nach `pakete/`.

**Spielfelder: grid** ([Handbuch](../modul-grid.md)) -- Hex (spitz und
flach), Quadrate mit 4 oder 8 Nachbarn und Dreiecke in einem Handle:
Koordinaten, Pixel, Ecken für `POLYGON`, Nachbarn, Abstand, Linie, Ring,
Wegsuche mit Kosten (`GRID_PATH`), Reichweite und Sichtfeld. 37 Befehle,
Beispiel `examples/hexkarte`.

**Karten erzeugen: mapgen** ([Handbuch](../modul-mapgen.md)) -- Rauschen,
Inseln und Festland, Höhlen, Gebiete, Provinzen, Flüsse und Orte als
Ebenen im Handle, in derselben Folge wie grid. Gleicher Keim, gleiche
Karte auf jedem System. 23 Befehle, Beispiel `examples/inselkarte`.

**Kachelsynthese: wfc** ([Handbuch](../modul-wfc.md)) -- Karten aus
Kacheln, die zu ihren Nachbarn passen (Wave Function Collapse): nach
Kanten mit Drehungen oder gelernt aus einem kleinen Beispiel, mit
Vorgaben, Rand, Ring und schrittweise. 19 Befehle, Beispiel
`examples/kachelstadt`.

**Dialoge: story** ([Handbuch](../modul-story.md)) -- Gespräche aus einer
Textdatei nach dem Vorbild von Yarn und ink: Knoten, Zeilen mit Sprecher
und Marken, Antworten mit Bedingungen, strenge Variablen, eigene Befehle
als Ereignis, Spielstand als Text. 26 Befehle, Beispiel
`examples/taverne`.

**Verhaltensbäume: behavior** ([Handbuch](../modul-behavior.md)) --
Regeln für Wachen, Händler und Tiere aus einer Textdatei: `sequence`,
`select`, `random`, Dekoratoren wie `cooldown` und `timeout`, Wächter
(`check`) und Vorbedingungen (`require`). Das Programm tickt den Baum und
führt die Aktionen aus; `BEHAVIOR_NODE_STATUS` zeigt, welcher Zweig
gewinnt. 25 Befehle, Beispiel `examples/wache`.

**GTK 3 und GTK 4: gtk und gtk4** ([Handbuch](../eigene-module.md)) --
Oberflächen mit den Widgets des Systems, ohne FFI: Fenster, Kisten,
Raster, Reiter, alle gängigen Widgets, Menüs mit Kürzeln, Eigenschaften,
CSS, Oberflächen aus Glade/Cambalache, Dialoge des Systems. Zwei Schleifen
(`GTK_MAIN` mit Rückruf, `GTK_ITERATE` als Ereignisse neben `SCREEN`).
GTK wird erst zur Laufzeit geladen und gehört nicht zum Modul; neben
`WINDOW_WAIT_EVENTS` weckt ein eigener Faden das Programm, sobald GTK
etwas zu tun hat. 61 bzw. 67 Befehle, Beispiele 223 bis 226.

**Notensatz: score** ([Handbuch](../eigene-module.md)) -- aus Tönen und
Dauern ein Notenbild nach den Regeln des Notenstichs: Akkorde, bis zu vier
Stimmen auf bis zu vier Systemen, Triolen, Artikulation, Bögen, Wechsel
von Takt und Tonart, Wiederholungen, MusicXML lesen und schreiben,
Befehle für Editoren (`SCORE_NOTE_AT`). 35 Befehle, Beispiel
`examples/notensatz`. Noch ohne ZIP im Release: selbst bauen mit
`cargo build --release` in `rust/module/score`.

**Für Modulautoren**

* `"beilagen"` in der `paket.json` (siehe oben).
* `Melder::wecken()` (in C `melden` mit leerer Art) weckt das Warten von
  `FLIP`, ohne ein Ereignis abzulegen.
* `dhrt pruef` kennt die Befehle der Module unter `rust/module/`.

**Bücher.** Die englische Ausgabe von *Kleine Wunder* (*Little Wonders*)
druckt ihre Programme jetzt mit englischen Namen (`buecher/wunder/code_en/`).

## Unter der Haube

**Zahlen.** 2947 Befehle der Laufzeit (unverändert) in 57 Modulen, dazu
neun eigene Module mit 300 Befehlen; 241 Beispiele auf der obersten Ebene
von `examples/` (237), **6628 Fälle in 554 Prüfsammlungen** (6582 in 546)
und 984 Rust-Testfunktionen (846), die meisten neuen in den Modulen.

* Ein Bau mit `http`, aber ohne `net` übersetzt wieder.
* Die Modul-Probe der CI baut nur noch die Module, die ein PR anfasst --
  GitHub fand für die vielen macOS-Jobs oft keinen Läufer.
* Entwurf `docs/intern/entwurf-schlanke-runtime.md`: gemessen, was eine
  Laufzeit aus Kern und nachgeladenen Modulen kostete (nur Entwurf).

## Was offen bleibt

* Die GTK-Laufzeit für Windows liegt keinem Paket bei (Lizenzfrage); wer
  `gtk` oder `gtk4` nutzt, installiert GTK selbst (etwa aus gvsbuild) oder
  legt es als Beilage neben das Modul.
* `score` hat noch kein ZIP im Release.
* Die Module sind unter Windows gebaut und geprüft; Linux und macOS baut
  die CI, mit Fenstern geprüft sind sie dort nicht.
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).
