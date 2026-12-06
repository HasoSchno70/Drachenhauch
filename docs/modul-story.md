# Dialoge und Erzählung: das Modul story

Eine Wirtin, die sich an dich erinnert, ein Händler, der nur mit genug
Gold verkauft, eine Frage, die erst nach den Gerüchten auftaucht --
Gespräche mit Antworten, Bedingungen und Gedächtnis. `story` liest sie aus
einer kleinen Textdatei und gibt sie dem Programm Ereignis für Ereignis:
eine Zeile, eine Auswahl, ein eigener Befehl, das Ende. Zeichnen tut das
Programm (Sprechblasen, Figuren, Knöpfe), sodass dieselbe Geschichte im
Textfenster, in der gui und im Spiel läuft. `story` ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die `IMPORT "story"`
lädt, nicht Teil der Laufzeit.

## Holen

```bash
dhrt paket suche dialog
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-story/drachenhauch-modul-story.zip --als story
```

Das legt die Bibliothek für alle Systeme nach `pakete/story/`. Selbst
bauen: `cargo build --release` in
[`rust/module/story`](../rust/module/story/README.md) und die Bibliothek
neben das Programm legen.

## Eine Geschichte

```text
<<declare gold = 3>>

=== start
Wirt: Willkommen im Drachenhauch! #froh
<<if visited("geruechte")>>
Wirt: Na, noch mehr Neuigkeiten gefällig?
<<endif>>
-> Ein Bier, bitte. <<if gold >= 2>>
    <<set gold = gold - 2>>
    <<play zapfen.wav>>
    Wirt: Wohl bekomm's! Du hast noch {gold} Gold.
-> Was gibt es Neues? <<once>>
    <<jump geruechte>>
-> Tschüss.
    <<stop>>
<<jump start>>

=== geruechte
Wirt: Im Wald soll ein Drache schlafen.
<<jump start>>
```

Als `taverne.story` neben dem Programm:

```basic
IMPORT "story"
DIM s AS STORY = STORY_LOAD("taverne.story")
STORY_START(s)
DO
    DIM e AS STRING = STORY_NEXT(s)
    IF e = "line" THEN
        PRINT STORY_SPEAKER$(s); ": "; STORY_TEXT$(s)
    ELSEIF e = "choices" THEN
        DIM a AS ARRAY OF STRING = STORY_CHOICES(s)
        DIM i AS INTEGER
        FOR i = 0 TO LEN(a) - 1
            PRINT i + 1; ". "; a[i]
        NEXT
        DIM nr AS INTEGER
        INPUT "> ", nr
        STORY_CHOOSE(s, nr - 1)
    ELSEIF e = "command" THEN
        PRINT "(Befehl "; STORY_COMMAND$(s); ")"
    ELSE
        EXIT DO
    END IF
LOOP
```

`STORY_NEXT` rechnet bis zum nächsten Ereignis und sagt, welches es ist:
`line` (eine Zeile -- Sprecher, Text, Marken), `choices` (eine Auswahl --
das Programm muss `STORY_CHOOSE` rufen, bevor es weitergeht), `command`
(ein eigener Befehl wie `<<play zapfen.wav>>`) oder `end`. Ein
vollständiges Programm mit gezeichneter Stube, Gesichtern aus den Marken
und Spielstand ist [`examples/taverne`](../examples/taverne/LIESMICH.md).

## Die Sprache

* **Knoten** `=== name` beginnen einen Abschnitt (Buchstaben, Ziffern,
  `_`; ohne Groß/klein). Endet ein Knoten, endet das Gespräch -- außer er
  war ein Abstecher (`<<detour>>`).
* **Zeilen** `Sprecher: Text` -- der Sprecher ist, was vor dem ersten
  `: ` steht (bis 32 Zeichen, Buchstaben, Ziffern, Leerzeichen,
  `_ - ' .`, vorn ein Buchstabe). Ohne Sprecher spricht der Erzähler
  (`STORY_SPEAKER$` = `""`). `{ausdruck}` setzt einen Wert ein:
  `Du hast {gold} Gold.`
