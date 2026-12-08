// VS-Code-Client fuer den Drachenhauch-Language-Server.
//
// Startet `dhrt lsp` (stdio) und verbindet ihn als LanguageClient -- die
// Runtime IST der Sprachserver, Python braucht es dafuer seit 2026-09-06
// nicht mehr (Weg A aus docs/intern/entwurf-python-abbau.md). Syntax-Highlighting kommt aus der TextMate-Grammatik und
// laeuft auch ohne Server; der Server liefert Diagnostics/Completion/Hover/
// Goto-Definition/References/Outline.
//
// Seit der Veroeffentlichung im Marketplace (2026-12) sucht die Erweiterung
// dhrt selbst: Einstellung, PATH, dann die Orte, an die die Installer es
// legen -- der Windows-Installer traegt sich nur auf Wunsch in den PATH ein,
// und wer die Erweiterung aus dem Marketplace holt, hat keine Einstellung
// gesetzt. Dazu zwei Befehle: die Datei ausfuehren und den Leitfaden fuer
// KI-Assistenten (`dhrt ki`) ins Projekt schreiben.
//
// Der Debugger ist `dhrt dap` (Debug Adapter Protocol ueber stdio): die
// Erweiterung sagt VS Code nur, womit er startet, und fuellt eine fehlende
// Konfiguration mit der Datei im Editor -- F5 ohne launch.json debuggt sie,
// Strg+F5 schickt noDebug und laesst sie durchlaufen.
//
// Fuer KI-Assistenten im Editor (Copilot) meldet sie `dhrt mcp` als
// MCP-Server an -- die Schnittstelle gibt es erst seit VS Code 1.101, in
// aelteren Fassungen bleibt es still beim Rest.

const fs = require("fs");
const os = require("os");
const path = require("path");
const vscode = require("vscode");
const { workspace, window, commands, env, debug, DebugAdapterExecutable } = vscode;
const { LanguageClient, TransportKind } = require("vscode-languageclient/node");

let client;

// Die Settings, die den Server-Prozess selbst betreffen (Pfad/Modul/Ein-Aus).
// Aendert sich eine davon, muss der Client neu gestartet werden -- vorher
// gab es dafuer keine Reaktion: nach einem "Server konnte nicht starten"-
// Fehler half nur ein manueller Fenster-Reload, ohne jeden Hinweis darauf,
// dass genau das noetig waere (Review-Fund).
const _RESTART_KEYS = [
  "drachenhauch.dhrtPath",
  "drachenhauch.enableLanguageServer",
];

const _deutsch = () => (env.language || "").toLowerCase().startsWith("de");

// Die Orte, an die die Installer dhrt legen (installer/Drachenhauch-IDE.iss:
// {autopf}\Drachenhauch-IDE, also Program Files oder -- ohne Adminrechte --
// %LOCALAPPDATA%\Programs; macOS: das Bundle; Linux: install.sh nach
// ~/.local/bin).
function _installationsorte() {
  const home = os.homedir();
  if (process.platform === "win32") {
    const orte = [];
    for (const v of ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]) {
      if (process.env[v]) orte.push(path.join(process.env[v], "Drachenhauch-IDE", "dhrt.exe"));
    }
    if (process.env.LOCALAPPDATA) {
      orte.push(path.join(process.env.LOCALAPPDATA, "Programs", "Drachenhauch-IDE", "dhrt.exe"));
    }
    return orte;
  }
  if (process.platform === "darwin") {
    return [
      "/Applications/Drachenhauch.app/Contents/MacOS/dhrt",
      path.join(home, "Applications", "Drachenhauch.app", "Contents", "MacOS", "dhrt"),
    ];
  }
  return [path.join(home, ".local", "bin", "dhrt"), "/usr/local/bin/dhrt"];
}

function _imPath(name) {
  const endungen = process.platform === "win32" ? [".exe", ".cmd", ""] : [""];
  for (const ordner of (process.env.PATH || "").split(path.delimiter)) {
    if (!ordner) continue;
    for (const e of endungen) {
      const p = path.join(ordner, name + e);
      if (fs.existsSync(p)) return p;
    }
  }
  return undefined;
}

