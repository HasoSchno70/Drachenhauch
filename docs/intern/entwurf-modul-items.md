# Entwurf: das Modul items (Gegenstände)

Stand 2026-12-03, Stufe 1 gebaut als `rust/module/items` (ein eigenes Modul
wie story und behavior, kein Teil der Laufzeit). Handbuch:
[modul-items.md](../modul-items.md).

## Wozu

Rucksack, Truhe, Laden, Rüstung, Beute, Handwerk: Fast jedes Spiel mit
Gegenständen baut dieselben Regeln noch einmal, und fast jedes baut
dieselben Fehler ein -- ein Stapel verdoppelt sich beim Verschieben, ein
Schwert verschwindet, weil der Rucksack voll war, zwei Runen mit 0,1 kg
passen nicht in 0,2 kg. Das Modul hält Gegenstände, Behälter, Beute und
Rezepte und rechnet die Regeln. Zeichnen tut das Programm.

## Name

`items` (`ITEMS_*`, Typ `ITEMS`). `ITEM_`, `INVENTORY_`, `LOOT_` und `BAG_`
sind im Befehlsverzeichnis frei, aber ein Modul beginnt jeden Befehl mit
seinem eigenen Namen; „inventory“ träfe Beute und Rezepte nicht.

## Ein Handle, Behälter mit Namen

`ITEMS_LOAD` liefert EIN Handle. Darin stehen die Gegenstände aus der
Datei und alle Behälter; ein Behälter ist sein Name (`"rucksack"`,
`"truhe7"`). Dagegen stand ein eigenes Handle je Behälter. Für Namen
spricht: Verschieben geht immer (beide Enden kennen dieselben
Gegenstände), der ganze Stand ist ein Text, und eine Figur oder eine Kiste
auf der Karte trägt nur einen Text mit sich.

## Die Sprache

```
// Zeilen mit Einzug gehören zum Kopf darüber.
item apfel "Apfel"
    #essen
    stack 20
    weight 0.2
    value 2
    heilt = 5

item helm "Eisenhelm"
    #helm
    weight 2.5
    value 35
    need staerke >= 4

bag rucksack "Rucksack"
    slots 12
    slots 2 #trank
    weight 25
    holds 3 apfel

bag held "Ida"
    slot kopf #helm
    slot hand #waffe #werkzeug
    slot schild #schild
    staerke = 5

loot truhe
    rolls 2-3
    always: 5-20 muenze
    10: 1-4 apfel
    3: helm
    1: loot edelsteine
    6: nothing

recipe heiltrank "Heiltrank brauen"
    #alchemie
    needs 2 kraut
    needs flasche
    keeps moerser
    makes heiltrank
```

* **`item name "Titel"`** -- `stack` (Vorgabe 1), `weight` (0), `value` (0),
  Marken `#wort`, `need wert >= 4` (nur für Ausrüstungsplätze), `blocks
  schild` (der Zweihänder braucht auch die Schildhand), und jede Zeile
  `name = wert` ist eine freie Eigenschaft (Schaden, Bildnummer, Text).
* **`bag name`** -- entweder ein Lager oder eine Ausrüstung, nie beides:
  `slots n` gibt n Plätze (mit Marken nur für solche Gegenstände), `slot
  name` einen benannten Platz. Ohne beides ist der Behälter grenzenlos.
  `weight` begrenzt das Gewicht, `holds` legt am Anfang etwas hinein,
  `name = wert` sind die Werte, die `need` fragt.
* **`loot name`** -- `rolls` (Vorgabe 1) Züge, jeder nimmt eine Zeile nach
  Gewicht; `always:` kommt immer, `nothing` ist eine Niete, `loot x` zieht
  aus einer anderen Tafel.
* **`recipe name`** -- `needs` verbraucht, `keeps` muss da sein und bleibt,
  `makes` entsteht. Marken trennen die Werkbänke.

Namen ohne Groß/klein. Fehler nennen Datei und Zeile; unbekannte
Gegenstände, Tafeln und Plätze und ein Kreis aus `loot`-Tafeln meldet
schon das Laden.

## Befehle

