//! Fenster: ueber einem anderen (modal), Groesse, maximieren, Symbol
//! (`GTK4_WINDOW_*`), wie im Modul gtk.
//!
//! GTK 4 kennt keine Lage eines Fensters: wohin es kommt, entscheidet die
//! Fensterverwaltung (unter Wayland ohnehin). `GTK_WINDOW_SET_POSITION`,
//! `GTK_WINDOW_GET_X` und `GTK_WINDOW_GET_Y` gibt es darum hier nicht.
//!
//! Die Groesse ist die Vorgabegroesse (`default-width`/`-height`): GTK 4
//! fuehrt sie nach, wenn der Nutzer das Fenster zieht -- sie ist das, was
//! ein Programm sich merkt und beim naechsten Start wieder setzt.
//!
//! Ein Symbol ist der Name eines Sinnbilds; eine Datei ("symbol.png") nimmt
//! das Modul, indem es ihren Ordner in die Suche nach Sinnbildern legt und
//! den Namen ohne Endung setzt (GTK 4 setzt Symbole nur nach Namen).

use super::*;

const SYMBOL: &CStr = c"dh-symbol";

fn fenster(r: &Ruf, i: usize) -> Result<P, Fehler> {
    let (p, art) = widget(r, i)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK4_WINDOW)")); }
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
        // mit dem Eltern zu
        (g.gtk_window_set_destroy_with_parent)(p, !eltern.is_null() as GBool);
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
    unsafe { (g.gtk_window_set_default_size)(p, b as c_int, h as c_int) };
    Ok(())
}

fn groesse(r: &mut Ruf, breite: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let (mut b, mut h) = (0 as c_int, 0 as c_int);
    unsafe { (g.gtk_window_get_default_size)(p, &mut b, &mut h) };
    r.gib_ganz(if breite { b } else { h } as i64);
    Ok(())
}

pub(crate) fn get_width(r: &mut Ruf) -> Result<(), Fehler> { groesse(r, true) }
pub(crate) fn get_height(r: &mut Ruf) -> Result<(), Fehler> { groesse(r, false) }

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

pub(crate) fn set_icon(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = fenster(r, 0)?;
    let symbol = r.text(1)?.to_string();
    let pfad = Path::new(&symbol);
    let name = if pfad.is_file() {
        // Erst ansehen, ob es ein Bild ist: GTK sagte es sonst nie.
        let cp = c_text(r, &symbol)?;
        unsafe {
            let mut fehler: P = std::ptr::null_mut();
            let datei = (g.g_file_new_for_path)(cp.as_ptr());
            let b = (g.gdk_texture_new_from_file)(datei, &mut fehler);
            (g.g_object_unref)(datei);
            if b.is_null() {
                return Err(r.fehler(&format!("'{}' laesst sich nicht als Symbol laden: {}", symbol, gerror(g, fehler))));
            }
            (g.g_object_unref)(b);
        }
        let ordner = pfad.parent().map(|o| if o.as_os_str().is_empty() { Path::new(".") } else { o }).unwrap_or(Path::new("."));
        let ordner = std::fs::canonicalize(ordner).unwrap_or_else(|_| ordner.to_path_buf());
        let stamm = pfad.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let co = c_text(r, &ordner.to_string_lossy())?;
        unsafe { einfach::sinnbilder_suchen(g, &co) };
        stamm
    } else { symbol.clone() };
    let cn = c_text(r, &name)?;
    let cs = c_text(r, &symbol)?;
    unsafe {
        (g.gtk_window_set_icon_name)(p, if name.is_empty() { std::ptr::null() } else { cn.as_ptr() });
        let kopie = (g.g_strdup)(cs.as_ptr());
        (g.g_object_set_data_full)(p, SYMBOL.as_ptr(), kopie as P, g.g_free as *const () as P);
    }
    Ok(())
}

/// Was GTK4_WINDOW_SET_ICON zuletzt gesetzt hat.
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

