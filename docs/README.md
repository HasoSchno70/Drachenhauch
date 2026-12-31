# Drachenhauch Handbuch

Vollständige Referenz für die Sprache Drachenhauch, alle eingebauten Befehle und alle Built-in-Module.

Drachenhauch ist ein BASIC-Dialekt mit Pascal-strikter Typisierung und OOP, für Spiele und für Anwendungen mit Oberfläche. Programme laufen über **`dhrt`** — die native Rust/raylib-Runtime, die Quelltext selbst lext, parst, kompiliert und ausführt. Die IDE und die Werkzeuge sind selbst Drachenhauch-Programme; Python gibt es nur noch in den zwei Bauskripten.

**English:** [en/README.md](en/README.md) ist die Übersetzung dieses Handbuchs; die IDE zeigt sie bei englischer Oberfläche. Deutsch bleiben nur die Entwürfe, Audits und Release-Notizen. Code wird nicht übersetzt, Kommentare darin schon -- `dhrt pruef uebersetzung` prüft, dass jede englische Datei ihrer deutschen folgt (Überschriften, Tabellenzeilen, Code, Verweise). Wer hier ein Dokument ändert, zieht die Übersetzung mit.

## Inhalt

### Die Sprache

- **[Schnellstart](schnellstart.md)** — in fünf Minuten zum eigenen Programm: Spielwiese, Installation, erstes Spiel, erstes Fenster
- **[Umstieg](umstieg.md)** — aus QBasic, VB, Blitz oder Python: was hier anders heißt
- **[KI-Assistenten](ki.md)** — die Sprache auf einer Seite für Copilot, Claude & Co., dazu `dhrt ki`
- **[Sprachreferenz](sprache.md)** — Variablen, Typen, Operatoren, Kontrollfluss (IF, SELECT CASE, WHILE, FOR), Funktionen, Klassen, Try/Catch, Imports
- **[Fremde Bibliotheken](ffi.md)** — `DECLARE … LIB`: Funktionen aus DLLs, `.so` und `.dylib` aufrufen (Windows-API, C-Bibliothek, Gerätetreiber)
- **[Variablen-Scope](scope.md)** — wo eine Variable gilt: global, in Funktionen, in Methoden — und warum es kein Block-Scoping gibt
- **[Stabilität](stabilitaet.md)** — was von Fassung zu Fassung fest bleibt (Sprache, Befehlsnamen, Argumente, Dateien) und was sich ändern darf
- **[Änderungsprotokoll](aenderungen.md)** — was sich in jeder Fassung für bestehende Programme ändert, aus den Notizen gesammelt
- **[Galerie](galerie.md)** — Spiele, Demos und Anwendungen, die mit Drachenhauch gebaut sind, und wie man ein eigenes zeigt

### Eingebaute Befehle

- **[Standard-Built-ins](builtins-core.md)** — Math, Strings, Bitwise, Maps, File-I/O, Konvertierung, Zeit/Random
- **[Befehlsnamen](builtins-namen.md)** — wie Befehle heißen, und die neuen Namen für die alten (`IMAGE_LOAD` statt `LOADIMAGE`, `KEY_DOWN` statt `KEYPRESSED` …)
- **[Grafik-Built-ins](builtins-grafik.md)** — SCREEN, CLS, BOX, CIRCLE, LOADIMAGE, Sound, Tilemap, Eingabe, **`LOAD_ASSETS`** (Bulk-Preloader), **Sprite-Atlas + Batch-Draw**, **Z-Layer-Rendering**
- **[Performance](intern/PERFORMANCE.md)** — historische Bench-Zahlen + Liste umgesetzter Optimierungen (die verglichenen Python-Pfade sind seit Stufe B entfernt; Produktion = `dhrt`)

### Module

Jedes Modul wird mit `IMPORT "<name>"` aktiviert und stellt eigene Befehle bereit.

> **Alle Module laufen auch in der nativen Runtime (dhrt)** — die meisten sind dort immer dabei; `db`/`net`/`http` (= `html`) sind im Standard-Dev-Build (`python rust/build_runtime.py`) schon dabei, Hardware (`serial`/`usb`/`wifi`/`bt`) kommt zusätzlich mit `--hardware` dazu. Jede Modul-Doku hat unten einen Abschnitt **„In der nativen Runtime (dhrt)"** mit Feature-Flag und Eigenheiten; Überblick in [rust-runtime.md](rust-runtime.md).

