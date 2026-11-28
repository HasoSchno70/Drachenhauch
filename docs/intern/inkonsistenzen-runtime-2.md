# Inkonsistenzen in der Runtime `dhrt` -- zweite Runde

Stand 2026-11-28, Code von `main` nach #611 (`759e110b`, gleich dem Zweig
`thema/lesen-verbinden`, `1e115aa4`). Untersucht wurde
`rust/drachenhauch_runtime/src/` (160 Dateien, rund 141 000 Zeilen) mit
`daten/builtin_index.json`, `daten/meldungen.en.txt` und `docs/`.

**Die Frage:** Ist die Runtime nach #609, #610 und #611 „aus einem Guss“?

**Wie geprüft.** Sieben Durchgänge, je einer für Argumente und Fehlerformen,
Meldungen, Handles, Zeit/Einheiten/Koordinaten, Namen und Doku, Struktur und
gui. Gesucht wurde frei, nicht nach der Liste des ersten Berichts. Den ersten
Bericht (`docs/intern/inkonsistenzen-runtime.md`) habe ich erst danach gelesen,
nur zum Abgleich (Abschnitt I).

- **„Lauf“** heißt: mit einem kleinen Programm gegen einen frischen Release-Bau
  dieses Stands nachgestellt (`python rust/build_runtime.py --hardware`,
  `dhrt 2026.53`, `DHRT_SYSTEM_LANG=de`, für Englisch `DHRT_LANG=en`).
- **„Code“** heißt: am Quelltext gelesen, nicht gelaufen.

Die fünf schwersten Befunde habe ich zusätzlich mit eigenen Proben
nachgestellt. Dazu kam ein Werkzeug für die Meldungen: Alle 1870 Literale der
Form `NAME: …` gingen mit gefüllten Platzhaltern unter `DHRT_LANG=en` durch die
echte Übersetzungsgrenze. Am Code wurde nichts geändert.

**Fundstellen** sind relativ zu `rust/drachenhauch_runtime/src/`, sofern nicht
anders angegeben.

**Schwere** wie im ersten Bericht:
- **bricht etwas**: plausibler Code rechnet still falsch, stürzt ab oder
  scheitert.
- **verwirrt**: Nutzer stolpern, es gibt aber einen Ausweg.
- **innen**: nur innen unschön, Gefahr des Auseinanderlaufens.

**Vorschläge** halten `docs/stabilitaet.md` ein: Ein Name bleibt, ein neuer
kommt über `namen.rs` dazu; was still falsch rechnete, darf künftig melden.

**Stand der Umsetzung (2026-11-28).** Alle Befunde A bis H sind umgesetzt,
auf dem Zweig `thema/pruefrunde-2` (je Block ein Commit, von `154c48ed` bis
zum PR). Was sich für Programme ändert, sammelt
`docs/intern/naechste-fassung.md`. Jede neue Prüfung hat eine Gegenprobe
(die eine Stelle verfälscht, der Fall fiel); neue Sammlungen:
`laufzeit/einheiten`, `laufzeit/fehlerformen`, `laufzeit/meldungen_einheitlich`,
`laufzeit/struktur_einheitlich`, `gui/optionswoerter`,
`gui/gui_abfragen_form`; neue Prüfungen in `dhrt pruef`: `handles`,
`meldungen --offen` im Gesamtlauf, Sammelzeilen in `parameter`,
`abdeckung`. Bewusst anders als vorgeschlagen:

- **F2/F3:** Die Lage-Abfragen behalten ihre Bedeutung; die Doku sagt jetzt
  je Befehl, ob er ab dem Fenster (`GUI_GET_X`) oder ab dem Schirm
  (`*_ITEM_RECT`, `GUI_CANVAS_X`, `CARET_XY` -- dorthin legt man Fenster und
  Popups) zählt, und dass `GUI_HIT_TEST`, `GUI_WINDOW_AT` und
  `GUI_TEXTAREA_POS_AT` Pixel nehmen (auch CLAUDE.md). Umbenennen hätte IDE
  und Studio gebrochen, die beide Bezugssysteme richtig nutzen.
- **F5:** `GUI_WIZARD_NEXT/BACK` bleiben wie ein Druck auf den Knopf (mit
  Ereignis) und sind als Ausnahme beschrieben; still setzt
  `GUI_WIZARD_SET_STEP`.
- **E2:** Getter liefern englisch, unabhängig von der Systemsprache; die
  Dateien (`.dhform`, Stildatei) schreiben weiter ihre deutsche Form und
  lesen beide.
- **G3:** Relative Pfade aus der Umgebung gelten vom Startort (wie ein Pfad
  auf der Kommandozeile); `dhrt bild` legt ein relatives Ziel weiter neben die
  Quelle.
- **G5:** Die CA gilt für MQTT, WS und HTTP (`NET_SET_TLS_CA`, alter Name
  `MQTT_TLS_CA`).

**Offen bzw. nicht geprüft:**
- Hardware lief nicht: `MIDI_SEND`-Vorsilbe, USB/BT als UTF-8, `SERIAL_WRITE`/
  `USB_WRITE` mit 0 bei abgerissener Leitung sind nur am Code belegt.
- macOS lief nicht; Linux nur als `cargo check`/`cargo test` in der WSL.
- Die Bücher (docx/epub) sind nicht neu gebaut; das gehört zur nächsten
  Fassung.

**Abschlussläufe (Release-Bau dieses Stands, Windows):**
- `dhrt test tests/pruef` voll: 537 Dateien, 6512 Fälle -- danach zehn Fälle
  der langsamen Sammlungen nachgezogen (neue Wortlaute, Buchcode nach der
  Auswahl-Regel, ein Fehler beim Laden formatierter Textbereiche); diese
  Sammlungen, alle Buch-Sammlungen und `dhrt_check` liefen danach grün. Nicht
  grün auf dieser Maschine, wie vor der Runde: der Zeitvergleich in
  `builtin_familien` am Gegenprobe-Profil und `werkzeug_buch`/shoot (die
  Bildschirmgröße dieser Maschine).
- `cargo test --bin dhrt --no-default-features`: 565 bestanden;
  `cargo test --locked --features "db pg mysql net http smtp pdf physik jit
  ffi webcam"`: 645 bestanden.
- `cargo check` ohne `jit` mit allen übrigen Features (auch Grafik): ohne
  Warnungen.
- Linux (WSL, Ubuntu): `cargo check --locked` ohne Features, mit `db pg mysql
  net http smtp`, mit `wifi`, mit `dialogs` ohne Warnungen (für `dialogs`
  war eine Warnung von `main` mitzunehmen); `cargo test --locked` mit `db pg
  mysql net http smtp pdf physik jit ffi`: 638 bestanden.
- `dhrt pruef`: 0 Befunde.

Nachgezogen: Die dünnen Argument-Aliasse (`need_*_an`, `bi_*`, `need_f`,
`zahl_arg`, `gbool`/`gnum`, `t_*`, `z_*`, `bytes*`) rufen jetzt überall die
gemeinsamen `argument::a_*`; es bleiben nur Helfer mit eigener Regel (`gi` der
gui mit dem Hinweis auf ein noch leeres Widget-Feld, `gwert`, `gs` mit
eigenem Text). Das Wort für die Art eines Optionsworts kommt auch englisch an.

---

## Die Antwort in Kürze

**Nein, noch nicht aus einem Guss.** Deutlich einheitlicher als vor einer Woche
ist sie aber, und zwar dort, wo der erste Bericht einen gemeinsamen Helfer
vorgeschlagen hat **und** dieser Helfer überall eingezogen ist:

- Die Zahl- und Schalterregeln (`argument.rs`) gelten in allen Familien.
- TCP/TLS laufen über `verbinden.rs`/`tls.rs`.
- Es gibt einen WAV-Schreiber, ein Base64 und CSV über `csv.rs`.
- Die Typtafel ist die Quelle für Präprozessor, `handle` und `value`.
- Die Familiennummern stimmen.
- Der geschriebene Name steht in den Builtin-Meldungen.
- Grabsteine sind einheitlich, Laden scheitert laut, doppelt freigeben ist still.
- Die Farbregel und der Farbtext-Leser gibt es je einmal.

Uneinheitlich ist es dort, wo die erste Runde **eine Regel aufgeschrieben**
hat, **die Umsetzung aber nach einer Namensliste oder nur für einen Teil**
lief. Das Muster der zweiten Runde ist: *Regel steht, Abdeckung lückenhaft,
und keine Prüfung fängt die Lücke.*

1. **Handles mit Art:** Die Art hängt am Parameternamen im Index. Rund
   65 Parameter mit Namen wie `s`, `ch`, `tt` oder `field` haben keine Art,
   12 Handle-Arten fehlen in der Typtafel. Dort verwechselt die Runtime still,
   genau wie vorher (A1, A2).
2. **Ein Weg zum Lesen:** `resolve_asset_path`, `text_lesen` und
   `datei_fehler` gibt es. Acht Lader gehen am Pfad-Helfer vorbei, sechs an
   `text_lesen`, und „Datei fehlt“ hat neun Wortlaute (C1, C2).
3. **Eine Feature-Meldung:** `bau::fehlt_meldung` gibt es, daneben stehen sieben
   eigene Sätze, die der schlanke Export nicht erkennt (G1).
4. **Zeit:** Regel 9 steht. Der Bild-Schritt ist bei Sprite, Partikel und
   Animations-FSM weiter in ms, Kommazahlen in ms werden auf vier Arten
   gelesen, Fristen 0/-1 bedeuten je Modul anderes (B1–B4).
5. **gui-Tafeln:** Die Einstellungstafeln sind einheitlich. Die `.dhform`
   schreibt ihre Werte aber nur für einen Teil der Arten, und die
   Lage-Abfragen haben zwei Bezugspunkte (F1, F2).
6. **Prüfwerkzeuge:** `dhrt pruef` meldet 0 Befunde. Dabei übersieht es
   Sammelzeilen im Handbuch, Rückgabetypen, rund 120 deutsch gebliebene
   Meldungen und verwaiste Katalogvorlagen (D1, D2, H1).

Neu entstanden durch die Umsetzung (nicht übersehen, sondern gebaut):

- die rollenblinden Zweitnamen für Parameter (E1),
- die halb umbenannten Setter-Familien (E3),
- zwei neue Namen für `DIMSIZE` (E7),
- `WINDOW_SET_WAIT_EVENTS` als neuer Name mit Sekunden (B3),
- zwei Bild-Schritt-Wächter mit verschiedener Grenze (B2),
- der Test, der `SPLIT$ AS STRING` erzwingt (H2),
- der englische Katalog mit zwei Grammatiken (D7),
- die Handle-Meldungen aus `handle_get` neben `griff` (A4),
- `AUDIO_PUSH`/`POP`/`DEPTH` außerhalb von `vm_ton.rs` (G7).

**Nicht geprüft:** macOS und Linux liefen nicht. Die schlanken Laufzeiten
(`dhrt-mini`, `-spiel`, `-konsole`) dieses Stands wurden nicht gebaut; G1 ist
darum nur am Code belegt. Hardware (seriell, Firmata, USB, BT, MIDI-Port)
lief nicht. Abschnitt J nennt die Grenzen genauer.

---

## Rangliste nach Schwere

Je Zeile ein Befund. Die ersten fünf sind die schwersten: Sie rechnen still
falsch, brechen nach dem Export ab oder lassen den Sprachserver abstürzen.

| # | Befund | Schwere | Abschnitt |
|---|---|---|---|
| 1 | Handle der falschen Art wird an rund 65 Parametern nicht erkannt: `MODEL_FREE` mit einem Bild gibt still Modell 0 frei, `SOUND_PLAY` mit einem Bild spielt Klang 0, `GUI_LABEL_SET` mit einem Fenster trifft Widget 0 | bricht etwas | A1 |
| 2 | Exportierte Programme brechen ab: 8 Lader ohne `resolve_asset_path` (MIDI_FILE_LOAD, GUI_LOAD, VIDEO_LOAD …) und 7 „gibt es in diesem Bau nicht“-Sätze, die `--fehlende`/der schlanke Export nicht erkennen | bricht etwas | C1, G1 |
| 3 | `.dhform`/`GUI_TO_JSON` verliert Einstellungen von Textbereich (9 von 11), Farb-, Datums-, Zeitwähler, Richtext, dazu `GUI_SET_ROUND`/`GUI_SET_CURSOR` | bricht etwas | F1 |
| 4 | gui-Lagen in zwei Bezugssystemen: `_ITEM_RECT`/`ROW_RECT`/`CANVAS_X`/`CARET_XY` sind schirmbezogen, `GUI_GET_X`, Werkzeug- und Statusleiste fensterbezogen. Die Doku sagt bei beiden „logisch wie GUI_GET_X“ | bricht etwas | F2 |
| 5 | Sprachserver stürzt ab: `lsp.rs` hat einen eigenen Prozent-Dekodierer mit genau dem Panic, der in httpd behoben wurde (`%aÄ` in einer URI → exit 101) | bricht etwas | G2 |
| 6 | Bild-Schritt: SPRITE/PARTICLE/ANIM_FSM_UPDATE in ganzen ms (gerundet, bei 300 fps 10 % zu langsam), PHYS/CHAR/CHART in Sekunden; Regel 9 sagt Sekunden | bricht etwas | B1 |
| 7 | Deckkraft in drei Skalen: `IMAGE_FILL_RECT(…, 0.5)` stanzt still ein Loch, `PDF_OPACITY(128)` ist ein Fehler, `WINDOW_OPACITY(200)` geht durch | bricht etwas | B6 |
| 8 | `GUI_CHANGED` verpasst Haken in Listen und Umklappen im Akkordeon, `on_change` meldet sie | bricht etwas | F4 |
| 9 | `GUI_RICHTEXT_SET_TEXT` füllt nur die Quelle, `GUI_GET_TEXT$` liefert den alten Text | bricht etwas | F6 |
| 10 | `RENDERTARGET_BEGIN/DRAW/CLEAR` nehmen interne Ziele der gui an (nie vergebene Nummer) | bricht etwas | A6 |
| 11 | `SAVESCREENSHOT` schweigt bei fehlendem Ordner oder `.gif`, `IMAGE_SAVE` meldet beides | bricht etwas | C6 |
| 12 | `FORMAT$`: `%d` schneidet 2.7 still ab, `%x` lehnt es ab | bricht etwas | C7 |
| 13 | `TILED_TILESET_TILES` liefert bei falschem Index still einen Wert, `TILED_TILESET_IMAGE` meldet | bricht etwas | C8 |
| 14 | Zweitnamen für Parameter mischen Rollen: `RGB(result: 255, …)`, `HSV(handle: 120, …)` laufen still | verwirrt | E1 |
| 15 | 12 Handle-Arten ohne Art (MODEL, FONT, SHADER, RENDERTARGET, PROCESS, TIMER …), 18 Erzeuger ohne `AS <Art>` | verwirrt | A2 |
| 16 | Nie vergebenes Handle freigeben: bei 28 Freigebern still, bei den übrigen ein Fehler (DB_CLOSE(99) still, DB_CLOSE_RESULT(99) Fehler) | verwirrt | A3 |
| 17 | Rund 120 Befehlsmeldungen bleiben im Englischen deutsch; `pruef meldungen --offen` sieht 25 | verwirrt | D1 |
| 18 | „Datei fehlt“ in neun Wortlauten, zweimal ohne Befehl oder ohne Pfad; BOM-Datei liest JSON_LOAD, TILED_LOAD nicht | verwirrt | C2 |
| 19 | Optionswörter: gelieferte Sprache je Modul anders (`GUI_GET_ALIGN$` nach „center“ = „mitte“), einige nur einsprachig (`CHART_THEME("dark")`, `GUI_THEME_PRESET("dunkel")` Fehler) | verwirrt | E2 |
| 20 | Umgebungs-Schalter nach sechs Regeln: `DHRT_NO_WINDOW=0` schaltet AN, `DHRT_NO_AUDIO=0` AUS | verwirrt | G3 |

