# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Was hier steht, gehört
in den ersten Abschnitt „Was sich für bestehende Programme ändert“. Herkunft:
die Reste aus `docs/intern/inkonsistenzen-runtime.md`, Zweig
`thema/lesen-verbinden`.

## Was sich für bestehende Programme ändert

**Übersetzen**

* **Eine falsche Zahl von Argumenten an einen eingebauten Befehl ist ein
  Fehler beim Übersetzen** (bis 2026.53 eine Warnung; zu viele wurden je nach
  Befehl still verworfen oder brachen zur Laufzeit ab, zu wenige brachen
  immer ab, aber erst, wenn die Zeile lief). Die Meldung nennt die
  Aufrufform aus dem Handbuch; `--check` und der Editor zeigen alle solchen
  Stellen einer Datei, nicht nur die erste.
* Die Argumentzahl-Meldungen haben drei Formen: „erwartet 2 Argument(e)“,
  „erwartet 1 bis 3 Argumente“, „erwartet mindestens 2 Argument(e)“, jeweils
  mit „erhalten n“; die Aufrufform steht genau einmal dahinter.

**gui: Einstellungen nach einer Regel**

* `GUI_<W>_SET(w, key$, value)` nimmt den Schlüssel bei jeder Art in jeder
  Schreibweise, deutsch oder englisch (`multi_select` auch bei Baum und
  Tabelle, `MEHRERE` beim Akkordeon), den Wert als Zahl oder BOOLEAN; ein
  unbekannter Schlüssel meldet sich überall gleich („unbekannter Schluessel
  'x' -- moeglich sind mehrfachauswahl/multi_select, …“). Jede Art hat ihre
  Abfrage `GUI_<W>_GET(w, key$)`; sie liefert eine Zahl, ganz als INTEGER --
  `GUI_TABLE_GET` lieferte bis 2026.53 immer FLOAT (`PRINT` zeigt jetzt `24`
  statt `24.0`).
* Die gui-Rollbalken sind überall 8 Punkte breit (die Tabelle hatte 12, das
  Fenster 10) und stehen gespiegelt links; Popup-Listen und Tipps haben
  denselben Schatten. Pfeil- und Bildtasten wiederholen gehalten in jedem
  Widget.

**gui: Lagen sind logisch**

* `GUI_LISTBOX_ITEM_RECT`, `GUI_TREE_ITEM_RECT`, `GUI_TABLE_ROW_RECT`,
  `GUI_TABCONTROL_ITEM_RECT` und `GUI_CANVAS_X/Y/W/H` liefern logische Punkte
  wie `GUI_GET_X`, `GUI_RICHTEXT_SCROLL`/`_SCROLL_GET`/`_HEIGHT` und die y aus
  `GUI_RICHTEXT_FIND*` ebenso. Bis 2026.53 waren es Bildschirmpixel -- bei
  `GUI_SCALE(2)` das Doppelte. Wer Pixel braucht (Zeichenbefehle in einer
  Zeichenfläche, echte Klicks in Prüfungen), nimmt die neuen Namen
  `GUI_LISTBOX_ITEM_SCREEN_RECT`, `GUI_TREE_ITEM_SCREEN_RECT`,
  `GUI_TABLE_ROW_SCREEN_RECT`, `GUI_TABCONTROL_ITEM_SCREEN_RECT`,
  `GUI_CANVAS_SCREEN_X/Y/W/H`. Bei `GUI_SCALE(1)` (Vorgabe) ändert sich nichts.
* Der Innenabstand von Textbereich und Textfeld wächst mit `GUI_SCALE`
  (vorher roh 5 Pixel).
* `GUI_SET_COLOR`, `GUI_STYLE_SET`/`_GET` nehmen die Rolle in jeder
  Schreibweise (vorher nur klein).

**Meldungen**

* Viele Fehlertexte haben einen neuen Wortlaut (Programme, die im `CATCH`
  den Text vergleichen, prüfen nach): „`NAME`: das Widget ist kein `GUI_X`“
  für alle gui-Arten, `SQR: erwartet eine Zahl >= 0, erhalten …`,
  `RGB: die Werte muessen 0..255 sein, erhalten …`, `NET_*: Port … liegt
  ausserhalb 0..65535`, JSON-Lesefehler auf Deutsch mit Zeile und Spalte,
  Ton-Fehler ohne rohe Bibliotheksnamen, `PADL$`/`PADR$`/`TWEEN_NEW*`/
  `ASTAR_*`/`PARTICLE_*`/`TILED_*` nennen sich selbst statt „PAD“, „S“, „T“.

