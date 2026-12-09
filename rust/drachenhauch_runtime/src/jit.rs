//! Maschinencode fuer reine Zahlenfunktionen (M3, docs/intern/entwurf-maschinencode.md).
//!
//! Uebersetzt wird eine FUNCTION/SUB nur, wenn sie REIN ist: Parameter,
//! Locals und Rueckgabe sind INTEGER, FLOAT oder BOOLEAN, und sie tut nichts
//! als rechnen, vergleichen, springen, globale Zahl-Variablen lesen und
//! schreiben und andere solche Funktionen rufen. Keine Builtins, keine
//! Ausgabe.
//!
//! **Globale Variablen im Schatten (M4 Schritt 1):** der Maschinencode liest
//! und schreibt sie in einer Schattenkopie (`Kontext::schatten`, je Platz ein
//! Merkbyte: 0 = noch nicht geholt, 1 = geholt, 2 = geaendert). Erst wenn der
//! Aufruf OHNE Fehler zurueckkommt, schreibt die VM die geaenderten Plaetze
//! in ihre Slots. Damit bleibt die Funktion fuer die VM rein: gibt der
//! Maschinencode auf, ist nichts geschehen, und die VM rechnet von vorn.
//!
//! **Schleifen (M4 Schritt 2/3)** werden beim ersten Ruecksprung als Bereich
//! uebersetzt, mit den Arten, die ihre Locals da haben; sie duerfen Felder
//! von INTEGER/FLOAT lesen und schreiben. Ein Fehler mitten im Bereich gibt
//! NICHT auf, sondern steigt am fehlerhaften Befehl aus (`Aussteig`): der
//! Stand davor geht an die VM, und sie fuehrt den Befehl selbst aus.
//!
//! **Die VM bleibt die Wahrheit** -- und weil eine reine Funktion keine
//! Nebenwirkung hat, ist das hier woertlich zu nehmen: bei JEDEM Fehler
//! (Ueberlauf, Division durch 0, verlustbehaftete Umwandlung, fehlendes
//! RETURN, zu tiefe Rekursion, Vergleich mit NaN) gibt der Maschinencode
//! auf, und die VM rechnet denselben Aufruf noch einmal. Sie liefert dann
//! genau ihre Meldung mit genau ihrer Zeile. Es gibt also keine zweite
//! Fassung einer Fehlermeldung, nur eine zweite Fassung des Rechnens -- und
//! die prueft `tests/pruef/laufzeit/jit.dhtest` samt der ganzen Sammlung mit und
//! ohne Maschinencode.
//!
//! **Seit M5 an per Vorgabe**; `DHRT_JIT=aus` laesst alles in der VM (die CI
//! faehrt beide Wege).

use std::collections::HashMap;

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{types, AbiParam, Block, InstBuilder, MemFlagsData, Type, UserFuncName};
use cranelift_codegen::ir::Value as CWert;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, FuncId, Linkage, Module};

use std::cell::RefCell;
use std::rc::Rc;

use crate::model::{op, Arg, Func, Program};
use crate::value::{value_eq, Value};
use crate::vm::Slot;

/// Die Art eines Wertes im Maschinencode. `N` ist das NIL, das der Aufruf
/// einer SUB auf den Stapel legt -- es darf nur wieder weggeworfen werden.
/// `Feld(nr)` ist ein Feld von INTEGER oder FLOAT, das eine Schleife beim
/// Eintritt vorfindet (nur in Bereichen, siehe `FeldInfo`); der Wert im
/// Maschinencode ist bedeutungslos, die Daten beschreibt der Kontext.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Art { I, F, B, N, Feld(u16), Obj(u16), W, S(u16) }

/// `S(k)`: die Signatur einer Funktion aus einer Bibliothek (`DECLARE ...
/// LIB`, Konstante k), die nur Zahlen nimmt und liefert. Sie liegt nur auf
/// dem Stapel, bis `CALL_BUILTIN "__ffi"` sie verbraucht; im Maschinencode
/// ist sie der Zeiger auf die Konstante. So laeuft ein Aufruf einer
/// Bibliothek im getypten Bereich (`ffi_zahlen`), statt den ganzen Bereich
/// in den Wertemodus zu zwingen.

/// `W` (M4 Schritt 5): ein beliebiger Wert -- Text, MAP, Feld, Objekt --, der
/// in einem Werteplatz des Kontexts liegt (`Kontext::werte`: je Local ein
/// Platz, dahinter je Stapeltiefe einer). Der Maschinencode fasst ihn nie
/// selbst an, nur ueber die Helfer `w_*`; das Zaehlen der Verweise bleibt beim
/// Rust-Code. Nur in Bereichen im Wertemodus (`Bereich::modus_w`).

/// Was in einem Feld steht: Zahlen direkt (Speicher der VM) oder Werte
/// (ein Feld von Werten oder ein Tupel) -- dann mit der Art, die jedes
/// Element haben muss; ein Element anderer Art laesst aussteigen.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Elem { I, F, Wert(Art) }

/// Eine Klasse, deren Objekte im Bereich vorkommen: ihre Lage (die
/// Instanzen zeigen darauf -- dieselbe Lage heisst dieselbe Klasse) und ihr
/// Name (Schluessel in `Program::classes`). Objekte sind im Maschinencode
/// Zeiger auf `RefCell<Instance>`; ihre Felder liest und schreibt er ueber
/// die Helfer `feld_lesen_*`/`feld_setzen_*`, weil die Lage eines `Value`
/// im Speicher nicht festgelegt ist.
///
/// Eine **Familie** (Weg F aus docs/intern/entwurf-schnittstellen.md): Objekte
/// mehrerer Unterklassen einer gemeinsamen Vorfahrin, etwa Kreise und
/// Quadrate in einem `ARRAY OF Form`. Dann ist `lage`/`name` die der
/// Vorfahrin (ihre Felder liegen bei allen auf demselben Platz, Vorfahren
/// zuerst), `familie` die Lagen der Mitglieder. Bis 2026-10-22 kannte der
/// Maschinencode nur genau eine Lage je Art: in einem gemischten Feld stieg
/// er bei jedem Element der zweiten Klasse aus (b_poly: 500 000 Mal).
#[derive(Clone, Debug)]
struct Klasse {
    lage: *const crate::value::Layout,
    name: String,
    /// Leer: genau diese Klasse. Sonst die Lagen der Mitglieder.
    familie: Vec<*const crate::value::Layout>,
    /// Fuer `wert_bits`: [Zahl, Lage 1, Lage 2 ...], fuer die Dauer des
    /// Programms (der Maschinencode traegt den Zeiger als Konstante).
    pruef: u64,
}

/// Hoechstens so viele Klassen in einer Familie -- mehr Vergleiche vor jedem
/// Aufruf lohnen nicht, dann bleibt es beim Wertemodus der VM.
const FAMILIE_MAX: usize = 4;

impl Klasse {
    /// Gehoert ein Objekt mit dieser Lage dazu?
    fn passt(&self, l: *const crate::value::Layout) -> bool {
        if self.familie.is_empty() { std::ptr::eq(self.lage, l) } else { self.familie.iter().any(|m| std::ptr::eq(*m, l)) }
    }
    /// (Art-Code, Lage) fuer `wert_bits`: 4 = genau diese Lage, 5 = eine der Familie.
    fn code(&self) -> (i64, i64) {
        if self.familie.is_empty() { (4, self.lage as i64) } else { (5, self.pruef as i64) }
    }
    /// Die Lagen, die ein Aufruf unterscheiden muss.
    fn lagen(&self) -> Vec<*const crate::value::Layout> {
        if self.familie.is_empty() { vec![self.lage] } else { self.familie.clone() }
    }
}

fn klasse_nr(klassen: &mut Vec<Klasse>, lage: *const crate::value::Layout, name: &str) -> u16 {
    match klassen.iter().position(|k| std::ptr::eq(k.lage, lage) && k.familie.is_empty()) {
        Some(i) => i as u16,
        None => { klassen.push(Klasse { lage, name: name.to_string(), familie: Vec::new(), pruef: 0 }); (klassen.len() - 1) as u16 }
    }
}

/// Die Familie der Klassen `namen` (mit ihren Lagen): die naechste
/// gemeinsame Vorfahrin, oder None, wenn es keine gibt oder es zu viele sind.
fn familie_nr(prog: &Program, klassen: &mut Vec<Klasse>, mitglieder: &[(*const crate::value::Layout, String)]) -> Option<u16> {
    if mitglieder.len() < 2 || mitglieder.len() > FAMILIE_MAX { return None; }
    let kette = |n: &str| -> Vec<String> {
        let mut k = Vec::new();
        let mut cur = Some(n.to_string());
        while let Some(c) = cur {
            if k.len() > 64 { break; }
            cur = prog.classes.get(&c).filter(|ci| !ci.parent_name.is_empty()).map(|ci| ci.parent_name.clone());
            k.push(c);
        }
        k
    };
    let erste = kette(&mitglieder[0].1);
    let ahnin = erste.iter().find(|a| mitglieder[1..].iter().all(|(_, n)| kette(n).contains(a)))?.clone();
    let ci = prog.classes.get(&ahnin)?;
    let lage = Rc::as_ptr(&ci.layout);
    let mut lagen: Vec<*const crate::value::Layout> = mitglieder.iter().map(|(l, _)| *l).collect();
    lagen.sort_by_key(|l| *l as usize);
    if let Some(i) = klassen.iter().position(|k| std::ptr::eq(k.lage, lage) && k.familie == lagen) {
        return Some(i as u16);
    }
    let mut tafel: Vec<u64> = vec![lagen.len() as u64];
    tafel.extend(lagen.iter().map(|l| *l as u64));
    let pruef = Box::leak(tafel.into_boxed_slice()).as_ptr() as u64;
    klassen.push(Klasse { lage, name: ahnin, familie: lagen, pruef });
    Some((klassen.len() - 1) as u16)
}

/// Die Art eines Platzes vom Typ der Klasse `typ`: die Klasse selbst mit
/// allen Unterklassen als Familie (hoechstens FAMILIE_MAX), sonst genau die
/// Klasse. Sicher seit 2026-10-22, weil die Laufzeit in einen solchen Platz
/// nur noch NIL und Instanzen von `typ` oder einer Unterklasse laesst
/// (`value::klasse_pruefen`) -- vorher konnte dort alles liegen. None: keine
/// Klasse (oder ein STRUCT, der als Wert kopiert wird).
fn familie_des_typs(prog: &Program, klassen: &mut Vec<Klasse>, typ: &str) -> Option<u16> {
    let ci = prog.classes.get(typ)?;
    // Ein Platz vom Typ einer Schnittstelle haelt Objekte beliebiger, nicht
    // verwandter Klassen -- er gilt wie ein Platz ohne Typ.
    if ci.is_struct || ci.is_interface { return None; }
    let stammt = |n: &str| -> bool {
        let mut cur = Some(n.to_string());
        let mut tiefe = 0;
        while let Some(c) = cur {
            if c == typ { return true; }
            tiefe += 1;
            if tiefe > 64 { return false; }
            cur = prog.classes.get(&c).filter(|x| !x.parent_name.is_empty()).map(|x| x.parent_name.clone());
        }
        false
    };
    let mut mitglieder: Vec<(*const crate::value::Layout, String)> = prog.classes.iter()
        .filter(|(n, c)| !c.is_struct && stammt(n))
        .map(|(n, c)| (Rc::as_ptr(&c.layout), n.clone())).collect();
    mitglieder.sort_by_key(|(l, _)| *l as usize);
    if mitglieder.len() <= 1 { return Some(klasse_nr(klassen, Rc::as_ptr(&ci.layout), typ)); }
    familie_nr(prog, klassen, &mitglieder).or_else(|| Some(klasse_nr(klassen, Rc::as_ptr(&ci.layout), typ)))
}

/// Die Art der Elemente eines Feldes von Werten: die des ersten, oder --
/// stecken Objekte mehrerer Unterklassen darin -- ihre Familie.
fn elemente_art(prog: &Program, w: &[Value], klassen: &mut Vec<Klasse>) -> Option<Art> {
    let erste = wert_art(w.first()?, klassen)?;
    if !matches!(erste, Art::Obj(_)) { return Some(erste); }
    let mut mitglieder: Vec<(*const crate::value::Layout, String)> = Vec::new();
    // Ein langes Feld nur am Anfang ansehen -- spaetere Fremde lassen
    // aussteigen wie bisher.
    for v in w.iter().take(4096) {
        let Value::Instance(rc) = v else { return Some(erste) };
        let Ok(b) = rc.try_borrow() else { return Some(erste) };
        let l = Rc::as_ptr(&b.layout);
        if !mitglieder.iter().any(|(m, _)| std::ptr::eq(*m, l)) {
            mitglieder.push((l, b.class_name.to_string()));
            if mitglieder.len() > FAMILIE_MAX { return Some(erste); }
        }
    }
    if mitglieder.len() < 2 { return Some(erste); }
    Some(familie_nr(prog, klassen, &mitglieder).map(Art::Obj).unwrap_or(erste))
}

/// Art eines einzelnen Wertes, Objekte eingeschlossen.
fn wert_art(v: &Value, klassen: &mut Vec<Klasse>) -> Option<Art> {
    match v {
        Value::Instance(rc) => {
            let b = rc.borrow();
            Some(Art::Obj(klasse_nr(klassen, Rc::as_ptr(&b.layout), &b.class_name)))
        }
        _ => art_von_wert(v),
    }
}

/// Platz und Art des Feldes `name` einer Klasse. `mit_props`: eine PROPERTY
/// dieses Namens laesst den Bereich in der VM (LOAD/STORE_MEMBER fragen
/// danach, LOAD/STORE_FIELD in einer Methode nicht). Ein Feld, das selbst ein
/// Objekt haelt, hat die Art seiner deklarierten Klasse.
fn feld_von(prog: &Program, klassen: &mut Vec<Klasse>, k: usize, name: &str, mit_props: bool) -> Result<(usize, Art), String> {
    let kl = klassen[k].clone();
    let lage = unsafe { &*kl.lage };
    if mit_props {
        if let Some(ci) = prog.classes.get(kl.name.as_str()) {
            if ci.props_alle.contains(&name.to_lowercase()) { return Err(format!("PROPERTY {}", name)); }
        }
    }
    let platz = *lage.index.get(name).ok_or_else(|| format!("{} hat kein Feld {}", kl.name, name))? as usize;
    let typ = lage.typen[platz].as_str();
    // Eine Familie: jedes Mitglied muss das Feld auf demselben Platz mit
    // demselben Typ haben (eine Unterklasse darf es neu deklarieren) und darf
    // keine PROPERTY dieses Namens haben.
    for m in &kl.familie {
        let ml = unsafe { &**m };
        if ml.index.get(name).map(|&p| p as usize) != Some(platz) || ml.typen[platz] != typ {
            return Err(format!("Feld {} liegt in den Klassen der Familie {} verschieden", name, kl.name));
        }
        if mit_props && prog.classes.values().any(|ci| std::ptr::eq(Rc::as_ptr(&ci.layout), *m)
            && ci.props_alle.contains(&name.to_lowercase())) {
            return Err(format!("PROPERTY {} in einer Unterklasse von {}", name, kl.name));
        }
    }
    let a = match art_von_typ(typ) {
        Some(a) => a,
        None => match prog.classes.get(typ) {
            // Ein Feld vom Typ einer Schnittstelle kann Objekte fremder
            // Klassen halten; welche, weiss erst die Laufzeit.
            Some(ci) if ci.is_interface => return Err(format!("Feld {} vom Typ der Schnittstelle '{}'", name, typ)),
            Some(ci) if !typ.is_empty() => Art::Obj(familie_des_typs(prog, klassen, typ)
                .unwrap_or_else(|| klasse_nr(klassen, Rc::as_ptr(&ci.layout), typ))),
            _ => return Err(format!("Feld {} vom Typ '{}'", name, typ)),
        },
    };
    Ok((platz, a))
}

/// Woher ein Feld einer Schleife kommt: aus einem Local oder einem globalen
/// Platz -- beim Eintritt holt die VM es von dort und beschreibt es im
/// Kontext (Zeiger, Groessen, Schritte).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Quelle { Lokal(usize), Global(usize) }

#[derive(Clone, Copy, PartialEq, Debug)]
struct FeldInfo {
    quelle: Quelle,
    elem: Elem,
    dims: u8,
    /// Ein Tupel (unveraenderlich, eine Dimension) statt eines Feldes.
    tupel: bool,
    /// Ein Feld mit eigener Untergrenze (`DIM a[1 TO 9]`): die Beschreibung
    /// traegt dann je Dimension die Untergrenze mit, und jeder Index wird um
    /// sie verschoben. Felder ab 0 bekommen denselben Code wie vorher.
    unten: bool,
}

impl FeldInfo {
    /// Die Art eines gelesenen Elements.
    fn art(&self) -> Art {
        match self.elem { Elem::I => Art::I, Elem::F => Art::F, Elem::Wert(a) => a }
    }
    /// Bytes je Element: 8 fuer Zahlen, sonst ein ganzer `Value`.
    fn breite(&self) -> i64 {
        match self.elem { Elem::Wert(_) => std::mem::size_of::<Value>() as i64, _ => 8 }
    }
}

/// Ein Feld von Zahlen (INTEGER/FLOAT), ein Feld von Werten oder ein Tupel,
/// dessen erstes Element eine Zahl, ein Wahrheitswert oder ein Objekt ist:
/// (Element, Dimensionen, Tupel?, eigene Untergrenze?). Alles andere bleibt
/// der VM.
fn feld_beschreiben(prog: &Program, v: &Value, klassen: &mut Vec<Klasse>) -> Option<(Elem, u8, bool, bool)> {
    match v {
        Value::Array(a) => {
            let a = a.borrow();
            if a.dims.is_empty() || a.dims.len() > 8 { return None; }
            let d = a.dims.len() as u8;
            let unten = !a.unten.is_empty();
            match &a.cells {
                crate::value::Cells::Int(_) => Some((Elem::I, d, false, unten)),
                crate::value::Cells::Float(_) => Some((Elem::F, d, false, unten)),
                crate::value::Cells::Val(w) => Some((Elem::Wert(elemente_art(prog, w, klassen)?), d, false, unten)),
            }
        }
        Value::Tuple(t) => Some((Elem::Wert(elemente_art(prog, t, klassen)?), 1, true, false)),
        _ => None,
    }
}

/// Passt ein Wert beim Eintritt noch zu dem Feld, fuer das gebaut wurde?
/// Bei Werten wird nur die Form geprueft -- jedes Element prueft der
/// Maschinencode beim Lesen.
fn feld_passt(v: &Value, fi: &FeldInfo) -> bool {
    match (v, fi.elem) {
        (Value::Tuple(t), Elem::Wert(_)) => fi.tupel && !t.is_empty(),
        (Value::Array(a), e) => {
            let a = a.borrow();
            // Mit und ohne Untergrenze ist anderer Code -- ein Feld, das
            // inzwischen die andere Form hat, braucht einen neuen Bau.
            !fi.tupel && a.dims.len() == fi.dims as usize && a.unten.is_empty() != fi.unten && matches!((&a.cells, e),
                (crate::value::Cells::Int(_), Elem::I) | (crate::value::Cells::Float(_), Elem::F)
                | (crate::value::Cells::Val(_), Elem::Wert(_)))
        }
        _ => false,
    }
}

fn art_von_typ(t: &str) -> Option<Art> {
    match t {
        "integer" => Some(Art::I),
        "float" => Some(Art::F),
        "boolean" => Some(Art::B),
        _ => None,
    }
}

fn art_von_wert(v: &Value) -> Option<Art> {
    match v {
        Value::Int(_) | Value::Handle(..) => Some(Art::I),
        Value::Float(_) => Some(Art::F),
        Value::Bool(_) => Some(Art::B),
        _ => None,
    }
}

fn zahl(a: Art) -> bool { matches!(a, Art::I | Art::F) }
fn skalar(a: Art) -> bool { matches!(a, Art::I | Art::F | Art::B) }

/// Geteilt zwischen VM und Maschinencode (Versaetze fest: 0, 8, 16).
#[repr(C)]
pub struct Kontext {
    pub fehler: u64,
    pub tiefe: u64,
    pub grenze: u64,
    /// Schatten der globalen Plaetze (Werte als u64) und je Platz ein
    /// Merkbyte (0 frei, 1 geholt, 2 geaendert) -- Versatz 24 und 32.
    schatten: *mut u64,
    marken: *mut u8,
    /// Die Slots der VM und je Platz die erwartete Art (1 I, 2 F, 3 B) --
    /// nur fuer `global_holen`.
    slots: *const Option<Rc<RefCell<Slot>>>,
    n_slots: u64,
    arten: *const u8,
    /// Nur Bereiche: der Stapel beim Aussteigen mitten in der Schleife
    /// (Versatz 64) und die Beschreibung der Felder (Versatz 72): je Feld
    /// Zeiger auf die Daten, dann die Groessen, dann die Schritte.
    stapel: *mut u64,
    felder: *const u64,
    /// Nur Bereiche in einer Methode: `Self` als Zeiger (Versatz 80).
    selbst: u64,
    /// Nur Wertemodus: die Werteplaetze (Versatz 88; Local s = Platz s,
    /// Stapeltiefe d = Platz n_lokal_gesamt + d).
    werte: *mut Value,
    /// Nur Wertemodus: die VM, fuer Befehle der uebrigen Familien (Grafik,
    /// gui, Datei ...), und die Meldung, wenn einer davon scheitert -- die
    /// VM gibt sie an seiner Stelle aus, statt ihn noch einmal zu rufen.
    vm: *mut crate::vm::Vm<'static>,
    meldung: Option<String>,
    /// Nur Funktionen (nicht Bereiche): jede geschriebene Objekt-Feld mit dem
    /// alten Wert -- gibt der Maschinencode auf, stellt der Einstieg sie
    /// zurueck, und die VM rechnet den Aufruf von vorn.
    journal: *mut Vec<(u64, u64, Value)>,
    /// Nur Bereiche: das Journal, das der Bereich fuer die Dauer eines
    /// Methodenaufrufs nach `journal` legt. Gibt die Methode auf, steigt der
    /// Bereich vor dem Aufruf aus, und die VM ruft sie noch einmal -- ihre
    /// Schreibungen muessen dann zurueck sein. Die eigenen Schreibungen des
    /// Bereichs gehoeren NICHT hinein (sie gelten, und sie waeren bei
    /// 10 000 Objekten mal 100 Runden ein unnoetig grosses Journal).
    journal_bereich: *mut Vec<(u64, u64, Value)>,
    /// Nur Bereiche: wie oft der Maschinencode am Kopf der Schleife vorbeikam
    /// -- die Runden, die er selbst gerechnet hat. `schleife` vergleicht sie
    /// mit den Ausstiegen mitten drin (siehe `Schleife::vergeblich`).
    runden: u64,
}

const K_RUNDEN: i32 = std::mem::offset_of!(Kontext, runden) as i32;
const K_JOURNAL: i32 = std::mem::offset_of!(Kontext, journal) as i32;
const K_JOURNAL_BEREICH: i32 = std::mem::offset_of!(Kontext, journal_bereich) as i32;

/// Nach einem Methodenaufruf aus einem Bereich: gab sie auf, ihre
/// Feldschreibungen zuruecknehmen, sonst vergessen; das Journal wieder aus.
/// Reine Zahlenbefehle, die Cranelift nicht als Anweisung hat (M4 Schritt 8).
/// Dieselben Rust-Funktionen wie in builtins.rs -- darum bitgleich.
extern "C" fn mathe1(art: i64, x: f64) -> f64 {
    match art {
        0 => x.sin(), 1 => x.cos(), 2 => x.tan(), 3 => x.atan(),
        4 => x.exp(), 5 => x.ln(), 6 => x.asin(), _ => x.acos(),
    }
}

extern "C" fn mathe2(art: i64, x: f64, y: f64) -> f64 {
    match art { 0 => x.atan2(y), 1 => x.hypot(y), _ => x.powf(y) }
}

/// Ist Konstante k die Signatur einer Bibliothek-Funktion nur mit Zahlen?
/// Analyse und Codegen fragen dieselbe Stelle, sonst liefen sie auseinander.
fn ffi_konstante(f: &Func, k: usize) -> Option<u16> {
    let Value::Str(t) = f.constants.get(k)? else { return None };
    if !t.contains(crate::ffi::TRENNER) || crate::ffi::rueckrufe_vergeben() { return None; }
    crate::ffi::zahlen_signatur(t)?;
    u16::try_from(k).ok()
}

/// Ein Aufruf einer Bibliothek aus dem getypten Bereich (`Art::S`): die
/// Werte in `plaetze`, das Ergebnis nach `rueck`. 0 = gerufen, sonst
/// aussteigen vor dem Befehl (die VM ruft und meldet).
extern "C" fn ffi_zahlen(sig: i64, plaetze: *const u64, n: i64, rueck: *mut u64) -> i64 {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let v = unsafe { &*(sig as *const Value) };
        let pl = unsafe { std::slice::from_raw_parts(plaetze, n as usize) };
        crate::ffi::zahlen_rufen(v, pl)
    }));
    match r {
        Ok(Some(x)) => { unsafe { *rueck = x; } 0 }
        _ => 1,
    }
}

/// Welche eingebauten Befehle der getypte Maschinencode selbst rechnet, und
/// mit welcher Art Ergebnis. Nur Zahlen (INTEGER/FLOAT) als Argumente; jeder
/// Fehlerfall der VM (ABS von MIN, SQR negativ, INT ausserhalb, LOG <= 0,
/// ASIN/ACOS ausserhalb [-1, 1]) steigt aus, und die VM meldet ihn. Keiner
/// dieser Namen wird von einer frueheren Familie beantwortet (nachgesehen),
/// der Merkplatz braucht also nicht gefragt zu werden.
fn zahl_befehl(name: &str, arts: &[Art]) -> Option<Art> {
    if arts.is_empty() || !arts.iter().all(|a| matches!(a, Art::I | Art::F)) { return None; }
    let gleich = arts.iter().all(|a| *a == arts[0]);
    match (name, arts.len()) {
        ("abs", 1) => Some(arts[0]),
        ("int" | "floor" | "ceil" | "round" | "sgn" | "sign", 1) => Some(Art::I),
        ("flt" | "sqr" | "sqrt" | "sin" | "cos" | "tan" | "atan" | "exp" | "log"
         | "asin" | "acos" | "deg" | "rad" | "frac", 1) => Some(Art::F),
        ("atan2" | "hypot", 2) => Some(Art::F),
        ("lerp", 3) => Some(Art::F),
        // Sie liefern einen der WERTE -- seine Art steht nur fest, wenn alle
        // dieselbe haben.
        ("min" | "max", _) if gleich => Some(arts[0]),
        ("clamp", 3) if gleich => Some(arts[0]),
        // Nur mit Ganzzahlen: eine Kommazahl rundet `need_int_gerundet`, und
        // das muesste hier genauso geschehen (M4 Schritt 14).
        ("rgb", 3) | ("rgba", 4) if arts.iter().all(|a| *a == Art::I) => Some(Art::I),
        _ => None,
    }
}

/// Eine vorbelegte Konstante (Farbe, Taste, PI/TAU), die `LOAD_NAME` laedt:
/// sie hat keinen Platz, ist unveraenderlich (Zuweisen ist ein Fehler) und
/// wird darum als Zahl eingesetzt -- ausser ein Platz heisst genauso, dann
/// hat das Programm den Namen selbst angelegt (M4 Schritt 9).
fn vorbelegt(prog: &Program, f: &Func, ins: &crate::model::Instr) -> Option<Value> {
    let name = match f.constants.get(ins.arg.as_usize()) { Some(Value::Str(n)) => n.to_lowercase(), _ => return None };
    if !crate::vm::ist_vorbelegter_name(&name) || prog.global_names.iter().any(|g| g.eq_ignore_ascii_case(&name)) {
        return None;
    }
    match name.as_str() {
        "pi" => Some(Value::Float(std::f64::consts::PI)),
        "tau" => Some(Value::Float(std::f64::consts::TAU)),
        _ => crate::vm::DEFAULT_COLORS.iter().chain(crate::vm::DEFAULT_KEYS.iter())
            .find(|(n, _)| *n == name).map(|(_, v)| Value::Int(*v)),
    }
}

/// Eine innere Schleife im Bereich `kopf..=bis` (ein Ruecksprung, dessen Ziel
/// hinter dem Kopf liegt), in der eine der Stellen `stellen` liegt.
fn innere_schleife_mit(f: &Func, kopf: usize, bis: usize, stellen: &[usize]) -> Option<(usize, usize)> {
    if stellen.is_empty() { return None; }
    for ip in kopf..bis {
        let ins = &f.code[ip];
        let ziel = match ins.op {
            op::FOR_NEXT => for_teile(&ins.arg).map_or(usize::MAX, |t| t[6] as usize),
            op::JUMP => ziel(&ins.arg),
            _ => continue,
        };
        if ziel > kopf && ziel <= ip && stellen.iter().any(|&p| p >= ziel && p <= ip) {
            return Some((ziel, ip));
        }
    }
    None
}

/// Fasst der Befehl eine Globale an, deren Platz es beim Bauen des Bereichs
/// noch nicht gibt (ein DIM in einem Zweig, der noch nicht lief)? Dann ist er
/// ein fester Ausgang (M4 Schritt 13).
fn globale_fehlt(ins: &crate::model::Instr, b: &Bereich) -> Option<usize> {
    let g = match (ins.op, &ins.arg) {
        (op::LOAD_GLOBAL_SLOT | op::STORE_GLOBAL_SLOT | op::ADD_STORE_GLOBAL_SLOT, _) => ins.arg.as_usize(),
        (op::DECLARE_GLOBAL_SLOT, Arg::List(l)) => l[0].as_usize(),
        (op::FOR_NEXT, _) => match for_teile(&ins.arg) { Some(t) if t[0] == 1 => t[1] as usize, _ => return None },
        _ => return None,
    };
    if b.globale_da.get(g).copied().unwrap_or(false) { None } else { Some(g) }
}

extern "C" fn journal_schluss(k: *mut Kontext) {
    let j = unsafe { (*k).journal };
    if j.is_null() { return; }
    unsafe {
        if (*k).fehler != 0 { journal_zurueck(&mut *j); } else { (*j).clear(); }
        (*k).journal = std::ptr::null_mut();
    }
}

const K_SCHATTEN: i32 = 24;
const K_MARKEN: i32 = 32;
const K_STAPEL: i32 = 64;
const K_FELDER: i32 = 72;
const K_SELBST: i32 = 80;
/// So viele Werte darf der Stapel an einer Aussteigestelle haben.
const MAX_STAPEL: usize = 64;

/// Aus dem Maschinencode gerufen, wenn ein globaler Platz zum ersten Mal
/// gelesen wird: Wert aus dem Slot der VM in den Schatten. Ein leerer Platz
/// (die Funktion lief vor dem DIM) oder ein Wert anderer Art setzt `fehler`
/// -- dann gibt der Maschinencode auf, und die VM meldet es selbst.
extern "C" fn global_holen(k: *mut Kontext, idx: u64) {
    let k = unsafe { &mut *k };
    let i = idx as usize;
    let slots = unsafe { std::slice::from_raw_parts(k.slots, k.n_slots as usize) };
    let art = unsafe { *k.arten.add(i) };
    let bits = match slots.get(i).and_then(|s| s.as_ref()) {
        Some(sl) => match (&sl.borrow().value, art) {
            (Value::Int(x) | Value::Handle(_, x), 1) => *x as u64,
            (Value::Float(f), 2) => f.to_bits(),
            (Value::Bool(b), 3) => *b as u64,
            _ => { k.fehler = 1; return; }
        },
        None => { k.fehler = 1; return; }
    };
    unsafe {
        *k.schatten.add(i) = bits;
        *k.marken.add(i) = 1;
    }
}

/// Einen Wert als Bits fuer den Maschinencode: `art` 1 INTEGER, 3 BOOLEAN,
/// 4 Objekt der Lage `lage` (dann der Zeiger), 5 Objekt einer Familie
/// (`familie_bits`). Passt er nicht, steigt der Maschinencode aus (`fehler`).
fn wert_bits(k: *mut Kontext, v: Option<&Value>, art: u64, lage: u64) -> i64 {
    match (art, v) {
        // Ein Handle liest sich als seine Nummer (`handle.rs`); geschrieben
        // wird ein Handle-Platz nur von der VM (`LOAD_LOCAL` unten).
        (1, Some(Value::Int(x) | Value::Handle(_, x))) => *x,
        (3, Some(Value::Bool(b))) => *b as i64,
        (4, Some(Value::Instance(rc))) if Rc::as_ptr(&rc.borrow().layout) as u64 == lage => Rc::as_ptr(rc) as i64,
        // Eine Familie: `lage` zeigt auf [Zahl, Lage 1, Lage 2 ...] (`Klasse::pruef`).
        // Eigene Funktion: als Arm hier machte er gemessen jedes Lesen eines
        // Objekts 5 % langsamer, auch ohne Familie.
        (5, Some(Value::Instance(rc))) => familie_bits(k, rc, lage),
        _ => { unsafe { (*k).fehler = 1; } 0 }
    }
}

/// `wert_bits` fuer eine Familie (Art 5): passt die Lage des Objekts zu
/// einer der Lagen in `lage` = [Zahl, Lage 1, Lage 2 ...]?
#[cold]
#[inline(never)]
fn familie_bits(k: *mut Kontext, rc: &Rc<RefCell<crate::value::Instance>>, lage: u64) -> i64 {
    let l = Rc::as_ptr(&rc.borrow().layout) as u64;
    let t = lage as *const u64;
    let n = unsafe { *t } as usize;
    if (1..=n).any(|i| unsafe { *t.add(i) } == l) { Rc::as_ptr(rc) as i64 }
    else { unsafe { (*k).fehler = 1; } 0 }
}

/// Die Lage eines Objekts -- fuer den Verteiler eines Methodenaufrufs auf
/// einer Familie (0, wenn es gerade gesperrt ist: dann passt keine, und der
/// Code steigt aus).
extern "C" fn obj_lage(obj: u64) -> i64 {
    match objekt(obj).try_borrow() {
        Ok(b) => Rc::as_ptr(&b.layout) as i64,
        Err(_) => 0,
    }
}

