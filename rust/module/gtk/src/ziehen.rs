//! Ziehen und Ablegen innerhalb des Programms (`GTK_DRAG_SOURCE`,
//! `GTK_DROP_TARGET`) und das Rollen eines Rollbereichs.
//!
//! Gezogen wird ein Text, den sich das Modul selbst merkt: das Ziel nimmt nur,
//! was aus demselben Programm kommt, darum muss nichts durch die Auswahl des
//! Systems. Abgelegt ist erst, wenn GTK mit dem Ziehen fertig ist (aus der
//! Schleife heraus) -- das Programm darf dann auch die Widgets freigeben, die
//! daran beteiligt waren.
//!
//! Dateien aus dem Dateimanager (`GTK_DROP_FILES`) kommen als "text/uri-list"
//! und werden immer KOPIERT angenommen -- mit "verschieben" loeschte mancher
//! Dateimanager das Original. Ein Widget kann beides annehmen; die Liste der
//! Arten setzt `arten_setzen` aus beiden Tafeln. Hat ein Widget schon eine
//! eigene Ablage (Textbereich, Eingabefeld: Text hineinziehen), kommen die
//! Arten zu seinen dazu, statt sie zu ersetzen; was zu ihm gehoert, nimmt
//! das Modul dann ganz selbst an (Zeiger, Ablegen, Empfang).

use super::*;
use std::mem::ManuallyDrop;

/// `GtkTargetEntry`
#[repr(C)]
struct Zielart { name: *const c_char, flags: c_uint, info: c_uint }

/// `GtkAllocation`
#[repr(C)]
#[derive(Default)]
struct Platz { x: c_int, y: c_int, b: c_int, h: c_int }

const ZIELART: &std::ffi::CStr = c"application/x-dhrt-drag";
const DATEIART: &std::ffi::CStr = c"text/uri-list";
/// 2 = das Widget hatte schon eine eigene Ablage, 1 = nicht (beim ersten Mal gemerkt)
const EIGEN: &std::ffi::CStr = c"dh-ablage-eigen";
const SAME_APP: c_uint = 1;
const ACTION_COPY: c_int = 2;
const BUTTON1: c_uint = 1 << 8;
/// `GDK_CONTROL_MASK`
const STRG: c_int = 1 << 2;
/// `GTK_TEXT_WINDOW_WIDGET`
const TEXT_WINDOW_WIDGET: c_int = 1;
const ACTION_MOVE: c_int = 4;
const DEFAULT_MOTION: c_int = 1;
const DEFAULT_HIGHLIGHT: c_int = 2;
/// So nah am Rand eines Rollbereichs rollt er beim Ziehen mit.
const RAND: i32 = 48;

/// Was ein Widget beim Ziehen mitgibt, und wohin ein Ablegen geht.
struct Ablage { ziel: std::rc::Rc<Verbindung> }

thread_local! {
    static QUELLEN: RefCell<HashMap<usize, String>> = RefCell::new(HashMap::new());
    // ManuallyDrop: beim Ende des Fadens nicht abraeumen -- eine Funktion
    // liesse sich dann nicht mehr loslassen (die Laufzeit ist schon fort).
    static ABLAGEN: RefCell<ManuallyDrop<HashMap<usize, Ablage>>> = RefCell::new(ManuallyDrop::new(HashMap::new()));
    /// Ziele fuer Dateien von aussen, und was zuletzt abgelegt wurde.
    static DATEI_ABLAGEN: RefCell<ManuallyDrop<HashMap<usize, Ablage>>> = RefCell::new(ManuallyDrop::new(HashMap::new()));
    static DATEIEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Was gerade gezogen wird (oder zuletzt wurde), und wo darin der Zeiger
    /// zuletzt ueber einem Ziel stand.
    static GEZOGEN: RefCell<String> = const { RefCell::new(String::new()) };
    static STELLE: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    /// Rollt gerade ein Rollbereich mit: (Rollbereich, je Schritt x, y)
    static ROLLT: Cell<(P, i32, i32)> = const { Cell::new((std::ptr::null_mut(), 0, 0)) };
    /// Das Ziel, ueber dem der Zeiger zuletzt stand.
    static UEBER: Cell<P> = const { Cell::new(std::ptr::null_mut()) };
    static ROLLT_UHR: Cell<bool> = const { Cell::new(false) };
}

