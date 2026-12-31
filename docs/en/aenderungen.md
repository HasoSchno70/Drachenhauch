# Change log

What changes for **existing programs** in each version, newest first --
collected from the release notes. What stays fixed and what may change is
described in [Stability](stabilitaet.md).

*Generated with `dhrt doku aenderungen` from `docs/releases/`; changes belong
in the release notes, not here.*

## 2027.1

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

[All notes for 2027.1](../releases/release-2027.1.en.md)

## 2026.62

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

[All notes for 2026.62](../releases/release-2026.62.en.md)

## 2026.61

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

[All notes for 2026.61](../releases/release-2026.61.en.md)

## 2026.60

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

[All notes for 2026.60](../releases/release-2026.60.en.md)

## 2026.59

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

[All notes for 2026.59](../releases/release-2026.59.en.md)

## 2026.58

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

[All notes for 2026.58](../releases/release-2026.58.en.md)

## 2026.57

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

[All notes for 2026.57](../releases/release-2026.57.en.md)

## 2026.56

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

[All notes for 2026.56](../releases/release-2026.56.en.md)

## 2026.55

**Numbers**

* Two INTEGERs compare exactly (`MIN`, `MAX`, `CLAMP`, `ARRAY_MIN`/
  `ARRAY_MAX`, `SORT`, `=`), also beyond 2^53; `INT`/`FLOOR`/`CEIL`/
  `ROUND` of an INTEGER leave it as it is. `MIN`/`MAX`/`CLAMP`/`WRAP`
  return the type of their arguments (two INTEGERs give an INTEGER).
* `VAL("&HFFFFFFFFFFFFFFFF")` reads the 64-bit pattern (-1), `&O` also
  exists in source code. `MIN MOD -1` is 0, a FOR loop up to the edge of
  INTEGER ends. Slicing clamps below 0 too.
* `HEX$`, `BIN$` and `OCT$` show a negative number as its 64-bit pattern,
  like the literal (`HEX$(-1)` = `FFFFFFFFFFFFFFFF`, up to 2026.54 `-1`);
  `VAL("&H" + HEX$(n))` gives `n` back.

**Whole numbers by their role** (`docs/en/stolpersteine.md`, D5)

* An index or an array size takes only INTEGER, also in
  `ARRAY_REMOVE_AT`, `ARRAY_INSERT`, `REDIM` and `DIMSIZE` (up to 2026.54
  `2.0` went through there).
* Pixels cut off the fraction, now also in the gui (up to 2026.54
  `GUI_BUTTON(w, "ok", 50.5, …)` was an error) and in chart (`CHART_NEW`
  rounded, now cut off like in graphics).
* `PARTICLE_EMIT` takes a count as a whole float instead of rounding.

**Text**

* `REPEAT$` and `SPACE$` clamp a negative count to 0 like `LEFT$`,
  `RIGHT$`, `MID$` and `PADL$`. 2026.54 had made it an error; that is taken
  back: every text command clamps.
* `"aus"`, `"nein"`, `"off"` mean FALSE everywhere (up to 2026.54
  `GUI_LABEL_SET(…, "selectable", "aus")` switched selection on); INPUT
  into a BOOLEAN variable reads the same list.
* The typed `_OR` getters (`JSON_GET_INT_OR` and friends) report a default
  of the wrong type instead of returning it.

**Line endings.** A line ends at LF and loses exactly one CR before it, the
same in `READLINE`, `READLINES`, `SERIAL_READLINE` and `INPUT`. Up to
2026.54 `READLINE` cut every CR at the end (a line `a` + CR + CR + LF is now
`a` + CR), and `SERIAL_READLINE` returned the line with CR and LF. `SPLIT$`
stays literal; for text in lines there is `TEXT_LINES`.

**Handles**

* An owner takes its children along, like gui and ATLAS: `DB_CLOSE` closes
  the open results of its connection (up to 2026.54 they could still be
  read), `SAMPLE_FREE` silences the sounds of `SAMPLE_PLAY`,
  `AUDIO_LISTENER_FREE` takes its emitters along. A child then names the
  owner in its tombstone.
* `ATLAS_FREE` no longer frees an image the program loaded itself; after
  `IMAGE_FREE` of its texture a model draws the default texture;
  `LIGHT_POINT` beyond the limit is an error instead of -1; `WS_CLOSE`
  frees the slot.
* Tombstone messages name the new freeing command (`… was released with
  IMAGE_FREE`). Yes/no queries (`DB_PING`, `…_IS_OPEN`, `…_RUNNING` …)
  return FALSE after closing.

**gui and graphics**

* `GUI_TEXTAREA_LINE_COLORS` reads the colour like everywhere (opacity 0 =
  opaque) and multiplies it by the new parameter `opacity` (default 0.25).
  A colour without opacity looks as before; **whoever passes the opacity in
  the top byte themselves adds `opacity: 1.0`**, otherwise the band is a
  quarter as strong. `GUI_TEXTAREA_LINE_COLOR_GET(ta, line)` tells which
  colour is drawn.
* `GUI_DOCK_WHERE$` returns `left`, `right`, `bottom`, `floating`,
  `window`, `closed` (up to 2026.54 in German).
* `IMAGE_ROTATE` by 90/180/270 degrees turns exactly like `IMAGE_ROTATE_CW`
  (up to 2026.54 a strip was missing); `GESTURE_DRAG_ANGLE` and
  `GESTURE_PINCH_ANGLE` count clockwise like `PIE` (down = 90, up to
  2026.54 270).

**Time and processes**

* Under `DHRT_FRAMES`, `GET_TIME` goes with the frames (1/60 s per frame)
  like `DELTA`; whoever needs the wall clock under a fixed frame count
  (deadlines, frame rate) takes `TIMER`/`MILLIS`.
* `PROCESS_RUNNING` only turns FALSE once the child's output is fully
  stored -- "keep reading five empty times" is no longer needed.
* The runtime gives a window child `DHRT_PARENT_PORT` (so far
  `DHRT_ELTERN_PORT`, which is still read).

**Messages.** Type errors write "erwartet" in lower case and name what came;
every index message has one form (an empty array "does not exist" instead
of "[0..-1]", "in dimension 1" only with several dimensions); a missing key
in MAP, SAVE, SCENE or JSON says what to ask first; the message names the
command that was called (SQRT instead of SQR, the ECS commands instead of
"Q:"). Whoever checks an exact text in `CATCH` checks for the new one.

**Command line**

* Error lines of the tools start with "dhrt <subcommand>:" and come in
  English under `DHRT_LANG=en`; `dhrt bild x y abc` is an error instead of
  90 frames without a word; `dhrt --version` names the Cargo features under
  `DHRT_LANG=en`.
* The tools end with 2 on a wrong call and with 1 on an error while
  working: `dhrt test` with a path that does not exist and `dhrt fmt` with
  a broken file now end with 1 (up to 2026.54 with 2), `dhrt paket -C`
  without a folder and `dhrt profile` without a file with 2 (up to 2026.54
  with 1), `dhrt doku`/`pruef` outside a repository with 1. A program under
  `dhrt run` still ends with 2 when it does not compile or aborts.

