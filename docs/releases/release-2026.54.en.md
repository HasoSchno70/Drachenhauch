# Drachenhauch 2026.54

*The notes for this version. It is the version **of one piece**: two review
rounds searched the runtime for places where the same thing was solved in
different ways -- arguments, messages, handles, time and units, option
words, positions, names. Now each question has one rule, and a check holds
it in place. That breaks old programs in many small places: what used to
compute something wrong without a word now reports it. That is why so much
comes first this time. The two reports are in
`docs/intern/inkonsistenzen-runtime.md` and
`docs/intern/inkonsistenzen-runtime-2.md`.*

## What changes for existing programs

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

## New in this version

* **New names after `docs/en/builtins-namen.md`** (the old ones stay): the
  area first, setting is `SET`, counting `COUNT`, freeing `_FREE`
  (`MODEL_FREE`, `FONT_FREE`, `SHADER_FREE`, `LIGHT_FREE`, `GUI_MENU_FREE`,
  `PDF_FREE` …), closing `_CLOSE`. Rules 10 to 14: angles, rectangles,
  counting from 0 or 1, error forms, option words.
* **A query for every setter** of the gui: `GUI_<W>_GET` for every kind and
  about thirty single ones (`GUI_WINDOW_GET_TITLE$`, `GUI_TOOLBAR_GET_TEXT$`,
  `GUI_MENU_GET_SHORTCUT$`, `GUI_DOCK_GET` …); placeholders for every kind.
* **Bytes and lists for devices:** `SERIAL_/USB_/BT_WRITE_BYTES` and
  `…_READ_BYTES`, `HTTPD_BODY_BYTES`; device lists as `ARRAY OF STRING`
  (`SERIAL_DEVICES`, `USB_DEVICES`, `MIDI_IN_DEVICES`, `WIFI_NETWORKS` …).
* **Time:** `SPRITE_STEP`, `PARTICLE_STEP`, `ANIM_FSM_STEP`,
  `AUDIO_SOUND_DURATION`, `NET_SET_CONNECT_TIMEOUT`, `JOYSTICK_RUMBLE_MS`.
* **Reading with a default:** `JSON_GET_INT_OR`, `JSON_GET_FLOAT_OR`,
  `JSON_GET_STRING_OR`, `JSON_GET_BOOL_OR`.
* `GUI_TREE_COUNT`, `GUI_TREE_SET_LABEL`, `GUI_TREE_REMOVE`,
  `GUI_TREE_EXPANDED`, `CHAR_UPDATE(c, map, layer, dt)`, `ARC_DEG`,
  `AUDIO_SET_PAN`, `AUDIO_PLAY_VOICE`, `NET_SET_TLS_CA` (also for WebSocket
  and HTTP), keys `KEY_NUM_LOCK`, `KEY_PRINT_SCREEN`, `KEY_PAUSE` …
* **Little Wonders**, the English edition of "Kleine Wunder", comes with the
  installer and the release as `.docx` and `.epub`.

## Under the hood

**Numbers.** 2940 commands (2672; most of the new ones are names after the
rules) in 57 modules, 237 examples at the top level of `examples/`,
**6515 cases in 537 test collections** (6285 in 525) and 803 Rust test
functions (741).

* **One rule in one place:** arguments through `argument.rs`, connections
  and TLS through `verbinden.rs`, reading through one path helper, handles
  through one type table (`typtafel.rs`), option words through one reader,
  one feature table (`bau.rs`) for `dhrt --version`, `MODULE_AVAILABLE` and
  the slim export.
* **Checks hold them in place:** `dhrt pruef handles` (every handle family
  carries its kind), `dhrt pruef abdeckung` (every command has a line in the
  manual), `dhrt pruef meldungen` demands every English template,
  `dhrt pruef parameter` reads combined lines.
* **Crashes:** random probes for every network decoder and the language
  server; `dhrt lsp` survives a broken percent sequence in a URI, huge
  `SPACE$`/`REPEAT$` and five places in raylib's C code report instead of
  crashing.
* Sound in `vm_ton.rs`, timer and scene in `vm_spiel.rs`, the gui files by
  topic; no warnings in any feature combination.
* **The Windows installer is about 115 MB** (before 90): Little Wonders comes
  along as `.docx` and `.epub`, about 12 MB each.

## What remains open

* **macOS** and the **hardware** (serial, USB, Bluetooth, MIDI) are checked
  for the new rules only through CI or by reading the code.
* The gui position queries keep two reference points (window and screen);
  the manual names it for each command.
* The macOS package is not notarized, the Windows installer is not signed
  (SmartScreen warns when downloading).
