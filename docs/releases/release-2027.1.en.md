# Drachenhauch 2027.1

*The notes for this version. The first one in the quarterly rhythm, and it
comes earlier than March because it closes a security hole on Linux. New are
encrypting, large downloads in the background, sorting with umlauts, time
zones, and boards with their own USB port on Windows. A `CONST` inside a
routine now really applies only there.*

## What changes for existing programs

* **A `CONST` inside a SUB, FUNCTION or method applies only there** (#761).
  In truth it was global: if the name already existed as a variable or
  constant, it was silently skipped, and the routine calculated with the
  other value. With a computed value (`CONST N = x * 2`) it kept the one from
  the first call for good. Now it shadows global names like a `DIM` and is
  determined anew on every call. Remedy if a program also reads it elsewhere:
  declare it at the top level.
* **A field declared twice in one class is an error** (#742). `DIM a AS
  INTEGER` and further down `DIM a AS STRING` in the same CLASS or STRUCT
  silently shared one slot, and the later type won. The message now names
  both lines. Remedy: remove one of them.
* **A subclass may not declare an inherited field with another type**
  (#742). Both shared one slot with the type of the subclass, and the
  methods of the parent class calculated wrongly or only stopped at run
  time. With the same type it stays allowed. Remedy: rename the field or
  remove the line.
* **A field may not have the name of a SUB, FUNCTION or PROPERTY of the same
  class** (#744). `x.a` was the field and `x.a()` the method; as a callback
  without parentheses the value of the field came. Next to a PROPERTY, the
  methods of the class saw the field and everybody else the PROPERTY.
  Remedy: rename the field, behind a PROPERTY usually with an underscore
  (`_stand`). Across inheritance it stays allowed.
* **Windows prints in the fonts of the PDF** (#713). `PDF_PRINT` used Arial,
  Times New Roman and Courier New for `sans`, `serif` and `mono`, and Arial
  for a font loaded with `PDF_FONT_LOAD`. Paper now looks like the file. In
  a file from "Microsoft Print to PDF", text in a font that is not installed
  in Windows (the built-in ones included) can no longer be searched; that is
  what `PDF_SAVE` is for.
* **A render target that draws itself is an error** (#737). So far
  `RENDERTARGET_DRAW` silently did nothing there; now `RENDERTARGET_END`
  reports it. Remedy: a second target in between.
* **`URL_OPEN` reports when the address cannot be opened** (#709). `TRY`
  catches that error; so far nothing happened. Addresses with `'` or `"` now
  open instead of being skipped. With `DHRT_NO_INPUT` set, the address is
  only checked and nothing opens, as with `DOC_OPEN`.
* **`MODULE_AVAILABLE` is `FALSE` when an own module is there but does not
  load** (#739). So far it was `TRUE`, and the program did not start in
  spite of `OPTIONAL`. Now it runs on without the module, and a warning
  names the reason.
* **`SERIAL_OPEN` and `FIRMATA_OPEN` switch DTR and RTS on, on Windows too**
  (#693). Up to 2026.62 DTR stayed off there. A classic UNO (R3, Nano)
  therefore now restarts on opening on Windows as well and only listens after
  about two seconds. Remedy: wait briefly after opening.
* **`MONAT` in a pattern of `TIME_FORMAT$` is now the name of the month.** If
  you had the word in capitals as literal text in the pattern, put it in front
  with `+`. `Monat` stays text.
* **`SERIAL_WRITE` and `SERIAL_WRITE_BYTES` send everything and wait for
  it.** Until now a call ended with the read limit from `SERIAL_TIMEOUT`; at
  9600 baud 210 of 50000 bytes arrived, and only the return value said so. A
  program that sends the rest itself runs unchanged. If you send a lot at
  once while drawing, split it into pieces.

## New in this version

**Encrypting** ([manual](../en/builtins-core.md)): `CRYPTO_ENCRYPT_TEXT$` and
`CRYPTO_ENCRYPT` encrypt texts and bytes with a password or a key,
`CRYPTO_DECRYPT_TEXT$` and `CRYPTO_DECRYPT` undo it. `CRYPTO_KEY` turns a
password into a key for many messages.

**Large downloads** ([manual](../en/module-html.md)): `HTTP_DOWNLOAD_START`
downloads to disk in the background, `HTTP_RECEIVED` and `HTTP_TOTAL` tell the
progress, for `HTTP_GET_START` too. `HTTP_CANCEL` now really stops the
transfer. A target file only appears once it is complete, with
`HTTP_DOWNLOAD` as well. A finished job in the background wakes
`WINDOW_WAIT_EVENTS`.

**Sorting for people** ([manual](../en/builtins-core.md)):
`ARRAY_SORT_NATURAL` puts `Öl` next to `O` and `Datei 9` before `Datei 10`,
`TEXT_COMPARE` compares two texts that way. `SORT` stays as it is.

**Dates** ([manual](../en/module-zeit.md)): month names (`MONAT`, `%b`, `%B`),
calendar week (`%V` with `%G`, `TIME_PART(t, "week")`) and day of the year
(`%j`). `TIME_TO_ZONE` and `TIME_FROM_ZONE` convert between time zones,
including daylight saving time.

**Your own network address** ([manual](../en/module-net.md)): `NET_LOCAL_IP$`
and `NET_LOCAL_IPS`, for example for "Connect to 192.168.0.7".

**Language** ([manual](../en/sprache.md)), all #741:

* `DIM x, y AS FLOAT` creates one field per name in CLASS and STRUCT too. Up
  to 2026.62 such a line silently created no field at all.
* The size of a field may be a global `CONST` or a calculation from it:
  `DIM pegel[STIMMEN * 2] AS FLOAT`.
* `CONTINUE FOR`, `CONTINUE WHILE`, `CONTINUE DO` and `CONTINUE REPEAT`, as
  long as the kind matches the innermost loop.
* Decimals without a leading zero: `.5`, `-.25`.

**Serial port** ([manual](../en/module-serial.md), #693): boards with their
own USB port (UNO R4, Leonardo, Micro, ESP32-S3, Raspberry Pi Pico) now
answer on Windows too. `SERIAL_SET_DTR` and `SERIAL_SET_RTS` switch the two
control lines by hand, `SERIAL_GET_DTR` and `SERIAL_GET_RTS` query them.
`SERIAL_PORT_ID$`, `SERIAL_PORT_PRODUCT$` and `SERIAL_PORT_SERIAL$` tell which
board is on a port, such as "Arduino MKR WiFi 1010" on COM3.

**Bluetooth notifications** ([manual](../en/module-bt.md)): `BT_SUBSCRIBE`
subscribes to the values a device sends on its own (heart rate strap,
temperature sensor), `BT_NEXT` fetches them. Tested without a real device.

**Wi-Fi with WPA3** ([manual](../en/module-wifi.md)): on Windows
`WIFI_CONNECT` now also joins networks that require WPA3.

**PDF in free sizes** ([manual](../en/module-pdf.md), #705):
`PDF_NEW("125x190")` creates a paperback, width by height in millimetres, 1
to 5080 per side.

**Render target into render target** ([manual](../en/builtins-grafik.md),
#737): `RENDERTARGET_DRAW` now draws into another target too, for example a
minimap into a scene that goes through a shader afterwards. Two targets that
draw each other give feedback effects.

**Images without OpenGL** ([manual](../en/module-imgfx.md), #725): on a
machine without suitable OpenGL or without a screen, dhrt loads, saves,
scales, crops and copies images and renders the PDF preview in memory. So
far every image was an error there. `PDF_PREVIEW` no longer needs a `SCREEN`
anywhere (#713).

**Spelling** ([manual](../en/module-gui.md), #704): `SPELL_LOAD` reads
dictionaries in their own character set, so the German one from LibreOffice
works too. With a Hunspell dictionary, `SPELL_ERRORS` no longer reports
"bzw.", "Lese- und", "geht’s" and addresses as errors.

**Preview** ([stability](../en/stabilitaet.md), #702): a pre-release built
from `main` comes out every week. `dhrt --version` names its date and commit.

**Own modules** come out independently of the version. New since 2026.62:
`grammar` (German grammar), `narrator` (reading aloud with Qwen3-TTS),
`vault` (texts, files and databases behind a password) and `audioenc`
(writing MP3 and Opus). `gtk` and `gtk4` have grown from a good 60 to a good
200 commands.

**Example Tiefenlicht** (`examples/tiefenlicht/`, #740): four and a half
minutes of trance with eight scenes. Every sound and every picture is
computed, no recording, no ready-made image.

**Example Sandklang** (`examples/sandklang/`): four and a half minutes of
techno for headphones. Three voices circle your head, and the three lights in
the picture are exactly where you hear them. Here too every sound and every
picture is computed.

**Examples for SVG** (#748): `examples/svg_zoom.dh` enlarges an SVG next to a
bitmap copy, `examples/svg_gui.dh` takes it into the user interface,
`examples/svg_datei/` reads it from a file, and `examples/svg_studio/` is a
Studio project with it.

**Circuit Runner** (`spiele/circuitrunner/`, #734): walls, traps, ice,
buttons, teleporters and monsters follow the MS ruleset, solutions can be
recorded per game step, and the user interface is new.

## Fixed

* **Security, Linux only:** a single message from another program could cut a
  running program off from D-Bus (`zbus`, RUSTSEC-2026-0724). After that the
  tray icon and the connection to the screen reader no longer answered. It
  could also fill up the memory or end the program (`zbus` and `zvariant`,
  RUSTSEC-2026-0740 and -0741). Fixed with zbus 5.19.2 and zvariant 5.15.2.
* **A crash on Windows is no longer silent.** All that was left was the exit
  code -1073741819. Now it says in which file it happened, and if memory ran
  out, it says so too. A program without a console shows the same message in
  a window.
* Decimals from JSON come back exactly, from saved games (`SAVE_LOAD`) too.
  More than one in ten was off by one last digit (#737).
* `END` right before `END SELECT` in `CASE ELSE` works (#741).
* The message about a method declared twice names the line (#741).
* `PDF_PREVIEW` shows ligatures completely: "Hoffmann" instead of "Hof mann"
  (#721).
* `PDF_PREVIEW` hung on most dashed lines whose dash length was not a whole
  number of pixels (`PDF_DASH(p, 2.2)`, #766).
* `AUTOMATION_PLAY` reports a key number that does not exist instead of
  crashing the program (#733).
* `URL_OPEN` opens addresses in a runtime without graphics too (#709).
* `MIC_START` blamed the speech output for a broken `DHRT_MICROPHONE` file
  (#738).
* `dhrt test`: two collections of the same name in different folders
  overwrote each other's files (#716, #717).
* `dhrt test`: the time limit of a case starts once it has a free slot.
  Waiting used to count, so in a large run a sound case failed now and then
  with "Zeitgrenze … ueberschritten".
* The command for fetching a module names `--als <name>` everywhere; without
  it `IMPORT` did not find the module (#736).
* Nested tabs (`GUI_TABCONTROL` inside `GUI_TABCONTROL`): the page of an
  inner tab control lay invisibly over the other pages of the outer one and
  took their clicks. The same went for the children of a scrolling panel on
  a page in the back; `GUI_SHOWN` now reports them as not shown there (#749).
* Studio: a project that calls `studioDbPfad$` with the file name only starts
  again. Since 2026.53 the function required a second parameter (#749).
* The demos Nachtflug and Lichterglanz (`examples/`) stopped in the middle of
  the music, reporting that the volume only goes up to 1 (since 2026.54).
* **`NET_UDP_SEND` to `255.255.255.255`** did not go out (Windows error
  10013). The broadcast finds players and devices on your own network
  ([manual](../en/module-net.md)).
* **Programs in the browser run at the pace of the screen.** `FLIP` and
  `QUITREQUESTED()` each waited on a coarse timer there: 60 frames per second
  became 32 to 54. `SETFPS(n)` still applies, `SETFPS(0)` takes every frame of
  the screen.
* **`rust/build_wasm.py` also completes with cargo 1.100**, and the `.wasm` no
  longer names folders of the computer it was built on (the name of the user
  account was in there).
* **Nachtflug and Lichterglanz:** black dots stood in the light of the scene
  changes, most clearly at the Earth and the Advent wreath.

## Under the hood

**Numbers.** 3000 runtime commands (2971) in 57 modules, plus 17 own modules
with 979 commands (13 with 624); 244 examples at the top level of `examples/`
(242), **7098 cases in 584 test collections** (6846 in 571) and 1647 Rust test
functions (1556).

* The Linux packages and modules are built on Ubuntu 24.04 and run from
  glibc 2.39 on (#739).
* raylib binding 6.4.2, Cranelift 0.139, rusqlite 0.44, and about 100
  refreshed crates (#743).
* CI now also runs the Rust tests that need graphics (#738).

## What remains open

* Bluetooth notifications (`BT_SUBSCRIBE`) are tested without a real device.
* An `ENUM` inside a routine is still created globally.
* On macOS `TRASH_SIZE`/`TRASH_COUNT` read the trash only with "Full Disk
  Access"; `FILE_TRASH_RESTORE` can only bring back there what a
  Drachenhauch program threw away itself.
* The MCP server is checked against the protocol, not against every
  assistant one by one.
* The GTK runtime for Windows is not part of any package (licence
  question).
* The macOS package is not notarized, the Windows installer not signed
  (SmartScreen warns on download).

The next version, 2027.2, is planned for March. Until then, new things appear
in the weekly [preview](../en/stabilitaet.md).
