//! Notensatz fuer Drachenhauch -- ein eigenes Modul (docs/eigene-module.md),
//! gebaut gegen die Schnittstelle `drachenhauch_modul`, nicht in die Laufzeit.
//!
//! Das Modul rechnet, das Programm zeichnet und spielt: ein Stueck (Notentext,
//! MusicXML oder Ton fuer Ton), daraus der Satz als Felder von Zeichen,
//! Linien und Dreiecken in Linienabstaenden, und die Ereignisse zum Abspielen.
//!
//! ```basic
//! IMPORT "score"
//! DIM s AS SCORE = SCORE_NEW("time=3/4 key=G d5/4 <g4 b>/8 a b c5 | d5/2.")
//! PRINT SCORE_LAYOUT(s, 60)          ' Hoehe in Linienabstaenden
//! DIM g AS ARRAY OF FLOAT = SCORE_GLYPHS(s)
//! SCORE_SAVE(s, "stueck.musicxml")
//! ```
//!
//! Der Entwurf: docs/intern/entwurf-modul-notensatz.md.

mod glyphen;
mod modell;
mod musicxml;
mod satz;

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};
use modell::{Kopf, Stueck};

/// Was hinter einem SCORE-Handle steht: das Stueck und sein letzter Satz.
struct Partitur {
    stueck: Stueck,
    breite: Option<f64>,
    satz: Option<satz::Satz>,
}

impl Partitur {
    fn neu(stueck: Stueck) -> Partitur { Partitur { stueck, breite: None, satz: None } }
    /// Etwas hat sich geaendert: der Satz wird beim naechsten Fragen neu gerechnet.
    fn geaendert(&mut self) { self.satz = None; }
}

const SCORE: u32 = 0;

/// Notentext oder MusicXML (am Anfang erkannt), bei MusicXML der Teil `teil`.
fn stueck_aus(r: &Ruf, text: &str, teil: usize) -> Result<Stueck, Fehler> {
    if musicxml::ist_musicxml(text) {
        return musicxml::lesen(text, teil).map_err(|e| r.fehler(&e));
    }
    let mut s = Stueck::neu();
    s.lesen(text).map_err(|e| r.fehler(&e))?;
    Ok(s)
}

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let text = if r.anzahl() > 0 { r.text(0)? } else { "" };
    let s = stueck_aus(r, text, 0)?;
    r.gib_handle(SCORE, Box::new(Partitur::neu(s)));
    Ok(())
}

/// Der Text einer Datei: `.mxl` ausgepackt, sonst wie sie ist.
fn datei_text(r: &Ruf, pfad: &str) -> Result<String, Fehler> {
    let bytes = std::fs::read(pfad).map_err(|e| r.fehler(&format!("'{}' laesst sich nicht lesen ({})", pfad, e)))?;
    if pfad.to_ascii_lowercase().ends_with(".mxl") || bytes.starts_with(b"PK\x03\x04") {
        return musicxml::mxl_lesen(&bytes).map_err(|e| r.fehler(&format!("'{}': {}", pfad, e)));
    }
    String::from_utf8(bytes).map_err(|_| r.fehler(&format!("'{}' ist kein UTF-8-Text", pfad)))
}

fn teil_nr(r: &Ruf, i: usize) -> Result<usize, Fehler> {
    let n = r.ganz_oder(i, 0)?;
    if n < 0 { return Err(r.fehler(&format!("part {} -- erwartet 0 oder mehr", n))); }
    Ok(n as usize)
}

fn load(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?;
    let teil = teil_nr(r, 1)?;
    let text = datei_text(r, pfad)?;
    let s = stueck_aus(r, &text, teil)?;
    r.gib_handle(SCORE, Box::new(Partitur::neu(s)));
    Ok(())
}

fn parts(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?;
    let text = datei_text(r, pfad)?;
    if !musicxml::ist_musicxml(&text) {
        return Err(r.fehler(&format!("'{}' ist kein MusicXML", pfad)));
    }
    let namen = musicxml::stimmen(&text).map_err(|e| r.fehler(&e))?;
    let w: Vec<Wert> = namen.into_iter().map(Wert::Text).collect();
    r.gib_feld(typ::STRING, &w)
}

fn save(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let klein = pfad.to_ascii_lowercase();
    let bytes = if klein.ends_with(".mxl") {
        musicxml::mxl_schreiben(&musicxml::schreiben(&p.stueck)).map_err(|e| r.fehler(&e))?
    } else if klein.ends_with(".musicxml") || klein.ends_with(".xml") {
        musicxml::schreiben(&p.stueck).into_bytes()
    } else {
        p.stueck.text().into_bytes()
    };
    std::fs::write(pfad, bytes).map_err(|e| r.fehler(&format!("'{}' laesst sich nicht schreiben ({})", pfad, e)))?;
    Ok(())
}