// Der Pfad zu dhrt: eine eigene Einstellung gewinnt; sonst PATH, dann die
// Installationsorte; findet sich nichts, bleibt "dhrt" (die Fehlermeldung
// sagt dann, was zu tun ist).
function dhrtPfad() {
  const cfg = workspace.getConfiguration("drachenhauch");
  const eigen = (cfg.get("dhrtPath", "") || "").trim();
  if (eigen && eigen !== "dhrt") return eigen;
  return _imPath("dhrt") || _installationsorte().find((p) => fs.existsSync(p)) || "dhrt";
}

function _buildClient() {
  const dhrt = dhrtPfad();

  // cwd = erster Workspace-Ordner: relative IMPORT-Pfade einer Datei ohne
  // eigene URI loesen sich dann wenigstens gegen das Projekt auf.
  const folder =
    workspace.workspaceFolders && workspace.workspaceFolders.length
      ? workspace.workspaceFolders[0].uri.fsPath
      : undefined;

  const serverOptions = {
    run: { command: dhrt, args: ["lsp"], transport: TransportKind.stdio, options: { cwd: folder } },
    debug: { command: dhrt, args: ["lsp"], transport: TransportKind.stdio, options: { cwd: folder } },
  };

  const clientOptions = {
    documentSelector: [{ scheme: "file", language: "drachenhauch" }],
    synchronize: {
      fileEvents: workspace.createFileSystemWatcher("**/*.dh"),
    },
  };

  return new LanguageClient(
    "drachenhauch",
    "Drachenhauch Language Server",
    serverOptions,
    clientOptions
  );
}

async function _startClient() {
  const cfg = workspace.getConfiguration("drachenhauch");
  if (cfg.get("enableLanguageServer", true) === false) {
    return; // nur Syntax-Highlighting
  }
  client = _buildClient();
  try {
    await client.start();
  } catch (err) {
    window.showErrorMessage(
      _deutsch()
        ? "Der Drachenhauch-Sprachserver startet nicht: " + err.message +
            " -- ist Drachenhauch installiert? Sonst den Pfad zu dhrt in der Einstellung drachenhauch.dhrtPath eintragen."
        : "The Drachenhauch language server does not start: " + err.message +
            " -- is Drachenhauch installed? Otherwise enter the path to dhrt in the setting drachenhauch.dhrtPath."
    );
  }
}

async function _stopClient() {
  if (!client) {
    return;
  }
  const c = client;
  client = undefined;
  await c.stop();
}

async function _restartClient() {
  await _stopClient();
  await _startClient();
}

