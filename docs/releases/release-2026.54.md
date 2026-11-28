# Drachenhauch 2026.54

*Die Notizen zu dieser Fassung. Sie ist die Fassung **aus einem Guss**: Zwei
Prüfrunden haben die Laufzeit danach abgesucht, wo Gleiches verschieden
gelöst war -- Argumente, Meldungen, Handles, Zeit und Einheiten,
Optionswörter, Lagen, Namen. Jetzt gilt je Frage eine Regel, und eine
Prüfung hält sie fest. Das bricht an vielen kleinen Stellen alte Programme:
was bisher still falsch rechnete, meldet sich jetzt. Darum steht diesmal
besonders viel gleich zuerst. Die beiden Berichte liegen in
`docs/intern/inkonsistenzen-runtime.md` und
`docs/intern/inkonsistenzen-runtime-2.md`.*

## Was sich für bestehende Programme ändert

**Meldungen.** Viele Fehlertexte haben einen neuen Wortlaut. Wer im `CATCH`
einen Text vergleicht, prüft nach.

* Die Kopfzeile eines Laufzeitfehlers nennt den Ort vorn:
  „`spiel.dh:12: Laufzeitfehler: …`“ (englisch „`Runtime error`“), vorher
  „Laufzeitfehler in spiel.dh:12: …“.
* Jede Meldung nennt den Befehl so, wie er im Programm steht, und ein
  Typfehler die Stelle: „`MID$: erwartet INTEGER (Arg 2), erhalten STRING`“.
  Meldungen, die mit dem Modul begannen (`USB:`, `MIDI:`, `SPRITE:` …,
  „HTTP-Fehler:“, „Scene-Stack ist leer“), nennen den Befehl.
* Die Argumentzahl hat einen Wortlaut („`CSV_LOAD: erwartet 1 bis 3
  Argumente, erhalten 4`“), auch bei eigenen Funktionen, die wie ein Builtin
  mit ihrem geschriebenen Namen melden.
* Ein Index außerhalb heißt überall „`Index 5 ausserhalb [0..1]`“, ein Port
  „`Port 0 liegt ausserhalb 1..65535`“, eine fehlende Datei „`NAME: Datei 'x'
  nicht gefunden (gesucht relativ zu …)`“, ein ungültiges Handle „`NAME:
  ungueltiges PDF-Handle 7`“ bzw. „`… wurde mit PDF_CLOSE geschlossen`“,
  ein fehlendes Modul „`NAME: gibt es in dieser Laufzeit nicht (ohne
  datenbank gebaut)`“.
* Jede Meldung kommt mit `DHRT_LANG=en` englisch an (bis 2026.53 rund 90
  deutsch), ebenso `dhrt test`, `fmt`, `paket`, `aufnehmen`, `doku` und die
  Hilfe; „Verwendung:“ heißt „Aufruf:“. Ein `THROW`-Text gehört dem Programm
  und wird nicht mehr übersetzt.
* Eine Panik in einem Befehl ist ein Laufzeitfehler, den `TRY` fängt („…
  interner Fehler der Laufzeit … -- bitte als Fehler in dhrt melden“), statt
  das Programm zu beenden.

**Übersetzen**

* **Eine falsche Zahl von Argumenten an einen eingebauten Befehl ist ein
  Fehler beim Übersetzen** (bis 2026.53 eine Warnung); `--check` und der
  Editor zeigen alle solchen Stellen. Ein Komma in einer Vorgabe
  (`separator$ = ","`) zählt nicht mehr als Parameter.
* Ein Modultyp, der ein echter Wert ist (`VEC2`, `JSON_HANDLE`, `SPRITE` …),
  nimmt nur seinesgleichen oder NIL: `DIM j AS JSON_HANDLE = 5` ist ein
  Fehler.
* `IMAGE`, `SOUND` und `FILE` sind keine Schlüsselwörter mehr: ein Parameter
  `file` oder eine Variable `sound` geht; als Typ gelten sie weiter.
