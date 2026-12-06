//! Nachladbare Module (docs/intern/entwurf-module.md, Handbuch
//! docs/module-eigene.md): eine dynamische Bibliothek mit `dh_modul_v1`
//! (Schnittstelle in `rust/drachenhauch_modul`) bringt Befehle und
//! Handle-Arten mit, ohne dass dhrt neu gebaut wird.
//!
//! Geladen wird beim `IMPORT` (`preprocess`), und zwar VOR dem Uebersetzen:
//! der Compiler kennt danach die Befehle samt Signatur (Argumentzahl,
//! benannte Argumente, Handle-Arten), `DIM c AS COUNTER` den Typ. Eine .dhc
//! nennt ihre Module (`"nachgeladen"`), `model::load_program` laedt sie vor
//! dem Lauf neu -- neben der Exe, im Arbeitsordner oder in dessen `pakete/`.
//!
//! Das Register ist eines je Prozess (wie die Bibliotheken von FFI) und
//! waechst nur: ein Befehl, eine Art bleibt, bis der Prozess endet. So sind
//! die Nummern der Arten (`Value::Handle`) fuer den ganzen Lauf fest.
//!
//! Die Befehle laufen in der Familie `nachgeladen` von `Vm::familie_rufen`;
//! sie sagen nur am Namen ab (CLAUDE.md, Regel 6). Wer Drachenhauch-Code
//! ruft (FUNCREF-Parameter oder `ruft_code!`), bleibt aus dem
//! Maschinencode (`ruft_code`).

use std::collections::HashMap;
use std::ffi::{c_void, CStr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use drachenhauch_modul as abi;

use crate::value::Value;

/// Ein Befehl eines Moduls.
struct Befehl {
    /// gross, wie in Meldungen (`COUNTER_ADD`)
    anzeige: String,
    signatur: String,
    rufen: abi::DhBefehlFn,
    /// erste Art des Moduls im Register und wie viele es hat
    art_basis: usize,
    art_anzahl: usize,
    arity: Option<(usize, usize)>,
    params: Option<&'static (Vec<crate::compiler::BuiltinParam>, bool)>,
    handles: &'static crate::handle::Befehl,
    /// Kurzbeschreibung deutsch und englisch (Schnittstelle 2, `dh_modul_doku`).
    doku: Option<(String, String)>,
    /// Der Befehl ruft Drachenhauch-Code: ein Parameter `AS FUNCREF` in der
    /// Signatur oder ein Eintrag in `dh_modul_ruft_code` (`ruft_code`).
    #[cfg_attr(not(feature = "jit"), allow(dead_code))]
    ruft_code: bool,
}

/// Eine Handle-Art eines Moduls samt Vorrat (Zeiger; `None` = Grabstein).
struct Art {
    name: &'static str,
    frei_befehl: String,
    frei: Option<unsafe extern "C" fn(*mut c_void)>,
    vorrat: Vec<Option<usize>>,
}

struct Modul {
    name: String,
    pfad: PathBuf,
    arten: Vec<String>,
    /// Die Bibliothek bleibt geladen, solange der Prozess laeuft.
    #[cfg(feature = "ffi")]
    _lib: Option<libloading::Library>,
}

#[derive(Default)]
struct Register {
    module: Vec<Modul>,
    befehle: HashMap<String, Befehl>,
    arten: Vec<Art>,
}

fn register() -> &'static Mutex<Register> {
    static R: OnceLock<Mutex<Register>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Register::default()))
}

fn sperren() -> std::sync::MutexGuard<'static, Register> {
    register().lock().unwrap_or_else(|e| e.into_inner())
}

/// Ist ueberhaupt ein Modul geladen? Ohne fragt niemand das Register --
/// so zahlt ein Programm ohne eigene Module nichts.
static GELADEN: AtomicBool = AtomicBool::new(false);

fn schluessel(name: &str) -> String { name.to_ascii_lowercase() }

/// Den Befehl unter dem Namen, wie der Compiler ihn ruft (klein, mit oder
/// ohne `$`).
fn finden<'a>(r: &'a Register, name: &str) -> Option<&'a Befehl> {
    let low = schluessel(name);
    r.befehle.get(&low).or_else(|| match low.strip_suffix('$') {
        Some(o) => r.befehle.get(o),
        None => r.befehle.get(&format!("{}$", low)),
    })
}

/// Kennt ein geladenes Modul diesen Befehl?
pub fn kennt(name: &str) -> bool {
    GELADEN.load(Ordering::Relaxed) && finden(&sperren(), name).is_some()
}

/// (min, max) Argumente nach der Signatur.
pub fn arity(name: &str) -> Option<(usize, usize)> {
    if !GELADEN.load(Ordering::Relaxed) { return None; }
    finden(&sperren(), name).and_then(|b| b.arity)
}

/// Die Parameter (benannte Argumente).
pub fn params(name: &str) -> Option<&'static (Vec<crate::compiler::BuiltinParam>, bool)> {
    if !GELADEN.load(Ordering::Relaxed) { return None; }
    finden(&sperren(), name).and_then(|b| b.params)
}

/// Signatur und Kurzbeschreibung (deutsch, englisch) fuer Hover und F1.
pub fn doku(name: &str) -> Option<(String, String, String)> {
    if !GELADEN.load(Ordering::Relaxed) { return None; }
    finden(&sperren(), name).map(|b| {
        let (de, en) = b.doku.clone().unwrap_or_default();
        (b.signatur.clone(), de, en)
    })
}

/// Alle Befehle geladener Module (Name gross) -- die Vervollstaendigung.
pub fn befehle() -> Vec<String> {
    if !GELADEN.load(Ordering::Relaxed) { return Vec::new(); }
    let mut v: Vec<String> = sperren().befehle.values().map(|b| b.anzeige.clone()).collect();
    v.sort();
    v
}

/// Hilfe und Meldungen eines Moduls eintragen (`dh_modul_doku`). Ein Name,
/// den das Modul nicht hat, ist ein Fehler -- sonst stuende die Hilfe still
/// neben dem Befehl.
///
/// # Safety
/// `t` und alles, worauf es zeigt, lebt so lange wie die Bibliothek.
unsafe fn doku_eintragen(t: &abi::DhDokuTafel, modul: &str) -> Result<(), String> {
    let mut texte = Vec::new();
    for i in 0..t.n_befehle {
        let d = &*t.befehle.add(i);
        let n = c_text(d.name, "der Name in der Hilfe")?;
        let de = c_text(d.de, "die deutsche Hilfe")?;
        let en = c_text(d.en, "die englische Hilfe")?;
        texte.push((n, de, en));
    }
    let mut meldungen = Vec::new();
    for i in 0..t.n_meldungen {
        let m = &*t.meldungen.add(i);
        meldungen.push((c_text(m.de, "eine deutsche Meldung")?, c_text(m.en, "eine englische Meldung")?));
    }
    {
        let mut reg = sperren();
        for (n, de, en) in texte {
            match reg.befehle.get_mut(&schluessel(&n)) {
                Some(b) => b.doku = Some((de, en)),
                None => return Err(format!("die Hilfe von '{}' nennt den Befehl {}, den es nicht hat", modul, n)),
            }
        }
    }
    crate::meldung::vorlagen_dazu(&meldungen);
    Ok(())
}

/// Die Befehle eines Moduls, die gehaltene Funktionen rufen
/// (`dh_modul_ruft_code`, Schnittstelle 3). Ein Name, den das Modul nicht
/// hat, ist ein Fehler.
///
/// # Safety
/// `t` und alles, worauf es zeigt, lebt so lange wie die Bibliothek.
#[cfg_attr(not(feature = "ffi"), allow(dead_code))] // nur das Laden einer Bibliothek fragt
unsafe fn ruft_code_eintragen(t: &abi::DhNamen, modul: &str) -> Result<(), String> {
    let mut namen = Vec::new();
    for i in 0..t.n {
        namen.push(c_text(*t.namen.add(i), "ein Name in ruft_code!")?);
    }
    let mut reg = sperren();
    for n in namen {
        match reg.befehle.get_mut(&schluessel(&n)) {
            Some(b) => b.ruft_code = true,
            None => return Err(format!("ruft_code! von '{}' nennt den Befehl {}, den es nicht hat", modul, n)),
        }
    }
    Ok(())
}

/// Die Signatur (fuer " -- Aufruf: ...").
pub fn signatur(name: &str) -> Option<String> {
    if !GELADEN.load(Ordering::Relaxed) { return None; }
    finden(&sperren(), name).map(|b| b.signatur.clone())
}

/// Was die Signatur ueber Handles sagt (`handle::befehl`).
pub fn handle_befehl(name: &str) -> Option<&'static crate::handle::Befehl> {
    if !GELADEN.load(Ordering::Relaxed) { return None; }
    finden(&sperren(), name).map(|b| b.handles)
}

/// Der Name der Art `nr` (gezaehlt ab der ersten nachgeladenen).
pub fn art_name(nr: usize) -> Option<&'static str> {
    if !GELADEN.load(Ordering::Relaxed) { return None; }
    sperren().arten.get(nr).map(|a| a.name)
}

/// Die Nummer einer nachgeladenen Art zu einem Typnamen (jede Schreibweise).
pub fn art_von(typ: &str) -> Option<usize> {
    if !GELADEN.load(Ordering::Relaxed) { return None; }
    sperren().arten.iter().position(|a| a.name.eq_ignore_ascii_case(typ))
}

/// Die Typen (klein), die ein geladenes Modul mitbringt (`compile_env`).
pub fn typen(modul: &str) -> Vec<String> {
    if !GELADEN.load(Ordering::Relaxed) { return Vec::new(); }
    sperren().module.iter().filter(|m| m.name == modul)
        .flat_map(|m| m.arten.iter().map(|a| a.to_lowercase())).collect()
}

/// Ist `name` ein geladenes Modul?
pub fn ist_modul(name: &str) -> bool {
    GELADEN.load(Ordering::Relaxed) && sperren().module.iter().any(|m| m.name.eq_ignore_ascii_case(name))
}

/// Die Datei eines geladenen Moduls (`--export` nimmt sie mit).
pub fn pfad(name: &str) -> Option<PathBuf> {
    sperren().module.iter().find(|m| m.name.eq_ignore_ascii_case(name)).map(|m| m.pfad.clone())
}

/// Die Beilagen eines Moduls, dessen Bibliothek bei `bibliothek` liegt:
/// Ordner oder Dateien, die die `paket.json` des Moduls unter `"beilagen"`
/// nennt (`["gtk4"]` -- die GTK-Laufzeit, die das Modul neben sich sucht).
/// Die paket.json liegt neben der Bibliothek oder, wenn die Bibliothek im
/// Unterordner ihres Systems steckt (`windows-x86_64/`), eine Stufe hoeher.
/// Gesucht wird jede Beilage erst neben der Bibliothek, dann neben der
/// paket.json. Je Beilage (Name, Fundort oder None). Ohne paket.json oder
/// ohne den Eintrag: keine.
pub fn beilagen_von(bibliothek: &Path) -> Result<Vec<(String, Option<PathBuf>)>, String> {
    let Some(neben) = bibliothek.parent() else { return Ok(Vec::new()) };
    let mut json = neben.join(crate::paket::PAKET_JSON);
    if !json.is_file() && neben.file_name().map(|n| n.to_string_lossy() == plattform()).unwrap_or(false) {
        if let Some(oben) = neben.parent() { json = oben.join(crate::paket::PAKET_JSON); }
    }
    if !json.is_file() { return Ok(Vec::new()); }
    let text = std::fs::read_to_string(&json).map_err(|e| format!("{}: {}", json.display(), e))?;
    let wert: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", json.display(), e))?;
    let Some(liste) = wert.get("beilagen") else { return Ok(Vec::new()) };
    let Some(liste) = liste.as_array() else {
        return Err(format!("{}: \"beilagen\" ist keine Liste von Namen", json.display()));
    };
    let wurzel = json.parent().unwrap_or(neben);
    let mut aus = Vec::new();
    for b in liste {
        let Some(name) = b.as_str() else {
            return Err(format!("{}: \"beilagen\" ist keine Liste von Namen", json.display()));
        };
        // Nur Wege nach unten: eine Beilage darf nichts ausserhalb des
        // Pakets mitnehmen, und im Ziel landet sie unter demselben Namen.
        let weg = Path::new(name);
        if name.is_empty() || !weg.components().all(|k| matches!(k, std::path::Component::Normal(_))) {
            return Err(format!("{}: die Beilage \"{}\" ist kein Weg nach unten (absoluter Pfad oder ..)",
                               json.display(), name));
        }
        let fund = [neben.join(weg), wurzel.join(weg)].into_iter().find(|p| p.exists());
        aus.push((name.to_string(), fund));
    }
    Ok(aus)
}

/// Die Beilagen eines geladenen Moduls (`--export` nimmt sie mit).
pub fn beilagen(name: &str) -> Result<Vec<(String, Option<PathBuf>)>, String> {
    match pfad(name) {
        Some(p) => beilagen_von(&p),
        None => Ok(Vec::new()),
    }
}

// ------------------------------------------------------------- Aufruf

