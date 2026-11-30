//! GTK 3 fuer Drachenhauch -- eine PROBE als eigenes Modul (Schnittstelle 2),
//! kein fertiges Modul. Der Entwurf, die Messungen und was fehlt:
//! `docs/intern/entwurf-modul-gtk.md`.
//!
//! ```basic
//! IMPORT "gtk"
//! IF NOT GTK_INIT() THEN END
//! DIM f AS GTKWIDGET = GTK_WINDOW("Hallo", 320, 120)
//! DIM k AS GTKWIDGET = GTK_BUTTON("Klick")
//! GTK_ADD(f, k)
//! GTK_CONNECT(k, "clicked", "knopf")
//! GTK_SHOW(f)
//! GTK_MAIN(FUNCTION(tag AS STRING, signal AS STRING) AS BOOLEAN
//!     PRINT tag; " "; signal
//!     RETURN FALSE
//! END FUNCTION)
//! ```
//!
//! **GTK wird erst zur Laufzeit geladen** (`libloading`), nicht beim Bau
//! gebunden: das Modul baut auf jedem Laeufer ohne GTK, pkg-config oder
//! Importbibliotheken, und fehlt GTK, sagt `GTK_INIT` das mit einem Satz statt
//! eines Ladefehlers des Betriebssystems.
//!
//! **Zwei Schleifen**, beide hier gebaut, um sie zu vergleichen:
//! - `GTK_MAIN(handler)` blockiert in `gtk_main`; jedes Signal ruft `handler`
//!   (tag$, signal$) ueber `DhApi::rufen` -- waehrend der Befehl laeuft.
//! - `GTK_ITERATE()` arbeitet ab, was ansteht, und kehrt zurueck; Signale
//!   werden Ereignisse (`MODULE_EVENT_NEXT("gtk")`, Art = Signal, Daten = tag).
//!   So laeuft GTK neben einer Schleife des Programms (auch neben SCREEN).

use drachenhauch_modul::{art, befehl, doku, modul, Fehler, Melder, Ruf, Wert};
use libloading::Library;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CStr, CString};
use std::sync::OnceLock;

type P = *mut c_void;
type GBool = c_int;

// ------------------------------------------------------------ die Bibliothek

/// Die drei Bibliotheken; sie bleiben bis zum Ende des Prozesses geladen
/// (GTK laesst sich nicht entladen).
struct Bibs {
    gtk: Library,
    gobject: Library,
    glib: Library,
}

macro_rules! tafel {
    ($($lib:ident $name:ident : $t:ty;)*) => {
        /// Die Funktionen von GTK, GObject und GLib, die die Probe braucht.
        #[allow(non_snake_case)]
        struct Gtk { $($name: $t,)* }
        impl Gtk {
            unsafe fn aus(b: &Bibs) -> Result<Gtk, String> {
                Ok(Gtk { $($name: *b.$lib.get::<$t>(concat!(stringify!($name), "\0").as_bytes())
                    .map_err(|e| format!("{} fehlt in der GTK-Bibliothek ({})", stringify!($name), e))?,)* })
            }
        }
    };
}

