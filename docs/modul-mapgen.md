# Karten erzeugen: das Modul mapgen

Inseln, Kontinente, Höhlen, Provinzen, Flüsse und Orte für Städte -- aus
einer Zahl, dem Keim. `mapgen` rechnet auf **Ebenen**: benannten
Zahlenfeldern über der ganzen Karte, die im Modul bleiben, bis das
Programm das Ergebnis abholt. `mapgen` ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die
`IMPORT "mapgen"` lädt, nicht Teil der Laufzeit. Es passt zum Modul
[grid](modul-grid.md): beide zählen die Felder in derselben Folge.

## Holen

```bash
dhrt paket suche karte
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-mapgen/drachenhauch-modul-mapgen.zip --als mapgen
```

Das legt die Bibliothek für alle Systeme nach `pakete/mapgen/`. Selbst
bauen: `cargo build --release` in
[`rust/module/mapgen`](../rust/module/mapgen/README.md) und die Bibliothek
neben das Programm legen.

## Eine Insel

```basic
IMPORT "mapgen"
DIM m AS MAPGEN = MAPGEN_NEW(96, 60, seed: 4, layout: "hex")
MAPGEN_NOISE(m, "hoehe", scale: 20, octaves: 5)
MAPGEN_NORMALIZE(m, "hoehe")
MAPGEN_FALLOFF(m, "hoehe")
MAPGEN_NORMALIZE(m, "hoehe")
DIM meer AS FLOAT = MAPGEN_QUANTILE(m, "hoehe", 0.45)
DIM gelaende AS ARRAY OF INTEGER = MAPGEN_CLASSIFY(m, "hoehe", [meer, meer + 0.04, 0.8])
MAPGEN_RIVERS(m, "fluss", "hoehe", sea: meer, min_flow: 60)
MAPGEN_FILL(m, "land", 0)
MAPGEN_COMBINE(m, "land", "hoehe")
MAPGEN_APPLY(m, "land", "step", meer + 0.000001)
PRINT "Provinzen: "; MAPGEN_REGIONS(m, "provinz", 10, mask: "land")
DIM staedte AS ARRAY OF INTEGER = MAPGEN_POINTS(m, 12, 10, mask: "land")
DIM provinz AS ARRAY OF INTEGER = MAPGEN_GET_INT(m, "provinz")
```

`gelaende` hat danach je Feld 0 (Meer), 1 (Strand), 2 (Land) oder 3
(Gebirge); 45 % der Karte sind Meer, ganz gleich, wie das Rauschen
ausfiel. Ein vollständiges Programm mit Feuchte, Wald und Steppe ist
[`examples/inselkarte`](../examples/inselkarte/LIESMICH.md).

## Ebenen, Folge, Lage

* **Ebenen** sind FLOAT-Felder mit einem Namen (ohne Groß/klein). Ein
  Befehl, der eine Ebene schreibt, legt sie an; eine Ebene lesen, die es
  nicht gibt, ist ein Fehler. Zum Programm geht eine Ebene erst mit
  `MAPGEN_GET`, `MAPGEN_GET_INT` oder `MAPGEN_CLASSIFY`.
* **Folge:** Werte liegen in Indexfolge `row * width + col` -- dieselbe,
  die `GRID_SET_ALL` des Moduls grid nimmt. Eine erzeugte Karte geht mit
  einem Aufruf in ein Raster. Orte kommen als Paare `[col, row, ...]`.
* **Lage:** `layout` ist `"square"` (4 Nachbarn), `"square8"` (8),
  `"hex"` (Spitze oben, ungerade Reihen um ein halbes Feld versetzt) oder
  `"hex-flat"` (versetzte Spalten); `offset` `"even"` versetzt die geraden.
  Die Lage bestimmt, wo ein Feld liegt (sonst wären Inseln auf einer
  Hexkarte verzerrt), und wer Nachbar ist. Bei `"square8"` zählt
  `MAPGEN_LABEL` einen schrägen Nachbarn nur, wenn auch die beiden Felder
  daneben dazugehören -- wie die Wege in grid, die keine Ecke schneiden.
  Sonst hingen Gebiete an einer Ecke zusammen, die man dort nicht
  betreten kann.
* **Keim:** Dieselben Befehle mit demselben Keim geben auf jedem System
  dieselbe Karte. Jede Ebene hat ihren eigenen Zufall: `"hoehe"` und
  `"feuchte"` unterscheiden sich, dieselbe Ebene zweimal erzeugt nicht.

## Befehle

