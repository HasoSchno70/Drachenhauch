//! Kontextmenue an einem Widget (`GTK_CONTEXT_MENU`), Radio-Menuepunkte
//! (`GTK_MENU_RADIO`) und Popover (`GTK_POPOVER`).
//!
//! Das Kontextmenue kommt mit der rechten Maustaste und mit der Menuetaste
//! bzw. Umschalt+F10 ("popup-menu"). Es ersetzt ein eingebautes Menue (das
//! eines Eingabefelds); wer das eingebaute ergaenzen will, nimmt
//! "populate-popup" und GTK_TEXT_GET_MENU. In einer Tabelle und einer Liste
//! waehlt der Rechtsklick vorher die Zeile darunter, wenn sie nicht schon
//! gewaehlt ist -- sonst wirkte das Menue auf die, die vorher gewaehlt war.
//!
//! Mausklicks bekommt nur ein Widget mit eigenem Eingang (Eingabefeld,
//! Textbereich, Tabelle, Liste, Zeichenflaeche, Knopf ...); eine Beschriftung,
//! ein Bild oder eine Kiste sehen sie nie -- dort ist es ein Fehler.

use super::*;
use crate::zeichnen::MausKnopf;

const MENUE: &CStr = c"dh-kontextmenue";

/// Die Zeile unter dem Rechtsklick waehlen, wenn sie nicht schon gewaehlt
/// ist (sonst bliebe eine Mehrfachauswahl erhalten).
unsafe fn tabellenzeile_waehlen(g: &Gtk, p: P, e: &MausKnopf) {
    let (mut x, mut y) = (e.x as c_int, e.y as c_int);
    if e.kopf.fenster != (g.gtk_tree_view_get_bin_window)(p) {
        let (mut bx, mut by) = (0 as c_int, 0 as c_int);
        (g.gtk_tree_view_convert_widget_to_bin_window_coords)(p, x, y, &mut bx, &mut by);
        (x, y) = (bx, by);
    }
    let mut pfad: P = std::ptr::null_mut();
    if (g.gtk_tree_view_get_path_at_pos)(p, x, y, &mut pfad, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
        return;
    }
    let sel = (g.gtk_tree_view_get_selection)(p);
    if (g.gtk_tree_selection_path_is_selected)(sel, pfad) == 0 {
        (g.gtk_tree_selection_unselect_all)(sel);
        (g.gtk_tree_selection_select_path)(sel, pfad);
    }
    (g.gtk_tree_path_free)(pfad);
}

/// Dasselbe in einer Liste (GtkListBox).
unsafe fn listenzeile_waehlen(g: &Gtk, p: P, ereignis: P) {
    let Some((_, y)) = crate::zeichnen::stelle(g, ereignis, p) else { return };
    let zeile = (g.gtk_list_box_get_row_at_y)(p, y as c_int);
    if zeile.is_null() || (g.gtk_list_box_row_is_selected)(zeile) != 0 { return; }
    (g.gtk_list_box_unselect_all)(p);
    (g.gtk_list_box_select_row)(p, zeile);
}

unsafe extern "C" fn geklickt(p: P, ereignis: P, menue: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    let e = &*(ereignis as *const MausKnopf);
    // nur der einfache Druck der rechten Taste
    if e.kopf.typ != 4 || e.knopf != 3 { return 0; }
    if ist(g, p, typen().tabelle) { tabellenzeile_waehlen(g, p, e) }
    else if ist(g, p, typen().liste) { listenzeile_waehlen(g, p, ereignis) }
    (g.gtk_widget_grab_focus)(p);
    (g.gtk_menu_popup_at_pointer)(menue, ereignis);
    1
}

unsafe extern "C" fn taste(p: P, menue: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    (g.gtk_menu_popup_at_widget)(menue, p, 8 /* SOUTH_WEST */, 2 /* NORTH_WEST */, std::ptr::null_mut());
    1
}

