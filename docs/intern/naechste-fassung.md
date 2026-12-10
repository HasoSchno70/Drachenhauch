# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Was hier steht, gehört
in den ersten Abschnitt „Was sich für bestehende Programme ändert“.

Was bis 2026.61 hier stand, ist in die Notizen der jeweiligen Fassung
(`docs/releases/`) eingegangen; die volle Liste steht in der Geschichte dieser Datei (git).

- **Die Release-Seite einer Fassung trägt keine Modul-Zips mehr.** Bis
  2026.61 hingen dort die eigenen Module (`drachenhauch-modul-*.zip`) noch
  einmal an. Ihr Zuhause sind die Releases `modul-<name>` mit fester Adresse,
  auf die Paketverzeichnis, Handbuch und Beispiele schon seit 2026.60 zeigen
  (`dhrt paket hole` ändert sich nicht). Englisch: *The release page of a
  version no longer carries module zips; they live in the `modul-<name>`
  releases.*

- **Fotos stehen nach ihrer EXIF-Ausrichtung aufrecht.** `LOADIMAGE`/
  `IMAGE_LOAD` und `IMAGE_FROM_BUFFER` drehen und spiegeln ein Foto so, wie
  es seine EXIF-Angabe `orientation` verlangt -- ein Hochkant-Foto vom Handy
  lag bis 2026.61 quer. Breite und Höhe sind dann vertauscht. Wer selbst
  nach `IMAGE_EXIF$(pfad, "orientation")` dreht, dreht jetzt doppelt:
  die eigene Drehung streichen oder `IMAGE_SET_AUTO_ORIENT(FALSE)` setzen.
  HEIC ausgenommen: das drehte Windows schon immer selbst (nach `irot` im
  Container), wer es zusätzlich nach EXIF dreht, dreht es doppelt.

- **HEIC auch unter macOS und Linux.** macOS liest es über ImageIO, Linux
  mit libheif aus dem System (`sudo apt install libheif1
  libheif-plugin-libde265`; zur Laufzeit geladen, ohne sie startet dhrt wie
  immer). Englisch: *HEIC is now read on macOS (ImageIO) and Linux (the
  system's libheif with its libde265 plugin) as well.*

- **POLYGON nimmt Kommazahlen und Punkte.** `POLYGON`/`POLYGON_OUTLINE`
  lehnten alles außer einem `ARRAY OF INTEGER` ab; jetzt gehen Kommazahlen
  (wie bei jedem Zeichenbefehl ohne Nachkommastellen), Paare `(x, y)` und
  VEC2. Bestehende Programme ändern sich nicht. Englisch: *`POLYGON` and
  `POLYGON_OUTLINE` accept decimals, pairs `(x, y)` and VEC2 as points.*
  Englisch: *Photos now stand upright by their EXIF orientation: `LOADIMAGE`
  and `IMAGE_FROM_BUFFER` turn and mirror them as the tag says (width and
  height swap for portrait photos). A program that turned them itself by
  `IMAGE_EXIF$` now turns twice -- drop that or call
  `IMAGE_SET_AUTO_ORIENT(FALSE)`.*

- **Benannte Argumente an Methoden:** `obj.methode(name: wert)` geht jetzt,
  auch über eine Schnittstelle (mit deren Parameternamen), in der eigenen
  Klasse und mit `SUPER`; bisher ein Fehler beim Übersetzen. Bestehende
  Programme ändern sich nicht. Englisch: *Named arguments now work on
  method calls, also through an interface (with its parameter names),
  inside the own class and with `SUPER`.*
