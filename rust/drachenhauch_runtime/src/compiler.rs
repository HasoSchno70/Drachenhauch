//! Compiler AST -> Bytecode (`.dhc`-JSON) -- Stufe 3 der Front-End-Portierung.
//!
//! **Stufe 3a:** main-only Konsolen-Programme (Skalar-Globals, Arithmetik/
//! Vergleich/Logik/Bitwise/Unär, PRINT, Builtin-Calls, IF/WHILE/BREAK/
//! CONTINUE, CONST). Emittiert die *generischen* Opcodes (kein Constant-
//! Folding, keine Inline-Caches -- die `_NN`-Spezialisierungen des frueheren
//! Python-Compilers wurden aus der VM entfernt). Verifiziert per
//! Pruefsammlungen (tests/pruef/); die historische Output-Paritaet gegen den
//! geloeschten Python-Tree-Walker ist Geschichte (Stufe B).
//!
//! Nicht unterstuetzte Konstrukte liefern `Err("Stufe 3x: ...")` -- die
//! Stufen-Labels stammen aus der inkrementellen Portierung (3a..3e, alle
//! fertig) und dienen nur noch als Fehler-Kontext.

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::ast::{CaseMatch, CaseVal, NumV, Node};
use crate::typen::Typ;

// Opcodes (Teilmenge; Werte aus bytecode.py / model::op).
mod oc {
    pub const LOAD_CONST: i64 = 1;
    pub const POP: i64 = 2;
    pub const DUP: i64 = 3;
    pub const LOAD_NAME: i64 = 10;
    pub const STORE_NAME: i64 = 11;
    pub const DECLARE_NAME: i64 = 12;
    pub const DECLARE_CONST: i64 = 13;
    pub const LOAD_LOCAL: i64 = 14;
    pub const STORE_LOCAL: i64 = 15;
    pub const DECLARE_LOCAL: i64 = 16;
    pub const ADD: i64 = 20;
    pub const SUB: i64 = 21;
    pub const MUL: i64 = 22;
    pub const DIV: i64 = 23;
    pub const MOD: i64 = 24;
    pub const POW: i64 = 25;
    pub const NEG: i64 = 26;
    pub const INT_DIV: i64 = 27;
    pub const EQ: i64 = 30;
    pub const NEQ: i64 = 31;
    pub const LT: i64 = 32;
    pub const GT: i64 = 33;
    pub const LEQ: i64 = 34;
    pub const GEQ: i64 = 35;
    pub const NOT: i64 = 36;
    pub const JUMP: i64 = 40;
    pub const JUMP_IF_FALSE: i64 = 41;
    pub const JUMP_IF_TRUE: i64 = 42;
    pub const CALL_USER: i64 = 50;
    pub const CALL_BUILTIN: i64 = 51;
    pub const CALL_METHOD: i64 = 52;
    pub const LOAD_FUNCREF: i64 = 53;
    pub const CALL_VALUE: i64 = 54;
    pub const RETURN: i64 = 60;
    pub const RETURN_VOID: i64 = 61;
    pub const BAND: i64 = 62;
    pub const BOR: i64 = 63;
    pub const BXOR: i64 = 64;
    pub const SHL: i64 = 65;
    pub const SHR: i64 = 66;
    pub const BNOT: i64 = 67;
    pub const IN_OP: i64 = 56;
    pub const BUILD_TUPLE: i64 = 68;
    pub const UNPACK_TUPLE: i64 = 69;
    pub const BUILD_TUPLE_DYN: i64 = 57;
    pub const SLICE: i64 = 55;
    pub const TRY_BEGIN: i64 = 95;
    pub const TRY_END: i64 = 96;
    pub const THROW: i64 = 97;
    pub const YIELD_VALUE: i64 = 115;
    pub const PRINT: i64 = 70;
    pub const INPUT_NAME: i64 = 71;
    pub const INPUT_LOCAL: i64 = 72;
    pub const PUSH_DATA: i64 = 75;
    pub const RESET_DATA_PTR: i64 = 76;
    pub const LOAD_INDEX: i64 = 90;
    pub const STORE_INDEX: i64 = 91;
    pub const DECLARE_ARRAY_NAME: i64 = 92;
    pub const DECLARE_ARRAY_LOCAL: i64 = 93;
    pub const DECLARE_STRUCT_LOCAL: i64 = 87;
    pub const NEW_INSTANCE: i64 = 80;
    pub const LOAD_FIELD: i64 = 81;
    pub const STORE_FIELD: i64 = 82;
    pub const LOAD_MEMBER: i64 = 83;
    pub const STORE_MEMBER: i64 = 84;
    pub const DECLARE_STRUCT_NAME: i64 = 86;
    pub const LOAD_SELF: i64 = 88;
    pub const FOR_NEXT: i64 = 116;
    pub const LOAD_GLOBAL_SLOT: i64 = 111;
    pub const STORE_GLOBAL_SLOT: i64 = 112;
    pub const DECLARE_GLOBAL_SLOT: i64 = 113;
    pub const DECLARE_GLOBAL_CONST_SLOT: i64 = 114;
    pub const BUILD_ARRAY: i64 = 117;
    /// FINALLY (WP F): wirft den Fehler weiter, der oben auf dem Stack liegt.
    /// Der Fehler-Zweig eines FINALLY braucht KEINEN eigenen Handler-Opcode --
    /// er benutzt denselben TRY_BEGIN/TRY_END wie CATCH, nur mit anderem Ziel.
    pub const FIN_END: i64 = 118;
    /// `SUPER.Methode(...)` (WP G): wie CALL_METHOD, aber die Suche beginnt
    /// bei einer FEST eingebauten Klasse (der Elternklasse der Stelle im
    /// Quelltext) statt bei der Klasse des Objekts -- sonst fände sie wieder
    /// die ueberschreibende Methode und riefe sich selbst.
    pub const CALL_SUPER: i64 = 119;
    /// `x = x + e` (und `x += e`) fuer einen lokalen bzw. globalen Platz: wie
    /// ADD + STORE, haengt aber an eine Zeichenkette AN ORT UND STELLE an, wenn
    /// der Platz sie noch als einziger haelt (sonst waere Anhaengen in einer
    /// Schleife quadratisch). Siehe `Vm::addieren_und_speichern`.
    pub const ADD_STORE_LOCAL: i64 = 120;
    pub const ADD_STORE_GLOBAL_SLOT: i64 = 121;
    /// Nach DECLARE_ARRAY_NAME / DECLARE_NAME / DECLARE_STRUCT_NAME: den eben
    /// unter dem Namen angelegten Eintrag auch in den globalen Platz haengen
    /// (dasselbe Objekt). Danach laufen alle Zugriffe ueber den Platz.
    pub const BIND_GLOBAL_SLOT: i64 = 122;
    /// Nur mit `DHRT_CHECK_TYPES=1`: prueft, ob der Wert oben auf dem Stapel
    /// den Typ hat, den `typ_von` ihm zuschreibt (Arg = Konstante mit der
    /// Angabe). Der Wert bleibt liegen.
    pub const TYP_PRUEFEN: i64 = 123;
    pub const CALL_METHOD_BYREF: i64 = 124;
    /// `x = x + e` fuer ein Feld (`text` bzw. `Self.text` in einer Methode,
    /// `obj.text`) und ein Element (`a[i]`, `m["k"]`): wie ADD + STORE_*, haengt
    /// aber an Ort und Stelle an, wenn der Platz den geladenen Text noch haelt
    /// (siehe `vm::an_ort_anhaengen`). Stapel wie bei ADD + STORE_*: ...,
    /// [Objekt bzw. Behaelter, Indizes,] links, rechts.
    pub const ADD_STORE_FIELD: i64 = 125;
    pub const ADD_STORE_MEMBER: i64 = 126;
    pub const ADD_STORE_INDEX: i64 = 127;
    /// BYREF-Argument aus einer Variablen, die waehrend des Aufrufs niemand
    /// sieht: der Wert wandert in den Aufgerufenen, statt geteilt zu werden
    /// (sonst kopiert sein erstes Anhaengen den ganzen Text). Das Zurueck-
    /// schreiben danach fuellt den Platz wieder. Siehe `byref_leihen`.
    pub const LEIHE_LOCAL: i64 = 128;
    pub const LEIHE_GLOBAL_SLOT: i64 = 129;
    pub const HALT: i64 = 99;
}

/// Ein offener TRY-Block waehrend des Uebersetzens (WP F).
///
/// Wer den Block vorzeitig verlaesst (`RETURN`, `BREAK`, `CONTINUE`), muss
/// genau das hier abarbeiten: erst die Handler entfernen, dann den
/// FINALLY-Block ausfuehren -- und das fuer jedes umschliessende TRY, von
/// innen nach aussen. Ohne diese Buchfuehrung liefe ein `RETURN` mitten im
/// TRY am FINALLY vorbei, und genau dafuer schreibt man es hin.
struct TryRahmen {
    /// Wie viele Handler dieses TRY auf den Stapel gelegt hat (1 oder 2).
    handler: usize,
    /// Der FINALLY-Block; leer, wenn es keinen gibt.
    finally_block: Vec<Node>,
}

/// Eine CONST in einem Unterprogramm (`Ctx::konst_plaetze`).
#[derive(Clone)]
struct KonstPlatz {
    /// Ihr Wert, wenn er beim Uebersetzen feststeht.
    wert: Option<crate::value::Value>,
    /// Darf `falten` ihn einsetzen? Nicht, wenn zwei Zweige sie anlegen.
    einsetzen: bool,
    /// Der feste Wert je Zeile, in der sie angelegt wird.
    je_zeile: HashMap<u32, Option<crate::value::Value>>,
}

/// Die CONST eines Rumpfs, vor dem Uebersetzen gesammelt.
#[derive(Default)]
struct KonstRumpf {
    /// Namen, die an mehr als einer Stelle angelegt werden (zwei Zweige eines
    /// IF): ihr Wert wird nie eingesetzt.
    mehrfach: std::collections::HashSet<String>,
    /// (Name, Zeile der ersten, Zeile der zweiten): die erste gilt an der
    /// Stelle der zweiten noch, die ueberschriebe sie also.
    doppelt: Vec<(String, u32, u32)>,
}

/// Konstanter Wert im Pool -- wird wie `serialize._enc` kodiert.
#[derive(Clone)]
enum CVal {
    Nil, Bool(bool), Int(i64), Float(f64), Str(String),
    /// Tupel-Literal (z.B. der `()`-Default fuer `DIM x AS TUPLE`).
    Tuple(Vec<CVal>),
    /// ENUM-/STATIC-CONST-Namespace im const-Pool (-> {"ns": {...}}).
    Ns { name: String, members: Vec<(String, CVal)> },
}

fn enc(c: &CVal) -> Value {
    match c {
        CVal::Nil => Value::Null,
        CVal::Bool(b) => json!({ "b": b }),
        CVal::Int(i) => json!(i),
        CVal::Float(f) => json!({ "f": f }),
        CVal::Str(s) => json!(s),
        CVal::Tuple(items) => Value::Array(items.iter().map(enc).collect()),
        CVal::Ns { name, members } => {
            let mut m = Map::new();
            for (k, v) in members { m.insert(k.clone(), enc(v)); }
            json!({ "ns": { "name": name, "members": Value::Object(m) } })
        }
    }
}

fn type_default(t: &str) -> CVal {
    match t {
        "integer" => CVal::Int(0),
        "float" => CVal::Float(0.0),
        "string" => CVal::Str(String::new()),
        "boolean" => CVal::Bool(false),
        "tuple" => CVal::Tuple(vec![]),
        // image/sound/file/sprite_atlas/funcref/coroutine + Klassen/externe Typen
        _ => CVal::Nil,
    }
}

type CR = Result<(), String>;

struct Ctx {
    code: Vec<(i64, Value)>,
    // Parallel zu `code`: Quell-Zeile pro Instruktion (Stufe B). `emit()` schreibt
    // die aktuelle `cur_line` mit -> ergibt das `lines[]`-Array (Profiler/Debugger/
    // Laufzeitfehler). 0 = unbekannt.
    lines: Vec<u32>,
    cur_line: u32,
    consts: Vec<Value>,
    /// Index in `consts` je Konstante (ihr JSON-Text) -- `add_const` suchte
    /// vorher die ganze Liste linear ab, bei grossen Funktionen quadratisch.
    const_index: HashMap<String, i64>,
    // Jeder Eintrag: (Patch-IPs, Tiefe von `try_stack` bei Schleifen-Eintritt).
    // BREAK/CONTINUE muessen jedes dazwischenliegende TRY abraeumen -- seine
    // Handler entfernen UND seinen FINALLY-Block ausfuehren.
    break_patches: Vec<(Vec<usize>, usize)>,
    continue_patches: Vec<(Vec<usize>, usize)>,
    /// Die gerade offenen TRY-Bloecke, von aussen nach innen (WP F).
    try_stack: Vec<TryRahmen>,
    /// Wie viele TRY-Anweisungen die Stelle umschliessen -- samt CATCH- und
    /// FINALLY-Zweig, anders als `try_stack` (nur der geschuetzte Teil). Ein
    /// Fehler kann dort in dieser Funktion aufgefangen werden; `byref_leihen`
    /// leiht dann nicht.
    try_gesamt: usize,
    local_slots: HashMap<String, usize>,
    local_types: Vec<String>,
    local_defaults: Vec<CVal>,
    /// Die Plaetze, die eine CONST dieses Unterprogramms haelt. Nach PLATZ
    /// und nicht nach Name: die Laufvariable einer Comprehension verdeckt eine
    /// CONST gleichen Namens und hat einen eigenen Platz.
    konst_plaetze: HashMap<usize, KonstPlatz>,
    /// Was `konstanten_im_rumpf` ueber die CONST dieses Rumpfs weiss.
    konst_rumpf: KonstRumpf,
    /// Je DIM-Name (klein) der zuerst deklarierte Typ + seine Zeile. Nur fuer
    /// die Warnung bei einer zweiten Deklaration mit ANDEREM Typ -- ein
    /// eigener Ctx je Funktion, also stimmt der Geltungsbereich von selbst.
    dim_types: HashMap<String, (String, u32)>,
    /// Je DIM-Name (klein) die Kette der Anweisungen, IN denen das erste DIM
    /// steht (ohne das DIM selbst). Ein zweites DIM desselben Typs meldet sich
    /// nur, wenn diese Kette ein Anfang seiner eigenen ist -- das erste DIM
    /// also noch "offen" ist. Zwei DIM in getrennten Bloecken (zwei IF
    /// hintereinander) bleiben still: dort ist der Name nur Hilfsvariable.
    dim_pfade: HashMap<String, Vec<u32>>,
    /// Felder dieses Bereichs, deren Grenzen beim Uebersetzen feststehen
    /// (`DIM tage[1 TO 31]`, `DIM a[3]`): je Dimension (von, bis). Nur fuer
    /// die Warnung bei festem Index.
    feste_grenzen: HashMap<String, Vec<(i64, i64)>>,
    /// Die Warnungen dazu (Zeile, Name, Text) -- ausgegeben erst am Ende des
    /// Bereichs und nur fuer Felder, die nirgends darin ersetzt werden oder an
    /// einen Aufruf gehen (REDIM, ARRAY_PUSH, eine SUB, die fuellt). Am Ende,
    /// weil der Aufruf in einer Schleife auch HINTER dem Zugriff stehen kann.
    grenz_warnungen: Vec<(u32, String, String)>,
    /// Namen, deren Feld im Bereich ersetzt wird oder an einen Aufruf geht.
    grenz_frei: std::collections::HashSet<String>,
    /// Die Anweisungen, in denen der Compiler gerade steht (je Node::Stmt
    /// eine eindeutige Nummer).
    stmt_pfad: Vec<u32>,
    is_main: bool,
    is_sub: bool,
    current_class: Option<String>,
    /// Angesagter Rueckgabetyp der Funktion, die gerade uebersetzt wird
    /// (leer im Hauptprogramm und in jeder SUB). Grundlage der Pruefung an
    /// jedem RETURN.
    return_type: String,
}

impl Ctx {
    fn new() -> Self {
        Ctx { code: vec![], lines: vec![], cur_line: 0,
              consts: vec![], const_index: HashMap::new(), break_patches: vec![], continue_patches: vec![],
              try_stack: vec![],
              try_gesamt: 0,
              local_slots: HashMap::new(), local_types: vec![], local_defaults: vec![],
              konst_plaetze: HashMap::new(), konst_rumpf: Default::default(),
              dim_types: HashMap::new(), dim_pfade: HashMap::new(), feste_grenzen: HashMap::new(),
              grenz_warnungen: vec![], grenz_frei: Default::default(), stmt_pfad: vec![],
              is_main: true, is_sub: true, current_class: None,
              return_type: String::new() }
    }
    /// Anonymer Local-Slot fuer Compiler-Zwischenwerte (Comprehensions, WITH,
    /// Tupel-Destructuring). KEIN DECLARE_LOCAL -- der Slot wird beim Frame-
    /// Eintritt aus `local_types`/`local_defaults` vorab alloziert (wie
    /// compiler._alloc_anon_slot).
    fn alloc_anon_slot(&mut self, type_name: &str) -> usize {
        let idx = self.local_types.len();
        self.local_types.push(type_name.to_string());
        self.local_defaults.push(CVal::Nil);
        self.local_slots.insert(format!("__anon_{}", idx), idx);
        idx
    }
    /// Benannter Local-Slot mit DECLARE_LOCAL (wie compiler._declare_local).
    /// Idempotent bei gleichem Namen.
    fn declare_local(&mut self, name: &str, type_name: &str) -> usize {
        if let Some(&s) = self.local_slots.get(name) { return s; }
        let slot = self.local_types.len();
        self.local_slots.insert(name.to_string(), slot);
        self.local_types.push(type_name.to_string());
        self.local_defaults.push(type_default(type_name));
        let d = enc(&type_default(type_name));
        self.emit(oc::DECLARE_LOCAL, json!([slot, type_name, d]));
        slot
    }
    /// Haelt `name` hier eine CONST dieses Unterprogramms?
    fn ist_lokale_konst(&self, name: &str) -> bool {
        self.local_slots.get(name).map_or(false, |s| self.konst_plaetze.contains_key(s))
    }
    fn alloc_temp(&mut self, type_name: &str) -> usize {
        let slot = self.local_types.len();
        self.local_slots.insert(format!("__tmp_{}", slot), slot);
        self.local_types.push(type_name.to_string());
        self.local_defaults.push(type_default(type_name));
        let d = enc(&type_default(type_name));
        self.emit(oc::DECLARE_LOCAL, json!([slot, type_name, d]));
        slot
    }
    fn reserve_temp(&mut self, name: &str) -> usize {
        if let Some(&s) = self.local_slots.get(name) { return s; }
        let slot = self.local_types.len();
        self.local_slots.insert(name.to_string(), slot);
        self.local_types.push("any".to_string());
        self.local_defaults.push(CVal::Nil);
        slot
    }
    fn add_const(&mut self, v: Value) -> i64 {
        // Schluessel = JSON-Text: gleich genau dann, wenn die Werte gleich sind
        // (1 und 1.0 bleiben verschieden, wie beim Vergleich vorher).
        let key = v.to_string();
        if let Some(&i) = self.const_index.get(&key) { return i; }
        let i = self.consts.len() as i64;
        self.consts.push(v);
        self.const_index.insert(key, i);
        i
    }
    fn emit(&mut self, op: i64, arg: Value) -> usize {
        let ip = self.code.len();
        self.code.push((op, arg));
        self.lines.push(self.cur_line);   // Zeile dieser Instruktion (Stufe B)
        ip
    }
    fn here(&self) -> usize { self.code.len() }
    fn patch(&mut self, ip: usize, target: usize) {
        self.code[ip].1 = json!(target);
    }
}

/// Signatur einer User-Funktion (fuer CALL_USER-Aufloesung + FUNCREF).
#[derive(Clone)]
struct FnSig {
    n_params: usize,
    n_required: usize,
    param_names: Vec<String>,
    param_defaults: Vec<Option<CVal>>,
    /// Pro Parameter: ob der Default ein NICHT-Literal-Ausdruck ist (z.B. ein
    /// Verweis auf einen frueheren Parameter). Solche werden zur LAUFZEIT im
    /// Callee-Prolog ausgewertet (bind_params setzt einen Nil-Sentinel), nicht
    /// als Konstante gebacken. `param_defaults[i]` ist dann None.
    param_default_is_expr: Vec<bool>,
    /// Pro Parameter: ob BYREF (Copy-In/Copy-Out). Der Aufruf-Pfad emittiert
    /// dann lvalue-Capture + Post-Call-Write-Back.
    param_byref: Vec<bool>,
    /// Pro Parameter der angesagte Typ -- Grundlage der statischen Pruefung an
    /// der AUFRUFstelle. Die Laufzeit wandelt jedes Argument darauf um
    /// ("Parameter: Erwartet INTEGER, erhalten STRING"), es gilt also dieselbe
    /// Regel wie bei einer Zuweisung.
    param_types: Vec<String>,
    is_variadic: bool,
    return_type: String,
    is_coroutine: bool,
}

/// Ein Feld einer Klasse/Struct.
struct FieldInfo { name: String, type_name: String, array_dims: Vec<i64>,
                   /// Untergrenze je Dimension (`DIM a[1 TO 9]`), leer = alle 0.
                   array_unten: Vec<i64>,
                   /// Ein STRUCT ... LAYOUT C (oder ein Feld davon): so viele
                   /// Bytes bekommt das Feld bei NEW als eigenen Puffer.
                   struct_bytes: usize,
                   /// Die Zeile der DIM-Zeile, fuer Meldungen.
                   zeile: u32 }

/// Klassen-Metadaten (Compile-Zeit). `methods`/`properties` fuer Dispatch +
/// Au_floesung; `compiled` haelt die fertigen Methoden-JSONs.
struct ClassInfo {
    name: String,
    parent_name: String,
    is_struct: bool,
    fields: Vec<FieldInfo>,
    method_sigs: HashMap<String, FnSig>,
    property_set: Vec<String>,         // lowercase
    /// Methoden, die diese Klasse nur ANKUENDIGT (WP G). Eine Klasse, in der
    /// noch eine davon offen ist, laesst sich nicht mit NEW erzeugen.
    abstracts: std::collections::HashSet<String>,
    /// `INTERFACE ... END INTERFACE`: ein Vertrag, keine Klasse -- kein NEW,
    /// keine Felder, nur Koepfe (alle in `abstracts`).
    is_interface: bool,
    /// Bei einer Klasse die zugesagten Schnittstellen (IMPLEMENTS), bei einer
    /// Schnittstelle die, von denen sie erbt (EXTENDS). Nur die direkt
    /// genannten; den ganzen Kreis liefert `zusagen`.
    interfaces: Vec<String>,
    compiled: Vec<(String, FuncTeile)>,    // method-name -> fertige Methode
}

/// Ein Feld eines `STRUCT ... LAYOUT C` an einer Stelle des Programms:
/// die Variable, die feste Stelle darin und die Indizes, die erst zur
/// Laufzeit dazukommen (je Index: Ausdruck, Zahl der Elemente, Groesse).
struct StructOrt {
    basis: Node,
    wo: String,
    fest: usize,
    dyn_: Vec<(Node, u32, usize)>,
    art: char,
    unter: String,
    anzahl: u32,
    zeichen: u32,
    groesse: usize,
    /// Bei einem Bitfeld: Breite und unterstes Bit in der Einheit.
    bits: u32,
    bit: u32,
    /// Die Basis ist das Feld eines Objekts (`k.p`): geladen wird sie mit
    /// LOAD_MEMBER, nicht ueber `expr` -- das fuehrte wieder hierher.
    objekt: bool,
    /// Der Ort ist genau dieses Objektfeld, ohne Feld oder Index dahinter --
    /// dann ist er ein gewoehnlicher Wert (der Puffer selbst).
    ganz: bool,
    /// Bei einem Feld von Structs mit mehreren Dimensionen die hinteren
    /// Groessen (`DIM g[n, 4] AS Punkt` -> [4]); die erste sagt der Puffer.
    innen: Vec<u32>,
    /// Ist die Basis ein Aufruf (`reihe(5)[0].x`), der Platz, in dem sein
    /// Ergebnis liegt, sobald es einmal geladen ist -- der Aufruf laeuft
    /// genau einmal, auch wenn der Puffer zweimal gebraucht wird (Stelle
    /// und Laenge).
    merk: std::cell::Cell<Option<usize>>,
}

/// `anzahl` eines Feldes von Structs, dessen Laenge erst der Puffer sagt
/// (`DIM pts[n] AS Punkt`, `ps AS ARRAY OF Punkt`).
const STRUCT_DYN: u32 = u32::MAX;

/// Der Typ eines Feldes von Structs steht als `punkt[]`, mit mehreren
/// Dimensionen als `punkt[,3,4]` (die hinteren Groessen; die erste sagt der
/// Puffer, wie in C). Liefert den Struct und -- bei einem Feld -- die
/// hinteren Groessen.
fn struct_feldtyp(t: &str) -> (String, Option<Vec<u32>>) {
    if let (Some(k), true) = (t.find('['), t.ends_with(']')) {
        let innen = t[k + 1..t.len() - 1].split(',').skip(1).filter_map(|x| x.trim().parse().ok()).collect();
        return (t[..k].to_string(), Some(innen));
    }
    (t.to_string(), None)
}

fn struct_feldtyp_text(unter: &str, innen: &[u32]) -> String {
    format!("{}[{}]", unter, innen.iter().map(|d| format!(",{}", d)).collect::<String>())
}

/// Eine Funktion aus einer fremden Bibliothek. Der Aufruf gibt `signatur`
/// (ffi::signatur_text) dem internen Befehl `__ffi` als ersten Wert mit.
#[derive(Clone)]
struct FfiDecl {
    signatur: String,
    anzeige: String,
    /// Typzeichen je Parameter (ffi::TYPWOERTER) und ihre Namen.
    arten: Vec<char>,
    pnamen: Vec<String>,
    byref: Vec<bool>,
    /// Der Drachenhauch-Typ der Rueckgabe (leer bei SUB).
    rueck: String,
    zeile: u32,
}

pub struct Compiler {
    /// `DHRT_CHECK_TYPES=1`: hinter jeden getypten Ausdruck eine Probe.
    typen_pruefen: bool,
    /// `dhrt --typen`: (Zeile, Ausdruck, Typ) je uebersetztem Ausdruck.
    typen_liste: Option<Vec<(u32, String, String)>>,
    global_slots: HashMap<String, usize>,
    /// Namen aller Top-Level-CONST und ENUM (klein geschrieben). Grundlage fuer
    /// die Verdeckungs-Warnung: Drachenhauch ignoriert Gross-/Kleinschreibung, eine
    /// lokale `hoehe` verdeckt also lautlos die Konstante `HOEHE`.
    global_consts: std::collections::HashSet<String>,
    global_vars: std::collections::HashSet<String>,
    fn_sigs: HashMap<String, FnSig>,
    /// Wo eine freie SUB/FUNCTION deklariert wurde (gemergte Zeile) -- damit
    /// eine Kollision BEIDE Stellen nennen kann (WP I.4).
    fn_lines: HashMap<String, u32>,
    /// Je SUB/FUNCTION (Schluessel wie `fn_sigs`) die Spur fuer
    /// `byref_leihen`: alle Namen und Texte darin (klein, ohne die Parameter)
    /// und die Befehle, die sie ruft -- `None`, wenn sie anderen Code
    /// erreichen kann (Objekte, Lambdas, Aufrufe ueber Werte). Siehe `leih_spur`.
    leih_spuren: HashMap<String, Option<(std::collections::HashSet<String>, Vec<String>)>>,
    /// `DECLARE ... LIB` (klein geschriebener Name): Funktionen aus fremden
    /// Bibliotheken, docs/intern/entwurf-ffi.md.
    ffi_decls: HashMap<String, FfiDecl>,
    /// Die Lagen aller `STRUCT ... LAYOUT C` (cstruct.rs), klein geschrieben.
    lagen: HashMap<String, crate::cstruct::Lage>,
    class_lines: HashMap<String, u32>,
    /// Zeilen-Herkunft der gemergten Quelle + Name der Hauptdatei, um in
    /// Meldungen auf eine ANDERE Stelle zu verweisen (`mathe.dh:5`).
    herkunft: Vec<crate::preprocess::Herkunft>,
    haupt: String,
    compiled_fns: Vec<(String, FuncTeile)>,
    /// Laufende Nummer der Lambdas (`__lambda_1`, ...) -- in Uebersetzungs-
    /// Reihenfolge, also bei derselben Quelle immer dieselbe (ein Auftrag
    /// ueber TASK_START uebersetzt die Datei noch einmal und muss sie treffen).
    lambda_zaehler: usize,
    classes: HashMap<String, ClassInfo>,
    struct_names: std::collections::HashSet<String>,
    /// Externe Typen importierter Module (lowercase) -- gueltige DIM-Typen
    /// (z.B. "vec2", "json_handle", aliasiert auch "j_handle"). Aus
    /// preprocess::compile_env.
    external_types: std::collections::HashSet<String>,
    /// Namen der importierten Built-in-Module (lowercase), aus
    /// `preprocess::compile_env`. Grundlage fuer die IMPORT-Warnung.
    importierte_module: std::collections::HashSet<String>,
    /// Module, fuer die die IMPORT-Warnung schon steht -- eine je Modul, nicht
    /// eine je Aufruf (sonst stuenden bei 50 AUDIO_-Aufrufen 50 Meldungen).
    gemeldete_module: std::collections::HashSet<String>,
    /// `(alias, modul)`-Paare aus `IMPORT "<modul>" AS <alias>` -- damit
    /// aliasierte Builtin-Aufrufe (`j_parse`) auf den kanonischen Namen
    /// (`json_parse`) zurueckabgebildet werden, den dhrt nativ kennt.
    builtin_aliases: Vec<(String, String)>,
    /// Bereits deklarierte ENUMs (Name -> Member als (lower-name, wert)). Eine
    /// zweite ENUM-Deklaration desselben Namens ist idempotent (identische
    /// Member) oder ein Fehler (abweichende Member).
    enum_decls: HashMap<String, Vec<(String, i64)>>,
    /// Alle ENUMs des Programms aus dem Vorlauf (klein -> Name wie
    /// angelegt, Werte wie angelegt) -- damit `Stoff.SNAD` schon beim Uebersetzen
    /// auffaellt, auch wenn das ENUM weiter unten steht.
    enum_werte: HashMap<String, (String, Vec<String>)>,
    /// Angesagter Typ je globaler Variable (Name klein). Aus `collect_globals`,
    /// also gefuellt BEVOR Phase 2/3 die Funktionsruempfe uebersetzt -- ohne
    /// das saehe eine Funktion die Typen der Globals nicht (`ctx.dim_types`
    /// gilt immer nur fuer den gerade offenen Geltungsbereich).
    global_types: HashMap<String, String>,
    /// Werte der globalen CONSTs, die beim Uebersetzen feststehen (Name klein).
    /// Aus `collect_globals`; `falten` setzt sie ein. `None` = der Name hat zwei
    /// verschiedene Werte (CONST in zwei Zweigen) und wird nicht eingesetzt.
    konst_werte: HashMap<String, Option<crate::value::Value>>,
    ctx: Ctx,
    // Quell-Zeile des Statements, dessen Kompilierung fehlschlug (Stufe B:
    // damit Compile-Fehler im Editor/--check eine Zeile bekommen). 0 = unbekannt.
    err_line: u32,
    /// Zaehler fuer `Ctx::stmt_pfad` -- jede Anweisung bekommt eine eigene Nummer.
    stmt_nr: u32,
    // Nicht-fatale Compile-Warnungen `(zeile, text)` -- z.B. Aufruf eines
    // Builtins, das dhrt gar nicht kennt (Tippfehler / nur Tree-Walker). Werden
    // von `--check` als severity:"warning" gemeldet, blockieren NICHT.
    warnings: Vec<(u32, String)>,
    // Fehler, nach denen das Uebersetzen trotzdem weiterlaeuft (eine falsche
    // Argumentzahl): am Ende ist der erste DER Fehler, `--check` zeigt alle
    // (`weitere_fehler`). Ohne das saehe der Editor nur den ersten.
    spaete_fehler: Vec<(u32, String)>,
    // Laufvariablen von FOR EACH ueber Structs, deren Schleife gerade
    // uebersetzt wird: sie halten eine KOPIE des Elements -- ein Feld
    // daran zu schreiben ginge ins Leere und ist darum eine Meldung.
    foreach_kopien: Vec<String>,
    // Jeder Name, der irgendwo im Programm DEKLARIERT wird (globaler Slot,
    // DECLARE_NAME, Funktions-Local, Parameter, Klassenfeld) -- lowercase.
    // Grundlage fuer die Tippfehler-Warnung unten.
    bekannte_namen: std::collections::HashSet<String>,
    // Namen, die weder Local noch Feld noch globaler Slot waren und deshalb
    // ueber LOAD_NAME/STORE_NAME laufen: `(zeile, name, ist_zuweisung)`.
    // Ausgewertet wird ERST am Ende -- ein `DIM` weiter unten in der Datei
    // ist voellig in Ordnung, und waehrend des Uebersetzens weiss man das
    // noch nicht.
    /// Offene Namen als `(Zeile, Name, ist_zuweisung, Bereich)`. `Bereich` ist
    /// der Index in `lokale_namen` -- 0 = Hauptprogramm.
    offene_namen: Vec<(u32, String, bool, usize)>,
    /// Locals + Parameter je uebersetzter Funktion/Methode, unter ihrer
    /// Bereichsnummer. Sie gelten NUR dort -- deshalb liegen sie nicht in
    /// `bekannte_namen`, wo alles steht, was zur Laufzeit global existiert.
    lokale_namen: Vec<std::collections::HashSet<String>>,
    /// Der Bereich, in dem gerade uebersetzt wird (0 = Hauptprogramm).
    aktueller_bereich: usize,
}

/// Namen aller dhrt-Builtins (lowercase), eingebettet aus dem maßgeblichen
/// `builtin_index.json`. Quelle der Wahrheit fuer „kennt dhrt diesen Builtin?".
pub(crate) fn known_builtins() -> &'static std::collections::HashSet<String> {
    use std::sync::OnceLock;
    static SET: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    SET.get_or_init(|| builtin_eintraege().iter().map(|(n, _, _)| n.to_lowercase()).collect())
}

/// Alle Eintraege des Index `(Name, Signatur, Modul)`, Name wie eingetragen
/// (gross). Die EINE Stelle, die `builtin_index.json` liest -- bis 2026.53
/// parsten ihn vier Funktionen je fuer sich (Bericht A20.2); Namen,
/// Argumentzahl, Module, Handles (`handle.rs`), Sprachserver und `dhrt doku`
/// gehen hierueber.
pub(crate) fn builtin_eintraege() -> &'static Vec<(String, String, String)> {
    use std::sync::OnceLock;
    static V: OnceLock<Vec<(String, String, String)>> = OnceLock::new();
    V.get_or_init(|| {
        let raw = include_str!("../../../daten/builtin_index.json");
        let mut v = Vec::new();
        if let Ok(j) = serde_json::from_str::<serde_json::Value>(raw) {
            if let Some(arr) = j.get("builtins").and_then(|b| b.as_array()) {
                for e in arr {
                    let n = e.get("name").and_then(|n| n.as_str()).unwrap_or("");
                    if n.is_empty() { continue; }
                    v.push((n.to_string(),
                            e.get("signature").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                            e.get("module").and_then(|s| s.as_str()).unwrap_or("core").to_string()));
                }
            }
        }
        v
    })
}

/// Kleinste und groesste erlaubte Argumentzahl je Builtin, aus den Signaturen
/// in `builtin_index.json` gelesen.
///
/// Warum ueberhaupt: die Grafik-/VM-Builtins greifen ihre Argumente per Index
/// ab und ignorieren ueberzaehlige STILL. Ein `PLOTS(xs, ys, farbe, anzahl)`
/// mit einer Stueckzahl, die es damals gar nicht gab, tat also einfach nichts
/// -- ohne ein Wort. Genau das soll hier auffallen, und zwar zur Uebersetzungs-
/// zeit statt gar nicht.
///
/// Bewusst nur eine WARNUNG und bewusst nur dort, wo die Signatur eindeutig
/// ist: der Index wird von Hand gepflegt, eine zu enge Angabe darf kein
/// laufendes Programm zerstoeren.
/// (min, max) eines Builtins laut Index (klein, auch ein neuer Name), fuer
/// die Meldungen der Laufzeit (`vm::falsche_argumente`).
pub(crate) fn arity_von(name: &str) -> Option<(usize, usize)> {
    let low = name.to_lowercase();
    let m = builtin_arity();
    m.get(&low).copied()
        .or_else(|| crate::namen::kanonisch(&low).and_then(|k| m.get(k).copied()))
        .or_else(|| m.get(&format!("{}$", low)).copied())
        .or_else(|| low.strip_suffix('$').and_then(|o| m.get(o).copied()))
        .or_else(|| crate::nachgeladen::arity(&low))
}

fn builtin_arity() -> &'static std::collections::HashMap<String, (usize, usize)> {
    use std::sync::OnceLock;
    static MAP: OnceLock<std::collections::HashMap<String, (usize, usize)>> = OnceLock::new();
    MAP.get_or_init(|| builtin_eintraege().iter()
        .filter_map(|(n, sig, _)| parse_arity(sig).map(|mm| (n.to_lowercase(), mm)))
        .collect())
}

/// Eine Signatur in (min, max) Argumente uebersetzen. `None` = nicht sicher
/// bestimmbar; dann wird nicht geprueft.
///
/// Erkannt werden drei Formen:
///   `ARC(6..8 Argumente)`       -> (6, 8)
///   `GUI_SPLITTER(7 Argumente)` -> (7, 7)
///   `PLOTS(xs, ys, farbe [, anzahl])` -> (3, 4)
/// Nicht erkannt: `BILLBOARD(*args)` -- dort ist die Zahl absichtlich offen.
pub(crate) fn parse_arity(sig: &str) -> Option<(usize, usize)> {
    let start = sig.find('(')?;
    // Bis zur SCHLIESSENDEN Klammer der Parameterliste (Rueckgabetypen wie
    // "-> VEC3" oder "AS BOOLEAN" haengen dahinter).
    let mut tiefe = 0i32;
    let mut ende = None;
    for (i, c) in sig[start..].char_indices() {
        match c {
            '(' => tiefe += 1,
            ')' => { tiefe -= 1; if tiefe == 0 { ende = Some(start + i); break; } }
            _ => {}
        }
    }
    let inner = sig[start + 1..ende?].trim();
    if inner.is_empty() { return Some((0, 0)); }
    if inner.contains('*') { return None; }             // *args

    // "6..8 Argumente" / "7 Argumente" (Signaturform im Index)
    if let Some(rest) = inner.strip_suffix("Argumente").or_else(|| inner.strip_suffix("Argument")) {
        let r = rest.trim();
        if let Some((a, b)) = r.split_once("..") {
            return Some((a.trim().parse().ok()?, b.trim().parse().ok()?));
        }
        return r.parse().ok().map(|n| (n, n));
    }

    // Normale Parameterliste: Kommas auf Klammer-Ebene 0 zaehlen. Alles ab der
    // ersten oeffnenden eckigen Klammer ist optional.
    // Parameterliste in einzelne Namen zerlegen und jeden einordnen. Drei
    // Dinge machen einen Parameter optional:
    //   * er steht hinter einer oeffnenden eckigen Klammer   `[, anzahl]`
    //   * er traegt einen Vorgabewert                        `bind_addr = ""`
    //   * `...` heisst "beliebig viele" -> gar keine Obergrenze
    // Feinheit bei der Klammer: sie steht mal VOR dem trennenden Komma
    // (`farbe [, anzahl]`) und mal vor dem Parameter selbst (`[loops[, ...]]`).
    // Im ersten Fall gehoert sie zum NAECHSTEN Parameter, im zweiten zum
    // laufenden -- unterschieden daran, ob der laufende schon Zeichen hat.
    let mut min = 0usize;
    let mut max = 0usize;
    let mut optional_ab = false;
    let mut naechste_optional = false;
    let mut unbegrenzt = false;
    let mut tok = String::new();

    let schliesse = |tok: &mut String, min: &mut usize, max: &mut usize,
                         optional_ab: &mut bool, unbegrenzt: &mut bool| {
        let t = tok.trim();
        if t.is_empty() { tok.clear(); return; }
        if t == "..." {
            *unbegrenzt = true;                 // zaehlt selbst nicht mit
        } else {
            *max += 1;
            if t.contains('=') { *optional_ab = true; }   // Vorgabewert
            else if !*optional_ab { *min += 1; }
        }
        tok.clear();
    };

    // Ein Komma in einer Vorgabe ("," bei CSV_LOAD) trennt keine Parameter --
    // bis zur Pruefrunde 2 zaehlte es mit, und CSV_LOAD mit einem Argument zu
    // viel ging durch (Bericht 2, D4).
    let mut in_text = false;
    for c in inner.chars() {
        if c == '"' { in_text = !in_text; tok.push(c); continue; }
        if in_text { tok.push(c); continue; }
        match c {
            '[' => {
                if tok.trim().is_empty() { optional_ab = true; } else { naechste_optional = true; }
            }
            ']' => {}
            ',' => {
                schliesse(&mut tok, &mut min, &mut max, &mut optional_ab, &mut unbegrenzt);
                if naechste_optional { optional_ab = true; naechste_optional = false; }
            }
            _ => tok.push(c),
        }
    }
    schliesse(&mut tok, &mut min, &mut max, &mut optional_ab, &mut unbegrenzt);
    if unbegrenzt { return Some((min, usize::MAX)); }
    if max == 0 { return None; }
    Some((min, max))
}

/// Ein Parameter eines Builtins, wie ihn die Signatur im Index nennt -- die
/// Grundlage benannter Argumente (`CIRCLE(x: 10, y: 20, r: 5)`).
#[derive(Clone, Debug)]
pub(crate) struct BuiltinParam {
    /// klein und ohne `$` -- so wird verglichen
    pub name: String,
    /// wie in der Signatur, fuer Meldungen
    pub anzeige: String,
    pub optional: bool,
    /// Vorgabe als Quelltext (`farbe: INTEGER = -1` -> `-1`)
    pub vorgabe: Option<String>,
}

/// Die Parameter einer Signatur und ob sie mit `...` endet. `None`, wenn die
/// Signatur keine Namen nennt (`*args`, `6..8 Argumente`) oder einer davon
/// kein Name ist. Optional ist, was nach einer `[` steht oder eine Vorgabe
/// traegt -- dieselbe Regel wie `parse_arity`.
pub(crate) fn signatur_params(sig: &str) -> Option<(Vec<BuiltinParam>, bool)> {
    let start = sig.find('(')?;
    let mut tiefe = 0i32;
    let mut ende = None;
    for (i, c) in sig[start..].char_indices() {
        match c {
            '(' => tiefe += 1,
            ')' => { tiefe -= 1; if tiefe == 0 { ende = Some(start + i); break; } }
            _ => {}
        }
    }
    let inner = sig[start + 1..ende?].trim();
    if inner.is_empty() { return Some((Vec::new(), false)); }
    if inner.contains('*') || inner.ends_with("Argumente") || inner.ends_with("Argument") {
        return None;
    }
    let mut raus = Vec::new();
    let mut variadisch = false;
    let mut optional_ab = false;
    let mut naechste_optional = false;
    let mut tok = String::new();
    let mut in_text = false;
    let mut fehler = false;
    let mut schliesse = |tok: &mut String, optional_ab: &mut bool| {
        let t = tok.trim().to_string();
        tok.clear();
        if t.is_empty() { return; }
        if t == "..." { variadisch = true; return; }
        let (kopf, vorgabe) = match t.split_once('=') {
            Some((k, v)) => (k.trim(), Some(v.trim().to_string())),
            None => (t.as_str(), None),
        };
        let anzeige = kopf.split(':').next().unwrap_or("").trim().to_string();
        let gueltig = {
            let ohne = anzeige.strip_suffix('$').unwrap_or(&anzeige);
            let mut z = ohne.chars();
            matches!(z.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
                && z.all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        if !gueltig { fehler = true; return; }
        if vorgabe.is_some() { *optional_ab = true; }
        raus.push(BuiltinParam {
            name: anzeige.trim_end_matches('$').to_lowercase(),
            anzeige,
            optional: *optional_ab,
            vorgabe,
        });
    };
    for c in inner.chars() {
        if in_text { tok.push(c); if c == '"' { in_text = false; } continue; }
        match c {
            '"' => { in_text = true; tok.push(c); }
            '[' => {
                if tok.trim().is_empty() { optional_ab = true; } else { naechste_optional = true; }
            }
            ']' => {}
            ',' => {
                schliesse(&mut tok, &mut optional_ab);
                if naechste_optional { optional_ab = true; naechste_optional = false; }
            }
            _ => tok.push(c),
        }
    }
    schliesse(&mut tok, &mut optional_ab);
    if fehler { return None; }
    Some((raus, variadisch))
}

/// Parameter je Builtin (klein), aus den Signaturen des Index. Ein neuer Name
/// (`KEY_DOWN`) steht auch unter dem alten (`keydown`), auf den der Compiler
/// ihn abbildet.
fn builtin_params() -> &'static std::collections::HashMap<String, (Vec<BuiltinParam>, bool)> {
    use std::sync::OnceLock;
    static MAP: OnceLock<std::collections::HashMap<String, (Vec<BuiltinParam>, bool)>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = std::collections::HashMap::new();
        for (n, sig, _) in builtin_eintraege() {
            let Some(p) = signatur_params(sig) else { continue };
            let n = n.to_lowercase();
            if let Some(alt) = crate::namen::kanonisch(&n) {
                m.entry(alt.to_string()).or_insert_with(|| p.clone());
            }
            m.insert(n, p);
        }
        m
    })
}

/// Die Parameter des Builtins, so wie er im Quelltext steht (`name`) oder
/// wie der Compiler ihn ruft (`kanonisch`) -- mit und ohne `$`.
fn builtin_params_von(name: &str, kanonisch: &str) -> Option<&'static (Vec<BuiltinParam>, bool)> {
    let m = builtin_params();
    for n in [name, kanonisch] {
        let low = n.to_lowercase();
        if let Some(p) = m.get(&low) { return Some(p); }
        let anders = match low.strip_suffix('$') {
            Some(o) => o.to_string(),
            None => format!("{}$", low),
        };
        if let Some(p) = m.get(&anders) { return Some(p); }
    }
    crate::nachgeladen::params(name)
}

/// Herkunfts-Modul je Builtin (lowercase), aus `builtin_index.json`. `core`
/// heisst "kein IMPORT noetig" und steht darum NICHT drin (bis 2026.53 stand
/// fuer dasselbe auch `dhrt` im Index, Bericht B7).
///
/// Warum das ueberhaupt geprueft wird: dhrt kennt alle Module nativ, ein
/// `IMPORT "vec2"` wird vom Preprocessor zu einem Kommentar. `VEC2_NEW(...)`
/// laeuft also auch ohne die Zeile -- fuer Builtins ist der IMPORT technisch
/// folgenlos. Fuer TYPEN dagegen ist er Pflicht (`DIM v AS VEC2` ohne IMPORT
/// ist ein Fehler). Diese halbe Durchsetzung ist die eigentliche Falle: das
/// Lehrbuch und jedes Beispiel schreiben den IMPORT, die Sprache verlangt ihn
/// aber nur manchmal -- und wer ihn weglaesst, merkt es erst, wenn er spaeter
/// eine Variable des Modultyps deklariert.
fn builtin_modul() -> &'static std::collections::HashMap<String, String> {
    use std::sync::OnceLock;
    static MAP: OnceLock<std::collections::HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| builtin_eintraege().iter()
        .filter(|(_, _, m)| m != "core")
        .map(|(n, _, m)| (n.to_lowercase(), m.to_lowercase()))
        .collect())
}

/// Das Modul eines Befehls laut Index (klein), ohne `core`/`dhrt` --
/// `bau::befehl_fehlt` fragt so, welches Feature er braucht.
pub(crate) fn modul_von_builtin(name: &str) -> Option<String> {
    builtin_modul().get(&name.to_lowercase()).cloned()
}

/// Zweitnamen fuer Parameter von Befehlen (Rangliste Punkt 9, B6). Die
/// Parameternamen im Index sind zugesagt (docs/stabilitaet.md) -- auch die
/// uneinheitlichen: `FILE_EXISTS(p)` neben `FILE_SIZE(path)`, `ROUND(x,
/// digits)` neben `NUMFMT$(x, decimals)`, `SQR(v)` neben `SQRT(number)`.
/// Statt sie umzubenennen, nimmt ein benanntes Argument auch einen
/// Zweitnamen -- aber nur, wenn der geschriebene Name selbst kein Parameter
/// ist und genau ein Parameter passt.
///
/// Je Paar (geschrieben, Parameter) steht, bei welchen Befehlen es gilt: ein
/// kurzer Name wie `h`, `r`, `c`, `v`, `n`, `p` hat viele Rollen (Hoehe oder
/// Farbton, Radius oder Rot, Farbe ...). Bis 2026.54 galten die Gruppen in
/// beide Richtungen fuer jeden Befehl -- `RGB(result: 255)` landete still auf
/// `r`, `HSV(handle: 120)` auf `h` (Bericht 2, E1). Ein langer Name zeigt
/// jetzt nur dort auf einen kurzen, wo der kurze diese Rolle hat.
#[derive(Clone, Copy)]
enum ZweitZiel { Alle, Nur(&'static [&'static str]) }
const DATEI_P: &[&str] = &["appendfile", "file_append", "basename", "path_base", "dirname", "path_dir", "fileexists", "file_exists"];
const ANZAHL_N: &[&str] = &["left$", "right$", "mid$", "repeat$", "space$", "serial_read", "serial_read_bytes", "usb_read", "usb_read_bytes"];
/// Die GENTEX-Familie hiess halb `width, height`, halb `w, h` (Bericht 3, G5).
const GENTEX: &[&str] = &["gentex_color", "gentex_checked", "gentex_gradient", "gentex_perlin",
    "gentex_cellular", "gentex_gradient_box", "gentex_noise", "gentex_radial"];
const ZAHL_V: &[&str] = &["abs", "clamp", "clamp01", "flt", "int", "remap", "sign", "sqr", "wrap", "str$"];
const PARAM_ZWEITNAMEN: &[(&str, &str, ZweitZiel)] = &[
    ("p", "path", ZweitZiel::Alle), ("path", "p", ZweitZiel::Nur(DATEI_P)),
    ("digits", "decimals", ZweitZiel::Alle), ("decimals", "digits", ZweitZiel::Alle),
    ("vol", "volume", ZweitZiel::Alle), ("v", "volume", ZweitZiel::Alle),
    ("volume", "vol", ZweitZiel::Alle), ("v", "vol", ZweitZiel::Alle),
    ("n", "count", ZweitZiel::Alle), ("count", "n", ZweitZiel::Nur(ANZAHL_N)),
    ("v", "number", ZweitZiel::Alle), ("number", "v", ZweitZiel::Nur(ZAHL_V)),
    ("wf", "waveform", ZweitZiel::Alle),
    ("alt", "old", ZweitZiel::Alle),
    ("fn", "handler", ZweitZiel::Alle), ("handler", "fn", ZweitZiel::Alle),
    ("flag", "on", ZweitZiel::Alle), ("on", "flag", ZweitZiel::Alle),
    ("bind", "bind_addr", ZweitZiel::Alle),
    ("wdg", "widget", ZweitZiel::Alle),
    ("w", "width", ZweitZiel::Nur(GENTEX)), ("width", "w", ZweitZiel::Nur(GENTEX)),
    ("h", "height", ZweitZiel::Nur(GENTEX)), ("height", "h", ZweitZiel::Nur(GENTEX)),
    // AUDIO_SFX hiess "atk, sus, dec, vib_d, vib_s" -- "sus" ist dort eine
    // Zeit, bei AUDIO_NOTE ein Pegel (Bericht A8.6); die alten Namen bleiben.
    ("atk", "attack_ms", ZweitZiel::Alle), ("sus", "sustain_ms", ZweitZiel::Alle),
    ("dec", "decay_ms", ZweitZiel::Alle), ("vib_d", "vib_depth", ZweitZiel::Alle),
    ("vib_s", "vib_speed", ZweitZiel::Alle),
    // PDF misst in Millimetern und sagt es im Namen; `x:` meint dasselbe.
    ("x", "x_mm", ZweitZiel::Alle), ("y", "y_mm", ZweitZiel::Alle),
    // Handles: die kurzen Namen aelterer Befehle (Bericht B6.3) -- nur vom
    // kurzen zum langen Namen.
    ("h", "handle", ZweitZiel::Alle), ("c", "conn", ZweitZiel::Alle), ("r", "result", ZweitZiel::Alle),
    // GUI_TEXTAREA_SELECT hiess "z1, s1, z2, s2" (Zeile, Spalte).
    ("z1", "line1", ZweitZiel::Alle), ("s1", "column1", ZweitZiel::Alle),
    ("z2", "line2", ZweitZiel::Alle), ("s2", "column2", ZweitZiel::Alle),
    ("line1", "z1", ZweitZiel::Nur(&["gui_textarea_select_columns"])),
    ("column1", "s1", ZweitZiel::Nur(&["gui_textarea_select_columns"])),
    ("line2", "z2", ZweitZiel::Nur(&["gui_textarea_select_columns"])),
    ("column2", "s2", ZweitZiel::Nur(&["gui_textarea_select_columns"])),
    // FONT_SET hiess "handle", SETFONT (der alte Name) schon immer "font".
    ("handle", "font", ZweitZiel::Alle),
];

/// Parameter, die ein Befehl umbenannt hat (alter Name -> neuer), je
/// Befehl. Bericht 2: B9 (`qb` -> `qw`, `b` -> `w`, `time` -> `beat`) und
/// B5 (Winkel nach Regel 10 mit `_deg`/`_rad`).
pub(crate) const PARAM_UMBENANNT: &[(&str, &str, &str)] = &[
    ("image_draw_image", "qb", "qw"),
    ("image_clear", "b", "w"),
    ("midi_file_add_event", "time", "beat"),
    ("camera3d", "fovy", "fovy_deg"),
    ("camera_orbit", "yaw", "yaw_deg"), ("camera_orbit", "pitch", "pitch_deg"), ("camera_orbit", "fovy", "fovy_deg"),
    ("camera3d_move", "yaw", "yaw_deg"), ("camera3d_move", "pitch", "pitch_deg"),
    ("drawimage", "angle", "angle_deg"), ("draw_image", "angle", "angle_deg"),
    ("firmata_servo_write", "angle", "angle_deg"),
    ("image_rotate", "degrees", "angle_deg"),
    ("mat4_perspective", "fovy", "fovy_rad"),
    ("mat4_rotate_axis", "angle", "angle_rad"), ("mat4_rotate_x", "angle", "angle_rad"),
    ("mat4_rotate_y", "angle", "angle_rad"), ("mat4_rotate_z", "angle", "angle_rad"),
    ("pdf_text", "angle", "angle_deg"),
    ("quat_from_axis_angle", "angle", "angle_rad"),
    ("quat_from_euler", "pitch", "pitch_rad"), ("quat_from_euler", "yaw", "yaw_rad"), ("quat_from_euler", "roll", "roll_rad"),
    ("textrot", "angle", "angle_deg"), ("draw_text_rot", "angle", "angle_deg"),
    ("vec2_from_angle", "angle", "angle_rad"),
    ("boxrot", "angle", "angle_deg"), ("draw_box_rot", "angle", "angle_deg"),
    ("ngon", "angle", "angle_deg"), ("ngonoutline", "angle", "angle_deg"), ("ngon_outline", "angle", "angle_deg"),
    ("billboard_ex", "angle", "angle_deg"),
    // `cent` war ein deutsch-englischer Zwitter (Bericht 2, E5).
    ("euro$", "cent", "cents"), ("euro", "cent", "cents"),
    ("geld_aus_cent", "cent", "cents"), ("money_from_cents", "cent", "cents"),
];

/// Die Stelle des Parameters, den `key` ueber einen Zweitnamen meint, bei
/// den Befehlen `befehle` (der geschriebene und der kanonische Name, klein).
/// Gesucht wird in allen Paaren, und nur ein eindeutiger Treffer zaehlt.
fn param_zweitname<'a>(befehle: &[&str], namen: impl Iterator<Item = &'a str> + Clone, key: &str) -> Option<usize> {
    let gilt = |z: ZweitZiel| match z {
        ZweitZiel::Alle => true,
        ZweitZiel::Nur(l) => befehle.iter().any(|b| l.contains(b)),
    };
    let mut treffer = namen.enumerate().filter(|(_, n)| *n != key
        && (PARAM_ZWEITNAMEN.iter().any(|(k, p, z)| *k == key && p == n && gilt(*z))
            || PARAM_UMBENANNT.iter().any(|(b, alt, neu)| *alt == key && neu == n && befehle.contains(b))));
    let erster = treffer.next()?;
    if treffer.next().is_some() { return None; }
    Some(erster.0)
}

/// "3 Argument(e)", "3 bis 4 Argumente" bzw. "mindestens 3 Argument(e)" --
/// dieselben drei Formen wie die Meldungen der Laufzeit.
///
/// Variadische Signaturen ("...") liefern `usize::MAX` als Obergrenze. Ohne den
/// mittleren Zweig stand die dann ausgeschrieben in der Meldung:
/// "erwartet werden 2 bis 18446744073709551615".
pub(crate) fn arity_text(min: usize, max: usize) -> String {
    if min == 0 && max == 0 { "keine Argumente".to_string() }
    else if min == max { format!("{} Argument(e)", min) }
    else if max == usize::MAX { format!("mindestens {} Argument(e)", min) }
    else { format!("{} bis {} Argumente", min, max) }
}

/// Builtins, die laut Index Text liefern (`... AS STRING` / `-> STRING`).
fn builtin_liefert_text(name: &str) -> bool {
    use std::sync::OnceLock;
    static SET: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    SET.get_or_init(|| {
        builtin_eintraege().iter().filter(|(_, sig, _)| {
            let s = sig.trim_end().to_uppercase();
            s.ends_with("AS STRING") || s.ends_with("-> STRING")
        }).map(|(n, _, _)| n.to_lowercase()).collect()
    }).contains(name)
}

/// Der Name, unter dem die Laufzeit einen Builtin kennt (klein):
///
/// * ein neuer Name der Leitlinie (`key_down`) wird der bisherige
///   (`keypressed`, Tabelle in `namen.rs`);
/// * das `$` ist bei Text-Befehlen frei: fehlt es (`env_get` fuer
///   `env_get$`) oder steht es zu viel (`clipboard_get$` fuer
///   `clipboard_get`, das Text liefert), gilt die vorhandene Form. Nur wenn
///   der Name so, wie er dasteht, unbekannt ist -- `GUI_TOOLTIP` (setzt) und
///   `GUI_TOOLTIP$` (liest) bleiben zwei Befehle. Ein `$` an einem Befehl,
///   der keinen Text liefert (`LEN$`), bleibt ein Fehler.
pub(crate) fn builtin_kanonisch(name: &str) -> String {
    let low = name.to_lowercase();
    if let Some(b) = crate::namen::kanonisch(&low) { return b.to_string(); }
    if is_known_builtin(&low) { return name.to_string(); }
    if let Some(ohne) = low.strip_suffix('$') {
        let ziel = crate::namen::kanonisch(ohne).map(str::to_string).unwrap_or_else(|| ohne.to_string());
        if known_builtins().contains(&ziel) && builtin_liefert_text(&ziel) { return ziel; }
    } else {
        let mit = format!("{}$", low);
        if let Some(b) = crate::namen::kanonisch(&mit) { return b.to_string(); }
        if known_builtins().contains(&mit) { return mit; }
    }
    name.to_string()
}

/// Ist `name` ein dhrt-Builtin? Interne `__`-Builtins (compiler-emittiert) und
/// der Fall „Index konnte nicht geladen werden" (leeres Set) gelten als bekannt,
/// damit nie faelschlich gewarnt wird.
pub(crate) fn is_known_builtin(name: &str) -> bool {
    if name.starts_with("__") { return true; }
    let set = known_builtins();
    set.is_empty() || set.contains(&name.to_lowercase()) || crate::nachgeladen::kennt(name)
}

/// Steht `name` (klein) im Befehlsverzeichnis der Laufzeit selbst? Ein
/// nachgeladenes Modul darf keinen solchen Namen bringen.
pub(crate) fn ist_eingebauter_befehl(name: &str) -> bool {
    known_builtins().contains(name)
}

/// "Meintest du ...?" zu einem Namen, den das Befehlsverzeichnis nicht kennt.
/// Leer, wenn nichts nahe genug liegt (die Regeln stehen in `aehnlich.rs`).
///
/// Die Kandidaten kommen aus dem Verzeichnis, nicht aus `known_builtins()`:
/// dort stehen sie klein, und in einer Meldung soll der Name so stehen, wie
/// man ihn schreibt.
pub(crate) fn aehnliche_builtins(name: &str) -> String {
    crate::aehnlich::hinweis(
        name, builtin_eintraege().iter().map(|(n, _, _)| n.as_str()))
}

impl Compiler {
    fn new(external_types: std::collections::HashSet<String>,
           builtin_aliases: Vec<(String, String)>,
           importierte_module: std::collections::HashSet<String>) -> Self {
        Compiler { typen_pruefen: crate::umgebung::schalter("DHRT_CHECK_TYPES"),
                   typen_liste: crate::umgebung::var_os("DHRT_TYPES_LIST").map(|_| Vec::new()),
                   bekannte_namen: std::collections::HashSet::new(),
                   offene_namen: Vec::new(),
                   // Platz 0 gehoert dem Hauptprogramm. Es hat keine
                   // Locals ausser den `__`-Hilfsvariablen, die der Compiler
                   // selbst erzeugt -- der Satz bleibt leer.
                   lokale_namen: vec![Default::default()],
                   aktueller_bereich: 0,
                   global_slots: HashMap::new(),
                   global_consts: std::collections::HashSet::new(),
                   global_vars: std::collections::HashSet::new(),
                   fn_sigs: HashMap::new(), fn_lines: HashMap::new(), leih_spuren: HashMap::new(), ffi_decls: HashMap::new(), lagen: HashMap::new(),
                   class_lines: HashMap::new(),
                   herkunft: vec![], haupt: String::new(),
                   compiled_fns: vec![],
                   lambda_zaehler: 0,
                   classes: HashMap::new(),
                   struct_names: std::collections::HashSet::new(),
                   external_types, builtin_aliases,
                   importierte_module,
                   gemeldete_module: std::collections::HashSet::new(),
                   enum_decls: HashMap::new(), enum_werte: HashMap::new(), global_types: HashMap::new(), konst_werte: HashMap::new(),
                   ctx: Ctx::new(), err_line: 0, stmt_nr: 0,
                   warnings: vec![], spaete_fehler: vec![], foreach_kopien: vec![] }
    }

    /// Bekannter skalarer DIM-Typ: Werttyp ODER importierter externer Modul-Typ.
    fn is_known_value_type(&self, t: &str) -> bool {
        is_value_type(t) || self.external_types.contains(t)
    }

    /// Zulaessige rechte Seite eines `IS` (alles kleingeschrieben).
    ///
    /// Neben Klassen und DIM-Typen auch die drei Arten, die `TYPEOF`
    /// liefern kann, ohne je ein DIM-Typname zu sein: `nil`, `array`, `map`.
    fn is_typname_bekannt(&self, t: &str) -> bool {
        self.classes.contains_key(t)
            || self.is_known_value_type(t)
            || matches!(t, "nil" | "array" | "map")
    }

    /// Angesagten Typ einer globalen Variable merken (aus `collect_globals`).
    ///
    /// Zwei Deklarationen mit VERSCHIEDENEM Typ hinterlassen bewusst einen
    /// leeren Eintrag = "weiss ich nicht": welche zur Laufzeit gewinnt, haengt
    /// am Ablauf, und darauf darf keine Meldung gestuetzt werden. Dass der
    /// Name doppelt vergeben ist, meldet `pruefe_dim_typ_wechsel` ohnehin.
    fn merke_global_typ(&mut self, name: &str, type_name: &str,
                        array_dims: &Option<Vec<Node>>) {
        let mut eff = if array_dims.is_some() { format!("array:{}", type_name) }
                      else { type_name.to_string() };
        // Ein Feld von Structs mit mehreren Dimensionen traegt die hinteren
        // Groessen im Typ (`punkt[,4]`), sonst kennte ein Zugriff aus einer
        // SUB nur eine.
        if let (Some(dims), true) = (array_dims, self.lagen.contains_key(type_name)) {
            let innen: Vec<u32> = dims[1..].iter().filter_map(|d| self.feste_groesse(d)).collect();
            if innen.len() + 1 == dims.len() { eff = struct_feldtyp_text(type_name, &innen); }
        }
        match self.global_types.get(&name.to_lowercase()) {
            Some(alt) if *alt != eff => {
                self.global_types.insert(name.to_lowercase(), String::new());
            }
            Some(_) => {}
            None => { self.global_types.insert(name.to_lowercase(), eff); }
        }
    }

    /// Der angesagte Typ, den ein NAME an dieser Stelle hat -- in genau der
    /// Reihenfolge, in der ihn auch `load_var`/`store_var` aufloesen (lokaler
    /// Slot, dann Feld der eigenen Klasse, dann global). Eine andere
    /// Reihenfolge waere der sicherste Weg, beim Verdecken das Falsche zu
    /// melden.
    ///
    /// `None` heisst "weiss ich nicht" -- darauf wird nie eine Meldung
    /// gestuetzt.
    fn angesagter_typ(&self, name: &str) -> Option<String> {
        let t = if let Some(&slot) = self.ctx.local_slots.get(name) {
            self.ctx.local_types.get(slot).cloned()
        } else if name == "self" {
            self.ctx.current_class.clone()
        } else if self.is_field(name) {
            self.feld_typ(self.ctx.current_class.as_deref()?, name)
        } else {
            self.global_types.get(&name.to_lowercase()).cloned()
        }?;
        // "" / "any" sind keine Aussage.
        if t.is_empty() || t == "any" { None } else { Some(self.typ_norm(&t)) }
    }

    /// Typ eines Feldes entlang der Vererbung.
    fn feld_typ(&self, class_name: &str, feld: &str) -> Option<String> {
        let mut cur = Some(class_name.to_string());
        while let Some(cn) = cur {
            let ci = self.classes.get(&cn)?;
            if let Some(f) = ci.fields.iter().find(|f| f.name == feld) {
                return Some(if f.array_dims.is_empty() { f.type_name.clone() }
                            else { format!("array:{}", f.type_name) });
            }
            cur = if ci.parent_name.is_empty() { None } else { Some(ci.parent_name.clone()) };
        }
        None
    }

    /// Bildet einen aliasierten Builtin-Namen auf den kanonischen zurueck
    /// (`j_parse` -> `json_parse`, `v` -> `vec2`). Unveraendert, wenn kein
    /// Alias passt. So sieht die VM nur native Builtin-Namen.
    fn resolve_builtin_alias(&self, name: &str) -> String {
        for (alias, module) in &self.builtin_aliases {
            if name == alias {
                return builtin_kanonisch(module);
            }
            if let Some(rest) = name.strip_prefix(&format!("{}_", alias)) {
                return builtin_kanonisch(&format!("{}_{}", module, rest));
            }
        }
        builtin_kanonisch(name)
    }

    fn alloc_slot(&mut self, name: &str) {
        let n = self.global_slots.len();
        self.global_slots.entry(name.to_string()).or_insert(n);
        self.merke_deklariert(name);
    }

    /// Diesen Namen gibt es -- er wurde irgendwo deklariert.
    fn merke_deklariert(&mut self, name: &str) {
        self.bekannte_namen.insert(name.to_lowercase());
    }

    /// Einen neuen Namensbereich fuer eine Funktion/Methode aufmachen.
    ///
    /// Muss VOR dem Uebersetzen des Rumpfes laufen, weil die offenen Namen
    /// waehrenddessen mit dieser Nummer aufgezeichnet werden. Der alte
    /// Bereich wird zurueckgegeben und vom Aufrufer wiederhergestellt -- so
    /// wie `self.ctx` selbst.
    fn bereich_beginnen(&mut self) -> (usize, usize) {
        self.lokale_namen.push(Default::default());
        let neu = self.lokale_namen.len() - 1;
        (std::mem::replace(&mut self.aktueller_bereich, neu), neu)
    }

    /// Locals und Parameter der fertig uebersetzten Funktion in IHREN Bereich
    /// legen -- nicht in `bekannte_namen`.
    ///
    /// Bis 2026-09-03 landeten sie im globalen Satz. Das war absichtlich
    /// grobkoernig (Falschmeldungen sind teurer als Luecken), hat die Warnung
    /// aber genau dort blind gemacht, wo ein Tippfehler am ehesten unbemerkt
    /// bleibt: `punkte` in einer SUB, das nur deshalb durchging, weil eine
    /// ANDERE SUB eine Variable dieses Namens hat.
    /// Die gesammelten Warnungen zu festen Grenzen ausgeben (siehe
    /// `Ctx::grenz_warnungen`).
    fn grenz_warnungen_ausgeben(&mut self, ctx: &Ctx) {
        for (z, n, t) in &ctx.grenz_warnungen {
            if !ctx.grenz_frei.contains(n) { self.warnings.push((*z, t.clone())); }
        }
    }

    fn bereich_beenden(&mut self, alt: usize, neu: usize, ctx: &Ctx) {
        self.grenz_warnungen_ausgeben(ctx);
        for n in ctx.local_slots.keys() {
            self.lokale_namen[neu].insert(n.to_lowercase());
        }
        self.aktueller_bereich = alt;
    }

    /// Bekommt ein DIM einen Slot? Skalar (primitiv ODER Klasse), nicht
    /// Array/Map/Struct (die haben eigene Init-Ops).
    /// Bekommt diese globale DIM einen Platz? Seit 2026-09-24 JEDE: Felder,
    /// Maps und Strukturen liefen bis dahin ueber ihren NAMEN (LOAD_NAME:
    /// Name als String, Hash-Suche, Typ-Klon -- ein globales Feld war
    /// gemessen 2,2x langsamer als ein lokales). Ein Erbe der Python-Laufzeit.
    /// Sie werden weiter unter dem Namen angelegt und dann per
    /// BIND_GLOBAL_SLOT in ihren Platz gehaengt (`stmt_dim`).
    fn is_slot_dim(&self, _type_name: &str, _array_dims: &Option<Vec<Node>>) -> bool {
        true
    }

    /// Nach einem Anlegen unter dem Namen: denselben Eintrag in den Platz haengen.
    fn bind_global(&mut self, name: &str, name_idx: i64) {
        if let Some(&slot) = self.global_slots.get(name) {
            self.ctx.emit(oc::BIND_GLOBAL_SLOT, json!([slot as i64, name_idx]));
        }
    }

    /// Pre-Pass: Top-Level-Globals (Skalar-DIM/CONST) -> Slot-Index.
    ///
    /// Erkennt dabei Namens-Kollisionen: ein als CONST/ENUM belegter Name darf
    /// NICHT zugleich eine Variable sein (und umgekehrt). Weil Drachenhauch
    /// Gross-/Kleinschreibung ignoriert, kollidiert `DIM mode` mit `ENUM Mode` --
    /// sonst gibt es erst zur Laufzeit das kryptische "CONST kann nicht
    /// ueberschrieben werden". Variable-vs-Variable (z.B. `DIM i` + `FOR i`) ist
    /// erlaubt und wird NICHT gemeldet.
    fn collect_globals(&mut self, stmts: &[Node]) -> CR {
        let mut var_like: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut const_like: HashMap<String, &'static str> = HashMap::new();
        self.collect_globals_in(stmts, &mut var_like, &mut const_like)
    }

    /// Der eigentliche Durchlauf. Die beiden Mengen fuer die
    /// Kollisions-Erkennung werden durchgereicht, damit ein `DIM` in einem
    /// Block gegen eine CONST WEITER OBEN geprueft wird -- mit je eigenen
    /// Mengen je Ebene faende der Durchlauf nur Kollisionen unter Geschwistern.
    fn collect_globals_in(&mut self, stmts: &[Node],
                          var_like: &mut std::collections::HashSet<String>,
                          const_like: &mut HashMap<String, &'static str>) -> CR {
        for s in stmts {
            let line = if let Node::Stmt { line, .. } = s { *line } else { 0 };
            // Hilfsausdruck: ein Variablen-Name darf nicht schon CONST/ENUM sein.
            for (name, kind) in collect_global_names(unwrap_stmt(s)) {
                if kind == "var" {
                    if let Some(ck) = const_like.get(&name) {
                        self.err_line = line;
                        return Err(name_clash_msg(&name, "eine Variable", ck));
                    }
                    var_like.insert(name);
                } else {
                    if var_like.contains(&name) {
                        self.err_line = line;
                        return Err(name_clash_msg(&name, kind, "eine Variable"));
                    }
                    const_like.insert(name, kind);
                }
            }
            match unwrap_stmt(s) {
                Node::Dim { name, type_name, array_dims } => {
                    self.global_vars.insert(name.clone());
                    self.merke_global_typ(name, type_name, array_dims);
                    if self.is_slot_dim(type_name, array_dims) { self.alloc_slot(name); }
                }
                Node::MultiDim { dims } => {
                    for d in dims {
                        if let Node::Dim { name, type_name, array_dims } = d {
                            self.global_vars.insert(name.clone());
                            self.merke_global_typ(name, type_name, array_dims);
                            if self.is_slot_dim(type_name, array_dims) { self.alloc_slot(name); }
                        }
                    }
                }
                Node::Const { name, type_name, value } => {
                    self.global_vars.insert(name.clone());
                    self.global_consts.insert(name.to_lowercase());
                    if let Some(t) = type_name {
                        self.merke_global_typ(name, t, &None);
                    }
                    self.alloc_slot(name);
                    // Zwei verschiedene Werte (CONST in zwei Zweigen): nie
                    // einsetzen.
                    let wert = self.konst_wert(type_name.as_deref(), value);
                    let key = name.to_lowercase();
                    let neu = match (self.konst_werte.get(&key), wert) {
                        (None, w) => w,
                        (Some(Some(alt)), Some(w)) if crate::value::value_eq(alt, &w) => Some(w),
                        _ => None,
                    };
                    self.konst_werte.insert(key, neu);
                }
                Node::For { var, .. } => {
                    self.global_vars.insert(var.clone());
                    self.merke_global_typ(var, "integer", &None);
                    self.alloc_slot(var);
                }
                // Die Laufvariable(n) von FOR EACH bekommen ebenfalls einen
                // Platz; ohne ihn liefen sie ueber den NAMEN (LOAD_NAME: Hash-
                // Suche je Zugriff), und eine Schleife damit liess sich nicht
                // in Maschinencode uebersetzen.
                Node::ForEach { var, var2, .. } => {
                    // Nur der Platz -- NICHT in `global_vars`: die Laufvariable
                    // verdeckt keinen Befehl gleichen Namens (`FOR EACH len IN
                    // ...` und darin `LEN(x)`, variable_wie_builtin.dhtest).
                    for n in [Some(var), var2.as_ref()].into_iter().flatten() {
                        self.alloc_slot(n);
                    }
                }
                Node::EnumDecl { name, members } => {
                    self.enum_werte.insert(name.to_lowercase(), (name.clone(),
                        members.iter().map(|(m, _)| m.clone()).collect()));
                    self.global_consts.insert(name.to_lowercase());
                    self.alloc_slot(name);
                }
                _ => {}
            }
            // In die Bloecke hinein. Drachenhauch kennt keine
            // Block-Gueltigkeit: ein `DIM` in einem `IF` auf oberster Ebene ist
            // genauso global wie eines daneben -- es muss also denselben Platz
            // bekommen, sonst laeuft es ueber den Namen und stolpert ueber
            // gleichnamige eingebaute Konstanten (`red`, `pi`, `key_space`).
            for blk in globale_unterbloecke(unwrap_stmt(s)) {
                self.collect_globals_in(blk, var_like, const_like)?;
            }
        }
        Ok(())
    }

    /// Der Wert einer CONST, wenn er beim Uebersetzen feststeht -- dann setzt
    /// `falten` ihn ein. Mit Typangabe nur, wenn der Wert dazu passt (eine
    /// Ganzzahl fuer FLOAT wird Kommazahl); alles andere bleibt der Laufzeit
    /// ueberlassen.
    fn konst_wert(&self, type_name: Option<&str>, value: &Node) -> Option<crate::value::Value> {
        use crate::value::Value as W;
        match (self.falten(value)?, type_name) {
            (v, None) => Some(v),
            (W::Int(i), Some("float")) => Some(W::Float(i as f64)),
            (v @ W::Int(_), Some("integer")) | (v @ W::Float(_), Some("float"))
            | (v @ W::Str(_), Some("string")) | (v @ W::Bool(_), Some("boolean")) => Some(v),
            _ => None,
        }
    }

    /// Darf hier in `name` geschrieben werden? Nicht in eine CONST dieses
    /// Unterprogramms. Zur Laufzeit ist sie ein gewoehnlicher lokaler Platz,
    /// darum muss JEDER Weg, der in einen Namen schreibt, hier vorbei:
    /// Zuweisung, FOR, FOR EACH, CATCH, INPUT, READ, Tupel, BYREF.
    fn pruefe_konst_ziel(&self, name: &str) -> CR {
        if self.ctx.ist_lokale_konst(name) { return Err(konst_ziel_msg(name)); }
        Ok(())
    }

    fn stmt(&mut self, s: &Node) -> CR {
        // Zeilen-Wrapper auspacken + aktuelle Quell-Zeile setzen (Stufe B);
        // alle folgenden emit() erben sie.
        if let Node::Stmt { line, body } = s {
            self.ctx.cur_line = *line;
            self.stmt_nr += 1;
            self.ctx.stmt_pfad.push(self.stmt_nr);
            let r = self.stmt(body);
            self.ctx.stmt_pfad.pop();
            // Erste fehlschlagende Statement-Zeile fuer die Fehlermeldung merken.
            if r.is_err() && self.err_line == 0 { self.err_line = *line; }
            return r;
        }
        match s {
            Node::Dim { name, type_name, array_dims } =>
                self.stmt_dim(name, type_name, array_dims),
            Node::MultiDim { dims } => {
                for d in dims { self.stmt(d)?; }
                Ok(())
            }
            Node::Const { name, type_name, value } =>
                self.stmt_const(name, type_name.as_deref(), value),
            Node::Assign { name, value } => {
                // Eine Zuweisung an eine Konstante faellt beim Uebersetzen auf,
                // nicht erst, wenn die Zeile laeuft (bis 2026-11-19 nur zur
                // Laufzeit, "CONST kann nicht ueberschrieben werden" -- `--check`
                // schwieg). Eine lokale Variable, ein Parameter oder ein Feld
                // gleichen Namens verdeckt die Konstante; dann ist es keine.
                if !self.ctx.local_slots.contains_key(name.as_str()) && !self.is_field(name)
                    && self.global_consts.contains(&name.to_lowercase()) {
                    return Err(konst_ziel_msg(name));
                }
                self.pruefe_konst_ziel(name)?;
                self.ctx.grenz_frei.insert(name.to_lowercase());
                if let Node::Call { callee, .. } = &**value {
                    if let Node::Identifier(n) = &**callee { self.pruefe_sub_als_wert(n)?; }
                }
                self.pruefe_zuweisung(name, value);
                // `x = x + e` (auch `x += e`) auf einen lokalen oder globalen
                // Platz: ein verschmolzener Befehl statt ADD + STORE, damit die
                // VM an eine Zeichenkette an Ort und Stelle anhaengen kann.
                // Sonst kopiert jedes Anhaengen den ganzen Text, und eine
                // Schleife, die einen Bericht zusammenbaut, wird quadratisch.
                //
                // Eine Kette `x = x + t1 + t2 + ...` ist fuer den Parser
                // `((x + t1) + t2) + ...` -- das erste `+` kopierte also wieder.
                // Ist t1 sicher Text und sind t2... schlichte Werte, rechnet sie
                // als `x + (t1 + t2 + ...)`: dasselbe Ergebnis (lauter
                // Zeichenketten-Verbindungen ohne Nebenwirkung, in derselben
                // Auswertungsreihenfolge), aber mit einem einzigen Anhaengen.
                let mut glieder: Vec<&Node> = Vec::new();
                let links = plus_kette(value, &mut glieder);
                if let (Node::Identifier(l), false) = (links, glieder.is_empty()) {
                    // Ein einzelnes Glied: die VM entscheidet zur Laufzeit, der
                    // Befehl rechnet genau wie ADD + STORE. Eine Kette formt der
                    // Compiler um -- das darf er nur, wenn auch `x` sicher Text
                    // ist (ein Objekt mit `OPERATOR +` saehe sonst ein anderes
                    // Argument).
                    let kette_ok = glieder.len() == 1
                        || (self.angesagter_typ(name).as_deref() == Some("string")
                            && self.ist_text(glieder[0])
                            && glieder[1..].iter().all(|g| self.ist_schlicht_statisch(g)));
                    if kette_ok {
                        if let Some((code, slot)) = self.add_store_ziel(name, l) {
                            self.expr(links)?;
                            self.expr(glieder[0])?;
                            for g in &glieder[1..] {
                                self.expr(g)?;
                                self.ctx.emit(oc::ADD, Value::Null);
                            }
                            self.ctx.emit(code, json!(slot));
                            return Ok(());
                        }
                    }
                    // `text = text + e` in einer Methode: ein Feld von Self.
                    if l == name && !self.ctx.local_slots.contains_key(name.as_str()) && self.is_field(name)
                        && self.anhaengen_lohnt(links, &glieder) {
                        self.anhaengen_rechnen(links, &glieder)?;
                        let idx = self.ctx.add_const(json!(name));
                        self.ctx.emit(oc::ADD_STORE_FIELD, json!(idx));
                        return Ok(());
                    }
                }
                self.expr(value)?;
                self.store_var(name);
                Ok(())
            }
            Node::Print { items, seps, newline } => {
                for it in items { self.expr(it)?; }
                // Arg: [count, newline, sep0, sep1, ...] -- sep_i = Trenner ZWISCHEN
                // item_i und item_{i+1} ("," -> Leerzeichen, ";" -> nichts).
                let mut arg = vec![json!(items.len()), json!(newline)];
                for s in seps { arg.push(json!(s)); }
                self.ctx.emit(oc::PRINT, json!(arg));
                Ok(())
            }
            Node::ExprStmt { expr } => {
                self.koroutine_verworfen(expr);
                // Ein Name ALLEIN als Anweisung (`CLS`, `FLIP`, `meineSub`): in
                // anderen BASICs ein Aufruf. Hier wurde daraus bisher still ein
                // geladener und weggeworfener Wert -- die SUB lief einfach nicht.
                // Ist der Name keine Variable, aber eine SUB/FUNCTION oder ein
                // Befehl, wird er aufgerufen.
                // Dasselbe fuer eine METHODE ohne Klammern (`spieler.springen`):
                // sonst entsteht eine gebundene Methode, die niemand ruft.
                if let Node::MemberAccess { target, name } = &**expr {
                    if let Some(klasse) = self.statischer_typ(target) {
                        let ist_methode = self.find_method_sig(&klasse, name).is_some()
                            && self.feld_typ(&klasse, name).is_none()
                            && !self.ist_property(&klasse, name);
                        if ist_methode {
                            self.expr_call(expr, &[])?;
                            self.ctx.emit(oc::POP, Value::Null);
                            return Ok(());
                        }
                    }
                }
                if let Node::Identifier(n) = &**expr {
                    let low = n.to_lowercase();
                    let ist_variable = self.ctx.local_slots.contains_key(n)
                        || self.is_field(n)
                        || self.global_vars.iter().any(|g| g.to_lowercase() == low);
                    if !ist_variable && low != "self"
                        && (self.fn_sigs.contains_key(&low)
                            || (!crate::vm::ist_vorbelegter_name(&low) && is_known_builtin(&low)
                                && !known_builtins().is_empty())) {
                        self.expr_call(expr, &[])?;
                        self.ctx.emit(oc::POP, Value::Null);
                        return Ok(());
                    }
                }
                self.expr(expr)?;
                self.ctx.emit(oc::POP, Value::Null);
                Ok(())
            }
            Node::If { condition, then_block, elseif_branches, else_block } =>
                self.stmt_if(condition, then_block, elseif_branches, else_block),
            Node::While { condition, body } => self.stmt_while(condition, body),
            Node::For { var, start, end, step, body } =>
                self.stmt_for(var, start, end, step, body),
            Node::Break => self.emit_break(),
            Node::Continue => self.emit_continue(),
            Node::Return(value) => {
                if self.ctx.is_main {
                    return Err("RETURN nur in SUB/FUNCTION".into());
                }
                match value {
                    Some(v) => {
                        if self.ctx.is_sub {
                            return Err("SUB darf RETURN nicht mit Wert verwenden".into());
                        }
                        self.warn_rueckgabe_typ(v);
                        // Rueckgabewert VOR dem Abraeumen berechnen: der
                        // FINALLY-Block laeuft danach, darf den Wert aber
                        // nicht mehr aendern -- `RETURN x` liefert x, auch
                        // wenn FINALLY x hinterher hochzaehlt.
                        self.expr(v)?;
                        self.try_abraeumen(0)?;
                        self.ctx.emit(oc::RETURN, Value::Null);
                    }
                    None => {
                        if !self.ctx.is_sub {
                            return Err("FUNCTION braucht einen Wert bei RETURN".into());
                        }
                        self.try_abraeumen(0)?;
                        self.ctx.emit(oc::RETURN_VOID, Value::Null);
                    }
                }
                Ok(())
            }
            Node::IndexAssign { target, indices, value } => {
                let ziel = Node::IndexAccess { target: target.clone(), indices: indices.clone() };
                if let Some(o) = self.struct_ort(&ziel) { return self.struct_schreiben(o?, value); }
                self.index_pruefen(target, indices);
                self.warn_typ_element(target, value);
                self.expr(target)?;
                for ix in indices { self.expr(ix)?; }
                // `c[i] = c[i] + e`: derselbe Code wie unten, nur ADD +
                // STORE_INDEX als ein Befehl (Anhaengen an Ort und Stelle).
                let mut glieder: Vec<&Node> = Vec::new();
                let links = plus_kette(value, &mut glieder);
                if let Node::IndexAccess { target: t2, indices: i2 } = links {
                    if !glieder.is_empty() && gleicher_ort(t2, target) && ort_rein(target)
                        && i2.len() == indices.len()
                        && i2.iter().zip(indices).all(|(a, b)| gleicher_ort(a, b) && ort_rein(b))
                        && self.anhaengen_lohnt(links, &glieder) {
                        self.anhaengen_rechnen(links, &glieder)?;
                        self.ctx.emit(oc::ADD_STORE_INDEX, json!(indices.len()));
                        return Ok(());
                    }
                }
                self.expr(value)?;
                self.ctx.emit(oc::STORE_INDEX, json!(indices.len()));
                Ok(())
            }
            Node::MemberAssign { target, name, value } => {
                let ziel = Node::MemberAccess { target: target.clone(), name: name.clone() };
                if let Some(o) = self.struct_ort(&ziel) {
                    let o = o?;
                    if !o.ganz { return self.struct_schreiben(o, value); }
                }
                self.pruefe_feld_zuweisung(target, name, value)?;
                self.expr(target)?;
                // `obj.x = obj.x + e`: wie bei IndexAssign.
                let mut glieder: Vec<&Node> = Vec::new();
                let links = plus_kette(value, &mut glieder);
                if let Node::MemberAccess { target: t2, name: n2 } = links {
                    if !glieder.is_empty() && n2 == name && gleicher_ort(t2, target) && ort_rein(target)
                        && self.anhaengen_lohnt(links, &glieder) {
                        self.anhaengen_rechnen(links, &glieder)?;
                        let idx = self.ctx.add_const(json!(name));
                        self.ctx.emit(oc::ADD_STORE_MEMBER, json!(idx));
                        return Ok(());
                    }
                }
                self.expr(value)?;
                let idx = self.ctx.add_const(json!(name));
                self.ctx.emit(oc::STORE_MEMBER, json!(idx));
                Ok(())
            }
            Node::EnumDecl { name, members } => self.stmt_enum(name, members),
            Node::Input { prompt, target } => self.stmt_input(prompt, target),
            Node::Data { .. } => Ok(()),     // Werte werden separat eingesammelt
            Node::Restore => { self.ctx.emit(oc::RESET_DATA_PTR, Value::Null); Ok(()) }
            Node::Read { targets } => {
                for t in targets {
                    self.ctx.emit(oc::PUSH_DATA, Value::Null);
                    self.emit_store_target(t)?;
                }
                Ok(())
            }
            Node::Select { subject, cases, else_block } =>
                self.stmt_select(subject, cases, else_block),
            Node::ForEach { var, var2, iterable, body } => {
                for n in [Some(var), var2.as_ref()].into_iter().flatten() { self.pruefe_konst_ziel(n)?; }
                self.stmt_foreach(var, var2.as_deref(), iterable, body)
            }
            Node::Repeat { body, condition } => self.stmt_repeat(body, condition),
            Node::Try { body, catch_var, catch_block, has_catch, finally_block } => {
                self.pruefe_konst_ziel(catch_var)?;
                self.stmt_try(body, catch_var, catch_block, *has_catch, finally_block)
            }
            Node::Throw { value, code } => {
                // Reihenfolge auf dem Stack: erst der Code (falls da), dann
                // die Meldung -- die VM nimmt sie in dieser Reihenfolge
                // wieder herunter.
                match code {
                    Some(c) => {
                        self.expr(c)?;
                        self.expr(value)?;
                        self.ctx.emit(oc::THROW, json!(2));
                    }
                    None => {
                        self.expr(value)?;
                        self.ctx.emit(oc::THROW, Value::Null);
                    }
                }
                Ok(())
            }
            Node::With { var_name, target, body } => self.stmt_with(var_name, target, body),
            Node::TupleAssign { targets, value } => {
                for t in targets { if let Node::Identifier(n) = t { self.ctx.grenz_frei.insert(n.to_lowercase()); } }
                self.stmt_tuple_assign(targets, value)
            }
            Node::DeclareLib { .. } => Err(
                "DECLARE ... LIB gehoert auf die oberste Ebene des Programms, nicht in ein Unterprogramm oder einen Block".into()),
            Node::StructLayout { .. } => Err(
                "STRUCT ... LAYOUT C gehoert auf die oberste Ebene des Programms, nicht in ein Unterprogramm oder einen Block".into()),
            Node::FunctionDecl { .. } | Node::SubDecl { .. } | Node::ClassDecl { .. } => Err(format!(
                "{} darf nicht innerhalb eines Unterprogramms oder Blocks stehen -- \
                 SUB, FUNCTION, CLASS und STRUCT gehoeren auf die oberste Ebene des Programms",
                other_name(s))),
            other => Err(format!("interner Fehler des Uebersetzers: die Anweisung {} kennt er nicht -- bitte als Fehler in dhrt melden",
                                 node_name(other))),
        }
    }

    fn known_elem(&self, t: &str) -> bool {
        self.is_known_value_type(t) || self.classes.contains_key(t)
    }

    /// Warnt, wenn eine lokale Variable eine Top-Level-Konstante verdeckt.
    ///
    /// Drachenhauch ignoriert Gross-/Kleinschreibung. Ein `DIM hoehe` in einer SUB
    /// verdeckt damit die Konstante `HOEHE` -- und weil das lautlos passiert,
    /// taucht der Fehler weit weg von der Ursache auf: `HOEHE - 54` wird zu
    /// `0.6 - 54`, und beschwert sich erst der Aufruf, dem man das Ergebnis
    /// weiterreicht ("erwartet INTEGER, erhalten FLOAT -53.4").
    ///
    /// Bewusst nur eine WARNUNG: Verdecken ist erlaubt und manchmal gewollt.
    fn warn_shadowed_const(&mut self, name: &str) {
        if self.ctx.is_main { return; }
        let klein = name.to_lowercase();
        if !self.global_consts.contains(&klein) { return; }
        // Nicht zweimal fuer denselben Namen in derselben Funktion melden.
        if self.ctx.local_slots.contains_key(name) { return; }
        self.warnings.push((self.ctx.cur_line, format!(
            "Lokale Variable '{}' verdeckt die gleichnamige Konstante -- Drachenhauch ignoriert Gross-/Kleinschreibung. Innerhalb dieser Funktion meint der Name ab hier die Variable, nicht die Konstante.", name)));
    }

    /// Dasselbe fuer einen PARAMETER und ein Klassenfeld. Beide verdecken die
    /// Konstante im ganzen Rumpf, und bis 2026-11-07 meldete das niemand:
    /// `CONST N = 10` und `FUNCTION summe(n AS INTEGER) ... RETURN n + N`
    /// rechnete still `n + n` (Circuit Runner, Kometen und Glutfaden sind
    /// genau daran je einmal gestolpert). `zeile` = Kopfzeile der Funktion
    /// bzw. der Klasse -- ein Parameter hat keine eigene.
    fn warn_verdeckt(&mut self, name: &str, zeile: u32, wer: &str, wo: &str) {
        if !self.global_consts.contains(&name.to_lowercase()) { return; }
        self.warnings.push((zeile, format!(
            "{} '{}' verdeckt die gleichnamige Konstante -- Drachenhauch ignoriert Gross-/Kleinschreibung. {}", wer, name, wo)));
    }

    /// Typ so schreiben, wie er im Quelltext steht (`array:INTEGER` ->
    /// `ARRAY OF INTEGER`) -- die interne Schreibweise sagt einem Nutzer nichts.
    /// Wie die LAUFZEIT den Typ eines Wertes nennt ("erhalten ..."): ein Feld
    /// heisst dort ARRAY, eine MAP MAP -- ohne Elementtyp, anders als im
    /// Quelltext. Die Warnungen zitieren die Laufzeitmeldung woertlich.
    fn laufzeit_erhalten(t: &str, ziel: &str) -> String {
        // An ein Feld nennt die Laufzeit den Elementtyp mit (coerce_array).
        if (t.starts_with("array:") && ziel.starts_with("array:")) || (t.starts_with("map:") && ziel.starts_with("map:")) {
            return Self::typ_klartext(t);
        }
        if t.starts_with("map:") { return "MAP".into(); }
        if t.starts_with("array:") { return "ARRAY".into(); }
        if t.starts_with("map:") { return "MAP".into(); }
        t.to_uppercase()
    }

    fn typ_klartext(t: &str) -> String {
        // Dieselbe Schreibweise wie die Laufzeit (`vm_helfer::typ_lesbar`,
        // rekursiv): bis 2026.53 sagte --check "ARRAY OF ARRAY:INTEGER", die
        // Laufzeit "ARRAY OF ARRAY OF INTEGER" (Bericht A20.2).
        crate::vm::typ_lesbar(t)
    }

    /// Zweites DIM desselben Namens mit ANDEREM Typ melden.
    ///
    /// Beide Ebenen schlucken das bisher stillschweigend, mit verschiedenen
    /// Folgen: im Hauptprogramm gewinnt die zuletzt ausgefuehrte Deklaration
    /// (die Variable wechselt zur Laufzeit den Typ), in einer Funktion die
    /// ERSTE (`declare_local` liefert den vorhandenen Slot zurueck und
    /// verwirft den neuen Typ). In beiden Faellen ist der Name einfach doppelt
    /// vergeben -- fast immer ein Versehen, und der Fehler faellt erst weit
    /// entfernt auf ("Array-Index muss INTEGER sein, erhalten FLOAT").
    ///
    /// Bewusst nur eine WARNUNG. Mit GLEICHEM Typ meldet sich ein zweites DIM
    /// nur, wenn es eine ANDERE Anweisung ist (ein DIM im Schleifenkoerper ist
    /// eine) und der Block des ersten es umschliesst -- siehe `dim_noch_offen`.
    /// Der statische Typ eines Ausdrucks -- nur wo er ZWEIFELSFREI feststeht.
    ///
    /// Absichtlich lueckenhaft: `None` heisst "weiss ich nicht", und darauf
    /// wird nie eine Meldung gestuetzt. Lieber ein Fehler bleibt unentdeckt,
    /// als dass ein laufendes Programm angestrichen wird -- eine Pruefung, die
    /// falschen Alarm gibt, wird abgeschaltet und findet dann gar nichts mehr.
    ///
    /// Bewusst NICHT erfasst: Builtin-Aufrufe. Ihre Rueckgabetypen stehen nur
    /// in `builtin_index.json`, und der wird von Hand gepflegt -- ein
    /// veralteter Eintrag dort wuerde hier zu einer falschen Meldung, statt
    /// wie bei der Argumentzahl bloss zu einer fehlenden.
    fn statischer_typ(&self, n: &Node) -> Option<String> {
        let t = match n {
            Node::NumberLit(NumV::Float(_)) => "float".to_string(),
            Node::NumberLit(NumV::Int(_)) => "integer".to_string(),
            Node::StringLit(_) => "string".to_string(),
            Node::BoolLit(_) => "boolean".to_string(),
            Node::TupleLit { .. } => "tuple".to_string(),
            // Comprehensions liefern ein TUPLE (Liste/Menge) bzw. eine MAP.
            Node::ListComp { .. } | Node::SetComp { .. } => "tuple".to_string(),
            Node::New { class_name, .. } => class_name.clone(),
            Node::Identifier(name) => self.angesagter_typ(name)?,
            Node::MemberAccess { target, name } => {
                let ziel = self.statischer_typ(target)?;
                // Nur echte Felder -- eine PROPERTY laeuft durch User-Code,
                // ihren Typ verspricht der Getter, nicht das Feld dahinter.
                if self.ist_property(&ziel, name) { return None; }
                self.feld_typ(&ziel, name)?
            }
            // Ein Element traegt den Typ seines Feldes bzw. seiner MAP --
            // ohne das ging der Typ hinter `m.farben[i]` verloren, und ein
            // Tippfehler im Feld danach blieb ungemeldet.
            Node::IndexAccess { target, indices } => {
                let ziel = self.statischer_typ(target)?;
                if let Some(e) = ziel.strip_prefix("array:") { e.to_string() }
                else if let Some(e) = ziel.strip_prefix("map:") {
                    if indices.len() != 1 { return None; }
                    e.to_string()
                } else if ziel == "string" && indices.len() == 1 { ziel }
                else { return None; }
            }
            Node::UnaryOp { op, operand } => match op.as_str() {
                "not" => "boolean".to_string(),
                "bnot" => "integer".to_string(),
                "-" | "+" => {
                    let t = self.statischer_typ(operand)?;
                    if t == "integer" || t == "float" { t } else { return None; }
                }
                _ => return None,
            },
            Node::IsTyp { .. } => "boolean".to_string(),
            Node::Call { callee, args } => match array_of_type_typ(callee, args) {
                Some(typ) => format!("array:{}", typ.to_lowercase()),
                None => self.aufruf_rueckgabe_text(callee)?,
            },
            Node::BinaryOp { op, left, right } => match op.as_str() {
                "=" | "<>" | "<" | ">" | "<=" | ">=" | "and" | "or" | "in" =>
                    "boolean".to_string(),
                "band" | "bor" | "bxor" | "shl" | "shr" => "integer".to_string(),
                // `/` liefert IMMER eine Kommazahl; fuer ganzzahlig gibt es `\`.
                "/" => "float".to_string(),
                "\\" | "mod" => "integer".to_string(),
                "+" | "-" | "*" | "^" => {
                    let (l, r) = (self.statischer_typ(left)?, self.statischer_typ(right)?);
                    let zahl = |t: &str| t == "integer" || t == "float";
                    match op.as_str() {
                        // `"ab" + "cd"` und `"-" * 40` sind beide gueltig und
                        // liefern einen STRING.
                        "+" if l == "string" && r == "string" => "string".to_string(),
                        "*" if (l == "string" && r == "integer")
                            || (l == "integer" && r == "string") => "string".to_string(),
                        _ if zahl(&l) && zahl(&r) =>
                            if l == "float" || r == "float" { "float".to_string() }
                            else { "integer".to_string() },
                        // Alles Weitere kann eine ueberladene OPERATOR-Methode
                        // sein -- deren Rueckgabetyp steht hier nicht fest.
                        _ => return None,
                    }
                }
                _ => return None,
            },
            _ => return None,
        };
        if t.is_empty() || t == "any" { None } else { Some(t) }
    }

    /// Der Typ, den ein Ausdruck ZUR LAUFZEIT hat -- fuer den Code, nicht
    /// fuer Meldungen (M1, `docs/intern/entwurf-maschinencode.md`). Anders als
    /// `statischer_typ` muss hier jede Aussage stimmen; `Typ::Unbekannt` ist
    /// immer erlaubt. Belegt wird das mit `DHRT_CHECK_TYPES=1`: dann steht
    /// hinter jedem getypten Ausdruck eine Probe (`TYP_PRUEFEN`).
    ///
    /// Zwei Stellen, an denen `statischer_typ` fuer Warnungen bewusst
    /// vereinfacht und die hier genau sein muessen: `/` und `^` auf zwei
    /// INTEGER liefern je nach Wert INTEGER oder FLOAT (`Typ::Zahl`), und
    /// `AND`/`OR` liefern einen der beiden Werte, keinen Wahrheitswert.
    pub(crate) fn typ_von(&self, n: &Node) -> Typ {
        let angabe = |t: &str| Typ::aus_angabe(t, &|k| self.classes.contains_key(k));
        match n {
            Node::NumberLit(NumV::Float(_)) => Typ::Float,
            Node::NumberLit(NumV::Int(_)) => Typ::Int,
            Node::StringLit(_) => Typ::Str,
            Node::BoolLit(_) => Typ::Bool,
            Node::TupleLit { .. } | Node::ListComp { .. } | Node::SetComp { .. } => Typ::Tupel,
            Node::ArrayLit(_) => Typ::Feld(Box::new(Typ::Unbekannt)),
            Node::MapLit { .. } | Node::DictComp { .. } => Typ::Map(Box::new(Typ::Unbekannt)),
            Node::New { class_name, .. } if self.classes.contains_key(class_name) =>
                Typ::Klasse(class_name.clone()),
            Node::IsTyp { .. } => Typ::Bool,
            Node::Identifier(name) => match self.angesagter_typ(name) {
                Some(t) => angabe(&t),
                None => Typ::Unbekannt,
            },
            Node::TernaryExpr { then_expr, else_expr, .. } =>
                self.typ_von(then_expr).verbinden(&self.typ_von(else_expr)),
            Node::UnaryOp { op, operand } => match op.as_str() {
                "not" => Typ::Bool,
                "bnot" => Typ::Int,
                "-" | "+" => {
                    let t = self.typ_von(operand);
                    if t.ist_zahl() { t } else { Typ::Unbekannt }
                }
                _ => Typ::Unbekannt,
            },
            Node::BinaryOp { op, left, right } => {
                let (l, r) = (self.typ_von(left), self.typ_von(right));
                // Mit einem unbekannten Glied kann ein OPERATOR einer Klasse
                // mitreden -- dann steht auch `<` nicht fest.
                let bekannt = |t: &Typ| !matches!(t, Typ::Unbekannt | Typ::Klasse(_));
                match op.as_str() {
                    "and" | "or" => l.verbinden(&r),
                    "in" => Typ::Bool,
                    "band" | "bor" | "bxor" | "shl" | "shr" | "\\" => Typ::Int,
                    "=" | "<>" | "<" | ">" | "<=" | ">=" =>
                        if bekannt(&l) && bekannt(&r) { Typ::Bool } else { Typ::Unbekannt },
                    "+" if l == Typ::Str && r == Typ::Str => Typ::Str,
                    "*" if (l == Typ::Str && r == Typ::Int) || (l == Typ::Int && r == Typ::Str) => Typ::Str,
                    "+" | "-" | "*" | "mod" => l.rechnen(&r),
                    // `/` ist immer eine Kommazahl (seit 2026-09-24).
                    "/" => if l.ist_zahl() && r.ist_zahl() { Typ::Float } else { Typ::Unbekannt },
                    "^" => match l.rechnen(&r) {
                        Typ::Int => Typ::Zahl,
                        t => t,
                    },
                    _ => Typ::Unbekannt,
                }
            }
            Node::IndexAccess { target, indices } => match self.typ_von(target) {
                Typ::Str if indices.len() == 1 => Typ::Str,
                Typ::Feld(e) => *e,
                Typ::Map(e) if indices.len() == 1 => *e,
                _ => Typ::Unbekannt,
            },
            Node::SliceAccess { target, .. } => match self.typ_von(target) {
                t @ (Typ::Str | Typ::Feld(_)) => t,
                _ => Typ::Unbekannt,
            },
            Node::MemberAccess { target, name } => match self.typ_von(target) {
                Typ::Klasse(k) => {
                    if self.ist_property(&k, name) {
                        self.methode_rueckgabe(&k, &format!("__get_{}", name.to_lowercase()))
                    } else {
                        self.feld_typ(&k, name).map_or(Typ::Unbekannt, |t| angabe(&t))
                    }
                }
                _ => Typ::Unbekannt,
            },
            Node::Call { callee, args } if array_of_type_typ(callee, args).is_some() => {
                let typ = array_of_type_typ(callee, args).unwrap_or_default().to_lowercase();
                Typ::Feld(Box::new(angabe(&typ)))
            }
            Node::Call { callee, args } => match &**callee {
                Node::MemberAccess { target, name } => match self.typ_von(target) {
                    Typ::Klasse(k) => self.methode_rueckgabe(&k, name),
                    _ => Typ::Unbekannt,
                },
                Node::Identifier(f) => {
                    // Eine Variable dieses Namens (FUNCREF, oder eine, die
                    // heisst wie ein Builtin) -- lieber nichts sagen.
                    if self.ctx.local_slots.contains_key(f.as_str())
                        || self.global_slots.contains_key(f.as_str()) || self.is_field(f) {
                        return Typ::Unbekannt;
                    }
                    let low = f.to_lowercase();
                    if let Some(k) = self.ctx.current_class.as_deref() {
                        if self.resolve_method(k, f) || self.resolve_method(k, &low) {
                            return self.methode_rueckgabe(k, f);
                        }
                    }
                    if let Some(d) = self.ffi_decls.get(&low) {
                        return if d.rueck.is_empty() { Typ::Unbekannt } else { angabe(&d.rueck) };
                    }
                    match self.fn_sigs.get(f.as_str()).or_else(|| self.fn_sigs.get(&low)) {
                        Some(sig) if sig.is_coroutine || sig.return_type.is_empty() => Typ::Unbekannt,
                        Some(sig) => angabe(&sig.return_type),
                        None if low == "rnd" && args.is_empty() => Typ::Float,
                        None => match crate::typen::builtin_typ(&low) {
                            // ABS behaelt den Typ seines Arguments.
                            Some(Typ::Zahl) if low == "abs" => match args.first().map(|a| self.typ_von(a)) {
                                Some(t) if t.ist_zahl() => t,
                                _ => Typ::Unbekannt,
                            },
                            Some(t) => t,
                            None => Typ::Unbekannt,
                        },
                    }
                }
                _ => Typ::Unbekannt,
            },
            _ => Typ::Unbekannt,
        }
    }

    /// Ein Index, der sicher eine Kommazahl ist, bricht beim Laufen immer ab
    /// ("Array-Index muss INTEGER sein"). Seit `/` immer FLOAT liefert
    /// (2026-09-24), ist `feld[n / 2]` genau so ein Fall -- vorher lief er,
    /// solange die Division aufging. Die Warnung findet ihn vor dem Lauf.
    fn index_pruefen(&mut self, target: &Node, indices: &[Node]) {
        // Ein fester Index ausserhalb fester Grenzen (`tage[0]` bei
        // `DIM tage[1 TO 31]`). Eine Warnung, kein Fehler: dazwischen kann das
        // Feld ersetzt worden sein, auf einem Weg, den der Uebersetzer nicht
        // sieht (BYREF, eine SUB).
        if let Node::Identifier(name) = target {
            if let Some(gr) = self.ctx.feste_grenzen.get(&name.to_lowercase()).cloned() {
                if gr.len() == indices.len() {
                    for (k, (ix, &(lo, hi))) in indices.iter().zip(gr.iter()).enumerate() {
                        if let Some(crate::value::Value::Int(i)) = self.falten(ix) {
                            if i < lo || i > hi {
                                let text = if gr.len() > 1 {
                                    format!("Index {} liegt ausserhalb [{}..{}] in Dimension {} von '{}' -- das bricht beim Laufen ab, solange das Feld so angelegt bleibt",
                                            i, lo, hi, k + 1, name)
                                } else {
                                    format!("Index {} liegt ausserhalb [{}..{}] von '{}' -- das bricht beim Laufen ab, solange das Feld so angelegt bleibt",
                                            i, lo, hi, name)
                                };
                                let zeile = self.ctx.cur_line;
                                self.ctx.grenz_warnungen.push((zeile, name.to_lowercase(), text));
                                break;
                            }
                        }
                    }
                }
            }
        }
        for ix in indices {
            if self.typ_von(ix) == Typ::Float {
                let mit_teilung = matches!(ix, Node::BinaryOp { op, .. } if op == "/");
                self.warnings.push((self.ctx.cur_line, format!(
                    "Der Index ist eine Kommazahl -- das bricht beim Laufen ab ('Array-Index muss INTEGER sein').{}",
                    if mit_teilung { " `/` liefert immer FLOAT; ganzzahlig teilt `\\`." }
                    else { " Mit INT() abschneiden oder ROUND() runden." })));
            }
        }
    }

    /// Rueckgabetyp einer Methode, die an einer als `klasse` angesagten Stelle
    /// gerufen wird. Eine Abkoemmlingin kann sie ueberschreiben -- steht dort
    /// ein anderer Typ, weiss man es erst zur Laufzeit.
    fn methode_rueckgabe(&self, klasse: &str, m: &str) -> Typ {
        match self.methode_rueckgabe_text(klasse, m) {
            Some(t) => Typ::aus_angabe(&t, &|k| self.classes.contains_key(k)),
            None => Typ::Unbekannt,
        }
    }

    /// Der angesagte Rueckgabetyp einer Methode, wie ihn `klasse` sieht --
    /// nur, wenn jede Ueberschreibung darunter dasselbe verspricht (sonst
    /// None). Keine Coroutine, kein SUB.
    fn methode_rueckgabe_text(&self, klasse: &str, m: &str) -> Option<String> {
        let low = m.to_lowercase();
        let sig_in = |ci: &ClassInfo| ci.method_sigs.get(m).or_else(|| ci.method_sigs.get(&low))
            .map(|s| (s.is_coroutine, s.return_type.clone()));
        // Die Fassung, die `klasse` selbst sieht (entlang der Vorfahren) ...
        let mut eigene = None;
        let mut cur = Some(klasse.to_string());
        while let Some(cn) = cur {
            let Some(ci) = self.classes.get(&cn) else { break };
            if let Some(s) = sig_in(ci) { eigene = Some(s); break; }
            cur = if ci.parent_name.is_empty() { None } else { Some(ci.parent_name.clone()) };
        }
        let eigene = eigene?;
        // ... und jede Ueberschreibung darunter muss dasselbe versprechen.
        for (name, ci) in &self.classes {
            if name != klasse && self.stammt_ab(name, klasse) {
                if let Some(s) = sig_in(ci) {
                    if s.0 != eigene.0 || !s.1.eq_ignore_ascii_case(&eigene.1) { return None; }
                }
            }
        }
        if eigene.0 || eigene.1.is_empty() || eigene.1 == "any" { return None; }
        Some(eigene.1)
    }

    /// Der angesagte Rueckgabetyp eines Aufrufs einer EIGENEN Funktion oder
    /// Methode (fuer `statischer_typ`, also die Warnungen). Die Laufzeit
    /// wandelt jedes RETURN auf diesen Typ, darum gilt er fuer das Ergebnis.
    /// Befehle und FUNCREF-Variablen: None.
    fn aufruf_rueckgabe_text(&self, callee: &Node) -> Option<String> {
        let t = match callee {
            Node::Identifier(f) => {
                if self.ctx.local_slots.contains_key(f.as_str())
                    || self.global_slots.contains_key(f.as_str()) || self.is_field(f) {
                    return None;
                }
                let low = f.to_lowercase();
                if let Some(k) = self.ctx.current_class.as_deref() {
                    if self.resolve_method(k, f) || self.resolve_method(k, &low) {
                        return self.methode_rueckgabe_text(k, f).map(|t| self.typ_norm(&t));
                    }
                }
                if let Some(d) = self.ffi_decls.get(&low) {
                    if d.rueck.is_empty() { return None; }
                    d.rueck.clone()
                } else {
                    let sig = self.fn_sigs.get(f.as_str()).or_else(|| self.fn_sigs.get(&low))?;
                    if sig.is_coroutine || sig.return_type.is_empty() { return None; }
                    sig.return_type.clone()
                }
            }
            Node::MemberAccess { target, name } => {
                let k = self.statischer_typ(target)?;
                if !self.classes.contains_key(&k) { return None; }
                self.methode_rueckgabe_text(&k, name)?
            }
            _ => return None,
        };
        if t.is_empty() || t == "any" { None } else { Some(self.typ_norm(&t)) }
    }

    /// Stammt `kind` von `basis` ab (oder ist es dieselbe Klasse)?
    fn stammt_ab(&self, kind: &str, basis: &str) -> bool {
        let mut cur = Some(kind.to_string());
        let mut gesehen = 0;
        while let Some(cn) = cur {
            if cn == basis { return true; }
            // Zyklen sind an anderer Stelle ein Fehler; hier trotzdem eine
            // Reissleine, damit eine Pruefung nie haengt.
            gesehen += 1;
            if gesehen > 64 { return false; }
            cur = match self.classes.get(&cn) {
                Some(ci) if !ci.parent_name.is_empty() => Some(ci.parent_name.clone()),
                _ => None,
            };
        }
        // Eine Schnittstelle "erbt" man durch die Zusage (IMPLEMENTS), auch
        // ueber eine Vorfahrin oder eine Schnittstelle, die von ihr erbt.
        self.ist_schnittstelle(basis) && self.zusagen(kind).iter().any(|s| s == basis)
    }

    /// Ist `name` eine Schnittstelle (`INTERFACE`)?
    fn ist_schnittstelle(&self, name: &str) -> bool {
        self.classes.get(name).is_some_and(|c| c.is_interface)
    }

    /// Alle Schnittstellen, die `klasse` zusagt -- selbst oder ueber eine
    /// Vorfahrin, samt den Schnittstellen, von denen diese erben. Bei einer
    /// Schnittstelle die, von denen sie erbt (ohne sie selbst).
    fn zusagen(&self, klasse: &str) -> Vec<String> {
        let mut offen: Vec<String> = Vec::new();
        let mut cur = Some(klasse.to_string());
        let mut tiefe = 0;
        while let Some(cn) = cur {
            let Some(ci) = self.classes.get(&cn) else { break };
            offen.extend(ci.interfaces.iter().cloned());
            tiefe += 1;
            cur = if ci.parent_name.is_empty() || tiefe > 64 { None } else { Some(ci.parent_name.clone()) };
        }
        let mut raus: Vec<String> = Vec::new();
        while let Some(s) = offen.pop() {
            if s == klasse || raus.contains(&s) || raus.len() > 256 { continue; }
            if let Some(si) = self.classes.get(&s) { offen.extend(si.interfaces.iter().cloned()); }
            raus.push(s);
        }
        raus
    }

    /// Kann ein Objekt zugleich `a` und `b` sein? Unter Klassen heisst das:
    /// eine stammt von der anderen ab. Mit einer Schnittstelle genuegt eine
    /// Klasse, die beides ist -- `CLASS Kreis EXTENDS Form IMPLEMENTS
    /// Zeichenbar` macht aus einer Variable `AS Form` ein moegliches
    /// Zeichenbar.
    fn verwandt(&self, a: &str, b: &str) -> bool {
        self.stammt_ab(a, b) || self.stammt_ab(b, a)
            || ((self.ist_schnittstelle(a) || self.ist_schnittstelle(b))
                && self.classes.iter().any(|(k, ci)| !ci.is_interface && self.stammt_ab(k, a) && self.stammt_ab(k, b)))
    }

    /// Stimmt die Form zweier Koepfe ueberein (Parameterzahl und -typen,
    /// BYREF, SUB oder FUNCTION und Rueckgabetyp)? Die Parameternamen
    /// duerfen abweichen.
    fn gleiche_form(&self, a: &FnSig, b: &FnSig) -> bool {
        let t = |x: &str| {
            let n = self.typ_norm(x).to_lowercase();
            if n.is_empty() { "any".to_string() } else { n }
        };
        a.n_params == b.n_params && a.is_variadic == b.is_variadic
            && a.param_byref == b.param_byref
            && a.param_types.iter().zip(&b.param_types).all(|(x, y)| t(x) == t(y))
            && a.return_type.is_empty() == b.return_type.is_empty()
            && (a.return_type.is_empty() || t(&a.return_type) == t(&b.return_type))
    }

    /// Ein Kopf, wie man ihn schreibt -- fuer die Meldungen zu Schnittstellen.
    fn kopf_text(&self, m: &str, sig: &FnSig) -> String {
        let params: Vec<String> = sig.param_names.iter().enumerate().map(|(i, n)| {
            let t = sig.param_types.get(i).map(|t| t.as_str()).unwrap_or("");
            let byref = if sig.param_byref.get(i).copied().unwrap_or(false) { "BYREF " } else { "" };
            if t.is_empty() || t.eq_ignore_ascii_case("any") { format!("{}{}", byref, n) }
            else { format!("{}{} AS {}", byref, n, Self::typ_klartext(&self.typ_norm(t))) }
        }).collect();
        let (art, name) = if let Some(p) = m.strip_prefix("__get_") { ("PROPERTY GET", p) }
            else if let Some(p) = m.strip_prefix("__set_") { ("PROPERTY SET", p) }
            else if sig.return_type.is_empty() { ("SUB", m) } else { ("FUNCTION", m) };
        let rueck = if sig.return_type.is_empty() { String::new() }
            else { format!(" AS {}", Self::typ_klartext(&self.typ_norm(&sig.return_type))) };
        format!("{} {}({}){}", art, name, params.join(", "), rueck)
    }

    /// Ein Mitglied, wie es im Quelltext heisst (`__get_name` ist die
    /// PROPERTY `name`).
    fn mitglied_anzeige(m: &str) -> String {
        match m.strip_prefix("__get_").or_else(|| m.strip_prefix("__set_")) {
            Some(p) => format!("PROPERTY {}", p),
            None => m.to_string(),
        }
    }

    /// Nach dem Registrieren aller Klassen: stimmen die Schnittstellen?
    ///
    /// Genannt werden duerfen nur Schnittstellen (und eine Klasse erbt nie
    /// von einer), eine Schnittstelle bekommt die Koepfe ihrer Eltern dazu,
    /// und jede fertige Klasse hat jeden zugesagten Kopf in genau der Form.
    /// Eine Klasse mit offenem ABSTRACT darf den Rest ihren Unterklassen
    /// lassen -- die erben die Zusage und werden selbst geprueft.
    fn schnittstellen_pruefen(&mut self, reihe: &[(String, u32)]) -> Result<(), String> {
        let gross = |n: &str| Self::typ_klartext(n);
        for (name, zeile) in reihe {
            let Some(ci) = self.classes.get(name) else { continue };
            for s in &ci.interfaces {
                let fehler = match self.classes.get(s) {
                    Some(si) if si.is_interface => None,
                    Some(_) if ci.is_interface => Some(format!(
                        "INTERFACE {} EXTENDS {}: {} ist keine Schnittstelle -- eine Schnittstelle erbt nur von Schnittstellen",
                        gross(name), gross(s), gross(s))),
                    Some(_) => Some(format!(
                        "CLASS {} IMPLEMENTS {}: {} ist keine Schnittstelle -- von einer Klasse erbt man mit EXTENDS",
                        gross(name), gross(s), gross(s))),
                    None => {
                        let namen: Vec<String> = self.classes.iter().filter(|(_, c)| c.is_interface)
                            .map(|(n, _)| n.clone()).collect();
                        let hinweis = match Self::naechster_name(s, &namen) {
                            Some(v) => format!(" Meintest du '{}'?", v),
                            None => String::new(),
                        };
                        Some(format!("Schnittstelle '{}' nicht gefunden (hinter {} von {}).{}",
                            s, if ci.is_interface { "EXTENDS" } else { "IMPLEMENTS" }, gross(name), hinweis))
                    }
                };
                if let Some(f) = fehler { self.err_line = *zeile; return Err(f); }
            }
            if !ci.is_interface && !ci.parent_name.is_empty() && self.ist_schnittstelle(&ci.parent_name) {
                self.err_line = *zeile;
                return Err(format!(
                    "CLASS {} EXTENDS {}: {} ist eine Schnittstelle -- die sagt eine Klasse mit IMPLEMENTS zu: CLASS {} IMPLEMENTS {}",
                    gross(name), gross(&ci.parent_name), gross(&ci.parent_name), gross(name), gross(&ci.parent_name)));
            }
        }
        // Zyklen: INTERFACE A EXTENDS B / INTERFACE B EXTENDS A.
        for (name, zeile) in reihe {
            if !self.ist_schnittstelle(name) { continue; }
            let mut offen: Vec<String> = self.classes[name].interfaces.clone();
            let mut gesehen: Vec<String> = Vec::new();
            while let Some(s) = offen.pop() {
                if s == *name {
                    self.err_line = *zeile;
                    return Err(format!("Zyklische Vererbung: Schnittstelle {} erbt ueber EXTENDS von sich selbst", gross(name)));
                }
                if gesehen.contains(&s) { continue; }
                if let Some(si) = self.classes.get(&s) { offen.extend(si.interfaces.iter().cloned()); }
                gesehen.push(s);
            }
        }
        // Eine Schnittstelle bekommt die Koepfe ihrer Eltern; derselbe Name
        // in verschiedener Form ist ein Fehler.
        for (name, zeile) in reihe {
            if !self.ist_schnittstelle(name) { continue; }
            let mut koepfe: Vec<(String, FnSig, String)> = self.classes[name].method_sigs.iter()
                .map(|(m, s)| (m.clone(), s.clone(), name.clone())).collect();
            koepfe.sort_by(|a, b| a.0.cmp(&b.0));
            let mut eltern = self.zusagen(name);
            eltern.sort();
            for e in &eltern {
                let mut ihre: Vec<(&String, &FnSig)> = self.classes[e].method_sigs.iter().collect();
                ihre.sort_by(|a, b| a.0.cmp(b.0));
                for (m, sig) in ihre {
                    match koepfe.iter().find(|k| k.0 == *m) {
                        Some(k) if !self.gleiche_form(&k.1, sig) => {
                            self.err_line = *zeile;
                            return Err(format!(
                                "INTERFACE {}: {} steht in {} und {} in verschiedener Form -- {} / {}",
                                gross(name), Self::mitglied_anzeige(m), gross(&k.2), gross(e),
                                self.kopf_text(m, &k.1), self.kopf_text(m, sig)));
                        }
                        Some(_) => {}
                        None => koepfe.push((m.clone(), sig.clone(), e.clone())),
                    }
                }
            }
            let props: Vec<String> = eltern.iter().flat_map(|e| self.classes[e].property_set.clone()).collect();
            let ci = self.classes.get_mut(name).unwrap();
            for (m, sig, _) in koepfe {
                if !ci.method_sigs.contains_key(&m) {
                    ci.abstracts.insert(m.clone());
                    ci.method_sigs.insert(m, sig);
                }
            }
            for p in props { if !ci.property_set.contains(&p) { ci.property_set.push(p); } }
        }
        // Jede Klasse haelt, was sie zusagt.
        for (name, zeile) in reihe {
            let Some(ci) = self.classes.get(name) else { continue };
            if ci.is_interface || ci.is_struct { continue; }
            let zusagen = self.zusagen(name);
            if zusagen.is_empty() { continue; }
            let abstrakt = !self.offene_abstracts(name).is_empty();
            for s in &zusagen {
                // Wer die Zusage gibt: die Klasse selbst oder eine Vorfahrin,
                // direkt oder ueber eine Schnittstelle, die von `s` erbt.
                let mut wer = (name.clone(), s.clone());
                let mut cur = Some(name.clone());
                'suche: while let Some(cn) = cur {
                    let Some(c) = self.classes.get(&cn) else { break };
                    for d in &c.interfaces {
                        if d == s || self.zusagen(d).contains(s) { wer = (cn.clone(), d.clone()); break 'suche; }
                    }
                    cur = if c.parent_name.is_empty() { None } else { Some(c.parent_name.clone()) };
                }
                let mut koepfe: Vec<(&String, &FnSig)> = self.classes[s].method_sigs.iter().collect();
                koepfe.sort_by(|a, b| a.0.cmp(b.0));
                let mut fehler = None;
                for (m, soll) in koepfe {
                    match self.find_method_sig(name, m) {
                        Some(ist) if !self.gleiche_form(soll, ist) => {
                            fehler = Some(format!("{}.{} passt nicht zu {} -- verlangt: {}, steht da: {}",
                                gross(name), Self::mitglied_anzeige(m), gross(&wer.1),
                                self.kopf_text(m, soll), self.kopf_text(m, ist)));
                        }
                        Some(_) => {}
                        None if abstrakt => {}
                        None => {
                            fehler = Some(if wer.0 == *name {
                                format!("{} sagt {} zu, aber {} fehlt -- verlangt: {}",
                                    gross(name), gross(&wer.1), Self::mitglied_anzeige(m), self.kopf_text(m, soll))
                            } else {
                                format!("{} sagt ueber {} {} zu, aber {} fehlt -- verlangt: {}",
                                    gross(name), gross(&wer.0), gross(&wer.1), Self::mitglied_anzeige(m), self.kopf_text(m, soll))
                            });
                        }
                    }
                    if fehler.is_some() { break; }
                }
                if let Some(f) = fehler { self.err_line = *zeile; return Err(f); }
            }
        }
        Ok(())
    }

    /// Hat `klasse` selbst (oder eine Vorfahrin) dieses Mitglied?
    fn hat_mitglied(&self, klasse: &str, name: &str) -> bool {
        self.feld_typ(klasse, name).is_some()
            || self.ist_property(klasse, name)
            || self.resolve_method(klasse, name)
    }

    /// Kann `objekt.name` ueberhaupt jemals aufgehen, wenn `objekt` als
    /// `klasse` angesagt ist?
    ///
    /// Geerbte Mitglieder deckt `hat_mitglied` ab (die Suche laeuft nach
    /// oben). Der zweite Teil ist der wichtige: eine als Basisklasse angesagte
    /// Variable darf zur Laufzeit eine ABGELEITETE halten --
    ///
    ///     DIM t AS Tier
    ///     t = NEW Hund()
    ///     t.belle()          ' gibt es nur bei Hund, und ist trotzdem richtig
    ///
    /// -- deshalb zaehlt jede Klasse mit, die von `klasse` abstammt. Ohne das
    /// wuerde die Pruefung genau den Code anstreichen, fuer den es Vererbung
    /// gibt.
    fn mitglied_moeglich(&self, klasse: &str, name: &str) -> bool {
        if self.hat_mitglied(klasse, name) { return true; }
        // Ueber eine Schnittstelle gibt es nur, was sie verspricht.
        if self.ist_schnittstelle(klasse) { return false; }
        self.classes.keys().any(|k| self.stammt_ab(k, klasse) && self.hat_mitglied(k, name))
    }

    /// Alle Mitglieder, die bei `klasse` (samt Vorfahren und Erbinnen) in Frage
    /// kaemen -- Grundlage fuer den "meintest du"-Hinweis.
    fn bekannte_mitglieder(&self, klasse: &str) -> Vec<String> {
        let mut raus: Vec<String> = Vec::new();
        let schnittstelle = self.ist_schnittstelle(klasse);
        for (k, _) in self.classes.iter() {
            if schnittstelle && k != klasse { continue; }
            if !(self.stammt_ab(klasse, k) || self.stammt_ab(k, klasse)) { continue; }
            let Some(ci) = self.classes.get(k) else { continue };
            raus.extend(ci.fields.iter().map(|f| f.name.clone()));
            raus.extend(ci.method_sigs.keys().cloned());
            raus.extend(ci.property_set.iter().cloned());
        }
        raus.sort();
        raus.dedup();
        raus
    }

    /// Was ein Objekt der Klasse `klasse` hat: Felder, PROPERTYs und
    /// Methoden, die eigenen zuerst, dann die geerbten (eine Ueberschreibung
    /// verdeckt die Fassung weiter oben). Fuer Hover und Vervollstaendigung.
    fn mitglied_fund(&self, klasse: &str) -> MitgliedFund {
        let mut mitglieder: Vec<Mitglied> = Vec::new();
        let mut gesehen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut cur = Some(klasse.to_string());
        while let Some(cn) = cur {
            let Some(ci) = self.classes.get(&cn) else { break };
            for f in &ci.fields {
                if !gesehen.insert(f.name.to_lowercase()) { continue; }
                let typ = if f.array_dims.is_empty() { f.type_name.clone() } else { format!("array:{}", f.type_name) };
                mitglieder.push(Mitglied { name: f.name.clone(), art: "feld", typ: Self::typ_klartext(&typ),
                                           parameter: Vec::new(), von: ci.name.clone() });
            }
            for p in &ci.property_set {
                if !gesehen.insert(p.clone()) { continue; }
                let typ = self.methode_rueckgabe_text(&cn, &format!("__get_{}", p)).unwrap_or_default();
                mitglieder.push(Mitglied { name: p.clone(), art: "property", typ: Self::typ_klartext(&typ),
                                           parameter: Vec::new(), von: ci.name.clone() });
            }
            let mut methoden: Vec<(&String, &FnSig)> = ci.method_sigs.iter()
                .filter(|(n, _)| !n.starts_with("__")).collect();
            methoden.sort_by(|a, b| a.0.cmp(b.0));
            for (n, sig) in methoden {
                if !gesehen.insert(n.to_lowercase()) { continue; }
                let rueck = if sig.return_type.is_empty() { String::new() } else { Self::typ_klartext(&sig.return_type) };
                let parameter = sig.param_names.iter().zip(sig.param_types.iter())
                    .map(|(pn, pt)| (pn.clone(), if pt.is_empty() || pt == "any" { String::new() } else { Self::typ_klartext(pt) }))
                    .collect();
                mitglieder.push(Mitglied { name: n.clone(), art: if rueck.is_empty() { "sub" } else { "function" },
                                           typ: rueck, parameter, von: ci.name.clone() });
            }
            cur = if ci.parent_name.is_empty() { None } else { Some(ci.parent_name.clone()) };
        }
        MitgliedFund { klasse: klasse.to_string(), mitglieder }
    }

    /// Ist `name` bei `class_name` (oder weiter oben) eine PROPERTY?
    fn ist_property(&self, class_name: &str, name: &str) -> bool {
        let klein = name.to_lowercase();
        let mut cur = Some(class_name.to_string());
        while let Some(cn) = cur {
            let Some(ci) = self.classes.get(&cn) else { return false };
            if ci.property_set.contains(&klein) { return true; }
            cur = if ci.parent_name.is_empty() { None } else { Some(ci.parent_name.clone()) };
        }
        false
    }

    /// Warnt, wenn eine Kommazahl an eine ganzzahlige Variable geht.
    ///
    /// Zur Laufzeit ist die Regel WERTbasiert ("passt verlustfrei?"), deshalb
    /// laeuft `n = f * 2.0` bei f = 1.5 anstandslos durch und bricht bei
    /// f = 1.6 ab. Statisch entscheidbar ist das nicht -- eine Warnung ist
    /// darum das staerkste, was hier ehrlich geht; ein Fehler wuerde
    /// funktionierende Programme abweisen.
    ///
    /// Der Anlass: im Einsteigerbuch ist genau dieser Abbruch fuenfmal
    /// angefallen, und `--check` hat jedes Mal geschwiegen -- die Pruefung sah
    /// den Text, der Fehler hing am Wert. Fuer die entscheidbaren Faelle muss
    /// sie nicht schweigen.
    fn warn_komma_an_ganzzahl(&mut self, ziel_typ: &str, ziel: &str, wert: &Node) {
        let Some(hinweis) = self.komma_an_ganzzahl(ziel_typ, wert) else { return };
        let zeile = self.ctx.cur_line;
        self.warnings.push((zeile, format!(
            "'{}' ist als INTEGER angesagt, rechts steht eine Kommazahl. Das bricht beim Laufen ab, sobald der Wert nicht ganzzahlig ist ('passt nicht verlustfrei in INTEGER').{}", ziel, hinweis)));
    }

    /// Geht hier sicher eine Kommazahl an ein INTEGER-Ziel? Dann der Hinweis
    /// fuer die Meldung, sonst None. Gemeinsam fuer Zuweisung, RETURN und
    /// Argumente -- an allen drei Stellen wandelt die Laufzeit mit derselben
    /// wertabhaengigen Regel um.
    ///
    /// Steckt ein `/` im Rechenausdruck (auch tiefer, `(a / b) * 100`), ist
    /// fast immer die alte Ganzzahl-Division gemeint: dann der Hinweis auf
    /// `\`. Ein `/` in einem Aufruf (`INT(a / b) * 1.5`) zaehlt nicht -- dort
    /// ist es nicht der Grund fuer die Kommazahl.
    fn komma_an_ganzzahl(&self, ziel_typ: &str, wert: &Node) -> Option<&'static str> {
        if ziel_typ != "integer" { return None; }
        if self.statischer_typ(wert).as_deref() != Some("float") { return None; }
        fn mit_teilung(n: &Node) -> bool {
            match n {
                Node::BinaryOp { op, left, right } =>
                    op == "/" || mit_teilung(left) || mit_teilung(right),
                Node::UnaryOp { operand, .. } => mit_teilung(operand),
                _ => false,
            }
        }
        Some(if mit_teilung(wert) { " Fuer ganzzahlige Division `\\` statt `/` nehmen." }
             else { " Mit INT() abschneiden oder ROUND() runden." })
    }

    /// Kann ein Wert vom Typ `quelle` NIEMALS in ein Ziel vom Typ `ziel`?
    ///
    /// Das ist genau die Regel aus `coerce()` in vm.rs, nur statisch gelesen --
    /// beide muessen dasselbe sagen, sonst warnt der Compiler vor Code, der
    /// laeuft (oder schweigt zu Code, der abbricht):
    ///
    ///   * INTEGER/FLOAT nehmen nur Zahlen (FLOAT->INTEGER ist WERTabhaengig
    ///     und laeuft ueber `warn_komma_an_ganzzahl`, nicht hier).
    ///   * STRING/BOOLEAN/TUPLE/FUNCREF nehmen ausschliesslich ihresgleichen.
    ///   * Eine Klasse nimmt NIL und Instanzen ihrer selbst oder einer
    ///     Unterklasse (`value::klasse_pruefen`, seit 2026-10-22). Sicher nie
    ///     passt eine Zahl, ein Text oder ein Wahrheitswert -- und eine Klasse,
    ///     die mit dem Ziel gar nicht verwandt ist. Steht die Quelle ueber dem
    ///     Ziel (`h = tierVariable` bei `DIM h AS Hund`), kann es ein Hund
    ///     sein; das entscheidet erst die Laufzeit.
    ///   * Alles Uebrige (MAP, ARRAY, Modul-Typen) reicht die Laufzeit
    ///     durch -- dort waere eine Meldung "bricht ab" schlicht unwahr.
    ///     ARRAY hat zwar eine eigene Pruefung (`coerce_array`), die aber ein
    ///     frisches Zahlen-Literal an ein FLOAT-Ziel noch umbaut; das ist
    ///     statisch nicht sauber zu trennen und bleibt darum aussen vor.
    fn passt_nie(&self, quelle: &str, ziel: &str) -> bool {
        let zahl = |t: &str| t == "integer" || t == "float";
        match ziel {
            "integer" | "float" => !zahl(quelle),
            "string" | "boolean" | "tuple" | "funcref" | "coroutine" => quelle != ziel,
            z if self.classes.contains_key(z) => match quelle {
                "integer" | "float" | "string" | "boolean" => true,
                q if self.classes.contains_key(q) => !self.verwandt(q, z),
                _ => false,
            },
            z => match (z.strip_prefix("array:"), z.strip_prefix("map:")) {
                (Some(e), _) => self.feld_passt_nie(quelle, e, "array:"),
                (_, Some(e)) => self.feld_passt_nie(quelle, e, "map:"),
                _ => false,
            },
        }
    }

    /// Ein Feld von Ganzzahlen, das schon einem NAMEN gehoert, an ein ARRAY OF
    /// FLOAT: die Laufzeit baut nur ein frisches Feld um (ein Literal, ein
    /// Ergebnis), eines hinter einer Variable bricht ab. Darum nur bei einem
    /// Namen oder Feld eines Objekts -- `f = [1, 2]` bleibt still.
    fn ganzzahlfeld_an_float(quelle: &str, ziel: &str, wert: &Node) -> bool {
        ((quelle == "array:integer" && ziel == "array:float") || (quelle == "map:integer" && ziel == "map:float"))
            && matches!(wert, Node::Identifier(_) | Node::MemberAccess { .. })
    }

    /// Ein Wert vom Typ `quelle` an ein `ARRAY OF e` bzw. eine `MAP OF e`
    /// (`art` "array:" oder "map:"; coerce_array/coerce_map in vm.rs). Ein
    /// Feld behaelt zur Laufzeit seinen Elementtyp; eine Variable `AS ARRAY
    /// OF Hund` kann ein Feld von Hunden halten, eines einer Unterklasse,
    /// oder ein ungetyptes, dessen Elemente beim Zuweisen geprueft wurden.
    /// Gewarnt wird nur, wo keiner dieser Faelle passt. Fuer eine MAP gilt
    /// dasselbe mit ihren Werten.
    fn feld_passt_nie(&self, quelle: &str, e: &str, art: &str) -> bool {
        let wert = |t: &str| matches!(t, "integer" | "float" | "string" | "boolean");
        let bekannt = |t: &str| wert(t) || self.classes.contains_key(t);
        if !bekannt(e) { return false; }
        match quelle.strip_prefix(art) {
            Some(q) => {
                if !bekannt(q) || q == e { return false; }
                // Ein frisches Feld von Ganzzahlen wird an FLOAT umgebaut.
                if q == "integer" && e == "float" { return false; }
                // Herauf geht immer, herunter haengt am Inhalt.
                if self.classes.contains_key(q) && self.classes.contains_key(e) {
                    return !self.verwandt(q, e);
                }
                true
            }
            // Nicht dieselbe Art: eine Zahl, ein Text, ein Objekt, ein Feld
            // an eine MAP oder eine MAP an ein Feld passen nie. Ein Tupel an
            // ein Feld wird umgebaut (`coerce_array`), an eine MAP nicht.
            None => bekannt(quelle) || (quelle == "tuple" && art == "map:")
                || quelle.starts_with("map:") || quelle.starts_with("array:"),
        }
    }

    /// Was die Laufzeit in ihrer Meldung als erwartet nennt -- bei einer
    /// Klasse mit dem Zusatz, den `value::klasse_pruefen` schreibt.
    fn erwartet_text(&self, ziel: &str) -> String {
        if ziel.starts_with("array:") || ziel.starts_with("map:") { return Self::typ_klartext(ziel); }
        if self.ist_schnittstelle(ziel) {
            let n = crate::namensraum::lesbar_text(&ziel.to_uppercase());
            format!("{} (eine Klasse mit IMPLEMENTS {})", n, n)
        } else if self.classes.contains_key(ziel) {
            format!("{} (oder eine Unterklasse)", crate::namensraum::lesbar_text(&ziel.to_uppercase()))
        } else {
            ziel.to_uppercase()
        }
    }

    /// Ein Hinweis, der zum Paar passt -- eine Meldung ohne Ausweg ist halb so
    /// viel wert wie eine mit.
    fn typ_hinweis(quelle: &str, ziel: &str) -> &'static str {
        match (quelle, ziel) {
            (q, "string") if q == "integer" || q == "float" =>
                " Mit STR$() in Text umwandeln.",
            ("string", z) if z == "integer" || z == "float" =>
                " Mit VAL() in eine Zahl umwandeln.",
            (_, "boolean") =>
                " Ein Vergleich wie `x > 0` liefert einen BOOLEAN.",
            ("boolean", z) if z == "integer" || z == "float" =>
                " BOOLEAN ist in Drachenhauch keine Zahl -- mit IIF(b, 1, 0) umwandeln.",
            ("array:integer", "array:float") =>
                " Umgebaut wird nur ein frisches Feld; sonst ARRAY_MAP(feld, FUNCTION(x) FLT(x)) oder gleich ein ARRAY OF FLOAT.",
            ("map:integer", "map:float") =>
                " Umgebaut wird nur eine frische MAP; sonst gleich eine MAP OF FLOAT anlegen.",
            (q, z) if q.starts_with("map:") && z.starts_with("map:") =>
                " Eine MAP nimmt nur MAPs ihres Werttyps oder einer Unterklasse davon.",
            (q, z) if q.starts_with("array:") && z.starts_with("array:") =>
                " Ein Feld nimmt nur Felder seines Elementtyps oder einer Unterklasse davon; ARRAY_OF_TYPE holt die passenden Elemente heraus.",
            _ => "",
        }
    }

    /// Warnt, wenn an dieser Zuweisung ein Typ steht, den das Ziel nie annimmt.
    ///
    /// Anders als die Kommazahl-Warnung ist das nicht wertabhaengig: `s = 5`
    /// bei `DIM s AS STRING` bricht ab, sobald die Zeile laeuft -- immer.
    /// Trotzdem zunaechst eine WARNUNG und kein Fehler, denn das Risiko liegt
    /// hier nicht in der Regel, sondern in der Herleitung: `statischer_typ` ist
    /// neu. Ein Fehler wuerde einen Herleitungs-Irrtum zu einem Programm
    /// machen, das sich nicht mehr uebersetzen laesst.
    fn warn_typ_zuweisung(&mut self, ziel_typ: &str, ziel: &str, wert: &Node) {
        let Some(quelle) = self.statischer_typ(wert) else { return };
        if !self.passt_nie(&quelle, ziel_typ) && !Self::ganzzahlfeld_an_float(&quelle, ziel_typ, wert) { return; }
        let zeile = self.ctx.cur_line;
        let erwartet = self.erwartet_text(ziel_typ);
        self.warnings.push((zeile, format!(
            "'{}' ist als {} angesagt, rechts steht {}. Das bricht beim Laufen ab ('erwartet {}, erhalten {}').{}",
            ziel, Self::typ_klartext(ziel_typ), Self::typ_klartext(&quelle),
            erwartet, Self::laufzeit_erhalten(&quelle, ziel_typ),
            Self::typ_hinweis(&quelle, ziel_typ))));
    }

    /// Wie `warn_typ_zuweisung`, fuer ein Element: `m["x"] = bild` bei
    /// `DIM m AS MAP OF STRING` bricht beim Laufen ab ("Zuweisung in die MAP:
    /// erwartet STRING, erhalten IMAGE"), `--check` schwieg bis 2026.60
    /// (Bildzwilling, Befund 13). Felder (`ARRAY OF T`) gehen durch dasselbe
    /// `coerce` wie Variablen, MAPs auch -- `passt_nie` gilt fuer beide.
    fn warn_typ_element(&mut self, target: &Node, wert: &Node) {
        let Some(t) = self.statischer_typ(target) else { return };
        let elem = match (t.strip_prefix("array:"), t.strip_prefix("map:")) {
            (Some(e), _) | (_, Some(e)) => e.to_string(),
            _ => return,
        };
        if elem.is_empty() || elem == "any" { return; }
        let Some(quelle) = self.statischer_typ(wert) else { return };
        if !self.passt_nie(&quelle, &elem) { return; }
        let wer = match target {
            Node::Identifier(n) => format!("'{}'", n),
            Node::MemberAccess { name, .. } => format!("'{}'", name),
            // `a[0][1] = x`: ohne Namen keine gute Meldung -- still.
            _ => return,
        };
        let zeile = self.ctx.cur_line;
        let erwartet = self.erwartet_text(&elem);
        self.warnings.push((zeile, format!(
            "{} ist als {} angesagt, ein Element bekommt hier {}. Das bricht beim Laufen ab ('erwartet {}, erhalten {}').{}",
            wer, Self::typ_klartext(&t), Self::typ_klartext(&quelle),
            erwartet, Self::laufzeit_erhalten(&quelle, &elem),
            Self::typ_hinweis(&quelle, &elem))));
    }

    /// Beide Zuweisungs-Pruefungen an einer Stelle -- sie schliessen einander
    /// aus (FLOAT an INTEGER ist wertabhaengig, alles andere nicht).
    fn pruefe_zuweisung(&mut self, ziel: &str, wert: &Node) {
        let Some(ziel_typ) = self.angesagter_typ(ziel) else { return };
        self.warn_komma_an_ganzzahl(&ziel_typ, ziel, wert);
        self.warn_typ_zuweisung(&ziel_typ, ziel, wert);
    }

    /// Warnt, wenn `objekt.name` bei keiner in Frage kommenden Klasse
    /// existiert -- der klassische Tippfehler im Feldnamen.
    ///
    /// Bewusst nur eine Warnung, obwohl der Aufruf zur Laufzeit sicher
    /// abbricht: die Herleitung des Empfaenger-Typs ist neu, und ein Irrtum
    /// darin soll kein Programm unuebersetzbar machen.
    fn warn_unbekanntes_mitglied(&mut self, target: &Node, name: &str, ist_aufruf: bool) -> Result<(), String> {
        let Some(klasse) = self.statischer_typ(target) else { return Ok(()) };
        // Nur echte Klassen/Structs -- STRING/ARRAY/MAP haben ihre eigene
        // Methoden-Tabelle, Modul-Typen ihre eigenen Builtins.
        if !self.classes.contains_key(&klasse) { return Ok(()); }
        // Der Editor fragt, was hinter `objekt.` steht (Hover,
        // Vervollstaendigung): an der Marke die Klasse samt Mitgliedern.
        if name == MITGLIED_MARKE {
            if MITGLIED_FUND.with(|f| matches!(*f.borrow(), Some(None))) {
                let fund = self.mitglied_fund(&klasse);
                MITGLIED_FUND.with(|f| *f.borrow_mut() = Some(Some(fund)));
            }
            return Ok(());
        }
        // Alle Methodenaufrufe einer Pruefung auf einmal (CODE_METHOD_CALLS$):
        // die Parameternamen der IDE kaemen sonst je Aufruf aus einem
        // eigenen Uebersetzungslauf.
        if ist_aufruf && METHODEN_AUFRUFE.with(|a| a.borrow().is_some()) {
            // Die Klasse, in der die Methode STEHT (bei geerbten die Vorfahrin).
            let mut von = Some(klasse.clone());
            while let Some(k) = von.clone() {
                let Some(ci) = self.classes.get(&k) else { von = None; break };
                if ci.method_sigs.contains_key(name) { break; }
                von = if ci.parent_name.is_empty() { None } else { Some(ci.parent_name.clone()) };
            }
            if let (Some(von), Some(sig)) = (von, self.find_method_sig(&klasse, name)) {
                let eintrag = (self.ctx.cur_line, name.to_string(), von, sig.param_names.clone());
                METHODEN_AUFRUFE.with(|a| if let Some(l) = a.borrow_mut().as_mut() { l.push(eintrag); });
            }
        }
        if self.mitglied_moeglich(&klasse, name) { return Ok(()); }
        if self.ist_schnittstelle(&klasse) {
            // Ueber eine Schnittstelle ist der Zugriff kein Tippfehler-
            // Verdacht, sondern sicher falsch: sie verspricht nur ihre Koepfe.
            let hinweis = match Self::naechster_name(name, &self.bekannte_mitglieder(&klasse)) {
                Some(v) => format!(" Meintest du '{}'?", v),
                None => String::new(),
            };
            return Err(format!(
                "{} hat kein Mitglied '{}' -- ueber eine Schnittstelle sind nur ihre Methoden und PROPERTYs erreichbar.{}",
                Self::typ_klartext(&klasse), name, hinweis));
        }
        let was = if ist_aufruf { "Diese Methode" } else { "Dieses Feld" };
        let hinweis = match Self::naechster_name(name, &self.bekannte_mitglieder(&klasse)) {
            Some(v) => format!(" Meintest du '{}'?", v),
            None => String::new(),
        };
        let zeile = self.ctx.cur_line;
        self.warnings.push((zeile, format!(
            "{} hat kein Mitglied '{}' -- weder {} selbst noch eine ihrer Eltern- oder Kindklassen. {} gibt es nicht, der Zugriff bricht beim Laufen ab.{}",
            Self::typ_klartext(&klasse), name, Self::typ_klartext(&klasse), was, hinweis)));
        Ok(())
    }

    /// Der aehnlichste aus `kandidaten` -- oder None, wenn keiner nah genug
    /// ist. Ein Vorschlag, der danebenliegt, ist schlimmer als keiner; die
    /// Regeln dafuer stehen in `aehnlich.rs` und gelten auch fuer unbekannte
    /// BEFEHLE (eine Quelle, sonst schlaegt derselbe Dreher hier und dort
    /// verschieden an).
    fn naechster_name(gesucht: &str, kandidaten: &[String]) -> Option<String> {
        crate::aehnlich::vorschlaege(gesucht, kandidaten.iter().map(|k| k.as_str()))
            .into_iter().next()
    }

    /// Warnt, wenn ein `RETURN` einen Typ liefert, den der angesagte
    /// Rueckgabetyp nie annimmt.
    ///
    /// Die Laufzeit wandelt den Rueckgabewert auf den angesagten Typ um -- es
    /// ist wieder dieselbe Regel wie bei einer Zuweisung, nur an der dritten
    /// Stelle, an der sie gilt.
    fn warn_rueckgabe_typ(&mut self, wert: &Node) {
        let ziel = self.ctx.return_type.clone();
        if ziel.is_empty() || ziel == "any" { return; }
        // FLOAT an eine FUNCTION ... AS INTEGER: wertabhaengig wie bei der
        // Zuweisung. `RETURN n / 2` bricht bei ungeradem n ab -- und bei
        // geradem liefert es still den Kommawert, wo alter Code mit `/` als
        // Ganzzahl-Division etwas anderes meinte.
        if let Some(hinweis) = self.komma_an_ganzzahl(&ziel, wert) {
            let zeile = self.ctx.cur_line;
            self.warnings.push((zeile, format!(
                "Diese Funktion ist als INTEGER angesagt, hinter RETURN steht eine Kommazahl. Das bricht beim Laufen ab, sobald der Wert nicht ganzzahlig ist ('passt nicht verlustfrei in INTEGER').{}", hinweis)));
            return;
        }
        let Some(quelle) = self.statischer_typ(wert) else { return };
        if !self.passt_nie(&quelle, &ziel) && !Self::ganzzahlfeld_an_float(&quelle, &ziel, wert) { return; }
        let zeile = self.ctx.cur_line;
        let erwartet = self.erwartet_text(&ziel);
        self.warnings.push((zeile, format!(
            "Diese Funktion ist als {} angesagt, hier steht {} hinter RETURN. Das bricht beim Laufen ab ('erwartet {}, erhalten {}').{}",
            Self::typ_klartext(&ziel), Self::typ_klartext(&quelle),
            erwartet, Self::laufzeit_erhalten(&quelle, &ziel),
            Self::typ_hinweis(&quelle, &ziel))));
    }

    /// Warnt, wenn eine typisierte FUNCTION ueberhaupt kein `RETURN` mit Wert
    /// enthaelt.
    ///
    /// Sie liefert dann still NIL -- und NIL ist kein INTEGER. Das ist ein Loch
    /// im Typsystem selbst, kein blosser fehlender Hinweis: der Aufrufer
    /// bekommt einen Wert, den seine eigene Ansage ausschliesst, und merkt es
    /// erst weiter unten (oder gar nicht, wenn er ihn nur weiterreicht).
    ///
    /// Bewusst KEINE Pfad-Analyse ("kann das Ende erreicht werden?"): ein
    /// `RETURN` in jedem IF-Zweig ist gueltig, und wer das falsch beurteilt,
    /// meldet richtigen Code. Gemeldet wird nur, wo es GAR KEIN RETURN gibt --
    /// dieser Fall ist ohne Zweifel falsch.
    ///
    /// Ausgenommen: Coroutinen (ihr RETURN ist laut Sprachdoku freiwillig),
    /// angekuendigte ABSTRACT-Methoden (die haben absichtlich keinen Rumpf)
    /// und Ruempfe mit einem THROW -- eine Funktion, die immer wirft, kommt
    /// nie ans Ende und braucht darum kein RETURN.
    fn warn_fehlendes_return(&mut self, name: &str, rt: &str, body: &[Node], zeile: u32) {
        if rt.is_empty() || rt == "any" { return; }
        if body.is_empty() { return; }
        if body_has_yield(body) { return; }
        if any_stmt(body, &|n| matches!(n, Node::Return(Some(_)) | Node::Throw { .. })) { return; }
        self.warnings.push((zeile, format!(
            "'{}' ist als {} angesagt, hat aber kein einziges RETURN mit Wert. Die Funktion liefert damit still NIL -- und NIL ist kein {}. Der Fehler faellt erst beim Aufrufer auf.",
            name, Self::typ_klartext(rt), rt.to_uppercase())));
    }

    /// Argumenttypen an einer AUFRUFstelle pruefen.
    ///
    /// Die Laufzeit wandelt jedes Argument auf den angesagten Parametertyp um
    /// ("Parameter: Erwartet INTEGER, erhalten STRING") -- es gilt also
    /// dieselbe Regel wie bei einer Zuweisung, und dieselben Luecken
    /// (Referenz-Typen reicht coerce() durch, FLOAT->INTEGER ist wertabhaengig
    /// und bleibt der Kommazahl-Warnung ueberlassen).
    ///
    /// `wo` ist der Name, wie er in der Meldung stehen soll -- bei einer
    /// Methode also `Klasse.Methode`, damit klar ist, welche gemeint ist.
    /// Liefert die Meldungen, statt sie selbst abzulegen: der Aufrufer haelt
    /// die Signatur aus `self.fn_sigs`/`method_sigs` in der Hand, und die ist
    /// eine Ausleihe von `self` -- `self.warnings` liesse sich daneben nicht
    /// veraendern.
    fn arg_warnungen(&self, wo: &str, sig: &FnSig, args: &[Node]) -> Vec<(u32, String)> {
        let mut raus = Vec::new();
        // Der variadische Sammel-Parameter bekommt ein TUPLE, nicht den Typ
        // der Einzelwerte -- alles ab seiner Position bleibt aussen vor.
        let grenze = if sig.is_variadic { sig.n_params.saturating_sub(1) }
                     else { sig.n_params };
        for (i, a) in args.iter().enumerate() {
            let (idx, wert) = match a {
                Node::NamedArg { name, value } => {
                    match sig.param_names.iter().position(|p| *p == name.to_lowercase()) {
                        Some(j) => (j, value.as_ref()),
                        None => continue,     // meldet resolve_args_with_sig als Fehler
                    }
                }
                _ => (i, a),
            };
            if idx >= grenze { continue; }
            let Some(ziel_typ) = sig.param_types.get(idx) else { continue };
            if ziel_typ.is_empty() || ziel_typ == "any" { continue; }
            let pname = sig.param_names.get(idx).cloned().unwrap_or_default();
            if let Some(hinweis) = self.komma_an_ganzzahl(ziel_typ, wert) {
                raus.push((self.ctx.cur_line, format!(
                    "{}: Parameter '{}' ist als INTEGER angesagt, hier steht eine Kommazahl. Das bricht beim Laufen ab, sobald der Wert nicht ganzzahlig ist ('passt nicht verlustfrei in INTEGER').{}",
                    wo, pname, hinweis)));
                continue;
            }
            let Some(quelle) = self.statischer_typ(wert) else { continue };
            if !self.passt_nie(&quelle, ziel_typ) && !Self::ganzzahlfeld_an_float(&quelle, ziel_typ, wert) { continue; }
            raus.push((self.ctx.cur_line, format!(
                "{}: Parameter '{}' ist als {} angesagt, hier steht {}. Das bricht beim Laufen ab ('erwartet {}, erhalten {}').{}",
                wo, pname, Self::typ_klartext(ziel_typ), Self::typ_klartext(&quelle),
                self.erwartet_text(ziel_typ), Self::laufzeit_erhalten(&quelle, ziel_typ),
                Self::typ_hinweis(&quelle, ziel_typ))));
        }
        raus
    }

    /// Dasselbe fuer `objekt.feld = wert`. Auch hier wandelt die Laufzeit den
    /// Wert auf den angesagten Feldtyp um ("Zuweisung an p.name: Erwartet
    /// STRING, erhalten INTEGER"), die Regel ist also dieselbe.
    ///
    /// PROPERTYs bleiben aussen vor: dort laeuft der Wert durch einen Setter,
    /// dessen Parameter-Typ etwas anderes sein darf als das Feld dahinter.
    fn pruefe_feld_zuweisung(&mut self, target: &Node, feld: &str, wert: &Node) -> Result<(), String> {
        self.warn_unbekanntes_mitglied(target, feld, false)?;
        let Some(klasse) = self.statischer_typ(target) else { return Ok(()) };
        if self.ist_property(&klasse, feld) { return Ok(()); }
        let Some(ziel_typ) = self.feld_typ(&klasse, feld) else { return Ok(()) };
        if ziel_typ.is_empty() || ziel_typ == "any" { return Ok(()); }
        let name = match target {
            // `Self` schreibt der Lexer klein -- in der Meldung soll der Name
            // so dastehen, wie er im Quelltext steht.
            Node::Identifier(o) if o == "self" => format!("Self.{}", feld),
            Node::Identifier(o) => format!("{}.{}", o, feld),
            _ => feld.to_string(),
        };
        self.warn_komma_an_ganzzahl(&ziel_typ, &name, wert);
        self.warn_typ_zuweisung(&ziel_typ, &name, wert);
        Ok(())
    }

    /// Zweites DIM desselben Namens (Gross-/Kleinschreibung zaehlt nicht).
    /// Mit ANDEREM Typ ist es ein Fehler: es gibt nur EINE Variable, einer
    /// der beiden Zwecke bekommt den falschen Typ und bricht erst beim
    /// Laufen ab -- bis 2026-10 war das nur eine Warnung, und die ging in
    /// langer Ausgabe unter (Funkenflug: `DIM pd AS Dokument` und
    /// `DIM pD AS Bauteil`, danach "Feld 'x' existiert nicht"). Mit GLEICHEM
    /// Typ bleibt es eine Warnung.
    fn pruefe_dim_typ_wechsel(&mut self, name: &str, eff_type: &str) -> CR {
        let klein = name.to_lowercase();
        let zeile = self.ctx.cur_line;
        match self.ctx.dim_types.get(&klein) {
            Some((alt, alt_zeile)) if alt != eff_type => {
                let (alt, alt_zeile) = (alt.clone(), *alt_zeile);
                let wo = if self.ctx.is_main { "Das Hauptprogramm kennt" }
                         else { "Diese Funktion kennt" };
                let alt_stelle = self.wo(alt_zeile);
                return Err(format!(
                    "'{}' wurde in {} schon als {} angelegt, hier als {}. {} nur EINE Variable dieses Namens (Gross-/Kleinschreibung zaehlt nicht) -- einer der beiden Verwendungszwecke bekommt den falschen Typ. Zweiten Namen vergeben.",
                    name, alt_stelle, Self::typ_klartext(&alt), Self::typ_klartext(eff_type), wo));
            }
            // Derselbe Typ in einer ANDEREN Zeile: zwei DIM-Anweisungen fuer
            // eine Variable. Ein DIM im Schleifenkoerper ist EINE Anweisung
            // (der Compiler sieht sie einmal) und meldet sich hier nicht.
            // Gefunden in der IDE: ein neues `DIM miGross` fuer einen
            // Menuepunkt ueberschrieb das alte, und dessen Kuerzel loeste
            // danach den falschen Punkt aus -- ohne jede Meldung.
            Some((_, alt_zeile)) if *alt_zeile != zeile && self.dim_noch_offen(&klein) => {
                let alt_stelle = self.wo(*alt_zeile);
                let wo = if self.ctx.is_main { "im Hauptprogramm" }
                         else { "in dieser Funktion" };
                self.warnings.push((zeile, format!(
                    "'{}' wurde in {} schon angelegt, hier noch einmal (gleicher Typ {}). Beide DIM meinen {} DIESELBE Variable (Gross-/Kleinschreibung zaehlt nicht) -- was die erste Stelle darin ablegt, ueberschreibt die zweite still. Zweiten Namen vergeben oder das zweite DIM streichen.",
                    name, alt_stelle, Self::typ_klartext(eff_type), wo)));
            }
            Some(_) => {}
            None => {
                let pfad = self.umgebender_pfad().to_vec();
                self.ctx.dim_pfade.insert(klein.clone(), pfad);
                self.ctx.dim_types.insert(klein, (eff_type.to_string(), zeile));
            }
        }
        Ok(())
    }

    /// Die Anweisungen um das DIM, das gerade uebersetzt wird (ohne es selbst).
    fn umgebender_pfad(&self) -> &[u32] {
        let p = &self.ctx.stmt_pfad;
        &p[..p.len().saturating_sub(1)]
    }

    /// Umschliesst der Block des ersten DIM dieses Namens die jetzige Stelle?
    fn dim_noch_offen(&self, klein: &str) -> bool {
        match self.ctx.dim_pfade.get(klein) {
            Some(alt) => self.umgebender_pfad().starts_with(alt),
            None => false,
        }
    }

    /// Ein DIM in einem Schleifenrumpf faengt jede Runde FRISCH an (seit
    /// 2026.28, Entscheidung des Nutzers -- wie FreeBASIC/QBasic). Vorher
    /// legten die DECLARE-Befehle nur beim ersten Mal an: `DIM s AS STRING`
    /// behielt den Wert der vorigen Runde, `DIM f[2]` im Hauptprogramm nicht
    /// -- gefunden beim Feed-Leser, eine Zeichenkette wuchs von Bild zu Bild.
    /// Die Anlage bleibt, wie sie ist; dahinter steht eine gewoehnliche
    /// Zuweisung des Startwerts (Zahlen, Texte und Wahrheitswerte als
    /// Konstante, die kann auch der Maschinencode; alles andere ueber
    /// `__frisch`).
    fn dim_frisch(&mut self, name: &str, type_name: &str) -> CR {
        if self.ctx.break_patches.is_empty() { return Ok(()); }
        match type_default(type_name) {
            CVal::Nil => {
                let t = self.ctx.add_const(json!(type_name));
                self.ctx.emit(oc::LOAD_CONST, json!(t));
                self.ctx.emit(oc::CALL_BUILTIN, json!(["__frisch", 1]));
            }
            d => {
                let c = self.ctx.add_const(enc(&d));
                self.ctx.emit(oc::LOAD_CONST, json!(c));
            }
        }
        self.store_var(name);
        Ok(())
    }

    fn stmt_dim(&mut self, name: &str, type_name: &str, array_dims: &Option<Vec<Node>>) -> CR {
        // Der Name ist ab hier bekannt -- EINMAL fuer alle DIM-Formen. Sie
        // laufen unten in fuenf verschiedene Zweige (Feld mit Groesse,
        // ARRAY/MAP ohne, STRUCT, Skalar, je main/lokal); die Zweige einzeln
        // zu erfassen war der erste Versuch und hat genau EINEN uebersehen --
        // `DIM x[N] AS T`. Das ergab 243 Falschmeldungen ueber die Beispiele.
        // Nur auf oberster Ebene ist ein DIM global. In einer SUB/FUNCTION
        // bekommt es einen lokalen Platz und kommt am Ende ueber
        // `bereich_beenden` in SEINEN Bereich -- traege man es hier ein,
        // waere jede Funktions-Variable programmweit "bekannt".
        if self.ctx.is_main { self.merke_deklariert(name); }
        if self.ctx.ist_lokale_konst(name) {
            return Err(name_clash_msg(name, "eine Variable", "eine CONST"));
        }
        self.warn_shadowed_const(name);
        let eff = if array_dims.is_some() { format!("array:{}", type_name) }
                  else { type_name.to_string() };
        self.pruefe_dim_typ_wechsel(name, &eff)?;
        // Ein Feld von Structs: EIN Puffer, die Structs liegen darin
        // hintereinander wie in C (`punkt[]`) -- so geht es als `Punkt*` an
        // eine Bibliothek. Ohne Groesse (ARRAY OF Punkt) ein leerer Puffer.
        let elem = type_name.strip_prefix("array:").unwrap_or(if array_dims.is_some() { type_name } else { "" });
        if let Some(groesse) = self.lagen.get(elem).map(|l| l.groesse) {
            if array_dims.iter().flatten().any(|d| matches!(d, Node::Bereich { .. })) {
                return Err(format!("DIM {}: ein Feld von Structs liegt wie in C und zaehlt ab 0 -- [von TO bis] geht hier nicht, nur die Groesse: DIM {}[10]",
                                   name, name));
            }
            // Mehrere Dimensionen wie in C: die hinteren Groessen stehen beim
            // Uebersetzen fest, nur die erste darf erst zur Laufzeit kommen.
            let mut innen: Vec<u32> = Vec::new();
            if let Some(dims) = array_dims {
                for d in &dims[1..] {
                    match self.feste_groesse(d) {
                        Some(k) => innen.push(k),
                        None => return Err(format!("DIM {}: die hinteren Groessen eines Feldes von Structs muessen beim Uebersetzen feststehen (eine Zahl oder CONST) -- wie in C darf nur die erste erst zur Laufzeit kommen",
                                                   name)),
                    }
                }
            }
            let zeile_bytes = groesse * innen.iter().map(|&k| k as usize).product::<usize>();
            let typ = struct_feldtyp_text(elem, &innen);
            if self.ctx.is_main && !innen.is_empty() {
                self.global_types.insert(name.to_lowercase(), typ.clone());
            }
            self.struct_variable(name, &typ)?;
            match array_dims {
                Some(dims) => {
                    self.expr(&dims[0])?;
                    let w = self.ctx.add_const(json!(name));
                    self.ctx.emit(oc::LOAD_CONST, json!(w));
                    let c = self.ctx.add_const(json!(zeile_bytes));
                    self.ctx.emit(oc::LOAD_CONST, json!(c));
                    self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_feld_neu", 3]));
                }
                None => {
                    let c = self.ctx.add_const(json!(0));
                    self.ctx.emit(oc::LOAD_CONST, json!(c));
                    self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_neu", 1]));
                }
            }
            self.store_var(name);
            return Ok(());
        }
        // Sized-Array: `DIM x[10, 20] AS T` -- type_name = Element-Typ.
        if let Some(dims) = array_dims {
            if !self.known_elem(type_name) {
                return Err(unknown_dim_type_msg(type_name));
            }
            // Dim-Werte auf den Stack: je Groesse einer, je Bereich `von TO
            // bis` zwei. Das vierte Argument sagt der VM, welche Dimension
            // welche Form hat; ohne Bereich fehlt es -- dann sieht der
            // Bytecode aus wie immer.
            let mut bereich: Vec<u8> = Vec::with_capacity(dims.len());
            for de in dims {
                match de {
                    Node::Bereich { von, bis } => { self.expr(von)?; self.expr(bis)?; bereich.push(1); }
                    _ => { self.expr(de)?; bereich.push(0); }
                }
            }
            let mit = bereich.iter().any(|&b| b == 1);
            // Stehen alle Grenzen fest, merkt der Bereich sie sich fuer die
            // Warnung bei festem Index.
            let mut fest: Option<Vec<(i64, i64)>> = Some(Vec::new());
            for de in dims {
                let g = match de {
                    Node::Bereich { von, bis } => match (self.falten(von), self.falten(bis)) {
                        (Some(crate::value::Value::Int(lo)), Some(crate::value::Value::Int(hi))) => Some((lo, hi)),
                        _ => None,
                    },
                    _ => match self.falten(de) {
                        Some(crate::value::Value::Int(n)) if n >= 0 => Some((0, n - 1)),
                        _ => None,
                    },
                };
                match (g, fest.as_mut()) { (Some(g), Some(v)) => v.push(g), _ => fest = None }
            }
            match fest {
                Some(v) => { self.ctx.feste_grenzen.insert(name.to_lowercase(), v); }
                None => { self.ctx.feste_grenzen.remove(&name.to_lowercase()); }
            }
            let arg = |ziel: Value| if mit { json!([ziel, type_name, dims.len(), bereich]) }
                                    else { json!([ziel, type_name, dims.len()]) };
            if self.ctx.is_main {
                let name_idx = self.ctx.add_const(json!(name));
                self.ctx.emit(oc::DECLARE_ARRAY_NAME, arg(json!(name_idx)));
                self.bind_global(name, name_idx);
            } else if let Some(&slot) = self.ctx.local_slots.get(name) {
                // Erneutes DIM (Schleifenrumpf): NEU anlegen wie im
                // Hauptprogramm -- bis 2026.27 wurden die Groessen verworfen und
                // das alte Feld behalten.
                self.ctx.emit(oc::DECLARE_ARRAY_LOCAL, arg(json!(slot)));
            } else {
                // Funktions-lokales Array (eigener Slot statt globaler Name).
                let slot = self.ctx.local_types.len();
                self.ctx.local_slots.insert(name.to_string(), slot);
                self.ctx.local_types.push(format!("array:{}", type_name));
                self.ctx.local_defaults.push(CVal::Nil);
                self.ctx.emit(oc::DECLARE_ARRAY_LOCAL, arg(json!(slot)));
            }
            return Ok(());
        }
        // ARRAY OF T / MAP OF T (groessenlos).
        if type_name.starts_with("array:") || type_name.starts_with("map:") {
            if self.ctx.is_main {
                let name_idx = self.ctx.add_const(json!(name));
                let type_idx = self.ctx.add_const(json!(type_name));
                let default_idx = self.ctx.add_const(Value::Null);
                self.ctx.emit(oc::DECLARE_NAME, json!([name_idx, type_idx, default_idx]));
                self.bind_global(name, name_idx);
            } else {
                // Funktions-lokal: DECLARE_LOCAL erzeugt fuer map: eine leere Map,
                // sizeless array: bleibt NIL bis zur Zuweisung.
                self.ctx.declare_local(name, type_name);
            }
            return self.dim_frisch(name, type_name);
        }
        // STRUCT-Instanz -> Auto-Init.
        if self.struct_names.contains(type_name) {
            if self.ctx.is_main {
                let name_idx = self.ctx.add_const(json!(name));
                self.ctx.emit(oc::DECLARE_STRUCT_NAME, json!([name_idx, type_name]));
                self.bind_global(name, name_idx);
            } else if !self.ctx.local_slots.contains_key(name) {
                let slot = self.ctx.local_types.len();
                self.ctx.local_slots.insert(name.to_string(), slot);
                self.ctx.local_types.push(type_name.to_string());
                self.ctx.local_defaults.push(CVal::Nil);
                self.ctx.emit(oc::DECLARE_STRUCT_LOCAL, json!([slot, type_name]));
            }
            return self.dim_frisch(name, type_name);
        }
        // STRUCT ... LAYOUT C: ein BUFFER in seiner Groesse, voller Nullen.
        if let Some(groesse) = self.lagen.get(type_name).map(|l| l.groesse) {
            self.struct_variable(name, type_name)?;
            let c = self.ctx.add_const(json!(groesse));
            self.ctx.emit(oc::LOAD_CONST, json!(c));
            self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_neu", 1]));
            self.store_var(name);
            return Ok(());
        }
        // Skalar: Werttyp/externer Modul-Typ (Default je Typ) oder Klasse (NIL).
        if !self.is_known_value_type(type_name) && !self.classes.contains_key(type_name) {
            return Err(unknown_dim_type_msg(type_name));
        }
        // WICHTIG: in einer Funktion zuerst auf is_main pruefen -- ein lokales
        // DIM SHADOWT einen gleichnamigen Top-Level-Global. Wuerde man zuerst
        // global_slots pruefen, wuerde ein Funktions-Local mit dem Namen eines
        // Globals (z.B. `i`) faelschlich das GLOBAL beschreiben (korrumpiert die
        // aufrufende Schleife). Globaler Slot/Name nur im Hauptprogramm.
        if !self.ctx.is_main {
            self.ctx.declare_local(name, type_name);
            return self.dim_frisch(name, type_name);
        }
        let name_idx = self.ctx.add_const(json!(name));
        let type_idx = self.ctx.add_const(json!(type_name));
        let default_idx = self.ctx.add_const(enc(&type_default(type_name)));
        if let Some(&slot) = self.global_slots.get(name) {
            self.ctx.emit(oc::DECLARE_GLOBAL_SLOT,
                          json!([slot as i64, name_idx, type_idx, default_idx]));
        } else {
            self.ctx.emit(oc::DECLARE_NAME, json!([name_idx, type_idx, default_idx]));
        }
        self.dim_frisch(name, type_name)
    }

    /// Welche angekuendigten Methoden sind bei `class_name` noch offen? (WP G)
    ///
    /// Von der Klasse nach oben durch die Vererbung: was eine abgeleitete
    /// Klasse ausfuellt, gilt weiter oben als erledigt. Darum erst sammeln,
    /// was auf dem Weg schon ausgefuellt wurde, und nur was dann noch als
    /// blosse Ankuendigung auftaucht, fehlt wirklich.
    fn offene_abstracts(&self, class_name: &str) -> Vec<String> {
        let mut ausgefuellt: std::collections::HashSet<String> = Default::default();
        let mut fehlend: Vec<String> = Vec::new();
        let mut cur = Some(class_name.to_string());
        while let Some(cn) = cur {
            let Some(ci) = self.classes.get(&cn) else { break };
            for m in ci.method_sigs.keys() {
                if ci.abstracts.contains(m) {
                    if !ausgefuellt.contains(m) && !fehlend.contains(m) {
                        fehlend.push(m.clone());
                    }
                } else {
                    ausgefuellt.insert(m.clone());
                }
            }
            cur = if ci.parent_name.is_empty() { None } else { Some(ci.parent_name.clone()) };
        }
        fehlend.sort();
        fehlend
    }

    fn expr_new(&mut self, class_name: &str, args: &Option<Vec<Node>>) -> CR {
        if !self.classes.contains_key(class_name) {
            return Err(format!("Klasse '{}' nicht gefunden", class_name));
        }
        if self.ist_schnittstelle(class_name) {
            let n = crate::namensraum::lesbar_text(&class_name.to_uppercase());
            return Err(format!(
                "NEW {}: {} ist eine Schnittstelle, kein Bauplan -- NEW geht auf eine Klasse, die sie zusagt (CLASS ... IMPLEMENTS {})",
                n, n, n));
        }
        // Schon beim Uebersetzen, nicht erst zur Laufzeit: der Compiler kennt
        // alle Klassen, also gibt es keinen Grund, damit bis zum Programmstart
        // zu warten.
        let offen = self.offene_abstracts(class_name);
        if !offen.is_empty() {
            return Err(format!(
                concat!("NEW {}: die Klasse kuendigt {} an, ohne sie auszufuellen ({}). ",
                       "Entweder eine Unterklasse nehmen, die sie ausschreibt, oder ",
                       "die Methode in {} mit einem Rumpf versehen."),
                // Gross wie in den Typmeldungen -- der Parser fuehrt Namen klein,
                // und "NEW katze" sah nach einem Tippfehler im Programm aus.
                crate::namensraum::lesbar_text(&class_name.to_uppercase()),
                if offen.len() == 1 { "eine Methode" } else { "Methoden" },
                offen.join(", "), crate::namensraum::lesbar_text(&class_name.to_uppercase())));
        }
        let args = match args {
            // Review-Fund: `NEW Klasse` (ohne Klammern) emittierte hier den
            // has_init_args=false-Pfad, den die VM als "gar nicht erst
            // versuchen, Init aufzurufen" liest -- eine parameterlose
            // `SUB Init()` wurde bei dieser Schreibweise also NIE ausgefuehrt
            // (waehrend `NEW Klasse()` mit leeren Klammern korrekt
            // funktionierte). `true` mit 0 Argumenten macht beide
            // Schreibweisen identisch: die VM ruft Init mit 0 Argumenten auf,
            // wenn es eine gibt, und ist sonst ein No-Op (unveraendert).
            None => { self.ctx.emit(oc::NEW_INSTANCE, json!([class_name, 0, true])); return Ok(()); }
            Some(a) => a,
        };
        let has_named = args.iter().any(|a| matches!(a, Node::NamedArg { .. }));
        if !has_named {
            for a in args { self.expr(a)?; }
            self.ctx.emit(oc::NEW_INSTANCE, json!([class_name, args.len(), true]));
            return Ok(());
        }
        // Named-Args bei NEW -> Init-Methode aufloesen.
        if self.find_method_sig(class_name, "init").is_none() {
            return Err(format!("NEW {} mit Named-Args, aber keine Init-Methode", class_name));
        }
        let actions = self.resolve_method_named_args(class_name, "init", args)?;
        let n = actions.len();
        for act in actions {
            match act {
                RArg::Expr(e) => self.expr(e)?,
                RArg::Default(cv) => { let c = self.ctx.add_const(enc(&cv)); self.ctx.emit(oc::LOAD_CONST, json!(c)); }
            }
        }
        self.ctx.emit(oc::NEW_INSTANCE, json!([class_name, n, true]));
        Ok(())
    }

    fn stmt_enum(&mut self, name: &str, members: &[(String, Option<Node>)]) -> CR {
        let mut out: Vec<(String, CVal)> = Vec::new();
        let mut next_auto: i64 = 0;
        for (mname, expr) in members {
            let v = match expr {
                None => next_auto,
                Some(e) => eval_int_literal(e).ok_or_else(||
                    format!("ENUM {}.{}: Wert muss Integer-Literal sein", name, mname))?,
            };
            out.push((mname.to_lowercase(), CVal::Int(v)));
            next_auto = v + 1;
        }
        // Redeklaration: identisch = idempotent (z.B. doppelter IMPORT),
        // abweichende Member = Fehler.
        let members_cmp: Vec<(String, i64)> = out.iter()
            .map(|(n, v)| (n.clone(), if let CVal::Int(i) = v { *i } else { 0 }))
            .collect();
        if let Some(prev) = self.enum_decls.get(name) {
            if *prev == members_cmp {
                return Ok(());   // identische Re-Deklaration -> No-Op
            }
            return Err(format!("ENUM {}: Name ist bereits anderweitig vergeben", name));
        }
        self.enum_decls.insert(name.to_string(), members_cmp);
        let ns = CVal::Ns { name: name.to_string(), members: out };
        self.emit_namespace_const(name, ns);
        Ok(())
    }

    /// LOAD_CONST(ns) + DECLARE_GLOBAL_CONST_SLOT/DECLARE_CONST (wie ENUM/Static).
    fn emit_namespace_const(&mut self, name: &str, ns: CVal) {
        let name_idx = self.ctx.add_const(json!(name));
        let type_idx = self.ctx.add_const(Value::Null);
        let val_idx = self.ctx.add_const(enc(&ns));
        self.ctx.emit(oc::LOAD_CONST, json!(val_idx));
        if let Some(&slot) = self.global_slots.get(name) {
            self.ctx.emit(oc::DECLARE_GLOBAL_CONST_SLOT, json!([slot as i64, name_idx, type_idx]));
        } else {
            self.ctx.emit(oc::DECLARE_CONST, json!([name_idx, type_idx]));
        }
    }

    fn resolve_method_named_args<'a>(&self, class_name: &str, m: &str, args: &'a [Node])
        -> Result<Vec<RArg<'a>>, String> {
        // Robust gegen zukuenftige Aufrufer: verlaesst sich NICHT auf einen
        // vorgelagerten is_none()-Check des Aufrufers (der war frueher hier
        // ein unwrap() und damit ein Panic-Risiko bei fehlendem Vor-Check).
        let sig = self.find_method_sig(class_name, m)
            .ok_or_else(|| format!("Klasse '{}' hat keine Methode '{}'", class_name, m))?;
        resolve_args_with_sig(sig, m, args)
    }

    fn stmt_input(&mut self, prompt: &Option<Box<Node>>, target: &str) -> CR {
        self.pruefe_konst_ziel(target)?;
        let has_prompt = prompt.is_some();
        if let Some(p) = prompt { self.expr(p)?; }
        if let Some(&slot) = self.ctx.local_slots.get(target) {
            self.ctx.emit(oc::INPUT_LOCAL, json!([slot, has_prompt]));
        } else {
            let name_idx = self.ctx.add_const(json!(target));
            self.ctx.emit(oc::INPUT_NAME, json!([name_idx, has_prompt]));
            // INPUT_NAME sucht sein Ziel zur Laufzeit im selben Verzeichnis
            // wie LOAD_NAME und bricht dort mit derselben Meldung ab -- also
            // dieselbe Warnung (`INPUT punkte` ohne `DIM punkte`).
            let z = self.ctx.cur_line;
            self.offene_namen.push((z, target.to_string(), true, self.aktueller_bereich));
        }
        Ok(())
    }

    /// Store-Code fuer ein READ-Ziel (Wert liegt oben auf dem Stack).
    fn emit_store_target(&mut self, target: &Node) -> CR {
        match target {
            Node::Identifier(name) => {
                self.pruefe_konst_ziel(name)?;
                if let Some(&slot) = self.ctx.local_slots.get(name) {
                    self.ctx.emit(oc::STORE_LOCAL, json!(slot));
                } else {
                    let idx = self.ctx.add_const(json!(name));
                    self.ctx.emit(oc::STORE_NAME, json!(idx));
                    // Dritter Weg in denselben Rueckfall: `READ x` geht NICHT
                    // ueber `store_var` (es braucht den Zwischenspeicher fuer
                    // Feld-/Index-Ziele), landet aber bei demselben STORE_NAME.
                    let z = self.ctx.cur_line;
                    self.offene_namen.push((z, name.to_string(), true, self.aktueller_bereich));
                }
                Ok(())
            }
            Node::IndexAccess { target: arr, indices } => {
                let tmp = self.ctx.reserve_temp("__read_tmp");
                self.ctx.emit(oc::STORE_LOCAL, json!(tmp));
                self.expr(arr)?;
                for ie in indices { self.expr(ie)?; }
                self.ctx.emit(oc::LOAD_LOCAL, json!(tmp));
                self.ctx.emit(oc::STORE_INDEX, json!(indices.len()));
                Ok(())
            }
            _ => Err("READ kann nur in eine Variable oder ein Array-Element lesen, \
                      nicht direkt in ein Objekt-/Struct-Feld. Lies in eine Hilfsvariable \
                      und weise sie dem Feld zu.".into()),
        }
    }

    fn stmt_for(&mut self, var: &str, start: &Node, end: &Node,
                step: &Option<Box<Node>>, body: &[Node]) -> CR {
        self.pruefe_konst_ziel(var)?;
        // Schleifenvariable deklarieren. In einer Funktion ZUERST is_main pruefen
        // -> funktions-lokaler Slot (shadowt einen gleichnamigen Global). Sonst
        // korrumpiert eine FOR-Variable, die einem Top-Level-Global gleicht (z.B.
        // `i`), das GLOBAL -- eine aufrufende Schleife bricht ab/haengt.
        if !self.ctx.is_main {
            self.ctx.declare_local(var, "integer");
        } else {
            let name_idx = self.ctx.add_const(json!(var));
            let type_idx = self.ctx.add_const(json!("integer"));
            let default_idx = self.ctx.add_const(json!(0));
            if let Some(&slot) = self.global_slots.get(var) {
                self.ctx.emit(oc::DECLARE_GLOBAL_SLOT,
                              json!([slot as i64, name_idx, type_idx, default_idx]));
            } else {
                self.ctx.emit(oc::DECLARE_NAME, json!([name_idx, type_idx, default_idx]));
            }
        }
        // Wie beim DIM: global nur auf oberster Ebene (in einer Funktion hat
        // die Laufvariable einen lokalen Platz, siehe oben im Zweig).
        if self.ctx.is_main { self.merke_deklariert(var); }
        // Konstanten-STEP-Richtung bestimmen.
        let step_num: Option<f64> = match step.as_deref() {
            None => Some(1.0),
            Some(Node::NumberLit(NumV::Int(i))) => Some(*i as f64),
            Some(Node::NumberLit(NumV::Float(f))) => Some(*f),
            _ => None,
        };
        // `STEP 0` als feste Zahl kommt nie ans Ende. Bis 2026-09-22 griff der
        // Code darunter dann auf einen Platz zu, den es nicht gibt (-1), und
        // dhrt stuerzte mit einem Rust-Panic ab.
        if step_num == Some(0.0) {
            return Err(format!(
                "FOR {} ... STEP 0 kommt nie ans Ende -- die Schrittweite muss groesser oder kleiner als 0 sein",
                var));
        }
        // Eine Kommazahl als Schritt braucht eine FLOAT-Laufvariable, sonst
        // bricht schon der erste Schritt ab ("passt nicht verlustfrei in
        // INTEGER") -- mit einer Meldung, die von Division redet.
        if let Some(n) = step_num {
            if n.fract() != 0.0 {
                let typ = self.angesagter_typ(var);
                // Nur bei SICHER ganzzahliger Laufvariable: ist der Typ unklar
                // (DIM f AS FLOAT oben, dazu die FOR-Vorgabe INTEGER), bleibt es
                // der Laufzeit ueberlassen.
                if typ.as_deref() == Some("integer") {
                    return Err(format!(
                        "FOR {} ... STEP {}: eine Kommazahl als Schritt braucht eine FLOAT-Laufvariable -- \
                         DIM {} AS FLOAT vor der Schleife", var, n, var));
                }
            }
        }
        let const_pos = step_num.map(|n| n > 0.0).unwrap_or(false);
        let const_neg = step_num.map(|n| n < 0.0).unwrap_or(false);
        // var = start
        self.expr(start)?;
        self.store_var(var);
        // end -> Temp. Review-Fund: war "integer" getypt, obwohl `end`
        // (und `step` unten) durchaus ein FLOAT sein koennen (z.B.
        // `FOR i = 1 TO 7 / 2` -> end=3.5) -- STORE_LOCAL coerct dann nach
        // "integer" und wirft einen falschen Laufzeitfehler fuer ansonsten
        // gueltigen Code. Die GT/LT/FOR_NEXT-Vergleichs-Opcodes kommen mit
        // gemischtem INT/FLOAT klar, die Annotation "integer" war also nur
        // eine unnoetig strenge Regression.
        let end_slot = self.ctx.alloc_temp("any");
        self.expr(end)?;
        self.ctx.emit(oc::STORE_LOCAL, json!(end_slot));
        // step -> Temp (nur wenn nicht-konstant)
        let mut step_slot: i64 = -1;
        let step_const_val: Option<CVal> = match step.as_deref() {
            None => Some(CVal::Int(1)),
            Some(Node::NumberLit(NumV::Int(i))) => Some(CVal::Int(*i)),
            Some(Node::NumberLit(NumV::Float(f))) => Some(CVal::Float(*f)),
            _ => None,
        };
        if step_const_val.is_none() {
            let s = self.ctx.alloc_temp("any");
            step_slot = s as i64;
            self.expr(step.as_deref().unwrap())?;
            self.ctx.emit(oc::STORE_LOCAL, json!(s));
        }
        // Zeile des FOR-Statements merken: das fusionierte FOR_NEXT am
        // Loop-Ende wird mit IHR getaggt, damit Profiler/Debugger die
        // FOR-Zeile weiterhin pro Iteration sehen (wie der alte Kopf-Test).
        let for_line = self.ctx.cur_line;
        let loop_start = self.ctx.here();
        self.break_continue_enter();
        let mut exit_jumps: Vec<usize> = vec![];
        if const_pos {
            self.load_var(var);
            self.ctx.emit(oc::LOAD_LOCAL, json!(end_slot));
            self.ctx.emit(oc::GT, Value::Null);
            exit_jumps.push(self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null));
        } else if const_neg {
            self.load_var(var);
            self.ctx.emit(oc::LOAD_LOCAL, json!(end_slot));
            self.ctx.emit(oc::LT, Value::Null);
            exit_jumps.push(self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null));
        } else {
            // Laufzeit-Richtung: step < 0 ?
            self.ctx.emit(oc::LOAD_LOCAL, json!(step_slot));
            let z = self.ctx.add_const(json!(0));
            self.ctx.emit(oc::LOAD_CONST, json!(z));
            self.ctx.emit(oc::LT, Value::Null);
            let neg_jump = self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null);
            self.load_var(var);
            self.ctx.emit(oc::LOAD_LOCAL, json!(end_slot));
            self.ctx.emit(oc::GT, Value::Null);
            exit_jumps.push(self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null));
            let body_jump = self.ctx.emit(oc::JUMP, Value::Null);
            let t = self.ctx.here(); self.ctx.patch(neg_jump, t);
            self.load_var(var);
            self.ctx.emit(oc::LOAD_LOCAL, json!(end_slot));
            self.ctx.emit(oc::LT, Value::Null);
            exit_jumps.push(self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null));
            let t2 = self.ctx.here(); self.ctx.patch(body_jump, t2);
        }
        // Body-Beginn (Ruecksprung-Ziel des fusionierten FOR_NEXT): direkt
        // hinter dem Eintritts-Test -- der laeuft damit nur noch EINMAL.
        let body_start = self.ctx.here();
        for st in body { self.stmt(st)?; }
        // CONTINUE -> Inkrement
        let inc_target = self.ctx.here();
        let cont = self.ctx.continue_patches.pop().unwrap().0;
        for ip in cont { self.ctx.patch(ip, inc_target); }
        // Adressierbarkeit der Laufvariable fuer das fusionierte FOR_NEXT:
        // lokaler Slot (Funktion) oder Global-Slot (main). Name-basierte
        // Variablen (DECLARE_NAME-Fallback) nehmen den generischen Pfad.
        let var_addr: Option<(i64, i64)> = if !self.ctx.is_main {
            self.ctx.local_slots.get(var).map(|&s| (0i64, s as i64))
        } else if let Some(&s) = self.ctx.local_slots.get(var) {
            Some((0, s as i64))
        } else {
            self.global_slots.get(var).map(|&s| (1i64, s as i64))
        };
        if (const_pos || const_neg) && var_addr.is_some() {
            // Fusioniert: Inkrement + Weiter-Test + Sprung in EINEM Opcode.
            self.ctx.cur_line = for_line;
            let (vg, vidx) = var_addr.unwrap();
            let step_idx = match &step_const_val {
                Some(cv) => self.ctx.add_const(enc(cv)) as i64,
                None => unreachable!("const-Richtung impliziert konstanten STEP"),
            };
            self.ctx.emit(oc::FOR_NEXT, json!([
                vg, vidx, end_slot as i64, 0i64, step_idx,
                if const_neg { 1i64 } else { 0i64 }, body_start as i64,
            ]));
        } else {
            // var += step
            self.load_var(var);
            match step_const_val {
                Some(cv) => { let c = self.ctx.add_const(enc(&cv)); self.ctx.emit(oc::LOAD_CONST, json!(c)); }
                None => { self.ctx.emit(oc::LOAD_LOCAL, json!(step_slot)); }
            }
            self.ctx.emit(oc::ADD, Value::Null);
            self.store_var(var);
            self.ctx.emit(oc::JUMP, json!(loop_start));
        }
        let end_ip = self.ctx.here();
        for ip in exit_jumps { self.ctx.patch(ip, end_ip); }
        let brk = self.ctx.break_patches.pop().unwrap().0;
        for ip in brk { self.ctx.patch(ip, end_ip); }
        Ok(())
    }

    /// `CONST` in einer SUB/FUNCTION/Methode oder einem Lambda: ein lokaler
    /// Platz wie bei `DIM`, nur dass niemand hineinschreiben darf
    /// (`pruefe_konst_ziel`). Bis 2026.62 legte sie einen GLOBALEN Eintrag
    /// unter ihrem Namen an, und nur, wenn es den Namen noch nicht gab: neben
    /// einer globalen `fenster` galt `CONST FENSTER = 400` still nie, und von
    /// zwei Funktionen mit je eigener `CONST NEU` bekam die zweite den Wert
    /// der ersten (Rauchzeichen, 2026-12-29).
    fn stmt_const_lokal(&mut self, name: &str, type_name: Option<&str>, value: &Node) -> CR {
        let da = self.ctx.local_slots.get(name).copied();
        if da.map_or(false, |s| !self.ctx.konst_plaetze.contains_key(&s)) {
            return Err(name_clash_msg(name, "eine CONST", "eine Variable"));
        }
        // Der Wert meint mit dem eigenen Namen immer den von aussen
        // (`CONST N = N * 2`) -- auch im zweiten Zweig eines IF und in einem
        // FINALLY, das der Compiler je Ausgang noch einmal ausgibt.
        if da.is_some() { self.ctx.local_slots.remove(name); }
        let mehrfach = self.ctx.konst_rumpf.mehrfach.contains(name);
        let wert = self.konst_wert(type_name, value);
        // Der Typ des Platzes: angesagt, sonst der des Werts, wo er feststeht
        // -- der Maschinencode rechnet damit. Legen zwei Zweige sie an, darf
        // jeder einen anderen haben.
        let angesagt = type_name.map(|t| self.typ_norm(t));
        let typ = match &angesagt {
            _ if mehrfach => "any".to_string(),
            Some(t) => t.clone(),
            None => match self.typ_von(value) {
                Typ::Int => "integer".to_string(), Typ::Float => "float".to_string(),
                Typ::Str => "string".to_string(), Typ::Bool => "boolean".to_string(),
                Typ::Klasse(k) => k,
                _ => "any".to_string(),
            },
        };
        if da.is_none() { self.warn_konst_verdeckt(name, wert.as_ref()); }
        let r = self.expr(value);
        if let Some(s) = da { self.ctx.local_slots.insert(name.to_string(), s); }
        r?;
        let zeile = self.ctx.cur_line;
        let slot = match da {
            Some(s) => {
                // Gilt die erste hier noch, ueberschriebe die zweite sie --
                // ausser mit demselben festen Wert (wie im Hauptprogramm).
                for (n, erste, zweite) in &self.ctx.konst_rumpf.doppelt {
                    if n != name || *zweite != zeile { continue; }
                    let alt = self.ctx.konst_plaetze[&s].je_zeile.get(erste);
                    if let (Some(Some(a)), Some(b)) = (alt, &wert) {
                        if crate::value::value_eq(a, b) { continue; }
                    }
                    return Err(format!(
                        "CONST {}: in {} schon angelegt -- eine CONST behaelt ihren Wert. Zweiten Namen vergeben, oder mit DIM eine Variable anlegen.",
                        name, self.wo(*erste)));
                }
                s
            }
            None => {
                let s = self.ctx.local_types.len();
                self.ctx.local_slots.insert(name.to_string(), s);
                self.ctx.local_defaults.push(type_default(&typ));
                self.ctx.local_types.push(typ);
                self.ctx.konst_plaetze.insert(s, KonstPlatz {
                    wert: wert.clone(), einsetzen: !mehrfach, je_zeile: HashMap::new() });
                s
            }
        };
        if let Some(k) = self.ctx.konst_plaetze.get_mut(&slot) { k.je_zeile.insert(zeile, wert); }
        if let (true, Some(t)) = (mehrfach, &angesagt) {
            // Der gemeinsame Platz traegt keinen Typ -- der angesagte gilt
            // trotzdem (`CONST X AS FLOAT = 1` ist 1.0).
            let tmp = self.ctx.alloc_anon_slot(t);
            self.ctx.emit(oc::STORE_LOCAL, json!(tmp));
            self.ctx.emit(oc::LOAD_LOCAL, json!(tmp));
        }
        self.ctx.emit(oc::STORE_LOCAL, json!(slot));
        Ok(())
    }

    /// Eine lokale CONST verdeckt eine globale: dieselbe Warnung wie bei einem
    /// lokalen DIM (`warn_shadowed_const`) -- nur nicht, wenn beide denselben
    /// festen Wert haben, denn dann ist es gleich, welche gemeint war.
    fn warn_konst_verdeckt(&mut self, name: &str, wert: Option<&crate::value::Value>) {
        let klein = name.to_lowercase();
        if !self.global_consts.contains(&klein) { return; }
        if let (Some(Some(aussen)), Some(innen)) = (self.konst_werte.get(&klein), wert) {
            if crate::value::value_eq(aussen, innen) { return; }
        }
        self.warnings.push((self.ctx.cur_line, format!(
            "Lokale Konstante '{}' verdeckt die globale Konstante gleichen Namens. Innerhalb dieser Funktion meint der Name ab hier die lokale, mit ihrem eigenen Wert.", name)));
    }

    fn stmt_const(&mut self, name: &str, type_name: Option<&str>, value: &Node) -> CR {
        if !self.ctx.is_main { return self.stmt_const_lokal(name, type_name, value); }
        // Auch eine CONST deklariert einen Namen.
        self.merke_deklariert(name);
        self.expr(value)?;
        let name_idx = self.ctx.add_const(json!(name));
        let type_idx = match type_name {
            Some(t) => self.ctx.add_const(json!(t)),
            None => self.ctx.add_const(Value::Null),
        };
        // `collect_globals` gibt jeder CONST des Hauptprogramms einen Platz,
        // auch in einem Block; ohne Platz bleibt der Weg ueber den Namen, wie
        // in emit_namespace_const (ENUM).
        match self.global_slots.get(name) {
            Some(&slot) => self.ctx.emit(oc::DECLARE_GLOBAL_CONST_SLOT, json!([slot as i64, name_idx, type_idx])),
            None => self.ctx.emit(oc::DECLARE_CONST, json!([name_idx, type_idx])),
        };
        Ok(())
    }

    fn stmt_if(&mut self, cond: &Node, then_block: &[Node],
               elseifs: &[(Node, Vec<Node>)], else_block: &[Node]) -> CR {
        let mut end_jumps: Vec<usize> = vec![];
        self.expr(cond)?;
        let mut false_jump = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
        for st in then_block { self.stmt(st)?; }
        end_jumps.push(self.ctx.emit(oc::JUMP, Value::Null));
        for (ec, block) in elseifs {
            let tgt = self.ctx.here();
            self.ctx.patch(false_jump, tgt);
            self.expr(ec)?;
            false_jump = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
            for st in block { self.stmt(st)?; }
            end_jumps.push(self.ctx.emit(oc::JUMP, Value::Null));
        }
        let else_tgt = self.ctx.here();
        self.ctx.patch(false_jump, else_tgt);
        for st in else_block { self.stmt(st)?; }
        let end = self.ctx.here();
        for j in end_jumps { self.ctx.patch(j, end); }
        Ok(())
    }

    fn stmt_while(&mut self, cond: &Node, body: &[Node]) -> CR {
        let start = self.ctx.here();
        self.expr(cond)?;
        let exit = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
        self.break_continue_enter();
        for st in body { self.stmt(st)?; }
        // CONTINUE springt zum Schleifen-Anfang (Bedingung neu pruefen).
        let cont_patches = self.ctx.continue_patches.pop().unwrap().0;
        for ip in cont_patches { self.ctx.patch(ip, start); }
        self.ctx.emit(oc::JUMP, json!(start));
        let end = self.ctx.here();
        self.ctx.patch(exit, end);
        let break_patches = self.ctx.break_patches.pop().unwrap().0;
        for ip in break_patches { self.ctx.patch(ip, end); }
        Ok(())
    }

    fn break_continue_enter(&mut self) {
        let d = self.ctx.try_stack.len();
        self.ctx.break_patches.push((vec![], d));
        self.ctx.continue_patches.push((vec![], d));
    }
    fn emit_break(&mut self) -> CR {
        let loop_depth = match self.ctx.break_patches.last() {
            Some((_, d)) => *d,
            None => return Err("BREAK ausserhalb einer Schleife".into()),
        };
        self.try_abraeumen(loop_depth)?;
        let ip = self.ctx.emit(oc::JUMP, Value::Null);
        self.ctx.break_patches.last_mut().unwrap().0.push(ip);
        Ok(())
    }
    fn emit_continue(&mut self) -> CR {
        let loop_depth = match self.ctx.continue_patches.last() {
            Some((_, d)) => *d,
            None => return Err("CONTINUE ausserhalb einer Schleife".into()),
        };
        self.try_abraeumen(loop_depth)?;
        let ip = self.ctx.emit(oc::JUMP, Value::Null);
        self.ctx.continue_patches.last_mut().unwrap().0.push(ip);
        Ok(())
    }

    // ---------------------------------------------------- Variablen
    /// Eine gemergte Zeile als `datei:zeile` -- fuer Verweise auf eine ANDERE
    /// Stelle im Meldungstext. Ohne IMPORT ist das schlicht `haupt:zeile`.
    fn wo(&self, zeile: u32) -> String {
        crate::preprocess::stelle(&self.herkunft, zeile, &self.haupt)
    }

    /// Ist `name` ein Feld der aktuellen Klasse (inkl. geerbter)?
    fn is_field(&self, name: &str) -> bool {
        let mut cur = self.ctx.current_class.as_deref();
        while let Some(cn) = cur {
            if let Some(ci) = self.classes.get(cn) {
                if ci.fields.iter().any(|f| f.name == name) { return true; }
                cur = if ci.parent_name.is_empty() { None } else { Some(&ci.parent_name) };
            } else { return false; }
        }
        false
    }

    /// Methode `m` entlang der Vererbung der Klasse `class_name` finden?
    fn resolve_method(&self, class_name: &str, m: &str) -> bool {
        let mut cur = Some(class_name.to_string());
        while let Some(cn) = cur {
            if let Some(ci) = self.classes.get(&cn) {
                if ci.method_sigs.contains_key(m) { return true; }
                cur = if ci.parent_name.is_empty() { None } else { Some(ci.parent_name.clone()) };
            } else { return false; }
        }
        false
    }

    /// Methoden-Signatur entlang der Vererbung (fuer Named-Args bei NEW).
    fn find_method_sig(&self, class_name: &str, m: &str) -> Option<&FnSig> {
        let mut cur = class_name.to_string();
        loop {
            let ci = self.classes.get(&cur)?;
            if let Some(s) = ci.method_sigs.get(m) { return Some(s); }
            if ci.parent_name.is_empty() { return None; }
            cur = ci.parent_name.clone();
        }
    }

    fn load_var(&mut self, name: &str) {
        if self.ctx.local_slots.contains_key(name) {
            let slot = self.ctx.local_slots[name];
            self.ctx.emit(oc::LOAD_LOCAL, json!(slot));
        } else if name == "self" && self.ctx.current_class.is_some() {
            self.ctx.emit(oc::LOAD_SELF, Value::Null);
        } else if self.is_field(name) {
            let idx = self.ctx.add_const(json!(name));
            self.ctx.emit(oc::LOAD_FIELD, json!(idx));
        } else if let Some(&slot) = self.global_slots.get(name) {
            self.ctx.emit(oc::LOAD_GLOBAL_SLOT, json!(slot));
        } else {
            let idx = self.ctx.add_const(json!(name));
            self.ctx.emit(oc::LOAD_NAME, json!(idx));
            let z = self.ctx.cur_line;
            self.offene_namen.push((z, name.to_string(), false, self.aktueller_bereich));
        }
    }
    /// Passt `name = links + ...` auf ADD_STORE_*? Nur wenn LADEN (`links`)
    /// und SPEICHERN (`name`) denselben lokalen bzw. globalen Platz treffen
    /// (dieselbe Reihenfolge wie `load_var`/`store_var`: lokal, Feld, global).
    /// Felder und Namen ohne Platz bleiben beim alten Weg.
    fn add_store_ziel(&self, name: &str, links: &str) -> Option<(i64, usize)> {
        if let Some(&slot) = self.ctx.local_slots.get(name) {
            return (self.ctx.local_slots.get(links) == Some(&slot))
                .then_some((oc::ADD_STORE_LOCAL, slot));
        }
        if self.ctx.local_slots.contains_key(links)
            || self.is_field(name) || self.is_field(links) { return None; }
        let slot = *self.global_slots.get(name)?;
        (self.global_slots.get(links) == Some(&slot))
            .then_some((oc::ADD_STORE_GLOBAL_SLOT, slot))
    }

    /// Lohnt der verschmolzene Befehl fuer ein Feld, Mitglied oder Element
    /// (`ziel = links + glieder...`)? Nur wenn Text im Spiel ist: bei Zahlen
    /// gewinnt er nichts, und der Maschinencode rechnet `k.n = k.n + 1` auf
    /// einem Zahlenfeld weiter selbst (ADD_STORE_* nimmt er nur im
    /// Wertemodus). Eine Kette formt `anhaengen_rechnen` um wie bei
    /// `add_store_ziel` -- das verlangt sicher Text links.
    fn anhaengen_lohnt(&self, links: &Node, glieder: &[&Node]) -> bool {
        let links_text = self.ist_text(links) || self.element_typ(links).as_deref() == Some("string");
        match glieder {
            [] => false,
            [g] => links_text || self.ist_text(g),
            [g, rest @ ..] => links_text && self.ist_text(g) && rest.iter().all(|r| self.ist_schlicht_statisch(r)),
        }
    }

    /// `links`, dann `glieder[0]`, und die weiteren Glieder schon hier
    /// angehaengt: `x + (t1 + t2 + ...)` statt `((x + t1) + t2) + ...`.
    fn anhaengen_rechnen(&mut self, links: &Node, glieder: &[&Node]) -> CR {
        self.expr(links)?;
        self.expr(glieder[0])?;
        for g in &glieder[1..] {
            self.expr(g)?;
            self.ctx.emit(oc::ADD, Value::Null);
        }
        Ok(())
    }

    /// Typ der Elemente bei `c[i]`, wenn `c` ein Feld oder eine MAP mit
    /// angesagtem Typ ist.
    fn element_typ(&self, n: &Node) -> Option<String> {
        let Node::IndexAccess { target, .. } = n else { return None };
        let t = self.statischer_typ(target)?;
        let e = t.strip_prefix("array:").or_else(|| t.strip_prefix("map:"))?;
        Some(self.typ_norm(e))
    }

    /// BYREF-Argument `name` an `callee`: darf der Wert hinueberwandern
    /// (LEIHE_LOCAL/LEIHE_GLOBAL_SLOT), statt geteilt zu werden? Geteilt
    /// kopiert das erste Anhaengen im Aufgerufenen den ganzen Text -- in einer
    /// Schleife, die immer wieder `anhaengen(puffer)` ruft, quadratisch.
    ///
    /// Waehrend des Aufrufs ist die Variable leer. Das darf niemand sehen:
    /// - kein TRY um die Stelle in dieser Funktion (sonst saehe ein CATCH
    ///   oder FINALLY nach einem Fehler im Aufgerufenen das Loch statt des
    ///   alten Werts -- ohne TRY endet mit dem Fehler auch der Rahmen),
    /// - die Variable steht in keinem anderen Argument (`f(s, LEN(s))`),
    /// - ein Local sieht sonst niemand; eine Globale nur im Hauptprogramm
    ///   (darueber gibt es keinen Rahmen, der einen Fehler faengt), und nur,
    ///   wenn der Aufgerufene sie nicht nennt und keinen anderen Code
    ///   erreicht (`leih_spur`; dazu kein OPERATOR einer Klasse).
    /// Nur fuer angesagte Texte -- bei allem anderen gewinnt es nichts.
    fn byref_leihen(&self, callee: &str, args: &[Node], arg: &Node) -> Option<(i64, usize)> {
        let Node::Identifier(name) = arg else { return None };
        if self.ctx.try_gesamt > 0 || self.angesagter_typ(name).as_deref() != Some("string") { return None; }
        let sig = self.fn_sigs.get(callee)?;
        if sig.is_coroutine { return None; }
        let klein = name.to_lowercase();
        fn innen(a: &Node) -> &Node { match a { Node::NamedArg { value, .. } => value, _ => a } }
        if args.iter().filter(|a| !std::ptr::eq(innen(a), arg)).any(|a| erwaehnt(a, &klein)) { return None; }
        if let Some(&slot) = self.ctx.local_slots.get(name.as_str()) {
            return Some((oc::LEIHE_LOCAL, slot));
        }
        if !self.ctx.is_main || self.is_field(name) || self.global_consts.contains(&klein) { return None; }
        let slot = *self.global_slots.get(name.as_str())?;
        let (namen, rufe) = self.leih_spuren.get(callee)?.as_ref()?;
        if namen.contains(&klein) { return None; }
        if !rufe.iter().all(|r| REINE_TEXTBEFEHLE.contains(&r.as_str()) && !self.fn_sigs.contains_key(r.as_str())
                                 && !self.fn_sigs.keys().any(|k| k.eq_ignore_ascii_case(r))) {
            return None;
        }
        if self.classes.values().any(|c| c.method_sigs.keys().any(|m| m.starts_with("__op_"))) { return None; }
        Some((oc::LEIHE_GLOBAL_SLOT, slot))
    }

    /// Liefert dieser Ausdruck sicher Text? Ueber `statischer_typ` hinaus:
    /// ein Befehl mit `$` am Ende (`STR$`, `CHR$`, `FORMAT$` ...) und eine
    /// eigene FUNCTION mit `AS STRING` -- genau die stehen in Textketten.
    fn ist_text(&self, n: &Node) -> bool {
        if self.statischer_typ(n).as_deref() == Some("string") { return true; }
        let Node::Call { callee, .. } = n else { return false };
        let Node::Identifier(f) = &**callee else { return false };
        let low = f.to_lowercase();
        // Eine Variable dieses Namens (FUNCREF) kann alles liefern.
        if self.ctx.local_slots.contains_key(f.as_str()) || self.global_slots.contains_key(f.as_str()) {
            return false;
        }
        match self.fn_sigs.get(&low) {
            Some(sig) => sig.return_type.eq_ignore_ascii_case("string"),
            None => low.ends_with('$') && is_known_builtin(&low),
        }
    }

    /// Ein Glied, das in einer Textkette nur als Text angehaengt wird: Text,
    /// Zahl oder Wahrheitswert -- kein Objekt, dessen `OPERATOR +` mitreden
    /// koennte.
    fn ist_schlicht_statisch(&self, n: &Node) -> bool {
        self.ist_text(n) || matches!(self.statischer_typ(n).as_deref(),
            Some("integer") | Some("float") | Some("boolean"))
    }

    fn store_var(&mut self, name: &str) {
        if self.ctx.local_slots.contains_key(name) {
            let slot = self.ctx.local_slots[name];
            self.ctx.emit(oc::STORE_LOCAL, json!(slot));
        } else if self.is_field(name) {
            let idx = self.ctx.add_const(json!(name));
            self.ctx.emit(oc::STORE_FIELD, json!(idx));
        } else if let Some(&slot) = self.global_slots.get(name) {
            self.ctx.emit(oc::STORE_GLOBAL_SLOT, json!(slot));
        } else {
            let idx = self.ctx.add_const(json!(name));
            self.ctx.emit(oc::STORE_NAME, json!(idx));
            let z = self.ctx.cur_line;
            self.offene_namen.push((z, name.to_string(), true, self.aktueller_bereich));
        }
    }

    /// Warnt vor Namen, die NIRGENDS deklariert sind -- der klassische
    /// Tippfehler in einem Variablennamen.
    ///
    /// **Warum das noetig war:** In Drachenhauch ist `DIM` Pflicht, und ein
    /// unbekannter Name bricht zur Laufzeit ab ("Variable 'x' nicht
    /// deklariert"). Nur passiert das erst, wenn die ZEILE laeuft. In einem
    /// Programm von einigen tausend Zeilen bleibt ein Tippfehler in einem
    /// selten genommenen Zweig damit beliebig lange still; gefunden wurde
    /// diese Luecke 2026-09-03 an einer SUB des Sprite-Editors, die eine
    /// Variable aus einem SCHWESTER-Programm ansprach.
    ///
    /// **Bewusst grobkoernig:** geprueft wird gegen alle Namen, die
    /// IRGENDWO im Programm deklariert werden (siehe `namen_aus_kontext`),
    /// nicht gegen den Gueltigkeitsbereich an dieser Stelle. Ein Tippfehler,
    /// der zufaellig einer Variablen in einer anderen Funktion gleicht,
    /// rutscht deshalb durch. Das ist der Preis dafuer, dass die Warnung bei
    /// richtigem Code NICHT anschlaegt -- und diese Richtung ist die
    /// wichtigere: eine Pruefung mit Falschmeldungen schaltet man ab.
    ///
    /// Ebenfalls ausgenommen: die vorbelegten Konstanten (Farben, KEY_*, pi,
    /// tau). Sie haben absichtlich keinen Slot und laufen ueber genau diesen
    /// Weg -- ohne die Ausnahme wuerde jedes `KEYHIT(KEY_SPACE)` gemeldet.
    fn warn_unbekannte_namen(&mut self) {
        let offen = std::mem::take(&mut self.offene_namen);
        let mut gemeldet: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        for (zeile, name, ist_zuweisung, bereich) in offen {
            let low = name.to_lowercase();
            if self.bekannte_namen.contains(&low) { continue; }
            // Der EIGENE Bereich zaehlt mit: innerhalb einer Funktion faellt
            // eine Zuweisung, die VOR dem `DIM` steht, in den Rueckfall, weil
            // der lokale Platz erst am DIM entsteht.
            //
            // Das WAERE zur Laufzeit ebenfalls ein Abbruch, und ohne diese
            // Zeile gemessen: die 384 .dh-Dateien des Repos melden auch dann
            // nichts. Sie bleibt trotzdem, weil sie nichts kostet und das
            // Netz unter der Bereichs-Umstellung ist -- der Compiler
            // uebersetzt linear, und welche Deklarationsform wann einen
            // lokalen Platz anlegt, will man hier nicht alles wissen
            // muessen.
            if self.lokale_namen[bereich].contains(&low) { continue; }
            if crate::vm::ist_vorbelegter_name(&low) { continue; }
            // Funktionen (FUNCREF), Klassen und Modul-Typen sind keine
            // Variablen, kommen aber ueber denselben Weg.
            if self.fn_sigs.contains_key(&low) || self.classes.contains_key(&low) { continue; }
            if !gemeldet.insert(low.clone()) { continue; }
            let was = if ist_zuweisung { "beschrieben" } else { "gelesen" };
            // Den Namen gibt es -- nur nicht HIER. Das ist eine andere
            // Auskunft als "nirgends angelegt": wer `hilf` in einer zweiten
            // SUB benutzt, hat es meist vor sich im Quelltext stehen und
            // sucht dann lange nach einem Tippfehler, den es nicht gibt.
            let woanders = self.lokale_namen.iter().enumerate()
                .any(|(i, s)| i != bereich && s.contains(&low));
            if woanders {
                self.warnings.push((zeile, format!(
                    "'{}' wird hier {}, ist an dieser Stelle aber nicht sichtbar -- den Namen gibt es nur in einer anderen SUB/FUNCTION (DIM oder CONST dort). Beim Laufen bricht diese Zeile ab (\"Variable '{}' nicht deklariert\"). Wer ihn an beiden Stellen braucht, legt ihn auf oberster Ebene an.",
                    name, was, name)));
                continue;
            }
            // Vorschlaege aus dem, was an DIESER Stelle sichtbar ist.
            let mut kandidaten: Vec<String> = self.bekannte_namen.iter()
                .chain(self.lokale_namen[bereich].iter()).cloned().collect();
            kandidaten.sort();
            kandidaten.dedup();
            let umstieg = crate::umstieg::name_hinweis(&low);
            let hinweis = if !umstieg.is_empty() {
                // "-- RND ist ein Befehl ..." als eigener Satz.
                let satz = umstieg.trim_start_matches(" -- ");
                let mut z = satz.chars();
                match z.next() {
                    Some(c) => format!(" {}{}.", c.to_uppercase(), z.as_str()),
                    None => String::new(),
                }
            } else {
                match Self::naechster_name(&low, &kandidaten) {
                    Some(v) => format!(" Meintest du '{}'?", v),
                    None => String::new(),
                }
            };
            self.warnings.push((zeile, format!(
                "'{}' wird hier {}, aber nirgends im Programm mit DIM oder CONST angelegt. Beim Laufen bricht diese Zeile ab (\"Variable '{}' nicht deklariert\").{}",
                name, was, name, hinweis)));
        }
    }

    // ---------------------------------------------------- Ausdruecke
    /// Steht der Wert dieses Ausdrucks schon beim Uebersetzen fest? Zahlen,
    /// Texte, Wahrheitswerte, globale CONSTs mit festem Wert und die
    /// Rechenarten + - * / \ MOD ^ und das Vorzeichen darueber. Gerechnet wird
    /// mit `vm::konstant_rechnen` -- denselben Funktionen wie zur Laufzeit.
    /// Vergleiche und AND/OR werden NICHT gefaltet: an ihnen haengen
    /// Warnungen (`"5" = 5`, `6 AND 3`), die sonst verloren gingen.
    fn falten(&self, e: &Node) -> Option<crate::value::Value> {
        use crate::value::Value as W;
        match e {
            Node::NumberLit(NumV::Int(i)) => Some(W::Int(*i)),
            Node::NumberLit(NumV::Float(f)) => Some(W::Float(*f)),
            Node::StringLit(s) => Some(W::str_rc(s.as_str())),
            Node::BoolLit(b) => Some(W::Bool(*b)),
            Node::Identifier(name) => {
                // Ein lokaler Platz verdeckt die globale CONST -- es sei denn,
                // er haelt selbst eine mit festem Wert. Ein Feld ebenso.
                if let Some(slot) = self.ctx.local_slots.get(name) {
                    return self.ctx.konst_plaetze.get(slot).filter(|k| k.einsetzen).and_then(|k| k.wert.clone());
                }
                if self.is_field(name) { return None; }
                self.konst_werte.get(&name.to_lowercase()).cloned().flatten()
            }
            Node::UnaryOp { op, operand } if op == "-" =>
                crate::vm::konstant_negieren(&self.falten(operand)?),
            Node::BinaryOp { op, left, right }
                if matches!(op.as_str(), "+" | "-" | "*" | "/" | "\\" | "mod" | "^") =>
                crate::vm::konstant_rechnen(op, &self.falten(left)?, &self.falten(right)?),
            _ => None,
        }
    }

    /// Einen gefalteten Wert als LOAD_CONST ausgeben (Kodierung wie bei den
    /// Literalen: Kommazahl als {"f": ..}, Wahrheitswert als {"b": ..}).
    fn gefaltet_ausgeben(&mut self, v: &crate::value::Value) {
        use crate::value::Value as W;
        let j = match v {
            W::Int(i) => json!(i),
            W::Float(f) => json!({ "f": f }),
            W::Bool(b) => json!({ "b": b }),
            W::Str(s) => json!(s.as_str()),
            _ => return,
        };
        let c = self.ctx.add_const(j);
        self.ctx.emit(oc::LOAD_CONST, json!(c));
    }

    fn expr(&mut self, e: &Node) -> CR {
        self.expr_innen(e)?;
        if self.typen_pruefen || self.typen_liste.is_some() {
            let t = self.typ_von(e);
            if let Some(liste) = self.typen_liste.as_mut() {
                liste.push((self.ctx.cur_line, ausdruck_kurz(e), t.to_string()));
            }
            if self.typen_pruefen {
                if let Some(p) = t.probe() {
                    let c = self.ctx.add_const(json!(p));
                    self.ctx.emit(oc::TYP_PRUEFEN, json!(c));
                }
            }
        }
        Ok(())
    }

    fn expr_innen(&mut self, e: &Node) -> CR {
        // Konstanten falten: `2 * 3`, `BREITE \ 2`, `-GRENZE`. Kostete zur
        // Laufzeit gemessen ein Drittel einer Schleife mehr als die fertige Zahl.
        if matches!(e, Node::BinaryOp { .. } | Node::UnaryOp { .. } | Node::Identifier(_)) {
            if let Some(v) = self.falten(e) {
                self.gefaltet_ausgeben(&v);
                return Ok(());
            }
        }
        match e {
            Node::NumberLit(NumV::Int(i)) => {
                let c = self.ctx.add_const(json!(i)); self.ctx.emit(oc::LOAD_CONST, json!(c)); Ok(())
            }
            Node::NumberLit(NumV::Float(f)) => {
                let c = self.ctx.add_const(json!({ "f": f })); self.ctx.emit(oc::LOAD_CONST, json!(c)); Ok(())
            }
            Node::StringLit(s) => {
                let c = self.ctx.add_const(json!(s)); self.ctx.emit(oc::LOAD_CONST, json!(c)); Ok(())
            }
            Node::BoolLit(b) => {
                let c = self.ctx.add_const(json!({ "b": b })); self.ctx.emit(oc::LOAD_CONST, json!(c)); Ok(())
            }
            Node::NilLit => {
                let c = self.ctx.add_const(Value::Null); self.ctx.emit(oc::LOAD_CONST, json!(c)); Ok(())
            }
            Node::Identifier(name) => {
                // Bare User-Function -> FUNCREF (Variable/Feld verschattet sie).
                if !self.ctx.local_slots.contains_key(name)
                    && !self.is_field(name)
                    && !self.global_vars.contains(name)
                    && self.fn_sigs.contains_key(name)
                {
                    let idx = self.ctx.add_const(json!(name));
                    self.ctx.emit(oc::LOAD_FUNCREF, json!(idx));
                } else {
                    self.load_var(name);
                }
                Ok(())
            }
            Node::UnaryOp { op, operand } => self.expr_unary(op, operand),
            Node::Lambda { params, body, ist_sub } => self.expr_lambda(params, body, *ist_sub),
            Node::BinaryOp { op, left, right } => self.expr_binary(op, left, right),
            Node::Call { callee, args } => self.expr_call(callee, args),
            Node::IndexAccess { target, indices } => {
                if let Some(o) = self.struct_ort(e) { return self.struct_lesen(o?); }
                self.index_pruefen(target, indices);
                self.expr(target)?;
                for ix in indices { self.expr(ix)?; }
                self.ctx.emit(oc::LOAD_INDEX, json!(indices.len()));
                Ok(())
            }
            Node::MemberAccess { target, name } => {
                if let Some(o) = self.struct_ort(e) {
                    let o = o?;
                    if !o.ganz { return self.struct_lesen(o); }
                }
                // Ein Wert, den das ENUM nicht hat: beim Uebersetzen, mit
                // Vorschlag (bis 2026-11-19 erst beim Laufen, "stoff hat keinen
                // Member 'snad'", und --check schwieg). Eine Variable gleichen
                // Namens verdeckt das ENUM; dann ist es ein Objekt.
                if let Node::Identifier(en) = &**target {
                    let klein = en.to_lowercase();
                    if !self.ctx.local_slots.contains_key(en.as_str()) && !self.is_field(en) {
                        if let Some((ename, werte)) = self.enum_werte.get(&klein) {
                            let m = name.to_lowercase();
                            if !werte.iter().any(|w| w.to_lowercase() == m) {
                                return Err(format!("ENUM {} hat keinen Wert '{}'.{} Die Werte heissen {}",
                                    ename, name,
                                    crate::aehnlich::hinweis_klein(name, werte.iter().map(|w| w.as_str())),
                                    werte.join(", ")));
                            }
                        }
                    }
                }
                self.warn_unbekanntes_mitglied(target, name, false)?;
                self.expr(target)?;
                let idx = self.ctx.add_const(json!(name));
                self.ctx.emit(oc::LOAD_MEMBER, json!(idx));
                Ok(())
            }
            Node::New { class_name, args } => self.expr_new(class_name, args),
            Node::TupleLit { elements } => {
                for el in elements { self.expr(el)?; }
                self.ctx.emit(oc::BUILD_TUPLE, json!(elements.len()));
                Ok(())
            }
            Node::ArrayLit(elements) => {
                // Array-Literal `[a, b, c]`: Elemente auf den Stack, dann zur
                // Laufzeit zu einem 1D-DhArray zusammensetzen (Element-Typ aus
                // den Werten hergeleitet -- int/float/string/boolean/any).
                for el in elements { self.expr(el)?; }
                self.ctx.emit(oc::BUILD_ARRAY, json!(elements.len()));
                Ok(())
            }
            Node::TernaryExpr { cond, then_expr, else_expr } => {
                self.expr(cond)?;
                let jf = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
                self.expr(then_expr)?;
                let jend = self.ctx.emit(oc::JUMP, Value::Null);
                let t = self.ctx.here(); self.ctx.patch(jf, t);
                self.expr(else_expr)?;
                let e = self.ctx.here(); self.ctx.patch(jend, e);
                Ok(())
            }
            // MAP-Literal: je Paar ein 2-Tupel, dann dieselbe Sammelstelle
            // wie die Dict-Comprehension. Kein neuer Opcode.
            Node::MapLit { paare } => {
                for (k, v) in paare {
                    self.expr(k)?;
                    self.expr(v)?;
                    self.ctx.emit(oc::BUILD_TUPLE, json!(2));
                }
                self.ctx.emit(oc::BUILD_TUPLE, json!(paare.len()));
                self.ctx.emit(oc::CALL_BUILTIN, json!(["__dict_from_pairs", 1]));
                Ok(())
            }
            Node::Bereich { .. } => {
                Err("TO steht nur in den eckigen Klammern eines DIM: DIM tage[1 TO 31] AS INTEGER".to_string())
            }
            Node::IsTyp { wert, typ } => {
                let t = typ.to_lowercase();
                let t = crate::namen::typ(&t).map(str::to_string).unwrap_or(t);
                if !self.is_typname_bekannt(&t) {
                    // Eine Variable rechts: gemeint ist meist "dasselbe Objekt",
                    // und das fragt `=` (Glutfaden, 2026-10-15 -- vorher hiess es
                    // nur "unbekannter Typ 'e'").
                    if self.ctx.local_slots.contains_key(t.as_str()) || self.global_slots.contains_key(t.as_str()) || self.is_field(&t) {
                        return Err(format!("IS: '{}' ist eine Variable, kein Typ -- IS prueft den Typ (x IS Klasse); ob zwei Variablen dasselbe Objekt meinen, sagt =", typ));
                    }
                    return Err(unbekannter_typ_msg("IS", typ));
                }
                self.expr(wert)?;
                let c = self.ctx.add_const(json!(t));
                self.ctx.emit(oc::LOAD_CONST, json!(c));
                self.ctx.emit(oc::CALL_BUILTIN, json!(["__is_typ", 2]));
                Ok(())
            }
            Node::SliceAccess { target, lo, hi } => {
                self.expr(target)?;
                if let Some(l) = lo { self.expr(l)?; }
                if let Some(h) = hi { self.expr(h)?; }
                let arg = json!([enc(&CVal::Bool(lo.is_some())), enc(&CVal::Bool(hi.is_some()))]);
                self.ctx.emit(oc::SLICE, arg);
                Ok(())
            }
            Node::Yield(v) => {
                if self.ctx.is_main {
                    return Err("YIELD nur in SUB/FUNCTION erlaubt".into());
                }
                match v {
                    Some(ex) => self.expr(ex)?,
                    None => { let c = self.ctx.add_const(Value::Null); self.ctx.emit(oc::LOAD_CONST, json!(c)); }
                }
                self.ctx.emit(oc::YIELD_VALUE, Value::Null);
                Ok(())
            }
            Node::ListComp { var, iterable, filter, transform } =>
                self.expr_listcomp(var, iterable, filter, transform),
            Node::SetComp { var, iterable, filter, transform } => {
                self.expr_listcomp(var, iterable, filter, transform)?;
                self.ctx.emit(oc::CALL_BUILTIN, json!(["__set_dedup", 1]));
                Ok(())
            }
            Node::DictComp { var, iterable, filter, key, value } =>
                self.expr_dictcomp(var, iterable, filter, key, value),
            other => Err(format!("interner Fehler des Uebersetzers: den Ausdruck {} kennt er nicht -- bitte als Fehler in dhrt melden",
                                 node_name(other))),
        }
    }

    fn expr_unary(&mut self, op: &str, operand: &Node) -> CR {
        self.expr(operand)?;
        match op {
            "-" => { self.ctx.emit(oc::NEG, Value::Null); }
            "not" => { self.ctx.emit(oc::NOT, Value::Null); }
            "bnot" => { self.ctx.emit(oc::BNOT, Value::Null); }
            _ => return Err(format!("Unbekannter unaerer Operator: {}", op)),
        }
        Ok(())
    }

    /// Befehle mit festem Wertevorrat: ein Vergleich mit einem Text ausserhalb
    /// davon ist immer FALSE (bzw. `<>` immer TRUE) -- fast immer ein
    /// Tippfehler, und er faellt nicht auf, weil das Programm einfach den
    /// anderen Zweig nimmt. Glutfaden (2026-10-16) las so jeden
    /// Wahrheitswert einer Datei als Vorgabe: `JSON_TYPE(..) <> "bool"`.
    fn feste_werte(n: &Node) -> Option<(&'static str, &'static [&'static str])> {
        let Node::Call { callee, .. } = n else { return None };
        let Node::Identifier(name) = &**callee else { return None };
        match name.as_str() {
            "json_type" => Some(("JSON_TYPE", &["object", "array", "string", "number", "boolean", "null", "missing"])),
            _ => None,
        }
    }

    fn feste_werte_pruefen(&mut self, befehl: &Node, wert: &Node) {
        let (Some((name, werte)), Node::StringLit(s)) = (Self::feste_werte(befehl), wert) else { return };
        if werte.contains(&s.as_str()) { return; }
        self.warnings.push((self.ctx.cur_line, format!(
            "{} liefert nie \"{}\" -- der Vergleich trifft nie. Moeglich sind: {}.",
            name, s, werte.join(", "))));
    }

    fn expr_binary(&mut self, op: &str, left: &Node, right: &Node) -> CR {
        if op == "=" || op == "<>" {
            self.feste_werte_pruefen(left, right);
            self.feste_werte_pruefen(right, left);
            // `"5" = 5` und `TRUE = 1` sind in Drachenhauch immer FALSE (bzw.
            // `<>` immer TRUE): verschiedene Arten sind nie gleich, und
            // umgewandelt wird nicht. Das ist fast nie gemeint.
            let (l, r) = (self.statischer_typ(left), self.statischer_typ(right));
            if let (Some(l), Some(r)) = (l.as_deref(), r.as_deref()) {
                let zahl = |t: &str| t == "integer" || t == "float";
                let art = |t: &str| if zahl(t) { "Zahl" } else if t == "string" { "Text" } else if t == "boolean" { "Wahrheitswert" } else { "" };
                let (al, ar) = (art(l), art(r));
                if !al.is_empty() && !ar.is_empty() && al != ar {
                    let rat = if (al == "Text") != (ar == "Text") {
                        "VAL(text) oder STR$(zahl) macht beide gleich"
                    } else {
                        "ein Wahrheitswert ist keine Zahl -- direkt fragen: IF fertig THEN"
                    };
                    self.warnings.push((self.ctx.cur_line, format!(
                        "'{}' vergleicht {} mit {} -- das ist immer {}, weil nichts umgewandelt wird: {}.",
                        op, al, ar, if op == "=" { "FALSE" } else { "TRUE" }, rat)));
                }
            }
        }
        if op == "and" || op == "or" {
            // In anderen BASICs sind AND/OR auf Zahlen bitweise (6 AND 3 = 2).
            // Hier sind sie logisch und liefern einen der beiden Werte
            // (6 AND 3 = 3, 6 OR 1 = 6) -- still etwas anderes.
            if self.statischer_typ(left).as_deref() == Some("integer")
                && self.statischer_typ(right).as_deref() == Some("integer") {
                let (w, b, bsp) = if op == "and" { ("AND", "BAND", "6 AND 3 ergibt 3, nicht 2") }
                                  else { ("OR", "BOR", "6 OR 1 ergibt 6, nicht 7") };
                self.warnings.push((self.ctx.cur_line, format!(
                    "{} verknuepft hier zwei Ganzzahlen. In Drachenhauch ist {} logisch und liefert einen der beiden Werte ({}) -- fuer Bits {} nehmen, fuer Wahrheitswerte vergleichen (x <> 0).", w, w, bsp, b)));
            }
        }
        if op == "and" {
            self.expr(left)?;
            self.ctx.emit(oc::DUP, Value::Null);
            let j = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
            self.ctx.emit(oc::POP, Value::Null);
            self.expr(right)?;
            let t = self.ctx.here(); self.ctx.patch(j, t);
            return Ok(());
        }
        if op == "or" {
            self.expr(left)?;
            self.ctx.emit(oc::DUP, Value::Null);
            let j = self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null);
            self.ctx.emit(oc::POP, Value::Null);
            self.expr(right)?;
            let t = self.ctx.here(); self.ctx.patch(j, t);
            return Ok(());
        }
        self.expr(left)?;
        self.expr(right)?;
        let code = match op {
            "+" => oc::ADD, "-" => oc::SUB, "*" => oc::MUL, "/" => oc::DIV,
            "mod" => oc::MOD, "^" => oc::POW, "\\" => oc::INT_DIV,
            "=" => oc::EQ, "<>" => oc::NEQ, "<" => oc::LT, ">" => oc::GT,
            "<=" => oc::LEQ, ">=" => oc::GEQ,
            "band" => oc::BAND, "bor" => oc::BOR, "bxor" => oc::BXOR,
            "shl" => oc::SHL, "shr" => oc::SHR, "in" => oc::IN_OP,
            _ => return Err(format!("Unbekannter Operator: {}", op)),
        };
        self.ctx.emit(code, Value::Null);
        Ok(())
    }

    /// Eine Koroutine als Anweisung (`warten(3)` mit YIELD in `warten`):
    /// Der Aufruf liefert nur das COROUTINE-Handle, und weggeworfen laeuft
    /// sie nie -- still, kein Schritt davon geschieht. In einer Szene, die
    /// einen Helfer mit YIELD aufruft, wartet so nichts (Buch "Kleine
    /// Wunder", Kapitel 21). Eine Warnung, mit dem Weg hinaus.
    fn koroutine_verworfen(&mut self, expr: &Node) {
        let Node::Call { callee, .. } = expr else { return };
        let (name, ist) = match &**callee {
            Node::Identifier(n) => {
                let low = n.to_lowercase();
                let lokal = self.ctx.local_slots.contains_key(n) || self.global_vars.contains(n);
                let methode = self.ctx.current_class.clone()
                    .and_then(|cn| self.find_method_sig(&cn, &low).map(|s| s.is_coroutine));
                let ist = if lokal { false } else if let Some(m) = methode { m } else {
                    self.fn_sigs.get(&low).map_or(false, |s| s.is_coroutine)
                };
                (n.clone(), ist)
            }
            Node::MemberAccess { target, name } => {
                let ist = self.statischer_typ(target)
                    .and_then(|k| self.find_method_sig(&k, &name.to_lowercase()).map(|s| s.is_coroutine))
                    .unwrap_or(false);
                (name.clone(), ist)
            }
            _ => return,
        };
        if ist {
            self.warnings.push((self.ctx.cur_line, format!(
                "'{}' ist eine Koroutine (sie enthaelt YIELD) -- als Anweisung aufgerufen, entsteht sie nur und laeuft nie. \
                 Das Ergebnis aufheben und mit CORO_RESUME fortsetzen: DIM c AS COROUTINE : c = {}(...)",
                name, name)));
        }
    }

    /// Eine SUB liefert keinen Wert -- `x = meineSub()` bricht sonst erst zur
    /// Laufzeit ab ("Erwartet INTEGER, erhalten NIL"), und zwar an der
    /// ZUWEISUNG, nicht am Aufruf.
    fn pruefe_sub_als_wert(&self, name: &str) -> Result<(), String> {
        if let Some(sig) = self.fn_sigs.get(&name.to_lowercase()) {
            // Eine SUB mit YIELD ist eine Coroutine -- ihr Aufruf liefert das
            // COROUTINE-Handle, nicht NIL.
            if sig.return_type.is_empty() && !sig.is_coroutine {
                return Err(format!(
                    "'{}' ist eine SUB und liefert keinen Wert -- fuer ein Ergebnis FUNCTION {}(...) AS <Typ> mit RETURN",
                    name, name));
            }
        }
        Ok(())
    }

    /// Benannte Argumente an einen Builtin (`CIRCLE(x: 10, y: 20, r: 5)`) in
    /// die Reihenfolge seiner Signatur legen; eine ausgelassene Stelle davor
    /// fuellt ihre Vorgabe aus dem Index (`farbe: INTEGER = -1`). `Ok(None)`:
    /// gemeint ist kein Builtin (eigene Funktion, Variable, Methode,
    /// Bibliothek) -- dort gilt der bisherige Weg. Danach sieht der Aufruf
    /// aus, als stuenden alle Werte an ihrer Stelle; Sonderwege, Pruefungen
    /// und Laufzeit merken nichts.
    fn builtin_benannt(&self, name: &str, args: &[Node]) -> Result<Option<Vec<Node>>, String> {
        if self.fn_sigs.contains_key(name) || self.ctx.local_slots.contains_key(name)
            || self.global_vars.contains(name) || self.ffi_decls.contains_key(&name.to_lowercase()) {
            return Ok(None);
        }
        if let Some(cn) = &self.ctx.current_class {
            if self.resolve_method(cn, name) { return Ok(None); }
        }
        let kanonisch = self.resolve_builtin_alias(name);
        if !is_known_builtin(&kanonisch) || kanonisch.starts_with("__") { return Ok(None); }
        let gross = name.to_uppercase();
        let Some((params, variadisch)) = builtin_params_von(name, &kanonisch) else {
            return Err(format!(
                "{}: benannte Argumente gehen hier nicht -- die Signatur dieses Befehls nennt keine Parameternamen",
                gross));
        };
        let liste = || params.iter().map(|p| p.anzeige.clone()).collect::<Vec<_>>().join(", ");
        let n_pos = args.iter().position(|a| matches!(a, Node::NamedArg { .. })).unwrap_or(args.len());
        if args[n_pos..].iter().any(|a| !matches!(a, Node::NamedArg { .. })) {
            return Err(format!(
                "{}: nach einem benannten Argument muessen alle weiteren benannt sein (name: wert)",
                gross));
        }
        if n_pos > params.len() {
            return Err(format!(
                "{}: {} Werte nach Stelle, die Signatur hat nur {} benennbare Parameter ({}){}",
                gross, n_pos, params.len(), liste(),
                if *variadisch { " -- die weiteren nach `...` gehen nur ohne Namen" } else { "" }));
        }
        let mut stellen: Vec<Option<Node>> = vec![None; params.len()];
        for (i, a) in args[..n_pos].iter().enumerate() { stellen[i] = Some(a.clone()); }
        for a in &args[n_pos..] {
            let Node::NamedArg { name: an, value } = a else { continue };
            let key = an.trim_end_matches('$').to_lowercase();
            let Some(i) = params.iter().position(|p| p.name == key)
                .or_else(|| param_zweitname(&[name.to_lowercase().as_str(), kanonisch.to_lowercase().as_str()],
                    params.iter().map(|p| p.name.as_str()), &key)) else {
                let hinweis = crate::aehnlich::hinweis_klein(&key, params.iter().map(|p| p.name.as_str()));
                return Err(format!("{}: kein Parameter '{}'.{} Die Parameter heissen {}",
                    gross, an, hinweis, liste()));
            };
            if stellen[i].is_some() {
                return Err(format!("{}: Parameter '{}' ist doppelt belegt", gross, params[i].anzeige));
            }
            stellen[i] = Some((**value).clone());
        }
        let letzte = stellen.iter().rposition(|s| s.is_some()).map(|i| i + 1).unwrap_or(0);
        let belegt: Vec<bool> = stellen.iter().map(|s| s.is_some()).collect();
        let mut raus = Vec::with_capacity(letzte);
        for (i, s) in stellen.into_iter().enumerate() {
            let p = &params[i];
            match s {
                Some(n) => raus.push(n),
                None if !p.optional => return Err(format!(
                    "{}: Parameter '{}' fehlt", gross, p.anzeige)),
                None if i >= letzte => break,
                None => match &p.vorgabe {
                    Some(v) => raus.push(crate::parser::parse_expression(v).map_err(|e| format!(
                        "{}: die Vorgabe von '{}' ({}) laesst sich nicht lesen: {}", gross, p.anzeige, v, e))?),
                    None => {
                        let spaeter = (i + 1..letzte).filter(|&j| belegt[j])
                            .map(|j| format!("'{}'", params[j].anzeige)).collect::<Vec<_>>().join(", ");
                        return Err(format!(
                            "{}: '{}' hat keine Vorgabe -- wer {} benennt, gibt '{}' mit an",
                            gross, p.anzeige, spaeter, p.anzeige));
                    }
                },
            }
        }
        Ok(Some(raus))
    }

    fn expr_call(&mut self, callee: &Node, args: &[Node]) -> CR {
        if let Node::Identifier(f) = callee {
            if args.iter().any(|a| matches!(a, Node::NamedArg { .. })) {
                if let Some(neu) = self.builtin_benannt(f, args)? {
                    return self.expr_call(callee, &neu);
                }
            }
        }
        // Ein Feld, das an einen Aufruf geht, kann dort wachsen oder schrumpfen.
        for a in args {
            let a = if let Node::NamedArg { value, .. } = a { &**value } else { a };
            if let Node::Identifier(n) = a { self.ctx.grenz_frei.insert(n.to_lowercase()); }
        }
        if let Node::MemberAccess { target, .. } = callee {
            if let Node::Identifier(n) = &**target { self.ctx.grenz_frei.insert(n.to_lowercase()); }
        }
        if let Some(typ) = array_of_type_typ(callee, args) {
            let t = typ.to_lowercase();
            if matches!(t.as_str(), "nil" | "array" | "map") {
                return Err(format!("ARRAY_OF_TYPE: {} geht nicht -- gemeint ist der Typ der Elemente, eine Klasse oder ein Werttyp wie INTEGER", typ.to_uppercase()));
            }
            if !self.is_typname_bekannt(&t) {
                return Err(unbekannter_typ_msg("ARRAY_OF_TYPE", typ));
            }
            self.expr(&args[0])?;
            let c = self.ctx.add_const(json!(t));
            self.ctx.emit(oc::LOAD_CONST, json!(c));
            self.ctx.emit(oc::CALL_BUILTIN, json!(["__array_of_type", 2]));
            return Ok(());
        }
        // SIZEOF(typ) / OFFSETOF(struct, feld): feste Zahlen beim Uebersetzen.
        if let Node::Identifier(f) = callee {
            if (f == "sizeof" || f == "offsetof") && !self.ctx.local_slots.contains_key(f.as_str())
                && !self.fn_sigs.contains_key(f.as_str()) {
                let wert = self.groesse_oder_lage(f, args)?;
                let c = self.ctx.add_const(json!(wert));
                self.ctx.emit(oc::LOAD_CONST, json!(c));
                return Ok(());
            }
            // LEN eines Feldes von Structs: die Zahl der Structs, nicht der Bytes.
            if f == "len" && args.len() == 1 && !self.ctx.local_slots.contains_key("len") && !self.fn_sigs.contains_key("len") {
                if let Some(Ok(o)) = self.struct_ort(&args[0]) {
                    if o.anzahl == STRUCT_DYN && o.dyn_.is_empty() {
                        // Mit mehreren Dimensionen die erste, wie bei jedem Feld.
                        self.struct_basis_laden(&o)?;
                        let g = self.ctx.add_const(json!(o.groesse * o.innen.iter().map(|&k| k as usize).product::<usize>()));
                        self.ctx.emit(oc::LOAD_CONST, json!(g));
                        self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_anzahl", 2]));
                        return Ok(());
                    }
                }
            }
        }
        // Methoden-Aufruf obj.method(...) (auch Container-Methoden wie .length()).
        if let Node::MemberAccess { target, name } = callee {
            // Benannte Argumente: Namen und Vorgaben kommen aus dem Typ, den das
            // Objekt beim Uebersetzen hat -- bei einer Schnittstelle aus ihrem
            // Kopf, auch wenn die Klasse dahinter ihre Parameter anders nennt.
            // Uebrig bleibt ein Aufruf nach Stellen, wie er immer war.
            let benannt = args.iter().any(|a| matches!(a, Node::NamedArg { .. }));
            // `SUPER.Methode(...)` (WP G): wie ein Methodenaufruf auf Self,
            // aber die Suche beginnt bei der ELTERNklasse. Ueber CALL_METHOD
            // faende sie wieder die ueberschreibende Methode -- also sich
            // selbst, endlos.
            if matches!(&**target, Node::Identifier(n) if n == "super") {
                let Some(cn) = self.ctx.current_class.clone() else {
                    return Err("SUPER geht nur in einer Methode".into());
                };
                let eltern = self.classes.get(&cn).map(|c| c.parent_name.clone()).unwrap_or_default();
                if eltern.is_empty() {
                    return Err(format!(
                        "SUPER.{}: Klasse {} hat keine Elternklasse (kein EXTENDS)",
                        name, cn));
                }
                if !self.resolve_method(&eltern, name) {
                    return Err(format!(
                        "SUPER.{}: {} und ihre Elternklassen haben keine Methode '{}'",
                        name, eltern, name));
                }
                self.ctx.emit(oc::LOAD_SELF, Value::Null);
                if benannt {
                    let aktionen = self.resolve_method_named_args(&eltern, name, args)?;
                    let n = aktionen.len();
                    self.aktionen_laden(aktionen)?;
                    self.ctx.emit(oc::CALL_SUPER, json!([eltern, name, n]));
                    return Ok(());
                }
                for a in args { self.expr(a)?; }
                self.ctx.emit(oc::CALL_SUPER, json!([eltern, name, args.len()]));
                return Ok(());
            }
            self.warn_unbekanntes_mitglied(target, name, true)?;
            if benannt {
                let klasse = self.statischer_typ(target).ok_or_else(|| format!(
                    "{}: benannte Argumente bei einer Methode brauchen den Typ von '{}' beim \
                     Uebersetzen -- hier ist er unbekannt (eine Variable mit DIM ... AS Klasse hat ihn)",
                    name, ausdruck_kurz(target)))?;
                // Eine abstrakte Klasse kann einen Kopf ihrer Schnittstelle
                // offen lassen -- dann sagt die Schnittstelle, wie er heisst.
                let klasse = if self.find_method_sig(&klasse, name).is_some() { klasse } else {
                    self.zusagen(&klasse).into_iter()
                        .find(|s| self.find_method_sig(s, name).is_some()).unwrap_or(klasse)
                };
                let Some(sig) = self.find_method_sig(&klasse, name) else {
                    return Err(format!("{}: benannte Argumente gehen nur bei Methoden von Klassen und Schnittstellen, nicht bei {}",
                        name, Self::typ_klartext(&klasse)));
                };
                let (byref, namen) = (sig.param_byref.clone(), sig.param_names.clone());
                let ws = self.arg_warnungen(&format!("{}.{}", Self::typ_klartext(&klasse), name), sig, args);
                self.warnings.extend(ws);
                let aktionen = self.resolve_method_named_args(&klasse, name, args)?;
                self.expr(target)?;
                return self.methode_rufen_aktionen(name, aktionen, &byref, &namen);
            }
            let mut byref: Vec<bool> = Vec::new();
            if let Some(klasse) = self.statischer_typ(target) {
                if let Some(sig) = self.find_method_sig(&klasse, name) {
                    byref = sig.param_byref.clone();
                    let ws = self.arg_warnungen(&format!("{}.{}", Self::typ_klartext(&klasse), name), sig, args);
                    self.warnings.extend(ws);
                }
            }
            self.expr(target)?;
            return self.methode_rufen(name, args, &byref);
        }
        let name = match callee {
            Node::Identifier(n) => n.clone(),
            // Der Aufruf eines WERTES: `addiere(10)(5)`, `aktionen[i]()`,
            // `(FUNCTION(x) x * 2)(21)`. Derselbe Weg wie eine FUNCREF-Variable.
            _ => {
                if args.iter().any(|a| matches!(a, Node::NamedArg { .. })) {
                    return Err("Benannte Argumente gehen nur bei SUB/FUNCTION/NEW, nicht beim Aufruf eines Wertes".into());
                }
                self.expr(callee)?;
                for a in args { self.expr(a)?; }
                self.ctx.emit(oc::CALL_VALUE, json!([ausdruck_kurz(callee), args.len()]));
                return Ok(());
            }
        };
        let has_named = args.iter().any(|a| matches!(a, Node::NamedArg { .. }));
        let is_local = self.ctx.local_slots.contains_key(&name);
        let is_global = self.global_vars.contains(&name);
        // Review-Fund: der implizite Methoden-Aufruf lief bisher IMMER zuerst
        // (vor der is_local/is_global-Pruefung) -- ein Parameter oder eine
        // lokale Variable mit demselben Namen wie eine Methode dieser Klasse
        // (z.B. `DIM update AS FUNCREF` in einer Klasse mit `SUB update()`)
        // wurde beim Aufruf `update(x)` also STILLSCHWEIGEND ignoriert und
        // immer die Methode aufgerufen. Der freie-Funktions-Pfad direkt
        // darunter behandelt dieselbe Situation seit jeher als Compile-Fehler
        // ("Namens-Kollision") -- jetzt symmetrisch fuer Methoden.
        if is_local || is_global {
            if let Some(cn) = self.ctx.current_class.clone() {
                if self.resolve_method(&cn, &name) {
                    return Err(format!(
                        "Namens-Kollision: '{}' ist zugleich eine Variable/ein Parameter \
                         und eine Methode dieser Klasse -- beim Aufruf verdeckt die \
                         Variable die Methode. Benenne eines von beiden um.", name));
                }
            }
        } else if let Some(cn) = self.ctx.current_class.clone() {
            // Impliziter Methoden-Aufruf: bare Name = Methode der eigenen Klasse.
            if self.resolve_method(&cn, &name) {
                let mut byref: Vec<bool> = Vec::new();
                let mut namen: Vec<String> = Vec::new();
                if let Some(sig) = self.find_method_sig(&cn, &name) {
                    byref = sig.param_byref.clone();
                    namen = sig.param_names.clone();
                    let ws = self.arg_warnungen(&format!("{}.{}", Self::typ_klartext(&cn), name), sig, args);
                    self.warnings.extend(ws);
                }
                if has_named {
                    let aktionen = self.resolve_method_named_args(&cn, &name, args)?;
                    self.ctx.emit(oc::LOAD_SELF, Value::Null);
                    return self.methode_rufen_aktionen(&name, aktionen, &byref, &namen);
                }
                self.ctx.emit(oc::LOAD_SELF, Value::Null);
                return self.methode_rufen(&name, args, &byref);
            }
            // Ein Feld der Klasse, das eine Funktion haelt (`DIM zug AS
            // FUNCREF`): `zug(t, dt)` ruft den Wert in `Self.zug` -- wie ein
            // Feld sonst auch ohne `Self.` gemeint ist. Vor den globalen
            // Funktionen, wie die Methoden (Buch "Kleine Wunder", Kapitel 20).
            if self.feld_typ(&cn, &name.to_lowercase()).map_or(false, |t| t == "funcref") {
                if has_named {
                    return Err("Benannte Argumente gehen nur bei SUB/FUNCTION/NEW, nicht beim Aufruf eines Wertes".into());
                }
                let feld = Node::MemberAccess {
                    target: Box::new(Node::Identifier("self".into())),
                    name: name.clone(),
                };
                self.expr(&feld)?;
                for a in args { self.expr(a)?; }
                self.ctx.emit(oc::CALL_VALUE, json!([name.clone(), args.len()]));
                return Ok(());
            }
        }
        if let Some(d) = self.ffi_decls.get(&name.to_lowercase()).cloned() {
            if is_local || is_global {
                return Err(format!(
                    "Namens-Kollision: '{}' ist zugleich eine Variable und eine Funktion aus einer Bibliothek (DECLARE in {}) -- benenne eines von beiden um.", name, self.wo(d.zeile)));
            }
            return self.emit_ffi_call(&d.anzeige.clone(), &d, args);
        }
        // Namens-Kollision: eine Variable verdeckt eine gleichnamige SUB/FUNCTION
        // (case-insensitiv). Beim Aufruf gewinnt die Variable -> sonst kryptisches
        // "nicht aufrufbar" zur Laufzeit. Klare Meldung schon beim Kompilieren.
        if self.fn_sigs.contains_key(&name) && (is_local || is_global) {
            // Eine CONST ist keine "Variable" -- und wer `CONST AUSLASSEN`
            // neben `FUNCTION auslassen` schreibt, sieht zwei Namen
            // (Bildzwilling, Befund 9). Die Meldung sagt, warum es einer ist.
            if self.ctx.ist_lokale_konst(&name)
                || (!is_local && self.global_consts.contains(&name.to_lowercase())) {
                return Err(format!(
                    "Namens-Kollision: '{}' ist zugleich eine Konstante (CONST) und eine SUB/FUNCTION -- \
                     Gross-/Kleinschreibung zaehlt bei Namen nicht, '{}' und '{}' sind derselbe Name. \
                     Benenne eines von beiden um.", name, name.to_uppercase(), name.to_lowercase()));
            }
            return Err(format!(
                "Namens-Kollision: '{}' ist zugleich eine Variable und eine \
                 SUB/FUNCTION -- beim Aufruf verdeckt die Variable die Funktion. \
                 Benenne eines von beiden um.", name));
        }
        // User-Funktion (Variable gleichen Namens verschattet sie).
        if self.fn_sigs.contains_key(&name) && !is_local && !is_global {
            let ws = self.arg_warnungen(&name, &self.fn_sigs[&name], args);
            self.warnings.extend(ws);
            let byref = self.fn_sigs[&name].param_byref.clone();
            if self.fn_sigs[&name].is_variadic {
                if has_named { return Err(format!("{}: keine Named-Args bei variadic", name)); }
                // BYREF + variadic: BYREF-Parameter liegen positional vor dem
                // variadic-Rest, je Argument capturen/laden, der Rest normal.
                let mut caps: Vec<ByrefCap> = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    if byref.get(i).copied().unwrap_or(false) {
                        let leihe = self.byref_leihen(&name, args, a);
                        caps.push(self.emit_byref_capture_and_load(a, leihe)?);
                    } else {
                        self.expr(a)?;
                    }
                }
                self.ctx.emit(oc::CALL_USER, json!([name, args.len()]));
                self.emit_byref_writeback(&caps);
                return Ok(());
            }
            let actions = self.resolve_named_args(&name, args)?;
            let n = actions.len();
            let mut caps: Vec<ByrefCap> = Vec::new();
            for (i, act) in actions.into_iter().enumerate() {
                if byref.get(i).copied().unwrap_or(false) {
                    match act {
                        RArg::Expr(e) => {
                            let leihe = self.byref_leihen(&name, args, e);
                            caps.push(self.emit_byref_capture_and_load(e, leihe)?);
                        }
                        RArg::Default(_) => return Err(format!(
                            "{}: BYREF-Parameter '{}' braucht ein zuweisbares Argument",
                            name, self.fn_sigs[&name].param_names.get(i)
                                .cloned().unwrap_or_default())),
                    }
                } else {
                    match act {
                        RArg::Expr(e) => self.expr(e)?,
                        RArg::Default(cv) => {
                            let c = self.ctx.add_const(enc(&cv));
                            self.ctx.emit(oc::LOAD_CONST, json!(c));
                        }
                    }
                }
            }
            self.ctx.emit(oc::CALL_USER, json!([name, n]));
            self.emit_byref_writeback(&caps);   // No-Op ohne BYREF-Parameter
            return Ok(());
        }
        if has_named {
            return Err(format!("{}: Named-Args nur bei SUB/FUNCTION", name));
        }
        // Globale FUNCREF-Variable -> CALL_VALUE, sonst Builtin.
        //
        // Eine Variable, die wie ein Builtin heisst (`deg = DEG(x)`,
        // `len = LEN(s)`), ist in BASIC Alltag. Ist ihr angesagter Typ bekannt
        // und kein FUNCREF, kann mit `NAME(...)` nur der Builtin gemeint sein
        // -- eine FLOAT laesst sich nicht aufrufen. Bis 2026-09-04 lief das
        // ueber CALL_VALUE, brach zur Laufzeit ab ("kann nicht wie eine
        // Funktion aufgerufen werden") und --check schwieg dazu; gefunden am
        // Beispiel 145 (`deg = DEG(winkel)`). Verdecken tut damit nur noch
        // eine FUNCREF -- und der Sonderfall, dass der Typ unbekannt ist
        // (zweimal mit verschiedenem Typ deklariert); dort waere die
        // Entscheidung geraten.
        let variable_gemeint = (is_global || is_local) && !matches!(
            self.angesagter_typ(&name),
            Some(t) if t != "funcref" && is_known_builtin(&self.resolve_builtin_alias(&name)));
        if variable_gemeint {
            self.load_var(&name);
            for a in args { self.expr(a)?; }
            // Name mitgeben, damit die VM bei nicht-aufrufbarem Wert (Variable
            // verdeckt z.B. einen Builtin) eine klare Meldung geben kann.
            self.ctx.emit(oc::CALL_VALUE, json!([name, args.len()]));
        } else {
            // Aliasierten Builtin-Namen auf den kanonischen zurueckabbilden
            // (j_parse -> json_parse), damit dhrt ihn nativ findet.
            let bname = self.resolve_builtin_alias(&name);
            // So heisst der Befehl im Quelltext -- in Warnungen und Meldungen
            // steht DIESER Name, nicht der, auf den er abgebildet wurde.
            let anzeige = name.to_uppercase();
            // Systemischer G1-Fix: kennt dhrt diesen Builtin ueberhaupt? Wenn
            // nicht, ist es vermutlich ein Tippfehler (oder ein veralteter/
            // entfernter Builtin) -> es wuerde erst zur LAUFZEIT scheitern.
            // Hier als nicht-fatale Warnung melden (--check zeigt es im Editor).
            if !is_known_builtin(&bname) {
                self.warnings.push((self.ctx.cur_line, format!(
                    "Unbekannter Befehl '{}' -- dhrt kennt ihn nicht (Tippfehler? \
                     oder veraltet/entfernt). Der Aufruf schlaegt sonst \
                     erst zur Laufzeit fehl.{}{}", bname.to_uppercase(),
                    match crate::umstieg::befehl(&bname.to_lowercase()) {
                        Some(h) => format!(" {}: {}.", bname.to_uppercase(), h),
                        None => String::new(),
                    },
                    aehnliche_builtins(&bname))));
            }
            // FILE_SAVE_DIALOG(titel, name, endungen) -- anders als
            // FILE_OPEN_DIALOG(titel, endungen). Steht an zweiter Stelle nur
            // eine Endung, war der Filter gemeint, und der Dialog schlaegt
            // eine Datei "pdf" vor (so stand es im Studio bis 2026-11-22).
            if bname.eq_ignore_ascii_case("file_save_dialog") && args.len() == 2 {
                if let Node::StringLit(s) = &args[1] {
                    let t = s.trim();
                    if !t.is_empty() && !t.contains('.')
                        && t.chars().all(|c| c.is_ascii_alphanumeric() || c == ',' || c == ';' || c == ' ') {
                        self.warnings.push((self.ctx.cur_line, format!(
                            "FILE_SAVE_DIALOG: das zweite Argument ist der vorgeschlagene Dateiname, \
                             nicht die Endung -- \"{}\" wird so zum Namen der Datei. Mit Filter: \
                             FILE_SAVE_DIALOG(titel, \"name.{}\", \"{}\") (anders als \
                             FILE_OPEN_DIALOG(titel, endungen)).",
                            t, t.split(|c| c == ',' || c == ';').next().unwrap_or(t).trim(), t)));
                    }
                }
            }
            // Passt die Argumentzahl? Zu WENIGE meldet die Laufzeit selbst.
            // Zu VIELE geht je nach Builtin unterschiedlich aus, und der
            // Compiler kann nicht wissen, welcher Fall vorliegt:
            //
            //   * die 661 Builtins in `builtins.rs` pruefen mit `arity!` und
            //     BRECHEN AB ("MID$: erwartet 2 bis 3 Argumente, erhalten 4"),
            //   * alles was ueber `try_*` in `vm.rs` laeuft (Grafik, gui, db,
            //     zeit, ...) greift seine Argumente per Index ab und
            //     IGNORIERT den Rest stillschweigend.
            //
            // Die Meldung sagt darum nicht mehr voraus, was passiert -- sie
            // hat frueher "ueberzaehlige werden ignoriert" versprochen und
            // damit bei zwei Dritteln der Builtins beruhigt, obwohl das
            // Programm gleich darauf abbrach. Fuer den Aufrufer ist die
            // Handlung ohnehin in beiden Faellen dieselbe: weglassen.
            //
            // Ein Verhaltensbit im Index waere die genauere Variante -- aber
            // auch wieder eine von Hand gepflegte Liste neben dem Quelltext.
            else if let Some((min, max)) = builtin_arity().get(&bname).copied()
                .or_else(|| crate::nachgeladen::arity(&bname)) {
                // Seit 2026.54 ein Fehler beim Uebersetzen (bis dahin eine
                // Warnung): zu viele brachen bei zwei Dritteln der Builtins zur
                // Laufzeit ab und wurden beim Rest still verworfen, zu wenige
                // brachen immer ab -- beides erst, wenn die Zeile lief.
                let n = args.len();
                if n > max || n < min {
                    // Mit der Aufrufform aus dem Index (wie die Laufzeit) und
                    // dem Hinweis fuer Umsteiger (RGB("FF0000")).
                    let mut m = crate::vm::mit_signatur(&format!("{}: erwartet {}, erhalten {}",
                        anzeige.to_uppercase(), arity_text(min, max), n));
                    if let Some(Node::StringLit(t)) = args.first() {
                        m.push_str(&crate::umstieg::text_statt_zahl(&bname, t));
                    }
                    self.spaete_fehler.push((self.ctx.cur_line, m));
                }
            }
            // Ein Handle an einem Parameter einer anderen Art (ein PDF an
            // XLSX_*): die Laufzeit bricht dort ab (`handle.rs`); kennt der
            // Compiler die Art der Variablen schon, sagt er es vorher.
            if let Some(hb) = crate::handle::befehl(&bname) {
                for &(stelle, soll) in &hb.nimmt {
                    let Some(arg) = args.get(stelle) else { continue };
                    let Some(ist) = self.statischer_typ(arg).and_then(|t| crate::handle::art(&t)) else { continue };
                    if ist != soll {
                        self.warnings.push((self.ctx.cur_line,
                            crate::handle::verwechselt(&anzeige, stelle, soll, ist)));
                    }
                }
            }
            // Gehoert der Befehl zu einem Modul, das nicht importiert ist?
            // Eine Meldung je MODUL, nicht je Aufruf.
            if let Some(modul) = builtin_modul().get(&bname) {
                if !self.importierte_module.contains(modul)
                    && !self.gemeldete_module.contains(modul) {
                    self.gemeldete_module.insert(modul.clone());
                    self.warnings.push((self.ctx.cur_line, format!(
                        "{} gehoert zum Modul '{}', aber IMPORT \"{}\" fehlt. \
                         Das Programm laeuft trotzdem -- dhrt kennt die Module nativ, der \
                         Preprocessor macht aus der Zeile einen Kommentar. Ohne sie ist \
                         aber `DIM x AS <Modultyp>` ein Fehler, und man sieht dem \
                         Quelltext nicht an, worauf er aufbaut.",
                        anzeige, modul, modul)));
                }
            }
            for a in args { self.expr(a)?; }
            // Hiess der Befehl im Quelltext anders (neuer Name aus namen.rs,
            // `IMPORT ... AS`), geht der geschriebene Name mit: eine Meldung
            // nennt dann ihn statt des alten (Vm::fehler_benennen).
            if anzeige.eq_ignore_ascii_case(&bname) {
                self.ctx.emit(oc::CALL_BUILTIN, json!([bname, args.len()]));
            } else {
                self.ctx.emit(oc::CALL_BUILTIN, json!([bname, args.len(), anzeige]));
            }
        }
        Ok(())
    }

    // ---------------------------------------------------- BYREF (Copy-In/Copy-Out)
    /// Argumente und Aufruf einer Methode; das Objekt liegt schon auf dem
    /// Stapel. Hat die (statisch bekannte) Methode BYREF-Parameter, werden die
    /// Argumente dort wie bei CALL_USER erfasst und nach dem Aufruf
    /// zurueckgeschrieben -- bis 2026-10-14 nahm eine Methode BYREF still als
    /// BYVAL (Glutfaden: `ebenen.zusammensetzen(farbe, typ, fertig)` blieb leer).
    /// Argumente nach Stellen geordnet (aus `resolve_args_with_sig`) auf den
    /// Stapel: ein Ausdruck oder die Vorgabe der Signatur.
    fn aktionen_laden(&mut self, aktionen: Vec<RArg>) -> CR {
        for act in aktionen {
            match act {
                RArg::Expr(e) => self.expr(e)?,
                RArg::Default(cv) => { let c = self.ctx.add_const(enc(&cv)); self.ctx.emit(oc::LOAD_CONST, json!(c)); }
            }
        }
        Ok(())
    }

    /// Wie `methode_rufen`, mit benannten Argumenten schon nach Stellen
    /// geordnet; das Objekt liegt bereits auf dem Stapel.
    fn methode_rufen_aktionen(&mut self, name: &str, aktionen: Vec<RArg>, byref: &[bool], namen: &[String]) -> CR {
        let n = aktionen.len();
        let stellen: Vec<usize> = (0..n).filter(|&i| byref.get(i).copied().unwrap_or(false)).collect();
        if stellen.is_empty() {
            self.aktionen_laden(aktionen)?;
            self.ctx.emit(oc::CALL_METHOD, json!([name, n]));
            return Ok(());
        }
        let mut caps: Vec<ByrefCap> = Vec::new();
        for (i, act) in aktionen.into_iter().enumerate() {
            match act {
                RArg::Expr(e) if stellen.contains(&i) =>
                    caps.push(self.emit_byref_capture_and_load(e, None).map_err(|e| format!("{}: {}", name, e))?),
                RArg::Expr(e) => self.expr(e)?,
                RArg::Default(_) if stellen.contains(&i) => return Err(format!(
                    "{}: BYREF-Parameter '{}' braucht ein zuweisbares Argument", name,
                    namen.get(i).cloned().unwrap_or_default())),
                RArg::Default(cv) => { let c = self.ctx.add_const(enc(&cv)); self.ctx.emit(oc::LOAD_CONST, json!(c)); }
            }
        }
        self.ctx.emit(oc::CALL_METHOD_BYREF, json!([name, n, stellen]));
        self.emit_byref_writeback(&caps);
        Ok(())
    }

    fn methode_rufen(&mut self, name: &str, args: &[Node], byref: &[bool]) -> CR {
        let stellen: Vec<usize> = (0..args.len())
            .filter(|&i| byref.get(i).copied().unwrap_or(false)).collect();
        if stellen.is_empty() {
            for a in args { self.expr(a)?; }
            self.ctx.emit(oc::CALL_METHOD, json!([name, args.len()]));
            return Ok(());
        }
        let mut caps: Vec<ByrefCap> = Vec::new();
        for (i, a) in args.iter().enumerate() {
            if stellen.contains(&i) {
                caps.push(self.emit_byref_capture_and_load(a, None).map_err(|e| format!("{}: {}", name, e))?);
            } else {
                self.expr(a)?;
            }
        }
        self.ctx.emit(oc::CALL_METHOD_BYREF, json!([name, args.len(), stellen]));
        self.emit_byref_writeback(&caps);
        Ok(())
    }

    /// Frischer anonymer Local-Slot (kein DECLARE_LOCAL noetig -- vorab aus
    /// local_defaults alloziert). Name garantiert eindeutig via Slot-Index.
    fn fresh_byref_temp(&mut self) -> usize {
        self.ctx.reserve_temp(&format!("__byref_t{}", self.ctx.local_types.len()))
    }

    /// Erfasst die lvalue-Adresse eines BYREF-Arguments (vor dem Call) in Temps
    /// UND laedt den aktuellen Wert als Argument auf den Stack. Liefert die
    /// Capture-Info fuer das spaetere Write-Back. Fehler, wenn das Argument
    /// keine zuweisbare Form (Identifier/Index/Member) ist.
    fn emit_byref_capture_and_load(&mut self, arg: &Node, leihe: Option<(i64, usize)>) -> Result<ByrefCap, String> {
        match arg {
            Node::Identifier(n) => {
                // Das Zurueckschreiben waere eine Zuweisung.
                self.pruefe_konst_ziel(n)?;
                match leihe {
                    Some((code, slot)) => { self.ctx.emit(code, json!(slot)); }
                    None => self.load_var(n),
                }
                Ok(ByrefCap::Var(n.clone()))
            }
            Node::IndexAccess { target, indices } => {
                let arr_tmp = self.fresh_byref_temp();
                self.expr(target)?;
                self.ctx.emit(oc::STORE_LOCAL, json!(arr_tmp));
                let mut ix_tmps = Vec::new();
                for ix in indices {
                    let t = self.fresh_byref_temp();
                    self.expr(ix)?;
                    self.ctx.emit(oc::STORE_LOCAL, json!(t));
                    ix_tmps.push(t);
                }
                // aktuellen Wert laden: arr[ix..]
                self.ctx.emit(oc::LOAD_LOCAL, json!(arr_tmp));
                for t in &ix_tmps { self.ctx.emit(oc::LOAD_LOCAL, json!(*t)); }
                self.ctx.emit(oc::LOAD_INDEX, json!(ix_tmps.len()));
                Ok(ByrefCap::Index { arr_tmp, ix_tmps })
            }
            Node::MemberAccess { target, name } => {
                let obj_tmp = self.fresh_byref_temp();
                self.expr(target)?;
                self.ctx.emit(oc::STORE_LOCAL, json!(obj_tmp));
                self.ctx.emit(oc::LOAD_LOCAL, json!(obj_tmp));
                let idx = self.ctx.add_const(json!(name));
                self.ctx.emit(oc::LOAD_MEMBER, json!(idx));
                Ok(ByrefCap::Member { obj_tmp, field: name.clone() })
            }
            _ => Err("BYREF-Parameter braucht eine zuweisbare Variable \
                      (Identifier, Member oder Index-Access)".into()),
        }
    }

    /// Schreibt nach CALL_USER die finalen BYREF-Param-Werte in die erfassten
    /// lvalues zurueck. Stack-Layout direkt nach dem Call:
    /// `[.., bv0, bv1, .., bv{m-1}, result]` (result oben). Wir stashen result,
    /// schreiben die Werte in UMGEKEHRTER Reihenfolge zurueck (bv{m-1} liegt
    /// oben) und legen result wieder oben ab. No-Op, wenn `caps` leer ist.
    fn emit_byref_writeback(&mut self, caps: &[ByrefCap]) {
        if caps.is_empty() { return; }
        let res_tmp = self.ctx.reserve_temp("__byref_ret");
        self.ctx.emit(oc::STORE_LOCAL, json!(res_tmp));   // result -> Temp
        for cap in caps.iter().rev() {
            self.emit_one_byref_store(cap);
        }
        self.ctx.emit(oc::LOAD_LOCAL, json!(res_tmp));    // result wieder oben
    }

    /// Schreibt den Wert oben auf dem Stack in das (vorab erfasste) lvalue.
    fn emit_one_byref_store(&mut self, cap: &ByrefCap) {
        match cap {
            ByrefCap::Var(name) => self.store_var(name),
            ByrefCap::Index { arr_tmp, ix_tmps } => {
                let vtmp = self.fresh_byref_temp();
                self.ctx.emit(oc::STORE_LOCAL, json!(vtmp));
                self.ctx.emit(oc::LOAD_LOCAL, json!(*arr_tmp));
                for t in ix_tmps { self.ctx.emit(oc::LOAD_LOCAL, json!(*t)); }
                self.ctx.emit(oc::LOAD_LOCAL, json!(vtmp));
                self.ctx.emit(oc::STORE_INDEX, json!(ix_tmps.len()));
            }
            ByrefCap::Member { obj_tmp, field } => {
                let vtmp = self.fresh_byref_temp();
                self.ctx.emit(oc::STORE_LOCAL, json!(vtmp));
                self.ctx.emit(oc::LOAD_LOCAL, json!(*obj_tmp));
                self.ctx.emit(oc::LOAD_LOCAL, json!(vtmp));
                let idx = self.ctx.add_const(json!(field));
                self.ctx.emit(oc::STORE_MEMBER, json!(idx));
            }
        }
    }

    // ---------------------------------------------------- 3e: Kontrollfluss
    /// SELECT CASE -- Subject bleibt auf dem Stack, pro Match per DUP geklont.
    /// Optionaler Guard (`WHERE`) springt bei FALSE zum naechsten Case.
    fn stmt_select(&mut self, subject: &Node,
                   cases: &[(Vec<CaseMatch>, Option<Node>, Vec<Node>)],
                   else_block: &[Node]) -> CR {
        self.expr(subject)?;                  // Stack: [subj]
        for (matches, _, _) in cases {
            for m in matches {
                if m.kind == "value" {
                    if let Some(CaseVal::Expr(w)) = m.values.first() { self.feste_werte_pruefen(subject, w); }
                }
            }
        }
        let mut end_jumps: Vec<usize> = vec![];
        for (matches, guard, block) in cases {
            let mut block_jumps: Vec<usize> = vec![];
            for m in matches { self.emit_case_match(m, &mut block_jumps)?; }
            let skip_jump = self.ctx.emit(oc::JUMP, Value::Null);
            let block_start = self.ctx.here();
            for ip in block_jumps { self.ctx.patch(ip, block_start); }
            let mut guard_skip: Option<usize> = None;
            if let Some(g) = guard {
                self.expr(g)?;                // Stack: [subj, guard_val]
                guard_skip = Some(self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null));
            }
            self.ctx.emit(oc::POP, Value::Null);   // Stack: []
            for st in block { self.stmt(st)?; }
            end_jumps.push(self.ctx.emit(oc::JUMP, Value::Null));
            let next_case = self.ctx.here();
            self.ctx.patch(skip_jump, next_case);
            if let Some(gs) = guard_skip { self.ctx.patch(gs, next_case); }
        }
        self.ctx.emit(oc::POP, Value::Null);       // kein Match -> subj poppen
        for st in else_block { self.stmt(st)?; }
        let end = self.ctx.here();
        for ip in end_jumps { self.ctx.patch(ip, end); }
        Ok(())
    }

    /// Ein CASE-Match. Stack vor/nach: [subj]. Bei Treffer wird ein
    /// JUMP_IF_TRUE-IP fuer den spaeteren Sprung zum block_start gesammelt.
    fn emit_case_match(&mut self, m: &CaseMatch, block_jumps: &mut Vec<usize>) -> CR {
        match m.kind.as_str() {
            "value" => {
                self.ctx.emit(oc::DUP, Value::Null);
                self.case_expr(&m.values[0])?;
                self.ctx.emit(oc::EQ, Value::Null);
                block_jumps.push(self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null));
            }
            "range" => {
                self.ctx.emit(oc::DUP, Value::Null);
                self.case_expr(&m.values[0])?;     // lo
                self.ctx.emit(oc::GEQ, Value::Null);
                let skip_to_next = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
                self.ctx.emit(oc::DUP, Value::Null);
                self.case_expr(&m.values[1])?;     // hi
                self.ctx.emit(oc::LEQ, Value::Null);
                block_jumps.push(self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null));
                let t = self.ctx.here();
                self.ctx.patch(skip_to_next, t);
            }
            "is" => {
                let op = match &m.values[0] {
                    CaseVal::Op(s) => s.clone(),
                    _ => return Err("CASE IS: Operator-String erwartet".into()),
                };
                let code = match op.as_str() {
                    "=" => oc::EQ, "<>" => oc::NEQ, "<" => oc::LT, ">" => oc::GT,
                    "<=" => oc::LEQ, ">=" => oc::GEQ,
                    _ => return Err(format!("CASE IS: unbekannter Operator '{}'", op)),
                };
                self.ctx.emit(oc::DUP, Value::Null);
                self.case_expr(&m.values[1])?;
                self.ctx.emit(code, Value::Null);
                block_jumps.push(self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null));
            }
            other => return Err(format!("Interner Fehler: CASE-Match-Typ '{}'", other)),
        }
        Ok(())
    }

    fn case_expr(&mut self, v: &CaseVal) -> CR {
        match v {
            CaseVal::Expr(n) => self.expr(n),
            CaseVal::Op(_) => Err("CASE: unerwarteter Operator-Wert".into()),
        }
    }

    /// FOR EACH var IN iterable -- Desugar zu einem Index-Loop ueber
    /// __comp_iter(iterable) (TUPLE), wie compiler._stmt_ForEach.
    fn stmt_foreach(&mut self, var: &str, var2: Option<&str>, iterable: &Node, body: &[Node]) -> CR {
        // Ein Feld von Structs ist EIN Puffer -- FOR EACH liefe ueber seine
        // Bytes. Mit Index geht es.
        if let Some(o) = self.struct_ort(iterable) {
            let o = o?;
            if !o.ganz && (o.anzahl == STRUCT_DYN && o.dyn_.is_empty() || o.anzahl > 0 && o.anzahl != STRUCT_DYN) {
                return self.foreach_struct(var, var2, o, body);
            }
        }
        // Typ-Hinweise fuer den Editor (CODE_TYPES$): eine FOR-EACH-Variable
        // hat keinen geschriebenen Typ -- was sie haelt, sagt der Behaelter.
        if TYP_HINWEISE.with(|h| h.borrow().is_some()) {
            let beh = self.typ_von(iterable);
            let (t1, t2) = match (&beh, var2.is_some()) {
                (Typ::Feld(t), false) => ((**t).clone(), Typ::Unbekannt),
                (Typ::Map(_), false) => (Typ::Str, Typ::Unbekannt),
                (Typ::Map(t), true) => (Typ::Str, (**t).clone()),
                (Typ::Str, false) => (Typ::Str, Typ::Unbekannt),
                _ => (Typ::Unbekannt, Typ::Unbekannt),
            };
            let zeile = self.ctx.cur_line;
            TYP_HINWEISE.with(|h| {
                if let Some(l) = h.borrow_mut().as_mut() {
                    if t1 != Typ::Unbekannt { l.push((zeile, var.to_string(), t1.to_string())); }
                    if let Some(v2) = var2 {
                        if t2 != Typ::Unbekannt { l.push((zeile, v2.to_string(), t2.to_string())); }
                    }
                }
            });
        }
        for name in [Some(var), var2].into_iter().flatten() {
            if self.ctx.is_main {
                if !self.ctx.local_slots.contains_key(name) {
                    let name_idx = self.ctx.add_const(json!(name));
                    let type_idx = self.ctx.add_const(json!("any"));
                    let default_idx = self.ctx.add_const(Value::Null);
                    if let Some(&g) = self.global_slots.get(name) {
                        self.ctx.emit(oc::DECLARE_GLOBAL_SLOT,
                                      json!([g as i64, name_idx, type_idx, default_idx]));
                    } else {
                        self.ctx.emit(oc::DECLARE_NAME, json!([name_idx, type_idx, default_idx]));
                    }
                }
                self.merke_deklariert(name);
            } else if !self.ctx.local_slots.contains_key(name) {
                self.ctx.declare_local(name, "any");
            }
        }
        let it_slot = self.ctx.alloc_temp("tuple");
        self.expr(iterable)?;
        // Paar-Form: eine MAP liefert hier ihre (Schluessel, Wert)-Paare
        // statt der blossen Schluessel; alles andere geht unveraendert durch.
        if var2.is_some() { self.ctx.emit(oc::CALL_BUILTIN, json!(["__paare", 1])); }
        self.ctx.emit(oc::CALL_BUILTIN, json!(["__comp_iter", 1]));
        self.ctx.emit(oc::STORE_LOCAL, json!(it_slot));
        let idx_slot = self.ctx.alloc_temp("integer");
        let z = self.ctx.add_const(json!(0));
        self.ctx.emit(oc::LOAD_CONST, json!(z));
        self.ctx.emit(oc::STORE_LOCAL, json!(idx_slot));
        let len_slot = self.ctx.alloc_temp("integer");
        self.ctx.emit(oc::LOAD_LOCAL, json!(it_slot));
        self.ctx.emit(oc::CALL_BUILTIN, json!(["len", 1]));
        self.ctx.emit(oc::STORE_LOCAL, json!(len_slot));
        let loop_start = self.ctx.here();
        self.break_continue_enter();
        self.ctx.emit(oc::LOAD_LOCAL, json!(idx_slot));
        self.ctx.emit(oc::LOAD_LOCAL, json!(len_slot));
        self.ctx.emit(oc::GEQ, Value::Null);
        let exit_jump = self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null);
        self.ctx.emit(oc::LOAD_LOCAL, json!(it_slot));
        self.ctx.emit(oc::LOAD_LOCAL, json!(idx_slot));
        self.ctx.emit(oc::LOAD_INDEX, json!(1));
        match var2 {
            None => self.store_var(var),
            Some(zweite) => {
                // Das Element ist ein 2-Tupel. Ueber einen Zwischenplatz,
                // damit der Behaelter-Zugriff nicht zweimal laeuft.
                let paar = self.ctx.alloc_temp("tuple");
                self.ctx.emit(oc::STORE_LOCAL, json!(paar));
                let i0 = self.ctx.add_const(json!(0));
                let i1 = self.ctx.add_const(json!(1));
                self.ctx.emit(oc::LOAD_LOCAL, json!(paar));
                self.ctx.emit(oc::LOAD_CONST, json!(i0));
                self.ctx.emit(oc::LOAD_INDEX, json!(1));
                self.store_var(var);
                self.ctx.emit(oc::LOAD_LOCAL, json!(paar));
                self.ctx.emit(oc::LOAD_CONST, json!(i1));
                self.ctx.emit(oc::LOAD_INDEX, json!(1));
                self.store_var(zweite);
            }
        }
        for st in body { self.stmt(st)?; }
        let inc_target = self.ctx.here();
        let cont = self.ctx.continue_patches.pop().unwrap().0;
        for ip in cont { self.ctx.patch(ip, inc_target); }
        self.ctx.emit(oc::LOAD_LOCAL, json!(idx_slot));
        let one = self.ctx.add_const(json!(1));
        self.ctx.emit(oc::LOAD_CONST, json!(one));
        self.ctx.emit(oc::ADD, Value::Null);
        self.ctx.emit(oc::STORE_LOCAL, json!(idx_slot));
        self.ctx.emit(oc::JUMP, json!(loop_start));
        let end = self.ctx.here();
        self.ctx.patch(exit_jump, end);
        let brk = self.ctx.break_patches.pop().unwrap().0;
        for ip in brk { self.ctx.patch(ip, end); }
        Ok(())
    }

    /// FOR EACH ueber ein Feld von Structs (`pts`, `k.ecken`) oder ein Feld
    /// von Elementen im Struct (`st.werte`): die Laufvariable bekommt je
    /// Runde eine KOPIE des Elements -- ein Stueck eines Puffers kann kein
    /// eigener sein. Ein Feld der Kopie zu schreiben ist darum eine Meldung.
    fn foreach_struct(&mut self, var: &str, var2: Option<&str>, o: StructOrt, body: &[Node]) -> CR {
        if var2.is_some() {
            return Err(format!("FOR EACH {}, ... geht nicht ueber {} -- mit Index: FOR i = 0 TO LEN({}) - 1", var, o.wo, o.wo));
        }
        if !o.innen.is_empty() {
            return Err(format!("FOR EACH geht nur ueber ein Feld mit einer Dimension -- {} hat {}: FOR i = 0 TO LEN({}) - 1 : FOR j = ...",
                               o.wo, 1 + o.innen.len(), o.wo));
        }
        let dyn_feld = o.anzahl == STRUCT_DYN;
        // Das Element: bei einem Feld von Structs der Struct, sonst das, was
        // im Feld des Structs steht.
        let (art, groesse, zeichen) = if dyn_feld { ('#', o.groesse, o.groesse) }
            else { (o.art, o.groesse, if o.art == '#' { o.groesse } else { o.zeichen as usize }) };
        let el_art = if dyn_feld { "#".to_string() } else { Self::struct_art(&o) };
        let kopie = art == '#';
        // Die Laufvariable: bei Structs vom Typ des Structs, damit `p.x` geht.
        if kopie {
            let schon = self.angesagter_typ(var);
            let liegt = self.ctx.local_slots.contains_key(var)
                || (self.ctx.is_main && self.global_types.contains_key(&var.to_lowercase()));
            match schon {
                Some(t) if t == o.unter => {}
                Some(t) => return Err(format!("FOR EACH {}: {} ist schon als {} angelegt -- fuer die Elemente von {} eine Variable vom Typ {} nehmen",
                                              var, var, t.to_uppercase(), o.wo, self.lagen[&o.unter].name)),
                None if liegt && !self.ctx.is_main => return Err(format!("FOR EACH {}: {} ist schon ohne Typ angelegt -- fuer die Elemente von {} eine eigene Variable nehmen",
                                              var, var, o.wo)),
                None => {
                    if self.ctx.is_main {
                        self.global_types.insert(var.to_lowercase(), o.unter.clone());
                        self.merke_deklariert(var);
                    }
                    let unter = o.unter.clone();
                    self.struct_variable(var, &unter)?;
                }
            }
        } else if self.ctx.is_main {
            if !self.ctx.local_slots.contains_key(var) {
                let name_idx = self.ctx.add_const(json!(var));
                let type_idx = self.ctx.add_const(json!("any"));
                let default_idx = self.ctx.add_const(Value::Null);
                if let Some(&g) = self.global_slots.get(var) {
                    self.ctx.emit(oc::DECLARE_GLOBAL_SLOT, json!([g as i64, name_idx, type_idx, default_idx]));
                } else {
                    self.ctx.emit(oc::DECLARE_NAME, json!([name_idx, type_idx, default_idx]));
                }
            }
            self.merke_deklariert(var);
        } else if !self.ctx.local_slots.contains_key(var) {
            self.ctx.declare_local(var, "any");
        }
        // Puffer und Anfang einmal, die Zahl der Elemente einmal.
        let puffer = self.ctx.alloc_temp("any");
        self.struct_basis_laden(&o)?;
        self.ctx.emit(oc::STORE_LOCAL, json!(puffer));
        let anfang = self.ctx.alloc_temp("integer");
        self.struct_stelle(&o)?;
        self.ctx.emit(oc::STORE_LOCAL, json!(anfang));
        let len_slot = self.ctx.alloc_temp("integer");
        if dyn_feld {
            self.ctx.emit(oc::LOAD_LOCAL, json!(puffer));
            let g = self.ctx.add_const(json!(groesse));
            self.ctx.emit(oc::LOAD_CONST, json!(g));
            self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_anzahl", 2]));
        } else {
            let n = self.ctx.add_const(json!(o.anzahl));
            self.ctx.emit(oc::LOAD_CONST, json!(n));
        }
        self.ctx.emit(oc::STORE_LOCAL, json!(len_slot));
        let idx_slot = self.ctx.alloc_temp("integer");
        let z = self.ctx.add_const(json!(0));
        self.ctx.emit(oc::LOAD_CONST, json!(z));
        self.ctx.emit(oc::STORE_LOCAL, json!(idx_slot));
        let loop_start = self.ctx.here();
        self.break_continue_enter();
        self.ctx.emit(oc::LOAD_LOCAL, json!(idx_slot));
        self.ctx.emit(oc::LOAD_LOCAL, json!(len_slot));
        self.ctx.emit(oc::GEQ, Value::Null);
        let exit_jump = self.ctx.emit(oc::JUMP_IF_TRUE, Value::Null);
        // __struct_get(puffer, wo$, anfang + i * groesse, art$, zeichen)
        self.ctx.emit(oc::LOAD_LOCAL, json!(puffer));
        let w = self.ctx.add_const(json!(format!("{}[]", o.wo)));
        self.ctx.emit(oc::LOAD_CONST, json!(w));
        self.ctx.emit(oc::LOAD_LOCAL, json!(anfang));
        self.ctx.emit(oc::LOAD_LOCAL, json!(idx_slot));
        let g = self.ctx.add_const(json!(groesse));
        self.ctx.emit(oc::LOAD_CONST, json!(g));
        self.ctx.emit(oc::MUL, Value::Null);
        self.ctx.emit(oc::ADD, Value::Null);
        let a = self.ctx.add_const(json!(el_art));
        self.ctx.emit(oc::LOAD_CONST, json!(a));
        let zc = self.ctx.add_const(json!(zeichen));
        self.ctx.emit(oc::LOAD_CONST, json!(zc));
        self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_get", 5]));
        self.store_var(var);
        if kopie { self.foreach_kopien.push(var.to_lowercase()); }
        let mut erg = Ok(());
        for st in body {
            erg = self.stmt(st);
            if erg.is_err() { break; }
        }
        if kopie { self.foreach_kopien.pop(); }
        erg?;
        let inc_target = self.ctx.here();
        let cont = self.ctx.continue_patches.pop().unwrap().0;
        for ip in cont { self.ctx.patch(ip, inc_target); }
        self.ctx.emit(oc::LOAD_LOCAL, json!(idx_slot));
        let one = self.ctx.add_const(json!(1));
        self.ctx.emit(oc::LOAD_CONST, json!(one));
        self.ctx.emit(oc::ADD, Value::Null);
        self.ctx.emit(oc::STORE_LOCAL, json!(idx_slot));
        self.ctx.emit(oc::JUMP, json!(loop_start));
        let end = self.ctx.here();
        self.ctx.patch(exit_jump, end);
        let brk = self.ctx.break_patches.pop().unwrap().0;
        for ip in brk { self.ctx.patch(ip, end); }
        Ok(())
    }

    /// REPEAT body UNTIL cond -- Post-Test-Loop (laeuft mind. einmal).
    fn stmt_repeat(&mut self, body: &[Node], condition: &Node) -> CR {
        let loop_start = self.ctx.here();
        self.break_continue_enter();
        for st in body { self.stmt(st)?; }
        let cond_pos = self.ctx.here();
        let cont = self.ctx.continue_patches.pop().unwrap().0;
        for ip in cont { self.ctx.patch(ip, cond_pos); }
        self.expr(condition)?;
        self.ctx.emit(oc::JUMP_IF_FALSE, json!(loop_start));   // TRUE = abbrechen
        let end = self.ctx.here();
        let brk = self.ctx.break_patches.pop().unwrap().0;
        for ip in brk { self.ctx.patch(ip, end); }
        Ok(())
    }

    /// TRY body CATCH [e] catch_block END TRY.
    /// TRY / CATCH / FINALLY.
    ///
    /// Erzeugtes Muster (FINALLY steht ZWEIMAL im Code -- einmal fuer den
    /// normalen Weg, einmal fuer den Fehler-Weg). Das ist Absicht: die
    /// Alternative waere ein Ruecksprung-Mechanismus, und der kostet zur
    /// LAUFZEIT etwas, waehrend die Verdopplung nur Platz kostet -- und zwar
    /// nur fuer den FINALLY-Block selbst.
    ///
    /// ```text
    ///     TRY_BEGIN -> Ferr        ; faengt alles, was aus Rumpf UND CATCH faellt
    ///     TRY_BEGIN -> C           ; nur wenn es ein CATCH gibt
    ///     <rumpf>
    ///     TRY_END                  ; CATCH-Handler weg
    ///     JUMP -> Fnorm
    /// C:  <catch>                  ; Fehlerwert liegt auf dem Stack
    /// Fnorm:
    ///     TRY_END                  ; FINALLY-Handler weg
    ///     <finally>
    ///     JUMP -> Ende
    /// Ferr:                        ; hierher wirft der Abwickler, Fehler auf dem Stack
    ///     <finally>
    ///     FIN_END                  ; und weiter damit nach aussen
    /// Ende:
    /// ```
    ///
    /// Der Fehler-Zweig braucht keinen eigenen Handler-Typ: der Abwickler in
    /// `vm.rs` tut fuer CATCH und FINALLY dasselbe (Stack zurechtstutzen,
    /// Fehlerwert auflegen, springen) -- nur der Code am Sprungziel ist ein
    /// anderer.
    fn stmt_try(&mut self, body: &[Node], catch_var: &str, catch_block: &[Node],
                has_catch: bool, finally_block: &[Node]) -> CR {
        self.ctx.try_gesamt += 1;
        let r = self.stmt_try_teile(body, catch_var, catch_block, has_catch, finally_block);
        self.ctx.try_gesamt -= 1;
        r
    }

    fn stmt_try_teile(&mut self, body: &[Node], catch_var: &str, catch_block: &[Node],
                      has_catch: bool, finally_block: &[Node]) -> CR {
        let try_zeile = self.ctx.cur_line;
        let hat_finally = !finally_block.is_empty();
        // Ganz ohne CATCH und FINALLY verschwindet jeder Fehler spurlos (das
        // bleibt so, siehe unten) -- aber gewollt ist das selten; ein leeres
        // `CATCH` sagt es ausdruecklich (Buch "Kleine Wunder", Kapitel 23).
        if !has_catch && !hat_finally {
            self.warnings.push((try_zeile,
                "TRY ohne CATCH und ohne FINALLY verschluckt jeden Fehler still -- danach weiss niemand, dass einer da war. \
                 Mit CATCH e den Fehler ansehen (oder ausdruecklich schlucken: ein leeres CATCH); \
                 FINALLY raeumt nur auf und reicht ihn weiter".to_string()));
        }
        let fin_jmp = if hat_finally { Some(self.ctx.emit(oc::TRY_BEGIN, Value::Null)) } else { None };
        // Ohne CATCH gibt es keinen zweiten Handler. Ausnahme: das alte
        // `TRY ... END TRY` ganz ohne beides schluckt Fehler -- das war schon
        // immer so und bleibt so, sonst braeche bestehender Code.
        let braucht_catch_handler = has_catch || !hat_finally;
        let catch_jmp = if braucht_catch_handler { Some(self.ctx.emit(oc::TRY_BEGIN, Value::Null)) } else { None };

        self.ctx.try_stack.push(TryRahmen {
            handler: (hat_finally as usize) + (braucht_catch_handler as usize),
            finally_block: finally_block.to_vec(),
        });
        for st in body { self.stmt(st)?; }
        self.ctx.try_stack.pop();

        if braucht_catch_handler { self.ctx.emit(oc::TRY_END, Value::Null); }
        let end_jmp = self.ctx.emit(oc::JUMP, Value::Null);

        if let Some(cj) = catch_jmp {
            // Catch-Zweig: der (String-)Fehlerwert liegt oben auf dem Stack.
            let ct = self.ctx.here();
            self.ctx.patch(cj, ct);
            if !catch_var.is_empty() {
                // Die CATCH-Variable ist ein Text. Ein DIM desselben Namens
                // weiter unten meint dieselbe Variable -- mit anderem Typ ist
                // das derselbe Fehler wie bei zwei DIM (2026-10-17, Glutfaden
                // Stufe 11: `DIM e AS Eintrag` nach `CATCH e` meldete nur
                // "'e' ist als STRING angesagt", ohne zu sagen, wo).
                let klein = catch_var.to_lowercase();
                if !self.ctx.dim_types.contains_key(&klein) {
                    // Die Zeile des CATCH steht nicht im Baum: die Zeile ueber
                    // der ersten Anweisung des Zweigs, sonst die des TRY.
                    let zeile = match catch_block.first() {
                        Some(Node::Stmt { line, .. }) if *line > 1 => *line - 1,
                        _ => try_zeile,
                    };
                    self.ctx.dim_types.insert(klein, ("string".to_string(), zeile));
                }
                if self.ctx.is_main {
                    if !self.ctx.local_slots.contains_key(catch_var) {
                        let name_idx = self.ctx.add_const(json!(catch_var));
                        let type_idx = self.ctx.add_const(json!("string"));
                        let default_idx = self.ctx.add_const(json!(""));
                        // Hat der Name einen globalen Platz (ein DIM desselben
                        // Namens irgendwo im Hauptprogramm), muss der Platz
                        // HIER angelegt werden wie bei FOR -- sonst schrieb der
                        // CATCH in einen Platz, den erst das spaetere DIM
                        // einhaengt, und brach mit "globale Variable noch nicht
                        // gesetzt" ab (in der Zeile des Fehlers, nicht des CATCH).
                        if let Some(&slot) = self.global_slots.get(catch_var) {
                            self.ctx.emit(oc::DECLARE_GLOBAL_SLOT,
                                          json!([slot as i64, name_idx, type_idx, default_idx]));
                        } else {
                            self.ctx.emit(oc::DECLARE_NAME, json!([name_idx, type_idx, default_idx]));
                        }
                    }
                    self.merke_deklariert(catch_var);
                } else if !self.ctx.local_slots.contains_key(catch_var) {
                    self.ctx.declare_local(catch_var, "string");
                }
                self.store_var(catch_var);
            } else {
                self.ctx.emit(oc::POP, Value::Null);
            }
            for st in catch_block { self.stmt(st)?; }
        }

        // Fnorm -- hier laeuft alles zusammen, was OHNE Fehler hierher kam.
        let fnorm = self.ctx.here();
        self.ctx.patch(end_jmp, fnorm);
        if let Some(fj) = fin_jmp {
            self.ctx.emit(oc::TRY_END, Value::Null);        // FINALLY-Handler weg
            for st in finally_block { self.stmt(st)?; }
            let ueber_ferr = self.ctx.emit(oc::JUMP, Value::Null);
            let ferr = self.ctx.here();
            self.ctx.patch(fj, ferr);
            for st in finally_block { self.stmt(st)?; }
            self.ctx.emit(oc::FIN_END, Value::Null);
            let ende = self.ctx.here();
            self.ctx.patch(ueber_ferr, ende);
        }
        Ok(())
    }

    /// Vor einem vorzeitigen Verlassen (`RETURN`/`BREAK`/`CONTINUE`) alle
    /// TRY-Bloecke bis `bis_tiefe` abraeumen -- von innen nach aussen: erst
    /// die Handler entfernen, dann den FINALLY-Block ausfuehren.
    ///
    /// Die Reihenfolge ist wichtig: waere der FINALLY-Block noch von seinem
    /// eigenen Handler geschuetzt, liefe ein Fehler DARIN im Kreis.
    fn try_abraeumen(&mut self, bis_tiefe: usize) -> CR {
        let mut i = self.ctx.try_stack.len();
        while i > bis_tiefe {
            i -= 1;
            // Der Block muss herauskopiert werden -- `self.stmt` leiht `self`
            // veraenderlich aus, und dann liegt `try_stack` nicht mehr frei.
            let (handler, fin) = {
                let r = &self.ctx.try_stack[i];
                (r.handler, r.finally_block.clone())
            };
            for _ in 0..handler { self.ctx.emit(oc::TRY_END, Value::Null); }
            for st in &fin { self.stmt(st)?; }
        }
        Ok(())
    }

    /// WITH expr / body / END WITH -- Ziel in anonymen Slot, `.member` im
    /// Body wurde vom Parser zu `<var_name>.member` desugart.
    fn stmt_with(&mut self, var_name: &str, target: &Node, body: &[Node]) -> CR {
        // Ist das Ziel ein STRUCT ... LAYOUT C, traegt die Hilfsvariable
        // seinen Typ -- sonst kennt `.feld` die Lage nicht.
        let typ = match target {
            Node::Identifier(n) => self.angesagter_typ(n).filter(|t| self.lagen.contains_key(t)),
            _ => None,
        };
        let slot = self.ctx.alloc_anon_slot(typ.as_deref().unwrap_or("any"));
        self.expr(target)?;
        self.ctx.emit(oc::STORE_LOCAL, json!(slot));
        self.ctx.local_slots.insert(var_name.to_string(), slot);
        let r = (|| -> CR { for st in body { self.stmt(st)?; } Ok(()) })();
        self.ctx.local_slots.remove(var_name);
        r
    }

    /// (t1, ..., tn) = expr -- UNPACK_TUPLE + Store je Ziel.
    fn stmt_tuple_assign(&mut self, targets: &[Node], value: &Node) -> CR {
        self.expr(value)?;
        self.ctx.emit(oc::UNPACK_TUPLE, json!(targets.len()));
        for tgt in targets {
            match tgt {
                Node::Identifier(name) => { self.pruefe_konst_ziel(name)?; self.store_var(name) }
                Node::MemberAccess { target, name } => {
                    let tmp = self.ctx.alloc_anon_slot("any");
                    self.ctx.emit(oc::STORE_LOCAL, json!(tmp));
                    self.expr(target)?;
                    self.ctx.emit(oc::LOAD_LOCAL, json!(tmp));
                    let idx = self.ctx.add_const(json!(name));
                    self.ctx.emit(oc::STORE_MEMBER, json!(idx));
                }
                Node::IndexAccess { target, indices } => {
                    let tmp = self.ctx.alloc_anon_slot("any");
                    self.ctx.emit(oc::STORE_LOCAL, json!(tmp));
                    self.expr(target)?;
                    for ix in indices { self.expr(ix)?; }
                    self.ctx.emit(oc::LOAD_LOCAL, json!(tmp));
                    self.ctx.emit(oc::STORE_INDEX, json!(indices.len()));
                }
                _ => return Err("Ungueltiges Tupel-Assignment-Ziel".into()),
            }
        }
        Ok(())
    }

    /// List-Comprehension: Marker + Index-Loop + BUILD_TUPLE_DYN.
    fn expr_listcomp(&mut self, var: &str, iterable: &Node,
                     filter: &Option<Box<Node>>, transform: &Node) -> CR {
        let m = self.ctx.add_const(json!({ "comp": true }));
        self.ctx.emit(oc::LOAD_CONST, json!(m));
        let iter_slot = self.ctx.alloc_anon_slot("any");
        self.expr(iterable)?;
        self.ctx.emit(oc::CALL_BUILTIN, json!(["__comp_iter", 1]));
        self.ctx.emit(oc::STORE_LOCAL, json!(iter_slot));
        self.ctx.emit(oc::LOAD_LOCAL, json!(iter_slot));
        self.ctx.emit(oc::CALL_BUILTIN, json!(["len", 1]));
        let len_slot = self.ctx.alloc_anon_slot("integer");
        self.ctx.emit(oc::STORE_LOCAL, json!(len_slot));
        let cnt_slot = self.ctx.alloc_anon_slot("integer");
        let z = self.ctx.add_const(json!(0));
        self.ctx.emit(oc::LOAD_CONST, json!(z));
        self.ctx.emit(oc::STORE_LOCAL, json!(cnt_slot));
        let prev = self.ctx.local_slots.get(var).copied();
        let var_slot = self.ctx.alloc_anon_slot("any");
        self.ctx.local_slots.insert(var.to_string(), var_slot);
        let r = (|| -> CR {
            let loop_start = self.ctx.here();
            self.ctx.emit(oc::LOAD_LOCAL, json!(cnt_slot));
            self.ctx.emit(oc::LOAD_LOCAL, json!(len_slot));
            self.ctx.emit(oc::LT, Value::Null);
            let cond_jump = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
            self.ctx.emit(oc::LOAD_LOCAL, json!(iter_slot));
            self.ctx.emit(oc::LOAD_LOCAL, json!(cnt_slot));
            self.ctx.emit(oc::LOAD_INDEX, json!(1));
            self.ctx.emit(oc::STORE_LOCAL, json!(var_slot));
            let mut skip_jump: Option<usize> = None;
            if let Some(f) = filter {
                self.expr(f)?;
                skip_jump = Some(self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null));
            }
            self.expr(transform)?;
            if let Some(sj) = skip_jump { let t = self.ctx.here(); self.ctx.patch(sj, t); }
            self.ctx.emit(oc::LOAD_LOCAL, json!(cnt_slot));
            let one = self.ctx.add_const(json!(1));
            self.ctx.emit(oc::LOAD_CONST, json!(one));
            self.ctx.emit(oc::ADD, Value::Null);
            self.ctx.emit(oc::STORE_LOCAL, json!(cnt_slot));
            self.ctx.emit(oc::JUMP, json!(loop_start));
            let end_pos = self.ctx.here();
            self.ctx.patch(cond_jump, end_pos);
            self.ctx.emit(oc::BUILD_TUPLE_DYN, Value::Null);
            Ok(())
        })();
        match prev {
            Some(p) => { self.ctx.local_slots.insert(var.to_string(), p); }
            None => { self.ctx.local_slots.remove(var); }
        }
        r
    }

    /// Dict-Comprehension: pro Iteration ein 2-Tupel (key, value); am Ende
    /// __dict_from_pairs.
    fn expr_dictcomp(&mut self, var: &str, iterable: &Node,
                     filter: &Option<Box<Node>>, key: &Node, value: &Node) -> CR {
        let m = self.ctx.add_const(json!({ "comp": true }));
        self.ctx.emit(oc::LOAD_CONST, json!(m));
        let iter_slot = self.ctx.alloc_anon_slot("any");
        self.expr(iterable)?;
        self.ctx.emit(oc::CALL_BUILTIN, json!(["__comp_iter", 1]));
        self.ctx.emit(oc::STORE_LOCAL, json!(iter_slot));
        self.ctx.emit(oc::LOAD_LOCAL, json!(iter_slot));
        self.ctx.emit(oc::CALL_BUILTIN, json!(["len", 1]));
        let len_slot = self.ctx.alloc_anon_slot("integer");
        self.ctx.emit(oc::STORE_LOCAL, json!(len_slot));
        let cnt_slot = self.ctx.alloc_anon_slot("integer");
        let z = self.ctx.add_const(json!(0));
        self.ctx.emit(oc::LOAD_CONST, json!(z));
        self.ctx.emit(oc::STORE_LOCAL, json!(cnt_slot));
        let prev = self.ctx.local_slots.get(var).copied();
        let var_slot = self.ctx.alloc_anon_slot("any");
        self.ctx.local_slots.insert(var.to_string(), var_slot);
        let r = (|| -> CR {
            let loop_start = self.ctx.here();
            self.ctx.emit(oc::LOAD_LOCAL, json!(cnt_slot));
            self.ctx.emit(oc::LOAD_LOCAL, json!(len_slot));
            self.ctx.emit(oc::LT, Value::Null);
            let cond_jump = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
            self.ctx.emit(oc::LOAD_LOCAL, json!(iter_slot));
            self.ctx.emit(oc::LOAD_LOCAL, json!(cnt_slot));
            self.ctx.emit(oc::LOAD_INDEX, json!(1));
            self.ctx.emit(oc::STORE_LOCAL, json!(var_slot));
            let mut skip_jump: Option<usize> = None;
            if let Some(f) = filter {
                self.expr(f)?;
                skip_jump = Some(self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null));
            }
            self.expr(key)?;
            self.expr(value)?;
            self.ctx.emit(oc::BUILD_TUPLE, json!(2));
            if let Some(sj) = skip_jump { let t = self.ctx.here(); self.ctx.patch(sj, t); }
            self.ctx.emit(oc::LOAD_LOCAL, json!(cnt_slot));
            let one = self.ctx.add_const(json!(1));
            self.ctx.emit(oc::LOAD_CONST, json!(one));
            self.ctx.emit(oc::ADD, Value::Null);
            self.ctx.emit(oc::STORE_LOCAL, json!(cnt_slot));
            self.ctx.emit(oc::JUMP, json!(loop_start));
            let end_pos = self.ctx.here();
            self.ctx.patch(cond_jump, end_pos);
            self.ctx.emit(oc::BUILD_TUPLE_DYN, Value::Null);
            self.ctx.emit(oc::CALL_BUILTIN, json!(["__dict_from_pairs", 1]));
            Ok(())
        })();
        match prev {
            Some(p) => { self.ctx.local_slots.insert(var.to_string(), p); }
            None => { self.ctx.local_slots.remove(var); }
        }
        r
    }

    /// Hauptprogramm, Funktionen und Klassen als fertige Teile, dazu die Namen
    /// der globalen Plaetze -- die gemeinsame Grundlage von `finish` (JSON)
    /// und `finish_direkt` (Programm fuer die VM).
    #[allow(clippy::type_complexity)]
    fn teile(self) -> (FuncTeile, Vec<(String, FuncTeile)>, Vec<(String, ClassInfo)>, usize, Vec<String>) {
        let n_globals = self.global_slots.len();
        // Name je globalem Platz, fuer Meldungen der VM (`Vm::global_ungesetzt`).
        let mut global_names = vec![String::new(); n_globals];
        for (name, &i) in &self.global_slots { global_names[i] = name.clone(); }
        let main = build_func(self.ctx, "__main__", true, true, 0, 0,
                              false, false, "", &[], &[], &[], &[]);
        let classes: Vec<(String, ClassInfo)> = self.classes.into_iter().collect();
        (main, self.compiled_fns, classes, n_globals, global_names)
    }

    fn finish(self, data: Vec<Value>) -> Value {
        // Die eigenen Module, die das Programm importiert: die .dhc nennt
        // sie, `model::load_program` laedt sie vor dem Lauf.
        let mut nachgeladen: Vec<String> = self.importierte_module.iter()
            .filter(|m| crate::nachgeladen::ist_modul(m)).cloned().collect();
        nachgeladen.sort();
        let (main, fns, classes, n_globals, global_names) = self.teile();
        let mut functions = Map::new();
        for (name, f) in fns {
            functions.insert(name, f.zu_json());
        }
        let mut klassen = Map::new();
        for (cname, ci) in classes {
            let fields: Vec<Value> = ci.fields.iter().map(|f| {
                let mut o = json!({
                    "name": f.name, "type_name": f.type_name, "array_dims": f.array_dims,
                    "struct_bytes": f.struct_bytes,
                });
                // Nur wenn es eine gibt -- so bleibt jedes .dhc ohne Untergrenze,
                // wie es war.
                if !f.array_unten.is_empty() { o["array_unten"] = json!(f.array_unten); }
                o
            }).collect();
            let mut props: Vec<String> = ci.property_set.iter().cloned().collect();
            props.sort();
            let mut methods = Map::new();
            for (mn, m) in ci.compiled { methods.insert(mn, m.zu_json()); }
            let mut k = json!({
                "name": ci.name, "parent_name": ci.parent_name, "is_struct": ci.is_struct,
                "fields": fields, "methods": Value::Object(methods), "properties": props,
            });
            if !ci.interfaces.is_empty() { k["interfaces"] = json!(ci.interfaces); }
            if ci.is_interface { k["is_interface"] = json!(true); }
            klassen.insert(cname, k);
        }
        let mut dhc = json!({
            "format": "dhc", "version": 1,
            // Die Fassung, die uebersetzt hat: Bytecode gehoert zu ihr
            // (docs/stabilitaet.md), `model::load_program` weist eine
            // fremde ab, statt sie still falsch laufen zu lassen.
            "dhrt": crate::paket::bau_kennung(),
            "n_globals": n_globals,
            "global_names": global_names,
            "main": main.zu_json(), "functions": Value::Object(functions),
            "classes": Value::Object(klassen), "data": data,
        });
        if !nachgeladen.is_empty() { dhc["nachgeladen"] = json!(nachgeladen); }
        dhc
    }

    /// Wie `finish`, aber gleich das Programm fuer die VM -- ohne das JSON
    /// erst zu bauen und dann wieder zu zerlegen.
    fn finish_direkt(self, data: Vec<Value>) -> crate::model::Program {
        let (main, fns, classes, n_globals, global_names) = self.teile();
        let functions: Vec<(String, crate::model::Func)> =
            fns.into_iter().map(|(n, f)| (n, f.zu_func())).collect();
        let mut klassen = rustc_hash::FxHashMap::default();
        for (cname, ci) in classes {
            let fields = ci.fields.iter().map(|f| crate::model::FieldDecl {
                name: f.name.clone(), type_name: f.type_name.clone(), array_dims: f.array_dims.clone(),
                array_unten: f.array_unten.clone(), struct_bytes: f.struct_bytes,
            }).collect();
            let methods = ci.compiled.into_iter().map(|(n, m)| (n, m.zu_func())).collect();
            klassen.insert(cname, crate::model::ClassInfo {
                name: ci.name, parent_name: ci.parent_name, is_struct: ci.is_struct,
                is_interface: ci.is_interface, interfaces: ci.interfaces,
                fields, methods,
                properties: ci.property_set.iter().cloned().collect(),
                props_kette: false, prop_get: Default::default(),
                prop_set: Default::default(), props_alle: Default::default(),
                layout: Default::default(), vorlage: Default::default(),
            });
        }
        let data = data.iter().map(crate::model::decode_value).collect();
        crate::model::programm_bauen(n_globals, global_names, main.zu_func(), functions, klassen, data)
    }

    // ---------------------------------------------------- User-Funktionen
    fn register_stub(&mut self, decl: &Node, zeile: u32) -> Result<(), String> {
        let (name, _, _, _, _) = fn_parts(decl);
        if self.fn_sigs.contains_key(name) {
            // WP I.4: BEIDE Stellen nennen. Wer zwei fremde Bibliotheken
            // einbindet, wusste vorher nicht einmal, welche der beiden den
            // Namen schon belegt.
            self.err_line = zeile;
            let erste = self.fn_lines.get(name).copied().unwrap_or(0);
            return Err(match erste {
                0 => format!("'{}' ist schon deklariert", name),
                z => format!("'{}' ist schon in {} deklariert -- eines von beiden umbenennen", name, self.wo(z)),
            });
        }
        let sig = make_sig(decl)?;
        self.fn_sigs.insert(name.to_string(), sig);
        self.fn_lines.insert(name.to_string(), zeile);
        self.leih_spuren.insert(name.to_string(), leih_spur(decl));
        Ok(())
    }

    /// Eine Variable fuer einen Struct oder ein Feld von Structs anlegen
    /// (global mit Platz bzw. Name, sonst lokal); belegt wird sie danach.
    fn struct_variable(&mut self, name: &str, typ: &str) -> CR {
        if self.ctx.is_main {
            let name_idx = self.ctx.add_const(json!(name));
            let type_idx = self.ctx.add_const(json!(typ));
            let default_idx = self.ctx.add_const(Value::Null);
            if let Some(&slot) = self.global_slots.get(name) {
                self.ctx.emit(oc::DECLARE_GLOBAL_SLOT, json!([slot as i64, name_idx, type_idx, default_idx]));
            } else {
                self.ctx.emit(oc::DECLARE_NAME, json!([name_idx, type_idx, default_idx]));
            }
        } else {
            self.ctx.declare_local(name, typ);
        }
        Ok(())
    }

    /// Eine Groesse, die beim Uebersetzen feststeht (Zahl, CONST, Rechnung
    /// daraus) und mindestens 1 ist.
    fn feste_groesse(&self, e: &Node) -> Option<u32> {
        match self.falten(e)? {
            crate::value::Value::Int(i) if (1..=u32::MAX as i64 / 2).contains(&i) => Some(i as u32),
            _ => None,
        }
    }

    /// `ARRAY OF Punkt` (Parser: `array:punkt`) heisst fuer einen STRUCT
    /// ... LAYOUT C ein Feld von Structs, also EIN Puffer (`punkt[]`) --
    /// kein ARRAY, sonst lehnte die VM den Puffer beim Uebergeben ab.
    fn typ_norm(&self, t: &str) -> String {
        match t.strip_prefix("array:") {
            Some(x) if self.lagen.contains_key(x) => format!("{}[]", x),
            _ => t.to_string(),
        }
    }

    /// `k.p` -- ein STRUCT ... LAYOUT C als Feld eines Objekts. Gibt es
    /// eins, ist es ein Ort wie eine Variable dieses Typs; geladen wird es mit
    /// LOAD_MEMBER (`struct_basis_laden`).
    fn struct_objektfeld(&self, n: &Node, target: &Node, name: &str) -> Option<Result<StructOrt, String>> {
        let Typ::Klasse(k) = self.typ_von(target) else { return None };
        let t = self.feld_typ(&k, name)?;
        let (unter, innen) = struct_feldtyp(&t);
        let anzahl = if innen.is_some() { STRUCT_DYN } else { 0 };
        let l = self.lagen.get(&unter)?;
        Some(Ok(StructOrt { basis: n.clone(), wo: format!("{}.{}", Self::wo_text(target), name), fest: 0, dyn_: vec![],
                            art: '#', unter, anzahl, zeichen: 0, groesse: l.groesse, bits: 0, bit: 0,
                            objekt: true, ganz: true, innen: innen.unwrap_or_default(), merk: Default::default() }))
    }

    /// Feld oder Index direkt auf dem Ergebnis einer FUNCTION, die einen
    /// Struct oder ein Feld von Structs liefert (`reihe(5)[0].x`,
    /// `punkt().x`). Der Ort hat den Aufruf als Basis; `struct_basis_laden`
    /// wertet ihn einmal aus und merkt sich das Ergebnis.
    fn struct_aus_aufruf(&self, target: &Node) -> Option<Result<StructOrt, String>> {
        let Node::Call { callee, .. } = target else { return None };
        let Node::Identifier(f) = &**callee else { return None };
        let rt = self.typ_norm(&self.fn_sigs.get(f.as_str())?.return_type);
        let (unter, innen) = struct_feldtyp(&rt);
        let anzahl = if innen.is_some() { STRUCT_DYN } else { 0 };
        let l = self.lagen.get(&unter)?;
        Some(Ok(StructOrt { basis: target.clone(), wo: format!("{}(...)", f), fest: 0, dyn_: vec![], art: '#',
                            unter, anzahl, zeichen: 0, groesse: l.groesse, bits: 0, bit: 0,
                            objekt: false, ganz: false, innen: innen.unwrap_or_default(), merk: Default::default() }))
    }

    /// Ein Ausdruck, wie er in einer Meldung steht (`k.p`, `Self.p`).
    fn wo_text(n: &Node) -> String {
        match n {
            Node::Identifier(x) if x == "self" => "Self".into(),
            Node::Identifier(x) => x.clone(),
            Node::MemberAccess { target, name } => format!("{}.{}", Self::wo_text(target), name),
            _ => "...".into(),
        }
    }

    /// Den Puffer eines Orts auf den Stapel.
    fn struct_basis_laden(&mut self, o: &StructOrt) -> CR {
        match &o.basis {
            Node::MemberAccess { target, name } if o.objekt => {
                self.expr(target)?;
                let idx = self.ctx.add_const(json!(name));
                self.ctx.emit(oc::LOAD_MEMBER, json!(idx));
                Ok(())
            }
            Node::Call { .. } => {
                if let Some(slot) = o.merk.get() {
                    self.ctx.emit(oc::LOAD_LOCAL, json!(slot));
                    return Ok(());
                }
                let slot = self.ctx.alloc_anon_slot("any");
                let b = o.basis.clone();
                self.expr(&b)?;
                self.ctx.emit(oc::DUP, Value::Null);
                self.ctx.emit(oc::STORE_LOCAL, json!(slot));
                o.merk.set(Some(slot));
                Ok(())
            }
            b => { let b = b.clone(); self.expr(&b) }
        }
    }

    /// `SIZEOF(typ)` und `OFFSETOF(struct, feld)`.
    fn groesse_oder_lage(&self, f: &str, args: &[Node]) -> Result<usize, String> {
        let gross = f.to_uppercase();
        let name = |n: &Node| match n { Node::Identifier(x) => Some(x.to_lowercase()), _ => None };
        if f == "sizeof" {
            let t = (args.len() == 1).then(|| name(&args[0])).flatten().ok_or_else(||
                "SIZEOF: erwartet einen Typ -- SIZEOF(SYSTEMTIME) fuer einen STRUCT ... LAYOUT C oder SIZEOF(LONG) fuer ein Typwort".to_string())?;
            if let Some(l) = self.lagen.get(&t) { return Ok(l.groesse); }
            if let Some(b) = crate::ffi::typ_zeichen(&t).and_then(crate::cstruct::breite) { return Ok(b); }
            return Err(format!("SIZEOF: '{}' ist weder ein STRUCT ... LAYOUT C noch ein Typwort (LONG, ZEIGER ...)", t.to_uppercase()));
        }
        let (Some(t), Some(feld)) = ((args.len() == 2).then(|| name(&args[0])).flatten(),
                                      args.get(1).and_then(name)) else {
            return Err(format!("{}: erwartet einen Struct und ein Feld -- OFFSETOF(SYSTEMTIME, monat)", gross));
        };
        let l = self.lagen.get(&t).ok_or_else(|| format!("{}: '{}' ist kein STRUCT ... LAYOUT C", gross, t.to_uppercase()))?;
        let x = l.feld(&feld)
            .ok_or_else(|| format!("{}: {} hat kein Feld '{}' (Felder: {})", gross, l.name, feld, l.feldnamen()))?;
        if x.bits > 0 {
            return Err(format!("{}: {}.{} ist ein Bitfeld -- es hat keine Stelle in Bytes (in C ebenso)", gross, l.name, x.name));
        }
        Ok(x.offset)
    }

    /// Steht hier ein Feld eines `STRUCT ... LAYOUT C` (`st.monat`,
    /// `st.punkte[i].x`)? `None` = nein, dann ist es ein gewoehnlicher
    /// Zugriff. Der Wert ist zur Laufzeit ein BUFFER, die Lage kennt nur der
    /// Compiler.
    fn struct_ort(&self, n: &Node) -> Option<Result<StructOrt, String>> {
        match n {
            Node::Identifier(name) => {
                let t = self.angesagter_typ(name)?;
                let (unter, innen) = struct_feldtyp(&t);
                let anzahl = if innen.is_some() { STRUCT_DYN } else { 0 };
                let l = self.lagen.get(&unter)?;
                Some(Ok(StructOrt { basis: n.clone(), wo: name.clone(), fest: 0, dyn_: vec![], art: '#',
                                    unter, anzahl, zeichen: 0, groesse: l.groesse, bits: 0, bit: 0,
                                    objekt: false, ganz: false, innen: innen.unwrap_or_default(), merk: Default::default() }))
            }
            Node::MemberAccess { target, name } => {
                let mut o = match self.struct_ort(target) {
                    Some(Ok(o)) => o,
                    Some(Err(e)) => return Some(Err(e)),
                    None => return self.struct_objektfeld(n, target, name),
                };
                o.ganz = false;
                if o.anzahl == STRUCT_DYN {
                    return Some(Err(format!("{} ist ein Feld von Structs -- erst ein Index: {}{}.{}", o.wo, o.wo, Self::nullindex(&o), name)));
                }
                if o.anzahl > 0 {
                    return Some(Err(format!("{} ist ein Feld von {} Elementen -- erst ein Index: {}[0].{}", o.wo, o.anzahl, o.wo, name)));
                }
                if o.art != '#' {
                    return Some(Err(format!("{} ist kein Struct, es hat kein Feld '{}'", o.wo, name)));
                }
                let l = &self.lagen[&o.unter];
                let Some(f) = l.feld(name) else {
                    return Some(Err(format!("{} hat kein Feld '{}' (Felder: {})", l.name, name, l.feldnamen())));
                };
                o.fest += f.offset;
                o.wo = format!("{}.{}", o.wo, f.name);
                o.art = f.art;
                o.unter = f.unter.clone();
                o.anzahl = f.anzahl;
                o.zeichen = f.zeichen;
                o.groesse = f.groesse;
                o.bits = f.bits;
                o.bit = f.bit;
                Some(Ok(o))
            }
            Node::IndexAccess { target, indices } => {
                let mut o = match self.struct_ort(target) {
                    Some(Ok(o)) => o,
                    Some(Err(e)) => return Some(Err(e)),
                    None => return None,
                };
                o.ganz = false;
                if o.anzahl == 0 {
                    return Some(Err(format!("{} ist kein Feld von Elementen -- ohne Index", o.wo)));
                }
                // Mehrere Dimensionen: der Index wird zeilenweise wie in C
                // gerechnet, jeder einzeln gegen seine Groesse geprueft.
                let n_dim = 1 + if o.anzahl == STRUCT_DYN { o.innen.len() } else { 0 };
                if indices.len() != n_dim {
                    return Some(Err(if n_dim == 1 && o.anzahl == STRUCT_DYN {
                        format!("{} ist ein Feld von Structs mit einer Dimension -- ein Index: {}[i]", o.wo, o.wo)
                    } else if n_dim == 1 {
                        format!("{}: ein Feld im Struct hat genau einen Index", o.wo)
                    } else {
                        format!("{} hat {} Dimensionen -- mit allen Indizes: {}[{}]", o.wo, n_dim, o.wo,
                                (0..n_dim).map(|k| ["i", "j", "k", "l", "m", "n"].get(k).copied().unwrap_or("x")).collect::<Vec<_>>().join(", "))
                    }));
                }
                let innen = std::mem::take(&mut o.innen);
                let zeile = |ab: usize| o.groesse * innen[ab..].iter().map(|&k| k as usize).product::<usize>();
                let mut neu = vec![(indices[0].clone(), o.anzahl, zeile(0))];
                for (k, d) in innen.iter().enumerate() {
                    neu.push((indices[k + 1].clone(), *d, zeile(k + 1)));
                }
                o.dyn_.extend(neu);
                o.wo = format!("{}[{}]", o.wo, ",".repeat(n_dim - 1));
                o.anzahl = 0;
                Some(Ok(o))
            }
            Node::Call { .. } => self.struct_aus_aufruf(n),
            _ => None,
        }
    }

    /// Die Stelle im Puffer auf den Stapel: fest + Index * Groesse ...
    fn struct_stelle(&mut self, o: &StructOrt) -> CR {
        let c = self.ctx.add_const(json!(o.fest));
        self.ctx.emit(oc::LOAD_CONST, json!(c));
        for (ix, anzahl, faktor) in &o.dyn_ {
            self.expr(ix)?;
            if *anzahl == STRUCT_DYN {
                // Ein Feld von Structs: wie viele es sind, sagt der Puffer.
                self.struct_basis_laden(o)?;
                let g = self.ctx.add_const(json!(faktor));
                self.ctx.emit(oc::LOAD_CONST, json!(g));
                let w = self.ctx.add_const(json!(o.wo));
                self.ctx.emit(oc::LOAD_CONST, json!(w));
                self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_index_puffer", 4]));
                let f = self.ctx.add_const(json!(faktor));
                self.ctx.emit(oc::LOAD_CONST, json!(f));
                self.ctx.emit(oc::MUL, Value::Null);
                self.ctx.emit(oc::ADD, Value::Null);
                continue;
            }
            let a = self.ctx.add_const(json!(anzahl));
            self.ctx.emit(oc::LOAD_CONST, json!(a));
            let w = self.ctx.add_const(json!(o.wo));
            self.ctx.emit(oc::LOAD_CONST, json!(w));
            self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_index", 3]));
            let f = self.ctx.add_const(json!(faktor));
            self.ctx.emit(oc::LOAD_CONST, json!(f));
            self.ctx.emit(oc::MUL, Value::Null);
            self.ctx.emit(oc::ADD, Value::Null);
        }
        Ok(())
    }

    /// Ein ganzer Struct oder ein ganzes Feld von Elementen ist kein Wert.
    fn struct_einzelwert(o: &StructOrt) -> CR {
        if o.anzahl == STRUCT_DYN {
            return Err(format!("{} ist ein Feld von Structs -- mit Index: {}{}", o.wo, o.wo, Self::nullindex(o)));
        }
        if o.anzahl > 0 {
            return Err(format!("{} ist ein Feld von {} Elementen -- mit Index: {}[0]", o.wo, o.anzahl, o.wo));
        }
        Ok(())
    }

    /// `[0]` bzw. `[0, 0]` fuer eine Meldung -- so viele Indizes, wie das
    /// Feld von Structs Dimensionen hat.
    fn nullindex(o: &StructOrt) -> String {
        format!("[{}]", vec!["0"; 1 + o.innen.len()].join(", "))
    }

    /// Bei einem ganzen Struct (Element eines Feldes, Struct im Struct) gehen
    /// seine Bytes als Kopie: `zeichen` traegt dann die Groesse.
    fn struct_zeichen(o: &StructOrt) -> usize {
        if o.art == '#' { o.groesse } else { o.zeichen as usize }
    }

    /// Das Typzeichen fuer `__struct_get/_set`; bei einem Bitfeld mit
    /// `breite@bit` dahinter.
    fn struct_art(o: &StructOrt) -> String {
        if o.bits > 0 { format!("{}{}@{}", o.art, o.bits, o.bit) } else { o.art.to_string() }
    }

    fn struct_lesen(&mut self, o: StructOrt) -> CR {
        Self::struct_einzelwert(&o)?;
        self.struct_basis_laden(&o)?;
        let w = self.ctx.add_const(json!(o.wo));
        self.ctx.emit(oc::LOAD_CONST, json!(w));
        self.struct_stelle(&o)?;
        let a = self.ctx.add_const(json!(Self::struct_art(&o)));
        self.ctx.emit(oc::LOAD_CONST, json!(a));
        let z = self.ctx.add_const(json!(Self::struct_zeichen(&o)));
        self.ctx.emit(oc::LOAD_CONST, json!(z));
        self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_get", 5]));
        Ok(())
    }

    fn struct_schreiben(&mut self, o: StructOrt, wert: &Node) -> CR {
        Self::struct_einzelwert(&o)?;
        if let Node::Identifier(n) = &o.basis {
            if !o.objekt && self.foreach_kopien.contains(&n.to_lowercase()) {
                return Err(format!("{} ist in FOR EACH eine Kopie des Elements -- {} = ... ginge ins Leere; ins Feld schreiben mit Index (FOR i = 0 TO LEN(feld) - 1 : feld[i].x = ...)",
                                   n, o.wo));
            }
        }
        self.struct_basis_laden(&o)?;
        let w = self.ctx.add_const(json!(o.wo));
        self.ctx.emit(oc::LOAD_CONST, json!(w));
        self.struct_stelle(&o)?;
        let a = self.ctx.add_const(json!(Self::struct_art(&o)));
        self.ctx.emit(oc::LOAD_CONST, json!(a));
        let z = self.ctx.add_const(json!(Self::struct_zeichen(&o)));
        self.ctx.emit(oc::LOAD_CONST, json!(z));
        self.expr(wert)?;
        self.ctx.emit(oc::CALL_BUILTIN, json!(["__struct_set", 6]));
        self.ctx.emit(oc::POP, Value::Null);
        Ok(())
    }

    /// `DECLARE ... LIB`: Signatur fuer die Aufrufe festhalten. Die Bibliothek
    /// wird erst beim ersten Aufruf geladen (ffi.rs) -- beim Uebersetzen muss
    /// es sie nicht geben.
    fn register_ffi(&mut self, decl: &Node, zeile: u32) -> Result<(), String> {
        let Node::DeclareLib { name, anzeige, lib, alias, params, ret } = decl else { return Ok(()) };
        let low = name.to_lowercase();
        if let Some(erste) = self.ffi_decls.get(&low).map(|d| d.zeile) {
            self.err_line = zeile;
            return Err(format!("'{}' ist schon in {} deklariert -- eines von beiden umbenennen (mit ALIAS \"c_name\" darf der Name hier anders heissen als in der Bibliothek)",
                               name, self.wo(erste)));
        }
        if self.fn_sigs.contains_key(name.as_str()) || self.fn_sigs.contains_key(&low) {
            let z = self.fn_lines.get(name.as_str()).or_else(|| self.fn_lines.get(&low)).copied().unwrap_or(0);
            self.err_line = zeile;
            return Err(format!("'{}' ist zugleich eine eigene SUB/FUNCTION ({}) und eine Funktion aus \"{}\" -- mit ALIAS \"{}\" darf die fremde hier anders heissen",
                               name, self.wo(z), lib, name));
        }
        // Ein Rueckruf kommt vom Parser als "@" + Rueckgabe + Parameter.
        let mut ps: Vec<(String, bool, String)> = Vec::new();
        for (n, t, b) in params {
            let typ = if t == "*" {
                "*".to_string()
            } else if let Some(rr) = t.strip_prefix('@') {
                // Ein Struct als Wert im Rueckruf steht als `{name}` darin; in
                // die Signatur kommt seine Lage (`{lage}`).
                let mut aus = String::from("r");
                let mut rest = rr;
                while let Some(k) = rest.find('{') {
                    aus.push_str(&rest[..k]);
                    let ende = rest[k..].find('}').map(|e| k + e).unwrap_or(rest.len());
                    let sname = &rest[k + 1..ende];
                    if !self.lagen.contains_key(sname) {
                        self.err_line = zeile;
                        return Err(crate::ffi::typ_hinweis(sname).replace("(moeglich: ", "(moeglich: ein STRUCT ... LAYOUT C oder "));
                    }
                    aus.push_str(&format!("{{{}}}", crate::cstruct::wert_text(sname, &self.lagen)));
                    rest = &rest[(ende + 1).min(rest.len())..];
                }
                aus.push_str(rest);
                aus
            } else if let Some(sname) = t.strip_prefix('#') {
                // Ein STRUCT ... LAYOUT C geht als Zeiger auf seine Bytes.
                if !self.lagen.contains_key(sname) {
                    self.err_line = zeile;
                    return Err(crate::ffi::typ_hinweis(sname).replace("(moeglich: ", "(moeglich: ein STRUCT ... LAYOUT C oder "));
                }
                "p".to_string()
            } else if let Some(sname) = t.strip_prefix('~') {
                // BYVAL: der Struct als Wert -- die Signatur traegt seine Lage,
                // die Laufzeit zerlegt ihn nach den Regeln des Systems.
                if !self.lagen.contains_key(sname) {
                    self.err_line = zeile;
                    return Err(crate::ffi::typ_hinweis(sname).replace("(moeglich: ", "(moeglich: ein STRUCT ... LAYOUT C oder "));
                }
                format!("x{}", crate::cstruct::wert_text(sname, &self.lagen))
            } else {
                crate::ffi::typ_zeichen(t).unwrap_or('q').to_string()
            };
            ps.push((typ, *b, n.clone()));
        }
        // Die Rueckgabe: ein Typwort oder ein Struct als Wert (`~name`).
        let rueck_text = match ret.as_deref() {
            Some(r) if r.starts_with('~') => {
                let sname = &r[1..];
                if !self.lagen.contains_key(sname) {
                    self.err_line = zeile;
                    return Err(crate::ffi::typ_hinweis(sname).replace("(moeglich: ", "(moeglich: ein STRUCT ... LAYOUT C oder "));
                }
                format!("x{}", crate::cstruct::wert_text(sname, &self.lagen))
            }
            r => r.and_then(crate::ffi::typ_zeichen).unwrap_or('v').to_string(),
        };
        let rz = rueck_text.chars().next().unwrap_or('v');
        let c_name = alias.clone().unwrap_or_else(|| name.clone());
        // `LIB GTK`: der Text der CONST.
        let lib = match lib.strip_prefix(crate::ffi::LIB_CONST) {
            None => lib.clone(),
            Some(k) => match self.konst_werte.get(&k.to_lowercase()) {
                Some(Some(crate::value::Value::Str(t))) if !t.trim().is_empty() => t.to_string(),
                _ => {
                    self.err_line = zeile;
                    return Err(format!("LIB {}: erwartet eine CONST mit festem Text (CONST {} = \"libname.so|name.dll\") oder den Namen in Anfuehrungszeichen",
                                       k.to_uppercase(), k.to_uppercase()));
                }
            },
        };
        let signatur = crate::ffi::signatur_text(&lib, &c_name, anzeige, &rueck_text, &ps);
        let rueck = if rz == 'v' { String::new() } else { crate::ffi::dh_typ(rz).to_string() };
        self.ffi_decls.insert(low, FfiDecl { signatur, anzeige: anzeige.clone(),
            arten: ps.iter().map(|p| p.0.chars().next().unwrap_or('q')).collect(),
            pnamen: ps.iter().map(|p| p.2.clone()).collect(), byref: ps.iter().map(|p| p.1).collect(), rueck, zeile });
        Ok(())
    }

    /// Ein Element eines Feldes von Structs (`pts[2]`), ein Struct im Struct
    /// (`r.oben`) oder ein Feld von Elementen im Struct (`st.werte`) als
    /// Zeiger-Argument: es geht ein Zeiger AN SEINE STELLE im Puffer, keine
    /// Kopie -- sonst schriebe die Bibliothek ins Leere. Auf dem Stapel liegt
    /// dafuer (Puffer, Stelle); `__ffi` macht daraus den Zeiger.
    fn struct_zeiger(&mut self, a: &Node, zeiger: bool) -> Result<bool, String> {
        if !zeiger || !matches!(a, Node::IndexAccess { .. } | Node::MemberAccess { .. }) { return Ok(false); }
        let Some(o) = self.struct_ort(a) else { return Ok(false) };
        let o = o?;
        if o.ganz || o.anzahl == STRUCT_DYN || (o.art != '#' && o.anzahl == 0) { return Ok(false); }
        self.struct_basis_laden(&o)?;
        self.struct_stelle(&o)?;
        self.ctx.emit(oc::BUILD_TUPLE, json!(2));
        Ok(true)
    }

    /// Aufruf einer Funktion aus einer fremden Bibliothek. Mit BYREF liefert
    /// `__ffi` ein Tupel (Ergebnis, letzter, ..., erster BYREF-Wert); nach
    /// UNPACK_TUPLE liegt es so, wie `emit_byref_writeback` es erwartet.
    fn emit_ffi_call(&mut self, name: &str, d: &FfiDecl, args: &[Node]) -> CR {
        if args.iter().any(|a| matches!(a, Node::NamedArg { .. })) {
            return Err(format!("{}: benannte Argumente gehen bei Funktionen aus Bibliotheken nicht", name));
        }
        // Mit `...` am Ende: mindestens die festen, danach beliebig viele.
        let variadisch = d.arten.last() == Some(&'*');
        let fest = if variadisch { d.arten.len() - 1 } else { d.arten.len() };
        if variadisch && args.len() < fest {
            return Err(format!("{}: erwartet mindestens {} Argument(e), erhalten {} (DECLARE in {})",
                               name, fest, args.len(), self.wo(d.zeile)));
        }
        if !variadisch && args.len() != fest {
            return Err(format!("{}: erwartet {} Argument(e), erhalten {} (DECLARE in {})",
                               name, d.byref.len(), args.len(), self.wo(d.zeile)));
        }
        // Was sicher nicht passt, meldet schon --check (zur Laufzeit waere es
        // ein Fehler in genau dieser Zeile).
        for (i, a) in args.iter().enumerate().take(fest) {
            let art = d.arten[i];
            let t = self.typ_von(a);
            let falsch = match art {
                't' | 'w' => matches!(t, Typ::Int | Typ::Float | Typ::Zahl | Typ::Bool),
                'f' | 'd' => matches!(t, Typ::Str | Typ::Bool),
                'o' => matches!(t, Typ::Str | Typ::Int | Typ::Float | Typ::Zahl),
                'p' | 'x' => matches!(t, Typ::Str | Typ::Int | Typ::Float | Typ::Zahl | Typ::Bool),
                // Eine Liste darf alles sein: ein Tupel, ein Feld, ein Wert.
                'a' => false,
                'r' => matches!(t, Typ::Str | Typ::Int | Typ::Float | Typ::Zahl | Typ::Bool),
                _ => matches!(t, Typ::Str | Typ::Bool | Typ::Float),
            };
            if falsch {
                self.warnings.push((self.ctx.cur_line, format!(
                    "{}: Argument {} ({} AS {}) bekommt {} -- beim Laufen bricht diese Zeile ab",
                    name, i + 1, d.pnamen[i], ffi_typ_anzeige(d, i), t)));
            }
        }
        let c = self.ctx.add_const(json!(d.signatur));
        self.ctx.emit(oc::LOAD_CONST, json!(c));
        let mut caps: Vec<ByrefCap> = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let br = i < fest && d.byref[i];
            if br {
                caps.push(self.emit_byref_capture_and_load(a, None).map_err(|_| format!(
                    "{}: ein BYREF-Parameter braucht eine Variable (oder ein Feld-/Objektelement), in die das Ergebnis zurueckgeschrieben wird", name))?);
            } else if !self.struct_zeiger(a, i < fest && d.arten[i] == 'p')? {
                self.expr(a)?;
            }
        }
        self.ctx.emit(oc::CALL_BUILTIN, json!(["__ffi", args.len() + 1]));
        if !caps.is_empty() {
            self.ctx.emit(oc::UNPACK_TUPLE, json!(caps.len() + 1));
            self.emit_byref_writeback(&caps);
        }
        Ok(())
    }

    // ---------------------------------------------------- Klassen
    fn register_class(&mut self, decl: &Node, zeile: u32) -> Result<(), String> {
        let (name, parent, fields, methods, is_struct, properties, abstracts, interfaces, is_interface) = match decl {
            Node::ClassDecl { name, parent, fields, methods, is_struct, properties, abstracts, interfaces, is_interface, .. } =>
                (name, parent, fields, methods, *is_struct, properties, abstracts, interfaces, *is_interface),
            _ => unreachable!(),
        };
        if let Some(alt) = self.classes.get(name) {
            self.err_line = zeile;
            let erste = self.class_lines.get(name).copied().unwrap_or(0);
            if alt.is_interface || is_interface {
                return Err(match erste {
                    0 => format!("Der Name '{}' ist schon als Klasse oder Schnittstelle deklariert", name),
                    z => format!("Der Name '{}' ist schon in {} als Klasse oder Schnittstelle deklariert -- eine von beiden umbenennen", name, self.wo(z)),
                });
            }
            return Err(match erste {
                0 => format!("Klasse '{}' ist schon deklariert", name),
                z => format!("Klasse '{}' ist schon in {} deklariert -- eine von beiden umbenennen", name, self.wo(z)),
            });
        }
        self.class_lines.insert(name.to_string(), zeile);
        let mut field_infos = Vec::new();
        for f in fields {
            if let Node::Dim { name: fname, .. } = unwrap_stmt(f) {
                self.warn_verdeckt(fname, zeile, "Feld",
                    "In den Methoden der Klasse meint der Name das Feld, nicht die Konstante.");
            }
        }
        for f in fields {
            let feldzeile = stmt_line(f);
            if let Node::Dim { name: fname, type_name, array_dims } = unwrap_stmt(f) {
                // Zweimal derselbe Name: die Laufzeit gibt beiden EINEN Platz,
                // und der spaetere Typ gewinnt (bis 2026-12-21 still).
                if let Some(erst) = field_infos.iter().find(|fi: &&FieldInfo| fi.name.eq_ignore_ascii_case(fname)) {
                    let erste = self.wo(erst.zeile);
                    self.err_line = feldzeile;
                    return Err(format!("Klasse '{}': das Feld '{}' steht zweimal da, zuerst in {} -- jedes Feld nur einmal anlegen",
                                       name, fname, erste));
                }
                // Ein STRUCT ... LAYOUT C als Feld: ein eigener Puffer je
                // Objekt; mit Groesse ein Feld von Structs (`punkt[]`).
                if let Some(groesse) = self.lagen.get(type_name).map(|l| l.groesse) {
                    let mut dims: Vec<u32> = Vec::new();
                    for de in array_dims.iter().flatten() {
                        match self.feste_groesse(de) {
                            Some(k) => dims.push(k),
                            None => {
                                self.err_line = feldzeile;
                                return Err(format!("Array-Feld '{}' braucht konstante INTEGER-Groesse -- eine Zahl oder eine globale CONST", fname));
                            }
                        }
                    }
                    let n: usize = dims.iter().map(|&k| k as usize).product();
                    let t = if array_dims.is_some() { struct_feldtyp_text(type_name, &dims[1..]) } else { type_name.clone() };
                    field_infos.push(FieldInfo { name: fname.clone(), type_name: t, array_dims: vec![], array_unten: vec![],
                                                 struct_bytes: groesse * n, zeile: feldzeile });
                    continue;
                }
                let mut dims: Vec<i64> = vec![];
                let mut unten: Vec<i64> = vec![];
                for de in array_dims.iter().flatten() {
                    match de {
                        // `[1 TO 9]`: beide Grenzen muessen beim Uebersetzen
                        // feststehen, wie die Groesse.
                        Node::Bereich { von, bis } => {
                            let (lo, hi) = match (self.falten(von), self.falten(bis)) {
                                (Some(crate::value::Value::Int(lo)), Some(crate::value::Value::Int(hi))) => (lo, hi),
                                _ => {
                                    self.err_line = feldzeile;
                                    return Err(format!("Array-Feld '{}' braucht konstante INTEGER-Grenzen -- Zahlen oder globale CONSTs", fname));
                                }
                            };
                            if hi < lo - 1 {
                                self.err_line = feldzeile;
                                return Err(format!("Array-Feld '{}': die Obergrenze {} liegt unter der Untergrenze {}", fname, hi, lo));
                            }
                            dims.push(hi - lo + 1);
                            unten.push(lo);
                        }
                        // Eine Zahl, eine globale CONST oder eine Rechnung
                        // daraus. Die Groesse steht im Bauplan der Klasse,
                        // muss also feststehen, bevor das Programm laeuft.
                        _ => match self.falten(de) {
                            Some(crate::value::Value::Int(k)) if k >= 0 => { dims.push(k); unten.push(0); }
                            Some(crate::value::Value::Int(k)) => {
                                self.err_line = feldzeile;
                                return Err(format!("Array-Feld '{}': die Groesse {} ist negativ", fname, k));
                            }
                            _ => {
                                self.err_line = feldzeile;
                                return Err(format!("Array-Feld '{}' braucht konstante INTEGER-Groesse -- eine Zahl oder eine globale CONST", fname));
                            }
                        },
                    }
                }
                if unten.iter().all(|&u| u == 0) { unten.clear(); }
                field_infos.push(FieldInfo { name: fname.clone(),
                    type_name: type_name.clone(), array_dims: dims, array_unten: unten, struct_bytes: 0,
                    zeile: feldzeile });
            } else {
                // Der Parser legt je Name ein `Dim` an (`feld_dim`). Was
                // anderes hier steht, darf nicht still verschwinden -- so
                // fehlten bis 2026-12-20 die Felder aus `DIM x, y AS FLOAT`.
                self.err_line = feldzeile;
                return Err(format!("Klasse '{}': diese Feldzeile ist nicht verstanden -- ein Feld je Name, DIM x, y AS FLOAT", name));
            }
        }
        let mut method_sigs = HashMap::new();
        for m in methods {
            let (mname, _, _, _, _) = fn_parts(m);
            // Review-Fund: `method_sigs.insert` (HashMap) und der `compiled`-
            // Vec in compile_class_methods ueberschreiben/verdoppeln bei
            // einem doppelten Methodennamen bisher stillschweigend (letzter
            // gewinnt) -- Property-Get/Set desugaren zum selben Namensmuster
            // (__get_x/__set_x, siehe parser.rs::property_decl), zwei
            // `PROPERTY GET x` fuer dieselbe Klasse sind also derselbe Fall.
            // Freie Funktionen lehnen ein Duplikat bereits klar ab
            // (register_stub) -- hier symmetrisch.
            if method_sigs.contains_key(mname) {
                // Meist faengt es schon der Parser, mit der Zeile der zweiten
                // Methode; hier bleibt der Kopf der Klasse.
                self.err_line = zeile;
                return Err(format!(
                    "Klasse '{}': Methode/Property '{}' ist mehrfach deklariert",
                    name, mname));
            }
            method_sigs.insert(mname.to_string(), make_sig(m)?);
        }
        let property_set: Vec<String> = properties.iter().filter_map(|p| match p {
            Node::PropertyDecl { name, .. } => Some(name.to_lowercase()),
            _ => None,
        }).collect();
        // Ein Feld, das heisst wie eine SUB/FUNCTION oder PROPERTY DERSELBEN
        // Klasse (Namen ohne Gross/klein). Bis 2026-12-21 still: `x.a` war das
        // Feld, `x.a()` die Methode, und `x.a` als Rueckruf (gebundene Methode
        // ohne Klammern) lieferte den Wert des Feldes statt der Methode; neben
        // einer PROPERTY sahen die Methoden der Klasse das Feld, alle draussen
        // die PROPERTY. Ueber die Vererbung bleibt es erlaubt: das Studio legt
        // die Controls als Felder in `<Fenster>_Basis` an, und ein Timer `takt`
        // heisst wie `StudioFenster.Takt()` -- die Namen vergibt der Nutzer.
        // OPERATOR (`__op_add__`) und die inneren Namen der PROPERTYs zaehlen
        // nicht.
        for fd in &field_infos {
            let property = property_set.iter().any(|p| p.eq_ignore_ascii_case(&fd.name));
            let methode = !property && method_sigs.keys()
                .any(|m: &String| !m.starts_with("__") && m.eq_ignore_ascii_case(&fd.name));
            if !property && !methode { continue; }
            self.err_line = fd.zeile;
            return Err(if methode {
                format!("Klasse '{}': das Feld '{}' heisst wie eine Methode der Klasse -- x.{} waere das Feld und x.{}() die Methode, als Rueckruf ohne Klammern kaeme der Wert des Feldes statt der Methode. Einen der beiden umbenennen",
                        name, fd.name, fd.name, fd.name)
            } else {
                format!("Klasse '{}': das Feld '{}' heisst wie eine PROPERTY der Klasse -- in den Methoden der Klasse meinte der Name das Feld, draussen die PROPERTY. Das Feld umbenennen, z.B. _{}",
                        name, fd.name, fd.name)
            });
        }
        self.classes.insert(name.clone(), ClassInfo {
            name: name.clone(),
            parent_name: parent.clone().unwrap_or_default(),
            is_struct,
            fields: field_infos,
            method_sigs,
            property_set,
            abstracts: abstracts.iter().cloned().collect(),
            is_interface,
            interfaces: interfaces.clone(),
            compiled: vec![],
        });
        Ok(())
    }

    /// Ein Feld, das eine Vorfahrin schon hat, mit ANDEREM Typ: die Laufzeit
    /// legt beide auf denselben Platz (`model::programm_bauen`, der Typ der
    /// Unterklasse gewinnt), und die Methoden der Vorfahrin brachen erst zur
    /// Laufzeit ab ("Zuweisung an Feld a: erwartet STRING"). Mit gleichem
    /// Typ ist es derselbe Platz -- harmlos, bleibt erlaubt. Laeuft nach
    /// `register_class` aller Klassen: die Elternklasse darf weiter unten stehen.
    fn geerbte_felder_pruefen(&mut self, cls_decls: &[(&Node, u32)]) -> CR {
        for (cd, _) in cls_decls {
            let Node::ClassDecl { name, .. } = cd else { continue };
            let Some(ci) = self.classes.get(name) else { continue };
            let mut fund: Option<(u32, String)> = None;
            'felder: for fd in &ci.fields {
                let mut wo = ci.parent_name.clone();
                let mut schritte = 0;
                while let Some(pi) = self.classes.get(&wo) {
                    if let Some(alt) = pi.fields.iter().find(|a| a.name.eq_ignore_ascii_case(&fd.name)) {
                        let gleich = alt.type_name.eq_ignore_ascii_case(&fd.type_name)
                            && alt.array_dims == fd.array_dims && alt.array_unten == fd.array_unten
                            && alt.struct_bytes == fd.struct_bytes;
                        if !gleich {
                            let zeig = |f: &FieldInfo| if f.array_dims.is_empty() { Self::typ_klartext(&f.type_name) }
                                else { format!("ARRAY[{}] OF {}", f.array_dims.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(", "),
                                               Self::typ_klartext(&f.type_name)) };
                            fund = Some((fd.zeile, format!(
                                "Klasse '{}': das Feld '{}' erbt sie schon von '{}' ({}, als {}), hier steht es als {} -- beide teilen sich einen Platz, und die Methoden von '{}' bekaemen den falschen Typ. Einen anderen Namen waehlen oder die Zeile streichen",
                                name, fd.name, wo, self.wo(alt.zeile), zeig(alt), zeig(fd), wo)));
                            break 'felder;
                        }
                        // Gleicher Typ: derselbe Platz, die naechste Vorfahrin
                        // hat ihn auch nicht anders.
                        continue 'felder;
                    }
                    if pi.parent_name.is_empty() { break; }
                    schritte += 1;
                    if schritte > 64 { break; }
                    wo = pi.parent_name.clone();
                }
            }
            if let Some((zeile, text)) = fund {
                self.err_line = zeile;
                return Err(text);
            }
        }
        Ok(())
    }

    fn compile_class_methods(&mut self, decl: &Node) -> Result<(), String> {
        let (cname, methods) = match decl {
            // Eine Schnittstelle hat nur Koepfe, nichts zu uebersetzen.
            Node::ClassDecl { is_interface: true, .. } => return Ok(()),
            Node::ClassDecl { name, methods, .. } => (name.clone(), methods),
            _ => unreachable!(),
        };
        for m in methods {
            let (mname, params, body, is_sub, rt) = fn_parts(m);
            let mut ctx = Ctx::new();
            ctx.is_main = false;
            ctx.is_sub = is_sub;
            ctx.konst_rumpf = konstanten_im_rumpf(body);
            ctx.return_type = if is_sub { String::new() } else { self.typ_norm(rt) };
            ctx.current_class = Some(cname.clone());
            if !is_sub && !self.classes[&cname].abstracts.contains(mname) {
                let zeile = self.class_lines.get(&cname).copied().unwrap_or(0);
                self.warn_fehlendes_return(&format!("{}.{}", Self::typ_klartext(&cname), mname),
                                           rt, body, zeile);
            }
            let kopf = self.class_lines.get(&cname).copied().unwrap_or(0);
            for p in params {
                self.warn_verdeckt(&p.name, kopf, "Parameter",
                    "Innerhalb dieser Funktion meint der Name den Parameter, nicht die Konstante.");
            }
            for p in params {
                let slot = ctx.local_types.len();
                ctx.local_slots.insert(p.name.clone(), slot);
                ctx.local_types.push(self.typ_norm(&p.type_name));
                ctx.local_defaults.push(type_default(&p.type_name));
            }
            let saved = std::mem::replace(&mut self.ctx, ctx);
            let (alt_bereich, mein_bereich) = self.bereich_beginnen();
            let r = (|| {
                self.emit_default_prologue(params, kopf)?;
                for s in body { self.stmt(s)?; }
                if is_sub {
                    self.ctx.emit(oc::RETURN_VOID, Value::Null);
                } else {
                    let c = self.ctx.add_const(json!(format!("__missing_return:{}", mname)));
                    self.ctx.emit(oc::LOAD_CONST, json!(c));
                    self.ctx.emit(oc::HALT, Value::Null);
                }
                Ok::<(), String>(())
            })();
            let fn_ctx = std::mem::replace(&mut self.ctx, saved);
            self.bereich_beenden(alt_bereich, mein_bereich, &fn_ctx);
            r?;
            let sig = &self.classes[&cname].method_sigs[mname];
            let fnj = build_func(fn_ctx, mname, false, is_sub, sig.n_params, sig.n_required,
                                 sig.is_variadic, sig.is_coroutine, &self.typ_norm(&sig.return_type),
                                 &sig.param_defaults, &sig.param_names, &sig.param_byref,
                                 &sig.param_default_is_expr);
            self.classes.get_mut(&cname).unwrap().compiled.push((mname.to_string(), fnj));
        }
        Ok(())
    }

    fn emit_class_statics(&mut self, decl: &Node) -> Result<(), String> {
        let (name, statics) = match decl {
            Node::ClassDecl { name, statics, .. } => (name.clone(), statics),
            _ => unreachable!(),
        };
        if statics.is_empty() { return Ok(()); }
        let mut members: Vec<(String, CVal)> = Vec::new();
        for c in statics {
            if let Node::Const { name: cn, value, .. } = c {
                let key = cn.to_lowercase();
                // Pascal-Striktheit: doppelte STATIC CONST ablehnen (nicht
                // still last-wins). Wie der Python-Compiler.
                if members.iter().any(|(k, _)| *k == key) {
                    return Err(format!(
                        "STATIC CONST {}.{}: doppelt deklariert", name, cn));
                }
                members.push((key, eval_literal_default(value)?));
            }
        }
        let ns = CVal::Ns { name: name.clone(), members };
        self.emit_namespace_const(&name, ns);
        Ok(())
    }

    /// Callee-Prolog fuer Ausdruck-Defaults: pro Parameter mit Nicht-Literal-
    /// Default `if param IS Nil (nicht uebergeben) THEN param = <default-expr>`.
    /// Der Ausdruck wird im Funktions-Ctx kompiliert -> Verweise auf fruehere
    /// Parameter loesen auf die bereits gesetzten Local-Slots auf. Muss VOR dem
    /// Body und in PARAM-REIHENFOLGE laufen (Default i darf Param < i nutzen).
    ///
    /// Parameter i und alle spaeteren sind waehrend ihres Defaults NICHT
    /// sichtbar: `ring AS FLOAT = RING` meint die Konstante RING, nicht den
    /// (noch leeren) Parameter gleichen Namens -- Namen kennen keine Gross-/
    /// Kleinschreibung. Bis 2026-11-19 las der Default den Parameter selbst
    /// und brach mit "Erwartet FLOAT, erhalten NIL" ab, ohne Zeile (der
    /// Prolog hatte keine). `kopf` = Kopfzeile der Funktion, fuer Fehler hier.
    fn emit_default_prologue(&mut self, params: &[crate::ast::Param], kopf: u32) -> CR {
        let alt_zeile = self.ctx.cur_line;
        self.ctx.cur_line = kopf;
        for (i, p) in params.iter().enumerate() {
            let def = match &p.default {
                Some(d) if eval_literal_default(d).is_err() => d,  // nur Nicht-Literale
                _ => continue,
            };
            self.ctx.emit(oc::LOAD_LOCAL, json!(i));
            let nilc = self.ctx.add_const(Value::Null);
            self.ctx.emit(oc::LOAD_CONST, json!(nilc));
            self.ctx.emit(oc::EQ, Value::Null);
            let skip = self.ctx.emit(oc::JUMP_IF_FALSE, Value::Null);
            // Parameter i.. fuer den Ausdruck verbergen, danach zurueck.
            let verborgen: Vec<(String, usize)> = params[i..].iter()
                .filter_map(|q| self.ctx.local_slots.remove(&q.name).map(|s| (q.name.clone(), s)))
                .collect();
            let r = self.expr(def);                // default-Wert (fruehere Param = Locals)
            for (n, s) in verborgen { self.ctx.local_slots.insert(n, s); }
            r?;
            self.ctx.emit(oc::STORE_LOCAL, json!(i));   // coerct auf Param-Typ
            let here = self.ctx.here();
            self.ctx.patch(skip, here);
        }
        self.ctx.cur_line = alt_zeile;
        Ok(())
    }

    fn compile_function(&mut self, decl: &Node) -> Result<(), String> {
        let (name, params, body, is_sub, rt) = fn_parts(decl);
        let mut ctx = Ctx::new();
        ctx.is_main = false;
        ctx.is_sub = is_sub;
        ctx.konst_rumpf = konstanten_im_rumpf(body);
        ctx.return_type = if is_sub { String::new() } else { self.typ_norm(rt) };
        if !is_sub {
            let zeile = self.fn_lines.get(name).copied().unwrap_or(0);
            // QBasic/VB-Gewohnheit: `f = x * 2` im Rumpf von FUNCTION f als
            // Rueckgabe. Hier ist das eine Zuweisung an eine Variable, die es
            // nicht gibt -- ein sicherer Abbruch zur Laufzeit, also gleich
            // hier mit dem richtigen Satz.
            let low = name.to_lowercase();
            let ist_eigene_var = params.iter().any(|p| p.name.to_lowercase() == low)
                || any_stmt(body, &|n| matches!(n, Node::Dim { name: d, .. } if d.to_lowercase() == low));
            if !ist_eigene_var && !self.global_vars.iter().any(|g| g.to_lowercase() == low)
                && any_stmt(body, &|n| matches!(n, Node::Assign { name: z, .. } if z.to_lowercase() == low)) {
                if self.err_line == 0 { self.err_line = zeile; }
                return Err(format!(
                    "In FUNCTION {} steht eine Zuweisung an '{}' -- in Drachenhauch liefert eine FUNCTION \
                     ihren Wert mit RETURN: RETURN ergebnis (statt {} = ergebnis)", name, name, name));
            }
            self.warn_fehlendes_return(name, rt, body, zeile);
        }
        let kopf = self.fn_lines.get(name).copied().unwrap_or(0);
        for p in params {
            self.warn_verdeckt(&p.name, kopf, "Parameter",
                "Innerhalb dieser Funktion meint der Name den Parameter, nicht die Konstante.");
        }
        for p in params {
            let slot = ctx.local_types.len();
            ctx.local_slots.insert(p.name.clone(), slot);
            ctx.local_types.push(self.typ_norm(&p.type_name));
            ctx.local_defaults.push(type_default(&p.type_name));
        }
        let saved = std::mem::replace(&mut self.ctx, ctx);
        let (alt_bereich, mein_bereich) = self.bereich_beginnen();
        let r = (|| {
            self.emit_default_prologue(params, kopf)?;
            for s in body { self.stmt(s)?; }
            if is_sub {
                self.ctx.emit(oc::RETURN_VOID, Value::Null);
            } else {
                let c = self.ctx.add_const(json!(format!("__missing_return:{}", name)));
                self.ctx.emit(oc::LOAD_CONST, json!(c));
                self.ctx.emit(oc::HALT, Value::Null);
            }
            Ok::<(), String>(())
        })();
        let fn_ctx = std::mem::replace(&mut self.ctx, saved);
        self.bereich_beenden(alt_bereich, mein_bereich, &fn_ctx);
        r?;
        let sig = &self.fn_sigs[name];
        let fnj = build_func(fn_ctx, name, false, is_sub, sig.n_params, sig.n_required,
                             sig.is_variadic, sig.is_coroutine, &self.typ_norm(&sig.return_type),
                             &sig.param_defaults, &sig.param_names, &sig.param_byref,
                             &sig.param_default_is_expr);
        self.compiled_fns.push((name.to_string(), fnj));
        Ok(())
    }

    /// Ein Lambda (`FUNCTION(x) x * 2`, `SUB() zaehler += 1`): der Rumpf wird
    /// eine eigene Funktion `__lambda_N`, an der Stelle steht ein FUNCREF.
    ///
    /// **Lokale Variablen werden KOPIERT**, beim Anlegen des Lambdas: die
    /// Funktion bekommt sie als zusaetzliche Parameter vorn, und der Wert an
    /// der Stelle ist eine Closure (`__closure(name, werte...)`). Eine
    /// Kopie und kein Verweis, weil ein Lambda laenger leben kann als der
    /// Aufruf, der es angelegt hat (ein GUI-Rueckruf, ein Timer) -- und dann
    /// gibt es dessen Locals nicht mehr. Globals sieht das Lambda direkt.
    /// Eine Zuweisung an eine kopierte Variable waere still wirkungslos
    /// nach aussen; sie ist darum ein Fehler.
    fn expr_lambda(&mut self, params: &[crate::ast::Param], body: &Node, ist_sub: bool) -> CR {
        // Namen im Rumpf: gelesen, zugewiesen; dazu YIELD (ein Lambda ist
        // keine Coroutine) und Felder ohne `Self.` (die sieht es nicht).
        let mut gelesen: Vec<String> = Vec::new();
        let mut zugewiesen: Vec<String> = Vec::new();
        let mut yield_drin = false;
        let mut gebunden: std::collections::HashSet<String> =
            params.iter().map(|p| p.name.clone()).collect();
        lambda_namen(&body.to_json(), &mut gebunden, &mut gelesen, &mut zugewiesen, &mut yield_drin);
        if yield_drin {
            return Err("Ein Lambda kann kein YIELD enthalten -- fuer eine Coroutine eine benannte FUNCTION schreiben".into());
        }
        let mut kopien: Vec<String> = Vec::new();
        for n in &gelesen {
            if kopien.contains(n) { continue; }
            if self.ctx.local_slots.contains_key(n.as_str())
                || (n == "self" && self.ctx.current_class.is_some()) {
                kopien.push(n.clone());
            } else if self.ctx.current_class.is_some() && self.is_field(n) {
                return Err(format!(
                    "Im Lambda heisst das Feld '{}' Self.{} -- ein Lambda ist keine Methode und sieht die Felder nur ueber Self", n, n));
            }
        }
        if let Some(z) = zugewiesen.iter().find(|z| kopien.contains(z)) {
            return Err(format!(
                "Im Lambda ist '{}' eine Kopie -- eine Zuweisung daran wirkte nach aussen nicht. Fuer einen Wert, der bleibt, eine globale Variable oder ein Feld (Self.feld) nehmen", z));
        }
        self.lambda_zaehler += 1;
        // Die Zahl der Kopien steht im Namen: die VM zieht sie in ihrer
        // Meldung zur Argumentzahl ab (vm::lambda_kopien).
        let name = format!("__lambda_{}_{}", self.lambda_zaehler, kopien.len());
        let mut ctx = Ctx::new();
        ctx.is_main = false;
        ctx.is_sub = ist_sub;
        ctx.cur_line = self.ctx.cur_line;
        let mut param_names: Vec<String> = Vec::new();
        for k in &kopien {
            let typ = if k == "self" && !self.ctx.local_slots.contains_key("self") {
                self.ctx.current_class.clone().unwrap_or_default().to_lowercase()
            } else {
                self.ctx.local_types[self.ctx.local_slots[k.as_str()]].clone()
            };
            let slot = ctx.local_types.len();
            // Die Kopie einer CONST bleibt eine, mit demselben festen Wert.
            if let Some(w) = self.ctx.local_slots.get(k.as_str()).and_then(|s| self.ctx.konst_plaetze.get(s)) {
                ctx.konst_plaetze.insert(slot, w.clone());
            }
            ctx.local_slots.insert(k.clone(), slot);
            ctx.local_types.push(typ.clone());
            ctx.local_defaults.push(type_default(&typ));
            param_names.push(k.clone());
        }
        for p in params {
            let slot = ctx.local_types.len();
            ctx.local_slots.insert(p.name.clone(), slot);
            ctx.local_types.push(self.typ_norm(&p.type_name));
            ctx.local_defaults.push(type_default(&p.type_name));
            param_names.push(p.name.clone());
        }
        let saved = std::mem::replace(&mut self.ctx, ctx);
        let (alt_bereich, mein_bereich) = self.bereich_beginnen();
        let r = (|| {
            if ist_sub {
                self.stmt(body)?;
                self.ctx.emit(oc::RETURN_VOID, Value::Null);
            } else {
                self.expr(body)?;
                self.ctx.emit(oc::RETURN, Value::Null);
            }
            Ok::<(), String>(())
        })();
        let fn_ctx = std::mem::replace(&mut self.ctx, saved);
        self.bereich_beenden(alt_bereich, mein_bereich, &fn_ctx);
        r?;
        let n = param_names.len();
        let fnj = build_func(fn_ctx, &name, false, ist_sub, n, n, false, false, "",
                             &vec![None; n], &param_names, &vec![false; n], &vec![false; n]);
        self.compiled_fns.push((name.clone(), fnj));
        let idx = self.ctx.add_const(json!(name));
        if kopien.is_empty() {
            self.ctx.emit(oc::LOAD_FUNCREF, json!(idx));
        } else {
            self.ctx.emit(oc::LOAD_CONST, json!(idx));
            for k in &kopien { self.load_var(k); }
            self.ctx.emit(oc::CALL_BUILTIN, json!(["__closure", kopien.len() + 1]));
        }
        Ok(())
    }

    fn resolve_named_args<'a>(&self, name: &str, args: &'a [Node])
        -> Result<Vec<RArg<'a>>, String> {
        resolve_args_with_sig(&self.fn_sigs[name], name, args)
    }
}

/// Die Namen im Rumpf eines Lambdas, ueber die JSON-Form des Baums (dieselbe
/// wie `dhrt --ast`) -- so braucht es keinen eigenen Durchlauf je Knotenart.
/// `gebunden` sind Parameter und Laufvariablen, die NICHT von aussen kommen.
fn lambda_namen(v: &Value, gebunden: &mut std::collections::HashSet<String>,
                gelesen: &mut Vec<String>, zugewiesen: &mut Vec<String>, yield_drin: &mut bool) {
    match v {
        Value::Array(a) => for x in a { lambda_namen(x, gebunden, gelesen, zugewiesen, yield_drin); },
        Value::Object(o) => {
            let art = o.get("_").and_then(|t| t.as_str()).unwrap_or("");
            let name = |k: &str| o.get(k).and_then(|n| n.as_str()).map(str::to_string);
            match art {
                "Identifier" => {
                    if let Some(n) = name("name") {
                        if !gebunden.contains(&n) { gelesen.push(n); }
                    }
                    return;
                }
                "Assign" => if let Some(n) = name("name") {
                    if !gebunden.contains(&n) { zugewiesen.push(n.clone()); gelesen.push(n); }
                },
                "TupleAssign" => if let Some(ts) = o.get("targets").and_then(|t| t.as_array()) {
                    for t in ts {
                        if t.get("_").and_then(|x| x.as_str()) == Some("Identifier") {
                            if let Some(n) = t.get("name").and_then(|n| n.as_str()) {
                                if !gebunden.contains(n) { zugewiesen.push(n.to_string()); }
                            }
                        }
                    }
                },
                "Yield" => *yield_drin = true,
                // Ein Lambda im Lambda: seine Parameter gelten nur dort.
                "Lambda" | "ListComp" | "SetComp" | "DictComp" => {
                    let mut innen = gebunden.clone();
                    if let Some(ps) = o.get("params").and_then(|p| p.as_array()) {
                        for p in ps { if let Some(n) = p.get("name").and_then(|n| n.as_str()) { innen.insert(n.to_string()); } }
                    }
                    for k in ["var", "key_var", "value_var"] { if let Some(n) = name(k) { innen.insert(n); } }
                    for (k, x) in o { if k != "_" { lambda_namen(x, &mut innen, gelesen, zugewiesen, yield_drin); } }
                    return;
                }
                _ => {}
            }
            for (k, x) in o { if k != "_" { lambda_namen(x, gebunden, gelesen, zugewiesen, yield_drin); } }
        }
        _ => {}
    }
}

enum RArg<'a> { Expr(&'a Node), Default(CVal) }

/// Erfasste lvalue-Adresse eines BYREF-Arguments fuer das Post-Call-Write-Back.
enum ByrefCap {
    /// Variable/Feld -- direkt via store_var schreibbar (kein Adress-Temp).
    Var(String),
    /// Array-Slot `arr[ix..]` -- Array-Ref + Index-Werte in Temps gespiegelt.
    Index { arr_tmp: usize, ix_tmps: Vec<usize> },
    /// Objekt-Feld `obj.field` -- Objekt-Ref in Temp gespiegelt.
    Member { obj_tmp: usize, field: String },
}

/// Mappt (positional + named) Argumente auf die Param-Reihenfolge der Signatur,
/// fuellt Defaults. Wie compiler._resolve_named_args.
fn resolve_args_with_sig<'a>(sig: &FnSig, name: &str, args: &'a [Node])
    -> Result<Vec<RArg<'a>>, String> {
    // Im Wortlaut der Builtins und mit dem Namen gross wie dort; die Ausgabe
    // setzt die geschriebene Schreibweise ein (`vm::namen_einsetzen`). Bis
    // 2026.54: "rechne: positional Argument nach Named-Arg", "doppelt
    // belegt" ohne "ist", klein hier, gross zur Laufzeit (Bericht 2, D3).
    let gross = name.to_uppercase();
    let name = gross.as_str();
    let n = sig.n_params;
    let mut slots: Vec<Option<RArg<'a>>> = (0..n).map(|_| None).collect();
    let pos_count = args.iter().position(|a| matches!(a, Node::NamedArg { .. }))
        .unwrap_or(args.len());
    if pos_count > n {
        return Err(format!("{}: erwartet {}, erhalten {}", name, arity_text(sig.n_required, n), pos_count));
    }
    for j in pos_count..args.len() {
        if !matches!(args[j], Node::NamedArg { .. }) {
            return Err(format!("{}: nach einem benannten Argument muessen alle weiteren benannt sein (name: wert)", name));
        }
    }
    for i in 0..pos_count { slots[i] = Some(RArg::Expr(&args[i])); }
    for j in pos_count..args.len() {
        if let Node::NamedArg { name: an, value } = &args[j] {
            let key = an.to_lowercase();
            // Mit Vorschlag, wie bei den Builtins: "hohe" -> "Meintest du hoehe?"
            let idx = sig.param_names.iter().position(|p| *p == key)
                .ok_or_else(|| format!("{}: kein Parameter '{}'.{} Die Parameter heissen {}",
                    name, an,
                    crate::aehnlich::hinweis_klein(&key, sig.param_names.iter().map(|p| p.as_str())),
                    sig.param_names.join(", ")))?;
            if slots[idx].is_some() {
                return Err(format!("{}: Parameter '{}' ist doppelt belegt", name, an));
            }
            slots[idx] = Some(RArg::Expr(value));
        }
    }
    let mut actions = Vec::new();
    for i in 0..n {
        match slots[i].take() {
            Some(a) => actions.push(a),
            None => match sig.param_defaults.get(i).and_then(|d| d.clone()) {
                Some(cv) => actions.push(RArg::Default(cv)),
                // Ausdruck-Default: Nil-Sentinel pushen, der Callee-Prolog
                // berechnet den Wert (kann auf frueher gesetzte Params zugreifen).
                None if sig.param_default_is_expr.get(i).copied().unwrap_or(false) =>
                    actions.push(RArg::Default(CVal::Nil)),
                None => return Err(format!("{}: Parameter '{}' fehlt", name,
                    sig.param_names.get(i).cloned().unwrap_or_default())),
            },
        }
    }
    Ok(actions)
}

/// Integer-Literal (NumberLit int / UnaryOp +/-) oder None. Fuer ENUM-Member.
fn eval_int_literal(e: &Node) -> Option<i64> {
    match e {
        Node::NumberLit(NumV::Int(i)) => Some(*i),
        Node::UnaryOp { op, operand } if op == "-" => eval_int_literal(operand).map(|i| -i),
        Node::UnaryOp { op, operand } if op == "+" => eval_int_literal(operand),
        _ => None,
    }
}

/// (name, params, body, is_sub, return_type) eines SUB/FUNCTION-Knotens.
fn fn_parts(decl: &Node) -> (&str, &[crate::ast::Param], &[Node], bool, &str) {
    match decl {
        Node::SubDecl { name, params, body } => (name, params, body, true, ""),
        Node::FunctionDecl { name, params, return_type, body } =>
            (name, params, body, false, return_type),
        _ => unreachable!("fn_parts auf Nicht-Funktion"),
    }
}

/// Vorsatz eines Kandidaten "Methode ueberschreibt in anderer Schreibweise"
/// -- `lsp::verdeckung_filtern` macht daraus eine Warnung oder laesst ihn weg.
pub const SCHREIBWEISE_KANDIDAT: &str = "\u{1}schreibweise|";

/// FnSig aus einem SUB/FUNCTION/Methoden-Knoten.
fn make_sig(decl: &Node) -> Result<FnSig, String> {
    let (_, params, body, is_sub, return_type) = fn_parts(decl);
    let mut param_defaults: Vec<Option<CVal>> = Vec::new();
    let mut param_default_is_expr: Vec<bool> = Vec::new();
    for p in params {
        match &p.default {
            // Literal-Default -> als Konstante backen. Nicht-Literal (z.B.
            // Verweis auf frueheren Param) -> zur Laufzeit im Callee-Prolog.
            Some(d) => match eval_literal_default(d) {
                Ok(cv) => { param_defaults.push(Some(cv)); param_default_is_expr.push(false); }
                Err(_)  => { param_defaults.push(None);     param_default_is_expr.push(true); }
            },
            None => { param_defaults.push(None); param_default_is_expr.push(false); }
        }
    }
    // n_required = erster Parameter MIT Default (Literal oder Ausdruck).
    let n_required = params.iter().position(|p| p.default.is_some()).unwrap_or(params.len());
    let is_variadic = params.last().map(|p| p.is_variadic).unwrap_or(false);
    let is_coroutine = body_has_yield(body);
    // Review-Fund: ein CALL_USER auf eine Coroutine pusht NUR das Handle (ein
    // Wert), waehrend BYREF-Aufrufer ein `[bv0..bv{m-1}, result]`-Layout vom
    // Stack erwarten (emit_byref_writeback) -- diese beiden Annahmen sind
    // unvereinbar (die finalen BYREF-Werte stehen bei einer Coroutine erst
    // nach CORO_RESUME/CORO_DONE fest, nicht direkt nach dem Aufruf). Statt
    // den Aufrufer-Stack lautlos zu korrumpieren: schon beim Deklarieren
    // ablehnen.
    if is_coroutine && params.iter().any(|p| p.by_ref) {
        return Err("BYREF-Parameter werden bei Coroutinen (Funktionen/Subs mit YIELD) \
                     nicht unterstuetzt -- die finalen Werte stehen erst nach dem \
                     Abschluss der Coroutine fest, nicht direkt beim Aufruf.".into());
    }
    Ok(FnSig {
        n_params: params.len(),
        n_required,
        param_names: params.iter().map(|p| p.name.to_lowercase()).collect(),
        param_defaults,
        param_default_is_expr,
        param_byref: params.iter().map(|p| p.by_ref).collect(),
        param_types: params.iter().map(|p| p.type_name.clone()).collect(),
        is_variadic,
        return_type: if is_sub { String::new() } else { return_type.to_string() },
        is_coroutine,
    })
}

fn eval_literal_default(e: &Node) -> Result<CVal, String> {
    match e {
        Node::NumberLit(NumV::Int(i)) => Ok(CVal::Int(*i)),
        Node::NumberLit(NumV::Float(f)) => Ok(CVal::Float(*f)),
        Node::StringLit(s) => Ok(CVal::Str(s.clone())),
        Node::BoolLit(b) => Ok(CVal::Bool(*b)),
        Node::NilLit => Ok(CVal::Nil),
        Node::UnaryOp { op, operand } if op == "-" => match eval_literal_default(operand)? {
            CVal::Int(i) => Ok(CVal::Int(-i)),
            CVal::Float(f) => Ok(CVal::Float(-f)),
            _ => Err("Default '-' nur auf Zahlen".into()),
        },
        _ => Err("Default-Parameter muessen Literale sein (VM-Pfad)".into()),
    }
}

/// Gibt es irgendwo in diesen Anweisungen -- auch verschachtelt -- eine, auf
/// die `pred` passt?
///
/// Nur ANWEISUNGEN, keine Ausdruecke: gesucht wird nach `RETURN`/`THROW`, und
/// die koennen in keinem Ausdruck stecken. Der Grund fuer einen eigenen
/// Durchgang statt einer Erweiterung von `body_has_yield`: der sucht ein
/// bestimmtes Ding, dieser ein beliebiges.
/// Zerlegt eine linksgeschachtelte `+`-Kette `((a + b) + c) + d` in ihr
/// linkestes Glied (`a`, Rueckgabe) und die uebrigen in Reihenfolge
/// (`[b, c, d]`). Ohne `+` ist der Ausdruck selbst das linkeste Glied.
/// Zwei Orte (`ziel` einer Zuweisung und `links` ihres Werts) gleich gebaut?
/// Nur fuer die Formen, die `ort_rein` zulaesst.
fn gleicher_ort(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Identifier(x), Node::Identifier(y)) => x == y,
        (Node::StringLit(x), Node::StringLit(y)) => x == y,
        (Node::BoolLit(x), Node::BoolLit(y)) => x == y,
        (Node::NumberLit(NumV::Int(x)), Node::NumberLit(NumV::Int(y))) => x == y,
        (Node::MemberAccess { target: t1, name: n1 }, Node::MemberAccess { target: t2, name: n2 }) =>
            n1 == n2 && gleicher_ort(t1, t2),
        (Node::IndexAccess { target: t1, indices: i1 }, Node::IndexAccess { target: t2, indices: i2 }) =>
            gleicher_ort(t1, t2) && i1.len() == i2.len() && i1.iter().zip(i2).all(|(x, y)| gleicher_ort(x, y)),
        (Node::BinaryOp { op: o1, left: l1, right: r1 }, Node::BinaryOp { op: o2, left: l2, right: r2 }) =>
            o1 == o2 && gleicher_ort(l1, l2) && gleicher_ort(r1, r2),
        (Node::UnaryOp { op: o1, operand: x }, Node::UnaryOp { op: o2, operand: y }) => o1 == o2 && gleicher_ort(x, y),
        _ => false,
    }
}

/// Ein Ziel ohne Aufruf (Variable, Feld, Element, Literal, Rechnung daraus):
/// nur dann wird `ziel = ziel + e` verschmolzen.
fn ort_rein(n: &Node) -> bool {
    match n {
        Node::Identifier(_) | Node::StringLit(_) | Node::BoolLit(_) | Node::NumberLit(NumV::Int(_)) => true,
        Node::MemberAccess { target, .. } => ort_rein(target),
        Node::IndexAccess { target, indices } => ort_rein(target) && indices.iter().all(ort_rein),
        Node::BinaryOp { left, right, .. } => ort_rein(left) && ort_rein(right),
        Node::UnaryOp { operand, .. } => ort_rein(operand),
        _ => false,
    }
}

/// Befehle, die eine SUB/FUNCTION rufen darf, ohne dass `byref_leihen` eine
/// Globale ablehnt: sie rechnen nur mit Texten und Zahlen und erreichen
/// keinen Drachenhauch-Code.
const REINE_TEXTBEFEHLE: &[&str] = &[
    "len", "instr", "asc", "val", "abs", "int", "min", "max",
    "str$", "chr$", "left$", "right$", "mid$", "ucase$", "lcase$", "trim$", "ltrim$", "rtrim$",
    "space$", "string$", "replace$", "hex$", "bin$",
    "str", "chr", "left", "right", "mid", "ucase", "lcase", "trim", "ltrim", "rtrim", "space", "hex", "bin",
];

/// Die Spur einer SUB/FUNCTION fuer `byref_leihen`: alle Namen und Texte in
/// ihrem Rumpf (klein, ohne ihre Parameter -- die verdecken eine Globale
/// gleichen Namens) und die Namen der Befehle, die sie ruft. `None`, wenn
/// sie ueber Objekte, Lambdas oder einen Aufruf ueber einen Wert anderen Code
/// erreichen kann. Grob, aber auf der sicheren Seite: ein Text, der zufaellig
/// wie die Globale heisst, verhindert nur das Leihen.
fn leih_spur(decl: &Node) -> Option<(std::collections::HashSet<String>, Vec<String>)> {
    use serde_json::Value as J;
    fn gehe(j: &J, namen: &mut std::collections::HashSet<String>, rufe: &mut Vec<String>) -> bool {
        match j {
            J::String(s) => { namen.insert(s.to_lowercase()); true }
            J::Array(a) => a.iter().all(|x| gehe(x, namen, rufe)),
            J::Object(m) => {
                match m.get("_").and_then(|t| t.as_str()) {
                    Some("Call") => match m.get("callee") {
                        Some(J::Object(c)) if c.get("_").and_then(|t| t.as_str()) == Some("Identifier") => {
                            if let Some(n) = c.get("name").and_then(|n| n.as_str()) { rufe.push(n.to_lowercase()); }
                        }
                        _ => return false,
                    },
                    Some("New" | "MemberAccess" | "MemberAssign" | "Lambda" | "With" | "Yield") => return false,
                    _ => {}
                }
                m.iter().filter(|(k, _)| k.as_str() != "_").all(|(_, x)| gehe(x, namen, rufe))
            }
            _ => true,
        }
    }
    let (_, params, body, _, _) = fn_parts(decl);
    let mut namen = std::collections::HashSet::new();
    let mut rufe = Vec::new();
    for st in body {
        if !gehe(&st.to_json(), &mut namen, &mut rufe) { return None; }
    }
    for p in params { namen.remove(&p.name.to_lowercase()); }
    Some((namen, rufe))
}

/// Kommt `name` (klein) irgendwo in diesem Ausdruck vor?
fn erwaehnt(n: &Node, name: &str) -> bool {
    use serde_json::Value as J;
    fn gehe(j: &J, name: &str) -> bool {
        match j {
            J::String(s) => s.eq_ignore_ascii_case(name),
            J::Array(a) => a.iter().any(|x| gehe(x, name)),
            J::Object(m) => m.values().any(|x| gehe(x, name)),
            _ => false,
        }
    }
    gehe(&n.to_json(), name)
}

fn plus_kette<'a>(n: &'a Node, glieder: &mut Vec<&'a Node>) -> &'a Node {
    match n {
        Node::BinaryOp { op, left, right } if op == "+" => {
            let links = plus_kette(left, glieder);
            glieder.push(right);
            links
        }
        _ => n,
    }
}

fn any_stmt(stmts: &[Node], pred: &dyn Fn(&Node) -> bool) -> bool {
    stmts.iter().any(|s| {
        let n = unwrap_stmt(s);
        if pred(n) { return true; }
        match n {
            Node::If { then_block, elseif_branches, else_block, .. } =>
                any_stmt(then_block, pred)
                || elseif_branches.iter().any(|(_, b)| any_stmt(b, pred))
                || any_stmt(else_block, pred),
            Node::While { body, .. } | Node::For { body, .. }
            | Node::Repeat { body, .. } | Node::ForEach { body, .. }
            | Node::With { body, .. } => any_stmt(body, pred),
            Node::Select { cases, else_block, .. } =>
                cases.iter().any(|(_, _, blk)| any_stmt(blk, pred))
                || any_stmt(else_block, pred),
            // Der FINALLY-Zweig gehoert dazu: ein RETURN darin ist gueltig.
            Node::Try { body, catch_block, finally_block, .. } =>
                any_stmt(body, pred) || any_stmt(catch_block, pred)
                || any_stmt(finally_block, pred),
            _ => false,
        }
    })
}

fn body_has_yield(stmts: &[Node]) -> bool {
    // Review-Fund: fehlte urspruenglich mehrere Statement- UND Expression-
    // Formen (Select/Try/With/IndexAssign/MemberAssign/TupleAssign/Print/Read
    // bei ns(); MemberAccess/ArrayLit/TupleLit/New/NamedArg/SliceAccess/
    // Comprehensions bei ny()) -- eine Funktion mit `YIELD` z.B. innerhalb
    // eines SELECT CASE oder TRY-Blocks wurde dadurch faelschlich NICHT als
    // Coroutine erkannt (is_coroutine=false), lief eager durch `exec` und
    // schlug beim ersten YIELD_VALUE mit "YIELD ausserhalb einer Coroutine"
    // fehl. `collect_data` (gleiche Datei) hat fuer DATA-Sammlung bereits das
    // richtige Vorbild (deckt Select/Try ab) -- hier read Vorbild uebernommen
    // und um With/IndexAssign/MemberAssign/TupleAssign/Print/Read ergaenzt.
    fn ny(e: &Node) -> bool {
        match e {
            Node::Yield(_) => true,
            Node::BinaryOp { left, right, .. } => ny(left) || ny(right),
            Node::UnaryOp { operand, .. } => ny(operand),
            Node::Call { callee, args } => ny(callee) || args.iter().any(ny),
            Node::IndexAccess { target, indices } => ny(target) || indices.iter().any(ny),
            Node::TernaryExpr { cond, then_expr, else_expr } =>
                ny(cond) || ny(then_expr) || ny(else_expr),
            Node::MemberAccess { target, .. } => ny(target),
            Node::IsTyp { wert, .. } => ny(wert),
            Node::SliceAccess { target, lo, hi } =>
                ny(target) || lo.as_deref().map(ny).unwrap_or(false)
                || hi.as_deref().map(ny).unwrap_or(false),
            Node::ArrayLit(elements) | Node::TupleLit { elements } => elements.iter().any(ny),
            Node::MapLit { paare } => paare.iter().any(|(k, v)| ny(k) || ny(v)),
            Node::NamedArg { value, .. } => ny(value),
            Node::New { args, .. } => args.as_ref().map(|a| a.iter().any(ny)).unwrap_or(false),
            Node::ListComp { iterable, filter, transform, .. } =>
                ny(iterable) || filter.as_deref().map(ny).unwrap_or(false) || ny(transform),
            Node::DictComp { iterable, filter, key, value, .. } =>
                ny(iterable) || filter.as_deref().map(ny).unwrap_or(false) || ny(key) || ny(value),
            Node::SetComp { iterable, filter, transform, .. } =>
                ny(iterable) || filter.as_deref().map(ny).unwrap_or(false) || ny(transform),
            _ => false,
        }
    }
    fn ns(s: &Node) -> bool {
        match unwrap_stmt(s) {
            Node::ExprStmt { expr } | Node::Throw { value: expr, .. } => ny(expr),
            Node::Assign { value, .. } | Node::Const { value, .. } => ny(value),
            Node::Return(Some(v)) => ny(v),
            Node::If { then_block, elseif_branches, else_block, .. } =>
                then_block.iter().any(ns)
                || elseif_branches.iter().any(|(_, b)| b.iter().any(ns))
                || else_block.iter().any(ns),
            Node::While { body, .. } | Node::For { body, .. }
            | Node::Repeat { body, .. } | Node::ForEach { body, .. }
            | Node::With { body, .. } => body.iter().any(ns),
            Node::Select { subject, cases, else_block } =>
                ny(subject)
                || cases.iter().any(|(_, guard, blk)|
                    guard.as_ref().map(ny).unwrap_or(false) || blk.iter().any(ns))
                || else_block.iter().any(ns),
            Node::Try { body, catch_block, .. } =>
                body.iter().any(ns) || catch_block.iter().any(ns),
            Node::IndexAssign { target, indices, value } =>
                ny(target) || indices.iter().any(ny) || ny(value),
            Node::MemberAssign { target, value, .. } => ny(target) || ny(value),
            Node::TupleAssign { targets, value } => targets.iter().any(ny) || ny(value),
            Node::Print { items, .. } => items.iter().any(ny),
            Node::Read { .. } => false,
            _ => false,
        }
    }
    stmts.iter().any(ns)
}

/// Eine fertig uebersetzte Funktion, noch ohne Format. Daraus entsteht
/// entweder das JSON der .dhc-Datei (`zu_json` -- fuer `--export`,
/// `--dumpbc`) oder direkt die `Func` der VM (`zu_func` -- fuer `dhrt run`
/// und `dhrt call`, ohne JSON-Umweg: der kostete bei der IDE ~16 ms je Start).
struct FuncTeile {
    name: String,
    is_main: bool,
    is_sub: bool,
    n_params: usize,
    n_required: usize,
    is_variadic: bool,
    is_coroutine: bool,
    return_type: String,
    param_defaults: Vec<Value>,
    param_names: Vec<String>,
    param_byref: Vec<bool>,
    param_default_is_expr: Vec<bool>,
    local_types: Vec<String>,
    local_defaults: Vec<Value>,
    local_names: Vec<String>,
    constants: Vec<Value>,
    code: Vec<(i64, Value)>,
    lines: Vec<u32>,
}

#[allow(clippy::too_many_arguments)]
fn build_func(ctx: Ctx, name: &str, is_main: bool, is_sub: bool,
              n_params: usize, n_required: usize, is_variadic: bool,
              is_coroutine: bool, return_type: &str,
              param_defaults: &[Option<CVal>], param_names: &[String],
              param_byref: &[bool], param_default_is_expr: &[bool]) -> FuncTeile {
    // Zeilen parallel zum Code (Stufe B). Defensive: bei (theoretischem)
    // Laengen-Mismatch auf 0 zurueckfallen statt zu paniken.
    let lines: Vec<u32> = if ctx.lines.len() == ctx.code.len() {
        ctx.lines
    } else {
        vec![0; ctx.code.len()]
    };
    let local_defaults: Vec<Value> = ctx.local_defaults.iter().map(enc).collect();
    // Debug-Namen pro Slot (Stufe B, 3a): local_slots invertieren; Slots ohne
    // Namen (Compiler-Zwischenwerte) bleiben "". Nur fuer `dhrt debug`.
    let mut local_names = vec![String::new(); ctx.local_types.len()];
    for (nm, &slot) in &ctx.local_slots {
        if slot < local_names.len() { local_names[slot] = nm.clone(); }
    }
    let pdef: Vec<Value> = param_defaults.iter()
        .map(|d| match d { Some(cv) => enc(cv), None => Value::Null }).collect();
    FuncTeile {
        name: name.to_string(), is_main, is_sub, n_params, n_required, is_variadic,
        is_coroutine, return_type: return_type.to_string(),
        param_defaults: pdef, param_names: param_names.to_vec(),
        param_byref: param_byref.to_vec(), param_default_is_expr: param_default_is_expr.to_vec(),
        local_types: ctx.local_types, local_defaults, local_names,
        constants: ctx.consts, code: ctx.code, lines,
    }
}

impl FuncTeile {
    /// Das `_enc_func`-JSON der .dhc-Datei.
    fn zu_json(self) -> Value {
        let code: Vec<Value> = self.code.into_iter().map(|(op, arg)| json!([op, arg])).collect();
        json!({
            "name": self.name, "n_params": self.n_params, "n_required": self.n_required,
            "is_variadic": self.is_variadic, "is_sub": self.is_sub, "is_main": self.is_main,
            "is_coroutine": self.is_coroutine, "return_type": self.return_type,
            "param_defaults": self.param_defaults, "param_names": self.param_names,
            "param_byref": self.param_byref, "param_default_is_expr": self.param_default_is_expr,
            "local_types": self.local_types, "local_defaults": self.local_defaults,
            "local_names": self.local_names,
            "constants": self.constants, "code": code, "lines": self.lines,
        })
    }

    /// Direkt die `Func` der VM -- dieselben Zerleger wie beim Laden einer
    /// .dhc (`model::decode_arg`/`decode_value`, `model::func_bauen`).
    fn zu_func(self) -> crate::model::Func {
        use crate::model::{decode_arg, decode_value};
        crate::model::func_bauen(crate::model::FuncRoh {
            name: self.name,
            n_params: self.n_params,
            n_required: self.n_required,
            is_variadic: self.is_variadic,
            is_sub: self.is_sub,
            is_coroutine: self.is_coroutine,
            return_type: self.return_type,
            param_defaults: self.param_defaults.iter().map(decode_value).collect(),
            param_byref: self.param_byref,
            param_default_is_expr: self.param_default_is_expr,
            local_types: self.local_types,
            local_defaults: self.local_defaults.iter().map(decode_value).collect(),
            constants: self.constants.iter().map(decode_value).collect(),
            code: self.code.iter().map(|(op, arg)| (*op as u16, decode_arg(arg))).collect(),
            lines: self.lines,
            local_names: self.local_names,
        })
    }
}

/// DATA-Literale rekursiv einsammeln (wie compiler._collect_data, 3b-Subset).
fn collect_data(stmts: &[Node], out: &mut Vec<Value>) -> Result<(), String> {
    for s in stmts {
        match unwrap_stmt(s) {
            Node::Data { values } => {
                for lit in values { out.push(enc(&data_literal(lit)?)); }
            }
            Node::If { then_block, elseif_branches, else_block, .. } => {
                collect_data(then_block, out)?;
                for (_, b) in elseif_branches { collect_data(b, out)?; }
                collect_data(else_block, out)?;
            }
            // Hinweis: 1:1 zu compiler._collect_data -- KEIN ForEach/With
            // (Python sammelt dort kein DATA), aber Select + Try.
            Node::While { body, .. } | Node::For { body, .. }
            | Node::Repeat { body, .. }
            | Node::SubDecl { body, .. } | Node::FunctionDecl { body, .. } =>
                collect_data(body, out)?,
            Node::Select { cases, else_block, .. } => {
                for (_, _, blk) in cases { collect_data(blk, out)?; }
                collect_data(else_block, out)?;
            }
            Node::Try { body, catch_block, .. } => {
                collect_data(body, out)?;
                collect_data(catch_block, out)?;
            }
            Node::ClassDecl { methods, .. } => {
                for m in methods {
                    if let Node::SubDecl { body, .. } | Node::FunctionDecl { body, .. } = m {
                        collect_data(body, out)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn data_literal(lit: &Node) -> Result<CVal, String> {
    match lit {
        Node::NumberLit(NumV::Int(i)) => Ok(CVal::Int(*i)),
        Node::NumberLit(NumV::Float(f)) => Ok(CVal::Float(*f)),
        Node::StringLit(s) => Ok(CVal::Str(s.clone())),
        Node::BoolLit(b) => Ok(CVal::Bool(*b)),
        Node::UnaryOp { op, operand } if op == "-" => match data_literal(operand)? {
            CVal::Int(i) => Ok(CVal::Int(-i)),
            CVal::Float(f) => Ok(CVal::Float(-f)),
            _ => Err("DATA: '-' nur auf Zahlen".into()),
        },
        _ => Err("DATA: ungueltiges Literal".into()),
    }
}

/// Bekannter skalarer Werttyp (= compiler._TYPE_DEFAULTS-Schluessel). Klassen
/// und (kuenftig) externe Modul-Typen werden separat geprueft.
/// Klartext-Fehler fuer `x IS Unbekannt`.
///
/// Ohne diese Pruefung waere ein Tippfehler (`x IS Gegnr`) still fuer immer
/// FALSE -- ein Test, der nie zuschlaegt, faellt niemandem auf.
/// `ARRAY_OF_TYPE(feld, Typ)` erkennen: der Parser legt den Typnamen als
/// `IsTyp` mit leerem Wert ins zweite Argument (siehe parser.rs).
fn array_of_type_typ<'a>(callee: &Node, args: &'a [Node]) -> Option<&'a str> {
    match (callee, args) {
        (Node::Identifier(f), [_, Node::IsTyp { wert, typ }])
            if f == "array_of_type" && matches!(**wert, Node::NilLit) => Some(typ.as_str()),
        _ => None,
    }
}

/// `wer` ist IS oder ARRAY_OF_TYPE -- beide nehmen einen Typnamen.
fn unbekannter_typ_msg(wer: &str, typ: &str) -> String {
    let mods = crate::preprocess::modules_for_type(&typ.to_lowercase());
    if mods.is_empty() {
        format!("{}: unbekannter Typ '{}' (keine Klasse, kein Werttyp)", wer, typ)
    } else {
        let list = mods.iter().map(|m| format!("\"{}\"", m)).collect::<Vec<_>>().join(", ");
        format!("{}: unbekannter Typ '{}' -- fehlt ein IMPORT? (z.B. {})", wer, typ, list)
    }
}

fn is_value_type(t: &str) -> bool {
    // Die Typen ohne IMPORT (IMAGE, SOUND, FILE, BUFFER, FONT ...) kommen aus
    // der Typtafel -- bis 2026.54 stand hier eine eigene Liste daneben
    // (Bericht 2, G7). Sie sind bewusst KEINE Lexer-Keywords: ein neues
    // Schluesselwort wuerde `DIM buffer AS INTEGER` in bestehendem Code zum
    // Fehler machen. Als Typname genuegt der Identifier.
    matches!(t, "integer" | "float" | "string" | "boolean" | "tuple" | "funcref" | "coroutine")
        || crate::typtafel::TYPEN.iter().any(|x| x.module.is_empty() && x.name.eq_ignore_ascii_case(t))
}

/// Klartext-Fehler fuer ein `DIM x AS <type_name>`, dessen Typ unbekannt ist.
/// Gehoert der Name zu einem Built-in-Modul (z.B. `vec2`, `json_handle`), fehlt
/// in aller Regel nur das `IMPORT` -- darauf weist die Meldung gezielt hin
/// (statt des frueheren, irrefuehrenden „Stufe 3e: ... noch nicht unterstuetzt").
/// Wie der Nutzer eine Deklaration nennt (fuer Meldungen).
fn other_name(n: &Node) -> &'static str {
    match n {
        Node::FunctionDecl { .. } => "Eine FUNCTION",
        Node::SubDecl { .. } => "Eine SUB",
        Node::ClassDecl { is_struct: true, .. } => "Ein STRUCT",
        Node::ClassDecl { is_interface: true, .. } => "Ein INTERFACE",
        Node::ClassDecl { .. } => "Eine CLASS",
        Node::EnumDecl { .. } => "Ein ENUM",
        _ => "Diese Deklaration",
    }
}

fn unknown_dim_type_msg(type_name: &str) -> String {
    let mods = crate::preprocess::modules_for_type(type_name);
    if mods.is_empty() {
        if let Some(h) = crate::umstieg::typ(type_name) {
            let lesbar = match type_name.strip_prefix("array:") {
                Some(e) => format!("ARRAY OF ARRAY OF {}", e.to_uppercase()),
                None => type_name.to_uppercase(),
            };
            return format!("Unbekannter Typ '{}' -- {}", lesbar, h);
        }
        format!("Unbekannter Typ '{}' (keine Klasse, kein Werttyp, kein importiertes Modul)",
                type_name)
    } else if mods.len() == 1 {
        format!("Unbekannter Typ '{}' -- fehlt IMPORT \"{}\"?", type_name, mods[0])
    } else {
        let list = mods.iter().map(|m| format!("\"{}\"", m)).collect::<Vec<_>>().join(", ");
        format!("Unbekannter Typ '{}' -- fehlt ein IMPORT? (z.B. {})", type_name, list)
    }
}

/// Statement-Zeilen-Wrapper auspacken (Stufe B). Stellen, die Statements per
/// Variante introspizieren (Hoisting, DATA-Sammlung, Top-Level-Split), rufen das
/// vor dem Match -- `stmt()` selbst packt separat aus und merkt sich die Zeile.
/// Die Quell-Zeile eines Top-Level-Statements (0 = unbekannt).
fn stmt_line(n: &Node) -> u32 {
    if let Node::Stmt { line, .. } = n { *line } else { 0 }
}

thread_local! {
    /// Sammelt Typ-Hinweise (Zeile der gemergten Quelle, Name, Typ), solange
    /// `typ_hinweise_sammeln` laeuft -- fuer CODE_TYPES$. Ein Thread-Speicher
    /// statt eines Compiler-Feldes, weil der Weg dorthin ueber check_source
    /// geht, das keine Einstellungen durchreicht.
    static TYP_HINWEISE: std::cell::RefCell<Option<Vec<(u32, String, String)>>> =
        const { std::cell::RefCell::new(None) };
}

/// Der Name, den der Editor an die Stelle eines Mitglieds setzt, nach dem er
/// fragt (`objekt.<marke>`). Klein, weil der Lexer Namen klein schreibt.
pub(crate) const MITGLIED_MARKE: &str = "dh_mitglied_marke";

/// Ein Mitglied einer Klasse, wie es der Editor anzeigt.
#[derive(Debug, Clone)]
pub(crate) struct Mitglied {
    pub name: String,
    /// "feld", "property", "sub" oder "function".
    pub art: &'static str,
    /// Typ des Feldes bzw. der PROPERTY, Rueckgabe einer FUNCTION -- in
    /// Klartext (`ARRAY OF SPIELER`); leer, wo keiner angesagt ist.
    pub typ: String,
    /// Bei Methoden: Name und Typ je Parameter.
    pub parameter: Vec<(String, String)>,
    /// Die Klasse, in der das Mitglied steht (bei geerbten die Vorfahrin).
    pub von: String,
}

#[derive(Debug, Clone)]
pub(crate) struct MitgliedFund {
    pub klasse: String,
    pub mitglieder: Vec<Mitglied>,
}

thread_local! {
    /// `Some(None)`, solange `mitglied_fund_sammeln` laeuft und die Marke
    /// noch nicht gesehen ist; danach `Some(Some(fund))`.
    static MITGLIED_FUND: std::cell::RefCell<Option<Option<MitgliedFund>>> =
        const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// Je Methodenaufruf mit bekannter Klasse: (Zeile der gemergten Quelle,
    /// Methode, Klasse, in der sie steht, Parameternamen) -- solange
    /// `methoden_aufrufe_sammeln` laeuft.
    static METHODEN_AUFRUFE: std::cell::RefCell<Option<Vec<(u32, String, String, Vec<String>)>>> =
        const { std::cell::RefCell::new(None) };
}

/// Den Compiler `f` laufen lassen und alle Methodenaufrufe einsammeln, deren
/// Klasse er kennt.
pub(crate) fn methoden_aufrufe_sammeln(f: impl FnOnce()) -> Vec<(u32, String, String, Vec<String>)> {
    METHODEN_AUFRUFE.with(|a| *a.borrow_mut() = Some(Vec::new()));
    f();
    METHODEN_AUFRUFE.with(|a| a.borrow_mut().take()).unwrap_or_default()
}

/// Den Compiler `f` laufen lassen und festhalten, welche Klasse vor
/// `.MITGLIED_MARKE` steht -- `None`, wenn er es nicht weiss.
pub(crate) fn mitglied_fund_sammeln(f: impl FnOnce()) -> Option<MitgliedFund> {
    MITGLIED_FUND.with(|h| *h.borrow_mut() = Some(None));
    f();
    MITGLIED_FUND.with(|h| h.borrow_mut().take()).flatten()
}

/// Den Compiler `f` laufen lassen und die Typ-Hinweise einsammeln, die dabei
/// anfallen (FOR-EACH-Variablen).
pub(crate) fn typ_hinweise_sammeln(f: impl FnOnce()) -> Vec<(u32, String, String)> {
    TYP_HINWEISE.with(|h| *h.borrow_mut() = Some(Vec::new()));
    f();
    TYP_HINWEISE.with(|h| h.borrow_mut().take()).unwrap_or_default()
}

/// `dhrt --typen`: je Zeile die uebersetzten Ausdruecke mit ihrem Typ, nach
/// Zeilen geordnet (uebersetzt wird Klassen, Funktionen, Hauptprogramm --
/// nicht in Quelltext-Reihenfolge). `?` heisst: der Compiler weiss es nicht.
fn typen_ausgeben(mut liste: Vec<(u32, String, String)>, herkunft: &[crate::preprocess::Herkunft],
                  haupt: &str) {
    liste.sort_by_key(|e| e.0);
    for (zeile, was, typ) in liste {
        println!("{}: {} -> {}", crate::preprocess::stelle(herkunft, zeile, haupt), was, typ);
    }
}

/// Ein Ausdruck in einer Zeile fuer `dhrt --typen` -- zum Wiedererkennen,
/// kein Quelltext.
fn ausdruck_kurz(n: &Node) -> String {
    match n {
        Node::NumberLit(NumV::Int(i)) => i.to_string(),
        Node::NumberLit(NumV::Float(f)) => format!("{:?}", f),
        Node::StringLit(s) => format!("{:?}", s.chars().take(12).collect::<String>()),
        Node::BoolLit(b) => if *b { "TRUE".into() } else { "FALSE".into() },
        Node::NilLit => "NIL".into(),
        Node::Identifier(x) => x.clone(),
        Node::BinaryOp { op, left, right } =>
            format!("({} {} {})", ausdruck_kurz(left), op.to_uppercase(), ausdruck_kurz(right)),
        Node::UnaryOp { op, operand } => format!("{}{}", op.to_uppercase(), ausdruck_kurz(operand)),
        Node::Call { callee, args } => format!("{}({})", ausdruck_kurz(callee),
            args.iter().map(ausdruck_kurz).collect::<Vec<_>>().join(", ")),
        Node::MemberAccess { target, name } => format!("{}.{}", ausdruck_kurz(target), name),
        Node::IndexAccess { target, indices } => format!("{}[{}]", ausdruck_kurz(target),
            indices.iter().map(ausdruck_kurz).collect::<Vec<_>>().join(", ")),
        Node::New { class_name, .. } => format!("NEW {}()", class_name),
        Node::TernaryExpr { cond, then_expr, else_expr } => format!("IIF({}, {}, {})",
            ausdruck_kurz(cond), ausdruck_kurz(then_expr), ausdruck_kurz(else_expr)),
        Node::NamedArg { name, value } => format!("{}: {}", name, ausdruck_kurz(value)),
        andere => {
            let d = format!("{:?}", andere);
            d.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("?").to_string()
        }
    }
}

fn unwrap_stmt(n: &Node) -> &Node {
    match n {
        Node::Stmt { body, .. } => body,
        other => other,
    }
}

/// Top-Level-Namen eines Statements mit ihrer Art ("var" | "eine CONST" |
/// "ein ENUM") -- fuer die Namens-Kollisionspruefung in collect_globals.
/// Die Anweisungslisten INNERHALB einer Anweisung, die noch zum globalen
/// Gueltigkeitsbereich gehoeren.
///
/// SUB/FUNCTION/CLASS sind bewusst NICHT dabei: die machen einen eigenen
/// Bereich auf, ihre `DIM`s bekommen lokale Plaetze. Wuerden sie hier
/// mitlaufen, belegte jedes Funktions-Local zusaetzlich einen globalen Platz.
fn globale_unterbloecke(n: &Node) -> Vec<&Vec<Node>> {
    match n {
        Node::If { then_block, elseif_branches, else_block, .. } => {
            let mut v: Vec<&Vec<Node>> = vec![then_block, else_block];
            for (_, b) in elseif_branches { v.push(b); }
            v
        }
        Node::Select { cases, else_block, .. } => {
            let mut v: Vec<&Vec<Node>> = vec![else_block];
            for (_, _, b) in cases { v.push(b); }
            v
        }
        Node::While { body, .. } | Node::For { body, .. } | Node::ForEach { body, .. }
        | Node::Repeat { body, .. } | Node::With { body, .. } => vec![body],
        Node::Try { body, catch_block, finally_block, .. } =>
            vec![body, catch_block, finally_block],
        _ => vec![],
    }
}

fn collect_global_names(n: &Node) -> Vec<(String, &'static str)> {
    match n {
        Node::Dim { name, .. } => vec![(name.clone(), "var")],
        Node::MultiDim { dims } => dims.iter().filter_map(|d| {
            if let Node::Dim { name, .. } = d { Some((name.clone(), "var")) } else { None }
        }).collect(),
        Node::For { var, .. } => vec![(var.clone(), "var")],
        Node::Const { name, .. } => vec![(name.clone(), "eine CONST")],
        Node::EnumDecl { name, .. } => vec![(name.clone(), "ein ENUM")],
        _ => vec![],
    }
}

/// Die CONST eines Rumpfs. Jeder Zweig (THEN, ELSE, CASE, CATCH ...) sieht,
/// was vor ihm angelegt wurde, aber nicht, was der Zweig daneben anlegt.
fn konstanten_im_rumpf(body: &[Node]) -> KonstRumpf {
    fn gehe(stmts: &[Node], mut offen: HashMap<String, u32>,
            alle: &mut std::collections::HashSet<String>, aus: &mut KonstRumpf) {
        for s in stmts {
            let n = unwrap_stmt(s);
            if let Node::Const { name, .. } = n {
                if !alle.insert(name.clone()) { aus.mehrfach.insert(name.clone()); }
                let zeile = stmt_line(s);
                match offen.get(name) {
                    Some(&erste) => aus.doppelt.push((name.clone(), erste, zeile)),
                    None => { offen.insert(name.clone(), zeile); }
                }
            }
            for blk in globale_unterbloecke(n) { gehe(blk, offen.clone(), alle, aus); }
        }
    }
    let mut aus = KonstRumpf::default();
    gehe(body, HashMap::new(), &mut Default::default(), &mut aus);
    aus
}

fn konst_ziel_msg(name: &str) -> String {
    format!("Zuweisung an die Konstante '{}' -- eine CONST behaelt ihren Wert. Was sich aendern soll, ist eine Variable (DIM).", name)
}

/// Einheitliche Meldung bei Namens-Kollision (mit Hinweis auf die
/// Gross-/Kleinschreibungs-Unabhaengigkeit -- der nicht-offensichtliche Teil).
fn name_clash_msg(name: &str, a: &str, b: &str) -> String {
    format!("Namens-Kollision: '{}' ist zugleich {} und {} -- das geht nicht, \
             weil Drachenhauch Gross-/Kleinschreibung ignoriert. Benenne eines um.",
            name, a, b)
}

fn node_name(n: &Node) -> &'static str {
    match n {
        Node::For { .. } => "For", Node::ForEach { .. } => "ForEach",
        Node::SubDecl { .. } => "SubDecl", Node::FunctionDecl { .. } => "FunctionDecl",
        Node::ClassDecl { .. } => "ClassDecl", Node::Select { .. } => "Select",
        Node::IndexAccess { .. } => "IndexAccess", Node::IndexAssign { .. } => "IndexAssign",
        Node::MemberAccess { .. } => "MemberAccess", Node::MemberAssign { .. } => "MemberAssign",
        Node::TupleLit { .. } => "TupleLit", Node::ArrayLit(..) => "ArrayLit",
        Node::TupleAssign { .. } => "TupleAssign",
        Node::ListComp { .. } => "ListComp", Node::DictComp { .. } => "DictComp",
        Node::SetComp { .. } => "SetComp", Node::With { .. } => "With",
        Node::Try { .. } => "Try", Node::Throw { .. } => "Throw",
        Node::Data { .. } => "Data", Node::Read { .. } => "Read",
        Node::Restore => "Restore", Node::EnumDecl { .. } => "EnumDecl",
        Node::Input { .. } => "Input", Node::New { .. } => "New",
        Node::SliceAccess { .. } => "SliceAccess", Node::Yield(_) => "Yield",
        Node::IsTyp { .. } => "IsTyp",
        Node::MapLit { .. } => "MapLit",
        Node::TernaryExpr { .. } => "TernaryExpr", Node::Return(_) => "Return",
        Node::Lambda { .. } => "Lambda",
        _ => "?",
    }
}

/// AST -> `.dhc`-JSON. `external_types` sind die von importierten Modulen
/// registrierten Typ-Namen (lowercase) -- damit `DIM x AS VEC2` & Co. nach
/// `IMPORT "vec2"` kompilieren. `builtin_aliases` sind `(alias, modul)`-Paare
/// fuer `IMPORT "json" AS j` (Builtin-Namen-Rueckabbildung). Beide aus
/// preprocess::compile_env. Fehler bei nicht unterstuetzten Konstrukten.
/// Uebersetzt ein Programm ins .dhc-JSON (fuer `--export`, `--dumpbc`, `--check`).
pub fn compile_to_dhc(ast: &Node, external_types: &std::collections::HashSet<String>,
                      builtin_aliases: &[(String, String)],
                      importierte_module: &std::collections::HashSet<String>,
                      herkunft: &[crate::preprocess::Herkunft], haupt: &str)
    -> Result<(Value, Vec<(u32, String)>), (u32, String)> {
    let (c, data, warnings) = uebersetzen(ast, external_types, builtin_aliases, importierte_module, herkunft, haupt)?;
    Ok((c.finish(data), warnings))
}

/// Uebersetzt ein Programm direkt fuer die VM -- ohne das JSON erst zu bauen
/// und dann wieder zu zerlegen (`dhrt run`, `dhrt call`).
pub fn compile_to_program(ast: &Node, external_types: &std::collections::HashSet<String>,
                          builtin_aliases: &[(String, String)],
                          importierte_module: &std::collections::HashSet<String>,
                          herkunft: &[crate::preprocess::Herkunft], haupt: &str)
    -> Result<(crate::model::Program, Vec<(u32, String)>), (u32, String)> {
    let (c, data, warnings) = uebersetzen(ast, external_types, builtin_aliases, importierte_module, herkunft, haupt)?;
    Ok((c.finish_direkt(data), warnings))
}

thread_local! {
    /// Die Fehler hinter dem ersten aus `spaete_fehler` -- `--check` holt sie
    /// nach dem gescheiterten Uebersetzen ab (`weitere_fehler`).
    static WEITERE_FEHLER: std::cell::RefCell<Vec<(u32, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// Die weiteren Fehler des letzten gescheiterten Uebersetzens (und leert sie).
pub fn weitere_fehler() -> Vec<(u32, String)> {
    WEITERE_FEHLER.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

#[allow(clippy::type_complexity)]
fn uebersetzen(ast: &Node, external_types: &std::collections::HashSet<String>,
               builtin_aliases: &[(String, String)],
               importierte_module: &std::collections::HashSet<String>,
               herkunft: &[crate::preprocess::Herkunft], haupt: &str)
    -> Result<(Compiler, Vec<Value>, Vec<(u32, String)>), (u32, String)> {
    WEITERE_FEHLER.with(|w| w.borrow_mut().clear());
    let stmts = match ast {
        Node::Program { statements } => statements,
        _ => return Err((0, "Erwartet Program-Knoten".into())),
    };
    // Funktionen / Klassen / Hauptprogramm trennen.
    // (Deklaration, gemergte Zeile) -- die Zeile braucht die Kollisions-
    // Meldung, um BEIDE Stellen nennen zu koennen (WP I.4).
    let mut fn_decls: Vec<(&Node, u32)> = vec![];
    let mut cls_decls: Vec<(&Node, u32)> = vec![];
    let mut ffi_decls: Vec<(&Node, u32)> = vec![];
    let mut lage_decls: Vec<(&Node, u32)> = vec![];
    let mut main_stmts: Vec<&Node> = vec![];
    for s in stmts {
        // Top-Level-Decls sind in Stmt gewrappt -> fuer fn/cls den inneren Knoten
        // ablegen (downstream matcht Node::FunctionDecl/ClassDecl direkt). Main-
        // Statements bleiben GEWRAPPT, damit stmt() die Quell-Zeile setzt.
        match unwrap_stmt(s) {
            Node::SubDecl { .. } | Node::FunctionDecl { .. } =>
                fn_decls.push((unwrap_stmt(s), stmt_line(s))),
            Node::ClassDecl { .. } => cls_decls.push((unwrap_stmt(s), stmt_line(s))),
            Node::DeclareLib { .. } => ffi_decls.push((unwrap_stmt(s), stmt_line(s))),
            Node::StructLayout { .. } => lage_decls.push((unwrap_stmt(s), stmt_line(s))),
            _ => main_stmts.push(s),
        }
    }
    let main_owned: Vec<Node> = main_stmts.iter().map(|s| (*s).clone()).collect();
    let mut c = Compiler::new(external_types.clone(), builtin_aliases.to_vec(),
                              importierte_module.clone());
    c.herkunft = herkunft.to_vec();
    c.haupt = haupt.to_string();
    // Struct-Namen vor dem Slot-Pre-Pass kennen (Structs bekommen keinen Slot).
    for (cd, _) in &cls_decls {
        if let Node::ClassDecl { name, is_struct: true, .. } = cd {
            c.struct_names.insert(name.clone());
        }
    }
    // Kompilier-Schritte in einer IIFE -- so koennen wir bei Err die in `stmt()`
    // gemerkte Quell-Zeile (c.err_line) anhaengen. `finish` (konsumiert c) +
    // collect_data laufen erst danach auf dem Ok-Pfad.
    let mut data = Vec::new();
    let outcome: Result<(), String> = (|| {
        // Die Lagen zuerst: DIM, Parameter und DECLARE-Zeilen nennen sie.
        if !lage_decls.is_empty() {
            let roh: Vec<(String, Option<u32>, Vec<crate::cstruct::RohFeld>)> = lage_decls.iter()
                .filter_map(|(n, _)| match n {
                    Node::StructLayout { name, pack, felder } => Some((name.clone(), *pack, felder.clone())),
                    _ => None,
                }).collect();
            for (i, (n, _, _)) in roh.iter().enumerate() {
                let klasse = cls_decls.iter().any(|(cd, _)| matches!(cd, Node::ClassDecl { name, .. } if name.eq_ignore_ascii_case(n)));
                if roh[..i].iter().any(|(m, _, _)| m.eq_ignore_ascii_case(n)) || klasse {
                    c.err_line = lage_decls[i].1;
                    return Err(format!("STRUCT {} ist zweimal deklariert -- eines von beiden umbenennen", n));
                }
            }
            match crate::cstruct::lagen_rechnen(&roh) {
                Ok(l) => c.lagen = l,
                Err(e) => {
                    // Die Zeile des Structs, den die Meldung nennt.
                    c.err_line = lage_decls.iter().zip(&roh)
                        .find(|(_, (n, _, _))| e.contains(&format!("STRUCT {} ", n)) || e.contains(&format!("STRUCT {}:", n)))
                        .map(|((_, z), _)| *z).unwrap_or(lage_decls[0].1);
                    return Err(e);
                }
            }
        }
        c.collect_globals(&main_owned)?;
        // Klassen-Statics bekommen einen Slot.
        for (cd, _) in &cls_decls {
            if let Node::ClassDecl { name, statics, .. } = cd {
                if !statics.is_empty() {
                    // Review-Fund: alloc_slot() macht bei einer Kollision
                    // (z.B. eine globale DIM/CONST/ENUM mit demselben Namen)
                    // STILLSCHWEIGEND nichts (HashMap::entry().or_insert()
                    // behaelt den bestehenden Slot) -- die Klassen-Statics
                    // haetten sich lautlos denselben Speicherplatz wie diese
                    // globale Variable geteilt, statt eines klaren Fehlers.
                    if c.global_slots.contains_key(name) {
                        return Err(format!(
                            "Namens-Kollision: Klasse '{}' hat STATIC-Member, \
                             aber '{}' ist bereits als globale Variable/CONST/ENUM \
                             belegt -- benenne eines von beiden um.", name, name));
                    }
                    c.alloc_slot(name);
                }
            }
        }
        // Phase 1: Klassen registrieren (Felder/Methoden-Sigs/Properties).
        for (cd, line) in &cls_decls { c.register_class(cd, *line)?; }
        // Review-Fund: zyklische Vererbung (CLASS A EXTENDS B / CLASS B EXTENDS
        // A) wurde bisher klaglos akzeptiert und liess die MRO-Walker zur
        // Laufzeit (resolve_method/is_property/allocate_instance in vm.rs) in
        // eine Endlosschleife bzw. unbegrenztes Allozieren laufen. Hier einmalig
        // nach der Registrierungsphase pruefen, solange alle Klassen bekannt sind.
        for (name, ci) in &c.classes {
            let mut seen = std::collections::HashSet::new();
            seen.insert(name.clone());
            let mut cur = ci.parent_name.clone();
            while !cur.is_empty() {
                if !seen.insert(cur.clone()) {
                    return Err(format!(
                        "Zyklische Vererbung: '{}' erscheint zweimal in der EXTENDS-Kette ab Klasse '{}'",
                        cur, name));
                }
                cur = match c.classes.get(&cur) {
                    Some(parent_ci) => parent_ci.parent_name.clone(),
                    None => break,
                };
            }
        }
        c.geerbte_felder_pruefen(&cls_decls)?;
        let reihe: Vec<(String, u32)> = cls_decls.iter().filter_map(|(cd, z)| match cd {
            Node::ClassDecl { name, .. } => Some((name.clone(), *z)),
            _ => None,
        }).collect();
        c.schnittstellen_pruefen(&reihe)?;
        // Selbstreferenzierende Structs (STRUCT N : DIM next AS N, direkt oder
        // ueber eine Kette anderer Structs -- auch als Array-Feld, das array-
        // gebackte Feld ruft pro Element ebenfalls element_default/
        // allocate_instance auf) wuerden allocate_instance in vm.rs ebenso
        // endlos rekursieren lassen (Struct-Groesse waere unendlich).
        fn struct_field_cycle(classes: &HashMap<String, ClassInfo>, name: &str, stack: &mut Vec<String>) -> bool {
            if stack.iter().any(|s| s == name) { return true; }
            let Some(ci) = classes.get(name) else { return false; };
            if !ci.is_struct { return false; }
            stack.push(name.to_string());
            let hit = ci.fields.iter().any(|fd| struct_field_cycle(classes, &fd.type_name, stack));
            stack.pop();
            hit
        }
        for (name, ci) in &c.classes {
            if ci.is_struct {
                let mut stack = Vec::new();
                if struct_field_cycle(&c.classes, name, &mut stack) {
                    return Err(format!(
                        "Struct '{}' referenziert sich selbst (direkt oder ueber andere Structs) -- unendliche Groesse",
                        name));
                }
            }
        }
        // Eine Methode, die eine geerbte GLEICHEN Namens mit einer anderen Zahl
        // von Parametern ueberschreibt, ersetzt sie still -- gefunden am
        // Studio-Beispiel: `SUB zeigen(kid)` in einem Fenster verdeckte das
        // geerbte `Zeigen()` (Gross-/Kleinschreibung zaehlt nicht), und der
        // Aufruf ohne Argument brach erst zur Laufzeit ab.
        for (cd, cline) in &cls_decls {
            let Node::ClassDecl { name: cname, methods, .. } = cd else { continue };
            let parent = c.classes.get(cname).map(|ci| ci.parent_name.clone()).unwrap_or_default();
            if parent.is_empty() { continue; }
            for m in methods {
                let (mname, _, body, _, _) = fn_parts(m);
                // Init ist der Konstruktor: eigene Parameter je Klasse sind dort Absicht.
                if mname.starts_with("__") || mname == "init" { continue; }
                let Some(eigen) = c.classes.get(cname).and_then(|ci| ci.method_sigs.get(mname)) else { continue };
                let Some(geerbt) = c.find_method_sig(&parent, mname) else { continue };
                // Die Zeile der Kopfzeile: eine vor der ersten Anweisung.
                let zeile = body.iter().find_map(|s| match s { Node::Stmt { line, .. } => Some(line.saturating_sub(1)), _ => None })
                    .unwrap_or(*cline);
                let mut wo = parent.clone();
                while let Some(ci) = c.classes.get(&wo) {
                    if ci.method_sigs.contains_key(mname) || ci.parent_name.is_empty() { break; }
                    wo = ci.parent_name.clone();
                }
                if eigen.n_params == geerbt.n_params {
                    // Gleiche Parameterzahl: gewollt ueberschrieben -- ausser
                    // die Schreibweise weicht ab (`SUB zeigen()` im Fenster
                    // ersetzte still `Zeigen()` der Studio-Laufzeit, gefunden
                    // mit der Kuehlschrank-App). Das sieht erst der Quelltext:
                    // hier ein Kandidat mit der Zeile der geerbten Methode,
                    // lsp::verdeckung_filtern vergleicht die beiden Koepfe.
                    // Die Zeilen der beiden CLASS-Koepfe: ein leerer Rumpf
                    // (`SUB Zeigen()` ... `END SUB`) verraet seine eigene nicht.
                    let eltern = cls_decls.iter().find_map(|(d, z)| match d {
                        Node::ClassDecl { name, .. } if *name == wo => Some(*z),
                        _ => None,
                    });
                    if let Some(ez) = eltern {
                        c.warnings.push((*cline, format!("{}{}|{}|{}|{}", SCHREIBWEISE_KANDIDAT, mname, Compiler::typ_klartext(cname), Compiler::typ_klartext(&wo), ez)));
                    }
                    continue;
                }
                c.warnings.push((zeile, format!(
                    "Methode '{}' in {} ueberschreibt '{}' aus {} -- dort mit {} Parameter(n), hier mit {} (Gross-/Kleinschreibung zaehlt nicht). Jeder Aufruf der geerbten Methode landet jetzt hier. Ist eine eigene Methode gemeint, einen anderen Namen vergeben.",
                    mname, Compiler::typ_klartext(cname), mname, Compiler::typ_klartext(&wo), geerbt.n_params, eigen.n_params)));
            }
        }
        // Phase 2/3: Funktions-Stubs + -Bodies (Forward-Refs/Rekursion).
        for (d, line) in &fn_decls { c.register_stub(d, *line)?; }
        for (d, line) in &ffi_decls { c.register_ffi(d, *line)?; }
        for (d, _) in &fn_decls { c.compile_function(d)?; }
        // Phase 4: Methoden kompilieren.
        for (cd, _) in &cls_decls { c.compile_class_methods(cd)?; }
        // Phase 5: Hauptprogramm (Klassen-Statics zuerst hoisten).
        for (cd, _) in &cls_decls { c.emit_class_statics(cd)?; }
        for s in &main_owned { c.stmt(s)?; }
        c.ctx.emit(oc::HALT, Value::Null);
        let haupt = std::mem::take(&mut c.ctx.grenz_warnungen);
        let frei = std::mem::take(&mut c.ctx.grenz_frei);
        for (z, n, t) in haupt { if !frei.contains(&n) { c.warnings.push((z, t)); } }
        collect_data(stmts, &mut data)?;
        Ok(())
    })();
    let outcome = match outcome {
        Ok(()) if !c.spaete_fehler.is_empty() => {
            let mut alle = std::mem::take(&mut c.spaete_fehler);
            let erster = alle.remove(0);
            WEITERE_FEHLER.with(|w| *w.borrow_mut() = alle);
            c.err_line = erster.0;
            Err(erster.1)
        }
        o => o,
    };
    match outcome {
        Ok(()) => {
            // Erst JETZT -- vorher weiss niemand, ob ein Name weiter unten
            // noch deklariert wird.
            c.warn_unbekannte_namen();
            let warnings = std::mem::take(&mut c.warnings);
            if let Some(liste) = c.typen_liste.take() {
                typen_ausgeben(liste, &c.herkunft, &c.haupt);
            }
            Ok((c, data, warnings))
        }
        Err(msg) => Err((c.err_line, msg)),
    }
}

#[cfg(test)]
mod arity_tests {
    use super::parse_arity;

    #[test]
    fn normale_parameterliste() {
        assert_eq!(parse_arity("ABS(v: Zahl)"), Some((1, 1)));
        assert_eq!(parse_arity("RGB(r: INTEGER, g: INTEGER, b: INTEGER)"), Some((3, 3)));
        assert_eq!(parse_arity("PLOTS(xs, ys, farbe [, anzahl])"), Some((3, 4)));
        assert_eq!(parse_arity("MODEL_INSTANCED(handle, mats [, tint [, anzahl]])"), Some((2, 4)));
        assert_eq!(parse_arity("AUDIO_MUSIC_PLAY([loops[, fade_in_ms[, easing$]]])"), Some((0, 3)));
    }

    #[test]
    fn bereichs_und_stueckangaben() {
        assert_eq!(parse_arity("ARC(6..8 Argumente)"), Some((6, 8)));
        assert_eq!(parse_arity("GUI_SPLITTER(7 Argumente)"), Some((7, 7)));
    }

    #[test]
    fn rueckgabetyp_haengt_hinten_dran() {
        assert_eq!(parse_arity("PHYS2D_IS_DYNAMIC(w, idx) AS BOOLEAN"), Some((2, 2)));
        assert_eq!(parse_arity("VEC3_NEW(x, y, z) -> VEC3"), Some((3, 3)));
    }

    #[test]
    fn vorgabewerte_und_beliebig_viele() {
        // `= wert` markiert einen optionalen Parameter ...
        assert_eq!(parse_arity("NET_TCP_LISTEN(port: INTEGER, bind_addr: STRING = \"\")"),
                   Some((1, 2)));
        // ... und `...` heisst "beliebig viele", zaehlt selbst aber nicht mit.
        assert_eq!(parse_arity("PATHJOIN(a, b, ...) AS STRING"), Some((2, usize::MAX)));
    }

    #[test]
    fn ohne_argumente_und_offene_listen() {
        assert_eq!(parse_arity("DELTA()"), Some((0, 0)));
        assert_eq!(parse_arity("BILLBOARD(*args)"), None);      // absichtlich offen
        assert_eq!(parse_arity("kein_klammer_paar"), None);
    }

    #[test]
    fn parameter_mit_namen_vorgaben_und_optionalen() {
        use super::signatur_params;
        let (p, var) = signatur_params("CHART_ZONE(chart, from: FLOAT, to: FLOAT, color: INTEGER, name: STRING = \"a, b\")").unwrap();
        assert!(!var);
        let namen: Vec<&str> = p.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(namen, ["chart", "from", "to", "color", "name"]);
        assert_eq!(p[4].vorgabe.as_deref(), Some("\"a, b\""));
        assert!(p[4].optional && !p[3].optional);
        let (p, _) = signatur_params("ARC(x1, y1, x2, y2, start_rad, end_rad[, color[, width]])").unwrap();
        assert_eq!(p.iter().filter(|x| x.optional).count(), 2);
        let (p, var) = signatur_params("APPENDFILE(path$, text$ [, encoding$], ...)").unwrap();
        assert!(var);
        assert_eq!(p[2].name, "encoding");
        assert_eq!(p[2].anzeige, "encoding$");
        assert!(signatur_params("BILLBOARD(*args)").is_none());
        assert!(signatur_params("GUI_RULE(2..5 Argumente)").is_none());
    }

    /// Die haeufigsten deutschen Parameternamen vor 2026-11-18 -- keiner soll
    /// zurueckkommen.
    const DEUTSCH: &[&str] = &["farbe", "pfad", "breite", "hoehe", "wert", "werte", "anzahl", "text_oder_puffer",
        "zeile", "spalte", "bild", "puffer", "titel", "groesse", "winkel", "dauer", "zeit", "ziel", "quelle",
        "datei", "kanal", "taste", "fenster", "schrift", "kodierung", "schluessel", "eintrag", "knopf", "von",
        "bis", "an", "aus", "neu", "art", "modus", "typ", "stil", "seite", "inhalt", "faktor", "rand", "links",
        "rechts", "oben", "unten", "mitte", "laenge", "muster", "ebene", "diagramm", "reihe", "punkt", "zahl"];

    /// Jede Signatur im Index nennt brauchbare Namen: ein Name je Parameter,
    /// keiner doppelt, englisch geschrieben. Seit benannte Argumente an
    /// Builtins gehen, sind sie Schnittstelle (`docs/builtins-namen.md`).
    #[test]
    fn index_signaturen_nennen_eindeutige_namen() {
        let mut fehler = Vec::new();
        for (n, sig, _) in super::builtin_eintraege() {
            let inner_offen = sig.contains("*args") || sig.contains("Argument");
            let Some((p, _)) = super::signatur_params(sig) else {
                if !inner_offen { fehler.push(format!("{}: unlesbar: {}", n, sig)); }
                continue;
            };
            let mut gesehen = std::collections::HashSet::new();
            for x in &p {
                if !gesehen.insert(x.name.clone()) { fehler.push(format!("{}: '{}' doppelt", n, x.name)); }
                if DEUTSCH.contains(&x.name.as_str()) {
                    fehler.push(format!("{}: '{}' ist deutsch", n, x.name));
                }
                // Umschriebene Umlaute verraten ein deutsches Wort (`qu` ist
                // englisch: frequency, request).
                let ohne_qu = x.name.replace("qu", "");
                if ["ae", "oe", "ue"].iter().any(|u| ohne_qu.contains(u))
                    && !["value", "true", "blue", "due", "toe", "continue", "goes", "cue", "aes", "glue"]
                        .iter().any(|w| ohne_qu.contains(w)) {
                    fehler.push(format!("{}: '{}' sieht deutsch aus", n, x.name));
                }
            }
        }
        assert!(fehler.is_empty(), "{}", fehler.join("\n"));
    }
}

/// Der Typ eines DECLARE-Parameters fuer Meldungen: das Typwort, bei einem
/// Struct als Wert sein Name.
fn ffi_typ_anzeige(d: &FfiDecl, i: usize) -> String {
    if d.arten.get(i) == Some(&'x') {
        if let Ok(sig) = crate::ffi::signatur_lesen(&d.signatur) {
            if let Some(s) = sig.params.get(i).and_then(|p| crate::ffi::struct_lesen(&p.rr)) {
                return s.name.to_uppercase();
            }
        }
    }
    crate::ffi::typ_name(d.arten.get(i).copied().unwrap_or('q')).to_string()
}