tafel! {
    gtk gtk_init_check: unsafe extern "C" fn(*mut c_int, *mut c_void) -> GBool;
    gtk gtk_get_minor_version: unsafe extern "C" fn() -> c_uint;
    gtk gtk_get_micro_version: unsafe extern "C" fn() -> c_uint;
    gtk gtk_window_new: unsafe extern "C" fn(c_int) -> P;
    gtk gtk_window_set_title: unsafe extern "C" fn(P, *const c_char);
    gtk gtk_window_get_title: unsafe extern "C" fn(P) -> *const c_char;
    gtk gtk_window_set_default_size: unsafe extern "C" fn(P, c_int, c_int);
    gtk gtk_container_set_border_width: unsafe extern "C" fn(P, c_uint);
    gtk gtk_container_add: unsafe extern "C" fn(P, P);
    gtk gtk_box_new: unsafe extern "C" fn(c_int, c_int) -> P;
    gtk gtk_box_pack_start: unsafe extern "C" fn(P, P, GBool, GBool, c_uint);
    gtk gtk_grid_new: unsafe extern "C" fn() -> P;
    gtk gtk_grid_attach: unsafe extern "C" fn(P, P, c_int, c_int, c_int, c_int);
    gtk gtk_grid_set_row_spacing: unsafe extern "C" fn(P, c_uint);
    gtk gtk_grid_set_column_spacing: unsafe extern "C" fn(P, c_uint);
    gtk gtk_button_new_with_label: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_button_set_label: unsafe extern "C" fn(P, *const c_char);
    gtk gtk_button_get_label: unsafe extern "C" fn(P) -> *const c_char;
    gtk gtk_button_clicked: unsafe extern "C" fn(P);
    gtk gtk_entry_new: unsafe extern "C" fn() -> P;
    gtk gtk_entry_set_text: unsafe extern "C" fn(P, *const c_char);
    gtk gtk_entry_get_text: unsafe extern "C" fn(P) -> *const c_char;
    gtk gtk_label_new: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_label_set_text: unsafe extern "C" fn(P, *const c_char);
    gtk gtk_label_get_text: unsafe extern "C" fn(P) -> *const c_char;
    gtk gtk_widget_show_all: unsafe extern "C" fn(P);
    gtk gtk_widget_destroy: unsafe extern "C" fn(P);
    gtk gtk_widget_get_allocated_width: unsafe extern "C" fn(P) -> c_int;
    gtk gtk_main: unsafe extern "C" fn();
    gtk gtk_main_quit: unsafe extern "C" fn();
    gtk gtk_main_level: unsafe extern "C" fn() -> c_uint;
    gtk gtk_events_pending: unsafe extern "C" fn() -> GBool;
    gtk gtk_main_iteration_do: unsafe extern "C" fn(GBool) -> GBool;
    gtk gtk_message_dialog_new: unsafe extern "C" fn(P, c_int, c_int, c_int, *const c_char, ...) -> P;
    gtk gtk_dialog_run: unsafe extern "C" fn(P) -> c_int;
    gobject g_signal_connect_data: unsafe extern "C" fn(P, *const c_char, P, P, P, c_int) -> c_ulong;
    gobject g_object_ref_sink: unsafe extern "C" fn(P) -> P;
    gobject g_object_unref: unsafe extern "C" fn(P);
    glib g_timeout_add: unsafe extern "C" fn(c_uint, P, P) -> c_uint;
}

static GTK: OnceLock<Gtk> = OnceLock::new();
static BIBS: OnceLock<Bibs> = OnceLock::new();
static MELDER: OnceLock<Melder> = OnceLock::new();

/// Die Namen, unter denen die drei Bibliotheken auf diesem System heissen.
fn namen() -> [&'static str; 3] {
    if cfg!(windows) { ["libgtk-3-0.dll", "libgobject-2.0-0.dll", "libglib-2.0-0.dll"] }
    else if cfg!(target_os = "macos") { ["libgtk-3.0.dylib", "libgobject-2.0.0.dylib", "libglib-2.0.0.dylib"] }
    else { ["libgtk-3.so.0", "libgobject-2.0.so.0", "libglib-2.0.so.0"] }
}

/// Wo GTK gesucht wird: der Ordner aus `GTK_INIT(pfad)`, dann
/// `DHRT_GTK_PATH`, dann der Suchweg des Systems, zuletzt die Orte, an denen
/// es bekannte Programme mitbringen (fuer die Probe: Inkscape unter Windows,
/// Homebrew unter macOS).
fn ordner(pfad: &str) -> Vec<Option<std::path::PathBuf>> {
    let mut v = Vec::new();
    if !pfad.is_empty() { v.push(Some(pfad.into())); }
    if let Ok(p) = std::env::var("DHRT_GTK_PATH") { if !p.is_empty() { v.push(Some(p.into())); } }
    v.push(None);
    if cfg!(windows) { v.push(Some(r"C:\Program Files\Inkscape\bin".into())); }
    if cfg!(target_os = "macos") {
        v.push(Some("/opt/homebrew/lib".into()));
        v.push(Some("/usr/local/lib".into()));
    }
    v
}

