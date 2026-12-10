# Die eingebauten Module (ausfuehrlich)

> Entwicklungsgeschichte aus CLAUDE.md (dort bis 2026-11-07), unveraendert
> uebernommen: was wann warum gebaut wurde, welche Fallen es gab, welche
> Tests es pruefen. Die lange Modultabelle mit allen Einzelheiten, dazu input, vec2, Asset-Cache, Z-Layer, Atlas, ECS.
>
> Dateinamen und Zustaende sind die von damals -- vieles ist seither
> umgezogen (Python ist weg, die Pruefsammlungen liegen in
> `tests/pruef/<thema>/`). Gueltig ist, was im Code steht und was
> CLAUDE.md heute sagt.

## Verfügbare Built-in-Module

| Modul | Funktionen (Auswahl) | Externer Typ |
|---|---|---|
| `json` | `JSON_PARSE/LOAD/STRINGIFY`, `JSON_GET_STRING/INT/FLOAT/BOOL`, `JSON_GET_JSON` (Teilbaum als Kopie), Pfad-Notation `"user.name"` / `"items.0"`; ein Punkt im Schluessel als `\.`, `JSON_KEY$(name)` maskiert einen Namen aus `JSON_KEYS` | `JSON_HANDLE` |
| `db` | SQLite, **PostgreSQL und MySQL** (Features `pg`/`mysql`, seit 2026-10-06): `DB_OPEN` entscheidet am Ziel (`postgres://`, `mysql://`, sonst Datei), alles andere gleich. `DB_OPEN/CLOSE`, `DB_EXEC/QUERY` mit `?`-Binding (fuer PostgreSQL zu `$n` uebersetzt, `db::platzhalter_pg`, ausser in Texten/Bezeichnern/Kommentaren und wenn das SQL selbst `$1` schreibt), `DB_NEXT`, `DB_GET_*`, `DB_BEGIN/COMMIT/ROLLBACK`, `DB_KIND$`, `DB_PING`. `db::Verbindung` (Enum) traegt alle drei; PostgreSQL bindet im TEXTformat (Server wandelt) und liest binaer (`pg::dekodieren`, `numeric`/`DECIMAL` genau als `DbVal::Zahl`), TLS rustls+ring (`sslmode` prefer/require/disable/verify-full; ohne verify wird jedem Zertifikat geglaubt wie bei psql), MySQL ueber `rustls-tls-ring` (kein aws-lc). Der MySQL-Treiber versucht nur die ERSTE Adresse eines Namens -- `localhost` = `::1` -- darum probiert `my::oeffnen` die weiteren selbst. Tests `tests/pruef/module/db_server.dhtest` (jeder Ablauf gegen beide Server mit derselben Erwartung; Server aus `DH_TEST_PG`/`DH_TEST_MYSQL`, die CI startet beide auf dem Linux-Laeufer, sonst uebersprungen) | `DB_CONN`, `DB_RESULT` |
| `tween` | **Kein `TWEEN_UPDATE`** (Absicht, keine Luecke): ein Tween rechnet seinen Wert bei jedem Abruf aus `MILLIS()` aus, laeuft also in ECHTER Zeit weiter statt bildgetrieben wie `timer`/`input`/`gui`. Folgen: bei einbrechender Bildrate SPRINGT er statt langsamer zu werden, und unter `AUTOMATION_PLAY` ist er nicht reproduzierbar (`timer` ist es). Werteinterpolation. 13 Easings (`linear`, `out_bounce`, `out_elastic`, …), Pause/Resume/Reverse | `TWEEN` |
| `timer` | Geplante Aktionen ohne MILLIS-Buchführung: `TIMER_AFTER/EVERY(ms, fnref)` → ID (FUNCREF-Callbacks, parameterlos), `TIMER_UPDATE()` pro Frame feuert die fälligen (Muster wie INPUT_UPDATE/GUI_UPDATE; EVERY max. 1×/Update, kein Aufhol-Burst), `TIMER_CANCEL/ACTIVE/COUNT/CLEAR` (Tombstone-stabile IDs). Plus `COOLDOWN(id$, ms)` — String-ID-Ratenbegrenzer (TRUE wenn frei, startet dann die Sperre; braucht kein UPDATE). Konsolen-tauglich (kein Grafik-Bezug; `rust/drachenhauch_runtime/src/timer.rs` + `try_timer` in vm.rs). Doku `docs/module-timer.md`, Demo `examples/113_timer.dh`, Tests `tests/pruef/module/modules_timer.dhtest`. | — |
| `imgfx` | `IMAGE_SCALE/ROTATE/FLIP/TINT/COPY` — immutable, geben neues IMAGE zurück. **`IMAGE_SCALE` glaettet bilinear** (raylib `ImageResize`); fuer Pixelgrafik `IMAGE_SCALE_NN` (Nearest-Neighbour, `ImageResizeNN`) — Demo `examples/152_pixelart_skalierung.dh` | — |
| `particles` | Emitter mit Velocity/Lifetime/Gravity/Color/Size/Fade. `PARTICLE_EMIT/UPDATE/DRAW`. NumPy-vektorisiert. **Render-Modi** `PARTICLE_SET_MODE` (`circle`/`pixel`/`square`/`streak`/`glow` — `glow` wird in `PARTICLE_DRAW` (vm.rs) aktuell identisch zu `circle` gerendert, kein additives Blending im Recording-Modell; fuer echtes additives Leuchten `BLEND_MODE("add")` um die `PARTICLE_DRAW`-Aufrufe legen) + **Farbverlauf** `PARTICLE_SET_COLOR_END` (Start→End ueber die Lebenszeit, z.B. Feuer gelb→rot). | `PARTICLE_SYSTEM` |
| `physics` | Pure Functions: AABB-/Circle-Collision, Distance, Reflect, Normalize, Ray-Cast (Box+Circle). Kein State. Auch **3D-Mathematik ohne Physik-Welt**: `PHYSICS_SPHERE_SPHERE(x1,y1,z1,r1, x2,y2,z2,r2)` (Kugel-Naeherung), `PHYSICS_DISTANCE3`; dazu `PHYSICS_POINT_TRI(px,py, ax,ay, bx,by, cx,cy)` (Punkt im Dreieck, baryzentrisch — unabhaengig vom Umlaufsinn). Plus **Broadphase** (`PHYSICS_BROAD_NEW/ADD/QUERY/PAIR_A/PAIR_B`): O(n)-Kollisionspaare fuer viele Kreis-Entities (Uniform-Grid, nativ via `gb_native`). | `PHYSICS_BROAD` |
| `physics3d` | **Echte 3D-Starrkoerper-Physik via Rapier3D** (voller Solver: Schwerkraft, Integration, Kollisionsaufloesung, Restitution/Reibung — kein blosses Kollisions-Toolkit wie `physics`). `PHYS3D_NEW`, `PHYS3D_SET_GRAVITY`, `PHYS3D_ADD_BOX`/`PHYS3D_ADD_SPHERE(..., dynamic, bounce)`, `PHYS3D_STEP(w, dt)`, `PHYS3D_BODY_X/Y/Z` + `BODY_QX/QY/QZ/QW` (Quaternion -> `MAT4_TRS`/`MODEL_MATRIX`), `PHYS3D_SET_VEL`/`APPLY_IMPULSE`/`SET_POS`/`REMOVE`/`COUNT`. Koerper-Index stabil (Tombstones). Rapier3D ist pure-Rust (nalgebra) -> ungated in dhrt. Demo `examples/107_physics3d.dh`, Tests `tests/pruef/module/physics3d.dhtest`. | `PHYS_WORLD` |
| `physics2d` | **Echte 2D-Starrkoerper-Physik via Rapier2D** (voller Solver wie `physics3d`, nur 2D — fuer Stapeln/Werfen/Rollen/Sandbox; nicht zu verwechseln mit `physics` = nur Kollisions-Mathe). `PHYS2D_NEW`, `PHYS2D_SET_GRAVITY(w,gx,gy)`, `PHYS2D_ADD_BOX(w,x,y,hw,hh,dynamic,bounce)`/`PHYS2D_ADD_CIRCLE(w,x,y,r,...)`, `PHYS2D_STEP(w,dt)`, `PHYS2D_BODY_X/Y/ANGLE/VX/VY`, `PHYS2D_SET_VEL`/`APPLY_IMPULSE`/`SET_POS`/`LOCK_ROTATION`/**`SET_DYNAMIC`**/`IS_DYNAMIC`/`REMOVE`/`COUNT` (`SET_DYNAMIC` schaltet statisch<->dynamisch um -- fuer Aufbauten, die erst stehen und dann zusammenfallen). **Bildschirm-Konvention** (Y unten, Default-Gravitation 0/980), `length_unit=100` fuer Pixel-Stabilitaet; Box-Maße = Halb-Extents; `dynamic`-Flag akzeptiert TRUE/FALSE oder 1/0 (Helfer `need_flag`). Koerper-Index stabil (Tombstones). Rapier2D pure-Rust -> ungated. Doku `docs/module-physics2d.md`, Demo `examples/112_physics2d.dh`, Tests `tests/pruef/module/physics2d.dhtest`. | `PHYS2D_WORLD` |
| `camera` | World-Translation+Zoom+**Rotation** für **alle** Drawing-Befehle. `CAMERA_SET/RESET/FOLLOW`, `CAMERA_SET_ROTATION`/`CAMERA_ROTATION`, `CAMERA_S2W_X/Y`. Rotation dreht nur Positionen (um die Bildschirm-Mitte), keine automatische Kontur-Rotation von Formen/Sprites — siehe `docs/module-camera.md`. | — |
| `sprite` | Animiertes Sheet-basiertes Sprite. Position+Velocity, benannte Animationen mit FPS, `PLAY`/`PLAY_ONCE`, Flip, AABB-Kollision | `SPRITE` |
| `animfsm` | **Animations-State-Machine** (Unity-Mecanim-Stil), datengetrieben aus `.dhanim`-JSON (Editor `dhanim`): States (an Sprite-Anim gebunden) + Parameter (`bool`/`float`/`int`/`trigger`) + Transitions mit Bedingungen (`gt`/`lt`/`eq`/…, Any-State `*`, `wait_finished` für one-shot). `ANIM_FSM_LOAD/SETUP/UPDATE(fsm,sprite,dt)/SET_*/TRIGGER/STATE/FORCE`. Doku `docs/module-animfsm.md`, Demo `examples/111_anim_fsm.dh`, Tests `tests/pruef/module/animfsm.dhtest`. | `ANIM_FSM` |
| `ui` | Immediate-Mode-UI. `UI_LABEL`, `UI_BUTTON`, `UI_CHECKBOX`, `UI_SLIDER` mit String-IDs für State. Pflicht: `UI_END_FRAME()` vor `FLIP()`. **Plastischer Look wie `gui`:** Themen `glas_dunkel`/`glas_hell` + Metriken `gradient`/`gloss`/`bevel`/`corner_radius` (0 = flach, alle alten Themen unveraendert); ein Preset setzt Farben UND Plastik. Gemeinsame Flaechen-Routine `ui_flaeche` in vm.rs (erhaben/versenkt). **Gotcha:** die Plastik-Werte muessen VOR `self.gfx.as_mut()` gelesen werden -- der Aufruf leiht `self` veraenderlich aus, danach ist `self.ui_state` nicht mehr lesbar (daher `UiPlastik` als Buendel). | — |
| `scene` | Stack-basierter Scene-Manager. `SCENE_PUSH/POP/SWITCH/CURRENT`, pro-Scene-Daten via `SCENE_SET_INT/FLOAT/STRING/BOOL` + `_OR`-Variante. | — |
| `save` | Persistente Save-Slots, JSON-Backend, Versionsfeld. `SAVE_NEW/LOAD/LOAD_OR_NEW/WRITE`, `SAVE_SET/GET_INT/FLOAT/STRING/BOOL`. | `SAVE_HANDLE` |
| `astar` | A*-Pathfinding auf Tile-Grid. `ASTAR_NEW/SET_WALL/FIND/PATH_X/PATH_Y`. Manhattan/Euclid/Chebyshev, Diagonal-Toggle, Anti-Cornercutting. | `ASTAR_GRID` |
| `vec2` | 2D-Vektor mit Operator-Overloading (`+`, `-`, `*`, `/`, `=`, `<>`). `VEC2_NEW/X/Y/LENGTH/NORMALIZE/DOT/CROSS/DISTANCE/LERP/PERP/REFLECT/ANGLE/FROM_ANGLE`. Immutable. | `VEC2` |
| `m3d` | 3D-Mathe: **VEC3/VEC4/QUAT/MAT4** (immutable, Operator-Overloading `+ - * / = <>`, inkl. `mat*mat`/`mat*vec`/`quat*quat`). Quaternionen (`QUAT_FROM_AXIS_ANGLE/EULER/SLERP/ROTATE_VEC3`), Matrizen (`MAT4_TRS/MUL/INVERT/LOOKAT/PERSPECTIVE/ORTHO/...`, column-major). Rendering via **`MODEL_MATRIX(handle, mat[, tint])`** (hierarchische Transforms/Bones/Gizmos) + **`MODEL_INSTANCED(handle, mats[, tint[, anzahl]])`** -- `tint` darf eine Farbe ODER ein `ARRAY OF INTEGER` sein (eine Farbe je Matrix); auch dann **EIN Draw-Call**: raylibs `DrawMeshInstanced` uebertraegt nur Matrizen, darum reist die Farbe (RGBA 0..1) in der untersten Zeile der Matrix mit (bei Lage/Drehung/Groesse immer 0 0 0 1), INST_VS liest sie und setzt die Zeile zurueck (`instanz_farben` in graphics.rs; seit 2026-10-27, vorher ein Draw-Call je verschiedener Farbe; 2600 Farben 653 -> 2380 Bilder/s). Echtes GPU-Instancing: dasselbe Mesh mit N MAT4-Welt-Matrizen aus einem `ARRAY OF MAT4`/`TUPLE` in EINEM Draw-Call via raylib `DrawMeshInstanced`; eigener schlanker Instancing-Shader mit Ambient+bis-4-Lichtern, kein PBR/IBL/Schatten/Normal-Maps) + **`CAMERA3D_VIEW/PROJECTION(mat)`** (Ortho/Custom-Frustum) — native-only (dhrt). Doku `docs/module-m3d.md`, Demos `examples/103_m3d.dh` + `examples/104_instancing.dh`, Tests `tests/pruef/grafik/m3d.dhtest`. | `VEC3`/`VEC4`/`QUAT`/`MAT4` |
| `input` | Action-basiertes Input-Mapping mit Edge-Detection. `INPUT_BIND/UNBIND/UPDATE`, `INPUT_HELD/PRESSED/RELEASED/AXIS/BOUND`. Multi-Key-Bindings. **Gamepad-Support**: `JOY_BUTTON_A..Y`, `JOY_DPAD_*` als Bind-Codes, `INPUT_JOY_AXIS(slot, "left_x")` mit Deadzone. | — |
| `regex` | Python-kompatible Pattern-Matching. `REGEX_MATCH/TEST/FIND/FIND_ALL/REPLACE/REPLACE_ONCE/SPLIT`. Pattern-Cache fuer wiederholte Aufrufe. | — |
| `audio` | Erweiterte Audio-API (nativ in dhrt ueber **Kira**/cpal -- eigener Audio-Thread, vom Game-Loop entkoppelt; loeste 2026-06-13 raylib-Audio ab, `rust/drachenhauch_runtime/src/audio.rs`). Channels, Pause/Resume/Fade (native Kira-Tweens), Stereo-Pan, Music-Position (lesen `AUDIO_MUSIC_POSITION`, setzen **`AUDIO_MUSIC_SEEK(sekunden)`** -- der Sprung wirkt erst nach ~0,3-0,4 s, weil der Stream seinen Vorlauf zu Ende spielt; **MOD/XM koennen es nicht** und melden das: ihre Zeitachse sind Pattern/Zeilen, die Sekunden bis dorthin haengen an Tempowechseln im Stueck. Ohne laufende Musik ist es ein FEHLER -- anders als bei PAUSE/RESUME, wo ein Nicht-Treffer nichts verliert, fiele hier ein `LOAD : SEEK : PLAY` lautlos auf Position 0 zurueck). Tone-Generation (`AUDIO_TONE`/`AUDIO_NOISE`) mit Sine/Square/Saw/Triangle/Noise. **`AUDIO_SFX`** -- prozeduraler sfxr-Stil-Synth (Waveform + Pitch-Slide + ADSR + Vibrato + optionale `stereo_width` fuer breiten Stereo-Sound; geteilte Mathematik in drachenhauch/synth.py; der SFX-Generator `dhsfx` exportiert solche Aufrufe, Pan via `AUDIO_PAN`). Liefert kompatible `SOUND`-Objekte (auch fuer `PLAYSOUND` nutzbar). **Tracker-Module** `.mod`/`.xm` laufen ueber `PLAYMUSIC`/`AUDIO_MUSIC_LOAD` in **Echtzeit gestreamt** (Kira-Custom-`Sound` `ModuleSound` pollt den reinen Rust-Player `xmrs`/`xmrsplayer` auf dem Audio-Thread; sofort geladen, exaktes Endlos-Loopen, Pitch-Resampler + Volume-Ramp im Sound, Steuerung via `Arc<ModShared>`-Atomics, Modul geleakt + im Drop freigegeben) -- echter 4-Kanal-Amiga-Sound, Demo `examples/115_modplayer.dh`. **Sampler `SAMPLE_*`** (Amiga/Paula-Prinzip): `SAMPLE_LOAD(pfad$)->SAMPLE`, `SAMPLE_PLAY(sample, halbtoene, vol[, dur_ms])->AUDIO_CHANNEL` (Resampling per linearer Interpolation = Tonhoehe wie Geschwindigkeit; resampelte Noten gecacht), `SAMPLE_SET_LOOP(s, a, e[, "pingpong"])`/`SAMPLE_LEN`, dazu `SAMPLE_FROM_BUFFER` (16-Bit-PCM) und `SAMPLE_NOTE` (Note als SOUND mit AUDIO_NOTE-Huellkurve, fuer AUDIO_PLAY_AT/MIX). One-Shot (dur<=0) fuer Drums/Hits, dur>0 + Loop-Region fuer gehaltene Noten. Reine Resampling-Mathematik = freie `resample()` in audio.rs (Rust-`#[test]`); Demo `examples/116_sampler.dh`. **Paula-Lo-Fi** `AUDIO_LOFI(an[, bits[, cutoff_hz]])` -- Bit-Crush (Default 8-bit) + LED-Tiefpass (Default 3300 Hz) fuer NEU synthetisierte Sounds (TONE/NOISE/SFX/SAMPLE_PLAY; Cache wird geleert); pure `lofi_chain()` mit Rust-`#[test]`. **Mixer-Busse** `AUDIO_BUS_VOLUME(bus$, vol)`/`AUDIO_BUS_GET_VOLUME(bus$)` mit `bus$` = `sfx`/`music`/`master` -- SFX-/Musik-Master getrennt (Kira-Sub-Tracks: SFX/Sampler/Synth -> sfx_track, Musik -> music_track, beide -> Main mit dem FFT-Tap; Bus×Sound-Volume multiplizieren). **Echtzeit-Effekte je Bus** (Kira-Effektkette am Track, live steuerbar, kein Buffer-Bake): `AUDIO_FILTER(bus$, cutoff_hz[, resonance])` (Tiefpass, SID/Acid-Sweep), `AUDIO_REVERB(bus$, mix[, feedback[, damping]])` (Hall), `AUDIO_DELAY(bus$, mix[, feedback[, time_ms]])` (Echo, eigener Ringpuffer-Effekt -> Zeit zur Laufzeit aenderbar, 1..4000 ms), `AUDIO_DISTORTION(bus$, amount[, mix])` (Overdrive/Fuzz), `AUDIO_COMPRESSOR(bus$, threshold_db, ratio[, makeup_db])` (Dynamik, ratio<=1=aus), `AUDIO_EQ(bus$, freq_hz, gain_db[, q])` (Glocken-EQ, gain 0=transparent); Signalfluss EQ->Filter->Distortion->Compressor->Reverb->Delay, neutral bis aktiviert, Demo `examples/117_audiofx.dh`. **Clock** `AUDIO_CLOCK_NEW(ticks_per_second)->AUDIO_CLOCK` (Kira-Uhr fuer sample-genaues Musik-/Rhythmus-Timing; startet pausiert) + `AUDIO_CLOCK_START/PAUSE/STOP/REMOVE`, `AUDIO_CLOCK_TICKING`/`AUDIO_CLOCK_TICKS`, `AUDIO_CLOCK_SET_SPEED` -- und **`AUDIO_PLAY_AT(sound, clock, ticks[, volume[, loops]])`**: Sound-Start exakt auf einen Clock-Tick geplant, getrieben vom Kira-Audio-Thread selbst (KEIN Polling/Update-Call noetig -- anders als das frame-getriebene `timer`-Modul). BPM->ticks_per_second rechnet der Aufrufer selbst um (`bpm / 60.0 * subdivisions`). Ticking-Status wird im Wrapper selbst mitgefuehrt (nicht direkt Kiras `ClockHandle::ticking()`), weil Kira das nur asynchron per Audio-Thread-Kommando spiegelt -- eine Abfrage direkt nach START/STOP koennte sonst kurz den alten Wert zeigen. **Nicht-lineare Easings** fuer Fades/Slides: optionaler trailing `easing$`-Parameter (`"linear"` Default/`"in"`/`"out"`/`"inout"`, quadratisch) bei `AUDIO_PLAY` (fade_in_ms), `AUDIO_STOP` (fade_out_ms), `AUDIO_PAN_SLIDE` (dauer_ms), `AUDIO_MUSIC_PLAY`/`AUDIO_MUSIC_STOP` (fade_in/out_ms) -- vorher liefen alle Tweens linear, obwohl Kira `Easing::{In,Out,InOut}Powi` eingebaut hat. Interner Helfer `FadeCurve` (audio.rs) konvertiert zu `kira::Easing` fuer den Kira-Tween-Pfad (Stream/Static-Sounds) UND dupliziert dieselbe Kurven-Mathematik als reine `apply()`-Funktion fuer den MOD/XM-Modul-Fade (eigener Atomics-Ramp in `ModShared`, kein Kira-Tween beteiligt) -- beide Pfade klingen dadurch identisch. Rust-`#[test]`s verifizieren die Kurven-Mathematik gegen Kiras eigene Formel. **Raeumliches Audio (Listener/Emitter):** `AUDIO_LISTENER_NEW(x,y,z)->AUDIO_LISTENER` ("Ohr" der Szene, z.B. Kamera-/Spielerposition; unrotiert blickt -Z), `AUDIO_LISTENER_SET_POSITION`/`AUDIO_LISTENER_SET_ORIENTATION(listener, yaw_grad)` (nur Y-Achsen-Yaw -- deckt die typische Top-Down-/3rd-Person-Kamera ab, ohne BASIC-Nutzern volle Quaternionen zuzumuten) + `AUDIO_LISTENER_REMOVE`; `AUDIO_EMITTER_NEW(listener,x,y,z[,min_dist[,max_dist]])->AUDIO_EMITTER` (ein raeumlicher Kira-Sub-Track, an einen Listener + Position gebunden; Kira berechnet Panning + lineare Lautstaerke-Abnahme zwischen min_dist=laut/max_dist=lautlos komplett selbst -- keine eigene DSP) + `AUDIO_EMITTER_SET_POSITION`/`AUDIO_EMITTER_REMOVE`; **`AUDIO_PLAY_ON(sound,emitter[,loops[,volume[,fade_in_ms[,easing$]]]])->AUDIO_CHANNEL`** startet einen Sound auf dem Emitter-Track statt dem flachen SFX-Bus -- der zurueckgegebene `AUDIO_CHANNEL` ist danach identisch mit `AUDIO_PAUSE`/`STOP`/`VOLUME`/... steuerbar (`StaticSoundHandle` unterscheidet nicht, von welchem Track-Typ es kommt). Listener/Emitter im selben Tombstone-Vec-Pattern wie Clocks (Kira kennt weder `remove_listener()` noch `remove_spatial_sub_track()` -- nur Handle-Drop). `mint`-Crate (winzige, abhaengigkeitsfrei Interop-Structs) baut die Position/Rotation-Werte fuer Kiras API, ohne `glam` direkt einzubinden. Rust-`#[test]`s verifizieren `yaw_quat()` (Einheits-Quaternion, korrekte Komponenten). Demo `examples/139_audio_spatial.dh`. **Modulatoren (LFO + Tweener):** `AUDIO_LFO_NEW(wellenform$, hz [, amplitude [, mitte]])` -> `AUDIO_MOD` (`sine`/`triangle`/`saw`/`pulse`), `AUDIO_LFO_SET`, `AUDIO_LFO_WAVEFORM`; `AUDIO_TWEENER_NEW([start])` + `AUDIO_TWEENER_TO(mod, ziel, dauer_ms [, easing$])`; gebunden per `AUDIO_MODULATE(bus$, ziel$, mod, min, max)` mit ziel$ = **`volume`** (Tremolo) / **`pan`** (Auto-Pan) / `filter` / `resonance` / `reverb` / `distortion`; dazu `AUDIO_BUS_PAN(bus$, pos)` fuer eine feste Bus-Balance (-1..+1) -- vorher liess sich nur ein EINZELNER Kanal pannen, entfernt per `AUDIO_MOD_REMOVE`. Der Wertebereich des Modulators (LFO: -1..+1 bei Standard-Amplitude) wird auf `min..max` abgebildet. **Der Punkt daran:** Kira faehrt sie auf dem AUDIO-Thread -- Tremolo, Vibrato, Wobble-Bass, Auto-Pan und Filter-Sweeps laufen sample-genau weiter, auch wenn die Bildrate einbricht, und das DH-Programm rechnet pro Frame NICHTS nach. LFO und Tweener teilen sich den Handle-Typ `AUDIO_MOD`; ein LFO-Aufruf auf einem Tweener (und umgekehrt) meldet das im Klartext. Doku `docs/module-audio-modulatoren.md`, Demo `examples/150_audio_modulatoren.dh`. | `AUDIO_CHANNEL`, `SAMPLE`, `AUDIO_CLOCK`, `AUDIO_LISTENER`, `AUDIO_EMITTER`, `AUDIO_MOD` |
**Noten und Mischen** (2026-09-04, gefunden beim Tracker-Piloten): `AUDIO_NOTE(wf$, freq, dauer_ms, attack, decay, sustain, release, vol[, vib_depth, vib_speed, detune_cents, slide_halbtoene])` -- eine gehaltene Note mit echter ADSR (Sustain-PEGEL, Release haengt hinten an, Laenge = dauer + release), Detune-Schicht und Portamento in Halbtoenen; `AUDIO_SFX` kann das nicht, es kennt nur drei Zeiten. `AUDIO_SOUND_NEW(dauer_ms)` (Stille), `AUDIO_SOUND_MIX(ziel, quelle, offset_ms[, vol[, pan]])` (addieren, NICHT geklemmt, ohne pan bleiben die Kanaele der Quelle), `AUDIO_SOUND_NORMALIZE(sound[, spitze])` (liefert den Faktor) -- damit wird aus vielen Klaengen eine WAV. Rechenkern `build_note_buffer` mit Rust-Tests an der nachgemessenen Huellkurve; Tests `tests/pruef/ton/audio_note_mix.dhtest`.