| Befehl | Was es tut |
|---|---|
| `MAPGEN_NEW(width, height, seed = 0, layout = "square", offset = "odd")` | eine Karte (je Seite bis 4096, zusammen bis 4 Millionen Felder) |
| `MAPGEN_FREE(map)` | gibt die Karte frei |
| `MAPGEN_WIDTH(map)` / `MAPGEN_HEIGHT(map)` | Spalten und Reihen |
| `MAPGEN_SET_SEED(map, seed)` | neuer Keim für die folgenden Befehle |
| `MAPGEN_NOISE(map, layer, scale = 16.0, octaves = 4, kind = "fbm")` | Rauschen 0..1: `scale` ist die Größe der Formen in Feldern, jede weitere Oktave halb so stark und doppelt so fein; `kind` `fbm` (Hügelland), `ridged` (Grate) oder `billow` (Kuppen) |
| `MAPGEN_RANDOM(map, layer)` | weißes Rauschen 0..1, jedes Feld für sich |
| `MAPGEN_FILL(map, layer, value)` | alle Felder auf einen Wert |
| `MAPGEN_APPLY(map, layer, op, value = 0.0)` | je Feld: `add`, `mul`, `min`, `max`, `invert` (1 - v), `step` (1, wo v >= value, sonst 0), `abs` |
| `MAPGEN_COMBINE(map, target, source, op = "add", weight = 1.0)` | `source` in `target` einrechnen: `add`, `sub` (mal `weight`), `mul`, `min`, `max`, `lerp` (um `weight` zu `source` hin) |
| `MAPGEN_FALLOFF(map, layer, strength = 1.0, shape = "radial")` | zum Rand hin absenken: `radial` gibt eine Insel, `square` ein Festland mit Küste ringsum; innen bleibt das Rauschen fast unberührt |
| `MAPGEN_NORMALIZE(map, layer)` | auf 0..1 strecken |
| `MAPGEN_SMOOTH(map, layer, passes = 1)` | jedes Feld mit seinen Nachbarn mitteln |
| `MAPGEN_QUANTILE(map, layer, fraction)` | der Wert, unter dem `fraction` der Felder liegen -- daraus der Meeresspiegel |
| `MAPGEN_GET(map, layer)` | die Ebene als `ARRAY OF FLOAT` |
| `MAPGEN_GET_INT(map, layer)` | gerundet als `ARRAY OF INTEGER` (Provinzen, Gebiete) |
| `MAPGEN_SET(map, layer, values)` | eine Ebene aus einem Feld des Programms |
| `MAPGEN_CLASSIFY(map, layer, thresholds)` | je Feld, wie viele der aufsteigenden Schwellen der Wert erreicht |
| `MAPGEN_CAVES(map, layer, fill = 0.45, steps = 4)` | Höhlen per Zellautomat: 1 = Fels, 0 = frei; der Rand ist immer Fels |
| `MAPGEN_LABEL(map, target, source, min = 0.5)` | zusammenhängende Gebiete mit Wert >= `min` numerieren, das größte 0, sonst -1; liefert ihre Zahl |
| `MAPGEN_REGIONS(map, target, count, mask = "", min = 0.5)` | `count` Provinzen (0 bis `count` - 1), etwa gleich groß, nur wo die Maske >= `min` ist (sonst -1); liefert ihre Zahl |
| `MAPGEN_RIVERS(map, target, height, sea = 0.35, min_flow = 30.0)` | Flüsse: je Landfeld, wie viele Felder über es abfließen, wo es mindestens `min_flow` sind, sonst 0 |
| `MAPGEN_POINTS(map, count, distance, mask = "", min = 0.5)` | bis zu `count` Orte mit mindestens `distance` Abstand als Paare `[col, row, ...]` |

## Was die Verfahren tun

* **Rauschen** ist Perlin-Gradientenrauschen, mehrere Oktaven übereinander.
  Es ist glatt: Nachbarn haben ähnliche Werte, große `scale` gibt große
  Formen.
* **Höhlen:** Erst ist jedes Feld mit der Wahrscheinlichkeit `fill` Fels,
  dann wird `steps` Mal geglättet -- auf Quadraten wird ein Feld Fels mit
  5 von 8 Felsnachbarn und bleibt es mit 4, auf Hexfeldern mit 4 und 3 von
  6.
* **Provinzen** wachsen von weit verteilten Keimen gleichzeitig über die
  Nachbarn, die nächste gewinnt. Jede Provinz hängt zusammen. Ein Stück
  Land ohne eigenen Keim (eine kleine Insel) gehört zur nächstgelegenen
  Provinz.
* **Flüsse:** Wasser fließt vom Feld zum tiefsten Weg Richtung Meer oder
  Kartenrand; eine Senke läuft über, statt einen See zu bilden. Je mehr
  Felder über ein Feld abfließen, desto größer der Fluss.
* **Orte** werden in zufälliger Folge genommen, wenn kein schon genommener
  näher als `distance` liegt (gemessen zwischen den Mitten der Felder).

## Tempo

Jeder Befehl rechnet über die ganze Karte im Modul; zum Programm geht ein
Feld erst am Schluss. Eine Insel von 120 × 70 mit Rauschen, Flüssen,
Provinzen und Städten sind ein gutes Dutzend Aufrufe. Das Beispiel malt
sie einmal in ein Bild und zeichnet danach je Bild nur dieses.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch:
`MAPGEN_GET: die Ebene 'wasser' gibt es nicht`,
`MAPGEN_NOISE: octaves muss zwischen 1 und 12 liegen, nicht 13`.
Eine freigegebene Karte meldet sich wie jedes Handle
(„das MAPGEN-Handle 0 wurde mit MAPGEN_FREE freigegeben“).

Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-mapgen.md](intern/entwurf-modul-mapgen.md).
