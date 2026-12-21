//! Ziehen und Ablegen innerhalb des Programms (`GTK4_DRAG_SOURCE`,
//! `GTK4_DROP_TARGET`), Dateien aus dem Dateimanager (`GTK4_DROP_FILES`) und
//! das Rollen in Sicht -- wie im Modul gtk.
//!
//! GTK 4 zieht ueber Controller: die Quelle ist ein `GtkDragSource`, das
//! Ziel ein `GtkDropTargetAsync`, das nur die eigene Art
//! "application/x-dhrt-drag" annimmt -- was aus einem anderen Programm kommt,
//! faellt hier nicht. Den Text merkt sich das Modul selbst; abgelegt ist erst,
//! wenn GTK mit dem Ziehen fertig ist (aus der Schleife heraus), dann darf das
//! Programm auch die beteiligten Widgets freigeben.
//!
//! Dateien kommen als `GdkFileList` an einem eigenen `GtkDropTarget` und
//! werden immer KOPIERT angenommen -- mit "verschieben" loeschte mancher
//! Dateimanager das Original. Ein Widget kann beides annehmen.
//!
//! Was in GTK 3 Signale des Widgets waren, haengt hier an Controllern:
//! "drag-end" an der Quelle, "drag-motion"/"drag-leave" an einem
//! `GtkDropControllerMotion` des Ziels (`signal_ziel`).

use super::*;
use std::mem::ManuallyDrop;

const ZIELART: &std::ffi::CStr = c"application/x-dhrt-drag";
const ACTION_COPY: c_int = 1;
const ACTION_MOVE: c_int = 2;
/// So nah am Rand eines Rollbereichs rollt er beim Ziehen mit.
const RAND: i32 = 48;

/// Wohin ein Ablegen geht.
struct Ablage { ziel: std::rc::Rc<Verbindung> }

type Tafel = std::thread::LocalKey<RefCell<ManuallyDrop<HashMap<usize, Ablage>>>>;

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
    /// Wo die Quelle gefasst wurde ("prepare").
    static GEFASST: Cell<(f64, f64)> = const { Cell::new((0.0, 0.0)) };
}

unsafe fn daten(g: &Gtk, p: P, k: &std::ffi::CStr) -> P { (g.g_object_get_data)(p, k.as_ptr()) }

unsafe fn haengen(g: &Gtk, p: P, signal: &std::ffi::CStr, f: *const (), d: P) {
    (g.g_signal_connect_data)(p, signal.as_ptr(), f as P, d, std::ptr::null_mut(), 0);
}

/// Wohin ein Signal des Programms an einem Widget mit Quelle oder Ziel geht:
/// an dessen Controller.
pub(crate) unsafe fn signal_ziel(g: &Gtk, p: P, signal: &str) -> Option<(P, &'static str)> {
    let (k, echt) = match signal {
        "drag-end" => (c"dh-ziehquelle", "drag-end"),
        "drag-begin" => (c"dh-ziehquelle", "drag-begin"),
        "drag-motion" => (c"dh-ziehbewegung", "motion"),
        "drag-leave" => (c"dh-ziehbewegung", "leave"),
        _ => return None,
    };
    let c = daten(g, p, k);
    (!c.is_null()).then_some((c, echt))
}

// ------------------------------------------------------------ die Quelle

