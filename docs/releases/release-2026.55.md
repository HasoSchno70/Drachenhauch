# Drachenhauch 2026.55

*Die Notizen zu dieser Fassung. Sie ist die Fassung **ohne Fugen**: Eine
dritte Prüfrunde hat die Laufzeit nach dem abgesucht, was die ersten beiden
übrig ließen oder selbst neu gebaut hatten -- und diesmal auch die
Prüfwerkzeuge, die Bauten ohne Grafik und ohne Hardware und die
Zeilenenden. Die meisten Änderungen beheben Stellen, die still falsch
rechneten; einige ziehen eine Regel zu Ende, die bisher nur zum Teil galt.
Der Bericht liegt in `docs/intern/inkonsistenzen-runtime-3.md`.*

## Was sich für bestehende Programme ändert

**Zahlen**

* Zwei INTEGER vergleichen sich exakt (`MIN`, `MAX`, `CLAMP`, `ARRAY_MIN`/
  `ARRAY_MAX`, `SORT`, `=`), auch jenseits von 2^53; `INT`/`FLOOR`/`CEIL`/
  `ROUND` eines INTEGER lassen ihn stehen. `MIN`/`MAX`/`CLAMP`/`WRAP`
  liefern den Typ ihrer Argumente (zwei INTEGER ergeben INTEGER).
* `VAL("&HFFFFFFFFFFFFFFFF")` liest das 64-Bit-Muster (-1), `&O` gibt es
  auch im Quelltext. `MIN MOD -1` ist 0, eine FOR-Schleife bis an den Rand
  von INTEGER endet. Slicing klemmt auch unter 0.
* `HEX$`, `BIN$` und `OCT$` zeigen eine negative Zahl als 64-Bit-Muster wie
  das Literal (`HEX$(-1)` = `FFFFFFFFFFFFFFFF`, bis 2026.54 `-1`);
  `VAL("&H" + HEX$(n))` ergibt wieder `n`.

**Ganze Zahlen nach ihrer Rolle** (`docs/stolpersteine.md`, D5)

* Ein Index oder eine Feldgröße nimmt nur INTEGER, auch in
  `ARRAY_REMOVE_AT`, `ARRAY_INSERT`, `REDIM` und `DIMSIZE` (bis 2026.54 ging
  dort `2.0`).
* Pixel schneiden Nachkommastellen ab, jetzt auch in der gui (bis 2026.54
  war `GUI_BUTTON(w, "ok", 50.5, …)` ein Fehler) und im chart (`CHART_NEW`
  rundete, jetzt abgeschnitten wie in der Grafik).
* `PARTICLE_EMIT` nimmt eine Anzahl als glatte Kommazahl, statt zu runden.

**Texte**

* `REPEAT$` und `SPACE$` klemmen eine negative Anzahl auf 0 wie `LEFT$`,
  `RIGHT$`, `MID$` und `PADL$`. 2026.54 hatte sie zum Fehler gemacht, das
  ist zurückgenommen: jeder Textbefehl klemmt.
* `"aus"`, `"nein"`, `"off"` heißen überall FALSE (bis 2026.54 schaltete
  `GUI_LABEL_SET(…, "selectable", "aus")` die Auswahl ein); INPUT in eine
  BOOLEAN-Variable liest dieselbe Liste.
* Die typisierten `_OR`-Getter (`JSON_GET_INT_OR` & Co.) melden eine
  Vorgabe falschen Typs, statt sie zurückzugeben.

**Zeilenenden.** Eine Zeile endet an LF und verliert genau ein CR davor, in
`READLINE`, `READLINES`, `SERIAL_READLINE` und `INPUT` gleich. Bis 2026.54
schnitt `READLINE` jedes CR am Ende ab (eine Zeile `a` + CR + CR + LF heißt
jetzt `a` + CR), und `SERIAL_READLINE` lieferte die Zeile mit CR und LF.
`SPLIT$` bleibt wörtlich; für Text in Zeilen gibt es `TEXT_LINES`.

**Handles**

* Ein Besitzer nimmt seine Kinder mit wie gui und ATLAS: `DB_CLOSE`
  schließt die offenen Ergebnisse seiner Verbindung (bis 2026.54 ließen sie
  sich weiter lesen), `SAMPLE_FREE` lässt die Klänge von `SAMPLE_PLAY`
  verstummen, `AUDIO_LISTENER_FREE` nimmt seine Emitter mit. Ein Kind nennt
  danach den Besitzer im Grabstein.
