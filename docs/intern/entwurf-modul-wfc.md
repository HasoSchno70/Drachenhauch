# Entwurf: das Modul wfc (Kachelsynthese)

Stand 2026-12-01. Das dritte Modul für Spielfelder nach
[grid](../modul-grid.md) (Raster, Wege, Sicht) und
[mapgen](../modul-mapgen.md) (Gelände aus Rauschen): **Bauwerke aus
Regeln**. Straßen, die sich treffen, Flüsse mit Brücken, Mauern mit
Ecken, Dungeons mit Gängen -- alles, wo es darauf ankommt, dass jede Kachel
zu ihren Nachbarn passt. Rauschen kann das nicht. Ein reines Rechenmodul
ohne fremde Crates, gebaut wie `qr`, `grid` und `mapgen` über `modul.yml`.

## Name: `wfc`

`IMPORT "wfc"`, Befehle `WFC_*`, Handle-Typ `WFC`. „Wave Function
Collapse“ ist seit Maxim Gumins Fassung von 2016 der Name, unter dem man
das Verfahren sucht und findet; die Abkürzung ist kurz und eindeutig. Es
gibt kein eingebautes Modul und keinen Befehl dieses Namens. Ordner
`rust/module/wfc`.

## Das Verfahren

Jedes Feld der Ausgabe hat eine Menge möglicher Kacheln, anfangs alle.
Dann immer wieder:

1. **Beobachten:** das Feld mit den **wenigsten** Möglichkeiten (über 1)
   nehmen -- bei Gleichstand ein zufälliges -- und dort eine Kachel nach
   ihrem Gewicht ziehen.
2. **Fortpflanzen:** jede Kachel aus den Nachbarfeldern streichen, die zu
   keiner verbliebenen Kachel daneben passt, und das weiter, bis sich nichts
   mehr ändert (Zählweise wie bei Gumin: je Feld, Kachel und Richtung, wie
   viele Kacheln des Nachbarn sie stützen; fällt die Zahl auf 0, fällt die
   Kachel).
3. Bleibt einem Feld keine Kachel, ist das ein **Widerspruch**: der Versuch
   ist gescheitert, `WFC_RUN` fängt mit dem weiterlaufenden Zufall von vorn
   an (bis `tries` Mal).

**Die wenigsten Möglichkeiten statt Shannon-Entropie.** Gumin wählt das
Feld kleinster Entropie (mit `log`). Die Zahl der Möglichkeiten führt fast
immer zum selben Bild, und sie braucht keinen Logarithmus -- `ln` ist nicht
auf jedem System bitgleich, und das Modul verspricht wie mapgen: **gleicher
Keim, gleiche Ausgabe auf jedem System** (nur `+ - * /` auf Gewichten).
Das kleinste Feld findet ein Haufen mit Zufallsschlüssel (Gleichstand
zufällig, ohne die ganze Karte je Schritt abzusuchen).

## Zwei Arten, Regeln zu geben

**1. Kacheln mit Kanten** (das „einfache Kachelmodell“). Jede Kachel hat
vier Kanten (oben, rechts, unten, links), jede Kante eine Bezeichnung als
Text. Zwei Kacheln passen nebeneinander, wenn die rechte Kante der linken
gleich der linken Kante der rechten ist (oben/unten ebenso). Kanten werden
**in Koordinatenrichtung** gelesen: oben und unten von links nach rechts,
links und rechts von oben nach unten. Eine Straße mittig ist `"gsg"`
(Gras, Straße, Gras) -- symmetrisch, also gleich in jede Richtung; eine
Kante `"ab"` passt dann nur an eine gleich gelesene `"ab"`.

```basic
DIM gras AS INTEGER = WFC_TILE(w, "gras", "g", "g", "g", "g", weight: 4)
DIM gerade AS INTEGER = WFC_TILE(w, "gerade", "s", "g", "s", "g", rotations: 2)
DIM kurve AS INTEGER = WFC_TILE(w, "kurve", "s", "s", "g", "g", rotations: 4)
```

`rotations` (1, 2 oder 4) legt die Drehungen um 90° im Uhrzeigersinn als
eigene Kacheln an, Nummern hintereinander. Beim Drehen wandern die Kanten
im Kreis, und wo sich die Leserichtung umkehrt, wird die Bezeichnung
umgedreht (die linke Kante wird oben, von unten nach oben gelesen). Wer
eine symmetrische Kachel viermal dreht, bekommt vier gleiche -- das Modul
prüft das nicht; das Gewicht gilt je Drehung.

Wo Kanten nicht reichen, erlaubt `WFC_ALLOW(w, a, b, direction)` ein Paar
ausdrücklich (`b` liegt `direction` von `a`, also rechts/unten/links/oben).
Beides zusammen: ein Paar passt, wenn die Kanten gleich sind ODER es
erlaubt wurde.

`WFC_BORDER(w, edge)` verlangt am Kartenrand eine Kante (`"g"`: keine
Straße läuft aus der Karte). Ohne Rand-Kante darf am Rand alles stehen.

**2. Aus einem Beispiel** (das „überlappende Modell“). `WFC_SAMPLE(w,
values, width, height, n = 3)` nimmt eine kleine Karte aus Zahlen (etwa
16 × 16 von Hand gezeichnet) und lernt alle n × n-Ausschnitte, samt
Drehungen und Spiegelungen (`symmetry` 1, 2, 4 oder 8) und wie oft sie
vorkommen. Die Ausgabe besteht dann nur aus Ausschnitten, die es im
Beispiel gibt, überlappend -- sie sieht aus wie das Beispiel, ist aber
neu. Die Werte der Ausgabe sind die Zahlen des Beispiels, nicht Nummern
von Kacheln. `periodic_input` sagt, ob das Beispiel an den Rändern
weiterläuft (ein Muster, das sich wiederholt) oder nicht.