pub(crate) fn drag_source(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    let text = r.text(1)?.to_string();
    unsafe {
        let da = daten(g, p, c"dh-ziehquelle");
        if text.is_empty() {
            if !da.is_null() {
                (g.g_object_set_data)(p, c"dh-ziehquelle".as_ptr(), std::ptr::null_mut());
                (g.gtk_widget_remove_controller)(p, da);
            }
            QUELLEN.with(|q| q.borrow_mut().remove(&(p as usize)));
            return Ok(());
        }
        QUELLEN.with(|q| q.borrow_mut().insert(p as usize, text.clone()));
        let quelle = if da.is_null() {
            let q = (g.gtk_drag_source_new)();
            (g.gtk_drag_source_set_actions)(q, ACTION_MOVE);
            // vor dem Widget selbst: ein Knopf beansprucht beim Loslassen
            // jeden Klick, und die Quelle bliebe danach verweigert
            (g.gtk_event_controller_set_propagation_phase)(q, 1 /* GTK_PHASE_CAPTURE */);
            haengen(g, q, c"prepare", vorbereiten as *const (), std::ptr::null_mut());
            haengen(g, q, c"drag-begin", begonnen as *const (), p);
            (g.gtk_widget_add_controller)(p, q);
            (g.g_object_set_data)(p, c"dh-ziehquelle".as_ptr(), q);
            if (g.g_object_get_data)(p, c"dh-quelle-weg".as_ptr()).is_null() {
                (g.g_object_set_data)(p, c"dh-quelle-weg".as_ptr(), 1 as P);
                haengen(g, p, c"destroy", quelle_weg as *const (), std::ptr::null_mut());
            }
            q
        } else { da };
        // der Inhalt: die eigene Art, damit nur dieses Programm annimmt
        let b = (g.g_bytes_new)(text.as_ptr() as P, text.len());
        let inhalt = (g.gdk_content_provider_new_for_bytes)(ZIELART.as_ptr(), b);
        (g.g_bytes_unref)(b);
        (g.gtk_drag_source_set_content)(quelle, inhalt);
        (g.g_object_unref)(inhalt);
    }
    Ok(())
}

/// Wo der Zeiger das Widget gefasst hat; der Inhalt bleibt der gesetzte.
unsafe extern "C" fn vorbereiten(quelle: P, x: f64, y: f64, _d: P) -> P {
    let Some(g) = GTK.get() else { return std::ptr::null_mut() };
    GEFASST.with(|f| f.set((x, y)));
    let inhalt = (g.gtk_drag_source_get_content)(quelle);
    if !inhalt.is_null() { (g.g_object_ref)(inhalt); }
    inhalt
}

/// Ein Bild des Widgets haengt am Zeiger, dort, wo er es gefasst hat.
unsafe extern "C" fn begonnen(quelle: P, _drag: P, p: P) {
    let Some(g) = GTK.get() else { return };
    let text = QUELLEN.with(|q| q.borrow().get(&(p as usize)).cloned()).unwrap_or_default();
    GEZOGEN.with(|z| *z.borrow_mut() = text);
    let (x, y) = GEFASST.with(|f| f.get());
    let (b, h) = ((g.gtk_widget_get_width)(p), (g.gtk_widget_get_height)(p));
    let bild = (g.gtk_widget_paintable_new)(p);
    (g.gtk_drag_source_set_icon)(quelle, bild, (x as c_int).clamp(0, b.max(1) - 1), (y as c_int).clamp(0, h.max(1) - 1));
    (g.g_object_unref)(bild);
}

unsafe extern "C" fn quelle_weg(p: P, _d: P) {
    let _ = QUELLEN.try_with(|q| if let Ok(mut q) = q.try_borrow_mut() { q.remove(&(p as usize)); });
}

// ------------------------------------------------------------ das Ziel

pub(crate) fn drop_target(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    let ziel = ziel(r, 1)?;
    ziel_anmelden(g, p, ziel, "drop", &ABLAGEN);
    Ok(())
}

pub(crate) fn drop_files(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    let ziel = ziel(r, 1)?;
    ziel_anmelden(g, p, ziel, "drop-files", &DATEI_ABLAGEN);
    Ok(())
}

