# Drachenhauch 2026.62

*Die Notizen zu dieser Fassung. Eine kleine Fassung und die letzte im
alten Takt: Fotos stehen aufrecht, HEIC geht auf allen drei Systemen,
benannte Argumente gehen auch an Methoden, und `POLYGON` nimmt Punkte.
Ab 2027 erscheint eine stabile Fassung je Vierteljahr, dazwischen jede
Woche eine Vorschau.*

## Was sich für bestehende Programme ändert

* **Fotos stehen nach ihrer EXIF-Ausrichtung aufrecht.** `LOADIMAGE`/
  `IMAGE_LOAD` und `IMAGE_FROM_BUFFER` drehen und spiegeln ein Foto so, wie
  es seine EXIF-Angabe `orientation` verlangt -- ein Hochkant-Foto vom
  Handy lag bis 2026.61 quer. Breite und Höhe sind dann vertauscht. Wer
  selbst nach `IMAGE_EXIF$(pfad, "orientation")` gedreht hat, dreht jetzt
  doppelt: die eigene Drehung streichen oder `IMAGE_SET_AUTO_ORIENT(FALSE)`
  setzen. HEIC ist ausgenommen: Das drehte Windows schon immer selbst (nach
  der Angabe `irot` im Container); wer es zusätzlich nach EXIF dreht, dreht
  es doppelt.
* **Die Release-Seite einer Fassung trägt keine Modul-Zips mehr.** Bis
  2026.61 hingen dort die eigenen Module (`drachenhauch-modul-*.zip`) noch
  einmal an. Ihr Zuhause sind die Releases `modul-<name>` mit fester
  Adresse, auf die Paketverzeichnis, Handbuch und Beispiele schon seit
  2026.60 zeigen; `dhrt paket hole` ändert sich nicht.

## Neu in dieser Fassung

**Fotos aufrecht** ([Handbuch](../builtins-grafik.md#bilder)) -- `LOADIMAGE`,
`IMAGE_LOAD` und `IMAGE_FROM_BUFFER` richten ein Foto nach seiner
EXIF-Angabe aus, alle acht Stellungen (gedreht und gespiegelt).
`IMAGE_SET_AUTO_ORIENT(on)` schaltet das für alle folgenden Ladebefehle
ab oder wieder an, `IMAGE_GET_AUTO_ORIENT()` fragt den Stand.

**HEIC auch unter macOS und Linux** ([Handbuch](../builtins-grafik.md#bilder))
-- macOS liest es über ImageIO, Linux mit libheif aus dem System (`sudo apt
install libheif1 libheif-plugin-libde265`). Die Bibliothek wird erst beim
ersten HEIC-Bild geladen; ohne sie startet dhrt wie immer, und die Meldung
sagt, was fehlt.

**Benannte Argumente an Methoden** ([Handbuch](../sprache.md)) --
`obj.methode(name: wert)` geht jetzt wie bei Funktionen: über eine
Variable vom Typ einer Schnittstelle (mit deren Parameternamen), in der
eigenen Klasse ohne `obj.` und mit `SUPER`. Bisher war das ein Fehler
beim Übersetzen.

**`POLYGON` nimmt Punkte** ([Handbuch](../builtins-grafik.md)) --
`POLYGON` und `POLYGON_OUTLINE` nahmen nur ein `ARRAY OF INTEGER`. Jetzt
gehen auch Kommazahlen (wie bei jedem Zeichenbefehl ohne
Nachkommastellen), Paare `(x, y)` und VEC2:
`POLYGON([(x, y - 8), (x + 8, y), (x, y + 8), (x - 8, y)], farbe)`. Ein
falscher Punkt nennt den Befehl und sagt, was fehlt.

## Wie es weitergeht

Ab 2027 erscheint eine stabile Fassung je Vierteljahr, je Jahr neu
gezählt: Auf 2026.62 folgt 2027.1. Was dazwischen fertig wird, steht
jede Woche in der **Vorschau**, einem Vorab-Release mit festen
Dateinamen; `dhrt --version` nennt dort Datum und Commit. Die Website und
die Spielwiese zeigen die stabile Fassung. Was fest bleibt und was sich
ändern darf, sagt [Stabilität](../stabilitaet.md).

## Unter der Haube

**Zahlen.** 2971 Befehle der Laufzeit (2969) in 57 Modulen, dazu
13 eigene Module mit 624 Befehlen (unverändert); 242 Beispiele auf der
obersten Ebene von `examples/`, **6846 Fälle in 571 Prüfsammlungen**
(6838) und 1556 Rust-Testfunktionen (1552).

* Das Beispiel Nachtmuseum zeichnet seine Juwelen mit Punktpaaren.
* Die Linux-CI installiert libheif und prüft HEIC an einer echten Datei.
* Die Release-Seite wird nur noch für Fassungs-Tags (`v2026.62`) gebaut,
  nicht für die Tags der Module oder der VS-Code-Erweiterung.

## Was offen bleibt

* HEIC unter macOS ist neu und bisher nur in der CI geprüft.
* Unter macOS liest `TRASH_SIZE`/`TRASH_COUNT` den Papierkorb nur mit
  „Festplattenvollzugriff“; zurückholen kann `FILE_TRASH_RESTORE` dort nur,
  was ein Drachenhauch-Programm selbst weggeworfen hat.
* Den MCP-Server prüft das Protokoll, nicht jeder Assistent einzeln.
* Die GTK-Laufzeit für Windows liegt keinem Paket bei (Lizenzfrage).
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).
