# Gegenstände: das Modul items

Rucksack, Truhe, Laden, Rüstung, Beute, Handwerk: fast jedes Spiel baut
dieselben Regeln noch einmal. `items` liest Gegenstände, Behälter,
Beutetafeln und Rezepte aus einer kleinen Textdatei und rechnet, was
hineinpasst, was zu schwer ist, wer den Helm tragen darf und was in der
Truhe liegt. Zeichnen tut das Programm. `items` ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die `IMPORT "items"`
lädt, nicht Teil der Laufzeit.

## Holen

```bash
dhrt paket suche inventar
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-items/drachenhauch-modul-items.zip --als items
```

Das legt die Bibliothek für alle Systeme nach `pakete/items/`. Selbst
bauen: `cargo build --release` in
[`rust/module/items`](../rust/module/items/README.md) und die Bibliothek
neben das Programm legen.

## Das erste Inventar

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

Als `spiel.items` neben dem Programm:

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

`ITEMS_LOAD` liefert **ein** Handle für alles. Ein Behälter ist sein Name
(`"rucksack"`, `"truhe 7"`): eine Kiste auf der Karte trägt nur einen Text
mit sich, und verschieben geht immer.

**Die Befehle sagen, wie viele Stücke es wurden.** „Geht nicht“ ist im
Spiel Alltag und kein Fehler; den Grund nennt danach `ITEMS_REASON$`:

| Wort | Bedeutung |
|---|---|
| `full` | kein Platz mehr |
| `weight` | zu schwer |
| `tag` | der Platz nimmt so etwas nicht |
| `need` | dem Behälter fehlt, was der Gegenstand braucht |
| `blocked` | etwas Angelegtes belegt den Platz mit (Zweihänder) |
| `empty` | dort liegt nichts |
| `missing` | es war weniger da als verlangt |
| `""` | alles ging |

Ein vollständiges Programm mit Regal, Ausrüstung, Werkbank und Wundertüte
zum Ziehen mit der Maus ist
[`examples/kramladen`](../examples/kramladen/LIESMICH.md).

## Die Datei

Vier Arten von Köpfen stehen ohne Einzug, was darunter eingerückt ist,
gehört dazu. Namen sind ohne Groß/klein, `//` beginnt einen Kommentar.
Fehler nennen Datei und Zeile; was es nicht gibt (Gegenstand, Platz,
Tafel), meldet schon das Laden.

**`item name "Titel"`** -- ein Gegenstand:

| Zeile | Bedeutung |
|---|---|
| `#essen #obst` | Marken |
| `stack 10` | so viele liegen an einem Platz (Vorgabe 1) |
| `weight 0.2` | Gewicht, höchstens drei Nachkommastellen (Vorgabe 0) |
| `value 2` | Wert (Vorgabe 0); was er bedeutet, sagt das Programm |
| `need kraft >= 4` | nur an einen benannten Platz, wenn der Wert des Behälters passt |
| `blocks schild` | belegt diesen Platz mit (Zweihänder) |
| `angriff = 5` | eine eigene Eigenschaft: Zahl, `true`/`false` oder `"Text"` |

**`bag name "Titel"`** -- ein Behälter. Entweder ein Lager oder eine
Ausrüstung, nie beides; ohne `slots` und `slot` ist er grenzenlos
(Geldbeutel, Boden):

| Zeile | Bedeutung |
|---|---|
| `slots 12` | zwölf Plätze |
| `slots 2 #trank` | zwei weitere, nur für diese Marke |
| `slot hand #waffe #werkzeug` | ein benannter Platz für eine der Marken |
| `weight 15` | so viel darf hinein |
| `holds 3 apfel` | liegt am Anfang darin |
| `kraft = 4` | ein Wert, nach dem `need` fragt |

**`loot name`** -- eine Beutetafel:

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

`rolls` ist die Zahl der Züge (Vorgabe 1). Jeder Zug nimmt eine Zeile, vorn
steht ihr Gewicht: 10 kommt zehnmal so oft wie 1. `always:` kommt immer,
`nothing` ist eine Niete, `loot edelsteine` zieht aus einer anderen Tafel.

**`recipe name "Titel"`** -- ein Rezept:

```text
recipe heiltrank "Heiltrank brauen"
    #alchemie
    needs 2 kraut
    needs flasche
    keeps moerser
    makes heiltrank
```

`needs` verbraucht, `keeps` muss da sein und bleibt, `makes` entsteht.
Marken trennen die Werkbänke (`ITEMS_RECIPES(w, "alchemie")`).

## Verschieben

`ITEMS_MOVE` ist der Befehl für das Ziehen mit der Maus: von einem Platz an
einen anderen, auch in einen anderen Behälter. Leerer Platz: der Stapel
liegt dort. Gleicher Gegenstand: die Stapel verbinden sich, was nicht mehr
passt, bleibt liegen. Anderer Gegenstand: die beiden tauschen, wenn beide
am neuen Platz erlaubt sind. Mit `to_slot = -1` sucht das Modul den Platz,
mit `count` wandert nur ein Teil.

