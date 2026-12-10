# grid -- game boards for Drachenhauch / Spielfelder für Drachenhauch

A module of its own (native library), not part of the runtime: hex, square
and triangle grids with coordinates, pixels, neighbours, lines, rings, a map
with costs, path finding (A*), movement range and field of view.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Hex-, Quadrat- und
Dreiecksraster mit Koordinaten, Pixeln, Nachbarn, Linien, Ringen, einer
Karte mit Kosten, Wegsuche (A*), Reichweite und Sichtfeld.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-grid/drachenhauch-modul-grid.zip --als grid
```

```basic
IMPORT "grid"
DIM g AS GRID = GRID_NEW("hex", 12, 8)
GRID_SET_LAYOUT(g, 24, 40, 40)
GRID_SET_BLOCKED(g, 4, 2)
DIM weg AS ARRAY OF INTEGER = GRID_PATH(g, 0, 0, 7, 3)
DIM unter AS ARRAY OF INTEGER = GRID_FROM_PIXEL(g, MOUSE_X(), MOUSE_Y())
POLYGON(GRID_CORNERS(g, unter[0], unter[1]), RGB(250, 220, 80))
```

Kinds / Arten: `hex` (pointy, axial `q, r`), `hex-flat`, `square`,
`square8`, `triangle`. Lists of cells are pairs `[q0, r0, q1, r1, ...]` /
Felderlisten sind Paare.

| Command / Befehl | What it does / Was es tut |
|---|---|
| `GRID_NEW(kind, width = 0, height = 0, offset = "odd") AS GRID` | a grid, with width and height a map / ein Raster, mit Breite und Höhe eine Karte |
| `GRID_SET_LAYOUT(grid, size, x = 0.0, y = 0.0)` | size and centre of cell (0, 0) on screen / Größe und Mitte von Feld (0, 0) |
| `GRID_WIDTH`, `GRID_HEIGHT`, `GRID_INSIDE`, `GRID_INDEX`, `GRID_CELLS` | the map / die Karte |
| `GRID_TO_OFFSET`, `GRID_FROM_OFFSET`, `GRID_TO_CUBE`, `GRID_FROM_CUBE` | coordinates / Koordinaten |
| `GRID_TO_PIXEL`, `GRID_FROM_PIXEL`, `GRID_CORNERS`, `GRID_CENTERS` | screen / Schirm |
| `GRID_DIRECTION_COUNT`, `GRID_NEIGHBOR`, `GRID_NEIGHBORS`, `GRID_DISTANCE`, `GRID_LINE`, `GRID_RING`, `GRID_RANGE` | geometry / Geometrie |
| `GRID_SET_COST`, `GRID_SET_BLOCKED`, `GRID_SET_OPAQUE`, `GRID_GET_*`, `GRID_SET_ALL`, `GRID_GET_ALL`, `GRID_CLEAR`, `GRID_SET_DIAGONAL_COST` | cost, blocked, opaque / Kosten, gesperrt, sichtdicht |
| `GRID_PATH`, `GRID_PATH_COST`, `GRID_REACHABLE`, `GRID_FOV` | path, range, sight / Weg, Reichweite, Sicht |
| `GRID_FREE(grid)` | free the handle / das Handle freigeben |

Manual / Handbuch: [docs/modul-grid.md](../../../docs/modul-grid.md),
[docs/en/modul-grid.md](../../../docs/en/modul-grid.md). Example / Beispiel:
[examples/hexkarte](../../../examples/hexkarte/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-grid-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/raster.rs` (the mathematics, `cargo test`). No crates besides the
module interface.
