# Items: the items module

Backpack, chest, shop, armour, loot, crafting: almost every game builds the
same rules again. `items` reads items, bags, loot tables and recipes from a
small text file and works out what fits in, what is too heavy, who may wear
the helmet and what is in the chest. The program does the drawing. `items`
is a [module of its own](eigene-module.md) -- a library that
`IMPORT "items"` loads, not part of the runtime.

## Getting it

```bash
dhrt paket suche inventar
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-items/drachenhauch-modul-items.zip --als items
```

This puts the library for all systems into `pakete/items/`. To build it
yourself: `cargo build --release` in
[`rust/module/items`](../../rust/module/items/README.md), then put the
library next to the program.

## The first inventory

```text
item apfel "Roter Apfel"
    #essen
    stack 10
    weight 0.2
    value 2

item schwert "Kurzschwert"
    #waffe
    weight 2
    need kraft >= 4
    angriff = 5

bag rucksack "Rucksack"
    slots 12
    weight 15
    holds 3 apfel

bag held "Ida"
    slot hand #waffe
    kraft = 4
```

(apfel = apple, schwert = sword, waffe = weapon, kraft = strength, angriff =
attack, rucksack = backpack, held = hero -- the names are yours.) As
`spiel.items` next to the program:

```basic
IMPORT "items"
DIM w AS ITEMS = ITEMS_LOAD("spiel.items")
PRINT ITEMS_ADD(w, "rucksack", "apfel", 9); " Äpfel eingepackt"
PRINT ITEMS_ADD(w, "rucksack", "schwert", 20); " Schwerter, dann: "; ITEMS_REASON$(w)
DIM i AS INTEGER
FOR i = 0 TO ITEMS_BAG_SLOT_COUNT(w, "rucksack") - 1
    DIM ding AS STRING = ITEMS_SLOT_ITEM$(w, "rucksack", i)
    IF ding <> "" THEN PRINT i; ": "; ITEMS_SLOT_AMOUNT(w, "rucksack", i); " "; ITEMS_TITLE$(w, ding)
NEXT
```

`ITEMS_LOAD` returns **one** handle for everything. A bag is its name
(`"rucksack"`, `"truhe 7"`): a chest on the map carries only a text with
it, and moving always works.

**The commands say how many pieces it became.** "Does not work" is everyday
life in a game and not an error; `ITEMS_REASON$` names the reason
afterwards:

| Word | Meaning |
|---|---|
| `full` | no room left |
| `weight` | too heavy |
| `tag` | the slot does not take such a thing |
| `need` | the bag lacks what the item needs |
| `blocked` | something worn occupies the slot as well (two-handed) |
| `empty` | nothing lies there |
| `missing` | there was less than asked for |
| `""` | everything worked |

A complete program with shelf, equipment, workbench and lucky bag, to drag
with the mouse, is
[`examples/kramladen`](../../examples/kramladen/LIESMICH.md).

## The file

Four kinds of headers stand without indentation, what is indented below
belongs to them. Names ignore upper and lower case, `//` starts a comment.
Errors name file and line; what does not exist (item, slot, table) is
already reported when loading.

**`item name "Title"`** -- an item:

| Line | Meaning |
|---|---|
| `#essen #obst` | tags |
| `stack 10` | that many lie in one slot (default 1) |
| `weight 0.2` | weight, at most three decimals (default 0) |
| `value 2` | value (default 0); the program says what it means |
| `need kraft >= 4` | goes to a named slot only if the bag's value matches |
| `blocks schild` | occupies this slot as well (two-handed) |
| `angriff = 5` | a property of your own: number, `true`/`false` or `"text"` |

**`bag name "Title"`** -- a bag. Either storage or equipment, never both;
without `slots` and `slot` it has no limits (purse, floor):

| Line | Meaning |
|---|---|
| `slots 12` | twelve slots |
| `slots 2 #trank` | two more, only for this tag |
| `slot hand #waffe #werkzeug` | a named slot for one of the tags |
| `weight 15` | that much may go in |
| `holds 3 apfel` | lies in it at the start |
| `kraft = 4` | a value that `need` asks for |

**`loot name`** -- a loot table:

```text
loot truhe
    rolls 2-3
    always: 5-20 muenze
    10: 1-4 apfel
    3: helm
    1: loot edelsteine
    6: nothing

loot edelsteine
    1: rubin
```

`rolls` is the number of draws (default 1). Each draw takes one line, its
weight stands in front: 10 comes ten times as often as 1. `always:` always
comes, `nothing` is a blank, `loot edelsteine` draws from another table.

