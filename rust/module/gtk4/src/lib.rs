//! GTK 4 fuer Drachenhauch -- eine PROBE als eigenes Modul (Schnittstelle 2),
//! kein fertiges Modul. Entwurf und Messungen:
//! `docs/intern/entwurf-modul-gtk4.md`; das Modul fuer GTK 3: `../gtk`.
//!
//! Gebaut wie `gtk` (GTK wird erst zur Laufzeit geladen, eine eigene Tafel
//! der C-Funktionen, Signale mit Kennwort, zwei Schleifen), aber an den
//! Stellen, an denen GTK 4 anders ist:
//! - keine `gtk_main`: `GTK4_MAIN` laeuft in einer `GMainLoop`,
//!   `GTK4_ITERATE` in `g_main_context_iteration`;
//! - Dialoge warten nicht: `GTK4_MESSAGE` und `GTK4_FILE_OPEN` melden ihre
//!   Antwort als Signal "response" mit dem Kennwort, die Antwort liest
//!   `GTK4_RESULT$(tag)`; `GTK4_MESSAGE$` baut das Warten nach (eine eigene
//!   Schleife, bis die Antwort da ist);
//! - Menues sind ein Modell (`GMenu`) mit Aktionen (`GSimpleAction`), Kuerzel
//!   ein `GtkShortcutController`;
//! - Kinder kommen mit `gtk_box_append`/`gtk_window_set_child`, Fenster
//!   zeigt `gtk_window_present`, zerstoert `gtk_window_destroy`.

use drachenhauch_modul::{art, befehl, modul, Fehler, Melder, Ruf, Wert};
use libloading::Library;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::OnceLock;

type P = *mut c_void;
type GBool = c_int;
type GType = usize;

struct Bibs { gtk: Library, gobject: Library, glib: Library, gio: Library }

