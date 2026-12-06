# Verhaltensbäume: das Modul behavior

Eine Wache, die ihre Runde geht, den Dieb bemerkt, ihn verfolgt, zuschlägt
und nach einer Weile aufgibt; ein Händler, der morgens zum Markt geht und
abends heim; ein Tier, das flieht, wenn man zu nah kommt. `behavior` liest
solche Regeln als **Verhaltensbaum** aus einer kleinen Textdatei: oben das
Dringende, unten das Gewöhnliche, und jeder Zweig sagt selbst, wann er
gilt. Das Programm tickt den Baum jedes Bild und führt aus, was er
verlangt (gehen, schlagen, einen Ton spielen). `behavior` ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die
`IMPORT "behavior"` lädt, nicht Teil der Laufzeit.

## Holen

```bash
dhrt paket suche verhalten
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-behavior/drachenhauch-modul-behavior.zip --als behavior
```

Das legt die Bibliothek für alle Systeme nach `pakete/behavior/`. Selbst
bauen: `cargo build --release` in
[`rust/module/behavior`](../rust/module/behavior/README.md) und die
Bibliothek neben das Programm legen.

## Ein Baum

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

Als `wache.behavior` neben dem Programm:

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

Jeder Tick geht den Baum von der Wurzel aus durch und endet bei höchstens
einer **Aktion** (`do`). `BEHAVIOR_ACTION$` sagt, welche läuft, das
Programm führt sie ein Stück weiter aus und meldet, wenn sie fertig ist
(`BEHAVIOR_SUCCEED`, `BEHAVIOR_FAIL`). Im Tick 8 sieht die Wache den Dieb
nah genug: der vordere Zweig verdrängt die Runde und schlägt zu. Danach
sperrt `cooldown 1` das Schlagen eine Sekunde, sie verfolgt ihn, bis das
Schlagen wieder frei ist (`BEHAVIOR_ABORTED$` nennt die verdrängte
Aktion). Ab Tick 13 sieht sie ihn nicht mehr und geht weiter. Ein vollständiges
Programm mit zwei Wachen, einem Dieb und der Anzeige des Baums ist
[`examples/wache`](../examples/wache/LIESMICH.md).

## Die Sprache

Jede Zeile ist ein Knoten, was tiefer eingerückt darunter steht, sind
seine Kinder. `tree name` beginnt einen Baum mit genau einer Wurzel;
`declare name = wert` vor dem ersten Baum gibt Anfangswerte. `//` beginnt
einen Kommentar.

| Knoten | Kinder | Was er tut |
|---|---|---|
| `sequence` | 1+ | der Reihe nach; scheitert eins, scheitert alles |
| `select` | 1+ | das erste, das nicht scheitert; jeden Tick von vorn |
| `random` | 1+ | wie `select`, in zufälliger Reihenfolge, gemerkt bis zum Ende |
| `invert` | 1 | Erfolg und Scheitern vertauscht |
| `always` | 1 | Scheitern wird Erfolg |
| `repeat [n]` | 1 | das Kind n-mal (ohne n: immer wieder), je Tick höchstens einmal |
| `retry [n]` | 1 | bis zu n Versuche, solange das Kind scheitert |
| `cooldown s` | 1 | nach dem Ende des Kinds s Sekunden lang Scheitern, ohne es zu fragen |
| `timeout s` | 1 | läuft das Kind länger als s Sekunden, Abbruch und Scheitern |
| `check ausdruck` | -- | Erfolg, wenn der Ausdruck TRUE ist (in einer `sequence` ein Wächter) |
| `require ausdruck` | -- | wie `check`, aber nur beim Beginn der `sequence` gefragt |
| `do name args …` | -- | eine Aktion des Programms; läuft, bis das Programm sie beendet |
| `wait s` | -- | läuft s Sekunden, dann Erfolg |
| `set x = ausdruck` | -- | setzt eine Variable, Erfolg |
| `succeed`, `fail` | -- | sofort Erfolg bzw. Scheitern |
| `run baum` | -- | der Baum `baum` an dieser Stelle (eine eigene Kopie) |

