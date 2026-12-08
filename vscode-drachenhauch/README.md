# Drachenhauch for VS Code

[Drachenhauch](https://hasoschno70.github.io/Drachenhauch/) is a modern
BASIC for 2D/3D games and desktop applications: strict types, classes,
lambdas, modules for graphics, sound, GUI, databases and networking, and a
native runtime (`dhrt`) for Windows, macOS and Linux.

This extension brings `.dh` files to VS Code:

- **Syntax highlighting** for every keyword and built-in command.
- **The language server of the runtime** (`dhrt lsp`): errors and warnings
  while you type, completion, hover documentation, go to definition, find
  references, outline.
- **A debugger** (`dhrt dap`): breakpoints (also with a condition, a hit
  count or a log message), step over/into/out, locals, globals and the call
  stack, watch expressions and the debug console, changing a variable while
  paused. F5 debugs the file in the editor, Ctrl+F5 runs it without
  stopping -- no `launch.json` needed.
- **Run the file** in a terminal with the ▶ button in the editor title.
- **Tools for AI assistants** (VS Code 1.101 or newer): the extension
  registers `dhrt mcp` as an MCP server, so Copilot can read the guide,
  look up commands, check code and run programs (with a picture of the
  window) instead of guessing.
- **A guide for AI assistants:** *Drachenhauch: Write the guide for AI
  assistants (AGENTS.md)* puts the language on one page into your project
  folder -- Copilot, Claude & co. then write Drachenhauch instead of guessing
  QBasic.

## Requirements

Drachenhauch itself: [download it](https://github.com/HasoSchno70/Drachenhauch/releases/latest)
(an installer on Windows, a `.dmg` on macOS, a `.tar.gz` on Linux). The
extension finds `dhrt` in the PATH or in the folder the installer uses; if it
lies elsewhere, enter its path in the setting `drachenhauch.dhrtPath`.

Without installing anything you can try the language in the
[playground](https://hasoschno70.github.io/Drachenhauch/spielwiese/index.html?lang=en).

## Settings

- `drachenhauch.dhrtPath` -- path to `dhrt` or `dhrt.exe`. Empty: search the
  PATH, then the installation folder.
- `drachenhauch.enableLanguageServer` -- `false` keeps only the syntax
  highlighting.

## Debugging

F5 in a `.dh` file starts the debugger right away. For arguments or a fixed
program, add a configuration of the type `drachenhauch` to `launch.json`:

```json
{
  "type": "drachenhauch",
  "request": "launch",
  "name": "Debug game",
  "program": "${workspaceFolder}/main.dh",
  "args": ["--level", "2"],
  "stopOnEntry": false
}
```

A runtime error pauses the program on its line, with the message and all
variables. `INPUT` is answered in the debug console.

## Commands

- **Drachenhauch: Run file** -- saves the file and runs it with
  `dhrt run` in a terminal named *Drachenhauch*.
- **Drachenhauch: Debug file** -- starts the debugger for the file in the
  editor (the same as F5 without a `launch.json`).
- **Drachenhauch: Write the guide for AI assistants (AGENTS.md)** -- runs
  `dhrt ki -o AGENTS.md` in the first workspace folder. The guide belongs to
  the installed version of the runtime.

## Links

- [Manual](https://hasoschno70.github.io/Drachenhauch/en/index.html)
- [Source code and issues](https://github.com/HasoSchno70/Drachenhauch)
- [Language server](https://hasoschno70.github.io/Drachenhauch/en/lsp.html)
  -- the same server works in every editor that speaks LSP.

## Development

The extension lives in the Drachenhauch repository under
[`vscode-drachenhauch/`](https://github.com/HasoSchno70/Drachenhauch/tree/main/vscode-drachenhauch);
how it is built, tested and published is described in the
[language server chapter](https://hasoschno70.github.io/Drachenhauch/en/lsp.html).