macro_rules! tafel {
    ($($lib:ident $name:ident : $t:ty;)*) => {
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

type F0 = unsafe extern "C" fn() -> P;
type FP = unsafe extern "C" fn(P);
type FPP = unsafe extern "C" fn(P) -> P;
type FPs = unsafe extern "C" fn(P, *const c_char);
type FPg = unsafe extern "C" fn(P) -> *const c_char;
type FPb = unsafe extern "C" fn(P) -> GBool;
type FPsetb = unsafe extern "C" fn(P, GBool);
type FT = unsafe extern "C" fn() -> GType;

tafel! {
    gtk gtk_init_check: unsafe extern "C" fn() -> GBool;
    gtk gtk_get_major_version: unsafe extern "C" fn() -> c_uint;
    gtk gtk_get_minor_version: unsafe extern "C" fn() -> c_uint;
    gtk gtk_get_micro_version: unsafe extern "C" fn() -> c_uint;
    gtk gtk_window_get_type: FT;
    gtk gtk_box_get_type: FT;
    gtk gtk_button_get_type: FT;
    gtk gtk_check_button_get_type: FT;
    gtk gtk_label_get_type: FT;
    gtk gtk_editable_get_type: FT;
    gtk gtk_drop_down_get_type: FT;
    gtk gtk_widget_get_type: FT;
    gtk gtk_window_new: F0;
    gtk gtk_window_set_title: FPs;
    gtk gtk_window_get_title: FPg;
    gtk gtk_window_set_default_size: unsafe extern "C" fn(P, c_int, c_int);
    gtk gtk_window_set_child: unsafe extern "C" fn(P, P);
    gtk gtk_window_present: FP;
    gtk gtk_window_destroy: FP;
    gtk gtk_box_new: unsafe extern "C" fn(c_int, c_int) -> P;
    gtk gtk_box_append: unsafe extern "C" fn(P, P);
    gtk gtk_box_remove: unsafe extern "C" fn(P, P);
    gtk gtk_widget_set_hexpand: FPsetb;
    gtk gtk_widget_set_vexpand: FPsetb;
    gtk gtk_widget_set_visible: FPsetb;
    gtk gtk_widget_get_parent: FPP;
    gtk gtk_widget_get_width: unsafe extern "C" fn(P) -> c_int;
    gtk gtk_widget_set_margin_start: unsafe extern "C" fn(P, c_int);
    gtk gtk_widget_set_margin_end: unsafe extern "C" fn(P, c_int);
    gtk gtk_widget_set_margin_top: unsafe extern "C" fn(P, c_int);
    gtk gtk_widget_set_margin_bottom: unsafe extern "C" fn(P, c_int);
    gtk gtk_widget_insert_action_group: unsafe extern "C" fn(P, *const c_char, P);
    gtk gtk_widget_add_controller: unsafe extern "C" fn(P, P);
    gtk gtk_widget_activate_action_variant: unsafe extern "C" fn(P, *const c_char, P) -> GBool;
    gtk gtk_button_new_with_mnemonic: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_button_set_label: FPs;
    gtk gtk_button_get_label: FPg;
    gtk gtk_check_button_new_with_mnemonic: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_check_button_get_active: FPb;
    gtk gtk_check_button_set_active: FPsetb;
    gtk gtk_label_new: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_label_set_text: FPs;
    gtk gtk_label_get_text: FPg;
    gtk gtk_entry_new: F0;
    gtk gtk_editable_set_text: FPs;
    gtk gtk_editable_get_text: FPg;
    gtk gtk_drop_down_new_from_strings: unsafe extern "C" fn(*const *const c_char) -> P;
    gtk gtk_drop_down_get_selected: unsafe extern "C" fn(P) -> c_uint;
    gtk gtk_drop_down_get_selected_item: FPP;
    gtk gtk_string_object_get_string: FPg;
    gtk gtk_popover_menu_bar_new_from_model: FPP;
    gtk gtk_shortcut_controller_new: F0;
    gtk gtk_shortcut_controller_set_scope: unsafe extern "C" fn(P, c_int);
    gtk gtk_shortcut_controller_add_shortcut: unsafe extern "C" fn(P, P);
    gtk gtk_shortcut_new: unsafe extern "C" fn(P, P) -> P;
    gtk gtk_shortcut_trigger_parse_string: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_named_action_new: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_alert_dialog_new: unsafe extern "C" fn(*const c_char, ...) -> P;
    gtk gtk_alert_dialog_set_buttons: unsafe extern "C" fn(P, *const *const c_char);
    gtk gtk_alert_dialog_set_cancel_button: unsafe extern "C" fn(P, c_int);
    gtk gtk_alert_dialog_choose: unsafe extern "C" fn(P, P, P, P, P);
    gtk gtk_alert_dialog_choose_finish: unsafe extern "C" fn(P, P, *mut P) -> c_int;
    gtk gtk_file_dialog_new: F0;
    gtk gtk_file_dialog_set_title: FPs;
    gtk gtk_file_dialog_open: unsafe extern "C" fn(P, P, P, P, P);
    gtk gtk_file_dialog_open_finish: unsafe extern "C" fn(P, P, *mut P) -> P;
    gtk gtk_builder_new: F0;
    gtk gtk_native_get_renderer: FPP;
    gtk gtk_builder_add_from_string: unsafe extern "C" fn(P, *const c_char, isize, *mut P) -> GBool;
    gtk gtk_builder_get_object: unsafe extern "C" fn(P, *const c_char) -> P;
    gobject g_signal_connect_data: unsafe extern "C" fn(P, *const c_char, P, P, P, c_int) -> c_ulong;
    gobject g_signal_parse_name: unsafe extern "C" fn(*const c_char, GType, *mut c_uint, *mut u32, GBool) -> GBool;
    gobject g_object_ref_sink: FPP;
    gobject g_signal_emit_by_name: unsafe extern "C" fn(P, *const c_char, ...);
    gobject g_object_ref: FPP;
    gobject g_object_unref: FP;
    gobject g_object_get_data: unsafe extern "C" fn(P, *const c_char) -> P;
    gobject g_object_set_data: unsafe extern "C" fn(P, *const c_char, P);
    gobject g_type_is_a: unsafe extern "C" fn(GType, GType) -> GBool;
    gobject g_type_name: unsafe extern "C" fn(GType) -> *const c_char;
    glib g_main_loop_new: unsafe extern "C" fn(P, GBool) -> P;
    glib g_main_loop_run: FP;
    glib g_main_loop_quit: FP;
    glib g_main_loop_unref: FP;
    glib g_main_context_pending: unsafe extern "C" fn(P) -> GBool;
    glib g_main_context_iteration: unsafe extern "C" fn(P, GBool) -> GBool;
    glib g_timeout_add: unsafe extern "C" fn(c_uint, P, P) -> c_uint;
    glib g_free: FP;
    glib g_error_free: FP;
    gio g_menu_new: F0;
    gio g_menu_append: unsafe extern "C" fn(P, *const c_char, *const c_char);
    gio g_menu_append_submenu: unsafe extern "C" fn(P, *const c_char, P);
    gio g_simple_action_group_new: F0;
    gio g_simple_action_new: unsafe extern "C" fn(*const c_char, P) -> P;
    gio g_action_map_add_action: unsafe extern "C" fn(P, P);
    gio g_file_get_path: unsafe extern "C" fn(P) -> *mut c_char;
    gio g_cancellable_new: F0;
    gio g_cancellable_cancel: FP;
}

struct Typen { window: GType, kiste: GType, button: GType, check: GType, label: GType, editable: GType, drop: GType, widget: GType }

static GTK: OnceLock<Gtk> = OnceLock::new();
static TYPEN: OnceLock<Typen> = OnceLock::new();
static BIBS: OnceLock<Bibs> = OnceLock::new();
static MELDER: OnceLock<Melder> = OnceLock::new();

/// Je Bibliothek die Namen auf diesem System; unter Windows zuerst der
/// MSVC-Bau (gvsbuild: `gtk-4-1.dll`), dann MSYS2 (`libgtk-4-1.dll`).
fn namen() -> [&'static [&'static str]; 4] {
    if cfg!(windows) {
        [&["gtk-4-1.dll", "libgtk-4-1.dll"], &["gobject-2.0-0.dll", "libgobject-2.0-0.dll"],
         &["glib-2.0-0.dll", "libglib-2.0-0.dll"], &["gio-2.0-0.dll", "libgio-2.0-0.dll"]]
    } else if cfg!(target_os = "macos") {
        [&["libgtk-4.1.dylib"], &["libgobject-2.0.0.dylib"], &["libglib-2.0.0.dylib"], &["libgio-2.0.0.dylib"]]
    } else {
        [&["libgtk-4.so.1"], &["libgobject-2.0.so.0"], &["libglib-2.0.so.0"], &["libgio-2.0.so.0"]]
    }
}

fn ordner(pfad: &str) -> Vec<Option<PathBuf>> {
    if !pfad.is_empty() { return vec![Some(pfad.into())]; }
    if let Ok(p) = std::env::var("DHRT_GTK4_PATH") { if !p.is_empty() { return vec![Some(p.into())]; } }
    let mut v = vec![None];
    if cfg!(target_os = "macos") { v.push(Some("/opt/homebrew/lib".into())); v.push(Some("/usr/local/lib".into())); }
    v
}

unsafe fn eine_laden(o: &Option<PathBuf>, name: &str) -> Result<Library, libloading::Error> {
    match o {
        None => Library::new(name),
        Some(d) => {
            let p = d.join(name);
            #[cfg(windows)]
            {
                // Wie im Modul gtk: GTK laedt selbst nach (Bildlader,
                // Medien), und das sucht nur im Suchweg.
                use libloading::os::windows::{Library as W, LOAD_WITH_ALTERED_SEARCH_PATH};
                use std::os::windows::ffi::OsStrExt;
                #[link(name = "kernel32")]
                extern "system" { fn SetDllDirectoryW(ordner: *const u16) -> i32; }
                let breit: Vec<u16> = d.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                SetDllDirectoryW(breit.as_ptr());
                W::load_with_flags(&p, LOAD_WITH_ALTERED_SEARCH_PATH).map(Library::from)
            }
            #[cfg(not(windows))]
            { Library::new(&p) }
        }
    }
}

fn bibs_laden(pfad: &str) -> Result<Bibs, String> {
    let n = namen();
    let mut versucht = Vec::new();
    for ort in ordner(pfad) {
        for (i, gtkname) in n[0].iter().enumerate() {
            if let Some(d) = &ort { if !d.join(gtkname).is_file() { continue; } }
            if let Ok(gtk) = unsafe { eine_laden(&ort, gtkname) } {
                let rest = |k: usize| -> Result<Library, String> {
                    let name = n[k].get(i).or(n[k].first()).copied().unwrap_or("");
                    unsafe { eine_laden(&ort, name) }.map_err(|e| format!("{} ({})", name, e))
                };
                return Ok(Bibs { gtk, gobject: rest(1)?, glib: rest(2)?, gio: rest(3)? });
            }
        }
        versucht.push(match &ort { Some(d) => d.display().to_string(), None => "Suchweg des Systems".into() });
    }
    Err(format!("GTK 4 nicht gefunden ({} in: {}) -- unter Linux das Paket libgtk-4-1, unter macOS brew install gtk4, \
                 unter Windows den Ordner bin eines GTK-4-Baus (gvsbuild) als GTK4_INIT(pfad) oder DHRT_GTK4_PATH",
                n[0].join(" / "), versucht.join(", ")))
}

fn gtk(r: &Ruf) -> Result<&'static Gtk, Fehler> {
    GTK.get().ok_or_else(|| r.fehler("GTK 4 ist nicht bereit -- erst GTK4_INIT() rufen"))
}