| Befehl | |
|---|---|
| `ITEMS_LOAD(path)`, `ITEMS_NEW(source, name = "items")`, `ITEMS_FREE` | |
| `ITEMS_NAMES(items, tag = "")`, `ITEMS_EXISTS`, `ITEMS_TITLE$`, `ITEMS_TAGS`, `ITEMS_HAS_TAG`, `ITEMS_NEEDS`, `ITEMS_GET(items, item, name [, fallback])`, `ITEMS_HAS` | die Gegenstände; `GET` liest auch `title`, `stack`, `weight`, `value` |
| `ITEMS_BAGS`, `ITEMS_BAG_NEW(items, bag, like = "")`, `ITEMS_BAG_REMOVE`, `ITEMS_BAG_EXISTS`, `ITEMS_BAG_TITLE$`, `ITEMS_BAG_CLEAR` | Behälter |
| `ITEMS_BAG_SLOT_COUNT`, `ITEMS_BAG_SET_SLOT_COUNT`, `ITEMS_BAG_WEIGHT`, `ITEMS_BAG_GET_MAX_WEIGHT`, `ITEMS_BAG_SET_MAX_WEIGHT`, `ITEMS_BAG_SET`, `ITEMS_BAG_GET` | ihre Grenzen und Werte |
| `ITEMS_SLOT`, `ITEMS_SLOT_NAME$`, `ITEMS_SLOT_TAGS`, `ITEMS_SLOT_ITEM$`, `ITEMS_SLOT_AMOUNT`, `ITEMS_SLOT_ACCEPTS` | ein Platz, Nummern ab 0 |
| `ITEMS_COUNT`, `ITEMS_FITS`, `ITEMS_ADD`, `ITEMS_ADD_ALL`, `ITEMS_TAKE`, `ITEMS_TAKE_SLOT` | hinein und heraus |
| `ITEMS_MOVE(items, bag, slot, to_bag, to_slot = -1, count = -1)`, `ITEMS_MOVE_ALL`, `ITEMS_SPLIT`, `ITEMS_SORT`, `ITEMS_EQUIP` | verschieben, stapeln, tauschen, teilen, sortieren, anlegen |
| `ITEMS_REASON$` | warum das letzte Mal (etwas) nicht ging |
| `ITEMS_LOOTS`, `ITEMS_ROLL`, `ITEMS_SET_SEED` | Beute |
| `ITEMS_RECIPES`, `ITEMS_RECIPE_TITLE$`, `ITEMS_RECIPE_NEEDS`, `ITEMS_RECIPE_KEEPS`, `ITEMS_RECIPE_MAKES`, `ITEMS_MISSING`, `ITEMS_CAN_CRAFT`, `ITEMS_CRAFT` | Rezepte |
| `ITEMS_SAVE$`, `ITEMS_RESTORE` | Stand als Text |

## Entscheidungen

* **Befehle sagen, wie viele Stücke es wurden**, nicht ob es klappte:
  `ITEMS_ADD(w, "rucksack", "apfel", 5)` liefert 3, wenn nur drei passen.
  „Geht nicht“ ist Alltag im Spiel und kein Fehler; den Grund nennt
  `ITEMS_REASON$` als Wort (`full`, `weight`, `tag`, `need`, `blocked`,
  `empty`, `missing`), das Programm macht daraus seinen Satz. Ein Fehler
  ist nur, was es nicht gibt (Behälter, Gegenstand, Platz).
* **Nichts geht still verloren:** Was `ITEMS_ADD_ALL` oder `ITEMS_RESTORE`
  nicht unterbringt, geben sie als MAP zurück. Verschieben, Tauschen und
  Herstellen rechnen auf Kopien und übernehmen nur das Ganze.
* **Gewicht in ganzen Tausendsteln** (höchstens drei Nachkommastellen):
  drei Runen zu 0,1 passen in 0,3.
* **Beute rechnet nur in ganzen Zahlen** (splitmix64, ganze Gewichte):
  gleicher Keim, gleiche Beute auf jedem System. Der Keim steht im Stand.
* **`need` fragt die Werte des Behälters, nicht des Programms:** drei
  Helden sind drei Behälter mit je eigener Stärke. Ein Wert, den der
  Behälter nicht hat, ist ein Fehler -- sonst passte der Helm wegen eines
  Tippfehlers nie.
* **Sinkt ein Wert danach,** bleibt der Gegenstand an seinem Platz. Ob ein
  Fluch das Schwert fallen lässt, entscheidet das Spiel
  (`ITEMS_SLOT_ACCEPTS` sagt, ob es noch dürfte).
* **Der Stand übersteht neue Fassungen des Spiels:** Er nennt Gegenstände
  beim Namen; Plätze, Gewicht und Werte eines Behälters kommen weiter aus
  der Datei, solange das Programm sie nicht selbst gesetzt hat.
* **Grenzen:** Datei bis 4 MB, 10 000 Plätze je Behälter, 1 000 000 Stück
  je Stapel, eine Million Züge je `ITEMS_ROLL`.

## Später

* Einzelstücke mit eigenem Zustand (Haltbarkeit, Verzauberung): Stapel,
  die nur gleiche Stücke verbinden.
* `needs 3 #holz` in Rezepten (irgendein Holz), Zutaten aus mehreren
  Behältern.
* `item langschwert like schwert`, Titel je Sprache.
