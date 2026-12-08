// Rauchtest der gepackten Erweiterung, ohne VS Code:
//
//     node test/rauch.js <ausgepacktes-vsix/extension> [dhrt]
//
// Laedt extension.js aus dem AUSGEPACKTEN .vsix mit einem nachgebauten
// Modul `vscode` und prueft, was ohne Editor pruefbar ist: dass die
// Abhaengigkeiten im Paket liegen (bis 2026-12 liess .vscodeignore
// node_modules weg -- der Sprachserver startete nie), dass activate jeden
// Befehl aus package.json anmeldet, und dass der Client `<dhrt> lsp` starten
// wuerde. Der LanguageClient selbst ist eine Attrappe (er braucht weit mehr
// von VS Code); den Server prueft tests/pruef/werkzeugkette/dhrt_lsp.dhtest.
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
  },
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

if (dhrt) {
  pruefe(mod.dhrtPfad() === dhrt, "dhrtPfad nimmt die Einstellung");
  einstellungen.dhrtPath = "";
  const gefunden = mod.dhrtPfad();
  pruefe(gefunden !== "", "dhrtPfad ohne Einstellung: " + gefunden);
}

(async () => {
  await new Promise((r) => setTimeout(r, 50));
  if (dhrt) {
    const s = gestartet[0] || {};
    pruefe(s.command === dhrt && JSON.stringify(s.args) === '["lsp"]', "Client startet <dhrt> lsp");
    pruefe(meldungen.length === 0, "keine Fehlermeldung" + (meldungen.length ? ": " + meldungen.join(" | ") : ""));
    await mod.deactivate();
  }
  console.log(fehler === 0 ? "alles gut" : fehler + " Fehler");
  process.exit(fehler === 0 ? 0 : 1);
})();
