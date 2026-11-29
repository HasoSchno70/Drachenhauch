# Drachenhauch 2026.55

*The notes for this version. It is the version **without seams**: a third
review round searched the runtime for what the first two left behind or
built anew themselves -- and this time also the test tools, the builds
without graphics and without hardware, and line endings. Most changes fix
places that computed something wrong without a word; some carry a rule to
the end that so far held only in part. The report is in
`docs/intern/inkonsistenzen-runtime-3.md`.*

## What changes for existing programs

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

## New in this version

* `TEXT_LINES(text)` splits text into lines by the rule of the line readers
  (instead of `SPLIT$(t, CHR$(10))` with a `REPLACE$` for every CR).
* `CHART_GET_BOUNDS(chart)` asks where a chart is;
  `GUI_TEXTAREA_LINE_COLOR_GET` asks for the colour of a line band.
* **English names on the command line:** the subcommands `dhrt record`
  (`aufnehmen`), `dhrt image` (`bild`), `dhrt lint` (`pruef`), `dhrt docs`
  (`doku`), `dhrt package` (`paket`), and the switches `--frames`
  (`--bilder`), `--quick` (`--schnell`), `--timeout` (`--zeitgrenze`),
  `--case` (`--fall`), `--check` (`--pruefen`), `--indent`
  (`--einruecken`), `--spelling` (`--schreibweise`), `--full` (`--voll`),
  `--with-data` (`--mit-daten`). The English help names them.
* **Builds without graphics** (`dhrt-mini`, `dhrt-konsole`, Linux/macOS
  CI) know `DELTA`, `INKEY$`, `JOYSTICK_COUNT`, `MOUSEWHEEL`, `OPENURL` and
  the private clipboard; `IMPORT "sprite"` (and `particles`, `chart`,
  `m3d`) warns there that drawing is missing. `dhrt --version` names "tray"
  only where `TRAY_*` exist.
* GENTEX: every command takes `w`/`width` and `h`/`height`.
  `CHAR_SET_INPUT`/`CHAR_SET_VARIABLE_JUMP` take 0/1 like every switch.
* **Manual:** the tables name the new command name first, "— formerly …"
  after it; the hover knows both. `docs/en/werkzeuge.md` says which module
  is in which runtime.

## Under the hood

**Numbers.** 2943 commands (2940) in 57 modules, 237 examples at the top
level of `examples/`, **6567 cases in 544 test collections** (6515 in 537)
and 832 Rust test functions (803).

* **The test tools see what they seem to see:** without graphics `dhrt test`
  skips only by the result and with one rule for windows, sound and
  features (before, on Linux and macOS every case with a feature message
  counted as skipped, even a wrong one); the difference shows control
  characters visibly; the book checks check the running runtime.
* **Line endings:** every file compared byte by byte is under `eol=lf`
  (`werkzeugkette/zeilenenden` holds it in place), a CRLF copy
  (`tests/pruef/_hilfen/crlf_kopie.dh`) checks the collections the way the
  Windows CI checks them out.
* **Load and time:** waiting loops in test cases sleep, no wall clock is an
  expectation any more.
* **Ratchets** count the remaining bypasses of the shared helpers (option
  words, index messages, type errors); the limits sink with every change.
  Every name in an argument reader is a command.
* `rust/build_runtime.py` rejects unknown switches; `dhrt --fehlende` knows
  the new names.

## What remains open

* Sound on Linux and macOS is still checked almost only by reading the code
  (a separate build of the sound feature without raylib would be a rebuild).
* The places deliberately not aligned -- promised return values, parameter
  names, value ranges -- are listed with their reason in the report's
  remaining list (section L).
* The macOS package is not notarized, the Windows installer is not signed
  (SmartScreen warns when downloading).