**Typen**

* Ein Modultyp, der ein echter Wert ist (`VEC2`, `JSON_HANDLE`, `SPRITE`,
  `TILED_MAP` …), nimmt bei der Zuweisung nur seinesgleichen (oder NIL);
  `DIM j AS JSON_HANDLE = 5` ist ein Fehler.

**Schalter**

* `DIRLIST` (rekursiv), `CODE_FORMAT$`, `FONT_LIGATURES`, `AUDIO_LOFI`,
  `GUI_TEXTAREA_FOLD`/`_FOLD_ALL` und `UI_CHECKBOX` nehmen wie alle Schalter
  BOOLEAN oder eine Zahl; ein Text ist ein Fehler (vorher war „nein“ wahr).

**Zahlen**

* Werte in Feldern und MAPs prüft dieselbe Regel wie Variablen:
  `ARRAY_PUSH(a, 1e19)` in ein `ARRAY OF INTEGER` ist ein Fehler (vorher still
  9223372036854775807), eine Zahl in ein `ARRAY OF GELD` ebenso.

**Handles**

* **Handles tragen ihre Art** (`Value::Handle`, `handle.rs`): `TYPEOF(p)`
  sagt `PDF` statt `INTEGER`, `p IS PDF` ist TRUE, `p IS INTEGER` FALSE.
  Ein Handle einer anderen Art an einem Befehl ist ein Fehler
  („XLSX_SHEET_COUNT: Argument 1 erwartet ein XLSX-Handle, erhalten ein
  PDF-Handle“) -- bis 2026.53 traf das PDF 0 still die Mappe 0; `--check`
  meldet es vorher. Eine INTEGER-Variable nimmt weiter die Nummer, eine Zahl
  an einer Variable des Handle-Typs wird zum Handle; `DIM d AS DB_CONN =
  TRUE` ist ein Fehler. Rechnen (`h + 1`) mit einem Handle ist ein Fehler,
  vergleichen (`h = 0`, `h < 0`) geht wie mit der Nummer.

* Ein freigegebenes gui-Widget oder -Fenster: Fragen geht weiter (Ereignisse
  FALSE), **Setzen ist ein Fehler** („GUI_SET_TEXT: das Widget wurde mit
  GUI_WIDGET_FREE freigegeben“); vorher ging es still durch.
* `MIDI_FILE_FREE` und `MQTT_IS_CONNECTED` mit einer Nummer, die es nie gab,
  sind Fehler (vorher still bzw. FALSE).
* `HTTP_READY` und `HTTP_RESULT` mit einer Nummer, die es nicht (mehr) gibt
  (abgeholt, abgebrochen, nie gestartet), sind Fehler wie bei `TASK_READY`;
  vorher lieferte `HTTP_READY` FALSE. Die Meldung „Abruf n ist nicht fertig
  (oder schon abgeholt)“ heißt jetzt „ist noch nicht fertig“, ebenso bei
  `SHELL_RESULT$` und `DB_QUERY_RESULT`.
* `CLOUD_*` geht durch denselben HTTP-Weg wie `HTTP_REQUEST`: ohne Netz
  dieselbe Meldung („keine Verbindung …“), Antworten über 64 MB sind ein
  Fehler.
* Neuer Name `MQTT_UNACKED_COUNT` für `MQTT_PENDING` (der alte bleibt).

**Kleinigkeiten**

* `SAVE_DELETE` liefert BOOLEAN (gab es den Schlüssel?) statt NIL; `LEN(b)`
  nimmt einen BUFFER (seine Bytes). `EOF` ist derselbe Befehl wie
  `ENDOFFILE` (Meldung „Datei wurde nicht im Lese-Modus geoeffnet“),
  `SPRITE_COLLIDE` heißt in den Parametern `sp1, sp2` wie `SPRITE_COLLIDES`.
* Hinweise in Meldungen nennen die neuen Namen (`SOUND_FREE`, `MONEY_NEW`,
  `FILE_OPEN`, `IMAGE_WIDTH`).

**Ton**

