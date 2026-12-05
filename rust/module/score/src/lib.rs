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

mod abc;
mod abc_schreiben;
mod anbau;
mod arrangieren;
mod aus_midi;
mod ausschnitt;
mod ausgabe;
mod begleiten;
mod besetzung;
mod blatt;
mod generalbass;
mod taktart;
mod glyphen;
mod griffbild;
mod harmonie;
mod midi_lesen;
mod modell;
mod musicxml;
mod ort;
mod partitur;
mod pruefen;
mod linien;
mod satz;
mod stelle;
mod suchen;
mod tab;
mod takte;
mod trommel;
mod ueben;
mod umformen;
mod umriss;
mod zeichen;
mod zweistimmig;

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};
use modell::{Kopf, Stueck};

/// Was hinter einem SCORE-Handle steht: das Stueck und sein letzter Satz.
struct Partitur {
    stueck: Stueck,
    breite: Option<f64>,
    /// Seitenhöhe des letzten Satzes, 0: keine Seiten.
    seite: f64,
    satz: Option<satz::Satz>,
    /// Frühere Stände (SCORE_UNDO_PUSH) und die, von denen es zurückging.
    zurueck: Vec<Stueck>,
    vor: Vec<Stueck>,
}

/// So viele Stände merkt sich ein Stück.
const MAX_SCHRITTE: usize = 200;

impl Partitur {
    fn neu(stueck: Stueck) -> Partitur { Partitur { stueck, breite: None, seite: 0.0, satz: None, zurueck: vec![], vor: vec![] } }
    /// Etwas hat sich geaendert: der Satz wird beim naechsten Fragen neu gerechnet.
    fn geaendert(&mut self) { self.satz = None; }
    fn merken(&mut self) {
        if self.zurueck.len() == MAX_SCHRITTE { self.zurueck.remove(0); }
        self.zurueck.push(self.stueck.clone());
        self.vor.clear();
    }
    /// Zum letzten Stand des einen Stapels, der anders ist als jetzt; der
    /// jetzige kommt auf den anderen.
    fn schritt(&mut self, rueckwaerts: bool) -> bool {
        let (von, nach) = if rueckwaerts { (&mut self.zurueck, &mut self.vor) } else { (&mut self.vor, &mut self.zurueck) };
        let jetzt = self.stueck.text();
        while let Some(s) = von.pop() {
            if s.text() == jetzt { continue; }
            nach.push(std::mem::replace(&mut self.stueck, s));
            self.satz = None;
            return true;
        }
        false
    }
}

const SCORE: u32 = 0;

