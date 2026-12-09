# Language server, debugger + VS Code

Besides the IDE of its own there is a **language server (LSP)**, a
**debugger (DAP)** and a **VS Code extension** that bring Drachenhauch
support to any LSP-capable editor — with the same diagnostics as the IDE.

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

## Debugger: `dhrt dap`

The debugger for editors is the runtime itself as well. It speaks the
**Debug Adapter Protocol** (DAP) on stdin/stdout -- the same as VS Code,
Neovim (`nvim-dap`), Zed and the JetBrains IDEs:

```
dhrt dap
```

The adapter starts the program under `dhrt debug` (like the IDE of its own)
and translates between the two protocols. `launch` takes `program` (the
`.dh` file), `args`, `stopOnEntry` and `noDebug` (run through without
stopping, Ctrl+F5 in VS Code).

| DAP | What happens |
|---|---|
| `setBreakpoints` | breakpoints, also with `condition`, `hitCondition` (`5`, `=5`, `>5`, `%3`) and `logMessage` (logpoint, `{expression}` is filled in); a breakpoint without code below it moves to the next line with code or stays grey with a reason |
| `continue`, `next`, `stepIn`, `stepOut`, `pause` | continue, step over, into, out, pause |
| `stackTrace`, `scopes`, `variables` | call stack with file and line, scopes *Locals* and *Globals*, fields of objects and arrays expandable |
| `evaluate` | expressions while paused (watch, hover, debug console); if the program waits in `INPUT`, the line in the debug console is the answer |
| `setVariable` | change a local or global variable while paused |
| runtime error | the program pauses on its line (`stopped`, reason `exception`, with the message) |

The program's output arrives as `output` (stdout), logpoints and hints go to
the console. Touchstone: `tests/pruef/werkzeugkette/dhrt_dap.dhtest` drives
the real process over stdio (breakpoint, stack, variables, expression,
setting, step, conditional breakpoint, logpoint, runtime error, `noDebug`,
errors at launch); plus Rust tests in `dap.rs`.

## VS Code extension (`vscode-drachenhauch/`)

- **Syntax highlighting** via a TextMate grammar, **generated** from the
  lexer's keywords and the command index
  (`dhrt doku grammatik` → `syntaxes/drachenhauch.tmLanguage.json`).
- **LSP client** (`extension.js`) starts `dhrt lsp` and connects to it over
  stdio.

- **Debugger** (`dhrt dap`): F5 debugs the file in the editor, also without
  a `launch.json`; Ctrl+F5 runs it without stopping.
- **MCP server** (`dhrt mcp`, VS Code 1.101 or newer): Copilot gets the
  tools `guide`, `commands`, `check` and `run`, see
  [tools](werkzeuge.md#dhrt-mcp--server-for-ai-assistants).
- **Commands:** *Run file* (▶ in the editor's title bar: `dhrt run` in a
  terminal), *Debug file* and *Write the guide for AI assistants* (`dhrt ki
  -o AGENTS.md` in the project folder, see [AI assistants](ki.md)).

For arguments or a fixed program, `launch.json` holds a configuration of
the type `drachenhauch`:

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

The real editor is checked by `test/echt.js` -- locally, with the installed
VS Code, not in CI:

```bash
node test/echt.js ../rust/drachenhauch_runtime/target/release/dhrt.exe
```

It starts VS Code with a profile of its own in a temporary folder (the
user's settings and extensions stay untouched) and checks there the
language, the commands, diagnostics and hover of the language server, F5
without a `launch.json` up to the breakpoint with stack, variable and
expression, and Ctrl+F5 without stopping. A second argument takes the
unpacked `.vsix` (`.../extension`) instead of the folder. Run it before
publishing.

### Publishing

The extension has a version of its own (`version` in `package.json`), with
a section `## <version>` in `CHANGELOG.md`. A tag `vscode-<version>` -- only
when asked for -- starts `.github/workflows/vscode.yml`: package, check,
publish to the Visual Studio Marketplace, to Open VSX, plus a release
`vscode-<version>` with the `.vsix` (never "Latest"). If one registry
fails, the other steps still run and the run turns red.

Both registries trust the workflow through *Trusted Publishing* (OIDC,
`vsce publish --oidc` from vsce 4, `ovsx publish --trusted-publishing` from
ovsx 1.4) -- no token. Global Azure DevOps tokens, which the Marketplace
used to require, are being retired by Microsoft anyway (announced for
December 1, 2026).

Once, by hand -- Marketplace:

1. Sign in at marketplace.visualstudio.com/manage with a Microsoft account
   and create the publisher under *Create publisher*: ID `drachenhauch`
   (as `publisher` in `package.json`, cannot be changed later), plus a
   display name.
2. Open the publisher, *Trusted Publishing* → *Create*: repository owner
   `HasoSchno70`, repository `Drachenhauch`, workflow `vscode.yml`, leave
   the environment empty.

Once, by hand -- Open VSX:

1. Sign in at open-vsx.org with the GitHub account, link the Eclipse
   account in the profile and sign the *Publisher Agreement*.
2. In the settings, create the namespace `drachenhauch` with **+** next to
   *Namespaces*. It starts out unverified and without an owner.
3. Only the verified owner may register a trusted publisher. Until then a
   token publishes: create one under *Access Tokens* → *Generate new
   token* (it is shown only once) and store it as a secret -- `gh` asks
   for the value:

```
gh secret set OVSX_PAT --repo HasoSchno70/Drachenhauch
```

4. Once the extension is on the Marketplace, claim ownership: an issue
   "Claim namespace ownership" in `EclipseFdn/open-vsx.org`, option 1
   ("VS Code Publisher with Repo", the repo belongs to the requester). When
   the claim is accepted, register the workflow under *Trusted Publishers*
   (same values as on the Marketplace), then delete the token and the
   secret `OVSX_PAT`.
