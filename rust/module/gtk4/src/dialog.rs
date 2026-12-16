//! Eigene Dialogfenster (`GTK4_DIALOG`, `GTK4_DIALOG_RUN`) und der
//! Eingabedialog (`GTK4_INPUT$`), wie im Modul gtk.
//!
//! Ein Dialog ist modal ueber seinem Fenster. Seine Knoepfe antworten mit
//! ihrer Stelle ab 0; Schliessen und ESC antworten -1. GTK 4 hat kein
//! `gtk_dialog_run` mehr: `GTK4_DIALOG_RUN` zeigt den Dialog und dreht
//! selbst die Schleife von GLib, bis "response" kommt (Signale laufen
//! weiter), dann verbirgt es ihn -- er laesst sich ein zweites Mal zeigen,
//! bis GTK4_FREE. Die laufenden Dialoge stehen in `LAUFEN` (innerster
//! hinten): fuer `GTK4_DIALOG_RUNNING`, auch fuer den Eingabedialog, der
//! kein Handle hat.
//!
//! `GtkDialog` ist seit GTK 4.10 abgekuendigt, aber da (wie GtkTreeView).

use super::*;

const KNOEPFE: &CStr = c"dh-knoepfe";
const ANTWORTEN: &CStr = c"dh-antworten";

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
    /// Die Antwort je laufendem Dialog, sobald sie da ist.
    static ANTWORT: RefCell<HashMap<usize, c_int>> = RefCell::new(HashMap::new());
}

unsafe extern "C" fn geantwortet(d: P, antwort: c_int, _daten: P) {
    ANTWORT.with(|a| { a.borrow_mut().entry(d as usize).or_insert(antwort); });
}

/// Weggeraeumt, waehrend er laeuft (GTK4_FREE): GTK 4 meldet "destroy" erst
/// mit der letzten Referenz -- das Warten haelt aber eine. "unrealize"
/// kommt sofort; ausserhalb des Laufs zaehlt es nicht.
unsafe extern "C" fn weggeraeumt(d: P, _daten: P) {
    if !LAUFEN.with(|l| l.borrow().contains(&d)) { return; }
    // -4 wie GTK_RESPONSE_DELETE_EVENT: das Warten endet.
    ANTWORT.with(|a| { a.borrow_mut().entry(d as usize).or_insert(-4); });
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
    // Der Rand und Abstand, den der Dialog im Modul gtk hat.
    let inhalt = (g.gtk_dialog_get_content_area)(d);
    for f in [g.gtk_widget_set_margin_start, g.gtk_widget_set_margin_end, g.gtk_widget_set_margin_top, g.gtk_widget_set_margin_bottom] { f(inhalt, 10) }
    (g.gtk_box_set_spacing)(inhalt, 6);
    for (i, k) in knoepfe.iter().enumerate() { (g.gtk_dialog_add_button)(d, k.as_ptr(), i as c_int); }
    if !knoepfe.is_empty() { (g.gtk_dialog_set_default_response)(d, knoepfe.len() as c_int - 1) }
    (g.g_object_set_data)(d, KNOEPFE.as_ptr(), knoepfe.len() as P);
    beobachten(g, d);
    d
}

/// Auf die Antwort des Dialogs `d` hoeren (fuer `laufen`).
pub(crate) unsafe fn beobachten(g: &Gtk, d: P) {
    (g.g_signal_connect_data)(d, c"response".as_ptr(), geantwortet as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
    (g.g_signal_connect_data)(d, c"unrealize".as_ptr(), weggeraeumt as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
    // Das Kreuz antwortet -1 und verbirgt ihn nur (ohne das zerstoerte
    // GTK 4 ihn, er liesse sich nicht wieder zeigen).
    (g.gtk_window_set_hide_on_close)(d, 1);
}

/// Zeigen, warten, verbergen; die Antwort -1 fuer alles ohne Knopf.
pub(crate) unsafe fn laufen(g: &Gtk, d: P) -> i64 {
    ANTWORT.with(|a| a.borrow_mut().remove(&(d as usize)));
    (g.gtk_window_present)(d);
    LAUFEN.with(|l| l.borrow_mut().push(d));
    // Eine eigene Referenz: ein GTK4_FREE mitten im Warten nimmt den Zeiger nicht weg.
    (g.g_object_ref)(d);
    let a = loop {
        if let Some(a) = ANTWORT.with(|a| a.borrow_mut().remove(&(d as usize))) { break a; }
        (g.g_main_context_iteration)(std::ptr::null_mut(), 1);
    };
    LAUFEN.with(|l| { let mut l = l.borrow_mut(); if let Some(i) = l.iter().rposition(|&x| x == d) { l.remove(i); } });
    (g.gtk_widget_set_visible)(d, 0);
    let stelle = match antworten(g, d) {
        Some(t) => t.iter().position(|&x| x == a).map_or(-1, |i| i as i64),
        None => if a >= 0 { a as i64 } else { -1 },
    };
    (g.g_object_unref)(d);
    stelle
}

fn ist_dialog(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, typen().dialog) } }

