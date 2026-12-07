# Spielfelder: das Modul grid

Hexfelder, Quadrate und Dreiecke für Strategie- und Brettspiele: Koordinaten
umrechnen, Felder zeichnen, das Feld unter der Maus finden, Nachbarn,
Abstand, Linie, Ring und Bereich, dazu eine Karte mit Kosten je Feld,
Wegsuche (A*), Reichweite und Sichtfeld. `grid` ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die `IMPORT "grid"`
lädt, nicht Teil der Laufzeit.

## Holen

```bash
dhrt paket suche hex
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-grid/drachenhauch-modul-grid.zip --als grid
```

Das legt die Bibliothek für alle Systeme nach `pakete/grid/`. Selbst
bauen: `cargo build --release` in
[`rust/module/spielfeld`](../rust/module/spielfeld/README.md) und die
Bibliothek neben das Programm legen.

## Ein erstes Programm

```basic
IMPORT "grid"
DIM g AS GRID = GRID_NEW("hex", 12, 8)
GRID_SET_LAYOUT(g, 24, 40, 40)
GRID_SET_BLOCKED(g, 4, 2)
GRID_SET_COST(g, 3, 3, 3)
DIM weg AS ARRAY OF INTEGER = GRID_PATH(g, 0, 0, 7, 3)
PRINT "Schritte: "; LEN(weg) \ 2 - 1; ", Kosten: "; GRID_PATH_COST(g, weg)
SCREEN(640, 400)
WHILE NOT QUITREQUESTED()
    CLS(RGB(20, 24, 30))
    DIM alle AS ARRAY OF INTEGER = GRID_CELLS(g)
    DIM i AS INTEGER
    FOR i = 0 TO LEN(alle) - 1 STEP 2
        POLYGON_OUTLINE(GRID_CORNERS(g, alle[i], alle[i + 1]), RGB(90, 160, 80))
    NEXT
    DIM pkt AS ARRAY OF INTEGER = GRID_CENTERS(g, weg)
    FOR i = 0 TO LEN(pkt) - 3 STEP 2
        LINEW(pkt[i], pkt[i + 1], pkt[i + 2], pkt[i + 3], 3, RGB(230, 60, 50))
    NEXT
    FLIP()
WEND
```

Ein größeres Beispiel ist [`examples/hexkarte`](../examples/hexkarte/LIESMICH.md):
Gelände, ein Klick wählt das Ziel, Reichweite und Sichtfeld.

## Raster und Koordinaten

Ein `GRID` trägt die Art, die Lage auf dem Schirm und, mit Breite und Höhe,
die Karte. Jeder Befehl nimmt die Koordinaten der Art als `q, r`:

| Art (`kind`) | Koordinaten | Nachbarn |
|---|---|---|
| `hex` / `hex-pointy` | axial `(q, r)`, Spitze oben; Würfel `s = -q - r` | 6 |
| `hex-flat` | axial `(q, r)`, Kante oben | 6 |
| `square` | `(x, y)` | 4 |
| `square8` | `(x, y)`, mit Diagonalen | 8 |
| `triangle` | `(x, y)`: Spalte in der Reihe, Spitze oben, wenn `x + y` gerade | 3 |

Hexfelder rechnen **axial** -- dort sind Abstand, Linie und Ring einfache
Formeln. Eine Karte aus Zeilen hat dagegen **versetzte** Koordinaten
(Spalte, Reihe): `GRID_TO_OFFSET` und `GRID_FROM_OFFSET` rechnen um, der
Versatz `"odd"` oder `"even"` beim Anlegen wählt, ob die ungeraden oder die
geraden Reihen (bei `hex-flat`: Spalten) verschoben sind.

**Die Karte** ist ein Rechteck aus `width` Spalten und `height` Reihen in
versetzten Koordinaten. `GRID_INDEX` nennt die Stelle eines Feldes
(`row * width + col`); in dieser Folge liefert `GRID_CELLS` die Felder und
nimmt `GRID_SET_ALL` die Werte. Ohne Breite und Höhe ist das Raster die
unbegrenzte Ebene, für reine Geometrie.

