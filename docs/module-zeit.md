# Modul `zeit`

Rechnen mit Datum und Uhrzeit. `DATE$()` und `TIME$()` liefern Text — gut zum
Anzeigen, unbrauchbar zum Rechnen. Sobald ein Programm „15 Minuten vor
Anpfiff", „noch 2:15 h" oder „welcher Wochentag ist das" wissen will, braucht
es Zahlen. Genau das macht dieses Modul: Text rein, Zahl raus, rechnen, Text
zurück.

```basic
IMPORT "zeit"
```

## Das Modell: ein Zeitpunkt ist eine Zahl

Ein Zeitpunkt ist ein `INTEGER` — **Sekunden seit dem 1. Januar 1970**, in
**Ortszeit**. Mehr steckt nicht dahinter, und das ist der ganze Trick:

- **Später** heißt *größer*. `IF anstoss > jetzt THEN` ist der ganze Vergleich.
- **Rechnen** heißt Addieren. 15 Minuten sind `15 * 60`, ein Tag ist `86400`.
- **Kein Sonderfall.** Monatsenden, Jahreswechsel und Schaltjahre stecken in
  der Umrechnung, nicht in deinem Programm.

Ortszeit heißt: `ZEIT_TEXT$(ZEIT_JETZT())` zeigt dieselbe Uhrzeit wie deine
Armbanduhr, und `DATE$() + " " + TIME$()` liefert denselben Text. Beim Rechnen
über eine Zeitumstellung hinweg zählt das Modul echte Sekunden, nicht
Zifferblatt-Stunden.

Die Ortszeit kommt unter Windows aus der Systemeinstellung, unter macOS und
Linux aus der C-Bibliothek (Umgebungsvariable `TZ`, sonst `/etc/localtime`),
im Browser aus der Zeitzone des Browsers. Bis 2026.31 galt außerhalb von
Windows schlicht UTC: `TIME$()` ging in Berlin im Sommer zwei Stunden nach,
und `ZEIT_PARSE("…Z")` rechnete nicht um.

## Text und Zeitpunkt

| Funktion | Wirkung |
|---|---|
| `TIME_NOW()` → INTEGER | jetzt, als Zeitpunkt — bisher `ZEIT_JETZT` |
| `TIME_UNIX()` → FLOAT | jetzt als **Unix-Zeit**: Sekunden seit 1970 in UTC, mit Bruchteil (wie Pythons `time.time()`) — bisher `ZEIT_UNIX` |
| `TIME_FROM_UNIX(unix_seconds)` → INTEGER | Unix-Sekunden zu Zeitpunkt in Ortszeit (samt Sommerzeit jenes Tages) — bisher `ZEIT_AUS_UNIX` |
| `TIME_TO_UNIX(time)` → INTEGER | Zeitpunkt in Ortszeit zu Unix-Sekunden — bisher `ZEIT_NACH_UNIX` |
| `TIME_PARSE(text$)` → INTEGER | Text zu Zeitpunkt; bricht bei Unlesbarem ab — bisher `ZEIT_PARSE` |
| `TIME_CAN_PARSE(text$)` → BOOLEAN | ließe sich der Text lesen? (fragt, bricht nicht ab) — bisher `ZEIT_LESBAR` |
| `TIME_TEXT$(time)` → STRING | Zeitpunkt als `JJJJ-MM-TT hh:mm:ss` — bisher `ZEIT_TEXT$` |
| `TIME_FROM_PARTS(year, month, day [, hour, minute, second])` → INTEGER | Zeitpunkt aus Einzelwerten — bisher `ZEIT_AUS_TEILEN` |

`ZEIT_PARSE` versteht die Schreibweisen, die einem in Datenbanken und Web-APIs
begegnen:

```basic
IMPORT "zeit"

PRINT ZEIT_TEXT$(ZEIT_PARSE("2026-08-28 20:30:00"))   ' Normalform
PRINT ZEIT_TEXT$(ZEIT_PARSE("2026-08-28T20:30:00"))   ' ISO mit T
PRINT ZEIT_TEXT$(ZEIT_PARSE("2026-08-28 20:30"))      ' ohne Sekunden
PRINT ZEIT_TEXT$(ZEIT_PARSE("2026-08-28"))            ' nur Datum = 00:00:00
PRINT ZEIT_TEXT$(ZEIT_PARSE("2026-08-28T18:30:00Z"))  ' mit Zeitzone
PRINT ZEIT_TEXT$(ZEIT_PARSE("Fri, 28 Aug 2026 20:30:00 +0200"))  ' RSS, HTTP, E-Mail
```

