# Entwurf: das Modul grid (Spielfelder)

Stand 2026-11-30. Das erste eigene Modul für Strategiespiele und zugleich
die Probe, ob die Schnittstelle 2 ([eigene-module.md](../eigene-module.md))
für ein reines Rechenmodul taugt: kein Gerät, keine Bibliothek dahinter,
nur Mathematik über Feldern. Quelle `rust/module/spielfeld/`, gebaut wie
`qr` über `modul.yml`.

## Name: `grid`

`IMPORT "grid"`, Befehle `GRID_*`, Handle-Typ `GRID`.

- **Nicht `hexgrid`:** das Modul kann Hex-, Quadrat- und Dreiecksraster.
  Ein Name, der nur eins davon nennt, führt bei den anderen in die Irre.
- **Nicht `hex`:** `HEX` und `HEX$` sind eingebaute Befehle (Zahl als
  Sedezimaltext); `HEX_DISTANCE` neben `HEX$` läse sich wie ein Verwandter.
- **Kurz**, weil jeder Befehl damit beginnt (`nachgeladen.rs` verlangt das
  Präfix) -- `GRID_PATH` statt `HEXGRID_PATH`.
- Es gibt kein eingebautes Modul und keinen Befehl `grid`/`GRID_*`
  (`preprocess::MODULES`, `builtin_index.json` geprüft); `astar` und
  `tile_collide` bleiben, wie sie sind (Rechteckgitter mit Einzelaufrufen).

Der Ordner heißt `spielfeld` (deutsch wie die Quellen der Laufzeit), die
Crate und damit die Bibliothek `grid` (`grid.dll`, `libgrid.so`).

## Eine Form für alle Raster: das Handle trägt die Art

Jeder Befehl nimmt ein `GRID`-Handle. Darin stehen die **Art** (Hex spitz
oder flach, Quadrat mit 4 oder 8 Nachbarn, Dreieck), die **Lage auf dem
Schirm** (Größe, Ursprung) und, wenn das Raster eine Größe hat, die
**Karte** (Kosten, gesperrt, sichtdicht je Feld).

Die Alternative waren freie Befehle je Art (ein `GRID_HEX_DISTANCE` mit vier Zahlen, ein `GRID_SQUARE_DISTANCE`, dazu Größe und Ursprung bei jedem
Pixelbefehl). Dagegen:

- dreimal derselbe Befehlssatz, und das Programm entscheidet die Art an
  jeder Aufrufstelle statt einmal;
- ein `GRID_HEX_TO_PIXEL` mit `q, r, size, ox, oy, "pointy"` -- sechs Argumente für
  eine Frage, die das Programm je Bild hundertfach stellt;
- Wegsuche und Sichtfeld brauchen ohnehin die Karte im Handle.

Ein Handle anzulegen kostet nichts; ein Raster ohne Größe (`GRID_NEW("hex")`)
ist die unbegrenzte Ebene, für reine Geometrie.

## Koordinaten

Jeder Befehl nimmt und liefert die **eigenen Koordinaten der Art**, als
Paar `(q, r)`:

| Art | `kind` | Koordinaten | Nachbarn |
|---|---|---|---|
| Hex, Spitze oben | `"hex"`, `"hex-pointy"` | axial `(q, r)`, Würfel `s = -q - r` | 6 |
| Hex, Kante oben | `"hex-flat"` | axial `(q, r)` | 6 |
| Quadrat | `"square"` | `(x, y)` | 4 |
| Quadrat mit Diagonalen | `"square8"` | `(x, y)` | 8 |
| Dreieck | `"triangle"` | `(x, y)`: Spalte in der Reihe, Spitze oben, wenn `x + y` gerade | 3 |

