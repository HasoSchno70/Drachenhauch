# Drachenhauch 2026.61

*Die Notizen zu dieser Fassung. Drachenhauch öffnet sich nach außen: Die
Sprache hat Schnittstellen, VS Code bekommt einen Debugger, KI-Assistenten
einen Leitfaden und einen eigenen Server, und wer mitarbeiten will, eine
Führung auf Englisch. Dazu SVG und Schrift, die in jeder Größe scharf
bleibt, und rund zwanzig Befehle für Dateien, Papierkorb, Laufwerke und
Prozesse.*

## Was sich für bestehende Programme ändert

* **`RANDOMIZE` mit gerader Saat liefert eine andere Folge.** Bisher
  machte `RANDOMIZE` jede Saat ungerade, darum lieferten `RANDOMIZE(102)`
  und `RANDOMIZE(103)` dieselben Zahlen. Jetzt geht die Saat unverändert
  ein: ungerade Saaten liefern dieselbe Folge wie bisher, gerade eine neue.
  Wer mit einer festen, geraden Saat ein Level oder eine Prüfung
  nachbaut, bekommt andere Zahlen.
* **`DIR_LIST` rekursiv: gesperrte Ordner und Links.** Ein Unterordner, den
  man nicht lesen darf, bricht die Liste nicht mehr ab, er fehlt nur darin;
  ein Fehler ist nur noch ein gesperrter Ordner ganz oben. Links und
  Junctions werden nicht mehr betreten (unter Windows lief man sonst im
  Kreis, etwa über „Application Data“). Ein Link auf eine Datei zählt als
  Datei. Das gilt auch für `DIR_LIST_REC`.
* **`GUI_CHANGED` an Tabellen meldet jede Änderung einer Zelle** durch die
  Bedienung: das Häkchen per Klick oder Leertaste, Entf auf einem Bereich
  und das Ende einer Bearbeitung mit neuem Wert. Bisher blieb etwa der
  zweite Klick auf das Häkchen derselben Zeile stumm. Wer `GUI_CHANGED`
  einer Tabelle nur als „neue Zeile gewählt“ gelesen hat, bekommt jetzt
  mehr Meldungen.
* **Exportierte Fensterprogramme haben unter Windows kein Konsolenfenster
  mehr.** `dhrt --export` legt das fest: Ein Programm mit `SCREEN`, gui, ui,
  g3d, Tray oder `WINDOW_OPEN` wird ein Fensterprogramm, alles andere ein
  Konsolenprogramm. Was so ein Fensterprogramm mit `PRINT` ausgibt, sieht
  man darum nicht mehr; `--konsole` (`--console`) holt das Fenster zurück,
  `--fenster` (`--window`) erzwingt das Gegenteil.
* **Schrift sieht beim Verkleinern anders aus, schärfer.** Bisher wurde
  eine Schrift in ihrer Ladegröße gebacken und für jede andere Größe
  skaliert; jetzt werden die Zeichen in der Größe nachgebacken, in der sie
  erscheinen, und auf ganze Pixel gesetzt. `TEXT_WIDTH` und alle Layouts
  bleiben gleich, einzelne Punkte eines Bildschirmfotos nicht.
  `DHRT_NO_SHARP_TEXT=1` schaltet zurück.
* **HTTP: Meldungen bei Netzfehlern.** Die `HTTP_*`-Befehle laufen über
  ureq 3 statt ureq 2. Was ureq zu einem Fehler sagt (englisch, nach der
  URL), hat darum einen anderen Wortlaut; unverändert bleiben der Befehl
  vorn, die URL und die Hinweise „keine Verbindung: …“ und „keine Antwort
  in der Zeitgrenze (HTTP_TIMEOUT)“. Eine URL ohne `http://` oder
  `https://` meldet jetzt `ungueltige URL '…' -- erwartet eine Adresse mit
  http:// oder https://` statt `Bad URL: failed to parse URL: …`. Wer den
  Text einer solchen Meldung vergleicht, prüft besser mit `INSTR` auf den
  Hinweis.

## Neu in dieser Fassung

