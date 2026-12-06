//! Eigene Module fuer Drachenhauch in Rust -- ohne die Laufzeit neu zu bauen.
//!
//! Ein Modul ist eine dynamische Bibliothek (`.dll`, `.so`, `.dylib`), die
//! eine Funktion `dh_modul_v1` hat. `IMPORT "name"` laedt sie (neben dem
//! Programm, in `pakete/name/` oder in den Bibliothekspfaden), und ihre Befehle
//! verhalten sich wie eingebaute: der Compiler prueft die Argumentzahl nach
//! der Signatur, benannte Argumente gehen, Handles tragen ihre Art
//! (`DIM c AS COUNTER`, `TYPEOF`, `IS`), und ein freigegebenes Handle meldet
//! sich mit dem Satz, den jedes eingebaute auch sagt.
//!
//! Die Schnittstelle ist C (`#[repr(C)]`, `extern "C"`), damit sie nicht an
//! einer Rust-Fassung haengt; `drachenhauch_modul.h` beschreibt dieselbe fuer
//! C. Die Fassung `ABI` steigt nur, wenn sich daran etwas aendert -- eine
//! Laufzeit laedt nur Module ihrer Fassung (docs/stabilitaet.md).
//!
//! ```ignore
//! use drachenhauch_modul::{befehl, modul, art, Ruf, Fehler};
//!
//! fn verdoppeln(r: &mut Ruf) -> Result<(), Fehler> {
//!     let n = r.ganz(0)?;
//!     r.gib_ganz(n * 2);
//!     Ok(())
//! }
//!
//! modul!("rechnen",
//!     befehle: [befehl!("RECHNEN_DOUBLE", "RECHNEN_DOUBLE(n: INTEGER) AS INTEGER", verdoppeln)],
//!     arten: []);
//! ```
//!
//! Ausfuehrlich: `docs/module-eigene.md`, ein ganzes Beispiel:
//! `examples/counter.rs`.

use std::ffi::{c_char, c_void};

/// Die Fassung der Schnittstelle. Sie waechst nur hinten an: eine Laufzeit
/// laedt jedes Modul, dessen `abi` nicht groesser ist als ihre, und
/// `DhApi::abi` sagt dem Modul, wie viel die Laufzeit kann -- wer eine
/// Funktion braucht, die erst mit Fassung n dazukam, fragt `api.abi >= n`
/// (docs/intern/entwurf-module-2.md).
pub const ABI: u32 = 4;

/// Die Art eines Arguments (`DhArg::typ`).
pub mod typ {
    pub const NIL: u32 = 0;
    /// `ganz` ist 0 oder 1.
    pub const BOOLEAN: u32 = 1;
    /// `ganz`; auch eine Handle-Nummer kommt so an.
    pub const INTEGER: u32 = 2;
    /// `zahl`.
    pub const FLOAT: u32 = 3;
    /// `text`/`laenge`: UTF-8, ohne abschliessende Null, gueltig fuer die
    /// Dauer des Aufrufs.
    pub const STRING: u32 = 4;
    /// Alles andere (Objekt, Tupel ...): `text` nennt den Typ.
    pub const ANDERES: u32 = 5;
    /// Ab Schnittstelle 2: ein Feld, `ganz` = Zahl der Elemente; lesen mit
    /// `DhApi::element`. (Eine Laufzeit mit 1 meldet es als ANDERES.)
    pub const FELD: u32 = 6;
    /// Ab 2: eine MAP, `ganz` = Zahl der Eintraege; `schluessel`/`element`.
    pub const MAP: u32 = 7;
    /// Ab 2: ein BUFFER, `text`/`laenge` die Bytes (gueltig fuer den Aufruf).
    pub const BYTES: u32 = 8;
    /// Ab 2: eine Funktion des Programms (FUNCREF, Lambda, gebundene
    /// Methode); rufen mit `DhApi::rufen`, halten mit `funktion_halten` (3).
    pub const FUNKTION: u32 = 9;
    /// Ab 3, nur vom Modul zur Laufzeit (Argumente von `rufen` und
    /// `rufen_gehalten`): ein Handle des Moduls, `ganz` = Nummer, `_frei` =
    /// Art (Stelle in `DhModul::arten`). Im Programm kommt es als Handle
    /// seines Typs an. Was das Modul bekommt, bleibt INTEGER.
    pub const HANDLE: u32 = 10;
}

/// Ein Argument.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DhArg {
    pub typ: u32,
    pub _frei: u32,
    pub ganz: i64,
    pub zahl: f64,
    pub text: *const u8,
    pub laenge: usize,
}

/// Der laufende Aufruf -- gehoert der Laufzeit, das Modul reicht ihn nur
/// an die Funktionen von `DhApi` weiter.
#[repr(C)]
pub struct DhRuf {
    _privat: [u8; 0],
}

