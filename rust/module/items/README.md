# items -- inventory, loot and crafting for Drachenhauch / Inventar, Beute und Handwerk für Drachenhauch

A module of its own (native library), not part of the runtime: items, bags
with slots and a weight limit, equipment, loot tables and recipes from a
small text file. The module knows the rules, the program does the drawing.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Gegenstände,
Behälter mit Plätzen und Gewicht, Ausrüstung, Beutetafeln und Rezepte aus
einer kleinen Textdatei. Das Modul kennt die Regeln, zeichnen tut das
Programm.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-items/drachenhauch-modul-items.zip --als items
```

```
item apfel "Roter Apfel"
    #essen
    stack 10
    weight 0.2

bag rucksack "Rucksack"
    slots 12
    weight 15

loot truhe
    rolls 2
    5: 1-4 apfel
    1: nothing
```

```basic
IMPORT "items"
DIM w AS ITEMS = ITEMS_LOAD("spiel.items")
ITEMS_SET_SEED(w, 7)
DIM zuviel AS MAP OF INTEGER = ITEMS_ADD_ALL(w, "rucksack", ITEMS_ROLL(w, "truhe"))
PRINT ITEMS_COUNT(w, "rucksack", "apfel"); " apples / Äpfel"
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `ITEMS_LOAD(path) AS ITEMS`, `ITEMS_NEW(source, name = "items") AS ITEMS`, `ITEMS_FREE` | read a file or a text / Datei oder Text lesen |
| `ITEMS_NAMES`, `ITEMS_TITLE$`, `ITEMS_TAGS`, `ITEMS_NEEDS`, `ITEMS_GET` … | the items / die Gegenstände |
| `ITEMS_BAGS`, `ITEMS_BAG_NEW`, `ITEMS_BAG_WEIGHT`, `ITEMS_BAG_SET` … | bags and their values / Behälter und ihre Werte |
| `ITEMS_SLOT_ITEM$`, `ITEMS_SLOT_AMOUNT`, `ITEMS_SLOT_ACCEPTS` … | one slot / ein Platz |
| `ITEMS_ADD`, `ITEMS_ADD_ALL`, `ITEMS_TAKE`, `ITEMS_TAKE_SLOT`, `ITEMS_COUNT`, `ITEMS_FITS` | in and out / hinein und heraus |
| `ITEMS_MOVE`, `ITEMS_MOVE_ALL`, `ITEMS_SPLIT`, `ITEMS_SORT`, `ITEMS_EQUIP` | move, stack, swap, split, sort, equip / verschieben, stapeln, tauschen, teilen, sortieren, anlegen |
| `ITEMS_REASON$` | why not: `full`, `weight`, `tag`, `need`, `blocked`, `empty`, `missing` / warum nicht |
| `ITEMS_LOOTS`, `ITEMS_ROLL`, `ITEMS_SET_SEED` | loot, same seed = same loot / Beute, gleicher Keim = gleiche Beute |
| `ITEMS_RECIPES`, `ITEMS_MISSING`, `ITEMS_CAN_CRAFT`, `ITEMS_CRAFT` … | recipes / Rezepte |
| `ITEMS_SAVE$`, `ITEMS_RESTORE` | the state as text / der Stand als Text |

Manual / Handbuch: [docs/modul-items.md](../../../docs/modul-items.md),
[docs/en/modul-items.md](../../../docs/en/modul-items.md). Example /
Beispiel: [examples/kramladen](../../../examples/kramladen/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-items-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/sprache.rs` (reading the file), `src/lager.rs` (the rules, loot,
recipes, state) -- `cargo test`. No crates besides the module interface.
