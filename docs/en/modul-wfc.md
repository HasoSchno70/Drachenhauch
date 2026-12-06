# Tile synthesis: the wfc module

Roads that meet, rivers with bridges, walls with corners, rooms with doors
-- maps made of tiles where every tile fits its neighbours. `wfc` ("Wave
Function Collapse") puts them together cell by cell, following rules the
program gives: tiles with **edges** or a small **sample** the module
learns from. `wfc` is a [module of its own](eigene-module.md) -- a library
that `IMPORT "wfc"` loads, not part of the runtime. It goes together with
[grid](modul-grid.md) and [mapgen](modul-mapgen.md): all three count
cells in the same order.

## Getting it

```bash
dhrt paket suche kachel
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-wfc/drachenhauch-modul-wfc.zip --als wfc
```

This puts the library for every system into `pakete/wfc/`. To build it
yourself: `cargo build --release` in
[`rust/module/wfc`](../../rust/module/wfc/README.md) and put the library
next to the program.

## Roads from edges

```basic
IMPORT "wfc"
DIM w AS WFC = WFC_NEW(30, 20, seed: 1)
DIM gras AS INTEGER = WFC_TILE(w, "gras", "g", "g", "g", "g", weight: 8)
DIM gerade AS INTEGER = WFC_TILE(w, "gerade", "s", "g", "s", "g", rotations: 2)
DIM kurve AS INTEGER = WFC_TILE(w, "kurve", "s", "s", "g", "g", rotations: 4)
DIM kreuz AS INTEGER = WFC_TILE(w, "kreuz", "s", "s", "s", "s", weight: 0.3)
WFC_BORDER(w, "g")
IF WFC_RUN(w) THEN
    DIM karte AS ARRAY OF INTEGER = WFC_GET(w)
    PRINT WFC_TILE_NAME$(w, karte[0]); " "; WFC_TILE_ROTATION(w, karte[0])
END IF
```

Every tile has four edges in the order **up, right, down, left**, every
edge is a text. Two tiles fit next to each other when the edges that touch
are equal: here `"s"` (road) to `"s"`, `"g"` (grass) to `"g"`. `WFC_GET`
returns the number of the tile per cell; what it looks like is up to the
program. A complete program with forest, houses, rivers and bridges that
lets you watch the map grow is
[`examples/kachelstadt`](../../examples/kachelstadt/LIESMICH.md) (German).

## Edges and rotations

* **Reading direction:** up and down are read left to right, left and
  right top to bottom. An edge of one character reads the same in every
  direction; so does `"gsg"` (grass, road, grass). An edge `"ab"` fits only
  an edge read the same way, `"ab"` -- that way tiles can be built that
  fit together in one direction only.
* **Rotations:** `rotations` 2 or 4 also adds the tile turned by 90°,
  180°, 270° clockwise, as numbers of their own right after the first.
  `WFC_TILE` returns the first number, `WFC_TILE_ROTATION` tells for every
  number how often it is turned. When turning, the left edge becomes the
  top one (read reversed), the top one the right, the right one the bottom
  (reversed), the bottom one the left. A straight piece needs 2
  rotations, a bend 4; turning a symmetric tile four times gives four
  equal ones.
* **Weight:** `weight` makes a tile more frequent (per rotation). Plenty
  of grass and few crossings give a calm map.
* **Allowing explicitly:** `WFC_ALLOW(w, a, b, "right")` lets tile `b`
  lie right of `a` even if the edges differ (the opposite direction is
  included). Edges and allowed pairs apply together.
* **Border:** `WFC_BORDER(w, "g")` demands the edge `"g"` at the map
  border -- no road runs out of the map.

## Learning from a sample

```basic
DIM r AS WFC = WFC_NEW(60, 40, seed: 2)
DIM vorlage AS ARRAY OF INTEGER = [1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 1, 0, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1]
PRINT WFC_SAMPLE(r, vorlage, 6, 6, n: 3, periodic_input: FALSE); " Ausschnitte"
IF WFC_RUN(r, 30) THEN PRINT WFC_GET(r)
```

`WFC_SAMPLE` takes a small map of numbers (index order, from 0) and learns
every pattern of `n` × `n` cells, with rotations and reflections
(`symmetry` 1, 2, 4 or 8 variants) and how often it occurs. The output is
made only of such patterns, overlapping -- it looks like the sample but is
new and as large as the map. Here `WFC_GET` returns the **numbers of the
sample**, not tile numbers. `periodic_input` says whether the sample
continues at its edge (a pattern) or ends there (rooms with a wall all
round). `n` = 2 learns only neighbours, 3 already corners and corridors;
larger is more exact but needs a larger sample and computes longer.

Tiles and sample cannot be mixed in one map.

## Fixed cells, ring, step by step

* **Fixed cells:** `WFC_SET(w, col, row, value)` fixes a cell (a crossing
  in the middle, water at the shore), `WFC_SET_ALL(w, values)` all of them,
  `-1` = free. In the sample model `value` is a number of the sample. The
  neighbours adapt to the fixed cell. Fixed cells that contradict each
  other make `WFC_RUN` return FALSE right away.
* **Ring:** `WFC_NEW(..., periodic: TRUE)` -- the right column fits the
  left one, the bottom row the top one. For textures and world maps that
  should tile.
* **Step by step:** `WFC_STEP(w, count)` does `count` steps (each step
  decides one cell and adapts the neighbours) and returns 0 (still
  running), 1 (done) or -1 (contradiction). In between `WFC_GET` has -1 for
  open cells, `WFC_OPTIONS` per cell the number of tiles still possible
  there. `WFC_RESET` starts over (with the fixed cells).

## Commands

| Command | What it does |
|---|---|
| `WFC_NEW(width, height, seed = 0, periodic = FALSE)` | a map (up to 4096 per side, up to 1 million cells in all) |
| `WFC_FREE(wfc)` | frees the map |
| `WFC_WIDTH(wfc)` / `WFC_HEIGHT(wfc)` | columns and rows |
| `WFC_SET_SEED(wfc, seed)` | new seed, starts over |
| `WFC_TILE(wfc, name, up, right, down, left, weight = 1.0, rotations = 1)` | a tile with edges; `rotations` 1, 2 or 4; returns the first number |
| `WFC_ALLOW(wfc, a, b, direction)` | allows tile `b` in `direction` (`right`, `down`, `left`, `up`) next to `a` |
| `WFC_BORDER(wfc, edge)` | the edge that must lie at the map border (`""` = none) |
| `WFC_TILE_COUNT(wfc)` | number of tiles (with rotations) or of learned patterns |
| `WFC_TILE_NAME$(wfc, tile)` | the name of a tile |
| `WFC_TILE_ROTATION(wfc, tile)` | how often the tile is turned, 0..3 (quarters clockwise) |
| `WFC_SAMPLE(wfc, values, width, height, n = 3, symmetry = 8, periodic_input = TRUE)` | learns from a sample; returns the number of patterns |
| `WFC_SET(wfc, col, row, value)` | fixes a cell, -1 = free |
| `WFC_SET_ALL(wfc, values)` | fixes all cells, -1 = free |
| `WFC_RESET(wfc)` | starts over, with the fixed cells |
| `WFC_RUN(wfc, tries = 10)` | computes to the end, after a contradiction again; TRUE = success |
| `WFC_STEP(wfc, count = 1)` | `count` steps; 0 still running, 1 done, -1 contradiction |
| `WFC_GET(wfc)` | the result in index order `row * width + col`, -1 = still open |
| `WFC_OPTIONS(wfc)` | per cell, how many tiles are still possible there |

## What the method does

At first every tile is possible in every cell. Then again and again the
cell with the **fewest** possibilities is taken (on a tie a random one)
and a tile is drawn there by its weight. Afterwards every tile that no
longer fits drops out of the neighbouring cells, and out of their
neighbours, until nothing changes. If a cell is left without a tile, that
is a **contradiction**: `WFC_RUN` begins a new attempt, up to `tries`
times. With sensible rules almost every attempt succeeds; if not, more
filler tiles (grass fits all grass) or more `tries` help.

**Same seed, same map** on every system -- a map can be stored as a
number. `WFC_RESET` and a new attempt after a contradiction continue the
randomness; only `WFC_SET_SEED` resets it.

## Speed and limits

Cells times tiles must not exceed 4 million (the module keeps a counter
per cell, tile and direction): 100 × 100 cells with 400 tiles, 200 × 200
with 100. A town of 30 × 20 with 25 tiles is computed in a moment.

Only squares with four neighbours; the module cannot do hex cells. It
draws no images -- it returns numbers, the program paints.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`:
`WFC_RUN: there are no rules yet -- first WFC_TILE or WFC_SAMPLE`,
`WFC_TILE: rotations must be 1, 2 or 4, not 3`.
A freed map reports like every handle
("the WFC handle 0 was released with WFC_FREE").

The design with its decisions is in
[intern/entwurf-modul-wfc.md](../intern/entwurf-modul-wfc.md) (German).