unsafe fn eine_laden(o: &Option<std::path::PathBuf>, name: &str) -> Result<Library, libloading::Error> {
    match o {
        None => Library::new(name),
        Some(d) => {
            let p = d.join(name);
            #[cfg(windows)]
            {
                // Die DLLs, von denen GTK abhaengt, liegen daneben -- mit
                // diesem Schalter sucht Windows sie im Ordner der Datei.
                use libloading::os::windows::{Library as W, LOAD_WITH_ALTERED_SEARCH_PATH};
                W::load_with_flags(&p, LOAD_WITH_ALTERED_SEARCH_PATH).map(Library::from)
            }
            #[cfg(not(windows))]
            { Library::new(&p) }
        }
    }
}

fn bibs_laden(pfad: &str) -> Result<Bibs, String> {
    let [g, o, l] = namen();
    let mut versucht = Vec::new();
    for ort in ordner(pfad) {
        unsafe {
            match eine_laden(&ort, g) {
                Ok(gtk) => {
                    let gobject = eine_laden(&ort, o).map_err(|e| format!("{} ({})", o, e))?;
                    let glib = eine_laden(&ort, l).map_err(|e| format!("{} ({})", l, e))?;
                    return Ok(Bibs { gtk, gobject, glib });
                }
                Err(_) => versucht.push(match &ort { Some(d) => d.display().to_string(), None => "Suchweg des Systems".into() }),
            }
        }
    }
    Err(format!("GTK 3 nicht gefunden ({} in: {}) -- unter Linux das Paket libgtk-3-0, unter macOS brew install gtk+3, \
                 unter Windows den Ordner mit {} als GTK_INIT(pfad) oder DHRT_GTK_PATH",
                g, versucht.join(", "), g))
}

fn gtk(r: &Ruf) -> Result<&'static Gtk, Fehler> {
    GTK.get().ok_or_else(|| r.fehler("GTK ist nicht bereit -- erst GTK_INIT() rufen"))
}

// ------------------------------------------------------------ Widgets

#[derive(Clone, Copy, PartialEq, Debug)]
enum Art { Fenster, Kiste, Raster, Knopf, Feld, Beschriftung, Dialog }

/// Was hinter einem GTKWIDGET-Handle steht. Das Modul haelt eine eigene
/// Referenz (`g_object_ref_sink`), damit der Zeiger auch nach dem Schliessen
/// des Fensters gueltig bleibt -- ein geschlossenes Widget ist ein
/// Grabstein von GTK, kein Absturz.
struct Widget { p: P, art: Art }

impl Drop for Widget {
    fn drop(&mut self) {
        if let Some(g) = GTK.get() { unsafe { (g.g_object_unref)(self.p) } }
    }
}

const WIDGET: u32 = 0;

fn neues(r: &Ruf, g: &Gtk, p: P, art: Art) -> Result<(), Fehler> {
    if p.is_null() { return Err(r.fehler("GTK hat das Widget nicht angelegt")); }
    unsafe { (g.g_object_ref_sink)(p) };
    r.gib_handle(WIDGET, Box::new(Widget { p, art }));
    Ok(())
}

fn c_text(r: &Ruf, t: &str) -> Result<CString, Fehler> {
    CString::new(t).map_err(|_| r.fehler("der Text enthaelt ein Nullzeichen"))
}

