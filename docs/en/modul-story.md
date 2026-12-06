# Dialogues and narration: the story module

A landlady who remembers you, a trader who sells only for enough gold, a
question that turns up only after the rumours -- conversations with
answers, conditions and memory. `story` reads them from a small text file
and hands them to the program event by event: a line, a choice, an own
command, the end. The program does the drawing (speech bubbles, figures,
buttons), so the same story runs in the text window, in the gui and in a
game. `story` is a [module of its own](eigene-module.md) -- a library that
`IMPORT "story"` loads, not part of the runtime.

## Getting it

```bash
dhrt paket suche dialog
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-story/drachenhauch-modul-story.zip --als story
```

This puts the library for every system into `pakete/story/`. To build it
yourself: `cargo build --release` in
[`rust/module/story`](../../rust/module/story/README.md) and put the
library next to the program.

## A story

```text
<<declare gold = 3>>

=== start
Wirt: Willkommen im Drachenhauch! #froh
<<if visited("geruechte")>>
Wirt: Na, noch mehr Neuigkeiten gefällig?
<<endif>>
-> Ein Bier, bitte. <<if gold >= 2>>
    <<set gold = gold - 2>>
    <<play zapfen.wav>>
    Wirt: Wohl bekomm's! Du hast noch {gold} Gold.
-> Was gibt es Neues? <<once>>
    <<jump geruechte>>
-> Tschüss.
    <<stop>>
<<jump start>>

=== geruechte
Wirt: Im Wald soll ein Drache schlafen.
<<jump start>>
```

As `taverne.story` next to the program:

```basic
IMPORT "story"
DIM s AS STORY = STORY_LOAD("taverne.story")
STORY_START(s)
DO
    DIM e AS STRING = STORY_NEXT(s)
    IF e = "line" THEN
        PRINT STORY_SPEAKER$(s); ": "; STORY_TEXT$(s)
    ELSEIF e = "choices" THEN
        DIM a AS ARRAY OF STRING = STORY_CHOICES(s)
        DIM i AS INTEGER
        FOR i = 0 TO LEN(a) - 1
            PRINT i + 1; ". "; a[i]
        NEXT
        DIM nr AS INTEGER
        INPUT "> ", nr
        STORY_CHOOSE(s, nr - 1)
    ELSEIF e = "command" THEN
        PRINT "(Befehl "; STORY_COMMAND$(s); ")"
    ELSE
        EXIT DO
    END IF
LOOP
```

`STORY_NEXT` computes up to the next event and says which one it is:
`line` (a line -- speaker, text, tags), `choices` (a choice -- the program
has to call `STORY_CHOOSE` before it goes on), `command` (an own command
like `<<play zapfen.wav>>`) or `end`. A complete program with a drawn
tavern, faces from the tags and a saved state is
[`examples/taverne`](../../examples/taverne/LIESMICH.md) (German).

## The language

* **Nodes** `=== name` begin a section (letters, digits, `_`; case does
  not matter). When a node ends, the conversation ends -- unless it was a
  detour (`<<detour>>`).
* **Lines** `Speaker: text` -- the speaker is what stands before the
  first `: ` (up to 32 characters, letters, digits, spaces, `_ - ' .`, a
  letter first). Without a speaker the narrator speaks
  (`STORY_SPEAKER$` = `""`). `{expression}` inserts a value:
  `Du hast {gold} Gold.`
* **Tags** `#word` at the end of a line travel along (`STORY_TAGS`,
  `STORY_HAS_TAG`): mood, picture of the figure, voice.
* **Answers** `-> text`: consecutive ones form a choice, what stands
  indented below belongs to the answer. Afterwards it goes on after the
  choice. `<<if condition>>` at the end offers the answer only while the
  condition holds; `<<once>>` only until it was chosen once; tags work too
  (`STORY_CHOICE_TAGS`). If no answer is left, it goes on right after the
  choice.
