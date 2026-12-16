//! Werkzeugleiste (GtkToolbar) und Statusleiste (GtkStatusbar).
//!
//! In eine Werkzeugleiste gehoeren nur GtkToolItems: GTK_TOOLBAR_ADD legt
//! einen Knopf mit Sinnbild (oder mit "-" einen Trenner) an, GTK_ADD packt
//! jedes andere Widget (Eingabefeld, Klappliste ...) in ein ToolItem.
//!
//! Die Statusleiste zeigt die oberste Meldung eines Stapels: GTK_SET_TEXT
//! ersetzt den ganzen Stapel, GTK_STATUSBAR_PUSH legt eine voruebergehende
//! Meldung darueber (etwa waehrend des Speicherns), GTK_STATUSBAR_POP nimmt
//! sie wieder weg.

use super::*;

pub(crate) fn ist_werkzeugleiste(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_toolbar_get_type)()) } }
pub(crate) fn ist_werkzeugknopf(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_tool_button_get_type)()) } }
pub(crate) fn ist_statusleiste(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, (g.gtk_statusbar_get_type)()) } }

/// Der eine Zusammenhang, unter dem das Modul Meldungen ablegt.
const ZUSAMMENHANG: &CStr = c"dh";

pub(crate) fn toolbar(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_toolbar_new)() };
    neues(r, g, p)
}

fn leiste(r: &Ruf) -> Result<P, Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if !ist_werkzeugleiste(g, p) { return Err(falsche_art(r, art, "ist keine Werkzeugleiste (GTK_TOOLBAR)")); }
    Ok(p)
}

/// Text ohne den Unterstrich der Kurztaste, fuer den Tooltip.
fn ohne_kurztaste(t: &str) -> String {
    let mut s = String::new();
    let mut z = t.chars().peekable();
    while let Some(c) = z.next() {
        if c == '_' {
            if z.peek() == Some(&'_') { s.push('_'); z.next(); }
        } else { s.push(c) }
    }
    s
}

pub(crate) fn toolbar_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let l = leiste(r)?;
    let text = r.text(1)?;
    let sinnbild = if r.anzahl() > 2 { r.text(2)? } else { "" };
    let ziel = if r.anzahl() > 3 { Some(ziel(r, 3)?) } else { None };
    let platz = if r.anzahl() > 4 { r.ganz(4)? } else { -1 };
    if !(-1..=10_000).contains(&platz) {
        return Err(r.fehler(&format!("position muss zwischen -1 (ans Ende) und 10000 liegen, nicht {}", platz)));
    }
    let punkt = unsafe {
        if text == "-" {
            if !sinnbild.is_empty() || ziel.as_ref().is_some_and(|z| !matches!(z, Ziel::Kennwort(t) if t.is_empty())) {
                return Err(r.fehler("ein Trenner hat kein Sinnbild und kein tag -- GTK_TOOLBAR_ADD(toolbar, \"-\")"));
            }
            (g.gtk_separator_tool_item_new)()
        } else {
            let t = c_text(r, text)?;
            let s = c_text(r, sinnbild)?;
            let p = (g.gtk_tool_button_new)(std::ptr::null_mut(), t.as_ptr());
            (g.gtk_tool_button_set_use_underline)(p, 1);
            if !sinnbild.is_empty() { (g.gtk_tool_button_set_icon_name)(p, s.as_ptr()) }
            let tip = c_text(r, &ohne_kurztaste(text))?;
            // am ToolItem selbst (nicht an seinem Knopf): GTK_GET_PROPERTY$ sieht ihn
            (g.gtk_widget_set_tooltip_text)(p, tip.as_ptr());
            p
        }
    };
    if text != "-" {
        if let Some(z) = ziel {
            if !matches!(&z, Ziel::Kennwort(t) if t.is_empty()) { verbinden(r, g, punkt, "clicked", z)?; }
        }
    }
    unsafe {
        (g.gtk_widget_show_all)(punkt);
        (g.gtk_toolbar_insert)(l, punkt, platz as c_int);
    }
    neues(r, g, punkt)
}

