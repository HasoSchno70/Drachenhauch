//! Der Textbereich als Puffer: Schreibmarke, Auswahl, Einfuegen, Ersetzen,
//! Rollen, Auszeichnungen (GtkTextTag) und Rueckgaengig/Wiederholen -- wie
//! im Modul gtk.
//!
//! Stellen zaehlen Zeichen ab 0 -- wie `MID$` und `INSTR` in Drachenhauch,
//! so dass ein Programm im Text sucht und die Fundstelle hier markiert.
//!
//! **Rueckgaengig:** anders als in GTK 3 hat der Puffer in GTK 4 es selbst
//! (`gtk_text_buffer_undo`). Was zwischen "begin-user-action" und
//! "end-user-action" geschieht -- ein Tastendruck, Einfuegen aus der
//! Zwischenablage, GTK4_TEXT_INSERT, GTK4_TEXT_REPLACE --, ist EIN Schritt;
//! Buchstaben, die hintereinander getippt werden, fasst GTK zusammen.
//! Auszeichnungen zeichnet es nicht auf. GTK4_SET_TEXT ist ein neues
//! Dokument und leert den Verlauf (`gtk_text_buffer_set_text` ist in GTK 4
//! selbst unumkehrbar).

use super::*;

/// Textbereich und Puffer am Argument `i`.
pub(crate) fn textbereich(r: &Ruf, i: usize) -> Result<(P, P), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, i)?;
    if art != Art::Textbereich { return Err(falsche_art(r, art, "ist kein Textbereich (GTK4_TEXTAREA)")); }
    Ok((p, unsafe { (g.gtk_text_view_get_buffer)(p) }))
}

pub(crate) fn neuer_iter() -> TextIter { TextIter([0; 256]) }
pub(crate) fn zeiger(i: &mut TextIter) -> P { i as *mut TextIter as P }

pub(crate) unsafe fn stelle_von(g: &Gtk, iter: P) -> i64 { (g.gtk_text_iter_get_offset)(iter) as i64 }

/// Eine Stelle des Programms in den Puffer: 0 .. Zeichenzahl; -1 heisst das
/// Ende (nur wo `ende_erlaubt`).
pub(crate) fn stelle(r: &Ruf, g: &Gtk, puffer: P, i: usize, ende_erlaubt: bool) -> Result<c_int, Fehler> {
    let n = unsafe { (g.gtk_text_buffer_get_char_count)(puffer) } as i64;
    let pos = r.ganz(i)?;
    if pos == -1 && ende_erlaubt { return Ok(n as c_int); }
    if pos < 0 || pos > n {
        return Err(r.fehler(&format!("Stelle {} liegt nicht im Text (0 bis {})", pos, n)));
    }
    Ok(pos as c_int)
}

pub(crate) unsafe fn iter_bei(g: &Gtk, puffer: P, pos: c_int, it: &mut TextIter) {
    (g.gtk_text_buffer_get_iter_at_offset)(puffer, zeiger(it), pos);
}

unsafe fn marke_zeigen(g: &Gtk, ansicht: P, puffer: P) {
    (g.gtk_text_view_scroll_mark_onscreen)(ansicht, (g.gtk_text_buffer_get_insert)(puffer));
}

unsafe fn auswahl(g: &Gtk, puffer: P) -> (i64, i64) {
    let (mut a, mut e) = (neuer_iter(), neuer_iter());
    (g.gtk_text_buffer_get_selection_bounds)(puffer, zeiger(&mut a), zeiger(&mut e));
    let (pa, pe) = (stelle_von(g, zeiger(&mut a)), stelle_von(g, zeiger(&mut e)));
    (pa.min(pe), pa.max(pe))
}

fn tag_suchen(r: &Ruf, g: &Gtk, puffer: P, name: &str) -> Result<P, Fehler> {
    let c = c_text(r, name)?;
    let t = unsafe { (g.gtk_text_tag_table_lookup)((g.gtk_text_buffer_get_tag_table)(puffer), c.as_ptr()) };
    if t.is_null() { return Err(r.fehler(&format!("keine Auszeichnung '{}' -- erst GTK4_TEXT_TAG_SET", name))); }
    Ok(t)
}

