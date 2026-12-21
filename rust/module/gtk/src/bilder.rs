//! Bilder im Fenster (`GTK_IMAGE`, `GTK_IMAGE_SET`): aus einer Datei oder
//! aus einem IMAGE des Programms, in einer Groesse.
//!
//! Breite oder Hoehe -1 heisst "nach dem Seitenverhaeltnis", beide -1 die
//! eigene Groesse. Eine Datei kommt so gedreht, wie die Kamera es vermerkt
//! hat (wie bei GTK_DRAW_IMAGE).

use super::*;

/// Die Groesse, in der ein Bild von `w` x `h` erscheinen soll.
fn ziel_groesse(w: c_int, h: c_int, b: i64, hh: i64) -> (c_int, c_int) {
    let (w, h) = (w.max(1) as f64, h.max(1) as f64);
    let (b, hh) = match (b, hh) {
        (-1, -1) => (w, h),
        (-1, y) => (w * y as f64 / h, y as f64),
        (x, -1) => (x as f64, h * x as f64 / w),
        (x, y) => (x as f64, y as f64),
    };
    ((b.round() as c_int).max(1), (hh.round() as c_int).max(1))
}

fn masse(r: &Ruf, i: usize) -> Result<(i64, i64), Fehler> {
    let b = if r.anzahl() > i { r.ganz(i)? } else { -1 };
    let h = if r.anzahl() > i + 1 { r.ganz(i + 1)? } else { -1 };
    for x in [b, h] {
        if x != -1 && !(1..=16384).contains(&x) {
            return Err(r.fehler(&format!("{} x {} -- Breite und Hoehe von 1 bis 16384, -1 = nach dem Seitenverhaeltnis", b, h)));
        }
    }
    Ok((b, h))
}

/// Ein neuer Pixbuf (eigene Referenz) aus dem Argument `i`: Pfad oder IMAGE.
unsafe fn pixbuf(r: &Ruf, g: &Gtk, i: usize, b: i64, h: i64) -> Result<P, Fehler> {
    let roh = if r.arg(i).map(|a| a.typ) == Some(typ::STRING) {
        let pfad = r.text(i)?;
        let c = c_text(r, pfad)?;
        let mut fehler: P = std::ptr::null_mut();
        let p = (g.gdk_pixbuf_new_from_file)(c.as_ptr(), &mut fehler);
        if p.is_null() {
            let e = gerror(g, fehler);
            return Err(r.fehler(&format!("'{}' laesst sich nicht als Bild laden ({})", pfad, e)));
        }
        let gedreht = (g.gdk_pixbuf_apply_embedded_orientation)(p);
        if gedreht.is_null() { p } else { (g.g_object_unref)(p); gedreht }
    } else {
        let bild = r.bild(i)?;
        let (w, hh) = (bild.breite as c_int, bild.hoehe as c_int);
        if w <= 0 || hh <= 0 { return Err(r.fehler("das IMAGE ist leer")); }
        let p = (g.gdk_pixbuf_new)(0 /* RGB */, 1, 8, w, hh);
        if p.is_null() { return Err(r.fehler(&format!("GTK hat kein Bild von {} x {} angelegt", w, hh))); }
        let (ziel, schritt) = ((g.gdk_pixbuf_get_pixels)(p), (g.gdk_pixbuf_get_rowstride)(p) as usize);
        let zeile = w as usize * 4;
        for y in 0..hh as usize {
            std::ptr::copy_nonoverlapping(bild.rgba.as_ptr().add(y * zeile), ziel.add(y * schritt), zeile);
        }
        p
    };
    let (w, hh) = ((g.gdk_pixbuf_get_width)(roh), (g.gdk_pixbuf_get_height)(roh));
    let (zb, zh) = ziel_groesse(w, hh, b, h);
    if (zb, zh) == (w, hh) { return Ok(roh); }
    let s = (g.gdk_pixbuf_scale_simple)(roh, zb, zh, 2 /* BILINEAR */);
    (g.g_object_unref)(roh);
    if s.is_null() { return Err(r.fehler(&format!("GTK hat kein Bild von {} x {} angelegt", zb, zh))); }
    Ok(s)
}

pub(crate) fn image(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (b, h) = masse(r, 1)?;
    let p = unsafe {
        let bild = pixbuf(r, g, 0, b, h)?;
        let p = (g.gtk_image_new_from_pixbuf)(bild);
        (g.g_object_unref)(bild);
        p
    };
    neues(r, g, p)
}

fn bild_widget(r: &Ruf) -> Result<P, Fehler> {
    let (p, art) = widget(r, 0)?;
    if art != Art::Bild { return Err(falsche_art(r, art, "ist kein Bild (GTK_IMAGE, GTK_ICON)")); }
    Ok(p)
}

pub(crate) fn image_set(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = bild_widget(r)?;
    let (b, h) = masse(r, 2)?;
    unsafe {
        let bild = pixbuf(r, g, 1, b, h)?;
        (g.gtk_image_set_from_pixbuf)(p, bild);
        (g.g_object_unref)(bild);
    }
    Ok(())
}

/// Die Groesse des gezeigten Bildes; bei einem Sinnbild (GTK_ICON) seine
/// Punktgroesse.
fn groesse(r: &mut Ruf, breite: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = bild_widget(r)?;
    let n = unsafe {
        let pb = if (g.gtk_image_get_storage_type)(p) == 1 /* PIXBUF */ { (g.gtk_image_get_pixbuf)(p) } else { std::ptr::null_mut() };
        if pb.is_null() { (g.gtk_image_get_pixel_size)(p) }
        else if breite { (g.gdk_pixbuf_get_width)(pb) } else { (g.gdk_pixbuf_get_height)(pb) }
    };
    r.gib_ganz(n as i64);
    Ok(())
}

pub(crate) fn get_width(r: &mut Ruf) -> Result<(), Fehler> { groesse(r, true) }
pub(crate) fn get_height(r: &mut Ruf) -> Result<(), Fehler> { groesse(r, false) }

#[cfg(test)]
mod tests {
    use super::ziel_groesse;

    #[test]
    fn seitenverhaeltnis() {
        assert_eq!(ziel_groesse(200, 100, -1, -1), (200, 100));
        assert_eq!(ziel_groesse(200, 100, 50, -1), (50, 25));
        assert_eq!(ziel_groesse(200, 100, -1, 50), (100, 50));
        assert_eq!(ziel_groesse(200, 100, 30, 30), (30, 30));
    }
}
