# Navigation in free worlds: the nav module

A waiter who walks between tables to the kitchen without getting caught
on a corner; twenty guests who avoid each other instead of walking into
each other; a guard checking whether the thief is in view over the
counter. `nav` computes this for a 2D world without squares: a
**navigation mesh** from the outline and the obstacles, the **shortest
path** on it, **lines of sight**, and **agents** that follow their path
and avoid each other. What is drawn is up to the program. `nav` is a
[module of its own](eigene-module.md) -- a library that `IMPORT "nav"`
loads, not part of the runtime.

For boards made of cells (chess, turn-based strategy, tiled dungeons)
[grid](modul-grid.md) fits better; what an agent wants to do is decided
by, for example, [behavior](modul-behavior.md).

## Getting it

```bash
dhrt paket suche navigation
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-nav/drachenhauch-modul-nav.zip --als nav
```

This puts the library for every system into `pakete/nav/`. To build it
yourself: `cargo build --release` in
[`rust/module/nav`](../../rust/module/nav/README.md) and put the library
next to the program.

## A world

```basic
IMPORT "nav"
DIM n AS NAV = NAV_NEW(10)                    ' Figuren mit Radius 10
NAV_SET_RECT(n, 0, 0, 800, 600)               ' der Raum
NAV_ADD_RECT(n, 300, 200, 120, 60, FALSE)     ' Theke: sperrt, aber man sieht darüber
DIM tuer AS INTEGER = NAV_ADD_RECT(n, 600, 0, 20, 80)
NAV_ADD_CIRCLE(n, 150, 400, 30)               ' ein Tisch
DIM kellner AS INTEGER = NAV_AGENT_ADD(n, 50, 50, 10, 120)
NAV_AGENT_SET_TARGET(n, kellner, 700, 500)

SCREEN(800, 600, "nav")
WHILE NOT QUITREQUESTED()
    IF KEY_HIT(KEY_T) THEN NAV_SET_OBSTACLE_ACTIVE(n, tuer, NOT NAV_OBSTACLE_ACTIVE(n, tuer))
    NAV_UPDATE(n, DELTA())
    CLS(RGB(30, 30, 40))
    CIRCLE(NAV_AGENT_X(n, kellner), NAV_AGENT_Y(n, kellner), 10, RGB(240, 200, 60))
    FLIP()
WEND
```

(In the comments: agents with radius 10, the room, a counter that blocks
the way but not the view, a table.) Coordinates are those of the program
(usually pixels), y downwards as on the screen -- with `CAMERA_SET` this
fits without conversion. Lists of points go across as a flat
`ARRAY OF FLOAT` and come back the same way: `[x0, y0, x1, y1, …]`.

## The mesh

`NAV_NEW(radius)` is at first an unbounded plane; `NAV_SET_BOUNDS` (a
polygon) or `NAV_SET_RECT` give it an outline, nothing outside is
walkable. Obstacles are polygons (`NAV_ADD_OBSTACLE`, concave ones too),
rectangles and circles; they may overlap. Each gets a number with which it
can be removed or switched on and off (`NAV_SET_OBSTACLE_ACTIVE`: the
door opens).

**The radius:** an agent is a circle, not a point. So that its centre may
stay on the mesh, every obstacle grows by the radius of the handle while
the mesh is built, corners as a circumscribed octagon (the agent never
grazes a wall), and the outline shrinks by it. A passage narrower than the
diameter is closed. Smaller agents use the same mesh (a little cautious
near walls); for clearly larger ones you create a second handle with its
own radius and the same obstacles.

**Built when first needed:** every change to the outline or the obstacles
makes the mesh stale, the next question rebuilds it, and agents then look
for their path again. `NAV_BUILD` chooses the moment yourself (when a
level is loaded). 300 obstacles build in about 3 ms. `NAV_TRIANGLES`
returns the walkable triangles for drawing (6 values per triangle).

## Paths

```basic
DIM weg AS ARRAY OF FLOAT = NAV_PATH(n, 50, 50, 700, 500)
IF LEN(weg) = 0 THEN PRINT "kein Weg"
DIM i AS INTEGER
FOR i = 0 TO LEN(weg) - 3 STEP 2
    LINEW(weg[i], weg[i + 1], weg[i + 2], weg[i + 3], 2, RGB(255, 255, 255))
NEXT
```

