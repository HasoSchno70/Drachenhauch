# score -- music engraving for Drachenhauch / Notensatz für Drachenhauch

A module of its own (native library), not part of the runtime: a piece of
music as note text or MusicXML, laid out by the rules of engraving, returned as glyphs,
lines and triangles for the program to draw, and as events to play.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: ein Stück als
Notentext oder MusicXML, gesetzt nach den Regeln des Notenstichs, zurück als Zeichen,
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

An index counts notes, chords and rests voice by voice, staff by staff,
from 0 to `SCORE_COUNT - 1`. Eine Nummer zählt Stimme für Stimme, ab 0.

| Command / Befehl | What it does / Was es tut |
|---|---|
| `SCORE_NEW(text = "") AS SCORE` | a piece from note text / ein Stück aus Notentext |
| `SCORE_LOAD(path, part = 0) AS SCORE` | from a file: note text, MusicXML (`.musicxml`, `.xml`) or `.mxl`; `part` picks the part / aus einer Datei; `part` wählt den Teil |
| `SCORE_PARTS(path) AS ARRAY OF STRING` | the names of the parts of a MusicXML file / die Namen der Teile |
| `SCORE_SAVE(score, path)` | `.musicxml`/`.xml` as MusicXML, `.mxl` packed, else note text / speichern |
| `SCORE_MUSICXML$(score)` | the piece as MusicXML text / als MusicXML-Text |
| `SCORE_ADD(score, text)` | append note text / Notentext anhängen |
| `SCORE_ADD_NOTE(score, pitch, beats, tie = FALSE)` | append a MIDI pitch, spelled after the key / einen MIDI-Ton anhängen, Schreibweise nach der Tonart |
| `SCORE_ADD_CHORD(score, pitches, beats, tie = FALSE)` | append a chord, `pitches` an array of MIDI pitches / einen Akkord anhängen |
| `SCORE_SET_STAFF(score, staff)` | the staff (1 to 4) that `SCORE_ADD*` write to, its voice 1 / das System für `SCORE_ADD*` |
| `SCORE_STAFF_COUNT(score)` | number of staves / Zahl der Systeme |
| `SCORE_SET_VOICE(score, voice)` | the voice (1 to 4) in the current staff that `SCORE_ADD*` write to; also `SCORE_VOICE` / die Stimme für `SCORE_ADD*` |
| `SCORE_VOICE_COUNT(score)` | number of voices in the current staff; also `SCORE_VOICES` / Zahl der Stimmen im System |
| `SCORE_ADD_REST(score, beats)` | append a rest / eine Pause anhängen |
| `SCORE_TEXT$(score)` | the piece as note text / das Stück als Notentext |
| `SCORE_COUNT(score)` | notes, chords and rests / Noten, Akkorde und Pausen |
| `SCORE_MEASURES(score)` | measures / Takte |
| `SCORE_BEATS(score)` | length as played (repeats written out) in quarter beats / gespielte Länge in Vierteln |
| `SCORE_TEMPO(score)` | quarter beats per minute / Viertel je Minute |
| `SCORE_LAYOUT(score, width) AS FLOAT` | lay out on lines `width` staff spaces wide, returns the height / setzt auf Zeilen dieser Breite, liefert die Höhe |
| `SCORE_GLYPHS(score)` | per glyph: code, x, y, size, font (0 music, 1 text, 2 word) / je Zeichen: Code, x, y, Größe, Schrift |
| `SCORE_WORDS(score)` | the words of the layout (D.C. al Fine, To Coda …) that font 2 points to / die Wörter des Satzes, auf die Schrift 2 zeigt |
| `SCORE_LINES(score)` | per line: x1, y1, x2, y2, thickness / je Linie: x1, y1, x2, y2, Dicke |
| `SCORE_SHAPES(score)` | per triangle: x1, y1, x2, y2, x3, y3 / je Dreieck |
| `SCORE_CURSOR(score, beat)` | playhead at a played beat: x, top, bottom / Spielkopf bei einem gespielten Schlag |
| `SCORE_EVENTS(score)` | per event: beat, duration, pitch, velocity, voice (from 0; staff 2 from 4), repeats written out / je Ereignis: Schlag, Dauer, Ton, Stärke, Stimme |
| `SCORE_NOTE_AT(score, x, y) AS INTEGER` | the index of the note, chord or rest at this point of the layout, -1: none / die Nummer an diesem Punkt |
| `SCORE_NOTE_RECT(score, idx)` | x, y, width, height of it in the layout / sein Rechteck im Satz |
| `SCORE_NOTE_START(score, idx)` | where it starts (beat as written) / wo es beginnt |
| `SCORE_NOTE_BEATS(score, idx)` | its duration in quarter beats / seine Dauer |
| `SCORE_NOTE_PITCHES(score, idx)` | its MIDI pitches, empty for a rest / seine Töne |
| `SCORE_NOTE_VOICE(score, idx)`, `SCORE_NOTE_STAFF(score, idx)` | its voice and the staff it stands in (from 1; with `cross=` another than its voice's) / Stimme und System, in dem es steht |
| `SCORE_NOTE_SET_PITCHES(score, idx, pitches)` | new pitches (empty: a rest), the duration stays / neue Töne |
| `SCORE_FREE(score)` | free the handle / das Handle freigeben |

All coordinates are in staff spaces, y downwards, 0 at the top of the
highest glyph. A music glyph (font 0) goes to `TEXT(x, y)` in the built-in
music font (`LOADFONT("noten", ...)`) at size `size` × staff space -- the
module has already allowed for the font's ascent. A text glyph (font 1, the
time signature) is centred on (x, y) and `size` staff spaces high. A word
(font 2) is `SCORE_WORDS(score)[code]`, right-aligned at x with its baseline
at y, in a font of size `size` × staff space (the example takes bold italic
serif).
Alle Koordinaten in Linienabständen, y nach unten, 0 an der Oberkante des
höchsten Zeichens. Ein Musikzeichen (Schrift 0) steht mit `TEXT(x, y)` in
der eingebauten Notenschrift der Größe `Größe` × Linienabstand; ein
Textzeichen (Schrift 1, Taktart) mittig bei (x, y), `Größe` hoch; ein Wort
(Schrift 2) ist `SCORE_WORDS(score)[Code]`, rechtsbündig bis x, die
Grundlinie bei y, in einer Schrift der Größe `Größe` × Linienabstand.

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
| digit / Ziffer | octave as in MIDI, `c4` = 60; kept until changed / Oktave, gilt weiter |
| `/1 /2 /4 /8 /16 /32 /64`, then `.` or `..` | duration, dotted; kept until changed / Dauer, punktiert; gilt weiter |
| `<c4 e g>/4` | chord: pitches between `<` and `>`, the duration after it / Akkord |
| `~` | tie to the next note; in a chord after one pitch or after `>` for all / Haltebogen; im Akkord am Ton oder hinter `>` für alle |
| `-.` `--` `->` `-^` `-fermata` | staccato, tenuto, accent, marcato, fermata (a rest takes only the fermata) / Artikulation |
| `(` `)` | slur from this note to the one with `)`, may run over several `SCORE_ADD`; nested up to four deep, `((` opens two, the last opened closes first, `)(` ends one and starts the next / Legatobogen, auch ineinander |
| `{grace d5/16 e}`, `{grace/ c5/8}` | grace notes before the next note (small; `grace/` slashed and short), they take their time from it / Vorschlagsnoten vor der nächsten Note |
| `r/4`, `R`, `s/4` | rest; `R` fills the measure; `s` is invisible (fills time) / Pause; `R` füllt den Takt; `s` unsichtbar |
| `{3 c4/8 d e}`, `{5:4 ...}` | tuplet: 3 in the time of 2, 5 in the time of 4; within one measure / Triole, Quintole; in einem Takt |
| `voice=2` | the following notes go to voice 2 (1 to 4) of the current staff; each voice starts at the beginning / die folgenden Noten in Stimme 2 |
| `staff=2` | the following notes go to staff 2 (1 to 4), voice 1; `clef=` right after it sets its clef / das zweite System |
| `cross=2` | the following notes of the voice stand in staff 2 (beams between the staves; ties, slurs and tuplet brackets reach across), `cross=1` returns / die folgenden Noten der Stimme im anderen System |
| `clef=bass` | in the middle of a piece: a change of clef before the next note (small), at a bar line before the bar line / Schlüsselwechsel |
| <code>&#124;</code> | bar line check / Taktstrich-Probe |
| <code>&#124;&#124;</code> <code>&#124;:</code> <code>:&#124;</code> <code>:&#124;:</code> | double bar, start and end of a repeat (without <code>&#124;:</code> from the beginning) / Doppelstrich, Wiederholung |
| `[1` `[2` `]` | first and second ending at the start of a measure, `]` closes it (else `:|` or the next one does) / 1. und 2. Klammer |
| `segno` `coda` | at a bar line: the sign over the next measure (target of D.S., start of the coda) / Segno, Coda |
| `tocoda` `fine` `dc` `ds` | at a bar line, for the measure before: To Coda, Fine, D.C., D.S. (one jump per piece, `ds` after a `segno`); after the jump repeats are not taken and only the last ending sounds / Zur Coda, Fine, D.C., D.S. |
| `!pp !p !mp !mf !f !ff` | dynamics / Stärke |
| `time=` `key=` `clef=` `tempo=` | header, before the first note; `key=Bb`, `key=F#m`, `key=-2`; `time=` and `key=` also at any bar line (a change of time in the voice written first) / Kopf, Takt und Tonart auch an jedem Taktstrich |
| `% ...` | comment / Kommentar |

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
four staves one under the other, bar lines through all of them, a brace
before two; beams, ties, slurs and tuplet brackets across two staves
(`cross=`); changes of clef (small);
grace notes (small, slashed, with beam or flag); nested slurs (the outer
one further out). Playing writes the repeats and jumps out; staccato sounds
half as long, accent and marcato louder, grace notes before the beat of
their note. Not yet / noch nicht: lyrics, page breaks and titles.

