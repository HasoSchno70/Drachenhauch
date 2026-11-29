//! Getaggte Handles (Bericht A4.1).
//!
//! Die meisten Module geben ihre Dinge als NUMMER heraus -- einen Index in
//! einem `Vec` der VM (ein PDF, eine Datenbankverbindung, ein Bild, ein
//! Widget). Bis 2026.53 war diese Nummer ein nacktes INTEGER: `TYPEOF(db)`
//! sagte INTEGER, `db IS DB_CONN` war FALSE, und ein PDF-Handle an einen
//! XLSX-Befehl traf still die Mappe mit derselben Nummer.
//!
//! Seitdem traegt die Nummer ihre Art: `Value::Handle(art, nr)`. Vergeben und
//! geprueft wird an EINER Stelle, beim Aufruf eines eingebauten Befehls
//! (`Vm::builtin_rufen`), nach den Typen in `daten/builtin_index.json`:
//!
//! * Liefert ein Befehl laut Index eine Handle-Art (`PDF_NEW() AS PDF`), wird
//!   seine Nummer getaggt (negative Nummern -- „kein Handle“ -- bleiben Zahlen).
//! * Erwartet ein Parameter eine Art (`PDF_TEXT(p: PDF, ...)`) und kommt ein
//!   Handle einer ANDEREN Art, ist das ein Fehler, der beide nennt. Eine nackte
//!   Zahl geht weiter durch (Programme, die Handles in `ARRAY OF INTEGER`
//!   halten). Welche Parameter welche Art nehmen, steht im Index; eingetragen
//!   hat sie 2026-11 ein Skript nach Parameternamen je Modul (`image`,
//!   `conn`, `win` ...) und nach dem Code (wer legt Texturen, Klaenge,
//!   Widgets an). Ein Befehl ohne Eintrag prueft nichts.
//! * Vor dem Befehl selbst werden Handles wieder zu Zahlen -- die Module
//!   sehen nichts davon. Ausnahmen: die Befehle, die einen Wert nur ablegen
//!   oder ansehen (`ROH`), damit das Tag in einem Feld erhalten bleibt.
//!
//! Nach aussen rechnet ein Handle wie seine Nummer (`h = 0`, `h < 0`,
//! `PRINT h`); eine Zuweisung an INTEGER nimmt die Nummer, eine an den Typ
//! der Art taggt eine nackte Zahl (`coerce`).

use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::OnceLock;

/// Die Handle-Arten, aus der Typtafel (`typtafel::TYPEN`, Art Handle). Die
/// Stelle in der Liste ist die Art im Wert (`u16`) -- nur fuer diesen Lauf,
/// gespeichert wird sie nirgends.
pub fn arten() -> &'static [&'static str] {
    static A: OnceLock<Vec<&'static str>> = OnceLock::new();
    A.get_or_init(|| crate::typtafel::der_art(crate::typtafel::Art::Handle).map(|t| t.name).collect())
}

/// Der Name einer Art (`TYPEOF`, Meldungen).
pub fn name(art: u16) -> &'static str {
    let a = art as usize;
    arten().get(a).copied()
        .or_else(|| a.checked_sub(arten().len()).and_then(crate::nachgeladen::art_name))
        .unwrap_or("HANDLE")
}

/// Die Art zu einem Typnamen (jede Schreibweise), sonst `None`.
pub fn art(typ: &str) -> Option<u16> {
    arten().iter().position(|a| a.eq_ignore_ascii_case(typ)).map(|i| i as u16)
        .or_else(|| crate::nachgeladen::art_von(typ).map(|i| (arten().len() + i) as u16))
}

/// Was der Index ueber die Handles eines Befehls sagt.
#[derive(Default, Debug, PartialEq)]
pub struct Befehl {
    /// Die Art, die er liefert.
    pub liefert: Option<u16>,
    /// Liefert er ein FELD dieser Art (`AS ARRAY OF IMAGE`)? Dann bekommt
    /// jedes Element das Tag (bis 2026.54 blieben sie INTEGER, Bericht 2, A2).
    pub feld: bool,
    /// Die Parameter mit einer Art: (Stelle, Art).
    pub nimmt: Vec<(usize, u16)>,
}