fn c_text(r: &Ruf, t: &str) -> Result<CString, Fehler> {
    CString::new(t).map_err(|_| r.fehler("der Text enthaelt ein Nullzeichen"))
}

unsafe fn aus_c(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

unsafe fn typ_von(p: P) -> GType { **(p as *const *const GType) }
unsafe fn ist(g: &Gtk, p: P, t: GType) -> bool { (g.g_type_is_a)(typ_von(p), t) != 0 }

// ------------------------------------------------------------ OpenGL

/// GDK 4 macht beim Start und beim Zeichnen seinen eigenen OpenGL-Kontext
/// aktuell (auch wenn es mit Cairo zeichnet) -- danach zeichnet raylib im
/// selben Faden ins Leere, ihr Fenster bleibt schwarz. Die Wache merkt sich
/// den Kontext, der vor dem Befehl aktuell war, und stellt ihn danach
/// wieder her. Nur Windows (wgl); unter Linux waere es glX/EGL.
struct GlWache { dc: P, rc: P }

#[cfg(windows)]
#[link(name = "opengl32")]
extern "system" {
    fn wglGetCurrentContext() -> P;
    fn wglGetCurrentDC() -> P;
    fn wglMakeCurrent(dc: P, rc: P) -> i32;
}

impl GlWache {
    fn neu() -> GlWache {
        #[cfg(windows)]
        unsafe { GlWache { dc: wglGetCurrentDC(), rc: wglGetCurrentContext() } }
        #[cfg(not(windows))]
        GlWache { dc: std::ptr::null_mut(), rc: std::ptr::null_mut() }
    }
}

impl Drop for GlWache {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            if std::env::var_os("DHRT_GTK4_GL_LASSEN").is_some_and(|v| !v.is_empty()) { return; }
            if !self.rc.is_null() && wglGetCurrentContext() != self.rc { wglMakeCurrent(self.dc, self.rc); }
        }
        let _ = (self.dc, self.rc);
    }
}

// ------------------------------------------------------------ Widgets

#[derive(Clone, Copy, PartialEq, Debug)]
enum Art { Fenster, Kiste, Knopf, Kaestchen, Beschriftung, Feld, Klappliste, Menue, Widget }

unsafe fn art_von(g: &Gtk, p: P) -> Art {
    let t = TYPEN.get().unwrap();
    // GtkCheckButton ist in GTK 4 KEIN GtkButton mehr -- eigene Klasse.
    if ist(g, p, t.window) { Art::Fenster }
    else if ist(g, p, t.check) { Art::Kaestchen }
    else if ist(g, p, t.button) { Art::Knopf }
    else if ist(g, p, t.label) { Art::Beschriftung }
    else if ist(g, p, t.editable) { Art::Feld }
    else if ist(g, p, t.drop) { Art::Klappliste }
    else if ist(g, p, t.kiste) { Art::Kiste }
    else { Art::Widget }
}

/// Ein Widget -- oder ein Menue: dann ist `p` das `GMenu` und `fenster` das
/// Fenster, dessen Aktionsgruppe die Punkte ausloesen.
struct Widget { p: P, art: Art }

impl Drop for Widget {
    fn drop(&mut self) { if let Some(g) = GTK.get() { unsafe { (g.g_object_unref)(self.p) } } }
}

const WIDGET: u32 = 0;

fn neues(r: &Ruf, g: &Gtk, p: P) -> Result<(), Fehler> {
    if p.is_null() { return Err(r.fehler("GTK hat das Widget nicht angelegt")); }
    let art = unsafe { (g.g_object_ref_sink)(p); art_von(g, p) };
    if art == Art::Fenster { unsafe { fenster_zaehlen(g, p) } }
    r.gib_handle(WIDGET, Box::new(Widget { p, art }));
    Ok(())
}

fn widget(r: &Ruf, i: usize) -> Result<(P, Art), Fehler> {
    let w: &mut Widget = r.handle(i, WIDGET)?;
    Ok((w.p, w.art))
}

// ------------------------------------------------------------ Signale

struct Verbindung { signal: String, tag: String }

thread_local! {
    static LAUFENDER: Cell<*const c_void> = const { Cell::new(std::ptr::null()) };
    static SCHLEIFE: Cell<P> = const { Cell::new(std::ptr::null_mut()) };
    static IM_RUECKRUF: Cell<bool> = const { Cell::new(false) };
    static ANGESTELLT: RefCell<VecDeque<(String, String)>> = const { RefCell::new(VecDeque::new()) };
    static GESCHEITERT: Cell<bool> = const { Cell::new(false) };
    static FENSTER: Cell<i64> = const { Cell::new(0) };
    /// Antworten der Dialoge nach Kennwort (GTK4_RESULT$).
    static ANTWORTEN: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    /// Offene Dialoge nach Kennwort: ihr GCancellable (GTK4_DIALOG_CANCEL).
    static OFFEN: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
}

fn ausliefern(tag: &str, signal: &str) -> GBool {
    let laufend = LAUFENDER.with(|l| l.get());
    if laufend.is_null() {
        if let Some(m) = MELDER.get() { m.melden(signal, tag); }
        return 0;
    }
    if IM_RUECKRUF.with(|i| i.get()) {
        ANGESTELLT.with(|a| a.borrow_mut().push_back((tag.to_string(), signal.to_string())));
        return 0;
    }
    let r: &Ruf = unsafe { &*(laufend as *const Ruf) };
    let antwort = rufen_jetzt(r, tag, signal);
    loop {
        if GESCHEITERT.with(|g| g.get()) { return 0; }
        match ANGESTELLT.with(|a| a.borrow_mut().pop_front()) {
            Some((t, s)) => { rufen_jetzt(r, &t, &s); }
            None => break,
        }
    }
    antwort
}

fn beenden() {
    let s = SCHLEIFE.with(|s| s.get());
    if let (Some(g), false) = (GTK.get(), s.is_null()) { unsafe { (g.g_main_loop_quit)(s) } }
}

fn rufen_jetzt(r: &Ruf, tag: &str, signal: &str) -> GBool {
    if GESCHEITERT.with(|g| g.get()) { return 0; }
    IM_RUECKRUF.with(|i| i.set(true));
    let erg = r.rufe(0, &[Wert::Text(tag.to_string()), Wert::Text(signal.to_string())]);
    IM_RUECKRUF.with(|i| i.set(false));
    match erg {
        Ok(Wert::Bool(true)) => 1,
        Ok(_) => 0,
        Err(Fehler) => { GESCHEITERT.with(|g| g.set(true)); beenden(); 0 }
    }
}

