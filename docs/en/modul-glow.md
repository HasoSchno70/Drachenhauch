# Light and shadow in 2D: the glow module

A torch in a dungeon, a flashlight, a searchlight on a watchtower: `glow`
computes light that ends at walls and casts soft shadows, and it tells
**how bright it is at a point** -- the question of every stealth game.
`glow` is a [module of its own](eigene-module.md): a library that
`IMPORT "glow"` loads, not part of the runtime. Light for 3D models is
something else, the commands `LIGHT_*` in [g3d](module-g3d.md) do that.

## Getting it

```bash
dhrt paket suche licht
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-glow/drachenhauch-modul-glow.zip --als glow
```

This puts the library for every system into `pakete/glow/`. To build it
yourself: `cargo build --release` in
[`rust/module/glow`](../../rust/module/glow/README.md) and put the library
next to the program.

## One lamp, one wall

```basic
IMPORT "glow"
IMPORT "imgfx"
SCREEN(800, 600, "glow")
DIM g AS GLOW = GLOW_NEW(RGB(30, 34, 60))           ' basic light: night
GLOW_WALL_ADD_RECT(g, 380, 200, 40, 160)
GLOW_WALL_ADD_CIRCLE(g, 560, 180, 24)
DIM fackel AS INTEGER = GLOW_LIGHT_ADD(g, 200, 300, 320, RGB(255, 190, 110))

DIM karte AS IMAGE = IMAGE_NEW(202, 152)            ' one dot per 4 pixels
IMAGE_MIPMAPS(karte)                                ' enlarge smoothly

WHILE NOT QUITREQUESTED()
    GLOW_LIGHT_SET_POS(g, fackel, MOUSE_X(), MOUSE_Y())
    CLS(RGB(150, 130, 110))                         ' the scene, fully lit
    BOX(380, 200, 420, 360, RGB(110, 110, 125))
    CIRCLE(560, 180, 24, RGB(110, 110, 125))

    GLOW_RENDER(g, karte, -4, -4, 808, 608)         ' compute the light
    BLEND_MODE("multiply")
    DRAW_IMAGE(karte, -4, -4, 808, 608)             ' and lay it on top
    BLEND_MODE("normal")
    TEXT(10, 10, "hell: " + FORMAT$(GLOW_LEVEL(g, 700, 300), "%.2f"), RGB(255, 255, 255))
    FLIP()
WEND
```

Coordinates are those of the program (usually pixels), y pointing down.

## The light map

`GLOW_RENDER(glow, image, x, y, w, h)` computes the light of the rectangle
`x, y, w, h` into an image. Laid over the scene with
`BLEND_MODE("multiply")` it leaves as much of each colour as there is
light. What is drawn afterwards (displays, text, glowing eyes) stays
untouched.

* **Small is enough.** One dot per 4 pixels looks good and is fast: ten
  lamps with a reach of 200 pixels and eighty crates take about 3 ms on a
  desktop PC. Twice as fine costs four times as much.
* **Call `IMAGE_MIPMAPS` once.** Otherwise the graphics enlarge the image
  in blocks.
* **Leave one dot of margin** as above (`-4` to `808`): smooth enlarging
  mixes the edge of the image with the opposite side.
* **With a camera:** give the rectangle the part of the world that is
  visible and draw the image there.

There is no more than full light. Where lamps overlap, the hue is kept.

## Walls

Polygon, rectangle, circle or line. Walls may overlap. Each one has a
number: `GLOW_WALL_SET_ACTIVE` opens a door, `GLOW_WALL_SET_POS` pushes a
crate (the place counts as when adding it: corner, centre of the circle,
first point).

`GLOW_WALL_ADD_TILES` turns a whole tile map into one wall. The array
counts row by row, 0 is free, everything else is solid. That is faster than
one crate per tile.

**Walls are lit a little way in** (`depth`, default 12), otherwise you would
not see what you are walking into. With 0 they stay dark; for thick walls
seen from above about half a tile fits.

## Lamps

| What | Command |
|---|---|
| reach, colour, intensity | `GLOW_LIGHT_ADD` or the `GLOW_LIGHT_SET_*` commands |
| flickering | a different intensity each frame (`GLOW_LIGHT_SET_INTENSITY`) |
| hard or soft shadows | `size`: 0 is hard, 4 the default, 15 a row of windows |
| flashlight | `GLOW_LIGHT_SET_CONE` with direction and opening in degrees (0 = right, clockwise) |

The numbers count from 1 and are not given out again.

## Seeing and being seen

* `GLOW_LEVEL` is the brightness at a point, 0 to 1: the brightest of the
  three colour channels. It is the same light as in the image.
* `GLOW_LIGHT_REACHES` tells whether the light of **one** lamp hits the
  point, for instance a guard's flashlight the thief.