/// Was ein Befehl eines Moduls von der laufenden VM braucht: Rueckrufe
/// (Schnittstelle 2b) und Bilder (2e). `Vm` setzt es um; ohne VM (Tests)
/// sagt jede Methode, dass es das hier nicht gibt.
pub trait Wirt {
    /// Eine Funktion des Programms rufen (`Vm::wert_rufen`).
    fn rufen(&mut self, f: &Value, args: Vec<Value>, kontext: &str) -> Result<Value, String>;
    /// Die Punkte des Bildes `nr` als RGBA an `f` (`Graphics::image_punkte_zugriff`).
    fn bild(&mut self, nr: i64, kontext: &str, schreiben: bool,
            f: &mut dyn FnMut(&mut [u8], i32, i32)) -> Result<(), String>;
    /// Ein neues, durchsichtiges Bild; liefert seine Nummer.
    fn bild_neu(&mut self, w: i32, h: i32, kontext: &str) -> Result<i64, String>;
    /// Einen eingebauten Befehl beim Namen rufen (Schnittstelle 4,
    /// `befehl_rufen`); `name` so, wie das Modul ihn schreibt.
    fn befehl(&mut self, name: &str, args: Vec<Value>, kontext: &str) -> Result<Value, String> {
        let _ = (name, args);
        Err(format!("{}: Befehle der Laufzeit gibt es hier nicht", kontext))
    }
}

/// Ein Aufruf, wie die Funktionen von `DhApi` ihn sehen.
struct Ruf<'a> {
    name: &'a str,
    args: &'a [Value],
    art_basis: usize,
    art_anzahl: usize,
    ergebnis: Value,
    fehler: Option<String>,
    /// Elemente, die das Modul gelesen hat (`element`, `schluessel`): ihre
    /// Texte muessen bis zum Ende des Aufrufs leben.
    halter: Vec<Value>,
    /// Die laufende VM: Rueckrufe (2b) und Bilder (2e); nur waehrend dieses
    /// Aufrufs gueltig.
    wirt: &'a mut dyn Wirt,
    /// Darf der Befehl Drachenhauch-Code rufen (FUNCREF-Parameter oder
    /// `ruft_code!`)? Sonst sind `rufen` und `rufen_gehalten` ein Fehler.
    ruft_code: bool,
}

thread_local! {
    /// Die laufenden Aufrufe von Modul-Befehlen in diesem Faden, innerster
    /// zuletzt (Schnittstelle 3). Ein Rueckruf kann einen Befehl desselben
    /// Moduls rufen; das Modul benutzt dann nur den innersten `DhRuf`.
    static LAUFEND: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Der Aufruf `r`, wenn er der innerste laufende ist. Sonst (ein aeusserer
/// `DhRuf`, waehrend ein innerer Befehl laeuft, oder einer, der vorbei ist)
/// `None` -- der Fehler steht dann am innersten Aufruf, falls einer laeuft.
unsafe fn oben<'a>(r: *mut abi::DhRuf) -> Option<&'a mut Ruf<'a>> {
    let top = LAUFEND.with(|l| l.borrow().last().copied());
    match top {
        Some(t) if t == r as usize => Some(&mut *(r as *mut Ruf)),
        Some(t) => {
            let innen = &mut *(t as *mut Ruf);
            if innen.fehler.is_none() {
                innen.fehler = Some(format!(
                    "{}: das Modul benutzt den Aufruf eines anderen Befehls, waehrend {} laeuft -- es darf nur den innersten benutzen",
                    innen.name, innen.name));
            }
            None
        }
        None => None,
    }
}

unsafe fn text_von(p: *const u8, n: usize) -> String {
    if p.is_null() || n == 0 { return String::new(); }
    String::from_utf8_lossy(std::slice::from_raw_parts(p, n)).into_owned()
}

/// Die Art im Wert (`Value::Handle`): hinter den eingebauten.
fn wert_art(global: usize) -> u16 { (crate::handle::arten().len() + global) as u16 }

unsafe extern "C" fn gib_ganz(r: *mut abi::DhRuf, n: i64) { if let Some(ruf) = oben(r) { ruf.ergebnis = Value::Int(n); } }
unsafe extern "C" fn gib_zahl(r: *mut abi::DhRuf, x: f64) { if let Some(ruf) = oben(r) { ruf.ergebnis = Value::Float(x); } }
unsafe extern "C" fn gib_bool(r: *mut abi::DhRuf, b: i32) { if let Some(ruf) = oben(r) { ruf.ergebnis = Value::Bool(b != 0); } }
unsafe extern "C" fn gib_text(r: *mut abi::DhRuf, p: *const u8, n: usize) {
    if let Some(ruf) = oben(r) { ruf.ergebnis = Value::str_rc(&text_von(p, n)); }
}

unsafe extern "C" fn gib_handle(r: *mut abi::DhRuf, art: u32, zeiger: *mut c_void) {
    let Some(ruf) = oben(r) else { return };
    if art as usize >= ruf.art_anzahl {
        ruf.fehler = Some(format!("{}: das Modul gibt ein Handle der Art {} zurueck, es hat {} Arten",
                                  ruf.name, art, ruf.art_anzahl));
        return;
    }
    let global = ruf.art_basis + art as usize;
    let nr = vergeben(global, zeiger);
    ruf.ergebnis = Value::Handle(wert_art(global), nr);
}

/// Eine neue Nummer der Art `global` fuer `zeiger`.
fn vergeben(global: usize, zeiger: *mut c_void) -> i64 {
    let mut reg = sperren();
    let vorrat = &mut reg.arten[global].vorrat;
    vorrat.push(Some(zeiger as usize));
    (vorrat.len() - 1) as i64
}

// ------------------------------------------------------------- Schnittstelle 3: Handle-Nummern

/// Die Art `art` des Moduls im Register, oder der Fehler (gesetzt).
fn art_global(ruf: &mut Ruf, art: u32) -> Option<usize> {
    if art as usize >= ruf.art_anzahl {
        ruf.fehler = Some(format!("{}: das Modul fragt nach der Art {}, es hat {} Arten", ruf.name, art, ruf.art_anzahl));
        return None;
    }
    Some(ruf.art_basis + art as usize)
}

unsafe extern "C" fn handle_anlegen(r: *mut abi::DhRuf, art: u32, zeiger: *mut c_void) -> i64 {
    let Some(ruf) = oben(r) else { return -1 };
    let Some(global) = art_global(ruf, art) else { return -1 };
    vergeben(global, zeiger)
}

unsafe extern "C" fn gib_handle_nr(r: *mut abi::DhRuf, art: u32, nr: i64) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(global) = art_global(ruf, art) else { return 0 };
    let geprueft = {
        let reg = sperren();
        let a = &reg.arten[global];
        crate::handle::griff(&a.vorrat, nr, ruf.name, a.name, &a.frei_befehl).map(|_| ())
    };
    match geprueft {
        Ok(()) => { ruf.ergebnis = Value::Handle(wert_art(global), nr); 1 }
        Err(e) => { ruf.fehler = Some(e); 0 }
    }
}

unsafe extern "C" fn handle_suchen(r: *mut abi::DhRuf, art: u32, zeiger: *const c_void) -> i64 {
    let Some(ruf) = oben(r) else { return -1 };
    let Some(global) = art_global(ruf, art) else { return -1 };
    let reg = sperren();
    reg.arten[global].vorrat.iter().position(|z| *z == Some(zeiger as usize)).map(|i| i as i64).unwrap_or(-1)
}

/// Die Nummer am Argument `stelle`, oder der Fehler (gesetzt).
fn nummer(ruf: &mut Ruf, stelle: usize, art_name: &str) -> Option<i64> {
    match ruf.args.get(stelle) {
        Some(Value::Int(n)) | Some(Value::Handle(_, n)) => Some(*n),
        Some(v) => { ruf.fehler = Some(crate::argument::erwartet(ruf.name, art_name, Some(stelle + 1), v)); None }
        None => { ruf.fehler = Some(crate::argument::fehlt(ruf.name, stelle + 1)); None }
    }
}

unsafe extern "C" fn handle(r: *mut abi::DhRuf, stelle: usize, art: u32) -> *mut c_void {
    let Some(ruf) = oben(r) else { return std::ptr::null_mut() };
    if art as usize >= ruf.art_anzahl {
        ruf.fehler = Some(format!("{}: das Modul fragt nach der Art {}, es hat {} Arten", ruf.name, art, ruf.art_anzahl));
        return std::ptr::null_mut();
    }
    let global = ruf.art_basis + art as usize;
    let (art_name, frei_befehl) = {
        let reg = sperren();
        (reg.arten[global].name, reg.arten[global].frei_befehl.clone())
    };
    let Some(nr) = nummer(ruf, stelle, art_name) else { return std::ptr::null_mut() };
    let reg = sperren();
    match crate::handle::griff(&reg.arten[global].vorrat, nr, ruf.name, art_name, &frei_befehl) {
        Ok(p) => *p as *mut c_void,
        Err(e) => { ruf.fehler = Some(e); std::ptr::null_mut() }
    }
}

unsafe extern "C" fn handle_frei(r: *mut abi::DhRuf, stelle: usize, art: u32) -> i32 {
    let Some(ruf) = oben(r) else { return -1 };
    if art as usize >= ruf.art_anzahl {
        ruf.fehler = Some(format!("{}: das Modul fragt nach der Art {}, es hat {} Arten", ruf.name, art, ruf.art_anzahl));
        return -1;
    }
    let global = ruf.art_basis + art as usize;
    let art_name = sperren().arten[global].name;
    let Some(nr) = nummer(ruf, stelle, art_name) else { return -1 };
    let (frei, zeiger) = {
        let mut reg = sperren();
        let a = &mut reg.arten[global];
        match crate::handle::freigeben(&mut a.vorrat, nr, ruf.name, art_name) {
            Ok(z) => (a.frei, z),
            Err(e) => { ruf.fehler = Some(e); return -1; }
        }
    };
    match zeiger {
        // Freigegeben wird ausserhalb der Sperre: `frei` ist fremder Code.
        Some(p) => { if let Some(f) = frei { f(p as *mut c_void); } 1 }
        None => 0,
    }
}

unsafe extern "C" fn fehler(r: *mut abi::DhRuf, p: *const u8, n: usize) {
    let Some(ruf) = oben(r) else { return };
    let t = text_von(p, n);
    let vorn = format!("{}:", ruf.name);
    ruf.fehler = Some(if t.starts_with(&vorn) { t } else { format!("{} {}", vorn, t) });
}

unsafe extern "C" fn fehler_typ(r: *mut abi::DhRuf, stelle: usize, p: *const u8, n: usize) {
    let Some(ruf) = oben(r) else { return };
    let was = text_von(p, n);
    ruf.fehler = Some(match ruf.args.get(stelle) {
        Some(v) => crate::argument::erwartet(ruf.name, &was, Some(stelle + 1), v),
        None => crate::argument::fehlt(ruf.name, stelle + 1),
    });
}

// ------------------------------------------------------------- Werte hinueber

const LEER: abi::DhArg = abi::DhArg { typ: abi::typ::NIL, _frei: 0, ganz: 0, zahl: 0.0, text: std::ptr::null(), laenge: 0 };

/// Ein Wert als `DhArg`. Texte und Bytes zeigen in den Wert selbst -- er
/// lebt bis zum Ende des Aufrufs (`a` bzw. `Ruf::halter`).
fn arg_von(v: &Value) -> abi::DhArg {
    let mut x = LEER;
    match v {
        Value::Nil => {}
        Value::Bool(b) => { x.typ = abi::typ::BOOLEAN; x.ganz = *b as i64; }
        Value::Int(n) | Value::Handle(_, n) => { x.typ = abi::typ::INTEGER; x.ganz = *n; }
        Value::Float(f) => { x.typ = abi::typ::FLOAT; x.zahl = *f; }
        Value::Str(s) => { x.typ = abi::typ::STRING; x.text = s.as_ptr(); x.laenge = s.len(); }
        // Schnittstelle 2c: Felder, MAPs, Bytes.
        Value::Array(f) => { x.typ = abi::typ::FELD; x.ganz = f.borrow().cells.len() as i64; }
        Value::Map(m) => { x.typ = abi::typ::MAP; x.ganz = m.borrow().len() as i64; }
        Value::Buffer(b) => { let b = b.borrow(); x.typ = abi::typ::BYTES; x.text = b.as_ptr(); x.laenge = b.len(); }
        Value::FuncRef(_) | Value::BoundMethod(_) | Value::Closure(_) => { x.typ = abi::typ::FUNKTION; }
        // Ab 4: ein Tupel nennt seine Laenge (`wert_element`).
        Value::Tuple(t) => { let tn = v.type_name(); x.typ = abi::typ::ANDERES; x.ganz = t.len() as i64; x.text = tn.as_ptr(); x.laenge = tn.len(); }
        // type_name ist 'static: der Zeiger bleibt gueltig.
        andere => { let tn = andere.type_name(); x.typ = abi::typ::ANDERES; x.text = tn.as_ptr(); x.laenge = tn.len(); }
    }
    x
}

/// Ein Argument des Moduls an eine Funktion des Programms: wie `wert_von`,
/// dazu Handles des Moduls (Schnittstelle 3). Eine Art, die das Modul nicht
/// hat, ist ein Fehler.
unsafe fn arg_ans_programm(ruf: &Ruf, a: &abi::DhArg) -> Result<Value, String> {
    if a.typ == abi::typ::HANDLE {
        if a._frei as usize >= ruf.art_anzahl {
            return Err(format!("{}: das Modul uebergibt ein Handle der Art {}, es hat {} Arten",
                               ruf.name, a._frei, ruf.art_anzahl));
        }
        return Ok(Value::Handle(wert_art(ruf.art_basis + a._frei as usize), a.ganz));
    }
    Ok(wert_von(a))
}

/// Ein `DhArg` des Moduls als Wert (fuer `gib_feld`/`gib_map`).
unsafe fn wert_von(a: &abi::DhArg) -> Value {
    match a.typ {
        abi::typ::BOOLEAN => Value::Bool(a.ganz != 0),
        abi::typ::INTEGER => Value::Int(a.ganz),
        abi::typ::FLOAT => Value::Float(a.zahl),
        abi::typ::STRING => Value::str_rc(text_von(a.text, a.laenge)),
        _ => Value::Nil,
    }
}

