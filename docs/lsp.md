# Sprachserver, Debugger + VS Code

Neben der eigenen IDE gibt es einen **Sprachserver (LSP)**, einen
**Debugger (DAP)** und eine **VS-Code-Erweiterung**, die
Drachenhauch-Unterstützung in jeden LSP-fähigen Editor bringen — mit
derselben Diagnose wie die IDE.

## Sprachserver: `dhrt lsp`

Der Sprachserver ist die Runtime selbst. Start (stdio, JSON-RPC 2.0):

```
dhrt lsp
```

Kein Python, kein zweites Programm: Lexer, Parser, Compiler, der
Befehlsindex und die Hover-Texte liegen in `dhrt`, und der Server benutzt
sie in einem Prozess. Bis September 2026 rechnete ein Python-Server
(`drachenhauch/lsp/`) nach, was `dhrt` beim Übersetzen längst wusste — er
ist mit Weg A aus [entwurf-python-abbau.md](intern/entwurf-python-abbau.md)
entfallen.

| LSP-Methode | Funktion |
|---|---|
| `publishDiagnostics` | Fehler, Warnungen und Hinweise (unbenutzte Variablen in Unterprogrammen, Schwere 4, `unnecessary`) der ganzen Kette (Preprocess → Lex → Parse → Namensraum → Compile), dieselben wie `dhrt --check`, auf die Zeilen des Puffers zurückgerechnet — ein Fehler in einer importierten Datei steht in Zeile 1 mit Herkunft |
| `completion` | Befehle aus dem Index, Schlüsselwörter, Konstanten (Farben, Tasten, `PI`, `TAU`) und die im Dokument definierten Symbole, nach dem Präfix links von der Marke gefiltert; hinter `objekt.` nur die Felder, PROPERTYs und Methoden seiner Klasse samt geerbten, hinter einem Namensraum (`kern.`) die obersten Definitionen seiner Dateien ohne `PRIVATE` |
| `hover` | Signatur und Beschreibung für Befehle (handgepflegte Texte vor den aus `docs/` erzeugten, sonst die Signatur aus dem Index) und für eigene `SUB`/`FUNCTION`/`CLASS`/… (der Kommentarblock über der Definition); hinter `objekt.` das Mitglied der Klasse des Objekts, mit der Klasse, der es gehört -- auch über Indizes, Aufrufe, `Self` und importierte Klassen, weil der Server dafür den Text übersetzt; hinter einem Namensraum die Definition dort |
| `definition` | zur Definition springen |
| `references` | alle Vorkommen eines Symbols |
| `documentSymbol` | Gliederung — Klassen mit Methoden und Properties verschachtelt, dazu ENUMs |
| `codeAction` | Schnellkorrekturen (`quickfix`) zu den Meldungen der angefragten Zeilen: den vorgeschlagenen Namen einsetzen, ein fehlendes `DIM` anlegen, Klammern setzen, `!=` durch `<>`, ein fehlendes Blockende, einen fehlenden `IMPORT`, eine unbenutzte Variable entfernen -- gelesen aus der Meldung selbst, darum tut die Korrektur, was die Meldung vorschlägt |

**Diagnose im Hintergrund.** Jeder Tastendruck schickt das ganze Dokument;
die Prüfung einer Datei mit 2 800 Zeilen kostet rund 90 ms. Damit Hover und
Vervollständigung nicht dahinter warten, prüft je Dokument ein eigener Faden
mit Generationszähler: er wartet kurz, ob noch ein Anschlag folgt, und
schickt nur, wenn er der neueste ist.

### Aufbau

* `rust/drachenhauch_runtime/src/lsp.rs` — Rahmung (Content-Length),
  Dokumentspeicher, Verfahren, Hover-Daten. Die Hover-Texte kommen aus zwei
  eingebetteten Dateien: `daten/builtin_docs.json`
  (handgepflegt, gewinnt) und `builtin_prosa.json` (aus `docs/` erzeugt, siehe
  `dhrt doku`).
* `rust/drachenhauch_runtime/src/symbole.rs` — Definitionen, Fundstellen,
  Blöcke und Kommentar-Doku aus dem Text, mit Kommentaren und Zeichenketten
  ausgeblendet; bewusst kein Lexer, weil ein Sprachserver halb getippten Text
  sieht.
* Prüfstein: `tests/pruef/werkzeugkette/dhrt_lsp.dhtest` fährt den echten Prozess über stdio
  (Fähigkeiten, Diagnose, Definition, Hover, Vervollständigung, Fundstellen,
  Gliederung, kaputte Rahmung, sauberes Ende); dazu Rust-Tests in beiden
  Dateien.

