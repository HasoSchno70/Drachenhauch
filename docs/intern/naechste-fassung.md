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
* „Gibt es in diesem Bau nicht“ hat überall den einen Satz („`NAME: gibt es in
  dieser Laufzeit nicht (ohne datenbank gebaut)`“), auch bei `GUI_FORM_LOAD`/
  `_SAVE`, `FIRMATA_PORTS`/`_OPEN` (seriell), `MODBUS_RTU`, `TRAY_*`, `DB_OPEN`
  mit PostgreSQL/MySQL, `CLIPBOARD_SET_IMAGE`/`_FILES`, eingebauten Schriften,
  `PDF_IMAGE`/`PDF_PREVIEW` -- und er kommt vor jeder Argumentprüfung. Bis
  2026.54 hatten sie sieben eigene Sätze, die `dhrt --fehlende` nicht kannte:
  der schlanke Export gab etwa ein Programm mit `GUI_FORM_LOAD` in
  `dhrt-spiel` (ohne Datenbank), und es brach erst dort ab.
* Der Sprachserver übersteht eine URI mit einer kaputten Prozent-Folge vor
  einem Umlaut (`%aÄ`); bis 2026.54 beendete sie `dhrt lsp`.
* **Zeit nach einer Regel (Regel 9).** Ein Parameter in ms (`ms`, `…_ms`)
  nimmt eine Zahl >= 0, auch mit Komma: `TWEEN_NEW(0, 1, 16.6)`,
  `TIMER_AFTER(0.5, …)` und `COOLDOWN(n, 1.5)` gehen (bis 2026.54 ein
  Fehler), `CAMERA_SHAKE(5, 0.9)`, `GUI_ANIMATE`, die Audio-Fades,
  `AUDIO_NOTE` und `AUDIO_SOUND_NEW` rechnen mit 0.9 statt abzuschneiden. Ein
  negativer Wert meldet sich überall „`NAME: eine Dauer in ms ist eine Zahl
  >= 0 (Arg n), erhalten -1`“ (vorher „fade_in_ms muss >= 0 sein“, „dauer_ms
  muss …“, „TWEEN: …“). In Meldungen heißen die Parameter wie im Index
  (`duration_ms`, `strength`); `TWEEN_NEW` meldet sich als `TWEEN_NEW:`.
* `SPRITE_UPDATE`, `PARTICLE_UPDATE`, `ANIM_FSM_UPDATE` und
  `PARTICLE_SET_LIFETIME` rechnen mit der ms-Zahl, wie sie ist -- bis 2026.54
  auf ganze ms gerundet (300 Bilder je Sekunde: 3,33 ms wurden 3, die
  Animation lief 10 % zu langsam).
* Der Bild-Schritt in Sekunden hat eine Grenze für alle (`PHYS2D_STEP`,
  `PHYS3D_STEP`, `CHAR_UPDATE`, `CHART_UPDATE` und die neuen `…_STEP`): ab 1
  ist er ein Fehler („dt 16 ist in Sekunden gemeint“), außer es ist genau
  das zuletzt gelieferte `DELTA()` (ein Bild, das hing). Bis 2026.54 meldete
  die Physik ab 1.0, die Figur erst über 1.0, `CHART_UPDATE(c, 16)` lief
  still 16 Sekunden in einem Bild.
* **Fristen:** `-1` heißt überall ohne Frist, `0` beim Lesen eines Stroms
  „nicht warten“ (`NET_SET_TIMEOUT`, `USB_READ`), bei einer Anfrage ist 0 ein
  Fehler (`HTTP_SET_TIMEOUT`, `SMTP_TIMEOUT`, `MODBUS_TIMEOUT`,
  `SERIAL_SET_TIMEOUT`, `MQTT_FLUSH`). Bis 2026.54 hatte jedes Modul eine
  eigene Regel: `SERIAL_SET_TIMEOUT` klemmte still, `MQTT_FLUSH` nahm
  negative Werte als 0, `MODBUS_TIMEOUT` lehnte alles außerhalb 10..60000 ab.
  `USB_READ` braucht die Frist nicht mehr (Vorgabe 1000 wie bei
  `USB_READ_BYTES`).