unsafe fn aus_c(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

// ------------------------------------------------------------ Signale

/// Was an einem verbundenen Signal haengt (Daten des Rueckrufs von GTK).
struct Verbindung { signal: String, tag: String }

thread_local! {
    /// Der Aufruf von `GTK_MAIN`, solange er laeuft: Signale rufen dessen
    /// FUNCREF. Ein roher Zeiger, weil GTK den Rueckruf ohne Rust-Lebenszeit
    /// gibt; gueltig genau zwischen Setzen und Loeschen in `main`.
    static LAUFENDER: Cell<*const c_void> = const { Cell::new(std::ptr::null()) };
    /// Laeuft gerade ein Rueckruf? Dann wird ein Signal, das er ausloest
    /// (GTK_SET_TEXT -> "changed"), hinten angestellt statt verschachtelt.
    static IM_RUECKRUF: Cell<bool> = const { Cell::new(false) };
    static ANGESTELLT: RefCell<VecDeque<(String, String)>> = const { RefCell::new(VecDeque::new()) };
    static GESCHEITERT: Cell<bool> = const { Cell::new(false) };
    /// Offene Fenster (GTK_WINDOW_COUNT); bei 0 endet GTK_MAIN von selbst.
    static FENSTER: Cell<i64> = const { Cell::new(0) };
}

/// Ein Signal ist da: in GTK_MAIN die FUNCREF rufen, sonst ein Ereignis.
/// Das Ergebnis ist die Antwort an GTK (bei "delete-event": TRUE = nicht
/// schliessen).
fn ausliefern(tag: &str, signal: &str) -> GBool {
    let laufend = LAUFENDER.with(|l| l.get());
    if laufend.is_null() {
        if let Some(m) = MELDER.get() { m.melden(signal, tag); }
        return 0;
    }
    if IM_RUECKRUF.with(|i| i.get()) {
        // Die Antwort an GTK ist dann immer FALSE -- eine Luecke, siehe
        // Entwurf ("verschachtelte Signale").
        ANGESTELLT.with(|a| a.borrow_mut().push_back((tag.to_string(), signal.to_string())));
        return 0;
    }
    let r: &Ruf = unsafe { &*(laufend as *const Ruf) };
    let mut antwort = rufen_jetzt(r, tag, signal);
    loop {
        let naechstes = ANGESTELLT.with(|a| a.borrow_mut().pop_front());
        match naechstes {
            Some((t, s)) => { rufen_jetzt(r, &t, &s); }
            None => break,
        }
        if GESCHEITERT.with(|g| g.get()) { antwort = 0; break; }
    }
    antwort
}

fn rufen_jetzt(r: &Ruf, tag: &str, signal: &str) -> GBool {
    if GESCHEITERT.with(|g| g.get()) { return 0; }
    IM_RUECKRUF.with(|i| i.set(true));
    let erg = r.rufe(0, &[Wert::Text(tag.to_string()), Wert::Text(signal.to_string())]);
    IM_RUECKRUF.with(|i| i.set(false));
    match erg {
        Ok(Wert::Bool(true)) => 1,
        Ok(_) => 0,
        Err(Fehler) => {
            // Der Fehler steht schon im Aufruf von GTK_MAIN; die Schleife endet.
            GESCHEITERT.with(|g| g.set(true));
            if let Some(g) = GTK.get() { unsafe { (g.gtk_main_quit)() } }
            0
        }
    }
}

/// Der Rueckruf an GTK, mit G_CONNECT_SWAPPED verbunden: die Daten kommen
/// ZUERST, das Objekt zuletzt -- so passt EINE Form auf Signale mit null,
/// einem oder zwei weiteren Argumenten ("clicked", "delete-event" ...).
unsafe extern "C" fn signal_kam(daten: P, _a: P, _b: P) -> GBool {
    let v = &*(daten as *const Verbindung);
    std::panic::catch_unwind(|| ausliefern(&v.tag, &v.signal)).unwrap_or(0)
}

unsafe extern "C" fn verbindung_frei(daten: P, _closure: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Verbindung)); }
}