// Ein Argument fuer die Shell des Terminals in Anfuehrungszeichen.
function _quote(s) {
  if (process.platform === "win32") return "'" + s.replace(/'/g, "''") + "'";
  return "'" + s.replace(/'/g, "'\\''") + "'";
}

// Die Datei im Editor speichern und im Terminal mit `dhrt run` starten.
async function runFile() {
  const ed = window.activeTextEditor;
  if (!ed || ed.document.languageId !== "drachenhauch") {
    window.showWarningMessage(_deutsch() ? "Keine Drachenhauch-Datei offen." : "No Drachenhauch file is open.");
    return;
  }
  if (ed.document.isDirty) await ed.document.save();
  const datei = ed.document.uri.fsPath;
  let t = window.terminals.find((x) => x.name === "Drachenhauch");
  if (!t) t = window.createTerminal({ name: "Drachenhauch", cwd: path.dirname(datei) });
  t.show(true);
  // PowerShell braucht & vor einem Programm in Anfuehrungszeichen.
  const vorn = process.platform === "win32" ? "& " : "";
  t.sendText(vorn + _quote(dhrtPfad()) + " run " + _quote(datei));
}

// Die Konfiguration fuer die Datei im Editor (F5 ohne launch.json).
function _dateiKonfiguration(datei) {
  return {
    type: "drachenhauch",
    request: "launch",
    name: _deutsch() ? "Drachenhauch-Datei debuggen" : "Debug Drachenhauch file",
    program: datei,
  };
}

// Fuellt, was fehlt: ohne launch.json kommt eine leere Konfiguration an.
const debugKonfiguration = {
  resolveDebugConfiguration(_ordner, konf) {
    if (!konf.type && !konf.request && !konf.name) {
      const ed = window.activeTextEditor;
      if (ed && ed.document.languageId === "drachenhauch") {
        konf = Object.assign(konf, _dateiKonfiguration("${file}"));
      }
    }
    if (!konf.program) {
      window.showErrorMessage(
        _deutsch()
          ? "Keine .dh-Datei zum Debuggen: eine Datei öffnen oder \"program\" in launch.json eintragen."
          : "No .dh file to debug: open one or set \"program\" in launch.json."
      );
      return undefined; // bricht den Start ab
    }
    return konf;
  },
};

// Der Adapter ist die Laufzeit selbst.
const debugAdapter = {
  createDebugAdapterDescriptor() {
    return new DebugAdapterExecutable(dhrtPfad(), ["dap"]);
  },
};

// Die Datei im Editor debuggen (Befehl und Knopf in der Titelleiste).
async function debugFile() {
  const ed = window.activeTextEditor;
  if (!ed || ed.document.languageId !== "drachenhauch") {
    window.showWarningMessage(_deutsch() ? "Keine Drachenhauch-Datei offen." : "No Drachenhauch file is open.");
    return;
  }
  if (ed.document.isDirty) await ed.document.save();
  const ordner = workspace.getWorkspaceFolder(ed.document.uri);
  await debug.startDebugging(ordner, _dateiKonfiguration(ed.document.uri.fsPath));
}

// `dhrt mcp` als MCP-Server fuer die KI-Assistenten des Editors.
const mcpAnbieter = {
  provideMcpServerDefinitions: async () => [
    new vscode.McpStdioServerDefinition("Drachenhauch", dhrtPfad(), ["mcp"]),
  ],
};

function _mcpAnmelden(context) {
  const lm = vscode.lm;
  if (!lm || typeof lm.registerMcpServerDefinitionProvider !== "function" || !vscode.McpStdioServerDefinition) return;
  context.subscriptions.push(lm.registerMcpServerDefinitionProvider("drachenhauch.mcp", mcpAnbieter));
}

// `dhrt ki -o AGENTS.md` im ersten Workspace-Ordner: der Leitfaden fuer
// KI-Assistenten in der Fassung der installierten Laufzeit.
async function writeAiGuide() {
  const ordner = workspace.workspaceFolders && workspace.workspaceFolders[0];
  if (!ordner) {
    window.showWarningMessage(_deutsch() ? "Erst einen Ordner öffnen." : "Open a folder first.");
    return;
  }
  const ziel = path.join(ordner.uri.fsPath, "AGENTS.md");
  if (fs.existsSync(ziel)) {
    const ja = _deutsch() ? "Ersetzen" : "Replace";
    const wahl = await window.showWarningMessage(
      _deutsch() ? "AGENTS.md gibt es schon. Ersetzen?" : "AGENTS.md exists already. Replace it?",
      { modal: true },
      ja
    );
    if (wahl !== ja) return;
  }
  const { execFile } = require("child_process");
  execFile(dhrtPfad(), ["ki", "-o", ziel], { cwd: ordner.uri.fsPath }, async (err, _out, errText) => {
    if (err) {
      window.showErrorMessage((_deutsch() ? "dhrt ki ist gescheitert: " : "dhrt ki failed: ") + (errText || err.message));
      return;
    }
    const doc = await workspace.openTextDocument(ziel);
    window.showTextDocument(doc);
  });
}

function activate(context) {
  _startClient();
  _mcpAnmelden(context);

  context.subscriptions.push(
    commands.registerCommand("drachenhauch.runFile", runFile),
    commands.registerCommand("drachenhauch.debugFile", debugFile),
    debug.registerDebugConfigurationProvider("drachenhauch", debugKonfiguration),
    debug.registerDebugAdapterDescriptorFactory("drachenhauch", debugAdapter),
    commands.registerCommand("drachenhauch.writeAiGuide", writeAiGuide),
    workspace.onDidChangeConfiguration((e) => {
      if (_RESTART_KEYS.some((k) => e.affectsConfiguration(k))) {
        _restartClient();
      }
    })
  );
}

function deactivate() {
  return _stopClient();
}

module.exports = { activate, deactivate, dhrtPfad, debugKonfiguration, debugAdapter, mcpAnbieter };
