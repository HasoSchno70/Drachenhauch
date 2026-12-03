# Drachenhauch 2026.58

*The notes for this version. It fixes two crashes of the IDE and brings
the module **nav** (paths and agents in free 2D worlds) and the third
stage of the music engraving. A module can now keep a function of the
program and call it later -- GTK signals use that to call a function
instead of leaving a tag.*

## What changes for existing programs

* **`OPENDOC` also opens a folder** (Explorer, Finder). It used to be an
  error. A folder that is a program (`.app`) still is one.
* **`MODULE_AVAILABLE` knows modules of your own:** the answer is now also
  TRUE if `IMPORT` would find the module from the program's folder but it
  is not loaded yet.
* **The modules `gtk` and `gtk4` need this version.** A widget now has
  exactly one handle: calling `GTK_BUILDER_GET` twice with the same id
  returns the same one (`=` is TRUE), and after `GTK_FREE` the second is
  freed as well. Whoever stays with 2026.57 keeps the GTK modules from
  there.
* **Modules of your own:** the interface has version 3; modules for 1 and
  2 still load. If you build a module against the new crate
  `drachenhauch_modul` and go over `Wert` with a `match` without `_ =>`,
  add the case `Wert::Handle`. A command with a parameter without a type
  that received a function there and called it with `rufe` is now an
  error: the parameter is written `fn: FUNCREF`, or the command is listed
  in `ruft_code!`.

## Fixed

* **IDE: "Open plugin folder" ended it.** The command now opens the
  folder; if that fails, the status bar says why.
* **IDE: after closing a tab, the next check of a file ended it.** Affects
  2026.57 and earlier versions.

## New in this version

**Navigation: nav** ([manual](../en/modul-nav.md)) -- a navmesh from an
outline and obstacles, the shortest path around corners, lines of sight,
and agents that follow their path and avoid each other. Obstacles can be
switched on and off (a door). The same input gives the same positions on
every system. 42 commands, example `examples/gaststube`.

**Music engraving: score, third stage** ([manual](../en/eigene-module.md))
-- title, composer and lyricist above the piece, lyrics in up to four
verses, pages and breaks by hand, and `SCORE_FROM_NOTES`: notation from
played notes, for instance from a MIDI file. Five new commands. The
[sheet music editor](../en/score-editor.md) uses it to show its piece laid
out as in print (Ansicht → Gesetzt anzeigen, Ctrl+G).

**GTK with functions** -- `GTK_CONNECT` and `GTK_TIMEOUT` (and the `GTK4_`
forms) also take a function instead of the tag. The signal calls it at
once and with the widget; TRUE from it is the answer to GTK.

**For module authors: interface 3** ([manual](../en/eigene-module.md)) --
keep a function of the program and call it later, create handles without
returning them, return an existing one, pass handles to callbacks. Nested
callbacks are defined.

All modules of their own are attached to this release as ZIP files and are
in the
[package directory](https://hasoschno70.github.io/Drachenhauch/en/paketverzeichnis.html):
`dhrt paket suche navigation` finds nav, `dhrt paket suche music` the
music engraving.

## Under the hood

**Numbers.** 2947 commands of the runtime (unchanged) in 57 modules, plus
ten modules of their own with 348 commands (nine with 301); 241 examples
at the top level of `examples/` (unchanged), **6646 cases in 556 test
collections** (6630 in 554) and 1037 Rust test functions (1003).

* macOS now runs only one CI job per push, because GitHub often found no
  runner there.

## What remains open

* The GTK runtime for Windows is not in any package (licence question);
  whoever uses `gtk` or `gtk4` installs GTK themselves (for instance from
  gvsbuild) or puts it next to the module as a supplement.
* The modules are built and tested under Windows; the CI builds them on
  Linux and macOS, with windows they are not tested there.
* The macOS package is not notarized, the Windows installer not signed
  (SmartScreen warns when downloading).
