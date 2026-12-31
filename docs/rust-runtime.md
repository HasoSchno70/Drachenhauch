# Native Rust-Runtime (raylib) — Migration

> **⚠️ Lesehinweis (Stufe B).** Dieses Dokument beschreibt die Migration *und*
> verweist vielfach auf die damalige Verifikation „bit-identisch zu den
> Python-Pfaden" (Tree-Walker / Python-VM / Cython-VM) und auf
> `interpreter.py`/`vm.py`/`serialize.py`. Diese Python-Pfade und -Dateien sind
> **alle entfernt** — `dhrt` ist heute die **einzige** Runtime und kompiliert den
> Quelltext selbst. Korrektheit sichern jetzt die **Pruefsammlungen**
> (`tests/pruef/*.dhtest`, `dhrt test tests/pruef`) + Rust-`#[test]`s. Die „bit-identisch"-Stellen unten sind also historische
> Port-Verifikations-Notizen, kein aktueller Mehr-Pfad-Zustand.

Das Ziel war zunächst bescheiden: ein **vierter** Ausführungspfad neben
Tree-Walker, Python-VM und Cython-VM — eine **native Rust-Runtime**, die
denselben Bytecode ausführt und (später) Grafik über **raylib** rendert. Die
Python-Toolchain (Lexer → Parser → Compiler) sollte unverändert bleiben, Rust
nur die Ausführung des kompilierten `Module`s übernehmen. Am Ende blieb von
den vier Pfaden genau einer übrig, und der bringt sein Frontend selbst mit.

## Migrationsplan (inkrementell, nichts wegwerfen)

1. **Bytecode-Format einfrieren/serialisieren** — `.dhc` schreiben (Python) +
   lesen (Rust). ✅ *erledigt (Spike)*
2. **Rust-VM-Kern** — Dispatch-Schleife + Skalar-Ops + Control-Flow. Test:
   Konsolen-Programme, `stdout == Python-VM`. ✅ *erledigt (Spike)*
3. Strings/Arrays/Maps/Structs in Rust nachziehen (echte Rust-Typen statt
   geboxt — die Typ-Strenge von Drachenhauch hilft). ✅ *erledigt*
4. raylib einbinden, Grafik-Builtins nach Rust. ✅ *erledigt (Core-2D)*
5. Module portieren (gui/ui/physics …). ✅ *erledigt — ALLE Module nativ inkl.
   ui (komplett, mit UI_TABLE) + gui (komplett, mit GUI_TABLE + Callbacks)*
6. 3D-Builtins auf raylibs Mesh/Kamera-API. ✅ *Core-Primitive erledigt (`g3d`)*
7. Editor: „Export → native Exe bundeln". ✅ *erledigt (Bytecode + Assets in
   eine standalone `.exe` gebündelt — siehe unten)*

**Dev-Run-Loop** (quer zu den Schritten): `dhrt run <datei.dh>` — ein
Befehl, der die Quelle selbst uebersetzt und ausfuehrt. ✅ *erledigt* (siehe
unten; bis 2026-09-21 gab es davor noch den Python-Starter `dhrun.py`).

## Offen / nächste Schritte (Stand 2026-06-01)

Schritte 1–6 fertig; zusätzlich nativ: **Audio inkl. echter FFT** (`AUDIO_FFT`),
**Game-Loop** (`DELTA`/`FPS`/`SETFPS`/`SET_FULLSCREEN`/`SETWINDOWTITLE`/
`SAVESCREENSHOT`; raylibs eigenes Bildschirmfoto auf F12 ist abgeschaltet, F12 gehört dem Programm), **Shader/Post-Processing** (`SHADER_LOAD`/`SET`/`SET2`/`SET3`/
`POSTFX`, CRT/Bloom/Vignette), **TTF-Fonts** (`LOADFONT`/`SETFONT`/
`TEXT_SPACING`). Die native Runtime deckt damit ein komplettes
2D/3D-Spiel mit Sound, Menüs/Tabellen und GPU-Effekten ab.

**Lohnende nächste Hebel (raylib bietet noch mehr):**
- **3D-Stack vollständig:** Modelle, GenMesh inkl. Heightmap, Texturen,
  **Normal-Maps**, **PBR + analytisches IBL** (`LIGHT_ENV`) **+ echtes
  HDR-Cubemap-IBL** (`LIGHT_ENV_HDR`), Billboards, Ray-Kollision/Picking,
  Beleuchtung, **Fog**, **Schatten**, **Kamera-Modi** — siehe unten.
- 2D-Politur **erledigt (2026-06-04):** 2D-Extras (`LINEW`/`BOXROUND`/`RECTROUND`/
  `GRADIENTV`/`GRADIENTH`/`SPLINE`, dual-path), Blend-Modes (`BLEND_MODE`, nativ),
  prozedurale Texturen (`GENTEX_PERLIN`/`GRADIENT`/`CHECKED`/`COLOR`, nativ),
  Clipboard + Drag&Drop (`CLIPBOARD_GET/SET`, `FILES_DROPPED`/`FILE_DROPPED`,
  nativ), **Render-Targets** (`RENDERTARGET_NEW`/`BEGIN`/`END`/`DRAW`, dual-path —
  dhrt: eigener Command-Buffer pro Target, beim FLIP vor der Hauptszene auf die
  RenderTexture gerendert). Sound-Pan existiert bereits (`AUDIO_PAN`). Demos
  `examples/100_2d_extras.dh`, `101_blend_gentex.dh`, `102_render_target.dh`.
- **Noch offen (klein):** Sound-Aliase (`LoadSoundAlias`, ueberlappende Wiedergabe
  desselben Sounds); Render-Target-Trails (aktuell pro Frame transparent gecleart).

**Voll-Native-Portierung (laufend):** Ziel ist, ALLE Module nativ zu machen,
sodass nur die Editoren Python brauchen. Schwere/optionale Module sind dabei
feature-gated (Standard-`.exe` bleibt schlank).

- **Phase 1 — ERLEDIGT (Spiel-Logik, always-on):** `regex` (Crate `regex`,
  Pattern-Cache, `\1`→`${1}`-Replacement-Übersetzung), `tiled` (TILED_*, 36 —
  JSON-Loader via serde_json, Properties, Objekte, Bulk-Ops inkl. Flood-Fill),
  `tile_collide` (TILE_*, 4 — Box-Sweep-Port), `controller` (CHAR_*, 24 —
  Platformer-Physik). Alle bit-identisch zu den Python-Pfaden verifiziert
  (`tiled`/`tile_collide`/`controller` gegen `examples/levels/level1.json`,
  `examples/77_tiled_platformer.dh` rendert nativ).
- **Phase 2 — ERLEDIGT (erweitertes `audio`, `graphics`-Gate):** AUDIO_* (27 —
  Mixer-Lifecycle, Channel-Playback mit Volume/Pan/Pause/Resume/Stop,
  Music-Streaming mit Volume/Position/Queue, Ton-Generierung AUDIO_TONE/
  AUDIO_NOISE via In-RAM-WAV → `new_wave_from_memory`/`new_sound_from_wave`).
  Funktional (Audio gehoert nicht zur bit-identischen Garantie). SOUND/
  AUDIO_CHANNEL = INTEGER-Handles; raylib hat keine eigenstaendigen Mixer-Channels, daher
  steuert ein „Channel" die Wiedergabe genau seines Sounds (Volume per Handle
  getrackt, da raylib keinen Getter hat). Fade/loops=N werden vereinfacht
  (raylib kann das nicht direkt). *(Stand 2026-06-01, also vor dem
  Backend-Wechsel: seit dem 13.06. laeuft Audio auf Kira, und dort sind
  Fades native Tweens und `loops=N` in der `AUDIO_*`-Familie umgesetzt.)*

### Audio-Backend: Kira (cpal) — loeste 2026-06-13 raylib-Audio ab

raylib-Audio hatte eine strukturelle Schwaeche: **Musik-Streaming wurde per
`UpdateMusicStream` aus dem Game-Loop (FLIP) nachgefuellt** — bei schweren
Frames konnte der Puffer unterlaufen → Knacken.

