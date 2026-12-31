# Standard-Built-ins

Alle eingebauten Befehle, die ohne `IMPORT` verfügbar sind. Grafik-Befehle (SCREEN, BOX, …) sind separat in [builtins-grafik.md](builtins-grafik.md) dokumentiert.

## Inhalt

- [Ausgabe (PRINT)](#ausgabe-print)
- [Konvertierung](#konvertierung)
- [Math](#math)
- [Strings](#strings)
- [Bitwise](#bitwise)
- [Arrays](#arrays)
- [Maps](#maps)
- [Datei-I/O](#datei-io)
- [Bytes (BUFFER)](#bytes-buffer)
- [Betriebssystem](#betriebssystem)
- [Prüfen und Melden](#prüfen-und-melden)
- [Zeit & Random](#zeit--random)
- [Typen & Encoding](#typen--encoding)
- [Prüfsummen und Identität](#prüfsummen-und-identität)
- [Spiel-Helfer](#spiel-helfer)

## Ausgabe (PRINT)

`PRINT` gibt eine oder mehrere durch `,` oder `;` getrennte Werte aus:

- **`,`** trennt mit einem **Leerzeichen**: `PRINT "x", 5` → `x 5`
- **`;`** trennt **ohne** Zwischenraum: `PRINT "x"; 5` → `x5`
- ein **abschließendes** `,` oder `;` **unterdrückt den Zeilenumbruch** (die nächste
  Ausgabe schließt direkt an): `PRINT "Laden...";` dann `PRINT "fertig"` → `Laden...fertig`
- `PRINT` ohne Argumente gibt eine Leerzeile aus.

```basic
PRINT "a", "b", "c"     ' a b c
PRINT "a"; "b"; "c"     ' abc
PRINT "Score: "; punkte ' Score: 42   (kein Leerzeichen nach dem Doppelpunkt-String)
PRINT "x = ";           ' kein Newline
PRINT x                 ' schließt an
```

**Wann die Ausgabe erscheint:** im Terminal jede Zeile sofort. Geht die Ausgabe
in eine Datei oder an ein anderes Programm, sammelt `PRINT` die Zeilen und gibt
sie spätestens nach 50 ms hinaus -- vor `SLEEP`, `INPUT`, `EPRINT` und bei
`FLIP` immer. Ein „Bitte warten …“ steht also da, bevor die Pause beginnt.

## Konvertierung

| Funktion | Zweck |
|---|---|
| `STR$(v)` → STRING | Wert nach String. Bools werden zu `"TRUE"`/`"FALSE"`, Floats wie `3.0` zu `"3.0"`. |
| `VAL(s$)` → INTEGER/FLOAT | Die Zahl am Anfang des Textes (`VAL("3 Äpfel")` = 3), auch `&HFF`/`&O17`/`&B101`/`0x1F`/`0b11`. Mit `.` oder Exponent → FLOAT, sonst INT. Keine Zahl am Anfang → `0`. |
| `INT(v)` → INTEGER | Zahl zu INT (`floor`). `INT(3.7)` = 3, `INT(-1.5)` = -2. |
| `ABS(v)` | Absolutbetrag. |
| `CHR$(n)` → STRING | Unicode-Codepoint zu 1-Zeichen-String. `CHR$(65)` = `"A"`. |
| `ASC(s$)` → INTEGER | Codepoint des ersten Zeichens. `ASC("Anna")` = 65. |
| `RGB(r, g, b)` → INTEGER | 3 Zahlen (0..255) zu 24-Bit-Farbe. `RGB(255, 128, 0)` = `&HFF8000`. Kommazahlen werden **gerundet** (`x * 255 / 640` geht also) -- geklemmt wird nicht, 255.6 ist weiterhin zu gross. |
| `HEX$(n)` → STRING | INT zu Hex-Großbuchstaben (ohne Präfix). `HEX$(255)` = `"FF"`; eine negative Zahl als 64-Bit-Muster wie das Literal: `HEX$(-1)` = `"FFFFFFFFFFFFFFFF"`, `VAL("&H" + HEX$(n))` = `n`. |
| `NUMFMT$(number [, decimals])` → STRING | grosse Zahlen kurz schreiben (`1.2K`, `3.4M`) — für Punktestände und Idle-Spiele |
| `NUMBER_TEXT$(number [, digits])` → STRING | Zahl deutsch mit Tausenderpunkten und Dezimalkomma (`400.000`, `1.234.567,89`); mit `digits` kaufmännisch gerundet — bisher `ZAHL$` |
| `ENUM_NAME(enum, value)` → STRING | zu einem ENUM-Wert seinen Namen zurückgeben — für Anzeige und Fehlersuche |

```basic
DIM s AS STRING
s = STR$(3.14)              ' "3.14"

DIM n AS INTEGER
n = VAL("42")               ' 42
n = VAL("3.7")              ' 3 (truncated, weil INT-Default)

DIM f AS FLOAT
f = VAL("3.7")              ' 3.7

PRINT CHR$(65) + CHR$(66)   ' "AB"
PRINT HEX$(RGB(255, 0, 0))  ' "FF0000"
```

> **Hex- und Binär-Literale** gehen in zwei Schreibweisen: klassisch BASIC mit
> `&H`/`&B` **oder** im C-Stil mit `0x`/`0b`. `&HFF8000` = `0xFF8000` = 16744448,
> `&B1010` = `0b1010` = 10. So lassen sich Farben direkt als Literal angeben:
> `BOX(0, 0, 9, 9, 0xFF8000)`.

## Math

| Funktion | Zweck |
|---|---|
| `SIN(x)`, `COS(x)`, `TAN(x)` | Trigonometrie (x in Radiant) |
| `ATAN(x)`, `ATAN2(y, x)` | Arcus-Tangens |
| `ASIN(x)`, `ACOS(x)` | Arcus-Sinus/-Cosinus (x in `[-1, 1]`) |
| `SQR(v)` | Quadratwurzel (x ≥ 0) |
| `HYPOT(x, y)` | `SQR(x*x + y*y)` ohne Overflow |
| `POW(base, exponent)` | b hoch e |
| `EXP(x)` | e^x |
| `LOG(x[, base])` | Logarithmus, default natürlich |
| `DEG(rad)`, `RAD(deg)` | Radiant ↔ Grad |
| `FLOOR(x)`, `CEIL(x)`, `ROUND(x[, digits])` | INT-Konvertierung |
| `ROUND(x, digits)` → FLOAT | auf N Nachkommastellen runden, **zur geraden Zahl** (siehe unten) |
| `ROUND_HALF_UP(x[, decimals])` | kaufmännisch runden: von der Null weg |
| `MIN(a, ...)`, `MAX(a, b, ...)` | variadic |
| `CLAMP(v, lo, hi)` | beschränkt v auf `[lo, hi]` |
| `LERP(a, b, t)` | lineare Interpolation a..b (t nicht geklemmt) |
| `REMAP(v, in_lo, in_hi, out_lo, out_hi)` | linear umskalieren |
| `FRAC(x)` | Nachkommaanteil (vorzeichenbehaftet): `x - TRUNC(x)` |
| `SIGN(v)` | -1, 0 oder 1 |
| `LOG10(x)` | Zehnerlogarithmus |
| `CLAMP01(v)` | auf `[0, 1]` beschränken |
| `WRAP(v, lo, hi)` | v zyklisch in `[lo, hi)` falten (Winkel/Index-Umlauf) |
| `PINGPONG(t, len)` | in `[0, len]` hin- und herpendeln (Dreieckswelle) |
| `MOVE_TOWARD(cur, target, maxdelta)` | cur um max. `maxd` Richtung `target` bewegen — bisher `MOVETOWARD` |
| `SMOOTHSTEP(edge0, edge1, x)` | weicher 0→1-Übergang (Hermite), geklemmt |
| `APPROX(a, b[, eps])` → BOOLEAN | `\|a-b\| ≤ eps` (Default `1e-6`) |

### Runden: zwei Regeln, und sie sind nicht dasselbe

`ROUND` rundet die Hälfte **zur geraden Zahl** (*round half to even*, wie
Python): `ROUND(2.5)` ist `2`, `ROUND(3.5)` ist `4`. Das ist die Regel, die
über viele Werte hinweg keinen systematischen Drift erzeugt — richtig für
Messwerte, Grafik und Statistik.

Kaufmännisch wird dagegen **von der Null weg** gerundet: 2,5 → 3, −2,5 → −3.
Dafür gibt es `ROUND_HALF_UP`. Bei einer einzelnen Zeile fällt der
Unterschied nicht auf, bei tausend Positionen verschiebt er die Summe.

```basic
PRINT ROUND(2.5)             ' 2
PRINT ROUND_HALF_UP(2.5)     ' 3
PRINT ROUND_HALF_UP(-2.5)    ' -3
```

**`ROUND_HALF_UP` rundet die Zahl, die dasteht.** `2.675` ist als
Fließkommazahl in Wahrheit `2.67499999999999982…`; wer diese Binärentwicklung
rundet, bekommt formal Recht (`ROUND(2.675, 2)` ist `2.67`) und praktisch
eine Rechnung, die niemand nachvollziehen kann. `ROUND_HALF_UP(2.675, 2)`
liefert `2.68`.

### Mit Geld rechnen

| Funktion | Rückgabe | Zweck |
|---|---|---|
| `CENT(amount)` | INTEGER | einen Betrag in ganze Cent umrechnen — **rundet**, statt abzuschneiden; nimmt auch geschriebene Beträge (`"19,99"`, `"1.234,56"`) |
| `EURO$(cents [, symbol$])` | STRING | Cent-Betrag in deutscher Schreibweise anzeigen (`1999` wird zu `19,99 €`) |


**Fließkomma und Geld vertragen sich nicht.** Das ist keine Eigenheit von
Drachenhauch, sondern von Binärbrüchen: 0,1 lässt sich darin so wenig exakt
schreiben wie 1/3 im Dezimalsystem.

```basic
PRINT 0.1 + 0.2              ' 0.30000000000000004
PRINT 0.1 + 0.2 = 0.3        ' FALSE
```

Die Antwort darauf lautet: **in ganzen Cent rechnen.** Ein `INTEGER` ist
64 Bit breit und meldet einen Überlauf als Fehler, statt still umzulaufen —
das reicht für ±92 Billiarden Cent.

Der Weg dorthin hat allerdings eine Falle, und zwar eine, in die der Rat
selbst fällt:

```basic
PRINT INT(19.99 * 100)       ' 1998  (!)
PRINT INT(0.29 * 100)        ' 28    (!)
```

`19.99` liegt als Fließkommazahl minimal *unter* 19,99, und `INT` schneidet
ab. Deshalb gibt es **`CENT`**, das rundet statt abzuschneiden — und das
denselben Dienst auch für geschriebene Beträge tut, etwa aus einer CSV-Datei:

```basic
PRINT CENT(19.99)            ' 1999
PRINT CENT(0.29)             ' 29
PRINT CENT("19,99")          ' 1999
PRINT CENT("1.234,56")       ' 123456
```

Bei einem geschriebenen Betrag gilt: kommen **beide** Trennzeichen vor,
trennt das hintere die Nachkommastellen (`1.234,56` deutsch, `1,234.56`
englisch — beide ergeben 123456). Kommt ein Zeichen **mehrfach** vor, sind es
Tausendertrenner (`1.234.567`). Ein einzelnes Trennzeichen trennt die
Nachkommastellen. Alles andere — Währungskürzel, Buchstaben — ist ein Fehler
und wird nicht stillschweigend abgeschnitten.

Angezeigt wird mit **`EURO$`**, in deutscher Schreibweise:

```basic
PRINT EURO$(1999)            ' 19,99 €
PRINT EURO$(123456789)       ' 1.234.567,89 €
PRINT EURO$(-1999)           ' -19,99 €
PRINT EURO$(1999, "CHF")     ' 19,99 CHF
PRINT EURO$(1999, "")        ' 19,99
```

`EURO$` nimmt **ganze Cent**, keine Kommazahl. `EURO$(19.99)` ist ein Fehler,
und die Meldung sagt gleich, was gemeint war — denn eine Anzeige, die aus
19.99 stillschweigend „19,99 €" macht, würde genau die Rechenweise
verschleiern, um die es hier geht.

Eine ganze Rechnung sieht dann so aus:

```basic
DIM preis AS FLOAT
DIM menge AS INTEGER
DIM summe AS INTEGER          ' in Cent!
preis = 19.99
menge = 3
summe = CENT(preis) * menge                   ' 5997
summe = summe + ROUND_HALF_UP(summe * 0.19)   ' Steuer, kaufmännisch gerundet
PRINT EURO$(summe)                            ' 71,36 €
```

**Die Regel in einem Satz:** rechnen in `INTEGER`-Cent, umwandeln mit `CENT`,
runden mit `ROUND_HALF_UP`, anzeigen mit `EURO$` — und `FLOAT` nur dort, wo
ein Prozentsatz oder ein Faktor im Spiel ist.

**Grenze, offen gesagt:** das ist eine Rechenweise, kein eigener Datentyp. Wer
`DIM preis AS FLOAT` schreibt und direkt damit summiert, bekommt weiterhin
`0.30000000000000004` — die Sprache hindert ihn nicht daran. Was ein echter
Geldtyp kosten würde und warum er trotzdem nicht kommt, steht in
[Entwurf: Geld](intern/entwurf-geldtyp.md).

**Perlin-Noise** — deterministisch: dieselbe Eingabe liefert immer denselben
Wert, ungefähr zwischen `-1` und `1`. Für prozedurale Erzeugung (Gelände, Höhlen,
organische Bewegung).

| Funktion | Zweck |
|---|---|
| `NOISE(x)` → FLOAT | Rauschwert entlang einer Linie — etwa für ein wanderndes Flackern |
| `NOISE2(x, y)` → FLOAT | Rauschwert auf einer Fläche — Gelände, Wolken, Marmor |
| `NOISE3(x, y, z)` → FLOAT | Rauschwert im Raum — Höhlen, oder Fläche plus Zeit als dritte Achse |
| `FBM(x, y, octaves)` → FLOAT | mehrere Rauschlagen übereinander: grobe Form plus feine Details |
| `FBM3(x, y, z, octaves)` → FLOAT | dasselbe im Raum |

An ganzzahligen Gitterpunkten ist Perlin definitionsgemäß 0 — wer `NOISE2(1, 2)`
abfragt, bekommt darum immer 0 und sollte krumme Werte einsetzen.

```basic
PRINT WRAP(370, 0, 360)      ' 10.0
PRINT PINGPONG(2.5, 2)       ' 1.5
PRINT MOVETOWARD(0, 10, 3)   ' 3.0
PRINT ROUND(NOISE2(1.5, 2.5), 3)  ' reproduzierbarer Rauschwert
```

Konstanten: `PI`, `TAU` (= 2·PI). (`E` ist absichtlich keine Konstante — `e`
ist ein häufiger `CATCH e`-Variablenname; nutze `EXP(1)`.)

```basic
PRINT SIN(PI / 2)            ' 1.0
PRINT SQR(2)                 ' 1.4142...
PRINT MIN(5, 2, 9, 1, 7)     ' 1
PRINT MAX(5, 2, 9, 1, 7)     ' 9
PRINT CLAMP(150, 0, 100)     ' 100
PRINT SIGN(-7)               ' -1
PRINT ROUND(3.14159, 2)      ' 3.14
PRINT DEG(PI)                ' 180.0
PRINT LERP(0.0, 10.0, 0.25)  ' 2.5
PRINT REMAP(5, 0, 10, 0, 100) ' 50.0

' Vektor-Länge und Winkel
DIM laenge AS FLOAT
DIM winkel_grad AS FLOAT
laenge = HYPOT(3.0, 4.0)              ' 5.0
winkel_grad = DEG(ATAN2(4.0, 3.0))
```

### Farb-Helfer

| Funktion | Zweck |
|---|---|
| `RGB(r, g, b)` → INTEGER | siehe Konvertierung |
| `RED(c)`, `GREEN(c)`, `BLUE(c)` → INTEGER | Kanal 0..255 aus `&HRRGGBB` |
| `HSV(h, s, v)` → INTEGER | HSV (h in Grad, s/v in `[0,1]`) → `&HRRGGBB` |
| `COLOR_LERP(c1, c2, t)` → INTEGER | zwei Farben kanalweise mischen (t 0..1), samt Deckkraft |

```basic
PRINT RED(&HFF8000)          ' 255
PRINT HSV(120.0, 1.0, 1.0)   ' 65280 (= &H00FF00, Grün)
PRINT COLOR_LERP(0, &HFFFFFF, 0.5)  ' 8421504 (= &H808080)
```

## Text packen

| Funktion | Rückgabe | Zweck |
|---|---|---|
| `COMPRESS$(text$)` | STRING | Text zusammenpacken (DEFLATE); das Ergebnis ist Base64, weil Zeichenketten hier UTF-8 sind und roher Packer-Ausgang keins wäre |
| `DECOMPRESS$(packed$)` | STRING | wieder auspacken |

Bei Spielstand-artigem Text bringt das ungefähr das Neunfache an Ersparnis. Es
läuft auch ohne Fenster, also in reinen Konsolenprogrammen.

## Strings

Funktionen mit `$`-Suffix gibt es auch ohne (`UPPER$` ≡ `UPPER`).

| Funktion | Zweck |
|---|---|
| `LEN(v)` → INTEGER | Länge (auch für Arrays; bei einer MAP die Zahl der Einträge) |
| `UPPER$(s)`, `LOWER$(s)` | Groß-/Kleinschreibung |
| `LEFT$(s, n)`, `RIGHT$(s, n)` | erste/letzte n Zeichen |
| `MID$(s, start[, n])` | Teilstring ab Position start (0-basiert), n Zeichen oder bis Ende |
| `INSTR(s, sub[, start])` → INTEGER | Position von sub in s (0-basiert), oder -1 |
| `INSTRREV(s, sub[, start])` → INTEGER | letzte Position von sub in s (mit `start`: die letzte, die dort oder davor beginnt), oder -1 |
| `REPLACE$(s, old, new)` | alle Vorkommen ersetzen |
| `TRIM$(s)` | Whitespace vorne/hinten weg |
| `SPLIT$(s, delim)` → ARRAY OF STRING | Zerlegen |
| `JOIN$(arr, delim)` → STRING | Vereinen; Zahlen und Wahrheitswerte im Feld werden wie mit `STR$` geschrieben |
| `PADL$(s, width[, fill])`, `PADR$(...)` | Auffüllen links/rechts |
| `REPEAT$(s, n)` | s n-mal aneinanderhängen; eine negative Anzahl ist 0 wie bei `LEFT$` |
| `SPACE$(n)` | n Leerzeichen (negativ: keins) |
| `HEX$(n)` | INT als Hex-String |
| `FORMAT$(value, mask)` | printf-Stil. `FORMAT$(42, "%05d")` → `"00042"`. Sechs Spezifizierer: `%d`/`%i`, `%f`, `%x`, `%X`, `%s` — dazu `%%` für ein wörtliches Prozentzeichen. Breite, Nullen und Genauigkeit wie gewohnt (`%05d`, `%-6d`, `%.2f`). Alles andere meldet „unbekannter Spezifizierer“, eine Maske ganz ohne Platzhalter (etwa die VB-Maske `"#,##0.00"`) ebenfalls einen Fehler -- Tausenderpunkte schreibt `ZAHL$` |

> **Anders als QBasic/VB:** `MID$` und `INSTR` zählen ab **0**, und `INSTR`
> liefert bei „nicht gefunden“ **-1**, nicht 0. Aus QBasic übernommene Muster
> gehen darum still daneben: `IF INSTR(s, t) > 0` übersieht einen Treffer am
> Anfang (richtig: `>= 0`, oder gleich `t IN s` / `STARTSWITH`), und
> `MID$(s, LEN(praefix) + 1)` schneidet ein Zeichen zu viel ab (richtig:
> `MID$(s, LEN(praefix))`).

Erweiterungen:

| Funktion | Zweck |
|---|---|
| `LTRIM$(s)`, `RTRIM$(s)` | Whitespace nur links / nur rechts entfernen |
| `REVERSE$(s)` | Zeichen umkehren |
| `TEXT_VISUAL$(text[, direction])` | der Text so, wie er dasteht: Stücke von rechts nach links umgedreht, Arabisch in seinen verbundenen Formen; `direction` = `auto` (Vorgabe, erstes starkes Zeichen), `ltr` oder `rtl`. Für eigene Ausgaben -- `TEXT` und die gui tun das selbst |
| `TEXT_STARTS_WITH(s, prefix)`, `TEXT_ENDS_WITH(s, suffix)` → BOOLEAN | Anfang/Ende prüfen — bisher `STARTSWITH`, `ENDSWITH` |
| `TEXT_CONTAINS(s, part)` → BOOLEAN | Teilstring enthalten? (Funktionsform von `part IN s`) — bisher `CONTAINS` |
| `TEXT_COMPARE(a, b)` → INTEGER | -1, 0 oder 1 nach der Ordnung von `ARRAY_SORT_NATURAL` — für einen eigenen Vergleich in `SORT` |
| `TEXT_COUNT(text, part)` → INTEGER | Anzahl nicht-überlappender Vorkommen von `part` — bisher `COUNT` |
| `TEXT_LINES(text)` → ARRAY OF STRING | Text in Zeilen: eine Zeile endet an `\n` und verliert genau ein `\r` davor, wie bei `READLINE`, `READLINES` und `SERIAL_READLINE`; ein Zeilenende am Schluss macht keine leere Zeile. `SPLIT$(t, CHR$(10))` trennt dagegen wörtlich |
| `TITLE$(s)` | Anfangsbuchstabe jedes Wortes groß, Rest klein |
| `CAMEL$(s)`, `SNAKE$(s)`, `PASCAL$(s)` | Schreibweisen für Bezeichner: aus `"max hp"`, `"MaxHp"`, `"max_hp"` oder `"max-hp"` wird `maxHp`, `max_hp`, `MaxHp`. Wörter trennen Leerraum, `_`, `-`, `.`, der Wechsel von klein auf groß und das Ende einer Abkürzung (`HTTPServer` → `http_server`) |
| `BETWEEN$(text, left, right[, from])` | was zwischen dem ersten `left` (ab Zeichen `from`, 0-basiert wie `MID$`) und dem nächsten `right` steht; `""`, wenn eins fehlt |
| `REPLACE_BETWEEN$(text, left, right, new)` | jedes Stück zwischen `left` und `right` durch `new` ersetzen, die Markierungen bleiben (`"{{name}}"` → `"{{?}}"`) |
| `TEXT_REMOVE_SPACES$(s)` | jeden Leerraum entfernen (Leerzeichen, Tabulator, Umbruch) — für Eingaben wie `"DE89 3704 0044"` — bisher `NOSPACES$` |
| `BIN$(n)`, `OCT$(n)` | INTEGER als Binär-/Oktalstring; eine negative Zahl als 64-Bit-Muster wie `HEX$` |
| `IS_NUMERIC(s)` → BOOLEAN | als Zahl parsebar? — bisher `ISNUMERIC` |
| `TRYVAL(s, default)` → INTEGER/FLOAT | robustes `VAL`: bei Parse-Fehler `default` statt still `0` |

```basic
PRINT UPPER$("hallo")           ' "HALLO"
PRINT LEFT$("Drachenhauch", 4)     ' "Drac"
PRINT MID$("Drachenhauch", 4, 5)   ' "henha"  (0-basiert: ab dem 5. Zeichen)
PRINT INSTR("hello world", "world")   ' 6
PRINT INSTR("hello", "he")           ' 0  -- ein Treffer ganz vorn
PRINT INSTR("hello", "xy")           ' -1 -- nicht gefunden
PRINT INSTRREV("a/b/c", "/")          ' 3
PRINT MID$("pre:rest", LEN("pre:"))  ' "rest" -- ohne + 1
PRINT REPLACE$("a-b-c", "-", "_")     ' "a_b_c"

DIM teile AS ARRAY OF STRING
teile = SPLIT$("Anna,Bert,Cilly", ",")
PRINT JOIN$(teile, " | ")             ' "Anna | Bert | Cilly"

PRINT PADL$("42", 6, "0")             ' "000042"
PRINT REPEAT$("=*", 5)                ' "=*=*=*=*=*"
PRINT HEX$(&HCAFE)                    ' "CAFE"

PRINT REVERSE$("abc")                 ' "cba"
PRINT STARTSWITH("hello", "he")       ' TRUE
PRINT BIN$(10)                        ' "1010"
PRINT TRYVAL("oops", -1)              ' -1  (statt 0 bei VAL)
```

## Bitwise

Bitweise Rechnung läuft über **Operatoren**, nicht über Funktionen. Alle nehmen
INTEGER und geben INTEGER; negative Werte wie in Python (Zweierkomplement,
beliebig groß).

| Operator | in C/Python |
|---|---|
| `a BAND b` | `a & b` |
| `a BOR b` | `a \| b` |
| `a BXOR b` | `a ^ b` |
| `BNOT a` | `~a` |
| `a SHL n` | `a << n` |
| `a SHR n` | `a >> n` |

```basic
DIM flags AS INTEGER
flags = 0
flags = flags BOR (1 SHL 0)         ' Bit 0 setzen
flags = flags BOR (1 SHL 3)         ' Bit 3 setzen
PRINT "Flags = 0x" + HEX$(flags)    ' "0x9"
PRINT "Bit 3? ", (flags BAND (1 SHL 3)) <> 0  ' TRUE
```

Die Klammern um `1 SHL 3` sind nötig: alle binären Bit-Operatoren liegen auf
**einer** Präzedenzebene und werden von links abgearbeitet, `a BOR 1 SHL 3`
wäre also `(a BOR 1) SHL 3`.

Und diese Ebene liegt **unter** `+` und `-` (wie in C): `farbe BAND 255 + 20`
rechnet `farbe BAND 275`, nicht den Blauanteil plus 20. Steht ein `+` oder
`-` ohne eigene Klammern neben einem Bit-Operator, warnen `dhrt --check` und
der Start (`BAND bindet schwaecher als +: gerechnet wird a BAND (b + c) …`);
Klammern in die eine oder andere Richtung machen die Warnung still.

> Früher gab es dafür die Funktionen `BITAND`/`BITOR`/`BITXOR`/`BITNOT`/`SHL`/
> `SHR`. Sie sind **entfernt** — mit den Operatoren wären sie doppelt.

## Arrays

Siehe auch [Sprachreferenz → Arrays](sprache.md#arrays).

| Funktion | Zweck |
|---|---|
| `LEN(v)` → INTEGER | Anzahl Elemente (1. Dimension) |
| `LBOUND(arr [, dimension])` → INTEGER | kleinster Index; Dimension ab 1, ohne Angabe die erste. 0, außer bei `DIM a[1 TO 31]` |
| `UBOUND(arr [, dimension])` → INTEGER | größter Index; bei einem leeren Feld `LBOUND - 1` |
| `ARRAY_DIM_COUNT(arr)` → INTEGER | Anzahl Dimensionen — bisher `DIMCOUNT` |
| `ARRAY_DIM_LEN(arr, n)` → INTEGER | Größe der n-ten Dimension (0-basiert) — bisher `DIMSIZE` |
| `SORT(arr[, descending])`, `REVERSE(arr)` | 1D IN PLACE sortieren / umkehren |
| `SORT(arr, descending)` | mit BOOLEAN-Flag absteigend sortieren |
| `SORT(arr, comparator)` | mit FUNCREF-Comparator `cmp(a, b)` → INTEGER (<0/0/>0) sortieren, stabil (die Länge des Feldes darf er dabei nicht ändern). Auch eine gebundene Methode (`regel.cmp`) ist erlaubt |
| `ARRAY_SORT_NATURAL(arr, descending = FALSE)` | Texte sortieren, wie man sie im Verzeichnis sucht: Umlaute beim Grundbuchstaben (`Öl` bei `O`), Groß/klein gleich, Zahlen als Zahl (`Datei 9` vor `Datei 10`) |
| `ARRAY_INDEXOF(arr, value)` → INTEGER | erster Index von v, sonst -1 (bei einem Feld mit eigener Untergrenze `LBOUND - 1`) |
| `ARRAY_MAP(arr, function)` → ARRAY | neues Feld mit `function(x)` je Element, z.B. `ARRAY_MAP(a, FUNCTION(x) x * 2)`; behält eine eigene Untergrenze |
| `ARRAY_FILTER(arr, function)` → ARRAY | neues Feld mit den Elementen, für die `function(x)` TRUE liefert (gleicher Elementtyp) |
| `ARRAY_OF_TYPE(arr, type)` → ARRAY OF Typ | neues Feld mit den Elementen, die `IS type` sind, in ihrer Reihenfolge. `type` ist ein Typname wie rechts von `IS` (Klasse samt Unterklassen, oder ein Werttyp wie `INTEGER`); das Ergebnis passt an ein `ARRAY OF type` |
| `ARRAY_REDUCE(arr, function, start)` | faltet das Feld: `function(bisher, x)` je Element, beginnend mit `start` |
| `ARRAY_FIND(arr, function)` → INTEGER | Index des ersten Elements, für das `function(x)` TRUE liefert, sonst -1 (bei einem Feld mit eigener Untergrenze `LBOUND - 1`) |

`SORT` vergleicht Zeichennummern: Großbuchstaben kommen vor kleinen, `Ö` hinter `Z`, `Datei 10` vor `Datei 9`. Für Listen, die ein Mensch liest, ist `ARRAY_SORT_NATURAL` gedacht:

```basic
DIM d AS ARRAY OF STRING
d = ["Zoo", "Datei 10", "Öl", "Datei 9", "Ofen"]
ARRAY_SORT_NATURAL(d)
PRINT JOIN$(d, ", ")   ' Datei 9, Datei 10, Ofen, Öl, Zoo
```

Objekte sortiert man mit einem Vergleich, der `TEXT_COMPARE` fragt:

```basic
CLASS Person
    DIM name AS STRING
    SUB INIT(n AS STRING)
        Self.name = n
    END SUB
END CLASS
DIM leute AS ARRAY OF Person
ARRAY_PUSH(leute, NEW Person("Zander"))
ARRAY_PUSH(leute, NEW Person("Özdemir"))
SORT(leute, FUNCTION(a, b) TEXT_COMPARE(a.name, b.name))
PRINT leute[0].name    ' Özdemir
```

Umlaute zählen wie der Grundbuchstabe und `ß` wie `ss` (DIN 5007-1, die Ordnung im Wörterbuch). Schwedisch oder Dänisch, wo `Ö` und `Å` hinter `Z` stehen, sortiert es nicht nach eigener Regel.

**Aggregate** (1D `ARRAY OF INTEGER`/`FLOAT`) und Helfer:

| Funktion | Zweck |
|---|---|
| `ARRAY_SUM(arr)` → INTEGER/FLOAT | Summe (INTEGER-Array → INTEGER, sonst FLOAT) |
| `ARRAY_AVG(arr)` → FLOAT | Durchschnitt (Array darf nicht leer sein) |
| `ARRAY_MIN(arr)`, `ARRAY_MAX(arr)` | kleinstes / größtes Element |
| `ARRAY_FILL(arr, value)` | alle Elemente mit `value` füllen (IN PLACE, jede Dimension) |
| `RANGE(start_or_stop[, stop[, step]])` → TUPLE | Zahlenfolge ohne das Ende: mit einem Argument ab 0 (`RANGE(4)` = 0, 1, 2, 3), mit zweien von–bis (`RANGE(2, 5)` = 2, 3, 4), mit `step` in Schritten, auch rückwärts (`RANGE(10, 0, -3)` = 10, 7, 4, 1) |
| `ARRAY_COPY(arr)` → ARRAY | unabhängige Kopie (gleiche Form/Typ) |

**Dynamische 1D-Arrays** (wachsen/schrumpfen IN PLACE):

| Funktion | Zweck |
|---|---|
| `ARRAY_PUSH(arr, value)` → INTEGER | Element ans Ende anhängen; liefert die neue Länge |
| `ARRAY_POP(arr)` → T | letztes Element entfernen und zurückgeben (nicht leer) |
| `ARRAY_INSERT(arr, idx, value)` → INTEGER | an Index `idx` (`0..len`) einfügen; neue Länge |
| `ARRAY_REMOVE_AT(arr, idx)` → T | Element an `idx` entfernen und zurückgeben |
| `REDIM(arr, length)` | auf `length` bringen — wächst mit Typ-Default, schrumpft schneidet ab; vorhandene Werte bleiben |

```basic
DIM matrix[3, 4] AS INTEGER

PRINT DIMCOUNT(matrix)           ' 2
PRINT DIMSIZE(matrix, 0)         ' 3
PRINT DIMSIZE(matrix, 1)         ' 4
PRINT LEN(matrix)                ' 3 (= DIMSIZE 0)

DIM werte[3] AS INTEGER
werte[0] = 5 : werte[1] = 9 : werte[2] = 1
PRINT ARRAY_SUM(werte), ARRAY_AVG(werte)   ' 15  5.0
PRINT ARRAY_MIN(werte), ARRAY_MAX(werte)   ' 1  9

' Dynamisch: als Stack/Liste verwenden
DIM stack[0] AS INTEGER
PRINT ARRAY_PUSH(stack, 1)       ' 1 (neue Länge)
PRINT ARRAY_PUSH(stack, 2)       ' 2
PRINT ARRAY_POP(stack)           ' 2
PRINT LEN(stack)                 ' 1
```

> Die `ARRAY_*`-Aggregate und die dynamischen Array-Ops
> (`ARRAY_PUSH`/`POP`/`INSERT`/`REMOVE_AT`/`REDIM`) sind in `dhrt` implementiert
> (`builtins.rs`/`vm.rs`) und laufen über alle Wege — `dhrt run` (auch aus der IDE)
> und den `dhrt --export`-Standalone-Build.

## Maps

`MAP OF T` mit STRING-Schlüsseln und Werten vom Typ T.

| Funktion | Zweck |
|---|---|
| `MAP_PUT(m, key$, value)` | setzen / überschreiben — bisher `MAPPUT` |
| `MAP_GET(m, key$)` → T | lesen, **wirft** wenn Schlüssel fehlt — bisher `MAPGET` |
| `MAP_GET_OR(m, key$, default)` → T | lesen mit Default — bisher `MAPGETOR` |
| `MAP_HAS(m, key$)` → BOOLEAN | Existenz — bisher `MAPHAS` |
| `MAP_REMOVE(m, key$)` → BOOLEAN | TRUE wenn entfernt — bisher `MAPREMOVE` |
| `MAP_COUNT(m)` → INTEGER | Anzahl — bisher `MAPSIZE` |
| `MAP_KEYS(m)` → ARRAY OF STRING | alle Schlüssel — bisher `MAPKEYS` |
| `MAP_CLEAR(m)` | leeren — bisher `MAPCLEAR` |

```basic
DIM scores AS MAP OF INTEGER
MAPPUT(scores, "Anna", 95)
MAPPUT(scores, "Bert", 78)
MAPPUT(scores, "Cilly", 99)

DIM keys AS ARRAY OF STRING
keys = MAPKEYS(scores)
DIM i AS INTEGER
FOR i = 0 TO LEN(keys) - 1
    PRINT keys[i], ": ", MAPGET(scores, keys[i])
NEXT

PRINT "Eve: ", MAPGETOR(scores, "Eve", 0)  ' 0 (default)
```

Memo-Pattern (Fibonacci-Cache):

```basic
DIM cache AS MAP OF INTEGER

FUNCTION fib(n AS INTEGER) AS INTEGER
    IF n < 2 THEN
        RETURN n
    END IF
    IF MAPHAS(cache, STR$(n)) THEN
        RETURN MAPGET(cache, STR$(n))
    END IF
    DIM v AS INTEGER
    v = fib(n - 1) + fib(n - 2)
    MAPPUT(cache, STR$(n), v)
    RETURN v
END FUNCTION
```

## ZIP

Sicherungen, Belegsammlungen, Export — der übliche Weg, mehrere Dateien als
eine weiterzugeben.

| Funktion | Zweck |
|---|---|
| `ZIP_LIST(archive$)` → ARRAY OF STRING | Namen aller Einträge |
| `ZIP_READ$(archive$, name$ [, encoding$])` → STRING | einen Eintrag als Text -- liest wie `READALL$`: eine BOM fällt weg, eine andere Kodierung als UTF-8 steht hinten (`"cp1252"`, `"latin1"`, `"auto"`); ungültiges UTF-8 ist ein Fehler |
| `ZIP_READ(archive$, name$)` → BUFFER | einen Eintrag als Bytes |
| `ZIP_EXTRACT(archive$, folder$)` → INTEGER | alles entpacken, liefert die Zahl der Dateien |
| `ZIP_CREATE(archive$, files)` → INTEGER | Archiv aus einer Liste von Dateipfaden |
| `ZIP_WRITE(archive$, names, contents)` → INTEGER | Archiv aus Namen und Inhalten (Texte oder Puffer), ohne Umweg über Dateien |

```basic
DIM namen AS ARRAY OF STRING
DIM inhalte AS ARRAY OF STRING
DIM drin AS ARRAY OF STRING

namen = SPLIT$("brief.txt|unter/notiz.txt", "|")
inhalte = SPLIT$("Hallo Welt|zweite Datei", "|")
ZIP_WRITE("sicherung.zip", namen, inhalte)

drin = ZIP_LIST("sicherung.zip")
PRINT JOIN$(drin, ", ")
PRINT ZIP_EXTRACT("sicherung.zip", "entpackt")
```

**Beim Entpacken wird geprüft, wohin geschrieben wird.** Ein Archiv darf
Einträge wie `../../autoexec.bat` oder `C:/Windows/x.dll` enthalten; wer den
Namen aus dem Archiv einfach an den Zielordner hängt, schreibt damit
außerhalb davon — der Angreifer wählt die Datei, du entpackst sie. Solche
Einträge werden **übersprungen**, nicht geschrieben — auch ein
Laufwerksbuchstabe wie `C:` gilt auf **jedem** System als Ausbruchsversuch,
nicht nur auf Windows (auf Linux wäre `C:` sonst schlicht ein Ordnername). `ZIP_EXTRACT` liefert die
Zahl der wirklich entstandenen Dateien zurück, damit ein Unterschied zur
Länge von `ZIP_LIST` auffällt.

**`ZIP_CREATE` speichert nur den Dateinamen**, nicht den Pfad, unter dem die
Datei lag — sonst trägt ein Archiv die Verzeichnisstruktur des Rechners nach
außen, auf dem es entstanden ist. Wer eine Ordnerstruktur *im* Archiv haben
will, nimmt `ZIP_WRITE` und gibt die Namen selbst an (`unter/notiz.txt`).

Komprimiert wird mit Deflate. `ZIP_WRITE` und `ZIP_CREATE` legen das Archiv
jeweils **neu** an; ein Anhängen an ein bestehendes Archiv gibt es nicht.

## Aufträge: eigene Funktionen im Hintergrund

`TASK_START` lässt **deine eigene** Funktion nebenher rechnen, während die
Hauptschleife weiterläuft:

```basic
DIM auftrag AS INTEGER
auftrag = TASK_START(BerechneKarte, 4242)

WHILE NOT TASK_READY(auftrag)
    ' im Spiel: hier steht ohnehin FLIP(), das bremst schon
    ' in einem Konsolenprogramm: SLEEP(10), sonst dreht die
    ' Schleife auf 100 % eines Kerns
    SLEEP(10)
WEND

PRINT TASK_RESULT$(auftrag)
```

**Warte nicht ohne Pause.** `TASK_READY` fragt nur nach und kehrt sofort
zurück — eine Schleife darum herum läuft also so schnell, wie der Rechner
kann, und verbrennt einen Kern, während der Auftrag daneben rechnen soll. In
einem Spiel bremst `FLIP()` die Schleife ohnehin auf die Bildrate. In einem
Konsolenprogramm gehört ein `SLEEP(10)` hinein.

| Funktion | Zweck |
|---|---|
| `TASK_START(funktion[, arg1, arg2, …])` → INTEGER | starten, liefert die Auftragsnummer |
| `TASK_READY(job)` → BOOLEAN | ist das Ergebnis da? |
| `TASK_RESULT$(job)` → STRING | Ergebnis abholen (**einmal**) |
| `TASK_CANCEL(job)` | Ergebnis verwerfen |
| `TASK_PENDING()` → INTEGER | Aufträge, die noch nicht abgeholt sind |

Die Funktion schreibst du **ohne Klammern** hin: `TASK_START(BerechneKarte, 42)`.

**Ein Auftrag läuft als eigener Prozess** — nicht als Thread. Daraus folgen
drei Dinge, die man kennen muss:

**1. Ein Auftrag sieht deine Globals nicht.** Das Hauptprogramm läuft im
Auftragsprozess nämlich gar nicht -- eine Variable, die es setzt, gibt es dort
nicht:

```basic
DIM faktor AS INTEGER
faktor = 10

FUNCTION Nutzt() AS INTEGER
    RETURN faktor        ' Fehler, wenn als Auftrag gestartet
END FUNCTION
```

Eine `CONST` mit festem Wert (`CONST FAKTOR AS INTEGER = 10`) sieht er dagegen:
sie wird schon beim Übersetzen eingesetzt.

Gib der Funktion als Parameter mit, was sie braucht. Die Meldung erklärt das,
wenn es passiert. Dieselbe Grenze gilt für ein mit `AS` importiertes Modul —
und dort wie hier ist sie der eigentliche Gewinn: die Funktion hängt nicht mehr
davon ab, was zufällig oben im Programm steht.

**2. Argumente und Ergebnis sind Zahl, Text oder BOOLEAN.** Du darfst
beliebig viele übergeben — `TASK_START(Zeichne, 3, "rot", TRUE)` —, aber ein
Objekt oder ein Array-Handle geht nicht über eine Prozessgrenze. Wer mehr
braucht, reicht JSON durch. Ein Text mit Leerzeichen bleibt **ein** Argument,
und ein Text darf beliebig lang sein -- die Argumente gehen über die
Standardeingabe, nicht über die Befehlszeile (bis 2026.27 war unter Windows bei
rund 32 000 Zeichen Schluss).
Das Ergebnis kommt immer als STRING zurück; für eine Zahl also
`VAL(TASK_RESULT$(a))`.

**3. Ein Start kostet rund 12 ms.** Für „rechne nebenher, während die Schleife
sich dreht" fällt das nicht auf. Für tausend kleine Aufträge pro Sekunde ist es
der falsche Befehl — dann rechne im Hauptprogramm.

**`TASK_PENDING` zählt, was noch nicht abgeholt ist** — nicht, was noch rechnet.
Ein fertiger, aber nicht abgeholter Auftrag zählt mit. Deshalb ist

```basic
WHILE TASK_PENDING() > 0      ' wartet ewig, wenn danach erst abgeholt wird
WEND
```

falsch: gefragt wird pro Auftrag mit `TASK_READY`. Dasselbe gilt für
`SHELL_PENDING` und `DB_QUERY_PENDING`.

Was der Auftrag selbst mit `PRINT` ausgibt, kommt **nicht** zurück — ein
Auftrag rechnet, er redet nicht. Beispiel:
[examples/170_task.dh](../examples/170_task.dh).


## Eine Datei öffnen: `OPENDOC`

`OPENDOC(pfad$)` öffnet eine **lokale Datei mit ihrem Standardprogramm** —
die geschriebene PDF im Betrachter, die Tabelle in der Tabellenkalkulation.
Das Gegenstück zu `OPENURL`, das absichtlich nur `http://` und `https://`
darf. Begrenzt auf Dokument- und Bildendungen (pdf, png, jpg, txt, csv,
json, xml, html, xlsx, docx, …): `.exe` und Co. sind ein Fehler, kein Start.
Ein **Ordner** geht in der Dateiverwaltung auf (Explorer, Finder).
Für Programme gibt es `SHELL`, mit Absicht getrennt.

Beide Befehle brauchen kein Fenster und gehen auch in einer Laufzeit ohne
Grafik. Ist `DHRT_NO_INPUT` gesetzt (das tut `dhrt test` für jedes Programm),
prüfen sie Datei oder Adresse wie sonst, öffnen aber nichts.

## Ein zweites Fenster: `WINDOW_OPEN`

Drachenhauch kennt **ein OS-Fenster je Prozess** (raylib hält seinen Zustand
global; die Abwägung steht in [entwurf-native-fenster.md](intern/entwurf-native-fenster.md)).
Ein zweites Fenster ist deshalb ein **zweiter `dhrt`**, der sein eigenes
Programm mit eigenem `SCREEN` fährt — mit eigenem Eintrag in der Taskleiste,
auf jedem Monitor, und ein Absturz dort reißt das erste nicht mit. Verbunden
sind beide über einen **zeilenweisen Textkanal**:

```basic
' im Hauptprogramm
DIM k AS INTEGER
k = WINDOW_OPEN("rechnung_fenster.dh", "rechnungen.db", 7)   ' Argumente wie auf der Kommandozeile
WINDOW_SEND(k, "neu")
DIM post AS STRING : post = WINDOW_RECV$(k)                   ' "" wenn nichts da
IF NOT WINDOW_ALIVE(k) THEN PRINT "Fenster ist zu"

' im Kindprogramm (rechnung_fenster.dh)
DIM id AS INTEGER : id = VAL(ARG$(1))
IF PARENT_ALIVE() THEN PARENT_SEND("geaendert " + STR$(id))
IF PARENT_RECV$() = "neu" THEN laden()
```

| Funktion | Zweck |
|---|---|
| `WINDOW_OPEN(datei$[, arg1, …])` → INTEGER | zweiten `dhrt run datei$` starten; Zahlen, Texte, BOOLEAN werden Kommandozeilen-Argumente (`ARGC`/`ARG$`) |
| `WINDOW_SEND(window, text$)` | eine Zeile schicken — vor der Verbindung Gesendetes kommt nach, sobald das Kind `PARENT_*` ruft |
| `WINDOW_RECV$(window)` → STRING | nächste Zeile vom Kind oder `""` |
| `WINDOW_ALIVE(window)` → BOOLEAN | läuft der Prozess noch? |
| `WINDOW_CLOSE(window)` | Prozess beenden |
| `PARENT_SEND(text$)` / `PARENT_RECV$()` | im Kind: an die Eltern / von den Eltern |
| `PARENT_ALIVE()` → BOOLEAN | im Kind: gibt es Eltern, und leben sie? `FALSE`, wenn das Programm allein gestartet wurde — so läuft dasselbe Programm auch ohne Eltern |

Was man wissen muss:

- **Kein geteilter Zustand.** Ein `IMAGE`, ein Feld, ein Objekt gehört einem
  Prozess. Was hinüber soll, wird Text — JSON, wenn es Struktur braucht. Ein
  Dokument liegt in einer Datei oder Datenbank, die beide öffnen. Dieselbe
  Grenze wie bei `TASK_START`, aus demselben Grund.
- **Eine Nachricht ist eine Zeile.** Ein Zeilenumbruch darin ist ein Fehler.
  Die Warteschlange hält 1024 Zeilen, die älteste fällt weg — wer nicht
  liest, blockiert die Gegenseite nicht.
- **Fällt die Verbindung, beendet sich das Kind.** Ein Fenster ohne
  Hauptprogramm wäre ein Zombie, den niemand mehr schließt. Geht das
  Hauptprogramm regulär zu Ende, nimmt es seine Fenster mit.
- **Zeiten, gemessen:** ~0,4 s bis das Kind sein erstes Bild zeigt (ein
  Prozessstart). 1000 Nachrichten in einem Schub hin und zurück: ~60 ms. Eine
  **einzelne** Runde kostet ein bis drei Bilder des Kindes (17–50 ms bei
  60 Hz), weil das Kind seine Post einmal je Bild liest — das ist die Bauart,
  nicht der Kanal; wer es eiliger braucht, setzt im Kind `SETFPS(0)`.
- Der Kanal ist eine TCP-Verbindung auf `127.0.0.1` (Port in der Umgebung
  `DHRT_PARENT_PORT`), nicht stdin/stdout — das Kind darf weiter `PRINT`
  benutzen. Im Web-Bau gibt es keine Prozesse; dort ist `WINDOW_OPEN` ein
  Fehler.

Beispiel: die Rechnungsverwaltung `examples/196_rechnungen.dh` öffnet mit
Strg+F eine Rechnung in `examples/196_rechnung_fenster.dh`; beide arbeiten
auf derselben SQLite-Datei, das Kind meldet `geaendert <id>`, die Verwaltung
schickt `neu`, wenn sie selbst gespeichert hat.

## Mengen

Eine Menge ist eine `MAP OF INTEGER`, deren Werte niemanden interessieren —
kein eigener Typ. Die Befehle nehmen dir den `STR$()`-Umweg und den
Dummy-Wert ab:

```basic
DIM gesehen AS MAP OF INTEGER

SET_ADD(gesehen, id)
IF SET_HAS(gesehen, id) THEN PRINT "kenne ich schon"
PRINT SET_SIZE(gesehen)
```

| Funktion | Zweck |
|---|---|
| `SET_ADD(set, value)` | aufnehmen; schon drin = kein Effekt |
| `SET_HAS(set, value)` → BOOLEAN | Zugehörigkeit |
| `SET_REMOVE(set, value)` → BOOLEAN | entfernen; `TRUE` wenn es drin war |
| `SET_COUNT(set)` → INTEGER | Anzahl der Elemente — bisher `SET_SIZE` |
| `SET_ITEMS(set)` → ARRAY | Elemente in Aufnahme-Reihenfolge |
| `SET_CLEAR(set)` | alle Elemente entfernen |

**Eine Menge führt eine Elementart.** Elemente dürfen `INTEGER` **oder**
`STRING` sein, aber nicht gemischt — die erste Aufnahme legt die Art fest,
jede spätere Abweichung meldet einen Fehler:

```basic
SET_ADD(m, 5)
SET_ADD(m, "5")     ' Fehler: diese Menge enthält Zahlen
```

Das ist Absicht. Intern sind Schlüssel immer Zeichenketten; ohne diese Regel
fielen `5` und `"5"` auf denselben Eintrag, und die Menge hätte danach ein
Element statt zwei — still und ohne Hinweis. Auch `SET_HAS` prüft die Art:
`SET_HAS(zahlen, "5")` ist ein Tippfehler, keine Frage, und stumm `FALSE` zu
liefern wäre die unfreundlichste Antwort darauf.

Dadurch weiß `SET_ITEMS` auch, was es zurückgeben muss: `ARRAY OF INTEGER`
bei einer Zahlen-Menge, `ARRAY OF STRING` bei einer Text-Menge. Nach
`SET_CLEAR` ist die Art wieder offen.

**Die Reihenfolge ist zugesagt**, nicht zufällig: `SET_ITEMS` liefert die
Elemente so, wie sie aufgenommen wurden. Damit sind Ausgaben reproduzierbar.

Weil eine Menge eine MAP bleibt, funktionieren `MAPSIZE`, `MAPKEYS` und die
übrigen Map-Befehle weiterhin darauf — nützlich zum Nachsehen, aber `MAPPUT`
mit einem eigenen Wert umgeht die Elementart-Prüfung. Wer eine Menge will,
bleibt bei den `SET_`-Befehlen.

## CSV

Der häufigste Datenaustausch überhaupt — und mit `SPLIT$` nicht richtig zu
machen. Sobald ein Feld das Trennzeichen enthält, liefert `SPLIT$` zu viele
Felder und sagt nichts davon:

```text
Mueller;"Berlin; Mitte";42      SPLIT$(";") -> vier Felder statt drei
```

| Funktion | Zweck |
|---|---|
| `CSV_PARSE(text$[, separator$])` → ARRAY OF STRING | Text zerlegen, 2D (Zeilen × Spalten); eine Anführung, die nicht schließt, ist ein Fehler mit der Zeile (bis 2026.54 las sie still bis zum Ende) |
| `CSV_LOAD(path$[, separator$[, encoding$]])` → ARRAY OF STRING | Datei lesen, 2D |
| `CSV_FORMAT$(table[, separator$])` → STRING | 2D-Array als CSV-Text |
| `CSV_SAVE(path$, table[, separator$[, encoding$]])` | 2D-Array in eine Datei; auch `CSV_SAVE(table, path$, …)` (das Ding zuerst wie überall, Regel 13) |
| `CSV_ROW$(fields[, separator$])` → STRING | eine einzelne Zeile aus 1D-Array |

```basic
DIM t AS ARRAY OF STRING
t = CSV_LOAD("kunden.csv", ";")

PRINT DIMSIZE(t, 0)     ' Zeilen
PRINT DIMSIZE(t, 1)     ' Spalten
PRINT t[1, 2]           ' zweite Zeile, dritte Spalte
```

**Trennzeichen:** ohne zweites Argument ein Komma. Excel schreibt im deutschen
Gebietsschema `;` — dann `CSV_LOAD(pfad$, ";")`. Es muss genau **ein** Zeichen
sein; alles andere meldet einen Fehler, statt stillschweigend das erste zu
nehmen.

**Anführungszeichen** nach RFC 4180: ein Feld darf Trennzeichen, Zeilenumbrüche
und Anführungszeichen enthalten, wenn es in `"` steht; ein `"` im Feld wird
verdoppelt. Beim Schreiben setzt Drachenhauch Anführungszeichen **nur, wo sie
nötig sind** — unnötige machen die Datei unleserlich und den Diff größer.

**Ungleich lange Zeilen** werden auf die *breiteste* aufgefüllt (mit
Leerstrings), weil ein DH-Array rechteckig sein muss. Abschneiden würde Daten
wegwerfen, ohne es zu sagen.

**Kaputte Dateien** brechen den Import nicht ab: eine fehlende
Schluss-Anführung liest bis zum Dateiende. `\r\n` und `\n` gelten
gleichermaßen als Zeilenende, ein BOM am Dateianfang wird abgeschnitten (sonst
hieße die erste Spalte für immer `﻿Name`).

Beispiel: [examples/169_csv.dh](../examples/169_csv.dh).

### Suchen, aufräumen, zwischenlagern

**Namensmuster** kennen `*` (beliebig viele Zeichen) und `?` (genau eines) —
und ignorieren **immer** Groß-/Kleinschreibung. Windows unterscheidet bei
Dateinamen nicht, Linux schon; wäre das hier plattformabhängig, liefe dasselbe
Programm auf zwei Rechnern unterschiedlich.

```basic
DIM tabellen AS ARRAY OF STRING
tabellen = DIRLIST("daten", "*.csv")          ' nur dieser Ordner
tabellen = DIRLIST_REC("daten", "*.csv")      ' auch alle Unterordner
```

`DIRLIST_REC` liefert **nur Dateien** (Ordner sind keine Nutzlast) als Pfade
relativ zum Startordner, immer mit `/` getrennt — auch unter Windows, damit
eine gespeicherte Liste auf beiden Systemen gleich aussieht. Das Muster gilt
dabei für den Dateinamen, nicht für den ganzen Pfad.

**`RMDIR` löscht ohne zweites Argument nur ein LEERES Verzeichnis.** Ein
Aufruf, der versehentlich einen ganzen Baum wegräumt, ist der teuerste
Tippfehler, den ein Dateibefehl anrichten kann — das Mitlöschen muss man
hinschreiben:

```basic
RMDIR("bau")              ' Fehler, wenn noch etwas drin ist (und sagt es)
RMDIR("bau", TRUE)        ' mit allem, was drin liegt
```

**`FILETIME`** zählt in derselben Zeitrechnung wie das Modul
[`zeit`](module-zeit.md) — Sekunden seit 1970 in Ortszeit. Genau deshalb geht
die Frage, um die es geht:

```basic
IMPORT "zeit"
IF ZEIT_JETZT() - FILETIME("sicherung.zip") > 86400 THEN
    PRINT "Die Sicherung ist älter als ein Tag."
END IF
```

**`TEMPFILE$` legt die Datei sofort leer an**, statt nur einen Namen
auszudenken: sonst könnte zwischen „Name ausgedacht" und „Datei geschrieben"
ein zweiter Lauf denselben Namen bekommen. Aufräumen bleibt Sache des
Programms (`DELETEFILE`).

## Textkodierung

Drachenhauch liest und schreibt Textdateien in **UTF-8**. Das ist die richtige
Vorgabe — nur schreibt Excel auf einem deutschen Windows beim Export als „CSV
(Trennzeichen-getrennt)" eben **Windows-1252**, und eine solche Datei war
früher gar nicht lesbar:

```text
READLINES("kunden.csv")  ->  stream did not contain valid UTF-8
```

Alle Textleser und -schreiber nehmen deshalb als **letztes Argument** eine
Kodierung entgegen:

```basic
DIM t AS ARRAY OF STRING
t = CSV_LOAD("kunden.csv", ";", "cp1252")     ' aus Excel
t = READLINES("alt.txt", "latin1")

WRITEALL("fuer_excel.csv", inhalt, "cp1252")  ' damit Excel es wieder mag

' Zeilenweise (fuer grosse Dateien) gehoert die Angabe ans OPENFILE:
DIM f AS FILE
f = OPENFILE("gross.csv", "r", "cp1252")
```

| Name | auch geschrieben als |
|---|---|
| `utf8` (Vorgabe) | `utf-8` |
| `utf8bom` | `utf-8-bom`, `utf-8-sig` |
| `auto` (nur lesen) | -- |
| `cp1252` | `windows-1252`, `ansi` |
| `latin1` | `iso-8859-1` |

Groß-/Kleinschreibung, Bindestriche und Leerzeichen sind egal — wer eine
Kodierung angibt, hat sie meist irgendwo abgeschrieben.

**Fünf Dinge, die man wissen sollte:**

1. **Ohne Angabe bleibt alles wie bisher** (UTF-8). Kein bestehendes Programm
   ändert sein Verhalten.
2. **Die Fehlermeldung nennt jetzt den Ausweg** — Datei, Zeile, das störende
   Byte und den Hinweis auf `cp1252`. Vorher war es ein durchgereichter
   Rust-Text, der weder sagte, was los ist, noch was man tun kann.
3. **`latin1` kann nie scheitern** (jedes Byte ist ein Zeichen), `cp1252` auch
   nicht — die fünf Byte-Werte, die Windows-1252 offiziell nicht belegt,
   werden auf ihren eigenen Codepunkt abgebildet, so wie es jeder Browser tut.
   Wer eine alte Datei einliest, will sie lesen und nicht an einem
   Steuerzeichen scheitern.
4. **Beim SCHREIBEN ist ein fehlendes Zeichen ein Fehler**, kein `?`. `latin1`
   kennt kein Euro-Zeichen; eine Rechnung, in der daraus unbemerkt ein
   Fragezeichen wird, ist schlimmer als eine, die gar nicht erst entsteht.
   (`cp1252` hat das Euro-Zeichen — genau dafür gibt es beide.)
5. **Ein BOM am Dateianfang fällt immer weg**, in jedem Textleser. Sonst hieße
   die erste Spalte für immer `﻿Name`.

**`auto` ist für Werkzeuge, die fremde Dateien lesen** und vorher nicht wissen,
was sie bekommen: gültiges UTF-8 (auch mit BOM) wird als UTF-8 gelesen, alles
andere als cp1252 -- ASCII ist in beiden gleich, eine Zeile mit Umlauten
entscheidet sich also eindeutig. Ein Nullbyte heißt Binärdatei und ist ein
Fehler mit eigener Meldung (*sieht nach einer Binärdatei aus*), damit ein
Such-Werkzeug sie überspringen kann. Zeilenweise (`OPENFILE`, `STDIN`) wird je
Zeile entschieden. Beim Schreiben ist `auto` ein Fehler -- dort muss man
sagen, was entstehen soll.

```basic
DIM z AS ARRAY OF STRING
TRY
    z = READLINES(pfad, "auto")
CATCH e
    EPRINT("übersprungen: " + e)
END TRY
```

**Wer eine Datei liest UND wieder schreibt** (ein Editor, ein Werkzeug, das
eine Zeile ändert), muss wissen, was `auto` gewählt hat -- sonst wird aus einer
cp1252-Datei beim Sichern stillschweigend UTF-8. Das sagt
`FILE_ENCODING$(pfad$)`: `"utf8"`, `"utf8bom"` (gültiges UTF-8 mit BOM vorn),
`"cp1252"` oder `"binaer"` (Nullbyte, also auch UTF-16). Jeder Name außer
`"binaer"` geht beim Schreiben wieder hinein:

```basic
DIM kod AS STRING : kod = FILE_ENCODING$(pfad)
DIM text AS STRING
DIM f AS FILE : f = OPENFILE(pfad, "r", kod)
text = READALL$(f) : CLOSEFILE(f)
' ... bearbeiten ...
WRITEALL(pfad, text, kod)          ' gleiche Kodierung, gleiches BOM
```

`utf8bom` liest wie `utf8` (das BOM fällt wie immer weg) und setzt beim
Schreiben `EF BB BF` vor die Datei -- nur vor eine **leere**: `WRITE`/
`WRITELINE` und `APPENDFILE` an eine volle Datei schreiben kein zweites.

**Nicht dabei: UTF-16.** Das schreibt Excel bei „Unicode Text (*.txt)". Es
braucht BOM-Erkennung, zwei Byte-Reihenfolgen und Ersatzpaare — eine eigene
Entscheidung, kein Nachtrag zu dieser.

## Datei-I/O

| Funktion | Zweck |
|---|---|
| `FILE_OPEN(path$, mode$[, encoding$])` → FILE | Modi: `"r"` lesen, `"w"` neu schreiben, `"a"` anhängen — bisher `OPENFILE` |
| `FILE_CLOSE(f)` | schließt die Datei — bisher `CLOSEFILE` |
| `FILE_READ_LINE$(f)` → STRING | nächste Zeile (ohne `\n`); am Dateiende `""` wie eine leere Zeile, darum `EOF(f)` fragen — bisher `READLINE` |
| `EOF(f)` → BOOLEAN | TRUE, wenn aus der Datei nichts mehr zu lesen ist: `WHILE NOT EOF(f) : PRINT READLINE(f) : WEND` |
| `FILE_READ$(f[, encoding$])` → STRING | Rest komplett lesen — bisher `READALL$` |
| `FILE_EOF(f)` → BOOLEAN | beim Ende? — bisher `ENDOFFILE` |
| `FILE_WRITE_LINE(f, text$)` | schreibt + `\n` — bisher `WRITELINE` |
| `FILE_WRITE_TEXT(f, text$)` | schreibt ohne `\n` — bisher `WRITE` |
| `FILE_EXISTS(p$)` → BOOLEAN | Datei vorhanden? — bisher `FILEEXISTS` |

Pfadbasiert, ohne FILE-Handle:

| Funktion | Zweck |
|---|---|
| `FILE_WRITE(path$, text$[, encoding$])` | Text komplett schreiben (überschreibt/erzeugt) — bisher `WRITEALL` |
| `FILE_READ_LINES(path$[, encoding$])` → ARRAY OF STRING | Datei als Zeilen-Array lesen — bisher `READLINES` |
| `FILE_READ$(f$[, encoding$])` → STRING | Datei komplett als Text lesen — bisher `READALL$` |
| `FILE_SIZE(path$)` → INTEGER | Größe in Bytes — bisher `FILESIZE` |
| `FILE_ENCODING$(path$)` → STRING | was `"auto"` wählen würde: `utf8`, `utf8bom`, `cp1252` oder `binaer` (siehe Kodierungen) |
| `FILE_DELETE(path$)`, `FILE_RENAME(old$, new$)` | löschen / umbenennen·verschieben — bisher `DELETEFILE`, `RENAME` |
| `FILE_TRASH(path$)` | Datei oder Ordner in den Papierkorb des Systems verschieben statt endgültig löschen (Windows, macOS, Linux nach freedesktop). Ein Laufwerk ohne Papierkorb (Stick, Netz) ist ein Fehler — dort bleibt nur `FILE_DELETE`. Ist ein Ordner zu groß für den Papierkorb, fragt Windows selbst nach, ob er endgültig gelöscht werden soll; bis zur Antwort steht das Programm |
| `FILE_TRASH_RESTORE(path$)` → BOOLEAN | das zuletzt von `path$` in den Papierkorb Verschobene an seinen Platz zurückholen; `FALSE`, wenn dort nichts von hier liegt, ein Fehler, wenn der Platz besetzt ist. Unter macOS nur, was ein Drachenhauch-Programm verschoben hat |
| `TRASH_SIZE()` → INTEGER | wie viele Bytes im Papierkorb des Benutzers liegen (Windows: alle Laufwerke; macOS `~/.Trash`, braucht dort „Festplattenvollzugriff“; Linux `~/.local/share/Trash`) |
| `TRASH_COUNT()` → INTEGER | wie viele Einträge darin liegen (ein Ordner zählt einmal) |
| `TRASH_EMPTY()` | den Papierkorb **endgültig** leeren, ohne Rückfrage — das Programm fragt vorher selbst; ein leerer Papierkorb ist kein Fehler |
| `DISK_FREE(path$)` → INTEGER | freie Bytes auf dem Laufwerk von `path$`, die dieser Benutzer noch beschreiben darf (wie der Explorer bzw. `df` sie zeigt); ein Pfad, den es nicht gibt, ist ein Fehler |
| `DISK_SIZE(path$)` → INTEGER | Größe dieses Laufwerks in Bytes |
| `FILE_SET_TIME(path$, time)` | die Änderungszeit setzen, Sekunden wie bei `FILE_TIME` — `FILE_SET_TIME(b$, FILE_TIME(a$))` überträgt sie; geht auch an Ordnern und schreibgeschützten Dateien |
| `DIR_LIST_INFO(path$, pattern$ = "")` → ARRAY OF TUPLE | je Eintrag `(name$, size, time, kind$)`, nach Namen sortiert: Größe in Bytes (Ordner 0), Zeit wie `FILE_TIME`, `kind$` `"file"`, `"dir"` oder `"link"` (Link oder Junction, ohne ihm zu folgen). Unter Windows liefert schon das Auflisten Größe und Zeit — viel schneller als `FILE_SIZE`/`FILE_TIME` je Datei |
| `DIR_EXISTS(path$)` → BOOLEAN | Verzeichnis vorhanden? — bisher `DIREXISTS` |
| `DIR_LIST(path$, pattern$ = "", recursive = FALSE, kind$ = "all")` → ARRAY OF STRING | Eintragsnamen (sortiert), optional gefiltert; mit `recursive: TRUE` wie `DIRLIST_REC`. `kind$`: `"all"`, `"files"`, `"dirs"` oder `"marked"` (alles, Ordner mit `/` am Ende) — ohne ein `DIR_EXISTS` je Eintrag; rekursiv heißt `"all"` wie bisher nur Dateien — bisher `DIRLIST` |
| `DIR_LIST_REC(path$[, pattern$])` → ARRAY OF STRING | wie oben, aber rekursiv — nur Dateien, Pfade relativ mit `/`. Ein Unterordner, der sich nicht lesen lässt, wird übersprungen (nur die Wurzel ist ein Fehler); Links und Junctions werden nicht betreten — so geht auch ein ganzes Laufwerk — bisher `DIRLIST_REC` |
| `FILE_IS_LINK(path$)` → BOOLEAN | ein symbolischer Link oder (Windows) eine Junction, ohne ihm zu folgen; `FALSE`, wenn es den Pfad nicht gibt |
| `DIR_DELETE(path$[, with_content])` | Verzeichnis löschen (leer; mit `TRUE` samt Inhalt) — bisher `RMDIR` |
| `FILE_TIME(path$)` → INTEGER | zuletzt geändert, Sekunden wie im Modul `zeit` — bisher `FILETIME` |
| `DIR_TEMP$()` → STRING | das Temp-Verzeichnis des Systems — bisher `TEMPDIR$` |
| `DIR_USER_DATA$(app$)` → STRING | der Ordner für die Daten des Benutzers, angelegt, wenn er fehlt: Windows `%APPDATA%\app`, macOS `~/Library/Application Support/app`, sonst `$XDG_DATA_HOME/app` bzw. `~/.local/share/app` — dorthin gehören Datenbank und Einstellungen eines installierten Programms, nicht neben die Exe |
| `DIR_KNOWN$(name$)` → STRING | ein bekannter Ordner des Benutzers, wie das System ihn kennt (auch umgeleitet, etwa nach `D:\Fotos` oder in OneDrive): `"home"`, `"desktop"`, `"documents"`, `"downloads"`, `"pictures"`, `"music"`, `"videos"`, `"onedrive"` (deutsch auch `"bilder"`, `"schreibtisch"` …); unter Linux aus `user-dirs.dirs`; `""`, wenn es den Ordner nicht gibt |
| `FILE_TEMP$([prefix$[, extension$]])` → STRING | freier Name im Temp-Verzeichnis, **leer angelegt** — bisher `TEMPFILE$` |
| `DIR_CREATE(path$)` | Verzeichnis anlegen (inkl. Eltern) — bisher `MKDIR` |
| `FILE_COPY(src$, dst$)` | Datei kopieren — bisher `COPYFILE` |
| `FILE_APPEND(p$, text$[, encoding$])` | Text ans Ende hängen (legt die Datei an) — bisher `APPENDFILE` |
| `PATH_JOIN(a$, b$, …)` → STRING | Pfadteile mit `/` verbinden — bisher `PATHJOIN` |
| `PATH_BASE(p$)` → STRING | letzter Pfad-Bestandteil (Datei-/Ordnername) — bisher `BASENAME` |
| `PATH_DIR(p$)` → STRING | Verzeichnis-Anteil (ohne letzten Bestandteil) — bisher `DIRNAME` |
| `PATH_REAL$(path$)` → STRING | der volle, bereinigte Pfad: absolut, `.`/`..` aufgelöst, in der Schreibweise der Platte; gibt es die Datei nicht, nur absolut gemacht und bereinigt, ohne Fehler (Links und die Schreibweise bleiben dann, wie sie sind — wer zwei Pfade sicher vergleichen will, fragt vorher `FILE_EXISTS`/`DIR_EXISTS` oder nimmt `FILE_SAME`) — bisher `REALPATH$` |
| `FILE_SAME(a$, b$)` → BOOLEAN | meinen beide Pfade dieselbe Datei? Ein Textvergleich irrt bei `/` gegen `\`, bei einem `..` im Pfad, bei kurzen 8.3-Namen und (unter Windows) bei Groß/klein — bisher `SAMEFILE` |

```basic
' Schreiben
DIM out AS FILE
out = OPENFILE("scores.txt", "w")
WRITELINE(out, "Anna 95")
WRITELINE(out, "Bert 78")
CLOSEFILE(out)

' Lesen
IF FILEEXISTS("scores.txt") THEN
    DIM inp AS FILE
    inp = OPENFILE("scores.txt", "r")
    WHILE NOT ENDOFFILE(inp)
        PRINT READLINE(inp)
    WEND
    CLOSEFILE(inp)
END IF

' Pfadbasiert
MKDIR(PATHJOIN("saves", "level1"))
WRITEALL(PATHJOIN("saves/level1", "progress.txt"), "score=42")
DIM zeilen AS ARRAY OF STRING
zeilen = READLINES(PATHJOIN("saves/level1", "progress.txt"))
PRINT FILESIZE(PATHJOIN("saves/level1", "progress.txt"))
```

## Bytes (BUFFER)

`STRING` ist **UTF-8-Text**. Er kann gar nicht jede Bytefolge tragen, und `LEN`
zählt darin Zeichen, nicht Bytes. Sobald es um *Daten* statt um Text geht —
eigene Dateiformate, Bilder, Protokolle, Prüfsummen — braucht es einen zweiten
Typ. Das ist `BUFFER`: eine veränderliche Folge von Bytes.

```basic
DIM b AS BUFFER
b = BUFFER_NEW(4)          ' 4 Bytes, alle 0
BUFFER_SET(b, 0, 222)
PRINT BUFFER_TO_HEX$(b)    ' de000000
```

`BUFFER` braucht **kein `IMPORT`** und ist ein **Referenz-Typ** wie `ARRAY`:
gibt man ihn an eine `SUB`, teilen sich beide Seiten dieselben Bytes.

### Grundlagen

| Funktion | Zweck |
|---|---|
| `BUFFER_NEW(size)` → BUFFER | neuer Puffer, mit Nullen gefüllt |
| `BUFFER_LEN(buffer)` → INTEGER | Länge in **Bytes** |
| `BUFFER_GET(buffer, position)` → INTEGER | Byte 0..255 lesen |
| `BUFFER_SET(buffer, position, byte)` | Byte 0..255 schreiben (verändert in place) |
| `BUFFER_FILL(buffer, byte)` | alles mit einem Byte füllen |
| `BUFFER_RESIZE(buffer, size)` | wächst mit Nullen, schrumpft durch Abschneiden |
| `BUFFER_SLICE(buffer, from, to)` → BUFFER | **Kopie** der Bytes `[from, to)` |
| `BUFFER_CONCAT(a, b)` → BUFFER | neuer Puffer aus beiden |
| `BUFFER_INDEXOF(buffer, needle [, from])` → INTEGER | erste Fundstelle, sonst `-1` |

Wie bei Arrays gilt: **ein Index daneben ist ein Fehler, ein Slice klemmt.**
`BUFFER_GET(b, 99)` auf einen 4-Byte-Puffer wirft; `BUFFER_SLICE(b, 0, 99)`
liefert einfach die vorhandenen 4 Bytes.

Ein Byte außerhalb 0..255 ist ebenfalls ein Fehler und wird **nicht** still
beschnitten — das fiele sonst erst in der fertigen Ausgabedatei auf.

### Text, Hex und Base64

| Funktion | Zweck |
|---|---|
| `BUFFER_FROM_STRING(text$)` → BUFFER | Text als UTF-8-Bytes |
| `BUFFER_TO_STRING$(buffer)` → STRING | Bytes als UTF-8-Text |
| `BUFFER_TO_HEX$(buffer)` / `BUFFER_FROM_HEX(hex$)` | Hex-Text (`"deadbeef"`) |
| `BUFFER_TO_BASE64$(buffer)` / `BUFFER_FROM_BASE64(text$)` | Base64 |

`BUFFER_TO_STRING$` ist **streng**: sind die Bytes kein gültiges UTF-8, gibt es
einen Fehler statt stillschweigend ersetzter Zeichen — ein `?` an der falschen
Stelle fälscht die Daten und fällt erst viel später auf. Für Daten, die gar
kein Text sein sollen, ist `BUFFER_TO_HEX$` das richtige Werkzeug.

`BUFFER_FROM_HEX` erlaubt Leerzeichen (`"de ad be ef"`), weil Hex-Dumps
üblicherweise gruppiert geschrieben werden.

`BUFFER_FROM_BASE64` liefert **rohe Bytes** — im Unterschied zu `BASE64_DECODE`,
das gültiges UTF-8 verlangt und sonst wirft.

### Packen

| Funktion | Zweck |
|---|---|
| `BUFFER_DEFLATE(buffer [, format$])` → BUFFER | Bytes mit Deflate packen (`"zlib"` Vorgabe, `"roh"`) |
| `BUFFER_INFLATE(buffer [, format$])` → BUFFER | gepackte Bytes entpacken (`"zlib"` Vorgabe, `"roh"`) |

Anders als `COMPRESS$`/`DECOMPRESS$` (Text rein, Base64 raus) arbeiten die
beiden auf **rohen Bytes**. Die Vorgabe `"zlib"` ist das Format mit Kopf und
Prüfsumme, in dem Deflate in PDF-Seiten (`/FlateDecode`), PNG-Bildern und
vielen Netzprotokollen steckt; `"roh"` ist der nackte Strom (so liegt er in
ZIP-Archiven). Kaputte Daten sind ein Fehler; entpackt wird höchstens 512 MB,
damit wenige Kilobyte nicht den Speicher sprengen.

### Zahlen packen

| Funktion | Zweck |
|---|---|
| `BUFFER_GET_I16/U16/I32/U32/I64(buffer, position [, order$])` → INTEGER | Ganzzahl lesen |
| `BUFFER_GET_F32/F64(buffer, position [, order$])` → FLOAT | Gleitkomma lesen |
| `BUFFER_SET_I16/U16/I32/U32/I64(buffer, position, value [, order$])` | Ganzzahl schreiben |
| `BUFFER_SET_F32/F64(buffer, position, value [, order$])` | Gleitkomma schreiben |

`reihenfolge$` ist `"le"` (little-endian, **Vorgabe**) oder `"be"`
(big-endian):

```basic
DIM b AS BUFFER
b = BUFFER_NEW(8)
BUFFER_SET_I32(b, 0, 1000)          ' e8030000
BUFFER_SET_I32(b, 4, 1000, "be")    ' 000003e8
PRINT BUFFER_TO_HEX$(b)             ' e8030000000003e8
```

Wer einen Puffer selbst schreibt und wieder liest, kann die Vorgabe ignorieren
— beide Seiten benutzen dieselbe. Die Angabe braucht nur, wer ein **fremdes**
Format bedient: PNG, ZIP und die meisten Netz-Protokolle sind big-endian.

Ein Wert, der nicht in die Breite passt, ist ein Fehler
(`BUFFER_SET_U16(b, 0, 70000)`). Still abgeschnitten käme eine völlig andere
Zahl wieder heraus.

### Binärdateien

| Funktion | Zweck |
|---|---|
| `FILE_READ_BYTES(path$)` → BUFFER | ganze Datei als Bytes — bisher `READALL_BYTES` |
| `FILE_WRITE_BYTES(path$, buffer)` | Bytes in eine Datei (überschreibt) — bisher `WRITEALL_BYTES` |
| `FILE_READ_BLOCK(file, count)` → BUFFER | bis zu `count` Bytes vom Handle — bisher `READ_BYTES` |
| `FILE_WRITE_BLOCK(file, buffer)` | Bytes ans Handle — bisher `WRITE_BYTES` |
| `FILE_SEEK(file, position)` | Position setzen (0 = Anfang) — bisher `SEEK` |
| `FILE_TELL(file)` → INTEGER | aktuelle Position — bisher `TELL` |

```basic
' Stückweise durch eine große Datei, ohne sie ganz in den Speicher zu holen
DIM f AS FILE
DIM stueck AS BUFFER
DIM gesamt AS INTEGER
f = OPENFILE("gross.bin", "r")
REPEAT
    stueck = READ_BYTES(f, 65536)
    gesamt = gesamt + BUFFER_LEN(stueck)
UNTIL BUFFER_LEN(stueck) = 0
CLOSEFILE(f)
PRINT gesamt
```

**`READ_BYTES` liefert am Dateiende weniger als angefordert** — bis hin zu
gar nichts. Das ist kein Fehler, sondern die übliche Abbruchbedingung.

> **Es gibt keine eigenen Binär-Modi `"rb"`/`"wb"`.** Drachenhauch-Dateien sind
> immer byte-genau: es gibt keine CRLF-Übersetzung und kein Ctrl-Z-als-Dateiende
> wie in alten BASICs. Getrennte Modi würden einen Unterschied vorgaukeln, den
> es nicht gibt — `READ_BYTES`/`WRITE_BYTES`/`SEEK` arbeiten auf denselben
> Handles aus `OPENFILE(pfad, "r"/"w"/"a")` wie `READLINE`/`WRITELINE`.
>
> Was es (noch) nicht gibt: einen Modus, der **gleichzeitig** liest und
> schreibt. Wer eine Datei an einer Stelle ändern will, liest sie mit
> `READALL_BYTES`, ändert den Puffer und schreibt ihn mit `WRITEALL_BYTES`
> zurück.

## Betriebssystem

Damit wird aus einem Programm ein **Werkzeug**: es nimmt Argumente entgegen,
liest seine Umgebung, ruft andere Programme auf und sagt seinem Aufrufer, ob es
geklappt hat.

| Funktion | Zweck |
|---|---|
| `ARGC()` → INTEGER | Anzahl der Argumente für dieses Programm |
| `ARG$(number)` → STRING | Argument Nr. `n` (0-basiert); außerhalb → `""` |
| `ARG_PATH$(number)` → STRING | Argument Nr. `n` als **Pfad vom Aufrufort aus** (siehe unten) — bisher `ARGPATH$` |
| `START_DIR$()` → STRING | der Ordner, aus dem das Programm aufgerufen wurde — bisher `STARTDIR$` |
| `ENV_GET$(name$ [, default$])` → STRING | Umgebungsvariable lesen — bisher `GETENV$` |
| `ENV_SET(name$, value$)` | Umgebungsvariable setzen (dieses Programm + seine Kinder) — bisher `SETENV` |
| `SYSTEM_LANGUAGE$()` → STRING | die Sprache des Systems als zwei Buchstaben (`"de"`, `"en"`, `"fr"` …), `""` wenn unbekannt — etwa um die Texte eines Programms zu wählen |
| `RUNTIME_LANGUAGE$()` → STRING | die Sprache, in der die Laufzeit gerade ihre Meldungen schreibt: `"de"` oder `"en"` — `DHRT_LANG`, sonst das System (Deutsch nur auf einem deutschen System) |
| `DIR_CURRENT$()` → STRING | aktuelles Arbeitsverzeichnis — bisher `CWD$` |
| `DIR_CHANGE(path$)` | Arbeitsverzeichnis wechseln — bisher `CHDIR` |
| `SYSTEM_EXE_PATH$()` → STRING | Pfad der laufenden Programmdatei — bisher `EXEPATH$` |
| `MODULE_AVAILABLE(module$)` → BOOLEAN | ist das Modul in dieser Laufzeit dabei? (Hardware-Module fehlen ohne `--hardware`, in `dhrt-mini` auch Grafik, Netz und Datenbank). Fehlt nur ein Teil, gilt: `sprite`, `particles`, `chart` und `m3d` sagen ohne Grafik TRUE (sie rechnen, zeichnen nicht), `midi` ohne das Feature FALSE (Dateien und Noten gehen trotzdem) -- die Warnung beim IMPORT nennt den fehlenden Teil. Ein eigenes Modul: TRUE, wenn es geladen ist oder `IMPORT` es vom Programmordner aus fände -- so fragt ein Programm, bevor es ein anderes startet, das das Modul importiert |
| `MODULE_EVENT_NEXT(module$)` → BOOLEAN | holt das nächste Ereignis eines [eigenen Moduls](eigene-module.md) (FALSE: keins da); danach lesen `MODULE_EVENT_KIND$` und `MODULE_EVENT_DATA$` es. Ist die Warteschlange (10 000) übergelaufen, kommt zuerst `lost` mit der Zahl |
| `MODULE_EVENT_KIND$()` → STRING | die Art des zuletzt geholten Ereignisses (`tick`, `lost` ...) |
| `MODULE_EVENT_DATA$()` → STRING | die Daten des zuletzt geholten Ereignisses |
| `MODULE_EVENT_COUNT(module$)` → INTEGER | wie viele Ereignisse des Moduls warten |
| `EXIT([code])` | sofort beenden, `code` = Rückgabewert (0..255, Vorgabe 0) |
| `EPRINT(text)` | Zeile nach **stderr** statt stdout |
| `SHELL(program$, ...)` → INTEGER | Programm starten, warten, Rückgabewert |
| `SHELL_OUT$(program$, ...)` → STRING | wie `SHELL`, sammelt aber die Ausgabe ein |
| `STDIN([encoding$])` → FILE | die Standardeingabe als Datei-Handle |
| `TERMINAL()` → BOOLEAN | geht die Ausgabe in ein Terminal (nicht in eine Datei, eine Pipe, die IDE)? |
| `TERMINAL_WIDTH()` → INTEGER | Spalten des Terminals, 0 wenn die Ausgabe in keines geht |

```basic
' Ein Werkzeug, das eine Datei erwartet
DIM pfad AS STRING
IF ARGC() < 1 THEN
    EPRINT("Verwendung: zaehle <datei>")
    EXIT(2)
END IF
pfad = ARGPATH$(0)
IF NOT FILEEXISTS(pfad) THEN
    EPRINT("Nicht gefunden: " + pfad)
    EXIT(1)
END IF
PRINT LEN(READLINES(pfad))
```

**Woher die Argumente kommen** — der Unterschied ist wichtig:

| Aufruf | Was das Programm sieht |
|---|---|
| `dhrt run werkzeug.dh -- a b` | `a`, `b` |
| `dhrt run werkzeug.dh a b` | **nichts** |
| `werkzeug.exe a b` (exportiert) | `a`, `b` |

Beim Start über `dhrt` gehört alles hinter einem alleinstehenden `--` dem
Programm, alles davor der Runtime. Ohne `--` bekommt das Programm keine
Argumente. Das ist Absicht: sonst könnte `dhrt` sich keinen eigenen Schalter
mehr zulegen, ohne bestehende Programme zu brechen. Still geschieht es aber
nicht: Wörter hinter der Datei ohne `--` nennt `dhrt run` auf der
Fehlerausgabe, samt dem Aufruf, wie er gemeint war. Die **exportierte `.exe`**
ist selbst das Programm — dort gibt es nichts zu trennen, alle Argumente
gehören ihr, ohne `--`.

**Pfade in Argumenten: `ARGPATH$` statt `ARG$`.** `dhrt run` und die
exportierte `.exe` wechseln beim Start in den Ordner des Programms -- so findet
`LOADIMAGE("assets/held.png")` sein Bild, egal von wo aus gestartet wurde. Ein
relativer Pfad, den der Nutzer aus *seinem* Ordner angibt, zeigt dann aber
ins Leere: `werkzeug.exe daten/obst.txt` sucht `daten/obst.txt` neben der
`.exe`. `ARGPATH$(n)` setzt darum den Aufrufort davor (`STARTDIR$()`); ein
absoluter Pfad, ein leeres Argument und `-` (Standardeingabe) bleiben, wie sie
sind. Für Optionen, Muster und Zahlen bleibt es bei `ARG$`.

| Aufruf aus `C:\arbeit` | `ARG$(0)` | `ARGPATH$(0)` |
|---|---|---|
| `werkzeug.exe daten\obst.txt` | `daten\obst.txt` | `C:\arbeit\daten\obst.txt` |
| `werkzeug.exe D:\x.txt` | `D:\x.txt` | `D:\x.txt` |

Bis 2026.28 kannte die exportierte `.exe` den Aufrufort gar nicht; unter
`dhrt run` stand er schon in der Umgebungsvariablen `DHRT_START_DIR`.

**`EXIT` ist kein Fehler.** Es beendet das Programm sofort und wird von
`TRY`/`CATCH` **nicht** gefangen — ein `EXIT` mitten in einem `TRY`-Block läuft
also wirklich hinaus und landet nicht im `CATCH`. Werte außerhalb 0..255 sind
ein Fehler statt still gekappt zu werden (das Betriebssystem überträgt nur das
untere Byte, aus `EXIT(256)` würde sonst klammheimlich „alles gut").

**`EPRINT` ist ein Builtin, kein Statement** — also mit Klammern
(`EPRINT("text")`, nicht `EPRINT "text"` wie bei `PRINT`).

### Die Standardeingabe: `dir | meinwerkzeug | sort`

`ARG$` liest, was dem Programm *gegeben* wird. `STDIN()` liest, was ihm
*gereicht* wird — und liefert dafür kein neues Lese-Vokabular, sondern ein
ganz normales **FILE-Handle**:

```basic
DIM f AS FILE
DIM z AS STRING
f = STDIN()
WHILE NOT ENDOFFILE(f)
    z = READLINE(f)
    PRINT UPPER$(z)
WEND
```

`READLINE`, `READALL$`, `ENDOFFILE` und `READ_BYTES` gelten also unverändert,
und die Kodierung aus dem Abschnitt oben ebenfalls: `STDIN("cp1252")`.

**Es gibt genau EIN Handle.** Jeder Aufruf von `STDIN()` liefert dasselbe —
zwei wären zwei Lesepuffer auf derselben Leitung: das eine liest voraus, dem
anderen fehlen die Zeilen. Eine zweite Angabe mit einer *anderen* Kodierung ist
darum ein Fehler und nicht still wirkungslos.

**`INPUT` und `STDIN()` lassen sich mischen.** Beide hängen am selben Puffer,
es geht also keine Zeile verloren, wenn ein Programm erst etwas erfragt und
dann den Rest durchreicht.

**`SEEK` und `TELL` gehen hier nicht** — eine Pipe lässt sich nicht
zurückspulen, und beide sagen das auch, statt es zu versuchen.

**`INPUT` bleibt das Werkzeug für den Menschen.** Es druckt seinen Prompt (das
braucht die Editor-Konsole) und liefert am Ende der Eingabe endlos
Leerstrings — es kann das Ende nicht melden. Wer einen Datenstrom verarbeitet,
nimmt `STDIN()`; dort ist `ENDOFFILE` die Abbruchbedingung.

Ein vollständiges Werkzeug, das *beides* kann — Dateien als Argumente **oder**
die Standardeingabe, so wie `wc` und `grep` es tun — steht in
[examples/172_filter.dh](../examples/172_filter.dh).

**`SHELL` nimmt die Argumente einzeln**, nicht als eine Kommandozeile:

```basic
SHELL("git", "commit", "-m", "Nachricht mit Leerzeichen")   ' richtig
```

So gibt es keine Quoting-Regeln zu lernen, und ein Dateiname mit Leerzeichen
zerfällt nicht in zwei Argumente. Wer wirklich eine Shell braucht (Pipes,
Umleitungen), ruft sie ausdrücklich auf — `SHELL("cmd", "/c", "dir | more")` —
und unterliegt dann deren eigenen Quoting-Regeln.

`SHELL` reicht die Ausgabe des Kindprogramms direkt zur Konsole durch;
`SHELL_OUT$` sammelt dessen **stdout** ein und liefert es als STRING, während
sein **stderr** stderr bleibt — sonst mischten sich Fehlermeldungen unbemerkt
in die Nutzdaten.

### Wo liegt das Programm selbst?

`CWD$()` sagt, von **wo aus** gearbeitet wird; `EXEPATH$()` sagt, **was
läuft** — unter `dhrt run spiel.dh` also die Laufzeit, in einem mit
`dhrt --export` gebauten Spiel dessen eigene `.exe`. Beides sind
verschiedene Fragen, und für zwei Dinge zählt die zweite:

```basic
' Dieselbe Laufzeit noch einmal starten -- SHELL kennt "dhrt" nicht als Namen
' der laufenden Runtime, PROCESS_START dagegen schon.
PRINT SHELL_OUT$(EXEPATH$(), "run", "helfer.dh")

' Eine Beilage NEBEN der Exe suchen statt im Startverzeichnis
DIM daten AS STRING
daten = PATHJOIN(DIRNAME(EXEPATH$()), "spielstand.json")
```

### Ein Programm im Hintergrund

`SHELL` und `SHELL_OUT$` warten, bis das Kindprogramm fertig ist. Dauert das
länger als ein Bild, steht alles still. Dafür gibt es dieselbe Sache zum
Nachsehen:

| Funktion | Wirkung |
|---|---|
| `SHELL_START(program$, ...)` → INTEGER | startet im Hintergrund, liefert die Auftragsnummer |
| `SHELL_READY(job)` → BOOLEAN | ist der Prozess fertig? |
| `SHELL_RESULT$(job)` → STRING | stdout abholen, Platz freigeben |
| `SHELL_CODE()` → INTEGER | Rückgabewert des **zuletzt abgeholten** Auftrags |
| `SHELL_ERR$()` → STRING | dessen stderr |
| `SHELL_CANCEL(job)`, `SHELL_PENDING()` | verwerfen / zählen |

```basic
DIM auftrag AS INTEGER
DIM ausgabe AS STRING
auftrag = SHELL_START("git", "log", "--oneline")

WHILE NOT SHELL_READY(auftrag)
    ' ... hier weiterarbeiten, zeichnen, auf Tasten hören ...
    SLEEP(1)
WEND
ausgabe = SHELL_RESULT$(auftrag)
PRINT SHELL_CODE()
```

`SHELL_CODE()` und `SHELL_ERR$()` nehmen **kein** Argument: sie gehören zum
zuletzt abgeholten Auftrag — dasselbe Muster wie `HTTP_STATUS()` zur zuletzt
geholten Antwort. Ein Programm, das gar nicht erst startet, meldet sich beim
**Abholen**, nicht beim Starten.

### Ein Programm mit laufender Ausgabe

`SHELL_START` liefert die Ausgabe erst am Ende. Eine Entwicklungsumgebung
muss zeigen, was ein Programm druckt, *während* es läuft, und ihm Eingaben
schicken — dafür gibt es Prozesse mit Leitung in beide Richtungen:

| Funktion | Wirkung |
|---|---|
| `PROCESS_START(program$, ...)` → INTEGER | startet mit offener Eingabe und Ausgabe; `"dhrt"` als Programm meint diese Runtime selbst. Ein Feld von Texten unter den Argumenten wird ausgebreitet (`PROCESS_START("dhrt", "run", datei$, "--", argumente)`), eine MAP von Texten gibt dem Kind zusätzliche Umgebungsvariablen (nur ihm, nicht dem eigenen Programm) |
| `PROCESS_START_DETACHED(program$, ...)` → INTEGER | startet **losgelöst**: ohne Leitungen und ohne Nummer für die anderen `PROCESS_*`, das Kind läuft weiter, wenn dieses Programm endet (so startet der Startbildschirm der IDE das Studio und schließt sich). Argumente wie bei `PROCESS_START`; liefert die Prozessnummer des Systems |
| `PROCESS_READ$(process)` → STRING | was seit dem letzten Abruf auf stdout kam (leer = nichts Neues) |
| `PROCESS_ERR$(process)` → STRING | dasselbe für stderr |
| `PROCESS_WRITE(process, text$)` | an die Eingabe schicken — ein `INPUT` im Kind braucht das Zeilenende `CHR$(10)` |
| `PROCESS_CLOSE_INPUT(process)` | Eingabe schließen (Dateiende für das Kind) |
| `PROCESS_RUNNING(process)` → BOOLEAN | läuft es noch? |
| `PROCESS_CODE(process)` → INTEGER | Rückgabewert; `-1` solange es läuft oder wenn es abgebrochen wurde |
| `PROCESS_FRONT(process)` | holt das sichtbare Fenster des Kindes nach vorn (Windows; TRUE, wenn es eines gab). Ein Programm im Hintergrund darf sich dort nicht selbst nach vorn holen, das darf nur, wer gerade vorn ist; ohne Fenster bekommt das Kind die Erlaubnis für sein erstes. Anderswo FALSE |
| `PROCESS_KILL(process)`, `PROCESS_CLOSE(process)` | beenden (samt allem, was das Kind selbst gestartet hat — `cmd /C ping ...` beendet auch den `ping`) / den Platz freigeben |
| `PROCESS_LIST()` → ARRAY OF STRING | die Namen aller laufenden Programme des Systems, nicht nur der eigenen Kinder — jeden einmal, sortiert; der Name der ausführbaren Datei ohne Ordner (`"msedge.exe"`, unter Linux und macOS `"firefox"`) |
| `PROCESS_EXISTS(name$)` → BOOLEAN | läuft ein Programm dieses Namens? Unter Windows mit oder ohne `.exe` und ohne Groß/klein; ein Name mit Ordner ist ein Fehler |

```basic
DIM p AS INTEGER
p = PROCESS_START("dhrt", "run", "spiel.dh")
WHILE PROCESS_RUNNING(p)
    DIM t AS STRING : t = PROCESS_READ$(p)
    IF t <> "" THEN PRINT t;          ' zeigen, sobald es kommt
    SLEEP(16)
WEND
PRINT "beendet mit " ; PROCESS_CODE(p)
PROCESS_CLOSE(p)
```

Die Ausgabe kommt in Stücken, nicht in Zeilen — wer Zeilen braucht, sammelt
bis zum nächsten `CHR$(10)` (so macht es die IDE in `ide/ide.dh`). Ein Kind
erbt `DHRT_FRAMES` und die Bildschirmfoto-Variablen **nicht**, sonst stürbe ein
aus der IDE gestartetes Programm nach den Bildern des IDE-Tests. Endet das
Elternprogramm, werden laufende Kinder beendet.

### Sprachdienste für Editoren: `CODE_*`

Dieselben Funktionen, die `dhrt lsp` einem fremden Editor über LSP anbietet —
hier ohne zweiten Prozess und ohne JSON-RPC, für eine IDE in Drachenhauch.
Zeilen und Spalten zählen ab 1, in Zeichen.

| Funktion | Rückgabe | Wirkung |
|---|---|---|
| `CODE_CHECK$(source$[, base$])` | STRING (JSON) | die Front-End-Kette wie `dhrt --check`: eine Liste von `{zeile, spalte, laenge, schwere, meldung}` mit `schwere` = `fehler`/`warnung`; `spalte` (ab 1) und `laenge` sagen, wo in der Zeile die Meldung hingehört -- die Stelle eines Syntaxfehlers, sonst ein in der Meldung genannter Name, sonst die Zeile ohne Einrückung; `base$` = Ordner für `IMPORT "x.dh"` (Vorgabe: das Arbeitsverzeichnis). Zeilen sind die des Puffers, auch bei Importen |
| `CODE_HOVER$(source$, line, column [, base$])` | STRING | Signatur und Beschreibung zum Wort an der Stelle als Markdown; leer, wenn dort kein Wort steht. Mit `base$` (Ordner für IMPORTs, leer = Arbeitsordner) gilt hinter `objekt.` das Mitglied der Klasse des Objekts; dafür wird der Text übersetzt |
| `CODE_COMPLETE(source$, line, column [, base$])` | ARRAY OF STRING | Vorschläge zum Wortanfang links der Stelle: eigene Symbole, Befehle, Schlüsselwörter, Konstanten; mit `base$` hinter `objekt.` nur die Felder, PROPERTYs und Methoden seiner Klasse, hinter einem Namensraum (`kern.`) dessen oberste Definitionen ohne `PRIVATE` |
| `CODE_DEFINITION(source$, line, column)` | TUPLE (zeile, spalte) | wo das Wort definiert ist; `(-1, -1)` ohne Definition in diesem Text |
| `CODE_REFERENCES(source$, line, column)` | ARRAY OF INTEGER | die Zeilen aller Vorkommen |
| `CODE_CLASSES$(source$)` | STRING (JSON) | die Klassen, Structs und Schnittstellen des Textes mit ihren Mitgliedern, ohne zu übersetzen: je Klasse `{"name", "art", "basis", "zusagen", "zeile", "bis", "kommentar", "mitglieder"}` (`basis` = die Klasse hinter `EXTENDS`, `zusagen` = die Schnittstellen hinter `IMPLEMENTS`, bei einer Schnittstelle (`art` = `interface`) die hinter ihrem `EXTENDS`), je Mitglied `{"name", "art", "typ", "kopf", "zeile", "kommentar"}` mit `art` = `feld`/`konstante`/`sub`/`function`/`property` -- GET und SET einer PROPERTY sind ein Mitglied; ein halb getippter Text liefert, was zu lesen ist |
| `CODE_METHOD_CALLS$(source$[, base$])` | STRING (JSON) | alle Methodenaufrufe, deren Klasse der Übersetzer kennt, in einem Lauf: `{"zeile", "name", "klasse", "signatur"}` (Zeile ab 1; `klasse` ist die Klasse, in der die Methode steht, `signatur` ihre Kopfzeile aus dem Quelltext) -- für Parameternamen an Aufrufen; ohne Übersetzung `[]` |
| `CODE_TYPES$(source$[, base$])` | STRING (JSON) | Typ-Hinweise für einen Editor: je Stelle ohne geschriebenen Typ -- heute die Variablen von `FOR EACH` -- `{"zeile", "name", "typ"}` (Zeile ab 1; `MAP` liefert Schlüssel als STRING, in der Paar-Form dazu den Wert); was der Übersetzer nicht weiß, fehlt |
| `CODE_NAMES(source$)` | MAP OF INTEGER | wie oft jeder Name benutzt wird (klein, samt `$`): ohne Kommentare und Zeichenketten und ohne die Stelle, an der eine SUB/FUNCTION ihn definiert -- Aufrufe, FUNCREFs und Methoden hinter einem Punkt zählen |
| `CODE_SYMBOLS$(source$)` | STRING (JSON) | die Gliederung: `{name, art, von, bis, kinder}` — Klassen mit ihren Methoden; `art` ist `class`, `struct`, `interface`, `sub`, `function`, `property` oder `enum` |
| `CODE_FORMAT$(source$ [, indent])` | STRING | der Quelltext formatiert wie durch `dhrt fmt`: Schlüsselwörter groß, Leerraum am Zeilenende weg, mit `indent` (Vorgabe TRUE) die Blöcke neu eingerückt; leer, wenn sich die Quelle nicht lesen lässt (Syntaxfehler) |
| `CODE_RENAME$(source$, line, column, new$)` | STRING | der Quelltext mit dem Namen an dieser Stelle überall in `new$` umbenannt — ganze Wörter, ohne Kommentare und Zeichenketten. Leer, wenn dort kein Name steht, es ein Schlüsselwort ist oder `new$` keiner ist |

```basic
DIM j AS JSON_HANDLE
j = JSON_PARSE(CODE_CHECK$(GUI_TEXT(feld), DIRNAME(pfad)))
DIM i AS INTEGER
FOR i = 0 TO JSON_LEN(j, "") - 1
    PRINT JSON_GET_INT(j, STR$(i) + ".zeile") ; ": " ; JSON_GET_STRING(j, STR$(i) + ".meldung")
NEXT
```

> **`CWD$()` ist nicht das Verzeichnis, aus dem du gestartet hast.** `dhrt`
> wechselt beim Start ins Verzeichnis der `.dh`-Datei (damit
> `LOADIMAGE("assets/…")` von überall funktioniert), die exportierte `.exe`
> ins Exe-Verzeichnis. Ein Pfad, den der Benutzer als Argument übergibt, ist
> also relativ zu *seinem* Verzeichnis, nicht zu `CWD$()` — im Zweifel den
> Benutzer nach einem absoluten Pfad fragen.

## Prüfen und Melden

Damit prüft sich ein Programm selbst — und sagt hinterher, ob es geklappt hat.

| Funktion | Zweck |
|---|---|
| `ASSERT(condition [, message$])` | schlägt fehl, wenn die Bedingung `FALSE` ist |
| `ASSERT_EQ(actual, expected [, message$])` | dasselbe, die Meldung zeigt **beide** Werte |
| `ASSERT_COLLECT(on)` | Sammel-Modus ein/aus (Vorgabe: aus) |
| `ASSERT_COUNT()` → INTEGER | wie viele Prüfungen gelaufen sind |
| `ASSERT_FAILED()` → INTEGER | wie viele davon fehlgeschlagen sind |
| `ASSERT_REPORT()` → INTEGER | Bilanz ausgeben, Zahl der Fehlschläge zurückgeben |
| `LOG_DEBUG/INFO/WARN/ERROR(text)` | Meldung mit Uhrzeit nach **stderr** |

### Zwei Arten zu prüfen

**Vorbedingung im laufenden Programm** — hier soll ein Fehlschlag *abbrechen*.
Das ist die Vorgabe:

```basic
ASSERT(spieler_zahl > 0, "ohne Spieler geht es nicht")
```

Schlägt sie fehl, endet das Programm mit einem Laufzeitfehler samt Datei und
Zeile — genau wie jeder andere Fehler auch.

**Prüfprogramm** — hier will man *alle* Fehler sehen, nicht nur den ersten.
Dafür einmal am Anfang den Sammel-Modus einschalten:

```basic
ASSERT_COLLECT(TRUE)

ASSERT_EQ(punkte(2, 1, 2, 1), 4, "exakt getroffen")
ASSERT_EQ(punkte(1, 0, 0, 1), 0, "falsche Tendenz")
ASSERT(tendenz(1, 0) > 0,       "Heimsieg")

IF ASSERT_REPORT() > 0 THEN
    EXIT(1)
END IF
```

Ausgabe bei einem Fehlschlag:

```
FEHL  Zeile 4: falsche Tendenz: erhalten 2, erwartet 0     <- stderr
FEHLER: 1 von 3 Pruefungen                                 <- stdout
```

Der **Rückgabewert** ist der Punkt: erst damit kann ein Skript, ein Makefile
oder eine CI zwischen „lief durch" und „hat Fehler gefunden" unterscheiden.

**Trennung von stdout und stderr:** die Fehlschläge gehen nach stderr, die
Bilanz nach stdout. Ein `pruefung > bericht.txt` liefert also einen sauberen
Bericht, während die Einzelheiten weiter im Terminal stehen.

> **`ASSERT` verlangt einen `BOOLEAN`.** `ASSERT(anzahl)` ist ein Fehler und
> nicht etwa „wahr, weil nicht null" — eine Prüfung, die aus Versehen immer
> durchgeht, ist schlimmer als gar keine. Also einen Vergleich schreiben:
> `ASSERT(anzahl > 0)`.

> **`ASSERT_EQ` vergleicht wie der `=`-Operator** der Sprache, inklusive
> `1 = 1.0`. Eine zweite Vorstellung davon, wann zwei Werte gleich sind, wäre
> die sicherste Art, Vertrauen in die Prüfungen zu verspielen.

### Melden

```basic
LOG_INFO("Saison 2026 geladen")
LOG_WARN("Kein Netz -- arbeite mit den gespeicherten Daten")
LOG_ERROR("Datenbank nicht lesbar")
```

Ausgabe: `20:45:43 INFO  Saison 2026 geladen` — nach **stderr**, damit `PRINT`
als Nutzdaten durchgereicht werden kann.

Wie viel davon erscheint, steuert die Umgebungsvariable **`DHRT_LOG`** (bisher `DHRT_LOG`, gilt weiter):

| `DHRT_LOG` | was erscheint |
|---|---|
| `debug` | alles |
| *(nicht gesetzt)* / `info` | INFO, WARN, ERROR — **Vorgabe** |
| `warn` | WARN, ERROR |
| `error` | nur ERROR |
| `aus` | nichts |

`LOG_DEBUG` schweigt also, bis jemand es einschaltet — Debug-Meldungen können
im Code stehen bleiben, ohne den Normalbetrieb zuzumüllen:

```bash
DHRT_LOG=debug dhrt run werkzeug.dh
```

## Zeit & Random

| Funktion | Zweck |
|---|---|
| `MILLIS()` → INTEGER | ms seit Programmstart (Stoppuhr) |
| `TIMER()` → FLOAT | dieselbe Uhr in Sekunden |
| `TIME$()` → STRING | aktuelle Uhrzeit `"HH:MM:SS"` |
| `DATE$()` → STRING | aktuelles Datum `"YYYY-MM-DD"` |
| `VERSION$()` → STRING | die Fassung der Laufzeit, die gerade läuft (dieselbe Zahl wie `dhrt --version`) |
| `RND([n])` → FLOAT | Zufallszahl in `[0, 1)` |
| `RND(n)` → INTEGER | Zufalls-INT in `[0, n)` |
| `RND_INT(lo, hi)` → INTEGER | Zufalls-INT in `[lo, hi]` (inklusiv) — bisher `RANDINT` |
| `RANDF(lo, hi)` → FLOAT | Zufalls-FLOAT in `[lo, hi)` |
| `CHOICE(arr)` → T | zufälliges Element eines 1D-Arrays |
| `WEIGHTED_CHOICE(values, weights)` → T | Element aus `values`, gewählt proportional zu `weights` (1D-Arrays gleicher Länge, Gewichte ≥ 0). Loot-Tabellen. |
| `SHUFFLE(arr)` | mischt ein 1D-Array IN PLACE (Fisher-Yates) |
| `RANDOMIZE([seed])` | Zufalls-Seed setzen (ohne Arg: System-Seed; eine Kommazahl wie `TIMER()` geht auch) |

```basic
PRINT TIME$(), " - ", DATE$()

DIM t1 AS INTEGER
t1 = MILLIS()
DIM i AS INTEGER
DIM s AS FLOAT
s = 0.0
FOR i = 0 TO 100000
    s = s + SIN(i * 0.001)
NEXT
PRINT "Zeit: ", MILLIS() - t1, "ms"
' MILLIS ist eine Stoppuhr ab Programmstart, keine Uhrzeit: sie faengt bei 0
' an und laeuft gleichmaessig weiter, auch wenn die Systemzeit springt
' (Zeitumstellung, NTP). Fuer Datum und Uhrzeit ist ZEIT_JETZT() aus dem
' Modul "zeit" zustaendig, das damit auch rechnen kann.

' Reproduzierbare Würfel
RANDOMIZE(42)
FOR i = 1 TO 5
    PRINT RND(6) + 1
NEXT
```

## Typen & Encoding

| Funktion | Zweck |
|---|---|
| `TYPEOF(x)` → STRING | Laufzeit-Typname, z.B. `"INTEGER"`, `"STRING"`, `"VEC3"`, `"MAT4"`. Bei einer Instanz der **Klassenname** in Grossbuchstaben (`"HUND"`) |
| `IS_NUM(x)`, `IS_INT(x)`, `IS_STR(x)`, `IS_BOOL(x)` → BOOLEAN | Typ-Prädikate (Bool ist KEINE Zahl) — bisher `ISNUM`, `ISINT`, `ISSTR`, `ISBOOL` |
| `BASE64_ENCODE(s$)` → STRING | UTF-8-Text Base64-kodieren |
| `BASE64_DECODE(s$)` → STRING | Base64 zu UTF-8-Text (wirft bei ungültiger Eingabe) |
| `CRC32(s$)` → INTEGER | CRC-32-Prüfsumme der UTF-8-Bytes |
| `HASH(s$)` → INTEGER | stabiler 64-Bit-Hash (FNV-1a) — Save-Integrität, Buckets |

```basic
PRINT TYPEOF(3.0)                       ' FLOAT
PRINT TYPEOF(NEW Hund())                ' HUND -- nicht "OBJECT"
PRINT ISINT(5), ISINT(3.0)              ' TRUE FALSE
PRINT BASE64_ENCODE("Hi!")              ' "SGkh"
PRINT BASE64_DECODE("SGkh")             ' "Hi!"
PRINT CRC32("hello")                    ' 907060870
```

## Prüfsummen und Identität

`CRC32` und `HASH` oben sind zum **Wiedererkennen** da — sie sagen „vermutlich
dieselben Daten". Sobald jemand die Antwort *fälschen* könnte, reichen sie
nicht: Signaturen, Tokens, Belege, Passwort-Ableitungen brauchen etwas
anderes.

| Funktion | Zweck |
|---|---|
| `SHA256$(data)` → STRING | SHA-256 als Hex (64 Zeichen) |
| `SHA1$(data)` → STRING | SHA-1 — nur für Verträglichkeit mit Bestehendem |
| `MD5$(data)` → STRING | MD5 — nur für Verträglichkeit |
| `SHA256_FILE$(path$)`, `SHA1_FILE$`, `MD5_FILE$` → STRING | dasselbe für eine Datei, blockweise gelesen |
| `HMAC_SHA256$(key, data)` → STRING | Signatur mit geheimem Schlüssel |
| `SECURE_EQUALS(a, b)` → BOOLEAN | Vergleich in konstanter Zeit |
| `UUID4$()` → STRING | zufällige eindeutige Kennung |
| `RANDOM_BYTES(count)` → BUFFER | Zufallsbytes vom Betriebssystem |

`daten` und `schluessel` dürfen `STRING` (dann die UTF-8-Bytes) oder `BUFFER`
sein — eine Signatur bildet man über die Bytes, die wirklich übertragen werden,
und die liegen bei einem Datei-Upload als `BUFFER` vor.

```basic
PRINT SHA256$("abc")
' ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad

PRINT SHA256_FILE$("grosses_archiv.zip")   ' liest blockweise, egal wie groß
```

### Eine Signatur prüfen

Der Fall, für den das alles da ist — ein Dienst schickt Daten und eine
Signatur, das Programm rechnet nach:

```basic
DIM erwartet AS STRING
erwartet = HMAC_SHA256$(geheimnis, nutzlast)

IF SECURE_EQUALS(erwartet, signatur_aus_der_kopfzeile) THEN
    PRINT "echt"
ELSE
    PRINT "gefälscht oder verändert"
END IF
```

> **`SECURE_EQUALS` statt `=`.** Ein gewöhnlicher Vergleich bricht beim ersten
> ungleichen Zeichen ab. Wer eine Signatur erraten will, misst die Zeit und hat
> sie nach ein paar hundert Versuchen Zeichen für Zeichen. `SECURE_EQUALS`
> läuft immer vollständig durch. Das ist genau bei dem Vergleich wichtig, für
> den `HMAC_SHA256$` überhaupt existiert.

### Zufall, der kein Spiel ist

```basic
DIM token AS STRING
token = BUFFER_TO_HEX$(RANDOM_BYTES(32))
```

> **`RANDOM_BYTES` ist nicht `RND`.** `RND` hängt an `RANDOMIZE`: dieselbe Saat
> liefert dieselbe Folge. Für ein Würfelspiel ist das richtig und sogar
> erwünscht (reproduzierbare Level) — für ein Passwort, einen Sitzungs-Schlüssel
> oder ein Salz wäre es ein Fehler. `RANDOM_BYTES` kommt aus der Zufallsquelle
> des Betriebssystems und lässt sich von `RANDOMIZE` nicht beeindrucken.

> **`MD5$` und `SHA1$` gelten als gebrochen.** Sie stehen hier, weil man sie
> zum Mitspielen braucht — ETags, alte Prüfsummen-Listen, git-Objektnamen. Für
> eine *eigene* Sicherheitsentscheidung ist `SHA256$` die Antwort.

### Texte und Bytes verschlüsseln

| Funktion | Zweck |
|---|---|
| `CRYPTO_ENCRYPT_TEXT$(text, key)` → STRING | verschlüsselt einen Text; das Ergebnis ist Base64 und passt in JSON, INI oder eine Datenbank |
| `CRYPTO_DECRYPT_TEXT$(text, key)` → STRING | macht daraus wieder den Text |
| `CRYPTO_ENCRYPT(data, key)` → BUFFER | verschlüsselt Bytes (`BUFFER`) oder einen Text |
| `CRYPTO_DECRYPT(data, key)` → BUFFER | entschlüsselt sie |
| `CRYPTO_KEY(password, salt)` → BUFFER | macht aus einem Passwort einen Schlüssel für viele Nachrichten |

`key` ist entweder ein **Passwort** (`STRING`) oder ein **Schlüssel** aus genau
32 Bytes (`BUFFER`):

```basic
DIM geheim AS STRING
geheim = CRYPTO_ENCRYPT_TEXT$("Kontostand: 12,34 €", "ein langer Satz")
PRINT geheim                       ' jedes Mal anders, auch bei gleichem Text

TRY
    PRINT CRYPTO_DECRYPT_TEXT$(geheim, "ein langer Satz")
CATCH e
    PRINT e      ' ... falsches Passwort oder veraenderte Daten
END TRY
```

Ein falsches Passwort und ein einziges verändertes Byte sind ein Fehler, nie
falsche Daten. Welches von beiden es war, lässt sich nicht unterscheiden.

**Mit einem Passwort dauert jeder Aufruf mit Absicht spürbar lange** (rund eine
Zehntelsekunde, 64 MB Speicher), damit niemand Millionen Passwörter
durchprobieren kann. Für viele Nachrichten, etwa übers Netz, macht man den
Schlüssel einmal und nimmt dann ihn:

```basic
' Beide Seiten kennen Passwort und Salz und kommen auf denselben Schlüssel.
DIM schluessel AS BUFFER = CRYPTO_KEY("ein langer Satz", "mein-programm-v1")
DIM paket AS BUFFER = CRYPTO_ENCRYPT("Hallo", schluessel)
PRINT BUFFER_TO_STRING(CRYPTO_DECRYPT(paket, schluessel))

DIM zufaellig AS BUFFER = RANDOM_BYTES(32)     ' oder ganz ohne Passwort
```

Das Salz ist nicht geheim, es muss nur mindestens 8 Bytes haben und auf beiden
Seiten gleich sein. Ein eigenes je Programm oder Nutzer verhindert, dass sich
fertige Listen vorberechneter Schlüssel lohnen.

Gerechnet wird mit **Argon2id** (64 MB, drei Durchgänge) und
**XChaCha20-Poly1305**, denselben Verfahren wie im Modul
[vault](modul-vault.md). `vault` ist der richtige Weg für Dateien hinter einem
Passwort, das man später ändern will.

> **Was es nicht kann.** Ein Passwort oder Schlüssel, der im Programm steht,
> lässt sich aus dem Programm herauslesen. Ein Spielstand ist damit vor
> neugierigen Blicken geschützt, nicht vor jemandem, der es ernst meint. Wer
> eine alte Nachricht noch einmal schickt, schickt eine gültige: dagegen hilft
> eine laufende Nummer im Inhalt. Und die Länge verrät, wie lang der Text war.

## Spiel-Helfer

| Funktion | Zweck |
|---|---|
| `COLLIDES(x1, y1, w1, h1, x2, y2, w2, h2)` → BOOLEAN | AABB-Kollision zweier Rechtecke. Berührungen zählen nicht (Kanten gleich → FALSE). |

```basic
DIM held_x AS FLOAT
DIM held_y AS FLOAT
held_x = 100.0
held_y = 50.0

IF COLLIDES(held_x, held_y, 16, 16, 110, 60, 16, 16) THEN
    PRINT "Treffer!"
END IF
```

Für komplexere Sprite-Kollision siehe [Sprite-Modul](module-sprite.md) mit `SPRITE_COLLIDES`.

## Aliase & Namenskonventionen

**BASIC-Aliase** (gleiches Verhalten, klassische Schreibweise):

| Alias | Kanonisch |
|---|---|
| `SGN(number)` | `SIGN(x)` |
| `SQRT(number)` | `SQR(x)` |

Container-Methode `arr.join(trenner)` ≡ `JOIN$(arr, trenner)`.

**Konventionen / Stolpersteine** (bewusst NICHT umbenannt — nur zur Klarstellung):

- **`$`-Suffix nur im Core.** String-Builtins der Kernsprache gibt es mit und
  ohne `$` (`UPPER$` ≡ `UPPER`, `LEFT$` ≡ `LEFT`, …). **Modul-Builtins** führen
  kein `$` (z.B. `JSON_GET_STRING`, nicht `JSON_GET_STRING$`).
- **Zwei Sound-APIs.** `PLAYSOUND`/`STOPSOUND` (Core, einfach) und das
  `audio`-Modul (`AUDIO_PLAY`/`AUDIO_STOP`/Channels/Fades). `AUDIO_*`-Objekte
  sind mit `PLAYSOUND` kompatibel. Beide bleiben — `audio` ist die mächtigere.
- **Suffix `2` ist mehrdeutig** und kontextabhängig: `PHYSICS_DISTANCE2` =
  *quadrierte* Distanz (schneller), `LINE3D`/Vec2-Funktionen meinen *2D*, und
  `VEC2_*` ist der Typname. Kein einheitliches Schema — am Funktionsnamen ablesen.
- **`SPRITE_COLLIDE` und `SPRITE_COLLIDES`** sind derselbe Befehl mit
  denselben Parametern (`sp1, sp2`), ebenso `BATCH_DRAW` und `ATLAS_DRAW`,
  `EOF` und `ENDOFFILE`. Auf den Core-`COLLIDES` (AABB von Rohwerten)
  achten — anderer Anwendungsfall.
- **`CAMERA_X` (2D) vs `CAMERA3D_X`.** Das 2D-`camera`-Modul und die native
  3D-Kamera (`g3d`) haben getrennte Getter — nicht verwechseln.
