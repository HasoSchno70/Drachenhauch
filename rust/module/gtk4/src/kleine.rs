//! Radioknoepfe und kleine Widgets, wie im Modul gtk: Expander, Schalter,
//! Ladekringel, unbestimmter Fortschritt, Stapel mit Umschalter.
//!
//! Ein Radioknopf ist in GTK 4 ein GtkCheckButton in einer Gruppe
//! (`gtk_check_button_set_group`). Die Gruppe laesst sich in GTK 4 nicht
//! fragen -- das Modul fuehrt sie selbst, in der Reihenfolge des Anlegens.
//! Ein Knopf, den GTK abraeumt, geht ueber eine schwache Referenz aus seiner
//! Gruppe; so zeigt die Liste nie ins Leere.

use super::*;
use std::rc::Rc;

thread_local! {
    /// Jeder Radioknopf -> die Knoepfe seiner Gruppe (geteilt).
    static GRUPPEN: RefCell<HashMap<usize, Rc<RefCell<Vec<usize>>>>> = RefCell::new(HashMap::new());
}

/// Ein Fortschrittsbalken, der zuletzt pulsierte statt einen Wert zu zeigen.
const PULSIEREND: &CStr = c"dh-pulsierend";

pub(crate) fn ist_radio(p: P) -> bool { GRUPPEN.with(|m| m.borrow().contains_key(&(p as usize))) }
pub(crate) fn ist_expander(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_expander_get_type)()) } }
pub(crate) fn ist_schalter(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_switch_get_type)()) } }
pub(crate) fn ist_kringel(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_spinner_get_type)()) } }
pub(crate) fn ist_stapel(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_stack_get_type)()) } }

/// Die Knoepfe der Gruppe von `p`, in der Reihenfolge des Anlegens.
pub(crate) fn gruppe(p: P) -> Vec<P> {
    GRUPPEN.with(|m| m.borrow().get(&(p as usize)).map(|v| v.borrow().iter().map(|&k| k as P).collect()).unwrap_or_default())
}

unsafe extern "C" fn radio_weg(_d: P, alt: P) {
    let _ = GRUPPEN.try_with(|m| {
        if let Ok(mut m) = m.try_borrow_mut() {
            if let Some(v) = m.remove(&(alt as usize)) {
                if let Ok(mut v) = v.try_borrow_mut() { v.retain(|&k| k != alt as usize) }
            }
        }
    });
}

pub(crate) fn radio(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let an = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let mitglied = match r.arg(1) {
        None => None,
        Some(a) if a.typ == typ::NIL => None,
        Some(_) => {
            let (p, art) = widget(r, 1)?;
            if !ist_radio(p) { return Err(falsche_art(r, art, "ist kein Radioknopf (GTK4_RADIO)")); }
            Some(p)
        }
    };
    let p = unsafe { (g.gtk_check_button_new_with_mnemonic)(t.as_ptr()) };
    if p.is_null() { return Err(r.fehler("GTK hat den Radioknopf nicht angelegt")); }
    unsafe {
        let liste = match mitglied {
            Some(m) => {
                (g.gtk_check_button_set_group)(p, m);
                GRUPPEN.with(|g| g.borrow()[&(m as usize)].clone())
            }
            None => Rc::new(RefCell::new(Vec::new())),
        };
        liste.borrow_mut().push(p as usize);
        GRUPPEN.with(|g| g.borrow_mut().insert(p as usize, liste));
        (g.g_object_weak_ref)(p, radio_weg as *const () as P, std::ptr::null_mut());
        // Der erste einer neuen Gruppe ist gewaehlt (wie in GTK 3).
        if an || mitglied.is_none() { (g.gtk_check_button_set_active)(p, 1) }
    }
    neues(r, g, p)
}

pub(crate) fn auswahl_setzen(r: &Ruf, g: &Gtk, p: P, i: i64) -> Result<(), Fehler> {
    let knoepfe = gruppe(p);
    match usize::try_from(i).ok().and_then(|i| knoepfe.get(i)) {
        Some(&k) => unsafe { (g.gtk_check_button_set_active)(k, 1) },
        None => return Err(r.fehler(&format!("index {} liegt nicht in der Gruppe (0 bis {})", i, knoepfe.len() as i64 - 1))),
    }
    Ok(())
}

pub(crate) fn auswahl(g: &Gtk, p: P) -> i64 {
    gruppe(p).iter().position(|&k| unsafe { (g.gtk_check_button_get_active)(k) } != 0).map_or(-1, |i| i as i64)
}

// ------------------------------------------------------------ Expander, Schalter, Kringel

pub(crate) fn expander(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let offen = if r.anzahl() > 1 { r.schalter(1)? } else { false };
    let p = unsafe { (g.gtk_expander_new_with_mnemonic)(t.as_ptr()) };
    unsafe { (g.gtk_expander_set_expanded)(p, offen as GBool) };
    neues(r, g, p)
}

pub(crate) fn switch(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let an = if r.anzahl() > 0 { r.schalter(0)? } else { false };
    let p = unsafe { (g.gtk_switch_new)() };
    unsafe {
        (g.gtk_switch_set_active)(p, an as GBool);
        (g.gtk_widget_set_valign)(p, 3 /* CENTER */);
    }
    neues(r, g, p)
}

pub(crate) fn spinner(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let an = if r.anzahl() > 0 { r.schalter(0)? } else { false };
    let p = unsafe { (g.gtk_spinner_new)() };
    unsafe { (g.gtk_spinner_set_spinning)(p, an as GBool) };
    neues(r, g, p)
}