fn musicxml_text(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_text(&musicxml::schreiben(&p.stueck));
    Ok(())
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    // Ein Fehler mitten im Text: die Noten davor fallen wieder weg, die
    // Stimme ist wieder die alte.
    let vorher: Vec<usize> = p.stueck.stimmen.iter().map(|v| v.len()).collect();
    let stimme = p.stueck.stimme;
    if let Err(e) = p.stueck.lesen(text) {
        p.stueck.stimmen.truncate(vorher.len());
        for (v, n) in vorher.iter().enumerate() { p.stueck.stimmen[v].truncate(*n); }
        p.stueck.stimme = stimme;
        return Err(r.fehler(&e));
    }
    p.geaendert();
    Ok(())
}

fn midi_ton(r: &Ruf, ton: i64) -> Result<i32, Fehler> {
    if !(0..=127).contains(&ton) {
        return Err(r.fehler(&format!("Ton {} -- erwartet MIDI 0 bis 127", ton)));
    }
    Ok(ton as i32)
}

fn add_note(r: &mut Ruf) -> Result<(), Fehler> {
    let ton = midi_ton(r, r.ganz(1)?)?;
    let beats = r.zahl(2)?;
    let bogen = if r.anzahl() > 3 { r.schalter(3)? } else { false };
    let d = Stueck::ticks(beats).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let t = p.stueck.schreibweise(ton);
    p.stueck.hinzu(vec![Kopf { ton: t, bogen }], d);
    p.geaendert();
    Ok(())
}

fn add_chord(r: &mut Ruf) -> Result<(), Fehler> {
    let toene = r.feld(1)?;
    let beats = r.zahl(2)?;
    let bogen = if r.anzahl() > 3 { r.schalter(3)? } else { false };
    if toene.is_empty() {
        return Err(r.fehler("ein Akkord braucht mindestens einen Ton"));
    }
    let mut midi = Vec::new();
    for w in toene {
        match w {
            Wert::Ganz(n) => midi.push(midi_ton(r, n)?),
            _ => return Err(r.fehler("pitches -- erwartet ein Feld von INTEGER (MIDI-Toene)")),
        }
    }
    let d = Stueck::ticks(beats).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let koepfe = midi.iter().map(|&m| Kopf { ton: p.stueck.schreibweise(m), bogen }).collect();
    p.stueck.hinzu(koepfe, d);
    p.geaendert();
    Ok(())
}

fn voice(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.stimme_waehlen(n).map_err(|e| r.fehler(&e))?;
    Ok(())
}

fn voices(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let n = p.stueck.stimmen.iter().rposition(|v| !v.is_empty()).map(|i| i + 1).unwrap_or(1);
    r.gib_ganz(n as i64);
    Ok(())
}

fn add_rest(r: &mut Ruf) -> Result<(), Fehler> {
    let beats = r.zahl(1)?;
    let d = Stueck::ticks(beats).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.hinzu(vec![], d);
    p.geaendert();
    Ok(())
}

fn text(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_text(&p.stueck.text());
    Ok(())
}

fn count(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_ganz(p.stueck.anzahl() as i64);
    Ok(())
}

fn measures(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_ganz(p.stueck.takte());
    Ok(())
}

fn beats(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_zahl(p.stueck.laenge() as f64 / modell::PPQ as f64);
    Ok(())
}

fn tempo(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_zahl(p.stueck.tempo);
    Ok(())
}

fn layout(r: &mut Ruf) -> Result<(), Fehler> {
    let b = r.zahl(1)?;
    if !(10.0..=10_000.0).contains(&b) {
        return Err(r.fehler(&format!("width {} -- erwartet 10 bis 10000 Linienabstaende", b)));
    }
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.breite = Some(b);
    let s = satz::setzen(&p.stueck, b);
    let h = s.hoehe;
    p.satz = Some(s);
    r.gib_zahl(h);
    Ok(())
}

/// Der Satz; nach einer Aenderung neu mit der letzten Breite.
fn gesetzt<'a>(r: &Ruf, p: &'a mut Partitur) -> Result<&'a satz::Satz, Fehler> {
    if p.satz.is_none() {
        let Some(b) = p.breite else {
            return Err(r.fehler("das Stueck ist noch nicht gesetzt -- erst SCORE_LAYOUT(score, width)"));
        };
        p.satz = Some(satz::setzen(&p.stueck, b));
    }
    Ok(p.satz.as_ref().unwrap())
}