**Hex rechnet axial**, weil Abstand, Linie, Ring und Drehung dort einfache
Formeln sind (Würfelkoordinaten ohne die überzählige dritte). **Versetzte
Koordinaten** (`col, row`, wie eine Karte aus Zeilen sie hat) sind nur
Umrechnung: `GRID_TO_OFFSET`/`GRID_FROM_OFFSET`, Versatz `"odd"` oder
`"even"` beim Anlegen (Reihen bei `hex-pointy`, Spalten bei `hex-flat`) --
das ergibt die vier Formen odd-r, even-r, odd-q, even-q.

**Die Karte ist ein Rechteck in versetzten Koordinaten** (`width` Spalten,
`height` Reihen), denn so sehen Strategiekarten aus und so liest man sie aus
einer Datei. `GRID_INDEX(g, q, r)` ist die Stelle `row * width + col` --
dieselbe, in der `GRID_CELLS` die Felder liefert und `GRID_SET_ALL` die
Werte nimmt. Ein Programm kann so eigene Felder (Gelände, Einheit) parallel
führen.

Dreiecke: Reihe `y`, Spalte `x`; Seitenlänge `size`, Höhe `size·√3/2`. Ihr
Abstand ist die Zahl der überquerten Gitterlinien der drei Richtungen
(`|ΔA| + |ΔB| + |ΔC|`), in den `#[test]`s gegen eine Breitensuche geprüft.

**Schirm:** `GRID_SET_LAYOUT(g, size, x, y)` -- `size` ist bei Hex der
Abstand Mitte–Ecke, bei Quadrat und Dreieck die Kantenlänge; `(x, y)` ist
der Mittelpunkt des Feldes `(0, 0)` (bei allen Arten derselbe Sinn).
Vorgabe 32 und `(0, 0)`. Ecken laufen auf dem Schirm im Uhrzeigersinn.

**Richtungen** zählen ab 0 = `(+1, 0)` gegen den Uhrzeigersinn (y nach
unten): Hex `(+1,0) (+1,-1) (0,-1) (-1,0) (-1,+1) (0,+1)`, Quadrat
`(+1,0) (0,-1) (-1,0) (0,+1)`, `square8` dazu die Diagonalen dazwischen,
Dreieck rechts, oben/unten (je nach Spitze), links.

## Rückgabeformen

Die Schnittstelle gibt Felder flach zurück (eine Dimension, feste
Elementart). Darum:

- **Felderlisten sind Paare** in einem `ARRAY OF INTEGER`:
  `[q0, r0, q1, r1, ...]`. Das Programm läuft `FOR i = 0 TO LEN(a) - 1 STEP 2`.
  Ein Feld aus Tupeln oder Objekten ginge nicht hinüber, ein Text (JSON)
  kostete Zerlegen auf beiden Seiten.
- **Ecken** als `ARRAY OF INTEGER` `[x0, y0, x1, y1, ...]`, gerundet --
  genau die Form, die `POLYGON` und `POLYGON_OUTLINE` nehmen.
- **Ein Punkt** (`GRID_TO_PIXEL`) als `ARRAY OF FLOAT [x, y]`, genau; ein
  einzelnes Feld (`GRID_FROM_PIXEL`, `GRID_NEIGHBOR`, Umrechnungen) als
  `ARRAY OF INTEGER [q, r]`. Zwei Befehle je Achse wären zwei Aufrufe und
  zwei Rechnungen.
- **Werte der ganzen Karte** (`GRID_GET_ALL`) als Feld in Indexfolge.
- **Keine MAP:** die Schlüssel wären Texte wie `"3,-2"`, die das Programm
  wieder zerlegen müsste. Paare in fester Folge sind billiger und lassen
  sich direkt zeichnen.

Ein Modulbefehl kostet ~120 ns je Aufruf (gemessen für den Entwurf einer
schlanken Laufzeit, 2026-11); darum liefert ein Befehl alles, wofür das Programm sonst schleifen müsste:
`GRID_RANGE` statt Radius-Schleife mit `GRID_DISTANCE`, `GRID_PATH` den
ganzen Weg statt Wegpunkt für Wegpunkt (wie `ASTAR_PATH_X`), `GRID_CENTERS`
die Mittelpunkte eines ganzen Weges zum Zeichnen.

