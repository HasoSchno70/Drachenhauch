# Entwurf: das Modul hop (Jump-and-Run-Spiele)

Stand 2026-12-04. Die drei Stufen und vier weitere sind gebaut als eigenes Modul
(`rust/module/hop`, [Handbuch](../modul-hop.md)). Was beim Bau anders wurde,
steht unter „Beim Bau“.

## Wozu

Für Jump-and-Runs gibt es heute `controller` (laufen, verzeihender Sprung),
`tile_collide` und `tiled`. Alles Weitere schreibt jedes Spiel selbst:
Schrägen, Plattformen zum Durchspringen, bewegte Plattformen, Leitern,
Doppel- und Wandsprung, Gegner, Schalter, Speicherpunkte. Gerade die ersten
drei sind schwer richtig hinzubekommen.

`hop` rechnet die ganze Welt eines Levels und meldet, was passiert. Das
Programm zeichnet, spielt Töne und entscheidet, was ein Ereignis bedeutet.
So kann jedes Spiel anders aussehen.

`controller` und `tile_collide` bleiben, wie sie sind. Wer nur eine Figur
über Kacheln laufen lassen will, braucht kein Modul.

## Name

`hop` (`HOP_*`, Typ `HOP`). Ein Modul beginnt jeden Befehl mit seinem
Namen, und diese Befehle ruft man in jedem Bild; `PLATFORMER_` wäre dafür
zu lang. `JUMP_` klänge wie der Befehl zum Springen. `HOP_` ist im
Befehlsverzeichnis frei.

## So sieht ein Spiel aus

Die Datei `wald.hop`:

```text
hero
    size 12 22
    speed 180
    jump_height 56          // 56 Pixel hoch,
    jump_time 360           // nach 360 ms oben
    air_jumps 1             // Doppelsprung
    health 3

enemy schnecke
    size 14 12
    speed 30
    walk
    edge

item licht
    size 8 8
    gives lichter 1

level waldrand "Am Waldrand"
    s = enemy schnecke
    o = item licht
    map
        ..............................
        ..........o.o.................
        .........=====........o.......
        ................/##\..........
        .@....s......../####\...s...>.
        ##############################
```

Und das Programm dazu:

```text
IMPORT "hop"
IMPORT "input"
DIM h AS HOP = HOP_LOAD("wald.hop")
SCREEN(480, 270, "Am Waldrand", 2)
HOP_LEVEL_START(h, "waldrand")

WHILE NOT QUITREQUESTED()
    INPUT_UPDATE()
    HOP_SET_INPUT(h, INPUT_AXIS("left", "right"), INPUT_AXIS("up", "down"), INPUT_DOWN("jump"))
    HOP_STEP(h, DELTA())

    DIM e AS STRING = HOP_NEXT$(h)
    WHILE e <> ""
        IF e = "item" THEN AUDIO_PLAY(pling)
        IF e = "goal" THEN HOP_LEVEL_START(h, "muehle")
        e = HOP_NEXT$(h)
    WEND

    CLS(nacht)
    CAMERA_FOLLOW(HOP_X(h), HOP_Y(h), 480, 270)
    ' Kacheln, Dinge und Figur zeichnen
    FLIP()
WEND
```

Ein einfaches Spiel soll so mit 60 bis 80 Zeilen auskommen. Das Beispiel
von Stufe 1 misst das nach.

## Bewegung in ganzen Pixeln

Das ist die wichtigste Entscheidung des Moduls. Figuren und Plattformen
liegen auf ganzen Pixeln, der Rest eines Schritts wird aufgehoben und kommt
zum nächsten dazu. Eine Bewegung um fünf Pixel sind fünf Bewegungen um
eines. Nach jeder wird geprüft, ob die Figur noch frei steht.

Damit fallen die schweren Fälle fast von selbst ab:

* **Schräge hinauf:** Geht es zur Seite nicht weiter, aber ein Pixel höher
  schon, steigt die Figur.
* **Schräge hinunter:** Stand die Figur und ist der Boden jetzt ein Pixel
  tiefer, geht sie mit. Sie hüpft nicht die Schräge hinab.
* **Durchspringen:** Eine solche Fläche hält nur auf, wer von oben genau
  auf ihr ankommt.
* **Bewegte Plattformen:** Wer daraufsteht, fährt um dieselben ganzen Pixel
  mit. Wer im Weg ist, wird geschoben. Wer dabei nicht ausweichen kann, wird
  zerquetscht, und das ist ein Ereignis.

Mit Kommazahlen müsste jede dieser Regeln mit Toleranzen arbeiten, und die
Toleranzen geraten aneinander. Eine Plattform, die um 0,0001 Pixel in der
Figur steckt, ist dort der Normalfall.

**Nachgemessen** mit einem Wegwerf-Prototyp (Kacheln zu 16 Pixeln, Figur
12 × 22, 120 Schritte je Sekunde):

| Probe | Ergebnis |
|---|---|
| 45 Grad hinunter und wieder hinauf, fest und zum Durchspringen | nie in der Luft, so schnell wie auf ebenem Boden |
| Mitfahren, waagerecht, senkrecht und schräg, je 20 000 Schritte | kein Schritt daneben |
| 400 zufällige Level mit je vier Plattformen und Zufallseingaben, 2 Millionen Schritte | nie in einer Wand |
| Tempo mit 20 Plattformen | rund 0,1 µs je Figur und Schritt |

Der Prototyp hat auch zwei Stellen gezeigt, die der Bau beachten muss:

* **Die Füße schweben auf Schrägen,** bis zur halben Breite der Figur, weil
  eine Ecke ihres Rechtecks aufliegt und nicht die Mitte. Gerechnet wird so
  weiter. `HOP_Y` nennt beim Stehen auf einer Schräge die Höhe des Bodens
  unter der Mitte, und das Bild stimmt.
