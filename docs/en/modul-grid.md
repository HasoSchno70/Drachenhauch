# Game boards: the grid module

Hex cells, squares and triangles for strategy and board games: convert
coordinates, draw cells, find the cell under the mouse, neighbours,
distance, line, ring and range, plus a map with a cost per cell, path
finding (A*), movement range and field of view. `grid` is a
[module of its own](eigene-module.md) -- a library that `IMPORT "grid"`
loads, not part of the runtime.

## Getting it

```bash
dhrt paket suche hex
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-grid/drachenhauch-modul-grid.zip --als grid
```

This puts the library for every system into `pakete/grid/`. To build it
yourself: `cargo build --release` in
[`rust/module/spielfeld`](../../rust/module/spielfeld/README.md) and put the
library next to the program.

## A first program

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

A larger example is [`examples/hexkarte`](../../examples/hexkarte/LIESMICH.md)
(German): terrain, a click picks the goal, movement range and field of view.

## Grids and coordinates

A `GRID` carries the kind, the position on screen and, with a width and a
height, the map. Every command takes the coordinates of the kind as `q, r`:

| Kind (`kind`) | Coordinates | Neighbours |
|---|---|---|
| `hex` / `hex-pointy` | axial `(q, r)`, point on top; cube `s = -q - r` | 6 |
| `hex-flat` | axial `(q, r)`, edge on top | 6 |
| `square` | `(x, y)` | 4 |
| `square8` | `(x, y)`, with diagonals | 8 |
| `triangle` | `(x, y)`: column in the row, point on top when `x + y` is even | 3 |

Hex cells compute in **axial** coordinates -- distance, line and ring are
simple formulas there. A map made of rows has **offset** coordinates
(column, row) instead: `GRID_TO_OFFSET` and `GRID_FROM_OFFSET` convert, and
the offset `"odd"` or `"even"` given when creating the grid picks whether the
odd or the even rows (with `hex-flat`: columns) are shifted.

**The map** is a rectangle of `width` columns and `height` rows in offset
coordinates. `GRID_INDEX` gives the position of a cell
(`row * width + col`); `GRID_CELLS` returns the cells in this order and
`GRID_SET_ALL` takes the values in it. Without a width and a height the grid
is the unbounded plane, for geometry only.

**Lists of cells are pairs:** an `ARRAY OF INTEGER` `[q0, r0, q1, r1, ...]`,
read with `FOR i = 0 TO LEN(a) - 1 STEP 2`. Corners and centres for drawing
come the same way (`[x0, y0, ...]`) -- the form `POLYGON` takes.

**Directions** count from 0 = right `(+1, 0)` counter-clockwise (y pointing
down); rings run in the same order.

## Commands

