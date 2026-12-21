# Grammatik prüfen: das Modul grammar

„Sie kam ohne ihrem Mantel.“ Eine Rechtschreibprüfung findet daran nichts,
jedes Wort ist richtig geschrieben. `grammar` prüft, ob die Wörter
zusammenpassen: Artikel, Eigenschaftswort und Hauptwort, der Fall nach einem
Verhältniswort oder Verb, Person und Zahl des Verbs, die Satzstellung und
leicht Verwechseltes wie das und dass. Zu fast jedem Fund gibt es einen
Vorschlag. Es ist ein [eigenes Modul](eigene-module.md) -- eine Bibliothek,
die `IMPORT "grammar"` lädt, nicht Teil der Laufzeit. Geprüft wird
Deutsch, auf dem eigenen Rechner: kein Dienst im Netz, kein Java, keine
zweite Datei.

## Holen

```bash
dhrt paket suche grammar
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-grammar/drachenhauch-modul-grammar.zip --als grammar
```

Das legt die Bibliothek für alle Systeme nach `pakete/grammar/`. Selbst
bauen: `cargo build --release` in
[`rust/module/grammar`](../rust/module/grammar/README.md) und die Bibliothek
neben das Programm legen.

## Der erste Text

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

`GRAMMAR_CHECK` prüft den ganzen Text und sagt, wie viele Funde es sind; die
Befehle danach fragen sie ab, gezählt ab 0 und in der Reihenfolge des
Textes. Ein neuer Aufruf ersetzt die alten Funde. Die Stelle zählt in
Zeichen wie `MID$`. Ein Vorschlag ersetzt genau diese Stelle:

```basic
t = LEFT$(t, GRAMMAR_START(g, 0)) + GRAMMAR_SUGGESTIONS(g, 0)[0] + MID$(t, GRAMMAR_START(g, 0) + GRAMMAR_LENGTH(g, 0))
```

Wer mehrere Vorschläge einsetzt, beginnt hinten: so bleiben die Stellen
davor richtig. Die Liste kann leer sein, wenn dem Modul nichts einfällt.

## Im Zweifel still

Das Modul kennt rund 550 000 Wortformen und zu jeder alle Lesarten: „der
Mann“, „der Frau“, „der Frauen“. Es meldet eine Stelle nur, wenn **keine**
Lesart passt. Ein Wort, das es nicht kennt, einen Namen oder ein
Fürwort, das auch Artikel sein könnte, lässt es in Ruhe. Darum übersieht es
Fehler, stört aber selten. Gemessen an 150 falschen Sätzen und 9 300 Wörtern
richtigem Text, beides eigens dafür geschrieben und vor dem Lauf nicht
angesehen, im Vergleich mit LanguageTool 6.6:

| | falsche Sätze gefunden | falscher Alarm im richtigen Text |
|---|---|---|
| `grammar` | 68 von 150 | 3 |
| LanguageTool | 34 von 150 | 2 |

In 60 der 68 Sätze machte ein Vorschlag genau den richtigen Satz daraus. Die
drei falschen Alarme sind inzwischen behoben. Mehr als die Hälfte der Fehler
bleibt also unentdeckt: Das Modul hilft beim Durchsehen, es nimmt es nicht
ab. An Sätzen, an denen seine Regeln gebaut wurden, findet es fast alles --
das sagt nichts über einen fremden Text.

Ein Fachwort, das im Wörterbuch ein anderes Geschlecht hat („das Uniform“
eines Shaders), meldet es. `GRAMMAR_KNOWS` fragt das Wörterbuch.

## Regeln ein- und ausschalten

Jeder Fund nennt seine Regel. Wer eine nicht will, schaltet sie ab:

```basic
GRAMMAR_SET_RULE(g, "repeat", FALSE)
DIM r AS STRING
FOR EACH r IN GRAMMAR_RULES()
    PRINT IIF(GRAMMAR_GET_RULE(g, r), "an   ", "aus  "); r; ": "; GRAMMAR_RULE_TITLE$(r)
NEXT
```