* Der **Aufbau** jeder Verbindung (NET, WebSocket, MQTT, SMTP, Modbus,
  Firmata, PostgreSQL/MySQL) wartet höchstens `NET_SET_CONNECT_TIMEOUT`
  (Vorgabe 5000 ms). Bis 2026.54 war er fest: 5 s, bei Modbus 3 s, bei der
  Datenbank 10 s.
* **Deckkraft 0..1 überall.** `IMAGE_FILL_RECT`/`_ELLIPSE`/`_ROUNDRECT`/
  `_POLY`, `IMAGE_FRAME`, `IMAGE_RING`, `IMAGE_POLYLINE`, `IMAGE_GRADIENT`
  und `GUI_TEXTAREA_BACKGROUND` nehmen die Deckkraft als Anteil 0..1 wie
  `PDF_OPACITY` (bis 2026.54 0..255 -- `IMAGE_FILL_RECT(…, 0.5)` stanzte
  still ein Loch). Ein Wert über 1 ist ein Fehler mit dem Hinweis „ein Wert
  0..255 geteilt durch 255“. `WINDOW_OPACITY`, `IMAGE_ALPHA_CROP`, die
  Deckkraft im Diagramm und in der Stildatei klemmten still und melden jetzt.
  Der Glanz der Stildatei ist 0..1 oder in Prozent (`glanz: 30%`; vorher
  0..100).
* `GUI_SOUND(name, volume)` zählt die Lautstärke 0..1 wie alle Ton-Befehle
  (bis 2026.54 Prozent, Vorgabe 100).
* `IMAGE_TINT` und `UI_THEME_SET` nehmen eine Farbe mit Deckkraft wie
  `SPRITE_TINT`; `PDF_COLOR` mit Deckkraft ist ein Fehler (vorher fiel sie
  still weg -- die setzt `PDF_OPACITY`).
* `COLOR_LERP` mischt die Deckkraft mit wie die gui und das Diagramm (bis
  2026.54 fiel sie weg: zwei halb durchsichtige Farben ergaben eine
  deckende; das Diagramm behielt die der ersten Farbe).
* `IMAGE_ROTATE` dreht um ganze Grad; ein Rest ist ein Fehler (vorher fiel
  er still weg: 12.5 drehte um 12).
* Die Stildatei liest jede Dauer gleich: `200`, `200ms` oder `0.2s` -- auch
  bei `uebergang` und `gleiten` (bis 2026.54 war `0.2s` dort ein Fehler).
  Bei `animation` ist eine nackte Zahl ein Fehler; eine Anzahl schreibt man
  `3x` (vorher lief `animation: puls 600` 600-mal).
* `GUI_INFOBAR_BUTTON_RECT(win, -1)` ist das Kreuz wie bei
  `GUI_INFOBAR_ANSWER` (bis 2026.54 war es 0).
* `WINDOW_SET_WAIT_EVENTS`/`WINDOW_GET_WAIT_EVENTS` (neu in 2026.54 als
  Zweitnamen) zählen ms; `WINDOW_WAIT_EVENTS` bleibt bei Sekunden.
* Parameternamen nach Regel 10 und englisch: die Winkel heißen `angle_deg`,
  `angle_rad`, `fovy_deg`, `fovy_rad`, `yaw_deg`, `pitch_rad` … (`DRAWIMAGE`,
  `TEXTROT`, `BOXROT`, `NGON`, `BILLBOARD_EX`, `PDF_TEXT`, `IMAGE_ROTATE`,
  `CAMERA3D`, `CAMERA_ORBIT`, `CAMERA3D_MOVE`, `MAT4_PERSPECTIVE`,
  `MAT4_ROTATE_*`, `QUAT_FROM_*`, `VEC2_FROM_ANGLE`, `FIRMATA_SERVO_WRITE`),
  `IMAGE_DRAW_IMAGE(…, qw, qh)`, `IMAGE_CLEAR(…, w, h)`,
  `MIDI_FILE_ADD_EVENT(…, beat, …)`. Die alten Namen gelten weiter, aber nur
  bei ihrem Befehl.