unsafe extern "C" fn signal_kam(daten: P, _a: P, _b: P) -> GBool {
    let v = &*(daten as *const Verbindung);
    std::panic::catch_unwind(|| ausliefern(&v.tag, &v.signal)).unwrap_or(0)
}

unsafe extern "C" fn verbindung_frei(daten: P, _c: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Verbindung)); }
}

unsafe extern "C" fn zeit_kam(daten: P) -> GBool {
    let v = Box::from_raw(daten as *mut Verbindung);
    let _ = std::panic::catch_unwind(|| ausliefern(&v.tag, &v.signal));
    0
}

unsafe extern "C" fn fenster_weg(_w: P, _d: P) {
    let n = FENSTER.with(|f| { let n = f.get() - 1; f.set(n.max(0)); n });
    if n <= 0 { beenden(); }
}

unsafe fn fenster_zaehlen(g: &Gtk, p: P) {
    let k = c"dh-fenster";
    if !(g.g_object_get_data)(p, k.as_ptr()).is_null() { return; }
    (g.g_object_set_data)(p, k.as_ptr(), 1 as P);
    (g.g_signal_connect_data)(p, c"destroy".as_ptr(), fenster_weg as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
    FENSTER.with(|f| f.set(f.get() + 1));
}

unsafe fn verbinden_roh(g: &Gtk, p: P, signal: &str, tag: &str) -> bool {
    let Ok(name) = CString::new(signal) else { return false };
    let (mut id, mut d) = (0 as c_uint, 0u32);
    if (g.g_signal_parse_name)(name.as_ptr(), typ_von(p), &mut id, &mut d, 1) == 0 { return false; }
    let v = Box::into_raw(Box::new(Verbindung { signal: signal.into(), tag: tag.into() }));
    let id = (g.g_signal_connect_data)(p, name.as_ptr(), signal_kam as *const () as P, v as P, verbindung_frei as *const () as P, 2);
    if id == 0 { drop(Box::from_raw(v)); }
    id != 0
}

// ------------------------------------------------------------ Befehle

fn init(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let pfad = if r.anzahl() > 0 { r.text(0)? } else { "" };
    if GTK.get().is_some() { r.gib_bool(true); return Ok(()); }
    let melder = r.melder("gtk4")?;
    let bibs = bibs_laden(pfad).map_err(|e| r.fehler(&e))?;
    let tafel = unsafe { Gtk::aus(&bibs) }.map_err(|e| r.fehler(&e))?;
    let bereit = unsafe { (tafel.gtk_init_check)() } != 0;
    let _ = BIBS.set(bibs);
    if !bereit { r.gib_bool(false); return Ok(()); }
    let g = &tafel;
    let t = unsafe { Typen {
        window: (g.gtk_window_get_type)(), kiste: (g.gtk_box_get_type)(), button: (g.gtk_button_get_type)(),
        check: (g.gtk_check_button_get_type)(), label: (g.gtk_label_get_type)(), editable: (g.gtk_editable_get_type)(),
        drop: (g.gtk_drop_down_get_type)(), widget: (g.gtk_widget_get_type)(),
    } };
    let _ = TYPEN.set(t);
    let _ = GTK.set(tafel);
    let _ = MELDER.set(melder);
    r.gib_bool(true);
    Ok(())
}

fn version(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let v = unsafe { ((g.gtk_get_major_version)(), (g.gtk_get_minor_version)(), (g.gtk_get_micro_version)()) };
    r.gib_text(&format!("{}.{}.{}", v.0, v.1, v.2));
    Ok(())
}

fn window(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let titel = c_text(r, r.text(0)?)?;
    let (b, h) = (r.ganz_oder(1, 400)? as c_int, r.ganz_oder(2, 300)? as c_int);
    let p = unsafe { (g.gtk_window_new)() };
    if p.is_null() { return Err(r.fehler("GTK hat das Fenster nicht angelegt")); }
    unsafe { (g.gtk_window_set_title)(p, titel.as_ptr()); (g.gtk_window_set_default_size)(p, b, h); }
    neues(r, g, p)
}

fn kiste(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let senkrecht = if r.anzahl() > 0 { r.schalter(0)? } else { true };
    let abstand = r.ganz_oder(1, 6)? as c_int;
    let p = unsafe { (g.gtk_box_new)(senkrecht as c_int, abstand) };
    if !p.is_null() {
        unsafe {
            for f in [g.gtk_widget_set_margin_start, g.gtk_widget_set_margin_end, g.gtk_widget_set_margin_top, g.gtk_widget_set_margin_bottom] { f(p, 6) }
        }
    }
    neues(r, g, p)
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let dehnen = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let (ep, eart) = widget(r, 0)?;
    let (kp, _) = widget(r, 1)?;
    unsafe {
        match eart {
            Art::Kiste => {
                (g.gtk_box_append)(ep, kp);
                if dehnen { (g.gtk_widget_set_hexpand)(kp, 1); (g.gtk_widget_set_vexpand)(kp, 1); }
            }
            Art::Fenster => (g.gtk_window_set_child)(ep, kp),
            andere => return Err(r.fehler(&format!("{:?} nimmt keine Kinder auf", andere))),
        }
    }
    Ok(())
}

fn knopf(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let p = unsafe { (g.gtk_button_new_with_mnemonic)(t.as_ptr()) };
    neues(r, g, p)
}

fn beschriftung(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let p = unsafe { (g.gtk_label_new)(t.as_ptr()) };
    neues(r, g, p)
}

fn feld(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, if r.anzahl() > 0 { r.text(0)? } else { "" })?;
    let p = unsafe { (g.gtk_entry_new)() };
    if !p.is_null() { unsafe { (g.gtk_editable_set_text)(p, t.as_ptr()) } }
    neues(r, g, p)
}

fn checkbox(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let an = if r.anzahl() > 1 { r.schalter(1)? } else { false };
    let p = unsafe { (g.gtk_check_button_new_with_mnemonic)(t.as_ptr()) };
    if !p.is_null() { unsafe { (g.gtk_check_button_set_active)(p, an as GBool) } }
    neues(r, g, p)
}

fn dropdown(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let mut texte = Vec::new();
    for e in r.feld(0)? {
        match e { Wert::Text(t) => texte.push(c_text(r, &t)?), _ => return Err(r.fehler("items: nur Texte")) }
    }
    let mut zeiger: Vec<*const c_char> = texte.iter().map(|t| t.as_ptr()).collect();
    zeiger.push(std::ptr::null());
    let p = unsafe { (g.gtk_drop_down_new_from_strings)(zeiger.as_ptr()) };
    neues(r, g, p)
}

fn show(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    unsafe { if art == Art::Fenster { (g.gtk_window_present)(p) } else { (g.gtk_widget_set_visible)(p, 1) } }
    Ok(())
}