unsafe extern "C" fn zeit_kam(daten: P) -> GBool {
    let v = Box::from_raw(daten as *mut Verbindung);
    let _ = std::panic::catch_unwind(|| ausliefern(&v.tag, &v.signal));
    0 // einmal
}

unsafe extern "C" fn fenster_weg(_w: P, _d: P) {
    let n = FENSTER.with(|f| { let n = f.get() - 1; f.set(n.max(0)); n });
    if n <= 0 {
        if let Some(g) = GTK.get() {
            if (g.gtk_main_level)() > 0 { (g.gtk_main_quit)() }
        }
    }
}

fn verbinden(g: &Gtk, p: P, signal: &str, tag: &str, r: &Ruf) -> Result<(), Fehler> {
    let name = c_text(r, signal)?;
    let v = Box::into_raw(Box::new(Verbindung { signal: signal.to_string(), tag: tag.to_string() }));
    let id = unsafe {
        (g.g_signal_connect_data)(p, name.as_ptr(), signal_kam as *const () as P, v as P,
                                  verbindung_frei as *const () as P, 2 /* G_CONNECT_SWAPPED */)
    };
    if id == 0 {
        unsafe { drop(Box::from_raw(v)) };
        return Err(r.fehler(&format!("das Widget hat kein Signal '{}'", signal)));
    }
    Ok(())
}

// ------------------------------------------------------------ Befehle

fn init(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = if r.anzahl() > 0 { r.text(0)? } else { "" };
    if GTK.get().is_some() { r.gib_bool(true); return Ok(()); }
    let melder = r.melder("gtk")?;
    let bibs = bibs_laden(pfad).map_err(|e| r.fehler(&e))?;
    let tafel = unsafe { Gtk::aus(&bibs) }.map_err(|e| r.fehler(&e))?;
    let bereit = unsafe { (tafel.gtk_init_check)(std::ptr::null_mut(), std::ptr::null_mut()) } != 0;
    if !bereit {
        // Kein Bildschirm: die Bibliothek bleibt geladen, GTK aber unbenutzbar.
        let _ = BIBS.set(bibs);
        r.gib_bool(false);
        return Ok(());
    }
    let _ = BIBS.set(bibs);
    let _ = GTK.set(tafel);
    let _ = MELDER.set(melder);
    r.gib_bool(true);
    Ok(())
}

fn version(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (mi, mu) = unsafe { ((g.gtk_get_minor_version)(), (g.gtk_get_micro_version)()) };
    r.gib_text(&format!("3.{}.{}", mi, mu));
    Ok(())
}

fn window(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let titel = c_text(r, r.text(0)?)?;
    let b = r.ganz_oder(1, 400)? as c_int;
    let h = r.ganz_oder(2, 300)? as c_int;
    let p = unsafe { (g.gtk_window_new)(0) };
    if p.is_null() { return Err(r.fehler("GTK hat das Fenster nicht angelegt")); }
    unsafe {
        (g.gtk_window_set_title)(p, titel.as_ptr());
        (g.gtk_window_set_default_size)(p, b, h);
        (g.gtk_container_set_border_width)(p, 10);
        (g.g_signal_connect_data)(p, c"destroy".as_ptr(), fenster_weg as *const () as P,
                                  std::ptr::null_mut(), std::ptr::null_mut(), 0);
    }
    FENSTER.with(|f| f.set(f.get() + 1));
    neues(r, g, p, Art::Fenster)
}

fn kiste(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let senkrecht = if r.anzahl() > 0 { r.schalter(0)? } else { true };
    let abstand = r.ganz_oder(1, 6)? as c_int;
    let p = unsafe { (g.gtk_box_new)(senkrecht as c_int, abstand) };
    neues(r, g, p, Art::Kiste)
}

fn raster(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let abstand = r.ganz_oder(0, 6)?.max(0) as c_uint;
    let p = unsafe { (g.gtk_grid_new)() };
    if !p.is_null() {
        unsafe { (g.gtk_grid_set_row_spacing)(p, abstand); (g.gtk_grid_set_column_spacing)(p, abstand); }
    }
    neues(r, g, p, Art::Raster)
}

