# Language server + VS Code

Besides the IDE of its own there is a **language server (LSP)** and a
**VS Code extension** that bring Drachenhauch support to any LSP-capable
editor — with the same diagnostics as the IDE.

## Language server: `dhrt lsp`

The language server is the runtime itself. Start (stdio, JSON-RPC 2.0):

```
dhrt lsp
```

No Python, no second program: lexer, parser, compiler, the command index and
the hover texts live in `dhrt`, and the server uses them in one process. Until
September 2026 a Python server (`drachenhauch/lsp/`) recomputed what `dhrt`
already knew when compiling — it was dropped with path A from
[entwurf-python-abbau.md](../intern/entwurf-python-abbau.md) (German).

| LSP method | Function |
|---|---|
| `publishDiagnostics` | errors, warnings and hints (unused variables in subroutines, severity 4, `unnecessary`) from the whole chain (preprocess → lex → parse → namespace → compile), the same as `dhrt --check`, mapped back onto the lines of the buffer — an error in an imported file appears on line 1 with its origin |
| `completion` | commands from the index, keywords, constants (colours, keys, `PI`, `TAU`) and the symbols defined in the document, filtered by the prefix left of the cursor; after `object.` only the fields, PROPERTYs and methods of its class, inherited ones included, after a namespace (`kern.`) the top-level definitions of its files without `PRIVATE` |
| `hover` | signature and description for commands (hand-written texts before the ones generated from `docs/`, otherwise the signature from the index) and for your own `SUB`/`FUNCTION`/`CLASS`/… (the comment block above the definition); after `object.` the member of the object's class, with the class it belongs to -- also through indices, calls, `Self` and imported classes, because the server compiles the text for it; after a namespace the definition there |
| `definition` | jump to definition |
| `references` | all occurrences of a symbol |
| `documentSymbol` | outline — classes with methods and properties nested, plus ENUMs |
| `codeAction` | quick fixes (`quickfix`) for the messages on the requested lines: insert the suggested name, add a missing `DIM`, set brackets, replace `!=` with `<>`, a missing block end, a missing `IMPORT`, remove an unused variable -- read from the message itself, so the fix does what the message suggests |

**Diagnostics in the background.** Every keystroke sends the whole document;
checking a file with 2,800 lines costs about 90 ms. So that hover and
completion do not wait behind it, a separate thread per document checks with
a generation counter: it waits briefly to see whether another keystroke
follows, and only sends if it is the newest.

### Structure

* `rust/drachenhauch_runtime/src/lsp.rs` — framing (Content-Length),
  document store, methods, hover data. The hover texts come from two embedded
  files: `daten/builtin_docs.json` (hand-written, wins) and
  `builtin_prosa.json` (generated from `docs/`, see `dhrt doku`).
* `rust/drachenhauch_runtime/src/symbole.rs` — definitions, occurrences,
  blocks and comment docs from the text, with comments and strings blanked
  out; deliberately not a lexer, because a language server sees half-typed
  text.
* Touchstone: `tests/pruef/werkzeugkette/dhrt_lsp.dhtest` drives the real process over
  stdio (capabilities, diagnostics, definition, hover, completion,
  occurrences, outline, broken framing, clean shutdown); plus Rust tests in
  both files.

The IDE in Drachenhauch (`ide/ide.dh`) queries the same core through the
commands `CODE_CHECK$`, `CODE_HOVER$`, `CODE_COMPLETE` and so on; the former
Python building blocks of the Qt editor were deleted on 2026-09-21.

## VS Code extension (`vscode-drachenhauch/`)

- **Syntax highlighting** via a TextMate grammar, **generated** from the
  lexer's keywords and the command index
  (`dhrt doku grammatik` → `syntaxes/drachenhauch.tmLanguage.json`).
- **LSP client** (`extension.js`) starts `dhrt lsp` and connects to it over
  stdio.

- **Commands:** *Run file* (F5, ▶ in the editor's title bar: `dhrt run` in
  a terminal) and *Write the guide for AI assistants* (`dhrt ki -o
  AGENTS.md` in the project folder, see [AI assistants](ki.md)).

The extension looks for `dhrt` itself: the setting `drachenhauch.dhrtPath`,
then the PATH, then the installer's folder (Windows `Drachenhauch-IDE`
under Program Files or `%LOCALAPPDATA%\Programs`, macOS
`Drachenhauch.app`, Linux `~/.local/bin`). Settings and commands speak
German or English after the language of VS Code (`package.nls.json`,
`package.nls.de.json`). The Marketplace page is
[vscode-drachenhauch/README.md](../../vscode-drachenhauch/README.md).

### Installing

In the Marketplace and on Open VSX it is called **Drachenhauch** (publisher
`drachenhauch`). Without the Marketplace: the `.vsix` from the release
`vscode-<version>` via *Extensions → … → Install from VSIX*.

### Packaging and checking

```bash
cd vscode-drachenhauch
npm ci
npx vsce package
```

`npm ci` fetches `vscode-languageclient` and the tools `vsce` and `ovsx` in
the version from `package-lock.json`. Only the `dependencies` go into the
`.vsix` -- so `node_modules` must not be listed in `.vscodeignore` (until
2026-12 it was, and the language server never started from a packaged
`.vsix`). `test/rauch.js` loads `extension.js` from the unpacked `.vsix`
with a stand-in `vscode` and checks exactly that;
`.github/workflows/vscode.yml` runs it for every PR that touches the
extension. In VS Code, `F5` in the folder `vscode-drachenhauch` starts an
Extension Development Host.

### Publishing

The extension has a version of its own (`version` in `package.json`), with
a section `## <version>` in `CHANGELOG.md`. A tag `vscode-<version>` -- only
when asked for -- starts `.github/workflows/vscode.yml`: package, check,
publish to the Visual Studio Marketplace (secret `VSCE_PAT`) and to Open VSX
(secret `OVSX_PAT`), plus a release `vscode-<version>` with the `.vsix`
(never "Latest"). If a secret is missing, its step is skipped.

Once, by hand: create the publisher `drachenhauch` in the Marketplace and
store an access token (Azure DevOps, scope *Marketplace → Manage*) as
`VSCE_PAT`; on Open VSX a token as `OVSX_PAT` and once
`npx ovsx create-namespace drachenhauch -p <token>`.