**FLAC** (2026-09-21, Frage des Nutzers): als Klang ging es immer, als MUSIK mit Schleife (die
Vorgabe von `AUDIO_MUSIC_PLAY`) blieb es STUMM -- Kira meldete nichts, der Klang stand nur auf
`Stopped`. Ursache in Symphonia 0.6 (`symphonia-bundle-flac`, `PacketParser::resync`): der
Paketbauer wird nur zurueckgesetzt, wenn sich der Leser beim Resync BEWEGT; landet ein Sprung
genau auf dem ersten Frame (Dateien unter 16 KB immer, mit SEEKTABLE oft), bleibt der Zustand
vom Dateiende stehen und das naechste Lesen endet mit `UnexpectedEof`. Nachgestellt mit
Symphonia allein (lesen bis Ende, seek 0, lesen -> 1 Paket, dann Fehler). Ausweg: eigener
Kira-`Decoder` `src/flac_strom.rs`, der vor jedem Sprung die Datei NEU oeffnet; `musik_strom`
in audio.rs nimmt ihn fuer alles mit der Kennung `fLaC`, sonst bleibt Kiras Weg. `symphonia`
ist dafuer direkte Abhaengigkeit (dieselbe 0.6 wie in Kira). Tests `tests/pruef/ton/audio_flac.dhtest`
(4: Beilagen aus einem kleinen FLAC-Schreiber ausserhalb der Laufzeit -- es gab hier kein
ffmpeg/flac --, mono und stereo Punkt fuer Punkt gegen die Sinusformel, Musik muss
zurueckspringen, kaputte Datei ist ein Fehler).

