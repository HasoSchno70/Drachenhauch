# Drachenhauch 2026.62

*The notes for this version. A small version and the last one in the old
rhythm: photos stand upright, HEIC works on all three systems, named
arguments work on methods too, and `POLYGON` takes points. From 2027 a
stable version comes out once a quarter, with a weekly preview in
between.*

## What changes for existing programs

* **Photos stand upright by their EXIF orientation.** `LOADIMAGE`/
  `IMAGE_LOAD` and `IMAGE_FROM_BUFFER` turn and mirror a photo as its EXIF
  tag `orientation` says -- a portrait photo from a phone lay on its side
  up to 2026.61. Width and height are then swapped. A program that turned
  photos itself by `IMAGE_EXIF$(path, "orientation")` now turns them
  twice: drop that or call `IMAGE_SET_AUTO_ORIENT(FALSE)`. HEIC is the
  exception: Windows always turned it itself (by the `irot` box in the
  container); turning it by EXIF as well turns it twice.
* **The release page of a version no longer carries module zips.** Up to
  2026.61 the own modules (`drachenhauch-modul-*.zip`) were attached there
  once more. Their home is the `modul-<name>` releases with a fixed
  address, which the package index, the manual and the examples have
  pointed to since 2026.60; `dhrt paket hole` does not change.

## New in this version

**Photos upright** ([manual](../en/builtins-grafik.md#images)) --
`LOADIMAGE`, `IMAGE_LOAD` and `IMAGE_FROM_BUFFER` orient a photo by its
EXIF tag, all eight positions (turned and mirrored).
`IMAGE_SET_AUTO_ORIENT(on)` switches that off or on again for all
following loads, `IMAGE_GET_AUTO_ORIENT()` asks for the state.

**HEIC on macOS and Linux as well** ([manual](../en/builtins-grafik.md#images))
-- macOS reads it through ImageIO, Linux with the system's libheif
(`sudo apt install libheif1 libheif-plugin-libde265`). The library is
loaded with the first HEIC image; without it dhrt starts as always, and
the message says what is missing.

**Named arguments on methods** ([manual](../en/sprache.md)) --
`obj.method(name: value)` now works as with functions: through a
variable typed as an interface (with its parameter names), inside the own
class without `obj.`, and with `SUPER`. Until now this was a compile
error.

**`POLYGON` takes points** ([manual](../en/builtins-grafik.md)) --
`POLYGON` and `POLYGON_OUTLINE` took only an `ARRAY OF INTEGER`. Now
decimals work too (cut off as with every drawing command), as do pairs
`(x, y)` and VEC2:
`POLYGON([(x, y - 8), (x + 8, y), (x, y + 8), (x - 8, y)], color)`. A
wrong point names the command and says what is missing.

## What comes next

From 2027 a stable version comes out once a quarter, numbered per year:
2026.62 is followed by 2027.1. Whatever is finished in between appears
every week in the **preview**, a pre-release with fixed file names; there
`dhrt --version` names the date and the commit. The website and the
playground show the stable version. What stays fixed and what may change
is in [Stability](../en/stabilitaet.md).

## Under the hood

**Numbers.** 2971 runtime commands (2969) in 57 modules, plus 13 own
modules with 624 commands (unchanged); 242 examples at the top level of
`examples/`, **6846 cases in 571 test collections** (6838) and 1556 Rust
test functions (1552).

* The Nachtmuseum example draws its jewels with point pairs.
* The Linux CI installs libheif and checks HEIC on a real file.
* The release page is only built for version tags (`v2026.62`), not for
  the tags of the modules or the VS Code extension.

## What remains open

* HEIC on macOS is new and so far only checked in CI.
* On macOS `TRASH_SIZE`/`TRASH_COUNT` read the trash only with "Full Disk
  Access"; `FILE_TRASH_RESTORE` can only bring back there what a
  Drachenhauch program threw away itself.
* The MCP server is checked against the protocol, not against every
  assistant one by one.
* The GTK runtime for Windows is not part of any package (licence
  question).
* The macOS package is not notarized, the Windows installer not signed
  (SmartScreen warns on download).