/// Notentext, ABC oder MusicXML (am Anfang erkannt), bei MusicXML der Teil
/// `teil`, bei ABC das Lied.
fn stueck_aus(r: &Ruf, text: &str, teil: usize) -> Result<Stueck, Fehler> {
    if musicxml::ist_musicxml(text) {
        return musicxml::lesen(text, teil).map_err(|e| r.fehler(&e));
    }
    if abc::ist_abc(text) { return abc::lesen(text, teil).map_err(|e| r.fehler(&e)); }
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

/// Ein Feld gespielter Noten (je 5 Zahlen).
fn noten_feld(r: &Ruf, i: usize) -> Result<Vec<aus_midi::Gespielt>, Fehler> {
    let mut feld = Vec::new();
    for w in r.feld(i)? {
        match w {
            Wert::Zahl(x) => feld.push(x),
            Wert::Ganz(n) => feld.push(n as f64),
            _ => return Err(r.fehler("notes -- erwartet ein Feld von FLOAT (je Note Beginn, Dauer, Ton, Anschlag, Spur)")),
        }
    }
    aus_midi::noten_lesen(&feld).map_err(|e| r.fehler(&e))
}

/// Ein Stück aus gespielten Tönen (Notation aus MIDI).
fn from_notes(r: &mut Ruf) -> Result<(), Fehler> {
    let noten = noten_feld(r, 0)?;
    let wahl = if r.anzahl() > 1 { r.text(1)? } else { "" };
    let wahl = aus_midi::wahl_lesen(wahl).map_err(|e| r.fehler(&e))?;
    let s = aus_midi::notieren(&noten, &wahl).map_err(|e| r.fehler(&e))?;
    r.gib_handle(SCORE, Box::new(Partitur::neu(s)));
    Ok(())
}

fn datei_bytes(r: &Ruf, pfad: &str) -> Result<Vec<u8>, Fehler> {
    std::fs::read(pfad).map_err(|e| r.fehler(&format!("'{}' laesst sich nicht lesen ({})", pfad, e)))
}

/// Der Text einer Datei: `.mxl` ausgepackt, sonst wie sie ist.
fn datei_text(r: &Ruf, pfad: &str, bytes: Vec<u8>) -> Result<String, Fehler> {
    if pfad.to_ascii_lowercase().ends_with(".mxl") || bytes.starts_with(b"PK\x03\x04") {
        return musicxml::mxl_lesen(&bytes).map_err(|e| r.fehler(&format!("'{}': {}", pfad, e)));
    }
    String::from_utf8(bytes).map_err(|_| r.fehler(&format!("'{}' ist kein UTF-8-Text", pfad)))
}

fn teil_nr(r: &Ruf, i: usize) -> Result<usize, Fehler> {
    let n = r.ganz_oder(i, 0)?;
    if n < 0 { return Err(r.fehler(&format!("part {} -- erwartet 0 oder mehr (-1: alle)", n))); }
    Ok(n as usize)
}

fn load(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?;
    let alle = r.ganz_oder(1, 0)? == -1;
    let teil = if alle { 0 } else { teil_nr(r, 1)? };
    let bytes = datei_bytes(r, pfad)?;
    if midi_lesen::ist_midi(&bytes) {
        let s = midi_lesen::lesen(&bytes, (!alle).then_some(teil)).map_err(|e| r.fehler(&format!("'{}': {}", pfad, e)))?;
        r.gib_handle(SCORE, Box::new(Partitur::neu(s)));
        return Ok(());
    }
    let text = datei_text(r, pfad, bytes)?;
    let s = if alle && musicxml::ist_musicxml(&text) { musicxml::alle_lesen(&text).map_err(|e| r.fehler(&e))? } else { stueck_aus(r, &text, teil)? };
    r.gib_handle(SCORE, Box::new(Partitur::neu(s)));
    Ok(())
}

fn parts(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?;
    let bytes = datei_bytes(r, pfad)?;
    let midi = midi_lesen::ist_midi(&bytes);
    let text = if midi { String::new() } else { datei_text(r, pfad, bytes.clone())? };
    let namen = if midi { midi_lesen::namen(&bytes).map_err(|e| r.fehler(&format!("'{}': {}", pfad, e)))? } else if abc::ist_abc(&text) { abc::titel(&text) } else if musicxml::ist_musicxml(&text) {
        musicxml::stimmen(&text).map_err(|e| r.fehler(&e))?
    } else {
        return Err(r.fehler(&format!("'{}' ist weder MusicXML noch ABC noch MIDI", pfad)));
    };
    let w: Vec<Wert> = namen.into_iter().map(Wert::Text).collect();
    r.gib_feld(typ::STRING, &w)
}

/// Die Instrumente eines Stuecks (im Notentext `part="..."`).
fn part_count(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_ganz(p.stueck.instrumente().len() as i64);
    Ok(())
}

fn instrument(r: &mut Ruf) -> Result<partitur::Instrument, Fehler> {
    let i = r.ganz(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let alle = p.stueck.instrumente();
    usize::try_from(i).ok().and_then(|i| alle.get(i).cloned())
        .ok_or_else(|| r.fehler(&format!("part {} -- erwartet 0 bis {}", i, alle.len() - 1)))
}

fn part_name(r: &mut Ruf) -> Result<(), Fehler> {
    let i = instrument(r)?;
    r.gib_text(&i.name.name);
    Ok(())
}

fn part_program(r: &mut Ruf) -> Result<(), Fehler> {
    let i = instrument(r)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_ganz(p.stueck.programm_von(&i) as i64);
    Ok(())
}

fn part_volume(r: &mut Ruf) -> Result<(), Fehler> {
    let i = instrument(r)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_ganz(p.stueck.lautstaerke_von(&i) as i64);
    Ok(())
}

fn part_pan(r: &mut Ruf) -> Result<(), Fehler> {
    let i = instrument(r)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_ganz(p.stueck.panorama_von(&i) as i64);
    Ok(())
}

fn part_staff(r: &mut Ruf) -> Result<(), Fehler> {
    let i = instrument(r)?;
    r.gib_ganz(i.systeme.start as i64 + 1);
    Ok(())
}

fn part_abbr(r: &mut Ruf) -> Result<(), Fehler> {
    let i = instrument(r)?;
    r.gib_text(&i.name.kurz);
    Ok(())
}

/// Ein Instrument dazu, aus Notentext; die Antwort ist seine Nummer.
fn part_add(r: &mut Ruf) -> Result<(), Fehler> {
    let (text, wo) = (r.text(1)?, r.ganz_oder(2, -1)?);
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let zahl = p.stueck.instrumente().len();
    let wo = match usize::try_from(wo) {
        Ok(w) if w <= zahl => w,
        _ if wo == -1 => zahl,
        _ => return Err(r.fehler(&format!("part {} -- erwartet 0 bis {} oder -1 (unten)", wo, zahl))),
    };
    p.stueck.instrument_dazu(text, wo).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    r.gib_ganz(wo as i64);
    Ok(())
}

fn part_delete(r: &mut Ruf) -> Result<(), Fehler> {
    instrument(r)?;
    let i = r.ganz(1)? as usize;
    takte_aendern(r, |s| s.instrument_weg(i))
}

fn part_move(r: &mut Ruf) -> Result<(), Fehler> {
    instrument(r)?;
    let (i, ziel) = (r.ganz(1)? as usize, r.ganz(2)?);
    takte_aendern(r, |s| {
        let zahl = s.instrumente().len();
        let z = usize::try_from(ziel).ok().filter(|z| *z < zahl).ok_or_else(|| format!("target {} -- erwartet 0 bis {}", ziel, zahl - 1))?;
        s.instrument_ruecken(i, z);
        Ok(())
    })
}

fn part_set_name(r: &mut Ruf) -> Result<(), Fehler> {
    instrument(r)?;
    let (i, name, kurz) = (r.ganz(1)? as usize, r.text(2)?, if r.anzahl() > 3 { r.text(3)? } else { "" });
    takte_aendern(r, |s| s.instrument_nennen(i, name, kurz))
}

fn part_set_program(r: &mut Ruf) -> Result<(), Fehler> {
    instrument(r)?;
    let (i, n) = (r.ganz(1)? as usize, r.ganz(2)?);
    if !(1..=128).contains(&n) { return Err(r.fehler(&format!("program {} -- erwartet 1 bis 128 (General MIDI, Violine: 41)", n))); }
    takte_aendern(r, |s| { s.instrument_klingt_als(i, n as u8); Ok(()) })
}

fn part_set_volume(r: &mut Ruf) -> Result<(), Fehler> {
    instrument(r)?;
    let (i, n) = (r.ganz(1)? as usize, r.ganz(2)?);
    if !(0..=100).contains(&n) { return Err(r.fehler(&format!("volume {} -- erwartet 0 bis 100 (Prozent)", n))); }
    takte_aendern(r, |s| { s.instrument_mischen(i, Some(n as u8), None); Ok(()) })
}

fn part_set_pan(r: &mut Ruf) -> Result<(), Fehler> {
    instrument(r)?;
    let (i, n) = (r.ganz(1)? as usize, r.ganz(2)?);
    if !(-100..=100).contains(&n) { return Err(r.fehler(&format!("pan {} -- erwartet -100 (links) bis 100 (rechts)", n))); }
    takte_aendern(r, |s| { s.instrument_mischen(i, None, Some(n as i8)); Ok(()) })
}

/// Der klingende Umfang eines Instruments als Notentext (`c4-a5`), leer: keiner.
fn part_range(r: &mut Ruf) -> Result<(), Fehler> {
    let i = instrument(r)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let u = p.stueck.umfang_von(&i).map(|(a, b)| pruefen::umfang_text((a as u8, b as u8))).unwrap_or_default();
    r.gib_text(&u);
    Ok(())
}

fn part_set_range(r: &mut Ruf) -> Result<(), Fehler> {
    instrument(r)?;
    let (i, t) = (r.ganz(1)? as usize, if r.anzahl() > 2 { r.text(2)?.trim().to_string() } else { String::new() });
    let u = if t.is_empty() { None } else { Some(pruefen::umfang_lesen(&t).map_err(|_| r.fehler(&format!("range {} -- erwartet zwei Toene wie c4-a5 (der tiefste zuerst)", t)))?) };
    takte_aendern(r, |s| { s.instrument_umfang(i, u); Ok(()) })
}

/// Was die Pruefung findet: je Befund Schlag, Laenge, System, Regel, das
/// andere System (0: keins) und der Ton (-1: keiner).
fn check(r: &mut Ruf) -> Result<(), Fehler> {
    let worte = if r.anzahl() > 1 { r.text(1)?.to_string() } else { "range fifths octaves".to_string() };
    let mut regeln = 0;
    for w in worte.split_whitespace() {
        regeln |= 1 << match w.to_ascii_lowercase().as_str() {
            "range" => pruefen::UMFANG,
            "fifths" => pruefen::QUINTEN,
            "octaves" => pruefen::OKTAVEN,
            _ => return Err(r.fehler(&format!("rules '{}' -- erwartet range, fifths oder octaves", w))),
        };
    }
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let ppq = modell::PPQ as f64;
    let aus: Vec<[f64; 6]> = p.stueck.pruefen(regeln).iter().map(|b| [
        b.pos as f64 / ppq, b.lang as f64 / ppq, (b.system + 1) as f64, b.regel as f64,
        b.anderes.map(|s| s + 1).unwrap_or(0) as f64, b.ton.map(|t| t as f64).unwrap_or(-1.0),
    ]).collect();
    zahlen(r, &aus)
}

/// Wo ein Motiv steht: je Fund 5 Zahlen.
fn find(r: &mut Ruf) -> Result<(), Fehler> {
    let gesucht = r.text(1)?.to_string();
    let worte = if r.anzahl() > 2 { r.text(2)?.to_string() } else { "pitches".to_string() };
    let art = suchen::art_lesen(&worte).map_err(|w| r.fehler(&format!("mode '{}' -- erwartet pitches, intervals oder rhythm", w)))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let ppq = modell::PPQ as f64;
    let funde = p.stueck.suchen(&gesucht, art).map_err(|e| r.fehler(&e))?;
    let aus: Vec<[f64; 5]> = funde.iter().map(|f| [
        f.pos as f64 / ppq, f.lang as f64 / ppq, (f.stimme / modell::MAX_STIMMEN + 1) as f64, (f.stimme % modell::MAX_STIMMEN + 1) as f64, f.versetzt as f64,
    ]).collect();
    zahlen(r, &aus)
}

/// Ein Instrument als eigenes Stueck -- ohne die Umbrueche der Partitur.
fn part_extract(r: &mut Ruf) -> Result<(), Fehler> {
    instrument(r)?;
    let i = r.ganz(1)? as usize;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let mut s = p.stueck.einzelstimme(i).map_err(|e| r.fehler(&e))?;
    for g in s.grenzen.values_mut() { g.umbruch = 0; }
    s.mehrtaktpausen = true;
    r.gib_handle(SCORE, Box::new(Partitur::neu(s)));
    Ok(())
}

fn save(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let klein = pfad.to_ascii_lowercase();
    let bytes = if klein.ends_with(".mid") || klein.ends_with(".midi") {
        ausgabe::midi(&p.stueck)
    } else if klein.ends_with(".abc") {
        abc_schreiben::schreiben(&p.stueck).into_bytes()
    } else if klein.ends_with(".svg") {
        svg_von(r, p, None)?.into_bytes()
    } else if klein.ends_with(".mxl") {
        musicxml::mxl_schreiben(&musicxml::schreiben(&p.stueck)).map_err(|e| r.fehler(&e))?
    } else if klein.ends_with(".musicxml") || klein.ends_with(".xml") {
        musicxml::schreiben(&p.stueck).into_bytes()
    } else {
        p.stueck.text().into_bytes()
    };
    std::fs::write(pfad, bytes).map_err(|e| r.fehler(&format!("'{}' laesst sich nicht schreiben ({})", pfad, e)))?;
    Ok(())
}

/// Das Bild des letzten Satzes.
fn svg_von(r: &Ruf, p: &mut Partitur, nr: Option<usize>) -> Result<String, Fehler> {
    gesetzt(r, p)?;
    let (breite, seite) = (p.breite.unwrap_or(0.0), p.seite);
    let s = gesetzt(r, p)?;
    if let Some(n) = nr.filter(|n| *n >= s.seiten) { return Err(r.fehler(&format!("page {} -- erwartet 0 bis {} (-1: alle)", n, s.seiten - 1))); }
    Ok(ausgabe::svg(s, breite, seite, nr))
}

fn svg_text(r: &mut Ruf) -> Result<(), Fehler> {
    let nr = if r.anzahl() > 1 { r.ganz(1)? } else { -1 };
    let p: &mut Partitur = r.handle(0, SCORE)?;
    if nr < -1 { return Err(r.fehler(&format!("page {} -- erwartet 0 bis {} (-1: alle)", nr, gesetzt(r, p)?.seiten - 1))); }
    let t = svg_von(r, p, usize::try_from(nr).ok())?;
    r.gib_text(&t);
    Ok(())
}

fn musicxml_text(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_text(&musicxml::schreiben(&p.stueck));
    Ok(())
}

/// Das Stueck als ABC.
fn abc_text(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_text(&abc_schreiben::schreiben(&p.stueck));
    Ok(())
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    // Ein Fehler mitten im Text: das Stueck ist wieder, wie es war.
    let vorher = p.stueck.clone();
    if let Err(e) = p.stueck.lesen(text) {
        p.stueck = vorher;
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
    let midi = toene(r, 1)?;
    let beats = r.zahl(2)?;
    let bogen = if r.anzahl() > 3 { r.schalter(3)? } else { false };
    if midi.is_empty() {
        return Err(r.fehler("ein Akkord braucht mindestens einen Ton"));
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

/// Zahl der Stimmen im aktuellen System (die letzte mit Noten zaehlt).
fn voices(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let st = &p.stueck;
    let n = st.stimmen_von(st.system()).rev().find(|&v| st.stimmen.get(v).is_some_and(|e| !e.is_empty()))
        .map(|v| v % modell::MAX_STIMMEN + 1).unwrap_or(1);
    r.gib_ganz(n as i64);
    Ok(())
}

fn staff(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.system_waehlen(n).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Der Schluessel am Anfang eines Systems (so erkennt ein Programm Schlagzeug).
fn staff_clef(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let k = usize::try_from(n - 1).ok().and_then(|s| p.stueck.schluessel.get(s))
        .ok_or_else(|| r.fehler(&format!("System {} -- erwartet 1 bis {}", n, p.stueck.systeme())))?;
    r.gib_text(k.name());
    Ok(())
}

fn staves(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_ganz(p.stueck.systeme() as i64);
    Ok(())
}

/// Die Nummer eines Elements (ab 0, wie SCORE_COUNT zaehlt) pruefen:
/// Stimme, Stelle in ihr, Beginn in Ticks.
fn element(r: &Ruf, p: &Partitur, i: usize) -> Result<(usize, usize, i64), Fehler> {
    let n = r.ganz(i)?;
    let anzahl = p.stueck.anzahl() as i64;
    if n < 0 || n >= anzahl {
        return Err(if anzahl == 0 { r.fehler(&format!("index {} -- das Stueck hat noch keine Noten", n)) }
            else { r.fehler(&format!("index {} -- erwartet 0 bis {}", n, anzahl - 1)) });
    }
    Ok(p.stueck.element_nr(n as usize).unwrap())
}

fn note_at(r: &mut Ruf) -> Result<(), Fehler> {
    let x = r.zahl(1)?;
    let y = r.zahl(2)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = gesetzt(r, p)?;
    r.gib_ganz(s.treffer_bei(x, y));
    Ok(())
}

/// Das Zeichen Nummer `idx` des Satzes.
fn marke(r: &Ruf, p: &mut Partitur) -> Result<zeichen::Marke, Fehler> {
    let n = r.ganz(1)?;
    let z = &gesetzt(r, p)?.zeichen;
    usize::try_from(n).ok().and_then(|i| z.get(i)).map(|z| z.0).ok_or_else(|| r.fehler(&match z.len() {
        0 => format!("index {} -- im Satz steht kein Zeichen", n),
        k => format!("index {} -- erwartet 0 bis {}", n, k - 1),
    }))
}

fn marks(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let liste: Vec<(zeichen::Marke, [f64; 4])> = gesetzt(r, p)?.zeichen.clone();
    let ppq = modell::PPQ as f64;
    zahlen(r, &liste.into_iter().map(|(m, k)| {
        // (Titel und Namen haben keine Stelle im Stück)
        let (von, bis) = if let zeichen::Art::Angabe(_) = m.art { (-1.0, -1.0) } else { (m.pos as f64 / ppq, p.stueck.zeichen_ende(m) as f64 / ppq) };
        [von, bis, m.system as f64 + 1.0, k[0], k[1], k[2] - k[0], k[3] - k[1]]
    }).collect::<Vec<_>>())
}

fn mark_at(r: &mut Ruf) -> Result<(), Fehler> {
    let (x, y) = (r.zahl(1)?, r.zahl(2)?);
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_ganz(gesetzt(r, p)?.zeichen_bei(x, y));
    Ok(())
}

fn mark_get_text(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let m = marke(r, p)?;
    r.gib_text(&p.stueck.zeichen_text(m));
    Ok(())
}

/// Die Nummer des Zeichens im neuen Satz (-1: es steht nicht mehr da).
fn mark_neu(r: &mut Ruf, m: zeichen::Marke) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.geaendert();
    let i = gesetzt(r, p)?.zeichen.iter().position(|z| z.0 == m);
    r.gib_ganz(i.map_or(-1, |i| i as i64));
    Ok(())
}

fn mark_set_text(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(2)?.to_string();
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let m = marke(r, p)?;
    p.stueck.zeichen_setzen(m, &text).map_err(|e| r.fehler(&e))?;
    mark_neu(r, m)
}

fn mark_move(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let m = marke(r, p)?;
    let schlag = |i: usize| -> Result<i64, Fehler> {
        let (b, ende) = (r.zahl(i)?, p.stueck.laenge() as f64 / modell::PPQ as f64);
        if (0.0..=ende).contains(&b) { Ok(modell::stelle(b)) } else { Err(r.fehler(&format!("Schlag {} -- erwartet 0 bis {}", b, ende))) }
    };
    let pos = schlag(2)?;
    let s = match if r.anzahl() > 3 { r.ganz(3)? } else { 0 } { 0 => m.system, n => system(r, p, n)? };
    let bis = if r.anzahl() > 4 && r.zahl(4)? >= 0.0 { Some(schlag(4)?) } else { None };
    let neu = p.stueck.zeichen_schieben(m, s, pos, bis).map_err(|e| r.fehler(&e))?;
    mark_neu(r, neu)
}

fn notes(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    zahlen(r, &p.stueck.elemente())
}

fn note_start(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (_, _, start) = element(r, p, 1)?;
    r.gib_zahl(start as f64 / modell::PPQ as f64);
    Ok(())
}

fn note_beats(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    r.gib_zahl(p.stueck.stimmen[v][k].dauer as f64 / modell::PPQ as f64);
    Ok(())
}

fn note_pitches(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    let e = &p.stueck.stimmen[v][k];
    let w: Vec<Wert> = if e.unsichtbar { vec![] } else { e.koepfe.iter().map(|k| Wert::Ganz(k.ton.midi() as i64)).collect() };
    r.gib_feld(typ::INTEGER, &w)
}

fn note_voice(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, _, _) = element(r, p, 1)?;
    r.gib_ganz((v % modell::MAX_STIMMEN + 1) as i64);
    Ok(())
}

fn note_staff(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    // das System, in dem die Note steht (`cross=`: ein anderes als das ihrer Stimme)
    let s = p.stueck.stimmen[v][k].kreuz.unwrap_or(v / modell::MAX_STIMMEN);
    r.gib_ganz((s + 1) as i64);
    Ok(())
}

fn note_rect(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    element(r, p, 1)?;
    let n = r.ganz(1)? as usize;
    let s = gesetzt(r, p)?;
    match s.rechteck(n) {
        Some(q) => zahlen(r, &[q]),
        None => r.gib_feld(typ::FLOAT, &[]),
    }
}

/// Neue Toene fuer ein Element (leer: eine Pause), Dauer und Artikulation
/// bleiben; geschrieben nach der Tonart an seiner Stelle.
fn note_set_pitches(r: &mut Ruf) -> Result<(), Fehler> {
    let midi = toene(r, 2)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, start) = element(r, p, 1)?;
    let koepfe = koepfe_an(p, &midi, v, start);
    p.stueck.toene_setzen(v, k, koepfe);
    p.geaendert();
    Ok(())
}

fn note_set_beats(r: &mut Ruf) -> Result<(), Fehler> {
    let d = Stueck::ticks(r.zahl(2)?).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    p.stueck.dauer_aendern(v, k, d).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn note_delete(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    p.stueck.loeschen(v, k).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn note_insert(r: &mut Ruf) -> Result<(), Fehler> {
    let midi = toene(r, 2)?;
    let d = Stueck::ticks(r.zahl(3)?).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, start) = element(r, p, 1)?;
    let koepfe = koepfe_an(p, &midi, v, start);
    p.stueck.einfuegen(v, k, modell::Element::neu(koepfe, d)).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Ein Feld von MIDI-Toenen.
fn toene(r: &Ruf, nr: usize) -> Result<Vec<i32>, Fehler> {
    r.feld(nr)?.into_iter().map(|w| match w {
        Wert::Ganz(n) => midi_ton(r, n),
        _ => Err(r.fehler("pitches -- erwartet ein Feld von INTEGER (MIDI-Toene)")),
    }).collect()
}

/// Notenkoepfe, geschrieben nach der Tonart an einer Stelle der Stimme `v`.
fn koepfe_an(p: &Partitur, midi: &[i32], v: usize, start: i64) -> Vec<Kopf> {
    let mut koepfe: Vec<Kopf> = midi.iter().map(|&m| Kopf { ton: p.stueck.schreibweise_an(m, v / modell::MAX_STIMMEN, start), bogen: false }).collect();
    koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen()));
    koepfe.dedup_by_key(|k| k.ton.klang());
    koepfe
}

/// Artikulation und Fingersatz eines Elements, wie im Notentext (`-.-1`);
/// was vorher da war, weicht.
fn note_set_marks(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(2)?.to_string();
    let (artikel, finger, saiten) = modell::marken_lesen(&text).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    let e = &mut p.stueck.stimmen[v][k];
    if e.koepfe.is_empty() && (artikel & !modell::FERMATE != 0 || !finger.is_empty() || e.unsichtbar) {
        return Err(r.fehler(&format!("'{}': an einer Pause steht nur eine Fermate (-fermata)", text)));
    }
    if finger.len() > e.koepfe.len() {
        return Err(r.fehler(&format!("'{}': {} Finger fuer {} Toene", text, finger.len(), e.koepfe.len())));
    }
    e.artikel = artikel;
    e.finger = finger;
    e.saiten = saiten;
    p.geaendert();
    Ok(())
}

fn note_get_marks(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    r.gib_text(&modell::marken_text(&p.stueck.stimmen[v][k]));
    Ok(())
}

fn add_slur(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, von, _) = element(r, p, 1)?;
    let (v2, bis, _) = element(r, p, 2)?;
    if v != v2 { return Err(r.fehler("ein Bogen bleibt in einer Stimme")); }
    p.stueck.bogen_hinzu(v, von, bis).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Legatoboegen wegnehmen, die an einem Element beginnen oder enden.
fn remove_slur(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    let gab = p.stueck.boegen_weg(v, k);
    p.geaendert();
    r.gib_bool(gab);
    Ok(())
}

fn note_set_tie(r: &mut Ruf) -> Result<(), Fehler> {
    let an = r.schalter(2)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    p.stueck.halten(v, k, an).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn note_get_tie(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    r.gib_bool(p.stueck.stimmen[v][k].koepfe.iter().any(|k| k.bogen));
    Ok(())
}

fn note_set_name(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(2)?.to_string();
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    p.stueck.namen_setzen(v, k, &text).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn note_get_name(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    r.gib_text(&p.stueck.namen_lesen(v, k));
    Ok(())
}

fn note_respell(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    p.stueck.anders_schreiben(v, k);
    p.geaendert();
    Ok(())
}

/// Die Strophe (Argument `i`, sonst die erste), ab 0.
fn strophe(r: &Ruf, i: usize) -> Result<u8, Fehler> {
    let n = r.ganz_oder(i, 1)?;
    if !(1..=modell::MAX_STROPHEN as i64).contains(&n) { return Err(r.fehler(&format!("verse {} -- erwartet 1 bis {}", n, modell::MAX_STROPHEN))); }
    Ok((n - 1) as u8)
}

fn note_set_grace(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(2)?.to_string();
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    p.stueck.vorschlaege_setzen(v, k, &text).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn note_get_grace(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    r.gib_text(&p.stueck.vorschlaege_lesen(v, k));
    Ok(())
}

fn note_set_lyric(r: &mut Ruf) -> Result<(), Fehler> {
    let (text, n) = (r.text(2)?.to_string(), strophe(r, 3)?);
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    p.stueck.silbe_setzen(v, k, n, &text).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn note_get_lyric(r: &mut Ruf) -> Result<(), Fehler> {
    let n = strophe(r, 2)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (v, k, _) = element(r, p, 1)?;
    let t = p.stueck.stimmen[v][k].silbe(n).map(|s| modell::silben_text(std::slice::from_ref(s))).unwrap_or_default();
    r.gib_text(&t);
    Ok(())
}

/// Liedtext für die nächsten Noten der aktuellen Stimme.
fn add_lyrics(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(1)?.to_string();
    let n = strophe(r, 2)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.lied_hinzu(n, &text);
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

/// Welche Angabe (title, subtitle, composer, lyricist, copyright, text) gemeint ist.
fn angabe(r: &Ruf, i: usize) -> Result<usize, Fehler> {
    let k = r.text(i)?;
    modell::ANGABEN.iter().position(|a| a.eq_ignore_ascii_case(k))
        .ok_or_else(|| r.fehler(&format!("field '{}' -- erwartet title, subtitle, composer, lyricist, copyright oder text", k)))
}

fn set_info(r: &mut Ruf) -> Result<(), Fehler> {
    let i = angabe(r, 1)?;
    let t = r.text(2)?.to_string();
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.angaben[i] = t;
    p.geaendert();
    Ok(())
}

fn get_info(r: &mut Ruf) -> Result<(), Fehler> {
    let i = angabe(r, 1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_text(&p.stueck.angaben[i]);
    Ok(())
}

/// Welche Angabe im Kopf (numbers, bars, paper …) gemeint ist.
fn option(r: &Ruf) -> Result<&'static str, Fehler> {
    let k = r.text(1)?;
    blatt::WAHLEN.iter().map(|w| w.0).find(|w| w.eq_ignore_ascii_case(k))
        .ok_or_else(|| r.fehler(&format!("name '{}' -- erwartet {}", k, blatt::WAHLEN.map(|w| w.0).join(", "))))
}

fn set_option(r: &mut Ruf) -> Result<(), Fehler> {
    let (k, v) = (option(r)?, r.text(2)?.to_string());
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.wahl_setzen(k, &v).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn get_option(r: &mut Ruf) -> Result<(), Fehler> {
    let k = option(r)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_text(&p.stueck.wahl(k));
    Ok(())
}

fn paper(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let b = p.stueck.blatt;
    zahlen(r, &[[b.papier.0, b.papier.1, b.rand, b.raum].map(|h| h as f64 / 100.0)])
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

/// In welchem Takt (ab 0) ein geschriebener Schlag liegt.
fn measure_at(r: &mut Ruf) -> Result<(), Fehler> {
    let t = modell::stelle(r.zahl(1)?.clamp(-1e9, 1e9));
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let a = p.stueck.taktanfaenge();
    r.gib_ganz(a[..a.len() - 1].partition_point(|&s| s <= t).max(1) as i64 - 1);
    Ok(())
}

/// Das System `n` (ab 1), ab 0.
fn system(r: &Ruf, p: &Partitur, n: i64) -> Result<usize, Fehler> {
    usize::try_from(n - 1).ok().filter(|s| *s < p.stueck.systeme())
        .ok_or_else(|| r.fehler(&format!("System {} -- erwartet 1 bis {}", n, p.stueck.systeme())))
}

/// Das System (Argument `i`, ab 1, sonst das erste) und der Schlag (Argument 1).
fn stelle(r: &Ruf, p: &Partitur, i: usize) -> Result<(usize, i64), Fehler> {
    let n = if r.anzahl() > i { r.ganz(i)? } else { 1 };
    let s = system(r, p, n)?;
    let (b, ppq) = (r.zahl(1)?, modell::PPQ as f64);
    let ende = p.stueck.laenge() as f64 / ppq;
    if !(0.0..=ende).contains(&b) { return Err(r.fehler(&format!("Schlag {} -- erwartet 0 bis {}", b, ende))); }
    Ok((s, modell::stelle(b)))
}

fn beat_set_marks(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(2)?.to_string();
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, pos) = stelle(r, p, 3)?;
    p.stueck.angaben_setzen(s, pos, &text).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn beat_get_marks(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, pos) = stelle(r, p, 2)?;
    r.gib_text(&p.stueck.angaben_an(s, pos));
    Ok(())
}

fn measure_start(r: &mut Ruf) -> Result<(), Fehler> {
    let m = r.ganz(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = p.stueck.taktstelle(m, "measure").map_err(|e| r.fehler(&e))?;
    r.gib_zahl(s as f64 / modell::PPQ as f64);
    Ok(())
}

fn measure_insert(r: &mut Ruf) -> Result<(), Fehler> {
    let (m, n) = (r.ganz(1)?, r.ganz_oder(2, 1)?);
    takte_aendern(r, |s| s.takte_einfuegen(m, n))
}

fn measure_delete(r: &mut Ruf) -> Result<(), Fehler> {
    let (m, n) = (r.ganz(1)?, r.ganz_oder(2, 1)?);
    takte_aendern(r, |s| s.takte_loeschen(m, n))
}

fn measure_copy(r: &mut Ruf) -> Result<(), Fehler> {
    let (m, ziel, n) = (r.ganz(1)?, r.ganz(2)?, r.ganz_oder(3, 1)?);
    takte_aendern(r, |s| s.takte_kopieren(m, ziel, n))
}

/// Den Stand merken, zu dem SCORE_UNDO zurueckgeht.
fn undo_push(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.merken();
    Ok(())
}

fn undo(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_bool(p.schritt(true));
    Ok(())
}

fn redo(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_bool(p.schritt(false));
    Ok(())
}

/// Ein Ausschnitt als Notentext.
fn copy(r: &mut Ruf) -> Result<(), Fehler> {
    let lang = Stueck::ticks(r.zahl(2)?).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, pos) = stelle(r, p, 3)?;
    let (n, da) = (if r.anzahl() > 4 { r.ganz(4)? } else { 1 }, p.stueck.systeme() - s);
    if n < 1 || n > da as i64 { return Err(r.fehler(&format!("staves {} -- erwartet 1 bis {}", n, da))); }
    let t = p.stueck.ausschnitte(s, n as usize, pos, pos + lang).map_err(|e| r.fehler(&e))?;
    r.gib_text(&t);
    Ok(())
}

/// Eine Stelle umformen: in der Tonart verschieben, spiegeln, rückwärts ...
fn transform(r: &mut Ruf) -> Result<(), Fehler> {
    let lang = Stueck::ticks(r.zahl(2)?).map_err(|e| r.fehler(&e))?;
    let form = umformen::Form::lesen(r.text(3)?).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, pos) = stelle(r, p, 4)?;
    let (n, da) = (if r.anzahl() > 5 { r.ganz(5)? } else { 1 }, p.stueck.systeme() - s);
    if n < 1 || n > da as i64 { return Err(r.fehler(&format!("staves {} -- erwartet 1 bis {}", n, da))); }
    let v = if r.anzahl() > 6 { r.ganz(6)? } else { 0 };
    if !(0..=modell::MAX_STIMMEN as i64).contains(&v) { return Err(r.fehler(&format!("voice {} -- erwartet 1 bis {}, 0: alle", v, modell::MAX_STIMMEN))); }
    let neu = p.stueck.umformen(s, n as usize, v as usize, pos, pos + lang, form).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    r.gib_zahl(neu as f64 / modell::PPQ as f64);
    Ok(())
}

/// Ab dem System (Argument `i`) so viele (Argument `i + 1`, sonst `vorgabe`),
/// samt der Länge der Stelle (Argument 2).
fn systeme_ab(r: &Ruf, p: &Partitur, i: usize, vorgabe: i64, mindestens: i64) -> Result<(usize, usize, i64, i64), Fehler> {
    let lang = Stueck::ticks(r.zahl(2)?).map_err(|e| r.fehler(&e))?;
    let (s, pos) = stelle(r, p, i)?;
    let (n, da) = (if r.anzahl() > i + 1 { r.ganz(i + 1)? } else { vorgabe }, (p.stueck.systeme() - s) as i64);
    if mindestens > da { return Err(r.fehler(&format!("staves {} -- ab System {} gibt es nur {}", n, s + 1, da))); }
    if n < mindestens || n > da { return Err(r.fehler(&format!("staves {} -- erwartet {} bis {}", n, mindestens, da))); }
    Ok((s, n as usize, pos, pos + lang))
}

/// Die Akkorde eines Systems auf mehrere verteilen.
fn explode(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, n, von, bis) = systeme_ab(r, p, 3, 2, 2)?;
    p.stueck.verteilen(s, n, von, bis).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Mehrere Systeme als Akkorde in eines.
fn reduce(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, n, von, bis) = systeme_ab(r, p, 3, 2, 1)?;
    let ziel = if r.anzahl() > 5 && r.ganz(5)? != 0 { system(r, p, r.ganz(5)?)? } else { s };
    p.stueck.zusammenziehen(s, n, ziel, von, bis).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Die Akkordsymbole als Noten in einem System.
fn accompany(r: &mut Ruf) -> Result<(), Fehler> {
    let art = if r.anzahl() > 4 { r.text(4)?.to_ascii_lowercase() } else { "hold".into() };
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let lang = Stueck::ticks(r.zahl(2)?).map_err(|e| r.fehler(&e))?;
    let (s, von) = stelle(r, p, 3)?;
    p.stueck.begleiten(s, von, von + lang, &art).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Eine zweite Stimme zur ersten eines Systems.
fn harmonize(r: &mut Ruf) -> Result<(), Fehler> {
    let wie = if r.anzahl() > 4 { r.text(4)?.to_string() } else { "thirds".into() };
    let (abstand, oben) = zweistimmig::art_lesen(&wie).map_err(|e| r.fehler(&e))?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let lang = Stueck::ticks(r.zahl(2)?).map_err(|e| r.fehler(&e))?;
    let (s, von) = stelle(r, p, 3)?;
    p.stueck.zweite_stimme(s, von, von + lang, abstand, oben).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Die Partitur als Klavierauszug, ein neues Stück.
fn piano_reduction(r: &mut Ruf) -> Result<(), Fehler> {
    let teilung = if r.anzahl() > 1 { r.ganz(1)? } else { 60 };
    if !(0..=127).contains(&teilung) { return Err(r.fehler(&format!("split {} -- erwartet einen MIDI-Ton 0 bis 127 (60 = c1)", teilung))); }
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let k = p.stueck.klavierauszug(teilung as i32).map_err(|e| r.fehler(&e))?;
    r.gib_handle(SCORE, Box::new(Partitur::neu(k)));
    Ok(())
}

/// Notentext an die Stelle dessen setzen, was dort steht.
fn paste(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(2)?.to_string();
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, pos) = stelle(r, p, 3)?;
    let lang = p.stueck.einsetzen(s, pos, &text).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    r.gib_zahl(lang as f64 / modell::PPQ as f64);
    Ok(())
}

/// Schlag, System, Ton unter einem Punkt des Satzes, und wo sein Kopf laege.
fn point(r: &mut Ruf) -> Result<(), Fehler> {
    let (x, y) = (r.zahl(1)?, r.zahl(2)?);
    let raster = if r.anzahl() > 3 { r.zahl(3)? } else { 1.0 };
    if !(0.0625..=64.0).contains(&raster) { return Err(r.fehler(&format!("grid {} -- erwartet 0.0625 bis 64 Viertel", raster))); }
    let p: &mut Partitur = r.handle(0, SCORE)?;
    gesetzt(r, p)?;
    let o = p.satz.as_ref().and_then(|s| p.stueck.ort(s, x, y, raster));
    let aus: Vec<[f64; 5]> = o.map(|o| [o.pos as f64 / modell::PPQ as f64, (o.system + 1) as f64, o.ton.midi() as f64, o.x, o.y]).into_iter().collect();
    zahlen(r, &aus)
}

/// Wo ein geschriebener Schlag im Satz liegt.
fn beat_rect(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, pos) = stelle(r, p, 2)?;
    let k = gesetzt(r, p)?.schlag_rechteck(pos as f64 / modell::PPQ as f64, s);
    zahlen(r, &k.into_iter().collect::<Vec<_>>())
}

/// Wann ein geschriebener Schlag zum ersten Mal erklingt.
fn beat_played(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (_, pos) = stelle(r, p, 9)?;
    r.gib_zahl(p.stueck.gespielt_ab(pos).map(|t| t as f64 / modell::PPQ as f64).unwrap_or(-1.0));
    Ok(())
}

/// Die Tonart an einem geschriebenen Schlag.
fn beat_key(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let (s, pos) = stelle(r, p, 2)?;
    r.gib_ganz(p.stueck.tonart_in(s, pos) as i64);
    Ok(())
}

/// Ein MIDI-Ton, wie ihn der Notentext schreibt.
fn pitch_name(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let m = r.ganz(1)?;
    let n = if r.anzahl() > 3 { r.ganz(3)? } else { 1 };
    let s = system(r, p, n)?;
    if !(0..=127).contains(&m) { return Err(r.fehler(&format!("Ton {} -- erwartet MIDI 0 bis 127", m))); }
    let pos = if r.anzahl() > 2 { r.zahl(2)? } else { 0.0 };
    r.gib_text(&p.stueck.schreibweise_an(m as i32, s, modell::stelle(pos)).text());
    Ok(())
}

/// Die Toene eines Akkordsymbols.
fn chord_pitches(r: &mut Ruf) -> Result<(), Fehler> {
    let t = r.text(0)?;
    let k = harmonie::klang(t).ok_or_else(|| r.fehler(&format!("unbekannter Akkord \"{}\"", t)))?;
    let w: Vec<Wert> = k.into_iter().map(|t| Wert::Ganz(t as i64)).collect();
    r.gib_feld(typ::INTEGER, &w)
}

/// Wie der Akkord aus diesen Toenen heisst.
fn chord_name(r: &mut Ruf) -> Result<(), Fehler> {
    let midi = toene(r, 1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_text(&harmonie::name(&p.stueck, &midi, p.stueck.tonart).unwrap_or_default());
    Ok(())
}

/// Akkordsymbole zu den Noten.
fn find_chords(r: &mut Ruf) -> Result<(), Fehler> {
    let n = if r.anzahl() > 1 { r.ganz(1)? } else { 1 };
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = system(r, p, n)?;
    let n = p.stueck.akkorde_finden(s);
    p.geaendert();
    r.gib_ganz(n as i64);
    Ok(())
}

/// Wie die Akkordsymbole klingen.
fn chord_events(r: &mut Ruf) -> Result<(), Fehler> {
    let art = if r.anzahl() > 1 { r.text(1)?.to_ascii_lowercase() } else { "hold".into() };
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let e = p.stueck.begleitung(&art).map_err(|e| r.fehler(&e))?;
    zahlen(r, &e)
}

/// Die Schlaege des Metronoms: je zwei Zahlen (Schlag, 1 am Taktanfang).
fn clicks(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    zahlen(r, &p.stueck.schlaege())
}

/// Zu welcher Note jeder gespielte Ton gehoert.
fn abgleich(r: &mut Ruf, versatz: bool) -> Result<(), Fehler> {
    let noten = noten_feld(r, 1)?;
    let spanne = if r.anzahl() > 2 { r.zahl(2)? } else { 0.25 };
    if !(0.0..=100.0).contains(&spanne) { return Err(r.fehler(&format!("tolerance {} -- erwartet 0 bis 100 Viertel", spanne))); }
    // (0: alle Systeme)
    let staff = if r.anzahl() > 3 { r.ganz(3)? } else { 0 };
    let zahl = if r.anzahl() > 4 { r.ganz(4)? } else { 1 };
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let da = p.stueck.systeme() as i64;
    if staff < 0 || staff > da { return Err(r.fehler(&format!("staff {} -- erwartet 0 (alle) bis {}", staff, da))); }
    if zahl < 1 || (staff > 0 && staff + zahl - 1 > da) { return Err(r.fehler(&format!("staves {} -- ab System {} gibt es {}", zahl, staff.max(1), da - staff.max(1) + 1))); }
    let systeme = if staff == 0 { 0..da as usize } else { staff as usize - 1..(staff + zahl) as usize - 1 };
    let z = p.stueck.zuordnen(&noten, spanne, systeme);
    if versatz { return zahlen(r, &z.iter().map(|z| z.map_or([0.0; 2], |z| z.1)).collect::<Vec<_>>()); }
    let w: Vec<Wert> = z.iter().map(|z| Wert::Ganz(z.map_or(-1, |z| z.0 as i64))).collect();
    r.gib_feld(typ::INTEGER, &w)
}
fn match_notes(r: &mut Ruf) -> Result<(), Fehler> { abgleich(r, false) }
fn match_offsets(r: &mut Ruf) -> Result<(), Fehler> { abgleich(r, true) }

fn takte_aendern(r: &mut Ruf, was: impl FnOnce(&mut Stueck) -> Result<(), String>) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    was(&mut p.stueck).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Die gespielte Laenge (mit Wiederholungen) in Vierteln.
fn beats(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_zahl(p.stueck.spiel_laenge() as f64 / modell::PPQ as f64);
    Ok(())
}

fn transpose(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.transponieren(n).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

/// Ob die Partitur steht, wie ihre Spieler sie lesen (`written=on`).
fn is_written(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_bool(p.stueck.geschrieben);
    Ok(())
}

fn set_written(r: &mut Ruf) -> Result<(), Fehler> {
    let an = r.schalter(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.stueck.umschreiben(an).map_err(|e| r.fehler(&e))?;
    p.geaendert();
    Ok(())
}

fn tempo(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_zahl(p.stueck.tempo.viertel());
    Ok(())
}

/// Die Tempi über die gespielte Zeit: je zwei Zahlen (Schlag, Tempo).
fn tempos(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let z: Vec<[f64; 2]> = p.stueck.tempi().iter().map(|t| [t.0 as f64 / modell::PPQ as f64, t.1]).collect();
    zahlen(r, &z)
}

/// Welcher gespielte Schlag nach so vielen Sekunden erklingt.
fn beat_at(r: &mut Ruf) -> Result<(), Fehler> {
    let s = r.zahl(1)?;
    if !s.is_finite() { return Err(r.fehler(&format!("seconds {} -- erwartet eine Zahl", s))); }
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_zahl(p.stueck.schlag_bei(s));
    Ok(())
}

/// Wann ein gespielter Schlag erklingt, in Sekunden (mit Tempowechseln).
fn seconds(r: &mut Ruf) -> Result<(), Fehler> {
    let b = r.zahl(1)?;
    if !b.is_finite() { return Err(r.fehler(&format!("beat {} -- erwartet eine Zahl", b))); }
    let p: &mut Partitur = r.handle(0, SCORE)?;
    r.gib_zahl(p.stueck.sekunden(b));
    Ok(())
}

fn layout(r: &mut Ruf) -> Result<(), Fehler> {
    let b = r.zahl(1)?;
    if !(10.0..=10_000.0).contains(&b) {
        return Err(r.fehler(&format!("width {} -- erwartet 10 bis 10000 Linienabstaende", b)));
    }
    let seite = if r.anzahl() > 2 { r.zahl(2)? } else { 0.0 };
    if seite != 0.0 && !(10.0..=100_000.0).contains(&seite) {
        return Err(r.fehler(&format!("page_height {} -- erwartet 0 (keine Seiten) oder 10 bis 100000 Linienabstaende", seite)));
    }
    let p: &mut Partitur = r.handle(0, SCORE)?;
    p.breite = Some(b);
    p.seite = seite;
    let s = satz::setzen_seiten(&p.stueck, b, seite);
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
        p.satz = Some(satz::setzen_seiten(&p.stueck, b, p.seite));
    }
    Ok(p.satz.as_ref().unwrap())
}

fn zahlen<const N: usize>(r: &Ruf, saetze: &[[f64; N]]) -> Result<(), Fehler> {
    let w: Vec<Wert> = saetze.iter().flat_map(|s| s.iter().map(|&x| Wert::Zahl(x))).collect();
    r.gib_feld(typ::FLOAT, &w)
}

fn page_count(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = gesetzt(r, p)?;
    r.gib_ganz(s.seiten as i64);
    Ok(())
}

fn glyphs(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = gesetzt(r, p)?;
    zahlen(r, &s.glyphen)
}

fn words(r: &mut Ruf) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let s = gesetzt(r, p)?;
    let w: Vec<Wert> = s.woerter.iter().cloned().map(Wert::Text).collect();
    r.gib_feld(typ::STRING, &w)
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

/// Zu welchem Element jedes Zeichen, jede Linie, jedes Dreieck gehoert.
fn nummern(r: &mut Ruf, art: usize) -> Result<(), Fehler> {
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let w: Vec<Wert> = gesetzt(r, p)?.von[art].iter().map(|&n| Wert::Ganz(n)).collect();
    r.gib_feld(typ::INTEGER, &w)
}
fn glyph_notes(r: &mut Ruf) -> Result<(), Fehler> { nummern(r, 0) }
fn line_notes(r: &mut Ruf) -> Result<(), Fehler> { nummern(r, 1) }
fn shape_notes(r: &mut Ruf) -> Result<(), Fehler> { nummern(r, 2) }

/// Was an einem gespielten Schlag klingt.
fn notes_playing(r: &mut Ruf) -> Result<(), Fehler> {
    let beat = r.zahl(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let t = (beat * modell::PPQ as f64).round() as i64;
    let da = beat >= 0.0 && t < p.stueck.spiel_laenge();
    let w: Vec<Wert> = if da { p.stueck.klingend(p.stueck.geschrieben_an(t)) } else { vec![] }.into_iter().map(|n| Wert::Ganz(n as i64)).collect();
    r.gib_feld(typ::INTEGER, &w)
}

/// Der Umriss eines Musikzeichens als ein Vieleck (x, y, x, y ...).
fn glyph_outline(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz(0)?;
    let u = u32::try_from(n).ok().and_then(umriss::umriss)
        .ok_or_else(|| r.fehler(&format!("Zeichen {} gibt es in Noto Music nicht", n)))?;
    zahlen(r, &u)
}

/// Der Spielkopf bei einem gespielten Schlag (wie SCORE_EVENTS zaehlt).
fn cursor(r: &mut Ruf) -> Result<(), Fehler> {
    let beat = r.zahl(1)?;
    let p: &mut Partitur = r.handle(0, SCORE)?;
    let ppq = modell::PPQ as f64;
    let geschrieben = if beat <= 0.0 { beat } else {
        let t = (beat * ppq).floor() as i64;
        (p.stueck.geschrieben_an(t) as f64 + (beat * ppq - t as f64)) / ppq
    };
    let s = gesetzt(r, p)?;
    zahlen(r, &[s.cursor(geschrieben)])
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
        befehl!("SCORE_FROM_NOTES", "SCORE_FROM_NOTES(notes: ARRAY OF FLOAT, options: STRING = \"\") AS SCORE", from_notes),
        befehl!("SCORE_PARTS", "SCORE_PARTS(path: STRING) AS ARRAY OF STRING", parts),
        befehl!("SCORE_PART_COUNT", "SCORE_PART_COUNT(score: SCORE) AS INTEGER", part_count),
        befehl!("SCORE_PART_NAME$", "SCORE_PART_NAME$(score: SCORE, part: INTEGER) AS STRING", part_name),
        befehl!("SCORE_PART_PROGRAM", "SCORE_PART_PROGRAM(score: SCORE, part: INTEGER) AS INTEGER", part_program),
        befehl!("SCORE_PART_STAFF", "SCORE_PART_STAFF(score: SCORE, part: INTEGER) AS INTEGER", part_staff),
        befehl!("SCORE_PART_ABBR$", "SCORE_PART_ABBR$(score: SCORE, part: INTEGER) AS STRING", part_abbr),
        befehl!("SCORE_PART_ADD", "SCORE_PART_ADD(score: SCORE, text: STRING, part: INTEGER = -1) AS INTEGER", part_add),
        befehl!("SCORE_PART_DELETE", "SCORE_PART_DELETE(score: SCORE, part: INTEGER)", part_delete),
        befehl!("SCORE_PART_MOVE", "SCORE_PART_MOVE(score: SCORE, part: INTEGER, target: INTEGER)", part_move),
        befehl!("SCORE_PART_SET_NAME", "SCORE_PART_SET_NAME(score: SCORE, part: INTEGER, name: STRING, abbr: STRING = \"\")", part_set_name),
        befehl!("SCORE_PART_SET_PROGRAM", "SCORE_PART_SET_PROGRAM(score: SCORE, part: INTEGER, program: INTEGER)", part_set_program),
        befehl!("SCORE_PART_VOLUME", "SCORE_PART_VOLUME(score: SCORE, part: INTEGER) AS INTEGER", part_volume),
        befehl!("SCORE_PART_SET_VOLUME", "SCORE_PART_SET_VOLUME(score: SCORE, part: INTEGER, volume: INTEGER)", part_set_volume),
        befehl!("SCORE_PART_PAN", "SCORE_PART_PAN(score: SCORE, part: INTEGER) AS INTEGER", part_pan),
        befehl!("SCORE_PART_SET_PAN", "SCORE_PART_SET_PAN(score: SCORE, part: INTEGER, pan: INTEGER)", part_set_pan),
        befehl!("SCORE_PART_RANGE$", "SCORE_PART_RANGE$(score: SCORE, part: INTEGER) AS STRING", part_range),
        befehl!("SCORE_PART_SET_RANGE", "SCORE_PART_SET_RANGE(score: SCORE, part: INTEGER, range: STRING = \"\")", part_set_range),
        befehl!("SCORE_CHECK", "SCORE_CHECK(score: SCORE, rules: STRING = \"range fifths octaves\") AS ARRAY OF FLOAT", check),
        befehl!("SCORE_FIND", "SCORE_FIND(score: SCORE, notes: STRING, mode: STRING = \"pitches\") AS ARRAY OF FLOAT", find),
        befehl!("SCORE_PART_EXTRACT", "SCORE_PART_EXTRACT(score: SCORE, part: INTEGER) AS SCORE", part_extract),
        befehl!("SCORE_SAVE", "SCORE_SAVE(score: SCORE, path: STRING)", save),
        befehl!("SCORE_SVG$", "SCORE_SVG$(score: SCORE, page: INTEGER = -1) AS STRING", svg_text),
        befehl!("SCORE_ABC$", "SCORE_ABC$(score: SCORE) AS STRING", abc_text),
        befehl!("SCORE_MUSICXML$", "SCORE_MUSICXML$(score: SCORE) AS STRING", musicxml_text),
        befehl!("SCORE_ADD", "SCORE_ADD(score: SCORE, text: STRING)", add),
        befehl!("SCORE_ADD_NOTE", "SCORE_ADD_NOTE(score: SCORE, pitch: INTEGER, beats: FLOAT, tie: BOOLEAN = FALSE)", add_note),
        befehl!("SCORE_ADD_CHORD", "SCORE_ADD_CHORD(score: SCORE, pitches: ARRAY OF INTEGER, beats: FLOAT, tie: BOOLEAN = FALSE)", add_chord),
        befehl!("SCORE_SET_VOICE", "SCORE_SET_VOICE(score: SCORE, voice: INTEGER)", voice),
        befehl!("SCORE_VOICE", "SCORE_VOICE(score: SCORE, voice: INTEGER)", voice),
        befehl!("SCORE_VOICE_COUNT", "SCORE_VOICE_COUNT(score: SCORE) AS INTEGER", voices),
        befehl!("SCORE_VOICES", "SCORE_VOICES(score: SCORE) AS INTEGER", voices),
        befehl!("SCORE_SET_STAFF", "SCORE_SET_STAFF(score: SCORE, staff: INTEGER)", staff),
        befehl!("SCORE_STAFF_COUNT", "SCORE_STAFF_COUNT(score: SCORE) AS INTEGER", staves),
        befehl!("SCORE_STAFF_CLEF$", "SCORE_STAFF_CLEF$(score: SCORE, staff: INTEGER) AS STRING", staff_clef),
        befehl!("SCORE_ADD_REST", "SCORE_ADD_REST(score: SCORE, beats: FLOAT)", add_rest),
        befehl!("SCORE_ADD_LYRICS", "SCORE_ADD_LYRICS(score: SCORE, text: STRING, verse: INTEGER = 1)", add_lyrics),
        befehl!("SCORE_TEXT$", "SCORE_TEXT$(score: SCORE) AS STRING", text),
        befehl!("SCORE_SET_INFO", "SCORE_SET_INFO(score: SCORE, field: STRING, text: STRING)", set_info),
        befehl!("SCORE_GET_INFO$", "SCORE_GET_INFO$(score: SCORE, field: STRING) AS STRING", get_info),
        befehl!("SCORE_SET_OPTION", "SCORE_SET_OPTION(score: SCORE, name: STRING, value: STRING)", set_option),
        befehl!("SCORE_GET_OPTION$", "SCORE_GET_OPTION$(score: SCORE, name: STRING) AS STRING", get_option),
        befehl!("SCORE_PAPER", "SCORE_PAPER(score: SCORE) AS ARRAY OF FLOAT", paper),
        befehl!("SCORE_COUNT", "SCORE_COUNT(score: SCORE) AS INTEGER", count),
        befehl!("SCORE_MEASURES", "SCORE_MEASURES(score: SCORE) AS INTEGER", measures),
        befehl!("SCORE_MEASURE_AT", "SCORE_MEASURE_AT(score: SCORE, beat: FLOAT) AS INTEGER", measure_at),
        befehl!("SCORE_MEASURE_START", "SCORE_MEASURE_START(score: SCORE, measure: INTEGER) AS FLOAT", measure_start),
        befehl!("SCORE_BEAT_SET_MARKS", "SCORE_BEAT_SET_MARKS(score: SCORE, beat: FLOAT, marks: STRING, staff: INTEGER = 1)", beat_set_marks),
        befehl!("SCORE_BEAT_GET_MARKS$", "SCORE_BEAT_GET_MARKS$(score: SCORE, beat: FLOAT, staff: INTEGER = 1) AS STRING", beat_get_marks),
        befehl!("SCORE_MEASURE_INSERT", "SCORE_MEASURE_INSERT(score: SCORE, measure: INTEGER, count: INTEGER = 1)", measure_insert),
        befehl!("SCORE_MEASURE_DELETE", "SCORE_MEASURE_DELETE(score: SCORE, measure: INTEGER, count: INTEGER = 1)", measure_delete),
        befehl!("SCORE_MEASURE_COPY", "SCORE_MEASURE_COPY(score: SCORE, measure: INTEGER, target: INTEGER, count: INTEGER = 1)", measure_copy),
        befehl!("SCORE_BEATS", "SCORE_BEATS(score: SCORE) AS FLOAT", beats),
        befehl!("SCORE_TRANSPOSE", "SCORE_TRANSPOSE(score: SCORE, semitones: INTEGER)", transpose),
        befehl!("SCORE_IS_WRITTEN", "SCORE_IS_WRITTEN(score: SCORE) AS BOOLEAN", is_written),
        befehl!("SCORE_SET_WRITTEN", "SCORE_SET_WRITTEN(score: SCORE, written: BOOLEAN)", set_written),
        befehl!("SCORE_TEMPO", "SCORE_TEMPO(score: SCORE) AS FLOAT", tempo),
        befehl!("SCORE_TEMPOS", "SCORE_TEMPOS(score: SCORE) AS ARRAY OF FLOAT", tempos),
        befehl!("SCORE_SECONDS", "SCORE_SECONDS(score: SCORE, beat: FLOAT) AS FLOAT", seconds),
        befehl!("SCORE_BEAT_AT", "SCORE_BEAT_AT(score: SCORE, seconds: FLOAT) AS FLOAT", beat_at),
        befehl!("SCORE_LAYOUT", "SCORE_LAYOUT(score: SCORE, width: FLOAT, page_height: FLOAT = 0) AS FLOAT", layout),
        befehl!("SCORE_PAGE_COUNT", "SCORE_PAGE_COUNT(score: SCORE) AS INTEGER", page_count),
        befehl!("SCORE_GLYPHS", "SCORE_GLYPHS(score: SCORE) AS ARRAY OF FLOAT", glyphs),
        befehl!("SCORE_WORDS", "SCORE_WORDS(score: SCORE) AS ARRAY OF STRING", words),
        befehl!("SCORE_LINES", "SCORE_LINES(score: SCORE) AS ARRAY OF FLOAT", lines),
        befehl!("SCORE_SHAPES", "SCORE_SHAPES(score: SCORE) AS ARRAY OF FLOAT", shapes),
        befehl!("SCORE_CURSOR", "SCORE_CURSOR(score: SCORE, beat: FLOAT) AS ARRAY OF FLOAT", cursor),
        befehl!("SCORE_GLYPH_OUTLINE", "SCORE_GLYPH_OUTLINE(code: INTEGER) AS ARRAY OF FLOAT", glyph_outline),
        befehl!("SCORE_EVENTS", "SCORE_EVENTS(score: SCORE) AS ARRAY OF FLOAT", events),
        befehl!("SCORE_UNDO_PUSH", "SCORE_UNDO_PUSH(score: SCORE)", undo_push),
        befehl!("SCORE_UNDO", "SCORE_UNDO(score: SCORE) AS BOOLEAN", undo),
        befehl!("SCORE_REDO", "SCORE_REDO(score: SCORE) AS BOOLEAN", redo),
        befehl!("SCORE_COPY$", "SCORE_COPY$(score: SCORE, beat: FLOAT, beats: FLOAT, staff: INTEGER = 1, staves: INTEGER = 1) AS STRING", copy),
        befehl!("SCORE_TRANSFORM", "SCORE_TRANSFORM(score: SCORE, beat: FLOAT, beats: FLOAT, how: STRING, staff: INTEGER = 1, staves: INTEGER = 1, voice: INTEGER = 0) AS FLOAT", transform),
        befehl!("SCORE_PASTE", "SCORE_PASTE(score: SCORE, beat: FLOAT, text: STRING, staff: INTEGER = 1) AS FLOAT", paste),
        befehl!("SCORE_EXPLODE", "SCORE_EXPLODE(score: SCORE, beat: FLOAT, beats: FLOAT, staff: INTEGER = 1, staves: INTEGER = 2)", explode),
        befehl!("SCORE_REDUCE", "SCORE_REDUCE(score: SCORE, beat: FLOAT, beats: FLOAT, staff: INTEGER = 1, staves: INTEGER = 2, target: INTEGER = 0)", reduce),
        befehl!("SCORE_PIANO_REDUCTION", "SCORE_PIANO_REDUCTION(score: SCORE, split: INTEGER = 60) AS SCORE", piano_reduction),
        befehl!("SCORE_ACCOMPANY", "SCORE_ACCOMPANY(score: SCORE, beat: FLOAT, beats: FLOAT, staff: INTEGER = 1, style: STRING = \"hold\")", accompany),
        befehl!("SCORE_HARMONIZE", "SCORE_HARMONIZE(score: SCORE, beat: FLOAT, beats: FLOAT, staff: INTEGER = 1, how: STRING = \"thirds\")", harmonize),
        befehl!("SCORE_BEAT_RECT", "SCORE_BEAT_RECT(score: SCORE, beat: FLOAT, staff: INTEGER = 1) AS ARRAY OF FLOAT", beat_rect),
        befehl!("SCORE_BEAT_KEY", "SCORE_BEAT_KEY(score: SCORE, beat: FLOAT, staff: INTEGER = 1) AS INTEGER", beat_key),
        befehl!("SCORE_BEAT_PLAYED", "SCORE_BEAT_PLAYED(score: SCORE, beat: FLOAT) AS FLOAT", beat_played),
        befehl!("SCORE_POINT", "SCORE_POINT(score: SCORE, x: FLOAT, y: FLOAT, grid: FLOAT = 1) AS ARRAY OF FLOAT", point),
        befehl!("SCORE_PITCH_NAME$", "SCORE_PITCH_NAME$(score: SCORE, pitch: INTEGER, beat: FLOAT = 0, staff: INTEGER = 1) AS STRING", pitch_name),
        befehl!("SCORE_CHORD_PITCHES", "SCORE_CHORD_PITCHES(chord: STRING) AS ARRAY OF INTEGER", chord_pitches),
        befehl!("SCORE_CHORD_NAME$", "SCORE_CHORD_NAME$(score: SCORE, pitches: ARRAY OF INTEGER) AS STRING", chord_name),
        befehl!("SCORE_FIND_CHORDS", "SCORE_FIND_CHORDS(score: SCORE, staff: INTEGER = 1) AS INTEGER", find_chords),
        befehl!("SCORE_CHORD_EVENTS", "SCORE_CHORD_EVENTS(score: SCORE, style: STRING = \"hold\") AS ARRAY OF FLOAT", chord_events),
        befehl!("SCORE_CLICKS", "SCORE_CLICKS(score: SCORE) AS ARRAY OF FLOAT", clicks),
        befehl!("SCORE_MATCH", "SCORE_MATCH(score: SCORE, notes: ARRAY OF FLOAT, tolerance: FLOAT = 0.25, staff: INTEGER = 0, staves: INTEGER = 1) AS ARRAY OF INTEGER", match_notes),
        befehl!("SCORE_MATCH_OFFSETS", "SCORE_MATCH_OFFSETS(score: SCORE, notes: ARRAY OF FLOAT, tolerance: FLOAT = 0.25, staff: INTEGER = 0, staves: INTEGER = 1) AS ARRAY OF FLOAT", match_offsets),
        befehl!("SCORE_GLYPH_NOTES", "SCORE_GLYPH_NOTES(score: SCORE) AS ARRAY OF INTEGER", glyph_notes),
        befehl!("SCORE_LINE_NOTES", "SCORE_LINE_NOTES(score: SCORE) AS ARRAY OF INTEGER", line_notes),
        befehl!("SCORE_SHAPE_NOTES", "SCORE_SHAPE_NOTES(score: SCORE) AS ARRAY OF INTEGER", shape_notes),
        befehl!("SCORE_NOTES_PLAYING", "SCORE_NOTES_PLAYING(score: SCORE, beat: FLOAT) AS ARRAY OF INTEGER", notes_playing),
        befehl!("SCORE_NOTE_AT", "SCORE_NOTE_AT(score: SCORE, x: FLOAT, y: FLOAT) AS INTEGER", note_at),
        befehl!("SCORE_MARKS", "SCORE_MARKS(score: SCORE) AS ARRAY OF FLOAT", marks),
        befehl!("SCORE_MARK_AT", "SCORE_MARK_AT(score: SCORE, x: FLOAT, y: FLOAT) AS INTEGER", mark_at),
        befehl!("SCORE_MARK_GET_TEXT$", "SCORE_MARK_GET_TEXT$(score: SCORE, idx: INTEGER) AS STRING", mark_get_text),
        befehl!("SCORE_MARK_SET_TEXT", "SCORE_MARK_SET_TEXT(score: SCORE, idx: INTEGER, text: STRING) AS INTEGER", mark_set_text),
        befehl!("SCORE_MARK_MOVE", "SCORE_MARK_MOVE(score: SCORE, idx: INTEGER, beat: FLOAT, staff: INTEGER = 0, end: FLOAT = -1) AS INTEGER", mark_move),
        befehl!("SCORE_NOTES", "SCORE_NOTES(score: SCORE) AS ARRAY OF FLOAT", notes),
        befehl!("SCORE_NOTE_START", "SCORE_NOTE_START(score: SCORE, idx: INTEGER) AS FLOAT", note_start),
        befehl!("SCORE_NOTE_BEATS", "SCORE_NOTE_BEATS(score: SCORE, idx: INTEGER) AS FLOAT", note_beats),
        befehl!("SCORE_NOTE_PITCHES", "SCORE_NOTE_PITCHES(score: SCORE, idx: INTEGER) AS ARRAY OF INTEGER", note_pitches),
        befehl!("SCORE_NOTE_VOICE", "SCORE_NOTE_VOICE(score: SCORE, idx: INTEGER) AS INTEGER", note_voice),
        befehl!("SCORE_NOTE_STAFF", "SCORE_NOTE_STAFF(score: SCORE, idx: INTEGER) AS INTEGER", note_staff),
        befehl!("SCORE_NOTE_RECT", "SCORE_NOTE_RECT(score: SCORE, idx: INTEGER) AS ARRAY OF FLOAT", note_rect),
        befehl!("SCORE_NOTE_SET_PITCHES", "SCORE_NOTE_SET_PITCHES(score: SCORE, idx: INTEGER, pitches: ARRAY OF INTEGER)", note_set_pitches),
        befehl!("SCORE_NOTE_SET_BEATS", "SCORE_NOTE_SET_BEATS(score: SCORE, idx: INTEGER, beats: FLOAT)", note_set_beats),
        befehl!("SCORE_NOTE_INSERT", "SCORE_NOTE_INSERT(score: SCORE, idx: INTEGER, pitches: ARRAY OF INTEGER, beats: FLOAT)", note_insert),
        befehl!("SCORE_NOTE_DELETE", "SCORE_NOTE_DELETE(score: SCORE, idx: INTEGER)", note_delete),
        befehl!("SCORE_NOTE_SET_MARKS", "SCORE_NOTE_SET_MARKS(score: SCORE, idx: INTEGER, marks: STRING)", note_set_marks),
        befehl!("SCORE_NOTE_GET_MARKS$", "SCORE_NOTE_GET_MARKS$(score: SCORE, idx: INTEGER) AS STRING", note_get_marks),
        befehl!("SCORE_ADD_SLUR", "SCORE_ADD_SLUR(score: SCORE, from_idx: INTEGER, to_idx: INTEGER)", add_slur),
        befehl!("SCORE_REMOVE_SLUR", "SCORE_REMOVE_SLUR(score: SCORE, idx: INTEGER) AS BOOLEAN", remove_slur),
        befehl!("SCORE_NOTE_SET_TIE", "SCORE_NOTE_SET_TIE(score: SCORE, idx: INTEGER, tie: BOOLEAN)", note_set_tie),
        befehl!("SCORE_NOTE_GET_TIE", "SCORE_NOTE_GET_TIE(score: SCORE, idx: INTEGER) AS BOOLEAN", note_get_tie),
        befehl!("SCORE_NOTE_SET_NAME", "SCORE_NOTE_SET_NAME(score: SCORE, idx: INTEGER, name: STRING)", note_set_name),
        befehl!("SCORE_NOTE_GET_NAME$", "SCORE_NOTE_GET_NAME$(score: SCORE, idx: INTEGER) AS STRING", note_get_name),
        befehl!("SCORE_NOTE_RESPELL", "SCORE_NOTE_RESPELL(score: SCORE, idx: INTEGER)", note_respell),
        befehl!("SCORE_NOTE_SET_GRACE", "SCORE_NOTE_SET_GRACE(score: SCORE, idx: INTEGER, text: STRING)", note_set_grace),
        befehl!("SCORE_NOTE_GET_GRACE$", "SCORE_NOTE_GET_GRACE$(score: SCORE, idx: INTEGER) AS STRING", note_get_grace),
        befehl!("SCORE_NOTE_SET_LYRIC", "SCORE_NOTE_SET_LYRIC(score: SCORE, idx: INTEGER, text: STRING, verse: INTEGER = 1)", note_set_lyric),
        befehl!("SCORE_NOTE_GET_LYRIC$", "SCORE_NOTE_GET_LYRIC$(score: SCORE, idx: INTEGER, verse: INTEGER = 1) AS STRING", note_get_lyric),
        befehl!("SCORE_FREE", "SCORE_FREE(score: SCORE)", free),
    ],
    arten: [art!("SCORE", "SCORE_FREE", Partitur)],
    abi: 2);

doku!(
    befehle: [
        ("SCORE_NEW", "ein Stueck aus Notentext (time=3/4 key=G title=\"...\" lyrics=\"Al-le ...\" c4/4-. <d f a>/8( {3 e/8 f g)} |: voice=2 staff=2 ...) oder MusicXML", "a piece from note text (time=3/4 key=G title=\"...\" lyrics=\"Al-le ...\" c4/4-. <d f a>/8( {3 e/8 f g)} |: voice=2 staff=2 ...) or MusicXML"),
        ("SCORE_LOAD", "ein Stueck aus einer Datei: Notentext, ABC, MusicXML (.musicxml, .xml, .mxl) oder MIDI (.mid); part waehlt den Teil, -1 nimmt alle untereinander", "a piece from a file: note text, ABC, MusicXML (.musicxml, .xml, .mxl) or MIDI (.mid); part picks the part, -1 takes all of them"),
        ("SCORE_PART_COUNT", "Zahl der Instrumente (im Notentext part=\"...\" an ihrem ersten System)", "number of instruments (part=\"...\" at their first staff in note text)"),
        ("SCORE_PART_NAME$", "der Name eines Instruments (ab 0)", "the name of an instrument (from 0)"),
        ("SCORE_PART_PROGRAM", "der Klang eines Instruments nach General MIDI, 1 bis 128 (im Notentext program=41; ohne: 1, Klavier)", "the sound of an instrument in General MIDI, 1 to 128 (program=41 in note text; without: 1, a piano)"),
        ("SCORE_PART_STAFF", "das erste System eines Instruments (ab 1)", "the first staff of an instrument (from 1)"),
        ("SCORE_PART_ABBR$", "die Abkuerzung eines Instruments vor den weiteren Zeilen", "the abbreviation of an instrument before the further lines"),
        ("SCORE_PART_ADD", "ein Instrument dazu, aus Notentext (part=\"Bass\" clef=bass program=34), vor part oder unten; ohne Noten schweigt es", "add an instrument from note text (part=\"Bass\" clef=bass program=34), before part or at the bottom; without notes it rests"),
        ("SCORE_PART_DELETE", "ein Instrument mit seinen Noten wegnehmen", "take away an instrument with its notes"),
        ("SCORE_PART_MOVE", "ein Instrument an eine andere Stelle ruecken; Tempo und Takte bleiben oben", "move an instrument to another place; tempo and measures stay on top"),
        ("SCORE_PART_SET_NAME", "ein Instrument umbenennen; abbr steht vor den weiteren Zeilen", "rename an instrument; abbr stands before the further lines"),
        ("SCORE_PART_SET_PROGRAM", "der Klang eines Instruments nach General MIDI, 1 bis 128 (Violine: 41)", "the sound of an instrument in General MIDI, 1 to 128 (violin: 41)"),
        ("SCORE_PART_VOLUME", "wie laut ein Instrument klingt, 0 bis 100 Prozent (im Notentext volume=80; ohne: 100) -- das Programm mischt damit", "how loud an instrument sounds, 0 to 100 percent (volume=80 in note text; without: 100) -- the program mixes with it"),
        ("SCORE_PART_SET_VOLUME", "die Lautstaerke eines Instruments, 0 bis 100 Prozent", "the volume of an instrument, 0 to 100 percent"),
        ("SCORE_PART_PAN", "wo ein Instrument steht, -100 (links) bis 100 (rechts) (im Notentext pan=-30; ohne: 0, die Mitte)", "where an instrument stands, -100 (left) to 100 (right) (pan=-30 in note text; without: 0, the centre)"),
        ("SCORE_PART_SET_PAN", "den Platz eines Instruments setzen, -100 (links) bis 100 (rechts)", "set the place of an instrument, -100 (left) to 100 (right)"),
        ("SCORE_PART_RANGE$", "der klingende Umfang eines Instruments wie im Notentext (range=c4-a5); ohne Angabe nach seinem Klang, leer beim Schlagzeug und bei einem Klang, den das Modul nicht kennt", "the sounding range of an instrument as in note text (range=c4-a5); without one after its sound, empty for drums and for a sound the module does not know"),
        ("SCORE_PART_SET_RANGE", "den Umfang eines Instruments setzen, etwa \"c4-a5\"; leer: wieder nach seinem Klang", "set the range of an instrument, like \"c4-a5\"; empty: after its sound again"),
        ("SCORE_FIND", "wo Noten (Notentext wie c5/4 d e) im Stueck stehen; mode: pitches (dieselben Toene), intervals (dieselben Abstaende, versetzt), rhythm (auch dieselben Notenwerte); je Fund 5 Zahlen: Schlag, Laenge in Vierteln, System, Stimme, um wie viele Halbtoene hoeher", "where notes (note text like c5/4 d e) stand in the piece; mode: pitches (the same pitches), intervals (the same intervals, transposed), rhythm (the same note values too); 5 numbers per find: beat, length in quarter beats, staff, voice, how many semitones higher"),
        ("SCORE_CHECK", "den Satz pruefen: Toene ausserhalb des Umfangs (range), Quint- und Oktavparallelen (fifths, octaves); je Befund 6 Zahlen: Schlag, Laenge in Vierteln, System, Regel (1 range, 2 fifths, 3 octaves), das andere System (0: keins), der Ton (-1: keiner)", "check the score: notes outside the range (range), consecutive fifths and octaves (fifths, octaves); 6 numbers per finding: beat, length in quarter beats, staff, rule (1 range, 2 fifths, 3 octaves), the other staff (0: none), the pitch (-1: none)"),
        ("SCORE_PART_EXTRACT", "ein Instrument als eigenes Stueck (Stimmauszug)", "one instrument as a piece of its own"),
        ("SCORE_FROM_NOTES", "ein Stueck aus gespielten Toenen (je Note Beginn, Dauer in Vierteln, Ton, Anschlag, Spur -- wie SCORE_EVENTS): quantisiert, Triolen, Systeme, Stimmen, Tonart und Schreibweise; options etwa \"time=3/4 key=auto grid=16 triplets=on staves=auto split=60 voices=2 clefs=treble,bass\"", "a piece from played notes (per note start, duration in quarter beats, pitch, velocity, track -- like SCORE_EVENTS): quantized, triplets, staves, voices, key and spelling; options like \"time=3/4 key=auto grid=16 triplets=on staves=auto split=60 voices=2 clefs=treble,bass\""),
        ("SCORE_PARTS", "die Namen der Teile (part) einer MusicXML- oder MIDI-Datei, die Titel einer ABC-Datei", "the names of the parts of a MusicXML or MIDI file, the titles of an ABC file"),
        ("SCORE_SAVE", "speichern: .musicxml/.xml als MusicXML, .mxl gepackt, .abc als ABC, .mid zum Hoeren, .svg das Bild des letzten Satzes, sonst Notentext", "save: .musicxml/.xml as MusicXML, .mxl packed, .abc as ABC, .mid to listen to, .svg the picture of the last layout, else note text"),
        ("SCORE_SVG$", "das Bild des letzten Satzes als SVG-Text: alles, oder eine Seite (ab 0)", "the picture of the last layout as SVG text: all of it, or one page (from 0)"),
        ("SCORE_ABC$", "das Stueck als ABC-Text", "the piece as ABC text"),
        ("SCORE_MUSICXML$", "das Stueck als MusicXML-Text", "the piece as MusicXML text"),
        ("SCORE_ADD", "Notentext anhaengen", "append note text"),
        ("SCORE_ADD_NOTE", "einen MIDI-Ton anhaengen, Dauer in Vierteln; Schreibweise nach der Tonart", "append a MIDI pitch, duration in quarter beats; spelled after the key"),
        ("SCORE_ADD_CHORD", "einen Akkord aus MIDI-Toenen anhaengen, Dauer in Vierteln", "append a chord of MIDI pitches, duration in quarter beats"),
        ("SCORE_SET_VOICE", "die Stimme (1 bis 4) im aktuellen System, in die SCORE_ADD und SCORE_ADD_NOTE schreiben", "the voice (1 to 4) in the current staff that SCORE_ADD and SCORE_ADD_NOTE write to"),
        ("SCORE_VOICE", "wie SCORE_SET_VOICE (frueherer Name)", "like SCORE_SET_VOICE (earlier name)"),
        ("SCORE_VOICE_COUNT", "Zahl der Stimmen im aktuellen System", "number of voices in the current staff"),
        ("SCORE_VOICES", "wie SCORE_VOICE_COUNT (frueherer Name)", "like SCORE_VOICE_COUNT (earlier name)"),
        ("SCORE_SET_STAFF", "das System (1 bis 16), in das SCORE_ADD und SCORE_ADD_NOTE schreiben, darin Stimme 1", "the staff (1 to 16) that SCORE_ADD and SCORE_ADD_NOTE write to, its voice 1"),
        ("SCORE_STAFF_COUNT", "Zahl der Systeme", "number of staves"),
        ("SCORE_STAFF_CLEF$", "der Schluessel am Anfang eines Systems (treble, bass, alto, tenor, treble8vb ...); percussion: seine Toene sind Schlagzeug (MIDI-Kanal 10)", "the clef at the start of a staff (treble, bass, alto, tenor, treble8vb ...); percussion: its pitches are drums (MIDI channel 10)"),
        ("SCORE_ADD_REST", "eine Pause anhaengen, Dauer in Vierteln", "append a rest, duration in quarter beats"),
        ("SCORE_ADD_LYRICS", "Liedtext fuer die naechsten Noten der aktuellen Stimme: Silben mit -, _ fuer einen weiteren Ton der Silbe davor; verse 1 bis 4", "lyrics for the next notes of the current voice: syllables joined by -, _ for another note of the syllable before; verse 1 to 4"),
        ("SCORE_TEXT$", "das Stueck als Notentext", "the piece as note text"),
        ("SCORE_SET_INFO", "eine Angabe ueber dem Stueck setzen: field title, subtitle, composer, lyricist, copyright oder text (weitere Strophen unter den Noten)", "set a heading of the piece: field title, subtitle, composer, lyricist, copyright or text (further verses below the notes)"),
        ("SCORE_SET_OPTION", "eine Angabe im Kopf setzen: numbers, pages, written, multirest, hide, swing und frames mit on oder off, bars, names, paper (a4, a4l quer, 170x240), margin und space in mm", "set an option of the header: numbers, pages, written, multirest, hide, swing and frames with on or off, bars, names, paper (a4, a4l landscape, 170x240), margin and space in mm"),
        ("SCORE_GET_OPTION$", "eine Angabe im Kopf, wie sie im Notentext steht, auch die Vorgabe", "an option of the header as in note text, also the default"),
        ("SCORE_PAPER", "das Papier in mm: Breite, Hoehe, Rand, Abstand zweier Notenlinien", "the paper in mm: width, height, margin, distance of two staff lines"),
        ("SCORE_GET_INFO$", "eine Angabe ueber dem Stueck (title, subtitle, composer, lyricist, copyright), leer: keine", "a heading of the piece (title, subtitle, composer, lyricist, copyright), empty: none"),
        ("SCORE_COUNT", "Zahl der Noten, Akkorde und Pausen", "number of notes, chords and rests"),
        ("SCORE_MEASURES", "Zahl der Takte", "number of measures"),
        ("SCORE_MEASURE_AT", "in welchem Takt (ab 0) ein geschriebener Schlag liegt (wie SCORE_NOTE_START)", "which measure (from 0) a written beat lies in (as in SCORE_NOTE_START)"),
        ("SCORE_MEASURE_START", "wo ein Takt beginnt, in geschriebenen Vierteln", "where a measure starts, in written quarter beats"),
        ("SCORE_BEAT_SET_MARKS", "was an einem geschriebenen Schlag steht, als Notentext ersetzen: \"key=G |: !f\"; leer nimmt alles weg", "replace what stands at a written beat, as note text: \"key=G |: !f\"; empty takes it all away"),
        ("SCORE_BEAT_GET_MARKS$", "was an einem geschriebenen Schlag steht (Tonart, Wiederholung, Staerke, Akkordsymbol, Text), als Notentext", "what stands at a written beat (key, repeat, dynamics, chord symbol, text), as note text"),
        ("SCORE_MEASURE_INSERT", "leere Takte vor einem Takt einfuegen (SCORE_MEASURES: hinter dem letzten)", "insert empty measures before a measure (SCORE_MEASURES: after the last)"),
        ("SCORE_MEASURE_DELETE", "Takte loeschen; was danach gilt (Tonart, Schluessel, Tempo), bleibt", "delete measures; what holds afterwards (key, clef, tempo) stays"),
        ("SCORE_MEASURE_COPY", "Takte vor den Takt target kopieren, ohne ihre Wiederholungszeichen", "copy measures before the measure target, without their repeat signs"),
        ("SCORE_BEATS", "Laenge in Vierteln", "length in quarter beats"),
        ("SCORE_IS_WRITTEN", "ob die Partitur steht, wie ihre Spieler sie lesen (written=on)", "whether the score stands as its players read it (written=on)"),
        ("SCORE_SET_WRITTEN", "die Partitur so schreiben, wie ihre Spieler sie lesen (TRUE, jedes Instrument in seiner Tonart), oder klingend; sie klingt gleich", "write the score as its players read it (TRUE, each instrument in its own key) or at sounding pitch; it sounds the same"),
        ("SCORE_TRANSPOSE", "alles um so viele Halbtoene hoeher (oder tiefer): Toene, Tonarten und Akkordsymbole", "everything up (or down) by so many semitones: pitches, keys and chord symbols"),
        ("SCORE_TEMPO", "Tempo am Anfang, in Vierteln je Minute", "tempo at the start, in quarter beats per minute"),
        ("SCORE_TEMPOS", "alle Tempi, je 2 Zahlen: ab welchem gespielten Schlag, Viertel je Minute", "all tempos, 2 numbers each: from which played beat, quarter beats per minute"),
        ("SCORE_SECONDS", "wann ein gespielter Schlag erklingt, in Sekunden ab dem Anfang (mit den Tempowechseln)", "when a played beat sounds, in seconds from the start (with the tempo changes)"),
        ("SCORE_BEAT_AT", "welcher gespielte Schlag nach so vielen Sekunden erklingt (fuer den Spielkopf)", "the played beat that sounds after so many seconds (for the playhead)"),
        ("SCORE_LAYOUT", "setzt das Stueck auf Zeilen dieser Breite (Linienabstaende), liefert die Hoehe; mit page_height auf Seiten: Seite p liegt bei y = p * page_height, keine Zeile ueber die Grenze", "lays the piece out on lines of this width (staff spaces), returns the height; with page_height on pages: page p lies at y = p * page_height, no line crosses the border"),
        ("SCORE_PAGE_COUNT", "Zahl der Seiten des letzten Satzes (1 ohne page_height)", "number of pages of the last layout (1 without page_height)"),
        ("SCORE_GLYPHS", "je Zeichen 5 Zahlen: Code, x, y, Groesse, Schrift (0 Noten, 1 Text, 2 bis 4 ein Wort aus SCORE_WORDS: rechtsbuendig, mittig, linksbuendig; 5 eine Silbe des Liedtexts, mittig; 6 eine Zeile einer Strophe, linksbuendig)", "5 numbers per glyph: code, x, y, size, font (0 music, 1 text, 2 to 4 a word from SCORE_WORDS: right-aligned, centered, left-aligned; 5 a syllable of the lyrics, centered; 6 a line of a verse, left-aligned)"),
        ("SCORE_WORDS", "die Woerter des Satzes (Titel, Liedtext, D.C. al Fine ...); Schrift 2 bis 6 in SCORE_GLYPHS zeigt mit ihrer Nummer darauf", "the words of the layout (title, lyrics, D.C. al Fine ...); fonts 2 to 6 in SCORE_GLYPHS point to them by number"),
        ("SCORE_LINES", "je Linie 5 Zahlen: x1, y1, x2, y2, Dicke", "5 numbers per line: x1, y1, x2, y2, thickness"),
        ("SCORE_SHAPES", "je Dreieck 6 Zahlen (Balken, Boegen, Faehnchen, Punkte)", "6 numbers per triangle (beams, ties, flags, dots)"),
        ("SCORE_CURSOR", "x, oben, unten des Spielkopfs bei diesem (gespielten) Schlag", "x, top, bottom of the playhead at this (played) beat"),
        ("SCORE_GLYPH_OUTLINE", "der Umriss eines Musikzeichens als ein gefuelltes Vieleck (x, y, x, y ...) bei Groesse 1 -- mal der Groesse aus SCORE_GLYPHS, ab seinem Punkt; fuer PDF_POLYGON_FILL", "the outline of a music glyph as one filled polygon (x, y, x, y ...) at size 1 -- times the size from SCORE_GLYPHS, from its point; for PDF_POLYGON_FILL"),
        ("SCORE_EVENTS", "je Ereignis 5 Zahlen: Schlag, Dauer, Ton (60.5: ein Viertelton ueber c4), Staerke, Stimme -- Wiederholungen ausgeschrieben", "5 numbers per event: beat, duration, pitch (60.5: a quarter tone above c4), velocity, voice -- repeats written out"),
        ("SCORE_UNDO_PUSH", "den Stand merken, zu dem SCORE_UNDO zurueckgeht -- vor jeder Aenderung des Nutzers", "remember the state that SCORE_UNDO returns to -- before each change of the user"),
        ("SCORE_UNDO", "zum letzten gemerkten Stand zurueck; FALSE, wenn es keinen gibt", "back to the last remembered state; FALSE if there is none"),
        ("SCORE_REDO", "ein SCORE_UNDO zuruecknehmen; FALSE, wenn es nichts gibt", "take back an SCORE_UNDO; FALSE if there is none"),
        ("SCORE_COPY$", "was in einem System (oder staves Systemen) ab einem geschriebenen Schlag so viele Viertel lang steht, als Notentext fuer SCORE_PASTE", "what stands in a staff (or staves staves) from a written beat on, so many quarter beats of it, as note text for SCORE_PASTE"),
        ("SCORE_TRANSFORM", "eine Stelle umformen: steps 2 (in der Tonart verschieben), mirror (am ersten Ton spiegeln), backwards, double, halve (Notenwerte); liefert, wie viele Viertel sie danach lang ist", "reshape a passage: steps 2 (shift within the key), mirror (around the first note), backwards, double, halve (note values); returns how many quarter beats it lasts now"),
        ("SCORE_PASTE", "Notentext ab einem geschriebenen Schlag an die Stelle dessen setzen, was dort steht; liefert, wie viele Viertel er dauert", "put note text at a written beat in place of what stands there; returns its length in quarter beats"),
        ("SCORE_EXPLODE", "die Akkorde der ersten Stimme eines Systems ab einem geschriebenen Schlag so viele Viertel lang auf staves Systeme verteilen: der oberste Ton ins erste, der Rest ins letzte", "spread the chords of a staff's first voice from a written beat on, so many quarter beats of it, over staves staves: the top note to the first, the rest to the last"),
        ("SCORE_REDUCE", "was in staves Systemen ab einem geschriebenen Schlag klingt, als Akkorde in eine Stimme von target (0: das erste der Systeme)", "what sounds in staves staves from a written beat on, as chords in one voice of target (0: the first of those staves)"),
        ("SCORE_PIANO_REDUCTION", "die Partitur als Klavierauszug, ein neues Stueck mit zwei Systemen: Toene ab split (MIDI, 60 = c1) rechts, darunter links; ohne Schlagzeug", "the score as a piano reduction, a new piece with two staves: notes from split (MIDI, 60 = middle C) on in the right hand, below in the left; without drums"),
        ("SCORE_HARMONIZE", "eine zweite Stimme zur ersten eines Systems, ab einem geschriebenen Schlag so viele Viertel lang, in Stimme 2; how: thirds, sixths oder chords, auf Wunsch mit above", "a second voice to the first of a staff, from a written beat on for so many quarter beats, in voice 2; how: thirds, sixths or chords, if you like with above"),
        ("SCORE_ACCOMPANY", "die Akkordsymbole ab einem geschriebenen Schlag so viele Viertel lang als Noten in die erste Stimme eines Systems; style: hold, beat, strum, arpeggio, alberti oder walking", "the chord symbols from a written beat on, so many quarter beats of them, as notes in the first voice of a staff; style: hold, beat, strum, arpeggio, alberti or walking"),
        ("SCORE_BEAT_RECT", "wo ein geschriebener Schlag in einem System liegt: x, oberste Linie, Breite bis zur naechsten Note irgendeines Systems, Hoehe", "where a written beat lies in a staff: x, top line, width up to the next note of any staff, height"),
        ("SCORE_BEAT_KEY", "die Tonart an einem geschriebenen Schlag: 2 zwei Kreuze, -3 drei b", "the key at a written beat: 2 two sharps, -3 three flats"),
        ("SCORE_BEAT_PLAYED", "wann ein geschriebener Schlag zum ersten Mal erklingt, -1: gar nicht", "when a written beat first sounds, -1: not at all"),
        ("SCORE_POINT", "was an einem Punkt des Satzes liegt: geschriebener Schlag, System, MIDI-Ton, x und y fuer seinen Kopf; leer neben den Systemen. grid: auf so viele Viertel genau", "what lies at a point of the layout: written beat, staff, MIDI pitch, x and y for its head; empty beside the staves. grid: precise to so many quarter beats"),
        ("SCORE_PITCH_NAME$", "ein MIDI-Ton als Notentext (f#4), geschrieben nach der Tonart dort", "a MIDI pitch as note text (f#4), spelled after the key there"),
        ("SCORE_CHORD_PITCHES", "die MIDI-Toene eines Akkordsymbols wie Am7 oder G/B, der Bass zuerst", "the MIDI pitches of a chord symbol like Am7 or G/B, the bass first"),
        ("SCORE_CHORD_NAME$", "wie der Akkord aus diesen MIDI-Toenen heisst, geschrieben nach der Tonart; leer: kein bekannter", "the name of the chord of these MIDI pitches, spelled after the key; empty: none it knows"),
        ("SCORE_FIND_CHORDS", "sucht Akkordsymbole zu den Noten und setzt sie ueber ein System, an die Stelle der alten; liefert ihre Zahl", "finds chord symbols for the notes and puts them above a staff, in place of the old ones; returns how many"),
        ("SCORE_CHORD_EVENTS", "wie die Akkordsymbole klingen, 5 Zahlen je Ton wie SCORE_EVENTS; style: hold, beat (Bass und Akkord im Wechsel) oder strum", "how the chord symbols sound, 5 numbers per note as in SCORE_EVENTS; style: hold, beat (bass and chord in turn) or strum"),
        ("SCORE_CLICKS", "die Schlaege des Metronoms ueber die gespielte Zeit, je zwei Zahlen: Schlag, 1 am Anfang eines Takts", "the clicks of a metronome as played, two numbers each: beat, 1 at the start of a measure"),
        ("SCORE_MATCH", "zu jedem gespielten Ton (5 Zahlen wie bei SCORE_FROM_NOTES) die Nummer der Note, die er trifft, -1: keine; tolerance in Vierteln, staff und staves: nur die Noten dieser Systeme (0: alle)", "for each played note (5 numbers as in SCORE_FROM_NOTES) the index of the note it hits, -1: none; tolerance in quarter beats, staff and staves: only the notes of these staves (0: all)"),
        ("SCORE_MATCH_OFFSETS", "zu jedem gespielten Ton zwei Zahlen in Vierteln: wie viel spaeter er begann und wie viel laenger er klang als die Note, die er trifft (negativ: frueher, kuerzer); 0 und 0 ohne Note", "for each played note two numbers in quarter beats: how much later it began and how much longer it sounded than the note it hits (negative: earlier, shorter); 0 and 0 without a note"),
        ("SCORE_GLYPH_NOTES", "zu jedem Zeichen aus SCORE_GLYPHS die Nummer der Note, zu der es gehoert, -1: zu keiner -- um Noten einzufaerben", "for each glyph of SCORE_GLYPHS the index of the note it belongs to, -1: none -- to colour notes"),
        ("SCORE_LINE_NOTES", "dasselbe zu jeder Linie aus SCORE_LINES", "the same for each line of SCORE_LINES"),
        ("SCORE_SHAPE_NOTES", "dasselbe zu jedem Dreieck aus SCORE_SHAPES", "the same for each triangle of SCORE_SHAPES"),
        ("SCORE_NOTES_PLAYING", "die Nummern der Noten, die an einem gespielten Schlag klingen", "the indexes of the notes that sound at a played beat"),
        ("SCORE_NOTE_AT", "die Nummer der Note, des Akkords oder der Pause an diesem Punkt des Satzes, -1: keine", "the index of the note, chord or rest at this point of the layout, -1: none"),
        ("SCORE_MARKS", "alles im Satz, was keine Note ist (Staerke, Gabel, Akkordsymbol, Text, Tempo, Wiederholung, Titel ...), je sieben Zahlen: Schlag, bis wohin es reicht, System, x, y, Breite, Hoehe; der Schlag ist -1 bei Titel und Namen", "everything in the layout that is no note (dynamics, hairpin, chord symbol, text, tempo, repeat, title ...), seven numbers each: beat, how far it reaches, staff, x, y, width, height; the beat is -1 for title and names"),
        ("SCORE_MARK_AT", "die Nummer des Zeichens an diesem Punkt des Satzes, -1: keins", "the index of the sign at this point of the layout, -1: none"),
        ("SCORE_MARK_GET_TEXT$", "ein Zeichen als Notentext: \"!f\", above=\"rit.\"", "a sign as note text: \"!f\", above=\"rit.\""),
        ("SCORE_MARK_SET_TEXT", "ein Zeichen ersetzen, leer nimmt es weg, samt seinem Ende; liefert seine neue Nummer, -1: es steht nicht mehr da", "replace a sign, empty takes it away, with its end; returns its new index, -1: it is gone"),
        ("SCORE_MARK_MOVE", "ein Zeichen an einen anderen Schlag und in ein anderes System schieben, mit end auch, bis wohin es reicht; liefert seine neue Nummer", "move a sign to another beat and staff, with end also how far it reaches; returns its new index"),
        ("SCORE_NOTES", "alle Elemente auf einmal, je vier Zahlen: Schlag (geschrieben), Dauer in Vierteln, System, Stimme", "all elements at once, four numbers each: beat as written, duration in quarter beats, staff, voice"),
        ("SCORE_NOTE_START", "wo ein Element beginnt (Schlag, geschrieben)", "where an element starts (beat, as written)"),
        ("SCORE_NOTE_BEATS", "die Dauer eines Elements in Vierteln", "the duration of an element in quarter beats"),
        ("SCORE_NOTE_PITCHES", "die MIDI-Toene eines Elements (leer: Pause)", "the MIDI pitches of an element (empty: rest)"),
        ("SCORE_NOTE_VOICE", "die Stimme eines Elements (1 bis 4)", "the voice of an element (1 to 4)"),
        ("SCORE_NOTE_STAFF", "das System, in dem ein Element steht (1 bis 16; mit cross= ein anderes als das seiner Stimme)", "the staff an element stands in (1 to 16; with cross= another than its voice's)"),
        ("SCORE_NOTE_RECT", "x, y, Breite, Hoehe eines Elements im Satz", "x, y, width, height of an element in the layout"),
        ("SCORE_NOTE_SET_PITCHES", "neue MIDI-Toene fuer ein Element (leer: Pause); Dauer bleibt", "new MIDI pitches for an element (empty: rest); the duration stays"),
        ("SCORE_NOTE_SET_BEATS", "die Dauer eines Elements, ohne dass sich danach etwas verschiebt: kuerzer laesst eine Pause, laenger kuerzt das Folgende", "the duration of an element without moving what follows: shorter leaves a rest, longer takes time from the next ones"),
        ("SCORE_NOTE_INSERT", "eine Note, ein Akkord (leer: eine Pause) vor diesem Element; der Rest der Stimme rueckt weiter", "a note or chord (empty: a rest) before this element; the rest of the voice moves on"),
        ("SCORE_NOTE_DELETE", "ein Element loeschen; der Rest der Stimme rueckt auf", "delete an element; the rest of the voice moves up"),
        ("SCORE_NOTE_SET_MARKS", "Artikulation und Fingersatz eines Elements wie im Notentext (\"-.\" \"-tr\" \"-1-3-5\", leer: keine)", "articulation and fingering of an element as in the note text (\"-.\" \"-tr\" \"-1-3-5\", empty: none)"),
        ("SCORE_NOTE_GET_MARKS$", "Artikulation und Fingersatz eines Elements, wie im Notentext", "articulation and fingering of an element, as in the note text"),
        ("SCORE_ADD_SLUR", "ein Legatobogen vom einen Element zum anderen (dieselbe Stimme)", "a slur from one element to the other (same voice)"),
        ("SCORE_REMOVE_SLUR", "die Legatoboegen wegnehmen, die an einem Element beginnen oder enden; FALSE: es gab keinen", "take away the slurs that begin or end at an element; FALSE: there was none"),
        ("SCORE_NOTE_SET_TIE", "ein Haltebogen zur naechsten Note (zu ihren gleichen Toenen), oder keiner", "a tie to the next note (to the same pitches in it), or none"),
        ("SCORE_NOTE_GET_TIE", "ob ein Haltebogen von diesem Element weitergeht", "whether a tie goes on from this element"),
        ("SCORE_NOTE_SET_NAME", "neue Toene fuer ein Element, geschrieben wie im Notentext: \"db5 f5\", leer: eine Pause", "new pitches for an element, spelled as in note text: \"db5 f5\", empty: a rest"),
        ("SCORE_NOTE_GET_NAME$", "die Toene eines Elements, wie sie dastehen: \"c#5 e5\", leer: eine Pause", "the pitches of an element as spelled: \"c#5 e5\", empty: a rest"),
        ("SCORE_NOTE_RESPELL", "dieselben Toene anders schreiben: fis als ges, e als fes", "spell the same pitches the other way: F sharp as G flat, E as F flat"),
        ("SCORE_NOTE_SET_GRACE", "Vorschlaege und Nachschlaege einer Note, wie im Notentext: \"{grace/ d5/8}\", \"{after f5/16 g5/16}\", \"\" nimmt sie weg", "the grace notes before and after a note as in note text: \"{grace/ d5/8}\", \"{after f5/16 g5/16}\", \"\" takes them away"),
        ("SCORE_NOTE_GET_GRACE$", "Vorschlaege und Nachschlaege einer Note, wie im Notentext, leer: keine", "the grace notes before and after a note as in note text, empty: none"),
        ("SCORE_NOTE_SET_LYRIC", "die Silbe eines Elements, wie im Liedtext: \"Al-\" geht weiter, \"_\" haelt die davor, \"\" nimmt sie weg", "the syllable of an element as in lyrics: \"Al-\" goes on, \"_\" holds the one before, \"\" takes it away"),
        ("SCORE_NOTE_GET_LYRIC$", "die Silbe eines Elements, leer: keine", "the syllable of an element, empty: none"),
        ("SCORE_FREE", "das Handle freigeben", "free the handle"),
    ],
    meldungen: [
        ("das Stueck ist noch nicht gesetzt -- erst SCORE_LAYOUT(score, width)", "the piece has not been laid out yet -- call SCORE_LAYOUT(score, width) first"),
        ("'{}' laesst sich nicht lesen ({})", "cannot read '{}' ({})"),
        ("'{}' laesst sich nicht schreiben ({})", "cannot write '{}' ({})"),
        ("'{}' ist kein MusicXML", "'{}' is not MusicXML"),
        ("index {} -- erwartet 0 bis {}", "index {} -- expected 0 to {}"),
        ("page {} -- erwartet 0 bis {} (-1: alle)", "page {} -- expected 0 to {} (-1: all)"),
        ("Schlag {} -- erwartet 0 bis {}", "beat {} -- expected 0 to {}"),
        ("'{}' -- erwartet nur Angaben wie key=G, |:, !f oder \"Am\", keine Noten und kein Liedtext", "'{}' -- expected only marks like key=G, |:, !f or \"Am\", no notes and no lyrics"),
        ("an Schlag {} beginnt im System {} keine Note, die eine Staerke haben koennte", "at beat {} no note starts in staff {} that could have dynamics"),
        ("Schlag {} ist mitten im Takt -- dort steht nur, was zu einer Note gehoert", "beat {} is inside a measure -- only what belongs to a note can stand there"),
        ("damit laege Schlag {} mitten im Takt, dort steht aber etwas am Taktstrich", "beat {} would then be inside a measure, but something stands at the bar line there"),
        ("so geht das Stueck nicht auf: {}", "the piece does not work out like this: {}"),
        ("pages={} -- erwartet on oder off", "pages={} -- expected on or off"),
        ("tempo={} -- vor dem = steht ein Notenwert: 1, 2, 4, 8 oder 16, auch mit Punkt (4.=60)", "tempo={} -- a note value stands before the =: 1, 2, 4, 8 or 16, also dotted (4.=60)"),
        ("'{after': ein Nachschlag steht hinter einer Note", "'{after': an after-grace stands behind a note"),
        ("'{}': mehr als zwei Gruppen ineinander", "'{}': more than two tuplets inside each other"),
        ("'{}': keine MIDI-Datei", "'{}': not a MIDI file"),
        ("'{}': MIDI-Datei ohne Noten", "'{}': a MIDI file without notes"),
        ("'{}': MIDI-Datei mit mehr als 100000 Vierteln", "'{}': a MIDI file of more than 100000 quarter beats"),
        ("'{}': MIDI-Datei ohne Zeitmass", "'{}': a MIDI file without a time division"),
        ("'{}': part {} -- die Datei hat {} Instrumente (gezaehlt ab 0)", "'{}': part {} -- the file has {} instruments (counted from 0)"),
        ("'{}' ist weder MusicXML noch ABC noch MIDI", "'{}' is neither MusicXML nor ABC nor MIDI"),
        ("part {} -- erwartet 0 bis {}", "part {} -- expected 0 to {}"),
        ("part {} -- erwartet 0 oder mehr (-1: alle)", "part {} -- expected 0 or more (-1: all)"),
        ("{} Systeme -- das Modul kann hoechstens {}", "{} staves -- the module can do at most {}"),
        ("System {} -- erwartet 1 bis {}", "staff {} -- expected 1 to {}"),
        ("Ton {} -- erwartet MIDI 0 bis 127", "pitch {} -- expected MIDI 0 to 127"),
        ("staves {} -- erwartet 1 bis {}", "staves {} -- expected 1 to {}"),
        ("staves {} -- erwartet {} bis {}", "staves {} -- expected {} to {}"),
        ("staves {} -- ab System {} gibt es nur {}", "staves {} -- from staff {} on there are only {}"),
        ("split {} -- erwartet einen MIDI-Ton 0 bis 127 (60 = c1)", "split {} -- expected a MIDI pitch 0 to 127 (60 = middle C)"),
        ("verteilen braucht mindestens zwei Systeme", "spreading needs at least two staves"),
        ("System {}, Takt {}: Triolen lassen sich nicht zusammenziehen", "staff {}, measure {}: triplets cannot be merged"),
        ("das Stueck hat nur Schlagzeug", "the piece has only percussion"),
        ("so geht der Klavierauszug nicht auf: {}", "the piano reduction does not work out like this: {}"),
        ("staff={} im Notentext -- ab System {} gibt es hier nur {}", "staff={} in the note text -- from staff {} on there are only {} here"),
        ("Stimme {} -- erwartet 1 bis {}", "voice {} -- expected 1 to {}"),
        ("page_height {} -- erwartet 0 (keine Seiten) oder 10 bis 100000 Linienabstaende", "page_height {} -- expected 0 (no pages) or 10 to 100000 staff spaces"),
        ("die naechste Note hat keinen gleichen Ton -- ein Haltebogen geht nur dorthin", "the next note has no such pitch -- a tie only goes there"),
        ("'{}' -- erwartet eine Silbe, etwa \"Al-\" oder \"_\"", "'{}' -- expected one syllable, such as \"Al-\" or \"_\""),
        ("an einer Pause steht kein Liedtext", "a rest has no lyrics"),
        ("verse {} -- erwartet 1 bis {}", "verse {} -- expected 1 to {}"),
        ("field '{}' -- erwartet title, subtitle, composer, lyricist, copyright oder text", "field '{}' -- expected title, subtitle, composer, lyricist, copyright or text"),
        ("ein Bogen bleibt in einer Stimme", "a slur stays in one voice"),
        ("ein Bogen fuehrt von einer Note zu einer spaeteren", "a slur goes from a note to a later one"),
        ("ein Bogen beginnt und endet an einer Note, nicht an einer Pause", "a slur starts and ends at a note, not at a rest"),
        ("'{}': an einer Pause steht nur eine Fermate (-fermata)", "'{}': a rest takes only a fermata (-fermata)"),
        ("'{}': {} Finger fuer {} Toene", "'{}': {} fingers for {} pitches"),
        ("'{}' -- erwartet ein Akkordsymbol, etwa \"Am7\"", "'{}' -- expected a chord symbol, like \"Am7\""),
        ("ein Ton laege bei {} -- erwartet 0 bis 127", "a pitch would be at {} -- expected 0 to 127"),
        ("ein Ton laege bei {} -- erwartet c0 bis g9", "a pitch would be at {} -- expected c0 to g9"),
        ("how \"{}\" -- erwartet thirds, sixths oder chords, auf Wunsch mit above", "how \"{}\" -- expected thirds, sixths or chords, if you like with above"),
        ("{} Halbtoene -- erwartet -127 bis 127", "{} semitones -- expected -127 to 127"),
        ("die Note gehoert zu einer Triole -- dort geht nur eine Pause (SCORE_NOTE_SET_PITCHES mit [])", "the note belongs to a tuplet -- only a rest is possible there (SCORE_NOTE_SET_PITCHES with [])"),
        ("mitten in einer Triole laesst sich nichts einfuegen", "nothing can be inserted inside a tuplet"),
        ("die Dauer reicht in eine Triole -- dort bleibt jede Note, wie sie ist", "the duration reaches into a tuplet -- every note there stays as it is"),
        ("transpose={} -- erwartet -36 bis 36 Halbtoene, Klarinette in B: -2", "transpose={} -- expected -36 to 36 semitones, clarinet in B flat: -2"),
        ("Schlag {} liegt mitten in einer Triole", "beat {} is in the middle of a tuplet"),
        ("hier geht nur, was in einem System steht -- keine Wiederholungen, keine Wechsel von Takt, Tonart, Schluessel oder Tempo", "only what stands in one staff goes here -- no repeats, no changes of time, key, clef or tempo"),
        ("tolerance {} -- erwartet 0 bis 100 Viertel", "tolerance {} -- expected 0 to 100 quarter beats"),
        ("grid {} -- erwartet 0.0625 bis 64 Viertel", "grid {} -- expected 0.0625 to 64 quarter beats"),
        ("unbekannter Akkord \"{}\"", "unknown chord \"{}\""),
        ("style \"{}\" -- erwartet hold, beat oder strum", "style \"{}\" -- expected hold, beat or strum"),
        ("mode '{}' -- erwartet pitches, intervals oder rhythm", "mode '{}' -- expected pitches, intervals or rhythm"),
        ("notes \"{}\" -- erwartet Noten wie c5/4 d e", "notes \"{}\" -- expected notes like c5/4 d e"),
        ("notes \"{}\" -- {}", "notes \"{}\" -- {}"),
        ("style \"{}\" -- erwartet hold, beat, strum, arpeggio, alberti oder walking", "style \"{}\" -- expected hold, beat, strum, arpeggio, alberti or walking"),
        ("das Stueck hat keine Akkordsymbole -- erst SCORE_FIND_CHORDS oder \"Am\" im Notentext", "the piece has no chord symbols -- first SCORE_FIND_CHORDS or \"Am\" in the note text"),
        ("names={} -- erwartet on, german, solfege oder off", "names={} -- expected on, german, solfege or off"),
        ("bars={} -- erwartet 1 bis 32 Takte je Zeile oder auto", "bars={} -- expected 1 to 32 measures per line or auto"),
        ("lines={} -- erwartet 1 bis 5", "lines={} -- expected 1 to 5"),
        ("lines={} gibt es nur fuer Schlagzeug -- davor clef=percussion", "lines={} is only for drums -- clef=percussion before it"),
        ("written={} -- erwartet on oder off", "written={} -- expected on or off"),
        ("Zeichen {} gibt es in Noto Music nicht", "Noto Music has no glyph {}"),
        ("multirest={} -- erwartet on oder off", "multirest={} -- expected on or off"),
        ("partial={} -- erwartet die Laenge des Takts, etwa partial=1/4", "partial={} -- expected the length of the measure, like partial=1/4"),
        ("partial= an Schlag {}: eine andere Stimme reicht schon weiter -- es steht in der Stimme, die zuerst kommt", "partial= at beat {}: another voice already reaches further -- it belongs in the voice that comes first"),
        ("Taktstrich in Takt {}: der Takt hat erst {} von {} Vierteln", "bar line in measure {}: the measure has only {} of {} quarter beats"),
        ("volume={} -- erwartet 0 bis 100 (Prozent)", "volume={} -- expected 0 to 100 (percent)"),
        ("pan={} -- erwartet -100 (links) bis 100 (rechts)", "pan={} -- expected -100 (left) to 100 (right)"),
        ("fermata={} -- erwartet 1 (nicht laenger) bis 4, Vorgabe 2", "fermata={} -- expected 1 (no longer) to 4, default 2"),
        ("volume {} -- erwartet 0 bis 100 (Prozent)", "volume {} -- expected 0 to 100 (percent)"),
        ("pan {} -- erwartet -100 (links) bis 100 (rechts)", "pan {} -- expected -100 (left) to 100 (right)"),
        ("range={} -- erwartet zwei Toene wie c4-a5 (der tiefste zuerst)", "range={} -- expected two pitches like c4-a5 (the lowest first)"),
        ("range {} -- erwartet zwei Toene wie c4-a5 (der tiefste zuerst)", "range {} -- expected two pitches like c4-a5 (the lowest first)"),
        ("rules '{}' -- erwartet range, fifths oder octaves", "rules '{}' -- expected range, fifths or octaves"),
        ("{}:{} -- erwartet {}", "{}:{} -- expected {}"),
        ("ABC hat {} Lieder, keins mit der Nummer {}", "ABC has {} tunes, none with the number {}"),
        ("K:{} -- die Tonart kennt das Modul nicht", "K:{} -- the module does not know this key"),
        ("K:{} -- mehr als sieben Vorzeichen", "K:{} -- more than seven sharps or flats"),
        ("M:{} -- diese Taktart kann das Modul nicht", "M:{} -- the module cannot do this time signature"),
        ("ABC Zeile {}: eine Note kuerzer als eine Vierundsechzigstel", "ABC line {}: a note shorter than a sixty-fourth"),
        ("ABC Zeile {}: {}", "ABC line {}: {}"),
        ("ABC: ein Lied ohne K:", "ABC: a tune without K:"),
        ("L:{} -- erwartet eine Notenlaenge, etwa L:1/8", "L:{} -- expected a note length, like L:1/8"),
        ("eine Gruppe ({} kann das Modul nicht", "the module cannot do a tuplet ({}"),
        ("'{}' ohne Note dahinter", "'{}' without a note after it"),
        ("unerwartet '{}'", "unexpected '{}'"),
        ("'{}' -- erwartet Toene wie \"c#5 e5\"", "'{}' -- expected pitches like \"c#5 e5\""),
        ("ein Vorschlag gehoert zu einer Note, nicht zu einer Pause", "a grace note belongs to a note, not to a rest"),
        ("'{}' -- erwartet Vorschlaege wie {{grace/ d5/8}} oder {{after f5/16 g5/16}}", "'{}' -- expected grace notes like {{grace/ d5/8}} or {{after f5/16 g5/16}}"),
        ("{}={} -- erwartet on oder off", "{}={} -- expected on or off"),
        ("'{}' -- erwartet Angaben wie time=3/4 key=auto grid=16 staves=2", "'{}' -- expected settings like time=3/4 key=auto grid=16 staves=2"),
        ("time={} -- erwartet etwa time=3/4", "time={} -- expected something like time=3/4"),
        ("tempo={} -- erwartet eine Zahl", "tempo={} -- expected a number"),
        ("tempo={} -- erwartet 10 bis 1000", "tempo={} -- expected 10 to 1000"),
        ("grid={} -- erwartet 4, 8, 16 oder 32", "grid={} -- expected 4, 8, 16 or 32"),
        ("clefs={} -- erwartet hoechstens {} Schluessel", "clefs={} -- expected at most {} clefs"),
        ("staves={} -- erwartet auto, 1, 2 oder tracks", "staves={} -- expected auto, 1, 2 or tracks"),
        ("split={} -- erwartet einen MIDI-Ton (60 = c4)", "split={} -- expected a MIDI pitch (60 = c4)"),
        ("voices={} -- erwartet 1 bis {}", "voices={} -- expected 1 to {}"),
        ("unbekannte Angabe '{}=' -- erwartet time, key, tempo, grid, triplets, staves, split, voices, clefs oder dynamics", "unknown setting '{}=' -- expected time, key, tempo, grid, triplets, staves, split, voices, clefs or dynamics"),
        ("Note {}: Ton {} -- erwartet MIDI 0 bis 127", "note {}: pitch {} -- expected MIDI 0 to 127"),
        ("Note {}: Beginn {} und Dauer {} -- erwartet Beginn ab 0 und Dauer ueber 0", "note {}: start {} and duration {} -- expected a start from 0 and a duration above 0"),
        ("'{}' -- erwartet ein Instrument, nicht mehrere", "'{}' -- expected one instrument, not several"),
        ("das Instrument hat eine andere Taktart als das Stueck", "the instrument has a different time signature than the piece"),
        ("das Instrument ist {} Viertel lang, das Stueck {}", "the instrument is {} quarter beats long, the piece {}"),
        ("das letzte Instrument bleibt -- ein Stueck braucht eines", "the last instrument stays -- a piece needs one"),
        ("ein leerer Name -- nur das oberste Instrument geht ohne", "an empty name -- only the top instrument can do without"),
        ("paper={} -- erwartet a3, a4, a5, letter, legal (quer: a4l) oder Breite und Hoehe in mm wie 170x240", "paper={} -- expected a3, a4, a5, letter, legal (landscape: a4l) or width and height in mm like 170x240"),
        ("margin={} -- erwartet den Rand in mm, 0 bis 100", "margin={} -- expected the margin in mm, 0 to 100"),
        ("space={} -- erwartet den Abstand zweier Notenlinien in mm, 0.5 bis 10", "space={} -- expected the distance between two staff lines in mm, 0.5 to 10"),
        ("{}={} -- so bleibt auf dem Papier kein Platz fuer Noten", "{}={} -- this leaves no room for notes on the paper"),
        ("fig=\"{}\" -- erwartet Ziffern von oben nach unten: \"6 4\", \"#6\", \"7/\", \"#\" oder \"_\" fuer einen Strich", "fig=\"{}\" -- expected figures from top to bottom: \"6 4\", \"#6\", \"7/\", \"#\" or \"_\" for a line"),
        ("frame=\"{}\" -- erwartet Akkord und Griff von der tiefsten Saite: frame=\"Am7 x02010\" (ab Bund 10 mit -: x-12-14-14-13-12)", "frame=\"{}\" -- expected chord and fingering from the lowest string: frame=\"Am7 x02010\" (from fret 10 on with -: x-12-14-14-13-12)"),
        ("'{}' ist kein UTF-8-Text", "'{}' is not UTF-8 text"),
        ("part {} -- erwartet 0 bis {} oder -1 (unten)", "part {} -- expected 0 to {} or -1 (bottom)"),
        ("target {} -- erwartet 0 bis {}", "target {} -- expected 0 to {}"),
        ("program {} -- erwartet 1 bis 128 (General MIDI, Violine: 41)", "program {} -- expected 1 to 128 (General MIDI, violin: 41)"),
        ("ein Akkord braucht mindestens einen Ton", "a chord needs at least one pitch"),
        ("index {} -- das Stueck hat noch keine Noten", "index {} -- the piece has no notes yet"),
        ("index {} -- im Satz steht kein Zeichen", "index {} -- the layout has no marks"),
        ("pitches -- erwartet ein Feld von INTEGER (MIDI-Toene)", "pitches -- expected an array of INTEGER (MIDI pitches)"),
        ("voice {} -- erwartet 1 bis {}, 0: alle", "voice {} -- expected 1 to {}, 0: all"),
        ("staff {} -- erwartet 0 (alle) bis {}", "staff {} -- expected 0 (all) to {}"),
        ("staves {} -- ab System {} gibt es {}", "staves {} -- from staff {} on there are {}"),
        ("seconds {} -- erwartet eine Zahl", "seconds {} -- expected a number"),
        ("beat {} -- erwartet eine Zahl", "beat {} -- expected a number"),
        ("width {} -- erwartet 10 bis 10000 Linienabstaende", "width {} -- expected 10 to 10000 staff spaces"),
        ("MIDI-Datei ohne Zeitmass", "a MIDI file without a time division"),
        ("MIDI-Datei ohne Noten", "a MIDI file without notes"),
        ("MIDI-Datei mit mehr als 100000 Vierteln", "a MIDI file of more than 100000 quarter beats"),
        ("part {} -- die Datei hat {} Instrumente (gezaehlt ab 0)", "part {} -- the file has {} instruments (counted from 0)"),
        ("clef={} -- erwartet treble, bass, alto, tenor, soprano, mezzosoprano, baritone, treble8vb, treble8va, bass8vb, percussion, tab und wenige andere", "clef={} -- expected treble, bass, alto, tenor, soprano, mezzosoprano, baritone, treble8vb, treble8va, bass8vb, percussion, tab and a few others"),
        ("Tonart {} -- erwartet -7 bis 7 Vorzeichen", "key {} -- expected -7 to 7 sharps or flats"),
        ("unbekannte Tonart '{}' -- erwartet etwa C, G, Bb, F#m oder -2", "unknown key '{}' -- expected something like C, G, Bb, F#m or -2"),
        ("Tonart '{}' hat mehr als sieben Vorzeichen", "key '{}' has more than seven sharps or flats"),
        ("{}={} -- erwartet einen Text in Anfuehrungszeichen, etwa {}=\"...\"", "{}={} -- expected a text in quotation marks, like {}=\"...\""),
        ("'{}': Finger {} -- erwartet 0 bis 5", "'{}': finger {} -- expected 0 to 5"),
        ("'{}': Saite {} -- erwartet 1 (die hoechste) bis 10", "'{}': string {} -- expected 1 (the highest) to 10"),
        ("'{}': unbekannte Artikulation '-{}' -- erwartet -. -- -> -^ -fermata -tr -trem3 -mordent -prall -turn -gliss -breath (alle im Handbuch), einen Finger (-1) oder eine Saite (-s2)", "'{}': unknown articulation '-{}' -- expected -. -- -> -^ -fermata -tr -trem3 -mordent -prall -turn -gliss -breath (all in the manual), a finger (-1) or a string (-s2)"),
        ("'{}': eine Pause hat keine Oktave", "'{}': a rest has no octave"),
        ("'{}': unerwartet '{}'", "'{}': unexpected '{}'"),
        ("'{}': hier stehen nur Artikulation und Fingersatz", "'{}': only articulation and fingering go here"),
        ("voice= in einer offenen Triole -- erst '}}'", "voice= inside an open tuplet -- close it with '}}' first"),
        ("staff= in einer offenen Triole -- erst '}}'", "staff= inside an open tuplet -- close it with '}}' first"),
        ("cross={} -- erwartet 1 bis {}", "cross={} -- expected 1 to {}"),
        ("cross= in einem Vorschlag -- erst '}}'", "cross= inside a grace note -- close it with '}}' first"),
        ("'{}' im Vorschlag -- dort stehen nur Noten und Akkorde", "'{}' inside a grace note -- only notes and chords go there"),
        ("'{}': eine Vorschlagsnote hat keine Boegen, keine Artikulation und keinen Fingersatz", "'{}': a grace note has no slurs, no articulation and no fingering"),
        ("'{}': ein Vorschlag steht vor einer Note, nicht vor einer Pause", "'{}': a grace note stands before a note, not before a rest"),
        ("'{}': diese Dauer geht in einer {}:{}-Gruppe nicht auf", "'{}': this duration does not fit evenly into a {}:{} tuplet"),
        ("'{}': ein Legatobogen auf einer Note", "'{}': a slur on a single note"),
        ("'{}': ')' ohne '(' davor", "'{}': ')' without '(' before it"),
        ("'{}': mehr als {} Legatoboegen ineinander", "'{}': more than {} slurs inside each other"),
        ("'{}': mehr Saiten als Toene", "'{}': more strings than pitches"),
        ("'{}': {} Finger fuer einen Ton", "'{}': {} fingers for one pitch"),
        ("'{}': {} Finger fuer {} Toene", "'{}': {} fingers for {} pitches"),
        ("'{}': ein Vorschlag ist schon offen -- erst '}}'", "'{}': a grace note is already open -- close it with '}}' first"),
        ("'{}': der Vorschlag davor hat noch keine Note", "'{}': the grace note before it has no note yet"),
        ("ein leerer Vorschlag '{} }}'", "an empty grace note '{} }}'"),
        ("{} in einem Vorschlag -- erst '}}'", "{} inside a grace note -- close it with '}}' first"),
        ("{} nach einem Vorschlag -- erst die Note, zu der er gehoert", "{} after a grace note -- first the note it belongs to"),
        ("'{}' -- erwartet etwa {{3 oder {{5:4", "'{}' -- expected something like {{3 or {{5:4"),
        ("'{}' -- ein Tremolo zwischen zwei Noten hat einen bis drei Striche: {{trem3 c4/2 e }}", "'{}' -- a tremolo between two notes has one to three strokes: {{trem3 c4/2 e }}"),
        ("'{}' in einer Triole", "'{}' inside a tuplet"),
        ("'{}': {} in der Zeit von {} geht nicht", "'{}': {} in the time of {} is not possible"),
        ("'}}' ohne '{{' davor", "'}}' without '{{' before it"),
        ("ein Tremolo '{{trem' hat zwei gleich lange Noten oder Akkorde in einem System", "a tremolo '{{trem' has two notes or chords of equal length in one staff"),
        ("eine leere Triole '{{}}'", "an empty tuplet '{{}}'"),
        ("Dauer {} -- erwartet mehr als 0 Viertel", "duration {} -- expected more than 0 quarter beats"),
        ("Dauer {} Viertel laesst sich nicht in Vierundsechzigsteln schreiben", "a duration of {} quarter beats cannot be written in sixty-fourths"),
        ("'{}' -- hinter @ stehen Schlaege (Viertel), etwa @2", "'{}' -- beats (quarter beats) follow the @, like @2"),
        ("{} in Takt {}: der Takt hat erst {} von {} Vierteln", "{} in measure {}: the measure has only {} of {} quarter beats"),
        ("'{}' am Anfang des Stuecks", "'{}' at the start of the piece"),
        ("'{}' -- erwartet |, ||, |:, :|, :|:, |final, |dashed, |dotted oder |hidden", "'{}' -- expected |, ||, |:, :|, :|:, |final, |dashed, |dotted or |hidden"),
        ("'{}' am Anfang des Stuecks -- es gehoert ans Ende eines Takts", "'{}' at the start of the piece -- it belongs at the end of a measure"),
        ("'{}': das Stueck springt schon bei Schlag {} zurueck -- nur ein D.C. oder D.S.", "'{}': the piece already jumps back at beat {} -- only one D.C. or D.S."),
        ("'ds' ohne 'segno' davor -- D.S. springt zum Segno", "'ds' without 'segno' before it -- D.S. jumps to the segno"),
        ("{}= steht am Anfang nur vor der ersten Note", "{}= at the start only stands before the first note"),
        ("{}= an Schlag {}: eine andere Stimme reicht schon weiter -- den Taktwechsel in der Stimme schreiben, die zuerst kommt", "{}= at beat {}: another voice already reaches further -- write the time change in the voice that comes first"),
        ("ein Akkord ist nicht geschlossen -- es fehlt '>'", "a chord is not closed -- '>' is missing"),
        ("eine Triole ist nicht geschlossen -- es fehlt '}}'", "a tuplet is not closed -- '}}' is missing"),
        ("ein Vorschlag ist nicht geschlossen -- es fehlt '}}'", "a grace note is not closed -- '}}' is missing"),
        ("ein Vorschlag ohne Note danach", "a grace note without a note after it"),
        ("'{}' ohne '<' davor", "'{}' without '<' before it"),
        ("'{}' in einem Vorschlag -- dort stehen nur Noten und Akkorde, dann '}}'", "'{}' inside a grace note -- only notes and chords go there, then '}}'"),
        ("'{}' -- erwartet [1 bis [9, auch [1,2 oder [1-3 (Klammer fuer die Wiederholung)", "'{}' -- expected [1 to [9, also [1,2 or [1-3 (bracket for the repeat)"),
        ("'{}' -- erwartet x2 bis x9 (so oft erklingt die Stelle)", "'{}' -- expected x2 to x9 (how often the passage is played)"),
        ("'{}' ohne ':|' davor", "'{}' without ':|' before it"),
        ("'{}' am Anfang des Stuecks -- es steht zwischen zwei Takten", "'{}' at the start of the piece -- it stands between two measures"),
        ("voice={} -- erwartet 1 bis {}", "voice={} -- expected 1 to {}"),
        ("staff={} -- erwartet 1 bis {}", "staff={} -- expected 1 to {}"),
        ("unbekannte Staerke '{}' -- erwartet !ppp !pp !p !mp !mf !f !ff !fff, !sf !sfz !fp !sfp, !cresc, !dim oder !end", "unknown dynamic '{}' -- expected !ppp !pp !p !mp !mf !f !ff !fff, !sf !sfz !fp !sfp, !cresc, !dim or !end"),
        ("R in einer Triole -- erst '}}'", "R inside a tuplet -- close it with '}}' first"),
        ("R nach einem Vorschlag -- ein Vorschlag steht vor einer Note", "R after a grace note -- a grace note stands before a note"),
        ("sim in einer Triole -- erst '}}'", "sim inside a tuplet -- close it with '}}' first"),
        ("sim nach einem Vorschlag -- ein Vorschlag steht vor einer Note", "sim after a grace note -- a grace note stands before a note"),
        ("sim mitten im Takt -- es steht fuer einen ganzen", "sim inside a measure -- it stands for a whole one"),
        ("sim ohne einen gleich langen Takt davor", "sim without a measure of the same length before it"),
        ("'{}': eine Pause hat keinen Haltebogen", "'{}': a rest has no tie"),
        ("'{}': eine Pause hat keinen Legatobogen", "'{}': a rest has no slur"),
        ("ein leerer Akkord '<>'", "an empty chord '<>'"),
        ("'{}' im Akkord -- dort stehen nur Toene, dann '>' mit der Dauer", "'{}' inside a chord -- only pitches go there, then '>' with the duration"),
        ("'{}': unerwartet '{}' -- die Dauer steht hinter '>'", "'{}': unexpected '{}' -- the duration goes after '>'"),
        ("'{}' ist Schlagzeug -- davor clef=percussion", "'{}' is percussion -- clef=percussion before it"),
        ("'{}' ist weder Note noch Pause -- erwartet etwa c4/4, r/8, <c4 e g>/2 oder |", "'{}' is neither a note nor a rest -- expected something like c4/4, r/8, <c4 e g>/2 or |"),
        ("'{}': hoechstens zwei Vorzeichen", "'{}': at most two accidentals"),
        ("'{}': Oktave {} -- erwartet 0 bis 9", "'{}': octave {} -- expected 0 to 9"),
        ("'{}' liegt ausserhalb von MIDI 0 bis 127", "'{}' lies outside MIDI 0 to 127"),
        ("'{}': Dauer /{} -- erwartet /1 /2 /4 /8 /16 /32 oder /64", "'{}': duration /{} -- expected /1 /2 /4 /8 /16 /32 or /64"),
        ("'{}': so viele Punkte gehen nicht", "'{}': that many dots are not possible"),
        ("clef={} -- eine Tabulatur ist ein eigenes System: clef=tab steht vor der ersten Note", "clef={} -- a tablature is a staff of its own: clef=tab stands before the first note"),
        ("abbr={} ohne part= -- die Abkuerzung gehoert zu einem Instrument", "abbr={} without part= -- the abbreviation belongs to an instrument"),
        ("group={} -- erwartet, wie viele Instrumente ab diesem eine Klammer haben", "group={} -- expected how many instruments from this one on share a bracket"),
        ("frames={} -- erwartet on oder off", "frames={} -- expected on or off"),
        ("hide={} -- erwartet on oder off", "hide={} -- expected on or off"),
        ("program={} -- erwartet 1 bis 128 (General MIDI, Violine: 41)", "program={} -- expected 1 to 128 (General MIDI, violin: 41)"),
        ("swing={} -- erwartet on oder off", "swing={} -- expected on or off"),
        ("unbekannte Angabe '{}=' -- erwartet time, key, clef, tempo, partial, staff, voice, lyrics, part, abbr, group, bars, hide, program, volume, pan, range, swing, fermata, transpose, tuning, lines, frames, frame, above, below, fig, mark, numbers, names, pages, paper, margin, space, text, title, subtitle, composer, lyricist oder copyright", "unknown setting '{}=' -- expected time, key, clef, tempo, partial, staff, voice, lyrics, part, abbr, group, bars, hide, program, volume, pan, range, swing, fermata, transpose, tuning, lines, frames, frame, above, below, fig, mark, numbers, names, pages, paper, margin, space, text, title, subtitle, composer, lyricist or copyright"),
        ("Tempo {} -- erwartet 10 bis 1000 Viertel je Minute", "tempo {} -- expected 10 to 1000 quarter beats per minute"),
        ("mehr als {} Legatoboegen ineinander", "more than {} slurs inside each other"),
        ("Taktart {}/{} -- Zaehler 1 bis 32, Nenner 1, 2, 4, 8, 16 oder 32", "time signature {}/{} -- numerator 1 to 32, denominator 1, 2, 4, 8, 16 or 32"),
        ("XML: unbekannte Entitaet '&{};'", "XML: unknown entity '&{};'"),
        ("XML Zeile {}: '{}' fehlt", "XML line {}: '{}' is missing"),
        ("XML Zeile {}: Text ausserhalb des Wurzelelements", "XML line {}: text outside the root element"),
        ("XML Zeile {}: '</{}>' ohne Anfang", "XML line {}: '</{}>' without a start"),
        ("XML Zeile {}: '</{}>' schliesst '<{}>'", "XML line {}: '</{}>' closes '<{}>'"),
        ("XML Zeile {}: '<' ohne Namen", "XML line {}: '<' without a name"),
        ("XML Zeile {}: '<{}' endet nicht", "XML line {}: '<{}' does not end"),
        ("XML Zeile {}: Attribut '{}' ohne Wert", "XML line {}: attribute '{}' without a value"),
        ("XML Zeile {}: Wert von '{}' ohne Anfuehrungszeichen", "XML line {}: value of '{}' without quotation marks"),
        ("XML Zeile {}: Wert von '{}' endet nicht", "XML line {}: value of '{}' does not end"),
        ("XML: '<{}>' wird nicht geschlossen", "XML: '<{}>' is not closed"),
        ("MusicXML '{}': andere Taktarten als im ersten Teil -- kann das Modul nur einzeln", "MusicXML '{}': other time signatures than in the first part -- the module can only read it on its own"),
        ("kein MusicXML (das Wurzelelement heisst <{}>)", "not MusicXML (the root element is <{}>)"),
        ("MusicXML ohne <part>", "MusicXML without <part>"),
        ("MusicXML hat {} Teile (part), keinen mit der Nummer {}", "MusicXML has {} parts (part), none with the number {}"),
        ("MusicXML Takt {}: eine Pause im Akkord", "MusicXML measure {}: a rest in a chord"),
        ("MusicXML Takt {}: {} Viertel in einem Takt von {} (Stimme {})", "MusicXML measure {}: {} quarter beats in a measure of {} (voice {})"),
        ("MusicXML Takt {}: eine Dauer von {}/{} Viertel laesst sich nicht schreiben", "MusicXML measure {}: a duration of {}/{} quarter beats cannot be written"),
        ("MusicXML Takt {}: unbekannter Ton '{}'", "MusicXML measure {}: unknown pitch '{}'"),
        ("MusicXML Takt {}: Vorzeichen {} (das Modul kennt Halb- und Vierteltoene)", "MusicXML measure {}: accidental {} (the module knows semitones and quarter tones)"),
        ("MusicXML Takt {}: Ton ausserhalb von MIDI 0 bis 127", "MusicXML measure {}: pitch outside MIDI 0 to 127"),
        ("MusicXML Takt {}: {} Systeme -- das Modul kann hoechstens {}", "MusicXML measure {}: {} staves -- the module can do at most {}"),
        ("MusicXML Takt {}: Tonart mit {} Vorzeichen", "MusicXML measure {}: key with {} sharps or flats"),
        ("MusicXML Takt {}: Taktart '{}' kann das Modul nicht", "MusicXML measure {}: the module cannot do time signature '{}'"),
        ("MusicXML Takt {}: {}", "MusicXML measure {}: {}"),
        ("keine .mxl-Datei ({})", "not an .mxl file ({})"),
        (".mxl: '{}' fehlt im Archiv", ".mxl: '{}' is missing from the archive"),
        ("Instrument {} -- das Stueck hat {} (gezaehlt ab 0)", "instrument {} -- the piece has {} (counted from 0)"),
        ("tuning={} -- erwartet guitar, dropd, bass, ukulele oder die leeren Saiten von unten: tuning=\"d2 a2 d3 g3 a3 d4\"", "tuning={} -- expected guitar, dropd, bass, ukulele or the open strings from the bottom: tuning=\"d2 a2 d3 g3 a3 d4\""),
        ("time={} -- erwartet etwa time=3/4, 3+2/8, common, cut oder free", "time={} -- expected something like time=3/4, 3+2/8, common, cut or free"),
        ("measure {} -- erwartet 0 bis {}", "measure {} -- expected 0 to {}"),
        ("count {} -- ab Takt {} sind es 1 bis {}", "count {} -- from measure {} on it is 1 to {}"),
        ("{} {} -- erwartet 0 bis {} (hinter dem letzten Takt)", "{} {} -- expected 0 to {} (after the last measure)"),
        ("count {} -- erwartet 1 bis 1000", "count {} -- expected 1 to 1000"),
        ("das Stueck waere {} Schlaege lang", "the piece would be {} beats long"),
        ("how '{}' -- erwartet \"steps 2\" (-35 bis 35), \"mirror\", \"backwards\", \"double\" oder \"halve\"", "how '{}' -- expected \"steps 2\" (-35 to 35), \"mirror\", \"backwards\", \"double\" or \"halve\""),
        ("System {} ist ein Schlagzeug, seine Toene haben keine Stufen", "staff {} is percussion, its pitches have no scale steps"),
        ("kuerzer als Vierundsechzigstel geht es nicht", "nothing shorter than a sixty-fourth is possible"),
        ("das Zeichen steht nicht im Stueck", "the mark is not in the piece"),
        ("'{}' -- erwartet {}=\"...\"", "'{}' -- expected {}=\"...\""),
        ("das erste Tempo steht da, solange spaeter ein anderes kommt", "the first tempo stays as long as another one comes later"),
        ("{} hat seinen festen Platz", "{} has a fixed place"),
        ("notes hat {} Zahlen -- erwartet je Note 5: Beginn, Dauer (in Vierteln), Ton, Anschlag, Spur", "notes has {} numbers -- expected 5 per note: start, duration (in quarter beats), pitch, velocity, track"),
        ("name '{}' -- erwartet {}", "name '{}' -- expected {}"),
        ("'{}': n (Aufloesung) passt nicht zu # oder b", "'{}': n (natural) does not go with # or b"),
        ("numbers={} -- erwartet on oder off", "numbers={} -- expected on or off"),
        ("MusicXML Takt {}: <{}> fehlt in <{}>", "MusicXML measure {}: <{}> is missing in <{}>"),
        ("MusicXML Takt {}: <{}> ist keine Zahl ('{}')", "MusicXML measure {}: <{}> is not a number ('{}')"),
        ("MusicXML Takt {}: <chord/> ohne Note davor", "MusicXML measure {}: <chord/> without a note before it"),
        ("MusicXML Takt {}: <time-modification> {}:{}", "MusicXML measure {}: <time-modification> {}:{}"),
        ("MusicXML Takt {}: <note> ohne <pitch> und <rest>", "MusicXML measure {}: <note> without <pitch> and <rest>"),
        ("MusicXML Takt {}: <alter> '{}'", "MusicXML measure {}: <alter> '{}'"),
        ("MusicXML Takt {}: <divisions> '{}'", "MusicXML measure {}: <divisions> '{}'"),
        ("MusicXML Takt {}: <fifths> '{}'", "MusicXML measure {}: <fifths> '{}'"),
    ]);

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Literale hinter `format!(` und `Err(` in einem Quelltext (ohne
    /// seine Tests), so wie sie dastehen, und ob es ein `format!` ist.
    fn meldungs_literale(quelle: &str) -> Vec<(String, bool)> {
        // (ein Windows-Klon hat CRLF: darum nicht "#[cfg(test)]\nmod tests" suchen)
        let ende = quelle.match_indices("#[cfg(test)]")
            .find(|(i, k)| quelle[i + k.len()..].trim_start().starts_with("mod tests"))
            .map_or(quelle.len(), |(i, _)| i);
        let quelle = &quelle[..ende];
        let mut aus = Vec::new();
        for (kopf, format) in [("format!(", true), ("Err(", false)] {
            for (i, _) in quelle.match_indices(kopf) {
                let rest = quelle[i + kopf.len()..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else { continue };
                let mut lit = String::new();
                let mut z = rest.chars();
                while let Some(c) = z.next() {
                    match c {
                        '\\' => { lit.push(c); if let Some(d) = z.next() { lit.push(d); } }
                        '"' => break,
                        _ => lit.push(c),
                    }
                }
                aus.push((lit, format));
            }
        }
        aus
    }

    /// Jede Fehlermeldung des Moduls hat eine englische Fassung in
    /// `meldungen` -- sonst bliebe sie unter DHRT_LANG=en deutsch
    /// (ERROR_MESSAGE$, Noteneditor auf Englisch, 2026-12-05). Ausgenommen
    /// sind Bausteine der Ausgabeformate (Notentext, ABC, MusicXML).
    #[test]
    fn jede_meldung_hat_eine_englische_fassung() {
        let lib = include_str!("lib.rs");
        let block = &lib[lib.find("meldungen: [").unwrap()..];
        let block = &block[..block.find("\n    ]);").unwrap()];
        let deutsch: std::collections::HashSet<&str> = block.lines()
            .filter_map(|z| z.trim().strip_prefix("(\""))
            .filter_map(|z| z.split_once("\", \"").map(|(d, _)| d))
            .collect();
        let bausteine = ["Part {}", "time={} key={} clef={} tempo={}", "lyrics{}", "MusicXML '{}': {}", "{}-step",
                         "{}-alter", ".mxl: {}", "clef={}", "tempo={}", "time=free {}"];
        let quellen = [include_str!("abc.rs"), include_str!("abc_schreiben.rs"), include_str!("anbau.rs"), include_str!("arrangieren.rs"), include_str!("begleiten.rs"), include_str!("suchen.rs"), include_str!("zweistimmig.rs"),
            include_str!("aus_midi.rs"), include_str!("ausgabe.rs"), include_str!("ausschnitt.rs"),
            include_str!("besetzung.rs"), include_str!("blatt.rs"), include_str!("generalbass.rs"),
            include_str!("glyphen.rs"), include_str!("griffbild.rs"), include_str!("harmonie.rs"), lib,
            include_str!("linien.rs"), include_str!("midi_lesen.rs"), include_str!("modell.rs"),
            include_str!("musicxml.rs"), include_str!("ort.rs"), include_str!("partitur.rs"), include_str!("pruefen.rs"), include_str!("satz.rs"),
            include_str!("stelle.rs"), include_str!("tab.rs"), include_str!("taktart.rs"), include_str!("takte.rs"),
            include_str!("trommel.rs"), include_str!("ueben.rs"), include_str!("umformen.rs"),
            include_str!("umriss.rs"), include_str!("zeichen.rs")];
        let mut fehlt = Vec::new();
        let mut gesehen = 0;
        for q in quellen {
            for (lit, format) in meldungs_literale(q) {
                // nur Saetze: ein Wort aus drei Kleinbuchstaben, kein Formatbaustein
                if !lit.split(|c: char| !c.is_alphabetic()).any(|w| w.chars().count() >= 3 && w.chars().all(|c| c.is_lowercase())) { continue; }
                if lit.starts_with(['\\', ' ', '<', '%', '[']) || lit.starts_with("V:") || lit.contains("</") || bausteine.contains(&lit.as_str()) { continue; }
                gesehen += 1;
                // ohne format! meinen die Klammern sich selbst
                let vorlage = if format { lit.clone() } else { lit.replace('{', "{{").replace('}', "}}") };
                // (ein einzelnes '{' ohne '}' dahinter liest die Vorlage ohnehin woertlich)
                if !deutsch.contains(vorlage.as_str()) && (format || !deutsch.contains(lit.as_str())) { fehlt.push(vorlage); }
            }
        }
        assert!(gesehen > 250, "nur {} Meldungen gefunden", gesehen);
        assert!(fehlt.is_empty(), "ohne englische Fassung in meldungen: {:#?}", fehlt);
    }

    #[test]
    fn zurueck_und_wieder_vor() {
        let mut p = Partitur { stueck: Stueck::neu(), breite: None, seite: 0.0, satz: None, zurueck: vec![], vor: vec![] };
        assert!(!p.schritt(true) && !p.schritt(false));
        for t in ["c4/4", "d4/4", ""] {
            p.merken();
            p.stueck.lesen(t).unwrap();
        }
        let ende = p.stueck.text();
        // der letzte Stand änderte nichts: er zählt nicht als Schritt
        assert!(p.schritt(true));
        assert_eq!(p.stueck.anzahl(), 1);
        assert!(p.schritt(true));
        assert!(p.stueck.leer() && !p.schritt(true));
        assert!(p.schritt(false) && p.schritt(false) && !p.schritt(false));
        assert_eq!(p.stueck.text(), ende);
        // nach einer neuen Änderung gibt es kein Vor mehr
        assert!(p.schritt(true));
        p.merken();
        p.stueck.lesen("e4/4").unwrap();
        assert!(!p.schritt(false));
        for _ in 0..MAX_SCHRITTE + 5 { p.merken(); }
        assert_eq!(p.zurueck.len(), MAX_SCHRITTE);
    }
}