## Befehle

| Befehl | Liefert |
|---|---|
| `GRID_NEW(kind, width = 0, height = 0, offset = "odd")` | `GRID`; ohne Größe die unbegrenzte Ebene |
| `GRID_FREE(grid)` | |
| `GRID_SET_LAYOUT(grid, size, x = 0, y = 0)` | |
| `GRID_WIDTH(grid)`, `GRID_HEIGHT(grid)` | INTEGER |
| `GRID_INSIDE(grid, q, r)` | BOOLEAN, auf der Karte (ohne Größe immer) |
| `GRID_INDEX(grid, q, r)` | INTEGER, Stelle in Indexfolge, -1 außerhalb |
| `GRID_CELLS(grid)` | alle Felder der Karte als Paare, in Indexfolge |
| `GRID_TO_OFFSET(grid, q, r)` / `GRID_FROM_OFFSET(grid, col, row)` | `[col, row]` / `[q, r]` |
| `GRID_TO_CUBE(grid, q, r)` / `GRID_FROM_CUBE(grid, x, y, z)` | `[q, r, s]` / `[q, r]`, nur Hex |
| `GRID_TO_PIXEL(grid, q, r)` | `ARRAY OF FLOAT [x, y]` |
| `GRID_FROM_PIXEL(grid, x, y)` | `[q, r]` des Feldes unter dem Punkt |
| `GRID_CORNERS(grid, q, r, scale = 1.0)` | Ecken für `POLYGON` |
| `GRID_CENTERS(grid, cells)` | Mittelpunkte einer Felderliste, gerundet |
| `GRID_DIRECTION_COUNT(grid)` | 6, 4, 8 oder 3 |
| `GRID_NEIGHBOR(grid, q, r, direction)` | `[q, r]`, auch außerhalb der Karte |
| `GRID_NEIGHBORS(grid, q, r)` | Paare, nur auf der Karte |
| `GRID_DISTANCE(grid, q1, r1, q2, r2)` | INTEGER, Schritte |
| `GRID_LINE(grid, q1, r1, q2, r2)` | Paare von Anfang bis Ende |
| `GRID_RING(grid, q, r, radius)` | Paare im Abstand `radius` |
| `GRID_RANGE(grid, q, r, radius)` | Paare bis `radius`, von innen nach außen |
| `GRID_SET_COST` / `GRID_GET_COST(grid, q, r)` | Kosten, ein Feld zu betreten (Vorgabe 1) |
| `GRID_SET_BLOCKED` / `GRID_GET_BLOCKED` | gesperrt für Wege |
| `GRID_SET_OPAQUE` / `GRID_GET_OPAQUE` | sichtdicht |
| `GRID_SET_ALL(grid, what, values)` / `GRID_GET_ALL(grid, what)` | ganze Karte: `"cost"`, `"blocked"`, `"opaque"` |
| `GRID_CLEAR(grid)` | Karte zurück auf Kosten 1, frei, durchsichtig |
| `GRID_SET_DIAGONAL_COST(grid, factor)` | `square8`: Diagonale kostet `factor` mal (Vorgabe 1) |
| `GRID_PATH(grid, q1, r1, q2, r2)` | Paare, Anfang und Ziel eingeschlossen; leer: kein Weg |
| `GRID_PATH_COST(grid, path)` | FLOAT, Kosten eines Weges |
| `GRID_REACHABLE(grid, q, r, budget)` | Paare, die mit `budget` erreichbar sind, billigste zuerst |
| `GRID_FOV(grid, q, r, radius)` | Paare, die von `(q, r)` aus zu sehen sind |

### Regeln der Karte

- **Kosten** sind die Kosten, ein Feld zu **betreten** (das Startfeld zählt
  nicht), eine Zahl >= 0; negativ ist ein Fehler. Gesperrt ist eine eigene
  Angabe, kein Sonderwert der Kosten: ein Feld kann teuer und sichtdicht
  sein (Berg), gesperrt und durchsichtig (Wasser) oder beides (Mauer).