`NAV_PATH` returns the start, the corners where the path bends, and the
target -- the **strictly shortest** path on the mesh, straight where
nothing is in the way and close around the (grown) corners. A start or
target off the mesh (inside a wall) is pulled to the nearest walkable
point. If no path leads there (another room, door closed), the array is
empty; `NAV_PATH_TO_NEAREST` then gets as close as it can.

## Questions

| Question | Answer |
|---|---|
| `NAV_IS_WALKABLE` | may a centre stand here? |
| `NAV_NEAREST` | the nearest walkable point (the point itself if it is walkable) |
| `NAV_RANDOM_POINT` | a walkable point, evenly spread over the area, with `x, y, r` within a circle |
| `NAV_RAYCAST` with `"walk"` | how far one can walk straight ahead |
| `NAV_RAYCAST` with `"sight"`, `NAV_LINE_OF_SIGHT` | how far one can see -- against the **real** outlines, not the grown ones |

Obstacles with `blocks_sight = FALSE` let the view through: counter,
fence, water. `NAV_SET_SEED` fixes the randomness (random points and
wandering agents).

## Agents

`NAV_AGENT_ADD(nav, x, y, radius, speed)` returns a number (per handle,
from 1, never reused). Agents are not handles of their own: avoiding needs
all of them together. `NAV_UPDATE(nav, dt)` computes one step for all --
follow the path, avoid each other (ORCA, the method behind RVO2: each side
avoids by half, so no dance), stay on the mesh. An agent that no longer
sees its next corner because the crowd pushed it aside looks for its path
again.

What an agent does:

| Command | Task |
|---|---|
| `NAV_AGENT_SET_TARGET` | walk to a target, braking before it |
| `NAV_AGENT_WANDER` | wander about within a circle |
| `NAV_AGENT_FLEE` | flee from a point until the distance is reached |
| `NAV_AGENT_FOLLOW` | follow another agent at a distance |
| `NAV_AGENT_STOP` | stand still |

And how `NAV_UPDATE` deals with it (`NAV_AGENT_SET_MODE`):

| Mode | What happens | For |
|---|---|---|
| `"move"` (default) | compute the velocity and move the agent | guests, guards, animals |
| `"steer"` | only compute the velocity (`NAV_AGENT_VELOCITY`) | agents with `physics2d`: the program hands it to the body and reports the position back with `NAV_AGENT_SET_POS` |
| `"obstacle"` | move nothing, the others avoid it and do not push | the player's character, a seated guest |

**State** (`NAV_AGENT_STATE$`): `idle`, `moving`, `arrived`,
`unreachable` (no path to the target) or `stuck` (hardly any progress for
2 s). This fits [behavior](modul-behavior.md): the action `do gehe_zu`
ends with `BEHAVIOR_SUCCEED` as soon as `arrived` comes, and with
`BEHAVIOR_FAIL` on `unreachable` or `stuck`.

**Drawing:** `NAV_AGENT_POSITIONS` returns `[x, y, angle, …]` of all
agents in the order of `NAV_AGENT_IDS` -- one call instead of three per
agent. The angle is in degrees, 0 to the right, clockwise on the screen,
as with `DRAW_IMAGE`.

## Commands