* **Zweitnamen für Parameter je Befehl:** ein langer Name landet nicht mehr
  still auf einem kurzen Parameter mit anderer Rolle -- `RGB(result: 255)`,
  `HSV(handle: 120)` und `HSV(…, volume: 1)` sind Fehler („kein Parameter
  …“); bis 2026.54 setzten sie `r`, `h` bzw. `v`. Die kurzen alten Namen
  (`h:` für `handle`, `c:` für `conn`, `p:` für `path` …) gelten weiter.
* Die gui-Metrik `caret_period` (Sechzigstelsekunden) heißt `caret_period_ms`
  und zählt ms; der alte Name rechnet um. In der Liste der Metriken steht nur
  der neue.
* **Meldungen mit dem gerufenen Befehl vorn (Regel 13).** Ein Typfehler
  nennt die Stelle: „`MID$: erwartet INTEGER (Arg 2), erhalten STRING`“ --
  bis 2026.54 ließen rund 830 Prüfungen der Kernbefehle sie weg, 24 Feld-
  und MAP-Befehle auch, was kam („`ARRAY_PUSH: erwartet ARRAY`“). Ein
  kaputtes Muster heißt „`REGEX_TEST: ungueltiges Muster '(' -- unclosed
  group`“ (vorher „Ungueltige Regex '^(?:()$': regex parse error: …“ über
  drei Zeilen). HTTP meldet „`HTTP_GET: HTTP 404 Not Found - url`“ bzw.
  „`HTTP_GET: <url>: Connection Failed -- keine Verbindung …`“ (vorher
  „HTTP-Fehler: …“ und „HTTP 404 …“ ohne Befehl). Szenen: „`SCENE_SET_INT:
  keine Szene offen -- erst SCENE_PUSH oder SCENE_SWITCH`“ (vorher
  „Scene-Stack ist leer“). Meldungen, die mit dem Modul begannen (`USB:`,
  `WIFI:`, `BT:`, `WEBCAM:`, `FIRMATA:`, `MIDI:`, `SPRITE:`, `ANIM_FSM:` …),
  nennen den Befehl; `MIDI_NOTE_ON` & Co. sagen nicht mehr `MIDI_SEND:`,
  `ASTAR_PATH_X` nicht `ASTAR_PATH:`, `ECS_GET_OR_INT` nicht `ECS_GET_OR:`.
  Die m3d-Helfer schreiben „erwartet“ klein. Wer im `CATCH` den Text
  vergleicht, prüft nach.
* Schalter nehmen überall BOOLEAN oder Zahl: `XLSX_BOLD`, `XLSX_BOLD_ROW`,
  `MQTT_WILL` (retain 1.0), `VIDEO_LOOP`, `GUI_SLIDER_SET(…, "einrasten",
  TRUE)`, `GUI_DOCK_SET`. „An“ heißt in jeder gui-Art „nicht 0“ -- bis 2026.54
  war 0.5 bei Akkordeon, Assistent, Tabelle und Farbwähler aus, sonst an.
* **Werte außerhalb des Bereichs melden sich** statt still geklemmt zu
  werden: `HSV` (s, v 0..1; der Farbton läuft weiter im Kreis), `FBM`/`FBM3`
  (1..12 Oktaven), `NUMFMT$` (0..15 Stellen), `REPEAT$`/`SPACE$` (negativ),
  `CHAR_SET_MOVE_SPEED`/`_MAX_FALL`/`_COYOTE_TIME`/`_JUMP_BUFFER` (negativ),
  `CHAR_SET_VARIABLE_JUMP_CUT` (0..1), `GUI_DATEPICKER_SET("wochenbeginn")`,
  `GUI_TEXTAREA_SET("tabbreite")`, `GUI_TABLE_SET("zeilenhoehe",
  "kopfhoehe", "feste_spalten")`.
* **Kaputte Daten melden sich:** `URL_DECODE("50%zz")` ist ein Fehler (vorher
  blieb `%zz` stehen); `CSV_PARSE`/`CSV_LOAD` mit einer Anführung, die nicht
  schließt, melden die Zeile (vorher las es still bis zum Ende, der Rest der
  Datei landete in einem Feld). `VAL` und INI bleiben nachsichtig.