* Eine Lautstärke über 1 ist ein Fehler (vorher still 1); nur
  `AUDIO_SOUND_MIX` verstärkt beim Mischen bis 4. `GUI_SOUND` und die
  Stildatei nehmen 0..100 % (vorher 0..200, über 100 ohne Wirkung).
* Erzeugte Klänge (`AUDIO_TONE`, `AUDIO_NOISE`, `AUDIO_NOTE`, `AUDIO_SFX`,
  `SAMPLE_NOTE`) spielen mit Lautstärke 1 -- ihre Lautstärke steckt schon im
  Klang. Bis 2026.53 zählte sie doppelt: `AUDIO_TONE(…, 0.5)` klang wie 0.25,
  jetzt wie 0.5.
* `AUDIO_PITCH` hat dieselbe Grenze wie `AUDIO_MUSIC_PITCH` (> 0 und <= 64,
  sonst ein Fehler; dort vorher still 64).
* `AUDIO_DELAY` ohne `time_ms` nimmt die Vorgabe 300 ms (vorher blieb die
  alte Zeit stehen).

**Sprache der Eingaben und Ausgaben**

* Eingaben nehmen englische Zweitnamen: Wellenformen (eine Tafel für
  `AUDIO_TONE`/`_NOTE`/`_SFX`/`AUDIO_LFO_NEW`, auch „pulse“, „rechteck“,
  „saege“), chart-Schlüssel und -Wörter, Knopfarten, Formen, Sinnbilder,
  `GUI_TEXTAREA_SET`-Schlüssel, `TIME_PART`-Teile.
* Eingebaute Texte folgen der Sprache der Laufzeit: `KEY_NAME$` („SPACE“
  statt „LEER“ auf einem englischen System), die Knöpfe von Assistent und
  Ja/Nein-Dialog, der Schriftdialog, die Wochentage im Datumswähler.

**Eingabe**

* `WAITKEY` liefert Sondertasten als DH-Code wie die Konstanten
  (`WAITKEY() = KEY_LEFT` ist jetzt wahr; vorher kam der rohe raylib-Code)
  und wartet nicht mehr für immer, wenn kein FLIP dazwischen liegt.
* `JOY_BUTTON_*` gelten auch in `KEYHIT`, `KEYRELEASED`, `KEYREPEAT` und
  `JOYSTICK_BUTTON` (vorher still FALSE).
* `INPUT_BIND` nimmt einen Buchstaben oder eine Ziffer als Text, nach der
  Belegung wie `KEYHIT("z")`.

**Kindprozesse**

* `SHELL`, `SHELL_OUT$`, `SHELL_START` und `TASK_START` geben `DHRT_FRAMES`,
  `DHRT_SCREENSHOT` & Co. nicht mehr an Kinder weiter (wie `PROCESS_START`);
  „dhrt“ meint bei `SHELL*` die eigene Laufzeit, ein Feld von Texten wird
  ausgebreitet.

**Sprites und Partikel**

* `SPRITE_COLLIDES`/`SPRITE_HIT_*` rechnen mit `SPRITE_SET_SCALE` wie
  `SPRITE_DRAW` (vorher ohne Skala).
* `SPRITE_TINT`, `PARTICLE_SET_COLOR`/`_END` nehmen eine Deckkraft.

**gui-Farben**

* Übergänge mischen die Deckkraft mit (ein Glasknopf blieb mitten im
  Übergang deckend). Die `.dhform` liest `#RGB` wie die Stildatei.

**Namen**

* `IMAGE`, `SOUND` und `FILE` sind keine Schlüsselwörter mehr: ein Parameter
  `file` oder eine Variable `sound` geht; als Typ (`DIM f AS FILE`) gelten
  sie weiter.
* Die Parameter von `AUDIO_SET_VOLUME`/`AUDIO_MUSIC_SET_VOLUME` heißen
  `volume` (wie bei den alten Namen `AUDIO_VOLUME`), der von `FONT_SET`
  heißt `font` (wie bei `SETFONT`). Die bisherigen Namen `v` und `handle`
  gelten in benannten Argumenten weiter.
* Ein Befehl mit `$` und derselbe ohne sind wie bisher derselbe; die Laufzeit
  kennt intern nur noch eine Form (unsichtbar für Programme).

**Umgebungsvariablen**