| Regel | prüft | Beispiel |
|---|---|---|
| `agreement` | Artikel, Eigenschaftswort, Hauptwort | „ein alter Haus“ |
| `case` | den Fall nach einem Verhältniswort | „ohne ihrem Mantel“, „wegen dem Nebel“ (in wörtlicher Rede nicht) |
| `object` | den Fall und das Verhältniswort, die ein Verb verlangt | „Sie half den alten Mann“, „Er wartet für mich“ |
| `person` | ob Verb und Täter zusammenpassen | „Wir hat keine Zeit“ |
| `subject` | dass es einer tut, und nur einer | „Er sah ein großer Vogel“ |
| `relative` | das Fürwort im Nebensatz | „Die Frau, der gestern kam“ |
| `verb_form` | Nennform, Mittelwort, haben und sein | „Ich habe gegangen“, „er schreibte“, „als er zurück kam“ |
| `word_order` | wo das Verb steht | „Gestern ich habe ihn gesehen“, „weil er ist krank“ |
| `tense` | die Zeiten von Haupt- und Nebensatz | „Nachdem er gegessen hatte, geht er“ |
| `mixup` | das und dass, seid und seit, als und wie, den und denn | „Ich glaube, das er kommt“ |
| `repeat` | doppelt Stehengebliebenes | „und und“, „Er ging lief nach Hause“ |

## Auszeichnungen im Text

In einem Markdown-Text stehen Zeichen, die nicht zum Satz gehören.
`GRAMMAR_SET_IGNORE` nennt sie; geprüft wird dann, als wären sie nicht da,
die Stellen zählen sie weiter mit, und die Vorschläge setzen sie wieder ein:

```basic
GRAMMAR_SET_IGNORE(g, "*_")
PRINT GRAMMAR_CHECK(g, "Er nahm seinen **alte** Mantel."); " "; GRAMMAR_SUGGESTIONS(g, 0)[0]
```

```text
1 seinen **alten** Mantel
```

Jeder Zeilenumbruch beendet einen Satz. Ein Absatz, der im Text umbrochen
ist, wird darum besser vorher zu einer Zeile.

## In einem Schreibprogramm

`GRAMMAR_CHECK` braucht für eine Buchseite weniger als eine Millisekunde
(370 000 Wörter in einer Sekunde). Es genügt, beim Tippen den Absatz unter der
Schreibmarke zu prüfen; ein eigener Faden ist nicht nötig. Den Satz, an dem
gerade geschrieben wird, lässt man am besten aus, bis er zu Ende ist: ein
halber Satz ist meistens falsch.

## Grundform und Beugung

Ein Synonymwörterbuch kennt „gehen“, im Text steht „ging“.
`GRAMMAR_BASE_FORMS` findet die Grundform, `GRAMMAR_INFLECT` beugt ein
anderes Wort so, wie das alte dasteht:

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

Beides liefert eine Liste, denn manche Form ist mehrdeutig, und ein
trennbares Verb steht im Hauptsatz in zwei Teilen („er brach auf“), im
Nebensatz in einem („als er aufbrach“). Das Wahrscheinlichste steht vorn.
Leer ist sie, wenn das Wort unbekannt ist oder sich nicht so beugen lässt:
aus „gehen“ wird nichts, was an der Stelle von „Haus“ stehen könnte. Vor dem
Muster darf stehen, was im Satz davorsteht („vor dem Haus“); ein Artikel oder
Verhältniswort klärt den Fall. Den Artikel selbst ändert der Befehl nicht.

Soll er mit, samt den Eigenschaftswörtern davor, nimmt man
`GRAMMAR_INFLECT_GROUP`. Das Muster endet mit dem alten Hauptwort, und heraus
kommt die ganze Gruppe im selben Fall:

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

