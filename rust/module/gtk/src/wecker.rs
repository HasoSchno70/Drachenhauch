//! Der GLib-Wecker: ein Programm, das in `FLIP` auf eine Eingabe wartet
//! (`WINDOW_WAIT_EVENTS`), aufwecken, wenn GTK etwas zu tun hat.
//!
//! GTK laeuft im Faden des Programms; seine Arbeit holt `GTK_ITERATE` ab --
//! also erst, wenn `FLIP` zurueckkehrt. Unter Windows wecken die Nachrichten
//! der GTK-Fenster das Warten von GLFW selbst (dieselbe Warteschlange des
//! Fadens), nicht aber ein Zeitgeber von GLib (`GTK_TIMEOUT`, das Blinken
//! der Schreibmarke); unter Linux weckt gar nichts von GTK, denn GTK hat
//! eine eigene Verbindung zum Bildschirm.
//!
//! Darum fragt `nachstellen` nach jedem `GTK_ITERATE` GLib, worauf es wartet
//! (`g_main_context_query`: Dateien bzw. Handles und die Frist bis zum
//! naechsten Zeitgeber), und gibt das einem eigenen Faden. Der wartet darauf
//! (`poll` bzw. `WaitForMultipleObjects`) und weckt die Laufzeit, sobald
//! etwas davon faellig ist -- einmal je Auftrag, dann bis zum naechsten
//! `nachstellen`. Er liest nichts und ruft nichts von GTK; er wartet nur.
//!
//! Dieselbe Datei steckt in den Modulen `gtk` und `gtk4`.

use std::os::raw::{c_int, c_void};
use std::sync::{Condvar, Mutex, OnceLock};

type P = *mut c_void;

/// `GPollFD` von GLib -- unter Unix gleich gebaut wie `struct pollfd`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GPollFD {
    #[cfg(all(windows, target_pointer_width = "64"))]
    pub fd: i64,
    #[cfg(not(all(windows, target_pointer_width = "64")))]
    pub fd: c_int,
    pub events: u16,
    pub revents: u16,
}

const LEER: GPollFD = GPollFD { fd: 0, events: 0, revents: 0 };

/// Die Funktionen von GLib, die der Wecker braucht.
pub struct GLib {
    pub default: unsafe extern "C" fn() -> P,
    pub acquire: unsafe extern "C" fn(P) -> c_int,
    pub release: unsafe extern "C" fn(P),
    pub prepare: unsafe extern "C" fn(P, *mut c_int) -> c_int,
    pub query: unsafe extern "C" fn(P, c_int, *mut c_int, *mut GPollFD, c_int) -> c_int,
    pub check: unsafe extern "C" fn(P, c_int, *mut GPollFD, c_int) -> c_int,
    pub dispatch: unsafe extern "C" fn(P),
}

struct Auftrag {
    fds: Vec<GPollFD>,
    /// Millisekunden bis zum naechsten Zeitgeber, -1 = keiner.
    frist: c_int,
}

struct Stand {
    auftrag: Option<Auftrag>,
    nummer: u64,
}

// Die Dateien/Handles gehoeren GLib; der Faden wartet nur auf sie.
unsafe impl Send for Stand {}

static STAND: Mutex<Stand> = Mutex::new(Stand { auftrag: None, nummer: 0 });
static NEU: Condvar = Condvar::new();
static STOERER: OnceLock<Stoerer> = OnceLock::new();

/// Nach `GTK_ITERATE` (nicht in `GTK_MAIN`): GLib fragen, worauf es wartet,
/// und es dem Faden geben. `wecken` ruft der Faden, wenn es soweit ist.
///
/// Ein voller Durchgang (prepare, query, check, dispatch), damit GLib in dem
/// Zustand bleibt, den es erwartet; `check` sieht keine Ereignisse (revents
/// 0) und meldet nur, was nach der Uhr faellig ist -- das laeuft dann gleich
/// hier, wie in `GTK_ITERATE`.
pub unsafe fn nachstellen(g: &GLib, wecken: fn()) {
    let ctx = (g.default)();
    if (g.acquire)(ctx) == 0 { return; }
    let mut prio: c_int = 0;
    (g.prepare)(ctx, &mut prio);
    let mut fds = vec![LEER; 16];
    let mut frist: c_int = -1;
    loop {
        let n = (g.query)(ctx, prio, &mut frist, fds.as_mut_ptr(), fds.len() as c_int).max(0) as usize;
        if n > fds.len() { fds.resize(n, LEER); continue; }
        fds.truncate(n);
        break;
    }
    if (g.check)(ctx, prio, fds.as_mut_ptr(), fds.len() as c_int) != 0 { (g.dispatch)(ctx); }
    (g.release)(ctx);
    for f in &mut fds { f.revents = 0; }
    let Some(s) = stoerer(wecken) else { return };
    {
        let mut st = STAND.lock().unwrap_or_else(|e| e.into_inner());
        st.auftrag = Some(Auftrag { fds, frist });
        st.nummer = st.nummer.wrapping_add(1);
    }
    NEU.notify_one();
    s.stoeren();
}

/// Den Faden beim ersten Auftrag starten.
fn stoerer(wecken: fn()) -> Option<&'static Stoerer> {
    if let Some(s) = STOERER.get() { return Some(s); }
    let s = Stoerer::neu()?;
    if STOERER.set(s).is_ok() {
        std::thread::Builder::new().name("dh-glib-wecker".into()).spawn(move || faden(wecken)).ok()?;
    }
    STOERER.get()
}

