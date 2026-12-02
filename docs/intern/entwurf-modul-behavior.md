# Entwurf: das Modul behavior (Verhaltensbäume)

Stand 2026-12-02. Ein eigenes Modul (`rust/module/behavior`, wie grid,
mapgen, wfc und story), kein Teil der Laufzeit.

## Wozu

Wachen, die patrouillieren, einen Dieb bemerken, verfolgen, zuschlagen und
nach einer Weile aufgeben; ein Händler, der zum Markt geht und abends heim;
ein Tier, das flieht, wenn man zu nah kommt. Bisher baut man so etwas mit
einem `SELECT CASE` über einen Zustand und vielen Merkern, und jede neue
Regel verändert alle Übergänge. Ein **Verhaltensbaum** ordnet die Regeln
nach Vorrang: oben das Dringende, unten das Gewöhnliche, und jeder Zweig
sagt selbst, wann er gilt. Das Modul liest die Bäume aus einer kleinen
Textdatei und rechnet sie Tick für Tick; was eine Aktion wirklich tut
(laufen, schlagen, Ton), entscheidet das Programm.

## Name

`behavior` (`BEHAVIOR_*`, Typ `BEHAVIOR`). Das übliche Kürzel `BT_` hat das
Modul `bt` (Bluetooth), `AI_` wäre zu weit gefasst. Dateien heißen
`*.behavior`.

## Die Sprache

```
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

Jede Zeile ist ein Knoten, was tiefer eingerückt darunter steht, sind
seine Kinder. `tree name` beginnt einen Baum mit genau einer Wurzel;
`declare name = wert` vor dem ersten Baum gibt Anfangswerte.

| Knoten | Kinder | Ergebnis |
|---|---|---|
| `sequence` | 1+ | der Reihe nach; scheitert eins, scheitert alles |
| `select` | 1+ | das erste, das nicht scheitert; jeden Tick von vorn (Vorrang) |
| `random` | 1+ | wie `select`, aber in zufälliger Reihenfolge, gemerkt bis zum Ende |
| `invert` | 1 | Erfolg und Scheitern vertauscht |
| `always` | 1 | Scheitern wird Erfolg |
| `repeat [n]` | 1 | das Kind n-mal (ohne n: immer wieder), je Tick einmal |
| `retry [n]` | 1 | bis zu n Versuche, solange das Kind scheitert |
| `cooldown s` | 1 | nach dem Ende s Sekunden lang Scheitern, ohne das Kind zu fragen |
| `timeout s` | 1 | läuft das Kind länger als s Sekunden, Abbruch und Scheitern |
| `check ausdruck` | -- | Erfolg, wenn der Ausdruck TRUE ist |
| `require ausdruck` | -- | wie `check`, aber kein Wächter (nur beim Beginn der `sequence` gefragt) |
| `do name args …` | -- | eine Aktion des Programms (läuft, bis es sie beendet) |
| `wait s` | -- | läuft s Sekunden, dann Erfolg |
| `set x = ausdruck` | -- | setzt eine Variable, Erfolg |
| `succeed`, `fail` | -- | sofort Erfolg bzw. Scheitern |
| `run baum` | -- | der Baum `baum` an dieser Stelle (eigene Kopie) |

Ausdrücke wie in `story` (Zahlen, Text, `true`/`false`, Variablen,
`+ - * / %`, Vergleiche, `and or not`), Funktionen `dice(n)`, `abs(x)`,
`min(a, b)`, `max(a, b)`. Variablen sind streng typisiert, Namen ohne
Groß/klein, `//` beginnt einen Kommentar. Argumente von `do` werden wie bei
`story` getrennt (`"…"` hält zusammen, `{ausdruck}` wird eingesetzt).

## Ablauf

Jeder Tick geht von der Wurzel aus. Ein Knoten liefert Erfolg, Scheitern
oder **läuft**; ein Knoten, der im letzten Tick lief, macht dort weiter
(eine `sequence` beim laufenden Kind, `wait` mit seiner Zeit), alle
anderen fangen frisch an.

* **Wächter:** eine `sequence`, die weitermacht, fragt ihre `check`s vor
  dem laufenden Kind jeden Tick neu. Gilt einer nicht mehr, scheitert sie
  -- `check sieht` vor `do verfolgen` bricht das Verfolgen ab, sobald die
  Wache den Dieb aus den Augen verliert. Fertige Aktionen laufen nicht
  noch einmal. Wer eine Bedingung nur zum Beginn will (ein Schlag, der
  begonnen hat, geht zu Ende), schreibt `require` statt `check` --
  nachgetragen, als das Beispiel `examples/wache` an der Grenze
  zwischen Schlagen und Verfolgen flackerte.
* **Vorrang:** `select` fragt jeden Tick von vorn. Wird ein vorderer Zweig
  wahr, verdrängt er den laufenden dahinter.