Knapp dahinter (alle *verwirrt*):
- `SPLIT$ AS STRING` (H2),
- 273 deutsche Typwörter `Zahl` in englischen Meldungen (D5),
- 35 gui-Setter ohne Abfrage (F7),
- Fristen 0/-1 je Modul anders (B4),
- `GUI_TEXTAREA_POS_AT`/`GUI_WINDOW_AT` in Pixeln (F3),
- Sammelzeilen im Handbuch mit falschen Parameternamen (H1),
- Zwei Kalender (G4).

---

## A. Handles

### A1 · Fremde Handle-Art wird an rund 65 Parametern nicht erkannt — *bricht etwas*

- **Wo:** `daten/builtin_index.json`. `handle.rs` prüft nur Parameter, deren
  Signatur eine Art trägt. Die Arten wurden in #611 nach Parameternamen
  eingetragen, darum fehlen:
  - Ton: `SOUND_PLAY/STOP/FREE(s)` samt alter Namen und 17× `AUDIO_*(ch, …)`
    (`AUDIO_SET_VOLUME`, `AUDIO_STOP`, `AUDIO_PAUSE`, `AUDIO_PAN` …), dazu
    `AUDIO_SOUND_MIX(target, source)`.
  - Bild und PDF: `IMAGE_DRAW_IMAGE(target, source)` und
    `PDF_IMAGE(pdf, …)`. Alle anderen `PDF_*` haben `p: PDF`.
  - gui (42 Signaturen): `field` 8×, `tt` 7× (`GUI_TREETABLE_*`), `label` 5×,
    `sl` 4×, `dp` 4×, `pop` 3×, `progress`, `dlg`, `dialog`, `card` je 2×,
    `view`, `radio`, `anchor`.
- **Beleg (Lauf):**
  ```text
  MODEL_FREE(bild)            -> still; danach MODEL_BBOX(modell): "dieses Modell wurde mit MODEL_FREE freigegeben"
  SOUND_PLAY(bild)            -> still (spielt Klang 0)
  SOUND_FREE(bild), AUDIO_SET_VOLUME(bild, 0.5) -> still
  PDF_IMAGE(bild, bild, 0, 0, 10) -> zeichnet still in PDF 0
  GUI_LABEL_SET(fenster, "selectable", 1) -> trifft still die Beschriftung = Widget 0
  GUI_SET_ERROR(fenster, "kaputt") ; GUI_GET_ERROR$(label) -> "kaputt"
  Gegenprobe mit Art: IMAGE_FREE(klang) -> "IMAGE_FREE: Argument 1 erwartet ein IMAGE-Handle, erhalten ein SOUND-Handle"
  ```
  Bild, Klang und Modell haben alle die Nummer 0. Die Verwechslung ist genau
  die, die A4 des ersten Berichts beseitigen sollte.
- **Vorschlag:**
  - Jeden Handle-Parameter mit Art auszeichnen.
  - Eine Prüfung bauen, die nicht nach Namen geht: Ein Parameter ohne Art,
    der in der Laufzeit über einen Handle-Getter (`griff`, `handle_get`,
    `wdg`, `slot` …) läuft, ist ein Befund.

### A2 · Zwölf Handle-Arten tragen keine Art, 18 Erzeuger kein `AS <Art>` — *verwirrt*

- **Wo:**
  - **Arten:** `typtafel.rs:42-84` kennt 36 Arten. Es fehlen: MODEL (auch
    alles aus `MESH_*`), ANIM_SET, FONT, SHADER, RENDERTARGET, LIGHT,
    gui-Menü und -Eintrag, PROCESS, Kindfenster (`WINDOW_OPEN`), Wörterbuch
    (`SPELL_*`), Auftrag (`TASK_`/`SHELL_`/`DB_QUERY_`/`HTTP_*_START`) und
    TIMER.
  - **Erzeuger ohne Art im Index**, obwohl die Doku sie nennt:
    - Grafik und Ton: `GENTEX_RADIAL`, `AUDIO_TONE/SFX/NOTE`, `SPEAK_SOUND`,
      `SAMPLE_FROM_BUFFER`.
    - gui: `GUI_TREETABLE`, `GUI_BUSY`, `GUI_WINDOW_WIDGET`, `GUI_FOCUSED`,
      `GUI_HIT_TEST`, `GUI_LAYOUT_SELECTED`, `GUI_INSPECTOR_SELECTED`,
      `GUI_DIALOG`, `GUI_PROMPT`, `GUI_FONT_DIALOG`, `GUI_POPOVER`, `GUI_LOAD`,
      `GUI_FROM_JSON`, `GUI_WINDOW_AT`.
    - `IMAGE_LOAD_GIF … AS ARRAY OF IMAGE` taggt die Elemente nicht.
  - **FONT steht dreifach im Index:** `LOADFONT_SDF … AS INTEGER`,
    `FONT_LOAD_IMAGE … AS FONT` (FONT ist kein Typ) und `FONT_LOAD(…)` ohne
    Angabe.
- **Beleg (Lauf):** `TYPEOF` liefert INTEGER bei:
  - `MESH_CUBE`, `RENDERTARGET_NEW`, `SHADER_LOAD`, `FONT_LOAD_IMAGE`,
  - `TIMER_AFTER`, `PROCESS_START`, `SPELL_SYSTEM`, `SHELL_START`,
  - `GENTEX_RADIAL` (daneben `GENTEX_COLOR` = IMAGE),
  - `AUDIO_TONE` (daneben `AUDIO_NOISE` = SOUND),
  - `GUI_TREETABLE` (daneben `GUI_TABLE` = GUI_WIDGET),
  - `GUI_POPOVER`, `GUI_HIT_TEST` und das Element `g[0]` aus `IMAGE_LOAD_GIF`.

  Das Musterbeispiel der Handle-Regel in CLAUDE.md, „MODEL_BBOX:
  ungueltiges MODEL-Handle 7“, betrifft genau eine Art ohne Art.
- **Vorschlag:**
  - MODEL, FONT, SHADER, RENDERTARGET, ANIM_SET, PROCESS, TIMER und JOB in
    die Typtafel aufnehmen.
  - Die Rückgaben im Index nachziehen.
  - Prüfung: „Spalte Rückgabe im Handbuch = Index“.

### A3 · „Nie vergebenes Handle freigeben“: bei 28 Freigebern still, sonst Fehler — *verwirrt*

- **Wo:**
  - **Still:**
    - Daten und Netz (`vm_dienste.rs`): `DB_CLOSE` (:47),
      `NET_CLOSE`/`NET_CLOSE_LISTENER`/`NET_UDP_CLOSE` (:176, 177, 213),
      `SMTP_CLOSE` (:445), `XLSX_CLOSE` (:535), `PDF_CLOSE` (:805),
      `HTTPD_STOP` (:852), `MQTT_DISCONNECT`/`MQTT_CLOSE` (:1033), `WS_STOP`
      (:1433), `OSC_CLOSE` (:1488).
    - Geräte (`vm_geraete.rs`): `MIDI_IN/OUT_CLOSE`, `SERIAL_CLOSE`,
      `MODBUS_CLOSE`, `GPIO/I2C/SPI_CLOSE`, `FIRMATA_CLOSE`, `USB_CLOSE`.
    - System: `PROCESS_CLOSE`, `TASK_CANCEL`/`SHELL_CANCEL`
      (`hintergrund.rs:84`), `SPELL_FREE` (`rechtschreibung.rs:171`),
      `TIMER_CANCEL` (`timer.rs:51`).
    - Physik: `PHYS*_REMOVE` (`physics2d.rs:252`).
  - **Fehler:** alle Grafik- und Ton-`_FREE`, `GUI_WIDGET_FREE`,
    `DB_CLOSE_RESULT`, `MIDI_FILE_FREE`, `VIDEO_FREE`, `WEBCAM_CLOSE`,
    `BT_CLOSE`, `WINDOW_CLOSE`, `FILE_CLOSE`.
- **Beleg (Lauf):** Still bleiben `DB_CLOSE(99)`, `PDF_CLOSE(99)`,
  `XLSX_CLOSE(99)`, `NET_CLOSE(99)`, `SMTP_CLOSE(99)`, `PROCESS_CLOSE(99)`,
  `SPELL_FREE(99)`, `TASK_CANCEL(99)`, `TIMER_CANCEL(99)`, `SERIAL_CLOSE(99)`
  und `MIDI_OUT_CLOSE(99)`. Einen Fehler melden dagegen `DB_CLOSE_RESULT(99)`
  („ungueltiges DB_RESULT-Handle 99“), `MIDI_FILE_FREE(99)` und
  `IMAGE_FREE(99)`. Selbst im selben Modul ist es verschieden (DB, MIDI).
- **Vorschlag:** Alle Freigeber über `Vm::schon_frei` und den Getter führen,
  wie `VIDEO_FREE`/`WEBCAM_CLOSE` es schon tun.

### A4 · „Ungültiges Handle“ in rund 25 Wortlauten aus rund 18 Helfern — *verwirrt*

- **Wo:** Nachschlage-Helfer `graphics::griff`, `tex_fehler`, `check_rt`,
  `check_model`, `sample_griff`, `Vm::handle_get(_mut)` (`vm.rs:4522`),
  `db_res`, `slot`, `clock_slot`, `listener_slot`, `mod_slot_mut`,
  `menu_mut`/`item_mut`, `Vm::prozess`, `Fenster::kind`, `rechtschreibung::mit`,
  `Auftraege::fertig`, `phys2d_koerper`/`phys3d_koerper`, `video_z`/`webcam_z`.
- **Beleg (Lauf + Code):**
  - Nur `griff` trennt „gab es nie“ von „wurde mit X_FREE freigegeben“ (die
    Regel aus CLAUDE.md).
  - `handle_get` (26 Aufrufe, Netz und Geräte) sagt für beides
    „ungueltiges/geschlossenes DB_CONN-Handle 0“.
  - Ohne „-Handle“: `… MQTT_HANDLE 99`, `… WEBSOCKET 99`,
    „ungueltiger/geschlossener OSC 99“.
  - Ohne Art: `SOUND_FREE: ungueltiges Handle 99` (`audio.rs:1150`).
  - Deutsche Art-Namen statt Typtafel: „Uhr-Handle“, „Listener-Handle“,
    „Emitter-Handle“, „Fenster-Handle“, „Widget-Handle“, „Menue-Handle“.
  - Ohne Nummer: `AUDIO_MOD_FREE`, `GUI_WINDOW_*` (18×), „ungueltiger
    Licht-Index“.
  - `ATLAS_FREE: ungueltiges ATLAS-Handle`, obwohl die Art `SPRITE_ATLAS`
    heißt.
  - „Freigegeben“ hat in audio fünf eigene Sätze, die im Englischen deutsch
    bleiben (D1).
  - `PHYS2D_*` nennt den alten Namen `PHYS2D_REMOVE` statt `PHYS2D_BODY_FREE`.
- **Vorschlag:** Ein `handle::griff(fn_, art, nr, frei_befehl, &tafel)`; die
  Art kommt aus der Typtafel.

### A5 · Zustand eines ungültigen/geschlossenen Handles: Fehler, FALSE oder beides — *verwirrt*

- **Wo:** `vm_dienste.rs:1043` MQTT_IS_CONNECTED, `:175` NET_IS_CONNECTED,
  `:1453` WS_CONNECTED, `vm_geraete.rs:534` SERIAL_IS_OPEN, `:1157`
  FIRMATA_IS_OPEN.
- **Beleg (Lauf):**
  - `MQTT_IS_CONNECTED(99)`: Fehler, nach dem Schließen FALSE.
  - `NET_IS_CONNECTED(99)` und `WS_CONNECTED(99)`: immer ein Fehler.
  - `SERIAL_IS_OPEN(99)` und `FIRMATA_IS_OPEN(99)`: FALSE, auch bei nie
    vergebener Nummer.
- **Vorschlag:** Die Regel der gui-Grabsteine übernehmen: geschlossen ist
  FALSE, nie vergeben ist ein Fehler.

### A6 · `RENDERTARGET_BEGIN/DRAW/CLEAR/IMAGE` nehmen interne Ziele an — *bricht etwas*

- **Wo:** `graphics.rs:2996` `check_rt` prüft nur Länge und `rt_frei`,
  `:2964` `rendertarget_free` prüft `rt_eigene`. Native Fenster (`:3073`, dort
  werden Plätze sogar wiederverwendet) und `GUI_WINDOW_ZOOM` (`:3426`) legen
  ihre Ziele im selben `render_targets` ab.
- **Beleg (Lauf):** Nach `GUI_WINDOW_ZOOM(w, 2.0)` ohne `RENDERTARGET_NEW`
  wird `RENDERTARGET_BEGIN(0)` angenommen; `RENDERTARGET_FREE(0)` meldet
  dagegen „ungueltiges RENDERTARGET-Handle 0“. Das Programm zeichnet in den
  Zoom-Puffer der gui.
- **Vorschlag:** `check_rt` über `rt_eigene` laufen lassen.

### A7 · Kleinere Handle-Ungleichheiten — *verwirrt* bis *innen*

- **Kein Freigeber:** ANIM_SET (`MODEL_LOAD_ANIMS`), LIGHT und gui-Menüs haben
  keinen. Die Regel sagt „jede Art mit Handle-Nummer bekommt ein `_FREE`“.
- **Kein neues Handle da** heißt `NIL` bei `NET_TCP_ACCEPT`, `-1` bei
  `WS_ACCEPT` und `CLIPBOARD_GET_IMAGE`, `FALSE` bei `HTTPD_ACCEPT`.
  Regel 12 beschreibt das, beseitigt es aber nicht.
- **Geteiltes Bild-Handle:** Nur Bilder teilen bei doppeltem Laden ein
  Handle. Nach `IMAGE_FREE` des ersten ist auch das zweite ungültig (Lauf).
  `docs/builtins-grafik.md:611/617` verspricht dasselbe für LOADSOUND und
  LOAD_ASSETS, die Laufzeit tut es dort nicht (`audio.rs:1842`,
  `graphics.rs:7046` „"sounds" wird ignoriert“).
