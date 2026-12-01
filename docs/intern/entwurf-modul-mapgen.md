# Entwurf: das Modul mapgen (Kartenerzeugung)

Stand 2026-12-01. Das zweite Modul für Strategiespiele nach
[grid](../modul-grid.md): Karten erzeugen statt von Hand zeichnen --
Höhen und Feuchte aus Rauschen, Inseln, Höhlen, Provinzen, Flüsse,
Orte für Städte. Ein reines Rechenmodul ohne fremde Crates, gebaut wie
`qr` und `grid` über `modul.yml`.

## Name: `mapgen`

`IMPORT "mapgen"`, Befehle `MAPGEN_*`, Handle-Typ `MAPGEN`. Kurz, englisch,
in Spielen der übliche Name für genau das. Nicht `noise`: Rauschen ist nur
ein Teil, Höhlen, Provinzen und Flüsse sind keins. Es gibt kein
eingebautes Modul und keinen Befehl dieses Namens. Der Ordner heißt wie
das Modul (`rust/module/mapgen`, wie `qr`, `gtk`, `score`) -- dann greift
auch die Regel in `dhrt_check.dhtest`, die Beispiele eigener Module
übergeht.

## Ebenen in einem Handle

Ein `MAPGEN` ist ein Rechteck aus `width` × `height` Feldern mit beliebig
vielen **Ebenen**: benannte FLOAT-Felder (`"hoehe"`, `"feuchte"`,
`"fluss"`). Jeder Befehl liest und schreibt Ebenen im Modul; zum Programm
geht erst das Ergebnis (`MAPGEN_GET`, `MAPGEN_CLASSIFY`).

Die Alternative waren freie Befehle, die Felder nehmen und zurückgeben
(`h = MAPGEN_SMOOTH(h)`). Dagegen: eine Karte von 128 × 80 sind 10 240
Werte, die bei jedem Schritt zweimal über die Grenze gingen (je Wert eine
Umwandlung), und eine Kette aus Rauschen, Insel, Glätten, Flüssen sind
leicht zehn Schritte. Mit Ebenen geht ein Wert nur einmal hinüber.

Ebenennamen sind ohne Groß/klein (wie Namen in Drachenhauch). Ein Befehl,
der eine Ebene schreibt, legt sie an; eine Ebene lesen, die es nicht gibt,
ist ein Fehler, der sie nennt.

## Dieselbe Indexfolge wie grid

Werte liegen in **Indexfolge `row * width + col`** -- dieselbe, die
`GRID_SET_ALL` nimmt und `GRID_CELLS` liefert. Eine erzeugte Karte geht
mit einem Aufruf in ein Raster:

```basic
GRID_SET_ALL(g, "blocked", wasser)
```

**Lage:** `MAPGEN_NEW(width, height, seed, layout)` mit `layout` wie bei
grid: `"square"` (4 Nachbarn), `"square8"` (8), `"hex"` (Spitze oben,
versetzte Reihen), `"hex-flat"` (versetzte Spalten), dazu `offset`
`"odd"`/`"even"`. Die Lage bestimmt zweierlei:

- **wo ein Feld liegt**, wenn Rauschen und Abstände gerechnet werden --
  auf einer Hexkarte ist die ungerade Reihe um ein halbes Feld verschoben
  und die Reihen liegen √3/2 dicht; sonst wären Inseln in die Länge
  gezogen;
- **wer Nachbar ist** für Glätten, Zusammenhang, Provinzen und Flüsse
  (Höhlen zählen auf Quadraten immer die 8 ringsum, so arbeitet der
  bekannte Zellautomat).

Dreiecke kann das Modul nicht: Kartenerzeugung auf Dreiecken ist selten,
und grid rechnet sie ohne Karte.

## Gleicher Keim, gleiche Karte

Alles hängt nur am Keim (`seed`) und den Argumenten -- auf jedem System
dieselbe Karte (nur `+ - * /`, `floor`, `sqrt`, die IEEE genau festlegt;
kein `sin`/`pow` im Rauschen). Ein Spiel kann eine Karte also als Zahl
speichern oder teilen. Jede Ebene bekommt ihren eigenen Strom aus Keim und
Ebenennamen: `"hoehe"` und `"feuchte"` sind verschieden, dieselbe Ebene
zweimal erzeugt ist gleich.

## Befehle