fn objekt<'a>(obj: u64) -> &'a RefCell<crate::value::Instance> {
    unsafe { &*(obj as *const RefCell<crate::value::Instance>) }
}

extern "C" fn feld_lesen_i(k: *mut Kontext, obj: u64, platz: u64, art: u64, lage: u64) -> i64 {
    match objekt(obj).try_borrow() {
        Ok(b) => {
            let v = b.fields.get(platz as usize);
            // Der haeufigste Fall direkt: ein INTEGER-Feld.
            if art == 1 { if let Some(Value::Int(x)) = v { return *x; } }
            wert_bits(k, v, art, lage)
        }
        Err(_) => { unsafe { (*k).fehler = 1; } 0 }
    }
}

// Lesen und Schreiben von Kommazahl-Feldern laufen in einer Teilchen-Schleife
// millionenfach: ohne Klon des Werts und, wenn kein Journal mitschreibt,
// ohne `mem::replace` samt Abraeumen. Vorher hing ihr Tempo an der
// Codelage -- je nachdem, was LTO wegoptimierte, schwankte
// tools/tempo/teilchen.dh um bis zu 9 %, auch bei Aenderungen in vm.rs.
extern "C" fn feld_lesen_f(k: *mut Kontext, obj: u64, platz: u64) -> f64 {
    if let Ok(b) = objekt(obj).try_borrow() {
        if let Some(Value::Float(x)) = b.fields.get(platz as usize) { return *x; }
    }
    unsafe { (*k).fehler = 1; }
    0.0
}

/// Ein Zahlenfeld schreiben; den Wert hat der Maschinencode schon in die Art
/// des Feldes gewandelt (`art` 1 INTEGER, 3 BOOLEAN). Hat das Feld schon die
/// Art, wird es an seinem Platz ueberschrieben; im Journal (Methode, siehe
/// `Kontext::journal`) steht dann der alte Wert als Zahl, ohne Austausch.
extern "C" fn feld_setzen_i(k: *mut Kontext, obj: u64, platz: u64, art: u64, w: i64) {
    if let Ok(mut b) = objekt(obj).try_borrow_mut() {
        let alt = match (b.fields.get_mut(platz as usize), art) {
            (Some(Value::Int(x)), 1) => { let a = Value::Int(*x); *x = w; Some(a) }
            (Some(Value::Bool(x)), 3) => { let a = Value::Bool(*x); *x = w != 0; Some(a) }
            _ => None,
        };
        if let Some(alt) = alt {
            let j = unsafe { (*k).journal };
            if !j.is_null() { unsafe { (*j).push((obj, platz, alt)); } }
            return;
        }
    }
    feld_setzen(k, obj, platz, if art == 3 { Value::Bool(w != 0) } else { Value::Int(w) });
}

extern "C" fn feld_setzen_f(k: *mut Kontext, obj: u64, platz: u64, w: f64) {
    if let Ok(mut b) = objekt(obj).try_borrow_mut() {
        if let Some(Value::Float(x)) = b.fields.get_mut(platz as usize) {
            let alt = *x;
            *x = w;
            let j = unsafe { (*k).journal };
            if !j.is_null() { unsafe { (*j).push((obj, platz, Value::Float(alt))); } }
            return;
        }
    }
    feld_setzen(k, obj, platz, Value::Float(w));
}

fn feld_setzen(k: *mut Kontext, obj: u64, platz: u64, v: Value) {
    if let Ok(mut b) = objekt(obj).try_borrow_mut() {
        if let Some(f) = b.fields.get_mut(platz as usize) {
            let alt = std::mem::replace(f, v);
            let j = unsafe { (*k).journal };
            if !j.is_null() { unsafe { (*j).push((obj, platz, alt)); } }
        }
    }
}

/// Die Feldschreibungen eines aufgegebenen Aufrufs zuruecknehmen (rueckwaerts).
fn journal_zurueck(j: &mut Vec<(u64, u64, Value)>) {
    while let Some((obj, platz, alt)) = j.pop() {
        if let Ok(mut b) = objekt(obj).try_borrow_mut() {
            if let Some(f) = b.fields.get_mut(platz as usize) { *f = alt; }
        }
    }
}

/// Ein Element eines Feldes von Werten oder eines Tupels (`p` zeigt auf den
/// `Value`; die Grenze hat der Maschinencode schon geprueft).
extern "C" fn element_i(k: *mut Kontext, p: u64, art: u64, lage: u64) -> i64 {
    wert_bits(k, Some(unsafe { &*(p as *const Value) }), art, lage)
}

/// Ein Element eines globalen Feldes von Zahlen, aus einer FUNKTION gelesen
/// (sie hat keine Feldbeschreibung wie ein Bereich): Platz `g`, `n` Indizes,
/// `art` 1 INTEGER, 2 FLOAT (als Bits). Passt etwas nicht, gibt die Funktion
/// auf und die VM rechnet sie nach (M4 Schritt 14).
extern "C" fn gfeld_lesen(k: *mut Kontext, g: u64, n: u64, i0: i64, i1: i64, i2: i64, art: u64) -> i64 {
    let kk = unsafe { &mut *k };
    let slots = unsafe { std::slice::from_raw_parts(kk.slots, kk.n_slots as usize) };
    let idx = [i0, i1, i2];
    let wert = slots.get(g as usize).and_then(|s| s.as_ref()).and_then(|sl| match &sl.borrow().value {
        Value::Array(a) => {
            let a = a.borrow();
            if a.dims.len() != n as usize { return None; }
            let mut off = 0i64;
            for j in 0..n as usize {
                // Ein Index ausserhalb (auch unter der Untergrenze) ist ein
                // Fehler, den die VM selbst meldet.
                let rel = idx[j].checked_sub(a.unten_von(j))?;
                if rel < 0 || rel >= a.dims[j] { return None; }
                off += rel * a.strides[j];
            }
            match (&a.cells, art) {
                (crate::value::Cells::Int(x), 1) => x.get(off as usize).copied(),
                (crate::value::Cells::Float(x), 2) => x.get(off as usize).map(|f| f.to_bits() as i64),
                _ => None,
            }
        }
        _ => None,
    });
    match wert { Some(w) => w, None => { kk.fehler = 1; 0 } }
}

extern "C" fn element_f(k: *mut Kontext, p: u64) -> f64 {
    match unsafe { &*(p as *const Value) } {
        Value::Float(x) => *x,
        _ => { unsafe { (*k).fehler = 1; } 0.0 }
    }
}

// --- Helfer fuer Werte (Wertemodus). Jeder Helfer, der scheitern kann, legt
// seine Operanden zurueck, bevor er `fehler` setzt: der Bereich steigt dann an
// diesem Befehl aus, und die VM findet den Stand davor.

fn w_platz<'a>(k: *mut Kontext, i: u64) -> &'a mut Value {
    unsafe { &mut *(*k).werte.add(i as usize) }
}
/// Einen Wert herausnehmen (der Platz wird NIL).
fn nimm(v: &mut Value) -> Value { std::mem::replace(v, Value::Nil) }
fn w_nehmen(k: *mut Kontext, i: u64) -> Value { nimm(w_platz(k, i)) }
fn w_fehler(k: *mut Kontext) { unsafe { (*k).fehler = 1; } }

extern "C" fn w_konst(k: *mut Kontext, p: u64, ziel: u64) {
    *w_platz(k, ziel) = unsafe { (*(p as *const Value)).clone() };
}
extern "C" fn w_kopie(k: *mut Kontext, von: u64, ziel: u64) {
    let v = w_platz(k, von).clone();
    *w_platz(k, ziel) = v;
}
extern "C" fn w_frei(k: *mut Kontext, i: u64) { drop(w_nehmen(k, i)); }
extern "C" fn w_ablegen_i(k: *mut Kontext, bits: i64, art: u64, ziel: u64) {
    *w_platz(k, ziel) = if art == 3 { Value::Bool(bits != 0) } else { Value::Int(bits) };
}
extern "C" fn w_ablegen_f(k: *mut Kontext, x: f64, ziel: u64) { *w_platz(k, ziel) = Value::Float(x); }

/// Einen Wert als Zahl heraus (in einen Platz der Art `art`: 1 INTEGER,
/// 3 BOOLEAN). Die Regeln wie `passend!`: INTEGER bleibt INTEGER; alles
/// andere -- auch eine Kommazahl mit Nachkommastellen -- rechnet die VM.
extern "C" fn w_zahl_i(k: *mut Kontext, i: u64, art: u64) -> i64 {
    match (art, w_platz(k, i)) {
        (1, Value::Int(x) | Value::Handle(_, x)) => { let x = *x; *w_platz(k, i) = Value::Nil; x }
        (3, Value::Bool(b)) => { let b = *b; *w_platz(k, i) = Value::Nil; b as i64 }
        _ => { w_fehler(k); 0 }
    }
}
extern "C" fn w_zahl_f(k: *mut Kontext, i: u64) -> f64 {
    match w_platz(k, i) {
        Value::Float(x) => { let x = *x; *w_platz(k, i) = Value::Nil; x }
        Value::Int(x) => { let x = *x as f64; *w_platz(k, i) = Value::Nil; x }
        _ => { w_fehler(k); 0.0 }
    }
}

/// Einen Wert in einen Platz mit Typ legen (`typ` als Text, wie im
/// Programm): mit `coerce` wie die VM; passt er nicht, steigt der
/// Bereich aus, und die VM meldet es.
extern "C" fn w_speichern(k: *mut Kontext, von: u64, ziel: u64, typ: u64, typ_len: u64) {
    let t = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(typ as *const u8, typ_len as usize)) };
    // Passt der Wert schon (der Normalfall), ohne Kopie und ohne `coerce`
    // -- wie `passend!` in der VM (M4 Schritt 20).
    let passt = matches!((&*w_platz(k, von), t),
        (Value::Str(_), "string") | (Value::Int(_), "integer") | (Value::Float(_), "float")
        | (Value::Bool(_), "boolean") | (_, "any") | (_, ""));
    if passt {
        let v = w_nehmen(k, von);
        *w_platz(k, ziel) = v;
        return;
    }
    let v = w_nehmen(k, von);
    match crate::vm::coerce(v.clone(), t, "Lokale Variable") {
        Ok(cv) => *w_platz(k, ziel) = cv,
        Err(_) => { *w_platz(k, von) = v; w_fehler(k); }
    }
}

/// `a op b` fuer zwei schlichte Werte (Text, Zahl, Wahrheitswert) mit den
/// Regeln der VM. Vergleiche liefern 0/1, alles andere legt das Ergebnis in
/// `ziel`. `lokal` >= 0: der Platz, in den das Ergebnis geht (`x = x + e`) --
/// haelt er denselben Text wie `a`, gibt er ihn ab, damit angehaengt statt
/// kopiert wird (wie ADD_STORE_* in der VM). Alles andere (Objekte mit
/// OPERATOR, Felder, NaN ...) laesst aussteigen.
extern "C" fn w_op(k: *mut Kontext, o: u64, a_i: u64, b_i: u64, ziel: u64, lokal: i64) -> i64 {
    let schlicht = |v: &Value| matches!(v, Value::Int(_) | Value::Float(_) | Value::Str(_) | Value::Bool(_));
    // Ein Handle rechnet wie seine Nummer (`handle.rs`); die Operanden sind
    // Zwischenwerte, die Nummer genuegt.
    let a = match w_nehmen(k, a_i) { Value::Handle(_, n) => Value::Int(n), v => v };
    let b = match w_nehmen(k, b_i) { Value::Handle(_, n) => Value::Int(n), v => v };
    // Der Platz gibt seinen Verweis GANZ ab (sofort fallen gelassen, sonst
    // hielten zwei den Text, und es wuerde nie angehaengt); zurueck kommt er
    // notfalls als Kopie von `a` -- es ist derselbe Text.
    let mut abgegeben = false;
    if lokal >= 0 {
        if let (Value::Str(ra), Value::Str(rl)) = (&a, &*w_platz(k, lokal as u64)) {
            if Rc::ptr_eq(ra, rl) { drop(w_nehmen(k, lokal as u64)); abgegeben = true; }
        }
    }
    let zurueck = |k: *mut Kontext, a: Value, b: Value, abgegeben: bool| {
        if abgegeben { *w_platz(k, lokal as u64) = a.clone(); }
        *w_platz(k, a_i) = a;
        *w_platz(k, b_i) = b;
        w_fehler(k);
    };
    if !schlicht(&a) || !schlicht(&b) { zurueck(k, a, b, abgegeben); return 0; }
    let o = o as u16;
    let vergleich = match o {
        op::EQ => Some(Ok(value_eq(&a, &b))),
        op::NEQ => Some(Ok(!value_eq(&a, &b))),
        op::LT => Some(crate::vm::cmp(&a, &b, '<')),
        op::GT => Some(crate::vm::cmp(&a, &b, '>')),
        op::LEQ => Some(crate::vm::cmp(&a, &b, 'l')),
        op::GEQ => Some(crate::vm::cmp(&a, &b, 'g')),
        _ => None,
    };
    if let Some(r) = vergleich {
        return match r { Ok(x) => x as i64, Err(_) => { zurueck(k, a, b, abgegeben); 0 } };
    }
    // Anhaengen an Ort und Stelle: `a` ist ein Text, den sonst niemand haelt.
    if o == op::ADD {
        if let Value::Str(mut links) = a {
            // ein Zeichenindex (textindex.rs) haelt ein Weak -- erst loslassen
            crate::textindex::loslassen(&links);
            if let Some(t) = Rc::get_mut(&mut links) {
                match &b { Value::Str(r) => t.push_str(r), _ => t.push_str(&b.fmt()) }
                *w_platz(k, ziel) = Value::Str(links);
                return 0;
            }
            // Wie `Vm::addieren`: EIN neuer Text in passender Groesse (vorher
            // ueber `wert_rechnen` -- Kopie von links, dann angehaengt, also
            // womoeglich zweimal Speicher; gemessen langsamer als die VM,
            // M4 Schritt 20).
            let rechts: std::borrow::Cow<str> = match &b {
                Value::Str(r) => std::borrow::Cow::Borrowed(r.as_str()),
                _ => std::borrow::Cow::Owned(b.fmt()),
            };
            let mut t = String::with_capacity(links.len() + rechts.len());
            t.push_str(&links);
            t.push_str(&rechts);
            *w_platz(k, ziel) = Value::Str(Rc::new(t));
            return 0;
        }
        if let Value::Str(r) = &b {
            let mut t = a.fmt();
            t.push_str(r);
            *w_platz(k, ziel) = Value::Str(Rc::new(t));
            return 0;
        }
    }
    // Bit-Operatoren nur auf zwei INTEGER, Schiebeweite 0..63 -- alles andere
    // meldet die VM (int_pair2 und die Grenzen in SHL/SHR).
    if matches!(o, op::BAND | op::BOR | op::BXOR | op::SHL | op::SHR) {
        let r = match (&a, &b) {
            (Value::Int(x), Value::Int(y)) => match o {
                op::BAND => Some(x & y),
                op::BOR => Some(x | y),
                op::BXOR => Some(x ^ y),
                op::SHL if (0..64).contains(y) => Some(x << y),
                op::SHR if (0..64).contains(y) => Some(x >> y),
                _ => None,
            },
            _ => None,
        };
        return match r {
            Some(v) => { *w_platz(k, ziel) = Value::Int(v); 0 }
            None => { zurueck(k, a, b, abgegeben); 0 }
        };
    }
    let zeichen = match o {
        op::ADD => "+", op::SUB => "-", op::MUL => "*", op::DIV => "/",
        op::INT_DIV => "\\", op::MOD => "mod", op::POW => "^", _ => { zurueck(k, a, b, abgegeben); return 0; }
    };
    match crate::vm::wert_rechnen(zeichen, &a, &b) {
        Some(v) => { *w_platz(k, ziel) = v; 0 }
        None => { zurueck(k, a, b, abgegeben); 0 }
    }
}

extern "C" fn w_wahr(k: *mut Kontext, i: u64) -> i64 { w_nehmen(k, i).truthy() as i64 }

/// Darf ein Befehl der Familie `f` (Nummer aus `Vm::familie_rufen`) im
/// Wertemodus laufen? Nicht, was Drachenhauch-Code ruft -- dessen Locals und
/// Globale liegen waehrend des Bereichs in den Werteplaetzen: SORT mit
/// Vergleich (2), Coroutinen (4), TIMER_UPDATE und GUI_UPDATE (Rueckrufe),
/// Auftraege (8, lesen die Globalen). Und nicht ASSERT (braucht die Zeile).
fn befehl_im_bereich(f: u8, name: &str) -> bool {
    f != 0 && !matches!(f, 2 | 4 | 8) && !crate::vm::braucht_zeile(name)
        && !matches!(name, "gui_update" | "timer_update")
        // Eine Funktion einer Bibliothek koennte einen vergebenen Rueckruf
        // rufen (siehe `ffi::ohne_drachenhauch_code`, das je Aufruf fragt).
        && (name != "__ffi" || !crate::ffi::rueckrufe_vergeben())
        // Ein Befehl eines eigenen Moduls mit FUNCREF-Parameter ruft
        // Drachenhauch-Code (Schnittstelle 2b, nachgeladen::ruft_code).
        && !crate::nachgeladen::ruft_code(name)
}

/// Ein eingebauter Befehl aus der Familie der REINEN (`builtins::call_builtin`
/// -- die VM hat an dieser Stelle schon einmal genau sie gefragt,
/// `Instr::familie`). Argumente aus den Plaetzen `basis..basis+argc`, das
/// Ergebnis nach `basis` (art 5) oder als Zahl (1 INTEGER, 3 BOOLEAN).
fn w_builtin_roh(k: *mut Kontext, ins: u64, basis: u64, argc: u64) -> Option<Value> {
    let ins = unsafe { &*(ins as *const crate::model::Instr) };
    let name = match &ins.arg { Arg::Call(n, _, _) => &n[..], _ => { w_fehler(k); return None; } };
    // Die Argumente liegen hintereinander in den Plaetzen -- als Scheibe
    // hinein, ohne sie herauszunehmen (kein Vec je Aufruf). Erst nach Erfolg
    // werden die Plaetze frei.
    let args: &[Value] = unsafe { std::slice::from_raw_parts((*k).werte.add(basis as usize), argc as usize) };
    // Spaet gebunden (M4 Schritt 12): steht die Familie noch nicht fest oder
    // ruft sie Drachenhauch-Code, steigt der Bereich VOR dem Befehl aus (ohne
    // Meldung, die Argumente bleiben auf ihren Plaetzen). Die VM fuehrt ihn
    // selbst aus und merkt sich dabei die Familie; beim naechsten Eintritt
    // laeuft er hier.
    if !befehl_im_bereich(ins.familie.get(), name) { w_fehler(k); return None; }
    // Eine Funktion einer Bibliothek: nur, wenn sie sicher keinen
    // Drachenhauch-Code ruft (kein Rueckruf in der Signatur, noch nie einer
    // vergeben) -- sonst fuehrt die VM sie aus, wie jeden verbotenen Befehl.
    if name == "__ffi" && !crate::ffi::ohne_drachenhauch_code(args) { w_fehler(k); return None; }
    if ins.familie.get() != crate::vm::BUILTIN_FAMILIEN {
        // Eine andere Familie: derselbe Weg wie CALL_BUILTIN in der VM. Ein
        // Fehler wird NICHT nachgerechnet -- der Befehl hat womoeglich schon
        // etwas getan (gezeichnet, geschrieben); die VM meldet ihn an seiner
        // Stelle.
        let vm = unsafe { &mut *(*k).vm };
        return match vm.builtin_rufen(name, args, &ins.familie, ins.merk.get().1) {
            Ok(v) => { for j in 0..argc { drop(w_nehmen(k, basis + j)); } Some(v) }
            Err(e) => { unsafe { (*k).meldung = Some(e); } w_fehler(k); None }
        };
    }
    match crate::builtins::call_builtin(name, args) {
        Some(Ok(v)) => {
            for j in 0..argc { drop(w_nehmen(k, basis + j)); }
            Some(v)
        }
        _ => { w_fehler(k); None }
    }
}
extern "C" fn w_builtin_i(k: *mut Kontext, ins: u64, basis: u64, argc: u64, art: u64) -> i64 {
    let Some(v) = w_builtin_roh(k, ins, basis, argc) else { return 0 };
    match (art, v) {
        (5, v) => { *w_platz(k, basis) = v; 0 }
        (1, Value::Int(x)) => x,
        (3, Value::Bool(b)) => b as i64,
        // Die Tabelle der Ergebnis-Typen (typen::builtin_typ) haette nicht
        // gestimmt -- sie ist mit DHRT_CHECK_TYPES geprueft. Der Befehl ist
        // gelaufen; der Wert kommt als Wert, und der Bereich steigt aus.
        (_, v) => { *w_platz(k, basis) = v; w_fehler(k); 0 }
    }
}
extern "C" fn w_builtin_f(k: *mut Kontext, ins: u64, basis: u64, argc: u64) -> f64 {
    match w_builtin_roh(k, ins, basis, argc) {
        Some(Value::Float(x)) => x,
        Some(v) => { *w_platz(k, basis) = v; w_fehler(k); 0.0 }
        None => 0.0,
    }
}

/// `obj.methode(args)`: das Objekt in `basis`, die Argumente dahinter; das
/// Ergebnis nach `basis`. Derselbe Weg wie CALL_METHOD in der VM
/// (`Vm::methode_rufen`: Merkplatz, Coroutine, Methoden von Text/Feld/MAP).
/// Ob die Methode laufen darf, hat `methoden_harmlos` beim Bauen geprueft.
/// Ein Fehler wird nicht nachgerechnet -- die Methode hat womoeglich schon
/// etwas getan; die VM meldet ihn an dieser Stelle.
extern "C" fn w_methode(k: *mut Kontext, ins: u64, basis: u64, argc: u64) {
    let ins: &'static crate::model::Instr = unsafe { &*(ins as *const crate::model::Instr) };
    let name = match &ins.arg { Arg::Call(n, _, _) => &n[..], _ => { w_fehler(k); return; } };
    let obj = w_nehmen(k, basis);
    let args: Vec<Value> = (1..=argc).map(|j| w_nehmen(k, basis + j)).collect();
    let vm = unsafe { &mut *(*k).vm };
    match vm.methode_rufen(ins, name, obj, args) {
        Ok(v) => *w_platz(k, basis) = v,
        Err(e) => { unsafe { (*k).meldung = Some(e); } w_fehler(k); }
    }
}

/// Eine Funktion, die in der VM bleibt, aus einem Bereich rufen (M4 Schritt
/// 15): Argumente von den Plaetzen nehmen, das Ergebnis nach `basis`.
extern "C" fn w_funktion(k: *mut Kontext, ins: u64, basis: u64, argc: u64) {
    let ins: &'static crate::model::Instr = unsafe { &*(ins as *const crate::model::Instr) };
    let idx = match &ins.arg { Arg::Call(_, _, i) if *i >= 0 => *i as usize, _ => { w_fehler(k); return; } };
    let args: Vec<Value> = (0..argc).map(|j| w_nehmen(k, basis + j)).collect();
    let vm = unsafe { &mut *(*k).vm };
    match vm.funktion_rufen(idx, args) {
        Ok(v) => *w_platz(k, basis) = v,
        Err(e) => { unsafe { (*k).meldung = Some(e); } w_fehler(k); }
    }
}

/// `(a, b, c) = t` im Wertemodus (M4 Schritt 16): das Tupel in `basis`
/// auspacken wie UNPACK_TUPLE -- das letzte Element nach `basis`, das erste
/// nach `basis + n - 1` (es liegt oben). Passt es nicht, bleibt das Tupel
/// liegen und der Bereich steigt aus; die VM meldet den Fehler selbst.
extern "C" fn w_auspacken(k: *mut Kontext, basis: u64, n: u64) {
    let items = match w_platz(k, basis) {
        Value::Tuple(t) if t.len() == n as usize => t.clone(),
        _ => { w_fehler(k); return; }
    };
    for (j, v) in items.iter().rev().enumerate() { *w_platz(k, basis + j as u64) = v.clone(); }
}

/// `(a, b)` bauen im Wertemodus: die Werte aus `basis..basis+n` als Tupel
/// nach `basis` (wie BUILD_TUPLE). Kann nicht scheitern.
extern "C" fn w_tupel(k: *mut Kontext, basis: u64, n: u64) {
    let items: Vec<Value> = (0..n).map(|j| w_nehmen(k, basis + j)).collect();
    *w_platz(k, basis) = Value::Tuple(Rc::new(items));
}

/// `obj.name` im Wertemodus (M4 Schritt 17): derselbe Weg wie LOAD_MEMBER
/// (`Vm::member_laden` -- Feld, PROPERTY, Namensraum, gebundene Methode).
/// `name` zeigt auf die Konstante mit dem Namen. Ein Fehler geht als Meldung
/// an diese Stelle; die VM fuehrt den Befehl nicht noch einmal aus (ein
/// Getter mit Nebenwirkung liefe sonst zweimal).
extern "C" fn w_mitglied_lesen(k: *mut Kontext, ins: u64, name: u64, basis: u64) {
    let ins: &'static crate::model::Instr = unsafe { &*(ins as *const crate::model::Instr) };
    let name: &Value = unsafe { &*(name as *const Value) };
    let obj = w_nehmen(k, basis);
    let vm = unsafe { &mut *(*k).vm };
    match vm.member_laden(ins, name, obj) {
        Ok(v) => *w_platz(k, basis) = v,
        Err(e) => { unsafe { (*k).meldung = Some(e); } w_fehler(k); }
    }
}

/// `obj.name = wert` im Wertemodus: Objekt in `basis`, Wert dahinter.
extern "C" fn w_mitglied_setzen(k: *mut Kontext, ins: u64, name: u64, basis: u64) {
    let ins: &'static crate::model::Instr = unsafe { &*(ins as *const crate::model::Instr) };
    let name: &Value = unsafe { &*(name as *const Value) };
    let obj = w_nehmen(k, basis);
    let v = w_nehmen(k, basis + 1);
    let vm = unsafe { &mut *(*k).vm };
    if let Err(e) = vm.member_setzen(ins, name, obj, v) {
        unsafe { (*k).meldung = Some(e); }
        w_fehler(k);
    }
}

/// Darf ein Bereich `obj.name` lesen oder schreiben, wenn `obj` erst beim
/// Laufen feststeht? Eine PROPERTY dieses Namens (in irgendeiner Klasse)
/// fuehrt Drachenhauch-Code aus -- geprueft wie eine Methode.
fn mitglied_harmlos<'a>(prog: &'a Program, f: &'a Func, b: &Bereich, name: &str, schreiben: bool) -> Result<(), String> {
    let n = format!("{}{}", if schreiben { "__set_" } else { "__get_" }, name);
    let props: Vec<&'a Func> = prog.classes.values().flat_map(|c| c.methods.iter())
        .filter(|(m, _)| m.eq_ignore_ascii_case(&n)).map(|(_, g)| g).collect();
    if props.is_empty() { return Ok(()); }
    gerufenes_harmlos(prog, f, b, props, &format!("PROPERTY {}", name))
}

/// PRINT im Wertemodus (M4 Schritt 10): die Werte von den Plaetzen nehmen und
/// denselben Code der VM rufen (`Vm::drucken`). Kann nicht scheitern.
extern "C" fn w_drucken(k: *mut Kontext, ins: u64, basis: u64, n: u64) {
    let ins: &'static crate::model::Instr = unsafe { &*(ins as *const crate::model::Instr) };
    let items: Vec<Value> = (0..n).map(|j| w_nehmen(k, basis + j)).collect();
    let vm = unsafe { &mut *(*k).vm };
    vm.drucken(&ins.arg, &items);
}

/// Plaetze, die ein Befehl anfasst; Namen (LOAD_NAME ...) ueber `global_names`.
fn globale_plaetze(prog: &Program, g: &Func, ins: &crate::model::Instr) -> Vec<usize> {
    match ins.op {
        op::LOAD_GLOBAL_SLOT | op::STORE_GLOBAL_SLOT | op::ADD_STORE_GLOBAL_SLOT | op::LEIHE_GLOBAL_SLOT => vec![ins.arg.as_usize()],
        op::FOR_NEXT => match for_teile(&ins.arg) { Some(t) if t[0] == 1 => vec![t[1] as usize], _ => vec![] },
        op::LOAD_NAME | op::STORE_NAME | op::INPUT_NAME => match g.constants.get(ins.arg.as_usize()) {
            Some(Value::Str(n)) => prog.global_names.iter()
                .position(|x| !x.is_empty() && x.eq_ignore_ascii_case(n)).into_iter().collect(),
            _ => vec![],
        },
        _ => vec![],
    }
}

/// Darf ein Bereich `obj.name(...)` rufen? Die Methode laeuft in der VM,
/// waehrend der Bereich Locals und manche Globale bei sich haelt (Register,
/// Werteplaetze, Schatten). Also: keine Methode dieses Namens -- in keiner
/// Klasse, der Empfaenger steht erst beim Laufen fest -- und nichts, was sie
/// ruft, darf eine Globale beruehren, die der Bereich beruehrt; und nichts
/// darf Drachenhauch-Code ueber Umwege rufen (FUNCREF, Coroutinen,
/// Rueckrufe) oder das Programm beenden.
fn methoden_harmlos<'a>(prog: &'a Program, f: &'a Func, b: &Bereich, name: &str) -> Result<(), String> {
    let methoden: Vec<&'a Func> = prog.classes.values().flat_map(|c| c.methods.iter())
        .filter(|(m, _)| m.eq_ignore_ascii_case(name)).map(|(_, g)| g).collect();
    if methoden.is_empty() && !crate::vm::ist_container_methode(name) {
        return Err(format!("Methode {} (keine Klasse hat sie)", name));
    }
    gerufenes_harmlos(prog, f, b, methoden, &format!("Methode {}", name))
}

/// Darf ein Bereich die Funktion `g` rufen, die in der VM bleibt (M4 Schritt
/// 15)? Dieselben Regeln wie fuer Methoden.
fn funktion_harmlos<'a>(prog: &'a Program, f: &'a Func, b: &Bereich, g: &'a Func) -> Result<(), String> {
    if g.is_coroutine { return Err(format!("Funktion {} ist eine Coroutine", g.name)); }
    if g.param_byref.iter().any(|&x| x) { return Err(format!("Funktion {} hat BYREF-Parameter", g.name)); }
    gerufenes_harmlos(prog, f, b, vec![g], &format!("Funktion {}", g.name))
}

/// Gemeinsamer Teil: `start` und alles, was es ruft, darf keine Globale
/// beruehren, die der Bereich (samt der Funktionen, die er als Maschinencode
/// ruft) beruehrt, und nichts ueber Umwege rufen.
fn gerufenes_harmlos<'a>(prog: &'a Program, f: &'a Func, b: &Bereich, start: Vec<&'a Func>, was: &str) -> Result<(), String> {
    let name = was;
    // Die Globalen des Bereichs samt aller freien Funktionen, die er als
    // Maschinencode ruft (die lesen und schreiben ueber den Schatten). Was er
    // ueber die VM ruft, zaehlt nicht: das laeuft wie hier nacheinander.
    let mut bereich: Vec<usize> = Vec::new();
    let mut offen: Vec<&'a Func> = Vec::new();
    let mut gesehen: Vec<*const Func> = Vec::new();
    let rufe = |ins: &crate::model::Instr, offen: &mut Vec<&'a Func>| {
        if ins.op == op::CALL_USER {
            if let Arg::Call(_, _, i) = &ins.arg { if let Some(h) = prog.functions.get(*i as usize) { offen.push(h); } }
        }
    };
    for ins in &f.code[b.von..=b.bis] {
        bereich.extend(globale_plaetze(prog, f, ins));
        let ueber_vm = match &ins.arg {
            Arg::Call(_, _, i) if ins.op == op::CALL_USER && *i >= 0 => b.vm_fns.get(*i as usize).copied().unwrap_or(false),
            _ => false,
        };
        if !ueber_vm { rufe(ins, &mut offen); }
    }
    while let Some(g) = offen.pop() {
        if gesehen.contains(&(g as *const Func)) { continue; }
        gesehen.push(g);
        for ins in &g.code { bereich.extend(globale_plaetze(prog, g, ins)); rufe(ins, &mut offen); }
    }
    // Der Anfang, dazu die Operatoren und PROPERTYs, die er ueber `a + b`
    // bzw. `obj.x` erreicht, und alles, was die rufen.
    let methoden = |n: &str| -> Vec<&'a Func> {
        prog.classes.values().flat_map(|c| c.methods.iter())
            .filter(|(m, _)| m.eq_ignore_ascii_case(n)).map(|(_, g)| g).collect()
    };
    let mut offen: Vec<&'a Func> = start;
    for c in prog.classes.values() {
        for (m, g) in &c.methods { if m.starts_with("__op_") { offen.push(g); } }
    }
    let mut gesehen: Vec<*const Func> = Vec::new();
    while let Some(g) = offen.pop() {
        if gesehen.contains(&(g as *const Func)) { continue; }
        gesehen.push(g);
        // Vergibt sie einen Rueckruf (eine Bibliothek mit FUNCTION-Parameter),
        // ruft die Bibliothek ihn womoeglich gleich -- waehrend der Bereich
        // die Globalen haelt.
        if g.constants.iter().any(|c| matches!(c, Value::Str(t) if crate::ffi::signatur_mit_rueckruf(t))) {
            return Err(format!("{}: {} vergibt einen Rueckruf an eine Bibliothek", name, g.name));
        }
        for ins in &g.code {
            for p in globale_plaetze(prog, g, ins) {
                if bereich.contains(&p) {
                    let gn = prog.global_names.get(p).cloned().unwrap_or_default();
                    return Err(format!("{}: {} beruehrt die Globale '{}' des Bereichs", name, g.name, gn));
                }
            }
            match ins.op {
                op::CALL_USER => rufe(ins, &mut offen),
                op::CALL_METHOD => if let Arg::Call(n, _, _) = &ins.arg { offen.extend(methoden(n)); },
                op::LOAD_MEMBER | op::STORE_MEMBER => if let Some(Value::Str(n)) = g.constants.get(ins.arg.as_usize()) {
                    offen.extend(methoden(&format!("__get_{}", n)));
                    offen.extend(methoden(&format!("__set_{}", n)));
                },
                op::CALL_VALUE | op::CALL_SUPER | op::CALL_METHOD_BYREF =>
                    return Err(format!("{}: {} ruft {}", name, g.name, befehl_name(ins.op))),
                op::CALL_BUILTIN => if let Arg::Call(n, _, _) = &ins.arg {
                    let n: &str = n;
                    // Eine Funktion einer Bibliothek kann einen vergebenen
                    // Rueckruf rufen (GTK bei gtk_notebook_remove_page das
                    // Signal page-removed) -- und der saehe die Globalen, die
                    // der Bereich gerade haelt, als NIL.
                    // TWEEN_VALUE ruft eine eigene Kurve (FUNCREF).
                    if n == "sort" || n == "__comp_iter" || n.starts_with("coro_") || n.starts_with("task_")
                        || n == "tween_value"
                        || n == "gui_update" || n == "timer_update" || n == "exit" || n == "end"
                        || (n == "__ffi" && crate::ffi::rueckrufe_vergeben())
                        || crate::nachgeladen::ruft_code(n) {
                        return Err(format!("{}: {} ruft {}", name, g.name, n.to_uppercase()));
                    }
                },
                _ => {}
            }
        }
    }
    Ok(())
}

