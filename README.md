<p align="center">
  <img src="daten/bilder/schriftzug.png" alt="Drachenhauch" width="560">
</p>

<p align="center"><strong>Let your ideas breathe fire.</strong></p>

<p align="center"><em>English · <a href="README.de.md">Deutsch</a></em></p>

<p align="center"><b>Games and desktop apps in a BASIC that checks your work.</b><br>
Readable like BASIC, strict like Pascal, with everything in the box.</p>

<p align="center"><b><a href="docs/en/schnellstart.md">Start in five minutes</a></b> ·
<a href="https://hasoschno70.github.io/Drachenhauch/spielwiese/index.html?lang=en">Try it in your browser</a> ·
<a href="https://github.com/HasoSchno70/Drachenhauch/releases/latest">Download</a> ·
<a href="docs/en/README.md">Manual</a> ·
<a href="https://github.com/HasoSchno70/Drachenhauch/discussions">Community</a></p>

**Drachenhauch** (German for *dragon's breath*) is a modern BASIC programming language for writing **2D and 3D games and desktop applications with a GUI** — and the command-line tools and small services that go with them. Mistakes show up before the program runs. It comes with its own IDE, **Drachenhauch Studio** for GUI applications in the style of Xojo, sprite, tilemap and sound editors, and turns a program into a standalone `.exe` with one command. Runs on Windows, macOS and Linux, and in the browser via WebAssembly.

Think of it as a BASIC in the spirit of QB64, FreeBASIC or Blitz Basic, with the batteries of PICO-8 or LÖVE for games and the forms and tables of Visual Basic for applications — easy to start with, strict enough to grow up with.

Under the hood: a BASIC dialect with Pascal-strict typing and OOP. Programs run through **`dhrt`** — the native Rust runtime, which lexes, parses, compiles and executes the source itself. Graphics and 3D via **raylib**, sound via **[Kira](https://github.com/tesselode/kira)** on its own audio thread. The IDE and all tools are written in Drachenhauch too; Python is only needed for the runtime's build script.

```basic
IMPORT "particles"

SCREEN(320, 240, "Hello World", 2)

DIM sparks AS PARTICLE_SYSTEM
sparks = PARTICLE_SYSTEM_NEW(160, 120)
PARTICLE_SET_VELOCITY(sparks, -60, 60, -140, -40)
PARTICLE_SET_LIFETIME(sparks, 400, 900)
PARTICLE_SET_GRAVITY(sparks, 0, 200)
PARTICLE_SET_COLOR(sparks, RGB(255, 160, 40))
PARTICLE_SET_FADE(sparks, TRUE)

WHILE NOT QUITREQUESTED()
    CLS()
    TEXT(8, 8, "Hello, Drachenhauch!")
    PARTICLE_SET_POS(sparks, MOUSEX(), MOUSEY())
    PARTICLE_EMIT(sparks, 6)
    PARTICLE_UPDATE(sparks, 16)
    PARTICLE_DRAW(sparks)
    FLIP()
    SLEEP(16)
WEND
```

## Why Drachenhauch

- **One file is a program.** No project setup, no package manager: `SCREEN`, draw, `FLIP` — that is a game. `dhrt --export` makes it a standalone program you can hand on: about 16 MB for a tool, 35 MB for a game.
- **Mistakes before the run.** Every variable has a type. A misspelled name, a missing argument or text where a number belongs is reported with file and line before the program starts — in the IDE while you type.
- **Everything included.** 2D and 3D graphics, sound, physics, windows and tables, SQLite, PostgreSQL and MySQL, PDF, network and serial ports are built in. Nothing to install, nothing to keep in sync.
- **Built with itself.** The IDE, Drachenhauch Studio and every editor are Drachenhauch programs. What carries them carries your application too — and hot loops run as machine code.

## Three ways in

<table>
<tr>
<td width="33%" valign="top"><b>Make a game</b><br>Start with a game loop of twenty lines, then grow into sprites, Tiled maps, particles, physics and shaders. <a href="spiele/circuitrunner">Circuit Runner</a> is a complete puzzle game in the box.</td>
<td width="33%" valign="top"><b>Build an application</b><br>Click windows together in <a href="docs/en/studio.md">Drachenhauch Studio</a> and write the events: forms, tables bound to a database, reports and printing.</td>
<td width="33%" valign="top"><b>Learn to program</b><br>Readable code, an IDE with debugger and the manual on F1, the <a href="docs/en/schnellstart.md">quick start</a> and a <a href="buecher/einstieg">book for beginners</a>.</td>
</tr>
</table>

## What it can do

<table>
<tr>
<td width="33%" align="center"><a href="examples/99_ibl_hdr.dh"><img src="examples/screenshots/99_ibl_hdr.png" width="260" alt="HDR lighting"></a><br><b>HDR lighting</b><br><sub>metals reflect a real environment</sub></td>
<td width="33%" align="center"><a href="examples/93_shadows.dh"><img src="examples/screenshots/93_shadows.png" width="260" alt="Shadows"></a><br><b>Shadows</b><br><sub>depth map with soft edges</sub></td>
<td width="33%" align="center"><a href="examples/104_instancing.dh"><img src="examples/screenshots/104_instancing.png" width="260" alt="GPU instancing"></a><br><b>GPU instancing</b><br><sub>1024 cubes in a single draw call</sub></td>
</tr>
<tr>
<td align="center"><a href="examples/108_skeletal_anim.dh"><img src="examples/screenshots/108_skeletal_anim.png" width="260" alt="Skeletal animation"></a><br><b>Skeletal animation</b><br><sub>rigged GLTF, poses blended</sub></td>
<td align="center"><a href="examples/119_vortex.dh"><img src="examples/screenshots/119_vortex.png" width="260" alt="Additive blending"></a><br><b>Additive blending</b><br><sub>fullscreen at 60 frames per second</sub></td>
<td align="center"><a href="examples/65_amiga_demo.dh"><img src="examples/screenshots/65_amiga_demo.png" width="260" alt="Demoscene"></a><br><b>Demoscene</b><br><sub>copper bars and a sine scroller</sub></td>
</tr>
<tr>
<td align="center"><a href="examples/78_particle_catalog.dh"><img src="examples/screenshots/78_particle_catalog.png" width="260" alt="Particles"></a><br><b>Particles</b><br><sub>five render modes, colour ramps</sub></td>
<td align="center"><a href="examples/154_chart.dh"><img src="examples/screenshots/154_chart.png" width="260" alt="Charts"></a><br><b>Charts</b><br><sub>six kinds, mouse and tooltips included</sub></td>
<td align="center"><a href="examples/157_gui_tabelle.dh"><img src="examples/screenshots/157_gui_tabelle.png" width="260" alt="User interfaces"></a><br><b>User interfaces</b><br><sub>sortable, filterable data table</sub></td>
</tr>
</table>

All nine ship as examples — click an image to jump to its source.
The IDE shows the same gallery with **24 demos** on its start page, each one
launchable with a double click.

### Applications with a user interface

<table>
<tr>
<td width="50%" align="center"><a href="docs/en/studio.md"><img src=".github/bilder/studio_en.png" width="420" alt="Drachenhauch Studio"></a><br><b>Drachenhauch Studio</b><br><sub>design windows, wire up events, a database in the project, F5 to run</sub></td>
<td width="50%" align="center"><a href="docs/en/ide.md"><img src=".github/bilder/ide_en.png" width="420" alt="The IDE"></a><br><b>The IDE</b><br><sub>project tree, outline, live checks, debugger, help on every command</sub></td>
</tr>
</table>

<table>
<tr>
<td width="25%" align="center"><a href="examples/196_rechnungen.dh"><img src=".github/bilder/196_rechnungen.png" width="200" alt="Invoices"></a><br><b>Invoices</b><br><sub>customers, items, PDF, SQLite</sub></td>
<td width="25%" align="center"><a href="examples/200_gui_akkordeon_assistent.dh"><img src=".github/bilder/200_gui_akkordeon_assistent.png" width="200" alt="Accordion and wizard"></a><br><b>Accordion and wizard</b><br><sub>tree table, step-by-step dialog</sub></td>
<td width="25%" align="center"><a href="examples/195_gui_feinschliff.dh"><img src=".github/bilder/195_gui_feinschliff.png" width="200" alt="Drag and drop"></a><br><b>Drag and drop</b><br><sub>sliders, progress, tiles, scrolling</sub></td>
<td width="25%" align="center"><a href="examples/191_gui_formular.dh"><img src=".github/bilder/191_gui_formular.png" width="200" alt="Forms"></a><br><b>Forms</b><br><sub>password, length and number limits, Enter and Esc</sub></td>
</tr>
</table>

The interface examples are German like most of the examples; the IDE, the
Studio and their help switch to English in the settings.

### And everything else

Drachenhauch started as a games BASIC (back then called “GameBasic”). These
days you also write applications with windows, forms and tables with it
(module `gui`, Drachenhauch Studio, database binding, printing) and the things that
happen *next to* a game — tools, reports, small services:

| | |
|---|---|
| **Operating system** | files and folders, environment variables, `SHELL`, exit codes, arguments — a `.dh` script is a fully-fledged command-line program |
| **Network** | `HTTP_GET`/`POST` with headers and JSON, TLS, plus `SHA256$`, `HMAC_SHA256$` and `UUID4$` for authenticated services and `CRYPTO_ENCRYPT` for encrypting |
| **Data** | SQLite, PostgreSQL and MySQL with the same commands, CSV per RFC 4180, ZIP, JSON, regex, `BUFFER` for binary files |
| **Larger programs** | namespaces (`IMPORT "math.dh" AS math`), `PRIVATE`, `TRY`/`CATCH`/`FINALLY` with error codes, inheritance with `SUPER` and `ABSTRACT`, `ASSERT_EQ` |
| **Foreign libraries** | `DECLARE FUNCTION MulDiv LIB "kernel32" (a AS LONG, b AS LONG, c AS LONG) AS LONG` — call the Windows API, the C library or device drivers directly, with pointers, structs and callbacks; even embed Python with numpy ([more](docs/en/ffi.md)) |
| **In the background** | HTTP, database, external programs and **your own functions** (`TASK_START`) — the main loop keeps running |
| **Applications like Xojo** | Drachenhauch Studio: draw windows from a library of controls, set properties in the inspector, double-click a control and write the code for its event; a window is a class, the project a folder; F5 starts, Ctrl+B builds an `.exe`, F7 debugs ([more](docs/en/studio.md)) |
| **Panels and plugins** | `GUI_DOCK` arranges panels on the left, right and bottom, as tabs or floating; the IDE and Glutfaden load your own Drachenhauch programs as plugins; the IDE also fetches them from GitHub or a ZIP, ships three and tests them without a window ([more](docs/en/ide-plugins.md)) |
| **Real windows** | `GUI_WINDOW_NATIVE` turns a gui window into a window of the system: beyond the edge, onto the second screen, a modal dialog above the main window; dock panels tear off by dragging and dock back; menus and lists reach beyond the window's edge; screen readers, high-DPI screens and recordings included ([more](docs/en/module-gui.md#as-a-real-os-window)) |
| **Big tables** | a million rows stay smooth; a virtual table holds only what is visible and asks the program for the rest -- tens of millions of rows from a database at constant memory ([more](docs/en/module-gui.md#virtual-table)) |
| **Out of the window** | pictures and file lists through the clipboard, files and text dragged out onto the desktop or into other programs (Windows) ([more](docs/en/builtins-grafik.md#pictures-and-files-dragging-out)) |
| **Feedback without dialogs** | popovers on a widget (`GUI_POPOVER`), toasts that fade out by themselves, an info bar with buttons, search fields with magnifier and clear button, suggestions while typing ([more](docs/en/module-gui.md#popover-toast-and-info-bar)) |
| **Look by rules** | a stylesheet like CSS: `button.gefahr:hover { bg: #E74C3C }`, rules by kind, class, name and state, live classes, colours from the theme ([more](docs/en/module-gui.md#7-stylesheet-rules-by-kind-class-name-and-state)) |
| **Shapes and motion** | buttons as pill, circle, diamond or any image shape (clicks only hit the shape), image skins per state, animations like pulse, wobble or spin -- from the stylesheet or `GUI_ANIMATE` ([more](docs/en/module-gui.md#8-shapes-of-your-own-image-skins-and-animations)) |
| **Inspector and live styling** | Ctrl+Shift+I shows which stylesheet rules (with line) hit the widget under the pointer; a watched stylesheet reloads on save; "reduce animations" of the operating system calms every animation ([more](docs/en/module-gui.md#9-inspector-live-stylesheet-and-calm-motion)) |
| **Sounds, sparks, command palette** | `button { klang: klick }` gives a whole app a sound theme, `GUI_BURST` throws confetti, and Ctrl+Shift+P searches every menu and toolbar entry of any program ([more](docs/en/module-gui.md#10-sounds-and-sparks)) |
| **Spell checking** | red squiggles in text fields and text areas, suggestions on right-click, the Windows spell checker or Hunspell dictionaries, usable without a window ([more](docs/en/module-gui.md#spell-checking)) |
| **Right to left** | Hebrew and Arabic in the right order and Arabic joined, in all drawn text, with click, caret and selection in text fields and text areas ([more](docs/en/module-gui.md#right-to-left)) |
| **Every script** | Devanagari, Tamil, Thai, Khmer and the other scripts that need shaping are set properly (conjuncts, reordered vowel signs), ligatures and kerning on request ([more](docs/en/builtins-grafik.md#text-shaping-indic-scripts-and-ligatures)) |
| **Building blocks** | a wrapping tile layout with selection, Alt letters on buttons and labels, labels shortened with "...", slider marks, a spinner, marked days in the date picker, size groups, a font chooser ([more](docs/en/module-gui.md#building-blocks-flow-layout-alt-letters-marks)) |

None of it needs a window. A Drachenhauch program can be a console
application, a cron job or a game — same language.

Details in the [manual](docs/en/README.md); how it got there is in the
[general-purpose roadmap](docs/intern/allzweck-roadmap.md) (German).

## Community

- **Questions** go to [Q&A](https://github.com/HasoSchno70/Drachenhauch/discussions/categories/q-a) in the discussions -- no question is too small, and the answer helps the next person too.
- **Built something?** Show it under [Show and tell](https://github.com/HasoSchno70/Drachenhauch/discussions/categories/show-and-tell); programs others can try go into the [gallery](docs/en/galerie.md).
- **Libraries** to fetch with `dhrt paket`: [highscores, menu, dialog box](docs/en/pakete.md#packages-to-start-with) and your own -- see [bibliotheken/](bibliotheken/) and the [package directory](https://hasoschno70.github.io/Drachenhauch/en/paketverzeichnis.html) (`dhrt paket suche`).
- **Modules of your own in Rust** without rebuilding the runtime: commands with signatures and handle types, loaded by `IMPORT` ([docs](docs/en/eigene-module.md)).
- **Bugs and wishes** as an [issue](https://github.com/HasoSchno70/Drachenhauch/issues/new/choose); how to help is in [CONTRIBUTING.md](CONTRIBUTING.md).

## Download

**[Download Drachenhauch](https://github.com/HasoSchno70/Drachenhauch/releases/latest)** — for Windows a single installer (about 115 MB), for macOS a `.dmg`, for Linux a `.tar.gz` (x86_64, and aarch64 for the [Raspberry Pi](docs/en/raspberry-pi.md)); currently version 2026.62.

You do **not** need Python installed. It ships the complete development environment, the `dhrt` runtime, all examples with their assets, the books (the textbook in both languages, *Der Einstieg*, *Kleine Wunder* and *Fenster, Formulare, Daten*) as `.docx` and `.epub`, and the ESP32 skeleton. The Windows installer is unsigned, so SmartScreen will speak up on first launch; the macOS app is not notarised yet.

Stable versions come once a quarter; the latest development state is the weekly [preview](https://github.com/HasoSchno70/Drachenhauch/releases/tag/vorschau).

## Working from source

You need Rust (`cargo`, via [rustup](https://rustup.rs)) and any Python 3 — only for the build script, with no
venv and no packages (it uses the standard library only). raylib compiles its C sources with cmake and needs libclang, so install first:

| System | Install first |
|---|---|
| Windows | Visual Studio Build Tools with "Desktop development with C++" (brings cmake) and [LLVM](https://github.com/llvm/llvm-project/releases) for libclang; the build script finds both on its own |
| macOS | Xcode command line tools (`xcode-select --install`) and `brew install cmake` |
| Debian/Ubuntu | `sudo apt install cmake clang pkg-config libasound2-dev libgtk-3-dev libudev-dev libx11-dev libxrandr-dev libxi-dev libxinerama-dev libxcursor-dev libgl1-mesa-dev libgles-dev libegl-dev libwayland-dev libxkbcommon-dev wayland-protocols` |

Build the runtime once; after that everything runs through `dhrt`. On Windows:

```
python rust\build_runtime.py                              # builds dhrt (with --hardware: serial/usb/bt/wifi/midi)
rust\drachenhauch_runtime\target\release\dhrt run ide\ide.dh           # the IDE
rust\drachenhauch_runtime\target\release\dhrt run file.dh              # a program
rust\drachenhauch_runtime\target\release\dhrt test tests\pruef         # all checks
```

On macOS and Linux the same with forward slashes and `python3`:

```
python3 rust/build_runtime.py
rust/drachenhauch_runtime/target/release/dhrt run ide/ide.dh
```

## The textbook

**[Drachenhauch — The Handbook](buecher/referenz/buch/)** is two things at once: a course that takes you from the first black window to classes, modules and finished games, and a reference in which **every single command** is explained with a runnable example program. Seven parts, 85 chapters, every code sample verified against `dhrt --check`.

| Edition | For printing (A4) | For e-readers |
|---|---|---|
| **English** — 575 pages | [Drachenhauch-Handbook.docx](buecher/referenz/buch/Drachenhauch-Handbook.docx?raw=1) | [.epub](buecher/referenz/buch/Drachenhauch-Handbook.epub?raw=1) |
| **Deutsch** — 584 Seiten | [Drachenhauch-Lehrbuch.docx](buecher/referenz/buch/Drachenhauch-Lehrbuch.docx?raw=1) | [.epub](buecher/referenz/buch/Drachenhauch-Lehrbuch.epub?raw=1) |

Both languages come out of the **same** chapter sources (`content/NN_*.js`): the renderers are handed an `H` that puts every string through the catalogue `i18n/en.json` first. A second set of English chapter files would have drifted from the German inside a month — this way it cannot. If an entry is missing, the German sentence stays and the book still builds; `node fehlend.js en` counts what is still outstanding.

```
node build_book.js [--lang en]        # -> .docx (A4, for printing)
node build_epub.js [--lang en]        # -> .epub (reflows to the reader's font size, dark mode)
dhrt run tools/buch_bauen.dh -- buecher/referenz [--lang en]   # two-pass build with page numbers in the TOC
```

One thing stays German on purpose: the run-time error messages quoted in Appendix D, because that is how `dhrt` prints them on a German system. On any other system, or with `DHRT_LANG=en`, the runtime prints its messages in English.

### More books

Five more books, each built from programs you can run -- in German, and
*Kleine Wunder* also in English as *Little Wonders*:

| Book | What you build | Download |
|---|---|---|
| **[Kleine Wunder](buecher/wunder/README.md)** | The language learned on programs worth watching — a starfield, fireworks, fractals, a flock, a theremin, a flight over a landscape — each with the reason behind its decisions | German: [.docx](buecher/wunder/buch/Drachenhauch-Wunder.docx?raw=1) · [.epub](buecher/wunder/buch/Drachenhauch-Wunder.epub?raw=1)<br>English: [.docx](buecher/wunder/buch/Drachenhauch-Wonders.docx?raw=1) · [.epub](buecher/wunder/buch/Drachenhauch-Wonders.epub?raw=1) |
| **[Fenster, Formulare, Daten](buecher/anwendungen/README.md)** | A media library with forms, tables, database, reports, charts, two languages and an installer — first by hand, then in Drachenhauch Studio | [.docx](buecher/anwendungen/buch/Drachenhauch-Anwendungen.docx?raw=1) · [.epub](buecher/anwendungen/buch/Drachenhauch-Anwendungen.epub?raw=1) |
| **[Der Einstieg](buecher/einstieg/README.md)** | Programming from zero, for people who have never written a line of code — the gentlest way in | [.docx](buecher/einstieg/buch/Drachenhauch-Einstieg.docx?raw=1) · [.epub](buecher/einstieg/buch/Drachenhauch-Einstieg.epub?raw=1) |
| **[Arcade-Shooter](buecher/galaga/README.md)** | A space shooter with attack waves, with sprites you draw yourself in the pixel editor | [.docx](buecher/galaga/buch/Drachenhauch-Buch.docx?raw=1) |
| **[Tippspiel](buecher/tippspiel/README.md)** | A football prediction app with a database, ranking table and schedule download — the first serious application | [.docx](buecher/tippspiel/buch/Drachenhauch-Tippspiel.docx?raw=1) |

## Manual

Full documentation lives in [docs/en/](docs/en/README.md) — the English translation of the German manual in [docs/](docs/README.md). Design notes, audits and release notes stay German only:

- **[Language reference](docs/en/sprache.md)** — variables, types, `ENUM`, `SELECT CASE`, functions with defaults and named arguments (built-in commands too: `CIRCLE(x: 10, y: 20, r: 5)`), classes, try/catch, f-strings, coroutines (`YIELD` + `CORO_*`)
- **[Command names](docs/en/builtins-namen.md)** — how commands are named (`IMAGE_LOAD`, `KEY_DOWN`, `FILE_EXISTS`, `TIME_NOW` …), the recommended way per area, and the new names for the old ones; the old ones keep working
- **[Standard built-ins](docs/en/builtins-core.md)** — math, strings, maps, file I/O, …
- **[Graphics built-ins](docs/en/builtins-grafik.md)** — native runtime (dhrt/raylib), Z-layers, sprite atlas, asset preloader
- **[Performance](docs/intern/PERFORMANCE.md)** (German) — benchmark numbers + optimizations shipped (spec ops, inline caches, typed arrays, ECS bulk ops, …)
- **Modules** — 57 of them, [table below](#modules)
- **[IDE](docs/en/ide.md)** — the development environment, written in Drachenhauch itself: tabs, project tree, completion, help on the word, snippets, multi-cursor, folding, split view, project-wide refactorings, **debugger** (incl. conditional breakpoints), **profiler**, git blame/diff, manual in a window, welcome page with an example gallery
- **[Drachenhauch Studio](docs/en/studio.md)** (`studio/studio.dh`) — GUI applications in the style of Xojo: window designer with alignment guides, inspector, navigator, code per event, layout containers, custom controls, databases with queries, reports (PDF, print, preview), menus, timers, images, dialogs, project templates, German and English interface, projects in two languages, start/build/debug; example projects `examples/studio/rechnungen/` and [Kuehlschrank-Drachenhauch](https://github.com/HasoSchno70/Kuehlschrank-Drachenhauch) (a fridge manager with 13 windows and 5 custom controls, its own repository)
- **Tools** — all written in Drachenhauch, in the IDE under *Tools* or directly with `dhrt run examples/<file>`:
  - **[Sprite editor](docs/en/sprite-editor.md)** (`189_sprite_editor.dh`) — pixel art with frames, layers, lasso/magic wand/move, GIF with a duration per frame, atlas export for `ATLAS_LOAD`, DH code, `.dhanim` template
  - **[Particle editor](docs/en/particle-editor.md)** (`185_partikel_editor.dh`) — emitter sliders with a live preview, factory presets, your own settings as `.ini`, DH code
  - **[SFX generator](docs/en/sfx-generator.md)** (`183_sfx_generator.dh`) — sfxr-style retro sound effects, WAV export, DH code with `AUDIO_SFX`
  - **[Tracker](docs/en/tracker.md)** (`190_tracker.dh`) — multi-track music editor, [table below](#tracker)
  - **[Score](docs/en/score-editor.md)** (`199_notenblatt.dh`) — real music-notation display, playback, hand-over to the tracker
  - **[Tilemap/level editor](docs/en/tilemap-editor.md)** (`187_tilemap_editor.dh`) — layers, object layers, multiple tilesets, tile properties, Tiled JSON (`TILED_LOAD`), DH code renderer
  - **[Animation FSM editor](docs/en/anim-editor.md)** (`198_anim_fsm_editor.dh`) — states, transitions and conditions as a graph, `.dhanim` for `ANIM_FSM_LOAD` ([module `animfsm`](docs/en/module-animfsm.md)), preview with F5
  - **[Class diagram](docs/en/klassendiagramm.md)** (`210_klassendiagramm.dh`) — all classes of the project with fields and methods, inheritance and use as arrows; a double-click jumps to the place in the IDE, P saves an image
- **[Language server + VSCode extension](docs/en/lsp.md)** — Drachenhauch in any LSP editor: syntax highlighting, diagnostics, completion, hover, goto-definition, references, outline. The server is the runtime itself (`dhrt lsp`), no Python (`vscode-drachenhauch/`)
- **[Web playground](docs/en/web-playground.md)** — `dhrt` as WebAssembly in the browser, [table below](#web-playground)
- **[`cloud` module](docs/en/module-cloud.md)** — cloud save + leaderboard against the bundled, self-hostable reference server [`cloudserver/`](cloudserver/README.md) (a Drachenhauch program + SQLite, shared API-key secret): `CLOUD_CONFIGURE`/`CLOUD_SAVE`/`CLOUD_LOAD`, `LEADERBOARD_SUBMIT`/`LEADERBOARD_FETCH`. Plus **`NUMFMT$`** (core built-in) for idle-/incremental-game-style big-number formatting (`1234567` → `"1.23M"`, K/M/B/T/Qa/Qi/Sx/Sp/Oc/No/Dc, falling back to scientific notation beyond that). Demo [examples/146_cloud_idle.dh](examples/146_cloud_idle.dh)
- **[Connecting an ESP32 / ESP8266](esp32/README.md)** — a ready-made sketch skeleton (Wi-Fi, broker connection, reconnect, receiving) with four marked spots for your own code; **one file for both boards**, compiled for ESP32/ESP8266/ESP32-C3/ESP32-S3. Talks [`mqtt`](docs/en/module-mqtt.md) to its Drachenhauch counterpart [examples/159_esp32_bruecke.dh](examples/159_esp32_bruecke.dh) — which you can finish **without any board** using `mosquitto_pub`

### Modules

57 modules, available via `IMPORT "name"`. Each has its own page under
[docs/en/](docs/en/README.md#modules).

**Game building blocks**

| Module | What for |
|---|---|
| [`sprite`](docs/en/module-sprite.md) | animated sheet sprites: position, velocity, named animations, collision |
| [`animfsm`](docs/en/module-animfsm.md) | animation state machine, Unity-Mecanim style, loaded from `.dhanim` (editor `examples/198_anim_fsm_editor.dh`) |
| [`camera`](docs/en/module-camera.md) | world translation, zoom and rotation for **every** drawing command; follow, screen↔world |
| [`controller`](docs/en/module-controller.md) | character controller with coyote time, jump buffer and variable jump height |
| [`scene`](docs/en/module-scene.md) | scene stack (`PUSH`/`POP`/`SWITCH`) with per-scene data |
| [`save`](docs/en/module-save.md) | save slots backed by JSON, with a version field |
| [`input`](docs/en/module-input.md) | named actions instead of key codes, edge detection, gamepad |
| [`timer`](docs/en/module-timer.md) | scheduled actions (`TIMER_AFTER`/`EVERY`) + a `COOLDOWN` rate limiter |
| [`video`](docs/en/module-video.md) | play videos (MP4/H.264), every frame an `IMAGE` |
| [`tween`](docs/en/module-tween.md) | interpolate values smoothly, 19 easings |
| [`curves`](docs/en/module-curves.md) | Bézier, Catmull-Rom, Hermite, smoothstep — pure functions |
| [`astar`](docs/en/module-astar.md) | A* pathfinding on a tile grid |
| [`ecs`](docs/en/module-ecs.md) | entity-component-system with bulk operations for hot loops |

**Physics and maths**

| Module | What for |
|---|---|
| [`physics`](docs/en/module-physics.md) | pure collision maths: box/circle/ray/segment/polygon, no state |
| [`physics2d`](docs/en/module-physics2d.md) | **real** 2D rigid bodies (Rapier2D): gravity, stacking, throwing, rolling — [demo](examples/112_physics2d.dh) |
| [`physics3d`](docs/en/module-physics3d.md) | the same in 3D (Rapier3D) — [demo](examples/107_physics3d.dh) |
| [`vec2`](docs/en/module-vec2.md) | 2D vector with operator overloading, immutable |
| [`m3d`](docs/en/module-m3d.md) | VEC3/VEC4/QUAT/MAT4, quaternions, matrices; GPU instancing via `MODEL_INSTANCED` |

**Graphics and sound**

| Module | What for |
|---|---|
| `g3d` | 3D: camera, models (OBJ/GLTF), skeletal animation, PBR, HDR IBL, shadows, normal maps, picking — see [graphics built-ins](docs/en/builtins-grafik.md) |
| [`particles`](docs/en/module-particles.md) | particle emitters with gravity, colour gradient over lifetime, five render modes |
| [`imgfx`](docs/en/module-imgfx.md) | scale, rotate, flip, tint images — including a crisp mode for pixel art |
| SVG | `LOADIMAGE("logo.svg")`, `IMAGE_FROM_SVG` — drawn at any size, an SVG is rasterised again and stays sharp; fonts too are baked at the size they appear — see [graphics built-ins](docs/en/builtins-grafik.md) |
| [`g3d`](docs/en/module-g3d.md) | 3D: camera, primitives, models, skeletal animation, lights, shadows, PBR |
| [`audio`](docs/en/module-audio.md) | on **Kira**: channels, buses, real-time effects (filter/reverb/delay/distortion/compressor/EQ), synthesis, sampler, `.mod`/`.xm` playback, seeking through music (`AUDIO_MUSIC_SEEK`), spatial audio, sample-accurate clock. [Modulators](docs/en/module-audio-modulatoren.md) keep running on the audio thread even when the frame rate drops |

**User interface**

| Module | What for |
|---|---|
| [`gui`](docs/en/module-gui.md) | 34 retained-mode widget kinds — including a **professional table** (sort, filter, frozen and reorderable columns, edit cells in place). Glass themes, toggles, knobs, 9-slice skins. [All widgets](examples/156_gui_alle_widgets.dh) · [table](examples/157_gui_tabelle.dh) · [against SQLite](examples/158_gui_tabelle_sqlite.dh) |
| [`ui`](docs/en/module-ui.md) | the same in immediate mode: nothing to set up, redrawn every frame |
| [`chart`](docs/en/module-chart.md) | six chart kinds (pie, bar, line, gauge, bar gauge, LED chain), four themes, mouse interaction — [demo](examples/154_chart.dh) |

**Data**

| Module | What for |
|---|---|
| [`json`](docs/en/module-json.md) | read/write JSON, path access (`"user.name"`, `"items.0"`) |
| [`db`](docs/en/module-db.md) | SQLite, PostgreSQL and MySQL with `?` placeholders and transactions -- `DB_OPEN` picks by target |
| [`regex`](docs/en/module-regex.md) | match, replace, split |
| [`tiled`](docs/en/module-tiled.md) | load maps from the Tiled editor, including objects and properties |
| [`tile_collide`](docs/en/module-tile-collide.md) | box against tilemap, axis by axis — classic platformer physics |
| [`cloud`](docs/en/module-cloud.md) | cloud save and leaderboard against the bundled server [`cloudserver/`](cloudserver/README.md) |
| [`ini`](docs/en/module-ini.md) | settings files a human can edit — read as a `MAP` |
| [`xml`](docs/en/module-xml.md) | read XML from other systems, with path navigation |
| [`geld`](docs/en/module-geld.md) | money as its own value: exact, not mixable with numbers, splits without losing cents |
| [`zeit`](docs/en/module-zeit.md) | calculating with date and time: differences, weekdays, calendar weeks, time zones, formatting |

**Handing something over**

| Module | What for |
|---|---|
| [`pdf`](docs/en/module-pdf.md) | print-ready pages: invoice, delivery note, report, label — set in millimetres, fonts embedded, Unicode |
| [`xlsx`](docs/en/module-xlsx.md) | reports as an Excel workbook: several sheets, bold header row, number and date formats |
| [`smtp`](docs/en/module-smtp.md) | send the report by e-mail: text and HTML, attachments, STARTTLS/TLS |

**Network, hardware, making**

| Module | What for |
|---|---|
| [`net`](docs/en/module-net.md) | TCP and UDP, non-blocking by default — won't freeze your game loop |
| [`html`](docs/en/module-html.md) | HTTP GET/POST, background downloads with progress, HTML scraping |
| [`httpd`](docs/en/module-httpd.md) | the other direction: a small web server driven by the main loop — a control panel on the home network |
| [`mqtt`](docs/en/module-mqtt.md) | the IoT world's pub/sub protocol — the way to reach an ESP32 **over Wi-Fi**; QoS 0/1, TLS (`mqtts://`) |
| [`websocket`](docs/en/module-websocket.md), [`osc`](docs/en/module-osc.md), [`mdns`](docs/en/module-mdns.md) | WebSocket client and server, Open Sound Control (TouchOSC, Pure Data), and finding devices as `esp32.local` -- or announcing your own program there |
| [`modbus`](docs/en/module-modbus.md) | Modbus TCP and RTU (RS-485, or RTU over the network): electricity meters, inverters, heating controllers, PLCs |
| [`hotplug`](docs/en/module-hotplug.md) | be told when a serial port, MIDI device or USB HID device is plugged in or unplugged |
| [`firmata`](docs/en/module-firmata.md) | drive Arduino/ESP32 pins, servos, I2C devices and stepper motors directly, over USB or WiFi (`tcp:host:port`), no sketch of your own needed |
| [`gpio`, `i2c`, `spi`](docs/en/module-pins.md) | the Raspberry Pi's own pins (and those of any Linux board): GPIO with edge events, I2C sensors, SPI chips -- through the kernel's interfaces, so it works on Pi 3, 4 and 5 |
| [Microphone](docs/en/module-mikrofon.md) (`MIC_*`) | level, pitch, spectrum and recording from the computer's input -- a tuner or a voice-controlled game |
| [`webcam`](docs/en/module-webcam.md) | pictures from a camera into an `IMAGE` (V4L2, Media Foundation, AVFoundation) -- a mirror, a motion detector, a photo booth |
| [`serial`](docs/en/module-serial.md) | raw COM connection for your own protocols, tells which board is on which port — and in the IDE a **serial monitor with a plotter** (Alt+4) |
| [`usb`](docs/en/module-usb.md) | USB HID: maker boards, programmers, custom controllers |
| [`midi`](docs/en/module-midi.md) | read notes from a connected instrument and send some out; follow or send MIDI clock; read, write and play `.mid` files |
| [`bt`](docs/en/module-bt.md) | Bluetooth Low Energy: scan, connect, read/write characteristics, receive notifications |
| [`wifi`](docs/en/module-wifi.md) | scan networks, connect, signal strength |

A ready-made sketch skeleton for the board lives in **[esp32/](esp32/README.md)**.

### Tracker

The multi-track music editor [`examples/190_tracker.dh`](docs/en/tracker.md) — a
tracker in the tradition of ProTracker and FastTracker, written in Drachenhauch
itself.

| | |
|---|---|
| Tracks | patterns of 1–64 rows across 4–32 channels, the last one is the drum channel; an order list arranges them into a song |
| Instruments | 18 ready-made ones with envelope, vibrato and detune, all editable; every note may bring its own instrument |
| Editing | volume, portamento and effect per note; block selection with copy, transpose, interpolate; mute/solo and a mixer fader per channel; undo across the whole song |
| Playback | on an audio clock, not frame-driven — sixteenths stay in time even when the frame rate wobbles |
| Output | song JSON (the same as the former Qt version's), WAV with stereo and Amiga panning, DH code as a standalone player |

### Web playground

`dhrt` runs as WebAssembly in the browser — not a cut-down version, the same
runtime. Type source into the text area, hit run. Details in
[docs/en/web-playground.md](docs/en/web-playground.md).

| What runs in the browser | How |
|---|---|
| Compiling | dhrt compiles the source **in the browser itself** — no Pyodide, no server |
| Console and graphics | both at once; the render loop yields once per frame (ASYNCIFY) so `WHILE … FLIP() … WEND` doesn't freeze the tab |
| Sound | a custom Kira backend feeds the finished mix into OpenAL buffers, which emscripten maps onto WebAudio; the queue paces itself in real time. Browsers only allow sound after the first click |
| 3D | WebGL 2 — its GLSL ES 3.00 is identical to the desktop GLSL except for the header. PBR, HDR IBL, skybox, shadows, instancing and post-processing are all verified in the browser |
| Files | an `assets/` folder next to the `.dh` ships along as `dhrt.data` — images, fonts and music load from the same paths as on the desktop |
| Shareable links | the source lives in the URL hash: opening a link means seeing it **and** running it |

Built with `rust/build_wasm.py`; the harness lives in `web/`.

## Examples

`examples/` contains over 200 examples and a set of benchmarks, from "Hello World" to a complete mini game:

| File | Shows |
|---|---|
| `01_hello.dh` … `09_shapes.dh` | language basics |
| `10_pong.dh`, `22_tetris.dh`, `23_platformer.dh` | complete games |
| `24_json.dh` … `33_ui.dh` | every module with a demo |
| `32_coinquest.dh` | mini game combining modules + SELECT CASE |
| `49_pong_scene.dh` | Pong, structured with `scene` + `save` (highscore) |
| `50_enum.dh` | ENUM in compact and block form |
| `51_astar.dh` | A* pathfinding with an ASCII render |
| `52_named_args.dh` | named arguments in SUB/FUNCTION/NEW and built-in commands |
| `73_ecs_bullets.dh` | ECS with a per-entity loop (classic pattern) |
| `75_preloader.dh` | `LOAD_ASSETS` — every image/sound from one manifest |
| `76_layers_atlas.dh` | Z-layers + sprite atlas: 600 tiles from one atlas, composited in z-order |
| `77_tiled_platformer.dh` | **mini platformer**: Tiled level + atlas + tile collision + Z-layers + input mapping |
| `98_coroutines.dh` | **coroutines/`YIELD`**: generators, `FOR EACH` drain, send/return dialog, `CORO_RESULT`, method coroutine |
| `154_chart.dh` | **charts**: all six kinds, themes, mouse interaction |
| `svg_zoom.dh`, `svg_gui.dh`, `svg_datei/main.dh` | **SVG** — enlarged next to a pixel copy, as icon and image in the gui, from a file in a resizable window; plus the Studio project `svg_studio/` |
| `156_gui_alle_widgets.dh` | **22 GUI widgets** in one fullscreen application, each with a real job |
| `222_gui_gesamtschau.dh` | **the gui in a tour**: ten stations over a moving background -- glass, animations from the stylesheet, colour emoji, a table with a million rows, live stylesheet, right to left, frugal idle and the built-in accessibility check |
| [Glutfaden](https://github.com/HasoSchno70/Glutfaden) | **Glutfaden** — the cross-stitch editor PySticky in Drachenhauch, with GTK 3 through foreign libraries: part and back stitches, layers, image import, PDF/HTML/OXS export, printing (its own repository since 2026-11) |
| [Funkenflug](https://github.com/HasoSchno70/Funkenflug) | **Funkenflug** — a schematic editor with GTK 3: hierarchy and buses, ERC, netlist/SPICE, simulation with ngspice, perfboard layout with Gerber and 3D preview, KiCad import (its own repository) |
| [Kühlschrank](https://github.com/HasoSchno70/Kuehlschrank-Drachenhauch) | **Fridge manager** — a Drachenhauch Studio project with 13 windows, SQLite, reports, charts and barcode lookup (its own repository) |
| `nachtflug/main.dh` | **Nachtflug** — a demo: three minutes of uplifting trance in stereo (supersaw, piano, a formant choir, trance gate, a voice from speech synthesis), fully synthesised, on an audio clock; plus an ocean with aurora, a low flight, a light tunnel and a star nebula from fragment shaders and a galaxy of 2,600 light trails |
| `lichterglanz/main.dh` | **Lichterglanz** — a Christmas demo: an Advent wreath leads through four chapters (a snowy half-timbered village, a Christmas market with a carousel turning on the audio clock, a winter forest where frost flowers grow with the melody, a sleigh ride past the moon) to Christmas Eve, where the tree decorates itself note by note to "Silent Night"; festive electronic music on the "Carol of the Bells" motif, real six-armed snow crystals, and snow that piles up at the bottom |
| `tiefenlicht/main.dh` | **Tiefenlicht** — a demo: four and a half minutes of dreamy trance, every sample computed by a synthesizer written in Drachenhauch (supersaws, formant choir, piano, whale song, reverb, compressor), in eight parallel jobs; plus a journey from a moonlit sea down to jellyfish, a shoal of 5,000 fish that turns into a whale, and the whale leaping into the stars |
| `sandklang/main.dh` | **Sandklang** — a demo for headphones: four and a half minutes of techno with three voices circling your head (time delay, head shadow and Doppler are computed), and the three lights in the picture are exactly where you hear them; plus dunes, a canyon, a clockwork, 60,000 grains of sand forming figures on a vibrating plate, a crystal, a cathedral and a field of porcelain |
| `chip8/main.dh` | **CHIP-8 emulator** — all 35 instructions, an assembler and a game of its own, keypad by position, afterglow against flicker |
| `bastelzentrale/main.dh` | **maker control room** — serial monitor with plotter, Arduino over Firmata, MQTT, Modbus, microphone and MIDI clock, camera with motion detector, Raspberry Pi pins; every area runs without hardware on a demo source, plus a phone page (WebSocket, mDNS) and OSC |
| `karten/main.dh` | **map** — OpenStreetMap tiles loaded in the background and kept on disk, place search, GPX track with elevation profile, markers, save as image or PDF, print |
| `texteditor/main.dh` | **text editor** — tabs, find and replace, encoding and line endings kept on save |
| `fotos/main.dh` | **photo viewer with GTK 3** — overview, single view, rotation from camera data, slideshow |
| `157_gui_tabelle.dh`, `158_gui_tabelle_sqlite.dh` | **professional table** — sort, filter, edit cells; the second one against a real SQLite database |
| `159_esp32_bruecke.dh` | **connect an ESP32** — receive readings, send commands back (sketch in [esp32/](esp32/)) |
| `160_musik_seek.dh` | **Jumping through music** (`AUDIO_MUSIC_SEEK`) — clickable progress bar, ±10 s, and the buffered lead a jump has to play out first |
| `bench_ecs_movement_v2.dh` | ECS bulk API (`ECS_INTEGRATE_FLOAT`) — 40× faster than a per-entity loop |
| `bench_ecs_systems.dh` | bullet-hell pattern with 8 bulk systems per frame |

## Architecture

Pipeline: **source → preprocessor → lexer → parser → compiler → VM**; the VM compiles hot functions and loops to machine code while running (Cranelift, `DHRT_JIT=aus` turns it off) — **all inside `dhrt`** (Rust). `dhrt run file.dh` is a self-contained end-to-end run with no Python involved. Correctness is guarded by the **test collections** (`tests/pruef/*.dhtest`, one `dhrt run` per case) plus Rust `#[test]`s.

**One runtime: `dhrt`** (`rust/drachenhauch_runtime/`, Rust with raylib and Kira). What it covers:

| Area | Scope |
|---|---|
| Language | scalars, strings, arrays, maps, tuples, OOP (classes/methods/properties/operators), slicing, comprehensions, `TRY`/`THROW` and every pure built-in |
| Coroutines | `YIELD` via a frame snapshot instead of threads — safe on raylib's main thread, deterministic by construction, and works in a standalone `.exe` ([demo](examples/98_coroutines.dh)) |
| 2D | primitives, text, images, input; z-layers, sprite atlas, render targets, blend modes, procedural textures |
| 3D | camera + primitives ([demo](examples/82_3d_intro.dh)), OBJ/GLTF models, procedural meshes up to heightmap terrain, **skeletal animation** for rigged GLTF/IQM ([demo](examples/108_skeletal_anim.dh)), billboards, ray hits and mouse picking — on real surfaces, not just bounding volumes ([demo](examples/151_picking_flaechen.dh)) |
| Lighting | physically based (Cook-Torrance), up to 4 lights, `MODEL_PBR` for metalness and roughness ([demo](examples/95_pbr.dh)); emissive glow ([demo](examples/110_emissive_glow.dh)), PCF shadows ([demo](examples/93_shadows.dh)), normal maps ([demo](examples/94_normalmap.dh)), depth fog ([demo](examples/92_fog.dh)) and environment light — analytical ([demo](examples/96_ibl.dh)) as well as real HDR cubemap IBL ([demo](examples/99_ibl_hdr.dh)) |
| Sound | **Kira** on its own audio thread (replaced raylib audio on 2026-06-13): sounds, music, `.mod`/`.xm` through a pure-Rust player |
| Interface | `gui` with 34 retained-mode widget kinds (themes, dragging, z-order, focus, FUNCREF callbacks) and `ui` in immediate mode |
| Frame and loop | game loop (`DELTA`/`FPS`/`SETFPS`), GPU shaders and post-processing (`SHADER_LOAD`/`POSTFX`), TTF fonts ([demo](examples/87_ttf_fonts.dh)), gamepad |
| Recording input | `AUTOMATION_RECORD`/`PLAY` for attract mode, replayable bug reports and automated playtests ([docs](docs/en/automation.md), [demo](examples/153_automation.dh)) |
| Modules | **all of them** — including the formerly Python-only ones: `regex`, `tiled`, `tile_collide`, `controller`, extended `audio`; plus feature-gated `db` (rusqlite), `net`, `mqtt`, `html` (ureq) and the hardware side `serial`, `firmata`, `usb`, `wifi`, `bt` |
| Shipping | `dhrt --export file.dh` (or Ctrl+F6 in the IDE) bundles bytecode + `assets/` into a standalone `.exe`, with the smallest runtime that has every command the program calls (16 MB without a window, 35 MB for a game; `--voll` for the full one) |

Only the build script still needs Python. The heavier modules come in with
`build_runtime.py --hardware` or `--full` — **a build without those flags leaves
them out again**, which is the most common reason a hardware example suddenly
stops working. One showcase that exercises nearly all of it at once:
[examples/97_pbr_reactor.dh](examples/97_pbr_reactor.dh) — an audio-reactive ring
of chrome spheres with IBL, shadows, bloom and stereo techno. Plan and status in
[docs/rust-runtime.md](docs/en/rust-runtime.md).

`dhrt run file.dh` changes into the file's directory, so relative `IMPORT` and asset paths resolve. Debug entry points: `dhrt --tokens`/`--ast`/`--preprocess`/`--runsrc`. The **web playground** is the same runtime compiled to WebAssembly: `rust/build_wasm.py file.dh` produces `web/dhrt.{js,wasm}`, the render loop yields every frame (ASYNCIFY), and shareable links pack the source into the URL hash.

A tour of the source for contributors, with a glossary of the German words in the code: [docs/en/architektur.md](docs/en/architektur.md). The binding rules are in [CLAUDE.md](CLAUDE.md) (German); how it got there in [geschichte/](geschichte/) (German).

## Tests

```
rust/drachenhauch_runtime/target/release/dhrt test tests/pruef
```

Checks live in **test collections** (`tests/pruef/*.dhtest`, format in [docs/en/werkzeuge.md](docs/en/werkzeuge.md)): per case a program and its expected output, plus image probes, WAV probes, attached files, and real keyboard and mouse recordings for the tools and the IDE. Every case runs as its own `dhrt` process; whatever needs a window or sound skips itself when there is none. On top of that come Rust `#[test]`s (`cargo test` in `rust/drachenhauch_runtime`).

**CI** builds `dhrt` itself on every push and runs the collections on Windows (with graphics), Linux and macOS (without graphics); in addition, a `cargo check` on all three systems proves the Rust core compiles platform-independently. Until 2026-09-20 all of this ran through pytest — the Python tests were deleted along with the Python part, and whatever lasting thing they checked now lives in collections.

## License

Drachenhauch is licensed under either of

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option. Programs and games you write with Drachenhauch are yours: you may distribute and sell them, including the built-in `dhrt` runtime. Third-party parts keep their own licenses (Rust crates: `installer/lizenzen.dh` collects them; example assets: [examples/ASSET-CREDITS.md](examples/ASSET-CREDITS.md); fonts, intro videos and logo of runtime and IDE: [daten/HERKUNFT.md](daten/HERKUNFT.md)).