**Klang anschauen/sichern** (am SOUND-Handle, gilt also fuer TONE/NOISE/SFX/geladene Dateien): `AUDIO_SOUND_WAVE(sound, anzahl)` -> ARRAY OF FLOAT (je Abschnitt das Sample mit dem GROESSTEN BETRAG samt Vorzeichen -- gemittelt hebt sich eine Schwingung gegen null auf und die Anzeige zeigt einen Strich) und `AUDIO_SAVE_WAV(sound, pfad$[, bits])` (16 signed / 8 unsigned, so will es die WAV-Spezifikation; Mono bleibt einkanalig, Stereo erst wenn sich die Kanaele unterscheiden). **Falle, die erst das Nachmessen zeigte:** die Lautstaerke steckt schon in den Frames (`make_data_mono`), `slot.vol` obendrauf machte aus 0.7 eine 0.49 -- und `slot.vol` ist ohnehin die ABSPIEL-Lautstaerke des letzten AUDIO_PLAY. Gebaut fuer den SFX-Generator `examples/183_sfx_generator.dh`, Tests `tests/pruef/ton/audio_sound_io.dhtest` (WAVs mit `--- ton` bzw. ueber ihre Bytes gegengelesen -- ein Format, das nur der eigene Schreiber liest, ist nicht geprueft).