Beide Arten in einem Handle mischen ist ein Fehler: wer `WFC_SAMPLE` ruft,
nachdem es Kacheln gibt (oder umgekehrt), bekommt eine Meldung.

**Ränder der Ausgabe:** `WFC_NEW(..., periodic = FALSE)`. Mit `TRUE` ist
die Ausgabe ein Ring (die rechte Spalte passt an die linke) -- für
Texturen und Weltkarten, die man kacheln will. Im Beispielmodell ohne
Ring liegen nur (width - n + 1) × (height - n + 1) Ausschnitte; die
letzten Reihen und Spalten nehmen die übrigen Werte des Ausschnitts davor,
so ist die Ausgabe trotzdem width × height groß.

## Vorgaben

`WFC_SET(w, col, row, value)` legt ein Feld fest (eine Stadtmitte, ein
Tor im Norden), `WFC_SET_ALL(w, values)` alle auf einmal, `-1` = frei. So
geht eine Maske von mapgen hinein: Wasser ist schon Wasser, der Rest wird
erzeugt. Im Beispielmodell meint der Wert eine Zahl des Beispiels. Vorgaben
gelten für jeden Versuch; widersprechen sie einander, scheitert `WFC_RUN`
gleich (FALSE) statt zehnmal.

## Schrittweise

`WFC_RUN(w, tries = 10)` rechnet bis zum Ende und liefert, ob es
gelungen ist. Für eine Anzeige, die beim Entstehen zusieht, gibt es
`WFC_STEP(w, count = 1)`: so viele Beobachtungen, dann zurück; Ergebnis
`0` = läuft noch, `1` = fertig, `-1` = Widerspruch. `WFC_GET` liefert
dazwischen `-1` für Felder, die noch offen sind, `WFC_OPTIONS` je Feld die
Zahl der Möglichkeiten (für eine Einfärbung „noch unentschieden“).
`WFC_RESET` fängt von vorn an (mit den Vorgaben).

## Befehle

| Befehl | Was es tut |
|---|---|
| `WFC_NEW(width, height, seed = 0, periodic = FALSE)` | das Handle |
| `WFC_FREE(wfc)` | |
| `WFC_WIDTH`, `WFC_HEIGHT` | |
| `WFC_SET_SEED(wfc, seed)` | neuer Keim, fängt von vorn an |
| `WFC_TILE(wfc, name, up, right, down, left, weight = 1.0, rotations = 1)` | Kachel mit Kanten, liefert die erste Nummer |
| `WFC_ALLOW(wfc, a, b, direction)` | Paar ausdrücklich erlauben |
| `WFC_BORDER(wfc, edge)` | Kante, die am Rand liegen muss |
| `WFC_TILE_COUNT(wfc)` | Zahl der Kacheln (mit Drehungen) bzw. der gelernten Ausschnitte |
| `WFC_TILE_NAME$(wfc, tile)` | Name der Kachel |
| `WFC_TILE_ROTATION(wfc, tile)` | 0..3, Viertelumdrehungen im Uhrzeigersinn |
| `WFC_SAMPLE(wfc, values, width, height, n = 3, symmetry = 8, periodic_input = TRUE)` | aus einem Beispiel lernen, liefert die Zahl der Ausschnitte |
| `WFC_SET(wfc, col, row, value)` | Feld vorgeben |
| `WFC_SET_ALL(wfc, values)` | alle Felder, -1 = frei |
| `WFC_RESET(wfc)` | von vorn (mit Vorgaben) |
| `WFC_RUN(wfc, tries = 10)` | bis zum Ende, TRUE = gelungen |
| `WFC_STEP(wfc, count = 1)` | Schritte; 0 läuft, 1 fertig, -1 Widerspruch |
| `WFC_GET(wfc)` | Ergebnis in Indexfolge, -1 = offen |
| `WFC_OPTIONS(wfc)` | Möglichkeiten je Feld |

Indexfolge `row * width + col` wie grid und mapgen: `WFC_GET` geht mit
`GRID_SET_ALL` in ein Raster, eine Ebene von mapgen mit `WFC_SET_ALL`
hinein.

## Grenzen

- Nur Quadrate, vier Nachbarn. Hexfelder bräuchten sechs Kanten und sechs
  Drehungen und ein anderes Beispielmodell; das kommt, wenn ein Spiel es
  braucht.
- Bis 4096 Kacheln/Ausschnitte, bis 1 Million Felder und
  Felder × Kacheln bis 16 Millionen (das Modul hält je Feld, Kachel und
  Richtung einen Zähler). `n` im Beispielmodell 2 bis 5.
- Kein Zurückgehen (Backtracking): nach einem Widerspruch beginnt ein neuer
  Versuch. Bei vernünftigen Regeln gelingt fast jeder; bei sehr strengen
  hilft `tries`.
- Keine Bilder: das Modul rechnet mit Nummern. Wie eine Kachel aussieht,
  entscheidet das Programm (das Beispiel zeichnet Straßen mit `LINE`).

## Prüfung

- Rust-`#[test]`s in `src/synth.rs`: Drehung der Kanten, Nachbarschaft,
  jede fertige Ausgabe erfüllt jede Regel (Kanten, Rand, Vorgaben, Ring),
  Ausschnitte des Beispiels, Widerspruch bei unvereinbaren Vorgaben,
  gleicher Keim gleiches Ergebnis.
- `tests/pruef/werkzeugkette/modul_wfc.dhtest` baut die Bibliothek und
  ruft jeden Befehl, die Fehler, Englisch und das Beispiel (mit Bild).
