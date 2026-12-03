# Platform games: the hop module

Running, jumping, walking up slopes, riding on platforms: `hop` computes the
world of a platform game and reports what happens in it. Hero, things and
levels are in a small text file, maps can also come from Tiled. Drawing and
sound are up to the program. `hop` is a
[module of its own](eigene-module.md) -- a library that `IMPORT "hop"`
loads, not part of the runtime.

## Getting it

```bash
dhrt paket suche jump
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/v2026.59/drachenhauch-modul-hop.zip --als hop
```

This puts the library for all systems into `pakete/hop/`. To build it
yourself: `cargo build --release` in
[`rust/module/hop`](../../rust/module/hop/README.md), then put the library
next to the program.

## The first level

As `wald.hop` next to the program:

```text
hero
  jump_height 56

item licht
  size 8 8
  gives licht

level waldrand "Am Waldrand"
  o = licht
  map
    ..............................
    ..........o.o.................
    .........=====........o.......
    ................/##\..........
    .@............./####\.......>.
    ##############################
```

The whole game for it:

```basic
IMPORT "hop"
DIM h AS HOP = HOP_LOAD("wald.hop")
HOP_LEVEL_START(h, "waldrand")
SCREEN(480, 270, HOP_LEVEL_TITLE$(h), 2)
DIM i AS INTEGER
DIM e AS STRING
WHILE NOT QUITREQUESTED()
    DIM x AS INTEGER = 0
    IF KEY_DOWN(KEY_LEFT) THEN x = -1
    IF KEY_DOWN(KEY_RIGHT) THEN x = 1
    HOP_SET_INPUT(h, x, 0, KEY_DOWN(KEY_SPACE))
    HOP_STEP(h, DELTA())
    e = HOP_NEXT$(h)
    WHILE e <> ""
        IF e = "dead" THEN HOP_RESPAWN(h)
        e = HOP_NEXT$(h)
    WEND
    CLS(RGB(20, 24, 48))
    ' 30 x 17 tiles of 16 pixels
    DIM t AS ARRAY OF INTEGER = HOP_TILES(h, 0, 0, 30, 17)
    FOR i = 0 TO LEN(t) - 1
        IF t[i] <> 0 THEN BOX((i MOD 30) * 16, (i \ 30) * 16, (i MOD 30) * 16 + 15, (i \ 30) * 16 + 15, RGB(80, 140, 110))
    NEXT
    FOR EACH i IN HOP_THINGS(h)
        CIRCLE(HOP_THING_X(h, i), HOP_THING_Y(h, i) - 4, 4, RGB(255, 220, 130))
    NEXT
    BOX(HOP_X(h) - 6, HOP_Y(h) - 22, HOP_X(h) + 5, HOP_Y(h) - 1, RGB(200, 80, 80))
    TEXT(8, 8, STR$(HOP_COUNT(h, "licht")), RGB(255, 255, 255))
    FLIP()
WEND
```

`HOP_X` and `HOP_Y` name the **middle of the feet**. That way an image of any
size fits without knowing the hit box.

A complete game with two levels, parallax and sound is
[`examples/laternenwald`](../../examples/laternenwald/LIESMICH.md).

## The file

Without indentation stands what it is about, indented below it the lines for
it. `//` starts a comment (not inside a map, there `/` is a slope). Lengths
are pixels, speeds pixels per second, times milliseconds.

| Head | What it is | Lines below |
|---|---|---|
| `tile 16` | side of a tile, even, 4 to 256 | none |
| `hero` | the hero | see below |
| `item name` | something to collect | `size w h`, `gives count [amount]` |
| `mark name` | a spot that reports when the hero enters it | `size w h`, `checkpoint` |
| `platform name` | a platform | `size w h`, `move x y`, `time ms`, `wait ms`, `bridge` |
| `level name "Title"` | a level | `character = name`, `map` |

A platform moves by `move` and back in the same time, and waits for `wait` at
both ends. With `bridge` one can jump through it from below. Items, marks and
platforms also carry values of their own (`farbe = "gelb"`), which
`HOP_THING_GET` reads.

### The hero

Everything has a default; a hero without any lines runs and jumps at once.

