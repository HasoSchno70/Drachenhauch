# Modules of your own in Rust

A module of your own brings commands that behave like built-in ones,
without rebuilding dhrt: a dynamic library that `IMPORT "name"` loads. The
compiler checks their arguments against the signature, named arguments
work, their handles carry a type of their own, and a freed handle reports
itself with the same sentence as every built-in one.

For a single C function, `DECLARE … LIB` is still enough
([ffi.md](ffi.md)). A module pays off when a library manages things
(connections, devices, documents) or several programs are to use it.

## Starting a module

```bash
dhrt modul neu wetter
```

creates the folder `wetter/`: a Cargo project with two example commands
(`WETTER_ADD`, `WETTER_HELLO$`), a `paket.json` with the version of this
runtime, a `README.md` and the workflow `.github/workflows/bauen.yml`,
which builds the module for every system (see below). The interface comes
as a git dependency with the tag of this version. Then
`cargo build --release` in `wetter/`, put the library next to the program,
done.

## A module in ten minutes

```toml
# Cargo.toml
[package]
name = "counter"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
drachenhauch_modul = { git = "https://github.com/HasoSchno70/Drachenhauch", tag = "v2026.56" }
```

```rust
// src/lib.rs
use drachenhauch_modul::{art, befehl, modul, Fehler, Ruf};

struct Zaehler { wert: i64 }
const COUNTER: u32 = 0;   // die Stelle in arten: [...] unten

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let start = r.ganz_oder(0, 0)?;
    r.gib_handle(COUNTER, Box::new(Zaehler { wert: start }));
    Ok(())
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let schritt = r.ganz_oder(1, 1)?;
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    z.wert = z.wert.checked_add(schritt).ok_or_else(|| r.fehler("der Zaehler laeuft ueber"))?;
    r.gib_ganz(z.wert);
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, COUNTER)?;
    Ok(())
}

modul!("counter",
    befehle: [
        befehl!("COUNTER_NEW", "COUNTER_NEW(start: INTEGER = 0) AS COUNTER", neu),
        befehl!("COUNTER_ADD", "COUNTER_ADD(counter: COUNTER, step: INTEGER = 1) AS INTEGER", add),
        befehl!("COUNTER_FREE", "COUNTER_FREE(counter: COUNTER)", free),
    ],
    arten: [art!("COUNTER", "COUNTER_FREE", Zaehler)]);
```

`cargo build --release` puts `counter.dll` (Windows), `libcounter.so`
(Linux) or `libcounter.dylib` (macOS) into `target/release/`. Placed next
to the program:

```basic
IMPORT "counter"
DIM c AS COUNTER = COUNTER_NEW(10)
PRINT COUNTER_ADD(c, step: 5)     ' 15
PRINT TYPEOF(c)                   ' COUNTER
COUNTER_FREE(c)
```

The whole example with more commands (FLOAT, text, BOOLEAN) is in
[`rust/drachenhauch_modul/examples/counter.rs`](../../rust/drachenhauch_modul/examples/counter.rs).
The names in the crate are German (`Ruf` = call, `ganz` = whole number,
`gib_*` = give, `fehler` = error, `befehl` = command, `art` = kind).

## Rules

| What | Rule |
|---|---|
| Module name | lower case, as in the `IMPORT`; not the name of a built-in module (that always wins) |
| Commands | upper case, starting with the module name and `_` (`COUNTER_ADD`); a text command may end in `$`; no name of a built-in command |
| Signature | as in the command index: `NAME(a: TYPE, b: TYPE = default) AS TYPE`; optional parameters with `[...]` or a default. From it the compiler checks the argument count and knows the names for named arguments |
| Handle kinds | a type name in capitals (`COUNTER`), the command that frees it, and the Rust type behind it |
| Errors | `r.fehler("...")` -- the runtime puts `NAME: ` in front; a wrong type through `r.ganz(i)` & co. reads as with every command, `NAME: expected INTEGER (argument 1), got STRING` |
| Panic | becomes the error `NAME: Panik im Modul: ...` (the crate writes it in German), the program can catch it with `TRY` |

## Arguments and result

| Read | Takes |
|---|---|
| `r.ganz(i)` / `r.ganz_oder(i, vorgabe)` | INTEGER |
| `r.zahl(i)` | INTEGER or FLOAT |
| `r.schalter(i)` | BOOLEAN |
| `r.text(i)` | STRING |
| `r.handle::<T>(i, art)` | a handle of this kind |
| `r.anzahl()` | how many arguments came (missing optional ones do not come) |

A value goes back with `r.gib_ganz`, `gib_zahl`, `gib_bool`, `gib_text`
or `gib_handle(art, Box::new(thing))`; without `gib_*` the command returns
nothing. Arrays and MAPs cross over from interface 2 on; mixed and nested
values, tuples and runtime values (VEC2, images) from interface 4 on
(below).