* **Aktionen:** es läuft höchstens eine Aktion je Instanz. `BEHAVIOR_TICK`
  sagt, welche (`BEHAVIOR_ACTION$`), ob sie in diesem Tick begonnen hat
  (`BEHAVIOR_ACTION_STARTED`) und wie lange sie läuft
  (`BEHAVIOR_ACTION_TIME`). Das Programm führt sie aus und meldet
  `BEHAVIOR_SUCCEED` oder `BEHAVIOR_FAIL`; der nächste Tick nimmt das
  Ergebnis. Erreicht der Baum eine laufende Aktion nicht mehr, ist sie
  abgebrochen (`BEHAVIOR_ABORTED$`).
* **Zeit:** `BEHAVIOR_TICK(b, dt)` bekommt die Sekunden seit dem letzten
  Tick. Ein Knoten, der in einem Tick beginnt, hat dort 0 Sekunden hinter
  sich -- `wait 1` endet eine Sekunde nach seinem Beginn.

```basic
IMPORT "behavior"
DIM w AS BEHAVIOR = BEHAVIOR_LOAD("wache.behavior")
DO
    BEHAVIOR_SET(w, "sieht", KannSehen(wache, dieb))
    BEHAVIOR_TICK(w, DELTA())
    SELECT CASE BEHAVIOR_ACTION$(w)
    CASE "verfolgen"
        GeheRichtung(wache, dieb.x, dieb.y)
    CASE "schlagen"
        IF BEHAVIOR_ACTION_TIME(w) > 0.4 THEN BEHAVIOR_SUCCEED(w)
    END SELECT
    ...
LOOP
```

Gezogen statt Rückruf, wie bei `story`: das Programm bleibt Herr seiner
Schleife, und ein Rückruf aus einem Modul könnte nichts zeichnen.

## Befehle

| Befehl | |
|---|---|
| `BEHAVIOR_LOAD(path, tree = "")`, `BEHAVIOR_NEW(source, tree = "", name = "behavior")` | eine Instanz mit eigenen Variablen; `tree` = "" der erste Baum |
| `BEHAVIOR_COPY(behavior)`, `BEHAVIOR_FREE` | eine weitere Instanz derselben Bäume (Variablen kopiert, frisch) |
| `BEHAVIOR_TREES`, `BEHAVIOR_TREE$`, `BEHAVIOR_RESET(behavior, tree = "")` | Bäume, Wechsel, Neubeginn |
| `BEHAVIOR_TICK(behavior, dt) AS STRING`, `BEHAVIOR_STATUS$` | ein Tick: `running`, `success`, `failure` |
| `BEHAVIOR_ACTION$`, `BEHAVIOR_ACTION_ARGS`, `BEHAVIOR_ACTION_STARTED`, `BEHAVIOR_ACTION_TIME`, `BEHAVIOR_ABORTED$` | die laufende Aktion |
| `BEHAVIOR_SUCCEED`, `BEHAVIOR_FAIL` | das Programm beendet die Aktion |
| `BEHAVIOR_SET`, `BEHAVIOR_GET`, `BEHAVIOR_HAS`, `BEHAVIOR_VARIABLES` | Variablen der Instanz |
| `BEHAVIOR_NODES`, `BEHAVIOR_NODE_DEPTHS`, `BEHAVIOR_NODE_STATUS`, `BEHAVIOR_LINE` | zum Anzeigen und Fehlersuchen: der Baum mit dem Ergebnis jedes Knotens im letzten Tick |
| `BEHAVIOR_SET_SEED` | Keim für `random` und `dice` |

## Entscheidungen

* **Eine Instanz je Figur** (Bäume geteilt, Variablen und Zustand
  eigen). `BEHAVIOR_COPY` statt einer zweiten Handle-Art: zwanzig Wachen
  sind eine geladene und neunzehn Kopien.
* **Kein `parallel`** in Stufe 1: es liefe dann mehr als eine Aktion, und
  das Programm müsste eine Liste abarbeiten. Was gleichzeitig geschieht
  (gehen und dabei schauen), rechnet das Programm ohnehin jedes Bild.
* **`run` kopiert** den Baum an die Stelle: jede Verwendung hat ihren
  eigenen Zustand. Ein Baum, der sich über `run` selbst enthält, ist ein
  Fehler beim Laden.
* **Keim:** jede neue Instanz bekommt einen eigenen (gezählt, auf jedem
  System gleich), `BEHAVIOR_SET_SEED` macht Würfe wiederholbar.
* **Grenzen:** Datei bis 4 MB, ein Baum mit allen `run` bis 100 000
  Knoten. Ein Tick besucht jeden Knoten höchstens einmal, es gibt also
  keine endlosen Schleifen in einem Tick.