/// Was die Laufzeit dem Modul anbietet. Ein Modul ruft sie nur waehrend
/// eines Aufrufs und nur mit dessen `DhRuf`.
#[repr(C)]
pub struct DhApi {
    /// `ABI` der Laufzeit.
    pub abi: u32,
    pub gib_ganz: unsafe extern "C" fn(*mut DhRuf, i64),
    pub gib_zahl: unsafe extern "C" fn(*mut DhRuf, f64),
    pub gib_bool: unsafe extern "C" fn(*mut DhRuf, i32),
    pub gib_text: unsafe extern "C" fn(*mut DhRuf, *const u8, usize),
    /// Ein neues Handle der Art `art` (Stelle in `DhModul::arten`) fuer
    /// `zeiger`; die Laufzeit vergibt die Nummer und gibt es zurueck.
    pub gib_handle: unsafe extern "C" fn(*mut DhRuf, u32, *mut c_void),
    /// Der Zeiger hinter dem Handle am Argument `stelle` (ab 0) der Art
    /// `art`. NULL, wenn es keins ist -- dann ist der Fehler schon gesetzt
    /// (ungueltig, freigegeben, falsche Art), das Modul gibt nur 1 zurueck.
    pub handle: unsafe extern "C" fn(*mut DhRuf, usize, u32) -> *mut c_void,
    /// Das Handle am Argument `stelle` freigeben: die Laufzeit ruft
    /// `DhArt::frei` mit dem Zeiger und merkt sich einen Grabstein. 1 =
    /// freigegeben, 0 = war es schon (still), -1 = Fehler (gesetzt).
    pub handle_frei: unsafe extern "C" fn(*mut DhRuf, usize, u32) -> i32,
    /// Ein Fehler in eigenen Worten (UTF-8). Steht der Befehlsname nicht
    /// vorn, setzt die Laufzeit ihn davor.
    pub fehler: unsafe extern "C" fn(*mut DhRuf, *const u8, usize),
    /// Der Typfehler im Wortlaut der Laufzeit: `NAME: erwartet WAS (Arg n),
    /// erhalten TYP` (`was` als UTF-8, etwa "INTEGER").
    pub fehler_typ: unsafe extern "C" fn(*mut DhRuf, usize, *const u8, usize),
    // ---- ab Schnittstelle 2 (nur benutzen, wenn `abi >= 2`) ----
    /// Ein Ereignis ablegen -- aus JEDEM Faden, auch ausserhalb eines
    /// Aufrufs: Name des Moduls, Art (`"tick"`), Daten (Text), je UTF-8.
    /// Das Programm holt es mit `MODULE_EVENT_NEXT(modul)`. 1 = abgelegt,
    /// 0 = die Warteschlange war voll (das aelteste fiel weg), -1 = kein
    /// geladenes Modul dieses Namens. `DhApi` lebt so lange wie der Prozess;
    /// ein Modul darf den Zeiger aufheben.
    pub melden: unsafe extern "C" fn(*const u8, usize, *const u8, usize, *const u8, usize) -> i32,
    /// Element `i` des Felds (bzw. Wert des Eintrags `i` der MAP) am
    /// Argument `stelle` nach `aus`. 1 = da, 0 = Fehler (gesetzt). Ein Text
    /// darin gilt fuer die Dauer des Aufrufs.
    pub element: unsafe extern "C" fn(*mut DhRuf, usize, usize, *mut DhArg) -> i32,
    /// Schluessel des Eintrags `i` der MAP am Argument `stelle` (als STRING).
    pub schluessel: unsafe extern "C" fn(*mut DhRuf, usize, usize, *mut DhArg) -> i32,
    /// Ein Feld zurueckgeben: Elementart `typ` (INTEGER, FLOAT, BOOLEAN,
    /// STRING), `n` Werte.
    pub gib_feld: unsafe extern "C" fn(*mut DhRuf, u32, *const DhArg, usize),
    /// Eine MAP zurueckgeben: Werteart `typ`, `n` Schluessel (STRING) und Werte.
    pub gib_map: unsafe extern "C" fn(*mut DhRuf, u32, *const DhArg, *const DhArg, usize),
    /// Bytes als BUFFER zurueckgeben (kopiert).
    pub gib_bytes: unsafe extern "C" fn(*mut DhRuf, *const u8, usize),
    /// Die Funktion am Argument `stelle` mit `n` Argumenten rufen, ihr
    /// Ergebnis nach `aus` (einfache Werte; ein Text gilt fuer den Aufruf).
    /// Nur WAEHREND des eigenen Befehls und in seinem Faden. 1 = gelungen,
    /// 0 = Fehler (gesetzt -- auch ein Fehler in der Funktion selbst).
    /// Ein Befehl, der das tut, hat in seiner Signatur einen Parameter
    /// `AS FUNCREF` -- sonst liefe er im Maschinencode und saehe Globale,
    /// die der gerade haelt.
    pub rufen: unsafe extern "C" fn(*mut DhRuf, usize, *const DhArg, usize, *mut DhArg) -> i32,
    /// Breite und Hoehe des Bildes (IMAGE) am Argument `stelle`. 1 = da,
    /// 0 = Fehler (gesetzt; ohne Grafik: "gibt es in dieser Laufzeit nicht").
    pub bild_groesse: unsafe extern "C" fn(*mut DhRuf, usize, *mut i32, *mut i32) -> i32,
    /// Die Punkte als RGBA (Zeile fuer Zeile, Breite*Hoehe*4 Bytes) nach `ziel`.
    pub bild_lesen: unsafe extern "C" fn(*mut DhRuf, usize, *mut u8, usize) -> i32,
    /// Die Punkte aus `quelle` (RGBA, ebenso gross) in das Bild; es wird beim
    /// naechsten FLIP neu hochgeladen.
    pub bild_schreiben: unsafe extern "C" fn(*mut DhRuf, usize, *const u8, usize) -> i32,
    /// Ein neues Bild Breite x Hoehe aus RGBA zurueckgeben (ein IMAGE-Handle).
    pub gib_bild: unsafe extern "C" fn(*mut DhRuf, i32, i32, *const u8, usize) -> i32,
    // ---- ab Schnittstelle 3 (nur benutzen, wenn `abi >= 3`) ----
    /// Die Funktion am Argument `stelle` halten, ueber das Ende des Befehls
    /// hinaus. Eine Nummer > 0; 0 = Fehler (gesetzt). Eine Nummer wird nie
    /// neu vergeben.
    pub funktion_halten: unsafe extern "C" fn(*mut DhRuf, usize) -> u64,
    /// Eine gehaltene Funktion rufen, wie `rufen`: nur waehrend eines
    /// Befehls des Moduls und in seinem Faden. Der Befehl steht in
    /// `dh_modul_ruft_code` (Makro `ruft_code!`) oder hat einen Parameter
    /// `AS FUNCREF` -- sonst ist es ein Fehler. 1 = gelungen, 0 = Fehler.
    pub rufen_gehalten: unsafe extern "C" fn(*mut DhRuf, u64, *const DhArg, usize, *mut DhArg) -> i32,
    /// Eine gehaltene Funktion loslassen, aus jedem Faden (aus einem fremden
    /// wird es vorgemerkt und beim naechsten Befehl erledigt). 1 =
    /// losgelassen, 0 = unbekannt oder vorgemerkt.
    pub funktion_loslassen: unsafe extern "C" fn(u64) -> i32,
    /// Ein neues Handle der Art `art` fuer `zeiger` anlegen, OHNE es
    /// zurueckzugeben: die Nummer, -1 = Fehler (gesetzt).
    pub handle_anlegen: unsafe extern "C" fn(*mut DhRuf, u32, *mut c_void) -> i64,
    /// Das bestehende Handle `nr` der Art `art` zurueckgeben. 1 = gelungen,
    /// 0 = Fehler (ungueltig, freigegeben -- gesetzt).
    pub gib_handle_nr: unsafe extern "C" fn(*mut DhRuf, u32, i64) -> i32,
    /// Die Nummer des Handles der Art `art`, das auf `zeiger` zeigt; -1 =
    /// keins (kein Fehler).
    pub handle_suchen: unsafe extern "C" fn(*mut DhRuf, u32, *const c_void) -> i64,
    // ---- ab Schnittstelle 4 (nur benutzen, wenn `abi >= 4`) ----
    //
    // Verweise: Ab 4 traegt jeder `DhArg`, den die Laufzeit dem Modul gibt
    // (Argumente, `element`, Ergebnisse), in `_frei` einen Verweis > 0 auf
    // seinen Wert -- gueltig fuer die Dauer des Aufrufs. Gibt das Modul so
    // einen `DhArg` an eine der Funktionen unten zurueck, meint er genau
    // diesen Wert: ein Feld, eine MAP, ein Tupel, ein VEC2, ein Bild, ein
    // Objekt. Einfache Werte (BOOLEAN, INTEGER, FLOAT, STRING, NIL) gehen
    // auch ohne Verweis (`_frei` = 0), ebenso BYTES (`text`/`laenge`) und
    // Handles des Moduls (HANDLE). Aeltere Funktionen (`gib_feld` ...)
    // beachten `_frei` nicht.
    /// Einen eingebauten Befehl der Laufzeit rufen, beim Namen (UTF-8, jede
    /// Schreibweise, auch neue Namen und `$`): `IMAGE_SET_SMOOTH`,
    /// `TEXT_WIDTH`, `DRAW_LINE`, `VEC2` ... Das Ergebnis nach `aus` (mit
    /// Verweis). 1 = gelungen, 0 = Fehler (gesetzt). Ruft der Befehl
    /// Drachenhauch-Code (eine Funktion als Argument, `TIMER_UPDATE`,
    /// `GUI_UPDATE`, ein Befehl eines Moduls aus `ruft_code!`), muss der
    /// rufende Befehl selbst Code rufen duerfen (`AS FUNCREF` oder `ruft_code!`).
    pub befehl_rufen: unsafe extern "C" fn(*mut DhRuf, *const u8, usize, *const DhArg, usize, *mut DhArg) -> i32,
    /// Den Wert `wert` zurueckgeben -- einfach, Handle oder Verweis.
    pub gib_wert: unsafe extern "C" fn(*mut DhRuf, *const DhArg) -> i32,
    /// Ein Feld aus `n` Werten bauen (gemischt, verschachtelt, mit Verweisen);
    /// es kommt als Verweis nach `aus`.
    pub wert_feld: unsafe extern "C" fn(*mut DhRuf, *const DhArg, usize, *mut DhArg) -> i32,
    /// Eine MAP aus `n` Schluesseln (STRING) und Werten bauen, nach `aus`.
    pub wert_map: unsafe extern "C" fn(*mut DhRuf, *const DhArg, *const DhArg, usize, *mut DhArg) -> i32,
    /// Ein Tupel aus `n` Werten bauen, nach `aus` (`(a, b) = BEFEHL()`).
    pub wert_tupel: unsafe extern "C" fn(*mut DhRuf, *const DhArg, usize, *mut DhArg) -> i32,
    /// Element `i` des Felds, Tupels oder (Wert des Eintrags `i`) der MAP,
    /// auf die `quelle` verweist, nach `aus`. `ganz` von `quelle` nennt die
    /// Zahl der Elemente.
    pub wert_element: unsafe extern "C" fn(*mut DhRuf, *const DhArg, usize, *mut DhArg) -> i32,
    /// Schluessel des Eintrags `i` der MAP, auf die `quelle` verweist.
    pub wert_schluessel: unsafe extern "C" fn(*mut DhRuf, *const DhArg, usize, *mut DhArg) -> i32,
    /// Einen Wert ueber das Ende des Befehls hinaus halten (wie
    /// `funktion_halten`, fuer jeden Wert). Eine Nummer > 0; 0 = Fehler.
    /// Loslassen mit `funktion_loslassen`.
    pub wert_halten: unsafe extern "C" fn(*mut DhRuf, *const DhArg) -> u64,
    /// Einen gehaltenen Wert holen (mit Verweis) nach `aus`.
    pub wert_holen: unsafe extern "C" fn(*mut DhRuf, u64, *mut DhArg) -> i32,
}

