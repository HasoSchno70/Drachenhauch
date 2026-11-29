# Inkonsistenzen in der Runtime `dhrt` -- dritte Runde

Stand 2026-11-29, Code von `main` nach #613 (`c0bfd25f`, Fassung 2026.54).
Untersucht wurde `rust/drachenhauch_runtime/src/` (160 Dateien, rund
143 600 Zeilen) mit `daten/builtin_index.json`, `daten/meldungen.en.txt`,
`docs/`, `tests/pruef/`, `.gitattributes`, `rust/build_runtime.py` und
`.github/workflows/ci.yml`.

**Die Frage:** Ist `dhrt` nach den Runden 1 und 2 (#609 bis #612) „aus
einem Guss“? Und kann nach dieser Runde und ihrer Umsetzung erst einmal
Schluss sein?

**Wie geprüft.** Ich habe in sechs Durchgängen frei gesucht, nicht nach den
Listen der alten Berichte:

1. Argumente, Meldungen und Fehlerformen.
2. Handles und Ressourcen.
3. Einheiten, Koordinaten, Optionswörter und Rückgabeformen.
4. Bauvarianten.
5. Zeilenenden sowie Zeit und Last in den Prüffällen.
6. Doku, Index, Namen und Sprachkern.

Dazu kam ein eigener Durchgang über die Kommandozeile. Die beiden alten
Berichte (`docs/intern/inkonsistenzen-runtime.md` und `-2.md`) habe ich erst
danach gelesen, nur zum Abgleich (Abschnitt I).

Diesmal ausdrücklich dabei:

- **Bauvarianten.** Neben dem vollen Bau gab es einen Bau wie im
  posix-Job, gebaut unter Windows.
- **CRLF.** Ein Nachbau des Windows-Checkouts mit CRLF in jeder Textdatei
  ohne `eol=lf`-Regel (3252 Dateien), verglichen mit derselben Kopie in LF.
- **Zeit und Last.** Alle Prüffälle mit Wartezeiten, Zeitgrenzen und
  Kindprozessen.

- **„Lauf“** heißt: mit einem kleinen Programm nachgestellt.
  - Voller Bau: `CARGO_TARGET_DIR=C:/dht3 python rust/build_runtime.py
    --hardware` (`dhrt 2026.54`).
  - CI-artiger Bau: `cargo build --profile gegenprobe --features "db pg
    mysql net http smtp pdf physik jit ffi tray"` (die Featureliste des
    posix-Jobs, `C:/dht3_ci`).
  - Die Durchgänge 1, 3, 5 und 6 liefen zum Teil mit dem installierten
    `dhrt 2026.54`, der Veröffentlichung desselben Stands. Die schwersten
    Befunde (E1, E2, C1, A1, D1 bis D3) habe ich am frischen Bau
    nachgestellt; die Ausgaben waren gleich.
  - `DHRT_SYSTEM_LANG=de`, für Englisch `DHRT_LANG=en`.
- **„Code“** heißt: am Quelltext gelesen, nicht gelaufen.
- **„CI-Lauf“** heißt: der ganze Lauf `dhrt test tests/pruef` am CI-artigen
  Bau mit `DHRT_NO_GRAPHICS=1`. Ergebnis: 537 Dateien, 6517 Fälle, 3757 ok,
  79 fehl, 2681 übersprungen.

**Fundstellen** sind relativ zu `rust/drachenhauch_runtime/src/`, sofern
nicht anders angegeben.

**Schwere** wie in den ersten beiden Berichten:

- **bricht etwas**: Plausibler Code rechnet still falsch, stürzt ab oder
  scheitert -- oder die CI wird rot bzw. übersieht Rotes.
- **verwirrt**: Nutzer stolpern, es gibt aber einen Ausweg.
- **innen**: nur innen unschön, Gefahr des Auseinanderlaufens.

**Vorschläge** halten `docs/stabilitaet.md` ein: Ein Name bleibt, ein neuer
kommt über `namen.rs` dazu; was still falsch rechnete, darf künftig melden.
Am Code wurde nichts geändert.

---

## Die Antwort in Kürze

**Fast.** Die Mechanik steht inzwischen fast überall, und an vielen Stellen
fand diese Runde nichts mehr:

- Laden, das scheitert, meldet sich überall gleich.
- Kein Vorrat vergibt eine Nummer neu, doppeltes Freigeben ist still.
- Die Argumentzahl stimmt in allen rund 2600 Match-Armen mit dem Index
  überein.
- Zeitspannen in ms lesen Kommazahlen gleich.
- Rechtecke decken dieselben Pixel, Kollisionen zählen halboffen.
- Die Meldung „gibt es in dieser Laufzeit nicht“ hat für zehn Familien
  denselben Wortlaut, und kein fehlendes Feature führt zu einem Panic.
- Lexer, Präprozessor, `.dhtest`-Leser, `dhrt pruef` und die
  `dhrt doku`-Erzeuger vertragen CRLF.

Was bleibt, hat drei Gestalten.

1. **Die Prüfwerkzeuge sehen weniger, als sie zu sehen scheinen.** Das ist
   neu in dieser Runde und am wichtigsten, weil es künftige Fehler
   unsichtbar macht.
   - Auf Linux und macOS gilt jeder Fall als übersprungen, sobald in seiner
     Ausgabe irgendeine Feature-Meldung steht. Das gilt auch für falsche
     Erwartungen und für eine bloße IMPORT-Warnung (A1).
   - Ein Bytevergleich gegen eine Datei ohne `eol=lf` wird in der
     Windows-CI rot, sobald der Läufer OpenGL hat (A2).
   - Die Buch-Prüfungen prüfen die Laufzeit unter `target/release`, nicht
     die, die gerade testet (A3).
   - Ton ist auf posix fast ungeprüft (A5).
2. **Einzelne Stellen rechnen still falsch.** Jede ist ein kurzer Eingriff:
   - `MIN`/`MAX` und `INT` verlieren bei großen Zahlen Stellen (C1, C2),
     `VAL` liest Hexzahlen falsch (C3).
   - Die typisierten `_OR`-Getter geben eine Vorgabe des falschen Typs
     zurück (E1).
   - `GUI_LABEL_SET(…, "selectable", "aus")` schaltet die Auswahl ein (E2).
   - `IMAGE_ROTATE(b, 90)` verliert einen Streifen (F1).
   - Bei Bildern: ein Modell zeichnet nach `IMAGE_FREE` ein fremdes Bild
     (D1), `ATLAS_FREE` gibt ein Bild des Programms frei (D2),
     freigegebene Lichter zählen weiter gegen die Grenze (D3),
     `WS_CLOSE` hält seinen Socket (D4).
3. **Das Muster der zweiten Runde lebt weiter: Die Regel steht, und es gibt
   einen Helfer, aber er wird nur zum Teil benutzt.**
   - `argument::optionswort` hat 6 Aufrufer, daneben stehen gut ein
     Dutzend eigene Wortleser (E3).
   - `argument::index_ausserhalb` hat 38 Aufrufer, 20 Stellen rechnen
     selbst. Daher kommt das bekannte „Index 5 ausserhalb [0..-1]“ (E5).
   - `argument::erwartet` steht neben fünf weiteren Formen für Typfehler
     (E6).
   - Die Grabsteine nennen den alten Freigeber (D11).
   - Was neu ist: Die Umsetzung von Runde 2 hat mehrere Befunde **selbst
     gebaut**. Die neuen `JSON_GET_*_OR` prüfen ihre Vorgabe nicht (E1),
     die neuen `_FREE`-Namen erscheinen nicht in den Grabsteinen (D11),
     und 258 Tabellenzeilen im Handbuch lehren weiter die alten Namen (G4).

**Einschätzung, ob danach Schluss sein kann:** ja, wenn die Umsetzung zwei
Dinge zugleich tut. Erstens die Befunde *bricht etwas* beheben (Rang 1 bis
14). Zweitens für jeden gemeinsamen Helfer eine Prüfung bauen, die die
Umgehungen zählt; das fehlte nach Runde 2. Die übrigen *verwirrt* und
*innen* können dann in die gewöhnliche Arbeit wandern. Abschnitt J sagt das
genauer.

---

## Rangliste nach Schwere

| # | Befund | Schwere | Abschnitt |
|---|---|---|---|
| 1 | Auf posix gilt jeder Fall als übersprungen, sobald irgendeine Zeile „gibt es in dieser Laufzeit nicht (ohne …“ ausgibt -- auch bei falscher Erwartung und bei einer bloßen IMPORT-Warnung; 5 heute grüne Fälle laufen auf Linux/macOS nie | bricht etwas | A1 |
| 2 | `werkzeug_platformer_sprites` vergleicht `sheet.json`/`player_atlas.json` Byte für Byte, beide ohne `eol=lf`: rot, sobald der Windows-Läufer OpenGL hat | bricht etwas | A2 |
| 3 | `MIN`/`MAX`/`CLAMP`/`ARRAY_MIN`/`ARRAY_MAX` vergleichen INTEGER über f64: `MAX` liefert über 2^53 den kleineren Wert | bricht etwas | C1 |
| 4 | `INT`/`FLOOR`/`CEIL`/`ROUND` eines INTEGER gehen über f64: Stellen weg, `INT(9223372036854775807)` meldet Überlauf | bricht etwas | C2 |
| 5 | Vier Zahlenleser: `VAL("&HFFFFFFFFFFFFFFFF")` = 1152921504606846975, das Literal ist -1; INPUT nimmt `inf`, lehnt `1e3` ab | bricht etwas | C3 |
| 6 | `JSON_GET_INT_OR(j, "x", "text")` liefert einen STRING (ebenso ECS, SCENE, `MAP_GET_OR`); nur SAVE prüft | bricht etwas | E1 |
| 7 | `GUI_LABEL_SET(l, "selectable", "aus")` (auch „off“, „nein“, „no“, „False“) schaltet die Auswahl EIN | bricht etwas | E2 |
| 8 | Modell mit Textur, dann `IMAGE_FREE`: das Modell zeichnet das nächste neu angelegte Bild | bricht etwas | D1 |
| 9 | Der Lade-Cache teilt Bild-Handles: `ATLAS_FREE` gibt ein Bild frei, das das Programm selbst geladen hat | bricht etwas | D2 |
| 10 | `LIGHT_POINT` liefert über der Grenze -1 statt eines Fehlers, und `LIGHT_FREE` macht keinen Platz frei: nach vier Lichtern geht keines mehr | bricht etwas | D3 |
| 11 | `WS_CLOSE` gibt den Platz nicht frei: Verbindung samt Socket bleibt bis zum Programmende, `WS_SEND` danach still FALSE | bricht etwas | D4 |
| 12 | `IMAGE_ROTATE(b, 90/-90/180)` verliert einen Streifen und verschiebt das Bild; `IMAGE_ROTATE_CW` dreht exakt | bricht etwas | F1 |
| 13 | Die Buch-Prüfungen prüfen `target/release/dhrt`, nicht die laufende Laufzeit; eine Gegenprobe oder ein Worktree mit eigenem Zielordner prüft das Buch gegen einen fremden Bau | bricht etwas | A3 |
| 14 | `MIN MOD -1` meldet Überlauf statt 0; `FOR i = big - 2 TO big` bricht nach der letzten Runde ab | bricht etwas | C7 |
| 15 | Sprachserver bei CRLF: Fehlerbereich auf dem `\r`, Schnellkorrektur fügt LF ein | verwirrt | G2 |
| 16 | Ton ist auf posix praktisch ungeprüft (139 von 146 Fällen übersprungen), weil Kira am Feature `graphics` hängt | verwirrt | A5 |
| 17 | Optionswörter: `optionswort` hat 6 Aufrufer, gut ein Dutzend eigene Leser; zwei Easing-Wortschätze, Busse nur englisch, Leerraum zählt | verwirrt | E3 |
| 18 | Index-Meldungen: 20 Stellen neben `index_ausserhalb`, leer = „[0..-1]“, bei `c[0]` der falsche Satz „DIM a[0] hat a[0] bis a[-1]“ | verwirrt | E5 |
| 19 | Die Kommandozeile mischt Sprache, Präfix und Rückgabecode; `dhrt pruef` meldet sich als „dhrt doku“ | verwirrt | G1 |
| 20 | Grabsteine nennen den alten Freigeber („wurde mit PDF_CLOSE geschlossen“ nach `PDF_FREE`) | verwirrt | D11 |

Knapp dahinter (alle *verwirrt*):

- **Prüffälle unter Last:**
  - Warteschleifen auf Kindprozesse drehen einen Kern, an 179 Stellen (A9).
  - `PROCESS_RUNNING` meldet FALSE, bevor die letzte Ausgabe da ist (A10).
  - Obergrenzen an der Wanduhr als Erwartung (A11).
  - Zwei Uhren unter `DHRT_FRAMES` (A12).
- **Ohne Grafik:** Befehle, die ohne Fenster antworten, fehlen in Bauten ohne
  Grafik ganz (B1).
- **Zahlen und Felder:**
  - Text als Wahrheitswert wird von sechs Lesern verschieden gelesen (E2).
  - Der Rückgabetyp hängt am Wert, etwa bei `MAX(1, 2.0)` (C5).
  - Fünf Zeilenende-Regeln (F9).
- **Doku und Namen:**
  - 258 Tabellenzeilen im Handbuch nennen nur alte Namen (G4).
  - `GENTEX_COLOR(w: …)` ist ein Compile-Fehler (G5).

---

## A. Prüfwerkzeuge, CI und Prüffälle

Neu in dieser Runde. Gemeinsam ist den Befunden: Die CI ist grün, aber nicht
deshalb, weil alles stimmt.

### A1 · posix überspringt jeden Fall mit einer Feature-Meldung in der Ausgabe -- auch falsche — *bricht etwas*

- **Wo:** `pruefsammlung.rs:1000-1010` (`bewerten_roh`):

  ```text
  let fehlt = |t| t.contains("gibt es in dieser Laufzeit nicht (ohne") || …;
  if ohne_grafik && (fehlt(stderr) || fehlt(stdout)) { return Uebersprungen("Build ohne Grafik") }
  ```

  Das steht VOR jeder Prüfung von `erwartet`/`fehler`/`enthaelt`. Es gilt
  für jedes Feature, nicht nur für Grafik. Es trifft auch die IMPORT-Warnung
  auf stderr (`bau.rs:172`, „Modul 'serial' gibt es in dieser Laufzeit
  nicht (ohne seriell gebaut)“).
- **Beleg (Lauf, CI-artiger Bau):** eine Sammlung mit drei absichtlich
  falschen Fällen. Ein Fall hat `IMPORT "serial"`, `PRINT 1 + 1` und die
  Erwartung `3`; einer ruft `USB_LIST()` mit falscher Erwartung; einer hat
  `--- fehler` mit einem Wort, das nicht vorkommt.
  - Mit `DHRT_NO_GRAPHICS=1` sind alle drei „uebersprungen: Build ohne
    Grafik“.
  - Ohne die Variable und am vollen Bau sind alle drei FEHL.
- **Diese Fälle sind ohne die Variable grün und laufen auf Linux/macOS nie**
  (Lauf, Vergleich über `geraete`, `laufzeit`, `sprache`, `module`):
  - `sprache/array_literal.dhtest` Z. 258 und Z. 278. Das ist reine
    Typprüfung; nur `IMPORT "gui"` löst die Warnung aus.
  - `sprache/import_optional.dhtest` Z. 129, ein Fall, der genau diese
    Meldung **erwartet**.
  - `geraete/modules_firmata.dhtest` Z. 37.
  - `geraete/modules_mqtt.dhtest` Z. 439. Er prüft NET, FIRMATA und MQTT und
    fällt nur an der Warnung von `IMPORT "serial"`.
- **Folge:** Fiele ein Feature aus der posix-Featureliste
  (`ci.yml`, Schritt Bau, wie 2026-11 mit `smtp`), würden seine Fälle auf
  Linux und macOS still übersprungen statt rot.
- **Die Doku sagt etwas anderes:** `docs/werkzeuge.md` sagt, übersprungen
  werde „einer, dem im Bau ohne raylib ein **Grafik**-Befehl fehlt“, und
  „ein Fall, der die Meldung ERWARTET, bleibt grün“. Das gilt nur für die
  Liste `KEIN_FENSTER` (`pruefsammlung.rs:970-976`).
- **Vorschlag:** Das Überspringen wegen eines fehlenden Features wird
  entschieden wie bei `KEIN_FENSTER`:
  - erst NACH der Bewertung, und nur für ein Ergebnis, das sonst FEHL wäre;
  - nur für die Features, die dem Lauf ausdrücklich fehlen
    (`DHRT_NO_GRAPHICS` = grafik, dialoge, video);
  - nur an einer Laufzeitfehler-Meldung, nicht an der IMPORT-Warnung.

  Eine Gegenprobe dazu ist eine Sammlung mit einem absichtlich falschen
  Fall, die in der posix-CI FEHL melden muss.

### A2 · Bytevergleich gegen eine CRLF-Datei: latent rot in der Windows-CI — *bricht etwas*

- **Wo:** `tests/pruef/werkzeuge/werkzeug_platformer_sprites.dhtest:85, 87`
  (`bytegleich("plat/sheet.json", …)`, ebenso `player_atlas.json`).
  - Die Vergleichsdateien `examples/platformer/sheet.json` und
    `examples/assets/player_atlas.json` stehen in keiner `eol=lf`-Regel.
    Code: `git check-attr` sagt `eol: unspecified`.
  - Der Generator schreibt LF.
- **Beleg (Lauf):** Im CRLF-Nachbau des Repos fällt der Fall mit
  „erwartet 'sheet.json TRUE', erhalten 'sheet.json FALSE'“. Die LF-Kopie
  ist grün, und das war der einzige Unterschied zwischen beiden Kopien über
  werkzeugkette, werkzeuge, buecher, grafik, ton, module, sprache, laufzeit
  und beispiele.
- **Warum die CI grün ist:** CI-Lauf 46188185753 (main, 2026-11-28),
  Job `test (3.12)`: „1 cases, 1 skipped“, weil der Läufer kein OpenGL
  hatte. Laut `ci.yml` hat er „mal einen OpenGL-Treiber und mal nicht“.
- **Dasselbe Muster gab es schon:** Am 2026-09-20 ist genau dieser Fehler
  für `*.xsb` und zwei Circuitrunner-JSONs in `.gitattributes`
  nachgetragen worden. Die Liste wird von Hand gepflegt.
- **Vorschlag:** Jede eingecheckte Datei, die ein Fall BYTEWEISE mit einer
  Ausgabe vergleicht, steht mit `text eol=lf` in `.gitattributes`. Ein Fall
  in `werkzeugkette` prüft das: Jede Vergleichsdatei eines
  `bytegleich`/`BUFFER_TO_HEX$`-Vergleichs geht gegen `git check-attr eol`.
  Alternativ vergleicht der Fall nach `REPLACE$(…, CHR$(13), "")`.

### A3 · Die Buch-Prüfungen prüfen eine andere Laufzeit als die laufende — *bricht etwas*

- **Wo:**
  - `buecher/referenz/buch/pruef_codebloecke.js:21-23` und
    `pruef_ausgaben.js` nehmen `rust/drachenhauch_runtime/target/release/dhrt`.
  - `tests/pruef/_hilfen/einstieg.dh:20-36` (`buchWerkzeugIn`) prüft vorher,
    ob es die Datei gibt („UEBERSPRINGEN: dhrt nicht gebaut“).
  - `tests/pruef/buecher/buch_pruefungen.dhtest` Z. 114 und 138 (über
    `nodelauf.dh`) prüft das nicht.
- **Beleg (CI-Lauf, im Worktree mit `CARGO_TARGET_DIR=C:/dht3_ci`):**
  - `buch_einstieg` und Co.: „uebersprungen … dhrt nicht gebaut“.
  - `buch_pruefungen`: FEHL „erwartet 'rueckgabe 0', erhalten 'rueckgabe 2'“
    und „genug ausgefuehrt FALSE“.
- **Folge:** Jede Gegenprobe (`target/gegenprobe/dhrt test …`) prüft das
  Buch gegen den release-Bau, also gegen den **unverfälschten**. Eine
  Änderung, die das Buch bricht, bleibt in der Gegenprobe grün; im Worktree
  mit eigenem Zielordner ist der Fall rot oder übersprungen, je nach
  Sammlung. CLAUDE.md sagt für `PROCESS_START`: „"dhrt" als Programm meint
  die eigene Laufzeit“. Die Node-Werkzeuge kennen diese Regel nicht.
- **Vorschlag:** Jeder Fall, der ein Werkzeug mit dhrt startet, gibt ihm die
  eigene Laufzeit mit. Als Argument geht das schon, als Umgebung
  `DHRT_EXE` wäre neu. Fehlt sie, überspringen beide Sammlungen gleich.

### A4 · Vier Regeln für das Überspringen — *verwirrt*

- **Wo:** `pruefsammlung.rs:574-593, 954-1010`, `main.rs:1412, 1628`.
- **Beleg (Code, Lauf):**
  - **Fenster** (`KEIN_FENSTER`): immer aktiv, nach der Bewertung, dazu
    vorher bei Rückgabe ≠ 0.
  - **Ton:** steht in derselben Liste und heißt dann „kein Fenster moeglich
    (NoDefaultOutputDevice)“.
  - **Feature:** nur mit `DHRT_NO_GRAPHICS`, vor der Bewertung, für jedes
    Feature, immer „Build ohne Grafik“ (A1). Auch ein fehlendes `serial`
    heißt so.
  - **`--- bild`:** ohne Grafik immer übersprungen, auch ohne die Variable.
  - **Gerät:** nur, wenn der Fall selbst `UEBERSPRINGEN:` druckt. Dieselbe
    Hardware-Meldung ist also unter Windows FEHL und unter posix
    übersprungen.
  - **Selbst gebaute Weichen** kennen nur „Kein Fenster“, nicht „ohne grafik
    gebaut“ (`laufzeit/process_front.dhtest` Z. 22, `werkzeuge/werkzeug_paket.dhtest`
    Z. 218). Im CI-Lauf (Windows ohne Grafik) sind sie FEHL statt
    übersprungen; in der CI ist diese Kombination heute nicht erreichbar.
- **Vorschlag:** Jede Art hat ihren Grund und Wortlaut („kein Fenster“,
  „keine Tonausgabe“, „ohne <feature> gebaut“). Jede wird gleich
  entschieden: nach der Bewertung, nur für ein sonst FEHL-Ergebnis.
  `docs/werkzeuge.md` listet die Arten.

### A5 · Ton ist auf posix praktisch ungeprüft — *verwirrt*

- **Wo:** `Cargo.toml`, `graphics = ["dep:raylib", "dep:kira", "dep:cpal", …]`;
  `bau.rs`, `("audio", &["graphics"])`.
- **Beleg (Lauf, CI-artiger Bau, `DHRT_NO_GRAPHICS=1`):** `tests/pruef/ton`
  ergibt 146 Fälle, 7 ok, 139 übersprungen. Dabei sind auch die Fälle, die
  nur rechnen und eine WAV schreiben (`AUDIO_NOTE`, `AUDIO_SAVE_WAV`,
  `--- ton`). `DHRT_NO_AUDIO` hat genau dafür die stumme Ausgabe.
- **Vorschlag:** Kira bekommt ein eigenes Feature ohne raylib, wie es `tray`,
  `webcam` und `a11y` schon haben, und die posix-CI schaltet es ein.

### A6 · Bauskript und Featurelisten — *verwirrt*

- **Wo:** `rust/build_runtime.py:121-174`, `ci.yml` (posix-Bau und
  `cargo test`), `docs/module-serial.md:112`, `docs/module-usb.md:123`.
- **Beleg (Code):**
  - `build_runtime.py` fragt Schalter nur mit `"--x" in args`, unbekannte
    nimmt es still hin. Die zwei Handbuchseiten empfehlen „`--hardware`
    (oder `--full`)“. `--full` gibt es nicht; der Bau käme ohne serial und
    usb heraus, ohne Meldung.
  - Die Featurelisten der Bauwege:
    - posix-CI: `… tray`.
    - `build_runtime.py --no-graphics`: ohne `tray`, also läuft
      `dhrt pruef tray` lokal anders als in der CI.
    - `cargo test` der CI: mit `webcam`, ohne `tray`.

    `ci.yml` verlangt selbst „gleicht am besten gegen `feats` in
    `rust/build_runtime.py` ab“.
  - `build_runtime.py:19` und `ci.yml` sprechen von „zwei kleinen
    Laufzeiten“, es sind drei (mini, konsole, spiel). `ci.yml` begründet den
    Grafikbau mit „unbekannte Builtins“, einer Meldung von vor 2026.54.
- **Vorschlag:** Das Bauskript lehnt unbekannte Schalter ab. Die Liste „ohne
  Grafik“ steht an einer Stelle (`build_runtime.py --no-graphics` druckt
  sie), und der posix-Job ruft genau diesen Weg.

### A7 · Der Ausgabevergleich sieht ein `\r` am Zeilenende nicht und zeigt Steuerzeichen roh — *verwirrt*

- **Wo:** `pruefsammlung.rs:524-529` (`ohne_logzeilen` mit `lines()`),
  `:902-907` (`glatt`), `:1042` (`enthaelt`), `:939-953` (`unterschied`).
- **Beleg (Lauf):** `PRINT "wert" + CHR$(13)` gegen `--- erwartet wert` ist
  grün, ebenso `--- enthaelt`. Ein `\r` mitten in der Zeile fällt auf, aber
  so: „erwartet 'wert', erhalten 'wert'“. Das erhaltene `"we\rrt"`
  überschreibt sich im Terminal selbst.
- **Folge:** Genau die Fehlerart eines CRLF-Checkouts ist mit einem
  Ausgabevergleich nicht zu fangen: Ein Wert trägt ein `\r` am Ende (F9),
  und `wert = "wert"` ist im Programm FALSE.
- **Vorschlag:** Nur `\r\n` -> `\n` normalisieren (`split('\n')` statt
  `lines()`). Text in Meldungen zeigt Steuerzeichen sichtbar
  (`escape_debug`).

### A8 · CRLF wird unter Windows nur ohne Fenster geprüft — *verwirrt*

- **Beleg:**
  - CI-Lauf 46188185753, Windows-Job (der einzige mit CRLF-Checkout):
    2360 von 6517 Fällen „kein Fenster“ übersprungen. Alles mit Fenster
    (IDE, Studio, gui, Werkzeuge mit Bildern) sieht CRLF nur an Tagen mit
    Treiber, dann alles auf einmal (A2).
  - Lauf, Nachbau: Der Rust-Test `jedes_sinnbild_ist_gezeichnet`
    (`gui.rs:6537-6539`) sucht `"\n}\n"` in `include_str!("gui.rs")`. Auf
    einem Klon mit `core.autocrlf=true` findet er nichts und stürzt an
    `unwrap` ab. In der CI läuft er nicht (ohne Grafik), lokal unter Windows
    mit Grafik schon.
- **Vorschlag:**
  - Rust-Tests über eingebettete Texte normalisieren erst `\r\n`, wie
    `ohne_testmodule` (`pruef.rs:1294`) es schon tut.
  - Vor einer Fassung läuft einmal der CRLF-Nachbau mit Fenster: eine Kopie
    der git-bekannten Dateien mit CRLF, dann die fensterabhängigen
    Sammlungen. Im Ordner `tests/pruef/_hilfen/` wäre das ein kleines
    Skript.

### A9 · Warteschleifen drehen einen Kern, und die Prüfplätze zählen Fälle statt Prozesse — *verwirrt*

- **Wo:**
  - 179 Stellen in 17 Sammlungen mit dem Muster
    `IF zz = "" AND NOT PROCESS_RUNNING(pc) THEN stille = stille + 1 : SLEEP(30)`.
    Geschlafen wird nur, wenn das Kind schon beendet ist.
  - `main.rs:1301-1330`: Plätze = Kerne, höchstens 8, je Fall einer.
- **Beleg (Lauf):** das Muster wörtlich, das Kind schläft 1,5 s: drei
  Millionen Abfragen in 1,7 s, ein Kern voll. Die Mehrheit macht es anders:
  `_hilfen/dhrtlauf.dh` (`dlStarten`, 191 Aufrufe) schläft jede Runde 20 ms.
- **Folge:** Auf dem Windows-Läufer (4 Kerne) laufen leicht 8 bis 12
  rechnende Prozesse, während Fälle aus A11 Obergrenzen messen.
- **Vorschlag:**
  - Eine Warteschleife schläft in jeder Runde ohne Ausgabe; die Fälle nehmen
    den gemeinsamen Helfer.
  - Ein Fall, der Kinder startet oder Zeit misst, zählt doppelt (eine
    Kopfzeile wie `--- plaetze 2` oder automatisch).

### A10 · `PROCESS_RUNNING` ist FALSE, bevor die letzte Ausgabe da ist — *verwirrt*

- **Wo:** `prozess.rs:46-60` (je Strom ein Lesefaden), `:195-202` (`laeuft`
  fragt nur `try_wait`).
- **Beleg (Code):** Ob der Lesefaden die letzte Zeile schon abgelegt hat,
  weiß niemand. CLAUDE.md macht daraus die Regel „bis zu fünf leere
  Abfragen“. Drei Fälle halten sie nicht ein:
  - `ide/ide_bausteine.dhtest:48-60`, EIN Lesen nach dem Ende;
  - `ide/ide_bausteine.dhtest:84-96`, drei Lesungen nach `SLEEP(60)`;
  - `ide/werkzeug_ide_baum_navigation.dhtest:111-113`.

  In 480 Versuchen fehlte hier keine Zeile, das Fenster ist klein. Laut
  `ide_bausteine.dhtest:21` gab es den Wackler 2026-10-24 auf macOS.
- **Vorschlag:** Die Laufzeit macht das Ende eindeutig: `PROCESS_RUNNING`
  ist erst FALSE, wenn das Kind beendet ist UND beide Lesefäden EOF hatten
  (mit kurzer Frist für Enkel, die die Leitung offen halten). Dann wird die
  Fünf-Abfragen-Regel überflüssig.

### A11 · Obergrenzen an der Wanduhr und feste Pausen als Erwartung — *verwirrt*

- **Wo (Auswahl, alle ohne `--- langsam`/`--- seriell`):**
  - `sprache/globale_felder.dhtest:129-150`: das Verhältnis zweier Messungen,
    `global_ms < lokal_ms * 3 / 2 + 15`.
  - `sprache/zeichenketten_stellen.dhtest:124` (`< 0.5` s),
    `sprache/zeichenketten_anhaengen.dhtest:162, 176, 499`.
  - `module/modules_html.dhtest:455`: zwei Abrufe `< 550` ms bei 300 ms
    Serverpause.
  - `fenster/fenster_prozess.dhtest:84, 90`, `gui/gui_textarea_lange_zeile.dhtest:115`.
  - `laufzeit/print_zeitnah.dhtest:15, 35`: Nach `SLEEP(900)` muss das Kind
    schon geschrieben haben; seine Startzeit steckt in der Erwartung.
  - `laufzeit/process_detached.dhtest:37-44`: eine negative Erwartung
    („schrieb FALSE“) nach `SLEEP(3500)`. Bei einem nur langsamen Kind ist
    sie grün, ohne dass das Beenden geprüft wäre.
  - `geraete/hotplug.dhtest:28, 32`.
- **Beleg:** Code. Alles ist hier grün, ein Wackler ist nicht belegt; die
  Abhängigkeit schon.
- **Vorschlag:** An die Wanduhr gehört nur eine UNTERE Grenze („hat
  gewartet“) oder eine Obergrenze mit Faktor ≥ 5 gegen den Normalwert.
  Tempovergleiche laufen `--- seriell`. Eine negative Erwartung prüft erst,
  dass die Gegenprobe in derselben Zeit eintritt.

### A12 · Unter `DHRT_FRAMES` gehen zwei Uhren — *verwirrt*

- **Wo:**
  - **Bild-Uhr:** `DELTA` (`graphics.rs:7980`), `uhr_jetzt` der gui,
    `spieluhr.rs` (TWEEN, `TIMER_AFTER`, `CAMERA_SHAKE`).
  - **Wanduhr:** `MILLIS`/`TIMER` (`builtins.rs:1434`), `GET_TIME`
    (`graphics.rs:8383`), der stumme Ton.
- **Beleg (Lauf):** 30 Bilder zu je 40 ms Arbeit, `DHRT_FRAMES=40`.
  - Summe `DELTA` = 0,5; `GET_TIME`, `MILLIS` und `TIMER` = 1,25 s.
  - `TIMER_AFTER(250)` feuert in Bild 13.
  - Ohne die Variable feuert er in Bild 6.
- **Folge:** Die IDE plant mit `GET_TIME()` (`ide/ide.dh`, „Prüfung 0,6 s
  nach dem Öffnen“, Autosichern), Aufnahmen klicken nach Bildern. Auf einem
  belasteten Läufer verschiebt sich, in welchem Bild die IDE prüft.
  `spieluhr.rs:5-9` beschreibt genau diese Falle für TWEEN.
- **Vorschlag:** Unter `DHRT_FRAMES` geht `GET_TIME` mit der Spieluhr;
  `MILLIS`/`TIMER` bleiben Wanduhr (Messen, Fristen). Die Doku sagt, welche
  Uhr ein Ablauf nehmen soll, der in Tests bildgenau sein muss.

---

## B. Bauvarianten in der Laufzeit

### B1 · Befehle, die ohne Fenster antworten, fehlen in Bauten ohne Grafik ganz — *verwirrt*

- **Wo:** `vm_grafik.rs`: `clipboard_get` 383, `inkey$` 790, `joystick_count`
  798, `quitrequested` 814, `notify` 899, `openurl` 907, `mousewheel` 910,
  `delta` 979. Alle stehen in `try_graphics`, und das liefert ohne Feature
  `Ok(None)` (`vm_gui.rs:16-19`).
- **Beleg (Lauf):**
  - Voller Bau ohne `SCREEN`: `JOYSTICK_COUNT()` = 0, `DELTA()` = 0.0,
    `CLIPBOARD_GET$()` = "" (mit `DHRT_CLIPBOARD=privat`), `QUITREQUESTED()`
    = FALSE, `INKEY$` = "", `NOTIFY` ohne Fehler.
  - CI-artiger Bau (ebenso dhrt-mini und dhrt-konsole): jeder Aufruf „gibt
    es in dieser Laufzeit nicht (ohne grafik gebaut)“.
  - `OPENDOC` geht überall (`vm_system.rs:495`), `OPENURL` nicht.
  - `MOUSEWHEEL`, `MOUSEX` und `QUITREQUESTED` verhalten sich ohne Fenster
    auf drei Arten.
  - Die private Zwischenablage, die laut CLAUDE.md jedes Prüfkind bekommt,
    ist ohne Grafik nicht erreichbar.
- **Vorschlag:** Ein Befehl mit sinnvoller Antwort ohne Fenster (Ruhewert
  oder Systemaufruf) steht außerhalb von `try_graphics` und antwortet in
  jedem Bau gleich.

### B2 · `dhrt --version` nennt „tray“, TRAY_* fehlen aber — *verwirrt*

- **Wo:**
  - `bau.rs:29`: `da: cfg!(feature = "tray")`.
  - `bau.rs:118`, Kommentar: „unter Windows in jedem Bau“.
  - `vm_grafik.rs:869-905`: TRAY_* und NOTIFY nur in `try_graphics`.
- **Beleg (Lauf, CI-artiger Bau unter Windows):**
  - `--version` meldet „dabei: tray, …“.
  - `TRAY_SHOW` und `NOTIFY` melden „ohne grafik gebaut“.
- **Vorschlag:** „dabei“ heißt, die Befehle antworten. Ohne Grafik steht
  tray als „nur Selbsttest“ da oder unter „fehlt“.

### B3 · `MODULE_AVAILABLE` beantwortet „zum Teil da“ je Modul anders — *verwirrt*

- **Wo:** `preprocess.rs:191-206`, `bau.rs:52-82`,
  `docs/builtins-core.md:1186`.
- **Beleg (Lauf, CI-artiger Bau):**
  - **TRUE, obwohl Teile fehlen:** `sprite`, `chart` und `controller`
    melden TRUE, aber `SPRITE_DRAW`, `CHART_DRAW` und `PARTICLE_DRAW`
    fehlen, und aus `m3d` fehlen fünf Befehle.
  - **FALSE, obwohl Teile gehen:** `midi` meldet FALSE, aber die MIDI-Dateien
    und Noten gehen (19 von 58 Befehlen).
  - **Die IMPORT-Warnung folgt derselben Regel:** `IMPORT "midi"` warnt „nur
    zum Teil“, `IMPORT "sprite"` warnt gar nicht.
  - **Die Doku verspricht etwas anderes:** „dieselbe Antwort wie
    `dhrt --version` unter ‚dabei‘“, dort stehen aber Features, keine
    Module.
- **Vorschlag:** Teilmodule stehen ausdrücklich in `bau::MODULE` und werden
  gleich behandelt. Für ein solches Modul liefert `MODULE_AVAILABLE` TRUE,
  und die IMPORT-Warnung nennt den fehlenden Teil.

### B4 · `dhrt --fehlende` hält jeden neuen Namen für fehlend — *innen*

- **Wo:** `main.rs:2584-2606`. `fehlende_main` ruft mit dem rohen Namen,
  ohne `namen::kanonisch`.
- **Beleg (Lauf, voller Bau):**
  `dhrt --fehlende money_new time_now file_exists geld_neu fileexists`
  liefert `money_new time_now file_exists`. Über den Index sind es gut 100
  neue Namen.
- **Folgen:** Der Export ist nicht betroffen, er fragt mit den Namen aus dem
  Bytecode. Jedes Werkzeug, das mit Quelltextnamen fragt, bekommt aber
  falsche Antworten.
- **Vorschlag:** Jeder Einstieg, der Befehle nach Namen ruft, bildet den
  Namen erst über `namen::kanonisch` ab.

### B5 · Sonderwortlaute neben `bau::fehlt_meldung` — *innen*

- **Beleg (Code, Lauf):**
  - **ffi:** `ffi.rs:1446, 1476`, „fremde Bibliotheken … gibt es in dieser
    Laufzeit nicht“. Die englische Vorlage sagt „do not exist“, und
    `pruefsammlung.rs:1007` sucht „does not exist“, findet sie also nicht.
  - **Pakete:** `paket.rs:180`, ohne Befehl vorn.
  - **Dialoge:** `vm_grafik.rs:1078-1083` hängt „nicht im Browser“ auch in
    einem Desktop-Bau an.
  - **Firmata und Modbus:** `firmata.rs:308` und `modbus.rs:299` setzen
    ihren Ausweg hinter den Bauhinweis.
  - **`--version`:** bleibt unter `DHRT_LANG=en` deutsch („dabei:“,
    „datenbank, netz, wlan“), die IMPORT-Warnung übersetzt dieselben Namen.
- **Vorschlag:** Jede Meldung „fehlt im Bau“ entsteht in `bau::fehlt_meldung`,
  ein Zusatz kommt als eigener Parameter.

### B6 · Doku zu Bauvarianten veraltet oder nicht da — *innen*

- **Beleg (Code):**
  - Die Feature-Meldung ist veraltet beschrieben:
    - `docs/module-serial.md:112` und `docs/module-db.md:239` sagen „nicht
      verfuegbar“;
    - `docs/module-video.md:83` sagt „die Befehle sind unbekannt“.
  - `docs/werkzeuge.md` zeigt `--version` von 2026.8, und `midi` fehlt in
    der Hardware-Aufzählung.
  - Welche Module in welcher Laufzeit stecken (voll, spiel, konsole, mini,
    Web), steht nirgends als Tabelle. `module-pdf.md` und
    `module-physics2d.md` sagen es nicht.
- **Vorschlag:** Eine Tabelle Modul × Laufzeit, erzeugt aus `bau::MODULE`,
  `LAUFZEITEN` und den Web-Features (`dhrt doku`), steht in
  `docs/werkzeuge.md`.

---

## C. Zahlen und Sprachkern

### C1 · `MIN`/`MAX`/`CLAMP`/`ARRAY_MIN`/`ARRAY_MAX` vergleichen INTEGER über f64 — *bricht etwas*

- **Wo:** `builtins.rs:1840-1855`, `:2341-2353`; `jit.rs:3749, 3761`.
  Der Kommentar dort sagt: „verglichen wird ueber f64“.
- **Beleg (Lauf, frischer Bau, JIT an und aus gleich):**

  ```text
  a = 9007199254740993 : b = 9007199254740992
  MAX(b, a) -> 9007199254740992   MAX(a, b) -> 9007199254740993   a > b -> TRUE
  ```

  Ebenso `MIN`, `ARRAY_MAX([b, a, b])` und `CLAMP(a, 0, b)` (liefert a).
  `SORT` und die Operatoren rechnen richtig.
- **Vorschlag:** Zwei INTEGER vergleichen sich überall exakt, über f64 nur,
  wenn ein FLOAT dabei ist. Das gilt in der VM, im Maschinencode und beim
  Falten.

### C2 · `INT`/`FLOOR`/`CEIL`/`ROUND` eines INTEGER gehen über f64 — *bricht etwas*

- **Wo:** `builtins.rs:1319-1321, 1703-1707` (`a_num` + `ganz_aus`);
  `jit.rs:3658` macht es bewusst nach.
- **Beleg (Lauf):**
  - `INT(9007199254740993)` = 9007199254740992, ebenso FLOOR, CEIL und
    ROUND.
  - `INT(9223372036854775807)` meldet „INT: Ganzzahl-Ueberlauf“.
- **Vorschlag:** Ein INTEGER kommt unverändert zurück.

### C3 · Vier Zahlenleser — *bricht etwas* (VAL-Hex), sonst *verwirrt*

- **Wo:** `builtins.rs:7252` (`val_lesen`), `:630` (`parse_number`,
  ISNUMERIC/TRYVAL), `vm_helfer.rs:1070` (`coerce_input`, INPUT),
  `lexer.rs:208` (`radix_i64`).
- **Beleg (Lauf, frischer Bau):**
  - `VAL("&HFFFFFFFFFFFFFFFF")` = 1152921504606846975, während das Literal
    -1 ergibt. Der Leser bricht beim Überlauf still nach 15 Ziffern ab
    (`builtins.rs:7273-7275`). `ISNUMERIC` liefert FALSE.
  - INPUT in INTEGER lehnt `1e3` und `&HFF` ab, obwohl ISNUMERIC TRUE sagt.
  - INPUT in FLOAT nimmt `inf`, `NaN` und `1e400`, die ISNUMERIC ablehnt.
  - INPUT in BOOLEAN macht aus jedem unbekannten Wort still FALSE (E2).
  - `VAL("&O17")` = 15, das Literal `&O17` ist ein Lexer-Fehler.
- **Vorschlag:** EIN Zahlenleser für VAL, ISNUMERIC, TRYVAL und INPUT. Hex
  ist dort ein 64-Bit-Muster wie im Lexer, ein Überlauf ist nie still, und
  INPUT nimmt, was ISNUMERIC bejaht.

### C4 · `HEX$`/`BIN$`/`OCT$` negativ mit Vorzeichen — *verwirrt*

- **Wo:** `builtins.rs:2160-2163` (`format!("-{:X}", -n)`).
- **Beleg (Lauf):** `HEX$(-1)` = „-1“, `BIN$(-2)` = „-10“, und
  `VAL("&H" + HEX$(-1))` = 0, es gibt also keinen Rundweg. `-n` auf
  i64::MIN läuft nur, weil das Release-Profil ohne Überlaufprüfung baut; in
  `cargo test` wäre es ein Panic.
- **Vorschlag:** Diese Befehle zeigen das 64-Bit-Muster wie das Literal.

### C5 · Der Rückgabetyp hängt am Wert — *verwirrt*

- **Wo:** `builtins.rs:1840-1855` (MIN/MAX/CLAMP), `:1896-1905` (WRAP
  liefert immer FLOAT).
- **Beleg (Lauf):**
  - `TYPEOF(MAX(1, 2.0))` = FLOAT, aber `TYPEOF(MAX(3, 2.0))` = INTEGER.
  - `WRAP(12, 0, 10)` = 2.0, `CLAMP(12, 0, 10)` = INTEGER.

  Genau aus diesem Grund steht `/` seit 2026-09 auf „immer FLOAT“.
- **Vorschlag:** Der Typ folgt den Argumenten (alle INTEGER → INTEGER),
  nicht dem Gewinner.

### C6 · „Hier gehört eine Ganzzahl hin“: drei Regeln — *verwirrt*

- **Wo:**
  - Nur `Value::Int`: Feldindex (`vm_helfer.rs:311, 318, 327, 357`),
    DIM-Größe, `EXIT` (`vm_system.rs:186`), `SCENE_SET_INT`
    (`vm_spiel.rs:73`), `ECS_ADD_INT` (`builtins.rs:5353`), `ENUM_NAME`, die
    Leinwandfarbe.
  - Glatte Kommazahl gilt (`argument::int`): `ARRAY_REMOVE_AT`, `MID$`,
    `LEFT$`, `CHR$`, `SAVE_SET_INT`, `JSON_SET_INT`.
  - Gerundet: chart und Partikel (`a_int_gerundet`).
  - Pixel: Grafik schneidet ab (`argument::koord`), die gui verlangt
    INTEGER.
- **Beleg (Lauf):**
  - `a[4 / 2]` ist ein Fehler, `MID$(s, 4 / 2, 2)` und
    `ARRAY_REMOVE_AT(a, 2.0)` gehen.
  - Mit `w = 101`:
    - `GUI_WINDOW("t", w / 2, …)` meldet „erwartet INTEGER (Arg 2),
      erhalten FLOAT 50.5“;
    - `CHART_NEW("line", w / 2, …)` rundet auf 51;
    - `IMAGE_NEW(w / 2, 10)` schneidet auf 50 ab.
  - `"x" * 2.0` meldet „erwartet Zahlen, erhalten STRING und FLOAT“, das ist
    irreführend, denn `"x" * 2` geht.
- **Vorschlag:** Eine Regel je Rolle, hingeschrieben in
  `docs/stolpersteine.md`:
  - Index und Größe nehmen nur INTEGER, auch in den Feldbefehlen mit Index.
  - Stellen und Anzahlen in Befehlen nehmen eine glatte Kommazahl.
  - Pixel gehen überall über `argument::koord`.

### C7 · Ganzzahlränder: `MIN MOD -1` und FOR bis zur Grenze — *bricht etwas* (Randfall)

- **Wo:** `vm_helfer.rs:987` (`checked_rem`), `vm.rs:3260, 3268` (FOR
  addiert vor dem Endvergleich); der Maschinencode macht es nach.
- **Beleg (Lauf):**
  - `(-big - 1) MOD -1` meldet „Ganzzahl-Ueberlauf bei 'MOD'“, statt 0.
  - `FOR i = big - 2 TO big` läuft drei Runden und meldet dann „Ganzzahl-
    Ueberlauf bei '+'“.
- **Vorschlag:** `y = -1` → MOD liefert 0, im gemeinsamen `modulo`. Die
  Schleife endet, bevor der nächste Schritt über die Grenze geht.

### C8 · Slicing und Untergrenzen — *verwirrt*

- **Wo:**
  - `vm_helfer.rs:404-447` (`apply_slice`);
  - `builtins.rs:4239-4248` (BUFFER_SLICE klemmt, „genau wie das
    Array-Slicing“);
  - `docs/sprache.md:1252` („Slicing klemmt“);
  - `vm.rs:2904-2920` (FILTER ohne `unten`).
- **Beleg (Lauf):**
  - **Klemmen:**
    - `a[1:99]` klemmt;
    - `a[-1:2]` meldet „Slice: negativer Index“, ohne Befehl, ohne Wert,
      ohne englische Vorlage;
    - `BUFFER_SLICE(b, 3, 1)` liefert ein leeres Ergebnis.
  - **Untergrenze**, bei `DIM f[1 TO 5]`:
    - `LBOUND(ARRAY_MAP(f, …))` = 1 und `LBOUND(ARRAY_COPY(f))` = 1;
    - `LBOUND(ARRAY_FILTER(f, …))` = 0 und `LBOUND(f[2:4])` = 0.
- **Vorschlag:** Slices klemmen an beiden Enden wie BUFFER_SLICE. Die Doku
  sagt: „Ein neues Feld, dessen Plätze nicht denen der Quelle entsprechen
  (FILTER, Slice), beginnt bei 0“.

---

## D. Handles und Ressourcen

### D1 · Ein Modell zeichnet nach `IMAGE_FREE` seiner Textur ein fremdes Bild — *bricht etwas*

- **Wo:** `graphics.rs:6010-6046`. Der Kommentar dort räumt es ein;
  MODEL_TEXTURE hält nur die GL-ID, und die Textur wird sofort entladen.
- **Beleg (Lauf, Bildschirmfoto):** Ein Würfel bekommt ein rotes Bild,
  dann `IMAGE_FREE(rot)`, dann `IMAGE_NEW(8, 8, GREEN)`. Der Würfel ist
  **grün** (Mitte rgb 0 255 0): Die GL-ID ging an das neue Bild. Andersherum,
  mit einem schon freigegebenen Bild, wird MODEL_TEXTURE abgelehnt.
- **Vorschlag:** Wer ein Handle in eine andere Ressource einbaut, merkt sich
  die Nummer. `IMAGE_FREE` eines eingebauten Bildes löst die Verbindung (das
  Modell zeigt Weiß) oder ist ein Fehler.

### D2 · Der Lade-Cache teilt Handles: `ATLAS_FREE` gibt das Bild des Programms frei — *bricht etwas*

- **Wo:** `graphics.rs:5951` (Cache bei LOADIMAGE), `:7070` (ATLAS_LOAD über
  denselben Cache), `:7087-7095` (ATLAS_FREE gibt das Bild frei); Klänge
  `audio.rs:1835-1853`.
- **Beleg (Lauf):**
  - `meins = LOADIMAGE("blatt.png")`, `ATLAS_LOAD("blatt.json")` mit
    demselben Bild, `ATLAS_FREE(at)`, danach `IMAGE_WIDTH(meins)`. Das
    meldet „das IMAGE-Handle 1 wurde mit IMAGE_FREE freigegeben“, obwohl
    das Programm IMAGE_FREE nie gerufen hat.
  - Zwei `LOADIMAGE("c.png")` liefern dieselbe Nummer. `IMAGE_FREE(a1)`
    macht auch `a2` ungültig.
  - LOADMODEL, LOADFONT und SHADER_LOAD haben keinen Cache.
- **Vorschlag:** Ein Handle hat genau einen Besitzer. Der Cache zählt
  Teilhaber und gibt erst beim letzten frei, oder jeder Ladeaufruf bekommt
  eine eigene Nummer über derselben Textur.

### D3 · `LIGHT_POINT` liefert -1 statt Fehler, `LIGHT_FREE` macht keinen Platz — *bricht etwas*

- **Wo:** `graphics.rs:459` (`MAX_LIGHTS = 4`), `:4653-4656` (`return -1`),
  `:4681-4687` (LIGHT_FREE setzt nur `enabled = false`).
- **Beleg (Lauf):** Viermal `LIGHT_POINT` und `LIGHT_FREE`, dann
  `LIGHT_POINT`: Das Ergebnis ist `-1`, ein INTEGER ohne Art. Danach meldet
  `LIGHT_SET_POS` „ungueltiges LIGHT-Handle -1“.
- **Vorschlag:** Über der Grenze ist Anlegen ein Fehler, der die Grenze
  nennt. Gezählt werden lebende Lichter; den Shaderplatz bekommt ein neues
  Licht, die Nummer nicht.

### D4 · `WS_CLOSE` gibt den Platz nicht frei — *bricht etwas*

- **Wo:** `vm_dienste.rs:1450-1461` (nur `schliessen`, kein `freigeben`),
  `websocket.rs:364-379`. Zum Vergleich gibt `NET_CLOSE` frei
  (`vm_dienste.rs:181`), ebenso MQTT (`:1033`).
- **Beleg (Code):** Nach `WS_CLOSE(c)` bleibt die Verbindung samt Puffer
  und Socket im Vorrat. `WS_SEND` liefert still FALSE statt des Grabsteins
  (`websocket.rs:339`); den Grabstein-Text in `vm_dienste.rs:1400` gibt es,
  er erscheint aber nie. Ein Server, der viele Gäste annimmt und schließt,
  sammelt sie bis zum Ende. Ein Lauf war nicht möglich: `WS_CONNECT` an den
  eigenen Server wartet im selben Faden auf den Handschlag.
- **Vorschlag:** `_CLOSE` gibt frei wie `NET_CLOSE`.

### D5 · `VIDEO_IMAGE`/`WEBCAM_IMAGE` geben das innere Bild heraus — *verwirrt*

- **Wo:** `vm_geraete.rs:192, 197, 833, 841`; `graphics.rs:6875-6880`
  (`draw_image_rect` prüft nicht).
- **Beleg (Lauf):**
  - `IMAGE_FREE(VIDEO_IMAGE(v))` bleibt still, VIDEO_DRAW zeichnet danach
    einen Platzhalter.
  - `VIDEO_FREE(v)` macht das IMAGE des Programms ungültig, die Meldung
    nennt IMAGE_FREE.
  - `RENDERTARGET_IMAGE` dagegen liefert eine eigene Kopie.
- **Vorschlag:** Ein `_IMAGE`-Abfrager liefert immer eine Kopie oder ein
  Handle, das IMAGE_FREE ablehnt („gehoert VIDEO 0“).

### D6 · gui nimmt Bild- und Schriftnummern ungeprüft — *verwirrt*

- **Wo:**
  - `gui_widgets.rs:59-103`: GUI_IMAGE, GUI_CARD, GUI_ICON_BUTTON und
    GUI_SET_ICON prüfen nicht.
  - Nur `vm_gui.rs:747-755` prüft (GUI_SET_IMAGE).
  - `graphics.rs:6013-6015` behauptet das Gegenteil.
  - `vm_gui.rs:1157-1160`: GUI_SET_FONT.
- **Beleg (Lauf):**
  - `GUI_IMAGE(w, …, 9999)` wird angenommen und still gezeichnet,
    `GUI_SET_IMAGE(gi, 9999)` meldet einen Fehler.
  - Nach `FONT_FREE(f)` meldet GUI_SET_FONT „ungueltiges FONT-Handle 1“,
    SETFONT dagegen „… wurde mit FONT_FREE freigegeben“.
- **Vorschlag:** Jeder Befehl, der ein IMAGE oder FONT ablegt, prüft es wie
  GUI_SET_IMAGE. -1 bleibt „keins“.

### D7 · Setzen auf einem freigegebenen SOUND ist still — *verwirrt*

- **Wo:** `audio.rs:1161-1165`. `slot_mut` prüft die Nummer, nicht die
  Daten.
- **Beleg (Lauf):** Nach `SOUND_FREE(s)` laufen `AUDIO_SET_VOLUME`,
  `AUDIO_PITCH` und `AUDIO_PAN` still. `AUDIO_PLAY` meldet den Grabstein.
- **Vorschlag:** Setzer gehen über den Griff mit Grabstein.

### D8 · Freigeben mit Abhängigen — *verwirrt*

- **Wo:** `audio.rs:2262-2269, 2358-2369` (SAMPLE), `audio.rs:1553-1559`
  (LISTENER), `vm_dienste.rs:53-56` (DB).
- **Beleg (Lauf):**
  - **SAMPLE:** 12 Tonhöhen mit SAMPLE_PLAY ergeben 12 Klänge; nach
    `SAMPLE_FREE` sind es weiter 12. Das ist ein Leck, obwohl
    `AUDIO_SOUND_COUNT` eigens „gegen Puffer-Akkumulation“ da ist.
  - **LISTENER:** Nach `AUDIO_LISTENER_FREE` spielt sein Emitter weiter.
  - **DB:** Nach `DB_CLOSE` liefert das DB_RESULT weiter Zeilen.
  - **gui und ATLAS** ziehen ihre Kinder mit.
- **Vorschlag:** Eine Regel: Was ein Befehl selbst angelegt hat, gibt sein
  Besitzer mit frei. Ein Kind meldet sich nach dem Freigeben der Eltern wie
  ein gui-Widget (`gui.rs:4411`).

### D9 · Zustandsfragen und nie vergebene Nummern — *verwirrt*

- **Wo:**
  - `handle.rs:269-277` (`zustand`, geschlossen = FALSE) gilt für NET, MQTT,
    WS, SERIAL, FIRMATA und BT.
  - Über `griff_mut`, also mit Fehler, laufen `PROCESS_RUNNING`
    (`vm_system.rs:323`), `WINDOW_ALIVE`, `DB_PING` und `VIDEO_PLAYING`.
  - Still sind `timer.rs:57`, `hintergrund.rs:113` und `physics2d.rs:306`.
- **Beleg (Lauf):**
  - Nach dem Schließen: `NET_IS_CONNECTED` = FALSE, `PROCESS_RUNNING` meldet
    „… wurde mit PROCESS_CLOSE geschlossen“.
  - Nie vergeben:
    - `TIMER_ACTIVE(999)` = FALSE, aber `TIMER_CANCEL(999)` ist ein Fehler;
    - `HTTP_URL$(999)` = „“;
    - `PHYS2D_REMOVE_JOINT(w, 42)` bleibt still.
- **Vorschlag:** Jede Ja/Nein-Zustandsfrage (`*_IS_*`, `*_RUNNING`,
  `*_ALIVE`, `*_PING`, `*_PLAYING`) geht über `handle::zustand`: geschlossen
  = FALSE, nie vergeben = Fehler. Das ist die Regel aus Runde 2, A5, für
  alle Arten.

### D10 · „Kein Handle“ ist NIL oder -1 — *verwirrt*

- **Beleg (Lauf):**
  - `TYPEOF(NET_TCP_ACCEPT(ls))` = NIL.
  - `WS_ACCEPT(s)` = -1, ebenso `CLIPBOARD_GET_IMAGE`.
  - Die gui-Abfragen liefern -1.

  `IF k >= 0` geht bei NIL nicht, `IF k = NIL` nicht bei -1.
- **Vorschlag:** „Noch keins“ ist bei Befehlen, die ein Handle liefern,
  immer -1. Das ist der Befund aus Runde 1, A12; die Regel ist weiter nicht
  festgelegt.

### D11 · Grabsteine nennen den alten Freigeber — *verwirrt*

- **Wo:** `vm_dienste.rs:27, 34, 118, 305, 543, 818, 839, 1403` geben
  „DB_CLOSE_RESULT“, „NET_CLOSE_LISTENER“, „SMTP_CLOSE“, „XLSX_CLOSE“,
  „PDF_CLOSE“, „HTTPD_STOP“ und „WS_STOP“ an `handle.rs`. Die neuen Namen
  stehen in `namen.rs:30, 37-42`.
- **Beleg (Lauf):**
  - Nach `PDF_FREE(p)` meldet `PDF_TEXT` „das PDF-Handle 0 wurde mit
    PDF_CLOSE geschlossen“.
  - Nach `HTTPD_CLOSE(h)` meldet `HTTPD_PORT` „… mit HTTPD_STOP gestoppt“.
  - `TIME_FROM_PARTS` empfiehlt „ZEIT_PLUS“.

  `builtin_name_einsetzen` (`vm.rs:348`) setzt den geschriebenen Namen nur
  vorn ein, im Satz nicht.
- **Vorschlag:** Der Freigeber in einer Meldung ist immer der neue Name, mit
  seinem Verb („freigegeben“). Ein Test prüft, dass kein alter Name aus
  `namen::NEU` in einem Meldungstext steht.

### D12 · Kleinere Handle-Reste — *innen*

- **Physik-Körper:** Sie sind nackte INTEGER mit eigenem Satz und trennen
  „nie angelegt“ nicht von „entfernt“ (`builtins.rs:6221-6231`).
  `PHYS2D_BODY_FREE(w, 42)` hat einen dritten Satz.
- **Wortlaute neben `handle.rs`:** „abgeholt oder abgebrochen“
  (`hintergrund.rs:72`), „bereits zerstoert“ (`gui_menues.rs:638`, das Wort
  des alten GUI_DESTROY), dazu `ungueltig` von Hand in `gui.rs` und
  `gui_menues.rs`.
- **IMAGE_FREE** steht im Index unter `imgfx`, die Erzeuger unter `core`.
  Lauf: Ein Programm, das nur LOADIMAGE nutzt, bekommt eine
  IMPORT-Warnung.
- **GUI_MENU_ITEM** ist eine Handle-Art ohne Freigeber. `GUI_CLICKED(widget)`
  trägt im Index keine Art, also geht ein Fenster als Widget durch.
- **Abräumen nach dem Freigeben:** Wann es geschieht, entscheidet jede Art
  anders (IMAGE, MODEL, FONT/SHADER/RT, MODEL_ANIMS, `graphics.rs:2832-6036`).
- **Crate-Rohtexte:** `ATLAS_LOAD` meldet „key must be a string at line 1
  column 2“, `DB_OPEN` „unable to open database file“. JSON_LOAD hat einen
  deutschen Satz.

---

## E. Argumente, Meldungen und Optionswörter

### E1 · Typisierte `_OR`-Getter liefern eine Vorgabe falschen Typs — *bricht etwas*

- **Wo:** `builtins.rs:4831-4840` (JSON_GET_*_OR, neu in 2026.54),
  `:5365-5368` (ECS), `vm_spiel.rs:89-95` (SCENE), `builtins.rs:2182-2188`
  (MAP_GET_OR). Richtig ist `builtins.rs:5023-5029` (SAVE, „bis 2026.53 …
  lieferte den Text aus einem INT-Getter“).
- **Beleg (Lauf, frischer Bau):**

  ```text
  JSON_GET_INT_OR(j, "x", "text")      -> text   TYPEOF = STRING
  ECS_GET_OR_INT(w, en, "hp", "text")  -> text
  MAP_GET_OR(m, "x", "text")           -> text   (DIM m AS MAP OF INTEGER)
  SAVE_GET_INT_OR(s, "x", "text")      -> SAVE_GET_INT_OR: erwartet INTEGER (Arg 3), erhalten STRING
  ```

- **Vorschlag:** Jeder `…_GET_<TYP>_OR` liest die Vorgabe mit dem Leser
  seines Typs. `MAP_GET_OR` wandelt sie wie `MAP_PUT`.

### E2 · Text als Wahrheitswert: sechs Leser, und „aus“ heißt an — *bricht etwas*

- **Wo:**
  - `gui_bausteine.rs:461`: `!matches!(wert.trim(), "" | "0" | "false" | "FALSE")`.
  - `vm_helfer.rs:1077` (INPUT), `gui_bindung.rs:106` (GUI_BIND),
    `gui.rs:1641` (Hakenzelle), `umgebung.rs:89`, `systemaussehen.rs:142`.
- **Beleg (Lauf, frischer Bau):**

  ```text
  GUI_LABEL_SET(l, "selectable", "aus")   -> GUI_LABEL_GET = 1
  … "off" / "False" / "nein" / "no"       -> 1
  … "0" / "false" / FALSE                 -> 0
  GUI_LABEL_SET(l, "ellipsize", "off")    -> kuerzen ist aus, ende, mitte oder anfang (0..3) -- nicht 'off'
  ```

  Und bei den übrigen Lesern:
  - INPUT liest „on“ und „x“ als FALSE, „yes“ als TRUE;
  - im Formular (GUI_BIND) ist „x“ TRUE und „yes“ FALSE;
  - in `DHRT_*` ist „on“ an.

  Die Meldung zu `ellipsize` nennt nur deutsche Wörter, obwohl „middle“
  angenommen wird.
- **Vorschlag:** Ein Leser mit einer festen zweisprachigen Liste, die alle
  diese Stellen nutzen; Unbekanntes ist ein Fehler. Die Liste:
  - an: an, on, ja, yes, true, wahr, 1, x;
  - aus: aus, off, nein, no, false, falsch, 0, "".

### E3 · Optionswörter am gemeinsamen Leser vorbei — *verwirrt*

- **Wo:** `argument::optionswort` (`argument.rs:211`) hat 6 Aufrufer.
  Eigene Leser stehen u. a. in:
  - `audio.rs:1416, 1651-1680, 1729` (Busse, viermal);
  - `audio.rs:697-707` und `vm_grafik.rs:46-52` (Easing, zweimal);
  - `builtins.rs:6844` (TWEEN-Easing);
  - `gui.rs:5563-5600` (GLOW);
  - `chart.rs:2696-2738`;
  - `gui_ueber.rs:31, 120` (POPOVER);
  - `gui_stil.rs:1086`;
  - `vm_dienste.rs:583` (PDF_NEW);
  - `vm_grafik.rs:1565` (Kamera);
  - `builtins.rs:4340, 6740`;
  - `gui_dock.rs:38`;
  - TIME_PART.
- **Beleg (Lauf):**
  - **Zwei Easing-Wortschätze:** `TWEEN_NEW(0, 1, 100, "in")` meldet
    „unbekanntes easing 'in'“, `AUDIO_PLAY(s, 0, 1.0, 50, "in_quad")` meldet
    „unbekanntes Easing 'in_quad'“.
  - **Busse:** `AUDIO_BUS_SET_VOLUME("speech")` geht, `AUDIO_FILTER("speech")`
    und `AUDIO_BUS_PAN("speech")` melden „unbekannter Bus“. „musik“ ist
    unbekannt, „ music“ auch, weil Leerraum zählt.
  - **Leerraum:** `PDF_NEW("a4", " Quer ")` meldet „' Quer ' kenne ich
    nicht“, und die Meldung nennt nur hoch und quer.
  - **Sprache:** CHART_SET nennt nur deutsche Wörter, die Busse, fg/bg und
    le/be kennen nur englische.
  - **Richtungen:** GLOW `richtung` nimmt down/up, POPOVER bottom/top, keiner
    das Wort des anderen.
  - **Formen der Meldung:** „kenne ich nicht“, „unbekannter Modus“,
    „unbekanntes Format“, „-- erwartet sfx/music/master“, „(sfx, music,
    master)“, „year/jahr“.
- **Vorschlag:** Jede feste Wortliste wird eine `Woerter`-Tafel und geht
  durch `optionswort`; dazu eine Richtungstafel und eine Bustafel. Ein Test
  zählt Muster wie `to_lowercase().as_str()` außerhalb von `argument.rs`.

### E4 · Getter liefern Optionswörter als Zahl oder deutsch — *verwirrt*

- **Wo:** `gui_einstellungen.rs:450-462` und `vm_gui.rs:1150`
  (GUI_WINDOW_GLOW_GET, immer `Float`), `vm_gui.rs:1341-1346`
  (`GUI_<W>_GET` über `zahl_wert`), `gui_dock.rs:29, 899-908`
  (GUI_DOCK_WHERE$).
- **Beleg (Lauf, Code):**
  - Nach `GUI_WINDOW_GLOW_SET(w, "kind", "lamp")` liefert
    `GUI_WINDOW_GLOW_GET(w, "kind")` 1.0.
  - Nach „middle“ liefert `GUI_LABEL_GET(l, "ellipsize")` 2.
  - Schalter kommen als 0/1 statt BOOLEAN.
  - `GUI_DOCK_WHERE$` liefert „links“, „schwebend“ und „zu“. Regel 14 sagt
    dagegen: Getter liefern englisch.
- **Vorschlag:** Ein Getter liefert die Art, die der Setter nimmt:
  - ein Wort als englisches Wort;
  - einen Schalter als BOOLEAN;
  - ein Maß als INTEGER.

### E5 · Index außerhalb: 20 Stellen neben dem Helfer, das leere Feld meldet „[0..-1]“ — *verwirrt*

- **Wo:**
  - `argument.rs:197-200` (`index_ausserhalb`, leer → „… gibt es nicht
    (leer)“, 38 Aufrufer).
  - Von Hand mit `n - 1` rechnen:
    - `value.rs:566-593` (`flat_index`, also jeder Feldzugriff);
    - `builtins.rs:1240, 1266, 2419, 2433, 3024, 5085`;
    - `db.rs:59, 126`;
    - `graphics.rs:3725, 7323`;
    - `gui_baeume.rs:1303, 1320`, `gui_tabelle.rs:650`, `gui_widgets.rs:1080`.
  - Daneben eigene Sätze: `tiled.rs:663, 851` (runde Klammern), BUFFER_GET
    (die Länge statt des Bereichs), `ffi.rs:1764`, DIMSIZE ohne Bereich,
    XML_AT.
- **Beleg (Lauf, CI-artiger Bau):**

  ```text
  DIM a AS ARRAY OF INTEGER : PRINT a[5]  -> Index 5 ausserhalb [0..-1] in Dimension 1
  DIM c AS ARRAY OF INTEGER : c[0] = 1    -> Index 0 ausserhalb [0..-1] in Dimension 1 -- Felder zaehlen ab 0: DIM a[0] hat a[0] bis a[-1]
  ARRAY_REMOVE_AT(leer, 0)                -> ARRAY_REMOVE_AT: Index 0 ausserhalb [0..-1]
  s = "" : PRINT s[0]                     -> Index 0 gibt es nicht (leer)
  ARRAY_POP(leer)                         -> ARRAY_POP: Array ist leer
  ```

  - **Der Hinweis „Felder zaehlen ab 0“** soll nur greifen, wenn der Index
    genau eins zu weit ist (`value.rs:579-585`). Bei einem leeren Feld ist
    `idx == dims == 0`, und der Satz wird Unsinn. Er nennt außerdem `a`,
    obwohl das Feld `c` heißt.
  - **„in Dimension 1“** steht auch bei einem eindimensionalen Feld.
  - **Der Name des Feldes fehlt**; die Compilerwarnung nennt ihn.
  - **„Array ist leer“** neben „Feld“.
- **Vorschlag:** Jede Indexmeldung geht durch einen Helfer mit Untergrenze:
  „[lo..hi]“, leer „(leer)“, mit dem Namen des Feldes, wo er bekannt ist,
  die Dimension nur bei mehreren. Der Hinweis „zählen ab 0“ gilt nur für
  ein nicht leeres Feld.

### E6 · Typfehler in fünf Formen — *verwirrt*

- **Wo und Beleg (Code, Lauf):** Die Form `argument::erwartet` lautet
  „NAME: erwartet X (Arg n), erhalten Y“. Daneben gibt es:
  - **„NAME: param muss X sein“ ohne Wert**, an rund 55 Stellen, z. B.
    `vm_spiel.rs:73` und `vm_gui.rs:143, 1850, 2156`.
  - **„erwartet X“ ohne Stelle und ohne „erhalten“**, rund 36 Meldungen.
    Beispiele: „MIN: erwartet Zahl“ und die Werttyp-Helfer
    `builtins.rs:590, 1220, 1282, 6045, 6180–6212, 6712, 6817`
    („PHYS2D_BODY_Y: erwartet PHYS2D_WORLD“).
  - **Ohne Stelle mit „erhalten“**: `ABS`, `UBOUND`, ARRAY_MAP & Co.
  - **Die Stelle in Worten**: „als 3. Argument“, „2. Argument muss“,
    „Argument 1 erwartet ein XLSX-Handle“ (`handle.rs:186`).
  - **Großes „Erwartet“** aus `coerce` (`vm_helfer.rs:1105-1120`), etwa
    „ARRAY_PUSH: Erwartet INTEGER, erhalten STRING“.
  - **Handles:**
    - „erwartet ein XML_HANDLE (aus …)“ ohne „erhalten“;
    - `PDF_TEXT("x", …)` meldet „erwartet INTEGER“ statt PDF;
    - `GUI_MENU_FREE(999)` meldet „erwartet GUI_MENU/GUI_CONTEXT“ statt
      „ungueltiges GUI_MENU-Handle“ wie die 43 anderen Freigaben.
  - **Operatoren**: „Unaeres '-' erwartet Zahl“, `\` mit „/“ zwischen den
    Typen.
- **Vorschlag:** Jede Typprüfung eines Arguments geht über
  `argument::erwartet`, auch Felder, Werttypen und Handles. `coerce`
  schreibt klein. Ein Test zählt die freien Formen.

### E7 · Der Name in der Meldung ist nicht der gerufene — *verwirrt*

- **Beleg (Lauf):**
  - **Platzhalter statt Befehl:** `ECS_QUERY2(w, 5, "pos")` meldet „Q:
    erwartet STRING (Arg 2) …“, ebenso „C:“, „I:“, „F:“ und „R:“
    (`builtins.rs:5370-5378`).
  - **Doppel-Arme:** `SQRT("x")` meldet „SQR: …“, `SGN` meldet „SIGN“,
    `INPUT_RELEASED` meldet „INPUT“ (`builtins.rs:1613, 1857`,
    `vm_grafik.rs:1837`).
  - **`$` falsch:** `GUI_LISTBOX_DATA$(lb, 9)` meldet „GUI_LISTBOX_DATA:
    …“, und ein Aufruf ohne `$` meldet mit `$`.
  - **Familienname:** `CHART_SET_NUM` meldet „CHART_SET: deckkraft ist
    0..1“.
- **Vorschlag:**
  - Doppel-Arme gehören nach `namen::GLEICH`.
  - `builtin_name_einsetzen` greift auch, wenn nur das `$` anders ist.
  - Ein Test lehnt `a_*`-Aufrufe mit einem Namen unter vier Zeichen ab.

### E8 · Wertebereich: still geklemmt oder Fehler, in vielen Sätzen — *verwirrt*

- **Beleg (Lauf):**
  - **Nachkommastellen in fünf Regeln:**
    - `ROUND(1.5, -1)` meldet „decimals muss >= 0 sein“, hat keine
      Obergrenze und klemmt still auf 1100;
    - `ROUND_HALF_UP` hat einen eigenen Satz und eine Grenze von 15;
    - `NUMFMT$` geht über `argument::bereich`;
    - `ZAHL$` hat einen eigenen Satz ohne englische Vorlage;
    - `MONEY_ROUND` meldet ohne Wert.
  - **Negative Anzahl:** `LEFT$`, `MID$` und `PADL$` klemmen still,
    `REPEAT$` und `SPACE$` melden einen Fehler. Der Kommentar bei PADL$
    (`builtins.rs:2119-2124`) sagt noch, sie klemmten. Für „negativ“ gibt
    es zehn Wortlaute.
  - **chart:** `CHART_SET_NUM(c, k, 999)` geht still bei innenradius,
    nachkomma, linien_dicke, titel_groesse und hover_tempo; nur deckkraft
    meldet einen Fehler (`chart.rs:2744-2776`).
- **Vorschlag:** Ein Leser für Stellen (`bereich(…, 0, 15, "digits")`).
  Längen und Anzahlen unter 0 werden bei allen Textbefehlen gleich
  behandelt (klemmen wie klassisches BASIC, dann auch REPEAT$/SPACE$).
  Zahlen im Diagramm gehen über `argument::bereich`.

### E9 · Fehlt / falscher Typ in Speichern, leere Sammlungen — *innen*

- **Beleg (Lauf):**
  - **„Fehlt“ in fünf Sätzen:**
    - „JSON_GET_STRING: Pfad 'b' nicht aufloesbar“;
    - „MAP_GET: Schluessel 'x' nicht in Map“;
    - „SAVE_GET_INT: Schluessel 'x' nicht im Save“;
    - „SCENE_GET_INT: Key 'x' nicht in Scene“;
    - `m["x"]` mit einem dritten Satz, obwohl der Kommentar
      (`vm_helfer.rs:332`) „samt derselben Meldung“ sagt.
  - **„Falscher Typ“** ohne Schlüssel und mit Typnamen mal `Integer`, mal
    `INTEGER`.
  - **„Leer“ in acht Sätzen:** „Array ist leer“, „Stack ist bereits leer“
    (SCENE_POP), dagegen GFX_POP mit dem Paarhinweis.
- **Vorschlag:** Für alle Speicher zwei Sätze:
  - „NAME: 'k' gibt es nicht -- vorher mit X_HAS fragen“;
  - „NAME: 'k' ist TYP, nicht SOLL“.

### E10 · Kleine Meldungsreste — *innen*

- **Ohne englische Vorlage:** ZAHL$, „Slice: negativer Index“,
  „String-Index braucht genau einen Wert“. `vm_helfer.rs:321, 329`
  schneiden mit `replacen` den Kopf ab, sodass die Vorlage nicht greift.
  REGEX hängt einen englischen Grund an eine deutsche Meldung.
- **BUFFER_INDEXOF** nimmt die Nadel nur als BUFFER; die Meldung „erwartet
  BUFFER“ ohne Stelle liest sich, als sei der erste Parameter falsch.
- **Aufrufformen von Hand:** ARRAY_MAP & Co. mit deutschen Parameternamen
  (`vm.rs:2865-2872`); die Vergleichsform von SORT fehlt im Index. Dazu
  kommen rund 40 Arity-Meldungen neben `falsche_argumente`. Die Zahlen
  stimmen heute.
- **Tote Einträge:** `handle::ROH` nennt vier Befehle, die es nicht gibt
  (`handle.rs:66-67`).

---

## F. Einheiten, Koordinaten, gui und Zeilenenden

### F1 · `IMAGE_ROTATE(b, 90)` ist nicht `IMAGE_ROTATE_CW` — *bricht etwas*

- **Wo:** `graphics.rs:6111-6115` (`img.rotate(degrees)`) gegen
  `:6128-6137` (`rotate_cw/ccw`).
- **Beleg (Lauf):** Quelle 5×3 `RGGGB`:
  - `IMAGE_ROTATE 90` lässt die erste Spalte leer,
    `IMAGE_ROTATE_CW` liefert RRR/GGG/…/BBB;
  - `-90` lässt die erste Zeile leer, Rot fehlt ganz;
  - `180` lässt die erste Zeile und die erste Spalte leer.

  Die Doku warnt (`docs/module-imgfx.md:325`); dieselbe Drehung hat aber
  zwei Ergebnisse. Runde 2 (B5) hat nur den Drehsinn geprüft.
- **Vorschlag:** Vielfache von 90° gehen auf die exakte Vierteldrehung.

### F2 · RECTROUND zeichnet einen Punkt außerhalb der Ecken — *verwirrt*

- **Wo:** `graphics.rs:10313-10333` (`Rectangle::new(x - 1, y - 1, w + 2, h + 2)`).
- **Beleg (Lauf):**
  - `RECT(10…29)` hat seine Linie bei 10 und 29.
  - `RECTROUND(40…59, 4)` hat sie bei 39 und 60, auch mit Radius 0.
  - BOXROUND füllt genau 40…59. Rahmen und Füllung desselben Rechtecks
    decken sich also nicht.
- **Vorschlag:** Ein Umriss liegt auf den genannten Ecken wie bei RECT.

### F3 · `GESTURE_DRAG_ANGLE`/`_PINCH_ANGLE` zählen gegen den Uhrzeigersinn — *verwirrt*

- **Wo:** `graphics.rs:7954, 7957` (raylib-Wert ungewandelt, `rgestures.h`
  rechnet `360 - …`).
- **Beleg (Code):** Regel 10 sagt Uhrzeigersinn auf dem Schirm (Lauf:
  `PIE(…, 0, 90)` füllt unten rechts). Ein Zug nach unten liefert hier etwa
  270. Die Doku nennt keine Einheit.
- **Vorschlag:** Den Wert zurückrechnen; Einheit und Drehsinn in die Doku.

### F4 · Wochentag: `TIME_WEEKDAY` 1..7, `GUI_DATEPICKER` „week_start“ 0..6 — *verwirrt*

- **Wo:** `zeit.rs:99-104` (1 = Montag), `kalender.rs:34-38`,
  `gui.rs:4729` (0 = Montag).
- **Beleg (Lauf):** Sonntag ergibt `TIME_WEEKDAY` = 7.
  `GUI_DATEPICKER_SET(dp, "week_start", TIME_WEEKDAY(s))` meldet „liegt
  ausserhalb 0..6“, und ein Montag gäbe 1, also Dienstag.
- **Vorschlag:** Eine Zählung (ISO 1..7); `week_start` nimmt sie, 0 bleibt
  als Zweitform für Montag. Runde 2 hatte das unter G4 („zwei
  Wochentag-Zählungen“), umgesetzt wurde dort nur der Datumsleser.

### F5 · `GUI_TEXTAREA_LINE_COLORS`: Deckkraft 0 heißt hier „ein Viertel“ — *verwirrt*

- **Wo:** `gui.rs:690-694` (oberstes Byte 0 → 0x40).
- **Beleg (Code):** Überall sonst ist Deckkraft 0 DECKEND (CLAUDE.md; Lauf
  mit `ALPHA(&HFF0000)` = 255). Dieselbe Farbe ist im Farbband 25 %, in
  GUI_TEXTAREA_MARKS deckend. Zeilen unter 1 fallen still weg.
- **Vorschlag:** Die Farbe gilt wie überall; die Vorgabe „ein Viertel“ wird
  ein eigener optionaler Parameter `opacity = 0.25`.

### F6 · Suchen und „keiner“ im Textbereich — *verwirrt*

- **Beleg (Lauf, Code):**
  - **Drei Antwortformen:**
    - `INSTR` liefert eine Stelle;
    - `GUI_TEXTAREA_FIND` liefert (Zeile, Spalte) ab 1, keiner = (-1, -1);
    - `GUI_RICHTEXT_FIND` liefert eine y-Lage in Punkten, und 0 heißt
      zugleich „vorgemerkt“ und „Treffer ganz oben“.
  - **„Keiner“:** im selben Textbereich mal 0 (POS_AT, GUTTER_CLICKED),
    mal -1 (FIND).
  - **Leere Behälter:** `GUI_GET_ACTIVE_TAB`, `GUI_TABCONTROL_PAGE` und
    `GUI_WIZARD_STEP` liefern ohne Einträge 0 statt -1 (Regel 12).
  - **Kein Rechteck:** die Infoleiste liefert (-1, -1, 0, 0), Dock und
    Listen (0, 0, 0, 0).
  - **GOTO_HEADING:** `GUI_RICHTEXT_GOTO_HEADING(…, 99)` bleibt still.
- **Vorschlag:**
  - „Keiner“ ist im Textbereich einheitlich (-1), „vorgemerkt“ bekommt eine
    eigene Abfrage, und leere Behälter liefern -1.
  - Kein Rechteck ist überall (-1, -1, 0, 0).
  - GOTO_HEADING geht über `index_ausserhalb`.

### F7 · Schalter nur als BOOLEAN — *innen*

- **Wo:** `builtins.rs:5838, 5851` (`CHAR_SET_VARIABLE_JUMP`,
  `CHAR_SET_INPUT` mit `a_boolean`), gegen `a_schalter` bei
  `SPRITE_SET_FLIP`, `PHYS2D_LOCK_ROTATION`, `XLSX_BOLD` und anderen.
- **Beleg (Lauf):** `CHAR_SET_VARIABLE_JUMP(c, 1)` meldet „erwartet
  BOOLEAN“, `SPRITE_SET_FLIP(sp, 1, 0)` geht.
- **Vorschlag:** Eine Einstellung an/aus nimmt überall `a_schalter`.

### F8 · MIDI-Datei: Zeitparameter heißen `start`/`duration`/`time`, meinen Viertel — *innen*

- **Beleg (Code):**
  - `MIDI_FILE_ADD_NOTE(…, start, duration)` und `MIDI_FILE_SET_TEMPO(…, time)`
    zählen in Vierteln, `MIDI_FILE_DURATION` in Sekunden.
  - Der Kanal gilt im selben Befehl mal 0..15, mal 1..16
    (`vm_geraete.rs:335-344`).
  - Regel 4 sagt: eine Dauer heißt _DURATION und zählt Sekunden.
- **Vorschlag:** Viertel heißen `…_beats`, die alten Namen werden
  Zweitnamen.

### F9 · Fünf Zeilenende-Regeln für dasselbe `\r` — *verwirrt*

- **Wo:**
  - READLINE und INPUT schneiden alle `\r`/`\n` am Ende ab
    (`builtins.rs:3630`, `vm.rs:1492`, `vm_helfer.rs:1063`).
  - READLINES schneidet EIN `\r` ab (`builtins.rs:3870`).
  - CSV nimmt ein einzelnes `\r` als Zeilenende (`csv.rs:105`).
  - `SPLIT$(…, CHR$(10))` schneidet nichts ab.
  - `SERIAL_READLINE` liefert die Zeile MIT `\r\n` (`serial.rs:98-121`,
    Code).
- **Beleg (Lauf)** auf `eins\r\ndrei\r\r\nvier\rfuenf\r\n\r\n`:

  ```text
  READLINE:  [eins] [drei]   [vier\rfuenf]   []
  READLINES: [eins] [drei\r] [vier\rfuenf]   []
  SPLIT$:    [eins\r] [drei\r\r] [vier\rfuenf\r] [\r] []
  ```

- **Folge:** 42 Stellen im Repo lesen mit `SPLIT$(…, CHR$(10))`, die meisten
  mit einem nachgeschobenen `REPLACE$(…, CHR$(13), "")`. Die Regel lebt also
  in jedem Aufrufer.
- **Vorschlag:** Eine Zeile endet an `\n` und verliert genau ein `\r`
  davor, in allen Zeilenlesern gleich. Dazu ein Befehl, der Text in Zeilen
  zerlegt (etwa TEXT_LINES), mit derselben Regel.

---

## G. Werkzeuge, Namen und Doku

### G1 · Die Kommandozeile: Sprache, Präfix, Rückgabecode, Schalter — *verwirrt*

- **Wo:** `main.rs`: 56 `eprintln!`, davon 22 über `meldung::`.
  `aufnahme.rs` hat 11, `paket.rs` 3, `doku.rs` 10 und `pruef.rs` 2, keine
  davon über `meldung::`. Dazu `doku.rs:33` (`repo_wurzel`).
- **Beleg (Lauf, `DHRT_LANG=en`):**
  - **Sprache:** Deutsch bleiben „run --bilder: erwartet eine Zahl“,
    „dhrt test: '--schnel' gibt es nicht“, „dhrt paket: -C braucht einen
    Ordner“ und „Aufruf: dhrt aufnehmen …“. Englisch kommt „dhrt run: the
    command is missing what it needs“.
  - **Falscher Name:** `dhrt pruef xyz` außerhalb des Repos meldet „dhrt
    doku: kein Drachenhauch-Repo …“.
  - **Präfix:** „dhrt test:“, „dhrt paket:“ und „dhrt fmt:“, daneben „run
    --bilder:“, „aufnehmen:“ und „profile:“, daneben „Kann 'x' nicht lesen“
    ohne Präfix.
  - **Rückgabecode:**
    - Datei fehlt: `run`, `profile`, `debug`, `--check`, `bild`, `call` und
      `--export` liefern 1, `test` und `fmt` liefern 2.
    - Falscher Aufruf: `run` und `aufnehmen` liefern 2, `paket -C` und
      `profile` ohne Datei liefern 1.
    - `dhrt bild x y abc` nimmt still 90 Bilder, `run --bilder abc` ist ein
      Fehler.
  - **Schalter:** deutsch (`--bilder`, `--voll`, `--mit-daten`,
    `--schnell`, `--zeitgrenze`, `--fall`, `--pruefen`, `--einruecken`)
    neben englisch (`--stoppable`, `--args-stdin`, `--filter`).
  - **Unterbefehle:** englisch (`run`, `test`, `debug`, `lsp`) neben
    deutsch (`aufnehmen`, `bild`, `pruef`, `doku`, `paket`), und `--check`
    und `--export` sind Schalter. Die Umgebungsvariablen sind seit Runde 1
    englisch (`DHRT_…`).
- **Vorschlag:**
  - Jede Werkzeugzeile geht durch `meldung::t`, mit dem Präfix „dhrt
    <unterbefehl>:“.
  - Rückgabe 2 heißt falscher Aufruf, 1 heißt Fehler bei der Arbeit.
  - Die Schalter bekommen englische Zweitnamen (die deutschen bleiben),
    `--help` zeigt die englischen.
  - `repo_wurzel` nimmt den Namen des Werkzeugs.

### G2 · Sprachserver und CRLF — *verwirrt*

- **Wo:** `lsp.rs:157, 475` (`split('\n')`, die Zeile behält ihr `\r`),
  `lsp.rs:244` (`fehler_bereich`), `lsp.rs:180`.
- **Beleg (Lauf, kleiner LSP-Client):** Bei `DIM a AS INTEGER\nPRINT 1 +`
  markiert LF das `+` (Zeichen 8 bis 9), CRLF das unsichtbare `\r` (9 bis
  10). Die Schnellkorrektur „DIM … anlegen“ fügt `\n` in ein CRLF-Dokument
  ein. In VS Code unter Windows ist CRLF die Vorgabe für neue Dateien.
- **Vorschlag:** Der Sprachserver zerlegt Text mit EINER Funktion, die `\r`
  am Zeilenende abschneidet, und eingefügter Text nimmt das Zeilenende des
  Dokuments.

### G3 · Umgebungsvariablen, die die Laufzeit selbst setzt, heißen deutsch — *innen*

- **Wo:** `fenster.rs:37` (`DHRT_ELTERN_PORT`), `appstart.rs:82`
  (`DH_IDE_WURZEL`), `ffi.rs:485` (`DH_PYTHON_DLL`). Alle anderen stehen
  englisch in der Tafel in `umgebung.rs`.
- **Beleg (Code):** CLAUDE.md sagt, Umgebungsvariablen heißen `DHRT_…`,
  englisch. Diese drei stehen nicht in der Tafel, zwei tragen die alte
  Vorsilbe `DH_`.
- **Vorschlag:** Englische Namen in die Tafel, die alten liest sie weiter.

### G4 · 258 Tabellenzeilen im Handbuch nennen nur den alten Namen — *verwirrt*

- **Wo:** `docs/*.md` ohne `builtins-namen`, `aenderungen`, `stabilitaet`
  und `umstieg`:
  - `builtins-grafik.md` 68, `builtins-core.md` 65, `module-gui.md` 36;
  - `module-audio.md` 14;
  - `module-zeit.md` 14 (alle `ZEIT_*`), `module-geld.md` 8 (`GELD_*`);
  - `module-pdf.md` 4 (`PDF_CLOSE` …);
  - dazu 25 weitere Seiten.
- **Beleg (Code, Abgleich über `namen.rs`):** In diesen Dateien kommt der
  neue Name nirgends vor (`ISNUM(x)` statt IS_NUM). `builtins-namen.md` sagt
  „Neue Programme nehmen die neuen“. Die Hover-Prosa (`dhrt doku prosa`)
  kommt aus genau diesen Zeilen.
- **Vorschlag:** Tabellenzeilen nennen den neuen Namen, der alte steht
  dahinter („bisher …“). `dhrt pruef` meldet eine Zeile, die nur den alten
  Namen nennt.

### G5 · Parameternamen innerhalb einer Familie verschieden — *verwirrt*

- **Beleg (Lauf):**
  - **GENTEX:** `GENTEX_COLOR/CHECKED/GRADIENT/PERLIN` heißen `width,
    height`, `GENTEX_NOISE/CELLULAR/GRADIENT_BOX/RADIAL` heißen `w, h`.
    `GENTEX_COLOR(w: 8, h: 8, color: 255)` ist ein Compile-Fehler „kein
    Parameter 'w'“.
  - **Weitere Handle-Namen** (Code), je Familie:
    - `handle`/`model` in den MODEL_*-Befehlen;
    - `target`/`rt` in den RENDERTARGET_*-Befehlen;
    - `pdf` gegen 29-mal `p`;
    - `file` gegen `f` bei FILE_*;
    - `fn` gegen `handler` bei GUI_ON_*;
    - `x` als XLSX-Handle, das mit der Koordinate kollidiert.
- **Vorschlag:** Je Familie ein Name je Rolle. Wo der Index zugesagt ist,
  hilft eine Zweitnamengruppe (`w`/`width` nur bei Befehlen mit Breite).

### G6 · Namen, Rückgabetypen, Doku-Reste — *innen*

- **Lesen ohne GET:** rund 30 Leser zu einem `…_SET_X` heißen ohne GET.
  Fünf Paare haben `_GET` hinten und einen Setter ohne SET
  (`GUI_IMAGE_MODE`/`GUI_IMAGE_MODE_GET` u. a.). `_HIT` steht auch für
  „trifft“ (`MOUSE_GROUND_HIT`).
- **Rückgabetypen im Index:**
  - `REVERSE(arr) AS STRING` liefert NIL;
  - `ROUND(x) AS FLOAT` liefert bei einem Argument INTEGER;
  - „INTEGER/FLOAT“ ist keine Typform;
  - 16 Erzeuger von Werttypen haben kein `AS`.
- **Doku-Reste:** „(nur native Runtime)“ steht fünfmal in
  `docs/builtins-core.md`.

---

## H. Der CI-Lauf im Einzelnen

Damit die Befunde in A richtig eingeordnet sind, hier der CI-Lauf:
`dhrt test tests/pruef` am CI-artigen Bau mit `DHRT_NO_GRAPHICS=1`, unter
Windows.

- **537 Dateien, 6517 Fälle:** 3757 ok, 79 fehl in 14 Dateien, 2681
  übersprungen.
- **Davon sind 74 Fehlschläge Fenster-Fälle** (`fenstersender.ps1`, native
  Fenster, Barrierefreiheit, Tray), die unter Windows ohne Grafik „kein
  Fenster“ ausgeben, statt zu überspringen. Diese Kombination fährt die CI
  nicht (der Windows-Job hat Grafik, posix hat keine Fensternachrichten).
  Sie zeigt aber, dass das Überspringen an den selbst gebauten Weichen der
  Fälle hängt (A4).
- **Übrig bleiben:**
  - `buch_pruefungen` (A3);
  - `builtin_familien` (bekannt: gilt nur am Release-Bau);
  - `process_front` und `werkzeug_paket` Z. 218 (A4).

---

## I. Abgleich mit den ersten beiden Berichten

Zuerst, was die Umsetzung von Runde 2 **selbst neu gebaut** hat: neue Namen
oder Befehle, deren Umgebung nicht nachgezogen wurde.

| Neu in 2026.54 | Befund hier |
|---|---|
| `JSON_GET_*_OR` (Runde 2, C5 „JSON hat keine“) ohne Prüfung der Vorgabe, die SAVE im selben PR bekam | E1 |
| Neue Freigeber `PDF_FREE`, `XLSX_FREE`, `DB_RESULT_FREE`, `HTTPD_CLOSE`, `WS_SERVER_CLOSE` (Runde 2, E4): die Grabsteine nennen die alten | D11 |
| Neue Namen allgemein (Runde 2, E3/E4/E7): 258 Tabellenzeilen im Handbuch, `--fehlende` und Meldungen wie „ZEIT_PLUS“ blieben bei den alten | G4, B4, D11 |
| `argument::index_ausserhalb` mit Leer-Form (Runde 2, D7): 20 Stellen nicht umgestellt, der Feldzugriff auch nicht | E5 |
| `argument::optionswort` (Runde 2, E2): 6 Aufrufer | E3 |
| Englische Hilfe (Runde 2, D7): die Fehlerzeilen der Werkzeuge blieben deutsch | G1 |
| „UEBERSPRINGEN“ am Feature-Satz (`pruefsammlung.rs`, „Seit 2026.54 …“) für jedes Feature, vor der Bewertung | A1 |

Dann Punkte, die in einem alten Bericht als umgesetzt stehen und nicht ganz
stimmen:

| Bericht | steht als | stimmt nicht, weil | hier |
|---|---|---|---|
| R1 A9: „`parse_number` kennt `&H`/`&B` wie VAL“, „ein Helfer für f64 → i64, der Überlauf meldet“ | umgesetzt | VAL bricht Hex still nach 15 Ziffern ab, INPUT liest anders, INT eines INTEGER geht über f64 | C2, C3 |
| R1 A12: „nichts“ als -1, 0 oder NIL -- Regel festhalten | umgesetzt (Doku) | `NET_TCP_ACCEPT` NIL, `WS_ACCEPT` -1; leere Reiter/Seiten/Schritte 0 | D10, F6 |
| R1 E5: Kommandozeile halb übersetzt | umgesetzt (`quelle_lesen`) | gilt für `main.rs`; aufnehmen, paket, doku, pruef und die Schalterzeilen blieben deutsch | G1 |
| R2 A5: Zustand eines geschlossenen Handles = FALSE | umgesetzt für NET/MQTT/WS/SERIAL/FIRMATA/BT | PROCESS_RUNNING, WINDOW_ALIVE, DB_PING, VIDEO_PLAYING melden einen Fehler | D9 |
| R2 A3: nie vergeben freigeben = Fehler | umgesetzt | TIMER_ACTIVE, HTTP_URL$, PHYS2D_REMOVE_JOINT still | D9 |
| R2 C4: Typfehler in fünf Wortlauten | umgesetzt (Aliasse über `argument::a_*`) | die Helfer schon, die Literale nicht: weiter fünf Formen, „Erwartet“ groß aus `coerce` | E6 |
| R2 C5: Wertebereich still oder Fehler | teilweise | Nachkommastellen in fünf Regeln, CHART_SET_NUM klemmt | E8 |
| R2 E2: Optionswörter zweisprachig, ein Leser | umgesetzt (Getter englisch) | eigene Leser, einsprachige Listen, GUI_DOCK_WHERE$ deutsch, Getter als Zahl | E3, E4 |
| R2 F8: Index außerhalb in einer Form | umgesetzt (gui-Listen) | Feldzugriff, Datenbank, tiled, ASTAR, Physik mit „[0..-1]“ | E5 |
| R2 G1: eine „gibt es nicht“-Meldung | umgesetzt | ffi, Pakete, Dialoge mit eigenem Satz; die ffi-Vorlage erkennt `dhrt test` nicht | B5 |
| R2 G4: zwei Kalender | umgesetzt (Datumsleser) | zwei Wochentagszählungen bleiben | F4 |
| R2 B5: `IMAGE_ROTATE(b, 90)` dreht richtig herum | geprüft | die Richtung stimmt, aber ein Streifen fehlt | F1 |

**Übersehen in beiden Runden** (ohne Vorgänger): A1 bis A12 (die
Prüfwerkzeuge), B1 bis B3, C1, C4 bis C8, D1 bis D8, E2, E7, F2, F3, F5,
F9, G2, G3, G5.

**Bewusst so und kein Befund:** Dass `GUI_TOOLBAR_ITEM_X` und
`GUI_STATUSBAR_FIELD_X` ab dem Fenster zählen, `*_ITEM_RECT` ab dem Schirm,
ist die Entscheidung aus Runde 2 (F2/F3). Lagen im Fenster zählen ab dem
Fenster, Lagen zum Platzieren ab dem Schirm.

**In dieser Runde als erledigt bestätigt** (nur, was ein Durchgang wirklich
nachgesehen hat):

- **Laden und Freigeben:**
  - Laden scheitert laut, mit einem Wortlaut für 14 Lader.
  - Kein Vorrat vergibt neu, doppeltes Freigeben ist still.
- **Argumente:**
  - Die Argumentzahl stimmt mit dem Index überein, in allen Match-Armen.
  - „Datei fehlt“ hat einen Wortlaut für 12 Lesebefehle.
  - Die gui-Listen melden einen Index außerhalb gleich (22 Befehle).
  - In Meldungen steht durchgehend ae/oe/ue.
- **Einheiten und Lagen:**
  - ms-Zeitspannen und Fristen lesen gleich.
  - Rechtecke und Ellipsen decken dieselben Pixel, Kollisionen zählen
    halboffen.
  - Leere Auswahl ist -1 (bei Liste, Dropdown, Tabelle, Baum, Leisten,
    Radio).
  - xlsx, db-Spalten und regex zählen ab 0.
  - Es gibt eine Wellenformtafel.
- **Maschinencode:** Er wich bei keinem Befund von der VM ab.
- **Rückgabetypen:** `typen::builtin_typ` stimmt in einer Stichprobe aller
  Einträge.
- **Bauvarianten:**
  - Kein fehlender Befehl führt zu einem Panic.
  - Die „gibt es in dieser Laufzeit nicht“-Meldung ist für zehn Familien
    gleich.
  - `preprocess::MODULES` deckt sich mit den Modulen im Index.
- **CRLF:** Lexer, Präprozessor, `.dhtest`-Leser, Meldungskatalog,
  `dhrt pruef`, `dhrt doku … --pruefen`, `dhrt fmt`, `--check`, INI und CSV
  vertragen es (Lauf im Nachbau).

---

## J. Kann danach erst einmal Schluss sein?

**Ja, mit zwei Bedingungen.**

1. **Die 14 Befunde *bricht etwas* (Rang 1 bis 14) werden behoben.**
   - Jeder davon ist ein kurzer, örtlicher Eingriff, nur D2 (Lade-Cache)
     und A1 (Überspringen) sind etwas mehr.
   - A1, A2 und A3 gehören zuerst dazu: Solange die CI auf posix still
     überspringt, Windows nur ohne Fenster CRLF sieht und die Gegenprobe
     das Buch gegen den falschen Bau prüft, sieht man Fehler einer
     künftigen Änderung nicht.
2. **Jeder gemeinsame Helfer bekommt eine Prüfung, die seine Umgehungen
   zählt.** Das ist die Lehre aus drei Runden. Runde 1 schrieb Regeln,
   Runde 2 baute Helfer, Runde 3 findet die Stellen, die am Helfer vorbei
   gehen. Diese Prüfungen fehlen; ohne sie findet jede künftige Runde
   dasselbe Muster wieder:
   - `optionswort` (E3);
   - `index_ausserhalb` (E5);
   - `erwartet` (E6);
   - „kein alter Name in Meldungen“ (D11, G4);
   - „Byte-Vergleichsdateien haben `eol=lf`“ (A2);
   - `handle::zustand` für Zustandsfragen (D9).

   Eine solche Prüfung ist klein (grep in einem `#[test]` oder ein Fall in
   `laufzeit/struktur_einheitlich`) und hält die Regel fest, statt sie
   jedes Mal neu zu suchen.

Was dann bleibt (*verwirrt* und *innen* aus B, E7 bis E10, F2 bis F8, G3,
G5, G6), kann in die gewöhnliche Arbeit wandern. Es ist Ungleichheit, aber
keine, die still falsch rechnet oder die CI blind macht. Eine vierte Runde
gleicher Breite lohnt sich erst, wenn größere Neubauten (Paketverzeichnis,
nachladbare Module) neue Familien bringen. Dann ist es aber eine Runde über
das Neue, nicht über das Alte.

Ein Rest, der nicht an der Runtime liegt: Wie gut die Prüfung ist, hängt an
den Läufern der CI (mal mit, mal ohne OpenGL). Ein fester Lauf mit Fenster
auf einem CRLF-Checkout vor jeder Fassung (A8) ist billiger als eine
weitere Runde.

---

## K. Grenzen dieser Prüfung

- **macOS und Linux liefen nicht.** Der posix-Job wurde unter Windows mit
  seiner Featureliste nachgebaut. Pfade, Prozesse und Signale verhalten sich
  dort anders.
- **Hardware lief nicht:** seriell, Firmata, USB, BT, MIDI-Port. Die
  Bauvarianten sind daran nur über die Meldungen geprüft. `SERIAL_READLINE`
  (F9) ist nur am Code belegt.
- **Nicht im CRLF-Nachbau:** ide, studio, gui, fenster und geraete (zu lang
  für diese Runde). Ein Fehler wie A2 kann dort weitere Male stecken.
- **WS_CLOSE (D4)** ist nur am Code belegt, der Lauf scheiterte am
  Einzelfaden.
- **Die schlanken Laufzeiten** (`dhrt-mini`, `-konsole`, `-spiel`) wurden
  nicht gebaut. B1 gilt für sie, weil sie ohne Grafik bzw. mit denselben
  `try_graphics`-Hüllen gebaut sind (Code).
- **Die Läufe der Durchgänge 1, 3, 5 und 6** liefen zum Teil mit dem
  installierten `dhrt 2026.54` statt mit dem frischen Bau. Die schwersten
  Befunde habe ich am frischen Bau nachgestellt.

---

## L. Stand der Umsetzung (2026-11-29)

Umgesetzt auf dem Zweig dieser Runde, je Punkt ein Commit. Jeder neue Fall
hat eine Gegenprobe (die eine Stelle verfälscht, mit `--gegenprobe` gebaut,
der Fall fällt); Fälle für Bauten ohne Grafik auch gegen den CI-artigen Bau.

### Umgesetzt

| Punkte | Was jetzt gilt |
|---|---|
| A1, A4 | `dhrt test` überspringt ohne Grafik nur am Ergebnis, eine Regel (`nicht_pruefbar`) für Fenster, Ton und Features |
| A2 | jede byteweise verglichene Datei steht unter `eol=lf`; `werkzeugkette/zeilenenden` prüft es |
| A3 | die Buch-Werkzeuge prüfen die laufende Laufzeit (`EXEPATH$()`) |
| A6 | `build_runtime.py` lehnt unbekannte Schalter ab; eine Featureliste ohne Grafik |
| A7 | der Unterschied in `dhrt test` zeigt Steuerzeichen sichtbar |
| A8, A9, A11 | CRLF-Nachbau (`_hilfen/crlf_kopie.dh`), Warteschleifen schlafen, keine Wanduhr-Grenzen als Erwartung |
| A10 | `PROCESS_RUNNING` ist FALSE erst, wenn die Ausgabe abgelegt ist (höchstens 500 ms nach dem Ende) |
| A12 | `GET_TIME` geht unter `DHRT_FRAMES` mit den Bildern wie `DELTA`; Fristen und Messungen in IDE-Plugins, Nachtflug und Lichterglanz nehmen `TIMER` |
| B1 | ohne Grafik antworten `DELTA`, `INKEY$`, `JOYSTICK_COUNT`, `MOUSEWHEEL`, `OPENURL` und die private Zwischenablage wie im vollen Bau ohne Fenster |
| B2 | `--version` nennt „tray“ nur, wenn `TRAY_*` da sind |
| B3 | `IMPORT "sprite"`/`particles`/`chart`/`m3d` ohne Grafik warnt |
| B4 | `dhrt --fehlende` kennt die neuen Namen |
| B5 | `--version` englisch, mit den Namen der Cargo-Features |
| B6 | Doku: Modul × Laufzeit (`docs/werkzeuge.md`), `MODULE_AVAILABLE` |
| C1–C3, C5, C7, C8 | INTEGER vergleichen und runden exakt; ein Leser für `&H`/`&O`/`&B`; der Rückgabetyp folgt den Argumenten; `MIN MOD -1`, FOR bis an den Rand; Slicing klemmt auch unter 0 |
| D1–D7, D9, D11 | ein Besitzer je Bild; Lichter, WS, Video/Webcam, gui-Handles, SOUND-Setzer; Zustandsfragen über `handle::zustand`; Grabsteine nennen den neuen Freigeber |
| E1–E6 | Vorgaben mit dem Leser ihres Typs; ein zweisprachiger Schalterleser; Optionswörter, Indexmeldungen und Typfehler über die Helfer, mit Sperrklinken |
| E7 | die Meldung nennt den gerufenen Befehl (SQRT, SGN, ECS_*, INPUT_*, CHART_SET_NUM); Sperrklinke: jeder Name in einem Argumentleser ist ein Befehl |
| E8 (Stellen) | Nachkommastellen über `argument::stellen`, ein Satz mit dem Parameternamen des Index |
| E9 | „fehlt“ und „falscher Typ“ in MAP, SAVE, SCENE und JSON in je einem Satz, der sagt, womit man vorher fragt; SCENE_POP wie GFX_POP |
| E10 | BUFFER_INDEXOF nennt die Stelle; ARRAY_MAP & Co. nehmen Zahl und Aufrufform aus dem Index |
| F1 | `IMAGE_ROTATE` um Vielfache von 90° dreht exakt |
| F3 | Gestenwinkel im Uhrzeigersinn wie PIE (Regel 10), die Doku nennt die Einheit |
| F7 | `CHAR_SET_INPUT`/`CHAR_SET_VARIABLE_JUMP` nehmen 0/1 |
| G1 | Werkzeugzeilen über den Katalog, vorn „dhrt <unterbefehl>:“; englische Zweitnamen der Schalter (`--frames`, `--quick`, `--timeout`, `--case`, `--check`, `--indent`, `--full`, `--with-data`, `--spelling`), die englische Hilfe nennt sie; `dhrt bild x y abc` ist ein Fehler; `repo_wurzel` nennt das fragende Werkzeug |
| G2 | der Sprachserver zerlegt Text mit einer Funktion ohne `\r`; eingefügter Text nimmt das Zeilenende des Dokuments |
| G3 | `DHRT_PARENT_PORT` (die Tafel liest `DHRT_ELTERN_PORT` weiter) |
| G4 | 261 Tabellenzeilen nennen vorn den neuen Namen, „— bisher `ALT`“ dahinter; `dhrt doku prosa` gibt dem alten Namen den Text des neuen (ein Test hält fest, dass kein alter Name seinen Hover verliert); `dhrt pruef` meldet eine Zeile mit nur dem alten Namen |
| G5 | GENTEX nimmt `w`/`width` und `h`/`height` in jedem Befehl (Zweitnamen) |
| G6 | Index: ROUND, ARRAY_SUM und TRYVAL ohne falsches `AS`, VEC2/3/4_NEW, QUAT_NEW und MAT4_IDENTITY mit `AS`; „(nur native Runtime)“ aus dem Handbuch |

### Entschieden und umgesetzt (2026-11-29, zweiter Teil)

Sieben Punkte der Restliste hat der Nutzer entschieden; sie sind
nachgezogen, je Punkt ein Commit mit Gegenprobe.

| Punkt | Entscheidung und was jetzt gilt |
|---|---|
| C4 | `HEX$`/`BIN$`/`OCT$` zeigen eine negative Zahl als 64-Bit-Muster wie das Literal (`HEX$(-1)` = `FFFFFFFFFFFFFFFF`); `VAL("&H" + HEX$(n))` = `n`, auch für den kleinsten INTEGER |
| C6 | Eine Regel je Rolle (`docs/stolpersteine.md`, D5): Index und Feldgröße nur INTEGER, auch in `ARRAY_REMOVE_AT`, `ARRAY_INSERT`, `REDIM`, `DIMSIZE` (`argument::index`); Stellen und Anzahlen eine glatte Kommazahl (`PARTICLE_EMIT` rundet nicht mehr); Pixel überall über `argument::koord`, auch in gui (60 Befehle) und chart (`CHART_NEW`, `CHART_BOUNDS`, neu `CHART_GET_BOUNDS`) |
| D8 | Der Besitzer nimmt mit: `DB_CLOSE` schließt die offenen Ergebnisse seiner Verbindung, `SAMPLE_FREE` lässt die Klänge von `SAMPLE_PLAY` verstummen, `AUDIO_LISTENER_FREE` nimmt seine Emitter mit; ein Kind nennt danach den Besitzer im Grabstein |
| E8 (Anzahl) | Überall klemmen: eine negative Anzahl ist in jedem Textbefehl 0, auch in `REPEAT$` und `SPACE$` -- Regel 13 aus Runde 2 ist für Textbefehle zurückgenommen |
| F5 | `GUI_TEXTAREA_LINE_COLORS` liest die Farbe wie überall (Deckkraft 0 = deckend), mal dem neuen `opacity = 0.25`; neu `GUI_TEXTAREA_LINE_COLOR_GET`. IDE und Studio, die ihre Deckkraft selbst mitgeben, nehmen `opacity` 1.0 |
| F9 | Eine Zeile endet an LF und verliert genau ein CR davor, in `READLINE`, `READLINES`, `SERIAL_READLINE` und `INPUT` gleich (`kodierung::zeilenende_ab`); neu `TEXT_LINES`; `SPLIT$` bleibt wörtlich; zehn Stellen im Repo umgestellt, wo es eindeutig dasselbe ist (nicht: chip8-Assembler, Buch-Bau, Python-Beispiel) |
| G1 (Rest) | Rückgabecodes der Werkzeuge: 2 = falscher Aufruf, 1 = Fehler bei der Arbeit; das Ergebnis eines Programms unter `dhrt run` (2 bei Übersetzungs- oder Laufzeitfehler, darauf prüft die CI) bleibt. Englische Zweitnamen `record`, `image`, `lint`, `docs`, `package`; die englische Hilfe und `docs/werkzeuge.md` nennen sie |

Geprüft für diesen Teil: jeder neue Fall mit Gegenprobe (C4, E8, D8 dreimal,
F5, F9 zweimal, G1 viermal, C6 dreimal; der Index-Teil von C6 auch im Bau
ohne Grafik); `dhrt test tests/pruef --schnell` 438/440 (die zwei sind die
bekannte Zeitmessung ohne LTO und ein alter Fall zu `GUI_WINDOW` mit 2.5,
nachgezogen); der CI-artige Bau ohne Grafik (laufzeit, sprache, module,
werkzeugkette, ton); die langsamen Sammlungen gui, fenster, ide, studio,
werkzeuge und beispiele (`zwischenablage_bilder` zieht über die echte Maus
des Rechners und lief einmal in die Zeitgrenze, einzeln grün;
`werkzeug_paket` braucht `target/release`); der CRLF-Nachbau (werkzeugkette, laufzeit, studio,
Plugins, Zeilenfarben, Datenbank); `cargo test` (582 ohne Features, 656 mit
den CI-Features), `cargo check` ohne `jit`; `dhrt pruef` 0 Befunde.

### Geprüft vor dem PR

- `dhrt test tests/pruef --schnell` mit dem vollen Bau: 438 von 440 Dateien
  grün; `gui_klammern` (echte Fensternachrichten) fiel nur unter Last,
  `builtin_familien` misst im Gegenprobe-Profil ohne LTO dreimal langsamer
  und ist im release-Bau grün.
- Die langsamen Sammlungen (fenster, gui, ide, studio, werkzeuge, buecher,
  werkzeugkette, beispiele) einzeln, dazu im CRLF-Nachbau
  (`_hilfen/crlf_kopie.dh`): grün bis auf zwei Artefakte der Umgebung -- die
  Kopie ist kein git-Repo (`werkzeug_ide_sitzung_profil`), und der Paketbau
  sucht die Laufzeit unter `target/release` (`werkzeug_paket`, mit
  `--laufzeit` grün).
- Der CI-artige Bau ohne Grafik (`DHRT_NO_GRAPHICS=1`, Features wie der
  posix-Job): laufzeit, sprache, module, werkzeugkette grün bis auf
  `builtin_familien` (Profil).
- `cargo check` ohne `jit` mit den CI-Features und mit Grafik;
  `cargo test --bin dhrt` ohne Features (581) und mit den CI-Features (655).
- `dhrt pruef`: 0 Befunde, auch im CRLF-Nachbau; `dhrt doku prosa`/
  `grammatik --pruefen` aktuell.

### Restliste -- bewusst nicht umgesetzt

| Punkt | Warum nicht |
|---|---|
| A5 | Ton ohne raylib bräuchte einen eigenen Bau des Ton-Features; das ist ein Umbau der Featureliste, kein örtlicher Eingriff. |
| A7 (Rest) | Ein `\r` vor dem `\n` lässt sich im Vergleich nicht von einem CRLF der Quelle unterscheiden; die Ausgabe wird vorher geglättet. |
| B3 (Rest) | `MODULE_AVAILABLE` sagt für ein Modul, das rechnet, aber nicht zeichnet, weiter TRUE -- ein Programm, das damit die Rechenteile prüft, bräche sonst. Die IMPORT-Warnung sagt jetzt, was fehlt. |
| QUITREQUESTED, NOTIFY ohne Grafik | Ohne Bildlimit liefe `WHILE NOT QUITREQUESTED()` endlos; beide bleiben am Fenster. |
| D2 (Rest) | Zwei `LOADIMAGE` desselben Pfads teilen ein Handle (dokumentiert); ein eigenes Handle je Aufruf kostete Speicher in jedem Spiel, das in einer Schleife lädt. |
| D10 | „Kein Handle“ als NIL oder -1: beides ist zugesagt (Rückgaben bleiben, `docs/stabilitaet.md`). |
| D12 | Eine Aufräumregel für alle Abhängigen und `GUI_MENU_ITEM_FREE` sind Neubau, kein Angleichen. |
| E3/E6 (Rest) | Die Sperrklinken halten die verbliebenen Umgehungen fest (48/32/32); die Grenzen sinken mit jeder Umstellung. |
| E4 | Getter, die ein Optionswort als Zahl liefern, tun es zugesagt; ein Text-Getter daneben wäre ein neuer Name. |
| E8 (chart) | Die stillen Grenzen von `CHART_SET_NUM` (innenradius, nachkomma …) zum Fehler zu machen bräche die Zusage „was ein Befehl heute nimmt, nimmt er weiter“. |
| E10 (Rest) | Die Vergleichsform `SORT(arr, comparator)` steht im Handbuch; der Index kennt eine Signatur je Name. Rund 40 Arity-Meldungen stehen neben `falsche_argumente`, ihre Zahlen stimmen. |
| F2 | RECTROUND legt den Umriss bewusst einen Punkt außen (Auswahlrahmen im Fließlayout, Rundweg zu raylib 6.0); ändern hieße jede Auswahl neu ausrichten. |
| F4 | `week_start` 1..7 statt 0..6 deutete 1..6 um -- das bräche jedes Programm, das den Wochenbeginn setzt. |
| F6 | „Keiner“ = -1, leere Behälter -1, ein Rechteck für „keins“: alle drei ändern zugesagte Rückgaben. |
| F8 | Die Viertel heißen `start`/`duration`/`time` -- Parameternamen sind zugesagt; Zweitnamen `…_beats` gingen, der Kanal 0..15 neben 1..16 aber nicht ohne Bruch. |
| G3 (Rest) | `DH_IDE_WURZEL` gehört zur Familie der IDE (`DH_IDE_KONFIG`, `DH_IDE_LOG`), `DH_PYTHON_DLL` ist ein Name des Beispielprogramms, nicht der Laufzeit. |
| G5 (Rest) | Handle-Namen anderer Familien (`handle`/`model`, `target`/`rt`, `pdf`/`p`, `file`/`f`, `x` bei XLSX): Zweitnamen gingen, `x` kollidiert aber mit der Koordinate -- je Familie zu entscheiden. |
| G6 (Rest) | `REVERSE(arr) AS STRING` bleibt: ohne `AS STRING` ginge `REVERSE$` verloren (Regel 5). Rund 30 Leser ohne `GET` brauchten neue Namen. |
| TWEEN | Der fehlende Punkt vor „Meintest du“ ist kosmetisch und hängt an `aehnlich.rs` für alle Meldungen. |