fn typname(t: u32) -> Option<&'static str> {
    match t {
        abi::typ::INTEGER => Some("integer"),
        abi::typ::FLOAT => Some("float"),
        abi::typ::BOOLEAN => Some("boolean"),
        abi::typ::STRING => Some("string"),
        _ => None,
    }
}

/// Element `i` des Felds bzw. Wert des Eintrags `i` der MAP am Argument
/// `stelle`.
unsafe extern "C" fn element(r: *mut abi::DhRuf, stelle: usize, i: usize, aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let w = match ruf.args.get(stelle) {
        Some(Value::Array(f)) => {
            let f = f.borrow();
            if i >= f.cells.len() { None } else { Some(f.cells.get(i)) }
        }
        Some(Value::Map(m)) => m.borrow().entries().get_index(i).map(|(_, v)| v.clone()),
        Some(v) => {
            ruf.fehler = Some(crate::argument::erwartet(ruf.name, "ARRAY oder MAP", Some(stelle + 1), v));
            return 0;
        }
        None => { ruf.fehler = Some(crate::argument::fehlt(ruf.name, stelle + 1)); return 0; }
    };
    let Some(w) = w else {
        ruf.fehler = Some(format!("{}: Argument {} hat kein Element {}", ruf.name, stelle + 1, i));
        return 0;
    };
    *aus = verweis_geben(ruf, w);
    1
}

/// Ein Wert der Laufzeit fuer das Modul: in `halter` (lebt bis zum Ende des
/// Aufrufs) und als `DhArg` mit Verweis (Schnittstelle 4).
fn verweis_geben(ruf: &mut Ruf, v: Value) -> abi::DhArg {
    ruf.halter.push(v);
    let mut a = arg_von(ruf.halter.last().expect("eben abgelegt"));
    a._frei = (ruf.args.len() + ruf.halter.len()) as u32;
    a
}

/// Der Wert, auf den ein `DhArg` des Moduls verweist: Verweise 1..=n sind
/// die Argumente, darueber `halter`.
fn verweis_wert(ruf: &Ruf, r: u32) -> Option<Value> {
    let r = r as usize;
    if r == 0 { return None; }
    if r <= ruf.args.len() { return ruf.args.get(r - 1).cloned(); }
    ruf.halter.get(r - 1 - ruf.args.len()).cloned()
}

/// Ein `DhArg` des Moduls als Wert, nach den Regeln von Schnittstelle 4:
/// ein Handle des Moduls, ein Verweis, ein einfacher Wert, Bytes.
unsafe fn wert_aus(ruf: &Ruf, a: &abi::DhArg) -> Result<Value, String> {
    if a.typ == abi::typ::HANDLE { return arg_ans_programm(ruf, a); }
    if a._frei != 0 {
        return verweis_wert(ruf, a._frei).ok_or_else(|| format!(
            "{}: das Modul verweist auf den Wert {}, den es in diesem Aufruf nicht gibt", ruf.name, a._frei));
    }
    match a.typ {
        abi::typ::NIL | abi::typ::BOOLEAN | abi::typ::INTEGER | abi::typ::FLOAT | abi::typ::STRING => Ok(wert_von(a)),
        abi::typ::BYTES => {
            let b = if a.laenge == 0 || a.text.is_null() { Vec::new() } else { std::slice::from_raw_parts(a.text, a.laenge).to_vec() };
            Ok(Value::Buffer(std::rc::Rc::new(std::cell::RefCell::new(b))))
        }
        t => Err(format!("{}: das Modul gibt einen Wert der Art {} ohne Verweis -- Felder, MAPs und Objekte gehen nur als Verweis (Schnittstelle 4)", ruf.name, t)),
    }
}

/// Mehrere `DhArg` des Moduls als Werte; der Fehler ist gesetzt.
unsafe fn werte_aus(ruf: &mut Ruf, p: *const abi::DhArg, n: usize) -> Option<Vec<Value>> {
    let roh = if n == 0 || p.is_null() { &[][..] } else { std::slice::from_raw_parts(p, n) };
    let mut v = Vec::with_capacity(roh.len());
    for a in roh {
        match wert_aus(ruf, a) {
            Ok(w) => v.push(w),
            Err(e) => { ruf.fehler = Some(e); return None; }
        }
    }
    Some(v)
}

/// Schluessel des Eintrags `i` der MAP am Argument `stelle`.
unsafe extern "C" fn map_schluessel(r: *mut abi::DhRuf, stelle: usize, i: usize, aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let k = match ruf.args.get(stelle) {
        Some(Value::Map(m)) => m.borrow().entries().get_index(i).map(|(k, _)| k.clone()),
        Some(v) => { ruf.fehler = Some(crate::argument::erwartet(ruf.name, "MAP", Some(stelle + 1), v)); return 0; }
        None => { ruf.fehler = Some(crate::argument::fehlt(ruf.name, stelle + 1)); return 0; }
    };
    let Some(k) = k else {
        ruf.fehler = Some(format!("{}: Argument {} hat keinen Eintrag {}", ruf.name, stelle + 1, i));
        return 0;
    };
    *aus = verweis_geben(ruf, Value::str_rc(k));
    1
}

unsafe extern "C" fn gib_feld(r: *mut abi::DhRuf, t: u32, werte: *const abi::DhArg, n: usize) {
    let Some(ruf) = oben(r) else { return };
    let Some(tn) = typname(t) else {
        ruf.fehler = Some(format!("{}: das Modul gibt ein Feld der Art {} zurueck -- erwartet INTEGER, FLOAT, BOOLEAN oder STRING", ruf.name, t));
        return;
    };
    let werte = if n == 0 || werte.is_null() { &[][..] } else { std::slice::from_raw_parts(werte, n) };
    let mut f = crate::value::DhArray::new(tn.to_string(), vec![n as i64], || Value::str_rc(""));
    for (i, a) in werte.iter().enumerate() {
        if a.typ != t {
            ruf.fehler = Some(format!("{}: das Modul gibt ein Feld der Art {} zurueck, Element {} hat Art {}", ruf.name, t, i, a.typ));
            return;
        }
        f.cells.set(i, wert_von(a));
    }
    ruf.ergebnis = Value::Array(std::rc::Rc::new(std::cell::RefCell::new(f)));
}

unsafe extern "C" fn gib_map(r: *mut abi::DhRuf, t: u32, schl: *const abi::DhArg, werte: *const abi::DhArg, n: usize) {
    let Some(ruf) = oben(r) else { return };
    let Some(tn) = typname(t) else {
        ruf.fehler = Some(format!("{}: das Modul gibt eine MAP der Art {} zurueck -- erwartet INTEGER, FLOAT, BOOLEAN oder STRING", ruf.name, t));
        return;
    };
    let (schl, werte) = if n == 0 || schl.is_null() || werte.is_null() { (&[][..], &[][..]) }
                        else { (std::slice::from_raw_parts(schl, n), std::slice::from_raw_parts(werte, n)) };
    let mut m = crate::value::DhMap::new(tn.to_string());
    for (k, w) in schl.iter().zip(werte) {
        if k.typ != abi::typ::STRING || w.typ != t {
            ruf.fehler = Some(format!("{}: das Modul gibt eine MAP mit falschem Schluessel oder Wert zurueck", ruf.name));
            return;
        }
        m.put(text_von(k.text, k.laenge), wert_von(w));
    }
    ruf.ergebnis = Value::Map(std::rc::Rc::new(std::cell::RefCell::new(m)));
}

unsafe extern "C" fn gib_bytes(r: *mut abi::DhRuf, p: *const u8, n: usize) {
    let b = if n == 0 || p.is_null() { Vec::new() } else { std::slice::from_raw_parts(p, n).to_vec() };
    if let Some(ruf) = oben(r) { ruf.ergebnis = Value::Buffer(std::rc::Rc::new(std::cell::RefCell::new(b))); }
}

/// Die Funktion am Argument `stelle` rufen (Schnittstelle 2b).
unsafe extern "C" fn rueckruf(r: *mut abi::DhRuf, stelle: usize, args: *const abi::DhArg, n: usize,
                              aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(f) = ruf.args.get(stelle).cloned() else {
        ruf.fehler = Some(crate::argument::fehlt(ruf.name, stelle + 1));
        return 0;
    };
    programm_rufen(ruf, &f, args, n, aus)
}

/// Eine Funktion des Programms rufen (`rufen`, `rufen_gehalten`): nur aus
/// einem Befehl, der Code rufen darf -- sonst liefe er vielleicht im
/// Maschinencode, und die Funktion saehe Globale, die der gerade haelt.
unsafe fn programm_rufen(ruf: &mut Ruf, f: &Value, args: *const abi::DhArg, n: usize, aus: *mut abi::DhArg) -> i32 {
    if !ruf.ruft_code {
        ruf.fehler = Some(format!(
            "{}: ruft eine Funktion des Programms, hat aber keinen Parameter AS FUNCREF und steht nicht in ruft_code! des Moduls",
            ruf.name));
        return 0;
    }
    // Steht der Fehler des Befehls schon (ein frueherer Rueckruf ist
    // gescheitert), ruft er nichts mehr: die naechsten Signale einer fremden
    // Bibliothek liefen sonst weiter und ueberschrieben den ersten Fehler.
    if ruf.fehler.is_some() { return 0; }
    // Ab 4 auch Verweise (ein Feld, ein VEC2 ... an die Funktion).
    let Some(werte) = werte_aus(ruf, args, n) else { return 0 };
    match ruf.wirt.rufen(f, werte, ruf.name) {
        Ok(v) => { *aus = verweis_geben(ruf, v); 1 }
        Err(e) => { ruf.fehler = Some(e); 0 }
    }
}

// ------------------------------------------------------------- Gehaltene Funktionen (3)
//
// Eine Funktion des Programms ist ein `Value` mit `Rc` -- sie lebt im Faden
// des Programms. Gehalten wird darum in einer Tafel dieses Fadens; nur das
// Loslassen darf aus einem anderen kommen (eine fremde Bibliothek gibt ihre
// Verbindung frei) und wird dann vorgemerkt.

thread_local! {
    static GEHALTEN: std::cell::RefCell<HashMap<u64, Value>> = std::cell::RefCell::new(HashMap::new());
}

/// Die naechste Nummer einer gehaltenen Funktion; 0 heisst "Fehler". Die
/// oberen Bits nennen den Faden, dessen Tafel sie haelt (`besitzer`).
static NAECHSTE_FUNKTION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static NAECHSTER_FADEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const FADEN_BITS: u32 = 40;

thread_local! {
    static FADEN: u64 = NAECHSTER_FADEN.fetch_add(1, Ordering::Relaxed);
}

/// Der Faden, der die Funktion `id` haelt.
fn besitzer(id: u64) -> u64 { id >> FADEN_BITS }

/// Losgelassen aus einem fremden Faden, erledigt beim naechsten Befehl.
fn vorgemerkt() -> &'static Mutex<Vec<u64>> {
    static V: OnceLock<Mutex<Vec<u64>>> = OnceLock::new();
    V.get_or_init(|| Mutex::new(Vec::new()))
}

/// Vorgemerkte loslassen (im Faden des Programms, vor jedem Befehl). Nur die
/// eigenen: wer auch fremde naehme, verloere sie, und ihr Faden liesse sie nie los.
fn vorgemerkte_loslassen() {
    let ids: Vec<u64> = {
        let mut v = vorgemerkt().lock().unwrap_or_else(|e| e.into_inner());
        if v.is_empty() { return; }
        let ich = FADEN.with(|f| *f);
        let (meine, fremde) = std::mem::take(&mut *v).into_iter().partition(|i| besitzer(*i) == ich);
        *v = fremde;
        meine
    };
    if ids.is_empty() { return; }
    // Ausserhalb der Tafel fallen lassen: das Ende einer Funktion kann
    // Drop-Code ausloesen, der die Tafel nicht sehen darf.
    let weg: Vec<Value> = GEHALTEN.with(|g| { let mut g = g.borrow_mut(); ids.iter().filter_map(|i| g.remove(i)).collect() });
    drop(weg);
}

/// Wie viele Funktionen gehalten werden (Tests).
#[cfg(test)]
fn gehalten_anzahl() -> usize { GEHALTEN.with(|g| g.borrow().len()) }

unsafe extern "C" fn funktion_halten(r: *mut abi::DhRuf, stelle: usize) -> u64 {
    let Some(ruf) = oben(r) else { return 0 };
    let f = match ruf.args.get(stelle) {
        Some(f @ (Value::FuncRef(_) | Value::BoundMethod(_) | Value::Closure(_))) => f.clone(),
        Some(v) => { ruf.fehler = Some(crate::argument::erwartet(ruf.name, "FUNCREF", Some(stelle + 1), v)); return 0; }
        None => { ruf.fehler = Some(crate::argument::fehlt(ruf.name, stelle + 1)); return 0; }
    };
    let id = FADEN.with(|f| *f) << FADEN_BITS | NAECHSTE_FUNKTION.fetch_add(1, Ordering::Relaxed);
    GEHALTEN.with(|g| g.borrow_mut().insert(id, f));
    id
}

unsafe extern "C" fn rufen_gehalten(r: *mut abi::DhRuf, id: u64, args: *const abi::DhArg, n: usize,
                                    aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(f) = GEHALTEN.with(|g| g.borrow().get(&id).cloned()) else {
        ruf.fehler = Some(format!("{}: das Modul ruft die gehaltene Funktion {}, die es nicht (mehr) gibt", ruf.name, id));
        return 0;
    };
    programm_rufen(ruf, &f, args, n, aus)
}