* **Marken** `#wort` am Zeilenende reisen mit (`STORY_TAGS`,
  `STORY_HAS_TAG`): Stimmung, Bild der Figur, Stimme.
* **Antworten** `-> Text`: aufeinanderfolgende bilden eine Auswahl, was
  darunter tiefer eingerückt steht, gehört zur Antwort. Danach geht es
  hinter der Auswahl weiter. `<<if bedingung>>` am Ende bietet die Antwort
  nur an, wenn die Bedingung gilt; `<<once>>` nur, bis sie einmal gewählt
  wurde; Marken gehen auch (`STORY_CHOICE_TAGS`). Bleibt keine Antwort
  übrig, geht es gleich hinter der Auswahl weiter.
* **Bedingte Zeile:** `Wirt: Schön, dich zu sehen. <<if visits("start") > 1>>`.
* **Kommentare** `//` am Zeilenanfang. Ein `\` nimmt das nächste Zeichen
  wörtlich: `\:`, `\{`, `\#`, `\<<`.

| Befehl | Was er tut |
|---|---|
| `<<if b>>` … `<<elseif b>>` … `<<else>>` … `<<endif>>` | Verzweigung |
| `<<set x = ausdruck>>` | setzt eine Variable (legt sie an, wenn es sie nicht gibt) |
| `<<declare x = wert>>` | Anfangswert, nur vor dem ersten Knoten |
| `<<jump knoten>>`, `<<jump {ausdruck}>>` | springt zu einem Knoten |
| `<<detour knoten>>`, `<<return>>` | Abstecher: am Ende des Knotens (oder bei `return`) zurück |
| `<<stop>>` | Ende des Gesprächs |
| `<<name args …>>` | jeder andere: ein Ereignis `command` für das Programm |

**Ausdrücke** kennen Zahlen, Text in `"…"`, `true`/`false`, Variablen,
`+ - * / %` (auch `mod`), Vergleiche (`=` oder `==`, `<>` oder `!=`,
`< <= > >=`), `and or not` und drei Funktionen: `visited("k")` (war der
Knoten schon dran?), `visits("k")` (wie oft), `dice(n)` (1 bis n). Wie in
Drachenhauch liefert `/` immer eine Kommazahl, `%` rundet nach unten, und
Text wird mit `+` verbunden, nicht mit Zahlen gemischt.

**Variablen sind streng:** einmal INTEGER, bleibt INTEGER (eine ganze
Zahl darf in eine FLOAT-Variable). Eine Variable, die niemand gesetzt hat,
ist beim Lesen ein Fehler mit Datei und Zeile -- ein Tippfehler fällt so
gleich auf. Sprünge zu Knoten, die es nicht gibt, meldet schon
`STORY_LOAD`.

## Eigene Befehle

```text
-> Ich kaufe die Karte. <<if gold >= 5>>
    <<set gold = gold - 5>>
    <<give Karte>>
    <<play "kasse klingelt.wav">>
```

Das Programm bekommt je Befehl ein Ereignis `command`: `STORY_COMMAND$`
ist der Name (`give`), `STORY_COMMAND_ARGS` die Argumente (`["Karte"]`,
an Leerraum getrennt, `"…"` hält zusammen, `{ausdruck}` ist schon
eingesetzt), `STORY_TEXT$` der ganze Befehl. Was er bedeutet, entscheidet
das Programm: Ton, Gegenstand, Kamera, Licht, warten.

## Variablen, Spielstand

Das Programm liest und setzt die Variablen der Geschichte mit
`STORY_SET`/`STORY_GET` -- so kennt die Geschichte das Gold des Spielers
und das Spiel die Entscheidungen im Gespräch:

```basic
STORY_SET(s, "gold", spielerGold)
STORY_SET(s, "name", "Ida")
IF STORY_GET(s, "karte") THEN PRINT "Du hast die Karte."
```

`STORY_SAVE$` liefert den ganzen Stand als Text: Variablen, wie oft jeder
Knoten besucht wurde, gewählte `<<once>>`-Antworten, der Würfel und die
Stelle im Gespräch. `STORY_RESTORE` liest ihn zurück; eine Zeile oder
Auswahl, die gerade zu sehen war, kommt beim nächsten `STORY_NEXT` noch
einmal. Gespeichert wird, wo das Programm will (Datei, `save`-Modul,
Datenbank). Die Stelle passt nur zur selben Datei -- wurde die Geschichte
geändert, gelten Variablen und Besuche weiter, und `STORY_START` ist der
sichere Weg.

## Befehle

| Befehl | Was es tut |
|---|---|
| `STORY_LOAD(path)` | liest eine Geschichte aus einer Datei (UTF-8, bis 4 MB) |
| `STORY_NEW(source, name = "story")` | liest eine Geschichte aus einem Text; `name` steht in Fehlern statt der Datei |
| `STORY_FREE(story)` | gibt die Geschichte frei |
| `STORY_START(story, node = "start")` | beginnt bei einem Knoten; Variablen und Besuche bleiben |
| `STORY_NEXT(story)` | bis zum nächsten Ereignis: `line`, `choices`, `command` oder `end` |
| `STORY_SPEAKER$(story)` | wer die Zeile spricht, `""` = Erzähler |
| `STORY_TEXT$(story)` | der Text der Zeile (beim Befehl: der ganze Befehl) |
| `STORY_TAGS(story)` | die Marken der Zeile als `ARRAY OF STRING` |
| `STORY_HAS_TAG(story, tag)` | hat die Zeile die Marke (ohne Groß/klein, `#` darf davor)? |
| `STORY_CHOICES(story)` | die angebotenen Antworten |
| `STORY_CHOICE_COUNT(story)` | wie viele Antworten angeboten werden, 0 außerhalb einer Auswahl |
| `STORY_CHOICE_TAGS(story, index)` | die Marken der Antwort `index` (ab 0) |
| `STORY_CHOOSE(story, index)` | nimmt die Antwort `index` (ab 0) |
| `STORY_COMMAND$(story)` | der Name des eigenen Befehls, sonst `""` |
| `STORY_COMMAND_ARGS(story)` | seine Argumente |
| `STORY_SET(story, name, value)` | setzt eine Variable (BOOLEAN, INTEGER, FLOAT, STRING) |
| `STORY_GET(story, name)` | der Wert einer Variable, in ihrem Typ |
| `STORY_HAS(story, name)` | gibt es die Variable? |
| `STORY_VARIABLES(story)` | die Namen aller Variablen |
| `STORY_NODES(story)` | die Namen aller Knoten |
| `STORY_NODE$(story)` | der Knoten des aktuellen Ereignisses |
| `STORY_VISITS(story, node)` | wie oft der Knoten betreten wurde |
| `STORY_LINE(story)` | die Zeile der Quelle zum aktuellen Ereignis, 0 ohne |
| `STORY_SAVE$(story)` | der Spielstand als Text |
| `STORY_RESTORE(story, state)` | liest einen Spielstand von `STORY_SAVE$` |
| `STORY_SET_SEED(story, seed)` | Keim für `dice` -- gleicher Keim, gleiche Würfe auf jedem System |

## Grenzen

Ein `STORY_NEXT` rechnet höchstens eine Million Schritte (sonst ist eine
Schleife aus `<<jump>>` ohne Zeile der Grund), Abstecher gehen 100 tief.
Übersetzen geht mit einer Datei je Sprache (`taverne.en.story`) --
gleich gebaut, gelten Variablen und Spielstand für beide.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch, mit Datei
und Zeile der Geschichte:
`STORY_LOAD: taverne.story:12: den Knoten wald gibt es nicht`,
`STORY_NEXT: taverne.story:7: die Variable gold gibt es nicht`,
`STORY_NEXT: die Auswahl wartet -- erst STORY_CHOOSE`.
Eine freigegebene Geschichte meldet sich wie jedes Handle („das
STORY-Handle 0 wurde mit STORY_FREE freigegeben“).

Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-story.md](intern/entwurf-modul-story.md).
