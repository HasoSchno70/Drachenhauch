# Drachenhauch 2026.60

*The notes for this version. Modules of their own are now published
without a version: each has a fixed address, and a new state no longer
needs a new runtime. Modules may call built-in commands and return values
of every kind. The music engraving gets a full score editor, and the
platform-game module hop grows to 34 stages.*

## What changes for existing programs

* **Audio: a repetition stays where it was.** `AUDIO_PLAY(ch, 3)` with
  `AUDIO_SET_PAN` (or `AUDIO_PAN`, `_PAN_POS`, `_PAN_SLIDE`) used to sound
  in its place only the first time, every repetition back in the middle;
  now it keeps its place, as `AUDIO_AUTOPAN` already did. New as well,
  `AUDIO_GET_PAN(ch)`: where the most recently started sound stands
  (-1 .. 1), even in the middle of a sweep or a swing.
* **Images: smooth scaling without mipmaps.** `IMAGE_SET_SMOOTH(image, on)`
  and `IMAGE_GET_SMOOTH(image)`; until now this only worked through
  `IMAGE_MIPMAPS`. Fixed along the way: when the canvas (`IMAGE_FILL_RECT`
  and friends) or a module of its own wrote into an image without alpha,
  the image lost its mipmaps and smoothing.
* **Modules of their own: interface 4.** Modules for interfaces 1 to 3 keep
  loading. Whoever builds a module with the new `drachenhauch_modul` crate:
  `Wert` has gained the variant `Verweis` -- a `match` over all variants
  needs an arm `_ =>`.
* **Modules are published without a version.** The modules from
  `rust/module/` now live at a fixed address
  (`.../releases/download/modul-<name>/drachenhauch-modul-<name>.zip`).
  The directory, the manual and the examples point there; the old addresses
  at the versions stay as long as the version exists. A module fetched
  again with `dhrt paket` is therefore always the newest state.
* **`dhrt test` does not see your own library.** A module or package in
  `~/.drachenhauch/bibliothek` tipped over cases that check for a missing
  module. A case with its own user folder still sees its library.
* **Module `score`:** a `||` at the end of a piece is now a double bar;
  until now the final bar always stood there. Whoever sets pages
  (`page_height`) gets the lines of full pages further apart, and where
  repeat brackets make way for slurs and chord symbols, the piece moves a
  few pixels down. Rests of odd length stand on the beats. This applies
  with the module from `modul-score-1` on.

## New in this version

**Modules without a version** ([manual](../en/eigene-module.md#publishing-modules-without-a-version))
-- a tag `modul-<name>-<n>` builds the module for Windows, Linux (x86_64
and aarch64) and macOS and creates two releases: `modul-<name>-<n>` keeps
this state forever, `modul-<name>` is the fixed address that always shows
the newest one. Neither becomes the runtime's "Latest". All 13 modules are
published this way; a bug in a module no longer waits for the next
version.

**Interface 4 for modules of their own**
([manual](../en/eigene-module.md#interface-4-runtime-commands-values-of-every-kind))
-- a module calls built-in commands by name (`Ruf::laufzeit`), returns
mixed and nested arrays, MAPs, tuples and runtime values (VEC2, images)
unchanged, reads them recursively and can hold a value beyond the command.
Whatever runs Drachenhauch code on the way needs `AS FUNCREF` or
`ruft_code!`, as with interface 3.

**Music engraving: score, stages 11 to 27, and a score editor**
([manual](../en/eigene-module.md)) -- `examples/notensatz/editor.dh` writes
notes with the mouse, the keys or a MIDI keyboard, opens and saves
MusicXML, ABC, MIDI and note text, shows pages, prints, mixes the
instruments, helps with practising (slower, in a loop, playing along) and
speaks German or English. The module itself adds free measures and quarter
tones, tuplets across the bar line, MIDI files as notes, undo, copy and
paste, a metronome and comparison with what was played, finding and naming
chords, fermatas, volume and panorama per instrument, arranging
(`SCORE_EXPLODE`, `SCORE_REDUCE`, `SCORE_PIANO_REDUCTION`), a check of the
writing (range, parallels), an accompaniment from the chord symbols, a
search for a motif and a second voice to the melody. All its messages now
exist in English as well. 129 commands (68).

**Platform games: hop, stages 4 to 34** ([manual](../en/modul-hop.md)) --
up to four players at once, crates to push and throw, ropes to swing on,
hanging on ledges, platforms that travel round corners, fall away under
the figure or switch between solid and passable, air that runs short when
diving, power-ups without a line of code, gliding, stomping, shooting, ice,
momentum and rolling, weather, enemies on walls and ceilings, bosses with
phases, secret rooms, loops, rings, wheels, seesaws, cannons, mounts and a
world map; plus a ready-made drawing helper (`hop/view.dh`) and an editor
for painting levels (`hop/editor.dh`). The example `examples/laternenwald`
uses most of it. 102 commands (65).

**Small things in the runtime**

* `ERROR_MESSAGE$(e)` brings a message caught with `CATCH` into the
  runtime's language for display, including the messages of modules of
  their own. The caught text itself stays German, because programs compare
  it.
* `GUI_MENU_IS_OPEN()` tells whether a menu is open -- then the keys belong
  to the menu, even though `KEY_HIT` sees them.

## Under the hood

**Numbers.** 2952 commands of the runtime (2947) in 57 modules, plus
13 modules of their own with 624 commands (526); 241 examples at the top
level of `examples/`, **6745 cases in 562 test collections** (6678) and
1500 Rust test functions (1210).

* `DHRT_MDNS_PORT=0` lets the system choose the port of the mDNS responder;
  questions from the same program go there. The test collection therefore
  no longer needs a fixed port, which Windows runners failed on.
* `dhrt test` no longer crashes when it searches a line for `IMPORT` and
  lands in the middle of an umlaut.
* Crates and GitHub Actions brought up to date.

## What remains open

* The GTK runtime for Windows is not part of any package (a licence
  question); whoever uses `gtk` or `gtk4` installs GTK themselves (for
  example from gvsbuild) or places it next to the module as a supplement.
* The modules are built and tested on Windows; the CI builds Linux and
  macOS, but they are not tested there with windows. The GL guard of
  `gtk4` is measured on Linux, not on macOS.
* The English texts of the score editor do not come from a native speaker.
* The macOS package is not notarised, the Windows installer is not signed
  (SmartScreen warns on download).
