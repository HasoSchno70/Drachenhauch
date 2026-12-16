//! Bausteine wie im Modul gtk: Umschaltknopf, Knopf mit Sinnbild,
//! Sinnbild, Liste, Kopfleiste, Menueknopf, Teiler, Aufdecker, Einstellungen
//! von GTK, Vollbild.
//!
//! Anders als in GTK 3:
//! - ein Knopf mit Beschriftung UND Sinnbild hat als Kind eine Kiste aus
//!   beidem (`gtk_button_set_icon_name` ersetzte die Beschriftung); die
//!   Beschriftung haengt als "dh-schild" am Knopf;
//! - die Kopfleiste hat keinen Titel und Untertitel mehr: das Modul setzt
//!   eine Kiste mit zwei Beschriftungen (CSS-Klassen "title"/"subtitle")
//!   als Titel ein, wie libadwaita;
//! - ein Menueknopf bekommt sein Menue als Modell (`GTK4_MENU(knopf, "")`),
//!   mit eigener Aktionsgruppe "dh" und eigenen Kuerzeln am Knopf.

use super::*;

const SCHILD: &CStr = c"dh-schild";
const TITEL: &CStr = c"dh-titel";
const UNTERTITEL: &CStr = c"dh-untertitel";

pub(crate) unsafe fn ist_umschalter(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_toggle_button_get_type)()) }
pub(crate) unsafe fn ist_liste(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_list_box_get_type)()) }
pub(crate) unsafe fn ist_kopfleiste(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_header_bar_get_type)()) }
pub(crate) unsafe fn ist_teiler(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_paned_get_type)()) }
pub(crate) unsafe fn ist_aufdecker(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_revealer_get_type)()) }

/// Ein Sinnbild aus dem Thema (oder GTK4_ICON_PATH_ADD) an einen Knopf;
/// ohne Beschriftung ist der Knopf nur das Sinnbild.
pub(crate) fn sinnbild_dran(r: &Ruf, g: &Gtk, knopf: P, name: &str, text: &CStr) -> Result<(), Fehler> {
    if name.is_empty() { return Ok(()); }
    let c = c_text(r, name)?;
    unsafe {
        if text.to_bytes().is_empty() {
            (g.gtk_button_set_icon_name)(knopf, c.as_ptr());
            return Ok(());
        }
        let kiste = (g.gtk_box_new)(0 /* waagerecht */, 6);
        let schild = (g.gtk_label_new_with_mnemonic)(text.as_ptr());
        (g.gtk_box_append)(kiste, (g.gtk_image_new_from_icon_name)(c.as_ptr()));
        (g.gtk_box_append)(kiste, schild);
        (g.gtk_label_set_mnemonic_widget)(schild, knopf);
        (g.gtk_button_set_child)(knopf, kiste);
        (g.g_object_set_data)(knopf, SCHILD.as_ptr(), schild);
    }
    Ok(())
}

/// Die Beschriftung eines Knopfs mit Sinnbild (sonst null).
pub(crate) unsafe fn schild(g: &Gtk, knopf: P) -> P { (g.g_object_get_data)(knopf, SCHILD.as_ptr()) }

pub(crate) fn toggle_button(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let sinnbild = if r.anzahl() > 1 { r.text(1)? } else { "" };
    let an = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let p = unsafe { (g.gtk_toggle_button_new_with_mnemonic)(t.as_ptr()) };
    if !p.is_null() {
        sinnbild_dran(r, g, p, sinnbild, &t)?;
        unsafe { (g.gtk_toggle_button_set_active)(p, an as GBool) }
    }
    neues(r, g, p)
}

pub(crate) fn icon(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = c_text(r, r.text(0)?)?;
    let groesse = r.ganz_oder(1, 16)?;
    if !(1..=512).contains(&groesse) { return Err(r.fehler(&format!("size muss zwischen 1 und 512 liegen, nicht {}", groesse))); }
    let p = unsafe { (g.gtk_image_new_from_icon_name)(c.as_ptr()) };
    if !p.is_null() { unsafe { (g.gtk_image_set_pixel_size)(p, groesse as c_int) } }
    neues(r, g, p)
}

pub(crate) fn icon_path_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let pfad = r.text(0)?;
    if !Path::new(pfad).is_dir() { return Err(r.fehler(&format!("'{}' ist kein Ordner", pfad))); }
    let c = c_text(r, pfad)?;
    unsafe { sinnbilder_suchen(g, &c) };
    Ok(())
}

