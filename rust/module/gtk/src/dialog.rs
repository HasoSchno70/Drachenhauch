//! Eigene Dialogfenster (`GTK_DIALOG`, `GTK_DIALOG_RUN`) und der
//! Eingabedialog (`GTK_INPUT$`).
//!
//! Ein Dialog ist modal ueber seinem Fenster. Seine Knoepfe antworten mit
//! ihrer Stelle ab 0; Schliessen und ESC antworten -1. `GTK_DIALOG_RUN`
//! zeigt ihn, wartet (GTK laeuft weiter, Signale kommen) und verbirgt ihn
//! wieder -- er laesst sich ein zweites Mal zeigen, bis GTK_FREE. Die
//! laufenden Dialoge stehen in `LAUFEN` (innerster hinten): fuer
//! `GTK_DIALOG_RUNNING`, auch fuer den Eingabedialog, der kein Handle hat.

use super::*;

const KNOEPFE: &std::ffi::CStr = c"dh-knoepfe";
const ANTWORTEN: &std::ffi::CStr = c"dh-antworten";

/// Die Antworten der Wahldialoge von GTK (Farbe, Schrift): Abbrechen, OK.
pub(crate) static WAHL: [c_int; 2] = [-6 /* CANCEL */, -5 /* OK */];

/// Ein Dialog von GTK selbst antwortet nicht mit 0, 1 ...: welche Antwort
/// welcher Knopf ist, steht hier (die Tafel lebt so lange wie das Modul).
pub(crate) unsafe fn antworten_festlegen(g: &Gtk, d: P, antworten: &'static [c_int]) {
    (g.g_object_set_data)(d, ANTWORTEN.as_ptr(), antworten as *const [c_int] as *const c_int as P);
    (g.g_object_set_data)(d, KNOEPFE.as_ptr(), antworten.len() as P);
}

unsafe fn antworten(g: &Gtk, d: P) -> Option<&'static [c_int]> {
    let a = (g.g_object_get_data)(d, ANTWORTEN.as_ptr()) as *const c_int;
    if a.is_null() { return None; }
    let n = (g.g_object_get_data)(d, KNOEPFE.as_ptr()) as usize;
    Some(std::slice::from_raw_parts(a, n))
}

thread_local! {
    static LAUFEN: RefCell<Vec<P>> = const { RefCell::new(Vec::new()) };
}

/// Ein Dialog ueber `eltern`, mit den Knoepfen `knoepfe`; Enter drueckt den
/// letzten.
unsafe fn anlegen(g: &Gtk, eltern: P, titel: &CStr, knoepfe: &[CString]) -> P {
    let d = (g.gtk_dialog_new)();
    if d.is_null() { return d; }
    (g.gtk_window_set_title)(d, titel.as_ptr());
    (g.gtk_window_set_transient_for)(d, eltern);
    (g.gtk_window_set_modal)(d, 1);
    (g.gtk_window_set_destroy_with_parent)(d, 1);
    let inhalt = (g.gtk_dialog_get_content_area)(d);
    (g.gtk_container_set_border_width)(inhalt, 10);
    (g.gtk_box_set_spacing)(inhalt, 6);
    for (i, k) in knoepfe.iter().enumerate() { (g.gtk_dialog_add_button)(d, k.as_ptr(), i as c_int); }
    if !knoepfe.is_empty() { (g.gtk_dialog_set_default_response)(d, knoepfe.len() as c_int - 1) }
    (g.g_object_set_data)(d, KNOEPFE.as_ptr(), knoepfe.len() as P);
    d
}

/// Zeigen, warten, verbergen; die Antwort -1 fuer alles ohne Knopf.
pub(crate) unsafe fn laufen(g: &Gtk, d: P) -> i64 {
    (g.gtk_widget_show_all)(d);
    LAUFEN.with(|l| l.borrow_mut().push(d));
    let a = (g.gtk_dialog_run)(d);
    LAUFEN.with(|l| { let mut l = l.borrow_mut(); if let Some(i) = l.iter().rposition(|&x| x == d) { l.remove(i); } });
    (g.gtk_widget_hide)(d);
    if let Some(t) = antworten(g, d) { return t.iter().position(|&x| x == a).map_or(-1, |i| i as i64); }
    if a >= 0 { a as i64 } else { -1 }
}

fn ist_dialog(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, typen().dialog) } }