* **Senden über eine Verbindung, die abriss,** ist bei `SERIAL_WRITE`,
  `SERIAL_WRITE_BYTES`, `USB_WRITE` und `USB_WRITE_BYTES` kein Fehler mehr:
  sie liefern 0 Bytes wie `NET_SEND`.
* **USB und Bluetooth nehmen Text als UTF-8** wie alle anderen (bis 2026.54
  latin-1): `USB_WRITE(dev, CHR$(200))` schickt zwei Bytes; einzelne Bytes
  gehen mit `USB_WRITE_BYTES`/`BT_WRITE_BYTES`. `USB_READ` und `BT_READ`
  melden Bytes, die kein UTF-8 sind („… -- USB_READ_BYTES liefert sie roh“),
  statt sie als latin-1-Zeichen zu liefern.
* `CSV_SAVE` und `INI_SAVE` nehmen auch das Ding zuerst (`CSV_SAVE(tabelle,
  pfad)`); `FILE_READ_LINES` und `FILE_WRITE` nehmen auch ein offenes
  FILE-Handle. `CSV_SAVE` mit einem Feld aus Feldern (`[["a", "b"], ["c",
  "d"]]`) schreibt eine Zeile je Feld -- vorher stand „<ARRAY[2] OF
  STRING>“ in jeder Zelle.

* **Meldungen nach einer Form (Bericht 2, D1-D7).** Die Kopfzeile eines
  Laufzeitfehlers nennt den Ort vorn wie jede andere: „`spiel.dh:12:
  Laufzeitfehler: …`“ (englisch „`Runtime error`“) -- bis 2026.54
  „Laufzeitfehler in spiel.dh:12: …“. Operatoren melden „`Operator '-':
  erwartet Zahlen, erhalten STRING und INTEGER`“ und „`Operator 'BAND':
  erwartet INTEGER, erhalten FLOAT und INTEGER`“ (vorher drei Formen, `BAND`
  und `BNOT` ohne Doppelpunkt). Ein Index außerhalb heißt überall „`Index 5
  ausserhalb [0..1]`“, bei einem leeren Ding „`Index 0 gibt es nicht
  (leer)`“ (`XML_CHILD` nannte „(0..1)“ mit der Länge, JSON „liegt
  ausserhalb (Laenge 2)“, Struct-Felder „liegt ausserhalb 0..1“). Ports:
  „`Port 0 liegt ausserhalb 1..65535 -- 0 (das System waehlt) geht nur beim
  Lauschen`“ in allen Modulen; Port 0 beim Verbinden ist überall ein Fehler,
  `HTTPD_START(70000)` meldet deutsch. Tupel entpacken: „`Tupel entpacken:
  rechts steht kein TUPLE, sondern INTEGER`“ (vorher „UNPACK_TUPLE: …“).
* **Die Argumentzahl hat einen Wortlaut:** „`CSV_LOAD: erwartet 1 bis 3
  Argumente, erhalten 4`“, „`DELTA: erwartet keine Argumente, erhalten 1`“ --
  auch bei eigenen Funktionen, die mit ihrem geschriebenen Namen melden wie
  ein Builtin: „`Rechne: Parameter 'x' ist doppelt belegt`“, „`Rechne: nach
  einem benannten Argument muessen alle weiteren benannt sein (name: wert)`“,
  „`Rechne: erwartet 1 Argument(e), erhalten 0`“ (bis 2026.54 „rechne:“
  klein beim Übersetzen, „RECHNE:“ zur Laufzeit, „zu viele Argumente (max
  1)“, „positional Argument nach Named-Arg“). Ein Komma in einer Vorgabe
  (`separator$ = ","`) zählt nicht mehr als Parameter: `CSV_LOAD` mit vier
  Argumenten ist jetzt ein Fehler beim Übersetzen, er ging still durch.
