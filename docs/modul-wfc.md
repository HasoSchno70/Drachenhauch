# Kachelsynthese: das Modul wfc

Straßen, die sich treffen, Flüsse mit Brücken, Mauern mit Ecken, Räume mit
Türen -- Karten aus Kacheln, bei denen jede zu ihren Nachbarn passt. `wfc`
(„Wave Function Collapse“) setzt sie Feld für Feld zusammen, nach Regeln,
die das Programm gibt: Kacheln mit **Kanten** oder ein kleines
**Beispiel**, aus dem das Modul lernt. `wfc` ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die `IMPORT "wfc"`
lädt, nicht Teil der Laufzeit. Es passt zu [grid](modul-grid.md) und
[mapgen](modul-mapgen.md): alle drei zählen die Felder in derselben Folge.

## Holen

```bash
dhrt paket suche kachel
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-wfc/drachenhauch-modul-wfc.zip --als wfc
```

Das legt die Bibliothek für alle Systeme nach `pakete/wfc/`. Selbst bauen:
`cargo build --release` in [`rust/module/wfc`](../rust/module/wfc/README.md)
und die Bibliothek neben das Programm legen.

## Straßen aus Kanten

```basic
IMPORT "wfc"
DIM w AS WFC = WFC_NEW(30, 20, seed: 1)
DIM gras AS INTEGER = WFC_TILE(w, "gras", "g", "g", "g", "g", weight: 8)
DIM gerade AS INTEGER = WFC_TILE(w, "gerade", "s", "g", "s", "g", rotations: 2)
DIM kurve AS INTEGER = WFC_TILE(w, "kurve", "s", "s", "g", "g", rotations: 4)
DIM kreuz AS INTEGER = WFC_TILE(w, "kreuz", "s", "s", "s", "s", weight: 0.3)
WFC_BORDER(w, "g")
IF WFC_RUN(w) THEN
    DIM karte AS ARRAY OF INTEGER = WFC_GET(w)
    PRINT WFC_TILE_NAME$(w, karte[0]); " "; WFC_TILE_ROTATION(w, karte[0])
END IF
```

Jede Kachel hat vier Kanten in der Folge **oben, rechts, unten, links**,
jede Kante ist ein Text. Zwei Kacheln passen nebeneinander, wenn die
Kanten, die sich berühren, gleich sind: hier `"s"` (Straße) an `"s"`,
`"g"` (Gras) an `"g"`. `WFC_GET` liefert je Feld die Nummer der Kachel;
wie sie aussieht, entscheidet das Programm. Ein vollständiges Programm
mit Wald, Häusern, Flüssen und Brücken, das beim Entstehen zusehen lässt,
ist [`examples/kachelstadt`](../examples/kachelstadt/LIESMICH.md).

## Kanten und Drehungen

* **Leserichtung:** oben und unten werden von links nach rechts gelesen,
  links und rechts von oben nach unten. Eine Kante aus einem Zeichen liest
  sich in jede Richtung gleich; `"gsg"` (Gras, Straße, Gras) auch. Eine
  Kante `"ab"` passt nur an eine gleich gelesene `"ab"` -- so lassen sich
  Kacheln bauen, die nur in einer Richtung aneinanderpassen.
* **Drehungen:** `rotations` 2 oder 4 legt die Kachel zusätzlich um 90°,
  180°, 270° im Uhrzeigersinn gedreht an, als eigene Nummern direkt
  hinter der ersten. `WFC_TILE` liefert die erste Nummer,
  `WFC_TILE_ROTATION` sagt zu jeder Nummer, wie oft gedreht ist. Beim
  Drehen wird die linke Kante zur oberen (umgekehrt gelesen), die obere
  zur rechten, die rechte zur unteren (umgekehrt), die untere zur linken.
  Eine Gerade braucht 2 Drehungen, eine Kurve 4; wer eine symmetrische
  Kachel viermal dreht, bekommt vier gleiche.
