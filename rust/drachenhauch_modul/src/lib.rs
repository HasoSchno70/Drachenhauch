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
pub const ABI: u32 = 1;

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
    /// Alles andere (Feld, MAP, Objekt ...): `text` nennt den Typ.
    pub const ANDERES: u32 = 5;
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

// ---------------------------------------------------------------- bequem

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

/// Fuer `befehl!`: den Befehl rufen und eine Panik als Fehler melden,
/// statt sie ueber die Grenze laufen zu lassen (das braeche die Laufzeit ab).
///
/// # Safety
/// Die Zeiger kommen so, wie die Laufzeit sie dem Befehl gibt.
pub unsafe fn rufen(api: *const DhApi, ruf: *mut DhRuf, args: *const DhArg, n: usize,
                    f: fn(&mut Ruf) -> Result<(), Fehler>) -> i32 {
    let mut r = Ruf::neu(api, ruf, args, n);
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

/// Das Modul: legt `dh_modul_v1` an.
#[macro_export]
macro_rules! modul {
    ($name:expr, befehle: [$($b:expr),* $(,)?], arten: [$($a:expr),* $(,)?] $(,)?) => {
        const DH_BEFEHLE: &[$crate::DhBefehl] = &[$($b),*];
        const DH_ARTEN: &[$crate::DhArt] = &[$($a),*];
        static DH_MODUL: $crate::DhModul = $crate::DhModul {
            abi: $crate::ABI,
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
