# Drachenhauch for AI assistants

This page is written for AI coding assistants -- and for everyone who hands
one a Drachenhauch task. Language models have seen a lot of BASIC, but hardly
any Drachenhauch: they guess QBasic forms, count `MID$` from 1 and invent
command names. Read this page before writing code, and look commands up
instead of guessing them.

The same text comes with every runtime, in the version that belongs to it:

```bash
dhrt ki
dhrt ki befehle image_load
dhrt ki voll -o drachenhauch-ki.md
```

The first line prints this guide, the second looks commands up (by name,
part of a name or module), the third writes the guide plus every command
with its signature into a file.

The English names work as well: `dhrt ai`, `dhrt ai commands`, `dhrt ai full`.

On the website, [llms-small.txt](https://hasoschno70.github.io/Drachenhauch/llms-small.txt)
is the guide plus all commands (about 35 000 tokens), and
[llms.txt](https://hasoschno70.github.io/Drachenhauch/llms.txt) points to
the whole manual.

## Give it to your assistant

* **Project instructions:** `dhrt ki -o AGENTS.md` writes the guide into the
  project folder (or as `CLAUDE.md`, `.github/copilot-instructions.md`,
  `.cursor/rules/drachenhauch.md` -- whatever your tool reads). Use `-o`
  rather than `>`: PowerShell would write UTF-16.
* **Looking up instead of guessing:** an assistant that may run commands
  calls `dhrt ki befehle <word>` -- every command whose name contains the
  word, or all commands of a module (`dhrt ki befehle gui`), with signature
  and a short description.
* **Checking:** `dhrt --check file.dh` compiles without running and reports
  every problem as JSON (line, column, severity, message). An unknown name
  comes with the most similar real one.
* **As an MCP server:** `dhrt mcp` gives an assistant all of this as tools
  -- `guide`, `commands`, `check` and `run` (runs a program and shows its
  window as an image). Setting it up: [tools](werkzeuge.md#dhrt-mcp--server-for-ai-assistants);
  the VS Code extension registers it by itself.

## The language on one page

```basic
' A comment starts with ' (or REM). Names ignore case.
IMPORT "json"                       ' modules in quotes, before use

CONST SPEED = 220.0                 ' constant
DIM count AS INTEGER = 0            ' every variable: DIM with a type
DIM name$ AS STRING : name$ = "Anna"   ' : separates statements
DIM ratio AS FLOAT, done AS BOOLEAN    ' INTEGER and FLOAT are 64 bits

DIM nums AS ARRAY OF INTEGER = [5, 3, 9]   ' array literal, index from 0
ARRAY_PUSH(nums, 1)                        ' arrays grow
DIM grid[3, 4] AS INTEGER                  ' fixed size: 0..2 and 0..3
DIM ages AS MAP OF INTEGER                 ' STRING -> INTEGER, starts empty
ages["Anna"] = 31

DIM n AS INTEGER
FOR EACH n IN nums
    count += n
NEXT
FOR n = 10 TO 0 STEP -2
    IF n = 4 THEN CONTINUE
NEXT

FUNCTION Twice(x AS INTEGER) AS INTEGER     ' returns a value
    RETURN x * 2
END FUNCTION

SUB Greet(who AS STRING, loud AS BOOLEAN = FALSE)   ' returns nothing
    IF loud THEN
        PRINT UPPER$(who)
    ELSEIF who = "" THEN
        PRINT "nobody"
    ELSE
        PRINT f"Hello, {who}! {Twice(21)}"   ' f-string
    END IF
END SUB

CLASS Animal
    DIM name AS STRING
    SUB Init(n AS STRING)           ' constructor, called by NEW
        name = n                    ' fields without Self.
    END SUB
    FUNCTION Sound() AS STRING
        RETURN "..."
    END FUNCTION
END CLASS

CLASS Dog EXTENDS Animal
    FUNCTION Sound() AS STRING
        RETURN name + ": woof"
    END FUNCTION
END CLASS

DIM pet AS Animal : pet = NEW Dog("Rex")    ' DIM alone leaves it NIL
PRINT pet.Sound()

INTERFACE Named                     ' a contract: heads only, no END SUB
    FUNCTION Label() AS STRING
END INTERFACE
CLASS Cat EXTENDS Animal IMPLEMENTS Named   ' first EXTENDS, then IMPLEMENTS
    FUNCTION Label() AS STRING
        RETURN "cat " + name
    END FUNCTION
END CLASS
DIM tag AS Named : tag = NEW Cat("Mia")    ' takes any class that promises Named
PRINT tag.Label(); " "; tag IS Named

SELECT CASE count
    CASE 0
        PRINT "zero"
    CASE 1 TO 9, 20
        PRINT "small"
    CASE IS > 100
        PRINT "big"
    CASE ELSE
        PRINT count
END SELECT

TRY
    DIM j AS JSON_HANDLE : j = JSON_PARSE(!"{\"a\": 1}")   ' escapes only in !"..."
    PRINT JSON_GET_INT(j, "a")
CATCH e
    PRINT "error: " + e
END TRY

DIM double AS FUNCREF : double = FUNCTION(x) x * 2      ' lambda, one line
PRINT JOIN$(ARRAY_MAP(nums, double), ", ")    ' 10, 6, 18, 2
Greet(name$)
```

## Rules that differ from other languages

The assistant's habits from QBasic, VB, Python or C lead astray in these
places:

| Write | Not | Why |
|---|---|---|
| `DIM x AS INTEGER` | `x = 5` without DIM, `x%` | every variable needs DIM and a type; no type characters |
| `SLEEP(100)`, `TEXT(10, 8, "Hi")`, `x = RND()` | `SLEEP 100`, `TEXT 10, 8, "Hi"`, `x = RND` | values of a command always in parentheses; a command without values may stand alone (`CLS`) |
| `MID$(s, 0, 1)` is the first character | `MID$(s, 1, 1)` | `MID$`, `INSTR`, `INSTRREV` count from **0**; not found is **-1** |
| `DIM a[3] AS INTEGER` -> `a[0]` to `a[2]` | `DIM a(3)` | square brackets, index from 0; `DIM a[1 TO 3]` for a lower bound of your own |
| `7 / 2` is `3.5`, `7 \ 2` is `3` | | `/` always gives FLOAT; `\` and `MOD` round **down** (`-7 \ 2` is `-4`) |
| `a BAND b`, `a BOR b`, `a BXOR b` | `a AND b` for bits | `AND`/`OR`/`NOT` are logical |
| `!"line\n"`, `!"say \"hi\""` | `"line\n"` | a normal string keeps `\` literally (paths, regex); escapes only after `!` |
| `IF a = b`, `IF a <> b` | `==`, `!=` | `=` compares, `<>` is "not equal" |
| `VAL(s) = 5`, `IF ok THEN` | `s = 5` with a STRING `s`, `ok = 1` | different kinds are never equal (`"5" = 5` is FALSE) |
| `b = a[:]` | `b = a` to copy | arrays, MAPs and objects are references; `=` on them asks for the same container |
| `p = NEW Player(1, 2)` | `DIM p AS Player` alone | a class variable is NIL until `NEW`; the constructor is `SUB Init` |
| `Self.x`, `SUPER.Init(...)`, `EXTENDS` | `Me`, `this`, `INHERITS` | |
| `RETURN value` | `f = value` in `FUNCTION f` | a SUB returns nothing |
| `ELSEIF`, `END IF`, `WEND` or `END WHILE` | `ELSE IF`, `ENDIF` | |
| loops and SUBs | `GOTO`, `GOSUB`, line numbers | they do not exist |
| `TRY ... CATCH e ... END TRY`, `THROW "text"` | `ON ERROR GOTO` | the message `e` is always a STRING |
| `IMPORT "json"` | `IMPORT json` | quotes; your own files with extension: `IMPORT "helper.dh"` |
| `a + b` for strings | `a & b` | `+` with a string turns numbers into text |

More you need to know:

* **Names ignore case.** A local `n` hides a `CONST N`; a method `show`
  replaces `Show` of the parent class. Do not give two things the same name
  in different spelling.
* **A `DIM` inside a loop starts fresh in every round.**
* **A long line** continues on the next one after ` _` at its end.
* **A lambda** (`FUNCTION(x) x * 2`, `SUB() count += 1`) fits on one line
  and copies local variables when it is created; global ones it sees live.
* **Commands of a module** (everything not in `core`, see `dhrt ki befehle
  <module>`) want `IMPORT "<module>"` at the top -- without it there is a
  warning, and a type of the module (`JSON_HANDLE`, `GUI_WINDOW` ...) is an
  error.
* **Current names.** Many commands have an older second name (`LOADIMAGE`,
  `KEYPRESSED`, `OPENFILE`). Both work; write the current one
  (`IMAGE_LOAD`, `KEY_DOWN`, `FILE_OPEN`). `dhrt ki befehle` lists only
  current names.
* **Colours** are numbers: `RGB(255, 0, 0)`, `RGBA(255, 0, 0, 128)`
  (alpha 255 is opaque), constants such as `BLACK`, `YELLOW`.

## Three kinds of program

**Console:**

```basic
DIM name$ AS STRING
INPUT "Your name"; name$
PRINT "Hello, " + name$ + "!"
```

**Game** -- window first, then the loop; `FLIP()` shows the frame:

```basic
SCREEN(480, 320, "Stars")
DIM x AS FLOAT = 240.0
DIM hero AS INTEGER : hero = IMAGE_FROM_SVG("<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24'><circle cx='12' cy='12' r='11' fill='orange'/></svg>")

WHILE NOT QUIT_REQUESTED()
    DIM dt AS FLOAT : dt = DELTA()          ' seconds since the last frame
    IF KEY_DOWN(KEY_LEFT) THEN x -= 200 * dt
    IF KEY_DOWN(KEY_RIGHT) THEN x += 200 * dt
    IF KEY_HIT(KEY_SPACE) THEN PRINT "jump"
    CLS(RGB(16, 22, 36))
    DRAW_IMAGE(hero, INT(x), 150)
    TEXT(10, 8, "x = " + STR$(INT(x)))
    FLIP()
WEND
```

Images and sounds are loaded first and then used by their handle:
`IMAGE_LOAD("hero.png")`, `SOUND_LOAD("jump.wav")` + `SOUND_PLAY(s)`.
`KEY_DOWN` is "held", `KEY_HIT` "just pressed"; `MOUSE_X()`, `MOUSE_Y()`,
`MOUSE_DOWN(0)` (0 left, 1 right, 2 middle).

**Window with controls** (module `gui`):

```basic
IMPORT "gui"
SCREEN(420, 300, "Form", 1)

DIM w AS GUI_WINDOW : w = GUI_WINDOW("Hello", 10, 10, 400, 280)
GUI_LABEL(w, "Name:", 20, 20)
DIM nameBox AS GUI_WIDGET : nameBox = GUI_TEXTINPUT(w, 20, 46, 240, 30, "Name")
DIM ok AS GUI_WIDGET : ok = GUI_BUTTON(w, "OK", 270, 46, 110, 30)
DIM list AS GUI_WIDGET : list = GUI_LISTBOX(w, 20, 90, 360, 160, [])

WHILE NOT QUIT_REQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(ok) OR GUI_ENTERED(nameBox) THEN
        GUI_LISTBOX_ADD(list, "Hello, " + GUI_GET_TEXT$(nameBox) + "!")
    END IF
    CLS(RGB(30, 34, 44))
    GUI_DRAW()
    FLIP()
WEND
```

Events such as `GUI_CLICKED` hold for exactly one frame. Larger applications
are made in Drachenhauch Studio (forms in `.dhform` files, event code in
`.dh`), see [studio.md](studio.md).

## Modules

| Area | `IMPORT` |
|---|---|
| Data | `json`, `xml`, `ini`, `xlsx`, `db` (SQLite, PostgreSQL, MySQL), `save`, `zeit` (date and time), `geld` (money), `regex`, `pdf` |
| Games | `sprite`, `animfsm`, `particles`, `tiled`, `tile_collide`, `controller`, `camera`, `scene`, `astar`, `ecs`, `timer`, `tween`, `curves`, `input` |
| Graphics | core commands without import; `g3d` + `m3d` (3D), `imgfx`, `chart`, `video` |
| Physics | `physics`, `physics2d`, `physics3d` |
| Sound | `audio`, `midi` |
| Windows and forms | `gui` (windows, controls, tables, dialogs), `ui` (immediate mode) |
| Network | `net`, `html` (HTTP), `httpd`, `websocket`, `mqtt`, `smtp`, `osc`, `mdns`, `cloud` |
| Devices | `serial`, `firmata`, `modbus`, `usb`, `bt`, `wifi`, `gpio`, `webcam`, `hotplug` |

Files, text, maths, CSV, ZIP, processes and the clipboard are core commands
and need no import.

## Check what you wrote

1. `dhrt --check file.dh` -- compile errors and warnings as JSON; an empty
   list `[]` means clean.
2. `dhrt run file.dh` -- run it. A window program ends by itself after N
   frames with `dhrt run --frames 120 file.dh`; the environment variable
   `DHRT_SCREENSHOT=picture.png` saves the last frame.
3. Run-time errors name `file:line` and the cause, e.g.
   `game.dh:12: Laufzeitfehler: ...` -- the runtime speaks the language of
   the system.

## Read on

* [Language reference](sprache.md) -- every construct in detail
* [Switching over](umstieg.md) -- forms of other BASICs and what they are called here
* [Command names](builtins-namen.md) -- naming rules, old and new names
* [Quick start](schnellstart.md) -- five minutes to the first program
* the module pages `module-*.md` -- every command of a module with an example
