# Changelog

## 2.1.0

- First version for the Visual Studio Marketplace and Open VSX.
- Finds `dhrt` by itself: the setting, then the PATH, then the folder the
  Drachenhauch installer uses (Windows, macOS, Linux).
- New command **Drachenhauch: Run file** (F5, ▶ in the editor title).
- New command **Drachenhauch: Write the guide for AI assistants
  (AGENTS.md)** (`dhrt ki`).
- Settings and commands in English and German.
- Fix: a packaged `.vsix` left out `vscode-languageclient`, so the language
  server never started.

## 2.0.0

- The runtime is the language server (`dhrt lsp`); Python is no longer
  needed.