fn zielart() -> Zielart { Zielart { name: ZIELART.as_ptr(), flags: SAME_APP, info: 0 } }

/// Was das Widget annimmt: aus dem Programm, Dateien von aussen, beides
/// oder nichts mehr.
unsafe fn arten_setzen(g: &Gtk, p: P) {
    let intern = ABLAGEN.with(|a| a.borrow().contains_key(&(p as usize)));
    let dateien = DATEI_ABLAGEN.with(|a| a.borrow().contains_key(&(p as usize)));
    if eigene_ablage(g, p) {
        // dazu statt ersetzen: sonst liesse sich im Textbereich kein Text mehr verschieben
        let liste = (g.gtk_drag_dest_get_target_list)(p);
        if liste.is_null() { return; }
        for (art, an, flags, info) in [(ZIELART, intern, SAME_APP, 0), (DATEIART, dateien, 0, 1)] {
            let atom = (g.gdk_atom_intern)(art.as_ptr(), 0);
            (g.gtk_target_list_remove)(liste, atom);
            if an { (g.gtk_target_list_add)(liste, atom, flags, info) }
        }
        return;
    }
    let mut arten = Vec::new();
    if intern { arten.push(zielart()) }
    if dateien { arten.push(Zielart { name: DATEIART.as_ptr(), flags: 0, info: 1 }) }
    if arten.is_empty() { (g.gtk_drag_dest_unset)(p); return; }
    let aktion = if dateien { ACTION_MOVE | ACTION_COPY } else { ACTION_MOVE };
    (g.gtk_drag_dest_set)(p, DEFAULT_MOTION | DEFAULT_HIGHLIGHT, arten.as_ptr() as P, arten.len() as c_int, aktion);
}

/// Hatte das Widget eine eigene Ablage, bevor das Modul eine setzte?
unsafe fn eigene_ablage(g: &Gtk, p: P) -> bool {
    let d = (g.g_object_get_data)(p, EIGEN.as_ptr()) as usize;
    if d != 0 { return d == 2; }
    let eigen = !(g.gtk_drag_dest_get_target_list)(p).is_null();
    (g.g_object_set_data)(p, EIGEN.as_ptr(), (if eigen { 2usize } else { 1 }) as P);
    eigen
}

/// Kommt das Gezogene von aussen (Dateien)?
unsafe fn sind_dateien(g: &Gtk, p: P, ctx: P) -> Option<P> {
    let art = (g.gtk_drag_dest_find_target)(p, ctx, std::ptr::null_mut());
    (!art.is_null() && art == (g.gdk_atom_intern)(DATEIART.as_ptr(), 0)).then_some(art)
}

unsafe fn einmal(g: &Gtk, p: P, merker: &std::ffi::CStr) -> bool {
    if !(g.g_object_get_data)(p, merker.as_ptr()).is_null() { return false; }
    (g.g_object_set_data)(p, merker.as_ptr(), 1 as P);
    true
}

