# Sprachreferenz

Drachenhauch ist BASIC mit Pascal-strikter Typisierung. Wer schon mal QBasic, GW-BASIC oder Visual Basic geschrieben hat, fühlt sich sofort zuhause.

Wer aus einem anderen BASIC oder aus Python kommt: [Umstieg](umstieg.md) listet, was dort anders heißt.

## Inhalt

- [Variablen und Konstanten](#variablen-und-konstanten)
- [Zahlen-Literale](#zahlen-literale)
- [Datentypen](#datentypen)
- [Was der Übersetzer prüft](#was-der-übersetzer-prüft)
- [ENUM](#enum)
- [Compound-Assignment](#compound-assignment)
- [String-Interpolation (f-Strings)](#string-interpolation-f-strings)
- [Operatoren](#operatoren)
- [Strings](#strings)
- [Kontrollfluss: IF / ELSE](#kontrollfluss-if--else)
- [SELECT CASE](#select-case)
- [Schleifen: FOR und WHILE](#schleifen-for-und-while)
- [BREAK und CONTINUE](#break-und-continue)
- [DATA / READ / RESTORE](#data--read--restore)
- [Zeilenfortsetzung](#zeilenfortsetzung)
- [Statement-Trenner](#statement-trenner)
- [Funktionen: SUB und FUNCTION](#funktionen-sub-und-function)
- [Named Arguments](#named-arguments)
- [Funktionen als Werte: FUNCREF und Lambdas](#funktionen-als-werte-funcref-und-lambdas)
- [Coroutines: YIELD](#coroutines-yield)
- [Arrays](#arrays)
- [Maps](#maps)
- [Klassen und Strukturen](#klassen-und-strukturen)
- [Schnittstellen: INTERFACE und IMPLEMENTS](#schnittstellen-interface-und-implements)
- [Try / Catch / Throw](#try--catch--throw)
- [Import](#import)
- [Fremde Bibliotheken: DECLARE … LIB](#fremde-bibliotheken-declare--lib)
- [Kommentare](#kommentare)

## Variablen und Konstanten

Variablen müssen vor Gebrauch deklariert werden. Der Typ steht hinter `AS`.

```basic
DIM name AS STRING
DIM alter AS INTEGER
DIM groesse AS FLOAT
DIM aktiv AS BOOLEAN

name = "Anna"
alter = 30
groesse = 1.75
aktiv = TRUE
```

Mehrere Variablen gleichen Typs in einer Zeile:

```basic
DIM x, y, z AS INTEGER
DIM vorname, nachname AS STRING

' Auch mit Arrays gemischt:
DIM grid[10, 10], score, lives[3] AS INTEGER
```

Alle Variablen einer Multi-DIM bekommen denselben Typ und ihren Typ-Default als Anfangswert.
**Anders als in VB6**, wo `Dim a, b As Integer` nur `b` zur Ganzzahl macht:
hier gilt der Typ für alle Namen davor — eine Variable ohne Typ gibt es nicht.

Verschiedene Typen in einer Zeile trennt ein Komma nach dem Typ; jede Gruppe
darf einen Startwert haben, wenn sie genau eine Variable anlegt:

```basic
DIM breite, hoehe AS INTEGER, titel AS STRING
DIM x, y AS FLOAT, name AS STRING = "Ada", leben AS INTEGER = 3
```

Einen ersten Wert kann man gleich mitgeben — das ist dasselbe wie `DIM` und
eine Zuweisung darunter, die Typprüfung gilt also genauso:

```basic
DIM leben AS INTEGER = 3
DIM spieler AS STRING = "Anna"
```

Das geht je Zeile für eine Variable; in einer CLASS setzt `SUB Init()` die
Startwerte der Felder.

Die Felder einer CLASS oder eines STRUCTs legt `DIM` genauso an, auch mehrere
in einer Zeile (`DIM x, y AS FLOAT`, `DIM werte[4], n AS INTEGER`) -- jeder
Name wird ein Feld mit dem Typ seiner Gruppe. Nur einen Startwert gibt es in
einer Feldzeile nicht. (Bis 2026.62 legte eine Feldzeile mit mehreren Namen
still gar kein Feld an.)

Jeden Namen gibt es in einer Klasse nur einmal: ein zweites Feld gleichen
Namens ist ein Fehler, der beide Zeilen nennt. Eine Unterklasse darf ein
geerbtes Feld nicht mit anderem Typ noch einmal anlegen -- beide teilten sich
einen Platz, und die Methoden der Elternklasse bekämen den falschen Typ. Mit
demselben Typ ist es derselbe Platz und erlaubt. (Bis 2026.62 lief beides
still an.)

Ein Feld heißt auch nicht wie eine SUB, FUNCTION oder PROPERTY derselben
Klasse: `x.a` wäre sonst das Feld und `x.a()` die Methode, und als Rückruf
ohne Klammern käme der Wert des Feldes statt der Methode. Neben einer
PROPERTY sähen die Methoden der Klasse das Feld, alle draußen die PROPERTY.
Das Feld hinter einer PROPERTY heißt darum anders, üblich ist ein
Unterstrich. Über die Vererbung ist es erlaubt -- ein Feld einer
Unterklasse darf heißen wie eine Methode der Elternklasse (im Studio heißt
ein Timer `takt` wie `Takt()` des Fensters); dort entscheiden die Klammern:

```basic
CLASS Konto
    DIM _stand AS INTEGER

    PROPERTY GET stand() AS INTEGER
        RETURN _stand
    END PROPERTY
END CLASS
```

**Ein `DIM` in einer Schleife fängt jede Runde frisch an** -- mit 0, `""`,
`FALSE`, einem leeren Feld oder einer leeren MAP, wie in FreeBASIC und QBasic.
Wer einen Wert über die Runden behalten will, schreibt das `DIM` vor die
Schleife:

```basic
DIM summe AS INTEGER          ' vor der Schleife: zaehlt mit
DIM i AS INTEGER
FOR i = 1 TO 3
    DIM zeile AS STRING       ' in der Schleife: jede Runde leer
    zeile = zeile + "*"
    summe = summe + i
    PRINT zeile; " "; summe   ' * 1, * 3, * 6
NEXT
```

Bis 2026.27 behielt ein `DIM` in der Schleife den Wert der vorigen Runde (wie
in VB.NET) -- außer bei einem Feld mit Größe im Hauptprogramm.

**Groß-/Kleinschreibung zählt bei Namen nicht.** `pd`, `pD` und `PD` sind
DIESELBE Variable. Ein zweites `DIM` desselben Namens mit **anderem Typ** ist
deshalb ein **Fehler** — das Programm übersetzt nicht:

```basic
DIM pd AS Dokument : pd = NEW Dokument()
DIM pD AS Bauteil              ' Fehler: 'pD' wurde in ... schon als DOKUMENT
                               ' angelegt, hier als BAUTEIL ... Zweiten Namen vergeben.
```

Bis 2026-10 war das nur eine Warnung; das Programm lief dann bis zur ersten
Zeile, die die Variable im falschen Sinn benutzte („Feld 'x' existiert nicht
in bauteil"). Ein zweites `DIM` mit **gleichem** Typ bleibt eine Warnung.
Dasselbe gilt für `CATCH e` (Typ `STRING`) und ein späteres `DIM e AS …`
mit anderem Typ.

**Egal ist nicht beliebig.** Weil `cw` und `CW` derselbe Name sind, warnt
`dhrt --check` (im Editor die gelbe Linie), wenn ein eigener Name anders
geschrieben ist als bei seiner Deklaration — sonst liest man zwei Dinge, wo
eins ist:

```basic
CONST CW = 4
PRINT cw                       ' Warnung: 'cw' ist als 'CW' angelegt ...
```

Strg+. schreibt die Stelle — oder gleich alle der Datei — so wie angelegt,
`dhrt fmt --schreibweise` tut es für ganze Dateien. Welche Deklaration gemeint
ist, entscheidet der Bereich: eine lokale `cw` in einer SUB ist dort richtig
geschrieben, auch wenn es global eine `CW` gibt. Befehle und Schlüsselwörter
(`len`, `Print`) schreibt jeder, wie er will.

> **Reservierte Wörter nicht als Variablennamen.** Manche kurze Namen sind
> Schlüsselwörter und können nicht als Bezeichner dienen — neben den
> offensichtlichen (`to`, `step`, `mod`, `end`, `next`, `new`, `class`, `in`)
> auch einige, die als Variablenname naheliegen: **`map`, `image`, `sound`,
> `input`, `file`, `data`, `read`, `band`**. `DIM band AS INTEGER` meldet dann
> „'BAND' ist ein reserviertes Wort …". Workaround: anders benennen (`img`,
> `snd`, `karte`, `daten`, …). Unbedenklich sind dagegen gängige Namen wie
> `value`, `key`, `count`, `index`, `name`, `type`, `result`, `size`, `pos`,
> `state`, `item`, `text`, `color`.

Konstanten mit `CONST`:

```basic
CONST PI_HALF AS FLOAT = 1.5707963
CONST MAX_LEBEN AS INTEGER = 3
CONST TITEL AS STRING = "Mein Spiel"

' Typ kann weggelassen werden - wird vom Wert abgeleitet:
CONST FPS = 60
```

Konstanten dürfen nur einmalig zugewiesen werden; späteres Schreiben ist ein Fehler.

Steht der Wert einer Konstante beim Übersetzen fest (Zahlen, Texte und
Rechnungen daraus, auch mit anderen solchen Konstanten), setzt der Übersetzer
ihn direkt ein und rechnet aus, was sich ausrechnen lässt: `BREITE \ 2`
kostet dann zur Laufzeit nichts mehr als `320`. Das gilt überall, auch in
einem Auftrag (`TASK_START`, `dhrt call`), in dem das Hauptprogramm nicht
läuft. Eine Konstante, deren Wert erst beim Laufen feststeht
(`CONST START = MILLIS()`), bleibt ein gewöhnlicher Wert.

Eine `CONST` in einer SUB, FUNCTION oder Methode gilt nur dort, wie ein `DIM`:
Sie verdeckt eine globale Variable oder Konstante gleichen Namens, und ihr
Wert wird bei jedem Aufruf neu bestimmt.

```basic
CONST RAND = 40                      ' überall sichtbar
DIM breite AS INTEGER = 640

FUNCTION innen(faktor AS INTEGER) AS INTEGER
    CONST RAND = 5                   ' nur hier, verdeckt die globale
    CONST BREITE = 100 * faktor      ' nur hier, verdeckt die Variable
    RETURN BREITE - 2 * RAND
END FUNCTION

PRINT innen(1); " "; innen(2)        ' 90 190
PRINT RAND; " "; breite              ' 40 640
```

Sie gilt ab ihrer Zeile bis zum Ende des Unterprogramms, auch wenn sie in
einem `IF` oder einer Schleife steht; rechts vom `=` meint derselbe Name noch
den äußeren (`CONST RAND = RAND * 2`). Beschreiben lässt sie sich auch dort
nicht, weder mit `=` noch als Laufvariable, `INPUT`-Ziel oder BYREF-Argument.
`dhrt --check` warnt, wenn sie eine globale Konstante mit anderem Wert
verdeckt. Bis zur Fassung 2026.62 war eine solche `CONST` in Wahrheit global:
Gab es den Namen schon, wurde sie still übergangen.

## Zahlen-Literale

Klassische Schreibweisen:

```basic
DIM dec AS INTEGER
dec = 255

DIM hex AS INTEGER
hex = &HFF                ' Hex (0..F, case-insensitive: &hff)

DIM bin AS INTEGER
bin = &B11010110          ' Binaer

DIM okt AS INTEGER
okt = &O755               ' Oktal (wie VAL("&O755"))

DIM f AS FLOAT
f = 3.14
f = 1.5e3                 ' Exponent: 1500.0 (auch 2.5E-3, 1e9)
f = .5                    ' ohne führende Null: 0.5
```

Hex und Binary sind nur INTEGER-Konstanten — keine Floats. Alle drei Schreibweisen ergeben denselben INTEGER-Wert.
Eine Zahl mit Exponent (`1e9`, `2.5E-3`) ist immer eine Kommazahl, auch ohne Punkt -- wie bei `VAL("1e3")`.

## Datentypen

| Typ | Wertebereich | Default |
|---|---|---|
| `INTEGER` | ganzzahlig (Python-`int`) | `0` |
| `FLOAT` | Gleitkomma | `0.0` |
| `STRING` | UTF-8-Text | `""` |
| `BOOLEAN` | `TRUE` oder `FALSE` | `FALSE` |
| `FILE` | Datei-Handle | `NIL` |
| `BUFFER` | veränderliche Bytefolge ([Bytes](builtins-core.md#bytes-buffer)) | `NIL` |
| `IMAGE` | Bild-Handle (nativ dhrt) | `NIL` |
| `SOUND` | Sound-Handle (nativ dhrt) | `NIL` |
| `ARRAY OF T` | mehrdim. Array | `NIL` (oder mit Größen-Init: gefüllt) |
| `MAP OF T` | String→T-Map | leere Map |
| `<Klassenname>` | Instanz | `NIL` |
| `<Externer Typ>` | aus Modul (z.B. `JSON_HANDLE`) | `NIL` |

**Strikte Typisierung:** Eine FLOAT-Variable nimmt keine STRINGs an. Ein FLOAT-zu-INTEGER-Cast verlangt eine ganzzahlige Zahl (`3.0` ja, `3.14` Fehler — nutze dann `INT()`).

**`NIL`:** Klassenreferenzen, Bilder, Sounds und externe Handles sind initial `NIL`. Geprüft wird mit `x IS NIL` / `x IS NOT NIL` oder dem gleichwertigen Builtin `IS_NIL(x)`:

```basic
DIM bild AS IMAGE
IF bild IS NIL THEN
    bild = LOADIMAGE("hero.png")
END IF
```

## Typtest zur Laufzeit: `IS` und `TYPEOF`

Eine polymorph gehaltene Referenz verrät von sich aus nicht, was in ihr steckt.
Zwei Wege fragen danach:

```basic
CLASS Tier
END CLASS
CLASS Hund EXTENDS Tier
END CLASS

DIM t AS Tier
t = NEW Hund()

PRINT t IS Hund          ' TRUE
PRINT t IS Tier          ' TRUE  -- auch jede Elternklasse trifft
PRINT t IS NOT Tier      ' FALSE -- gleichwertig zu NOT (t IS Tier)
PRINT TYPEOF(t)          ' "HUND" -- der Klassenname, gross geschrieben
```

Rechts von `IS` steht ein **Typname**, kein Ausdruck: eine Klasse, ein
Werttyp (`INTEGER`, `STRING`, …), ein Modultyp (`VEC2`), `NIL`, `ARRAY` oder
`MAP`. Ein unbekannter Name ist ein **Übersetzungsfehler** — ein Tippfehler
wäre sonst still für immer `FALSE`, und ein Test, der nie zuschlägt, fällt
niemandem auf.

`NIL` ist keine Instanz: eine noch nicht belegte `Tier`-Variable ergibt bei
`t IS Tier` `FALSE` und bei `t IS NIL` `TRUE`.

`SELECT CASE`-Vergleiche (`CASE IS > 5`) sind davon unberührt — dort gehört
das `IS` zum `CASE`.

### Handles

Was ein Modul verwaltet — ein PDF, eine Datenbankverbindung, ein Bild, ein
Widget —, gibt es als **Handle** heraus: eine Nummer, die ihre Art kennt.

```basic
IMPORT "pdf"
IMPORT "xlsx"
DIM p AS PDF = PDF_NEW()
PRINT TYPEOF(p)          ' "PDF"
PRINT p IS PDF           ' TRUE
PRINT p = 0              ' TRUE -- rechnet und vergleicht wie seine Nummer
DIM x AS XLSX = XLSX_NEW("Blatt")
' XLSX_SHEET_COUNT(p)    ' Fehler: erwartet ein XLSX-Handle, erhalten ein PDF-Handle
```

- Ein Handle **einer anderen Art** an einem Befehl ist ein Fehler, der beide
  nennt; `dhrt --check` meldet ihn schon vorher, wenn die Art der Variablen
  feststeht. Welcher Parameter welche Art nimmt, steht in der Signatur
  (`PDF_TEXT(p: PDF, …)`).
- In einer **INTEGER**-Variablen (oder einem `ARRAY OF INTEGER`) liegt nur
  die Nummer — so halten ältere Programme ihre Handles, und das geht weiter.
  Eine Zahl an eine Variable des Handle-Typs wird umgekehrt zum Handle.
- An einen Handle-Typ geht nur seinesgleichen, eine Zahl oder `NIL`:
  `DIM d AS DB_CONN = TRUE` ist ein Fehler.
- Ihre Art tragen alle Nummern, die ein Befehl herausgibt: Bilder, Klänge,
  Schriften (`FONT`), Shader, Render-Ziele, Modelle (`MODEL`, `MODEL_ANIMS`),
  Lichter, Menüs (`GUI_MENU`, `GUI_MENU_ITEM`), Prozesse (`PROCESS`),
  Kindfenster (`CHILD_WINDOW`), Wörterbücher (`SPELL_DICT`), Timer
  (`TIMER_HANDLE`), Hintergrund-Aufträge (`TASK_JOB`, `SHELL_JOB`, `DB_JOB`,
  `HTTP_JOB`) und die Verbindungen und Geräte der Module. Auch die Elemente
  eines Felds, das ein Befehl liefert (`IMAGE_LOAD_GIF`), tragen sie.
- **Freigeben** (`_FREE`, `_CLOSE`, `_STOP`, `_CANCEL`) ist still, auch
  doppelt; nur eine Nummer, die es nie gab, ist ein Fehler. Danach meldet jeder
  Befehl mit dem Handle „`NAME: das PDF-Handle 0 wurde mit PDF_FREE
  freigegeben`“ (der Freigeber heißt dort immer mit seinem neuen Namen), eine
  nie vergebene Nummer „`NAME: ungueltiges PDF-Handle 7`“.
- **Zustandsabfragen** (`NET_IS_CONNECTED`, `SERIAL_IS_OPEN`, `MQTT_IS_CONNECTED`
  …) sagen nach dem Schließen `FALSE`; eine Nummer, die es nie gab, ist auch
  dort ein Fehler.

## Was der Übersetzer prüft

Die Typen gelten nicht erst beim Laufen. `dhrt --check` (im Editor die gelbe
Schlängellinie, bei `dhrt run` eine Zeile auf stderr) meldet vorher, was am
Text entscheidbar ist — an **allen vier Stellen**, an denen die Laufzeit einen
Wert auf einen angesagten Typ umwandelt:

```basic
DIM s AS STRING
s = 5                       ' Zuweisung
f(s)                        ' Argument, bei FUNCTION f(a AS INTEGER)
p.anzhal                    ' Mitglied, das die Klasse nicht hat
RETURN "text"               ' in einer FUNCTION ... AS INTEGER
```

Dazu drei Fälle, die keine Umwandlung betreffen, aber genauso sicher
schiefgehen:

* **Kommazahl an eine ganzzahlige Variable** (`n = 7 / 2`, ebenso an ein
  `INTEGER`-Feld, einen `INTEGER`-Parameter oder hinter `RETURN` einer
  `FUNCTION ... AS INTEGER`) — hier ist die
  Laufzeit-Regel wertabhängig (`n = f * 2.0` geht bei `f = 1.5` gut und bei
  `f = 1.6` schief), gemeldet wird die Zeile trotzdem.
* **Eine typisierte FUNCTION ohne jedes `RETURN`** — sie liefert still `NIL`,
  und `NIL` ist kein `INTEGER`.
* **Ein Name, den nirgends ein `DIM` oder `CONST` anlegt** — der klassische
  Tippfehler. `DIM zaehler` und zwei Zeilen später `zaehlr = zaehlr + 1`
  bricht zur Laufzeit ab, aber eben erst, wenn die Zeile läuft; in einem
  selten genommenen Zweig kann das lange dauern. Die Meldung schlägt einen
  ähnlichen bekannten Namen vor, wenn es einen gibt.
* **Ein Name, den es gibt — nur nicht hier.** Eine lokale Variable gehört
  ihrer `SUB`/`FUNCTION`/Methode; wer sie in einer zweiten benutzt, bekommt
  denselben Laufzeit-Abbruch. Die Meldung sagt das ausdrücklich („ist an
  dieser Stelle nicht sichtbar"), weil man den Namen sonst vor sich im
  Quelltext stehen sieht und lange nach einem Tippfehler sucht, den es nicht
  gibt. Wer ihn an beiden Stellen braucht, legt ihn mit `DIM` auf oberster
  Ebene an — dort ist er global, auch innerhalb eines `IF`-Blocks und auch
  für eine `SUB`, die im Quelltext darüber steht.

**Alles davon ist eine Warnung, kein Fehler.** Das Programm lässt sich
übersetzen und läuft. Der Grund ist Ehrlichkeit: der Übersetzer leitet den Typ
eines Ausdrucks nur her, wo er zweifelsfrei feststeht, und wo er ihn nicht
kennt, sagt er nichts. Ein Irrtum in dieser Herleitung soll kein laufendes
Programm abweisen.

**Ausnahme: ein zweites `DIM` desselben Namens mit anderem Typ** (siehe
[Variablen](#variablen-und-konstanten)) ist ein Fehler. Hier wird kein Typ
hergeleitet — beide Typen stehen ausdrücklich im Text, und eine Variable kann
nicht zwei davon haben.

**Wo er bewusst schweigt** — damit keine Meldung falschen Alarm gibt:

* **Rückgabewerte von Built-ins** werden nicht hergeleitet.
* **MAP und ARRAY** reicht die Laufzeit bei einer Zuweisung durch;
  eine Meldung „bricht ab" wäre dort schlicht unwahr. Bei **Klassen** meldet
  er nur, was sicher nie passt: eine Zahl, einen Text, einen Wahrheitswert
  oder eine Klasse, die mit dem Ziel nicht verwandt ist. Ein Wert vom Typ der
  Elternklasse kann eine Unterklasse sein — das prüft erst die Laufzeit.
* **`PROPERTY`** — dort entscheidet der Setter, nicht das Feld dahinter.
* **Ein Mitglied, das eine ABGELEITETE Klasse hat.** `DIM t AS Tier : t = NEW
  Hund() : t.belle()` ist gültig und bleibt still.
* **Ob jeder Zweig ein `RETURN` erreicht.** Gemeldet wird nur, wo es gar keines
  gibt.
* **Eine Zuweisung, die im selben Unterprogramm *vor* ihrem `DIM` steht.**
  `t = 1` und erst danach `DIM t AS INTEGER` bricht zur Laufzeit ebenfalls ab
  — der lokale Platz entsteht erst am `DIM`. Gemeldet wird es nicht: der
  Übersetzer arbeitet die Zeilen der Reihe nach ab, und was er an einer
  Stelle noch nicht kennt, gilt ihm als „kommt vielleicht noch". Der Grund ist
  derselbe wie oben — eine Meldung, die bei richtigem Code anschlägt, ist
  teurer als eine Lücke.

## ENUM

Typsichere benannte Konstanten mit Namespace. Statt magischer Zahlen schreibst du `State.PLAYING` und der Compiler macht daraus eine `INTEGER`-Konstante. Member werden auto-nummeriert (0, 1, 2, …) oder explizit gesetzt.

**Compact-Form** (Einzeiler):

```basic
ENUM State = MENU, PLAYING, PAUSED, GAMEOVER

PRINT State.MENU        ' 0
PRINT State.PLAYING     ' 1
PRINT State.PAUSED      ' 2
```

**Block-Form** mit expliziten Werten:

```basic
ENUM Permission
    NONE = 0
    READ = 1
    WRITE = 2
    EXEC = 4
    RW = 3
END ENUM

PRINT Permission.READ + Permission.WRITE    ' 3
```

**Mixed**: explizite Werte und Auto-Nummerierung mischen — der nächste implizite Wert zählt von dem letzten expliziten weiter:

```basic
ENUM Http = OK = 200, CREATED, ACCEPTED, _
            BAD_REQUEST = 400, UNAUTHORIZED, _
            NOT_FOUND = 404

PRINT Http.OK             ' 200
PRINT Http.CREATED        ' 201  (200+1)
PRINT Http.ACCEPTED       ' 202
PRINT Http.UNAUTHORIZED   ' 401
PRINT Http.NOT_FOUND      ' 404
```

**Vom Wert zurück zum Namen** — für Fehlersuche und Speicherstände:

```basic
ENUM Zustand = MENUE, SPIELT, PAUSE
PRINT ENUM_NAME(Zustand, 1)        ' "SPIELT"
PRINT ENUM_NAME(Zustand, 99)       ' "" -- kein Member hat diesen Wert
```

Der Name kommt in Großbuchstaben zurück (wie bei `TYPEOF`), damit ein
Vergleich nicht davon abhängt, wie der Member hingeschrieben wurde. Ohne
Treffer ein leerer String: ein gespeicherter Wert aus einer älteren
Fassung ist der Normalfall, nicht der Ausnahmefall.

**`DIM x AS State`** ist äquivalent zu `DIM x AS INTEGER` — der Parser löst Enum-Typen zu `INTEGER` auf:

```basic
ENUM Mood = HAPPY, SAD, ANGRY

DIM m AS Mood
m = Mood.SAD

SELECT CASE m
    CASE Mood.HAPPY
        PRINT "froh"
    CASE Mood.SAD
        PRINT "traurig"
    CASE ELSE
        PRINT "sonstwas"
END SELECT
```

**Member-Namen dürfen Keywords sein**: `READ`, `FILE`, `DATA`, `NONE` etc. werden bei qualifiziertem Zugriff (`Name.Member`) eindeutig — die Sprache lässt es zu.

**Werte müssen Compile-Time-Integer-Literale sein.** Mehrgliedrige Ausdrücke wie `A + B` sind nicht erlaubt; nutze stattdessen `CONST` und schreibe konkrete Zahlen.

## Compound-Assignment

Bequemere Schreibweise für die häufigsten "modifiziere mich selbst"-Operationen — der Parser de-sugart sie automatisch zu `target = target OP value`:

```basic
DIM x AS INTEGER
x = 10
x += 5         ' = x = x + 5  -> 15
x -= 3         ' -> 12
x *= 2         ' -> 24
x /= 4         ' -> 6
```

Funktioniert auch auf Array-Elementen und Klassen-Feldern:

```basic
xs[0] += 100
self.health -= damage
```

Für den häufigsten Fall — plus/minus eins — gibt es die Kurzform `++` und
`--`:

```basic
i++            ' = i += 1
i--            ' = i -= 1
p.treffer++
zaehler[3]++
```

Beides ist **nur eine Anweisung, kein Ausdruck**: `j = i++` gibt es nicht.
Der Unterschied zwischen Präfix- und Postfix-Form ist die häufigste
Fehlerquelle an diesem Operator — wer keinen Wert liefert, hat sie nicht.
Und weil `++` kein eigenes Zeichen ist, sondern nur an der
Anweisungs-Position erkannt wird, bleiben Ausdrücke wie `5 - -3`
unverändert gültig.

## String-Interpolation (f-Strings)

Statt mit `+` und `STR$` zu kleben:

```basic
DIM name AS STRING
DIM score AS INTEGER
name = "Anna"
score = 42

' Klassisch:
PRINT "Hallo, " + name + "! Score: " + STR$(score)

' Mit f-String (Python-Stil):
PRINT f"Hallo, {name}! Score: {score}"
```

Im `f"..."` werden Ausdrücke in `{...}` ausgewertet und automatisch via `STR$(...)` stringifiziert. Doppelte Klammern (`{{` und `}}`) sind Escapes für wörtliche `{` und `}`.

```basic
PRINT f"x = {x + 1}, doppelt = {x * 2}"     ' Ausdrücke erlaubt
PRINT f"{{nicht expr}} aber {x}"             ' "{nicht expr} aber 5"
```

Plain-Strings (`"..."`) werden **nicht** interpoliert — `{name}` bleibt buchstäblich. Nur f-Strings expandieren.

## Operatoren

**Arithmetik:** `+ - * / \ ^ MOD`
- `/` liefert **immer** eine Kommazahl: `8 / 2` ist `4.0`, `9 / 2` ist `4.5`
  (seit 2026-09-24; vorher war `8 / 2` die ganze Zahl 4 -- der Typ hing am Wert).
  Als Feld-Index oder fuer Befehle, die eine ganze Zahl verlangen (`MID$`,
  `LEFT$` ...), taugt das Ergebnis darum nicht; `dhrt --check` meldet einen
  Index, der sicher eine Kommazahl ist. Ebenso gewarnt wird, wenn ein `/`-Ergebnis
  an etwas Ganzzahliges geht: an eine `INTEGER`-Variable oder ein
  `INTEGER`-Feld (`n = a / b`, `obj.feld = a / b`), an einen `INTEGER`-Parameter
  einer eigenen SUB/FUNCTION (`zeige(n / 2)`) und hinter `RETURN` in einer
  `FUNCTION ... AS INTEGER` (`RETURN n / 2`). Zur Laufzeit bricht das nur ab,
  wenn die Division nicht aufgeht -- `((0 + 100 / 2) / 100) * 100` ergibt `50.0`
  und rutscht still durch, wo alter Code mit `/` als Ganzzahl-Division `0`
  meinte. `RETURN n \ 2`, `INT(n / 2)` und `ROUND(n / 2)` bleiben still.
- `\` ist ganzzahlige Division: nur fuer ganze Zahlen (eine Kommazahl ist ein
  Laufzeitfehler, `INT(x) \ n` oder `FLOOR(x / n)` nehmen), Ergebnis INTEGER,
  **abgerundet wie `FLOOR`**: `7 \ 2` ist 3, `-7 \ 2` ist -4 (bis 2026.37:
  -3, Richtung null wie in QBasic).
- `MOD` ist der Rest dazu, mit dem **Vorzeichen des Teilers**: `-7 MOD 2` ist
  1, `7 MOD -2` ist -1. Damit gilt immer `(a \ b) * b + a MOD b = a`, und
  `x MOD n` mit positivem `n` liegt immer zwischen 0 und `n - 1` -- praktisch,
  um ueber einen Rand hinaus wieder von vorn zu zaehlen (Spielfeld, Kacheln).
  Mit Kommazahlen rechnet `MOD` ebenso: `-7.5 MOD 2` ist 0.5.
- `^` ist Potenz: `2 ^ 8 = 256`.

**Vergleich:** `= <> < > <= >=`

**Logik:** `AND OR NOT`. Short-Circuit: `AND` und `OR` werten den rechten Operanden nur aus, wenn nötig.

**String-Verkettung:** `+`

```basic
DIM g AS STRING
g = "Hallo, " + name + "!"
```

## Strings

String-Literale stehen in doppelten Anführungszeichen. Doppelte Anführungszeichen darin werden verdoppelt:

```basic
DIM s AS STRING
s = "Sie sagte ""Hallo""."     ' -> Sie sagte "Hallo".
```

Ein Backslash ist in einer normalen Zeichenkette ein Zeichen wie jedes
andere: `"\d+"` ist ein Regex-Muster, `"assets\tiles.png"` ein Pfad. Wer
Escape-Folgen will, stellt ein `!` voran (wie in FreeBASIC):

```basic
PRINT !"Zeile 1\nZeile 2"          ' Zeilenumbruch
PRINT !"Name:\tWert"               ' Tabulator
PRINT !"Sie sagte \"Hallo\"."      ' Anführungszeichen (auch "" geht weiter)
PRINT !"C:\\Spiele\\held.png"      ' ein Backslash
PRINT f!"Punkte: {p}\n"            ' auch im f-String
```

Erlaubt sind `\n`, `\t`, `\r`, `\\`, `\"`, `\0`, `\e` (Escape, 27) und
`\uXXXX` (vier Hexziffern, `\u00E4` ist ä). Jede andere Folge ist ein
Fehler beim Übersetzen, kein stilles Weglassen: wer `!` schreibt, meint
Escapes, und ein `\q`, das zu `q` würde, versteckte einen Tippfehler.
`CHR$(10)` und `+` gehen natürlich weiter.

String-Funktionen siehe [Standard-Built-ins](builtins-core.md): `LEFT$`, `RIGHT$`, `MID$`, `INSTR`, `REPLACE$`, `TRIM$`, `SPLIT$`, `JOIN$`, `UPPER$`, `LOWER$`, `LEN`, `STR$`, `VAL`, `CHR$`, `ASC`, `PADL$`, `PADR$`, `REPEAT$`, `SPACE$`, `HEX$`.

Konvention: String-Funktionen mit `$`-Suffix existieren auch ohne Suffix (`UPPER$` und `UPPER` sind dasselbe).

> **`+` mit einem String wandelt die andere Seite automatisch um** (kein
> Typfehler): `"Punkte: " + 42` ergibt `"Punkte: 42"`, `"ok=" + TRUE` ergibt
> `"ok=TRUE"`. Bequem fürs Zusammenbauen von Ausgaben — aber wer strikte Typen
> erwartet, wird überrascht. (`STR$(v)` macht die Umwandlung explizit.)

## Kontrollfluss: IF / ELSE

**Block-Form:**

```basic
IF score > 100 THEN
    PRINT "Sehr gut!"
ELSEIF score > 50 THEN
    PRINT "Geht so."
ELSE
    PRINT "Naja..."
END IF
```

**Single-Line:**

```basic
IF treffer THEN PRINT "Bumm!"
IF treffer THEN PRINT "Bumm!" ELSE PRINT "Daneben."
```

## SELECT CASE

Mehrweg-Verzweigung — viel lesbarer als verschachtelte `IF/ELSEIF`-Ketten. Drei Match-Formen, beliebig kombinierbar:

```basic
SELECT CASE punkte
    CASE 0                     ' exakter Wert
        PRINT "Null"
    CASE 1, 2, 3               ' Liste
        PRINT "Klein"
    CASE 10 TO 20              ' Bereich (inklusiv)
        PRINT "Mittel"
    CASE IS > 100              ' Vergleich (=, <>, <, >, <=, >=)
        PRINT "Spitze"
    CASE 50, 60 TO 70, IS = 99 ' alle Formen mischbar
        PRINT "Spezialfall"
    CASE ELSE                  ' Fallback (optional, max. einmal, muss letzter sein)
        PRINT "Anders"
END SELECT
```

**Garantien:**
- Subject (`punkte`) wird **einmal** ausgewertet, auch bei Funktionsaufrufen mit Side-Effects.
- Erster passender CASE gewinnt; danach wird abgebrochen.
- Funktioniert auch mit STRINGs (`SELECT CASE name CASE "Anna", "Bert" THEN ... END SELECT`).
- Ein `END` allein auf der Zeile beendet auch hier das Programm, in jedem Zweig, auch direkt vor `END SELECT`.

## Schleifen: FOR und WHILE

**FOR mit Zähler:**

```basic
DIM i AS INTEGER
FOR i = 1 TO 10
    PRINT i
NEXT

FOR i = 100 TO 0 STEP -10
    PRINT i
NEXT

DIM x AS FLOAT
FOR x = 0.0 TO 1.0 STEP 0.1
    PRINT x
NEXT
```

**WHILE / WEND** (Pre-Test — Bedingung wird *vor* jedem Durchlauf geprüft, Body kann 0-mal laufen):

```basic
DIM i AS INTEGER
i = 0
WHILE i < 5
    PRINT i
    i = i + 1
WEND
```

**REPEAT / UNTIL** (Post-Test — Body läuft *immer mindestens einmal*, dann wird die Bedingung geprüft; Schleife endet wenn `UNTIL`-Ausdruck `TRUE` wird):

```basic
DIM i AS INTEGER
i = 0
REPEAT
    PRINT i
    i = i + 1
UNTIL i >= 3            ' "wiederhole BIS i >= 3"
```

**DO / LOOP** — dieselben zwei Muster, aber die Bedingung darf oben *oder* unten stehen, und sie darf auch ganz fehlen:

```basic
DO WHILE i < 5          ' Kopfprüfung, wie WHILE/WEND
    i = i + 1
LOOP

DO UNTIL i >= 5         ' Kopfprüfung, verneint
    i = i + 1
LOOP

DO                      ' Fußprüfung: läuft mindestens einmal
    i = i + 1
LOOP WHILE i < 5

DO                      ' Fußprüfung, verneint (= REPEAT/UNTIL)
    i = i + 1
LOOP UNTIL i >= 5

DO                      ' endlos — endet mit BREAK oder RETURN
    IF fertig THEN BREAK
LOOP
```

Beides gleichzeitig (`DO WHILE ... LOOP UNTIL ...`) wird beim Übersetzen abgelehnt. `do` und `loop` sind **kontextuell** und bleiben gewöhnliche Bezeichner — `DIM dO AS INTEGER` funktioniert weiterhin.

Faustregel: `WHILE/WEND` wenn die Schleife evtl. gar nicht laufen soll, `REPEAT/UNTIL` wenn der Body in jedem Fall einmal durchlaufen muss (z.B. „Eingabe holen, dann auf Validität prüfen"). `DO/LOOP` kann beides und ist die Form, die aus anderen BASIC-Dialekten vertraut ist.

`STEP 0` ist ein Fehler. Bei negativem `STEP` läuft die Schleife abwärts; Schleife wird nicht ausgeführt wenn `start > end` (oder umgekehrt bei negativem STEP).

## BREAK und CONTINUE

```basic
FOR i = 1 TO 100
    IF i = 50 THEN
        BREAK            ' verlässt die Schleife sofort
    END IF
    IF i MOD 2 = 0 THEN
        CONTINUE         ' überspringt den Rest, geht zur nächsten Iteration
    END IF
    PRINT i
NEXT
```

Funktioniert in `FOR`, `FOR EACH`, `WHILE`, `REPEAT/UNTIL` und `DO/LOOP`.

Beide meinen immer die **innerste** Schleife. Wer die Art dazuschreiben will,
kann das: `CONTINUE FOR`, `CONTINUE WHILE`, `CONTINUE DO` und
`CONTINUE REPEAT` (`FOR EACH` zählt als `FOR`), ebenso `EXIT FOR` usw. statt
`BREAK`. Passt die Art nicht zur innersten Schleife, ist das ein Fehler beim
Übersetzen.

## DATA / READ / RESTORE

Klassische BASIC-Konstruktion für Inline-Datentabellen direkt im Quelltext — gut für Level-Layouts, Sprite-Definitionen, Lookup-Tabellen, Item-Listen.

```basic
DATA "Anna", 100, "Bert", 75, "Cilly", 50

DIM name AS STRING
DIM score AS INTEGER
DIM i AS INTEGER

FOR i = 0 TO 2
    READ name, score
    PRINT name, score
NEXT
```

Output:
```
Anna 100
Bert 75
Cilly 50
```

**Erlaubte DATA-Werte**: nur Literale — Zahlen (mit Vorzeichen), Strings, `TRUE` / `FALSE`. Ausdrücke wie `2 + 3` oder Variablen werden nicht akzeptiert. Beispiele:

```basic
DATA -5, 3.14, "Hallo", TRUE, -100, "Mit ""Anführungszeichen"""
```

**`RESTORE`** setzt den Read-Pointer auf den Anfang zurück:

```basic
DATA 1, 2, 3
DIM x AS INTEGER

READ x          ' x = 1
READ x          ' x = 2
RESTORE
READ x          ' x = 1 (von vorn)
```

**Wo DATA stehen darf**: überall im Quelltext, auch innerhalb `SUB`/`FUNCTION`/`CLASS`. Beim Programmstart werden alle DATA-Zeilen in Source-Reihenfolge zu einer einzigen Liste zusammengelegt — als wären alle DATA-Statements am Anfang.

**READ-Ziele** können Variablen, Array-Elemente oder Klassen-Felder sein:

```basic
DIM tile_map[10, 10] AS INTEGER
DIM r AS INTEGER
DIM c AS INTEGER
FOR r = 0 TO 9
    FOR c = 0 TO 9
        READ tile_map[r, c]
    NEXT
NEXT
DATA 1, 1, 1, 1, 1, 1, 1, 1, 1, 1
DATA 1, 0, 0, 0, 0, 0, 0, 0, 0, 1
' ... weitere 8 Zeilen
```

## Zeilenfortsetzung

Lange Statements lassen sich auf mehrere Zeilen aufteilen:

```basic
' Implizit: innerhalb offener Klammern werden Newlines ignoriert
TEXT(
    x,
    y,
    "Lange Zeile mit vielen Argumenten",
    RGB(220, 220, 230)
)

' Explizit mit Unterstrich am Zeilenende
DIM total AS INTEGER
total = a + b + _
        c + d + _
        e
```

In String-Literalen sind echte Zeilenumbrüche weiterhin **nicht** erlaubt — das ist Absicht. Ein Umbruch im Text ist `!"...\n..."` (siehe [Strings](#strings)), `CHR$(10)` oder Verketten mit `+`.

## Statement-Trenner

Mehrere Statements in einer Zeile werden mit Doppelpunkt `:` getrennt — wie im klassischen BASIC:

```basic
DIM x AS INTEGER : DIM y AS INTEGER
x = 1 : y = 2 : PRINT x + y       ' "3"

' Praktisch in kompakten SUBs
SUB Greet(name AS STRING) : PRINT "Hi " + name : END SUB
```

Das ist nicht zwingend — die meisten Programme bleiben mit einem Statement pro Zeile lesbarer. Aber für Init-Listen oder dichten Dummy-Code (Tests, Demo-Snippets) ist es hilfreich.

## Funktionen: SUB und FUNCTION

**SUB** (kein Rückgabewert):

```basic
SUB gruessen(name AS STRING)
    PRINT "Hallo, " + name
END SUB

gruessen("Anna")
```

**FUNCTION** (mit Rückgabewert):

```basic
FUNCTION quadriere(n AS INTEGER) AS INTEGER
    RETURN n * n
END FUNCTION

DIM ergebnis AS INTEGER
ergebnis = quadriere(7)        ' = 49
```

Mehrere Parameter:

```basic
FUNCTION distanz(x1 AS FLOAT, y1 AS FLOAT, x2 AS FLOAT, y2 AS FLOAT) AS FLOAT
    RETURN SQR((x2 - x1) ^ 2 + (y2 - y1) ^ 2)
END FUNCTION
```

**Default-Werte** für Parameter — der Aufrufer kann die letzten Argumente weglassen:

```basic
SUB greet(name AS STRING, prefix AS STRING = "Hallo")
    PRINT prefix, name
END SUB

greet("Anna")              ' "Hallo Anna"  (Default greift)
greet("Bert", "Hi")        ' "Hi Bert"
```

Default-Ausdrücke werden **bei jedem Aufruf** ausgewertet, im lokalen Scope der Funktion. Das heißt, ein späterer Default kann auf einen früheren Parameter zugreifen:

```basic
SUB rect_or_square(x AS INTEGER, y AS INTEGER, w AS INTEGER, h AS INTEGER = w)
    PRINT x, y, w, h
END SUB

rect_or_square(0, 0, 50)        ' h = 50 (Quadrat-Default)
rect_or_square(0, 0, 50, 30)    ' h = 30 (explizit)
```

**Regel**: Parameter mit Default müssen *am Ende* der Liste stehen. Ein Pflicht-Parameter nach einem Default-Parameter ist ein Compile-Fehler — sonst wäre nicht eindeutig welche Position welche bedeutet.

### Named Arguments

Argumente lassen sich auch *namentlich* übergeben — `name: wert`. Praktisch wenn eine SUB viele Parameter hat oder du mitten in der Default-Kette einen Slot setzen willst:

```basic
SUB Greet(name AS STRING, _
          age AS INTEGER, _
          greeting AS STRING = "Hallo", _
          suffix AS STRING = "")
    PRINT greeting + ", " + name + " (" + STR$(age) + ")" + suffix
END SUB

' Alle positional - klassisch
Greet("Anna", 30)

' Namen statt Position - Reihenfolge frei
Greet(name: "Bob", age: 25, greeting: "Hi")

' Mix: positional vorne, named hinten
Greet("Cara", 40, suffix: "!")

' Slot in der Mitte ueberspringen - greeting bleibt "Hallo"
Greet("Dora", 50, suffix: "?")
```

**Regeln**:

- **Positional vor Named**: alle positional Argumente müssen vor dem ersten Named-Argument stehen. `f(a: 1, 2)` ist Fehler.
- **Keine Doppel-Belegung**: ein Slot per positional UND named ist Fehler.
- **Unbekannter Name** ist Fehler — du kannst dich nicht vertippen ohne dass der Compiler es merkt.
- **Pflicht-Slots** müssen weiterhin gesetzt sein (entweder positional oder per Name).

**Verfügbar bei**:

- `SUB`/`FUNCTION`-Aufrufen
- `NEW Klasse(...)` (an die `Init`-Methode)
- Methoden `obj.methode(name: ...)`, auch über eine Schnittstelle, in der
  eigenen Klasse und mit `SUPER`. Namen und Vorgaben kommen aus dem Typ,
  den `obj` beim Übersetzen hat -- bei `DIM z AS Zeichenbar` aus dem Kopf
  der Schnittstelle, auch wenn die Klasse dahinter ihre Parameter anders
  nennt (seit 2026.62)
- eingebauten Befehlen (`CIRCLE`, `MID$`, `GUI_BUTTON`, …). Die Namen stehen
  in der Signatur, die der Editor beim Tippen zeigt, und in den
  Befehlstabellen des Handbuchs:

```basic
SCREEN(320, 200, title: "Named arguments")
CIRCLE(x: 160, y: 100, r: 40, color: RGB(255, 120, 40))
PRINT MID$("Drachenhauch", start: 0, n: 7)
```

Bei eingebauten Befehlen gilt zusätzlich: Wer einen späteren optionalen
Parameter benennt, gibt die davor mit an, wenn sie keine Vorgabe haben —
`ARC(…, width: 3)` braucht auch `color`, und die Meldung sagt das. Das `$`
am Namen ist frei (`encoding:` wie `encoding$:`), und ein Name darf ein
Schlüsselwort sein (`to:`, `image:`, `new:`). Die Namen sind englisch und
überall gleich ([Befehlsnamen](builtins-namen.md#die-regeln), Regel 8).

**Nicht verfügbar bei**:

- Methoden, deren Objekt beim Übersetzen keinen bekannten Typ hat (`t[0]` aus
  einem `TUPLE`) -- die Meldung sagt das.
- dem Aufruf eines Wertes (FUNCREF, Lambda) und variadischen Funktionen.

### BYREF-Parameter (Multi-Return)

Mit `BYREF` wird ein Parameter **per Referenz** übergeben — die Funktion kann die Variable des Aufrufers ändern. Das ist GBs Lösung für Mehrfach-Rückgabewerte.

```basic
SUB swap(BYREF a AS INTEGER, BYREF b AS INTEGER)
    DIM tmp AS INTEGER
    tmp = a
    a = b
    b = tmp
END SUB

DIM x AS INTEGER
DIM y AS INTEGER
x = 1
y = 2
swap(x, y)
PRINT x, y       ' "2 1"
```

`BYREF` darf an einer beliebigen Stelle in der Parameterliste stehen und mit normalen Parametern gemischt werden. Eine `FUNCTION` mit `BYREF`-Parameter kann zusätzlich einen regulären Wert zurückgeben:

```basic
FUNCTION divmod(a AS INTEGER, b AS INTEGER, BYREF mod_out AS INTEGER) AS INTEGER
    mod_out = a MOD b
    RETURN a \ b
END FUNCTION

DIM r AS INTEGER
DIM q AS INTEGER
q = divmod(17, 5, r)
PRINT q, r       ' "3 2"
```

**Erlaubte Argumente** für `BYREF`-Parameter:
- einfache Variablen — `swap(x, y)`
- Array-Elemente — `inc(arr[3])`
- Klassen-/Struct-Felder — `setpos(player.x)`

**Nicht erlaubt**: Literale, Ausdrücke, Funktionsaufrufe — der Aufrufer braucht ja eine Stelle, an die zurückgeschrieben werden kann.

**Einschränkungen:**
- `BYREF` darf **nicht** mit einem Default-Wert kombiniert werden (was würde es heißen, eine Default-Variable per Referenz zu übergeben?).
- `BYREF` wird von `dhrt` unterstützt: der Compiler setzt an der Aufruf­stelle eine lvalue-Erfassung plus Post-Call-Write-Back (Copy-In/Copy-Out), die VM gibt die finalen Parameter­werte zurück. Das gilt für `SUB`/`FUNCTION` und für **Methoden**, deren Klasse beim Übersetzen feststeht (`DIM s AS Stapel` ... `s.fuellen(a, n)`, auch der Aufruf auf `Self`). Steht die Klasse erst zur Laufzeit fest (die Variable von `FOR EACH` über ein `TUPLE`, ein Wert ohne Typ), ist der Aufruf einer Methode mit `BYREF` ein Fehler mit dem Hinweis, das Objekt in einer Variablen mit Typ zu halten — still als `BYVAL` zu laufen hieße, die Änderung zu verlieren. Eine Überschreibung muss dieselben Parameter `BYREF` nehmen wie die Methode, die sie überschreibt. Über `FUNCREF` gibt es kein `BYREF`.

**Rekursion** funktioniert:

```basic
FUNCTION fib(n AS INTEGER) AS INTEGER
    IF n < 2 THEN
        RETURN n
    END IF
    RETURN fib(n - 1) + fib(n - 2)
END FUNCTION
```

**Wie tief?** Bis **1000** verschachtelte Aufrufe. Jeder DH-Aufruf belegt einen
Rahmen auf dem nativen Stack (~6,6 KB), und die Grenze richtet sich nach der
knappsten Plattform (Linux gibt dem Hauptthread 8 MB, wohin kein Linker-Flag
reicht) -- damit ein Programm sich ueberall gleich verhaelt statt auf einem
Rechner zu laufen und auf dem naechsten abzubrechen.

Wer die Grenze reisst, bekommt einen ganz normalen, mit `TRY`/`CATCH`
fangbaren Fehler:

```
spiel.dh:12: Laufzeitfehler: Maximale Aufruftiefe (1000) ueberschritten -- unendliche Rekursion?
```

Fuer die meisten Aufgaben reicht das weit. Wo es knapp wird -- ein rekursiver
Flood-Fill deckt so ein Feld bis rund 31x31 Kacheln ab -- schreibt man die
Rekursion in eine Schleife mit eigener Warteschlange um: statt sich selbst
aufzurufen, legt man die naechste Aufgabe in ein ARRAY und arbeitet es ab.

## Funktionen als Werte: FUNCREF und Lambdas

Eine Funktion ist auch ein Wert vom Typ `FUNCREF`. Drei Arten, einen zu
bekommen:

```basic
FUNCTION quadrat(x AS INTEGER) AS INTEGER
    RETURN x * x
END FUNCTION

DIM f AS FUNCREF
f = quadrat                       ' eine benannte Funktion (Name ohne Klammern)
f = spieler.tick                  ' eine Methode, an ihr Objekt gebunden
f = FUNCTION(x) x * x             ' ein Lambda
PRINT f(7)                        ' 49
```

Aufgerufen wird ein FUNCREF wie eine Funktion, auch direkt aus einem
Ausdruck: `aktionen[i]()`, `addiere(10)(5)`. Annehmen tun ihn `SORT(feld,
f)`, `ARRAY_MAP/FILTER/REDUCE/FIND`, `GUI_ON_CLICK` und die anderen
`GUI_ON_*`, `TIMER_AFTER/EVERY`, `TASK_START` und jeder eigene Parameter
`AS FUNCREF`.

Steht ein FUNCREF in einem Feld eines Objekts, ruft man es wie eine
Methode: `effekt.zug(t, dt)`; in einer Methode der eigenen Klasse genügt
`zug(t, dt)`, wie bei jedem Feld ohne `Self.`. Eine Methode desselben
Namens geht vor. Bis 2026.52 hieß das „Methode existiert nicht“, und das
Feld ließ sich nur über eine lokale Variable rufen.

### Lambdas

Die Schreibweise ist die von VB.NET:

```basic
DIM doppelt AS FUNCREF : doppelt = FUNCTION(x) x * 2
DIM mal AS FUNCREF : mal = FUNCTION(a AS INTEGER, b AS INTEGER) a * b
GUI_ON_CLICK(knopf, SUB() zaehler += 1)

DIM a AS ARRAY OF INTEGER : a = [5, 3, 9, 1]
SORT(a, FUNCTION(x, y) y - x)                         ' absteigend
DIM gross AS ARRAY OF INTEGER : gross = ARRAY_FILTER(a, FUNCTION(x) x > 3)
PRINT ARRAY_REDUCE(a, FUNCTION(summe, x) summe + x, 0) ' 18
```

- `FUNCTION(parameter) ausdruck` liefert den Wert des Ausdrucks,
  `SUB(parameter) anweisung` führt eine Anweisung aus. Beides steht in EINER
  Zeile -- für mehr schreibt man eine benannte FUNCTION/SUB.
- Ein Parameter ohne `AS` nimmt jeden Wert; mit `AS` wird geprüft wie bei
  jeder Funktion. Vorgabewerte, `BYREF` und `...` gibt es im Lambda nicht.
- **Lokale Variablen werden beim Anlegen kopiert.** Ein Lambda kann länger
  leben als der Aufruf, der es angelegt hat (ein Rückruf, ein Timer) --
  dann gibt es dessen Variablen nicht mehr:

  ```basic
  FUNCTION addierer(n AS INTEGER) AS FUNCREF
      RETURN FUNCTION(x) x + n      ' n wird hier kopiert
  END FUNCTION
  DIM plus5 AS FUNCREF : plus5 = addierer(5)
  PRINT plus5(1)                    ' 6
  ```

  Eine Zuweisung an eine kopierte Variable wäre nach außen wirkungslos und
  ist darum ein Übersetzungsfehler.
- **Globale Variablen sieht ein Lambda lebendig** -- ein Rückruf soll den
  Stand von JETZT zeigen. Die Folge: ein Lambda, das im Hauptprogramm in
  einer Schleife entsteht, sieht die Laufvariable mit ihrem LETZTEN Wert.
  Soll jedes seinen eigenen bekommen, legt man es in einer SUB an, die den
  Wert als Parameter bekommt (dort ist er lokal und wird kopiert).
- In einer Methode erreicht ein Lambda Felder und Methoden über `Self`
  (`FUNCTION(x) x * Self.faktor`); ein Feld ohne `Self.` ist ein Fehler --
  ein Lambda ist keine Methode.
- Kein `YIELD` im Lambda, und `TASK_START` nimmt nur Lambdas ohne Kopien
  (ein Auftrag läuft in einem eigenen Prozess).
- In einer `.dhform` steht kein Lambda als Rückruf: sein Name hängt an
  der Stelle im Quelltext.

## Coroutines: YIELD

Eine `FUNCTION` oder `SUB`, deren Body ein `YIELD` enthält, ist eine **Coroutine**. Ihr Aufruf führt den Body *nicht* aus, sondern liefert ein `COROUTINE`-Handle, das man schrittweise weitertreibt.

```basic
FUNCTION zaehler() AS INTEGER
    YIELD 1
    YIELD 2
    RETURN 99            ' Endwert (optional)
END FUNCTION

DIM c AS COROUTINE
c = zaehler()
PRINT CORO_RESUME(c)     ' 1
PRINT CORO_RESUME(c)     ' 2
PRINT CORO_RESUME(c)     ' 99  (jetzt beendet: CORO_DONE(c) = TRUE)
```

**Builtins:**

| Builtin | Wirkung |
|---|---|
| `CORO_RESUME(c)` | Fortsetzen bis zum nächsten `YIELD`; liefert den YIELD-Wert (oder den RETURN-Wert, wenn die Coroutine endet). |
| `CORO_SEND(c, value)` | Wie `CORO_RESUME`, aber der `YIELD`-Ausdruck im Body evaluiert zu `v`. |
| `CORO_DONE(c)` | `BOOLEAN` — ob die Coroutine beendet ist. |
| `CORO_RESULT(c)` | Finaler `RETURN`-Wert (wirft, wenn noch nicht beendet). |
| `CORO_CLOSE(c)` | Suspendierte Coroutine abbauen. |
| `ERROR_CODE$()` | im `CATCH`: der Code des Fehlers |
| `ERROR_LINE()` | im `CATCH`: die Zeile des Fehlers |
| `ERROR_MESSAGE$(text)` | eine gefangene Meldung in der Sprache der Laufzeit, um sie einem Menschen zu zeigen |
| `IS_NIL(v)` | `BOOLEAN` — ist der Wert `NIL`? |

**`YIELD` ist ein Ausdruck.** Als Statement (`YIELD v`) verwirft es den Sende-Wert; als Ausdruck liefert es den via `CORO_SEND` übergebenen Wert:

```basic
FUNCTION akkumulator() AS INTEGER
    DIM sum AS INTEGER
    sum = 0
    WHILE TRUE
        sum = sum + (YIELD sum)   ' gibt Summe ab, empfängt nächsten Summanden
    WEND
END FUNCTION

DIM acc AS COROUTINE
acc = akkumulator()
PRINT CORO_RESUME(acc)     ' 0  (Sende-Wert des ERSTEN Resume ist immer NIL)
PRINT CORO_SEND(acc, 10)   ' 10
PRINT CORO_SEND(acc, 5)    ' 15
CORO_CLOSE(acc)
```

**`FOR EACH` und Comprehensions** konsumieren eine Coroutine **eager** bis zum Ende (der `RETURN`-Wert ist nicht enthalten):

```basic
DIM total AS INTEGER
total = 0
FOR EACH n IN zaehler()
    total = total + n          ' 1 + 2 = 3 (RETURN 99 nicht dabei)
NEXT
```

Bei unendlichen Generatoren stattdessen manuell `CORO_RESUME`/`CORO_DONE`.

**Semantik & Einschränkungen:**
- `dhrt` suspendiert eine Coroutine via **Frame-Snapshot** (ip/locals/stack werden beim `YIELD` abgelegt und beim Resume restauriert) — kein OS-Thread, deterministisch, raylib-Main-Thread-sicher.
- **Kein Cross-Frame-`YIELD`:** ein Helfer mit `YIELD` ist selbst eine Coroutine; `YIELD` läuft also nie über einen normalen Funktionsaufruf hinweg. Als Anweisung aufgerufen (`warten(3)`) entsteht der Helfer nur und läuft nie -- dhrt warnt davor. Wer seine Schritte weitergeben will, hebt ihn auf und setzt ihn selbst fort: `DIM w AS COROUTINE : w = warten(3)`, dann `WHILE NOT CORO_DONE(w) : YIELD CORO_RESUME(w) : WEND`.
- In `FUNCTION ... AS T` werden `YIELD`- *und* `RETURN`-Werte auf `T` gecoerct. Eine `SUB`-Coroutine yieldet ohne Typ-Coercion.
- Ein manueller `WHILE NOT CORO_DONE(c)`-Loop bekommt beim letzten (beendenden) `CORO_RESUME` den `RETURN`-Wert. Gib dem Generator einen typisierten `RETURN`, damit die Zuweisung an eine typisierte Variable klappt — oder nutze `FOR EACH`.
- Funktioniert auch im Standalone-`.exe`-Export (gleiche `dhrt`-VM).

Vollständiges Beispiel: [examples/98_coroutines.dh](../examples/98_coroutines.dh).

## Comprehensions

Eine Comprehension baut aus einer Folge eine neue, in einer Zeile:

```basic
DIM werte AS ARRAY OF FLOAT
werte = [1.5, 2.5, 30.0]
DIM doppelt AS ARRAY OF FLOAT
doppelt = [w * 2 FOR w IN werte]            ' 3.0, 5.0, 60.0
DIM warm AS TUPLE
warm = [w FOR w IN werte WHERE w > 2]       ' (2.5, 30.0)
DIM buchstaben AS TUPLE
buchstaben = {c FOR c IN "banane"}          ' (b, a, n, e) -- jeder einmal
DIM preise AS MAP OF FLOAT
preise = {name: 1.5 FOR name IN ("Brot", "Milch")}
```

- `[ausdruck FOR x IN folge]` liefert ein TUPLE mit einem Wert je Element;
  `WHERE bedingung` lässt nur durch, was sie erfüllt. Die Folge darf ein
  Feld, ein Tupel, ein Text (Zeichen für Zeichen), eine MAP (die Schlüssel)
  oder eine Koroutine sein.
- An ein `ARRAY OF T` zugewiesen wird das Tupel zu einem Feld, wie ein
  Literal `[...]`: Ganzzahlen werden an FLOAT umgebaut, ein Wert, der nicht
  passt, bricht die Zuweisung ab. Bis 2026.52 hieß das „Erwartet ARRAY OF
  FLOAT, erhalten TUPLE“.
- Feld-Befehle, die nur lesen -- `ARRAY_SUM`, `ARRAY_AVG`, `ARRAY_MIN`,
  `ARRAY_MAX`, `ARRAY_INDEXOF`, `ARRAY_MAP`, `ARRAY_FILTER`, `ARRAY_REDUCE`,
  `ARRAY_FIND`, `ARRAY_COPY`, `JOIN$` --, nehmen eine Comprehension direkt:
  `ARRAY_AVG([w FOR w IN werte WHERE w > 0])`. Befehle, die ein Feld
  verändern (`SORT`, `ARRAY_PUSH` ...), brauchen ein echtes Feld.
- `{ausdruck FOR x IN folge}` ist eine Menge: jeder Wert nur einmal, in der
  Reihenfolge, in der er zuerst vorkam (ein TUPLE).
- `{schluessel: wert FOR x IN folge}` baut eine MAP; der Schlüssel ist ein
  Text.

## Arrays

Eindimensional:

```basic
DIM zahlen[10] AS INTEGER         ' 10 Elemente, alle 0
zahlen[0] = 42
zahlen[9] = 99

DIM i AS INTEGER
FOR i = 0 TO LEN(zahlen) - 1
    PRINT zahlen[i]
NEXT
```

Mehrdimensional:

```basic
DIM brett[8, 8] AS INTEGER       ' Schachbrett
brett[0, 0] = 1
brett[7, 7] = 1

' Anzahl Dimensionen und Größe pro Dimension:
PRINT DIMCOUNT(brett)             ' 2
PRINT DIMSIZE(brett, 0)           ' 8
PRINT DIMSIZE(brett, 1)           ' 8
```

**Eigene Untergrenze:** `[von TO bis]` statt der Größe -- dann zählt das Feld
ab `von`. Die Grenzen dürfen Ausdrücke sein, `[1 TO 0]` ist ein leeres Feld.
`LBOUND(feld [, dimension])` und `UBOUND(feld [, dimension])` nennen den
kleinsten und größten Index (Dimension ab 1, ohne Angabe die erste):

```basic
DIM tage[1 TO 31] AS INTEGER      ' 31 Plätze, tage[1] bis tage[31]
DIM feld[-10 TO 10, -10 TO 10] AS INTEGER
DIM gemischt[5, 1 TO 3] AS STRING ' erste Dimension ab 0, zweite ab 1

DIM i AS INTEGER
FOR i = LBOUND(tage) TO UBOUND(tage)
    tage[i] = i
NEXT
PRINT LBOUND(feld, 2), UBOUND(feld, 2)   ' -10  10
```

Die Grenzen gehören zum **Feld**, nicht zur Variable: sie reisen mit, wenn das
Feld an ein Unterprogramm geht, zurückgegeben oder mit `b = a` weitergereicht
wird. `a = [1, 2, 3]` dagegen setzt ein neues Feld ein, und das beginnt bei 0.
Befehle, die eine Stelle nennen oder liefern (`ARRAY_INSERT`,
`ARRAY_REMOVE_AT`, `ARRAY_INDEXOF`, `ARRAY_FIND`, Slicing), zählen in den
Indizes des Feldes; „nicht gefunden" ist dann `LBOUND(feld) - 1` -- vergleiche
mit `LBOUND`, nicht mit 0. `ARRAY_MAP` und `ARRAY_COPY` behalten die Grenzen,
`PRINT feld` zeigt sie (`<ARRAY[1 TO 31] OF INTEGER>`), der Debugger zählt die
Plätze ab `LBOUND`, und `dhrt --check` warnt bei einem festen Index außerhalb
fester Grenzen (`tage[0]`). Für Felder von `STRUCT … LAYOUT C` gibt es keine
eigene Untergrenze (sie liegen wie in C).

**Als Feld einer Klasse oder eines STRUCTs** muss die Größe beim Übersetzen
feststehen: eine Zahl, eine globale `CONST` oder eine Rechnung daraus. Eine
Größe, die erst zur Laufzeit bekannt ist, bekommt ein Feld ohne Größe, das in
`Init` mit `ARRAY_PUSH` wächst:

```basic
CONST STIMMEN = 4

CLASS Mischer
    DIM pegel[STIMMEN] AS FLOAT          ' feste Größe, auch [1 TO STIMMEN]
    DIM verlauf[STIMMEN * 2, 16] AS FLOAT
    DIM namen AS ARRAY OF STRING         ' wächst mit ARRAY_PUSH
END CLASS
```

Array von externen Typen (z.B. SPRITE) ist möglich; Default-Wert ist `NIL`:

```basic
DIM coins[5] AS SPRITE
DIM i AS INTEGER
FOR i = 0 TO 4
    coins[i] = SPRITE_NEW(coin_img, 8, 8)
NEXT
```

> **Arrays werden per Referenz übergeben.** Übergibt man ein Array an eine
> `SUB`/`FUNCTION`, teilen sich Aufrufer und Aufgerufener denselben Speicher —
> Änderungen im Unterprogramm wirken auf das Original (genau das nutzen die
> `ARRAY_PUSH`/`SORT`/… und eigene In-Place-Routinen). Wer eine **eigene Kopie**
> braucht, ruft `ARRAY_COPY(arr)`.
>
> Dasselbe gilt für die **Rückgabe**: ein Feld, ein Objekt und ein Struct
> kommen als Verweis zurück. Ein Index oder Feld geht darum direkt auf dem
> Ergebnis eines Aufrufs (`teile(s)[2]`, `held().hp`), lesend wie
> schreibend -- `held().hp = 0` ändert das Objekt, das `held` geliefert hat.
> Nur `+=`, `-=`, `++` ... gehen dort nicht: der Aufruf liefe zweimal.
>
> **Index-Zugriff ist streng, Slicing klemmt.** Ein direkter Index außerhalb der
> Grenzen wirft einen Laufzeitfehler (`Index 5 ausserhalb [0..2]`). Ein **Slice**
> dagegen wird still auf die gültigen Grenzen geklemmt, an beiden Enden:
> `arr[0:99]` und `arr[-5:99]` auf ein 3er-Array liefern ohne Fehler 3
> Elemente. (Slicing gibt es nur für 1D-Arrays.) Ein Slice und `ARRAY_FILTER`
> liefern ein **neues** Feld ab 0 -- seine Plätze entsprechen nicht denen der
> Quelle; `ARRAY_MAP` und `ARRAY_COPY` behalten die Untergrenze.

**Der Elementtyp gilt auch bei der Zuweisung.** Ein `ARRAY OF INTEGER` landet
nicht in einem `ARRAY OF STRING` — bei Variablen, Parametern und Rückgabewerten
gleichermaßen:

```basic
DIM zahlen AS ARRAY OF INTEGER
zahlen = [1, 2, 3]
DIM texte AS ARRAY OF STRING
texte = zahlen        ' Fehler: Erwartet ARRAY OF STRING, erhalten ARRAY OF INTEGER
```

Drei Fälle bleiben ausdrücklich erlaubt:

- Ein **leeres Literal** `[]` hat noch keinen Elementtyp und bekommt den des
  Ziels — `DIM namen AS ARRAY OF STRING : namen = []` bleibt ein
  `ARRAY OF STRING`.
- Ein **`ARRAY OF ANY`** darf man einem engeren Ziel geben. Es kann jeden Wert
  enthalten; das Einengen ist eine bewusste Entscheidung, der Schreibzugriff
  prüft danach wieder.
- Ein **frisches Ganzzahl-Literal** an einem FLOAT-Ziel wird umgebaut:
  `DIM w AS ARRAY OF FLOAT : w = [1, 2, 3]` ergibt ein echtes FLOAT-Array.
  Ein **vorhandenes** `ARRAY OF INTEGER` dagegen nicht — sein bisheriger Name
  zeigt ja weiter auf dieselben Zellen, und die können nicht zugleich INTEGER
  und FLOAT sein. Wer die Werte als FLOAT braucht, kopiert sie.

**Ohne Größe ist ein Feld leer und wächst.** `DIM a AS ARRAY OF INTEGER`
ergibt ein Feld mit 0 Elementen (bis 2026-09-21 war es NIL, und das erste
`ARRAY_PUSH` meldete „erwartet ARRAY"). Zwei Felder verbindet `+` zu einem
neuen — mit gleichem Elementtyp, oder INTEGER mit FLOAT:

```basic
DIM teile AS ARRAY OF STRING
ARRAY_PUSH(teile, "Kopf")
teile = teile + ["Arm", "Bein"]
PRINT LEN(teile)                  ' 3
```

## Maps

Schlüssel sind immer STRINGs, Werte können beliebigen Typ haben.

Eine Map lässt sich als **Literal** hinschreiben — das Gegenstück zum
Array-Literal `[1, 2, 3]`:

```basic
DIM punkte AS MAP OF INTEGER
punkte = {"Anna": 95, "Bert": 78}

DIM leer AS MAP OF STRING
leer = {}                              ' die leere Map
```

Schlüssel und Wert sind volle Ausdrücke (`{"x" + STR$(n): n * 10}`), ein
nachgestelltes Komma ist erlaubt. Nicht zu verwechseln mit der
Dict-Comprehension `{k: v FOR x IN ...}` — dort steht ein `FOR` in der
Klammer.

Über eine Map läuft `FOR EACH` in zwei Formen:

```basic
FOR EACH name IN punkte                ' nur die Schlüssel
    PRINT name
NEXT

FOR EACH name, wert IN punkte          ' Schlüssel UND Wert
    PRINT name; ": "; wert
NEXT
```

Die Zwei-Variablen-Form nimmt auch jede andere Folge von Paaren
(`FOR EACH a, b IN (("x", 9), ("y", 8))`).

Die einzelnen Befehle:

```basic
MAPPUT(punkte, "Anna", 95)
MAPPUT(punkte, "Bert", 78)

PRINT MAPGET(punkte, "Anna")           ' 95
PRINT MAPGETOR(punkte, "Eve", 0)       ' 0 (default)

IF MAPHAS(punkte, "Anna") THEN
    MAPREMOVE(punkte, "Anna")
END IF

PRINT MAPSIZE(punkte)                  ' 1
```

Kürzer mit eckigen Klammern — gleichwertig zu `MAPPUT`/`MAPGET`, samt
derselben Typprüfung; ein fehlender Schlüssel ist beim Lesen ein Fehler
(`MAPGETOR` liefert stattdessen einen Vorgabewert):

```basic
punkte["Eve"] = 60
punkte["Eve"] += 5
PRINT punkte["Eve"]; LEN(punkte)       ' LEN zählt die Einträge
```

Mehr unter [Standard-Built-ins → Maps](builtins-core.md#maps).

## Klassen und Strukturen

**Klasse:**

```basic
CLASS Player
    DIM x, y AS FLOAT
    DIM hp AS INTEGER

    SUB Init(start_x AS FLOAT, start_y AS FLOAT)
        x = start_x
        y = start_y
        hp = 100
    END SUB

    SUB MoveBy(dx AS FLOAT, dy AS FLOAT)
        x = x + dx
        y = y + dy
    END SUB

    FUNCTION IsAlive() AS BOOLEAN
        RETURN hp > 0
    END FUNCTION
END CLASS
```

Verwendung:

```basic
DIM p AS Player
p = NEW Player(100.0, 50.0)        ' ruft Init auf
p.MoveBy(10.0, 5.0)
PRINT p.x, p.y                     ' 110.0  55.0
IF p.IsAlive() THEN PRINT "noch da"
```

**Methoden-Bodies sehen Felder direkt** — kein `Self.`-Präfix nötig. Das `x = start_x` in `Init` setzt automatisch das Klassen-Feld `x`, `start_x` ist ein Parameter. Drachenhauch löst Namens-Lookups in Methoden so auf: erst lokale Variablen / Parameter, dann Klassen-Felder, dann globale Variablen.

**Methoden rufen sich gegenseitig auf — implizit:**

```basic
CLASS Counter
    DIM v AS INTEGER

    SUB Init()
        v = 0
        Reset()                ' Methode der eigenen Klasse, ohne Self.
    END SUB

    SUB Reset()
        v = 0
    END SUB
END CLASS
```

Innerhalb einer Methode wird ein Identifier-Aufruf wie `Reset()` zuerst in der eigenen Klasse (und Superklassen) gesucht. Findet sich eine Methode, wird sie als `Self.Reset()` aufgerufen. Wenn keine passt, fällt die Auflösung auf globale Funktionen zurück. Methoden gewinnen also gegen gleichnamige globale Funktionen — wie in den meisten OOP-Sprachen.

**`Self`** als Identifier liefert die aktuelle Instanz:

```basic
CLASS Box
    DIM v AS INTEGER

    FUNCTION Triple() AS INTEGER
        RETURN Self.v * 3      ' Self ist diese Instanz
    END FUNCTION

    SUB GiveTo(other AS Container)
        other.Add(Self)        ' Self als Argument an andere Methode
    END SUB
END CLASS
```

**Vererbung mit `EXTENDS`:**

```basic
CLASS Hero EXTENDS Player
    DIM weapon AS STRING

    SUB Init(start_x AS FLOAT, start_y AS FLOAT, w AS STRING)
        SUPER.Init(start_x, start_y)   ' die Init der Elternklasse
        hp = 150                       ' und danach das Eigene
        weapon = w
    END SUB
END CLASS
```

**`SUPER.Methode(...)`** ruft die Fassung der **Elternklasse** — auch dann,
wenn die eigene Klasse sie überschreibt:

```basic
CLASS Hero EXTENDS Player
    FUNCTION Beschreibung() AS STRING
        RETURN SUPER.Beschreibung() + " mit " + weapon
    END FUNCTION
END CLASS
```

Die Suche beginnt bei der Elternklasse *der Stelle im Quelltext*, nicht bei der
Klasse des Objekts. Deshalb funktioniert es auch über mehrere Ebenen: jede
Ebene fragt ihre eigene Elternklasse, statt sich im Kreis selbst aufzurufen.
Überspringt eine Zwischenklasse die Methode, wird weiter oben gesucht.

`SUPER` ist **kein** reserviertes Wort — eine Variable dieses Namens bleibt
erlaubt.

**`ABSTRACT`: eine Methode ankündigen, ohne sie zu schreiben**

```basic
CLASS Form
    ABSTRACT FUNCTION Flaeche() AS FLOAT
    ABSTRACT SUB Zeichne()

    FUNCTION Zeige() AS STRING          ' darf sie trotzdem benutzen
        RETURN "Flaeche: " + STR$(Flaeche())
    END FUNCTION
END CLASS
```

Eine angekündigte Methode hat keinen Rumpf und kein `END SUB`/`END FUNCTION`.
Wer eine Klasse mit noch offenen Ankündigungen mit `NEW` erzeugen will, bekommt
einen **Fehler beim Übersetzen** — nicht erst zur Laufzeit:

```
NEW FORM: die Klasse kuendigt eine Methode an, ohne sie auszufuellen (zeichne).
```

So lässt sich eine Basisklasse schreiben, die mit Methoden arbeitet, die es bei
ihr noch gar nicht gibt — `Zeige()` oben ruft `Flaeche()`, und zur Laufzeit
landet das bei der Unterklasse, die sie ausgefüllt hat.

`ABSTRACT` ist ebenfalls kein reserviertes Wort.

**Der Typ einer Klasse gilt.** Eine Variable, ein Parameter, ein Feld, ein
Feldelement (`ARRAY OF Tier`), ein MAP-Wert oder eine Rückgabe vom Typ
`Tier` nimmt `NIL` und Instanzen von `Tier` oder einer Unterklasse — sonst
nichts. Ein `Auto` oder die Zahl 5 an dieser Stelle bricht dort ab, wo sie
hineinkommen soll, nicht erst beim nächsten Methodenaufruf:

```
spiel.dh:12: Laufzeitfehler: Zuweisung an 't': Erwartet TIER (oder eine Unterklasse), erhalten AUTO
```

Herunter (`DIM h AS Hund : h = einTier`) geht, wenn in `einTier` wirklich
ein Hund steckt; das entscheidet die Laufzeit. Bis Fassung 2026.33 reichte
die Laufzeit Klassen ungeprüft durch.

Alle Elemente einer Unterklasse aus einem Feld holt `ARRAY_OF_TYPE(feld,
Typ)`. Rechts steht ein Typname wie bei `IS`, und das Ergebnis ist ein
`ARRAY OF Typ` -- es passt also auch dort, wo das Feld selbst nur
`ARRAY OF Tier` ist:

```basic
CLASS Tier
END CLASS
CLASS Hund EXTENDS Tier
END CLASS
CLASS Katze EXTENDS Tier
END CLASS

DIM alle AS ARRAY OF Tier
alle = [NEW Hund(), NEW Katze(), NEW Hund()]
DIM hunde AS ARRAY OF Hund
hunde = ARRAY_OF_TYPE(alle, Hund)
PRINT LEN(hunde)
```

Das Ergebnis ist 2.

**Felder behalten ihren Elementtyp.** Ein Feld weiß zur Laufzeit, was es
enthält, und prüft jeden Schreibzugriff selbst. Daraus folgt:

* Ein Feld von Hunden passt an ein `ARRAY OF Tier`. Über den neuen Namen
  kommt trotzdem keine Katze hinein, das Feld bleibt eines von Hunden.
* Ein Feld von Tieren an ein `ARRAY OF Hund` geht nur, wenn wirklich
  Hunde darin stehen.
* Ein Literal mit Objekten (`[NEW Hund(), NEW Hund()]`) wird beim
  Zuweisen Element für Element geprüft und nimmt dann den Elementtyp des
  Ziels an. Bis Fassung 2026.33 ging `h = [NEW Katze()]` an ein
  `ARRAY OF Hund` ungeprüft durch.
* Hängt dasselbe Feld außerdem unter einem Namen `AS ARRAY OF ANY`, bleibt
  es ein Feld ohne Typ: Die Elemente werden beim Zuweisen an das
  `ARRAY OF Hund` geprüft, über den ANY-Namen kommt danach aber weiter
  alles hinein. Wer ein Feld von Hunden will, legt es gleich so an oder holt
  die Hunde mit `ARRAY_OF_TYPE` heraus.

`--check` warnt, wo ein Feld nie passen kann, etwa ein `ARRAY OF Hund` an
ein `ARRAY OF Katze` oder ein `ARRAY OF STRING` an ein `ARRAY OF INTEGER`.

Für eine **MAP** gilt dasselbe mit ihren Werten: Eine `MAP OF STRING` passt
nicht an eine `MAP OF INTEGER`, ein Literal mit Objekten wird Wert für Wert
geprüft, und eine MAP einer Unterklasse passt an eine MAP der Vorfahrin. Ein
Literal hat nur dann einen Werttyp, wenn alle Werte dieselbe Art haben
(`{"a": 1, "b": "x"}` hat keinen). Bis Fassung 2026.34 prüfte die Laufzeit
die Zuweisung einer ganzen MAP gar nicht.

`--check` kennt dabei auch die Rückgaben eigener Funktionen und Methoden:
`k = hunde()` an ein `ARRAY OF Katze` warnt, wenn `hunde` als
`FUNCTION … AS ARRAY OF Hund` angesagt ist.

**STRUCT** ist ein leichtgewichtiges Daten-Klassen-Substitut, das automatisch instanziert wird (kein `NEW` nötig):

```basic
STRUCT Punkt
    DIM x AS FLOAT
    DIM y AS FLOAT
END STRUCT

DIM p AS Punkt
p.x = 10.0
p.y = 20.0
PRINT p.x, p.y
```

Innerhalb einer Methode greift man auf eigene Felder einfach per Name zu (kein `this.` oder `self.`).

**`STRUCT name LAYOUT C`** ist etwas anderes: ein Stück Speicher mit Feldern
an festen Stellen, wie ein C-Compiler sie legt -- für fremde Bibliotheken und
Dateiformate. Die Felder tragen Typwörter wie `LONG`, `USHORT` oder
`TEXT * 16`, die Variable ist ein `BUFFER`. Mehr in
[Fremde Bibliotheken](ffi.md#struct-lage).

## Schnittstellen: INTERFACE und IMPLEMENTS

Eine Schnittstelle ist ein Vertrag: „Wer `Zeichenbar` ist, hat
`zeichnen(cr)` und `treffer(x, y)`.“ Eine Klasse sagt den Vertrag mit
`IMPLEMENTS` zu, erbt dabei aber nichts. So kann eine Klasse mehrere
Verträge erfüllen, obwohl sie nur eine Elternklasse hat, und Objekte ganz
verschiedener Klassen stehen in einem Feld:

```basic
INTERFACE Zeichenbar
    SUB zeichnen(cr AS INTEGER)
    FUNCTION treffer(x AS FLOAT, y AS FLOAT) AS BOOLEAN
END INTERFACE

CLASS Kreis IMPLEMENTS Zeichenbar
    DIM r AS FLOAT
    SUB Init(r AS FLOAT)
        Self.r = r
    END SUB
    SUB zeichnen(cr AS INTEGER)
        PRINT "Kreis "; r
    END SUB
    FUNCTION treffer(x AS FLOAT, y AS FLOAT) AS BOOLEAN
        RETURN x * x + y * y <= r * r
    END FUNCTION
END CLASS

CLASS Beschriftung IMPLEMENTS Zeichenbar
    SUB zeichnen(cr AS INTEGER)
        PRINT "Text"
    END SUB
    FUNCTION treffer(x AS FLOAT, y AS FLOAT) AS BOOLEAN
        RETURN FALSE
    END FUNCTION
END CLASS

DIM auswahl AS ARRAY OF Zeichenbar
auswahl = [NEW Kreis(2.0), NEW Beschriftung()]
DIM z AS Zeichenbar
FOR EACH z IN auswahl
    z.zeichnen(0)
    PRINT z.treffer(1.0, 1.0); " "; TYPEOF(z); " "; z IS Zeichenbar
NEXT
```

Die Regeln:

* **In einer Schnittstelle stehen nur Köpfe:** `SUB`, `FUNCTION`,
  `PROPERTY GET`/`SET` -- ohne Rumpf und ohne `END SUB`. Keine Felder,
  kein `Init`, keine Operatoren, keine Konstanten.
* **Zugeordnet wird über den Namen,** und die **Form muss genau stimmen:**
  Zahl und Typen der Parameter, `BYREF`, `SUB` oder `FUNCTION` und der
  Rückgabetyp. Die Parameternamen dürfen abweichen. Geerbte Methoden
  zählen mit. Was fehlt oder nicht passt, ist ein Fehler beim Übersetzen:

  ```
  spiel.dh:12: Compile-Fehler: WIDERSTAND sagt ZEICHENBAR zu, aber treffer fehlt -- verlangt: FUNCTION treffer(x AS FLOAT, y AS FLOAT) AS BOOLEAN
  spiel.dh:12: Compile-Fehler: WIDERSTAND.zeichnen passt nicht zu ZEICHENBAR -- verlangt: SUB zeichnen(cr AS INTEGER), steht da: SUB zeichnen(cr AS FLOAT)
  ```

* **Erst `EXTENDS`, dann `IMPLEMENTS`,** mehrere durch Komma:
  `CLASS Kreis EXTENDS Form IMPLEMENTS Zeichenbar, Speicherbar`.
  Unterklassen erben die Zusagen ihrer Eltern.
* Eine Klasse mit offenem `ABSTRACT` darf einen Teil des Vertrags ihren
  Unterklassen überlassen; geprüft wird dann jede fertige Unterklasse.
* **Schnittstellen erben** mit `EXTENDS`, auch von mehreren
  (`INTERFACE Element EXTENDS Zeichenbar, Speicherbar`). Derselbe Name in
  verschiedener Form ist ein Fehler.
* **Als Typ** steht eine Schnittstelle überall, wo eine Klasse stehen darf:
  Variable, Parameter, Rückgabe, Feld, `ARRAY OF`, `MAP OF`. Hinein kommt
  `NIL` oder ein Objekt einer Klasse, die sie zusagt -- dieselbe Methode zu
  haben, reicht nicht:

  ```
  spiel.dh:30: Laufzeitfehler: Zuweisung an 'z': erwartet ZEICHENBAR (eine Klasse mit IMPLEMENTS ZEICHENBAR), erhalten DRAHT
  ```

* **Über eine Schnittstelle** sind nur ihre Mitglieder erreichbar
  (`z.farbe` ist ein Fehler, auch wenn jede Klasse ein Feld `farbe` hat).
  `BYREF` und `PROPERTY` gehen, `z.zeichnen` ohne Klammern ist eine
  gebundene Methode. Benannte Argumente nehmen die Parameternamen der
  Schnittstelle: `z.zeichnen(cr: 2)`.
* `x IS Zeichenbar` fragt die Zusage ab; `TYPEOF` bleibt der Klassenname.
  `NEW Zeichenbar()` gibt es nicht -- eine Schnittstelle ist kein Bauplan.
* `INTERFACE` und `IMPLEMENTS` sind wie `ABSTRACT` **keine** reservierten
  Wörter: eine Variable `interface` bleibt erlaubt.

Schnittstellen und eine abstrakte Basisklasse lösen oft dieselbe Aufgabe.
Die Basisklasse bringt Felder und fertige Methoden mit; die Schnittstelle
passt, wenn die Klassen sonst nichts gemeinsam haben oder schon eine andere
Elternklasse haben. Ein ausführliches Beispiel steht in
`examples/227_schnittstellen.dh`.

## Try / Catch / Throw

```basic
TRY
    DIM s AS STRING
    s = JSON_GET_STRING(handle, "user.name")
    PRINT s
CATCH e
    PRINT "Fehler: ", e
END TRY
```

`THROW <wert>` löst eine Exception aus (Wert ist immer STRING):

```basic
SUB pruefen(score AS INTEGER)
    IF score < 0 THEN
        THROW "Negativer Score nicht erlaubt"
    END IF
END SUB

TRY
    pruefen(-1)
CATCH e
    PRINT e
END TRY
```

Die Catch-Variable ist optional (`CATCH` ohne Name), wenn man den Wert nicht braucht.

### FINALLY — aufräumen, egal wie man herauskommt

Ein `FINALLY`-Zweig läuft **immer**: nach einem sauberen Durchlauf, nach einem
gefangenen Fehler, bei einem Fehler, der weitergereicht wird — und auch, wenn
der Block per `RETURN`, `BREAK` oder `CONTINUE` verlassen wird.

```basic
DIM f AS FILE
f = OPENFILE("daten.txt", "r")
TRY
    verarbeite(READALL$(f))
CATCH e
    PRINT "Fehler: " + e
FINALLY
    CLOSEFILE(f)        ' passiert in JEDEM Fall
END TRY
```

`CATCH` und `FINALLY` sind einzeln optional, aber mindestens eines muss da
sein. **`TRY ... FINALLY ... END TRY` ohne `CATCH` fängt nichts** — es räumt
nur auf, und der Fehler läuft danach weiter nach außen. Das ist meistens genau
das Gewollte: aufräumen will man immer, entscheiden nur an einer Stelle.

Bei ineinander liegenden `TRY`-Blöcken laufen die `FINALLY`-Zweige von innen
nach außen.

> **Der Rückgabewert wird vor dem `FINALLY` berechnet.** `RETURN x` liefert das
> `x` von diesem Augenblick — was der `FINALLY`-Zweig danach mit der Variablen
> anstellt, ändert den zurückgegebenen Wert nicht mehr.

> **`TRY ... END TRY` ganz ohne `CATCH` und ohne `FINALLY`** verschluckt einen
> Fehler stillschweigend. Das war schon immer so und bleibt so — aber es ist
> selten das, was man will. Darum warnt der Übersetzer dabei; wer einen
> Fehler wirklich schlucken will, schreibt ein leeres `CATCH`.

### Fehler-Code: entscheiden, ohne Texte zu vergleichen

`THROW` nimmt wahlweise einen Code vor der Meldung. Der Code ist das, worauf
man reagiert; die Meldung ist das, was man dem Benutzer zeigt:

```basic
THROW "NETZ", "Server antwortet nicht"
```

Im `CATCH` liefert `ERROR_CODE$()` den Code und `ERROR_LINE()` die Zeile, in
der der Fehler entstand:

```basic
TRY
    hole_daten()
CATCH e
    SELECT CASE ERROR_CODE$()
        CASE "NETZ"
            PRINT "Später nochmal versuchen"
        CASE "DATEI"
            PRINT "Vorgabe benutzen"
        CASE ELSE
            PRINT f"Unerwartet in Zeile {ERROR_LINE()}: {e}"
    END SELECT
END TRY
```

Was in `e` steht, ist immer deutsch, auch wenn die Laufzeit englisch
spricht: ein Programm, das die Meldung vergleicht, verhält sich so überall
gleich. Wer sie einem Menschen zeigt, nimmt `ERROR_MESSAGE$(e)` -- das ist
die Meldung, wie die Laufzeit sie selbst ausgäbe.

Ein eingebauter Laufzeitfehler (Division durch null, Index außerhalb, …) hat
den Code `""` — nur ein `THROW` mit zwei Werten setzt einen. Beide Angaben
überstehen ein dazwischenliegendes `FINALLY`.

## Import

**Quellcode-Modul** (eine andere `.dh`-Datei einbinden):

```basic
IMPORT "mathlib.dh"

PRINT Distance(0.0, 0.0, 3.0, 4.0)    ' 5.0 - aus mathlib.dh
```

`IMPORT` ist textuelles Inkludieren — der Code aus `mathlib.dh` wird Teil des aktuellen Programms. Mehrfaches Importieren derselben Datei wird ignoriert (kein Endlos-Cycle).

### Wo gesucht wird

1. **Neben der importierenden Datei.** Die eigene Kopie eines Projekts
   gewinnt immer — wer eine Datei danebenlegt, will genau die.
2. **`pakete/` von dort aus nach oben** — die Pakete des Projekts, die
   `dhrt paket hole` ablegt (siehe [Pakete](pakete.md)). Braucht ein Paket
   selbst ein Paket, liegt das in seinem eigenen `pakete/` und wird zuerst
   gefunden.
3. **Jeder Ordner aus `DHRT_PATH`**, in der angegebenen Reihenfolge (wie
   `PATH` und `PYTHONPATH`; Trenner ist `;` unter Windows, sonst `:`).
4. **`<Benutzerordner>/.drachenhauch/bibliothek`** — der Ort für Dinge, die
   auf diesem Rechner allen Projekten zur Verfügung stehen sollen. Er
   entsteht nicht von selbst; wer ihn anlegt, hat ihn gemeint.

```bash
set DHRT_PATH=D:\dh-bibliothek          &:: Windows
export DHRT_PATH=~/dh-bibliothek         # macOS/Linux
```

Wird die Datei nirgends gefunden, nennt die Meldung **alle** durchsuchten
Orte — sonst rät man, warum sie fehlt.

**Eingebaute Module bleiben eingebaut.** `IMPORT "json"` nimmt immer das
Modul, auch wenn irgendwo im Suchpfad eine Datei namens `json` liegt. Ohne
diese Ausnahme könnte eine einzelne Datei in einem geteilten Ordner das
Verhalten *jedes* Programms auf dem Rechner ändern.

Die Suche gilt für den ganzen Weg: eine Bibliothek darf ihrerseits
importieren, und zwar relativ zu **sich** — nicht zum Hauptprogramm.
`AS`-Namensräume, `PRIVATE` und Klassen (siehe unten) funktionieren aus dem
Suchpfad genauso wie von nebenan.

### Namensraum: `IMPORT "datei.dh" AS name`

Ohne `AS` landen alle Namen der importierten Datei im selben flachen Raum wie
dein eigener Code — zwei Bibliotheken mit je einer Funktion `Init` lassen sich
so nicht zusammen benutzen. Mit `AS` bekommt die Datei einen eigenen Raum:

```basic
IMPORT "mathe.dh" AS mathe

PRINT mathe.Quadrat(5)      ' 25
PRINT mathe.FAKTOR          ' eine CONST aus mathe.dh
```

Innerhalb von `mathe.dh` ändert sich nichts: dort heisst `Quadrat` weiterhin
`Quadrat`, auch wenn eine andere Funktion derselben Datei sie aufruft.

**Ein Namensraum sieht die Globals deines Hauptprogramms nicht.** Das ist der
eigentliche Gewinn — die Datei hängt nicht mehr davon ab, welche Variablen du
zufällig oben deklariert hast:

```basic
' g.dh
FUNCTION LiestGlobal() AS INTEGER
    RETURN punkte          ' Fehler, wenn g.dh mit AS importiert wird
END FUNCTION
```

Reiche den Wert als Parameter herein oder deklariere ihn in der Datei selbst.
Die Felder einer Klasse sind davon nicht betroffen: in einer Methode meint ein
nacktes `e` das Feld (auch ein geerbtes), selbst wenn das Hauptprogramm oder
die Datei ebenfalls ein `e` hat.
Ohne `AS` bleibt der alte, flache Zugriff erlaubt — bestehende Programme
ändern sich nicht.

**`PRIVATE`** versteckt einen Namen im Namensraum. Öffentlich ist die Vorgabe:

```basic
' p.dh
PRIVATE CONST GEHEIM AS INTEGER = 42

PRIVATE FUNCTION Intern(x AS INTEGER) AS INTEGER
    RETURN x + GEHEIM
END FUNCTION

FUNCTION Offen(x AS INTEGER) AS INTEGER
    RETURN Intern(x)       ' innen erlaubt
END FUNCTION
```

`p.Offen(1)` liefert `43`; `p.Intern(1)` meldet, dass der Name PRIVATE ist.
`PRIVATE` steht vor `SUB`, `FUNCTION`, `DIM` oder `CONST`. In einer Datei ohne
`AS` ist es ein wirkungsloser Marker.

**Klassen und Structs** gehen ebenfalls über den Namensraum — als Typ und
hinter `NEW`:

```basic
IMPORT "mathe.dh" AS mathe

DIM p AS mathe.Punkt
p = NEW mathe.Punkt()
p.x = 7
```

Damit dürfen beide Dateien eine Klasse `Punkt` haben. `ARRAY OF mathe.Punkt`
und `MAP OF mathe.Punkt` funktionieren ebenso. Innerhalb von `mathe.dh` heisst
die Klasse weiterhin schlicht `Punkt`.

**ENUMs** ebenso — mit zwei Punkten hintereinander:

```basic
IMPORT "mathe.dh" AS mathe

DIM f AS mathe.Farbe
f = mathe.Farbe.ROT
```

Als Typ ist ein ENUM ein `INTEGER`, wie ein flaches ENUM auch. Damit können
beide Dateien ein `Farbe` haben, ohne sich in die Quere zu kommen.

**Ein Namensraum aus mehreren Dateien:** Dateien, die mit demselben Namen
eingebunden werden, bilden EINEN Namensraum und sehen einander. So lässt sich
eine Bibliothek in Teile zerlegen und über eine Sammeldatei einbinden:

```basic
' kern/kern.dh -- die Sammeldatei
IMPORT "muster.dh" AS kern
IMPORT "ebene.dh" AS kern
IMPORT "pxs.dh" AS kern

' main.dh
IMPORT "kern/kern.dh" AS kern
DIM m AS kern.Muster
m = kern.pxsLaden("herz.pxs")
```

Was eine Datei des Namensraums **ohne** `AS` einbindet, gehört nicht dazu —
es bleibt draußen, wie jeder flache Import. `kern.Name` meldet dann, in welcher
Datei der Name steht und dass dort `IMPORT "datei.dh" AS kern` fehlt.

**Nicht zu verwechseln** mit `AS` an einem eingebauten Modul: `IMPORT "json" AS
j` ersetzt dort das Präfix (`J_PARSE` statt `JSON_PARSE`). Für `.dh`-Dateien
gilt der Punkt, wie oben.

**Built-in-Modul:** ohne `.dh`-Endung wird ein internes Modul geladen.

```basic
IMPORT "json"
IMPORT "sprite"
IMPORT "camera"
```

Liste aller Module: siehe [README](README.md#module).

Ein eigenes `json.dh` nimmt man mit Endung: `IMPORT "json.dh"`. Ohne Endung
gilt immer das eingebaute Modul (siehe oben).

### Wahlweise: `IMPORT "modul" OPTIONAL`

Die Hardware-Module (`serial`, `usb`, `bt`, `wifi`, `firmata`, `midi`) sind
nur in Bauten mit `--hardware` dabei. Ein Programm, das sie benutzt, wenn es
sie gibt, und sonst ohne sie auskommt, schreibt `OPTIONAL` hinter den Import
und fragt `MODULE_AVAILABLE`:

```basic
IMPORT "serial" OPTIONAL

IF MODULE_AVAILABLE("serial") THEN
    PRINT SERIAL_PORTS()
ELSE
    PRINT "ohne serielle Schnittstelle"
END IF
```

Ohne `OPTIONAL` warnt ein Bau ohne das Modul schon beim Start. Mit `OPTIONAL`
an einer `.dh`-Datei fällt die Zeile weg, wenn es die Datei nicht gibt.

Auch ein [eigenes Modul](eigene-module.md) darf `OPTIONAL` sein: fehlt seine
Bibliothek oder lässt sie sich hier nicht laden (gebaut für ein neueres Linux,
eine fehlende DLL, eine zu alte Laufzeit), läuft das Programm ohne sie, und
`MODULE_AVAILABLE` ist `FALSE`. Liegt sie da und lädt nicht, nennt eine
Warnung den Grund. Seine Typen gibt es dann nicht -- ein `DIM x AS COUNTER`
übersetzt nur mit dem Modul.

## Fremde Bibliotheken: DECLARE … LIB

Eine Funktion aus einer DLL, `.so` oder `.dylib` wird einmal deklariert und
dann aufgerufen wie eine eigene:

```basic
DECLARE FUNCTION strlen LIB "c" (s AS TEXT) AS ZEIGER
PRINT strlen("Drachenhauch")        ' 12
```

Die Typwörter der Zeile (`LONG`, `ZEIGER`, `TEXT`, `BUFFER`, `BYREF` ...)
sagen, wie breit ein Wert in C ist; die Bibliothek wird beim ersten Aufruf
geladen; `LIB "$NAME"` nimmt den Namen dann aus einer Umgebungsvariablen.
Ein Absturz in fremdem Code ist nicht abzufangen. Alles Weitere --
auch Python einbetten (numpy, Qt über PySide6) -- in
[Fremde Bibliotheken](ffi.md).

## Kommentare

Mit `'` (Apostroph) oder `REM` bis Zeilenende:

```basic
' Das ist ein Kommentar
REM auch ein Kommentar
PRINT "Hi"        ' Inline-Kommentar
```

Mehrzeilige Kommentare gibt es nicht — jede Zeile braucht eigenes `'`.

## Built-in-Konstanten

| Konstante | Wert | Zweck |
|---|---|---|
| `PI` | 3.141592653589793 | Kreiszahl |
| `TRUE` / `FALSE` | bool | Boolesche Literale |
| `NIL` | — | leerer Referenz-Wert |

Plus alle Farb-Konstanten (`BLACK`, `WHITE`, `RED`, `GREEN`, `BLUE`, `YELLOW`, `CYAN`, `MAGENTA`, `ORANGE`, `PURPLE`, `BROWN`, `PINK`, `DARKRED`, `DARKGREEN`, `DARKBLUE`, `GRAY`, `LIGHTGRAY`, `DARKGRAY`) und Tasten-Konstanten (`KEY_ESCAPE`, `KEY_RETURN`, `KEY_SPACE`, `KEY_LEFT/RIGHT/UP/DOWN`, `KEY_A` bis `KEY_Z`, `KEY_0` bis `KEY_9`, `KEY_F1` bis `KEY_F12`, Modifier, Navigationsblock und Ziffernblock — vollstaendige Tabelle in [builtins-grafik.md](builtins-grafik.md#eingabe-tastatur-und-maus)).