/// Ruft der Code `von..=bis` von `f` (ueber Funktionen und Methoden, die er
/// erreicht) eine Funktion einer Bibliothek?
fn erreicht_ffi(prog: &Program, f: &Func, von: usize, bis: usize) -> bool {
    let methoden = |n: &str| -> Vec<&Func> {
        prog.classes.values().flat_map(|c| c.methods.iter())
            .filter(|(m, _)| m.eq_ignore_ascii_case(n)).map(|(_, g)| g).collect()
    };
    let mut offen: Vec<(&Func, usize, usize)> = vec![(f, von, bis.min(f.code.len().saturating_sub(1)))];
    let mut gesehen: Vec<*const Func> = Vec::new();
    while let Some((g, a, b)) = offen.pop() {
        if a > b || b >= g.code.len() { continue; }
        for ins in &g.code[a..=b] {
            match (&ins.arg, ins.op) {
                (Arg::Call(n, _, _), op::CALL_BUILTIN) if &n[..] == "__ffi" => return true,
                (Arg::Call(_, _, i), op::CALL_USER) => if let Some(h) = prog.functions.get(*i as usize) {
                    if !gesehen.contains(&(h as *const Func)) { gesehen.push(h); offen.push((h, 0, h.code.len().saturating_sub(1))); }
                },
                (Arg::Call(n, _, _), op::CALL_METHOD) => for h in methoden(n) {
                    if !gesehen.contains(&(h as *const Func)) { gesehen.push(h); offen.push((h, 0, h.code.len().saturating_sub(1))); }
                },
                _ => {}
            }
        }
    }
    false
}

/// `c[i...]` lesen: Behaelter in `basis`, die Indizes dahinter; das Ergebnis
/// nach `basis`.
extern "C" fn w_index(k: *mut Kontext, basis: u64, n: u64) {
    let (c, idx): (&Value, &[Value]) = unsafe {
        (&*(*k).werte.add(basis as usize), std::slice::from_raw_parts((*k).werte.add(basis as usize + 1), n as usize))
    };
    match crate::vm::load_index(c, idx) {
        Ok(v) => {
            for j in 1..=n { drop(w_nehmen(k, basis + j)); }
            *w_platz(k, basis) = v;
        }
        Err(_) => w_fehler(k),
    }
}

/// `c[i...] = v`: Behaelter in `basis`, dann die Indizes, dann der Wert.
extern "C" fn w_setzen(k: *mut Kontext, basis: u64, n: u64) {
    let v = w_nehmen(k, basis + n + 1);
    let (c, idx): (&Value, &[Value]) = unsafe {
        (&*(*k).werte.add(basis as usize), std::slice::from_raw_parts((*k).werte.add(basis as usize + 1), n as usize))
    };
    match crate::vm::store_index(c, idx, v.clone()) {
        Ok(()) => { for j in 0..=n { drop(w_nehmen(k, basis + j)); } }
        Err(_) => { *w_platz(k, basis + n + 1) = v; w_fehler(k); }
    }
}

/// Rechnet `w_add_setzen`/`w_add_mitglied_setzen` selbst? Nur mit Werten,
/// bei denen `+` keinen Drachenhauch-Code ruft (wie `w_op`).
fn w_schlicht(v: &Value) -> bool { matches!(v, Value::Int(_) | Value::Float(_) | Value::Str(_) | Value::Bool(_)) }

/// ADD_STORE_INDEX (`c[i] = c[i] + e`): Behaelter in `basis`, die Indizes,
/// dann links und rechts. Haelt das Element den Text links noch, wird dort
/// angehaengt (`vm::index_anhaengen`), sonst wie W_OP(+) + W_SETZEN. Ist
/// einer der beiden kein schlichter Wert, steigt der Bereich aus (nichts
/// veraendert), und die VM fuehrt den Befehl aus; ein Fehler beim Rechnen
/// oder Speichern geht als Meldung an diese Stelle.
extern "C" fn w_add_setzen(k: *mut Kontext, basis: u64, n: u64) {
    let (ia, ib) = (basis + n + 1, basis + n + 2);
    if !w_schlicht(w_platz(k, ia)) || !w_schlicht(w_platz(k, ib)) { w_fehler(k); return; }
    let a = w_nehmen(k, ia);
    let b = w_nehmen(k, ib);
    let (c, idx): (&Value, &[Value]) = unsafe {
        (&*(*k).werte.add(basis as usize), std::slice::from_raw_parts((*k).werte.add(basis as usize + 1), n as usize))
    };
    let r = match crate::vm::index_anhaengen(c, idx, a, &b) {
        Ok(()) => Ok(()),
        Err(a) => {
            let vm = unsafe { &mut *(*k).vm };
            vm.plus(a, b).and_then(|v| crate::vm::store_index(c, idx, v))
        }
    };
    match r {
        Ok(()) => { for j in 0..=n { drop(w_nehmen(k, basis + j)); } }
        Err(e) => { unsafe { (*k).meldung = Some(e); } w_fehler(k); }
    }
}

/// ADD_STORE_MEMBER (`obj.x = obj.x + e`) im Wertemodus: Objekt in `basis`,
/// links und rechts dahinter. Derselbe Weg wie in der VM
/// (`Vm::mitglied_addieren`); sonst wie `w_add_setzen`.
extern "C" fn w_add_mitglied_setzen(k: *mut Kontext, ins: u64, name: u64, basis: u64) {
    if !w_schlicht(w_platz(k, basis + 1)) || !w_schlicht(w_platz(k, basis + 2)) { w_fehler(k); return; }
    let ins: &'static crate::model::Instr = unsafe { &*(ins as *const crate::model::Instr) };
    let name: &Value = unsafe { &*(name as *const Value) };
    let obj = w_nehmen(k, basis);
    let a = w_nehmen(k, basis + 1);
    let b = w_nehmen(k, basis + 2);
    let vm = unsafe { &mut *(*k).vm };
    if let Err(e) = vm.mitglied_addieren(ins, name, obj, a, b) {
        unsafe { (*k).meldung = Some(e); }
        w_fehler(k);
    }
}

/// Die Helfer, die der Maschinencode ruft (Kennungen im Modul).
#[derive(Clone, Copy)]
struct Hilfe {
    holen: FuncId,
    lesen_i: FuncId,
    lesen_f: FuncId,
    setzen_i: FuncId,
    setzen_f: FuncId,
    element_i: FuncId,
    element_f: FuncId,
    gfeld: FuncId,
    journal_schluss: FuncId,
    mathe1: FuncId,
    mathe2: FuncId,
    ffi: FuncId,
    lage: FuncId,
    w: [FuncId; 23],
}

/// Plaetze in `Hilfe::w`.
const W_KONST: usize = 0;
const W_KOPIE: usize = 1;
const W_FREI: usize = 2;
const W_ABLEGEN_I: usize = 3;
const W_ABLEGEN_F: usize = 4;
const W_ZAHL_I: usize = 5;
const W_ZAHL_F: usize = 6;
const W_SPEICHERN: usize = 7;
const W_OP: usize = 8;
const W_WAHR: usize = 9;
const W_BUILTIN_I: usize = 10;
const W_BUILTIN_F: usize = 11;
const W_INDEX: usize = 12;
const W_SETZEN: usize = 13;
const W_METHODE: usize = 14;
const W_DRUCKEN: usize = 15;
const W_FUNKTION: usize = 16;
const W_AUSPACKEN: usize = 17;
const W_TUPEL: usize = 18;
const W_MLESEN: usize = 19;
const W_MSETZEN: usize = 20;
const W_ADD_SETZEN: usize = 21;
const W_ADD_MSETZEN: usize = 22;

type Einstieg = unsafe extern "C" fn(*mut Kontext, *const u64, *mut u64);

/// Eine uebersetzte Funktion, wie die VM sie ruft.
pub struct Uebersetzt {
    einstieg: Einstieg,
    params: Vec<Art>,
    rueck: Option<Art>,
    fehlschlaege: std::cell::Cell<u32>,
    /// Globale Plaetze, die diese Funktion samt allen, die sie ruft,
    /// beruehren kann -- nach dem Aufruf werden nur sie zurueckgeschrieben
    /// und ihre Marken geloescht.
    beruehrt: Vec<usize>,
    /// Schreibt sie (oder eine, die sie ruft) globale Plaetze? Dann darf ein
    /// Bereich, der sie ruft, nicht mitten drin aussteigen (siehe `schleife`).
    schreibt_globale: bool,
}

/// Nach so vielen Rueckfaellen in die VM nimmt eine Funktion nur noch die
/// VM -- sonst rechnete ein Aufruf, der immer ueberlaeuft, jedes Mal doppelt.
const MAX_FEHLSCHLAEGE: u32 = 8;

pub struct Jit {
    // Haelt den ausfuehrbaren Speicher; darf erst mit dem Jit gehen. Im
    // RefCell, weil Schleifen erst beim Laufen uebersetzt werden.
    modul: RefCell<JITModule>,
    fctx: RefCell<FunctionBuilderContext>,
    ids: Vec<Option<FuncId>>,
    hilfe: Hilfe,
    glob: Globale,
    /// Uebersetzte Schleifen; `Instr::schleife` an der Ruecksprung-Stelle
    /// zeigt hierher (Index + 2; 1 = nie, 0 = noch nicht versucht).
    /// Als `Rc`: waehrend ein Bereich laeuft, haelt niemand die Liste -- eine
    /// Funktion, die er ueber die VM ruft, darf selbst in eine Schleife
    /// eintreten (M4 Schritt 15).
    schleifen: RefCell<Vec<Rc<Schleife>>>,
    zahl_schleifen: std::cell::Cell<usize>,
    zahl_laeufe: std::cell::Cell<u64>,
    zahl_aussteige: std::cell::Cell<u64>,
    fns: Vec<Option<Uebersetzt>>,
    /// Art je globalem Platz als Byte fuer `global_holen` (0 = keine Zahl).
    arten: Vec<u8>,
    schatten: std::cell::UnsafeCell<Vec<u64>>,
    marken: std::cell::UnsafeCell<Vec<u8>>,
    /// `DHRT_JIT_STATS`, einmal beim Start gelesen.
    bilanz: bool,
    /// Wie oft eine Schleife neu gebaut wurde, weil eine Globale dazukam.
    zahl_neu: std::cell::Cell<u32>,
    /// Nur mit Bilanz: je Schleife, die in der VM bleibt, ihre Marke (Adresse
    /// der Zelle), wo und warum, und wie oft die VM sie gedreht hat.
    vm_runden: RefCell<Vec<(usize, String, u64)>>,
    /// (Lage der Klasse, Methode) -> Index in `fns` (siehe `Globale::tafel`).
    mtab: HashMap<(usize, usize), usize>,
    /// Die Meldung eines Befehls, an dem ein Bereich zuletzt ausgestiegen ist
    /// (siehe `Kontext::meldung`); die VM holt sie mit `meldung_nehmen`.
    meldung: RefCell<Option<String>>,
}

/// Eine uebersetzte Schleife: Einstieg, die Arten der Locals, fuer die sie
/// gebaut ist, und je Ausgang die Locals, die zurueckgeschrieben werden.
struct Schleife {
    einstieg: unsafe extern "C" fn(*mut Kontext, *mut u64) -> i64,
    kopf: usize,
    /// Globale, die beim Bauen keinen Platz hatten (feste Ausgaenge).
    fehlende: Vec<usize>,
    start: Vec<Option<Art>>,
    ausgaenge: Vec<(usize, Vec<Option<Art>>)>,
    beruehrt: Vec<usize>,
    fehlschlaege: std::cell::Cell<u32>,
    /// Wie oft der Bereich mitten drin an die VM abgab, und wie viele Runden
    /// er bis dahin zusammen selbst rechnete.
    ausstiege: std::cell::Cell<u64>,
    runden_selbst: std::cell::Cell<u64>,
    felder: Vec<FeldInfo>,
    aussteige: Vec<Aussteig>,
    klassen: Vec<Klasse>,
    selbst: Option<u16>,
    /// Globale Plaetze, die der Bereich wie Locals fuehrt (Objekte), und wie
    /// viele echte Locals es gibt -- Platz `n_lokal + j` ist `dyn_glob[j]`.
    dyn_glob: Vec<usize>,
    n_lokal: usize,
    /// Wertemodus; und die Typen der Locals (die Texte, auf die der
    /// Maschinencode fuer `w_speichern` zeigt -- sie muessen so lange leben
    /// wie er).
    modus_w: bool,
    typen: Vec<String>,
    /// Locals ohne Typ als Wert gebaut (M4 Schritt 18/19).
    any_w: bool,
    /// Erreicht der Bereich ueber das, was er ruft, eine Funktion einer
    /// Bibliothek? Gebaut wurde er, als noch kein Rueckruf vergeben war; ist
    /// seither einer vergeben, koennte die Bibliothek ihn rufen, waehrend der
    /// Bereich Globale haelt -- dann wird neu gebaut (und abgelehnt).
    ffi_gerufen: bool,
}

impl Schleife {
    /// Steigt der Bereich so oft mitten drin aus, dass er zwischen zwei
    /// Ausstiegen im Schnitt keine zwei Runden selbst rechnet? Erst nach
    /// `MIN_AUSSTIEGE`, damit ein paar seltene Faelle am Anfang (ein Ueberlauf,
    /// ein Zweig, der einmal einen Text anfasst) eine Schleife nicht
    /// verurteilen, die sonst Tausende Runden am Stueck rechnet.
    fn vergeblich(&self) -> bool {
        let n = self.ausstiege.get();
        n >= MIN_AUSSTIEGE && self.runden_selbst.get() < 2 * n
    }
}

/// Ab so vielen Ausstiegen mitten drin urteilt `Schleife::vergeblich`.
const MIN_AUSSTIEGE: u64 = 64;

/// Was der Maschinencode ueber die globalen Plaetze wissen muss: ihre Art
/// (aus den DECLARE-Befehlen des Hauptprogramms; widersprechen sich zwei,
/// bleibt der Platz der VM) und ob sie Konstanten sind.
struct Globale {
    art: Vec<Option<Art>>,
    konst: Vec<bool>,
    /// Deklarierter Typ je Platz (fuer Objekte in `dyn_glob`).
    typ: Vec<String>,
    /// Je Platz: ein Feld von Zahlen, wie es das Hauptprogramm anlegt
    /// (Element, Dimensionen) -- nur wenn jede Anlage dasselbe sagt. Eine
    /// FUNKTION liest es ueber `gfeld_lesen` (M4 Schritt 14).
    felder: Vec<Option<(Elem, u8)>>,
    /// Die Methoden, die als Funktion uebersetzt werden koennen: je Klasse
    /// JEDE Methode, die sie sieht (auch geerbte), mit der Lage DIESER Klasse.
    /// Eine geerbte Methode bekommt also je Unterklasse eine eigene Fassung --
    /// sonst loeste `Self.hilfe()` darin statisch die Fassung der Vorfahrin
    /// auf, die VM aber die Ueberschreibung der Unterklasse. Index im Jit:
    /// `Program::functions.len() + j`.
    tafel: Vec<MEintrag>,
}

/// Ein Eintrag der Methodentafel (siehe `Globale::tafel`).
#[derive(Clone)]
struct MEintrag {
    lage: *const crate::value::Layout,
    klasse: String,
    name: String,
    func: *const Func,
}

/// Die Methode `name`, wie `Vm::resolve_method` sie fuer `klasse` findet:
/// erst die Klasse selbst, dann die Vorfahrinnen.
fn methode_suchen<'a>(prog: &'a Program, klasse: &str, name: &str) -> Option<&'a Func> {
    let mut c = prog.classes.get(klasse)?;
    loop {
        if let Some(f) = c.methods.get(name) { return Some(f); }
        if let Some((_, f)) = c.methods.iter().find(|(m, _)| m.eq_ignore_ascii_case(name)) { return Some(f); }
        if c.parent_name.is_empty() { return None; }
        c = prog.classes.get(c.parent_name.as_str())?;
    }
}

fn methoden_tafel(prog: &Program) -> Vec<MEintrag> {
    let mut klassen: Vec<&crate::model::ClassInfo> = prog.classes.values().filter(|c| !c.is_struct && !c.is_interface).collect();
    klassen.sort_by(|a, b| a.name.cmp(&b.name));
    let mut tafel = Vec::new();
    for c in klassen {
        let mut namen: Vec<String> = Vec::new();
        let mut k = Some(c);
        while let Some(ci) = k {
            for m in ci.methods.keys() { if !namen.iter().any(|n| n.eq_ignore_ascii_case(m)) { namen.push(m.clone()); } }
            k = if ci.parent_name.is_empty() { None } else { prog.classes.get(ci.parent_name.as_str()) };
        }
        namen.sort();
        for n in namen {
            if let Some(f) = methode_suchen(prog, &c.name, &n) {
                tafel.push(MEintrag { lage: Rc::as_ptr(&c.layout), klasse: c.name.clone(), name: n, func: f as *const Func });
            }
        }
    }
    tafel
}

/// Alle Funktionen des Jit: erst die freien, dann die Methodentafel, je mit
/// der Klasse (fuer `Self`).
fn alle_funktionen<'a>(prog: &'a Program, glob: &Globale) -> Vec<(&'a Func, Option<&'a crate::model::ClassInfo>, String)> {
    let mut v: Vec<(&Func, Option<&crate::model::ClassInfo>, String)> =
        prog.functions.iter().map(|f| (f, None, f.name.clone())).collect();
    for e in &glob.tafel {
        let f: &'a Func = unsafe { &*e.func };
        v.push((f, prog.classes.get(e.klasse.as_str()), format!("{}.{}", e.klasse, e.name)));
    }
    v
}

fn globale_lesen(prog: &Program) -> Globale {
    let n = prog.n_globals;
    let mut art: Vec<Option<Option<Art>>> = vec![None; n];
    let mut konst = vec![false; n];
    let mut typ = vec![String::new(); n];
    let f = &prog.main;
    // Felder: DECLARE_ARRAY_NAME / DECLARE_NAME "array:T", danach haengt
    // BIND_GLOBAL_SLOT den Eintrag in seinen Platz.
    let mut felder: Vec<Option<Option<(Elem, u8)>>> = vec![None; n];
    let mut offen: Option<(String, Option<(Elem, u8)>)> = None;
    let elem = |t: &str| match art_von_typ(t) { Some(Art::I) => Some(Elem::I), Some(Art::F) => Some(Elem::F), _ => None };
    for ins in &f.code {
        match (ins.op, &ins.arg) {
            (op::DECLARE_ARRAY_NAME, Arg::List(l)) => {
                let name = f.constants.get(l[0].as_usize()).map(|v| v.fmt()).unwrap_or_default();
                // Die Untergrenze (viertes Argument) braucht hier nichts: der
                // Helfer `gfeld_lesen` liest sie zur Laufzeit am Feld selbst.
                offen = Some((name, elem(l[1].str()).map(|e| (e, l[2].as_usize().min(255) as u8))));
            }
            (op::DECLARE_NAME, Arg::List(l)) => {
                let name = f.constants.get(l[0].as_usize()).map(|v| v.fmt()).unwrap_or_default();
                let t = match f.constants.get(l[1].as_usize()) { Some(Value::Str(t)) => t.to_string(), _ => String::new() };
                offen = Some((name, t.strip_prefix("array:").and_then(|e| elem(e)).map(|e| (e, 1))));
            }
            (op::BIND_GLOBAL_SLOT, Arg::List(l)) => {
                let i = l[0].as_usize();
                let name = f.constants.get(l[1].as_usize()).map(|v| v.fmt()).unwrap_or_default();
                let a = match offen.take() { Some((n2, a)) if n2 == name => a, _ => None };
                if i < n { felder[i] = Some(match felder[i] { None => a, Some(alt) if alt == a => a, Some(_) => None }); }
            }
            _ => {}
        }
    }
    for ins in &f.code {
        let (l, ist_konst) = match (ins.op, &ins.arg) {
            (op::DECLARE_GLOBAL_SLOT, Arg::List(l)) => (l, false),
            (op::DECLARE_GLOBAL_CONST_SLOT, Arg::List(l)) => (l, true),
            _ => continue,
        };
        let i = l[0].as_usize();
        if i >= n { continue; }
        let ty = match f.constants.get(l[2].as_usize()) { Some(Value::Str(t)) => t.to_string(), _ => String::new() };
        let a = art_von_typ(&ty);
        art[i] = Some(match art[i] { None => a, Some(alt) if alt == a => a, Some(_) => None });
        typ[i] = ty;
        if ist_konst { konst[i] = true; }
    }
    Globale { art: art.into_iter().map(|a| a.flatten()).collect(), konst, typ,
              felder: felder.into_iter().map(|a| a.flatten()).collect(), tafel: methoden_tafel(prog) }
}

// ---------------------------------------------------------------------------
// Stufe 1: pruefen und Arten verfolgen
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Debug)]
struct Zustand {
    stapel: Vec<Art>,
    lokal: Vec<Option<Art>>,
}

/// Eine Schleife als eigener Uebersetzungsbereich: vom Kopf bis zum
/// Ruecksprung, mit den Arten, die die Locals beim Eintritt HABEN (die VM
/// kennt sie in dem Moment).
struct Bereich {
    von: usize,
    bis: usize,
    start: Zustand,
    /// Welche globalen Plaetze es beim Uebersetzen schon gibt. Ein Platz
    /// verschwindet nie wieder -- ein DECLARE fuer einen vorhandenen ist
    /// darum fuer immer ein Nichtstun (die VM legt nur leere Plaetze an).
    globale_da: Vec<bool>,
    /// Die Felder in Locals (schon als `Art::Feld` im Startzustand) und je
    /// globalem Platz, ob er gerade ein Feld von Zahlen haelt.
    felder: Vec<FeldInfo>,
    glob_felder: Vec<Option<(Elem, u8, bool, bool)>>,
    /// Objekte: die Klassen, `Self` (wenn der Bereich es benutzt), die
    /// globalen Plaetze, die er wie Locals fuehrt, und die Typen aller
    /// Locals samt dieser.
    klassen: Vec<Klasse>,
    selbst: Option<u16>,
    dyn_glob: Vec<usize>,
    lok_typen: Vec<String>,
    /// Wertemodus: alles, was keine Zahl ist, ist `W` (keine Felder und
    /// Objekte mit Zeigern -- ein eingebauter Befehl koennte ein Feld wachsen
    /// lassen oder ein Objekt freigeben, auf das ein Zeiger zeigt).
    modus_w: bool,
    /// Nur Wertemodus: je Funktion, ob sie in der VM bleibt -- dann ruft der
    /// Bereich sie ueber die VM (`w_funktion`, M4 Schritt 15).
    vm_fns: Vec<bool>,
    /// Nur Wertemodus: Locals ohne Typ immer als Wert fuehren (M4 Schritt 18).
    /// Kostet je Runde Helferaufrufe, darum nur der zweite Versuch (Schritt 19).
    any_w: bool,
}

struct Analyse {
    /// Zustand vor jedem erreichbaren Befehl -- bei einem Bereich auch an den
    /// Ausgaengen (Stellen ausserhalb, zu denen er springt).
    vor: Vec<Option<Zustand>>,
    /// Nur Bereich: die Stellen ausserhalb, an denen die VM weitermacht.
    ausgaenge: Vec<usize>,
    /// Art je Parameter und die Rueckgabe (None = SUB).
    params: Vec<Art>,
    rueck: Option<Art>,
    /// Funktionen, die gerufen werden (Index in `Program::functions`).
    gerufen: Vec<usize>,
    /// Stellen, an denen der Bereich immer aussteigt (eine Globale ohne Platz),
    /// und diese Plaetze -- gibt es einen davon spaeter, wird neu gebaut.
    feste_ausstiege: Vec<usize>,
    fehlende: Vec<usize>,
    /// Aufrufe, die ueber die VM gehen (M4 Schritt 15).
    vm_aufrufe: Vec<usize>,
    /// `obj.name` auf einem Wert, ueber die VM (M4 Schritt 17).
    w_mitglieder: Vec<usize>,
    /// Locals ohne Typ als Wert (siehe `Bereich::any_w`).
    any_w: bool,
    /// Globale Plaetze, die sie selbst liest oder schreibt, und die sie
    /// schreibt.
    beruehrt: Vec<usize>,
    geschrieben: Vec<usize>,
    /// Nur Bereich: die Felder, die er benutzt, und ob er in eins schreibt.
    felder: Vec<FeldInfo>,
    schreibt_felder: bool,
    klassen: Vec<Klasse>,
    selbst: Option<u16>,
    dyn_glob: Vec<usize>,
    /// Typ je Local (bei einem Bereich samt `dyn_glob`).
    typen: Vec<String>,
    modus_w: bool,
}

fn ziel(arg: &Arg) -> usize { arg.as_i64().max(0) as usize }

/// Ein globaler Platz, den ein Bereich wie ein Local fuehrt (`dyn_glob`),
/// wird in Analyse und Erzeugung als LOAD/STORE_LOCAL auf Platz
/// `n_echt + j` behandelt. Liefert (Befehl, Platz).
fn umleiten(ins: &crate::model::Instr, dyn_glob: &[usize], n_echt: usize) -> (u16, usize) {
    let neu = match ins.op {
        op::LOAD_GLOBAL_SLOT => op::LOAD_LOCAL,
        op::STORE_GLOBAL_SLOT => op::STORE_LOCAL,
        op::ADD_STORE_GLOBAL_SLOT => op::ADD_STORE_LOCAL,
        _ => return (ins.op, match ins.op { op::LOAD_LOCAL | op::STORE_LOCAL | op::ADD_STORE_LOCAL => ins.arg.as_usize(), _ => 0 }),
    };
    match dyn_glob.iter().position(|&g| g == ins.arg.as_usize()) {
        Some(j) => (neu, n_echt + j),
        None => (ins.op, 0),
    }
}

fn for_teile(arg: &Arg) -> Option<[i64; 7]> {
    let v: Vec<i64> = match arg {
        Arg::Ints(v) => v.to_vec(),
        Arg::List(l) => l.iter().map(|a| a.as_i64()).collect(),
        _ => return None,
    };
    if v.len() < 7 { return None; }
    Some([v[0], v[1], v[2], v[3], v[4], v[5], v[6]])
}

/// Kann ein Wert der Art `von` in einen Platz der Art `nach` (Parameter,
/// Local, Rueckgabe)? INTEGER <-> FLOAT geht (FLOAT -> INTEGER mit Pruefung
/// zur Laufzeit), BOOLEAN nur nach BOOLEAN -- alles andere ist in der VM ein
/// sicherer Fehler, und dann bleibt die Funktion dort.
/// `x ^ n` mit einer festen Ganzzahl 0..16 als Exponent (die Konstante steht
/// direkt vor POW): dann ist INTEGER ^ INTEGER wieder ein INTEGER, und der
/// Maschinencode rechnet es wie `checked_pow` -- n-mal multiplizieren, ein
/// Ueberlauf steigt aus.
fn fester_exponent(f: &Func, ip: usize) -> Option<u32> {
    let vor = f.code.get(ip.checked_sub(1)?)?;
    if vor.op != op::LOAD_CONST { return None; }
    match f.constants.get(vor.arg.as_usize())? {
        Value::Int(n) if (0..=16).contains(n) => Some(*n as u32),
        _ => None,
    }
}

fn passt(von: Art, nach: Art) -> bool {
    von == nach || (zahl(von) && zahl(nach))
}