* Alle heißen `DHRT_…`, englisch (Tafel in `docs/werkzeuge.md`,
  Umgebungsvariablen): `DHRT_PATH` statt `DH_PATH`, `DHRT_LOG` statt
  `DH_LOG`, `DHRT_NO_AUDIO`, `DHRT_NO_GRAPHICS`, `DHRT_CLIPBOARD`,
  `DHRT_PLAYBACK`, `DHRT_RECORD` … Die alten Namen gelten weiter; steht beides
  da, gewinnt der neue. `dhrt aufnehmen` schreibt in neue Fälle
  `DHRT_PLAYBACK=…`.

**Grafik und Eingabe**

* `SCROLL(dx, dy)` ist ein Fehler, der sagt, was stattdessen verschiebt
  (`CAMERA_SET`, ein Render-Ziel); bis 2026.53 tat es still nichts.
* `CLIPBOARD_SET_IMAGE` liefert nichts mehr (vorher immer TRUE) -- wie
  `CLIPBOARD_SET` ist ein Misserfolg ein Fehler. `IF CLIPBOARD_SET_IMAGE(b)`
  wird zu `CLIPBOARD_SET_IMAGE(b)`.
* Ein Popover (`GUI_POPOVER`) an einem Widget in einem nativen Fenster
  (`GUI_WINDOW_NATIVE`) steht jetzt in diesem Fenster und nimmt Klicks; bis
  2026.53 wurde er ins Hauptfenster gezeichnet und war nicht zu bedienen.
* Der Tooltip mit dem ganzen Text eines Listeneintrags rechnet mit dem
  Innenabstand der Stildatei wie das Zeichnen (vorher mit der Vorgabe).
* Die Zahlenfelder der gui (`GUI_TEXTAREA_SPANS`, `_MARKS`, `_HINTS`,
  `_LINE_COLORS`, `_FOLDABLE`, `_SWATCHES`, `GUI_LISTBOX_SPANS`) nehmen nur
  ganze Zahlen; `2.0` geht, `2.5` ist ein Fehler (vorher still 2). Ein BUFFER
  geht auch.

**Geräte**

* `WIFI_CONNECT` liefert auf allen drei Systemen FALSE, wenn das System
  ablehnt; ein Fehler kommt nur bei leerer SSID oder fehlendem Werkzeug
  (bis 2026.53 unter Linux/macOS immer ein Fehler, unter Windows je nach
  Schritt). `WIFI_DISCONNECT` unter macOS sagt, ob es gelang (vorher immer
  TRUE). Ein verstecktes Netz steht mit leerem Namen in `WIFI_SCAN`/
  `WIFI_NETWORKS` (vorher „(versteckt)“).

**Netz**

* dhrt meldet sich bei Servern als `Drachenhauch/<Fassung>
  (+https://github.com/HasoSchno70/Drachenhauch)` (vorher
  „Drachenhauch/0.1“ mit einer fremden Adresse; cloud „Drachenhauch-cloud/0.1“).

**Kommandozeile**

* `dhrt run` (und `debug`, `profile`, `--check` …) ohne Datei endet mit Code
  2 und der passenden Zeile der Hilfe statt „Kann 'run' nicht lesen“ (Code 1).
  „Kann '…' nicht lesen“ spricht bei allen Einstiegen die Sprache der
  Laufzeit. `dhrt --runsrc` gibt es nicht mehr (war ein interner Rest).
* Die Kurzhilfe in Meldungen zeigt die Aufrufform ohne Rückgabetyp
  (`REPEAT$(s, n)`, nicht `REPEAT$(s, n) AS STRING`).
* `daten/builtin_index.json` hat kein Feld `kind` und kein `count` mehr
  (niemand las sie; `kind` passte nicht zu `module`).

**Zweite Prüfrunde** (`docs/intern/inkonsistenzen-runtime-2.md`)

* `FORMAT$` mit `%d`/`%i` nimmt eine Zahl nach der Regel aller INTEGER-
  Argumente: 2.0 geht, 2.7 ist ein Fehler („erwartet INTEGER, erhalten FLOAT
  2.7“) wie schon bei `%x`. Bis 2026.54 schnitt `%d` still auf 2 ab; ein
  BOOLEAN meldet sich jetzt ebenso („erwartet INTEGER, erhalten BOOLEAN“
  statt „%d erwartet Zahl“).