| Value | Default | Meaning |
|---|---|---|
| `size w h` | 12 22 | hit box |
| `speed`, `run` | 150, 0 | walking and running (0 = cannot) |
| `accel`, `brake`, `air` | 1200, 1600, 0.7 | speeding up, braking, the share of both in the air |
| `jump_height`, `jump_time` | 56, 340 | how high the hero jumps, and after how many ms the top is reached |
| `cut` | 3 | when the key is let go, gravity pulls that much harder while rising |
| `fall`, `max_fall` | 1.4, 420 | how much faster the hero falls than rises, at most |
| `coyote`, `buffer` | 90, 110 | grace period after the edge and before landing |
| `air_jumps` | 0 | jumps in the air |
| `wall_slide`, `wall_jump` | 0, 0 | sliding down walls, pushing off |
| `dash`, `dash_time` | 0, 140 | a dash in one direction, once per touch of the ground |
| `duck` | 0 | height when ducking |
| `climb`, `swim` | 80, 100 | climbing, swimming |
| `belt` | 60 | speed of conveyor belts |
| `health`, `safe` | 1, 1000 | health and safe time after a hit |

You write the **jump height** and not force and gravity: whether the hero
gets over three tiles is in the file. `HOP_SET` changes a value during the
game, such as `air_jumps` after a find.

### The map

`.` is empty, `@` the start of the hero, `#` solid, `/` and `\` slopes, `=` a
one-way floor, `H` a ladder, `~` water, `^` spikes, `>` the goal. Everything
else gets a character of its own in the level:

| Kind of tile | What it does |
|---|---|
| `slope_up_low`, `slope_up_high` | gentle slope up to the right, two tiles |
| `slope_down_high`, `slope_down_low` | gentle slope down to the right |
| `bridge_up`, `bridge_down` | one-way slope |
| `ice` | slippery |
| `belt_left`, `belt_right` | conveyor belt |

The left and right edges are closed, at the bottom one falls out.
A thing inside a pool stands in the water.

## From Tiled or from an array

`HOP_LEVEL_LOAD` reads a map from Tiled (JSON, tiles as CSV). The kind of tile
is in the tileset in the property `kind` (`slope_up`, `ice`). If a tileset
only knows `solid`, the way `tile_collide` reads it, that works too; without
either, every tile is solid. Objects become things: their type is the name
from the `.hop` file, the type `start` is the start of the hero.

`HOP_LEVEL_NEW` takes rows of characters, for example from `mapgen` or `wfc`:

```basic
HOP_LEVEL_NEW(h, ["..........", ".@..o...>.", "##########"], "waldrand")
```

## Steps and events

`HOP_STEP` always computes with 1/120 second inside. A jump is therefore as
high at 30 as at 144 frames, and the same input gives the same game
everywhere. `HOP_SET_INPUT` takes what is **held**; the module notices the
press itself.

`HOP_NEXT$` fetches what happened, one after the other, until `""` comes:

| Event | When |
|---|---|
| `jump`, `land`, `dash`, `splash` | jumped, landed, dashed, into the water |
| `item` | something was collected (`gives` has already counted) |
| `enter`, `checkpoint` | a mark was entered; the first time it is also saved |
| `hurt`, `crush`, `dead` | hit, crushed by a platform, dead |
| `goal` | at the goal |

`HOP_EVENT_THING` names the thing, `HOP_EVENT_X` and `HOP_EVENT_Y` the place.
A spring is a mark and one line in the program:

```basic
IF e = "enter" THEN
    IF HOP_THING_KIND$(h, HOP_EVENT_THING(h)) = "pilz" THEN HOP_PUSH(h, HOP_VX(h), -440)