| Befehl | Was es tut |
|---|---|
| `MAPGEN_NEW(width, height, seed = 0, layout = "square", offset = "odd")` | das Handle |
| `MAPGEN_FREE(map)` | |
| `MAPGEN_WIDTH`, `MAPGEN_HEIGHT` | |
| `MAPGEN_SET_SEED(map, seed)` | neuer Keim für die folgenden Befehle |
| `MAPGEN_NOISE(map, layer, scale = 16.0, octaves = 4, kind = "fbm")` | Gradientenrauschen, `scale` = Größe der Formen in Feldern, Oktaven mit halber Stärke und doppelter Frequenz; `kind` `fbm`, `ridged` (Grate), `billow` (Kuppen). Werte um 0..1 |
| `MAPGEN_RANDOM(map, layer)` | weißes Rauschen 0..1 |
| `MAPGEN_FILL(map, layer, value)` | |
| `MAPGEN_APPLY(map, layer, op, value = 0.0)` | je Feld: `add`, `mul`, `min`, `max`, `invert` (1 - v), `step` (v >= value: 1, sonst 0), `abs` |
| `MAPGEN_COMBINE(map, target, source, op = "add", weight = 1.0)` | zwei Ebenen: `add`, `sub`, `mul`, `min`, `max`, `lerp` |
| `MAPGEN_FALLOFF(map, layer, strength = 1.0, shape = "radial")` | zum Rand hin absenken: eine Insel (`radial`) oder ein Festland mit Küste ringsum (`square`) |
| `MAPGEN_NORMALIZE(map, layer)` | auf 0..1 strecken |
| `MAPGEN_SMOOTH(map, layer, passes = 1)` | Mittel mit den Nachbarn |
| `MAPGEN_QUANTILE(map, layer, fraction)` | der Wert, unter dem `fraction` der Felder liegen -- „40 % Wasser“ |
| `MAPGEN_GET(map, layer)` | `ARRAY OF FLOAT` in Indexfolge |
| `MAPGEN_GET_INT(map, layer)` | gerundet, `ARRAY OF INTEGER` (Provinzen, Kennungen) |
| `MAPGEN_SET(map, layer, values)` | eine Ebene aus dem Programm |
| `MAPGEN_CLASSIFY(map, layer, thresholds)` | `ARRAY OF INTEGER`: wie viele Schwellen der Wert erreicht -- Gelände aus Höhe |
| `MAPGEN_CAVES(map, layer, fill = 0.45, steps = 4)` | Höhlen per Zellautomat: 1 = Fels, 0 = frei; der Rand ist Fels |
| `MAPGEN_LABEL(map, target, source, min = 0.5)` | zusammenhängende Gebiete mit Wert >= `min`, größtes = 0, sonst -1; liefert ihre Zahl |
| `MAPGEN_REGIONS(map, target, count, mask = "", min = 0.5)` | `count` Provinzen (Kennung 0..count-1, außerhalb der Maske -1), zusammenhängend, etwa gleich groß |
| `MAPGEN_RIVERS(map, target, height, sea = 0.35, min_flow = 30)` | Flüsse: Wasser fließt bergab zum Meer (Senken werden überlaufen); `target` = Einzugsgebiet in Feldern, wo es >= `min_flow` ist, sonst 0 |
| `MAPGEN_POINTS(map, count, distance, mask = "", min = 0.5)` | bis zu `count` Orte mit mindestens `distance` Abstand, als Paare `[col, row, ...]` |

**Rückgabeformen** wie bei grid: Felder in Indexfolge, Orte als Paare in
versetzten Koordinaten (`[col, row]`, mit grid über `GRID_FROM_OFFSET` zu
axial). Keine MAP: Ebenen haben Namen, ihre Werte eine feste Folge.

**Tempo:** jeder Befehl rechnet über die ganze Karte im Modul; eine
Karte von 128 × 80 mit Rauschen, Insel, Flüssen und Provinzen ist ein
gutes Dutzend Aufrufe, die Werte gehen einmal zum Programm.

## Verfahren

- **Rauschen:** Perlin-Gradientenrauschen (2D, verbesserte Fassung mit
  Quintik), Vertauschungstafel aus splitmix64 über Keim und Ebenennamen.
  fbm summiert Oktaven und teilt durch die Summe der Stärken; `ridged` =
  1 - |n|, `billow` = |n|. Abgebildet auf 0..1 um 0.5.
- **Höhlen:** Startfüllung mit `fill`, dann `steps` Runden: Quadrat
  (Moore, 8) Fels bei >= 5 Felsnachbarn, bleibt Fels bei >= 4; Hex (6)
  Fels bei >= 4, bleibt bei >= 3. Felder außerhalb zählen als Fels.
- **Provinzen:** Keime per Poisson-Scheibe in der Maske, dann
  Dijkstra von allen Keimen zugleich über die Nachbarn mit der Länge des
  Schritts; gleiche Entfernung entscheidet die kleinere Kennung.
- **Flüsse:** Priority-Flood (Barnes 2014): vom Rand und vom Meer aus
  bergauf; jedes Landfeld bekommt ein Feld bergab, Senken laufen über.
  Einzugsgebiet = Felder, die über es abfließen.
- **Orte:** alle erlaubten Felder in zufälliger Folge, ein Feld wird
  genommen, wenn kein genommenes näher als `distance` liegt (Eimer der
  Größe `distance`).

## Was nicht drin ist

- Biome aus zwei Ebenen in einer Tafel (Höhe × Feuchte): zwei
  `MAPGEN_CLASSIFY` und eine Tafel im Programm tun es.
- Erosion über viele Tropfen, Plattentektonik, Wellenfunktionskollaps
  (Kacheln nach Regeln) -- jedes ein Modul für sich.
- Dreiecksraster, Karten, die nicht rechteckig sind.

## Prüfen

- Rust-`#[test]`s: gleicher Keim gleiche Ebene, Rauschen stetig und im
  Bereich, Höhlen mit festem Rand, Gebiete zusammenhängend und nach Größe,
  jede Provinz zusammenhängend, jeder Fluss endet im Meer oder am Rand,
  Orte halten den Abstand.
- `tests/pruef/werkzeugkette/modul_mapgen.dhtest`: jeder Befehl, Fehler,
  Grabstein, englische Meldungen, dazu `examples/inselkarte` mit
  `--check` und Bild.
