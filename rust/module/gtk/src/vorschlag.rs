//! Eine Klappliste, in die man auch schreiben kann (`GTK_DROPDOWN_ENTRY`),
//! und Vorschlaege beim Tippen (`GTK_ENTRY_COMPLETION`) mit der Frage, was
//! gerade vorgeschlagen wird (`GTK_ENTRY_SUGGESTIONS`).
//!
//! Welche Eintraege zum Getippten passen, entscheidet EINE Funktion
//! (`passt`): GTK fragt sie fuer die Liste unter dem Feld, das Programm
//! ueber GTK_ENTRY_SUGGESTIONS -- sonst liefen die beiden auseinander.
//! Verglichen wird wie in GTK ohne Gross/klein und mit gleichgemachten
//! Zeichen (`g_utf8_normalize` + `g_utf8_casefold`).

use super::*;

/// `GtkTreeIter`
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ZeilenIter { pub(crate) stamp: c_int, pub(crate) d: [P; 3] }

impl ZeilenIter {
    pub(crate) fn neu() -> ZeilenIter { ZeilenIter { stamp: 0, d: [std::ptr::null_mut(); 3] } }
}

const UEBERALL: &std::ffi::CStr = c"dh-ueberall";

pub(crate) fn dropdown_entry(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let texte = texte_aus(r, 0, "items")?;
    let anfang = c_text(r, if r.anzahl() > 1 { r.text(1)? } else { "" })?;
    let p = unsafe { (g.gtk_combo_box_text_new_with_entry)() };
    if !p.is_null() {
        unsafe {
            for t in &texte { (g.gtk_combo_box_text_append_text)(p, t.as_ptr()) }
            (g.gtk_entry_set_text)((g.gtk_bin_get_child)(p), anfang.as_ptr());
        }
    }
    neues(r, g, p)
}

/// Die Texte eines Feldes am Argument `i`.
pub(crate) fn texte_aus(r: &Ruf, i: usize, name: &str) -> Result<Vec<CString>, Fehler> {
    let mut texte = Vec::new();
    for (n, e) in r.feld(i)?.iter().enumerate() {
        match e {
            Wert::Text(t) => texte.push(c_text(r, t)?),
            _ => return Err(r.fehler(&format!("{}: Eintrag {} ist kein Text", name, n))),
        }
    }
    Ok(texte)
}

/// Hat die Klappliste ein Feld zum Schreiben? Dann dieses.
pub(crate) fn feld_der_klappliste(g: &Gtk, p: P) -> Option<P> {
    unsafe { ((g.gtk_combo_box_get_has_entry)(p) != 0).then(|| (g.gtk_bin_get_child)(p)) }
}

/// Das Eingabefeld am Argument 0: ein Feld oder eine Klappliste mit Eingabe.
fn eingabefeld(r: &Ruf, g: &Gtk) -> Result<P, Fehler> {
    let (p, art) = widget(r, 0)?;
    match art {
        Art::Feld => Ok(p),
        Art::Klappliste => feld_der_klappliste(g, p)
            .ok_or_else(|| falsche_art(r, art, "hat kein Eingabefeld (GTK_ENTRY, GTK_DROPDOWN_ENTRY)")),
        andere => Err(falsche_art(r, andere, "hat kein Eingabefeld (GTK_ENTRY, GTK_DROPDOWN_ENTRY)")),
    }
}

/// Ein Text so, wie GTK ihn vergleicht.
unsafe fn gefaltet(g: &Gtk, t: *const c_char) -> String {
    if t.is_null() { return String::new(); }
    let n = (g.g_utf8_normalize)(t, -1, 2 /* G_NORMALIZE_ALL */);
    if n.is_null() { return String::new(); }
    let f = (g.g_utf8_casefold)(n, -1);
    (g.g_free)(n as P);
    aus_c_frei(g, f)
}

/// Der Text der Zeile `iter` in Spalte 0 des Modells.
unsafe fn zeilentext(g: &Gtk, modell: P, iter: P) -> Option<CString> {
    let mut v = GValue { typ: 0, daten: [0; 2] };
    let pv = &mut v as *mut GValue as P;
    (g.gtk_tree_model_get_value)(modell, iter, 0, pv);
    let s = (g.g_value_get_string)(pv);
    let t = (!s.is_null()).then(|| CStr::from_ptr(s).to_owned());
    (g.g_value_unset)(pv);
    t
}