/// Befehle, die einen Wert nur ablegen oder ansehen: ihre Argumente behalten
/// das Tag (ein Handle in einem `ARRAY OF ANY` bleibt ein Handle).
pub const ROH: &[&str] = &[
    "typeof", "__is_typ", "__array_of_type", "array_push", "array_insert", "array_fill",
    "array_index_of", "array_indexof", "array_contains", "array_count", "array_remove_value",
    "mapput", "map_put", "set_add", "set_has", "set_remove", "tuple", "assert_eq", "assert",
    "__comp_iter", "iif", "str$", "str", "print",
];

/// Die Tafel aller Befehle mit Handles, aus den Signaturen im Index
/// (Schluessel klein, wie die Laufzeit Namen sieht).
pub fn tafel() -> &'static FxHashMap<String, Befehl> {
    static T: OnceLock<FxHashMap<String, Befehl>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = FxHashMap::default();
        for (name, sig, _) in crate::compiler::builtin_eintraege() {
            let b = lesen(sig);
            if b.liefert.is_some() || !b.nimmt.is_empty() {
                m.insert(name.to_lowercase(), b);
            }
        }
        m
    })
}

/// Was die Signatur eines Befehls ueber Handles sagt: aus dem Index oder,
/// fuer einen Befehl eines nachgeladenen Moduls, aus dessen Signatur.
pub fn befehl(name: &str) -> Option<&'static Befehl> {
    tafel().get(name).or_else(|| crate::nachgeladen::handle_befehl(name))
}

/// Bit in `liefert` (je Aufrufstelle, `model::handle_merk`): das Ergebnis
/// ist ein Feld, dessen Elemente die Art bekommen.
pub const FELD: usize = 1 << 16;

/// Liefert der Befehl ein Handle? (`model::func_bauen` merkt es sich je
/// Aufrufstelle, damit die Laufzeit nicht bei jedem Aufruf nachschlaegt.)
/// Die Art + 1 (0 = keine), bei einem Feld dazu `FELD`.
pub fn liefert(name: &str) -> usize {
    befehl(name).and_then(|b| b.liefert.map(|a| a as usize + 1 + if b.feld { FELD } else { 0 }))
        .unwrap_or(0)
}

/// Das Ergebnis eines Befehls taggen (`liefert` wie oben).
pub fn taggen(v: crate::value::Value, liefert: usize) -> crate::value::Value {
    use crate::value::{Cells, Value};
    if liefert == 0 { return v; }
    let art = ((liefert & (FELD - 1)) - 1) as u16;
    match v {
        Value::Int(n) if liefert & FELD == 0 && n >= 0 => Value::Handle(art, n),
        Value::Array(a) if liefert & FELD != 0 => {
            {
                let mut f = a.borrow_mut();
                let alt = std::mem::replace(&mut f.cells, Cells::Val(Vec::new()));
                let neu: Vec<Value> = match alt {
                    Cells::Int(v) => v.into_iter().map(|n| if n >= 0 { Value::Handle(art, n) } else { Value::Int(n) }).collect(),
                    Cells::Val(v) => v.into_iter().map(|x| match x { Value::Int(n) if n >= 0 => Value::Handle(art, n), x => x }).collect(),
                    andere => { f.cells = andere; return Value::Array(a.clone()); }
                };
                f.cells = Cells::Val(neu);
            }
            Value::Array(a)
        }
        v => v,
    }
}

