// Drachenhauch -- Kleine Wunder. Baut das Buch als farbiges,
// druckbares .docx. Inhalt liegt modular in content/NN_*.js (jede Datei
// exportiert (H)=>[bloecke]). Dieser Renderer stellt die Bausteine (H)
// bereit, laedt die Module sortiert und setzt das Dokument zusammen.
// Aufruf:  node build_book.js [--lang en]
//
// Werkzeugkette geerbt von buecher/referenz/buch/build_book.js -- dieselben
// Bausteine, dieselbe Farbwelt, damit die Baende zusammen im Regal stehen.
// Uebernommen und nicht importiert, weil die Buecher sich auseinander
// entwickeln duerfen; so aendert eine Anpassung hier nie das Referenzbuch.
const fs = require("fs");
const path = require("path");
const {
  Document, Packer, Paragraph, TextRun, ImageRun, AlignmentType, HeadingLevel,
  BorderStyle, Table, TableRow, TableCell, WidthType, ShadingType, PageBreak,
  Footer, PageNumber, LevelFormat, InternalHyperlink,
  Tab, TabStopType, LeaderType, LineRuleType,
} = require("docx");

// Zeilenabstand fuer Fliesstext (~1,3) -- luftiger, besser lesbar.
const LINE = 312;
const SP = (after, opt = {}) => ({ after, line: LINE, lineRule: LineRuleType.AUTO, ...opt });

const IMG = path.join(__dirname, "images");

// --- Farbpalette ---
const C_TITLE = "1B6CA8";   // Blau (H1)
const C_H2 = "C0451B";      // Orange-Rot (H2)
const C_PART = "10507F";    // dunkles Blau (Teil-Trennseiten)
const C_ACCENT = "1B6CA8";
const C_CMD = "9A3412";     // Befehlsname (kraeftiges Braun-Orange)
const C_CAP = "6A6A6A";     // Bildunterschrift grau
const C_CODEBG = "F4F4F4";  // Code-Hintergrund
// ---------------------------------------------------------------- Sprache
// Siehe build_epub.js: dieselbe Katalog-Schicht wie im Referenzbuch
// (buecher/_i18n/), damit .docx und .epub in beiden Sprachen aus DERSELBEN
// Kapitelquelle entstehen. Mit --lang en gehen die Texte durch
// i18n/en.json; fehlt ein Eintrag, bleibt der deutsche Satz stehen.
const ARGS = process.argv.slice(2);
const _li = ARGS.indexOf("--lang");
const LANG = _li >= 0 ? (ARGS[_li + 1] || "de") : "de";
const UI = {
  de: {
    titel: "Drachenhauch – Kleine Wunder", untertitel: "Kleine Wunder",
    zeile: "Die Sprache lernen mit Programmen, die staunen lassen", von: "von",
    merke: "Merke", achtung: "Achtung", beispiel: "Beispiel",
    ausgabe: "Ausgabe", datei: "Drachenhauch-Wunder.docx", inhalt: "Inhalt",
  },
  en: {
    titel: "Drachenhauch – Little Wonders", untertitel: "Little Wonders",
    zeile: "Learn the language with programs that make you marvel", von: "by",
    merke: "Remember", achtung: "Careful", beispiel: "Example",
    ausgabe: "Output", datei: "Drachenhauch-Wonders.docx", inhalt: "Contents",
  },
}[LANG];
if (!UI) { console.error(`Unbekannte Sprache: ${LANG} (de|en)`); process.exit(2); }
const KATALOG = LANG === "de" ? null
  : JSON.parse(fs.readFileSync(path.join(__dirname, "i18n", `${LANG}.json`), "utf8"));

const C_OUTBG = "EAF4EA";   // Ausgabe-Hintergrund (gruenlich)
const C_OUTBD = "9AC79A";

