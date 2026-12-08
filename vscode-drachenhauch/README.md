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
- **Run the file** with F5 or the ▶ button in the editor title.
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

## Commands

- **Drachenhauch: Run file** (F5) -- saves the file and runs it with
  `dhrt run` in a terminal named *Drachenhauch*.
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