// ------------------------------------------------------------ Befehle

pub(crate) fn get_cursor(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    let n = unsafe {
        let mut it = neuer_iter();
        (g.gtk_text_buffer_get_iter_at_mark)(puffer, zeiger(&mut it), (g.gtk_text_buffer_get_insert)(puffer));
        stelle_von(g, zeiger(&mut it))
    };
    r.gib_ganz(n);
    Ok(())
}

pub(crate) fn set_cursor(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let pos = stelle(r, g, puffer, 1, true)?;
    unsafe {
        let mut it = neuer_iter();
        iter_bei(g, puffer, pos, &mut it);
        (g.gtk_text_buffer_place_cursor)(puffer, zeiger(&mut it));
        marke_zeigen(g, ansicht, puffer);
    }
    Ok(())
}

pub(crate) fn selection_start(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    r.gib_ganz(unsafe { auswahl(g, puffer) }.0);
    Ok(())
}

pub(crate) fn selection_end(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    r.gib_ganz(unsafe { auswahl(g, puffer) }.1);
    Ok(())
}

pub(crate) fn select(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let (a, e) = (stelle(r, g, puffer, 1, true)?, stelle(r, g, puffer, 2, true)?);
    unsafe {
        let (mut ia, mut ie) = (neuer_iter(), neuer_iter());
        iter_bei(g, puffer, a, &mut ia);
        iter_bei(g, puffer, e, &mut ie);
        // die Schreibmarke ans Ende, das andere Ende der Auswahl an den Anfang
        (g.gtk_text_buffer_select_range)(puffer, zeiger(&mut ie), zeiger(&mut ia));
        marke_zeigen(g, ansicht, puffer);
    }
    Ok(())
}

pub(crate) fn insert(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let t = r.text(1)?;
    unsafe {
        (g.gtk_text_buffer_begin_user_action)(puffer);
        let (a, e) = auswahl(g, puffer);
        if a != e {
            let (mut ia, mut ie) = (neuer_iter(), neuer_iter());
            iter_bei(g, puffer, a as c_int, &mut ia);
            iter_bei(g, puffer, e as c_int, &mut ie);
            (g.gtk_text_buffer_delete)(puffer, zeiger(&mut ia), zeiger(&mut ie));
        }
        let mut it = neuer_iter();
        (g.gtk_text_buffer_get_iter_at_mark)(puffer, zeiger(&mut it), (g.gtk_text_buffer_get_insert)(puffer));
        if !t.is_empty() {
            (g.gtk_text_buffer_insert)(puffer, zeiger(&mut it), t.as_ptr() as *const c_char, t.len() as c_int);
        }
        (g.gtk_text_buffer_end_user_action)(puffer);
        marke_zeigen(g, ansicht, puffer);
    }
    Ok(())
}

pub(crate) fn replace(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    let (a, e) = (stelle(r, g, puffer, 1, true)?, stelle(r, g, puffer, 2, true)?);
    if e < a { return Err(r.fehler(&format!("das Ende {} liegt vor dem Anfang {}", e, a))); }
    let t = r.text(3)?;
    unsafe {
        (g.gtk_text_buffer_begin_user_action)(puffer);
        let (mut ia, mut ie) = (neuer_iter(), neuer_iter());
        if a != e {
            iter_bei(g, puffer, a, &mut ia);
            iter_bei(g, puffer, e, &mut ie);
            (g.gtk_text_buffer_delete)(puffer, zeiger(&mut ia), zeiger(&mut ie));
        }
        if !t.is_empty() {
            iter_bei(g, puffer, a, &mut ia);
            (g.gtk_text_buffer_insert)(puffer, zeiger(&mut ia), t.as_ptr() as *const c_char, t.len() as c_int);
        }
        (g.gtk_text_buffer_end_user_action)(puffer);
    }
    Ok(())
}