Das Audio-Backend laeuft daher auf **[Kira](https://crates.io/crates/kira)**
(cpal) in [`src/audio.rs`](../rust/drachenhauch_runtime/src/audio.rs): eigener Audio-
Thread, vollstaendig vom Game-Loop entkoppelt (kein Stottern), native Tweens
fuer Fades/Pan, FFT-Tap als Effect am Main-Track (ersetzt raylibs
`AttachAudioMixedProcessor`), MOD/XM via reinem Rust-Player (`xmrs`/
`xmrsplayer` — kein C). Eingebunden mit `--features graphics` (raylib bleibt
fuer Fenster/GL/Input). Volume ist bei Kira in Dezibel (`db()`-Helfer), Pan
−1..1; `vm.rs` ruft die Audio-API unveraendert.

**Tracker-Module** werden in **Echtzeit gestreamt**: ein Kira-Custom-`Sound`
(`ModuleSound`) pollt den reinen Rust-Player `xmrs` pro Audio-Block auf dem
Audio-Thread. Sofort geladen (kein Vorab-Render), exaktes Endlos-Loopen (der
Player zaehlt die Loops via `set_max_loop_count`), wenig RAM. Steuerung
(Volume/Fade/Pitch/Pause/Stop/Position) ueber `Arc<ModShared>`-Atomics; ein
Pitch-Resampler (fraktionale Leseposition + lineare Interpolation) und eine
Volume-Ramp (klickfreie Fades) sitzen im Sound. Das Modul wird beim Start
geleakt (`Box::into_raw` → `'static`-Borrow fuer den Player) und vom Sound im
`Drop` wieder freigegeben (Player zuerst fallen lassen, dann `Box::from_raw`).
Stream-Formate (ogg/mp3/wav/flac) streamen via Kira von Platte.

Naheliegende Ausbauten dank Kira (Mixer-Tracks/Effekte): **Busse**
(SFX-/Musik-Master getrennt) und **Echtzeit-Effekte** (Filter/Reverb/Delay als
neue Builtins, z.B. fuer SID-Charakter ohne Buffer-Bake).
- **Phase 3 — ERLEDIGT (Daten/Netz, feature-gated):**
  - `db` (DB_*, 17, Feature `db` → `rusqlite` bundled): SQLite, `?`-Binding,
    DB_QUERY laedt Zeilen eager (vermeidet self-referenzielle Cursor). DB_CONN/
    DB_RESULT = INTEGER-Handles. **Bit-identisch** verifiziert (CRUD, rowid,
    typed Getter, rowcount).
  - `net` (NET_*, 19, Feature `net`, nur stdlib `std::net`): TCP-Listener/
    -Sockets + UDP, non-blocking default, INTEGER-Handles. Loopback verifiziert.
  - `html` (HTTP_*/HTML_*/URL_*, 10, Feature `http` → `ureq`+rustls): HTTP
    GET/POST/DOWNLOAD (https/TLS), URL-Encode/Decode, HTML-Text/Tag-Find/Attr
    als handgeschriebener Scanner. HTTP_GET verifiziert (Status 200, Body), HTML-
    Parsing bit-identisch (ausser Non-ASCII-Konsolen-Encoding -- wie CRLF ein
    OS-Artefakt).
  - **Cargo-Features:** `db`/`net`/`http` + Aggregat `full`. `build_runtime.py`
    baut Standard-Dev `graphics db net http` (`--no-data` laesst sie weg).
    Wenn ein Feature fehlt, liefert der Builtin den „nicht verfuegbar"-Fehler.
- **Phase 4 — ERLEDIGT (Hardware/IoT, feature-gated):**
  - `serial` (SERIAL_*, 10, Feature `serial` → `serialport`): RS-232/USB-COM.
    Ports/Open/Read/Write/Readline/Available/Flush/Timeout. Nativ COM1 erkannt.
  - `usb` (USB_*, 9, Feature `usb` → `hidapi`): HID. List/Open/Open_Path/Read/
    Write/Product/Manufacturer/Serial. latin-1-Byte<->STRING. Geraete gelistet.
  - `wifi` (WIFI_*, 8, Feature `wifi`, Windows via `netsh wlan`, Linux via
    `nmcli`, macOS via `networksetup`/`airport`): Available/Current/Signal/
    Scan/Connect/Disconnect/Profiles/Delete. Windows-Zweig verifiziert;
    Linux/macOS neu (2026-07, Cross-Platform-Migration Phase 3) und NICHT
    auf echter Hardware getestet, siehe docs/module-wifi.md.
  - `bt` (BT_*, 8, Feature `bt` → `btleplug`+`tokio`): BLE, async->sync ueber
    globale tokio-Runtime (block_on pro Aufruf). Scan/Connect/Services/
    Characteristics/Read/Write, latin-1. **BT_SCAN fand reale BLE-Geraete** (mit
    RSSI). Adresse->Peripheral aus letztem Scan fuer BT_CONNECT.
  - Handles = INTEGER-Index in cfg-gated VM-Vecs. `build_runtime.py --hardware`
    nimmt sie dazu. Default-Dev-Build laesst Hardware weg (haelt die schweren
    Deps tokio/btleplug/windows aus dem Normal-Build).
  - **Frueh-Warnung beim IMPORT:** Importiert ein Programm ein Hardware-Modul,
    das dem aktuellen Build fehlt, warnt dhrt schon beim IMPORT — `dhrt run`
    auf stderr vor dem Lauf, `dhrt --check` als `severity:"warning"` auf der
    IMPORT-Zeile (Editor-Marker). Der Laufzeitfehler beim ersten Aufruf bleibt
    zusaetzlich (`vm.rs::unknown_builtin_msg`). Logik in `preprocess.rs`
    (`missing_hardware_modules` / `missing_hardware_imports_with_lines`).

### Warnungen von `dhrt --check`

Beide blockieren nicht (`severity:"warning"`), beide zeigen im Editor als Marker:

- **Verdeckte Konstante:** eine lokale Variable heißt wie eine globale CONST
  (oder eine lokale CONST mit anderem Wert).
- **Zweites `DIM` desselben Namens mit anderem Typ.** Die Wirkung ist je nach
  Ebene verschieden und in beiden Fällen still: im Hauptprogramm gewinnt die
  zuletzt *ausgeführte* Deklaration (die Variable wechselt zur Laufzeit den
  Typ), in einer Funktion die **erste** (`Ctx::declare_local` liefert den
  vorhandenen Slot zurück und verwirft den neuen Typ). Der Fehler platzt dann
  weit entfernt (`Array-Index muss INTEGER sein, erhalten FLOAT`) und ist dort
  seiner Ursache nicht mehr anzusehen. Gleicher Name **mit gleichem Typ**
  meldet sich seit 2026-09-30 ebenfalls, aber nur, wenn es eine ZWEITE
  `DIM`-Anweisung ist und der Block des ersten sie umschließt (beide oben,
  oder das erste oben und das zweite in einem IF darunter) -- in der IDE
  überschrieb so ein neues `DIM miGross` das alte, und dessen Kürzel löste
  den falschen Menüpunkt aus. Still bleiben `DIM` im Schleifenkörper (eine
  Anweisung) und `DIM` in zwei getrennten Blöcken (zwei IF hintereinander:
  eine Hilfsvariable, `dim_noch_offen`). Ein lokales `DIM`, das
  ein Global verdeckt, ist ebenfalls kein Fall dafür (anderer
  Geltungsbereich). Vergleich ohne Rücksicht auf Groß-/Kleinschreibung, weil
  Drachenhauch sie nicht unterscheidet. Logik: `compiler.rs::warn_dim_typ_wechsel`
  (Zustand je `Ctx`, also automatisch pro Funktion getrennt), Tests
  `tests/pruef/werkzeugkette/dhrt_check.dhtest`.

**Voll-Native-Portierung KOMPLETT (2026-06-03):** alle 12 zuvor Python-only-
Module laufen jetzt nativ in dhrt. Nur die Editoren brauchten damals noch
Python (seit 2026-09-21 auch sie nicht mehr).

### Echtes HDR-Cubemap-IBL (`LIGHT_ENV_HDR`) — erledigt

Ersetzt die analytische `LIGHT_ENV`-Näherung durch echte Environment-Maps aus
einem `.hdr`. Port von raylibs `shaders_basic_pbr` / learnopengl-IBL, rein über
raylib-rs `ffi`/`rlgl` (wie das Shadow-Mapping). Builtin
**`LIGHT_ENV_HDR(pfad$ [, intensität])`** (native-only). Pipeline einmalig in
[`graphics.rs`](../rust/drachenhauch_runtime/src/graphics.rs) (`light_env_hdr()`):

1. **`.hdr` laden** — eigener Radiance-RGBE-Dekoder (`load_hdr_rgbe`) → RGBA32F
   2D-Float-Textur via `rlLoadTexture`. (Nötig, weil raylib-sys **ohne**
   `SUPPORT_FILEFORMAT_HDR` gebaut ist — `LoadImage("*.hdr")` schlägt fehl.)
2. **equirect → Cubemap** (512², `ibl_render_cube` + `EQUIRECT_FS`, 6 Faces über
   `rlLoadDrawCube`).
3. **Irradiance-Cubemap** (32², `IRRADIANCE_FS`-Convolution) — diffuse IBL.
4. **Prefilter-Cubemap** (128² + Roughness-Mips, `PREFILTER_FS` GGX-Importance) —
   specular IBL.
5. **BRDF-LUT** (512², 2D, `BRDF_FS` + `rlLoadDrawQuad`) — einmalig.
6. **PBR-`LIGHT_FS`** um `samplerCube irradianceMap/prefilterMap` +
   `sampler2D brdfLUT` + **`useIBLMaps`-Gate** erweitert. Gesetzt → echte Maps
   (`texture(irradianceMap,N)`, `textureLod(prefilterMap,R,rough·4)`,
   `texture(brdfLUT,vec2(NoV,rough))`); sonst der **bestehende analytische
   `LIGHT_ENV`-Pfad** (Default `useIBLMaps=0` → kein `.hdr` nötig, alle Demos
   unverändert). `envIntensity` bleibt das gemeinsame An/Aus-Gate.

Maps liegen als GL-Texturen in `Graphics` (`ibl_irradiance/_prefilter/_brdf`),
werden in `render_scene` im Draw-Kontext an die Slots 11/12/13 gebunden (Cubemaps
via `rlEnableTextureCubemap`, BRDF-LUT 2D via `rlEnableTexture`; Material-Maps
nutzen 0..2, Shadow 10 → kein Clash). Dispatch `"light_env_hdr"` in
[`vm.rs`](../rust/drachenhauch_runtime/src/vm.rs), native-only-Stub in
`g3d.py`.

**Drei rlgl-Stolpersteine** (für Nachbauten):
- `rlFramebufferAttach` endet mit `glBindFramebuffer(0)` → **nach jedem Attach das
  FBO neu `rlEnableFramebuffer`** (sonst landet der Cube auf dem Screen, Cubemap
  bleibt schwarz).
- Leere **Float-Cubemaps** (R32/R16) werden von `rlLoadTextureCubemap` abgelehnt →
  **R8G8B8A8** (LDR; sehr helle Werte clampen, für Reflexionen ausreichend).
- Prefilter-Cubemap braucht den **vollen Mip-Chain** (128→1 = 8 Level), sonst ist
  sie mit `LINEAR_MIPMAP_LINEAR` nicht *mipmap-complete* und sampelt komplett
  schwarz; prefiltert werden nur die ersten 5 Roughness-Level
  (`MAX_REFLECTION_LOD=4`).

**Skybox** `SKYBOX(an)` zeichnet die env-Cubemap zusätzlich als sichtbaren 3D-
Hintergrund (eigener `SKYBOX_VS/FS`; `mat3(matView)` entfernt die Translation →
kamerazentriert/unendlich; als erstes im 3D-Pass mit `rlDisableDepthMask` +
`rlDisableBackfaceCulling`, Modelle zeichnen darüber). Die env-Cubemap wird dafür
nach der IBL-Generierung aufbewahrt (`ibl_env`). Ohne `LIGHT_ENV_HDR` ein No-Op.

Demo [examples/99_ibl_hdr.dh](../examples/99_ibl_hdr.dh): Reihe Chrom-Metallkugeln
(`MODEL_PBR` metalness 1, Roughness-Verlauf) spiegeln das HDRI **vor der als
Skybox sichtbaren Umgebung**; `FILEEXISTS`-Guard fällt ohne `.hdr` auf
analytisches `LIGHT_ENV` zurück. **Asset:**
`dhrt run examples/assets/download_hdri.dh` holt ein CC0-1k-HDRI (Poly Haven,
kloofendal_43d_clear) als `examples/assets/ibl_env.hdr` (gitignored). Per
Screenshot verifiziert (Spiegel→diffus über die Roughness-Reihe). Bit-Identität
entfällt (GPU/3D); analytisches `96_ibl` bleibt unverändert.

## Dev-Run-Loop: `dhrt run`

Für schnelles Iterieren beim Coden reicht ein Befehl:

```
dhrt run examples\30_shapes.dh
```

`dhrt` bringt sein eigenes Frontend mit (preprocess → lex → parse → compile →
VM, alles in Rust) — **kein Python, keine `.dhc` auf der Platte**. Gestartet
wird im Verzeichnis der Quelldatei (damit relative Asset-Pfade wie
`LOADIMAGE("assets/…")` stimmen); den Ort des Aufrufers hinterlegt `dhrt` als
`DHRT_START_DIR`. Argumente fürs Programm stehen hinter `--`
(`dhrt run spiel.dh -- level2`); `dhrt run --bilder N datei.dh` beendet das
Programm nach N Bildern von selbst. `dhrt datei.dh` ohne `run` tut dasselbe.

Bis 2026-09-21 gab es davor den Python-Starter `dhrun.py` (`--native`); er ist
mit der Python-Werkzeugkette entfernt.

**In der IDE** (`dhrt run ide/ide.dh`, siehe [ide.md](ide.md)): F5 startet
das Programm als eigenen `dhrt run`-Prozess; Output und Laufzeitfehler
(`datei.dh:Zeile`) landen in der Ausgabe, ein Doppelklick auf eine solche
Zeile springt an die Stelle.

### Laufzeitfehler mit Zeilennummer

Der Compiler stempelt pro Bytecode-Instruktion die **Quell-Zeile** in ein zu
`code` paralleles `lines`-Array (in der `.dhc` als `"lines"`). Die Rust-VM
merkt sich die Zeile der zuletzt ausgeführten Instruktion (`Vm.cur_line`); bei
einem propagierenden Fehler bleibt die **innerste** fehlschlagende Zeile
stehen. `dhrt run` kennt den Quell-Dateinamen, sodass die Meldung lautet:

```
spiel.dh:42: Laufzeitfehler: Index 10 ausserhalb [0..2] in Dimension 1
```

`dhrt <datei.dhc>` ohne Label nutzt den `.dhc`-Pfad. Zeile `0` (untracked) →
Meldung ohne Zeilenangabe.

**Compile-Fehler** (vor der Ausführung) tragen ebenfalls die Zeile, in der sie
entstehen — Parser-Fehler wie Übersetzungsfehler (z. B. eine doppelt
deklarierte SUB). `dhrt --check datei.dh` meldet sie als JSON, ohne das
Programm zu starten. Die Zeile ist die in ihrer eigenen Datei; liegt der
Befund in einer per IMPORT eingebundenen, nennt `file` deren Pfad.

### Meldungen auf Englisch (`DHRT_LANG=en`)

Ohne Einstellung spricht dhrt die Sprache des Systems: Deutsch auf einem
deutschen System, sonst Englisch (seit 2026.52; vorher immer Deutsch).
`DHRT_LANG=de` oder `DHRT_LANG=en` (auch `en_US` usw.) legt die Sprache fest.
Ein Programm fragt sie mit `RUNTIME_LANGUAGE$()`, die des Systems mit
`SYSTEM_LANGUAGE$()`. Englisch sieht so aus:

```
game.dh:42: Runtime error: Index 10 outside [0..2] in dimension 1
game.dh:3: Parse error (12): Expected END IF, reached the end of the program
```

Die Meldungen entstehen im Code weiter deutsch; übersetzt wird erst dort, wo
sie den Menschen erreichen: Konsole (`dhrt run`), `dhrt --check`, Sprachserver
(`dhrt lsp`), `CODE_CHECK$` und Debugger (`dhrt debug`). Der Katalog
[`daten/meldungen.en.txt`](../daten/meldungen.en.txt) hat je Zeile eine
deutsche Vorlage, einen Tabulator und die englische Fassung; `{}` steht für
ein eingesetztes Stück (im Englischen auch `{2}` für eine andere
Reihenfolge). Was ein Platzhalter einfängt, wird seinerseits übersetzt —
darum genügen für zusammengesetzte Meldungen die Teile (`{} -- Aufruf: {}`,
`{} Meintest du {}?`, die Umsteiger-Hinweise). Die genaueste Vorlage gewinnt.

- **Was keine Vorlage trifft, bleibt deutsch** — der richtige deutsche Satz
  ist besser als eine geratene Übersetzung. Die erste Runde deckte Lexer,
  Parser, Compiler, IMPORT, die Umsteiger-Hinweise und die allgemeinen
  Laufzeitfehler ab, die zweite die Befehle und Module (Felder, Maps, Text,
  Zahlen, Dateien, Puffer, JSON, XML, Datenbank, Netz, Mail, Prozesse, PDF,
  Tiled, Hardware …). Gemessen an den 562 Fehlermeldungen der
  Prüfsammlungen kamen danach 530 (94 %) englisch an. Die dritte Runde nahm
  gui, Grafik und Ton dazu (350 Vorlagen). Deutsch bleiben mit Absicht die
  Ausgaben der Werkzeuge auf der Kommandozeile (`dhrt test`, `dhrt paket`,
  der Export), die inneren Gründe des Maschinencodes (`dhrt --jit`) und die
  Fehlertexte, die das Betriebssystem selbst liefert („Das System kann die
  angegebene Datei nicht finden“).
- **Platzhalter sind nur `{}` und `{Zahl}`.** Ein Beispiel mit geschweiften
  Klammern in der englischen Fassung (`f"{value:.2f}"`, `` `{...}` ``) bleibt
  Text -- bis zur dritten Runde fiel es still weg.
- **Was ein Programm sieht, bleibt deutsch**: der Wert einer `CATCH`-Variable
  hängt nicht an einer Umgebungsvariable.
- **Schnellkorrekturen** lesen weiter den deutschen Satz; nur ihr Titel wird
  übersetzt.
- **`dhrt test`** nimmt seinen Fällen `DHRT_LANG` weg und spielt ihnen ein
  deutsches System (`DHRT_SYSTEM_LANG=de`) -- ihre Erwartungen stehen
  deutsch da, auch auf einem englischen CI-Läufer. Ein Fall, der Englisch
  will, setzt `DHRT_LANG` in `--- umgebung`, einer, der die Systemsprache
  prüft, setzt dort `DHRT_SYSTEM_LANG`.
- **`dhrt pruef meldungen`** prüft den Katalog gegen den Quelltext: jede
  deutsche Vorlage muss in ihren festen Stücken noch in einem Literal stehen,
  die Platzhalter müssen passen. Wo eine Meldung aus mehreren Literalen
  zusammengesetzt wird, markiert `[[wort]]` (ein ganzes eigenes Literal) bzw.
  `[[]]` (nur die Naht) die Stelle. `dhrt pruef meldungen --offen` listet
  umgekehrt, welche Meldungen im Quelltext noch keine Vorlage haben (je
  Datei gezählt; Stücke zusammengesetzter Meldungen erscheinen dort auch,
  wenn das Ganze übersetzt wird).
- **Die beste Übersetzung gewinnt, nicht die oberste Vorlage**: gezählt
  werden die festen Zeichen ALLER Vorlagen, die greifen. Sonst schnitte eine
  allgemeine Fuge wie `{} -- {}` einen Satz an der falschen Stelle durch.

Die IDE und das Studio setzen `DHRT_LANG` auf die Sprache ihrer Oberfläche;
die folgt ohne Einstellung der Laufzeit, also dem System.

## Schritt 1: `.dhc`-Serialisierung

Ein übersetztes Programm ist eine selbstbeschreibende JSON-Datei (`.dhc`).
JSON ist für den Spike bewusst gewählt (debuggbar); ein kompaktes Binärformat
ist später drop-in möglich. Anfangs schrieb sie die Python-Toolchain
(`drachenhauch/serialize.py`); heute erzeugt `dhrt` sie selbst — ansehen lässt
sie sich mit

```
dhrt --dumpbc <datei.dh>
```

(eingerücktes JSON auf stdout). Ausführen: `dhrt <datei.dhc>`; `dhrt --export`
hängt dieselbe `.dhc` an eine Kopie der Exe.

**Wert-Encoding** (eindeutig dekodierbar — INT/FLOAT/BOOL müssen unterscheidbar
bleiben, da `bool` in Python ein `int`-Subtyp ist und `1` ≠ `1.0` in Drachenhauch):

| DH-Wert | JSON |
|---|---|
| `None` | `null` |
| `bool` | `{"b": true}` |
| `int` | `123` (Plain-Zahl) |
| `float` | `{"f": 1.5}` |
| `str` | `"text"` |
| `tuple`/`list` | `[…]` |
| `COMP_MARKER` | `{"comp": true}` |
| `_FuncRef` | `{"funcref": "name"}` |

Code-Instruktionen: `[op:int, arg]`, `arg` mit demselben Encoding. Die Rust-VM
weiß pro Opcode, welche Struktur `arg` hat (Index, Slot, Name, Tupel).

**Noch nicht serialisierbar:** Laufzeit-Handles im const-Pool
(IMAGE/SOUND/MAP/ARRAY/Instanzen). Diese kommen mit Schritt 3.

## Schritt 2: Rust-VM-Kern

Standalone-Crate [`rust/drachenhauch_runtime/`](../rust/drachenhauch_runtime) (getrennt vom
PyO3-Helper-Crate `rust/gb_native/`). Binary `dhrt`.

```
cd rust/drachenhauch_runtime
cargo build --release
target/release/dhrt <datei.dhc>
```

**Implementiert:** LOAD_CONST/POP/DUP, Locals (LOAD/STORE/DECLARE), Global-Slots
(LOAD/STORE/DECLARE/DECLARE_CONST), Name-Globals (Fallback), volle Skalar-
Arithmetik (ADD/SUB/MUL/DIV/MOD/POW/NEG/INT_DIV) inkl. der spezialisierten
`_NN`-Opcodes, Vergleiche, Bitwise, Control-Flow (JUMP/JUMP_IF_*), User-Calls
(CALL_USER/RETURN/RETURN_VOID), PRINT, HALT.

**Bit-Identitäts-kritische Semantik** (1:1 aus `drachenhauch/vm.py`):
- `_fmt`: `NIL`/`TRUE`/`FALSE`; float-ganzzahlig → `{:.1f}` (immer Fixpunkt,
  auch `1e16` → `10000000000000000.0`), nicht-ganzzahlig → Python-`repr` mit
  E-Notation-Schwelle (`decpt <= -4` oder `> 16`), nachgebaut über Rusts `{:e}`.
  Bit-identisch verifiziert für kleine (`1e-09`), normale und große Beträge.
- DIV: int/int mit Rest 0 → int, sonst float; `b==0` wirft.
- INT_DIV (`\`): Trunkierung Richtung 0 (= Rust `i64`-Division).
- MOD: Ergebnis-Vorzeichen = Vorzeichen des Divisors (Python-Semantik).
- integer-Coercion: float-ohne-Nachkomma OK, `bool` wirft.

**Seit Schritt 3 zusätzlich:** Name-Globals (`DECLARE_NAME`/`DECLARE_CONST`),
Tupel (`BUILD_TUPLE`/`UNPACK_TUPLE`/`BUILD_TUPLE_DYN`), `IN`, Slicing, Arrays
(multidim, `LOAD/STORE_INDEX`, `DECLARE_ARRAY_*`), Maps, String-Index, OOP
(`NEW_INSTANCE`, Felder, Member, Methoden, `LOAD_SELF`, Properties, Operator-
Overloading, Structs), FUNCREF (`LOAD_FUNCREF`/`CALL_VALUE`), Container-Methoden
(`"x".upper()`), DATA/READ (`PUSH_DATA`/`RESET_DATA_PTR`), `TRY`/`THROW`/`CATCH`,
und eine **Registry pure/deterministischer Builtins** (`builtins.rs`): `STR$`,
`VAL`, `INT`, `ABS`, `LEN`, `CHR$`/`ASC`, `SQR`, `SIN`/`COS`/`TAN`/`ATAN`/
`ATAN2`, `FLOOR`/`CEIL`/`ROUND` (Banker's), `LOG`/`EXP`/`POW`, `MIN`/`MAX`/
`CLAMP`/`SIGN`, `UPPER$`/`LOWER$`, `LEFT$`/`RIGHT$`/`MID$`/`INSTR`/`REPLACE$`/
`TRIM$`/`SPLIT$`/`JOIN$`, `PADL$`/`PADR$`/`SPACE$`/`REPEAT$`/`HEX$`/`FORMAT$`,
`RGB`, `MAP*`, `SORT`/`REVERSE`/`ARRAY_INDEXOF`, `RANGE`, Comprehension-Helfer.

**Seit Schritt 4 zusätzlich:** `RND`/`RANDOMIZE`/`MILLIS`/`TIMER` (PRNG bzw.
SystemTime — NICHT bit-identisch, per Definition).

**Noch nicht im Kern:** Datei-I/O, ENUM/STATIC-Namespaces (deren const-Pool-
Handles noch nicht serialisierbar sind), Module (`IMPORT` → Schritt 5),
Bulk-Draws (`PLOTS`/`BOXES`/…), Layer/Atlas. *(Diese sind inzwischen alle
implementiert — siehe die jeweiligen Schritte unten.)*

**Coroutines/`YIELD` — nativ unterstützt (Frame-Snapshot):** Die Python-VMs
treiben Coroutinen thread-basiert; die native Rust-VM nutzt stattdessen einen
**Frame-Snapshot** (keine OS-Threads → raylib-Main-Thread bleibt sicher,
deterministisch per Konstruktion). `dispatch` liefert `Step::Return | Yield`;
bei `YIELD_VALUE` (Opcode 115) wird der Frame (`ip`/`locals`/`stack`/
`try_handlers`) in einem `Value::Coroutine` (`CoroState`) abgelegt und beim
`CORO_RESUME`/`SEND` restauriert. Der `CoroState` hält einen rohen `*const Func`
auf die — über die ganze Programmlaufzeit unveränderliche — `Func`, sodass
`Value` keinen Lifetime-Parameter braucht. Möglich ist die Single-Frame-Lösung,
weil Drachenhauch **kein Cross-Frame-`YIELD`** erlaubt (ein Helfer mit `YIELD` ist
selbst eine Coroutine): nur der oberste Coroutine-Frame muss fortsetzbar sein,
verschachtelte normale Calls laufen weiter rekursiv auf dem nativen Stack.
`CORO_*`-Builtins laufen über `try_coro` (brauchen VM-State); `FOR EACH`/
Comprehension über eine Coroutine drainen via `__comp_iter`. Verifiziert
bit-identisch zu allen drei Python-Pfaden inkl. Standalone-`.exe`
([examples/98_coroutines.dh](../examples/98_coroutines.dh)).

### Validierung

`stdout` der Rust-VM ist bit-identisch zur Python-VM (modulo OS-Newline:
Python schreibt auf Windows `\r\n`, Rust `\n` — semantisch identisch).
Verifiziert per Vollsweep: **30 Beispiele bit-identisch** (inkl. OOP, Arrays,
Maps, Tupel, Strings, alle Benchmarks), 0 echte Mismatches.

## Schritt 4: raylib-Grafik

Grafik ist **feature-gated** (`graphics`, default aus): der pure VM-Kern baut
ohne C-Toolchain. Mit Grafik wird raylib 6.2 über
[`sola-raylib`](https://crates.io/crates/sola-raylib) (gepflegter Fork von
raylib-rs, [brettchalupa/sola-raylib](https://github.com/brettchalupa/sola-raylib))
eingebunden; im Code heißt die Crate weiter `raylib`.

**Bit-Identität gilt NICHT für Pixel** (Grafik rendert nur die native Runtime) —
nur `PRINT`/stdout bleibt bit-identisch. Grafik wird per Screenshot verifiziert.

### Build (mit Grafik)

raylib kompiliert seine C-Quellen via **cmake** und braucht **libclang** für
die FFI-Bindings (bindgen). Der Helfer setzt die Umgebung:

```
python rust\build_runtime.py            # release, mit Grafik
python rust\build_runtime.py --no-graphics
```

Voraussetzungen (Windows): VS C++ Build Tools (liefern `cl.exe` + gebündeltes
cmake), LLVM für `libclang.dll` (`winget install LLVM.LLVM`). `cl.exe` findet die
`cc`-Crate automatisch; cmake-PATH und `LIBCLANG_PATH` setzt `build_runtime.py`.

**Cross-Platform (Linux/macOS): experimentell, noch nicht auf echter Hardware
verifiziert** — Entwicklung/CI laufen bisher ausschließlich unter Windows.
`build_runtime.py` erkennt seit Kurzem das Betriebssystem und sucht auf
Linux/macOS `cmake`/`clang` nur über `PATH` (Paketmanager-Installation
vorausgesetzt: `apt install cmake clang libclang-dev` bzw.
`brew install cmake llvm`), statt wie unter Windows feste Pfade abzusuchen.
Das `wifi`-Feature bleibt vorerst Windows-only (`netsh`-basiert) — auf
anderen Systemen baut es zwar mit, `WIFI_*`-Builtins scheitern aber zur
Laufzeit mit einer klaren Fehlermeldung.

### Builtins ([`graphics.rs`](../rust/drachenhauch_runtime/src/graphics.rs))

`SCREEN`, `CLS`, `FLIP`, `PLOT`, `LINE`, `BOX` (gefüllt), `RECT` (Umriss),
`CIRCLE`, `TRIANGLE`/`TRIANGLEOUTLINE`, `ELLIPSE`/`ELLIPSEOUTLINE`, `ARC`,
`POLYGON`/`POLYGONOUTLINE`, `TEXT`/`TEXT_SIZE`/`TEXT_WIDTH`/`TEXT_HEIGHT`,
`TEXT_BOLD`/`TEXT_ITALIC` (No-Op — Default-Font), `LOADIMAGE`/`DRAWIMAGE`/
`IMAGEWIDTH`/`IMAGEHEIGHT`, `KEYPRESSED`, `MOUSEX`/`MOUSEY`/`MOUSEBUTTON`,
`QUITREQUESTED`, `SLEEP`.

**Game-Loop-Grundlagen** (nativ in dhrt/raylib): `DELTA()`
(Sekunden seit letztem FLIP, framerate-unabhaengige Bewegung), `FPS()`,
`SETFPS(n)` (Ziel-Framerate, 0 = ungedrosselt), `SET_FULLSCREEN(an)` (nativ
echtes `ToggleFullscreen`, nicht mehr No-Op), `SETWINDOWTITLE(s)`,
`SAVESCREENSHOT(pfad)`. Nativ ueber raylibs `GetFrameTime`/`GetFPS`/
`SetTargetFPS`/`ToggleFullscreen`/`SetWindowTitle`/`TakeScreenshot`.

**Bulk-Draws:** `PLOTS`/`BOXES`/`CIRCLES`/`LINES` (Koordinaten-Arrays + Farbe als
INT oder ARRAY). **Bilder erweitert:** `DRAWIMAGEPART`, `DRAWIMAGEFLIPPED`,
`LOAD_ASSETS` (Manifest-Vorladen + Alias/Pfad-Cache, `LOADIMAGE("alias")` trifft).
**Z-Layer:** `LAYER_DEFINE`/`LAYER`/`LAYER_END`/`LAYER_CLEAR` — FLIP komponiert
alle Layer aufsteigend nach z. **Sprite-Atlas:** `ATLAS_LOAD` (JSON-Manifest:
`{"image":..., "sprites":{name:[x,y,w,h]}}`), `ATLAS_DRAW`/`ATLAS_DRAW_FLIPPED`,
`BATCH_DRAW`/`BATCH_FLUSH` (im Recording-Modell flusht alles beim FLIP).

**Modell:** Draw-Builtins hängen `Cmd`s an eine Liste; `CLS` leert sie + merkt
die Clear-Farbe; `FLIP` rendert alle Cmds in einem `begin_drawing`-Block und
präsentiert. So muss kein raylib-Draw-Handle über Builtin-Aufrufe gehalten
werden. Farben sind `&HRRGGBB`-INTEGER → raylib `Color`.

**Vordefinierte Globals:** Farben (`BLACK`/`WHITE`/`RED`/…), Tasten (`KEY_*` als
SDL2-Keycodes, in `KEYPRESSED` auf raylib-Keys gemappt) und `PI` werden
mit Python-identischen Werten vorregistriert (`register_default_globals`).

### Headless-Verifizierung

`dhrt` rendert headless und schreibt einen Screenshot, gesteuert per ENV:

```
DHRT_FRAMES=3 DHRT_SCREENSHOT=out.png dhrt programm.dhc
```

Nach `DHRT_FRAMES` Frames liefert `QUITREQUESTED()` `true` (Loop endet sauber);
beim Erreichen der Grenze wird das PNG gespeichert (auch wenn das Programm eine
feste `FOR`-Schleife statt `QUITREQUESTED` nutzt). **Hinweis:** raylibs
`TakeScreenshot` legt die Datei relativ zum Arbeitsverzeichnis ab.

Dieselbe Grenze **ohne Umgebungsvariable**: `dhrt run --bilder 20 spiel.dh`.
Das braucht, wer aus einem PROGRAMM heraus prüft — `PROCESS_START` nimmt
seinen Kindern `DHRT_FRAMES` ab, damit ein gestartetes Spiel nicht nach N
Bildern stirbt. Ein Programm, das `QUITREQUESTED()` gar nicht fragt, läuft
trotzdem weiter: **genau daran erkennt man es**
(`tests/pruef/beispiele/beispiele_gui_enden.dhtest`).

#### Kontaktbogen: einen ABLAUF pruefen statt eines Augenblicks

Ein einzelner Screenshot zeigt einen Augenblick. Vieles geht aber erst ueber
die Zeit schief -- etwas kippt zu frueh um, ein Rand bleibt stehen, eine
Bewegung ruckelt. `DHRT_CONTACT` nimmt in festen Abstaenden Bilder auf und
setzt sie beschriftet als Raster in EINE PNG:

```
DHRT_FRAMES=480 DHRT_CONTACT=bogen.png dhrt run demo.dh
```

| Variable | Wirkung |
|---|---|
| `DHRT_CONTACT` | Pfad der Raster-PNG (schaltet die Aufnahme ein) |
| `DHRT_CONTACT_MAX` | wie viele Bilder (Standard 12) |
| `DHRT_CONTACT_COLS` | Spalten im Raster (Standard 4) |
| `DHRT_CONTACT_EVERY` | Abstand in Frames; ohne Angabe gleichmaessig ueber `DHRT_FRAMES` verteilt |

Die Kacheln werden auf hoechstens 480 Pixel Breite heruntergerechnet (lesbar
genug fuers Beurteilen, handliche Dateigroesse) und tragen ihre Bildnummer.
Geschrieben wird, sobald `DHRT_CONTACT_MAX` Bilder beisammen sind oder
`DHRT_FRAMES` erreicht ist. Ohne `DHRT_CONTACT` aendert sich nichts.

Verifiziert (visuell per Screenshot) an allen 7 IMPORT-freien Grafik-Beispielen:
`30_shapes` (alle Formen), `44_language_showcase`, `34_schneefall`,
`39_textscroll`, `40_parallax`, `75_preloader` (LOAD_ASSETS + Alias-Cache),
`76_layers_atlas` (ATLAS_LOAD + BATCH_DRAW + Z-Layer-Compositing).

## Schritt 5: Module (IMPORT)

Modul-Builtins erreichen den Compiler automatisch: `IMPORT "x"` lädt im
Preprocessor das Python-Modul `drachenhauch.modules.x`, dessen `@builtin`-
Decorators die `BUILTINS`-Registry füllen → der Compiler emittiert
`CALL_BUILTIN`. Die Rust-VM muss nur die jeweiligen Builtins implementieren —
**keine Serializer-Änderung nötig**.

**Portiert (pur, bit-identisch verifiziert):**
- `vec2` — `Value::Vec2(f64,f64)` (immutabler Wert-Typ) + Operator-Overloading
  (`+`/`-`/`*`/`/` via `module_op`, vor User-Operatoren). `VEC2_NEW/ZERO/X/Y/
  LENGTH/LENGTH_SQ/NORMALIZE/DOT/CROSS/DISTANCE/LERP/PERP/REFLECT/ANGLE/FROM_ANGLE`.
- `curves` — `CURVE_LERP/SMOOTHSTEP/SMOOTHERSTEP/BEZIER/BEZIER2/CATMULL/CATMULL2/HERMITE`.
- `physics` (pure) — `PHYSICS_BOX_BOX/CIRCLE_CIRCLE/BOX_CIRCLE/POINT_BOX/POINT_CIRCLE/
  DISTANCE/DISTANCE2/LENGTH/NORM_X/NORM_Y/REFLECT_X/REFLECT_Y/RAY_BOX/RAY_CIRCLE`.
  (Broadphase mit externem Typ noch nicht.)
- `input` — `INPUT_BIND/UNBIND/RESET/UPDATE/HELD/PRESSED/RELEASED/AXIS/BOUND`.
  Edge-Detection über prev/cur-Snapshots; Tastenstatus via raylib (`INPUT_UPDATE`
  ohne Fenster = keine Tasten → Konsolen-Demos bit-identisch). **Gamepad** ist
  nun nativ: die `JOY_BUTTON_*`/`JOY_DPAD_*`-
  Bind-Codes (negativ) sind als Globals registriert und `key_down(negativer Code)`
  pollt über `IsGamepadButtonDown` **alle** verbundenen Pads (wie Pythons
  `_poll_joysticks_into`) — `INPUT_BIND("jump", JOY_BUTTON_A)` + `INPUT_HELD/
  PRESSED` funktionieren. `INPUT_JOY_COUNT` (zusammenhängend ab Slot 0),
  `INPUT_JOY_NAME(idx)`, `INPUT_JOY_AXIS(pad, "left_x"|…|"rt")` (Deadzone 0.15
  für Sticks) über raylibs Gamepad-API. Achsen-Namen → `GamepadAxis`-Indizes
  (Xbox-Layout). Ohne Pad: Count 0, Achsen 0.0, Buttons false (kein Crash).
- `camera` — `CAMERA_SET/RESET/X/Y/ZOOM/FOLLOW/S2W_X/S2W_Y`. World→Screen-Transform
  (`w2s`/`ssize`) wird in allen Draw-Methoden angewandt; TEXT-Position transformiert,
  Font-Größe bleibt. 141_camera_visual rendert korrekt.
- `sprite` — `Value::Sprite` (Sheet-Animation). `SPRITE_NEW/SET_POS/SET_VELOCITY/
  GET_X/Y/WIDTH/HEIGHT/SET_FLIP/SET_SCALE/TINT/TINT_CLEAR/ADD_ANIM/PLAY/PLAY_ONCE/
  CURRENT_ANIM/IS_FINISHED/SET_FRAME/GET_FRAME/UPDATE/COLLIDES/HIT_BOX/HIT_POINT`
  (in `builtins.rs`) + `SPRITE_DRAW` (Sheet-Frame als Sub-Rect, Camera-aware,
  Flip/Scale/Tint, in `graphics.rs`). 143_sprite_visual + 66_sprite_editor rendern.
  *Grenze:* Konsolen-Demos ohne `SCREEN` gehen nicht (Texturen brauchen GL-Kontext).
- `tween` — `Value::Tween`, 19 Easings, `TWEEN_NEW/_LOOP/_PINGPONG/VALUE/PROGRESS/
  DONE/RESTART/PAUSE/RESUME/REVERSE/EASINGS`. **Zeitbasiert** (Wall-Clock) → wie
  `RND`/`MILLIS` NICHT bit-identisch, aber funktional (47_collision_easing rendert).
- `json` — `Value::Json` (serde_json mit `preserve_order`). `JSON_PARSE/LOAD/
  STRINGIFY/PRETTY/GET_STRING/INT/FLOAT/BOOL/HAS/LEN/TYPE`, Pfad-Navigation
  (`"user.name"`/`"items.0"`). Bit-identisch inkl. `STRINGIFY` (Key-Reihenfolge).

- `scene` — Stack-Scene-Manager (VM-globaler State). `SCENE_PUSH/POP/SWITCH/
  CURRENT/DEPTH/HAS/RESET/SET_INT|FLOAT|STRING|BOOL/GET_*(_OR)/HAS_KEY/DELETE`.
  Bit-identisch.
- `save` — Save-Slots (`Value::Save`). `SAVE_NEW/LOAD/LOAD_OR_NEW/EXISTS/WRITE/
  DELETE_FILE/VERSION/SET_VERSION/SET_*/GET_*(_OR)/HAS/DELETE/CLEAR/KEYS`.
  JSON-Datei-Backend (serde_json pretty). Bit-identisch (inkl. Datei-Roundtrip).

**Core File-I/O** (kein Modul): `OPENFILE`/`CLOSEFILE`/`READLINE`/`READALL$`/
`ENDOFFILE`/`WRITELINE`/`WRITE`/`FILEEXISTS` (`Value::File`). Bit-identisch.

- `astar` — A*-Pathfinding (`Value::AStar`, [astar.rs](../rust/drachenhauch_runtime/src/astar.rs)
  portiert aus dem PyO3-Helper `gb_native`). `ASTAR_NEW/CLEAR/WIDTH/HEIGHT/SET_WALL/
  SET_PASSABLE/IS_WALL/SET_DIAGONAL/SET_HEURISTIC/SET_DIAGONAL_COST/FIND/PATH_LEN/
  PATH_X/PATH_Y/PATH_COST/CLEAR_PATH`. Bit-identisch inkl. counter-FIFO-Tie-Break.

- `particles` — `Value::Particles`. `PARTICLE_SYSTEM_NEW/SET_POS/COUNT/CLEAR/
  SET_VELOCITY/SET_LIFETIME/SET_GRAVITY/SET_COLOR/SET_SIZE/SET_FADE/SET_MODE/
  SET_COLOR_END/EMIT/UPDATE/DRAW`. 5 Render-Modi (circle/pixel/square/streak/
  glow), Fade + Farbverlauf. RNG-Emit → wie `tween` zeitabhängig/nicht
  bit-identisch, aber funktional (78_particle_catalog rendert alle Modi).

- `imgfx` — `IMAGE_SCALE/ROTATE/FLIP/TINT/COPY` (immutable, neues Handle). Über
  raylib-`Image` (CPU-Pixel) transformiert + `LoadTextureFromImage`. Texturen
  werden als `Tex { tex, img }` (GPU+CPU) gehalten.

- `ecs` — Entity-Component-System ([ecs.rs](../rust/drachenhauch_runtime/src/ecs.rs),
  Sparse-Set). `ECS_NEW_WORLD/NEW_ENTITY/DESTROY/ALIVE/COUNT`, `ADD_INT/FLOAT/
  STRING/BOOL/OBJ`, `HAS/REMOVE/GET*/GET_OR_*`, `QUERY/QUERY2/QUERY3` (sortierte
  Intersection), Bulk-Ops `INTEGRATE_FLOAT/INT/SCALE_FLOAT/FILL_*/CLAMP_FLOAT/
  REMOVE_DEAD/COUNT_WITH`. Bit-identisch.

- `ui` (Immediate-Mode) — `UI_LABEL/BUTTON/CHECKBOX/SLIDER/PROGRESS/PANEL/RADIO/
  END_FRAME/RESET` + Theme (`UI_THEME_SET/GET`, `UI_METRIC_SET/GET`,
  `UI_THEME_PRESET` dark/light/retro/contrast). State per String-ID auf der VM.
  **Neu portiert:** `UI_TEXTFIELD`/`UI_TEXTFIELD_SET` (Tastatur via neuem
  `Graphics::pop_text_input` = raylib `get_char_pressed`-Drain, Backspace-Edge,
  blinkender Caret) und `UI_WINDOW_BEGIN/END` (verschiebbare Immediate-Mode-
  Fenster: Offset-Threading durch ALLE Widgets via `UiState.offset_x/y`,
  Input-Gating überdeckter Fenster via `ui_mouse_gated`, Titel-Drag +
  Einklapp-Pfeil, Z-Order über Vorframe-Hit-Test `active_win`/`hover_win` in
  `UI_END_FRAME`). Beide per Headless-Screenshot verifiziert.
  **`UI_TABLE`** ist nun ebenfalls portiert: fixierte Kopfzeile, V/H-Scroll
  (Mausrad + Scrollbalken-Drag inkl. Track-Klick), Per-Zelle-Text- und
  -Hintergrundfarben, Hover-/Selektions-Highlight, klickbare Zeilen
  (Rueckgabe = geklickte Zeile) + `UI_TABLE_SELECTED`/`SET_SELECTED`/
  `HEADER_CLICK` (Sortier-Hook). State per id in `UiState.tables`; nutzt den
  neuen Clip-Stack + Mausrad. Verifiziert per Screenshot
  ([examples/43_ui_table.dh](../examples/43_ui_table.dh), Zell-Farben +
  beide Scrollbars).

**`gui` (Retained-Mode)** — Kern portiert ([gui.rs](../rust/drachenhauch_runtime/src/gui.rs)):
Window + Button/Label/Checkbox/Slider/TextInput/Panel, Drag/Z-Order/Fokus/Close,
programmierbares Theme (`GUI_THEME_SET/GET/PRESET`, `GUI_METRIC_SET/GET`,
`GUI_SET_COLOR`), Polling (`GUI_CLICKED/CHECKED/VALUE/TEXT`, Setter). Handles =
INTEGER (Window = Index, Widget = `(win<<20)|idx`); Z-Order über separate
`z_order`-Liste, damit Handles stabil bleiben. Render per Screenshot verifiziert
(`examples/45_gui.dh`); Interaktion ist ein 1:1-Port der (getesteten) Python-
Logik — headless nicht klickbar testbar. **FUNCREF-Callbacks**
(`GUI_ON_CLICK`/`GUI_ON_CHANGE`) feuern: `update()` sammelt ausgeloeste Handler
in `pending`, die VM leert die Queue nach `GUI_UPDATE` und ruft sie (parameter-
los) via `exec` auf — so kann ein Callback die GUI sicher verändern, neue
Events landen nächsten Frame.

**`GUI_TABLE`** ist nativ portiert: fixierte Kopfzeile, V/H-Scroll
(Mausrad + Scrollbalken-Drag), Hover-/Selektions-Highlight, klickbare Zeilen,
`GUI_TABLE_HEADERS/ROWS/COL_WIDTHS/SELECTED/SET_SELECTED/CLICKED/ROW_COUNT` +
`GUI_ON_CHANGE` bei Selektionswechsel. Layout aus einer Quelle (`table_geom`).
Dafür hat die Grafik neu: **Mausrad** (`pop_mouse_wheel`) und einen
**Clip-Stack** (`push_clip`/`pop_clip` → raylib-Scissor mit Verschnitt). Render
per Screenshot verifiziert ([examples/84_gui_table.dh](../examples/84_gui_table.dh));
Rust-Unit-Tests decken Callback-Queueing, Tabellen-Layout (`table_geom`) und
Press→Selektion ab (`build_runtime.py --test`). *Noch offen:* der Immediate-
Mode-`UI_TABLE` (separates Modul `ui`).

**Tabellen komplett:** `UI_TABLE` (Immediate-Mode) **und** `GUI_TABLE`
(Retained) sind nativ. Hardware/Netzwerk + `regex` bleiben außen vor.

**ENUM / STATIC CONST:** `_EnumNamespace`/`_ClassStaticNamespace` werden als
`{"ns": {name, members}}` serialisiert und in Rust als `Value::Namespace`
geladen; `LOAD_MEMBER` löst Member case-insensitiv auf. Damit gibt es **keine
serialize-Fehler mehr** (vorher 6).

**Nicht geplant:** Hardware/Netzwerk-Module (`bt`/`serial`/`usb`/`wifi`/`net`/
`html`/`db`) und `regex` (Python-`re` nicht bit-identisch nachbaubar). Das
erweiterte `audio`-Modul (Kanäle, Pan, Ton-Generierung) bleibt vorerst
Python-only — die **Core-Audio-Builtins** sind aber nativ (siehe unten).

## Audio (Core: SFX + Stream-Musik)

Native Audio über **Kira/cpal** (Modul `audio.rs`, feature-gated wie die
Grafik — mit `--features graphics`). Wie das Backend arbeitet, steht oben unter
[Audio-Backend: Kira](#audio-backend-kira-cpal--loeste-2026-06-13-raylib-audio-ab);
hier nur die Builtins. **Core-Builtins, kein `IMPORT` nötig:**
- `LOADSOUND(pfad$) -> SOUND` (Handle = INTEGER-Index), `PLAYSOUND(sound[,
  loops, lautstaerke])`, `STOPSOUND(sound)`.
- `PLAYMUSIC(pfad$[, loops, lautstaerke])`, `STOPMUSIC()` — ein Stream
  gleichzeitig. Nachgefüllt wird auf dem Audio-Thread, nicht im Game-Loop:
  einen `update_stream`-Aufruf pro `FLIP` gibt es **nicht** (genau der Punkt,
  an dem raylib-Audio knackte). Musik loopt endlos — `play_music` reicht
  `loops = -1` weiter, was in Kira eine `loop_region(0.0..)` wird.

**Audio-Reaktivität (FFT):** `AUDIO_FFT(bands)` füllt ein `ARRAY OF FLOAT` mit
B logarithmisch verteilten Frequenzband-Pegeln (0..1) des **aktuell hörbaren**
Audios. Dafür hängt `Audio::new` einen Kira-`Effect` (`FftTapEffect`) an den
**Main-Track**; sein `process` läuft auf dem Audio-Thread und schiebt das
gemischte Mono-Signal in einen globalen Ringpuffer (`try_lock`, der
Audio-Thread blockiert nie). `fft_bands` fenstert (Hann), rechnet eine eigene
Radix-2-FFT (`FFT_N = 1024`), bündelt log-spaced, normalisiert per Auto-Gain
und glättet per Peak-Hold. (`AUDIO_FFT` ist nativ; ohne Mix-Tap füllt es
Nullen.) So tanzen Spektrum **und** Geometrie der Demo wirklich zur Musik.

WAV/OGG/MP3/FLAC — dekodiert von **symphonia** (über Kira: `bundle-flac`,
`bundle-mp3`, `codec-pcm`, `codec-vorbis`, `format-ogg`, `format-riff`), dazu
MOD/XM über `xmrs`. Der Satz hängt also am Crate, nicht am Build-Flag. Audio
gehoert **nicht** zur bit-identischen Garantie — wie `RND`/`MILLIS`/`tween` nur
funktional.

*Grenze:* Die beiden **Alt-Builtins** werten `loops` nicht aus — `PLAYSOUND`
spielt einmal, `PLAYMUSIC` loopt immer, das dritte Argument wird verworfen. Wer
endliche Wiederholungen braucht, nimmt die `AUDIO_*`-Familie: `AUDIO_PLAY`
reicht `loops` bis zu `start_slot` durch und zählt sie herunter.
Demo: [examples/83_audio.dh](../examples/83_audio.dh).

## Schritt 6: 3D-Grafik (Modul `g3d`)

3D setzt raylibs Pipeline voraus. Das Modul `g3d` registriert die Builtins
(damit der Compiler `CALL_BUILTIN` emittiert); gerendert wird über raylibs
`begin_mode3D`-API. Ohne Grafik-Feature gebaut (`--no-graphics`), liefern sie
den „nicht verfügbar“-Fehler wie die übrigen Grafik-Builtins.

**Die Befehle und ihre Benutzung stehen in [module-g3d.md](module-g3d.md)** —
hier steht nur, wie sie gebaut sind.

**Render-Modell** (erweitert das 2D-Recording): 3D-Cmds landen in einer eigenen
Liste `cmds3d`; beim `FLIP` rendert `dhrt` **zuerst** alle 3D-Cmds in einem
`begin_mode3D(cam3d)`-Block, **danach** die 2D-Layer obenauf — das 2D-HUD liegt
also immer über der Szene. Koordinaten sind Welt-Einheiten (kein Screen-Scale),
Farben `&HRRGGBB`. `cmds3d` wird pro Frame geleert; ohne `CAMERA3D` gilt ein
Default-Blick (schräg von vorn-oben auf den Ursprung).

Demo: [examples/82_3d_intro.dh](../examples/82_3d_intro.dh) (Würfel, Kugel,
Zylinder, Kegel, Linien, Gitter + 2D-HUD), per Screenshot verifiziert.

### 3D-Modelle (geladen + prozedural)

Wiederverwendbare Modell-Handles (INTEGER) statt der jeden Frame neu gebauten
Primitive. Befehle: siehe [module-g3d.md](module-g3d.md#modelle).

**Umsetzung** ([graphics.rs](../rust/drachenhauch_runtime/src/graphics.rs)): `models:
Vec<Model>` lebt über die ganze Laufzeit (Handles bleiben gültig). Die Draw-
Builtins emittieren `Cmd3D::Model`/`ModelEx`/`ModelWires` mit dem Model-**Index**
(nicht dem Model selbst → `Cmd3D` bleibt `Clone`); der 3D-Pass in `render_scene`
(jetzt mit `models: &[Model]`-Parameter) zeichnet sie via `draw_model[_ex|_wires]`.
GenMesh-Meshes werden mit `make_weak()` an `load_model_from_mesh` übergeben (kein
Doppel-Drop). Handle-Validierung in den Wrappern (`check_model`).

Demo [examples/88_3d_models.dh](../examples/88_3d_models.dh): rotierender Torus,
Knoten (Wireframe) und pulsierende Kugel auf einer Ebene, umkreisende Kamera +
2D-HUD — rein prozedural, **kein Modell-Asset im Repo nötig**. Per Screenshot
verifiziert (inkl. `MODEL_TEXTURE` mit `assets/coin.png` auf einem Würfel).

`MESH_HEIGHTMAP` baut aus dem CPU-`Image` (`self.textures[i].img`, bereits für
imgfx gehalten) via `GenMeshHeightmap` ein Terrain-Mesh. Demo
[examples/89_heightmap.dh](../examples/89_heightmap.dh): texturiertes, von einer
Kamera umkreistes Terrain mit Drahtgitter-Overlay (`examples/assets/heightmap.png`,
ein generiertes 129×129-Graustufen-PNG). Per Screenshot verifiziert.

### Billboards + Ray-Kollision / Picking

`BILLBOARD` zeichnet über `DrawBillboard` (eigenes `Cmd3D::Billboard` mit
Textur-Index; der 3D-Pass hat Kamera **und** `textures` zur Hand). Die
Treffertests bauen auf raylibs `GetRayCollision*` auf; `PICK_*` setzt den
Mausstrahl (`GetScreenToWorldRay`) davor, `RAY_HIT_*` nimmt ihn vom Aufrufer.
Die Richtung wird vor dem Test normalisiert — sonst käme die Distanz in
Vielfachen der Richtungslänge heraus (raylibs Rohverhalten).

Was die Befehle tun und wie man sie benutzt: [module-g3d.md](module-g3d.md#anklicken-und-treffer).

### Kamera-Modi (`UpdateCamera`)

`cam3d` lebt über Frames hinweg, `CAMERA3D_UPDATE(mode)` reicht sie an raylibs
`UpdateCamera` weiter (1=free, 2=orbital, 3=first_person, 4=third_person) —
raylib liest dabei selbst Tastatur und Maus. Die Getter liefern Position und
Ziel exakt zurück (verifiziert).

### Beleuchtung (PBR / Cook-Torrance, bis zu 4 Lichter)

Echte Pro-Pixel-Beleuchtung über den eingebetteten Lighting-Shader (GLSL 330, als
`const LIGHT_VS`/`LIGHT_FS` im Crate — **kein Shader-Asset nötig**). Der Fragment-
Shader nutzt das **Cook-Torrance-PBR-Modell** (GGX-Normalverteilung, Smith-
Geometrie, Fresnel-Schlick) mit Reinhard-Tonemapping + Gamma; analytische Lichter
(directional/point), kein IBL:

- `LIGHT_ENABLE()` lädt den Lighting-Shader (einmal) und cached die Uniform-
  Locations (`viewPos`, `ambient`).
- `LIGHT_AMBIENT(farbe, intensitaet)` — Grundhelligkeit.
- `LIGHT_DIRECTIONAL(dx,dy,dz, farbe)` (Sonne, Richtung) / `LIGHT_POINT(x,y,z, farbe)`
  (Punktlicht) → Licht-Index (max. 4, sonst `-1`).
- `LIGHT_SET_POS/COLOR/ENABLED(idx, …)` — Lichter pro Frame animieren.
- `MODEL_LIT(modell)` — hängt den Lighting-Shader an die Materialien des Modells
  (setzt `material.shader` direkt über das ffi-Feld; der Shader bleibt in
  `Graphics.light_shader` am Leben). Erst danach wird das Modell beleuchtet.
- `MODEL_PBR(modell, metalness, roughness)` — PBR-Materialparameter (je 0..1):
  `metalness` 0 = Dielektrikum (Plastik/Stein), 1 = Metall (Specular nimmt die
  Albedo-Farbe an); `roughness` 0 = spiegelnd, 1 = matt. Pro Modell gespeichert
  (`pbr_params`-Map, Default 0 / 0.6) und in `render_scene` als Uniform vor jedem
  Modell-Draw gesetzt — zusammen mit `useNormalMap`. Albedo = `colDiffuse`
  (MODEL-Tint) × `texture0`. Demo [examples/95_pbr.dh](../examples/95_pbr.dh):
  Kugel-Gitter Metalness × Roughness (per Screenshot verifiziert).
- `LIGHT_ENV(himmel, boden, intensität)` — **analytisches Image-Based-Lighting**
  (`intensität` 0 = aus). Die Umgebung ist ein vertikaler Farbgradient
  (boden→himmel); der Shader fügt diffuse Hemisphären-Irradiance + eine
  roughness-abhängig verwischte Sky-**Reflexion** (reflektierter View-Vektor) +
  die analytische Environment-BRDF (Karis-Approximation statt LUT) hinzu, mit
  roughness-Fresnel. **Kein HDR-Asset, keine Cubemap-Passes** — eine reine
  Shader-Erweiterung. Erst damit wirken Metalle (`metalness` 1) wirklich
  metallisch (sie reflektieren die Umgebung statt dunkel zu bleiben). Demo
  [examples/96_ibl.dh](../examples/96_ibl.dh): Metall- vs. Dielektrikum-Reihe.
- `LIGHT_FOG(farbe, dichte)` — exponentieller Tiefen-Fog für die beleuchteten
  Modelle (`dichte 0` = aus). Ferne Objekte verblassen zur Fog-Farbe; im
  Fragment-Shader `mix(fogColor, finalColor, 1/exp((dist·dichte)²))`. Tipp:
  `CLS(fogColor)` für einen nahtlosen Horizont. Per Screenshot verifiziert
  (Säulenreihe verschwindet im Dunst, [examples/92_fog.dh](../examples/92_fog.dh)).
  *Grenze:* wirkt nur auf `MODEL_LIT`-Modelle (nutzen den Lighting-Shader),
  nicht auf Immediate-Primitive/Grid.

`flip()` ruft vor dem 3D-Pass `update_light_uniforms()`: `viewPos` (= Kamera-
Position), `ambient` und alle `lights[i].*`-Uniforms werden auf den Shader
geschrieben. raylib bindet `matModel`/`matNormal`/`mvp` automatisch über die
Standard-Uniform-Namen; nur `matModel` setzen wir explizit in die `locs`. Demo
[examples/91_lighting.dh](../examples/91_lighting.dh): Sonne + bewegtes Punktlicht
auf Kugel/Würfel/Torus, orbitale Kamera. Per Screenshot verifiziert (Diffus +
Specular-Highlights + Lichtkegel des Punktlichts am Boden).

### Schatten (Shadow-Mapping)

Echte Schlagschatten über einen Depth-Pass aus Sicht des Lichts (Port des
offiziellen raylib-`shaders_shadowmap`-Beispiels in die Recording-Pipeline):

- `SHADOW_ENABLE([auflösung])` — legt ein **sampleable Depth-FBO** an
  (`rlLoadFramebuffer` + `rlLoadTextureDepth(res, res, false)` + `rlFramebufferAttach`
  als `RL_ATTACHMENT_DEPTH/TEXTURE2D`; die Default-`RenderTexture`-Tiefe ist ein
  Renderbuffer, also *nicht* sampleable) und cached die Shader-Locations.
  Default 1024, geclamped auf 256…4096.
- `SHADOW_AREA(größe, distanz)` — halbe Kantenlänge des orthografischen
  Schatten-Frustums + Abstand der Licht-Kamera (kleiner = schärfer).
- `SHADOW_TARGET(x,y,z)` — Mittelpunkt des Schattenbereichs (z. B. dem Spieler
  folgen lassen).

**Ablauf pro Frame** (`render_shadow_map`, vor dem Haupt-Pass): aus dem ersten
`LIGHT_DIRECTIONAL` wird eine orthografische Licht-Kamera gebaut; `rlEnableFramebuffer`
→ `rlViewport(res)` → `BeginMode3D(lightCam)` → alle `MODEL`/`MODEL_EX`-Draws via
`ffi::DrawModel*` in die Depth-Map gerendert. `lightVP = lightView·lightProj`
(aus `rlGetMatrixModelview/Projection`) geht als Uniform in den Lighting-Shader;
die Depth-Textur wird an Texture-Unit 10 gebunden (`rlActiveTextureSlot`/
`rlEnableTexture`, der Sampler-Uniform auf 10 gesetzt — Material-Maps nutzen 0…2,
kein Clash). Der Fragment-Shader transformiert jeden Punkt in Light-Space und
vergleicht mit der Depth-Map (**3×3-PCF** + Normalen-abhängiger Bias gegen
Shadow-Acne); im Schatten bleiben 15 % Direktlicht (Ambient unberührt).
`shadowsEnabled`-Uniform (Default 0) → ohne `SHADOW_ENABLE` keinerlei Effekt,
bestehende Lighting-Demos unverändert.

*Caster/Receiver:* `MODEL_LIT`-Modelle (Immediate-Primitive/Grid werfen keine
Schatten). Ein schattenwerfendes directional Light. Demo
[examples/93_shadows.dh](../examples/93_shadows.dh): schwebende Kugel/Würfel/Torus
werfen weiche Schatten auf den Boden (per Screenshot verifiziert).

### Normal-Mapping

Pro-Pixel-Oberflächendetail ohne mehr Geometrie, integriert in den Lighting-
Shader:

- `MODEL_TEXTURE_NORMAL(modell, bild)` — eine via `LOADIMAGE` geladene Normal-Map
  (Tangent-Space, RGB = Normale·0.5+0.5) auf ein `MODEL_LIT`-Modell legen
  (`MATERIAL_MAP_NORMAL` = Shader-Sampler `texture2`).
- `MODEL_LIT` erzeugt jetzt zusätzlich die **Tangenten** (`gen_mesh_tangents` auf
  allen Meshes) — Voraussetzung für die TBN-Basis im Shader.

**Shader:** der VS reicht `vertexTangent` (world-space) durch; der FS baut aus
`fragNormal` + `fragTangent` eine TBN-Matrix, sampelt die Normal-Map und stört die
Normale pro Pixel. Ein `useNormalMap`-Uniform (Default 0) gated das — pro Modell
in `render_scene` gesetzt (1 nur für Modelle in `normal_mapped`). So bleiben lit
Modelle ohne Normal-Map **pixelgenau** wie zuvor (keine Abhängigkeit von einer
Default-Textur). Demo [examples/94_normalmap.dh](../examples/94_normalmap.dh):
Platte + Kugel links mit, rechts ohne Normal-Map unter kreisendem Punktlicht —
links wandern die Wellen-Bumps, rechts bleibt es glatt (per Screenshot
verifiziert; Normal-Map `examples/assets/normal_waves.png` prozedural generiert).

Der native 3D-Stack ist damit **vollständig**: Modelle, Meshes inkl. Heightmap,
Texturen, Normal-Maps, **PBR + analytisches IBL (`LIGHT_ENV`) + echtes
HDR-Cubemap-IBL (`LIGHT_ENV_HDR`)**, Billboards, Picking, Beleuchtung inkl. Fog
und Schatten, Kamera-Modi (siehe „Echtes HDR-Cubemap-IBL" oben). Third-Person-
Kollision ist Gameplay-Logik (kein Engine-Primitive).

## Shader / Post-Processing (native)

GPU-Fragment-Shader fuer Ganzbild-Effekte (CRT, Bloom, Vignette, …) — **nur
native** (raylib/OpenGL). Builtins: `SHADER_LOAD(pfad$_oder_glsl$)` (Datei ODER
GLSL-Quelltext → SHADER-Handle/-1), `SHADER_SET`/`SHADER_SET2`/`SHADER_SET3`
(float/vec2/vec3-Uniforms), `POSTFX(h)` (Frame durch den Shader; -1 = aus).

**Render-Modell:** Ist ein Post-Shader aktiv, rendert `FLIP` die ganze Szene
(3D + 2D + Scissor) nicht direkt auf den Screen, sondern in eine
`RenderTexture2D`; danach wird diese Textur full-screen durch
`BeginShaderMode(shader)` praesentiert (Y-flip wegen RT-Konvention). Der
Replay-Code ist generisch (`fn render_scene<D: RaylibDraw>`), laeuft also
identisch auf den Screen *oder* in die RenderTexture — `RaylibDrawHandle` und
`RaylibTextureMode` implementieren beide `RaylibDraw`. Shader-Handles liegen in
`Graphics.shaders`, der aktive Index in `post_shader_idx`.

Beispiel-Shader (GLSL 330):
[examples/assets/shaders/](../examples/assets/shaders/) (`crt.fs`/`bloom.fs`/
`vignette.fs`), Demo [examples/86_postfx_shaders.dh](../examples/86_postfx_shaders.dh)
(zyklisch AUS → CRT → BLOOM → VIGNETTE; CRT + Bloom per Screenshot verifiziert).

## TTF-Fonts (`LOADFONT` / `SETFONT` / `TEXT_SPACING`)

Eigene TrueType-/OpenType-Schriften statt nur des eingebauten Default-Fonts.
**Core-Builtins, kein `IMPORT` nötig:**

- `LOADFONT(pfad$, groesse) -> FONT` — lädt eine TTF/OTF in der Basis-Größe
  `groesse` (Glyph-Auflösung) und liefert ein **FONT-Handle (INTEGER)**.
- `SETFONT(font)` — aktiviert den Font für nachfolgende `TEXT`-Aufrufe.
  `SETFONT(-1)` schaltet zurück auf den Default-Font.
- `TEXT_SPACING(px)` — Buchstabenabstand für TTF-Text (wirkt nativ über
  `DrawTextEx`).

`TEXT_SIZE` skaliert den aktiven Font weiterhin frei (nativ skaliert raylib die
einmal geladene Glyph-Textur). `TEXT_WIDTH` misst in der **aktiven** Schrift
(nativ `MeasureTextEx`) — damit funktioniert Zentrieren/Rechtsbündig auch mit
TTF. `TEXT_BOLD`/`TEXT_ITALIC` sind nativ No-Op (raylib hat keine synthetische
Variante — dafür eine fette/kursive Font-Datei laden).

**Native Umsetzung** ([graphics.rs](../rust/drachenhauch_runtime/src/graphics.rs)): `fonts:
Vec<Font>` (raylib `load_font_ex`), `active_font` (-1 = Default), `text_spacing`.
`Cmd::Text` trägt jetzt Font-Index + Spacing; beim Replay zeichnet ein gültiger
Index via `draw_text_ex(font, …)`, sonst der Default-`draw_text`.

**Bit-Identität gilt nicht** (Renderer/Font-Metriken unterscheiden sich) — wie
bei der übrigen Grafik nur funktional. Es liegt **kein Font-Asset im Repo**;
Demo [examples/87_ttf_fonts.dh](../examples/87_ttf_fonts.dh) sucht einen
System-Font (`FILEEXISTS`) und fällt sonst auf den Default-Font zurück. Per
Screenshot verifiziert (Größen-Skalierung, Spacing, zentrierter Text via
`TEXT_WIDTH`).

## Showcase-Demos

[examples/97_pbr_reactor.dh](../examples/97_pbr_reactor.dh) — **„PBR REACTOR"**,
das Fullscreen-Schaustück der **neuen** Grafik-Pipeline: chrom­glänzende
**PBR**-Kugeln (eine pro FFT-Band, geglättet = sanftes „Atmen") um einen
rotierenden Chrom-Knoten auf einem spiegelnden Metallboden, mit **Szenenwechsel
alle 14 s** (RING → WAVE → HELIX), beleuchtet per **Image-Based-Lighting**
(`LIGHT_ENV`, animierte Sky-Farbe) + Sonne mit **Schatten** (`SHADOW_ENABLE`) +
zwei bass-pulsierenden Punktlichtern, dazu **Fog**, **Bloom** (`POSTFX`),
Glow-Funken auf dem Kick und ein 2D-FFT-Spektrum. Alles **echt FFT-reaktiv**
(`AUDIO_FFT`) zu einem Stereo-Techno-Track. `SET_FULLSCREEN(TRUE)`, Kamera kreist
mit Bass-Punch. Musik: „Technological Messup" von **josepharaoh99**, **CC0** —
einmalig holen mit `dhrt run examples/assets/download_techno.dh` (läuft auch ohne, stumm
via `FILEEXISTS`-Guard). Start: `dhrt run examples/97_pbr_reactor.dh`.

[examples/85_cybermatic_demo.dh](../examples/85_cybermatic_demo.dh) bündelt in
einem 1280×720-Frame, was die native Runtime kann — **audio-reaktiv** (echte
FFT der laufenden Musik via `AUDIO_FFT`) und mit **Szenen-Wechsel alle 16
Takte**: `TUNNEL` (zufliegende Wireframe-Ringe) → `RING` (Doppelring + Bass-
Kugel + Säule, Kamera-Punch/Shake) → `PLASMA` (audio-reaktives Würfel-Terrain).
Dazu durchgehend ein 2D-Overlay: FFT-Spektrum (`BOXES`-Bulk, oben+unten),
Glow-Funken + Cyber-Regen (zwei Partikelsysteme), pulsierender Titel,
Laufschrift, dezenter Beat-Flash. Start:
`dhrt run examples/85_cybermatic_demo.dh` (oder F5 in der IDE).

Das Musik-Asset (~15 MB, „Cybermatic pulse" von **Alexandr Zhelanov**,
CC-BY 4.0) liegt **nicht** im Repo (zu groß) — einmalig holen mit
`dhrt run examples/assets/download_cybermatic.dh`. Die Demo läuft auch ohne (stumm,
via `FILEEXISTS`-Guard). Provenienz/Lizenz: `examples/assets/CREDITS_cybermatic.txt`.

## Schritt 7: Standalone-Export (`dhrt --export` / IDE)

Ein Drachenhauch-Programm zu einer eigenständigen `.exe` bündeln, die **ohne
Python** läuft — Spiele ausliefern ohne Toolchain beim Endnutzer.

**Prinzip (kein Recompile):** Der kompilierte Bytecode (`.dhc`) wird an eine
Kopie von `dhrt.exe` **angehängt**. `dhrt` erkennt beim Start den Payload und
führt ihn aus. Das Anhängen von Daten ans Ende einer PE-`.exe` bricht sie nicht
(gleiches Prinzip wie PyInstaller-onefile) — der PE-Loader ignoriert Trailing-
Bytes. Layout der **letzten 16 Bytes** der gebundelten Exe:

```
[u64 Länge der .dhc-Bytes, little-endian][8 Byte Magic "DHRTPAY1"]
```

Die `.dhc`-Bytes liegen direkt vor diesem Footer.

**Runtime-Seite** ([main.rs](../rust/drachenhauch_runtime/src/main.rs)): `embedded_gbc()`
liest die eigene Exe (`current_exe()`), sucht den Magic-Footer **rückwärts** und
extrahiert den Bytecode.

> **Warum rückwärts — und was das fürs Signieren heißt.** Der Footer muss nicht
> am Dateiende kleben. `signtool` (Windows) und `codesign` (macOS) hängen den
> Zertifikatsblock ebenfalls hinten an; suchte die Runtime nur in den letzten 16
> Bytes, fände sich ein signiertes Spiel selbst nicht mehr und verhielte sich wie
> ein blankes `dhrt`. Deshalb gilt die Reihenfolge **erst exportieren, dann
> signieren** — umgekehrt geht es nicht, denn Anhängen zerstört jede Signatur
> (gemessen: aus `Valid` wird `NotSigned`). Die Suche läuft vom Dateiende nach
> vorn und prüft jeden Kandidaten (Längenfeld plausibel? Nutzlast gültiges
> UTF-8?), damit ein zufälliges Vorkommen der acht Bytes im Signaturblock oder
> im JSON nicht in die Irre führt. Abgesichert durch Rust-`#[test]`s in `main.rs`
> und [tests/pruef/werkzeugkette/dhrt_export.dhtest](../tests/pruef/werkzeugkette/dhrt_export.dhtest).
>
> **Signieren kann nur, wer die Datei in der Hand hat.** Ein Zertifikat des
> Drachenhauch-Herausgebers hilft exportierten Spielen nicht — die entstehen auf
> fremden Rechnern. Wer seine Spiele signiert ausliefern will, braucht ein
> eigenes Zertifikat und signiert die fertige `.exe` selbst. Ist ein Payload da (Bundle-Modus), wechselt `dhrt` ins Exe-Verzeichnis
(damit relative Asset-Pfade beim Doppelklick von überall stimmen) und führt den
eingebetteten Bytecode aus. Ohne Payload bleibt der Dev-Modus (`dhrt datei.dhc`).
Beide Pfade teilen sich `run_dhc_text(text, label)`.

**Export-Seite** (`export_main` in [main.rs](../rust/drachenhauch_runtime/src/main.rs)):
`dhrt` übersetzt die Quelle zu `.dhc`, hängt `<gbc><len><magic>` an eine Kopie
der **eigenen** Exe und schreibt `<out>/<name>.exe`. Der `assets/`-Ordner neben
der Quelle wird mitkopiert (Konvention für `LOADIMAGE("assets/…")` & Co.).
Bis 2026-09-21 gab es daneben die Python-Fassung `drachenhauch/export.py`
(`dhrun.py --export`); sie ist entfernt.

**Aufruf:**
```
dhrt --export examples/89_heightmap.dh [ausgabe-ordner]
```
Default-Ausgabe: `<quelle>_dist/`. Endet das Ziel auf `.exe` (und ist kein
vorhandener Ordner), ist es der **Dateiname** der Exe: `dhrt --export
werkzeug.dh aus/meins.exe` schreibt `aus/meins.exe`, die Assets daneben (bis
2026.28 entstand ein Ordner `meins.exe`). Die Exe hinterlegt beim Start den Ort
des Aufrufs wie `dhrt run` -- ein Werkzeug liest relative Pfade aus seinen
Argumenten mit `ARGPATH$` (siehe [builtins-core.md](builtins-core.md)). In der **IDE** (`dhrt run ide/ide.dh`):
**Strg+F6** bündelt die aktive Datei nach `<name>_dist/` neben der Quelle, schlank
(siehe unten); die Ausgabe des Exports läuft unten links mit (siehe [ide.md](ide.md)).

**Schlanker Export** (seit 2026.52 die Vorgabe, vorher `--schlank`; `--voll`
nimmt die volle Laufzeit): Die volle Laufzeit trägt alles mit (Grafik, Ton,
PDF mit eingebetteten Schriften, Datenbank, Netz, Video, Hardware) und ist
rund 45 MB groß. Neben ihr liegen drei kleinere in `laufzeiten/`:
`dhrt-mini` (Kern und Maschinencode; 16 MB -- „Hallo Welt“ und Werkzeuge),
`dhrt-konsole` (dazu Daten, Netz, Mail; 22 MB) und `dhrt-spiel`
(Grafik, Ton, Dialoge, Physik, die eingebauten Schriften für
`LOADFONT("sans")`, Maschinencode; 35 MB). Der
Export nimmt die kleinste, der keiner der Befehle fehlt, die das Programm aufruft --
auch in einem Unterprogramm, das nie läuft. **Gefragt werden die Laufzeiten
selbst** (`dhrt-konsole --fehlende name …`: jeder Name wird mit absichtlich
unsinnigen Argumenten gerufen; ein vorhandener Befehl scheitert an ihnen, ein
fehlender sagt, dass er fehlt), nicht eine Liste -- eine Liste wäre beim
nächsten neuen Befehl still falsch, und das Programm bräche erst beim Kunden ab.
Der Export sagt, welche er genommen hat (`Schlank: dhrt-mini (16,4 MB statt
45,3 MB)`), und wenn keine passt, warum (`dhrt-konsole fehlen die Befehle PDF_NEW`). Der
Maschinencode bleibt in allen: ohne ihn rechneten Programme bis zu hundertmal
langsamer. Gebaut werden die kleinen mit `python rust/build_runtime.py
--laufzeiten`; der Installer und die Pakete für macOS und Linux bringen sie mit.
Geprüft in [tests/pruef/werkzeugkette/export_schlank.dhtest](../tests/pruef/werkzeugkette/export_schlank.dhtest).

```
dhrt --export werkzeug.dh
dhrt --export werkzeug.dh --voll
```

**Programmsymbol** (Windows): `--symbol bild.ico` (oder ein Bild wie
`bild.png`, daraus werden 256, 48, 32 und 16 Punkte) schreibt das Symbol in
die Exe -- Explorer, Anheften an die Taskleiste und „Apps & Features“
zeigen es. Das Fenster selbst bekommt sein Symbol weiter mit
`WINDOW_ICON`. Unter macOS und Linux gibt eine einzelne Datei kein Symbol
her; dort sagt der Export das und macht weiter. Eine `.ico` schreibt auch
`IMAGE_SAVE(bild, "symbol.ico")`. Wer die Exe signiert, tut es danach.

```
dhrt --export bildzwilling.dh --symbol assets/symbol.png
```

**Ohne leeres Konsolenfenster** (Windows, seit 2026.61): ein Programm mit
Fenster (`SCREEN`, `gui`, `ui`, `g3d`, Tray, `WINDOW_OPEN`) wird als
Fensterprogramm exportiert -- beim Doppelklick öffnet Windows kein
schwarzes Terminal mehr daneben. Ein Programm, das nur `PRINT`et, bleibt ein
Konsolenprogramm. `--fenster` bzw. `--konsole` (`--window`, `--console`) entscheiden selbst (etwa für
ein Spiel, das zum Fehlersuchen in die Konsole schreibt). Endet ein
Fensterprogramm mit einem Fehler, zeigt es die letzten Zeilen der Meldung
in einem Meldungsfenster -- sonst gingen sie ohne Konsole verloren.

```
dhrt --export spiel.dh --konsole
```

Dasselbe gilt für die Laufzeit selbst: neben `dhrt.exe` liegt `dhrtw.exe`
(wie `pythonw.exe`), dieselbe Laufzeit als Fensterprogramm. Die
Verknüpfungen für IDE, Studio und Werkzeuge im Startmenü starten über sie;
`dhrt.exe` bleibt das Werkzeug fürs Terminal. Ein `PROCESS_START("dhrt", …)`
aus einem Programm unter `dhrtw.exe` startet die `dhrt.exe` daneben.

Verifiziert: `89_heightmap.dh` exportiert (~3.7 MB Exe), die Exe **ohne
Argumente aus fremdem Verzeichnis** gestartet, lädt das mitkopierte
`assets/heightmap.png` und rendert das Terrain (Screenshot).

**Asset-Bündelung:** Der Export kopiert (a) einen `assets/`-Ordner neben der
Quelle wie gehabt UND (b) **jede im Quelltext als String-Literal referenzierte
Datei**, die relativ zur Quelle existiert — auch über `../` (z. B. ein Spiel in
`code/` mit `LOADIMAGE("../assets/sprites/x.png")` und Assets in `../assets/`).

**Datenbanken sind keine Assets.** Die Literal-Suche kann nicht wissen, *wozu*
ein Dateiname dasteht: bei `LOADIMAGE("held.png")` ist Mitkopieren richtig, bei
`DB_OPEN("spiel.db")` falsch — diese Datei legt das Programm selbst an, und sie
enthält den Datenstand dessen, der exportiert. Der Export überspringt deshalb
Dateien, die **am Inhalt** als SQLite-Datenbank erkennbar sind (die ersten 16
Bytes lauten `SQLite format 3\0`) — am Inhalt und nicht an der Endung, weil eine
Datenbank auch `spielstand.dat` heißen kann und eine `notizen.db` keine sein
muss. Er sagt beim Export, welche Datei er übersprungen hat.

Wer wirklich eine **vorbereitete** Datenbank ausliefern will (ein Lexikon, eine
Level-Sammlung), nimmt sie mit `--mit-daten` dazu:

```
dhrt --export spiel.dh --mit-daten
```

**Der Ausgabeordner wird geräumt.** Ohne das bliebe vom vorigen Lauf alles
liegen, was diesmal nicht mehr dazugehört — die `.exe` wird überschrieben, eine
Datenbank daneben nicht, und sie ginge stillschweigend mit hinaus. Geräumt wird
nur der vom Export **selbst gewählte** `<quelle>_dist/`, und nur wenn darin eine
Exe mit unserem Payload-Magic liegt: der Beweis, dass der Ordner von einem
früheren Export stammt. Ein von Hand angegebener Ausgabeordner bleibt
unangetastet (mit Hinweis) — dort könnte alles stehen.

**Mit Namen statt als Zahl.** Der Export listet die mitkopierten Dateien auf.
Vorher stand dort nur „1 referenzierte Asset-Datei(en) mitkopiert" — daran ist
eine fremde Datenbank im Bundle nicht aufgefallen.
Solche Pfade werden mit abgestreiftem `../` ins Bundle gelegt (`assets/sprites/x.png`).
Zur Laufzeit findet `resolve_asset_path` (builtins.rs) die gebündelte Kopie:
existiert der Original-Pfad nicht, werden führende `../` abgestreift und erneut
gesucht — greift bei LOADIMAGE/LOADSOUND/PLAYMUSIC/SHADER_LOAD/LOADMODEL/
TILED_LOAD/LOAD_ASSETS/ATLAS_LOAD/FILEEXISTS/LIGHT_ENV_HDR. Im Dev-Modus (Original
existiert) ändert sich nichts. Absolute Pfade werden nicht gebündelt.

**Grenzen:** Nur String-**Literale** werden erkannt (zur Laufzeit
zusammengesetzte Pfade nicht — dann Assets manuell in den Ausgabeordner kopieren).
Die `.dhc` ist unkomprimiert eingebettet (JSON); die Exe-Größe entspricht
`dhrt` + Bytecode. Cross-Compiling ist nicht vorgesehen — der Export bündelt das
`dhrt` der aktuellen Plattform.