[All notes for 2026.55](../releases/release-2026.55.en.md)

## 2026.54

**Messages.** Many error texts have new wording. If you compare a text in
`CATCH`, check it.

* The head line of a runtime error names the place first:
  "`game.dh:12: Runtime error: …`" (German "`Laufzeitfehler`"), before
  "Laufzeitfehler in game.dh:12: …".
* Every message names the command as the program writes it, and a type error
  names the position: "`MID$: expected INTEGER (argument 2), got STRING`".
  Messages that began with the module (`USB:`, `MIDI:`, `SPRITE:` …, "HTTP
  error:", "scene stack is empty") name the command.
* The argument count has one wording ("`CSV_LOAD: expected 1 to 3 arguments,
  got 4`"), also for your own functions, which report with their written
  name like a built-in.
* An index out of range reads "`Index 5 outside [0..1]`" everywhere, a port
  "`Port 0 is outside 1..65535`", a missing file "`NAME: file 'x' not found
  (searched relative to …)`", an invalid handle "`NAME: invalid PDF handle
  7`" or "`… was closed with PDF_CLOSE`", a missing module "`NAME: does not
  exist in this runtime (built without database)`".
* With `DHRT_LANG=en` every message arrives in English (up to 2026.53 about
  90 stayed German), and so do `dhrt test`, `fmt`, `paket`, `aufnehmen`,
  `doku` and the help. A `THROW` text belongs to the program and is no
  longer translated.
* A panic inside a command is a runtime error that `TRY` catches ("…
  internal runtime error … -- please report it as a bug in dhrt") instead of
  ending the program.

**Compiling**

* **A wrong number of arguments to a built-in command is a compile error**
  (a warning up to 2026.53); `--check` and the editor show every such place.
  A comma inside a default (`separator$ = ","`) no longer counts as a
  parameter.
* A module type that is a real value (`VEC2`, `JSON_HANDLE`, `SPRITE` …)
  takes only its own kind or NIL: `DIM j AS JSON_HANDLE = 5` is an error.
* `IMAGE`, `SOUND` and `FILE` are no longer keywords: a parameter `file` or a
  variable `sound` works; as types they stay.
* Second names for parameters hold only for their own command:
  `RGB(result: 255)` or `HSV(handle: 120)` are errors (up to 2026.53 they
  set `r` and `h` without a word). The short old names (`h:` for `handle`,
  `p:` for `path` …) still work.

**Handles carry their kind.** `TYPEOF(p)` says `PDF` instead of `INTEGER`,
`p IS PDF` is TRUE. A handle of the wrong kind is an error
("`XLSX_SHEET_COUNT: argument 1 expected a XLSX handle, got a PDF handle`")
-- up to 2026.53 `MODEL_FREE(image)` quietly hit model 0,
`SOUND_PLAY(image)` sound 0, `NET_CLOSE(listener)` the socket with the same
number.

* New kinds, also for models, fonts, shaders, render targets, lights, menus,
  processes, child windows, timers and jobs. An INTEGER variable still takes
  the number; arithmetic with a handle is an error, comparing works.
* A number that never existed passed to a freeing command is an error (up to
  2026.53, 28 of them stayed silent, such as `DB_CLOSE`, `NET_CLOSE`,
  `PDF_CLOSE`); freeing twice stays silent. A freed gui widget can be
  queried but no longer set.
* `…_IS_CONNECTED`/`…_IS_OPEN` return FALSE after closing; a number that
  never existed is an error.
* `RENDERTARGET_*` take only targets from `RENDERTARGET_NEW`, not the gui's
  internal ones.
* `LOADSOUND`/`SOUND_LOAD` have a cache like `LOADIMAGE`; `LOAD_ASSETS` also
  loads the `sounds` section.
* `SHADER_LOAD` of a shader that does not compile and `LOADMODEL` of a
  missing file are errors (before -1 and handle 0); so are `SHADER_SET*`/
  `POSTFX` with a shader that does not exist.
* `HTTP_READY`/`HTTP_RESULT`, `TASK_*`, `SHELL_*`, `DB_QUERY_*` with a number
  that does not (or no longer) exist are errors.

**Time by one rule.** Time limits in ms, frame steps in seconds like
`DELTA()`.

* A parameter in ms takes a number >= 0, fractions included
  (`TWEEN_NEW(0, 1, 16.6)`, `TIMER_AFTER(0.5, …)`); a negative one is the
  same error everywhere. `SPRITE_UPDATE`, `PARTICLE_UPDATE`,
  `ANIM_FSM_UPDATE` compute with the ms value as it is (before rounded to
  whole ms: at 300 frames per second the animation ran 10 % slow). In
  seconds there are `SPRITE_STEP`, `PARTICLE_STEP`, `ANIM_FSM_STEP`.
* A frame step in seconds of 1 or more is an error ("dt 16 is meant in
  seconds") unless it is exactly the last `DELTA()`. Up to 2026.53
  `CHART_UPDATE(c, 16)` quietly ran 16 seconds in one frame.
* Time limits: `-1` means none, `0` when reading a stream means "do not
  wait", for a request 0 is an error. Setting up any connection waits at
  most `NET_SET_CONNECT_TIMEOUT` (default 5000 ms).
* `SLEEP`, `CAMERA_SHAKE`, `GUI_ANIMATE` and the audio fades compute with
  fractions instead of cutting them off. `TWEEN`, `CAMERA_SHAKE` and `timer`
  run on one game clock. The gui metric `caret_period` is called
  `caret_period_ms`.

**Units and ranges**

* **Opacity is 0..1 everywhere**: `IMAGE_FILL_RECT` and friends,
  `IMAGE_FRAME`, `IMAGE_GRADIENT`, `GUI_TEXTAREA_BACKGROUND` (up to 2026.53
  0..255 -- `IMAGE_FILL_RECT(…, 0.5)` quietly punched a hole).
  `WINDOW_OPACITY` and the opacity in charts and style sheets report a value
  out of range instead of clamping; `COLOR_LERP` blends the opacity too.
* **Volume is 0..1**: above 1 is an error (only `AUDIO_SOUND_MIX` amplifies
  up to 4), `GUI_SOUND` counts 0..1 instead of percent. Generated sounds
  (`AUDIO_TONE`, `AUDIO_NOTE` …) play their volume once (up to 2026.53 it
  counted twice: 0.5 sounded like 0.25).
* Values out of range report instead of being clamped quietly (`HSV`, `FBM`,
  `NUMFMT$`, `REPEAT$`, `CHAR_SET_*`, gui settings …);
  `FORMAT$("%d", 2.7)` is an error like with `%x`, `IMAGE_ROTATE` turns by
  whole degrees. `FLOOR`/`CEIL`/`ROUND` report an overflow like `INT`.
* Broken data reports: `URL_DECODE("50%zz")`, an open quote in
  `CSV_PARSE`/`CSV_LOAD` (with the line).
* A switch takes BOOLEAN or a number, a text is an error (before, "nein" was
  true). Values in arrays and MAPs are checked by the same rule as
  variables.
* Environment switches: off for `0`, `false`, `no`, `off`, `nein`, `aus` or
  empty -- `DHRT_NO_AUDIO=0` is now off. All of them are called `DHRT_…` in
  English (`DHRT_PATH` instead of `DH_PATH` …); the old names still work.
  Relative paths in `DHRT_SCREENSHOT`, `DHRT_CONTACT` and friends count from
  where dhrt was started.

**Option words.** Input works in German and English, ignoring case; queries
return the **English** word: `GUI_GET_ALIGN$` gives "center" instead of
"mitte", and so do button variant, shape, image mode, cursor shape, font
style, `GUI_SOUND_LOG$`, `DRAG_OUT_*`. If you compare with the German word,
change it. An unknown word reports the list (`GUI_SET_ANCHOR(k, "oben")`
quietly fell to the bottom). `GUI_DIALOG`/`GUI_PROMPT`, `KEY_NAME$` and the
weekdays in `ZEIT_FORMAT$` follow the language of the runtime.

**User interface**

* `GUI_<W>_SET` takes the key in German or English in any spelling, every
  kind has its `GUI_<W>_GET` (whole numbers as INTEGER: `PRINT` shows `24`
  instead of `24.0`).
* `GUI_LISTBOX_ITEM_RECT`, `GUI_TREE_ITEM_RECT`, `GUI_TABLE_ROW_RECT`,
  `GUI_TABCONTROL_ITEM_RECT`, `GUI_CANVAS_X/Y/W/H` and the rich text
  positions return logical points like `GUI_GET_X` (up to 2026.53 screen
  pixels, twice as much at `GUI_SCALE(2)`); the new `…_SCREEN_…` names
  return pixels. The manual says for each command whether it counts from the
  window or from the screen.
* The `.dhform` writes every setting that differs from the default and reads
  it back (up to 2026.53 about 9 of 11 of the text area were lost); image
  and font handles are no longer in the file.
* `GUI_CHANGED` also reports check marks, multiple selection, folding in an
  accordion and selected table rows; `GUI_GET_TEXT$` returns the text of a
  `GUI_RICHTEXT`.
* `GUI_LISTBOX/DROPDOWN/TABLE/TREE_SET_SELECTED` take -1 for none and report
  an index out of range (before quietly -1).
* Scroll bars are 8 points wide everywhere; transitions blend the opacity;
  with "reduce motion" the progress band, spinner and window glow stand
  still. A popover in a native window stands in that window and takes
  clicks.

**Files and devices**

* `MIDI_FILE_LOAD`, `GUI_LOAD`, `VIDEO_LOAD`, `DB_OPEN` and others find a
  file like `FILE_EXISTS`, also in an exported bundle (up to 2026.53 they
  failed there); `TILED_LOAD` and friends read like `JSON_LOAD` (a BOM does
  no harm).
* `SAVESCREENSHOT` reports a missing folder or an extension it cannot write.
  `CLIPBOARD_SET_IMAGE` returns nothing any more; a failure is an error.
* USB and Bluetooth take text as UTF-8 (before latin-1); single bytes go
  with `…_WRITE_BYTES`. Sending over a broken line returns 0 bytes like
  `NET_SEND`. `WIFI_CONNECT` returns FALSE when the system refuses.
* dhrt introduces itself to servers as `Drachenhauch/<version>
  (+https://github.com/HasoSchno70/Drachenhauch)`.

**Input and graphics**

* `WAITKEY` returns special keys as DH codes (`WAITKEY() = KEY_LEFT` is
  true). `JOY_BUTTON_*` also work in `KEYHIT` and friends.
* `SCROLL(dx, dy)` is an error that says what moves the view instead.
* `SPRITE_COLLIDES` computes with `SPRITE_SET_SCALE` like drawing does.

**Command line**

* `dhrt run` without a file ends with code 2 and the matching line of the
  help. `dhrt --runsrc` is gone. `daten/builtin_index.json` no longer has
  `kind` and `count`.

[All notes for 2026.54](../releases/release-2026.54.en.md)

## 2026.53

**Compiling**

* **Assigning to a `CONST` is a compile error**, even in code that never
  runs (before: only at run time, and `--check` stayed silent). If a
  parameter, a local variable or a field hides the constant, the assignment
  stays allowed.
* **An ENUM value that does not exist** (`Stoff.SNAD`) is a compile error,
  with a suggestion.
* **A `COROUTINE` variable only takes coroutines.**
* **New warnings:** `a BAND b + c` without parentheses (it reads as
  `a BAND (b + c)`; the same for `BOR`, `BXOR`, `SHL`, `SHR`), a coroutine
  used as a bare statement (it would never run), `TRY … END TRY` without
  `CATCH` and `FINALLY` (it swallows the error, as before).

**Graphics**

* **raylib 6.2** draws differently in a few places where 6.0 was wrong:
  `NGONOUTLINE` with a thickness is as thick as the manual says (before
  about a quarter), circles in images are one column wider on the right,
  the pose of a GLTF animation differs slightly, and the frame timer waits
  actively for about 0.8 ms per frame. Gamepads get raylib's own mappings.
* **`SHADER_LOAD` with a missing file is an error** (with a suggestion)
  instead of returning -1. An unknown uniform in `SHADER_SET…` warns once.
* **`BLEND_MODE("subtract")`** subtracts the colour from the background and
  leaves the alpha alone (before: the other way round, alpha included).
* **`RENDERTARGET_BEGIN` without `RENDERTARGET_END` before `FLIP`** stops
  with a message instead of carrying on black.
* **Point lights** are brighter at a distance (the same fall-off as with
  instancing): at 4 units about half as bright, at 10 a fifth.
  `MODEL_INSTANCED` fades into fog like `MODEL`.
* **`MESH_TORUS` and `MESH_KNOT` are as big as given** -- rings and knots
  appear larger than before.
* **`LOADIMAGE` reloads a file that was written anew** (new handle, the old
  one stays valid) instead of returning the old image from the cache.

**Sound**

* **MOD and XM music is about 5 dB quieter**: the player now applies the
  volume the module itself asks for, and no longer clips.
* **`AUDIO_MOD_REMOVE`** restores the parameter's fixed value instead of
  leaving the modulator's last value in place.
* **`AUDIO_FFT` and `MIC_FFT` decay by the clock.** If you ask more than
  sixty times a second, the bands fall more slowly than before.

**Physics**

* **A removed `physics2d` body reports itself** on every query instead of
  quietly returning (0, 0); `PHYS2D_BODY_EXISTS` asks first.

**User interface**

* **`GUI_VALIDATE_LIVE`** checks a field on leaving only if it changed
  since it got the focus; an empty required field is reported by
  `GUI_VALIDATE`.
* **An empty number field** binds `NULL` instead of an empty text.
* **Row colour and zebra stripes of a table** reach the edge.
* **`GUI_DIALOG`** is at most 640 wide and wraps long lines.
* **Muted text (`muted_fg`) and the selected table row** have a contrast of
  at least 4.5:1 in every theme; some colours are stronger for it.

[All notes for 2026.53](../releases/release-2026.53.en.md)

## 2026.52

* **Messages in the language of the system.** Without `DHRT_LANG`, dhrt
  writes its messages in German on a German system and in English on any
  other (before: always German). What a program sees in a `CATCH` variable
  stays German. If you compare output, set `DHRT_LANG=de`.
* **Without a setting, the IDE and the Studio follow the system as well.** On
  an English Windows they start in English; in the IDE, View → "Sprache:
  Deutsch" switches at the next start, and the Studio follows the IDE's
  setting.
* **`dhrt --export` takes the smallest runtime that fits on its own**
  (before only with `--schlank`, which still works). `--voll` takes the full
  one -- for instance for a program that checks with `IMPORT … OPTIONAL` and
  `MODULE_AVAILABLE` at run time what the build can do.
* **A `.dhc` from another version is rejected** ("Diese .dhc stammt aus dhrt
  …"), instead of running differently without a word. One without a version
  (compiled before 2026.52) runs as before.
* **`DIRLIST(path, "")`** returns all entries (before: none).
* **The signatures name English parameter names** (`color` instead of
  `farbe`) -- in the hover, in completion and in the manuals. Parameters with
  a default are no longer part of the completion scaffold.

[All notes for 2026.52](../releases/release-2026.52.en.md)

## 2026.51

* **New warning: spelled differently from the declaration.** Whoever
  declares `CONST CW` and later writes `cw` gets a warning when compiling
  (on stderr for `dhrt run`, the yellow line in the editor). The program
  runs as before -- upper/lower case still does not matter. Ctrl+. or
  `dhrt fmt --schreibweise` writes the names as declared.
* **A label measures its width by its text** until `GUI_SET_BOUNDS` or
  `GUI_SET_WRAP` sets one; `GUI_GET_W` returns the real width.
* **The font of a button with a gradient** follows the least favourable
  spot of the gradient, and `GUI_A11Y_CHECK$` measures there.
* **Lists in a mirrored window** (`GUI_WINDOW_RTL`) now mirror their inside
  as well.
* **Circuit Runner:** the robots move half as often as before (key T in the
  menu switches to the original); recorded solutions only fit at the
  original speed.

[All notes for 2026.51](../releases/release-2026.51.en.md)

## 2026.50

* **Coloured buttons have the more readable text.** On a button with its
  own background colour (primary, success, warning) the gui now picks the
  text by the higher contrast: on the cyan of the dark theme, on green and
  orange there is dark text instead of white (before 2.1:1 to 3.4:1). The
  accent of `modern_light` is slightly darker (`#1D6DCE`).
* **Emoji come in colour.** The text colour no longer applies to them, only
  its opacity.
* **Mirrored windows (`GUI_WINDOW_RTL`)** now also mirror text areas, tables
  and trees inside, and their scroll bars sit on the left.
* **`WINDOW_WAIT_EVENTS`** waits per frame exactly as long as nothing is
  pending: after an input it runs on for 0.35 s without waiting, with a
  fixed frame count (`DHRT_FRAMES`) it never waits.
* **Caret and tooltip** count in seconds instead of frames -- at 60 frames
  a second as before.

[All notes for 2026.50](../releases/release-2026.50.en.md)

## 2026.49

* **Ctrl+Shift+P opens the command palette in every program with a menu
  bar or toolbar.** If the program has a menu shortcut of its own on that
  key, its own wins; `GUI_PALETTE_KEY(FALSE)` switches the key off. While
  the palette is open, no text field below it gets the keys.
* **Programs started from the IDE** open the inspector with
  **Ctrl+Shift+I** (the IDE sets `DHRT_INSPEKTOR=1`). A program started on
  its own notices nothing of it.
* **A click into a right-aligned text field** (`GUI_SET_ALIGN`) now puts the
  caret at the click position; before, it ended up at the end. The
  placeholder of such a field no longer runs over the edge.
* **The IDE's completion** offers only types after `AS` and `OF` --
  `DIM w AS GUI_WIN` used to take the first matching command.

[All notes for 2026.49](../releases/release-2026.49.en.md)

## 2026.48

* **During a modal dialog its own menus work.** Until now every menu was
  locked during a modal dialog -- including the context menu and the menu
  bar in the dialog itself. Now the dialog's work, those of the windows
  behind it stay locked.
* **`GUI_DOCK_WHERE$` knows a new place:** `fenster` for a torn-off panel.
  A program that evaluates the answer with `SELECT CASE` sees this value
  only when a panel is torn off.
* **Recordings (`AUTOMATION_RECORD`)** write additional lines `n ...` at the
  end of the file for real windows. raylib's reader skips them; old
  recordings play unchanged.

[All notes for 2026.48](../releases/release-2026.48.en.md)

## 2026.47

* **A click goes to the topmost widget.** When two widgets overlapped, the
  one created first used to get the click, while the one created last was
  drawn on top -- that is why the OK button in the "About Drachenhauch"
  window could only be pressed with Enter. Now clicking, drawing and
  `GUI_HIT_TEST` all use the same order. Whoever (unintentionally) relied on
  a widget underneath getting the click creates it last.
* **A label draws its own background and border:**
  `GUI_SET_COLOR(lbl, "bg", ..)` and `"border"` as well as `bg`/`border` from
  the style sheet did not apply to `GUI_LABEL` so far. A style sheet that
  gives labels a background now shows it.
* **The border of a large focused text area is quieter:** above the metric
  `verlauf_hoehe` the accent mixes with the border colour. An accent set on
  the widget applies unchanged.

[All notes for 2026.47](../releases/release-2026.47.en.md)

## 2026.46

* **Glutfaden, Funkenflug and the fridge app are no longer in this repository
  and no longer in the installer.** They have their own repositories:
  [Glutfaden](https://github.com/HasoSchno70/Glutfaden) (cross-stitch editor),
  [Funkenflug](https://github.com/HasoSchno70/Funkenflug) (schematic editor) and
  [Kuehlschrank-Drachenhauch](https://github.com/HasoSchno70/Kuehlschrank-Drachenhauch)
  (Studio project), each with its full history and under the same licence.
  They run with this version as before.
* **The form designer (`examples/197_form_designer.dh`) is gone**; Drachenhauch
  Studio replaces it. A `.dhform` in the IDE's project tree now opens in the
  Studio, and the installer removes the old shortcut.
* **Games and books have folders of their own:** `spiele/` (Pyramid Pusher,
  Circuit Runner, Voidreaver, Restaurant, Fireplace) and `buecher/`
  (`referenz`, `einstieg`, `galaga`, `tippspiel` instead of `buch-*`). Starting
  them from the source tree takes the new path, for example
  `dhrt run spiele/pyramid_pusher/pyramid_pusher.dh`. The vocabulary lists of
  the beginner's book stay under `buch-einstieg/vokabellisten/`, so the address
  printed in books already handed out keeps working.
* **Physics (`PHYS2D_*`, `PHYS3D_*`) runs on Rapier 0.36 instead of 0.22.**
  Trajectories may differ in the last digits. A stack created asleep still
  rests until the first push, but settles by a little over a millimetre in the
  very first step, where it used to stay exactly in place.

[All notes for 2026.46](../releases/release-2026.46.en.md)

## 2026.45

*Only in German so far:*

* **Enter auf einem Kästchen, Schalter, Optionsfeld oder Zahlenfeld drückt den
  Standard-Knopf** (wie unter Windows, macOS, Qt und im Web). Vorher schaltete
  Enter das Kästchen um, und ein Dialog ließ sich nicht mit Enter bestätigen;
  umgeschaltet wird mit der Leertaste.
* **In einer nicht bearbeitbaren Klappliste wählt `GUI_SET_TEXT` den Eintrag**
  mit diesem Text, und `GUI_TEXT` liefert die Auswahl. Vorher setzte es einen
  Text, den die Liste nicht zeigte.
* **`HTTP_STATUS` ist 0, wenn eine Anfrage ohne Antwort scheiterte** (kein
  Netz, Zeitüberschreitung) -- vorher stand dort der Status der Anfrage davor.
* **Ein Klick in das Monatsgitter (`GUI_DATEPICKER`) trifft den Tag auch mit
  `wochenbeginn` ungleich Montag.** Vorher zählte der Klick ab Montag, mit
  „Woche ab Sonntag“ traf er den Tag daneben.
* **`AUDIO_SFX`: der Tiefpass schaukelt sich nicht mehr auf.** Bei Resonanz
  und hoher Grenzfrequenz kippte er auf NaN, und der ganze Ton blieb danach
  stumm (gefunden mit Lichterglanz im Browser). Darunter klingt alles wie
  bisher.
* **Im Studio erreicht eine Taste mit Strg oder Alt und jede F-Taste das
  Ereignis `Taste` auch aus einem Eingabefeld**, außer das Feld braucht sie
  selbst (kopieren, einfügen, Pfeile …) oder es ist AltGr. Ein Fenster ohne
  Menüleiste hat so Kürzel.
* **Das Studio baut beim Abgleich einer Datenbank Tabellen ohne
  Fremdschlüssel-Aktionen um.** Vorher nahm `DROP TABLE` beim Umbau über
  `ON DELETE CASCADE` alle Zeilen mit, die auf die Tabelle zeigten -- bei einer
  übernommenen Datei mit Fremdschlüsseln ein stiller Datenverlust.

[All notes for 2026.45](../releases/release-2026.45.md)

## 2026.44

*Only in German so far:*

* **Farbverläufe sehen anders aus – ohne Stufen.** Abgerundete Flächen der gui
  und `GRADIENTV`/`GRADIENTH` (auch in den Farbwählern) runden jede Zeile gegen
  eine eigene Schwelle, statt alle drei Kanäle im selben Moment auf die nächste
  Stufe zu springen. Die sichtbaren Bänder (bis zu 32 Zeilen breit) sind weg,
  die Enden sind genau die angegebenen Farben. Wer ein Bild Punkt für Punkt
  vergleicht, sieht dazwischen leicht andere Werte.
* **Auf großen gui-Flächen ist die Fase leiser** (mit `verlauf_hoehe`): eine
  helle Kante über einer Leiste von 200 Punkten wirkte wie ein Rahmen aus
  Windows 95. Ohne die Metrik bleibt alles, wie es war.
* **`--check` warnt bei Parametern und Klassenfeldern, die eine Konstante
  verdecken** – aber nur, wenn der Name im Block auch anders geschrieben
  vorkommt (`n` neben `N`). Bisher gab es die Warnung nur für lokale
  Variablen; `FUNCTION summe(n AS INTEGER) ... RETURN n + N` rechnete still
  `n + n`. Wer die Warnung sieht, hat sehr wahrscheinlich genau diesen Fehler.

[All notes for 2026.44](../releases/release-2026.44.md)

## 2026.43

*Only in German so far:*

* **Unter Linux funktionieren Render-Ziele jetzt** – `RENDERTARGET_*`,
  `POSTFX` und die HDR-Umgebung (`LIGHT_ENV_HDR`) blieben dort bisher schwarz,
  in jedem Linux-Paket. Die Ursache steckte in raylib (mit gcc übersetzt legte
  es leere Texturen als komprimierte an). Wer unter Linux deshalb auf Effekte
  verzichtet hat, bekommt sie jetzt. Windows und macOS sind unberührt.
* **`FONT_TO_IMAGE`** liest die Zeichenbilder statt des Atlas; das Ergebnis
  ist dasselbe, geht jetzt aber auch unter OpenGL ES.
* **`MQTT_UPDATE` liest alles, was angekommen ist**, nicht mehr ein Stück je
  Aufruf. Wer viele Nachrichten bekommt, sieht sie früher.
* **Ein MIDI-Eingang lässt nur noch SysEx weg.** Uhr-Takte, Zeitcode und
  Active Sensing kommen an, gehen aber in die neue MIDI-Uhr statt in die
  Warteschlange – `MIDI_NEXT` sieht also dasselbe wie bisher.

[All notes for 2026.43](../releases/release-2026.43.md)

## 2026.42

*Only in German so far:*

* **Ein Reiterwerk (`GUI_TABCONTROL`) gibt Klicks an die Widgets seiner
  Seiten weiter.** Bisher schluckte es jeden Klick auf ein Kind: Knöpfe auf
  einer Seite meldeten nie `GUI_CLICKED`, Felder bekamen per Klick keinen
  Fokus. Wer sich mit Tastatur oder `GUI_FOCUS` darum herumgeholfen hat,
  bekommt die Klicks jetzt zusätzlich.
* **`PDF_PREVIEW` setzt Text in der Schrift des PDFs** – den eingebauten
  DejaVu-Schnitten oder einer mit `PDF_FONT_LOAD` geladenen Schrift – und
  Zeichen für Zeichen an die Stelle, die auch das PDF rechnet. Vorher stand
  der Text in raylibs Pixelschrift, und ein rechtsbündiger Betrag endete ein
  Stück zu früh. Vorschaubilder sehen deshalb anders aus als bisher, dafür
  wie das Papier.

[All notes for 2026.42](../releases/release-2026.42.md)

## 2026.41

*Only in German so far:*

* **Ein Drehfeld (`GUI_SPINNER`) nimmt Tastatur-Eingaben.** Bisher kannte es
  nur die Pfeiltasten und seine zwei Knöpfe. Mit dem Fokus ist der Wert jetzt
  markiert, und das erste Getippte ersetzt ihn. Wer bisher Buchstaben- oder
  Zifferntasten abfragte, während ein Drehfeld den Fokus hatte, bekommt sie
  dort nicht mehr – sie gehören dem Feld, wie bei einem Textfeld.

[All notes for 2026.41](../releases/release-2026.41.md)

## 2026.40

*Only in German so far:*

* **Ein fehlendes Blockende heißt jetzt so, wie es ist.** Kommt ein
  `END SUB`, während ein `IF` noch offen ist, meldete der Übersetzer
  „Erwartet IF nach END“ – das las sich, als fehle ein `IF`. Jetzt heißt es
  „END IF fehlt -- hier steht END SUB, aber das IF davor ist noch offen“
  (bzw. „Erwartet END IF“), für alle Blöcke von `IF` bis `STRUCT`. Wer eine
  solche Meldung als Text auswertet, passt den Vergleich an; die
  Schnellkorrektur der IDE kennt beide Formen.
* **`dhrt --export` legt keine eingebundenen Quelltexte mehr neben die
  Exe.** Eine per `IMPORT "datei.dh"` eingebundene Datei galt bisher als
  „verwendete Datei“ und wurde mitkopiert – der Quelltext lag dann offen im
  Bau. Er steckt ohnehin im Bytecode; Bilder, Klänge und andere Dateien
  kommen weiter mit.

[All notes for 2026.40](../releases/release-2026.40.md)

## 2026.39

*Only in German so far:*

* **Die gui zeichnet in der eingebauten Sans statt in der Pixelschrift.**
  Ohne `GUI_FONT` und ohne `SETFONT` nehmen Fenster, Knöpfe, Listen, das
  Modul `ui` und die Diagramme DejaVu Sans in der Textgröße des Programms.
  `TEXT()` und die übrigen Zeichenbefehle bleiben pixelig, Spiele sehen aus
  wie bisher. Wer den alten Anblick will: `GUI_FONT(-1)` schaltet gui, `ui`
  und Diagramme gemeinsam zurück. Die Felder passen unverändert, weil die
  Versalhöhe der Sans kleiner ist als die der Pixelschrift.
* **Meldungen zählen die Dimension eines Feldes ab 1** („Index 5 ausserhalb
  [0..4] in Dimension 1“, vorher „Dimension 0“). Wer eine Meldung mit
  `CATCH` auswertet, prüft die Zahl nach.
* **Text mit Hebräisch oder Arabisch wird von rechts nach links
  gezeichnet**, in den Textbefehlen und jedem Widget (nicht im PDF),
  Arabisch mit seinen verbundenen Formen. Wer eine Zeile schon selbst umgedreht hat, bekommt sie
  jetzt doppelt gedreht und lässt das Umdrehen weg.

[All notes for 2026.39](../releases/release-2026.39.md)

## 2026.38

*Only in German so far:*

* **`\` rundet nach unten wie `FLOOR`**: `-7 \ 2` ist jetzt -4 statt -3.
  `MOD` hat das Vorzeichen des Teilers, und mit dem Abschneiden war
  `(a \ b) * b + a MOD b` bei negativen Zahlen nicht `a`. Für positive Zahlen
  ändert sich nichts. Gilt in der VM, beim Konstantenfalten und im
  Maschinencode.
* **`MODEL_INSTANCED` mit einer Farbe je Instanz** zeichnet in EINEM Aufruf
  statt je Farbe einmal (2600 Würfel: 2380 statt 653 Bilder je Sekunde). Die
  Farbe reist dafür in der untersten Zeile der Matrix mit -- eine
  Projektionsmatrix als Instanz-Matrix geht damit nicht mehr.
* **`DRAWIMAGEPARTEX` mit einem elften Argument ist ein Fehler.** Bisher
  wurde es still übergangen; das zehnte ist jetzt eine Farbe (siehe unten).

[All notes for 2026.38](../releases/release-2026.38.md)

## 2026.37

The notes for this version have no separate section for this.

[All notes for 2026.37](../releases/release-2026.37.md)

## 2026.36

*Only in German so far:*

* **`GUI_CHANGED` meldet bei einem Baum die Auswahl eines Knotens.** Bisher
  blieb es dort stumm, obwohl die Doku „Auswahl“ nannte; ein Programm, das
  `GUI_CHANGED` auf einem Baum abfragt, bekommt jetzt TRUE, wenn ein Knoten
  angeklickt wurde.
* **Befunde von Plugins** sind jetzt im Code unterstrichen und stehen am
  Zeilenende, wie die Meldungen der Laufzeit. Vorher standen sie nur in der
  Liste der Probleme.
* **`dhrt test` lehnt Text hinter `--- programm` ab** (und hinter den anderen
  Köpfen ohne Inhalt wie `--- verzeichnis` oder `--- zeitgrenze`). Solcher
  Text wurde bisher ohne Meldung übergangen; der Quelltext eines Falls, der
  versehentlich hinter `--- programm` stand, lief also nie. Leerzeilen und
  Kommentare bleiben erlaubt. Keine der 444 Sammlungen im Repository war
  betroffen.

[All notes for 2026.36](../releases/release-2026.36.md)

## 2026.35

*Only in German so far:*

* **Die Zuweisung einer ganzen MAP wird geprüft.** Bisher reichte die
  Laufzeit jede MAP an jedes MAP-Ziel durch: Eine `MAP OF STRING` ging an
  eine `MAP OF INTEGER`, ein Literal mit einer Katze an eine `MAP OF Hund`.
  Jetzt gelten dieselben Regeln wie für Felder:
  * Gleicher Werttyp oder der einer Unterklasse passt. Die MAP behält ihren
    Werttyp, jeder Schreibzugriff prüft ihn.
  * Bei einer MAP ohne Werttyp wird jeder Wert geprüft
    (`Wert 'mia': Erwartet HUND ...`). Gehört sie sonst niemandem, nimmt sie
    den Werttyp an; so wird eine frische MAP von Ganzzahlen auch eine von
    Kommazahlen.
  * Sonst bricht die Zuweisung ab.

  Ein MAP-Literal hat nur noch einen Werttyp, wenn alle Werte dieselbe Art
  haben. Bisher gab der erste ihn vor, und `{"a": 1, "b": "x"}` galt als
  `MAP OF INTEGER` mit einem Text darin. Im Repository bricht dadurch kein
  Programm ab (geprüft mit `dhrt --check` über alle `.dh`-Dateien und mit
  allen Prüfsammlungen).

[All notes for 2026.35](../releases/release-2026.35.md)

## 2026.34

*Only in German so far:*

* **Der Typ einer Klasse wird geprüft.** Eine Variable, ein Parameter, ein
  Feld, ein Feldelement, ein MAP-Wert oder eine Rückgabe vom Typ `Tier` nimmt
  nur noch `NIL` und Instanzen von `Tier` oder einer Unterklasse. Bisher
  reichte die Laufzeit alles durch: `DIM t AS Tier : t = NEW Auto()` lief, und
  der Fehler kam erst beim nächsten Methodenaufruf, weit weg von der Stelle.
  Jetzt bricht die Zuweisung selbst ab:

  ```
  Laufzeitfehler in spiel.dh:12: Zuweisung an 't': Erwartet TIER (oder eine Unterklasse), erhalten AUTO
  ```

  `dhrt --check` warnt vorher, wo es sicher nie passt. Herunter
  (`DIM h AS Hund : h = einTier`) geht weiter, wenn in `einTier` wirklich ein
  Hund steckt.
* **Felder behalten ihren Elementtyp.** Ein Feld weiß zur Laufzeit, was es
  enthält, und prüft jeden Schreibzugriff selbst. Daraus folgt:
  * Ein Literal mit Objekten wird beim Zuweisen an ein `ARRAY OF X` Element
    für Element geprüft. Bisher ging `h = [NEW Katze()]` an ein
    `ARRAY OF Hund` ungeprüft durch.
  * Ein Feld einer Unterklasse passt an ein Feld der Vorfahrin
    (`ARRAY OF Hund` an `ARRAY OF Tier`). Über den neuen Namen kommt trotzdem
    keine Katze hinein. Bisher hing es daran, wie das Feld entstanden war.

  Im Repository bricht dadurch kein Programm ab (geprüft mit `dhrt --check`
  über alle `.dh`-Dateien und mit allen Prüfsammlungen).

[All notes for 2026.34](../releases/release-2026.34.md)

## 2026.33

*Only in German so far:*

* **Ein zweites `DIM` desselben Namens mit anderem Typ ist ein Fehler.**
  Gross- und Kleinschreibung zählen nicht, `pd` und `pD` sind also dieselbe
  Variable. Bisher gab es dafür nur eine Warnung, und abgebrochen wurde erst
  beim Laufen, an einer ganz anderen Stelle („Feld 'x' existiert nicht in
  b“). Das gilt im Hauptprogramm, in SUB/FUNCTION und in Methoden, ebenso für
  `CATCH e` mit einem späteren `DIM e AS T`. Ein zweites `DIM` mit
  **gleichem** Typ bleibt eine Warnung. Im Repository löst kein Programm den
  Fehler aus (geprüft mit `dhrt --check` über alle `.dh`-Dateien).

[All notes for 2026.33](../releases/release-2026.33.md)

## 2026.32

*Only in German so far:*

* **BYREF bei Methoden schreibt zurück.** `obj.m(a, b)` mit BYREF-Parametern
  lief bisher still wie BYVAL — die Werte kamen nie zurück. Steht die Klasse
  beim Übersetzen fest (auch bei `Self`), kommen sie jetzt zurück. Ist der Typ
  des Objekts nicht bekannt und wird ein BYREF-Parameter übergeben, ist das ein
  Fehler mit dem Hinweis auf `DIM x AS Klasse` (vorher: still BYVAL). Eine
  Überschreibung, die BYREF an anderen Stellen hat, ist ebenfalls ein Fehler.
* **Unter macOS und Linux gilt die Ortszeit.** Bisher war dort die ganze
  Ortszeit UTC: `DATE$`, `TIME$` und `ZEIT_JETZT` gingen in Berlin im Sommer
  zwei Stunden nach, und `ZEIT_PARSE` mit Zone sowie `FILETIME` rechneten
  nicht um. Jetzt kommen Felder und Versatz (samt Sommerzeit am jeweiligen
  Tag) aus der C-Bibliothek, mit den Regeln aus `TZ` bzw. `/etc/localtime`.
  Wer dort Zeiten gespeichert hat, sieht sie um den Zonenversatz verschoben.
  Unter Windows ändert sich nichts.
* **Fehler in Rückrufen fremder Bibliotheken.** Nach einem Fehler laufen
  weitere Rückrufe weiter (bisher lieferte ab dem ersten jeder stumm 0 — in
  einer GTK-Oberfläche reagierte danach kein Knopf mehr). Gemeldet wird der
  Fehler von dem Aufruf, der den Rückruf ausgelöst hat, nicht mehr vom
  nächsten zurückkehrenden irgendwo später.
* **Fehlerorte nennen die echte Datei.** Ein Laufzeitfehler in einer
  importierten Datei sagt `hilfe.dh:3` statt der Zeile in der
  zusammengefügten Quelle unter dem Namen der Hauptdatei; ein Rückruf-Fehler
  sagt `(fall.dh:6)` statt `(Zeile 6)`. `dhrt --check` liefert die Zeile in
  der eigenen Datei und ein neues Feld `file`. Wer Fehlertexte vergleicht oder
  die JSON-Ausgabe auswertet, sieht anderen Text.
* **`TYPEOF` bei Klassen aus einem Namensraum** liefert `KERN.KNOTEN` statt
  des internen `KERN@KNOTEN`; dieselben lesbaren Namen stehen jetzt in
  `--check`, im Sprachserver und in `CODE_CHECK$`.
* **`ZIP_WRITE`** nimmt in `inhalte` Texte und Puffer; alles andere ist ein
  Fehler. Bisher landete ein Puffer still als „<BUFFER n Bytes>“ im Archiv.
* **JSON-Pfade:** `\.` steht für einen Punkt im Schlüssel, `\\` für einen
  Rückstrich (dafür `JSON_KEY$`). Jede andere Folge mit Rückstrich bleibt
  wörtlich — betroffen sind nur Pfade, die `\.` oder `\\` schon enthielten.

[All notes for 2026.32](../releases/release-2026.32.md)

## 2026.31

*Only in German so far:*

* **`GUI_FORM_SAVE` auf eine gelöschte Zeile liefert 0.** Bisher kam die
  id zurück, als wäre gespeichert worden, und die Eingabe war still weg.
  `GUI_FORM_CONFLICT$` sagt dann `geloescht`.
* **`MQTT_UPDATE` wirft nicht mehr, wenn der Broker die Verbindung
  abbricht.** Wie beim net-Modul in 2026.30 ist das ein Zustand:
  `MQTT_IS_CONNECTED` wird FALSE, `MQTT_PUBLISH` und `MQTT_SUBSCRIBE`
  liefern jetzt einen Wahrheitswert. Ein Dashboard ohne `TRY` endete
  bisher beim Neustart des Brokers.
* **Befehle nehmen eine glatte Kommazahl als ganze Zahl** — mit derselben
  Regel wie eine Zuweisung an eine INTEGER-Variable. `/` liefert seit
  2026.16 immer eine Kommazahl, und `GUI_WINDOW("…", BREITE / 2 - 170, …)`
  brach mit „erwartet INTEGER“ ab, obwohl `x = BREITE / 2` ging. `2.5`
  bleibt ein Fehler, die Meldung nennt `INT`, `ROUND` und `\`.

  ```basic
  CONST BREITE = 800
  PRINT LEFT$("abcd", 6 / 3)      ' ab -- 2.0 gilt als 2
  ```
* **`CHART_DATA` mit weniger Punkten kürzt das Diagramm.** Bisher blieb die
  alte Punktzahl stehen, und nach „Woche, dann ein Tag“ hingen Tausende
  Nullen hinter dem Tag.
* **`ZEIT_FORMAT$` versteht die Schreibweise von C und Python**
  (`%Y-%m-%d %H:%M:%S`, `%a`, `%A`, `%%`). Bisher kam so ein Muster wörtlich
  zurück; ein `%`-Platzhalter, den es nicht gibt, ist jetzt ein Fehler.
* **`GENTEX_RADIAL` mit einer `dichte` außerhalb von 0 bis 1 ist ein
  Fehler.** Vorher entstand still eine harte Scheibe statt eines weichen
  Lichts.

[All notes for 2026.31](../releases/release-2026.31.md)

## 2026.30

*Only in German so far:*

* **Bricht die Gegenseite einer Verbindung hart ab, ist das kein
  Laufzeitfehler mehr.** Programm beendet, Absturz, Kabel gezogen:
  `NET_RECV` liefert dann `""`, `NET_RECV_BYTES` einen leeren Puffer,
  `NET_SEND` 0, und `NET_IS_CONNECTED` wird FALSE — so stand es schon in der
  Doku. Bisher warfen `NET_RECV` und `NET_SEND` „Eine vorhandene Verbindung
  wurde vom Remotehost geschlossen“, und unter Windows warf auch
  `NET_UDP_RECV`, sobald ein früheres Paket an einen Port gegangen war, an
  dem niemand mehr lauschte. Ein Spielwirt starb so, sobald sein Gast das
  Fenster schloss. Wer den Fehler mit TRY abgefangen hat, fragt jetzt
  `NET_IS_CONNECTED`; bei UDP sagt nur die Zeit seit dem letzten Paket, ob
  der andere noch da ist.

  ```basic
  IMPORT "net"
  DIM lst AS NET_LISTENER : lst = NET_TCP_LISTEN(0, "127.0.0.1")
  DIM gast AS NET_SOCKET : gast = NET_TCP_CONNECT("127.0.0.1", NET_LISTENER_PORT(lst))
  SLEEP(50)
  DIM s AS NET_SOCKET : s = NET_TCP_ACCEPT(lst)
  NET_CLOSE(gast)
  SLEEP(100)
  DIM t AS STRING : t = NET_RECV(s, 100)
  IF NOT NET_IS_CONNECTED(s) THEN PRINT "Gast ist weg"
  ```

[All notes for 2026.30](../releases/release-2026.30.md)

## 2026.29

*Only in German so far:*

* **`AUDIO_PLAY_AT` stoppt die vorige Instanz desselben Klangs nicht mehr.**
  Ein Sequencer, der dieselbe Hi-Hat mehrere Schritte voraus plant, löschte
  damit bisher die wartende — am Mischer kam von zwei Einsätzen einer an.
  Jetzt legt jedes `AUDIO_PLAY_AT` eine weitere Instanz an; `AUDIO_STOP`,
  `AUDIO_PAUSE`, `AUDIO_RESUME`, `AUDIO_VOLUME`, `AUDIO_PITCH` und die
  Pan-Befehle wirken auf alle. `AUDIO_PLAY` spielt den Klang weiter genau
  einmal.
* **`AUDIO_IS_PLAYING` ist für einen geplanten Klang erst ab seinem Tick
  wahr.** Vorher galt er schon als spielend, während er noch wartete. Neu
  sagt `AUDIO_IS_WAITING`, ob er noch wartet; mit einer entfernten Uhr ist
  beides FALSE.
* **Ein Tastenkürzel ohne Strg oder Alt gehört dem Bedienelement mit Fokus,
  wenn es die Taste selbst benutzt.** Mit `Leertaste` als Kürzel für
  Spielen/Stopp kippte ein Kästchen mit Fokus UND das Kürzel feuerte. Jetzt
  gehen Leertaste und Enter an Knöpfe, Kästchen, Listen und Tabellen,
  Pfeile, Pos1, Ende und Bild an Regler, Listen, Bäume und Reiterwerke,
  Buchstaben an Listen, Bäume, Tabellen und Klapplisten. F1 bis F12 lösen
  weiter immer aus.
* **`FORMAT$` mit einer Maske ohne Platzhalter ist ein Fehler.** Eine
  VB-Maske wie `"#,##0.00"` gab bisher die Maske zurück, der Wert ging still
  verloren. Für deutsche Zahlen gibt es jetzt `ZAHL$` (unten).

[All notes for 2026.29](../releases/release-2026.29.md)

## 2026.28

The notes for this version have no separate section for this.

[All notes for 2026.28](../releases/release-2026.28.md)

## 2026.27

The notes for this version have no separate section for this.

[All notes for 2026.27](../releases/release-2026.27.md)

## 2026.26

The notes for this version have no separate section for this.

[All notes for 2026.26](../releases/release-2026.26.md)

## 2026.25

The notes for this version have no separate section for this.

[All notes for 2026.25](../releases/release-2026.25.md)

## 2026.24

The notes for this version have no separate section for this.

[All notes for 2026.24](../releases/release-2026.24.md)

## 2026.23

The notes for this version have no separate section for this.

[All notes for 2026.23](../releases/release-2026.23.md)

## 2026.22

The notes for this version have no separate section for this.

[All notes for 2026.22](../releases/release-2026.22.md)

## 2026.21

The notes for this version have no separate section for this.

[All notes for 2026.21](../releases/release-2026.21.md)

## 2026.20

The notes for this version have no separate section for this.

[All notes for 2026.20](../releases/release-2026.20.md)

## 2026.19

The notes for this version have no separate section for this.

[All notes for 2026.19](../releases/release-2026.19.md)

## 2026.18

The notes for this version have no separate section for this.

[All notes for 2026.18](../releases/release-2026.18.md)

## 2026.17

The notes for this version have no separate section for this.

[All notes for 2026.17](../releases/release-2026.17.md)

## 2026.16

The notes for this version have no separate section for this.

[All notes for 2026.16](../releases/release-2026.16.md)

## 2026.15

The notes for this version have no separate section for this.

[All notes for 2026.15](../releases/release-2026.15.md)

## 2026.14

The notes for this version have no separate section for this.

[All notes for 2026.14](../releases/release-2026.14.md)

## 2026.13

The notes for this version have no separate section for this.

[All notes for 2026.13](../releases/release-2026.13.md)

## 2026.12

The notes for this version have no separate section for this.

[All notes for 2026.12](../releases/release-2026.12.md)

## 2026.11

The notes for this version have no separate section for this.

[All notes for 2026.11](../releases/release-2026.11.md)

## 2026.10

The notes for this version have no separate section for this.

[All notes for 2026.10](../releases/release-2026.10.md)

## 2026.9

The notes for this version have no separate section for this.

[All notes for 2026.9](../releases/release-2026.9.md)

## 2026.8

The notes for this version have no separate section for this.

[All notes for 2026.8](../releases/release-2026.8.md)