/// GTK_ADD(toolbar, widget): ein ToolItem kommt so hinein, alles andere
/// in eines verpackt.
pub(crate) unsafe fn hinein(g: &Gtk, l: P, kind: P, dehnen: bool) {
    let punkt = if ist(g, kind, (g.gtk_tool_item_get_type)()) { kind } else {
        let p = (g.gtk_tool_item_new)();
        (g.gtk_container_add)(p, kind);
        (g.gtk_widget_show_all)(p);
        p
    };
    (g.gtk_tool_item_set_expand)(punkt, dehnen as GBool);
    (g.gtk_toolbar_insert)(l, punkt, -1);
}

pub(crate) fn toolbar_count(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let l = leiste(r)?;
    r.gib_ganz(unsafe { (g.gtk_toolbar_get_n_items)(l) } as i64);
    Ok(())
}

/// Wo ein Teil steht -- ein mit GTK_ADD hineingelegtes Widget ueber sein ToolItem.
pub(crate) fn toolbar_index(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let l = leiste(r)?;
    let (mut t, _) = widget(r, 1)?;
    let i = unsafe {
        if !ist(g, t, (g.gtk_tool_item_get_type)()) { t = (g.gtk_widget_get_parent)(t) }
        if t.is_null() || (g.gtk_widget_get_parent)(t) != l { -1 } else { (g.gtk_toolbar_get_item_index)(l, t) as i64 }
    };
    r.gib_ganz(i);
    Ok(())
}

/// Der Knopf in einem Werkzeugknopf (fuer GTK_BUTTON_CLICK).
pub(crate) unsafe fn knopf_darin(g: &Gtk, p: P) -> P { (g.gtk_bin_get_child)(p) }

// ------------------------------------------------------------ Statusleiste

pub(crate) fn statusbar(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_statusbar_new)() };
    neues(r, g, p)
}

fn statusleiste(r: &Ruf) -> Result<P, Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if !ist_statusleiste(g, p) { return Err(falsche_art(r, art, "ist keine Statusleiste (GTK_STATUSBAR)")); }
    Ok(p)
}

unsafe fn zusammenhang(g: &Gtk, p: P) -> c_uint { (g.gtk_statusbar_get_context_id)(p, ZUSAMMENHANG.as_ptr()) }

/// GTK_SET_TEXT: der ganze Stapel wird diese eine Meldung.
pub(crate) unsafe fn text_setzen(g: &Gtk, p: P, t: &CStr) {
    let z = zusammenhang(g, p);
    (g.gtk_statusbar_remove_all)(p, z);
    (g.gtk_statusbar_push)(p, z, t.as_ptr());
}

/// Was die Leiste gerade zeigt.
pub(crate) unsafe fn text_lesen(g: &Gtk, p: P) -> String {
    let bereich = (g.gtk_statusbar_get_message_area)(p);
    let liste = (g.gtk_container_get_children)(bereich);
    let mut t = String::new();
    let mut l = liste;
    // GList { data, next, prev }
    while !l.is_null() {
        let k = *(l as *const P);
        if ist(g, k, typen().label) { t = aus_c((g.gtk_label_get_text)(k)); break; }
        l = *((l as *const P).add(1));
    }
    if !liste.is_null() { (g.g_list_free)(liste) }
    t
}

pub(crate) fn statusbar_push(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = statusleiste(r)?;
    let t = c_text(r, r.text(1)?)?;
    unsafe { (g.gtk_statusbar_push)(p, zusammenhang(g, p), t.as_ptr()) };
    Ok(())
}

pub(crate) fn statusbar_pop(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = statusleiste(r)?;
    unsafe { (g.gtk_statusbar_pop)(p, zusammenhang(g, p)) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::ohne_kurztaste;

    #[test]
    fn tooltip_ohne_unterstrich() {
        assert_eq!(ohne_kurztaste("_Speichern"), "Speichern");
        assert_eq!(ohne_kurztaste("a__b"), "a_b");
    }
}