* **Gewicht:** `weight` macht eine Kachel häufiger (je Drehung). Viel
  Gras und wenige Kreuzungen geben eine ruhige Karte.
* **Ausdrücklich erlauben:** `WFC_ALLOW(w, a, b, "right")` lässt Kachel `b`
  rechts neben `a` zu, auch wenn die Kanten nicht gleich sind (die
  Gegenrichtung gilt mit). Kanten und erlaubte Paare gelten zusammen.
* **Rand:** `WFC_BORDER(w, "g")` verlangt am Kartenrand die Kante `"g"` --
  keine Straße läuft aus der Karte.

## Aus einem Beispiel lernen

```basic
DIM r AS WFC = WFC_NEW(60, 40, seed: 2)
DIM vorlage AS ARRAY OF INTEGER = [1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 1, 0, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1]
PRINT WFC_SAMPLE(r, vorlage, 6, 6, n: 3, periodic_input: FALSE); " Ausschnitte"
IF WFC_RUN(r, 30) THEN PRINT WFC_GET(r)
```

`WFC_SAMPLE` nimmt eine kleine Karte aus Zahlen (Indexfolge, ab 0) und
lernt jeden Ausschnitt von `n` × `n` Feldern, samt Drehungen und
Spiegelungen (`symmetry` 1, 2, 4 oder 8 Lagen) und wie oft er vorkommt.
Die Ausgabe setzt sich nur aus solchen Ausschnitten zusammen, überlappend
-- sie sieht aus wie das Beispiel, ist aber neu und so groß wie die Karte.
`WFC_GET` liefert hier die **Zahlen des Beispiels**, nicht Nummern von
Kacheln. `periodic_input` sagt, ob das Beispiel am Rand weiterläuft (ein
Muster) oder dort aufhört (Räume mit Mauer ringsum). `n` = 2 lernt nur
Nachbarn, 3 schon Ecken und Gänge; größer wird genauer, braucht aber ein
größeres Beispiel und rechnet länger.

Kacheln und Beispiel lassen sich in einer Karte nicht mischen.

## Vorgaben, Ring, schrittweise

* **Vorgaben:** `WFC_SET(w, col, row, value)` legt ein Feld fest (eine
  Kreuzung in der Mitte, Wasser am Ufer), `WFC_SET_ALL(w, values)` alle,
  `-1` = frei. Im Beispielmodell ist `value` eine Zahl des Beispiels. Die
  Nachbarn richten sich nach der Vorgabe. Vorgaben, die einander
  widersprechen, lassen `WFC_RUN` gleich FALSE liefern.
* **Ring:** `WFC_NEW(..., periodic: TRUE)` -- die rechte Spalte passt an
  die linke, die untere Reihe an die obere. Für Texturen und Weltkarten,
  die man kacheln will.
* **Schrittweise:** `WFC_STEP(w, count)` macht `count` Schritte (je
  Schritt wird ein Feld entschieden und die Nachbarn angepasst) und
  liefert 0 (läuft noch), 1 (fertig) oder -1 (Widerspruch). Dazwischen hat
  `WFC_GET` für offene Felder -1, `WFC_OPTIONS` je Feld die Zahl der
  Kacheln, die dort noch möglich sind. `WFC_RESET` fängt von vorn an (mit
  den Vorgaben).

## Befehle

