// Liest Programme aus ../code/, damit das Buch sie nicht abschreibt.
//
// Ein abgeschriebenes Programm veraltet still: Wer die Datei verbessert,
// vergisst den Abdruck. Darum holen die Kapitel ihren Code hier -- ganz,
// als Ausschnitt oder (in den Loesungen) nur die Stellen zwischen
// `' >>> neu` und `' <<< neu`. Was im Buch steht, ist damit immer das, was
// die Pruefsammlung laufen laesst.
//
// Die englische Ausgabe (`--lang en` beim Bau und in den Pruefwerkzeugen)
// zeigt die Programme aus ../code_en/ (englisch.js): mit englischen Namen,
// Kommentaren und Umbruechen. Die Kapitel nennen weiter die deutschen
// Dateien und Ankerzeilen; gesucht wird im deutschen Text, ausgeschnitten
// das Gegenstueck im englischen (die Karte aus englisch.js sagt, welche
// englischen Zeilen zu einer deutschen gehoeren). Ein so gelesener Block
// traegt `fertig` -- die Uebersetzungsschicht laesst ihn, wie er ist.
//
// Liegt bewusst NICHT in content/: der Buchbau laedt jede .js dort als
// Kapitel.
"use strict";
const fs = require("fs");
const path = require("path");

const CODE = path.join(__dirname, "..", "code");
const _li = process.argv.indexOf("--lang");
const ENGLISCH = _li >= 0 && process.argv[_li + 1] === "en";
const E = ENGLISCH ? require("./englisch") : null;

function deutsch(rel) {
  return fs.readFileSync(path.join(CODE, rel), "utf8")
    .replace(/\r/g, "").replace(/\n+$/, "").split("\n");
}

// Die deutschen Zeilen a..b (einschliesslich) in der Sprache des Buchs.
function ausschnitt(rel, a, b) {
  if (!E) return deutsch(rel).slice(a, b + 1);
  if (!/\.dh$/.test(rel)) return deutsch(rel).slice(a, b + 1);   // Shader
  const en = E.englischeDatei(rel);
  const z = en.zeilen.slice(en.karte[a][0], en.karte[b][1] + 1);
  z.fertig = true;
  return z;
}
const fertig = (z) => { if (E) z.fertig = true; return z; };

function zeilen(rel) {
  return fertig(ausschnitt(rel, 0, deutsch(rel).length - 1));
}

// Ohne die Kopfkommentare (die stehen im Text schon als Prosa).
function ohneKopf(rel) {
  const z = deutsch(rel);
  let i = 0;
  while (i < z.length && (z[i].startsWith("'") || z[i].trim() === "")) i++;
  return ausschnitt(rel, i, z.length - 1);
}

// Von der ersten Zeile, die (ohne Einrueckung) mit `von` beginnt, bis
// einschliesslich der `n`-ten Zeile danach, die mit `bis` beginnt (fuer
// verschachtelte Schleifen: das zweite NEXT). Die gemeinsame Einrueckung
// faellt weg, damit ein Stueck aus einer Schleife links im Kasten steht.
function stueck(rel, von, bis, n = 1) {
  const z = deutsch(rel);
  const a = z.findIndex((x) => x.trim().startsWith(von));
  if (a < 0) throw new Error(`${rel}: Anfang nicht gefunden: ${von}`);
  let b = a;
  if (bis !== undefined) {
    let gefunden = 0;
    b = z.findIndex((x, i) => i > a && x.trim().startsWith(bis) && ++gefunden === n);
    if (b < 0) throw new Error(`${rel}: Ende nicht gefunden: ${bis} (${n}.)`);
  }
  return fertig(ausruecken(ausschnitt(rel, a, b)));
}

function ausruecken(z) {
  const ein = Math.min(...z.filter((x) => x.trim()).map((x) => x.match(/^ */)[0].length));
  return z.map((x) => x.slice(ein));
}

// Die neuen Stellen einer Loesung, je Stelle ein Feld von Zeilen.
function neu(rel) {
  const z = deutsch(rel);
  const teile = [];
  let akt = -1;
  for (let i = 0; i < z.length; i++) {
    if (z[i].trim() === "' >>> neu") { akt = i + 1; continue; }
    if (z[i].trim() === "' <<< neu") { teile.push(fertig(ausruecken(ausschnitt(rel, akt, i - 1)))); akt = -1; }
  }
  if (!teile.length) throw new Error(`${rel}: keine Stelle zwischen >>> und <<<`);
  return teile;
}

module.exports = { zeilen, ohneKopf, stueck, neu };
