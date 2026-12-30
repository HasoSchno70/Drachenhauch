# Die Werkzeuge um die Sprache

`dhrt` führt nicht nur aus. Diese Seite sammelt, was daneben steht: prüfen,
testen, formatieren, nachsehen was drin ist.

Ein Überblick über alle Unterbefehle steht in der Runtime selbst:

```bash
dhrt --help
```

### Englische Namen und Rückgabecodes

Jeder deutsche Unterbefehl und Schalter hat einen englischen Zweitnamen;
die deutschen bleiben gültig.

| Deutsch | Englisch |
|---|---|
| `dhrt aufnehmen` | `dhrt record` |
| `dhrt bild` | `dhrt image` |
| `dhrt pruef` | `dhrt lint` |
| `dhrt doku` | `dhrt docs` |
| `dhrt paket` | `dhrt package` |
| `dhrt modul` | `dhrt module` |
| `dhrt ki`, `befehle`, `voll` | `dhrt ai`, `commands`, `full` |
| `--bilder`, `--schnell`, `--zeitgrenze`, `--fall` | `--frames`, `--quick`, `--timeout`, `--case` |
| `--pruefen`, `--einruecken`, `--schreibweise` | `--check`, `--indent`, `--spelling` |
| `--voll`, `--mit-daten`, `--symbol`, `--fenster`, `--konsole` | `--full`, `--with-data`, `--icon`, `--window`, `--console` |

Die Werkzeuge enden mit **0**, wenn alles gut ging, mit **2** bei einem
falschen Aufruf (Schalter ohne Wert, fehlendes Argument, ein unbekannter
Unterbefehl wie `dhrt pruef xyz`) und mit **1** bei einem Fehler während der Arbeit (eine Datei
fehlt, ein Prüfer hat Befunde, ein Ordner lässt sich nicht anlegen). Ein
Programm unter `dhrt run` endet wie bisher mit 2, wenn es nicht übersetzt
oder mit einem Fehler abbricht, sonst mit dem Wert von `EXIT`.

## `dhrt --version` — was steckt in diesem Binary?

```text
$ dhrt --version
dhrt 2026.55
dabei: grafik, dialoge, tray, video, datenbank, postgres, mysql, netz, http, mail, maschinencode, ffi, pdf, schriften, physik, seriell, usb, bluetooth, wlan, midi
```

(Mit `DHRT_LANG=en` heißen die Zeilen `included:`/`missing:`, mit den Namen
der Cargo-Features.) Die zweite Zeile ist kein Beiwerk. Ein Bau **ohne** `--hardware` lässt
`serial`, `usb`, `bt`, `wifi` und `midi` weg, ohne dass man es dem Programm ansieht —
die Meldung kam bisher erst beim ersten Aufruf, tief im Programm:

```text
fehlt: seriell, usb, bluetooth, wlan (neu bauen mit: python rust/build_runtime.py --hardware)
```

Die Fassung kommt aus `rust/drachenhauch_runtime/Cargo.toml` (dort mit drei
Stellen, `2026.13.0` heißt nach außen `2026.13`); bis 2026-09-21 standen
`pyproject.toml` und die Python-Fassung daneben. `tests/pruef/werkzeugkette/dhrt_werkzeuge.dhtest`
prüft, dass die Laufzeit meldet, was dort steht.

Welche Module in welcher Laufzeit stecken (die kleinen Laufzeiten nimmt
`dhrt --export` von selbst, `LAUFZEITEN` in `rust/build_runtime.py`, der
Web-Bau `FEATURES` in `rust/build_wasm.py`):

| Module | voll | spiel | konsole | mini | Web |
|---|---|---|---|---|---|
| Kern (json, xml, ini, csv, zip, zeit, geld, regex, save, ecs, tween, timer, astar, scene …) | ja | ja | ja | ja | ja |
| Grafik, gui, ui, imgfx, g3d, audio, input, camera, webcam | ja | ja | nein | nein | ja |
| sprite, particles, chart, m3d | ganz | ganz | rechnen | rechnen | ganz |
| Dialoge (FILE_OPEN_DIALOG …) | ja | ja | nein | nein | nein |
| video | ja | nein | nein | nein | nein |
| physics2d, physics3d | ja | ja | nein | nein | ja |
| pdf | ja | nein | nein | nein | nein |
| db, net, mqtt, websocket, httpd, html, cloud, smtp | ja | nein | ja | nein | nein |
| serial, usb, bt, wifi, MIDI-Geräte | mit `--hardware` | nein | nein | nein | nein |
| Maschinencode, FFI | ja | ja | ja | ja | nein |

## `dhrt bild` — ein Bild vom laufenden Programm

```bash
dhrt bild examples/112_physics2d.dh vorschau.png 90
```

Lässt das Programm die angegebene Zahl von Bildern laufen (ohne Angabe 90)
und sichert das letzte als PNG. Das **Fenster wird dabei aus dem Blick
geschoben** — ein Bild zu machen soll die Arbeit nicht stören; gesichert
wird der Zeichenpuffer, nicht der Bildschirm.

**Nach dem Bild endet das Programm** (seit 2026-09-15). Das Bildlimit wirkt
sonst nur über `QUITREQUESTED()`: ein Programm mit `WHILE TRUE` sicherte
sein Bild und lief danach endlos weiter, und wer auf den Prozess wartete —
die Buch-Werkzeuge `shoot.dh`, die IDE-Kacheln —, wartete ewig.

Dasselbe konnte die Laufzeit schon über die Umgebungsvariablen
`DHRT_FRAMES` und `DHRT_SCREENSHOT` (siehe docs/rust-runtime.md). Aus einem
**Programm** heraus kam man dort aber nicht hin: `PROCESS_START` nimmt sie
dem Kind ab, damit ein gestartetes Spiel nicht nach N Bildern stirbt. Die
IDE macht so die Vorschaubilder ihrer Beispiel-Kacheln.

## `dhrt test` — Prüfprogramme laufen lassen

Die Bausteine gibt es seit WP E (`ASSERT`, `ASSERT_COLLECT`, `ASSERT_REPORT`
und der Rückgabewert über `EXIT`). Was fehlte, war das Dach:

```bash
dhrt test                    # unterhalb des aktuellen Verzeichnisses
dhrt test code/              # nur dort
dhrt test code/eins_pruefung.dh
```

