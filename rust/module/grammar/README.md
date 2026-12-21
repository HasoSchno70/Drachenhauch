# grammar -- German grammar checking for Drachenhauch / Deutsche Grammatik prüfen für Drachenhauch

A module of its own (native library), not part of the runtime: it checks
German texts for article/adjective/noun agreement, the case after
prepositions and verbs, person and number, word order and common mix-ups, and
suggests what could stand there. Everything runs locally, the dictionary is
inside the library.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: es prüft deutsche
Texte auf Artikel, Fälle, Verben, Satzstellung und leicht Verwechseltes und
schlägt vor, wie es heißen könnte. Alles läuft auf dem eigenen Rechner, das
Wörterbuch steckt in der Bibliothek.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-grammar/drachenhauch-modul-grammar.zip --als grammar
```

```basic
IMPORT "grammar"
DIM g AS GRAMMAR = GRAMMAR_NEW()
DIM i AS INTEGER
FOR i = 0 TO GRAMMAR_CHECK(g, "Sie kam ohne ihrem Mantel.") - 1
    PRINT GRAMMAR_MESSAGE$(g, i); ": "; JOIN$(GRAMMAR_SUGGESTIONS(g, i), " | ")
NEXT
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `GRAMMAR_NEW(language = "de") AS GRAMMAR`, `GRAMMAR_FREE` | a checker / ein Prüfer |
| `GRAMMAR_CHECK(grammar, text)`, `GRAMMAR_COUNT` | check, number of findings / prüfen, Zahl der Funde |
| `GRAMMAR_START`, `GRAMMAR_LENGTH` | where, in characters / wo, in Zeichen |
| `GRAMMAR_MESSAGE$`, `GRAMMAR_RULE$`, `GRAMMAR_SUGGESTIONS` | what is wrong, which rule, better / was nicht stimmt, welche Regel, besser |
| `GRAMMAR_RULES`, `GRAMMAR_RULE_TITLE$`, `GRAMMAR_SET_RULE`, `GRAMMAR_GET_RULE` | switch rules / Regeln schalten |
| `GRAMMAR_SET_IGNORE`, `GRAMMAR_GET_IGNORE$` | characters to pass over / Zeichen übergehen (Markdown) |
| `GRAMMAR_KNOWS(word)` | is it in the dictionary? / steht es im Wörterbuch? |
| `GRAMMAR_BASE_FORMS(word)`, `GRAMMAR_INFLECT(base, like)` | "ging" -> "gehen", "laufen" like "ging" -> "lief" / Grundform und Beugung |
| `GRAMMAR_INFLECT_GROUP(base, like)` | "Bahn" like "und der Zug" -> "die Bahn" / samt Artikel und Eigenschaftswörtern |

Manual / Handbuch: [docs/modul-grammar.md](../../../docs/modul-grammar.md),
[docs/en/modul-grammar.md](../../../docs/en/modul-grammar.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-grammar-<n>`) for
Windows, Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/satz.rs` (words and sentences), `src/formen.rs` (the dictionary),
`src/regeln.rs`, `verb.rs`, `valenz.rs`, `teilsatz.rs`, `satzbau.rs`,
`umbau.rs`, `wendung.rs`, `stark.rs`, `wechsel.rs` (the rules), `src/vorschlag.rs` (suggestions), `src/beugen.rs` (base forms and inflection) -- `cargo test` checks the sentences
in `pruefung/`. One crate besides the module interface: `fst`.
`cargo run --release --example pruefen -- nur text.txt` checks a file without
a program, `--example zeig -- Wort` prints a dictionary entry, `--example
woerterbuch` and `--example beugung` rebuild the dictionary, `--example
beugen -- ging laufen eilen` inflects words.

License: MIT OR Apache-2.0, the dictionary in `daten/` CC BY-SA 4.0 (see
[LICENSE](LICENSE)). / Lizenz: MIT oder Apache-2.0, das Wörterbuch in `daten/`
CC BY-SA 4.0.
