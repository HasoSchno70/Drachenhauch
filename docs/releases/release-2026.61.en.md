# Drachenhauch 2026.61

*The notes for this version. Drachenhauch opens up: the language has
interfaces, VS Code gets a debugger, AI assistants get a guide and a
server of their own, and anyone who wants to contribute gets a tour in
English. On top: SVG, text that stays sharp at every size, and about
twenty commands for files, the trash, drives and processes.*

## What changes for existing programs

* **`RANDOMIZE` with an even seed gives a different sequence.** Until now
  `RANDOMIZE` made every seed odd, so `RANDOMIZE(102)` and
  `RANDOMIZE(103)` gave the same numbers. Now the seed goes in unchanged:
  odd seeds give the same sequence as before, even ones a new one. Anyone
  who rebuilds a level or a test from a fixed, even seed gets different
  numbers.
* **`DIR_LIST` recursive: locked folders and links.** A subfolder you may
  not read no longer aborts the list, it is just missing from it; only a
  locked folder at the very top is still an error. Links and junctions are
  no longer entered (on Windows you would otherwise go round in circles,
  for example through "Application Data"). A link to a file counts as a
  file. This also applies to `DIR_LIST_REC`.
* **`GUI_CHANGED` on tables reports every change of a cell** made by the
  user: the check box by click or space bar, Del on a range, and the end
  of an edit with a new value. Until now, for example, the second click on
  the check box of the same row stayed silent. Anyone who read
  `GUI_CHANGED` of a table only as "a new row was chosen" now gets more
  reports.
* **Exported window programs no longer have a console window on
  Windows.** `dhrt --export` decides: a program with `SCREEN`, gui, ui,
  g3d, tray or `WINDOW_OPEN` becomes a window program, everything else a
  console program. What such a window program prints with `PRINT` is
  therefore no longer visible; `--console` (`--konsole`) brings the window
  back, `--window` (`--fenster`) forces the opposite.
* **Text looks different, sharper, when scaled down.** Until now a font
  was baked at its loading size and scaled for every other size; now the
  glyphs are baked again at the size they appear in and placed on whole
  pixels. `TEXT_WIDTH` and all layouts stay the same, single pixels of a
  screenshot do not. `DHRT_NO_SHARP_TEXT=1` switches back.
* **HTTP: messages on network errors.** The `HTTP_*` commands run on
  ureq 3 instead of ureq 2. What ureq says about an error (in English,
  after the URL) is therefore worded differently; unchanged are the
  command in front, the URL and the hints "keine Verbindung: …" and "keine
  Antwort in der Zeitgrenze (HTTP_TIMEOUT)". A URL without `http://` or
  `https://` now reports `ungueltige URL '…' -- erwartet eine Adresse mit
  http:// oder https://` instead of `Bad URL: failed to parse URL: …`.
  Anyone comparing the text of such a message had better check for the
  hint with `INSTR`.

## New in this version