**Mit Zeitzone ist der Text ein fester Zeitpunkt** und wird in die Ortszeit
dieses Rechners umgerechnet -- an einem Rechner in Mitteleuropa ergeben die
letzten beiden Zeilen im August `2026-08-28 20:30:00`. Verstanden werden `Z`,
`+02:00`, `+0200`, `-05:00`, `UTC`/`GMT`/`UT`, die US-Zonen `EST`/`EDT`,
`CST`/`CDT`, `MST`/`MDT`, `PST`/`PDT` und `CET`/`CEST`/`MEZ`/`MESZ`; ein
unbekannter Zonenname ist nicht lesbar statt still falsch. Die Sommerzeit gilt
für den Tag des Zeitstempels, nicht für heute. **Ohne Zeitzone** gilt der Text
als Ortszeit. Bis 2026.27 wurde ein Zonen-Anhang abgeschnitten -- `18:30Z`
galt als 18:30 Ortszeit --, und das RFC-822-Datum der RSS-Feeds war gar nicht
lesbar.

Unlesbares bricht mit Klartext ab statt still `-1` zu liefern — ein kaputtes
Datum fällt sonst erst viel später als unsinniges Ergebnis auf. Wo Eingaben
unsicher sind, erst fragen:

```basic
IMPORT "zeit"

DIM eingabe AS STRING
eingabe = "naechsten Dienstag"
IF ZEIT_LESBAR(eingabe) THEN
    PRINT ZEIT_TEXT$(ZEIT_PARSE(eingabe))
ELSE
    PRINT "Bitte als JJJJ-MM-TT hh:mm eingeben."
END IF
```

`ZEIT_TEXT$` und `ZEIT_PARSE` sind Umkehrungen voneinander. Die Normalform ist
dieselbe, die SQLite als Textspalte richtig sortiert — Zeitpunkte lassen sich
also so in die Datenbank schreiben und wieder herausrechnen.

## Rechnen

| Funktion | Wirkung |
|---|---|
| `TIME_ADD(time, seconds)` → INTEGER | Sekunden dazu (negativ = zurück) — bisher `ZEIT_PLUS` |
| `TIME_DIFF(time, earlier)` → INTEGER | Abstand in Sekunden (negativ, wenn `time` früher liegt) — bisher `ZEIT_DIFF` |
| `TIME_DURATION$(seconds)` → STRING | Sekunden als lesbare Spanne — bisher `ZEIT_DAUER$` |

```basic
IMPORT "zeit"

DIM anstoss AS INTEGER
anstoss = ZEIT_PARSE("2026-08-28 20:30:00")

' Tippschluss: eine Viertelstunde vor Anpfiff
DIM schluss AS INTEGER
schluss = ZEIT_PLUS(anstoss, -15 * 60)
PRINT "Tippschluss: "; ZEIT_TEXT$(schluss)

' Darf noch getippt werden?
IF ZEIT_JETZT() < schluss THEN
    PRINT "Noch "; ZEIT_DAUER$(ZEIT_DIFF(schluss, ZEIT_JETZT())); " Zeit."
ELSE
    PRINT "Tippschluss ist vorbei."
END IF
```

`ZEIT_DAUER$` wählt die Einheit nach der Größe, damit die Anzeige nicht in
Sekundenzahlen ertrinkt:

| Sekunden | Ausgabe |
|---|---|
| `45` | `45 s` |
| `720` | `12 min` |
| `8100` | `2:15 h` |
| `86400` | `1 Tag` |
| `259200` | `3 Tage` |
| `-3600` | `vor 1:00 h` |

Negative Werte bekommen ein `vor` — dieselbe Funktion beantwortet damit „noch
wie lange" und „wie lange her".

## Teile lesen und anzeigen

| Funktion | Wirkung |
|---|---|
| `TIME_PART(time, part$)` → INTEGER | ein Feld: `jahr`, `monat`, `tag`, `stunde`, `minute`, `sekunde`, `wochentag`, `woche`, `wochenjahr`, `jahrestag` — bisher `ZEIT_TEIL` |
| `TIME_WEEKDAY(time)` → INTEGER | 1 = Montag … 7 = Sonntag — bisher `ZEIT_WOCHENTAG` |
| `TIME_FORMAT$(time, pattern$)` → STRING | Zeitpunkt nach Muster — bisher `ZEIT_FORMAT$` |

Die Muster stehen in derselben Sprache wie die Anzeige selbst:

| Muster | Bedeutung | Beispiel |
|---|---|---|
| `JJJJ` | Jahr, vierstellig | `2026` |
| `MM` | Monat, zweistellig | `08` |
| `MONAT` | Name des Monats | `August` |
| `TT` | Tag, zweistellig | `28` |
| `hh` | Stunde, zweistellig | `20` |
| `mm` | Minute, zweistellig | `30` |
| `ss` | Sekunde, zweistellig | `00` |
| `WT` | Wochentag kurz | `Fr` |
| `WTAG` | Wochentag ausgeschrieben | `Freitag` |

```basic
IMPORT "zeit"

DIM a AS INTEGER
a = ZEIT_PARSE("2026-08-28 20:30:00")

PRINT ZEIT_FORMAT$(a, "TT.MM.JJJJ")             ' 28.08.2026
PRINT ZEIT_FORMAT$(a, "WT TT.MM. hh:mm")        ' Fr 28.08. 20:30
PRINT ZEIT_FORMAT$(a, "WTAG, TT.MM.JJJJ hh:mm") ' Freitag, 28.08.2026 20:30
PRINT ZEIT_WOCHENTAG(a)                         ' 5
```

Ohne Muster (`""`) kommt die Normalform heraus, genau wie bei `ZEIT_TEXT$`.

**Die Schreibweise von C, Python und PHP geht auch:** `%Y` `%m` `%d` `%H` `%M`
`%S`, dazu `%y` (Jahr zweistellig), `%b`/`%B` (Monat kurz/lang), `%a`/`%A`
(Wochentag kurz/lang), `%j` (Tag im Jahr, `001` bis `366`), `%V`
(Kalenderwoche) mit `%G` (deren Jahr) und `%%`. Beide Schreibweisen lassen
sich mischen: `"KW %V, TT. MONAT"`.
Die Namen (`MONAT`, `WT`, `WTAG`, `%a`, `%A`, `%b`, `%B`) folgen der Sprache der Laufzeit wie
der Kalender der gui: auf einem englischen System `Th`/`Thursday` statt
`Do`/`Donnerstag`.
`ZEIT_FORMAT$(a, "%Y-%m-%d %H:%M:%S")` ist dasselbe wie die Normalform. Ein
`%`-Platzhalter, den es nicht gibt (`%Q`), ist ein **Fehler** -- bis 2026.30
kam er wörtlich wieder heraus, und eine CSV-Datei bekam in jeder Zeile den
Text `%Y-%m-%d` statt eines Datums.

`ZEIT_WOCHENTAG` zählt ab Montag, weil ein Spieltag am Wochenende sonst über
zwei Zahlen läuft: Montag 1 … Sonntag 7.

## Kalenderwoche

`TIME_PART(t, "woche")` und `%V` zählen nach ISO 8601, wie Kalender in
Deutschland: Die Woche beginnt am Montag und gehört zu dem Jahr, in dem ihr
Donnerstag liegt. Um Neujahr weicht ihr Jahr darum vom Datum ab:

```basic
IMPORT "zeit"
DIM t AS INTEGER
t = TIME_PARSE("2027-01-01")
PRINT TIME_FORMAT$(t, "KW %V/%G")      ' KW 53/2026
PRINT TIME_PART(t, "woche")            ' 53
PRINT TIME_PART(t, "wochenjahr")       ' 2026
```

Zur Woche gehört also immer `%G` oder `"wochenjahr"`, nie `%Y`.

## Andere Zeitzonen

| Funktion | Wirkung |
|---|---|
| `TIME_TO_ZONE(time, zone$)` → INTEGER | was die Uhr in einer anderen Zeitzone zu diesem Zeitpunkt zeigt |
| `TIME_FROM_ZONE(time, zone$)` → INTEGER | umgekehrt: eine Uhrzeit von dort in die eigene Ortszeit |
| `TIME_ZONES()` → ARRAY OF STRING | die Namen aller Zeitzonen |

Eine Zone heißt nach einer Stadt (`"Europe/Berlin"`, `"America/New_York"`)
oder `"UTC"`. Sommer- und Winterzeit stecken darin:

```basic
IMPORT "zeit"
DIM anruf AS INTEGER
anruf = TIME_FROM_ZONE(TIME_PARSE("2026-07-01 09:00"), "America/New_York")
PRINT TIME_FORMAT$(anruf, "hh:mm")                               ' in Berlin: 15:00
PRINT TIME_FORMAT$(TIME_TO_ZONE(anruf, "Asia/Tokyo"), "hh:mm")   ' 22:00
```