| Modul | Was es kann | Doku |
|---|---|---|
| `json` | JSON parsen, Werte über Pfad-Notation lesen | [module-json.md](module-json.md) |
| `db` | SQLite-Datenbank: CREATE/INSERT/SELECT, Transaktionen | [module-db.md](module-db.md) |
| `tween` | Werteinterpolation über Zeit (Animationen, Easings) | [module-tween.md](module-tween.md) |
| `zeit` | Datum und Uhrzeit als Zahl: `ZEIT_PARSE`/`ZEIT_PLUS`/`ZEIT_DIFF`, Anzeige über `ZEIT_FORMAT$` | [module-zeit.md](module-zeit.md) |
| `video` | Videos abspielen: MP4 mit H.264 in ein `IMAGE` (`VIDEO_LOAD`/`VIDEO_PLAY`/`VIDEO_DRAW`), ohne Ton | [module-video.md](module-video.md) |
| `timer` | Geplante Aktionen: `TIMER_AFTER`/`TIMER_EVERY` mit FUNCREF-Callbacks (`TIMER_UPDATE` pro Frame) + `COOLDOWN`-Ratenbegrenzer | [module-timer.md](module-timer.md) |
| `imgfx` | Bild-Effekte: Scale, Rotate, Flip, Tint, Copy | [module-imgfx.md](module-imgfx.md) |
| `particles` | Partikel-System mit Velocity, Gravity, Lifetime | [module-particles.md](module-particles.md) |
| `physics` | AABB-/Circle-Collision, Distance, Reflect, Ray-Cast | [module-physics.md](module-physics.md) |
| `camera` | World-Translation und Zoom für alle Drawing-Befehle | [module-camera.md](module-camera.md) |
| `sprite` | Animierte Sprites aus Sheets, AABB-Kollision, Flip/Scale/Tint | [module-sprite.md](module-sprite.md) |
| `ui` | Immediate-Mode-UI: Label, Button, Checkbox, Slider | [module-ui.md](module-ui.md) |
| `scene` | Stack-basierter Scene-/State-Manager mit Pro-Scene-Daten | [module-scene.md](module-scene.md) |
| `save` | Persistente Save-Slots (JSON-Backend, typsicher, versioniert) | [module-save.md](module-save.md) |
| `astar` | A*-Pathfinding auf Tile-Grids, mit Diagonal + Heuristiken | [module-astar.md](module-astar.md) |
| `ecs` | Entity-Component-System mit Sparse-Set-Storage + **Bulk-System-Ops** (`ECS_INTEGRATE_FLOAT`, `ECS_SCALE_FLOAT`, …) | [module-ecs.md](module-ecs.md) |
| `vec2` | Immutable 2D-Vektor mit Operator-Overloading (`+ - * / = <>`), Lerp, Reflect, Polar | [module-vec2.md](module-vec2.md) |
| `input` | Action-basiertes Input-Mapping, Multi-Key-Bindings, Edge-Detection (PRESSED/RELEASED), virtuelle Achse | [module-input.md](module-input.md) |
| `regex` | Python-kompatible Pattern-Matching mit Pattern-Cache: `REGEX_MATCH/TEST/FIND/REPLACE/SPLIT` | [module-regex.md](module-regex.md) |
| `audio` | Erweiterte Audio-API: Channels, Pause/Resume/Fade, Pan, Music-Position, Tone-Generation (Sine/Square/Saw/Triangle/Noise) | [module-audio.md](module-audio.md) |
| Mikrofon | Pegel, Tonhoehe, Spektrum, Wellenform und Aufnahme vom Eingang (`MIC_*`, Modul `audio`) | [module-mikrofon.md](module-mikrofon.md) |
| `webcam` | Bilder einer Kamera in ein IMAGE: V4L2, Media Foundation, AVFoundation | [module-webcam.md](module-webcam.md) |
| `curves` | Animation-Kurven: Bezier, Catmull-Rom, Hermite, Smoothstep — pure Functions, kein State | [module-curves.md](module-curves.md) |
| `net` | TCP + UDP via stdlib-Sockets, non-blocking by default, UTF-8-Encoding | [module-net.md](module-net.md) |
| `html` | HTTP-GET/POST/DOWNLOAD und HTML-Parsing — pure stdlib, kein pip noetig | [module-html.md](module-html.md) |
| `cloud` | Cloud-Save + Leaderboard gegen den selbst hostbaren Referenz-Server (`cloudserver/`) | [module-cloud.md](module-cloud.md) |
| `bt` | Bluetooth Low Energy (BLE) — Scan, Connect, Read/Write Characteristics (Python: `bleak`, nativ: `btleplug`) | [module-bt.md](module-bt.md) |
| `serial` | RS-232 / USB-COM — Open, Read/Write, Available, Flush, Timeout (Python: `pyserial`, nativ: `serialport`) | [module-serial.md](module-serial.md) |
| `usb` | USB-HID via `hidapi` — Custom-Controller, Maker-Boards, Programmer | [module-usb.md](module-usb.md) |
| `wifi` | WiFi-Management (Windows-only via `netsh wlan`): Scan, Connect, Disconnect, Profile | [module-wifi.md](module-wifi.md) |
| `tiled` | [Tiled](https://www.mapeditor.org/)-Map-Loader (JSON). Tile-Layer, Object-Layer, Tile- + Object-Properties | [module-tiled.md](module-tiled.md) |
| `tile_collide` | Box-vs-Tilemap-Kollision: TILE_SWEEP_X/Y mit separat-Achsen-Pattern. Klassischer Platformer | [module-tile-collide.md](module-tile-collide.md) |
| `controller` | Character-Controller mit Coyote-Time, Jump-Buffer, Variable-Jump-Height. Klassische "feel-good"-Platformer-Mechanik | [module-controller.md](module-controller.md) |
| `gui` | Retained-Mode-Oberflächen: Fenster und Widgets als persistente Objekte, 34 Widget-Arten inkl. Tabelle | [module-gui.md](module-gui.md) |
| `chart` | Diagramme: Kuchen/Donut, Balken, Linie/Fläche, Tacho, Leiste, LED — mit Maus und Tooltip | [module-chart.md](module-chart.md) |
| `g3d` | 3D-Grafik: Formen, geladene und prozedurale Modelle, Skelett-Animation, Licht und Schatten, Anklicken im Raum | [module-g3d.md](module-g3d.md) |
| `m3d` | 3D-Mathematik: VEC3/VEC4/QUAT/MAT4 für hierarchische Transforms, eigene Kameras, Instancing | [module-m3d.md](module-m3d.md) |
| `animfsm` | Animations-State-Machine im Mecanim-Stil, datengetrieben aus `.dhanim` | [module-animfsm.md](module-animfsm.md) |
| `physics2d` | Vollwertiger 2D-Starrkörper-Solver (Rapier2D): Stapeln, Werfen, Rollen | [module-physics2d.md](module-physics2d.md) |
| `physics3d` | Vollwertiger 3D-Starrkörper-Solver (Rapier3D) | [module-physics3d.md](module-physics3d.md) |
| `audio` (Modulatoren) | LFO und Tweener auf dem Audio-Thread: Tremolo, Wobble, Filter-Sweeps ohne Nachrechnen pro Frame | [module-audio-modulatoren.md](module-audio-modulatoren.md) |
| `midi` | Noten von einem angeschlossenen Instrument lesen und welche hinausschicken (`--hardware`), MIDI-Uhr, `.mid`-Dateien (in jedem Bau) | [module-midi.md](module-midi.md) |
| `mqtt` | MQTT-3.1.1-Client — das Pub/Sub-Protokoll der IoT-/Maker-Welt | [module-mqtt.md](module-mqtt.md) |
| `websocket` | WebSocket-Client (`ws://`, `wss://`) und -Server: stehende Verbindung zu Browser, ESP32 oder Spielserver | [module-websocket.md](module-websocket.md) |
| `osc` | Open Sound Control über UDP: TouchOSC, Pure Data, SuperCollider, VJ-Programme | [module-osc.md](module-osc.md) |
| `mdns` | Geräte beim Namen finden (`esp32.local`), Dienste suchen und ankündigen | [module-mdns.md](module-mdns.md) |
| `modbus` | Modbus TCP und RTU: Stromzähler, Wechselrichter, Heizungsregler, SPS | [module-modbus.md](module-modbus.md) |
| `hotplug` | Melden, wenn ein serielles, MIDI- oder HID-Gerät angesteckt oder abgezogen wird | [module-hotplug.md](module-hotplug.md) |
| `httpd` | Ein kleiner Webserver im Takt der Hauptschleife — Bedienoberfläche im Heimnetz | [module-httpd.md](module-httpd.md) |
| `ini` | Einstellungsdateien, die ein Mensch bearbeiten kann — eine INI-Datei ist eine MAP | [module-ini.md](module-ini.md) |
| `xml` | XML lesen — Daten aus fremden Systemen, mit Pfad-Navigation | [module-xml.md](module-xml.md) |
| `pdf` | Druckfertige Seiten: Rechnung, Lieferschein, Bericht, Etikett | [module-pdf.md](module-pdf.md) |
| `xlsx` | Auswertungen als Excel-Mappe: Blätter, Kopfzeile, Zahlen- und Datumsformate | [module-xlsx.md](module-xlsx.md) |
| `smtp` | E-Mail verschicken: Text und HTML, Anhänge, STARTTLS/TLS | [module-smtp.md](module-smtp.md) |
| `geld` | Ein Betrag als eigener Wert: exakt, unvermischbar mit Zahlen, ohne Cent-Schwund | [module-geld.md](module-geld.md) |
| `firmata` | Arduino-/ESP32-Pins direkt steuern, ohne eigenen Sketch | [module-firmata.md](module-firmata.md) |
| `gpio`, `i2c`, `spi` | Pins des Raspberry Pi direkt: GPIO samt Flanken, I2C, SPI | [module-pins.md](module-pins.md) |

### Entwürfe und Untersuchungen

Papiere, die etwas **abwägen**, statt etwas zu beschreiben — gemessen,
entworfen, empfohlen; entschieden ist nichts davon.

- **[Allzweck-Audit 2](intern/allzweck-audit-2.md)** — was einer Sprache fehlt, mit
  der man Software bauen soll; acht Punkte, abgearbeitet
- **[Entwurf: Geld](intern/entwurf-geldtyp.md)** — Fließkomma, Cent, ein eigener
  Typ? Mit dem Befund, dass `INT(19.99 * 100)` **1998** ergibt
- **[Untersuchung: Datenbank-Treiber](intern/entwurf-datenbanktreiber.md)** — was
  PostgreSQL und MySQL wirklich kosten würden (Kisten, Bauzeit, Größe, TLS)

### Werkzeug

- **[Pakete](pakete.md)** — `dhrt paket hole github:nutzer/repo@stand`: Bibliotheken holen, festhalten und teilen; `dhrt paket suche` im Verzeichnis der Pakete
- **[Eigene Module in Rust](eigene-module.md)** — Befehle und Handle-Typen als Bibliothek, die `IMPORT` lädt, ohne dhrt neu zu bauen
- **[Karten erzeugen: das Modul mapgen](modul-mapgen.md)** — Inseln, Höhlen, Provinzen, Flüsse und Orte aus einem Keim, als Ebenen in der Folge von grid (ein eigenes Modul)
- **[Kachelsynthese: das Modul wfc](modul-wfc.md)** — Karten aus Kacheln, die zu ihren Nachbarn passen: Straßen, Flüsse, Räume, nach Kanten oder aus einem Beispiel (ein eigenes Modul)
- **[Dialoge und Erzählung: das Modul story](modul-story.md)** — Gespräche aus einer Textdatei: Knoten, Antworten mit Bedingungen, Variablen, eigene Befehle, Spielstand (ein eigenes Modul)
- **[Verhaltensbäume: das Modul behavior](modul-behavior.md)** — Wachen, Händler, Tiere: Regeln nach Vorrang aus einer Textdatei, Tick für Tick, die Aktionen führt das Programm aus (ein eigenes Modul)
- **[Navigation in freien Welten: das Modul nav](modul-nav.md)** — Navigationsnetz aus Wänden, Tischen und Türen, der kürzeste Weg um Ecken, Sichtlinien, Figuren, die einander ausweichen (ein eigenes Modul)
- **[Licht und Schatten in 2D: das Modul glow](modul-glow.md)** — Lampen, Taschenlampen und Wände, die weiche Schatten werfen, eine Lichtkarte für die Szene, die Helligkeit an jedem Punkt für Schleichspiele (ein eigenes Modul)
- **[Gegenstände: das Modul items](modul-items.md)** — Inventar mit Plätzen und Gewicht, Ausrüstung, Beutetafeln und Rezepte aus einer Textdatei, Stand als Text (ein eigenes Modul)
- **[Jump-and-Run-Spiele: das Modul hop](modul-hop.md)** — Schrägen, Durchspringen, fahrende Plattformen, Leitern, Wasser, Gegner, Türen und eine Figur mit verzeihendem Sprung, Level aus einer Textdatei oder Tiled (ein eigenes Modul)
- **[Grammatik prüfen: das Modul grammar](modul-grammar.md)** — deutsche Texte auf Artikel, Fälle, Verben, Satzstellung und leicht Verwechseltes prüfen, mit Vorschlägen, ohne Netz (ein eigenes Modul)
- **[MP3 und Opus schreiben: das Modul audioenc](modul-audioenc.md)** — Ton als MP3 oder Opus speichern, Stück für Stück, mit Titel, Album und Nummer, oder WAV umwandeln; für Hörbücher aus `SPEAK_SOUND` (ein eigenes Modul)
- **[Vorlesen fast wie ein Mensch: das Modul narrator](modul-narrator.md)** — lange Texte mit einer Stimme, die eine kurze Aufnahme nachahmt, auf diesem Rechner und ohne Python; für Hörbücher (ein eigenes Modul, am besten mit Grafikkarte)
- **[Verschlüsselte Dateien: das Modul vault](modul-vault.md)** — Texte, Dateien und Datenbanken hinter einem Passwort, Passwörter erzeugen und kopieren (ein eigenes Modul)
- **[Spielfelder: das Modul grid](modul-grid.md)** — Hexfelder, Quadrate und Dreiecke: Koordinaten, Pixel, Linie, Ring, Wegsuche mit Kosten, Reichweite, Sichtfeld (ein eigenes Modul)
- **[Die Werkzeuge um die Sprache](werkzeuge.md)** — `dhrt --version`, `dhrt test` (Prüfprogramme laufen lassen), `dhrt fmt` (einheitlich schreiben), `dhrt --check`, `dhrt doku referenz` (Referenz aus dem Quelltext)
- **[IDE](ide.md)** — die Entwicklungsumgebung, geschrieben in Drachenhauch: Reiter, Projektbaum, Debugger, Profil, Suche im Projekt, Umbauten
- **[Plugins der IDE](ide-plugins.md)** — eigene Befehle, Leisten, Ereignisse und Code-Hilfen als eigenes Programm
- **[Sprite-Editor](sprite-editor.md)** (`examples/189_sprite_editor.dh`) — Pixel-Art mit Einzelbildern, Ebenen, Auswahlmaske, GIF, Atlas-Export
- **[Tilemap-Editor](tilemap-editor.md)** (`examples/187_tilemap_editor.dh`) — Level bauen, Tiled-JSON lesen und schreiben
- **[Drachenhauch Studio](studio.md)** (`studio/studio.dh`) — die IDE für Programme mit Oberfläche im Stil von Xojo; Stufe 1: Fenster entwerfen mit Bibliothek, Ausrichtungslinien und Inspektor
- **[Partikel-Editor](particle-editor.md)** (`examples/185_partikel_editor.dh`) — Effekte live einstellen
- **[Animations-Editor](anim-editor.md)** (`examples/198_anim_fsm_editor.dh`) — Zustandsautomat für Sprite-Animationen
- **[Notenblatt](score-editor.md)** (`examples/199_notenblatt.dh`) — Noten setzen statt Tracker-Zeilen füllen
- **[Klassendiagramm](klassendiagramm.md)** (`examples/210_klassendiagramm.dh`) — die Klassen eines Projekts als Kästen und Pfeile, Doppelklick springt in den Code
- **[Tracker](tracker.md)** (`examples/190_tracker.dh`) und **[SFX-Generator](sfx-generator.md)** (`examples/183_sfx_generator.dh`) — Musik und Geräusche
- **[Sprachserver, Debugger + VS Code](lsp.md)** — `dhrt lsp` und `dhrt dap`: dieselbe Diagnose und ein Debugger in fremden Editoren, ohne Python
- **[Eingabe aufzeichnen](automation.md)** — Demo-Modus, nachspielbare Fehlerberichte, automatische Spieltests
- **[Web-Playground](web-playground.md)** — dhrt als WebAssembly, ein Link genügt
- **[Raspberry Pi](raspberry-pi.md)** — das Paket für den Pi (64 Bit, Grafik über OpenGL ES), Pins direkt, Fehlersuche

### Interna

Arbeitsnotizen, keine Anwender-Doku — sie erklären, warum etwas so ist, wie es ist:

- **[Wie dhrt gebaut ist](architektur.md)** — Führung für Mitwirkende: der Weg eines Programms durch die Laufzeit, wie ein Befehl gefunden wird, Prüfen mit Gegenprobe, Glossar der deutschen Begriffe im Code
- **[Stolpersteine](stolpersteine.md)** — Reibungspunkte der Sprache, beim Schreiben des Lehrbuchs gesammelt
- **Doku-Prüfer** — `dhrt pruef` schickt jeden `basic`-Block durch die Front-End-Kette (`bloecke`), prüft Befehlsnamen in Tabellen/Fließtext (`namen`), die Zählungen im README (`zaehlungen`), Tasten-Konstanten (`konstanten`), Pfade/Links (`pfade`) und die Handle-Arten der Befehlsfamilien im Index (`handles`). Hängt an der Testsuite; bis September 2026 zwei Python-Skripte in `tools/`
- **[Rust-Front-End-Portierung](intern/rust-frontend-port.md)** und **[Runtime-Migration](rust-runtime.md)** — wie `dhrt` entstand
- **[Entwurf: Namensräume](intern/entwurf-namensraeume.md)** — WP I der Allzweck-Roadmap. Alle vier Stufen sind inzwischen gebaut; das Dokument bleibt als Protokoll der Entscheidungen
- **[Entwurf: Schnittstellen](intern/entwurf-schnittstellen.md)** — `INTERFACE`/`IMPLEMENTS` neu abgewogen: Klassentypen werden heute gar nicht geprüft, die großen Programme nutzen keine Vererbung; Empfehlung: erst Klassentypen prüfen, dann Schnittstellen nach einer Probe in Funkenflug (Weg C seit 2026-12-08 gebaut)
- **[Entwurf: Python-Parser entfernen](intern/entwurf-python-parser-entfernen.md)** — gemessen, was noch am zweiten Parser hängt, und was ein Schnitt kostet
- **[Entwurf: Auffindbar machen](intern/entwurf-sichtbarkeit.md)** — wie Suchmaschinen und KI-Assistenten Drachenhauch finden: englisches README, Website mit Handbuch und `llms.txt`, und was außerhalb des Repositorys zu tun ist
- **[Entwurf: Mengen](intern/entwurf-set-builtins.md)** — der letzte offene WP-J-Punkt, nach dem Nachmessen neu zugeschnitten
- **[Entwurf: Felder mit eigener Untergrenze](intern/entwurf-feld-untergrenze.md)** — `DIM tage[1 TO 31]`, `DIM feld[-10 TO 10, -10 TO 10]`: die Grenzen gehören zum Feld, nicht zur Variable; was das an Befehlen, Meldungen und Maschinencode berührt (noch nicht gebaut)
- **[Entwurf: TASK_START](intern/entwurf-task-start.md)** — DH-Code im Hintergrund; drei Wege, und der dritte umgeht das Send-Problem ganz
- **[Entwurf: Mehrere OS-Fenster](intern/entwurf-native-fenster.md)** — warum es ein Fenster je Prozess gibt, vier Wege; gebaut ist Weg B: ein zweites Fenster als zweiter `dhrt` mit Textkanal (`WINDOW_OPEN`)
- **[Entwurf: Python abbauen](intern/entwurf-python-abbau.md)** — 110 000 Zeilen Python gemessen (58 % Tests, 32 000 IDE und Editoren, zwei Drittel des Installers); Wege Werkzeugkette/LSP nach dhrt, IDE und Editoren in Drachenhauch, Tests als `dhrt test`; Empfehlung: Werkzeugkette zuerst, dann die IDE
- **[Entwurf: Anwendungen und Tempo](intern/entwurf-anwendungen-und-tempo.md)** — gemessen gegen Python: Zeichenketten-Anhängen ist quadratisch, Builtins werden am Namen gesucht; was einer GUI-Anwendung noch fehlt, und in welcher Reihenfolge
- **[Entwurf: Maschinencode](intern/entwurf-maschinencode.md)** — wie Drachenhauch als übersetzte Sprache richtig schnell wird: getypte Zwischenstufe, getypte VM, dann Cranelift-JIT mit der VM als Referenz
- **[Entwurf: zwei neue Bücher](intern/entwurf-buecher.md)** — „Kleine Wunder“ (die Sprache an Programmen mit Wow) und „Fenster, Formulare, Daten“ (Anwendungen mit IDE und Studio an einer Mediathek): Gliederung Kapitel für Kapitel, Übungen, Bilder per Skript, Aufwand
- **[Entwurf: Schlanke Laufzeit](intern/entwurf-schlanke-runtime.md)** — kann dhrt auf einen Kern schrumpfen und die Module nachladen? Gemessen je Feature (pdf mit Schriften 7,8 MB, Maschinencode 5,7, Datenbank 3,8, Physik 3,5 von 47), welche Module über die Schnittstelle gingen und was ihr fehlt; Empfehlung: Schriften als Dateien, ein Standardmodul erst fest eingebaut über die Schnittstelle, dann pdf und db als Bibliotheken neben dhrt (nicht gebaut)
- **[Entwurf: Modul-Schnittstelle 2](intern/entwurf-module-2.md)** — wie die Schnittstelle verträglich wächst: Ereignisse, Rückrufe, Felder, Hilfe im Editor
- **[Entwurf: Modul-Schnittstelle 3](intern/entwurf-module-3.md)** — Funktionen halten, Handle-Nummern, verschachtelte Rückrufe
- **[Entwurf: das Modul mapgen](intern/entwurf-modul-mapgen.md)** — Kartenerzeugung auf Ebenen im Handle statt Felder hin und her, dieselbe Indexfolge wie grid, Karte nur aus dem Keim; gebaut als `rust/module/mapgen`
- **[Entwurf: das Modul wfc](intern/entwurf-modul-wfc.md)** — Kachelsynthese (Wave Function Collapse) mit Kanten oder Beispielmodell, wenigste Möglichkeiten statt Entropie für bitgleiche Karten, Vorgaben und Schritte; gebaut als `rust/module/wfc`
- **[Entwurf: das Modul story](intern/entwurf-modul-story.md)** — Dialoge aus einer Textdatei nach dem Vorbild von Yarn und ink, gezogen statt geschoben (`STORY_NEXT`), strenge Variablen, Spielstand als Text; gebaut als `rust/module/story`
- **[Entwurf: das Modul behavior](intern/entwurf-modul-behavior.md)** — Verhaltensbäume aus einer Textdatei: Wächter und Vorrang, eine Aktion je Instanz, gezogen statt Rückruf, Kopien teilen die Bäume; gebaut als `rust/module/behavior`
- **[Entwurf: das Modul nav](intern/entwurf-modul-nav.md)** — Navigation in freien Welten: Navmesh aus Hindernissen (aufgeblasen um den Radius, eingeschränkte Delaunay-Triangulierung), der streng kürzeste Weg (Polyanya), Sicht gegen echte Umrisse, Figuren mit ORCA, die selbst laufen oder nur steuern; gebaut als `rust/module/nav`
- **[Entwurf: das Modul glow](intern/entwurf-modul-glow.md)** — Licht und Schatten in 2D: eine Schattentafel je Lampenpunkt, weiche Schatten, Wände, die ein Stück mitleuchten, eine Formel für Bild und Frage; gebaut als `rust/module/glow`
- **[Entwurf: das Modul items](intern/entwurf-modul-items.md)** — Gegenstände aus einer Textdatei: Behälter sind Namen, Befehle sagen, wie viele Stücke es wurden, Gewicht und Beute in ganzen Zahlen; gebaut als `rust/module/items`
- **[Entwurf: das Modul hop](intern/entwurf-modul-hop.md)** — Jump-and-Run-Spiele: Bewegung in ganzen Pixeln (Schrägen, Durchspringen, bewegte Plattformen), feste Schritte, Figur und Level aus einer Textdatei; gebaut als `rust/module/hop`
- **[Entwurf: das Modul grammar](intern/entwurf-modul-grammar.md)** — deutsche Grammatik aus Wortformen: alle Lesarten schneiden, im Zweifel still, Vorschläge durch Probieren, gemessen an unabhängigen Sätzen; gebaut als `rust/module/grammar`
- **[Entwurf: das Modul grid](intern/entwurf-modul-spielfeld.md)** — Spielfelder als eigenes Modul: ein Handle für alle Rasterarten, axiale Koordinaten, Felderlisten als Paare, Regeln für Wege und Sicht; gebaut als `rust/module/spielfeld`
- **[Entwurf: eigene Module](intern/entwurf-module.md)** — Module in Rust ohne eigenen Bau: C-Schnittstelle, Handles in der Laufzeit, Laden beim IMPORT; gebaut als `drachenhauch_modul`
- **[Entwurf: Pakete](intern/entwurf-pakete.md)** — Bibliotheken holen und teilen ohne eigenen Server: Quellen, Ablage im Projekt, Sperrdatei mit Prüfsumme; gebaut als `dhrt paket`
- **[Entwurf: Fremde Bibliotheken](intern/entwurf-ffi.md)** — `DECLARE FUNCTION … LIB` wie in VB6/FreeBASIC: Typen, Laden, Aufruf über Cranelift, Structs über BUFFER, was heikel bleibt; gebaut samt Rückrufen, Struct-Lage und variabler Argumentzahl
- **[Entwurf: SPEAK](intern/entwurf-speak.md)** — Sprachausgabe fuer Spiele ohne gui: WinRT liefert die besseren Stimmen und einen Klang statt eines Lautsprecherausgangs (12–35 ms je Satz, gemessen); Empfehlung: Synthese zu PCM durch Kira, Bildschirmleser zuerst
- **[Entwurf: Eingabemethoden (IME)](intern/entwurf-eingabemethoden.md)** — gemessen: der Speicher ist Unicode, die Anzeige Latin-1 (das Euro-Zeichen ist ein Fragezeichen); Wege Zeichenvorrat, Umwandlungsfenster, Preedit, SDL; Empfehlung: erst sehen, dann tippen
- **[Entwurf: Barrierefreiheit](intern/entwurf-barrierefreiheit.md)** — der UIA-Baum eines dhrt-Fensters ist leer, gemessen; AccessKit, Sprachausgabe und Handwerk als Wege; Empfehlung: Handwerk sofort, dann AccessKit mit Windows zuerst
- **[Entwurf: Was der gui gegen GTK 3 fehlt](intern/entwurf-gui-wie-gtk.md)** — gemessen: 100 000 Tabellenzeilen sind keine Lücke; vier Pakete (Popover/Toast/Suchfeld, Bausteine wie Fluss-Layout und Mnemonics, Textformung/RTL/Rechtschreibung, Stildatei mit Selektoren und Klassen wie GTK-CSS) und ihre Reihenfolge; alles gebaut, seit 2026-11-14 auch die volle Textformung (Ligaturen, indische Schriften)
- **[Entwurf: Drachenhauch Studio](intern/entwurf-studio.md)** — eine eigenständige IDE für Programme mit Oberfläche im Stil von Xojo: Projekt als Ordner, Fenster als Klasse mit Ereignis-Methoden, Layout-Editor, Bibliothek, Inspektor, Starten und Bauen; fünf Stufen
- **[Entwurf: Berichte im Studio](intern/entwurf-berichte.md)** — gedruckte Seiten aus den Daten des Projekts (Rechnung, Liste): Bänder mit Gruppen und Summen, Quelle mit Parametern, Entwurf auf einer Seite in mm, PDF/Drucken/Vorschau im Programm; drei Stufen
- **[Entwurf: Drucken](intern/entwurf-drucken.md)** — kein raylib fuers Papier: geprüfte Bausteine, vier Wege; Empfehlung: die Seite selbst zeichnen (GDI/CUPS als Ziele des pdf-Moduls), dazu ein Befehl, der eine Datei öffnet
- **[Release 2027.1](releases/release-2027.1.md)** — was in dieser Fassung neu ist
- **[Release 2026.62](releases/release-2026.62.md)** — was in dieser Fassung neu ist
- **[Release 2026.61](releases/release-2026.61.md)** — was in dieser Fassung neu ist
- **[Release 2026.60](releases/release-2026.60.md)** — was in dieser Fassung neu ist
- **[Release 2026.59](releases/release-2026.59.md)** — was in dieser Fassung neu ist
- **[Release 2026.58](releases/release-2026.58.md)** — was in dieser Fassung neu ist
- **[Release 2026.57](releases/release-2026.57.md)** — was in dieser Fassung neu ist
- **[Release 2026.56](releases/release-2026.56.md)** — was in dieser Fassung neu ist
- **[Release 2026.55](releases/release-2026.55.md)** — was in dieser Fassung neu ist
- **[Release 2026.54](releases/release-2026.54.md)** — was in dieser Fassung neu ist
- **[Release 2026.53](releases/release-2026.53.md)** — was in dieser Fassung neu ist
- **[Release 2026.52](releases/release-2026.52.md)** — was in dieser Fassung neu ist
- **[Release 2026.51](releases/release-2026.51.md)** — was in dieser Fassung neu ist
- **[Release 2026.50](releases/release-2026.50.md)** — was in dieser Fassung neu ist
- **[Release 2026.49](releases/release-2026.49.md)** — was in dieser Fassung neu ist
- **[Release 2026.48](releases/release-2026.48.md)** — was in dieser Fassung neu ist
- **[Release 2026.47](releases/release-2026.47.md)** — was in dieser Fassung neu ist
- **[Release 2026.46](releases/release-2026.46.md)** — was in dieser Fassung neu ist
- **[Release 2026.45](releases/release-2026.45.md)** — was in dieser Fassung neu ist
- **[Release 2026.44](releases/release-2026.44.md)** — was in dieser Fassung neu ist
- **[Release 2026.43](releases/release-2026.43.md)** — was in dieser Fassung neu ist
- **[Release 2026.42](releases/release-2026.42.md)** — was in dieser Fassung neu ist
- **[Release 2026.41](releases/release-2026.41.md)** — was in dieser Fassung neu ist
- **[Release 2026.40](releases/release-2026.40.md)** — was in dieser Fassung neu ist
- **[Release 2026.39](releases/release-2026.39.md)** — was in dieser Fassung neu ist
- **[Release 2026.38](releases/release-2026.38.md)** — was in dieser Fassung neu ist
- **[Release 2026.37](releases/release-2026.37.md)** — was in dieser Fassung neu ist
- **[Release 2026.36](releases/release-2026.36.md)** — was in dieser Fassung neu ist
- **[Release 2026.35](releases/release-2026.35.md)** — was in dieser Fassung neu ist
- **[Release 2026.34](releases/release-2026.34.md)** — was in dieser Fassung neu ist
- **[Release 2026.33](releases/release-2026.33.md)** — die Fassung davor
- **[Release 2026.32](releases/release-2026.32.md)** — und die davor
- **[Release 2026.31](releases/release-2026.31.md)** — und die davor
- **[Release 2026.30](releases/release-2026.30.md)** — und die davor
- **[Release 2026.29](releases/release-2026.29.md)** — und die davor
- **[Release 2026.28](releases/release-2026.28.md)** — und die davor
- **[Release 2026.27](releases/release-2026.27.md)** — und die davor
- **[Release 2026.26](releases/release-2026.26.md)** — und die davor
- **[Release 2026.25](releases/release-2026.25.md)** — und die davor
- **[Release 2026.24](releases/release-2026.24.md)** — und die davor
- **[Release 2026.23](releases/release-2026.23.md)** — und die davor
- **[Release 2026.22](releases/release-2026.22.md)** — und die davor
- **[Release 2026.21](releases/release-2026.21.md)** — und die davor
- **[Release 2026.20](releases/release-2026.20.md)** — und die davor
- **[Release 2026.19](releases/release-2026.19.md)** — und die davor
- **[Release 2026.18](releases/release-2026.18.md)** — und die davor
- **[Release 2026.17](releases/release-2026.17.md)** — und die davor
- **[Release 2026.16](releases/release-2026.16.md)** — und die davor
- **[Release 2026.15](releases/release-2026.15.md)** — und die davor
- **[Release 2026.14](releases/release-2026.14.md)** — und die davor
- **[Release 2026.13](releases/release-2026.13.md)** — und die davor
- **[Release 2026.12](releases/release-2026.12.md)** — und die davor
- **[Release 2026.11](releases/release-2026.11.md)** — und die davor
- **[Release 2026.10](releases/release-2026.10.md)** — und die davor
- **[Release 2026.9](releases/release-2026.9.md)** — und die davor
- **[Release 2026.8](releases/release-2026.8.md)** — und die davor
- **[Allzweck-Roadmap](intern/allzweck-roadmap.md)** — was fehlt, damit man damit *alles* schreiben kann und nicht nur Spiele (aktuell, Audit 2026-08)
- **[Allzweck-Audit, zweite Runde](intern/allzweck-audit-2.md)** — was nach der abgearbeiteten Roadmap noch fehlt, damit man Drachenhauch zum Software-Bauen *wählt* (2026-08-23)
- **[Befehlssatz-Roadmap](intern/befehlssatz-roadmap.md)** und **[GUI-Design-Notiz](intern/gui-module-design.md)** — historisch, mit Lesehinweis
- **[Umbenennung GameBasic → Drachenhauch](intern/umbenennung-drachenhauch.md)** — die Checkliste von 2026-08

## Erstes Programm

```basic
PRINT "Hallo, Drachenhauch!"

DIM name AS STRING
INPUT "Wie heisst du?", name
PRINT "Schoen dich zu sehen, ", name
```

Speichern als `hallo.dh`, dann:

```
dhrt run hallo.dh
```

oder in der IDE öffnen und F5 drücken. `dhrt` bringt der Installer mit (mit
der Option „zum PATH hinzufügen“ auch im Terminal); wer aus dem Quelltext
arbeitet, baut es einmal selbst — wie, steht im
[README](../README.de.md#aus-dem-quelltext-arbeiten).

## Erstes Spiel

Ein minimaler Game-Loop (Grafik läuft in der nativen Runtime dhrt):

```basic
SCREEN(320, 240, "Mein erstes Spiel", 2)

DIM x AS INTEGER
x = 160

WHILE NOT QUITREQUESTED()
    IF KEYPRESSED(1073741904) THEN     ' LEFT
        x = x - 2
    END IF
    IF KEYPRESSED(1073741903) THEN     ' RIGHT
        x = x + 2
    END IF

    CLS(RGB(20, 20, 30))
    BOX(x, 100, x + 20, 120, RGB(255, 200, 80))
    FLIP()
    SLEEP(16)
WEND
```

Pfeiltasten bewegen das gelbe Rechteck. ESC oder Fenster schließen beendet (über `QUITREQUESTED()`).

## Konventionen in diesem Handbuch

- Codeblöcke zeigen lauffähigen Drachenhauch-Code (oft direkt aus `examples/` entnommen).
- Built-in-Signaturen werden kompakt notiert: `FUNKTION(arg1, arg2[, optional]) -> RÜCKGABETYP`. `[...]` markiert optionale Argumente.
- Type-Tags: `INTEGER`, `FLOAT`, `STRING`, `BOOLEAN`, `IMAGE`, `SOUND`, `FILE`, `MAP OF T`, `ARRAY OF T`, plus die externen Typen aus Modulen (z.B. `JSON_HANDLE`, `SPRITE`, `TWEEN`).
- Die Sprache ist **case-insensitive** für Schlüsselwörter und Built-ins (`PRINT`, `print`, `Print` sind gleich), aber identifier (eigene Variablen-/Funktionsnamen) bleiben unterscheidbar.

Viel Spaß!