unsafe extern "C" fn funktion_loslassen(id: u64) -> i32 {
    std::panic::catch_unwind(|| {
        // `None`: die Tafel ist gerade offen; `Some(None)`: schon losgelassen.
        let weg = if besitzer(id) == FADEN.with(|f| *f) {
            GEHALTEN.with(|g| g.try_borrow_mut().ok().map(|mut g| g.remove(&id)))
        } else {
            None
        };
        match weg {
            Some(v) => i32::from(v.is_some()),
            None => {
                // Aus einem fremden Faden (oder waehrend die Tafel gerade
                // offen ist): beim naechsten Befehl des Besitzers.
                vorgemerkt().lock().unwrap_or_else(|e| e.into_inner()).push(id);
                0
            }
        }
    }).unwrap_or(0)
}

// ------------------------------------------------------------- Bilder (2e)

/// Die Nummer des Bildes am Argument `stelle`, sonst der Fehler (gesetzt).
fn bild_nummer(ruf: &mut Ruf, stelle: usize) -> Option<i64> {
    match ruf.args.get(stelle) {
        Some(Value::Int(n)) | Some(Value::Handle(_, n)) => Some(*n),
        Some(v) => { ruf.fehler = Some(crate::argument::erwartet(ruf.name, "IMAGE", Some(stelle + 1), v)); None }
        None => { ruf.fehler = Some(crate::argument::fehlt(ruf.name, stelle + 1)); None }
    }
}

unsafe extern "C" fn bild_groesse(r: *mut abi::DhRuf, stelle: usize, bw: *mut i32, bh: *mut i32) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(nr) = bild_nummer(ruf, stelle) else { return 0 };
    let mut groesse = (0, 0);
    match ruf.wirt.bild(nr, ruf.name, false, &mut |_, w, h| groesse = (w, h)) {
        Ok(()) => { *bw = groesse.0; *bh = groesse.1; 1 }
        Err(e) => { ruf.fehler = Some(e); 0 }
    }
}

unsafe extern "C" fn bild_lesen(r: *mut abi::DhRuf, stelle: usize, ziel: *mut u8, laenge: usize) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(nr) = bild_nummer(ruf, stelle) else { return 0 };
    let mut falsch = None;
    let name = ruf.name;
    let r2 = ruf.wirt.bild(nr, name, false, &mut |px, _, _| {
        if px.len() != laenge || ziel.is_null() { falsch = Some(px.len()); return; }
        std::ptr::copy_nonoverlapping(px.as_ptr(), ziel, laenge);
    });
    match (r2, falsch) {
        (Err(e), _) => { ruf.fehler = Some(e); 0 }
        (Ok(()), Some(n)) => { ruf.fehler = Some(format!("{}: das Modul liest {} Bytes, das Bild hat {}", ruf.name, laenge, n)); 0 }
        (Ok(()), None) => 1,
    }
}

unsafe extern "C" fn bild_schreiben(r: *mut abi::DhRuf, stelle: usize, quelle: *const u8, laenge: usize) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(nr) = bild_nummer(ruf, stelle) else { return 0 };
    let mut falsch = None;
    let name = ruf.name;
    let r2 = ruf.wirt.bild(nr, name, true, &mut |px, _, _| {
        if px.len() != laenge || quelle.is_null() { falsch = Some(px.len()); return; }
        std::ptr::copy_nonoverlapping(quelle, px.as_mut_ptr(), laenge);
    });
    match (r2, falsch) {
        (Err(e), _) => { ruf.fehler = Some(e); 0 }
        (Ok(()), Some(n)) => { ruf.fehler = Some(format!("{}: das Modul schreibt {} Bytes, das Bild hat {}", ruf.name, laenge, n)); 0 }
        (Ok(()), None) => 1,
    }
}

unsafe extern "C" fn gib_bild(r: *mut abi::DhRuf, w: i32, h: i32, quelle: *const u8, laenge: usize) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    if w <= 0 || h <= 0 || laenge != (w as usize) * (h as usize) * 4 || quelle.is_null() {
        ruf.fehler = Some(format!("{}: das Modul gibt ein Bild {}x{} mit {} Bytes zurueck", ruf.name, w, h, laenge));
        return 0;
    }
    let name = ruf.name;
    let nr = match ruf.wirt.bild_neu(w, h, name) {
        Ok(n) => n,
        Err(e) => { ruf.fehler = Some(e); return 0; }
    };
    if let Err(e) = ruf.wirt.bild(nr, name, true, &mut |px, _, _| {
        if px.len() == laenge { std::ptr::copy_nonoverlapping(quelle, px.as_mut_ptr(), laenge); }
    }) {
        ruf.fehler = Some(e);
        return 0;
    }
    ruf.ergebnis = match crate::handle::art("IMAGE") { Some(a) => Value::Handle(a, nr), None => Value::Int(nr) };
    1
}

// ------------------------------------------------------------- Schnittstelle 4
//
// Ein Modul ruft eingebaute Befehle beim Namen und baut Werte jeder Art
// (docs/intern/entwurf-module-4.md). So braucht nicht jeder Wunsch eines
// Moduls eine neue Laufzeit: was ein Programm kann, kann das Modul auch.

/// Ruft dieser Befehl mit diesen Argumenten Drachenhauch-Code? Wie
/// `jit::befehl_im_bereich`, aber am Aufruf: eine Funktion oder Koroutine
/// unter den Argumenten, die Befehle, die gemerkte Rueckrufe ausloesen, und
/// Befehle eines Moduls aus `ruft_code!`.
fn befehl_ruft_code(name: &str, args: &[Value]) -> bool {
    let n = name.to_ascii_lowercase();
    let n = n.trim_end_matches('$');
    args.iter().any(|v| matches!(v, Value::FuncRef(_) | Value::BoundMethod(_) | Value::Closure(_) | Value::Coroutine(_)))
        || matches!(n, "gui_update" | "timer_update")
        || ruft_code(n)
}

unsafe extern "C" fn befehl_rufen(r: *mut abi::DhRuf, name: *const u8, nlen: usize, args: *const abi::DhArg, n: usize,
                                  aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    if ruf.fehler.is_some() { return 0; }
    let befehl = text_von(name, nlen);
    if befehl.is_empty() || befehl.starts_with("__") {
        ruf.fehler = Some(format!("{}: das Modul ruft den Befehl '{}', den es nicht gibt", ruf.name, befehl));
        return 0;
    }
    let Some(werte) = werte_aus(ruf, args, n) else { return 0 };
    if !ruf.ruft_code && befehl_ruft_code(&befehl, &werte) {
        ruf.fehler = Some(format!(
            "{}: ruft {}, der Drachenhauch-Code ausfuehrt, hat aber keinen Parameter AS FUNCREF und steht nicht in ruft_code! des Moduls",
            ruf.name, befehl.to_uppercase()));
        return 0;
    }
    let kontext = ruf.name;
    match ruf.wirt.befehl(&befehl, werte, kontext) {
        Ok(v) => { *aus = verweis_geben(ruf, v); 1 }
        Err(e) => { ruf.fehler = Some(e); 0 }
    }
}

unsafe extern "C" fn gib_wert(r: *mut abi::DhRuf, w: *const abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    if w.is_null() { ruf.ergebnis = Value::Nil; return 1; }
    match wert_aus(ruf, &*w) {
        Ok(v) => { ruf.ergebnis = v; 1 }
        Err(e) => { ruf.fehler = Some(e); 0 }
    }
}

/// Die Elementart eines gebauten Felds: die gemeinsame einfache Art, sonst
/// `any` (gemischt, verschachtelt).
fn feld_art(werte: &[Value]) -> &'static str {
    let art = |v: &Value| match v {
        Value::Int(_) => Some("integer"),
        Value::Float(_) => Some("float"),
        Value::Bool(_) => Some("boolean"),
        Value::Str(_) => Some("string"),
        _ => None,
    };
    match werte.first().and_then(art) {
        Some(a) if werte.iter().all(|v| art(v) == Some(a)) => a,
        _ => "any",
    }
}

unsafe extern "C" fn wert_feld(r: *mut abi::DhRuf, p: *const abi::DhArg, n: usize, aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(werte) = werte_aus(ruf, p, n) else { return 0 };
    let mut f = crate::value::DhArray::new(feld_art(&werte).to_string(), vec![werte.len() as i64], || Value::Nil);
    for (i, v) in werte.into_iter().enumerate() { f.cells.set(i, v); }
    *aus = verweis_geben(ruf, Value::Array(std::rc::Rc::new(std::cell::RefCell::new(f))));
    1
}

unsafe extern "C" fn wert_map(r: *mut abi::DhRuf, k: *const abi::DhArg, w: *const abi::DhArg, n: usize, aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(schl) = werte_aus(ruf, k, n) else { return 0 };
    let Some(werte) = werte_aus(ruf, w, n) else { return 0 };
    let art = feld_art(&werte);
    let mut m = crate::value::DhMap::new(art.to_string());
    for (s, v) in schl.into_iter().zip(werte) {
        let Value::Str(s) = s else {
            ruf.fehler = Some(format!("{}: das Modul baut eine MAP mit einem Schluessel, der kein Text ist", ruf.name));
            return 0;
        };
        m.put(s.to_string(), v);
    }
    *aus = verweis_geben(ruf, Value::Map(std::rc::Rc::new(std::cell::RefCell::new(m))));
    1
}

unsafe extern "C" fn wert_tupel(r: *mut abi::DhRuf, p: *const abi::DhArg, n: usize, aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(werte) = werte_aus(ruf, p, n) else { return 0 };
    *aus = verweis_geben(ruf, Value::Tuple(std::rc::Rc::new(werte)));
    1
}

/// Der Wert hinter `quelle`, oder der Fehler (gesetzt).
unsafe fn quelle_wert(ruf: &mut Ruf, quelle: *const abi::DhArg) -> Option<Value> {
    if quelle.is_null() { ruf.fehler = Some(format!("{}: das Modul fragt ein Element von nichts", ruf.name)); return None; }
    match wert_aus(ruf, &*quelle) {
        Ok(v) => Some(v),
        Err(e) => { ruf.fehler = Some(e); None }
    }
}

unsafe extern "C" fn wert_element(r: *mut abi::DhRuf, quelle: *const abi::DhArg, i: usize, aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(q) = quelle_wert(ruf, quelle) else { return 0 };
    let w = match &q {
        Value::Array(f) => { let f = f.borrow(); if i < f.cells.len() { Some(f.cells.get(i)) } else { None } }
        Value::Map(m) => m.borrow().entries().get_index(i).map(|(_, v)| v.clone()),
        Value::Tuple(t) => t.get(i).cloned(),
        andere => {
            ruf.fehler = Some(format!("{}: das Modul fragt ein Element von {} -- erwartet ARRAY, MAP oder Tupel", ruf.name, andere.type_name()));
            return 0;
        }
    };
    let Some(w) = w else {
        ruf.fehler = Some(format!("{}: der Wert hat kein Element {}", ruf.name, i));
        return 0;
    };
    *aus = verweis_geben(ruf, w);
    1
}

unsafe extern "C" fn wert_schluessel(r: *mut abi::DhRuf, quelle: *const abi::DhArg, i: usize, aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(q) = quelle_wert(ruf, quelle) else { return 0 };
    let k = match &q {
        Value::Map(m) => m.borrow().entries().get_index(i).map(|(k, _)| k.clone()),
        andere => {
            ruf.fehler = Some(format!("{}: das Modul fragt einen Schluessel von {} -- erwartet MAP", ruf.name, andere.type_name()));
            return 0;
        }
    };
    let Some(k) = k else {
        ruf.fehler = Some(format!("{}: die MAP hat keinen Eintrag {}", ruf.name, i));
        return 0;
    };
    *aus = verweis_geben(ruf, Value::str_rc(k));
    1
}

unsafe extern "C" fn wert_halten(r: *mut abi::DhRuf, w: *const abi::DhArg) -> u64 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(v) = quelle_wert(ruf, w) else { return 0 };
    let id = FADEN.with(|f| *f) << FADEN_BITS | NAECHSTE_FUNKTION.fetch_add(1, Ordering::Relaxed);
    GEHALTEN.with(|g| g.borrow_mut().insert(id, v));
    id
}

unsafe extern "C" fn wert_holen(r: *mut abi::DhRuf, id: u64, aus: *mut abi::DhArg) -> i32 {
    let Some(ruf) = oben(r) else { return 0 };
    let Some(v) = GEHALTEN.with(|g| g.borrow().get(&id).cloned()) else {
        ruf.fehler = Some(format!("{}: das Modul holt den gehaltenen Wert {}, den es nicht (mehr) gibt", ruf.name, id));
        return 0;
    };
    *aus = verweis_geben(ruf, v);
    1
}

// ------------------------------------------------------------- Ereignisse
//
// Schnittstelle 2a (docs/intern/entwurf-module-2.md): ein Modul legt aus
// JEDEM Faden ein Ereignis ab, das Programm holt es in seiner Schleife
// (MODULE_EVENT_NEXT). So laeuft nie Drachenhauch-Code in einem fremden
// Faden, und die Regeln des Maschinencodes bleiben, wie sie sind.

/// So viele Ereignisse haelt die Schlange je Modul; darueber faellt das
/// aelteste weg, und das Programm bekommt als naechstes `lost` mit der Zahl.
pub const SCHLANGE_MAX: usize = 10_000;

#[derive(Default)]
struct Schlange {
    q: std::collections::VecDeque<(String, String)>,
    verloren: u64,
}

fn schlangen() -> &'static Mutex<HashMap<String, Schlange>> {
    static S: OnceLock<Mutex<HashMap<String, Schlange>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Ein Ereignis ablegen (auch aus Rust, ohne Modul: die Tests).