```text
  ok      code\abruf_pruefung.dh  (0.82s)
  FEHLER  code\zeit_pruefung.dh  (Rueckgabewert 1, 0.03s)
          FEHLER: 1 von 12 Pruefungen
          FEHL  Zeile 44: Sommerzeit: erhalten 3600, erwartet 7200

2 Datei(en), 1 ok, 1 mit Fehlern  (0.85s)
```

**Gefunden wird `*_pruefung.dh`** — die Regel ist am Bestand abgelesen, nicht
erfunden: `buecher/tippspiel/code/` nennt seine vier Prüfprogramme seit jeher so.
Eine ausdrücklich genannte Datei läuft auch ohne diese Endung; wer sie
hinschreibt, meint sie.

**Der Rückgabewert ist 0 nur, wenn alles durchlief** — damit taugt der Aufruf
für eine Kette oder eine CI. „Nichts gefunden" ist dabei *kein* Fehlschlag,
sonst fällt die Kette über ein noch leeres Projekt.

Zwei Dinge, die man wissen sollte:

* **Jede Datei läuft als eigener Prozess.** Derselbe Grund wie bei
  `TASK_START`: die Prozessgrenze ist die Zusage. Ein Prüfprogramm, das
  abstürzt, ein Fenster öffnet oder Globals hinterlässt, kann dem nächsten
  nichts antun.
* **Die Standardeingabe des Kindes ist leer.** Ein vergessenes `INPUT` würde
  sonst auf eine Eingabe warten, die nie kommt, und der ganze Lauf hängt.

Ein Prüfprogramm sieht so aus — abbrechend (die Vorgabe) oder sammelnd:

```basic
' Bricht beim ersten Fehlschlag ab:
ASSERT(punkte(3, 1, 3, 1) = 4, "exakter Tipp")
ASSERT_EQ(tendenz(2, 1), 1, "Heimsieg")

' ... oder alle Prüfungen laufen lassen und am Ende Bilanz ziehen:
ASSERT_COLLECT(TRUE)
ASSERT_EQ(a, b, "was geprüft wird")
ASSERT_REPORT()
IF ASSERT_FAILED() > 0 THEN EXIT(1)
```

### Prüfsammlungen: viele Fälle in einer Datei (`*.dhtest`)

Ein Prüfprogramm prüft sich selbst mit `ASSERT`. Die meisten Tests der
Sprache sind aber Ausgabevergleiche: ein kurzes Programm, eine erwartete
Ausgabe. Dafür braucht es kein Programm je Datei, sondern eine **Sammlung**
(seit 2026-09-07, Weg D des [Python-Abbaus](intern/entwurf-python-abbau.md)):

```dhtest
' Kopfkommentar bis zum ersten Fall
=== Zähler liefert drei Werte
FUNCTION z() AS INTEGER
    YIELD 1
    YIELD 2
END FUNCTION
DIM c AS COROUTINE : c = z()
PRINT CORO_RESUME(c)
PRINT CORO_RESUME(c)
--- erwartet
1
2
=== Division durch Null bricht ab
PRINT 1 \ 0
--- fehler
Division durch Null
```

`=== Name` beginnt einen Fall, dann folgt sein Quelltext, dann Abschnitte:

| Abschnitt | Bedeutung |
|---|---|
| `--- erwartet` | die Ausgabe, Zeile für Zeile; Leerzeilen am Ende zählen auf beiden Seiten nicht |
| `--- erwartet ungefaehr` | wie `erwartet`, aber Zahlen dürfen um 1e-6 abweichen (relativ oder absolut) — für `SIN`, `SQR` und alles, was auf drei Betriebssystemen in der letzten Stelle anders rundet; verglichen wird Wort für Wort, Nicht-Zahlen müssen gleich sein |
| `--- enthaelt` | jede Zeile des Blocks muss in der Ausgabe vorkommen |
| `--- fehler` | das Programm muss abbrechen (Rückgabewert ungleich 0), und jede Zeile des Blocks steht in der Meldung |
| `--- datei name` | eine Beilage, die vor dem Lauf neben dem Programm liegt (JSON, Karte, Text); eine Leerzeile am Blockende ist der Endumbruch — **eine Aufnahme für `AUTOMATION_PLAY` braucht ihn**, sonst verliert raylibs Leser die letzte Zeile, und das ist meist das Loslassen einer Taste |
| `--- datei name base64` | dieselbe Beilage als Bytes — für alles, was kein UTF-8 ist (eine cp1252-Datei, ein ZIP-Archiv, ein Bild); der Block ist Base64 und darf umbrochen sein |
| `--- verzeichnis name` | ein leeres Verzeichnis neben dem Programm, für `DIRLIST`, `RMDIR` und alles, was Ordner sehen will |
| `--- umgebung` | `NAME=WERT` je Zeile, etwa `DHRT_FRAMES=1` |
| `--- eingabe` | was das Programm auf der Standardeingabe liest (`INPUT`, `STDIN()`); eine Leerzeile am Blockende ist der Endumbruch, `--- eingabe base64` für Bytes |
| `--- argumente` | eine Zeile je Programmargument, landen hinter `--` (`ARGC`, `ARG$`) |
| `--- rueckgabe 3` | der Rückgabewert, den das Programm liefern muss (`EXIT(3)`); ohne Angabe 0 |
| `--- stderr` | jede Zeile des Blocks steht in der Fehlerausgabe — für `EPRINT`, ohne dass das Programm abbrechen muss (das verlangt `fehler`) |
| `--- system windows` | der Fall gilt nur dort (auch `posix`, `macos`, `linux`, mehrere durch Leerzeichen); anderswo zählt er als übersprungen — für `SHELL("cmd", "/c", …)` und alles, was ein Betriebssystem braucht |
| `--- ton datei.wav` | Proben an einer WAV-Datei, die das Programm geschrieben hat (Kanäle, Bittiefe, Dauer, Spitze, Pegel je Zeitfenster) — siehe unten |
| `--- bild` | Punktproben am **Bildschirmfoto** nach dem Lauf — der Läufer setzt `DHRT_SCREENSHOT` selbst und, wenn die Umgebung keins nennt, `DHRT_FRAMES=2`; `--- bild name.png` prüft stattdessen eine Datei, die das Programm geschrieben hat (`IMAGE_SAVE`) |
| `--- programm pfad [nach MARKE]` | der Fall läuft ein **vorhandenes Programm** (Pfad relativ zur Sammlung — die IDE, ein Editor); sein Quelltext wird hinter der ersten Zeile `MARKE` eingeschoben, ohne Marke davor. Das Programm läuft als Kopie in `_programm/` im Fallordner; der Fallordner selbst ist der Ort des Aufrufers (`DHRT_START_DIR`). Der Quelltext des Falls steht **vor** dieser Zeile -- Text dahinter ist ein Fehler (er liefe sonst nie) |
| `--- ersetzen ALT` | nur mit `--- programm`: der Text `ALT` (Rest der Kopfzeile) muss **genau einmal** im Programm stehen und wird durch den Block ersetzt; `{sammlung}` und `{fall}` gelten darin. Für einen Dateidialog, den keine Aufnahme erreicht (`FILE_SAVE_DIALOG(…)` → `"raus.dh"`), oder das Ablesen eines Eingabefeldes — ersetzt wird genau dieser Aufruf, alles dahinter bleibt der echte Code. Mehrere Blöcke erlaubt; zweimal oder keinmal vorhanden ist ein Fehler |
| `--- einschub nach MARKE` | nur mit `--- programm`: ein **weiterer** Einschub hinter der ersten Zeile `MARKE` (mehrere erlaubt, nach dem Quelltext des Falls eingesetzt). Typisch steht der Quelltext oben (Hilfsfunktionen, `DIM`) und ein Einschub hinter `FLIP()` misst je Bild — erst dort steht die Fenstergeometrie fest, also kann er dort die Aufnahme mit echten Klicklagen schreiben und abspielen |
| `--- inhalt datei` | nach dem Lauf steht jede Zeile des Blocks in dieser Datei (Protokoll, gesicherte Datei; Pfad relativ zum Fallordner) |
| `--- ohne datei` | keine Zeile des Blocks steht darin (eine Datei, die es nicht gibt, enthält auch nichts) |
| `--- streichen ZEILE` | nur mit `--- programm`: die erste Zeile, die genau so lautet, fällt aus der Kopie weg (z. B. `WINDOW_MAXIMIZE()`, damit Klicks feste Lagen treffen); fehlt sie, ist der Fall ein Fehler. Mehrere Blöcke erlaubt |
| `--- nachher` | ein zweites Programm, das nach dem Lauf im Fallordner läuft — seine Ausgabe wird statt der des Hauptlaufs mit `erwartet`/`enthaelt`/`fehler` verglichen. Damit liest Drachenhauch selbst, was ein Werkzeug gesichert hat (`JSON_*`, `ANIM_FSM_LOAD`, `PROCESS_START("dhrt", "--check", …)`). Der Hauptlauf muss vorher sauber enden; höchstens einer je Fall |
| `--- vorher` | ein Hilfsprogramm in Drachenhauch **vor** dem Hauptlauf, im Fallordner — etwa ein git-Repository anlegen (`PROCESS_START("git", …)`) oder eine Datei vorbereiten, die erst nach einem Commit geändert sein soll; es muss sauber enden. Höchstens einer je Fall |
| `--- zwischen` | ein Hilfsprogramm **nach** dem Hauptlauf und vor `--- nachher`, im Fallordner — etwa aus dem Bildschirmfoto des ersten Laufs eine Klicklage messen und die Aufnahme für den nächsten schreiben, oder eine Aufnahme wieder löschen |
| `--- nochmal [in ORDNER]` | das Programm **noch einmal**, mit der Umgebung des Falls; die Zeilen des Blocks sind seine Argumente. Ohne `in` im Fallordner, sonst in diesem Unterordner (er wird angelegt) — für alles, was ein Werkzeug über einen Neustart hinweg behält. `--- zwischen` und `--- nochmal` laufen in der Reihenfolge der Datei; ohne `--- nachher` gelten die Erwartungen dem letzten Lauf |

In `--- umgebung`, `--- argumente` und in Text-Beilagen (`--- datei` ohne
`base64`) stehen zwei Platzhalter bereit: `{sammlung}` ist der Ordner der
`.dhtest`-Datei, `{fall}` der Fallordner — beide mit Schrägstrichen, damit
sie auch in einer JSON-Beilage gültig bleiben. Für ein Werkzeug, das einen
absoluten Pfad braucht (`DH_IDE_WURZEL`, das Sprite-Blatt einer `.dhanim`),
oder für einen Fall, der eine Datei des Projekts liest.

**Fenster ohne echte Eingabe:** jedes Programm, das `dhrt test` startet
(Fall, Hilfsprogramm, Prüfprogramm, und was diese wiederum starten), bekommt
`DHRT_NO_INPUT=1`. Ein Fenster geht dann ohne Fokus auf, lässt die Maus
auf das Fenster darunter durch und gibt den Vordergrund zurück, wenn es ihn
doch bekommt (Maximieren, `WINDOW_FOCUS`). Aufnahmen (`AUTOMATION_PLAY`) und
nachgeschickte Fensternachrichten (`_hilfen/fenstersender.ps1`) kommen
weiter an -- man kann also während eines Laufs weiterarbeiten, ohne in einen
Fall zu tippen. Vorher stand dann „BSCREEN“ statt „SCREEN“ in der IDE eines
Falls, und eine Maus über dem Fenster nahm einem Fall seinen Tooltip.
Dasselbe gilt für echte Fenster (`GUI_WINDOW_NATIVE`, abgerissene Leisten,
Popup-Fenster) -- sonst meldete Windows den echten Zeiger, sobald er über
ihnen stand, und ein Klick-Fall traf daneben.
`DOC_OPEN` und `URL_OPEN` prüfen dann nur und öffnen nichts.
`DHRT_NO_INPUT=0` in `--- umgebung` schaltet es für einen Fall ab.

**Eine Zwischenablage je Prozess:** dieselben Programme bekommen
`DHRT_CLIPBOARD=privat`. `CLIPBOARD_SET`, `CLIPBOARD_GET` und Kopieren
und Einfügen in der gui benutzen dann eine Ablage nur dieses Prozesses statt
der des Systems. Die Prüfungen der IDE und der Werkzeuge „tippen“ über
`CLIPBOARD_SET` und Strg+V (eine Aufnahme speist keine Zeichen ein), und die
Zwischenablage des Systems gibt es nur einmal -- zwei Fälle zugleich fügten
den Text des anderen ein. Wer die echte Ablage prüft, setzt
`DHRT_CLIPBOARD=system` in `--- umgebung` (so `zwischenablage.dhtest`).

