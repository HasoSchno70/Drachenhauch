// Laeuft IN VS Code (Extension Development Host), gestartet von test/echt.js.
// Prueft die Erweiterung am echten Editor: Sprache, Befehle, Sprachserver
// (Diagnose, Hover), Debugger mit F5 ohne launch.json (Haltepunkt, Stapel,
// Variablen, Ausdruck, Weiter) und Strg+F5 ohne Halt. Das Protokoll geht
// nach DH_ECHT_LOG, die letzte Zeile ist "alles gut" oder "<n> Fehler".
"use strict";
const vscode = require("vscode");
const path = require("path");
const fs = require("fs");

const warten = (ms) => new Promise((r) => setTimeout(r, ms));
async function bis(bed, ms) {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) {
    const v = await bed();
    if (v) return v;
    await warten(100);
  }
  return undefined;
}

exports.run = async function () {
  const log = [];
  let fehler = 0;
  const pruefe = (gut, was) => {
    log.push((gut ? "ok    " : "FEHL  ") + was);
    if (!gut) fehler++;
  };
  try {
    const ws = vscode.workspace.workspaceFolders[0].uri.fsPath;
    const doc = await vscode.workspace.openTextDocument(path.join(ws, "prog.dh"));
    await vscode.window.showTextDocument(doc);
    pruefe(doc.languageId === "drachenhauch", "Sprache " + doc.languageId);
    const ext = vscode.extensions.getExtension("drachenhauch.drachenhauch");
    pruefe(!!(await bis(() => ext && ext.isActive, 10000)), "Erweiterung aktiv");
    const cmds = await vscode.commands.getCommands(true);
    for (const c of ext.packageJSON.contributes.commands) {
      pruefe(cmds.includes(c.command), "Befehl " + c.command);
    }

    // Sprachserver
    const fdoc = await vscode.workspace.openTextDocument(path.join(ws, "fehler.dh"));
    await vscode.window.showTextDocument(fdoc);
    const diags = await bis(() => {
      const d = vscode.languages.getDiagnostics(fdoc.uri);
      return d.length ? d : undefined;
    }, 20000);
    pruefe(!!diags && diags[0].range.start.line === 1, "Diagnose in Zeile 2" + (diags ? ": " + diags[0].message : ""));
    const hover = await vscode.commands.executeCommand("vscode.executeHoverProvider", fdoc.uri, new vscode.Position(2, 7));
    const htext = (hover || []).map((h) => h.contents.map((c) => c.value || c).join(" ")).join(" ");
    pruefe(htext.includes("ABS("), "Hover zu ABS: " + htext.slice(0, 60).replace(/\s+/g, " "));

    // Debugger: F5 ohne launch.json, Haltepunkt in Zeile 4
    await vscode.window.showTextDocument(doc);
    const nachrichten = [];
    vscode.debug.registerDebugAdapterTrackerFactory("drachenhauch", {
      createDebugAdapterTracker: () => ({ onDidSendMessage: (m) => nachrichten.push(m) }),
    });
    const ereignis = (name) => nachrichten.find((m) => m.type === "event" && m.event === name);
    const ausgabe = () => nachrichten.filter((m) => m.event === "output" && m.body.category === "stdout")
      .map((m) => m.body.output).join("").replace(/\r?\n/g, "|");
    vscode.debug.addBreakpoints([new vscode.SourceBreakpoint(new vscode.Location(doc.uri, new vscode.Position(3, 0)))]);
    await vscode.commands.executeCommand("workbench.action.debug.start");
    const halt = await bis(() => ereignis("stopped"), 20000);
    pruefe(!!halt && halt.body.reason === "breakpoint", "F5 haelt am Haltepunkt");
    const s = vscode.debug.activeDebugSession;
    pruefe(!!s && s.type === "drachenhauch" && path.basename(s.configuration.program || "") === "prog.dh",
      "F5 ohne launch.json debuggt die Datei im Editor");
    if (s && halt) {
      const f = (await s.customRequest("stackTrace", { threadId: 1 })).stackFrames[0];
      pruefe(path.basename(f.source.path) === "prog.dh" && f.line === 4, "Stapel prog.dh:" + f.line);
      const sc = await s.customRequest("scopes", { frameId: f.id });
      const vars = await s.customRequest("variables", { variablesReference: sc.scopes[sc.scopes.length - 1].variablesReference });
      const a = vars.variables.find((v) => v.name === "a");
      pruefe(!!a && a.value === "5", "Variable a = " + (a && a.value));
      const ev = await s.customRequest("evaluate", { expression: "a * 2", context: "watch", frameId: f.id });
      pruefe(ev.result === "10", "Ausdruck a * 2 = " + ev.result);
      await s.customRequest("continue", { threadId: 1 });
    }
    pruefe(!!(await bis(() => ereignis("terminated"), 20000)), "Programm endet");
    pruefe(ausgabe() === "hallo|a = 6|", "Ausgabe " + ausgabe());
    await bis(() => !vscode.debug.activeDebugSession, 10000);

    // Strg+F5: ohne Halt
    nachrichten.length = 0;
    await vscode.commands.executeCommand("workbench.action.debug.run");
    pruefe(!!(await bis(() => ereignis("terminated"), 20000)) && !ereignis("stopped"), "Strg+F5 laeuft ohne Halt durch");
    pruefe(ausgabe() === "hallo|a = 6|", "Ausgabe ohne Halt " + ausgabe());
  } catch (e) {
    pruefe(false, "Ausnahme " + ((e && e.stack) || e));
  }
  log.push(fehler === 0 ? "alles gut" : fehler + " Fehler");
  fs.writeFileSync(process.env.DH_ECHT_LOG, log.join("\n") + "\n");
};