/// GTK4_SET_CHECKED fuer Expander (offen), Schalter (an), Ladekringel
/// (dreht); `false` = keins von ihnen.
pub(crate) unsafe fn haken_setzen(g: &Gtk, p: P, an: bool) -> bool {
    if ist_expander(g, p) { (g.gtk_expander_set_expanded)(p, an as GBool) }
    else if ist_schalter(g, p) { (g.gtk_switch_set_active)(p, an as GBool) }
    else if ist_kringel(g, p) { (g.gtk_spinner_set_spinning)(p, an as GBool) }
    else { return false }
    true
}

pub(crate) unsafe fn haken_lesen(g: &Gtk, p: P) -> Option<bool> {
    if ist_expander(g, p) { Some((g.gtk_expander_get_expanded)(p) != 0) }
    else if ist_schalter(g, p) { Some((g.gtk_switch_get_active)(p) != 0) }
    else if ist_kringel(g, p) { Some((g.gtk_spinner_get_spinning)(p) != 0) }
    else { None }
}

// ------------------------------------------------------------ Fortschritt

pub(crate) fn progress_pulse(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Fortschritt { return Err(falsche_art(r, art, "ist kein Fortschrittsbalken (GTK4_PROGRESS)")); }
    let schritt = if r.anzahl() > 1 { r.zahl(1)? } else { 0.1 };
    if !(schritt > 0.0 && schritt <= 1.0) {
        return Err(r.fehler(&format!("step {} -- erwartet mehr als 0 bis 1", schritt)));
    }
    unsafe {
        (g.gtk_progress_bar_set_pulse_step)(p, schritt);
        (g.gtk_progress_bar_pulse)(p);
        (g.g_object_set_data)(p, PULSIEREND.as_ptr(), 1 as P);
    }
    Ok(())
}

pub(crate) unsafe fn wert_gesetzt(g: &Gtk, p: P) { (g.g_object_set_data)(p, PULSIEREND.as_ptr(), std::ptr::null_mut()) }
pub(crate) unsafe fn pulsiert(g: &Gtk, p: P) -> bool { !(g.g_object_get_data)(p, PULSIEREND.as_ptr()).is_null() }

// ------------------------------------------------------------ Stapel

pub(crate) fn stack(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_stack_new)() };
    unsafe { (g.gtk_stack_set_transition_type)(p, 1 /* CROSSFADE */) };
    neues(r, g, p)
}

fn stapel(r: &Ruf, i: usize) -> Result<P, Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, i)?;
    if !ist_stapel(g, p) { return Err(falsche_art(r, art, "ist kein Stapel (GTK4_STACK)")); }
    Ok(p)
}

/// Die Seiten in der Reihenfolge des Anlegens.
unsafe fn seiten(g: &Gtk, p: P) -> Vec<P> {
    let mut v = Vec::new();
    let mut k = (g.gtk_widget_get_first_child)(p);
    while !k.is_null() { v.push(k); k = (g.gtk_widget_get_next_sibling)(k); }
    v
}

pub(crate) fn stack_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = stapel(r, 0)?;
    let kind = kind_pruefen(r, g, 1)?;
    let name = r.text(2)?;
    if name.is_empty() { return Err(r.fehler("eine Seite des Stapels braucht einen Namen")); }
    let titel = if r.anzahl() > 3 { r.text(3)? } else { "" };
    let titel = if titel.is_empty() { name } else { titel };
    let (cn, ct) = (c_text(r, name)?, c_text(r, titel)?);
    unsafe {
        if !(g.gtk_stack_get_child_by_name)(p, cn.as_ptr()).is_null() {
            return Err(r.fehler(&format!("der Stapel hat schon eine Seite '{}'", name)));
        }
        (g.gtk_stack_add_titled)(p, kind, cn.as_ptr(), ct.as_ptr());
    }
    r.gib_ganz(unsafe { seiten(g, p).len() } as i64 - 1);
    Ok(())
}

pub(crate) fn stack_switcher(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = stapel(r, 0)?;
    let s = unsafe { (g.gtk_stack_switcher_new)() };
    unsafe { (g.gtk_stack_switcher_set_stack)(s, p) };
    neues(r, g, s)
}

pub(crate) fn name_setzen(r: &Ruf, g: &Gtk, p: P, name: &CStr) -> Result<(), Fehler> {
    unsafe {
        let kind = (g.gtk_stack_get_child_by_name)(p, name.as_ptr());
        if kind.is_null() {
            return Err(r.fehler(&format!("der Stapel hat keine Seite '{}'", name.to_string_lossy())));
        }
        (g.gtk_stack_set_visible_child)(p, kind);
    }
    Ok(())
}

pub(crate) unsafe fn name_lesen(g: &Gtk, p: P) -> String {
    let n = (g.gtk_stack_get_visible_child_name)(p);
    if n.is_null() { String::new() } else { aus_c(n) }
}

pub(crate) fn stelle_setzen(r: &Ruf, g: &Gtk, p: P, i: i64) -> Result<(), Fehler> {
    let s = unsafe { seiten(g, p) };
    match usize::try_from(i).ok().and_then(|i| s.get(i)) {
        Some(&k) => unsafe { (g.gtk_stack_set_visible_child)(p, k) },
        None => return Err(r.fehler(&format!("index {} -- der Stapel hat die Seiten 0 bis {}", i, s.len() as i64 - 1))),
    }
    Ok(())
}

pub(crate) unsafe fn stelle_lesen(g: &Gtk, p: P) -> i64 {
    let k = (g.gtk_stack_get_visible_child)(p);
    seiten(g, p).iter().position(|&s| s == k).map_or(-1, |i| i as i64)
}
