// Die englischen Namen fuer "Little Wonders": aus den deutschen Programmen
// unter code/ werden englische unter code_en/ -- erzeugt, nicht
// abgeschrieben.
//
// Eine zweite, von Hand gepflegte Fassung der 200 Programme waere binnen
// eines Monats von der deutschen abgedriftet (dasselbe Argument wie fuer den
// Katalog, buecher/_i18n/i18n.js). Darum steht in i18n/namen.en.json nur,
// WIE uebersetzt wird:
//
//   namen    Bezeichner (klein, ohne $) -> englischer Name. Die Schreibweise
//            je Fundstelle bleibt: GANZ GROSS bleibt ganz gross, ein grosser
//            Anfang bleibt gross (Drachenhauch kennt kein Gross/klein).
//   texte    Zeichenketten, die das Programm zeigt -> englisch. In einem
//            f-String werden danach die Namen in den {Klammern} ersetzt.
//   dateien  Basisname einer .dh-Datei -> englischer Basisname.
//   prosa_nicht  Namen, die zugleich ein englisches Wort sind; im Fliesstext
//            ersetzt namen_im_text.js sie nicht.
//
// Kommentare gehen durch denselben Katalog wie das Buch (i18n/en.json);
// was nur in den Dateien steht (Kopfkommentare, nicht abgedruckte Teile),
// steht in i18n/code.en.json.
//
//   node englisch.js            schreibt ../code_en/ und figures_en/
//   node englisch.js --pruefen  schreibt nichts; Rueckgabe 1, wenn eine
//                               Datei nicht mehr dem Erzeugten gleicht,
//                               ein Kommentar unuebersetzt ist oder die
//                               Tafel sich widerspricht
//
// Die Uebersetzungsschicht des Buchs (buecher/_i18n/i18n.js) nimmt
// `codeZeile` und `ausgabeZeile` von hier, damit die englische Ausgabe des
// Buchs dieselben Namen zeigt wie code_en/.
"use strict";
const fs = require("fs");
const path = require("path");

const HIER = __dirname;
const WURZEL = path.join(HIER, "..");
const QUELLE = path.join(WURZEL, "code");
const ZIEL = path.join(WURZEL, "code_en");
const FIG = path.join(HIER, "figures");
const FIG_ZIEL = path.join(HIER, "figures_en");

function json(p, sonst) {
  return fs.existsSync(p) ? JSON.parse(fs.readFileSync(p, "utf8")) : sonst;
}
const TAFEL = json(path.join(HIER, "i18n", "namen.en.json"), { namen: {}, texte: {}, dateien: {}, prosa_nicht: [] });
const NAMEN = new Map(Object.entries(TAFEL.namen || {}).map(([k, v]) => [k.toLowerCase(), v]));
const TEXTE = TAFEL.texte || {};
const DATEIEN = TAFEL.dateien || {};