| Command | What it does |
|---|---|
| `NAV_NEW(radius = 0.0)` | a new world; `radius` = distance of the agents' centres from walls |
| `NAV_FREE(nav)` | frees the world |
| `NAV_SET_BOUNDS(nav, points)` | outline as a polygon |
| `NAV_SET_RECT(nav, x, y, w, h)` | outline as a rectangle |
| `NAV_ADD_OBSTACLE(nav, points, blocks_sight = TRUE)` | obstacle as a polygon, returns its number |
| `NAV_ADD_RECT(nav, x, y, w, h, blocks_sight = TRUE)` | obstacle as a rectangle |
| `NAV_ADD_CIRCLE(nav, x, y, r, blocks_sight = TRUE)` | obstacle as a circle |
| `NAV_REMOVE_OBSTACLE(nav, obstacle)` | removes an obstacle |
| `NAV_SET_OBSTACLE_ACTIVE(nav, obstacle, active)` | switches an obstacle on or off (door) |
| `NAV_OBSTACLE_ACTIVE(nav, obstacle)` | is it switched on? |
| `NAV_BUILD(nav)` | builds the mesh now |
| `NAV_TRIANGLES(nav)` | the walkable triangles, 6 values per triangle |
| `NAV_TRIANGLE_COUNT(nav)` | how many there are |
| `NAV_PATH(nav, x1, y1, x2, y2)` | the shortest path, empty without a path |
| `NAV_PATH_TO_NEAREST(nav, x1, y1, x2, y2)` | the path as close to the target as possible |
| `NAV_PATH_LENGTH(path)` | the length of a path |
| `NAV_IS_WALKABLE(nav, x, y)` | is the point walkable? |
| `NAV_NEAREST(nav, x, y)` | the nearest walkable point `[x, y]` |
| `NAV_RANDOM_POINT(nav, x = 0.0, y = 0.0, r = -1.0)` | a random walkable point, with `r >= 0` within the circle around `x, y`; empty if there is none there |
| `NAV_RAYCAST(nav, x1, y1, x2, y2, mode = "walk")` | the point where the ray meets a wall (`"walk"`: mesh, `"sight"`: real outlines), otherwise the end |
| `NAV_LINE_OF_SIGHT(nav, x1, y1, x2, y2)` | can one point be seen from the other? |
| `NAV_SET_SEED(nav, seed)` | seed for random points and wandering |
| `NAV_AGENT_ADD(nav, x, y, radius, speed)` | an agent, returns its number |
| `NAV_AGENT_REMOVE(nav, agent)` | removes an agent |
| `NAV_AGENT_COUNT(nav)` | how many agents |
| `NAV_AGENT_IDS(nav)` | their numbers, ascending |
| `NAV_AGENT_SET_TARGET(nav, agent, x, y)` | walk to the target |
| `NAV_AGENT_STOP(nav, agent)` | stand still |
| `NAV_AGENT_WANDER(nav, agent, x, y, r)` | wander about within the circle |
| `NAV_AGENT_FLEE(nav, agent, x, y, distance)` | flee until `distance` is reached |
| `NAV_AGENT_FOLLOW(nav, agent, other, distance)` | follow another agent |
| `NAV_AGENT_SET_MODE(nav, agent, mode)` | `"move"`, `"steer"` or `"obstacle"` |
| `NAV_AGENT_SET_SPEED(nav, agent, speed)` | new top speed |
| `NAV_AGENT_SET_POS(nav, agent, x, y)` | put it somewhere |
| `NAV_UPDATE(nav, dt)` | one step for all agents after `dt` seconds |
| `NAV_AGENT_X(nav, agent)`, `NAV_AGENT_Y(nav, agent)` | where the agent stands |
| `NAV_AGENT_ANGLE(nav, agent)` | where it looks, in degrees |
| `NAV_AGENT_VELOCITY(nav, agent)` | its velocity `[vx, vy]` |
| `NAV_AGENT_STATE$(nav, agent)` | `idle`, `moving`, `arrived`, `unreachable` or `stuck` |
| `NAV_AGENT_PATH(nav, agent)` | its position and the corners still to come; empty without a path |
| `NAV_AGENT_POSITIONS(nav)` | `[x, y, angle, …]` of all agents |

## The same on every system

The same input gives the same paths and movements on every system:
everything is computed in double precision, in a fixed order and without
threads; first all agents get their new velocity, then all of them move.
A test run with `DHRT_FRAMES` therefore gives the same picture every time.

## Limits

2D only: a mesh with heights, stairs and ramps for `g3d` worlds is not
included. Areas with costs (swamp, road) and flocks come in a later stage,
as do jumps and teleporters. The mesh is rebuilt completely on every
change -- with a few hundred obstacles that takes a few milliseconds, for
huge, constantly changing worlds it would be too much. Avoiding looks at
the neighbours up to one second ahead, at most twelve per agent.

## Errors

In the usual wording, German, under `DHRT_LANG=en` in English:
`NAV_ADD_OBSTACLE: the polygon intersects itself`,
`NAV_AGENT_X: no agent 12 in this NAV`,
`NAV_ADD_RECT: w and h must be > 0, not 0 and 5`. No path is not an
error (empty array, state `unreachable`). A freed world reports like
every handle ("the NAV-Handle 0 was released with NAV_FREE").

Example: [examples/gaststube](../../examples/gaststube/LIESMICH.md). The
design with the decisions is in
[intern/entwurf-modul-nav.md](../intern/entwurf-modul-nav.md) (German).