**Ausdrücke** kennen Zahlen, Text in `"…"`, `true`/`false`, Variablen,
`+ - * / %`, Vergleiche (`=` oder `==`, `<>` oder `!=`, `< <= > >=`),
`and or not` und die Funktionen `dice(n)` (1 bis n), `abs(x)`, `min(a, b)`,
`max(a, b)`. Die Argumente von `do` werden an Leerraum getrennt, `"…"`
hält zusammen, `{ausdruck}` wird eingesetzt: `do gehe_zu {punkt} "zum Tor"`.

**Variablen sind streng:** einmal INTEGER, bleibt INTEGER (eine ganze Zahl
darf in eine FLOAT-Variable). Eine Variable, die es nicht gibt, ist beim
Tick ein Fehler mit Datei und Zeile. Namen sind ohne Groß/klein.

## Wann was gefragt wird

* **Weitermachen:** ein Knoten, der im letzten Tick lief, macht dort
  weiter (eine `sequence` beim laufenden Kind, `wait` mit seiner Zeit);
  alles andere fängt frisch an. Fertige Schritte einer `sequence` laufen
  nicht noch einmal.
* **Wächter:** eine `sequence`, die weitermacht, fragt ihre `check`s vor
  dem laufenden Kind jeden Tick neu (auch unter `invert`). Gilt einer
  nicht mehr, scheitert sie und bricht das Kind ab. `require` ist kein
  Wächter: ein Schlag, der begonnen hat, geht zu Ende, auch wenn der Dieb
  inzwischen einen Schritt weiter ist.
* **Vorrang:** `select` fragt jeden Tick von vorn. Wird ein vorderer Zweig
  wahr, verdrängt er den laufenden dahinter. `random` dagegen bleibt beim
  laufenden Kind.
* **Aktionen:** es läuft höchstens eine Aktion je Instanz. Erreicht der
  Baum eine laufende Aktion nicht mehr, ist sie abgebrochen
  (`BEHAVIOR_ABORTED$` für genau diesen Tick). Das Ergebnis von
  `BEHAVIOR_SUCCEED`/`BEHAVIOR_FAIL` nimmt der nächste Tick.
* **Zeit:** `BEHAVIOR_TICK(b, dt)` bekommt die Sekunden seit dem letzten
  Tick. Ein Knoten, der in einem Tick beginnt, hat dort 0 Sekunden hinter
  sich -- `wait 1` endet eine Sekunde nach seinem Beginn. `cooldown`
  merkt sich seine Sperre auch, wenn sein Zweig neu beginnt.

## Viele Figuren

Eine Instanz hat ihre eigenen Variablen und ihren eigenen Stand; die Bäume
teilen sich alle Kopien. Zwanzig Wachen sind ein `BEHAVIOR_LOAD` und
neunzehn `BEHAVIOR_COPY`:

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

`BEHAVIOR_RESET(b, "baum")` wechselt den Baum einer Instanz (oder fängt
ohne Namen den jetzigen neu an); die Variablen bleiben. Jede Instanz hat
ihren eigenen Keim für `random` und `dice`, `BEHAVIOR_SET_SEED` macht die
Würfe wiederholbar.

## Den Baum zeigen

`BEHAVIOR_NODES` liefert die Zeilen des Baums (mit allen `run`
eingesetzt), `BEHAVIOR_NODE_DEPTHS` ihre Tiefe und `BEHAVIOR_NODE_STATUS`
das Ergebnis jedes Knotens im letzten Tick: `running`, `success`,
`failure` oder `""` für einen Knoten, der nicht dran war. Daraus zeichnet
`examples/wache` rechts den Baum der gewählten Figur -- beim Abstimmen der
Regeln sieht man so, welcher Zweig gerade gewinnt.

## Befehle