**Schnittstellen: `INTERFACE` und `IMPLEMENTS`**
([Handbuch](../sprache.md#schnittstellen-interface-und-implements)) -- Eine
Schnittstelle nennt Methoden ohne Rumpf, eine Klasse sagt mit
`IMPLEMENTS` zu, sie zu haben; der Compiler prüft jede Zusage in genau der
Form (Parameter, BYREF, Rückgabe). Eine Variable vom Typ der Schnittstelle
nimmt jedes Objekt, das sie zusagt, `x IS Schnittstelle` fragt danach.
Beide Wörter sind keine Schlüsselwörter: eine `SUB interface` oder eine
Variable `implements` bleibt erlaubt. Beispiel
`examples/227_schnittstellen.dh`.

**Debugger für Editoren: `dhrt dap`**
([Handbuch](../werkzeuge.md#dhrt-dap--debugger-für-editoren)) -- das Debug
Adapter Protocol: Haltepunkte mit Bedingung, Trefferzahl und Logpunkt,
Schritte, Stapel, Variablen, Ausdrücke und Setzen im Halt. VS Code,
Neovim, Zed und die JetBrains-IDEs können Drachenhauch damit debuggen.

**VS-Code-Erweiterung, fertig für den Marketplace**
([Handbuch](../lsp.md#vs-code-erweiterung-vscode-drachenhauch)) -- Sie
findet `dhrt` selbst (Einstellung, PATH, Ordner des Installers), führt die
Datei aus (Strg+F5), debuggt mit F5 über `dhrt dap` und meldet `dhrt mcp`
bei VS Code an. Sie erscheint mit eigener Nummer (2.1.0) im Visual Studio
Marketplace und bei Open VSX; Debugger und MCP brauchen diese Fassung.

**Für KI-Assistenten: `dhrt ki` und `dhrt mcp`**
([Leitfaden](../ki.md), [Handbuch](../werkzeuge.md#dhrt-mcp--server-für-ki-assistenten))
-- Assistenten raten bei BASIC gern ein klassisches BASIC. `docs/ki.md`
fasst die Sprache auf einer Seite zusammen; `dhrt ki` gibt diesen
Leitfaden und die Befehlsliste zum Mitgeben aus, die Website hat dazu ein
`llms.txt`. `dhrt mcp` ist ein MCP-Server mit vier Werkzeugen: `guide`,
`commands` (Befehle nachschlagen), `check` und `run` (mit Zeitgrenze,
ohne Tastatur und Maus des Nutzers; ein Fenster kommt als PNG zurück).

**Einstieg für Mitwirkende** ([architecture tour](../en/architektur.md),
[Führung](../architektur.md)) -- eine Führung durch `dhrt` auf Deutsch und
Englisch: der Weg eines Programms, wie ein Befehl gefunden wird, Werte und
Handles, die Werkzeuge, Prüfen mit Gegenprobe, die Regeln in Kürze und ein
Glossar der deutschen Begriffe im Code. Die Vorlage für Pull Requests ist
zweisprachig.

**SVG** ([Handbuch](../builtins-grafik.md#bilder)) -- `IMAGE_LOAD` nimmt
`.svg` und `.svgz`; neu `IMAGE_LOAD_SVG(path$ [, width, height])`,
`IMAGE_FROM_SVG(svg$ [, width, height])` und `IMAGE_IS_SVG(image)`. Ein
SVG-Bild wird in der Größe neu gerastert, in der es erscheint, auch in der
gui unter `GUI_SCALE`; Text darin über Systemschriften und die eingebaute
DejaVu. Das Studio bietet SVG in der Bilderliste, als Sinnbild der
Werkzeugleiste und in Bildspalten der Datenbank an.

**Bilder: WebP, TIFF, HEIC und EXIF** ([Handbuch](../builtins-grafik.md#bilder))
-- WebP und TIFF lädt dhrt selbst. HEIC liest unter Windows das System
(die Store-Erweiterungen „HEIF-Bilderweiterungen“ und
„HEVC-Videoerweiterungen“); fehlen sie, sagt die Meldung, welche. Neu
`IMAGE_EXIF$(path$, key$)`: Aufnahmedatum, Ausrichtung, Kamera, GPS.
`IMAGE_SAVE` schreibt `.ico`, und Umlaute im Pfad gehen jetzt auch bei
`LOADIMAGE` und `IMAGE_SAVE`.

**Dateien, Papierkorb, Laufwerke, Prozesse**
([Handbuch](../builtins-core.md#datei-io)) -- Was bisher FFI, `tasklist`
oder PowerShell brauchte:

* `FILE_TRASH(path$)` legt eine Datei oder einen Ordner in den Papierkorb
  des Systems, `FILE_TRASH_RESTORE(path$)` holt das zuletzt dorthin
  Gelegte zurück. `TRASH_SIZE()`, `TRASH_COUNT()` und `TRASH_EMPTY()` für
  den Papierkorb als Ganzes.
* `DISK_FREE(path$)` und `DISK_SIZE(path$)`: freier Platz und Größe des
  Laufwerks.
* `PROCESS_LIST()` und `PROCESS_EXISTS(name$)`: die laufenden Programme.
* `DIR_LIST_INFO(path$, pattern$ = "")`: Name, Größe, Zeit und Art je
  Eintrag in einem Gang -- für einen großen Ordner Sekunden statt Minuten.
* `DIR_LIST` bekommt ein viertes Argument `kind$` (`"all"`, `"files"`,
  `"dirs"`, `"marked"`), neu `FILE_IS_LINK(path$)`,
  `FILE_SET_TIME(path$, time)` und `DIR_KNOWN$(name$)` für die bekannten
  Ordner (Bilder, Downloads, Schreibtisch, Dokumente, Musik, Videos,
  OneDrive, Heim; unter Windows auch umgeleitete).

**Kein leeres Konsolenfenster unter Windows**
([Handbuch](../rust-runtime.md#schritt-7-standalone-export-dhrt---export--ide))
-- Neben `dhrt.exe` liegt `dhrtw.exe`, dieselbe Laufzeit als
Fensterprogramm. Der Installer startet IDE, Studio, Werkzeuge und
Doppelklicks darüber; „Mit Drachenhauch ausführen“ bleibt bei der
Konsole. Endet ein Programm ohne Konsole mit einem Fehler, zeigt ein
Meldungsfenster die letzten Zeilen. `dhrt --export … --symbol bild.ico`
(oder `.png`) gibt der Exe ein eigenes Sinnbild.

**Kleines**

* `GUI_DOUBLE_CLICKED` geht auch auf Kacheln (`GUI_CARD`); bisher war die
  Abfrage dort ein Laufzeitfehler.
* `--check` warnt, wenn ein Element eines getypten Felds oder einer MAP
  einen Wert bekommt, den es nie nehmen kann (`m["x"] = bild` bei
  `MAP OF STRING`).
* Heißen eine Konstante und eine Funktion gleich (Groß/klein zählt nicht),
  nennt die Meldung die Konstante und beide Schreibweisen.

## Unter der Haube

**Zahlen.** 2969 Befehle der Laufzeit (2952) in 57 Modulen, dazu
13 eigene Module mit 624 Befehlen (unverändert); 242 Beispiele auf der
obersten Ebene von `examples/`, **6838 Fälle in 569 Prüfsammlungen**
(6745) und 1552 Rust-Testfunktionen (1500).

* Papierkorb unter macOS: Die Liste, in der sich die Laufzeit merkt, was
  sie in den Papierkorb gelegt hat, ist jetzt gesperrt, solange einer
  darin schreibt. Zwei Programme, die zugleich wegwerfen, verloren sonst
  gegenseitig ihre Einträge.
* Modul `mapgen` (eigenes Modul, `modul-mapgen-2`): `MAPGEN_LABEL` bei
  `square8` verbindet keine Felder mehr, die sich nur an einer Ecke
  berühren.
* Die VS-Code-Erweiterung veröffentlicht ohne Zugangsschlüssel im
  Marketplace (Trusted Publishing über GitHub Actions).
* `werkzeug_paket` prüft mit der Laufzeit, die den Fall ausführt, und
  nennt den Grund, wenn das Paket nicht gebaut werden kann.
* Crates auf neuem Stand, darunter ureq 3 und resvg 0.51.

## Was offen bleibt

* HEIC lesen geht nur unter Windows; unter macOS und Linux steht es noch
  aus. `LOADIMAGE` dreht ein Bild nicht nach seiner EXIF-Ausrichtung.
* Unter macOS liest `TRASH_SIZE`/`TRASH_COUNT` den Papierkorb nur mit
  „Festplattenvollzugriff“; zurückholen kann `FILE_TRASH_RESTORE` dort nur,
  was ein Drachenhauch-Programm selbst weggeworfen hat.
* Benannte Argumente über eine Schnittstelle gehen noch nicht.
* Den MCP-Server prüft das Protokoll, nicht jeder Assistent einzeln.
* Die GTK-Laufzeit für Windows liegt keinem Paket bei (Lizenzfrage).
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).