**`recipe name "Title"`** -- a recipe:

```text
recipe heiltrank "Heiltrank brauen"
    #alchemie
    needs 2 kraut
    needs flasche
    keeps moerser
    makes heiltrank
```

`needs` uses up, `keeps` must be there and stays, `makes` comes out. Tags
separate the workbenches (`ITEMS_RECIPES(w, "alchemie")`).

## Moving

`ITEMS_MOVE` is the command for dragging with the mouse: from one slot to
another, also into another bag. Empty slot: the stack lies there. Same
item: the stacks join, what no longer fits stays where it was. Different
item: the two swap, if both are allowed in their new slot. With
`to_slot = -1` the module finds the slot, with `count` only a part moves.

```basic
DIM n AS INTEGER = ITEMS_MOVE(w, "truhe 7", vonPlatz, "rucksack", nachPlatz)
IF n = 0 AND ITEMS_REASON$(w) = "weight" THEN sag("Das wird zu schwer.")
```

Nothing is lost: what does not fit stays where it was, and `ITEMS_ADD_ALL`
and `ITEMS_RESTORE` return what they found no room for.

## Equipment

`ITEMS_EQUIP` puts a stack on the first free named slot that takes it; if
none is free, it swaps with what lies there. `need` asks for the values
**of the bag**: three heroes are three bags, each with its own strength.

```basic
ITEMS_BAG_SET(w, "held", "kraft", 6)
IF ITEMS_EQUIP(w, "rucksack", platz, "held") < 0 THEN PRINT ITEMS_REASON$(w)
```

The module reports a value the bag does not have as an error. If a value
drops later, the item stays; whether a curse makes the sword fall is up to
the game (`ITEMS_SLOT_ACCEPTS` says whether it still could).

## Loot and recipes

```basic
ITEMS_SET_SEED(w, 42)
DIM zuviel AS MAP OF INTEGER = ITEMS_ADD_ALL(w, "rucksack", ITEMS_ROLL(w, "truhe"))
IF ITEMS_CAN_CRAFT(w, "rucksack", "heiltrank") THEN ITEMS_CRAFT(w, "rucksack", "heiltrank")
```

`ITEMS_ROLL` returns item and amount as `MAP OF INTEGER` and does not put
anything anywhere yet. Same seed, same loot, on every system; without
`ITEMS_SET_SEED` it is the same at every start. `ITEMS_CRAFT` makes
everything or nothing: if the result does not fit in, the ingredients stay.
`ITEMS_MISSING` says what is still lacking.

## Saved state

`ITEMS_SAVE$` returns the whole state as text: all bags with contents and
values, and the seed. `ITEMS_RESTORE` reads it back. The state names items
by name and therefore survives a new version of the game: slots, weight and
values still come from the file as long as the program has not set them
itself, and what no longer exists or finds no room comes back as a MAP.

```basic
FILE_WRITE("stand.txt", ITEMS_SAVE$(w))
DIM rest AS MAP OF INTEGER = ITEMS_RESTORE(w, FILE_READ$("stand.txt"))
```

## Commands