/// Ein Befehl: 0 = gelungen, sonst Fehler (mit `fehler`/`fehler_typ` gesetzt).
pub type DhBefehlFn = unsafe extern "C" fn(*const DhApi, *mut DhRuf, *const DhArg, usize) -> i32;

/// Ein Befehl des Moduls. `name` gross (`COUNTER_NEW`), beginnt mit dem
/// Modulnamen und `_`; `signatur` wie im Befehlsverzeichnis der Laufzeit
/// (`COUNTER_NEW(start: INTEGER = 0) AS COUNTER`). Beide nullterminiert.
#[repr(C)]
pub struct DhBefehl {
    pub name: *const c_char,
    pub signatur: *const c_char,
    pub rufen: DhBefehlFn,
}

/// Eine Handle-Art: `name` gross (`COUNTER`) -- so heisst der Typ im
/// Programm --, `frei_befehl` der Befehl, der sie freigibt (fuer die
/// Meldung an einem Grabstein), `frei` gibt den Zeiger frei.
#[repr(C)]
pub struct DhArt {
    pub name: *const c_char,
    pub frei_befehl: *const c_char,
    pub frei: Option<unsafe extern "C" fn(*mut c_void)>,
}

/// Was `dh_modul_v1` liefert.
#[repr(C)]
pub struct DhModul {
    pub abi: u32,
    /// klein, wie im `IMPORT` (`counter`)
    pub name: *const c_char,
    pub befehle: *const DhBefehl,
    pub n_befehle: usize,
    pub arten: *const DhArt,
    pub n_arten: usize,
}

// Die Tafeln liegen in `static`s und zeigen nur auf andere `static`s.
unsafe impl Sync for DhBefehl {}
unsafe impl Sync for DhArt {}
unsafe impl Sync for DhModul {}

/// Der Name des Einstiegs, den die Laufzeit sucht.
pub const EINSTIEG: &[u8] = b"dh_modul_v1\0";

// ---- ab Schnittstelle 2: Hilfe und Meldungen (freiwillig) ----
//
// Ein eigener Einstieg `dh_modul_doku`, nicht ein Feld in `DhModul`: so
// bleibt die Tafel eines Moduls fuer 1 Byte fuer Byte, wie sie war, und ein
// Modul ohne Hilfe exportiert ihn einfach nicht.

/// Die Kurzbeschreibung eines Befehls fuer Hover, F1 und Vervollstaendigung,
/// deutsch und englisch (nullterminiert).
#[repr(C)]
pub struct DhDoku {
    pub name: *const c_char,
    pub de: *const c_char,
    pub en: *const c_char,
}

/// Eine Meldung des Moduls: deutsche Vorlage und englische, mit `{}` fuer
/// eingesetzte Stuecke -- wie `daten/meldungen.en.txt` der Laufzeit. Das
/// Modul meldet deutsch, die Laufzeit uebersetzt beim Ausgeben.
#[repr(C)]
pub struct DhMeldung {
    pub de: *const c_char,
    pub en: *const c_char,
}

/// Was `dh_modul_doku` liefert.
#[repr(C)]
pub struct DhDokuTafel {
    pub befehle: *const DhDoku,
    pub n_befehle: usize,
    pub meldungen: *const DhMeldung,
    pub n_meldungen: usize,
}

unsafe impl Sync for DhDoku {}
unsafe impl Sync for DhMeldung {}
unsafe impl Sync for DhDokuTafel {}

/// Der Name des Einstiegs fuer Hilfe und Meldungen.
pub const EINSTIEG_DOKU: &[u8] = b"dh_modul_doku\0";

// ---- ab Schnittstelle 3: Befehle, die gehaltene Funktionen rufen ----

/// Eine Liste von Namen (nullterminiert).
#[repr(C)]
pub struct DhNamen {
    pub namen: *const *const c_char,
    pub n: usize,
}

unsafe impl Sync for DhNamen {}

/// Der Name des Einstiegs, der die Befehle nennt, die Drachenhauch-Code
/// rufen, ohne einen Parameter `AS FUNCREF` zu haben (sie rufen gehaltene
/// Funktionen). Sie laufen nie als Maschinencode.
pub const EINSTIEG_RUFT_CODE: &[u8] = b"dh_modul_ruft_code\0";

// ---------------------------------------------------------------- bequem

/// Ein Bild als RGBA, Zeile fuer Zeile (Schnittstelle 2).
#[derive(Debug, Clone, PartialEq)]
pub struct Bild {
    pub breite: u32,
    pub hoehe: u32,
    /// breite * hoehe * 4 Bytes: Rot, Gruen, Blau, Deckkraft (255 = deckend).
    pub rgba: Vec<u8>,
}

/// Ab Schnittstelle 4: ein Wert der Laufzeit, den das Modul nicht selbst
/// aufmacht -- ein Feld, eine MAP, ein Tupel, ein VEC2, ein Objekt, eine
/// Funktion. Er gilt fuer die Dauer des Aufrufs; laenger mit `Ruf::halte_wert`.
#[derive(Debug, Clone, PartialEq)]
pub struct Verweis {
    typ: u32,
    nr: u32,
    anzahl: i64,
    art: String,
}

impl Verweis {
    /// Der Typ, wie das Programm ihn nennt (`ARRAY`, `MAP`, `VEC2`, `Tuple` ...).
    pub fn art(&self) -> &str { &self.art }
    /// Wie viele Elemente ein Feld, eine MAP oder ein Tupel hat (sonst 0).
    pub fn anzahl(&self) -> usize { self.anzahl.max(0) as usize }
}

