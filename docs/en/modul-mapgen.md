# Generating maps: the mapgen module

Islands, continents, caves, regions, rivers and places for towns -- from
one number, the seed. `mapgen` computes on **layers**: named arrays of
numbers over the whole map that stay in the module until the program
fetches the result. `mapgen` is a [module of its own](eigene-module.md) --
a library that `IMPORT "mapgen"` loads, not part of the runtime. It goes
together with the [grid](modul-grid.md) module: both count cells in the
same order.

## Getting it

```bash
dhrt paket suche karte
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-mapgen/drachenhauch-modul-mapgen.zip --als mapgen
```

This puts the library for every system into `pakete/mapgen/`. To build it
yourself: `cargo build --release` in
[`rust/module/mapgen`](../../rust/module/mapgen/README.md) and put the
library next to the program.

## An island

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

Afterwards `gelaende` holds 0 (sea), 1 (beach), 2 (land) or 3 (mountains)
per cell; 45 % of the map is sea, however the noise turned out. A complete
program with moisture, forest and steppe is
[`examples/inselkarte`](../../examples/inselkarte/LIESMICH.md) (German).

## Layers, order, layout

* **Layers** are FLOAT arrays with a name (case does not matter). A
  command that writes a layer creates it; reading a layer that does not
  exist is an error. A layer reaches the program only through
  `MAPGEN_GET`, `MAPGEN_GET_INT` or `MAPGEN_CLASSIFY`.
* **Order:** values are in index order `row * width + col` -- the same
  order `GRID_SET_ALL` of the grid module takes. A generated map goes into
  a grid with one call. Places come as pairs `[col, row, ...]`.
* **Layout:** `layout` is `"square"` (4 neighbours), `"square8"` (8),
  `"hex"` (point on top, odd rows shifted by half a cell) or `"hex-flat"`
  (shifted columns); `offset` `"even"` shifts the even ones. The layout
  decides where a cell lies (islands on a hex map would be distorted
  otherwise) and which cells are neighbours. With `"square8"`
  `MAPGEN_LABEL` counts a diagonal neighbour only if the two cells beside
  it belong as well -- like the paths in grid, which do not cut corners.
  Otherwise areas would touch at a corner that cannot be entered there.
* **Seed:** the same commands with the same seed give the same map on
  every system. Every layer has its own randomness: `"hoehe"` and
  `"feuchte"` differ, the same layer generated twice does not.

## Commands

| Command | What it does |
|---|---|
| `MAPGEN_NEW(width, height, seed = 0, layout = "square", offset = "odd")` | a map (up to 4096 per side, up to 4 million cells in all) |
| `MAPGEN_FREE(map)` | frees the map |
| `MAPGEN_WIDTH(map)` / `MAPGEN_HEIGHT(map)` | columns and rows |
| `MAPGEN_SET_SEED(map, seed)` | new seed for the following commands |
| `MAPGEN_NOISE(map, layer, scale = 16.0, octaves = 4, kind = "fbm")` | noise 0..1: `scale` is the size of the shapes in cells, every further octave half as strong and twice as fine; `kind` `fbm` (hills), `ridged` (ridges) or `billow` (domes) |
| `MAPGEN_RANDOM(map, layer)` | white noise 0..1, every cell on its own |
| `MAPGEN_FILL(map, layer, value)` | all cells to one value |
| `MAPGEN_APPLY(map, layer, op, value = 0.0)` | per cell: `add`, `mul`, `min`, `max`, `invert` (1 - v), `step` (1 where v >= value, else 0), `abs` |
| `MAPGEN_COMBINE(map, target, source, op = "add", weight = 1.0)` | combines `source` into `target`: `add`, `sub` (times `weight`), `mul`, `min`, `max`, `lerp` (by `weight` towards `source`) |
| `MAPGEN_FALLOFF(map, layer, strength = 1.0, shape = "radial")` | lowers towards the edge: `radial` gives an island, `square` a mainland with coast all round; inside the noise stays almost untouched |
| `MAPGEN_NORMALIZE(map, layer)` | stretches to 0..1 |
| `MAPGEN_SMOOTH(map, layer, passes = 1)` | averages every cell with its neighbours |
| `MAPGEN_QUANTILE(map, layer, fraction)` | the value below which `fraction` of the cells lie -- the sea level from it |
| `MAPGEN_GET(map, layer)` | the layer as `ARRAY OF FLOAT` |
| `MAPGEN_GET_INT(map, layer)` | rounded as `ARRAY OF INTEGER` (regions, areas) |
| `MAPGEN_SET(map, layer, values)` | a layer from an array of the program |
| `MAPGEN_CLASSIFY(map, layer, thresholds)` | per cell, how many of the ascending thresholds the value reaches |
| `MAPGEN_CAVES(map, layer, fill = 0.45, steps = 4)` | caves by cellular automaton: 1 = rock, 0 = free; the edge is always rock |
| `MAPGEN_LABEL(map, target, source, min = 0.5)` | numbers connected areas with value >= `min`, the largest 0, else -1; returns their number |
| `MAPGEN_REGIONS(map, target, count, mask = "", min = 0.5)` | `count` regions (0 to `count` - 1) of about equal size, only where the mask is >= `min` (else -1); returns their number |
| `MAPGEN_RIVERS(map, target, height, sea = 0.35, min_flow = 30.0)` | rivers: per land cell, how many cells drain through it, where that is at least `min_flow`, else 0 |
| `MAPGEN_POINTS(map, count, distance, mask = "", min = 0.5)` | up to `count` places at least `distance` apart as pairs `[col, row, ...]` |

## What the methods do

* **Noise** is Perlin gradient noise, several octaves on top of each
  other. It is smooth: neighbours have similar values, a large `scale`
  gives large shapes.
* **Caves:** first every cell is rock with probability `fill`, then it is
  smoothed `steps` times -- on squares a cell becomes rock with 5 of 8
  rock neighbours and stays rock with 4, on hex cells with 4 and 3 of 6.
* **Regions** grow from widely spread seeds at the same time across the
  neighbours, the nearest wins. Every region is connected. A piece of land
  without a seed of its own (a small island) belongs to the nearest
  region.
* **Rivers:** water flows from a cell along the lowest way towards the sea
  or the edge of the map; a depression overflows instead of forming a lake.
  The more cells drain through a cell, the larger the river.
* **Places** are taken in random order when no place already taken lies
  closer than `distance` (measured between cell centres).

## Speed

Every command works over the whole map inside the module; an array goes to
the program only at the end. An island of 120 × 70 with noise, rivers,
regions and towns is a dozen or so calls. The example paints it once into
an image and afterwards draws only that image per frame.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`:
`MAPGEN_GET: there is no layer 'wasser'`,
`MAPGEN_NOISE: octaves must be between 1 and 12, not 13`.
A freed map reports like every handle
("the MAPGEN handle 0 was released with MAPGEN_FREE").

The design with its decisions is in
[intern/entwurf-modul-mapgen.md](../intern/entwurf-modul-mapgen.md) (German).