## Handles

`gib_handle` hands the thing to the runtime; it assigns the number and
remembers the type. `r.handle(i, art)` gets it back and reports by itself
what does not fit: a number that never existed ("invalid COUNTER handle
7"), a freed one ("the COUNTER handle 0 was released with COUNTER_FREE") or
a handle of another type. `r.handle_frei(i, art)` frees it (twice is
silent) and calls `drop` of the Rust type.

## Interface 2: events, arrays, callbacks, help, images

What a module with `modul!(..., abi: 2)` can do in addition. A runtime with
interface 2 also loads every module for 1; a module for 2 does not load in
an older one and says so with both numbers.

| What | In the module | In the program |
|---|---|---|
| Events from any thread | `let m = r.melder("name")?;` then `m.melden("tick", "1")` | `MODULE_EVENT_NEXT("name")`, `MODULE_EVENT_KIND$()`, `MODULE_EVENT_DATA$()`, `MODULE_EVENT_COUNT("name")` |
| Reading arrays, MAPs, bytes | `r.feld(i)`, `r.map(i)`, `r.bytes(i)` (values as `Wert`) | an `ARRAY`, a `MAP`, a `BUFFER` as argument |
| Returning arrays, MAPs, bytes | `r.gib_feld(typ::INTEGER, &werte)`, `r.gib_map(...)`, `r.gib_bytes(...)` | `DIM s AS ARRAY OF INTEGER = ...` |
| Callbacks | `r.rufe(i, &[Wert::Ganz(5)])` -- the signature names the parameter `fn: FUNCREF` | a function, a lambda or a bound method as argument |
| Help in the editor | `doku!(befehle: [("NAME", "deutsch", "english")], meldungen: [...])` | hover, F1 and completion know the command |
| English messages | `doku!(..., meldungen: [("deutsche Vorlage {}", "english {}")])` | in English under `DHRT_LANG=en`; in `CATCH` it stays German like every message, `ERROR_MESSAGE$(e)` shows it in English |
| Images | `r.bild(i)` (an RGBA copy as `Bild`), `r.bild_setzen(i, &rgba)`, `r.gib_bild(&bild)` | an `IMAGE` as argument or result (`AS IMAGE`); without graphics an error like every image command |

```basic
IMPORT "counter"
COUNTER_TICKER(5, ms: 10)
DIM fertig AS BOOLEAN = FALSE
WHILE NOT fertig
    IF MODULE_EVENT_NEXT("counter") THEN
        IF MODULE_EVENT_KIND$() = "fertig" THEN fertig = TRUE ELSE PRINT MODULE_EVENT_DATA$()
    ELSE
        SLEEP(10)
    END IF
WEND
DIM c AS COUNTER = COUNTER_NEW(20)
PRINT COUNTER_APPLY(c, FUNCTION(x) x * 2)
```

* **Events:** the queue holds 10,000 per module; if it overflows, the
  oldest one is dropped, and `MODULE_EVENT_NEXT` first returns an event
  `lost` with the number. No Drachenhauch code runs in the module's thread.
  If the program waits for input in `FLIP` (`WINDOW_WAIT_EVENTS`), every
  event wakes it -- it sees the event in the next frame, not only after
  the timeout. `m.wecken()` (a report with an empty kind, from dhrt
  2026.57) only wakes and queues nothing: for a module whose work is
  picked up by its next command in the program's thread (the modules
  `gtk` and `gtk4` wake this way when GLib has something to do).
* **Callbacks** only work while your own command runs, and in its thread.
  A command with a `FUNCREF` parameter never runs as machine code -- the
  callback sees the globals as the program has them right now. An error in
  the function comes back as an error of the command.
* **Arrays** returned have a fixed element type (`INTEGER`, `FLOAT`,
  `BOOLEAN`, `STRING`), like every array in Drachenhauch.

The example `counter` shows all of it (`COUNTER_TICKER`, `COUNTER_SUM`,
`COUNTER_STEPS`, `COUNTER_INFO`, `COUNTER_KEYS$`, `COUNTER_REVERSE`,
`COUNTER_APPLY`, `COUNTER_CALL`, `COUNTER_INVERT`, `COUNTER_GRADIENT`).
An image is read and written as a copy; after writing, the graphics upload
it again at the next `FLIP`. The design is in
[intern/entwurf-module-2.md](../intern/entwurf-module-2.md) (German).

## Interface 3: holding functions, handle numbers

What a module with `modul!(..., abi: 3)` can do in addition (from dhrt
2026.58). A runtime with 3 also loads modules for 1 and 2.

