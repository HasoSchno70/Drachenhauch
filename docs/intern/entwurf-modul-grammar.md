# Entwurf: das Modul grammar (Grammatik prüfen)

Stand 2026-12-13, gebaut als `rust/module/grammar` (ein eigenes Modul wie
story und items, kein Teil der Laufzeit). Handbuch:
[modul-grammar.md](../modul-grammar.md).

## Wozu

Ein Schreibprogramm in Drachenhauch braucht neben der Rechtschreibung auch
die Grammatik. Der erste Weg war LanguageTool als Zusatz: 391 MB, ein Java
dazu, ein Dienst auf einem Port, ein halbes Gigabyte Speicher, rund eine
Drittelsekunde je Satz. Eine Probe fragte, wie weit man mit eigenen Regeln
und einem Wörterbuch der Wortformen kommt; sie lag bei Artikeln und Fällen
gleichauf und bei Verben zurück. Daraus wurde das Modul, mit den Verben
zuerst.

## Nicht nachgebaut

LanguageTool hat für Deutsch einige tausend Regeln, die meisten für einzelne
Wendungen. Keine davon ist übernommen, auch nicht seine Listen `added.txt`
und `removed.txt` (LGPL). Gemeinsam ist nur das Wörterbuch german-pos-dict
(CC BY-SA 4.0); was darin fehlt oder stört, steht in
`examples/woerterbuch.rs` (`falsch`, `EIGENE`).

## Im Zweifel still

Zu jeder Form stehen ALLE Lesarten da. „der“ ist wer (Mann), wem und wessen
(Frau), wessen (Frauen). Eine Gruppe aus Artikel, Eigenschaftswörtern und
Hauptwort ist die Schnittmenge der Lesarten; leer heißt falsch. Darum
braucht es keine Wahrscheinlichkeiten und keine Satzanalyse, und ein
unbekanntes Wort macht die Prüfung blind statt falsch. Diese Richtung ist
Absicht: Wer schreibt, verzeiht einen übersehenen Fehler eher als einen
falschen Alarm im Satz, an dem er feilt.

## Lage als Bitmuster

Fall mal Geschlecht/Zahl sind 16 Bit (`Lage`), Personen 6 Bit. Schneiden ist
ein `&`. Das Wörterbuch ist ein endlicher Automat (fst) mit einer Nummer je
Form in eine Tafel von rund 640 verschiedenen Lesarten: 552 000 Formen in
0,9 MB, eingebettet, ohne Ladezeit.

## Ein Fund je Teilsatz

Passt das Verb nicht, passt meist auch der Fall dahinter nicht mehr. Von
Verb und Satzbau gilt je Teilsatz nur der erste Fund. Funde, die sich
überlappen, fallen zusammen.

## Vorschläge durch Probieren

Nichts davon steht in einer Liste. `vorschlag.rs` wechselt eine Form (dann
zwei), fragt das Wörterbuch, ob es sie gibt, und dieselbe Prüfung, ob die
Gruppe jetzt stimmt. Die Reihenfolge folgt dem, was man wahrscheinlich
verwechselt hat: erst das Eigenschaftswort, dann der Artikel, zuletzt das
Hauptwort; ein Artikel, der seinen Fall allein festlegt („des“), bleibt.

## Schnittstelle

`GRAMMAR_CHECK` liefert die Zahl, die Funde fragt man einzeln ab. Ein Feld
von Maps wäre kürzer zu schreiben, aber ohne Typen und Vervollständigung.
Stellen zählen in Zeichen wie `MID$`. Regeln haben englische Namen, weil ein
Programm sie speichert; was sie prüfen, sagt `GRAMMAR_RULE_TITLE$` deutsch.
Zeichen einer Auszeichnung übergeht das Modul selbst (`GRAMMAR_SET_IGNORE`),
sonst müsste jedes Programm Stellen umrechnen.

`language` gibt es schon, obwohl nur `"de"` geht: eine zweite Sprache soll
den Aufruf nicht ändern.

## Messen

Regeln, die man an Sätzen baut, sind an diesen Sätzen immer gut. Deshalb
gab es 150 falsche Sätze und 8 800 richtige Wörter von anderer Hand, vor dem
ersten Lauf nicht angesehen: 39 von 150, LanguageTool 29. Danach wurde die
eine Hälfte angesehen, die andere nicht: nach dem Umbau 53 von 75 in der
angesehenen, 18 von 75 in der anderen -- genau so viel wie vorher. Neue
Regeln finden also, wofür sie gebaut sind, und sonst wenig; das ist bei
Regeln dieser Art zu erwarten und der Grund für die Vorsicht im Handbuch.
Als Gegenstück laufen bei jeder Änderung die Beispielsätze von LanguageTool
(11 000 Zeilen richtiger Text, nicht im Repo) und das eigene Handbuch
(370 000 Wörter) mit: dort zählt nur, was neu dazukommt.

`pruefung/falsch.txt` hält 184 falsche Sätze mit Stelle, Regel und erstem
Vorschlag fest, `pruefung/richtig.txt` die richtigen. Ein dritter Test wirft
20 000 zerschnittene Sätze hinein: es darf nie abstürzen.

## Bewusst nicht

- **Kommas.** Das Schreibprogramm hat eigene Regeln dafür, und ein
  Kommafehler ist keine Frage der Formen.
- **Rechtschreibung.** Nur Verbformen, die es nicht gibt („schreibte“),
  meldet es, weil nur es weiß, was gemeint ist.
- **brauchen ohne zu, weil mit Hauptsatz im Dialog.** Das erste bleibt
  still, das zweite meldet es: hier ist die Grenze ohnehin Geschmack.
- **Sinn.** „Sie fuhr mit dem Zug nach der Stadt“ ist grammatisch richtig.

## Später

Ein zweiter Artikel im Einschub („mit seinem Chef, ein strenger Mann“),
Einschübe zwischen Eigenschaftswörtern („in einem kleinen, aber gemütliches
Haus“), Verben mit festem „sich“, die Zahl im Nebensatz nach dem Wort davor
(„die Frau, die dort wohnten“). Andere Sprachen nur mit einem Wörterbuch der
Wortformen unter freier Lizenz.