* A lamp with intensity 0 gives no light, but `GLOW_LIGHT_REACHES` asks it
  all the same. That gives a guard a **field of view**, and
  `GLOW_LIGHT_POLYGON` draws it:

```basic
IMPORT "glow"
SCREEN(400, 300, "Blick")
DIM g AS GLOW = GLOW_NEW()
GLOW_WALL_ADD_RECT(g, 200, 100, 30, 60)
DIM blick AS INTEGER = GLOW_LIGHT_ADD(g, 60, 130, 300, intensity: 0)
GLOW_LIGHT_SET_CONE(g, blick, 0, 80)
IF GLOW_LIGHT_REACHES(g, blick, 150, 130) AND GLOW_LEVEL(g, 150, 130) > 0.4 THEN PRINT "Halt!"
POLYGON(GLOW_LIGHT_POLYGON(g, blick), RGBA(255, 80, 80, 60))
FLIP()
```

`GLOW_LEVELS` gives the brightness of a whole rectangle as an array, for
instance one value per tile for a turn-based game -- without a window too.

## Commands

| Command | What it does |
|---|---|
| `GLOW_NEW(ambient = 0, depth = 12.0)` | a new world; `ambient` is the basic light (a colour), `depth` how far light gets into walls |
| `GLOW_FREE(glow)` | frees the world |
| `GLOW_SET_AMBIENT(glow, color)` | the basic light |
| `GLOW_SET_DEPTH(glow, depth)` | how far light gets into walls |
| `GLOW_WALL_ADD(glow, points)` | a wall as a polygon `[x0, y0, x1, y1, …]`, returns its number |
| `GLOW_WALL_ADD_RECT(glow, x, y, w, h)` | a wall as a rectangle |
| `GLOW_WALL_ADD_CIRCLE(glow, x, y, r)` | a column |
| `GLOW_WALL_ADD_LINE(glow, x1, y1, x2, y2)` | a wall without thickness |
| `GLOW_WALL_ADD_TILES(glow, tiles, columns, tile_w, tile_h, x = 0.0, y = 0.0)` | a tile map as one wall |
| `GLOW_WALL_REMOVE(glow, wall)` | removes a wall |
| `GLOW_WALL_SET_POS(glow, wall, x, y)` | moves a wall |
| `GLOW_WALL_SET_ACTIVE(glow, wall, active)` | switches a wall on or off (door) |
| `GLOW_WALL_ACTIVE(glow, wall)` | is it switched on? |
| `GLOW_WALL_COUNT(glow)` | how many walls |
| `GLOW_LIGHT_ADD(glow, x, y, r, color = 16777215, intensity = 1.0, size = 4.0)` | a lamp with reach `r`, returns its number |
| `GLOW_LIGHT_REMOVE(glow, light)` | removes a lamp |
| `GLOW_LIGHT_SET_POS(glow, light, x, y)` | puts it at a place |
| `GLOW_LIGHT_SET_RADIUS(glow, light, r)` | its reach |
| `GLOW_LIGHT_SET_COLOR(glow, light, color)` | its colour |
| `GLOW_LIGHT_SET_INTENSITY(glow, light, intensity)` | its intensity, 1 is full |
| `GLOW_LIGHT_SET_SIZE(glow, light, size)` | its own size: the bigger, the softer the shadows |
| `GLOW_LIGHT_SET_CONE(glow, light, angle_deg, width_deg, soft_deg = 10.0)` | a cone of light with a soft edge; from 360 degrees on it shines all around again |
| `GLOW_LIGHT_SET_ACTIVE(glow, light, active)` | switches it on or off |
| `GLOW_LIGHT_ACTIVE(glow, light)` | is it switched on? |
| `GLOW_LIGHT_COUNT(glow)` | how many lamps |
| `GLOW_LIGHT_REACHES(glow, light, x, y)` | does its light reach the point? |
| `GLOW_LIGHT_POLYGON(glow, light)` | what it sees, ready for `POLYGON` |
| `GLOW_RENDER(glow, image, x, y, w, h)` | compute the light of a rectangle into an image |
| `GLOW_LEVEL(glow, x, y)` | brightness at a point, 0 to 1 |
| `GLOW_LEVELS(glow, x, y, w, h, columns, rows)` | brightness of a rectangle as an array, row by row |
| `GLOW_COLOR(glow, x, y)` | colour of the light at a point |

## Limits

Light goes straight ahead: walls do not reflect it, and there are no
windows or water yet that let part of it through. A wall is a wall for
every lamp.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`:
`GLOW_LIGHT_ADD: r must be a number > 0, not 0`,
`GLOW_LIGHT_SET_POS: no lamp 12 in this GLOW`. A freed world reports itself
like every handle.

Example: [examples/nachtmuseum](../../examples/nachtmuseum/LIESMICH.md). The
design is in [intern/entwurf-modul-glow.md](../intern/entwurf-modul-glow.md)
(German).