| What | In the module | In the program |
|---|---|---|
| Holding a function | `let f = r.halte(i)?;` (parameter `fn: FUNCREF`), later `f.loslassen()` | a function, a lambda or a bound method, for example for an observer |
| Calling a held function | `r.rufe_gehalten(f, &[Wert::Ganz(5)])` -- the command is listed in `ruft_code!` | the function runs during a command of the module |
| Calling from foreign code | `mit_ruf(\|r\| r.rufe_gehalten(f, &args))` -- the innermost running command | a signal in the middle of `GTK_ITERATE` |
| Creating a handle without returning it | `let nr = r.handle_anlegen(art, Box::new(ding))?;` | several handles from one command (as numbers in an array) |
| Returning an existing handle | `r.gib_handle_nr(art, nr)` | `DIM l AS COUNTER = COUNTER_LAST()` |
| The number of a thing | `r.handle_suchen(art, zeiger)` (`None` = none) | -- |
| A handle to a function | `Wert::Handle(art, nr)` in `rufe`/`rufe_gehalten` | arrives as a handle of its type (`TYPEOF`, `IS`) |

```basic
IMPORT "counter"
SUB zeigen(c AS COUNTER, stand AS INTEGER)
    PRINT TYPEOF(c); " steht auf "; stand
END SUB
DIM c AS COUNTER = COUNTER_NEW(0)
COUNTER_WATCH(c, zeigen)
COUNTER_ADD(c, step: 5)
COUNTER_UNWATCH(c)
```

* **Whoever calls says so.** A command that calls Drachenhauch code never
  runs as machine code (the callback would otherwise see globals that the
  machine code holds in registers). The runtime sees a parameter
  `fn: FUNCREF` by itself; a command that calls a **held** function often
  has none (`COUNTER_ADD`, `GTK_ITERATE`) and is therefore listed in
  `ruft_code!["COUNTER_ADD"]`. A command that calls with neither is an
  error naming it -- a forgotten entry shows on the first run.
* **Held functions live in the program's thread.** Calling only works
  during a command of the module; letting go works from any thread (from a
  foreign one it is queued and done before the next command) -- typically
  in `Drop` of the thing behind a handle. Letting go twice is silent; a
  number is never handed out again.
* **Nesting** is allowed: a callback may call commands of the same module,
  even the one that is calling, and may even free its own counter. Every
  command has its own call; the module uses **only the innermost** one --
  touching an outer one while an inner one runs is an error. So drop every
  reference to your own things before the callback (copy values out); the
  callback may change them.
* What the module **receives** is still a number (`INTEGER`) -- a handle
  too. Only what it passes to a function can be `Wert::Handle`.
* **After an error the command calls nothing more.** Once a callback has
  failed, its error is the command's; every further `rufe` or
  `rufe_gehalten` of the same command returns `Err` without calling -- a
  foreign library that keeps sending signals does not overwrite the first
  error.

The example `counter` shows all of it (`COUNTER_WATCH`, `COUNTER_UNWATCH`,
`COUNTER_PAIR`, `COUNTER_LAST`); the modules `gtk` and `gtk4` use it for
real (`GTK_CONNECT` with a function). The design is in
[intern/entwurf-module-3.md](../intern/entwurf-module-3.md) (German).

## Interface 4: runtime commands, values of every kind

What a module with `modul!(..., abi: 4)` can do on top (from version
2026.60 on). A runtime with 4 also loads modules for 1 to 3. A module
that needs a built-in command or a new kind of value no longer needs a new
version of the runtime.

| What | In the module | In the program |
|---|---|---|
| Calling a built-in command | `let v = r.laufzeit("VEC2_NEW", &[Wert::Zahl(1.0), Wert::Zahl(2.0)])?;` | -- the command runs as if the program had called it |
| Reading an argument of any kind | `let w = r.wert(i)?;` -- simple values directly, everything else as `Wert::Verweis` (`v.art()`: `ARRAY`, `MAP`, `TUPLE`, `VEC2`, `IMAGE` ...) | an array, a MAP, a tuple, an object, a VEC2 |
| Looking inside | `r.elemente(&w)?` (array, tuple, values of a MAP), `r.eintraege(&w)?` (MAP with keys) | nested as well |
| Building values | `r.feld_bauen(&[...])`, `r.map_bauen(&[("name".into(), w)])`, `r.tupel_bauen(&[...])` -- elements may be references themselves | mixed: `ARRAY OF ANY`, `MAP OF ANY` |
| Returning a value | `r.gib(&w)` -- a reference too: the program gets the value unchanged | `DIM p AS VEC2 = COUNTER_VEC(c)`, `(n, feld, m) = COUNTER_REPORT(c)` |
| Holding a value beyond the command | `let g = r.halte_wert(&w)?;`, later `r.hole(&g)?`, `g.loslassen()` | -- |