- **Falsche Meldung beim Laden:** `MODEL_LOAD_ANIMS("fehlt.glb")` meldet
  „enthaelt keine Animationen“, obwohl es die Datei gar nicht gibt (Lauf).
- **Typfehler am Handle-Parameter** in drei Formen: „Argument 1 erwartet ein
  XLSX-Handle, erhalten ein PDF-Handle“ / „erwartet JSON-Handle (aus
  JSON_PARSE)“ / „erwartet INTEGER (Arg 1), erhalten JSON_HANDLE“ (statt
  NET_LISTENER).
- **Ausreißer bei den Nummern:**
  - Menü-Handles sind Zahlen mit Bit 60 (`PRINT GUI_MENU(w, "X")` zeigt
    1152921504606846977).
  - `PROCESS_START_DETACHED` liefert eine System-PID, `PROCESS_START` eine
    Platznummer, beide als INTEGER.
- **Verrutschter Kommentar:** `graphics.rs:28-36`: Der Doc-Kommentar von
  `shader_aus_quelltext` steht über `griff`.

---

## B. Zeit, Einheiten, Koordinaten, Farben

### B1 · Bild-Schritt: drei Spiel-Kernbefehle in ganzen ms, Regel 9 sagt Sekunden — *bricht etwas*

- **Wo:**
  - In ms über `dt_ms` (`builtins.rs:453`): `SPRITE_UPDATE` (`builtins.rs:3306`),
    `PARTICLE_UPDATE` (`:5199`), `ANIM_FSM_UPDATE` (`:3352`).
  - In Sekunden: `PHYS2D_STEP`/`PHYS3D_STEP` (`physik_dt`, `:469`),
    `CHAR_UPDATE` (`:5727`), `CHART_UPDATE` (`:5121`).
  - Regel 9 in `docs/builtins-namen.md:70`: „Der Schritt eines Bildes zählt
    **Sekunden** wie `DELTA()`“. Eine Sekunden-Fassung für die drei gibt es
    nicht.
- **Beleg (Lauf + Code):**
  - `PARTICLE_UPDATE(ps, 0.016)` meldet „0.016 ms ist weniger als eine
    Millisekunde“.
  - `PHYS2D_STEP(w, 1.0)` meldet „dt 1 ist in Sekunden gemeint“.
  - Ein Spiel mit Sprite und Physik braucht in derselben Schleife
    `DELTA()*1000` und `DELTA()`.
  - `dt_ms` rundet auf ganze ms (`need_int_gerundet`): 300 fps sind 3,33 ms,
    gerechnet werden 3 ms, die Animation läuft 10 % zu langsam. Bei 144 fps
    werden aus 6,94 ms 7 ms. Die Physik rechnet in FLOAT.
- **Vorschlag:** Neue Befehle SPRITE_STEP, PARTICLE_STEP und ANIM_FSM_STEP
  mit `dt` in Sekunden (FLOAT); die alten bleiben.

### B2 · Die Grenze „das sind wohl ms“ ist je Sekunden-Schritt anders — *verwirrt*

- **Wo:** `physik_dt` (`builtins.rs:471`) meldet ab `dt >= 1.0`, `CHAR_UPDATE`
  (`:5731`) erst ab `dt > 1.0`, `CHART_UPDATE` (`:5125`) gar nicht. `dt_ms`
  (`:455`) meldet bei `0 < dt < 1`.
- **Beleg (Lauf):** `CHART_UPDATE(c, 16)` geht still durch (16 Sekunden in
  einem Bild); `PHYS2D_STEP(w, 1.0)` ist ein Fehler.
- **Vorschlag:** Ein Helfer `bild_schritt_s(v, fn_)` für alle
  Sekunden-Schritte.

### B3 · ms-Argumente: eine Kommazahl wird auf vier Arten gelesen; Sekunden-Fristen ohne ms-Fassung — *verwirrt*

- **Wo und Beleg (Lauf + Code):** Betroffen sind rund 35 Befehle; derselbe
  Parametername `ms` hat vier Regeln.
  - **Fehler** (`need_int`/`bi_int`):
    - Lauf: `TWEEN_NEW(0,1,16.6)` meldet „erwartet INTEGER, erhalten FLOAT
      16.6“, ebenso `TIMER_AFTER` und `COOLDOWN`.
    - Code: die Netz-Fristen (`HTTP_`, `SMTP_`, `MODBUS_`, `NET_SET_TIMEOUT`),
      `MDNS_*` und `USB_READ*`.
  - **Abschneiden** (`gi` = `koord`): `CAMERA_SHAKE`, `GUI_ANIMATE`, die
    Audio-Fades, `AUDIO_DELAY`, `AUDIO_NOTE`, `AUDIO_SOUND_NEW` und
    `AUDIO_PAN_SLIDE`. Lauf: `CAMERA_SHAKE(5, 0.9)` meldet „dauer_ms muss > 0
    sein“, obwohl 0.9 > 0 ist.
  - **Runden:** `SPRITE_UPDATE`, `PARTICLE_UPDATE`, `ANIM_FSM_UPDATE` und
    `PARTICLE_SET_LIFETIME`.
  - **Kommazahl bleibt:** `SLEEP`, `GUI_TOAST` (Index: `ms = 3000.0`),
    `CHAR_SET_*_MS`, `SERIAL_SET_TIMEOUT` und `AUDIO_SOUND_MIX`.
- **Sekunden ohne ms-Fassung**, gegen Regel 9:
  - `AUDIO_RECORD_START([max_seconds])`, `MIC_RECORD_START`,
    `JOYSTICK_RUMBLE(…, duration_s)`, `MQTT_CONNECT(… keepalive_s)`.
  - `WINDOW_SET_WAIT_EVENTS(seconds)` ist ein **neuer** Name aus Runde 1
    (`namen.rs:238`) und bleibt bei Sekunden. `HTTP_SET_TIMEOUT` und
    `SERIAL_SET_TIMEOUT` wechselten mit dem neuen Namen auf ms.
  - Pflicht oder optional bei derselben Frist: `USB_READ` verlangt die Frist,
    bei `USB_READ_BYTES` ist sie optional.
- **Medien:** Länge und Lage eines SOUND zählen ms (`AUDIO_SOUND_NEW`,
  `AUDIO_SOUND_MIX offset_ms`), die eines SAMPLE, der Musik und des Videos
  Sekunden. Regel 9 sagt „Lage und Länge in einem Medium: Sekunden“.
- **Stildatei:**
  - `uebergang: 0.2s` und `gleiten: 0.2s` sind Fehler, `farbverlauf … wandert
    0.8s` geht (`dauer_lesen`).
  - `animation: puls 600` heißt 600 **Wiederholungen** (`gui_aussehen.rs:221`),
    `uebergang: 600` dagegen 600 ms (Lauf).
  - chart zählt `animation`/`hover_tempo` in Sekunden, die gui in ms.
- **Dritte Einheit:** Die Spielfigur rechnet in Pixel je 1/60 s, Sprite,
  Partikel und physics2d in px/s (Faktor 60). Die Metrik `caret_period` zählt
  1/60 s.
- **Vorschlag:**
  - Ein Leser `argument::ms(v, fn_)` (endliche Zahl ≥ 0, Kommazahl erlaubt)
    für alle `…_ms`-Parameter.
  - `_MS`-Fassungen für die Sekunden-Fristen, oder die Ausnahmeliste in
    Regel 9 vollständig.
  - `dauer_lesen` für alle Dauern der Stildatei.

### B4 · Frist 0 / negativ heißt je Modul anderes; Verbindungsaufbau ohne Frist — *verwirrt*

- **Wo (Code):**
  - Was eine Frist von 0 oder weniger heißt:
    - `NET_SET_TIMEOUT` (`net.rs:96-120`): 0 = nicht blockieren, < 0 = ewig.
    - `USB_READ`: 0 = nicht blockieren, -1 = ewig.
    - `SERIAL_SET_TIMEOUT` (`serial.rs:136`): still auf 0..3600 s geklemmt.
    - Fehler: `SMTP_TIMEOUT` (≤ 0), `HTTP_SET_TIMEOUT` (außerhalb
      1..600000), `MODBUS_TIMEOUT` (außerhalb 10..60000).
    - `MQTT_FLUSH`: `ms.max(0)`.
  - Der Verbindungsaufbau ist fest: 5 s bei NET, WS und MQTT, 3 s bei MODBUS,
    10 s bei DB. DB und WS haben gar kein `…_SET_TIMEOUT`.
- **Vorschlag:**
  - Eine Regel für `_SET_TIMEOUT`: 0 = nicht warten, -1 = ewig, > 0 = ms.
  - Eine Vorgabe für den Verbindungsaufbau in `verbinden.rs`.

### B5 · Winkel: gleiche Parameternamen in verschiedener Einheit, PDF dreht andersherum — *verwirrt*

- **Wo:**
  - `fovy` ist in `CAMERA3D`/`CAMERA_ORBIT` Grad (`docs/module-g3d.md:25`), in
    `MAT4_PERSPECTIVE` Bogenmaß (`docs/module-m3d.md:104`).
  - `yaw`/`pitch` sind in `CAMERA_ORBIT`/`CAMERA3D_MOVE` Grad, in
    `QUAT_FROM_EULER` Bogenmaß.
  - `PDF_TEXT(…, angle)` dreht gegen den Uhrzeigersinn
    (`docs/module-pdf.md:38`), der Schirm im Uhrzeigersinn.
  - 16 Winkel-Parameter ohne `_deg`/`_rad` im Namen. Regel 10 verlangt die
    Endung.
- **Beleg (Lauf):** `VEC2_FROM_ANGLE(90, 1)` ergibt (-0.448, 0.894), also
  Bogenmaß, ohne dass der Name es sagt; `IMAGE_ROTATE(b, 90)` dreht im
  Uhrzeigersinn, wie es sein soll.
- **Vorschlag:**
  - Zweitnamen für Parameter `fovy_deg`/`fovy_rad`, `yaw_deg`.
  - Für den Drehsinn von `PDF_TEXT` eine Option, oder ihn als Ausnahme in
    Regel 10 nennen.

### B6 · Deckkraft in drei Skalen und drei Umgängen mit Werten außerhalb — *bricht etwas*

- **Wo:** Rechtecke, Ellipsen und Deckkraft an Bild und PDF:
  - **0..255:**
    - `IMAGE_FILL_*`/`IMAGE_FRAME`/`IMAGE_RING`/`IMAGE_GRADIENT` `opacity`
      (`vm_grafik.rs:96-104`): Fehler außerhalb, eine Kommazahl wird
      abgeschnitten.
    - `GUI_TEXTAREA_BACKGROUND(…, opacity)`: still geklemmt.
  - **0..1:**
    - `PDF_OPACITY` (`pdf.rs:270`): Fehler außerhalb.
    - `WINDOW_OPACITY` (`graphics.rs:8317`), chart `deckkraft`, Stildatei
      `deckkraft`, `IMAGE_ALPHA_CROP`: still geklemmt.
  - **0..100:** Stildatei `gloss`, `GUI_SOUND`-Lautstärke (B7).
- **Beleg (Lauf):**
  - `IMAGE_FILL_RECT(b, …, &HFFFFFF, 0.5)` ergibt Deckkraft 0, also still ein
    Loch.
  - `PDF_OPACITY(p, 128)` meldet „die Deckkraft geht von 0 bis 1“.
  - `WINDOW_OPACITY(200)` wird still angenommen.
- **Dazu:**
  - Runde 1 hat `SPRITE_TINT` für Farben mit Deckkraft geöffnet.
    `IMAGE_TINT` und `UI_THEME_SET` lehnen sie weiter ab (Lauf: „IMAGE_TINT:
    Farbe muss 0..0xFFFFFF sein“).
  - `PDF_COLOR` wirft das Alpha still weg.
  - `chart::mix_rgb` behält die Deckkraft, `gui::mischen` und `COLOR_LERP`
    mischen sie mit.
- **Vorschlag:** Eine Skala für `opacity` (0..1 FLOAT wie bei der
  Lautstärke), ein Leser, außerhalb überall ein Fehler; die Tönung wie
  `SPRITE_TINT`.

### B7 · Lautstärke: `GUI_SOUND` 0..100, alle Ton-Befehle 0..1 — *verwirrt*

- **Wo:** `gui_effekte.rs:121-127` (`volume = 100`) gegen `audio::lautstaerke`
  (`audio.rs:653`, 0..1, Fehler darüber). Derselbe Parametername `volume`,
  Faktor 100.
- **Vorschlag:** `GUI_SOUND` nimmt 0..1; Werte über 1 eine Fassung lang als
  Prozent deuten, mit Hinweis.

### B8 · Rechtecke und Ellipsen: zwei Formen im selben Modul; Regel 11 ordnet falsch ein — *verwirrt*

- **Wo:**
  - In imgfx zeichnet `IMAGE_DRAW_RECT(image, x, y, w, h, color)` ein
    **gefülltes** Rechteck (`docs/module-imgfx.md:76`), daneben
    `IMAGE_FILL_RECT(image, x0, y0, x1, y1, …)` mit zwei Ecken. Regel 11
    (`docs/builtins-namen.md:91`) führt `IMAGE_DRAW_RECT` als „Ausschnitt“.
  - `PDF_RECT(p, x, y, width, height)` steht gegen `BOX(x1, y1, x2, y2)`.
  - Ellipsen gibt es dreifach: `ELLIPSE(x1,y1,x2,y2)` (Umriss-Rechteck),
    `IMAGE_FILL_ELLIPSE(cx, cy, rx, ry)` (Mitte und Halbachsen) und
    `CIRCLE` (Mitte und Radius).
  - Farbe: Bei `IMAGE_DRAW_*` ist sie Pflicht, auf dem Schirm optional.
  - `IMAGE_DRAW_IMAGE`: `tint` steht je nach Argumentzahl an Stelle 5 oder 9
    (`vm_grafik.rs:1971`). Dazu deutsche Parameternamen `qb`, `qh` und `b`,
    `h` bei `IMAGE_CLEAR`.
- **Vorschlag:** Regel 11 um Bild, PDF und Ellipsen ergänzen;
  `IMAGE_DRAW_RECT` als Ecke-und-Größe-Fassung von `IMAGE_FILL_RECT` nennen.

### B9 · Kleinere Zähl- und Einheitenreste — *innen* bis *verwirrt*

- **Infoleiste:** Das Kreuz ist bei `GUI_INFOBAR_ANSWER` -1, bei
  `GUI_INFOBAR_BUTTON_RECT` 0 (`gui_ueber.rs:292/708`).
- **Sinnbild-Klick:** `GUI_ICON_CLICKED` zählt ab 1 (0 = keins) und steht
  nicht als Ausnahme in Regel 12.
- **MIDI-Datei:** `MIDI_FILE_EVENT` liefert den Status ohne Kanal, den Kanal
  1..16 und die Zeit in Sekunden. `MIDI_FILE_ADD_EVENT` nimmt den Status mit
  Kanal 0..15 und die Zeit in Vierteln unter dem Namen `time`
  (`vm_geraete.rs:297/331`).