END IF
```

`HOP_STATE$` says what the hero is doing. The words fit as names for
`SPRITE_PLAY`.

The background moves more slowly when you multiply the camera:

```basic
DRAW_IMAGE(berge, -INT(kameraX * 0.3), 0)
```

## Commands

| Command | What it does |
|---|---|
| `HOP_LOAD(path)` | reads a file (UTF-8) |
| `HOP_NEW(source, name = "hop")` | reads a text; `name` stands in errors instead of the file |
| `HOP_FREE(hop)` | frees everything |
| `HOP_LEVELS(hop)` | the names of the levels in the file |
| `HOP_LEVEL$(hop)` | the running level, `""` without one |
| `HOP_LEVEL_TITLE$(hop, level = "")` | the title of a level, without a name that of the running one |
| `HOP_LEVEL_START(hop, level)` | starts a level; the hero's values and counts stay |
| `HOP_LEVEL_LOAD(hop, path, layer = "")` | starts a map from Tiled; `layer` picks the tile layer |
| `HOP_LEVEL_NEW(hop, rows, like = "")` | starts a level from rows of characters, with the characters of the level `like` |
| `HOP_LEVEL_WIDTH(hop)` | width of the level in pixels |
| `HOP_LEVEL_HEIGHT(hop)` | height of the level in pixels |
| `HOP_TILE_SIZE(hop)` | side of a tile |
| `HOP_TILE$(hop, column, row)` | kind of a tile (`solid`, `slope_up` …), `""` outside |
| `HOP_SET_TILE(hop, column, row, kind, image = -1)` | sets a tile; `FALSE` if the hero is in the way there |
| `HOP_TILES(hop, column, row, columns, rows)` | the image numbers of a section, row by row: character of the map or GID from Tiled, 0 = empty |
| `HOP_SET_INPUT(hop, x, y, jump, run = FALSE, dash = FALSE)` | what the player holds: direction -1 to 1, jump, run, dash |
| `HOP_STEP(hop, dt)` | moves on by the seconds that passed |
| `HOP_X(hop)` | middle of the feet for drawing |
| `HOP_Y(hop)` | height of the feet for drawing |
| `HOP_VX(hop)` | speed to the right |
| `HOP_VY(hop)` | speed downwards |
| `HOP_STATE$(hop)` | `idle`, `run`, `brake`, `jump`, `fall`, `duck`, `slide`, `climb`, `swim`, `dash`, `hurt` or `dead` |
| `HOP_FACING(hop)` | 1 = looks to the right, -1 = to the left |
| `HOP_ON_GROUND(hop)` | does the hero stand on something? |
| `HOP_PUSH(hop, vx, vy)` | pushes the hero; the controls pause for a moment |
| `HOP_SET_POS(hop, x, y)` | moves the hero there (middle of the feet); an error if there is no room |
| `HOP_SET(hop, name, value)` | changes a value of the hero |
| `HOP_GET(hop, name)` | a value of the hero, also `width` and `height`, how big it is right now |
| `HOP_HURT(hop, amount = 1)` | hurts the hero; `FALSE` while it is safe after a hit |
| `HOP_HEALTH(hop)` | the hero's health, 0 = dead |
| `HOP_RESPAWN(hop)` | puts the hero with full health at the start or the last checkpoint |
| `HOP_COUNT(hop, name)` | how much has been collected |
| `HOP_SET_COUNT(hop, name, value)` | sets a count |
| `HOP_NEXT$(hop)` | the next event, `""` = none left |
| `HOP_EVENT_THING(hop)` | its thing, -1 without one |
| `HOP_EVENT_X(hop)` | where it happened |
| `HOP_EVENT_Y(hop)` | where it happened |
| `HOP_THINGS(hop, name = "")` | the numbers of the things that are there, with `name` only those |
| `HOP_THING_KIND$(hop, thing)` | the name in the file |
| `HOP_THING_X(hop, thing)` | middle of the thing |
| `HOP_THING_Y(hop, thing)` | its lower edge |
| `HOP_THING_STATE$(hop, thing)` | `idle`, `on` (a mark that was entered) or `gone` (collected) |
| `HOP_THING_GET(hop, thing, name [, fallback])` | an own value, also `width` and `height` |

## Limits

Slopes up to 45 degrees, no rotating platforms, no loops (that is what
`physics2d` is for). A level has at most 4 million tiles. The module does not
know enemies, switches and doors yet; today a door is `HOP_SET_TILE`, a hit
`HOP_HURT`.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`, with file and
line:
`HOP_LOAD: wald.hop:12: the level does not know the character 'x'`,
`HOP_SET_POS: at 8, 40 there is no room for the hero`. After `HOP_FREE` the
handle reports like any other.

The design with the decisions is in
[intern/entwurf-modul-hop.md](../intern/entwurf-modul-hop.md) (German).
