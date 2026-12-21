//! Kleine Widgets: Expander, Schalter, Ladekringel, unbestimmter
//! Fortschritt, Stapel mit Umschalter.
//!
//! Sie haben keine eigene `Art`: ein Expander und ein Stapel sind
//! Behaelter, Schalter und Ladekringel schlichte Widgets. Die gemeinsamen
//! Befehle (GTK_SET_CHECKED, GTK_SET_TEXT, GTK_SET_SELECTED ...) fragen hier
//! nach dem GType.

use super::*;

/// Ein Fortschrittsbalken, der zuletzt pulsierte statt einen Wert zu zeigen.
const PULSIEREND: &CStr = c"dh-pulsierend";

pub(crate) fn ist_expander(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_expander_get_type)()) } }
pub(crate) fn ist_schalter(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_switch_get_type)()) } }
pub(crate) fn ist_kringel(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_spinner_get_type)()) } }
pub(crate) fn ist_stapel(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_stack_get_type)()) } }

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
        // Ein Schalter steht sonst so hoch wie die Zeile, in der er steckt.
        (g.gtk_widget_set_valign)(p, 3 /* CENTER */);
    }
    neues(r, g, p)
}

pub(crate) fn spinner(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let an = if r.anzahl() > 0 { r.schalter(0)? } else { false };
    let p = unsafe { (g.gtk_spinner_new)() };
    unsafe { if an { (g.gtk_spinner_start)(p) } }
    neues(r, g, p)
}

/// GTK_SET_CHECKED fuer Expander (offen), Schalter (an), Ladekringel (dreht).
/// `false` = keins von ihnen.
pub(crate) unsafe fn haken_setzen(g: &Gtk, p: P, an: bool) -> bool {
    if ist_expander(g, p) { (g.gtk_expander_set_expanded)(p, an as GBool) }
    else if ist_schalter(g, p) { (g.gtk_switch_set_active)(p, an as GBool) }
    else if ist_kringel(g, p) { if an { (g.gtk_spinner_start)(p) } else { (g.gtk_spinner_stop)(p) } }
    else { return false }
    true
}

pub(crate) fn haken_lesen(r: &Ruf, g: &Gtk, p: P) -> Result<Option<bool>, Fehler> {
    Ok(unsafe {
        if ist_expander(g, p) { Some((g.gtk_expander_get_expanded)(p) != 0) }
        else if ist_schalter(g, p) { Some((g.gtk_switch_get_active)(p) != 0) }
        else if ist_kringel(g, p) {
            match objekt_lesen(r, g, p, "active")? { Gelesen::Bool(b) => Some(b), _ => Some(false) }
        }
        else { None }
    })
}

// ------------------------------------------------------------ Fortschritt

pub(crate) fn progress_pulse(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Fortschritt { return Err(falsche_art(r, art, "ist kein Fortschrittsbalken (GTK_PROGRESS)")); }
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

/// Ein Wert beendet das Pulsieren (GTK zeigt dann wieder den Anteil).
pub(crate) unsafe fn wert_gesetzt(g: &Gtk, p: P) {
    (g.g_object_set_data)(p, PULSIEREND.as_ptr(), std::ptr::null_mut());
}

pub(crate) unsafe fn pulsiert(g: &Gtk, p: P) -> bool {
    !(g.g_object_get_data)(p, PULSIEREND.as_ptr()).is_null()
}

// ------------------------------------------------------------ Stapel

pub(crate) fn stack(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_stack_new)() };
    // Wie das Reiterwerk: so hoch wie die hoechste Seite, gleitend.
    unsafe { (g.gtk_stack_set_transition_type)(p, 1 /* CROSSFADE */) };
    neues(r, g, p)
}

fn stapel(r: &Ruf, i: usize) -> Result<P, Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, i)?;
    if !ist_stapel(g, p) { return Err(falsche_art(r, art, "ist kein Stapel (GTK_STACK)")); }
    Ok(p)
}

/// Die Kinder des Stapels in der Reihenfolge des Anlegens.
pub(crate) unsafe fn seiten(g: &Gtk, p: P) -> Vec<P> {
    let liste = (g.gtk_container_get_children)(p);
    let mut v = Vec::new();
    // GList { data, next, prev }
    let mut l = liste;
    while !l.is_null() { v.push(*(l as *const P)); l = *((l as *const P).add(1)); }
    if !liste.is_null() { (g.g_list_free)(liste) }
    v
}

pub(crate) fn stack_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = stapel(r, 0)?;
    let (kind, _) = widget(r, 1)?;
    let name = r.text(2)?;
    if name.is_empty() { return Err(r.fehler("eine Seite des Stapels braucht einen Namen")); }
    let titel = if r.anzahl() > 3 { r.text(3)? } else { "" };
    let titel = if titel.is_empty() { name } else { titel };
    let (cn, ct) = (c_text(r, name)?, c_text(r, titel)?);
    unsafe {
        if !(g.gtk_stack_get_child_by_name)(p, cn.as_ptr()).is_null() {
            return Err(r.fehler(&format!("der Stapel hat schon eine Seite '{}'", name)));
        }
        // Eine unsichtbare Seite laesst sich nicht zeigen -- auch nicht vor GTK_SHOW.
        (g.gtk_widget_show_all)(kind);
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

/// GTK_SET_TEXT: die Seite mit diesem Namen zeigen.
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
