# nav -- navigation meshes for Drachenhauch / Navigationsnetze für Drachenhauch

A module of its own (native library), not part of the runtime: free
movement in a 2D world with walls, tables and doors -- a navmesh built from
the obstacles, the shortest path around corners, line of sight, and many
agents that avoid each other (ORCA).
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: freie Bewegung in
einer 2D-Welt mit Wänden, Tischen und Türen -- ein Navigationsnetz aus den
Hindernissen, der kürzeste Weg um Ecken, Sichtlinien und viele Figuren,
die einander ausweichen (ORCA).

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-nav/drachenhauch-modul-nav.zip --als nav
```

```basic
IMPORT "nav"
DIM n AS NAV = NAV_NEW(10)                 ' radius of the agents / Radius der Figuren
NAV_SET_RECT(n, 0, 0, 800, 600)
NAV_ADD_RECT(n, 380, 0, 40, 400)           ' a wall / eine Wand
NAV_ADD_CIRCLE(n, 200, 300, 30)            ' a table / ein Tisch
DIM weg AS ARRAY OF FLOAT = NAV_PATH(n, 50, 50, 750, 50)

DIM gast AS INTEGER = NAV_AGENT_ADD(n, 50, 300, 10, 120)
NAV_AGENT_SET_TARGET(n, gast, 750, 300)
WHILE NOT QUITREQUESTED()
    NAV_UPDATE(n, DELTA())
    CIRCLE(NAV_AGENT_X(n, gast), NAV_AGENT_Y(n, gast), 10, RGB(90, 140, 210))
    FLIP()
WEND
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `NAV_NEW(radius = 0.0) AS NAV`, `NAV_SET_BOUNDS`, `NAV_SET_RECT`, `NAV_FREE` | the world / die Welt |
| `NAV_ADD_OBSTACLE`, `NAV_ADD_RECT`, `NAV_ADD_CIRCLE`, `NAV_REMOVE_OBSTACLE`, `NAV_SET_OBSTACLE_ACTIVE`, `NAV_OBSTACLE_ACTIVE` | obstacles / Hindernisse |
| `NAV_BUILD`, `NAV_TRIANGLES`, `NAV_TRIANGLE_COUNT` | the mesh / das Netz |
| `NAV_PATH`, `NAV_PATH_TO_NEAREST`, `NAV_PATH_LENGTH` | paths / Wege |
| `NAV_IS_WALKABLE`, `NAV_NEAREST`, `NAV_RANDOM_POINT`, `NAV_RAYCAST`, `NAV_LINE_OF_SIGHT`, `NAV_SET_SEED` | questions / Fragen |
| `NAV_AGENT_ADD`, `NAV_AGENT_REMOVE`, `NAV_AGENT_COUNT`, `NAV_AGENT_IDS`, `NAV_UPDATE` | agents / Figuren |
| `NAV_AGENT_SET_TARGET`, `NAV_AGENT_STOP`, `NAV_AGENT_WANDER`, `NAV_AGENT_FLEE`, `NAV_AGENT_FOLLOW`, `NAV_AGENT_SET_MODE`, `NAV_AGENT_SET_SPEED`, `NAV_AGENT_SET_POS` | what an agent does / was eine Figur tut |
| `NAV_AGENT_X`, `NAV_AGENT_Y`, `NAV_AGENT_ANGLE`, `NAV_AGENT_VELOCITY`, `NAV_AGENT_STATE$`, `NAV_AGENT_PATH`, `NAV_AGENT_POSITIONS` | where it is / wo sie ist |

Manual / Handbuch: [docs/modul-nav.md](../../../docs/modul-nav.md),
[docs/en/modul-nav.md](../../../docs/en/modul-nav.md). Example /
Beispiel: [examples/gaststube](../../../examples/gaststube/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-nav-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/geo.rs` (geometry), `src/netz.rs` (the mesh, line of sight),
`src/weg.rs` (A* and funnel), `src/figuren.rs` (agents, ORCA) --
`cargo test`. Crates: the module interface and
[spade](https://crates.io/crates/spade) (constrained Delaunay
triangulation).