/// Eine Signatur lesen: `NAME(a: PDF, b [, c AS XLSX]) AS IMAGE`.
pub fn lesen(sig: &str) -> Befehl {
    let mut b = Befehl::default();
    let Some(auf) = sig.find('(') else { return b };
    // Die schliessende Klammer der Parameterliste (Klammern darin zaehlen).
    let mut tiefe = 0;
    let mut zu = None;
    for (i, c) in sig[auf..].char_indices() {
        match c {
            '(' => tiefe += 1,
            ')' => { tiefe -= 1; if tiefe == 0 { zu = Some(auf + i); break; } }
            _ => {}
        }
    }
    let Some(zu) = zu else { return b };
    let rest = sig[zu + 1..].trim();
    if let Some(t) = rest.strip_prefix("AS ").or_else(|| rest.strip_prefix("->")) {
        let t = t.trim();
        if let Some(e) = t.strip_prefix("ARRAY OF ") {
            b.liefert = art(e.trim());
            b.feld = b.liefert.is_some();
        } else {
            b.liefert = art(t);
        }
    }
    let innen: String = sig[auf + 1..zu].chars().filter(|c| *c != '[' && *c != ']').collect();
    for (i, p) in innen.split(',').enumerate() {
        let p = p.trim();
        let typ = p.split_once(':').map(|(_, t)| t)
            .or_else(|| p.split_once(" AS ").map(|(_, t)| t))
            .map(|t| t.split('=').next().unwrap_or("").trim());
        if let Some(a) = typ.and_then(art) {
            b.nimmt.push((i, a));
        }
    }
    b
}

/// Ein Handle an einem Parameter einer anderen Art ist ein Fehler (die Arten
/// stehen in den Signaturen des Index, `tafel`).
pub fn arten_pruefen(name: &str, a: &[crate::value::Value]) -> Result<(), String> {
    use crate::value::Value;
    if let Some(b) = befehl(name) {
        for &(stelle, soll) in &b.nimmt {
            if let Some(Value::Handle(ist, _)) = a.get(stelle) {
                if *ist != soll { return Err(verwechselt(name, stelle, soll, *ist)); }
            }
        }
    }
    Ok(())
}

/// Ist ein Befehl gescheitert und lag an einem Handle-Parameter ein
/// Wert-Objekt (JSON_HANDLE, SPRITE ...), sagt die Meldung das in der Form
/// einer Verwechslung. Bis 2026.54 hiess es "erwartet INTEGER (Arg 1),
/// erhalten JSON_HANDLE" -- der Befehl will aber ein NET_LISTENER (Bericht 2,
/// A7). Nur im Fehlerweg: der gelungene Aufruf zahlt nichts dafuer.
pub fn wert_statt_handle(name: &str, a: &[crate::value::Value]) -> Option<String> {
    let b = befehl(name)?;
    for &(stelle, soll) in &b.nimmt {
        let v = a.get(stelle)?;
        if crate::typtafel::typ(v.type_name()).is_some_and(|t| t.art == crate::typtafel::Art::Wert) {
            return Some(format!("{}: Argument {} erwartet ein {}-Handle, erhalten {}",
                                name.to_uppercase(), stelle + 1, self::name(soll), v.type_name()));
        }
    }
    None
}

/// Die Arten pruefen und die Handles zu nackten Nummern machen -- so sehen
/// die Befehle sie.
pub fn auspacken(name: &str, a: &[crate::value::Value]) -> Result<Vec<crate::value::Value>, String> {
    arten_pruefen(name, a)?;
    Ok(a.iter().map(|v| v.ohne_handle()).collect())
}

/// Nimmt der Befehl Handles roh (`ROH`)? Eine Menge statt der Liste: das
/// fragt jeder Aufruf mit Handle-Argument.
pub fn roh(name: &str) -> bool {
    static M: OnceLock<FxHashSet<&'static str>> = OnceLock::new();
    M.get_or_init(|| ROH.iter().copied().collect()).contains(name)
}

// ---- Die Handle-Regel (CLAUDE.md, Handles) an EINER Stelle --------------
//
// Bis 2026.54 hatte jede Art ihren eigenen Nachschlage-Helfer mit eigenem
// Satz (rund 25 Wortlaute: „ungueltiges/geschlossenes DB_CONN-Handle“,
// „ungueltiger/geschlossener OSC“, „ungueltiges Uhr-Handle“ ...), und nur die
// Grafik trennte „gab es nie“ von „freigegeben“ (Bericht 2, A4). Jetzt sagen
// alle dasselbe, die Art steht so da, wie `TYPEOF` sie nennt.