pub(crate) fn scroll_to(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let pos = stelle(r, g, puffer, 1, true)?;
    let ausrichtung = if r.anzahl() > 2 { r.zahl(2)? } else { -1.0 };
    unsafe {
        let mut it = neuer_iter();
        iter_bei(g, puffer, pos, &mut it);
        // GTK rollt erst, wenn die Zeilen vermessen sind, und nimmt sich dafuer
        // eine eigene Marke -- diese darf gleich wieder weg.
        let marke = (g.gtk_text_buffer_create_mark)(puffer, std::ptr::null(), zeiger(&mut it), 1);
        if ausrichtung < 0.0 {
            (g.gtk_text_view_scroll_to_mark)(ansicht, marke, 0.0, 0, 0.0, 0.0);
        } else {
            (g.gtk_text_view_scroll_to_mark)(ansicht, marke, 0.0, 1, 0.0, ausrichtung.clamp(0.0, 1.0));
        }
        (g.gtk_text_buffer_delete_mark)(puffer, marke);
    }
    Ok(())
}

pub(crate) fn tag_set(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    let name = r.text(1)?;
    let eigenschaft = r.text(2)?;
    if name.is_empty() { return Err(r.fehler("eine Auszeichnung braucht einen Namen")); }
    let c = c_text(r, name)?;
    let tag = unsafe {
        let tafel = (g.gtk_text_buffer_get_tag_table)(puffer);
        let mut t = (g.gtk_text_tag_table_lookup)(tafel, c.as_ptr());
        if t.is_null() {
            t = (g.gtk_text_tag_new)(c.as_ptr());
            (g.gtk_text_tag_table_add)(tafel, t);
            (g.g_object_unref)(t);         // die Tafel haelt ihn
        }
        t
    };
    objekt_setzen(r, g, tag, eigenschaft, 3)
}

pub(crate) fn tag_apply(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    let tag = tag_suchen(r, g, puffer, r.text(1)?)?;
    let (a, e) = (stelle(r, g, puffer, 2, true)?, stelle(r, g, puffer, 3, true)?);
    unsafe {
        let (mut ia, mut ie) = (neuer_iter(), neuer_iter());
        iter_bei(g, puffer, a, &mut ia);
        iter_bei(g, puffer, e, &mut ie);
        (g.gtk_text_buffer_apply_tag)(puffer, tag, zeiger(&mut ia), zeiger(&mut ie));
    }
    Ok(())
}

pub(crate) fn tag_remove(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    let name = if r.anzahl() > 1 { r.text(1)? } else { "" };
    let a = if r.anzahl() > 2 { stelle(r, g, puffer, 2, true)? } else { 0 };
    let e = if r.anzahl() > 3 { stelle(r, g, puffer, 3, true)? } else { unsafe { (g.gtk_text_buffer_get_char_count)(puffer) } };
    let tag = if name.is_empty() { std::ptr::null_mut() } else { tag_suchen(r, g, puffer, name)? };
    unsafe {
        let (mut ia, mut ie) = (neuer_iter(), neuer_iter());
        iter_bei(g, puffer, a, &mut ia);
        iter_bei(g, puffer, e, &mut ie);
        if tag.is_null() {
            (g.gtk_text_buffer_remove_all_tags)(puffer, zeiger(&mut ia), zeiger(&mut ie));
        } else {
            (g.gtk_text_buffer_remove_tag)(puffer, tag, zeiger(&mut ia), zeiger(&mut ie));
        }
    }
    Ok(())
}

pub(crate) fn has_tag(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    let tag = tag_suchen(r, g, puffer, r.text(1)?)?;
    let pos = stelle(r, g, puffer, 2, true)?;
    let ja = unsafe {
        let mut it = neuer_iter();
        iter_bei(g, puffer, pos, &mut it);
        (g.gtk_text_iter_has_tag)(zeiger(&mut it), tag) != 0
    };
    r.gib_bool(ja);
    Ok(())
}