* `TILED_TILESET_TILES` mit einer Nummer außerhalb ist ein Fehler wie bei
  `TILED_TILESET_IMAGE` (vorher lieferte -5 still Tileset 0 und 99 still 0);
  `TILED_TILESET_FIRSTGID` nennt dabei die Nummer und den Bereich.
* `SAVESCREENSHOT` meldet einen fehlenden Ordner und eine Endung, die es
  nicht schreiben kann (`.gif`), wie `IMAGE_SAVE` -- bis 2026.54 schwieg es,
  die Datei entstand nicht. `DHRT_SCREENSHOT` und der Kontaktbogen
  (`DHRT_CONTACT`) schreiben in diesen Fällen eine Warnung auf stderr.
* `RENDERTARGET_BEGIN`/`_DRAW`/`_CLEAR`/`_IMAGE` nehmen nur Ziele aus
  `RENDERTARGET_NEW` an. Bis 2026.54 gingen auch die Nummern der Ziele, die
  die gui selbst anlegt (Zoom, native Fenster) -- das Programm zeichnete in
  deren Puffer; jetzt meldet es „ungueltiges RENDERTARGET-Handle n“ wie
  `RENDERTARGET_FREE`.
* **Handles, eine Regel überall.** Eine Nummer, die es nie gab, an einen
  Freigeber ist ein Fehler -- bis 2026.54 schwiegen 28 davon (`DB_CLOSE`,
  `PDF_CLOSE`, `XLSX_CLOSE`, `SMTP_CLOSE`, `NET_CLOSE`, `NET_CLOSE_LISTENER`,
  `NET_UDP_CLOSE`, `HTTPD_STOP`, `MQTT_CLOSE`/`_DISCONNECT`, `WS_STOP`,
  `OSC_CLOSE`, `MIDI_IN/OUT_CLOSE`, `SERIAL_CLOSE`, `MODBUS_CLOSE`,
  `GPIO/I2C/SPI_CLOSE`, `FIRMATA_CLOSE`, `USB_CLOSE`, `PROCESS_CLOSE`,
  `TASK/SHELL/DB_QUERY/HTTP_CANCEL`, `SPELL_FREE`, `TIMER_CANCEL`,
  `PHYS2D/3D_REMOVE`). Doppelt freigeben bleibt still.
* Ein ungültiges Handle meldet sich überall gleich: „`NAME: ungueltiges
  PDF-Handle 7`“ (es gab es nie) und „`NAME: das PDF-Handle 0 wurde mit
  PDF_CLOSE geschlossen`“ (bzw. `… freigegeben`, `… gestoppt`,
  `… abgebrochen`). Bis 2026.54 gab es rund 25 Wortlaute
  („ungueltiges/geschlossenes DB_CONN-Handle“, „Uhr-Handle“, „Klang wurde
  freigegeben“, „ein Auftrag n gibt es nicht“, „Prozess n gibt es nicht“,
  „0 ist kein Woerterbuch“ …); wer im `CATCH` den Text vergleicht, prüft nach.
* `NET_IS_CONNECTED`, `WS_CONNECTED`, `MQTT_IS_CONNECTED`, `SERIAL_IS_OPEN`,
  `FIRMATA_IS_OPEN`, `BT_IS_CONNECTED`: nach dem Schließen `FALSE`, eine
  Nummer, die es nie gab, ist ein Fehler. Vorher je Modul anders (NET und WS
  meldeten auch nach dem Schließen einen Fehler, SERIAL und FIRMATA sagten
  auch bei nie vergebenen Nummern FALSE).
* Neue Handle-Arten: `FONT`, `SHADER`, `RENDERTARGET`, `MODEL`, `MODEL_ANIMS`,
  `LIGHT`, `GUI_MENU`, `GUI_MENU_ITEM`, `PROCESS`, `CHILD_WINDOW`, `SPELL_DICT`,
  `TIMER_HANDLE`, `TASK_JOB`, `SHELL_JOB`, `DB_JOB`, `HTTP_JOB`. `TYPEOF` nennt
  sie (vorher INTEGER), und ein Handle einer anderen Art ist ein Fehler.
  Ebenso an rund 250 Parametern, die bis 2026.54 keine Art trugen
  (`SOUND_PLAY`, alle `AUDIO_*(ch)`, `PDF_IMAGE`, `IMAGE_DRAW_IMAGE`, 42
  gui-Befehle …): `MODEL_FREE` mit einem Bild gab still das Modell 0 frei.
  Erzeuger wie `AUDIO_TONE`, `GENTEX_RADIAL`, `GUI_TREETABLE`, `GUI_POPOVER`,
  `GUI_DIALOG` liefern ihre Art, die Bilder aus `IMAGE_LOAD_GIF` auch. Eine
  INTEGER-Variable hält weiter die Nummer.