/// „ART-Handle“ -- eine Art, die schon `_HANDLE` heisst (MQTT_HANDLE,
/// SERIAL_HANDLE ...), bekommt es nicht ein zweites Mal.
fn handle_wort(art: &str) -> String {
    if art.ends_with("_HANDLE") { art.to_string() } else { format!("{}-Handle", art) }
}

/// „NAME: ungueltiges ART-Handle n“ -- eine Nummer, die es nie gab.
pub fn ungueltig(fn_: &str, art: &str, nr: i64) -> String {
    format!("{}: ungueltiges {} {}", fn_, handle_wort(art), nr)
}

/// „NAME: das ART-Handle n wurde mit FREI freigegeben“ -- das Verb folgt dem
/// Freigeber (`_CLOSE`/`_DISCONNECT` schliessen, `_STOP` stoppt, `_CANCEL`
/// bricht ab).
pub fn frei_meldung(fn_: &str, art: &str, nr: i64, frei: &str) -> String {
    // Der Freigeber heisst, wie ihn ein neues Programm schreibt: hat er
    // einen neuen Namen (namen.rs), steht der da -- bis 2026.54 hiess es
    // nach PDF_FREE „wurde mit PDF_CLOSE geschlossen“ (Bericht 3, D11).
    let neu = crate::namen::neu(&frei.to_ascii_lowercase()).map(|n| n.to_ascii_uppercase());
    let frei: &str = neu.as_deref().unwrap_or(frei);
    let f = frei.to_ascii_uppercase();
    if f.ends_with("_CLOSE") || f.ends_with("_DISCONNECT") || f.ends_with("_CLOSE_RESULT")
        || f.ends_with("_CLOSE_LISTENER") {
        format!("{}: das {} {} wurde mit {} geschlossen", fn_, handle_wort(art), nr, frei)
    } else if f.ends_with("_STOP") {
        format!("{}: das {} {} wurde mit {} gestoppt", fn_, handle_wort(art), nr, frei)
    } else if f.ends_with("_CANCEL") {
        format!("{}: das {} {} wurde mit {} abgebrochen", fn_, handle_wort(art), nr, frei)
    } else {
        format!("{}: das {} {} wurde mit {} freigegeben", fn_, handle_wort(art), nr, frei)
    }
}

/// Ein Platz in einem Vorrat mit Grabsteinen (`None` = freigegeben).
#[cfg_attr(not(any(feature = "graphics", feature = "net", feature = "db", feature = "serial", feature = "usb", feature = "bt", feature = "video")), allow(dead_code))]
pub fn griff<'a, T>(vorrat: &'a [Option<T>], nr: i64, fn_: &str, art: &str, frei: &str) -> Result<&'a T, String> {
    match (nr >= 0).then(|| vorrat.get(nr as usize)).flatten() {
        None => Err(ungueltig(fn_, art, nr)),
        Some(None) => Err(frei_meldung(fn_, art, nr, frei)),
        Some(Some(t)) => Ok(t),
    }
}

/// Wie `griff`, veraenderbar.
pub fn griff_mut<'a, T>(vorrat: &'a mut [Option<T>], nr: i64, fn_: &str, art: &str, frei: &str) -> Result<&'a mut T, String> {
    if nr < 0 || nr as usize >= vorrat.len() { return Err(ungueltig(fn_, art, nr)); }
    match vorrat[nr as usize].as_mut() {
        None => Err(frei_meldung(fn_, art, nr, frei)),
        Some(t) => Ok(t),
    }
}

/// Freigeben nach der Regel: still, auch doppelt; nur eine Nummer, die es nie
/// gab, ist ein Fehler. Liefert, was frei wurde (`None`: war es schon).
pub fn freigeben<T>(vorrat: &mut [Option<T>], nr: i64, fn_: &str, art: &str) -> Result<Option<T>, String> {
    if nr < 0 || nr as usize >= vorrat.len() { return Err(ungueltig(fn_, art, nr)); }
    Ok(vorrat[nr as usize].take())
}