/// Ein Wert in einem Feld oder einer MAP (Schnittstelle 2), ab 4 auch ein
/// Verweis auf einen Wert der Laufzeit.
#[derive(Debug, Clone, PartialEq)]
pub enum Wert {
    Nil,
    Bool(bool),
    Ganz(i64),
    Zahl(f64),
    Text(String),
    /// Etwas, das nicht hinueber geht (Objekt, Feld im Feld ...).
    Anderes,
    /// Ab Schnittstelle 3, nur an `rufe`/`rufe_gehalten`: ein Handle des
    /// Moduls (Art, Nummer) -- im Programm ein Handle seines Typs.
    Handle(u32, i64),
    /// Ab Schnittstelle 4: ein Wert der Laufzeit (Feld, MAP, Tupel, VEC2 ...).
    /// Kommt von `Ruf::laufzeit`, `wert`, `feld_bauen` ...; aeltere
    /// Laufzeiten liefern dafuer `Anderes`.
    Verweis(Verweis),
}

const LEER: DhArg = DhArg { typ: typ::NIL, _frei: 0, ganz: 0, zahl: 0.0, text: std::ptr::null(), laenge: 0 };

/// Der Fehler ist gesetzt; der Befehl gibt nur noch auf.
#[derive(Debug)]
pub struct Fehler;

/// Ein Aufruf, bequem: Argumente lesen, Ergebnis geben, Fehler melden.
pub struct Ruf<'a> {
    api: &'a DhApi,
    ruf: *mut DhRuf,
    args: &'a [DhArg],
}