unsafe fn haengen(g: &Gtk, p: P, signal: &std::ffi::CStr, f: *const ()) {
    (g.g_signal_connect_data)(p, signal.as_ptr(), f as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
}

// ------------------------------------------------------------ die Quelle

pub(crate) fn drag_source(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let text = r.text(1)?.to_string();
    unsafe {
        if text.is_empty() {
            (g.gtk_drag_source_unset)(p);
            QUELLEN.with(|q| q.borrow_mut().remove(&(p as usize)));
            return Ok(());
        }
        let neu = QUELLEN.with(|q| q.borrow_mut().insert(p as usize, text)).is_none();
        if neu {
            let art = zielart();
            (g.gtk_drag_source_set)(p, BUTTON1, &art as *const Zielart as P, 1, ACTION_MOVE);
        }
        if einmal(g, p, c"dh-quelle") {
            haengen(g, p, c"drag-begin", begonnen as *const ());
            haengen(g, p, c"destroy", quelle_weg as *const ());
        }
    }
    Ok(())
}

/// Ein Bild des Widgets haengt am Zeiger, dort, wo er es gefasst hat.
unsafe extern "C" fn begonnen(p: P, ctx: P, _d: P) {
    let Some(g) = GTK.get() else { return };
    let text = QUELLEN.with(|q| q.borrow().get(&(p as usize)).cloned()).unwrap_or_default();
    GEZOGEN.with(|z| *z.borrow_mut() = text);
    let fenster = (g.gtk_widget_get_window)(p);
    if fenster.is_null() { return; }
    let mut a = Platz::default();
    (g.gtk_widget_get_allocation)(p, &mut a as *mut Platz as P);
    let (mut x, mut y) = (0, 0);
    (g.gtk_widget_get_pointer)(p, &mut x, &mut y);
    let bild = (g.gdk_pixbuf_get_from_window)(fenster, a.x, a.y, a.b, a.h);
    if bild.is_null() { return; }
    (g.gtk_drag_set_icon_pixbuf)(ctx, bild, x.clamp(0, a.b.max(1) - 1), y.clamp(0, a.h.max(1) - 1));
    (g.g_object_unref)(bild);
}

unsafe extern "C" fn quelle_weg(p: P, _d: P) {
    let _ = QUELLEN.try_with(|q| if let Ok(mut q) = q.try_borrow_mut() { q.remove(&(p as usize)); });
}

// ------------------------------------------------------------ das Ziel

pub(crate) fn drop_target(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let ziel = ziel(r, 1)?;
    // Das Kennwort "" meldet es wieder ab.
    ziel_anmelden(g, p, ziel, "drop", &ABLAGEN);
    Ok(())
}

/// Ein Ziel in die Tafel `tafel` (ABLAGEN oder DATEI_ABLAGEN); das Kennwort
/// "" meldet es dort wieder ab.
fn ziel_anmelden(g: &Gtk, p: P, ziel: Ziel, signal: &str,
                 tafel: &'static std::thread::LocalKey<RefCell<ManuallyDrop<HashMap<usize, Ablage>>>>) {
    if matches!(&ziel, Ziel::Kennwort(t) if t.is_empty()) {
        let alt = tafel.with(|a| a.borrow_mut().remove(&(p as usize)));
        unsafe { arten_setzen(g, p) };
        drop(alt);
        return;
    }
    let v = std::rc::Rc::new(Verbindung { signal: signal.into(), ziel, objekt: p });
    let alt = tafel.with(|a| a.borrow_mut().insert(p as usize, Ablage { ziel: v }));
    unsafe {
        if alt.is_none() { arten_setzen(g, p) }
        if einmal(g, p, c"dh-ziel") {
            haengen(g, p, c"drag-motion", darueber as *const ());
            haengen(g, p, c"drag-leave", hinaus as *const ());
            haengen(g, p, c"drag-drop", gefallen as *const ());
            haengen(g, p, c"drag-data-received", empfangen as *const ());
            haengen(g, p, c"destroy", ziel_weg as *const ());
        }
    }
    drop(alt);
}

pub(crate) fn drop_files(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let ziel = ziel(r, 1)?;
    ziel_anmelden(g, p, ziel, "drop-files", &DATEI_ABLAGEN);
    Ok(())
}

unsafe extern "C" fn ziel_weg(p: P, _d: P) {
    let alt = ABLAGEN.try_with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.remove(&(p as usize))));
    drop(alt);
    let alt = DATEI_ABLAGEN.try_with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.remove(&(p as usize))));
    drop(alt);
}

unsafe extern "C" fn darueber(p: P, ctx: P, x: c_int, y: c_int, zeit: c_uint, _d: P) -> GBool {
    STELLE.with(|s| s.set((x, y)));
    UEBER.with(|u| u.set(p));
    if let Some(g) = GTK.get() {
        mitrollen(g, p, x, y);
        // GTK hat schon geantwortet (DEFAULT_MOTION), vielleicht mit
        // "verschieben": Dateien werden nur kopiert.
        if sind_dateien(g, p, ctx).is_some() {
            (g.gdk_drag_status)(ctx, ACTION_COPY, zeit);
            // eine eigene Ablage antwortete sonst danach selbst (mit "verschieben")
            if eigene_ablage(g, p) { return 1; }
        }
    }
    0 // das Programm hoert auch noch zu
}