fn set_text(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let (p, art) = widget(r, 0)?;
    unsafe {
        match art {
            Art::Feld => (g.gtk_editable_set_text)(p, t.as_ptr()),
            Art::Beschriftung => (g.gtk_label_set_text)(p, t.as_ptr()),
            Art::Knopf => (g.gtk_button_set_label)(p, t.as_ptr()),
            Art::Fenster => (g.gtk_window_set_title)(p, t.as_ptr()),
            andere => return Err(r.fehler(&format!("{:?} hat keinen Text", andere))),
        }
    }
    Ok(())
}

fn get_text(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let t = unsafe {
        match art {
            Art::Feld => aus_c((g.gtk_editable_get_text)(p)),
            Art::Beschriftung => aus_c((g.gtk_label_get_text)(p)),
            Art::Knopf => aus_c((g.gtk_button_get_label)(p)),
            Art::Fenster => aus_c((g.gtk_window_get_title)(p)),
            Art::Klappliste => {
                let o = (g.gtk_drop_down_get_selected_item)(p);
                if o.is_null() { String::new() } else { aus_c((g.gtk_string_object_get_string)(o)) }
            }
            andere => return Err(r.fehler(&format!("{:?} hat keinen Text", andere))),
        }
    };
    r.gib_text(&t);
    Ok(())
}

fn get_checked(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Kaestchen { return Err(r.fehler("kein Kaestchen")); }
    r.gib_bool(unsafe { (g.gtk_check_button_get_active)(p) } != 0);
    Ok(())
}

fn get_selected(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Klappliste { return Err(r.fehler("keine Klappliste")); }
    let i = unsafe { (g.gtk_drop_down_get_selected)(p) };
    r.gib_ganz(if i == c_uint::MAX { -1 } else { i as i64 });
    Ok(())
}

fn get_width(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    r.gib_ganz(unsafe { (g.gtk_widget_get_width)(p) } as i64);
    Ok(())
}

/// Der Renderer eines gezeigten Fensters (GskGLRenderer, GskVulkanRenderer,
/// GskCairoRenderer ...), umschaltbar ueber GSK_RENDERER.
fn renderer(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(r.fehler("GTK4_RENDERER$ braucht ein Fenster")); }
    let re = unsafe { (g.gtk_native_get_renderer)(p) };
    r.gib_text(&if re.is_null() { String::new() } else { unsafe { aus_c((g.g_type_name)(typ_von(re))) } });
    Ok(())
}

fn connect(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (signal, tag) = (r.text(1)?, r.text(2)?);
    let (p, _) = widget(r, 0)?;
    if unsafe { verbinden_roh(g, p, signal, tag) } { Ok(()) } else {
        Err(r.fehler(&format!("{} hat kein Signal '{}'", unsafe { aus_c((g.g_type_name)(typ_von(p))) }, signal)))
    }
}

fn timeout(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let ms = r.ganz(0)?.clamp(0, u32::MAX as i64) as c_uint;
    let tag = r.text(1)?;
    let v = Box::into_raw(Box::new(Verbindung { signal: "timeout".into(), tag: tag.into() }));
    unsafe { (g.g_timeout_add)(ms, zeit_kam as *const () as P, v as P) };
    Ok(())
}

fn button_click(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    // gtk_widget_activate drueckte den Knopf sichtbar und meldete "clicked"
    // erst nach einer Viertelsekunde -- darum das Signal selbst.
    if !matches!(art, Art::Knopf | Art::Kaestchen) { return Err(r.fehler("kein Knopf")); }
    unsafe { (g.g_signal_emit_by_name)(p, c"clicked".as_ptr()) };
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    unsafe {
        if art == Art::Fenster { (g.gtk_window_destroy)(p) }
        else {
            // GTK 4 hat kein gtk_widget_destroy: ein Kind verlaesst seine Kiste.
            let eltern = (g.gtk_widget_get_parent)(p);
            if !eltern.is_null() && ist(g, eltern, TYPEN.get().unwrap().kiste) { (g.gtk_box_remove)(eltern, p) }
        }
    }
    r.handle_frei(0, WIDGET)?;
    Ok(())
}

fn main(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    if !LAUFENDER.with(|l| l.get()).is_null() { return Err(r.fehler("GTK4_MAIN laeuft schon")); }
    if FENSTER.with(|f| f.get()) <= 0 { return Err(r.fehler("kein offenes Fenster -- GTK4_MAIN kaeme nie zurueck")); }
    GESCHEITERT.with(|x| x.set(false));
    let schleife = unsafe { (g.g_main_loop_new)(std::ptr::null_mut(), 0) };
    SCHLEIFE.with(|s| s.set(schleife));
    LAUFENDER.with(|l| l.set(r as *const Ruf as *const c_void));
    unsafe { (g.g_main_loop_run)(schleife) };
    LAUFENDER.with(|l| l.set(std::ptr::null()));
    SCHLEIFE.with(|s| s.set(std::ptr::null_mut()));
    unsafe { (g.g_main_loop_unref)(schleife) };
    ANGESTELLT.with(|a| a.borrow_mut().clear());
    if GESCHEITERT.with(|x| x.replace(false)) { return Err(Fehler); }
    Ok(())
}

fn quit(r: &mut Ruf) -> Result<(), Fehler> { gtk(r)?; beenden(); Ok(()) }

fn iterate(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let mut n = 0i64;
    unsafe {
        while n < 1000 && (g.g_main_context_pending)(std::ptr::null_mut()) != 0 {
            (g.g_main_context_iteration)(std::ptr::null_mut(), 0);
            n += 1;
        }
    }
    r.gib_ganz(n);
    Ok(())
}

fn window_count(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(FENSTER.with(|f| f.get())); Ok(()) }

// ------------------------------------------------------------ Menues als Modell

/// Die Menueleiste eines Fensters: ein `GMenu` als Modell, eine
/// `GtkPopoverMenuBar` darueber, eine Aktionsgruppe "dh" und ein
/// Kuerzel-Controller am Fenster. Das Modell und die Gruppe haengen als
/// Daten am Widget der Leiste.
fn menubar(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (fenster, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(r.fehler("GTK4_MENUBAR braucht das Fenster")); }
    unsafe {
        let modell = (g.g_menu_new)();
        let leiste = (g.gtk_popover_menu_bar_new_from_model)(modell);
        let gruppe = (g.g_simple_action_group_new)();
        (g.gtk_widget_insert_action_group)(fenster, c"dh".as_ptr(), gruppe);
        let kuerzel = (g.gtk_shortcut_controller_new)();
        (g.gtk_shortcut_controller_set_scope)(kuerzel, 2 /* GLOBAL */);
        (g.gtk_widget_add_controller)(fenster, kuerzel);
        (g.g_object_set_data)(leiste, c"dh-modell".as_ptr(), modell);
        (g.g_object_set_data)(leiste, c"dh-gruppe".as_ptr(), gruppe);
        (g.g_object_set_data)(leiste, c"dh-kuerzel".as_ptr(), kuerzel);
        neues(r, g, leiste)?;
    }
    Ok(())
}

