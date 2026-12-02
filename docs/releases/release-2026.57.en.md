# Drachenhauch 2026.57

*The notes for this version. It is the version **of the game modules**:
what the interface of 2026.56 made possible is here now -- five modules
of their own for games (game boards, maps, tile synthesis, dialogues,
behavior trees), GTK 3 and GTK 4 as modules, and music engraving. The
runtime itself has hardly changed; what is new, `dhrt paket hole` fetches
from this release. The designs are in `docs/intern/entwurf-modul-*.md`.*

## What changes for existing programs

* **An event of a module wakes `WINDOW_WAIT_EVENTS`:** when a module of
  your own reports an event from its thread (`MODULE_EVENT_NEXT`), a
  waiting `FLIP` now returns at once instead of waiting until the
  deadline. It does not count as input: afterwards `FLIP` waits again
  right away, without the short time without waiting that follows an
  input.
* **`dhrt --export` takes the supplements of a module along:** if the
  `paket.json` of a module lists folders or files under `"beilagen"` (the
  GTK runtime for `gtk` and `gtk4`), the export puts them next to the exe.
  A missing supplement is a hint, a path with `..` or an absolute path a
  warning.

## New in this version

All modules of this version are [modules of your own](../en/eigene-module.md):
libraries that `IMPORT` loads. Except for `score`, each one is attached
to this release as a ZIP and is also in the
[package directory](https://hasoschno70.github.io/Drachenhauch/en/paketverzeichnis.html):
`dhrt paket suche spiel` finds the five game modules, `dhrt paket suche gtk`
the two GTK modules, `dhrt paket hole` puts them into `pakete/`.

**Game boards: grid** ([manual](../en/modul-grid.md)) -- hex (pointy and
flat), squares with 4 or 8 neighbours and triangles in one handle:
coordinates, pixels, corners for `POLYGON`, neighbours, distance, line,
ring, path finding with costs (`GRID_PATH`), movement range and field of
view. 37 commands, example `examples/hexkarte`.

**Generating maps: mapgen** ([manual](../en/modul-mapgen.md)) -- noise,
islands and mainland, caves, areas, regions, rivers and places as layers
in the handle, in the same order as grid. Same seed, same map on every
system. 23 commands, example `examples/inselkarte`.

**Tile synthesis: wfc** ([manual](../en/modul-wfc.md)) -- maps from tiles
that fit their neighbours (wave function collapse): by edges with
rotations or learned from a small sample, with fixed cells, border, ring
and step by step. 19 commands, example `examples/kachelstadt`.

**Dialogues: story** ([manual](../en/modul-story.md)) -- conversations
from a text file after the model of Yarn and ink: nodes, lines with
speaker and tags, answers with conditions, strict variables, own commands
as events, saved state as text. 26 commands, example `examples/taverne`.

**Behavior trees: behavior** ([manual](../en/modul-behavior.md)) -- rules
for guards, traders and animals from a text file: `sequence`, `select`,
`random`, decorators such as `cooldown` and `timeout`, guards (`check`)
and preconditions (`require`). The program ticks the tree and carries out
the actions; `BEHAVIOR_NODE_STATUS` shows which branch is winning. 25
commands, example `examples/wache`.

**GTK 3 and GTK 4: gtk and gtk4** ([manual](../en/eigene-module.md)) --
user interfaces with the widgets of the system, without FFI: windows,
boxes, grids, tabs, all common widgets, menus with shortcuts, properties,
CSS, interfaces from Glade/Cambalache, dialogs of the system. Two loops
(`GTK_MAIN` with a callback, `GTK_ITERATE` as events next to `SCREEN`).
GTK is loaded only at run time and is not part of the module; next to
`WINDOW_WAIT_EVENTS` a thread of its own wakes the program as soon as GTK
has something to do. 61 and 67 commands, examples 223 to 226.

**Music engraving: score** ([manual](../en/eigene-module.md)) -- from
pitches and durations a score after the rules of music engraving: chords,
up to four voices on up to four staves, tuplets, articulation, slurs,
changes of time and key, repeats, reading and writing MusicXML, commands
for editors (`SCORE_NOTE_AT`). 35 commands, example `examples/notensatz`.
No ZIP in the release yet: build it yourself with `cargo build --release`
in `rust/module/score`.

**For module authors**

* `"beilagen"` in the `paket.json` (see above).
* `Melder::wecken()` (in C `melden` with an empty kind) wakes the waiting
  of `FLIP` without leaving an event.
* `dhrt pruef` knows the commands of the modules under `rust/module/`.

**Books.** The English edition of *Little Wonders* now prints its
programs with English names (`buecher/wunder/code_en/`).

## Under the hood

**Numbers.** 2947 commands of the runtime (unchanged) in 57 modules, plus
nine modules of their own with 300 commands; 241 examples at the top
level of `examples/` (237), **6628 cases in 554 test collections** (6582
in 546) and 984 Rust test functions (846), most of the new ones in the
modules.

* A build with `http` but without `net` compiles again.
* The module probe of the CI now builds only the modules a PR touches --
  GitHub often found no runner for the many macOS jobs.
* Design `docs/intern/entwurf-schlanke-runtime.md`: measured what a
  runtime made of a core and loaded modules would cost (design only).

## What remains open

* The GTK runtime for Windows is not in any package (licence question);
  whoever uses `gtk` or `gtk4` installs GTK themselves (for instance from
  gvsbuild) or puts it next to the module as a supplement.
* `score` has no ZIP in the release yet.
* The modules are built and tested under Windows; the CI builds them on
  Linux and macOS, with windows they are not tested there.
* The macOS package is not notarized, the Windows installer not signed
  (SmartScreen warns when downloading).
