# Modul `imgfx`

Bild-Effekte: skalieren, rotieren, spiegeln, einfärben. Die Filter geben ein **neues** IMAGE zurück, das Original bleibt erhalten — Verkettung ist sicher. Daneben gibt es Befehle, die **in** ein Bild malen (`IMAGE_DRAW_*`), und seit 2026-08-31 solche, mit denen ein Programm Bilder **herstellt** statt sie nur anzuzeigen: [anlegen, zusammensetzen und speichern](#bilder-anlegen-zusammensetzen-und-speichern).

```basic
IMPORT "imgfx"
```

## Übersicht

| Funktion | Rückgabe |
|---|---|
| `IMAGE_SCALE(image, w, h [, filter$])` | IMAGE (neu, in `w × h`) — **bilinear geglättet**; mit `filter$` (`lanczos`, `bikubisch`, `box`, `hamming`, `linear`) gerechnet wie Pillows `Image.resize`, Zahl für Zahl |
| `IMAGE_SCALE_NN(image, w, h)` | IMAGE (neu, in `w × h`) — **ohne Interpolation** (Nearest-Neighbour), für Pixelgrafik |
| `IMAGE_ROTATE(image, angle_deg)` | IMAGE (neu, Bounding-Box wächst ggf.) — **tastet neu ab**, Vielfache von 90° exakt, siehe unten; nur ganze Grad (ein Rest ist ein Fehler) |
| `IMAGE_ROTATE_CW(image)` | IMAGE (neu, um 90° im Uhrzeigersinn) — **exakt**, `w × h` → `h × w` |
| `IMAGE_ROTATE_CCW(image)` | IMAGE (neu, um 90° gegen den Uhrzeigersinn) — **exakt** |
| `IMAGE_FLIP(image, flip_x, flip_y)` | IMAGE (neu, gespiegelt) |
| `IMAGE_TINT(image, color)` | IMAGE (neu, RGB-multipliziert; eine Farbe mit Deckkraft multipliziert auch sie) |
| `IMAGE_COPY(image)` | IMAGE (tiefer Klon) |

### Weitere Filter (geben ebenfalls ein neues IMAGE zurück)

| Funktion | Rückgabe / Wirkung |
|---|---|
| `IMAGE_CROP(image, x, y, w, h)` | IMAGE (neu, Ausschnitt `w × h` ab `x,y`). Ragt er über den Rand, zählt nur der Teil im Bild; liegt er ganz daneben, ist das ein Fehler |
| `IMAGE_RESIZE_CANVAS(image, w, h, offx, offy[, fill])` | IMAGE (neu): Bild auf Leinwand `w × h` ab Offset `offx,offy`; freie Fläche mit `fill` (Default schwarz) |
| `IMAGE_BLUR(image, radius)` | IMAGE (neu, Gauß-Weichzeichner, `radius` in px) |
| `IMAGE_BRIGHTNESS(image, n)` | IMAGE (neu): Helligkeit, `n` = `-255..255` |
| `IMAGE_CONTRAST(image, n)` | IMAGE (neu): Kontrast, `n` = `-100..100` |
| `IMAGE_ENHANCE(image, kind$, factor)` | IMAGE (neu): `helligkeit`, `kontrast` oder `saettigung` wie Pillows `ImageEnhance` — `1.0` lässt das Bild, `0.0` ergibt Schwarz, Grau (Mittelwert) bzw. Graustufen, über `1.0` verstärkt; die Deckkraft bleibt |
| `IMAGE_GRAYSCALE(image)` | IMAGE (neu, in Graustufen) |
| `IMAGE_INVERT(image)` | IMAGE (neu, Farben invertiert) |
| `IMAGE_REPLACE_COLOR(image, from, to)` | IMAGE (neu): tauscht **exakt** die Farbe `from` gegen `to` |
| `IMAGE_COLOR_TO_ALPHA(image, color [, threshold])` | IMAGE (neu): macht eine Hintergrundfarbe durchsichtig wie „Farbe zu Alpha“ in GIMP -- Mischungen werden halb durchsichtig und entmischt, ein Schein bleibt weich; `threshold` (0..1) nimmt schwache Reste ganz weg. Zum Freistellen von Logos und Sprites vor einfarbigem Grund |

### In ein Image zeichnen (MUTIEREND — verändert das übergebene IMAGE)

Anders als die Filter geben diese **kein** neues Handle zurück, sondern malen direkt in das Image. Ideal, um zur Ladezeit eine Grafik zusammenzubauen (z. B. leere Leinwand via `IMAGE_NEW(w, h)`, dann bemalen).

**Jeder dieser Aufrufe lädt die ganze Textur neu hoch** — gemessen **1,16 µs
pro Aufruf**. Was das heißt, hängt davon ab, wie viele es sind:

| | |
|---|---|
| ein Pinselstrich, ein paar Punkte je Bild | belanglos |
| eine Fläche von 64×64 Punkt für Punkt | 4,7 ms — geht gerade noch in ein Bild |
| dasselbe bei 256×256 | rund 75 ms — ein sichtbarer Ruckler |

Für ein Malprogramm ist das der Normalfall und in Ordnung; wer *ganze
Flächen* setzt, nimmt besser `IMAGE_CLEAR`, `IMAGE_DRAW_RECT` mit echter
Größe oder `IMAGE_DRAW_IMAGE` statt einer Schleife über Einzelpunkte.

**Innerhalb EINES Bildes sieht man nur den Endstand.** Wer dasselbe IMAGE
zweimal im selben Frame zeichnet und dazwischen ändert, bekommt **beide Male
den neuen Inhalt** — ein Vorher/Nachher nebeneinander geht so nicht:

```basic
IMPORT "imgfx"
DIM b AS IMAGE : b = IMAGE_NEW(16, 16, &HFF0000)
DRAWIMAGE(b, 10, 10)                      ' zeigt GRUEN, nicht rot
IMAGE_DRAW_RECT(b, 0, 0, 16, 16, &H00FF00)
DRAWIMAGE(b, 40, 10)                      ' zeigt gruen
```

Der Grund ist das Zeichenmodell: ein Zeichenbefehl merkt sich nur, *welche*
Textur er benutzt, und nachgesehen wird erst beim `FLIP`. Wer zwei Stände
nebeneinander braucht, braucht zwei Bilder (`IMAGE_COPY`).



| Funktion | Wirkung |
|---|---|
| `IMAGE_DRAW_LINE(image, x1, y1, x2, y2, color)` | Linie ins Image |
| `IMAGE_DRAW_CIRCLE(image, cx, cy, r, color)` | gefüllter Kreis ins Image |
| `IMAGE_DRAW_RECT(image, x, y, w, h, color)` | gefülltes Rechteck ins Image |
| `IMAGE_DRAW_TEXT(image, x, y, text$, size, color[, font])` | Text ins Image; ohne `font` die eingebaute Schrift wie bisher, mit `font` eine per `LOADFONT` oder `LOADFONT_IMAGE` geladene (über halbdurchsichtigem Grund richtig gemischt wie `IMAGE_DRAW_IMAGE`; eine SDF-Schrift geht nicht) |
| `IMAGE_TEXT(text$, size, color[, font])` | IMAGE — ein neues Bild, genau so groß wie der Text (so breit, wie `TEXT_WIDTH` ihn misst), auf durchsichtigem Grund — für Schilder, Beschriftungen auf Texturen, Billboards mit Text |
| `IMAGE_ALPHA_MASK(image, mask)` | IMAGE — Deckkraft aus einem zweiten Bild übernehmen (weiche Ränder) |
| `IMAGE_ALPHA_CROP(image, threshold)` | IMAGE — durchsichtigen Rand wegschneiden; `threshold` sagt, ab welcher Deckkraft ein Pixel zählt |
| `IMAGE_ALPHA_PREMULTIPLY(image)` | IMAGE — Farbe mit der Deckkraft vorab verrechnen; verhindert dunkle Säume beim Skalieren |
| `IMAGE_DITHER(image, r, g, b, a)` | IMAGE — Farbtiefe senken und den Fehler verteilen. **Nur 5,6,5,0 / 5,5,5,1 / 4,4,4,4** — alles andere wird abgelehnt, weil raylib sonst ein unbrauchbares Format liefert |
| `IMAGE_PALETTE(image, max)` | ARRAY OF INTEGER — die häufigsten Farben des Bildes |
| `IMAGE_CHANNEL(image, channel)` | IMAGE — ein Kanal (`0` rot, `1` grün, `2` blau, `3` Deckkraft) als Graustufenbild, etwa die Deckkraft als Maske sehen und bearbeiten |

### Formen mit Kommazahlen und Deckkraft

Die Befehle oben kennen nur ganze Zahlen, gefuellte Kreise und Linien von
einem Punkt Breite -- und jeder laedt die Textur neu hoch. Wer eine Grafik aus
vielen Formen **herstellt** (Kacheln, Symbole, Knoepfe), braucht mehr: ein
gefuelltes Vieleck, eine dicke Linie, abgerundete Ecken, einen Ring, einen
Verlauf. Dafuer diese acht (gebaut fuer den Kachel-Generator des Circuit
Runners, `spiele/circuitrunner/make_tiles.dh`):

| Funktion | Wirkung |
|---|---|
| `IMAGE_FILL_RECT(image, x0, y0, x1, y1, color [, opacity])` | Rechteck von Ecke zu Ecke, beide Grenzen eingeschlossen |
| `IMAGE_FRAME(image, x0, y0, x1, y1, width, color [, opacity])` | Rahmen der Breite `width`, nach innen gezeichnet |
| `IMAGE_FILL_ROUNDRECT(image, x0, y0, x1, y1, radius, color [, opacity])` | Rechteck mit abgerundeten Ecken |
| `IMAGE_FILL_ELLIPSE(image, cx, cy, rx, ry, color [, opacity])` | gefuellte Ellipse um `cx, cy`; mit `rx = ry` ein Kreis |
| `IMAGE_RING(image, cx, cy, r, width, color [, opacity])` | Kreisring vom Radius `r` nach innen |
| `IMAGE_FILL_POLY(image, xs, ys, color [, opacity])` | gefuelltes Vieleck aus zwei Feldern mit den Eckpunkten, auch konkav |
| `IMAGE_POLYLINE(image, xs, ys, width, color [, opacity])` | Linienzug der Breite `width` mit runden Gelenken |
| `IMAGE_GRADIENT(image, x0, y0, x1, y1, color1, color2 [, vertical [, opacity1, opacity2]])` | Verlauf im Rechteck, per Vorgabe von oben nach unten; mischt Farbe und Deckkraft |

**Geschrieben wird UEBER, nicht gemischt.** Ein Punkt bekommt genau die Farbe
und Deckkraft, die der Befehl nennt -- mit `opacity` 0 stanzt man ein Loch
in eine Flaeche. `opacity` ist ein Anteil **0..1** wie ueberall (bis 2026.54
0..255; ein Wert darueber ist ein Fehler). Ohne `opacity` gilt die Farbe wie ueberall (`&Hrrggbb` ist
deckend, `RGBA` mit Deckkraft 1..255). Die Deckkraft ist ein eigenes Argument,
weil sich "vollstaendig durchsichtig" als Farbe nicht schreiben laesst: das
oberste Byte 0 heisst deckend. Wer mischen will, zeichnet in ein eigenes Bild
und legt es mit `IMAGE_DRAW_IMAGE` darueber.

**Koordinaten sind Kommazahlen, ein Punkt sitzt auf seiner ganzzahligen
Stelle**, Grenzen gelten einschliesslich. Es gibt keine Kantenglaettung -- wer
weiche Kanten will, zeichnet in doppelter oder vierfacher Groesse und
verkleinert mit `IMAGE_SCALE`. Was ueber den Bildrand hinausgeht, faellt weg.

**Hochgeladen wird erst beim naechsten `FLIP`**, nicht je Aufruf: tausend
Formen in ein Bild kosten also einmal Hochladen statt tausendmal. Gelesen
(`GETPIXEL`, `IMAGE_SAVE`, `IMAGE_DRAW_IMAGE`, `IMAGE_SCALE` ...) wird ohnehin
das Bild selbst und nicht die Textur -- das sieht den neuen Stand sofort.

## Bilder anlegen, zusammensetzen und speichern

Diese fuenf machen aus einem IMAGE etwas, das ein Programm nicht nur anzeigen,
sondern auch **herstellen** kann. Vorher war es eine Einbahnstrasse:
hineinzeichnen ging, aber ein durchsichtiges Bild liess sich nicht anlegen,
kein Bild in ein anderes setzen, nichts wegradieren, die Deckkraft nicht lesen
und ueberhaupt nichts speichern.

| Funktion | Wirkung |
|---|---|
| `IMAGE_NEW(width, height [, color])` | IMAGE — ein neues Bild; **ohne Farbe vollstaendig durchsichtig** |
| `IMAGE_CLEAR(image [, x, y, w, h])` | einen Bereich vollstaendig durchsichtig machen — der Radierer; ohne Rechteck das ganze Bild |
| `IMAGE_DRAW_IMAGE(target, source, x, y [, qx, qy, qw, qh] [, tint])` | ein Bild in ein anderes zeichnen, mit Deckkraft gemischt; wahlweise nur ein Ausschnitt der Quelle (`qw`/`qh` = -1: bis zum Rand, so geht auch `tint:` allein) |
| `IMAGE_SAVE(image, path$ [, with_alpha])` | das Bild in eine Datei schreiben (`.png`, `.bmp`, `.jpg`, `.tga`, `.ico` — ein Programmsymbol mit 256, 48, 32 und 16 Punkten, nicht quadratisch mittig auf durchsichtigem Grund); mit `FALSE` ohne Deckkraft-Kanal (RGB) — Druckdienste lehnen ein PNG mit Alphakanal ab, auch wenn jeder Punkt deckend ist. Die Deckkraft wird dabei weggelassen, nicht verrechnet: wer einen Grund will, legt das Bild vorher auf ein deckendes |
| `IMAGE_GET_ALPHA(image, x, y)` | Deckkraft eines Bildpunkts, 0..255; `-1` ausserhalb (core, kein IMPORT noetig) — bisher `GETALPHA` |
| `IMAGE_FROM_BUFFER(buffer)` | IMAGE — ein Bild aus den Bytes einer Bilddatei (PNG, JPG, BMP, GIF, QOI, DDS, WebP, TIFF, HEIC), etwa aus `HTTP_BYTES` oder `BUFFER_FROM_BASE64`; das Format steht in den ersten Bytes |
| `IMAGE_TO_BUFFER(image [, with_alpha])` | BUFFER — das Bild als PNG-Bytes, ohne Umweg über eine Datei; mit `FALSE` ohne Deckkraft-Kanal wie bei `IMAGE_SAVE` |
| `IMAGE_MIPMAPS(image)` | INTEGER — verkleinerte Stufen für die Textur anlegen und trilinear filtern: ein feines Muster auf einer fernen 3D-Fläche flimmert dann nicht mehr. Liefert die Zahl der Stufen; nach `IMAGE_DRAW_*` werden sie nachgezogen |
| `IMAGE_SET_SMOOTH(image, on)` | vergrößert weich statt in scharfen Punkten (bilinear) -- für eine kleine Karte, die groß gezeigt wird (Licht, Nebel, Höhen), ohne Mipmaps anzulegen; `FALSE` macht die Punkte wieder scharf. Ein neues Bild (auch eine Kopie) beginnt scharf |
| `IMAGE_GET_SMOOTH(image)` | BOOLEAN — ob das Bild weich vergrößert wird (nach `IMAGE_SET_SMOOTH` oder `IMAGE_MIPMAPS`) |
| `IMAGE_SAVE_GIF(images, path$ [, fps_or_durations [, repeat [, count]]])` | mehrere Bilder als **bewegtes GIF** schreiben |
| `IMAGE_LOAD_GIF(path$)` | ARRAY OF IMAGE — alle Einzelbilder eines bewegten GIFs, schon zusammengesetzt (auch wenn ein Bild nur einen Teil erneuert); eine Datei, die kein GIF ist, ergibt ein einziges Bild |
| `IMAGE_GIF_DELAYS(path$)` | ARRAY OF INTEGER — die Dauer jedes Einzelbilds in Millisekunden, in derselben Reihenfolge; das Gegenstück zum Feld, das `IMAGE_SAVE_GIF` nimmt (core, kein Fenster nötig) |

```basic
IMPORT "imgfx"
' Zwei Ebenen zu einem Bild verrechnen und sichern.
DIM unten AS IMAGE : unten = IMAGE_NEW(64, 64, &H204060)
DIM oben AS IMAGE  : oben  = IMAGE_NEW(64, 64)          ' durchsichtig
IMAGE_DRAW_CIRCLE(oben, 32, 32, 20, &HFFCC00)
IMAGE_CLEAR(oben, 28, 28, 8, 8)                          ' ein Loch radieren

DIM fertig AS IMAGE : fertig = IMAGE_NEW(64, 64)
IMAGE_DRAW_IMAGE(fertig, unten, 0, 0)
IMAGE_DRAW_IMAGE(fertig, oben, 0, 0)
IMAGE_SAVE(fertig, "ebenen.png")
```

**Gemischt wird richtig, auch wenn das Ziel halbdurchsichtig ist**
("ueber"-Regel nach Porter-Duff): Orange mit Deckkraft 60 ueber Orange mit
Deckkraft 59 bleibt Orange und hat danach Deckkraft 105. Bis 2026-09-14 lief
`IMAGE_DRAW_IMAGE` ueber raylibs `ImageDraw`, und das machte daraus ein Gruen
(Rot 0x01) -- sichtbar als gruenlicher Schein um jede weich gezeichnete Form.
Ueber deckendem Grund ist das Ergebnis dasselbe wie vorher.

**Warum `IMAGE_NEW` und nicht `GENTEX_COLOR`:** ein vollstaendig durchsichtiges
Bild laesst sich ueber eine **Farbe** gar nicht ausdruecken. Die Farbkonvention
deutet Deckkraft 0 als *deckend* — nur so bleiben `&Hrrggbb` und `RGB(r,g,b)`
undurchsichtig. `IMAGE_NEW` ohne Farbe umgeht das.

**Warum `GETALPHA` und nicht ein viertes Byte in `GETPIXEL`:** aus demselben
Grund. `GETPIXEL` liefert eine *Farbe* zurueck — ein durchsichtiger Punkt kaeme
dort als deckendes Schwarz an. Wer wissen will, ob ein Punkt leer ist, fragt
`GETALPHA(bild, x, y) = 0`.

**`IMAGE_CLEAR` mischt nicht, es schreibt.** Ein durchsichtiges Rechteck
einzumischen waere ein Nichts-Tun; Radieren muss den Punkt ersetzen.

**`IMAGE_SAVE` und die Endung.** Sie bestimmt das Format, und eine unbekannte
wird abgelehnt statt stillschweigend nichts zu tun (raylib schriebe dann nur
eine Zeile ins Protokoll, und das Programm glaubte, es haette gespeichert).
Ein misslungenes Schreiben — fehlendes Verzeichnis, kein Schreibrecht — meldet
sich ebenfalls; nachgesehen wird an der Datei selbst, weil die raylib-Bindung
das Erfolgs-Flag verwirft.

**`IMAGE_FREE` und was danach gilt.** Ein Bild belegt Arbeitsspeicher *und*
eine Textur im Grafikspeicher; bis 2026-08-31 blieben beide bis zum
Programmende liegen. Für ein Spiel, das seine Bilder einmal lädt, ist das
egal — für alles, was laufend welche erzeugt (ein Editor mit
Rückgängig-Schritten, eine Vorschau, ein Bildbetrachter), war es ein Leck,
das mit jedem Schritt wuchs. Gemessen an 1200 Kopien zu 256×256:
**393 MB gegen 91 MB.**

Nach dem Freigeben ist das Handle **nicht wiederverwendbar und wird auch
nicht neu vergeben**. Jede weitere Benutzung meldet sich im Klartext
(`… wurde mit IMAGE_FREE freigegeben`) statt still auf ein fremdes Bild zu
zeigen — das ist der Grund, warum der Platz stehen bleibt. Ein zweites
`IMAGE_FREE` auf dasselbe Handle ist still (bis 2026.53 ein Fehler). `GETPIXEL` und
`GETALPHA` bleiben bei ihrer alten Zusage und liefern `-1`.

`LOADIMAGE` merkt sich Pfad → Handle; beim Freigeben wird der Eintrag
mitgelöscht, ein späteres `LOADIMAGE` desselben Pfades lädt also neu.

**Wovon es nichts weiß:** eine Textur, die per `MODEL_TEXTURE` an ein Modell
gegangen ist, lebt dort als reine Nummer weiter (raylibs `Texture2D` ist ein
Struct ohne Zählung) — dieses Modell zeigt danach ins Leere. Bilder in einem
Widget oder einem Sprite-Atlas melden sich immerhin, weil ihr Zeichenweg das
Handle prüft. **Nicht anlegen ist billiger als anlegen und freigeben:** wer
in einer Schleife Momentaufnahmen braucht, legt die Plätze besser einmal an
und überschreibt sie mit `IMAGE_CLEAR` + `IMAGE_DRAW_IMAGE`.

**Bewegte GIFs.** `IMAGE_SAVE_GIF` nimmt ein `ARRAY OF IMAGE` (oder ein
TUPLE) und schreibt daraus eine Animation. `wiederholen` ist die
Endlosschleife (Vorgabe TRUE), `anzahl` sagt, **wie viele Plätze des Feldes
gelten** — ein `DIM b[16] AS IMAGE` mit drei belegten Plätzen ist der
Normalfall, und die leeren wären sonst ein Fehler.

**Der dritte Parameter ist zweierlei:**

| Form | Bedeutung |
|---|---|
| eine Zahl | **Bilder je Sekunde** für alle (Vorgabe 10) |
| ein ARRAY / TUPLE | **Dauer je Bild in Millisekunden** |

```basic
IMPORT "imgfx"
DIM b[3] AS IMAGE
DIM i AS INTEGER
FOR i = 0 TO 2
    b[i] = IMAGE_NEW(16, 16)
    IMAGE_DRAW_CIRCLE(b[i], 4 + i * 4, 8, 3, &HE84B4B)
NEXT
IMAGE_SAVE_GIF(b, "lauf.gif", 8)                  ' 8 Bilder je Sekunde
IMAGE_SAVE_GIF(b, "pose.gif", [1000, 80, 80])     ' erste Pose wird gehalten
```

Dass die **Einheit wechselt**, ist Absicht: ein einzelnes Bild hat keine
Bildrate, es hat eine Dauer. `[4, 12]` als „250 ms, dann 83 ms" zu lesen wäre
die schlechtere Zumutung. Sind es weniger Zeiten als Bilder, ist das ein
Fehler — die letzte stillschweigend zu wiederholen wäre eine Vermutung, und
eine falsche Zeit sieht man dem GIF nicht an, man merkt sie nur.

Genau dafür gibt es das: eine Bildfolge hält eine Pose und lässt die Bewegung
dazwischen schnell durchlaufen. Der Sprite-Editor
(`examples/189_sprite_editor.dh`) schreibt seine Einzelbild-Dauern so heraus.

**Was GIF nicht kann, und was daraus folgt:**

- **Höchstens 256 Farben je Bild.** Pixelgrafik bleibt fast immer darunter —
  deshalb wird die Farbtafel *exakt* aus den vorhandenen Farben gebaut, solange
  es höchstens 255 sind. Erst darüber wird zusammengefasst, und dann verschieben
  sich Farben. Ein Verfahren, das immer zusammenfasst, hätte schon ein
  Vier-Farben-Sprite verfälscht.
- **Durchsichtigkeit nur ganz oder gar nicht.** Ein Punkt ist durchsichtig oder
  deckend, nichts dazwischen; entschieden wird bei Deckkraft 128. Das Format
  kennt nichts anderes.
- **Eine Leinwand für alle Bilder.** Verschieden große Bilder werden abgelehnt
  statt beschnitten — Beschneiden wäre stiller Verlust.
- Die Dauer je Bild rechnet GIF in Hundertstelsekunden. Unter 2 legen die
  meisten Betrachter still ihre eigene fest (meist 10), deshalb wird dort
  geklemmt: sonst liefe die Ausgabe **langsamer** als verlangt, ohne Hinweis.

**Nicht dabei: Bilder ueber die Zwischenablage.** `CLIPBOARD_GET`/`SET` koennen
nur Text. raylibs `GetClipboardImage` gibt es nur unter Windows, und ein Befehl,
den es auf zwei von drei Betriebssystemen nicht gibt, ist eine Falle.

Komplette Fenster-Demo mit allen neuen Ops: [examples/122_imgfx.dh](../examples/122_imgfx.dh).

Alle Funktionen brauchen die native Grafik-Runtime (`dhrt` mit dem `graphics`-Feature). Die Bild-Pipeline wird durch ein vorangegangenes `LOADIMAGE` oder `SCREEN` initialisiert.

## Ohne OpenGL

Ohne `SCREEN` legt das erste Bild ein verstecktes Fenster an, nur für den
Grafikkontext. Geht das nicht -- kein passendes OpenGL (virtuelle Maschine,
Remotedesktop, ein Läufer der CI) oder kein Bildschirm --, rechnet `dhrt` die
Bilder ohne Grafik im Speicher weiter und sagt es einmal mit einer Warnung.
So gehen `IMAGE_NEW`, `IMAGE_LOAD`, `IMAGE_FROM_BUFFER`, `IMAGE_LOAD_SVG`, `IMAGE_FROM_SVG`, `IMAGE_SAVE`, `IMAGE_TO_BUFFER`, `IMAGE_FREE`, `IMAGE_WIDTH`, `IMAGE_HEIGHT`, `IMAGE_SCALE`, `IMAGE_CROP`, `IMAGE_COPY`, `IMAGE_GET_PIXEL`, `IMAGE_GET_ALPHA`, dazu `PDF_PREVIEW`, `PDF_IMAGE` und die Bilder
eigener Module (das Modul `gtk` zeichnet sie). Gerechnet wird mit denselben
Funktionen wie mit Grafik: eine PDF-Vorschau ist Punkt für Punkt dasselbe
Bild. Alles andere -- Filter, Zeichnen ins Bild, `SCREEN` -- bleibt ein
abfangbarer Fehler „Kein Fenster moeglich“. Ein Programm mit einer anderen
Oberfläche (Modul `gtk`) setzt so seine Berichte auch dort; bis 2026.62 war
dort jedes Bild ein Fehler.

## Beispiel

```basic
IMPORT "imgfx"

DIM hero AS IMAGE
hero = LOADIMAGE("assets/hero.png")          ' z.B. 16x16

DIM klein AS IMAGE
klein = IMAGE_SCALE(hero, 8, 8)              ' halbe Groesse

DIM gross AS IMAGE
gross = IMAGE_SCALE(hero, 32, 32)            ' doppelte Groesse (weich)

DIM pixelig AS IMAGE
pixelig = IMAGE_SCALE_NN(hero, 32, 32)       ' doppelte Groesse, Pixel bleiben Pixel

DIM rot_held AS IMAGE
rot_held = IMAGE_TINT(hero, RGB(255, 80, 80))   ' rot getoent

DIM mirror AS IMAGE
mirror = IMAGE_FLIP(hero, TRUE, FALSE)       ' horizontal gespiegelt

DIM gedreht AS IMAGE
gedreht = IMAGE_ROTATE(hero, 45.0)           ' 45 Grad
```

## Wichtige Eigenschaften

**Filter lassen das Original stehen:** `IMAGE_TINT(hero, ...)` und die anderen Effekte geben ein neues Bild zurück, `hero` bleibt unverändert. Anders die Zeichenbefehle `IMAGE_DRAW_*` und `IMAGE_FILL_*`: sie malen in das Bild selbst und liefern nichts zurück.

**Verkettbar:** Effekte lassen sich kombinieren:

```basic
DIM kombi AS IMAGE
kombi = IMAGE_ROTATE(IMAGE_TINT(IMAGE_SCALE(hero, 32, 32), RGB(255, 200, 0)), 30.0)
```

(Hero zuerst auf 32×32 skaliert, dann gelb getönt, dann um 30° gedreht.)

**Bounding-Box bei ROTATE wächst:** Wenn man ein 16×16-Quadrat um 45° dreht, wird das resultierende Bild größer (die Ecken stoßen heraus). Bei 90° bleibt's quadratisch — das Bild wird in eine "neue" Bounding-Box passend gerendert.

```basic
DIM r0 AS IMAGE
r0 = IMAGE_ROTATE(hero, 0.0)                 ' immer noch 16x16
DIM r45 AS IMAGE
r45 = IMAGE_ROTATE(hero, 45.0)               ' jetzt 22x22
DIM r90 AS IMAGE
r90 = IMAGE_ROTATE(hero, 90.0)               ' wieder 16x16
```

> **`IMAGE_ROTATE` tastet neu ab -- außer bei Vielfachen von 90°.** Für
> einen beliebigen Winkel rechnet sie trigonometrisch; ein Pixelbild kommt
> dabei verwaschen zurück. Bei 90°, 180° und 270° (auch -90°) dreht sie seit
> 2026.55 exakt wie `IMAGE_ROTATE_CW` / `IMAGE_ROTATE_CCW`; bis dahin verlor
> sie auch dort einen Streifen und verschob das Bild.
>
> Für Vierteldrehungen gibt es `IMAGE_ROTATE_CW` / `IMAGE_ROTATE_CCW`: die
> sortieren die Punkte nur um, verlieren also nichts und erfinden nichts.
> Breite und Höhe tauschen dabei — aus 16×32 wird 32×16. Dieselbe
> Unterscheidung wie `IMAGE_SCALE` gegen `IMAGE_SCALE_NN`; sie fällt hier nur
> stärker auf, weil eine Vierteldrehung eigentlich verlustfrei ist.

```basic
' Exakt -- fuer Sprites die einzige brauchbare Drehung:
DIM rechts AS IMAGE : rechts = IMAGE_ROTATE_CW(hero)     ' 16x32 -> 32x16
DIM links AS IMAGE  : links  = IMAGE_ROTATE_CCW(hero)
' Zweimal CW ist eine halbe Drehung, dreimal ist CCW.
```

**TINT als RGB-Multiplikation:** `IMAGE_TINT(img, color)` multipliziert jeden Pixel mit `color`/255 pro Kanal:

| Tint-Farbe | Effekt |
|---|---|
| `&HFFFFFF` (Weiß) | unverändert |
| `&H000000` (Schwarz) | komplett schwarz |
| `&HFF0000` (Rot) | nur Rot-Kanal überlebt |
| `&HFF8080` | rosa-getönt (Hell-Rot mit etwas Grün/Blau) |
| `&H808080` | halb so hell |

**SCALE:** verlangt `w > 0` und `h > 0`. Negative oder Null wirft.

**FLIP:** `flipX = TRUE` spiegelt horizontal (links-rechts), `flipY = TRUE` vertikal (oben-unten).

## Anwendungs-Beispiele

**Pickup-Aufblitzen** (Coin wird kurz weiß bevor sie verschwindet):

```basic
IMPORT "imgfx"

DIM coin AS IMAGE
coin = LOADIMAGE("assets/coin.png")
DIM coin_flash AS IMAGE
coin_flash = IMAGE_TINT(coin, RGB(255, 255, 255))

' Im Game-Loop: solange Pickup-Animation laeuft, das aufgehellte Bild zeigen
DRAWIMAGE(coin_flash, coin_x, coin_y)
```

**Vorbereiten von Spritesheet-Variants** (statt jedes Frame zur Laufzeit zu transformieren):

```basic
IMPORT "imgfx"

DIM hero_normal AS IMAGE
hero_normal = LOADIMAGE("assets/hero.png")
DIM hero_red AS IMAGE
hero_red = IMAGE_TINT(hero_normal, RGB(255, 80, 80))     ' getroffen
DIM hero_left AS IMAGE
hero_left = IMAGE_FLIP(hero_normal, TRUE, FALSE)         ' nach links laufen
```

So wirst du ohne Performance-Probleme bei jedem Frame nur noch das richtige Bild blitten, keine Re-Transformation.

**Pixel-Art-Skalierung:**

```basic
IMPORT "imgfx"

' 16x16-Sprite auf 64x64 fuer Detail-Anzeige im Inventar
DIM mini AS IMAGE
mini = LOADIMAGE("assets/sword.png")
DIM big AS IMAGE
big = IMAGE_SCALE(mini, 64, 64)
```

## Performance

`IMAGE_SCALE`, `IMAGE_ROTATE`, `IMAGE_FLIP`, `IMAGE_TINT` allokieren jedes Mal ein neues Bild. Mache sie **einmal beim Laden**, nicht in jedem Frame. Wenn du dynamische Effekte willst (z.B. variabler Tint), nutze stattdessen das [Sprite-Modul](module-sprite.md) mit `SPRITE_TINT` — das kümmert sich pro Frame intelligent darum.

## Komplettes Beispiel

Siehe [examples/27_imgfx.dh](../examples/27_imgfx.dh) — Konsolen-Demo mit allen Effekten und Verkettung.