pub fn ereignis_ablegen(modul: &str, art: &str, daten: &str) -> i32 {
    let modul = modul.to_ascii_lowercase();
    if !ist_modul(&modul) { return -1; }
    // Ohne Art nur wecken (`Melder::wecken`, seit 2026.57): ein Modul, dessen
    // Arbeit das Programm selbst abholt (GTK_ITERATE), sagt so "jetzt waere
    // etwas zu tun", ohne dem Programm ein Ereignis unterzuschieben.
    if art.is_empty() {
        #[cfg(feature = "graphics")]
        crate::leerlauf::wecken();
        return 1;
    }
    let mut alle = schlangen().lock().unwrap_or_else(|e| e.into_inner());
    let s = alle.entry(modul).or_default();
    let mut rc = 1;
    if s.q.len() >= SCHLANGE_MAX {
        s.q.pop_front();
        s.verloren += 1;
        rc = 0;
    }
    s.q.push_back((art.to_string(), daten.to_string()));
    drop(alle);
    // Ein Programm, das in FLIP auf Eingaben wartet (WINDOW_WAIT_EVENTS),
    // sieht das Ereignis sonst erst nach seiner Frist.
    #[cfg(feature = "graphics")]
    crate::leerlauf::wecken();
    rc
}

/// Das naechste Ereignis eines Moduls. Fiel etwas weg, kommt zuerst
/// `("lost", zahl)`.
pub fn ereignis_naechstes(modul: &str) -> Option<(String, String)> {
    let mut alle = schlangen().lock().unwrap_or_else(|e| e.into_inner());
    let s = alle.get_mut(&modul.to_ascii_lowercase())?;
    if s.verloren > 0 {
        let n = std::mem::take(&mut s.verloren);
        return Some(("lost".to_string(), n.to_string()));
    }
    s.q.pop_front()
}

/// Wie viele Ereignisse warten (ein `lost` zaehlt mit).
pub fn ereignis_anzahl(modul: &str) -> usize {
    let alle = schlangen().lock().unwrap_or_else(|e| e.into_inner());
    alle.get(&modul.to_ascii_lowercase()).map(|s| s.q.len() + (s.verloren > 0) as usize).unwrap_or(0)
}

unsafe extern "C" fn melden(m: *const u8, ml: usize, a: *const u8, al: usize, d: *const u8, dl: usize) -> i32 {
    // Kein Panik ueber die Grenze: ein fremder Faden haette niemanden, der
    // sie faengt.
    std::panic::catch_unwind(|| ereignis_ablegen(&text_von(m, ml), &text_von(a, al), &text_von(d, dl)))
        .unwrap_or(-1)
}

static API: abi::DhApi = abi::DhApi {
    abi: abi::ABI,
    gib_ganz, gib_zahl, gib_bool, gib_text, gib_handle, handle, handle_frei, fehler, fehler_typ,
    melden, element, schluessel: map_schluessel, gib_feld, gib_map, gib_bytes, rufen: rueckruf,
    bild_groesse, bild_lesen, bild_schreiben, gib_bild,
    funktion_halten, rufen_gehalten, funktion_loslassen, handle_anlegen, gib_handle_nr, handle_suchen,
    befehl_rufen, gib_wert, wert_feld, wert_map, wert_tupel, wert_element, wert_schluessel, wert_halten, wert_holen,
};

/// Ruft ein Befehl eines Moduls Drachenhauch-Code? Ja, wenn seine Signatur
/// einen Parameter `AS FUNCREF` hat (Schnittstelle 2b) oder das Modul ihn in
/// `dh_modul_ruft_code` nennt (3, gehaltene Funktionen) -- dann darf er nicht
/// in einen Maschinencode-Bereich (`jit::befehl_im_bereich`,
/// `gerufenes_harmlos`), sonst saehe der Rueckruf Globale, die der Bereich
/// gerade in seinen Plaetzen haelt.
#[cfg_attr(not(feature = "jit"), allow(dead_code))] // nur der Maschinencode fragt
pub fn ruft_code(name: &str) -> bool {
    if !GELADEN.load(Ordering::Relaxed) { return false; }
    finden(&sperren(), name).is_some_and(|b| b.ruft_code)
}

/// Einen Befehl rufen, wenn ein geladenes Modul ihn hat (`None` sonst --
/// die Familie sagt nur am Namen ab). `wirt` ist die laufende VM
/// (Rueckrufe, Bilder).
pub fn rufen(name: &str, a: &[Value], wirt: &mut dyn Wirt) -> Result<Option<Value>, String> {
    if !GELADEN.load(Ordering::Relaxed) { return Ok(None); }
    let (f, anzeige, art_basis, art_anzahl, ruft_code) = {
        let reg = sperren();
        match finden(&reg, name) {
            Some(b) => (b.rufen, b.anzeige.clone(), b.art_basis, b.art_anzahl, b.ruft_code),
            None => return Ok(None),
        }
    };
    vorgemerkte_loslassen();
    // Die Texte leben in `a` (Rc<String>) bis zum Ende des Aufrufs; was
    // kein einfacher Wert ist, kommt mit seinem Typnamen.
    // Ab 4 verweist jedes Argument auf seinen Wert (`_frei` = Stelle + 1).
    let args: Vec<abi::DhArg> = a.iter().enumerate().map(|(i, v)| { let mut x = arg_von(v); x._frei = (i + 1) as u32; x }).collect();
    let mut ruf = Ruf { name: &anzeige, args: a, art_basis, art_anzahl, ergebnis: Value::Nil, fehler: None,
                        halter: Vec::new(), wirt, ruft_code };
    let zeiger = &mut ruf as *mut Ruf as *mut abi::DhRuf;
    // Dieser Aufruf ist jetzt der innerste (Schnittstelle 3); weg auch, wenn
    // etwas unterwegs abbricht.
    LAUFEND.with(|l| l.borrow_mut().push(zeiger as usize));
    struct Weg;
    impl Drop for Weg { fn drop(&mut self) { LAUFEND.with(|l| { l.borrow_mut().pop(); }); } }
    let weg = Weg;
    let rc = unsafe { f(&API, zeiger, args.as_ptr(), args.len()) };
    drop(weg);
    match (rc, ruf.fehler) {
        (_, Some(e)) => Err(e),
        (0, None) => Ok(Some(ruf.ergebnis)),
        (n, None) => Err(format!("{}: das Modul meldet Fehler {} ohne Text", anzeige, n)),
    }
}

// ------------------------------------------------------------- Laden

/// Der Dateiname der Bibliothek eines Moduls auf diesem System (so legt
/// `cargo build` sie an).
pub fn dateiname(name: &str) -> String {
    if cfg!(windows) { format!("{}.dll", name) }
    else if cfg!(target_os = "macos") { format!("lib{}.dylib", name) }
    else { format!("lib{}.so", name) }
}

/// Wo `IMPORT "name"` die Bibliothek sucht, in dieser Reihenfolge: neben
/// der importierenden Datei, in `pakete/name/` von dort nach oben, in den
/// Bibliothekspfaden (direkt und in `name/`), neben der Laufzeit (ein
/// exportiertes Programm hat sie dort).
pub fn suchorte(name: &str, base: &Path) -> Vec<PathBuf> {
    let datei = dateiname(name);
    let mut ordner = vec![base.to_path_buf()];
    for p in crate::preprocess::paketpfade(base) { ordner.push(p.join(name)); }
    for p in crate::preprocess::bibliothekspfade() {
        ordner.push(p.clone());
        ordner.push(p.join(name));
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        ordner.push(d);
    }
    // In jedem Ordner erst der Unterordner dieses Systems (ein Paket bringt
    // die Bibliotheken fuer mehrere mit: `linux-x86_64/libqr.so`,
    // `linux-aarch64/libqr.so` ...), dann die Datei selbst.
    let pl = plattform();
    ordner.iter().flat_map(|o| [o.join(&pl).join(&datei), o.join(&datei)]).collect()
}

/// Ein Modul, das `IMPORT "name"` von einem Ordner aus findet -- fuer die
/// Uebersicht (`dhrt modul liste`, IDE: Menue Module).
pub struct Installiert {
    pub name: String,
    /// Die Bibliothek fuer dieses System; `None`, wenn das Paket nur
    /// Bibliotheken fuer andere mitbringt.
    pub datei: Option<PathBuf>,
    /// Der Ordner des Pakets (README.md, paket.json) bzw. der der Datei.
    pub ordner: PathBuf,
}

/// Der Modulname zu einem Dateinamen (`qr.dll`, `libqr.so`); die Umkehrung
/// von `dateiname`.
fn name_der_datei(datei: &str) -> Option<String> {
    let muster = dateiname("*");
    let (vorn, hinten) = muster.split_once('*')?;
    let n = datei.strip_prefix(vorn)?.strip_suffix(hinten)?;
    crate::modulvorlage::name_pruefen(n).ok().map(|_| n.to_string())
}

/// Ist das ein Modul? Gesucht wird der Name seines Einstiegs in der Datei --
/// geladen wird nichts: in einem der Ordner kann jede Bibliothek liegen, und
/// zwei Module duerfen dieselben Befehle haben, solange nur eins laeuft.
fn ist_modul_datei(p: &Path) -> bool {
    let marke = &abi::EINSTIEG[..abi::EINSTIEG.len() - 1];
    std::fs::read(p).is_ok_and(|b| b.windows(marke.len()).any(|w| w == marke))
}

/// Alle Module, die `IMPORT` von `base` aus findet, nach Namen. Die Orte
/// kommen aus `suchorte` -- eine zweite Suche zeigte sonst ein Modul, das
/// `IMPORT` nicht findet (oder umgekehrt).
pub fn installierte(base: &Path) -> Vec<Installiert> {
    let pl = plattform();
    let eintraege = |d: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default()
    };
    let text = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // Die Namen: jede Bibliothek in einem Suchordner, dazu jeder Ordner in
    // pakete/ und in den Bibliothekspfaden.
    let mut namen = std::collections::BTreeSet::new();
    let mut sammel = crate::preprocess::paketpfade(base);
    sammel.extend(crate::preprocess::bibliothekspfade());
    for d in sammel.iter().flat_map(|d| eintraege(d)).filter(|p| p.is_dir()) {
        if crate::modulvorlage::name_pruefen(&text(&d)).is_ok() { namen.insert(text(&d)); }
    }
    for d in suchorte("x", base).iter().filter_map(|p| p.parent()) {
        for p in eintraege(d).iter().filter(|p| p.is_file()) {
            if let Some(n) = name_der_datei(&text(p)) { namen.insert(n); }
        }
    }
    let mut aus = Vec::new();
    for name in namen {
        if let Some(p) = suchorte(&name, base).into_iter().find(|p| p.is_file()) {
            if !ist_modul_datei(&p) { continue; }
            let d = p.parent().unwrap_or(base);
            let ordner = if text(d) == pl { d.parent().unwrap_or(d) } else { d };
            aus.push(Installiert { name, ordner: ordner.to_path_buf(), datei: Some(p) });
        } else if let Some(o) = sammel.iter().map(|d| d.join(&name)).find(|o| {
            // Ein Paket mit Bibliotheken nur fuer andere Systeme.
            eintraege(o).iter().any(|u| u.is_dir()
                && ["windows-", "linux-", "macos-"].iter().any(|v| text(u).starts_with(v)))
        }) {
            aus.push(Installiert { name, ordner: o, datei: None });
        }
    }
    aus
}

/// Der Unterordner der Bibliothek fuer dieses System in einem Paket
/// (`windows-x86_64`, `linux-aarch64`, `macos-aarch64` ...).
pub fn plattform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// `IMPORT "name"`: gibt es die Bibliothek, wird sie geladen (einmal je
/// Prozess) und der Name des Moduls kommt zurueck; `Ok(None)`, wenn es sie
/// nirgends gibt.
pub fn importieren(name: &str, base: &Path) -> Result<Option<String>, String> {
    let Some(pfad) = suchorte(name, base).into_iter().find(|p| p.is_file()) else { return Ok(None) };
    // Liegt sie in einem Paket, gilt dessen Mindestfassung.
    if let Some(paket) = crate::paket::paket_der_datei(&pfad) {
        let pn = paket.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        crate::paket::mindestfassung_pruefen(&paket, &pn)?;
    }
    laden(name, &pfad).map(Some)
}

/// Vor dem Lauf einer .dhc: die Module, die sie nennt (neben der Exe, im
/// Arbeitsordner, in dessen `pakete/`).
pub fn fuer_lauf(name: &str) -> Result<(), String> {
    if ist_modul(name) { return Ok(()); }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    match importieren(name, &cwd)? {
        Some(_) => Ok(()),
        None => Err(format!(
            "das Programm braucht das Modul '{}', aber {} liegt weder neben der Laufzeit noch im Arbeitsordner",
            name, dateiname(name))),
    }
}

