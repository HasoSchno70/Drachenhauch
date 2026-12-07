# Command names

Drachenhauch has more than 2500 built-in commands, and they grew over the
years: `LOADIMAGE` next to `IMAGE_SAVE`, `KEYPRESSED` (held) next to
`INPUT_PRESSED` (just pressed), `ZEIT_JETZT` in the middle of English names.
This page sets out how commands are named and gives the **new name** for
the old ones.

**The old names stay valid** — no program, example or book has to change.
New programs use the new ones. In the editor, the hover over an old name
shows the new one; completion and signature help know both.

## Contents

- [The rules](#the-rules)
- [The recommended way per area](#the-recommended-way-per-area)
- [New names for old commands](#new-names-for-old-commands)

## The rules

1. **Split by underscores, the area first:** `AREA_THING_ACTION` —
   `IMAGE_LOAD`, `FILE_EXISTS`, `GUI_LISTBOX_ITEMS`, `WINDOW_SET_TITLE`.
   Exempt are the basic words from BASIC: `PRINT`, `LEN`, `MID$`, `CLS`,
   `BOX`, `LINE`, `CIRCLE`, `SCREEN` and their relatives.
2. **Setting and reading:** `AREA_SET_PROPERTY` sets (the value comes
   last), `AREA_GET_PROPERTY` reads. A command that sets carries the `SET` in
   its name — `AUDIO_MUSIC_SET_PITCH`, not `AUDIO_MUSIC_PITCH(value)`.
3. **Input:** `_DOWN` means *held* (true every frame), `_HIT` means *went
   down in this frame*, `_RELEASED` *let go* — for keys (`KEY_DOWN`,
   `KEY_HIT`), mouse (`MOUSE_DOWN`, `MOUSE_HIT`), gamepad (`JOYSTICK_DOWN`,
   `JOYSTICK_HIT`) and actions (`INPUT_DOWN`, `INPUT_HIT`). The word
   `PRESSED` does not appear in new names: it meant "held" in `KEYPRESSED`
   and "just pressed" in `INPUT_PRESSED`.
4. **Words with a fixed meaning:** `_FREE` releases, `_COUNT` is a number of
   things (`MAP_COUNT`, `SET_COUNT`, `JSON_COUNT`), `LEN` a length in
   characters, bytes or elements of a dimension (`ARRAY_DIM_LEN`), a duration
   is `_DURATION` (seconds, `SAMPLE_DURATION`), `_DONE` means "finished"
   (`TWEEN_DONE`, `SPRITE_DONE`), `_NEXT` fetches the next one (`WS_NEXT`,
   `MQTT_NEXT`), `_LOAD`/`_SAVE` read and write files.
5. **The `$`:** a command that returns text may be written with or without
   `$` — `ENV_GET$("HOME")` and `ENV_GET("HOME")` are the same, and so are
   `CLIPBOARD_GET()` and `CLIPBOARD_GET$()`. Only where both forms exist as
   **different** commands does the spelling matter: `GUI_TOOLTIP(w, text$)`
   sets, `GUI_TOOLTIP$(w)` reads. A `$` on a command that does not return
   text (`LEN$`) stays an error.
6. **English:** command names are English. The modules `zeit` and `geld`
   can also be included as `IMPORT "time"` and `IMPORT "money"`. The type
   is still called `GELD` — a second type name would run all the way into
   the runtime and hide a class of your own called `Money`.
7. **New commands** follow these rules. A new name for an old command goes
   into `rust/drachenhauch_runtime/src/namen.rs`, into
   `daten/builtin_index.json` and here; the tests in `namen.rs` keep table
   and index together.
8. **Parameter names** are English as well, and they are interface:
   commands take named arguments — `CIRCLE(x: 10, y: 20, r: 5, color: red)`
   (see [Language](sprache.md#named-arguments)). Common short forms stay
   (`x`, `y`, `w`, `h`, `r`, `win`, `idx`), otherwise whole words: `color`,
   `path`, `text`, `width`, `count`, `encoding`. The same thing has the same
   name in every command. The command tables in the manual use the same
   names as `daten/builtin_index.json`; `dhrt pruef parameter` keeps them
   together. Where older commands carry differing names, a named argument
   also takes the second name of the same group: `p`/`path`,
   `digits`/`decimals`, `vol`/`volume`, `n`/`count`, `v`/`number`,
   `wf`/`waveform`, `alt`/`old`, `fn`/`handler`, `flag`/`on`,
   `bind`/`bind_addr`, `wdg`/`widget`, `x`/`x_mm`, `h`/`handle`, `c`/`conn`,
   `r`/`result` — `FILE_EXISTS(path: "a.txt")` works
   although the parameter is called `p`.
9. **Time:** time spans count **milliseconds** (parameter `ms` or `…_ms`),
   as a number >= 0, also with a fraction (`DELTA() * 1000`): `TWEEN_NEW`,
   `TIMER_AFTER`, `SLEEP`, the fades, `CAMERA_SHAKE`, `GUI_ANIMATE`. A sound
   you **build** measures in ms as well (`AUDIO_TONE`, `AUDIO_SOUND_NEW`,
   `AUDIO_SOUND_MIX`); `AUDIO_SOUND_DURATION` asks its length in seconds.
   **Time limits** (`…_SET_TIMEOUT`, `USB_READ`, `MQTT_FLUSH`) count ms; `-1`
   means no limit, `0` "do not wait" when reading a stream (for a request 0
   is an error). Setting up a connection has one limit for all
   (`NET_SET_CONNECT_TIMEOUT`, default 5000). The **step of a frame** counts
   **seconds** like `DELTA()`: `PHYS2D_STEP`, `PHYS3D_STEP`, `CHAR_UPDATE`,
   `CHART_UPDATE`, `SPRITE_STEP`, `PARTICLE_STEP`, `ANIM_FSM_STEP` (a value of
   1 or more is an error — that would be milliseconds —, unless it is exactly
   the last `DELTA()`: a frame that hung may carry on like that). Position and length
   in a medium (music, video, sample, MIDI file) count **seconds** as FLOAT
   (`SAMPLE_DURATION`, `VIDEO_SEEK`, `MIDI_FILE_DURATION`); notes in a MIDI
   file are written in quarters, the unit of music. Old commands that take a
   time span in seconds or frames stay that way; next to them there is the
   version in ms or seconds: `HTTP_TIMEOUT` → `HTTP_SET_TIMEOUT`,
   `SERIAL_TIMEOUT` → `SERIAL_SET_TIMEOUT`, `BT_SCAN` → `BT_SCAN_MS`,
   `AUDIO_AUTOPAN` → `AUDIO_AUTOPAN_MS`, `AUDIO_RECORD_START` →
   `AUDIO_RECORD_START_MS`, `MIC_RECORD_START` → `MIC_RECORD_START_MS`,
   `JOYSTICK_RUMBLE` → `JOYSTICK_RUMBLE_MS`, `WINDOW_WAIT_EVENTS` →
   `WINDOW_SET_WAIT_EVENTS`/`WINDOW_GET_WAIT_EVENTS`, `CHAR_SET_COYOTE_TIME` →
   `CHAR_SET_COYOTE_MS`, `CHAR_SET_JUMP_BUFFER` → `CHAR_SET_JUMP_BUFFER_MS`,
   `SPRITE_UPDATE`/`PARTICLE_UPDATE`/`ANIM_FSM_UPDATE` (ms) → `…_STEP`
   (seconds); `SAMPLE_SET_LOOP` (frames) → `SAMPLE_SET_LOOP_TIME` (seconds).
   Staying with seconds because the protocol or the system counts so:
   `MQTT_CONNECT(… keepalive_s)`, `WINDOW_IDLE_WAIT`, `GESTURE_HOLD_TIME`.
   The chart takes `animation_ms`/`hover_tempo_ms` next to the old keys in
   seconds, the gui metric `caret_period_ms` next to `caret_period`
   (sixtieths of a second), the stylesheet any duration as `200`, `200ms` or
   `0.2s` (a count in `animation` is written `3x`). Speeds count pixels per
   second (sprite, particles, physics2d); the character (`CHAR_*`) stays with
   pixels per 1/60 s like classic platformer physics, also with `dt`.
10. **Angles:** drawing counts **degrees**, 0 = right, **clockwise** on the
    screen (`PIE`, `DRAWIMAGEROT`, `CAMERA_SET_ROTATION`, `ARC_DEG`,
    `IMAGE_ROTATE` -- this one only by whole degrees, a fraction is an
    error); maths counts **radians** (`SIN`, `ATAN2`, `VEC2_ANGLE`,
    `VEC2_FROM_ANGLE`, `MAT4_PERSPECTIVE`, `QUAT_FROM_EULER`), the 3D camera
    **degrees** (`CAMERA3D`, `CAMERA_ORBIT`, `CAMERA3D_MOVE`). The parameters
    are called `…_deg` or `…_rad`. Two old commands stay with radians and
    have a degree version: `ARC` (counter-clockwise) → `ARC_DEG`,
    `PHYS2D_BODY_ANGLE` → `PHYS2D_BODY_ANGLE_DEG`. `PDF_TEXT(…, angle_deg)` turns
    **counter-clockwise** like any PDF page (the y axis points up there);
    that stays.
11. **Rectangles, ellipses and rays:** on the screen drawn rectangles name
    two corners (`BOX`: x1, y1, x2, y2, both corners belong to it), in an
    image both forms: `IMAGE_FILL_RECT` two corners, `IMAGE_DRAW_RECT`
    (filled) a corner and the size. A corner and the size are also named by
    `PDF_RECT`, `SCISSOR` and all gui positions. Ellipses name the enclosing
    rectangle on the screen (`ELLIPSE(x1, y1, x2, y2)`), the centre and the
    half axes in an image (`IMAGE_FILL_ELLIPSE(cx, cy, rx, ry)`); circles
    everywhere the centre and the radius. In an image the colour is required
    (an image has no drawing colour set), on the screen `COLOR` applies
    without it. Physics names the centre and the half size
    (`PHYS2D_ADD_BOX`, `PHYS3D_ADD_BOX`), `RAY_HIT_BOX` the centre and the
    whole size. A "ray" in 2D is a segment, the result the fraction t from 0
    to 1 (`PHYSICS_RAY_*`); in 3D a ray, the result the distance
    (`RAY_HIT_*`). No hit is -1; only `PHYSICS_LINES_X` returns NaN then.
12. **Counting:** elements count from **0**, "none" is **-1** (`INSTR`,
    `GUI_LISTBOX_SELECTED`, array indices). Answers of dialogs count from
    **1**, "none" is **0** (`GUI_ANSWER`, `GUI_INFOBAR_ANSWER` and
    `GUI_INFOBAR_BUTTON_RECT`, where the cross is -1), likewise the icons of
    an input field (`GUI_ICON_CLICKED`: 1 left, 2 right). Exceptions that
    stay: the dimension of `LBOUND`/`UBOUND` counts from 1 (with `DIMSIZE`
    from 0), the pages of `PDF_PREVIEW` from 1 as in print, the lines of a
    text area from 1 as in an editor (`GUI_TEXTAREA_GOTO`, `_SCROLL`) --
    only `GUI_TEXTAREA_VIEW` returns the first line from 0
    (`GUI_TEXTAREA_GET_VIEW` from 1). Accepting "no guest" gives NIL
    (`NET_TCP_ACCEPT`), -1 (`WS_ACCEPT`) or FALSE (`HTTPD_ACCEPT`) depending on
    the module; `INSTR` takes a negative start as 0, `INSTRREV` returns -1 then.
13. **Error forms:** the same error case reports the same way everywhere.
    - **Every message begins with the command called** (`HTTP_GET: …`,
      `REGEX_TEST: invalid pattern '(' -- …`, `USB_OPEN: …`) -- not with the
      module and not with a neighbour; a type error names the position and
      what came (`MID$: expected INTEGER (argument 2), got STRING`).
    - **Broken data** is an error when reading a data format (`JSON_PARSE`,
      `XML_PARSE`, `CSV_PARSE` -- an open quote too --, `TIME_PARSE`,
      `MONEY_NEW`, `BASE64_DECODE`, `URL_DECODE`, a pattern for `REGEX_*`).
      Lenient on purpose stay `VAL` (reads the number at the front;
      `ISNUMERIC` asks beforehand) and INI (a settings file is edited by a
      person: a line without `=` is skipped).
    - **Out of range** is an error, never silently clamped (`HSV`, `FBM`,
      `NUMFMT$`, `REPEAT$`, `SPACE$`, `CHAR_SET_*`, the `GUI_<W>_SET`
      values). Exception: a hue runs in a circle (`HSV(370, …)` =
      `HSV(10, …)`), a share `t` when mixing (`COLOR_LERP`, `LERP`) is
      limited to 0..1.
    - **Sending** over a connection that broke is not an error: streams
      return the number of bytes (`NET_SEND`, `SERIAL_WRITE`, `USB_WRITE`;
      0 = nothing went out), messages TRUE or FALSE (`WS_SEND`,
      `MQTT_PUBLISH`). An error is a handle that never existed.
    - **Text as bytes** is UTF-8, also for USB and Bluetooth; single bytes
      are sent and read by the `…_BYTES` commands. What is not UTF-8 when
      reading reports itself (`USB_READ`, `BT_READ`) instead of silently
      changing.
    - **Reading with a default** is called `<AREA>_GET_<TYPE>_OR(…, default)`
      (`SAVE_GET_INT_OR`, `JSON_GET_INT_OR`, `ECS_GET_INT_OR`,
      `SCENE_GET_INT_OR`); `MAP_GET_OR` without a type.
    - **Saving:** the thing first, the path after (`IMAGE_SAVE(b, path)`,
      `SAVE_WRITE(s, path)`). `CSV_SAVE` and `INI_SAVE` named the path first;
      they take both orders.
    - **Files:** what reads or writes a whole file (`FILE_READ$`,
      `FILE_READ_LINES`, `FILE_WRITE`) takes a path or an open FILE handle.
    - **Lists** return an ARRAY OF STRING; the old commands with text
      (`SERIAL_PORTS`, `USB_LIST`, `WIFI_SCAN`, `FIRMATA_PORTS`,
      `WIFI_PROFILES`, `BT_SERVICES`, `BT_CHARACTERISTICS`,
      `GUI_PALETTE_ITEMS$`) have a twin with an array (`SERIAL_DEVICES`,
      `USB_DEVICES`, `WIFI_NETWORKS`, `FIRMATA_DEVICES`, `WIFI_PROFILE_NAMES`,
      `BT_SERVICE_UUIDS`, `BT_CHARACTERISTIC_UUIDS`, `GUI_PALETTE_ENTRIES`).
14. **Option words:** a word from a fixed list (alignment, theme, mode,
    shape, sound, cursor shape …) is read everywhere by the same reader
    (`argument::optionswort`).
    - **Both languages** work (`"center"`/`"mitte"`, `"dark"`/`"dunkel"`,
      `"sans-bold"`/`"sans-fett"`); whitespace and case do not matter --
      not for keys either (`GUI_THEME_SET("Accent", …)`,
      `GUI_METRIC_GET("PAD")`).
    - **An unknown word is an error** with the list: "`GUI_SET_ALIGN:
      alignment 'schraeg' does not exist -- possible are left (links),
      center (mitte/zentriert/centre), right (rechts)`". Never a silent
      fallback (`GUI_SET_ANCHOR(k, "oben")` set bottom until 2026.54).
    - **Getters return the English word**, independent of the system
      language: `GUI_GET_ALIGN$` "center", `GUI_BUTTON_GET_VARIANT$`
      "primary", `GUI_GET_SHAPE$` "pill", `GUI_IMAGE_MODE_GET` "fit",
      `GUI_GET_MOTION_MODE$` "off", `MOUSE_CURSOR_GET$`/`GUI_GET_CURSOR$`
      "wait", `TEXT_GET_STYLE$`/`GUI_GET_FONT_STYLE$` "bold+italic",
      `GUI_SOUND_LOG$` "click", `DRAG_OUT_FILES` "copy". Files (`.dhform`,
      stylesheet) keep writing their form and read both.


## The recommended way per area

Some things can be done in several ways that grew over time. Recommended:

| Area | Recommended | Besides |
|---|---|---|
| Sound | `AUDIO_*` (buses, effects, spatial, music with `AUDIO_MUSIC_*`) | `SOUND_LOAD`/`SOUND_PLAY`, `MUSIC_PLAY` as the short form for a quick sound; `SAMPLE_*` for instruments |
| Input | `INPUT_BIND` and `INPUT_DOWN`/`INPUT_HIT` — keyboard and gamepad in one | `KEY_*`, `MOUSE_*`, `JOYSTICK_*` for raw queries |
| Clock | `MILLIS()` for timing inside the program, `TIME_NOW()` for date and time of day | `TIMER()` (the same clock in seconds, both count from the start of the program), `GET_TIME()` (counts only from `SCREEN`; with `DHRT_FRAMES` 1/60 s per frame like `DELTA`), `DATE$()`, `TIME$()`. A sequence that must be frame-exact in a test run (animation, "0.6 s after opening") uses `GET_TIME`/`DELTA`; deadlines and measurements (wait loops, frame rate) use `MILLIS`/`TIMER` |
| Files | `FILE_READ$`, `FILE_WRITE`, `FILE_READ_LINES` by path | `FILE_OPEN`/`FILE_READ_LINE$`/`FILE_CLOSE` with a handle for large files |

`TIMER()` is a clock; the family `TIMER_EVERY`, `TIMER_AFTER` … on the other
hand are callback timers from the `timer` module.

## New names for old commands

### held / just pressed / released: `_DOWN`, `_HIT`, `_RELEASED`

| Name | What it does |
|---|---|
| `KEY_DOWN(key: KEY)` | TRUE as long as the key `key` (a `KEY_*` constant or a letter) is held — every frame again. For moving/steering — formerly `KEYPRESSED` |
| `KEY_HIT(key: KEY)` | TRUE only in the one frame in which the key goes down. For shooting, jumping, toggling — formerly `KEYHIT` |
| `KEY_RELEASED(key: KEY)` | TRUE in the frame in which the key is released — for “charge up and fire on release”, say — formerly `KEYRELEASED` |
| `KEY_REPEAT(key: KEY)` | like KEYHIT, but while held it also fires with the system key repeat. For text cursors and quantity input — formerly `KEYREPEAT` |
| `KEY_WAIT()` | stops until a key arrives and returns its code (-1 if the window is closed) — formerly `WAITKEY` |
| `MOUSE_DOWN(n: NUMBER)` | TRUE if mouse button n is pressed — 0=left, 1=right, 2=middle (raylib order: right before middle!) — formerly `MOUSEBUTTON` |
| `MOUSE_X()` | current mouse position (in logical pixels) — formerly `MOUSEX` |
| `MOUSE_Y()` | current mouse position (in logical pixels) — formerly `MOUSEY` |
| `MOUSE_WHEEL()` | mouse wheel delta since the last call (+ up / − down / 0) — formerly `MOUSEWHEEL` |
| `MOUSE_WHEEL_X()` | wheel in both axes and as a decimal number; MOUSEWHEEL() only knows the vertical one and rounds — fine … — formerly `MOUSEWHEEL_X` |
| `MOUSE_WHEEL_Y()` | wheel in both axes and as a decimal number; MOUSEWHEEL() only knows the vertical one and rounds — fine … — formerly `MOUSEWHEEL_Y` |
| `MOUSE_SET_VISIBLE(on: BOOLEAN)` | show/hide the OS cursor — hide it when the game draws its own crosshair/cursor sprite — formerly `MOUSE_VISIBLE` |
| `JOYSTICK_DOWN(idx: NUMBER, btn: NUMBER)` | is the button being held? — formerly `JOYSTICK_BUTTON` |
| `INPUT_DOWN(action: STRING)` | BOOLEAN — currently pressed — formerly `INPUT_HELD` |
| `INPUT_HIT(action: STRING)` | BOOLEAN — edge: pressed RIGHT NOW — formerly `INPUT_PRESSED` |

### same name, different meaning

| Name | What it does |
|---|---|
| `GUI_LISTBOX_ITEMS(lb, items)` | replace the entries — formerly `GUI_SET_LISTBOX` |
| `GUI_DROPDOWN_ITEMS(dd, items)` | replace the entries — formerly `GUI_SET_DROPDOWN` |
| `GUI_DOCK_SET_SIZE(win, area$, px)` | width (left/right) or height (bottom) of an area — formerly `GUI_DOCK_SIZE` |
| `AUDIO_MUSIC_SET_PITCH(factor)` | music pitch (1.0 = normal; survives LOAD/QUEUE — slow-motion effect) — formerly `AUDIO_MUSIC_PITCH` |
| `SET_COUNT(set)` | number of elements — formerly `SET_SIZE` |

### gui: `GUI_SET_X` sets, `GUI_GET_X` reads

| Name | What it does |
|---|---|
| `GUI_GET_TEXT$(widget)` | STRING — text (label/button/TextInput) — formerly `GUI_TEXT` |
| `GUI_GET_VALUE(widget)` | FLOAT — slider value — formerly `GUI_VALUE` |
| `GUI_GET_CHECKED(widget)` | BOOLEAN — checkbox state — formerly `GUI_CHECKED` |
| `GUI_GET_ENABLED(widget)` | BOOLEAN — is it usable? — formerly `GUI_ENABLED` |
| `GUI_GET_VISIBLE(widget)` | show/hide (invisible = not drawn, not interactive) — formerly `GUI_VISIBLE` |
| `GUI_GET_ACTIVE_TAB(win)` | INTEGER — index of the active tab — formerly `GUI_ACTIVE_TAB` |
| `GUI_GET_DATE$(picker)` | chosen date as JJJJ-MM-TT — formerly `GUI_DATE` |
| `GUI_GET_TIME$(tp)` | STRING — the time as HH:MM:SS — like TIME$(), even without a seconds field — formerly `GUI_TIME$` |
| `GUI_GET_ERROR$(field)` | STRING / — / — read the message, set it from outside (e.g. from the database), clear all — formerly `GUI_ERROR` |
| `GUI_GET_PICKED_COLOR(picker)` | chosen colour (0xRRGGBB) — formerly `GUI_PICKED_COLOR` |
| `GUI_GET_MOTION()` | BOOLEAN — is the gui playing motion right now? — formerly `GUI_MOTION` |
| `GUI_GET_SOUNDS()` | all gui sounds on or off -- for a "sounds" switch in the settings — formerly `GUI_SOUNDS` |
| `GUI_SET_TOOLTIP(widget, text)` | hover help text (multi-line via \n; "" removes it) — formerly `GUI_TOOLTIP` |
| `GUI_GET_TOOLTIP$(widget)` | STRING — the help text that was set ("" if none) — formerly `GUI_TOOLTIP$` |
| `GUI_DOCK_SET_TITLE(win, name$, title$)` | relabel the tab — formerly `GUI_DOCK_TITLE` |
| `GUI_DOCK_GET_TITLE$(win, name$)` | STRING — the label of the tab — formerly `GUI_DOCK_TITLE$` |
| `GUI_STATUSBAR_SET_TIP(sb, field, tip$)` | tooltip of a field — formerly `GUI_STATUSBAR_TIP` |
| `GUI_STATUSBAR_GET_TIP$(sb, field)` | STRING — read the tooltip of a field — formerly `GUI_STATUSBAR_TIP$` |

### window and screen

| Name | What it does |
|---|---|
| `WINDOW_SET_FULLSCREEN(fs: BOOLEAN)` | switch fullscreen on or off — formerly `SET_FULLSCREEN` |
| `WINDOW_SET_POS(x: INTEGER, y: INTEGER)` | put the window at the OS pixel position (x, y) — formerly `SET_WINDOW_POS` |
| `WINDOW_SET_MONITOR(i: INTEGER)` | move the window to monitor i (an invalid index is ignored) — formerly `SET_WINDOW_MONITOR` |
| `WINDOW_SET_TITLE(title: STRING)` | change the window title while running — for the file name or the score, say — formerly `SETWINDOWTITLE` |
| `WINDOW_SET_FPS(n: INTEGER)` | target frame rate; 0 = as fast as possible — formerly `SETFPS` |
| `SCREEN_WIDTH()` | logical window size (as passed to SCREEN); 0 before SCREEN — formerly `SCREENWIDTH` |
| `SCREEN_HEIGHT()` | logical window size (as passed to SCREEN); 0 before SCREEN — formerly `SCREENHEIGHT` |
| `SCREENSHOT_SAVE(path: STRING)` | Saves the current screen contents as a PNG — formerly `SAVESCREENSHOT` |
| `QUIT_REQUESTED()` | TRUE when the program should end: window X / Alt+F4, the frame limit of DHRT_FRAMES/--bilder — and, by … — formerly `QUITREQUESTED` |

### drawing

| Name | What it does |
|---|---|
| `DRAW_IMAGE(image, x, y, w = -1, h = -1, angle_deg = 0.0, tint = -1, flip_x = FALSE, flip_y = FALSE, sx = 0, sy = 0, sw = -1, sh = -1)` | draw the image at (x, y). Everything else goes by name: `w`/`h` target size, `angle_deg` degrees about the centre, `tint` tint (its alpha is the opacity), `flip_x`/`flip_y` mirror, `sx, sy, sw, sh` a section — e.g. `DRAW_IMAGE(hero, x, y, angle_deg: 30, flip_x: TRUE)` — formerly `DRAWIMAGE` |
| `DRAW_IMAGE_FLIPPED(image, x, y[, flip_x[, flip_y]])` | with mirroring — formerly `DRAWIMAGEFLIPPED` |
| `DRAW_IMAGE_PART(image, sx, sy, sw, sh, x, y)` | draw a sub-rectangle from a sheet — formerly `DRAWIMAGEPART` |
| `DRAW_IMAGE_PART_EX(image, sx, sy, sw, sh, x, y, w, h [, color])` | a sub-rectangle stretched to w x h; color tints it, its alpha is the opacity (RGBA(255, 255, 255, 128) = … — formerly `DRAWIMAGEPARTEX` |
| `DRAW_IMAGE_ROT(image, x, y, angle_deg [, scale [, tint]])` | centred on (x,y), rotated by winkel degrees (about the centre), optionally scaled + tinted. Ideal for … — formerly `DRAWIMAGEROT` |
| `DRAW_IMAGE_9(image, x, y, width, height, left, top, right, bottom[, tint])` | 9-slice: the image stretched into the rectangle, the four corners at their own size, the edges in one … — formerly `DRAWIMAGE9` |
| `DRAW_TILEMAP(tileset, map_arr, tw, th, sx, sy)` | Draws a two-dimensional array of tile numbers as a map — formerly `DRAWTILEMAP` |
| `DRAW_FPS(x, y[, color])` | show the frame rate as “60 FPS” in the built-in font, in screen coordinates (the camera does not apply); … — formerly `DRAWFPS` |
| `BOX_ROUND(x1, y1, x2, y2, radius[, color])` | filled rectangle with rounded corners — formerly `BOXROUND` |
| `RECT_ROUND(x1, y1, x2, y2, radius[, color])` | rectangle outline with rounded corners — formerly `RECTROUND` |
| `CIRCLE_OUTLINE(x, y, r[, color])` | circle as outline only (counterpart to CIRCLE) — formerly `CIRCLEOUTLINE` |
| `ELLIPSE_OUTLINE(x1, y1, x2, y2[, color[, width]])` | ellipse as outline only — formerly `ELLIPSEOUTLINE` |
| `TRIANGLE_OUTLINE(x1, y1, x2, y2, x3, y3[, color[, width]])` | triangle as outline only — formerly `TRIANGLEOUTLINE` |
| `POLYGON_OUTLINE(points[, color[, width]])` | polygon as outline only — formerly `POLYGONOUTLINE` |
| `NGON_OUTLINE(x, y, corners, r, angle_deg[, color[, width]])` | regular polygon as outline only; width as with LINEW — formerly `NGONOUTLINE` |
| `PIE_OUTLINE(x, y, r, from_deg, to_deg[, color])` | circle sector as outline only, with both radii — formerly `PIEOUTLINE` |
| `DRAW_GRADIENT_H(x1, y1, x2, y2, color1: INTEGER, color2: INTEGER)` | rectangle with a horizontal colour gradient (left→right) — formerly `GRADIENTH` |
| `DRAW_GRADIENT_V(x1, y1, x2, y2, color1: INTEGER, color2: INTEGER)` | rectangle with a vertical colour gradient (top→bottom) — formerly `GRADIENTV` |
| `DRAW_TEXT_ROT(x, y, s, angle_deg[, scale = 1.0[, color]])` | text centred on (x, y), rotated about the centre (degrees, like DRAWIMAGEROT) and scaled — for score pop-ups, … — formerly `TEXTROT` |
| `DRAW_BOX_ROT(x, y, width, height, angle_deg[, color])` | filled rectangle centred on (x, y), rotated about its centre (degrees, clockwise like DRAWIMAGEROT) — formerly `BOXROT` |
| `DRAW_LINE_DASHED(x1, y1, x2, y2, dash, gap[, color])` | dashed line, dash and gap length in pixels — formerly `LINEDASHED` |

### images, fonts, sound, models: `AREA_VERB`

| Name | What it does |
|---|---|
| `IMAGE_LOAD(path: STRING)` | load a file (PNG, JPG, BMP, …) — formerly `LOADIMAGE` |
| `IMAGE_GET_PIXEL(image, x, y)` | read the pixel colour (&HRRGGBB) at (x, y); -1 for an index outside. Counterpart to PLOT (write) — for … — formerly `GETPIXEL` |
| `IMAGE_GET_ALPHA(image, x, y)` | opacity at (x, y), 0..255; -1 for an index outside. Needed because GETPIXEL returns a colour, and there … — formerly `GETALPHA` |
| `FONT_LOAD(path$, size[, chars$])` | load TTF/OTF/TTC → FONT handle (INTEGER); chars$ = script blocks ("kyrillisch, griechisch", "japanisch", … — formerly `LOADFONT` |
| `FONT_LOAD_IMAGE(image: IMAGE, separator_color: NUMBER, first_char: NUMBER)` | Loads a pixel font from a PNG in which the characters are set apart by a separator colour — formerly `LOADFONT_IMAGE` |
| `FONT_SET(font: INTEGER [, size: INTEGER])` | set the active font; SETFONT(-1) = default font. Without size the size the font was loaded at applies … — formerly `SETFONT` |
| `SOUND_LOAD(path: STRING)` | load a sample (short effects: WAV, OGG) — formerly `LOADSOUND` |
| `SOUND_PLAY(s[, loops[, volume]])` | play, default loops=0, volume=1.0 — formerly `PLAYSOUND` |
| `SOUND_STOP(s)` | formerly `STOPSOUND` |
| `SOUND_FREE(s)` | stop the sound and free its buffer — against buffers piling up with many AUDIO_TONE/AUDIO_SFX/AUDIO_NOISE … — formerly `UNLOADSOUND` |
| `MUSIC_PLAY(path$[, loops[, volume]])` | stream a longer file (.ogg/.mp3/.flac + tracker modules .mod/.xm — real Amiga sound), default loops=-1 … — formerly `PLAYMUSIC` |
| `MUSIC_STOP()` | one stream at a time. Refilling happens on the audio thread, not in the game loop: there is no … — formerly `STOPMUSIC` |
| `MODEL_LOAD(path$: STRING)` | INTEGER — load a model from a file (OBJ, GLTF, IQM …) — formerly `LOADMODEL` |
| `IMAGE_WIDTH(image)` | width of an image in pixels — formerly `IMAGEWIDTH` |
| `IMAGE_HEIGHT(image)` | height of an image in pixels — formerly `IMAGEHEIGHT` |
| `AUDIO_SET_VOLUME(ch, volume)` | volume of a channel 0..1 — formerly `AUDIO_VOLUME` |
| `AUDIO_MUSIC_SET_VOLUME(volume)` | volume of the music 0..1 — formerly `AUDIO_MUSIC_VOLUME` |
| `FONT_LOAD_SDF(path$, size[, chars$]) AS INTEGER` | a font that stays sharp at any size (distance field) — formerly `LOADFONT_SDF` |
| `MIC_PEAK() AS FLOAT` | highest peak at the input since the last call (like AUDIO_PEAK at the output) — formerly `MIC_LEVEL` |

### files (by path), files (by handle), folders, paths

| Name | What it does |
|---|---|
| `FILE_EXISTS(p: STRING)` | file present? — formerly `FILEEXISTS` |
| `FILE_SIZE(path)` | size in bytes — formerly `FILESIZE` |
| `FILE_TIME(path$)` | last modified, seconds as in the module zeit — formerly `FILETIME` |
| `FILE_COPY(src, dst)` | copy a file — formerly `COPYFILE` |
| `FILE_DELETE(path)` | delete / rename·move — formerly `DELETEFILE` |
| `FILE_SAME(a$, b$)` | do both paths mean the same file? A text comparison goes wrong with / versus \, with a .. in the path, … — formerly `SAMEFILE` |
| `FILE_APPEND(p: STRING, text: STRING [, encoding$])` | append text at the end (creates the file) — formerly `APPENDFILE` |
| `FILE_READ$(f [, encoding$])` | read the whole rest — formerly `READALL$` |
| `FILE_READ_LINES(path [, encoding$])` | read a file as an array of lines (also the rest of an open file, rule 13) — formerly `READLINES` |
| `FILE_READ_BYTES(path)` | the whole file as bytes — formerly `READALL_BYTES` |
| `FILE_WRITE(path, text [, encoding$])` | write text completely (overwrites/creates; with an open FILE handle like `FILE_WRITE_TEXT`) — formerly `WRITEALL` |
| `FILE_WRITE_BYTES(path, buffer)` | bytes into a file (overwrites) — formerly `WRITEALL_BYTES` |
| `FILE_OPEN(path: STRING, mode: STRING [, encoding$])` | modes: "r" read, "w" write anew, "a" append — formerly `OPENFILE` |
| `FILE_CLOSE(f)` | formerly `CLOSEFILE` |
| `FILE_READ_LINE$(f)` | next line (without \n); at the end of the file "" like an empty line, so ask EOF(f) — formerly `READLINE` |
| `FILE_WRITE_LINE(f, text)` | writes + \n — formerly `WRITELINE` |
| `FILE_EOF(f)` | at the end? — formerly `ENDOFFILE` |
| `DIR_EXISTS(path)` | directory present? — formerly `DIREXISTS` |
| `DIR_LIST(path, pattern$ = "", recursive = FALSE, kind$ = "all")` | entry names (sorted), optionally filtered; with `recursive: TRUE` like `DIR_LIST_REC`; `kind$` picks files, folders or both with `/` on folders — formerly `DIRLIST` |
| `DIR_LIST_REC(path$ [, pattern$])` | as above, but recursive — files only, relative paths with / — formerly `DIRLIST_REC` |
| `PATH_JOIN(a, b, ...)` | join path parts with / — formerly `PATHJOIN` |
| `PATH_DIR(p: STRING)` | directory part (without the last component) — formerly `DIRNAME` |
| `PATH_BASE(p: STRING)` | last path component (file/folder name) — formerly `BASENAME` |
| `PATH_REAL$(path$)` | the full, cleaned-up path: absolute, ./.. resolved, in the spelling on disk; if the file does not exist, … — formerly `REALPATH$` |
| `START_DIR$()` | the folder the program was called from — formerly `STARTDIR$` |
| `ARG_PATH$(number)` | argument no. n as a path from where the program was called (see below) — formerly `ARGPATH$` |
| `ENV_GET$(name, default = "")` | read an environment variable — formerly `GETENV$` |
| `ENV_SET(name, value)` | set an environment variable (this program + its children) — formerly `SETENV` |
| `URL_OPEN(address: STRING)` | Opens an address in the default browser — the manual or the game's page, for instance — formerly `OPENURL` |
| `DOC_OPEN(path$)` | Opens a local file with its default program – the PDF you have written in the viewer, the table in the … — formerly `OPENDOC` |
| `FILE_RENAME(old, new)` | rename or move — formerly `RENAME` |
| `FILE_TEMP$([prefix$ = "dh" [, extension$]]) AS STRING` | a free name in the temp directory, created empty — formerly `TEMPFILE$` |
| `FILE_SEEK(file, position)` | set the position (0 = start) — formerly `SEEK` |
| `FILE_TELL(file) AS INTEGER` | current position — formerly `TELL` |
| `FILE_WRITE_TEXT(f, text)` | writes without \n — formerly `WRITE` |
| `FILE_READ_BLOCK(file, count) AS BUFFER` | up to count bytes from the handle — formerly `READ_BYTES` |
| `FILE_WRITE_BLOCK(file, buffer)` | bytes to the handle — formerly `WRITE_BYTES` |
| `DIR_TEMP$() AS STRING` | the system's temp directory — formerly `TEMPDIR$` |
| `DIR_CURRENT$() AS STRING` | current working directory — formerly `CWD$` |
| `DIR_CHANGE(path)` | change the working directory — formerly `CHDIR` |
| `DIR_CREATE(path)` | create a directory (including parents) — formerly `MKDIR` |
| `DIR_DELETE(path$ [, with_content])` | delete a directory (empty; with TRUE including its contents) — formerly `RMDIR` |

### MAP like ARRAY_ and SET_: with underscore, the number is COUNT

| Name | What it does |
|---|---|
| `MAP_GET(m, key)` | read, throws if the key is missing — formerly `MAPGET` |
| `MAP_GET_OR(m, key, default)` | read with a default — formerly `MAPGETOR` |
| `ECS_GET_INT_OR(world, ent, name, default)` | read a component with a default — formerly `ECS_GET_OR_INT` |
| `ECS_GET_FLOAT_OR(world, ent, name, default)` | read a component with a default — formerly `ECS_GET_OR_FLOAT` |
| `ECS_GET_STRING_OR(world, ent, name, default)` | read a component with a default — formerly `ECS_GET_OR_STRING` |
| `ECS_GET_BOOL_OR(world, ent, name, default)` | read a component with a default — formerly `ECS_GET_OR_BOOL` |
| `MAP_PUT(m, key, value)` | set / overwrite — formerly `MAPPUT` |
| `MAP_HAS(m, key)` | existence — formerly `MAPHAS` |
| `MAP_REMOVE(m, key)` | TRUE if removed — formerly `MAPREMOVE` |
| `MAP_CLEAR(m)` | Empties the whole map at once — formerly `MAPCLEAR` |
| `MAP_KEYS(m)` | all keys — formerly `MAPKEYS` |
| `MAP_VALUES(m)` | Gives all the values as an array (in insertion order) — formerly `MAPVALUES` |
| `MAP_ITEMS(m)` | Gives all the pairs as an array of (key, value) tuples — ideal with FOR EACH — formerly `MAPITEMS` |
| `MAP_COUNT(m)` | The number of key-value pairs — formerly `MAPSIZE` |
| `ARRAY_DIM_COUNT(arr)` | number of dimensions — formerly `DIMCOUNT` |
| `ARRAY_DIM_SIZE(arr, n)` | size of the n-th dimension (0-based) — formerly `DIMSIZE` |
| `MQTT_UNACKED_COUNT(handle)` | how many QoS 1 messages the broker has not acknowledged yet — formerly `MQTT_PENDING` |
| `MOVE_TOWARD(cur, target, maxdelta)` | move cur by at most maxd towards target — formerly `MOVETOWARD` |

### English instead of German (modules zeit and geld, FFI pointers)

| Name | What it does |
|---|---|
| `TIME_NOW()` | now, as a point in time — formerly `ZEIT_JETZT` |
| `TIME_UNIX()` | now as Unix time: seconds since 1970 in UTC, with fraction (like Python's time.time()) — formerly `ZEIT_UNIX` |
| `TIME_FROM_UNIX(unix_seconds)` | Unix seconds to a point in local time (with that day's daylight saving time) — formerly `ZEIT_AUS_UNIX` |
| `TIME_TO_UNIX(time)` | point in local time to Unix seconds — formerly `ZEIT_NACH_UNIX` |
| `TIME_FROM_PARTS(year: INTEGER, month: INTEGER, day: INTEGER, hour: INTEGER = 0, minute: INTEGER = 0, second: INTEGER = 0)` | point in time from individual values — formerly `ZEIT_AUS_TEILEN` |
| `TIME_PART(time: INTEGER, part: STRING)` | one field: jahr, monat, tag, stunde, minute, sekunde (year, month, day, hour, minute, second) — formerly `ZEIT_TEIL` |
| `TIME_FORMAT$(time: INTEGER, pattern: STRING)` | point in time according to a pattern — formerly `ZEIT_FORMAT$` |
| `TIME_TEXT$(time: INTEGER)` | point in time as JJJJ-MM-TT hh:mm:ss (YYYY-MM-DD hh:mm:ss) — formerly `ZEIT_TEXT$` |
| `TIME_PARSE(text: STRING)` | text to point in time; aborts on anything unreadable — formerly `ZEIT_PARSE` |
| `TIME_CAN_PARSE(text: STRING)` | could the text be read? (asks, does not abort) — formerly `ZEIT_LESBAR` |
| `TIME_ADD(time: INTEGER, seconds: INTEGER)` | add seconds (negative = back) — formerly `ZEIT_PLUS` |
| `TIME_DIFF(time: INTEGER, earlier: INTEGER)` | distance in seconds (negative if time is earlier) — formerly `ZEIT_DIFF` |
| `TIME_DURATION$(seconds: INTEGER)` | seconds as a readable span — formerly `ZEIT_DAUER$` |
| `TIME_WEEKDAY(time: INTEGER)` | 1 = Monday … 7 = Sunday — formerly `ZEIT_WOCHENTAG` |
| `MONEY_NEW(amount)` | from text ("19,99", "1.234,56") or a number — formerly `GELD_NEU` |
| `MONEY_ABS(g: GELD)` | amount without sign — formerly `GELD_ABS` |
| `MONEY_CENTS(g: GELD)` | to whole cents, rounded commercially (half up) — formerly `GELD_CENT` |
| `MONEY_FROM_CENTS(cents: INTEGER)` | from whole cents — formerly `GELD_AUS_CENT` |
| `MONEY_ROUND(g: GELD [, digits])` | commercial rounding, 2 places by default — formerly `GELD_RUNDEN` |
| `MONEY_SPLIT(g: GELD, count)` | split up without losing a cent — formerly `GELD_TEILEN` |
| `MONEY_TEXT$(g: GELD [, symbol$])` | 19,99 €, symbol selectable — formerly `GELD_TEXT$` |
| `MONEY_VALUE(g: GELD)` | step out deliberately (display in charts or the like) — formerly `GELD_ZAHL` |
| `BUFFER_FROM_POINTER(pointer, length)` | copies laenge (length) bytes behind a pointer into a new BUFFER; 0 bytes give an empty one, a null pointer … — formerly `BUFFER_AUS_ZEIGER` |
| `TEXT_FROM_POINTER$(pointer [, wide])` | copies the text behind a pointer up to the null character (UTF-8; with breit (wide) = TRUE wchar_t, i.e. … — formerly `TEXT_AUS_ZEIGER$` |
| `NUMBER_TEXT$(number [, digits]) AS STRING` | a number in German notation with dots between thousands and a decimal comma (400.000, 1.234.567,89); with … — formerly `ZAHL$` |
| `BUFFER_POINTER(buffer) AS INTEGER` | the address of the bytes of a BUFFER, for a struct field that points to another buffer; an empty buffer gives … — formerly `BUFFER_ZEIGER` |

### The area first: text, types, system, cloud

| Name | What it does |
|---|---|
| `TEXT_STARTS_WITH(s, prefix) AS BOOLEAN` | does the text start like this? — formerly `STARTSWITH` |
| `TEXT_ENDS_WITH(s, suffix) AS BOOLEAN` | does the text end like this? — formerly `ENDSWITH` |
| `TEXT_CONTAINS(s, part) AS BOOLEAN` | substring contained? (function form of part IN s) — formerly `CONTAINS` |
| `TEXT_COUNT(text$, part$)` | number of non-overlapping occurrences of part — formerly `COUNT` |
| `TEXT_REMOVE_SPACES$(s$)` | remove all whitespace (spaces, tabs, line breaks) — for input like "DE89 3704 0044" — formerly `NOSPACES$` |
| `IS_NUM(x)` | a number? (BOOLEAN is not one) — formerly `ISNUM` |
| `IS_INT(x)` | an integer? — formerly `ISINT` |
| `IS_STR(x)` | a text? — formerly `ISSTR` |
| `IS_BOOL(x)` | a BOOLEAN? — formerly `ISBOOL` |
| `IS_NUMERIC(s) AS BOOLEAN` | parseable as a number? — formerly `ISNUMERIC` |
| `SYSTEM_EXE_PATH$() AS STRING` | path of the running program file — formerly `EXEPATH$` |
| `CLOUD_LEADERBOARD_SUBMIT(board$, name$, score[, best_low])` | submit a score; best_low = TRUE for "lower is better" — formerly `LEADERBOARD_SUBMIT` |
| `CLOUD_LEADERBOARD_FETCH(board$, n[, ascending]) AS ARRAY OF TUPLE` | the best n entries as (name$, score) tuples, sorted (descending by default) — formerly `LEADERBOARD_FETCH` |
| `TILED_LAYER_REMOVE(m, idx)` | remove a layer — formerly `TILED_REMOVE_LAYER` |
| `TILED_OBJECT_REMOVE(m, layer$, idx)` | remove an object — formerly `TILED_REMOVE_OBJECT` |
| `TILED_LAYER_MOVE(m, from, to)` | move a layer to another position — formerly `TILED_MOVE_LAYER` |
| `NET_LISTENER_CLOSE(lst)` | close the listener — formerly `NET_CLOSE_LISTENER` |
| `WINDOW_GET_TIME()` | like `GET_TIME` — formerly `GET_TIME` |
| `SPEAK_IS_ACTIVE()` | is an announcement still running or waiting? — formerly `SPEAKING` |
| `GESTURE_GET$()` | recognized gesture: `tap`, `doubletap`, `hold`, `drag`, `swipe_left`, `swipe_right`, `swipe_up`, `swipe_down`, `pinch_in`, `pinch_out` — `""` if none — formerly `GESTURE$` |
| `PRINTER_NAMES()` | like `PRINTERS` — formerly `PRINTERS` |
| `RND_INT(lo, hi)` | random INT in `[lo, hi]` (inclusive) — formerly `RANDINT` |

### Setting is SET, reading is GET

| Name | What it does |
|---|---|
| `MODBUS_SET_UNIT(m: MODBUS, unit)` | device address for the following requests (0..255; with RTU, 0 means "to all", and no answer comes) — formerly `MODBUS_UNIT` |
| `SPI_SET_SPEED(spi: SPI_DEVICE, clock_hz: INTEGER)` | Changes the clock — formerly `SPI_SPEED` |
| `SPI_SET_MODE(spi: SPI_DEVICE, mode: INTEGER)` | Changes the mode (0–3, clock polarity and phase) — formerly `SPI_MODE` |
| `HOTPLUG_SET_INTERVAL(ms)` | how often to look (100..10000, default 500) — formerly `HOTPLUG_INTERVAL` |
| `VIDEO_SET_LOOP(video: VIDEO, on)` | start over at the end instead of stopping — formerly `VIDEO_LOOP` |
| `TRAY_SET_TOOLTIP(hint$)` | change the hint (to show progress, say) — formerly `TRAY_TOOLTIP` |
| `TRAY_SET_MENU(entries$)` | the right-click menu (on macOS also Ctrl+click); the entries stand in one text separated by vertical bars, a … — formerly `TRAY_MENU` |
| `FIRMATA_STEPPER_SET_SPEED(handle: FIRMATA_HANDLE, motor: INTEGER, steps_per_s: FLOAT)` | maximum speed — formerly `FIRMATA_STEPPER_SPEED` |
| `FIRMATA_STEPPER_SET_ACCEL(handle: FIRMATA_HANDLE, motor: INTEGER, steps_per_s2: FLOAT)` | acceleration, 0 = none — formerly `FIRMATA_STEPPER_ACCEL` |
| `AUDIO_SET_PITCH(ch, factor)` | pitch/speed: 1.0 = normal, 2.0 = an octave higher, 0.5 = lower — formerly `AUDIO_PITCH` |
| `AUDIO_SET_PAN_POS(ch, p)` | set the position directly, 0 = left .. 1 = right (ends a running animation) — formerly `AUDIO_PAN_POS` |
| `AUDIO_BUS_SET_VOLUME(bus$, vol)` | master volume of a bus (0..1) — formerly `AUDIO_BUS_VOLUME` |
| `AUDIO_BUS_SET_PAN(bus: STRING, pos: NUMBER)` | Moves a whole bus in the stereo image (-1 = left, 0 = centre, +1 = right). — formerly `AUDIO_BUS_PAN` |
| `SPEAK_SET_RATE(factor)` | rate 0.5 (half as fast) .. 2.0 (double), default 1.0 — formerly `SPEAK_RATE` |
| `SPRITE_SET_TINT(sp: ?, color: INTEGER)` | colour tint (RGB multiply) — formerly `SPRITE_TINT` |
| `MODEL_SET_TEXTURE(model, image: IMAGE)` | apply an image as the surface — formerly `MODEL_TEXTURE` |
| `TEXT_SET_SIZE(size: NUMBER)` | font size for subsequent TEXT calls (4–400) — formerly `TEXT_SIZE` |
| `MOUSE_SET_LOCK(on: BOOLEAN)` | capture the cursor: hide it + lock it into the window (relative movement) — for first-person/camera mouse … — formerly `MOUSE_LOCK` |
| `BLEND_SET_MODE(name: STRING)` | blend mode for subsequent draws: "alpha" (default), "add" (additive – glow/light), "mult" (multiplicative – … — formerly `BLEND_MODE` |
| `GUI_WINDOW_SET_TITLE(win: GUI_WINDOW, title$)` | change the title bar text later (name of the document, "Commands" / "Open file") — formerly `GUI_WINDOW_TITLE` |
| `GUI_WINDOW_SET_MOVABLE(win: GUI_WINDOW, flag)` | movable by its title bar (default: on) — formerly `GUI_WINDOW_MOVABLE` |
| `GUI_WINDOW_SET_VISIBLE(win: GUI_WINDOW, flag)` | set visibility — formerly `GUI_WINDOW_VISIBLE` |
| `GUI_MENU_SET_ENABLED(item, on)` | disable an entry (grey, no click, no shortcut) or enable it — formerly `GUI_MENU_ENABLE` |
| `GUI_LISTBOX_SET_ENABLED(lb: GUI_WIDGET, i, on)` | disable an entry: visible, but neither clickable nor reachable with the arrow keys — formerly `GUI_LISTBOX_ENABLE` |
| `GUI_MENU_SET_CHECKED(item, on)` | makes the entry a check-mark entry and sets it; afterwards a click toggles it by itself — formerly `GUI_MENU_CHECK` |
| `GUI_STATUSBAR_SET_TEXT(sb: GUI_WIDGET, field, text$)` | text of a field (GUI_SET_TEXT means field 0) — formerly `GUI_STATUSBAR_SET` |
| `GUI_BREADCRUMB_SET_ITEMS(bc: GUI_WIDGET, parts)` | all parts at once (ARRAY OF STRING); the same path again changes nothing — formerly `GUI_BREADCRUMB_SET` |
| `CAMERA_GET_ROTATION()` | read the current values — formerly `CAMERA_ROTATION` |
| `AUDIO_MUSIC_GET_POSITION()` | seconds since start (from position 0) — formerly `AUDIO_MUSIC_POSITION` |
| `AUDIO_CHANNEL_COUNT()` | current channel count — formerly `AUDIO_NUM_CHANNELS` |
| `CHAR_GET_X(c)` | FLOAT — current position — formerly `CHAR_X` |
| `CHAR_GET_Y(c)` | FLOAT — current position — formerly `CHAR_Y` |
| `CHAR_GET_VX(c)` | FLOAT — current velocity per axis — formerly `CHAR_VX` |
| `CHAR_GET_VY(c)` | FLOAT — current velocity per axis — formerly `CHAR_VY` |
| `CHAR_GET_W(c)` | FLOAT — size of the collision box — formerly `CHAR_W` |
| `CHAR_GET_H(c)` | FLOAT — size of the collision box — formerly `CHAR_H` |
| `CHAR_GET_FACING(c)` | INTEGER (-1 = left, +1 = right) facing direction -- for mirroring the sprite — formerly `CHAR_FACING` |
| `GUI_PALETTE_IS_OPEN() AS BOOLEAN` | is the command palette open? (GUI_PALETTE without an argument) — formerly `GUI_PALETTE` |
| `GUI_PALETTE_SET_OPEN(on)` | open (TRUE) or close the command palette — formerly `GUI_PALETTE` |
| `GUI_WINDOW_IS_CLOSED(win: GUI_WINDOW)` | is the window closed? (a state, not an event of one frame) — formerly `GUI_WINDOW_CLOSED` |
| `WINDOW_GET_WAIT_EVENTS() AS FLOAT` | how long the window sleeps without an event (ms) — formerly `WINDOW_WAIT_EVENTS` (seconds) |
| `WINDOW_SET_WAIT_EVENTS(ms)` | wait up to this many ms for an event when idle — formerly `WINDOW_WAIT_EVENTS` (seconds) |
| `WINDOW_SET_ICON(image: IMAGE)` | like `WINDOW_ICON` — formerly `WINDOW_ICON` |
| `WINDOW_SET_MIN_SIZE(w, h)` | smallest window size when dragging — formerly `WINDOW_MIN_SIZE` |
| `WINDOW_SET_MAX_SIZE(w, h)` | largest window size when dragging — formerly `WINDOW_MAX_SIZE` |
| `WINDOW_SET_OPACITY(value: NUMBER)` | like `WINDOW_OPACITY` — formerly `WINDOW_OPACITY` |
| `WINDOW_SET_RESIZABLE(flag)` | may the user drag the window's size? (default: no) — formerly `WINDOW_RESIZABLE` |
| `WINDOW_SET_TOPMOST(flag)` | keep the window always in the foreground — formerly `WINDOW_TOPMOST` |
| `WINDOW_SET_UNDECORATED(flag)` | window frame/title bar off (`TRUE`) / on (`FALSE`) — formerly `WINDOW_UNDECORATED` |
| `GUI_WINDOW_SET_RESIZABLE(win, flag)` | resizable by the lower-right grip (default: off) — formerly `GUI_WINDOW_RESIZABLE` |
| `GUI_WINDOW_SET_CLOSABLE(win, flag)` | show a close button (default: off) — formerly `GUI_WINDOW_CLOSABLE` |
| `GUI_WINDOW_SET_MODAL(win, on)` | make one of **your own** windows modal: everything else lies behind the overlay and accepts no input — formerly `GUI_WINDOW_MODAL` |
| `GUI_WINDOW_SET_ZOOM(win, factor)` | draw a window in design mode magnified (0.25 to 4): the position stays, the area grows. Geometry seen from outside stays unmagnified, `GUI_HIT_TEST` and `GUI_WINDOW_AT` convert the mouse back. Drawing goes through an intermediate surface that is magnified smoothly — text is somewhat soft at 150–200 %. Outside design mode it is an error (the window would accept input, and the mouse would miss) — formerly `GUI_WINDOW_ZOOM` |
| `TEXT_SET_STYLE(style$)` | style for subsequent `TEXT` calls: `fett` (bold), `kursiv` (italic), `unterstrichen` (underlined), `durchgestrichen` (strikethrough), joined with `+` (`"fett+unterstrichen"`); `"normal"` switches back — formerly `TEXT_STYLE` |
| `TEXT_SET_SPACING(px)` | letter spacing for TTF (native) — formerly `TEXT_SPACING` |
| `MOUSE_SET_CURSOR(form$)` | pointer shape: `default`, `ibeam`, `crosshair`, `hand`, `resize_ew`, `resize_ns`, `resize_nwse`, `resize_nesw`, `resize_all`, `not_allowed`, plus `warten` (wait), `arbeitet` (busy), `hilfe` (help) (under Windows the real system pointers, the hourglass spins), `kopieren` (copy), `stift` (pen), `pipette` (eyedropper) and your own from `MOUSE_CURSOR_NEW`; stays in place and takes precedence over the gui, `auto` hands the pointer back to the gui — formerly `MOUSE_CURSOR` |
| `MOUSE_SET_OFFSET(x, y)` | offset added to the mouse position before `MOUSE_SCALE` applies — when the picture sits offset in the window — formerly `MOUSE_OFFSET` |
| `MOUSE_SET_SCALE(sx, sy)` | scale for the mouse position: `MOUSEX()` = (raw + offset) · sx — when a small picture is shown enlarged; 1 = as before — formerly `MOUSE_SCALE` |
| `GUI_MENU_SET_TEXT(item, label$)` | change the label ("Pause" / "Continue") — formerly `GUI_MENU_TEXT` |
| `GUI_MENU_SET_ICON(item, image)` | icon to the left of the text (name of a built-in icon or texture handle as with `GUI_ICON_BUTTON`, -1 removes it) — formerly `GUI_MENU_ICON` |
| `GUI_MENU_SET_SHORTCUT(item, shortcut$)` | set a shortcut or remove it with `""` — formerly `GUI_MENU_SHORTCUT` |
| `GUI_LISTBOX_SET_COLOR(lb: GUI_WIDGET, i, color)` | like `GUI_LISTBOX_COLOR` — formerly `GUI_LISTBOX_COLOR` |
| `GUI_LISTBOX_SET_ICON(lb, i, image)` | icon and text colour per entry (-1 = none / theme) — formerly `GUI_LISTBOX_ICON` |
| `GUI_LISTBOX_SET_TIP(lb, i, text$)` | tooltip per entry. Without one, an entry that does not fit the row (it ends with "...") shows its whole text when hovered — formerly `GUI_LISTBOX_TIP` |
| `AUDIO_SET_CHANNEL_COUNT(n)` | remembers the number for `AUDIO_NUM_CHANNELS` -- **limits nothing**: Kira plays as many sounds at once as are started (a leftover from the mixer era) — formerly `AUDIO_SET_NUM_CHANNELS` |
| `PDF_SET_COLOR(p, color)` | `RGB(…)` — applies to text, strokes and fills; a colour with opacity is an error (`PDF_OPACITY` sets that) — formerly `PDF_COLOR` |
| `PDF_SET_FONT(p, font$, size_pt)` | font and size — formerly `PDF_FONT` |
| `PDF_SET_OPACITY(p, opacity)` | opacity 0..1 for everything that follows (watermarks) — formerly `PDF_OPACITY` |
| `GUI_GET_SCALE()` | current scale — formerly `GUI_SCALE_GET` |
| `GUI_GET_FONT()` | `(font, groesse)` of the own font, `(-1, 0)` without — formerly `GUI_FONT_GET` |
| `MOUSE_GET_CURSOR$()` | the pointer shape currently in effect (the program's, otherwise the gui's, otherwise `default`) — formerly `MOUSE_CURSOR_GET$` |
| `LIGHTING_ENABLE()` | switch lighting on (once; there is no counterpart for switching it off) — formerly `LIGHT_ENABLE` |

### Counting, done, receiving: `_COUNT`, `_LEN`, `_DONE`, `_NEXT`

| Name | What it does |
|---|---|
| `JSON_COUNT(h: ?, path: STRING)` | number of elements of a list or fields of an object — formerly `JSON_LEN` |
| `ASTAR_PATH_COUNT(g)` | number of points of the path found — formerly `ASTAR_PATH_LEN` |
| `SAMPLE_DURATION(sample: SAMPLE)` | length of the sample in seconds — formerly `SAMPLE_LEN` |
| `ARRAY_DIM_LEN(arr, n)` | length of the n-th dimension (0-based) — formerly `ARRAY_DIM_SIZE` |
| `XML_NAME_COUNT(k: XML_HANDLE, path$) AS INTEGER` | how many children of this name (next to XML_CHILD_COUNT, which counts all) — formerly `XML_COUNT` |
| `TILED_GID_COUNT(m: ?, layer_idx: INTEGER, gid: INTEGER)` | how often a tile (GID) occurs in a layer — formerly `TILED_COUNT_GID` |
| `SPRITE_DONE(sp)` | has the animation run through? (like TWEEN_DONE, VIDEO_DONE) — formerly `SPRITE_IS_FINISHED` |
| `MQTT_NEXT(handle: MQTT_HANDLE) AS BOOLEAN` | fetch the next message (like WS_NEXT, OSC_NEXT) — formerly `MQTT_NEXT_MESSAGE` |
| `MQTT_MESSAGE$(handle: MQTT_HANDLE) AS STRING` | the content of the fetched message (like WS_MESSAGE$) — formerly `MQTT_MESSAGE_PAYLOAD` |
| `MQTT_TOPIC$(handle: MQTT_HANDLE) AS STRING` | the topic of the fetched message — formerly `MQTT_MESSAGE_TOPIC` |

### Time limits: `_SET_TIMEOUT` in milliseconds

| Name | What it does |
|---|---|
| `SMTP_SET_TIMEOUT(m: SMTP, ms)` | time limit per step when sending — formerly `SMTP_TIMEOUT` |
| `MODBUS_SET_TIMEOUT(m, ms)` | how long to wait for an answer — formerly `MODBUS_TIMEOUT` |

### Releasing is `_FREE`, closing a connection `_CLOSE`

| Name | What it does |
|---|---|
| `AUDIO_CLOCK_FREE(clock)` | release a clock — formerly `AUDIO_CLOCK_REMOVE` |
| `AUDIO_EMITTER_FREE(emitter)` | release an emitter — formerly `AUDIO_EMITTER_REMOVE` |
| `AUDIO_LISTENER_FREE(listener)` | release a listener — formerly `AUDIO_LISTENER_REMOVE` |
| `AUDIO_MOD_FREE(mod: AUDIO_MOD)` | release a modulator — formerly `AUDIO_MOD_REMOVE` |
| `GUI_WIDGET_FREE(widget)` | remove a widget (the handle becomes invalid) — formerly `GUI_DESTROY` |
| `GUI_WINDOW_FREE(win)` | remove a window with its widgets — formerly `GUI_WINDOW_DESTROY` |
| `PHYS2D_BODY_FREE(w, idx)` | take a body out of the world — formerly `PHYS2D_REMOVE` |
| `PHYS3D_BODY_FREE(w, idx)` | take a body out of the world — formerly `PHYS3D_REMOVE` |
| `BT_CLOSE(handle)` | close the connection (like DB_CLOSE, NET_CLOSE) — formerly `BT_DISCONNECT` |
| `MQTT_CLOSE(handle)` | close the connection (like DB_CLOSE, NET_CLOSE) — formerly `MQTT_DISCONNECT` |
| `PDF_FREE(p)` | free the memory — formerly `PDF_CLOSE` |
| `XLSX_FREE(x)` | free memory — formerly `XLSX_CLOSE` |
| `SMTP_FREE(m)` | free the memory — formerly `SMTP_CLOSE` |
| `DB_RESULT_FREE(r)` | release a result if you do not read it to the end — formerly `DB_CLOSE_RESULT` |
| `HTTPD_CLOSE(s)` | stop the server — formerly `HTTPD_STOP` |
| `WS_SERVER_CLOSE(server)` | close the server (accepted connections stay) — formerly `WS_STOP` |

### Network

| Name | What it does |
|---|---|
| `NET_SET_TLS_CA(path$)` | your own CA (PEM file) for every following `mqtts://` connection; `""` = the public roots again — formerly `MQTT_TLS_CA` |
