// Prueft, ob jedes abgedruckte GESAMTPROGRAMM Zeichen fuer Zeichen mit der
// Datei unter code/kapNN/ uebereinstimmt.
//
// Warum das noetig ist: pruef_codebloecke.js schickt jeden Block durch
// `dhrt --check` -- der Abdruck ist damit garantiert LAUFFAEHIG, aber nicht
// garantiert DASSELBE wie die Datei im Repo. Beim Schreiben von Kapitel 9
// wichen beide an 15 Stellen voneinander ab, darunter die Todespruefung der
// Schlange: in der Datei eine Zeile mit 84 Zeichen, im Buch zwei kuerzere.
// Beides lief, beides war richtig -- aber wer das Buch abtippt und danach in
// die mitgelieferte Datei sieht, findet ein anderes Programm vor und zweifelt
// an sich statt am Buch.
//
// Geprueft wird jeder Block ab MINDESTZEILEN. Er muss zu GENAU EINER Datei
// unter code/ passen. Verglichen wird ohne Leerzeilen und ohne reine
// Kommentarzeilen (der Dateikopf traegt oft eine Zeile mehr), aber MIT den
// angehaengten Kommentaren hinter Code.
//
// Aufruf:  node pruef_abdruck.js
// Rueckgabe: 0 = alle Abdrucke passen, 1 = mindestens einer weicht ab.
const fs = require("fs");
const path = require("path");

const HIER = __dirname;
const MINDESTZEILEN = 25;

// ---------------------------------------------------------- Bloecke einsammeln
const bloecke = [];
let aktuelleDatei = "";
function merke(lines, opts = {}) {
  if (opts.out) return "";
  const arr = Array.isArray(lines) ? lines : [lines];
  if (arr.length >= MINDESTZEILEN) bloecke.push({ datei: aktuelleDatei, zeilen: arr });
  return "";
}
const nix = () => "";
const H = new Proxy({ code: merke, cmd: (_n, _s, _d, c) => merke(c || []) },
  { get: (t, k) => (k in t ? t[k] : nix) });

const contentDir = path.join(HIER, "content");
for (const m of fs.readdirSync(contentDir).filter((f) => f.endsWith(".js")).sort()) {
  aktuelleDatei = m;
  // Auch mit --lang en (sprache.js): dann gegen code_en/.
  const bloecke_ = require(path.join(contentDir, m))(require("./sprache")(H).H);
  void bloecke_;
}

// ------------------------------------------------------------ Dateien sammeln
const codeDir = require("./sprache")({}).code;
const dateien = [];
for (const kap of fs.readdirSync(codeDir)) {
  const d = path.join(codeDir, kap);
  if (!fs.statSync(d).isDirectory()) continue;
  // Dazu die Shader (.fs, ab Kapitel 15): auch die stehen ganz im Buch.
  for (const f of fs.readdirSync(d).filter((f) => f.endsWith(".dh") || f.endsWith(".fs"))) {
    dateien.push({ pfad: path.join(kap, f), inhalt: fs.readFileSync(path.join(d, f), "utf8") });
  }
}

// ------------------------------------------------------------------ Vergleich
// Gemeinsame Grundeinrueckung abziehen. Ein Kapitel druckt Ausschnitte oft
// buendig ab, obwohl sie in der Datei in einer Schleife stehen und dort vier
// Leerzeichen eingerueckt sind. Die RELATIVE Einrueckung muss trotzdem
// stimmen -- sie traegt in einem Anfaengerbuch Bedeutung, und ein Block mit
// verrutschter Verschachtelung soll auffallen.
//
// Wichtig: ausgerueckt wird das VERGLICHENE FENSTER, nicht die ganze Datei.
// Eine Datei hat fast immer Zeilen ganz links; ihr Mindestmass ist deshalb
// null, und ein eingerueckter Ausschnitt daraus passte sonst nie.
function ausruecken(zeilen) {
  if (!zeilen.length) return zeilen;
  const tiefen = zeilen.map((z) => z.length - z.trimStart().length);
  const min = Math.min(...tiefen);
  return min ? zeilen.map((z) => z.slice(min)) : zeilen;
}

const norm = (text) => (Array.isArray(text) ? text : text.replace(/\r/g, "").split("\n"))
  .map((z) => z.trimEnd())
  // Kommentare: ' in Drachenhauch, // in GLSL.
  .filter((z) => z.trim() !== "" && !z.trim().startsWith("'") && !z.trim().startsWith("//"));

function gleich(a, b) {
  if (a.length !== b.length) return false;
  for (let n = 0; n < a.length; n++) if (a[n] !== b[n]) return false;
  return true;
}

// Kommt der Block als zusammenhaengender Abschnitt in der Datei vor?
// Ein Kapitel druckt nicht nur ganze Programme ab, sondern auch laengere
// Ausschnitte -- eine Klassendefinition etwa. Verlangt wird trotzdem
// WORTWOERTLICHE Uebereinstimmung: nur eben mit einem Stueck der Datei
// statt mit der ganzen.
function findeAb(A, B) {
  const a = ausruecken(A);
  for (let start = 0; start + A.length <= B.length; start++) {
    if (gleich(a, ausruecken(B.slice(start, start + A.length)))) return start;
  }
  return -1;
}

let abweichungen = 0;
for (const b of bloecke) {
  const A = norm(b.zeilen);
  let treffer = null, ganz = false, bester = null, besteZahl = Infinity;
  for (const d of dateien) {
    const B = norm(d.inhalt);
    let ungleich = 0;
    for (let n = 0; n < Math.max(A.length, B.length); n++) if (A[n] !== B[n]) ungleich++;
    const ab = findeAb(A, B);
    if (ab >= 0) { treffer = d; ganz = (A.length === B.length); break; }
    if (ungleich < besteZahl) { besteZahl = ungleich; bester = { d, B }; }
  }
  if (treffer) {
    console.log(`  ok  ${b.datei}  ${ganz ? "=" : "in"}  code/${treffer.pfad.replace(/\\/g, "/")}`);
    continue;
  }
  abweichungen++;
  console.log(`\n--- ${b.datei}: kein Abdruck passt genau.`);
  console.log(`    Naechstdran: code/${bester.d.pfad.replace(/\\/g, "/")}  (${besteZahl} Abweichungen)`);
  const B = bester.B;
  let gezeigt = 0;
  for (let n = 0; n < Math.max(A.length, B.length) && gezeigt < 4; n++) {
    if (A[n] !== B[n]) {
      console.log(`    Zeile ${n + 1}\n      Buch : ${A[n] || "<fehlt>"}\n      Datei: ${B[n] || "<fehlt>"}`);
      gezeigt++;
    }
  }
}

console.log(`\n${bloecke.length} Abdrucke geprueft, ${abweichungen} weichen ab.`);
process.exit(abweichungen ? 1 : 0);
