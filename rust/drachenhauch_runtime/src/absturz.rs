//! Ein Absturz sagt, was war (Windows).
//!
//! Ein Speicherzugriffsfehler in einer Bibliothek (raylib, Grafiktreiber,
//! eine per `DECLARE ... LIB` gerufene DLL) beendete dhrt ohne ein Wort --
//! uebrig blieb der Rueckgabewert -1073741819. Der haeufigste Grund ist
//! unauffaellig: geht der Arbeitsspeicher aus, liefert malloc NULL, und
//! raylib schreibt beim Laden einer Schrift hinein, ohne zu pruefen
//! (gefunden 2026-12-29 an rund 60 gleichzeitigen Fenstern).
//!
//! Der Faenger laeuft im abgestuerzten Faden und womoeglich ganz ohne freien
//! Speicher. Darum fordert er selbst KEINEN an: Text im Stapel, Sprache schon
//! beim Einrichten bestimmt, kein `println!`. Danach geht der Absturz seinen
//! gewohnten Weg (Rueckgabewert, Fehlerbericht von Windows).
//!
//! Zwei Wege fuehren hierher. Der gewoehnliche ist
//! `SetUnhandledExceptionFilter`. Er versagt, sobald selbst erzeugter
//! Maschinencode auf dem Stapel liegt (jit.rs, der Rufer in ffi.rs): zu dem
//! kennt Windows keine Abwickeldaten, findet den Weg nach oben nicht und
//! beendet den Prozess, ohne den Faenger zu fragen. Darum sieht `vorab` jede
//! Ausnahme zuerst an und meldet sie, wenn der Weg nach oben an solchem Code
//! endet, bevor eine fremde Bibliothek sie behandeln koennte.
//!
//! Ein Stapelueberlauf ist ausgenommen -- den meldet Rust selbst, und auf dem
//! letzten Rest des Stapels waere fuer uns kein Platz.

#![cfg_attr(not(windows), allow(dead_code))]

use std::fmt::Write;

/// So viel muss Windows noch zusagen koennen, sonst gilt der Speicher als
/// ausgegangen (MB).
const PROBE_MB: usize = 256;
/// Darunter ist der freie Speicher einen Hinweis wert (MB).
const KNAPP_MB: u64 = 2048;

/// Text fester Laenge im Stapel; was nicht mehr passt, faellt weg.
struct Zeile { b: [u8; 768], n: usize }

impl Zeile {
    fn neu() -> Self { Zeile { b: [0; 768], n: 0 } }
    fn text(&self) -> &str { std::str::from_utf8(&self.b[..self.n]).unwrap_or("") }
}

impl Write for Zeile {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for c in s.chars() {
            let l = c.len_utf8();
            if self.n + l > self.b.len() { return Ok(()); }
            c.encode_utf8(&mut self.b[self.n..]);
            self.n += l;
        }
        Ok(())
    }
}

/// Der Satz zum Absturz. `modul` leer = keine Datei zu der Adresse;
/// `bekommt` = Windows sagt noch `PROBE_MB` zu; `frei` in MB.
fn satz(z: &mut Zeile, en: bool, code: u32, modul: &str, bekommt: bool, frei: u64) {
    let art = match (code, en) {
        (0xC000_0005, false) => "Speicherzugriffsfehler",
        (0xC000_0005, true) => "access violation",
        (0xC000_001D, false) => "ungueltiger Maschinenbefehl",
        (0xC000_001D, true) => "illegal instruction",
        (_, false) => "Ausnahme",
        (_, true) => "exception",
    };
    let _ = write!(z, "{}{} (0x{:08X})", if en { "The program crashed: " } else { "Das Programm ist abgestuerzt: " }, art, code);
    if !modul.is_empty() { let _ = write!(z, " in {}", modul); }
    let _ = z.write_str(".");
    if !bekommt {
        let _ = if en {
            write!(z, " Probably out of memory: Windows grants less than {} MB more ({} MB free on this computer). Close other programs and start again.", PROBE_MB, frei)
        } else {
            write!(z, " Vermutlich ist der Arbeitsspeicher ausgegangen: Windows gibt keine {} MB mehr her (im Rechner noch {} MB frei). Andere Programme schliessen und noch einmal starten.", PROBE_MB, frei)
        };
    } else if frei < KNAPP_MB {
        let _ = if en {
            write!(z, " Memory is low ({} MB free) -- that may be the reason.", frei)
        } else {
            write!(z, " Der Arbeitsspeicher ist knapp (noch {} MB frei) -- das kann der Grund sein.", frei)
        };
    }
}

/// Einrichten, einmal beim Start. `fenster`: es gibt keine Fehlerausgabe
/// (Fensterprogramm aus dem Explorer), die Meldung braucht ein eigenes Fenster.
#[cfg(windows)]
pub(crate) fn einrichten(fenster: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    sys::ENGLISCH.store(crate::meldung::englisch(), Relaxed);
    sys::FENSTER.store(fenster, Relaxed);
    unsafe {
        sys::SetUnhandledExceptionFilter(sys::faenger);
        #[cfg(target_arch = "x86_64")]
        sys::AddVectoredExceptionHandler(0, sys::vorab);
    }
}
#[cfg(not(windows))]
pub(crate) fn einrichten(_fenster: bool) {}