/// Ins Inhaltsfeld eines Dialogs (aus GTK_ADD). Ein Eingabefeld drueckt mit
/// Enter den letzten Knopf.
pub(crate) unsafe fn hinein(g: &Gtk, d: P, kind: P, dehnen: bool) {
    let inhalt = (g.gtk_dialog_get_content_area)(d);
    (g.gtk_box_pack_start)(inhalt, kind, dehnen as GBool, 1, 0);
    if ist(g, kind, typen().entry) { (g.gtk_entry_set_activates_default)(kind, 1) }
}

pub(crate) fn dialog(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let titel = c_text(r, r.text(1)?)?;
    let knoepfe = vorschlag::texte_aus(r, 2, "buttons")?;
    let (b, h) = (r.ganz_oder(3, -1)?, r.ganz_oder(4, -1)?);
    let (eltern, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK_WINDOW)")); }
    let d = unsafe { anlegen(g, eltern, &titel, &knoepfe) };
    if !d.is_null() && (b > 0 || h > 0) {
        unsafe { (g.gtk_window_set_default_size)(d, b.clamp(-1, 16384) as c_int, h.clamp(-1, 16384) as c_int) }
    }
    neues(r, g, d)
}

fn ein_dialog(r: &Ruf, g: &Gtk) -> Result<P, Fehler> {
    let (d, art) = widget(r, 0)?;
    if !ist_dialog(g, d) { return Err(falsche_art(r, art, "ist kein Dialog (GTK_DIALOG)")); }
    Ok(d)
}

pub(crate) fn run(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let d = ein_dialog(r, g)?;
    if LAUFEN.with(|l| l.borrow().contains(&d)) { return Err(r.fehler("der Dialog laeuft schon")); }
    let a = unsafe { laufen(g, d) };
    r.gib_ganz(a);
    Ok(())
}

pub(crate) fn respond(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let i = r.ganz(1)?;
    let d = ein_dialog(r, g)?;
    let n = unsafe { (g.g_object_get_data)(d, KNOEPFE.as_ptr()) } as i64;
    if !(-1..n).contains(&i) {
        return Err(r.fehler(&format!("index {} -- erwartet -1 (wie Schliessen) oder einen Knopf von 0 bis {}", i, n - 1)));
    }
    // -1 als DELETE_EVENT, damit GTK_DIALOG_RUN dasselbe liefert wie beim Schliessen
    unsafe {
        let antwort = match antworten(g, d) {
            Some(t) if i >= 0 => t[i as usize],
            _ if i < 0 => -4,
            _ => i as c_int,
        };
        (g.gtk_dialog_response)(d, antwort)
    };
    Ok(())
}

pub(crate) fn running(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    match LAUFEN.with(|l| l.borrow().last().copied()) {
        Some(d) => neues(r, g, d),
        None => r.gib(&Wert::Nil),
    }
}

/// Ein Text aus der Uebersetzung von GTK selbst ("_Cancel" -> "_Abbrechen").
unsafe fn gtk_wort(g: &Gtk, wort: &CStr) -> CString {
    let t = (g.g_dgettext)(c"gtk30".as_ptr(), wort.as_ptr());
    if t.is_null() { wort.to_owned() } else { CStr::from_ptr(t).to_owned() }
}

pub(crate) fn input(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let frage = c_text(r, r.text(1)?)?;
    let vorgabe = c_text(r, if r.anzahl() > 2 { r.text(2)? } else { "" })?;
    let titel = c_text(r, if r.anzahl() > 3 { r.text(3)? } else { "" })?;
    let (eltern, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK_WINDOW)")); }
    let antwort = unsafe {
        let knoepfe = [gtk_wort(g, c"_Cancel"), gtk_wort(g, c"_OK")];
        let d = anlegen(g, eltern, &titel, &knoepfe);
        if d.is_null() { return Err(r.fehler("GTK hat den Dialog nicht angelegt")); }
        let schild = (g.gtk_label_new)(frage.as_ptr());
        (g.gtk_label_set_xalign)(schild, 0.0);
        let feld = (g.gtk_entry_new)();
        (g.gtk_entry_set_text)(feld, vorgabe.as_ptr());
        hinein(g, d, schild, false);
        hinein(g, d, feld, false);
        // Der Dialog gehoert dem Modul allein: eine Referenz, die es zuletzt
        // selbst abgibt (gtk_widget_destroy).
        (g.g_object_ref_sink)(d);
        let a = laufen(g, d);
        let t = if a == 1 { aus_c((g.gtk_entry_get_text)(feld)) } else { String::new() };
        (g.gtk_widget_destroy)(d);
        (g.g_object_unref)(d);
        t
    };
    r.gib_text(&antwort);
    Ok(())
}
