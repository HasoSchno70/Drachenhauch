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
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-hop/drachenhauch-modul-hop.zip --als hop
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
IMPORT "hop/view.dh"
DIM h AS HOP = HOP_LOAD("wald.hop")
HOP_LEVEL_START(h, "waldrand")
SCREEN(480, 270, HOP_LEVEL_TITLE$(h), 2)
DIM v AS HopView = NEW HopView(h, 480, 270)
DIM e AS STRING
WHILE NOT QUITREQUESTED()
    v.Control()
    HOP_STEP(h, DELTA())
    e = HOP_NEXT$(h)
    WHILE e <> ""
        IF e = "dead" THEN HOP_RESPAWN(h)
        e = HOP_NEXT$(h)
    WEND
    v.Draw()
    TEXT(8, 8, STR$(HOP_COUNT(h, "licht")), RGB(255, 255, 255))
    FLIP()
WEND
```

`HopView` comes with the module and draws everything as simple shapes. `Control`
reads the arrow keys or WASD, Space and the gamepad; with two players `Control(0)`
uses WASD and `Control(1)` the arrow keys. X shoots, if the hero can. While both directions are held, the new
one counts: that way you turn quickly in mid-air. A mark with a value of its own
`text = "..."` is a sign. Your own images and colours can follow piece by piece:

```basic
v.SetImage("hero", LOADIMAGE("heldin.png"), 4)
v.SetImage("licht", LOADIMAGE("licht.png"))
v.SetTile("#", LOADIMAGE("erde.png"))
v.SetColor("sky", RGB(90, 160, 220))
```

`SetTileset(image)` takes the tileset of a map from Tiled, `ShowBoxes(TRUE)`
shows the hit boxes.

### Weather and background

Rain, snow, leaves and fog are part of the level, and `HopView` draws them:

```text
level schlucht
  weather = "snow"
  weather_wind = -20
  fog = 0.3
```

`weather` is `"rain"`, `"snow"` or `"leaves"`. `weather_amount` says how much of it
(default 1), `weather_wind` where it blows, in pixels per second. `fog` goes from 0 to 1
and hides first what is far away. Under a roof it does not rain. The hero feels nothing of
the weather: for that there is [slippery ground](#slippery-ground) and marks with `wind`.

It also works from the program, along with a background that moves more slowly than the
level (0 stands still, 1 moves with it). What comes first is farthest away:

```basic
v.AddBackground(LOADIMAGE("berge.png"), 0.2)
v.AddHills(RGB(34, 40, 78), 0.4, 80)
v.SetWeather("rain", 1.5, -60)
v.SetFog(0.5)
```

Whoever draws everything else can take the weather alone: `Behind` after the background,
`Front` after the world, both without a camera. The numbers are the corner of the camera
and the part of the screen.

```basic
DIM wetter AS HopWeather = NEW HopWeather(h)
wetter.Behind(kx, ky, 0, 0, 480, 270)
wetter.Front(kx, ky, 0, 0, 480, 270)
```

### Drawing it yourself

```basic
HOP_CAMERA_SET(h, 480, 270)
CAMERA_SET(INT(HOP_CAMERA_X(h)), INT(HOP_CAMERA_Y(h)))
' 30 x 17 tiles of 16 pixels
DIM t AS ARRAY OF INTEGER = HOP_TILES(h, 0, 0, 30, 17)
FOR i = 0 TO LEN(t) - 1
    IF t[i] <> 0 THEN DRAWIMAGE(erde, (i MOD 30) * 16, (i \ 30) * 16)
NEXT
FOR EACH i IN HOP_THINGS(h)
    CIRCLE(HOP_THING_X(h, i), HOP_THING_Y(h, i) - 4, 4, RGB(255, 220, 130))
NEXT
DRAWIMAGE(heldin, HOP_X(h) - 8, HOP_Y(h) - 24)
CAMERA_RESET()
```

`HOP_X` and `HOP_Y` name the **middle of the feet**. That way an image of any
size fits without knowing the hit box.

A complete game with six levels, enemies, parallax and sound is
[`examples/laternenwald`](../../examples/laternenwald/LIESMICH.md).

## Painting levels

The module comes with an editor, too:

```bash
dhrt run pakete/hop/editor.dh -- wald.hop
```

The left button paints what is selected on the right, the right button erases. `F5` tries the
level out, with Shift from where the mouse is.

| Input | What it does |
|---|---|
| Shift + drag | fills a rectangle, with the right button it empties one |
| Ctrl + click | picks up what is there |
| dragging an edge | makes the level larger or smaller |
| wheel, arrow keys, middle button | zoom, scroll, move |
| Ctrl + Z, Ctrl + Y, Ctrl + S | undo, redo, save |
| Page Up, Page Down, `+` at the top | another level, a new level |

The editor changes only the map and adds the characters a level needs (`o = licht`). The hero,
enemies and things are still written in the file; save it, and the editor shows them at once.
It does not go along with anything `hop` cannot read, such as a level without a start. If the
file does not exist yet, saving creates it.

## The file

Without indentation stands what it is about, indented below it the lines for
it. `//` starts a comment (not inside a map, there `/` is a slope). Lengths
are pixels, speeds pixels per second, times milliseconds.