* Zweitnamen für Parameter gelten nur bei ihrem Befehl: `RGB(result: 255)`
  oder `HSV(handle: 120)` sind Fehler (bis 2026.53 setzten sie still `r`
  bzw. `h`). Die kurzen alten Namen (`h:` für `handle`, `p:` für `path` …)
  gelten weiter.

**Handles tragen ihre Art.** `TYPEOF(p)` sagt `PDF` statt `INTEGER`,
`p IS PDF` ist TRUE. Ein Handle der falschen Art ist ein Fehler
(„`XLSX_SHEET_COUNT: Argument 1 erwartet ein XLSX-Handle, erhalten ein
PDF-Handle`“) -- bis 2026.53 traf `MODEL_FREE(bild)` still das Modell 0,
`SOUND_PLAY(bild)` den Klang 0, `NET_CLOSE(listener)` den Socket gleicher
Nummer.

* Neue Arten, auch für Modelle, Schriften, Shader, Render-Ziele, Licht,
  Menüs, Prozesse, Kindfenster, Timer und Aufträge. Eine INTEGER-Variable
  nimmt weiter die Nummer; Rechnen mit einem Handle ist ein Fehler,
  Vergleichen geht.
* Eine Nummer, die es nie gab, an einen Freigeber ist ein Fehler (bis
  2026.53 schwiegen 28 davon, etwa `DB_CLOSE`, `NET_CLOSE`, `PDF_CLOSE`);
  doppelt freigeben bleibt still. Ein freigegebenes gui-Widget lässt sich
  fragen, aber nicht mehr setzen.
* `…_IS_CONNECTED`/`…_IS_OPEN` liefern nach dem Schließen FALSE, eine
  Nummer, die es nie gab, ist ein Fehler.
* `RENDERTARGET_*` nehmen nur Ziele aus `RENDERTARGET_NEW`, nicht die
  internen der gui.
* `LOADSOUND`/`SOUND_LOAD` haben einen Cache wie `LOADIMAGE`; `LOAD_ASSETS`
  lädt auch die Sektion `sounds`.
* `SHADER_LOAD` eines Shaders, der sich nicht übersetzen lässt, und
  `LOADMODEL` einer fehlenden Datei sind Fehler (vorher -1 bzw. Handle 0);
  `SHADER_SET*`/`POSTFX` mit einem Shader, den es nicht gibt, ebenso.
* `HTTP_READY`/`HTTP_RESULT`, `TASK_*`, `SHELL_*`, `DB_QUERY_*` mit einer
  Nummer, die es nicht (mehr) gibt, sind Fehler.

**Zeit nach einer Regel.** Fristen in ms, Bild-Schritte in Sekunden wie
`DELTA()`.

* Ein Parameter in ms nimmt eine Zahl >= 0, auch mit Komma
  (`TWEEN_NEW(0, 1, 16.6)`, `TIMER_AFTER(0.5, …)`); negativ ist überall
  derselbe Fehler. `SPRITE_UPDATE`, `PARTICLE_UPDATE`, `ANIM_FSM_UPDATE`
  rechnen mit der ms-Zahl, wie sie ist (vorher auf ganze ms gerundet: bei
  300 Bildern je Sekunde lief die Animation 10 % zu langsam). In Sekunden
  gibt es dafür `SPRITE_STEP`, `PARTICLE_STEP`, `ANIM_FSM_STEP`.
* Ein Bild-Schritt in Sekunden ab 1 ist ein Fehler („dt 16 ist in Sekunden
  gemeint“), außer es ist genau das letzte `DELTA()`. `CHART_UPDATE(c, 16)`
  lief bis 2026.53 still 16 Sekunden in einem Bild.
* Fristen: `-1` heißt ohne Frist, `0` beim Lesen eines Stroms „nicht
  warten“, bei einer Anfrage ist 0 ein Fehler. Der Aufbau jeder Verbindung
  wartet höchstens `NET_SET_CONNECT_TIMEOUT` (Vorgabe 5000 ms).