/// Der Controller, der fuer `tafel` annimmt, und unter welchem Namen er am
/// Widget haengt.
fn schluessel(tafel: &'static Tafel) -> &'static std::ffi::CStr {
    if std::ptr::eq(tafel, &ABLAGEN) { c"dh-ablage" } else { c"dh-dateiablage" }
}

/// Ein Ziel in die Tafel `tafel` (ABLAGEN oder DATEI_ABLAGEN); das Kennwort
/// "" meldet es dort wieder ab.
fn ziel_anmelden(g: &Gtk, p: P, ziel: Ziel, signal: &str, tafel: &'static Tafel) {
    let k = schluessel(tafel);
    if matches!(&ziel, Ziel::Kennwort(t) if t.is_empty()) {
        let alt = tafel.with(|a| a.borrow_mut().remove(&(p as usize)));
        unsafe {
            let c = daten(g, p, k);
            if !c.is_null() {
                (g.g_object_set_data)(p, k.as_ptr(), std::ptr::null_mut());
                (g.gtk_widget_remove_controller)(p, c);
            }
        }
        drop(alt);
        return;
    }
    let v = std::rc::Rc::new(Verbindung { signal: signal.into(), ziel, objekt: p });
    let alt = tafel.with(|a| a.borrow_mut().insert(p as usize, Ablage { ziel: v }));
    unsafe {
        if daten(g, p, k).is_null() {
            let c = if std::ptr::eq(tafel, &ABLAGEN) {
                let arten = [ZIELART.as_ptr()];
                let f = (g.gdk_content_formats_new)(arten.as_ptr(), 1);
                let c = (g.gtk_drop_target_async_new)(f, ACTION_MOVE);   // nimmt f
                haengen(g, c, c"drop", gefallen as *const (), p);
                c
            } else {
                let c = (g.gtk_drop_target_new)((g.gdk_file_list_get_type)(), ACTION_COPY);
                haengen(g, c, c"drop", dateien_gefallen as *const (), p);
                c
            };
            (g.gtk_widget_add_controller)(p, c);
            (g.g_object_set_data)(p, k.as_ptr(), c);
        }
        if daten(g, p, c"dh-ziehbewegung").is_null() {
            let m = (g.gtk_drop_controller_motion_new)();
            haengen(g, m, c"motion", darueber as *const (), p);
            haengen(g, m, c"leave", hinaus as *const (), p);
            (g.gtk_widget_add_controller)(p, m);
            (g.g_object_set_data)(p, c"dh-ziehbewegung".as_ptr(), m);
            haengen(g, p, c"destroy", ziel_weg as *const (), std::ptr::null_mut());
        }
    }
    drop(alt);
}

unsafe extern "C" fn ziel_weg(p: P, _d: P) {
    let alt = ABLAGEN.try_with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.remove(&(p as usize))));
    drop(alt);
    let alt = DATEI_ABLAGEN.try_with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.remove(&(p as usize))));
    drop(alt);
}

unsafe extern "C" fn darueber(_m: P, x: f64, y: f64, p: P) {
    STELLE.with(|s| s.set((x as i32, y as i32)));
    UEBER.with(|u| u.set(p));
    if let Some(g) = GTK.get() { mitrollen(g, p, x, y) }
}

unsafe extern "C" fn hinaus(_m: P, p: P) {
    // GTK meldet das neue Ziel, BEVOR es das alte verlaesst: dann rollt schon
    // das neue.
    if UEBER.with(|u| u.get()) != p { return; }
    ROLLT.with(|r| r.set((std::ptr::null_mut(), 0, 0)));
}

unsafe extern "C" fn gefallen(_c: P, drop: P, x: f64, y: f64, p: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    STELLE.with(|s| s.set((x as i32, y as i32)));
    ROLLT.with(|r| r.set((std::ptr::null_mut(), 0, 0)));
    (g.gdk_drop_finish)(drop, ACTION_MOVE);
    spaeter(g, p, ablegen_jetzt as *const ());
    1
}

unsafe extern "C" fn dateien_gefallen(_c: P, wert: P, x: f64, y: f64, p: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    ROLLT.with(|r| r.set((std::ptr::null_mut(), 0, 0)));
    let liste = (g.g_value_get_boxed)(wert);
    let mut pfade = Vec::new();
    if !liste.is_null() {
        let dateien = (g.gdk_file_list_get_files)(liste);
        let mut l = dateien as *const GSList;
        while !l.is_null() {
            let pfad = (g.g_file_get_path)((*l).data);
            if !pfad.is_null() { pfade.push(aus_c_frei(g, pfad)) }
            l = (*l).next;
        }
        (g.g_slist_free)(dateien);
    }
    if pfade.is_empty() { return 0; }
    dateien_ablegen(g, p, pfade, x as i32, y as i32);
    1
}

