# score -- music engraving for Drachenhauch / Notensatz für Drachenhauch

A module of its own (native library), not part of the runtime: a piece of
music as note text, ABC, MusicXML or a MIDI file, laid out by the rules of engraving, returned as glyphs,
lines and triangles for the program to draw, and as events to play.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: ein Stück als
Notentext, ABC, MusicXML oder MIDI-Datei, gesetzt nach den Regeln des Notenstichs, zurück als Zeichen,
Linien und Dreiecke zum Zeichnen und als Ereignisse zum Abspielen.

The module computes, the program draws and plays (`TEXT`, `LINEW`,
`TRIANGLE`; `AUDIO_PLAY_AT`, `MIDI_FILE_ADD_NOTE`).
Das Modul rechnet, das Programm zeichnet und spielt.

```bash
cargo build --release
```

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("time=3/4 key=G d5/4 <g4 b>/8 a b c5 | <b4 d5>/4 g4 g |")
DIM hoehe AS FLOAT = SCORE_LAYOUT(s, 60)        ' width in staff spaces
DIM g AS ARRAY OF FLOAT = SCORE_GLYPHS(s)       ' 5 numbers per glyph
DIM e AS ARRAY OF FLOAT = SCORE_EVENTS(s)       ' 5 numbers per event
SCORE_SAVE(s, "stueck.musicxml")                ' for MuseScore & Co.
DIM t AS SCORE = SCORE_LOAD("lied.mxl")         ' the first part, all its staves
```

A whole program that draws and plays a piece / ein ganzes Programm, das ein
Stück zeichnet und abspielt: [`examples/notensatz/main.dh`](../../../examples/notensatz/main.dh).
A note editor with menu and toolbars / ein Noteneditor mit Menü und
Werkzeugleisten: [`examples/notensatz/editor.dh`](../../../examples/notensatz/editor.dh).
It also takes notes from a MIDI keyboard / er nimmt auch Noten von einer MIDI-Tastatur.
It speaks the language of the runtime, English or German (`DH_NOTEN_SPRACHE=en` or `de`
picks another) / er spricht die Sprache der Laufzeit, Englisch oder Deutsch.
Every error message of the module also comes in English (`DHRT_LANG=en`, `ERROR_MESSAGE$`) /
jede Fehlermeldung des Moduls gibt es auch englisch.

An index counts notes, chords and rests voice by voice, staff by staff,
from 0 to `SCORE_COUNT - 1`. Eine Nummer zählt Stimme für Stimme, ab 0.

| Command / Befehl | What it does / Was es tut |
|---|---|
| `SCORE_NEW(text = "") AS SCORE` | a piece from note text (or ABC, MusicXML) / ein Stück aus Notentext (oder ABC, MusicXML) |
| `SCORE_LOAD(path, part = 0) AS SCORE` | from a file: note text, ABC (`part` picks the tune, from 0), MusicXML (`.musicxml`, `.xml`, `.mxl`) or a MIDI file (`.mid`, see below); `part` picks the part, -1 takes all of them, one below the other / aus einer Datei; `part` wählt den Teil, -1 nimmt alle |
| `SCORE_PART_COUNT(score)`, `SCORE_PART_NAME$(score, part)`, `SCORE_PART_STAFF(score, part)` | the instruments of a full score (from 0): how many, the name, the first staff (from 1) / die Instrumente einer Partitur: Zahl, Name, erstes System |
| `SCORE_PART_PROGRAM(score, part) AS INTEGER` | the sound of an instrument in General MIDI, 1 to 128 (`program=`; without: 1, a piano) / der Klang eines Instruments |
| `SCORE_PART_ADD(score, text, part = -1) AS INTEGER` | add an instrument from note text (`part="Bass" clef=bass program=34`), before `part` or at the bottom; without notes it rests. Returns its number / ein Instrument dazu, aus Notentext, vor `part` oder unten; ohne Noten schweigt es. Liefert seine Nummer |
| `SCORE_PART_DELETE(score, part)`, `SCORE_PART_MOVE(score, part, target)` | take an instrument away, put it in another place of the score (from 0) / ein Instrument wegnehmen, an eine andere Stelle der Partitur setzen |
| `SCORE_PART_SET_NAME(score, part, name, abbr = "")`, `SCORE_PART_ABBR$(score, part)` | its name and the abbreviation before the further lines / sein Name und die Abkürzung vor den weiteren Zeilen |
| `SCORE_PART_SET_PROGRAM(score, part, program)` | its sound in General MIDI, 1 to 128 / sein Klang nach General MIDI |
| `SCORE_PART_VOLUME(score, part) AS INTEGER`, `SCORE_PART_SET_VOLUME(score, part, volume)` | how loud it sounds, 0 to 100 percent (`volume=`; without: 100) -- the program mixes with it, the dynamics stay / wie laut es klingt, 0 bis 100 Prozent; das Programm mischt damit |
| `SCORE_PART_PAN(score, part) AS INTEGER`, `SCORE_PART_SET_PAN(score, part, pan)` | where it stands, -100 (left) to 100 (right) (`pan=`; without: 0, the centre) / wo es steht, -100 (links) bis 100 (rechts) |
| `SCORE_PART_RANGE$(score, part) AS STRING`, `SCORE_PART_SET_RANGE(score, part, range = "")` | the lowest and highest pitch it can play, like `c4-a5` (`range=`); without, the usual range of its General MIDI sound, empty for drums; setting "" takes that back / der tiefste und höchste Ton, den es spielen kann; ohne den üblichen seines Klangs |
| `SCORE_PART_EXTRACT(score, part) AS SCORE` | one instrument as a piece of its own, with the measures, tempo and title of the score; a transposing instrument as its player reads it, empty measures as multi-measure rests / ein Instrument als eigenes Stück (Stimmauszug), wie der Spieler es liest, mit Mehrtaktpausen |
| `SCORE_FROM_NOTES(notes, options = "") AS SCORE` | a piece from played notes (5 numbers per note: start, duration in quarter beats, MIDI pitch, velocity, track -- like `SCORE_EVENTS`, or from `MIDI_FILE_NOTE` with the seconds turned into beats), see below / ein Stück aus gespielten Tönen, siehe unten |
| `SCORE_PARTS(path) AS ARRAY OF STRING` | the names of the parts of a MusicXML or MIDI file, the titles of the tunes of an ABC file / die Namen der Teile, die Titel der Lieder |
| `SCORE_SAVE(score, path)` | `.musicxml`/`.xml` as MusicXML, `.mxl` packed, `.abc` as ABC, `.mid` to listen to (a track per instrument, repeats written out), `.svg` the picture of the last layout, else note text / speichern, auch als MIDI und Bild |
| `SCORE_SVG$(score, page = -1)` | the picture of the last layout as SVG text: all of it, or one page (from 0) / das Bild des letzten Satzes als SVG-Text: alles, oder eine Seite |
| `SCORE_MUSICXML$(score)`, `SCORE_ABC$(score)` | the piece as MusicXML or ABC text / als MusicXML- oder ABC-Text |
| `SCORE_ADD(score, text)` | append note text / Notentext anhängen |
| `SCORE_ADD_NOTE(score, pitch, beats, tie = FALSE)` | append a MIDI pitch, spelled after the key / einen MIDI-Ton anhängen, Schreibweise nach der Tonart |
| `SCORE_ADD_CHORD(score, pitches, beats, tie = FALSE)` | append a chord, `pitches` an array of MIDI pitches / einen Akkord anhängen |
| `SCORE_SET_STAFF(score, staff)` | the staff (1 to 16) that `SCORE_ADD*` write to, its voice 1 / das System für `SCORE_ADD*` |
| `SCORE_STAFF_COUNT(score)` | number of staves / Zahl der Systeme |
| `SCORE_STAFF_CLEF$(score, staff)` | the clef at the start of a staff; with `percussion` its events are drums (MIDI channel 10) / der Schlüssel am Anfang; bei `percussion` sind die Ereignisse Schlagzeug |
| `SCORE_SET_VOICE(score, voice)` | the voice (1 to 4) in the current staff that `SCORE_ADD*` write to; also `SCORE_VOICE` / die Stimme für `SCORE_ADD*` |
| `SCORE_VOICE_COUNT(score)` | number of voices in the current staff; also `SCORE_VOICES` / Zahl der Stimmen im System |
| `SCORE_ADD_REST(score, beats)` | append a rest / eine Pause anhängen |
| `SCORE_ADD_LYRICS(score, text, verse = 1)` | lyrics for the next notes of the current voice, as `lyrics=` in note text; verse 1 to 4 / Liedtext für die nächsten Noten der aktuellen Stimme |
| `SCORE_SET_INFO(score, field, text)`, `SCORE_GET_INFO$(score, field)` | `title`, `subtitle`, `composer` or `lyricist`, drawn above the piece, `copyright`, below it, or `text`, further verses below the notes (lines split by `CHR$(10)`, an empty one between two verses) / Titel, Untertitel, Komponist, Dichter über dem Satz, die Rechte darunter, weitere Strophen unter den Noten |
| `SCORE_TEXT$(score)` | the piece as note text / das Stück als Notentext |
| `SCORE_COUNT(score)` | notes, chords and rests / Noten, Akkorde und Pausen |
| `SCORE_NOTES(score) AS ARRAY OF FLOAT` | all of them at once, four numbers each: beat as written, duration in quarter beats, staff, voice; much faster than asking one by one / alle auf einmal, je vier Zahlen: Schlag, Dauer in Vierteln, System, Stimme |
| `SCORE_MEASURES(score)` | measures / Takte |
| `SCORE_MEASURE_AT(score, beat)`, `SCORE_MEASURE_START(score, measure)` | the measure (from 0) of a written beat, and where one starts / der Takt eines geschriebenen Schlags, und wo einer beginnt |
| `SCORE_MEASURE_INSERT(score, measure, count = 1)` | empty measures before this one (`SCORE_MEASURES`: after the last) / leere Takte vor diesem |
| `SCORE_MEASURE_DELETE(score, measure, count = 1)` | take measures out; key, time, clef and tempo from there on stay / Takte löschen; was danach gilt, bleibt |
| `SCORE_MEASURE_COPY(score, measure, target, count = 1)` | copy measures before the measure `target`: their notes and what stands at them, without repeat signs and jumps / Takte kopieren, ohne Wiederholungszeichen und Sprünge |
| `SCORE_BEATS(score)` | length as played (repeats written out) in quarter beats / gespielte Länge in Vierteln |
| `SCORE_IS_WRITTEN(score)`, `SCORE_SET_WRITTEN(score, written)` | whether the score stands as its players read it (`written=on`), and write it so: each transposing instrument in its own key, or all at sounding pitch; it sounds the same / ob die Partitur steht, wie ihre Spieler sie lesen, und sie so (oder klingend) schreiben |
| `SCORE_COPY$(score, beat, beats, staff = 1, staves = 1) AS STRING`, `SCORE_PASTE(score, beat, text, staff = 1) AS FLOAT` | what stands in a staff from a written beat on, as note text, and note text in place of what stands there (returns its length); all voices; a note that reaches in or out is cut; with `staves = 2` both hands of a piano, the second after `staff=2` in the text, and pasting puts it one staff below the first / ein Ausschnitt eines Systems als Notentext, und Notentext an die Stelle dessen, was dort steht; mit `staves = 2` beide Hände |
| `SCORE_UNDO_PUSH(score)`, `SCORE_UNDO(score) AS BOOLEAN`, `SCORE_REDO(score) AS BOOLEAN` | remember the state before a change of the user (the last 200), go back to it, and forward again; `FALSE`: nothing left / den Stand vor einer Änderung merken, zurück und wieder vor |
| `SCORE_CLICKS(score) AS ARRAY OF FLOAT` | the clicks of a metronome as played, two numbers each: beat, 1 at the start of a measure (6/8 counts two) / die Schläge des Metronoms: wann, und ob ein Takt beginnt |
| `SCORE_TRANSFORM(score, beat, beats, how, staff = 1, staves = 1, voice = 0) AS FLOAT` | reshape a passage: `"steps 2"` (shift within the key), `"mirror"` (around the first note), `"backwards"`, `"double"`, `"halve"` (note values); `voice` 0: all. Returns its new length / eine Stelle umformen: in der Tonart verschieben, spiegeln, rückwärts, doppelte oder halbe Notenwerte; liefert ihre neue Länge |
| `SCORE_EXPLODE(score, beat, beats, staff = 1, staves = 2)` | spread the chords of the staff's first voice over `staves` staves: the top note to the first, the next to the second, what is left to the last; see [arranging](#arranging--arrangieren) / die Akkorde eines Systems auf mehrere verteilen, der oberste Ton ins erste |
| `SCORE_REDUCE(score, beat, beats, staff = 1, staves = 2, target = 0)` | what sounds in `staves` staves, as chords in the first voice of `target` (0: the first of them); if `target` is one of them, the others rest afterwards, otherwise they stay / was in mehreren Systemen klingt, als Akkorde in eines; die anderen schweigen danach, wenn das Ziel eines von ihnen ist |
| `SCORE_PIANO_REDUCTION(score, split = 60) AS SCORE` | the whole score as a new piece on two staves for piano: notes from `split` (MIDI, 60 = middle C) up in the right hand, below in the left; without drums / die Partitur als Klavierauszug, ein neues Stück |
| `SCORE_CHECK(score, rules = "range fifths octaves") AS ARRAY OF FLOAT` | what a teacher would mark: notes outside the range of their instrument and consecutive fifths and octaves, 6 numbers per finding, see [checking](#checking--satz-prüfen) / Töne außerhalb des Umfangs, Quint- und Oktavparallelen |
| `SCORE_MATCH(score, notes, tolerance = 0.25, staff = 0, staves = 1) AS ARRAY OF INTEGER` | for each played note (5 numbers, see below) the index of the note of the piece it hits, -1: none, see [practising](#practising--üben) / welche Note jeder gespielte Ton trifft |
| `SCORE_MATCH_OFFSETS(score, notes, tolerance = 0.25, staff = 0, staves = 1) AS ARRAY OF FLOAT` | for each played note two numbers in quarter beats: how much later it began and how much longer it sounded than the note it hits (negative: earlier, shorter) / um wie viele Viertel jeder gespielte Ton zu spät begann und zu lang klang |
| `SCORE_CHORD_PITCHES(chord) AS ARRAY OF INTEGER` | the MIDI pitches of a chord symbol like `Am7` or `G/B`, the bass first (empty: `N.C.`) / die Töne eines Akkordsymbols |
| `SCORE_CHORD_NAME$(score, pitches)` | the name of the chord of these MIDI pitches, spelled after the key, empty: none it knows / wie der Akkord aus diesen Tönen heißt |
| `SCORE_FIND_CHORDS(score, staff = 1) AS INTEGER` | finds chord symbols for the notes of all instruments but the drums and puts them above a staff, in place of the old ones; returns how many. A suggestion: a melody can often be harmonized in several ways / sucht Akkordsymbole zu den Noten und setzt sie über ein System, an die Stelle der alten: ein Vorschlag |
| `SCORE_ACCOMPANY(score, beat, beats, staff = 1, style = "hold")` | writes the chord symbols as notes into the first voice of a staff, from a written beat on so many quarter beats: `hold`, `beat`, `strum`, `arpeggio`, `alberti` or `walking`, see [accompaniment](#accompaniment--begleitung) / die Akkordsymbole als Noten in ein System, in sechs Arten |
| `SCORE_HARMONIZE(score, beat, beats, staff = 1, how = "thirds")` | writes a second voice to the first voice of a staff, from a written beat on for so many quarter beats, into voice 2: `thirds` or `sixths` in the key, `chords` a note of the chord symbol, each below the melody or with `above` above it, see [second voice](#second-voice--zweite-stimme) / eine zweite Stimme zur Melodie, in Terzen, Sexten oder nach den Akkordsymbolen |
| `SCORE_CHORD_EVENTS(score, style = "hold") AS ARRAY OF FLOAT` | how the chord symbols sound, 5 numbers per note as in `SCORE_EVENTS`: `hold` sustained, `beat` the bass and the chord in turn, `strum` on every beat / wie die Akkordsymbole klingen: gehalten, Bass und Akkord im Wechsel, auf jedem Schlag |
| `SCORE_FIND(score, notes, mode = "pitches") AS ARRAY OF FLOAT` | finds a motif given as note text (`c5/4 d e`), 5 numbers per match: beat, beats, staff, voice, semitones; `mode` is `pitches`, `intervals` (in any position) and/or `rhythm`, see [finding](#finding--suchen) / sucht ein Motiv, genau, versetzt oder im Rhythmus |
| `SCORE_TRANSPOSE(score, semitones)` | everything up (or down) by semitones: pitches, keys and chord symbols, intervals keep their spelling / alles um Halbtöne versetzen: Töne, Tonarten, Akkordsymbole |
| `SCORE_TEMPO(score)` | quarter beats per minute at the start / Viertel je Minute am Anfang |
| `SCORE_TEMPOS(score) AS ARRAY OF FLOAT` | the tempos as played, two numbers each: beat, quarter beats per minute; under a fermata slower (`fermata=`), in the silent half of a note with a caesura half as fast / die Tempi über die gespielte Zeit, unter einer Fermate langsamer |
| `SCORE_SECONDS(score, beat)`, `SCORE_BEAT_AT(score, seconds)` | a played beat in seconds and back, with all changes of tempo, fermatas and caesuras / gespielter Schlag in Sekunden und zurück, samt Fermaten |
| `SCORE_LAYOUT(score, width, page_height = 0) AS FLOAT` | lay out on lines `width` staff spaces wide, returns the height; with `page_height` (10 to 100000) on pages: page p lies at y from p × page_height, no line crosses a page border, full pages are filled to the bottom / setzt auf Zeilen dieser Breite, liefert die Höhe; mit `page_height` auf Seiten |
| `SCORE_SET_OPTION(score, name, value)`, `SCORE_GET_OPTION$(score, name) AS STRING` | an option of the header as in note text: `numbers`, `pages`, `written`, `multirest`, `hide`, `swing`, `frames` (on or off), `bars`, `names`, `paper`, `margin`, `space`, `fermata` / eine Angabe im Kopf, wie im Notentext |
| `SCORE_PAPER(score) AS ARRAY OF FLOAT` | the paper in mm: width, height, margin, distance of two staff lines. A page is then `(width - 2 * margin) / space` wide in the layout / das Papier in mm: Breite, Höhe, Rand, Abstand zweier Notenlinien |
| `SCORE_PAGE_COUNT(score) AS INTEGER` | pages of the last layout (1 without `page_height`) / Seiten des letzten Satzes |
| `SCORE_GLYPHS(score)` | per glyph: code, x, y, size, font (0 music, 1 text, 2 to 4 a word right-aligned, centred, left-aligned, 5 a syllable of the lyrics, centred, 6 a line of a verse, left-aligned) / je Zeichen: Code, x, y, Größe, Schrift |
| `SCORE_WORDS(score)` | the words of the layout (title, lyrics, D.C. al Fine …) that fonts 2 to 6 point to / die Wörter des Satzes, auf die Schrift 2 bis 6 zeigt |
| `SCORE_LINES(score)` | per line: x1, y1, x2, y2, thickness / je Linie: x1, y1, x2, y2, Dicke |
| `SCORE_SHAPES(score)` | per triangle: x1, y1, x2, y2, x3, y3 / je Dreieck |
| `SCORE_GLYPH_NOTES(score)`, `SCORE_LINE_NOTES(score)`, `SCORE_SHAPE_NOTES(score)` | for each glyph, line and triangle the index of the note it belongs to, -1: none -- to colour notes / zu jedem Zeichen, jeder Linie, jedem Dreieck die Nummer der Note, -1: keine |
| `SCORE_NOTES_PLAYING(score, beat) AS ARRAY OF INTEGER` | the indices of the notes that sound at a played beat / die Nummern der Noten, die bei einem gespielten Schlag klingen |
| `SCORE_GLYPH_OUTLINE(code) AS ARRAY OF FLOAT` | the outline of a music glyph as one filled polygon (x, y, x, y …) at size 1: times the size from `SCORE_GLYPHS`, from its point -- for `PDF_POLYGON_FILL`, no font needed / der Umriss eines Musikzeichens als ein Vieleck bei Größe 1, für ein PDF ohne Notenschrift |
| `SCORE_CURSOR(score, beat)` | playhead at a played beat: x, top, bottom / Spielkopf bei einem gespielten Schlag |
| `SCORE_EVENTS(score)` | per event: beat, duration, pitch as it sounds (60.5: a quarter tone above c4), velocity, voice (from 0; staff 2 from 4), repeats written out / je Ereignis: Schlag, Dauer, Ton, Stärke, Stimme |
| `SCORE_NOTE_AT(score, x, y) AS INTEGER` | the index of the note, chord or rest at this point of the layout, -1: none / die Nummer an diesem Punkt |
| `SCORE_MARKS(score) AS ARRAY OF FLOAT` | everything in the layout that is no note (dynamics, hairpins, chord symbols, texts, tempo, repeats, titles ...), seven numbers each: beat as written (-1: title or name), how far it reaches, staff, x, y, width, height / alles im Satz, was keine Note ist, je sieben Zahlen: Schlag, Ende, System, x, y, Breite, Höhe |
| `SCORE_MARK_AT(score, x, y) AS INTEGER`, `SCORE_MARK_GET_TEXT$(score, idx) AS STRING` | the index of the sign at this point, -1: none; a sign as note text (`!f`, `above="rit."`) / die Nummer des Zeichens an diesem Punkt; ein Zeichen als Notentext |
| `SCORE_MARK_SET_TEXT(score, idx, text) AS INTEGER` | replace a sign; empty takes it away, with its end. Returns its new index, -1: gone / ein Zeichen ersetzen, leer nimmt es weg; liefert seine neue Nummer |
| `SCORE_MARK_MOVE(score, idx, beat, staff = 0, end = -1) AS INTEGER` | move a sign to another beat and staff (0: its own), with `end` also how far it reaches. Returns its new index / ein Zeichen verschieben, mit `end` auch sein Ende |
| `SCORE_POINT(score, x, y, grid = 1) AS ARRAY OF FLOAT` | what lies at a point of the layout, to write there: written beat, staff, MIDI pitch, and x and y for a notehead; empty beside the staves; `grid`: precise to so many quarter beats / was an einem Punkt liegt, um dort zu schreiben: Schlag, System, Ton, Lage des Kopfs |
| `SCORE_PITCH_NAME$(score, pitch, beat = 0, staff = 1)` | a MIDI pitch as note text (`f#4`), spelled after the key there / ein MIDI-Ton als Notentext, geschrieben nach der Tonart dort |
| `SCORE_BEAT_RECT(score, beat, staff = 1) AS ARRAY OF FLOAT` | where a written beat lies in the layout: x, top line of the staff, width up to the next note of any staff, height -- for the mark where the next note goes / wo ein geschriebener Schlag im Satz liegt: x, oberste Linie, Breite bis zur nächsten Note, Höhe |
| `SCORE_BEAT_KEY(score, beat, staff = 1) AS INTEGER` | the key there: 2 = two sharps, -3 = three flats / die Tonart dort: 2 = zwei Kreuze, -3 = drei b |
| `SCORE_BEAT_PLAYED(score, beat) AS FLOAT` | the played beat at which a written one sounds first (repeats written out), -1: never / der gespielte Schlag, an dem ein geschriebener zuerst klingt, -1: nie |
| `SCORE_NOTE_RECT(score, idx)` | x, y, width, height of it in the layout / sein Rechteck im Satz |
| `SCORE_NOTE_START(score, idx)` | where it starts (beat as written) / wo es beginnt |
| `SCORE_NOTE_BEATS(score, idx)` | its duration in quarter beats / seine Dauer |
| `SCORE_NOTE_PITCHES(score, idx)` | its MIDI pitches (without quarter tones), empty for a rest / seine Töne, ohne Vierteltöne |
| `SCORE_NOTE_VOICE(score, idx)`, `SCORE_NOTE_STAFF(score, idx)` | its voice and the staff it stands in (from 1; with `cross=` another than its voice's) / Stimme und System, in dem es steht |
| `SCORE_NOTE_SET_PITCHES(score, idx, pitches)` | new pitches (empty: a rest), the duration stays / neue Töne |
| `SCORE_NOTE_SET_NAME(score, idx, name)`, `SCORE_NOTE_GET_NAME$(score, idx)` | its pitches spelled as in note text (`"db5 f5"`, empty: a rest) / seine Töne, geschrieben wie im Notentext, leer: eine Pause |
| `SCORE_NOTE_RESPELL(score, idx)` | the same pitches spelled the other way (f sharp, g flat) / dieselben Töne anders geschrieben (fis, ges) |
| `SCORE_NOTE_SET_TIE(score, idx, tie)`, `SCORE_NOTE_GET_TIE(score, idx) AS BOOLEAN` | a tie to the next note of the voice, which must have a pitch in common / ein Haltebogen zur nächsten Note der Stimme |
| `SCORE_NOTE_SET_LYRIC(score, idx, text, verse = 1)`, `SCORE_NOTE_GET_LYRIC$(score, idx, verse = 1)` | the syllable below it (`"Al-"`: the word goes on, `"_"`: the syllable before is held), `""` takes it away / die Silbe darunter, `""` nimmt sie weg |
| `SCORE_NOTE_SET_BEATS(score, idx, beats)` | a new duration: what follows in the voice gives way or is filled with a rest, the measures after it stay / neue Dauer; was danach kommt, weicht oder wird mit Pause gefüllt |
| `SCORE_NOTE_INSERT(score, idx, pitches, beats)`, `SCORE_NOTE_DELETE(score, idx)` | put a note, chord or rest before it, or take it out / davor einfügen oder löschen |
| `SCORE_NOTE_SET_MARKS(score, idx, marks)`, `SCORE_NOTE_GET_MARKS$(score, idx)` | articulation, trill, arpeggio and fingering of it as in note text (`"-.-1"`, empty: none) / Artikulation, Triller, Arpeggio und Fingersatz wie im Notentext |
| `SCORE_NOTE_SET_GRACE(score, idx, text)`, `SCORE_NOTE_GET_GRACE$(score, idx) AS STRING` | the grace notes before and after it as in note text: `"{grace/ d5/8}"`, `"{after f5/16 g5/16}"`, `""` takes them away / Vorschläge und Nachschläge wie im Notentext |
| `SCORE_BEAT_SET_MARKS(score, beat, marks, staff = 1)`, `SCORE_BEAT_GET_MARKS$(score, beat, staff = 1)` | what stands at a written beat, as in note text (`"key=G !f"`): key, time, clef, tempo, repeats, jumps, dynamics, chord symbol, text, pedal, line break. Setting replaces all of it, `""` takes it away; notes and lyrics are no marks / was an einem geschriebenen Schlag steht; Setzen ersetzt alles, `""` nimmt es weg |
| `SCORE_ADD_SLUR(score, from_idx, to_idx)` | a slur between two notes of one voice / ein Legatobogen in einer Stimme |
| `SCORE_REMOVE_SLUR(score, idx) AS BOOLEAN` | take away the slurs that begin or end at a note, FALSE: there was none / die Bögen wegnehmen, die an einer Note beginnen oder enden |
| `SCORE_FREE(score)` | free the handle / das Handle freigeben |

All coordinates are in staff spaces, y downwards, 0 at the top of the
highest glyph. A music glyph (font 0) goes to `TEXT(x, y)` in the built-in
music font (`LOADFONT("noten", ...)`) at size `size` × staff space -- the
module has already allowed for the font's ascent. A text glyph (font 1, the
time signature) is centred on (x, y) and `size` staff spaces high. A word
(fonts 2 to 6) is `SCORE_WORDS(score)[code]` with its baseline at y, in a
font of size `size` × staff space: font 2 ends at x, 3 is centred on x, 4
starts at x (title, subtitle, composer, D.C. al Fine, chord symbols; the
example takes bold italic serif), 5 is a syllable of the lyrics centred on x (the example takes
upright serif), 6 a line of a verse below the piece in the same font, from x on; hyphens and melisma lines come as lines.
Alle Koordinaten in Linienabständen, y nach unten, 0 an der Oberkante des
höchsten Zeichens. Ein Musikzeichen (Schrift 0) steht mit `TEXT(x, y)` in
der eingebauten Notenschrift der Größe `Größe` × Linienabstand; ein
Textzeichen (Schrift 1, Taktart) mittig bei (x, y), `Größe` hoch; ein Wort
(Schrift 2 bis 6) ist `SCORE_WORDS(score)[Code]`, die Grundlinie bei y, in
einer Schrift der Größe `Größe` × Linienabstand: 2 endet bei x, 3 mittig, 4
beginnt bei x, 5 eine Silbe des Liedtexts mittig, 6 eine Zeile einer Strophe ab x.

