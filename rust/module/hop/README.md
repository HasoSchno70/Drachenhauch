# hop -- platform games for Drachenhauch / Jump-and-Run-Spiele für Drachenhauch

A module of its own (native library), not part of the runtime: slopes,
one-way floors, moving platforms, ladders, water, a hero with a forgiving
jump, enemies, doors, switches, crates to push and throw, ropes to swing on, platforms that come and go, air that runs short under water, power-ups, gates, gliding, cannons and pipes, a grappling hook, mounts, Ferris wheels and seesaws, rising water, a world map. Hero, enemies and levels are in a small text file, maps can come from Tiled. The
module moves everything and reports events, the program does the drawing --
`view.dh` does it for a start, and `editor.dh` paints levels.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Schrägen, Flächen
zum Durchspringen, fahrende Plattformen, Leitern, Wasser, eine Figur mit
verzeihendem Sprung, Gegner, Türen, Schalter, Kisten zum Schieben und Werfen, Seile zum Schwingen, Plattformen, die kommen und gehen, knappe Luft unter Wasser, Power-ups, Tore, Gleiten, Kanonen und Röhren, ein Enterhaken, Reittiere, Riesenräder und Wippen, steigendes Wasser, eine Weltkarte. Figur, Gegner und Level stehen in einer kleinen Textdatei,
Karten kommen auf Wunsch aus Tiled. Das Modul bewegt alles und meldet
Ereignisse, zeichnen tut das Programm, für den Anfang `view.dh`; Level malt `editor.dh`.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-hop/drachenhauch-modul-hop.zip --als hop
```

```
hero
  jump_height 56
level a
  map
    ......==.....
    .@.../##\..>.
    #############
```

```basic
IMPORT "hop"
DIM h AS HOP = HOP_LOAD("a.hop")
HOP_LEVEL_START(h, "a")
HOP_SET_INPUT(h, 1, 0, FALSE)
HOP_STEP(h, 0.5)
PRINT HOP_X(h); " "; HOP_STATE$(h)
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `HOP_LOAD(path) AS HOP`, `HOP_NEW(source, name = "hop") AS HOP`, `HOP_FREE` | read a file or a text / Datei oder Text lesen |
| `HOP_LEVEL_START`, `HOP_LEVEL_LOAD`, `HOP_LEVEL_NEW`, `HOP_LEVELS` … | levels from the file, from Tiled, from rows / Level aus Datei, Tiled, Zeichenreihen |
| `HOP_TILES`, `HOP_TILE$`, `HOP_TILE_GRIP`, `HOP_SET_TILE` | the tiles to draw and to change / Kacheln zeichnen und ändern |
| `HOP_SET_INPUT`, `HOP_STEP` | what the player holds, move on / was der Spieler hält, weiterrechnen |
| `HOP_X`, `HOP_Y`, `HOP_STATE$`, `HOP_FACING`, `HOP_PUSH`, `HOP_SET` … | the hero / die Figur |
| `HOP_SET_PLAYERS`, `HOP_PLAYERS`, `HOP_EVENT_PLAYER` | up to four players / bis zu vier Spieler |
| `HOP_HURT`, `HOP_HEALTH`, `HOP_RESPAWN`, `HOP_COUNT` | health, checkpoints, what was collected / Leben, Speicherpunkte, Gesammeltes |
| `HOP_NEXT$`, `HOP_EVENT_THING`, `HOP_EVENT_X`, `HOP_EVENT_Y` | what happened / was geschah |
| `HOP_THINGS`, `HOP_THING_KIND$`, `HOP_THING_X`, `HOP_THING_GET` … | items, enemies, doors, platforms / Gegenstände, Gegner, Türen, Plattformen |
| `HOP_THING_ADD`, `HOP_THING_SET`, `HOP_THING_SET_INPUT` … | add, change and steer them / hinzufügen, ändern, lenken |
| `HOP_ATTACK`, `HOP_SHOOT`, `HOP_THING_HURT`, `HOP_THING_PUSH` | fighting / kämpfen |
| `HOP_HOOK`, `HOP_DISMOUNT`, `HOP_LIFT`, `HOP_THROW` | grappling hook, mounts, carrying / Enterhaken, Reittiere, Tragen |
| `HOP_WORLD_START`, `HOP_WORLD_GO`, `HOP_WORLD_STEP`, `HOP_LEVEL_DONE` … | a world map between the levels / eine Weltkarte zwischen den Leveln |
| `HOP_SAVE$`, `HOP_RESTORE` | saved games / Spielstand |
| `HOP_CAMERA_SET`, `HOP_CAMERA_X`, `HOP_CAMERA_Y` | a calm camera / eine ruhige Kamera |
| `HOP_TIME`, `HOP_REPLAY$`, `HOP_GHOST_ADD` … | time and a ghost to race / Zeit und ein Geist als Gegner |

Manual / Handbuch: [docs/modul-hop.md](../../../docs/modul-hop.md),
[docs/en/modul-hop.md](../../../docs/en/modul-hop.md). Example /
Beispiel: [examples/laternenwald](../../../examples/laternenwald/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-hop-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/welt.rs` (tiles and platforms), `src/figur.rs` (the hero),
`src/leben.rs` (enemies, shots, doors, blocks, crates), `src/last.rs` (carrying and
throwing), `src/seil.rs` (ropes), `src/kraft.rs` (power-ups), `src/spiel.rs` (steps and
events), `src/stand.rs` (saved games), `src/kamera.rs`, `src/spur.rs` (ghosts),
`src/sprache.rs` and `src/tiled.rs`
(reading levels) -- `cargo test`. Only other crate: `serde_json`, for Tiled.