fn zahlen<const N: usize>(r: &Ruf, saetze: &[[f64; N]]) -> Result<(), Fehler> {
    let w: Vec<Wert> = saetze.iter().flat_map(|s| s.iter().map(|&x| Wert::Zahl(x))).collect();
    r.gib_feld(typ::FLOAT, &w)
}

fn glyphs(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = gesetzt(r, p)?;
    zahlen(r, &s.glyphen)
}

fn lines(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = gesetzt(r, p)?;
    zahlen(r, &s.linien)
}

fn shapes(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = gesetzt(r, p)?;
    zahlen(r, &s.dreiecke)
}

fn cursor(r: &mut Ruf) -> Result<(), Fehler> {
    let beat = r.zahl(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = gesetzt(r, p)?;
    zahlen(r, &[s.cursor(beat)])
}

fn events(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    zahlen(r, &p.stueck.ereignisse())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, SCORE)?;
    Ok(())
}

modul!("score",
    befehle: [
        befehl!("SCORE_NEW", "SCORE_NEW(text: STRING = \"\") AS SCORE", neu),
        befehl!("SCORE_LOAD", "SCORE_LOAD(path: STRING, part: INTEGER = 0) AS SCORE", load),
        befehl!("SCORE_PARTS", "SCORE_PARTS(path: STRING) AS ARRAY OF STRING", parts),
        befehl!("SCORE_SAVE", "SCORE_SAVE(score: SCORE, path: STRING)", save),
        befehl!("SCORE_MUSICXML$", "SCORE_MUSICXML$(score: SCORE) AS STRING", musicxml_text),
        befehl!("SCORE_ADD", "SCORE_ADD(score: SCORE, text: STRING)", add),
        befehl!("SCORE_ADD_NOTE", "SCORE_ADD_NOTE(score: SCORE, pitch: INTEGER, beats: FLOAT, tie: BOOLEAN = FALSE)", add_note),
        befehl!("SCORE_ADD_CHORD", "SCORE_ADD_CHORD(score: SCORE, pitches: ARRAY OF INTEGER, beats: FLOAT, tie: BOOLEAN = FALSE)", add_chord),
        befehl!("SCORE_VOICE", "SCORE_VOICE(score: SCORE, voice: INTEGER)", voice),
        befehl!("SCORE_VOICES", "SCORE_VOICES(score: SCORE) AS INTEGER", voices),
        befehl!("SCORE_ADD_REST", "SCORE_ADD_REST(score: SCORE, beats: FLOAT)", add_rest),
        befehl!("SCORE_TEXT$", "SCORE_TEXT$(score: SCORE) AS STRING", text),
        befehl!("SCORE_COUNT", "SCORE_COUNT(score: SCORE) AS INTEGER", count),
        befehl!("SCORE_MEASURES", "SCORE_MEASURES(score: SCORE) AS INTEGER", measures),
        befehl!("SCORE_BEATS", "SCORE_BEATS(score: SCORE) AS FLOAT", beats),
        befehl!("SCORE_TEMPO", "SCORE_TEMPO(score: SCORE) AS FLOAT", tempo),
        befehl!("SCORE_LAYOUT", "SCORE_LAYOUT(score: SCORE, width: FLOAT) AS FLOAT", layout),
        befehl!("SCORE_GLYPHS", "SCORE_GLYPHS(score: SCORE) AS ARRAY OF FLOAT", glyphs),
        befehl!("SCORE_LINES", "SCORE_LINES(score: SCORE) AS ARRAY OF FLOAT", lines),
        befehl!("SCORE_SHAPES", "SCORE_SHAPES(score: SCORE) AS ARRAY OF FLOAT", shapes),
        befehl!("SCORE_CURSOR", "SCORE_CURSOR(score: SCORE, beat: FLOAT) AS ARRAY OF FLOAT", cursor),
        befehl!("SCORE_EVENTS", "SCORE_EVENTS(score: SCORE) AS ARRAY OF FLOAT", events),
        befehl!("SCORE_FREE", "SCORE_FREE(score: SCORE)", free),
    ],
    arten: [art!("SCORE", "SCORE_FREE", Partitur)],
    abi: 2);

