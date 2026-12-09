// Rauchtest der gepackten Erweiterung, ohne VS Code:
//
//     node test/rauch.js <ausgepacktes-vsix/extension> [dhrt]
//
// Laedt extension.js aus dem AUSGEPACKTEN .vsix mit einem nachgebauten
// Modul `vscode` und prueft, was ohne Editor pruefbar ist: dass die
// Abhaengigkeiten im Paket liegen (bis 2026-12 liess .vscodeignore
// node_modules weg -- der Sprachserver startete nie), dass activate jeden
// Befehl aus package.json anmeldet, dass der Client `<dhrt> lsp` starten
// wuerde und der Debugger `<dhrt> dap` (F5 ohne launch.json nimmt die Datei
// im Editor), dazu der MCP-Server `<dhrt> mcp` fuer die KI-Assistenten. Der LanguageClient selbst ist eine Attrappe (er braucht weit mehr
// von VS Code); den Server prueft tests/pruef/werkzeugkette/dhrt_lsp.dhtest,
// den Adapter dhrt_dap.dhtest.
"use strict";
const Module = require("module");
const path = require("path");
const fs = require("fs");

const ext = path.resolve(process.argv[2] || ".");
const dhrt = process.argv[3];
let fehler = 0;
const pruefe = (gut, was) => {
  console.log((gut ? "ok    " : "FEHL  ") + was);
  if (!gut) fehler++;
};

const registriert = [];
const debugAnbieter = {};
const debugFabriken = {};
const mcpAnbieter = {};
const meldungen = [];
const einstellungen = { dhrtPath: dhrt || "", enableLanguageServer: !!dhrt };
const vscode = {
  workspace: {
    getConfiguration: () => ({ get: (k, v) => (k in einstellungen ? einstellungen[k] : v) }),
    workspaceFolders: [{ uri: { fsPath: ext } }],
    createFileSystemWatcher: () => ({ dispose() {}, onDidCreate() {}, onDidChange() {}, onDidDelete() {} }),
    onDidChangeConfiguration: () => ({ dispose() {} }),
    onDidChangeTextDocument: () => ({ dispose() {} }),
    onDidOpenTextDocument: () => ({ dispose() {} }),
    onDidCloseTextDocument: () => ({ dispose() {} }),
    onDidSaveTextDocument: () => ({ dispose() {} }),
    textDocuments: [],
  },
  window: {
    showErrorMessage: (m) => meldungen.push(m),
    showWarningMessage: (m) => meldungen.push(m),
    createOutputChannel: () => ({ appendLine() {}, append() {}, show() {}, dispose() {}, replace() {}, clear() {} }),
    terminals: [],
    activeTextEditor: undefined,
  },
  debug: {
    registerDebugConfigurationProvider: (typ, a) => { debugAnbieter[typ] = a; return { dispose() {} }; },
    registerDebugAdapterDescriptorFactory: (typ, f) => { debugFabriken[typ] = f; return { dispose() {} }; },
    startDebugging: async () => true,
  },
  lm: {
    registerMcpServerDefinitionProvider: (id, a) => { mcpAnbieter[id] = a; return { dispose() {} }; },
  },
  McpStdioServerDefinition: class { constructor(label, command, args) { this.label = label; this.command = command; this.args = args; } },
  DebugAdapterExecutable: class { constructor(command, args) { this.command = command; this.args = args; } },
  commands: {
    registerCommand: (id) => { registriert.push(id); return { dispose() {} }; },
    executeCommand: async () => undefined,
  },
  env: { language: "en" },
  version: "1.95.0",
};

// Der Client als Attrappe: haelt fest, womit er gestartet wuerde.
const gestartet = [];
class LanguageClient {
  constructor(id, name, server) { this.server = server; }
  async start() { gestartet.push(this.server.run); }
  async stop() {}
}
const attrappe = { LanguageClient, TransportKind: { stdio: 0 } };

// Nur `vscode` und der Client werden ersetzt; alles andere MUSS aus dem
// Paket kommen.
const laden = Module._load;
Module._load = function (anfrage, eltern, ...rest) {
  if (anfrage === "vscode") return vscode;
  if (anfrage === "vscode-languageclient/node") return attrappe;
  return laden.call(this, anfrage, eltern, ...rest);
};

