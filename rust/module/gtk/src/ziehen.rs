//! Ziehen und Ablegen innerhalb des Programms (`GTK_DRAG_SOURCE`,
//! `GTK_DROP_TARGET`) und das Rollen eines Rollbereichs.
//!
//! Gezogen wird ein Text, den sich das Modul selbst merkt: das Ziel nimmt nur,
//! was aus demselben Programm kommt, darum muss nichts durch die Auswahl des
//! Systems. Abgelegt ist erst, wenn GTK mit dem Ziehen fertig ist (aus der
//! Schleife heraus) -- das Programm darf dann auch die Widgets freigeben, die
//! daran beteiligt waren.

use super::*;

/// `GtkTargetEntry`
#[repr(C)]
struct Zielart { name: *const c_char, flags: c_uint, info: c_uint }

/// `GtkAllocation`
#[repr(C)]
#[derive(Default)]
struct Platz { x: c_int, y: c_int, b: c_int, h: c_int }

const ZIELART: &std::ffi::CStr = c"application/x-dhrt-drag";
const SAME_APP: c_uint = 1;
const BUTTON1: c_uint = 1 << 8;
const ACTION_MOVE: c_int = 4;
const DEFAULT_MOTION: c_int = 1;
const DEFAULT_HIGHLIGHT: c_int = 2;
/// So nah am Rand eines Rollbereichs rollt er beim Ziehen mit.
const RAND: i32 = 48;

/// Was ein Widget beim Ziehen mitgibt, und wohin ein Ablegen geht.
struct Ablage { ziel: std::rc::Rc<Verbindung> }

thread_local! {
    static QUELLEN: RefCell<HashMap<usize, String>> = RefCell::new(HashMap::new());
    static ABLAGEN: RefCell<HashMap<usize, Ablage>> = RefCell::new(HashMap::new());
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
    if matches!(&ziel, Ziel::Kennwort(t) if t.is_empty()) {
        unsafe { (g.gtk_drag_dest_unset)(p) };
        let alt = ABLAGEN.with(|a| a.borrow_mut().remove(&(p as usize)));
        drop(alt);
        return Ok(());
    }
    let v = std::rc::Rc::new(Verbindung { signal: "drop".into(), ziel, objekt: p });
    let alt = ABLAGEN.with(|a| a.borrow_mut().insert(p as usize, Ablage { ziel: v }));
    unsafe {
        if alt.is_none() {
            let art = zielart();
            (g.gtk_drag_dest_set)(p, DEFAULT_MOTION | DEFAULT_HIGHLIGHT, &art as *const Zielart as P, 1, ACTION_MOVE);
        }
        if einmal(g, p, c"dh-ziel") {
            haengen(g, p, c"drag-motion", darueber as *const ());
            haengen(g, p, c"drag-leave", hinaus as *const ());
            haengen(g, p, c"drag-drop", gefallen as *const ());
            haengen(g, p, c"destroy", ziel_weg as *const ());
        }
    }
    Ok(())
}

unsafe extern "C" fn ziel_weg(p: P, _d: P) {
    let alt = ABLAGEN.try_with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.remove(&(p as usize))));
    drop(alt);
}

unsafe extern "C" fn darueber(p: P, _ctx: P, x: c_int, y: c_int, _zeit: c_uint, _d: P) -> GBool {
    STELLE.with(|s| s.set((x, y)));
    UEBER.with(|u| u.set(p));
    if let Some(g) = GTK.get() { mitrollen(g, p, x, y) }
    0 // die Antwort gibt GTK (DEFAULT_MOTION); das Programm hoert auch noch zu
}

unsafe extern "C" fn hinaus(p: P, _ctx: P, _zeit: c_uint, _d: P) {
    // GTK meldet das neue Ziel, BEVOR es das alte verlaesst: dann rollt schon
    // das neue.
    if UEBER.with(|u| u.get()) != p { return; }
    ROLLT.with(|r| r.set((std::ptr::null_mut(), 0, 0)));
}

unsafe extern "C" fn gefallen(p: P, ctx: P, x: c_int, y: c_int, zeit: c_uint, _d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    STELLE.with(|s| s.set((x, y)));
    (g.gtk_drag_finish)(ctx, 1, 0, zeit);
    spaeter_ablegen(g, p);
    1
}

/// Das Programm erfaehrt es aus der Schleife, wenn das Ziehen vorbei ist.
/// `p` wird so lange gehalten.
unsafe fn spaeter_ablegen(g: &Gtk, p: P) {
    (g.g_object_ref)(p);
    (g.g_idle_add)(ablegen_jetzt as *const () as P, p);
}

unsafe extern "C" fn ablegen_jetzt(p: P) -> GBool {
    let v = ABLAGEN.with(|a| a.borrow().get(&(p as usize)).map(|a| a.ziel.clone()));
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
