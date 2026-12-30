<p align="center">
  <img src="daten/bilder/schriftzug.png" alt="Drachenhauch" width="560">
</p>

<p align="center"><strong>Feuer frei für deine Ideen.</strong></p>

<p align="center"><em><a href="README.md">English</a> · Deutsch</em></p>

<p align="center"><b>Spiele und Anwendungen in einem BASIC, das mitdenkt.</b><br>
Lesbar wie BASIC, streng wie Pascal, und alles ist dabei.</p>

<p align="center"><b><a href="docs/schnellstart.md">In fünf Minuten loslegen</a></b> ·
<a href="https://hasoschno70.github.io/Drachenhauch/spielwiese/index.html?lang=de">Im Browser ausprobieren</a> ·
<a href="https://github.com/HasoSchno70/Drachenhauch/releases/latest">Herunterladen</a> ·
<a href="docs/README.md">Handbuch</a> ·
<a href="https://github.com/HasoSchno70/Drachenhauch/discussions">Gemeinschaft</a></p>

**Drachenhauch** ist eine moderne BASIC-Programmiersprache für **2D- und 3D-Spiele und Anwendungen mit grafischer Oberfläche** — und für die Kommandozeilen-Werkzeuge und kleinen Dienste, die dazugehören. Fehler zeigen sich, bevor das Programm läuft. Mit eigener Entwicklungsumgebung, dem **Drachenhauch Studio** für Anwendungen mit Oberfläche im Stil von Xojo, Sprite-, Karten- und Klang-Editoren; ein Befehl macht aus einem Programm eine eigenständige `.exe`. Läuft unter Windows, macOS und Linux und als WebAssembly im Browser.

Ein BASIC im Geist von QB64, FreeBASIC oder Blitz Basic, mit dem Werkzeugkasten von PICO-8 oder LÖVE für Spiele und den Formularen und Tabellen von Visual Basic für Anwendungen — leicht anzufangen, streng genug, um damit zu wachsen.

