// Echttest der Erweiterung im installierten VS Code (nicht in der CI):
//
//     node test/echt.js <dhrt> [erweiterung] [code]
//
// <dhrt>        die Laufzeit, die getestet wird (braucht `dhrt dap`)
// [erweiterung] der Ordner der Erweiterung -- Vorgabe dieser Ordner; fuer das
//               gepackte Paket das ausgepackte .vsix (`.../extension`)
// [code]        VS Code selbst (Code.exe); Vorgabe: die ueblichen Orte
//
// VS Code startet mit eigenem Profil in einem Ordner auf Zeit (Einstellungen
// und Erweiterungen des Nutzers bleiben unberuehrt) und laesst
// test/echt/suite.js laufen; ein Fenster geht dabei kurz auf.
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");
const { spawnSync } = require("child_process");

const dhrt = process.argv[2];
if (!dhrt || !fs.existsSync(dhrt)) {
  console.error("aufruf: node test/echt.js <dhrt> [erweiterung] [code]");
  process.exit(2);
}
const ext = path.resolve(process.argv[3] || path.join(__dirname, ".."));

function codeFinden() {
  const orte = [];
  if (process.platform === "win32") {
    if (process.env.LOCALAPPDATA) orte.push(path.join(process.env.LOCALAPPDATA, "Programs", "Microsoft VS Code", "Code.exe"));
    if (process.env.ProgramFiles) orte.push(path.join(process.env.ProgramFiles, "Microsoft VS Code", "Code.exe"));
  } else if (process.platform === "darwin") {
    orte.push("/Applications/Visual Studio Code.app/Contents/MacOS/Electron");
  } else {
    orte.push("/usr/share/code/code", "/usr/bin/code");
  }
  return orte.find((p) => fs.existsSync(p));
}
const code = process.argv[4] || codeFinden();
if (!code) {
  console.error("VS Code nicht gefunden -- den Pfad als drittes Argument angeben");
  process.exit(2);
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "dh-vscode-"));
const ws = path.join(tmp, "ws");
const user = path.join(tmp, "user");
fs.mkdirSync(ws);
fs.mkdirSync(path.join(user, "User"), { recursive: true });
fs.writeFileSync(path.join(ws, "prog.dh"), 'DIM a AS INTEGER\na = 5\nPRINT "hallo"\na = a + 1\nPRINT "a = "; a\n');
fs.writeFileSync(path.join(ws, "fehler.dh"), 'DIM x AS INTEGER\nx = "Text"\nPRINT ABS(-1)\n');
fs.writeFileSync(path.join(user, "User", "settings.json"), JSON.stringify({
  "drachenhauch.dhrtPath": path.resolve(dhrt),
  "workbench.startupEditor": "none",
  "security.workspace.trust.enabled": false,
  "debug.openDebug": "neverOpen",
  "debug.internalConsoleOptions": "neverOpen",
  "chat.disableAIFeatures": true,
}, null, 2));
const log = path.join(tmp, "ergebnis.txt");

const r = spawnSync(code, [
  "--user-data-dir=" + user,
  "--extensions-dir=" + path.join(tmp, "exts"),
  "--disable-extensions",
  "--extensionDevelopmentPath=" + ext,
  "--extensionTestsPath=" + path.join(__dirname, "echt", "suite.js"),
  "--new-window", "--skip-welcome", "--skip-release-notes",
  ws,
], { env: Object.assign({}, process.env, { DH_ECHT_LOG: log }), timeout: 180000, stdio: "ignore" });

const text = fs.existsSync(log) ? fs.readFileSync(log, "utf8") : "kein Protokoll (VS Code: " + (r.error ? r.error.message : "Rueckgabe " + r.status) + ")\n";
process.stdout.write(text);
fs.rmSync(tmp, { recursive: true, force: true });
process.exit(text.trimEnd().endsWith("alles gut") ? 0 : 1);