* `SLEEP`, `CAMERA_SHAKE`, `GUI_ANIMATE`, die Audio-Fades rechnen mit
  Kommazahlen statt abzuschneiden. `TWEEN`, `CAMERA_SHAKE` und `timer`
  laufen auf einer Spieluhr. Die gui-Metrik `caret_period` heißt
  `caret_period_ms`.

**Einheiten und Bereiche**

* **Deckkraft ist überall 0..1**: `IMAGE_FILL_RECT` & Co., `IMAGE_FRAME`,
  `IMAGE_GRADIENT`, `GUI_TEXTAREA_BACKGROUND` (bis 2026.53 0..255 --
  `IMAGE_FILL_RECT(…, 0.5)` stanzte still ein Loch). `WINDOW_OPACITY` und
  die Deckkraft in Diagramm und Stildatei melden einen Wert außerhalb statt
  zu klemmen; `COLOR_LERP` mischt die Deckkraft mit.
* **Lautstärke ist 0..1**: über 1 ist ein Fehler (nur `AUDIO_SOUND_MIX`
  verstärkt bis 4), `GUI_SOUND` zählt 0..1 statt Prozent. Erzeugte Klänge
  (`AUDIO_TONE`, `AUDIO_NOTE` …) spielen ihre Lautstärke einmal (bis 2026.53
  zählte sie doppelt: 0.5 klang wie 0.25).
* Werte außerhalb des Bereichs melden sich, statt still geklemmt zu werden
  (`HSV`, `FBM`, `NUMFMT$`, `REPEAT$`, `CHAR_SET_*`, gui-Einstellungen …);
  `FORMAT$("%d", 2.7)` ist ein Fehler wie bei `%x`, `IMAGE_ROTATE` dreht um
  ganze Grad. `FLOOR`/`CEIL`/`ROUND` melden einen Überlauf wie `INT`.
* Kaputte Daten melden sich: `URL_DECODE("50%zz")`, eine offene Anführung in
  `CSV_PARSE`/`CSV_LOAD` (mit Zeile).
* Ein Schalter nimmt BOOLEAN oder Zahl, ein Text ist ein Fehler (vorher war
  „nein“ wahr). Werte in Feldern und MAPs prüft dieselbe Regel wie
  Variablen.
* Umgebungs-Schalter: aus bei `0`, `false`, `no`, `off`, `nein`, `aus` oder
  leer -- `DHRT_NO_AUDIO=0` ist jetzt aus. Alle heißen `DHRT_…` englisch
  (`DHRT_PATH` statt `DH_PATH` …); die alten Namen gelten weiter. Relative
  Pfade in `DHRT_SCREENSHOT`, `DHRT_CONTACT` & Co. gelten vom Startort.

**Optionswörter.** Eingaben gelten deutsch und englisch, ohne Groß/klein;
Abfragen liefern das **englische** Wort: `GUI_GET_ALIGN$` „center“ statt
„mitte“, ebenso Knopfart, Form, Bildmodus, Zeigerform, Schriftstil,
`GUI_SOUND_LOG$`, `DRAG_OUT_*`. Wer mit dem deutschen Wort vergleicht,
stellt um. Ein unbekanntes Wort meldet die Liste (`GUI_SET_ANCHOR(k,
"oben")` fiel still auf unten). `GUI_DIALOG`/`GUI_PROMPT`, `KEY_NAME$` und
die Wochentage in `ZEIT_FORMAT$` folgen der Sprache der Laufzeit.

**Oberfläche**

* `GUI_<W>_SET` nimmt den Schlüssel deutsch oder englisch in jeder
  Schreibweise, jede Art hat ihr `GUI_<W>_GET` (ganze Zahlen als INTEGER:
  `PRINT` zeigt `24` statt `24.0`).