unsafe extern "C" fn hinaus(p: P, _ctx: P, _zeit: c_uint, _d: P) {
    // GTK meldet das neue Ziel, BEVOR es das alte verlaesst: dann rollt schon
    // das neue.
    if UEBER.with(|u| u.get()) != p { return; }
    ROLLT.with(|r| r.set((std::ptr::null_mut(), 0, 0)));
}

/// Faellt etwas auf ein Widget mit eigener Ablage (Textbereich, Eingabefeld),
/// das weder Datei noch aus `GTK_DRAG_SOURCE` ist, gehoert es dem Widget:
/// Text, den man markiert und an eine andere Stelle zieht. Schloesse das Modul
/// das Ablegen hier selbst ab, waere der Text an der alten Stelle geloescht
/// und an der neuen nie angekommen.
fn widget_nimmt_selbst(eigene_ablage: bool, unsere_art: bool) -> bool { eigene_ablage && !unsere_art }

unsafe extern "C" fn gefallen(p: P, ctx: P, x: c_int, y: c_int, zeit: c_uint, _d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    STELLE.with(|s| s.set((x, y)));
    // Dateien: erst die Liste holen, weiter in "drag-data-received".
    if let Some(art) = sind_dateien(g, p, ctx) {
        (g.gtk_drag_get_data)(p, ctx, art, zeit);
        return 1;
    }
    let art = (g.gtk_drag_dest_find_target)(p, ctx, std::ptr::null_mut());
    let unser = art == (g.gdk_atom_intern)(ZIELART.as_ptr(), 0);
    if widget_nimmt_selbst(eigene_ablage(g, p), unser) { return 0; }
    (g.gtk_drag_finish)(ctx, 1, 0, zeit);
    spaeter_ablegen(g, p);
    1
}

/// Markierten Text in seinem Textbereich verschieben: jeder Textbereich hoert
/// dafuer auf "drag-drop", vor `gefallen`.
pub(crate) unsafe fn verschieben_anbinden(g: &Gtk, p: P) {
    if einmal(g, p, c"dh-verschieben") { haengen(g, p, c"drag-drop", text_verschoben as *const ()); }
}

/// GTK 3 fuegt den Text erst ein und laesst die Quelle dann ihre Auswahl
/// loeschen. Unter Windows kommt dieses Loeschen zu spaet -- das Einfuegen hat
/// die Auswahl schon aufgehoben, und der Text stand danach zweimal da. Darum
/// verschiebt das Modul selbst. Strg beim Ziehen kopiert weiter (GTK).
unsafe extern "C" fn text_verschoben(p: P, ctx: P, x: c_int, y: c_int, zeit: c_uint, _d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    if (g.gtk_drag_get_source_widget)(ctx) != p { return 0; }
    // GTK_DRAG_SOURCE an demselben Textbereich zieht keinen Text aus ihm
    if QUELLEN.with(|q| q.borrow().contains_key(&(p as usize))) { return 0; }
    // Die Aktion des Ziehens taugt dafuer nicht: ohne Strg steht dort unter
    // Windows je nach GTK auch "kopieren".
    let tasten = (g.gdk_keymap_get_modifier_state)((g.gdk_keymap_get_for_display)((g.gdk_display_get_default)()));
    if tasten & STRG != 0 { return 0; }
    let puffer = (g.gtk_text_view_get_buffer)(p);
    // Die Einfuegemarke fuehrt GTK nur alle 100 ms nach -- bei einem schnellen
    // Zug steht sie noch woanders. Darum aus der Stelle des Zeigers.
    let (mut bx, mut by) = (0, 0);
    (g.gtk_text_view_window_to_buffer_coords)(p, TEXT_WINDOW_WIDGET, x, y, &mut bx, &mut by);
    let mut it = puffer::neuer_iter();
    (g.gtk_text_view_get_iter_at_location)(p, puffer::zeiger(&mut it), bx, by);
    let pos = puffer::stelle_von(g, puffer::zeiger(&mut it));
    if !puffer::auswahl_verschieben(g, puffer, pos) { return 0; }
    // Ist nichts mehr ausgewaehlt, loescht die Quelle auch nichts mehr.
    (g.gtk_drag_finish)(ctx, 1, 0, zeit);
    1
}

