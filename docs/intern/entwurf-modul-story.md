# Entwurf: das Modul story (Dialoge und Erzählung)

Stand 2026-12-02. Ein eigenes Modul (`rust/module/story`, wie grid, mapgen
und wfc), kein Teil der Laufzeit.

## Wozu

Jedes Adventure, jedes Rollenspiel und jedes Lernprogramm mit Figuren
baut Gespräche bisher von Hand: Felder mit Texten, `SELECT CASE` über
Zustände, Merker für „schon gesagt“. Das Modul nimmt eine kleine
Textdatei mit Knoten, Zeilen, Antworten, Bedingungen und Variablen und
liefert dem Programm Ereignis für Ereignis, was gerade dran ist. Zeichnen
tut das Programm: Sprechblasen, Bilder der Figuren, Knöpfe für die
Antworten.

## Name

`story` (`STORY_*`, Typ `STORY`). „dialog“ hätte näher am Wort gelegen,
aber `GUI_DIALOG`, `FILE_OPEN_DIALOG` und Co. meinen Dialogfenster; eine
Erzählung trifft auch Text ohne Gespräch (Tagebuch, Quest-Text, Erzähler).

## Die Sprache

Angelehnt an Yarn Spinner und ink, aber kleiner und ohne `$` an Variablen
(in Drachenhauch heißt `$` Text):

```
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

* **Knoten** `=== name`: ein Abschnitt; am Ende eines Knotens ist das
  Gespräch zu Ende (oder kehrt aus einem `<<detour>>` zurück).
* **Zeilen** `Sprecher: Text` -- der Sprecher ist, was vor dem ersten
  `: ` steht (Buchstaben, Ziffern, Leerzeichen, `_ - ' .`, bis 32
  Zeichen); ohne ihn spricht der Erzähler. `{ausdruck}` setzt einen Wert
  ein. `\` nimmt das nächste Zeichen wörtlich (`\:`, `\{`, `\#`, `\<`).
* **Marken** `#wort` am Zeilenende (Stimmung, Bild, Stimme) bekommt das
  Programm mit (`STORY_TAGS`, `STORY_HAS_TAG`).
* **Antworten** `-> Text` -- aufeinanderfolgende bilden eine Auswahl, was
  darunter tiefer eingerückt ist, gehört zur Antwort; danach geht es nach
  der Auswahl weiter. `<<if bedingung>>` dahinter bietet sie nur an, wenn
  die Bedingung gilt, `<<once>>` nur, bis sie einmal gewählt wurde. Bleibt
  keine Antwort übrig, geht es nach der Auswahl weiter.
* **Befehle** `<<if>> <<elseif>> <<else>> <<endif>>`, `<<set x = …>>`,
  `<<declare x = …>>` (Anfangswert beim Laden, nur vor dem ersten
  Knoten), `<<jump knoten>>` (auch `<<jump {ausdruck}>>`),
  `<<detour knoten>>` und `<<return>>` (Abstecher mit Rückkehr),
  `<<stop>>`. Jeder andere `<<name args>>` geht als Ereignis `command` an
  das Programm (Ton, Gegenstand geben, Kamera, warten).
* **Ausdrücke** mit Zahlen, Text in `"…"`, `true`/`false`, Variablen,
  `+ - * / %`, Vergleichen (`=` und `==` gleich, `<>` und `!=` ungleich),
  `and or not` und den Funktionen `visited("k")`, `visits("k")`,
  `dice(n)` (1..n). `/` liefert wie in Drachenhauch immer eine
  Kommazahl. Namen ohne Groß/klein.
* **Kommentare** `//` am Zeilenanfang.

Variablen sind streng: einmal INTEGER, bleibt INTEGER (eine ganze Zahl in
einer FLOAT-Variable ist erlaubt); eine Variable lesen, die niemand gesetzt
hat, ist ein Fehler mit Datei und Zeile. Sprünge zu Knoten, die es nicht
gibt, meldet schon das Laden.

## Ablauf im Programm

```basic
IMPORT "story"
DIM s AS STORY = STORY_LOAD("taverne.story")
STORY_START(s, "start")
DO
    SELECT CASE STORY_NEXT(s)
    CASE "line"
        PRINT STORY_SPEAKER$(s); ": "; STORY_TEXT$(s)
    CASE "choices"
        DIM a AS ARRAY OF STRING = STORY_CHOICES(s)
        ...
        STORY_CHOOSE(s, wahl)
    CASE "command"
        IF STORY_COMMAND$(s) = "play" THEN ...
    CASE "end"
        EXIT DO
    END SELECT
LOOP
```

Gezogen, nicht geschoben: `STORY_NEXT` rechnet bis zum nächsten Ereignis
und liefert seine Art als Text. Kein Rückruf -- ein Rückruf aus einem
Modul geht nur während des eigenen Befehls und könnte nichts zeichnen.

## Befehle

| Befehl | |
|---|---|
| `STORY_LOAD(path) AS STORY` / `STORY_NEW(source, name = "story") AS STORY` | aus Datei bzw. Text; Fehler mit `name:zeile` |
| `STORY_FREE` | |
| `STORY_START(story, node = "start")` | beginnt bei einem Knoten (Variablen bleiben) |
| `STORY_NEXT(story) AS STRING` | `line`, `choices`, `command`, `end` |
| `STORY_SPEAKER$`, `STORY_TEXT$`, `STORY_TAGS`, `STORY_HAS_TAG` | die Zeile (TEXT$ beim Befehl: der ganze Befehl) |
| `STORY_CHOICES`, `STORY_CHOICE_COUNT`, `STORY_CHOICE_TAGS`, `STORY_CHOOSE` | die Auswahl, Nummern ab 0 |
| `STORY_COMMAND$`, `STORY_COMMAND_ARGS` | ein eigener Befehl, Argumente getrennt wie in der Kommandozeile |
| `STORY_SET`, `STORY_GET`, `STORY_HAS`, `STORY_VARIABLES` | Variablen |
| `STORY_NODES`, `STORY_NODE$`, `STORY_VISITS`, `STORY_LINE` | Knoten, Besuche, Quellzeile des Ereignisses |
| `STORY_SAVE$`, `STORY_RESTORE` | Spielstand als Text: Variablen, Besuche, gewählte `once`, Stelle |
| `STORY_SET_SEED` | Keim für `dice` |

## Entscheidungen

* **Kein eigenes Speichern in Dateien:** `STORY_SAVE$` liefert Text, das
  Programm legt ihn ab, wo es will (`save`-Modul, Datei, Datenbank).
* **Die Stelle im Spielstand** ist Knoten + Abstand im Knoten. Sie passt
  nur zur selben Datei; ändert sich die Datei, gelten Variablen und
  Besuche weiter, die Stelle vielleicht nicht -- `STORY_START` nach dem
  Laden ist dann der sichere Weg.
* **Übersetzen:** Stufe 1 nicht. Eine Datei je Sprache geht (`taverne.en.story`),
  Variablen und Spielstand bleiben gleich, solange Knoten und Antworten
  gleich gebaut sind.
* **Grenzen:** Datei bis 4 MB, 100 Abstecher tief, eine Million Schritte
  je `STORY_NEXT` (sonst eine Schleife aus `<<jump>>` ohne Zeile).