#[repr(C)]
struct GSList { data: P, next: *const GSList }

/// Das Programm erfaehrt es aus der Schleife, wenn das Ziehen vorbei ist.
/// `p` wird so lange gehalten.
unsafe fn spaeter(g: &Gtk, p: P, f: *const ()) {
    (g.g_object_ref)(p);
    (g.g_idle_add)(f as P, p);
}

unsafe fn dateien_ablegen(g: &Gtk, p: P, pfade: Vec<String>, x: i32, y: i32) {
    DATEIEN.with(|d| *d.borrow_mut() = pfade);
    STELLE.with(|s| s.set((x, y)));
    spaeter(g, p, dateien_jetzt as *const ());
}

unsafe extern "C" fn dateien_jetzt(p: P) -> GBool { ausliefern_aus(&DATEI_ABLAGEN, p) }

unsafe extern "C" fn ablegen_jetzt(p: P) -> GBool { ausliefern_aus(&ABLAGEN, p) }

unsafe fn ausliefern_aus(tafel: &'static Tafel, p: P) -> GBool {
    // Vorher freigegeben (GTK4_FREE): in GTK 4 lebt das Widget noch, bis
    // auch diese Referenz geht -- abgelegt wird nicht mehr.
    if !NUMMERN.with(|n| n.borrow().contains_key(&(p as usize))) {
        let alt = tafel.with(|a| a.borrow_mut().remove(&(p as usize)));
        drop(alt);
    }
    let v = tafel.with(|a| a.borrow().get(&(p as usize)).map(|a| a.ziel.clone()));
    if let Some(v) = v {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(&v)));
    }
    if let Some(g) = GTK.get() { (g.g_object_unref)(p) }
    0
}

/// Wie GTK4_BUTTON_CLICK fuer den Knopf: dasselbe, als haette die Maus
/// `text` an (x, y) auf das Ziel fallen lassen.
pub(crate) fn drop_send(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let text = r.text(1)?.to_string();
    let (x, y) = (r.ganz_oder(2, 0)? as i32, r.ganz_oder(3, 0)? as i32);
    if !ABLAGEN.with(|a| a.borrow().contains_key(&(p as usize))) {
        return Err(r.fehler("hier laesst sich nichts ablegen -- erst GTK4_DROP_TARGET"));
    }
    GEZOGEN.with(|z| *z.borrow_mut() = text);
    STELLE.with(|s| s.set((x, y)));
    unsafe { spaeter(g, p, ablegen_jetzt as *const ()) };
    Ok(())
}

/// Wie ein Ablegen aus dem Dateimanager: die Pfade gehen als "file://"-Adressen
/// hin und zurueck, wie GTK sie aus "text/uri-list" liest.
pub(crate) fn drop_files_send(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let dateien = tabelle::texte_aus(r, 1, "files")?;
    let (x, y) = (r.ganz_oder(2, 0)? as i32, r.ganz_oder(3, 0)? as i32);
    if !DATEI_ABLAGEN.with(|a| a.borrow().contains_key(&(p as usize))) {
        return Err(r.fehler("hier lassen sich keine Dateien ablegen -- erst GTK4_DROP_FILES"));
    }
    unsafe {
        let mut pfade = Vec::new();
        for d in &dateien {
            let d = d.to_string_lossy();
            let voll = std::path::absolute(d.as_ref()).map(|v| v.to_string_lossy().into_owned()).unwrap_or_else(|_| d.into_owned());
            let c = c_text(r, &voll)?;
            let u = (g.g_filename_to_uri)(c.as_ptr(), std::ptr::null(), std::ptr::null_mut());
            if u.is_null() { continue; }
            let zurueck = (g.g_filename_from_uri)(u, std::ptr::null_mut(), std::ptr::null_mut());
            (g.g_free)(u as P);
            if !zurueck.is_null() { pfade.push(aus_c_frei(g, zurueck)) }
        }
        dateien_ablegen(g, p, pfade, x, y);
    }
    Ok(())
}