```basic
IMPORT "counter"
IMPORT "vec2"
DIM c AS COUNTER = COUNTER_NEW(3)
DIM p AS VEC2 = COUNTER_VEC(c)          ' baut das Modul mit VEC2_NEW
PRINT p.x; " "; p.y                      ' 3 6
PRINT COUNTER_RUN("UPPER$", ["abc"])     ' ABC -- jeder eingebaute Befehl
DIM n AS INTEGER
DIM feld AS ARRAY OF ANY
DIM m AS MAP OF ANY
(n, feld, m) = COUNTER_REPORT(c)         ' Tupel aus Zahl, gemischtem Feld, MAP
PRINT feld[2]; " "; MAP_GET(m, "name")    ' drei zaehler
```

* **References live for the call.** Every argument and every value built
  is a reference for the module that ends with the command. A module that
  needs a value longer holds it (`halte_wert`) and releases it like a held
  function -- from a foreign thread too.
* **Who calls says so -- here as well.** If the module calls, through
  `laufzeit`, a command that runs Drachenhauch code (with a function as an
  argument, `GUI_UPDATE`, `TIMER_UPDATE` or a module command listed in
  `ruft_code!`), its own command needs a parameter `AS FUNCREF` or an entry
  in `ruft_code!`; otherwise that is an error naming it.
* A command that does not exist is reported with the most similar name
  (`COUNTER_RUN: the module calls the command ABZ, which does not exist.
  Did you mean ABS?`); errors of the command come back as errors of the
  module (`r.laufzeit(...)?`).
* A `match` over `Wert` in a module of your own needs an arm `_ =>` (or
  `Wert::Verweis(_)`) once it takes the crate with interface 4.
* In C (`drachenhauch_modul.h`) the functions are `befehl_rufen`,
  `gib_wert`, `wert_feld`, `wert_map`, `wert_tupel`, `wert_element`,
  `wert_schluessel`, `wert_halten` and `wert_holen`; the reference is in
  `DhArg._frei`.

The example `counter` shows all of it (`COUNTER_RUN`, `COUNTER_VEC`,
`COUNTER_REPORT`, `COUNTER_LEAVES`, `COUNTER_KEEP`, `COUNTER_TAKE`).

## Where the library lies

`IMPORT "counter"` searches, when there is neither a file `counter` nor a
built-in module, in this order:

1. next to the importing file,
2. in `pakete/counter/` from there upwards (a package, see
   [pakete.md](pakete.md)),
3. in the library paths (`DHRT_PATH`, `~/.drachenhauch/bibliothek`),
   directly or in `counter/`,
4. next to the runtime.

In each of these folders first in the subfolder for this system
(`windows-x86_64`, `linux-x86_64`, `linux-aarch64`, `macos-aarch64`), then
directly in it. This way a package brings the libraries for every system;
`dhrt modul plattform` names the subfolder of your own.

`dhrt modul liste [folder]` shows what `IMPORT` finds from a folder (with
`--json` for tools), in the IDE the menu **Modules** does. `dhrt modul
ordner` names the folder in your home folder: every program finds a module
unpacked there.

A folder of the same name next to the program (the Cargo project
`counter/`) does not get in the way: `IMPORT` only takes files.

`MODULE_AVAILABLE("counter")` says TRUE if the module is loaded or
`IMPORT` would find it in these places from the program's folder --
without loading it. This way a program that does without the module asks
before it starts another one that imports it (`WINDOW_OPEN`; 199 and its
“typeset” window).

`dhrt --check`, the language server and the IDE load the module at the
IMPORT in the same way. `dhrt --export` puts the library next to the exe,
and a `.dhc` names its modules and loads them before the run (next to the
runtime or in the working folder).

## Supplements

If a module needs files next to itself -- a foreign runtime such as GTK,
data, licence texts --, its `paket.json` names them under `"beilagen"`:

```json
{
  "name": "gtk4",
  "dhrt": ">= 2026.56",
  "beilagen": ["gtk4", "LIZENZEN.txt"]
}
```

The `paket.json` lies next to the library or, if the library sits in the
subfolder of its system, one level up. Each supplement is looked for next
to the library first, then next to the `paket.json`. `dhrt --export` puts
it under the same name next to the exe, where the library goes too; a
missing one is a note (the target computer then has to have it itself). A
supplement is a path downwards -- no absolute path, no `..`. Where the
module looks for it at run time is its own decision (its own folder comes
from `GetModuleHandleExW` or `dladdr`); so that development and export
behave alike, it looks next to itself and, inside the subfolder of its
system, one level up.

## As a package for every system