## Note text / Notentext

```
time=3/4 key=G clef=treble tempo=96
|: !mp d5/4 g4/8( a b c5) | d5/4-> g4-. g-. | [1 e5/4 c5/8 d e f# :| [2 g5/2.-fermata ] |
staff=2 clef=bass g2/2. | b2/2. | c3/2. | g2/2. |
```

| Form | Meaning / Bedeutung |
|---|---|
| `c d e f g a b` (also `h`) | pitch / Ton |
| `#` `##` `b` `bb` `n` | sharp, double sharp, flat, double flat, natural (forces the sign) / Kreuz … Auflösung |
| `c+4` `cb+4` `c#+4` | a quarter tone higher than written without the `+` (so `cb+` is a quarter tone below c); drawn with an arrow / einen Viertelton höher als ohne das `+`, gezeichnet mit einem Pfeil |
| digit / Ziffer | octave as in MIDI, `c4` = 60; kept until changed / Oktave, gilt weiter |
| `/1 /2 /4 /8 /16 /32 /64`, then `.` or `..` | duration, dotted; the duration is kept until changed, a dot is not / Dauer, punktiert; die Dauer gilt weiter, der Punkt nicht |
| `<c4 e g>/4` | chord: pitches between `<` and `>`, the duration after it / Akkord |
| `~` | tie to the next note; in a chord after one pitch or after `>` for all / Haltebogen; im Akkord am Ton oder hinter `>` für alle |
| `-.` `--` `->` `-^` `-fermata` | staccato, tenuto, accent, marcato, fermata (a rest takes only the fermata) / Artikulation |
| `-tr` `-arp` | trill (with the next step of the scale) and arpeggio (from the bottom) / Triller, Arpeggio |
| `-mordent` `-prall` `-turn` `-iturn` | mordent (lower), upper mordent, turn, inverted turn / Mordent, Pralltriller, Doppelschlag |
| `-trline` | trill with a wavy line as long as the note, also over its ties / Triller mit Schlangenlinie, so lang wie die Note |
| `-trem1` `-trem2` `-trem3` | tremolo with one to three strokes / Tremolo |
| `{trem3 c4/2 e}` | tremolo between two notes or chords: `trem1` to `trem3`, both written with the length of the whole: here they last one half note together / Tremolo zwischen zwei Noten, beide mit dem Wert, den sie zusammen dauern |
| `-harm` `-x` `-slash` | another notehead: harmonic (a diamond; in a chord of two the upper note, touched a third, fourth, fifth or octave above the stopped one, sounds as the harmonic it gives), cross, rhythm slash (silent) / anderer Kopf: Flageolett (im Zweiklang der obere Ton, es klingt das künstliche Flageolett), Kreuz, Schrägstrich (stumm) |
| `f#!` `f#?` | an accidental that is shown in any case, or in parentheses / ein Vorzeichen, das in jedem Fall dasteht, oder in Klammern |
| `-small` | a cue note: small and silent / Stichnote: klein und stumm |
| `-stemup` `-stemdown` `-beam` `-nobeam` | stem up or down; a beam from the note before to this one, or none / Hals nach oben oder unten; ein Balken von der Note davor zu dieser oder keiner |
| `-wedge` `-down` `-up` | staccatissimo, down-bow, up-bow / Keil, Abstrich, Aufstrich |
| `-breath` `-caesura` `-gliss` | after the note: breath mark, caesura, glissando to the next one / Atemzeichen, Zäsur, Glissando zur nächsten Note |
| `-ho` `-po` `-bend1` … `-bend4` `-vib` | guitar: hammer-on and pull-off to the next note (a slur with H or P), the string bent by so many semitones, vibrato; in a tablature what `-ho`, `-po` and `-gliss` join lies on one string, `-x` is a muted string, `-harm` stands as `<12>` / Gitarre: die nächste Note durch Aufschlagen oder Abziehen, die Saite um so viele Halbtöne ziehen, Vibrato; in einer Tabulatur liegt, was `-ho`, `-po` und `-gliss` verbinden, auf einer Saite |
| `-1` … `-5` (`-0`) | fingering, in a chord one per pitch from the lowest / Fingersatz, im Akkord je Ton von unten |
| `(` `)` | slur from this note to the one with `)`, may run over several `SCORE_ADD`; nested up to four deep, `((` opens two, the last opened closes first, `)(` ends one and starts the next / Legatobogen, auch ineinander |
| `{grace d5/16 e}`, `{grace/ c5/8}` | grace notes before the next note (small; `grace/` slashed and short), they take their time from it / Vorschlagsnoten vor der nächsten Note |
| `{after f/16 g}` | after a note: small notes at its end, they take at most a quarter of it / Nachschläge, hinter der Note: sie nehmen ihr höchstens ein Viertel |
| `r/4`, `R`, `s/4` | rest; `R` fills the measure; `s` is invisible (fills time) / Pause; `R` füllt den Takt; `s` unsichtbar |
| `{3 c4/8 d e}`, `{5:4 ...}` | tuplet: 3 in the time of 2, 5 in the time of 4; also across a bar line, and one inside another (`{3 c4/4 {3 d/8 e f } g/4 }`) / Triole, Quintole; auch über den Taktstrich und eine in der anderen |
| `voice=2` | the following notes go to voice 2 (1 to 4) of the current staff; each voice starts at the beginning / die folgenden Noten in Stimme 2 |
| `staff=2` | the following notes go to staff 2 (1 to 16), voice 1; `clef=` right after it sets its clef / das zweite System |
| `cross=2` | the following notes of the voice stand in staff 2 (beams between the staves; ties, slurs and tuplet brackets reach across), `cross=1` returns / die folgenden Noten der Stimme im anderen System |
| `clef=` | `treble` `bass` `alto` `tenor`, an octave lower or higher `treble8vb` `treble8va` `bass8vb` `bass8va`, two octaves `treble15ma` `treble15mb`, the old ones `soprano` `mezzosoprano` `baritone` `baritonef` `subbass` `french`, drums `percussion` / Schlüssel |
| `clef=tab` | before the first note: a tablature. Without notes of its own it shows the frets of the staff above (of the same instrument), else of the notes in it / Tabulatur; ohne eigene Noten zeigt sie die Griffe des Systems darüber |
| `tuning=guitar` `-s2` | for a tablature: the strings, `guitar` `dropd` `bass` `ukulele` or a list from the lowest (`tuning="d2 a2 d3 g3 a3 d4"`); `-s2` after a note puts it on the second string (from the highest), in a chord one per pitch from the lowest / Stimmung; `-s2` legt eine Note auf die zweite Saite |
| `bd sn ss hh hho hhp cr rd rdb th tm tl fh fl` … `x75` | after `clef=percussion` instead of pitches: bass drum, snare, side stick, hi-hat closed, open, by foot, crash, ride, its bell, toms from high to low, floor toms; also `bda sne cl crb cow tamb`, or `x` and a number of General MIDI; no octave (`<bd hh>/8 hh`) / Schlagzeug: Name statt Ton |
| `lines=1` | after `clef=percussion`: a staff of 1 to 4 lines, the instruments spread over them (two on one line: above and below it) / ein Schlagzeugsystem mit 1 bis 4 Linien, auf die sich die Instrumente verteilen |
| `clef=bass` | in the middle of a piece: a change of clef before the next note (small), at a bar line before the bar line / Schlüsselwechsel |
| <code>&#124;</code> | bar line check / Taktstrich-Probe |
| <code>&#124;&#124;</code> <code>&#124;:</code> <code>:&#124;</code> <code>:&#124;:</code> | double bar, start and end of a repeat (without <code>&#124;:</code> from the beginning) / Doppelstrich, Wiederholung |
| <code>&#124;dashed</code> <code>&#124;dotted</code> <code>&#124;hidden</code> <code>&#124;final</code> | another bar line: dashed, dotted, invisible, or the final one in the middle of a piece / ein anderer Taktstrich: gestrichelt, gepunktet, unsichtbar, oder der Schlussstrich mitten im Stück |
| `[1` `[2` `]` | first and second ending at the start of a measure, `]` closes it (else `:|` or the next one does) / 1. und 2. Klammer |
| `[1,2` `[1-3` | an ending for several passes / eine Klammer für mehrere Durchgänge |
| `x3` | right after <code>:&#124;</code>: played so many times in all (2 to 9) / gleich hinter <code>:&#124;</code>: erklingt im Ganzen so oft |
| `sim` | instead of notes: a measure like the one before (the sign with two dots) / statt der Noten: ein Takt wie der davor |
| `segno` `coda` | at a bar line: the sign over the next measure (target of D.S., start of the coda) / Segno, Coda |
| `tocoda` `fine` `dc` `ds` | at a bar line, for the measure before: To Coda, Fine, D.C., D.S. (one jump per piece, `ds` after a `segno`); after the jump repeats are not taken and only the last ending sounds / Zur Coda, Fine, D.C., D.S. |
| `!ppp !pp !p !mp !mf !f !ff !fff` | dynamics / Stärke |
| `!sf !sfz !fp !sfp` | for one note: sforzando, forte then piano (`!fp` and `!sfp` go on piano) / für eine Note: Sforzato, Fortepiano |
| `!cresc` `!dim` `!end` | hairpin from here, to `!end`, the next dynamic or the next hairpin / Crescendo- und Diminuendo-Gabel bis `!end`, zur nächsten Stärke oder Gabel |
| `!cresc.` `!dim.` | the same as a word with a dashed line / dasselbe als Wort mit gestrichelter Linie |
| `"Am7"c4` | chord symbol above the staff / Akkordsymbol über dem System |
| `8va` `8vb` `15ma` `15mb` `loco` | the following notes of the staff are drawn one or two octaves lower or higher, to `loco`; note text keeps the pitch that sounds / Oktavierung bis `loco`; der Notentext nennt den klingenden Ton |
| `ped` `pedoff` | pedal down and up; `ped` again changes it / Pedal treten und loslassen, ein weiteres `ped` wechselt |
| `"G7"@2`, `!end@1.5`, `ped@1` | any of these four rows so many quarter beats later, in the middle of a note / jedes dieser Zeichen so viele Viertel später, mitten in einer Note |
| `time=` `key=` `clef=` `tempo=` | header, before the first note; `key=Bb`, `key=F#m`, `key=-2`; `time=` and `key=` also at any bar line (a change of time in the voice written first), `tempo=` anywhere (`tempo=60@2`) / Kopf, Takt und Tonart auch an jedem Taktstrich, das Tempo überall |
| `tempo=4.=60` | a tempo with its own note value: dotted quarters; `1 2 4 8 16`, also dotted. At the start of a piece a tempo is drawn only if it has one or changes later / ein Tempo mit eigenem Notenwert: punktierte Viertel |
| `time=common` `time=cut` `time=3+2/8` | drawn as C or alla breve; a sum, which also groups the beams (5/8 and 7/8 have a grouping of their own) / als C oder Alla breve; eine Summe, nach der auch die Balken gehen |
| `partial=1/4` | at the start of a measure: it only lasts so long (pickup; the last measure is then shorter by it), or longer than the time says (`partial=5/4`) / Auftakt, der letzte Takt wird um ihn kürzer; auch länger als die Taktart |
| `time=free` | a cadenza: every measure lasts to its bar line, no time signature is drawn / eine Kadenz: jeder Takt reicht bis zu seinem Taktstrich, ohne Taktart im Satz |
| `above="rit."` `below="dolce"` | text above or below the staff, also `above="rit."@2` / Text über und unter dem System |
| `above="rit. ---"` `above=end` | with a dashed line to the next text there, a `tempo=` or `above=end` (also `below=`); rit., rall., allarg. and accel., string. above the top staff really change the tempo, towards the one at the end / mit gestrichelter Linie; rit. und accel. über dem obersten System ändern das Tempo wirklich |
| `fig="6 4"` | figured bass below the staff, from top to bottom: a number with `#` `b` `n` before it (also alone), `6/` struck through, `5+`, `_` continues the figure before with a line; `fig="6"@1` a quarter later / Generalbass, von oben nach unten |
| `mark="A"` `numbers=on` | at a bar line: a rehearsal mark; in the header: measure numbers at the start of each line / Übungszeichen, Taktzahlen |
| `paper=a4` `margin=15` `space=1.75` | in the header: the paper (`a3`, `a4`, `a5`, `letter`, `legal`, with an `l` at the end landscape, or `170x240`), its margin and the distance of two staff lines in mm; the module only keeps them, the program lays out and prints by `SCORE_PAPER` / Papier, Rand und Abstand zweier Notenlinien in mm; das Programm richtet sich danach |
| `multirest=on` | in the header: several empty measures in a row as one rest with their number / mehrere leere Takte als eine Mehrtaktpause |
| `part="Violine"` `abbr="Vl."` | the current staff is the first of an instrument (the next ones without `part=` belong to it): the name before the first line, the abbreviation before the others / mit diesem System beginnt ein Instrument |
| `group=3` | a bracket around three instruments, from the one of this staff on; the bar lines run through them, except where lyrics are in the way / eine eckige Klammer um drei Instrumente ab diesem; die Taktstriche gehen durch, außer durch Liedtext |
| `names=on` | in the header: the name of each note below its staff, for beginners; `names=german` with H and Fis, `names=solfege` Do Re Mi / die Notennamen unter den Noten |
| `text="2. Es war"` | further verses below the notes, a `text=` per line, `text=""` between two verses; two side by side where they fit / weitere Strophen unter den Noten, je Zeile ein `text=`, `text=""` zwischen zweien |
| `bars=4` | in the header: so many measures per line (fewer if they do not fit; a pickup does not count; `break` still works), `bars=auto`: as many as fit / so viele Takte je Zeile |
| `hide=on` | in the header: an instrument that rests for a whole line is left out of it (the first line shows all) / wer eine Zeile lang schweigt, fehlt in ihr; die erste zeigt alle |
| `frames=on` `frame="Am7 x02010"` | in the header: chord diagrams under the chord symbols, for the strings of the staff (`tuning=`); `frame=` sets one by hand, from the lowest string, `x` is muted, from fret 10 on with `-` (`x-12-14-14-13-12`) / Griffbilder unter den Akkordsymbolen; `frame=` gibt einen Griff vor |
| `program=41` | the sound of the instrument of this staff in General MIDI (1 to 128), for the program that plays it / der Klang des Instruments nach General MIDI |
| `swing=on` | in the header: pairs of eighths sound long and short / Achtelpaare klingen lang und kurz |
| `fermata=1.5` | in the header: a note or rest under a fermata sounds so many times as long, 1 to 4 (default 2, 1: not longer); a caesura doubles the silent half of its note / so viel länger klingt, was unter einer Fermate steht (Vorgabe doppelt) |
| `volume=80` `pan=-30` | the instrument of this staff sounds at 80 percent (default 100) and stands a little to the left (-100 left to 100 right, default 0), for the program that plays it / Lautstärke und Platz des Instruments |
| `range=c4-a5` | the lowest and highest pitch the instrument of this staff can play, at sounding pitch (default: the usual range of its sound); `SCORE_CHECK` marks what lies outside / Umfang des Instruments, klingend |
| `transpose=-2` | the instrument of this staff sounds so many semitones higher than its player reads (clarinet in B flat -2, guitar -12). The piece stands at sounding pitch -- only whole octaves are always written as read -- until `written=on` in the header says it is written as read: then `key=` is the key of the first staff and each other instrument gets its own / transponierendes Instrument: so viele Halbtöne klingt es höher, als der Spieler liest; das Stück steht klingend, mit `written=on` im Kopf wie gelesen, jedes Instrument in seiner Tonart (`key=` ist die des ersten) |
| `title="..."` `subtitle=` `composer=` `lyricist=` | in the header: the words above the piece, in quotes (`\"` and `\\` inside) / Titel, Untertitel, Komponist, Dichter |
| `copyright="..."` `pages=on` | in the header: a line at the foot of the first page; page numbers from the second page on / eine Zeile am Fuß der ersten Seite; Seitenzahlen ab der zweiten |
| `lyrics="Al-le mei-ne _ Ent-chen"` | lyrics for the next notes of the voice: words split by spaces, syllables joined by `-`, `_` holds the syllable before over another note (melisma line), `--` a hyphen in a word; a tie's second note takes no syllable; `lyrics2=` to `lyrics4=` further verses / Liedtext, Silben mit `-`, `_` für einen weiteren Ton der Silbe |
| `break` `pagebreak` | at a bar line: a new line or a new page there / Zeilen- oder Seitenumbruch an diesem Taktstrich |
| `% ...` | comment (not inside quotes) / Kommentar |

