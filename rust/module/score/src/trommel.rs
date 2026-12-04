//! Schlagzeug: die Instrumente von General MIDI, wo sie im System stehen und
//! mit welchem Kopf. Ein Ton mit `trommel` (> 0) klingt als diese Nummer, und
//! Stufe und Oktave sagen nur, wo er steht (wie im Violinschlüssel gelesen).

use crate::modell::{Ton, Zeigen};

/// Der Notenkopf eines Schlaginstruments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form { Normal, Kreuz, Kreis, Raute }

/// Name im Notentext, Nummer in General MIDI, Stufe, Oktave, Kopf. Der erste
/// an einer Lage mit diesem Kopf gilt, wenn eine Datei nur die Lage nennt.
const TROMMELN: [(&str, u8, i32, i32, Form); 20] = [
    ("bd", 36, 3, 4, Form::Normal),   // große Trommel
    ("bda", 35, 3, 4, Form::Normal),
    ("sn", 38, 0, 5, Form::Normal),   // kleine Trommel
    ("sne", 40, 0, 5, Form::Normal),
    ("ss", 37, 0, 5, Form::Kreuz),    // auf den Rand
    ("cl", 39, 1, 5, Form::Kreuz),    // klatschen
    ("hh", 42, 4, 5, Form::Kreuz),    // Hi-Hat zu
    ("hho", 46, 4, 5, Form::Kreis),   // offen
    ("hhp", 44, 1, 4, Form::Kreuz),   // mit dem Fuß
    ("cr", 49, 5, 5, Form::Kreuz),    // Crash
    ("crb", 57, 6, 5, Form::Kreuz),
    ("rd", 51, 3, 5, Form::Kreuz),    // Ride
    ("rdb", 53, 3, 5, Form::Raute),   // seine Kuppe
    ("th", 50, 2, 5, Form::Normal),   // Toms, von oben
    ("tm", 48, 1, 5, Form::Normal),
    ("tl", 45, 6, 4, Form::Normal),
    ("fh", 43, 5, 4, Form::Normal),   // Standtoms
    ("fl", 41, 4, 4, Form::Normal),
    ("cow", 56, 2, 5, Form::Kreuz),
    ("tamb", 54, 2, 5, Form::Raute),
];

/// Der Ton zu einer Nummer; eine ohne eigenen Platz steht als Kreuz auf der
/// kleinen Trommel.
pub fn ton(midi: u8) -> Ton {
    let (stufe, oktave) = TROMMELN.iter().find(|t| t.1 == midi).map(|t| (t.2, t.3)).unwrap_or((0, 5));
    Ton { stufe, alter: 0, oktave, zeigen: Zeigen::Regel, trommel: midi, hoeher: false }
}

pub fn form(midi: u8) -> Form {
    if midi == 0 { return Form::Normal; }
    TROMMELN.iter().find(|t| t.1 == midi).map(|t| t.4).unwrap_or(Form::Kreuz)
}

/// Dasselbe in einem System mit so vielen Linien: auf weniger als fünf sagt
/// schon die Lage, welches Instrument es ist.
pub fn form_auf(midi: u8, linien: i32) -> Form {
    if linien < 5 && !TROMMELN.iter().any(|t| t.1 == midi) { Form::Normal } else { form(midi) }
}

pub fn name(midi: u8) -> String {
    TROMMELN.iter().find(|t| t.1 == midi).map(|t| t.0.to_string()).unwrap_or_else(|| format!("x{}", midi))
}

/// Beginnt das Wort mit einem Schlaginstrument (`hh/8`, `x75`), seine Nummer
/// und die Länge des Namens.
pub fn lesen(z: &[char]) -> Option<(u8, usize)> {
    let n = z.iter().take_while(|c| c.is_ascii_lowercase()).count();
    let wort: String = z[..n].iter().collect();
    if wort == "x" {
        let zahl: String = z[1..].iter().take_while(|c| c.is_ascii_digit()).collect();
        let m: u8 = zahl.parse().ok().filter(|m| (1..=127).contains(m))?;
        return Some((m, 1 + zahl.len()));
    }
    TROMMELN.iter().find(|t| t.0 == wort).map(|t| (t.1, n))
}

/// Das Instrument, das an dieser Lage mit diesem Kopf steht (aus MusicXML
/// ohne Angabe des Instruments).
pub fn an_der_lage(stufe: i32, oktave: i32, f: Form) -> u8 {
    TROMMELN.iter().find(|t| (t.2, t.3, t.4) == (stufe, oktave, f))
        .or_else(|| TROMMELN.iter().find(|t| (t.2, t.3) == (stufe, oktave)))
        .map(|t| t.1).unwrap_or(38)
}