```basic
DIM n AS INTEGER = ITEMS_MOVE(w, "truhe 7", vonPlatz, "rucksack", nachPlatz)
IF n = 0 AND ITEMS_REASON$(w) = "weight" THEN sag("Das wird zu schwer.")
```

Verloren geht dabei nichts: was nicht passt, bleibt, wo es war, und
`ITEMS_ADD_ALL` und `ITEMS_RESTORE` geben zurück, was sie nicht
unterbrachten.

## Ausrüstung

`ITEMS_EQUIP` legt einen Stapel an den ersten freien benannten Platz, der
ihn nimmt; ist keiner frei, tauscht er mit dem, was dort liegt. `need` fragt die Werte **des
Behälters**: drei Helden sind drei Behälter, jeder mit eigener Kraft.

```basic
ITEMS_BAG_SET(w, "held", "kraft", 6)
IF ITEMS_EQUIP(w, "rucksack", platz, "held") < 0 THEN PRINT ITEMS_REASON$(w)
```

Einen Wert, den der Behälter nicht hat, meldet das Modul als Fehler. Sinkt
ein Wert später, bleibt der Gegenstand liegen; ob ein Fluch das Schwert
fallen lässt, entscheidet das Spiel (`ITEMS_SLOT_ACCEPTS` sagt, ob es noch
dürfte).

## Beute und Rezepte

```basic
ITEMS_SET_SEED(w, 42)
DIM zuviel AS MAP OF INTEGER = ITEMS_ADD_ALL(w, "rucksack", ITEMS_ROLL(w, "truhe"))
IF ITEMS_CAN_CRAFT(w, "rucksack", "heiltrank") THEN ITEMS_CRAFT(w, "rucksack", "heiltrank")
```

`ITEMS_ROLL` liefert Gegenstand und Menge als `MAP OF INTEGER` und legt
noch nichts irgendwohin. Gleicher Keim, gleiche Beute, auf jedem System;
ohne `ITEMS_SET_SEED` ist es bei jedem Start dieselbe. `ITEMS_CRAFT` stellt
alles her oder nichts: passt das Ergebnis nicht hinein, bleiben die
Zutaten. `ITEMS_MISSING` sagt, was noch fehlt.

## Spielstand

`ITEMS_SAVE$` liefert den ganzen Stand als Text: alle Behälter mit Inhalt
und Werten und den Keim. `ITEMS_RESTORE` liest ihn zurück. Der Stand nennt
Gegenstände beim Namen und übersteht darum eine neue Fassung des Spiels:
Plätze, Gewicht und Werte kommen weiter aus der Datei, solange das Programm
sie nicht selbst gesetzt hat, und was es nicht mehr gibt oder keinen Platz
mehr findet, kommt als MAP zurück.

```basic
FILE_WRITE("stand.txt", ITEMS_SAVE$(w))
DIM rest AS MAP OF INTEGER = ITEMS_RESTORE(w, FILE_READ$("stand.txt"))
```

## Befehle