* **Beim Mitfahren darf die Regel „Schräge hinunter“ nicht gelten.** Die
  Plattform selbst zählt in diesem Moment nicht als Boden, und die Figur
  könnte sonst um ein Pixel in sie hineinrutschen.

**Grenzen:** Schrägen bis 45 Grad, keine drehenden Plattformen, keine
Loopings. Dafür gibt es `physics2d`.

## Feste Schritte

`HOP_STEP` rechnet innen immer mit 1/120 Sekunde und hebt den Rest
auf. Ein Sprung ist darum bei 30 wie bei 144 Bildern gleich hoch, und
dieselben Eingaben ergeben auf jedem System dasselbe Spiel. Das macht die
Wiederholung in Stufe 3 möglich.

* **Ruckelfrei:** `HOP_X` und `HOP_Y` nennen die Lage zwischen den letzten
  beiden Schritten. Das kostet höchstens 8 ms Verzögerung. Nach einem
  Versetzen (Tür, Neustart) wird nicht gemittelt.
* **Kein Tastendruck geht verloren:** Ein Sprung, der zwischen zwei Schritte
  fällt, gilt im nächsten. `HOP_SET_INPUT` nimmt den gehaltenen Zustand, das
  Drücken erkennt das Modul selbst.
* Ein Bild, das hing, rechnet höchstens eine Viertelsekunde nach.

Längen zählen Pixel, Geschwindigkeiten Pixel je Sekunde, Zeiten
Millisekunden, `dt` Sekunden wie `DELTA`.

## Die Figur

Was sie kann, steht unter `hero`. Alles hat eine Vorgabe, die sich gut
anfühlt; eine leere Figur läuft und springt sofort.

| Zeile | Bedeutung |
|---|---|
| `speed 180`, `accel 1400`, `brake 1800`, `air 0.7` | laufen; `air` ist der Anteil der Beschleunigung in der Luft |
| `run 260` | schneller, solange die Lauftaste gehalten ist |
| `jump_height 56`, `jump_time 360` | Sprunghöhe und Zeit bis oben; die Schwerkraft folgt daraus |
| `fall 1.4` | so viel schneller fällt sie als sie steigt |
| `coyote 90`, `buffer 110` | Gnadenfristen nach der Kante und vor der Landung |
| `air_jumps 1` | Sprünge in der Luft |
| `wall_slide 60`, `wall_jump 200` | an der Wand rutschen und sich abstoßen |
| `dash 400`, `dash_time 140` | Sprint in eine Richtung, einmal je Bodenkontakt |
| `duck 12`, `climb 90`, `swim 110` | ducken (Höhe), klettern, schwimmen |
| `health 3`, `safe 1000` | Leben und unverwundbare Zeit nach einem Treffer |

Man schreibt die **Sprunghöhe** und nicht Kraft und Schwerkraft: Ob die
Figur über drei Kacheln kommt, soll man in der Datei lesen können. Zur
Laufzeit ändert `HOP_SET` einen Wert, etwa `air_jumps` nach einem Fund.

`HOP_STATE$` sagt, was die Figur gerade tut: `idle`, `run`, `brake`,
`jump`, `fall`, `duck`, `slide`, `climb`, `swim`, `dash`, `hurt`, `dead`.
Die Wörter passen direkt als Namen für `SPRITE_PLAY`.

## Das Level