* `ATLAS_FREE` gibt ein Bild, das das Programm selbst geladen hat, nicht mehr
  mit frei; ein Modell zeichnet nach `IMAGE_FREE` seiner Textur die
  Standardtextur; `LIGHT_POINT` über der Grenze ist ein Fehler statt -1;
  `WS_CLOSE` gibt den Platz frei.
* Grabstein-Meldungen nennen den neuen Freigeber (`… wurde mit IMAGE_FREE
  freigegeben`). Ja/Nein-Abfragen (`DB_PING`, `…_IS_OPEN`, `…_RUNNING` …)
  liefern nach dem Schließen FALSE.

**gui und Grafik**

* `GUI_TEXTAREA_LINE_COLORS` liest die Farbe wie überall (Deckkraft 0 =
  deckend) und teilt sie mit dem neuen Parameter `opacity` (Vorgabe 0.25).
  Eine Farbe ohne Deckkraft sieht aus wie bisher; **wer die Deckkraft im
  obersten Byte selbst mitgibt, gibt `opacity: 1.0` dazu**, sonst wird sein
  Band ein Viertel so kräftig. `GUI_TEXTAREA_LINE_COLOR_GET(ta, line)` sagt,
  welche Farbe gezeichnet wird.
* `GUI_DOCK_WHERE$` liefert `left`, `right`, `bottom`, `floating`, `window`,
  `closed` (bis 2026.54 deutsch).
* `IMAGE_ROTATE` um 90/180/270 Grad dreht exakt wie `IMAGE_ROTATE_CW` (bis
  2026.54 fehlte ein Streifen); `GESTURE_DRAG_ANGLE` und
  `GESTURE_PINCH_ANGLE` zählen im Uhrzeigersinn wie `PIE` (nach unten = 90,
  bis 2026.54 270).

**Zeit und Prozesse**

* Unter `DHRT_FRAMES` geht `GET_TIME` mit den Bildern (1/60 s je Bild) wie
  `DELTA`; wer unter fester Bildzahl die Wanduhr braucht (Fristen,
  Bildrate), nimmt `TIMER`/`MILLIS`.
* `PROCESS_RUNNING` wird erst FALSE, wenn die Ausgabe des Kindes ganz
  abgelegt ist -- das „fünfmal leer weiterlesen“ ist nicht mehr nötig.
* Die Laufzeit gibt einem Fenster-Kind `DHRT_PARENT_PORT` (bisher
  `DHRT_ELTERN_PORT`, wird weiter gelesen).

**Meldungen.** Typfehler schreiben „erwartet“ klein und nennen, was kam;
jede Indexmeldung hat eine Form (ein leeres Feld „gibt es nicht“ statt
„[0..-1]“, „in Dimension 1“ nur bei mehreren Dimensionen); ein fehlender
Schlüssel in MAP, SAVE, SCENE oder JSON sagt, womit man vorher fragt; die
Meldung nennt den gerufenen Befehl (SQRT statt SQR, die ECS-Befehle statt
„Q:“). Wer in `CATCH` auf einen genauen Text prüft, prüft auf den neuen.

**Kommandozeile**

* Fehlerzeilen der Werkzeuge beginnen mit „dhrt <unterbefehl>:“ und kommen
  unter `DHRT_LANG=en` englisch; `dhrt bild x y abc` ist ein Fehler statt
  still 90 Bilder; `dhrt --version` nennt unter `DHRT_LANG=en` die
  Cargo-Features.
* Die Werkzeuge enden mit 2 bei einem falschen Aufruf und mit 1 bei einem
  Fehler während der Arbeit: `dhrt test` mit einem Pfad, den es nicht gibt,
  und `dhrt fmt` mit einer kaputten Datei enden jetzt mit 1 (bis 2026.54
  mit 2), `dhrt paket -C` ohne Ordner und `dhrt profile` ohne Datei mit 2
  (bis 2026.54 mit 1), `dhrt doku`/`pruef` außerhalb eines Repos mit 1. Ein
  Programm unter `dhrt run` endet weiter mit 2, wenn es nicht übersetzt oder
  abbricht.