* `GUI_LISTBOX_ITEM_RECT`, `GUI_TREE_ITEM_RECT`, `GUI_TABLE_ROW_RECT`,
  `GUI_TABCONTROL_ITEM_RECT`, `GUI_CANVAS_X/Y/W/H` und die Richtext-Lagen
  liefern logische Punkte wie `GUI_GET_X` (bis 2026.53 Bildschirmpixel, bei
  `GUI_SCALE(2)` das Doppelte); Pixel liefern die neuen `…_SCREEN_…`-Namen.
  Das Handbuch sagt je Befehl, ob er ab dem Fenster oder ab dem Schirm
  zählt.
* Die `.dhform` schreibt jede Einstellung, die von der Vorgabe abweicht, und
  liest sie zurück (bis 2026.53 gingen etwa 9 von 11 des Textbereichs
  verloren); Bild- und Font-Handles stehen nicht mehr darin.
* `GUI_CHANGED` meldet auch Haken, Mehrfachauswahl, das Umklappen im
  Akkordeon und gewählte Tabellenzeilen; `GUI_GET_TEXT$` liefert bei
  `GUI_RICHTEXT` den Text.
* `GUI_LISTBOX/DROPDOWN/TABLE/TREE_SET_SELECTED` nehmen -1 für keins und
  melden einen Index außerhalb (vorher still -1).
* Rollbalken sind überall 8 Punkte breit; Übergänge mischen die Deckkraft;
  mit „weniger Bewegung“ stehen Fortschrittsband, Kreisel und Fensterglanz
  still. Ein Popover in einem nativen Fenster steht in diesem Fenster und
  nimmt Klicks.

**Dateien und Geräte**

* `MIDI_FILE_LOAD`, `GUI_LOAD`, `VIDEO_LOAD`, `DB_OPEN` und weitere finden
  eine Datei wie `FILE_EXISTS`, auch im exportierten Bündel (bis 2026.53
  brachen sie dort ab); `TILED_LOAD` & Co. lesen wie `JSON_LOAD` (ein BOM
  stört nicht).
* `SAVESCREENSHOT` meldet einen fehlenden Ordner oder eine Endung, die es
  nicht schreiben kann. `CLIPBOARD_SET_IMAGE` liefert nichts mehr; ein
  Misserfolg ist ein Fehler.
* USB und Bluetooth nehmen Text als UTF-8 (vorher latin-1); einzelne Bytes
  gehen mit `…_WRITE_BYTES`. Senden über eine abgerissene Leitung liefert 0
  Bytes wie `NET_SEND`. `WIFI_CONNECT` liefert FALSE, wenn das System
  ablehnt.
* dhrt meldet sich bei Servern als `Drachenhauch/<Fassung>
  (+https://github.com/HasoSchno70/Drachenhauch)`.

**Eingabe und Grafik**

* `WAITKEY` liefert Sondertasten als DH-Code (`WAITKEY() = KEY_LEFT` ist
  wahr). `JOY_BUTTON_*` gelten auch in `KEYHIT` & Co.
* `SCROLL(dx, dy)` ist ein Fehler, der sagt, was stattdessen verschiebt.
* `SPRITE_COLLIDES` rechnet mit `SPRITE_SET_SCALE` wie das Zeichnen.

**Kommandozeile**

* `dhrt run` ohne Datei endet mit Code 2 und der passenden Zeile der Hilfe.
  `dhrt --runsrc` gibt es nicht mehr. `daten/builtin_index.json` hat kein
  `kind` und kein `count` mehr.

## Neu in dieser Fassung

* **Neue Namen nach `docs/builtins-namen.md`** (die alten bleiben): der
  Bereich vorn, Setzen heißt `SET`, Zählen `COUNT`, Freigeben `_FREE`
  (`MODEL_FREE`, `FONT_FREE`, `SHADER_FREE`, `LIGHT_FREE`, `GUI_MENU_FREE`,
  `PDF_FREE` …), Schließen `_CLOSE`. Regeln 10 bis 14: Winkel, Rechtecke,
  Zählen ab 0 oder 1, Fehlerformen, Optionswörter.
* **Abfragen zu jedem Setter** der gui: `GUI_<W>_GET` für jede Art und rund
  dreißig einzelne (`GUI_WINDOW_GET_TITLE$`, `GUI_TOOLBAR_GET_TEXT$`,
  `GUI_MENU_GET_SHORTCUT$`, `GUI_DOCK_GET` …); Platzhalter für alle Arten.
