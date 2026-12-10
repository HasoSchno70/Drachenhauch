# story -- dialogues and narration for Drachenhauch / Dialoge und Erzählung für Drachenhauch

A module of its own (native library), not part of the runtime: nodes,
lines, answers, conditions and variables from a small text file, handed to
the program event by event. The program draws the speech bubbles.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Knoten, Zeilen,
Antworten, Bedingungen und Variablen aus einer kleinen Textdatei, Ereignis
für Ereignis an das Programm. Die Sprechblasen zeichnet das Programm.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-story/drachenhauch-modul-story.zip --als story
```

```
=== start
Wirt: Willkommen! #froh
-> Ein Bier, bitte. <<if gold >= 2>>
    <<set gold = gold - 2>>
    Wirt: Du hast noch {gold} Gold.
-> Tschüss.
    <<stop>>
<<jump start>>
```

```basic
IMPORT "story"
DIM s AS STORY = STORY_LOAD("taverne.story")
STORY_SET(s, "gold", 3)
STORY_START(s)
WHILE STORY_NEXT(s) <> "end"
    PRINT STORY_SPEAKER$(s); ": "; STORY_TEXT$(s)
    IF STORY_CHOICE_COUNT(s) > 0 THEN STORY_CHOOSE(s, 0)
WEND
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `STORY_LOAD(path) AS STORY`, `STORY_NEW(source, name = "story") AS STORY` | read a story / eine Geschichte lesen |
| `STORY_START`, `STORY_NEXT` | play: `line`, `choices`, `command`, `end` / abspielen |
| `STORY_SPEAKER$`, `STORY_TEXT$`, `STORY_TAGS`, `STORY_HAS_TAG`, `STORY_LINE`, `STORY_NODE$` | the current line / die aktuelle Zeile |
| `STORY_CHOICES`, `STORY_CHOICE_COUNT`, `STORY_CHOICE_TAGS`, `STORY_CHOOSE` | answers / Antworten |
| `STORY_COMMAND$`, `STORY_COMMAND_ARGS` | own commands `<<name args>>` / eigene Befehle |
| `STORY_SET`, `STORY_GET`, `STORY_HAS`, `STORY_VARIABLES` | variables / Variablen |
| `STORY_NODES`, `STORY_VISITS`, `STORY_SAVE$`, `STORY_RESTORE`, `STORY_SET_SEED`, `STORY_FREE` | nodes, state, the handle / Knoten, Spielstand, das Handle |

Manual / Handbuch: [docs/modul-story.md](../../../docs/modul-story.md),
[docs/en/modul-story.md](../../../docs/en/modul-story.md). Example /
Beispiel: [examples/taverne](../../../examples/taverne/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-story-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/sprache.rs` (reading a story), `src/ausdruck.rs` (expressions),
`src/lauf.rs` (playing, state) -- `cargo test`. No crates besides the
module interface.
