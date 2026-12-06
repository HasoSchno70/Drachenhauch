# Behavior trees: the behavior module

A guard who walks a round, notices the thief, chases him, strikes and
gives up after a while; a trader who goes to the market in the morning
and home at night; an animal that flees when you come too close.
`behavior` reads such rules as a **behavior tree** from a small text
file: the urgent at the top, the ordinary below, and each branch says
itself when it applies. The program ticks the tree every frame and carries
out what it asks for (walk, strike, play a sound). `behavior` is a
[module of its own](eigene-module.md) -- a library that
`IMPORT "behavior"` loads, not part of the runtime.

## Getting it

```bash
dhrt paket suche verhalten
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-behavior/drachenhauch-modul-behavior.zip --als behavior
```

This puts the library for all systems into `pakete/behavior/`. To build
it yourself: `cargo build --release` in
[`rust/module/behavior`](../../rust/module/behavior/README.md) and put the
library next to the program.

## A tree

```text
// Die Wache
declare sieht = false
declare abstand = 999.0
declare punkt = 0

tree wache
    select
        sequence
            check sieht and abstand < 30
            cooldown 1
                do schlagen
        sequence
            check sieht
            do verfolgen
        sequence
            do gehe_zu {punkt}
            wait 1.5
            set punkt = (punkt + 1) % 4
```

As `wache.behavior` next to the program:

```basic
IMPORT "behavior"
DIM w AS BEHAVIOR = BEHAVIOR_LOAD("wache.behavior")
DIM t AS INTEGER
FOR t = 1 TO 20
    BEHAVIOR_SET(w, "sieht", t >= 8 AND t <= 12)
    BEHAVIOR_SET(w, "abstand", 40.0 - t * 3)
    BEHAVIOR_TICK(w, 0.5)
    IF BEHAVIOR_ABORTED$(w) <> "" THEN PRINT t; ": bricht "; BEHAVIOR_ABORTED$(w); " ab"
    IF BEHAVIOR_ACTION_STARTED(w) THEN PRINT t; ": "; BEHAVIOR_ACTION$(w); " "; JOIN$(BEHAVIOR_ACTION_ARGS(w), " ")
    SELECT CASE BEHAVIOR_ACTION$(w)
    CASE "gehe_zu"
        IF BEHAVIOR_ACTION_TIME(w) >= 1 THEN BEHAVIOR_SUCCEED(w)
    CASE "schlagen"
        BEHAVIOR_SUCCEED(w)
    END SELECT
NEXT
```

```text
1: gehe_zu 0
8: schlagen
10: verfolgen
11: bricht verfolgen ab
11: schlagen
13: gehe_zu 1
20: gehe_zu 2
```

Every tick walks the tree from the root and ends at one **action** (`do`)
at most. `BEHAVIOR_ACTION$` tells which one is running, the program
carries it a bit further and reports when it is done
(`BEHAVIOR_SUCCEED`, `BEHAVIOR_FAIL`). In tick 8 the guard sees the thief
close enough (`sieht`, `abstand`): the front branch pushes the round aside
and strikes (`schlagen`). Then `cooldown 1` blocks striking for a second,
the guard chases him (`verfolgen`) until striking is free again
(`BEHAVIOR_ABORTED$` names the action pushed aside). From tick 13 the
guard no longer sees him and walks on. A complete program with two
guards, a thief and a view of the tree is
[`examples/wache`](../../examples/wache/LIESMICH.md).

## The language

Every line is a node, what is indented deeper below it are its children.
`tree name` begins a tree with exactly one root; `declare name = value`
before the first tree gives starting values. `//` begins a comment.

| Node | Children | What it does |
|---|---|---|
| `sequence` | 1+ | one after the other; if one fails, all fails |
| `select` | 1+ | the first one that does not fail; from the front every tick |
| `random` | 1+ | like `select`, in random order, kept until the end |
| `invert` | 1 | success and failure swapped |
| `always` | 1 | failure becomes success |
| `repeat [n]` | 1 | the child n times (without n: again and again), at most once per tick |
| `retry [n]` | 1 | up to n attempts while the child fails |
| `cooldown s` | 1 | after the child ends, failure for s seconds without asking it |
| `timeout s` | 1 | if the child runs longer than s seconds, abort and failure |
| `check expression` | -- | success if the expression is TRUE (a guard in a `sequence`) |
| `require expression` | -- | like `check`, but asked only when the `sequence` begins |
| `do name args …` | -- | an action of the program; runs until the program ends it |
| `wait s` | -- | runs s seconds, then success |
| `set x = expression` | -- | sets a variable, success |
| `succeed`, `fail` | -- | success or failure at once |
| `run tree` | -- | the tree `tree` in this place (a copy of its own) |

**Expressions** know numbers, text in `"…"`, `true`/`false`, variables,
`+ - * / %`, comparisons (`=` or `==`, `<>` or `!=`, `< <= > >=`),
`and or not` and the functions `dice(n)` (1 to n), `abs(x)`, `min(a, b)`,
`max(a, b)`. The arguments of `do` are split at white space, `"…"` keeps
them together, `{expression}` is filled in: `do gehe_zu {punkt} "zum Tor"`.

**Variables are strict:** once INTEGER, stays INTEGER (a whole number may
go into a FLOAT variable). A variable that does not exist is an error with
file and line when ticking. Names ignore case.

## What is asked when

* **Carrying on:** a node that was running in the last tick carries on
  there (a `sequence` at its running child, `wait` with its time);
  everything else starts afresh. Finished steps of a `sequence` do not run
  again.
