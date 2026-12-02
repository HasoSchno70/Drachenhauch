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
//! sie sagen nur am Namen ab (CLAUDE.md, Regel 6) und rufen keinen
//! Drachenhauch-Code (darum duerfen sie in einen Maschinencode-Bereich).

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
    /// Ein Parameter `AS FUNCREF` in der Signatur: der Befehl ruft
    /// Drachenhauch-Code (`ruft_code`).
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
}

unsafe fn ruf<'a>(r: *mut abi::DhRuf) -> &'a mut Ruf<'a> { &mut *(r as *mut Ruf) }

unsafe fn text_von(p: *const u8, n: usize) -> String {
    if p.is_null() || n == 0 { return String::new(); }
    String::from_utf8_lossy(std::slice::from_raw_parts(p, n)).into_owned()
}

/// Die Art im Wert (`Value::Handle`): hinter den eingebauten.
fn wert_art(global: usize) -> u16 { (crate::handle::arten().len() + global) as u16 }

unsafe extern "C" fn gib_ganz(r: *mut abi::DhRuf, n: i64) { ruf(r).ergebnis = Value::Int(n); }
unsafe extern "C" fn gib_zahl(r: *mut abi::DhRuf, x: f64) { ruf(r).ergebnis = Value::Float(x); }
unsafe extern "C" fn gib_bool(r: *mut abi::DhRuf, b: i32) { ruf(r).ergebnis = Value::Bool(b != 0); }
unsafe extern "C" fn gib_text(r: *mut abi::DhRuf, p: *const u8, n: usize) {
    ruf(r).ergebnis = Value::str_rc(&text_von(p, n));
}

unsafe extern "C" fn gib_handle(r: *mut abi::DhRuf, art: u32, zeiger: *mut c_void) {
    let ruf = ruf(r);
    if art as usize >= ruf.art_anzahl {
        ruf.fehler = Some(format!("{}: das Modul gibt ein Handle der Art {} zurueck, es hat {} Arten",
                                  ruf.name, art, ruf.art_anzahl));
        return;
    }
    let global = ruf.art_basis + art as usize;
    let mut reg = sperren();
    let vorrat = &mut reg.arten[global].vorrat;
    vorrat.push(Some(zeiger as usize));
    let nr = (vorrat.len() - 1) as i64;
    ruf.ergebnis = Value::Handle(wert_art(global), nr);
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
    let ruf = ruf(r);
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
    let ruf = ruf(r);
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
    let ruf = ruf(r);
    let t = text_von(p, n);
    let vorn = format!("{}:", ruf.name);
    ruf.fehler = Some(if t.starts_with(&vorn) { t } else { format!("{} {}", vorn, t) });
}

unsafe extern "C" fn fehler_typ(r: *mut abi::DhRuf, stelle: usize, p: *const u8, n: usize) {
    let ruf = ruf(r);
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
        // type_name ist 'static: der Zeiger bleibt gueltig.
        andere => { let tn = andere.type_name(); x.typ = abi::typ::ANDERES; x.text = tn.as_ptr(); x.laenge = tn.len(); }
    }
    x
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
    let ruf = ruf(r);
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
    ruf.halter.push(w);
    *aus = arg_von(ruf.halter.last().expect("eben abgelegt"));
    1
}

/// Schluessel des Eintrags `i` der MAP am Argument `stelle`.
unsafe extern "C" fn map_schluessel(r: *mut abi::DhRuf, stelle: usize, i: usize, aus: *mut abi::DhArg) -> i32 {
    let ruf = ruf(r);
    let k = match ruf.args.get(stelle) {
        Some(Value::Map(m)) => m.borrow().entries().get_index(i).map(|(k, _)| k.clone()),
        Some(v) => { ruf.fehler = Some(crate::argument::erwartet(ruf.name, "MAP", Some(stelle + 1), v)); return 0; }
        None => { ruf.fehler = Some(crate::argument::fehlt(ruf.name, stelle + 1)); return 0; }
    };
    let Some(k) = k else {
        ruf.fehler = Some(format!("{}: Argument {} hat keinen Eintrag {}", ruf.name, stelle + 1, i));
        return 0;
    };
    ruf.halter.push(Value::str_rc(k));
    *aus = arg_von(ruf.halter.last().expect("eben abgelegt"));
    1
}

unsafe extern "C" fn gib_feld(r: *mut abi::DhRuf, t: u32, werte: *const abi::DhArg, n: usize) {
    let ruf = ruf(r);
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
    let ruf = ruf(r);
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
    ruf(r).ergebnis = Value::Buffer(std::rc::Rc::new(std::cell::RefCell::new(b)));
}

/// Die Funktion am Argument `stelle` rufen (Schnittstelle 2b).
unsafe extern "C" fn rueckruf(r: *mut abi::DhRuf, stelle: usize, args: *const abi::DhArg, n: usize,
                              aus: *mut abi::DhArg) -> i32 {
    let ruf = ruf(r);
    let Some(f) = ruf.args.get(stelle).cloned() else {
        ruf.fehler = Some(crate::argument::fehlt(ruf.name, stelle + 1));
        return 0;
    };
    let werte: Vec<Value> = if n == 0 || args.is_null() { Vec::new() }
                            else { std::slice::from_raw_parts(args, n).iter().map(|a| wert_von(a)).collect() };
    match ruf.wirt.rufen(&f, werte, ruf.name) {
        Ok(v) => {
            ruf.halter.push(v);
            *aus = arg_von(ruf.halter.last().expect("eben abgelegt"));
            1
        }
        Err(e) => { ruf.fehler = Some(e); 0 }
    }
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
    let ruf = ruf(r);
    let Some(nr) = bild_nummer(ruf, stelle) else { return 0 };
    let mut groesse = (0, 0);
    match ruf.wirt.bild(nr, ruf.name, false, &mut |_, w, h| groesse = (w, h)) {
        Ok(()) => { *bw = groesse.0; *bh = groesse.1; 1 }
        Err(e) => { ruf.fehler = Some(e); 0 }
    }
}

unsafe extern "C" fn bild_lesen(r: *mut abi::DhRuf, stelle: usize, ziel: *mut u8, laenge: usize) -> i32 {
    let ruf = ruf(r);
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
    let ruf = ruf(r);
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
    let ruf = ruf(r);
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
};

/// Ruft ein Befehl eines Moduls Drachenhauch-Code? Ja, wenn seine Signatur
/// einen Parameter `AS FUNCREF` hat (Schnittstelle 2b) -- dann darf er nicht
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
    let (f, anzeige, art_basis, art_anzahl) = {
        let reg = sperren();
        match finden(&reg, name) {
            Some(b) => (b.rufen, b.anzeige.clone(), b.art_basis, b.art_anzahl),
            None => return Ok(None),
        }
    };
    // Die Texte leben in `a` (Rc<String>) bis zum Ende des Aufrufs; was
    // kein einfacher Wert ist, kommt mit seinem Typnamen.
    let args: Vec<abi::DhArg> = a.iter().map(arg_von).collect();
    let mut ruf = Ruf { name: &anzeige, args: a, art_basis, art_anzahl, ergebnis: Value::Nil, fehler: None,
                        halter: Vec::new(), wirt };
    let rc = unsafe { f(&API, &mut ruf as *mut Ruf as *mut abi::DhRuf, args.as_ptr(), args.len()) };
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
