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

## Grundform und Beugung

Für Synonyme im Schreibprogramm: das Synonymwörterbuch kennt nur Grundformen.
`beugung.fst` hält zu jeder Grundform (76 600) die Nummer ihres Musters,
`muster.txt` die Muster (3 100): je Platz, was hinten wegfällt und
dazukommt, samt Umlaut und eingefügtem ge und zu. Die Grundform einer
Wortform wird nicht gespeichert, sondern gesucht: jede Endung, die ein
Muster kennt, wird zurückgedreht, und was dann beim Beugen wieder die Form
ergibt, ist eine. Die Bibliothek wuchs dadurch um ein Megabyte.

`GRAMMAR_INFLECT` nimmt ein Muster statt einer Angabe wie „3. Person
Präteritum“: das Programm hat ein Wort im Satz und will ein anderes an
seine Stelle, die Lesarten sind Sache des Moduls.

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

`pruefung/falsch.txt` hält 443 falsche Sätze mit Stelle, Regel und erstem
Vorschlag fest, `pruefung/richtig.txt` die richtigen. Ein dritter Test wirft
20 000 zerschnittene Sätze hinein: es darf nie abstürzen.

## Der Ausbau: Teilsätze, Verben, Wendungen

Die Frage war, wie es andere machen. Programme dieser Art arbeiten entweder
mit Tausenden Mustern (LanguageTool), mit einer Satzanalyse oder mit einem
großen gelernten Modell. Keines davon passt in ein Modul von ein paar
Megabyte, das jeden Satz erklären soll. Drei Dinge daraus gingen trotzdem:

- **Den Satz in Teilsätze zerlegen** (`teilsatz.rs`). Ein Teilsatz hat ein
  Verb und einen, der es tut; nach „weil“ steht das Verb hinten. Was ein
  Einschub ist, steht im selben Fall wie das Wort davor.
- **Zu jedem Verb, was es verlangt** (`valenz.rs`): „warten auf“ mit dem
  vierten Fall, „sich beeilen“ nie ohne „sich“. Die Tafel nennt auch die
  falschen Verhältniswörter, die üblich sind, und wann eins davon nichts
  anderes heißen kann -- „ärgerte sich auf dem Heimweg“ ist richtig.
- **Feste Wendungen** (`wendung.rs`) und **halb umgeschriebene Sätze**
  (`umbau.rs`): ein Verb zu viel, eine Wortfolge doppelt.

Gemessen wurde an drei Sammlungen von je 150 falschen Sätzen, von anderer
Hand geschrieben. Die erste war zum Bauen da: von 44 auf 144 gefundene. Die
zweite, dabei nicht angesehen, ging von 41 nur auf 60 -- hundert Sätze
Gewinn hier, neunzehn dort. Danach wurde auch an ihr gebaut. Die dritte ist
bis heute nicht angesehen und sagt, was es wert ist: 68 statt 47 von 150, in
9 300 Wörtern richtigem Text 3 statt 2 falsche Alarme. LanguageTool findet
dort 34 und meldet 2.

Ein kleines gelerntes Modell bleibt möglich, wenn die Regeln nichts mehr
bringen. Es müsste dieselbe Messung bestehen und dürfte nur dort reden, wo
die Regeln still sind.

## Bewusst nicht

- **Kommas.** Das Schreibprogramm hat eigene Regeln dafür, und ein
  Kommafehler ist keine Frage der Formen.
- **Rechtschreibung.** Nur Verbformen, die es nicht gibt („schreibte“),
  meldet es, weil nur es weiß, was gemeint ist.
- **Mündliches durchlassen.** „Du brauchst nicht kommen“ und „weil ich bin
  müde“ meldet es, auch im Dialog: wer das so will, übergeht den Fund oder
  schaltet die Regel ab.
- **Sinn.** „Sie fuhr mit dem Zug nach der Stadt“ ist grammatisch richtig.

## Später

Fehlende Wörter („bekam bis heute keine Antwort“), das/dass nach einem
Hauptwort („ein Pferd, dass sie reitet“), Verben der Bewegung mit dem Ort
(„Sie gehen gern in der Schule“). Andere Sprachen nur mit einem Wörterbuch der
Wortformen unter freier Lizenz.