fn zurueck_oder_vor(r: &mut Ruf, rueckwaerts: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let ja = unsafe {
        let kann = if rueckwaerts { (g.gtk_text_buffer_get_can_undo)(puffer) } else { (g.gtk_text_buffer_get_can_redo)(puffer) } != 0;
        if kann {
            if rueckwaerts { (g.gtk_text_buffer_undo)(puffer) } else { (g.gtk_text_buffer_redo)(puffer) }
            marke_zeigen(g, ansicht, puffer);
        }
        kann
    };
    r.gib_bool(ja);
    Ok(())
}

pub(crate) fn undo(r: &mut Ruf) -> Result<(), Fehler> { zurueck_oder_vor(r, true) }
pub(crate) fn redo(r: &mut Ruf) -> Result<(), Fehler> { zurueck_oder_vor(r, false) }

pub(crate) fn can_undo(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    r.gib_bool(unsafe { (g.gtk_text_buffer_get_can_undo)(puffer) } != 0);
    Ok(())
}

pub(crate) fn can_redo(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    r.gib_bool(unsafe { (g.gtk_text_buffer_get_can_redo)(puffer) } != 0);
    Ok(())
}

/// Den Verlauf leeren: eine leere unumkehrbare Aktion.
pub(crate) fn undo_clear(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (_, puffer) = textbereich(r, 0)?;
    unsafe {
        (g.gtk_text_buffer_begin_irreversible_action)(puffer);
        (g.gtk_text_buffer_end_irreversible_action)(puffer);
    }
    Ok(())
}

// ------------------------------------------------------------ Rechtsklick

/// Der Punkt aus den Argumenten 1 und 2 (im Textbereich), ohne sie der des
/// laufenden Mausereignisses.
pub(crate) fn punkt(r: &Ruf) -> Result<Option<(c_int, c_int)>, Fehler> {
    let x = if r.anzahl() > 1 { r.ganz(1)? } else { -1 };
    let y = if r.anzahl() > 2 { r.ganz(2)? } else { -1 };
    Ok(if x == -1 && y == -1 {
        crate::zeichnen::ereignis_stelle().map(|(x, y)| (x as c_int, y as c_int))
    } else {
        Some((x.clamp(-1, 100_000) as c_int, y.clamp(-1, 100_000) as c_int))
    })
}

/// Das Zeichen unter einem Punkt, -1 wenn dort keins steht (hinter dem Ende
/// einer Zeile, unter dem Text, am Rand).
pub(crate) fn pos_at(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, _) = textbereich(r, 0)?;
    let n = match punkt(r)? {
        None => -1,
        Some((x, y)) => unsafe {
            let (mut bx, mut by) = (0, 0);
            (g.gtk_text_view_window_to_buffer_coords)(ansicht, 1 /* GTK_TEXT_WINDOW_WIDGET */, x, y, &mut bx, &mut by);
            let mut it = neuer_iter();
            if (g.gtk_text_view_get_iter_at_location)(ansicht, zeiger(&mut it), bx, by) != 0 { stelle_von(g, zeiger(&mut it)) } else { -1 }
        },
    };
    r.gib_ganz(n);
    Ok(())
}

/// Das Zusatzmenue des Textbereichs: GTK 4 haengt es an sein eingebautes
/// Rechtsklick-Menue (in GTK 3 baute das Programm dort in "populate-popup"
/// mit). Es gilt jederzeit; ein zweiter Ruf liefert dasselbe.
pub(crate) fn get_menu(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, _) = textbereich(r, 0)?;
    unsafe {
        let da = (g.g_object_get_data)(ansicht, c"dh-zusatzmenue".as_ptr());
        if !da.is_null() { return neues(r, g, da); }
        let (gruppe, kuerzel) = crate::kontext::widget_gruppe(g, ansicht);
        let m = menue_neu(g, gruppe, kuerzel);
        (g.gtk_text_view_set_extra_menu)(ansicht, m);
        // der Textbereich haelt das Menue; das Handle eine eigene Referenz
        (g.g_object_set_data_full)(ansicht, c"dh-zusatzmenue".as_ptr(), m, (g.g_object_unref) as *const () as P);
        neues(r, g, m)
    }
}
