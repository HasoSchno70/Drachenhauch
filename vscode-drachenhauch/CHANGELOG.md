# Changelog

## 2.1.0

- First version for the Visual Studio Marketplace and Open VSX.
- Finds `dhrt` by itself: the setting, then the PATH, then the folder the
  Drachenhauch installer uses (Windows, macOS, Linux).
- **Debugger** (`dhrt dap`, needs Drachenhauch 2026.61 or newer):
  breakpoints with condition, hit count and log message, stepping, locals,
  globals, call stack, watch expressions, setting variables, runtime errors
  pause on their line. F5 debugs the file in the editor, Ctrl+F5 runs it.
- **MCP server for Copilot** (`dhrt mcp`, VS Code 1.101 or newer, needs
  Drachenhauch 2026.61): tools `guide`, `commands`, `check`, `run`.
- New command **Drachenhauch: Run file** (▶ in the editor title).
- New command **Drachenhauch: Write the guide for AI assistants
  (AGENTS.md)** (`dhrt ki`).
- Settings and commands in English and German.
- Highlighting for `INTERFACE … END INTERFACE` and `IMPLEMENTS` (the
  language has interfaces since Drachenhauch 2026.61); the outline shows
  interfaces with their own symbol.
- Fix: a packaged `.vsix` left out `vscode-languageclient`, so the language
  server never started.

## 2.0.0

- The runtime is the language server (`dhrt lsp`); Python is no longer
  needed.