**Felderlisten sind Paare:** ein `ARRAY OF INTEGER` `[q0, r0, q1, r1, ...]`,
gelesen mit `FOR i = 0 TO LEN(a) - 1 STEP 2`. Ecken und Mittelpunkte zum
Zeichnen kommen genauso (`[x0, y0, ...]`) -- die Form, die `POLYGON` nimmt.

**Richtungen** zählen ab 0 = rechts `(+1, 0)` gegen den Uhrzeigersinn
(y nach unten); Ringe laufen in derselben Folge.

## Befehle

| Befehl | Was es tut |
|---|---|
| `GRID_NEW(kind, width = 0, height = 0, offset = "odd")` | ein Raster; mit `width` und `height` eine Karte (je Seite bis 10000, zusammen bis 4 Millionen Felder) |
| `GRID_FREE(grid)` | gibt das Raster frei |
| `GRID_SET_LAYOUT(grid, size, x = 0.0, y = 0.0)` | Lage auf dem Schirm: `size` ist bei Hex Mitte bis Ecke, sonst die Kantenlänge; `(x, y)` ist die Mitte des Feldes `(0, 0)`. Vorgabe 32 und `(0, 0)` |
| `GRID_WIDTH(grid)` / `GRID_HEIGHT(grid)` | Spalten und Reihen der Karte, 0 ohne Karte |
| `GRID_INSIDE(grid, q, r)` | liegt das Feld auf der Karte? |
| `GRID_INDEX(grid, q, r)` | Stelle des Feldes, -1 außerhalb |
| `GRID_CELLS(grid)` | alle Felder der Karte als Paare in Indexfolge |
| `GRID_TO_OFFSET(grid, q, r)` | `[col, row]` |
| `GRID_FROM_OFFSET(grid, col, row)` | `[q, r]` |
| `GRID_TO_CUBE(grid, q, r)` | nur Hex: `[q, r, s]` |
| `GRID_FROM_CUBE(grid, q, r, s)` | nur Hex: `[q, r]`; die Summe muss 0 sein |
| `GRID_TO_PIXEL(grid, q, r)` | die Mitte des Feldes als `ARRAY OF FLOAT [x, y]` |
| `GRID_FROM_PIXEL(grid, x, y)` | das Feld unter dem Punkt als `[q, r]` -- für die Maus |
| `GRID_CORNERS(grid, q, r, scale = 1.0)` | die Ecken für `POLYGON`, im Uhrzeigersinn; `scale` < 1 rückt sie zur Mitte |
| `GRID_CENTERS(grid, cells)` | die Mitten einer Felderliste, gerundet -- einen Weg zeichnen |
| `GRID_DIRECTION_COUNT(grid)` | 6, 4, 8 oder 3 |
| `GRID_NEIGHBOR(grid, q, r, direction)` | der Nachbar in einer Richtung, auch außerhalb der Karte |
| `GRID_NEIGHBORS(grid, q, r)` | die Nachbarn auf der Karte |
| `GRID_DISTANCE(grid, q1, r1, q2, r2)` | Abstand in Schritten |
| `GRID_LINE(grid, q1, r1, q2, r2)` | die Felder auf der Linie, Anfang und Ende eingeschlossen |
| `GRID_RING(grid, q, r, radius)` | die Felder im Abstand `radius` |
| `GRID_RANGE(grid, q, r, radius)` | die Felder bis `radius`, von innen nach außen |
| `GRID_SET_COST(grid, q, r, cost)` / `GRID_GET_COST(grid, q, r)` | was es kostet, das Feld zu betreten (Vorgabe 1, nie negativ) |
| `GRID_SET_BLOCKED(grid, q, r, blocked = TRUE)` / `GRID_GET_BLOCKED(grid, q, r)` | gesperrt für Wege; außerhalb gilt alles als gesperrt |
| `GRID_SET_OPAQUE(grid, q, r, opaque = TRUE)` / `GRID_GET_OPAQUE(grid, q, r)` | sichtdicht; außerhalb gilt alles als sichtdicht |
| `GRID_SET_ALL(grid, what, values)` | `"cost"`, `"blocked"` oder `"opaque"` für die ganze Karte, ein Wert je Feld in Indexfolge |
| `GRID_GET_ALL(grid, what)` | dasselbe zurück: Kosten als `ARRAY OF FLOAT`, sonst `ARRAY OF BOOLEAN` |
| `GRID_CLEAR(grid)` | die Karte zurück auf Kosten 1, frei, durchsichtig |
| `GRID_SET_DIAGONAL_COST(grid, factor)` | `square8`: ein Diagonalschritt kostet `factor` mal so viel (Vorgabe 1) |
| `GRID_PATH(grid, q1, r1, q2, r2)` | der billigste Weg als Paare, Anfang und Ziel eingeschlossen; leer, wenn es keinen gibt |
| `GRID_PATH_COST(grid, path)` | was ein Weg kostet: jedes betretene Feld nach dem ersten |
| `GRID_REACHABLE(grid, q, r, budget)` | die Felder, die mit `budget` erreichbar sind, billigste zuerst |
| `GRID_FOV(grid, q, r, radius)` | die Felder, die von `(q, r)` aus zu sehen sind |