`GRAMMAR_CHECK` hülfe hier nicht immer: „das alte Hütte“ meldet es, „der
Bahn“ nicht, denn das gibt es auch, nur in einem anderen Fall. Lässt das
Muster den Fall offen („das Haus“), kommen mehrere Gruppen. Leer ist die
Liste, wenn das Muster nicht mit Artikel und Hauptwort endet.

## Befehle

| Befehl | Was er tut |
|---|---|
| `GRAMMAR_NEW(language = "de")` | ein Prüfer; es gibt nur `"de"` |
| `GRAMMAR_FREE(grammar)` | gibt ihn frei |
| `GRAMMAR_CHECK(grammar, text)` | prüft den Text, liefert die Zahl der Funde |
| `GRAMMAR_COUNT(grammar)` | die Zahl der Funde der letzten Prüfung |
| `GRAMMAR_START(grammar, index)` | wo der Fund beginnt, in Zeichen ab 0 |
| `GRAMMAR_LENGTH(grammar, index)` | seine Länge in Zeichen |
| `GRAMMAR_MESSAGE$(grammar, index)` | was nicht stimmt, ein deutscher Satz |
| `GRAMMAR_RULE$(grammar, index)` | der Name der Regel |
| `GRAMMAR_SUGGESTIONS(grammar, index)` | Vorschläge für die Stelle, das Beste zuerst |
| `GRAMMAR_RULES()` | die Namen aller Regeln |
| `GRAMMAR_RULE_TITLE$(rule)` | was eine Regel prüft, als deutscher Text |
| `GRAMMAR_SET_RULE(grammar, rule, on)` | schaltet eine Regel ein oder aus |
| `GRAMMAR_GET_RULE(grammar, rule)` | ist sie eingeschaltet? |
| `GRAMMAR_SET_IGNORE(grammar, chars)` | Zeichen, die es übergeht; `""` für keine |
| `GRAMMAR_GET_IGNORE$(grammar)` | diese Zeichen |
| `GRAMMAR_KNOWS(word)` | kennt das Wörterbuch das Wort? |
| `GRAMMAR_BASE_FORMS(word)` | die Grundformen eines Worts („ging“: „gehen“), leer, wenn es unbekannt ist |
| `GRAMMAR_INFLECT(base, like)` | beugt die Grundform `base` so, wie `like` gebeugt ist |
| `GRAMMAR_INFLECT_GROUP(base, like)` | das Hauptwort `base` samt Artikel und Eigenschaftswörtern in dem Fall, in dem `like` endet |

## Grenzen

Nur Deutsch, in neuer Rechtschreibung. Es prüft weder die Rechtschreibung
noch Kommas, und es versteht nicht, was ein Satz bedeutet: „Er stieg auf dem
Berg“ kann richtig sein. Dialekt und Umgangssprache („ohne meinem Wissen“
als Absicht einer Figur) meldet es wie einen Fehler; nur „wegen“ mit dem
Dativ lässt es in wörtlicher Rede (zwischen Anführungszeichen) stehen. Es ersetzt kein
Lektorat.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch:
`GRAMMAR_NEW: die Sprache 'fr' gibt es nicht, nur de`,
`GRAMMAR_START: den Fund 4 gibt es nicht (0 bis 1)`,
`GRAMMAR_SET_RULE: die Regel 'komma' gibt es nicht -- es gibt agreement, case, …`.
Nach `GRAMMAR_FREE` meldet sich das Handle wie jedes andere. Die Meldungen
**über den geprüften Text** sind immer deutsch.

## Lizenz

Das Modul steht unter MIT oder Apache-2.0 wie Drachenhauch. Sein Wörterbuch
stammt aus [german-pos-dict](https://github.com/languagetool-org/german-pos-dict)
(ursprünglich aus Morphy, erweitert um Formen von korrekturen.de) und steht unter **CC BY-SA 4.0**. Wer ein Programm mit dem Modul weitergibt,
nennt diese Quelle, etwa im Info-Fenster; die Datei `LICENSE` im Paket sagt
es ausführlich. Der eigene Programmtext fällt nicht darunter.

Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-grammar.md](intern/entwurf-modul-grammar.md).