fn analysieren(prog: &Program, glob: &Globale, f: &Func, bereich: Option<&Bereich>,
               klasse: Option<&crate::model::ClassInfo>) -> Result<Analyse, String> {
    let typen: Vec<String> = bereich.map_or_else(|| f.local_types.clone(), |b| b.lok_typen.clone());
    let n_lok = typen.len();
    let n_echt = f.local_types.len();
    // Deklarierte Art je Local (None = `any`, die Art folgt dem Wert); ein
    // Local anderen Typs (Text, Feld ...) ist "fremd": eine Funktion mit ihm
    // bleibt ganz in der VM, ein Bereich darf ihn nur nicht anfassen.
    let mut dekl: Vec<Option<Art>> = Vec::with_capacity(n_lok);
    let mut fremd = vec![false; n_lok];
    for (i, t) in typen.iter().enumerate() {
        match (art_von_typ(t), t.as_str()) {
            (Some(a), _) => dekl.push(Some(a)),
            (None, "any" | "") if i >= f.n_params || bereich.is_some() => dekl.push(None),
            _ if bereich.is_some() => { dekl.push(None); fremd[i] = true; }
            _ => return Err(format!("Platz {} hat den Typ '{}'", i, t)),
        }
    }
    let (params, rueck, start) = match bereich {
        Some(b) => (Vec::new(), None, b.start.clone()),
        None => {
            if f.is_coroutine { return Err("Coroutine".into()); }
            if f.is_variadic { return Err("variadisch".into()); }
            if f.param_byref.iter().any(|&b| b) { return Err("BYREF".into()); }
            if f.param_default_is_expr.iter().any(|&b| b) { return Err("Vorgabe als Ausdruck".into()); }
            if f.n_params > 16 { return Err("mehr als 16 Parameter".into()); }
            let params: Vec<Art> = (0..f.n_params).map(|i| dekl[i].unwrap()).collect();
            let rueck = if f.is_sub { None } else {
                Some(art_von_typ(&f.return_type).ok_or_else(|| format!("Rueckgabetyp '{}'", f.return_type))?)
            };
            let mut start = Zustand { stapel: Vec::new(), lokal: vec![None; n_lok] };
            for i in 0..n_lok {
                if i < f.n_params { start.lokal[i] = Some(params[i]); continue; }
                let d = f.local_defaults.get(i).cloned().unwrap_or(Value::Nil);
                match (&d, art_von_wert(&d)) {
                    (Value::Nil, _) => {}
                    (_, Some(a)) if dekl[i].map_or(true, |x| x == a) => start.lokal[i] = Some(a),
                    _ => return Err(format!("Vorgabe von Platz {}", i)),
                }
            }
            (params, rueck, start)
        }
    };
    let (von, bis) = match bereich { Some(b) => (b.von, b.bis), None => (0, usize::MAX) };

    let code = &f.code;
    let mut vor: Vec<Option<Zustand>> = vec![None; code.len() + 1];
    let mut gerufen = Vec::new();
    let mut beruehrt: Vec<usize> = Vec::new();
    let mut geschrieben: Vec<usize> = Vec::new();
    let mut ausgaenge: Vec<usize> = Vec::new();
    let mut feste_ausstiege: Vec<usize> = Vec::new();
    let mut vm_aufrufe: Vec<usize> = Vec::new();
    let mut w_mitglieder: Vec<usize> = Vec::new();
    let mut fehlende: Vec<usize> = Vec::new();
    let mut felder: Vec<FeldInfo> = bereich.map_or(Vec::new(), |b| b.felder.clone());
    let mut schreibt_felder = false;
    let mut klassen: Vec<Klasse> = bereich.map_or(Vec::new(), |b| b.klassen.clone());
    let mut selbst = bereich.and_then(|b| b.selbst);
    // Eine Methode, als Funktion uebersetzt: `Self` ist ein Objekt genau
    // dieser Klasse (der Einstieg prueft die Lage).
    if let (None, Some(ci)) = (bereich, klasse) {
        klassen.push(Klasse { lage: Rc::as_ptr(&ci.layout), name: ci.name.clone(), familie: Vec::new(), pruef: 0 });
        selbst = Some(0);
    }
    let dyn_glob: Vec<usize> = bereich.map_or(Vec::new(), |b| b.dyn_glob.clone());
    let modus_w = bereich.map_or(false, |b| b.modus_w);
    // Im Wertemodus: ist einer der Operanden ein Wert, rechnet ein Helfer.
    let w_oder_skalar = |a: Art| skalar(a) || a == Art::W;
    let mut offen = vec![von];
    vor[von] = Some(start);

    // Einen Nachfolger mit einem Zustand versorgen; widersprechen sich zwei
    // Wege, bleibt die Funktion in der VM. Bei einem Bereich ist eine Stelle
    // ausserhalb ein Ausgang: dort muss der Stapel leer sein, und es wird
    // nicht weitergerechnet.
    let mut melden = |vor: &mut [Option<Zustand>], offen: &mut Vec<usize>, i: usize, z: &Zustand| -> Result<(), String> {
        if i >= vor.len() { return Err("Sprung ins Leere".into()); }
        let draussen = i < von || i > bis;
        if draussen && !z.stapel.is_empty() { return Err(format!("Ausgang {} mit Werten auf dem Stapel", i)); }
        match &vor[i] {
            None => {
                vor[i] = Some(z.clone());
                if draussen { ausgaenge.push(i); } else { offen.push(i); }
                Ok(())
            }
            Some(alt) if alt == z => Ok(()),
            // Im Wertemodus: kommt auf dem einen Weg ein Wert, auf dem anderen
            // eine Zahl oder ein Wahrheitswert an derselben Stapelstelle an,
            // ist die Stelle ein Wert -- der Weg mit der Zahl legt sie vor dem
            // Sprung in ihren Platz (`ablegen`). So geht das kurzgeschlossene
            // `IF obj.feld AND x > 0` (Dogfooding 2026-10-10: die Schleifen
            // eines Spiels blieben daran in der VM).
            Some(alt) if modus_w && alt.lokal == z.lokal && alt.stapel.len() == z.stapel.len()
                && alt.stapel.iter().zip(&z.stapel).all(|(&a, &b)| a == b
                    || (a == Art::W && w_oder_skalar(b)) || (b == Art::W && w_oder_skalar(a))) => {
                let mut neu = alt.clone();
                for (d, (&a, &b)) in alt.stapel.iter().zip(&z.stapel).enumerate() {
                    if a != b { neu.stapel[d] = Art::W; }
                }
                if neu != *alt {
                    vor[i] = Some(neu);
                    if !draussen { offen.push(i); }
                }
                Ok(())
            }
            Some(_) => Err(format!("zwei Wege treffen sich an Stelle {} mit verschiedenen Arten", i)),
        }
    };

    while let Some(ip) = offen.pop() {
        let mut z = vor[ip].clone().unwrap();
        if ip >= code.len() { continue; }  // Ende = RETURN Nil (siehe dispatch)
        let ins = &code[ip];
        // Eine Globale ohne Platz: hier steigt der Bereich immer aus, die VM
        // fuehrt den Befehl und den Rest der Runde aus. Kein Nachfolger.
        if let Some(g) = bereich.and_then(|b| globale_fehlt(ins, b)) {
            if !feste_ausstiege.contains(&ip) { feste_ausstiege.push(ip); }
            if !fehlende.contains(&g) { fehlende.push(g); }
            continue;
        }
        macro_rules! pop { () => { z.stapel.pop().ok_or_else(|| format!("leerer Stapel an Stelle {}", ip))? } }
        let mut weiter = true;
        let (o, s_arg) = umleiten(ins, &dyn_glob, n_echt);
        match o {
            op::LOAD_CONST => {
                let c = f.constants.get(ins.arg.as_usize()).ok_or("Konstante fehlt")?;
                // Das Ende einer FUNCTION ohne RETURN: der Compiler legt einen
                // Text vor HALT -- das ist ein Ausstieg, die VM liefert NIL.
                let vor_halt = code.get(ip + 1).map_or(false, |n| n.op == op::HALT);
                if let Some(k) = ffi_konstante(f, ins.arg.as_usize()).filter(|_| !modus_w && bereich.is_some()) {
                    z.stapel.push(Art::S(k));
                    melden(&mut vor, &mut offen, ip + 1, &z)?;
                    continue;
                }
                match art_von_wert(c) {
                    Some(a) => z.stapel.push(a),
                    None if vor_halt => z.stapel.push(Art::N),
                    None if modus_w => z.stapel.push(Art::W),
                    None => return Err(format!("Konstante {} ist keine Zahl", c.type_name())),
                }
            }
            op::LOAD_LOCAL if matches!(z.lokal.get(s_arg).copied().flatten(), Some(Art::Feld(_) | Art::Obj(_) | Art::W)) => {
                z.stapel.push(z.lokal[s_arg].unwrap());
            }
            op::LOAD_SELF if selbst.is_some() => { z.stapel.push(Art::Obj(selbst.unwrap())); }
            op::LOAD_NAME if vorbelegt(prog, f, ins).is_some() => {
                z.stapel.push(if matches!(vorbelegt(prog, f, ins), Some(Value::Float(_))) { Art::F } else { Art::I });
            }
            op::LOAD_MEMBER | op::STORE_MEMBER if modus_w && {
                let tiefe = if o == op::STORE_MEMBER { 2 } else { 1 };
                z.stapel.len() >= tiefe && z.stapel[z.stapel.len() - tiefe] == Art::W
            } => {
                // Ein Objekt als Wert (Wertemodus): die VM liest bzw. setzt
                // das Mitglied (M4 Schritt 17).
                let name = match f.constants.get(ins.arg.as_usize()) { Some(Value::Str(n)) => n.to_string(), _ => return Err("Feldname".into()) };
                mitglied_harmlos(prog, f, bereich.ok_or("Mitglied ausserhalb eines Bereichs")?, &name, o == op::STORE_MEMBER)?;
                if o == op::STORE_MEMBER {
                    if !w_oder_skalar(pop!()) { return Err("NIL in ein Feld".into()); }
                    pop!();
                } else {
                    pop!();
                    z.stapel.push(Art::W);
                }
                if !w_mitglieder.contains(&ip) { w_mitglieder.push(ip); }
                schreibt_felder = true;
            }
            // `obj.x = obj.x + e` / `c[i] = c[i] + e` (ADD_STORE_MEMBER/_INDEX):
            // wie ADD + STORE_MEMBER/_INDEX im Wertemodus, die Helfer haengen
            // an Ort und Stelle an. ADD_STORE_FIELD (ein Text-Feld von Self)
            // bleibt in der VM -- STORE_FIELD nimmt hier nur Zahlen.
            op::ADD_STORE_MEMBER if modus_w && z.stapel.len() >= 3 && z.stapel[z.stapel.len() - 3] == Art::W => {
                let name = match f.constants.get(ins.arg.as_usize()) { Some(Value::Str(n)) => n.to_string(), _ => return Err("Feldname".into()) };
                mitglied_harmlos(prog, f, bereich.ok_or("Mitglied ausserhalb eines Bereichs")?, &name, true)?;
                for _ in 0..2 { if !w_oder_skalar(pop!()) { return Err("NIL in ein Feld".into()); } }
                pop!();
                if !w_mitglieder.contains(&ip) { w_mitglieder.push(ip); }
                schreibt_felder = true;
            }
            op::ADD_STORE_INDEX if modus_w => {
                let n = ins.arg.as_usize();
                for _ in 0..2 { if !w_oder_skalar(pop!()) { return Err("Feld bekommt NIL".into()); } }
                for _ in 0..n { if !w_oder_skalar(pop!()) { return Err("Index, der kein Wert ist".into()); } }
                if pop!() != Art::W { return Err("Index auf etwas, das kein Wert ist".into()); }
                schreibt_felder = true;
            }
            op::LOAD_FIELD | op::LOAD_MEMBER | op::STORE_FIELD | op::STORE_MEMBER if bereich.is_some() || selbst.is_some() => {
                let name = match f.constants.get(ins.arg.as_usize()) { Some(Value::Str(n)) => n.to_string(), _ => return Err("Feldname".into()) };
                let wert = if matches!(o, op::STORE_FIELD | op::STORE_MEMBER) { Some(pop!()) } else { None };
                let k = if matches!(o, op::LOAD_FIELD | op::STORE_FIELD) {
                    selbst.ok_or("Self ohne Objekt")? as usize
                } else {
                    match pop!() { Art::Obj(k) => k as usize, _ => return Err("Mitglied von etwas, das kein Objekt ist".into()) }
                };
                let (_, a) = feld_von(prog, &mut klassen, k, &name, matches!(o, op::LOAD_MEMBER | op::STORE_MEMBER))?;
                match wert {
                    None => z.stapel.push(a),
                    Some(w) => {
                        if !skalar(a) || !passt(w, a) { return Err(format!("{:?} in ein Feld {:?}", w, a)); }
                        schreibt_felder = true;
                    }
                }
            }
            op::LOAD_GLOBAL_SLOT if glob.art.get(ins.arg.as_usize()).copied().flatten().is_none()
                && bereich.map_or(false, |b| b.glob_felder.get(ins.arg.as_usize()).copied().flatten().is_some()) => {
                let g = ins.arg.as_usize();
                let (elem, dims, tupel, unten) = bereich.unwrap().glob_felder[g].unwrap();
                let nr = match felder.iter().position(|x| x.quelle == Quelle::Global(g)) {
                    Some(nr) => nr,
                    None => { felder.push(FeldInfo { quelle: Quelle::Global(g), elem, dims, tupel, unten }); felder.len() - 1 }
                };
                z.stapel.push(Art::Feld(nr as u16));
            }
            op::LOAD_GLOBAL_SLOT if bereich.is_none() && glob.art.get(ins.arg.as_usize()).copied().flatten().is_none()
                && glob.felder.get(ins.arg.as_usize()).copied().flatten().is_some() => {
                let g = ins.arg.as_usize();
                let (elem, dims) = glob.felder[g].unwrap();
                if dims == 0 || dims > 3 { return Err("globales Feld mit mehr als drei Dimensionen".into()); }
                let nr = match felder.iter().position(|x| x.quelle == Quelle::Global(g)) {
                    Some(nr) => nr,
                    None => { felder.push(FeldInfo { quelle: Quelle::Global(g), elem, dims, tupel: false, unten: false }); felder.len() - 1 }
                };
                z.stapel.push(Art::Feld(nr as u16));
            }
            op::LOAD_INDEX if bereich.is_none() => {
                // Nur lesen: die Funktion bleibt rein (M4 Schritt 14).
                let n = ins.arg.as_usize();
                for _ in 0..n { if pop!() != Art::I { return Err("Feld-Index, der kein INTEGER ist".into()); } }
                let nr = match pop!() { Art::Feld(nr) => nr as usize, _ => return Err("Index auf etwas, das kein Feld von Zahlen ist".into()) };
                if felder[nr].dims as usize != n { return Err("Feld mit anderer Zahl von Indizes".into()); }
                z.stapel.push(felder[nr].art());
            }
            op::LOAD_INDEX | op::STORE_INDEX if modus_w => {
                let n = ins.arg.as_usize();
                if o == op::STORE_INDEX { if !w_oder_skalar(pop!()) { return Err("Feld bekommt NIL".into()); } }
                for _ in 0..n { if !w_oder_skalar(pop!()) { return Err("Index, der kein Wert ist".into()); } }
                if pop!() != Art::W { return Err("Index auf etwas, das kein Wert ist".into()); }
                if o == op::LOAD_INDEX { z.stapel.push(Art::W); } else { schreibt_felder = true; }
            }
            op::CALL_METHOD if !modus_w => {
                let (name, argc) = match &ins.arg { Arg::Call(n, c, _) => (n.clone(), *c as usize), _ => return Err("Methode ohne Namen".into()) };
                let mut args = Vec::with_capacity(argc);
                for _ in 0..argc { args.push(pop!()); }
                args.reverse();
                let k = match pop!() { Art::Obj(k) => k as usize, _ => return Err(format!("Methode {} auf etwas, das kein Objekt ist", name)) };
                // Je Lage (eine Klasse, oder jedes Mitglied einer Familie) die
                // Methode aus der Tafel; alle muessen dieselbe Form haben,
                // sonst liesse sich das Ergebnis nicht zusammenfuehren.
                let mut erg_art: Option<Art> = None;
                for lage in klassen[k].lagen() {
                    let j = glob.tafel.iter().position(|e| std::ptr::eq(e.lage, lage) && e.name.eq_ignore_ascii_case(&name))
                        .ok_or_else(|| format!("Methode {} (nicht in der Tafel)", name))?;
                    let g: &Func = unsafe { &*glob.tafel[j].func };
                    if g.is_coroutine { return Err(format!("Methode {} ist eine Coroutine", name)); }
                    if argc != g.n_params { return Err(format!("Methode {} mit {} statt {} Argumenten", name, argc, g.n_params)); }
                    for (i, a) in args.iter().enumerate() {
                        let p = art_von_typ(&g.local_types[i]).ok_or_else(|| format!("{} hat einen Parameter vom Typ '{}'", name, g.local_types[i]))?;
                        if !passt(*a, p) { return Err(format!("Argument {} an {} passt nicht", i + 1, name)); }
                    }
                    let a = if g.is_sub { Art::N } else { art_von_typ(&g.return_type).ok_or_else(|| format!("{} liefert '{}'", name, g.return_type))? };
                    if erg_art.map_or(false, |e| e != a) { return Err(format!("Methode {} liefert in der Familie {} Verschiedenes", name, klassen[k].name)); }
                    erg_art = Some(a);
                    gerufen.push(prog.functions.len() + j);
                }
                if klassen[k].familie.len() > 1 {
                    // Die Parameter muessen bei allen dieselbe Art haben --
                    // gewandelt wird einmal, vor der Verzweigung.
                    let erste: Vec<String> = { let l = klassen[k].lagen()[0];
                        let j = glob.tafel.iter().position(|e| std::ptr::eq(e.lage, l) && e.name.eq_ignore_ascii_case(&name)).unwrap();
                        unsafe { (&*glob.tafel[j].func).local_types[..argc].to_vec() } };
                    for lage in klassen[k].lagen() {
                        let j = glob.tafel.iter().position(|e| std::ptr::eq(e.lage, lage) && e.name.eq_ignore_ascii_case(&name)).unwrap();
                        let g: &Func = unsafe { &*glob.tafel[j].func };
                        if (0..argc).any(|i| art_von_typ(&g.local_types[i]) != art_von_typ(&erste[i])) {
                            return Err(format!("Methode {}: Parameter verschieden in der Familie {}", name, klassen[k].name));
                        }
                    }
                }
                z.stapel.push(erg_art.unwrap());
                // Die Methode kann Felder schreiben -- auch die, die dieser Code liest.
                schreibt_felder = true;
            }
            op::CALL_METHOD if modus_w => {
                let (name, argc) = match &ins.arg { Arg::Call(n, c, _) => (n.clone(), *c as usize), _ => return Err("Methode ohne Namen".into()) };
                let b = bereich.ok_or("Methode ausserhalb eines Bereichs")?;
                methoden_harmlos(prog, f, b, &name)?;
                for _ in 0..argc { if !w_oder_skalar(pop!()) { return Err("Argument NIL".into()); } }
                if pop!() != Art::W { return Err("Methode auf etwas, das kein Wert ist".into()); }
                z.stapel.push(Art::W);
                schreibt_felder = true;
            }
            op::CALL_BUILTIN if match &ins.arg {
                Arg::Call(n, c, _) => &**n == "__ffi" && *c >= 1 && z.stapel.len() >= *c as usize
                    && matches!(z.stapel[z.stapel.len() - *c as usize], Art::S(_)),
                _ => false,
            } => {
                // Eine Funktion einer Bibliothek mit Zahlen: getypt ueber
                // `ffi_zahlen`. Eine Nebenwirkung wie eine Feldschreibung --
                // der Bereich darf danach nicht aufgeben und von vorn rechnen.
                let argc = match &ins.arg { Arg::Call(_, c, _) => *c as usize, _ => unreachable!() };
                let teil = z.stapel.split_off(z.stapel.len() - argc);
                let Art::S(k) = teil[0] else { unreachable!() };
                let Some(Value::Str(t)) = f.constants.get(k as usize) else { return Err("Signatur fehlt".into()) };
                let sig = crate::ffi::zahlen_signatur(t).ok_or("Signatur mit Nicht-Zahlen")?;
                if sig.params.len() != argc - 1 { return Err(format!("{}: andere Zahl von Argumenten", sig.name)); }
                for (p, a) in sig.params.iter().zip(&teil[1..]) {
                    let ok = match p.art { 'f' | 'd' => zahl(*a), 'o' => *a == Art::B, _ => *a == Art::I };
                    if !ok { return Err(format!("{}: Argument {:?} fuer {}", sig.name, a, crate::ffi::typ_name(p.art))); }
                }
                z.stapel.push(match sig.rueck { 'f' | 'd' => Art::F, 'o' => Art::B, 'v' => Art::N, _ => Art::I });
                schreibt_felder = true;
            }
            op::CALL_BUILTIN if match &ins.arg {
                Arg::Call(n, c, _) => z.stapel.len() >= *c as usize
                    && zahl_befehl(n, &z.stapel[z.stapel.len() - *c as usize..]).is_some(),
                _ => false,
            } => {
                let (name, argc) = match &ins.arg { Arg::Call(n, c, _) => (n.clone(), *c as usize), _ => unreachable!() };
                let a = zahl_befehl(&name, &z.stapel[z.stapel.len() - argc..]).unwrap();
                z.stapel.truncate(z.stapel.len() - argc);
                z.stapel.push(a);
            }
            op::UNPACK_TUPLE if modus_w => {
                let n = ins.arg.as_usize();
                if n == 0 || z.stapel.len() + n > MAX_STAPEL { return Err("Tupel auspacken".into()); }
                if pop!() != Art::W { return Err("Auspacken von etwas, das kein Wert ist".into()); }
                for _ in 0..n { z.stapel.push(Art::W); }
            }
            op::BUILD_TUPLE if modus_w => {
                let n = ins.arg.as_usize();
                if n == 0 { return Err("leeres Tupel".into()); }
                for _ in 0..n { if !w_oder_skalar(pop!()) { return Err("Tupel mit NIL".into()); } }
                z.stapel.push(Art::W);
            }
            op::PRINT if modus_w => {
                let n = ins.arg.list()[0].as_usize();
                for _ in 0..n { if !w_oder_skalar(pop!()) { return Err("PRINT eines Feldes".into()); } }
                // Eine Nebenwirkung wie eine Feldschreibung: ein Bereich, der
                // aufgeben und die VM von vorn rechnen lassen muesste, druckte
                // sonst doppelt.
                schreibt_felder = true;
            }
            op::CALL_BUILTIN if modus_w => {
                let (name, argc) = match &ins.arg { Arg::Call(n, c, _) => (n.clone(), *c as usize), _ => return Err("Befehl ohne Namen".into()) };
                // Hat die VM die Stelle noch nie gerufen (ein Zweig, der vor dem
                // ersten Ruecksprung nicht lief), steht die Familie noch nicht
                // fest: der Befehl wird SPAET gebunden -- der Helfer fragt beim
                // Laufen und steigt aus, solange sie fehlt oder verboten ist
                // (M4 Schritt 12). Beim Bauen zaehlt dann nur der Name.
                let fam = ins.familie.get();
                if !befehl_im_bereich(if fam == 0 { 1 } else { fam }, &name) {
                    return Err(format!("eingebauter Befehl {} (ruft Drachenhauch-Code oder braucht die Zeile)", name.to_uppercase()));
                }
                for _ in 0..argc { if !w_oder_skalar(pop!()) { return Err("Argument NIL".into()); } }
                z.stapel.push(match crate::typen::builtin_typ(&name) {
                    Some(crate::typen::Typ::Int) => Art::I,
                    Some(crate::typen::Typ::Float) => Art::F,
                    _ => Art::W,
                });
                schreibt_felder = true;
            }
            op::LOAD_INDEX | op::STORE_INDEX if bereich.is_some() => {
                let n = ins.arg.as_usize();
                let wert = if ins.op == op::STORE_INDEX { Some(pop!()) } else { None };
                for _ in 0..n { if pop!() != Art::I { return Err("Feld-Index, der kein INTEGER ist".into()); } }
                let nr = match pop!() { Art::Feld(nr) => nr as usize, _ => return Err("Index auf etwas, das kein Feld von Zahlen ist".into()) };
                if felder[nr].dims as usize != n { return Err("Feld mit anderer Zahl von Indizes".into()); }
                let elem = felder[nr].art();
                match wert {
                    Some(w) => {
                        if !zahl(w) { return Err("Feld bekommt einen Nicht-Zahl-Wert".into()); }
                        if matches!(felder[nr].elem, Elem::Wert(_)) { return Err("Schreiben in ein Feld von Werten".into()); }
                        schreibt_felder = true;
                    }
                    None => z.stapel.push(elem),
                }
            }
            op::LOAD_LOCAL => {
                let s = s_arg;
                // Ein Handle (IMAGE, SPRITE_ATLAS, SOUND ...) ist in der VM eine
                // Ganzzahl: lesen ist dann nur die Zahl. Geschrieben wird so ein
                // Platz weiter nicht -- dort prueft die VM den Typ (M4 Schritt 11).
                let jetzt = z.lokal.get(s).copied().flatten();
                if fremd.get(s).copied().unwrap_or(false) && !jetzt.map_or(false, skalar) {
                    return Err(format!("Platz {} hat den Typ '{}'", s, typen[s]));
                }
                z.stapel.push(jetzt.ok_or_else(|| format!("Platz {} gelesen, bevor er belegt ist", s))?);
            }
            op::LOAD_GLOBAL_SLOT => {
                let g = ins.arg.as_usize();
                let a = glob.art.get(g).copied().flatten().ok_or("globale Variable, die keine Zahl ist")?;
                z.stapel.push(a);
                if !beruehrt.contains(&g) { beruehrt.push(g); }
            }
            op::STORE_GLOBAL_SLOT | op::ADD_STORE_GLOBAL_SLOT => {
                let g = ins.arg.as_usize();
                let d = glob.art.get(g).copied().flatten().ok_or("globale Variable, die keine Zahl ist")?;
                if glob.konst[g] { return Err("Zuweisung an eine Konstante".into()); }
                let mut a = pop!();
                if ins.op == op::ADD_STORE_GLOBAL_SLOT {
                    let x = pop!();
                    if modus_w && (a == Art::W || x == Art::W) && w_oder_skalar(a) && w_oder_skalar(x) {
                        a = Art::W;
                    } else {
                        if !zahl(a) || !zahl(x) { return Err("+ mit einem Nicht-Zahl-Wert".into()); }
                        a = if a == Art::I && x == Art::I { Art::I } else { Art::F };
                    }
                }
                if a != Art::W && !passt(a, d) { return Err(format!("{:?} in eine globale {:?}", a, d)); }
                if !beruehrt.contains(&g) { beruehrt.push(g); }
                if !geschrieben.contains(&g) { geschrieben.push(g); }
            }
            op::STORE_LOCAL | op::ADD_STORE_LOCAL => {
                let s = s_arg;
                let mut a = pop!();
                if o == op::ADD_STORE_LOCAL {
                    let x = pop!();
                    if modus_w && (a == Art::W || x == Art::W) && w_oder_skalar(a) && w_oder_skalar(x) {
                        a = Art::W;
                    } else {
                        if !zahl(a) || !zahl(x) { return Err("+ mit einem Nicht-Zahl-Wert".into()); }
                        a = if a == Art::I && x == Art::I { Art::I } else { Art::F };
                    }
                }
                if a == Art::N { return Err("NIL gespeichert".into()); }
                if matches!(a, Art::S(_)) { return Err("Signatur einer Bibliothek gespeichert".into()); }
                // Ein Handle-Platz (IMAGE, PDF ...) nimmt nur die VM: dort wird
                // eine Zahl wieder zum Handle seiner Art (`handle.rs`).
                if crate::handle::art(&typen[s]).is_some() {
                    return Err(format!("Platz {} hat den Typ '{}'", s, typen[s]));
                }
                if a == Art::W {
                    // In einen Platz mit Zahlentyp: dort als Zahl (geprueft);
                    // sonst bleibt es ein Wert.
                    z.lokal[s] = Some(dekl[s].unwrap_or(Art::W));
                    melden(&mut vor, &mut offen, ip + 1, &z)?;
                    continue;
                }
                if let Art::Feld(nr) = a {
                    if bereich.is_none() { return Err("Feld in einem Local einer Funktion".into()); }
                    let t = typen[s].as_str();
                    let passend = match felder[nr as usize].elem { Elem::F => "array:float", Elem::I => "array:integer", Elem::Wert(_) => "" };
                    if !(matches!(t, "any" | "") || t == passend) { return Err(format!("Feld in Platz vom Typ '{}'", t)); }
                    z.lokal[s] = Some(a);
                    melden(&mut vor, &mut offen, ip + 1, &z)?;
                    continue;
                }
                if let Art::Obj(k) = a {
                    // In einen Platz ohne Typ (die Art bleibt), oder in einen
                    // vom Typ einer Klasse: dann hat der Platz die Familie
                    // dieser Klasse, und das Objekt muss dazugehoeren.
                    let t = typen[s].to_lowercase();
                    let schnittstelle = prog.classes.get(t.as_str()).is_some_and(|ci| ci.is_interface);
                    let nach = if matches!(t.as_str(), "any" | "") || schnittstelle { a } else {
                        let fam = familie_des_typs(prog, &mut klassen, &t)
                            .ok_or_else(|| format!("Objekt {} in Platz vom Typ '{}'", klassen[k as usize].name, typen[s]))?;
                        let alle = klassen[k as usize].lagen().iter().all(|l| klassen[fam as usize].passt(*l));
                        if !alle { return Err(format!("Objekt {} in Platz vom Typ '{}'", klassen[k as usize].name, typen[s])); }
                        Art::Obj(fam)
                    };
                    z.lokal[s] = Some(nach);
                    melden(&mut vor, &mut offen, ip + 1, &z)?;
                    continue;
                }
                if fremd[s] { return Err(format!("Platz {} hat den Typ '{}'", s, typen[s])); }
                // Ein Local ohne Typ bleibt im Wertemodus ein Wert, auch mit
                // einer Zahl (siehe `wertebereich`, M4 Schritt 18).
                if bereich.map_or(false, |b| b.any_w) && dekl[s].is_none() && matches!(typen[s].as_str(), "" | "any") && zahl(a) {
                    z.lokal[s] = Some(Art::W);
                    melden(&mut vor, &mut offen, ip + 1, &z)?;
                    continue;
                }
                let nach = match dekl[s] { Some(d) => { if !passt(a, d) { return Err(format!("{:?} in Platz {:?}", a, d)); } d } None => a };
                z.lokal[s] = Some(nach);
            }
            op::DECLARE_LOCAL => {
                let l = match &ins.arg { Arg::List(l) => l, _ => return Err("DECLARE_LOCAL".into()) };
                let s = l[0].as_usize();
                let ty = l[1].str();
                if ty.starts_with("array:") || ty.starts_with("map:") { return Err("Feld oder MAP".into()); }
                if z.lokal[s].is_none() {
                    let d = match &l[2] { Arg::Int(i) => Value::Int(*i), Arg::Val(v) => v.clone(), Arg::None => Value::Nil, _ => return Err("DECLARE-Vorgabe".into()) };
                    if !matches!(d, Value::Nil) {
                        let a = art_von_wert(&d).ok_or("DECLARE-Vorgabe ist keine Zahl")?;
                        if dekl[s].map_or(false, |x| x != a) { return Err("DECLARE-Vorgabe passt nicht".into()); }
                        z.lokal[s] = Some(a);
                    }
                }
            }
            op::DECLARE_GLOBAL_SLOT if bereich.is_some() => {
                let g = match &ins.arg { Arg::List(l) => l[0].as_usize(), _ => return Err("DECLARE_GLOBAL_SLOT".into()) };
                if !bereich.unwrap().globale_da.get(g).copied().unwrap_or(false) {
                    return Err("legt eine globale Variable an".into());
                }
            }
            op::POP => { pop!(); }
            op::DUP => { let a = *z.stapel.last().ok_or("DUP auf leerem Stapel")?; z.stapel.push(a); }
            op::ADD | op::SUB | op::MUL | op::MOD | op::DIV | op::INT_DIV | op::POW
                if modus_w && z.stapel.len() >= 2 && z.stapel[z.stapel.len() - 2..].iter().any(|&a| a == Art::W) => {
                let b = pop!(); let a = pop!();
                if !w_oder_skalar(a) || !w_oder_skalar(b) { return Err("Rechnen mit NIL".into()); }
                z.stapel.push(Art::W);
            }
            op::LT | op::GT | op::LEQ | op::GEQ | op::EQ | op::NEQ
                if modus_w && z.stapel.len() >= 2 && z.stapel[z.stapel.len() - 2..].iter().any(|&a| a == Art::W) => {
                let b = pop!(); let a = pop!();
                if !w_oder_skalar(a) || !w_oder_skalar(b) { return Err("Vergleich mit NIL".into()); }
                z.stapel.push(Art::B);
            }
            op::ADD | op::SUB | op::MUL | op::MOD => {
                let b = pop!(); let a = pop!();
                if !zahl(a) || !zahl(b) { return Err("Rechnen mit einem Nicht-Zahl-Wert".into()); }
                z.stapel.push(if a == Art::I && b == Art::I { Art::I } else { Art::F });
            }
            op::DIV => {
                let b = pop!(); let a = pop!();
                if !zahl(a) || !zahl(b) { return Err("/ mit einem Nicht-Zahl-Wert".into()); }
                z.stapel.push(Art::F);
            }
            // `^`: mit einer Kommazahl dabei eine Kommazahl (powf wie vm::pow).
            // Zwei INTEGER liefern je nach Exponent eine Ganz- oder eine
            // Kommazahl -- das weiss man vorher nicht, dort rechnet der
            // Wertemodus. Vorher blieb jede Schleife mit `^` in der VM, auch
            // die uebliche Abstandsrechnung (dx ^ 2 + dy ^ 2): 65-mal langsamer
            // (Dogfooding 2026-10-10).
            op::POW => {
                let b = pop!(); let a = pop!();
                if !zahl(a) || !zahl(b) { return Err("^ mit einem Nicht-Zahl-Wert".into()); }
                if a == Art::I && b == Art::I {
                    if fester_exponent(f, ip).is_none() { return Err("^ mit zwei INTEGER (Typ haengt am Exponenten)".into()); }
                    z.stapel.push(Art::I);
                } else {
                    z.stapel.push(Art::F);
                }
            }
            op::INT_DIV => {
                let b = pop!(); let a = pop!();
                if a != Art::I || b != Art::I { return Err("\\ ohne zwei INTEGER".into()); }
                z.stapel.push(Art::I);
            }
            // Bit-Operatoren: nur zwei INTEGER (wie int_pair2 in der VM), mit
            // einem Wert dabei rechnet der Wertemodus. Vorher blieb JEDE
            // Schleife mit BAND/BOR/SHL/SHR in der VM -- also fast jeder
            // Code, der Farben in Bytes zerlegt (Glutfaden, 2026-10-15).
            op::BAND | op::BOR | op::BXOR | op::SHL | op::SHR
                if modus_w && z.stapel.len() >= 2 && z.stapel[z.stapel.len() - 2..].iter().any(|&a| a == Art::W) => {
                let b = pop!(); let a = pop!();
                if !w_oder_skalar(a) || !w_oder_skalar(b) { return Err("Bit-Operator mit NIL".into()); }
                z.stapel.push(Art::W);
            }
            op::BAND | op::BOR | op::BXOR | op::SHL | op::SHR => {
                let b = pop!(); let a = pop!();
                if a != Art::I || b != Art::I { return Err("Bit-Operator ohne zwei INTEGER".into()); }
                z.stapel.push(Art::I);
            }
            op::BNOT => {
                let a = pop!();
                if a != Art::I { return Err("BNOT ohne INTEGER".into()); }
                z.stapel.push(Art::I);
            }
            op::NEG => {
                let a = pop!();
                if !zahl(a) { return Err("Vorzeichen eines Nicht-Zahl-Werts".into()); }
                z.stapel.push(a);
            }
            op::LT | op::GT | op::LEQ | op::GEQ => {
                let b = pop!(); let a = pop!();
                if !zahl(a) || !zahl(b) { return Err("Vergleich mit einem Nicht-Zahl-Wert".into()); }
                z.stapel.push(Art::B);
            }
            op::EQ | op::NEQ => {
                let b = pop!(); let a = pop!();
                if !((zahl(a) && zahl(b)) || (a == Art::B && b == Art::B)) { return Err("= zwischen verschiedenen Arten".into()); }
                z.stapel.push(Art::B);
            }
            // Im Wertemodus auch auf einen Wert: `WHILE NOT QUITREQUESTED()` --
            // der Befehl liefert dort einen Wert, und ohne das blieb fast jede
            // Spielschleife der Beispiele in der VM (M4 Schritt 9).
            op::NOT => { let a = pop!(); if !(skalar(a) || (modus_w && a == Art::W)) { return Err("NOT auf NIL oder ein Feld".into()); } z.stapel.push(Art::B); }
            op::JUMP => { melden(&mut vor, &mut offen, ziel(&ins.arg), &z)?; weiter = false; }
            op::JUMP_IF_FALSE | op::JUMP_IF_TRUE => {
                let a = pop!();
                if !skalar(a) && !(modus_w && a == Art::W) { return Err("Sprung auf NIL oder ein Feld".into()); }
                melden(&mut vor, &mut offen, ziel(&ins.arg), &z)?;
            }
            // Ueber die VM auch eine uebersetzte Funktion, wenn ein Argument ein
            // Wert ist (das Feld eines Objekts im Wertemodus): der getypte
            // Aufruf nimmt nur Zahlen, und vorher blieb die ganze Schleife in
            // der VM ("Argument 1 an umlauf passt nicht", Dogfooding 2026-10-10).
            op::CALL_USER if modus_w && match &ins.arg {
                Arg::Call(_, c, i) => *i >= 0 && (bereich.map_or(false, |b| b.vm_fns.get(*i as usize).copied().unwrap_or(false))
                    || z.stapel.len() >= *c as usize && z.stapel[z.stapel.len() - *c as usize..].iter().any(|&a| a == Art::W)),
                _ => false,
            } => {
                // Eine Funktion, die in der VM bleibt: die VM ruft sie
                // (`w_funktion`), wie eine Methode (M4 Schritt 15).
                let (argc, idx) = match &ins.arg { Arg::Call(_, c, i) => (*c as usize, *i as usize), _ => unreachable!() };
                let g = prog.functions.get(idx).ok_or("Aufruf ins Leere")?;
                if argc != g.n_params { return Err(format!("Aufruf von {} mit {} statt {} Argumenten", g.name, argc, g.n_params)); }
                funktion_harmlos(prog, f, bereich.unwrap(), g)?;
                for _ in 0..argc { if !w_oder_skalar(pop!()) { return Err("Argument NIL".into()); } }
                z.stapel.push(Art::W);
                if !vm_aufrufe.contains(&ip) { vm_aufrufe.push(ip); }
                schreibt_felder = true;
            }
            op::CALL_USER => {
                let (argc, idx) = match &ins.arg { Arg::Call(_, c, i) => (*c as usize, *i), _ => return Err("Aufruf ohne Index".into()) };
                if idx < 0 { return Err("Aufruf ohne Index".into()); }
                let g = prog.functions.get(idx as usize).ok_or("Aufruf ins Leere")?;
                if argc != g.n_params { return Err(format!("Aufruf von {} mit {} statt {} Argumenten", g.name, argc, g.n_params)); }
                let mut args = Vec::with_capacity(argc);
                for _ in 0..argc { args.push(pop!()); }
                args.reverse();
                for (i, a) in args.iter().enumerate() {
                    let p = art_von_typ(&g.local_types[i]).ok_or_else(|| format!("{} hat einen Parameter vom Typ '{}'", g.name, g.local_types[i]))?;
                    if !passt(*a, p) { return Err(format!("Argument {} an {} passt nicht", i + 1, g.name)); }
                }
                gerufen.push(idx as usize);
                z.stapel.push(if g.is_sub { Art::N } else { art_von_typ(&g.return_type).ok_or_else(|| format!("{} liefert '{}'", g.name, g.return_type))? });
            }
            op::RETURN | op::RETURN_VOID | op::HALT if bereich.is_some() => {
                return Err("RETURN in der Schleife".into());
            }
            op::RETURN => {
                let a = pop!();
                match rueck {
                    Some(r) if passt(a, r) => {}
                    _ => return Err("RETURN passt nicht zum Rueckgabetyp".into()),
                }
                weiter = false;
            }
            op::RETURN_VOID | op::HALT => { weiter = false; }
            op::FOR_NEXT => {
                let t = for_teile(&ins.arg).ok_or("FOR_NEXT")?;
                let lok = |s: i64| z.lokal.get(s as usize).copied().flatten();
                let lauf = if t[0] == 1 {
                    let g = t[1] as usize;
                    if glob.konst.get(g).copied().unwrap_or(true) { return Err("FOR ueber eine Konstante".into()); }
                    if !beruehrt.contains(&g) { beruehrt.push(g); }
                    if !geschrieben.contains(&g) { geschrieben.push(g); }
                    glob.art.get(g).copied().flatten()
                } else { lok(t[1]) };
                let schritt = if t[3] == 1 { lok(t[4]) } else { f.constants.get(t[4] as usize).and_then(art_von_wert) };
                // Die Grenze darf eine Kommazahl sein (`TO b / 2`, `/` liefert
                // immer FLOAT): verglichen wird dann wie in der VM ueber `cmp`
                // (M4 Schritt 18).
                let grenze_ok = match lok(t[2]) { Some(Art::I | Art::F) => true, Some(Art::W) => modus_w, _ => false };
                if lauf != Some(Art::I) || !grenze_ok || schritt != Some(Art::I) {
                    return Err("FOR nicht ueber INTEGER".into());
                }
                melden(&mut vor, &mut offen, t[6] as usize, &z)?;
            }
            andere => return Err(befehl_name(andere)),
        }
        if weiter { melden(&mut vor, &mut offen, ip + 1, &z)?; }
    }
    Ok(Analyse { vor, ausgaenge, params, rueck, gerufen, beruehrt, geschrieben, felder, schreibt_felder,
                 klassen, selbst, dyn_glob, typen, modus_w, feste_ausstiege, fehlende, vm_aufrufe, w_mitglieder, any_w: bereich.map_or(false, |b| b.any_w) })
}