// ---------------------------------------------------------------- Bilder
function pngSize(file) {
  const b = fs.readFileSync(file);
  return { w: b.readUInt32BE(16), h: b.readUInt32BE(20) };
}
// Ein Bild gibt es je Sprache: images/<sprache>/<name>, wenn es dort liegt
// (etwa die IDE mit englischer Oberflaeche), sonst das gemeinsame aus images/.
function bildDatei(name) {
  const eigen = path.join(IMG, LANG, name);
  return LANG !== "de" && fs.existsSync(eigen) ? eigen : path.join(IMG, name);
}
function figure(name, caption, maxW = 480, maxH = 320) {
  const file = bildDatei(name);
  if (!fs.existsSync(file)) {                 // fehlendes Bild -> Platzhalter
    return [new Paragraph({ alignment: AlignmentType.CENTER, spacing: { after: 160 },
      children: [new TextRun({ text: `[Bild: ${name}]`, italics: true, color: C_CAP, size: 18 })] })];
  }
  const { w, h } = pngSize(file);
  let W = maxW, H = Math.round((maxW * h) / w);
  if (H > maxH) { H = maxH; W = Math.round((maxH * w) / h); }
  return [
    new Paragraph({ alignment: AlignmentType.CENTER, spacing: { before: 160, after: 40 }, keepNext: true,
      children: [new ImageRun({ type: "png", data: fs.readFileSync(file),
        transformation: { width: W, height: H },
        altText: { title: caption, description: caption, name } })] }),
    new Paragraph({ alignment: AlignmentType.CENTER, spacing: { after: 200 },
      children: [new TextRun({ text: caption, italics: true, color: C_CAP, size: 18 })] }),
  ];
}

// ---------------------------------------------------------------- Text
function p(text, opts = {}) {
  return new Paragraph({ spacing: SP(180), ...opts,
    children: [new TextRun({ text, size: 22 })] });
}
// Absatz mit gemischtem Text + Inline-Code: parts = ["text", ["code", true], ...]
// parts = ["text", ["code", true], ["betont", false], ...]: ein Eintrag als
// Liste ist Inline-Code, mit `false` an zweiter Stelle dagegen ein betontes
// Wort im Fliesstext (kursiv) -- das geht auch durch den Katalog.
function pmix(parts) {
  return new Paragraph({ spacing: SP(180),
    children: parts.map((x) => Array.isArray(x)
      ? (x[1] === false
        ? new TextRun({ text: x[0], italics: true, size: 22 })
        : new TextRun({ text: x[0], font: "Consolas", size: 21, color: "335577" }))
      : new TextRun({ text: x, size: 22 })) });
}
function bullet(text) {
  return new Paragraph({ numbering: { reference: "bul", level: 0 }, spacing: SP(100),
    children: [new TextRun({ text, size: 22 })] });
}
function bulletRich(boldText, rest) {
  return new Paragraph({ numbering: { reference: "bul", level: 0 }, spacing: SP(100),
    children: [new TextRun({ text: boldText, bold: true, size: 22 }),
               new TextRun({ text: rest, size: 22 })] });
}

// ---------------------------------------------------------------- Kaesten
function _box(title, text, bg, bd, titleColor) {
  const border = { style: BorderStyle.SINGLE, size: 6, color: bd };
  const kids = [new Paragraph({ spacing: { after: text ? 40 : 0 },
    children: [new TextRun({ text: title, bold: true, color: titleColor, size: 22 })] })];
  if (text) (Array.isArray(text) ? text : [text]).forEach((t) =>
    kids.push(new Paragraph({ spacing: SP(0), children: [new TextRun({ text: t, size: 22 })] })));
  const table = new Table({ width: { size: 9026, type: WidthType.DXA }, columnWidths: [9026],
    rows: [new TableRow({ cantSplit: true, children: [new TableCell({
      width: { size: 9026, type: WidthType.DXA },
      borders: { top: border, bottom: border, left: border, right: border },
      shading: { fill: bg, type: ShadingType.CLEAR },
      margins: { top: 140, bottom: 140, left: 180, right: 180 }, children: kids })] })] });
  // Tabellen haben kein Nachher-Abstand -> kleiner Abstandshalter, damit der
  // folgende Text nicht klebt.
  return [new Paragraph({ spacing: { before: 60 }, children: [] }), table,
          new Paragraph({ spacing: { after: 160 }, children: [] })];
}
// ACHTUNG, die Reihenfolgen sind NICHT gleich: tip nimmt (Titel, Text), note
// und warn nehmen (Text, Titel) -- der Titel ist dort optional und hat eine
// Vorgabe. Wer bei warn versehentlich den Titel zuerst schreibt, bekommt einen
// Kasten, in dem die lange Erklaerung fett als Ueberschrift steht und der
// kurze Titel klein darunter. Das war 2026-08-04 in ALLEN 14 zweiargumentigen
// warn-Aufrufen des Buches so und ist beim Durchsehen aufgefallen.
function tip(title, text) { return _box(title, text, "E7F2FA", "9CC8E6", C_ACCENT); }
function note(text, title = UI.merke) { return _box(title, text, "FDF3E0", "E0B96A", "8A5E15"); }
function warn(text, title = UI.achtung) { return _box(title, text, "FBEAEA", "E0A0A0", "B23030"); }