Unter der Haube: ein BASIC-Dialekt mit Pascal-strikter Typisierung und OOP — für Spiele ebenso wie für Anwendungen mit grafischer Oberfläche, Kommandozeilen-Werkzeuge und kleine Dienste. Programme laufen über **`dhrt`** — die native Rust-Runtime, die Quelltext selbst lext, parst, kompiliert und ausführt. Grafik und 3D über **raylib**, Ton über **[Kira](https://github.com/tesselode/kira)** auf einem eigenen Audio-Thread. Auch die IDE und alle Werkzeuge sind in Drachenhauch geschrieben; Python braucht nur noch das Bauskript der Laufzeit.

```basic
IMPORT "particles"

SCREEN(320, 240, "Hallo Welt", 2)

DIM funken AS PARTICLE_SYSTEM
funken = PARTICLE_SYSTEM_NEW(160, 120)
PARTICLE_SET_VELOCITY(funken, -60, 60, -140, -40)
PARTICLE_SET_LIFETIME(funken, 400, 900)
PARTICLE_SET_GRAVITY(funken, 0, 200)
PARTICLE_SET_COLOR(funken, RGB(255, 160, 40))
PARTICLE_SET_FADE(funken, TRUE)

WHILE NOT QUITREQUESTED()
    CLS()
    TEXT(8, 8, "Hallo, Drachenhauch!")
    PARTICLE_SET_POS(funken, MOUSEX(), MOUSEY())
    PARTICLE_EMIT(funken, 6)
    PARTICLE_UPDATE(funken, 16)
    PARTICLE_DRAW(funken)
    FLIP()
    SLEEP(16)
WEND
```

## Warum Drachenhauch

- **Eine Datei ist ein Programm.** Kein Projektgerüst, kein Paketmanager: `SCREEN`, zeichnen, `FLIP` — das ist ein Spiel. `dhrt --export` macht daraus ein eigenständiges Programm zum Weitergeben: etwa 16 MB für ein Werkzeug, 35 MB für ein Spiel.
- **Fehler vor dem Lauf.** Jede Variable hat einen Typ. Ein vertippter Name, ein fehlendes Argument oder Text, wo eine Zahl hingehört, wird mit Datei und Zeile gemeldet, bevor das Programm startet — in der IDE schon beim Tippen.
- **Alles dabei.** 2D- und 3D-Grafik, Ton, Physik, Fenster und Tabellen, SQLite, PostgreSQL und MySQL, PDF, Netzwerk und serielle Schnittstellen sind eingebaut. Nichts nachzuinstallieren, nichts aktuell zu halten.
- **Mit sich selbst gebaut.** Die IDE, das Drachenhauch Studio und alle Editoren sind Drachenhauch-Programme. Was die trägt, trägt auch deine Anwendung — und heiße Schleifen laufen als Maschinencode.

## Drei Wege hinein

<table>
<tr>
<td width="33%" valign="top"><b>Ein Spiel bauen</b><br>Mit einer Spielschleife aus zwanzig Zeilen anfangen, dann wachsen: Sprites, Tiled-Karten, Partikel, Physik und Shader. <a href="spiele/circuitrunner">Circuit Runner</a> liegt als ganzes Knobelspiel bei.</td>
<td width="33%" valign="top"><b>Eine Anwendung bauen</b><br>Fenster im <a href="docs/studio.md">Drachenhauch Studio</a> zusammenklicken und die Ereignisse schreiben: Formulare, Tabellen an einer Datenbank, Berichte und Drucken.</td>
<td width="33%" valign="top"><b>Programmieren lernen</b><br>Lesbarer Code, eine IDE mit Debugger und dem Handbuch auf F1, der <a href="docs/schnellstart.md">Schnellstart</a> und ein <a href="buecher/einstieg">Buch für Einsteiger</a>.</td>
</tr>
</table>

## Was damit geht

<table>
<tr>
<td width="33%" align="center"><a href="examples/99_ibl_hdr.dh"><img src="examples/screenshots/99_ibl_hdr.png" width="260" alt="HDR-Beleuchtung"></a><br><b>HDR-Beleuchtung</b><br><sub>Metalle spiegeln eine echte Umgebung</sub></td>
<td width="33%" align="center"><a href="examples/93_shadows.dh"><img src="examples/screenshots/93_shadows.png" width="260" alt="Schatten"></a><br><b>Schatten</b><br><sub>Tiefenpuffer mit weichen Kanten</sub></td>
<td width="33%" align="center"><a href="examples/104_instancing.dh"><img src="examples/screenshots/104_instancing.png" width="260" alt="GPU-Instancing"></a><br><b>GPU-Instancing</b><br><sub>1024 Würfel in einem Draw-Call</sub></td>
</tr>
<tr>
<td align="center"><a href="examples/108_skeletal_anim.dh"><img src="examples/screenshots/108_skeletal_anim.png" width="260" alt="Skelett-Animation"></a><br><b>Skelett-Animation</b><br><sub>geriggtes GLTF, Posen überblendet</sub></td>
<td align="center"><a href="examples/119_vortex.dh"><img src="examples/screenshots/119_vortex.png" width="260" alt="Additives Blenden"></a><br><b>Additives Blenden</b><br><sub>Vollbild bei 60 Bildern je Sekunde</sub></td>
<td align="center"><a href="examples/65_amiga_demo.dh"><img src="examples/screenshots/65_amiga_demo.png" width="260" alt="Demoszene"></a><br><b>Demoszene</b><br><sub>Copper-Bars und Sinus-Scroller</sub></td>
</tr>
<tr>
<td align="center"><a href="examples/78_particle_catalog.dh"><img src="examples/screenshots/78_particle_catalog.png" width="260" alt="Partikel"></a><br><b>Partikel</b><br><sub>fünf Render-Modi, Farbverläufe</sub></td>
<td align="center"><a href="examples/154_chart.dh"><img src="examples/screenshots/154_chart.png" width="260" alt="Diagramme"></a><br><b>Diagramme</b><br><sub>sechs Arten, Maus und Tooltip inklusive</sub></td>
<td align="center"><a href="examples/157_gui_tabelle.dh"><img src="examples/screenshots/157_gui_tabelle.png" width="260" alt="Oberflächen"></a><br><b>Oberflächen</b><br><sub>sortier- und filterbare Tabelle</sub></td>
</tr>
</table>

Alle neun sind mitgelieferte Beispiele — ein Klick aufs Bild führt zum Quelltext.
Die Entwicklungsumgebung zeigt dieselbe Galerie mit **24 Demos** auf ihrer
Startseite, jede per Doppelklick startbar.

### Anwendungen mit Oberfläche

<table>
<tr>
<td width="50%" align="center"><a href="docs/studio.md"><img src=".github/bilder/studio.png" width="420" alt="Drachenhauch Studio"></a><br><b>Drachenhauch Studio</b><br><sub>Fenster entwerfen, Ereignisse verdrahten, Datenbank im Projekt, F5 startet</sub></td>
<td width="50%" align="center"><a href="docs/ide.md"><img src=".github/bilder/ide.png" width="420" alt="Die IDE"></a><br><b>Die IDE</b><br><sub>Projektbaum, Gliederung, Prüfung beim Tippen, Debugger, Hilfe zu jedem Befehl</sub></td>
</tr>
</table>

<table>
<tr>
<td width="25%" align="center"><a href="examples/196_rechnungen.dh"><img src=".github/bilder/196_rechnungen.png" width="200" alt="Rechnungen"></a><br><b>Rechnungen</b><br><sub>Kunden, Artikel, PDF, SQLite</sub></td>
<td width="25%" align="center"><a href="examples/200_gui_akkordeon_assistent.dh"><img src=".github/bilder/200_gui_akkordeon_assistent.png" width="200" alt="Akkordeon und Assistent"></a><br><b>Akkordeon und Assistent</b><br><sub>Baumtabelle, Dialog in Schritten</sub></td>
<td width="25%" align="center"><a href="examples/195_gui_feinschliff.dh"><img src=".github/bilder/195_gui_feinschliff.png" width="200" alt="Ziehen und Ablegen"></a><br><b>Ziehen und Ablegen</b><br><sub>Regler, Fortschritt, Kacheln, Rollen</sub></td>
<td width="25%" align="center"><a href="examples/191_gui_formular.dh"><img src=".github/bilder/191_gui_formular.png" width="200" alt="Formulare"></a><br><b>Formulare</b><br><sub>Passwort, Höchstlänge, nur Zahlen, Enter und Esc</sub></td>
</tr>
</table>

### Und außerdem: alles andere

Drachenhauch fing als Spiele-BASIC an (damals „GameBasic“). Inzwischen
schreibt man damit auch Anwendungen mit Fenstern, Formularen und Tabellen
(Modul `gui`, Drachenhauch Studio, Datenbank-Bindung, Drucken) und die Dinge, die
*neben* einem Spiel anfallen — Werkzeuge, Auswertungen, kleine Dienste:

| | |
|---|---|
| **Betriebssystem** | Dateien und Ordner, Umgebungsvariablen, `SHELL`, Exit-Codes, Argumente — ein `.dh`-Skript ist ein vollwertiges Kommandozeilen-Programm |
| **Netz** | `HTTP_GET`/`POST` mit Kopfzeilen und JSON, TLS, dazu `SHA256$`, `HMAC_SHA256$` und `UUID4$` für angemeldete Dienste und `CRYPTO_ENCRYPT` zum Verschlüsseln |
| **Daten** | SQLite, PostgreSQL und MySQL mit denselben Befehlen, CSV nach RFC 4180, ZIP, JSON, Regex, `BUFFER` für Binärdateien |
| **Größere Programme** | Namensräume (`IMPORT "mathe.dh" AS mathe`), `PRIVATE`, `TRY`/`CATCH`/`FINALLY` mit Fehler-Codes, Vererbung mit `SUPER` und `ABSTRACT`, Typtest zur Laufzeit (`x IS Hund`, `TYPEOF`), `ASSERT_EQ` |
| **Objekte als Rückrufe** | `obj.methode` ist eine `FUNCREF`, die ihre Instanz mitträgt — `GUI_ON_CLICK(knopf, spieler.klick)`, `TIMER_EVERY(500, gegner.zucken)`, `SORT(zahlen, regel.cmp)` |
| **Fremde Bibliotheken** | `DECLARE FUNCTION MulDiv LIB "kernel32" (a AS LONG, b AS LONG, c AS LONG) AS LONG` — Windows-API, C-Bibliothek, Gerätetreiber direkt aufrufen, mit Zeigern, Structs und Rückrufen; sogar Python samt numpy einbetten ([mehr](docs/ffi.md)) |
| **Nebenher** | HTTP, Datenbank, fremde Programme und **eigene Funktionen** im Hintergrund (`TASK_START`) — die Hauptschleife läuft weiter |
| **Anwendungen wie mit Xojo** | Drachenhauch Studio: Fenster aus einer Bibliothek von Controls zeichnen, Eigenschaften im Inspektor setzen, Doppelklick aufs Control und den Code seines Ereignisses schreiben; ein Fenster ist eine Klasse, das Projekt ein Ordner; F5 startet, Strg+B baut eine `.exe`, F7 debuggt ([mehr](docs/studio.md)) |
| **Leisten und Plugins** | `GUI_DOCK` verteilt Leisten links, rechts und unten, als Reiter oder schwebend; die IDE und Glutfaden laden eigene Drachenhauch-Programme als Plugins; die IDE holt sie auch aus GitHub oder einem ZIP, bringt drei mit und prüft sie ohne Fenster ([mehr](docs/ide-plugins.md)) |
| **Rückmeldung ohne Dialog** | Popover an einem Widget (`GUI_POPOVER`), Meldungen, die von selbst ausblenden, eine Infoleiste mit Knöpfen, Suchfelder mit Lupe und Kreuz, Vorschläge beim Tippen ([mehr](docs/module-gui.md#popover-toast-und-infoleiste)) |
| **Aussehen per Regel** | eine Stildatei wie CSS: `button.gefahr:hover { bg: #E74C3C }`, Regeln nach Art, Klasse, Name und Zustand, Klassen, die live wirken, Farben aus dem Thema ([mehr](docs/module-gui.md#7-stildatei-regeln-nach-art-klasse-name-und-zustand)) |
| **Rechtschreibung** | rote Wellen in Textfeld und Textbereich, Vorschläge per Rechtsklick, die Prüfung von Windows oder Hunspell-Wörterbücher, auch ohne Fenster ([mehr](docs/module-gui.md#rechtschreibung)) |
| **Rechts nach links** | Hebräisch und Arabisch in der richtigen Reihenfolge und Arabisch verbunden, in jedem gezeichneten Text, mit Klick, Schreibmarke und Auswahl in Textfeld und Textbereich ([mehr](docs/module-gui.md#rechts-nach-links)) |
| **Bausteine** | umbrechende Kachelreihe mit Auswahl, Alt-Buchstaben auf Knöpfen und Beschriftungen, Beschriftungen mit „...“ gekürzt, Marken am Regler, ein Kreisel, markierte Tage im Datumswähler, Größengruppen, eine Schriftwahl ([mehr](docs/module-gui.md#bausteine-fließlayout-alt-buchstaben-marken)) |

Nichts davon braucht ein Fenster. Ein Drachenhauch-Programm kann eine
Konsolenanwendung sein, ein Cron-Job oder ein Spiel — dieselbe Sprache.

Nachzulesen im [Handbuch](docs/README.md); wie es dazu kam, steht in der
[Allzweck-Roadmap](docs/intern/allzweck-roadmap.md).

## Gemeinschaft

- **Fragen** gehören unter [Q&A](https://github.com/HasoSchno70/Drachenhauch/discussions/categories/q-a) in den Discussions -- keine Frage ist zu klein, und die Antwort hilft dem Nächsten mit.
- **Etwas gebaut?** Zeig es unter [Show and tell](https://github.com/HasoSchno70/Drachenhauch/discussions/categories/show-and-tell); Programme zum Ausprobieren kommen in die [Galerie](docs/galerie.md).
- **Bibliotheken** zum Holen mit `dhrt paket`: [Bestenliste, Menü, Dialogbox](docs/pakete.md#pakete-zum-anfangen) und eigene -- siehe [bibliotheken/](bibliotheken/) und das [Paketverzeichnis](https://hasoschno70.github.io/Drachenhauch/de/paketverzeichnis.html) (`dhrt paket suche`).
- **Eigene Module in Rust**, ohne die Laufzeit neu zu bauen: Befehle mit Signatur und Handle-Typen, geladen per `IMPORT` ([Handbuch](docs/eigene-module.md)).
- **Fehler und Wünsche** als [Issue](https://github.com/HasoSchno70/Drachenhauch/issues/new/choose); wie man mithilft, steht in [CONTRIBUTING.md](CONTRIBUTING.md).

## Herunterladen

**[Drachenhauch herunterladen](https://github.com/HasoSchno70/Drachenhauch/releases/latest)** — für Windows ein Installer (rund 115 MB), für macOS eine `.dmg`, für Linux ein `.tar.gz` (x86_64, und aarch64 für den [Raspberry Pi](docs/raspberry-pi.md)); aktuell Fassung 2026.62.

Python muss dafür **nicht** installiert sein. Mit dabei sind die komplette Entwicklungsumgebung, die Runtime `dhrt`, alle Beispiele samt Assets, die Bücher (*Der Einstieg*, *Das Lehrbuch* in beiden Sprachen, *Kleine Wunder* und *Fenster, Formulare, Daten*) als `.docx` und `.epub` sowie das ESP32-Grundgerüst. Der Windows-Installer ist nicht signiert, SmartScreen meldet sich also beim ersten Start; die macOS-App ist noch nicht beglaubigt.

Eine stabile Fassung erscheint je Vierteljahr; den neuesten Stand der Entwicklung bringt jede Woche die [Vorschau](https://github.com/HasoSchno70/Drachenhauch/releases/tag/vorschau).

## Aus dem Quelltext arbeiten

Gebraucht werden Rust (`cargo`, über [rustup](https://rustup.rs)) und ein beliebiges Python 3 — nur für das
Bauskript, ohne venv und ohne Pakete (es benutzt nur die Standardbibliothek). raylib übersetzt seine C-Quellen mit cmake und braucht libclang, also vorher:

| System | Vorher installieren |
|---|---|
| Windows | Visual Studio Build Tools mit „Desktopentwicklung mit C++“ (bringt cmake mit) und [LLVM](https://github.com/llvm/llvm-project/releases) für libclang; das Bauskript findet beides selbst |
| macOS | Xcode-Kommandozeilenwerkzeuge (`xcode-select --install`) und `brew install cmake` |
| Debian/Ubuntu | `sudo apt install cmake clang pkg-config libasound2-dev libgtk-3-dev libudev-dev libx11-dev libxrandr-dev libxi-dev libxinerama-dev libxcursor-dev libgl1-mesa-dev libgles-dev libegl-dev libwayland-dev libxkbcommon-dev wayland-protocols` |

Einmal die Laufzeit bauen, danach läuft alles über `dhrt`. Unter Windows:

```
python rust\build_runtime.py                              # baut dhrt (mit --hardware: serial/usb/bt/wifi/midi)
rust\drachenhauch_runtime\target\release\dhrt run ide\ide.dh           # die IDE
rust\drachenhauch_runtime\target\release\dhrt run datei.dh             # ein Programm
rust\drachenhauch_runtime\target\release\dhrt test tests\pruef         # alle Prüfungen
```

Unter macOS und Linux dasselbe mit Schrägstrichen und `python3`:

```
python3 rust/build_runtime.py
rust/drachenhauch_runtime/target/release/dhrt run ide/ide.dh
```

## Das Lehrbuch

**[Drachenhauch — Das Lehrbuch](buecher/referenz/buch/)** ist beides zugleich: ein Kurs, der vom ersten schwarzen Fenster bis zu Klassen, Modulen und fertigen Spielen führt, und ein Nachschlagewerk, in dem **jeder einzelne Befehl** mit einem lauffähigen Beispielprogramm erklärt wird. Sieben Teile, 85 Kapitel, alle Codebeispiele gegen `dhrt --check` verifiziert.

| Ausgabe | Zum Drucken (A4) | Fürs Lesegerät |
|---|---|---|
| **Deutsch** — 584 Seiten | [Drachenhauch-Lehrbuch.docx](buecher/referenz/buch/Drachenhauch-Lehrbuch.docx?raw=1) | [.epub](buecher/referenz/buch/Drachenhauch-Lehrbuch.epub?raw=1) |
| **English** — 575 pages | [Drachenhauch-Handbook.docx](buecher/referenz/buch/Drachenhauch-Handbook.docx?raw=1) | [.epub](buecher/referenz/buch/Drachenhauch-Handbook.epub?raw=1) |

Beide Sprachen entstehen aus **denselben** Kapitelquellen (`content/NN_*.js`): die Renderer bekommen ein `H`, das jede Zeichenkette vorher durch den Katalog `i18n/en.json` schickt. Ein zweiter Satz englischer Kapiteldateien wäre binnen eines Monats vom deutschen abgedriftet — so kann er es nicht. Fehlt ein Eintrag, bleibt der deutsche Satz stehen und das Buch baut trotzdem; `node fehlend.js en` zählt, wo noch welche fehlen.

```
node build_book.js [--lang en]        # -> .docx (A4, zum Drucken)
node build_epub.js [--lang en]        # -> .epub (fließt in die Schriftgröße des Lesers, Nachtmodus)
dhrt run tools/buch_bauen.dh -- buecher/referenz [--lang en]   # Zwei-Pass-Build mit Seitenzahlen im Inhalt
```

### Weitere Bücher

Fünf weitere Bücher, jedes aus Programmen gebaut, die laufen; *Kleine Wunder*
gibt es auch auf Englisch als *Little Wonders*:

| Buch | Was entsteht | Herunterladen |
|---|---|---|
| **[Kleine Wunder](buecher/wunder/README.md)** | Die Sprache an Programmen, die man gern ansieht — Sternenflug, Feuerwerk, Fraktale, ein Schwarm, ein Theremin, ein Flug über eine Landschaft —, jedes mit dem Grund für seine Entscheidungen | Deutsch: [.docx](buecher/wunder/buch/Drachenhauch-Wunder.docx?raw=1) · [.epub](buecher/wunder/buch/Drachenhauch-Wunder.epub?raw=1)<br>Englisch: [.docx](buecher/wunder/buch/Drachenhauch-Wonders.docx?raw=1) · [.epub](buecher/wunder/buch/Drachenhauch-Wonders.epub?raw=1) |
| **[Fenster, Formulare, Daten](buecher/anwendungen/README.md)** | Eine Mediathek mit Formularen, Tabellen, Datenbank, Berichten, Diagrammen, zwei Sprachen und Installer — erst von Hand, dann im Drachenhauch Studio | [.docx](buecher/anwendungen/buch/Drachenhauch-Anwendungen.docx?raw=1) · [.epub](buecher/anwendungen/buch/Drachenhauch-Anwendungen.epub?raw=1) |
| **[Der Einstieg](buecher/einstieg/README.md)** | Programmieren von null an, für Menschen, die noch nie eine Zeile geschrieben haben — der sanfteste Einstieg | [.docx](buecher/einstieg/buch/Drachenhauch-Einstieg.docx?raw=1) · [.epub](buecher/einstieg/buch/Drachenhauch-Einstieg.epub?raw=1) |
| **[Arcade-Shooter](buecher/galaga/README.md)** | Ein Weltraum-Shooter mit Angriffswellen, die Sprites zeichnest du selbst im Pixel-Editor | [.docx](buecher/galaga/buch/Drachenhauch-Buch.docx?raw=1) |
| **[Tippspiel](buecher/tippspiel/README.md)** | Eine Bundesliga-Tippanwendung mit Datenbank, Rangliste und Spielplan aus dem Netz — die erste ernsthafte Anwendung | [.docx](buecher/tippspiel/buch/Drachenhauch-Tippspiel.docx?raw=1) |

## Handbuch

Vollständige Doku im [docs/](docs/README.md)-Ordner:

- **[Sprachreferenz](docs/sprache.md)** — Variablen, Typen, `ENUM`, `SELECT CASE`, Funktionen mit Defaults und Named Arguments (auch an eingebauten Befehlen: `CIRCLE(x: 10, y: 20, r: 5)`), Klassen, Try/Catch, f-Strings, Escape-Folgen mit `!"…\n…"`, Coroutines (`YIELD` + `CORO_*`)
- **[Standard-Built-ins](docs/builtins-core.md)** — Math, Strings, Maps, File-I/O, …
- **[Grafik-Built-ins](docs/builtins-grafik.md)** — native Runtime (dhrt/raylib), Z-Layer, Sprite-Atlas, Asset-Preloader
- **[Performance](docs/intern/PERFORMANCE.md)** — Bench-Zahlen + umgesetzte Optimierungen (Spec-Ops, IC, Typed Arrays, ECS Bulk-Ops, …)
- **Module** — 57 Stück, [Tabelle unten](#module)
- **[IDE](docs/ide.md)** — die Entwicklungsumgebung, selbst in Drachenhauch geschrieben: Reiter, Projektbaum, Vervollständigung, Hilfe zum Wort, Schnipsel, Mehrfach-Marken, Faltung, geteilte Ansicht, Umbauten über das ganze Projekt, **Debugger** (auch bedingte Haltepunkte), **Profiler**, git blame/diff, Handbuch im Fenster, Willkommensseite mit Beispiel-Galerie
- **[Drachenhauch Studio](docs/studio.md)** (`studio/studio.dh`) — Anwendungen mit Oberfläche im Stil von Xojo: Fenster-Entwurf mit Ausrichtungslinien, Inspektor, Navigator, Code je Ereignis, Layout-Behälter, eigene Controls, Datenbanken mit Abfragen, Berichte (PDF, Druck, Vorschau), Menüs, Timer, Bilder, Dialoge, Projektvorlagen, deutsche und englische Oberfläche, Projekte in zwei Sprachen, Starten/Bauen/Debuggen; Beispielprojekte `examples/studio/rechnungen/` und [Kuehlschrank-Drachenhauch](https://github.com/HasoSchno70/Kuehlschrank-Drachenhauch) (eine Kühlschrank-Verwaltung mit 13 Fenstern und 5 eigenen Controls, eigenes Repo)
- **Werkzeuge** — alle in Drachenhauch geschrieben, in der IDE unter *Werkzeuge* oder direkt mit `dhrt run examples/<datei>`:
  - **[Sprite-Editor](docs/sprite-editor.md)** (`189_sprite_editor.dh`) — Pixel-Art mit Einzelbildern, Ebenen, Lasso/Zauberstab/Verschieben, GIF mit Dauer je Bild, Atlas-Export für `ATLAS_LOAD`, DH-Code, `.dhanim`-Vorlage
  - **[Partikel-Editor](docs/particle-editor.md)** (`185_partikel_editor.dh`) — Emitter-Regler mit Live-Vorschau, Werkseinstellungen, eigene Stände als `.ini`, DH-Code
  - **[SFX-Generator](docs/sfx-generator.md)** (`183_sfx_generator.dh`) — Retro-Soundeffekte im sfxr-Stil, WAV-Export, DH-Code mit `AUDIO_SFX`
  - **[Tracker](docs/tracker.md)** (`190_tracker.dh`) — mehrspuriger Musik-Editor, [Tabelle unten](#tracker)
  - **[Notenblatt](docs/score-editor.md)** (`199_notenblatt.dh`) — echte Notensatz-Darstellung, Wiedergabe, Übergabe an den Tracker
  - **[Tilemap-/Level-Editor](docs/tilemap-editor.md)** (`187_tilemap_editor.dh`) — Ebenen, Objekt-Ebenen, mehrere Tilesets, Kachel-Eigenschaften, Tiled-JSON (`TILED_LOAD`), DH-Code-Renderer
  - **[Animations-FSM-Editor](docs/anim-editor.md)** (`198_anim_fsm_editor.dh`) — Zustände, Übergänge und Bedingungen als Graph, `.dhanim` für `ANIM_FSM_LOAD` ([Modul `animfsm`](docs/module-animfsm.md)), Vorschau mit F5
  - **[Klassendiagramm](docs/klassendiagramm.md)** (`210_klassendiagramm.dh`) — alle Klassen des Projekts mit Feldern und Methoden, Vererbung und Verwendung als Pfeile; Doppelklick springt in der IDE an die Stelle, P sichert ein Bild
- **[Sprachserver + VS Code](docs/lsp.md)** — Drachenhauch in jedem LSP-Editor: Syntax-Highlighting, Diagnostics, Completion, Hover, Goto-Definition, References, Outline. Der Server ist die Runtime selbst (`dhrt lsp`), ohne Python (`vscode-drachenhauch/`)
- **[Web-Playground](docs/web-playground.md)** — `dhrt` als WebAssembly im Browser, [Tabelle unten](#web-playground)
- **[`cloud`-Modul](docs/module-cloud.md)** — Cloud-Save + Leaderboard gegen den mitgelieferten, selbst hostbaren Referenz-Server [`cloudserver/`](cloudserver/README.md) (ein Drachenhauch-Programm + SQLite, geteiltes API-Key-Secret): `CLOUD_CONFIGURE`/`CLOUD_SAVE`/`CLOUD_LOAD`, `LEADERBOARD_SUBMIT`/`LEADERBOARD_FETCH`. Plus **`NUMFMT$`** (core-Builtin) für Idle-/Incremental-Game-taugliche Big-Number-Formatierung (`1234567` → `"1.23M"`, K/M/B/T/Qa/Qi/Sx/Sp/Oc/No/Dc, danach wissenschaftliche Notation). Demo [examples/146_cloud_idle.dh](examples/146_cloud_idle.dh)
- **[ESP32 / ESP8266 anbinden](esp32/README.md)** — fertiges Sketch-Grundgerüst (WLAN, Broker-Verbindung, Wiederverbinden, Empfang) mit vier markierten Stellen für eigenen Code; **eine Datei für beide Boards**, übersetzt für ESP32/ESP8266/ESP32-C3/ESP32-S3. Redet über [`mqtt`](docs/module-mqtt.md) mit dem Drachenhauch-Gegenstück [examples/159_esp32_bruecke.dh](examples/159_esp32_bruecke.dh) — das sich mit `mosquitto_pub` auch **ohne Board** fertig entwickeln lässt

### Module

57 Module, per `IMPORT "name"` verfügbar. Jedes hat eine eigene Seite unter
[docs/](docs/README.md#module).

**Spiel-Bausteine**

| Modul | Wofür |
|---|---|
| [`sprite`](docs/module-sprite.md) | animierte Sheet-Sprites: Position, Velocity, benannte Animationen, Kollision |
| [`animfsm`](docs/module-animfsm.md) | Animations-Zustandsautomat im Unity-Mecanim-Stil, aus `.dhanim` (Editor `examples/198_anim_fsm_editor.dh`) |
| [`camera`](docs/module-camera.md) | Weltverschiebung, Zoom und Drehung für **alle** Zeichenbefehle; Folgen, Bildschirm↔Welt |
| [`controller`](docs/module-controller.md) | Figuren-Steuerung mit Coyote-Zeit, Sprung-Puffer und variabler Sprunghöhe |
| [`scene`](docs/module-scene.md) | Szenen-Stapel (`PUSH`/`POP`/`SWITCH`) mit Daten pro Szene |
| [`save`](docs/module-save.md) | Speicherstände als JSON, mit Versionsfeld |
| [`input`](docs/module-input.md) | benannte Aktionen statt Tastencodes, Flankenerkennung, Gamepad |
| [`timer`](docs/module-timer.md) | geplante Aktionen (`TIMER_AFTER`/`EVERY`) + `COOLDOWN`-Ratenbegrenzer |
| [`video`](docs/module-video.md) | Videos abspielen (MP4/H.264), jedes Bild ein `IMAGE` |
| [`tween`](docs/module-tween.md) | Werte weich überführen, 19 Verlaufskurven |
| [`curves`](docs/module-curves.md) | Bézier, Catmull-Rom, Hermite, Smoothstep — reine Funktionen |
| [`astar`](docs/module-astar.md) | A*-Wegfindung auf einem Kachelgitter |
| [`ecs`](docs/module-ecs.md) | Entity-Component-System mit Massen-Operationen für heiße Schleifen |

**Physik und Mathematik**

| Modul | Wofür |
|---|---|
| [`physics`](docs/module-physics.md) | reine Kollisionsmathematik: Rechteck/Kreis/Strahl/Strecke/Polygon, kein Zustand |
| [`physics2d`](docs/module-physics2d.md) | **echte** 2D-Starrkörper (Rapier2D): Schwerkraft, Stapeln, Werfen, Rollen — [Demo](examples/112_physics2d.dh) |
| [`physics3d`](docs/module-physics3d.md) | dasselbe in 3D (Rapier3D) — [Demo](examples/107_physics3d.dh) |
| [`vec2`](docs/module-vec2.md) | 2D-Vektor mit überladenen Operatoren, unveränderlich |
| [`m3d`](docs/module-m3d.md) | VEC3/VEC4/QUAT/MAT4, Quaternionen, Matrizen; GPU-Instancing über `MODEL_INSTANCED` |

**Grafik und Klang**

| Modul | Wofür |
|---|---|
| `g3d` | 3D: Kamera, Modelle (OBJ/GLTF), Skelett-Animation, PBR, HDR-IBL, Schatten, Normal-Maps, Picking — siehe [Grafik-Built-ins](docs/builtins-grafik.md) |
| [`particles`](docs/module-particles.md) | Partikel-Emitter mit Schwerkraft, Farbverlauf über die Lebenszeit, fünf Zeichenarten |
| [`imgfx`](docs/module-imgfx.md) | Bilder skalieren, drehen, spiegeln, einfärben — auch kantentreu für Pixelgrafik |
| SVG | `LOADIMAGE("logo.svg")`, `IMAGE_FROM_SVG` — in jeder Größe gezeichnet, wird ein SVG neu gerastert und bleibt scharf; auch Schriften werden in der Größe gebacken, in der sie erscheinen — siehe [Grafik-Builtins](docs/builtins-grafik.md) |
| [`g3d`](docs/module-g3d.md) | 3D: Kamera, Grundkörper, Modelle, Skelett-Animation, Licht, Schatten, PBR |
| [`audio`](docs/module-audio.md) | auf **Kira**: Kanäle, Busse, Echtzeit-Effekte (Filter/Hall/Echo/Verzerrer/Kompressor/EQ), Synthese, Sampler, `.mod`/`.xm`-Wiedergabe, Musik anspringen (`AUDIO_MUSIC_SEEK`), räumliches Audio, taktgenaue Uhr. [Modulatoren](docs/module-audio-modulatoren.md) laufen auf dem Audio-Thread weiter, auch wenn die Bildrate einbricht Einen Klang **anschauen und sichern**: `AUDIO_SOUND_WAVE` (Kurve zum Zeichnen) und `AUDIO_SAVE_WAV`. **Sprechen**: `SPEAK` lässt die Systemstimme jeden Text sagen — als Klang auf dem Bus `speech`, mit Warteschlange, `SPEAK_SOUND` für räumliche Stimmen und WAV; läuft ein Bildschirmleser, spricht der. |

**Oberfläche**

| Modul | Wofür |
|---|---|
| [`gui`](docs/module-gui.md) | 34 Widget-Arten mit bleibendem Zustand — darunter eine **professionelle Tabelle** (sortieren, filtern, feste und umsortierbare Spalten, Zellen bearbeiten). Plastische Glas-Themen, Kippschalter, Drehregler, 9-Slice-Skins. **Vollstaendig ohne Maus bedienbar** (TAB durch alle Widgets, Fokus-Ring), **`GUI_SCALE`** fuer hochaufloesende Bildschirme und modale Dialoge im eigenen Thema. [Alle Widgets](examples/156_gui_alle_widgets.dh) · [Tastatur/Massstab/Dialog](examples/182_gui_tastatur_massstab.dh) · [Tabelle](examples/157_gui_tabelle.dh) · [an SQLite](examples/158_gui_tabelle_sqlite.dh) Das mehrzeilige Textfeld ist ein **Code-Feld**: Syntax-Einfaerbung ueber `SYNTAX_SPANS`, Zeilennummern, aktive Zeile, Tabulator. Eigene Schrift fuer die ganze Oberflaeche (`SETFONT`); bei grossen Dateien faerbt `GUI_TEXTAREA_VIEW` nur den sichtbaren Ausschnitt (30.000 Zeilen: 272 ms -> 2,1 ms je Anschlag). Dazu **Farbwaehler** und **Datumswaehler**. |
| [`ui`](docs/module-ui.md) | dasselbe als Immediate-Mode: kein Aufbau, alles pro Bild neu gezeichnet |
| [`chart`](docs/module-chart.md) | sechs Diagrammarten (Kuchen, Balken, Linie, Tacho, Leiste, LED-Kette), vier Themen, Maus-Interaktion — [Demo](examples/154_chart.dh) |

**Daten**

| Modul | Wofür |
|---|---|
| [`json`](docs/module-json.md) | JSON lesen/schreiben, Pfad-Zugriff (`"user.name"`, `"items.0"`) |
| [`db`](docs/module-db.md) | SQLite, PostgreSQL und MySQL mit `?`-Platzhaltern und Transaktionen -- `DB_OPEN` entscheidet am Ziel |
| [`regex`](docs/module-regex.md) | Muster suchen, ersetzen, trennen |
| [`tiled`](docs/module-tiled.md) | Karten aus dem Tiled-Editor laden, inklusive Objekte und Eigenschaften |
| [`tile_collide`](docs/module-tile-collide.md) | Kasten-gegen-Kachelkarte, achsenweise — klassische Plattformer-Physik |
| [`cloud`](docs/module-cloud.md) | Spielstand und Bestenliste gegen den mitgelieferten Server [`cloudserver/`](cloudserver/README.md) |
| [`ini`](docs/module-ini.md) | Einstellungsdateien, die ein Mensch bearbeiten kann — gelesen wird eine `MAP` |
| [`xml`](docs/module-xml.md) | XML aus fremden Systemen lesen, mit Pfad-Navigation |
| [`geld`](docs/module-geld.md) | ein Betrag als eigener Wert: exakt, nicht mit Zahlen vermischbar, teilt ohne Cent-Schwund |
| [`zeit`](docs/module-zeit.md) | Rechnen mit Datum und Uhrzeit: Abstände, Wochentage, Kalenderwochen, Zeitzonen, Formate |

**Etwas abgeben**

| Modul | Wofür |
|---|---|
| [`pdf`](docs/module-pdf.md) | druckfertige Seiten: Rechnung, Lieferschein, Bericht, Etikett — in Millimeter gesetzt, Schriften eingebettet, Unicode |
| [`xlsx`](docs/module-xlsx.md) | Auswertungen als Excel-Mappe: mehrere Blätter, fette Kopfzeile, Zahlen- und Datumsformate |
| [`smtp`](docs/module-smtp.md) | die Auswertung per E-Mail rausschicken: Text und HTML, Anhänge, STARTTLS/TLS |

**Netz, Hardware, Basteln**

| Modul | Wofür |
|---|---|
| [`net`](docs/module-net.md) | TCP und UDP, von Haus aus nicht blockierend — friert den Spielablauf nicht ein |
| [`html`](docs/module-html.md) | HTTP GET/POST, Downloads im Hintergrund mit Fortschritt, HTML auslesen |
| [`httpd`](docs/module-httpd.md) | die andere Richtung: ein kleiner Webserver im Takt der Hauptschleife — Bedienoberfläche im Heimnetz |
| [`mqtt`](docs/module-mqtt.md) | das Pub/Sub-Protokoll der IoT-Welt — der Weg zum ESP32 **über WLAN**; QoS 0/1, TLS (`mqtts://`) |
| [`websocket`](docs/module-websocket.md), [`osc`](docs/module-osc.md), [`mdns`](docs/module-mdns.md) | WebSocket-Client und -Server, Open Sound Control (TouchOSC, Pure Data) und Geräte als `esp32.local` finden -- oder das eigene Programm dort ankündigen |
| [`modbus`](docs/module-modbus.md) | Modbus TCP und RTU (RS-485, oder RTU über das Netz): Stromzähler, Wechselrichter, Heizungsregler, SPS |
| [`hotplug`](docs/module-hotplug.md) | erfahren, wenn ein serieller Anschluss, ein MIDI-Gerät oder ein USB-HID-Gerät angesteckt oder abgezogen wird |
| [`firmata`](docs/module-firmata.md) | Arduino-/ESP32-Pins, Servos, I2C-Geräte und Schrittmotoren direkt steuern, über USB oder WLAN (`tcp:host:port`), ohne eigenen Sketch |
| [`gpio`, `i2c`, `spi`](docs/module-pins.md) | die Pins des Raspberry Pi selbst (und jedes Linux-Boards): GPIO mit Flanken-Ereignissen, I2C-Sensoren, SPI-Bausteine -- über die Schnittstellen des Kernels, darum auf Pi 3, 4 und 5 |
| [Mikrofon](docs/module-mikrofon.md) (`MIC_*`) | Pegel, Tonhöhe, Spektrum und Aufnahme vom Eingang des Rechners -- ein Stimmgerät oder ein Spiel, das man mit der Stimme steuert |
| [`webcam`](docs/module-webcam.md) | Bilder einer Kamera in ein `IMAGE` (V4L2, Media Foundation, AVFoundation) -- ein Spiegel, ein Bewegungsmelder, eine Fotobox |
| [`serial`](docs/module-serial.md) | rohe COM-Verbindung für eigene Protokolle, sagt, welches Board an welchem Port hängt — und in der IDE ein **serieller Monitor mit Kurve** (Alt+4) |
| [`usb`](docs/module-usb.md) | USB-HID: Bastelboards, Programmieradapter, eigene Controller |
| [`midi`](docs/module-midi.md) | Noten von einem angeschlossenen Instrument lesen und welche hinausschicken; der MIDI-Uhr folgen oder sie senden; `.mid`-Dateien lesen, schreiben und abspielen |
| [`bt`](docs/module-bt.md) | Bluetooth Low Energy: scannen, verbinden, Charakteristiken lesen/schreiben, Meldungen empfangen |
| [`wifi`](docs/module-wifi.md) | Netze suchen, verbinden, Signalstärke |

Ein fertiges Sketch-Grundgerüst fürs Board liegt in **[esp32/](esp32/README.md)**.

### Tracker

Der mehrspurige Musik-Editor [`examples/190_tracker.dh`](docs/tracker.md) —
ein Tracker in der Tradition von ProTracker und FastTracker, geschrieben in
Drachenhauch selbst.

| | |
|---|---|
| Spuren | Patterns mit 1–64 Reihen über 4–32 Kanäle, der letzte ist der Schlagzeug-Kanal; eine Reihenfolge (Order) daraus |
| Instrumente | 18 fertige mit Hüllkurve, Vibrato und Detune, alle änderbar; je Note ein eigenes Instrument möglich |
| Bearbeiten | je Note Lautstärke, Portamento und Effekt; Blockauswahl mit Kopieren, Transponieren, Interpolieren; Stumm/Solo und Mixer-Regler je Kanal; Rückgängig über den ganzen Song |
| Wiedergabe | auf einer Audio-Uhr, nicht bildgetrieben — Sechzehntel bleiben im Takt, auch wenn die Bildrate schwankt |
| Ausgabe | Song-JSON (dasselbe wie das der früheren Qt-Fassung), WAV mit Stereo und Amiga-Panning, DH-Code als eigenständiger Abspieler |

### Web-Playground

`dhrt` läuft als WebAssembly im Browser — nicht als abgespeckte Fassung,
sondern als dieselbe Runtime. Quelle ins Textfeld tippen, starten, fertig.
Ausführlich in [docs/web-playground.md](docs/web-playground.md).

| Was im Browser läuft | Wie |
|---|---|
| Übersetzen | dhrt kompiliert die Quelle **selbst im Browser** — kein Pyodide, kein Server |
| Konsole und Grafik | beides gleichzeitig; der Zeichen-Ablauf gibt pro Bild ab (ASYNCIFY), damit `WHILE … FLIP() … WEND` den Reiter nicht einfriert |
| Ton | ein eigenes Kira-Backend schiebt den fertigen Mix in OpenAL-Puffer, die emscripten auf WebAudio abbildet; die Warteschlange taktet sich von selbst in Echtzeit. Browser lassen Klang erst nach dem ersten Klick zu |
| 3D | WebGL 2 — dessen GLSL ES 3.00 ist bis auf den Kopf identisch zum Desktop-GLSL. PBR, HDR-IBL, Skybox, Schatten, Instancing und Post-Effekte sind im Browser nachgewiesen |
| Dateien | ein `assets/`-Ordner neben der `.dh` kommt als `dhrt.data` mit — Bilder, Schriften und Musik liegen unter denselben Pfaden wie auf dem Desktop |
| Teilbare Links | die Quelle steckt im URL-Anker: Link öffnen heißt sehen **und** starten |

Gebaut wird mit `rust/build_wasm.py`, das Gerüst liegt in `web/`.

## Beispiele

`examples/` enthält über 200 Beispiele und eine Reihe Benchmarks, von "Hallo Welt" bis zum kompletten Mini-Spiel:

| Datei | Zeigt |
|---|---|
| `01_hello.dh` … `09_shapes.dh` | Sprach-Grundlagen |
| `10_pong.dh`, `22_tetris.dh`, `23_platformer.dh` | komplette Spiele |
| `24_json.dh` … `33_ui.dh` | jedes Modul mit Demo |
| `32_coinquest.dh` | Mini-Spiel mit Modulen + SELECT CASE |
| `49_pong_scene.dh` | Pong, strukturiert mit `scene` + `save` (Highscore) |
| `50_enum.dh` | ENUM in Compact- und Block-Form |
| `51_astar.dh` | A*-Pathfinding mit ASCII-Render |
| `52_named_args.dh` | Named Arguments in SUB/FUNCTION/NEW und eingebauten Befehlen |
| `73_ecs_bullets.dh` | ECS mit pro-Entity-Loop (klassisches Pattern) |
| `75_preloader.dh` | `LOAD_ASSETS` — alle Bilder/Sounds aus einem Manifest |
| `76_layers_atlas.dh` | Z-Layer + Sprite-Atlas: 600 Tiles aus einem Atlas, in Z-Reihenfolge zusammengesetzt |
| `77_tiled_platformer.dh` | **Mini-Platformer**: Tiled-Level + Atlas + Tile-Kollision + Z-Layer + Input-Mapping |
| `98_coroutines.dh` | **Coroutines/YIELD**: Generatoren, `FOR EACH`-Drain, send/return-Dialog, `CORO_RESULT`, Methoden-Coroutine |
| `154_chart.dh` | **Diagramme**: alle sechs Arten, Themen, Maus-Interaktion |
| `svg_zoom.dh`, `svg_gui.dh`, `svg_datei/main.dh` | **SVG** — neben einer Punkte-Kopie vergrößert, als Sinnbild und Bild in der gui, aus einer Datei im ziehbaren Fenster; dazu das Studio-Projekt `svg_studio/` |
| `156_gui_alle_widgets.dh` | **22 GUI-Widgets** in einer Vollbild-Anwendung, jedes mit echter Aufgabe |
| `222_gui_gesamtschau.dh` | **die gui in einem Rundgang**: zehn Stationen über bewegtem Hintergrund -- Glas, Animationen aus der Stildatei, Farb-Emoji, eine Tabelle mit einer Million Zeilen, Stildatei live, rechts nach links, sparsamer Leerlauf und die eingebaute Prüfung der Barrierefreiheit |
| [Glutfaden](https://github.com/HasoSchno70/Glutfaden) | **Glutfaden** — der Kreuzstich-Editor PySticky in Drachenhauch, mit GTK 3 über fremde Bibliotheken: Teil- und Rückstiche, Ebenen, Bildimport, PDF/HTML/OXS-Export, Drucken (seit 2026-11 ein eigenes Repo) |
| [Funkenflug](https://github.com/HasoSchno70/Funkenflug) | **Funkenflug** — ein Schaltplan-Editor mit GTK 3: Hierarchie und Busse, ERC, Netzliste/SPICE, Simulation mit ngspice, Lochraster-Platine mit Gerber und 3D-Ansicht, KiCad-Import (eigenes Repo) |
| [Kühlschrank](https://github.com/HasoSchno70/Kuehlschrank-Drachenhauch) | **Kühlschrank-Verwaltung** — ein Projekt im Drachenhauch Studio mit 13 Fenstern, SQLite, Berichten, Diagrammen und Barcode-Abfrage (eigenes Repo) |
| `nachtflug/main.dh` | **Nachtflug** — eine Demo: drei Minuten Uplifting Trance in Stereo (Supersaw, Klavier, Chor aus Formanten, Trance-Gate, eine Stimme aus der Sprachausgabe), ganz synthetisiert, auf einer Audio-Uhr; dazu Ozean mit Polarlicht, Tiefflug, Lichttunnel und Sternennebel aus Fragment-Shadern und eine Galaxie aus 2.600 Lichtspuren |
| `lichterglanz/main.dh` | **Lichterglanz** — eine Weihnachtsdemo: der Adventskranz führt durch vier Kapitel (ein verschneites Fachwerkdorf, ein Weihnachtsmarkt mit einem Karussell auf der Audio-Uhr, ein Winterwald, in dem Eisblumen mit der Melodie wachsen, ein Schlittenflug vor dem Mond) zum Heiligabend, an dem sich der Baum Ton für Ton zu „Stille Nacht“ schmückt; festlich-elektronische Musik um das Motiv aus „Carol of the Bells“, echte sechsarmige Schneekristalle und Schnee, der unten liegen bleibt |
| `tiefenlicht/main.dh` | **Tiefenlicht** — eine Demo: viereinhalb Minuten Trance zum Träumen, jeder Abtastwert gerechnet von einem Synthesizer in Drachenhauch (Supersaws, Formantchor, Klavier, Walgesang, Hall, Kompressor), in acht Aufträgen nebeneinander; dazu eine Reise vom Mondmeer hinab zu Quallen, ein Schwarm aus 5.000 Fischen, der zum Wal wird, und der Wal, der in die Sterne springt |
| `sandklang/main.dh` | **Sandklang** — eine Demo für Kopfhörer: viereinhalb Minuten Techno, drei Stimmen kreisen um den Kopf (Laufzeit, Kopfschatten und Doppler gerechnet), und die drei Lichter im Bild sind genau dort, wo man sie hört; dazu Dünen, eine Schlucht, ein Uhrwerk, 60.000 Sandkörner, die auf einer schwingenden Platte Figuren legen, ein Kristall, ein Dom und ein Feld aus Porzellan |
| `chip8/main.dh` | **CHIP-8-Emulator** — alle 35 Befehle, Assembler und ein eigenes Spiel, Tastenfeld nach Lage, Nachleuchten gegen das Flackern |
| `bastelzentrale/main.dh` | **Bastelzentrale** — ein Leitstand für Bastler: seriell mit Kurve, Arduino über Firmata, MQTT, Modbus, Mikrofon und MIDI-Uhr, Kamera mit Bewegungsmelder, Pins des Raspberry Pi; jeder Bereich läuft ohne Gerät mit einer Demo, dazu eine Seite für das Handy (WebSocket, mDNS) und OSC |
| `karten/main.dh` | **Landkarte** — OpenStreetMap-Kacheln im Hintergrund geladen und auf der Platte gemerkt, Ortssuche, GPX-Spur mit Höhenprofil, Marker, als Bild oder PDF sichern, drucken |
| `texteditor/main.dh` | **Texteditor** — Reiter, Suchen und Ersetzen, Kodierung und Zeilenenden bleiben beim Speichern |
| `fotos/main.dh` | **Fotobetrachter mit GTK 3** — Übersicht, Einzelansicht, Drehen nach den Kameradaten, Diaschau |
| `200_gui_akkordeon_assistent.dh` | **Akkordeon, Assistent, Baumtabelle** — eine kleine Projektablage: Einstellungen in aufklappbaren Abschnitten, Ordner und Dateien als Baum mit Spalten, neue Einträge über einen Assistenten mit Pflichtfeldern |
| `196_rechnung_fenster.dh` | **Ein zweites OS-Fenster** — Kind der Rechnungsverwaltung: eigener `dhrt`, verbunden über `WINDOW_OPEN`/`PARENT_SEND` |
| `196_rechnungen.dh` | **Rechnungen** — der sechste Pilot: eine Geschäftsanwendung (Kunden, Artikel, Rechnungen mit Positionen, SQLite, PDF, CSV, Rückfrage bei ungesicherten Änderungen) |
| `195_gui_feinschliff.dh` | **gui-Feinschliff** — senkrechter Schieber, unbestimmter Fortschritt, Bildmodi, Baumsymbole, rollendes Panel, Ziehen zwischen Listen |
| `194_gui_layout.dh` | **Layout im gui-Modul** — Größe nach Inhalt, Zeile/Spalte/Raster mit Gewichten, geschachtelt, fließt mit dem Fenster |
| `193_gui_dialoge.dh` | **Dialoge im gui-Modul** — eigene Knopfsätze, Frage mit Eingabefeld, eigene Fenster modal |
| `192_gui_listen.dh` | **Listen im gui-Modul** — Einträge einzeln, Sinnbilder, Kästchen, Mehrfachauswahl, Doppelklick |
| `191_gui_formular.dh` | **Text und Formular im gui-Modul** — umbrechende Beschriftung, Ausrichtung, Passwort-, Zahlen- und Nur-Lesen-Feld, Enter/ESC als Standard- und Abbrechen-Knopf |
| `190_tracker.dh` | **der Tracker, geschrieben IN Drachenhauch** — Patterns, Reihenfolge, 18 Instrumente, Effekte je Note, Wiedergabe auf einer Audio-Uhr, dasselbe JSON wie `dhtracker`, WAV-Mischung und DH-Code |
| `189_sprite_editor.dh` | **der Sprite-Editor, geschrieben IN Drachenhauch** — zwoelf Werkzeuge, Ebenen, Einzelbilder, Zwiebelhaut, Spiegeln und Vierteldrehen, Streifen- und Atlas-Ausgabe |
| `188_bild_erzeugen.dh` | **ein Bild herstellen statt nur anzeigen** — Malprogramm mit durchsichtigen Ebenen, Radierer und PNG-Export |
| `187_tilemap_editor.dh` | **der Tilemap-Editor, geschrieben IN Drachenhauch** — sechs Werkzeuge, Auswahl mit Zwischenablage, Rueckgaengig, Ebenen (mit Umsortieren), Objekt-Ebenen, mehrere Tilesets, echtes Tiled-JSON |
| `186_farbe_und_datum.dh` | **Farbwaehler und Datumswaehler** — zwei neue Widget-Arten, beide ohne Maus bedienbar |
| `185_partikel_editor.dh` | **der Partikel-Editor, geschrieben IN Drachenhauch** — 17 Regler, echte Vorschau, DH-Code-Export, Rueckgaengig/Wiederholen |
| `184_codefeld.dh` | **das TEXTAREA als Code-Feld** — Syntax-Einfaerbung, Zeilennummern, aktive Zeile, Tabulator |
| `183_sfx_generator.dh` | **der SFX-Generator, geschrieben IN Drachenhauch** — 16 Regler, Wellenform-Anzeige, WAV-Export, Rueckgaengig/Wiederholen; das Gegenstueck zum Qt-Werkzeug `dhsfx` |
| `182_gui_tastatur_massstab.dh` | **Bedienung ohne Maus**, `GUI_SCALE` fuer HiDPI und ein modaler Dialog im eigenen Thema |
| `157_gui_tabelle.dh`, `158_gui_tabelle_sqlite.dh` | **professionelle Tabelle** — sortieren, filtern, Zellen bearbeiten; die zweite an einer echten SQLite-Datenbank |
| `159_esp32_bruecke.dh` | **ESP32 anbinden** — Messwerte empfangen, Befehle zurückschicken (Sketch in [esp32/](esp32/)) |
| `160_musik_seek.dh` | **Musik anspringen** (`AUDIO_MUSIC_SEEK`) — klickbarer Fortschrittsbalken, ±10 s, und der Vorlauf, den ein Sprung erst leerspielt |
| `161_werkzeug.dh` | **Ein Werkzeug statt eines Spiels** — Kommandozeilenargumente, Meldungen nach stderr, Rückgabewert; zählt Zeilen/Wörter/Zeichen wie `wc` |
| `162_binaerdatei.dh` | **Binärdaten lesen** (`BUFFER`) — Breite/Höhe und Blockliste aus einer echten PNG-Datei, ohne Bildbibliothek; dazu ein eigenes Dateiformat schreiben und einlesen |
| `163_rest_api.dh` | **REST-Schnittstelle bedienen** (`HTTP_REQUEST`) — Token in der Kopfzeile, PUT/DELETE, JSON, und eine Bild-Antwort als rohe Bytes |
| `164_signatur.dh` | **Signaturen und Tokens** (`HMAC_SHA256$`, `RANDOM_BYTES`) — einen Webhook prüfen, einen Schlüssel würfeln, eine Datei-Prüfsumme nachrechnen |
| `165_pruefen.dh` | **Ein Programm, das sich selbst prüft** (`ASSERT_EQ`) — Sammel-Modus, Bilanz und ein Rückgabewert, den ein Skript auswerten kann |
| `166_aufraeumen.dh` | **Aufräumen und entscheiden** (`FINALLY`, `ERROR_CODE$`) — eine Datei, die auf jeden Fall geschlossen wird; ein `CATCH`, das am Code entscheidet statt am Meldungstext |
| `167_vererbung.dh` | **Vererbung ohne Wiederholung** (`SUPER`, `ABSTRACT`) — eine Basisklasse rechnet mit Methoden, die erst ihre Unterklassen schreiben |
| `227_schnittstellen.dh` | **Schnittstellen** (`INTERFACE`, `IMPLEMENTS`) — Werkzeuge und Dinge eines Malprogramms sagen dieselben Verträge zu, ohne gemeinsame Elternklasse |
| `168_hintergrund.dh` | **Arbeiten lassen ohne stehenzubleiben** (`DB_QUERY_START`, `SHELL_START`) — große Abfrage und Kindprozess laufen, die Hauptschleife dreht sich weiter |
| `181_midi.dh` | **MIDI-Klaviatur** — was auf einem angeschlossenen Keyboard gespielt wird, leuchtet auf; ein Mausklick schickt die Note zurück an den Synthesizer |
| `bench_ecs_movement_v2.dh` | ECS-Bulk-API (`ECS_INTEGRATE_FLOAT`) — 40× schneller als pro-Entity-Loop |
| `bench_ecs_systems.dh` | Bullet-Hell-Pattern mit 8 Bulk-Systemen pro Frame |

## Architektur

Pipeline: **Source → Preprocessor → Lexer → Parser → Compiler → VM**, heiße Funktionen und Schleifen übersetzt die VM beim Laufen in Maschinencode (Cranelift, `DHRT_JIT=aus` schaltet ab) — **alles in `dhrt`** (Rust). `dhrt run datei.dh` ist ein eigenständiger End-to-End-Lauf ohne Python. Korrektheit sichern die **Prüfsammlungen** (`tests/pruef/*.dhtest`, je Fall ein eigener `dhrt run`) + Rust-`#[test]`s.

**Eine Runtime: `dhrt`** (`rust/drachenhauch_runtime/`, Rust mit raylib und Kira). Was sie abdeckt:

| Bereich | Umfang |
|---|---|
| Sprache | Skalare, Strings, Arrays, Maps, Tupel, OOP (Klassen/Methoden/Properties/Operatoren), Slicing, Comprehensions, `TRY`/`THROW` und alle puren Built-ins |
| Coroutinen | `YIELD` über einen Frame-Schnappschuss statt Threads — sicher auf raylibs Hauptthread, von Bauart her vorhersagbar, auch in der eigenständigen `.exe` ([Demo](examples/98_coroutines.dh)) |
| 2D | Primitive, Text, Bilder, Eingabe; Z-Ebenen, Sprite-Atlas, Render-Ziele, Mischmodi, prozedurale Texturen |
| 3D | Kamera + Grundkörper ([Demo](examples/82_3d_intro.dh)), Modelle in OBJ/GLTF, prozedurale Netze bis zum Höhenfeld-Gelände, **Skelett-Animation** geriggter GLTF/IQM ([Demo](examples/108_skeletal_anim.dh)), Billboards, Strahl-Treffer und Maus-Auswahl — auch auf echter Fläche statt nur Hüllkörper ([Demo](examples/151_picking_flaechen.dh)) |
| Beleuchtung | physikalisch (Cook-Torrance), bis 4 Lichter, `MODEL_PBR` für Metall und Rauheit ([Demo](examples/95_pbr.dh)); Eigenleuchten ([Demo](examples/110_emissive_glow.dh)), Schlagschatten mit PCF ([Demo](examples/93_shadows.dh)), Normal-Maps ([Demo](examples/94_normalmap.dh)), Tiefennebel ([Demo](examples/92_fog.dh)) und Umgebungslicht — analytisch ([Demo](examples/96_ibl.dh)) wie als echte HDR-Cubemap ([Demo](examples/99_ibl_hdr.dh)) |
| Klang | **Kira** auf eigenem Audio-Thread (löste 2026-06-13 raylibs Audio ab): Klänge, Musik, `.mod`/`.xm` über einen reinen Rust-Abspieler |
| Oberfläche | `gui` mit 34 Widget-Arten (bleibender Zustand, Themen, Ziehen, Z-Reihenfolge, Fokus, FUNCREF-Rückrufe) und `ui` im Immediate-Mode |
| Bild und Ablauf | Spielschleife (`DELTA`/`FPS`/`SETFPS`), GPU-Shader und Nachbearbeitung (`SHADER_LOAD`/`POSTFX`), TTF-Schriften ([Demo](examples/87_ttf_fonts.dh)), Gamepad |
| Eingabe aufzeichnen | `AUTOMATION_RECORD`/`PLAY` für Demo-Modus, nachspielbare Fehlerberichte und automatische Spieltests ([Doku](docs/automation.md), [Demo](examples/153_automation.dh)) |
| Module | **alle** — auch die früher Python-eigenen: `regex`, `tiled`, `tile_collide`, `controller`, das erweiterte `audio`; dazu per Feature `db` (rusqlite), `net`, `mqtt`, `html` (ureq) und die Hardware-Seite `serial`, `firmata`, `usb`, `wifi`, `bt` |
| Ausliefern | `dhrt --export datei.dh` (oder Strg+F6 in der IDE) bündelt Bytecode + `assets/` zu einer eigenständigen `.exe`, mit der kleinsten Laufzeit, die alle Befehle des Programms hat (16 MB ohne Fenster, 35 MB für ein Spiel; `--voll` für die volle) |

Python braucht nur noch das Bauskript. Die schweren Module kommen mit
`build_runtime.py --hardware` bzw. `--full` dazu — **ein Bau ohne diese Schalter
lässt sie wieder weg**, was der häufigste Grund dafür ist, dass ein Hardware-Beispiel
plötzlich nicht mehr läuft. Ein Schaustück, das fast alles davon gleichzeitig zeigt:
[examples/97_pbr_reactor.dh](examples/97_pbr_reactor.dh) — ein tonreaktiver Ring aus
Chrom-Kugeln mit IBL, Schatten, Bloom und Stereo-Techno. Plan und Stand in
[docs/rust-runtime.md](docs/rust-runtime.md).

`dhrt run datei.dh` wechselt ins Verzeichnis der Datei, damit relative `IMPORT`- und Asset-Pfade stimmen. Debug-Einstiege: `dhrt --tokens`/`--ast`/`--preprocess`/`--runsrc`. Die **Spielwiese im Browser** ist dieselbe Runtime als WebAssembly: `rust/build_wasm.py datei.dh` erzeugt `web/dhrt.{js,wasm}`, die Zeichenschleife gibt jedes Bild ab (ASYNCIFY), und teilbare Links packen die Quelle in den URL-Hash.

Eine Führung durch den Quelltext für Mitwirkende steht in [docs/architektur.md](docs/architektur.md), die verbindlichen Regeln in [CLAUDE.md](CLAUDE.md), wie es dazu kam in [geschichte/](geschichte/).

## Tests

```
rust/drachenhauch_runtime/target/release/dhrt test tests/pruef
```

Geprüft wird in **Prüfsammlungen** (`tests/pruef/*.dhtest`, Format in [docs/werkzeuge.md](docs/werkzeuge.md)): je Fall ein Programm und seine erwartete Ausgabe, dazu Bildproben, WAV-Proben, Beilagen, echte Tasten- und Mausaufnahmen für die Werkzeuge und die IDE. Jeder Fall läuft als eigener `dhrt`-Prozess; ohne Fenster oder Ton überspringt sich, was sie braucht. Dazu Rust-`#[test]`s (`cargo test` in `rust/drachenhauch_runtime`).

Die **CI** baut `dhrt` bei jedem Push selbst und fährt die Sammlungen auf Windows (mit Grafik), Linux und macOS (ohne Grafik); dazu prüft ein `cargo check` auf allen drei Systemen, dass der Rust-Kern plattformunabhängig kompiliert. Bis 2026-09-20 lief das Ganze über pytest — die Python-Tests sind mit dem Python-Teil gelöscht, was sie Bleibendes prüften, steht seither in Sammlungen.

## Lizenz

Drachenhauch steht wahlweise unter der

- [MIT-Lizenz](LICENSE-MIT) oder der
- [Apache-Lizenz, Version 2.0](LICENSE-APACHE)

— du suchst dir eine aus. Programme und Spiele, die du mit Drachenhauch schreibst, gehören dir: du darfst sie weitergeben und verkaufen, samt der eingebauten Laufzeit `dhrt`. Bestandteile anderer Hersteller behalten ihre eigenen Lizenzen (Rust-Crates: `installer/lizenzen.dh` sammelt sie; Assets der Beispiele: [examples/ASSET-CREDITS.md](examples/ASSET-CREDITS.md); Schriften, Vorspann und Logo von Laufzeit und IDE: [daten/HERKUNFT.md](daten/HERKUNFT.md)).
