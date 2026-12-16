//! Reiterwerk: Seiten entfernen, umbenennen, schliessbar machen, umordnen
//! (`GTK_NOTEBOOK_*`).
//!
//! Seiten zaehlen ab 0 und wandern (Schliessen, Umordnen); fest ist das
//! Kind einer Seite -- `GTK_NOTEBOOK_INDEX` sagt, wo es gerade steht.
//! Der Reiterkopf ist eine Beschriftung oder, wenn schliessbar, eine Kiste
//! aus Beschriftung und Knopf; die Beschriftung haengt dann als "dh-schild"
//! an der Kiste, der Knopf als "dh-schliessen" am Kind.
//!
//! Der Knopf zum Schliessen schliesst nicht selbst: er meldet "close" (ein
//! Kennwort) oder ruft tag(kind) -- das Programm fragt vielleicht erst nach
//! Ungesichertem und nimmt die Seite dann mit GTK_NOTEBOOK_REMOVE weg.

use super::*;

const SCHILD: &CStr = c"dh-schild";
const SCHLIESSEN: &CStr = c"dh-schliessen";
const UMORDNEN: &CStr = c"dh-umordnen";

thread_local! {
    /// Das Kind der Seite, deren Knopf zuletzt gedrueckt wurde.
    static ZU: Cell<usize> = const { Cell::new(0) };
}

fn reiterwerk(r: &Ruf) -> Result<P, Fehler> {
    let (nb, art) = widget(r, 0)?;
    if art != Art::Reiter { return Err(falsche_art(r, art, "ist kein Reiterwerk (GTK_NOTEBOOK)")); }
    Ok(nb)
}

/// Die Seite am Argument `i`: ihr Kind.
fn seite(r: &Ruf, g: &Gtk, nb: P, i: usize) -> Result<P, Fehler> {
    let n = r.ganz(i)?;
    let anzahl = unsafe { (g.gtk_notebook_get_n_pages)(nb) } as i64;
    if n < 0 || n >= anzahl {
        return Err(r.fehler(&format!("page {} -- erwartet 0 bis {}", n, anzahl - 1)));
    }
    Ok(unsafe { (g.gtk_notebook_get_nth_page)(nb, n as c_int) })
}

/// Die Beschriftung im Reiterkopf des Kindes.
unsafe fn schild(g: &Gtk, nb: P, kind: P) -> P {
    let kopf = (g.gtk_notebook_get_tab_label)(nb, kind);
    if kopf.is_null() { return kopf; }
    let s = (g.g_object_get_data)(kopf, SCHILD.as_ptr());
    if s.is_null() { kopf } else { s }
}

/// Nach dem Anlegen einer Seite: umordnen, wenn das Reiterwerk es soll.
pub(crate) unsafe fn neue_seite(g: &Gtk, nb: P, kind: P) {
    if !(g.g_object_get_data)(nb, UMORDNEN.as_ptr()).is_null() { (g.gtk_notebook_set_tab_reorderable)(nb, kind, 1) }
}

unsafe extern "C" fn geschlossen(_knopf: P, daten: P) {
    let v = &*(daten as *const Verbindung);
    ZU.with(|z| z.set(v.objekt as usize));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(v)));
}

unsafe extern "C" fn verbindung_weg(daten: P, _c: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Verbindung)) }
}

pub(crate) fn remove(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    seite(r, g, nb, 1)?;
    unsafe { (g.gtk_notebook_remove_page)(nb, r.ganz(1)? as c_int) };
    Ok(())
}

pub(crate) fn count(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    r.gib_ganz(unsafe { (g.gtk_notebook_get_n_pages)(nb) } as i64);
    Ok(())
}

pub(crate) fn index(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let (kind, _) = widget(r, 1)?;
    r.gib_ganz(unsafe { (g.gtk_notebook_page_num)(nb, kind) } as i64);
    Ok(())
}

pub(crate) fn get_page(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let kind = seite(r, g, nb, 1)?;
    neues(r, g, kind)
}

pub(crate) fn set_label(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let kind = seite(r, g, nb, 1)?;
    let t = c_text(r, r.text(2)?)?;
    unsafe { (g.gtk_label_set_text)(schild(g, nb, kind), t.as_ptr()) };
    Ok(())
}