**Ohne die eigene Bibliothek:** ein Modul oder Paket, das der Nutzer in
`~/.drachenhauch/bibliothek` installiert hat, sehen die Fälle nicht
(`DHRT_HEIM_OHNE_BIBLIOTHEK` nennt den Benutzerordner des Laufs) -- sonst
kippte es Fälle, die das Fehlen eines Moduls prüfen. Ein Fall, der
`USERPROFILE`/`HOME` auf einen eigenen Ordner setzt, sieht dessen Bibliothek.

**Werkzeuge ohne Python prüfen** (seit Stufe 32): so laufen die Tests des
Anim-FSM-Editors in `tests/pruef/werkzeuge/werkzeug_animfsm.dhtest`. Zwei Wege
nebeneinander — echte Klicks über eine Aufnahme (Einschub
`AUTOMATION_PLAY("ev.txt")` hinter `SETFPS(60)`, Beilage
`--- datei _programm/ev.txt`), oder direkt über die Unterprogramme des
Werkzeugs (Einschub hinter der Zeile, an der es bereit ist; der Einschub
ruft, gibt aus und endet mit `EXIT(0)`). Der zweite Weg prüft die Logik ohne
Bildschirmlagen und ist darum der robustere, wo es nicht um die Maus geht.

```dhtest
=== ablegen und sichern
AUTOMATION_PLAY("ev.txt")
--- programm ../../examples/197_form_designer.dh nach SETFPS(60)
--- argumente
neu.dhform
--- umgebung
DHRT_FRAMES=120
DH_FORM_LOG=fd.log
--- datei _programm/ev.txt
...
--- inhalt _programm/fd.log
neu button 248 184
--- inhalt neu.dhform
"kind": "button"
```

Seit Stufe 33 laufen so auch der Anim-FSM-Editor und das Notenblatt
(`tests/pruef/werkzeuge/werkzeug_animfsm.dhtest`, `tests/pruef/werkzeuge/werkzeug_notenblatt.dhtest`):
die Kopie ohne `WINDOW_MAXIMIZE()` (`--- streichen`), und was gesichert wurde,
liest ein `--- nachher`-Programm — beim Anim-Editor die Laufzeit selbst
(laden, aufsetzen, ein Schritt), beim Tracker-Export ein festes Gitter.
Seit Stufe 34 auch die IDE (`tests/pruef/ide/werkzeug_ide.dhtest`, Stände 1 bis 5):
das `nachher`-Programm liest ihr Protokoll mit `READLINES` und prüft genaue
Zeilen, Reihenfolgen und Zählungen — `--- inhalt` sucht nur Teiltexte, und
`geprueft 1` stünde auch in `geprueft 10`. Die Stände 6 bis 12 folgen in
`tests/pruef/ide/werkzeug_ide_6_12.dhtest`, 13 bis 25 in
`tests/pruef/ide/werkzeug_ide_13_25.dhtest` (ein Text mit Anführungszeichen oder
Zeilenumbruch kommt dort über `CHR$(34)`/`CHR$(10)` ins Leseprogramm — in
einer Zeichenkette ist beides nicht erlaubt); eine Voreinstellung der IDE kommt dort
als Beilage `ide.json` in `_programm/`. **Falle:** ein Werkzeug, das aus einem
relativen Pfad weitere Pfade ableitet und sie an ein Kind weiterreicht
(`dhrt bild` wechselt ins Verzeichnis seiner Quelle), braucht den Pfad absolut
— dafür `{fall}` in `--- umgebung`.

Die Zeilen eines `--- bild`-Blocks:

| Probe | Bedeutung |
|---|---|
| `groesse 320 240` | Breite und Höhe |
| `100 100 #00FF00` | der Punkt hat genau diese Farbe (`#RGB` geht auch) |
| `100 100 #00FF00 +-40` | jeder Kanal darf um 40 abweichen — für Kantenglättung und Treiber, die verschieden runden |
| `30 30 nicht #00FF00 +-40` | der Punkt hat diese Farbe **nicht** |
| `99 60 <> 100 60` / `99 60 = 100 60` | zwei Punkte gegeneinander, wenn die absolute Farbe egal ist (eine Kante ist da oder nicht) |

Eine Bildprüfung braucht den Grafik-Bau; ohne raylib gilt der Fall als
übersprungen, nicht als falsch.

`--- ton datei.wav` prüft entsprechend eine WAV-Datei, die das Programm mit
`AUDIO_SAVE_WAV` geschrieben hat — den Läufer liest sie selbst, ohne raylib:

| Probe | Bedeutung |
|---|---|
| `kanaele 1` / `bits 16` / `abtastrate 44100` | Kopfdaten der Datei |
| `dauer 0.5 +-0.005` | Länge in Sekunden |
| `spitze 0.7 +-0.01` | größter Betrag über alle Kanäle (Amplituden liegen in -1..1) |
| `pegel 0 300 < 0.01` | jedes 10-ms-Fenster zwischen 0 und 300 ms bleibt unter 0.01 (Stille) |
| `pegel 300 500 > 0.4` | jedes Fenster darüber (der Ton steht) |
| `pegel 300 310 0.5 +-0.06` | jedes Fenster im Band (ein Sustain-Pegel) |
| `kanaele verschieden` / `kanaele gleich` | linker gegen rechten Kanal |

Der Pegel ist der Spitzenwert je 10-ms-Fenster des ersten Kanals — die
Hüllkurve, grob abgetastet. Beispiel:

```dhtest
=== SCISSOR schneidet ab
SCREEN(320, 240)
WHILE NOT QUITREQUESTED()
    CLS(RGB(0, 0, 0))
    SCISSOR(50, 50, 100, 100)
    BOX(20, 20, 220, 220, RGB(0, 255, 0))
    SCISSOR_END()
    FLIP()
WEND
--- bild
100 100 #00FF00 +-80
30 30 nicht #00FF00 +-80
```