// ---------------------------------------------------------------- Code
function codeBlock(lines, opts = {}) {
  const bg = opts.out ? C_OUTBG : C_CODEBG;
  const bd = opts.out ? C_OUTBD : C_ACCENT;
  const runs = (Array.isArray(lines) ? lines : [lines]).map((ln, i) =>
    new TextRun({ text: ln, font: "Consolas", size: 19, break: i === 0 ? 0 : 1 }));
  return new Paragraph({
    shading: { fill: bg, type: ShadingType.CLEAR },
    border: { left: { style: BorderStyle.SINGLE, size: 18, color: bd, space: 6 } },
    spacing: { before: 100, after: 200, line: 264, lineRule: LineRuleType.AUTO },
    indent: { left: 140 },
    keepLines: true, children: runs });
}
// Signatur-Zeile (Vorwort). Als Baustein, damit Inhalts-Module NICHT selbst
// nach "docx" greifen muessen -- sonst kann ein zweiter Renderer (EPUB) sie
// nicht darstellen.
function sig(text) {
  return new Paragraph({ spacing: { before: 240 },
    children: [new TextRun({ text, italics: true, size: 22, color: C_CAP })] });
}
function smallLabel(text) {
  return new Paragraph({ spacing: { before: 120, after: 30 }, keepNext: true,
    children: [new TextRun({ text, italics: true, bold: true, color: C_CAP, size: 18 })] });
}

// ---------------------------------------------------------------- Tabelle (Anhang/Referenz)
// table(rows, {headers, widths, mono}) -- generische, ueber Seiten umbrechende Tabelle.
//   rows/headers: Array von Zeilen; jede Zelle = String oder {text, mono, bold, color, swatch}.
//   widths: Spaltenbreiten (Summe ~9026). mono: Array von Spalten-Indizes in Consolas.
//   swatch: Hex-Farbe -> farbiger Block in der Zelle (fuer den Farb-Anhang).
function table(rows, opts = {}) {
  const total = 9026;
  const ncol = opts.widths ? opts.widths.length
    : (opts.headers ? opts.headers.length : (rows[0] ? rows[0].length : 1));
  const colW = opts.widths || Array(ncol).fill(Math.floor(total / ncol));
  const mono = opts.mono || [];
  const thin = { style: BorderStyle.SINGLE, size: 4, color: "D0D0D0" };
  const tblBorders = { top: thin, bottom: thin, left: thin, right: thin,
                       insideHorizontal: thin, insideVertical: thin };
  function mkCell(c, i, isHeader) {
    const cfg = (c && typeof c === "object" && !Array.isArray(c)) ? c : { text: String(c) };
    const runs = [];
    if (cfg.swatch) runs.push(new TextRun({ text: "████", font: "Consolas", size: 22, color: cfg.swatch }));
    const txt = (cfg.swatch && cfg.text ? "  " : "") + (cfg.text !== undefined ? cfg.text : "");
    runs.push(new TextRun({ text: txt, size: cfg.size || 19,
      bold: isHeader || cfg.bold,
      font: (mono.includes(i) || cfg.mono) ? "Consolas" : "Arial",
      color: isHeader ? "FFFFFF" : (cfg.color || "222222") }));
    return new TableCell({ width: { size: colW[i], type: WidthType.DXA },
      shading: isHeader ? { fill: C_ACCENT, type: ShadingType.CLEAR } : undefined,
      margins: { top: 30, bottom: 30, left: 90, right: 90 },
      children: [new Paragraph({ spacing: { after: 0, line: 240, lineRule: LineRuleType.AUTO }, children: runs })] });
  }
  const trs = [];
  if (opts.headers) trs.push(new TableRow({ tableHeader: true, cantSplit: true,
    children: opts.headers.map((h, i) => mkCell(h, i, true)) }));
  for (const r of rows) trs.push(new TableRow({ cantSplit: true,
    children: r.map((c, i) => mkCell(c, i, false)) }));
  return [new Table({ width: { size: total, type: WidthType.DXA }, columnWidths: colW,
    borders: tblBorders, rows: trs }),
    new Paragraph({ spacing: { after: 160 }, children: [] })];
}