pub(crate) fn get_label(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let kind = seite(r, g, nb, 1)?;
    let t = unsafe { aus_c((g.gtk_label_get_text)(schild(g, nb, kind))) };
    r.gib_text(&t);
    Ok(())
}

pub(crate) fn set_closable(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let kind = seite(r, g, nb, 1)?;
    let ziel = ziel(r, 2)?;
    let weg = matches!(&ziel, Ziel::Kennwort(t) if t.is_empty());
    unsafe {
        // Den Kopf neu bauen; der alte geht mit seinem Knopf und dessen Verbindung.
        let text = aus_c((g.gtk_label_get_text)(schild(g, nb, kind)));
        let ct = c_text(r, &text)?;
        let beschriftung = (g.gtk_label_new)(ct.as_ptr());
        if weg {
            (g.g_object_set_data)(kind, SCHLIESSEN.as_ptr(), std::ptr::null_mut());
            (g.gtk_widget_show_all)(beschriftung);
            (g.gtk_notebook_set_tab_label)(nb, kind, beschriftung);
            return Ok(());
        }
        let kiste = (g.gtk_box_new)(0 /* waagerecht */, 4);
        let knopf = (g.gtk_button_new_from_icon_name)(c"window-close-symbolic".as_ptr(), 1 /* MENU */);
        (g.gtk_button_set_relief)(knopf, 2 /* NONE */);
        (g.gtk_widget_set_focus_on_click)(knopf, 0);
        (g.gtk_box_pack_start)(kiste, beschriftung, 1, 1, 0);
        (g.gtk_box_pack_start)(kiste, knopf, 0, 0, 0);
        (g.g_object_set_data)(kiste, SCHILD.as_ptr(), beschriftung);
        (g.g_object_set_data)(kind, SCHLIESSEN.as_ptr(), knopf);
        let v = Box::into_raw(Box::new(Verbindung { signal: "close".into(), ziel, objekt: kind }));
        (g.g_signal_connect_data)(knopf, c"clicked".as_ptr(), geschlossen as *const () as P, v as P,
                                  verbindung_weg as *const () as P, 0);
        (g.gtk_widget_show_all)(kiste);
        (g.gtk_notebook_set_tab_label)(nb, kind, kiste);
    }
    Ok(())
}

/// Wie ein Klick auf den Knopf zum Schliessen (fuer Tests).
pub(crate) fn close_send(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let kind = seite(r, g, nb, 1)?;
    let knopf = unsafe { (g.g_object_get_data)(kind, SCHLIESSEN.as_ptr()) };
    if knopf.is_null() {
        return Err(r.fehler(&format!("die Seite {} hat keinen Knopf zum Schliessen -- erst GTK_NOTEBOOK_SET_CLOSABLE", r.ganz(1)?)));
    }
    unsafe { (g.gtk_button_clicked)(knopf) };
    Ok(())
}

pub(crate) fn get_closing(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    match ZU.with(|z| z.get()) {
        0 => r.gib(&Wert::Nil),
        p => neues(r, g, p as P),
    }
}

pub(crate) fn set_reorderable(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let an = r.schalter(1)?;
    unsafe {
        (g.g_object_set_data)(nb, UMORDNEN.as_ptr(), an as usize as P);
        for i in 0..(g.gtk_notebook_get_n_pages)(nb) {
            (g.gtk_notebook_set_tab_reorderable)(nb, (g.gtk_notebook_get_nth_page)(nb, i), an as GBool);
        }
    }
    Ok(())
}

pub(crate) fn get_reorderable(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let kind = seite(r, g, nb, 1)?;
    r.gib_bool(unsafe { (g.gtk_notebook_get_tab_reorderable)(nb, kind) } != 0);
    Ok(())
}

pub(crate) fn move_page(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let nb = reiterwerk(r)?;
    let kind = seite(r, g, nb, 1)?;
    let wohin = r.ganz(2)?;
    let anzahl = unsafe { (g.gtk_notebook_get_n_pages)(nb) } as i64;
    if !(-1..anzahl).contains(&wohin) {
        return Err(r.fehler(&format!("to {} -- erwartet 0 bis {} (-1 = ans Ende)", wohin, anzahl - 1)));
    }
    unsafe { (g.gtk_notebook_reorder_child)(nb, kind, wohin as c_int) };
    Ok(())
}