* `LOADSOUND`/`SOUND_LOAD` haben einen Cache wie `LOADIMAGE`: derselbe Pfad
  liefert dasselbe Handle, solange die Datei gleich bleibt (die Doku
  versprach ihn, die Laufzeit lud jedes Mal neu). `SOUND_FREE` gibt ihn für
  alle frei, die ihn so geladen haben. `LOAD_ASSETS` lädt auch die Sektion
  `sounds` (samt Alias); bis 2026.54 blieb sie still liegen.
* Neu `LIGHT_FREE`, `MODEL_ANIMS_FREE`, `GUI_MENU_FREE` -- die drei Arten mit
  Handle, die noch keinen Freigeber hatten.
* `MODEL_LOAD_ANIMS` mit einer Datei, die es nicht gibt, meldet „Datei
  … nicht gefunden“ statt „enthaelt keine Animationen“.
* Ein Wert-Objekt (`JSON_HANDLE`, `SPRITE` …) an einem Handle-Parameter
  meldet „Argument n erwartet ein NET_LISTENER-Handle, erhalten JSON_HANDLE“
  (vorher „erwartet INTEGER“); die JSON-Befehle sagen „erwartet ein
  JSON_HANDLE (aus JSON_PARSE), erhalten STRING“.
* `PHYS2D_BODY_*` und `PHYS3D_*` nennen in der Meldung den neuen Namen
  `PHYS2D_BODY_FREE`/`PHYS3D_BODY_FREE` statt `PHYS2D_REMOVE`.
* **Dateien lesen über einen Weg.** `MIDI_FILE_LOAD`, `SMTP_ATTACH`,
  `PDF_FONT_LOAD`, `HTTPD_SEND_FILE`, `GUI_LOAD`, `GUI_STYLESHEET_LOAD`,
  `VIDEO_LOAD` und `DB_OPEN` (SQLite-Datei) finden eine Datei wie
  `FILE_EXISTS` -- auch `../assets/x` im exportierten Bündel; bis 2026.54
  brachen sie dort ab. `TILED_LOAD`, `GUI_LOAD`, `GUI_STYLESHEET_LOAD`, die
  Manifeste von `LOAD_ASSETS`/`ATLAS_LOAD` und `SPELL_LOAD` lesen wie
  `JSON_LOAD` (ein BOM vorn stört nicht mehr).
* Eine fehlende Datei meldet sich überall „`NAME: Datei 'x' nicht gefunden
  (gesucht relativ zu …)`“ (ein Verzeichnis: „Verzeichnis 'x' nicht
  gefunden“) -- vorher neun Wortlaute, bei `ZIP_*` ohne Befehlsnamen, bei
  `FILE_SIZE`/`GUI_LOAD` ohne Pfad, bei `TILED_LOAD` „Datei nicht gefunden:
  x“, bei `WINDOW_OPEN` „(Pfad relativ zum laufenden Programm)“. Andere
  Lesefehler: „`NAME: 'x': <Grund des Systems>`“. Die Meldungen der `ZIP_*`
  beginnen mit dem Befehl.
* Der Sprachserver übersteht eine URI mit einer kaputten Prozent-Folge vor
  einem Umlaut (`%aÄ`); bis 2026.54 beendete sie `dhrt lsp`.

## Neu

* `GUI_TREE_COUNT`, `GUI_TREE_SET_LABEL`, `GUI_TREE_REMOVE`,
  `GUI_TREE_EXPANDED`; `GUI_GET_COLOR` kennt „hover“ und „pressed“.
* `CHAR_UPDATE(c, map, layer, dt)`, `CHAR_SET_COYOTE_MS`,
  `CHAR_SET_JUMP_BUFFER_MS`.
* `_FREE`/`_CLOSE`-Namen: `AUDIO_CLOCK/EMITTER/LISTENER/MOD_FREE`,
  `GUI_WIDGET_FREE`, `GUI_WINDOW_FREE`, `PHYS2D/3D_BODY_FREE`, `BT_CLOSE`,
  `MQTT_CLOSE`.