/// Das Programm erfaehrt es aus der Schleife, wenn das Ziehen vorbei ist.
/// `p` wird so lange gehalten.
unsafe fn spaeter_ablegen(g: &Gtk, p: P) {
    (g.g_object_ref)(p);
    (g.g_idle_add)(ablegen_jetzt as *const () as P, p);
}

/// Die Liste der Dateien ist da.
unsafe extern "C" fn empfangen(p: P, ctx: P, x: c_int, y: c_int, auswahl: P, info: c_uint, zeit: c_uint, _d: P) {
    let Some(g) = GTK.get() else { return };
    if info != 1 { return; }
    // die eigene Ablage (Textbereich) kennt die Liste nicht und finge sie sonst ein zweites Mal ab
    (g.g_signal_stop_emission_by_name)(p, c"drag-data-received".as_ptr());
    let uris = (g.gtk_selection_data_get_uris)(auswahl);
    let pfade = uris_lesen(g, uris);
    if !uris.is_null() { (g.g_strfreev)(uris) }
    (g.gtk_drag_finish)(ctx, !pfade.is_empty() as GBool, 0, zeit);
    if !pfade.is_empty() { dateien_ablegen(g, p, pfade, x, y) }
}

/// Aus einer Liste "file:///..." die Pfade; was keine Datei ist (eine
/// Adresse im Netz), faellt weg.
unsafe fn uris_lesen(g: &Gtk, uris: *mut *mut c_char) -> Vec<String> {
    let mut pfade = Vec::new();
    if uris.is_null() { return pfade; }
    let mut i = 0;
    loop {
        let u = *uris.add(i);
        if u.is_null() { break; }
        let p = (g.g_filename_from_uri)(u, std::ptr::null_mut(), std::ptr::null_mut());
        if !p.is_null() { pfade.push(aus_c_frei(g, p)) }
        i += 1;
    }
    pfade
}

unsafe fn dateien_ablegen(g: &Gtk, p: P, pfade: Vec<String>, x: c_int, y: c_int) {
    DATEIEN.with(|d| *d.borrow_mut() = pfade);
    STELLE.with(|s| s.set((x, y)));
    (g.g_object_ref)(p);
    (g.g_idle_add)(dateien_jetzt as *const () as P, p);
}

unsafe extern "C" fn dateien_jetzt(p: P) -> GBool { ausliefern_aus(&DATEI_ABLAGEN, p) }

unsafe extern "C" fn ablegen_jetzt(p: P) -> GBool { ausliefern_aus(&ABLAGEN, p) }

unsafe fn ausliefern_aus(tafel: &'static std::thread::LocalKey<RefCell<ManuallyDrop<HashMap<usize, Ablage>>>>, p: P) -> GBool {
    let v = tafel.with(|a| a.borrow().get(&(p as usize)).map(|a| a.ziel.clone()));
    if let Some(v) = v {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(&v)));
    }
    if let Some(g) = GTK.get() { (g.g_object_unref)(p) }
    0
}

/// Wie GTK_BUTTON_CLICK fuer den Knopf: dasselbe, als haette die Maus `text`
/// an (x, y) auf das Ziel fallen lassen.
pub(crate) fn drop_send(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let text = r.text(1)?.to_string();
    let (x, y) = (r.ganz_oder(2, 0)? as i32, r.ganz_oder(3, 0)? as i32);
    if !ABLAGEN.with(|a| a.borrow().contains_key(&(p as usize))) {
        return Err(r.fehler("hier laesst sich nichts ablegen -- erst GTK_DROP_TARGET"));
    }
    GEZOGEN.with(|z| *z.borrow_mut() = text);
    STELLE.with(|s| s.set((x, y)));
    unsafe { spaeter_ablegen(g, p) };
    Ok(())
}