`dhrt paket hole` builds nothing -- whoever offers a module includes the
libraries. The reusable workflow
[`.github/workflows/modul.yml`](../../.github/workflows/modul.yml) of this
repository does that: it builds on Windows, Linux (x86_64 and aarch64) and
macOS and packs a ZIP with `name/<system>/<library>`, `paket.json`, `README.md`
and the `.dh` files next to it (`IMPORT "name/file.dh"`). `dhrt modul neu` already creates the workflow that calls it
and attaches the ZIP to the release of a tag:

```bash
git tag v0.1.0
git push origin v0.1.0
```

Whoever uses the module:

```bash
dhrt paket hole https://github.com/nutzer/wetter/releases/download/v0.1.0/wetter.zip
```

It gets into the [package directory](pakete.md#the-package-directory) with
an entry in `bibliotheken/verzeichnis.json`. The Linux libraries are built
to run from glibc 2.39 on (Ubuntu 24.04, Debian 13, Fedora 40); the workflow
stops when one of them needs more.

## Publishing modules (without a version)

The modules in `rust/module/` of this repository come out one by one,
without a version of the runtime. A tag `modul-<name>-<n>` starts
[`.github/workflows/modul-release.yml`](../../.github/workflows/modul-release.yml):
it builds the module for every system, checks it and puts the ZIP on two
releases -- `modul-<name>-<n>` (this state, for good) and `modul-<name>`
(always the newest). Neither becomes "Latest"; that stays the version of
the runtime. Since 2026.62 the release of a version carries no modules --
until then it built each one again.

```bash
git tag modul-hop-2
git push origin modul-hop-2
```

The address of the newest state never changes; the package directory,
this manual and the `paket.json` of the examples point to it:

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-hop/drachenhauch-modul-hop.zip --als hop
```

The `--als hop` is needed: without it the package would be named after the ZIP,
would land in `pakete/drachenhauch-modul-hop`, and `IMPORT "hop"` would not
find it.

If a module needs more than its library, a script `beilagen.sh` next to its
`Cargo.toml` adds it: the build calls it on every system with the folder the
library is in (`rust/module/narrator` builds its speaking program this way).

If a new state needs a newer runtime (interface 4, say), the field
`"dhrt"` of its `paket.json` says so; `dhrt paket hole` turns a runtime
that is too old away with that version.

## The module qr

The first real module lives in
[`rust/module/qr`](../../rust/module/qr/README.md): create QR codes
(`QR_NEW`), query them (`QR_SIZE`, `QR_GET`), output them as PNG or SVG
(`QR_SAVE_PNG`, `QR_SVG$`) and read them from images (`QR_READ$`). The release `modul-qr` carries it as `drachenhauch-modul-qr.zip`; `dhrt
paket suche qr` names the command that fetches it.

```basic
IMPORT "qr"
DIM q AS QR = QR_NEW("https://hasoschno70.github.io/Drachenhauch/")
QR_SAVE_PNG(q, "code.png", scale: 8)
PRINT QR_READ$("code.png")
```

## The module gtk

[`rust/module/gtk`](../../rust/module/gtk/README.md) brings windows with GTK
3: boxes, grids and tabs, the usual widgets, menus with shortcuts, a message
dialog and the system file chooser, every GTK property
(`GTK_SET_PROPERTY`), user interfaces from Glade or Cambalache
(`GTK_BUILDER`) and CSS, plus a header bar, lists, toggle buttons with
icons and a text area with cursor, selection, tags and undo. Signals carry a tag: `GTK_MAIN` calls a function
of the program for each one, `GTK_ITERATE` turns them into events for a
loop of your own (also next to `SCREEN`). Instead of a tag, `GTK_CONNECT`
also takes a function: the signal calls it with the widget, in both loops
and in the middle of every command that raises it. The module loads GTK only at
start-up -- on Linux the system has it, on macOS Homebrew, on Windows it
lies in a folder next to the module (`gtk3/bin`, the supplement that
`--export` takes along) or in `DHRT_GTK_PATH`.
Examples: `examples/223_gtk_modul.dh`, `examples/224_gtk_notizen.dh`; what
GTK is worth next to the built-in gui is discussed in the (German)
[design](../intern/entwurf-modul-gtk.md).

```basic
IMPORT "gtk"
IF NOT GTK_INIT() THEN END
DIM f AS GTKWIDGET = GTK_WINDOW("Hallo", 320, 120)
DIM k AS GTKWIDGET = GTK_BUTTON("_Klick")
GTK_ADD(f, k)
GTK_CONNECT(k, "clicked", "knopf")
GTK_SHOW(f)
FUNCTION beiSignal(tag AS STRING, signal AS STRING) AS BOOLEAN
    PRINT tag; " "; signal
    RETURN FALSE
END FUNCTION
GTK_MAIN(beiSignal)
```

## The module gtk4

[`rust/module/gtk4`](../../rust/module/gtk4/README.md) is the same for GTK
4: the commands are those of `gtk` with the prefix `GTK4_` where both
behave alike. Different are the menus (a model with actions; the bar
belongs to a window) and the dialogs: they do not wait, the answer comes as
signal `response` and is read with `GTK4_RESULT$`; the forms with `$`
(`GTK4_MESSAGE$`, `GTK4_FILE_OPEN$`) wait, optionally with a timeout. User
interfaces from Cambalache load with their signals. Next to `SCREEN` the
module restores raylib's OpenGL context after every GTK command. On Linux
the package is `libgtk-4-1` (the dialogs need GTK 4.10), on Windows the
module takes the `bin` folder of a GTK 4 build from gvsbuild (`gtk4/bin`
next to the module, the supplement, or `DHRT_GTK4_PATH`). Examples:
`examples/225_gtk4_modul.dh`, `examples/226_gtk4_notizen.dh`; measurements
and the comparison with GTK 3 are in the (German)
[design](../intern/entwurf-modul-gtk4.md).

```basic
IMPORT "gtk4"
IF NOT GTK4_INIT() THEN END
DIM f AS GTK4WIDGET = GTK4_WINDOW("Hallo", 320, 120)
GTK4_MESSAGE(f, "Weiter?", "frage", "Ja|Nein")
FUNCTION beiSignal(tag AS STRING, signal AS STRING) AS BOOLEAN
    IF tag = "frage" THEN PRINT GTK4_RESULT$("frage")
    RETURN FALSE
END FUNCTION
GTK4_SHOW(f)
GTK4_MAIN(beiSignal)
```

## The module grid

Game boards for strategy and board games are in
[`rust/module/spielfeld`](../../rust/module/spielfeld/README.md): hex,
square and triangle grids with coordinates, pixels, path finding, movement
range and field of view -- a pure computing module without foreign crates.
Its manual is [Game boards: the grid module](modul-grid.md); the release `modul-grid` carries it as `drachenhauch-modul-grid.zip`.

## The module mapgen

Map generation is in
[`rust/module/mapgen`](../../rust/module/mapgen/README.md): islands,
continents, caves, regions, rivers and places from one seed, as layers in
the same order grid takes -- also a pure computing module. Its manual is
[Generating maps: the mapgen module](modul-mapgen.md); the release `modul-mapgen` carries it as `drachenhauch-modul-mapgen.zip`.

## The module wfc

Tile synthesis is in [`rust/module/wfc`](../../rust/module/wfc/README.md):
maps from tiles that fit their neighbours -- by edges (roads, rivers,
walls) or learned from a small sample, in the same order as grid and
mapgen. Its manual is [Tile synthesis: the wfc module](modul-wfc.md);
the release `modul-wfc` carries it as `drachenhauch-modul-wfc.zip`.

## The module story

Dialogues are in [`rust/module/story`](../../rust/module/story/README.md):
conversations from a small text file with nodes, answers, conditions,
variables and own commands, handed to the program event by event
(`STORY_NEXT`). Its manual is
[Dialogues and narration: the story module](modul-story.md); the release `modul-story` carries it as `drachenhauch-modul-story.zip`.

## The module behavior

Behavior trees are in
[`rust/module/behavior`](../../rust/module/behavior/README.md): rules for
guards, traders and animals from a small text file (sequences, selectors
by priority, decorators), computed tick by tick; the program carries out
the actions (`BEHAVIOR_TICK`, `BEHAVIOR_ACTION$`). Its manual is
[Behavior trees: the behavior module](modul-behavior.md); the release `modul-behavior` carries it as `drachenhauch-modul-behavior.zip`.

## The module score

Music engraving in
[`rust/module/score`](../../rust/module/score/README.md): a piece as note
text with chords, tuplets, articulation, slurs (also nested), grace notes,
changes of time, key and clef, repeats, segno, coda and D.C./D.S. and up to
16 staves of four voices each, also with beams, slurs and tuplets across
two staves, plus hairpins, chord symbols, fingering, trills, arpeggios,
octave lines, pedal, pickup measures, changes of tempo and texts,
tablature with guitar techniques, chord diagrams, cue notes, figured bass, free time and quarter
tones (`SCORE_NEW`,
`SCORE_ADD`, `SCORE_SET_STAFF`, `SCORE_SET_VOICE`), from MusicXML, ABC and
MIDI files (`SCORE_LOAD`) or pitch by pitch (`SCORE_ADD_NOTE`, `SCORE_ADD_CHORD`), laid
out by the rules of engraving (`SCORE_LAYOUT`) and returned as glyphs of
the built-in music font, lines and triangles (`SCORE_GLYPHS`,
`SCORE_LINES`, `SCORE_SHAPES`, words like "D.C. al Fine" in `SCORE_WORDS`),
plus the events to play (`SCORE_EVENTS`; fermatas hold, each instrument has its
volume and place, `SCORE_PART_SET_VOLUME`, `SCORE_PART_SET_PAN`) and which note sounds just now
(`SCORE_NOTES_PLAYING`, `SCORE_GLYPH_NOTES`);
`SCORE_SAVE` writes MusicXML for MuseScore and other programs, ABC, a MIDI file to
listen to or an SVG picture. An editor
asks which note is at a point of the layout and changes its pitches, marks
and slurs (`SCORE_NOTE_AT`, `SCORE_NOTE_RECT`, `SCORE_NOTE_SET_PITCHES`,
`SCORE_NOTE_SET_MARKS`, `SCORE_ADD_SLUR`) or what stands at a beat, from
the key to the chord symbol (`SCORE_BEAT_SET_MARKS`), takes hold of any sign where it
stands (`SCORE_MARK_AT`, `SCORE_MARK_SET_TEXT`, `SCORE_MARK_MOVE`), inserts and deletes notes
(`SCORE_NOTE_INSERT`, `SCORE_NOTE_DELETE`), whole measures too (`SCORE_MEASURE_INSERT`,
`SCORE_MEASURE_DELETE`, `SCORE_MEASURE_COPY`), copies passages (`SCORE_COPY$`,
`SCORE_PASTE`), reshapes them (`SCORE_TRANSFORM`: mirrored, backwards, other note
values), spreads chords over several staves and merges staves
(`SCORE_EXPLODE`, `SCORE_REDUCE`), makes a piano reduction
(`SCORE_PIANO_REDUCTION`), checks the score for notes outside the range of an
instrument and for consecutive fifths and octaves (`SCORE_CHECK`,
`SCORE_PART_SET_RANGE`), transposes everything (`SCORE_TRANSPOSE`) and takes steps back
(`SCORE_UNDO`). A program for practising gets the clicks of the metronome
(`SCORE_CLICKS`) and which note a played one hits (`SCORE_MATCH`), how punctual and how long it was
(`SCORE_MATCH_OFFSETS`). For a click
`SCORE_POINT` tells which beat and which pitch lie there. The module finds
chord symbols by itself (`SCORE_FIND_CHORDS`), plays them along
(`SCORE_CHORD_EVENTS`) and writes an accompaniment from them in six styles
(`SCORE_ACCOMPANY`). `SCORE_HARMONIZE` writes a second voice in
thirds, sixths or from the chords. `SCORE_FIND` finds a motif, exactly,
transposed or by its rhythm. If you like, the names of the notes stand below them,
and further verses below the song. A full score has several instruments with names, if
you like with brackets around groups and without empty staves;
`SCORE_PART_EXTRACT` turns one into a part of its own, for transposing
instruments as their player reads it; `SCORE_SET_WRITTEN` writes the whole
score that way, each instrument in its own key. Drums have a clef of their own
(`SCORE_STAFF_CLEF$`). Title,
composer, copyright and lyrics are part of the layout (`SCORE_SET_INFO`,
`SCORE_ADD_LYRICS`), `SCORE_LAYOUT` breaks onto pages,
`SCORE_GLYPH_OUTLINE` gives the outlines of the glyphs for a PDF, and
`SCORE_FROM_NOTES` writes played notes (from a keyboard) as
notation: quantized, with triplets, voices, staves, key and spelling.
The module computes, the program draws and plays -- how is shown by
[`examples/notensatz/main.dh`](../../examples/notensatz/main.dh). A whole
note editor with menu, toolbars, writing by mouse, keys or a MIDI keyboard, mixing, practising,
a page view and printing is
[`examples/notensatz/editor.dh`](../../examples/notensatz/editor.dh);
it speaks the language of the runtime, English or German
(`DH_NOTEN_SPRACHE=en` or `de` picks another), and the module's messages
come in both languages (`ERROR_MESSAGE$`). The release `modul-score` carries it as `drachenhauch-modul-score.zip` (`dhrt paket suche music`); to build it
yourself: `cargo build --release` in the module's folder.

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("time=3/4 key=G d5/4 g4/8 a b c5 | d5/4 g4 g |")
DIM hoehe AS FLOAT = SCORE_LAYOUT(s, 60)
DIM g AS ARRAY OF FLOAT = SCORE_GLYPHS(s)
```

## The module nav

Navigation in free 2D worlds is in
[`rust/module/nav`](../../rust/module/nav/README.md): a navmesh from the
outline and the obstacles (grown by the radius of the agents), the
strictly shortest path on it (`NAV_PATH`), lines of sight against the real
outlines, and agents that follow their path and avoid each other
(`NAV_AGENT_SET_TARGET`, `NAV_UPDATE`). Its manual is
[Navigation in free worlds: the nav module](modul-nav.md), the example
[`examples/gaststube`](../../examples/gaststube/LIESMICH.md); the release `modul-nav` carries it as `drachenhauch-modul-nav.zip`.

## The module glow

Light and shadow in 2D are in
[`rust/module/glow`](../../rust/module/glow/README.md): lamps and walls in
the handle, from them a light map as an image (`GLOW_RENDER`) that the
program lays over its scene with `BLEND_MODE("multiply")`, and the
brightness at any point (`GLOW_LEVEL`) -- a computing module that writes to
an `IMAGE`. Its manual is [Light and shadow in 2D: the glow
module](modul-glow.md), the example
[`examples/nachtmuseum`](../../examples/nachtmuseum/LIESMICH.md); the release `modul-glow` carries it as `drachenhauch-modul-glow.zip`.

## The module items

Items for games are in
[`rust/module/items`](../../rust/module/items/README.md): inventory with
slots and weight, equipment with conditions, loot tables with a fixed seed
and recipes, all from a text file (`ITEMS_LOAD`, `ITEMS_MOVE`,
`ITEMS_ROLL`, `ITEMS_CRAFT`). Its manual is
[Items: the items module](modul-items.md), the example
[`examples/kramladen`](../../examples/kramladen/LIESMICH.md); the release `modul-items` carries it as `drachenhauch-modul-items.zip`.

## The module hop

Platform games are in
[`rust/module/hop`](../../rust/module/hop/README.md): slopes, one-way floors,
moving platforms, ladders and water, hero and levels from a text file or
Tiled (`HOP_LEVEL_START`, `HOP_STEP`, `HOP_NEXT$`). Its manual is
[Platform games: the hop module](modul-hop.md), the example
[`examples/laternenwald`](../../examples/laternenwald/LIESMICH.md); the release `modul-hop` carries it as `drachenhauch-modul-hop.zip`.

## The module grammar

A grammar checker for German texts is in
[`rust/module/grammar`](../../rust/module/grammar/README.md): agreement,
cases, verbs, word order and common mix-ups, with suggestions
(`GRAMMAR_CHECK`, `GRAMMAR_SUGGESTIONS`) -- an example of a module that brings
its data along, here a dictionary of 0.9 MB inside the library. Its manual is
[Checking grammar: the grammar module](modul-grammar.md); the release
`modul-grammar` carries it as `drachenhauch-modul-grammar.zip`.

## The module audioenc

Sound as MP3 and Opus is written by
[`rust/module/audioenc`](../../rust/module/audioenc/README.md): piece by
piece with tags (`AUDIOENC_OPEN`, `AUDIOENC_WRITE`) or a WAV file at once
(`AUDIOENC_CONVERT`) -- an example of a module that builds C libraries along
(LAME with `cc`, libopus with cmake) and whose license file belongs in the
package, because LAME is under the LGPL. Its manual is
[Writing MP3 and Opus: the audioenc module](modul-audioenc.md); the release
`modul-audioenc` carries it as `drachenhauch-modul-audioenc.zip`.

## The module narrator

[`rust/module/narrator`](../../rust/module/narrator/README.md) reads aloud in
a voice that sounds almost human: it imitates a short recording
(`NARRATOR_SET_VOICE`, `NARRATOR_SPEAK`, `NARRATOR_TAKE`) -- an example of a
module that leaves the heavy work to a program of its own. That lies next to
it as a supplement, and if it crashes, the user's program does not notice.
The manual is [Reading aloud almost like a human: the narrator
module](modul-narrator.md); the release `modul-narrator` carries it as
`drachenhauch-modul-narrator.zip`.

## The module vault

[`rust/module/vault`](../../rust/module/vault/README.md) encrypts texts and
files behind a password (`VAULT_NEW`, `VAULT_WRITE`, `VAULT_READ$`) -- an
example of a module that wraps reviewed crates and wipes its key when the
handle is freed. Its manual is [Encrypted files: the vault
module](modul-vault.md); the release `modul-vault` carries it as
`drachenhauch-modul-vault.zip`.

## Security

A module is machine code and may do everything a program may do on the
computer, without the limits a Drachenhauch program has. Only load modules
whose source you know.

## Promise

The interface has a version of its own (`ABI` = 4; modules for 1 to 3 keep loading). A module that loads
today loads with every later version of dhrt ([stabilitaet.md](stabilitaet.md)).
The design with its decisions is in
[intern/entwurf-module.md](../intern/entwurf-module.md) (German).