What the layout does / was der Satz kann: up to four voices on one staff,
with chords and tuplets; clefs, key and time signatures; notes split at bar
lines and into writable values (tied); accidentals by key and measure, in
columns in a chord; seconds on both sides of the stem; stems, ledger lines,
beams per beat with secondary beams and hooks, flags; spacing by duration
over all voices, line breaks, justified lines; where several voices sound
in a measure, voice 1 has its stems up, voice 2 down, rests move apart and
out of the other voice's way, voices a second apart shift; tuplet number at
the beam or bracket with number; ties per note, across line breaks; dots;
dynamics; articulation opposite the stem (in several voices away from the
other voice), the fermata on top; slurs over the notes in between, across
line breaks; changes of time and key in the middle of a line (with
naturals) and in the line's header, announced behind the last bar line of
the line before; repeat signs, first and second
endings; segno, coda, To Coda, Fine, D.C./D.S. (the text as words); up to
16 staves one under the other, bar lines through those of an instrument, its name
in front, a brace before two; beams, ties, slurs and tuplet brackets across two staves
(`cross=`); changes of clef (small);
grace notes (small, slashed, with beam or flag); nested slurs (the outer
one further out); title, subtitle, composer and lyricist above the first
line, copyright and page numbers at the foot; lyrics in up to four verses centred under the noteheads, with hyphens
and melisma lines, the columns widened for long syllables; line and page
breaks by hand, pages of a given height; hairpins, chord symbols, octave
lines, pedal, fingering, trills and other ornaments, tremolo, glissando and
arpeggios, each clear of the notes and of one another; drums with their own
noteheads; multi-measure rests; tablature, figured bass; brackets around
groups of instruments, empty staves left out; chord diagrams (the usual
shapes on a guitar, otherwise the easiest one found); cue notes and other
noteheads; dashed lines behind rit. and cresc., wavy lines behind a trill. Playing writes the repeats and
jumps out; staccato sounds half as long, accent and marcato louder, grace
notes before the beat of their note; a hairpin changes the velocity from note
to note, a trill alternates, the other ornaments and a tremolo are
written out, a glissando runs through the semitones, an arpeggio starts pitch after pitch, the pedal
holds what sounds.

