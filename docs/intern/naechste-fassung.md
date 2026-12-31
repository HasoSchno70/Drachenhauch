# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Die Abschnitte heißen
wie dort: was bestehende Programme ändert, gehört in den ersten. Die
wöchentliche Vorschau verweist auf diese Seite, darum steht alles auch
englisch da ([English below](#for-the-notes-of-the-next-version)).

Was bis 2027.1 hier stand, ist in die Notizen der jeweiligen Fassung
(`docs/releases/`) eingegangen; die volle Liste steht in der Geschichte
dieser Datei (git).

## Was sich für bestehende Programme ändert

- `IMAGE_CROP` neben dem Bild ist ein Fehler; bisher kam je nach Lage das
  ganze Bild, ein Bild mit negativer Größe oder ein Absturz. Ein Ausschnitt,
  der über den Rand ragt, liefert wie bisher den Teil im Bild.
- `GUI_TABLE_FILTER` auf eine Spalte, die es nicht gibt, ist ein Fehler.
- `RENDERTARGET_NEW` nimmt höchstens 64 Millionen Pixel, `FONT_LOAD`
  höchstens die Größe 4096.
- Ein Ausdruck darf höchstens 500 Ebenen tief verschachtelt sein.

## Neu

Noch nichts.

## Behoben

- Der Sprachserver (VS Code) und `CODE_CHECK$` stürzten ab, wenn in einer
  Zeile ein Umlaut an der falschen Stelle stand und eine Variable fehlte.
- Leere, halbe und beschädigte Schriftdateien beendeten das Programm; jetzt
  sind sie ein Fehler, den `TRY` fängt.
- Ein Nullzeichen im Text ließ `FLIP`, `GUI_DRAW` oder den Fenstertitel
  scheitern. Es wird nicht mehr gezeichnet.
- `GUI_FILETREE_*` scheiterte an manchen Wegen mit Umlaut, `dhrt doku
  referenz` an manchen Dateien.
- `SORT` mit einem widersprüchlichen Vergleich (etwa einem zufälligen)
  meldete einen internen Fehler.
- Lange Ketten von Objekten, Maps oder Feldern sprengten beim Freigeben den
  Stapel.
- Riesige Zahlen: `TOUCH_X`, `TOUCH_Y` und `TOUCH_ID` stürzten ab,
  `IMAGE_DRAW_CIRCLE` hing; `GUI_KNOB`, `GUI_SLIDER`, `GUI_VSLIDER` und
  `GUI_SPINNER` meldeten bei NaN einen internen Fehler.

---

# For the notes of the next version

A collecting place until the version gets its notes. What stood here up to
2027.1 has gone into the notes of the version (`docs/releases/`).

## What changes for existing programs

- `IMAGE_CROP` beside the image is an error; until now you got the whole
  image, an image of negative size or a crash, depending on the position. A
  section reaching past the edge still gives the part inside the image.
- `GUI_TABLE_FILTER` on a column that does not exist is an error.
- `RENDERTARGET_NEW` takes at most 64 million pixels, `FONT_LOAD` at most
  size 4096.
- An expression may be nested at most 500 levels deep.

## New

Nothing yet.

## Fixed

- The language server (VS Code) and `CODE_CHECK$` crashed when a line had an
  umlaut in the wrong place and a variable was missing.
- Empty, truncated and damaged font files ended the program; now they are an
  error that `TRY` catches.
- A NUL character in a text made `FLIP`, `GUI_DRAW` or the window title
  fail. It is no longer drawn.
- `GUI_FILETREE_*` failed on some paths with umlauts, `dhrt doku referenz`
  on some files.
- `SORT` with a contradictory comparison (a random one, say) reported an
  internal error.
- Long chains of objects, maps or arrays overflowed the stack when freed.
- Huge numbers: `TOUCH_X`, `TOUCH_Y` and `TOUCH_ID` crashed,
  `IMAGE_DRAW_CIRCLE` hung; `GUI_KNOB`, `GUI_SLIDER`, `GUI_VSLIDER` and
  `GUI_SPINNER` reported an internal error for NaN.