// Standardisierter Befehls-Eintrag.
// cmd(name, syntax, desc, codeLines, {out, fig, caption})
function cmd(name, syntax, desc, codeLines, opts = {}) {
  const out = [];
  out.push(new Paragraph({ spacing: { before: 360, after: 40 }, keepNext: true, keepLines: true,
    border: { bottom: { style: BorderStyle.SINGLE, size: 4, color: "DDD0C0", space: 2 } },
    children: [new TextRun({ text: name, bold: true, font: "Consolas", size: 24, color: C_CMD })] }));
  if (syntax) {
    // Mehrzeilige Syntax (\n) wird zu echten Zeilenumbruechen; Folgezeilen
    // unter "Syntax:" eingerueckt, damit die Formen klar getrennt stehen.
    const synLines = String(syntax).split("\n");
    const synRuns = [new TextRun({ text: "Syntax:  ", bold: true, size: 18, color: C_CAP })];
    synLines.forEach((ln, i) => synRuns.push(new TextRun({
      text: i === 0 ? ln : "         " + ln, font: "Consolas", size: 19,
      color: "335577", break: i === 0 ? 0 : 1 })));
    out.push(new Paragraph({ spacing: { after: 120 }, keepNext: true, children: synRuns }));
  }
  if (desc) (Array.isArray(desc) ? desc : [desc]).forEach((d) => out.push(p(d)));
  if (codeLines && codeLines.length) { out.push(smallLabel(UI.beispiel)); out.push(codeBlock(codeLines)); }
  if (opts.out) { out.push(smallLabel(UI.ausgabe)); out.push(codeBlock(opts.out, { out: true })); }
  if (opts.fig) figure(opts.fig, opts.caption || "").forEach((e) => out.push(e));
  return out;
}

// ---------------------------------------------------------------- Ueberschriften + ToC
const tocEntries = [];
let _bm = 0;
function _heading(text, kind) {
  const bm = "toc_" + (_bm++);
  tocEntries.push({ title: text, bm, kind });
  if (kind === "part") {
    return new Paragraph({ pageBreakBefore: true, alignment: AlignmentType.CENTER,
      spacing: { before: 2600, after: 200 },
      children: [new TextRun({ text, bold: true, size: 52, color: C_PART })] });
  }
  return new Paragraph({ heading: HeadingLevel.HEADING_1, keepNext: true, keepLines: true,
    ...(kind === "chapter" ? { pageBreakBefore: true } : {}),
    spacing: kind === "chapter" ? { before: 0, after: 160 } : { before: 400, after: 140 },
    border: { bottom: { style: BorderStyle.SINGLE, size: 12, color: C_ACCENT, space: 4 } },
    children: [new TextRun({ text })] });
}
function h1(t) { return _heading(t, "h1"); }
// Die Kapitel werden NUMMERIERT. Das Buch verweist an 134 Stellen auf
// "Kapitel 12" und aehnliche Zahlen -- ohne gedruckte Nummer zeigen die alle
// ins Leere, denn im Verzeichnis und in den Ueberschriften stand bis
// 2026-08-30 nur der Titel. Fuer ein Lehrbuch, das man von vorn nach hinten
// liest, ist die Nummer die natuerliche Anrede; sie zu drucken ist die
// kleinere Aenderung, als 134 Saetze auf Titel umzuschreiben.
//
// Nicht nummeriert werden das Vorwort und die drei Anhaenge -- die tragen
// ihre Kennung ("A · …") schon selbst.
// Anders als im Einstieg nennt jedes Kapitel seine Nummer selbst
// (chapter(t, nr)): die Gliederung steht fest, und ein Probekapitel soll
// schon allein mit seiner endgueltigen Nummer erscheinen.
function chapter(t, nr) {
  return _heading(nr !== undefined ? `${nr} · ${t}` : t, "chapter");
}
function part(t) { return _heading(t, "part"); }
// Dritte Ebene: die Unterpunkte von „Warum so?“ und „Was schiefgehen
// kann“. Nicht im Verzeichnis -- dort stehen nur Teile und Kapitel.
function h3(t) {
  return new Paragraph({ heading: HeadingLevel.HEADING_3, keepNext: true, keepLines: true,
    spacing: { before: 220, after: 100 }, children: [new TextRun({ text: t })] });
}
function h2(t) {
  return new Paragraph({ heading: HeadingLevel.HEADING_2, keepNext: true, keepLines: true,
    spacing: { before: 280, after: 120 }, children: [new TextRun({ text: t })] });
}