/// Nimmt das Widget das an? Gefragt wird, ob der Controller dafuer an ihm
/// haengt (er nimmt genau diese Art an).
pub(crate) fn drop_accepts(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let k = match r.text(1)? {
        "text" => c"dh-ablage",
        "files" => c"dh-dateiablage",
        andere => return Err(r.fehler(&format!("kind '{}' -- erwartet text oder files", andere))),
    };
    let ja = unsafe { !daten(g, p, k).is_null() };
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

/// Der naechste Rollbereich um das Ziel rollt, solange der Zeiger an seinem
/// Rand steht (ein GtkScrolledWindow tut es beim Ziehen nicht selbst).
unsafe fn mitrollen(g: &Gtk, p: P, x: f64, y: f64) {
    let rollbar = (g.gtk_widget_get_ancestor)(p, typen().scrolled);
    let mut neu = (std::ptr::null_mut(), 0, 0);
    let (mut rx, mut ry) = (0f64, 0f64);
    if !rollbar.is_null() && (g.gtk_widget_translate_coordinates)(p, rollbar, x, y, &mut rx, &mut ry) != 0 {
        let (b, h) = ((g.gtk_widget_get_width)(rollbar), (g.gtk_widget_get_height)(rollbar));
        let (sx, sy) = (schritt(rx as i32, b), schritt(ry as i32, h));
        if sx != 0 || sy != 0 { neu = (rollbar, sx, sy); }
    }
    ROLLT.with(|r| r.set(neu));
    if !neu.0.is_null() && !ROLLT_UHR.with(|u| u.replace(true)) {
        (g.g_timeout_add)(16, rollen_jetzt as *const () as P, std::ptr::null_mut());
    }
}

unsafe extern "C" fn rollen_jetzt(_d: P) -> GBool {
    let (p, x, y) = ROLLT.with(|r| r.get());
    // Verlassen oder abgelegt: geloescht.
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
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    unsafe { spaeter(g, p, in_sicht as *const ()) };
    Ok(())
}

unsafe extern "C" fn in_sicht(p: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    // Auch Rollbereiche in Rollbereichen: von innen nach aussen.
    let mut rollbar = (g.gtk_widget_get_ancestor)(p, typen().scrolled);
    while !rollbar.is_null() {
        let kind = (g.gtk_scrolled_window_get_child)(rollbar);
        let viewport = !kind.is_null() && ist(g, kind, typen().viewport);
        let inhalt = if viewport { (g.gtk_viewport_get_child)(kind) } else { kind };
        let (mut x, mut y) = (0f64, 0f64);
        if let (Some(rollen), true) = (g.gtk_viewport_scroll_to, viewport) {
            // ab GTK 4.12: der Viewport rollt beim naechsten Verteilen. Selbst
            // gerollt, rollte er dabei noch zum Widget mit dem Fokus (etwa
            // dem eben geklickten Knopf) und ueber dieses Rollen hinweg.
            rollen(kind, p, std::ptr::null_mut());
        } else if !inhalt.is_null() && (g.gtk_widget_translate_coordinates)(p, inhalt, 0.0, 0.0, &mut x, &mut y) != 0 {
            let (b, h) = ((g.gtk_widget_get_width)(p) as f64, (g.gtk_widget_get_height)(p) as f64);
            (g.gtk_adjustment_clamp_page)((g.gtk_scrolled_window_get_hadjustment)(rollbar), x, x + b);
            (g.gtk_adjustment_clamp_page)((g.gtk_scrolled_window_get_vadjustment)(rollbar), y, y + h);
        }
        let eltern = (g.gtk_widget_get_parent)(rollbar);
        rollbar = if eltern.is_null() { eltern } else { (g.gtk_widget_get_ancestor)(eltern, typen().scrolled) };
    }
    (g.g_object_unref)(p);
    0
}

#[cfg(test)]
mod tests {
    use super::schritt;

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