MusicXML: reading takes one part (`part`) or all of them (-1; transposing
instruments at sounding pitch; read alone, a part stays as written) with up to 16 staves in all of up to
four voices, with chords, ties, slurs, articulation, rests, tuplets,
dynamics, tempo, changes of time and key, repeats and endings, clefs and
changes of clef, grace notes (`<grace/>`), notes in another staff (a voice
of the same name that continues there), nested slurs (by number), segno,
coda and jumps (from `<sound>`), title, subtitle, composer, lyricist and
copyright (`<work>`, `<creator>`, `<rights>`, `<credit>`), paper and size (`<defaults>`), lyrics (`<lyric>` with `<syllabic>`
and `<extend>`), line and page breaks (`<print>`), hairpins (`<wedge>`),
chord symbols (`<harmony>`), octave lines, pedal, fingering, trills and
arpeggios, texts, rehearsal marks, changes of tempo, pickup measures, drums
(`<unpitched>`), `<transpose>`, multi-measure rests, tablature (`<string>`, `<fret>`),
figured bass, cue notes (`<cue/>`), noteheads, stems and beams where they differ from
the rules, brackets (`<part-group>`) and chord diagrams (`<frame>`); `hide=on`,
`pages=on` and `names=` are not written, further verses go into `<miscellaneous-field name="text">`, `fermata=`
into `<miscellaneous-field name="fermata">`, `volume=` and `pan=` into `<midi-instrument>` (`<pan>` in degrees, -90 left); a
voice that starts later begins with invisible rests. A measure that is longer
or shorter than the time says stays so, `<senza-misura/>` is `time=free`, and files
ordered by measure (`<score-timewise>`) are read too. A MIDI file plays the note
below a quarter tone. Writing gives MusicXML 4.0
(a `<part>` per instrument, written as its player reads it, `<staves>`, `<staff>` per note, further voices after `<backup>`).
MusicXML lesen: ein Teil oder alle (-1) mit zusammen bis zu 16 Systemen zu je vier Stimmen, mit
Wechseln, Wiederholungen und Sprüngen, Schlüsselwechseln, Vorschlägen,
Noten im anderen System und Bögen ineinander; auch nach Takten geordnete
Dateien (`<score-timewise>`) und Takte, die länger sind als die Taktart.

