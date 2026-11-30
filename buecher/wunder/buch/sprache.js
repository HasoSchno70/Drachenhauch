// `--lang en` fuer die Pruefwerkzeuge dieses Buchs (pruef_*.js): die Kapitel
// gehen durch dieselbe Uebersetzungsschicht wie beim Bau der englischen
// Ausgabe, die Programme liegen unter code_en/ (englisch.js).
//
//   const S = require("./sprache")(H);
//   S.H        das H, mit dem die Kapitel geladen werden
//   S.code     der Ordner der Programme (code bzw. code_en)
//   S.lang     "de" oder "en"
//   S.dhrt     der Pfad zu dhrt: das erste Argument, das keine Option ist
"use strict";
const fs = require("fs");
const path = require("path");

module.exports = function sprache(H) {
  const args = process.argv.slice(2);
  const li = args.indexOf("--lang");
  const lang = li >= 0 ? args[li + 1] : "de";
  const frei = args.filter((a, i) => !a.startsWith("--") && args[i - 1] !== "--lang");
  const dhrt = frei[0] || path.join(__dirname, "..", "..", "..", "rust", "drachenhauch_runtime",
    "target", "release", process.platform === "win32" ? "dhrt.exe" : "dhrt");
  if (lang === "de") return { H, code: path.join(__dirname, "..", "code"), lang, dhrt };
  const json = (p) => (fs.existsSync(p) ? JSON.parse(fs.readFileSync(p, "utf8")) : {});
  const kat = json(path.join(__dirname, "i18n", `${lang}.json`));
  const aus = json(path.join(__dirname, "i18n", `ausgaben.${lang}.json`));
  const e = require("./englisch");
  // Manche Werkzeuge reichen ein Proxy-H, das jede Funktion "hat"; wrap
  // sieht nur die eigenen Schluessel. Darum alle Bausteine ausdruecklich.
  const voll = {};
  for (const k of ["figure", "p", "pmix", "bullet", "bulletRich", "tip", "note", "warn", "code", "cmd",
    "table", "h1", "h2", "h3", "chapter", "part", "smallLabel", "sig"]) voll[k] = H[k] || (() => "");
  voll.PageBreak = H.PageBreak === undefined ? null : H.PageBreak;
  const H2 = require("./i18n").wrap(voll, kat, aus, { code: e.codeZeile, block: e.codeBlock, ausgabe: e.ausgabeZeile });
  return { H: H2, code: path.join(__dirname, "..", `code_${lang}`), lang, dhrt };
};