/// Ein Untermenue: ein weiteres `GMenu`, das Handle zeigt auf das Modell und
/// erbt Gruppe und Kuerzel der Leiste.
fn menu(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let w: &mut Widget = r.handle(0, WIDGET)?;
    let (lp, lart) = (w.p, w.art);
    unsafe {
        let (eltern_modell, gruppe, kuerzel) = match lart {
            Art::Widget => (
                (g.g_object_get_data)(lp, c"dh-modell".as_ptr()),
                (g.g_object_get_data)(lp, c"dh-gruppe".as_ptr()),
                (g.g_object_get_data)(lp, c"dh-kuerzel".as_ptr())),
            Art::Menue => (lp, (g.g_object_get_data)(lp, c"dh-gruppe".as_ptr()), (g.g_object_get_data)(lp, c"dh-kuerzel".as_ptr())),
            _ => return Err(r.fehler("kein Menue")),
        };
        if eltern_modell.is_null() { return Err(r.fehler("keine Menueleiste (GTK4_MENUBAR)")); }
        let unter = (g.g_menu_new)();
        (g.g_menu_append_submenu)(eltern_modell, t.as_ptr(), unter);
        (g.g_object_set_data)(unter, c"dh-gruppe".as_ptr(), gruppe);
        (g.g_object_set_data)(unter, c"dh-kuerzel".as_ptr(), kuerzel);
        (g.g_object_ref)(unter);
        r.gib_handle(WIDGET, Box::new(Widget { p: unter, art: Art::Menue }));
    }
    Ok(())
}