pub(crate) fn context_menu(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if matches!(art, Art::Beschriftung | Art::Bild | Art::Kiste | Art::Raster | Art::Trenner | Art::Fenster
                   | Art::Menue | Art::Menueleiste | Art::Menuepunkt) {
        return Err(falsche_art(r, art, "bekommt keine Mausklicks -- ein Kontextmenue braucht ein Widget, das sie nimmt (Eingabefeld, Textbereich, Tabelle, Liste, Zeichenflaeche, Knopf)"));
    }
    unsafe {
        let da = (g.g_object_get_data)(p, MENUE.as_ptr());
        if !da.is_null() { return neues(r, g, da); }
        let m = (g.gtk_menu_new)();
        if m.is_null() { return Err(r.fehler("GTK hat das Menue nicht angelegt")); }
        // haengt am Widget: Stil von dort, geht mit ihm
        (g.gtk_menu_attach_to_widget)(m, p, std::ptr::null_mut());
        (g.g_object_set_data)(p, MENUE.as_ptr(), m);
        (g.gtk_widget_add_events)(p, 1 << 8 /* BUTTON_PRESS_MASK */);
        (g.g_signal_connect_data)(p, c"button-press-event".as_ptr(), geklickt as *const () as P, m, std::ptr::null_mut(), 0);
        (g.g_signal_connect_data)(p, c"popup-menu".as_ptr(), taste as *const () as P, m, std::ptr::null_mut(), 0);
        neues(r, g, m)
    }
}

// ------------------------------------------------------------ Radio-Menuepunkte

pub(crate) unsafe fn ist_radiopunkt(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_radio_menu_item_get_type)()) }

/// Die Punkte der Gruppe in der Reihenfolge, in der sie angelegt wurden.
pub(crate) unsafe fn gruppe(g: &Gtk, p: P) -> Vec<P> {
    let mut v = Vec::new();
    let mut l = (g.gtk_radio_menu_item_get_group)(p);
    while !l.is_null() {
        v.push(*(l as *const P));
        l = *((l as *const P).add(1));
    }
    v.reverse();
    v
}

pub(crate) fn menu_radio(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = c_text(r, r.text(1)?)?;
    let mit_gruppe = r.anzahl() > 2 && r.arg(2).map(|a| a.typ) != Some(typ::NIL);
    let tag = if r.anzahl() > 3 { r.text(3)?.to_string() } else { String::new() };
    let an = if r.anzahl() > 4 { r.schalter(4)? } else { false };
    let eltern = menue_eltern(r)?;
    let vorbild = if mit_gruppe {
        let (v, art) = widget(r, 2)?;
        if !unsafe { ist_radiopunkt(g, v) } { return Err(falsche_art(r, art, "ist kein Radio-Menuepunkt (GTK_MENU_RADIO)")); }
        v
    } else { std::ptr::null_mut() };
    let punkt = unsafe {
        let p = (g.gtk_radio_menu_item_new_with_mnemonic_from_widget)(vorbild, text.as_ptr());
        if p.is_null() { return Err(r.fehler("GTK hat den Menuepunkt nicht angelegt")); }
        // vor dem Verbinden: der Anfangsstand ist keine Bedienung
        if an { (g.gtk_check_menu_item_set_active)(p, 1) }
        (g.gtk_menu_shell_append)(eltern, p);
        (g.gtk_widget_show_all)(p);
        p
    };
    // GTK schickt "activate" und "toggled" beim alten UND beim neuen Punkt;
    // gemeldet wird nur der, der jetzt gewaehlt ist.
    if !tag.is_empty() {
        let v = Box::into_raw(Box::new(Verbindung { signal: "activate".into(), ziel: Ziel::Kennwort(tag), objekt: punkt }));
        unsafe {
            (g.g_signal_connect_data)(punkt, c"toggled".as_ptr(), umgeschaltet as *const () as P, v as P,
                                      verbindung_weg as *const () as P, 0);
        }
    }
    neues(r, g, punkt)
}

unsafe extern "C" fn umgeschaltet(p: P, daten: P) {
    let Some(g) = GTK.get() else { return };
    if (g.gtk_check_menu_item_get_active)(p) == 0 { return; }
    let v = &*(daten as *const Verbindung);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(v)));
}

unsafe extern "C" fn verbindung_weg(daten: P, _c: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Verbindung)) }
}

// ------------------------------------------------------------ Popover

pub(crate) fn popover(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    let po = unsafe {
        let po = (g.gtk_popover_new)(p);
        if !po.is_null() { (g.gtk_container_set_border_width)(po, 6) }
        po
    };
    neues(r, g, po)
}