/// Passt der Eintrag zum Getippten (beides schon gefaltet)?
fn passt(eintrag: &str, getippt: &str, ueberall: bool) -> bool {
    if ueberall { eintrag.contains(getippt) } else { eintrag.starts_with(getippt) }
}

/// Die Vergleichsfunktion fuer GTK; `key` ist schon gefaltet.
unsafe extern "C" fn vergleichen(c: P, key: *const c_char, iter: P, _d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    let ueberall = !(g.g_object_get_data)(c, UEBERALL.as_ptr()).is_null();
    let Some(t) = zeilentext(g, (g.gtk_entry_completion_get_model)(c), iter) else { return 0 };
    passt(&gefaltet(g, t.as_ptr()), &aus_c(key), ueberall) as GBool
}

pub(crate) fn completion(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let texte = texte_aus(r, 1, "items")?;
    let ueberall = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let feld = eingabefeld(r, g)?;
    unsafe {
        if texte.is_empty() {
            (g.gtk_entry_set_completion)(feld, std::ptr::null_mut());
            return Ok(());
        }
        let mut typ = T_STRING;
        let modell = (g.gtk_list_store_newv)(1, &mut typ);
        for t in &texte {
            let mut it = ZeilenIter::neu();
            let pit = &mut it as *mut ZeilenIter as P;
            (g.gtk_list_store_append)(modell, pit);
            let mut v = GValue { typ: 0, daten: [0; 2] };
            let pv = &mut v as *mut GValue as P;
            (g.g_value_init)(pv, T_STRING);
            (g.g_value_set_string)(pv, t.as_ptr());
            (g.gtk_list_store_set_value)(modell, pit, 0, pv);
            (g.g_value_unset)(pv);
        }
        let c = (g.gtk_entry_completion_new)();
        (g.gtk_entry_completion_set_model)(c, modell);
        (g.g_object_unref)(modell);
        (g.gtk_entry_completion_set_text_column)(c, 0);
        (g.g_object_set_data)(c, UEBERALL.as_ptr(), ueberall as usize as P);
        (g.gtk_entry_completion_set_match_func)(c, vergleichen as *const () as P, std::ptr::null_mut(), std::ptr::null_mut());
        (g.gtk_entry_set_completion)(feld, c);
        (g.g_object_unref)(c);
    }
    Ok(())
}

pub(crate) fn suggestions(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let feld = eingabefeld(r, g)?;
    let mut raus = Vec::new();
    unsafe {
        let c = (g.gtk_entry_get_completion)(feld);
        if !c.is_null() {
            let getippt = gefaltet(g, (g.gtk_entry_get_text)(feld));
            let ueberall = !(g.g_object_get_data)(c, UEBERALL.as_ptr()).is_null();
            let modell = (g.gtk_entry_completion_get_model)(c);
            let mut it = ZeilenIter::neu();
            let pit = &mut it as *mut ZeilenIter as P;
            // Ohne Getipptes schlaegt GTK nichts vor (die Liste geht erst
            // mit dem ersten Zeichen auf).
            let mut weiter = !getippt.is_empty() && (g.gtk_tree_model_get_iter_first)(modell, pit) != 0;
            while weiter {
                if let Some(t) = zeilentext(g, modell, pit) {
                    if passt(&gefaltet(g, t.as_ptr()), &getippt, ueberall) {
                        raus.push(Wert::Text(t.to_string_lossy().into_owned()));
                    }
                }
                weiter = (g.gtk_tree_model_iter_next)(modell, pit) != 0;
            }
        }
    }
    r.gib_feld(typ::STRING, &raus)
}

#[cfg(test)]
mod tests {
    use super::passt;

    #[test]
    fn anfang_oder_ueberall() {
        assert!(passt("heidelberg", "hei", false));
        assert!(!passt("heidelberg", "berg", false));
        assert!(passt("heidelberg", "berg", true));
        assert!(passt("x", "", false));
    }
}