impl<'a> Ruf<'a> {
    /// Fuer `befehl!` -- von Hand selten noetig.
    ///
    /// # Safety
    /// Die Zeiger kommen so, wie die Laufzeit sie dem Befehl gibt.
    pub unsafe fn neu(api: *const DhApi, ruf: *mut DhRuf, args: *const DhArg, n: usize) -> Ruf<'a> {
        let args = if n == 0 || args.is_null() { &[][..] } else { std::slice::from_raw_parts(args, n) };
        Ruf { api: &*api, ruf, args }
    }

    /// Wie viele Argumente kamen (fehlende optionale kommen nicht).
    pub fn anzahl(&self) -> usize { self.args.len() }

    /// Das Argument `i` (ab 0), wenn es da ist.
    pub fn arg(&self, i: usize) -> Option<&DhArg> { self.args.get(i) }

    fn typfehler(&self, i: usize, was: &str) -> Fehler {
        unsafe { (self.api.fehler_typ)(self.ruf, i, was.as_ptr(), was.len()) };
        Fehler
    }

    /// Ein INTEGER.
    pub fn ganz(&self, i: usize) -> Result<i64, Fehler> {
        match self.args.get(i) {
            Some(a) if a.typ == typ::INTEGER => Ok(a.ganz),
            _ => Err(self.typfehler(i, "INTEGER")),
        }
    }

    /// Ein INTEGER, oder `vorgabe`, wenn das Argument fehlt.
    pub fn ganz_oder(&self, i: usize, vorgabe: i64) -> Result<i64, Fehler> {
        if i >= self.args.len() { Ok(vorgabe) } else { self.ganz(i) }
    }

    /// Eine Zahl (INTEGER oder FLOAT).
    pub fn zahl(&self, i: usize) -> Result<f64, Fehler> {
        match self.args.get(i) {
            Some(a) if a.typ == typ::FLOAT => Ok(a.zahl),
            Some(a) if a.typ == typ::INTEGER => Ok(a.ganz as f64),
            _ => Err(self.typfehler(i, "Zahl")),
        }
    }

    /// Ein BOOLEAN.
    pub fn schalter(&self, i: usize) -> Result<bool, Fehler> {
        match self.args.get(i) {
            Some(a) if a.typ == typ::BOOLEAN => Ok(a.ganz != 0),
            _ => Err(self.typfehler(i, "BOOLEAN")),
        }
    }

    /// Ein STRING.
    pub fn text(&self, i: usize) -> Result<&'a str, Fehler> {
        match self.args.get(i) {
            Some(a) if a.typ == typ::STRING => {
                let b = if a.laenge == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(a.text, a.laenge) } };
                Ok(std::str::from_utf8(b).unwrap_or(""))
            }
            _ => Err(self.typfehler(i, "STRING")),
        }
    }

    /// Das Ding hinter dem Handle am Argument `i` (Art `art`, Stelle in
    /// `arten`). `T` muss der Typ sein, den `gib_handle` hineingab.
    pub fn handle<T>(&self, i: usize, art: u32) -> Result<&'a mut T, Fehler> {
        let p = unsafe { (self.api.handle)(self.ruf, i, art) };
        if p.is_null() { Err(Fehler) } else { Ok(unsafe { &mut *(p as *mut T) }) }
    }

    /// Das Handle am Argument `i` freigeben (die Laufzeit ruft `frei` der
    /// Art). `true`, wenn es jetzt frei wurde, `false`, wenn es das schon war.
    pub fn handle_frei(&self, i: usize, art: u32) -> Result<bool, Fehler> {
        match unsafe { (self.api.handle_frei)(self.ruf, i, art) } {
            1 => Ok(true),
            0 => Ok(false),
            _ => Err(Fehler),
        }
    }

    fn braucht_2(&self, was: &str) -> Result<(), Fehler> { self.braucht(2, was) }

    fn braucht(&self, n: u32, was: &str) -> Result<(), Fehler> {
        if self.api.abi < n {
            return Err(self.fehler(&format!("{} brauchen die Schnittstelle {}, diese Laufzeit hat {}", was, n, self.api.abi)));
        }
        Ok(())
    }

    fn arg_aus(a: &DhArg) -> Wert {
        match a.typ {
            typ::BOOLEAN => Wert::Bool(a.ganz != 0),
            typ::INTEGER => Wert::Ganz(a.ganz),
            typ::FLOAT => Wert::Zahl(a.zahl),
            typ::STRING => {
                let b = if a.laenge == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(a.text, a.laenge) } };
                Wert::Text(String::from_utf8_lossy(b).into_owned())
            }
            typ::NIL => Wert::Nil,
            // Ab 4 verweist alles andere auf seinen Wert (`_frei`).
            t if a._frei != 0 && t != typ::HANDLE => {
                let art = match t {
                    typ::FELD => "ARRAY".to_string(),
                    typ::MAP => "MAP".to_string(),
                    typ::BYTES => "BUFFER".to_string(),
                    typ::FUNKTION => "FUNCREF".to_string(),
                    _ if a.laenge > 0 && !a.text.is_null() => {
                        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(a.text, a.laenge) }).into_owned()
                    }
                    _ => String::new(),
                };
                Wert::Verweis(Verweis { typ: t, nr: a._frei, anzahl: a.ganz, art })
            }
            _ => Wert::Anderes,
        }
    }

    /// Ein Feld (Schnittstelle 2): die Elemente als `Wert`.
    pub fn feld(&self, i: usize) -> Result<Vec<Wert>, Fehler> {
        self.braucht_2("Felder")?;
        let a = match self.args.get(i) {
            Some(a) if a.typ == typ::FELD => *a,
            _ => return Err(self.typfehler(i, "ARRAY")),
        };
        let mut aus = Vec::with_capacity(a.ganz.max(0) as usize);
        for k in 0..a.ganz.max(0) as usize {
            let mut e = LEER;
            if unsafe { (self.api.element)(self.ruf, i, k, &mut e) } != 1 { return Err(Fehler); }
            aus.push(Self::arg_aus(&e));
        }
        Ok(aus)
    }

    /// Eine MAP (Schnittstelle 2): Schluessel und Werte in ihrer Reihenfolge.
    pub fn map(&self, i: usize) -> Result<Vec<(String, Wert)>, Fehler> {
        self.braucht_2("MAPs")?;
        let a = match self.args.get(i) {
            Some(a) if a.typ == typ::MAP => *a,
            _ => return Err(self.typfehler(i, "MAP")),
        };
        let mut aus = Vec::new();
        for k in 0..a.ganz.max(0) as usize {
            let (mut s, mut w) = (LEER, LEER);
            if unsafe { (self.api.schluessel)(self.ruf, i, k, &mut s) } != 1 { return Err(Fehler); }
            if unsafe { (self.api.element)(self.ruf, i, k, &mut w) } != 1 { return Err(Fehler); }
            let schl = match Self::arg_aus(&s) { Wert::Text(t) => t, _ => String::new() };
            aus.push((schl, Self::arg_aus(&w)));
        }
        Ok(aus)
    }

    /// Ein BUFFER (Schnittstelle 2): die Bytes, gueltig fuer den Aufruf.
    pub fn bytes(&self, i: usize) -> Result<&'a [u8], Fehler> {
        self.braucht_2("Bytes")?;
        match self.args.get(i) {
            Some(a) if a.typ == typ::BYTES => Ok(if a.laenge == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(a.text, a.laenge) } }),
            _ => Err(self.typfehler(i, "BUFFER")),
        }
    }

    fn arg_von(w: &Wert, texte: &mut Vec<String>) -> DhArg {
        let mut a = LEER;
        match w {
            Wert::Nil | Wert::Anderes => {}
            Wert::Handle(art, nr) => { a.typ = typ::HANDLE; a._frei = *art; a.ganz = *nr; }
            Wert::Verweis(v) => { a.typ = v.typ; a._frei = v.nr; a.ganz = v.anzahl; }
            Wert::Bool(b) => { a.typ = typ::BOOLEAN; a.ganz = *b as i64; }
            Wert::Ganz(n) => { a.typ = typ::INTEGER; a.ganz = *n; }
            Wert::Zahl(x) => { a.typ = typ::FLOAT; a.zahl = *x; }
            Wert::Text(t) => {
                // Der Text muss bis zum gib_* leben: in `texte` gehalten,
                // dessen Strings ihren Speicher beim Wachsen nicht verlieren.
                texte.push(t.clone());
                let t = texte.last().unwrap();
                a.typ = typ::STRING; a.text = t.as_ptr(); a.laenge = t.len();
            }
        }
        a
    }

    /// Ein Feld zurueckgeben (Schnittstelle 2), Elementart
    /// `typ::INTEGER`, `FLOAT`, `BOOLEAN` oder `STRING`.
    pub fn gib_feld(&self, elementart: u32, werte: &[Wert]) -> Result<(), Fehler> {
        self.braucht_2("Felder")?;
        let mut texte = Vec::with_capacity(werte.len());
        let args: Vec<DhArg> = werte.iter().map(|w| Self::arg_von(w, &mut texte)).collect();
        unsafe { (self.api.gib_feld)(self.ruf, elementart, args.as_ptr(), args.len()) };
        Ok(())
    }

    /// Eine MAP zurueckgeben (Schnittstelle 2), Werteart `typ`.
    pub fn gib_map(&self, werteart: u32, eintraege: &[(String, Wert)]) -> Result<(), Fehler> {
        self.braucht_2("MAPs")?;
        let mut texte = Vec::with_capacity(eintraege.len() * 2);
        let schl: Vec<DhArg> = eintraege.iter().map(|(k, _)| Self::arg_von(&Wert::Text(k.clone()), &mut texte)).collect();
        let werte: Vec<DhArg> = eintraege.iter().map(|(_, w)| Self::arg_von(w, &mut texte)).collect();
        unsafe { (self.api.gib_map)(self.ruf, werteart, schl.as_ptr(), werte.as_ptr(), werte.len()) };
        Ok(())
    }

    /// Die Funktion am Argument `i` mit `args` rufen (Schnittstelle 2); ihr
    /// Ergebnis als `Wert`. Die Signatur des Befehls nennt den Parameter
    /// `AS FUNCREF`.
    pub fn rufe(&self, i: usize, args: &[Wert]) -> Result<Wert, Fehler> {
        self.braucht_2("Rueckrufe")?;
        match self.args.get(i) {
            Some(a) if a.typ == typ::FUNKTION => {}
            _ => return Err(self.typfehler(i, "FUNCREF")),
        }
        let mut texte = Vec::with_capacity(args.len());
        let roh: Vec<DhArg> = args.iter().map(|w| Self::arg_von(w, &mut texte)).collect();
        let mut aus = LEER;
        if unsafe { (self.api.rufen)(self.ruf, i, roh.as_ptr(), roh.len(), &mut aus) } != 1 { return Err(Fehler); }
        Ok(Self::arg_aus(&aus))
    }

    /// Die Funktion am Argument `i` halten (Schnittstelle 3) -- ueber das
    /// Ende des Befehls hinaus. Loslassen mit `Funktion::loslassen`.
    pub fn halte(&self, i: usize) -> Result<Funktion, Fehler> {
        self.braucht(3, "Gehaltene Funktionen")?;
        match self.args.get(i) {
            Some(a) if a.typ == typ::FUNKTION => {}
            _ => return Err(self.typfehler(i, "FUNCREF")),
        }
        match unsafe { (self.api.funktion_halten)(self.ruf, i) } {
            0 => Err(Fehler),
            id => Ok(Funktion { id, api: self.api as *const DhApi }),
        }
    }

    /// Eine gehaltene Funktion rufen (Schnittstelle 3). Der Befehl steht in
    /// `ruft_code!` oder hat einen Parameter `AS FUNCREF`.
    pub fn rufe_gehalten(&self, f: Funktion, args: &[Wert]) -> Result<Wert, Fehler> {
        self.braucht(3, "Gehaltene Funktionen")?;
        let mut texte = Vec::with_capacity(args.len());
        let roh: Vec<DhArg> = args.iter().map(|w| Self::arg_von(w, &mut texte)).collect();
        let mut aus = LEER;
        if unsafe { (self.api.rufen_gehalten)(self.ruf, f.id, roh.as_ptr(), roh.len(), &mut aus) } != 1 {
            return Err(Fehler);
        }
        Ok(Self::arg_aus(&aus))
    }

    /// Ein neues Handle anlegen, ohne es zurueckzugeben (Schnittstelle 3):
    /// seine Nummer -- fuer mehrere Handles in einem Befehl, oder um sie
    /// spaeter an `rufe`/`gib_handle_nr` zu geben.
    pub fn handle_anlegen<T>(&self, art: u32, ding: Box<T>) -> Result<i64, Fehler> {
        self.braucht(3, "Handle-Nummern")?;
        let p = Box::into_raw(ding);
        let nr = unsafe { (self.api.handle_anlegen)(self.ruf, art, p as *mut c_void) };
        if nr < 0 {
            // Die Laufzeit hat es nicht genommen: wieder einsammeln.
            drop(unsafe { Box::from_raw(p) });
            return Err(Fehler);
        }
        Ok(nr)
    }

    /// Das bestehende Handle `nr` der Art `art` zurueckgeben (Schnittstelle 3).
    pub fn gib_handle_nr(&self, art: u32, nr: i64) -> Result<(), Fehler> {
        self.braucht(3, "Handle-Nummern")?;
        if unsafe { (self.api.gib_handle_nr)(self.ruf, art, nr) } != 1 { return Err(Fehler); }
        Ok(())
    }

    /// Die Nummer des Handles der Art `art`, hinter dem `ding` steckt
    /// (Schnittstelle 3); `None`, wenn keins darauf zeigt. Auf einer
    /// aelteren Laufzeit ebenfalls `None`.
    pub fn handle_suchen<T>(&self, art: u32, ding: *const T) -> Option<i64> {
        if self.api.abi < 3 { return None; }
        let nr = unsafe { (self.api.handle_suchen)(self.ruf, art, ding as *const c_void) };
        if nr < 0 { None } else { Some(nr) }
    }

    /// Das Bild (IMAGE) am Argument `i` als RGBA-Kopie (Schnittstelle 2).
    /// Ohne Grafik ein Fehler wie bei jedem Bildbefehl.
    pub fn bild(&self, i: usize) -> Result<Bild, Fehler> {
        self.braucht_2("Bilder")?;
        let (mut w, mut h) = (0i32, 0i32);
        if unsafe { (self.api.bild_groesse)(self.ruf, i, &mut w, &mut h) } != 1 { return Err(Fehler); }
        let mut rgba = vec![0u8; (w.max(0) as usize) * (h.max(0) as usize) * 4];
        if unsafe { (self.api.bild_lesen)(self.ruf, i, rgba.as_mut_ptr(), rgba.len()) } != 1 { return Err(Fehler); }
        Ok(Bild { breite: w as u32, hoehe: h as u32, rgba })
    }

    /// Die Punkte des Bildes am Argument `i` ersetzen (RGBA, so gross wie das
    /// Bild).
    pub fn bild_setzen(&self, i: usize, rgba: &[u8]) -> Result<(), Fehler> {
        self.braucht_2("Bilder")?;
        if unsafe { (self.api.bild_schreiben)(self.ruf, i, rgba.as_ptr(), rgba.len()) } != 1 { return Err(Fehler); }
        Ok(())
    }

    /// Ein neues Bild zurueckgeben (Schnittstelle 2); die Signatur sagt
    /// `AS IMAGE`.
    pub fn gib_bild(&self, bild: &Bild) -> Result<(), Fehler> {
        self.braucht_2("Bilder")?;
        if unsafe { (self.api.gib_bild)(self.ruf, bild.breite as i32, bild.hoehe as i32, bild.rgba.as_ptr(), bild.rgba.len()) } != 1 {
            return Err(Fehler);
        }
        Ok(())
    }

    /// Bytes als BUFFER zurueckgeben (Schnittstelle 2).
    pub fn gib_bytes(&self, b: &[u8]) -> Result<(), Fehler> {
        self.braucht_2("Bytes")?;
        unsafe { (self.api.gib_bytes)(self.ruf, b.as_ptr(), b.len()) };
        Ok(())
    }

    /// Wie viel die Laufzeit kann (`DhApi::abi`).
    pub fn abi(&self) -> u32 { self.api.abi }

    // ---- ab Schnittstelle 4 ----

    /// Das Argument `i` als `Wert` -- ab 4 auch Felder, MAPs, Tupel, VEC2 ...
    /// als `Wert::Verweis`.
    pub fn wert(&self, i: usize) -> Result<Wert, Fehler> {
        match self.args.get(i) {
            Some(a) => Ok(Self::arg_aus(a)),
            None => Err(self.fehler(&format!("Argument {} fehlt", i + 1))),
        }
    }

    fn roh(werte: &[Wert], texte: &mut Vec<String>) -> Vec<DhArg> {
        werte.iter().map(|w| Self::arg_von(w, texte)).collect()
    }

    /// Einen eingebauten Befehl der Laufzeit rufen (Schnittstelle 4), beim
    /// Namen wie im Programm: `r.laufzeit("IMAGE_SET_SMOOTH", &[bild, Wert::Bool(true)])`,
    /// `r.laufzeit("TEXT_WIDTH", ...)`, `r.laufzeit("VEC2", ...)`. Ruft der
    /// Befehl Drachenhauch-Code, braucht der rufende Befehl `AS FUNCREF` oder
    /// `ruft_code!`.
    pub fn laufzeit(&self, befehl: &str, args: &[Wert]) -> Result<Wert, Fehler> {
        self.braucht(4, "Befehle der Laufzeit")?;
        let mut texte = Vec::with_capacity(args.len());
        let roh = Self::roh(args, &mut texte);
        let mut aus = LEER;
        if unsafe { (self.api.befehl_rufen)(self.ruf, befehl.as_ptr(), befehl.len(), roh.as_ptr(), roh.len(), &mut aus) } != 1 {
            return Err(Fehler);
        }
        Ok(Self::arg_aus(&aus))
    }

    /// Einen Wert zurueckgeben (Schnittstelle 4): einfach, Handle des Moduls
    /// oder Verweis.
    pub fn gib(&self, w: &Wert) -> Result<(), Fehler> {
        self.braucht(4, "Werte jeder Art")?;
        let mut texte = Vec::new();
        let a = Self::arg_von(w, &mut texte);
        if unsafe { (self.api.gib_wert)(self.ruf, &a) } != 1 { return Err(Fehler); }
        Ok(())
    }

    /// Ein Feld bauen (Schnittstelle 4): gemischt und verschachtelt
    /// (`Wert::Verweis` aus `feld_bauen`, `map_bauen` ... als Element).
    pub fn feld_bauen(&self, werte: &[Wert]) -> Result<Wert, Fehler> {
        self.braucht(4, "Gebaute Felder")?;
        let mut texte = Vec::with_capacity(werte.len());
        let roh = Self::roh(werte, &mut texte);
        let mut aus = LEER;
        if unsafe { (self.api.wert_feld)(self.ruf, roh.as_ptr(), roh.len(), &mut aus) } != 1 { return Err(Fehler); }
        Ok(Self::arg_aus(&aus))
    }

    /// Eine MAP bauen (Schnittstelle 4), Werte jeder Art.
    pub fn map_bauen(&self, eintraege: &[(String, Wert)]) -> Result<Wert, Fehler> {
        self.braucht(4, "Gebaute MAPs")?;
        let mut texte = Vec::with_capacity(eintraege.len() * 2);
        let schl: Vec<DhArg> = eintraege.iter().map(|(k, _)| Self::arg_von(&Wert::Text(k.clone()), &mut texte)).collect();
        let werte: Vec<DhArg> = eintraege.iter().map(|(_, w)| Self::arg_von(w, &mut texte)).collect();
        let mut aus = LEER;
        if unsafe { (self.api.wert_map)(self.ruf, schl.as_ptr(), werte.as_ptr(), werte.len(), &mut aus) } != 1 { return Err(Fehler); }
        Ok(Self::arg_aus(&aus))
    }

    /// Ein Tupel bauen (Schnittstelle 4): `(a, b) = MODUL_BEFEHL()`.
    pub fn tupel_bauen(&self, werte: &[Wert]) -> Result<Wert, Fehler> {
        self.braucht(4, "Tupel")?;
        let mut texte = Vec::with_capacity(werte.len());
        let roh = Self::roh(werte, &mut texte);
        let mut aus = LEER;
        if unsafe { (self.api.wert_tupel)(self.ruf, roh.as_ptr(), roh.len(), &mut aus) } != 1 { return Err(Fehler); }
        Ok(Self::arg_aus(&aus))
    }

    /// Die Elemente eines Felds oder Tupels (bei einer MAP: die Werte), auf
    /// das `w` verweist (Schnittstelle 4) -- verschachtelte wieder als Verweis.
    pub fn elemente(&self, w: &Wert) -> Result<Vec<Wert>, Fehler> {
        self.braucht(4, "Elemente eines Verweises")?;
        let Wert::Verweis(v) = w else { return Err(self.fehler("erwartet ein Feld, eine MAP oder ein Tupel")) };
        let mut texte = Vec::new();
        let q = Self::arg_von(w, &mut texte);
        let mut aus = Vec::with_capacity(v.anzahl());
        for i in 0..v.anzahl() {
            let mut e = LEER;
            if unsafe { (self.api.wert_element)(self.ruf, &q, i, &mut e) } != 1 { return Err(Fehler); }
            aus.push(Self::arg_aus(&e));
        }
        Ok(aus)
    }

    /// Schluessel und Werte einer MAP, auf die `w` verweist (Schnittstelle 4).
    pub fn eintraege(&self, w: &Wert) -> Result<Vec<(String, Wert)>, Fehler> {
        self.braucht(4, "Eintraege eines Verweises")?;
        let Wert::Verweis(v) = w else { return Err(self.fehler("erwartet eine MAP")) };
        let mut texte = Vec::new();
        let q = Self::arg_von(w, &mut texte);
        let mut aus = Vec::with_capacity(v.anzahl());
        for i in 0..v.anzahl() {
            let (mut s, mut e) = (LEER, LEER);
            if unsafe { (self.api.wert_schluessel)(self.ruf, &q, i, &mut s) } != 1 { return Err(Fehler); }
            if unsafe { (self.api.wert_element)(self.ruf, &q, i, &mut e) } != 1 { return Err(Fehler); }
            let k = match Self::arg_aus(&s) { Wert::Text(t) => t, _ => String::new() };
            aus.push((k, Self::arg_aus(&e)));
        }
        Ok(aus)
    }

    /// Einen Wert ueber das Ende des Befehls hinaus halten (Schnittstelle 4):
    /// ein VEC2, ein Feld, ein Bild ... Holen mit `hole`, loslassen mit
    /// `Funktion::loslassen`.
    pub fn halte_wert(&self, w: &Wert) -> Result<Funktion, Fehler> {
        self.braucht(4, "Gehaltene Werte")?;
        let mut texte = Vec::new();
        let a = Self::arg_von(w, &mut texte);
        match unsafe { (self.api.wert_halten)(self.ruf, &a) } {
            0 => Err(Fehler),
            id => Ok(Funktion { id, api: self.api as *const DhApi }),
        }
    }

    /// Einen gehaltenen Wert fuer diesen Aufruf holen (Schnittstelle 4).
    pub fn hole(&self, g: &Funktion) -> Result<Wert, Fehler> {
        self.braucht(4, "Gehaltene Werte")?;
        let mut aus = LEER;
        if unsafe { (self.api.wert_holen)(self.ruf, g.id, &mut aus) } != 1 { return Err(Fehler); }
        Ok(Self::arg_aus(&aus))
    }

    /// Ein `Melder` fuer Ereignisse des Moduls `modul` -- er darf in einen
    /// anderen Faden. Braucht eine Laufzeit mit Schnittstelle 2; sonst ein
    /// Fehler mit beiden Nummern.
    pub fn melder(&self, modul: &str) -> Result<Melder, Fehler> {
        if self.api.abi < 2 {
            return Err(self.fehler(&format!(
                "Ereignisse brauchen die Schnittstelle 2, diese Laufzeit hat {}", self.api.abi)));
        }
        Ok(Melder { api: self.api as *const DhApi, modul: modul.to_string() })
    }

    pub fn gib_ganz(&self, n: i64) { unsafe { (self.api.gib_ganz)(self.ruf, n) } }
    pub fn gib_zahl(&self, x: f64) { unsafe { (self.api.gib_zahl)(self.ruf, x) } }
    pub fn gib_bool(&self, b: bool) { unsafe { (self.api.gib_bool)(self.ruf, b as i32) } }
    pub fn gib_text(&self, t: &str) { unsafe { (self.api.gib_text)(self.ruf, t.as_ptr(), t.len()) } }

    /// Ein neues Handle der Art `art` fuer `ding`; die Laufzeit haelt den
    /// Zeiger, bis der Freigabe-Befehl ihn ueber `handle_frei` zurueckgibt.
    pub fn gib_handle<T>(&self, art: u32, ding: Box<T>) {
        unsafe { (self.api.gib_handle)(self.ruf, art, Box::into_raw(ding) as *mut c_void) }
    }

    /// Ein Fehler in eigenen Worten.
    pub fn fehler(&self, text: &str) -> Fehler {
        unsafe { (self.api.fehler)(self.ruf, text.as_ptr(), text.len()) };
        Fehler
    }
}