// ------------------------------------------------------------ Bezeichner
function schreibweise(fund, wert) {
  const buchstaben = fund.replace(/[^A-Za-z]/g, "");
  if (buchstaben.length > 1 && buchstaben === buchstaben.toUpperCase()) return wert.toUpperCase();
  if (/^[A-Z]/.test(fund)) return wert[0].toUpperCase() + wert.slice(1);
  return wert;
}
function name(fund) {
  const m = fund.match(/^(.*?)([$%#]?)$/);
  const w = NAMEN.get(m[1].toLowerCase());
  return w === undefined ? fund : schreibweise(m[1], w) + m[2];
}

// Ein Dateiname in einer Zeichenkette ("flug.dh", "../code/kap05/1_ein_funke.dh").
function pfad(s, opts) {
  let t = s.replace(/([^/\\"]+\.dh)\b/g, (b) => DATEIEN[b] || b);
  if (opts.codeOrdner) t = t.replace(/(^|[/\\])code([/\\])/g, "$1code_en$2");
  return t;
}

// Namen im Ausdruck eines f-Strings ({...}), Text ausserhalb bleibt.
function fKlammern(s) {
  return s.replace(/\{([^{}]*)\}/g, (g, innen) => "{" + codeTeil(innen, {}) + "}");
}

// Ein Literal ohne Anfuehrungszeichen -> englisch.
function literal(inhalt, f, opts) {
  let t = TEXTE[inhalt] !== undefined ? TEXTE[inhalt] : inhalt;
  if (/\.dh\b/.test(t)) t = pfad(t, opts);
  return f ? fKlammern(t) : t;
}

const ZAHL = /^(&[HhOoBb][0-9A-Fa-f]+|\d+(\.\d*)?([eE][+-]?\d+)?|\.\d+([eE][+-]?\d+)?)/;
const BEZ = /^[A-Za-z_][A-Za-z0-9_]*[$%#]?/;

// Zerlegt eine Zeile: Code-Teil (umbenannt) und Kommentar (ab ' oder REM,
// unveraendert oder ueber opts.kommentar). Gibt die neue Zeile zurueck.
function codeTeil(z, opts) {
  let aus = "";
  let i = 0;
  while (i < z.length) {
    const c = z[i];
    // Zeichenketten: "…" mit "" als Anfuehrungszeichen, !"…" mit \-Folgen,
    // f"…" mit {Ausdruecken}.
    if (c === '"' || ((c === "!" || c === "f" || c === "F") && z[i + 1] === '"' && !/[A-Za-z0-9_]/.test(z[i - 1] || ""))) {
      const vorsatz = c === '"' ? "" : c;
      let j = i + vorsatz.length + 1;
      let inhalt = "";
      while (j < z.length) {
        if (vorsatz === "!" && z[j] === "\\" && j + 1 < z.length) { inhalt += z[j] + z[j + 1]; j += 2; continue; }
        if (z[j] === '"' && z[j + 1] === '"' && vorsatz !== "!") { inhalt += '""'; j += 2; continue; }
        if (z[j] === '"') break;
        inhalt += z[j]; j++;
      }
      const roh = inhalt.replace(/""/g, '"');
      const neu = literal(roh, vorsatz.toLowerCase() === "f", opts);
      aus += vorsatz + '"' + (vorsatz === "!" ? neu : neu.replace(/"/g, '""')) + (j < z.length ? '"' : "");
      i = j + 1;
      continue;
    }
    if (c === "'") {
      const rest = z.slice(i + 1);
      return aus + "'" + (opts.kommentar ? opts.kommentar(rest) : rest);
    }
    // Ein Dateiname ausserhalb einer Zeichenkette: eine Befehlszeile
    // (`dhrt --jit 3_messen.dh`) oder eine Meldung.
    const dn = /[A-Za-z0-9_]/.test(z[i - 1] || "") ? null : z.slice(i).match(/^[A-Za-z0-9_]+\.dh\b/);
    if (dn) { aus += DATEIEN[dn[0]] || dn[0]; i += dn[0].length; continue; }
    const zahl = z.slice(i).match(ZAHL);
    if (zahl && !/[A-Za-z0-9_]/.test(z[i - 1] || "")) { aus += zahl[0]; i += zahl[0].length; continue; }
    const b = z.slice(i).match(BEZ);
    if (b) {
      if (/^rem$/i.test(b[0]) && !/[.]/.test(z[i - 1] || "")) {
        const rest = z.slice(i + 3);
        return aus + b[0] + (opts.kommentar ? opts.kommentar(rest) : rest);
      }
      aus += name(b[0]);
      i += b[0].length;
      continue;
    }
    aus += c;
    i++;
  }
  return aus;
}

/** Eine Codezeile fuer das englische Buch: Namen und Texte ersetzt, der
 *  Kommentar (schon uebersetzt) bleibt, wie er ist. */
function codeZeile(z) {
  return typeof z === "string" ? codeTeil(z, {}) : z;
}

/** Ein ganzer Codeblock: ein Shader (GLSL, .fs) bleibt, wie er ist -- seine
 *  Namen stehen nicht in der Tafel, und // ist dort ein Kommentar. */
const GLSL = /^\s*(#version\b|uniform\b|precision\b|void\s+main\b|in\s+vec|out\s+vec)|^\s*\/\//;
function codeBlock(zeilen) {
  const arr = Array.isArray(zeilen) ? zeilen : [zeilen];
  if (arr.some((z) => typeof z === "string" && GLSL.test(z))) return arr;
  return umbrechen(arr.map(codeZeile));
}

// ------------------------------------------------------------ Umbrechen
// Englische Namen und Kommentare sind laenger als die deutschen; im Buch
// passen 72 Zeichen in den Kasten (pruef_codebloecke.js, MAX_SPALTEN).
// Eine zu lange Zeile wird darum hier umbrochen -- fuer code_en/ und den
// Abdruck gleich:
//   * ein Kommentar ganz fuer sich: an Wortgrenzen auf mehrere Zeilen,
//   * ein Kommentar hinter Code: auf eine eigene Zeile darueber,
//   * Code: hinter einem Komma oder vor AND/OR/+/- ausserhalb einer
//     Zeichenkette, weiter mit ` _` und vier Leerzeichen mehr.
const BREITE = 72;

// Wo beginnt der Kommentar (ausserhalb von Zeichenketten)? -1 = keiner.
function kommentarAb(z) {
  let inText = false, esc = false;
  for (let i = 0; i < z.length; i++) {
    const c = z[i];
    if (inText) {
      if (esc && c === "\\") { i++; continue; }
      if (c === '"') { if (z[i + 1] === '"' && !esc) { i++; continue; } inText = false; }
      continue;
    }
    if (c === '"') { inText = true; esc = z[i - 1] === "!"; continue; }
    if (c === "'") return i;
  }
  return -1;
}

// Stellen, an denen Code umbrochen werden darf: Index, ab dem die naechste
// Zeile beginnt (nach ", " bzw. vor " AND " ...), nur ausserhalb von Text
// und nicht in den {Klammern} eines f-Strings.
function bruchstellen(code) {
  const stellen = [];
  let inText = false, esc = false;
  for (let i = 0; i < code.length; i++) {
    const c = code[i];
    if (inText) {
      if (esc && c === "\\") { i++; continue; }
      if (c === '"') { if (code[i + 1] === '"' && !esc) { i++; continue; } inText = false; }
      continue;
    }
    // Vor einer Zeichenkette (nach einem Leerzeichen): nur, wenn sonst nichts geht.
    if ((c === '"' || (/[f!]/.test(c) && code[i + 1] === '"')) && code[i - 1] === " ") {
      stellen.push({ ende: i - 1, weiter: i, notfall: true });
    }
    if (c === '"') { inText = true; esc = code[i - 1] === "!"; continue; }
    if (c === "," && code[i + 1] === " ") stellen.push({ ende: i + 1, weiter: i + 2 });
    const op = code.slice(i).match(/^ (AND|OR|\+|-|\*) /);
    if (op && i > 0) stellen.push({ ende: i, weiter: i + 1, logisch: op[1] === "AND" || op[1] === "OR" });
  }
  return stellen;
}

function codeBrechen(zeile) {
  const vorn = zeile.match(/^\s*/)[0];
  const aus = [];
  let rest = zeile;
  let einzug = vorn;
  for (let runde = 0; rest.length > BREITE && runde < 8; runde++) {
    const alleSt = bruchstellen(rest).filter((s) => s.ende + 2 <= BREITE && s.ende > einzug.length + 4);
    const normal = alleSt.filter((s) => !s.notfall && s.ende > einzug.length + 8);
    const st = normal.length ? normal : alleSt;
    if (!st.length) break;
    // Lieber vor AND/OR als mitten in einer Argumentliste.
    const logisch = st.filter((x) => x.logisch && x.ende >= BREITE / 2);
    const s = logisch.length ? logisch[logisch.length - 1] : st[st.length - 1];
    aus.push(rest.slice(0, s.ende).trimEnd() + " _");
    einzug = vorn + "    ";
    rest = einzug + rest.slice(s.weiter).trimStart();
  }
  aus.push(rest);
  return aus;
}

function kommentarBrechen(vorn, text) {
  const aus = [];
  let z = "";
  for (const w of text.split(" ")) {
    if (z && (vorn + "' " + z + " " + w).length > BREITE) { aus.push(vorn + "' " + z); z = w; }
    else z = z ? z + " " + w : w;
  }
  aus.push(vorn + "' " + z);
  return aus;
}

function umbrechen(zeilen) {
  const aus = [];
  for (const z of zeilen) {
    if (typeof z !== "string" || z.length <= BREITE) { aus.push(z); continue; }
    const k = kommentarAb(z);
    const code = (k < 0 ? z : z.slice(0, k)).trimEnd();
    const vorn = z.match(/^\s*/)[0];
    if (k >= 0) {
      const text = z.slice(k + 1).trim();
      if (code.trim() === "") { aus.push(...kommentarBrechen(vorn, text)); continue; }
      // Ein Marker (>>> neu) bleibt, wo er ist.
      if (!/^(>>>|<<<) neu$/.test(text)) {
        aus.push(...kommentarBrechen(vorn, text));
        aus.push(...codeBrechen(code));
        continue;
      }
    }
    aus.push(...codeBrechen(k < 0 ? z : z));
  }
  return aus;
}

// Was ein Programm ausgibt: die Texte des Programms stecken darin.
const TEXT_TEILE = Object.entries(TEXTE)
  .filter(([k, v]) => k !== v && k.trim().length >= 2 && !/\{/.test(k))
  .sort((a, b) => b[0].length - a[0].length);
// Ein f-String als Muster: die Luecken {…} werden zu (.+?), der englische
// Text bekommt die Werte an den Luecken mit demselben Ausdruck.
const LUECKE = /\{[^{}]*\}/g;
const escRe = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const F_MUSTER = Object.entries(TEXTE)
  .filter(([k, v]) => k !== v && /\{[^{}]*\}/.test(k) && /\p{L}{2}/u.test(k.replace(LUECKE, "")))
  .map(([k, v]) => {
    const teile = k.split(LUECKE);
    const luecken = k.match(LUECKE);
    const re = new RegExp(teile.map(escRe).map((t, i) => (i < luecken.length ? t + (i === luecken.length - 1 && teile[i + 1] === "" ? "(.+)" : "(.+?)") : t)).join(""));
    return { re, luecken, ziel: v, laenge: k.length };
  })
  .sort((a, b) => b.laenge - a.laenge);

function ausgabeZeile(z) {
  if (typeof z !== "string") return z;
  let t = z;
  for (const f of F_MUSTER) {
    const m = t.match(f.re);
    if (!m) continue;
    const wert = (l) => { const i = f.luecken.indexOf(l); return i >= 0 ? m[i + 1] : l; };
    t = t.slice(0, m.index) + f.ziel.replace(LUECKE, wert) + t.slice(m.index + m[0].length);
  }
  for (const [k, v] of TEXT_TEILE) if (t.includes(k)) t = t.split(k).join(v);
  return t;
}

/** Der Pfad einer Datei unter code/ in code_en/ (kap05/1_ein_funke.dh). */
function datei(rel) {
  const teile = rel.split(/[/\\]/);
  const b = teile.pop();
  return [...teile, DATEIEN[b] || b].join("/");
}

// ------------------------------------------------------------ Erzeugen
function katalog() {
  const k = { ...json(path.join(HIER, "i18n", "en.json"), {}) };
  Object.assign(k, json(path.join(HIER, "i18n", "code.en.json"), {}));
  return k;
}

// Ein Kommentar in einer Datei: zuerst Zeile fuer Zeile aus dem Katalog des
// Buchs (so steht er im abgedruckten Code). Ein Block aus ganzen
// Kommentarzeilen, den das Buch nicht ganz abdruckt (Kopfkommentar, ein
// nicht gezeigter Teil), steht als Ganzes in i18n/code.en.json --
// Schluessel die Zeilen mit \n verbunden, Wert der englische Text mit
// eigenen Umbruechen. Rahmen unter figures/ liest niemand: ihre Kommentare
// bleiben deutsch.
const KOMMENTARZEILE = /^(\s*)'\s?(.*?)\s*$/;
const nurZeichen = (t) => !/\p{L}/u.test(t) || /^(>>>|<<<) neu$/.test(t);

function uebersetzeDatei(text, kat, fehlend, opts) {
  return uebersetzeMitKarte(text, kat, fehlend, opts).text;
}

// Wie uebersetzeDatei, dazu die Karte: je deutscher Zeile [erste, letzte]
// englische Zeile (eine Zeile kann umbrochen sein, ein Kommentarblock als
// Ganzes uebersetzt). code_lesen.js findet so ein Stueck, dessen Anker im
// deutschen Text steht.
function uebersetzeMitKarte(text, kat, fehlend, opts) {
  const zeilen = text.replace(/\r/g, "").split("\n");
  const aus = [];
  const karte = [];
  const dazu = (von, bis, neu) => {
    const fertig = opts.kommentareLassen ? neu : umbrechen(neu);
    const a = aus.length;
    aus.push(...fertig);
    for (let k = von; k < bis; k++) karte[k] = [a, aus.length - 1];
  };
  const kommentar = opts.kommentareLassen ? undefined : (rest) => {
    const vorn = rest.match(/^\s*/)[0];
    const kern = rest.slice(vorn.length).replace(/\s+$/, "");
    if (nurZeichen(kern)) return rest;
    const t = kat[kern];
    if (t === undefined || t === "") { fehlend.add(kern); return rest; }
    return vorn + t;
  };
  for (let i = 0; i < zeilen.length; i++) {
    const m = zeilen[i].match(KOMMENTARZEILE);
    if (!m || opts.kommentareLassen) { dazu(i, i + 1, [codeTeil(zeilen[i], { ...opts, kommentar })]); continue; }
    // Ein Block ganzer Kommentarzeilen gleicher Einrueckung.
    let j = i;
    const block = [];
    while (j < zeilen.length) {
      const mj = zeilen[j].match(KOMMENTARZEILE);
      if (!mj || mj[1] !== m[1]) break;
      block.push(mj[2]);
      j++;
    }
    const zeilenweise = block.every((t) => nurZeichen(t) || (kat[t] !== undefined && kat[t] !== ""));
    if (zeilenweise) {
      for (let k = i; k < j; k++) dazu(k, k + 1, [codeTeil(zeilen[k], { ...opts, kommentar })]);
    } else {
      const schluessel = block.join("\n");
      const t = kat[schluessel];
      if (t === undefined || t === "") {
        fehlend.add(schluessel);
        for (let k = i; k < j; k++) dazu(k, k + 1, [zeilen[k]]);
      } else {
        dazu(i, j, t.split("\n").map((z) => (z === "" ? m[1] + "'" : m[1] + "' " + z)));
      }
    }
    i = j - 1;
  }
  return { text: aus.join("\n"), karte, zeilen: aus };
}

/** Eine Datei unter code/ auf Englisch, mit Karte (siehe uebersetzeMitKarte). */
const _karten = new Map();
let _kat = null;
function englischeDatei(rel) {
  if (!_karten.has(rel)) {
    _kat = _kat || katalog();
    const q = path.join(QUELLE, rel);
    _karten.set(rel, uebersetzeMitKarte(fs.readFileSync(q, "utf8"), _kat, new Set(), {}));
  }
  return _karten.get(rel);
}

function alle(ordner) {
  if (!fs.existsSync(ordner)) return [];
  return fs.readdirSync(ordner, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(ordner, e.name);
    return e.isDirectory() ? alle(p) : [p];
  });
}

// Befehle und Schluesselwoerter der Laufzeit: ein englischer Name darf
// keinem gleichen (eine Variable `count` verdeckte COUNT nur zur Haelfte).
function vergeben() {
  const w = new Set();
  const repo = path.join(WURZEL, "..", "..");
  const idx = json(path.join(repo, "daten", "builtin_index.json"), []);
  for (const b of Array.isArray(idx) ? idx : (idx.builtins || Object.values(idx))) {
    if (b && b.name) w.add(b.name.toLowerCase().replace(/\$$/, ""));
  }
  const lexer = path.join(repo, "rust", "drachenhauch_runtime", "src", "lexer.rs");
  if (fs.existsSync(lexer)) {
    const m = fs.readFileSync(lexer, "utf8").match(/KEYWORDS[^=]*=\s*&?\[([\s\S]*?)\];/);
    if (m) for (const k of m[1].matchAll(/"([^"]+)"/g)) w.add(k[1]);
  }
  return w;
}

function widersprueche() {
  const befunde = [];
  const werte = new Map();
  const belegt = vergeben();
  for (const [k, v] of NAMEN) {
    const w = v.toLowerCase();
    if (werte.has(w)) befunde.push(`namen: ${werte.get(w)} und ${k} -> ${v}`);
    werte.set(w, k);
    if (NAMEN.has(w) && w !== k) befunde.push(`namen: ${k} -> ${v}, aber ${w} wird selbst umbenannt`);
    if (belegt.has(w)) befunde.push(`namen: ${k} -> ${v} heisst wie ein Befehl oder Schluesselwort`);
  }
  const basis = new Map();
  for (const [k, v] of Object.entries(DATEIEN)) {
    if (basis.has(v)) befunde.push(`dateien: ${basis.get(v)} und ${k} -> ${v}`);
    basis.set(v, k);
  }
  return befunde;
}

function erzeugen(pruefen) {
  const kat = katalog();
  const fehlend = new Set();
  const soll = new Map();   // Zielpfad -> Inhalt (Buffer oder String)
  for (const q of alle(QUELLE)) {
    const rel = path.relative(QUELLE, q).replace(/\\/g, "/");
    const z = path.join(ZIEL, datei(rel));
    // Eine .txt daneben (bilder/titel.txt) hat das Programm selbst
    // geschrieben: Zeile fuer Zeile die Texte der Tafel.
    const inhalt = q.endsWith(".dh") ? uebersetzeDatei(fs.readFileSync(q, "utf8"), kat, fehlend, {})
      : q.endsWith(".txt") ? fs.readFileSync(q, "utf8").split("\n").map((l) => {
          const r = l.replace(/\r$/, "");
          return TEXTE[r] !== undefined ? TEXTE[r] + l.slice(r.length) : l;
        }).join("\n")
      : fs.readFileSync(q);
    soll.set(z, inhalt);
  }
  for (const q of alle(FIG)) {
    const rel = path.relative(FIG, q).replace(/\\/g, "/");
    const z = path.join(FIG_ZIEL, rel);
    soll.set(z, q.endsWith(".dh") ? uebersetzeDatei(fs.readFileSync(q, "utf8"), kat, fehlend, { codeOrdner: true, kommentareLassen: true }) : fs.readFileSync(q));
  }
  const befunde = widersprueche();
  for (const f of [...fehlend].sort()) befunde.push(`Kommentar ohne Uebersetzung: ${f}`);
  // --fehlend datei.json: die fehlenden Kommentare als Vorlage fuer
  // i18n/code.en.json ({ "deutsch": "" }).
  const fi = process.argv.indexOf("--fehlend");
  if (fi >= 0) {
    const vorlage = {};
    for (const f of [...fehlend].sort()) vorlage[f] = "";
    fs.writeFileSync(process.argv[fi + 1], JSON.stringify(vorlage, null, 2) + "\n");
  }
  // Ein Windows-Klon mit autocrlf hat CRLF in den Textdateien (.gitattributes:
  // text=auto) -- verglichen wird der Text, nicht das Zeilenende.
  const gleich = (a, b) => Buffer.isBuffer(a) ? Buffer.compare(a, b) === 0
    : a.replace(/\r/g, "") === b.toString("utf8").replace(/\r/g, "");
  const ist = new Set([...alle(ZIEL), ...alle(FIG_ZIEL)]);
  let anders = 0;
  for (const [z, inhalt] of soll) {
    ist.delete(z);
    const da = fs.existsSync(z) ? fs.readFileSync(z) : null;
    if (da && gleich(inhalt, da)) continue;
    anders++;
    if (pruefen) befunde.push(`veraltet: ${path.relative(WURZEL, z)}`);
    else { fs.mkdirSync(path.dirname(z), { recursive: true }); fs.writeFileSync(z, inhalt); }
  }
  for (const z of ist) {
    anders++;
    if (pruefen) befunde.push(`ueberzaehlig: ${path.relative(WURZEL, z)}`);
    else fs.rmSync(z);
  }
  for (const b of befunde) console.log(b);
  console.log(`${soll.size} Dateien, ${anders} ${pruefen ? "veraltet" : "geschrieben"}, ${befunde.length} Befunde`);
  return befunde.length === 0;
}

module.exports = { codeZeile, codeBlock, ausgabeZeile, datei, name, englischeDatei, TAFEL };

if (require.main === module) {
  const ok = erzeugen(process.argv.includes("--pruefen"));
  process.exit(ok ? 0 : 1);
}