MusicXML: reading takes one part (`part`) with up to four staves of up to
four voices, with chords, ties, slurs, articulation, rests, tuplets,
dynamics, tempo, changes of time and key, repeats and endings, clefs and
changes of clef, grace notes (`<grace/>`), notes in another staff (a voice
of the same name that continues there), nested slurs (by number), segno,
coda and jumps (from `<sound>`); a pickup measure is filled with rests, a
voice that starts later begins with invisible rests; a tuplet across a bar
line is an error naming the measure. Writing gives MusicXML 4.0
(`<staves>`, `<staff>` per note, further voices after `<backup>`).
MusicXML lesen: ein Teil mit bis zu vier Systemen zu je vier Stimmen, mit
Wechseln, Wiederholungen und Sprüngen, Schlüsselwechseln, Vorschlägen,
Noten im anderen System und Bögen ineinander; eine Triole über den
Taktstrich ist ein Fehler mit Taktnummer.
Plan: [docs/intern/entwurf-modul-notensatz.md](../../../docs/intern/entwurf-modul-notensatz.md).

Source / Quelle: `src/modell.rs` (note text, events), `src/satz.rs`
(layout), `src/musicxml.rs` (a small XML reader of its own, MusicXML in and
out), `src/glyphen.rs` (metrics of Noto Music, checked against the font by
a test). Crates: the module interface and `zip` (with miniz) for `.mxl`.