## ABC

A text with a line `X:` and a later `K:` is ABC, the notation of most folk tune
collections: `SCORE_NEW`, `SCORE_LOAD` and `SCORE_PARTS` take it as it is.
Read are title, composer, time, default length, tempo, key (with modes and
signs of its own) and voices with clef and name (`V:`, `%%score`, several in
one staff with `( )`); notes, chords, rests, ties, slurs, tuplets, grace notes, broken rhythm
(`>`), chord symbols and texts (`"^..."`), decorations (`.`, `~`, `!trill!`,
`!p!` …), repeats and endings, parts (`P:`), changes in the middle (`[K:D]`),
lyrics (`w:`) and further verses below the tune (`W:`), voices within one measure (`&`), free time (`M:none`) and quarter
tones (`^/c`), General MIDI sounds and drums (`%%MIDI program`, `%%MIDI drummap`), macros (`m:`, also
for any note), signs of its own (`U:`) and the header of a file for all its tunes. An error names the line of the
file or the measure. `SCORE_SAVE(s, "x.abc")` and `SCORE_ABC$` write ABC; what it has no
sign for is left out: chord diagrams, figured bass, other noteheads, glissando and guitar
signs, octave lines, notes in another staff, `volume=`, `pan=` and `fermata=`.
Ein Text mit `X:` und danach `K:` ist ABC, die Schrift der meisten
Volkslied-Sammlungen; `SCORE_NEW`, `SCORE_LOAD` und `SCORE_PARTS` nehmen ihn,
wie er ist, samt Makros (`m:`), eigenen Zeichen (`U:`) und dem Kopf der Datei. Geschrieben
wird ABC mit `SCORE_SAVE(s, "x.abc")` und `SCORE_ABC$`; was ABC nicht kennt, fehlt.

