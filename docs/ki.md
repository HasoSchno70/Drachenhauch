# Drachenhauch für KI-Assistenten

Diese Seite ist für KI-Assistenten geschrieben, die Code schreiben -- und für
alle, die einem solchen Assistenten eine Drachenhauch-Aufgabe geben.
Sprachmodelle haben viel BASIC gesehen, aber kaum Drachenhauch: Sie raten
QBasic-Formen, zählen `MID$` ab 1 und erfinden Befehlsnamen. Diese Seite vor
dem Schreiben lesen, und Befehle nachschlagen statt raten.

Derselbe Text liegt jeder Laufzeit bei, in der Fassung, die zu ihr gehört:

```bash
dhrt ki
dhrt ki befehle image_load
dhrt ki voll -o drachenhauch-ki.md
```

Die erste Zeile gibt diesen Leitfaden aus, die zweite schlägt Befehle nach
(nach Name, Namensteil oder Modul), die dritte schreibt den Leitfaden samt
jedem Befehl mit Signatur in eine Datei.

Die englischen Namen gehen auch: `dhrt ai`, `dhrt ai commands`, `dhrt ai full`.

Auf der Website ist [llms-small.txt](https://hasoschno70.github.io/Drachenhauch/llms-small.txt)
der Leitfaden samt allen Befehlen (rund 35 000 Tokens), und
[llms.txt](https://hasoschno70.github.io/Drachenhauch/llms.txt) verweist auf
das ganze Handbuch.

## Dem Assistenten mitgeben

* **Anweisungen im Projekt:** `dhrt ki -o AGENTS.md` schreibt den Leitfaden
  in den Projektordner (oder als `CLAUDE.md`, `.github/copilot-instructions.md`,
  `.cursor/rules/drachenhauch.md` -- was das Werkzeug eben liest). `-o`
  statt `>` nehmen: PowerShell schriebe UTF-16.
* **Nachschlagen statt raten:** Ein Assistent, der Befehle ausführen darf,
  ruft `dhrt ki befehle <wort>` -- jeder Befehl, dessen Name das Wort
  enthält, oder alle Befehle eines Moduls (`dhrt ki befehle gui`), mit
  Signatur und Kurzbeschreibung.
* **Prüfen:** `dhrt --check datei.dh` übersetzt, ohne auszuführen, und meldet
  jedes Problem als JSON (Zeile, Spalte, Schwere, Meldung). Ein unbekannter
  Name kommt mit dem ähnlichsten echten.
* **Als MCP-Server:** `dhrt mcp` gibt einem Assistenten all das als
  Werkzeuge -- `guide`, `commands`, `check` und `run` (führt ein Programm
  aus und zeigt sein Fenster als Bild). Einrichten: [Werkzeuge](werkzeuge.md#dhrt-mcp--server-für-ki-assistenten);
  die VS-Code-Erweiterung meldet ihn selbst an.

## Die Sprache auf einer Seite

```basic
' Ein Kommentar beginnt mit ' (oder REM). Namen ohne Gross/klein.
IMPORT "json"                       ' Module in Anfuehrungszeichen, vor der Nutzung

CONST SPEED = 220.0                 ' Konstante
DIM count AS INTEGER = 0            ' jede Variable: DIM mit Typ
DIM name$ AS STRING : name$ = "Anna"   ' : trennt Anweisungen
DIM ratio AS FLOAT, done AS BOOLEAN    ' INTEGER und FLOAT haben 64 Bit

DIM nums AS ARRAY OF INTEGER = [5, 3, 9]   ' Feld-Literal, Index ab 0
ARRAY_PUSH(nums, 1)                        ' Felder wachsen
DIM grid[3, 4] AS INTEGER                  ' feste Groesse: 0..2 und 0..3
DIM ages AS MAP OF INTEGER                 ' STRING -> INTEGER, anfangs leer
ages["Anna"] = 31

DIM n AS INTEGER
FOR EACH n IN nums
    count += n
NEXT
FOR n = 10 TO 0 STEP -2
    IF n = 4 THEN CONTINUE
NEXT

FUNCTION Twice(x AS INTEGER) AS INTEGER     ' liefert einen Wert
    RETURN x * 2
END FUNCTION

SUB Greet(who AS STRING, loud AS BOOLEAN = FALSE)   ' liefert nichts
    IF loud THEN
        PRINT UPPER$(who)
    ELSEIF who = "" THEN
        PRINT "nobody"
    ELSE
        PRINT f"Hello, {who}! {Twice(21)}"   ' f-String
    END IF
END SUB

CLASS Animal
    DIM name AS STRING
    SUB Init(n AS STRING)           ' Konstruktor, von NEW gerufen
        name = n                    ' Felder ohne Self.
    END SUB
    FUNCTION Sound() AS STRING
        RETURN "..."
    END FUNCTION
END CLASS

CLASS Dog EXTENDS Animal
    FUNCTION Sound() AS STRING
        RETURN name + ": woof"
    END FUNCTION
END CLASS

DIM pet AS Animal : pet = NEW Dog("Rex")    ' DIM allein laesst sie NIL
PRINT pet.Sound()

INTERFACE Named                     ' ein Vertrag: nur Koepfe, ohne END SUB
    FUNCTION Label() AS STRING
END INTERFACE
CLASS Cat EXTENDS Animal IMPLEMENTS Named   ' erst EXTENDS, dann IMPLEMENTS
    FUNCTION Label() AS STRING
        RETURN "cat " + name
    END FUNCTION
END CLASS
DIM tag AS Named : tag = NEW Cat("Mia")    ' nimmt jede Klasse, die Named zusagt
PRINT tag.Label(); " "; tag IS Named

SELECT CASE count
    CASE 0
        PRINT "zero"
    CASE 1 TO 9, 20
        PRINT "small"
    CASE IS > 100
        PRINT "big"
    CASE ELSE
        PRINT count
END SELECT

TRY
    DIM j AS JSON_HANDLE : j = JSON_PARSE(!"{\"a\": 1}")   ' Escapes nur in !"..."
    PRINT JSON_GET_INT(j, "a")
CATCH e
    PRINT "error: " + e
END TRY

DIM double AS FUNCREF : double = FUNCTION(x) x * 2      ' Lambda, eine Zeile
PRINT JOIN$(ARRAY_MAP(nums, double), ", ")    ' 10, 6, 18, 2
Greet(name$)
```

## Regeln, die anders sind als anderswo

Die Gewohnheiten aus QBasic, VB, Python oder C führen an diesen Stellen in
die Irre:

| So | Nicht so | Warum |
|---|---|---|
| `DIM x AS INTEGER` | `x = 5` ohne DIM, `x%` | jede Variable braucht DIM und einen Typ; keine Typzeichen |
| `SLEEP(100)`, `TEXT(10, 8, "Hi")`, `x = RND()` | `SLEEP 100`, `TEXT 10, 8, "Hi"`, `x = RND` | Werte eines Befehls immer in Klammern; ein Befehl ohne Werte darf allein stehen (`CLS`) |
| `MID$(s, 0, 1)` ist das erste Zeichen | `MID$(s, 1, 1)` | `MID$`, `INSTR`, `INSTRREV` zählen ab **0**; nicht gefunden ist **-1** |
| `DIM a[3] AS INTEGER` -> `a[0]` bis `a[2]` | `DIM a(3)` | eckige Klammern, Index ab 0; `DIM a[1 TO 3]` für eine eigene Untergrenze |
| `7 / 2` ist `3.5`, `7 \ 2` ist `3` | | `/` liefert immer FLOAT; `\` und `MOD` runden **ab** (`-7 \ 2` ist `-4`) |
| `a BAND b`, `a BOR b`, `a BXOR b` | `a AND b` für Bits | `AND`/`OR`/`NOT` sind logisch |
| `!"Zeile\n"`, `!"sag \"hi\""` | `"Zeile\n"` | eine normale Zeichenkette lässt `\` stehen (Pfade, Regex); Escapes nur nach `!` |
| `IF a = b`, `IF a <> b` | `==`, `!=` | `=` vergleicht, `<>` ist „ungleich“ |
| `VAL(s) = 5`, `IF ok THEN` | `s = 5` mit STRING `s`, `ok = 1` | verschiedene Arten sind nie gleich (`"5" = 5` ist FALSE) |
| `b = a[:]` | `b = a` zum Kopieren | Felder, MAPs und Objekte sind Verweise; `=` fragt bei ihnen nach demselben Behälter |
| `p = NEW Player(1, 2)` | `DIM p AS Player` allein | eine Klassenvariable ist NIL bis zum `NEW`; der Konstruktor heißt `SUB Init` |
| `Self.x`, `SUPER.Init(...)`, `EXTENDS` | `Me`, `this`, `INHERITS` | |
| `RETURN wert` | `f = wert` in `FUNCTION f` | eine SUB liefert nichts |
| `ELSEIF`, `END IF`, `WEND` oder `END WHILE` | `ELSE IF`, `ENDIF` | |
| Schleifen und SUBs | `GOTO`, `GOSUB`, Zeilennummern | gibt es nicht |
| `TRY ... CATCH e ... END TRY`, `THROW "text"` | `ON ERROR GOTO` | die Meldung `e` ist immer ein STRING |
| `IMPORT "json"` | `IMPORT json` | Anführungszeichen; eigene Dateien mit Endung: `IMPORT "helfer.dh"` |
| `a + b` für Texte | `a & b` | `+` mit einem Text macht Zahlen zu Text |

Was man außerdem wissen muss:

* **Namen ohne Groß/klein.** Eine lokale `n` verdeckt eine `CONST N`; eine
  Methode `zeigen` ersetzt `Zeigen` der Elternklasse. Nicht zwei Dingen
  denselben Namen in anderer Schreibweise geben.
* **Ein `DIM` in einer Schleife fängt jede Runde frisch an.**
* **Eine lange Zeile** geht nach ` _` am Ende auf der nächsten weiter.
* **Ein Lambda** (`FUNCTION(x) x * 2`, `SUB() count += 1`) passt auf eine
  Zeile und kopiert lokale Variablen beim Anlegen; globale sieht es lebendig.
* **Befehle eines Moduls** (alles außer `core`, siehe `dhrt ki befehle
  <modul>`) wollen `IMPORT "<modul>"` oben in der Datei -- ohne gibt es eine
  Warnung, und ein Typ des Moduls (`JSON_HANDLE`, `GUI_WINDOW` …) ist ein
  Fehler.
* **Aktuelle Namen.** Viele Befehle haben einen älteren Zweitnamen
  (`LOADIMAGE`, `KEYPRESSED`, `OPENFILE`). Beide gehen; den aktuellen
  schreiben (`IMAGE_LOAD`, `KEY_DOWN`, `FILE_OPEN`). `dhrt ki befehle` nennt
  nur aktuelle Namen.
* **Farben** sind Zahlen: `RGB(255, 0, 0)`, `RGBA(255, 0, 0, 128)`
  (Alpha 255 ist deckend), Konstanten wie `BLACK`, `YELLOW`.

## Drei Arten von Programm

**Konsole:**

```basic
DIM name$ AS STRING
INPUT "Your name"; name$
PRINT "Hello, " + name$ + "!"
```

**Spiel** -- erst das Fenster, dann die Schleife; `FLIP()` zeigt das Bild:

```basic
SCREEN(480, 320, "Stars")
DIM x AS FLOAT = 240.0
DIM hero AS INTEGER : hero = IMAGE_FROM_SVG("<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24'><circle cx='12' cy='12' r='11' fill='orange'/></svg>")

WHILE NOT QUIT_REQUESTED()
    DIM dt AS FLOAT : dt = DELTA()          ' Sekunden seit dem letzten Bild
    IF KEY_DOWN(KEY_LEFT) THEN x -= 200 * dt
    IF KEY_DOWN(KEY_RIGHT) THEN x += 200 * dt
    IF KEY_HIT(KEY_SPACE) THEN PRINT "jump"
    CLS(RGB(16, 22, 36))
    DRAW_IMAGE(hero, INT(x), 150)
    TEXT(10, 8, "x = " + STR$(INT(x)))
    FLIP()
WEND
```

Bilder und Töne werden erst geladen und dann über ihr Handle benutzt:
`IMAGE_LOAD("held.png")`, `SOUND_LOAD("sprung.wav")` + `SOUND_PLAY(s)`.
`KEY_DOWN` heißt „gehalten“, `KEY_HIT` „gerade gedrückt“; `MOUSE_X()`,
`MOUSE_Y()`, `MOUSE_DOWN(0)` (0 links, 1 rechts, 2 Mitte).

**Fenster mit Bedienelementen** (Modul `gui`):

```basic
IMPORT "gui"
SCREEN(420, 300, "Form", 1)

DIM w AS GUI_WINDOW : w = GUI_WINDOW("Hello", 10, 10, 400, 280)
GUI_LABEL(w, "Name:", 20, 20)
DIM nameBox AS GUI_WIDGET : nameBox = GUI_TEXTINPUT(w, 20, 46, 240, 30, "Name")
DIM ok AS GUI_WIDGET : ok = GUI_BUTTON(w, "OK", 270, 46, 110, 30)
DIM list AS GUI_WIDGET : list = GUI_LISTBOX(w, 20, 90, 360, 160, [])

WHILE NOT QUIT_REQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(ok) OR GUI_ENTERED(nameBox) THEN
        GUI_LISTBOX_ADD(list, "Hello, " + GUI_GET_TEXT$(nameBox) + "!")
    END IF
    CLS(RGB(30, 34, 44))
    GUI_DRAW()
    FLIP()
WEND
```

Ereignisse wie `GUI_CLICKED` gelten genau ein Bild. Größere Anwendungen
entstehen im Drachenhauch Studio (Fenster in `.dhform`-Dateien, Ereigniscode
in `.dh`), siehe [studio.md](studio.md).

## Module

| Bereich | `IMPORT` |
|---|---|
| Daten | `json`, `xml`, `ini`, `xlsx`, `db` (SQLite, PostgreSQL, MySQL), `save`, `zeit` (Datum und Uhrzeit), `geld`, `regex`, `pdf` |
| Spiele | `sprite`, `animfsm`, `particles`, `tiled`, `tile_collide`, `controller`, `camera`, `scene`, `astar`, `ecs`, `timer`, `tween`, `curves`, `input` |
| Grafik | Kernbefehle ohne Import; `g3d` + `m3d` (3D), `imgfx`, `chart`, `video` |
| Physik | `physics`, `physics2d`, `physics3d` |
| Ton | `audio`, `midi` |
| Fenster und Formulare | `gui` (Fenster, Bedienelemente, Tabellen, Dialoge), `ui` (Immediate-Mode) |
| Netz | `net`, `html` (HTTP), `httpd`, `websocket`, `mqtt`, `smtp`, `osc`, `mdns`, `cloud` |
| Geräte | `serial`, `firmata`, `modbus`, `usb`, `bt`, `wifi`, `gpio`, `webcam`, `hotplug` |

Dateien, Text, Mathe, CSV, ZIP, Prozesse und die Zwischenablage sind
Kernbefehle und brauchen keinen Import.

## Prüfen, was man geschrieben hat

1. `dhrt --check datei.dh` -- Übersetzungsfehler und Warnungen als JSON; eine
   leere Liste `[]` heißt sauber.
2. `dhrt run datei.dh` -- ausführen. Ein Fensterprogramm endet mit
   `dhrt run --bilder 120 datei.dh` nach N Bildern von selbst; die
   Umgebungsvariable `DHRT_SCREENSHOT=bild.png` sichert das letzte Bild.
3. Laufzeitfehler nennen `datei:zeile` und die Ursache, etwa
   `spiel.dh:12: Laufzeitfehler: ...` -- die Laufzeit spricht die Sprache
   des Systems.

## Weiterlesen

* [Sprachreferenz](sprache.md) -- jedes Konstrukt im Einzelnen
* [Umstieg](umstieg.md) -- Formen anderer BASICs und wie sie hier heißen
* [Befehlsnamen](builtins-namen.md) -- Namensregeln, alte und neue Namen
* [Schnellstart](schnellstart.md) -- in fünf Minuten zum ersten Programm
* die Modulseiten `module-*.md` -- jeder Befehl eines Moduls mit Beispiel