fn faden(wecken: fn()) {
    let Some(s) = STOERER.get() else { return };
    let mut erledigt = 0u64;
    loop {
        // Erst die Stoerung leeren, dann den Auftrag lesen: ein neuer, der
        // danach kommt, stoert das Warten unten sofort.
        s.leeren();
        let (fds, frist, nummer) = {
            let mut st = STAND.lock().unwrap_or_else(|e| e.into_inner());
            while st.nummer == erledigt || st.auftrag.is_none() {
                st = NEU.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            let a = st.auftrag.as_ref().unwrap();
            (a.fds.clone(), a.frist, st.nummer)
        };
        if s.warten(&fds, frist) {
            erledigt = nummer;
            wecken();
        }
    }
}

// ------------------------------------------------------------ Unix

#[cfg(unix)]
struct Stoerer { lesen: c_int, schreiben: c_int }

#[cfg(unix)]
mod sys {
    use std::os::raw::{c_int, c_void};
    #[cfg(target_os = "linux")]
    pub type NFds = std::os::raw::c_ulong;
    #[cfg(not(target_os = "linux"))]
    pub type NFds = std::os::raw::c_uint;
    extern "C" {
        pub fn pipe(fds: *mut c_int) -> c_int;
        pub fn poll(fds: *mut super::GPollFD, n: NFds, frist: c_int) -> c_int;
        pub fn read(fd: c_int, puffer: *mut c_void, n: usize) -> isize;
        pub fn write(fd: c_int, puffer: *const c_void, n: usize) -> isize;
    }
    pub const POLLIN: u16 = 1;
}

#[cfg(unix)]
impl Stoerer {
    fn neu() -> Option<Stoerer> {
        let mut p = [0 as c_int; 2];
        if unsafe { sys::pipe(p.as_mut_ptr()) } != 0 { return None; }
        Some(Stoerer { lesen: p[0], schreiben: p[1] })
    }
    fn stoeren(&self) {
        let b = 1u8;
        unsafe { sys::write(self.schreiben, &b as *const u8 as *const c_void, 1) };
    }
    fn leeren(&self) {
        let mut f = [GPollFD { fd: self.lesen, events: sys::POLLIN, revents: 0 }];
        let mut b = [0u8; 64];
        while unsafe { sys::poll(f.as_mut_ptr(), 1, 0) } > 0 && f[0].revents & sys::POLLIN != 0 {
            if unsafe { sys::read(self.lesen, b.as_mut_ptr() as *mut c_void, b.len()) } <= 0 { break; }
        }
    }
    /// TRUE = etwas ist faellig (oder die Frist um); FALSE = gestoert.
    /// Scheitert `poll` (EINTR), weckt er lieber einmal zu viel, als im
    /// Kreis zu laufen -- danach wartet er auf den naechsten Auftrag.
    fn warten(&self, fds: &[GPollFD], frist: c_int) -> bool {
        let mut alle = fds.to_vec();
        alle.push(GPollFD { fd: self.lesen, events: sys::POLLIN, revents: 0 });
        let n = unsafe { sys::poll(alle.as_mut_ptr(), alle.len() as sys::NFds, frist) };
        if n < 0 { return true; }
        alle.last().map(|s| s.revents == 0).unwrap_or(true)
    }
}

// ------------------------------------------------------------ Windows

#[cfg(windows)]
struct Stoerer { ereignis: P }

#[cfg(windows)]
unsafe impl Send for Stoerer {}
#[cfg(windows)]
unsafe impl Sync for Stoerer {}

#[cfg(windows)]
mod sys {
    use std::os::raw::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateEventW(attr: *mut c_void, manuell: i32, an: i32, name: *const u16) -> *mut c_void;
        pub fn SetEvent(h: *mut c_void) -> i32;
        pub fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        pub fn WaitForMultipleObjects(n: u32, h: *const *mut c_void, alle: i32, ms: u32) -> u32;
    }
    pub const WAIT_OBJECT_0: u32 = 0;
    pub const UNENDLICH: u32 = 0xFFFF_FFFF;
    /// `G_WIN32_MSG_HANDLE`: die Nachrichten des Fadens -- die wecken GLFW
    /// selbst, und aus einem anderen Faden kann man nicht auf sie warten.
    pub const NACHRICHTEN: i64 = 19981206;
    /// `MAXIMUM_WAIT_OBJECTS`
    pub const HOECHSTENS: usize = 64;
}

#[cfg(windows)]
impl Stoerer {
    fn neu() -> Option<Stoerer> {
        let e = unsafe { sys::CreateEventW(std::ptr::null_mut(), 0, 0, std::ptr::null()) };
        if e.is_null() { None } else { Some(Stoerer { ereignis: e }) }
    }
    fn stoeren(&self) { unsafe { sys::SetEvent(self.ereignis) }; }
    fn leeren(&self) { unsafe { sys::WaitForSingleObject(self.ereignis, 0) }; }
    /// Wie unter Unix; ein Fehler (WAIT_FAILED) weckt ebenfalls einmal.
    fn warten(&self, fds: &[GPollFD], frist: c_int) -> bool {
        let mut h: Vec<P> = vec![self.ereignis];
        for f in fds {
            if h.len() >= sys::HOECHSTENS { break; }
            let fd = f.fd as i64;
            if fd != 0 && fd != sys::NACHRICHTEN { h.push(fd as isize as P); }
        }
        let ms = if frist < 0 { sys::UNENDLICH } else { frist as u32 };
        let r = unsafe { sys::WaitForMultipleObjects(h.len() as u32, h.as_ptr(), 0, ms) };
        r != sys::WAIT_OBJECT_0
    }
}