Ohne Erwartung gilt ein Fall als bestanden, wenn er mit 0 endet. **Jeder
Fall läuft als eigener Prozess in einem eigenen Verzeichnis.** Die Dateien
laufen nebeneinander und teilen sich bis zu acht Plätze (so viele Fälle
laufen zugleich, über alle Dateien zusammen). Trägt eine Datei vor dem
ersten Fall die Zeile `--- seriell`, laufen ihre Fälle nacheinander und die
Datei allein, nach allen anderen -- für Fälle, die sich etwas teilen, das es
nur einmal gibt: einen festen Port, die Soundkarte, den Drucker, das Fenster
im Vordergrund, die echte Zwischenablage oder Fensternachrichten mit festen
Abständen. Bis 2026.34 lief eine Datei nach der anderen, und gut hundert
Dateien trugen `--- seriell` nur wegen der Zwischenablage; ein voller Lauf
brauchte 38 Minuten, seither etwa 14 (mit `--schnell` etwa 6). `dhrt test datei.dhtest --filter Text` lässt nur die
Fälle laufen, deren Name den Text enthält, `--fall Name` genau den einen dieses Namens. Eine Datei mit der Zeile
`--- langsam` vor dem ersten Fall lässt `dhrt test --schnell` aus (die
Werkzeuge, die IDE und alles, was echte Fenster in Echtzeit bedient) — die
Bilanz nennt jede ausgelassene Datei mit `langsam <name>`, damit niemand
einen schnellen Lauf für einen vollen hält. Beide Schalter sind eigene Zeilen ohne `'` davor -- als Kommentar geschrieben (`' --- seriell`) gälten sie nicht, darum ist das ein Fehler. Die CI läuft immer alles.

**Zeitgrenze:** ein Fall darf höchstens 300 Sekunden brauchen, alle seine
Läufe zusammen (`--- vorher`, Hauptlauf, `--- nochmal`, `--- zwischen`,
`--- nachher`). Läuft er länger, beendet `dhrt test` ihn samt den Programmen,
die er gestartet hat, und meldet ihn als FEHL mit
„Zeitgrenze von N s ueberschritten (Hauptlauf)“ und den letzten Zeilen, die
er ausgegeben hat — vorher hielt ein hängender Fall den ganzen Lauf an.
Die Zeit zählt, sobald der Fall einen freien Platz hat; das Warten darauf
zählt nicht mit.
`--- zeitgrenze N` vor dem ersten Fall setzt die Grenze für alle Fälle der
Datei, innerhalb eines Falls nur für ihn (der Fall gewinnt);
`dhrt test --zeitgrenze N` ändert die Vorgabe, `--zeitgrenze 0` schaltet
sie ab. Prüfprogramme (`*_pruefung.dh`) haben dieselbe Vorgabe. Ein Fall, der an einer Maschine
ohne Bildschirm oder Soundkarte scheitert, gilt als übersprungen, nicht als
falsch (erkannt an der Meldung „Kein Fenster moeglich“, die `dhrt` dann
statt eines Absturzes ausgibt; `DHRT_NO_WINDOW=1` täuscht genau diesen
Fehler vor, zum Prüfen auf einem Rechner mit Bildschirm). Ebenso einer ohne
Tonausgabe (Grund „keine Tonausgabe“) und, mit `DHRT_NO_GRAPHICS=1`, einer,
dem im Bau ohne raylib ein Befehl der Grafik, der Dialoge oder des Videos
fehlt (Grund „ohne grafik gebaut“). `DHRT_NO_GRAPHICS` wirkt nur hier, in
`dhrt test`; die Laufzeit selbst liest den Schalter nicht. Fehlt ein anderes Feature (seriell, netz
…), ist der Fall auch dort falsch. Bilder ohne `SCREEN` rechnet `dhrt` auf
einer Maschine ohne Fenster im Speicher weiter (imgfx, „Ohne OpenGL“) --
`DHRT_NO_WINDOW` prüft auch diesen Weg. Die Warnung dazu sagt mit Absicht
nicht „Kein Fenster moeglich“: sonst gälte jeder falsch gerechnete Fall mit
Bildern als nicht prüfbar. Die Warnung beim IMPORT eines Moduls hält
keinen Fall an: Stimmt seine Ausgabe, ist er grün; nur ein sonst falscher
Fall mit der Warnung eines Grafik-Moduls gilt als übersprungen (ein Kind,
das `gui` importiert, gibt die Warnung in die verglichene Ausgabe). **Das gilt auch, wenn der Fall selbst mit 0 endet** und
nur sein KIND kein Fenster bekam — ein Fall, der ein Programm startet, fängt
dessen Scheitern ja ab und gibt es als Text aus. Entschieden wird deshalb am
Ergebnis: nur was sonst als falsch gälte, wird übersprungen; ein Fall, der die
Meldung ERWARTET, bleibt grün (sonst wäre `kein_fenster.dhtest` stillschweigend
nie geprüft worden). **Ein Fall darf sich auch selbst überspringen**: die Zeile
`UEBERSPRINGEN: <grund>` auf stdout oder stderr, dann steht der Grund in der
Bilanz. Das ist für fremde Werkzeuge gedacht, die nicht überall liegen (node,
git, cargo); die Alternative wäre, die erwarteten Zeilen zu **erfinden** — grün
und wertlos.

**Zeit in Prüffällen.** `dhrt test` fährt bis zu acht Dateien nebeneinander,
und viele Fälle starten Kinder -- eine Messung an der Wanduhr kann der Planer
unterbrechen. Eine Erwartung an die Uhr ist darum eine **untere** Grenze („hat
gewartet“) oder eine obere mit viel Luft (Faktor 5 gegen den Normalwert, bei
Tempovergleichen das Beste aus mehreren Läufen). Wer prüft, dass ein Kind
etwas schon getan hat, wartet darauf (mit Frist), statt eine feste Pause zu
schlafen; wer prüft, dass es etwas **nicht** tut, sorgt erst dafür, dass es
läuft. Eine Warteschleife auf ein Kind schläft in jeder Runde ohne neue
Ausgabe (`werkzeugkette/pruefregeln.dhtest` hält das fest).

**Zeilenenden.** Die Windows-CI checkt mit CRLF aus. Eine eingecheckte
Textdatei, die ein Fall Byte für Byte mit der Ausgabe eines Werkzeugs
vergleicht, steht mit `text eol=lf` in `.gitattributes`
(`werkzeugkette/zeilenenden.dhtest`). Vor einer Fassung laufen die
fensterabhängigen Sammlungen einmal auf einer CRLF-Kopie:

```text
dhrt run tests/pruef/_hilfen/crlf_kopie.dh -- C:/crlf_kopie
cd C:/crlf_kopie
dhrt test tests/pruef/fenster tests/pruef/gui tests/pruef/ide tests/pruef/studio tests/pruef/werkzeuge
```

Die Bilanz nennt Dateien und Fälle:

```text
  ok      tests\pruef\sprache\coroutines.dhtest  (13 Faelle, 0.61s)
  FEHLER  tests\pruef\sprache\array_literal.dhtest  (1 von 23 Faellen, 0.90s)
          FEHL  Zeile 61: leeres Feld: Ausgabezeile 1: erwartet '0', erhalten '1'

2 Datei(en), 1 ok, 1 mit Fehlern; 36 Faelle, 35 ok, 1 fehl, 0 uebersprungen  (1.52s)
```

Die Sammlungen des Projekts liegen unter `tests/pruef/`; die CI ruft
`dhrt test tests/pruef` direkt auf (bis 2026-09-20 über einen pytest-Anker).
Das Format selbst prüft `tests/pruef/werkzeugkette/dhrt_test_format.dhtest` — an einer
Sammlung, die der Fall schreibt, mit erwarteten Meldungen, Zeilennummern und
Bilanz.

## `dhrt aufnehmen` — Bedienung als Prüffall

```
dhrt aufnehmen programm.dh tests/meine.dhtest ["Name des Falls"] [--bilder N]
```

startet das Programm; man bedient es und schließt das Fenster. Dann hängt
`dhrt aufnehmen` einen fertigen Fall an die Sammlung an (legt sie an, wenn
es sie noch nicht gibt):

```
=== Name des Falls
--- programm ../programm.dh
--- datei aufnahme.txt
c 12
e 0 7 120 80 0 0
...
--- umgebung
DHRT_FRAMES=412
DHRT_PLAYBACK=aufnahme.txt
DHRT_GUI_STATE=1
DHRT_OFFSCREEN=1
--- enthaelt
gui-zustand
fenster "Notizbuch"
  textarea(1) "Einkauf: Milch"
  toggle(1) "Toene" aus
```

Erwartet wird der **Zustand der gui am Ende** (`GUI_STATE$`): Texte von
Feldern und Beschriftungen, Haken, Werte, Auswahl, bei einer Tabelle die
Zahl der Zeilen, die gewählte (ganz) und die erste Spalte -- je sichtbarem Widget
eine Zeile, benannt nach `GUI_SET_NAME` oder nach der Nummer unter den
Widgets derselben Art. Was nicht stimmen soll, löscht man aus dem Block;
was dazu soll, schreibt man dazu. Das Programm braucht dafür keine Zeile:
die Laufzeit spielt die Aufnahme nach `SCREEN` ab, wenn
`DHRT_PLAYBACK=datei` gesetzt ist (relativ zum Ort des Aufrufers, also
zum Fallordner), und gibt am Ende den Zustand aus, wenn
`DHRT_GUI_STATE=1` gesetzt ist. Die Aufnahme bekommt ein Ereignis in
Bild 0 vorangestellt, damit die Bilder der Wiedergabe stimmen; `--bilder N`
beendet das Programm nach N Bildern (für Skripte).

## `dhrt fmt` — einheitlich schreiben

```bash
dhrt fmt datei.dh ...            # Schlüsselwörter groß, Leerraum am Ende weg
dhrt fmt --einruecken datei.dh   # zusätzlich neu einrücken
dhrt fmt --pruefen datei.dh      # schreibt nicht, meldet nur (Rückgabewert 1)
dhrt fmt --schreibweise datei.dh # eigene Namen so schreiben wie angelegt
```

**Die Vorgabe ist verlustfrei.** Sie schreibt Schlüsselwörter groß und
entfernt Leerraum am Zeilenende — mehr nicht. Kein Umbruch, keine Einrückung,
nichts innerhalb einer Zeile. Drachenhauch ignoriert Groß-/Kleinschreibung,
also schreibt jeder anders (`If x Then`, `if x then`, `IF x THEN`); genau das
vereinheitlicht dieser Lauf, und zwar an den **Token-Positionen** des Lexers.
Ein `end` in einer Zeichenkette oder einem Kommentar bleibt darum unberührt.

Groß geschrieben wird das Wort, das dasteht (`elif` → `ELIF`), nicht sein
kanonischer Name (`ELSEIF`): vereinheitlicht wird die Schreibweise, nicht der
Wortschatz. Namen, Builtins und Klassen bleiben, wie sie sind — außer mit
`--schreibweise`: dann stehen eigene Namen so da wie bei ihrer Deklaration
(`CONST CW` … `cw` → `CW`; die Regel steht in der [Sprache](sprache.md)).
Was in einer importierten Datei angelegt ist, kennt der Lauf nicht und lässt
es stehen.

**`--einruecken` ist bewusst nicht die Vorgabe.** Der Formatierer kennt nur
die Blöcke der *Sprache*. Eine von Hand gesetzte Gruppe, die die Sprache nicht
kennt, zieht er flach:

```basic
RENDERTARGET_BEGIN(badge)
    CLS(&H1A2438)             ' eingerückt, damit man die Gruppe sieht --
    CIRCLE(60, 52, 28, ...)   ' für die Sprache sind das gewöhnliche Aufrufe
RENDERTARGET_END()
```

Beides ist in `examples/` echt vorgekommen (dort auch ein unter seinem
Vorgänger ausgerichteter Kommentar). Ein Werkzeug, das die
Gliederungsabsicht seines Nutzers überschreibt, darf das nicht nebenbei tun —
also nur, wenn man es ausdrücklich verlangt.

Was `--einruecken` kann: eine Einheit von vier Leerzeichen je Ebene,
`CASE` innerhalb von `SELECT` (der Hausstil), `ELSE`/`ELSEIF`/`CATCH`/
`FINALLY` eine Ebene links von ihrem Rumpf, einzeilige `IF … THEN …` ohne
Einrückung, `ENUM` nur im Blockform-Fall. **Fortsetzungszeilen (`_`) bleiben
unangetastet** — wer seine Parameter untereinander ausrichtet, hat sich etwas
dabei gedacht.

**Eine Datei mit Syntaxfehler wird nicht angefasst.** An kaputtem Code
herumzurücken hilft niemandem; der Aufruf meldet es und lässt die Datei in
Ruhe.

## `dhrt doku referenz` — Referenz aus dem Quelltext

Wer eine eigene Bibliothek schreibt (`zeitraum.dh`, `tabellen.dh`), soll sie
nicht ein zweites Mal von Hand beschreiben müssen — eine handgepflegte
Referenz driftet ab dem ersten Tag.

```bash
dhrt doku referenz mathe.dh                     # nach stdout
dhrt doku referenz lib/*.dh -o docs/referenz.md # in eine Datei
```

