//! Notensatz fuer Drachenhauch -- ein eigenes Modul (docs/eigene-module.md),
//! gebaut gegen die Schnittstelle `drachenhauch_modul`, nicht in die Laufzeit.
//!
//! Das Modul rechnet, das Programm zeichnet und spielt: ein Stueck (Notentext
//! oder Ton fuer Ton), daraus der Satz als Felder von Zeichen, Linien und
//! Dreiecken in Linienabstaenden, und die Ereignisse zum Abspielen.
//!
//! ```basic
//! IMPORT "score"
//! DIM s AS SCORE = SCORE_NEW("time=3/4 key=G d5/4 g4/8 a b c5 | d5/2.")
//! PRINT SCORE_LAYOUT(s, 60)          ' Hoehe in Linienabstaenden
//! DIM g AS ARRAY OF FLOAT = SCORE_GLYPHS(s)
//! ```
//!
//! Der Entwurf: docs/intern/entwurf-modul-notensatz.md.

mod glyphen;
mod modell;
mod satz;

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};
use modell::Stueck;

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

fn mit_text(r: &Ruf, text: &str) -> Result<Stueck, Fehler> {
    let mut s = Stueck::neu();
    s.lesen(text).map_err(|e| r.fehler(&e))?;
    Ok(s)
}

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let text = if r.anzahl() > 0 { r.text(0)? } else { "" };
    let s = mit_text(r, text)?;
    r.gib_handle(SCORE, Box::new(Partitur::neu(s)));
    Ok(())
}

fn load(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?;
    let text = std::fs::read_to_string(pfad)
        .map_err(|e| r.fehler(&format!("'{}' laesst sich nicht lesen ({})", pfad, e)))?;
    let s = mit_text(r, &text)?;
    r.gib_handle(SCORE, Box::new(Partitur::neu(s)));
    Ok(())
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    // Ein Fehler mitten im Text: die Noten davor fallen wieder weg.
    let vorher = p.stueck.elemente.len();
    if let Err(e) = p.stueck.lesen(text) {
        p.stueck.elemente.truncate(vorher);
        return Err(r.fehler(&e));
    }
    p.geaendert();
    Ok(())
}

fn add_note(r: &mut Ruf) -> Result<(), Fehler> {
    let ton = r.ganz(1)?;
    let beats = r.zahl(2)?;
    let bogen = if r.anzahl() > 3 { r.schalter(3)? } else { false };
    if !(0..=127).contains(&ton) {
        return Err(r.fehler(&format!("Ton {} -- erwartet MIDI 0 bis 127", ton)));
    }
    let d = Stueck::ticks(beats).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let t = p.stueck.schreibweise(ton as i32);
    p.stueck.hinzu(Some(t), d, bogen);
    p.geaendert();
    Ok(())
}

fn add_rest(r: &mut Ruf) -> Result<(), Fehler> {
    let beats = r.zahl(1)?;
    let d = Stueck::ticks(beats).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.hinzu(None, d, false);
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
    r.gib_ganz(p.stueck.elemente.len() as i64);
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
        befehl!("SCORE_LOAD", "SCORE_LOAD(path: STRING) AS SCORE", load),
        befehl!("SCORE_ADD", "SCORE_ADD(score: SCORE, text: STRING)", add),
        befehl!("SCORE_ADD_NOTE", "SCORE_ADD_NOTE(score: SCORE, pitch: INTEGER, beats: FLOAT, tie: BOOLEAN = FALSE)", add_note),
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
        ("SCORE_NEW", "ein Stueck aus Notentext (time=3/4 key=G c4/4 d e/8 ...)", "a piece from note text (time=3/4 key=G c4/4 d e/8 ...)"),
        ("SCORE_LOAD", "ein Stueck aus einer Datei mit Notentext", "a piece from a file of note text"),
        ("SCORE_ADD", "Notentext anhaengen", "append note text"),
        ("SCORE_ADD_NOTE", "einen MIDI-Ton anhaengen, Dauer in Vierteln; Schreibweise nach der Tonart", "append a MIDI pitch, duration in quarter beats; spelled after the key"),
        ("SCORE_ADD_REST", "eine Pause anhaengen, Dauer in Vierteln", "append a rest, duration in quarter beats"),
        ("SCORE_TEXT$", "das Stueck als Notentext", "the piece as note text"),
        ("SCORE_COUNT", "Zahl der Noten und Pausen", "number of notes and rests"),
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
        ("Ton {} -- erwartet MIDI 0 bis 127", "pitch {} -- expected MIDI 0 to 127"),
        ("Taktstrich in Takt {}: der Takt hat erst {} von {} Vierteln", "bar line in measure {}: the measure has only {} of {} quarter beats"),
    ]);