/// Fuer Zustandsabfragen (`*_IS_CONNECTED`, `*_IS_OPEN`): eine geschlossene
/// Nummer ist `None` (die Abfrage sagt FALSE), eine, die es nie gab, ist ein
/// Fehler -- dieselbe Regel wie bei den gui-Grabsteinen. Bis 2026.54 sagte
/// MQTT bei nie vergeben Fehler und nach dem Schliessen FALSE, NET und WS
/// immer Fehler, SERIAL und FIRMATA immer FALSE (Bericht 2, A5).
pub fn zustand<'a, T>(vorrat: &'a [Option<T>], nr: i64, fn_: &str, art: &str) -> Result<Option<&'a T>, String> {
    if nr < 0 || nr as usize >= vorrat.len() { return Err(ungueltig(fn_, art, nr)); }
    Ok(vorrat[nr as usize].as_ref())
}

/// Wie `zustand`, veraenderbar (eine Abfrage, die nachsieht, ob die
/// Gegenseite noch da ist, liest dabei).
#[cfg_attr(not(feature = "net"), allow(dead_code))]
pub fn zustand_mut<'a, T>(vorrat: &'a mut [Option<T>], nr: i64, fn_: &str, art: &str) -> Result<Option<&'a mut T>, String> {
    if nr < 0 || nr as usize >= vorrat.len() { return Err(ungueltig(fn_, art, nr)); }
    Ok(vorrat[nr as usize].as_mut())
}

/// Dieselbe Regel fuer einen Vorrat mit Frei-Merkern (`frei[i]` = freigegeben).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub fn griff_merker(fn_: &str, art: &str, frei_befehl: &str, nr: i64, frei: &[bool]) -> Result<usize, String> {
    if nr < 0 || nr as usize >= frei.len() { return Err(ungueltig(fn_, art, nr)); }
    if frei[nr as usize] { return Err(frei_meldung(fn_, art, nr, frei_befehl)); }
    Ok(nr as usize)
}

/// Ein Handle an einem Parameter einer anderen Art.
pub fn verwechselt(fn_: &str, stelle: usize, soll: u16, ist: u16) -> String {
    format!("{}: Argument {} erwartet ein {}-Handle, erhalten ein {}-Handle",
            fn_.to_uppercase(), stelle + 1, name(soll), name(ist))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signaturen_lesen() {
        let b = lesen("PDF_TEXT(p: PDF, x, y, text$) AS INTEGER");
        assert_eq!(b, Befehl { liefert: None, feld: false, nimmt: vec![(0, art("pdf").unwrap())] });
        let b = lesen("XLSX_NEW(sheet: STRING = \"Tabelle1\") AS XLSX");
        assert_eq!(b.liefert, art("XLSX"));
        assert_eq!(lesen("SMTP_NEW() -> SMTP").liefert, art("SMTP"));
        let b = lesen("IMAGE_DRAW(img AS IMAGE, x [, y: Zahl = 0, ziel: IMAGE])");
        assert_eq!(b.nimmt, vec![(0, art("image").unwrap()), (3, art("image").unwrap())]);
        assert_eq!(lesen("ABS(x)"), Befehl::default());
        let b = lesen("IMAGE_LOAD_GIF(path$) AS ARRAY OF IMAGE");
        assert_eq!((b.liefert, b.feld), (art("image"), true));
    }

    #[test]
    fn jede_art_ist_ein_typ() {
        // Jede Art muss als Typ deklarierbar sein (DIM x AS PDF) -- sonst
        // liefert TYPEOF einen Namen, den das Programm nicht schreiben kann.
        for a in arten() {
            let t = a.to_lowercase();
            let bekannt = crate::preprocess::modul_typen().any(|m| m == t)
                || crate::typtafel::typ(&t).is_some_and(|x| x.module.is_empty());
            assert!(bekannt, "{} ist kein Typ", a);
            assert!(crate::value::wert_typ(&t).is_none(), "{} ist ein Werttyp", a);
        }
        assert!(arten().len() < u16::MAX as usize);
        assert_eq!(arten().len(), 52, "eine Art mehr oder weniger -- gewollt?");
        // AUDIO_CHANNEL ist keine eigene Art: ein Kanal IST die Nummer seines
        // Klangs (`audio::ch_play`), beide Namen meinen dasselbe Ding.
        assert!(art("audio_channel").is_none());
    }
}