* `ARC_DEG`, `PHYS2D_BODY_ANGLE_DEG`, `GUI_TEXTAREA_GET_VIEW`,
  `AUDIO_SET_PAN`/`_SLIDE` (Skala -1..1), `AUDIO_PLAY_VOICE`,
  `AUDIO_VOICE_COUNT`, `AUDIO_AUTOPAN_MS`, `BT_SCAN_MS`,
  `SAMPLE_SET_LOOP_TIME`; `AUDIO_SFX` mit Parameternamen `attack_ms`,
  `sustain_ms`, `decay_ms`, `vib_depth`, `vib_speed` (die alten gelten).
* Regeln 10 bis 12 in `docs/builtins-namen.md`: Winkel, Rechtecke und
  Strahlen, Zählen ab 0 oder 1.
* Bytes für Geräte und Netz: `SERIAL_WRITE_BYTES`/`_READ_BYTES`,
  `USB_WRITE_BYTES`/`_READ_BYTES`, `BT_WRITE_BYTES`/`_READ_BYTES` (BUFFER oder
  Feld aus Zahlen), `HTTPD_BODY_BYTES`; `MQTT_PUBLISH` und `HTTPD_SEND`
  nehmen einen BUFFER.
* Gerätelisten als ARRAY OF STRING: `SERIAL_DEVICES`, `USB_DEVICES` (mit dem
  HID-Pfad für `USB_OPEN_PATH`), `MIDI_IN_DEVICES`, `MIDI_OUT_DEVICES`,
  `WIFI_NETWORKS`; `BT_SCAN_MS` liefert ein Feld.
* Abfragen der gui-Einstellungen für jede Art: `GUI_LISTBOX_GET`,
  `GUI_TREE_GET`, `GUI_ACCORDION_GET`, `GUI_WIZARD_GET`, `GUI_TABCONTROL_GET`,
  `GUI_SLIDER_GET`, `GUI_DROPDOWN_GET`, `GUI_PROGRESS_GET`, `GUI_LAYOUT_GET`,
  `GUI_LABEL_GET`, `GUI_TEXTAREA_GET`, `GUI_RICHTEXT_GET`,
  `GUI_COLORPICKER_GET`, `GUI_DATEPICKER_GET`, `GUI_TIMEPICKER_GET`,
  `GUI_FILETREE_GET`; Platzhalter in einer Form für alle Arten
  (`GUI_TEXTINPUT_PLACEHOLDER`, `GUI_TEXTAREA_PLACEHOLDER`/`$`,
  `GUI_DROPDOWN_PLACEHOLDER$`, `GUI_TREE_PLACEHOLDER$`,
  `GUI_TABLE_PLACEHOLDER$`); `GUI_GET_MOTION_MODE$`.
* Neue Namen nach `docs/builtins-namen.md` (die alten bleiben): der Bereich
  vorn (`GUI_WINDOW_SET_TITLE`, `GUI_MENU_SET_ENABLED`, `CHAR_GET_X` …),
  Setzen heißt SET (`AUDIO_SET_PITCH`, `TEXT_SET_SIZE`, `MOUSE_SET_LOCK`,
  `SPI_SET_SPEED`, `TRAY_SET_MENU` …), Zählen heißt COUNT (`JSON_COUNT`,
  `XML_NAME_COUNT`, `ASTAR_PATH_COUNT`, `AUDIO_CHANNEL_COUNT`,
  `TILED_GID_COUNT`), dazu `SPRITE_DONE`, `MQTT_NEXT`, `MQTT_MESSAGE$`,
  `MQTT_TOPIC$`, `SAMPLE_DURATION`, `SAVE_GET_KEYS`, `PHYS3D_WORLD` (Typ).
* Tasten: `KEY_NUM_LOCK`, `KEY_SCROLL_LOCK`, `KEY_PRINT_SCREEN`, `KEY_PAUSE`
  (bis 2026.53 ohne Code), Zweitnamen `KEY_LEFT_SHIFT` …, `KEY_KP_0` …,
  `KEY_PAGE_UP`/`_DOWN`, `KEY_CAPS_LOCK`.
* `CAMERA3D_UPDATE` nimmt den Modus als Wort: "free"/"frei",
  "orbital"/"umkreisend", "first_person"/"ego", "third_person"/"verfolger",
  "custom"/"eigen".