#[cfg(feature = "ffi")]
fn laden(name: &str, pfad: &Path) -> Result<String, String> {
    let kanon = pfad.canonicalize().unwrap_or_else(|_| pfad.to_path_buf());
    {
        let reg = sperren();
        if let Some(m) = reg.module.iter().find(|m| m.name == name) {
            if m.pfad == kanon { return Ok(m.name.clone()); }
            return Err(format!("das Modul '{}' ist schon aus {} geladen, nicht noch einmal aus {}",
                               name, m.pfad.display(), kanon.display()));
        }
    }
    let lib = unsafe { libloading::Library::new(&kanon) }
        .map_err(|e| format!("{}: laesst sich nicht laden ({})", kanon.display(), e))?;
    let einstieg: libloading::Symbol<unsafe extern "C" fn() -> *const abi::DhModul> =
        unsafe { lib.get(abi::EINSTIEG) }.map_err(|_| format!(
            "{}: keine Funktion dh_modul_v1 -- ist das ein Drachenhauch-Modul?", kanon.display()))?;
    let m = unsafe { einstieg() };
    if m.is_null() { return Err(format!("{}: dh_modul_v1 liefert nichts", kanon.display())); }
    let geladen = unsafe { eintragen(&*m, name, &kanon) }?;
    // Hilfe und Meldungen, wenn das Modul sie hat (Schnittstelle 2).
    let doku: Option<libloading::Symbol<unsafe extern "C" fn() -> *const abi::DhDokuTafel>> =
        unsafe { lib.get(abi::EINSTIEG_DOKU) }.ok();
    if let Some(d) = doku {
        let t = unsafe { d() };
        if !t.is_null() {
            unsafe { doku_eintragen(&*t, name) }.map_err(|e| format!("{}: {}", kanon.display(), e))?;
        }
    }
    // Befehle, die gehaltene Funktionen rufen (Schnittstelle 3).
    let tafel: Option<libloading::Symbol<unsafe extern "C" fn() -> *const abi::DhNamen>> =
        unsafe { lib.get(abi::EINSTIEG_RUFT_CODE) }.ok();
    if let Some(t) = tafel {
        let t = unsafe { t() };
        if !t.is_null() {
            unsafe { ruft_code_eintragen(&*t, name) }.map_err(|e| format!("{}: {}", kanon.display(), e))?;
        }
    }
    sperren().module.last_mut().expect("eben eingetragen")._lib = Some(lib);
    Ok(geladen)
}

#[cfg(not(feature = "ffi"))]
fn laden(_name: &str, pfad: &Path) -> Result<String, String> {
    Err(format!("{}: eigene Module gibt es in dieser Laufzeit nicht (ohne ffi gebaut)", pfad.display()))
}

/// Hat eine Signatur einen Parameter vom Typ FUNCREF (`fn AS FUNCREF`,
/// `fn: FUNCREF`)?
fn signatur_ruft_code(sig: &str) -> bool {
    let Some(auf) = sig.find('(') else { return false };
    let zu = sig.rfind(')').unwrap_or(sig.len());
    sig[auf + 1..zu.max(auf + 1)].split(',').any(|p| {
        let p = p.to_ascii_uppercase();
        p.split_once(" AS ").map(|(_, t)| t).or_else(|| p.split_once(':').map(|(_, t)| t))
            .is_some_and(|t| t.trim().trim_end_matches(']').split('=').next().unwrap_or("").trim() == "FUNCREF")
    })
}

/// Laedt eine Laufzeit mit der Schnittstelle `laufzeit` ein Modul, das fuer
/// `modul` gebaut ist? Ja, solange es nicht NEUER ist: die Schnittstelle
/// waechst nur hinten an (docs/intern/entwurf-module-2.md) -- ein Modul fuer
/// 1 findet in einer Laufzeit mit 2 alles, was es kennt. Ein neueres Modul
/// faende Felder nicht, die es braucht. 0 gibt es nicht.
pub fn abi_passt(modul: u32, laufzeit: u32) -> bool {
    modul >= 1 && modul <= laufzeit
}

unsafe fn c_text(p: *const std::ffi::c_char, was: &str) -> Result<String, String> {
    if p.is_null() { return Err(format!("{} fehlt", was)); }
    CStr::from_ptr(p).to_str().map(str::to_string).map_err(|_| format!("{} ist kein UTF-8", was))
}

/// Ein Modul ins Register eintragen. Erst wird ALLES geprueft, dann
/// eingetragen -- ein halb eingetragenes Modul gibt es nicht.
///
/// # Safety
/// `m` und alles, worauf es zeigt, lebt so lange wie die Bibliothek.
unsafe fn eintragen(m: &abi::DhModul, erwartet: &str, pfad: &Path) -> Result<String, String> {
    let wo = pfad.display().to_string();
    if !abi_passt(m.abi, abi::ABI) {
        return Err(format!("{}: das Modul ist fuer die Schnittstelle {} gebaut, diese Laufzeit hat {}",
                           wo, m.abi, abi::ABI));
    }
    let name = c_text(m.name, "der Name des Moduls").map_err(|e| format!("{}: {}", wo, e))?;
    if name != erwartet {
        return Err(format!("{}: das Modul heisst '{}', importiert wurde '{}'", wo, name, erwartet));
    }
    if crate::preprocess::ist_eingebautes_modul(&name) {
        return Err(format!("{}: '{}' ist ein eingebautes Modul", wo, name));
    }
    let vorn = format!("{}_", name.to_ascii_uppercase());
    // Arten
    let mut arten: Vec<(String, String, Option<unsafe extern "C" fn(*mut c_void)>)> = Vec::new();
    for i in 0..m.n_arten {
        let a = &*m.arten.add(i);
        let an = c_text(a.name, "der Name einer Art").map_err(|e| format!("{}: {}", wo, e))?;
        let fb = c_text(a.frei_befehl, "der Freigabe-Befehl einer Art").map_err(|e| format!("{}: {}", wo, e))?;
        if an.is_empty() || an != an.to_ascii_uppercase()
            || !an.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("{}: die Art '{}' -- ein Typname aus grossen Buchstaben, Ziffern und _", wo, an));
        }
        if crate::typtafel::typ(&an).is_some() || art_von(&an).is_some() || arten.iter().any(|x| x.0 == an) {
            return Err(format!("{}: den Typ {} gibt es schon", wo, an));
        }
        arten.push((an, fb, a.frei));
    }
    // Befehle
    let mut befehle: Vec<(String, String, abi::DhBefehlFn)> = Vec::new();
    for i in 0..m.n_befehle {
        let b = &*m.befehle.add(i);
        let bn = c_text(b.name, "der Name eines Befehls").map_err(|e| format!("{}: {}", wo, e))?;
        let sig = c_text(b.signatur, "die Signatur eines Befehls").map_err(|e| format!("{}: {}", wo, e))?;
        if !bn.starts_with(&vorn) || bn != bn.to_ascii_uppercase()
            || !bn.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') {
            return Err(format!("{}: der Befehl '{}' -- gross, und er beginnt mit {}", wo, bn, vorn));
        }
        let low = schluessel(&bn);
        if crate::compiler::ist_eingebauter_befehl(&low) || kennt(&low) || befehle.iter().any(|x| x.0 == bn) {
            return Err(format!("{}: den Befehl {} gibt es schon", wo, bn));
        }
        if !sig.to_ascii_uppercase().starts_with(&format!("{}(", bn)) || crate::compiler::parse_arity(&sig).is_none() {
            return Err(format!("{}: die Signatur von {} ('{}') -- erwartet {}(a, b [, c]) mit Namen", wo, bn, sig, bn));
        }
        befehle.push((bn, sig, b.rufen));
    }
    // Eintragen: erst die Arten (die Signaturen nennen sie), dann die Befehle.
    let art_basis = {
        let mut reg = sperren();
        let basis = reg.arten.len();
        for (an, fb, frei) in &arten {
            let name: &'static str = Box::leak(an.clone().into_boxed_str());
            reg.arten.push(Art { name, frei_befehl: fb.clone(), frei: *frei, vorrat: Vec::new() });
        }
        reg.module.push(Modul {
            name: name.clone(), pfad: pfad.to_path_buf(),
            arten: arten.iter().map(|a| a.0.clone()).collect(),
            #[cfg(feature = "ffi")]
            _lib: None,
        });
        basis
    };
    GELADEN.store(true, Ordering::Relaxed);
    let fertig: Vec<(String, Befehl)> = befehle.into_iter().map(|(bn, sig, f)| {
        let handles: &'static crate::handle::Befehl = Box::leak(Box::new(crate::handle::lesen(&sig)));
        let params = crate::compiler::signatur_params(&sig).map(|p| &*Box::leak(Box::new(p)));
        (schluessel(&bn), Befehl {
            anzeige: bn, arity: crate::compiler::parse_arity(&sig), params, handles,
            ruft_code: signatur_ruft_code(&sig),
            signatur: sig, rufen: f, art_basis, art_anzahl: arten.len(), doku: None,
        })
    }).collect();
    let mut reg = sperren();
    for (k, b) in fertig { reg.befehle.insert(k, b); }
    Ok(name)
}

/// Fuer Tests anderer Teile (jit.rs): ein Modul `pruefrueckruf` mit einem
/// Befehl, der Drachenhauch-Code ruft (`PRUEFRUECKRUF_EACH(fn: FUNCREF)`),
/// und einem, der es nicht tut (`PRUEFRUECKRUF_GET`). Einmal je Prozess.
#[cfg(test)]
pub(crate) fn pruefmodul_mit_rueckruf() {
    static EINMAL: std::sync::Once = std::sync::Once::new();
    EINMAL.call_once(|| unsafe { eintragen(&tests::RUECKRUF_MODUL, "pruefrueckruf", Path::new("pruefrueckruf.dll")) }
        .map(|_| ()).expect("pruefrueckruf eintragen"));
}

/// Fuer Tests anderer Teile (jit.rs): das Modul `pruefhalt` (Schnittstelle
/// 3), in dem `PRUEFHALT_FIRE` eine gehaltene Funktion ruft, ohne einen
/// FUNCREF-Parameter zu haben -- es steht in seiner Tafel `ruft_code`.
#[cfg(test)]
pub(crate) fn pruefmodul_mit_gehaltener_funktion() { tests::pruefhalt(); }

#[cfg(test)]
mod tests {
    use super::*;
    use drachenhauch_modul::{art, befehl, Fehler, Ruf as R};

    struct Kiste { n: i64 }

    fn neu(r: &mut R) -> Result<(), Fehler> { let n = r.ganz_oder(0, 7)?; r.gib_handle(0, Box::new(Kiste { n })); Ok(()) }
    fn wert(r: &mut R) -> Result<(), Fehler> { let k: &mut Kiste = r.handle(0, 0)?; r.gib_ganz(k.n); Ok(()) }
    fn frei(r: &mut R) -> Result<(), Fehler> { r.handle_frei(0, 0)?; Ok(()) }
    fn gruss(r: &mut R) -> Result<(), Fehler> { let t = r.text(0)?; r.gib_text(&format!("hallo {}", t)); Ok(()) }
    fn kaputt(r: &mut R) -> Result<(), Fehler> { Err(r.fehler("geht nicht")) }

    const BEFEHLE: &[abi::DhBefehl] = &[
        befehl!("PRUEFKISTE_NEW", "PRUEFKISTE_NEW(n: INTEGER = 7) AS PRUEFKISTE", neu),
        befehl!("PRUEFKISTE_GET", "PRUEFKISTE_GET(k: PRUEFKISTE) AS INTEGER", wert),
        befehl!("PRUEFKISTE_FREE", "PRUEFKISTE_FREE(k: PRUEFKISTE)", frei),
        befehl!("PRUEFKISTE_HELLO$", "PRUEFKISTE_HELLO$(name: STRING) AS STRING", gruss),
        befehl!("PRUEFKISTE_FAIL", "PRUEFKISTE_FAIL()", kaputt),
    ];
    const ARTEN: &[abi::DhArt] = &[art!("PRUEFKISTE", "PRUEFKISTE_FREE", Kiste)];
    static MODUL: abi::DhModul = abi::DhModul {
        abi: abi::ABI, name: c"pruefkiste".as_ptr(),
        befehle: BEFEHLE.as_ptr(), n_befehle: BEFEHLE.len(), arten: ARTEN.as_ptr(), n_arten: ARTEN.len(),
    };

    /// Ereignisse: in Reihenfolge, Ueberlauf meldet sich als `lost`, ein
    /// unbekanntes Modul nimmt nichts an.
    #[test]
    fn ereignisse() {
        unsafe { eintragen(&EREIGNIS_MODUL, "pruefereignis", Path::new("pruefereignis.dll")) }.unwrap();
        assert_eq!(ereignis_ablegen("pruefereignis", "tick", "1"), 1);
        assert_eq!(ereignis_ablegen("PRUEFEREIGNIS", "tick", "2"), 1);
        assert_eq!(ereignis_ablegen("gibtsnicht", "tick", "1"), -1);
        // Ohne Art nur wecken: nichts in der Schlange.
        assert_eq!(ereignis_ablegen("pruefereignis", "", "x"), 1);
        assert_eq!(ereignis_ablegen("gibtsnicht", "", ""), -1);
        assert_eq!(ereignis_anzahl("pruefereignis"), 2);
        assert_eq!(ereignis_naechstes("pruefereignis"), Some(("tick".into(), "1".into())));
        assert_eq!(ereignis_naechstes("pruefereignis"), Some(("tick".into(), "2".into())));
        assert_eq!(ereignis_naechstes("pruefereignis"), None);
        for i in 0..SCHLANGE_MAX + 3 { ereignis_ablegen("pruefereignis", "x", &i.to_string()); }
        assert_eq!(ereignis_anzahl("pruefereignis"), SCHLANGE_MAX + 1);
        assert_eq!(ereignis_naechstes("pruefereignis"), Some(("lost".into(), "3".into())));
        assert_eq!(ereignis_naechstes("pruefereignis"), Some(("x".into(), "3".into())));
    }

    fn nichts(_: &mut R) -> Result<(), Fehler> { Ok(()) }
    const RUECKRUF_BEFEHLE: &[abi::DhBefehl] = &[
        befehl!("PRUEFRUECKRUF_EACH", "PRUEFRUECKRUF_EACH(fn: FUNCREF)", nichts),
        befehl!("PRUEFRUECKRUF_GET", "PRUEFRUECKRUF_GET(n: INTEGER) AS INTEGER", nichts),
    ];
    pub(super) static RUECKRUF_MODUL: abi::DhModul = abi::DhModul {
        abi: 2, name: c"pruefrueckruf".as_ptr(),
        befehle: RUECKRUF_BEFEHLE.as_ptr(), n_befehle: 2, arten: LEER_ARTEN.as_ptr(), n_arten: 0,
    };