```
X:1
T:Reel
M:4/4
L:1/8
K:D
|:de|"D"f2fe fagf|"G"~e3d B2AB|1 d2 (3cBA d2:|2 d6||
```

## From played notes / Aus gespielten Tönen

`SCORE_LOAD("x.mid")` writes a MIDI file as notation: time, key and tempo are
those of the file, each channel of a track is an instrument (`part`; -1 takes
all), two tracks in a row on one channel are the two hands of a piano, channel
10 is drums. Controllers 7 and 10 give `volume=` and `pan=`; as only the
balance counts, the loudest instrument becomes 100. Writing a MIDI file sets
them, controller 7 for every instrument as soon as one is not at 100.
`SCORE_LOAD("x.mid")` schreibt eine MIDI-Datei als Noten: Takt, Tonart und Tempo
aus der Datei, je Kanal einer Spur ein Instrument, Kanal 10 ist Schlagzeug;
die Regler 7 und 10 geben Lautstärke und Platz (das lauteste Instrument wird 100).

`SCORE_FROM_NOTES(notes, options)` writes notation for notes as they were
played, from a keyboard or a program: it quantizes each quarter beat
either straight (to the grid) or as a triplet, whichever fits clearly
better; chords from notes that start together and end nearly together;
notes held into the next one are cut there, small gaps of legato playing
closed; voices assigned per staff (the highest first), the key found by
Krumhansl-Kessler (a tie goes to fewer accidentals), every pitch spelled by
the key, the leading tone in minor raised, otherwise by the melody's
direction (up sharp, down flat); dynamics per measure from the mean
velocity.
Ein Stück aus gespielten Tönen: je Viertel gerade oder als Triole
quantisiert, Akkorde, Stimmen, Systeme, Tonart, Schreibweise nach Tonart
und Melodie, Dynamik je Takt.

| Option | Meaning / Bedeutung |
|---|---|
| `time=3/4` | time signature (default 4/4) / Taktart |
| `key=auto`, `key=Eb`, `key=-3` | key: found or given (default auto) / Tonart |
| `tempo=96` | quarter beats per minute (default 120) / Tempo |
| `grid=4`, `8`, `16`, `32` | the finest straight value (default 16) / feinster gerader Wert |
| `triplets=on`, `off` | allow triplet beats (default on) / Triolen erlauben |
| `staves=auto`, `1`, `2`, `tracks` | one staff, two split at `split`, one per track (at most 16); auto: two if the notes reach more than a fifth both above and below `split` / Systeme |
| `split=60` | lowest pitch of the upper staff with two staves / tiefster Ton des oberen Systems |
| `voices=2` | at most this many voices per staff (1 to 4) / höchstens so viele Stimmen je System |
| `clefs=treble,bass` | the clefs of the staves from the top (`treble`, `bass`, `percussion` …), the missing ones by range / Schlüssel je System |
| `dynamics=on`, `off` | dynamics from the velocity (default on) / Dynamik aus der Stärke |

```basic
IMPORT "score"
IMPORT "midi"
DIM m AS MIDI_FILE = MIDI_FILE_LOAD("gespielt.mid")
DIM bpm AS FLOAT = MIDI_FILE_TEMPO(m)
DIM noten AS ARRAY OF FLOAT = []
DIM t, d AS FLOAT
DIM kanal, ton, staerke, spur, k AS INTEGER
FOR k = 0 TO MIDI_FILE_NOTES(m) - 1
    (t, d, kanal, ton, staerke, spur) = MIDI_FILE_NOTE(m, k)
    ' seconds -> quarter beats / Sekunden -> Viertel
    ARRAY_PUSH(noten, t * bpm / 60.0) : ARRAY_PUSH(noten, d * bpm / 60.0)
    ARRAY_PUSH(noten, ton) : ARRAY_PUSH(noten, staerke) : ARRAY_PUSH(noten, spur)
NEXT
DIM s AS SCORE = SCORE_FROM_NOTES(noten, "time=3/4 tempo=" + STR$(bpm))
```

## Writing with the mouse, chords / Mit der Maus schreiben, Akkorde

`SCORE_POINT` tells what lies under the mouse; with `SCORE_PASTE` a click writes
a note there. `SCORE_FIND_CHORDS` suggests chord symbols, and
`SCORE_CHORD_EVENTS` plays them along with the piece.
`SCORE_POINT` sagt, was unter der Maus liegt, und mit `SCORE_PASTE` schreibt ein
Klick eine Note dorthin. `SCORE_FIND_CHORDS` schlägt Akkordsymbole vor, und
`SCORE_CHORD_EVENTS` lässt sie mitklingen.

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("time=3/4 key=G d4/4 g b | d5/2. | R |")
SCORE_LAYOUT(s, 60)
DIM o AS ARRAY OF FLOAT = SCORE_POINT(s, 30, 4)
IF LEN(o) > 0 THEN
    DIM ton AS STRING = SCORE_PITCH_NAME$(s, INT(o[2]), o[0], INT(o[1]))
    SCORE_PASTE(s, o[0], ton + "/4", INT(o[1]))
END IF
PRINT SCORE_FIND_CHORDS(s); " "; SCORE_CHORD_NAME$(s, [66, 69, 72, 74])   ' ... D7/F#
```

Signs that are no notes can be taken hold of as well. The index of a sign counts
for the layout as it is now; a command that changes one returns the new index.
Auch was keine Note ist, lässt sich anfassen. Die Nummer gilt für den Satz, wie er
gerade ist; ein Befehl, der ein Zeichen ändert, liefert die neue.

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("!p c5/4 d e f | g/1 |")
SCORE_LAYOUT(s, 60)
DIM m AS ARRAY OF FLOAT = SCORE_MARKS(s)
DIM i AS INTEGER = SCORE_MARK_AT(s, m[3] + 0.5, m[4] + 0.5)
IF i >= 0 THEN i = SCORE_MARK_MOVE(s, SCORE_MARK_SET_TEXT(s, i, "!f"), 2)
PRINT SCORE_BEAT_GET_MARKS$(s, 2)                 ' !f
PRINT SCORE_TRANSFORM(s, 0, 4, "mirror")          ' 4.0: so many quarter beats
PRINT SCORE_COPY$(s, 0, 4)                        ' c5/4 b4/4 !f a4/4 g4/4
```