const H = { figure, p, pmix, bullet, bulletRich, tip, note, warn, code: codeBlock,
            cmd, table, h1, h2, h3, chapter, part, smallLabel, sig, PageBreak };

// Uebersetzendes H -- die 75 Kapiteldateien bleiben unangetastet.
// Was dhrt selbst sagt (Meldungen, Werkzeug-Ausgaben), in der Sprache des
// Baus -- geholt von ausgaben.js, nicht von Hand uebersetzt.
const AUSGABEN_DATEI = path.join(__dirname, "i18n", `ausgaben.${LANG}.json`);
const AUSGABEN = KATALOG && fs.existsSync(AUSGABEN_DATEI)
  ? JSON.parse(fs.readFileSync(AUSGABEN_DATEI, "utf8")) : {};
// Englisch: die Programme haben eigene Namen (englisch.js, code_en/).
const UMSETZEN = LANG === "en" ? { code: require("./englisch").codeZeile, block: require("./englisch").codeBlock, ausgabe: require("./englisch").ausgabeZeile } : {};
const HX = KATALOG ? require("./i18n").wrap(H, KATALOG, AUSGABEN, UMSETZEN) : H;

// ===================== Inhalt zusammenstellen =====================
const children = [];

// Titelseite
children.push(
  new Paragraph({ spacing: { before: 1500 }, children: [] }),
  new Paragraph({ alignment: AlignmentType.CENTER,
    children: [new TextRun({ text: "DRACHENHAUCH", bold: true, color: C_TITLE, size: 92 })] }),
  new Paragraph({ alignment: AlignmentType.CENTER, spacing: { before: 140, after: 80 },
    children: [new TextRun({ text: UI.untertitel, size: 40, color: C_H2, bold: true })] }),
  new Paragraph({ alignment: AlignmentType.CENTER, spacing: { after: 80 },
    children: [new TextRun({ text: UI.zeile, size: 26, italics: true, color: C_CAP })] }),
  new Paragraph({ alignment: AlignmentType.CENTER, spacing: { before: 1800 },
    children: [new TextRun({ text: `${UI.von} Hans Schnorrenberger`, size: 26, bold: true })] }),
  new Paragraph({ children: [new PageBreak()] }),
);

const TOC_INSERT_AT = children.length;   // hier kommt das Inhaltsverzeichnis hin

// Content-Module der Reihe nach laden (Dateiname-Sortierung = Reihenfolge).
const contentDir = path.join(__dirname, "content");
const mods = fs.existsSync(contentDir)
  ? fs.readdirSync(contentDir).filter((f) => f.endsWith(".js")).sort() : [];
function flatten(a, acc) { for (const x of a) Array.isArray(x) ? flatten(x, acc) : acc.push(x); return acc; }
for (const m of mods) {
  const blocks = require(path.join(contentDir, m))(HX);
  flatten(blocks, []).forEach((b) => children.push(b));
}

