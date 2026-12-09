# wfc -- tile synthesis for Drachenhauch / Kachelsynthese für Drachenhauch

A module of its own (native library), not part of the runtime: maps from
tiles that fit their neighbours (wave function collapse) -- by edges or
learned from a small sample, square cells in the index order of grid and
mapgen.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Karten aus
Kacheln, die zu ihren Nachbarn passen (Wave Function Collapse) -- nach
Kanten oder gelernt aus einem kleinen Beispiel, Quadrate in der Indexfolge
von grid und mapgen.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-wfc/drachenhauch-modul-wfc.zip --als wfc
```

```basic
IMPORT "wfc"
DIM w AS WFC = WFC_NEW(30, 20, seed: 1)
WFC_TILE(w, "gras", "g", "g", "g", "g", weight: 8)
WFC_TILE(w, "gerade", "s", "g", "s", "g", rotations: 2)
WFC_TILE(w, "kurve", "s", "s", "g", "g", rotations: 4)
IF WFC_RUN(w) THEN PRINT WFC_GET(w)
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `WFC_NEW(width, height, seed = 0, periodic = FALSE) AS WFC` | a map / eine Karte |
| `WFC_TILE`, `WFC_ALLOW`, `WFC_BORDER` | tiles with edges / Kacheln mit Kanten |
| `WFC_SAMPLE` | learn from a sample / aus einem Beispiel lernen |
| `WFC_SET`, `WFC_SET_ALL` | fixed cells / Vorgaben |
| `WFC_RUN`, `WFC_STEP`, `WFC_RESET` | compute / rechnen |
| `WFC_GET`, `WFC_OPTIONS`, `WFC_TILE_COUNT`, `WFC_TILE_NAME$`, `WFC_TILE_ROTATION` | read results / Ergebnisse lesen |
| `WFC_WIDTH`, `WFC_HEIGHT`, `WFC_SET_SEED`, `WFC_FREE` | the handle / das Handle |

Manual / Handbuch: [docs/modul-wfc.md](../../../docs/modul-wfc.md),
[docs/en/modul-wfc.md](../../../docs/en/modul-wfc.md). Example /
Beispiel: [examples/kachelstadt](../../../examples/kachelstadt/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-wfc-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/synth.rs` (the method, `cargo test`). No crates besides the module
interface. The same seed gives the same map on every system.
