//! Bilder im Fenster (`GTK4_IMAGE`, `GTK4_IMAGE_SET`): aus einer Datei oder
//! aus einem IMAGE des Programms, in einer Groesse -- wie im Modul gtk.
//!
//! Breite oder Hoehe -1 heisst "nach dem Seitenverhaeltnis", beide -1 die
//! eigene Groesse. Eine Datei kommt so gedreht, wie die Kamera es vermerkt
//! hat: geladen wird ueber gdk-pixbuf (GDK selbst liest den Vermerk nicht),
//! gezeigt als Textur in einem `GtkPicture`.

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

/// Ein Pixbuf (eigene Referenz) aus einer Datei, so gedreht, wie die Kamera
/// es vermerkt hat.
pub(crate) unsafe fn pixbuf_datei(r: &Ruf, g: &Gtk, pfad: &str) -> Result<P, Fehler> {
    let c = c_text(r, pfad)?;
    let mut fehler: P = std::ptr::null_mut();
    let p = (g.gdk_pixbuf_new_from_file)(c.as_ptr(), &mut fehler);
    if p.is_null() {
        let e = gerror(g, fehler);
        return Err(r.fehler(&format!("'{}' laesst sich nicht als Bild laden ({})", pfad, e)));
    }
    let gedreht = (g.gdk_pixbuf_apply_embedded_orientation)(p);
    Ok(if gedreht.is_null() { p } else { (g.g_object_unref)(p); gedreht })
}

/// Eine neue Textur (eigene Referenz) aus dem Argument `i`: Pfad oder IMAGE.
unsafe fn textur(r: &Ruf, g: &Gtk, i: usize, b: i64, h: i64) -> Result<P, Fehler> {
    let roh = if r.arg(i).map(|a| a.typ) == Some(typ::STRING) {
        pixbuf_datei(r, g, r.text(i)?)?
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
    let bild = if (zb, zh) == (w, hh) { roh } else {
        let s = (g.gdk_pixbuf_scale_simple)(roh, zb, zh, 2 /* BILINEAR */);
        (g.g_object_unref)(roh);
        if s.is_null() { return Err(r.fehler(&format!("GTK hat kein Bild von {} x {} angelegt", zb, zh))); }
        s
    };
    let t = (g.gdk_texture_new_for_pixbuf)(bild);
    (g.g_object_unref)(bild);
    Ok(t)
}

/// GTK4_IMAGE(path, width = -1, height = -1)
pub(crate) fn image(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (b, h) = masse(r, 1)?;
    let p = unsafe {
        let t = textur(r, g, 0, b, h)?;
        let p = (g.gtk_picture_new_for_paintable)(t);
        (g.g_object_unref)(t);
        p
    };
    neues(r, g, p)
}

fn bild_widget(r: &Ruf) -> Result<P, Fehler> {
    let (p, art) = widget(r, 0)?;
    if art != Art::Bild { return Err(falsche_art(r, art, "ist kein Bild (GTK4_IMAGE, GTK4_ICON)")); }
    Ok(p)
}

/// Ein `GtkImage` (GTK4_ICON) statt eines `GtkPicture`?
unsafe fn ist_sinnbild(g: &Gtk, p: P) -> bool { ist(g, p, typen().image) }

/// GTK4_IMAGE_SET(image, path, width = -1, height = -1)
pub(crate) fn image_set(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = bild_widget(r)?;
    let (b, h) = masse(r, 2)?;
    unsafe {
        let t = textur(r, g, 1, b, h)?;
        if ist_sinnbild(g, p) { (g.gtk_image_set_from_paintable)(p, t) } else { (g.gtk_picture_set_paintable)(p, t) }
        (g.g_object_unref)(t);
    }
    Ok(())
}

/// Die Groesse des gezeigten Bildes; bei einem Sinnbild (GTK4_ICON) seine
/// Punktgroesse.
fn groesse(r: &mut Ruf, breite: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = bild_widget(r)?;
    let n = unsafe {
        let bild = if !ist_sinnbild(g, p) { (g.gtk_picture_get_paintable)(p) }
            else if (g.gtk_image_get_storage_type)(p) == 3 /* PAINTABLE */ { (g.gtk_image_get_paintable)(p) }
            else { std::ptr::null_mut() };
        if bild.is_null() { if ist_sinnbild(g, p) { (g.gtk_image_get_pixel_size)(p) } else { 0 } }
        else if breite { (g.gdk_paintable_get_intrinsic_width)(bild) } else { (g.gdk_paintable_get_intrinsic_height)(bild) }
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
