# glow -- 2D light and shadow for Drachenhauch / Licht und Schatten in 2D für Drachenhauch

A module of its own (native library), not part of the runtime: lamps,
flashlights and walls that cast soft shadows, a light map to lay over the
scene, and the brightness at any point for stealth games.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Lampen,
Taschenlampen und Wände, die weiche Schatten werfen, eine Lichtkarte, die
über die Szene kommt, und die Helligkeit an jedem Punkt für Schleichspiele.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-glow/drachenhauch-modul-glow.zip --als glow
```

```basic
IMPORT "glow"
DIM g AS GLOW = GLOW_NEW(RGB(30, 34, 60))            ' ambient / Grundlicht
GLOW_WALL_ADD_RECT(g, 300, 200, 40, 160)             ' a wall / eine Wand
DIM l AS INTEGER = GLOW_LIGHT_ADD(g, 200, 300, 250, RGB(255, 190, 110))
PRINT GLOW_LEVEL(g, 250, 300)                        ' lit / hell
PRINT GLOW_LEVEL(g, 400, 300)                        ' in the shadow / im Schatten
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `GLOW_NEW`, `GLOW_SET_AMBIENT`, `GLOW_SET_DEPTH`, `GLOW_FREE` | the world / die Welt |
| `GLOW_WALL_ADD`, `GLOW_WALL_ADD_RECT`, `GLOW_WALL_ADD_CIRCLE`, `GLOW_WALL_ADD_LINE`, `GLOW_WALL_ADD_TILES`, `GLOW_WALL_REMOVE`, `GLOW_WALL_SET_POS`, `GLOW_WALL_SET_ACTIVE`, `GLOW_WALL_ACTIVE`, `GLOW_WALL_COUNT` | walls / Wände |
| `GLOW_LIGHT_ADD`, `GLOW_LIGHT_REMOVE`, `GLOW_LIGHT_SET_POS`, `GLOW_LIGHT_SET_RADIUS`, `GLOW_LIGHT_SET_COLOR`, `GLOW_LIGHT_SET_INTENSITY`, `GLOW_LIGHT_SET_SIZE`, `GLOW_LIGHT_SET_CONE`, `GLOW_LIGHT_SET_ACTIVE`, `GLOW_LIGHT_ACTIVE`, `GLOW_LIGHT_COUNT` | lamps / Lampen |
| `GLOW_RENDER` | the light map / die Lichtkarte |
| `GLOW_LEVEL`, `GLOW_LEVELS`, `GLOW_COLOR`, `GLOW_LIGHT_REACHES`, `GLOW_LIGHT_POLYGON` | questions / Fragen |

Manual / Handbuch: [docs/modul-glow.md](../../../docs/modul-glow.md),
[docs/en/modul-glow.md](../../../docs/en/modul-glow.md). Example /
Beispiel: [examples/nachtmuseum](../../../examples/nachtmuseum/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-glow-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/licht.rs` (lamps, walls, the map), `src/geo.rs` (geometry) --
`cargo test`. No crates besides the module interface.