- **Das Startfeld** eines Weges darf gesperrt sein (dort steht die Einheit),
  das Ziel nicht -- sonst ist der Weg leer.
- **`square8` schneidet keine Ecken:** ein Diagonalschritt geht nur, wenn
  beide angrenzenden Felder frei sind.
- **Sicht:** ein Feld ist sichtbar, wenn auf der Linie dorthin kein
  sichtdichtes Feld liegt (das Ziel selbst darf sichtdicht sein: die Mauer
  sieht man). Linien, die genau zwischen zwei Feldern laufen, werden einmal
  nach jeder Seite geprüft; eine freie genügt -- so verdeckt ein einzelnes
  Feld keine schmale Lücke.
- Befehle, die **Felder suchen** (`NEIGHBORS`, `RING`, `RANGE`, `PATH`,
  `REACHABLE`, `FOV`), liefern nur Felder auf der Karte. **`LINE`** und
  **`NEIGHBOR`** sind Geometrie und liefern, was die Rechnung ergibt.
- Außerhalb der Karte ist jedes Feld gesperrt und sichtdicht;
  `GRID_SET_*` dort ist ein Fehler, der das Feld nennt.

### Wegsuche

A* mit Kosten je Feld; Schätzung = Rasterabstand × kleinste Kosten der
Karte (`square8`: Oktil-Abstand), also nie zu hoch -- der Weg ist der
billigste. Bei gleichen Kosten entscheidet eine feste Folge, damit derselbe
Aufruf denselben Weg liefert. Ohne Karte (unbegrenzt) gibt es nichts, was
sperrt; der Weg ist dann eine kürzeste Treppe.

### Linie

Hex und `square8`: `N` = Abstand Punkte auf der Strecke zwischen den
Mittelpunkten, je auf ein Feld gerundet (der übliche Weg; ein winziger
Versatz entscheidet Gleichstände). `square` und `triangle`: die Felder, die
die Strecke der Reihe nach durchquert (jede Kante einzeln), damit
aufeinanderfolgende Felder Nachbarn sind.

## Fehler

Im Wortlaut der Laufzeit (`GRID_NEW: ...`), deutsch, mit englischer
Vorlage in `doku!`: unbekannte Art, Größe negativ oder über 10 000 je
Seite oder über 4 Millionen Felder, Feld außerhalb beim Setzen, Würfelkoordinaten ohne Summe 0, Befehl
nur für Hex, Radius über 1000, `GRID_SET_ALL` mit falscher Länge oder
Elementart, unbekanntes `what`.

## Was nicht drin ist (und wann)

- **Kartenformen** außer dem Rechteck (Sechseck, Raute): ein Rechteck mit
  gesperrten Rändern tut es bis dahin.
- **Drehen und Spiegeln** von Hexfeldern um eine Mitte -- kommt, wenn ein
  Spiel Vorlagen dreht.
- **Einflusskarten** (Abstand zu allen Zielen auf einmal, Dijkstra-Karte)
  -- naheliegende Erweiterung von `GRID_REACHABLE`.
- **Mehrere Felder je Einheit**, Zonen der Kontrolle: Sache des Spiels.

## Prüfen

- Rust-`#[test]`s in `rust/module/spielfeld/src/raster.rs` für die
  Mathematik (Umrechnungen hin und zurück, Abstand gegen Breitensuche,
  Linien zusammenhängend, Ringgrößen, Weg billigster, Sicht hinter
  Mauern). `modul.yml` lässt sie mit `pruefen: true` vor dem Bau laufen.
- `tests/pruef/werkzeugkette/modul_grid.dhtest`: baut das Modul mit cargo
  wie `modul_qr`, ruft jeden Befehl, prüft Fehler und Grabstein, dazu das
  Beispiel `examples/hexkarte` mit `--check` und als Bild.
