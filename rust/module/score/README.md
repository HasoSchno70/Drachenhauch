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
DIM t AS SCORE = SCORE_LOAD("lied.mxl")         ' first staff of the first part
```

A whole program that draws and plays a piece / ein ganzes Programm, das ein
Stück zeichnet und abspielt: [`examples/notensatz/main.dh`](../../../examples/notensatz/main.dh).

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
| `SCORE_VOICE(score, voice)` | the voice (1 to 4) that `SCORE_ADD*` write to / die Stimme für `SCORE_ADD*` |
| `SCORE_VOICES(score)` | number of voices / Zahl der Stimmen |
| `SCORE_ADD_REST(score, beats)` | append a rest / eine Pause anhängen |
| `SCORE_TEXT$(score)` | the piece as note text / das Stück als Notentext |
| `SCORE_COUNT(score)` | notes, chords and rests / Noten, Akkorde und Pausen |
| `SCORE_MEASURES(score)` | measures / Takte |
| `SCORE_BEATS(score)` | length in quarter beats / Länge in Vierteln |
| `SCORE_TEMPO(score)` | quarter beats per minute / Viertel je Minute |
| `SCORE_LAYOUT(score, width) AS FLOAT` | lay out on lines `width` staff spaces wide, returns the height / setzt auf Zeilen dieser Breite, liefert die Höhe |
| `SCORE_GLYPHS(score)` | per glyph: code, x, y, size, font (0 music, 1 text) / je Zeichen: Code, x, y, Größe, Schrift |
| `SCORE_LINES(score)` | per line: x1, y1, x2, y2, thickness / je Linie: x1, y1, x2, y2, Dicke |
| `SCORE_SHAPES(score)` | per triangle: x1, y1, x2, y2, x3, y3 / je Dreieck |
| `SCORE_CURSOR(score, beat)` | playhead: x, top, bottom / Spielkopf: x, oben, unten |
| `SCORE_EVENTS(score)` | per event: beat, duration, pitch, velocity, voice / je Ereignis: Schlag, Dauer, Ton, Stärke, Stimme |
| `SCORE_FREE(score)` | free the handle / das Handle freigeben |

All coordinates are in staff spaces, y downwards, 0 at the top of the
highest glyph. A music glyph (font 0) goes to `TEXT(x, y)` in the built-in
music font (`LOADFONT("noten", ...)`) at size `size` × staff space -- the
module has already allowed for the font's ascent. A text glyph (font 1, the
time signature) is centred on (x, y) and `size` staff spaces high.
Alle Koordinaten in Linienabständen, y nach unten, 0 an der Oberkante des
höchsten Zeichens. Ein Musikzeichen (Schrift 0) steht mit `TEXT(x, y)` in
der eingebauten Notenschrift der Größe `Größe` × Linienabstand; ein
Textzeichen (Schrift 1, Taktart) mittig bei (x, y), `Größe` hoch.

## Note text / Notentext

```
time=3/4 key=G clef=treble tempo=96
!mp d5/4 g4/8 a b c5 | d5/4 g4 g | e5/4 c5/8 d e f# | g5/4 g4~ g/8 r |
```

| Form | Meaning / Bedeutung |
|---|---|
| `c d e f g a b` (also `h`) | pitch / Ton |
| `#` `##` `b` `bb` `n` | sharp, double sharp, flat, double flat, natural (forces the sign) / Kreuz … Auflösung |
| digit / Ziffer | octave as in MIDI, `c4` = 60; kept until changed / Oktave, gilt weiter |
| `/1 /2 /4 /8 /16 /32 /64`, then `.` or `..` | duration, dotted; kept until changed / Dauer, punktiert; gilt weiter |
| `<c4 e g>/4` | chord: pitches between `<` and `>`, the duration after it / Akkord |
| `~` | tie to the next note; in a chord after one pitch or after `>` for all / Haltebogen; im Akkord am Ton oder hinter `>` für alle |
| `r/4`, `R`, `s/4` | rest; `R` fills the measure; `s` is invisible (fills time) / Pause; `R` füllt den Takt; `s` unsichtbar |
| `{3 c4/8 d e}`, `{5:4 ...}` | tuplet: 3 in the time of 2, 5 in the time of 4; within one measure / Triole, Quintole; in einem Takt |
| `voice=2` | the following notes go to voice 2 (1 to 4); each voice starts at the beginning / die folgenden Noten in Stimme 2 |
| <code>&#124;</code> | bar line check / Taktstrich-Probe |
| `!pp !p !mp !mf !f !ff` | dynamics / Stärke |
| `time=` `key=` `clef=` `tempo=` | header, before the first note; `key=Bb`, `key=F#m`, `key=-2` / Kopf |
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
dynamics. Not yet / noch nicht: several staves (piano), slurs,
articulation, changes of key or time.

MusicXML: reading takes one part (`part`), its first staff with up to four
voices, with chords, ties, rests, tuplets, dynamics, tempo, time, key and
clef; a pickup measure is filled with rests, a voice that starts later
begins with invisible rests; a change of key or time in the middle or a
tuplet across a bar line is an error naming the measure. Writing gives
MusicXML 4.0 (further voices after `<backup>`). MusicXML lesen: ein Teil,
sein erstes System mit bis zu vier Stimmen, Triolen; Wechsel mitten im
Stück sind ein Fehler mit Taktnummer.
Plan: [docs/intern/entwurf-modul-notensatz.md](../../../docs/intern/entwurf-modul-notensatz.md).

Source / Quelle: `src/modell.rs` (note text, events), `src/satz.rs`
(layout), `src/musicxml.rs` (a small XML reader of its own, MusicXML in and
out), `src/glyphen.rs` (metrics of Noto Music, checked against the font by
a test). Crates: the module interface and `zip` (with miniz) for `.mxl`.