* **Englisch:** jede Meldung hat eine englische Vorlage (bis 2026.54 kamen
  rund 90 deutsch an); `dhrt test`, `fmt`, `paket`, `aufnehmen`, `doku` und
  die Hilfe sprechen englisch, „Verwendung:“ heißt „Aufruf:“. Ein
  `THROW`-Text gehört dem Programm und wird nicht mehr übersetzt
  (`THROW "Kunde: erwartet Zahl"` kam als „Kunde: expected a number“ an).
  Die Wochentage in `ZEIT_FORMAT$` folgen der Sprache (englisch „Thursday
  Th“, bis 2026.54 fest deutsch); `GUI_DIALOG(…, "janein")` und
  `GUI_PROMPT` beschriften Ja/Nein/Abbrechen in der Sprache der Laufzeit,
  `"yesno"` geht als Zweitwort. Bei `IMPORT "json" AS j` nennen Meldungen
  die Aufrufform mit dem Zweitnamen („-- Aufruf: J_PARSE(s: STRING)“).
* Der Parameter von `EURO$`, `GELD_AUS_CENT` und `MONEY_FROM_CENTS` heißt
  `cents` (benannt: `EURO$(cents: 1999)`); `cent:` gilt weiter.
* **Optionswörter nach einer Regel (Regel 14, Bericht 2, E2).** Getter
  liefern das englische Wort: `GUI_GET_ALIGN$` „left/center/right“ (vorher
  „links/mitte/rechts“), `GUI_BUTTON_GET_VARIANT$` „default/primary/
  success/warning/danger/outline/flat/link“, `GUI_GET_SHAPE$`
  „rectangle/pill/circle/diamond/image“, `GUI_IMAGE_MODE_GET`
  „stretch/fit/fill/center/tile“, `GUI_GET_MOTION_MODE$` „on/off“,
  `MOUSE_CURSOR_GET$`/`GUI_GET_CURSOR$` „wait/progress/help/copy/pencil/
  picker“, `TEXT_GET_STYLE$`/`GUI_GET_FONT_STYLE$` „bold+italic“,
  `GUI_SOUND_LOG$` „click/pop/error/success“, `DRAG_OUT_FILES`/
  `DRAG_OUT_TEXT` „copy/move/link“. Wer im Programm mit dem deutschen Wort
  vergleicht, stellt um. Eingaben gelten in beiden Sprachen, ohne
  Groß/klein und Leerraum: `CHART_THEME(c, "dark")`, `PDF_FONT(p,
  "sans-bold", 12)`, `GUI_SOUND("click")`, `GUI_BURST(…, "sparks")`,
  `TEXT_VISUAL$(s, "right")`, `GUI_THEME_PRESET("dunkel")`,
  `UI_THEME_PRESET("hell")`, `BLEND_MODE("addieren")`,
  `PARTICLE_SET_MODE(ps, "kreis")`, `GUI_THEME_SET("Accent", …)`,
  `GUI_METRIC_GET("PAD")`, `UI_THEME_GET`/`UI_METRIC_*`, Widget-Arten in
  der Stildatei (`Button { … }`). `GUI_STATUSBAR_ADD` nimmt „zentriert“,
  `GUI_SET_ALIGN(w, "")` setzt die Vorgabe zurück. Ein unbekanntes Wort
  meldet die Liste; `GUI_SET_ANCHOR(k, "oben")` ist ein Fehler (vorher
  still unten).
* **gui nach einer Form (Bericht 2, F1-F9).** Die `.dhform`/`GUI_TO_JSON`
  schreibt jede Einstellung der Tafeln, die von der Vorgabe abweicht, unter
  `"einstellungen"` und liest sie über dieselben Setter zurück -- bis
  2026.54 gingen 9 von 11 Einstellungen des Textbereichs, Deckkraft,
  Wochenbeginn, Zeitschritt, Codefarben, `GUI_SET_ROUND` und
  `GUI_SET_CURSOR` beim Sichern verloren. Bild- und Font-Handles stehen
  nicht mehr in der Datei (sie gelten nur in einem Lauf). `GUI_CHANGED`
  meldet auch Haken und Mehrfachauswahl in Liste und Baum, das Umklappen im
  Akkordeon und gewählte Tabellenzeilen. `GUI_GET_TEXT$` liefert bei
  `GUI_RICHTEXT` den Text (vorher `""`). Ein Index außerhalb meldet sich in
  einer Form („`GUI_LISTBOX_ITEM: Eintrag 4 ausserhalb [0..3]`“, vorher
  fünf Wortlaute); `GUI_LISTBOX/DROPDOWN/TABLE/TREE_SET_SELECTED` nehmen -1
  für keins und melden sonst einen Index außerhalb (vorher still -1),
  `GUI_TABCONTROL_TITLE$` und `GUI_TABLE_IS_SELECTED` melden ihn (vorher
  `""`/FALSE). `GUI_SET_FONT`/`GUI_SET_IMAGE` mit einem Handle, das es nicht
  gibt, sind ein Fehler. `GUI_WINDOW_GLOW_SET` meldet `breite`, `staerke`
  und `pause` außerhalb (vorher still geklemmt); `GUI_DOCK_SET` und
  `GUI_WINDOW_GLOW_SET` melden unbekannte Schlüssel mit der Liste beider
  Sprachen. Mit „weniger Bewegung“ stehen Fortschrittsband, Kreisel und
  Fensterglanz still; Hilfetext und Inspektor weichen an der Grenze ihres
  Fensters aus. Die Doku sagt jetzt, welche Lagen ab dem Fenster zählen
  (`GUI_GET_X`) und welche ab dem Schirm (`*_ITEM_RECT`, `GUI_CANVAS_X`,
  `GUI_TEXTAREA_CARET_XY`); Pixel nehmen `GUI_HIT_TEST`, `GUI_WINDOW_AT`
  und `GUI_TEXTAREA_POS_AT`.