fn knopf(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let p = unsafe { (g.gtk_button_new_with_label)(t.as_ptr()) };
    neues(r, g, p, Art::Knopf)
}

fn feld(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, if r.anzahl() > 0 { r.text(0)? } else { "" })?;
    let p = unsafe { (g.gtk_entry_new)() };
    if !p.is_null() { unsafe { (g.gtk_entry_set_text)(p, t.as_ptr()) } }
    neues(r, g, p, Art::Feld)
}

fn beschriftung(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let p = unsafe { (g.gtk_label_new)(t.as_ptr()) };
    neues(r, g, p, Art::Beschriftung)
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let dehnen = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let eltern: &mut Widget = r.handle(0, WIDGET)?;
    let (ep, eart) = (eltern.p, eltern.art);
    let kind: &mut Widget = r.handle(1, WIDGET)?;
    let kp = kind.p;
    unsafe {
        match eart {
            Art::Kiste => (g.gtk_box_pack_start)(ep, kp, dehnen as GBool, 1, 0),
            Art::Fenster => (g.gtk_container_add)(ep, kp),
            Art::Raster => return Err(r.fehler("in ein Raster mit GTK_ATTACH (Spalte, Zeile)")),
            andere => return Err(r.fehler(&format!("{:?} nimmt keine Kinder auf", andere))),
        }
    }
    Ok(())
}

fn attach(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (sp, ze) = (r.ganz(2)? as c_int, r.ganz(3)? as c_int);
    let (b, h) = (r.ganz_oder(4, 1)? as c_int, r.ganz_oder(5, 1)? as c_int);
    let raster: &mut Widget = r.handle(0, WIDGET)?;
    if raster.art != Art::Raster { return Err(r.fehler("GTK_ATTACH braucht ein Raster (GTK_GRID)")); }
    let rp = raster.p;
    let kind: &mut Widget = r.handle(1, WIDGET)?;
    unsafe { (g.gtk_grid_attach)(rp, kind.p, sp, ze, b.max(1), h.max(1)) };
    Ok(())
}

fn set_text(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let w: &mut Widget = r.handle(0, WIDGET)?;
    unsafe {
        match w.art {
            Art::Feld => (g.gtk_entry_set_text)(w.p, t.as_ptr()),
            Art::Beschriftung => (g.gtk_label_set_text)(w.p, t.as_ptr()),
            Art::Knopf => (g.gtk_button_set_label)(w.p, t.as_ptr()),
            Art::Fenster => (g.gtk_window_set_title)(w.p, t.as_ptr()),
            andere => return Err(r.fehler(&format!("{:?} hat keinen Text", andere))),
        }
    }
    Ok(())
}

fn text(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let w: &mut Widget = r.handle(0, WIDGET)?;
    let t = unsafe {
        match w.art {
            Art::Feld => aus_c((g.gtk_entry_get_text)(w.p)),
            Art::Beschriftung => aus_c((g.gtk_label_get_text)(w.p)),
            Art::Knopf => aus_c((g.gtk_button_get_label)(w.p)),
            Art::Fenster => aus_c((g.gtk_window_get_title)(w.p)),
            _ => String::new(),
        }
    };
    r.gib_text(&t);
    Ok(())
}

fn width(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let w: &mut Widget = r.handle(0, WIDGET)?;
    r.gib_ganz(unsafe { (g.gtk_widget_get_allocated_width)(w.p) } as i64);
    Ok(())
}

fn show(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let w: &mut Widget = r.handle(0, WIDGET)?;
    unsafe { (g.gtk_widget_show_all)(w.p) };
    Ok(())
}

fn connect(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let signal = r.text(1)?;
    let tag = r.text(2)?;
    let w: &mut Widget = r.handle(0, WIDGET)?;
    let p = w.p;
    verbinden(g, p, signal, tag, r)
}

