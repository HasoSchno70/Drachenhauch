# Modul `pdf`

Druckfertige Seiten schreiben — Rechnung, Lieferschein, Bericht, Etikett.

```basic
IMPORT "pdf"
```

## Millimeter, von oben

PDF selbst rechnet in Punkten und von **unten**. Wer eine Rechnung setzt,
denkt aber in „25 mm vom oberen Rand" — also rechnet dieses Modul so. Nur die
**Schriftgröße bleibt in Punkten**, weil sie jeder so kennt (11 pt).

```basic
DIM p AS PDF
p = PDF_NEW()                        ' A4 hoch
PDF_FONT(p, "sans-fett", 18)
PDF_TEXT(p, 20, 25, "Rechnung 4711") ' 20 mm von links, 25 mm von oben
PDF_LINE(p, 20, 36, 190, 36)
PDF_SAVE(p, "rechnung.pdf")
```

**Andere Formate** — ein Taschenbuch, ein Etikett, ein Plakat — nennt man mit
Breite und Höhe in Millimetern:

```basic
DIM buch AS PDF
buch = PDF_NEW("125x190")            ' ein Taschenbuch, 12,5 mal 19 cm
DIM etikett AS PDF
etikett = PDF_NEW("62x29")
PRINT PDF_PAGE_WIDTH(buch)           ' 125.0
```

Kommazahlen schreibt man mit Punkt (`"152.4x228.6"`, das sind 6 mal 9 Zoll),
erlaubt sind je Seite 1 bis 5080 mm. `quer` vertauscht Breite und Höhe wie bei
den Formaten mit Namen.

## Übersicht

