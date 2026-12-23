# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Die Abschnitte heißen
wie dort: was bestehende Programme ändert, gehört in den ersten. Die
wöchentliche Vorschau verweist auf diese Seite, darum steht alles auch
englisch da ([English below](#for-the-notes-of-the-next-version)).

Was bis 2026.62 hier stand, ist in die Notizen der jeweiligen Fassung
(`docs/releases/`) eingegangen; die volle Liste steht in der Geschichte
dieser Datei (git). Stand: `main` bis #745 (2026-12-22).

## Was sich für bestehende Programme ändert

* **Ein Feld, das zweimal in einer Klasse steht, ist ein Fehler** (#742).
  `DIM a AS INTEGER` und weiter unten `DIM a AS STRING` in derselben CLASS
  oder demselben STRUCT teilten sich still einen Platz, und der spätere Typ
  galt. Jetzt nennt die Meldung beide Zeilen. Abhilfe: eine der beiden
  streichen.
* **Eine Unterklasse darf ein geerbtes Feld nicht mit anderem Typ anlegen**
  (#742). Beide teilten sich einen Platz mit dem Typ der Unterklasse, und
  die Methoden der Elternklasse rechneten falsch oder brachen erst beim
  Laufen ab. Mit demselben Typ bleibt es erlaubt. Abhilfe: das Feld anders
  nennen oder die Zeile streichen.
* **Ein Feld heißt nicht wie eine SUB, FUNCTION oder PROPERTY derselben
  Klasse** (#744). `x.a` war das Feld und `x.a()` die Methode; als Rückruf
  ohne Klammern kam der Wert des Feldes. Neben einer PROPERTY sahen die
  Methoden der Klasse das Feld und alle anderen die PROPERTY. Abhilfe: das
  Feld umbenennen, hinter einer PROPERTY üblich mit Unterstrich (`_stand`).
  Über die Vererbung bleibt es erlaubt.
* **Windows druckt in den Schriften des PDFs** (#713). `PDF_PRINT` nahm für
  `sans`, `serif` und `mono` Arial, Times New Roman und Courier New, und
  für eine mit `PDF_FONT_LOAD` geladene Schrift Arial. Jetzt sieht das
  Papier aus wie die Datei. In einer Datei aus „Microsoft Print to PDF“
  lässt sich Text in einer Schrift, die nicht in Windows installiert ist
  (auch in den eingebauten), nicht mehr suchen; dafür ist `PDF_SAVE` da.
* **Ein Render-Ziel, das sich selbst zeichnet, ist ein Fehler** (#737).
  Bisher tat `RENDERTARGET_DRAW` dort still nichts; jetzt meldet es
  `RENDERTARGET_END`. Abhilfe: ein zweites Ziel dazwischen.
* **`URL_OPEN` meldet, wenn sich die Adresse nicht öffnen lässt** (#709).
  Das ist ein Fehler, den `TRY` fängt; bisher geschah nichts. Adressen mit
  `'` oder `"` gehen jetzt auf statt übergangen zu werden. Ist
  `DHRT_NO_INPUT` gesetzt, wird nur geprüft und nichts geöffnet, wie bei
  `DOC_OPEN`.
* **`MODULE_AVAILABLE` ist `FALSE`, wenn ein eigenes Modul zwar da ist, aber
  nicht lädt** (#739). Bisher war es `TRUE`, und das Programm startete trotz
  `OPTIONAL` nicht. Jetzt läuft es ohne das Modul weiter, und eine Warnung
  nennt den Grund.

## Neu

**Sprache** ([Handbuch](../sprache.md)), alles #741:

* `DIM x, y AS FLOAT` legt auch in CLASS und STRUCT für jeden Namen ein Feld
  an. Bis 2026.62 legte so eine Zeile still gar kein Feld an.
* Die Größe eines Feldes darf eine globale `CONST` oder eine Rechnung daraus
  sein: `DIM pegel[STIMMEN * 2] AS FLOAT`.
* `CONTINUE FOR`, `CONTINUE WHILE`, `CONTINUE DO` und `CONTINUE REPEAT`,
  solange die Art zur innersten Schleife passt.
* Kommazahlen ohne führende Null: `.5`, `-.25`.

**PDF in freien Maßen** ([Handbuch](../module-pdf.md), #705):
`PDF_NEW("125x190")` legt ein Taschenbuch an, Breite mal Höhe in
Millimetern, je Seite 1 bis 5080.

**Render-Ziel in Render-Ziel** ([Handbuch](../builtins-grafik.md), #737):
`RENDERTARGET_DRAW` zeichnet jetzt auch in ein anderes Ziel, etwa eine
Minikarte in eine Szene, die danach durch einen Shader geht. Zeichnen sich
zwei Ziele gegenseitig, entstehen Rückkopplungen.

**Bilder ohne OpenGL** ([Handbuch](../module-imgfx.md), #725): Auf einem
Rechner ohne passendes OpenGL oder ohne Bildschirm rechnet dhrt Laden,
Speichern, Skalieren, Zuschneiden und Kopieren von Bildern und die
PDF-Vorschau im Speicher. Bisher war dort jedes Bild ein Fehler.
`PDF_PREVIEW` braucht nirgends mehr ein `SCREEN` (#713).

**Rechtschreibung** ([Handbuch](../module-gui.md), #704): `SPELL_LOAD` liest
Wörterbücher in ihrem eigenen Zeichensatz, also auch das deutsche von
LibreOffice. Mit einem Hunspell-Wörterbuch meldet `SPELL_ERRORS` „bzw.“,
„Lese- und“, „geht’s“ und Adressen nicht mehr als Fehler.

**Vorschau** ([Stabilität](../stabilitaet.md), #702): Jede Woche erscheint
ein Vorab-Release aus `main`. `dhrt --version` nennt dort Datum und Commit.

**Eigene Module** erscheinen unabhängig von der Fassung. Seit 2026.62 neu:
`grammar` (deutsche Grammatik), `narrator` (Vorlesen mit Qwen3-TTS), `vault`
(Texte, Dateien und Datenbanken hinter einem Passwort) und `audioenc` (MP3
und Opus schreiben). `gtk` und `gtk4` sind von gut 60 auf gut 200 Befehle
gewachsen.

**Beispiel Tiefenlicht** (`examples/tiefenlicht/`, #740): viereinhalb Minuten
Trance mit acht Szenen. Jeder Ton und jedes Bild wird gerechnet, keine
Aufnahme, kein fertiges Bild.

## Behoben

* Kommazahlen aus JSON kommen genau zurück, auch aus Spielständen
  (`SAVE_LOAD`). Gut jede zehnte lag um eine letzte Stelle daneben (#737).
* `END` direkt vor `END SELECT` im `CASE ELSE` geht (#741).
* „Methode … ist mehrfach deklariert“ nennt die Zeile (#741).
* `PDF_PREVIEW` zeigt Ligaturen ganz: „Hoffmann“ statt „Hof mann“ (#721).
* `AUTOMATION_PLAY` meldet eine Tastennummer, die es nicht gibt, statt das
  Programm abstürzen zu lassen (#733).
* `URL_OPEN` öffnet Adressen auch in einer Laufzeit ohne Grafik (#709).
* `MIC_START` gab bei einer kaputten `DHRT_MICROPHONE`-Datei der
  Sprachausgabe die Schuld (#738).
* `dhrt test`: zwei gleichnamige Sammlungen in verschiedenen Ordnern
  überschrieben sich die Dateien (#716, #717).
* Der Befehl zum Holen eines Moduls nennt überall `--als <name>`; ohne das
  fand `IMPORT` das Modul nicht (#736).
* Verschachtelte Reiter (`GUI_TABCONTROL` in `GUI_TABCONTROL`): die Seite
  eines inneren Reiterwerks lag unsichtbar über den anderen Seiten des
  äußeren und nahm ihnen die Klicks. Dasselbe galt für die Kinder eines
  rollenden Panels auf einer hinteren Seite; `GUI_SHOWN` meldet sie dort
  jetzt als nicht zu sehen.
* Studio: ein Projekt, das `studioDbPfad$` nur mit dem Dateinamen ruft,
  startet wieder. Seit 2026.53 verlangte die Funktion einen zweiten
  Parameter.

## Unter der Haube

* Die Linux-Pakete und -Module werden auf Ubuntu 24.04 gebaut und laufen ab
  glibc 2.39 (#739).
* raylib-Anbindung 6.4.2, Cranelift 0.139, rusqlite 0.44, dazu rund 100
  aufgefrischte Crates (#743).
* Die CI fährt die Rust-Tests mit Grafik jetzt mit (#738).
* Zahlen erst zur Fassung nachmessen. Stand jetzt: 2971 Befehle
  (unverändert), 242 Beispiele, 6998 Fälle in 578 Prüfsammlungen (6846 in
  571), 1626 Rust-Testfunktionen (1556).

---

# For the notes of the next version

A collecting place until the version gets its notes. State: `main` up to
#745 (2026-12-22).

## What changes for existing programs

* **A field declared twice in one class is an error** (#742). `DIM a AS
  INTEGER` and further down `DIM a AS STRING` in the same CLASS or STRUCT
  silently shared one slot, and the later type won. The message now names
  both lines. Remedy: remove one of them.
* **A subclass may not declare an inherited field with another type**
  (#742). Both shared one slot with the type of the subclass, and the
  methods of the parent class calculated wrongly or only stopped at run
  time. With the same type it stays allowed. Remedy: rename the field or
  remove the line.
* **A field may not have the name of a SUB, FUNCTION or PROPERTY of the same
  class** (#744). `x.a` was the field and `x.a()` the method; as a callback
  without parentheses the value of the field came. Next to a PROPERTY, the
  methods of the class saw the field and everybody else the PROPERTY.
  Remedy: rename the field, behind a PROPERTY usually with an underscore
  (`_stand`). Across inheritance it stays allowed.
* **Windows prints in the fonts of the PDF** (#713). `PDF_PRINT` used Arial,
  Times New Roman and Courier New for `sans`, `serif` and `mono`, and Arial
  for a font loaded with `PDF_FONT_LOAD`. Paper now looks like the file. In
  a file from "Microsoft Print to PDF", text in a font that is not installed
  in Windows (the built-in ones included) can no longer be searched; that is
  what `PDF_SAVE` is for.
* **A render target that draws itself is an error** (#737). So far
  `RENDERTARGET_DRAW` silently did nothing there; now `RENDERTARGET_END`
  reports it. Remedy: a second target in between.
* **`URL_OPEN` reports when the address cannot be opened** (#709). `TRY`
  catches that error; so far nothing happened. Addresses with `'` or `"` now
  open instead of being skipped. With `DHRT_NO_INPUT` set, the address is
  only checked and nothing opens, as with `DOC_OPEN`.
* **`MODULE_AVAILABLE` is `FALSE` when an own module is there but does not
  load** (#739). So far it was `TRUE`, and the program did not start in
  spite of `OPTIONAL`. Now it runs on without the module, and a warning
  names the reason.

## New

**Language** ([manual](../en/sprache.md)), all #741:

* `DIM x, y AS FLOAT` creates one field per name in CLASS and STRUCT too. Up
  to 2026.62 such a line silently created no field at all.
* The size of a field may be a global `CONST` or a calculation from it:
  `DIM pegel[STIMMEN * 2] AS FLOAT`.
* `CONTINUE FOR`, `CONTINUE WHILE`, `CONTINUE DO` and `CONTINUE REPEAT`, as
  long as the kind matches the innermost loop.
* Decimals without a leading zero: `.5`, `-.25`.

**PDF in free sizes** ([manual](../en/module-pdf.md), #705):
`PDF_NEW("125x190")` creates a paperback, width by height in millimetres, 1
to 5080 per side.

**Render target into render target** ([manual](../en/builtins-grafik.md),
#737): `RENDERTARGET_DRAW` now draws into another target too, for example a
minimap into a scene that goes through a shader afterwards. Two targets that
draw each other give feedback effects.

**Images without OpenGL** ([manual](../en/module-imgfx.md), #725): on a
machine without suitable OpenGL or without a screen, dhrt loads, saves,
scales, crops and copies images and renders the PDF preview in memory. So
far every image was an error there. `PDF_PREVIEW` no longer needs a `SCREEN`
anywhere (#713).

**Spelling** ([manual](../en/module-gui.md), #704): `SPELL_LOAD` reads
dictionaries in their own character set, so the German one from LibreOffice
works too. With a Hunspell dictionary, `SPELL_ERRORS` no longer reports
"bzw.", "Lese- und", "geht’s" and addresses as errors.

**Preview** ([stability](../en/stabilitaet.md), #702): a pre-release built
from `main` comes out every week. `dhrt --version` names its date and commit.

**Own modules** come out independently of the version. New since 2026.62:
`grammar` (German grammar), `narrator` (reading aloud with Qwen3-TTS),
`vault` (texts, files and databases behind a password) and `audioenc`
(writing MP3 and Opus). `gtk` and `gtk4` have grown from a good 60 to a good
200 commands.

**Example Tiefenlicht** (`examples/tiefenlicht/`, #740): four and a half
minutes of trance with eight scenes. Every sound and every picture is
computed, no recording, no ready-made image.

## Fixed

* Decimals from JSON come back exactly, from saved games (`SAVE_LOAD`) too.
  More than one in ten was off by one last digit (#737).
* `END` right before `END SELECT` in `CASE ELSE` works (#741).
* The message about a method declared twice names the line (#741).
* `PDF_PREVIEW` shows ligatures completely: "Hoffmann" instead of "Hof mann"
  (#721).
* `AUTOMATION_PLAY` reports a key number that does not exist instead of
  crashing the program (#733).
* `URL_OPEN` opens addresses in a runtime without graphics too (#709).
* `MIC_START` blamed the speech output for a broken `DHRT_MICROPHONE` file
  (#738).
* `dhrt test`: two collections of the same name in different folders
  overwrote each other's files (#716, #717).
* The command for fetching a module names `--als <name>` everywhere; without
  it `IMPORT` did not find the module (#736).
* Nested tabs (`GUI_TABCONTROL` inside `GUI_TABCONTROL`): the page of an
  inner tab control lay invisibly over the other pages of the outer one and
  took their clicks. The same went for the children of a scrolling panel on
  a page in the back; `GUI_SHOWN` now reports them as not shown there.
* Studio: a project that calls `studioDbPfad$` with the file name only starts
  again. Since 2026.53 the function required a second parameter.

## Under the hood

* The Linux packages and modules are built on Ubuntu 24.04 and run from
  glibc 2.39 on (#739).
* raylib binding 6.4.2, Cranelift 0.139, rusqlite 0.44, and about 100
  refreshed crates (#743).
* CI now also runs the Rust tests that need graphics (#738).
* Measure the numbers again for the version. As of now: 2971 commands
  (unchanged), 242 examples, 6998 cases in 578 test collections (6846 in
  571), 1626 Rust test functions (1556).
