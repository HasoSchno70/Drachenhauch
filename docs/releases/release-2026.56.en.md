# Drachenhauch 2026.56

*The notes for this version. It is the version **of modules of your own**:
whoever wants to extend Drachenhauch no longer needs a build of the runtime
of their own. A module in Rust (or C) becomes a library that `IMPORT`
loads; its commands behave like built-in ones. Added to that: a package
directory, an oldest version per package and the first real module, `qr`.
The designs are in `docs/intern/entwurf-pakete.md`,
`docs/intern/entwurf-module.md` and `docs/intern/entwurf-module-2.md`.*

## What changes for existing programs

* **Oldest version:** if the `paket.json` of a package says
  `"dhrt": ">= 2026.60"`, an older runtime no longer fetches it, and
  `IMPORT` of a file from the package is an error naming both numbers. A
  package without `"dhrt"` works as before.
* **`IMPORT "name"`** that hits neither a file nor a built-in module now
  also looks for a library `name.dll` / `libname.so` / `libname.dylib` (a
  module of your own) before reporting "file not found".
* **`IMPORT "x"` only takes a file:** a folder `x` next to the program
  aborted with "access denied" up to 2026.55 -- now the built-in or own
  module applies.

## New in this version

**Modules of your own in Rust** ([manual](../en/eigene-module.md))

* A library with the entry `dh_modul_v1`, built against the crate
  `rust/drachenhauch_modul` (a C interface, version `ABI` 2, plus a header
  for C). The compiler checks the commands against their signature, named
  arguments work, handles carry a type of their own (`DIM c AS COUNTER`,
  `TYPEOF`, `IS`) and report themselves after freeing like every built-in
  one.
* `IMPORT "name"` finds it next to the program, in `pakete/name/` (per
  system in the subfolder `windows-x86_64`, `linux-x86_64`,
  `linux-aarch64`, `macos-aarch64`), in the library paths and next to the
  runtime. A `.dhc` names its modules, `dhrt --export` puts the library
  next to the exe.
* Interface 2: **events** from any thread of the module
  (`MODULE_EVENT_NEXT`, `MODULE_EVENT_KIND$`, `MODULE_EVENT_DATA$`,
  `MODULE_EVENT_COUNT`), **arrays, MAPs and BUFFERs** across and back,
  **callbacks** into the program during a command (never in machine code),
  **help** for hover, F1 and completion with English messages, reading and
  writing **images**.
* `dhrt modul neu <name>` creates a module project: Cargo, `paket.json`,
  README and a workflow that builds the module through
  `.github/workflows/modul.yml` for Windows, Linux (x86_64, aarch64) and
  macOS and attaches it to a release. `dhrt modul plattform` names the
  subfolder of your own system.
* The interface falls under the [promises](../en/stabilitaet.md): a module
  that loads today loads with every later version.

**The module qr** -- create QR codes (`QR_NEW`), query them (`QR_SIZE`,
`QR_GET`), output them as PNG or SVG (`QR_SAVE_PNG`, `QR_SVG$`) and read
them from images (`QR_READ$`). It is attached to this release as
`drachenhauch-modul-qr.zip`:
`dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/v2026.56/drachenhauch-modul-qr.zip --als qr`.

**Packages**

* **Package directory:** `bibliotheken/verzeichnis.json`, on the website as
  the [package directory](https://hasoschno70.github.io/Drachenhauch/en/paketverzeichnis.html),
  and `dhrt paket suche [word ...]` (`--verzeichnis`,
  `DHRT_PAKETVERZEICHNIS`). Entries come by pull request or in the
  Discussions.
* **Oldest version** `"dhrt": ">= …"` in the `paket.json` of a package (see
  above).

## Under the hood

**Numbers.** 2947 commands (2943) in 57 modules,
237 examples at the top level of `examples/`,
**6582 cases in 546 test collections** (6567 in
544) and 846 Rust test functions (832).

* A command of a module that calls Drachenhauch code (a `FUNCREF`
  parameter in its signature) never gets into a machine-code region -- the
  callback sees the globals as the program has them.
* The caches of the command index stay frozen; the few places that ask it
  (argument count, parameters, handle kinds, types, call form, hover) also
  ask the registry of modules.
* The pixels of an image are reached in one place
  (`Graphics::image_punkte_zugriff`); the canvas (`IMAGE_FILL_RECT` & co.)
  now goes through it too.

## What remains open

* A package with a module of its own brings built libraries; `dhrt paket
  hole` builds nothing. The Linux libraries need a glibc about as recent as
  that of GitHub's Ubuntu runners.
* So far the package directory knows the three libraries of this
  repository and `qr`.
* The macOS package is not notarized, the Windows installer is not signed
  (SmartScreen warns when downloading).