- **Parameternamen in Meldungen:**
  - 11 Meldungen nennen `dauer_ms`, der Index sagt `duration_ms`.
  - `staerke` steht statt `strength`.
  - `TWEEN:` steht statt `TWEEN_NEW:` (`builtins.rs:4498`).

---

## C. Argumente und Fehlerformen

### C1 · Acht Lader ohne den Pfad-Helfer: im Entwicklungsordner geht es, nach `--export` nicht — *bricht etwas*

- **Wo:** `resolve_asset_path` (`builtins.rs:29`) streift ein führendes `../`
  ab, damit `../assets/x` im exportierten Bündel `assets/x` findet. Ihn
  umgehen:
  - `MIDI_FILE_LOAD` (`vm_geraete.rs:251`), `VIDEO_LOAD` (`vm_geraete.rs:109`),
  - `SMTP_ATTACH` (`vm_dienste.rs:401`), `PDF_FONT_LOAD` (`:631`),
    `HTTPD_SEND_FILE` (`:922`), `DB_OPEN` (SQLite-Pfad, `:43`),
  - `GUI_LOAD` (`vm_gui.rs:1239`), `GUI_STYLESHEET_LOAD` (`gui_stil.rs:866`).
- **Beleg (Lauf):**
  ```text
  FILE_EXISTS("../w.txt")       -> TRUE
  FILE_READ$("../w.txt")        -> hallo
  MIDI_FILE_LOAD("../lied.mid") -> MIDI_FILE_LOAD: ../lied.mid: Das System kann die angegebene Datei nicht finden. (os error 2)
  SMTP_ATTACH(sm, "../w.txt")   -> SMTP_ATTACH: Das System kann die angegebene Datei nicht finden. (os error 2) (../w.txt)
  ```
  Der Kommentar bei COPYFILE (`builtins.rs:3422`) beschreibt genau diesen
  Fehler als behoben. Bei den acht anderen besteht er weiter.
- **Vorschlag:** Ein gemeinsamer Öffner (`resolve_asset_path` +
  `datei_fehler`) für jeden lesenden Zugriff, auch in vm_dienste, vm_geraete
  und gui. Dazu eine Prüfung, die `std::fs::read*` außerhalb dieses Öffners in
  Builtin-Armen meldet.

### C2 · „Datei fehlt“ in neun Wortlauten; sechs Textlader ohne `text_lesen` — *verwirrt*

- **Wo:**
  - **Der Weg:** Einheitlich sind `datei_da`/`datei_fehler`
    (`builtins.rs:51-67`, `datei_fehler` nur 5 Aufrufe) und `text_lesen`
    (`:6341`, Kodierung, BOM weg).
  - **An `text_lesen` vorbei** (direkt mit `read_to_string`): `TILED_LOAD`
    (`tiled.rs:457`), `GUI_LOAD`, `GUI_STYLESHEET_LOAD` (`gui_stil.rs:866`,
    915), `SHADER_LOAD` (`vm_grafik.rs:1119`), das Atlas-Manifest
    (`graphics.rs:7021`) und die Wörterbücher (`rechtschreibung.rs:128`).
- **Beleg (Lauf, je Datei fehlt):**
  ```text
  JSON_LOAD     -> JSON_LOAD: Datei 'fehlt.json' nicht gefunden (gesucht relativ zu …)    <- die Regel
  TILED_LOAD    -> TILED_LOAD: Datei nicht gefunden: fehlt.json
  GUI_LOAD      -> GUI_LOAD: Das System kann die angegebene Datei nicht finden. (os error 2)   <- ohne Pfad
  FILE_SIZE     -> FILE_SIZE: Das System kann … (os error 2)                                    <- ohne Pfad
  ZIP_LIST      -> nix.zip: Das System kann … (os error 2)                                      <- ohne Befehl
  MIDI_FILE_LOAD-> MIDI_FILE_LOAD: fehlt.mid: Das System kann … (os error 2)
  VIDEO_LOAD    -> VIDEO_LOAD: Datei 'fehlt.mp4' nicht gefunden                                 <- ohne Ort
  GUI_STYLESHEET_LOAD -> … 'fehlt.dhstil' laesst sich nicht lesen: Das System kann …
  FILE_READ_BYTES     -> FILE_READ_BYTES: Das System kann … (os error 2) (weg.bin)
  dieselbe JSON-Datei mit BOM: JSON_LOAD -> a=1 ; TILED_LOAD -> Lesefehler 'bom.json': expected value at line 1 column 1
  ```
  Der Text des Betriebssystems ist lokalisiert und bleibt mit `DHRT_LANG=en`
  deutsch. Nur die erste Form ist sprachunabhängig.
- **Vorschlag:** Alle Textlader über `text_lesen`, alle Fehler über
  `datei_fehler(befehl, pfad, e)`; `zipdatei.rs` bekommt den Befehlsnamen.

### C3 · Meldungen ohne Befehl vorn oder mit fremdem Befehl — *verwirrt*

- **Wo und Beleg (Lauf):**
  - **Regex:** `REGEX_MATCH("a", "(")` meldet „Ungueltige Regex '^(?:()$':
    regex parse error: …“ über drei Zeilen (`builtins.rs:633`, 8 Befehle):
    ohne Befehl und mit dem intern verankerten Muster statt des geschriebenen
    `(`.
  - **HTTP:**
    - `HTTP-Fehler: http://…: Connection Failed` und `HTTP 404 Not Found -
      url` (`html.rs:69, 93, 95`).
    - NET, WS und MQTT sagen dagegen `NET_TCP_CONNECT: keine Verbindung zu
      host:port -- …`.
  - **ZIP:** `z.zip: kein Eintrag namens "nix.txt"` (`zipdatei.rs:80`).
  - **Szenen:** `SCENE_*`: „Scene-Stack ist leer“ ohne Befehl (`vm.rs:4510`).
  - **MIDI:** `midi::send` setzt immer `MIDI_SEND:` davor, auch bei
    `MIDI_NOTE_ON`, `MIDI_CC` und `MIDI_START` (`midi.rs:260`,
    `vm_geraete.rs:383ff`).
  - **Modulname statt Befehl** in 36 Literalen: `USB:` 6, `WIFI:` 8, `BT:` 5,
    `WEBCAM:` 5, `FIRMATA:` 4, `TWEEN:` 3, `ANIM_FSM:` 2, `MIDI:` 2, `MDNS:`,
    `SPRITE:`, `IMAGE:`.
  - **Befehle, die es nicht gibt:**
    - `SCENE_SET`/`SCENE_GET_OR` (`vm_spiel.rs:76-94`), `ECS_GET_OR`,
      `ASTAR_PATH`.
    - `GUI_BUTTON_VARIANT$` und `GUI_BUTTON_GET_VARIANT` ohne `$`.
    - `GUI_TABLE_SET_HEADERS` (`gui_tabelle.rs:318`, der Befehl heißt
      `GUI_TABLE_HEADERS`).
    - Die MAP-Meldung empfiehlt die alten Namen `MAPHAS`/`MAPGETOR`.
- **Vorschlag:**
  - Jeder Weg in ein Crate bekommt `fn_` mit; `regex_compile(pat, fn_)` zeigt
    das geschriebene Muster.
  - Sammelnamen ersetzt der Name des gerufenen Befehls.

### C4 · Schalter und Typprüfung neben `argument.rs` — *verwirrt*

- **Wo und Beleg (Lauf):**
  - `XLSX_BOLD`/`XLSX_BOLD_ROW` (`vm_dienste.rs:498-511`) nehmen nur
    BOOLEAN: `XLSX_BOLD(x, 0, 0, 1)` meldet „4. Argument muss BOOLEAN sein“.
    `argument.rs:22` sagt: BOOLEAN oder Zahl.
  - `MQTT_WILL` retain: INTEGER geht, FLOAT nicht, mit eigenem Satz.
  - `VIDEO_LOOP` (`vm_geraete.rs:162`) meldet bei falschem Typ „falsche Zahl
    von Argumenten“.
  - gui: `GUI_SLIDER_SET(sl, "snap", TRUE)` meldet „erwartet Zahl (Arg 3),
    erhalten BOOLEAN“, ebenso `GUI_DOCK_SET`. Der Kopf von
    `gui_einstellungen.rs` sagt „Zahl oder BOOLEAN“.
  - „an“ wird je Art anders gerechnet: Der Schalter 0.5 ergibt bei Akkordeon,
    Baum, Tabelle, Farbwähler und Regler „01001“ (`wert != 0.0` gegen
    `wert as i32 != 0`).
  - **Typfehler in fünf Wortlauten:**
    - Die 871 `need_*`-Aufrufe der reinen Familie lassen `(Arg n)` weg
      (`MID$: erwartet INTEGER, erhalten STRING`); die `try_*`-Familien
      nennen die Stelle.
    - 29 Literale lassen „erhalten“ weg (`MIN: erwartet Zahl`, `ARRAY_PUSH:
      erwartet ARRAY`).
    - Freie Formen: „N. Argument muss“, „Arg 2 muss MAT4 sein“.
    - Die m3d-Helfer schreiben „Erwartet“ groß (55 Aufrufstellen).
- **Vorschlag:** `a_schalter_oder` an den Stellen; `need_*` mit der Stelle des
  Arguments; ein Schalter-Helfer für alle gui-Arten.

### C5 · Fehlerformen bei gleichem Fehlerfall — *verwirrt*

- **Parse-Fehler:**
  - Fehler: `JSON_PARSE("{")`, `XML_PARSE("<a>")`, `TIME_PARSE`, `MONEY_NEW`,
    `BASE64_DECODE` und eine ungültige Regex.
  - Still: `VAL("12abc")` = 12, `URL_DECODE("%zz")` = "%zz",
    `INI_PARSE("ohne gleich")` = leere MAP, und `CSV_PARSE` nimmt ein offenes
    Anführungszeichen an (Lauf).
  - Ein Gegenstück zum Vorher-Fragen gibt es nur für Zeit und Zahl.
- **Senden über eine geschlossene Verbindung:** `NET_SEND` liefert 0,
  `WS_SEND`/`MQTT_PUBLISH` liefern FALSE, `SERIAL_WRITE`/`USB_WRITE` melden
  einen Fehler.
- **Wertebereich:**
  - Still geklemmt: `HSV`, `FBM`-Oktaven, `NUMFMT$`, `REPEAT$`/`SPACE$`
    negativ, `CHAR_SET_*`.
  - Fehler: Port, Tempo, Baudrate, `PHYS2D_STEP`.
  - In der gui geklemmt: `wochenbeginn`, `tabbreite`, `zeilenhoehe`.
  - In der gui ein Fehler: `abstand`, `ausrichtung`, `stellen` (Lauf).
- **Lesen mit Vorgabe in fünf Formen:** `SAVE_GET_INT_OR`, `ECS_GET_OR_INT`,
  `MAP_GET_OR`, ein optionales Argument (`XML_ATTR$`, `GETENV$`). JSON hat
  keine.
- **Speichern:** Mal steht der Pfad zuerst (`CSV_SAVE(path, table)`,
  `INI_SAVE`), mal die Daten (`IMAGE_SAVE_GIF(images, path)`, `SAVE_WRITE`).
  Beide bekommen ein Feld.
- **Pfad oder Handle unter `FILE_*`:**
  - `FILE_WRITE` nimmt einen Pfad, `FILE_WRITE_TEXT` ein Handle.
  - `FILE_READ$` nimmt beides, `FILE_READ_LINES` nur einen Pfad (Lauf).
- **Text zu Bytes:** USB und BT kodieren Latin-1, Serial, NET, WS und MQTT
  UTF-8. Das ist dokumentiert, aber ein Sonderweg, seit es überall `*_BYTES`
  gibt.
- **Listen als Text** ohne ARRAY-Zwilling: `FIRMATA_PORTS`, `WIFI_PROFILES`,
  `BT_SERVICES`, `BT_CHARACTERISTICS`, `GUI_PALETTE_ITEMS$`; mit zwei
  Trennern („, “ und Zeilenumbruch).
- **Vorschlag:** Je Frage eine Regel in `docs/builtins-namen.md`:
  - Daten-Parser werfen, VAL bleibt tolerant.
  - Senden liefert BOOLEAN.
  - Außerhalb des Bereichs ist ein Fehler.
  - Objekt zuerst, Pfad danach.

  Danach die Ausreißer an diesen Regeln messen.

### C6 · Bild speichern: `SAVESCREENSHOT` schweigt, `IMAGE_SAVE` prüft — *bricht etwas*

- **Wo:** `graphics.rs:2816-2848` `image_save` prüft die Endung und das
  Schreiben. `save_screenshot`/`write_screenshot` (`:7985`, `:8137`) und der
  Kontaktbogen (`:8045`) rufen `export_image` ohne Prüfung.
- **Beleg (Lauf):**
  - `SAVESCREENSHOT("gibtsnicht/x.png")` gibt keinen Fehler, ebenso
    `SAVESCREENSHOT("x.gif")`; die Datei entsteht nicht.
  - `IMAGE_SAVE` meldet beide Fälle.
- **Vorschlag:** Ein Speicherweg für alle drei.

### C7 · `FORMAT$`: `%d` schneidet ab, `%x` lehnt ab — *bricht etwas*

- **Wo:** `builtins.rs:1070-1084`: `'d' | 'i'` rechnet `*f as i64`, `'x'`
  geht über `need_int`.
- **Beleg (Lauf):** `FORMAT$("%d", 2.7)` liefert „2“; `FORMAT$("%x", 2.7)`
  meldet „erwartet INTEGER, erhalten FLOAT 2.7 -- keine ganze Zahl …“.
- **Vorschlag:** `%d` über `need_int`.

### C8 · `TILED_TILESET_TILES` liefert bei falschem Index still einen Wert — *bricht etwas*

- **Wo:** `builtins.rs:5375-5380` (`get(i.max(0) as usize)…unwrap_or(0)`)
  gegen `:5612` (`TILED_TILESET_IMAGE: Index … ausserhalb`).
- **Beleg (Lauf, Karte mit einem Tileset aus 7 Kacheln):**
  - `TILED_TILESET_TILES(m, -5)` liefert 7 (Tileset 0).
  - `TILED_TILESET_TILES(m, 99)` liefert 0.
  - `TILED_TILESET_IMAGE(m, 99)` meldet einen Fehler.
- **Vorschlag:** Ein gemeinsamer `tileset_index`-Helfer.

---

## D. Meldungen

### D1 · Rund 120 Befehlsmeldungen bleiben im Englischen deutsch; die Prüfung sieht 25 — *verwirrt*

- **Wo:** Verteilt über viele Dateien (audio.rs 14, gui.rs 13, graphics.rs 10,
  builtins.rs 7, vm_dienste.rs 6, animfsm.rs 5, sprache.rs 5, vm_gui.rs 5 …).
  Die Prüfung steht in `pruef.rs:986-1031` (`meldungen_offen`, Wortliste
  `DEUTSCHE_WOERTER`).