| Command | What it does |
|---|---|
| `GRID_NEW(kind, width = 0, height = 0, offset = "odd")` | a grid; with `width` and `height` a map (up to 10000 per side, up to 4 million cells in all) |
| `GRID_FREE(grid)` | frees the grid |
| `GRID_SET_LAYOUT(grid, size, x = 0.0, y = 0.0)` | position on screen: `size` is centre to corner for hex, else the edge length; `(x, y)` is the centre of cell `(0, 0)`. Default 32 and `(0, 0)` |
| `GRID_WIDTH(grid)` / `GRID_HEIGHT(grid)` | columns and rows of the map, 0 without a map |
| `GRID_INSIDE(grid, q, r)` | is the cell on the map? |
| `GRID_INDEX(grid, q, r)` | position of the cell, -1 outside |
| `GRID_CELLS(grid)` | all cells of the map as pairs in index order |
| `GRID_TO_OFFSET(grid, q, r)` | `[col, row]` |
| `GRID_FROM_OFFSET(grid, col, row)` | `[q, r]` |
| `GRID_TO_CUBE(grid, q, r)` | hex only: `[q, r, s]` |
| `GRID_FROM_CUBE(grid, q, r, s)` | hex only: `[q, r]`; the sum must be 0 |
| `GRID_TO_PIXEL(grid, q, r)` | the centre of the cell as `ARRAY OF FLOAT [x, y]` |
| `GRID_FROM_PIXEL(grid, x, y)` | the cell under the point as `[q, r]` -- for the mouse |
| `GRID_CORNERS(grid, q, r, scale = 1.0)` | the corners for `POLYGON`, clockwise; `scale` < 1 moves them towards the centre |
| `GRID_CENTERS(grid, cells)` | the centres of a list of cells, rounded -- to draw a path |
| `GRID_DIRECTION_COUNT(grid)` | 6, 4, 8 or 3 |
| `GRID_NEIGHBOR(grid, q, r, direction)` | the neighbour in one direction, also outside the map |
| `GRID_NEIGHBORS(grid, q, r)` | the neighbours on the map |
| `GRID_DISTANCE(grid, q1, r1, q2, r2)` | distance in steps |
| `GRID_LINE(grid, q1, r1, q2, r2)` | the cells on the line, start and end included |
| `GRID_RING(grid, q, r, radius)` | the cells at distance `radius` |
| `GRID_RANGE(grid, q, r, radius)` | the cells up to `radius`, from the inside out |
| `GRID_SET_COST(grid, q, r, cost)` / `GRID_GET_COST(grid, q, r)` | what it costs to enter the cell (default 1, never negative) |
| `GRID_SET_BLOCKED(grid, q, r, blocked = TRUE)` / `GRID_GET_BLOCKED(grid, q, r)` | blocked for paths; everything outside counts as blocked |
| `GRID_SET_OPAQUE(grid, q, r, opaque = TRUE)` / `GRID_GET_OPAQUE(grid, q, r)` | blocks sight; everything outside counts as opaque |
| `GRID_SET_ALL(grid, what, values)` | `"cost"`, `"blocked"` or `"opaque"` for the whole map, one value per cell in index order |
| `GRID_GET_ALL(grid, what)` | the same back: costs as `ARRAY OF FLOAT`, else `ARRAY OF BOOLEAN` |
| `GRID_CLEAR(grid)` | resets the map to cost 1, free, transparent |
| `GRID_SET_DIAGONAL_COST(grid, factor)` | `square8`: a diagonal step costs `factor` times as much (default 1) |
| `GRID_PATH(grid, q1, r1, q2, r2)` | the cheapest path as pairs, start and goal included; empty if there is none |
| `GRID_PATH_COST(grid, path)` | what a path costs: every cell entered after the first |
| `GRID_REACHABLE(grid, q, r, budget)` | the cells reachable with `budget`, cheapest first |
| `GRID_FOV(grid, q, r, radius)` | the cells visible from `(q, r)` |

## Paths and sight

* **Costs** are for entering; the start cell does not count. Blocked is a
  separate property: a mountain can be expensive and opaque, water blocked
  and transparent, a wall both.
* **The start cell** may be blocked (the unit stands there), the goal may
  not -- the path is empty then.
* **`square8` does not cut corners:** a diagonal step needs both adjacent
  cells to be free.
* **Sight:** a cell is visible when no opaque cell lies on the line to it;
  the opaque cell itself is seen. When the line runs exactly between two
  cells, one free side is enough.
  `radius` counts steps like `GRID_DISTANCE`: with `square8` the sight is
  therefore a square. To make it round, keep only the cells whose centre
  is close enough (`GRID_TO_PIXEL`).
* `GRID_NEIGHBORS`, `GRID_RING`, `GRID_RANGE`, `GRID_PATH`,
  `GRID_REACHABLE` and `GRID_FOV` return cells on the map only;
  `GRID_LINE` and `GRID_NEIGHBOR` are geometry and return what the
  computation gives.
* The same call returns the same path: equal costs are decided by a fixed
  order.

## Speed

A command of a module costs about 120 ns plus its own work. That is why the
commands return whole lists: `GRID_RANGE` instead of a loop over
`GRID_DISTANCE`, `GRID_CENTERS` for a whole path, `GRID_SET_ALL` for the
whole map. Drawing a map of 16 × 11 cells frame by frame (`GRID_CORNERS` and
`POLYGON` per cell) is no effort.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`:
`GRID_SET_COST: the cell (9, 9) is not on the map`,
`GRID_NEW: unknown kind 'hexagon' -- expected hex, hex-pointy, hex-flat, square, square8 or triangle`.
A freed grid reports like every handle
("the GRID handle 0 was released with GRID_FREE").

The design with its decisions is in
[intern/entwurf-modul-spielfeld.md](../intern/entwurf-modul-spielfeld.md) (German).