/// Fuer den Grund in `dhrt --jit`: was die Funktion tut, das der
/// Maschinencode (noch) nicht kann.
fn befehl_name(o: u16) -> String {
    match o {
        op::PRINT => "Ausgabe (PRINT)".into(),
        op::INPUT_NAME | op::INPUT_LOCAL => "Eingabe (INPUT)".into(),
        op::LOAD_GLOBAL_SLOT | op::STORE_GLOBAL_SLOT | op::ADD_STORE_GLOBAL_SLOT
        | op::LOAD_NAME | op::STORE_NAME => "globale Variable".into(),
        op::CALL_BUILTIN => "eingebauter Befehl".into(),
        op::CALL_METHOD | op::CALL_METHOD_BYREF | op::LOAD_MEMBER | op::STORE_MEMBER | op::LOAD_FIELD
        | op::STORE_FIELD | op::ADD_STORE_FIELD | op::ADD_STORE_MEMBER | op::NEW_INSTANCE | op::LOAD_SELF => "Objekt".into(),
        op::LOAD_INDEX | op::STORE_INDEX | op::ADD_STORE_INDEX | op::DECLARE_ARRAY_LOCAL => "Feld".into(),
        op::LEIHE_LOCAL | op::LEIHE_GLOBAL_SLOT => "BYREF-Argument".into(),
        op::CALL_VALUE | op::LOAD_FUNCREF => "FUNCREF".into(),
        op::TRY_BEGIN | op::TRY_END | op::THROW => "TRY/THROW".into(),
        op::POW => "^".into(),
        op::BAND | op::BOR | op::BXOR | op::SHL | op::SHR | op::BNOT => "Bit-Operator".into(),
        andere => format!("Befehl {}", andere),
    }
}

/// Welche Funktionen uebersetzt werden, und fuer die anderen: warum nicht.
/// Eine Funktion, die eine nicht uebersetzbare ruft, bleibt ebenfalls in der
/// VM (sie wird ganz uebersetzt oder gar nicht).
fn auswahl(prog: &Program, glob: &Globale) -> (Vec<Option<Analyse>>, Vec<String>) {
    let mut an: Vec<Option<Analyse>> = Vec::new();
    let mut gruende: Vec<String> = Vec::new();
    let alle = alle_funktionen(prog, glob);
    for (f, kl, _) in &alle {
        match analysieren(prog, glob, f, None, *kl) {
            Ok(a) => { an.push(Some(a)); gruende.push(String::new()); }
            Err(e) => { an.push(None); gruende.push(e); }
        }
    }
    loop {
        let mut raus = None;
        for (i, a) in an.iter().enumerate() {
            if let Some(a) = a {
                if let Some(&g) = a.gerufen.iter().find(|&&g| an[g].is_none()) {
                    raus = Some((i, g));
                    break;
                }
            }
        }
        match raus {
            Some((i, g)) => { an[i] = None; gruende[i] = format!("ruft {}, das in der VM bleibt", alle[g].2); }
            None => break,
        }
    }
    (an, gruende)
}

/// Fuer `dhrt --jit datei.dh`: je Funktion "uebersetzt" oder der Grund.
pub fn bericht(prog: &Program) -> Vec<(String, String)> {
    let glob = globale_lesen(prog);
    let (_, gruende) = auswahl(prog, &glob);
    alle_funktionen(prog, &glob).into_iter().zip(gruende).map(|((_, _, name), g)| {
        (name, if g.is_empty() { crate::meldung::wort("uebersetzt", "compiled").to_string() }
               else { format!("VM: {}", crate::meldung::t(&g)) })
    }).collect()
}

// ---------------------------------------------------------------------------
// Stufe 2: Code erzeugen
// ---------------------------------------------------------------------------

fn cl_typ(a: Art) -> Type { if a == Art::F { types::F64 } else { types::I64 } }

struct Bauer<'a, 'b> {
    b: &'a mut FunctionBuilder<'b>,
    ctx: CWert,
    fehler: Block,
    vars: HashMap<(u8, usize, Art), Variable>,
    schatten: CWert,
    marken: CWert,
    holen: cranelift_codegen::ir::FuncRef,
    /// Globale Plaetze, die keine gerufene Funktion anfasst: beim Eintritt
    /// einmal geholt, dann wie Locals in Variablen, am Ende zurueck in den
    /// Schatten (`befoerdert_schreiben`).
    befoerdert: HashMap<usize, (Variable, Art)>,
    /// Je Feld: Zeiger auf die Daten, Groessen, Schritte (beim Eintritt
    /// geladen -- die Felder aendern ihre Groesse im Bereich nicht).
    /// Je Feld: Zeiger, Groessen, Schritte und -- nur bei einem Feld mit
    /// eigener Untergrenze -- die Untergrenzen.
    felder: Vec<(CWert, Vec<CWert>, Vec<CWert>, Option<Vec<CWert>>)>,
    /// Aussteigen mitten im Bereich (siehe `Jit::schleife`): statt aufzugeben
    /// wird der Stand VOR dem Befehl zurueckgeschrieben, und die VM macht bei
    /// genau diesem Befehl weiter. `punkt` ist dieser Stand (Stelle, Stapel,
    /// Arten der Locals), `aussteige` sammelt die Stellen.
    mitten: bool,
    /// Nur mit `mitten`: die Runden am Kopf des Bereichs, gezaehlt in einer
    /// Variablen -- in den Kontext (`K_RUNDEN`) erst beim Aussteigen, damit
    /// eine Runde, die nicht aussteigt, nichts in den Speicher schreibt.
    runden: Option<Variable>,
    punkt: Option<(usize, Vec<(CWert, Art)>, Vec<Option<Art>>)>,
    aussteige: Vec<Aussteig>,
    lok_zeiger: Option<CWert>,
    zu_tief: bool,
    /// `Self` als Zeiger (nur Bereiche in Methoden, die es benutzen).
    selbst: Option<CWert>,
    /// Die Helfer fuer Objekte und Werte, im Modul deklariert.
    h_lesen_i: cranelift_codegen::ir::FuncRef,
    h_lesen_f: cranelift_codegen::ir::FuncRef,
    h_setzen_i: cranelift_codegen::ir::FuncRef,
    h_setzen_f: cranelift_codegen::ir::FuncRef,
    h_element_i: cranelift_codegen::ir::FuncRef,
    h_element_f: cranelift_codegen::ir::FuncRef,
    h_gfeld: cranelift_codegen::ir::FuncRef,
    h_journal: cranelift_codegen::ir::FuncRef,
    h_mathe1: cranelift_codegen::ir::FuncRef,
    h_mathe2: cranelift_codegen::ir::FuncRef,
    h_ffi: cranelift_codegen::ir::FuncRef,
    h_lage: cranelift_codegen::ir::FuncRef,
    /// Wertemodus: die Helfer `w_*` und der erste Platz des Stapels unter den
    /// Werteplaetzen (= Zahl aller Locals samt `dyn_glob`).
    hw: Vec<cranelift_codegen::ir::FuncRef>,
    w_basis: i64,
}

/// Eine Stelle, an der ein Bereich mitten drin aussteigt: dort macht die VM
/// weiter, mit diesen Locals und diesem Stapel.
#[derive(Clone)]
struct Aussteig {
    stelle: usize,
    lokal: Vec<Option<Art>>,
    stapel: Vec<Art>,
}

impl<'a, 'b> Bauer<'a, 'b> {
    fn var(&mut self, bereich: u8, nr: usize, a: Art) -> Variable {
        if let Some(v) = self.vars.get(&(bereich, nr, a)) { return *v; }
        let v = self.b.declare_var(cl_typ(a));
        self.vars.insert((bereich, nr, a), v);
        v
    }
    /// Bei `bed` != 0 in den Ausstieg springen, sonst weiter.
    fn aussteigen_wenn(&mut self, bed: CWert) {
        let weiter = self.b.create_block();
        match self.punkt.clone().filter(|_| self.mitten) {
            None => { self.b.ins().brif(bed, self.fehler, &[], weiter, &[]); }
            Some((stelle, st, lokal)) => {
                let raus = self.b.create_block();
                self.b.ins().brif(bed, raus, &[], weiter, &[]);
                self.b.switch_to_block(raus);
                self.befoerdert_schreiben();
                let lz = self.lok_zeiger.unwrap();
                for (i, a) in lokal.iter().enumerate() {
                    let Some(a) = a else { continue };
                    if matches!(a, Art::Feld(_) | Art::W) { continue; }
                    let v = self.var(1, i, *a);
                    let w = self.b.use_var(v);
                    self.b.ins().store(MemFlagsData::trusted(), w, lz, (i * 8) as i32);
                }
                if st.len() > MAX_STAPEL { self.zu_tief = true; }
                let sp = self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx, K_STAPEL);
                for (d, (w, a)) in st.iter().enumerate().take(MAX_STAPEL) {
                    if skalar(*a) || matches!(a, Art::Obj(_) | Art::S(_)) { self.b.ins().store(MemFlagsData::trusted(), *w, sp, (d * 8) as i32); }
                }
                let nr = self.aussteige.len() as i64;
                self.aussteige.push(Aussteig { stelle, lokal, stapel: st.iter().map(|(_, a)| *a).collect() });
                if let Some(v) = self.runden {
                    let n = self.b.use_var(v);
                    self.b.ins().store(MemFlagsData::trusted(), n, self.ctx, K_RUNDEN);
                }
                let code = self.b.ins().iconst(types::I64, -2 - nr);
                self.b.ins().return_(&[code]);
            }
        }
        self.b.switch_to_block(weiter);
    }
    /// Adresse eines Feldelements, mit Pruefung jedes Index (sonst Ausstieg).
    fn feld_adresse(&mut self, nr: usize, idx: &[(CWert, Art)], breite: i64) -> CWert {
        let (zeiger, dims, schritte, unten) = self.felder[nr].clone();
        let mut flach: Option<CWert> = None;
        for (k, (i, _)) in idx.iter().enumerate() {
            // Mit eigener Untergrenze zaehlt der Index ab ihr; darunter wird
            // er negativ und ist ohne Vorzeichen gross -- dieselbe Pruefung
            // faengt beide Seiten.
            let i: CWert = match &unten { Some(u) => self.b.ins().isub(*i, u[k]), None => *i };
            let aus = self.b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, i, dims[k]);
            self.aussteigen_wenn(aus);
            let teil = if idx.len() == 1 { i } else { self.b.ins().imul(i, schritte[k]) };
            flach = Some(match flach { None => teil, Some(f) => self.b.ins().iadd(f, teil) });
        }
        let off = if breite == 8 { self.b.ins().ishl_imm_s(flach.unwrap(), 3) } else { self.b.ins().imul_imm_s(flach.unwrap(), breite) };
        self.b.ins().iadd(zeiger, off)
    }
    fn iconst(&mut self, x: i64) -> CWert { self.b.ins().iconst(types::I64, x) }
    /// Ein Helfer `w_*` ohne Ergebnis.
    fn w_ruf(&mut self, h: usize, args: &[CWert]) {
        let mut a = vec![self.ctx];
        a.extend_from_slice(args);
        self.b.ins().call(self.hw[h], &a);
    }
    /// Ein Helfer `w_*` mit Ergebnis.
    fn w_ruf_w(&mut self, h: usize, args: &[CWert]) -> CWert {
        let mut a = vec![self.ctx];
        a.extend_from_slice(args);
        let r = self.b.ins().call(self.hw[h], &a);
        self.b.inst_results(r)[0]
    }
    fn w_slot(&self, tiefe: usize) -> i64 { self.w_basis + tiefe as i64 }
    /// Die Zahlen unter `st[von..]` in ihre Werteplaetze legen (ein Helfer
    /// rechnet danach nur mit Plaetzen).
    fn w_boxen(&mut self, st: &[(CWert, Art)], von: usize) {
        for d in von..st.len() {
            let (w, a) = st[d];
            let z = self.iconst(self.w_slot(d));
            match a {
                Art::F => self.w_ruf(W_ABLEGEN_F, &[w, z]),
                Art::I | Art::B => { let c = self.iconst(if a == Art::B { 3 } else { 1 }); self.w_ruf(W_ABLEGEN_I, &[w, c, z]) }
                _ => {}
            }
        }
    }
    /// Einen Wert aus Platz `von` in Local `s` legen: als Zahl, wenn das Local
    /// einen Zahlentyp hat, sonst als Wert (mit dem Typ des Locals geprueft).
    fn w_nach_lokal(&mut self, von: i64, s: usize, typ: &str, ziel: Option<Art>) -> Result<(), String> {
        let vz = self.iconst(von);
        match ziel {
            Some(a @ (Art::I | Art::B)) => {
                let c = self.iconst(if a == Art::B { 3 } else { 1 });
                let w = self.w_ruf_w(W_ZAHL_I, &[vz, c]);
                self.fehler_pruefen();
                let v = self.var(1, s, a); self.b.def_var(v, w);
            }
            Some(Art::F) => {
                let w = self.w_ruf_w(W_ZAHL_F, &[vz]);
                self.fehler_pruefen();
                let v = self.var(1, s, Art::F); self.b.def_var(v, w);
            }
            _ => {
                let t = if typ.is_empty() { "any" } else { typ };
                let (tp, tl) = (self.iconst(t.as_ptr() as i64), self.iconst(t.len() as i64));
                let sz = self.iconst(s as i64);
                self.w_ruf(W_SPEICHERN, &[vz, sz, tp, tl]);
                self.fehler_pruefen();
                let n = self.iconst(0);
                let v = self.var(1, s, Art::W); self.b.def_var(v, n);
            }
        }
        Ok(())
    }
    /// Nach einem Helfer, der scheitern kann: `fehler` gesetzt -> aussteigen.
    fn fehler_pruefen(&mut self) {
        let fl = self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx, 0);
        self.aussteigen_wenn(fl);
    }
    /// Feld `platz` eines Objekts lesen (Art `a`; bei einem Objekt
    /// `lage` = (Art-Code, Lage) aus `Klasse::code`).
    fn feld_lesen(&mut self, obj: CWert, platz: usize, a: Art, lage: (i64, i64)) -> CWert {
        let pl = self.b.ins().iconst(types::I64, platz as i64);
        if a == Art::F {
            let r = self.b.ins().call(self.h_lesen_f, &[self.ctx, obj, pl]);
            let w = self.b.inst_results(r)[0];
            self.fehler_pruefen();
            return w;
        }
        let code = match a { Art::B => 3, Art::Obj(_) => lage.0, _ => 1 };
        let c = self.b.ins().iconst(types::I64, code);
        let l = self.b.ins().iconst(types::I64, lage.1);
        let r = self.b.ins().call(self.h_lesen_i, &[self.ctx, obj, pl, c, l]);
        let w = self.b.inst_results(r)[0];
        self.fehler_pruefen();
        w
    }
    fn feld_setzen(&mut self, obj: CWert, platz: usize, a: Art, w: CWert) {
        let pl = self.b.ins().iconst(types::I64, platz as i64);
        if a == Art::F {
            self.b.ins().call(self.h_setzen_f, &[self.ctx, obj, pl, w]);
        } else {
            let c = self.b.ins().iconst(types::I64, if a == Art::B { 3 } else { 1 });
            self.b.ins().call(self.h_setzen_i, &[self.ctx, obj, pl, c, w]);
        }
    }
    fn als_f(&mut self, v: CWert, a: Art) -> CWert {
        if a == Art::I { self.b.ins().fcvt_from_sint(types::F64, v) } else { v }
    }
    fn wahr(&mut self, v: CWert, a: Art) -> CWert {
        match a {
            Art::F => { let z = self.b.ins().f64const(0.0); self.b.ins().fcmp(FloatCC::NotEqual, v, z) }
            _ => self.b.ins().icmp_imm_s(IntCC::NotEqual, v, 0),
        }
    }
    fn bool64(&mut self, c: CWert) -> CWert { self.b.ins().uextend(types::I64, c) }
    /// Wie `passend!`/`coerce` beim Speichern: FLOAT -> INTEGER nur ohne
    /// Nachkommastellen und im Bereich, sonst Ausstieg.
    fn wandeln(&mut self, v: CWert, von: Art, nach: Art) -> CWert {
        match (von, nach) {
            (Art::I, Art::F) => self.b.ins().fcvt_from_sint(types::F64, v),
            (Art::F, Art::I) => {
                let t = self.b.ins().trunc(v);
                let krumm = self.b.ins().fcmp(FloatCC::NotEqual, t, v);   // auch NaN
                self.aussteigen_wenn(krumm);
                let lo = self.b.ins().f64const(i64::MIN as f64);
                let hi = self.b.ins().f64const(i64::MAX as f64);
                let u = self.b.ins().fcmp(FloatCC::LessThan, v, lo);
                let o = self.b.ins().fcmp(FloatCC::GreaterThan, v, hi);
                let aus = self.b.ins().bor(u, o);
                self.aussteigen_wenn(aus);
                self.b.ins().fcvt_to_sint_sat(types::I64, v)
            }
            _ => v,
        }
    }
    /// Globalen Platz lesen: steht er noch nicht im Schatten, holt ihn
    /// `global_holen` (und gibt bei einem leeren Platz auf).
    fn global_lesen(&mut self, g: usize, a: Art) -> CWert {
        if let Some((v, _)) = self.befoerdert.get(&g).copied() { return self.b.use_var(v); }
        self.global_holen_roh(g, a)
    }
    fn global_holen_roh(&mut self, g: usize, a: Art) -> CWert {
        let marke = self.b.ins().load(types::I8, MemFlagsData::trusted(), self.marken, g as i32);
        let holen = self.b.create_block();
        let da = self.b.create_block();
        self.b.ins().brif(marke, da, &[], holen, &[]);
        self.b.switch_to_block(holen);
        let nr = self.b.ins().iconst(types::I64, g as i64);
        self.b.ins().call(self.holen, &[self.ctx, nr]);
        let fl = self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx, 0);
        self.aussteigen_wenn(fl);
        self.b.ins().jump(da, &[]);
        self.b.switch_to_block(da);
        self.b.ins().load(cl_typ(a), MemFlagsData::trusted(), self.schatten, (g * 8) as i32)
    }
    fn global_schreiben(&mut self, g: usize, w: CWert) {
        if let Some((v, _)) = self.befoerdert.get(&g).copied() { self.b.def_var(v, w); return; }
        self.global_schreiben_roh(g, w)
    }
    fn global_schreiben_roh(&mut self, g: usize, w: CWert) {
        self.b.ins().store(MemFlagsData::trusted(), w, self.schatten, (g * 8) as i32);
        let zwei = self.b.ins().iconst(types::I8, 2);
        self.b.ins().store(MemFlagsData::trusted(), zwei, self.marken, g as i32);
    }
    fn befoerdert_schreiben(&mut self) {
        let mut liste: Vec<(usize, Variable)> = self.befoerdert.iter().map(|(g, (v, _))| (*g, *v)).collect();
        liste.sort_by_key(|(g, _)| *g);
        for (g, v) in liste {
            let w = self.b.use_var(v);
            self.global_schreiben_roh(g, w);
        }
    }
    /// Vor jedem Ruecksprung aus einer Funktion.
    fn abschluss(&mut self) {
        self.befoerdert_schreiben();
        self.tiefe_minus();
    }
    fn tiefe_minus(&mut self) {
        let t = self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx, 8);
        let t = self.b.ins().iadd_imm_s(t, -1);
        self.b.ins().store(MemFlagsData::trusted(), t, self.ctx, 8);
    }
}

/// Ein Bereich: (Kontext, Zeiger auf die Locals) -> Stelle, an der die VM
/// weitermacht (-1 = aufgegeben).
fn bereich_signatur(modul: &JITModule) -> cranelift_codegen::ir::Signature {
    let ptr = modul.target_config().pointer_type();
    let mut sig = modul.make_signature();
    sig.params.push(AbiParam::new(ptr));
    sig.params.push(AbiParam::new(ptr));
    sig.returns.push(AbiParam::new(types::I64));
    sig
}

fn signatur(modul: &JITModule, params: &[Art], rueck: Option<Art>) -> cranelift_codegen::ir::Signature {
    let mut sig = modul.make_signature();
    sig.params.push(AbiParam::new(modul.target_config().pointer_type()));
    for p in params { sig.params.push(AbiParam::new(cl_typ(*p))); }
    if let Some(r) = rueck { sig.returns.push(AbiParam::new(cl_typ(r))); }
    sig
}

