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

// ------------------------------------------------------------- Aufruf

/// Ein Aufruf, wie die Funktionen von `DhApi` ihn sehen.
struct Ruf<'a> {
    name: &'a str,
    args: &'a [Value],
    art_basis: usize,
    art_anzahl: usize,
    ergebnis: Value,
    fehler: Option<String>,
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

static API: abi::DhApi = abi::DhApi {
    abi: abi::ABI,
    gib_ganz, gib_zahl, gib_bool, gib_text, gib_handle, handle, handle_frei, fehler, fehler_typ,
};

/// Einen Befehl rufen, wenn ein geladenes Modul ihn hat (`None` sonst --
/// die Familie sagt nur am Namen ab).
pub fn rufen(name: &str, a: &[Value]) -> Result<Option<Value>, String> {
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
    let typnamen: Vec<String> = a.iter().map(|v| v.type_name().to_string()).collect();
    let args: Vec<abi::DhArg> = a.iter().zip(&typnamen).map(|(v, tn)| {
        let mut x = abi::DhArg { typ: abi::typ::NIL, _frei: 0, ganz: 0, zahl: 0.0, text: std::ptr::null(), laenge: 0 };
        match v {
            Value::Nil => {}
            Value::Bool(b) => { x.typ = abi::typ::BOOLEAN; x.ganz = *b as i64; }
            Value::Int(n) | Value::Handle(_, n) => { x.typ = abi::typ::INTEGER; x.ganz = *n; }
            Value::Float(f) => { x.typ = abi::typ::FLOAT; x.zahl = *f; }
            Value::Str(s) => { x.typ = abi::typ::STRING; x.text = s.as_ptr(); x.laenge = s.len(); }
            _ => { x.typ = abi::typ::ANDERES; x.text = tn.as_ptr(); x.laenge = tn.len(); }
        }
        x
    }).collect();
    let mut ruf = Ruf { name: &anzeige, args: a, art_basis, art_anzahl, ergebnis: Value::Nil, fehler: None };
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
    sperren().module.last_mut().expect("eben eingetragen")._lib = Some(lib);
    Ok(geladen)
}

#[cfg(not(feature = "ffi"))]
fn laden(_name: &str, pfad: &Path) -> Result<String, String> {
    Err(format!("{}: eigene Module gibt es in dieser Laufzeit nicht (ohne ffi gebaut)", pfad.display()))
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
            signatur: sig, rufen: f, art_basis, art_anzahl: arten.len(),
        })
    }).collect();
    let mut reg = sperren();
    for (k, b) in fertig { reg.befehle.insert(k, b); }
    Ok(name)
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

    #[test]
    fn schnittstellen() {
        assert!(abi_passt(1, 1));
        assert!(abi_passt(1, 2), "ein aelteres Modul laedt in einer neueren Laufzeit");
        assert!(!abi_passt(2, 1), "ein neueres Modul nicht");
        assert!(!abi_passt(0, 1));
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
        let h = rufen("pruefkiste_new", &[]).unwrap().unwrap();
        let Value::Handle(art, nr) = h else { panic!("kein Handle") };
        assert_eq!(crate::handle::name(art), "PRUEFKISTE");
        assert_eq!(crate::handle::art("Pruefkiste"), Some(art));
        assert!(matches!(rufen("pruefkiste_get", &[Value::Int(nr)]).unwrap(), Some(Value::Int(7))));
        assert!(matches!(rufen("pruefkiste_free", &[Value::Int(nr)]).unwrap(), Some(Value::Nil)));
        // doppelt freigeben ist still, danach ist es ein Grabstein
        assert!(rufen("pruefkiste_free", &[Value::Int(nr)]).is_ok());
        let e = fehler_von(rufen("pruefkiste_get", &[Value::Int(nr)]));
        assert!(e.contains("PRUEFKISTE_GET") && e.contains("PRUEFKISTE_FREE"), "{}", e);
        let e = fehler_von(rufen("pruefkiste_get", &[Value::Int(99)]));
        assert!(e.contains("ungueltig"), "{}", e);
        let e = fehler_von(rufen("pruefkiste_hello$", &[Value::Int(1)]));
        assert_eq!(e, "PRUEFKISTE_HELLO$: erwartet STRING (Arg 1), erhalten INTEGER");
        let t = rufen("pruefkiste_hello", &[Value::str_rc("du")]).unwrap().unwrap();
        assert_eq!(t.fmt(), "hallo du");
        assert_eq!(fehler_von(rufen("pruefkiste_fail", &[])), "PRUEFKISTE_FAIL: geht nicht");
        assert!(rufen("pruefkiste_gibts_nicht", &[]).unwrap().is_none());
        // ein zweites Mal aus einer anderen Datei ist ein Fehler
        assert!(unsafe { eintragen(&MODUL, "pruefkiste", Path::new("anders.dll")) }.is_err());
    }
}