**Als Zeichenkarte** in der Datei. Feste Zeichen: `.` leer, `#` fest, `/`
und `\` Schrägen, `=` zum Durchspringen, `H` Leiter, `~` Wasser, `^`
Stacheln, `@` Start, `>` Ziel. Weitere Kachelarten (Eis, Laufband,
zerbrechlich, flache Schrägen über zwei Kacheln) und alle Dinge bekommen im
Kopf des Levels ein eigenes Zeichen.

**Aus Tiled** mit `HOP_LEVEL_LOAD`. Die Kachelart steht in der Eigenschaft
`kind`. Hat ein Tileset nur `solid`, wie es `tile_collide` liest, geht das
auch: Alte Karten laufen ohne Änderung. Objekte werden zu Dingen, ihr Typ
ist der Name aus der `.hop`-Datei. Das Modul liest die Datei selbst; die
Karte aus dem eingebauten `tiled` kommt bei eigenen Modulen nicht an.

**Aus einem Feld** mit `HOP_LEVEL_NEW`, für Karten aus `mapgen` oder `wfc`.

## Dinge

Alles Bewegliche außer der Figur ist ein **Ding** mit einer Nummer:
Gegner, Gegenstände, Plattformen, Sprungfedern, Schalter, Türen,
Speicherpunkte, Schüsse, Auslöser.

Gegner haben einfache Verhalten, die man kombiniert: `walk`, `edge` (dreht an
der Kante um), `hop`, `fly` (hin und her oder auf einer Welle), `shoot`,
`chase`. Wer mehr will, schreibt `free` und steuert den
Gegner selbst mit `HOP_THING_SET_INPUT`: Er läuft dann mit derselben Physik
wie die Figur, gelenkt vom Programm oder vom Modul `behavior`. So entsteht
ein Endgegner.

Ereignisse holt `HOP_NEXT$` ab, eines nach dem anderen, bis `""` kommt, wie
bei `story`. Vorgesehen sind: `jump`, `land`, `item`, `stomp`, `hurt`,
`dead`, `crush`, `spring`, `switch`, `door`, `break`, `checkpoint`, `enter`,
`goal`. Das Ding dazu nennt `HOP_EVENT_THING`, den Ort `HOP_EVENT_X` und
`HOP_EVENT_Y` (für Partikel).

## Befehle

| Bereich | Befehle | Stufe |
|---|---|---|
| Datei | `HOP_LOAD`, `HOP_NEW`, `HOP_FREE` | 1 |
| Level | `HOP_LEVELS`, `HOP_LEVEL$`, `HOP_LEVEL_TITLE$`, `HOP_LEVEL_START`, `HOP_LEVEL_LOAD`, `HOP_LEVEL_NEW`, `HOP_LEVEL_WIDTH`, `HOP_LEVEL_HEIGHT` | 1 |
| Kacheln | `HOP_TILE_SIZE`, `HOP_TILE$`, `HOP_SET_TILE`, `HOP_TILES` (der sichtbare Ausschnitt als Feld) | 1 |
| Schritt | `HOP_SET_INPUT`, `HOP_STEP` | 1 |
| Figur | `HOP_X`, `HOP_Y`, `HOP_VX`, `HOP_VY`, `HOP_STATE$`, `HOP_FACING`, `HOP_ON_GROUND`, `HOP_PUSH`, `HOP_SET_POS`, `HOP_SET`, `HOP_GET` | 1 |
| Ereignisse | `HOP_NEXT$`, `HOP_EVENT_THING`, `HOP_EVENT_X`, `HOP_EVENT_Y`, `HOP_EVENT_VALUE` (Stufe 26) | 1 |
| Dinge lesen | `HOP_THINGS`, `HOP_THING_KIND$`, `HOP_THING_X`, `HOP_THING_Y`, `HOP_THING_STATE$`, `HOP_THING_GET` | 1 |
| Leben und Zähler | `HOP_HURT`, `HOP_HEALTH`, `HOP_RESPAWN`, `HOP_COUNT`, `HOP_SET_COUNT` | 1 |
| Dinge ändern | `HOP_THING_FACING`, `HOP_THING_ADD`, `HOP_THING_REMOVE`, `HOP_THING_SET`, `HOP_THING_PUSH`, `HOP_THING_HURT`, `HOP_THING_SET_INPUT`, `HOP_THING_AT` | 2 |
| Kampf und Stand | `HOP_ATTACK` (Trefferfeld), `HOP_SAVE$`, `HOP_RESTORE` | 2 |
| Kamera | `HOP_CAMERA_SET`, `HOP_CAMERA_X`, `HOP_CAMERA_Y` | 3 |
| Wiederholung | `HOP_TIME`, `HOP_REPLAY$`, `HOP_GHOST_ADD`, `HOP_GHOST_X`, `HOP_GHOST_Y`, `HOP_GHOST_STATE$`, `HOP_GHOST_FACING`, `HOP_GHOST_TIME` | 3 |

Das sind 65 Befehle, 54 davon in Stufe 1 und 2. Die erste Schätzung lag bei 90 bis 110. Weniger sind es,
weil Eigenschaften von Figur und Gegnern in der Datei stehen und nicht je
einen eigenen Befehl brauchen.

`HOP_X` und `HOP_Y` (und ihre Geschwister bei den Dingen) nennen die Mitte
der Füße. So passt ein Bild jeder Größe, ohne das Trefferrechteck zu kennen.

## Stufen

1. **Welt und Figur:** alles aus der Spalte oben, dazu Schrägen,
   Durchspringen, bewegte Plattformen, Leitern, Wasser, Eis, Stacheln und
   alle Bewegungen der Figur. Dazu das Beispiel mit einem Level. **Danach
   ausprobieren:** Ob sich das Laufen gut anfühlt, sagt kein Test.
2. **Leben im Level:** Gegner, Gegenstände, Schalter, Türen, Federn,
   zerbrechliche Blöcke, Speicherpunkte, Spielstand. Das Beispiel bekommt
   drei Level.
3. **Drumherum:** Kamera mit Ruhezone, Vorausschau und Raumgrenzen,
   Wiederholung und ein Geist, gegen den man um die Wette läuft.

Jede Stufe ist ein PR.

**Beispiel `examples/laternenwald`:** Eine Laternenwärterin geht durch einen
nächtlichen Wald und zündet Laternen an, das sind die Speicherpunkte.
Wind weht sie über Lücken, Nachtfalter löschen das Licht wieder. Welt,
Figuren und Grafik sind neu und eigen; der Satz in `examples/platformer`
bleibt, wo er ist.

## Prüfung

* **Rust-Tests:** die vier Proben von oben als feste Tests; die Sprunghöhe
  stimmt auf ein Pixel mit der Datei überein, bei 30, 60 und 144 Bildern;
  dieselben Eingaben ergeben nach 10 000 Schritten bitgleich dieselbe Welt.
* **`modul_hop.dhtest`** wie bei den anderen Modulen: jeder Befehl, Fehler
  und Grabstein, englische Meldungen, das Beispiel mit `--check` und als
  Bild nach einer halben Minute mit eingespielten Tasten.
* Jeder Fall mit Gegenprobe.

## Was nicht drin ist

* **Zeichnen und Ton.** Der Hintergrund mit Parallaxe ist eine
  Multiplikation mit der Kameralage und steht als Codezeile im Handbuch.
* **Dialoge, Inventar, Licht:** dafür gibt es `story`, `items` und `glow`.
* **Ein Leveleditor:** kam mit Stufe 18 doch noch.
* **Zwei Figuren zugleich:** kam mit Stufe 5 doch noch (siehe unten).

## Beim Bau

Name, Textdatei, Beispiel und die Teilung in Stufen sind so entschieden
(2026-12-03). Dazugekommen oder anders:

* **Werte der Figur sind einzelne Wörter** (`jump_height 56`,
  `jump_time 360`) und nicht Sätze (jump 56 in 360): so heißen sie in der
  Datei wie in `HOP_SET`.
* **Gegenstände, Marken und Speicherpunkte** sind schon in Stufe 1. Ohne sie
  wäre das Beispiel ein Spaziergang gewesen. Eine Marke mit `HOP_PUSH` im
  Programm ist eine Sprungfeder.
* **Ein Ding im Becken steht im Wasser.** In einer Zeichenkarte belegt es ein
  Feld, und das Becken hätte dort sonst ein Loch.
* **Eine Landung braucht zwei Wege:** Endet ein Schritt genau auf dem Boden,
  stößt die Figur nirgends an. Das Ereignis `land` fehlte dann.
* **Das Beispiel ist nachweislich zu schaffen:** Ein Rust-Test sucht sich
  durch beide Level und holt jedes Licht. Er fand beim Bauen der Karten, was
  zu hoch lag.

**In Stufe 2** (2026-12-03):

* **Ein Gegner ist eine zweite Figur.** Er benutzt ihren Körper samt allen
  Werten, das Verhalten drückt nur ihre Tasten. Schrägen, Plattformen und
  Wasser kosteten darum keine Zeile extra.
* **Federn, Wind und Schalter sind Marken** und keine eigenen Arten: eine
  Marke ist schon eine Stelle, die auf die Figur reagiert.
* **Jeder Tritt zählt.** Die Schonzeit nach einem Treffer gilt nicht für einen
  Sprung auf den Kopf, sonst prallt man wirkungslos ab.
* **Der Spielstand hält fest, was geschafft ist, nicht den Augenblick.** Dinge
  stehen darin mit Name und Ort statt mit ihrer Nummer. So passt ein alter
  Stand noch, wenn die Karte sich ändert.
* **Nachtfalter löschen keine Laternen.** Ein Speicherpunkt, der wieder
  ausgeht, wäre nur ärgerlich.

**In Stufe 3** (2026-12-03):

* **Aufgezeichnet wird die Spur, nicht die Tasten.** Die Tasten allein reichen
  nicht: Programme stoßen und versetzen die Figur auch selbst. Und nach jeder
  Änderung an Karte, Gegnern oder Werten liefe ein alter Lauf gegen die Wand.
* **Räume stehen im Level und sind keine Marken.** Eine Marke steht in einer
  Zeichenkarte auf einer Kachel; ein Raum, der unten im Erdreich endet, hätte
  dort ein Loch hinterlassen.
* **Die Kamera gleicht nur aus, was springt.** Waagerecht folgt sie ohne
  Verzögerung, weich sind Vorausschau, Höhe und der Wechsel des Raums. Eine
  insgesamt träge Kamera hinge einer schnellen Figur nach.

**Stufe 4** (2026-12-04): Kisten, Kanten und längere Wege für Plattformen.

* **Eine Kiste ist eine Plattform, die fällt.** Sie wandert mit demselben
  Schritt um ein Pixel wie eine Plattform und nimmt darum mit, wer
  daraufsteht. Vor ihr rücken erst die Kisten im Weg. Jeder kommt je Pixel
  höchstens einmal mit, sonst liefe doppelt so weit, wer auf zweien steht.
* **Was schon fällt, schiebt keiner.** Sonst rutschte eine Kiste über ein Loch
  hinweg, das genau so breit ist wie sie, und gerade dafür sind Kisten da.
* **Kisten fangen mit der Figur neu an.** Wer eine in eine Ecke schiebt, käme
  sonst nie mehr weiter.
* **Eine Kante ist ein Pixel** und keine Kachel: Die Figur merkt sich, woran
  sie hängt, und fährt mit, wenn es sich bewegt.

**Stufe 5** (2026-12-04): bis zu vier Spieler zugleich.

* **Der Spieler ist ein Wert am Ende jedes Befehls,** keine eigene Befehlsfamilie
  und kein „gewählter Spieler“. So laufen alte Programme unverändert, und keine
  Zeile hängt davon ab, was eine andere vorher gewählt hat.
* **Figuren stehen einander nicht im Weg.** Sonst schöbe im Gedränge einer den
  anderen in den Abgrund. Nur eine Kiste hält auf, wer dahintersteht: Niemand soll
  seinen Mitspieler an der Wand zerdrücken.
* **Wer stirbt, kommt zum anderen zurück.** Der Speicherpunkt läge oft weit hinten,
  und die Kamera kann nicht an zwei Orten sein.
* **Die Kamera bleibt beim ersten,** statt genau in die Mitte zu gehen. Die Mitte
  zwischen zwei Räumen läge in keinem.

**Stufe 6** (2026-12-04): Seile zum Schwingen.

* **Gerechnet wird mit dem Ende, nicht mit dem Winkel.** Ein Schritt Schwerkraft,
  dann zurück auf die Länge: Das braucht nur eine Wurzel, und die ist überall
  dieselbe. Ein Sinus wäre es nicht.
* **Das Seil führt, die Figur folgt** Pixel für Pixel wie sonst auch, und steckt
  darum nie in einer Wand. Kommt sie nicht mit, richtet sich das Seil nach ihr.
* **Über die Waagerechte kommt keiner.** Wer lange genug im Takt schwingt, führe
  sonst Karussell.
* **Mit diesem Zustand sind 16 vergeben,** mehr fasst ein Zeichen in einem
  gespeicherten Lauf nicht (`src/spur.rs`).

**Stufe 7** (2026-12-04): Kisten aufheben und werfen.

* **Eine getragene Kiste ist nicht im Level,** die Figur ist so lange um sie
  größer. So braucht keine Regel über Wände und Plattformen eine Ausnahme.
* **Geworfen wird von vor ihr aus,** nie von über dem Kopf: Sonst erschlüge sie
  sich selbst.
* **Ein eigener Befehl statt einer Taste in `HOP_SET_INPUT`:** Ob die Figur
  überhaupt heben kann, entscheidet das Programm.

**Stufe 8** (2026-12-04): eine Zeichenhilfe und Plattformen im Takt.

* **Die Zeichenhilfe ist Drachenhauch, nicht Rust** (`rust/module/hop/view.dh`, im
  Paket dabei). Wer mehr will, liest sie oder kopiert sie; das Modul braucht sie nicht.
* **Formen zuerst, Bilder nach und nach.** Ein Spiel soll sich spielen lassen, bevor
  jemand gemalt hat.
* **Eine durchlässige Plattform ist `offen` wie eine Tür.** Bewegung, Kisten und
  Gegner kennen das schon und brauchten keine neue Regel.
* **Niemand wird eingeschlossen:** Sie wird erst fest, wenn keiner mehr darin steckt.
  Sonst hinge es am Zufall, ob man stirbt.
* **Der Takt folgt der Uhr des Levels,** nicht dem Spieler. Ein Geist und ein
  wiederholter Lauf sehen darum dieselben Plattformen.

**Stufe 9** (2026-12-04): Luft beim Tauchen und Gegenstände, die etwas geben.

* **Ohne `breath` taucht man ewig,** wie bisher. Alte Level ändern sich nicht.
* **Gezählt wird verbrauchte Luft,** nicht die übrige. So ist die Figur voll, wenn der
  Wert mitten im Tauchen dazukommt oder steigt.
* **Ein `boost` gilt allen,** wie die Zähler. Sonst käme zu zweit nur einer weiter.
* **Was nur auf Zeit wirkt, steht nicht im Spielstand.** Gesichert wird, was die Figur
  ohne kann.

**Stufe 10** (2026-12-04): Gleiten, Stampfen und Tore.

* **Beides sind Werte der Figur,** also auch Power-ups (`boost glide 50`).
* **Zwei Zustände mehr, als ein gespeicherter Lauf fasst:** Ein Geist zeigt `glide` und
  `pound` als `fall`. So bleiben alte Läufe gültig.
* **Stampfen gilt nur, wenn man Runter in der Luft drückt.** Wer es schon hielt, ließ
  sich gerade durch ein Brett fallen oder duckte sich.
* **Ein Tor lässt niemanden gleich zurück:** Erst muss die Figur es verlassen oder die
  Taste loslassen.

**Stufe 11** (2026-12-04): Panzer zum Wegtreten.

* **Ein Panzer ist derselbe Gegner,** nur lenkt ihn keiner mehr. Schrägen, Plattformen
  und Wasser gelten ohne eine Zeile extra, und wacht er auf, läuft er weiter.
* **Weh tut er nur, wenn er beim Berühren auf einen zukommt.** Sonst verletzte sich, wer
  dem eigenen Panzer hinterherrennt.

**Stufe 12** (2026-12-04): Plattformen, die fallen.

* **Sie kommen immer wieder,** auch ohne `back`, und mit der Figur sofort. Sonst steckte
  fest, wer den Sprung nicht schafft.
* **Eine fahrende kommt dorthin zurück, wo sie jetzt wäre.** So bleibt sie mit den
  anderen im Takt.

**Stufe 13** (2026-12-04): Schalter auf Zeit.

* **`toggles` hat keine Zeit.** Ob ein zweiter Tritt zurückschaltet oder verlängert, wäre
  Auslegungssache.
* **`opens` und `holds` an derselben Tür gelten zusammen:** Sie bleibt offen, solange einer
  der Schalter an ist. Vorher schloss eine losgelassene Platte auch, was ein Hebel geöffnet hatte.
* **Der Spielstand hält die Zeit nicht fest.** Geladen geht ein solcher Schalter sofort zurück.

**Stufe 14** (2026-12-04): Schießen, und Panzer bleiben liegen.

* **Ein Panzer kehrt zweimal um** und bleibt an der nächsten Wand liegen. Zwischen zwei
  Wänden sauste er sonst für immer hin und her. Ein Block, den er bricht, zählt nicht.
* **Geschossen wird mit einem Befehl,** nicht mit einer Eingabe wie beim Springen: Welche
  Taste es ist und ob vorher etwas anderes gilt (ein Stein in der Hand), weiß das Programm.
* **Der Vorrat ist ein Zähler** wie jeder andere. So ist ein Power-up zum Schießen eine Zeile
  mit `gives`.

**Stufe 15** (2026-12-04): Wachsen und eine Kamera, die fährt.

* **Wachsen ist ein Wert wie jeder andere** (`grow`), kein eigener Zustand. Passt sie nicht
  unter die Decke, bleibt sie klein, bis Platz ist.
* **`hit` macht jeden `boost` zum Schild,** nicht nur das Wachsen.
* **Die fahrende Kamera drückt erst tot, wer ganz aus dem Bild ist.** Wer nur halb hinter dem
  Rand steckt, kommt vielleicht noch über die Wand.
* **Ohne `HOP_CAMERA_SET` fährt nichts.** Ein Rand braucht ein Bild.

**Stufe 16** (2026-12-04): Gegner, die an Wänden und Decken kriechen.

* **Der Körper dreht sich nicht mit,** nur das Bild. Gedreht passte ein länglicher Gegner an
  einer Ecke nicht mehr dorthin, wo er gerade war.
* **Er hält sich an allem Festen,** auch an fahrenden Plattformen, und fährt dann mit wie eine
  Figur, die an der Kante hängt. Eine Kachel hält fester als eine Plattform.
* **Wo es um die Ecke keinen Halt gibt, kehrt er um** (am Ende eines Stegs, am Rand des Levels).

**Stufe 17** (2026-12-04): Das Bild teilt sich.

* **Geteilt wird nur, wenn es sein muss.** Nebeneinander spielt es sich in einem Bild besser.
* **Auseinander geht es später als wieder zusammen:** Getrennt ist, wer ganz aus dem Bild ist,
  zusammen kommen alle erst, wenn sie ganz darin und nah beieinander sind. Sonst flackerte es.
* **In einem Level mit `scroll` bleibt es ein Bild,** denn dessen Rand ist Teil des Spiels.

**Stufe 18** (2026-12-04): Ein Editor zum Malen, `editor.dh` neben `view.dh`.

* **Er malt in die Textdatei,** Zeile für Zeile, statt ein eigenes Format zu schreiben.
  Kommentare und alles außerhalb der Karte bleiben stehen.
* **`hop` selbst prüft jeden Strich:** Was es nicht liest, wird zurückgenommen. Gespeichert
  ist darum immer ein spielbarer Stand.
* **Dinge legt man nicht im Editor an,** sondern in der Datei. Er liest sie neu, sobald sie
  sich ändert.

**Stufe 19** (2026-12-04): Glatter Boden.

* **Wie gut es hält, gehört zur Kachel,** nicht zu einer eigenen Art: So geht es auf jeder
  Schräge und jedem Steg. `ice` ist nur noch eine feste Kachel mit wenig Halt.
* **Erst zieht es, dann bremst es.** Andersherum kröche die Figur auf jeder etwas glatten
  Schräge langsam hinunter, statt zu stehen.
* **Geister bremsen, wo die Figur rutscht:** Ein gespeicherter Lauf kennt nur 16 Zustände.
* **Kisten bremst eigene Reibung,** viel weniger als die Figur: Ein Schubs soll über ein
  Eisfeld reichen, sonst taugt es nicht für Rätsel.

**Stufe 20** (2026-12-04): Schwung, Rollen und Schubfelder.

* **Alles ist ein Wert der Figur** und steht von sich aus auf 0. So bleibt jedes Level, wie es
  war, und im Laternenwald steckt es in einem Gegenstand.
* **Auf die Schanze kommt es auf das Tempo an:** Wer nur läuft, geht am Ende einer Schräge
  über die Kante wie immer.
* **Wen man nicht treten kann, den überrollt man auch nicht.** Das ist dieselbe Regel (`stomp 0`),
  und man sieht es dem Gegner schon an.
* **Geister ducken sich, wo die Figur rollt,** aus demselben Grund wie beim Rutschen.

**Stufe 21** (2026-12-04): Wetter und Hintergrund in `view.dh`.

* **Das Modul kennt kein Wetter.** Es kennt nur eigene Werte eines Levels, und die Zeichenhilfe
  liest daraus, was sie braucht. So geht es auch mit Musik oder Farben.
* **Jeder Tropfen folgt aus der Uhr** statt aus einem Zustand. Darum stimmt es im geteilten Bild.
* **`HopWeather` steht für sich,** damit auch ein Programm es nutzen kann, das selbst zeichnet.

**Stufe 22** (2026-12-04): Bosse mit Phasen, Schüsse als Fächer, gerufene Gegner.

* **Eine Phase ist ein anderer Gegner der Datei.** So braucht sie keine eigene Sprache, und
  alles, was ein Gegner kann, kann auch eine Phase.
* **Im Level und im Spielstand bleibt er, was er war** (`urform`). Nur solange er lebt, hat er
  eine andere Form.
* **Eine Sekunde nach dem Wechsel zählt auch kein Tritt.** Sonst federt man auf ihm auf und ab,
  und die Phasen rauschen vorbei. Für gewöhnliche Gegner gilt weiter: Jeder Tritt zählt.
* **Gerufene Gegner gehören zum Kampf:** Sie stehen nicht im Spielstand und gehen, wenn die
  Figur neu anfängt.

**Stufe 23** (2026-12-04): Geheime Räume.

* **Verdeckt ist nur das Bild.** Fest ist, was in der Karte fest ist. So braucht die Physik
  nichts davon zu wissen, und Gegner, Wasser und Gegenstände gehen darin wie überall.
* **Rechtecke wie bei der Kamera,** keine eigene Kachelart: Sonst bräuchte jedes Ding im Raum
  ein Zeichen mehr.
* **Was ganz verdeckt ist, zeichnet die Zeichenhilfe nicht.** Sonst schaut ein hoher Gegner oben
  aus der Wand. Auch das Gras auf dem Boden darunter bleibt weg.

**Stufe 24** (2026-12-05): Loopings.

* **Ein Looping ist keine Kachel,** sondern ein Kreis über dem Boden. Kacheln können keine
  Decke sein, an der man entlangläuft, und ein Kreis aus Schrägen wäre nie rund.
* **Darin führt die Bahn,** wie das Seil den, der daran hängt: Die Figur hat nur noch ein
  Tempo entlang des Kreises, und die Schwere zieht daran. Gerechnet wird ohne Sinus, mit der
  Richtung von der Mitte zu den Füßen, damit überall dasselbe herauskommt.
* **Die Schwere im Looping folgt aus `tempo`:** Wer unten so schnell ist, kommt gerade herum.
  So stellt man ein, was man spürt, statt eine Zahl, die keiner kennt.
* **Lenken geht im Looping nicht.** Mit Laufen dagegen oder dafür klebte die Figur sonst an
  der Wand, wo Laufen und Schwere sich die Waage halten.
* **Wer nicht halb so schnell ist, läuft unten durch.** Sonst käme man ohne Anlauf nie an
  einem Looping vorbei.

**Stufe 25** (2026-12-05): Ringe verlieren.

* **`scatter` steht bei der Figur und nennt einen Gegenstand, keinen Zähler.** So weiß
  das Modul, was umherfliegt, und der Zähler ist der, den der Gegenstand gibt.
* **Der Treffer läuft durch `verletzen` wie sonst,** mit Leben, das danach zurückgelegt
  wird, wie beim Schild: Stoß, sichere Zeit und `hurt` bleiben dieselben. Ein Schild geht
  vor; die Ringe sind die letzte Schicht vor dem Leben.
* **Die Richtungen stehen in einer Tafel,** sechzehn Stück, je zwei gespiegelt, wie bei
  den Loopings ohne Sinus im Zustand. Die zweiten sechzehn fliegen halb so schnell.
* **Verlorene Gegenstände fallen nicht wie Kisten:** Sie prallen vom Boden ab (drei
  Viertel des Tempos), von Wänden und Decken, und jede Berührung des Bodens bremst sie
  waagerecht. Eine Schwelle, unter der sie liegen bleiben, braucht es nicht: Ein flacher
  Sprung rundet auf null Pixel.
* **Aufnehmen erst nach einer Sperre,** sonst sammelte die Figur sie im selben Schritt
  wieder ein, in dem sie aus ihr herausfliegen. Wer sie in der Sperre berührt, gilt nicht
  als drin; so zählt die Berührung, sobald sie vorbei ist.
* **In den Spielstand kommen sie nicht.** Geladen wären sie sonst gewöhnliche Gegenstände,
  die für immer liegen bleiben.

**Stufe 26** (2026-12-05): Treffer in Folge.

* **Das Modul zählt, das Programm bewertet.** `HOP_EVENT_VALUE` nennt bei `stomp` die
  Stelle in der Kette; Punkte, Leben ab dem achten Tritt oder ein Klang, der höher wird,
  sind Sache des Spiels. Eine feste Punktetafel im Modul passte nur zu einem Spiel.
* **Die Kette hängt an der Figur und endet beim Landen** (`Figur::landen`), also auch auf
  einer Plattform oder einer Kiste. Ein Treffer bricht sie nicht ab: Wer getroffen in der
  Luft weiter auf Gegner fällt, zählt weiter.
* **Ein Ereignis hat jetzt eine Zahl dazu** (`Ereignis::n`), statt einen eigenen Befehl
  für die Kette. Andere Ereignisse können sie später nutzen, ohne neuen Befehl.

**Stufe 27** (2026-12-05): Gegner stehen einander im Weg.

* **Nur mit `bump`.** Ohne die Zeile gehen Gegner weiter durcheinander hindurch, wie bisher;
  Level, die das brauchen (ein Schwarm, der sich überholt), bleiben, wie sie sind.
* **Ein anderer Gegner ist für `lenken` wie eine Wand,** nur auf der Seite, auf der seine
  Mitte liegt. Stecken zwei schon ineinander (beide am selben Ort gesetzt), laufen sie so
  auseinander statt festzuhängen.
* **Geschoben wird nicht.** Wer gehen will, kehrt um; wer jagt, bleibt stehen. Schieben
  hieße, dass ein Gegner den anderen über eine Kante drückt, und das wäre eine Regel mehr,
  die man im Level nicht sieht.
* **Fliegende zählen nicht,** weder als Hindernis noch selbst: Sie folgen ihrer Bahn.
  Ein rutschender Panzer trifft wie bisher, ein liegender steht im Weg.

**Stufe 28** (2026-12-05): Steigendes und fallendes Wasser.

* **Ein Spiegel, keine Kacheln.** Unter `Welt::flut.y` ist jede leere Kachel Wasser; das
  fragt `art_bei`, und alles, was dort nach Wasser fragt (Schwimmen, Atem, Kisten), merkt es
  ohne eigene Zeile. Die Kacheln selbst ändern sich nicht: So muss weder der Spielstand
  noch `HOP_TILES` Wasserkacheln nachführen, und ein Becken aus `~` bleibt, wie es ist.
* **Nur leere Kacheln.** Eine Leiter oder ein Steg unter dem Spiegel bleibt Leiter und Steg,
  wie ein `~` neben einer Leiter.
* **Ganze Zahlen:** Der Spiegel rechnet `von + (nach - von) * schritt / dauer` mit ganzen
  Zahlen und steigt auf jedem Rechner gleich.
* **Beim Neuanfang steht es wieder wie im Level,** auch was das Programm gesetzt hatte.
  Sonst stünde nach dem Ertrinken das Wasser über dem Speicherpunkt, und die Figur
  ertränke gleich wieder. Wer es anders will, setzt es nach `HOP_RESPAWN` selbst.
* **Der Editor verschiebt die Reihen mit,** wenn oben Reihen dazukommen, wie bei `room`
  und `loop`; die Zeit bleibt.

**Stufe 29** (2026-12-05): Kanonen und Röhren.

* **Beides ist ein Halt** (`Figur::halt`): Solange die Figur in einer Kanone oder Röhre
  steckt, rechnet `gehalten` statt `schritt`; sie bewegt sich nicht, berührt nichts, greift
  kein Seil und tritt nicht auf Stacheln. Ein Versetzen löst den Halt, so auch der Neuanfang.
* **Die Röhre ist ein Tor mit Zeit.** Sie braucht keinen eigenen Weg durch das Level: Wer
  einen sehen will, legt die Röhre in die Karte und die Ausgänge ans Ende. Ohne Zeit bleibt
  `leads`, wie es war.
* **`left` und `right` haben ein eigenes `tor_frei_x`.** Ein gemeinsames hieße, dass eine
  Haustür erst nach dem Loslassen der Laufrichtung aufgeht.
* **Die Kanone schießt mit `stossen`,** also mit genau dieser Geschwindigkeit und kurz
  ohne Lenken, anders als `launch`, das die Fahrt der Figur behält. Eine Kanone soll
  jedes Mal gleich treffen.
* **Auf Sprung erst nach dem Loslassen:** Sonst feuerte eine Kanone, in die man springt,
  im selben Augenblick.
* **Im Geist (`HOP_REPLAY$`) steht die Figur** in der Kanone und in der Röhre (`idle`):
  Das Format der Spur bleibt bei seinen sechzehn Zuständen.

**Stufe 30** (2026-12-05): Enterhaken.

* **Der Haken legt ein Seil.** `haken_werfen` stellt ein Seil (`rope`) mit dem Anker oben
  und der Hand am Ende ins Level, und die Figur greift es wie jedes andere. Schwingen,
  Klettern, Loslassen, Wände: alles aus `seil.rs`, nichts doppelt.
* **Der Wurf trifft sofort,** ohne fliegenden Haken: Er geht in ganzen Pixeln die Richtung
  entlang bis zur ersten festen Kachel. Plattformen greift er nicht, sie fahren davon.
* **Nur über der Hand und nur in der Luft.** Ein Seil hängt nach unten; ein Anker unter
  der Hand gäbe ein Seil, das steht. Vom Boden aus hinge sie an einem Seil, auf dem sie
  steht, und ließe gleich wieder los.
* **Das Seil ist weg, sobald niemand mehr daran hängt** (`Ding::geworfen`, in
  `seil_frei`), beim Neuanfang sofort, und in den Spielstand kommt es nicht.

**Stufe 31** (2026-12-05): Riesenräder und Wippen.

* **Eine Gondel ist eine fahrende Plattform,** deren Ziel ein Punkt auf dem Kreis ist
  (`ziel_der_platte`); fahren, schieben und mitnehmen macht `platten` wie immer. Gondeln
  drehen sich nicht, so wie die Gondeln eines echten Rads.
* **Der Kreis kommt aus Polynomen** (`rad::kreis`, Reihen bis zur 12. Potenz in einem
  Achtel, der Rest gespiegelt): nur Grundrechenarten, also auf jedem Rechner bitgleich,
  und auf ein Millionstel Pixel genau. `sin` und `cos` der Bibliothek dürfen sich je
  System im letzten Bit unterscheiden.
* **Die Stellung folgt aus der Zeit,** nicht aus der letzten Stellung: Nichts läuft weg,
  und nach dem Laden stehen die Gondeln, wo die Uhr sie hinstellt.
* **Das Rad steht im Level, nicht auf der Karte,** wie ein Looping: Mehrere Gondeln an
  einer Stelle ließen sich mit Zeichen nicht malen.
* **Eine Wippe ist schräg Spalte für Spalte** (`Ding::oben_bei`): Jede Pixelspalte hat
  ihre eigene Oberkante, bis 45 Grad höchstens ein Pixel über der Nachbarin. So gilt
  für sie dieselbe Rechnung wie für Schrägen aus Kacheln, die Figur steigt Pixel für
  Pixel hinauf, und `trifft`, `traegt` und `steg_auf` brauchen nur die höchste und die
  tiefste Oberkante unter einem Rechteck.
* **Der Winkel ist der Zustand, die Steigung folgt daraus** (`Ding::neigen`, mit dem
  Kreis der Räder): bitgleich auf jedem Rechner.
* **Kippen ist alles oder nichts:** Stieße ein Ende an eine Kachel oder eine Last an die
  Decke, bleibt das Brett in diesem Schritt, wie es ist (`wippe::kippen`). Eine Kiste
  zählt dabei nicht gegen sich selbst (`Welt::ohne`).
* **Ohne Last wird sie gerade:** Eine Wippe, die schief stehen bleibt, sähe aus wie ein
  Fehler im Level, und wer zurückkommt, fände sie anders vor.

**Stufe 32** (2026-12-05): Reittiere.

* **Ein Reittier ist ein Gegenstand mit `ride`,** keine neue Art: Karte, Editor,
  Zeichenhilfe und Spielstand kennen es schon. Getragen ist es nicht `da`, wie eine Kiste
  über dem Kopf, und `reittiere` führt es jeden Schritt unter der Figur mit.
* **Die Figur ist um das Tier größer** (`Ritt::h`, in `hoch`), wie um eine Kiste: Wände,
  Decken und Tritte gelten für beide zusammen. Gezeichnet wird sie auf ihm (`lage_von`),
  `HOP_GET` nennt ihre eigene Größe.
* **Seine Werte gelten je Spieler,** anders als `boost` von Gegenständen: Die Figur merkt
  sich, was vorher galt (`Ritt::sonst`), und stellt es beim Absitzen zurück.
* **Absitzen kann die Figur allein** (`Figur::absitzen` beim Tod und beim Versetzen); wo
  das Spiel nicht dabei ist, hinterlässt sie das Tier in `abgesessen`, und der nächste
  Schritt lässt es davonlaufen.
* **Wieder aufsteigen erst nach dem Loslassen:** Das Bit in `drin` steht noch vom
  Aufsteigen, weil ein getragenes Ding nicht berührt wird.

**Stufe 33** (2026-12-05): flachere und steilere Schrägen.

* **Neue Arten mit einer Zahl** (`Art::AufFlach(0..3)`, `Art::SteilAuf(0..1)`): Die
  Höhe je Spalte rechnet `hoehe` aus dem Teil, an dem die Kachel anfängt. Die neuen
  Namen stehen hinten in `ARTEN`, damit die Nummern der alten bleiben.
* **Steil heißt: zwei Pixel je Spalte.** Die Figur steigt beim Gehen nur ein Pixel auf
  einmal, also kommt sie nicht hinauf, ohne dass es eine eigene Regel braucht. Damit sie
  nicht stehen bleibt, hält auf einer steilen Schräge nichts (`halt_unter` liefert 0) und
  der Hang zieht fast mit voller Schwere; `grip` der Figur hält trotzdem.
* **Alles, was Schrägen kennt, nimmt sie mit:** `kacheln_fest` braucht nur, dass die
  Höhe in einer Kachel nach einer Seite steigt, und das tun alle.

**Stufe 34** (2026-12-05): die Weltkarte.

* **Ein eigener Kopf `world`** mit Zeichen und Karte wie ein Level; `Weltkarte::bauen`
  läuft, wenn die ganze Datei gelesen ist (die Level müssen bekannt sein), und verfolgt
  von jedem Knoten in jede Richtung den Weg bis zum nächsten Knoten. Ein Weg, der sich
  verzweigt oder im Leeren endet, ist ein Lesefehler mit der Zeile der Karte -- so gibt
  es zur Laufzeit nur Wege mit zwei Enden.
* **Geschafft ist eine Menge von Levelnamen** (`Spiel::geschafft`, klein), gefüllt beim
  ersten `goal` eines Levels; sie überlebt `HOP_LEVEL_START` und steht im Stand
  (`done`). Ein Stand ohne `done` (von vor dieser Stufe) lässt sie, wie sie ist.
* **Offen ist ein Weg, wenn eines seiner Enden geschafft ist;** der Anfang `@` gilt
  immer als geschafft. Mehr Regeln (Schlüssel, Sterne) baut das Spiel mit
  `HOP_LEVEL_SET_DONE` oder eigenen Abfragen.
* **Die Reise rechnet in Feldern,** nicht in Schritten der Spielwelt: Sie ist
  unabhängig vom Level und braucht keine 120 Schritte je Sekunde.