**Interfaces: `INTERFACE` and `IMPLEMENTS`**
([manual](../en/sprache.md#interfaces-interface-and-implements)) -- An
interface names methods without a body, a class promises with
`IMPLEMENTS` to have them; the compiler checks every promise in exactly
that form (parameters, BYREF, return). A variable of the interface type
takes every object that promises it, `x IS Interface` asks for it. Neither
word is a keyword: a `SUB interface` or a variable `implements` stays
allowed. Example `examples/227_schnittstellen.dh`.

**Debugger for editors: `dhrt dap`**
([manual](../en/werkzeuge.md#dhrt-dap--debugger-for-editors)) -- the Debug
Adapter Protocol: breakpoints with condition, hit count and log point,
steps, stack, variables, expressions and setting values while halted.
VS Code, Neovim, Zed and the JetBrains IDEs can debug Drachenhauch with
it.

**VS Code extension, ready for the Marketplace**
([manual](../en/lsp.md#vs-code-extension-vscode-drachenhauch)) -- It finds
`dhrt` by itself (setting, PATH, the installer's folder), runs the file
(Ctrl+F5), debugs with F5 through `dhrt dap` and registers `dhrt mcp`
with VS Code. It is published with a number of its own (2.1.0) on the
Visual Studio Marketplace and Open VSX; debugger and MCP need this
version.

**For AI assistants: `dhrt ki` and `dhrt mcp`**
([guide](../en/ki.md), [manual](../en/werkzeuge.md#dhrt-mcp--server-for-ai-assistants))
-- Assistants like to guess a classic BASIC when they see BASIC.
`docs/en/ki.md` sums up the language on one page; `dhrt ki` prints this
guide and the command list to hand over, and the website has an
`llms.txt` for it. `dhrt mcp` is an MCP server with four tools: `guide`,
`commands` (look up commands), `check` and `run` (with a time limit,
without the user's keyboard and mouse; a window comes back as a PNG).

**Getting started for contributors** ([architecture tour](../en/architektur.md),
[Führung](../architektur.md)) -- a tour through `dhrt` in German and
English: the way of a program, how a command is found, values and
handles, the tools, checking with a counter-test, the rules in short and
a glossary of the German terms in the code. The pull request template is
bilingual.

**SVG** ([manual](../en/builtins-grafik.md#images)) -- `IMAGE_LOAD` takes
`.svg` and `.svgz`; new are `IMAGE_LOAD_SVG(path$ [, width, height])`,
`IMAGE_FROM_SVG(svg$ [, width, height])` and `IMAGE_IS_SVG(image)`. An SVG
image is rasterised again at the size it appears in, also in the gui
under `GUI_SCALE`; text in it through system fonts and the built-in
DejaVu. The Studio offers SVG in the image list, as a toolbar icon and in
image columns of the database.

**Images: WebP, TIFF, HEIC and EXIF** ([manual](../en/builtins-grafik.md#images))
-- dhrt loads WebP and TIFF itself. HEIC is read by the system on Windows
(the Store extensions "HEIF Image Extensions" and "HEVC Video
Extensions"); if they are missing, the message says which. New is
`IMAGE_EXIF$(path$, key$)`: date taken, orientation, camera, GPS.
`IMAGE_SAVE` writes `.ico`, and umlauts in the path now also work with
`LOADIMAGE` and `IMAGE_SAVE`.

**Files, trash, drives, processes**
([manual](../en/builtins-core.md#file-io)) -- What used to need FFI,
`tasklist` or PowerShell:

* `FILE_TRASH(path$)` puts a file or folder into the system's trash,
  `FILE_TRASH_RESTORE(path$)` brings back what was put there last.
  `TRASH_SIZE()`, `TRASH_COUNT()` and `TRASH_EMPTY()` for the trash as a
  whole.
* `DISK_FREE(path$)` and `DISK_SIZE(path$)`: free space and size of the
  drive.
* `PROCESS_LIST()` and `PROCESS_EXISTS(name$)`: the running programs.
* `DIR_LIST_INFO(path$, pattern$ = "")`: name, size, time and kind of each
  entry in one go -- seconds instead of minutes for a large folder.
* `DIR_LIST` gets a fourth argument `kind$` (`"all"`, `"files"`, `"dirs"`,
  `"marked"`), new are `FILE_IS_LINK(path$)`, `FILE_SET_TIME(path$, time)`
  and `DIR_KNOWN$(name$)` for the known folders (pictures, downloads,
  desktop, documents, music, videos, OneDrive, home; on Windows also
  redirected ones).

**No empty console window on Windows**
([manual](../en/rust-runtime.md#step-7-standalone-export-dhrt---export--ide))
-- Next to `dhrt.exe` lies `dhrtw.exe`, the same runtime as a window
program. The installer starts the IDE, the Studio, the tools and double
clicks through it; "Run with Drachenhauch" stays with the console. If a
program without a console ends with an error, a message box shows the
last lines. `dhrt --export … --symbol picture.ico` (or `.png`) gives the
exe an icon of its own.

**Small things**

* `GUI_DOUBLE_CLICKED` also works on cards (`GUI_CARD`); until now the
  query was a runtime error there.
* `--check` warns when an element of a typed array or of a MAP gets a
  value it can never take (`m["x"] = image` with `MAP OF STRING`).
* If a constant and a function have the same name (case does not count),
  the message names the constant and both spellings.

## Under the hood

**Numbers.** 2969 commands of the runtime (2952) in 57 modules, plus
13 modules of their own with 624 commands (unchanged); 242 examples on
the top level of `examples/`, **6838 cases in 570 test collections**
(6745) and 1552 Rust test functions (1500).

* Trash on macOS: the list in which the runtime remembers what it put into
  the trash is now locked while someone writes to it. Two programs
  throwing things away at the same time used to lose each other's
  entries.
* Module `mapgen` (a module of its own, `modul-mapgen-2`): `MAPGEN_LABEL`
  with `square8` no longer joins cells that only touch at a corner.
* The VS Code extension publishes to the Marketplace without an access
  key (Trusted Publishing through GitHub Actions).
* `werkzeug_paket` tests with the runtime that runs the case and names the
  reason when the package cannot be built.
* Crates updated, among them ureq 3 and resvg 0.51.

## What remains open

* Reading HEIC only works on Windows; macOS and Linux are still to come.
  `LOADIMAGE` does not rotate a picture by its EXIF orientation.
* On macOS `TRASH_SIZE`/`TRASH_COUNT` read the trash only with "Full Disk
  Access"; `FILE_TRASH_RESTORE` can only bring back there what a
  Drachenhauch program threw away itself.
* Named arguments through an interface do not work yet.
* The MCP server is checked through the protocol, not with every
  assistant one by one.
* The GTK runtime for Windows is not part of any package (licence
  question).
* The macOS package is not notarised, the Windows installer is not signed
  (SmartScreen warns when downloading).