/// Einen Ordner in die Suche nach Sinnbildern -- als Thema (hicolor/...)
/// und mit Dateien darin selbst ("name.png").
pub(crate) unsafe fn sinnbilder_suchen(g: &Gtk, ordner: &CStr) {
    let thema = (g.gtk_icon_theme_get_for_display)((g.gdk_display_get_default)());
    if !thema.is_null() { (g.gtk_icon_theme_add_search_path)(thema, ordner.as_ptr()) }
}

pub(crate) fn listbox(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_list_box_new)() };
    neues(r, g, p)
}

fn liste(r: &Ruf, g: &Gtk, i: usize) -> Result<P, Fehler> {
    let (p, art) = widget(r, i)?;
    if !unsafe { ist_liste(g, p) } { return Err(falsche_art(r, art, "ist keine Liste (GTK4_LISTBOX)")); }
    Ok(p)
}

pub(crate) fn listbox_clear(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = liste(r, g, 0)?;
    unsafe {
        loop {
            let zeile = (g.gtk_list_box_get_row_at_index)(p, 0);
            if zeile.is_null() { break; }
            (g.gtk_list_box_remove)(p, zeile);
        }
    }
    Ok(())
}

/// Die gewaehlte Zeile (-1 = keine).
pub(crate) unsafe fn liste_auswahl(g: &Gtk, p: P) -> i64 {
    let zeile = (g.gtk_list_box_get_selected_row)(p);
    if zeile.is_null() { -1 } else { (g.gtk_list_box_row_get_index)(zeile) as i64 }
}

pub(crate) unsafe fn liste_waehlen(g: &Gtk, p: P, i: i64) {
    let zeile = if i < 0 || i > c_int::MAX as i64 { std::ptr::null_mut() } else { (g.gtk_list_box_get_row_at_index)(p, i as c_int) };
    if zeile.is_null() { (g.gtk_list_box_unselect_all)(p) } else { (g.gtk_list_box_select_row)(p, zeile) }
}

pub(crate) fn headerbar(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let titel = if r.anzahl() > 1 { r.text(1)? } else { "" };
    let unter = if r.anzahl() > 2 { r.text(2)? } else { "" };
    let (ct, cu) = (c_text(r, titel)?, c_text(r, unter)?);
    let (fenster, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK4_WINDOW)")); }
    let p = unsafe {
        let p = (g.gtk_header_bar_new)();
        if !p.is_null() {
            // Titel und Untertitel uebereinander, wie die Kopfleiste von GTK 3
            let kiste = (g.gtk_box_new)(1 /* senkrecht */, 0);
            (g.gtk_widget_set_valign)(kiste, 3 /* CENTER */);
            let t = (g.gtk_label_new)(if titel.is_empty() { (g.gtk_window_get_title)(fenster) } else { ct.as_ptr() });
            (g.gtk_widget_add_css_class)(t, c"title".as_ptr());
            let u = (g.gtk_label_new)(cu.as_ptr());
            (g.gtk_widget_add_css_class)(u, c"subtitle".as_ptr());
            (g.gtk_widget_set_visible)(u, !unter.is_empty() as GBool);
            (g.gtk_box_append)(kiste, t);
            (g.gtk_box_append)(kiste, u);
            (g.gtk_header_bar_set_title_widget)(p, kiste);
            (g.g_object_set_data)(p, TITEL.as_ptr(), t);
            (g.g_object_set_data)(p, UNTERTITEL.as_ptr(), u);
            (g.gtk_window_set_titlebar)(fenster, p);
        }
        p
    };
    neues(r, g, p)
}

/// Titel der Kopfleiste setzen; `unter`: den Untertitel (leer = keiner).
pub(crate) unsafe fn kopf_setzen(g: &Gtk, p: P, t: &CStr, unter: bool) {
    let l = (g.g_object_get_data)(p, if unter { UNTERTITEL.as_ptr() } else { TITEL.as_ptr() });
    if l.is_null() { return; }
    (g.gtk_label_set_text)(l, t.as_ptr());
    if unter { (g.gtk_widget_set_visible)(l, !t.to_bytes().is_empty() as GBool) }
}