* **Ein Weg statt zweier (Bericht 2, G3-G6).** Umgebungs-Schalter folgen
  einer Regel: an, wenn gesetzt und nicht leer, `0`, `false`, `no`, `off`,
  `nein` oder `aus` -- `DHRT_NO_WINDOW=0`, `DHRT_NO_AUDIO=0`,
  `DHRT_INSPECTOR=0` sind jetzt aus, `DHRT_JIT=off`/`0` schaltet den
  Maschinencode ab, `DHRT_GUI_STATE=ja` an. Relative Pfade aus der Umgebung
  (`DHRT_SCREENSHOT`, `DHRT_CONTACT`, `DHRT_GUI_STATE_FILE`, `DHRT_OPEN_LOG`)
  gelten vom Startort wie `DHRT_RECORD`/`DHRT_PLAYBACK` (vorher vom Ordner
  der Quelle); `dhrt bild` legt ein relatives Ziel weiter neben die Quelle.
  `DH_IDE_BEISPIELE` heißt `DHRT_IDE_EXAMPLES`, `DHRT_CLIPBOARD` nimmt auch
  `private`. Der Datums-Wähler liest wie `ZEIT_PARSE` (`"2026-8-3"` geht).
  Kopfzeilen-Namen sind überall ein Token nach RFC 9110 (`HTTPD_SET_HEADER`
  nimmt jetzt auch `.`, `HTTP_SET_HEADER` lehnt Leerzeichen ab), Meldungen
  mit dem Befehl vorn. `MQTT_TLS_CA` (neuer Name `NET_SET_TLS_CA`) gilt auch
  für `WS_CONNECT` und HTTP. Das Rauschen des Tons folgt `RANDOMIZE`.
  `DHRT_SYSTEM_ACCENT` nimmt `#F80`. `SPEAK` liest auch
  WAVE_FORMAT_EXTENSIBLE.
* Im Index heißt eine Zahl `NUMBER` (vorher „Zahl“ an 138 Stellen) -- nur
  Hover und Vervollständigung sehen es.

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
* Zeit in Sekunden wie `DELTA()`: `SPRITE_STEP`, `PARTICLE_STEP`,
  `ANIM_FSM_STEP`; in ms: `AUDIO_RECORD_START_MS`, `MIC_RECORD_START_MS`,
  `JOYSTICK_RUMBLE_MS`, im Diagramm `animation_ms`/`hover_tempo_ms`;
  `AUDIO_SOUND_DURATION` (Länge eines Klangs in Sekunden);
  `NET_SET_CONNECT_TIMEOUT`/`NET_GET_CONNECT_TIMEOUT`.
* `MIDI_FILE_ADD_EVENT(…, channel)`: der Kanal 1..16 wie `MIDI_FILE_EVENT`
  ihn liefert, `status` dann ohne Kanal.