## Wege und Sicht

* **Kosten** gelten fürs Betreten; das Startfeld zählt nicht. Gesperrt ist
  eine eigene Angabe: ein Berg kann teuer und sichtdicht sein, Wasser
  gesperrt und durchsichtig, eine Mauer beides.
* **Das Startfeld** darf gesperrt sein (dort steht die Einheit), das Ziel
  nicht -- sonst ist der Weg leer.
* **`square8` schneidet keine Ecken:** ein Diagonalschritt geht nur, wenn
  beide angrenzenden Felder frei sind.
* **Sicht:** ein Feld ist sichtbar, wenn auf der Linie dorthin kein
  sichtdichtes Feld liegt; das sichtdichte Feld selbst sieht man. Läuft
  die Linie genau zwischen zwei Feldern, genügt eine freie Seite.
  `radius` zählt Schritte wie `GRID_DISTANCE`: bei `square8` ist die Sicht
  darum ein Quadrat. Wer sie rund will, behält nur die Felder, deren Mitte
  nah genug liegt (`GRID_TO_PIXEL`).
* `GRID_NEIGHBORS`, `GRID_RING`, `GRID_RANGE`, `GRID_PATH`,
  `GRID_REACHABLE` und `GRID_FOV` liefern nur Felder auf der Karte;
  `GRID_LINE` und `GRID_NEIGHBOR` sind Geometrie und liefern, was die
  Rechnung ergibt.
* Derselbe Aufruf liefert denselben Weg: bei gleichen Kosten entscheidet
  eine feste Folge.

## Tempo

Ein Befehl eines Moduls kostet um 120 ns, dazu seine Rechnung. Darum
liefern die Befehle ganze Listen: `GRID_RANGE` statt einer Schleife über
`GRID_DISTANCE`, `GRID_CENTERS` für einen ganzen Weg, `GRID_SET_ALL` für
die ganze Karte. Eine Karte mit 16 × 11 Feldern Bild für Bild zu zeichnen
(je Feld `GRID_CORNERS` und `POLYGON`) ist kein Aufwand.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch:
`GRID_SET_COST: das Feld (9, 9) liegt nicht auf der Karte`,
`GRID_NEW: unbekannte Art 'hexagon' -- erwartet hex, hex-pointy, hex-flat, square, square8 oder triangle`.
Ein freigegebenes Raster meldet sich wie jedes Handle
(„das GRID-Handle 0 wurde mit GRID_FREE freigegeben“).

Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-spielfeld.md](intern/entwurf-modul-spielfeld.md).