Heraus kommt Markdown: `# Referenz`, darunter je Datei (nach Pfad sortiert)
ein Abschnitt `## datei.dh` mit Konstanten, Aufzählungen, Strukturen, Klassen,
Funktionen und Prozeduren in dieser Reihenfolge, je Eintrag Name, Signatur als
Codeblock und die Beschreibung (fehlt sie: *(nicht beschrieben)*). Mit `-o`
wird die Datei geschrieben und `geschrieben: <ziel>` gemeldet. Eine Datei, die
es nicht gibt, ist ein Fehler (Rückgabe 2), bevor etwas geschrieben wird. Das
`*` im Beispiel erweitert die Shell (Bash); `dhrt` selbst sucht nicht nach
Mustern — unter cmd oder PowerShell die Dateien einzeln nennen.

Genommen wird die **Signatur** und der **Kommentarblock direkt darüber** —
dieselbe Quelle, aus der auch der Hover in der IDE und in `dhrt lsp` kommt
(`rust/drachenhauch_runtime/src/symbole.rs`); es gibt keine zweite Vorstellung
davon, was eine Signatur ist. Ein Kommentarblock ganz am Dateianfang beschreibt die Datei
selbst.

```basic
' Abstand zweier Punkte in der Ebene.
' Liefert immer einen positiven Wert.
FUNCTION Distanz(x1 AS FLOAT, y1 AS FLOAT, x2 AS FLOAT, y2 AS FLOAT) AS FLOAT
    RETURN SQR((x2 - x1) ^ 2 + (y2 - y1) ^ 2)
END FUNCTION
```

wird zu einem Abschnitt mit Signatur und beiden Sätzen.

**`PRIVATE` bleibt draußen.** Es gehört dem Modul; eine Referenz, die es
auflistet, verspricht etwas, das beim nächsten Umbau verschwindet.

**Warum nicht über den Lexer:** der Rust-Lexer wirft Kommentare weg (er
braucht sie nicht). Die Referenz liest den Text deshalb über den
Symbol-Scanner (`symbole.rs`), der die Zeilen behält. Bis 2026-09-06 lag das
Werkzeug als `dhrun.py --doku` in Python — genau aus diesem Grund.

## `dhrt ki` — für KI-Assistenten

```bash
dhrt ki -o AGENTS.md
dhrt ki befehle json_get
dhrt ki voll -o alles.md
```

Die erste Zeile schreibt den Leitfaden in die Anweisungen des Projekts, die
zweite schlägt Befehle nach (Modul oder Namensteil), die dritte nimmt jeden
Befehl mit Signatur dazu. Der Leitfaden ist [KI-Assistenten](ki.md) in der Fassung dieser Laufzeit
(deutsch oder englisch nach der Sprache des Systems, `DHRT_LANG`). Die
Befehlsliste kommt aus dem eingebauten Index: genau die Befehle, die diese
Laufzeit kennt, ohne alte Zweitnamen, nach Modul geordnet mit dem passenden
`IMPORT`. Die Website legt `dhrt ki voll` englisch als `llms-small.txt` ab.
Kein Befehl passt: Rückgabe 1.

## `dhrt mcp` — Server für KI-Assistenten

`dhrt mcp` spricht das Model Context Protocol auf stdin/stdout (eine
JSON-RPC-Nachricht je Zeile). Ein KI-Assistent, der ihn kennt, muss
Drachenhauch nicht mehr raten, sondern fragt die Laufzeit:

| Werkzeug | Was es tut |
|---|---|
| `guide` | der Leitfaden für KI-Assistenten (wie `dhrt ki`) in der Fassung dieser Laufzeit |
| `commands` | Befehle nachschlagen (`words`: Modul oder Teil des Namens, wie `dhrt ki befehle`); ein genauer Name bringt die ganze Beschreibung |
| `check` | übersetzen ohne auszuführen (`code` oder `path`, wie `dhrt --check`), Befunde als `datei:zeile: Art: Meldung` |
| `run` | ein Programm laufen lassen (`code` oder `path`, `args`, `input`, `frames`, `timeout`): Rückgabe, Ausgabe, Fehler; öffnet es ein Fenster, endet es nach `frames` Bildern (Vorgabe 60) und das letzte Bild kommt als PNG zurück |

`run` startet `dhrt run` wie `dhrt test` ein Programm: ohne Tastatur, Maus
und Zwischenablage des Nutzers (`DHRT_NO_INPUT`, `DHRT_CLIPBOARD=privat`),
nach `timeout` Sekunden (Vorgabe 20) abgebrochen. `code` läuft in einem
leeren Ordner auf Zeit; ein Programm mit IMPORTs oder Bildern speichert der
Assistent als Datei und gibt `path`. Ob ein Werkzeug laufen darf, fragt der
Assistent wie bei jedem MCP-Server nach seinen eigenen Regeln.

Eintragen -- in Claude Code mit dem ersten Befehl, in VS Code
(Datei mcp.json im Ordner .vscode) mit dem ersten Block, in Claude Desktop, Cursor und
Windsurf (`mcpServers`) mit dem zweiten. Die VS-Code-Erweiterung meldet den
Server selbst an (ab VS Code 1.101), Copilot sieht ihn dann ohne Eintrag.

```bash
claude mcp add drachenhauch -- dhrt mcp
```

```json
{
  "servers": {
    "drachenhauch": { "type": "stdio", "command": "dhrt", "args": ["mcp"] }
  }
}
```

```json
{
  "mcpServers": {
    "drachenhauch": { "command": "dhrt", "args": ["mcp"] }
  }
}
```

Liegt `dhrt` nicht im PATH, steht statt `dhrt` der volle Pfad da.

## `dhrt dap` — Debugger für Editoren

```bash
dhrt dap
```