| Funktion | Zweck |
|---|---|
| `PDF_NEW([size$[, orientation$]])` → PDF | `a0`…`a6`, `letter`, `legal` oder ein freies Maß in mm, Breite mal Höhe: `"125x190"`; `hoch`/`quer` |
| `PDF_PAGE(p)` | neue Seite beginnen -- die erste legt `PDF_NEW` schon an; solange sie leer ist, legt `PDF_PAGE` keine zweite an |
| `PDF_PAGE_COUNT(p)` → INTEGER | wie viele bisher |
| `PDF_PAGE_WIDTH(p)` / `PDF_PAGE_HEIGHT(p)` → FLOAT | Seitenmaß in mm |
| `PDF_TITLE(p, title$)` | Titel in den Dokument-Angaben |
| `PDF_SET_FONT(p, font$, size_pt)` | Schrift und Größe — bisher `PDF_FONT` |
| `PRINTER_DEFAULT$()` → STRING | der Name des Standarddruckers (`""` = keiner) |
| `PDF_FONT_LOAD(p, path$, name$)` | eine eigene TrueType-/OpenType-Schrift laden, danach unter `name$` für `PDF_FONT` da |
| `PDF_SET_COLOR(p, color)` | `RGB(…)` — gilt für Text, Striche und Flächen; eine Farbe mit Deckkraft ist ein Fehler (die setzt `PDF_OPACITY`) — bisher `PDF_COLOR` |
| `PDF_LINE_WIDTH(p, mm)` | Strichstärke |
| `PDF_DASH(p, dash_mm[, gap_mm])` | gestrichelt für alle folgenden Linien und Umrisse; ohne Lücke so lang wie der Strich, `PDF_DASH(p, 0)` wieder durchgezogen |
| `PDF_TEXT(p, x_mm, y_mm, text$[, angle_deg])` | Text setzen; `angle_deg` in Grad gegen den Uhrzeigersinn, gedreht um (x, y) |
| `PDF_TEXT_WIDTH(p, text$)` → FLOAT | Breite in mm, in der aktuellen Schrift und Größe |
| `PDF_LINE(p, x1, y1, x2, y2)` | Linie zeichnen |
| `PDF_RECT(p, x, y, width, height)` / `PDF_RECT_FILL(…)` | Umriss / Fläche |
| `PDF_CIRCLE(p, x, y, r)` / `PDF_CIRCLE_FILL(…)` | Kreis um (x, y), Umriss / Fläche |
| `PDF_POLYGON(p, xs, ys)` / `PDF_POLYGON_FILL(…)` | geschlossenes Vieleck aus zwei gleich langen Feldern, mindestens drei Punkte |
| `PDF_SET_OPACITY(p, opacity)` / `PDF_GET_OPACITY(p)` → FLOAT | Deckkraft 0..1 für alles Folgende (Wasserzeichen) — bisher `PDF_OPACITY` |
| `PDF_IMAGE(pdf, image, x, y, width[, height])` | ein Bild (`IMAGE`) in das Rechteck setzen, Maße in mm; ohne `h` nach dem Seitenverhältnis |
| `PDF_SAVE(p, path$)` | schreiben |
| `PDF_PRINT(p[, printer$[, copies[, target_file$]]])` | **drucken** — Windows über GDI, macOS/Linux über CUPS; siehe [Drucken](#drucken-und-vorschau) |
| `PDF_PREVIEW(p, page[, width_px])` → IMAGE | die Seite als Bild, für eine Vorschau im Fenster; Seiten zählen ab 1 wie im Druck |
| `PDF_FREE(p)` | Speicher freigeben — bisher `PDF_CLOSE` |

Schrift, Größe, Farbe, Strichstärke und Deckkraft sind Einstellungen des
**Dokuments**, nicht der Seite — sie gelten nach `PDF_PAGE` weiter. Die
Deckkraft steht im PDF als echte Durchsicht; beim Drucken unter Windows (GDI)
und in `PDF_PREVIEW` wird die Farbe stattdessen gegen das weiße Papier
gemischt — dasselbe Bild, solange darunter nichts liegt. Ein Passwortschutz
fehlt: krilla verschlüsselt nicht.

## Schriften

```text
sans    sans-fett    sans-kursiv    sans-fett-kursiv
serif   serif-fett   serif-kursiv   serif-fett-kursiv
mono    mono-fett    mono-kursiv    mono-fett-kursiv
```

Das sind **DejaVu Sans, DejaVu Serif und DejaVu Sans Mono**, in dhrt
eingebaut. Die Schriften werden **eingebettet** und auf die benutzten Zeichen
beschnitten — das PDF sieht auf jedem Rechner gleich aus, und eine Seite mit
ein paar Zeilen kostet trotzdem nur einige Kilobyte.

**Die alten Namen gehen weiter:** `helvetica`, `times` und `courier` (samt
`-fett`, `-kursiv`, `-fett-kursiv`) meinen `sans`, `serif` und `mono`. Bis
2026-09-14 schrieb das Modul die vierzehn Standardschriften der PDF-Leser,
ohne etwas einzubetten; seit dem Umbau auf [krilla](https://github.com/LaurenzV/krilla)
sieht ein altes Programm etwas anders aus, und seine Texte sind etwas breiter.
`symbol` und `zapfdingbats` gibt es nicht mehr — griechische Buchstaben und
Zeichen wie ✓ ✗ ★ ← → hat `sans` selbst.

**Eine eigene Schrift** lädt `PDF_FONT_LOAD` aus einer `.ttf`- oder
`.otf`-Datei (bei einer Sammlung `.ttc` die erste). Der Name ist frei, darf
aber keine eingebaute Schrift meinen:

```basic
PDF_FONT_LOAD(p, "fonts/NotoSansJP-Regular.ttf", "japanisch")
PDF_FONT(p, "japanisch", 12)
PDF_TEXT(p, 20, 40, "請求書")
```

## Bilder und Diagramme

`PDF_IMAGE` setzt ein `IMAGE` — aus `LOADIMAGE`, `IMAGE_NEW` oder einem
Render-Ziel. Ein Diagramm kommt so in den Bericht: in ein Render-Ziel zeichnen,
mit `RENDERTARGET_IMAGE` als Bild holen, einsetzen. Mit 10 Punkten je
Millimeter wird es gedruckt scharf:

```basic
DIM rt AS INTEGER : rt = RENDERTARGET_NEW(1700, 850)
RENDERTARGET_BEGIN(rt)
CHART_BOUNDS(c, 0, 0, 1700, 850)   ' kurz an die Stelle (0, 0) ...
CHART_DRAW(c)
RENDERTARGET_END()
CHART_BOUNDS(c, x, y, b, h)        ' ... und zurueck an seinen Platz
DIM bild AS IMAGE : bild = RENDERTARGET_IMAGE(rt)
PDF_IMAGE(p, bild, 20, 90, 170)    ' 170 mm breit
```

Ein durchsichtiger Punkt bleibt im PDF durchsichtig; beim Drucken über GDI
wird er auf weißes Papier gerechnet. Bis 2026.30 kannte das Modul keine
Bilder — ein Bericht musste seine Kurven Strich für Strich mit `PDF_LINE`
nachzeichnen, ohne Achsen und Beschriftung.

## Text und Breite

Der Text ist **Unicode** — Deutsch, Französisch, Polnisch, Griechisch,
Kyrillisch gehen mit den eingebauten Schriften. Ein Zeichen, das die gewählte
Schrift **nicht hat** (ein Emoji, ein chinesisches Zeichen in `sans`), ist ein
**Fehler** und wird nicht als leeres Kästchen gesetzt: auf einer Rechnung ist
ein stumm verschwundenes Zeichen schlimmer als eine Meldung. Dann hilft eine
eigene Schrift.

**`PDF_TEXT_WIDTH` misst, was gezeichnet wird** — mit derselben Textformung
(rustybuzz) wie das Setzen, samt Unterschneidung. Beträge lassen sich damit in
jeder Schrift exakt rechtsbündig setzen:

```basic
SUB Rechtsbuendig(p AS PDF, x AS FLOAT, y AS FLOAT, text AS STRING)
    PDF_TEXT(p, x - PDF_TEXT_WIDTH(p, text), y, text)
END SUB

PDF_FONT(p, "sans", 10)
Rechtsbuendig(p, 190, 120, "1.234,56 €")
```

Eine Zahlenspalte in `mono` sieht trotzdem oft besser aus: die Stellen stehen
untereinander.

## Drucken und Vorschau

Das Modul zeichnet seine Seiten **auf**. Dieselbe Seite geht damit auf drei
Ziele: die Datei (`PDF_SAVE`), den Drucker (`PDF_PRINT`) und ein Bild
(`PDF_PREVIEW`). Es gibt keinen PDF-Renderer dahinter; der Renderer ist das
Betriebssystem ([Entwurf](intern/entwurf-drucken.md)).

```basic
PDF_PRINT(p)                                   ' Standarddrucker, eine Kopie
PDF_PRINT(p, "Brother MFC-L3760CDW series", 2) ' Drucker und Kopien
PDF_PRINT(p, "Microsoft Print to PDF", 1, "ausgabe.pdf")   ' in eine Datei, ohne Dialog
DIM bild AS IMAGE : bild = PDF_PREVIEW(p, 1, 600)          ' Seite 1, 600 px breit
PRINT PRINTER_DEFAULT$() : PRINT PRINTERS()                ' für einen eigenen Dialog
```

- **Windows:** GDI auf den Drucker — der Treiber rastert. Gedruckt wird in
  denselben Schriften wie im PDF, Zeichen für Zeichen mit denselben
  Abständen. Ist genau diese Schrift in Windows installiert (Georgia, Arial …
  aus `C:/Windows/Fonts`), bekommt der Treiber Text; jede andere, auch die
  eingebauten, zeichnet das Modul als Umriss. Auf dem Papier ist das dasselbe,
  nur lässt sich solcher Text in einer Datei aus „Microsoft Print to PDF“
  nicht suchen oder kopieren — dafür ist `PDF_SAVE` da. Bis 2026.62 druckte
  Windows stattdessen mit Arial, Times New Roman und Courier New. Millimeter
  gelten ab Papierkante; den nicht druckbaren Rand rechnet das Modul heraus.
- **macOS/Linux:** die PDF geht an CUPS (`lp -d drucker -n kopien`), das
  PDF versteht — dort mit den eingebetteten Schriften. Eine `zieldatei` ist
  dort die PDF selbst.
- **`zieldatei`** ist für Drucker gedacht, die in eine Datei schreiben —
  „Microsoft Print to PDF" fragt dann **nicht** nach. Genau so prüft
  `tests/pruef/module/drucken.dhtest` den Druck: durch einen echten Treiber,
  zurückgelesen mit dem eigenen Leser `tests/pruef/_hilfen/pdftext.dh` —
  Text beider Seiten und, aus den Textmatrizen, die Lage des rechtsbündigen
  Betrags. Gemessen: zwei Seiten in ~0,9 s.
- `PRINTERS()` liefert die Namen, wie das System sie kennt, `PRINTER_DEFAULT$()`
  den Standarddrucker (`""`, wenn es keinen gibt). Eine Falle unter Windows: die
  Einstellung „Standarddrucker von Windows verwalten lassen“ macht den
  **zuletzt benutzten** Drucker zum Standard — nach einem Druck auf „Microsoft
  Print to PDF“ ist das dann der Standard. Wer einen bestimmten Drucker will,
  nennt ihn. Fehlt der Drucker oder
  nimmt er den Auftrag nicht an, ist das ein Fehler mit Namen, kein stilles
  Nichts.
- `PDF_PREVIEW` zeichnet auf weißes Papier, Text in derselben Schrift wie
  das PDF (eingebaut oder mit `PDF_FONT_LOAD` geladen) und Zeichen für
  Zeichen so gesetzt, wie `PDF_TEXT_WIDTH` misst -- ein rechtsbündiger Betrag
  endet in der Vorschau an derselben Stelle wie auf dem Papier (bis 2026.41
  stand dort raylibs Pixelschrift). Ligaturen wie „ff“ und „ffl“ (in
  `serif`) erscheinen ganz; bis 2026.62 fehlten dort Buchstaben
  („Hof mann“). Gedrehter Text bleibt in der
  Pixelschrift. Höhe nach Seitenverhältnis. Ein Programm ohne `SCREEN` (mit
  dem Modul `gtk` zum Beispiel) bekommt die Vorschau auch, ohne vorher ein
  Bild anzulegen -- und auf einem Rechner ohne OpenGL rechnet `dhrt` sie ohne
  Grafik, Punkt für Punkt dasselbe Bild (imgfx, „Ohne OpenGL“; bis 2026.62
  war sie dort ein Fehler).

Bewusst nicht: fremde PDFs drucken (das Modul druckt, was es gesetzt hat)
und ein nachgebauter Druckdialog — `PRINTERS()` plus eine Klappliste im
eigenen Fenster tut es, einheitlich und testbar. Duplex und Papierfach
fehlen; nachrüstbar als Treiberfelder.

## Zwei Zusagen

* **Dieselbe Eingabe ergibt dieselbe Datei** — es wird kein Erstellungsdatum
  hineingeschrieben, und die Dokumentkennung entsteht aus dem Inhalt. Das
  macht Prüfungen vergleichbar und einen Versionsverlauf lesbar; wer ein
  Datum braucht, schreibt es sichtbar auf die Seite, wo es hingehört.
* **Die Inhalte sind gepackt** (Deflate), und von jeder Schrift steht nur
  drin, was benutzt wurde.

## Was fehlt

Bilder, Tabellen-Automatik, Zeilenumbruch, Seitenzahlen-Automatik,
Verschlüsselung, Text von rechts nach links in gemischten Zeilen. Das ist ein
Setzkasten, kein Textsatzsystem — wer eine Seite baut, positioniert selbst.
Für den Fall, um den es geht (ein Formular mit festem Aufbau und wechselnden
Zahlen), ist das genau richtig; für einen fließenden Bericht mit Umbruch wäre
es zu wenig. krilla kann Bilder — nachrüstbar.

Beispiel: [examples/176_rechnung_pdf.dh](../examples/176_rechnung_pdf.dh) —
eine vollständige Rechnung mit Kopf, Anschriftfeld, Positionstabelle und
Summenblock.