| Command | What it does |
|---|---|
| `ITEMS_LOAD(path)` | reads a file (UTF-8, up to 4 MB) |
| `ITEMS_NEW(source, name = "items")` | reads a text; `name` stands in errors instead of the file |
| `ITEMS_FREE(items)` | frees everything |
| `ITEMS_NAMES(items, tag = "")` | the names of the items, with `tag` only those with that tag |
| `ITEMS_EXISTS(items, item)` | does the item exist? |
| `ITEMS_TITLE$(items, item)` | the name to display |
| `ITEMS_TAGS(items, item)` | its tags as `ARRAY OF STRING` |
| `ITEMS_HAS_TAG(items, item, tag)` | does it have the tag? |
| `ITEMS_NEEDS(items, item)` | what it needs to be worn: an array with one condition per entry (`["kraft >= 4"]`), empty if nothing |
| `ITEMS_GET(items, item, name [, fallback])` | a property: `title`, `stack`, `weight`, `value` or one of your own, in its type |
| `ITEMS_HAS(items, item, name)` | does it have the property? |
| `ITEMS_BAGS(items)` | the names of all bags |
| `ITEMS_BAG_NEW(items, bag, like = "")` | creates a bag, built and filled like the file's `bag` `like`, otherwise without limits |
| `ITEMS_BAG_REMOVE(items, bag)` | removes it with its contents |
| `ITEMS_BAG_EXISTS(items, bag)` | does the bag exist? |
| `ITEMS_BAG_TITLE$(items, bag)` | its name to display |
| `ITEMS_BAG_CLEAR(items, bag)` | empties it |
| `ITEMS_BAG_SLOT_COUNT(items, bag)` | how many slots it has (without limits: up to the last one in use) |
| `ITEMS_BAG_SET_SLOT_COUNT(items, bag, count)` | sets the number of slots of a storage bag (a bigger backpack) |
| `ITEMS_BAG_WEIGHT(items, bag)` | what the contents weigh |
| `ITEMS_BAG_GET_MAX_WEIGHT(items, bag)` | how much may go in, 0 = no limit |
| `ITEMS_BAG_SET_MAX_WEIGHT(items, bag, weight)` | sets how much may go in |
| `ITEMS_BAG_SET(items, bag, name, value)` | sets a value of the bag |
| `ITEMS_BAG_GET(items, bag, name [, fallback])` | a value of the bag |
| `ITEMS_SLOT(items, bag, name)` | the number of the named slot (slots count from 0) |
| `ITEMS_SLOT_NAME$(items, bag, slot)` | the name of the slot, `""` without one |
| `ITEMS_SLOT_TAGS(items, bag, slot)` | which tags it takes, empty = anything |
| `ITEMS_SLOT_ITEM$(items, bag, slot)` | which item lies there, `""` = empty |
| `ITEMS_SLOT_AMOUNT(items, bag, slot)` | how many pieces lie there |
| `ITEMS_SLOT_ACCEPTS(items, bag, slot, item)` | may the item go there? (what lies there does not count) |
| `ITEMS_COUNT(items, bag, item)` | how many pieces lie in the whole bag |
| `ITEMS_FITS(items, bag, item, count = 1)` | do that many fit in? |
| `ITEMS_ADD(items, bag, item, count = 1)` | puts pieces in and returns how many went in |
| `ITEMS_ADD_ALL(items, bag, amounts)` | puts everything of the MAP in and returns what did not fit |
| `ITEMS_TAKE(items, bag, item, count = 1)` | takes pieces out and returns how many there were |
| `ITEMS_TAKE_SLOT(items, bag, slot, count = -1)` | takes pieces from one slot, -1 = all |
| `ITEMS_MOVE(items, bag, slot, to_bag, to_slot = -1, count = -1)` | moves, stacks or swaps; returns the number of pieces |
| `ITEMS_MOVE_ALL(items, bag, to_bag)` | moves everything that fits |
| `ITEMS_SPLIT(items, bag, slot, count = -1)` | splits a stack, -1 = half; returns the new slot or -1 |
| `ITEMS_SORT(items, bag, by = "file")` | joins stacks and sorts by `file`, `title`, `value`, `weight` or `amount` |
| `ITEMS_EQUIP(items, bag, slot, to_bag)` | equips the stack; returns the slot or -1 |
| `ITEMS_REASON$(items)` | why the last command did not do everything |
| `ITEMS_LOOTS(items)` | the names of the loot tables |
| `ITEMS_ROLL(items, loot)` | rolls loot: item and amount |
| `ITEMS_SET_SEED(items, seed)` | seed for `ITEMS_ROLL` |
| `ITEMS_RECIPES(items, tag = "")` | the names of the recipes, with `tag` only those with that tag |
| `ITEMS_RECIPE_TITLE$(items, recipe)` | the name to display |
| `ITEMS_RECIPE_NEEDS(items, recipe)` | what the recipe uses up |
| `ITEMS_RECIPE_KEEPS(items, recipe)` | what must be there and stays |
| `ITEMS_RECIPE_MAKES(items, recipe)` | what it makes |
| `ITEMS_MISSING(items, bag, recipe)` | what the bag lacks for it |
| `ITEMS_CAN_CRAFT(items, bag, recipe)` | is everything there and room for the result? |
| `ITEMS_CRAFT(items, bag, recipe)` | makes it, all or nothing |
| `ITEMS_SAVE$(items)` | the state as text |
| `ITEMS_RESTORE(items, state)` | reads a state and returns what no longer found room |

## Limits

A file up to 4 MB, 10 000 slots per bag, 1 000 000 pieces per stack, one
million draws per `ITEMS_ROLL`. Items have no state of their own per piece:
a worn sword is an item of its own.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`, with file and
line:
`ITEMS_LOAD: spiel.items:12: there is no item birne`,
`ITEMS_ADD: there is no bag sck`,
`ITEMS_ADD: helm needs the value kraft, which held does not have`.
After `ITEMS_FREE` the handle reports like any other.

The design with its decisions is in
[intern/entwurf-modul-items.md](../intern/entwurf-modul-items.md) (German).
