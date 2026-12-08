# Wie dhrt gebaut ist: eine Führung für Mitwirkende

Diese Seite ist der Einstieg für alle, die an Drachenhauch selbst arbeiten
wollen: wo was liegt, welchen Weg ein Programm durch `dhrt` nimmt, wie ein
Befehl gefunden wird und wie geprüft wird. Der Quelltext ist deutsch
(Namen, Kommentare, Commits) -- das [Glossar](#glossar) am Ende übersetzt die
Wörter, die immer wieder vorkommen. Issues und Pull Requests dürfen englisch
sein.

Die verbindlichen Regeln stehen in [CLAUDE.md](../CLAUDE.md), wie es dazu kam
in [geschichte/](../geschichte/). Wie man beiträgt, steht in
[CONTRIBUTING.md](../CONTRIBUTING.md).

## Das Repository

| Ordner | Inhalt |
|---|---|
| `rust/drachenhauch_runtime/` | die Laufzeit `dhrt`: Übersetzer, VM, Maschinencode, Grafik, Ton, alle eingebauten Module und die Werkzeuge |
| `rust/drachenhauch_modul/` | die Schnittstelle für eigene Module (C-ABI) |
| `rust/module/` | eigene Module mit eigener Veröffentlichung (`gtk`, `gtk4`, `score`, `qr` …) |
| `daten/` | in dhrt eingebettet: Befehlsverzeichnis `builtin_index.json`, Beschreibungen, englische Meldungen |
| `docs/`, `docs/en/` | das Handbuch, deutsch und englisch |
| `ide/`, `studio/` | die IDE und das Studio -- beide in Drachenhauch geschrieben |
| `examples/` | Beispiele; `183..199` und `210` sind die Werkzeuge |
| `tests/pruef/` | die Prüfsammlungen (`*.dhtest`), nach Themen |
| `bibliotheken/` | Pakete für `dhrt paket` |
| `installer/`, `tools/`, `web/`, `vscode-drachenhauch/` | Installer, Website und Bücher, Spielwiese, VS-Code-Erweiterung |
| `geschichte/` | die Entwicklungsgeschichte je Bereich |

## Der Weg eines Programms

```
datei.dh -> preprocess.rs -> lexer.rs -> parser.rs -> compiler.rs -> model.rs -> vm.rs (+ jit.rs)
```

1. **`preprocess.rs`** löst `IMPORT` auf: eine Datei wird textuell eingefügt,
   ein eingebautes Modul wird zum Kommentar, sonst kommen Pakete und eigene
   Module dran. Er führt eine Herkunftstabelle, damit Fehler `datei:zeile`
   der eingebundenen Datei nennen. `namensraum.rs` setzt `IMPORT … AS name`
   um.
2. **`lexer.rs`** macht Token. Schlüsselwörter stehen in `KEYWORDS`;
   Kontextwörter wie `ABSTRACT`, `INTERFACE`, `step` erkennt erst der Parser.
3. **`parser.rs`** baut den AST (`ast.rs`), rekursiver Abstieg.
4. **`compiler.rs`** prüft Typen, Klassen und Aufrufe und erzeugt Bytecode.
   Kennt er einen Namen aus einem anderen BASIC, sagt er, wie er hier heißt
   (`umstieg.rs`). Er kann ihn als JSON schreiben (`.dhc`, für `--export`) oder direkt
   übergeben -- beide Wege enden in `model::programm_bauen`.
5. **`model.rs`** ist das geladene Programm (`Program`, `Func`, `Instr`):
   Klassenlagen, Superinstruktionen (`verschmelzen`), Merkplätze.
6. **`vm.rs`** führt aus: eine Stapelmaschine mit der Schleife `dispatch`
   (seltene Befehle in `dispatch_selten`). Die Methoden der VM sind nach
   Themen auf `vm_*.rs` verteilt.
7. **`jit.rs`** übersetzt heiße Funktionen und Schleifen mit Cranelift in
   Maschinencode. Bei jedem Fall, den er nicht sicher kennt, steigt er aus,
   und die VM rechnet weiter. `DHRT_JIT=aus` schaltet ihn ab.

`main.rs` verteilt die Unterbefehle (`run`, `test`, `lsp`, `dap`, `mcp`,
`fmt`, `paket`, `doku`, `pruef` …).

## Wie ein Befehl gefunden wird

Ein Aufruf wie `CIRCLE(x, y, r)` wird zu einem Befehl mit dem Namen. Zur
Laufzeit fragt `Vm::builtin_rufen` der Reihe nach die **Familien** -- die
`try_*`-Methoden in `vm_dienste.rs`, `vm_geraete.rs`, `vm_system.rs`,
`vm_gui.rs`, `vm_grafik.rs`, `vm_ton.rs`, zuletzt die reinen Befehle in
`builtins.rs`. Jede Aufrufstelle merkt sich die Familie, die geantwortet hat.

Was der Compiler und die Werkzeuge über einen Befehl wissen (Argumentzahl,
Parameternamen, Rückgabetyp, Beschreibung), steht in
`daten/builtin_index.json` und in den Tabellenzeilen von
`docs/module-*.md`. `dhrt doku prosa` sammelt diese Zeilen nach
`daten/builtin_prosa.json`. Die Schritte für einen neuen Befehl stehen in
CLAUDE.md unter „Built-ins erweitern“.

## Werte, Klassen, Handles

- **`value.rs`**: `Value` ist jeder Laufzeitwert -- Zahl, Text, Feld,
  Map, Objekt, Tupel, Funktionszeiger, Handle. `Layout` ist die Lage einer
  Klasse: ihre Felder und ihre Vorfahren (Elternkette, dann die zugesagten
  Schnittstellen). `klasse_pruefen` hält Zuweisungen an getypte Plätze ehrlich.
- **`handle.rs`**: Bilder, Modelle, Schriften, Datenbanken … sind getaggte
  Handles. Ein ungültiges Handle ist ein Fehler, der den Befehl nennt;
  Freigeben ist still.
- Mathe-Typen (`VEC2`, `MAT4`, `QUAT`) und `GELD` starten neutral, ihre
  Vorgabe steht in `model::neutrales_element`.

## Grafik, Ton, Oberfläche

- **`graphics.rs`**: raylib. Jede Tastenabfrage geht über `t_unten`/`t_neu`/
  `t_los` (verschluckte Tastendrücke, `flanken.rs`).
- **`audio.rs`**: Kira auf eigenem Faden; `DHRT_NO_AUDIO=1` rechnet stumm.
- **`gui.rs` und `gui_*.rs`**: das Retained-Mode-Modul `gui`. Je Widget
  gibt es EINE Geometrie, die Zeichnen, Treffertest, Tastatur und
  Bildschirmleser gemeinsam fragen.

## Werkzeuge in dhrt

| Befehl | Datei | Was |
|---|---|---|
| `dhrt lsp` | `lsp.rs`, `symbole.rs` | Sprachserver für Editoren |
| `dhrt dap` | `dap.rs`, `vm_debug.rs` | Debugger über das Debug Adapter Protocol |
| `dhrt mcp` | `mcp.rs` | MCP-Server für KI-Assistenten |
| `dhrt test` | `pruefsammlung.rs` | die Prüfsammlungen |
| `dhrt pruef` | `pruef.rs` | prüft das Handbuch: Codeblöcke, Namen, Pfade, Übersetzung |
| `dhrt doku` | `doku.rs` | erzeugt Dateien aus dem Handbuch (Beschreibungen, Grammatik) |
| `dhrt fmt` | `main.rs` | formatiert Quelltext |

## Prüfen

Jede Prüfung ist ein Fall in einer Sammlung: ein Programm und was es
ausgeben soll (`--- erwartet`), dazu Bilder, Töne, Dateien, Umgebung. Das
Format steht in [werkzeuge.md](werkzeuge.md). Jeder Fall läuft als eigener
`dhrt`-Prozess.

```
python rust/build_runtime.py --hardware --gegenprobe
rust/drachenhauch_runtime/target/gegenprobe/dhrt test tests/pruef/sprache/schnittstellen.dhtest
rust/drachenhauch_runtime/target/gegenprobe/dhrt pruef
```

Die wichtigste Regel: **zu jeder neuen Prüfung gehört eine Gegenprobe.** Man
verfälscht die EINE Stelle, die die Änderung macht, baut, sieht den neuen Fall
fallen und setzt die Stelle zurück. Ein Fall, der auch ohne die Änderung grün
wäre, beweist nichts. Das Profil `--gegenprobe` baut ohne LTO in etwa einer
halben Minute.

Die CI fährt alle Sammlungen auf Windows (mit Grafik), Linux und macOS
(ohne Grafik) und `cargo check`/`cargo test` je System. Ein grüner Lauf auf
der eigenen Maschine sagt darum wenig.

## Die Regeln in Kürze

Ausführlich und mit Begründung in CLAUDE.md, „Regeln je Bereich“. Die, an
denen am häufigsten etwas still kaputtgeht:

- Meldungen sind deutsch; wer eine ändert, zieht die englische Vorlage in
  `daten/meldungen.en.txt` mit (`dhrt pruef meldungen`).
- Wer `docs/<datei>.md` ändert, ändert `docs/en/<datei>.md` mit.
- Ein neuer Befehl braucht einen Eintrag in `builtin_index.json` mit
  stimmender Signatur und eine Zeile in beiden Handbüchern; sein Name folgt
  [builtins-namen.md](builtins-namen.md).
- Wer eine Rechenregel der VM ändert, zieht den Maschinencode mit
  (`tests/pruef/laufzeit/jit.dhtest`).
- Die Konstantenfaltung rechnet mit denselben Funktionen wie die Befehle
  (`vm::konstant_rechnen`).
- Nach außen rechnet die gui logisch (Maßstab), nur Fragen an die Maus
  nehmen Bildschirmpixel.
- `MID$`/`INSTR` zählen ab 0, `/` liefert immer FLOAT.

## Womit man anfängt

- **Handbuch und Beispiele:** ein unklarer Satz, ein fehlendes Beispiel, eine
  Übersetzung. `dhrt pruef` sagt, ob alles noch passt.
- **Eine fehlende Abfrage:** findet man zu einem Setzer der gui keine Frage
  (`GUI_…_GET`), ist sie ein guter erster Beitrag -- klein, gut zu prüfen,
  und Tests brauchen sie.
- **Ein Paket** unter `bibliotheken/`: Drachenhauch-Code, kein Rust nötig.
- **Ein eigenes Modul** in Rust, ohne dhrt neu zu bauen:
  [eigene-module.md](eigene-module.md).

## Glossar

Wörter, die im Quelltext, in Commits und in CLAUDE.md immer wieder vorkommen:

| Deutsch | Englisch | Wo |
|---|---|---|
| Ausstieg, aussteigen | bail-out from machine code to the VM | `jit.rs` |
| Bau, bauen | build | `rust/build_runtime.py`, `bau.rs` |
| Befehl | command (built-in) or bytecode instruction | überall |
| Beilage | attached file of a test case or module | `pruefsammlung.rs`, `paket.json` |
| Bereich | region (a loop compiled to machine code), or a block in the editor | `jit.rs`, `symbole.rs` |
| Bild | frame (one screen update), also image | `graphics.rs`, gui |
| Fall | test case | `*.dhtest` |
| Fassung | release version (`2026.60`) | `docs/releases/` |
| Feld | array, or a field of a class | überall |
| Familie | group of built-ins answering together; in `jit.rs` a class with its subclasses | `vm.rs`, `jit.rs` |
| Gegenprobe | counter-check: break the change on purpose, the test must fail | CLAUDE.md |
| Grabstein | tombstone: a freed widget that may still be queried | `gui.rs` |
| Handle | handle (number standing for an image, model, database …) | `handle.rs` |
| Lage | layout (of a class or widget) | `value.rs`, gui |
| Leerlauf | idle (waiting for events) | `leerlauf.rs` |
| Maschinencode | JIT-compiled code | `jit.rs` |
| Meldung | message (error or tool output) | `meldung.rs` |
| Merkplatz | inline cache slot of an instruction | `model.rs`, `vm.rs` |
| Prüfsammlung | test collection (`*.dhtest`) | `tests/pruef/` |
| Rahmen | call frame | `vm.rs` |
| Schnittstelle, Zusage | interface, implemented interface | `compiler.rs`, `value.rs` |
| Sperrklinke | ratchet: a count that may only go down | `argument.rs` |
| Stelle | position (bytecode index, source location) | `vm.rs`, `jit.rs` |
| Superinstruktion, verschmelzen | fused instruction, to fuse | `model.rs` |
| Tafel | lookup table | überall |
| Vorfahren | ancestors (parent chain and interfaces) | `value.rs` |
| Vorgabe | default value | überall |
| Zweig | git branch | CLAUDE.md |