## Neu in dieser Fassung

* `TEXT_LINES(text)` zerlegt Text in Zeilen nach der Regel der Zeilenleser
  (statt `SPLIT$(t, CHR$(10))` mit einem `REPLACE$` für jedes CR).
* `CHART_GET_BOUNDS(chart)` fragt, wo ein Diagramm liegt;
  `GUI_TEXTAREA_LINE_COLOR_GET` fragt die Farbe eines Zeilenbands.
* **Englische Zweitnamen auf der Kommandozeile:** die Unterbefehle
  `dhrt record` (`aufnehmen`), `dhrt image` (`bild`), `dhrt lint`
  (`pruef`), `dhrt docs` (`doku`), `dhrt package` (`paket`), dazu die
  Schalter `--frames` (`--bilder`), `--quick` (`--schnell`), `--timeout`
  (`--zeitgrenze`), `--case` (`--fall`), `--check` (`--pruefen`),
  `--indent` (`--einruecken`), `--spelling` (`--schreibweise`), `--full`
  (`--voll`), `--with-data` (`--mit-daten`). Die englische Hilfe nennt sie.
* **Bauten ohne Grafik** (`dhrt-mini`, `dhrt-konsole`, Linux/macOS-CI)
  kennen `DELTA`, `INKEY$`, `JOYSTICK_COUNT`, `MOUSEWHEEL`, `OPENURL` und die
  private Zwischenablage; `IMPORT "sprite"` (und `particles`, `chart`,
  `m3d`) warnt dort, dass das Zeichnen fehlt. `dhrt --version` nennt „tray“
  nur, wo es `TRAY_*` gibt.
* GENTEX: jeder Befehl nimmt `w`/`width` und `h`/`height`.
  `CHAR_SET_INPUT`/`CHAR_SET_VARIABLE_JUMP` nehmen 0/1 wie jeder Schalter.
* **Handbuch:** die Tabellen nennen vorn den neuen Befehlsnamen, „— bisher
  …“ dahinter; der Hover kennt beide. `docs/werkzeuge.md` sagt, welches
  Modul in welcher Laufzeit steckt.

## Unter der Haube

**Zahlen.** 2943 Befehle (2940) in 57 Modulen, 237 Beispiele auf der
obersten Ebene von `examples/`, **6567 Fälle in 544 Prüfsammlungen** (6515
in 537) und 832 Rust-Testfunktionen (803).

* **Die Prüfwerkzeuge sehen, was sie zu sehen scheinen:** `dhrt test`
  überspringt ohne Grafik nur am Ergebnis und mit einer Regel für Fenster,
  Ton und Features (vorher galt auf Linux und macOS jeder Fall mit einer
  Feature-Meldung als übersprungen, auch ein falscher); der Unterschied
  zeigt Steuerzeichen sichtbar; die Buch-Prüfungen prüfen die laufende
  Laufzeit.
* **Zeilenenden:** jede byteweise verglichene Datei steht unter `eol=lf`
  (`werkzeugkette/zeilenenden` hält es fest), ein CRLF-Nachbau
  (`tests/pruef/_hilfen/crlf_kopie.dh`) prüft die Sammlungen so, wie die
  Windows-CI sie auscheckt.
* **Last und Zeit:** Warteschleifen in Prüffällen schlafen, keine Wanduhr
  ist mehr eine Erwartung.
* **Sperrklinken** zählen die verbliebenen Umgehungen der gemeinsamen
  Helfer (Optionswörter, Indexmeldungen, Typfehler); die Grenzen sinken mit
  jeder Umstellung. Jeder Name in einem Argumentleser ist ein Befehl.
* `rust/build_runtime.py` lehnt unbekannte Schalter ab; `dhrt --fehlende`
  kennt die neuen Namen.

## Was offen bleibt

* Ton ist auf Linux und macOS weiter fast nur über den Code geprüft (ein
  eigener Bau des Ton-Features ohne raylib wäre ein Umbau).
* Die bewusst nicht angeglichenen Stellen -- zugesagte Rückgaben,
  Parameternamen, Wertebereiche -- stehen mit Grund in der Restliste des
  Berichts (Abschnitt L).
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).