- **Beleg (Lauf, `DHRT_LANG=en`):**
  ```text
  ROUND_HALF_UP(1.5, -1)  -> Runtime error in w4.dh:1: ROUND_HALF_UP: Nachkommastellen muessen >= 0 sein
  WEIGHTED_CHOICE(a, w)   -> … WEIGHTED_CHOICE: Arrays sind leer
  SAMPLE_FROM_BUFFER(BUFFER_NEW(3), 44100) -> … ungerade Laenge 3 -- 16-Bit-PCM hat zwei Bytes je Wert
  MID$(s: "abc", 1)       -> Compile error: MID$: nach einem benannten Argument muessen alle weiteren benannt sein (name: wert)
  ```
  Ein Orakel hat alle 1870 Literale der Form `NAME: …` mit gefüllten
  Platzhaltern als THROW durch die Übersetzungsgrenze geschickt: 111 bleiben
  ganz deutsch, 9 halb. `dhrt pruef meldungen --offen` findet 25, weil die
  Wortliste „muessen“, „ohne“, „wurde“, „fehlgeschlagen“, „leer“ und „liegt“
  nicht kennt. `dhrt pruef` selbst prüft nur die Richtung Katalog →
  Quelltext.
- **Vorschlag:** Die Prüfung `--offen` aufs Orakel-Prinzip umstellen (jedes
  Literal füllen, übersetzen; was deutsch bleibt, ist ein Befund) und in
  `dhrt pruef` aufnehmen.

### D2 · Verwaiste Katalogvorlagen, die Prüfung meldet 0 — *innen*

- **Wo:** `daten/meldungen.en.txt` Z. 543, 609, 631, 632, 782, 783, 817, 1044
  (z. B. `{}: erwartet {} oder {} Argument(e), erhalten {}`,
  `{}: Arg {} muss Zahl sein`, `CHART_SET: {} erwartet {}, nicht '{}'`).
  `stueck_belegt` (`pruef.rs:975-982`) prüft nur, ob jedes feste Stück
  irgendwo vorkommt; das ist bei allgemeinen Formeln immer so.
- **Beleg (Lauf):** `dhrt pruef meldungen` meldet „2341 englische Vorlagen
  geprueft -- 0 Befund(e)“. `CHART_SET(c, "legende", "quer")` kommt halb
  englisch an: „legende expects aus/oben/…, not 'quer'“.
- **Vorschlag:** Eine Vorlage ist verwaist, wenn sie als Ganzes (als Regex)
  kein gefülltes Literal trifft.

### D3 · Eigene Funktionen: Benennen und Argumentzahl melden anders als Builtins — *verwirrt*

- **Wo:** Builtins in `compiler.rs:3800-3835`, eigene SUB/FUNCTION in
  `compiler.rs:6036-6074`. `Vm::fehler_benennen` (`vm.rs:2598`) setzt den
  geschriebenen Namen nur für `CALL_BUILTIN`.
- **Beleg (Lauf):** Die Funktion heißt im Quelltext `Rechne`, die Methode
  `Buche`.
  - `Rechne()` meldet „rechne: Parameter 'x' fehlt“ (klein).
  - Über FUNCREF meldet sie „RECHNE: erwartet 1 Argument(e), erhalten 0“
    (groß), `k.Buche()` „BUCHE: …“.
  - Benannte Argumente: Ein Builtin meldet „nach einem benannten Argument
    muessen alle weiteren benannt sein“, eine eigene Funktion „positional
    Argument nach Named-Arg“ (Denglisch).
  - Doppelte Argumente: „ist doppelt belegt“ gegen „doppelt belegt“.
- **Vorschlag:**
  - Eine Funktion für beide Wege, im Wortlaut der Builtins.
  - Den Namen aus der Schreibweise-Tafel holen, die Debugger und VM schon
    haben (`vm.rs:866`).

### D4 · Argumentzahl zur Laufzeit in sieben Wortlauten — *innen*

- **Wo:**
  - `arity!` (`builtins.rs:1218`, 655 Stellen): „erwartet N Argument(e),
    erhalten M“.
  - `falsche_argumente` (`vm_helfer.rs:22`, 139): „falsche Zahl von
    Argumenten, erhalten M“, ohne Soll.
  - „erwartet keine Argumente“ (24) neben „erwartet 0 Argumente“ (8,
    `vm_system.rs:662ff`).
  - „erwartet {} Argumente, bekam {}“ (`builtins.rs:5283`).
  - Einzahl ohne „(e)“ (5).
  - „zu viele Argumente“ (`vm_gui.rs:623, 716`).

  Viele Arme in vm_grafik, vm_gui und vm_ton prüfen gar nicht selbst; Regel 1
  aus „Built-ins erweitern“ verlangt es. Seit 2026.54 fängt der Compiler die
  meisten Fälle, sichtbar bleibt es bei FUNCREF und `*args`.
- **Dazu:** `compiler::parse_arity` kennt keine Anführungszeichen,
  `signatur_params` schon. Darum lässt der Compiler `CSV_LOAD`/`CSV_SAVE` mit
  einem Argument zu viel durch (Lauf: der Fehler kommt erst zur Laufzeit).
- **Vorschlag:** Ein Helfer mit dem Soll aus dem Index; `parse_arity` aus
  `signatur_params` ableiten.

### D5 · Index-Signaturen mit deutschen Typwörtern in englischen Meldungen — *verwirrt*

- **Wo:** `daten/builtin_index.json` enthält 273× `: Zahl` und
  8× `: Code oder Buchstabe` (KEY_DOWN, KEY_HIT …). Daneben stehen 133× `: ?`
  und 970 Signaturen ohne Typen, also drei Schreibweisen für „beliebige
  Zahl“.
- **Beleg (Lauf, `DHRT_LANG=en`):**
  - `ABS(s)` meldet „ABS: expected a number, got STRING -- usage: ABS(v:
    Zahl)“.
  - `KEY_DOWN()` meldet „… usage: KEY_DOWN(key: Code oder Buchstabe)“.
- **Vorschlag:** Eine englische Typschreibweise (`NUMBER`) im Index.

### D6 · Sprache von eingebauten Texten und eigenen THROW-Texten — *verwirrt*

- **Wo und Beleg (Lauf, `DHRT_LANG=en`):**
  - `GUI_DIALOG` mit `"janein"` liefert die Knöpfe „Ja/Nein“, `GUI_PROMPT`
    „OK/Abbrechen“ (`vm_gui.rs:1993, 2008`). Der Assistent schaltet um
    (`gui.rs:2140`).
  - `ZEIT_FORMAT$(0, "%A %a")` liefert „Donnerstag Do“, der Kalender-Baustein
    dagegen „Mo Tu We“.
  - Ein eigener `THROW "Kunde: erwartet Zahl, erhalten Text"` kommt als
    „Kunde: expected a number, got Text“ an. Der Text gehört dem Programm,
    CATCH sieht ihn deutsch.
  - Optionswörter im Fehler: chart und gui listen nur die deutschen Wörter
    (`CHART_SET: unknown property 'legendx' (valid: titel, einheit, …)`),
    audio beide.
- **Vorschlag:**
  - Die Knöpfe über `meldung::text` holen.
  - THROW-Texte an der Grenze nicht übersetzen (die VM weiß es:
    `throw_active`).
  - Die Listen der Optionswörter in einer Form wie bei audio.

### D7 · Der englische Katalog spricht zwei Grammatiken; Meldungsformen am Rand — *innen*

- **Katalog:** `expected` steht 98×, `expects` 40× (Z. 485 gegen Z. 1704).
  Dazu `usage:` neben `call:` und `(arg {})` neben `(argument {})`.
- **Operatoren:**
  - `BAND erwartet INTEGER, erhalten …` und `BNOT erwartet INTEGER` stehen
    ohne Doppelpunkt (`vm_helfer.rs:562`, `vm.rs:3998`).
  - `Operator '-' erwartet Zahlen` hat eine dritte Form.
  - Opcode-Namen in Nutzermeldungen: `UNPACK_TUPLE:`, `STORE_FIELD:`.
- **Bereiche:**
  - `XML_CHILD: Index 5 ausserhalb (0..1)` bei einem Kind (`builtins.rs:4618`),
    sonst `[0..n-1]`.
  - JSON-Lesen meldet „Pfad nicht aufloesbar“, JSON-Setzen „Index liegt
    ausserhalb“. Insgesamt sieben Formen.
- **Ports:** Neun eigene Prüfungen, drei Bereiche, fünf Wortlaute; Port 0 ist
  beim Verbinden mal erlaubt, mal nicht. `HTTPD_START(70000)` meldet englisch
  „invalid port value“.
- **Kopfzeilen auf stderr:** Der Ort steht mal vorn (`x.dh:1:
  Compile-Fehler:`), mal hinten (`Laufzeitfehler in x.dh:3:`). `--tokens`
  meldet ohne Datei.
- **Werkzeuge:** `dhrt test`, `fmt`, `paket`, `aufnehmen`, `doku` und die
  Hilfe sind unübersetzt. „Verwendung:“ steht neben „Aufruf:“.
- **Namensräume:** Bei `IMPORT "json" AS j` fehlt „-- Aufruf: …“ in den
  Meldungen (`J_PARSE` steht nicht im Index).
- **Vorschlag:**
  - Je ein Helfer für Index-, Port- und Operatormeldungen.
  - Eine Katalog-Grammatik, festgehalten per Prüfung.

---

## E. Namen und Optionswörter

### E1 · Zweitnamen für Parameter sind rollenblind: ein falscher Name landet still auf einem fremden Parameter — *verwirrt*

- **Wo:** `compiler.rs:839-877` (`PARAM_ZWEITNAMEN`, neu aus Runde 1). Die
  Gruppen sind `["handle","h"]` (`h` ist sonst Höhe oder Farbton, 129
  Parameter), `["result","r"]` (`r` = Radius oder Rot, 35), `["conn","c"]`
  (`c` = Farbe, 42), `["volume","vol","v"]` und `["number","v"]` (`v`, 49),
  `["count","n"]`.
- **Beleg (Lauf):**
  - `RGB(result: 255, g: 0, b: 0)` liefert 16711680.
  - `HSV(handle: 120, s: 1.0, v: 1.0)` und `HSV(120, 1.0, volume: 1.0)`
    liefern 65280.

  Es kommt weder ein Fehler noch ein Hinweis. Die Zweitnamen sollten alte
  Namen heilen, sie machen Tippfehler unsichtbar.
- **Vorschlag:** Zweitnamen je Befehl führen (Befehl → alter Name), oder nur,
  wenn der Typ des Parameters die Rolle trägt (Handle-Art).

### E2 · Optionswörter: kein gemeinsamer Leser, gelieferte Sprache je Modul, einige nur einsprachig — *verwirrt*

- **Wo:** Jedes Modul hat eine eigene Tafel:
  - gui: `gui.rs:2257` (`gui_wort`, liefert **deutsch**), `gui.rs:920`
    `parse_align` gegen `gui_widgets.rs:426` `ausrichtung_lesen`.
  - chart: `chart.rs:2620/2648` (speichert deutsch).
  - audio: `audio.rs:2778` `WELLENFORMEN` (liefert **englisch**).
  - Zeigerformen: `graphics.rs:11553` `zeiger_form` (gemischt).
  - Dazu `pins.rs` und `schnitt.rs`.
- **Beleg (Lauf):**
  - **Gelieferte Sprache:** Nach `GUI_SET_ALIGN(l, "center")` liefert
    `GUI_GET_ALIGN$` „mitte“; aus „primary“ wird „primaer“, aus „off“ „aus“.
    `MOUSE_CURSOR_GET$` liefert „warten“ neben „crosshair“.
    `IF GUI_GET_ALIGN$(w) = "center"` vergleicht also still falsch.
  - **Nur deutsch:**
    - `CHART_THEME(c, "dark")` meldet „unbekanntes Thema“.
    - `PDF_FONT(p, "sans-bold", 12)` meldet „gibt es nicht“, „sans-fett“
      geht.
    - `GUI_SOUND("click")` ist ein Fehler.
    - `TEXT_VISUAL$("abc", "right")` ist ein Fehler, „rechts“ geht.
  - **Nur englisch:**
    - `GUI_THEME_PRESET("dunkel")` und `GUI_THEME_PRESET("hell")` melden
      „unbekanntes Preset“; „dark“ geht.
    - Ebenso `UI_THEME_PRESET("hell")`, `BLEND_MODE`, `PARTICLE_SET_MODE`.
  - **Zwei Ausrichtungs-Leser:** `GUI_SET_ALIGN` nimmt „zentriert“,
    `GUI_STATUSBAR_ADD` nicht. `""` ist einmal links, einmal ein Fehler.
  - **Groß/klein:** Bei `GUI_THEME_SET("Accent")`, `GUI_METRIC_SET("PAD")` und
    Stilnamen zählt es; überall sonst ist es egal.
  - **Still statt Fehler:** `GUI_SET_ANCHOR(bt, "xq")` fällt still auf „lt“
    zurück (`gui.rs:5446`).
- **Vorschlag:**
  - Ein Helfer `optionswort(tafel, wort, befehl)`: trim, klein, beide
    Sprachen, Fehler mit Liste.
  - Eine Regel für die Ausgabe (englisch, oder nach `DHRT_LANG`).

### E3 · Halb umbenannte Familien: gut 50 Setter ohne `SET` neben umbenannten Geschwistern — *verwirrt*

- **Wo (Index, ohne neuen Namen):**
  - `WINDOW_ICON/MIN_SIZE/MAX_SIZE/OPACITY/RESIZABLE/TOPMOST/UNDECORATED`
    neben `WINDOW_SET_TITLE/FPS/POS`.
  - `GUI_WINDOW_RESIZABLE/CLOSABLE/MODAL/ZOOM` neben
    `GUI_WINDOW_SET_MOVABLE/TITLE`.
  - `TEXT_STYLE/SPACING` neben `TEXT_SET_SIZE`.
  - `MOUSE_CURSOR/OFFSET/SCALE` neben `MOUSE_SET_POS/LOCK`.
  - `GUI_MENU_TEXT/ICON/SHORTCUT` neben `GUI_MENU_SET_ENABLED`.
  - `GUI_LISTBOX_COLOR/ICON/TIP` neben `GUI_LISTBOX_SET_ITEM`.
  - `LIGHT_ENABLE` neben `LIGHT_SET_ENABLED`.
  - `AUDIO_SET_NUM_CHANNELS` neben dem neuen `AUDIO_CHANNEL_COUNT`.
  - `PDF_COLOR/FONT/OPACITY`.
  - Getter in zwei Reihenfolgen: `GUI_SCALE_GET`, `GUI_FONT_GET`,
    `MOUSE_CURSOR_GET$` gegen `GUI_GET_FONT_SIZE`, `TEXT_GET_STYLE$`.
- **Beleg (Code):** Regel 2 in `docs/builtins-namen.md:26-28`. Weil Runde 1
  die Hälfte umbenannt hat, ist der Bruch jetzt in derselben Familie
  sichtbar.
- **Vorschlag:** Die Familien in `namen.rs` vollständig nachziehen.