fn timeout(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let ms = r.ganz(0)?.clamp(0, u32::MAX as i64) as c_uint;
    let tag = r.text(1)?;
    let v = Box::into_raw(Box::new(Verbindung { signal: "timeout".into(), tag: tag.to_string() }));
    unsafe { (g.g_timeout_add)(ms, zeit_kam as *const () as P, v as P) };
    Ok(())
}

fn click(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let w: &mut Widget = r.handle(0, WIDGET)?;
    if w.art != Art::Knopf { return Err(r.fehler("GTK_CLICK braucht einen Knopf")); }
    unsafe { (g.gtk_button_clicked)(w.p) };
    Ok(())
}

fn main(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    if !LAUFENDER.with(|l| l.get()).is_null() {
        return Err(r.fehler("GTK_MAIN laeuft schon"));
    }
    if FENSTER.with(|f| f.get()) <= 0 {
        return Err(r.fehler("kein offenes Fenster -- GTK_MAIN kaeme nie zurueck"));
    }
    GESCHEITERT.with(|x| x.set(false));
    LAUFENDER.with(|l| l.set(r as *const Ruf as *const c_void));
    unsafe { (g.gtk_main)() };
    LAUFENDER.with(|l| l.set(std::ptr::null()));
    ANGESTELLT.with(|a| a.borrow_mut().clear());
    if GESCHEITERT.with(|x| x.replace(false)) { return Err(Fehler); }
    Ok(())
}

fn quit(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    unsafe { if (g.gtk_main_level)() > 0 { (g.gtk_main_quit)() } }
    Ok(())
}

fn iterate(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let mut n = 0i64;
    // Hoechstens 1000 auf einmal -- ein Zeitgeber mit 0 ms hielte sonst
    // die Schleife des Programms an.
    unsafe {
        while n < 1000 && (g.gtk_events_pending)() != 0 {
            (g.gtk_main_iteration_do)(0);
            n += 1;
        }
    }
    r.gib_ganz(n);
    Ok(())
}

fn window_count(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_ganz(FENSTER.with(|f| f.get()));
    Ok(())
}

fn message(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let art = if r.anzahl() > 2 { r.text(2)?.to_ascii_lowercase() } else { "info".into() };
    let (typ, knoepfe) = match art.as_str() {
        "info" => (0, 1),       // GTK_MESSAGE_INFO, GTK_BUTTONS_OK
        "warning" => (1, 1),
        "question" => (2, 4),   // GTK_BUTTONS_YES_NO
        "error" => (3, 1),
        andere => return Err(r.fehler(&format!("Art '{}' -- erwartet info, warning, question oder error", andere))),
    };
    let eltern: &mut Widget = r.handle(0, WIDGET)?;
    let ep = eltern.p;
    let antwort = unsafe {
        let d = (g.gtk_message_dialog_new)(ep, 1 | 2, typ, knoepfe, c"%s".as_ptr(), t.as_ptr());
        if d.is_null() { return Err(r.fehler("GTK hat den Dialog nicht angelegt")); }
        let a = (g.gtk_dialog_run)(d);
        (g.gtk_widget_destroy)(d);
        a
    };
    r.gib_text(match antwort { -5 => "ok", -6 => "cancel", -8 => "yes", -9 => "no", _ => "" });
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let w: &mut Widget = r.handle(0, WIDGET)?;
    // Zerstoeren (schliesst ein Fenster, nimmt ein Kind aus dem Behaelter),
    // dann die eigene Referenz abgeben (Drop).
    unsafe { (g.gtk_widget_destroy)(w.p) };
    r.handle_frei(0, WIDGET)?;
    Ok(())
}

// Nur damit der Compiler Art::Dialog nicht als ungenutzt meldet: Dialoge
// leben in der Probe nur innerhalb von GTK_MESSAGE.
#[allow(dead_code)]
const _DIALOG: Art = Art::Dialog;

