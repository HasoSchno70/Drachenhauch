# behavior -- behavior trees for Drachenhauch / Verhaltensbäume für Drachenhauch

A module of its own (native library), not part of the runtime: sequences,
selectors, decorators, conditions and actions from a small text file,
computed tick by tick. The program carries out the actions.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Folgen,
Auswahlen, Dekoratoren, Bedingungen und Aktionen aus einer kleinen
Textdatei, Tick für Tick gerechnet. Die Aktionen führt das Programm aus.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-behavior/drachenhauch-modul-behavior.zip --als behavior
```

```
declare sieht = false
declare punkt = 0

tree wache
    select
        sequence
            check sieht
            do verfolgen
        sequence
            do gehe_zu {punkt}
            wait 1.5
            set punkt = (punkt + 1) % 4
```

```basic
IMPORT "behavior"
DIM w AS BEHAVIOR = BEHAVIOR_LOAD("wache.behavior")
DO
    BEHAVIOR_SET(w, "sieht", sieht)
    BEHAVIOR_TICK(w, DELTA())
    SELECT CASE BEHAVIOR_ACTION$(w)
    CASE "verfolgen"
        ' ...
    CASE "gehe_zu"
        IF angekommen THEN BEHAVIOR_SUCCEED(w)
    END SELECT
LOOP
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `BEHAVIOR_LOAD(path, tree = "") AS BEHAVIOR`, `BEHAVIOR_NEW(source, tree = "", name = "behavior") AS BEHAVIOR`, `BEHAVIOR_COPY` | an agent / eine Figur |
| `BEHAVIOR_TICK(behavior, dt)`, `BEHAVIOR_STATUS$`, `BEHAVIOR_RESET`, `BEHAVIOR_TREES`, `BEHAVIOR_TREE$` | ticks and trees / Ticks und Bäume |
| `BEHAVIOR_ACTION$`, `BEHAVIOR_ACTION_ARGS`, `BEHAVIOR_ACTION_STARTED`, `BEHAVIOR_ACTION_TIME`, `BEHAVIOR_ABORTED$`, `BEHAVIOR_SUCCEED`, `BEHAVIOR_FAIL` | the running action / die laufende Aktion |
| `BEHAVIOR_SET`, `BEHAVIOR_GET`, `BEHAVIOR_HAS`, `BEHAVIOR_VARIABLES` | variables / Variablen |
| `BEHAVIOR_NODES`, `BEHAVIOR_NODE_DEPTHS`, `BEHAVIOR_NODE_STATUS`, `BEHAVIOR_LINE`, `BEHAVIOR_SET_SEED`, `BEHAVIOR_FREE` | showing the tree, seed, the handle / Baum anzeigen, Keim, das Handle |

Manual / Handbuch: [docs/modul-behavior.md](../../../docs/modul-behavior.md),
[docs/en/modul-behavior.md](../../../docs/en/modul-behavior.md). Example /
Beispiel: [examples/wache](../../../examples/wache/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-behavior-<n>`) for
Windows, Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the
commands), `src/sprache.rs` (reading the trees), `src/ausdruck.rs`
(expressions), `src/lauf.rs` (ticks) -- `cargo test`. No crates besides
the module interface.