/// Ins Inhaltsfeld eines Dialogs (aus GTK4_ADD). Ein Eingabefeld drueckt mit
/// Enter den letzten Knopf.
pub(crate) unsafe fn hinein(g: &Gtk, d: P, kind: P, dehnen: bool) {
    let inhalt = (g.gtk_dialog_get_content_area)(d);
    (g.gtk_box_append)(inhalt, kind);
    if dehnen { (g.gtk_widget_set_vexpand)(kind, 1) }
    if ist(g, kind, (g.gtk_entry_get_type)()) { (g.gtk_entry_set_activates_default)(kind, 1) }
}

pub(crate) fn dialog(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let titel = c_text(r, r.text(1)?)?;
    let knoepfe = tabelle::texte_aus(r, 2, "buttons")?;
    let (b, h) = (r.ganz_oder(3, -1)?, r.ganz_oder(4, -1)?);
    let (eltern, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK4_WINDOW)")); }
    let d = unsafe { anlegen(g, eltern, &titel, &knoepfe) };
    if !d.is_null() && (b > 0 || h > 0) {
        unsafe { (g.gtk_window_set_default_size)(d, b.clamp(-1, 16384) as c_int, h.clamp(-1, 16384) as c_int) }
    }
    neues(r, g, d)
}

fn ein_dialog(r: &Ruf, g: &Gtk) -> Result<P, Fehler> {
    let (d, art) = widget(r, 0)?;
    if !ist_dialog(g, d) { return Err(falsche_art(r, art, "ist kein Dialog (GTK4_DIALOG)")); }
    Ok(d)
}

pub(crate) fn run(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let d = ein_dialog(r, g)?;
    if LAUFEN.with(|l| l.borrow().contains(&d)) { return Err(r.fehler("der Dialog laeuft schon")); }
    let a = unsafe { laufen(g, d) };
    r.gib_ganz(a);
    Ok(())
}

pub(crate) fn respond(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let i = r.ganz(1)?;
    let d = ein_dialog(r, g)?;
    let n = unsafe { (g.g_object_get_data)(d, KNOEPFE.as_ptr()) } as i64;
    if !(-1..n).contains(&i) {
        return Err(r.fehler(&format!("index {} -- erwartet -1 (wie Schliessen) oder einen Knopf von 0 bis {}", i, n - 1)));
    }
    // -1 als DELETE_EVENT, damit GTK4_DIALOG_RUN dasselbe liefert wie beim Schliessen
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
    let t = (g.g_dgettext)(c"gtk40".as_ptr(), wort.as_ptr());
    if t.is_null() { wort.to_owned() } else { CStr::from_ptr(t).to_owned() }
}

pub(crate) fn input(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let frage = c_text(r, r.text(1)?)?;
    let vorgabe = c_text(r, if r.anzahl() > 2 { r.text(2)? } else { "" })?;
    let titel = c_text(r, if r.anzahl() > 3 { r.text(3)? } else { "" })?;
    let (eltern, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK4_WINDOW)")); }
    let antwort = unsafe {
        let knoepfe = [gtk_wort(g, c"_Cancel"), gtk_wort(g, c"_OK")];
        let d = anlegen(g, eltern, &titel, &knoepfe);
        if d.is_null() { return Err(r.fehler("GTK hat den Dialog nicht angelegt")); }
        // Der Dialog gehoert dem Modul allein: eine Referenz, die es zuletzt
        // selbst abgibt (gtk_window_destroy).
        (g.g_object_ref_sink)(d);
        let schild = (g.gtk_label_new)(frage.as_ptr());
        (g.gtk_label_set_xalign)(schild, 0.0);
        let feld = (g.gtk_entry_new)();
        (g.gtk_editable_set_text)(feld, vorgabe.as_ptr());
        hinein(g, d, schild, false);
        hinein(g, d, feld, false);
        let a = laufen(g, d);
        let t = if a == 1 { aus_c((g.gtk_editable_get_text)(feld)) } else { String::new() };
        (g.gtk_window_destroy)(d);
        (g.g_object_unref)(d);
        t
    };
    r.gib_text(&antwort);
    Ok(())
}
