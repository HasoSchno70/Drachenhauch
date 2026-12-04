# Drachenhauch 2026.59

*The notes for this version. Three new modules for games: **glow** computes
light and shadow in 2D, **items** backpacks, loot and recipes, **hop** the
world of a platform game. The music engraving learns scores, percussion and
tablature, and the IDE shows in a menu of its own which modules are
installed.*

## What changes for existing programs

* **`CHAR_SET_VX` now has an effect** (module `controller`). Until now
  `CHAR_UPDATE` overwrote the value in every frame, so the push did nothing.
  Now it applies at once and fades to walking speed (about half after 0.1 s; a
  push of 4 carries just under 40 pixels, a wall ends it). Programs that already
  call the command now see it work; `CHAR_SET_VX(c, 0)` while walking brakes the
  figure briefly. Without `CHAR_SET_VX` nothing changes.
* **Module `score`:** a pickup measure from a MusicXML file is no longer
  filled up with rests to a full measure; it stays a short measure, and the
  last one becomes shorter by it. `SCORE_PART_EXTRACT` joins several measures of
  rest into one multi-measure rest, and for a single MusicXML part of a
  transposing instrument `SCORE_EVENTS` names the sounding note. Cue notes
  (`<cue/>`) from MusicXML are now in the engraving, small and silent; until now
  they were skipped. Playing a MusicXML file now also follows repeats with a
  count and endings for several passes, and a rit. or accel. with a dashed line
  changes the tempo. If the tempo changes within a piece, the first one is now
  shown in the engraving too. This holds only with the module from this release.

## New in this version

**Light and shadow: glow** ([manual](../en/modul-glow.md)) -- lamps whose
light ends at walls and casts soft shadows, light cones, and the question of
every stealth game: how bright is it at this point? 31 commands, example
`examples/nachtmuseum`.

**Items: items** ([manual](../en/modul-items.md)) -- containers with slots
and weight, equipment with conditions, loot tables with a fixed seed,
recipes, and the saved state as text; everything is in a small text file. 55
commands, example `examples/kramladen` (together with `story`).

**Platform games: hop** ([manual](../en/modul-hop.md)) -- slopes, one-way
floors, moving platforms, ladders, water and a hero with a forgiving jump; plus
enemies, doors, switches, and the saved state as text. A calm camera follows the
hero, from room to room too, and the fastest run comes along as a ghost the next
time. Levels come from a text file or from Tiled. 65 commands, example
`examples/laternenwald`.

**Music engraving: score, fourth to tenth stage**
([manual](../en/eigene-module.md)) -- chord symbols, crescendo hairpins,
fingering, trills, arpeggios, octave signs and pedal; pickup measures,
tempo changes, rehearsal marks and measure numbers; `SCORE_TRANSPOSE`;
scores with several instruments and up to 16 staves; percussion, multi-measure
rests, ornaments and transposing instruments; tablature, chord diagrams and
figured bass; time signatures, beams and stems set by hand; the outlines of the
music glyphs for a PDF sheet. The module now also reads ABC, the notation of
most folk tune collections, and inserts, deletes and copies whole measures
(`SCORE_MEASURE_INSERT`, `_DELETE`, `_COPY`). It is saved as MusicXML,
MIDI or an SVG picture, and what is written is what you hear.

**IDE: menu "Modules"** ([manual](../en/ide.md)) -- the modules `IMPORT`
finds, with one sentence each. One click inserts the `IMPORT` line, opens
the manual or the module folder. Plugins extend the IDE, modules the
language; so far there was only the menu for plugins. On the command line:
`dhrt modul liste` and `dhrt modul ordner`.

All modules of their own are attached to this release as ZIP files and are
in the
[package directory](https://hasoschno70.github.io/Drachenhauch/en/paketverzeichnis.html):
`dhrt paket suche light` finds glow, `dhrt paket suche inventory` items,
`dhrt paket suche jump` hop.

## Under the hood

**Numbers.** 2947 commands of the runtime (unchanged) in 57 modules,
plus 13 modules of their own with 526 commands (ten with
348); 241 examples at the top level of `examples/`, **6678 cases
in 562 test collections** (6646 in 556) and 1210 Rust test
functions (1037).

* A pull request that only changes packages, modules of their own or the
  manual takes a short way through the CI: only Linux builds `dhrt` and
  tests what is affected.

## What remains open

* The GTK runtime for Windows is not in any package (licence question);
  whoever uses `gtk` or `gtk4` installs GTK themselves (for instance from
  gvsbuild) or puts it next to the module as a supplement.
* The modules are built and tested under Windows; the CI builds them on
  Linux and macOS, with windows they are not tested there.
* The macOS package is not notarized, the Windows installer not signed
  (SmartScreen warns when downloading).