fn erzeugen(modul: &mut JITModule, prog: &Program, glob: &Globale, f: &Func, an: &Analyse, ids: &[Option<FuncId>],
            hilfe: &Hilfe, fctx: &mut FunctionBuilderContext, id: FuncId,
            bereich: Option<(usize, usize)>, befoerdert: &[usize], mitten: bool) -> Result<Vec<Aussteig>, String> {
    let tc = modul.target_config();
    let mut ctx = modul.make_context();
    ctx.func.signature = match bereich {
        Some(_) => bereich_signatur(modul),
        None => signatur(modul, &an.params, an.rueck),
    };
    let (von, bis) = bereich.unwrap_or((0, f.code.len().saturating_sub(1)));
    ctx.func.name = UserFuncName::user(0, id.as_u32());
    let code = &f.code;
    {
        let mut fb = FunctionBuilder::new(&mut ctx.func, fctx);
        let eintritt = fb.create_block();
        fb.append_block_params_for_function_params(eintritt);
        let fehler = fb.create_block();

        // Anfaenge der Grundbloecke: Sprungziele und alles hinter einem Sprung.
        let mut anfang = vec![false; code.len() + 1];
        anfang[von] = true;
        anfang[bis + 1] = true;
        for (i, ins) in code.iter().enumerate().skip(von).take(bis + 1 - von) {
            match ins.op {
                op::JUMP | op::JUMP_IF_FALSE | op::JUMP_IF_TRUE => { anfang[ziel(&ins.arg)] = true; anfang[i + 1] = true; }
                op::FOR_NEXT => { if let Some(t) = for_teile(&ins.arg) { anfang[t[6] as usize] = true; } anfang[i + 1] = true; }
                op::RETURN | op::RETURN_VOID | op::HALT => { anfang[i + 1] = true; }
                _ => {}
            }
        }
        let mut bloecke: HashMap<usize, Block> = HashMap::new();
        for i in 0..=code.len() {
            let drin = i >= von && i <= bis;
            if an.vor[i].is_some() && ((drin && anfang[i]) || an.ausgaenge.contains(&i)) {
                bloecke.insert(i, fb.create_block());
            }
        }

        fb.switch_to_block(eintritt);
        let ctxp = fb.block_params(eintritt)[0];
        let pwerte: Vec<CWert> = fb.block_params(eintritt)[1..].to_vec();
        // Bereich: der zweite Parameter zeigt auf die Locals (je 8 Byte).
        let lok_zeiger = if bereich.is_some() { Some(pwerte[0]) } else { None };
        let mitten = mitten && bereich.is_some();
        let schatten = fb.ins().load(types::I64, MemFlagsData::trusted(), ctxp, K_SCHATTEN);
        let marken = fb.ins().load(types::I64, MemFlagsData::trusted(), ctxp, K_MARKEN);
        let holen = modul.declare_func_in_func(hilfe.holen, fb.func);
        let h_lesen_i = modul.declare_func_in_func(hilfe.lesen_i, fb.func);
        let h_lesen_f = modul.declare_func_in_func(hilfe.lesen_f, fb.func);
        let h_setzen_i = modul.declare_func_in_func(hilfe.setzen_i, fb.func);
        let h_setzen_f = modul.declare_func_in_func(hilfe.setzen_f, fb.func);
        let h_element_i = modul.declare_func_in_func(hilfe.element_i, fb.func);
        let h_element_f = modul.declare_func_in_func(hilfe.element_f, fb.func);
        let h_gfeld = modul.declare_func_in_func(hilfe.gfeld, fb.func);
        let h_journal = modul.declare_func_in_func(hilfe.journal_schluss, fb.func);
        let h_mathe1 = modul.declare_func_in_func(hilfe.mathe1, fb.func);
        let h_mathe2 = modul.declare_func_in_func(hilfe.mathe2, fb.func);
        let h_ffi = modul.declare_func_in_func(hilfe.ffi, fb.func);
        let h_lage = modul.declare_func_in_func(hilfe.lage, fb.func);
        let selbst = if an.selbst.is_some() { Some(fb.ins().load(types::I64, MemFlagsData::trusted(), ctxp, K_SELBST)) } else { None };
        let mut bau = Bauer { b: &mut fb, ctx: ctxp, fehler, vars: HashMap::new(), schatten, marken, holen,
                              befoerdert: HashMap::new(), felder: Vec::new(), mitten, runden: None, punkt: None,
                              aussteige: Vec::new(), lok_zeiger, zu_tief: false, selbst,
                              h_lesen_i, h_lesen_f, h_setzen_i, h_setzen_f, h_element_i, h_element_f, h_gfeld, h_journal, h_mathe1, h_mathe2, h_ffi, h_lage,
                              hw: Vec::new(), w_basis: an.typen.len() as i64 };
        if mitten {
            let v = bau.b.declare_var(types::I64);
            let null = bau.b.ins().iconst(types::I64, 0);
            bau.b.def_var(v, null);
            bau.runden = Some(v);
        }
        if an.modus_w {
            for id in hilfe.w { let r = modul.declare_func_in_func(id, bau.b.func); bau.hw.push(r); }
        }
        let mut klassen = an.klassen.clone();
        // Die Felder beschreibt der Kontext: je Feld Zeiger, Groessen, Schritte.
        if !an.felder.is_empty() {
            let fz = bau.b.ins().load(types::I64, MemFlagsData::trusted(), ctxp, K_FELDER);
            let mut off = 0i32;
            for fi in &an.felder {
                let d = fi.dims as i32;
                let z = bau.b.ins().load(types::I64, MemFlagsData::trusted(), fz, off * 8);
                let dims: Vec<CWert> = (0..d).map(|k| bau.b.ins().load(types::I64, MemFlagsData::trusted(), fz, (off + 1 + k) * 8)).collect();
                let schr: Vec<CWert> = (0..d).map(|k| bau.b.ins().load(types::I64, MemFlagsData::trusted(), fz, (off + 1 + d + k) * 8)).collect();
                let unten = if fi.unten {
                    Some((0..d).map(|k| bau.b.ins().load(types::I64, MemFlagsData::trusted(), fz, (off + 1 + 2 * d + k) * 8)).collect())
                } else { None };
                bau.felder.push((z, dims, schr, unten));
                off += 1 + (if fi.unten { 3 } else { 2 }) * d;
            }
        }

        // Tiefe wie `exec`: erst zaehlen, dann gegen die Grenze. Ein Bereich
        // ist kein Aufruf und zaehlt nicht.
        if bereich.is_none() {
            let t = bau.b.ins().load(types::I64, MemFlagsData::trusted(), ctxp, 8);
            let t = bau.b.ins().iadd_imm_s(t, 1);
            bau.b.ins().store(MemFlagsData::trusted(), t, ctxp, 8);
            let g = bau.b.ins().load(types::I64, MemFlagsData::trusted(), ctxp, 16);
            let zu_tief = bau.b.ins().icmp(IntCC::UnsignedGreaterThan, t, g);
            bau.aussteigen_wenn(zu_tief);
        }
        let start = an.vor[von].as_ref().unwrap();
        for (i, a) in start.lokal.iter().enumerate() {
            let Some(a) = a else { continue };
            let wert = if let Art::Feld(nr) = a {
                bau.b.ins().iconst(types::I64, *nr as i64)
            } else if *a == Art::W {
                bau.b.ins().iconst(types::I64, 0)
            } else if let Some(lz) = lok_zeiger {
                bau.b.ins().load(cl_typ(*a), MemFlagsData::trusted(), lz, (i * 8) as i32)
            } else if i < f.n_params { pwerte[i] } else {
                match f.local_defaults.get(i) {
                    Some(Value::Int(x)) => bau.b.ins().iconst(types::I64, *x),
                    Some(Value::Float(x)) => bau.b.ins().f64const(*x),
                    Some(Value::Bool(x)) => bau.b.ins().iconst(types::I64, *x as i64),
                    _ => return Err("Vorgabe".into()),
                }
            };
            let v = bau.var(1, i, *a);
            bau.b.def_var(v, wert);
        }
        for &g in befoerdert {
            let a = glob.art[g].unwrap();
            let w = bau.global_holen_roh(g, a);
            let v = bau.b.declare_var(cl_typ(a));
            bau.b.def_var(v, w);
            bau.befoerdert.insert(g, (v, a));
        }
        let b0 = bloecke[&von];
        bau.b.ins().jump(b0, &[]);

        // Den Stapel am Blockende in die Variablen legen, am Blockanfang holen.
        // Erwartet ein Ziel an Stelle d einen Wert, wo hier eine Zahl liegt
        // (Zusammenfluss im Wertemodus), kommt sie vorher in ihren Platz.
        fn ablegen(bau: &mut Bauer, st: &[(CWert, Art)], ziele: &[Option<&Zustand>]) {
            for (d, (w, a)) in st.iter().enumerate() {
                let v = bau.var(0, d, *a); bau.b.def_var(v, *w);
                let will_w = *a != Art::W && ziele.iter().any(|z| z.and_then(|z| z.stapel.get(d)).copied() == Some(Art::W));
                if will_w {
                    bau.w_boxen(&st[..=d], d);
                    let n = bau.iconst(0);
                    let v = bau.var(0, d, Art::W); bau.b.def_var(v, n);
                }
            }
        }
        let ziel_z = |i: usize| an.vor.get(i).and_then(|z| z.as_ref());

        let mut ip = von;
        while ip <= bis && ip < code.len() {
            if an.vor[ip].is_none() { ip += 1; continue; }
            // Blockanfang
            let blk = bloecke[&ip];
            bau.b.switch_to_block(blk);
            // Am Kopf eines Bereichs: eine Runde mehr (`Kontext::runden`).
            if let (Some(v), true) = (bau.runden, ip == von) {
                let n = bau.b.use_var(v);
                let n = bau.b.ins().iadd_imm_s(n, 1);
                bau.b.def_var(v, n);
            }
            let mut st: Vec<(CWert, Art)> = Vec::new();
            for (d, a) in an.vor[ip].as_ref().unwrap().stapel.iter().enumerate() {
                let v = bau.var(0, d, *a);
                st.push((bau.b.use_var(v), *a));
            }
            let mut offen = true;
            loop {
                let ins = &code[ip];
                let z = an.vor[ip].as_ref().unwrap();
                bau.punkt = Some((ip, st.clone(), z.lokal.clone()));
                let (o, s_arg) = umleiten(ins, &an.dyn_glob, f.local_types.len());
                let oben_w = st.last().map_or(false, |x| x.1 == Art::W);
                let zwei_w = st.len() >= 2 && st[st.len() - 2..].iter().any(|x| x.1 == Art::W);
                let nach_art = |ip: usize| an.vor.get(ip + 1).and_then(|z| z.as_ref()).and_then(|z| z.stapel.last().copied());
                match o {
                    _ if an.feste_ausstiege.contains(&ip) => {
                        let ja = bau.b.ins().iconst(types::I8, 1);
                        bau.aussteigen_wenn(ja);
                        bau.b.ins().jump(fehler, &[]);
                        offen = false;
                    }
                    op::POP if oben_w => {
                        let z = bau.iconst(bau.w_slot(st.len() - 1));
                        bau.w_ruf(W_FREI, &[z]);
                        st.pop();
                    }
                    op::DUP if oben_w => {
                        let (a, b) = (bau.iconst(bau.w_slot(st.len() - 1)), bau.iconst(bau.w_slot(st.len())));
                        bau.w_ruf(W_KOPIE, &[a, b]);
                        let n = bau.iconst(0);
                        st.push((n, Art::W));
                    }
                    op::LOAD_CONST if an.modus_w && nach_art(ip) == Some(Art::W) => {
                        let pz = bau.iconst(&f.constants[ins.arg.as_usize()] as *const Value as i64);
                        let z = bau.iconst(bau.w_slot(st.len()));
                        bau.w_ruf(W_KONST, &[pz, z]);
                        let n = bau.iconst(0);
                        st.push((n, Art::W));
                    }
                    op::LOAD_LOCAL if z.lokal.get(s_arg).copied().flatten() == Some(Art::W) => {
                        let (a, b) = (bau.iconst(s_arg as i64), bau.iconst(bau.w_slot(st.len())));
                        bau.w_ruf(W_KOPIE, &[a, b]);
                        let n = bau.iconst(0);
                        st.push((n, Art::W));
                    }
                    op::STORE_LOCAL | op::ADD_STORE_LOCAL
                        if (o == op::STORE_LOCAL && (oben_w || an.vor[ip + 1].as_ref().and_then(|z| z.lokal[s_arg]) == Some(Art::W)))
                            || (o == op::ADD_STORE_LOCAL && zwei_w) => {
                        let s = s_arg;
                        // Eine Zahl in ein Local, das ein Wert bleibt: erst auf
                        // ihren Platz legen.
                        if o == op::STORE_LOCAL && !oben_w { bau.w_boxen(&st, st.len() - 1); }
                        let ziel_art = an.vor[ip + 1].as_ref().and_then(|z| z.lokal[s]).filter(|a| *a != Art::W);
                        let quelle = if o == op::ADD_STORE_LOCAL {
                            let d = st.len() - 2;
                            bau.w_boxen(&st, d);
                            // Haelt das Local den Text links, gibt es ihn ab (anhaengen).
                            let lokal = if z.lokal[s] == Some(Art::W) && ziel_art.is_none() { s as i64 } else { -1 };
                            let (c, a, b, zl, lk) = (bau.iconst(op::ADD as i64), bau.iconst(bau.w_slot(d)), bau.iconst(bau.w_slot(d + 1)),
                                                     bau.iconst(bau.w_slot(d)), bau.iconst(lokal));
                            bau.w_ruf_w(W_OP, &[c, a, b, zl, lk]);
                            bau.fehler_pruefen();
                            st.truncate(d);
                            bau.w_slot(d)
                        } else {
                            st.pop();
                            bau.w_slot(st.len())
                        };
                        bau.w_nach_lokal(quelle, s, &an.typen[s], ziel_art)?;
                    }
                    op::STORE_GLOBAL_SLOT | op::ADD_STORE_GLOBAL_SLOT
                        if (o == op::STORE_GLOBAL_SLOT && oben_w) || (o == op::ADD_STORE_GLOBAL_SLOT && zwei_w) => {
                        let g = ins.arg.as_usize();
                        let d = if o == op::ADD_STORE_GLOBAL_SLOT {
                            let d = st.len() - 2;
                            bau.w_boxen(&st, d);
                            let (c, a, b, zl, lk) = (bau.iconst(op::ADD as i64), bau.iconst(bau.w_slot(d)), bau.iconst(bau.w_slot(d + 1)),
                                                     bau.iconst(bau.w_slot(d)), bau.iconst(-1));
                            bau.w_ruf_w(W_OP, &[c, a, b, zl, lk]);
                            bau.fehler_pruefen();
                            st.truncate(d);
                            d
                        } else { st.pop(); st.len() };
                        let a = glob.art[g].unwrap();
                        let vz = bau.iconst(bau.w_slot(d));
                        let w = if a == Art::F {
                            bau.w_ruf_w(W_ZAHL_F, &[vz])
                        } else {
                            let c = bau.iconst(if a == Art::B { 3 } else { 1 });
                            bau.w_ruf_w(W_ZAHL_I, &[vz, c])
                        };
                        bau.fehler_pruefen();
                        bau.global_schreiben(g, w);
                    }
                    op::ADD | op::SUB | op::MUL | op::DIV | op::MOD | op::INT_DIV | op::POW
                    | op::BAND | op::BOR | op::BXOR | op::SHL | op::SHR
                    | op::LT | op::GT | op::LEQ | op::GEQ | op::EQ | op::NEQ if an.modus_w && zwei_w => {
                        let d = st.len() - 2;
                        bau.w_boxen(&st, d);
                        let (c, a, b, zl, lk) = (bau.iconst(o as i64), bau.iconst(bau.w_slot(d)), bau.iconst(bau.w_slot(d + 1)),
                                                 bau.iconst(bau.w_slot(d)), bau.iconst(-1));
                        let r = bau.w_ruf_w(W_OP, &[c, a, b, zl, lk]);
                        bau.fehler_pruefen();
                        st.truncate(d);
                        if matches!(o, op::LT | op::GT | op::LEQ | op::GEQ | op::EQ | op::NEQ) {
                            st.push((r, Art::B));
                        } else {
                            let n = bau.iconst(0);
                            st.push((n, Art::W));
                        }
                    }
                    op::JUMP_IF_FALSE | op::JUMP_IF_TRUE if oben_w => {
                        let z = bau.iconst(bau.w_slot(st.len() - 1));
                        let w = bau.w_ruf_w(W_WAHR, &[z]);
                        st.pop();
                        ablegen(&mut bau, &st, &[ziel_z(ziel(&ins.arg)), ziel_z(ip + 1)]);
                        let (z_ja, z_nein) = (bloecke[&ziel(&ins.arg)], bloecke[&(ip + 1)]);
                        if o == op::JUMP_IF_TRUE {
                            bau.b.ins().brif(w, z_ja, &[], z_nein, &[]);
                        } else {
                            bau.b.ins().brif(w, z_nein, &[], z_ja, &[]);
                        }
                        offen = false;
                    }
                    op::CALL_BUILTIN if match &ins.arg {
                        Arg::Call(n, c, _) => &**n == "__ffi" && *c >= 1 && st.len() >= *c as usize
                            && matches!(st[st.len() - *c as usize].1, Art::S(_)),
                        _ => false,
                    } => {
                        let argc = match &ins.arg { Arg::Call(_, c, _) => *c as usize, _ => unreachable!() };
                        let teil = st.split_off(st.len() - argc);
                        let Art::S(k) = teil[0].1 else { unreachable!() };
                        let Some(Value::Str(t)) = f.constants.get(k as usize) else { unreachable!() };
                        let sig = crate::ffi::zahlen_signatur(t).unwrap();
                        let n = argc - 1;
                        // Die Werte in Plaetze, dahinter der Platz fuer das Ergebnis.
                        let slot = bau.b.create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(cranelift_codegen::ir::StackSlotKind::ExplicitSlot, ((n + 1) * 8) as u32, 3));
                        for (j, (p, (w, a))) in sig.params.iter().zip(&teil[1..]).enumerate() {
                            let v = if matches!(p.art, 'f' | 'd') { bau.als_f(*w, *a) } else { *w };
                            bau.b.ins().stack_store(types::I64, v, slot, (j * 8) as i32);
                        }
                        let pl = bau.b.ins().stack_addr(types::I64, slot, 0);
                        let rp = bau.b.ins().stack_addr(types::I64, slot, (n * 8) as i32);
                        let nc = bau.iconst(n as i64);
                        let r = bau.b.ins().call(bau.h_ffi, &[teil[0].0, pl, nc, rp]);
                        let status = bau.b.inst_results(r)[0];
                        bau.aussteigen_wenn(status);
                        let erg = match sig.rueck {
                            'f' | 'd' => (bau.b.ins().stack_load(types::I64, types::F64, slot, (n * 8) as i32), Art::F),
                            'v' => (bau.b.ins().iconst(types::I64, 0), Art::N),
                            'o' => (bau.b.ins().stack_load(types::I64, types::I64, slot, (n * 8) as i32), Art::B),
                            _ => (bau.b.ins().stack_load(types::I64, types::I64, slot, (n * 8) as i32), Art::I),
                        };
                        st.push(erg);
                    }
                    op::CALL_BUILTIN if match &ins.arg {
                        Arg::Call(n, c, _) => st.len() >= *c as usize && {
                            let arts: Vec<Art> = st[st.len() - *c as usize..].iter().map(|(_, a)| *a).collect();
                            zahl_befehl(n, &arts).is_some()
                        },
                        _ => false,
                    } => {
                        let (name, argc) = match &ins.arg { Arg::Call(n, c, _) => (n.clone(), *c as usize), _ => unreachable!() };
                        let teil = st.split_off(st.len() - argc);
                        let erg = zahl_rechnen(&mut bau, &name, &teil);
                        st.push(erg);
                    }
                    op::CALL_BUILTIN => {
                        let argc = match &ins.arg { Arg::Call(_, c, _) => *c as usize, _ => unreachable!() };
                        let d = st.len() - argc;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let erg = nach_art(ip).unwrap();
                        let (ip_c, basis, n) = (bau.iconst(ins as *const crate::model::Instr as i64), bau.iconst(bau.w_slot(d)), bau.iconst(argc as i64));
                        let w = if erg == Art::F {
                            bau.w_ruf_w(W_BUILTIN_F, &[ip_c, basis, n])
                        } else {
                            let c = bau.iconst(match erg { Art::I => 1, Art::B => 3, _ => 5 });
                            bau.w_ruf_w(W_BUILTIN_I, &[ip_c, basis, n, c])
                        };
                        bau.fehler_pruefen();
                        st.push((w, erg));
                    }
                    op::CALL_METHOD if !an.modus_w => {
                        let (name, argc) = match &ins.arg { Arg::Call(n, c, _) => (n.clone(), *c as usize), _ => unreachable!() };
                        let teil = st.split_off(st.len() - argc);
                        let Some((obj, Art::Obj(k))) = st.pop() else { unreachable!() };
                        // Je Lage das Ziel (eine Klasse: eins; eine Familie: je
                        // Mitglied eins -- die Analyse hat gesichert, dass alle
                        // dieselbe Form haben).
                        let ziele: Vec<(i64, usize)> = klassen[k as usize].lagen().iter().map(|l| {
                            let j = glob.tafel.iter().position(|e| std::ptr::eq(e.lage, *l) && e.name.eq_ignore_ascii_case(&name)).unwrap();
                            (*l as i64, j)
                        }).collect();
                        let g: &Func = unsafe { &*glob.tafel[ziele[0].1].func };
                        let mut args = Vec::with_capacity(argc + 1);
                        args.push(bau.ctx);
                        for (i, (w, a)) in teil.into_iter().enumerate() {
                            let p = art_von_typ(&g.local_types[i]).unwrap();
                            args.push(bau.wandeln(w, a, p));
                        }
                        let erg_art = if g.is_sub { None } else { Some(art_von_typ(&g.return_type).unwrap()) };
                        // `Self` des Gerufenen; der Rufer hat sein eigenes beim
                        // Eintritt gelesen und braucht es nicht zurueck. Bei
                        // einer Familie erst im getroffenen Zweig -- passt keine
                        // Lage, steigt der Code vorher aus und hat nichts
                        // veraendert.
                        let mut rufen = |bau: &mut Bauer, j: usize| -> Option<CWert> {
                            bau.b.ins().store(MemFlagsData::trusted(), obj, bau.ctx, K_SELBST);
                            if bereich.is_some() {
                                let jb = bau.b.ins().load(types::I64, MemFlagsData::trusted(), bau.ctx, K_JOURNAL_BEREICH);
                                bau.b.ins().store(MemFlagsData::trusted(), jb, bau.ctx, K_JOURNAL);
                            }
                            let fref = modul.declare_func_in_func(ids[prog.functions.len() + j].unwrap(), bau.b.func);
                            let ruf = bau.b.ins().call(fref, &args);
                            bau.b.inst_results(ruf).first().copied()
                        };
                        let erg = if ziele.len() == 1 {
                            rufen(&mut bau, ziele[0].1)
                        } else {
                            // Der Verteiler: die Lage des Objekts mit jedem
                            // Mitglied vergleichen und dessen Methode rufen.
                            let r = bau.b.ins().call(bau.h_lage, &[obj]);
                            let lg = bau.b.inst_results(r)[0];
                            let ende = bau.b.create_block();
                            let ergebnis = erg_art.map(|a| bau.b.declare_var(cl_typ(a)));
                            for &(lage, j) in &ziele {
                                let treffer = bau.b.create_block();
                                let weiter = bau.b.create_block();
                                let c = bau.b.ins().icmp_imm_s(IntCC::Equal, lg, lage);
                                bau.b.ins().brif(c, treffer, &[], weiter, &[]);
                                bau.b.switch_to_block(treffer);
                                let w = rufen(&mut bau, j);
                                if let (Some(v), Some(w)) = (ergebnis, w) { bau.b.def_var(v, w); }
                                bau.b.ins().jump(ende, &[]);
                                bau.b.switch_to_block(weiter);
                            }
                            // Keine Lage passt (ein Objekt einer Klasse, die
                            // beim Bauen nicht im Feld stand): aussteigen.
                            let eins = bau.b.ins().iconst(types::I64, 1);
                            bau.aussteigen_wenn(eins);
                            if let (Some(v), Some(a)) = (ergebnis, erg_art) {
                                let null = if a == Art::F { bau.b.ins().f64const(0.0) } else { bau.b.ins().iconst(types::I64, 0) };
                                bau.b.def_var(v, null);
                            }
                            bau.b.ins().jump(ende, &[]);
                            bau.b.switch_to_block(ende);
                            ergebnis.map(|v| bau.b.use_var(v))
                        };
                        if bereich.is_some() { bau.b.ins().call(bau.h_journal, &[bau.ctx]); }
                        let fl = bau.b.ins().load(types::I64, MemFlagsData::trusted(), bau.ctx, 0);
                        bau.aussteigen_wenn(fl);
                        match (erg, erg_art) {
                            (Some(w), Some(a)) => st.push((w, a)),
                            _ => { let n = bau.b.ins().iconst(types::I64, 0); st.push((n, Art::N)); }
                        }
                    }
                    op::PRINT => {
                        let n = ins.arg.list()[0].as_usize();
                        let d = st.len() - n;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let (ip_c, basis, nc) = (bau.iconst(ins as *const crate::model::Instr as i64), bau.iconst(bau.w_slot(d)), bau.iconst(n as i64));
                        bau.w_ruf(W_DRUCKEN, &[ip_c, basis, nc]);
                    }
                    op::LOAD_MEMBER | op::STORE_MEMBER if an.w_mitglieder.contains(&ip) => {
                        let d = st.len() - if o == op::STORE_MEMBER { 2 } else { 1 };
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let ip_c = bau.iconst(ins as *const crate::model::Instr as i64);
                        let pz = bau.iconst(&f.constants[ins.arg.as_usize()] as *const Value as i64);
                        let basis = bau.iconst(bau.w_slot(d));
                        bau.w_ruf(if o == op::STORE_MEMBER { W_MSETZEN } else { W_MLESEN }, &[ip_c, pz, basis]);
                        bau.fehler_pruefen();
                        if o == op::LOAD_MEMBER { let z = bau.iconst(0); st.push((z, Art::W)); }
                    }
                    op::ADD_STORE_MEMBER if an.w_mitglieder.contains(&ip) => {
                        let d = st.len() - 3;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let ip_c = bau.iconst(ins as *const crate::model::Instr as i64);
                        let pz = bau.iconst(&f.constants[ins.arg.as_usize()] as *const Value as i64);
                        let basis = bau.iconst(bau.w_slot(d));
                        bau.w_ruf(W_ADD_MSETZEN, &[ip_c, pz, basis]);
                        bau.fehler_pruefen();
                    }
                    op::ADD_STORE_INDEX if an.modus_w => {
                        let n = ins.arg.as_usize();
                        let d = st.len() - n - 3;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let (basis, nz) = (bau.iconst(bau.w_slot(d)), bau.iconst(n as i64));
                        bau.w_ruf(W_ADD_SETZEN, &[basis, nz]);
                        bau.fehler_pruefen();
                    }
                    op::UNPACK_TUPLE if an.modus_w => {
                        let n = ins.arg.as_usize();
                        let d = st.len() - 1;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let (basis, nz) = (bau.iconst(bau.w_slot(d)), bau.iconst(n as i64));
                        bau.w_ruf(W_AUSPACKEN, &[basis, nz]);
                        bau.fehler_pruefen();
                        for _ in 0..n { let z = bau.iconst(0); st.push((z, Art::W)); }
                    }
                    op::BUILD_TUPLE if an.modus_w => {
                        let n = ins.arg.as_usize();
                        let d = st.len() - n;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let (basis, nz) = (bau.iconst(bau.w_slot(d)), bau.iconst(n as i64));
                        bau.w_ruf(W_TUPEL, &[basis, nz]);
                        let z = bau.iconst(0);
                        st.push((z, Art::W));
                    }
                    op::CALL_USER if an.vm_aufrufe.contains(&ip) => {
                        let argc = match &ins.arg { Arg::Call(_, c, _) => *c as usize, _ => unreachable!() };
                        let d = st.len() - argc;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let (ip_c, basis, n) = (bau.iconst(ins as *const crate::model::Instr as i64), bau.iconst(bau.w_slot(d)), bau.iconst(argc as i64));
                        bau.w_ruf(W_FUNKTION, &[ip_c, basis, n]);
                        bau.fehler_pruefen();
                        let z = bau.iconst(0);
                        st.push((z, Art::W));
                    }
                    op::CALL_METHOD => {
                        let argc = match &ins.arg { Arg::Call(_, c, _) => *c as usize, _ => unreachable!() };
                        let d = st.len() - argc - 1;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let (ip_c, basis, n) = (bau.iconst(ins as *const crate::model::Instr as i64), bau.iconst(bau.w_slot(d)), bau.iconst(argc as i64));
                        bau.w_ruf(W_METHODE, &[ip_c, basis, n]);
                        bau.fehler_pruefen();
                        let z = bau.iconst(0);
                        st.push((z, Art::W));
                    }
                    op::LOAD_INDEX | op::STORE_INDEX if an.modus_w => {
                        let n = ins.arg.as_usize();
                        let d = st.len() - n - 1 - (o == op::STORE_INDEX) as usize;
                        bau.w_boxen(&st, d);
                        st.truncate(d);
                        let (basis, nz) = (bau.iconst(bau.w_slot(d)), bau.iconst(n as i64));
                        if o == op::LOAD_INDEX {
                            bau.w_ruf(W_INDEX, &[basis, nz]);
                            bau.fehler_pruefen();
                            let z = bau.iconst(0);
                            st.push((z, Art::W));
                        } else {
                            bau.w_ruf(W_SETZEN, &[basis, nz]);
                            bau.fehler_pruefen();
                        }
                    }
                    op::LOAD_INDEX if bereich.is_none() => {
                        let n = ins.arg.as_usize();
                        let idx = st.split_off(st.len() - n);
                        let Some((_, Art::Feld(nr))) = st.pop() else { unreachable!() };
                        let fi = an.felder[nr as usize];
                        let Quelle::Global(g) = fi.quelle else { unreachable!() };
                        let mut a = vec![bau.ctx, bau.iconst(g as i64), bau.iconst(n as i64)];
                        for j in 0..3 { a.push(match idx.get(j) { Some((w, _)) => *w, None => bau.iconst(0) }); }
                        a.push(bau.iconst(if fi.elem == Elem::F { 2 } else { 1 }));
                        let r = bau.b.ins().call(bau.h_gfeld, &a);
                        let w = bau.b.inst_results(r)[0];
                        bau.fehler_pruefen();
                        let w = if fi.elem == Elem::F { bau.b.ins().bitcast(types::F64, MemFlagsData::new(), w) } else { w };
                        st.push((w, fi.art()));
                    }
                    op::LOAD_INDEX => {
                        let n = ins.arg.as_usize();
                        let idx = st.split_off(st.len() - n);
                        let Some((_, Art::Feld(nr))) = st.pop() else { unreachable!() };
                        let fi = an.felder[nr as usize];
                        let adr = bau.feld_adresse(nr as usize, &idx, fi.breite());
                        let a = fi.art();
                        let w = match fi.elem {
                            Elem::I | Elem::F => bau.b.ins().load(cl_typ(a), MemFlagsData::trusted(), adr, 0),
                            Elem::Wert(Art::F) => {
                                let r = bau.b.ins().call(bau.h_element_f, &[bau.ctx, adr]);
                                let w = bau.b.inst_results(r)[0];
                                bau.fehler_pruefen();
                                w
                            }
                            Elem::Wert(a) => {
                                let (code, lage) = match a {
                                    Art::B => (3, 0), Art::Obj(k) => klassen[k as usize].code(), _ => (1, 0),
                                };
                                let c = bau.b.ins().iconst(types::I64, code);
                                let l = bau.b.ins().iconst(types::I64, lage);
                                let r = bau.b.ins().call(bau.h_element_i, &[bau.ctx, adr, c, l]);
                                let w = bau.b.inst_results(r)[0];
                                bau.fehler_pruefen();
                                w
                            }
                        };
                        st.push((w, a));
                    }
                    op::STORE_INDEX => {
                        let n = ins.arg.as_usize();
                        let (w, wa) = st.pop().unwrap();
                        let idx = st.split_off(st.len() - n);
                        let Some((_, Art::Feld(nr))) = st.pop() else { unreachable!() };
                        let fi = an.felder[nr as usize];
                        let a = fi.art();
                        let adr = bau.feld_adresse(nr as usize, &idx, fi.breite());
                        let w = bau.wandeln(w, wa, a);
                        bau.b.ins().store(MemFlagsData::trusted(), w, adr, 0);
                    }
                    op::LOAD_SELF => {
                        st.push((bau.selbst.unwrap(), Art::Obj(an.selbst.unwrap())));
                    }
                    op::LOAD_NAME if vorbelegt(prog, f, ins).is_some() => {
                        st.push(match vorbelegt(prog, f, ins) {
                            Some(Value::Float(x)) => (bau.b.ins().f64const(x), Art::F),
                            Some(Value::Int(x)) => (bau.iconst(x), Art::I),
                            _ => unreachable!(),
                        });
                    }
                    op::LOAD_FIELD | op::LOAD_MEMBER | op::STORE_FIELD | op::STORE_MEMBER => {
                        let name = match &f.constants[ins.arg.as_usize()] { Value::Str(n) => n.to_string(), _ => unreachable!() };
                        let schreiben = matches!(o, op::STORE_FIELD | op::STORE_MEMBER);
                        let wert = if schreiben { st.pop() } else { None };
                        let (obj, k) = if matches!(o, op::LOAD_FIELD | op::STORE_FIELD) {
                            (bau.selbst.unwrap(), an.selbst.unwrap())
                        } else {
                            let Some((w, Art::Obj(k))) = st.pop() else { unreachable!() };
                            (w, k)
                        };
                        let mit_props = matches!(o, op::LOAD_MEMBER | op::STORE_MEMBER);
                        let (platz, a) = feld_von(prog, &mut klassen, k as usize, &name, mit_props)?;
                        match wert {
                            None => {
                                let lage = match a { Art::Obj(k2) => klassen[k2 as usize].code(), _ => (1, 0) };
                                let w = bau.feld_lesen(obj, platz, a, lage);
                                st.push((w, a));
                            }
                            Some((w, wa)) => {
                                let w = bau.wandeln(w, wa, a);
                                bau.feld_setzen(obj, platz, a, w);
                            }
                        }
                    }
                    op::LOAD_CONST if !an.modus_w && bereich.is_some() && ffi_konstante(f, ins.arg.as_usize()).is_some() => {
                        let k = ffi_konstante(f, ins.arg.as_usize()).unwrap();
                        let z = bau.b.ins().iconst(types::I64, &f.constants[k as usize] as *const Value as i64);
                        st.push((z, Art::S(k)));
                    }
                    op::LOAD_CONST => {
                        let w = match &f.constants[ins.arg.as_usize()] {
                            Value::Int(x) => (bau.b.ins().iconst(types::I64, *x), Art::I),
                            Value::Float(x) => (bau.b.ins().f64const(*x), Art::F),
                            Value::Bool(x) => (bau.b.ins().iconst(types::I64, *x as i64), Art::B),
                            // Text vor HALT (siehe Analyse): wird nie benutzt.
                            _ => (bau.b.ins().iconst(types::I64, 0), Art::N),
                        };
                        st.push(w);
                    }
                    op::LOAD_LOCAL => {
                        let s = s_arg;
                        let a = z.lokal[s].unwrap();
                        let v = bau.var(1, s, a);
                        st.push((bau.b.use_var(v), a));
                    }
                    op::LOAD_GLOBAL_SLOT if glob.art[ins.arg.as_usize()].is_none() => {
                        // Ein Feld: welches, sagt der Zustand dahinter.
                        let a = *an.vor[ip + 1].as_ref().unwrap().stapel.last().unwrap();
                        let Art::Feld(nr) = a else { unreachable!() };
                        st.push((bau.b.ins().iconst(types::I64, nr as i64), a));
                    }
                    op::LOAD_GLOBAL_SLOT => {
                        let g = ins.arg.as_usize();
                        let a = glob.art[g].unwrap();
                        let w = bau.global_lesen(g, a);
                        st.push((w, a));
                    }
                    op::STORE_GLOBAL_SLOT | op::ADD_STORE_GLOBAL_SLOT => {
                        let g = ins.arg.as_usize();
                        let (mut w, mut a) = st.pop().unwrap();
                        if ins.op == op::ADD_STORE_GLOBAL_SLOT {
                            let (x, xa) = st.pop().unwrap();
                            (w, a) = rechnen(&mut bau, op::ADD, x, xa, w, a);
                        }
                        let w = bau.wandeln(w, a, glob.art[g].unwrap());
                        bau.global_schreiben(g, w);
                    }
                    op::STORE_LOCAL | op::ADD_STORE_LOCAL => {
                        let s = s_arg;
                        let (mut w, mut a) = st.pop().unwrap();
                        if o == op::ADD_STORE_LOCAL {
                            let (x, xa) = st.pop().unwrap();
                            (w, a) = rechnen(&mut bau, op::ADD, x, xa, w, a);
                        }
                        let nach = match a {
                            Art::Feld(_) => a,
                            // Wie in der Analyse: ein Platz vom Typ einer
                            // Klasse hat die Familie dieser Klasse.
                            Art::Obj(_) => match an.typen[s].to_lowercase().as_str() {
                                "any" | "" => a,
                                t => familie_des_typs(prog, &mut klassen, t).map(Art::Obj).unwrap_or(a),
                            },
                            _ => art_von_typ(&an.typen[s]).unwrap_or(a),
                        };
                        let w = bau.wandeln(w, a, nach);
                        let v = bau.var(1, s, nach);
                        bau.b.def_var(v, w);
                    }
                    op::DECLARE_LOCAL => {
                        // Nur ein noch leerer Platz wird belegt (wie dispatch_selten).
                        let l = match &ins.arg { Arg::List(l) => l, _ => unreachable!() };
                        let s = l[0].as_usize();
                        if z.lokal[s].is_none() {
                            let w = match &l[2] {
                                Arg::Int(x) => Some((bau.b.ins().iconst(types::I64, *x), Art::I)),
                                Arg::Val(Value::Int(x)) => Some((bau.b.ins().iconst(types::I64, *x), Art::I)),
                                Arg::Val(Value::Float(x)) => Some((bau.b.ins().f64const(*x), Art::F)),
                                Arg::Val(Value::Bool(x)) => Some((bau.b.ins().iconst(types::I64, *x as i64), Art::B)),
                                _ => None,
                            };
                            if let Some((w, a)) = w { let v = bau.var(1, s, a); bau.b.def_var(v, w); }
                        }
                    }
                    op::DECLARE_GLOBAL_SLOT => {}   // Platz gibt es schon (siehe Bereich)
                    op::POP => { st.pop(); }
                    op::DUP => { let t = *st.last().unwrap(); st.push(t); }
                    op::POW if st.len() >= 2 && st[st.len() - 1].1 == Art::I && st[st.len() - 2].1 == Art::I => {
                        st.pop();
                        let (x, _) = st.pop().unwrap();
                        let n = fester_exponent(f, ip).expect("die Analyse prueft den Exponenten");
                        let mut w = bau.iconst(1);
                        for _ in 0..n {
                            let (r, u) = bau.b.ins().smul_overflow(w, x);
                            bau.aussteigen_wenn(u);
                            w = r;
                        }
                        st.push((w, Art::I));
                    }
                    op::ADD | op::SUB | op::MUL | op::DIV | op::MOD | op::INT_DIV | op::POW => {
                        let (y, ya) = st.pop().unwrap(); let (x, xa) = st.pop().unwrap();
                        st.push(rechnen(&mut bau, ins.op, x, xa, y, ya));
                    }
                    op::BAND | op::BOR | op::BXOR | op::SHL | op::SHR => {
                        let (y, _) = st.pop().unwrap(); let (x, _) = st.pop().unwrap();
                        let r = match ins.op {
                            op::BAND => bau.b.ins().band(x, y),
                            op::BOR => bau.b.ins().bor(x, y),
                            op::BXOR => bau.b.ins().bxor(x, y),
                            _ => {
                                // Schiebeweite ausserhalb 0..63: aussteigen, die VM meldet es
                                let weit = bau.b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, y, 63);
                                bau.aussteigen_wenn(weit);
                                if ins.op == op::SHL { bau.b.ins().ishl(x, y) } else { bau.b.ins().sshr(x, y) }
                            }
                        };
                        st.push((r, Art::I));
                    }
                    op::BNOT => {
                        let (x, _) = st.pop().unwrap();
                        st.push((bau.b.ins().bnot(x), Art::I));
                    }
                    op::NEG => {
                        let (x, a) = st.pop().unwrap();
                        if a == Art::I {
                            let min = bau.b.ins().icmp_imm_s(IntCC::Equal, x, i64::MIN);
                            bau.aussteigen_wenn(min);
                            st.push((bau.b.ins().ineg(x), Art::I));
                        } else {
                            st.push((bau.b.ins().fneg(x), Art::F));
                        }
                    }
                    op::LT | op::GT | op::LEQ | op::GEQ | op::EQ | op::NEQ => {
                        let (y, ya) = st.pop().unwrap(); let (x, xa) = st.pop().unwrap();
                        let c = vergleichen(&mut bau, ins.op, x, xa, y, ya);
                        st.push((bau.bool64(c), Art::B));
                    }
                    op::NOT if st.last().map_or(false, |(_, a)| *a == Art::W) => {
                        // Wie JUMP_IF: `w_wahr` nimmt den Wert vom Platz und
                        // sagt `truthy()` -- die VM rechnet `!v.truthy()`.
                        let z = bau.iconst(bau.w_slot(st.len() - 1));
                        st.pop();
                        let w = bau.w_ruf_w(W_WAHR, &[z]);
                        let n = bau.b.ins().bxor_imm_s(w, 1);
                        st.push((n, Art::B));
                    }
                    op::NOT => {
                        let (x, a) = st.pop().unwrap();
                        let w = bau.wahr(x, a);
                        let n = bau.b.ins().bxor_imm_s(w, 1);
                        st.push((bau.bool64(n), Art::B));
                    }
                    op::JUMP => {
                        ablegen(&mut bau, &st, &[ziel_z(ziel(&ins.arg))]);
                        bau.b.ins().jump(bloecke[&ziel(&ins.arg)], &[]);
                        offen = false;
                    }
                    op::JUMP_IF_FALSE | op::JUMP_IF_TRUE => {
                        let (x, a) = st.pop().unwrap();
                        let w = bau.wahr(x, a);
                        ablegen(&mut bau, &st, &[ziel_z(ziel(&ins.arg)), ziel_z(ip + 1)]);
                        let (z_ja, z_nein) = (bloecke[&ziel(&ins.arg)], bloecke[&(ip + 1)]);
                        if ins.op == op::JUMP_IF_TRUE {
                            bau.b.ins().brif(w, z_ja, &[], z_nein, &[]);
                        } else {
                            bau.b.ins().brif(w, z_nein, &[], z_ja, &[]);
                        }
                        offen = false;
                    }
                    op::CALL_USER => {
                        let (argc, idx) = match &ins.arg { Arg::Call(_, c, i) => (*c as usize, *i as usize), _ => unreachable!() };
                        let g = &prog.functions[idx];
                        let mut args = Vec::with_capacity(argc + 1);
                        args.push(bau.ctx);
                        let teil = st.split_off(st.len() - argc);
                        for (i, (w, a)) in teil.into_iter().enumerate() {
                            let p = art_von_typ(&g.local_types[i]).unwrap();
                            args.push(bau.wandeln(w, a, p));
                        }
                        let fref = modul.declare_func_in_func(ids[idx].unwrap(), bau.b.func);
                        let ruf = bau.b.ins().call(fref, &args);
                        let erg = bau.b.inst_results(ruf).first().copied();
                        // Gab der Gerufene auf, gibt auch dieser auf.
                        let fl = bau.b.ins().load(types::I64, MemFlagsData::trusted(), bau.ctx, 0);
                        bau.aussteigen_wenn(fl);
                        match erg {
                            Some(w) => st.push((w, art_von_typ(&g.return_type).unwrap())),
                            None => { let n = bau.b.ins().iconst(types::I64, 0); st.push((n, Art::N)); }
                        }
                    }
                    op::RETURN => {
                        let (w, a) = st.pop().unwrap();
                        let w = bau.wandeln(w, a, an.rueck.unwrap());
                        bau.abschluss();
                        bau.b.ins().return_(&[w]);
                        offen = false;
                    }
                    op::RETURN_VOID if an.rueck.is_none() => {
                        bau.abschluss();
                        bau.b.ins().return_(&[]);
                        offen = false;
                    }
                    // Eine FUNCTION ohne RETURN liefert in der VM NIL -- das
                    // rechnet die VM nach.
                    op::RETURN_VOID | op::HALT => {
                        bau.b.ins().jump(fehler, &[]);
                        offen = false;
                    }
                    op::FOR_NEXT => {
                        let t = for_teile(&ins.arg).unwrap();
                        let global = t[0] == 1;
                        let v = bau.var(1, t[1] as usize, Art::I);
                        let cur = if global { bau.global_lesen(t[1] as usize, Art::I) } else { bau.b.use_var(v) };
                        let mut ea = z.lokal[t[2] as usize].unwrap();
                        let en = if ea == Art::W {
                            // Die Grenze als Wert (Wertemodus): auf einen
                            // freien Platz kopieren und als Zahl lesen -- das
                            // Local selbst bleibt stehen. Keine Zahl: aussteigen.
                            let (von, frei) = (bau.iconst(t[2]), bau.iconst(bau.w_slot(st.len())));
                            bau.w_ruf(W_KOPIE, &[von, frei]);
                            let x = bau.w_ruf_w(W_ZAHL_F, &[frei]);
                            bau.fehler_pruefen();
                            ea = Art::F;
                            x
                        } else {
                            let e = bau.var(1, t[2] as usize, ea);
                            bau.b.use_var(e)
                        };
                        let schritt = if t[3] == 1 {
                            let s = bau.var(1, t[4] as usize, Art::I); bau.b.use_var(s)
                        } else {
                            match &f.constants[t[4] as usize] { Value::Int(x) => bau.b.ins().iconst(types::I64, *x), _ => unreachable!() }
                        };
                        let (next, ueber) = bau.b.ins().sadd_overflow(cur, schritt);
                        bau.aussteigen_wenn(ueber);
                        // Vor dem Schreiben: steigt der Vergleich aus (NaN als
                        // Grenze), fuehrt die VM den Befehl von vorn aus.
                        let raus = vergleichen(&mut bau, if t[5] == 1 { op::LT } else { op::GT }, next, Art::I, en, ea);
                        if global { bau.global_schreiben(t[1] as usize, next); } else { bau.b.def_var(v, next); }
                        ablegen(&mut bau, &st, &[ziel_z(ip + 1), ziel_z(t[6] as usize)]);
                        bau.b.ins().brif(raus, bloecke[&(ip + 1)], &[], bloecke[&(t[6] as usize)], &[]);
                        offen = false;
                    }
                    _ => return Err("unerwarteter Befehl".into()),
                }
                ip += 1;
                if !offen { break; }
                if ip >= code.len() || anfang[ip] {
                    // Weiter in den naechsten Block (oder ans Ende = NIL).
                    ablegen(&mut bau, &st, &[ziel_z(ip)]);
                    match bloecke.get(&ip) {
                        Some(b) if ip < code.len() || bereich.is_some() => { bau.b.ins().jump(*b, &[]); }
                        _ => {
                            if an.rueck.is_none() { bau.abschluss(); bau.b.ins().return_(&[]); }
                            else { bau.b.ins().jump(fehler, &[]); }
                        }
                    }
                    break;
                }
            }
        }
        // Bereich: an jedem Ausgang die Locals zurueck in den Speicher der VM
        // und die Stelle melden, an der sie weitermacht.
        if let Some(lz) = lok_zeiger {
            for &x in &an.ausgaenge {
                bau.b.switch_to_block(bloecke[&x]);
                bau.befoerdert_schreiben();
                let z = an.vor[x].as_ref().unwrap();
                for (i, a) in z.lokal.iter().enumerate() {
                    let Some(a) = a else { continue };
                    if matches!(a, Art::Feld(_) | Art::W) { continue; }
                    let v = bau.var(1, i, *a);
                    let w = bau.b.use_var(v);
                    bau.b.ins().store(MemFlagsData::trusted(), w, lz, (i * 8) as i32);
                }
                let x = bau.b.ins().iconst(types::I64, x as i64);
                bau.b.ins().return_(&[x]);
            }
        }
        // Ein erreichbares Ende ohne Befehl (Sprung hinter den letzten).
        if let Some(b) = bloecke.get(&code.len()).copied().filter(|_| bereich.is_none()) {
            bau.b.switch_to_block(b);
            if an.rueck.is_none() { bau.abschluss(); bau.b.ins().return_(&[]); }
            else { bau.b.ins().jump(fehler, &[]); }
        }

        // Der Ausstieg: Fehler melden, irgendeinen Wert liefern.
        bau.b.switch_to_block(fehler);
        let eins = bau.b.ins().iconst(types::I64, 1);
        bau.b.ins().store(MemFlagsData::trusted(), eins, bau.ctx, 0);
        if bereich.is_some() {
            let m = bau.b.ins().iconst(types::I64, -1);
            bau.b.ins().return_(&[m]);
        } else { match an.rueck {
            Some(Art::F) => { let z = bau.b.ins().f64const(0.0); bau.b.ins().return_(&[z]); }
            Some(_) => { let z = bau.b.ins().iconst(types::I64, 0); bau.b.ins().return_(&[z]); }
            None => { bau.b.ins().return_(&[]); }
        } }
        let zu_tief = bau.zu_tief;
        let aussteige = std::mem::take(&mut bau.aussteige);
        fb.seal_all_blocks();
        fb.finalize(tc);
        if zu_tief { return Err("mehr als 64 Werte auf dem Stapel".into()); }
        modul.define_function(id, &mut ctx).map_err(|e| format!("Cranelift: {:?}", e))?;
        modul.clear_context(&mut ctx);
        Ok(aussteige)
    }
}