### E4 · Freigeben heißt `_FREE` — vier Speicher-Freigaben heißen `_CLOSE`/`_STOP` — *innen*

- **Wo:** Speicher geben frei: `PDF_CLOSE`, `XLSX_CLOSE`, `SMTP_CLOSE` und
  `DB_CLOSE_RESULT` (Verb vor dem Ding). Weder FREE noch CLOSE heißen
  `HTTPD_STOP` und `WS_STOP`. Regel: `docs/builtins-namen.md:425`.
- **Vorschlag:** Zweitnamen `PDF_FREE`, `XLSX_FREE`, `SMTP_FREE`,
  `DB_RESULT_FREE`.

### E5 · Weitere Namen gegen Regel 1 ohne neuen Namen — *innen*

- **Verb vor dem Ding:** `TILED_REMOVE_LAYER/OBJECT`, `TILED_MOVE_LAYER`
  stehen neben `TILED_OBJECT_REMOVE_PROP`; `NET_CLOSE_LISTENER` neben
  `NET_UDP_CLOSE`.
- **Ohne Bereich:** `GET_TIME`, `SPEAKING`, `GESTURE$`, `PRINTERS`, `RANDINT`.
- **Parameter:** `cent` ist ein deutsch-englischer Zwitter.

### E6 · Rückgabetypen: neue Namen ohne den Typ ihres alten, Abfragen ohne `AS` — *innen*

- **Neue Namen ohne Typ:** 38 von 249 neuen Namen fehlt das `AS` ihres
  alten. Beispiele:
  - `KEY_DOWN` gegen `KEYPRESSED AS BOOLEAN`,
  - `FILE_EXISTS`, `MAP_COUNT`, `SAMPLE_DURATION`, `MOUSE_DOWN`.

  Hover und Signaturhilfe des **empfohlenen** Namens zeigen also weniger.
- **Abfragen:** 108 Abfragen sind ohne `AS`. Die `GUI_<W>_GET` haben drei
  Angaben: `GUI_TABLE_GET AS FLOAT` (liefert INTEGER), `GUI_TOOLBAR_GET AS
  INTEGER`, die übrigen 16 ohne Angabe.
- **Doppeleinträge:** 18 ohne `$` (`CHR`, `LEFT`, `MID` …) ohne `AS`, obwohl
  das `$` frei ist.
- **Vorschlag:** Ein Test in `namen.rs`: Die Signatur ohne Namen ist gleich,
  die Rückgabe eingeschlossen.

### E7 · `DIMSIZE` hat zwei neue Namen, der Hover empfiehlt den abgelösten — *innen*

- **Wo:** `namen.rs:190` `array_dim_size` und `:281` `array_dim_len` zeigen
  beide auf `dimsize`. `namen::neu` nimmt den ersten Treffer, `lsp.rs:901`
  zeigt ihn. Regel 4 empfiehlt `ARRAY_DIM_LEN`.
- **Dazu:** Regel 9 nennt als Beispiel `SAMPLE_LEN`, den die Tabelle durch
  `SAMPLE_DURATION` ersetzt.
- **Vorschlag:** `array_dim_size` als GLEICH auf `array_dim_len` zeigen
  lassen.

---

## F. gui

### F1 · `.dhform`/`GUI_TO_JSON` verliert die Einstellungen eines Teils der Arten — *bricht etwas*

- **Wo:** `gui_form.rs` (`widget_json`/`widget_from_json`) schreibt die Werte
  der Einstellungstafeln (`gui_einstellungen.rs`) nur für einen Teil der
  Arten.
- **Beleg (Lauf):** Alle Schlüssel aller 19 Arten auf einen Wert ungleich der
  Vorgabe gesetzt, dann `GUI_FROM_JSON(GUI_TO_JSON(w))`, dann alle
  `GUI_<W>_GET` verglichen:
  ```text
  ANDERS: TA 11131111131ph6  ->  TA 00041100000ph6   (zeilennummern, aktive_zeile, tab_fuegt_ein, tabbreite,
                                                      auto_einzug, einzugslinien, tab_meldet, kopfzeilen, hinweise_klickbar)
  ANDERS: CP 1  ->  CP 0       (deckkraft)
  ANDERS: DP 6  ->  DP 0       (wochenbeginn)
  ANDERS: TP 51 ->  TP 11      (schritt)
  ANDERS: RT 18,255 -> RT 18,-1 (farbe_*)
  ANDERS: LB … tipTRUE…hand… -> LB … tipFALSE…auto…   (GUI_SET_ROUND, GUI_SET_CURSOR)
  gleich JSON: TRUE
  ```
  Ein im Studio oder mit `GUI_SAVE` entworfenes Formular verhält sich nach
  `GUI_LOAD` still anders. Die Regel „was die gui schreibt, liest sie zurück“
  ist erfüllt, aber was sie schreibt, ist unvollständig.
- **Vorschlag:**
  - Die Form-Felder aus derselben Tafel schreiben und lesen wie
    `einstellung_get`.
  - Ein Rundweg-Test über alle Tafel-Schlüssel.

### F2 · Lage-Abfragen in zwei Bezugssystemen — die Doku sagt „logisch wie `GUI_GET_X`“ — *bricht etwas*

- **Wo:**
  - Fensterbezogen: `GUI_GET_X/Y`, `GUI_TOOLBAR_ITEM_X/W`
    (`gui_widgets.rs:246`), `GUI_STATUSBAR_FIELD_X/W` (`:466`) und
    `GUI_DOCK_RECT`.
  - Schirmbezogen (logisch): `GUI_LISTBOX_ITEM_RECT`,
    `GUI_TABCONTROL_ITEM_RECT`, `GUI_TABLE_ROW_RECT`, `GUI_TREE_ITEM_RECT`,
    `GUI_CANVAS_X/Y` und `GUI_TEXTAREA_CARET_XY` (`vm_gui.rs:405-460`,
    `rect_logisch` auf `abs_rect`).
  - Die Doku `docs/module-gui.md:232` und `:480` sagt „logisch wie
    `GUI_GET_X`“.
- **Beleg (Lauf, Fenster bei (100, 50)):**
  ```text
  GET_X/Y lb 10,10   ITEM_RECT (110, 82, 100, 22)
  GET_X/Y tb 250,10  ROW_RECT  (351, 104, 148, 20)
  GET_X tbr 10       ITEM_X 14
  GET_X cv 400       CANVAS_X 501
  ```
  `GUI_SET_BOUNDS(feld, GUI_LISTBOX_ITEM_RECT(…))` (Umbenennen-Feld,
  Popover) liegt um die Fensterlage daneben. `_SCREEN_`-Zwillinge gibt es nur
  für vier Rechtecke und die Zeichenfläche.
- **Vorschlag:** Festlegen, dass alle Lagen fensterbezogen sind wie
  `GUI_GET_X` und die Schirmlage `_SCREEN_` heißt. Das bräche Programme; dann
  neue Namen, oder die Doku je Befehl korrigieren.

### F3 · Mehr als „die eine Ausnahme“ nimmt Bildschirmpixel — *verwirrt*

- **Wo:** `GUI_TEXTAREA_POS_AT` (`gui_textbereich.rs:72-77`, ohne `sk`) und
  `GUI_WINDOW_AT` (`gui_menues.rs:641`) nehmen Pixel; `CARET_XY` liefert
  logische Punkte (`gui_bindung.rs:1375`). CLAUDE.md und
  `docs/module-gui.md:4457` sagen: „nur `GUI_HIT_TEST`“.
- **Beleg (Lauf, `GUI_SCALE(2)`):** `CARET_XY` liefert 59,72.
  `GUI_TEXTAREA_POS_AT(ta, 60, 84)` trifft nichts (0,0), erst
  `GUI_TEXTAREA_POS_AT(ta, 120, 168)` trifft die Marke (2,4). `GUI_WINDOW_AT(400, 350)` findet Fenster 0, das logisch nur
  bis 310/210 reicht.
- **Vorschlag:** `POS_AT` logisch und eine Fassung `_SCREEN_` für Mauspixel;
  oder die Regel um die drei erweitern.

### F4 · `GUI_CHANGED` und `on_change` melden nicht dasselbe — *bricht etwas*

- **Wo:** `gui_eingabe.rs:12-24` `abdruck` erfasst Wert, `sel`, `value`,
  `checked` und die Auswahl von Tabelle und Baum. Es fehlen `list.checks`,
  Haken im Baum, `akk.offen` und `tbl.sel_rows`.
- **Beleg (Lauf):** Ein Klick aufs Kästchen in einer Liste ruft `on_change`,
  `GUI_CHANGED` bleibt FALSE. Beim Umklappen im Akkordeon meldet
  `GUI_ACCORDION_TOGGLED`, `GUI_CHANGED(ak)` wird nie TRUE. Wer abfragt statt
  Rückrufe zu setzen, verpasst Bedienung still.
- **Vorschlag:** `geaendert` dort setzen, wo `on_change` in `pending` kommt
  (eine Quelle).

### F5 · Vom Programm gerufen: `GUI_WIZARD_NEXT/BACK` lösen Ereignis und `on_change` aus — *verwirrt*

- **Wo:** `gui_baeume.rs:901-910` (`wz_weiter`/`wz_zurueck` setzen
  `ereignis = 1` und reihen `on_change` ein). Alle anderen Setzer
  (`wizard_set_step`, `tabcontrol_set_page`, `set_value`, `*_set_selected`)
  setzen nur.
- **Beleg (Lauf):** Nach `GUI_WIZARD_NEXT` ist `GUI_CHANGED` TRUE und
  `on_change` wird gerufen. Regel: „vom Programm gesetzte Werte sind keine
  Bedienung“.
- **Vorschlag:** `NEXT/BACK` ohne Ereignis, oder als Ausnahme nennen.

### F6 · `GUI_RICHTEXT_SET_TEXT` füllt nur die Quelle, `GUI_GET_TEXT$` liest das andere Feld — *bricht etwas*

- **Wo:** `gui_richtext.rs:15, 28` (nur `rich.quelle`) gegen
  `gui_menues.rs:281ff` (`set_text` schreibt `w.text` und `quelle`).
  Derselbe Text steht in zwei Feldern.
- **Beleg (Lauf):** Nach `GUI_RICHTEXT_SET_TEXT(rt, "# neu")` liefert
  `GUI_GET_TEXT$` den Wert `""`; nach `GUI_SET_TEXT(rt, "# dritt")` und
  `GUI_RICHTEXT_SET_TEXT(rt, "# vier")` liefert es „# dritt“, die JSON enthält
  „vier“. `GUI_STATE$` und die Bindung lesen `w.text`.
- **Vorschlag:** Eine Quelle.

### F7 · 35 Setter ohne Abfrage; Dock und Glanz neben der Tafel — *verwirrt*

- **Wo:** `daten/builtin_index.json`. Regel aus CLAUDE.md: „Fehlt zu einem
  Setter die Abfrage, wird sie gebaut.“ Betroffen sind:
  - Widgets:
    - `GUI_SET_FONT`, `GUI_SET_IMAGE`, `GUI_SET_TAB`,
    - `GUI_TOOLBAR_SET_ICON/TEXT/TIP`,
    - `GUI_MENU_TEXT/SHORTCUT/ICON`,
    - `GUI_ACCORDION_SET_HEIGHT`, `GUI_DRAGGABLE`.
  - Fenster:
    - `GUI_WINDOW_SET_TITLE/MOVABLE/MIN_SIZE/MAX_SIZE`,
    - `GUI_WINDOW_CLOSABLE/RESIZABLE/MODAL/DEFAULT/CANCEL`,
    - `GUI_DOCK_SET`, `GUI_WINDOW_GLOW_SET`.
  - Global: `GUI_SET_CONTRAST`, `GUI_CURSORS`, `GUI_MNEMONICS`.

  `GUI_DOCK_SET` (`gui_dock.rs:757`) und `GUI_WINDOW_GLOW_SET`
  (`gui.rs:5534`) führen eigene Schlüssellisten mit eigener Meldung.
  Unbekannte Wörter meldet die gui in sechs Formen.
- **Dazu:**
  - `GUI_SET_FONT(bt, 9999)` und `GUI_SET_IMAGE(im, 9999)` werden still
    angenommen (`gui_menues.rs:454`, `gui_widgets.rs:59`), `GUI_FONT` prüft
    (Lauf).
  - Die `.dhform` enthält Handles (`"font": 1`, `"sel"` als Textur,
    Zellbild; `gui_form.rs:45, 47, 167`). Die Regel sagt: Handles stehen
    nicht darin.
- **Vorschlag:**
  - Die Abfragen nachbauen, zuerst `GUI_WINDOW_GET_TITLE$` und die
    Fenster-Schalter.
  - Dock und Glanz als Tafeln in `gui_einstellungen.rs`.
  - Handle-Felder beim Schreiben weglassen.

### F8 · Index außerhalb: mal Fehler, mal still -1/""/FALSE — *verwirrt*

- **Beleg (Lauf):**
  ```text
  GUI_LISTBOX/DROPDOWN/TABLE/TREE_SET_SELECTED(x, 7) -> still -1
  GUI_TABCONTROL_SET_PAGE(tc, 7) / GUI_WIZARD_SET_STEP / GUI_ACCORDION_OPEN -> Fehler
  GUI_TABCONTROL_TITLE$(tc, 7) -> ''        GUI_ACCORDION_TITLE$(ak, 7) -> Fehler
  GUI_TABLE_IS_SELECTED(tb, 7) -> FALSE     GUI_LISTBOX_IS_SELECTED(lb, 7) -> Fehler
  ```
  Die Meldungen haben fünf Formen („Eintrag 7 gibt es nicht (die Liste hat
  2)“, „Zeile 7 gibt es nicht (0..0)“, „ungueltige Knoten-id 7“ …). Der Name
  steht mal mit, mal ohne `$` (`GUI_TABCONTROL_TITLE:`).
- **Vorschlag:** Abfrage eines Elements: Fehler in einer Form.
  `_SET_SELECTED`: -1 heißt keins, sonst ein Fehler.

### F9 · Kleinere gui-Reste — *innen*

- **Ausweichen am Rand:** Tooltip und Inspektor fragen `screen_width` statt
  `grenze(wi)` (`gui_bindung.rs:1032`, `gui_inspektor.rs:107`).
- **„Weniger Bewegung“:** Fortschrittsband, Kreisel und Fensterglanz laufen
  weiter, nach `g.uhr_jetzt()` statt `uhr`/`takt`
  (`gui_zeichnen.rs:1652`, `gui_bausteine.rs:749`, `gui_aussehen.rs:979`).
- **Abfragen auf vier Dateien und zwei Wegen:** `einstellung_get` hat tote
  Arme für toolbar, textinput und table.
- **Veraltete Kommentare:** „in Bildschirmpunkten wie GUI_HIT_TEST“ steht bei
  Abfragen, die seit 2026.53 logisch liefern (`gui_baeume.rs:1288, 1307`,
  `gui_widgets.rs:1072`).