    #[test]
    fn rueckruf_befehl_ruft_code() {
        super::pruefmodul_mit_rueckruf();
        assert!(ruft_code("pruefrueckruf_each"));
        assert!(!ruft_code("pruefrueckruf_get"));
    }

    const LEER_BEFEHLE: &[abi::DhBefehl] = &[];
    const LEER_ARTEN: &[abi::DhArt] = &[];
    static EREIGNIS_MODUL: abi::DhModul = abi::DhModul {
        abi: 2, name: c"pruefereignis".as_ptr(),
        befehle: LEER_BEFEHLE.as_ptr(), n_befehle: 0, arten: LEER_ARTEN.as_ptr(), n_arten: 0,
    };

    const HILFE_BEFEHLE: &[abi::DhBefehl] = &[
        befehl!("PRUEFHILFE_GET", "PRUEFHILFE_GET(n: INTEGER) AS INTEGER", wert_hilfe),
    ];
    fn wert_hilfe(r: &mut R) -> Result<(), Fehler> { let n = r.ganz(0)?; r.gib_ganz(n); Ok(()) }
    static HILFE_MODUL: abi::DhModul = abi::DhModul {
        abi: 2, name: c"pruefhilfe".as_ptr(),
        befehle: HILFE_BEFEHLE.as_ptr(), n_befehle: 1, arten: LEER_ARTEN.as_ptr(), n_arten: 0,
    };

    /// Hilfe und Meldungen eines Moduls: Hover findet den Text, die
    /// Uebersetzung die Vorlage; ein Name, den es nicht gibt, ist ein Fehler.
    #[test]
    fn hilfe_und_meldungen() {
        unsafe { eintragen(&HILFE_MODUL, "pruefhilfe", Path::new("pruefhilfe.dll")) }.unwrap();
        const D: &[abi::DhDoku] = &[abi::DhDoku { name: c"PRUEFHILFE_GET".as_ptr(), de: c"der Inhalt".as_ptr(), en: c"the content".as_ptr() }];
        const M: &[abi::DhMeldung] = &[abi::DhMeldung { de: c"die Hilfe {} klemmt".as_ptr(), en: c"help {} is stuck".as_ptr() }];
        let t = abi::DhDokuTafel { befehle: D.as_ptr(), n_befehle: 1, meldungen: M.as_ptr(), n_meldungen: 1 };
        unsafe { doku_eintragen(&t, "pruefhilfe") }.unwrap();
        let (sig, de, en) = doku("pruefhilfe_get").unwrap();
        assert_eq!((sig.as_str(), de.as_str(), en.as_str()), ("PRUEFHILFE_GET(n: INTEGER) AS INTEGER", "der Inhalt", "the content"));
        assert!(befehle().contains(&"PRUEFHILFE_GET".to_string()));
        assert_eq!(crate::meldung::uebersetzen("PRUEFHILFE_GET: die Hilfe 3 klemmt"), "PRUEFHILFE_GET: help 3 is stuck");
        const FALSCH: &[abi::DhDoku] = &[abi::DhDoku { name: c"PRUEFHILFE_GIBTSNICHT".as_ptr(), de: c"x".as_ptr(), en: c"x".as_ptr() }];
        let t = abi::DhDokuTafel { befehle: FALSCH.as_ptr(), n_befehle: 1, meldungen: M.as_ptr(), n_meldungen: 0 };
        assert!(unsafe { doku_eintragen(&t, "pruefhilfe") }.is_err());
    }

    #[test]
    fn schnittstellen() {
        assert!(abi_passt(1, 1));
        assert!(abi_passt(1, 2), "ein aelteres Modul laedt in einer neueren Laufzeit");
        assert!(!abi_passt(2, 1), "ein neueres Modul nicht");
        assert!(!abi_passt(0, 1));
        assert!(abi_passt(2, 3) && abi_passt(3, 3) && !abi_passt(3, 2));
    }

    struct KeinWirt;
    impl Wirt for KeinWirt {
        fn rufen(&mut self, _: &Value, _: Vec<Value>, _: &str) -> Result<Value, String> { Err("kein Rueckruf".into()) }
        fn bild(&mut self, _: i64, k: &str, _: bool, _: &mut dyn FnMut(&mut [u8], i32, i32)) -> Result<(), String> { Err(format!("{}: kein Bild", k)) }
        fn bild_neu(&mut self, _: i32, _: i32, k: &str) -> Result<i64, String> { Err(format!("{}: kein Bild", k)) }
    }

    #[test]
    fn funcref_in_der_signatur() {
        assert!(signatur_ruft_code("X_EACH(a: INTEGER, fn AS FUNCREF)"));
        assert!(signatur_ruft_code("X_EACH(fn: FUNCREF) AS INTEGER"));
        assert!(signatur_ruft_code("X_EACH(a [, fn AS FUNCREF])"));
        assert!(!signatur_ruft_code("X_GET(a: INTEGER) AS FUNCREF"));
        assert!(!signatur_ruft_code("X_FUNCREF_NAME$(a$) AS STRING"));
    }

    fn fehler_von(r: Result<Option<Value>, String>) -> String {
        match r { Err(e) => e, Ok(_) => panic!("kein Fehler") }
    }

    /// Ein Modul ohne Bibliothek: eintragen, rufen, Handles, Grabstein.
    #[test]
    fn modul_im_prozess() {
        unsafe { eintragen(&MODUL, "pruefkiste", Path::new("pruefkiste.dll")) }.unwrap();
        assert!(kennt("pruefkiste_new") && kennt("pruefkiste_hello") && kennt("PRUEFKISTE_HELLO$"));
        assert_eq!(arity("pruefkiste_new"), Some((0, 1)));
        assert_eq!(typen("pruefkiste"), vec!["pruefkiste".to_string()]);
        let h = rufen("pruefkiste_new", &[], &mut KeinWirt).unwrap().unwrap();
        let Value::Handle(art, nr) = h else { panic!("kein Handle") };
        assert_eq!(crate::handle::name(art), "PRUEFKISTE");
        assert_eq!(crate::handle::art("Pruefkiste"), Some(art));
        assert!(matches!(rufen("pruefkiste_get", &[Value::Int(nr)], &mut KeinWirt).unwrap(), Some(Value::Int(7))));
        assert!(matches!(rufen("pruefkiste_free", &[Value::Int(nr)], &mut KeinWirt).unwrap(), Some(Value::Nil)));
        // doppelt freigeben ist still, danach ist es ein Grabstein
        assert!(rufen("pruefkiste_free", &[Value::Int(nr)], &mut KeinWirt).is_ok());
        let e = fehler_von(rufen("pruefkiste_get", &[Value::Int(nr)], &mut KeinWirt));
        assert!(e.contains("PRUEFKISTE_GET") && e.contains("PRUEFKISTE_FREE"), "{}", e);
        let e = fehler_von(rufen("pruefkiste_get", &[Value::Int(99)], &mut KeinWirt));
        assert!(e.contains("ungueltig"), "{}", e);
        let e = fehler_von(rufen("pruefkiste_hello$", &[Value::Int(1)], &mut KeinWirt));
        assert_eq!(e, "PRUEFKISTE_HELLO$: erwartet STRING (Arg 1), erhalten INTEGER");
        let t = rufen("pruefkiste_hello", &[Value::str_rc("du")], &mut KeinWirt).unwrap().unwrap();
        assert_eq!(t.fmt(), "hallo du");
        assert_eq!(fehler_von(rufen("pruefkiste_fail", &[], &mut KeinWirt)), "PRUEFKISTE_FAIL: geht nicht");
        assert!(rufen("pruefkiste_gibts_nicht", &[], &mut KeinWirt).unwrap().is_none());
        // ein zweites Mal aus einer anderen Datei ist ein Fehler
        assert!(unsafe { eintragen(&MODUL, "pruefkiste", Path::new("anders.dll")) }.is_err());
    }

    // ---- Schnittstelle 3: gehaltene Funktionen, Handle-Nummern, verschachtelt

    use drachenhauch_modul::{Funktion, Wert};

    thread_local! {
        static HALT: std::cell::RefCell<Vec<Funktion>> = const { std::cell::RefCell::new(Vec::new()) };
        static AUSSEN: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    }
    struct Teil { n: i64 }

    fn h_watch(r: &mut R) -> Result<(), Fehler> {
        let f = r.halte(0)?;
        HALT.with(|h| h.borrow_mut().push(f));
        r.gib_ganz(HALT.with(|h| h.borrow().len()) as i64 - 1);
        Ok(())
    }
    fn gehaltene(i: i64) -> Funktion { HALT.with(|h| h.borrow()[i as usize]) }
    fn h_fire(r: &mut R) -> Result<(), Fehler> {
        let (i, x) = (r.ganz(0)?, r.ganz(1)?);
        match r.rufe_gehalten(gehaltene(i), &[Wert::Ganz(x)])? { Wert::Ganz(n) => r.gib_ganz(n), _ => r.gib_ganz(-1) }
        Ok(())
    }
    /// Ruft zwei gehaltene Funktionen und uebergeht den Fehler der ersten --
    /// wie ein Modul, in dem eine fremde Bibliothek weiter Signale schickt.
    fn h_twice(r: &mut R) -> Result<(), Fehler> {
        let (i, j) = (r.ganz(0)?, r.ganz(1)?);
        let _ = r.rufe_gehalten(gehaltene(i), &[Wert::Ganz(1)]);
        let _ = r.rufe_gehalten(gehaltene(j), &[Wert::Ganz(2)]);
        Ok(())
    }
    fn h_let(r: &mut R) -> Result<(), Fehler> { gehaltene(r.ganz(0)?).loslassen(); Ok(()) }
    fn h_pair(r: &mut R) -> Result<(), Fehler> {
        let a = r.handle_anlegen(0, Box::new(Teil { n: 1 }))?;
        let b = r.handle_anlegen(0, Box::new(Teil { n: 2 }))?;
        r.gib_feld(drachenhauch_modul::typ::INTEGER, &[Wert::Ganz(a), Wert::Ganz(b)])
    }
    fn h_same(r: &mut R) -> Result<(), Fehler> { let nr = r.ganz(0)?; r.gib_handle_nr(0, nr) }
    fn h_find(r: &mut R) -> Result<(), Fehler> {
        let t: &mut Teil = r.handle(0, 0)?;
        let p = t as *const Teil;
        r.gib_ganz(r.handle_suchen(0, p).unwrap_or(-1));
        Ok(())
    }
    fn h_give(r: &mut R) -> Result<(), Fehler> {
        let (i, nr) = (r.ganz(0)?, r.ganz(1)?);
        r.rufe_gehalten(gehaltene(i), &[Wert::Handle(0, nr), Wert::Ganz(nr)]).map(|_| ())
    }
    fn h_give_bad(r: &mut R) -> Result<(), Fehler> {
        let (i, nr) = (r.ganz(0)?, r.ganz(1)?);
        r.rufe_gehalten(gehaltene(i), &[Wert::Handle(5, nr)]).map(|_| ())
    }
    fn h_teil(r: &mut R) -> Result<(), Fehler> { let t: &mut Teil = r.handle(0, 0)?; r.gib_ganz(t.n); Ok(()) }
    fn h_teil_frei(r: &mut R) -> Result<(), Fehler> { r.handle_frei(0, 0)?; Ok(()) }
    /// Merkt sich den eigenen DhRuf und ruft dann die gehaltene Funktion --
    /// die ruft `PRUEFHALT_OUTER`, das den aeusseren DhRuf anfasst.
    fn h_merk(r: &mut R) -> Result<(), Fehler> {
        drachenhauch_modul::mit_ruf(|_| ()).expect("innerhalb eines Befehls");
        let i = r.ganz(0)?;
        // Den eigenen Aufruf ueber mit_ruf merken (dieselben Zeiger wie r).
        LAUFEND.with(|l| AUSSEN.with(|a| a.set((0, *l.borrow().last().unwrap()))));
        r.rufe_gehalten(gehaltene(i), &[Wert::Ganz(0)]).map(|_| ())
    }
    fn h_outer(_r: &mut R) -> Result<(), Fehler> {
        let aussen = AUSSEN.with(|a| a.get()).1 as *mut abi::DhRuf;
        // Absichtlich falsch: der DhRuf des aeusseren Befehls.
        unsafe { (API.gib_ganz)(aussen, 5) };
        Ok(())
    }