/// + - * / MOD \ mit den Regeln der VM (`zahlen_addieren`, `nn_arith`,
/// `div`, `modulo`, `int_div`); jeder Fehlerfall ist ein Ausstieg.
/// Ein Befehl aus `zahl_befehl`, gerechnet wie builtins.rs. Die Art des
/// Ergebnisses sagt `zahl_befehl`; hier steht nur, WIE.
fn zahl_rechnen(bau: &mut Bauer, name: &str, args: &[(CWert, Art)]) -> (CWert, Art) {
    let arts: Vec<Art> = args.iter().map(|(_, a)| *a).collect();
    let art = zahl_befehl(name, &arts).unwrap();
    // `need_num`: eine Ganzzahl geht als Kommazahl hinein -- ausser bei
    // INT/FLOOR/CEIL/ROUND (bleibt, wie sie ist) und MIN/MAX/CLAMP (exakt).
    let f: Vec<CWert> = args.iter().map(|(w, a)| bau.als_f(*w, *a)).collect();
    let m1 = |bau: &mut Bauer, k: i64, x: CWert| -> CWert {
        let c = bau.iconst(k);
        let r = bau.b.ins().call(bau.h_mathe1, &[c, x]);
        bau.b.inst_results(r)[0]
    };
    let w = match name {
        "abs" if args[0].1 == Art::I => {
            let x = args[0].0;
            let min = bau.b.ins().icmp_imm_s(IntCC::Equal, x, i64::MIN);
            bau.aussteigen_wenn(min);
            bau.b.ins().iabs(x)
        }
        "abs" => bau.b.ins().fabs(f[0]),
        // INT, FLOOR, CEIL, ROUND: ausserhalb von -2^63 .. 2^63 (und bei NaN)
        // steigt der Maschinencode aus, und die VM meldet den Ueberlauf
        // (builtins::ganz_aus). Bis 2026.53 saettigten FLOOR/CEIL/ROUND hier
        // wie in der VM still auf i64::MAX.
        // Eine Ganzzahl bleibt, wie sie ist (wie builtins.rs, Bericht 3, C2).
        "int" | "floor" | "ceil" | "round" if args[0].1 == Art::I => args[0].0,
        "int" | "floor" | "ceil" | "round" => {
            let r = match name {
                "int" | "floor" => bau.b.ins().floor(f[0]),
                "ceil" => bau.b.ins().ceil(f[0]),
                // round_half_even == IEEE-Runden zur geraden Zahl (`nearest`).
                _ => bau.b.ins().nearest(f[0]),
            };
            let lo = bau.b.ins().f64const(-9_223_372_036_854_775_808.0);
            let hi = bau.b.ins().f64const(9_223_372_036_854_775_808.0);
            let u = bau.b.ins().fcmp(FloatCC::UnorderedOrLessThan, r, lo);   // auch NaN
            let o = bau.b.ins().fcmp(FloatCC::GreaterThanOrEqual, r, hi);
            let aus = bau.b.ins().bor(u, o);
            bau.aussteigen_wenn(aus);
            bau.b.ins().fcvt_to_sint_sat(types::I64, r)
        }
        "sgn" | "sign" => {
            let z = bau.b.ins().f64const(0.0);
            let pos = bau.b.ins().fcmp(FloatCC::GreaterThan, f[0], z);
            let neg = bau.b.ins().fcmp(FloatCC::LessThan, f[0], z);
            let p = bau.bool64(pos);
            let n = bau.bool64(neg);
            bau.b.ins().isub(p, n)
        }
        "flt" => f[0],
        "sqr" | "sqrt" => {
            let z = bau.b.ins().f64const(0.0);
            let neg = bau.b.ins().fcmp(FloatCC::LessThan, f[0], z);
            bau.aussteigen_wenn(neg);
            bau.b.ins().sqrt(f[0])
        }
        "sin" => m1(bau, 0, f[0]),
        "cos" => m1(bau, 1, f[0]),
        "tan" => m1(bau, 2, f[0]),
        "atan" => m1(bau, 3, f[0]),
        "exp" => m1(bau, 4, f[0]),
        "log" => {
            let z = bau.b.ins().f64const(0.0);
            let aus = bau.b.ins().fcmp(FloatCC::LessThanOrEqual, f[0], z);
            bau.aussteigen_wenn(aus);
            m1(bau, 5, f[0])
        }
        "asin" | "acos" => {
            let lo = bau.b.ins().f64const(-1.0);
            let hi = bau.b.ins().f64const(1.0);
            let u = bau.b.ins().fcmp(FloatCC::LessThan, f[0], lo);
            let o = bau.b.ins().fcmp(FloatCC::GreaterThan, f[0], hi);
            let aus = bau.b.ins().bor(u, o);
            bau.aussteigen_wenn(aus);
            m1(bau, if name == "asin" { 6 } else { 7 }, f[0])
        }
        "deg" => {
            let c = bau.b.ins().f64const(180.0);
            let pi = bau.b.ins().f64const(std::f64::consts::PI);
            let m = bau.b.ins().fmul(f[0], c);
            bau.b.ins().fdiv(m, pi)
        }
        "rad" => {
            let c = bau.b.ins().f64const(180.0);
            let pi = bau.b.ins().f64const(std::f64::consts::PI);
            let m = bau.b.ins().fmul(f[0], pi);
            bau.b.ins().fdiv(m, c)
        }
        "frac" => { let t = bau.b.ins().trunc(f[0]); bau.b.ins().fsub(f[0], t) }
        "atan2" | "hypot" => {
            let c = bau.iconst(if name == "atan2" { 0 } else { 1 });
            let r = bau.b.ins().call(bau.h_mathe2, &[c, f[0], f[1]]);
            bau.b.inst_results(r)[0]
        }
        "rgb" | "rgba" => {
            // Wie builtins.rs: jeder Anteil 0..255, sonst Fehler (dann steigt
            // der Code aus und die VM meldet ihn); Deckkraft 0 wird 1.
            let mut w = bau.iconst(0);
            for (i, (x, _)) in args.iter().enumerate() {
                let u = bau.b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, *x, 255);
                bau.aussteigen_wenn(u);
                let x = if name == "rgba" && i == 3 {
                    let null = bau.b.ins().icmp_imm_s(IntCC::Equal, *x, 0);
                    let eins = bau.iconst(1);
                    bau.b.ins().select(null, eins, *x)
                } else { *x };
                let schub = if name == "rgba" && i == 3 { 24 } else { 16 - 8 * i as i64 };
                let t = bau.b.ins().ishl_imm_s(x, schub);
                w = bau.b.ins().bor(w, t);
            }
            w
        }
        "lerp" => {
            let d = bau.b.ins().fsub(f[1], f[0]);
            let m = bau.b.ins().fmul(d, f[2]);
            bau.b.ins().fadd(f[0], m)
        }
        // Wie builtins.rs (`value::zahl_ordnung`): der erste gewinnt bei
        // Gleichstand, geliefert wird der WERT; lauter Ganzzahlen vergleichen
        // sich exakt (bis 2026.54 auch hier ueber f64, Bericht 3, C1).
        "min" | "max" if art == Art::I => {
            let cc = if name == "min" { IntCC::SignedLessThan } else { IntCC::SignedGreaterThan };
            let mut best = args[0].0;
            for i in 1..args.len() {
                let take = bau.b.ins().icmp(cc, args[i].0, best);
                best = bau.b.ins().select(take, args[i].0, best);
            }
            best
        }
        "min" | "max" => {
            let cc = if name == "min" { FloatCC::LessThan } else { FloatCC::GreaterThan };
            let (mut best, mut bf) = (args[0].0, f[0]);
            for i in 1..args.len() {
                let take = bau.b.ins().fcmp(cc, f[i], bf);
                best = bau.b.ins().select(take, args[i].0, best);
                bf = bau.b.ins().select(take, f[i], bf);
            }
            best
        }
        "clamp" if art == Art::I => {
            let u = bau.b.ins().icmp(IntCC::SignedLessThan, args[0].0, args[1].0);
            let o = bau.b.ins().icmp(IntCC::SignedGreaterThan, args[0].0, args[2].0);
            let r = bau.b.ins().select(o, args[2].0, args[0].0);
            bau.b.ins().select(u, args[1].0, r)
        }
        "clamp" => {
            let u = bau.b.ins().fcmp(FloatCC::LessThan, f[0], f[1]);
            let o = bau.b.ins().fcmp(FloatCC::GreaterThan, f[0], f[2]);
            let r = bau.b.ins().select(o, args[2].0, args[0].0);
            bau.b.ins().select(u, args[1].0, r)
        }
        _ => unreachable!(),
    };
    (w, art)
}

fn rechnen(bau: &mut Bauer, o: u16, x: CWert, xa: Art, y: CWert, ya: Art) -> (CWert, Art) {
    if xa == Art::I && ya == Art::I && o != op::DIV && o != op::POW {
        let r = match o {
            op::ADD => { let (r, u) = bau.b.ins().sadd_overflow(x, y); bau.aussteigen_wenn(u); r }
            op::SUB => { let (r, u) = bau.b.ins().ssub_overflow(x, y); bau.aussteigen_wenn(u); r }
            op::MUL => { let (r, u) = bau.b.ins().smul_overflow(x, y); bau.aussteigen_wenn(u); r }
            _ => {
                // MOD und \: durch 0 und MIN / -1 steigen aus.
                let null = bau.b.ins().icmp_imm_s(IntCC::Equal, y, 0);
                bau.aussteigen_wenn(null);
                let a = bau.b.ins().icmp_imm_s(IntCC::Equal, x, i64::MIN);
                let b = bau.b.ins().icmp_imm_s(IntCC::Equal, y, -1);
                let beide = bau.b.ins().band(a, b);
                bau.aussteigen_wenn(beide);
                if o == op::INT_DIV {
                    // abgerundet wie int_div in vm.rs: bleibt ein Rest und
                    // haben Geteiltes und Teiler verschiedene Vorzeichen, eins weniger
                    let q = bau.b.ins().sdiv(x, y);
                    let m = bau.b.ins().srem(x, y);
                    let nz = bau.b.ins().icmp_imm_s(IntCC::NotEqual, m, 0);
                    let xn = bau.b.ins().icmp_imm_s(IntCC::SignedLessThan, x, 0);
                    let yn = bau.b.ins().icmp_imm_s(IntCC::SignedLessThan, y, 0);
                    let versch = bau.b.ins().bxor(xn, yn);
                    let korr = bau.b.ins().band(nz, versch);
                    let q1 = bau.b.ins().iadd_imm_s(q, -1);
                    bau.b.ins().select(korr, q1, q)
                } else {
                    // Vorzeichen folgt dem Teiler (wie Python): -17 MOD 5 = 3.
                    let m = bau.b.ins().srem(x, y);
                    let nz = bau.b.ins().icmp_imm_s(IntCC::NotEqual, m, 0);
                    let mn = bau.b.ins().icmp_imm_s(IntCC::SignedLessThan, m, 0);
                    let yn = bau.b.ins().icmp_imm_s(IntCC::SignedLessThan, y, 0);
                    let versch = bau.b.ins().bxor(mn, yn);
                    let korr = bau.b.ins().band(nz, versch);
                    let my = bau.b.ins().iadd(m, y);
                    bau.b.ins().select(korr, my, m)
                }
            }
        };
        return (r, Art::I);
    }
    let fx = bau.als_f(x, xa);
    let fy = bau.als_f(y, ya);
    let r = match o {
        op::ADD => bau.b.ins().fadd(fx, fy),
        op::SUB => bau.b.ins().fsub(fx, fy),
        op::MUL => bau.b.ins().fmul(fx, fy),
        op::POW => {
            let c = bau.iconst(2);
            let r = bau.b.ins().call(bau.h_mathe2, &[c, fx, fy]);
            bau.b.inst_results(r)[0]
        }
        op::DIV | op::MOD => {
            let z = bau.b.ins().f64const(0.0);
            let null = bau.b.ins().fcmp(FloatCC::Equal, fy, z);
            bau.aussteigen_wenn(null);
            let q = bau.b.ins().fdiv(fx, fy);
            if o == op::DIV { q } else {
                let fl = bau.b.ins().floor(q);
                let p = bau.b.ins().fmul(fy, fl);
                bau.b.ins().fsub(fx, p)
            }
        }
        _ => unreachable!("\\ nur mit zwei INTEGER"),
    };
    (r, Art::F)
}

/// Vergleiche wie `dispatch`/`cmp`/`value_eq`: zwei INTEGER direkt, sonst
/// als Kommazahlen; `<` & Co. mit NaN sind in der VM ein Fehler (Ausstieg),
/// `=` mit NaN ist FALSE.
fn vergleichen(bau: &mut Bauer, o: u16, x: CWert, xa: Art, y: CWert, ya: Art) -> CWert {
    if (xa == Art::I && ya == Art::I) || (xa == Art::B && ya == Art::B) {
        let cc = match o {
            op::LT => IntCC::SignedLessThan, op::GT => IntCC::SignedGreaterThan,
            op::LEQ => IntCC::SignedLessThanOrEqual, op::GEQ => IntCC::SignedGreaterThanOrEqual,
            op::EQ => IntCC::Equal, _ => IntCC::NotEqual,
        };
        return bau.b.ins().icmp(cc, x, y);
    }
    let fx = bau.als_f(x, xa);
    let fy = bau.als_f(y, ya);
    match o {
        op::EQ => bau.b.ins().fcmp(FloatCC::Equal, fx, fy),
        op::NEQ => bau.b.ins().fcmp(FloatCC::NotEqual, fx, fy),
        _ => {
            let nan = bau.b.ins().fcmp(FloatCC::Unordered, fx, fy);
            bau.aussteigen_wenn(nan);
            let cc = match o {
                op::LT => FloatCC::LessThan, op::GT => FloatCC::GreaterThan,
                op::LEQ => FloatCC::LessThanOrEqual, _ => FloatCC::GreaterThanOrEqual,
            };
            bau.b.ins().fcmp(cc, fx, fy)
        }
    }
}

/// Einstieg fuer die VM: (Kontext, Argumente als u64, Platz fuer das Ergebnis).
fn trampolin(modul: &mut JITModule, fctx: &mut FunctionBuilderContext, ziel_id: FuncId,
             params: &[Art], rueck: Option<Art>, nr: u32) -> Result<FuncId, String> {
    let ptr = modul.target_config().pointer_type();
    let mut sig = modul.make_signature();
    for _ in 0..3 { sig.params.push(AbiParam::new(ptr)); }
    let id = modul.declare_function(&format!("einstieg_{}", nr), Linkage::Local, &sig)
        .map_err(|e| format!("{:?}", e))?;
    let tc = modul.target_config();
    let mut ctx = modul.make_context();
    ctx.func.signature = sig;
    ctx.func.name = UserFuncName::user(1, id.as_u32());
    {
        let mut fb = FunctionBuilder::new(&mut ctx.func, fctx);
        let b = fb.create_block();
        fb.append_block_params_for_function_params(b);
        fb.switch_to_block(b);
        let p = fb.block_params(b).to_vec();
        let mut args = vec![p[0]];
        for (i, a) in params.iter().enumerate() {
            args.push(fb.ins().load(cl_typ(*a), MemFlagsData::trusted(), p[1], (i * 8) as i32));
        }
        let fref = modul.declare_func_in_func(ziel_id, fb.func);
        let ruf = fb.ins().call(fref, &args);
        if rueck.is_some() {
            let w = fb.inst_results(ruf)[0];
            fb.ins().store(MemFlagsData::trusted(), w, p[2], 0);
        }
        fb.ins().return_(&[]);
        fb.seal_all_blocks();
        fb.finalize(tc);
    }
    modul.define_function(id, &mut ctx).map_err(|e| format!("Cranelift: {:?}", e))?;
    modul.clear_context(&mut ctx);
    Ok(id)
}

impl Jit {
    /// Uebersetzt jede Funktion des Programms, die rein ist (siehe oben).
    pub fn neu(prog: &Program) -> Result<Jit, String> {
        let builder = JITBuilder::with_flags(&[("opt_level", "speed")], default_libcall_names())
            .map_err(|e| format!("Cranelift: {:?}", e))?;
        let mut builder = builder;
        builder.symbol("dh_global_holen", global_holen as *const u8);
        builder.symbol("dh_feld_lesen_i", feld_lesen_i as *const u8);
        builder.symbol("dh_feld_lesen_f", feld_lesen_f as *const u8);
        builder.symbol("dh_feld_setzen_i", feld_setzen_i as *const u8);
        builder.symbol("dh_feld_setzen_f", feld_setzen_f as *const u8);
        builder.symbol("dh_element_i", element_i as *const u8);
        builder.symbol("dh_element_f", element_f as *const u8);
        builder.symbol("dh_gfeld_lesen", gfeld_lesen as *const u8);
        builder.symbol("dh_journal_schluss", journal_schluss as *const u8);
        builder.symbol("dh_mathe1", mathe1 as *const u8);
        builder.symbol("dh_mathe2", mathe2 as *const u8);
        builder.symbol("dh_ffi_zahlen", ffi_zahlen as *const u8);
        builder.symbol("dh_obj_lage", obj_lage as *const u8);
        let w_namen: [(&str, *const u8); 23] = [
            ("dh_w_konst", w_konst as *const u8), ("dh_w_kopie", w_kopie as *const u8),
            ("dh_w_frei", w_frei as *const u8), ("dh_w_ablegen_i", w_ablegen_i as *const u8),
            ("dh_w_ablegen_f", w_ablegen_f as *const u8), ("dh_w_zahl_i", w_zahl_i as *const u8),
            ("dh_w_zahl_f", w_zahl_f as *const u8), ("dh_w_speichern", w_speichern as *const u8),
            ("dh_w_op", w_op as *const u8), ("dh_w_wahr", w_wahr as *const u8),
            ("dh_w_builtin_i", w_builtin_i as *const u8), ("dh_w_builtin_f", w_builtin_f as *const u8),
            ("dh_w_index", w_index as *const u8), ("dh_w_setzen", w_setzen as *const u8),
            ("dh_w_methode", w_methode as *const u8), ("dh_w_drucken", w_drucken as *const u8),
            ("dh_w_funktion", w_funktion as *const u8),
            ("dh_w_auspacken", w_auspacken as *const u8), ("dh_w_tupel", w_tupel as *const u8),
            ("dh_w_mlesen", w_mitglied_lesen as *const u8), ("dh_w_msetzen", w_mitglied_setzen as *const u8),
            ("dh_w_add_setzen", w_add_setzen as *const u8), ("dh_w_add_msetzen", w_add_mitglied_setzen as *const u8),
        ];
        for (n, f) in w_namen { builder.symbol(n, f); }
        let mut modul = JITModule::new(builder);
        let glob = globale_lesen(prog);
        let (an, _) = auswahl(prog, &glob);
        let ptr = modul.target_config().pointer_type();
        let mut hsig = modul.make_signature();
        hsig.params.push(AbiParam::new(ptr));
        hsig.params.push(AbiParam::new(types::I64));
        let holen_id = modul.declare_function("dh_global_holen", Linkage::Import, &hsig)
            .map_err(|e| format!("{:?}", e))?;
        // Die Helfer fuer Objekte und Werte (siehe `feld_lesen_i` usw.).
        let sig_h = |params: &[Type], rueck: Option<Type>| {
            let mut sg = modul.make_signature();
            for t in params { sg.params.push(AbiParam::new(*t)); }
            if let Some(r) = rueck { sg.returns.push(AbiParam::new(r)); }
            sg
        };
        let i = types::I64;
        let s_lesen_i = sig_h(&[ptr, i, i, i, i], Some(i));
        let s_lesen_f = sig_h(&[ptr, i, i], Some(types::F64));
        let s_setzen_i = sig_h(&[ptr, i, i, i, i], None);
        let s_setzen_f = sig_h(&[ptr, i, i, types::F64], None);
        let s_element_i = sig_h(&[ptr, i, i, i], Some(i));
        let s_element_f = sig_h(&[ptr, i], Some(types::F64));
        let s_gfeld = sig_h(&[ptr, i, i, i, i, i, i], Some(i));
        let s_journal = sig_h(&[ptr], None);
        let s_mathe1 = sig_h(&[i, types::F64], Some(types::F64));
        let s_mathe2 = sig_h(&[i, types::F64, types::F64], Some(types::F64));
        let s_ffi = sig_h(&[i, ptr, i, ptr], Some(i));
        let s_lage = sig_h(&[i], Some(i));
        let f64t = types::F64;
        let w_sigs: Vec<(&str, cranelift_codegen::ir::Signature)> = [
            ("dh_w_konst", vec![ptr, i, i], None),
            ("dh_w_kopie", vec![ptr, i, i], None),
            ("dh_w_frei", vec![ptr, i], None),
            ("dh_w_ablegen_i", vec![ptr, i, i, i], None),
            ("dh_w_ablegen_f", vec![ptr, f64t, i], None),
            ("dh_w_zahl_i", vec![ptr, i, i], Some(i)),
            ("dh_w_zahl_f", vec![ptr, i], Some(f64t)),
            ("dh_w_speichern", vec![ptr, i, i, i, i], None),
            ("dh_w_op", vec![ptr, i, i, i, i, i], Some(i)),
            ("dh_w_wahr", vec![ptr, i], Some(i)),
            ("dh_w_builtin_i", vec![ptr, i, i, i, i], Some(i)),
            ("dh_w_builtin_f", vec![ptr, i, i, i], Some(f64t)),
            ("dh_w_index", vec![ptr, i, i], None),
            ("dh_w_setzen", vec![ptr, i, i], None),
            ("dh_w_methode", vec![ptr, i, i, i], None),
            ("dh_w_drucken", vec![ptr, i, i, i], None),
            ("dh_w_funktion", vec![ptr, i, i, i], None),
            ("dh_w_auspacken", vec![ptr, i, i], None),
            ("dh_w_tupel", vec![ptr, i, i], None),
            ("dh_w_mlesen", vec![ptr, i, i, i], None),
            ("dh_w_msetzen", vec![ptr, i, i, i], None),
            ("dh_w_add_setzen", vec![ptr, i, i], None),
            ("dh_w_add_msetzen", vec![ptr, i, i, i], None),
        ].into_iter().map(|(n, pa, r): (&str, Vec<Type>, Option<Type>)| (n, sig_h(&pa, r))).collect();
        let mut dekl = |name: &str, sg: &cranelift_codegen::ir::Signature| modul.declare_function(name, Linkage::Import, sg)
            .map_err(|e| format!("{:?}", e));
        let mut w_ids = [holen_id; 23];
        for (j, (n, sg)) in w_sigs.iter().enumerate() { w_ids[j] = dekl(n, sg)?; }
        let hilfe = Hilfe {
            holen: holen_id,
            lesen_i: dekl("dh_feld_lesen_i", &s_lesen_i)?,
            lesen_f: dekl("dh_feld_lesen_f", &s_lesen_f)?,
            setzen_i: dekl("dh_feld_setzen_i", &s_setzen_i)?,
            setzen_f: dekl("dh_feld_setzen_f", &s_setzen_f)?,
            element_i: dekl("dh_element_i", &s_element_i)?,
            element_f: dekl("dh_element_f", &s_element_f)?,
            gfeld: dekl("dh_gfeld_lesen", &s_gfeld)?,
            journal_schluss: dekl("dh_journal_schluss", &s_journal)?,
            mathe1: dekl("dh_mathe1", &s_mathe1)?,
            mathe2: dekl("dh_mathe2", &s_mathe2)?,
            ffi: dekl("dh_ffi_zahlen", &s_ffi)?,
            lage: dekl("dh_obj_lage", &s_lage)?,
            w: w_ids,
        };
        // Beruehrte Plaetze je Funktion samt allen, die sie ruft.
        let mut ber: Vec<Vec<usize>> = an.iter().map(|a| a.as_ref().map_or(Vec::new(), |a| a.beruehrt.clone())).collect();
        loop {
            let mut neu = false;
            for i in 0..an.len() {
                let Some(a) = &an[i] else { continue };
                for &g in &a.gerufen {
                    for p in ber[g].clone() {
                        if !ber[i].contains(&p) { ber[i].push(p); neu = true; }
                    }
                }
            }
            if !neu { break; }
        }
        let mut schreibt: Vec<bool> = an.iter().map(|a| a.as_ref().map_or(false, |a| !a.geschrieben.is_empty())).collect();
        loop {
            let mut neu = false;
            for i in 0..an.len() {
                let Some(a) = &an[i] else { continue };
                if !schreibt[i] && a.gerufen.iter().any(|&g| schreibt[g]) { schreibt[i] = true; neu = true; }
            }
            if !neu { break; }
        }
        let mut ids: Vec<Option<FuncId>> = vec![None; an.len()];
        for (i, a) in an.iter().enumerate() {
            if let Some(a) = a {
                let sig = signatur(&modul, &a.params, a.rueck);
                ids[i] = Some(modul.declare_function(&format!("dh_{}", i), Linkage::Local, &sig)
                    .map_err(|e| format!("{:?}", e))?);
            }
        }
        let mut fctx = FunctionBuilderContext::new();
        let alle = alle_funktionen(prog, &glob);
        let mut einstiege: Vec<Option<FuncId>> = vec![None; an.len()];
        for (i, a) in an.iter().enumerate() {
            if let (Some(a), Some(id)) = (a, ids[i]) {
                let bef: Vec<usize> = a.beruehrt.iter().copied()
                    .filter(|p| !a.gerufen.iter().any(|&g| ber[g].contains(p))).collect();
                erzeugen(&mut modul, prog, &glob, alle[i].0, a, &ids, &hilfe, &mut fctx, id, None, &bef, false)
                    .map_err(|e| format!("{}: {}", alle[i].2, e))?;
                einstiege[i] = Some(trampolin(&mut modul, &mut fctx, id, &a.params, a.rueck, i as u32)?);
            }
        }
        modul.finalize_definitions().map_err(|e| format!("Cranelift: {:?}", e))?;
        let mut fns = Vec::with_capacity(an.len());
        for (i, a) in an.into_iter().enumerate() {
            fns.push(match (a, einstiege[i]) {
                (Some(a), Some(eid)) => {
                    let p = modul.get_finalized_function(eid);
                    Some(Uebersetzt {
                        einstieg: unsafe { std::mem::transmute::<*const u8, Einstieg>(p) },
                        params: a.params,
                        rueck: a.rueck,
                        fehlschlaege: std::cell::Cell::new(0),
                        beruehrt: std::mem::take(&mut ber[i]),
                        schreibt_globale: schreibt[i],
                    })
                }
                _ => None,
            });
        }
        let arten = glob.art.iter().map(|a| match a { Some(Art::I) => 1, Some(Art::F) => 2, Some(Art::B) => 3, _ => 0 }).collect();
        let n = prog.n_globals;
        let mtab: HashMap<(usize, usize), usize> = glob.tafel.iter().enumerate()
            .map(|(j, e)| ((e.lage as usize, e.func as usize), prog.functions.len() + j)).collect();
        Ok(Jit { modul: RefCell::new(modul), fctx: RefCell::new(fctx), ids, hilfe, glob,
                 schleifen: RefCell::new(Vec::new()),
                 zahl_schleifen: std::cell::Cell::new(0), zahl_laeufe: std::cell::Cell::new(0),
                 zahl_aussteige: std::cell::Cell::new(0),
                 bilanz: crate::umgebung::schalter("DHRT_JIT_STATS"),
                 zahl_neu: std::cell::Cell::new(0),
                 vm_runden: RefCell::new(Vec::new()),
                 meldung: RefCell::new(None),
                 fns, arten, mtab,
                 schatten: std::cell::UnsafeCell::new(vec![0; n]),
                 marken: std::cell::UnsafeCell::new(vec![0; n]) })
    }

    /// Eine Runde einer Schleife, die in der VM bleibt (nur mit Bilanz).
    pub fn vm_runde(&self, marke: &std::cell::Cell<u32>) {
        if !self.bilanz { return; }
        let adr = marke as *const std::cell::Cell<u32> as usize;
        if let Some(e) = self.vm_runden.borrow_mut().iter_mut().find(|(a, _, _)| *a == adr) { e.2 += 1; }
    }