Die IDE in Drachenhauch (`ide/ide.dh`) fragt denselben Kern über die
Befehle `CODE_CHECK$`, `CODE_HOVER$`, `CODE_COMPLETE` usw.; die früheren
Python-Bausteine des Qt-Editors sind seit 2026-09-21 gelöscht.

## Debugger: `dhrt dap`

Der Debugger für Editoren ist ebenfalls die Runtime selbst. Er spricht das
**Debug Adapter Protocol** (DAP) auf stdin/stdout -- dasselbe wie VS Code,
Neovim (`nvim-dap`), Zed und die JetBrains-IDEs:

```
dhrt dap
```

Der Adapter startet das Programm unter `dhrt debug` (wie die eigene IDE)
und übersetzt zwischen beiden Protokollen. `launch` nimmt `program` (die
`.dh`-Datei), `args`, `stopOnEntry` und `noDebug` (ohne Halt durchlaufen,
in VS Code Strg+F5).

| DAP | Was geschieht |
|---|---|
| `setBreakpoints` | Haltepunkte, auch mit `condition`, `hitCondition` (`5`, `=5`, `>5`, `%3`) und `logMessage` (Logpunkt, `{ausdruck}` wird eingesetzt); ein Haltepunkt ohne Code darunter rückt auf die nächste Zeile mit Code oder bleibt grau mit Begründung |
| `continue`, `next`, `stepIn`, `stepOut`, `pause` | weiter, Schritt über, hinein, heraus, anhalten |
| `stackTrace`, `scopes`, `variables` | Aufrufstapel mit Datei und Zeile, Bereiche *Lokal* und *Global*, Felder von Objekten und Feldern aufklappbar |
| `evaluate` | Ausdrücke im Halt (Überwachen, Hover, Debugkonsole); wartet das Programm in `INPUT`, ist die Zeile in der Debugkonsole die Antwort |
| `setVariable` | eine lokale oder globale Variable im Halt ändern |
| Laufzeitfehler | das Programm hält auf seiner Zeile (`stopped`, Grund `exception`, mit der Meldung) |

Ausgaben des Programms kommen als `output` (stdout), Logpunkte und
Hinweise in die Konsole. Prüfstein: `tests/pruef/werkzeugkette/dhrt_dap.dhtest`
fährt den echten Prozess über stdio (Haltepunkt, Stapel, Variablen,
Ausdruck, Setzen, Schritt, bedingter Haltepunkt, Logpunkt, Laufzeitfehler,
`noDebug`, Fehler beim Start); dazu Rust-Tests in `dap.rs`.

## VS-Code-Erweiterung (`vscode-drachenhauch/`)

- **Syntax-Highlighting** über eine TextMate-Grammatik, aus den
  Schlüsselwörtern des Lexers und dem Befehlsindex **erzeugt**
  (`dhrt doku grammatik` → `syntaxes/drachenhauch.tmLanguage.json`).
- **LSP-Client** (`extension.js`) startet `dhrt lsp` und verbindet ihn über
  stdio.

- **Debugger** (`dhrt dap`): F5 debuggt die Datei im Editor, auch ohne
  `launch.json`; Strg+F5 lässt sie ohne Halt laufen.