| Befehl | Was es tut |
|---|---|
| `WFC_NEW(width, height, seed = 0, periodic = FALSE)` | eine Karte (je Seite bis 4096, zusammen bis 1 Million Felder) |
| `WFC_FREE(wfc)` | gibt die Karte frei |
| `WFC_WIDTH(wfc)` / `WFC_HEIGHT(wfc)` | Spalten und Reihen |
| `WFC_SET_SEED(wfc, seed)` | neuer Keim, fängt von vorn an |
| `WFC_TILE(wfc, name, up, right, down, left, weight = 1.0, rotations = 1)` | eine Kachel mit Kanten; `rotations` 1, 2 oder 4; liefert die erste Nummer |
| `WFC_ALLOW(wfc, a, b, direction)` | erlaubt Kachel `b` in Richtung `direction` (`right`, `down`, `left`, `up`) neben `a` |
| `WFC_BORDER(wfc, edge)` | die Kante, die am Kartenrand liegen muss (`""` = keine) |
| `WFC_TILE_COUNT(wfc)` | Zahl der Kacheln (mit Drehungen) bzw. der gelernten Ausschnitte |
| `WFC_TILE_NAME$(wfc, tile)` | der Name einer Kachel |
| `WFC_TILE_ROTATION(wfc, tile)` | wie oft die Kachel gedreht ist, 0..3 (Viertel im Uhrzeigersinn) |
| `WFC_SAMPLE(wfc, values, width, height, n = 3, symmetry = 8, periodic_input = TRUE)` | lernt aus einem Beispiel; liefert die Zahl der Ausschnitte |
| `WFC_SET(wfc, col, row, value)` | gibt ein Feld vor, -1 = frei |
| `WFC_SET_ALL(wfc, values)` | gibt alle Felder vor, -1 = frei |
| `WFC_RESET(wfc)` | fängt von vorn an, mit den Vorgaben |
| `WFC_RUN(wfc, tries = 10)` | rechnet bis zum Ende, nach einem Widerspruch neu; TRUE = gelungen |
| `WFC_STEP(wfc, count = 1)` | `count` Schritte; 0 läuft noch, 1 fertig, -1 Widerspruch |
| `WFC_GET(wfc)` | das Ergebnis in Indexfolge `row * width + col`, -1 = noch offen |
| `WFC_OPTIONS(wfc)` | je Feld, wie viele Kacheln dort noch möglich sind |

## Was das Verfahren tut

Anfangs ist in jedem Feld jede Kachel möglich. Dann wird immer wieder das
Feld mit den **wenigsten** Möglichkeiten genommen (bei Gleichstand ein
zufälliges) und dort eine Kachel nach ihrem Gewicht gezogen. Danach fällt
in den Nachbarfeldern jede Kachel weg, die nicht mehr passt, und in deren
Nachbarn, bis sich nichts mehr ändert. Bleibt einem Feld keine Kachel,
ist das ein **Widerspruch**: `WFC_RUN` beginnt einen neuen Versuch, bis zu
`tries` Mal. Bei vernünftigen Regeln gelingt fast jeder Versuch; wenn
nicht, helfen mehr Füllkacheln (Gras passt an alles Gras) oder mehr
`tries`.

**Gleicher Keim, gleiche Karte** auf jedem System -- eine Karte lässt sich
als Zahl speichern. `WFC_RESET` und ein neuer Versuch nach einem
Widerspruch nehmen den Zufall weiter; erst `WFC_SET_SEED` setzt ihn
zurück.

## Tempo und Grenzen

Felder mal Kacheln dürfen 4 Millionen nicht überschreiten (das Modul hält
je Feld, Kachel und Richtung einen Zähler): 100 × 100 Felder mit 400
Kacheln, 200 × 200 mit 100. Eine Stadt von 30 × 20 mit 25 Kacheln
rechnet in einem Augenblick.

Nur Quadrate mit vier Nachbarn; Hexfelder kann das Modul nicht. Bilder
zeichnet es nicht -- es liefert Nummern, das Programm malt.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch:
`WFC_RUN: es gibt noch keine Regeln -- erst WFC_TILE oder WFC_SAMPLE`,
`WFC_TILE: rotations muss 1, 2 oder 4 sein, nicht 3`.
Eine freigegebene Karte meldet sich wie jedes Handle
(„das WFC-Handle 0 wurde mit WFC_FREE freigegeben“).

Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-wfc.md](intern/entwurf-modul-wfc.md).