| `chart` | **Diagramme.** `CHART_NEW(art$,x,y,b,h)` -> `CHART` mit art$ = `kuchen`/`donut` (Kuchen/Ring), `balken` (senkrecht/waagerecht, gruppiert/gestapelt), `linie`/`flaeche` (Verlaufskurven, gleitendes Fenster fuer Live-Werte), `tacho` (Rundskala mit Zeiger `nadel`/`balken`/`pfeil`, Farbzonen via `CHART_ZONE`). Daten kurz (`CHART_ADD(c,name$,wert[,farbe])`) oder voll (`CHART_SERIES` + `CHART_DATA`/`CHART_PUSH`/`CHART_SET_POINT`); dazu `CHART_GET/COUNT/SERIES_COUNT/LABEL/CLEAR/BOUNDS/STAT`. **Stil ueber vier String-Setter statt ~40 Builtins:** `CHART_SET` (Text), `CHART_SET_NUM` (Zahlen), `CHART_SET_COLOR` (Farben), `CHART_SET_FLAG` (Schalter) -- Schluessel-Tabellen `KEYS_STR/NUM/COLOR/FLAG` in `chart.rs`, unbekannter Schluessel = Fehler, der die gueltigen auflistet. `CHART_THEME` (dunkel/hell/neon/pastell) + `CHART_PALETTE`. **Alpha/Schatten/Verlaeufe:** alle Farben nehmen `RGBA()` (0xAARRGGBB, Alpha 0 = DECKEND -- Helfer `with_alpha`/`scale_rgb` heben das vorher an); `deckkraft`/`flaeche_deckkraft` als globale Regler, `schatten`+`schatten_weich` (gestaffelte Kopien, raylib hat keinen Formen-Weichzeichner) mit `schatten_daten` auch fuer Balken/Segmente/Zeiger, `verlauf` (Hintergrund) und `verlauf_daten` (Balken/Flaeche senkrecht, Kuchen als abgedunkeltes Innenband = Naeherung, kein Radialverlauf). `animation` + `CHART_UPDATE(c, DELTA())` laesst Werte nachziehen -- **ohne Animation zeichnet `draw` direkt die echten Werte** (`anzeige()`), sonst waere CHART_UPDATE auch ohne Animationswunsch Pflicht. Nur `CHART_DRAW` braucht ein Fenster (in `vm.rs`), alles andere ist pure. Neues Zeichen-Primitiv dafuer: `Cmd::Ring` (raylib `draw_ring`) deckt Kuchenstueck/Donut/Tacho-Bogen ab, plus `text_width_at` (Breite bei expliziter Groesse). **Farbe `0` ist SCHWARZ, nicht "Palette"** -- dafuer `-1` bzw. Argument weglassen. **Sechs Arten** (nicht vier): dazu `leiste`/`bar_gauge` (liegende oder stehende Leiste mit wanderndem Marker) und `led`/`lampen` (diskrete Zellen, leuchten bis zum Wert) -- beide einwertig wie der Tacho, teilen sich dessen Farbzonen. Sie setzen `ausrichtung` selbst auf `waagerecht`, weil die Vorgabe `senkrecht` nur fuer Balkendiagramme richtig ist. **Skalen-Farbverlauf** ist eine EIGENE Farbrolle (`skala_von`/`skala_mitte`/`skala_bis`, rot->gelb->gruen je Thema) -- NICHT die Palette: die ist kategorial und ergibt interpoliert einen Regenbogen ohne Richtung. Farbzonen schlagen den Verlauf. **Tacho-Gestaltung:** `zifferblatt` = `ring`/`segmente`/`striche`/`baender`, `blatt_teile`/`blatt_luecke`/`blatt_dicke`, `fassung` (metallischer Ring aus gestaffelten Ringen -- ein Verlauf ENTLANG eines Kreises geht mit `ring` nicht), `CHART_ZONE(..., name$)` beschriftet die Zone entlang des Bogens (untere Haelfte wird gedreht), `wertanzeige` = `aus`/`innen`/`pille`/`blase`/`am_zeiger` (Pille nimmt die Farbe der getroffenen Zone). Der Tacho haengt allein an `wertanzeige` -- ihn zusaetzlich an `werte` zu koppeln liess ihn stumm, weil das per Vorgabe `aus` ist. **Maus:** `CHART_DRAW` wertet sie selbst aus (kein Zusatzaufruf) -> `CHART_HOVER`/`_SERIES`/`_LABEL$`/`_VALUE`, `CHART_CLICKED`/`_SERIES`; Schalter `hover`/`tooltip`, Zahlen `hover_tempo`/`hover_weite`/`hover_glanz`. Damit die Maus nicht neben dem trifft, was zu sehen ist, liegt die Geometrie an EINER Stelle (`kuchen_geom`/`kuchen_stuecke`/`achsen_geom`/`balken_geom`/`legende_abzug`), die Treffertest UND Zeichnen benutzen. Die Hervorhebung mischt gegen WEISS statt RGB zu skalieren -- beim Skalieren klemmt der groesste Kanal bei 255 und hervorgehobenes Orange wurde gelb. **Linien:** `punktform` (kreis/quadrat/raute/dreieck), `treppe`, `strich` (Strichlaenge; Phase laeuft ueber den GANZEN Zug weiter, sonst verdichtet sich das Muster bei engen Stuetzpunkten), `fadenkreuz`. `glatt`+`treppe` schliessen sich aus, die Treppe gewinnt. Doku `docs/module-chart.md`, Demo `examples/154_chart.dh`, Tests `tests/pruef/module/modules_chart.dhtest` + Rust-`#[test]`s. | `CHART` |
| `curves` | Animation-Kurven (komplementaer zu `tween`'s Easings): `CURVE_BEZIER/BEZIER2`, `CURVE_CATMULL/CATMULL2`, `CURVE_HERMITE`, `CURVE_LERP`, `CURVE_SMOOTHSTEP`, `CURVE_SMOOTHERSTEP`. Pure Functions, kein State. | — |
| `net` | TCP + UDP via stdlib-Sockets (cross-platform). Default non-blocking fuer Game-Loops. `NET_TCP_LISTEN/ACCEPT/CONNECT`, `NET_SEND/RECV`, `NET_UDP_BIND/SEND/RECV`. Encoding: UTF-8. | `NET_LISTENER`, `NET_SOCKET`, `NET_UDP` |
| `midi` | Noten von einem angeschlossenen Instrument lesen und welche hinausschicken. Feature `midi` (Crate `midir`: WinMM/ALSA/CoreMIDI), also nur in `--hardware`-Bauten -- **ausser** `MIDI_NOTE_NAME$`/`MIDI_NOTE_FREQ`, die nur umrechnen und darum ungegatet in `midi.rs` stehen (samt Rust-`#[test]`s; nur so ist der nuetzlichste Teil auch auf einer Maschine ohne Anschluss pruefbar). Auflisten `MIDI_IN_COUNT/NAME$`, oeffnen `MIDI_IN_OPEN` -> `MIDI_IN`, empfangen ueber das Cursor-Muster von `db`/`mqtt` (`MIDI_NEXT` + `MIDI_NOTE/VELOCITY/CHANNEL/IS_NOTE_ON`), senden `MIDI_NOTE_ON/OFF/CC/SEND`. **Zwei Protokoll-Eigenheiten:** die meisten Instrumente schicken Note-AUS als Note-AN mit Anschlag 0 (`MIDI_IS_NOTE_OFF` faengt beide, sonst enden Toene nie), und Kanaele zaehlen nach aussen 1..16 statt 0..15. Die Entschluesselung eingehender Nachrichten arbeitet ueber ROHE BYTES statt ueber den Geraetetyp (`status_von`/`kanal_von`/`ist_note_aus`/... in midi.rs, die `&Eingang`-Fassungen sind Einzeiler darueber) -- haenge sie am Geraet, ist sie ohne Instrument NIRGENDS pruefbar, so ist sie es ueberall: neun ungegatete Rust-`#[test]`s mit erfundenen Nachrichten decken beide Note-aus-Formen, Kanal 1/16, Regler, leere und zu kurze Nachricht ab. Der Rueckruf laeuft auf midirs eigenem Faden in eine Warteschlange mit **1024** Plaetzen; beim Ueberlauf faellt die AELTESTE weg (wer live spielt, will den aktuellen Anschlag). Uhr/Active-Sensing/SysEx werden weggelassen. **Nicht umgesetzt:** SysEx, MIDI-Uhr/Timecode, `.mid`-Dateien, virtuelle Anschluesse. **Der ganze Kreis ist geprueft** -- Tests, die einen VIRTUELLEN Loopback-Port benutzen (loopMIDI, `winget install TobiasErichsen.loopMIDI`; ein Port unter dem Portnamen als Ein- UND Ausgang, genau daran erkannt, sonst uebersprungen). Damit sind Note-an-mit-Anschlag-0 und der 1024er-Deckel samt aelteste-faellt-weg belegt statt behauptet -- ein Keyboard braucht es dafuer nicht. Doku `docs/module-midi.md`, Demo `examples/181_midi.dh`. | `MIDI_IN`, `MIDI_OUT` |
| `mqtt` | **MQTT-3.1.1-Client** (das im Maker-/IoT-Bereich dominante Pub/Sub-Protokoll fuer ESP32/IoT-Steuerung) -- direkt gegen die OASIS-Spec implementiert, Feature `net` (bereits im Standard-Build; bringt rustls fuer TLS mit). **QoS 0 und 1** (`MQTT_PENDING`/`MQTT_FLUSH`), `MQTT_UNSUBSCRIBE`, `MQTT_WILL`, TLS ueber `mqtts://host` + `MQTT_TLS_CA`; kein QoS 2, keine Sitzung ueber die Verbindung hinaus. `MQTT_CONNECT(host,port,client_id[,keepalive_s[,user[,pass]]])`, `MQTT_PUBLISH(h,topic,payload[,retain[,qos]])`, `MQTT_SUBSCRIBE(h,topic[,qos])`, `MQTT_UPDATE` (Pro-Frame-Polling + automatisches Keepalive-PINGREQ), eingehende Nachrichten ueber Cursor-Muster wie `db` (`MQTT_NEXT_MESSAGE`/`MQTT_MESSAGE_TOPIC`/`MQTT_MESSAGE_PAYLOAD`, analog `DB_NEXT`+`DB_GET_*`). Doku `docs/module-mqtt.md`, Demo `examples/148_mqtt.dh`. | `MQTT_HANDLE` |
| `ecs` | Entity-Component-System. World mit Entity-IDs (INTEGER) und benannten typed Components (INT/FLOAT/STRING/BOOL/OBJ). Query 1/2/3-fach via Component-Intersection. `ECS_NEW_ENTITY`, `ECS_ADD_INT`, `ECS_QUERY2`, etc. Plus **Bulk-System-Ops** (`ECS_INTEGRATE_FLOAT`, `ECS_SCALE_FLOAT`, `ECS_FILL_*`, `ECS_CLAMP_FLOAT`, `ECS_REMOVE_DEAD`, `ECS_COUNT_WITH`) — siehe eigener Abschnitt unten. Nativ in `rust/drachenhauch_runtime/src/ecs.rs` (die fruehere Python-Fassung `modules/ecs_py.py` ist mit Stufe B entfernt). | `ECS_WORLD` |
| `html` | HTTP-GET/POST/DOWNLOAD + HTML-Parsing (pure stdlib). `HTTP_GET/POST/DOWNLOAD`, `HTTP_STATUS/HEADER`, `URL_ENCODE/DECODE`, `HTML_TEXT`, `HTML_FIND_ALL`. | — |
| `bt` | Bluetooth Low Energy (BLE) via `bleak`. Scan, Connect, Service/Characteristic-Listing, Read/Write/Notify auf Characteristics. Externer Dep, IoT/Sensor-Targets. | `BT_HANDLE` |
| `serial` | RS-232 / USB-COM nativ ueber die Rust-Crate `serialport` (kein `pyserial` noetig). `SERIAL_OPEN/READ/WRITE/READLINE/AVAILABLE/FLUSH/TIMEOUT`. | `SERIAL_HANDLE` |
| `firmata` | Direkte Arduino/ESP32-**Pin-Steuerung** ueber StandardFirmata (kein eigener Sketch/Text-Protokoll noetig -- einmalig StandardFirmata hochladen). Leitung seriell (Feature `serial`) ODER `tcp:host:port` (StandardFirmataWiFi, Port 3030) -- darum in JEDEM Bau. `FIRMATA_PORTS/OPEN/CLOSE/IS_OPEN/FIRMWARE$`, `FIRMATA_PIN_MODE`, `FIRMATA_DIGITAL_WRITE/READ`, `FIRMATA_ANALOG_WRITE/READ`, `FIRMATA_SERVO_*`, `FIRMATA_I2C_*`, `FIRMATA_STEPPER_*` (AccelStepperFirmata, braucht ConfigurableFirmata), `FIRMATA_UPDATE` (Pro-Frame-Polling wie `INPUT_UPDATE`/`TIMER_UPDATE`). Kein OneWire/Encoder. **Zwei Nummerierungen** (echte Protokoll-Eigenheit): Schreiben nimmt die rohe digitale Pin-Nummer, `FIRMATA_ANALOG_READ` nimmt den Analog-**Kanal** (A0=0, A1=1, ...) -- nicht dieselbe Zahl fuer denselben physischen Pin. Doku `docs/module-firmata.md`, Demo `examples/147_firmata.dh`. | `FIRMATA_HANDLE` |
| `usb` | USB-HID via `hidapi`. Maker-Boards, Programmer, Custom-Controller. `USB_LIST/OPEN/READ/WRITE/PRODUCT`. | `USB_HANDLE` |
| `wifi` | WiFi-Management (Windows-only via `netsh wlan`). `WIFI_SCAN/CONNECT/DISCONNECT/CURRENT/SIGNAL/PROFILES`. | — |
| `tiled` | Tiled-Maps (JSON-Format, kein TMX) **lesen, aendern, anlegen und schreiben**. `TILED_LOAD`, Layer-/Tile-/Object-Access, Per-Tile/Per-Object-Custom-Properties (`solid`, `damage`, ...). Industriestandard fuer 2D-Level-Design. Plus **Bulk-Ops** fuer Generierung/Editor: `TILED_FILL_RECT`, `TILED_REPLACE`, `TILED_COUNT_GID`, `TILED_FLOOD_FILL` (Bucket-Fill). **Schreiben (2026-08-31, gefunden beim Tilemap-Piloten -- das Modul war bis dahin ein reiner Leser):** `TILED_NEW`, `TILED_ADD_LAYER`, `TILED_ADD_TILESET`, `TILED_TILESET_TILES`, `TILED_SAVE`, dazu `TILED_LAYER_RENAME` / `TILED_LAYER_VISIBLE` / `TILED_LAYER_SET_VISIBLE` / `TILED_REMOVE_LAYER` / **`TILED_MOVE_LAYER`** (die Reihenfolge der Ebenen IST ihre ZEICHENreihenfolge -- die erste liegt hinten, Umsortieren aendert also das Bild; herausnehmen und einsetzen, nicht tauschen, weil ein Tausch bei einem Sprung ueber mehrere Stellen etwas anderes waere). **Die `firstgid` vergibt die Laufzeit selbst** (deshalb braucht `TILED_ADD_TILESET` die Kachelzahl) -- sie von Hand setzen zu lassen waere die unangenehmste Fehlerquelle des Formats: ueberlappende Bereiche zerstoeren stillschweigend die Zuordnung ALLER Kacheln, ohne Fehlermeldung. **Die Sichtbarkeit einer Ebene ist nicht nur Anzeige**, Tiled speichert sie -- ohne den Setter liess sich eine ausgeblendete Ebene gar nicht so sichern. Der Namensindex (Name -> Position) wird bei Umbenennen/Entfernen neu aufgebaut, sonst zeigt ein stehengebliebener Eintrag stumm auf die Nachbar-Ebene. **Geprueft wird der Schreiber an einem FREMDEN Leser** (drachenhauch/tilemap/document.py, dem Modell des Qt-Editors), nicht am eigenen -- ein Format, das nur sein Schreiber wieder liest, ist nicht geprueft, sondern nur in sich stimmig. **Objekt-Ebenen und Eigenschaften anlegen (2026-09-02):** `TILED_ADD_OBJECT_LAYER`, `TILED_ADD_OBJECT`, `TILED_TILE_SET_PROP`/`REMOVE_PROP`, `TILED_OBJECT_SET_PROP`/`REMOVE_PROP` -- bis dahin konnte das Modul beides nur LESEN, also liess sich im Programm kein Spawn-Punkt setzen und keiner Kachel `solid` mitgeben. Der SCHREIBER war schon vollstaendig (`speichern` gab objectgroup und tiles aus), es gab nur nichts zu schreiben. **EIN Setzer je Ziel statt vier:** die Leser muessen typisiert sein (dort sagt der Aufrufer, was er erwartet), der Wert traegt seinen Typ beim Schreiben schon mit sich; ARRAY/MAP/Handles werden abgelehnt, weil Tiled genau vier Arten kennt. Adressiert wird ueber die GID wie beim Lesen, samt Flip-Bit-Maskierung -- sonst legte eine gespiegelte Kachel ihre Eigenschaft woanders ab. Geprueft gegen den FREMDEN Leser (`tests/pruef/module/tiled_objekte_eigenschaften.dhtest`). Objekte lassen sich auch wieder **entfernen und aendern** (`TILED_REMOVE_OBJECT`, `TILED_OBJECT_SET_NAME`/`SET_TYPE`/`SET_RECT` -- alle vier Masse auf einmal, weil Verschieben und Groessenaendern in einem Editor dieselbe Geste sind). Und `TILED_TILE_PROP_KEYS`/`TILED_OBJECT_PROP_KEYS` zaehlen die Schluessel AUF -- ohne sie liess sich nicht anzeigen, was eine Kachel hat (`TILED_TILE_HAS_PROP` beantwortet nur eine Frage, die man schon kennt); sortiert, weil die Ablage eine HashMap ist. **Zwei Schreiberfehler (2026-09-14):** `nextobjectid` stand fest auf 1 und die Objekt-Kennungen zaehlten je EBENE ab 1 -- Tiled vergab beim Bearbeiten doppelte Kennungen. Jetzt traegt jedes Objekt eine kartenweite `id` (`TiledMap::next_object_id`, beim Laden ueber `kennungen_ordnen` eindeutig gemacht, auch fuer alte Dateien mit Doppelten), und `nextobjectid` liegt ueber allen. Und die Eigenschaften (Kachel wie Objekt) kamen in HashMap-Reihenfolge heraus, dieselbe Karte zweimal gesichert gab zwei Dateien -- jetzt nach Namen sortiert, `tiles` nach Kachelnummer (`eigenschaften_json`/`kacheln_json`). Nicht angelegt werden koennen: isometrische/unendliche Karten und Objekte, die keine Rechtecke sind (Polygon, Ellipse). Doku `docs/module-tiled.md`, Editor `examples/187_tilemap_editor.dh`, Tests `tests/pruef/module/tiled_schreiben.dhtest`. | `TILED_MAP` |
| `tile_collide` | Box-vs-Tilemap-Kollision. `TILE_SWEEP_X/Y` mit separat-Achsen-Sweep-Pattern. Solid-Detection via `solid`-Property (mit Convention-Fallback). Klassische Platformer-Physik. Sweep nativ via `gb_native.TileCollider` (Solid-Maske einmal gespiegelt+gecacht), sonst Python-`_sweep_axis`. | — |
| `controller` | Character-Controller mit Coyote-Time, Jump-Buffer, Variable-Jump-Height. `CHAR_NEW/SET_INPUT/UPDATE`, `CHAR_X/Y/VX/VY`, `CHAR_ON_GROUND/WALL_LEFT/RIGHT`. Konfigurable Move-Speed, Jump-Velocity, Gravity, Coyote/Buffer-Frames, Variable-Jump-Cut. | `CHAR_CONTROLLER` |
| `g3d` | **3D-Grafik** (`dhrt`, Grafik-Feature — ohne `--no-graphics`-Build). Immediate-Primitive: `CAMERA3D`, `CUBE`/`CUBE_WIRES`, `SPHERE`/`SPHERE_WIRES`, `CYLINDER` (Kegel via r_oben=0), `PLANE`, `LINE3D`, `POINT3D`, `GRID3D`. **3D-Modelle** (wiederverwendbare MODEL-Handles): `LOADMODEL` (OBJ/GLTF), prozedural `MESH_CUBE/SPHERE/CYLINDER/TORUS/KNOT/PLANE` + `MESH_HEIGHTMAP` (Terrain aus Graustufen-Image), zeichnen via `MODEL`/`MODEL_EX` (Achsen-Rotation)/`MODEL_WIRES`, `MODEL_TEXTURE` (Diffuse-Map aus LOADIMAGE). **Skelett-Animation** (geriggte GLTF/IQM): `MODEL_LOAD_ANIMS(pfad$)` -> ANIM_SET (Integer-Handle), `MODEL_ANIM_COUNT/NAME/FRAMES`, `MODEL_ANIMATE(modell, set, anim_idx, frame)` setzt die Pose (frame loopt). Nutzt seit raylib-rs 6.0 dessen RAII-`ModelAnimations`-Collection (`load_model_animations`/`update_model_animation`; Unload automatisch im `Drop` -- loeste den fruehreren rohen-FFI-Workaround ab, der noetig war weil der 5.x-Wrapper die Structs flach kopierte und dann `UnloadModelAnimations` rief -> Use-after-free). **`MODEL_ANIMATE_BLEND(modell, set, anim_a, frame_a, anim_b, frame_b, blend)`** (neu in raylib 6.0 via `UpdateModelAnimationEx`): blendet weich zwischen zwei Animationen desselben Sets (`blend` 0.0=ganz A .. 1.0=ganz B), z.B. fuer Walk->Run-Uebergaenge statt hartem Anim-Wechsel. Demo `examples/108_skeletal_anim.dh` (CC0-Modell via `examples/assets/download_robot.dh`). **Billboards** `BILLBOARD` (Textur zeigt zur Kamera) + **Ray-Kollision/Picking** `RAY_HIT_BOX`/`RAY_HIT_SPHERE` (Distanz oder -1) und `PICK_BOX`/`PICK_SPHERE` (Mausstrahl, Klick-Selektion). **Picking auf echter Flaeche** (nicht nur Huellkoerper): `RAY_HIT_TRI(ursprung, richtung, 3 Punkte)`/`RAY_HIT_QUAD(ursprung, richtung, 4 Punkte)` + `PICK_TRI`/`PICK_QUAD` — Bodenkacheln, Wandstuecke, frei schwebende Panels. Ohne Backface-Culling (eine Flaeche trifft auch von hinten); die Vierecks-Punkte muessen **reihum** liegen; die Richtung wird vor dem Test normalisiert (sonst waere die Distanz in Vielfachen der Richtungslaenge, raylibs Rohverhalten). Demo `examples/151_picking_flaechen.dh`. **Beleuchtung** (PBR/Cook-Torrance, bis 4 Lichter): `LIGHT_ENABLE`/`LIGHT_AMBIENT`/`LIGHT_DIRECTIONAL`/`LIGHT_POINT`/`LIGHT_SET_POS/COLOR/ENABLED` + `MODEL_LIT(modell)` + `MODEL_PBR(modell, metalness, roughness)` (eingebetteter GGX-Shader) + `MODEL_EMISSIVE(modell, farbe, staerke)` (Eigenleuchten pro Modell — durchschlaegt den Fog; mit Bloom-`POSTFX` echter Neon-Glow, Demo `examples/110_emissive_glow.dh`) + `LIGHT_FOG(farbe, dichte)` (Tiefen-Fog) + `LIGHT_ENV(himmel, boden, intensitaet)` (analytisches IBL — Metalle spiegeln die Umgebung) + `LIGHT_ENV_HDR(pfad$ [, intensitaet])` (**echtes HDR-Cubemap-IBL**: laedt ein equirect-.hdr, berechnet Irradiance/Prefilter/BRDF-LUT-Maps, `useIBLMaps`-Gate; analytischer `LIGHT_ENV`-Pfad bleibt Fallback) + `SKYBOX(an)` (zeichnet die HDR-Umgebung als sichtbaren 3D-Hintergrund — env-Cubemap auf einen kamerazentrierten Wuerfel, ohne Depth-Write). **Schatten** `SHADOW_ENABLE([res])`/`SHADOW_AREA(groesse,dist)`/`SHADOW_TARGET(x,y,z)` (Shadow-Mapping via Depth-FBO + PCF; erstes directional Light wirft Schatten, MODEL_LIT-Modelle werfen+empfangen). **Normal-Mapping** `MODEL_TEXTURE_NORMAL(modell,bild)` (TBN-basiert, MODEL_LIT erzeugt Tangenten; useNormalMap-Gate -> lit Modelle ohne Map unveraendert). **Kamera-Modi** `CAMERA3D_UPDATE(mode)` (1=free/2=orbital/3=first_person/4=third_person, raylib UpdateCamera) + Getter `CAMERA3D_X/Y/Z`/`CAMERA3D_TARGET_X/Y/Z`. Render via raylib `begin_mode3D` beim FLIP (3D zuerst, 2D-HUD obenauf). Doku `docs/rust-runtime.md` (Schritt 6), Demos `examples/82_3d_intro.dh`, `88_3d_models.dh`, `90_billboards_picking.dh`, `91_lighting.dh`, `92_fog.dh`, `93_shadows.dh`, `94_normalmap.dh`, `95_pbr.dh`, `96_ibl.dh`, `99_ibl_hdr.dh`. | — |

**Zusätzlich als Core-Graphics-Built-ins** (kein IMPORT noetig, in dhrt
`vm.rs`/`try_graphics`):

| Bereich | Funktionen | Externer Typ |
|---|---|---|
| Asset-Cache | `LOAD_ASSETS(manifest.json)` — bulk-Preload mit Alias-Cache. `LOADIMAGE` / `LOADSOUND` cachen automatisch (rohem + abs Pfad). | — |
| Z-Layer | `LAYER_DEFINE(name, z)`, `LAYER(name)`, `LAYER_END()`, `LAYER_CLEAR(name)`. Layer-Surfaces mit SRCALPHA, FLIP composiert in z-Order und cleart. | — |
| Sprite-Atlas | `ATLAS_LOAD(manifest.json)` -> `SPRITE_ATLAS`. `ATLAS_DRAW(atlas, name, x, y)` zeichnet einzeln, Camera-aware. `BATCH_DRAW(...)`/`BATCH_FLUSH()` existieren aus Kompatibilitaet zur alten Python-Engine, sind in dhrt aber **kein echtes Batching**: `BATCH_DRAW` ist derselbe Dispatch-Arm wie `ATLAS_DRAW` (sofortiges Emit in den Layer-Command-Puffer), `BATCH_FLUSH()` ist ein No-Op (`vm.rs`: "Recording-Modell: alles flusht beim FLIP"). Kein separater Batch-Queue-Zustand, keine Draw-Call-Ersparnis gegenueber `ATLAS_DRAW`. | `SPRITE_ATLAS` |
| Bulk-Plot | `PLOTS(xs, ys, color [, anzahl])` — viele Pixel in EINEM Aufruf (vektorisiert), `color` = INT (alle gleich) oder ARRAY OF INT (pro Pixel). Groessenordnungen schneller als `PLOT` in einer Schleife (Starfields, Punktwolken). **`anzahl`** zeichnet nur die ersten n Eintraege — ohne sie wird IMMER das ganze Array gezeichnet, ein fest dimensionierter Puffer schleppt also seine ungenutzten Plaetze mit ins Bild. Ein Argument zu viel ist ein Fehler (frueher still ignoriert). | — |
| Bulk-Shapes | `BOXES(x1s,y1s,x2s,y2s,color[,anzahl])`, `CIRCLES(xs,ys,rs,color[,anzahl])`, `LINES(x1s,y1s,x2s,y2s,color[,anzahl])` — viele Shapes in EINEM Builtin-Call (spart den Dispatch pro Shape; gezeichnet wird pro Shape). `color` = INT oder ARRAY (darf laenger als `anzahl` sein). | — |
| Bulk-Tilemap | `TILED_FILL_RECT`, `TILED_REPLACE`, `TILED_COUNT_GID`, `TILED_FLOOD_FILL` (Bucket-Fill, nativ via `gb_native`) — siehe `tiled`-Modul. `DRAWTILEMAP` rendert intern via `blits()`-Batch (1 Call statt rows×cols). | — |
| 2D-Extras | **Nativ in dhrt:** `LINEW(x1,y1,x2,y2,breite[,c])` (dicke Linie), `BOXROUND`/`RECTROUND(x1,y1,x2,y2,radius[,c])` (runde Rechtecke gefuellt/Umriss), `GRADIENTV`/`GRADIENTH(x1,y1,x2,y2,c1,c2)` (Farbverlauf-Blocks), `SPLINE(xs,ys[,c[,breite]])` (Catmull-Rom durch Punkte). Demo `examples/100_2d_extras.dh`. | — |
| Clip-Rechteck | `SCISSOR(x,y,b,h)` / `SCISSOR_END()` / `SCISSOR_DEPTH()` -- Zeichnen auf ein Rechteck beschraenken. Ein **Stapel**: innen wird mit aussen GESCHNITTEN. Die Mechanik lag laengst in `graphics.rs` (`push_clip`/`pop_clip`, vom `gui`-Modul benutzt) und war nur nicht herausgefuehrt; neu sind die drei Builtins plus ein Zaehler, damit ein SCISSOR_END zu viel ein Fehler ist statt dem Umgebenden seinen Clip wegzunehmen. Vorher blieb dafuer nur ein RENDERTARGET. | — |
| Blend-Modes | `BLEND_MODE(modus$)` — `"alpha"`/`"add"`/`"mult"`/`"subtract"` fuer folgende Draws (Glow via additiv). **Nur native** (raylib `BeginBlendMode`); Tree-Walker konsolen-only -> wirft "nur dhrt". | — |
| Prozedurale Texturen | **Nur native** (raylib `GenImage*`): `GENTEX_PERLIN(w,h,skala)`, `GENTEX_GRADIENT(w,h,c1,c2,vertikal)`, `GENTEX_CHECKED(w,h,fx,fy,c1,c2)`, `GENTEX_COLOR(w,h,c)`, **`GENTEX_RADIAL(w,h,inner,outer[,density])`** (radialer Verlauf Mitte→Rand — weiche Glows/Lichter/Vignetten, additiv gezeichnet) -> IMAGE-Handle (mit `DRAWIMAGE`/`DRAWIMAGEROT` nutzbar). Demo `examples/101_blend_gentex.dh`. | — |
| Clipboard / Drag&Drop | **Nur native**: `CLIPBOARD_GET()->STRING` / `CLIPBOARD_SET(text$)` (System-Zwischenablage), `FILES_DROPPED()->INTEGER` (Anzahl gedroppter Dateien dieses Frame, unter macOS auch die vom Finder uebergebenen; seit 2026-09-19 je Bild EINMAL eingesammelt -- vorher verbrauchte der erste Aufruf die Liste) + `FILE_DROPPED(i)->STRING` (Pfad). Tree-Walker konsolen-only -> wirft "nur dhrt". **Die Zwischenablage gehoert jeweils EINEM Prozess** (2026-09-20): wer sie nicht bekommt, erfuhr davon NICHTS -- `glfwSetClipboardString` gibt void zurueck, raylib-rs' Result sagt nur, ob der Text ein Nullbyte enthielt. `CLIPBOARD_SET` liest jetzt ZURUECK und wiederholt (vier Versuche, 150 ms Pause -- gemessen deckt das ~700 ms Blockade ab und gibt nach 711 ms auf), danach ist es ein FEHLER statt Schweigen; sonst stuende beim naechsten Einfuegen der ALTE Inhalt da und der Schaden zeigte sich woanders. **Schlimmer war `CLIPBOARD_GET`: es STUERZTE AB** (0xC0000005) -- GLFW liefert NULL, und raylib-rs macht `CStr::from_ptr` darauf ungeprueft; jetzt ueber `raylib::ffi::GetClipboardText` mit NULL-Pruefung (`clipboard_text_roh`), leer ist die Antwort. Das traf JEDES Programm mit Strg+C/V. **Zwei Zahlen, die ueberraschen:** EIN `SetClipboardText` kostet gegen eine gehaltene Zwischenablage 261 ms (GLFWs drei `Sleep(1)` haengen an Windows' Timer-Granularitaet), und eine 5-ms-Pause beim Wiederholen bringt NICHTS -- die Folgeversuche laufen ins Leere. Tests `tests/pruef/fenster/zwischenablage.dhtest` (4, seriell; der Blocker haelt sie per OpenClipboard ECHT fest). **Der Test war dreimal gruen und wertlos**, bevor er etwas pruefte: mit festem Text (stand vom vorigen Lauf noch drin) und mit `MILLIS()` (= Zeit seit PROGRAMMstart, und der Ablauf dauert jedes Mal gleich lang) -- erst `UUID4$` ist eindeutig. | — |
| Render-Targets | **Nur native:** `RENDERTARGET_NEW(w,h[,behalten])->INTEGER` (Off-Screen-Render-Ziel; `behalten`=TRUE laesst den Inhalt ueber das Bild hinaus stehen -> **echte Rueckkopplung/Schweife**, `RENDERTARGET_CLEAR(rt[,farbe])` raeumt es von Hand), `RENDERTARGET_BEGIN(rt)` / `RENDERTARGET_END()` (folgende Draws ins Ziel — pro Frame transparent gecleart), `RENDERTARGET_DRAW(rt,x,y[,skala[,tint]])` (Ziel als Bild stempeln). dhrt: eigener Command-Buffer pro Target, beim FLIP vor der Hauptszene auf die RenderTexture gerendert (y-flip); Tree-Walker konsolen-only -> wirft "nur dhrt". Demo `examples/102_render_target.dh`. *Grenze:* RtDraw innerhalb eines anderen Targets = No-Op -- ein Target kann sich also auch NICHT selbst zeichnen. Schweife entstehen ueber `behalten`=TRUE plus Verblassen mit `BLEND_MODE("mult")` + Vollbild-`BOX` in dunklem Grau (Rezept + Tests: `tests/pruef/grafik/rendertarget_persistenz.dhtest`). | — |
| Zustand sichern | `GFX_PUSH()` / `GFX_POP()` — Zeichenzustand auf einen Stapel legen und zurueckholen: 2D-Kamera+Ruetteln, aktive Layer, Hintergrundfarbe, Licht (Ambient/Nebel/alle Lichtquellen), Umgebung (`LIGHT_ENV`, IBL-Schalter, `SKYBOX`), Schatten (an/Bereich/Ziel), 3D-Kamera samt View-/Projektions-Ueberschreibung, Schrift und `POSTFX`. **Nicht** enthalten: geladene Ressourcen (bleiben geladen — POP schaltet nur ihre Benutzung zurueck), die Schatten-AUFLOESUNG (haengt am allozierten Tiefenpuffer) und der Blend-Modus (ohnehin nur ein Bild lang gueltig). Analog `AUDIO_PUSH()` / `AUDIO_POP()` fuer alle Bus-Einstellungen (Lautstaerke, Balance, Filter, Hall, Echo, Verzerrer, Kompressor, EQ) — eine laufende `AUDIO_MODULATE`-Bindung wird dabei abgeloest, weil das Zurueckschreiben denselben Kira-Parameter beschreibt (empirisch belegt in `tests/pruef/grafik/gfx_push_pop.dhtest`). `GFX_DEPTH`/`AUDIO_DEPTH` liefern die Stapeltiefe, ein POP ohne PUSH ist ein Fehler. **Der Grund:** dieser Zustand ist global, und eine vergessene Ruecknahme faellt erst Szenen spaeter auf. | — |
| Fenster-Zustand | `WINDOW_FOCUSED()` (Spiel pausieren, wenn der Nutzer wegklickt), `WINDOW_MINIMIZED/MAXIMIZED/HIDDEN()`, `WINDOW_IS_FULLSCREEN()`, `WINDOW_FOCUS()` (nach vorne holen), `WINDOW_OPACITY(0..1)` (ganzes Fenster durchscheinend), **`WINDOW_ICON(bild)`** — ohne das trug jedes exportierte Spiel das raylib-Standardsymbol. `WINDOW_DPI_X/Y()` = Bildschirm-Skalierung (1.0 normal, 2.0 HiDPI/Retina — ohne sie weiss ein Programm nicht, ob seine Pixelgroessen auf dem Zielgeraet winzig herauskommen). `GET_TIME()` = monotone Sekunden seit Programmstart. `OPENURL(adresse$)` oeffnet den Standardbrowser — **bewusst auf http/https begrenzt**, weil raylib die Zeichenkette an die Shell weiterreicht und ein `file:`-Schema sonst ein Weg waere, aus einem DH-Programm Beliebiges zu starten. | — |
| Kompression | `COMPRESS$(text$)` / `DECOMPRESS$(gepackt$)` — DEFLATE, Ergebnis Base64 (DH-Strings sind UTF-8, roher Deflate-Output waere keins). Typisch ~9x kleiner bei Savegame-artigem Text; passt ueberall dorthin, wo heute schon `BASE64_ENCODE`-Ausgaben stehen. **Ungated** (miniz_oxide statt raylibs CompressData) — laeuft also auch in Konsolen-Programmen ohne Fenster. | — |
| Bild HERSTELLEN | `IMAGE_NEW(b, h [, farbe])` (**ohne Farbe vollstaendig durchsichtig** -- ueber eine FARBE ist das gar nicht auszudruecken, weil Deckkraft 0 als DECKEND gilt; `GENTEX_COLOR` kann es deshalb nicht), `IMAGE_CLEAR(bild [, x, y, b, h])` (Radierer -- SCHREIBT die Durchsichtigkeit, mischte es, waere es ein Nichts-Tun), `IMAGE_DRAW_IMAGE(ziel, quelle, x, y [, qx, qy, qb, qh] [, faerbung])` (Ebenen verrechnen, Ausschnitt einsetzen), `GETALPHA(bild, x, y)` (0..255, -1 ausserhalb -- noetig, weil `GETPIXEL` eine FARBE liefert und ein durchsichtiger Punkt dort als deckendes Schwarz ankaeme), `IMAGE_FREE(bild)` (Bild + Grafikspeicher-Textur freigeben -- gemessen 1200 Kopien zu 256x256: **393 MB gegen 91 MB**. Das Handle wird danach NICHT neu vergeben, jede weitere Benutzung meldet sich im Klartext statt still auf ein fremdes Bild zu zeigen; `GETPIXEL`/`GETALPHA` bleiben bei -1. Der Pfad-Cache von `LOADIMAGE` wird mitgeraeumt. **Weiss nichts von** Texturen, die per `MODEL_TEXTURE` an ein Modell gingen -- raylibs `Texture2D` ist ein Struct ohne Zaehlung. **Nicht anlegen ist billiger als anlegen und freigeben**), `IMAGE_SAVE_GIF(bilder, pfad$ [, fps_oder_dauern [, wiederholen [, anzahl]]])` (**bewegtes GIF** aus einem `ARRAY OF IMAGE`; raylib kann GIFs nur LESEN. **Das dritte Argument ist ZWEIERLEI:** eine Zahl sind Bilder je Sekunde fuer alle, ein FELD ist die Dauer JE BILD in Millisekunden. GIF kann das von Haus aus, und eine Bildfolge braucht es -- eine Pose wird gehalten, der Lauf dazwischen nicht. Dass die EINHEIT wechselt, ist Absicht: ein einzelnes Bild hat keine Bildrate, es hat eine Dauer; `[4, 12]` als "250 ms, dann 83 ms" zu lesen waere die schlechtere Zumutung. Zu wenige Zeiten sind ein FEHLER -- die letzte stillschweigend zu wiederholen waere eine Vermutung, und eine falsche Zeit sieht man dem GIF nicht an, man merkt sie nur. Ueber die pure-Rust-Crate `gif` -- ein LZW-Kodierer von Hand ist die Art Code, die auf den ersten Blick stimmt und im Randfall still etwas Falsches liefert. **Farbtafel EXAKT bei bis zu 255 Farben** -- ein Verfahren, das immer zusammenfasst, haette schon ein Vier-Farben-Sprite verfaelscht; darueber wird reduziert. Durchsichtigkeit nur ganz/gar nicht (Schwelle 128), EINE Leinwand fuer alle Bilder (abweichende Groesse = Fehler, nicht beschneiden), Dauer auf >= 2 Hundertstel geklemmt weil Betrachter darunter still ihre eigene nehmen. `anzahl` = wie viele Plaetze des Feldes gelten, sonst sind die leeren Plaetze eines `DIM b[16]` ein Fehler. Reine Kodier-Logik in `gifschreiber.rs` mit 8 Rust-`#[test]`s -- sie kennt raylib nicht und ist damit fuer sich pruefbar), `IMAGE_SAVE(bild, pfad$)` (png/bmp/jpg/tga; unbekannte Endung wird abgelehnt, raylib taete sonst still nichts; ob geschrieben wurde, sagt nur die Datei -- die Bindung wirft das Erfolgs-Flag weg). **Der Anlass:** ein IMAGE war eine Einbahnstrasse -- hineinzeichnen ja, aber nicht herstellen; Ton hatte seit dem SFX-Piloten `AUDIO_SAVE_WAV`, Bild gar nichts. **Nicht dabei:** Bilder ueber die Zwischenablage (raylibs `GetClipboardImage` gibt es nur unter Windows). Doku `docs/module-imgfx.md`, Demo `examples/188_bild_erzeugen.dh`, Tests `tests/pruef/grafik/image_io.dhtest`. | — |
| Bild-Verarbeitung (Ausbau) | `IMAGE_CONVOLVE(bild, kern)` — freie Faltung mit quadratischem, ungerade-seitigem Kern als flachem `ARRAY OF FLOAT` (Schaerfen, Kanten, Praegen; `IMAGE_BLUR` kann nur Gauss). `IMAGE_ALPHA_MASK/CROP/PREMULTIPLY` (weiche Raender, eng zuschneiden, dunkle Saeume beim Skalieren vermeiden). `IMAGE_DITHER(bild, r,g,b,a)` — **nur 5,6,5,0 / 5,5,5,1 / 4,4,4,4**; raylib warnt bei allem anderen bloss und liefert ein Bild mit ungueltigem Format (Textur wird schwarz), deshalb hier hart abgelehnt. `IMAGE_PALETTE(bild, max)` -> `ARRAY OF INTEGER` der haeufigsten Farben. | — |
| Textur-Generatoren (Ausbau) | `GENTEX_CELLULAR(w,h,kachel)` (Voronoi/Zellrauschen — Steinboden, Risse), `GENTEX_NOISE(w,h,anteil)` (Weissrauschen — Sternenfelder, Korn), `GENTEX_GRADIENT_BOX(w,h,dichte,c1,c2)` (rechteckiger Verlauf von innen nach aussen — Vignetten; das eckige Gegenstueck zu `GENTEX_RADIAL`). | — |
| Bitmap-Fonts | `LOADFONT_IMAGE(bild, trennfarbe, erstes_zeichen)` — Pixel-Schrift aus einem PNG, dessen Zeichen durch die Trennfarbe getrennt sind. Bleibt bewusst ungefiltert (nearest), damit Pixel-Schrift pixelig bleibt — anders als `LOADFONT` (TTF), das bilinear glaettet. `TEXT_LINE_SPACING(px)` fuer mehrzeiligen Text. **Nicht umgesetzt:** animierte GIFs (`LoadImageAnim` liefert nur Bild 0 nutzbar, raylib-rs macht `Image` readonly) und `GetClipboardImage` (Windows-only) — Begruendungen stehen im Quelltext. | — |
| Shader-Uniforms (Ausbau) | `SHADER_SET_ARRAY(sh, name$, werte)` fuellt ein `uniform float[]` aus einem `ARRAY OF FLOAT` (Lichtpositionen, Verlaufsstufen — vorher liess sich pro Aufruf nur EIN Wert setzen). `SHADER_SET_TEXTURE(sh, name$, bild)` belegt einen **zweiten Sampler** (Masken, Paletten-LUTs, Ueberblendungen). `SHADER_SET_MATRIX(sh, name$, mat)` nimmt eine `MAT4` aus `m3d`. **Wichtig:** raylibs `SetShaderValueTexture` ruft intern `glUniform1i` und wirkt damit auf das GERADE AKTIVE Programm — ausserhalb von `BeginShaderMode` landet die Zuweisung am falschen Shader und der Sampler bleibt schwarz. dhrt merkt sie deshalb vor und setzt sie beim Zeichnen (`shader_textures` in graphics.rs). | — |
| Linien-/Polygon-Geometrie | Im `physics`-Modul, pure Functions ohne Fenster: `PHYSICS_LINES_HIT` (schneiden sich zwei **Strecken**?) mit `PHYSICS_LINES_X/Y` fuer den Schnittpunkt (**NAN** wenn es keinen gibt — erst HIT fragen), `PHYSICS_POINT_LINE(px,py, ax,ay, bx,by, dicke)`, `PHYSICS_CIRCLE_LINE`, und `PHYSICS_POINT_POLY(px, py, xs, ys)` (Strahl-Verfahren, funktioniert auch bei konkaven Polygonen). | — |
| Eingabe-Flanken | **"genau in DIESEM Frame"** statt "wird gehalten": `MOUSE_HIT(n)`/`MOUSE_RELEASED(n)`, `KEYHIT(c)`/`KEYRELEASED(c)`, `KEYREPEAT(c)` (+ System-Auto-Repeat), `JOYSTICK_HIT/RELEASED(idx,btn)`. **Achtung:** `MOUSEBUTTON` und `KEYPRESSED` melden weiterhin *gehalten* — die Namen sind historisch und behalten ihre Bedeutung. Dazu `JOYSTICK_ANY_BUTTON()` (zuletzt gedrueckter Knopf, -1 = keiner — fuer Belegungsdialoge) und `JOYSTICK_AXIS_COUNT(idx)`. **Belegungsdialoge auch fuer die Tastatur:** `KEY_ANY_HIT()` (Code der zuletzt gedrueckten Taste, -1 = keine) + `KEY_NAME$(code)` (Anzeigename; GLFW kennt nur die druckbaren und die layout-abhaengig, fuer Sondertasten hat dhrt eine eigene Tabelle: `LEER`/`LINKS`/`UMSCHALT`/`F5`/…). `JOYSTICK_MAPPINGS(sdl_db$)` laedt SDL-GameControllerDB-Zeilen nach. **Neue Tastencodes** (vorher gab es dafuer GAR KEINE Konstante, „Sprint mit Umschalt" war nicht abfragbar): `KEY_LSHIFT/RSHIFT`, `KEY_LCTRL/RCTRL`, `KEY_LALT/RALT`, `KEY_LSUPER/RSUPER`, `KEY_CAPSLOCK`, `KEY_INSERT/DELETE/HOME/END/PAGEUP/PAGEDOWN`, Ziffernblock `KEY_KP0..KEY_KP9` + `KEY_KP_ENTER/PLUS/MINUS/MULTIPLY/DIVIDE/PERIOD` (in `vm.rs` DEFAULT_KEYS -- seit 2026-09-21 die einzige Liste). | — |
| Eingabe aufzeichnen/abspielen | `AUTOMATION_RECORD(datei$)` / `AUTOMATION_STOP()` (schreibt die Datei, liefert die Anzahl) / `AUTOMATION_PLAY(datei$)` + `AUTOMATION_RECORDING/PLAYING/FRAME/COUNT` — raylibs Automation-Events (Tasten/Maus/Rad/Gamepad/Touch je Frame). Fuer Demo-/Attract-Modus, nachspielbare Fehlerberichte, automatische Spieltests. Eingespeist wird in `automation_tick()` am **Ende jedes FLIP** (direkt nach dem Einlesen der echten Eingabe -> aufgezeichnete Werte gewinnen; ein Ereignis aus Aufnahme-Frame N wirkt im Durchlauf N+1). Die Liste liegt in einer **Box**, weil `SetAutomationEventList` sich einen rohen Zeiger merkt. Aufnahme und Wiedergabe schliessen sich aus (raylib spielt waehrend einer Aufnahme nichts ab -> klare Fehlermeldung). Aufgezeichnet wird die EINGABE, nicht der Ablauf: Startzustand zuruecksetzen, `RANDOMIZE` festnageln, pro Frame statt pro Sekunde rechnen. **`KEY_ANY_HIT` blendet aus, was die laufende Wiedergabe selbst einspeist** (`auto_injected_keys` in graphics.rs) -- raylib legt eingespeiste Tasten auch in seine "zuletzt gedrueckt"-Warteschlange, ohne den Filter braeche ein Attract-Modus ("Demo endet bei Tastendruck") an seiner eigenen Demo ab; `KEYHIT`/`KEYPRESSED` sehen sie weiterhin, `JOYSTICK_ANY_BUTTON` ist nicht betroffen. **Die Wiedergabe HAELT die Mausposition** (2026-09-20): raylib zeichnet eine Position NUR auf, wenn sie sich geaendert hat (`rcore.c`: "only saved if changed") -- zwischen zwei solchen Ereignissen sagt die Aufnahme "die Maus steht still", und was die Wiedergabe nicht selbst setzt, gehoert dem Rechner: schon ein Fenster, das unter dem Zeiger auftaucht oder verschwindet, schickt unter Windows ein WM_MOUSEMOVE, und GLFW schreibt damit raylibs Mausposition um. Ein aufgezeichneter Klick steht aber in drei Bildern (Position, Taste runter, Taste hoch), und ein gui-Knopf zaehlt ihn erst beim LOSLASSEN auf sich selbst -- **der Klick kam an und blieb wirkungslos**; die Bildzaehlung stimmte dabei die ganze Zeit (`automation_tick` zaehlt FLIPs, nicht Zeit). `automation_tick` spielt deshalb das zuletzt gespielte Positions-Ereignis in jedem Bild erneut ab, in dem die Aufnahme keine neue Position nennt -- dasselbe Ereignis noch einmal, weil `PlayAutomationEvent` fuer diesen Typ nur raylibs `currentPosition` schreibt und KEINEN echten Zeiger bewegt (anders als `MOUSE_SET_POS` -> `SetMousePosition`). **Das war die Ursache dafuer, dass `dhrt test tests/pruef` bei jedem Lauf ANDERE Klick-Faelle fallen liess, waehrend jeder einzeln gruen war** -- nicht die Last: bei acht gleichzeitigen Fenstern ueberdecken sie sich staendig, und jedes Auftauchen ist so ein Ereignis. Gemessen am Notenblatt-Fall "zweite spur und instrument": allein und ohne jede Last 3 von 10 Fehlschlaege, mit bewegtem Zeiger ueber dem Fenster 15 von 20, danach 0 von 20; im Fehl-Lauf standen 129 von 140 Bildern auf fremder Lage, in jedem gruenen null. `--hardware` macht keinen Unterschied (18 von 20 gegen 15 von 20 unter derselben Stoerung). Ueber vier volle Laeufe: 11 und 8 Fehl vorher, 6 und 4 nachher -- die 4 sind vorbestehende, in JEDEM Lauf fallende Faelle (zwei Buch, zwei werkzeug_paket). **Folge fuer ein Programm, das selbst `MOUSE_SET_POS` ruft:** im selben Bild gewinnt es weiter, die Lage bleibt aber nicht stehen -- sobald es aufhoert zu setzen, zieht die Aufnahme sie im naechsten Bild zurueck (gemessen). Tests `tests/pruef/fenster/automation_mausstand.dhtest`: gestoert wird mit einer ECHTEN Fensternachricht (PostMessage WM_MOUSEMOVE, Nachricht "mausweg" in `_hilfen/fenstersender.ps1`), nicht mit `MOUSE_SET_POS` -- das bewegte den Zeiger des Nutzers mit; der zweite Fall ist die Gegenprobe, dass die Nachricht ankommt. **`--- seriell` haette es nicht geheilt** -- die zweite Flake-Ursache derselben Suite (die geteilte System-Zwischenablage) traf einen Fall, der seriell markiert IST. Doku `docs/automation.md`, Demo `examples/153_automation.dh`, Tests `tests/pruef/fenster/automation.dhtest` (schreiben die Aufnahmedatei selbst — raylibs Textformat). | — |
| Maus-Blick + Cursor | `MOUSE_DELTA_X/Y()` (relative Bewegung — bei `MOUSE_LOCK` stehen MOUSEX/MOUSEY still, nur das Delta bewegt sich noch), `MOUSE_SET_POS(x,y)`, `MOUSE_ON_SCREEN()`, `MOUSEWHEEL_X/Y()` (Rad in **beiden** Achsen und als Kommazahl — `MOUSEWHEEL` liefert nur vertikal + ganzzahlig, feine Touchpad-Schritte fielen darin auf 0), `MOUSE_CURSOR(form$)` mit `default`/`ibeam`/`crosshair`/`hand`/`resize_ew`/`resize_ns`/`resize_nwse`/`resize_nesw`/`resize_all`/`not_allowed`. | — |
| Touch + Gesten | `TOUCH_COUNT()`, `TOUCH_X/Y(i)`, `TOUCH_ID(i)` (stabile Finger-Kennung ueber Frames). `GESTURE$()` liefert einen **Namen** statt einer Zahl: `tap`/`doubletap`/`hold`/`drag`/`swipe_left|right|up|down`/`pinch_in`/`pinch_out` (`""` = keine). Dazu `GESTURE_DRAG_X/Y/ANGLE`, `GESTURE_PINCH_X/Y/ANGLE`, `GESTURE_HOLD_TIME()`. Demo `examples/149_input_edges.dh`. | — |
| Game-Loop | `DELTA()` — Sekunden seit letztem `FLIP` (framerate-unabhaengige Bewegung: `x = x + speed * DELTA()`). `FPS()` / `SETFPS(n)` (Ziel-Framerate, 0 = ungedrosselt). `SET_FULLSCREEN(an)`, `SETWINDOWTITLE(s$)`, `SAVESCREENSHOT(pfad$)`. **Natives OS-Fenster** (das SCREEN-Fenster selbst): `WINDOW_RESIZABLE(an)` (vom OS aus groessenveraenderbar), `WINDOW_MIN_SIZE(w,h)`/`WINDOW_MAX_SIZE(w,h)`, `WINDOW_MAXIMIZE/MINIMIZE/RESTORE()`, `WINDOW_RESIZED()->BOOL`; `SCREENWIDTH()`/`SCREENHEIGHT()` liefern die **live**-Groesse (waechst mit dem Fenster). Demo `examples/106_windows.dh`. Nativ in dhrt (raylib). | — |
| Shader / Post-FX | **Nur native Runtime** (raylib/GPU): `SHADER_LOAD(pfad$_oder_glsl$)` -> SHADER-Handle (oder -1), `SHADER_SET(h, uniform$, f)` / `SHADER_SET2` (vec2) / `SHADER_SET3` (vec3), `POSTFX(h)` (Frame durch Fragment-Shader; -1 = aus). Szene -> RenderTexture -> Shader -> Screen. Tree-Walker konsolen-only -> wirft "nur dhrt". Beispiel-Shader `examples/assets/shaders/` (CRT/Bloom/Vignette), Demo `examples/86_postfx_shaders.dh`. | — |

Module mit eigenem Typ registrieren ihn lowercase (`register_type("json_handle", _JSONHandle)`),
DH-Code schreibt ihn in jeder Casing-Form (`DIM j AS JSON_HANDLE`).

## Input-Mapping (Modul `input`)

Statt hardcoded Keycodes ueberall (`KEYPRESSED(1073741904)`), bindet das
input-Modul Tastenkombinationen an benannte Actions:

```basic
IMPORT "input"
INPUT_BIND("move_left",  KEY_LEFT,  KEY_A)
INPUT_BIND("jump",       KEY_SPACE, KEY_W)

' --- Pro Frame ---
INPUT_UPDATE()                          ' Snapshot
IF INPUT_PRESSED("jump") THEN ...       ' Edge: gerade JETZT
IF INPUT_HELD("move_left") THEN ...     ' Held: dauerhaft
PRINT INPUT_AXIS("move_left", "move_right")   ' -1, 0, +1
```

**Edge-Detection** funktioniert ueber den `INPUT_UPDATE()`-Call am
Frame-Start: das Modul vergleicht den aktuellen Snapshot mit dem
vorigen. Ohne UPDATE bleiben PRESSED/RELEASED bei FALSE haengen.

**Multi-Key-Bindings:** Eine Action kann an N Tasten gebunden sein --
trifft sobald irgendeine davon gedrueckt ist.

**Action-Namen** sind case-insensitive (lower-case-Vergleich). Re-BIND
ueberschreibt die alte Liste.

**Beispiel:** [examples/59_input.dh](examples/59_input.dh).

## VEC2 + Operator-Overloading

Im `vec2`-Modul liefert `VEC2_NEW(x, y)` einen immutable 2D-Vektor.
Die arithmetischen Operatoren `+`, `-`, `*` (Skalar), `/`, `=` und `<>`
sind fuer VEC2 ueberladen:

```basic
IMPORT "vec2"
DIM v AS VEC2
DIM w AS VEC2
v = VEC2_NEW(3.0, 4.0)
w = VEC2_NEW(1.0, 2.0)
PRINT v + w           ' Vec2(4.0, 6.0)
PRINT v * 2.0         ' Vec2(6.0, 8.0)
PRINT VEC2_LENGTH(v)  ' 5.0
```

**Operator-Hooks:** Vec2 registriert seine Operatoren ueber die
**Operator-Registry** (siehe Abschnitt unten) -- der Dispatch ist NICHT mehr
hardcoded. Generisches User-Operator-Overloading auf beliebigen Klassen gibt
es ebenfalls (`OPERATOR + (...) END OPERATOR`, siehe „Operator-Overloading auf
User-Klassen"). Wer einen weiteren mathematischen Wert-Typ als Modul einbaut,
ruft `register_operators(Typ, {...})` in seinem Modul -- ohne Eingriff in
interpreter.py / vm.py / vm_native.pyx.

**Werte sind immutable** -- `w = v` aliased nicht; jede Operation erzeugt
ein neues VEC2.

**Beispiel:** [examples/58_vec2.dh](examples/58_vec2.dh).

## Asset-Cache + `LOAD_ASSETS`

`Graphics` haelt zwei Caches: `_image_cache` und `_sound_cache`. Sowohl
`LOADIMAGE` als auch `LOADSOUND` pruefen zuerst den Cache und cachen
das Ergebnis unter zwei Schluesseln: dem rohen Pfad UND dem
normalisierten Absolut-Pfad. So treffen verschiedene Pfad-Schreibweisen
(`"sprites/x.png"` vs. `"./sprites/x.png"` vs. absolut) denselben Eintrag.

`LOAD_ASSETS(manifest.json)` praefuellt den Cache aus einem JSON-Manifest:

```json
{
  "images": { "player": "sprites/player.png", "enemy": "sprites/enemy.png" },
  "sounds": [ "sfx/jump.wav", "music/level1.ogg" ]
}
```

Beide Sektionen sind optional, jede kann **Dict** (Alias → Pfad) oder
**Liste** (nur Pfade) sein. Bei Dict-Form ist `LOADIMAGE("player")`
ein Cache-Hit (Alias) **und** `LOADIMAGE("sprites/player.png")` auch
(Pfad-Hit unter Absolut-Pfad). Pfade im Manifest sind relativ zum
Manifest-Verzeichnis.

`LOAD_ASSETS` liefert die Anzahl geladener Assets. Idiomatisch in der
Init-Phase nach `SCREEN(...)` aufrufen, damit Bilder direkt
`convert_alpha`-optimiert werden. Beispiel: [examples/75_preloader.dh](examples/75_preloader.dh).

## Z-Layer-Rendering

Layer sind named Compose-Surfaces mit explizitem z-Wert. Alle
draw-Methoden zeichnen auf `Graphics._buffer`; `LAYER("name")` lenkt
`_buffer` auf die Layer-Surface um. `FLIP` composiert alle Layer in
z-Order auf den `_main_buffer`, blittet zum Screen, und cleart die
Layer (transparent) fuer den naechsten Frame.

```basic
LAYER_DEFINE("bg", 0)
LAYER_DEFINE("sprites", 10)
LAYER_DEFINE("ui", 100)

LAYER("bg");      CLS(SKY); DRAWIMAGE(parallax, 0, 0)
LAYER("sprites"); DRAWIMAGE(player, x, y)
LAYER("ui");      TEXT(10, 10, "Score: 100")
FLIP()   ' composiert in z-Order, cleart fuer naechsten Frame
```

**Builtins:**
- `LAYER_DEFINE(name, z)` — registrieren mit z; redefine aktualisiert z
- `LAYER(name)` — switchen (auto-Define mit auto-z wenn neu)
- `LAYER_END()` — zurueck zum Main-Buffer (optional, FLIP macht's auch)
- `LAYER_CLEAR(name)` — manuell leeren (selten gebraucht)

**Implementation** ([rust/drachenhauch_runtime/src/graphics.rs](rust/drachenhauch_runtime/src/graphics.rs)):
kein Surface-Compositing (das war das alte, entfernte Python-`graphics.py`
via pygame) — dhrt ist ein **Command-Recording-Modell**. Jede Layer ist ein
`Layer { z, cmds: Vec<Cmd> }`; Draw-Aufrufe haengen sofort einen `Cmd` an
die *aktive* Layer (`self.active`, per `LAYER(name)` umgeschaltet) an, statt
etwas zu rendern. `FLIP()` sortiert alle Layer-Indizes nach `z` aufsteigend
(niedrigstes z = hinten, hoechstes z = vorne) und spielt deren `cmds` in
dieser Reihenfolge in EINEM `begin_drawing`-Block ab (`render_scene`),
danach werden alle `cmds`-Vecs geleert (Immediate-Mode: ein Frame lang
gueltig) und `self.active`/`self.active_rt` auf den Main-Buffer
zurueckgesetzt.

**Backwards-Compat:** Code ohne `LAYER_*`-Calls hat `_layer_order = []`,
der Compose-Pfad in FLIP ist ein No-Op und `_buffer` zeigt direkt auf
`_main_buffer`. Existierende Programme laufen unveraendert.

**Beispiel:** [examples/76_layers_atlas.dh](examples/76_layers_atlas.dh).

## Sprite-Atlas + Batch-Draw

Sprite-Atlas: EIN grosses Image + Dict von `name -> (x, y, w, h)`-Rects.
Mehrere Sub-Sprites teilen sich eine Textur -- Game-Engine-Pattern fuer
Tilemaps, Bullet-Hell, Tile-Drawing. Nativ in dhrt; Tree-Walker
konsolen-only -> wirft "nur dhrt".

> **`BATCH_DRAW`/`BATCH_FLUSH` sind heute reine API-Kompatibilitaet, KEIN
> echtes Batching.** Der Name + die Kommentare unten stammen aus der alten
> Python-Engine (pygame-Surface-Blits, die sich tatsaechlich zu einem
> gebatchten Blit sammeln liessen). dhrts Immediate-Mode ist ein
> Command-Recording-Modell: jeder Draw-Aufruf haengt sofort einen `Cmd` an
> die aktive Layer, `FLIP()` sortiert die Layer nach z und spielt sie ab.
> In diesem Modell IST `BATCH_DRAW` identisch zu `ATLAS_DRAW` (derselbe
> Match-Arm in `vm.rs`), und `BATCH_FLUSH()` ist ein No-Op -- es gibt
> keinen separaten Batch-Queue-Zustand, der etwas zu flushen haette. Die
> "Auto-Flush"/"Zoom-Caveat"-Absaetze unten beschreiben daher ein
> Verhalten, das in dhrt nicht (mehr) existiert; sie sind als historische
> Notiz stehen gelassen, nicht als aktuelle Verhaltensdokumentation.

```basic
DIM atlas AS SPRITE_ATLAS
atlas = ATLAS_LOAD("assets/tiles_atlas.json")

' Einzel-Draw (Camera-aware):
ATLAS_DRAW(atlas, "tile_grass", 0, 0)

' Batch-Pattern (schneller bei vielen Sprites):
FOR i = 0 TO 99
    BATCH_DRAW(atlas, "tile_grass", i * 16, 0)
NEXT
BATCH_FLUSH()   ' EIN gebatchter Draw-Call fuer 100 Sprites
```

**Manifest-Format:**
```json
{
  "image": "tiles.png",
  "sprites": {
    "tile_grass": [0,  0, 16, 16],
    "player":     [16, 0, 24, 32]
  }
}
```
Rects sind `[x, y, w, h]`. Bild-Pfad relativ zum Manifest.

**Builtins:**
- `ATLAS_LOAD(json)` -> `SPRITE_ATLAS`
- `ATLAS_DRAW(atlas, name, x, y)` — einzeln, Camera-aware
- `BATCH_DRAW(atlas, name, x, y)` — an Batch-Queue anhaengen
- `BATCH_FLUSH()` — Queue jetzt rendern (gebatchter Draw-Call)

**Auto-Flush** an den richtigen Punkten:
- vor FLIP (sonst geht die Queue verloren)
- vor LAYER-Switch (damit Batch zum richtigen Target geht)
- vor ATLAS_DRAW (Direct-Call) -- bewahrt Reihenfolge

**Zoom-Caveat:** Bei `CAMERA_SET`-Zoom ≠ 1 faellt jeder `BATCH_DRAW`
auf einen Einzel-Draw zurueck (kein Batch-Vorteil, weil der Batch nicht
skaliert zeichnen kann). Translation ist OK.

**Externer Typ:** `SPRITE_ATLAS` ist in TYPE_DEFAULTS / _coerce in
allen drei Pfaden (Tree-Walker, vm.py, vm_native.pyx) registriert.
`DIM x AS SPRITE_ATLAS` funktioniert direkt ohne IMPORT.

## ECS Bulk-System-Ops

Klassische ECS-Performance-Falle: pro-Entity-Loop in BASIC mit 6
Builtin-Calls/Entity. Beispiel-Bench: 500 Entities × 100 Frames mit
`ECS_GET_FLOAT`/`ECS_ADD_FLOAT` → 215 ms auf der Native-VM. Mit
`ECS_INTEGRATE_FLOAT(world, "px", "vx")` → **5 ms (43× schneller)**.

Die Bulk-Ops verarbeiten eine ganze Component-Schicht in einer cdef-
Loop, ohne Python-Dispatch-Overhead pro Entity:

| Builtin | Wirkung |
|---|---|
| `ECS_INTEGRATE_FLOAT(w, target, delta)` | `target += delta` fuer alle Entities mit beiden Components |
| `ECS_INTEGRATE_INT(w, target, delta)` | INT-Variante |
| `ECS_SCALE_FLOAT(w, target, factor)` | `target *= factor` (z.B. Friction) |
| `ECS_FILL_FLOAT(w, target, value)` | alle Werte = value (Reset) |
| `ECS_FILL_INT(w, target, value)` | INT-Variante |
| `ECS_CLAMP_FLOAT(w, target, lo, hi)` | Bounds-Clamp |
| `ECS_REMOVE_DEAD(w, name, threshold)` | Entities mit `value <= threshold` zerstoeren |
| `ECS_COUNT_WITH(w, name)` | O(1) Halter-Zaehlung |

**Implementation:** [rust/drachenhauch_runtime/src/ecs.rs](rust/drachenhauch_runtime/src/ecs.rs).
World und Components liegen als Sparse-Sets vor; die Bulk-Ops laufen dort als
eine Schleife ueber die ganze Component-Schicht statt als ein Builtin-Aufruf je
Entity -- daher der Unterschied. Die frueheren Python-/Cython-Fassungen
(`modules/ecs_py.py`, `ecs_native.pyx`) sind mit Stufe B entfernt.

**Beispiele:** [examples/bench_ecs_movement_v2.dh](examples/bench_ecs_movement_v2.dh)
(Integrate-only), [examples/bench_ecs_systems.dh](examples/bench_ecs_systems.dh)
(volles Bullet-Hell-Pattern mit 8 Systemen pro Frame).

**Game-Pattern-Lesson:** Wer ein Spiel-Hot-Path-System hat, das ueber
viele Entities laeuft, sollte es als Bulk-Op-Builtin schreiben statt
als pro-Entity-BASIC-Loop. Boilerplate fuer einen neuen Bulk-Builtin:
die Logik in `rust/drachenhauch_runtime/src/ecs.rs` + Dispatch-Arm in `vm.rs`
(`try_ecs`) + Eintrag in `daten/builtin_index.json` + Fall in einer Pruefsammlung.

## db: gesperrte Datei (2026-11-22)

Beim Schreiben von Kapitel 4 des Buchs "Fenster, Formulare, Daten": eine
zweite Verbindung auf dieselbe SQLite-Datei wartete hinter einer offenen
Transaktion 5 s (die Vorgabe von rusqlite) und meldete dann nur
`DB_EXEC: database is locked`. `db::sqlite_fehler` haengt jetzt die
Ursache an (ein zweites Programm oder eine Transaktion ohne DB_COMMIT,
nach 5 Sekunden aufgegeben) -- fuer DB_EXEC, DB_QUERY und
BEGIN/COMMIT/ROLLBACK. Fall in `tests/pruef/module/modules_db.dhtest`.

Ebenda: ein Wert mit Apostroph, der ins SQL geklebt wurde ("Sgt.
Pepper's Lonely Hearts Club Band"), gab `near "s": syntax error` -- die
Meldung sagt jetzt, dass Werte mit `?` uebergeben werden. Ausloeser ist
ein Syntaxfehler in einem SQL mit ungerader Zahl von `'`; ein anderer
Syntaxfehler bleibt ohne Hinweis (Gegenfall im selben Prueffall).

- **Welcher Verweis (2026-11-22).** Buch "Fenster, Formulare, Daten",
  Kapitel 13: wer im Studio einen Freund loeschte, der noch etwas
  ausgeliehen hatte, las in der Statuszeile nur "FOREIGN KEY constraint
  failed". `db::fk_hinweis` sieht bei einem DELETE nach, welche Spalten
  anderer Tabellen ohne Loeschregel auf die Tabelle zeigen (PRAGMA
  foreign_key_list), bei INSERT/UPDATE die eigenen Verweise, und haengt es
  an die Meldung -- das Studio zeigt sie so in der Statuszeile.

- **HTTP-Fehler sagen, was los ist (2026-11-22).** Buch "Fenster,
  Formulare, Daten", Kapitel 16: ohne Netz nannte die Meldung die URL
  zweimal (ureq nennt sie schon, `map_err` haengte sie noch einmal an) und
  sonst nur englische Systemworte. Jetzt einmal, und bei fehlender
  Verbindung bzw. abgelaufener Zeitgrenze ein Hinweis.

2026-11-22, Buch "Fenster, Formulare, Daten", Kapitel 18: ein Balkendiagramm
der Ausleihen je Monat (Werte 0 und 1) schrieb an die Wertachse
"0 0 0 1 1 1" -- die automatische Schrittweite war 0,2, die Beschriftung
ohne Nachkommastellen. `auto_schritt` waehlt jetzt nie feiner, als
`nachkomma` schreiben kann (ohne also mindestens 1); Rust-Test
`auto_schritt_nie_feiner_als_die_beschriftung`.

2026-11-22, Buch "Fenster, Formulare, Daten", Kapitel 19: eine alte Liste
aus Excel (cp1252) ohne Kodierung gelesen meldete "Zeile 2 ist kein UTF-8
(Byte 0xE4 an Stelle 53)" -- das "ae" stand aber an Stelle 30 der Zeile; 53
war der Abstand vom Dateianfang, neben "Zeile 2" irrefuehrend. Jetzt
"Byte 0xE4, Zeichen 30 der Zeile" (in Zeichen gezaehlt, davor ist alles
gueltiges UTF-8). Rust-Test und Fall in kodierung.dhtest, englische Vorlage.

2026-11-22, DIR_USER_DATA$(app$): der Ordner fuer die Daten des Benutzers
(Windows %APPDATA%, macOS Application Support, sonst XDG_DATA_HOME bzw.
~/.local/share), angelegt beim ersten Aufruf. Vorher musste jedes Programm
GETENV$ je System selbst zusammensetzen -- und ein installiertes Programm
schrieb seine Datenbank neben die Exe, wo es unter "Programme" nicht darf
(Buch "Fenster, Formulare, Daten", Kapitel 23).

## Fotos nach EXIF-Ausrichtung (2026-12-10)
Offener Punkt aus 2026.61: `LOADIMAGE` drehte ein Foto nicht nach seiner
EXIF-Ausrichtung -- Handys speichern hochkant aufgenommene Bilder quer und
schreiben nur die Drehung dazu; Bildzwilling drehte darum selbst
(`bildLadenAufrecht` in seiner `kern.dh`). Jetzt dreht `bild_dekodieren`
(graphics.rs, der eine Weg fuer LOADIMAGE, IMAGE_FROM_BUFFER und
`--symbol`) nach `exif::ausrichtung`, mit raylibs Drehen/Spiegeln
(`exif::schritte`: 2 spiegeln, 3 zweimal rechts, 4 senkrecht spiegeln,
5 rechts + spiegeln, 6 rechts, 7 rechts + senkrecht spiegeln, 8 links).
Vorgabe an, wie in jedem Browser; `IMAGE_SET_AUTO_ORIENT(FALSE)` laedt die
Punkte wie gespeichert. Der Cache von LOADIMAGE haengt an der Einstellung
(ohne Drehung geladen ist ein anderes Bild). Pruefung: Rust-Test
`schritte_ergeben_die_ausrichtung_nach_exif` (alle acht gegen die
Festlegung in EXIF 2.32) und der Fall "fotos stehen nach ihrer
exif-ausrichtung aufrecht" in `grafik/image_io` (ein echtes WebP mit jeder
Ausrichtung). Gegenproben: ohne Drehung faellt Zeile 2, mit dem alten
Cache-Schluessel die letzte.

**Fund: HEIC nicht nach EXIF.** Bei HEIF gilt die Drehung im Container
(`irot`/`imir`), EXIF ist nach der Norm nur Auskunft; iPhones schreiben
beides. Ob WIC `irot` anwendet, sagt Microsofts Doku nicht -- gemessen
mit einem selbst geschriebenen HEIC: WIC schreibt `irot`, wenn man beim
Kodieren `/heifProps/Orientation` setzt (ein FlipRotator oder
`HeifCompressionMethod` = None kodiert dagegen neu, ohne `irot`), und
liefert beim Lesen das Bild schon gedreht, mit Orientation 1. Nach EXIF
gedreht stand ein iPhone-Foto also doppelt gedreht da. `bild_dekodieren`
nimmt HEIC/AVIF aus (`bildlesen::Art::Heic`). Pruefung: "ein heic dreht
nur der container, nicht exif" in `grafik/image_io` (das HEIC von WIC mit
`irot` 270 Grad plus ein `free`-Kasten mit EXIF 6); ohne die Ausnahme
kommt `64x32 BR GR`. Ohne HEIF-Erweiterungen (CI) gibt der Fall dasselbe
aus und beweist nichts. Bildzwilling dreht HEIC ebenfalls nach EXIF
(`bildLadenAufrecht`) und damit doppelt.

**HEIC unter macOS und Linux.** `heic.rs` (ohne Grafik, damit die CI den
Rust-Test auf allen drei Systemen faehrt): Windows wie bisher WIC, macOS
ImageIO ueber `CGImageSourceCreateThumbnailAtIndex` mit `WithTransform`
und `FromImageAlways` in voller Groesse (nur dort wendet ImageIO die
Ausrichtung an), Linux libheif per `dlopen` (nichts gelinkt, `heif_init`
laedt seit 1.14 die Decoder-Plugins; ohne `libheif-plugin-libde265` kennt
es HEVC nicht, die Meldung sagt das). Testbild
`rust/drachenhauch_runtime/testdaten/irot.heic` (dasselbe wie im Fall in
`grafik/image_io`). Die CI holt unter Linux libheif und setzt
`DH_TEST_HEIC`, dann ist der Test Pflicht; macOS hat ImageIO immer.

## POLYGON: Kommazahlen und Punkte (2026-12-10)
Gefunden beim Suchen nach einem naechsten Punkt: `POLYGON` nahm nur ein
`ARRAY OF INTEGER` ("Punkte muessen INTEGER sein"), waehrend jeder andere
Zeichenbefehl Kommazahlen nimmt (`argument::koord`). Das Nachtmuseum
schrieb darum um jede Koordinate `INT()` -- eine Ausweich-Spur. Dazu
meldete sich `POLYGON_OUTLINE` als `POLYGON`. `vm_grafik::polygon_punkte`
liest jetzt Zahlen, Paare `(x, y)` und VEC2, prueft Paarigkeit und drei
Punkte mit dem richtigen Befehlsnamen. Pruefung `grafik/polygon_punkte`;
Gegenproben (Kommazahlen abgelehnt, alter Name) fallen je an ihrem Fall.