pub(crate) unsafe fn kopf_lesen(g: &Gtk, p: P, unter: bool) -> String {
    let l = (g.g_object_get_data)(p, if unter { UNTERTITEL.as_ptr() } else { TITEL.as_ptr() });
    if l.is_null() { String::new() } else { aus_c((g.gtk_label_get_text)(l)) }
}

pub(crate) fn headerbar_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let ende = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let (bar, art) = widget(r, 0)?;
    if !unsafe { ist_kopfleiste(g, bar) } { return Err(falsche_art(r, art, "ist keine Kopfleiste (GTK4_HEADERBAR)")); }
    let kind = kind_pruefen(r, g, 1)?;
    unsafe { if ende { (g.gtk_header_bar_pack_end)(bar, kind) } else { (g.gtk_header_bar_pack_start)(bar, kind) } }
    Ok(())
}

pub(crate) fn menu_button(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let sinnbild = if r.anzahl() > 0 { r.text(0)? } else { "open-menu-symbolic" };
    let p = unsafe { (g.gtk_menu_button_new)() };
    if !p.is_null() && !sinnbild.is_empty() {
        let c = c_text(r, sinnbild)?;
        unsafe { (g.gtk_menu_button_set_icon_name)(p, c.as_ptr()) }
    }
    neues(r, g, p)
}

/// Das Menue hinter einem Menueknopf: ein `GMenu` mit Aktionsgruppe "dh"
/// und Kuerzeln am Knopf (die Punkte suchen ihre Aktionen vom Aufklapper
/// aus, der im Knopf steckt). Ein zweites `GTK4_MENU` liefert dasselbe.
pub(crate) unsafe fn knopfmenue(g: &Gtk, knopf: P) -> P {
    let da = (g.g_object_get_data)(knopf, c"dh-menue".as_ptr());
    if !da.is_null() { return da; }
    let gruppe = (g.g_simple_action_group_new)();
    (g.gtk_widget_insert_action_group)(knopf, c"dh".as_ptr(), gruppe);
    (g.g_object_unref)(gruppe);
    let kuerzel = (g.gtk_shortcut_controller_new)();
    (g.gtk_shortcut_controller_set_scope)(kuerzel, 2 /* GTK_SHORTCUT_SCOPE_GLOBAL */);
    (g.gtk_widget_add_controller)(knopf, kuerzel);
    let m = menue_neu(g, gruppe, kuerzel);
    (g.gtk_menu_button_set_menu_model)(knopf, m);
    (g.g_object_set_data)(knopf, c"dh-menue".as_ptr(), m);
    (g.g_object_unref)(m);
    m
}

pub(crate) fn paned(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let senkrecht = if r.anzahl() > 0 { r.schalter(0)? } else { false };
    let p = unsafe { (g.gtk_paned_new)(senkrecht as c_int) };
    neues(r, g, p)
}

/// Ein Kind in den Teiler: erst die linke (obere) Seite, dann die andere.
pub(crate) fn teiler_hinein(r: &Ruf, g: &Gtk, p: P, kind: P) -> Result<(), Fehler> {
    unsafe {
        if (g.gtk_paned_get_start_child)(p).is_null() { (g.gtk_paned_set_start_child)(p, kind) }
        else if (g.gtk_paned_get_end_child)(p).is_null() { (g.gtk_paned_set_end_child)(p, kind) }
        else { return Err(r.fehler("ein Teiler hat schon zwei Kinder")); }
    }
    Ok(())
}

pub(crate) fn revealer(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_revealer_new)() };
    neues(r, g, p)
}

pub(crate) fn window_set_fullscreen(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let an = r.schalter(1)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK4_WINDOW)")); }
    unsafe { if an { (g.gtk_window_fullscreen)(p) } else { (g.gtk_window_unfullscreen)(p) } }
    Ok(())
}

fn einstellungen(r: &Ruf, g: &Gtk) -> Result<P, Fehler> {
    let p = unsafe { (g.gtk_settings_get_default)() };
    if p.is_null() { return Err(r.fehler("GTK hat keine Einstellungen (kein Bildschirm)")); }
    Ok(p)
}

pub(crate) fn set_setting(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let name = r.text(0)?;
    let p = einstellungen(r, g)?;
    objekt_setzen(r, g, p, name, 1)
}

pub(crate) fn get_setting(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let name = r.text(0)?;
    let p = einstellungen(r, g)?;
    let t = objekt_lesen(r, g, p, name)?.als_text();
    r.gib_text(&t);
    Ok(())
}