* **Guards:** a `sequence` that carries on asks its `check`s before the
  running child again every tick (also under `invert`). If one no longer
  holds, it fails and aborts the child. `require` is not a guard: a
  strike that has begun is finished, even if the thief is a step further
  by now.
* **Priority:** `select` asks from the front every tick. If a front branch
  becomes true, it pushes aside the running one behind it. `random`, in
  contrast, stays with the running child.
* **Actions:** at most one action runs per instance. If the tree no
  longer reaches a running action, it is aborted (`BEHAVIOR_ABORTED$` for
  exactly that tick). The result of `BEHAVIOR_SUCCEED`/`BEHAVIOR_FAIL` is
  taken by the next tick.
* **Time:** `BEHAVIOR_TICK(b, dt)` gets the seconds since the last tick.
  A node that begins in a tick has 0 seconds behind it there -- `wait 1`
  ends one second after it began. `cooldown` keeps its block even when its
  branch begins anew.

## Many characters

An instance has its own variables and its own state; all copies share the
trees. Twenty guards are one `BEHAVIOR_LOAD` and nineteen `BEHAVIOR_COPY`:

```basic
IMPORT "behavior"
DIM vorlage AS BEHAVIOR = BEHAVIOR_LOAD("wache.behavior")
DIM wachen AS ARRAY OF BEHAVIOR
DIM i AS INTEGER
FOR i = 1 TO 20
    DIM w AS BEHAVIOR = BEHAVIOR_COPY(vorlage)
    BEHAVIOR_SET(w, "punkt", i MOD 4)
    ARRAY_PUSH(wachen, w)
NEXT
```

`BEHAVIOR_RESET(b, "tree")` switches the tree of an instance (or, without
a name, starts the current one anew); the variables stay. Every instance
has its own seed for `random` and `dice`, `BEHAVIOR_SET_SEED` makes the
throws repeatable.

## Showing the tree

`BEHAVIOR_NODES` gives the lines of the tree (with every `run` filled
in), `BEHAVIOR_NODE_DEPTHS` their depth and `BEHAVIOR_NODE_STATUS` the
result of every node in the last tick: `running`, `success`, `failure` or
`""` for a node that was not reached. From these `examples/wache` draws
the tree of the chosen character on the right -- while tuning the rules
you see which branch is winning.

## Commands

| Command | What it does |
|---|---|
| `BEHAVIOR_LOAD(path, tree = "")` | reads trees from a file (UTF-8, up to 4 MB); `tree` = "" the first |
| `BEHAVIOR_NEW(source, tree = "", name = "behavior")` | reads trees from a text; `name` stands in errors instead of the file |
| `BEHAVIOR_COPY(behavior)` | another instance of the same trees, variables copied, state fresh |
| `BEHAVIOR_FREE(behavior)` | frees the instance |
| `BEHAVIOR_TREES(behavior)` | the names of all trees |
| `BEHAVIOR_TREE$(behavior)` | the tree the instance ticks |
| `BEHAVIOR_RESET(behavior, tree = "")` | starts anew, with a name in another tree; variables stay |
| `BEHAVIOR_TICK(behavior, dt)` | one tick after `dt` seconds: `running`, `success` or `failure` |
| `BEHAVIOR_STATUS$(behavior)` | the result of the last tick, `""` before the first |
| `BEHAVIOR_ACTION$(behavior)` | the running action, `""` without |
| `BEHAVIOR_ACTION_ARGS(behavior)` | its arguments as `ARRAY OF STRING` |
| `BEHAVIOR_ACTION_STARTED(behavior)` | did the action begin in this tick? |
| `BEHAVIOR_ACTION_TIME(behavior)` | how many seconds it has been running |
| `BEHAVIOR_ABORTED$(behavior)` | the action this tick aborted, otherwise `""` |
| `BEHAVIOR_SUCCEED(behavior)` | the program ends the action with success |
| `BEHAVIOR_FAIL(behavior)` | the program ends the action with failure |
| `BEHAVIOR_SET(behavior, name, value)` | sets a variable (BOOLEAN, INTEGER, FLOAT, STRING) |
| `BEHAVIOR_GET(behavior, name)` | the value of a variable, in its type |
| `BEHAVIOR_HAS(behavior, name)` | does the variable exist? |
| `BEHAVIOR_VARIABLES(behavior)` | the names of all variables |
| `BEHAVIOR_NODES(behavior)` | the lines of the tree, `run` filled in |
| `BEHAVIOR_NODE_DEPTHS(behavior)` | the depth of every node as `ARRAY OF INTEGER` |
| `BEHAVIOR_NODE_STATUS(behavior)` | the result of every node in the last tick |
| `BEHAVIOR_LINE(behavior)` | the source line of the running action, 0 without |
| `BEHAVIOR_SET_SEED(behavior, seed)` | seed for `random` and `dice` -- same seed, same throws on every system |

## Limits

With every `run`, a tree has at most 100 000 nodes; a tree that contains
itself through `run` is an error when loading. A tick visits every node at
most once -- `repeat` without a number repeats once per tick, never
endlessly. There is no `parallel`: what happens at the same time (walking
and looking around) the program computes every frame anyway.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`, with file and
line of the tree:
`BEHAVIOR_LOAD: hof.behavior:12: there is no tree patrouile`,
`BEHAVIOR_TICK: hof.behavior:7: there is no variable gold`,
`BEHAVIOR_SUCCEED: no action is running`.
A freed instance reports like every handle ("the BEHAVIOR handle 0 was
released with BEHAVIOR_FREE").

The design with its decisions is in
[intern/entwurf-modul-behavior.md](../intern/entwurf-modul-behavior.md) (German).