| Befehl | Was es tut |
|---|---|
| `BEHAVIOR_LOAD(path, tree = "")` | liest Bäume aus einer Datei (UTF-8, bis 4 MB); `tree` = "" der erste |
| `BEHAVIOR_NEW(source, tree = "", name = "behavior")` | liest Bäume aus einem Text; `name` steht in Fehlern statt der Datei |
| `BEHAVIOR_COPY(behavior)` | eine weitere Instanz derselben Bäume, Variablen kopiert, Stand frisch |
| `BEHAVIOR_FREE(behavior)` | gibt die Instanz frei |
| `BEHAVIOR_TREES(behavior)` | die Namen aller Bäume |
| `BEHAVIOR_TREE$(behavior)` | der Baum, den die Instanz tickt |
| `BEHAVIOR_RESET(behavior, tree = "")` | fängt neu an, mit Namen in einem anderen Baum; Variablen bleiben |
| `BEHAVIOR_TICK(behavior, dt)` | ein Tick nach `dt` Sekunden: `running`, `success` oder `failure` |
| `BEHAVIOR_STATUS$(behavior)` | das Ergebnis des letzten Ticks, `""` vor dem ersten |
| `BEHAVIOR_ACTION$(behavior)` | die laufende Aktion, `""` ohne |
| `BEHAVIOR_ACTION_ARGS(behavior)` | ihre Argumente als `ARRAY OF STRING` |
| `BEHAVIOR_ACTION_STARTED(behavior)` | hat die Aktion in diesem Tick begonnen? |
| `BEHAVIOR_ACTION_TIME(behavior)` | wie viele Sekunden sie läuft |
| `BEHAVIOR_ABORTED$(behavior)` | die Aktion, die dieser Tick abgebrochen hat, sonst `""` |
| `BEHAVIOR_SUCCEED(behavior)` | das Programm beendet die Aktion mit Erfolg |
| `BEHAVIOR_FAIL(behavior)` | das Programm beendet die Aktion mit Scheitern |
| `BEHAVIOR_SET(behavior, name, value)` | setzt eine Variable (BOOLEAN, INTEGER, FLOAT, STRING) |
| `BEHAVIOR_GET(behavior, name)` | der Wert einer Variable, in ihrem Typ |
| `BEHAVIOR_HAS(behavior, name)` | gibt es die Variable? |
| `BEHAVIOR_VARIABLES(behavior)` | die Namen aller Variablen |
| `BEHAVIOR_NODES(behavior)` | die Zeilen des Baums, `run` eingesetzt |
| `BEHAVIOR_NODE_DEPTHS(behavior)` | die Tiefe jedes Knotens als `ARRAY OF INTEGER` |
| `BEHAVIOR_NODE_STATUS(behavior)` | das Ergebnis jedes Knotens im letzten Tick |
| `BEHAVIOR_LINE(behavior)` | die Zeile der Quelle zur laufenden Aktion, 0 ohne |
| `BEHAVIOR_SET_SEED(behavior, seed)` | Keim für `random` und `dice` -- gleicher Keim, gleiche Würfe auf jedem System |

## Grenzen

Ein Baum hat mit allen `run` höchstens 100 000 Knoten; ein Baum, der sich
über `run` selbst enthält, ist ein Fehler beim Laden. Ein Tick besucht
jeden Knoten höchstens einmal -- `repeat` ohne Zahl wiederholt je Tick
einmal, nie endlos. Es gibt kein `parallel`: was gleichzeitig geschieht
(gehen und dabei schauen), rechnet das Programm ohnehin jedes Bild.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch, mit Datei
und Zeile des Baums:
`BEHAVIOR_LOAD: hof.behavior:12: den Baum patrouile gibt es nicht`,
`BEHAVIOR_TICK: hof.behavior:7: die Variable gold gibt es nicht`,
`BEHAVIOR_SUCCEED: es laeuft keine Aktion`.
Eine freigegebene Instanz meldet sich wie jedes Handle („das
BEHAVIOR-Handle 0 wurde mit BEHAVIOR_FREE freigegeben“).

Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-behavior.md](intern/entwurf-modul-behavior.md).