    const HALT_BEFEHLE: &[abi::DhBefehl] = &[
        befehl!("PRUEFHALT_WATCH", "PRUEFHALT_WATCH(fn: FUNCREF) AS INTEGER", h_watch),
        befehl!("PRUEFHALT_FIRE", "PRUEFHALT_FIRE(i: INTEGER, x: INTEGER) AS INTEGER", h_fire),
        befehl!("PRUEFHALT_NOCODE", "PRUEFHALT_NOCODE(i: INTEGER, x: INTEGER) AS INTEGER", h_fire),
        befehl!("PRUEFHALT_LET", "PRUEFHALT_LET(i: INTEGER)", h_let),
        befehl!("PRUEFHALT_TWICE", "PRUEFHALT_TWICE(i: INTEGER, j: INTEGER)", h_twice),
        befehl!("PRUEFHALT_PAIR", "PRUEFHALT_PAIR() AS ARRAY OF INTEGER", h_pair),
        befehl!("PRUEFHALT_SAME", "PRUEFHALT_SAME(nr: INTEGER) AS PRUEFTEIL", h_same),
        befehl!("PRUEFHALT_FIND", "PRUEFHALT_FIND(t: PRUEFTEIL) AS INTEGER", h_find),
        befehl!("PRUEFHALT_GIVE", "PRUEFHALT_GIVE(i: INTEGER, nr: INTEGER)", h_give),
        befehl!("PRUEFHALT_GIVE_BAD", "PRUEFHALT_GIVE_BAD(i: INTEGER, nr: INTEGER)", h_give_bad),
        befehl!("PRUEFHALT_TEIL", "PRUEFHALT_TEIL(t: PRUEFTEIL) AS INTEGER", h_teil),
        befehl!("PRUEFHALT_TEIL_FREE", "PRUEFHALT_TEIL_FREE(t: PRUEFTEIL)", h_teil_frei),
        befehl!("PRUEFHALT_MERK", "PRUEFHALT_MERK(i: INTEGER)", h_merk),
        befehl!("PRUEFHALT_OUTER", "PRUEFHALT_OUTER()", h_outer),
    ];
    const HALT_ARTEN: &[abi::DhArt] = &[art!("PRUEFTEIL", "PRUEFHALT_TEIL_FREE", Teil)];
    static HALT_MODUL: abi::DhModul = abi::DhModul {
        abi: 3, name: c"pruefhalt".as_ptr(),
        befehle: HALT_BEFEHLE.as_ptr(), n_befehle: HALT_BEFEHLE.len(), arten: HALT_ARTEN.as_ptr(), n_arten: 1,
    };
    const HALT_RUFT: &[*const std::ffi::c_char] = &[c"PRUEFHALT_FIRE".as_ptr(), c"PRUEFHALT_GIVE".as_ptr(), c"PRUEFHALT_GIVE_BAD".as_ptr(), c"PRUEFHALT_MERK".as_ptr(), c"PRUEFHALT_TWICE".as_ptr()];

    pub(super) fn pruefhalt() {
        static EINMAL: std::sync::Once = std::sync::Once::new();
        EINMAL.call_once(|| unsafe {
            eintragen(&HALT_MODUL, "pruefhalt", Path::new("pruefhalt.dll")).expect("pruefhalt eintragen");
            ruft_code_eintragen(&abi::DhNamen { namen: HALT_RUFT.as_ptr(), n: HALT_RUFT.len() }, "pruefhalt")
                .expect("ruft_code eintragen");
        });
    }

    /// Ein Wirt, der Funktionen nach ihrem Namen "ausfuehrt" -- auch
    /// verschachtelt, indem er selbst wieder Befehle des Moduls ruft.
    #[derive(Default)]
    struct HaltWirt { gesehen: Vec<Vec<Value>> }
    impl Wirt for HaltWirt {
        fn rufen(&mut self, f: &Value, args: Vec<Value>, k: &str) -> Result<Value, String> {
            let Value::FuncRef(n) = f else { return Err(format!("{}: keine Funktion", k)) };
            match &**n {
                "doppelt" => match args.first() { Some(Value::Int(x)) => Ok(Value::Int(x * 2)), _ => Err("doppelt".into()) },
                "merken" => { self.gesehen.push(args); Ok(Value::Nil) }
                "kaputt" => Err("Index 5 ausserhalb [0..0]".into()),
                // Ein Rueckruf, der wieder einen Befehl des Moduls ruft,
                // der wieder eine gehaltene Funktion ruft.
                "innen" => match super::rufen("pruefhalt_fire", &[Value::Int(0), Value::Int(21)], self)? {
                    Some(Value::Int(x)) => Ok(Value::Int(x + 1)),
                    andere => Err(format!("innen: {:?}", andere.map(|v| v.fmt()))),
                },
                "aussen" => super::rufen("pruefhalt_outer", &[], self).map(|_| Value::Nil),
                _ => Err(format!("{}: unbekannt", n)),
            }
        }
        fn bild(&mut self, _: i64, k: &str, _: bool, _: &mut dyn FnMut(&mut [u8], i32, i32)) -> Result<(), String> { Err(format!("{}: kein Bild", k)) }
        fn bild_neu(&mut self, _: i32, _: i32, k: &str) -> Result<i64, String> { Err(format!("{}: kein Bild", k)) }
    }

    fn funktion(n: &str) -> Value { Value::FuncRef(std::rc::Rc::from(n)) }
    fn ganz(r: Result<Option<Value>, String>) -> i64 {
        match r { Ok(Some(Value::Int(n))) => n, andere => panic!("keine Zahl: {:?}", andere.map(|o| o.map(|v| v.fmt()))) }
    }

    /// Ist ein Rueckruf gescheitert, ruft der Befehl nichts mehr: der erste
    /// Fehler bleibt, die zweite Funktion laeuft nicht.
    #[test]
    fn nach_einem_fehler_ruft_der_befehl_nichts_mehr() {
        pruefhalt();
        let mut w = HaltWirt::default();
        assert_eq!(ganz(rufen("pruefhalt_watch", &[funktion("kaputt")], &mut w)), 0);
        assert_eq!(ganz(rufen("pruefhalt_watch", &[funktion("merken")], &mut w)), 1);
        let e = fehler_von(rufen("pruefhalt_twice", &[Value::Int(0), Value::Int(1)], &mut w));
        assert_eq!(e, "Index 5 ausserhalb [0..0]");
        assert!(w.gesehen.is_empty(), "nach dem Fehler noch gerufen: {}", w.gesehen.len());
        // Ohne Fehler laufen beide.
        rufen("pruefhalt_twice", &[Value::Int(1), Value::Int(1)], &mut w).unwrap();
        assert_eq!(w.gesehen.len(), 2);
    }

    /// Eine Funktion halten, nach dem Befehl rufen, verschachtelt rufen,
    /// loslassen -- auch aus einem fremden Faden.
    #[test]
    fn gehaltene_funktionen() {
        pruefhalt();
        let mut w = HaltWirt::default();
        let vorher = gehalten_anzahl();
        // 0: doppelt, 1: innen, 2: aussen, 3: merken
        for (i, n) in ["doppelt", "innen", "aussen", "merken"].iter().enumerate() {
            assert_eq!(ganz(rufen("pruefhalt_watch", &[funktion(n)], &mut w)), i as i64);
        }
        assert_eq!(gehalten_anzahl(), vorher + 4);
        // Der Befehl, der hielt, ist vorbei -- gerufen wird spaeter.
        assert_eq!(ganz(rufen("pruefhalt_fire", &[Value::Int(0), Value::Int(5)], &mut w)), 10);
        // Verschachtelt: innen ruft PRUEFHALT_FIRE(0, 21) = 42, +1.
        assert_eq!(ganz(rufen("pruefhalt_fire", &[Value::Int(1), Value::Int(0)], &mut w)), 43);
        // Ein Befehl, der weder FUNCREF hat noch in ruft_code! steht, darf
        // nicht rufen.
        let e = fehler_von(rufen("pruefhalt_nocode", &[Value::Int(0), Value::Int(5)], &mut w));
        assert!(e.starts_with("PRUEFHALT_NOCODE:") && e.contains("ruft_code!"), "{}", e);
        // Halten nimmt nur eine Funktion.
        let e = fehler_von(rufen("pruefhalt_watch", &[Value::Int(3)], &mut w));
        assert_eq!(e, "PRUEFHALT_WATCH: erwartet FUNCREF (Arg 1), erhalten INTEGER");
        // Loslassen: danach ist die Nummer unbekannt; doppelt ist still.
        rufen("pruefhalt_let", &[Value::Int(0)], &mut w).unwrap();
        rufen("pruefhalt_let", &[Value::Int(0)], &mut w).unwrap();
        let e = fehler_von(rufen("pruefhalt_fire", &[Value::Int(0), Value::Int(5)], &mut w));
        assert!(e.contains("nicht (mehr)"), "{}", e);
        // Aus einem fremden Faden: vorgemerkt, beim naechsten Befehl erledigt.
        let f = gehaltene(3);
        let n = gehalten_anzahl();
        std::thread::spawn(move || f.loslassen()).join().unwrap();
        assert_eq!(gehalten_anzahl(), n, "erst vorgemerkt");
        // Ein Befehl in einem anderen Faden darf sie nicht wegnehmen.
        std::thread::spawn(vorgemerkte_loslassen).join().unwrap();
        let _ = rufen("pruefhalt_pair", &[], &mut w);
        assert_eq!(gehalten_anzahl(), n - 1, "beim naechsten Befehl losgelassen");
    }

    /// Ein Modul darf im inneren Befehl nicht den DhRuf des aeusseren
    /// benutzen: der Fehler steht am inneren und kommt durch den Rueckruf
    /// beim aeusseren an.
    #[test]
    fn aeusserer_ruf_im_inneren_befehl() {
        pruefhalt();
        let mut w = HaltWirt::default();
        let i = ganz(rufen("pruefhalt_watch", &[funktion("aussen")], &mut w));
        let e = fehler_von(rufen("pruefhalt_merk", &[Value::Int(i)], &mut w));
        assert!(e.contains("PRUEFHALT_OUTER") && e.contains("innersten"), "{}", e);
        // Ausserhalb jedes Befehls: nichts passiert, kein Absturz.
        assert!(LAUFEND.with(|l| l.borrow().is_empty()));
    }

    /// Handles anlegen ohne Rueckgabe, ein bestehendes zurueckgeben, zu
    /// einem Zeiger suchen, als Argument an eine Funktion geben.
    #[test]
    fn handle_nummern() {
        pruefhalt();
        let mut w = HaltWirt::default();
        let paar = rufen("pruefhalt_pair", &[], &mut w).unwrap().unwrap();
        let Value::Array(f) = paar else { panic!("kein Feld") };
        let (a, b) = { let f = f.borrow(); (f.cells.get(0), f.cells.get(1)) };
        let (Value::Int(a), Value::Int(b)) = (a, b) else { panic!("keine Zahlen") };
        assert_ne!(a, b);
        assert_eq!(ganz(rufen("pruefhalt_teil", &[Value::Int(b)], &mut w)), 2);
        // Dasselbe Handle zurueck, als Handle seines Typs.
        let h = rufen("pruefhalt_same", &[Value::Int(a)], &mut w).unwrap().unwrap();
        let Value::Handle(art, nr) = h else { panic!("kein Handle") };
        assert_eq!((crate::handle::name(art), nr), ("PRUEFTEIL", a));
        // Suchen findet die Nummer zum Zeiger.
        assert_eq!(ganz(rufen("pruefhalt_find", &[Value::Int(b)], &mut w)), b);
        // Ein Handle als Argument einer Funktion: als Handle seines Typs;
        // eine Art, die das Modul nicht hat, ist ein Fehler.
        let i = ganz(rufen("pruefhalt_watch", &[funktion("merken")], &mut w));
        rufen("pruefhalt_give", &[Value::Int(i), Value::Int(a)], &mut w).unwrap();
        let Some(Value::Handle(art, nr)) = w.gesehen[0].first().cloned() else { panic!("kein Handle: {}", w.gesehen[0].len()) };
        assert_eq!((crate::handle::name(art), nr), ("PRUEFTEIL", a));
        assert!(matches!(w.gesehen[0][1], Value::Int(n) if n == a), "eine Zahl bleibt eine Zahl");
        let e = fehler_von(rufen("pruefhalt_give_bad", &[Value::Int(i), Value::Int(a)], &mut w));
        assert!(e.contains("Art 5"), "{}", e);
        // Freigegeben: zurueckgeben ist ein Fehler, Suchen findet nichts.
        rufen("pruefhalt_teil_free", &[Value::Int(a)], &mut w).unwrap();
        let e = fehler_von(rufen("pruefhalt_same", &[Value::Int(a)], &mut w));
        assert!(e.contains("PRUEFHALT_TEIL_FREE"), "{}", e);
        let e = fehler_von(rufen("pruefhalt_same", &[Value::Int(9999)], &mut w));
        assert!(e.contains("ungueltig"), "{}", e);
    }

    #[test]
    fn beilagen_stehen_in_der_paket_json() {
        let d = std::env::temp_dir().join(format!("dh_beilagen_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        // Ein Paket: paket.json oben, die Bibliothek im Unterordner ihres
        // Systems, die Laufzeit daneben, eine Lizenzdatei oben.
        let sys = d.join("paket").join(plattform());
        std::fs::create_dir_all(sys.join("laufzeit").join("bin")).unwrap();
        let lib = sys.join(dateiname("m"));
        std::fs::write(&lib, b"").unwrap();
        std::fs::write(d.join("paket").join("LIZENZEN.txt"), b"x").unwrap();
        let json = d.join("paket").join("paket.json");
        std::fs::write(&json, r#"{"name": "m", "beilagen": ["laufzeit", "LIZENZEN.txt", "fehlt"]}"#).unwrap();
        let b = beilagen_von(&lib).unwrap();
        assert_eq!(b.len(), 3);
        assert_eq!(b[0], ("laufzeit".to_string(), Some(sys.join("laufzeit"))));
        assert_eq!(b[1], ("LIZENZEN.txt".to_string(), Some(d.join("paket").join("LIZENZEN.txt"))));
        assert_eq!(b[2], ("fehlt".to_string(), None));
        // Kein Weg aus dem Paket hinaus, keine Liste: ein Fehler mit der Datei.
        std::fs::write(&json, r#"{"beilagen": ["../x"]}"#).unwrap();
        let e = beilagen_von(&lib).unwrap_err();
        assert!(e.contains("paket.json") && e.contains("Weg nach unten"), "{}", e);
        std::fs::write(&json, r#"{"beilagen": "laufzeit"}"#).unwrap();
        assert!(beilagen_von(&lib).unwrap_err().contains("Liste"));
        // Ohne Eintrag oder ohne paket.json: keine.
        std::fs::write(&json, r#"{"name": "m"}"#).unwrap();
        assert!(beilagen_von(&lib).unwrap().is_empty());
        std::fs::remove_file(&json).unwrap();
        assert!(beilagen_von(&lib).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
