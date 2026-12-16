//! Fenster: ueber einem anderen (modal), Groesse und Lage, maximieren,
//! Symbol (`GTK_WINDOW_*`).
//!
//! Groesse und Lage sind die von `gtk_window_get_size`/`get_position` --
//! das, was ein Programm sich merkt und beim naechsten Start wieder setzt
//! (ohne Schatten und Rand der Fensterverwaltung). Maximieren erledigt die
//! Fensterverwaltung, nicht sofort: `GTK_WINDOW_GET_MAXIMIZED` sieht es erst,
//! wenn sie geantwortet hat (nach ein paar GTK_ITERATE).

use super::*;

const SYMBOL: &CStr = c"dh-symbol";

fn fenster(r: &Ruf, i: usize) -> Result<P, Fehler> {
    let (p, art) = widget(r, i)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK_WINDOW)")); }
    Ok(p)
}

pub(crate) fn set_parent(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let ohne = r.anzahl() < 2 || r.arg(1).map(|a| a.typ) == Some(typ::NIL);
    let eltern = if ohne { std::ptr::null_mut() } else { fenster(r, 1)? };
    if eltern == p { return Err(r.fehler("ein Fenster kann nicht ueber sich selbst stehen")); }
    let modal = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    unsafe {
        (g.gtk_window_set_transient_for)(p, eltern);
        (g.gtk_window_set_modal)(p, modal as GBool);
        // mit dem Eltern zu, und beim ersten Zeigen mittig darueber
        (g.gtk_window_set_destroy_with_parent)(p, !eltern.is_null() as GBool);
        if !eltern.is_null() { (g.gtk_window_set_position)(p, 4 /* CENTER_ON_PARENT */) }
    }
    Ok(())
}

pub(crate) fn get_parent(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let e = unsafe { (g.gtk_window_get_transient_for)(p) };
    if e.is_null() { r.gib(&Wert::Nil) } else { neues(r, g, e) }
}

pub(crate) fn set_size(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let (b, h) = (r.ganz(1)?, r.ganz(2)?);
    if !(1..=16384).contains(&b) || !(1..=16384).contains(&h) {
        return Err(r.fehler(&format!("{} x {} -- Breite und Hoehe von 1 bis 16384", b, h)));
    }
    unsafe { (g.gtk_window_resize)(p, b as c_int, h as c_int) };
    Ok(())
}

fn groesse(r: &mut Ruf, breite: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let (mut b, mut h) = (0 as c_int, 0 as c_int);
    unsafe { (g.gtk_window_get_size)(p, &mut b, &mut h) };
    r.gib_ganz(if breite { b } else { h } as i64);
    Ok(())
}

pub(crate) fn get_width(r: &mut Ruf) -> Result<(), Fehler> { groesse(r, true) }
pub(crate) fn get_height(r: &mut Ruf) -> Result<(), Fehler> { groesse(r, false) }

pub(crate) fn set_position(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let (x, y) = (r.ganz(1)?, r.ganz(2)?);
    if x.abs() > 100_000 || y.abs() > 100_000 { return Err(r.fehler(&format!("{}, {} liegt zu weit draussen", x, y))); }
    unsafe { (g.gtk_window_move)(p, x as c_int, y as c_int) };
    Ok(())
}

fn lage(r: &mut Ruf, waagerecht: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let (mut x, mut y) = (0 as c_int, 0 as c_int);
    unsafe { (g.gtk_window_get_position)(p, &mut x, &mut y) };
    r.gib_ganz(if waagerecht { x } else { y } as i64);
    Ok(())
}

pub(crate) fn get_x(r: &mut Ruf) -> Result<(), Fehler> { lage(r, true) }
pub(crate) fn get_y(r: &mut Ruf) -> Result<(), Fehler> { lage(r, false) }

pub(crate) fn set_maximized(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let an = r.schalter(1)?;
    unsafe { if an { (g.gtk_window_maximize)(p) } else { (g.gtk_window_unmaximize)(p) } }
    Ok(())
}

pub(crate) fn get_maximized(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    r.gib_bool(unsafe { (g.gtk_window_is_maximized)(p) } != 0);
    Ok(())
}

/// Ein Bild als Datei oder der Name eines Sinnbilds ("document-edit").
pub(crate) fn set_icon(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let symbol = r.text(1)?.to_string();
    let c = c_text(r, &symbol)?;
    unsafe {
        if std::path::Path::new(&symbol).is_file() {
            let mut fehler: P = std::ptr::null_mut();
            if (g.gtk_window_set_icon_from_file)(p, c.as_ptr(), &mut fehler) == 0 {
                let text = if fehler.is_null() { String::new() } else {
                    // GError { domain, code, message }
                    let t = aus_c(*((fehler as *const u8).add(8) as *const *const c_char));
                    (g.g_error_free)(fehler);
                    t
                };
                return Err(r.fehler(&format!("'{}' laesst sich nicht als Symbol laden: {}", symbol, text)));
            }
            (g.gtk_window_set_icon_name)(p, std::ptr::null());
        } else {
            (g.gtk_window_set_icon)(p, std::ptr::null_mut());
            (g.gtk_window_set_icon_name)(p, if symbol.is_empty() { std::ptr::null() } else { c.as_ptr() });
        }
        let kopie = (g.g_strdup)(c.as_ptr());
        (g.g_object_set_data_full)(p, SYMBOL.as_ptr(), kopie as P, g.g_free as *const () as P);
    }
    Ok(())
}

/// Was GTK_WINDOW_SET_ICON zuletzt gesetzt hat.
pub(crate) fn get_icon(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let t = unsafe {
        let s = (g.g_object_get_data)(p, SYMBOL.as_ptr()) as *const c_char;
        if s.is_null() { String::new() } else { aus_c(s) }
    };
    r.gib_text(&t);
    Ok(())
}