// ---------------------------------------------------------------- Inhaltsverzeichnis
// Die gemessenen Seitenzahlen liegen JE SPRACHE, weil sie ueber den
// Ueberschriften-TEXT nachgeschlagen werden: `toc_pages.de.json` kennt nur
// deutsche Titel, im englischen Buch traefe kein einziger. Vorher teilten
// sich beide eine Datei -- das englische Inhaltsverzeichnis bekam dadurch
// Fuehrungspunkte, die ins Leere liefen, und ein englischer Bau ueberschrieb
// nebenbei die Titel-Liste des deutschen Zwei-Pass-Laufs.
const PAGES_JSON = path.join(__dirname, `toc_pages.${LANG}.json`);
const TITLES_JSON = path.join(__dirname, `toc_titles.${LANG}.json`);
const pages = fs.existsSync(PAGES_JSON)
  ? JSON.parse(fs.readFileSync(PAGES_JSON, "utf-8")) : {};
fs.writeFileSync(TITLES_JSON,
  JSON.stringify(tocEntries.map((e) => e.title), null, 2));

const tocChildren = [new Paragraph({ heading: HeadingLevel.HEADING_1, spacing: { after: 200 },
  border: { bottom: { style: BorderStyle.SINGLE, size: 12, color: C_ACCENT, space: 4 } },
  children: [new TextRun({ text: UI.inhalt })] })];
for (const e of tocEntries) {
  if (e.kind === "h1") continue;   // nur Teile + Kapitel ins Verzeichnis
  const pg = pages[e.title] ? String(pages[e.title]) : "";
  const isPart = e.kind === "part";
  tocChildren.push(new Paragraph({
    tabStops: [{ type: TabStopType.RIGHT, position: 9200, leader: LeaderType.DOT }],
    spacing: { after: isPart ? 40 : 20, before: isPart ? 120 : 0 },
    indent: isPart ? {} : { left: 280 },
    children: [
      new TextRun({ text: e.title, bold: isPart, size: isPart ? 24 : 22,
                    color: isPart ? C_PART : "222222" }),
      new TextRun({ text: "\t" + pg, size: isPart ? 24 : 22, color: "555555" }),
    ] }));
}
tocChildren.push(new Paragraph({ children: [new PageBreak()] }));
children.splice(TOC_INSERT_AT, 0, ...tocChildren);

// ===================== Dokument =====================
const doc = new Document({
  creator: "Hans Schnorrenberger",
  title: UI.titel,
  styles: {
    default: { document: { run: { font: "Arial", size: 22 } } },
    paragraphStyles: [
      { id: "Heading1", name: "Heading 1", basedOn: "Normal", next: "Normal", quickFormat: true,
        run: { size: 34, bold: true, font: "Arial", color: C_TITLE },
        paragraph: { spacing: { before: 320, after: 120 }, outlineLevel: 0 } },
      { id: "Heading2", name: "Heading 2", basedOn: "Normal", next: "Normal", quickFormat: true,
        run: { size: 26, bold: true, font: "Arial", color: C_H2 },
        paragraph: { spacing: { before: 200, after: 80 }, outlineLevel: 1 } },
      { id: "Heading3", name: "Heading 3", basedOn: "Normal", next: "Normal", quickFormat: true,
        run: { size: 23, bold: true, font: "Arial", color: C_PART },
        paragraph: { spacing: { before: 160, after: 60 }, outlineLevel: 2 } },
    ],
  },
  numbering: { config: [
    { reference: "bul", levels: [{ level: 0, format: LevelFormat.BULLET, text: "•", alignment: AlignmentType.LEFT,
      style: { paragraph: { indent: { left: 540, hanging: 280 } } } }] },
  ] },
  sections: [{
    properties: { page: { size: { width: 11906, height: 16838 }, margin: { top: 1440, right: 1440, bottom: 1440, left: 1440 } } },  // A4 (210x297mm)
    footers: { default: new Footer({ children: [new Paragraph({ alignment: AlignmentType.CENTER,
      children: [new TextRun({ text: `${UI.titel}  \u00b7  `, size: 16, color: C_CAP }),
                 new TextRun({ children: [PageNumber.CURRENT], size: 16, color: C_CAP })] })] }) },
    children,
  }],
});

Packer.toBuffer(doc).then((buf) => {
  fs.writeFileSync(path.join(__dirname, UI.datei), buf);
  console.log(`OK -> ${UI.datei} (${mods.length} Module, ${tocEntries.length} Ueberschriften)`);
  if (HX.__fehlend && HX.__fehlend.size) {
    console.log(`   ${HX.__fehlend.size} Texte noch nicht uebersetzt -- sie stehen deutsch im Buch.`);
  }
});