/// Eine gehaltene Funktion des Programms (Schnittstelle 3, `Ruf::halte`).
/// Die Nummer darf in einen anderen Faden; rufen geht nur in einem Befehl
/// (`Ruf::rufe_gehalten`, oder `mit_ruf` aus einem Rueckruf fremden Codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Funktion {
    id: u64,
    api: *const DhApi,
}

unsafe impl Send for Funktion {}
unsafe impl Sync for Funktion {}

impl Funktion {
    /// Die Nummer, die die Laufzeit vergeben hat (> 0).
    pub fn id(&self) -> u64 { self.id }

    /// Loslassen -- aus jedem Faden, auch in `frei` einer Handle-Art.
    /// Doppelt ist still.
    pub fn loslassen(self) {
        unsafe { ((*self.api).funktion_loslassen)(self.id) };
    }
}

thread_local! {
    /// Die laufenden Befehle dieses Moduls in diesem Faden, innerster
    /// zuletzt (Schnittstelle 3: `mit_ruf`).
    static LAUFEND: std::cell::RefCell<Vec<(*const DhApi, *mut DhRuf)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Der innerste laufende Befehl dieses Moduls, fuer Code, der keinen `Ruf`
/// in der Hand hat -- ein Rueckruf fremden Codes mitten im Befehl (ein
/// GTK-Signal waehrend `GTK_ITERATE`). `None` ausserhalb eines Befehls.
/// Der `Ruf` hat keine Argumente; Ergebnis und Fehler gehoeren dem
/// innersten Befehl.
pub fn mit_ruf<T>(f: impl FnOnce(&Ruf) -> T) -> Option<T> {
    let oben = LAUFEND.with(|l| l.borrow().last().copied())?;
    let r = Ruf { api: unsafe { &*oben.0 }, ruf: oben.1, args: &[] };
    Some(f(&r))
}

/// Legt Ereignisse eines Moduls ab, aus jedem Faden (Schnittstelle 2).
pub struct Melder {
    api: *const DhApi,
    modul: String,
}

// `DhApi` ist ein `static` der Laufzeit und lebt so lange wie der Prozess;
// `melden` ist dort fadenfest.
unsafe impl Send for Melder {}
unsafe impl Sync for Melder {}

impl Melder {
    /// Ein Ereignis: Art und Daten. `false`, wenn die Warteschlange voll war
    /// (das aelteste fiel weg) oder das Modul nicht geladen ist.
    pub fn melden(&self, art: &str, daten: &str) -> bool {
        unsafe {
            ((*self.api).melden)(self.modul.as_ptr(), self.modul.len(), art.as_ptr(), art.len(),
                                 daten.as_ptr(), daten.len()) == 1
        }
    }

    /// Nichts ablegen, nur ein Programm wecken, das in `FLIP` auf eine
    /// Eingabe wartet (`WINDOW_WAIT_EVENTS`) -- fuer ein Modul, dessen
    /// Arbeit das Programm selbst abholt (`GTK_ITERATE`). Ab dhrt 2026.57;
    /// eine aeltere Laufzeit legt ein Ereignis mit leerer Art ab.
    pub fn wecken(&self) -> bool { self.melden("", "") }
}

/// Fuer `befehl!`: den Befehl rufen und eine Panik als Fehler melden,
/// statt sie ueber die Grenze laufen zu lassen (das braeche die Laufzeit ab).
///
/// # Safety
/// Die Zeiger kommen so, wie die Laufzeit sie dem Befehl gibt.
pub unsafe fn rufen(api: *const DhApi, ruf: *mut DhRuf, args: *const DhArg, n: usize,
                    f: fn(&mut Ruf) -> Result<(), Fehler>) -> i32 {
    let mut r = Ruf::neu(api, ruf, args, n);
    // Fuer `mit_ruf`: dieser Befehl ist jetzt der innerste. Abgeraeumt wird
    // auch nach einer Panik (sie ist unten schon gefangen).
    LAUFEND.with(|l| l.borrow_mut().push((api, ruf)));
    struct Weg;
    impl Drop for Weg { fn drop(&mut self) { LAUFEND.with(|l| { l.borrow_mut().pop(); }); } }
    let _weg = Weg;
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut r))) {
        Ok(Ok(())) => 0,
        Ok(Err(Fehler)) => 1,
        Err(p) => {
            let text = p.downcast_ref::<&str>().map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "?".into());
            r.fehler(&format!("Panik im Modul: {}", text));
            1
        }
    }
}

