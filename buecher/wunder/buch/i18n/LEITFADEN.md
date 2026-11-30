# Leitfaden: "Kleine Wunder" -> "Little Wonders" (English edition)

The German book teaches the Drachenhauch language (a BASIC dialect) through
programs that are fun to watch. The English edition is built from the SAME
chapter sources; every German text goes through a catalogue. You translate
text strings; code is translated by a table, never by hand (see below).

## Decisions made while translating Part I (2026-11-23)

- The module `zeit` is imported as `time` in the code; "the time module".
- Exercise levels: Tweak / Extend / Invent; "Zahlen drehen" -> "Tweak the numbers".
- Kommazahl -> decimal number, ganze Zahl -> whole number; 400 000 -> 400,000.
- Strahlensatz -> intercept theorem; Handgriffe -> moves; Leisten -> bars.
- Further-reading labels follow the headings of docs/en ("Manual, Language → Arrays: ").
- Output blocks: what a PROGRAM prints follows its displayed strings (the
  build uses the `texte` of namen.en.json; `pruef_ausgaben.js --lang en` runs
  the English code and compares).
  What DHRT says -- messages, the output of `dhrt --jit`/`--export` -- is not
  translated by hand: `node ausgaben.js en` runs every such program with
  DHRT_LANG=de and =en and writes i18n/ausgaben.en.json; the build puts
  dhrt's own English in (2026-11-24). A message dhrt does not translate yet
  is a finding for daten/meldungen.en.txt, not for this catalogue.
- A single lowercase word is taken for a code identifier and NOT translated
  (i18n.js, NICHT_PROSA) -- write table cells as a phrase ("das Programm
  starten", not "starten").
- In pmix, code is ALWAYS ["code", true]; a plain string or an emphasis
  ["Wort", false] is always prose and goes through the catalogue, even a
  single small word like " und " between two code pieces (since 2026-11-24).
  A German word in a sentence must never be marked [x, true].
- Multi-line code comments are translated line by line: avoid a line that
  holds a single word (it cannot be translated sensibly on its own).

## Input / output format

- Input: `<datei>.de.json` -- a JSON array of German strings, in chapter order.
- Output: `<datei>.en.json` -- a JSON array of English strings, SAME LENGTH,
  SAME ORDER (element i translates element i). UTF-8, valid JSON.
- Never merge, split, drop or reorder entries.

## What the strings are

Paragraphs, headings (h2/h3), bullet labels and bodies, figure captions,
table cells and headers, and **comments from program code** (the text after
`'` in a code line -- translate it as a code comment: short, plain).
Bullet labels often end with a space or ": " -- keep that trailing
punctuation/space exactly.

## Must stay unchanged

- Drachenhauch commands and keywords: `SCREEN`, `CIRCLE`, `FLIP`, `DELTA()`,
  `QUITREQUESTED()`, `FOR`, `NEXT`, `DIM … AS FLOAT`, `RGB`, `HSV`, `KEY_ESCAPE` …
- Identifiers from the programs are ENGLISH in the English edition (since
  2026-11-30): the programs under `code_en/` are generated from `code/` by
  `englisch.js`, using the table `i18n/namen.en.json` (names, displayed
  strings, file names). In prose write the English name from that table:
  `drehung` -> `rotation`, `funken` -> `sparks`, `1_ein_funke.dh` ->
  `1_one_spark.dh`, paths `code_en/kap05/...`. A new German name in a
  program gets its entry in the table first (unique, not a command or
  keyword -- `node englisch.js --pruefen` checks that).
- Code in the chapters (code blocks, inline code in pmix, table cells that
  are code) is converted by the build itself; you never translate it by
  hand. Comments in printed code go through this catalogue as before;
  comments that are only in the files (head comments, parts not printed)
  are in `i18n/code.en.json` (a whole block per key).
- Strings that the program shows are translated in the table (`texte`),
  also what it prints; values the runtime expects (`CHART_NEW("balken")`,
  shader uniforms, CSV columns, data file names under `code/`) stay.
- Numbers, units, formulas, inline code. But: German decimal comma becomes a
  decimal point in prose (0,017 -> 0.017; 2,5 -> 2.5).
- A dhrt message quoted in prose is written as dhrt says it in English
  (DHRT_LANG=en, see i18n/ausgaben.en.json or daten/meldungen.en.txt). A
  message from an OLDER version that no longer exists stays German, with an
  English gloss in brackets: “bei nicht-Objekt” (“on non-object”).
- Names of other books stay as titles in curly quotes: „Der Einstieg“ ->
  “Der Einstieg” (German beginners' book; you may add "(German)" once where
  it first appears). The Handbook = "Das Lehrbuch" -> "the Handbook".
- NO markdown: `*x*` or `**x**` is printed literally in the book.

## Terms (keep consistent across the book)

| German | English |
|---|---|
| Was wir bauen | What we build |
| Der Plan | The plan |
| Schritt für Schritt | Step by step |
| Warum so? | Why like this? |
| Was schiefgehen kann | What can go wrong |
| Übungen | Exercises |
| Drehen / Erweitern / Erfinden (exercise levels) | Tweak / Extend / Invent |
| Drehen 1. / Erweitern 2. / Erfinden. (bullet labels) | Tweak 1. / Extend 2. / Invent. |
| Zum Weiterlesen | Further reading |
| Lösungen in Anhang A | solutions in Appendix A |
| Handbuch (the online/docs manual) | the manual |
| Handbuch, Grafik-Befehle: | Manual, graphics commands: |
| Bild (one drawn frame) | frame |
| Bild (a picture/figure) | picture / figure |
| Fenster | window |
| Schleife | loop |
| Feld (ARRAY) | array |
| Punkte (screen units) | pixels / points (use "pixels" for screen sizes) |
| Schreibmarke | cursor |
| Meldung | message |
| Laufzeitfehler | run-time error |
| Übersetzen (compile) | compile |
| Strg / Umschalt / Entf | Ctrl / Shift / Del |
| Spielwiese | the playground |
| IDE, Studio, dhrt | unchanged |
| Zwischenstand | intermediate stage |

## Style

- British spelling (colour, centre, behaviour), as in the English Handbook.
- Address the reader as "you", warm and direct, like the German.
- Natural English, not word-for-word. Keep the meaning and every fact,
  number and claim exactly; do not add or drop content.
- German quotes „…“ become “…”. Dashes — stay as em dashes.
- Keep sentence-level structure roughly (one German paragraph = one English
  paragraph).