/// Wie ein Ablegen aus dem Dateimanager: die Pfade gehen als "file://"-Liste
/// durch dieselbe Lesung wie ein echtes Ablegen.
pub(crate) fn drop_files_send(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let dateien = vorschlag::texte_aus(r, 1, "files")?;
    let (x, y) = (r.ganz_oder(2, 0)? as i32, r.ganz_oder(3, 0)? as i32);
    if !DATEI_ABLAGEN.with(|a| a.borrow().contains_key(&(p as usize))) {
        return Err(r.fehler("hier lassen sich keine Dateien ablegen -- erst GTK_DROP_FILES"));
    }
    unsafe {
        let mut uris: Vec<*mut c_char> = Vec::new();
        for d in &dateien {
            let voll = std::path::absolute(d.to_string_lossy().as_ref()).map(|v| v.to_string_lossy().into_owned())
                .unwrap_or_else(|_| d.to_string_lossy().into_owned());
            let c = c_text(r, &voll)?;
            let u = (g.g_filename_to_uri)(c.as_ptr(), std::ptr::null(), std::ptr::null_mut());
            if !u.is_null() { uris.push(u) }
        }
        uris.push(std::ptr::null_mut());
        let pfade = uris_lesen(g, uris.as_mut_ptr());
        for u in uris.into_iter().filter(|u| !u.is_null()) { (g.g_free)(u as P) }
        dateien_ablegen(g, p, pfade, x, y);
    }
    Ok(())
}

pub(crate) fn drop_accepts(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let art = match r.text(1)? {
        "text" => ZIELART,
        "files" => DATEIART,
        // einfacher Text aus jedem Programm, wie ihn ein Textbereich annimmt
        "plain" => c"UTF8_STRING",
        andere => return Err(r.fehler(&format!("kind '{}' -- erwartet text, files oder plain", andere))),
    };
    let ja = unsafe {
        let liste = (g.gtk_drag_dest_get_target_list)(p);
        let mut info = 0 as c_uint;
        !liste.is_null() && (g.gtk_target_list_find)(liste, (g.gdk_atom_intern)(art.as_ptr(), 0), &mut info) != 0
    };
    r.gib_bool(ja);
    Ok(())
}

pub(crate) fn drag_get_files(r: &mut Ruf) -> Result<(), Fehler> {
    gtk(r)?;
    let werte: Vec<Wert> = DATEIEN.with(|d| d.borrow().iter().cloned().map(Wert::Text).collect());
    r.gib_feld(typ::STRING, &werte)
}

pub(crate) fn drag_get_text(r: &mut Ruf) -> Result<(), Fehler> {
    gtk(r)?;
    let t = GEZOGEN.with(|z| z.borrow().clone());
    r.gib_text(&t);
    Ok(())
}

pub(crate) fn drag_get_x(r: &mut Ruf) -> Result<(), Fehler> {
    gtk(r)?;
    r.gib_ganz(STELLE.with(|s| s.get()).0 as i64);
    Ok(())
}

pub(crate) fn drag_get_y(r: &mut Ruf) -> Result<(), Fehler> {
    gtk(r)?;
    r.gib_ganz(STELLE.with(|s| s.get()).1 as i64);
    Ok(())
}

// ------------------------------------------------------------ rollen

/// Wie weit ein Schritt rollt, wenn der Zeiger bei `stelle` von `laenge`
/// steht: am Rand umso schneller, je naeher.
fn schritt(stelle: i32, laenge: i32) -> i32 {
    let rand = RAND.min(laenge / 4);
    if stelle < rand { -((rand - stelle.max(0)) / 3 + 1) }
    else if stelle >= laenge - rand { (stelle.min(laenge) - (laenge - rand)) / 3 + 1 }
    else { 0 }
}

/// GTK 3 rollt beim Ziehen nicht von selbst (GTK 4 schon): der naechste
/// Rollbereich um das Ziel rollt, solange der Zeiger an seinem Rand steht.
unsafe fn mitrollen(g: &Gtk, p: P, x: c_int, y: c_int) {
    let rollbar = (g.gtk_widget_get_ancestor)(p, typen().scrolled);
    let mut neu = (std::ptr::null_mut(), 0, 0);
    let (mut rx, mut ry) = (0, 0);
    if !rollbar.is_null() && (g.gtk_widget_translate_coordinates)(p, rollbar, x, y, &mut rx, &mut ry) != 0 {
        let (b, h) = ((g.gtk_widget_get_allocated_width)(rollbar), (g.gtk_widget_get_allocated_height)(rollbar));
        let (sx, sy) = (schritt(rx, b), schritt(ry, h));
        if sx != 0 || sy != 0 { neu = (rollbar, sx, sy); }
    }
    ROLLT.with(|r| r.set(neu));
    if !neu.0.is_null() && !ROLLT_UHR.with(|u| u.replace(true)) {
        (g.g_timeout_add)(16, rollen_jetzt as *const () as P, std::ptr::null_mut());
    }
}