| Befehl | Was es tut |
|---|---|
| `ITEMS_LOAD(path)` | liest eine Datei (UTF-8, bis 4 MB) |
| `ITEMS_NEW(source, name = "items")` | liest einen Text; `name` steht in Fehlern statt der Datei |
| `ITEMS_FREE(items)` | gibt alles frei |
| `ITEMS_NAMES(items, tag = "")` | die Namen der Gegenstände, mit `tag` nur die mit dieser Marke |
| `ITEMS_EXISTS(items, item)` | gibt es den Gegenstand? |
| `ITEMS_TITLE$(items, item)` | der Name zum Anzeigen |
| `ITEMS_TAGS(items, item)` | seine Marken als `ARRAY OF STRING` |
| `ITEMS_HAS_TAG(items, item, tag)` | hat er die Marke? |
| `ITEMS_NEEDS(items, item)` | was er zum Anlegen braucht: ein Feld mit einer Bedingung je Eintrag (`["kraft >= 4"]`), leer, wenn nichts |
| `ITEMS_GET(items, item, name [, fallback])` | eine Eigenschaft: `title`, `stack`, `weight`, `value` oder eine eigene, in ihrem Typ |
| `ITEMS_HAS(items, item, name)` | hat er die Eigenschaft? |
| `ITEMS_BAGS(items)` | die Namen aller Behälter |
| `ITEMS_BAG_NEW(items, bag, like = "")` | legt einen Behälter an, gebaut und gefüllt wie das `bag` `like` der Datei, sonst grenzenlos |
| `ITEMS_BAG_REMOVE(items, bag)` | entfernt ihn samt Inhalt |
| `ITEMS_BAG_EXISTS(items, bag)` | gibt es den Behälter? |
| `ITEMS_BAG_TITLE$(items, bag)` | sein Name zum Anzeigen |
| `ITEMS_BAG_CLEAR(items, bag)` | leert ihn |
| `ITEMS_BAG_SLOT_COUNT(items, bag)` | wie viele Plätze er hat (grenzenlos: bis zum letzten belegten) |
| `ITEMS_BAG_SET_SLOT_COUNT(items, bag, count)` | setzt die Zahl der Plätze eines Lagers (ein größerer Rucksack) |
| `ITEMS_BAG_WEIGHT(items, bag)` | was der Inhalt wiegt |
| `ITEMS_BAG_GET_MAX_WEIGHT(items, bag)` | wie viel hineindarf, 0 = ohne Grenze |
| `ITEMS_BAG_SET_MAX_WEIGHT(items, bag, weight)` | setzt, wie viel hineindarf |
| `ITEMS_BAG_SET(items, bag, name, value)` | setzt einen Wert des Behälters |
| `ITEMS_BAG_GET(items, bag, name [, fallback])` | ein Wert des Behälters |
| `ITEMS_SLOT(items, bag, name)` | die Nummer des benannten Platzes (Plätze zählen ab 0) |
| `ITEMS_SLOT_NAME$(items, bag, slot)` | der Name des Platzes, `""` ohne |
| `ITEMS_SLOT_TAGS(items, bag, slot)` | welche Marken er nimmt, leer = alles |
| `ITEMS_SLOT_ITEM$(items, bag, slot)` | welcher Gegenstand dort liegt, `""` = leer |
| `ITEMS_SLOT_AMOUNT(items, bag, slot)` | wie viele Stück dort liegen |
| `ITEMS_SLOT_ACCEPTS(items, bag, slot, item)` | dürfte der Gegenstand dorthin? (was dort liegt, zählt nicht mit) |
| `ITEMS_COUNT(items, bag, item)` | wie viele Stück im ganzen Behälter liegen |
| `ITEMS_FITS(items, bag, item, count = 1)` | passen so viele hinein? |
| `ITEMS_ADD(items, bag, item, count = 1)` | legt Stücke hinein und liefert, wie viele es wurden |
| `ITEMS_ADD_ALL(items, bag, amounts)` | legt alles aus der MAP hinein und liefert, was nicht passte |
| `ITEMS_TAKE(items, bag, item, count = 1)` | nimmt Stücke heraus und liefert, wie viele es waren |
| `ITEMS_TAKE_SLOT(items, bag, slot, count = -1)` | nimmt Stücke von einem Platz, -1 = alle |
| `ITEMS_MOVE(items, bag, slot, to_bag, to_slot = -1, count = -1)` | verschiebt, stapelt oder tauscht; liefert die Zahl der Stücke |
| `ITEMS_MOVE_ALL(items, bag, to_bag)` | verschiebt alles, was passt |
| `ITEMS_SPLIT(items, bag, slot, count = -1)` | teilt einen Stapel, -1 = die Hälfte; liefert den neuen Platz oder -1 |
| `ITEMS_SORT(items, bag, by = "file")` | verbindet Stapel und sortiert nach `file`, `title`, `value`, `weight` oder `amount` |
| `ITEMS_EQUIP(items, bag, slot, to_bag)` | legt den Stapel an; liefert den Platz oder -1 |
| `ITEMS_REASON$(items)` | warum der letzte Befehl nicht alles tat |
| `ITEMS_LOOTS(items)` | die Namen der Beutetafeln |
| `ITEMS_ROLL(items, loot)` | zieht Beute: Gegenstand und Menge |
| `ITEMS_SET_SEED(items, seed)` | Keim für `ITEMS_ROLL` |
| `ITEMS_RECIPES(items, tag = "")` | die Namen der Rezepte, mit `tag` nur die mit dieser Marke |
| `ITEMS_RECIPE_TITLE$(items, recipe)` | der Name zum Anzeigen |
| `ITEMS_RECIPE_NEEDS(items, recipe)` | was das Rezept verbraucht |
| `ITEMS_RECIPE_KEEPS(items, recipe)` | was dabei sein muss und bleibt |
| `ITEMS_RECIPE_MAKES(items, recipe)` | was entsteht |
| `ITEMS_MISSING(items, bag, recipe)` | was im Behälter dazu fehlt |
| `ITEMS_CAN_CRAFT(items, bag, recipe)` | ist alles da und Platz für das Ergebnis? |
| `ITEMS_CRAFT(items, bag, recipe)` | stellt her, alles oder nichts |
| `ITEMS_SAVE$(items)` | der Stand als Text |
| `ITEMS_RESTORE(items, state)` | liest einen Stand und liefert, was keinen Platz mehr fand |

## Grenzen

Eine Datei bis 4 MB, 10 000 Plätze je Behälter, 1 000 000 Stück je Stapel,
eine Million Züge je `ITEMS_ROLL`. Gegenstände haben keinen eigenen Zustand
je Stück: ein abgenutztes Schwert ist ein eigener Gegenstand.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch, mit Datei
und Zeile:
`ITEMS_LOAD: spiel.items:12: den Gegenstand birne gibt es nicht`,
`ITEMS_ADD: den Behaelter sck gibt es nicht`,
`ITEMS_ADD: helm braucht den Wert kraft, den held nicht hat`.
Nach `ITEMS_FREE` meldet sich das Handle wie jedes andere.

Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-items.md](intern/entwurf-modul-items.md).