| Head | What it is | Lines below |
|---|---|---|
| `tile 16` | side of a tile, even, 4 to 256 | none |
| `hero` | the hero | see below |
| `item name` | something to collect | `size w h`, `gives count [amount]`, `heals n`, `safe ms`, `boost value number [ms]`, `boost value number hit`, `ride`, `back ms` |
| `mark name` | a spot that reports when the hero enters it | `size w h`, `checkpoint`, `air`, `bounce px`, `launch x [y]`, `wind x y`, `opens door [ms]`, `toggles door`, `holds door [ms]`, `leads mark [direction] [ms]`, `cannon x y [ms]` |
| `platform name` | a platform | `size w h`, `move x y`, `loop`, `time ms`, `wait ms`, `bridge`, `grip x`, `blink ms [ms] [ms]`, `falls ms`, `back ms`, `tilt [degrees] [ms]` |
| `enemy name` | an enemy | see below |
| `shot name` | a shot | `size w h`, `speed`, `gravity`, `damage`, `time ms`, `aim`, `friendly` |
| `door name` | a door | `size w h`, `key count [amount]`, `open`, `grip x` |
| `block name` | a block that can break | `size w h`, `head`, `hit`, `step ms`, `bridge`, `grip x`, `drops name`, `back ms` |
| `crate name` | a crate to push and throw | `size w h`, `heavy`, `grip x` |
| `rope name` | a rope to swing on | `length px` |
| `level name "Title"` | a level | `character = name`, own values, `room`, `secret`, `loop`, `scroll x [y]`, `flood`, `wheel`, `map` |
| `world name "Title"` | a world map above the levels (see [World map](#world-map)) | `character = level`, `map` |

A platform moves by `move` and back in the same time, and waits for `wait` at
both ends. Every further line `move` continues the way, `time` is for all of
it. With `loop` the platform goes straight from the last point to the start
instead of turning back. With `bridge` one can jump through it from below.

With `blink 2000 1000` it is solid for two seconds and lets everyone through for
one, again and again, also while it moves. A third number makes it start that much
later. So two platforms take turns:

```text
platform rot
  blink 1500 1500
platform blau
  blink 1500 1500 1500
```

While someone is inside, it stays passable. As long as one can pass, its state is
`open`; `HOP_THING_GET(h, i, "left")` says in how many milliseconds it changes.

With `falls 400` it falls 0.4 seconds after someone stepped on it, with everything
standing on it. On the ground it breaks (`break`). Two seconds later it is back, `back`
changes that. It squashes whoever it falls on, except with `bridge`. While it trembles
or falls, its state is `on`.

```text
platform ast
  bridge
  falls 400
  back 3000
```

Every thing also carries values of its own (`farbe = "gelb"`), which `HOP_THING_GET` reads and
`HOP_THING_SET` changes. Those of a level are read by `HOP_LEVEL_GET`; there the name has
at least two characters (`musik = "wald.ogg"`).

### The hero

Everything has a default; a hero without any lines runs and jumps at once.

| Value | Default | Meaning |
|---|---|---|
| `size w h` | 12 22 | hit box |
| `speed`, `run` | 150, 0 | walking and running (0 = cannot) |
| `accel`, `brake`, `air` | 1200, 1600, 0.7 | speeding up, braking, the share of both in the air: the more, the faster the hero turns in a jump |
| `momentum` | 0 | how fast the hero gets downhill (0 = no faster than usual) |
| `jump_height`, `jump_time` | 56, 340 | how high the hero jumps, and after how many ms the top is reached |
| `cut` | 3 | when the key is let go, gravity pulls that much harder while rising |
| `fall`, `max_fall` | 1.4, 420 | how much faster the hero falls than rises, at most |
| `coyote`, `buffer` | 90, 110 | grace period after the edge and before landing |
| `air_jumps` | 0 | jumps in the air |
| `glide` | 0 | sinks this fast while jump is held (0 = cannot glide) |
| `pound` | 0 | pounds down this fast when down is pressed in the air (0 = cannot) |
| `wall_slide`, `wall_jump` | 0, 0 | sliding down walls, pushing off |
| `ledge` | 0 | holds on to ledges and takes this many ms to pull up |
| `dash`, `dash_time` | 0, 140 | a dash in one direction, once per touch of the ground |
| `duck` | 0 | height when ducking |
| `roll`, `spin` | 0, 0 | height when rolling, and how fast the hero dashes off when charged up (0 = cannot) |
| `grow` | 0 | this many pixels taller than usual |
| `climb`, `swim` | 80, 100 | climbing (0 = neither ladders nor ropes), swimming |
| `breath` | 0 | for so many ms the air lasts under water (0 = for ever) |
| `push` | 50 | pushes crates at this speed, at most 120 (0 = cannot) |
| `belt` | 60 | speed of conveyor belts |
| `grip` | 0 | how well the hero holds at least, even on ice (1 = never slips) |
| `health`, `safe` | 1, 1000 | health and safe time after a hit |
| `shoot shot ms [count]` | | what the hero shoots, the pause after it and what each shot costs |
| `scatter item [number]` | | instead of health a hit costs what the hero has collected of it; at most this many (32) fly about |
| `hook rope [px]` | | a grappling hook with this rope, reaching that far (160) |

You write the **jump height** and not force and gravity: whether the hero
gets over three tiles is in the file. `HOP_SET` changes a value during the
game.

With `breath` the air runs short while diving. Once it is gone, every second costs one
health (`drown`). With the head above water or at a mark with `air`, such as bubbles,
the hero breathes again. `HOP_GET(h, "breath_left")` says how much is left.

### What items give

`boost` changes a value of the hero: `1` replaces it, `+60` adds to it. With a time
after it, it lasts only that long, otherwise for ever. `heals` gives health back, `safe`
protects from hits for a while, and with `back` the item returns.

```text
item feder
  boost air_jumps 1
item beere
  boost speed +60 6000
  back 9000
item herz
  heals 1
```

A `boost` helps all players. Getting the same one again only makes it last longer.
`HOP_BOOST_LEFT(h, "speed")` says how long it still lasts; when it wears off, the event
`fade` comes. It also ends when everyone starts again.

With `hit` instead of a time it lasts until the next hit, and that one costs no health
then. It goes well with `grow`: the hero grows as soon as there is room overhead, and
shrinks when something hits them.

```text
item trank
  boost grow 12 hit
```

### Losing rings

```text
hero
  health 1
  scatter ring
item ring
  gives rings
```

With `scatter` a hit costs no health as long as the hero has something of the count the
item gives. The count is empty afterwards, and what it was flies out of the hero as such
items, at most 32 (or the number after the name, 0 = none). They bounce across the ground,
and after three quarters of a second the hero can collect them again. After a good four
seconds they are gone; during the last one and a half they flicker in the drawing helper,
and `HOP_THING_GET(h, i, "left")` says how long they stay. After `hurt` comes the event
`scatter`. If the hero has nothing, the hit costs health as usual, and a `boost` until the
next hit catches it first. The lost ones do not go into a saved game.

A hero with `ledge` holds on when it presses against a wall while falling and
its head reaches the edge. Jump or up pulls it up, down lets go.

### Grappling hook

```text
hero
  hook ranke 200
rope ranke
```

`HOP_HOOK(h, dx, dy)` throws the hook in this direction. It catches the first solid tile
it meets within reach, but only above the hero's hand and only while she is in the air
(not on a rope, not in water). Then she hangs from a rope of the kind `hook` names and
swings as on any other: running gives momentum, up and down climbs, jumping lets go
(events `hook` and `jump`). As soon as nobody hangs from it the rope is gone; it does not
go into the saved game. `HOP_HOOK` returns whether it caught.

```basic
IF KEY_HIT(KEY_Z) THEN HOP_HOOK(h, HOP_FACING(h), -2)
```

### Mounts

```text
item pferd
  size 24 16
  ride
  boost speed 260
  boost jump_height +30
  back 5000
```

An item with `ride` is not collected, it carries the hero: whoever touches it gets on
(event `mount`), if there is room for both above it. Then the hero stands on it, is
taller by its height, and its `boost` lines apply to the hero, to that hero alone and
without a time limit, until they get off. Ducking, rolling, climbing, ropes and crates do
not work while riding.

The mount takes a hit for the hero: no health is lost, the hero is knocked back and safe
for a while, and the mount runs off (`dismount`); with `back` it stands at its place again
later. The same happens when the hero dies, goes through a pipe or is moved.
`HOP_DISMOUNT(h)` lets the hero get off, and the mount stays where it is; the hero can get
on again once they have let go of it.

`HOP_GET(h, "mount")` gives the mount (-1 = none), `width` and `height` the hero without
it, `HOP_Y` the height of the hero's feet on it. The mount moves along under the hero and
faces where the hero faces (`HOP_THING_FACING`); its state is `carried`.

### Enemies

An enemy has the same body as the hero: it walks up slopes, rides on platforms
and knows all the hero's values (`speed`, `jump_height`, `health` …), with
defaults of its own (40, 32, 1). These lines say what it wants, in any
combination:

| Line | What it does |
|---|---|
| `walk` | walks and turns around at walls |
| `edge` | also turns around at edges |
| `bump` | also turns around at other enemies on the ground; when chasing, it stops behind them |
| `crawl` | crawls along floors, walls and ceilings, around corners too; with `edge` it stays on its side |
| `hop ms` | jumps this often; without `walk` it only moves on while jumping |
| `chase px` | walks towards the hero when it is this close |
| `fly` | flies, with `move x y`, `loop`, `time ms`, `wait ms` like a platform |
| `wave px [ms]` | floats up and down while doing so |
| `shoot shot ms [number]` | shoots this often when the hero is at most 20 tiles away; several shots make a fan, 18 a ring |
| `calls name ms [number]` | calls another enemy this often, as long as fewer than `number` (3) of them are there |
| `phase name n` | turns into another enemy as soon as it has only `n` health left, see [Bosses](#bosses) |
| `stomp n` | a jump on its head costs it this much health (1); with 0 it hurts the hero |
| `shell speed [ms] [walls]` | a jump on its head sends it into its shell instead, for this long (5000); not with `fly` |
| `damage n` | a touch costs the hero this much (1); with 0 it only reports `enter` |
| `drops name`, `back ms` | drops something; comes back after this time |
| `free` | the program steers it |

```text
enemy frosch
  size 14 12
  speed 70
  hop 900
  edge

shot dorn
  aim

enemy distel
  shoot dorn 1700
  stomp 0
```

Walking or jumping into a shell kicks it away. It slides off at this speed, hits
enemies, breaks blocks with `hit` and turns round at walls, as often as given (2). At the next one
it stays. It hurts the hero when it comes towards them; a jump on it stops it.

An enemy with `crawl` begins on the floor. If it hangs in the air in the level, it holds on to
the ceiling above it or to the wall beside it, as long as that is at most one tile away.
With `chase` it drops from the ceiling onto the hero. A hit throws it down. Its place in the
level does not turn with it, so it is best as wide as it is high. The picture is turned by
`angle` degrees:

```basic
DRAW_IMAGE(kaefer, x, y, angle_deg: HOP_THING_GET(h, i, "angle"), flip_x: HOP_THING_FACING(h, i) < 0)
```

`HOP_THING_SET_INPUT` steers an enemy with `free`, like `HOP_SET_INPUT` the
hero. That makes an enemy with rules of its own, if you like with the module
[`behavior`](modul-behavior.md):

```basic
DIM boss AS INTEGER = HOP_THINGS(h, "boss")[0]
' It comes closer and jumps while the hero is in the air.
HOP_THING_SET_INPUT(h, boss, SGN(HOP_X(h) - HOP_THING_X(h, boss)), 0, NOT HOP_ON_GROUND(h))
```

### Bosses

```text
enemy kroete
  size 28 24
  health 6
  hop 1000
  boss = "Der Muehlenwirt"
  phase spucker 4
  drops schluessel

enemy spucker
  size 28 24
  shoot blase 1800 3
  phase flitzer 2

enemy flitzer
  size 22 19
  speed 115
  hop 700
  calls frosch 1800 2

shot blase
  aim
```

Every phase is an enemy with lines of its own. With four health left the toad turns into
the `spucker`, with two into the `flitzer`. It keeps its health and its place in the level.
What it drops and whether it comes back is decided by its first form. After each change
nothing hits it for a second, and it hurts nobody either. The event `phase` arrives, and
`HOP_THING_KIND$` names the new form. `HOP_THINGS(h, "kroete")` finds it in every phase.
When the hero starts again, the fight starts again too.

`HopView` gives an enemy with an own value `boss` a health bar with that name, as long as it
is in sight. Whoever draws it themselves takes `health` and `max_health` from
`HOP_THING_GET`. Each form has its own picture (`v.SetImage("spucker", ...)`).

### Gates

A mark with `leads` takes the hero to another one. If it leads to its own name, it joins
all gates of that kind in turn, so with two of them there and back. With `up` or `down`
after it, the hero only goes through when standing there and pressing that direction, as
with a front door or a pipe; with `left` or `right` one pushes against a pipe in the
wall. Whoever has arrived lets go of the direction before going in again.

```text
mark tunnel
  size 16 24
  leads tunnel up
mark falle
  leads keller
mark keller
```

A time behind it turns the gate into a pipe: `leads keller down 600` pulls the hero in
(event `pipe`, state `pipe`), and only 600 milliseconds later she comes out at the other
end (`warp`). Nothing hits her on the way.

### Cannons

```text
mark kanone
  size 24 24
  cannon 300 -420
mark spaetzuender
  cannon 0 -600 1500
```

A mark with `cannon x y` takes the hero in when she gets into it: she then stands in its
middle, invisible (state `cannon`), and nothing hits her. On jump the cannon shoots her
out, that many pixels per second to the right and down (event `fire`); with a time
behind it by itself after that many milliseconds. Whoever falls in holding jump lets go
of it first. What the barrel looks like and where it points is drawn by the program; the
drawing helper only makes the hero disappear.

### Doors, switches, blocks, crates, ropes

A mark opens a door when it is entered (`opens`), switches it every time
(`toggles`) or keeps it open while somebody stands on it (`holds`, an enemy or
a crate too). A door with `key` takes the key when it is touched. No door closes on
somebody.

With a time a switch goes back by itself: `opens gitter 5000` after five seconds,
`holds gitter 5000` five seconds after the last one has left it. Stepping on it again
gives the full time again. `HOP_THING_GET(h, i, "left")` tells how much is left. If the door
is open at first (`open`), the switch closes it, and lying flat it becomes a bridge
for a while:

```text
mark glocke
  opens lichtsteg 5000
door lichtsteg
  size 48 6
  open
```

```text
item schluessel
  gives schluessel
door tor
  size 8 32
  key schluessel
mark hebel
  opens gitter
door gitter
```

A block breaks when the hero jumps against it from below (`head`), when a blow,
a shot of its own or a pound hits it (`hit`), or some time after the hero stepped on
it (`step`). A mark with `bounce 100` throws the hero 100 pixels up, one with
`launch` pushes them on (see [Momentum and rolling](#momentum-and-rolling)), one with
`wind 0 -120` carries them upwards.

A crate (`crate`) is pushed along by the hero, several at once too. Crates
fall, ride on platforms, can be stacked and carry whoever stands on them. They
do not go up a slope. Whoever gets one on the head is flat. A crate that falls
out of the level is back in its place after a second, and with `HOP_RESPAWN` all
of them are: a puzzle that went wrong starts again that way.

```text
crate stein
mark platte
  size 16 4
  holds tor
```

The hero can also lift a crate, unless it is `heavy`. Overhead it blocks nobody,
but the hero is taller by its height, does not climb and grabs no rope. A
thrown crate hits enemies and breaks blocks like a blow. The program decides
which key does it:

```basic
IF KEY_HIT(KEY_X) THEN
    IF HOP_CARRIED(h) >= 0 THEN HOP_THROW(h) ELSE HOP_LIFT(h)
END IF
```

A rope (`rope`) hangs from the upper edge of its tile. Whoever touches it in
the air holds on and takes the momentum along. Left and right gain momentum,
up and down climb, jumping lets go in flight, down and jump drops off. Each
rope has room for one. `HOP_THING_X` and `HOP_THING_Y` name its end, the hook
is in `top_x` and `top_y`:

```basic
LINE(HOP_THING_GET(h, i, "top_x"), HOP_THING_GET(h, i, "top_y"), HOP_THING_X(h, i), HOP_THING_Y(h, i), RGB(104, 158, 100))
```

### The map

`.` is empty, `@` the start of the hero, `#` solid, `/` and `\` slopes, `=` a
one-way floor, `H` a ladder, `~` water, `^` spikes, `>` the goal. Everything
else gets a character of its own in the level:

| Kind of tile | What it does |
|---|---|
| `slope_up_low`, `slope_up_high` | gentle slope up to the right, two tiles |
| `slope_down_high`, `slope_down_low` | gentle slope down to the right |
| `slope_up_flat1` to `slope_up_flat4` | gentler still, up over four tiles (1 = the lowest) |
| `slope_down_flat4` to `slope_down_flat1` | the same, down |
| `steep_up_low`, `steep_up_high` | steep slope up to the right, two tiles stacked; too steep to walk up, whoever stands on it slides down (unless with `grip`) |
| `steep_down_high`, `steep_down_low` | the same, down to the right |
| `bridge_up`, `bridge_down` | one-way slope |
| `ice` | slippery, like `solid grip 0.12` |
| `belt_left`, `belt_right` | conveyor belt |

The left and right edges are closed, at the bottom one falls out.
A thing inside a pool stands in the water.

### Rising water

```text
level brunnen
  flood 20 4 30000
  map
    ...
```

`flood row` puts a water surface over the whole level: below the top edge of that row
every empty tile is water, with everything `~` does (swimming, `splash`, `breath`).
`flood row target ms` makes it rise or fall to row `target` within that many
milliseconds; then it stays. With `loop` behind it, it keeps going back and forth, like
the tide. Rows are counted in tiles from 0.

In the program `HOP_WATER_Y(h)` says where the surface is right now (in pixels), and
`HOP_WATER_SET(h, y, ms)` moves it there, for instance when a switch drains the pool.
The bottom of the level (`HOP_LEVEL_HEIGHT`) means: no water. On a new start
(`HOP_RESPAWN`, `HOP_RESTORE`) the water stands as `flood` says again; whoever wants it
otherwise sets it afterwards. `HOP_TILE$` stays `empty`, and the drawing helper paints
the water over the empty tiles.

### Secret rooms

```text
level hoehle
  secret 12 3 6 2
  secret 16 5 2 3
```

`secret column row columns rows` covers part of the map, counted in tiles from 0. It looks
like earth until somebody goes in; then the event `secret` arrives, and the wall in front
fades. The room itself is painted into the map as it is, with a way in. Rectangles that
touch are one room, even around a corner.

`HOP_SECRETS(h)` counts the rooms of the level, `HOP_SECRETS(h, TRUE)` those that have been
found. They stay found after a respawn and in a saved game, until the level starts anew. The
editor shows them half transparent. Whoever draws everything themselves asks `HOP_COVER` how
much a tile is covered.

### Slippery ground

`grip` after a kind of tile says how well it holds, from 1 (firm) to 0 (slick as glass).
`platform`, `door`, `block` and `crate` have a line of their own for it:

```text
platform scholle
  grip 0.1

level see
  e = slope_down grip 0.12
  m = solid grip 0.4
```

The less grip, the slower the hero gets going and the further they slide after letting
go. On a slope with less than about 0.2 they glide down by themselves and only get up
with a run-up. While they slide without any input, their state is `slip`.

Crates slide too where the grip is below 0.5: after a nudge they keep going, and down a
slick slope they go by themselves. With 0 only something in the way stops them, or the end
of the ice. On their way they hit enemies as if thrown.

Enemies slide just the same. One that should not gets `grip 1`, and as an item that
makes crampons:

```text
item steigeisen
  boost grip 1 10000
```

### Momentum and rolling

```text
hero
  momentum 330
  roll 12
  spin 340

mark windhose
  launch 330
mark zweig
  launch 150 -330
```

With `momentum` the hero gets faster than usual downhill and slower uphill. Extra speed
lasts for a while as long as that direction is held. Where a slope ends, a fast hero flies
on past it: that makes a ramp.

With `roll` the hero rolls up as soon as down is pressed while running. Rolling, they speed
up on every slope, hit enemies that can be stomped, and break blocks with `hit`. A jump
ends it, otherwise they roll until they have almost stopped.

With `spin` they charge up while standing: hold down, tap jump up to three times, and let
go. Until then their state is `spin`, afterwards `roll`.

A mark with `launch` pushes the hero on when they enter it, with a second number also up or
down. Whoever is faster already stays so.

All of this is best put into an item (`boost momentum 330`, `boost roll 12`): without
`momentum` and `roll` a level plays as always.

### Loops

```text
level rollberg
  loop 91 25 6 280
```

`loop column row size [speed]` sets up a loop: a circle as wide and high as `size` tiles,
with its upper left corner in this tile. It stands on the ground below, and the map is
empty inside its square. When the hero passes through its middle at the bottom, the event
`loop` arrives, and they ride up along the inside.

In a loop only momentum counts, there is no steering; jumping works, away from the track
towards the middle. Whoever is at least as fast as `speed` at the bottom (300 pixels per
second) goes all the way round and runs on behind it. A little slower, they fall off at the
top; slower still, they roll back, and whoever is not half as fast simply runs through below.
If a solid tile stands in the circle, they fall out there.

The loop is not a tile. `HOP_LOOPS`, `HOP_LOOP_X`, `HOP_LOOP_Y` and `HOP_LOOP_RADIUS` say
where to draw it, and `HOP_ANGLE` how far the hero is tilted in it. The drawing helper draws
the ring (colour `loop`) and tilts the hero about their feet.

### Ferris wheels

```text
platform gondel
  size 24 6
level a
  wheel 12 6 64 8000 4 gondel
```

`wheel column row radius ms count platform` hangs that many gondolas on a circle around the
middle of this tile, evenly spread. In `ms` milliseconds they go round once, clockwise; a
negative time turns the other way. The gondolas stay level (the middle of their top edge
lies on the circle) and carry whoever stands on them, like any moving platform. Where they
are follows from the time alone.

`HOP_THING_GET(h, i, "hub_x")` and `"hub_y"` give the hub of a gondola. The drawing helper
draws the spokes (colour `loop`).

### Seesaws

```text
platform wippe
  size 64 6
  tilt 20 500
```

With `tilt` a platform is a seesaw: it turns about its middle and tips towards the side
with more weight on it (heroes, enemies, crates; the further out, the more), up to
`degrees` (1 to 45, default 20) in `ms` milliseconds (default 500). With no weight, or
weight right in the middle, it levels out again. Whoever stands on it goes up and down
with it; tilted, one walks on it like on a slope of tiles. When an end hits a tile, it
tips no further. A seesaw does not move (`move`).

`HOP_THING_GET(h, i, "angle")` says how far it is tipped (degrees, positive = right side
lower). The drawing helper draws it tilted, an image too.

## From Tiled or from an array

`HOP_LEVEL_LOAD` reads a map from Tiled (JSON, tiles as CSV). The kind of tile
is in the tileset in the property `kind` (`slope_up`, `ice`), how well it
holds as a number in `grip`. If a tileset
only knows `solid`, the way `tile_collide` reads it, that works too; without
either, every tile is solid. Properties of the map are own values of the level (`weather`). Objects become things: their type is the name
from the `.hop` file, the type `start` is the start of the hero, a rectangle
of the type `room` is a room of the camera, one of the type `secret` a secret room, one
of the type `loop` a loop (its speed in the property `speed`).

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
| `jump`, `land`, `dash`, `grab`, `splash` | jumped, landed, dashed, at a ledge or a rope, into the water |
| `hook` | the grappling hook caught |
| `mount`, `dismount` | got on a mount, got off it (`HOP_EVENT_THING` gives it) |
| `item` | something was collected (`gives` has already counted) |
| `roll`, `charge` | started to roll, charged up a bit |
| `loop` | rode into a loop |
| `pound`, `warp` | came down pounding, went through a gate |
| `pipe`, `fire` | went into a pipe, was shot out of a cannon |
| `enter`, `checkpoint` | a mark was entered; the first time it is also saved |
| `secret` | a secret room was found |
| `spring`, `switch`, `door`, `locked` | spring or `launch`, switch, a door opened or closed, the key is missing |
| `stomp`, `kick`, `hit`, `kill` | jumped on an enemy, kicked its shell away, hit it, it is defeated |
| `phase`, `call` | an enemy enters its next phase, it calls another one |
| `break`, `burst` | a block broke or a crate was crushed, a shot struck something |
| `shoot` | the hero shot |
| `hurt`, `crush`, `drown`, `dead` | hit, crushed by a platform or crate, out of air, dead |
| `scatter` | instead of health the hit cost what `scatter` names |
| `fade` | a `boost` with a time or until a hit is over |
| `goal` | at the goal |

`HOP_EVENT_THING` names the thing, `HOP_EVENT_X` and `HOP_EVENT_Y` the place.
The program decides what comes of it:

```basic
IF e = "item" THEN
    IF HOP_THING_KIND$(h, HOP_EVENT_THING(h)) = "feder" THEN HOP_SET(h, "air_jumps", 1)
END IF
```

For `stomp`, `HOP_EVENT_VALUE` says which stomp in a row it was: if the hero bounces from
one enemy to the next without touching the ground in between, it counts 1, 2, 3 …, and
only landing starts again at 1. What a chain is worth is up to the program:

```basic
IF e = "stomp" THEN punkte = punkte + 100 * HOP_EVENT_VALUE(h)
```

### Shooting and hitting

`shoot` in `hero` says what the hero shoots. The shot needs `friendly`: that way it
hits enemies instead of the hero. With a count behind it every shot costs one of
them, and an item fills it up:

```text
hero
  shoot funke 250 glut
shot funke
  friendly
item glut
  gives glut 10
```

```basic
IF KEY_DOWN(KEY_X) THEN HOP_SHOOT(h)
IF KEY_HIT(KEY_C) THEN HOP_ATTACK(h, 20)
```

You may call `HOP_SHOOT` every frame, it keeps the pause by itself. How many shots are
left is in `HOP_GET(h, "shots")`. `HOP_THING_ADD` puts shots in other directions into the
level, and `HOP_THING_PUSH` steers them.

## Saved games

`HOP_SAVE$` returns a text: the level, the last checkpoint, counts, the hero's
values, what has been achieved in the level and which levels are done. `HOP_RESTORE` starts there
again, with full health. A state survives changes to the map.

```basic
IF e = "checkpoint" THEN FILE_WRITE("wald.stand", HOP_SAVE$(h))
' and at the start
IF FILE_EXISTS("wald.stand") THEN HOP_RESTORE(h, FILE_READ$("wald.stand"))
```

`HOP_STATE$` says what the hero is doing. The words fit as names for
`SPRITE_PLAY`.

## World map

```text
world insel "Die Insel"
  1 = waldrand
  2 = hoehle
  3 = gipfel
  map
    @-1-2
    ..|..
    ..+-3
```

A `world` block is a map above the levels: `@` is the start, every other
character a level (`character = level`), `-`, `|` and `+` are paths, `.` is
empty. A path leads from node to node and may turn corners but not branch; a
crossing is a node. A field of the world map is as large as a tile.

The hero walks a path when one of its ends is done: a level is done as soon as
a hero has reached its goal (`HOP_LEVEL_DONE`), the start always is. So every
level done opens the paths leading away from it.

```basic
IMPORT "hop"
IMPORT "hop/view.dh"
DIM h AS HOP = HOP_LOAD("insel.hop")
SCREEN(480, 270, "Insel", 2)
DIM v AS HopView = NEW HopView(h, 480, 270)
DIM wahl AS STRING
HOP_WORLD_START(h, "insel")
WHILE NOT QUITREQUESTED()
    wahl = v.ControlWorld()
    IF wahl <> "" THEN
        HOP_LEVEL_START(h, wahl)
        ' ... play the level until "goal" or given up ...
        HOP_WORLD_START(h, "insel")
    END IF
    v.DrawWorld()
    FLIP()
WEND
```

`HOP_WORLD_START` puts the hero at the node of the level started last,
otherwise at the start. `HOP_WORLD_GO(h, dx, dy)` sets off, `HOP_WORLD_STEP(h, dt)`
walks on, `HOP_WORLD_LEVEL$` says which level it stands at. Whoever draws
themselves asks `HOP_WORLD_ROWS` and per field `HOP_WORLD_STATE$` (`path`,
`start`, `done`, `open`, `locked`). `HopView.DrawWorld` draws paths and nodes in
the colours of these names (`SetColor("done", ...)`) and the hero;
`ControlWorld` walks with arrows, WASD or stick and returns the level when
space or Enter is pressed there.

What is done is in the saved game (`HOP_SAVE$`); whoever keeps their own sets
it with `HOP_LEVEL_SET_DONE`.

## Camera

`HOP_CAMERA_SET` says how many pixels of the world fit into the picture. After
that `HOP_CAMERA_X` and `HOP_CAMERA_Y` name the upper left corner:

```basic
HOP_CAMERA_SET(h, 480, 270)
' in every frame, after HOP_STEP
CAMERA_SET(INT(HOP_CAMERA_X(h)), INT(HOP_CAMERA_Y(h)))
```

The camera only follows once the hero leaves a quiet zone (`zone`, 16 pixels),
then looks ahead in the direction of the run (`ahead`, 40 pixels) and does not
bob along with every jump. It stays inside the level. If it should stay in one
part of it as long as the hero is there, the level gets rooms. The four
numbers are column, row, width and height in tiles:

```text
level muehle
  room 0 0 57 20
  room 57 0 61 20
```

With `scroll` the camera moves on by itself, this many pixels per second to the right and
down (negative: to the left and up). Its edge takes the hero along. If a wall pushes
them out of the picture they are crushed, and whoever stays behind a rising camera falls
out. At the end of the level and at the goal it stops.

```text
level flucht
  scroll 48
```

When the room changes the camera pans over. The background moves more slowly
when you multiply it:

```basic
DRAW_IMAGE(berge, -INT(HOP_CAMERA_X(h) * 0.3), 0)
```

## Time and ghost

`HOP_TIME` counts the seconds since the level started and stops at the goal.
`HOP_REPLAY$` returns the run as a text (about six kilobytes a minute), and
`HOP_GHOST_ADD` lets it come along as a ghost the next time:

```basic
HOP_LEVEL_START(h, "waldrand")
DIM geist AS INTEGER = -1
IF FILE_EXISTS("waldrand.lauf") THEN geist = HOP_GHOST_ADD(h, FILE_READ$("waldrand.lauf"))
' in every frame
IF geist >= 0 THEN BOX(HOP_GHOST_X(h, geist) - 6, HOP_GHOST_Y(h, geist) - 22, HOP_GHOST_X(h, geist) + 5, HOP_GHOST_Y(h, geist) - 1, RGBA(200, 220, 255, 90))
' at the goal
IF e = "goal" THEN FILE_WRITE("waldrand.lauf", HOP_REPLAY$(h))
```

What is recorded is the trail of the hero, not the keys. An old run therefore
stays valid even if enemies, values or the program change. A ghost touches
nothing. It ends with the level.

## Several players

`HOP_SET_PLAYERS` lets up to four heroes play at once. Whoever joins in the middle
of a level stands next to the others. The commands of the hero take `player` at the
end, counted from 0; without it the first player is meant.

```basic
IMPORT "hop"
DIM h AS HOP = HOP_LOAD("wald.hop")
DIM p AS INTEGER
SCREEN(480, 270, "hop", 2)
HOP_SET_PLAYERS(h, 2)
HOP_LEVEL_START(h, "waldrand")
WHILE NOT QUITREQUESTED()
    HOP_SET_INPUT(h, AXISX(), 0, KEYDOWN(KEY_SPACE))
    HOP_SET_INPUT(h, KEYDOWN(KEY_L) - KEYDOWN(KEY_J), 0, KEYDOWN(KEY_I), player: 1)
    HOP_STEP(h, DELTA())
    CLS()
    FOR p = 0 TO HOP_PLAYERS(h) - 1
        IF HOP_HEALTH(h, p) = 0 THEN HOP_RESPAWN(h, p)
        BOX(HOP_X(h, p) - 5, HOP_Y(h, p) - 20, HOP_X(h, p) + 5, HOP_Y(h, p), WHITE)
    NEXT
    FLIP()
WEND
```

* **Shared** are counts, checkpoints, switches and doors. Health and values belong to
  each player; whoever joins can do what the first one can.
* **Coming back:** `HOP_RESPAWN(h, p)` brings a player next to one who is still
  alive. If nobody is, everyone starts at the checkpoint.
* **Whom it happened to** is told by `HOP_EVENT_PLAYER`. Everyone reports the goal
  once, the clock stops at the first.
* **Heroes walk through each other.** They push a crate together; whoever stands on
  the other side holds it.
* **The camera** follows the first one alive and moves towards the others. Whoever
  stays far behind leaves the picture. Then `HOP_RESPAWN(h, 1)` fetches them, or the
  picture splits (see below).
* **The ghost** of `HOP_REPLAY$` takes the way of the first player. How many play
  along is not in the saved game, the program decides that.

`HopView` splits the picture by itself when not everyone fits into it, and joins it again as
soon as they are close enough (`Split(FALSE)` turns that off). Whoever draws on their own
gives every player a camera with `player` and asks `HOP_APART`:

```basic
FOR p = 0 TO 1
    HOP_CAMERA_SET(h, 240, 270, player: p)
NEXT
IF HOP_APART(h) THEN
    FOR p = 0 TO 1
        SCISSOR(p * 240, 0, 240, 270)
        CAMERA_SET(INT(HOP_CAMERA_X(h, p)) - p * 240, INT(HOP_CAMERA_Y(h, p)))
        ' ... die Welt zeichnen
        CAMERA_RESET()
        SCISSOR_END()
    NEXT
END IF
```

`HOP_APART` goes by the shared camera, so that one has to be set up too. In a level with
`scroll` it stays one picture.

## Commands

| Command | What it does |
|---|---|
| `HOP_LOAD(path)` | reads a file (UTF-8) |
| `HOP_NEW(source, name = "hop")` | reads a text; `name` stands in errors instead of the file |
| `HOP_FREE(hop)` | frees everything |
| `HOP_LEVELS(hop)` | the names of the levels in the file |
| `HOP_LEVEL$(hop)` | the running level, `""` without one |
| `HOP_LEVEL_TITLE$(hop, level = "")` | the title of a level, without a name that of the running one |
| `HOP_LEVEL_GET(hop, name [, fallback])` | an own value of the running level; `fallback` if it has none |
| `HOP_LEVEL_START(hop, level)` | starts a level; the hero's values and counts stay |
| `HOP_LEVEL_DONE(hop, level)` | whether the level is done: a hero reached the goal; stays across `HOP_LEVEL_START` and is in the saved game |
| `HOP_LEVEL_SET_DONE(hop, level, done = TRUE)` | marks a level done or not, say from a saved game of your own |
| `HOP_WORLDS(hop)` | the names of the world maps (`world`) in the file |
| `HOP_WORLD_START(hop, world)` | enters a world map: at the node of the level started last, otherwise at the start `@` |
| `HOP_WORLD$(hop)` | the name of the running world map |
| `HOP_WORLD_TITLE$(hop, world = "")` | the title of a world map, without a name the running one's |
| `HOP_WORLD_GO(hop, dx, dy)` | sets off in the direction (the larger of `dx`, `dy` counts) if there is a path and one end of it is done. FALSE = no path, locked or already walking |
| `HOP_WORLD_STEP(hop, dt, speed = 4)` | walks on for `dt` seconds, `speed` fields per second; TRUE when it arrived at a node |
| `HOP_WORLD_X(hop)`, `HOP_WORLD_Y(hop)` | where the hero stands on the world map, centre in pixels (one field = one tile) |
| `HOP_WORLD_LEVEL$(hop)` | the level of the node it stands at; empty at the start and while walking |
| `HOP_WORLD_ROWS(hop)` | the rows of the map as they stand in the file |
| `HOP_WORLD_STATE$(hop, col, row)` | a field of the map: empty, `path`, `start`, `done`, `open` (reachable) or `locked` |
| `HOP_LEVEL_LOAD(hop, path, layer = "")` | starts a map from Tiled; `layer` picks the tile layer |
| `HOP_LEVEL_NEW(hop, rows, like = "")` | starts a level from rows of characters, with the characters of the level `like` |
| `HOP_LEVEL_WIDTH(hop)` | width of the level in pixels |
| `HOP_LEVEL_HEIGHT(hop)` | height of the level in pixels |
| `HOP_WATER_Y(hop)` | where the water surface is (`flood`), in pixels; without water the bottom of the level |
| `HOP_WATER_SET(hop, y, ms = 0)` | moves the water surface to `y` within `ms` milliseconds, 0 = at once; the bottom of the level = no water |
| `HOP_TILE_SIZE(hop)` | side of a tile |
| `HOP_TILE$(hop, column, row)` | kind of a tile (`solid`, `slope_up` …), `""` outside |
| `HOP_TILE_GRIP(hop, column, row)` | how well a tile holds: 1 = firm, 0 = slick as glass |
| `HOP_SET_TILE(hop, column, row, kind, image = -1, grip = -1)` | sets a tile; `FALSE` if somebody is in the way there |
| `HOP_TILES(hop, column, row, columns, rows)` | the image numbers of a section, row by row: character of the map or GID from Tiled, 0 = empty |
| `HOP_SECRETS(hop, found = FALSE)` | how many secret rooms the level has, with `found` how many of them have been found |
| `HOP_COVER(hop, column, row)` | how much a tile is covered: 1 = wholly (secret room), 0 = not at all |
| `HOP_LOOPS(hop)` | how many loops the level has |
| `HOP_LOOP_X(hop, loop)` | middle of a loop, horizontally |
| `HOP_LOOP_Y(hop, loop)` | middle of a loop, vertically |
| `HOP_LOOP_RADIUS(hop, loop)` | radius of a loop out to the feet |
| `HOP_SET_INPUT(hop, x, y, jump, run = FALSE, dash = FALSE, player = 0)` | what the player holds: direction -1 to 1, jump, run, dash |
| `HOP_STEP(hop, dt)` | moves on by the seconds that passed |
| `HOP_X(hop, player = 0)` | middle of the feet for drawing |
| `HOP_Y(hop, player = 0)` | height of the feet for drawing |
| `HOP_VX(hop, player = 0)` | speed to the right |
| `HOP_VY(hop, player = 0)` | speed downwards |
| `HOP_STATE$(hop, player = 0)` | `idle`, `run`, `brake`, `slip`, `jump`, `fall`, `glide`, `pound`, `duck`, `roll`, `spin`, `slide`, `hang`, `push`, `swing`, `climb`, `swim`, `dash`, `hurt`, `cannon`, `pipe` or `dead` |
| `HOP_ANGLE(hop, player = 0)` | how far the hero is tilted in a loop, in degrees clockwise about the feet; otherwise 0 |
| `HOP_FACING(hop, player = 0)` | 1 = looks to the right, -1 = to the left |
| `HOP_ON_GROUND(hop, player = 0)` | does the hero stand on something? |
| `HOP_PUSH(hop, vx, vy, player = 0)` | pushes the hero; the controls pause for a moment |
| `HOP_SET_POS(hop, x, y, player = 0)` | moves the hero there (middle of the feet); an error if there is no room |
| `HOP_SET(hop, name, value, player = 0)` | changes a value of the hero |
| `HOP_GET(hop, name, player = 0)` | a value of the hero, also `width` and `height`, how big it is right now (without a mount), `mount`, the mount (-1 = none), `breath_left`, for how many ms the air lasts, and `shots`, how often it can still shoot (-1 = any number of times) |
| `HOP_BOOST_LEFT(hop, name)` | for how many ms a `boost` of this value still lasts, 0 = none, -1 = until the next hit |
| `HOP_HURT(hop, amount = 1, player = 0)` | hurts the hero; `FALSE` while it is safe after a hit |
| `HOP_HEALTH(hop, player = 0)` | the hero's health, 0 = dead |
| `HOP_RESPAWN(hop, player = -1)` | puts everyone with full health at the start or the last checkpoint, living enemies, all crates and ropes to their places; with `player` only that one returns, next to one who is still alive |
| `HOP_SET_PLAYERS(hop, count)` | so many play along, 1 to 4 |
| `HOP_PLAYERS(hop)` | how many play along |
| `HOP_COUNT(hop, name)` | how much has been collected |
| `HOP_SET_COUNT(hop, name, value)` | sets a count |
| `HOP_NEXT$(hop)` | the next event, `""` = none left |
| `HOP_EVENT_THING(hop)` | its thing, -1 without one |
| `HOP_EVENT_PLAYER(hop)` | the player it happened to, from 0; -1 = none |
| `HOP_EVENT_X(hop)` | where it happened |
| `HOP_EVENT_Y(hop)` | where it happened |
| `HOP_EVENT_VALUE(hop)` | a number for the event: for `stomp` which stomp in a row it was, without touching the ground in between; otherwise 0 |
| `HOP_THINGS(hop, name = "")` | the numbers of the things that are there, with `name` only those, in every phase |
| `HOP_THING_KIND$(hop, thing)` | the name in the file, for an enemy with `phase` that of its phase |
| `HOP_THING_TYPE$(hop, thing)` | what sort of thing it is: `item`, `mark`, `platform`, `enemy`, `shot`, `door`, `block`, `crate` or `rope` |
| `HOP_THING_X(hop, thing)` | middle of the thing |
| `HOP_THING_Y(hop, thing)` | its lower edge |
| `HOP_THING_STATE$(hop, thing)` | `idle`, `on` (entered, pressed, crumbling), `open` or `closed` (door), `open` (a platform while one can pass), `carried` (a crate someone carries), `gone`; an enemy like `HOP_STATE$`, also `fly`, `shell` (lies in its shell) and `roll` (slides in it) |
| `HOP_THING_GET(hop, thing, name [, fallback])` | an own value, also `width`, `height`, `open` of a door, `top_x` and `top_y` of a rope, `hub_x` and `hub_y` of a gondola, `left` of a platform with `blink`, of an enemy in its shell, of a timed switch and of a lost item (ms), `health`, `max_health`, `speed` … and `angle` of an enemy (how far `crawl` turns it right now, 0 = on the floor) and of a seesaw (degrees, positive = right side lower) |
| `HOP_THING_SET(hop, thing, name, value)` | changes an own value, `open` of a door or `health`, `speed` … of an enemy |
| `HOP_THING_FACING(hop, thing)` | facing of an enemy or shot, 1 = right, -1 = left (with `crawl`: before turning it by `angle`) |
| `HOP_THING_ADD(hop, name, x, y, player = 0)` | puts a thing into the level (middle of the lower edge) and returns its number, -1 = no room |
| `HOP_THING_REMOVE(hop, thing)` | takes a thing away, without an event |
| `HOP_THING_AT(hop, x, y, name = "")` | the thing at this place, -1 = none |
| `HOP_THING_PUSH(hop, thing, vx, vy)` | pushes an enemy or redirects a shot |
| `HOP_THING_HURT(hop, thing, amount = 1)` | hits an enemy; `FALSE` while it is safe after a hit |
| `HOP_THING_SET_INPUT(hop, thing, x, y, jump = FALSE, run = FALSE, dash = FALSE)` | steers an enemy with `free` |
| `HOP_ATTACK(hop, reach, height = 0, amount = 1, player = 0)` | a blow to the front, this many pixels far; returns how many enemies and blocks it hit |
| `HOP_DISMOUNT(hop, player = 0)` | gets off the mount (`ride` in `item`); it stays where it was. FALSE = the hero is not riding |
| `HOP_HOOK(hop, dx, dy, player = 0)` | throws the grappling hook (`hook` in `hero`) in this direction; returns whether it caught. It only works in the air, into the first solid tile above the hero within reach |
| `HOP_SHOOT(hop, player = 0)` | shoots to the front, as `shoot` says; returns the shot, -1 = not now |
| `HOP_LIFT(hop, player = 0)` | lifts the crate in front of the hero overhead, otherwise the one below, and returns its number, -1 = none there or no room |
| `HOP_THROW(hop, vx = 200, vy = -140, player = 0)` | throws the carried crate to the front (pixels per second), with `vx` 0 it is put down; `FALSE` = no room |
| `HOP_CARRIED(hop, player = 0)` | the number of the crate the hero carries, -1 = none |
| `HOP_SAVE$(hop)` | what has been achieved, as a text |
| `HOP_RESTORE(hop, state)` | reads a state from `HOP_SAVE$` |
| `HOP_CAMERA_SET(hop, width, height, ahead = 40, zone = 16, player = -1)` | sets up the camera: visible section, look-ahead, quiet zone; with `player` a player's own one |
| `HOP_CAMERA_X(hop, player = -1)` | left edge of the picture in the world |
| `HOP_CAMERA_Y(hop, player = -1)` | upper edge of the picture in the world |
| `HOP_APART(hop)` | TRUE while not all players fit into one picture |
| `HOP_TIME(hop)` | seconds since the level started; the clock stops at the goal |
| `HOP_REPLAY$(hop)` | the run as a text; empty after `HOP_RESTORE` in the middle of a level |
| `HOP_GHOST_ADD(hop, replay)` | lets a run come along as a ghost and returns its number |
| `HOP_GHOST_X(hop, ghost)` | middle of its feet |
| `HOP_GHOST_Y(hop, ghost)` | height of its feet |
| `HOP_GHOST_STATE$(hop, ghost)` | what it does, like `HOP_STATE$`; `gone` when its run is over |
| `HOP_GHOST_FACING(hop, ghost)` | 1 = looks right, -1 = looks left |
| `HOP_GHOST_TIME(hop, ghost)` | how many seconds its run took |

A thing keeps its number. Only what was added during the game (such as a shot)
releases it ten seconds after its end.

## Limits

Slopes come in four gradients (a quarter, a half, 45 degrees, and steep at twice that); only a loop (`loop`), a circle standing on the
ground, is round. Platforms only turn as a seesaw (`tilt`), and never past 45 degrees; freely turning bodies are in `physics2d`. A
level has at most 4 million tiles and 100,000 things. Enemies only get in each
other's way with `bump`, and even then only for the one that walks: nobody pushes
another one, and flying enemies do not count.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`, with file and
line:
`HOP_LOAD: wald.hop:12: the level does not know the character 'x'`,
`HOP_SET_POS: at 8, 40 there is no room for the hero`. After `HOP_FREE` the
handle reports like any other.

The design with the decisions is in
[intern/entwurf-modul-hop.md](../intern/entwurf-modul-hop.md) (German).