doku!(
    befehle: [
        ("SCORE_NEW", "ein Stueck aus Notentext (time=3/4 key=G c4/4 <d f a>/8 {3 e/8 f g} voice=2 ...) oder MusicXML", "a piece from note text (time=3/4 key=G c4/4 <d f a>/8 {3 e/8 f g} voice=2 ...) or MusicXML"),
        ("SCORE_LOAD", "ein Stueck aus einer Datei: Notentext, MusicXML (.musicxml, .xml) oder .mxl; part waehlt den Teil", "a piece from a file: note text, MusicXML (.musicxml, .xml) or .mxl; part picks the part"),
        ("SCORE_PARTS", "die Namen der Teile (part) einer MusicXML-Datei", "the names of the parts of a MusicXML file"),
        ("SCORE_SAVE", "speichern: .musicxml/.xml als MusicXML, .mxl gepackt, sonst Notentext", "save: .musicxml/.xml as MusicXML, .mxl packed, else note text"),
        ("SCORE_MUSICXML$", "das Stueck als MusicXML-Text", "the piece as MusicXML text"),
        ("SCORE_ADD", "Notentext anhaengen", "append note text"),
        ("SCORE_ADD_NOTE", "einen MIDI-Ton anhaengen, Dauer in Vierteln; Schreibweise nach der Tonart", "append a MIDI pitch, duration in quarter beats; spelled after the key"),
        ("SCORE_ADD_CHORD", "einen Akkord aus MIDI-Toenen anhaengen, Dauer in Vierteln", "append a chord of MIDI pitches, duration in quarter beats"),
        ("SCORE_VOICE", "die Stimme (1 bis 4), in die SCORE_ADD und SCORE_ADD_NOTE schreiben", "the voice (1 to 4) that SCORE_ADD and SCORE_ADD_NOTE write to"),
        ("SCORE_VOICES", "Zahl der Stimmen", "number of voices"),
        ("SCORE_ADD_REST", "eine Pause anhaengen, Dauer in Vierteln", "append a rest, duration in quarter beats"),
        ("SCORE_TEXT$", "das Stueck als Notentext", "the piece as note text"),
        ("SCORE_COUNT", "Zahl der Noten, Akkorde und Pausen", "number of notes, chords and rests"),
        ("SCORE_MEASURES", "Zahl der Takte", "number of measures"),
        ("SCORE_BEATS", "Laenge in Vierteln", "length in quarter beats"),
        ("SCORE_TEMPO", "Tempo in Vierteln je Minute", "tempo in quarter beats per minute"),
        ("SCORE_LAYOUT", "setzt das Stueck auf Zeilen dieser Breite (Linienabstaende), liefert die Hoehe", "lays the piece out on lines of this width (staff spaces), returns the height"),
        ("SCORE_GLYPHS", "je Zeichen 5 Zahlen: Code, x, y, Groesse, Schrift (0 Noten, 1 Text)", "5 numbers per glyph: code, x, y, size, font (0 music, 1 text)"),
        ("SCORE_LINES", "je Linie 5 Zahlen: x1, y1, x2, y2, Dicke", "5 numbers per line: x1, y1, x2, y2, thickness"),
        ("SCORE_SHAPES", "je Dreieck 6 Zahlen (Balken, Boegen, Faehnchen, Punkte)", "6 numbers per triangle (beams, ties, flags, dots)"),
        ("SCORE_CURSOR", "x, oben, unten des Spielkopfs bei diesem Schlag", "x, top, bottom of the playhead at this beat"),
        ("SCORE_EVENTS", "je Ereignis 5 Zahlen: Schlag, Dauer, Ton, Staerke, Stimme", "5 numbers per event: beat, duration, pitch, velocity, voice"),
        ("SCORE_FREE", "das Handle freigeben", "free the handle"),
    ],
    meldungen: [
        ("das Stueck ist noch nicht gesetzt -- erst SCORE_LAYOUT(score, width)", "the piece has not been laid out yet -- call SCORE_LAYOUT(score, width) first"),
        ("'{}' laesst sich nicht lesen ({})", "cannot read '{}' ({})"),
        ("'{}' laesst sich nicht schreiben ({})", "cannot write '{}' ({})"),
        ("'{}' ist kein MusicXML", "'{}' is not MusicXML"),
        ("MusicXML Takt {}: Tonartwechsel -- kann das Modul noch nicht", "MusicXML measure {}: change of key -- not supported yet"),
        ("MusicXML Takt {}: Taktwechsel -- kann das Modul noch nicht", "MusicXML measure {}: change of time -- not supported yet"),
        ("Ton {} -- erwartet MIDI 0 bis 127", "pitch {} -- expected MIDI 0 to 127"),
        ("Stimme {} -- erwartet 1 bis {}", "voice {} -- expected 1 to {}"),
        ("Taktstrich in Takt {}: der Takt hat erst {} von {} Vierteln", "bar line in measure {}: the measure has only {} of {} quarter beats"),
    ]);
