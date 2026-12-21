# Checking grammar: the grammar module

"Sie kam ohne ihrem Mantel." A spell checker finds nothing wrong there, every
word is spelled correctly. `grammar` checks whether the words of a **German**
text fit together: article, adjective and noun, the case after a preposition
or a verb, person and number of the verb, word order, and pairs that are
easily mixed up such as das and dass. Almost every finding comes with a
suggestion. It is a [module of its own](eigene-module.md) -- a library that
`IMPORT "grammar"` loads, not part of the runtime. Everything happens on your
own computer: no service on the net, no Java, no second file.

## Getting it

```bash
dhrt paket suche grammar
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-grammar/drachenhauch-modul-grammar.zip --als grammar
```

This puts the library for all systems into `pakete/grammar/`. To build it
yourself: `cargo build --release` in
[`rust/module/grammar`](../../rust/module/grammar/README.md), then put the
library next to the program.

## The first text

```basic
IMPORT "grammar"
DIM g AS GRAMMAR = GRAMMAR_NEW()
DIM t AS STRING = "Sie kam ohne ihrem Mantel. Die Kinder spielt im Garten."
DIM i AS INTEGER
FOR i = 0 TO GRAMMAR_CHECK(g, t) - 1
    PRINT MID$(t, GRAMMAR_START(g, i), GRAMMAR_LENGTH(g, i))
    PRINT "  "; GRAMMAR_MESSAGE$(g, i)
    PRINT "  besser: "; JOIN$(GRAMMAR_SUGGESTIONS(g, i), " oder ")
NEXT
```

```text
ohne ihrem Mantel
  Nach „ohne“ steht der Akkusativ (wen?)
  besser: ohne ihren Mantel
Die Kinder spielt
  „Die Kinder“ und „spielt“ passen nicht zusammen
  besser: Die Kinder spielen
```

`GRAMMAR_CHECK` checks the whole text and returns the number of findings; the
commands after it ask for them, counted from 0 and in the order of the text.
A new call replaces the old findings. Positions count in characters like
`MID$`. A suggestion replaces exactly that place:

```basic
t = LEFT$(t, GRAMMAR_START(g, 0)) + GRAMMAR_SUGGESTIONS(g, 0)[0] + MID$(t, GRAMMAR_START(g, 0) + GRAMMAR_LENGTH(g, 0))
```

To insert several suggestions, start at the end: that keeps the positions
before them valid. The list can be empty when the module has no idea.

## Silent when in doubt

The module knows about 550,000 word forms and every reading of each: "der
Mann", "der Frau", "der Frauen". It reports a place only when **no** reading
fits. A word it does not know, a name, or a pronoun that could also be an
article is left alone. So it misses mistakes but rarely gets in the way.
Measured on 150 wrong sentences and 9,300 words of correct text, both written
for this purpose and not looked at before the run, compared with
LanguageTool 6.6:

| | wrong sentences found | false alarms in the correct text |
|---|---|---|
| `grammar` | 68 of 150 | 3 |
| LanguageTool | 34 of 150 | 2 |

In 60 of the 68 sentences a suggestion produced exactly the right sentence.
The three false alarms have been fixed since. More than half of the mistakes
still go unnoticed: the module helps with proofreading, it does not replace
it. On the sentences its rules were built on it finds nearly everything --
which says nothing about a text it has never seen.