Spricht das Debug Adapter Protocol auf stdin/stdout und startet das
Programm unter `dhrt debug`: Haltepunkte (mit Bedingung, Trefferzahl,
Logpunkt), Schritte, Stapel, Variablen, Ausdrücke, Setzen im Halt. Der
Editor startet ihn selbst -- die VS-Code-Erweiterung bei F5. Was er im
Einzelnen kann: [Sprachserver, Debugger + VS Code](lsp.md#debugger-dhrt-dap).

## `dhrt --check` — übersetzen ohne auszuführen

```bash
dhrt --check datei.dh [weitere.dh ...]
```

Gibt gefundene Probleme als JSON aus (leer = sauber) — das ist, was der
Editor live beim Tippen anzeigt. Der Rückgabewert ist auch bei Funden 0; so
unterscheidet der Editor „Probleme gefunden" von „Werkzeug kaputt".

Was dabei gefunden wird, steht in
[Sprachreferenz → Was der Übersetzer prüft](sprache.md#was-der-übersetzer-prüft).

## Maschinencode: `dhrt --jit` und `DHRT_JIT`

Funktionen und Schleifen, die oft laufen, übersetzt dhrt in Maschinencode
für den Prozessor; der Rest läuft in der VM, die Befehl für Befehl liest.
Übersetzt wird alles, was mit Zahlen (`INTEGER`, `FLOAT`, `BOOLEAN`) und
Feldern aus Zahlen rechnet. Texte, Objekte und Vektoren gibt der
Maschinencode an die VM ab. In einer Schleife, die Millionen Schritte
rechnet, kann das teurer sein, als es spart -- dort gehören nur Zahlen hin.

```bash
dhrt --jit datei.dh               # je Funktion: uebersetzt, oder warum nicht
DHRT_JIT=aus dhrt run datei.dh    # nur die VM -- zum Vergleichen
DHRT_JIT_STATS=1 dhrt run datei.dh   # am Ende: Schleifen, Laeufe, Ausstiege
```

`dhrt --jit` sagt etwa `mitzahlen: uebersetzt` oder `mitvec2: VM: Platz 0
hat den Typ 'vec2'`. Die Bilanz zählt die übersetzten Schleifen, wie oft
sie liefen und wie oft der Maschinencode mitten drin an die VM abgeben
musste. Wo die Zeit hingeht, misst `dhrt profile datei.dh` je Zeile.
Eingeschaltet ist der Maschinencode immer; `DHRT_JIT=aus` ist nur zum
Messen da.

## Umgebungsvariablen

Die Laufzeit liest ihre Umgebungsvariablen unter Namen mit der Vorsilbe
`DHRT_`, englisch. Bis 2026.53 hießen einige deutsch oder mit `DH_`; die
alten Namen gelten weiter (Skripte und CI müssen nichts ändern), neue Texte
nehmen die neuen.

**Ein Schalter** (`DHRT_NO_WINDOW`, `DHRT_NO_AUDIO`, `DHRT_JIT_STATS`,
`DHRT_INSPECTOR` …) ist an, wenn er gesetzt und nicht leer, `0`, `false`,
`no`, `off`, `nein` oder `aus` ist -- für alle dieselbe Regel (bis 2026.54
schaltete `DHRT_NO_WINDOW=0` an, `DHRT_JIT=off` ließ den Maschinencode an).
**Ein Pfad** (`DHRT_SCREENSHOT`, `DHRT_CONTACT`, `DHRT_RECORD`,
`DHRT_PLAYBACK`, `DHRT_GUI_STATE_FILE`, `DHRT_OPEN_LOG`) gilt, wenn er
relativ ist, vom Ort aus, an dem `dhrt` gerufen wurde -- wie ein Pfad auf der
Kommandozeile (`dhrt bild quelle.dh ziel.png` legt ein relatives Ziel weiter
neben die Quelle). `DHRT_CLIPBOARD` nimmt `private` (auch `privat`).

| Name | bisher |
|---|---|
| `DHRT_PATH` | `DH_PATH` |
| `DHRT_NO_AUDIO` | `DHRT_OHNE_AUDIO`, `DH_OHNE_AUDIO` |
| `DHRT_LOG` | `DH_LOG` |
| `DHRT_FONT_DIR` | `DHRT_SCHRIFT_ORDNER` |
| `DHRT_NATIVE_SCALE` | `DHRT_NATIV_MASSSTAB` |
| `DHRT_FRAME_END` | `DHRT_BILD_ENDE` |
| `DHRT_NO_WINDOW` | `DHRT_KEIN_FENSTER` |
| `DHRT_NO_GRAPHICS` | `DHRT_OHNE_GRAFIK` |
| `DHRT_NO_INPUT` | `DHRT_OHNE_EINGABE` |
| `DHRT_NO_POPUP_WINDOWS` | `DHRT_OHNE_POPUP_FENSTER` |
| `DHRT_NO_NATIVE_WINDOWS` | `DHRT_OHNE_NATIVE_FENSTER` |
| `DHRT_NO_FUSION` | `DHRT_OHNE_VERSCHMELZEN` |
| `DHRT_SYSTEM_DARK` | `DHRT_SYSTEM_DUNKEL` |
| `DHRT_SYSTEM_ACCENT` | `DHRT_SYSTEM_AKZENT` |
| `DHRT_SYSTEM_HIGH_CONTRAST` | `DHRT_SYSTEM_HOHER_KONTRAST` |
| `DHRT_SYSTEM_REDUCED_MOTION` | `DHRT_SYSTEM_WENIGER_BEWEGUNG` |
| `DHRT_CLIPBOARD` | `DHRT_ZWISCHENABLAGE` |
| `DHRT_DICTIONARIES` | `DHRT_WOERTERBUECHER` |
| `DHRT_CHECK_TYPES` | `DHRT_TYPEN_PRUEFEN` |
| `DHRT_TYPES_LIST` | `DHRT_TYPEN_LISTE` |
| `DHRT_OPEN_LOG` | `DHRT_OEFFNEN_PROTOKOLL` |
| `DHRT_MICROPHONE` | `DHRT_MIKROFON` |
| `DHRT_DEVICES` | `DHRT_GERAETE` |
| `DHRT_INSPECTOR` | `DHRT_INSPEKTOR` |
| `DHRT_GUI_STATE` | `DHRT_GUI_ZUSTAND` |
| `DHRT_GUI_STATE_FILE` | `DHRT_GUI_ZUSTAND_DATEI` |
| `DHRT_PLAY_VERSION` | `DHRT_FASSUNG_SPIELEN` |
| `DHRT_RECORD` | `DHRT_AUFNEHMEN` |
| `DHRT_PLAYBACK` | `DHRT_ABSPIELEN` |
| `DHRT_OFFSCREEN` | `DHRT_ABSEITS` |
| `DHRT_DROP` | `DHRT_ABLEGEN` |
| `DHRT_JIT_STATS` | `DHRT_JIT_BILANZ` |
| `DHRT_IDE_EXAMPLES` | `DH_IDE_BEISPIELE` |
| `DHRT_PARENT_PORT` | `DHRT_ELTERN_PORT` |