* Lesen mit Vorgabe: `JSON_GET_INT_OR`, `JSON_GET_FLOAT_OR`,
  `JSON_GET_STRING_OR`, `JSON_GET_BOOL_OR`; neue Namen `ECS_GET_INT_OR` …
  für `ECS_GET_OR_INT` … (Regel 13: `<BEREICH>_GET_<TYP>_OR`).
* Listen als ARRAY OF STRING: `FIRMATA_DEVICES`, `WIFI_PROFILE_NAMES`,
  `BT_SERVICE_UUIDS`, `BT_CHARACTERISTIC_UUIDS`, `GUI_PALETTE_ENTRIES`.
* Regel 13 in `docs/builtins-namen.md`: Fehlerformen (Meldungen, kaputte
  Daten, Bereiche, Senden, Text als Bytes, Lesen mit Vorgabe, Speichern,
  Dateien, Listen).
* Halbe Familien vervollständigt (Regel 1/2, die alten Namen bleiben):
  `WINDOW_SET_ICON`, `WINDOW_SET_MIN_SIZE`, `WINDOW_SET_MAX_SIZE`,
  `WINDOW_SET_OPACITY`, `WINDOW_SET_RESIZABLE`, `WINDOW_SET_TOPMOST`,
  `WINDOW_SET_UNDECORATED`, `GUI_WINDOW_SET_RESIZABLE`/`_CLOSABLE`/`_MODAL`/
  `_ZOOM`, `TEXT_SET_STYLE`, `TEXT_SET_SPACING`, `MOUSE_SET_CURSOR`/
  `_OFFSET`/`_SCALE`, `GUI_MENU_SET_TEXT`/`_ICON`/`_SHORTCUT`,
  `GUI_LISTBOX_SET_COLOR`/`_ICON`/`_TIP`, `AUDIO_SET_CHANNEL_COUNT`,
  `PDF_SET_COLOR`/`_FONT`/`_OPACITY`, `GUI_GET_SCALE`, `GUI_GET_FONT`,
  `MOUSE_GET_CURSOR$`, `LIGHTING_ENABLE`; Freigeben heißt `_FREE`:
  `PDF_FREE`, `XLSX_FREE`, `SMTP_FREE`, `DB_RESULT_FREE`, Schließen `_CLOSE`:
  `HTTPD_CLOSE`, `WS_SERVER_CLOSE`; das Ding vor dem Verb:
  `TILED_LAYER_REMOVE`, `TILED_OBJECT_REMOVE`, `TILED_LAYER_MOVE`,
  `NET_LISTENER_CLOSE`; mit Bereich: `WINDOW_GET_TIME`, `SPEAK_IS_ACTIVE`,
  `GESTURE_GET$`, `PRINTER_NAMES`, `RND_INT`. Der Hover von `DIMSIZE`
  empfiehlt `ARRAY_DIM_LEN` (vorher das abgelöste `ARRAY_DIM_SIZE`).
* Abfragen zu den Settern (Bericht 2, F7): `GUI_GET_WIDGET_FONT`,
  `GUI_GET_IMAGE`, `GUI_GET_TAB`, `GUI_TOOLBAR_GET_ICON`/`_SYMBOL$`/
  `_TEXT$`/`_TIP$`, `GUI_MENU_GET_TEXT$`/`_SHORTCUT$`/`_SYMBOL$`/`_ICON`,
  `GUI_ACCORDION_GET_HEIGHT`, `GUI_IS_DRAGGABLE`, `GUI_WINDOW_GET_TITLE$`,
  `GUI_WINDOW_IS_MOVABLE`/`_CLOSABLE`/`_RESIZABLE`/`_MODAL`,
  `GUI_WINDOW_GET_MIN_W`/`_MIN_H`/`_MAX_W`/`_MAX_H`,
  `GUI_WINDOW_GET_DEFAULT`/`_CANCEL`, `GUI_DOCK_GET`, `GUI_WINDOW_GLOW_GET`,
  `GUI_GET_CONTRAST$`, `GUI_GET_CURSORS`, `GUI_GET_MNEMONICS`.
* `CAMERA3D_UPDATE` nimmt den Modus als Wort: "free"/"frei",
  "orbital"/"umkreisend", "first_person"/"ego", "third_person"/"verfolger",
  "custom"/"eigen".