It does report a technical term whose gender differs in the dictionary ("das
Uniform" of a shader). `GRAMMAR_KNOWS` asks the dictionary.

## Switching rules on and off

Every finding names its rule. Switch off the ones you do not want:

```basic
GRAMMAR_SET_RULE(g, "repeat", FALSE)
DIM r AS STRING
FOR EACH r IN GRAMMAR_RULES()
    PRINT IIF(GRAMMAR_GET_RULE(g, r), "an   ", "aus  "); r; ": "; GRAMMAR_RULE_TITLE$(r)
NEXT
```

| Rule | checks | Example |
|---|---|---|
| `agreement` | article, adjective, noun | "ein alter Haus" |
| `case` | the case after a preposition | "ohne ihrem Mantel", "wegen dem Nebel" (not in direct speech) |
| `object` | the case and the preposition a verb demands | "Sie half den alten Mann", "Er wartet für mich" |
| `person` | whether verb and subject fit | "Wir hat keine Zeit" |
| `subject` | that there is a subject, and only one | "Er sah ein großer Vogel" |
| `relative` | the relative pronoun | "Die Frau, der gestern kam" |
| `verb_form` | infinitive, participle, haben and sein | "Ich habe gegangen", "er schreibte", "als er zurück kam" |
| `word_order` | where the verb stands | "Gestern ich habe ihn gesehen", "weil er ist krank" |
| `tense` | the tenses of main and subordinate clause | "Nachdem er gegessen hatte, geht er" |
| `mixup` | das and dass, seid and seit, als and wie, den and denn | "Ich glaube, das er kommt" |
| `repeat` | what was left standing twice | "und und", "Er ging lief nach Hause" |

## Markup in the text

A Markdown text contains characters that do not belong to the sentence.
`GRAMMAR_SET_IGNORE` names them; the check then works as if they were not
there, positions still count them, and suggestions put them back:

```basic
GRAMMAR_SET_IGNORE(g, "*_")
PRINT GRAMMAR_CHECK(g, "Er nahm seinen **alte** Mantel."); " "; GRAMMAR_SUGGESTIONS(g, 0)[0]
```

```text
1 seinen **alten** Mantel
```

Every line break ends a sentence. Join a paragraph that is wrapped in the
text into one line first.

## In a writing program

`GRAMMAR_CHECK` needs less than a millisecond for a page of a book (370,000
words in one second). While typing it is enough to check the paragraph under
the caret; no thread of its own is needed. It is best to leave out the
sentence being written until it is finished: half a sentence is usually
wrong.

## Base form and inflection

A thesaurus knows “gehen”, the text says “ging”. `GRAMMAR_BASE_FORMS` finds
the base form, `GRAMMAR_INFLECT` inflects another word the way the old one
stands there:

```basic
PRINT JOIN$(GRAMMAR_BASE_FORMS("ging"), ", ")
PRINT JOIN$(GRAMMAR_INFLECT("laufen", "ging"), ", ")
PRINT JOIN$(GRAMMAR_INFLECT("aufbrechen", "ging"), ", ")
PRINT JOIN$(GRAMMAR_INFLECT("Hütte", "vor dem Haus"), ", ")
PRINT JOIN$(GRAMMAR_INFLECT("gut", "ein schöner"), ", ")
```

```text
gehen
lief
aufbrach, brach auf
Hütte
guter, besser
```

Both return a list, because some forms are ambiguous, and a separable verb
stands in two parts in a main clause (“er brach auf”) and in one in a
subordinate clause (“als er aufbrach”). The most likely one comes first. The
list is empty when the word is unknown or cannot be inflected that way:
nothing made from “gehen” could take the place of “Haus”. The pattern may
begin with the words before it in the sentence (“vor dem Haus”); an article
or a preposition settles the case. The command does not change the article
itself.

To take it along, together with the adjectives before the noun, use
`GRAMMAR_INFLECT_GROUP`. The pattern ends with the old noun, and the result is
the whole group in the same case:

```basic
PRINT JOIN$(GRAMMAR_INFLECT_GROUP("Bahn", "und der Zug"), ", ")
PRINT JOIN$(GRAMMAR_INFLECT_GROUP("Hütte", "Das alte Haus"), ", ")
PRINT JOIN$(GRAMMAR_INFLECT_GROUP("Weg", "auf der Straße"), ", ")
PRINT JOIN$(GRAMMAR_INFLECT_GROUP("Bahn", "im Zug"), ", ")
```

```text
die Bahn
Die alte Hütte
dem Weg
in der Bahn
```

`GRAMMAR_CHECK` would not always help here: it reports “das alte Hütte” but
not “der Bahn”, because that exists too, only in another case. If the pattern
leaves the case open (“das Haus”), there are several groups. The list is empty
when the pattern does not end with an article and a noun.

## Commands

| Command | What it does |
|---|---|
| `GRAMMAR_NEW(language = "de")` | a checker; there is only `"de"` |
| `GRAMMAR_FREE(grammar)` | frees it |
| `GRAMMAR_CHECK(grammar, text)` | checks the text, returns the number of findings |
| `GRAMMAR_COUNT(grammar)` | the number of findings of the last check |
| `GRAMMAR_START(grammar, index)` | where the finding starts, in characters from 0 |
| `GRAMMAR_LENGTH(grammar, index)` | its length in characters |
| `GRAMMAR_MESSAGE$(grammar, index)` | what is wrong, a German sentence |
| `GRAMMAR_RULE$(grammar, index)` | the name of the rule |
| `GRAMMAR_SUGGESTIONS(grammar, index)` | suggestions for the place, the best first |
| `GRAMMAR_RULES()` | the names of all rules |
| `GRAMMAR_RULE_TITLE$(rule)` | what a rule checks, as a German text |
| `GRAMMAR_SET_RULE(grammar, rule, on)` | switches a rule on or off |
| `GRAMMAR_GET_RULE(grammar, rule)` | is it switched on? |
| `GRAMMAR_SET_IGNORE(grammar, chars)` | characters it passes over; `""` for none |
| `GRAMMAR_GET_IGNORE$(grammar)` | these characters |
| `GRAMMAR_KNOWS(word)` | does the dictionary know the word? |
| `GRAMMAR_BASE_FORMS(word)` | the base forms of a word (“ging”: “gehen”), empty if it is unknown |
| `GRAMMAR_INFLECT(base, like)` | inflects the base form `base` the way `like` is inflected |
| `GRAMMAR_INFLECT_GROUP(base, like)` | the noun `base` with article and adjectives in the case `like` ends in |

## Limits

German only, in the current spelling. It checks neither spelling nor commas,
and it does not understand what a sentence means: "Er stieg auf dem Berg" can
be right. It reports dialect and colloquial speech ("ohne meinem Wissen" as a
character's way of talking) like a mistake; only "wegen" with the dative is
left alone in direct speech (between quotation marks). It does not replace an editor.

## Errors

In the usual wording, German, and English with `DHRT_LANG=en`:
`GRAMMAR_NEW: there is no language 'fr', only de`,
`GRAMMAR_START: there is no finding 4 (0 to 1)`,
`GRAMMAR_SET_RULE: there is no rule 'komma' -- there are agreement, case, …`.
After `GRAMMAR_FREE` the handle reports itself like any other. Messages
**about the checked text** are always German.

## License

The module is under MIT or Apache-2.0 like Drachenhauch. Its dictionary comes
from [german-pos-dict](https://github.com/languagetool-org/german-pos-dict)
(originally from Morphy, extended with forms from korrekturen.de) and is under **CC BY-SA 4.0**. If you pass on a program with this module, name
that source, for example in the about window; the file `LICENSE` in the
package says it in full. Your own program text is not affected.

The design with its decisions is in
[intern/entwurf-modul-grammar.md](../intern/entwurf-modul-grammar.md) (German).