/// Fuer `art!`: ein `Box<T>` freigeben.
///
/// # Safety
/// `p` kommt aus `Ruf::gib_handle::<T>`.
pub unsafe fn box_frei<T>(p: *mut c_void) {
    if !p.is_null() { drop(Box::from_raw(p as *mut T)); }
}

/// Ein Befehl: Name, Signatur, Funktion `fn(&mut Ruf) -> Result<(), Fehler>`.
#[macro_export]
macro_rules! befehl {
    ($name:expr, $sig:expr, $f:path) => {
        $crate::DhBefehl {
            name: concat!($name, "\0").as_ptr() as *const ::std::ffi::c_char,
            signatur: concat!($sig, "\0").as_ptr() as *const ::std::ffi::c_char,
            rufen: {
                unsafe extern "C" fn w(api: *const $crate::DhApi, ruf: *mut $crate::DhRuf,
                                       args: *const $crate::DhArg, n: usize) -> i32 {
                    $crate::rufen(api, ruf, args, n, $f)
                }
                w
            },
        }
    };
}

/// Eine Handle-Art: Typname, Freigabe-Befehl, Rust-Typ hinter dem Zeiger.
#[macro_export]
macro_rules! art {
    ($name:expr, $frei:expr, $t:ty) => {
        $crate::DhArt {
            name: concat!($name, "\0").as_ptr() as *const ::std::ffi::c_char,
            frei_befehl: concat!($frei, "\0").as_ptr() as *const ::std::ffi::c_char,
            frei: {
                unsafe extern "C" fn f(p: *mut ::std::ffi::c_void) { $crate::box_frei::<$t>(p) }
                Some(f)
            },
        }
    };
}