unsafe extern "C" fn rollen_jetzt(_d: P) -> GBool {
    let (p, x, y) = ROLLT.with(|r| r.get());
    // Verlassen oder abgelegt: "drag-leave" hat es geloescht.
    let (Some(g), false) = (GTK.get(), p.is_null()) else {
        ROLLT_UHR.with(|u| u.set(false));
        return 0;
    };
    for (a, d) in [((g.gtk_scrolled_window_get_hadjustment)(p), x), ((g.gtk_scrolled_window_get_vadjustment)(p), y)] {
        if d != 0 { (g.gtk_adjustment_set_value)(a, (g.gtk_adjustment_get_value)(a) + d as f64) }
    }
    1
}

/// Das Widget in Sicht rollen. Ein eben angelegtes hat seinen Platz erst,
/// wenn GTK gerechnet hat -- darum aus der Schleife.
pub(crate) fn scroll_to(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    unsafe {
        (g.g_object_ref)(p);
        (g.g_idle_add)(in_sicht as *const () as P, p);
    }
    Ok(())
}

unsafe extern "C" fn in_sicht(p: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    // Auch Rollbereiche in Rollbereichen: von innen nach aussen.
    let mut rollbar = (g.gtk_widget_get_ancestor)(p, typen().scrolled);
    while !rollbar.is_null() {
        let kind = (g.gtk_bin_get_child)(rollbar);
        let inhalt = if kind.is_null() { kind } else if ist(g, kind, typen().bin) { (g.gtk_bin_get_child)(kind) } else { kind };
        let (mut x, mut y) = (0, 0);
        if !inhalt.is_null() && (g.gtk_widget_translate_coordinates)(p, inhalt, 0, 0, &mut x, &mut y) != 0 {
            let (b, h) = ((g.gtk_widget_get_allocated_width)(p), (g.gtk_widget_get_allocated_height)(p));
            (g.gtk_adjustment_clamp_page)((g.gtk_scrolled_window_get_hadjustment)(rollbar), x as f64, (x + b) as f64);
            (g.gtk_adjustment_clamp_page)((g.gtk_scrolled_window_get_vadjustment)(rollbar), y as f64, (y + h) as f64);
        }
        let eltern = (g.gtk_widget_get_parent)(rollbar);
        rollbar = if eltern.is_null() { eltern } else { (g.gtk_widget_get_ancestor)(eltern, typen().scrolled) };
    }
    (g.g_object_unref)(p);
    0
}

#[cfg(test)]
mod tests {
    use super::{schritt, widget_nimmt_selbst};

    #[test]
    fn gezogener_text_gehoert_dem_textbereich() {
        assert!(widget_nimmt_selbst(true, false));    // Text im Textbereich verschoben
        assert!(!widget_nimmt_selbst(true, true));    // aus GTK_DRAG_SOURCE auf ein Textfeld
        assert!(!widget_nimmt_selbst(false, true));   // aus GTK_DRAG_SOURCE auf ein anderes Widget
        assert!(!widget_nimmt_selbst(false, false));
    }

    #[test]
    fn am_rand_rollt_es_je_naeher_desto_schneller() {
        assert_eq!(schritt(200, 400), 0);
        assert_eq!(schritt(48, 400), 0);
        assert_eq!(schritt(47, 400), -1);
        assert_eq!(schritt(0, 400), -17);
        assert_eq!(schritt(-30, 400), -17);
        assert_eq!(schritt(351, 400), 0);
        assert_eq!(schritt(352, 400), 1);
        assert_eq!(schritt(400, 400), 17);
        // ein schmaler Bereich behaelt eine ruhige Mitte
        assert_eq!(schritt(50, 100), 0);
        assert_eq!(schritt(24, 100), -1);
    }
}