modul!("gtk",
    befehle: [
        befehl!("GTK_INIT", "GTK_INIT(path: STRING = \"\") AS BOOLEAN", init),
        befehl!("GTK_VERSION$", "GTK_VERSION$() AS STRING", version),
        befehl!("GTK_WINDOW", "GTK_WINDOW(title: STRING, width: INTEGER = 400, height: INTEGER = 300) AS GTKWIDGET", window),
        befehl!("GTK_BOX", "GTK_BOX(vertical: BOOLEAN = TRUE, spacing: INTEGER = 6) AS GTKWIDGET", kiste),
        befehl!("GTK_GRID", "GTK_GRID(spacing: INTEGER = 6) AS GTKWIDGET", raster),
        befehl!("GTK_BUTTON", "GTK_BUTTON(label: STRING) AS GTKWIDGET", knopf),
        befehl!("GTK_ENTRY", "GTK_ENTRY(text: STRING = \"\") AS GTKWIDGET", feld),
        befehl!("GTK_LABEL", "GTK_LABEL(text: STRING) AS GTKWIDGET", beschriftung),
        befehl!("GTK_ADD", "GTK_ADD(parent: GTKWIDGET, child: GTKWIDGET, expand: BOOLEAN = FALSE)", add),
        befehl!("GTK_ATTACH", "GTK_ATTACH(grid: GTKWIDGET, child: GTKWIDGET, column: INTEGER, row: INTEGER, width: INTEGER = 1, height: INTEGER = 1)", attach),
        befehl!("GTK_SET_TEXT", "GTK_SET_TEXT(widget: GTKWIDGET, text: STRING)", set_text),
        befehl!("GTK_TEXT$", "GTK_TEXT$(widget: GTKWIDGET) AS STRING", text),
        befehl!("GTK_WIDTH", "GTK_WIDTH(widget: GTKWIDGET) AS INTEGER", width),
        befehl!("GTK_SHOW", "GTK_SHOW(widget: GTKWIDGET)", show),
        befehl!("GTK_CONNECT", "GTK_CONNECT(widget: GTKWIDGET, signal: STRING, tag: STRING)", connect),
        befehl!("GTK_TIMEOUT", "GTK_TIMEOUT(ms: INTEGER, tag: STRING)", timeout),
        befehl!("GTK_CLICK", "GTK_CLICK(button: GTKWIDGET)", click),
        befehl!("GTK_MAIN", "GTK_MAIN(handler: FUNCREF)", main),
        befehl!("GTK_QUIT", "GTK_QUIT()", quit),
        befehl!("GTK_ITERATE", "GTK_ITERATE() AS INTEGER", iterate),
        befehl!("GTK_WINDOW_COUNT", "GTK_WINDOW_COUNT() AS INTEGER", window_count),
        befehl!("GTK_MESSAGE$", "GTK_MESSAGE$(parent: GTKWIDGET, text: STRING, kind: STRING = \"info\") AS STRING", message),
        befehl!("GTK_FREE", "GTK_FREE(widget: GTKWIDGET)", free),
    ],
    arten: [art!("GTKWIDGET", "GTK_FREE", Widget)],
    abi: 2);

doku!(
    befehle: [
        ("GTK_INIT", "laedt GTK 3 und meldet, ob es einen Bildschirm gibt", "loads GTK 3 and tells whether there is a display"),
        ("GTK_MAIN", "die Schleife von GTK; jedes Signal ruft handler(tag$, signal$)", "GTK's main loop; each signal calls handler(tag$, signal$)"),
        ("GTK_ITERATE", "arbeitet ab, was ansteht; Signale werden Ereignisse (MODULE_EVENT_NEXT)", "processes what is pending; signals become events (MODULE_EVENT_NEXT)"),
        ("GTK_CONNECT", "verbindet ein Signal mit einem Kennwort (tag)", "connects a signal to a tag"),
    ],
    meldungen: []);
