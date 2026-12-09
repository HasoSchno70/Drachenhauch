# How dhrt is built: a tour for contributors

This page is the way in for anyone who wants to work on Drachenhauch itself:
where things live, which way a program takes through `dhrt`, how a command is
found and how things are checked. The source code is German (names,
comments, commits) -- the [glossary](#glossary) at the end translates the
words that keep coming up. Issues and pull requests can be in English.

The binding rules are in [CLAUDE.md](../../CLAUDE.md) (German), how they came
about in [geschichte/](../../geschichte/) (German). How to contribute is in
[CONTRIBUTING.md](../../CONTRIBUTING.md).

## The repository

| Folder | Contents |
|---|---|
| `rust/drachenhauch_runtime/` | the runtime `dhrt`: compiler, VM, machine code, graphics, sound, every built-in module and the tools |
| `rust/drachenhauch_modul/` | the interface for modules of your own (C ABI) |
| `rust/module/` | modules of their own with their own releases (`gtk`, `gtk4`, `score`, `qr` …) |
| `daten/` | embedded in dhrt: the command index `builtin_index.json`, descriptions, English messages |
| `docs/`, `docs/en/` | the manual, German and English |
| `ide/`, `studio/` | the IDE and the Studio -- both written in Drachenhauch |
| `examples/` | examples; `183..199` and `210` are the tools |
| `tests/pruef/` | the test collections (`*.dhtest`), by topic |
| `bibliotheken/` | packages for `dhrt paket` |
| `installer/`, `tools/`, `web/`, `vscode-drachenhauch/` | installers, website and books, playground, VS Code extension |
| `geschichte/` | the development history per area |

## The way of a program

```
datei.dh -> preprocess.rs -> lexer.rs -> parser.rs -> compiler.rs -> model.rs -> vm.rs (+ jit.rs)
```

1. **`preprocess.rs`** resolves `IMPORT`: a file is pasted in as text, a
   built-in module becomes a comment, otherwise packages and modules of your
   own are tried. It keeps a table of origins so that errors name the
   `file:line` of the imported file. `namensraum.rs` handles
   `IMPORT … AS name`.
2. **`lexer.rs`** makes tokens. Keywords are listed in `KEYWORDS`; context
   words such as `ABSTRACT`, `INTERFACE`, `step` are only recognised by the
   parser.
3. **`parser.rs`** builds the AST (`ast.rs`), recursive descent.
4. **`compiler.rs`** checks types, classes and calls and produces bytecode.
   When it knows a name from another BASIC, it says what it is called here
   (`umstieg.rs`). It can write the bytecode as JSON (`.dhc`, for
   `--export`) or hand it over directly -- both ways end in
   `model::programm_bauen`.
5. **`model.rs`** is the loaded program (`Program`, `Func`, `Instr`): class
   layouts, fused instructions (`verschmelzen`), inline cache slots.
6. **`vm.rs`** executes: a stack machine with the loop `dispatch` (rare
   instructions in `dispatch_selten`). The methods of the VM are spread over
   `vm_*.rs` by topic.
7. **`jit.rs`** compiles hot functions and loops to machine code with
   Cranelift. Whenever it meets a case it does not know for sure, it bails
   out and the VM carries on. `DHRT_JIT=aus` turns it off.

`main.rs` dispatches the subcommands (`run`, `test`, `lsp`, `dap`, `mcp`,
`fmt`, `paket`, `doku`, `pruef` …).

## How a command is found

A call like `CIRCLE(x, y, r)` becomes an instruction carrying the name. At
run time `Vm::builtin_rufen` asks the **families** in turn -- the `try_*`
methods in `vm_dienste.rs`, `vm_geraete.rs`, `vm_system.rs`, `vm_gui.rs`,
`vm_grafik.rs`, `vm_ton.rs`, and last the pure commands in `builtins.rs`.
Every call site remembers the family that answered.

What the compiler and the tools know about a command (argument count,
parameter names, return type, description) lives in
`daten/builtin_index.json` and in the table rows of `docs/module-*.md`.
`dhrt doku prosa` collects those rows into `daten/builtin_prosa.json`. The
steps for a new command are in CLAUDE.md under "Built-ins erweitern".

## Values, classes, handles

- **`value.rs`**: `Value` is every run-time value -- number, text, array,
  map, object, tuple, function reference, handle. `Layout` is the layout of
  a class: its fields and its ancestors (the parent chain, then the
  interfaces it implements). `klasse_pruefen` keeps assignments to typed
  places honest.
- **`handle.rs`**: images, models, fonts, databases … are tagged handles. An
  invalid handle is an error naming the command; freeing is silent.
- Math types (`VEC2`, `MAT4`, `QUAT`) and `GELD` start neutral, their
  default lives in `model::neutrales_element`.

## Graphics, sound, interface

- **`graphics.rs`**: raylib. Every key query goes through `t_unten`/`t_neu`/
  `t_los` (swallowed key presses, `flanken.rs`).
- **`audio.rs`**: Kira on its own thread; `DHRT_NO_AUDIO=1` renders silently.
- **`gui.rs` and `gui_*.rs`**: the retained-mode module `gui`. Every widget
  has ONE geometry that drawing, hit testing, keyboard and screen reader all
  ask.

## Tools inside dhrt

| Command | File | What |
|---|---|---|
| `dhrt lsp` | `lsp.rs`, `symbole.rs` | language server for editors |
| `dhrt dap` | `dap.rs`, `vm_debug.rs` | debugger over the Debug Adapter Protocol |
| `dhrt mcp` | `mcp.rs` | MCP server for AI assistants |
| `dhrt test` | `pruefsammlung.rs` | the test collections |
| `dhrt pruef` | `pruef.rs` | checks the manual: code blocks, names, paths, translation |
| `dhrt doku` | `doku.rs` | generates files from the manual (descriptions, grammar) |
| `dhrt fmt` | `main.rs` | formats source code |

## Checking

Every check is a case in a collection: a program and what it should print
(`--- erwartet`), plus pictures, sounds, files, environment. The format is in
[werkzeuge.md](werkzeuge.md). Every case runs as its own `dhrt` process.

```
python rust/build_runtime.py --hardware --gegenprobe
rust/drachenhauch_runtime/target/gegenprobe/dhrt test tests/pruef/sprache/schnittstellen.dhtest
rust/drachenhauch_runtime/target/gegenprobe/dhrt pruef
```

The most important rule: **every new check comes with a counter-check
(Gegenprobe).** You break the ONE place your change touches, build, watch
the new case fail, and put the place back. A case that would be green without
the change proves nothing. The `--gegenprobe` profile builds without LTO in
about half a minute.

CI runs every collection on Windows (with graphics), Linux and macOS
(without graphics), plus `cargo check`/`cargo test` per system. A green run
on your own machine therefore says little.

## The rules in short

In full and with reasons in CLAUDE.md, "Regeln je Bereich". These are the
ones where something most often breaks silently:

- Messages are written in German; whoever changes one updates the English
  template in `daten/meldungen.en.txt` too (`dhrt pruef meldungen`).
- Whoever changes `docs/<file>.md` changes `docs/en/<file>.md` too.
- A new command needs an entry in `builtin_index.json` with a correct
  signature and a row in both manuals; its name follows
  [builtins-namen.md](builtins-namen.md).
- Whoever changes an arithmetic rule of the VM updates the machine code too
  (`tests/pruef/laufzeit/jit.dhtest`).
- Constant folding uses the same functions as the instructions
  (`vm::konstant_rechnen`).
- Towards programs the gui works in logical units (scale), only questions
  about the mouse use screen pixels.
- `MID$`/`INSTR` count from 0, `/` always returns a FLOAT.

## Where to start

- **Manual and examples:** an unclear sentence, a missing example, a
  translation. `dhrt pruef` tells you whether everything still fits.
- **A missing query:** if you find a gui setter without its getter
  (`GUI_…_GET`), that is a good first contribution -- small, easy to check,
  and tests need it.
- **A package** under `bibliotheken/`: Drachenhauch code, no Rust needed.
- **A module of your own** in Rust, without rebuilding dhrt:
  [eigene-module.md](eigene-module.md).

## Glossary

Words that keep coming up in the source, in commits and in CLAUDE.md:

| German | English | Where |
|---|---|---|
| Ausstieg, aussteigen | bail-out from machine code to the VM | `jit.rs` |
| Bau, bauen | build | `rust/build_runtime.py`, `bau.rs` |
| Befehl | command (built-in) or bytecode instruction | everywhere |
| Beilage | attached file of a test case or module | `pruefsammlung.rs`, `paket.json` |
| Bereich | region (a loop compiled to machine code), or a block in the editor | `jit.rs`, `symbole.rs` |
| Bild | frame (one screen update), also image | `graphics.rs`, gui |
| Fall | test case | `*.dhtest` |
| Fassung | release version (`2026.60`) | `docs/releases/` |
| Feld | array, or a field of a class | everywhere |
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
| Tafel | lookup table | everywhere |
| Vorfahren | ancestors (parent chain and interfaces) | `value.rs` |
| Vorgabe | default value | everywhere |
| Zweig | git branch | CLAUDE.md |