static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Ein Menuepunkt: eine Aktion "dh.aN" in der Gruppe, deren "activate" das
/// Kennwort meldet; das Kuerzel ruft dieselbe Aktion.
fn menu_item(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = c_text(r, r.text(1)?)?;
    let tag = r.text(2)?;
    let kuerzel_text = if r.anzahl() > 3 { r.text(3)? } else { "" };
    let (menue, art) = widget(r, 0)?;
    if art != Art::Menue { return Err(r.fehler("GTK4_MENU_ITEM braucht ein Menue (GTK4_MENU)")); }
    let name = format!("a{}", ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let voll = format!("dh.{}", name);
    let (cname, cvoll) = (c_text(r, &name)?, c_text(r, &voll)?);
    unsafe {
        let gruppe = (g.g_object_get_data)(menue, c"dh-gruppe".as_ptr());
        let aktion = (g.g_simple_action_new)(cname.as_ptr(), std::ptr::null_mut());
        if !verbinden_roh(g, aktion, "activate", tag) { return Err(r.fehler("die Aktion laesst sich nicht verbinden")); }
        (g.g_action_map_add_action)(gruppe, aktion);
        (g.g_object_unref)(aktion);
        (g.g_menu_append)(menue, text.as_ptr(), cvoll.as_ptr());
        if !kuerzel_text.is_empty() {
            let k = c_text(r, kuerzel_text)?;
            let ausloeser = (g.gtk_shortcut_trigger_parse_string)(k.as_ptr());
            if ausloeser.is_null() { return Err(r.fehler(&format!("das Kuerzel '{}' versteht GTK nicht", kuerzel_text))); }
            let tat = (g.gtk_named_action_new)(cvoll.as_ptr());
            let kuerzel = (g.g_object_get_data)(menue, c"dh-kuerzel".as_ptr());
            (g.gtk_shortcut_controller_add_shortcut)(kuerzel, (g.gtk_shortcut_new)(ausloeser, tat));
        }
    }
    r.gib_text(&voll);
    Ok(())
}

/// Eine Aktion des Fensters ausloesen, wie es der Menuepunkt taete.
fn action(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let name = c_text(r, r.text(1)?)?;
    let (p, _) = widget(r, 0)?;
    let ok = unsafe { (g.gtk_widget_activate_action_variant)(p, name.as_ptr(), std::ptr::null_mut()) };
    r.gib_bool(ok != 0);
    Ok(())
}

// ------------------------------------------------------------ Dialoge ohne Warten

/// Was am Rueckruf eines Dialogs haengt.
struct Frage { tag: String, datei: bool, knoepfe: Vec<String> }

unsafe extern "C" fn antwort_kam(quelle: P, ergebnis: P, daten: P) {
    let f = Box::from_raw(daten as *mut Frage);
    let Some(g) = GTK.get() else { return };
    let mut fehler: P = std::ptr::null_mut();
    let antwort = if f.datei {
        let datei = (g.gtk_file_dialog_open_finish)(quelle, ergebnis, &mut fehler);
        if datei.is_null() { String::new() } else {
            let p = (g.g_file_get_path)(datei);
            let t = aus_c(p);
            (g.g_free)(p as P);
            (g.g_object_unref)(datei);
            t
        }
    } else {
        let i = (g.gtk_alert_dialog_choose_finish)(quelle, ergebnis, &mut fehler);
        if i >= 0 { f.knoepfe.get(i as usize).cloned().unwrap_or_default() } else { String::new() }
    };
    if !fehler.is_null() { (g.g_error_free)(fehler) }
    (g.g_object_unref)(quelle);
    if let Some(c) = OFFEN.with(|o| o.borrow_mut().remove(&f.tag)) { (g.g_object_unref)(c as P) }
    ANTWORTEN.with(|a| a.borrow_mut().insert(f.tag.clone(), antwort));
    // Die Antwort eines wartenden Dialogs (GTK4_MESSAGE$) holt der Befehl
    // selbst ab; sie ist kein Signal des Programms.
    if !f.tag.starts_with("dh-warten-") {
        let _ = std::panic::catch_unwind(|| ausliefern(&f.tag, "response"));
    }
}

/// Ein Meldungsdialog mit Knoepfen, der nicht wartet.
unsafe fn frage_stellen(r: &Ruf, g: &Gtk, eltern: P, text: &str, knoepfe: &[&str], tag: &str) -> Result<(), Fehler> {
    let t = c_text(r, text)?;
    let d = (g.gtk_alert_dialog_new)(c"%s".as_ptr(), t.as_ptr());
    let ck: Vec<CString> = knoepfe.iter().map(|k| CString::new(*k).unwrap()).collect();
    let mut z: Vec<*const c_char> = ck.iter().map(|c| c.as_ptr()).collect();
    z.push(std::ptr::null());
    (g.gtk_alert_dialog_set_buttons)(d, z.as_ptr());
    (g.gtk_alert_dialog_set_cancel_button)(d, (knoepfe.len() as c_int) - 1);
    ANTWORTEN.with(|a| a.borrow_mut().remove(tag));
    let f = Box::into_raw(Box::new(Frage { tag: tag.into(), datei: false, knoepfe: knoepfe.iter().map(|k| k.to_string()).collect() }));
    let c = (g.g_cancellable_new)();
    OFFEN.with(|o| o.borrow_mut().insert(tag.into(), c as usize));
    (g.gtk_alert_dialog_choose)(d, eltern, c, antwort_kam as *const () as P, f as P);
    Ok(())
}

fn message(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (text, tag) = (r.text(1)?, r.text(2)?);
    let (ep, _) = widget(r, 0)?;
    unsafe { frage_stellen(r, g, ep, text, &["Ja", "Nein"], tag) }
}

/// Dieselbe Frage, aber wartend wie gtk_dialog_run in GTK 3: eine eigene
/// Schleife, bis die Antwort da ist. Signale, die dabei kommen, laufen wie
/// sonst (in GTK4_MAIN angestellt, sonst Ereignisse).
fn message_wartend(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let text = r.text(1)?;
    let frist = r.ganz_oder(2, 0)?;
    let (ep, _) = widget(r, 0)?;
    let tag = format!("dh-warten-{}", ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let start = std::time::Instant::now();
    let mut abgebrochen = false;
    // Die Antwort dieses Dialogs ist kein Signal des Programms: nicht melden.
    unsafe { frage_stellen(r, g, ep, text, &["Ja", "Nein"], &tag)? };
    loop {
        if let Some(a) = ANTWORTEN.with(|a| a.borrow_mut().remove(&tag)) { r.gib_text(&a); break; }
        // Die Frist: blockierend warten (may_block) hiesse, bis zum naechsten
        // Ereignis zu schlafen -- darum nicht blockieren, aber kurz schlafen.
        if frist > 0 && !abgebrochen && start.elapsed().as_millis() as i64 >= frist {
            abgebrochen = true;
            if let Some(c) = OFFEN.with(|o| o.borrow().get(&tag).copied()) { unsafe { (g.g_cancellable_cancel)(c as P) } }
        }
        if unsafe { (g.g_main_context_iteration)(std::ptr::null_mut(), (frist <= 0) as GBool) } == 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    Ok(())
}

fn file_open(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (titel, tag) = (c_text(r, r.text(1)?)?, r.text(2)?);
    let (ep, _) = widget(r, 0)?;
    unsafe {
        let d = (g.gtk_file_dialog_new)();
        (g.gtk_file_dialog_set_title)(d, titel.as_ptr());
        ANTWORTEN.with(|a| a.borrow_mut().remove(tag));
        let f = Box::into_raw(Box::new(Frage { tag: tag.into(), datei: true, knoepfe: vec![] }));
        let c = (g.g_cancellable_new)();
        OFFEN.with(|o| o.borrow_mut().insert(tag.into(), c as usize));
        (g.gtk_file_dialog_open)(d, ep, c, antwort_kam as *const () as P, f as P);
    }
    Ok(())
}

/// Einen offenen Dialog abbrechen (wie der Abbrechen-Knopf); "" = alle.
fn dialog_cancel(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let tag = r.text(0)?;
    let offen: Vec<usize> = OFFEN.with(|o| o.borrow().iter().filter(|(k, _)| tag.is_empty() || k.as_str() == tag).map(|(_, c)| *c).collect());
    for c in &offen { unsafe { (g.g_cancellable_cancel)(*c as P) } }
    r.gib_ganz(offen.len() as i64);
    Ok(())
}

fn result(r: &mut Ruf) -> Result<(), Fehler> {
    let tag = r.text(0)?;
    let a = ANTWORTEN.with(|a| a.borrow().get(tag).cloned());
    r.gib_text(&a.unwrap_or_default());
    Ok(())
}

// ------------------------------------------------------------ Oberflaeche

/// Der Wert eines Attributs in einem Tag (`name="x"` oder `name='x'`).
fn attribut(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(i) = rest.find(name) {
        let davor = rest[..i].chars().last();
        let nach = rest[i + name.len()..].trim_start();
        if davor.is_some_and(|c| c.is_whitespace()) && nach.starts_with('=') {
            let wert = nach[1..].trim_start();
            let q = wert.chars().next()?;
            if q == '"' || q == '\'' {
                let ende = wert[1..].find(q)?;
                return Some(wert[1..1 + ende].to_string());
            }
        }
        rest = &rest[i + name.len()..];
    }
    None
}

/// GTK 4 laedt keine Oberflaeche mit `<signal handler="x">`, solange kein
/// Scope eine Funktion `x` kennt -- und der C-Scope gibt dem Rueckruf den
/// Namen nicht mit. Darum: die Signale vor dem Laden herausnehmen und sich
/// merken (id des Objekts, Signal, Handler); ein Objekt ohne id bekommt
/// eine. Danach verbindet das Modul sie selbst, mit dem Handler als
/// Kennwort -- wie `GTK_BUILDER` im Modul fuer GTK 3.
fn signale_herausnehmen(xml: &str) -> (String, Vec<(String, String, String)>) {
    let mut aus = String::with_capacity(xml.len());
    let mut signale = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut rest = xml;
    let mut n = 0;
    while let Some(a) = rest.find('<') {
        aus.push_str(&rest[..a]);
        let Some(e) = rest[a..].find('>') else { aus.push_str(&rest[a..]); rest = ""; break };
        let tag = &rest[a..a + e + 1];
        rest = &rest[a + e + 1..];
        let leer = tag.ends_with("/>");
        if tag.starts_with("<object") && (tag.len() == 7 || tag[7..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')) {
            let id = attribut(tag, "id").unwrap_or_else(|| { n += 1; format!("dh_objekt_{}", n) });
            if attribut(tag, "id").is_none() {
                aus.push_str(&format!("<object id=\"{}\"{}", id, &tag[7..]));
            } else {
                aus.push_str(tag);
            }
            if !leer { ids.push(id); }
        } else if tag.starts_with("</object") {
            ids.pop();
            aus.push_str(tag);
        } else if tag.starts_with("<signal") {
            if let (Some(s), Some(h), Some(id)) = (attribut(tag, "name"), attribut(tag, "handler"), ids.last()) {
                signale.push((id.clone(), s, h));
            }
            if !leer {
                if let Some(z) = rest.find("</signal>") { rest = &rest[z + 9..]; }
            }
        } else {
            aus.push_str(tag);
        }
    }
    aus.push_str(rest);
    (aus, signale)
}

fn builder_widget(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (roh, id) = (r.text(0)?, c_text(r, r.text(1)?)?);
    // GTK4_BUILDER_WIDGET(..., raw) laedt die Datei unveraendert (zum Messen).
    let (xml, signale) = if r.anzahl() > 2 && r.schalter(2)? { (roh.to_string(), vec![]) } else { signale_herausnehmen(roh) };
    unsafe {
        let b = (g.gtk_builder_new)();
        let mut fehler: P = std::ptr::null_mut();
        if (g.gtk_builder_add_from_string)(b, xml.as_ptr() as *const c_char, xml.len() as isize, &mut fehler) == 0 {
            let t = if fehler.is_null() { "?".into() } else { aus_c(*((fehler as *const u8).add(8) as *const *const c_char)) };
            if !fehler.is_null() { (g.g_error_free)(fehler) }
            (g.g_object_unref)(b);
            return Err(r.fehler(&format!("die Oberflaeche laesst sich nicht laden: {}", t)));
        }
        for (oid, s, h) in &signale {
            let c = c_text(r, oid)?;
            let o = (g.gtk_builder_get_object)(b, c.as_ptr());
            if o.is_null() || !verbinden_roh(g, o, s, h) {
                (g.g_object_unref)(b);
                return Err(r.fehler(&format!("das Signal '{}' (handler '{}') laesst sich nicht verbinden", s, h)));
            }
        }
        let p = (g.gtk_builder_get_object)(b, id.as_ptr());
        if p.is_null() || !ist(g, p, TYPEN.get().unwrap().widget) { (g.g_object_unref)(b); return Err(r.fehler("kein Widget dieser id")); }
        (g.g_object_ref)(p);
        (g.g_object_unref)(b);
        let erg = neues(r, g, p);
        (g.g_object_unref)(p);
        erg
    }
}

modul!("gtk4",
    befehle: [
        befehl!("GTK4_INIT", "GTK4_INIT(path: STRING = \"\") AS BOOLEAN", init),
        befehl!("GTK4_VERSION$", "GTK4_VERSION$() AS STRING", version),
        befehl!("GTK4_WINDOW", "GTK4_WINDOW(title: STRING, width: INTEGER = 400, height: INTEGER = 300) AS GTK4WIDGET", window),
        befehl!("GTK4_BOX", "GTK4_BOX(vertical: BOOLEAN = TRUE, spacing: INTEGER = 6) AS GTK4WIDGET", kiste),
        befehl!("GTK4_ADD", "GTK4_ADD(parent: GTK4WIDGET, child: GTK4WIDGET, expand: BOOLEAN = FALSE)", add),
        befehl!("GTK4_BUTTON", "GTK4_BUTTON(label: STRING) AS GTK4WIDGET", knopf),
        befehl!("GTK4_LABEL", "GTK4_LABEL(text: STRING) AS GTK4WIDGET", beschriftung),
        befehl!("GTK4_ENTRY", "GTK4_ENTRY(text: STRING = \"\") AS GTK4WIDGET", feld),
        befehl!("GTK4_CHECKBOX", "GTK4_CHECKBOX(label: STRING, checked: BOOLEAN = FALSE) AS GTK4WIDGET", checkbox),
        befehl!("GTK4_DROPDOWN", "GTK4_DROPDOWN(items: ARRAY) AS GTK4WIDGET", dropdown),
        befehl!("GTK4_SHOW", "GTK4_SHOW(widget: GTK4WIDGET)", show),
        befehl!("GTK4_SET_TEXT", "GTK4_SET_TEXT(widget: GTK4WIDGET, text: STRING)", set_text),
        befehl!("GTK4_GET_TEXT$", "GTK4_GET_TEXT$(widget: GTK4WIDGET) AS STRING", get_text),
        befehl!("GTK4_GET_CHECKED", "GTK4_GET_CHECKED(widget: GTK4WIDGET) AS BOOLEAN", get_checked),
        befehl!("GTK4_GET_SELECTED", "GTK4_GET_SELECTED(widget: GTK4WIDGET) AS INTEGER", get_selected),
        befehl!("GTK4_RENDERER$", "GTK4_RENDERER$(window: GTK4WIDGET) AS STRING", renderer),
        befehl!("GTK4_GET_WIDTH", "GTK4_GET_WIDTH(widget: GTK4WIDGET) AS INTEGER", get_width),
        befehl!("GTK4_CONNECT", "GTK4_CONNECT(widget: GTK4WIDGET, signal: STRING, tag: STRING)", connect),
        befehl!("GTK4_TIMEOUT", "GTK4_TIMEOUT(ms: INTEGER, tag: STRING)", timeout),
        befehl!("GTK4_BUTTON_CLICK", "GTK4_BUTTON_CLICK(button: GTK4WIDGET)", button_click),
        befehl!("GTK4_FREE", "GTK4_FREE(widget: GTK4WIDGET)", free),
        befehl!("GTK4_MAIN", "GTK4_MAIN(handler: FUNCREF)", main),
        befehl!("GTK4_QUIT", "GTK4_QUIT()", quit),
        befehl!("GTK4_ITERATE", "GTK4_ITERATE() AS INTEGER", iterate),
        befehl!("GTK4_WINDOW_COUNT", "GTK4_WINDOW_COUNT() AS INTEGER", window_count),
        befehl!("GTK4_MENUBAR", "GTK4_MENUBAR(window: GTK4WIDGET) AS GTK4WIDGET", menubar),
        befehl!("GTK4_MENU", "GTK4_MENU(parent: GTK4WIDGET, label: STRING) AS GTK4WIDGET", menu),
        befehl!("GTK4_MENU_ITEM$", "GTK4_MENU_ITEM$(menu: GTK4WIDGET, label: STRING, tag: STRING, shortcut: STRING = \"\") AS STRING", menu_item),
        befehl!("GTK4_ACTION", "GTK4_ACTION(widget: GTK4WIDGET, name: STRING) AS BOOLEAN", action),
        befehl!("GTK4_MESSAGE", "GTK4_MESSAGE(parent: GTK4WIDGET, text: STRING, tag: STRING)", message),
        befehl!("GTK4_MESSAGE$", "GTK4_MESSAGE$(parent: GTK4WIDGET, text: STRING, timeout_ms: INTEGER = 0) AS STRING", message_wartend),
        befehl!("GTK4_DIALOG_CANCEL", "GTK4_DIALOG_CANCEL(tag: STRING = \"\") AS INTEGER", dialog_cancel),
        befehl!("GTK4_FILE_OPEN", "GTK4_FILE_OPEN(parent: GTK4WIDGET, title: STRING, tag: STRING)", file_open),
        befehl!("GTK4_RESULT$", "GTK4_RESULT$(tag: STRING) AS STRING", result),
        befehl!("GTK4_BUILDER_WIDGET", "GTK4_BUILDER_WIDGET(source: STRING, id: STRING, raw: BOOLEAN = FALSE) AS GTK4WIDGET", builder_widget),
    ],
    arten: [art!("GTK4WIDGET", "GTK4_FREE", Widget)],
    abi: 2);