/// Hilfe und englische Meldungen (Schnittstelle 2): legt `dh_modul_doku` an.
///
/// ```ignore
/// doku!(befehle: [("COUNTER_NEW", "ein neuer Zaehler", "a new counter")],
///       meldungen: [("der Zaehler laeuft ueber", "the counter overflows")]);
/// ```
#[macro_export]
macro_rules! doku {
    (befehle: [$(($n:expr, $de:expr, $en:expr)),* $(,)?], meldungen: [$(($mde:expr, $men:expr)),* $(,)?] $(,)?) => {
        const DH_DOKU: &[$crate::DhDoku] = &[$($crate::DhDoku {
            name: concat!($n, "\0").as_ptr() as *const ::std::ffi::c_char,
            de: concat!($de, "\0").as_ptr() as *const ::std::ffi::c_char,
            en: concat!($en, "\0").as_ptr() as *const ::std::ffi::c_char,
        }),*];
        const DH_MELDUNGEN: &[$crate::DhMeldung] = &[$($crate::DhMeldung {
            de: concat!($mde, "\0").as_ptr() as *const ::std::ffi::c_char,
            en: concat!($men, "\0").as_ptr() as *const ::std::ffi::c_char,
        }),*];
        static DH_DOKU_TAFEL: $crate::DhDokuTafel = $crate::DhDokuTafel {
            befehle: DH_DOKU.as_ptr(), n_befehle: DH_DOKU.len(),
            meldungen: DH_MELDUNGEN.as_ptr(), n_meldungen: DH_MELDUNGEN.len(),
        };
        #[no_mangle]
        pub extern "C" fn dh_modul_doku() -> *const $crate::DhDokuTafel { &DH_DOKU_TAFEL }
    };
}

/// Die Befehle, die gehaltene Funktionen rufen (Schnittstelle 3), ohne
/// einen Parameter `AS FUNCREF` zu haben: legt `dh_modul_ruft_code` an.
/// Die Laufzeit laesst sie nie als Maschinencode laufen; ein Befehl, der
/// ruft und hier fehlt, meldet einen Fehler.
///
/// ```ignore
/// ruft_code!["GTK_ITERATE", "GTK_MAIN"];
/// ```
#[macro_export]
macro_rules! ruft_code {
    [$($n:expr),* $(,)?] => {
        const DH_RUFT_CODE_NAMEN: &[*const ::std::ffi::c_char] = &[$(concat!($n, "\0").as_ptr() as *const ::std::ffi::c_char),*];
        static DH_RUFT_CODE: $crate::DhNamen = $crate::DhNamen {
            namen: DH_RUFT_CODE_NAMEN.as_ptr(), n: DH_RUFT_CODE_NAMEN.len(),
        };
        #[no_mangle]
        pub extern "C" fn dh_modul_ruft_code() -> *const $crate::DhNamen { &DH_RUFT_CODE }
    };
}

/// Das Modul: legt `dh_modul_v1` an. `abi: 2` (oder 3) dahinter, wenn es
/// etwas aus Schnittstelle 2 bzw. 3 braucht -- ohne laedt es auch in einer
/// Laufzeit mit 1.
#[macro_export]
macro_rules! modul {
    ($name:expr, befehle: [$($b:expr),* $(,)?], arten: [$($a:expr),* $(,)?] $(,)?) => {
        $crate::modul!($name, befehle: [$($b),*], arten: [$($a),*], abi: 1);
    };
    ($name:expr, befehle: [$($b:expr),* $(,)?], arten: [$($a:expr),* $(,)?], abi: $abi:expr $(,)?) => {
        const DH_BEFEHLE: &[$crate::DhBefehl] = &[$($b),*];
        const DH_ARTEN: &[$crate::DhArt] = &[$($a),*];
        static DH_MODUL: $crate::DhModul = $crate::DhModul {
            abi: $abi,
            name: concat!($name, "\0").as_ptr() as *const ::std::ffi::c_char,
            befehle: DH_BEFEHLE.as_ptr(),
            n_befehle: DH_BEFEHLE.len(),
            arten: DH_ARTEN.as_ptr(),
            n_arten: DH_ARTEN.len(),
        };
        #[no_mangle]
        pub extern "C" fn dh_modul_v1() -> *const $crate::DhModul { &DH_MODUL }
    };
}