#[cfg(windows)]
mod sys {
    use super::{satz, Zeile, PROBE_MB};
    use std::ffi::c_void;
    use std::fmt::Write;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed, Ordering::SeqCst};

    pub(super) static ENGLISCH: AtomicBool = AtomicBool::new(false);
    pub(super) static FENSTER: AtomicBool = AtomicBool::new(false);
    static SCHON: AtomicBool = AtomicBool::new(false);

    /// EXCEPTION_RECORD, nur der Anfang.
    #[repr(C)]
    pub(super) struct Satz { code: u32, flags: u32, naechster: *const Satz, adresse: *const c_void }
    #[repr(C)]
    pub(super) struct Zeiger { satz: *const Satz, kontext: *const c_void }
    #[repr(C)]
    struct Speicher { laenge: u32, last: u32, ram: u64, ram_frei: u64, zugesagt: u64, zugesagt_frei: u64, virt: u64, virt_frei: u64, erw: u64 }

    extern "system" {
        pub(super) fn SetUnhandledExceptionFilter(f: unsafe extern "system" fn(*const Zeiger) -> i32) -> *const c_void;
        #[cfg(target_arch = "x86_64")]
        pub(super) fn AddVectoredExceptionHandler(erster: u32, f: unsafe extern "system" fn(*const Zeiger) -> i32) -> *const c_void;
        #[cfg(target_arch = "x86_64")]
        fn RtlLookupFunctionEntry(pc: u64, basis: *mut u64, h: *mut c_void) -> *const c_void;
        #[cfg(target_arch = "x86_64")]
        fn RtlVirtualUnwind(art: u32, basis: u64, pc: u64, f: *const c_void, k: *mut Kontext, daten: *mut *mut c_void, rahmen: *mut u64, z: *mut c_void) -> *const c_void;
        fn GlobalMemoryStatusEx(s: *mut Speicher) -> i32;
        fn VirtualAlloc(a: *const c_void, n: usize, art: u32, schutz: u32) -> *mut c_void;
        fn VirtualFree(a: *mut c_void, n: usize, art: u32) -> i32;
        fn GetModuleHandleExW(flags: u32, a: *const c_void, m: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(m: *mut c_void, p: *mut u16, n: u32) -> u32;
        fn GetStdHandle(n: u32) -> *mut c_void;
        fn WriteFile(h: *mut c_void, b: *const u8, n: u32, geschrieben: *mut u32, o: *const c_void) -> i32;
    }

    /// Der Dateiname der Bibliothek, in der die Adresse liegt.
    unsafe fn modul(adresse: *const c_void, z: &mut Zeile) {
        let mut m = std::ptr::null_mut();
        // FROM_ADDRESS | UNCHANGED_REFCOUNT
        if GetModuleHandleExW(4 | 2, adresse, &mut m) == 0 { return; }
        let mut p = [0u16; 512];
        let n = (GetModuleFileNameW(m, p.as_mut_ptr(), p.len() as u32) as usize).min(p.len());
        let ab = p[..n].iter().rposition(|&c| c == b'\\' as u16).map_or(0, |i| i + 1);
        for c in char::decode_utf16(p[ab..n].iter().copied()) { let _ = z.write_char(c.unwrap_or('?')); }
    }

    const WEITER: i32 = 0; // EXCEPTION_CONTINUE_SEARCH
    const STAPELUEBERLAUF: u32 = 0xC000_00FD;

    pub(super) unsafe extern "system" fn faenger(e: *const Zeiger) -> i32 {
        if !e.is_null() && !(*e).satz.is_null() { melden((*(*e).satz).code, (*(*e).satz).adresse); }
        WEITER
    }

    /// CONTEXT fuer x64; gebraucht werden nur Rsp und Rip.
    #[cfg(target_arch = "x86_64")]
    #[repr(C, align(16))]
    #[derive(Clone, Copy)]
    pub(super) struct Kontext { a: [u8; 0x98], rsp: u64, b: [u8; 0x58], rip: u64, c: [u8; 1232 - 0x100] }

    /// Die Bibliothek (oder Exe) zu einer Adresse, NULL bei erzeugtem Code.
    #[cfg(target_arch = "x86_64")]
    unsafe fn datei(adresse: *const c_void) -> *mut c_void {
        let mut m = std::ptr::null_mut();
        if GetModuleHandleExW(4 | 2, adresse, &mut m) == 0 { return std::ptr::null_mut(); }
        m
    }

    /// Endet der Weg nach oben an erzeugtem Maschinencode, bevor jemand die
    /// Ausnahme behandeln koennte? Behandler in der eigenen Exe zaehlen nicht:
    /// Rust raeumt dort nur bei Paniken auf.
    #[cfg(target_arch = "x86_64")]
    unsafe fn niemand_faengt(mut k: Kontext) -> bool {
        let eigene = datei(niemand_faengt as *const c_void);
        for tiefe in 0..512 {
            let mut basis = 0u64;
            let f = RtlLookupFunctionEntry(k.rip, &mut basis, std::ptr::null_mut());
            if f.is_null() {
                // Ganz oben darf es ein Blatt ohne Abwickeldaten sein oder
                // ein Sprung ins Leere; darunter ist es erzeugter Code.
                if datei(k.rip as *const c_void).is_null() && tiefe > 0 { return k.rip != 0; }
                k.rip = *(k.rsp as *const u64);
                k.rsp += 8;
                continue;
            }
            let (mut daten, mut rahmen) = (std::ptr::null_mut(), 0u64);
            // UNW_FLAG_EHANDLER
            let b = RtlVirtualUnwind(1, basis, k.rip, f, &mut k, &mut daten, &mut rahmen, std::ptr::null_mut());
            if !b.is_null() && datei(b) != eigene { return false; }
        }
        false
    }

    #[cfg(target_arch = "x86_64")]
    pub(super) unsafe extern "system" fn vorab(e: *const Zeiger) -> i32 {
        static DRIN: AtomicBool = AtomicBool::new(false);
        if e.is_null() || (*e).satz.is_null() || (*e).kontext.is_null() { return WEITER; }
        let (code, adresse) = ((*(*e).satz).code, (*(*e).satz).adresse);
        // Nur Fehler der Maschine (0xC...), keine C++-Ausnahmen und keine
        // Zeichen an einen Debugger. DRIN: der Stapel selbst kann kaputt sein.
        if code >> 28 != 0xC || code == STAPELUEBERLAUF || DRIN.swap(true, SeqCst) { return WEITER; }
        if niemand_faengt(*((*e).kontext as *const Kontext)) { melden(code, adresse); }
        DRIN.store(false, SeqCst);
        WEITER
    }

    unsafe fn melden(code: u32, adresse: *const c_void) {
        // Den Stapelueberlauf meldet Rust; ein zweiter Absturz (im Faenger,
        // in einem anderen Faden) beendet einfach.
        if code == STAPELUEBERLAUF || SCHON.swap(true, SeqCst) { return; }
        // MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE -- zugesagt, nie beruehrt
        let p = VirtualAlloc(std::ptr::null(), PROBE_MB << 20, 0x3000, 4);
        let bekommt = !p.is_null();
        if bekommt { VirtualFree(p, 0, 0x8000); }
        let mut s: Speicher = std::mem::zeroed();
        s.laenge = std::mem::size_of::<Speicher>() as u32;
        let frei = if GlobalMemoryStatusEx(&mut s) != 0 { s.zugesagt_frei >> 20 } else { u64::MAX };
        let mut name = Zeile::neu();
        modul(adresse, &mut name);
        let mut z = Zeile::neu();
        satz(&mut z, ENGLISCH.load(Relaxed), code, name.text(), bekommt, frei);
        let h = GetStdHandle(-12i32 as u32);
        let mut n = 0;
        WriteFile(h, z.b.as_ptr(), z.n as u32, &mut n, std::ptr::null());
        WriteFile(h, b"\n".as_ptr(), 1, &mut n, std::ptr::null());
        if FENSTER.load(Relaxed) {
            let mut w = [0u16; 800];
            for (i, c) in z.text().encode_utf16().take(w.len() - 1).enumerate() { w[i] = c; }
            // Ueber die Crate: gegen user32.lib gelinkt stritte sie sich mit
            // raylib um ShowCursor (LNK2005).
            use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TASKMODAL};
            MessageBoxW(None, windows::core::PCWSTR(w.as_ptr()), windows::core::w!("Drachenhauch"), MB_OK | MB_ICONERROR | MB_TASKMODAL | MB_SETFOREGROUND);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(en: bool, code: u32, modul: &str, bekommt: bool, frei: u64) -> String {
        let mut z = Zeile::neu();
        satz(&mut z, en, code, modul, bekommt, frei);
        z.text().to_string()
    }

    #[test]
    fn genug_speicher_nennt_nur_den_ort() {
        assert_eq!(s(false, 0xC000_0005, "nvoglv64.dll", true, 20_000), "Das Programm ist abgestuerzt: Speicherzugriffsfehler (0xC0000005) in nvoglv64.dll.");
        assert_eq!(s(true, 0xE06D_7363, "", true, 20_000), "The program crashed: exception (0xE06D7363).");
    }

    #[test]
    fn ohne_speicher_steht_der_grund_dabei() {
        assert!(s(false, 0xC000_0005, "dhrt.exe", false, 120).contains("Arbeitsspeicher ausgegangen: Windows gibt keine 256 MB mehr her (im Rechner noch 120 MB frei)"));
        assert!(s(true, 0xC000_0005, "dhrt.exe", false, 120).contains("out of memory"));
        assert!(s(false, 0xC000_0005, "dhrt.exe", true, 900).ends_with("(noch 900 MB frei) -- das kann der Grund sein."));
    }

    #[test]
    fn eine_zu_lange_zeile_wird_gekuerzt() {
        let mut z = Zeile::neu();
        for _ in 0..500 { let _ = z.write_str("ab\u{e4}"); }
        assert!(z.text().len() <= 768 && z.text().len() > 760);
    }
}