* **Bytes und Listen für Geräte:** `SERIAL_/USB_/BT_WRITE_BYTES` und
  `…_READ_BYTES`, `HTTPD_BODY_BYTES`; Gerätelisten als `ARRAY OF STRING`
  (`SERIAL_DEVICES`, `USB_DEVICES`, `MIDI_IN_DEVICES`, `WIFI_NETWORKS` …).
* **Zeit:** `SPRITE_STEP`, `PARTICLE_STEP`, `ANIM_FSM_STEP`,
  `AUDIO_SOUND_DURATION`, `NET_SET_CONNECT_TIMEOUT`, `JOYSTICK_RUMBLE_MS`.
* **Lesen mit Vorgabe:** `JSON_GET_INT_OR`, `JSON_GET_FLOAT_OR`,
  `JSON_GET_STRING_OR`, `JSON_GET_BOOL_OR`.
* `GUI_TREE_COUNT`, `GUI_TREE_SET_LABEL`, `GUI_TREE_REMOVE`,
  `GUI_TREE_EXPANDED`, `CHAR_UPDATE(c, map, layer, dt)`, `ARC_DEG`,
  `AUDIO_SET_PAN`, `AUDIO_PLAY_VOICE`, `NET_SET_TLS_CA` (gilt auch für
  WebSocket und HTTP), Tasten `KEY_NUM_LOCK`, `KEY_PRINT_SCREEN`,
  `KEY_PAUSE` …
* **Little Wonders**, die englische Fassung von „Kleine Wunder“, liegt als
  `.docx` und `.epub` dem Installer und dem Release bei.

## Unter der Haube

**Zahlen.** 2940 Befehle (2672; die meisten neu sind Namen nach den Regeln)
in 57 Modulen, 237 Beispiele auf der obersten Ebene von `examples/`,
**6515 Fälle in 537 Prüfsammlungen** (6285 in 525) und 803
Rust-Testfunktionen (741).

* **Eine Regel an einer Stelle:** Argumente über `argument.rs`, Verbindungen
  und TLS über `verbinden.rs`, Lesen über einen Pfad-Helfer, Handles über
  eine Typtafel (`typtafel.rs`), Optionswörter über einen Leser, eine
  Feature-Tabelle (`bau.rs`) für `dhrt --version`, `MODULE_AVAILABLE` und
  den schlanken Export.
* **Prüfungen halten sie fest:** `dhrt pruef handles` (jede Handle-Familie
  trägt ihre Art), `dhrt pruef abdeckung` (jeder Befehl hat eine Zeile im
  Handbuch), `dhrt pruef meldungen` verlangt jede englische Vorlage,
  `dhrt pruef parameter` liest Sammelzeilen.
* **Abstürze:** Zufallsproben für jeden Netz-Decoder und den Sprachserver;
  `dhrt lsp` übersteht eine kaputte Prozent-Folge in einer URI, riesige
  `SPACE$`/`REPEAT$` und fünf Stellen im C-Code von raylib melden sich statt
  abzustürzen.
* Ton in `vm_ton.rs`, timer und scene in `vm_spiel.rs`, die gui-Dateien nach
  Themen; ohne Warnungen in jeder Feature-Kombination.
* **Der Windows-Installer ist rund 115 MB groß** (vorher 90): Little Wonders
  liegt als `.docx` und `.epub` bei, je etwa 12 MB.

## Was offen bleibt

* **macOS** und die **Hardware** (seriell, USB, Bluetooth, MIDI) sind für die
  neuen Regeln nur über die CI bzw. am Code geprüft.
* Die Lage-Abfragen der gui behalten zwei Bezugspunkte (Fenster und Schirm);
  das Handbuch nennt ihn je Befehl.
* Das macOS-Paket ist nicht beglaubigt, der Windows-Installer nicht signiert
  (SmartScreen warnt beim Herunterladen).