Das Ergebnis von `TIME_TO_ZONE` ist zum Anzeigen da. Mit `TIME_NOW()`
vergleicht man es nicht, denn dort gilt die eigene Ortszeit. In der Stunde,
die es bei der Umstellung auf Sommerzeit nicht gibt, nimmt `TIME_FROM_ZONE`
die Zeit danach, in der doppelten im Herbst die erste. Die Regeln stecken in
der Laufzeit; ändert ein Land seine Zeitzone, kommt das mit einer neuen
Fassung von Drachenhauch.

## Beispiel: Countdown im Fenster

Ein Zeitpunkt als Zahl, jede Sekunde neu angezeigt — mehr braucht ein
Countdown nicht.

```basic
IMPORT "zeit"

DIM anstoss AS INTEGER
anstoss = ZEIT_PARSE("2026-08-28 20:30:00")

SCREEN(400, 120, "Anpfiff")
WHILE NOT QUITREQUESTED()
    CLS(RGB(20, 24, 32))
    DIM rest AS INTEGER
    rest = ZEIT_DIFF(anstoss, ZEIT_JETZT())
    IF rest > 0 THEN
        TEXT(20, 30, "Anpfiff in " + ZEIT_DAUER$(rest), RGB(240, 240, 240))
    ELSE
        TEXT(20, 30, "Laeuft seit " + ZEIT_DAUER$(-rest), RGB(120, 220, 140))
    END IF
    TEXT(20, 60, ZEIT_FORMAT$(anstoss, "WTAG, TT.MM.JJJJ hh:mm"), RGB(160, 170, 190))
    FLIP()
WEND
```

## Fallstricke

- **Zeitpunkte sind Ortszeit.** Ein Zeitpunkt, der auf einem Rechner in Berlin
  entsteht, ergibt auf einem Rechner in Tokio dieselbe *Zahl* nur, wenn beide
  denselben Text lesen — und dieselbe Zahl zeigt dort eine andere Uhrzeit.
  Wer über Zeitzonen hinweg vergleicht, speichert den Text mit Zeitzone
  (`2026-08-28T18:30:00Z`), nicht die Zahl.
- **`MILLIS()` ist etwas anderes und lässt sich nicht umrechnen.** Es ist die
  Stoppuhr für Frame-Zeiten und Timer. Wer `MILLIS() / 1000` mit
  `ZEIT_JETZT()` vergleicht, liegt um den Zeitzonen-Versatz daneben —
  gemessen am 16.08.2026 in Mitteleuropa: `MILLIS()/1000 = 1786883970`,
  `ZEIT_JETZT() = 1786891170`, also **zwei Stunden Unterschied**. Für Datum
  und Uhrzeit immer `ZEIT_JETZT()`.
- **Unix-Zeit ist UTC, ein Zeitpunkt ist Ortszeit.** Andere Programme, Web-APIs
  und viele Dateiformate schreiben Unix-Sekunden. Die liest man mit
  `ZEIT_AUS_UNIX` ein und schreibt sie mit `ZEIT_NACH_UNIX` (oder für
  „jetzt“ mit `ZEIT_UNIX()`) -- die Zahl von `ZEIT_JETZT()` dort
  hineinzuschreiben, läge um den Zeitzonen-Versatz daneben. In der Stunde,
  die es bei der Umstellung auf Sommerzeit nicht gibt, oder der doppelten im
  Herbst liefert `ZEIT_NACH_UNIX` eine der beiden möglichen Antworten.
- **Ein Tag ist nicht immer 86400 Sekunden.** An den Umstellungstagen sind es
  23 oder 25 Stunden. `ZEIT_PLUS(t, 86400)` addiert exakt 86400 Sekunden — das
  ist an diesen zwei Tagen im Jahr nicht dieselbe Uhrzeit am Folgetag. Wenn es
  auf die Uhrzeit ankommt, über `ZEIT_TEIL`/`ZEIT_AUS_TEILEN` gehen.
- **Vor 1970** sind Zeitpunkte negativ. Das Rechnen stimmt trotzdem.

## In der nativen Runtime (dhrt)

`zeit` ist vollständig in Rust umgesetzt (`rust/drachenhauch_runtime/src/zeit.rs`),
ohne zusätzliche Abhängigkeit und ohne Cargo-Feature — das Modul ist in jedem
Build dabei, auch in konsolenreinen. Die Umrechnung Datum ↔ Tage rechnet mit
dem bürgerlichen Kalender (Schaltjahr-Regel inklusive der 100/400-Ausnahme).