- **MCP-Server** (`dhrt mcp`, ab VS Code 1.101): Copilot bekommt die
  Werkzeuge `guide`, `commands`, `check` und `run`, siehe
  [Werkzeuge](werkzeuge.md#dhrt-mcp--server-für-ki-assistenten).
- **Befehle:** *Datei ausführen* (▶ in der Titelleiste des Editors:
  `dhrt run` in einem Terminal), *Datei debuggen* und *Leitfaden für
  KI-Assistenten schreiben* (`dhrt ki -o AGENTS.md` im Projektordner, siehe
  [KI-Assistenten](ki.md)).

Für Argumente oder ein festes Programm steht in `launch.json` eine
Konfiguration vom Typ `drachenhauch`:

```json
{
  "type": "drachenhauch",
  "request": "launch",
  "name": "main.dh",
  "program": "${workspaceFolder}/main.dh",
  "args": ["--level", "2"],
  "stopOnEntry": false
}
```

Die Erweiterung sucht `dhrt` selbst: die Einstellung `drachenhauch.dhrtPath`,
dann den PATH, dann den Ordner des Installers (Windows `Drachenhauch-IDE`
unter Program Files oder `%LOCALAPPDATA%\Programs`, macOS
`Drachenhauch.app`, Linux `~/.local/bin`). Einstellungen und Befehle
sprechen Deutsch oder Englisch nach der Sprache von VS Code
(`package.nls.json`, `package.nls.de.json`). Die Seite im Marketplace ist
[vscode-drachenhauch/README.md](../vscode-drachenhauch/README.md).

### Installieren

Im Marketplace und bei Open VSX heißt sie **Drachenhauch** (Herausgeber
`drachenhauch`). Ohne Marketplace: das `.vsix` aus dem Release
`vscode-<fassung>` über *Erweiterungen → … → Aus VSIX installieren*.

### Packen und prüfen

```bash
cd vscode-drachenhauch
npm ci
npx vsce package
```

`npm ci` holt `vscode-languageclient` und die Werkzeuge `vsce` und `ovsx` in
der Fassung aus `package-lock.json`. Ins `.vsix` kommen nur die
`dependencies` -- `node_modules` darf darum nicht in `.vscodeignore` stehen
(bis 2026-12 stand es dort, und der Sprachserver startete aus einem
gepackten `.vsix` nie). `test/rauch.js` lädt `extension.js` aus dem
ausgepackten `.vsix` mit einem nachgebauten `vscode` und prüft genau das;
`.github/workflows/vscode.yml` lässt ihn für jeden PR laufen, der die
Erweiterung anfasst. In VS Code startet `F5` im Ordner
`vscode-drachenhauch` einen Extension Development Host.

Den echten Editor prüft `test/echt.js` -- lokal, mit dem installierten VS
Code, nicht in der CI:

```bash
node test/echt.js ../rust/drachenhauch_runtime/target/release/dhrt.exe
```

Es startet VS Code mit eigenem Profil in einem Ordner auf Zeit (die
Einstellungen und Erweiterungen des Nutzers bleiben unberührt) und prüft
dort Sprache, Befehle, Diagnose und Hover des Sprachservers, F5 ohne
`launch.json` bis zum Haltepunkt samt Stapel, Variable und Ausdruck, und
Strg+F5 ohne Halt. Ein zweites Argument nimmt statt des Ordners das
ausgepackte `.vsix` (`.../extension`). Vor einer Veröffentlichung laufen
lassen.

### Veröffentlichen

Die Erweiterung hat eine eigene Fassung (`version` in `package.json`), mit
einem Abschnitt `## <fassung>` in `CHANGELOG.md`. Ein Tag
`vscode-<fassung>` -- nur auf Zuruf -- startet `.github/workflows/vscode.yml`:
packen, prüfen, in den Visual Studio Marketplace, nach Open VSX und ein
Release `vscode-<fassung>` mit dem `.vsix` (nie „Latest“). Fällt ein
Verzeichnis, laufen die anderen Schritte trotzdem, der Lauf wird rot.

Beide Verzeichnisse vertrauen dem Workflow über *Trusted Publishing*
(OIDC, `vsce publish --oidc` ab vsce 4, `ovsx publish --trusted-publishing`
ab ovsx 1.4) -- ohne Token. Globale Azure-DevOps-Tokens, wie sie der
Marketplace früher verlangte, schaltet Microsoft ohnehin ab (angekündigt
zum 1. Dezember 2026).

Einmalig, von Hand -- Marketplace:

1. Auf marketplace.visualstudio.com/manage mit einem Microsoft-Konto
   anmelden und unter *Create publisher* den Herausgeber anlegen: ID
   `drachenhauch` (wie `publisher` in `package.json`, später nicht mehr
   änderbar), dazu ein Anzeigename.
2. Den Herausgeber öffnen, *Trusted Publishing* → *Create*: Repository
   owner `HasoSchno70`, Repository `Drachenhauch`, Workflow `vscode.yml`,
   Environment leer lassen.

Einmalig, von Hand -- Open VSX:

1. Auf open-vsx.org mit dem GitHub-Konto anmelden, im Profil das
   Eclipse-Konto verknüpfen und die *Publisher Agreement* unterschreiben.
2. In den Einstellungen unter *Namespaces* mit **+** den Namensraum
   `drachenhauch` anlegen. Er ist zunächst unbestätigt und hat keinen
   Inhaber.
3. Einen Trusted Publisher darf nur der bestätigte Inhaber eintragen. Bis
   dahin veröffentlicht ein Token: unter *Access Tokens* → *Generate new
   token* erzeugen (es wird nur einmal angezeigt) und als Geheimnis
   hinterlegen -- `gh` fragt nach dem Wert:

```
gh secret set OVSX_PAT --repo HasoSchno70/Drachenhauch
```

4. Steht die Erweiterung im Marketplace, die Inhaberschaft beantragen:
   ein Issue „Claim namespace ownership“ in `EclipseFdn/open-vsx.org`,
   Option 1 („VS Code Publisher with Repo“, das Repo gehört dem
   Antragsteller). Ist der Antrag angenommen, unter *Trusted Publishers*
   den Workflow eintragen (Werte wie im Marketplace), dann Token und
   Geheimnis `OVSX_PAT` löschen.