    /// Ruft Funktion `idx` mit den Argumenten vom Stapel der VM. `None`, wenn
    /// sie nicht uebersetzt ist, ein Argument nicht genau passt (die VM
    /// wandelt oder meldet) oder der Maschinencode aufgab -- dann rechnet die
    /// VM den Aufruf selbst.
    /// Die VM steht an einem Ruecksprung (`ruecksprung`) zum Kopf `kopf` einer
    /// Schleife. Beim ersten Mal wird der Bereich fuer die Arten uebersetzt,
    /// die die Locals JETZT haben; danach laeuft er, wenn sie wieder passen.
    /// `Some(stelle)`: die Schleife lief im Maschinencode bis zu einem
    /// Ausgang, die Locals und Globals sind nachgetragen. `None`: die VM
    /// macht am Kopf weiter wie immer (auch, wenn der Maschinencode aufgab --
    /// dann ist nichts geschehen).
    /// Ist ein Bereich an einem Befehl ausgestiegen, der gescheitert ist?
    /// Dann gibt die VM diese Meldung an seiner Stelle aus.
    pub fn meldung_nehmen(&self) -> Option<String> { self.meldung.borrow_mut().take() }

    pub fn schleife(&self, vm: *mut crate::vm::Vm<'_>, prog: &Program, f: &Func, ruecksprung: usize, kopf: usize, locals: &mut [Value],
                    stapel: &mut Vec<Value>, selbst: Option<&Value>, tiefe: u32, grenze: u32,
                    slots: &[Option<Rc<RefCell<Slot>>>]) -> Option<usize> {
        let marke = &f.code[ruecksprung].schleife;
        if marke.get() == 0 {
            match self.schleife_bauen(prog, f, kopf, locals, selbst, slots) {
                Ok(nr) => marke.set(nr as u32 + 2),
                Err(e) => {
                    // Mit DHRT_JIT_STATS: warum eine Schleife in der VM bleibt.
                    if self.bilanz {
                        let wo = format!("Stelle {} in {}", kopf, if f.name.is_empty() { "(Hauptprogramm)" } else { &f.name });
                        eprintln!("{}", crate::meldung::t(&format!("jit: Schleife an {} bleibt in der VM: {}", wo, e)));
                        // Die Runden zaehlt die VM (`vm_runde`) -- eine
                        // Startschleife mit drei Runden wiegt nicht wie die
                        // Hauptschleife.
                        let mut r = self.vm_runden.borrow_mut();
                        let adr = marke as *const std::cell::Cell<u32> as usize;
                        if !r.iter().any(|(a, _, _)| *a == adr) { r.push((adr, format!("{}: {}", wo, e), 0)); }
                    }
                    marke.set(1);
                    return None;
                }
            }
        }
        let nr = marke.get();
        if nr < 2 { return None; }
        let nr = (nr - 2) as usize;
        let s: Rc<Schleife> = match self.schleifen.borrow().get(nr) { Some(s) => s.clone(), None => return None };
        if s.kopf != kopf || s.fehlschlaege.get() >= MAX_FEHLSCHLAEGE { return None; }
        // Gibt der Bereich bei fast jeder Runde an die VM ab (eine Rechnung
        // mit VEC2 in jeder Runde), kostet jedes Ein- und Aussteigen mehr, als
        // die eine Runde Maschinencode spart -- dann bleibt die Schleife in
        // der VM. Gemessen 2026-11-20: `z = z * 0.5 + c` zwei Millionen Mal,
        // 0.88 s mit, 0.13 s ohne Maschinencode.
        if s.vergeblich() {
            if self.bilanz {
                eprintln!("{}", crate::meldung::t(&format!("jit: Schleife an Stelle {} in {} bleibt in der VM: {} Ausstiege mitten drin bei {} eigenen Runden",
                          kopf, if f.name.is_empty() || f.name == "__main__" { "(Hauptprogramm)" } else { &f.name },
                          s.ausstiege.get(), s.runden_selbst.get())));
            }
            marke.set(1);
            return None;
        }
        // Erreicht er eine Bibliothek und sind inzwischen Rueckrufe vergeben,
        // bleibt die Schleife fortan in der VM (neu bauen hiesse hier: bei
        // jedem Ruecksprung neu uebersetzen, falls der Bau es nicht ablehnt).
        if s.ffi_gerufen && crate::ffi::rueckrufe_vergeben() {
            marke.set(1);
            return None;
        }
        // Hat eine der Globalen, die beim Bauen fehlten, jetzt einen Platz, wird
        // beim naechsten Ruecksprung neu gebaut -- dann ohne den festen Ausgang.
        if s.fehlende.iter().any(|&g| slots.get(g).map_or(false, |x| x.is_some())) {
            marke.set(0);
            self.zahl_neu.set(self.zahl_neu.get() + 1);
            return None;
        }
        // Passen die Arten der Locals noch zu denen, fuer die gebaut wurde?
        // Hinter den echten Locals kommen die globalen Plaetze, die der
        // Bereich wie Locals fuehrt (`dyn_glob`).
        if locals.len() != s.n_lokal { return None; }
        let mut dyn_werte: Vec<Value> = Vec::with_capacity(s.dyn_glob.len());
        for &g in &s.dyn_glob { dyn_werte.push(slots.get(g)?.as_ref()?.borrow().value.clone()); }
        let mut lok = vec![0u64; s.start.len()];
        for (i, a) in s.start.iter().enumerate() {
            let Some(a) = a else { continue };
            let v = if i < s.n_lokal { &locals[i] } else { &dyn_werte[i - s.n_lokal] };
            lok[i] = match (a, v) {
                (Art::I, Value::Int(x)) => *x as u64,
                (Art::F, Value::Float(x)) => x.to_bits(),
                (Art::B, Value::Bool(b)) => *b as u64,
                (Art::Feld(_), _) => 0,   // geprueft mit den Feldern unten
                (Art::Obj(k), Value::Instance(rc)) if s.klassen[*k as usize].passt(Rc::as_ptr(&rc.borrow().layout))
                    => Rc::as_ptr(rc) as u64,
                // Ein Local ohne Typ fuehrt der Wertemodus auch mit einer Zahl
                // als Wert (siehe `wertebereich`).
                (Art::W, Value::Int(_) | Value::Float(_) | Value::Bool(_))
                    if s.any_w && matches!(s.typen.get(i).map(|t| t.as_str()), Some("" | "any")) => 0,
                (Art::W, Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Nil) => return None,
                (Art::W, _) => 0,
                _ => return None,
            };
        }
        let selbst_zeiger = match s.selbst {
            None => 0,
            Some(k) => match selbst {
                Some(Value::Instance(rc)) if s.klassen[k as usize].passt(Rc::as_ptr(&rc.borrow().layout)) => Rc::as_ptr(rc) as u64,
                _ => return None,
            },
        };
        // Die Felder: holen, pruefen (Art und Dimensionen wie beim Bauen) und
        // beschreiben. `werte` haelt sie am Leben, solange der Bereich laeuft;
        // dort aendert niemand ihre Groesse, also bleiben die Zeiger gueltig.
        let mut werte: Vec<Value> = Vec::with_capacity(s.felder.len());
        let mut besch: Vec<u64> = Vec::new();
        for fi in &s.felder {
            let v = match fi.quelle {
                Quelle::Lokal(i) => locals.get(i)?.clone(),
                Quelle::Global(g) => slots.get(g)?.as_ref()?.borrow().value.clone(),
            };
            if !feld_passt(&v, fi) { return None; }
            match &v {
                Value::Array(a) => {
                    let mut ab = a.borrow_mut();
                    let zeiger = match &mut ab.cells {
                        crate::value::Cells::Int(x) => x.as_mut_ptr() as u64,
                        crate::value::Cells::Float(x) => x.as_mut_ptr() as u64,
                        crate::value::Cells::Val(x) => x.as_ptr() as u64,
                    };
                    besch.push(zeiger);
                    for &d in &ab.dims { besch.push(d as u64); }
                    for &st in &ab.strides { besch.push(st as u64); }
                    if fi.unten { for k in 0..ab.dims.len() { besch.push(ab.unten_von(k) as u64); } }
                }
                Value::Tuple(t) => { besch.push(t.as_ptr() as u64); besch.push(t.len() as u64); besch.push(1); }
                _ => return None,
            }
            werte.push(v);
        }
        let mut st_puffer = [0u64; MAX_STAPEL];
        let schatten = unsafe { &mut *self.schatten.get() };
        let marken = unsafe { &mut *self.marken.get() };
        if marken.len() < slots.len() { return None; }
        // Wertemodus: die Werte wandern aus der VM in die Werteplaetze (nicht
        // kopiert -- sonst hielten zwei einen Text, und `s = s + x` haengte nie
        // an Ort und Stelle an). Zurueck an jedem Ausgang, und auch beim
        // Aufgeben vor dem ersten Befehl.
        let mut bereich_journal: Vec<(u64, u64, Value)> = Vec::new();
        let mut arena: Vec<Value> = Vec::new();
        if s.modus_w {
            arena = vec![Value::Nil; s.start.len() + MAX_STAPEL];
            for (i, a) in s.start.iter().enumerate() {
                if *a != Some(Art::W) { continue; }
                arena[i] = if i < s.n_lokal { nimm(&mut locals[i]) } else {
                    let v = nimm(&mut slots[s.dyn_glob[i - s.n_lokal]].as_ref()?.borrow_mut().value);
                    v
                };
            }
        }
        let mut k = Kontext {
            fehler: 0, tiefe: tiefe as u64, grenze: grenze as u64,
            schatten: schatten.as_mut_ptr(), marken: marken.as_mut_ptr(),
            slots: slots.as_ptr(), n_slots: slots.len() as u64, arten: self.arten.as_ptr(),
            stapel: st_puffer.as_mut_ptr(), felder: besch.as_ptr(), selbst: selbst_zeiger,
            werte: arena.as_mut_ptr(),
            vm: vm as *mut crate::vm::Vm<'static>, meldung: None, journal: std::ptr::null_mut(),
            journal_bereich: &mut bereich_journal, runden: 0,
        };
        let aus = unsafe { (s.einstieg)(&mut k, lok.as_mut_ptr()) };
        if aus <= -2 { *self.meldung.borrow_mut() = k.meldung.take(); }
        // >= 0: an einem Ausgang; <= -2: mitten drin ausgestiegen -- beides
        // ist ein gueltiger Stand der VM. -1: aufgegeben, nichts geschehen.
        let ok = (k.fehler == 0 && aus >= 0) || aus <= -2;
        for &g in &s.beruehrt {
            if ok && marken[g] == 2 {
                if let Some(sl) = slots.get(g).and_then(|x| x.as_ref()) {
                    let bits = schatten[g];
                    sl.borrow_mut().value = match self.arten[g] {
                        1 => Value::Int(bits as i64),
                        2 => Value::Float(f64::from_bits(bits)),
                        _ => Value::Bool(bits != 0),
                    };
                }
            }
            marken[g] = 0;
        }
        if !ok {
            // Aufgegeben, nichts geschehen: die Werte gehen zurueck.
            for (i, a) in s.start.iter().enumerate() {
                if *a != Some(Art::W) { continue; }
                let v = nimm(&mut arena[i]);
                if i < s.n_lokal { locals[i] = v; }
                else if let Some(Some(sl)) = slots.get(s.dyn_glob[i - s.n_lokal]) { sl.borrow_mut().value = v; }
            }
            s.fehlschlaege.set(s.fehlschlaege.get() + 1);
            return None;
        }
        let n_gesamt = s.start.len();
        let arena_z: *mut Value = arena.as_mut_ptr();
        // Ein Wert aus Platz i der Werteplaetze (nur Wertemodus).
        let aus_arena = |i: usize| unsafe { nimm(&mut *arena_z.add(i)) };
        let wert = |a: &Art, bits: u64| match a {
            Art::I => Value::Int(bits as i64),
            Art::F => Value::Float(f64::from_bits(bits)),
            Art::B => Value::Bool(bits != 0),
            Art::Feld(nr) => werte[*nr as usize].clone(),
            Art::N => Value::Nil,
            // Die Signatur-Konstante: der Zeiger zeigt auf sie selbst.
            Art::S(_) => unsafe { (*(bits as *const Value)).clone() },
            // Ein Objekt, das die VM noch haelt (in einem Local, einem
            // globalen Platz oder einem Feld): noch ein Verweis darauf.
            Art::Obj(_) => unsafe {
                let p = bits as *const RefCell<crate::value::Instance>;
                Rc::increment_strong_count(p);
                Value::Instance(Rc::from_raw(p))
            },
            Art::W => Value::Nil,   // kommt aus den Werteplaetzen, siehe unten
        };
        // Zurueck in die VM: ein echtes Local oder ein globaler Platz.
        let n_lokal = s.n_lokal;
        let dyn_glob = s.dyn_glob.clone();
        let ablegen = |i: usize, v: Value, locals: &mut [Value]| {
            if i < n_lokal { locals[i] = v; }
            else if let Some(Some(sl)) = slots.get(dyn_glob[i - n_lokal]) { sl.borrow_mut().value = v; }
        };
        if aus <= -2 {
            // Mitten drin ausgestiegen: die VM fuehrt den Befehl an `stelle`
            // selbst aus -- mit genau dem Stand davor.
            let a = s.aussteige.get((-2 - aus) as usize)?;
            for (i, art) in a.lokal.iter().enumerate() {
                let Some(art) = art else { continue };
                let v = if *art == Art::W { aus_arena(i) } else { wert(art, lok[i]) };
                ablegen(i, v, locals);
            }
            for (d, art) in a.stapel.iter().enumerate() {
                stapel.push(if *art == Art::W { aus_arena(n_gesamt + d) } else { wert(art, st_puffer[d]) });
            }
            self.zahl_aussteige.set(self.zahl_aussteige.get() + 1);
            s.ausstiege.set(s.ausstiege.get() + 1);
            s.runden_selbst.set(s.runden_selbst.get() + k.runden);
            return Some(a.stelle);
        }
        let aus = aus as usize;
        let (_, arten) = s.ausgaenge.iter().find(|(x, _)| *x == aus)?;
        self.zahl_laeufe.set(self.zahl_laeufe.get() + 1);
        for (i, a) in arten.iter().enumerate() {
            let Some(a) = a else { continue };
            let v = if *a == Art::W { aus_arena(i) } else { wert(a, lok[i]) };
            ablegen(i, v, locals);
        }
        Some(aus)
    }

    fn schleife_bauen(&self, prog: &Program, f: &Func, kopf: usize, locals: &[Value], selbst: Option<&Value>,
                      slots: &[Option<Rc<RefCell<Slot>>>]) -> Result<usize, String> {
        let code = &f.code;
        // Das Ende: der letzte Ruecksprung auf diesen Kopf.
        let mut bis = None;
        for (i, ins) in code.iter().enumerate().skip(kopf) {
            let t = match ins.op {
                op::JUMP | op::JUMP_IF_FALSE | op::JUMP_IF_TRUE => ziel(&ins.arg),
                op::FOR_NEXT => for_teile(&ins.arg).map_or(usize::MAX, |t| t[6] as usize),
                _ => continue,
            };
            if t == kopf { bis = Some(i); }
        }
        let bis = bis.ok_or("kein Ruecksprung")?;
        // Nur der Kopf darf von aussen angesprungen werden.
        for (i, ins) in code.iter().enumerate() {
            if i >= kopf && i <= bis { continue; }
            let t = match ins.op {
                op::JUMP | op::JUMP_IF_FALSE | op::JUMP_IF_TRUE | op::TRY_BEGIN => ziel(&ins.arg),
                op::FOR_NEXT => for_teile(&ins.arg).map_or(usize::MAX, |t| t[6] as usize),
                _ => continue,
            };
            if t > kopf && t <= bis { return Err("Sprung mitten in die Schleife".into()); }
        }
        let mut felder: Vec<FeldInfo> = Vec::new();
        let mut klassen: Vec<Klasse> = Vec::new();
        let mut lokal: Vec<Option<Art>> = Vec::with_capacity(locals.len());
        for (i, v) in locals.iter().enumerate() {
            lokal.push(match feld_beschreiben(prog, v, &mut klassen) {
                Some((elem, dims, tupel, unten)) => {
                    felder.push(FeldInfo { quelle: Quelle::Lokal(i), elem, dims, tupel, unten });
                    Some(Art::Feld((felder.len() - 1) as u16))
                }
                None => wert_art(v, &mut klassen),
            });
        }
        let globale_da = slots.iter().map(|x| x.is_some()).collect();
        let glob_felder: Vec<Option<(Elem, u8, bool, bool)>> = slots.iter()
            .map(|x| x.as_ref().and_then(|sl| feld_beschreiben(prog, &sl.borrow().value, &mut klassen))).collect();
        // Globale Plaetze ohne festen Zahlentyp (ein Objekt, eine Zahl in
        // einer Variable ohne Typ wie der Laufvariable von FOR EACH, oder noch
        // NIL) fuehrt der Bereich wie Locals: ihre Art folgt dem, was
        // hineinkommt.
        let mut dyn_glob: Vec<usize> = Vec::new();
        let mut lok_typen: Vec<String> = f.local_types.clone();
        let mut benutzt_selbst = false;
        for ins in &code[kopf..=bis] {
            match ins.op {
                op::LOAD_SELF | op::LOAD_FIELD | op::STORE_FIELD => benutzt_selbst = true,
                op::LOAD_GLOBAL_SLOT | op::STORE_GLOBAL_SLOT | op::ADD_STORE_GLOBAL_SLOT => {
                    let g = ins.arg.as_usize();
                    if self.glob.art.get(g).copied().flatten().is_some() || dyn_glob.contains(&g) { continue; }
                    if glob_felder.get(g).copied().flatten().is_some() { continue; }
                    let Some(Some(sl)) = slots.get(g) else { continue };
                    let v = sl.borrow().value.clone();
                    if !matches!(v, Value::Instance(_) | Value::Nil | Value::Int(_) | Value::Float(_) | Value::Bool(_)) { continue; }
                    dyn_glob.push(g);
                    lok_typen.push(self.glob.typ.get(g).cloned().unwrap_or_default());
                    lokal.push(wert_art(&v, &mut klassen));
                }
                _ => {}
            }
        }
        let selbst_k = match selbst {
            Some(Value::Instance(rc)) if benutzt_selbst => {
                let b = rc.borrow();
                Some(klasse_nr(&mut klassen, Rc::as_ptr(&b.layout), &b.class_name))
            }
            _ => None,
        };
        // Ein Local vom Typ einer Klasse hat deren Familie, wie nach jedem
        // Speichern (STORE_LOCAL) -- sonst passten die Arten am Schleifenkopf
        // nicht zusammen, sobald die Schleife ein Objekt hineinlegt.
        for (i, a) in lokal.iter_mut().enumerate() {
            let Some(Art::Obj(k)) = *a else { continue };
            let t = lok_typen.get(i).map(|t| t.to_lowercase()).unwrap_or_default();
            if matches!(t.as_str(), "" | "any") { continue; }
            if let Some(fam) = familie_des_typs(prog, &mut klassen, &t) {
                let l = klassen[k as usize].lage;
                if klassen[fam as usize].passt(l) { *a = Some(Art::Obj(fam)); }
            }
        }
        let start = Zustand { stapel: Vec::new(), lokal };
        let bereich = Bereich { von: kopf, bis, start, globale_da, felder, glob_felder,
                                klassen, selbst: selbst_k, dyn_glob, lok_typen, modus_w: false, vm_fns: Vec::new(), any_w: false };
        let vm_ruf = |an: &Analyse| an.gerufen.iter().any(|&g| self.ids.get(g).copied().flatten().is_none());
        let getypt = match analysieren(prog, &self.glob, f, Some(&bereich), None) {
            // Ruft er eine Funktion, die in der VM bleibt, geht das nur im
            // Wertemodus (ueber `w_funktion`, M4 Schritt 15).
            Ok(an) if vm_ruf(&an) => Err("ruft eine Funktion, die in der VM bleibt".to_string()),
            anders => anders,
        };
        let an = match getypt {
            Ok(an) => an,
            Err(e) => {
                // Zweiter Versuch im Wertemodus: Texte, MAPs, eingebaute
                // Befehle -- alles, was keine Zahl ist, als Wert.
                let w = self.wertebereich(f, kopf, bis, locals, slots, false);
                let an = match analysieren(prog, &self.glob, f, Some(&w), None) {
                    Ok(an) => an,
                    Err(e2) => {
                        // Dritter Versuch: Locals ohne Typ als Wert -- teurer
                        // je Runde, darum erst hier (M4 Schritt 19).
                        let w2 = self.wertebereich(f, kopf, bis, locals, slots, true);
                        match analysieren(prog, &self.glob, f, Some(&w2), None) {
                            Ok(an) => an,
                            Err(_) => return Err(format!("{}; mit Werten: {}", e, e2)),
                        }
                    }
                };
                // Mitglieder von Werten in einer INNEREN Schleife: die innere
                // liefe fuer sich getypt ueber Objektzeiger, hier ginge jeder
                // Zugriff ueber einen Helfer -- dann bleibt die aeussere in
                // der VM (M4 Schritt 19, gemessen an tools/tempo/teilchen.dh).
                if let Some((kk, bb)) = innere_schleife_mit(f, kopf, bis, &an.w_mitglieder) {
                    return Err(format!("mit Werten: Mitglieder in der inneren Schleife {}..{}", kk, bb));
                }
                an
            }
        };
        if an.gerufen.iter().any(|&g| self.ids.get(g).copied().flatten().is_none()) {
            return Err("ruft eine Funktion, die in der VM bleibt".into());
        }
        // Mitten drin aussteigen geht nur, wenn kein Gerufener globale Plaetze
        // schreibt: dessen halbe Arbeit laege sonst schon im Schatten, und die
        // VM riefe ihn noch einmal. Ohne das darf der Bereich keine Felder
        // schreiben -- aufgeben hiesse dann, die VM wiederholt Geschriebenes.
        let mitten = an.gerufen.iter().all(|&g| self.fns.get(g).and_then(|u| u.as_ref()).map_or(false, |u| !u.schreibt_globale));
        if (an.schreibt_felder || an.modus_w) && !mitten {
            return Err("schreibt in ein Feld (oder rechnet mit Werten) und ruft eine Funktion, die globale Variablen schreibt".into());
        }
        let mut beruehrt = an.beruehrt.clone();
        for &g in &an.gerufen {
            if let Some(Some(u)) = self.fns.get(g) {
                for &p in &u.beruehrt { if !beruehrt.contains(&p) { beruehrt.push(p); } }
            }
        }
        let mut modul = self.modul.borrow_mut();
        let mut fctx = self.fctx.borrow_mut();
        let nr = self.schleifen.borrow().len();
        let sig = bereich_signatur(&modul);
        let id = modul.declare_function(&format!("schleife_{}", nr), Linkage::Local, &sig)
            .map_err(|e| format!("{:?}", e))?;
        let bef: Vec<usize> = an.beruehrt.iter().copied()
            .filter(|p| !an.gerufen.iter().any(|&g| self.fns.get(g).and_then(|u| u.as_ref()).map_or(true, |u| u.beruehrt.contains(p)))).collect();
        let aussteige = erzeugen(&mut modul, prog, &self.glob, f, &an, &self.ids, &self.hilfe, &mut fctx, id, Some((kopf, bis)), &bef, mitten)?;
        modul.finalize_definitions().map_err(|e| format!("Cranelift: {:?}", e))?;
        let p = modul.get_finalized_function(id);
        let ausgaenge = an.ausgaenge.iter().map(|&x| (x, an.vor[x].as_ref().unwrap().lokal.clone())).collect();
        self.schleifen.borrow_mut().push(Rc::new(Schleife {
            fehlende: an.fehlende.clone(),
            einstieg: unsafe { std::mem::transmute::<*const u8, unsafe extern "C" fn(*mut Kontext, *mut u64) -> i64>(p) },
            kopf,
            // Der Zustand am Kopf aus der Analyse, die gilt (im Wertemodus
            // ist es nicht der des ersten Versuchs).
            start: an.vor[kopf].as_ref().map_or_else(Vec::new, |z| z.lokal.clone()),
            ausgaenge,
            beruehrt,
            fehlschlaege: std::cell::Cell::new(0),
            ausstiege: std::cell::Cell::new(0),
            runden_selbst: std::cell::Cell::new(0),
            felder: an.felder.clone(),
            aussteige,
            klassen: an.klassen.clone(),
            selbst: an.selbst,
            dyn_glob: an.dyn_glob.clone(),
            n_lokal: f.local_types.len(),
            modus_w: an.modus_w,
            any_w: an.any_w,
            typen: an.typen,
            ffi_gerufen: erreicht_ffi(prog, f, kopf, bis),
        }));
        self.zahl_schleifen.set(self.zahl_schleifen.get() + 1);
        Ok(nr)
    }

    /// Der Bereich im Wertemodus: Zahlen bleiben Zahlen, alles andere (ausser
    /// NIL) ist ein Wert; jeder globale Platz ohne festen Zahlentyp, den die
    /// Schleife benutzt, wird wie ein Local gefuehrt.
    fn wertebereich(&self, f: &Func, kopf: usize, bis: usize, locals: &[Value],
                    slots: &[Option<Rc<RefCell<Slot>>>], any_w: bool) -> Bereich {
        let art = |v: &Value| match v {
            Value::Nil => None,
            Value::Int(_) => Some(Art::I),
            Value::Float(_) => Some(Art::F),
            Value::Bool(_) => Some(Art::B),
            _ => Some(Art::W),
        };
        let mut lokal: Vec<Option<Art>> = locals.iter().map(art).collect();
        // Ein Local ohne Typ (`any`, etwa die verborgene Grenze einer FOR-
        // Schleife) haelt im Wertemodus nach jeder Zuweisung eines Werts `W`
        // -- beim Eintritt als Zahl gefuehrt, trafen sich am Ruecksprung
        // zwei Arten. Darum gleich als Wert (M4 Schritt 18).
        for (i, a) in lokal.iter_mut().enumerate() {
            if any_w && matches!(f.local_types.get(i).map(|t| t.as_str()), Some("" | "any")) && matches!(a, Some(Art::I | Art::F | Art::B)) {
                *a = Some(Art::W);
            }
        }
        let mut dyn_glob: Vec<usize> = Vec::new();
        let mut lok_typen: Vec<String> = f.local_types.clone();
        for ins in &f.code[kopf..=bis] {
            if !matches!(ins.op, op::LOAD_GLOBAL_SLOT | op::STORE_GLOBAL_SLOT | op::ADD_STORE_GLOBAL_SLOT) { continue; }
            let g = ins.arg.as_usize();
            if self.glob.art.get(g).copied().flatten().is_some() || dyn_glob.contains(&g) { continue; }
            let Some(Some(sl)) = slots.get(g) else { continue };
            dyn_glob.push(g);
            lok_typen.push(self.glob.typ.get(g).cloned().unwrap_or_default());
            lokal.push(art(&sl.borrow().value));
        }
        Bereich {
            von: kopf, bis,
            start: Zustand { stapel: Vec::new(), lokal },
            globale_da: slots.iter().map(|x| x.is_some()).collect(),
            felder: Vec::new(),
            glob_felder: vec![None; slots.len()],
            klassen: Vec::new(),
            selbst: None,
            dyn_glob,
            lok_typen,
            modus_w: true,
            vm_fns: (0..self.ids.len()).map(|i| self.ids[i].is_none()).collect(),
            any_w,
        }
    }

    pub fn rufen(&self, idx: usize, args: &[Value], tiefe: u32, grenze: u32,
                 slots: &[Option<Rc<RefCell<Slot>>>]) -> Option<Value> {
        self.rufen_mit(idx, 0, args, tiefe, grenze, slots)
    }

    /// Eine Methode als Maschinencode (M4 Schritt 7b): nur, wenn sie fuer
    /// GENAU die Klasse des Objekts uebersetzt ist (`lage`) -- eine
    /// Unterklasse hat eine eigene Fassung oder bleibt in der VM.
    pub fn methode(&self, lage: *const crate::value::Layout, m: *const Func, obj: *const RefCell<crate::value::Instance>,
                   args: &[Value], tiefe: u32, grenze: u32, slots: &[Option<Rc<RefCell<Slot>>>]) -> Option<Value> {
        let idx = *self.mtab.get(&(lage as usize, m as usize))?;
        self.rufen_mit(idx, obj as u64, args, tiefe, grenze, slots)
    }

    fn rufen_mit(&self, idx: usize, selbst: u64, args: &[Value], tiefe: u32, grenze: u32,
                 slots: &[Option<Rc<RefCell<Slot>>>]) -> Option<Value> {
        let u = self.fns.get(idx)?.as_ref()?;
        if u.fehlschlaege.get() >= MAX_FEHLSCHLAEGE || args.len() != u.params.len() { return None; }
        let mut roh = [0u64; 16];
        for (i, (p, v)) in u.params.iter().zip(args).enumerate() {
            roh[i] = match (p, v) {
                (Art::I, Value::Int(x)) => *x as u64,
                (Art::F, Value::Float(x)) => x.to_bits(),
                (Art::F, Value::Int(x)) => (*x as f64).to_bits(),
                (Art::B, Value::Bool(b)) => *b as u64,
                _ => return None,
            };
        }
        // Schatten und Marken gehoeren dem Jit; waehrend des Aufrufs benutzt
        // sie nur der Maschinencode, und der ruft nichts zurueck in die VM.
        let schatten = unsafe { &mut *self.schatten.get() };
        let marken = unsafe { &mut *self.marken.get() };
        if marken.len() < slots.len() { return None; }
        let mut k = Kontext {
            fehler: 0, tiefe: tiefe as u64, grenze: grenze as u64,
            schatten: schatten.as_mut_ptr(), marken: marken.as_mut_ptr(),
            slots: slots.as_ptr(), n_slots: slots.len() as u64, arten: self.arten.as_ptr(),
            stapel: std::ptr::null_mut(), felder: std::ptr::null(), selbst, werte: std::ptr::null_mut(),
            vm: std::ptr::null_mut(), meldung: None, journal: std::ptr::null_mut(), journal_bereich: std::ptr::null_mut(), runden: 0,
        };
        let mut journal: Vec<(u64, u64, Value)> = Vec::new();
        k.journal = &mut journal;
        let mut erg = 0u64;
        unsafe { (u.einstieg)(&mut k, roh.as_ptr(), &mut erg) };
        let ok = k.fehler == 0;
        if !ok { journal_zurueck(&mut journal); }
        // Nur ohne Fehler kommen die geaenderten Plaetze in die VM; die
        // Marken werden in jedem Fall wieder frei.
        for &g in &u.beruehrt {
            if ok && marken[g] == 2 {
                if let Some(sl) = slots.get(g).and_then(|s| s.as_ref()) {
                    let bits = schatten[g];
                    sl.borrow_mut().value = match self.arten[g] {
                        1 => Value::Int(bits as i64),
                        2 => Value::Float(f64::from_bits(bits)),
                        _ => Value::Bool(bits != 0),
                    };
                }
            }
            marken[g] = 0;
        }
        if !ok {
            u.fehlschlaege.set(u.fehlschlaege.get() + 1);
            return None;
        }
        Some(match u.rueck {
            Some(Art::I) => Value::Int(erg as i64),
            Some(Art::F) => Value::Float(f64::from_bits(erg)),
            Some(Art::B) => Value::Bool(erg != 0),
            _ => Value::Nil,
        })
    }

}

/// `DHRT_JIT_STATS=1`: am Ende auf stderr, wie viele Schleifen uebersetzt
/// wurden und wie oft sie liefen -- fuer Pruefungen, die sehen wollen, DASS
/// der Maschinencode lief.
impl Drop for Jit {
    fn drop(&mut self) {
        if crate::umgebung::schalter("DHRT_JIT_STATS") {
            let f = self.fns.iter().filter(|f| f.is_some()).count();
            eprintln!("{}", crate::meldung::t(&format!("jit: {} Funktionen, {} Schleifen, {} Schleifenlaeufe",
                      f, self.zahl_schleifen.get(), self.zahl_laeufe.get())));
            if self.zahl_aussteige.get() > 0 {
                eprintln!("{}", crate::meldung::t(&format!("jit: {} mal mitten in einer Schleife ausgestiegen", self.zahl_aussteige.get())));
            }
            if self.zahl_neu.get() > 0 {
                eprintln!("{}", crate::meldung::t(&format!("jit: {} mal neu gebaut, weil eine globale Variable dazukam", self.zahl_neu.get())));
            }
            let mut r: Vec<(usize, String, u64)> = self.vm_runden.borrow().clone();
            r.sort_by(|a, b| b.2.cmp(&a.2));
            for (_, wo, n) in r.iter().filter(|e| e.2 > 0).take(10) {
                eprintln!("{}", crate::meldung::t(&format!("jit: {} Runden in der VM -- {}", n, wo)));
            }
        }
    }
}

#[cfg(test)]
mod modul_tests {
    /// Ein Befehl eines eigenen Moduls, der Drachenhauch-Code ruft (FUNCREF
    /// in der Signatur), darf nicht in einen Maschinencode-Bereich -- der
    /// Rueckruf saehe sonst die Globalen, die der Bereich gerade haelt. Ein
    /// Drachenhauch-Programm loest das heute nicht aus (eine Funktion mit
    /// FUNCREF-Wert bleibt ganz in der VM); die Sicherung ist trotzdem da.
    #[test]
    fn befehl_eines_moduls_mit_rueckruf_bleibt_draussen() {
        crate::nachgeladen::pruefmodul_mit_rueckruf();
        assert!(!super::befehl_im_bereich(34, "pruefrueckruf_each"));
        assert!(super::befehl_im_bereich(34, "pruefrueckruf_get"));
    }

    /// Schnittstelle 3: ein Befehl, der eine GEHALTENE Funktion ruft, hat
    /// keinen FUNCREF-Parameter (`GTK_ITERATE()`); er steht in der Tafel
    /// `ruft_code!` des Moduls und bleibt ebenso draussen.
    #[test]
    fn befehl_aus_ruft_code_bleibt_draussen() {
        crate::nachgeladen::pruefmodul_mit_gehaltener_funktion();
        assert!(!super::befehl_im_bereich(34, "pruefhalt_fire"));
        assert!(super::befehl_im_bereich(34, "pruefhalt_nocode"));
    }
}