- **Unvollständige Meldungslisten:** Die Meldung von `GUI_SET_VALUE` lässt
  `GUI_KNOB` aus, die von `GUI_ON_CHANGE` nennt 11 von 16 Arten.
- **Cursor-Abfrage:** `GUI_GET_CURSOR$` antwortet englisch („ibeam“ für
  gesetztes „text“), alle anderen gui-Abfragen deutsch.

---

## G. Struktur, Umgebung, doppelte Helfer

### G1 · „Gibt es in diesem Bau nicht“: sieben Sätze neben `bau::fehlt_meldung` — der schlanke Export rät falsch — *bricht etwas*

- **Wo:**
  - Eigene Sätze:
    - `vm_gui.rs:682` GUI_FORM_LOAD/SAVE: „dieser Bau hat kein db-Modul“.
    - `firmata.rs:306-312` und `modbus.rs:297` (seriell): „… gebaut ohne
      --hardware“.
    - `tray.rs:963/980`.
    - `db.rs:202/208` (pg/mysql).
    - `ablage.rs:50/85`, ohne Befehlsnamen.
    - `graphics.rs:2160` (Schriften).
  - `bau::fehlt_im_bau` (`bau.rs:200`) erkennt nur „gibt es in dieser
    Laufzeit nicht“ oder „Unbekannter Befehl“.
  - `dhrt --fehlende` (`main.rs:2515`) ruft jeden Befehl mit 40 NIL und zählt
    nur diese Sätze.
- **Beleg (Code):**
  - `GUI_FORM_LOAD` antwortet in `dhrt-spiel` (Grafik ohne db) **vor** der
    Argumentprüfung mit dem eigenen Satz und gilt darum als vorhanden. Der
    Export (seit 2026.52 von selbst schlank) wählt `dhrt-spiel`, das Programm
    bricht beim ersten `GUI_FORM_LOAD` ab.
  - Ebenso `FIRMATA_PORTS` in mini/konsole/spiel.
  - `MODBUS_RTU`, `TRAY_*` und `DB_OPEN("postgres://…")` prüfen die
    Argumente zuerst: Bei 40 NIL ist das ein Argumentfehler, also
    „vorhanden“.
  - `PDF_IMAGE`/`PDF_PREVIEW` nutzen `fehlt_meldung`, aber erst nach dem
    Lesen der Argumente.
  - `ffi::rufen` (`ffi.rs:1433`) zeigt den richtigen Weg: „Ohne das Feature
    zuerst DAS sagen“.
  - Teil-Features (tray, serial bei firmata/modbus, pg/mysql bei db, db bei
    gui) fehlen in `bau::MODULE`.

  **Lauf nicht möglich:** Schlanke Laufzeiten dieses Stands wurden nicht
  gebaut.
- **Vorschlag:**
  - Alle sieben Stellen auf `bau::fehlt_meldung` umstellen und die
    Feature-Prüfung vor die Argumentprüfung ziehen.
  - Teil-Features als Befehlsliste in `bau.rs`, wie es `midi_ohne_geraet`
    schon ist.
  - Gegenprobe an einem Bau mit nur `graphics`.

### G2 · Zweiter Prozent-Dekodierer im Sprachserver mit dem httpd-Absturz — *bricht etwas*

- **Wo:** `lsp.rs:1534` `prozent_dekodieren` schneidet `&s[i+1..i+3]` aus dem
  **Text**. Daneben steht `kodierung::prozent_auf` (`kodierung.rs:251`, auf
  Bytes); `httpd.rs:187-192` nennt genau diesen Fehler als behoben.
- **Beleg (Lauf):** `dhrt lsp` mit `didOpen` auf `file:///C:/tmp/%aÄ.dh`
  ergibt:
  ```text
  exit 101
  thread 'main' panicked at src\lsp.rs:1540:49:
  end byte index 11 is not a char boundary; it is inside 'Ä' (bytes 10..12 of string)
  ```
  VS Code kodiert Umlaute meist selbst, andere Clients nicht. Der
  Sprachserver läuft nicht unter `panik_fangen`.
- **Vorschlag:** `kodierung::prozent_auf(s, false)` nehmen und die
  Zufallsproben der Netz-Decoder auf die URIs des Sprachservers ausweiten.

### G3 · Umgebungs-Schalter nach sechs Regeln; `umgebung.rs` nicht der einzige Weg — *verwirrt*

- **Wo (Code):** Je nach Variable heißt „an“:
  - **Gesetzt, egal welcher Wert:** `DHRT_NO_WINDOW` (`graphics.rs:2311`),
    `DHRT_OFFSCREEN`, `DHRT_NO_GRAPHICS` (`main.rs:1321`), `DHRT_CHECK_TYPES`,
    `DHRT_JIT_STATS`.
  - **Nur genau `1`:** `DHRT_NO_NATIVE_WINDOWS`, `DHRT_GUI_STATE`,
    `DHRT_INSPECTOR`, `DHRT_LIVE`.
  - **Nicht leer und nicht `0`:** `DHRT_NO_AUDIO` (`audio_backend.rs:29`),
    `DHRT_NO_INPUT`.
  - **Wortlisten 1/ja/true bzw. 0/nein/false:** `DHRT_SYSTEM_DARK` & Co.
  - **Alles außer `aus`:** `DHRT_JIT` (`vm.rs:1134`). `DHRT_JIT=off` oder
    `=0` lässt den Maschinencode an.
  - **Deutsche Werte** `aus` und `privat`, obwohl die Leitlinie in
    `umgebung.rs` englisch sagt.
- **Beleg (Lauf):** `DHRT_NO_AUDIO=0` lässt den Ton an; `DHRT_NO_WINDOW=0`
  meldet „SCREEN: Kein Fenster moeglich“, schaltet also an.
- **Neben `umgebung.rs`:**
  - Rund 30 Stellen lesen `DHRT_*` direkt mit `std::env::var`. `DHRT_SCALE`
    wird viermal mit derselben Zeile geparst (`graphics.rs:2278, 2325, 2894,
    2933`).
  - `DHRT_NO_AUDIO` führt eine eigene Liste alter Namen, weil die Tafel nur
    einen alten Namen kennt.
  - Die Laufzeit liest `DH_IDE_BEISPIELE` (`appstart.rs:77`).
  - `DHRT_START_DIR` wird zweimal mit verschiedenen Regeln ausgewertet
    (`builtins.rs:191`, `vm_gui.rs:2061`).
  - Relative Pfade: `DHRT_RECORD`/`DHRT_PLAYBACK` gelten vom Startort,
    `DHRT_SCREENSHOT`, `DHRT_CONTACT`, `DHRT_GUI_STATE_FILE` und
    `DHRT_OPEN_LOG` vom Ordner der Quelle.
- **Vorschlag:**
  - `umgebung::schalter(name)` mit einer Regel: leer, 0, false, nein, aus und
    off heißen aus.
  - Eine Tafel `(neu, &[alt…])`.
  - Ein Test, der `std::env::var("DHRT_` außerhalb von `umgebung.rs`
    verbietet.
  - `umgebung::pfad(name)` mit einem Bezugsort.

### G4 · Zwei Kalender und eine dritte Kopie — *verwirrt*

- **Wo:**
  - `kalender::parse` (`kalender.rs:49`): genau `JJJJ-MM-TT`; `wochentag` mit
    0 = Montag.
  - `zeit::iso_lesen` (`zeit.rs:159`): `2026-2-3` geht; `wochentag` mit
    1 = Montag.
  - `db.rs:524` `datum_aus_tagen` ist eine Kopie von `zeit.rs:39`.
- **Beleg (Lauf):** `ZEIT_PARSE("2026-2-3")` liefert 2026-02-03;
  `GUI_SET_DATE(dp, "2026-2-3")` meldet „ist kein Datum -- erwartet
  JJJJ-MM-TT“.
- **Vorschlag:** Das gui-Datum über den `zeit`-Leser; db über `zeit`.

### G5 · Netz-Restwege neben `verbinden.rs` — *verwirrt*

- **Wo:**
  - Firmata über TCP (`firmata.rs:314-337`) und `OSC_SEND` (`osc.rs:224`)
    lösen Adressen selbst auf, ohne DNS-Frist und ohne mDNS für `.local`.
    `NET_UDP_SEND` macht dasselbe über `verbinden::adressen`.
  - HTTP und cloud gehen über ureq mit eigenem DNS und eigener
    rustls-Einrichtung (`html.rs:181, 230`).
  - Eine eigene CA-Datei geht nur bei `MQTT_CONNECT`; `WS_CONNECT` übergibt
    fest `None`.
  - HTTP-Kopfzeilen haben drei Prüfer mit drei Regeln (`html.rs:147`,
    `httpd.rs:69`, `smtp.rs:131`) und zwei Leser.
- **Beleg (Code):** `FIRMATA_OPEN("tcp:esp.local:3030")` und `OSC_SEND` an
  `x.local` scheitern unter Linux ohne nss-mdns; `NET_TCP_CONNECT` geht.
- **Vorschlag:** Firmata über `verbinden::tcp`, OSC über
  `verbinden::adressen`; die CA-Option überall gleich (oder nirgends).

### G6 · Doppelte Helfer mit verschiedenem Ergebnis — *innen*

- **Farbtext:** `farbraum::hex_lesen` heißt „EIN Leser“. `DHRT_SYSTEM_ACCENT`
  (`systemaussehen.rs:149`, nur 6 Stellen) und `--- bild`
  (`pruefsammlung.rs:474`) lesen anders; `DHRT_SYSTEM_ACCENT=#F80` wird still
  übergangen.
- **Zufall:** Das Ton-Rauschen hat einen eigenen, nach der Uhr gesäten
  xorshift (`audio.rs:2840`). `RANDOMIZE` wirkt dort nicht, ein Ton-Test ist
  nicht wiederholbar.
- **WAV-Leser:** Es gibt zwei (`sprache.rs:169`, `pruefsammlung.rs:290`); der
  von SPEAK kann WAVE_FORMAT_EXTENSIBLE nicht.
- **Hex und XML:** Die Hex-Ausgabe steht sechsmal da (`builtins.rs:3706,
  4169, 6650`, `db.rs:618, 681`, `paket.rs:107`), das XML-Maskieren zweimal
  (`xml::entity_zu` mit `&apos;`, `wifi.rs:164` mit `&#x27;`).
- **Argument-Helfer:** Rund 12 dünne Aliasse; zwei verschiedene `gi` in
  `vm_gui.rs:112` und `:2122`.

### G7 · Reste der Umsetzung von Runde 1 — *innen*

- **Ton außerhalb `vm_ton.rs`:** `AUDIO_PUSH/POP/DEPTH` stehen in
  `vm_grafik.rs:1022-1034`.
- **Zweite Typliste:** `compiler::is_value_type` (`compiler.rs:6555`) zählt
  `image|sound|sprite_atlas|file|buffer` neben der Typtafel selbst auf.
- **`try_zeit`** (`vm_system.rs:32`) ist laut eigenem Kommentar „reine
  Mathematik“, steht aber als VM-Familie.
- **Rechenkerne ohne Rust-`#[test]`:** animfsm, astar, ecs, controller,
  physics, namensraum, preprocess, tls (neu aus Runde 1). CLAUDE.md
  „Neues Modul“ verlangt sie.
- **Ungenaue Doku:** CLAUDE.md sagt „externe Typen + ihr Default in
  vm.rs/value.rs“, die neutralen Elemente stehen in `model.rs:433`.

---

## H. Doku gegen Code

### H1 · Sammelzeilen im Handbuch nennen falsche Parameternamen — `dhrt pruef parameter` übergeht sie — *verwirrt*

- **Wo:**
  - Sammelzeilen mit falschen Namen:
    - `docs/builtins-core.md:1104-1107` `BUFFER_*(b, pos, wert,
      reihenfolge$)` statt `buffer, position, value, order`.
    - `docs/module-json.md:40` `JSON_APPEND_*(h, pfad$, wert)`.
    - `docs/module-gui.md:2946` `GUI_GET_X/Y/W/H(wdg)` statt `widget`.
    - `TASK_START(funktion, …)`, `WINDOW_OPEN(datei, …)`,
      `DB_QUERY_START(ziel$, …)`, `GUI_TABLE_CELL_ALIGN(tbl, z, s, …)`.
  - Zusammen 31 Befehle, in `docs/en/` mit denselben deutschen Namen.
  - Ursache: Der Regex in `pruef.rs:218` passt nicht auf `NAME_A/B(…)`, und
    `pruef.rs:241` überspringt Klammern mit `"` oder `...`.
- **Beleg (Lauf):**
  - `JSON_APPEND_INT(h, pfad: "", wert: 3)` meldet „kein Parameter 'pfad'.
    Die Parameter heissen h, path, value“.
  - `BUFFER_GET_I16(b, pos: 0)` meldet dasselbe für `pos`.
  - `dhrt pruef` meldet „1501 Codebloecke geprueft … 0 Befund(e)“.
- **Vorschlag:** Sammelzeilen in Einzelnamen aufspalten und Vorgaben mit `"`
  überlesen wie `signatur_params`.

### H2 · `SPLIT$ AS STRING` im Index, ein Test erzwingt es — *verwirrt*

- **Wo:**
  - `daten/builtin_index.json`: `SPLIT$(s, delim) AS STRING`. Die Laufzeit
    liefert ein Feld (`builtins.rs:2471`), das Handbuch sagt `→ ARRAY OF
    STRING` (`docs/builtins-core.md:303`).
  - Der Test `namen.rs:413-425` (`jeder_text_befehl_sagt_es_im_index`)
    verlangt für jedes `NAME$` ein `AS STRING`.
  - `typen.rs:118` weiß es richtig.
- **Beleg (Lauf):** `DIM s AS STRING : s = SPLIT$("a,b", ",")`: `--check`
  meldet nichts, der Lauf bricht ab mit „Zuweisung an 's': Erwartet STRING,
  erhalten ARRAY“. Hover und Signaturhilfe zeigen `AS STRING`.
- **Vorschlag:** `AS ARRAY OF STRING` und eine Ausnahme im Test.

### H3 · Handbuch-Abdeckung und Doku-Aussagen — *verwirrt*

- **Ohne jede Erwähnung in `docs/`:** `IMAGE_CONVOLVE`, `SCROLL`,
  `WINDOW_OPACITY`, `WINDOW_RESIZED`.
- **Ohne Tabellenzeile:** `CHART_NEW`, `CHART_THEME`, `GUI_KNOB`,
  `GUI_TOGGLE`, `GUI_PROGRESS`, `AUDIO_LOFI`, `ERROR_CODE$`, `LOAD_ASSETS`,
  `PRINTERS` (de und en). Deren Parameternamen prüft niemand.
- **Doku verspricht, was der Code nicht tut:**
  - „LOADSOUND cacht“ (`docs/builtins-grafik.md:611`, A7).
  - „Die eine Ausnahme ist `GUI_HIT_TEST`“ (F3).
  - „logisch wie `GUI_GET_X`“ (F2).
  - „Sinnbilder werden nicht gespeichert“ (`docs/module-gui.md:431`, F7).
  - `IMAGE_DRAW_RECT` als „Ausschnitt“ (B8).