A change of time (`SCORE_BEAT_SET_MARKS` with `time=`) moves the bar lines of what
follows. Empty measures stay whole rests, and the last one is filled up.
Eine andere Taktart (`SCORE_BEAT_SET_MARKS` mit `time=`) verschiebt die Taktstriche
danach. Leere Takte bleiben ganze Pausen, und der letzte wird aufgefüllt.

## Arranging / Arrangieren

`SCORE_EXPLODE` spreads chords over several staves, for a string section from
a piano part: the top note goes to the first staff, the next to the second,
and the last staff takes what is left. A chord with fewer notes than staves
gives some of them the same note. A tie only stays where the same note goes
on. `SCORE_REDUCE` goes the other way: a new chord wherever any note begins
or ends, tied where one sounds on. `SCORE_PIANO_REDUCTION` does this for the
whole score and splits it into two hands; title, time, key, tempo and repeats
stay. A score with `written=on` is worked on at sounding pitch and written
back afterwards.
`SCORE_EXPLODE` verteilt Akkorde auf mehrere Systeme, etwa vom Klavier auf
Streicher: der oberste Ton ins erste System, der nächste ins zweite, das
letzte nimmt den Rest. Hat ein Akkord weniger Töne als Systeme, spielen
manche denselben. Ein Haltebogen bleibt nur, wo derselbe Ton weiterklingt.
`SCORE_REDUCE` geht den Weg zurück: ein neuer Akkord, wo irgendein Ton
beginnt oder endet, gebunden, wo einer weiterklingt. `SCORE_PIANO_REDUCTION`
macht das mit der ganzen Partitur und teilt sie auf zwei Hände; Titel,
Takt, Tonart, Tempo und Wiederholungen bleiben. Eine Partitur mit
`written=on` wird dafür klingend bearbeitet und danach zurückgeschrieben.

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("<c4 e g c5>/2 <d4 f a>/2 | staff=2 r/1 | staff=3 clef=bass r/1 |")
SCORE_EXPLODE(s, 0, 4, 1, 3)       ' c5/2 a4/2, g4/2 f4/2, <c4 e4>/2 d4/2
SCORE_REDUCE(s, 0, 4, 1, 3)        ' all back in the first staff, the others rest
DIM klavier AS SCORE = SCORE_PIANO_REDUCTION(s, 60)
PRINT SCORE_STAFF_COUNT(klavier)   ' 2
```

Limits: triplets are not reduced (an error says where); a note that goes on
past the end of the passage is struck again there.
Grenzen: Triolen werden nicht zusammengezogen (ein Fehler sagt, wo); ein
Ton, der über das Ende der Stelle hinausklingt, wird dort neu angeschlagen.

## Accompaniment / Begleitung

`SCORE_ACCOMPANY` turns the chord symbols into notes. The first voice of the
staff gets them from a written beat on, the other voices of the staff rest
there; the symbols are those of the first staff that has any.

| style | what is written |
|---|---|
| `hold` | the chord with its bass, held until the next symbol, tied over the bar line |
| `beat` | the bass on the first beat of each measure and of each new chord, the chord on the others |
| `strum` | the chord with its bass on every beat |
| `arpeggio` | broken in eighths: the bass, then the chord up and down |
| `alberti` | eighths low, high, middle, high |
| `walking` | a bass line in quarters through the notes of the chord, before a new chord a semitone beside its bass |

From one chord to the next the notes move as little as they can (voice
leading). In a bass clef the chord lies around g3 and the bass below it, in a
treble clef an octave higher. Notes are spelled after the chord (`E` has a
g#, `Ab` a c), the bass of `C/A#` as written. A walking bass begins on the bass
note nearest to the last one and goes down where it lies high. A score with
`written=on` gets its accompaniment as its player reads it.

`SCORE_ACCOMPANY` schreibt die Akkordsymbole als Noten. Die erste Stimme des
Systems bekommt sie ab einem geschriebenen Schlag, die anderen Stimmen des
Systems schweigen dort; die Symbole sind die des ersten Systems, das welche hat.

| Art | was geschrieben wird |
|---|---|
| `hold` | der Akkord mit seinem Bass, gehalten bis zum nächsten Symbol, über den Taktstrich gebunden |
| `beat` | der Bass auf der Eins jedes Takts und jedes neuen Akkords, sonst der Akkord |
| `strum` | der Akkord mit Bass auf jedem Schlag |
| `arpeggio` | gebrochen in Achteln: der Bass, dann der Akkord hinauf und hinab |
| `alberti` | Achtel unten, oben, Mitte, oben |
| `walking` | eine Basslinie in Vierteln durch die Töne des Akkords, vor einem neuen Akkord ein Halbton neben dessen Bass |