const pkg = JSON.parse(fs.readFileSync(path.join(ext, "package.json"), "utf8"));
let aufgeloest = "";
try { aufgeloest = require.resolve("vscode-languageclient/node", { paths: [ext] }); } catch (e) { /* fehlt */ }
pruefe(aufgeloest.startsWith(path.join(ext, "node_modules")), "vscode-languageclient/node liegt im Paket");
pruefe(!fs.existsSync(path.join(ext, "node_modules", "@vscode", "vsce")), "Werkzeuge (devDependencies) liegen nicht im Paket");
pruefe(fs.existsSync(path.join(ext, pkg.icon)), "Symbol " + pkg.icon);

let mod;
try {
  mod = require(path.join(ext, "extension.js"));
  pruefe(true, "extension.js laedt");
} catch (e) {
  pruefe(false, "extension.js laedt: " + e.message);
  process.exit(1);
}

const kontext = { subscriptions: [] };
mod.activate(kontext);
for (const c of pkg.contributes.commands) {
  pruefe(registriert.includes(c.command), "Befehl " + c.command + " angemeldet");
}

const dbg = (pkg.contributes.debuggers || [])[0] || {};
pruefe(dbg.type === "drachenhauch", "Debugger drachenhauch in package.json");
pruefe(!!debugAnbieter[dbg.type], "Konfigurationsanbieter angemeldet");
pruefe(!!debugFabriken[dbg.type], "Adapter-Fabrik angemeldet");
pruefe(!(pkg.contributes.keybindings || []).some((k) => k.key === "f5"), "F5 bleibt dem Debugger");
if (debugAnbieter[dbg.type]) {
  const a = debugAnbieter[dbg.type];
  vscode.window.activeTextEditor = { document: { languageId: "drachenhauch" } };
  const k = a.resolveDebugConfiguration(undefined, {});
  pruefe(k && k.type === "drachenhauch" && k.request === "launch" && k.program === "${file}",
    "F5 ohne launch.json nimmt die Datei im Editor");
  vscode.window.activeTextEditor = undefined;
  const n = meldungen.length;
  pruefe(a.resolveDebugConfiguration(undefined, {}) === undefined && meldungen.length === n + 1,
    "ohne Datei kein Start, eine Meldung");
  meldungen.length = n;
  const eigene = { type: "drachenhauch", request: "launch", name: "x", program: "spiel.dh", args: ["1"] };
  pruefe(a.resolveDebugConfiguration(undefined, Object.assign({}, eigene)).program === "spiel.dh",
    "eine eigene Konfiguration bleibt");
}

const mcp = (pkg.contributes.mcpServerDefinitionProviders || [])[0] || {};
pruefe(!!mcp.id && !!mcpAnbieter[mcp.id], "MCP-Anbieter " + mcp.id + " angemeldet");

if (dhrt) {
  const d = debugFabriken.drachenhauch && debugFabriken.drachenhauch.createDebugAdapterDescriptor({});
  pruefe(d && d.command === dhrt && JSON.stringify(d.args) === '["dap"]', "Debugger startet <dhrt> dap");
  pruefe(mod.dhrtPfad() === dhrt, "dhrtPfad nimmt die Einstellung");
  einstellungen.dhrtPath = "";
  const gefunden = mod.dhrtPfad();
  pruefe(gefunden !== "", "dhrtPfad ohne Einstellung: " + gefunden);
}

(async () => {
  await new Promise((r) => setTimeout(r, 50));
  if (dhrt && mcpAnbieter[mcp.id]) {
    const defs = await mcpAnbieter[mcp.id].provideMcpServerDefinitions();
    const d0 = (defs || [])[0] || {};
    // Die Einstellung ist hier schon geleert (oben): dhrt kommt aus der Suche.
    pruefe(d0.command === mod.dhrtPfad() && JSON.stringify(d0.args) === '["mcp"]', "MCP-Server ist <dhrt> mcp");
  }
  if (dhrt) {
    const s = gestartet[0] || {};
    pruefe(s.command === dhrt && JSON.stringify(s.args) === '["lsp"]', "Client startet <dhrt> lsp");
    pruefe(meldungen.length === 0, "keine Fehlermeldung" + (meldungen.length ? ": " + meldungen.join(" | ") : ""));
    await mod.deactivate();
  }
  console.log(fehler === 0 ? "alles gut" : fehler + " Fehler");
  process.exit(fehler === 0 ? 0 : 1);
})();