- **Vorschlag:** Eine Prüfung „jeder Index-Builtin (ohne Zweitnamen) hat eine
  Tabellenzeile in de und en“, mit Duldungsliste.

---

## I. Abgleich mit dem ersten Bericht

Der erste Bericht sagt im Kopf: „Alle Punkte A bis E und die Einzelfehler
sind umgesetzt.“ Das stimmt für die Mechanik, nicht für die Abdeckung.
Folgende Punkte stehen dort als erledigt und stimmen nicht ganz; jeder ist
oben ein eigener Befund.

| Erster Bericht | steht als | stimmt nicht, weil | hier |
|---|---|---|---|
| A3 / Rang 3: „**eine** Meldung ‚gibt es in dieser Laufzeit nicht‘“, `fehlt_im_bau` | umgesetzt | sieben eigene Sätze, zum Teil nach der Argumentprüfung; `--fehlende` erkennt sie nicht, der schlanke Export rät falsch | G1 |
| A4 / Rang 4: „Ungültig ist ein Fehler mit Befehlsnamen“, getaggte Handles | umgesetzt (getaggte Handles in #611) | 28 Freigeber still bei nie vergebener Nummer; 12 Arten ohne Art; rund 65 Parameter ohne Art (still falsches Ziel); rund 25 Wortlaute | A1–A4 |
| A11 / Rang 8: „**Alle** lesenden Dateibefehle laufen über `resolve_asset_path` und `text_lesen`“, „ein `datei_fehler`“ | umgesetzt | 8 Lader ohne Pfad-Helfer, 6 ohne `text_lesen`, `datei_fehler` nur 5 Aufrufe, neun Wortlaute | C1, C2 |
| A15 / Rang 5: „ein Dekodierer statt zwei“, „ein Netzwerkpaket darf kein Programm beenden“ | umgesetzt | `lsp.rs` hat einen dritten mit dem alten Absturz | G2 |
| A15 / Rang 8: „Ein `verbinden()` … bei NET/WS/MQTT/SMTP“ | umgesetzt | Firmata-TCP und OSC_SEND lösen selbst auf; die CA-Option nur bei MQTT | G5 |
| A5 / Rang 6: „Zeitspannen in ms, Schritt-dt in Sekunden“ | umgesetzt | SPRITE/PARTICLE/ANIM_FSM_UPDATE in ms; vier Lesarten einer Kommazahl; `WINDOW_SET_WAIT_EVENTS` neu und in Sekunden | B1–B3 |
| A10: „`kalender.rs` ruft für Schaltjahr, Monatslänge und Wochentag `zeit.rs` auf“; Leser gleich streng | umgesetzt | zwei Leser mit verschiedener Strenge, zwei Wochentag-Zählungen, Kopie in db.rs | G4 |
| A14 / „Optionswörter zweisprachig über Tabellen“ | umgesetzt | kein gemeinsamer Leser; CHART_THEME, GUI_SOUND, PDF-Schriftnamen, TEXT_VISUAL$ nur deutsch, GUI/UI_THEME_PRESET, BLEND_MODE nur englisch; Ausgabe je Modul in anderer Sprache | E2 |
| A7: Farben mit Deckkraft | umgesetzt (SPRITE_TINT) | IMAGE_TINT, UI_THEME_SET lehnen ab, PDF_COLOR verwirft still | B6 |
| A8 / Rang 10: „eine Lautstärke-Regel“ | umgesetzt (Pan) | GUI_SOUND 0..100 | B7 |
| A6 / Rang 7: „nach außen logisch“, Pixel-Abfragen mit `_SCREEN_` | teilweise | POS_AT, WINDOW_AT in Pixeln; Lage-Abfragen mit zwei Bezugspunkten | F2, F3 |
| A18 / Rang 7: „Ein Schlüssel-Setter-Helfer mit englischen Zweitnamen und `GUI_<W>_GET`“ | umgesetzt | 35 Setter ohne Abfrage; Dock und Glanz neben der Tafel; die `.dhform` folgt der Tafel nicht | F1, F7 |
| B8 / „Umgebungsvariablen-Leitlinie“ | umgesetzt | sechs Wahrheitsregeln, rund 30 direkte Leser, deutsche Werte, zwei Bezugsorte | G3 |
| A2 / Rang 1: „**eine** Meldungsform `NAME: erwartet X, erhalten Y (Argument n)`“ | umgesetzt | die reine Familie nennt die Stelle nie (871 Aufrufe); 29 ohne „erhalten“; vier freie Formen; sieben Formen der Argumentzahl | C4, D4 |
| A1: `arg_schalter` „alles andere ist ein Fehler“, überall | umgesetzt | XLSX_BOLD, MQTT_WILL, VIDEO_LOOP, GUI_SLIDER_SET/GUI_DOCK_SET; FORMAT$ `%d` schneidet ab | C4, C7 |
| E4 / Rang 9: „`dhrt pruef parameter` prüft jeden Befehl einer Zeile“ | umgesetzt | Sammelzeilen `NAME_A/B(…)` und Zeilen mit `"`/`...` werden übergangen (31 Befehle falsch) | H1 |
| E2: „Index verspricht, was der Code nicht tut“ | umgesetzt (die Signaturen aus E2) | `SPLIT$ AS STRING`, durch einen Test festgeschrieben | H2 |
| B1/B2 / Rang 2: Meldungen mit dem geschriebenen Namen | umgesetzt | gilt für Builtins; eigene Funktionen klein/groß, Sammelnamen (`MIDI_SEND`, `SCENE_SET`), Modulnamen vorn | C3, D3 |
| A12: „Ausreißer in der Doku nennen“ | umgesetzt | `GUI_ICON_CLICKED` fehlt in Regel 12 | B9 |

**Als offen markiert und weiter offen** (kein neuer Befund, nur zur
Vollständigkeit):
- Rückgabetypen und eine Signaturform im Index (Rang 9, hier E6).
- Die Bausteine aus A18 (Rang 7).

**In dieser Runde als erledigt bestätigt** (nur, was ein Durchgang wirklich
nachgesehen hat; der Rest des ersten Berichts wurde nicht einzeln
nachgeprüft):
- A1: die Zahl- und Schalterregeln selbst, alle Familien über `argument.rs`.
- A13: die Byte-Befehle (`*_BYTES`/BUFFER) gibt es überall.
- A16: Gerätelisten als ARRAY, bis auf die Altformen in C5.
- C1: `DHRT_NO_AUDIO` samt der alten Namen rechnet stumm.
- D1: `__comp_iter` und `sort` sind vom Merken ausgenommen.
- D2: Panics an Builtins werden zu „interner Fehler der Laufzeit“; die
  Familiennummern stimmen.
- D5: die Typtafel als eine Quelle.
- Rang 5: Die Argumentzahl prüft inzwischen der Compiler.
- Rang 10: ein WAV-Schreiber.

---

## J. Grenzen dieser Prüfung

- **macOS und Linux** liefen nicht. Am Code sind die `cfg(target_os)`-Zweige
  gelesen (Schriftpfade, Ortszeit, Tastennamen, Kamera, Tray). Ein Befund,
  der nur dort auftritt, ist darum nicht ausgeschlossen. Die
  Warnungsfreiheit unter macOS ist weiter ungeprüft.
- **Schlanke Laufzeiten** (`dhrt-mini`, `-spiel`, `-konsole`) dieses Stands
  wurden nicht gebaut; G1 ist nur am Code belegt.
- **Hardware** (seriell, Firmata, USB, BT, MIDI-Port, Webcam) und echte
  Netzdienste (SMTP-Server, PostgreSQL/MySQL) liefen nicht; Befunde dort sind
  Code.
- **Zählungen** (Literale, Parameter, Signaturen) stammen aus Skripten über
  Quelltext und Index. Sie sind auf ±5 % genau, weil Einzeiler und
  Makro-Arme schwer abzugrenzen sind; jede genannte Einzelstelle ist geprüft.

---

## K. Geprüft und einheitlich

Das gehört zur Antwort „aus einem Guss“ dazu. Hier ist die erste Runde ganz
angekommen.

- **Zahlen und Schalter** (`argument.rs`): INTEGER nimmt eine glatte
  Kommazahl, 2.5 gibt überall denselben Hinweis. Grafik-Koordinaten schneiden
  dokumentiert ab. Kein stilles Wandeln von Text zu Zahl; `Value::truthy` gibt
  es nur noch im Debugger.
- **Umlaute in Meldungen:** keine (`ungueltig` 135/0, `ausserhalb` 89/0).
  Formen wie `NAME():`, „Fehler in NAME“ oder ein klein geschriebener Befehl
  vorn kommen nicht vor. Englische Meldungstexte im Code gibt es praktisch
  keine.
- **Stelle der Argumente** wird überall ab 1 gezählt.
- **Der geschriebene Name bei Builtins** greift beim Übersetzen und zur
  Laufzeit. `datei:zeile` steht in jeder Laufprobe, auch über FUNCREF,
  Lambda, Methode und Rückruf. Alle Ausgabewege gehen durch `meldung::t`
  (Konsole, `--check`, Sprachserver, Debugger, FFI).
- **Katalog:** Die Platzhalter stimmen in allen 2341 Zeilen.
- **Handles:**
  - Laden, das scheitert, ist überall ein Fehler (20 Lader).
  - Doppelt freigeben ist überall still.
  - Plätze werden nie neu vergeben.
  - Wo Art und Signatur zusammenkommen, greift die Prüfung zur Laufzeit und
    in `--check` gleich.
  - Alte und neue Namen tragen dieselben Arten.
  - Die gui-Grabsteine sind einheitlich.
- **Farbe:** die Deckkraft-Regel an einer Stelle (`farbraum::rgba`), ein
  Farbtext-Leser für Befehle, Stildatei, `.dhform` und Bindung.
- **Uhren und Medien:** `MILLIS` und `TIMER` sind eine Uhr. Medienlagen
  zählen in Sekunden als FLOAT. Lautstärke ist 0..1 mit einem Leser, Pan
  einheitlich -1..1.
- **Winkel:** Auf dem Schirm Grad im Uhrzeigersinn, in der Mathematik
  Bogenmaß.
- **Maus und Touch** laufen über den SCREEN-Maßstab.
- **Zählen:** Elemente ab 0, „keins“ = -1, „nicht gefunden“ = -1; die
  dokumentierten Ausnahmen halten.
- **Netz:** TCP über `verbinden::tcp` (NET, WS, MQTT, SMTP, Modbus) mit
  demselben Satz bei Scheitern; TLS über `tls.rs` (WS, MQTT, SMTP, DB).
- **Gemeinsame Helfer:** Base64, CSV, WAV-Schreiber und
  Prozent-Dekodierung gibt es je einmal (bis auf den Sprachserver).
- **Typtafel und Familien:** Die Typtafel speist Präprozessor, `handle` und
  `value`. Die Familien 1–33 plus builtins passen zu `BUILTIN_FAMILIEN = 34`;
  abgesagt wird nur am Namen, die zwei argumentabhängigen Fälle sind
  ausgenommen. Die `pub(super)`-Regel wird eingehalten.
- **Index gegen Code:**
  - Die Argumentzahl stimmt in 910 Armen, bis auf CSV_LOAD/CSV_SAVE.
  - Einzelne Tabellenzeilen stimmen mit dem Index.
  - `typen::builtin_typ` widerspricht dem Index nirgends.
- **Optionswörter mit einem Leser:** Die Optionswörter von Schriftstil,
  Widget-Einstellungen, Wellenformen, GPIO, Kodierungen und Zeitteilen haben
  je einen zweisprachigen Leser mit Fehler und Liste.
- **gui:**
  - Eine falsche Widget-Art ist überall derselbe Fehler.
  - Die 19 Einstellungs-Arten lösen Schlüssel gleich auf und haben ihre
    Abfrage.
  - Programmseitige Setzer lösen kein `GUI_CHANGED` aus (bis auf F5).
  - `bild_in` steht überall, wo die Uhr zählt.
  - Beim Tastenverbrauch ist kein Verstoß belegt.
  - Die übrigen Popups fragen `grenze`.

---

## Rangliste: was sich am meisten lohnt

Gewichtet wie im ersten Bericht: „wie viele Befunde verschwinden“ × „wie
schwer“ ÷ Aufwand. Anders als in Runde 1 heißt der Schlüssel fast überall:
**zur Regel eine Prüfung bauen, die die Abdeckung misst** -- sonst bleibt die
nächste Lücke wieder unbemerkt.

1. **Handle-Arten vollständig** (A1–A4):
   - Die 12 fehlenden Arten in die Typtafel.
   - Jeder Handle-Parameter mit Art, gemessen nicht am Namen, sondern daran,
     welcher Getter ihn liest.
   - Ein `handle::griff` für alle Wortlaute.
   - Alle Freigeber über `schon_frei`.
2. **Ein Öffner für Dateien** (C1, C2): `resolve_asset_path`, `text_lesen`
   und `datei_fehler` an allen Ladern. Dazu eine Prüfung, die `std::fs::read*`
   in Builtin-Armen außerhalb des Öffners meldet.
3. **Feature-Meldung vor der Argumentprüfung** (G1): sieben Stellen auf
   `bau::fehlt_meldung`, Teil-Features in `bau.rs`, eine Gegenprobe an einem
   Bau mit nur `graphics`.
4. **`.dhform` aus der Tafel** (F1, F7): Form schreiben und lesen über
   `gui_einstellungen.rs`, ein Rundweg-Test über alle Schlüssel, Handles
   weglassen.
5. **Sprachserver-Dekodierer** (G2): eine Zeile, dazu die Zufallsprobe auf
   die URIs des Sprachservers.
6. **gui-Lagen festlegen** (F2, F3): ein Bezugspunkt für alle Lage-Abfragen,
   Pixel nur unter `_SCREEN_`, die Doku je Befehl.
7. **Bild-Schritt und ms-Leser** (B1–B3): `*_STEP` in Sekunden,
   `argument::ms` für alle `…_ms`, `bild_schritt_s` für alle
   Sekunden-Schritte.
8. **Prüfwerkzeuge schärfen** (D1, D2, H1, H2, E6):
   - das Meldungs-Orakel statt der Wortliste,
   - verwaiste Vorlagen als Regex,
   - Sammelzeilen aufspalten,
   - Rückgabetypen neu/alt gleich,
   - `SPLIT$` richtig.
9. **Optionswörter** (E2): ein `optionswort`-Helfer mit einer Ausgabesprache,
   die einsprachigen Tafeln ergänzen.
10. **Zweitnamen für Parameter je Befehl** (E1), damit `RGB(result: …)` ein
    Fehler wird.

**Knapp dahinter:**
- `umgebung::schalter` (G3),
- eine Deckkraft-Skala (B6),
- `GUI_CHANGED` aus `on_change` (F4),
- der Richtext-Text in einem Feld (F6),
- die halb umbenannten Familien (E3),
- die kleinen Einzelfehler C6, C7, C8, A6; jeder davon eine Stunde Arbeit
  samt Prüffall mit Gegenprobe.