Von Akkord zu Akkord bewegen sich die Töne so wenig wie möglich
(Stimmführung). Im Bassschlüssel liegt der Akkord um g3 und der Bass darunter,
im Violinschlüssel eine Oktave höher. Geschrieben wird nach dem Akkord (`E`
hat ein gis, `Ab` ein c), der Bass von `C/A#` wie im Symbol. Ein laufender
Bass beginnt mit dem Basston, der dem letzten am nächsten liegt, und läuft
hinab, wo er hoch liegt. Eine Partitur mit `written=on` bekommt die
Begleitung, wie ihr Spieler sie liest.

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("""C""c5/2 e5 | ""Am""a4/2 ""G7/B""b4 | staff=2 clef=bass r/1 | r/1 |")
SCORE_ACCOMPANY(s, 0, 8, 2)              ' <c3 g3 c4 e4>/1 | <a2 a3 c4 e4>/2 <b2 g3 d4 f4>/2 |
SCORE_ACCOMPANY(s, 4, 4, 2, "alberti")   ' measure 2: a3/8 e4/8 c4/8 e4/8 g3/8 f4/8 d4/8 f4/8
```

Limits: one voice, no rhythm of its own beyond the six styles (a program
writes its own pattern with `SCORE_PASTE`); chords that change within an
eighth are not broken.
Grenzen: eine Stimme, kein eigener Rhythmus über die sechs Arten hinaus (ein
Programm schreibt sein Muster selbst mit `SCORE_PASTE`); Akkorde, die
innerhalb eines Achtels wechseln, werden nicht gebrochen.

## Second voice / Zweite Stimme

`SCORE_HARMONIZE` writes a second voice to the melody in the first voice of a
staff, into voice 2 of the same staff; what stood there in the passage goes,
the melody stays. `how` holds one word, if you like with `above`:

| how | the second voice |
|---|---|
| `thirds` | a third below in the key (the default) |
| `sixths` | a sixth below in the key |
| `chords` | the note of the chord symbol that fits best: a third, else a sixth, else a fourth or fifth; a note that fits no chord tone gets a third |
| `thirds above`, `sixths above`, `chords above` | the same above the melody |

```
IMPORT "score"
DIM a AS SCORE = SCORE_NEW("key=G g4/4 a b c5 | d5/2 r/2 |")
SCORE_HARMONIZE(a, 0, 8)
PRINT SCORE_TEXT$(a)
' voice=2: e4/4 f#4/4 g4/4 a4/4 | b4/2 s/2 |
```

In a chord the melody is its top note. A note with an accidental outside the
key keeps it below (`c#5` gets `a#4`), a tied note keeps its partner, where
the melody rests the second voice is silent (`s`). Articulation goes along,
lyrics, dynamics and fingering stay above. With `chords` it needs chord
symbols (`SCORE_FIND_CHORDS`); a score with `written=on` gets its second voice
as its player reads it. In the note editor "Edit → Second voice" writes it
for each selected staff and looks for missing chord symbols first.

`SCORE_HARMONIZE` schreibt zur Melodie in der ersten Stimme eines Systems eine
zweite, in Stimme 2 desselben Systems; was dort in der Stelle stand, geht, die
Melodie bleibt. `how` nennt ein Wort, auf Wunsch mit `above`:

| how | die zweite Stimme |
|---|---|
| `thirds` | eine Terz darunter in der Tonart (die Vorgabe) |
| `sixths` | eine Sexte darunter in der Tonart |
| `chords` | der Ton des Akkordsymbols, der am besten passt: eine Terz, sonst eine Sexte, sonst Quarte oder Quinte; ein Ton, zu dem keiner passt, bekommt eine Terz |
| `thirds above`, `sixths above`, `chords above` | dasselbe über der Melodie |

Im Akkord ist die Melodie sein oberster Ton. Ein Vorzeichen außerhalb der
Tonart bleibt unten erhalten (`c#5` bekommt `a#4`), ein gebundener Ton behält
seinen Partner, wo die Melodie schweigt, schweigt auch die zweite Stimme
(`s`). Artikulation geht mit, Liedtext, Stärken und Fingersatz bleiben oben.
`chords` braucht Akkordsymbole (`SCORE_FIND_CHORDS`); eine Partitur mit
`written=on` bekommt die zweite Stimme, wie ihr Spieler liest. Im Noteneditor
schreibt „Bearbeiten → Zweite Stimme“ sie für jedes gewählte System und sucht
fehlende Akkordsymbole vorher.

## Finding / Suchen

`SCORE_FIND` looks for a motif in the whole score, given as note text like
`c5/4 d e`. Each match gives five numbers: the written beat where it begins,
how many quarter beats it lasts, the staff and the voice (both from 1) and by
how many semitones it lies higher (negative: lower). `mode` holds one or more
words:

| word | a match has |
|---|---|
| `pitches` | the same pitches (the default) |
| `intervals` | the same steps from note to note, in any position |
| `rhythm` | the same note values; with neither of the others only the rhythm counts |

```
IMPORT "score"
DIM a AS SCORE = SCORE_NEW("c4/4 d e c | c d e c | e f g/2 | staff=2 clef=bass r/1 | g3/4 a b g | r/1 |")
PRINT JOIN$(SCORE_FIND(a, "c4 d e", "intervals"), " ")
' 0.0 3.0 1.0 1.0 0.0 4.0 3.0 1.0 1.0 0.0 4.0 3.0 2.0 1.0 -5.0
PRINT JOIN$(SCORE_FIND(a, "e4/4 f g/2", "pitches rhythm"), " ")
' 8.0 4.0 1.0 1.0 0.0
```

A voice is searched as a line: in a chord its top note, tied notes count once,
a rest breaks the line. The pitches are the written ones; drum staves are
left out. Matches may overlap, each is listed. In the note editor
"Edit → Find ..." (Ctrl+F) and "Find transposed ..." (Ctrl+Shift+F) take the
selected notes as a suggestion, F3 goes to the next match after the
selection; with note values in the text the rhythm counts too.

`SCORE_FIND` sucht ein Motiv im ganzen Stück, als Notentext wie `c5/4 d e`.
Jeder Fund gibt fünf Zahlen: den geschriebenen Schlag, an dem er beginnt, wie
viele Viertel er dauert, System und Stimme (beide ab 1) und um wie viele
Halbtöne er höher liegt (negativ: tiefer). `mode` nennt ein Wort oder mehrere:

| Wort | ein Fund hat |
|---|---|
| `pitches` | dieselben Töne (die Vorgabe) |
| `intervals` | dieselben Schritte von Note zu Note, in jeder Lage |
| `rhythm` | dieselben Notenwerte; ohne die anderen zählt nur der Rhythmus |

Eine Stimme wird als Linie durchsucht: im Akkord der oberste Ton, gebundene
Noten zählen einmal, eine Pause unterbricht. Gesucht wird nach den
geschriebenen Tönen; Schlagzeugsysteme bleiben aus. Funde dürfen sich
überlappen, jeder steht da. Im Noteneditor schlagen „Bearbeiten → Suchen …“
(Strg+F) und „Versetzt suchen …“ (Strg+Umschalt+F) die gewählten Noten vor,
F3 geht zum nächsten Fund nach der Auswahl; stehen Notenwerte im Text, zählt
auch der Rhythmus.

## Checking / Satz prüfen

`SCORE_CHECK` gives six numbers per finding: the beat where it begins, how
many beats it covers, the staff (from 1), the rule (1 outside the range,
2 consecutive fifths, 3 consecutive octaves), the other staff of a pair of
parallels (0 for a range; the same staff for two voices of one staff) and
the pitch outside the range (-1 for parallels). The findings come in the
order of the piece. `rules` names what to look for: `range`, `fifths`,
`octaves`.

The range of an instrument is `range=` in the note text or
`SCORE_PART_SET_RANGE`; without it, the usual range of its General MIDI
sound (flute c4-c7, bassoon bb1-eb5, a piano its 88 keys); drums have none.
Pitches count as they sound, also with `written=on`. Parallels are looked
for between every two voices that move from one note to the next at the
same moment, both of them, to the same fifth or octave (or unison) again.
A voice that only doubles another (the same line an octave higher) is no
finding; it would be one in every step.

`SCORE_CHECK` gibt je Befund sechs Zahlen: den Schlag, an dem er beginnt,
wie viele Schläge er umfasst, das System (ab 1), die Regel (1 außerhalb
des Umfangs, 2 Quintparallelen, 3 Oktavparallelen), das andere System bei
Parallelen (0 beim Umfang; dasselbe für zwei Stimmen eines Systems) und
den Ton außerhalb des Umfangs (-1 bei Parallelen), in der Reihenfolge des
Stücks. `rules` sagt, was gesucht wird: `range`, `fifths`, `octaves`.

Der Umfang eines Instruments ist `range=` im Notentext oder
`SCORE_PART_SET_RANGE`; ohne ihn der übliche seines Klangs nach General
MIDI (Flöte c4-c7, Fagott bb1-eb5, ein Klavier seine 88 Tasten);
Schlagzeug hat keinen. Gezählt wird, wie es klingt, auch mit
`written=on`. Parallelen sucht es zwischen je zwei Stimmen, die beide im
selben Augenblick zur nächsten Note gehen und wieder in einer Quinte oder
Oktave (oder im Einklang) landen. Eine Stimme, die eine andere nur
verdoppelt (dieselbe Linie eine Oktave höher), ist kein Befund; sie wäre
es bei jedem Schritt.

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("part=""Flute"" program=74 c5/4 d e f | d7/1 | staff=2 part=""Bassoon"" clef=bass program=71 f3/4 g3 c4 d4 | c3/1 |")
PRINT SCORE_PART_RANGE$(s, 0)          ' c4-c7, a flute
PRINT JOIN$(SCORE_CHECK(s), " ")
' 0.0 2.0 1.0 2.0 2.0 -1.0    fifths between staff 1 and 2 on beats 0 to 2
' 4.0 4.0 1.0 1.0 0.0 98.0    d7 is too high for a flute
SCORE_PART_SET_RANGE(s, 0, "c4-e7")
PRINT LEN(SCORE_CHECK(s, "range"))     ' 0
```

Limits: only single notes count for parallels -- a chord or a rest
interrupts the line; hidden fifths and octaves (both voices moving in the
same direction into one) are not looked for. The ranges by sound are
approximate. MusicXML and ABC do not keep `range=`.
Grenzen: für Parallelen zählen nur einzelne Noten -- ein Akkord oder eine
Pause unterbricht die Linie; verdeckte Quinten und Oktaven (beide Stimmen
gleichläufig in eine hinein) werden nicht gesucht. Die Umfänge nach Klang
sind ungefähr. MusicXML und ABC behalten `range=` nicht.

## Practising / Üben

`SCORE_CLICKS` gives the metronome, `SCORE_MATCH` tells which note of the piece
each played one hits: same pitch, at most `tolerance` quarter beats early or
late, each note hit once (the nearest one counts). What `SCORE_MATCH` does not
name was left out, and -1 is a wrong note. With `staff` (and `staves`) only the notes
of these staves count: a singer does not take away the pianist's note. `SCORE_MATCH_OFFSETS` tells how early or
late and how long each one was. Times are played beats;
`SCORE_BEAT_AT` turns the seconds of a keyboard into them.
`SCORE_CLICKS` liefert das Metronom, `SCORE_MATCH` sagt, welche Note des Stücks
jeder gespielte Ton trifft: gleiche Höhe, höchstens `tolerance` Viertel zu früh
oder zu spät. -1 ist ein falscher Ton, und eine Note, die nicht vorkommt, fehlte. Mit `staff`
(und `staves`) zählen nur die Noten dieser Systeme.
`SCORE_MATCH_OFFSETS` sagt, wie viel zu früh oder zu spät und wie lang jeder war.

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("c4/4 d e f |")
' played / gespielt: start, duration, pitch, velocity, track
DIM gespielt AS ARRAY OF FLOAT = [0.1, 1, 60, 80, 0,  1.0, 1, 63, 80, 0,  2.05, 1, 64, 80, 0]
PRINT JOIN$(SCORE_MATCH(s, gespielt), " ")      ' 0 -1 2
' the first began a tenth late / der erste begann ein Zehntel zu spaet
PRINT FORMAT$(SCORE_MATCH_OFFSETS(s, gespielt)[0], "%.1f")
```

The sheet tool shows its piece typeset this way / so zeigt das Notenblatt
sein Stück gesetzt: [`examples/notensatz/gesetzt.dh`](../../../examples/notensatz/gesetzt.dh).

Plan: [docs/intern/entwurf-modul-notensatz.md](../../../docs/intern/entwurf-modul-notensatz.md).

Source / Quelle: `src/modell.rs` (note text, events), `src/satz.rs`
(layout), `src/musicxml.rs` (a small XML reader of its own, MusicXML in and
out), `src/abc.rs` and `src/abc_schreiben.rs` (ABC in and out), `src/midi_lesen.rs` (MIDI files as notation), `src/linien.rs` (staves with fewer lines), `src/takte.rs` (whole measures), `src/stelle.rs` (what stands at a beat), `src/anbau.rs` (ties, slurs, syllables and names of a note), `src/besetzung.rs` (the instruments of a score), `src/blatt.rs` (paper and the options of the header), `src/ausschnitt.rs` (copy and paste), `src/ueben.rs` (metronome, matching played notes), `src/ort.rs` (what lies at a point), `src/harmonie.rs` (chords: names, finding, playing), `src/ausgabe.rs` (MIDI and SVG), `src/partitur.rs` (instruments), `src/trommel.rs` (drums), `src/taktart.rs` (time signatures), `src/griffbild.rs` (chord diagrams), `src/aus_midi.rs` (notation from played notes), `src/glyphen.rs` (metrics of Noto Music, checked against the font by
a test), `src/umriss.rs` (their outlines). Noto Music is part of the module under the SIL Open Font License ([LICENSE](LICENSE)). Crates: `ttf-parser` for the outlines, the module interface and `zip` (with miniz) for `.mxl`.