* **Conditional line:** `Wirt: Schön, dich zu sehen. <<if visits("start") > 1>>`.
* **Comments** `//` at the start of a line. A `\` takes the next
  character literally: `\:`, `\{`, `\#`, `\<<`.

| Command | What it does |
|---|---|
| `<<if b>>` … `<<elseif b>>` … `<<else>>` … `<<endif>>` | branching |
| `<<set x = expression>>` | sets a variable (creates it if it does not exist) |
| `<<declare x = value>>` | initial value, only before the first node |
| `<<jump node>>`, `<<jump {expression}>>` | jumps to a node |
| `<<detour node>>`, `<<return>>` | detour: back at the end of the node (or on `return`) |
| `<<stop>>` | end of the conversation |
| `<<name args …>>` | any other: an event `command` for the program |

**Expressions** know numbers, text in `"…"`, `true`/`false`, variables,
`+ - * / %` (also `mod`), comparisons (`=` or `==`, `<>` or `!=`,
`< <= > >=`), `and or not` and three functions: `visited("k")` (was the
node already on?), `visits("k")` (how often), `dice(n)` (1 to n). As in
Drachenhauch `/` always returns a float, `%` rounds down, and text is
joined with `+`, not mixed with numbers.

**Variables are strict:** once INTEGER, always INTEGER (a whole number
may go into a FLOAT variable). Reading a variable nobody set is an error
with file and line -- a typo shows up at once. Jumps to nodes that do not
exist are reported by `STORY_LOAD` already.

## Own commands

```text
-> Ich kaufe die Karte. <<if gold >= 5>>
    <<set gold = gold - 5>>
    <<give Karte>>
    <<play "kasse klingelt.wav">>
```

The program gets an event `command` for each: `STORY_COMMAND$` is the
name (`give`), `STORY_COMMAND_ARGS` the arguments (`["Karte"]`, split at
white space, `"…"` holds together, `{expression}` is already inserted),
`STORY_TEXT$` the whole command. What it means is up to the program:
sound, item, camera, light, waiting.

## Variables, saved state

The program reads and sets the variables of the story with
`STORY_SET`/`STORY_GET` -- so the story knows the player's gold and the
game knows the decisions made in the conversation:

```basic
STORY_SET(s, "gold", spielerGold)
STORY_SET(s, "name", "Ida")
IF STORY_GET(s, "karte") THEN PRINT "Du hast die Karte."
```

`STORY_SAVE$` returns the whole state as text: variables, how often each
node was visited, chosen `<<once>>` answers, the dice and the position in
the conversation. `STORY_RESTORE` reads it back; a line or choice that was
just showing comes once more on the next `STORY_NEXT`. It is stored where
the program likes (file, `save` module, database). The position fits the
same file only -- if the story changed, variables and visits still hold,
and `STORY_START` is the safe way.

## Commands

| Command | What it does |
|---|---|
| `STORY_LOAD(path)` | reads a story from a file (UTF-8, up to 4 MB) |
| `STORY_NEW(source, name = "story")` | reads a story from a text; `name` stands in errors instead of the file |
| `STORY_FREE(story)` | frees the story |
| `STORY_START(story, node = "start")` | starts at a node; variables and visits stay |
| `STORY_NEXT(story)` | up to the next event: `line`, `choices`, `command` or `end` |
| `STORY_SPEAKER$(story)` | who speaks the line, `""` = narrator |
| `STORY_TEXT$(story)` | the text of the line (for a command: the whole command) |
| `STORY_TAGS(story)` | the tags of the line as `ARRAY OF STRING` |
| `STORY_HAS_TAG(story, tag)` | does the line have the tag (case does not matter, `#` may stand before it)? |
| `STORY_CHOICES(story)` | the offered answers |
| `STORY_CHOICE_COUNT(story)` | how many answers are offered, 0 outside a choice |
| `STORY_CHOICE_TAGS(story, index)` | the tags of answer `index` (from 0) |
| `STORY_CHOOSE(story, index)` | takes answer `index` (from 0) |
| `STORY_COMMAND$(story)` | the name of the own command, otherwise `""` |
| `STORY_COMMAND_ARGS(story)` | its arguments |
| `STORY_SET(story, name, value)` | sets a variable (BOOLEAN, INTEGER, FLOAT, STRING) |
| `STORY_GET(story, name)` | the value of a variable, in its type |
| `STORY_HAS(story, name)` | does the variable exist? |
| `STORY_VARIABLES(story)` | the names of all variables |
| `STORY_NODES(story)` | the names of all nodes |
| `STORY_NODE$(story)` | the node of the current event |
| `STORY_VISITS(story, node)` | how often the node was entered |
| `STORY_LINE(story)` | the source line of the current event, 0 without |
| `STORY_SAVE$(story)` | the state as text |
| `STORY_RESTORE(story, state)` | reads a state from `STORY_SAVE$` |
| `STORY_SET_SEED(story, seed)` | seed for `dice` -- same seed, same throws on every system |

## Limits

One `STORY_NEXT` computes at most a million steps (otherwise a loop of
`<<jump>>` without a line is the reason), detours go 100 deep.
Translating works with one file per language (`taverne.en.story`) --
built the same way, variables and saved state hold for both.

## Errors

In the usual wording, German, English under `DHRT_LANG=en`, with file and
line of the story:
`STORY_LOAD: taverne.story:12: there is no node wald`,
`STORY_NEXT: taverne.story:7: there is no variable gold`,
`STORY_NEXT: the choice is waiting -- first STORY_CHOOSE`.
A freed story reports like every handle ("the STORY handle 0 was released
with STORY_FREE").

The design with its decisions is in
[intern/entwurf-modul-story.md](../intern/entwurf-modul-story.md) (German).
