//! Kontextmenue an einem Widget (`GTK4_CONTEXT_MENU`), Radio-Menuepunkte
//! (`GTK4_MENU_RADIO`), Popover (`GTK4_POPOVER`) und Tastenkuerzel ohne
//! Menuepunkt (`GTK4_SHORTCUT`, `GTK4_SHORTCUT_SEND`) -- wie im Modul gtk.
//!
//! Das Kontextmenue ist ein `GtkPopoverMenu` ueber einem eigenen `GMenu`,
//! dessen Punkte in einer eigenen Aktionsgruppe "dh" am Widget stehen. Es
//! kommt mit der rechten Maustaste und mit Umschalt+F10 bzw. der
//! Menuetaste; beide fangen es in der Phase CAPTURE, vor dem eingebauten
//! Menue eines Eingabefelds. In GTK 4 nimmt jedes Widget Mausklicks, auch
//! eine Beschriftung oder eine Kiste; ein Kind mit eigenem Kontextmenue
//! geht vor. In einer Tabelle waehlt der Rechtsklick vorher die Zeile
//! darunter, wenn sie nicht schon gewaehlt ist.
//!
//! Radio-Menuepunkte: eine Gruppe ist eine Aktion mit Text-Stand (der Name
//! des gewaehlten Punkts); jeder Punkt steht im Menue mit dieser Aktion und
//! seinem Namen als Ziel ("dh.aG::aK"), GTK zeichnet ihn als Radio. Das
//! Handle eines Punkts ist seine eigene Aktion "aK": ausgeloest waehlt sie
//! den Punkt.
//!
//! Eigene Kuerzel stehen in EINEM `GListStore`; jedes Fenster bekommt einen
//! Kuerzel-Controller ueber diesem Modell, so gelten sie ueberall.

use super::*;
use crate::zeichnen;

const MENUE: &CStr = c"dh-kontextmenue";
const KLICK: &CStr = c"dh-kontextklick";

thread_local! {
    /// Die eigenen Kuerzel (`GtkShortcut`) fuer alle Fenster.
    static EIGENE: Cell<P> = const { Cell::new(std::ptr::null_mut()) };
    /// Je Radio-Gruppe (ihre Aktion) die Namen ihrer Punkte, in der
    /// Reihenfolge, in der sie angelegt wurden.
    static GRUPPEN: RefCell<HashMap<usize, Vec<String>>> = RefCell::new(HashMap::new());
}

#[repr(C)]
struct Rechteck { x: c_int, y: c_int, b: c_int, h: c_int }

// ------------------------------------------------------------ Kuerzel

unsafe fn eigene(g: &Gtk) -> P {
    let da = EIGENE.with(|e| e.get());
    if !da.is_null() { return da; }
    let s = (g.g_list_store_new)((g.gtk_shortcut_get_type)());
    EIGENE.with(|e| e.set(s));
    s
}

/// Ein neues Fenster bekommt die eigenen Kuerzel (wie in GTK 3 nur
/// Fenster, keine Dialoge).
pub(crate) unsafe fn fenster_dran(g: &Gtk, fenster: P) {
    let c = (g.gtk_shortcut_controller_new_for_model)(eigene(g));
    (g.gtk_shortcut_controller_set_scope)(c, 2 /* GLOBAL */);
    (g.gtk_widget_add_controller)(fenster, c);
    (g.g_object_set_data)(fenster, c"dh-eigene".as_ptr(), c);
}

unsafe fn ausloeser(r: &Ruf, g: &Gtk, text: &str) -> Result<P, Fehler> {
    let k = c_text(r, text)?;
    let a = (g.gtk_shortcut_trigger_parse_string)(k.as_ptr());
    if a.is_null() {
        return Err(r.fehler(&format!("das Kuerzel '{}' versteht GTK nicht (etwa \"<Control>s\" oder \"F5\")", text)));
    }
    Ok(a)
}

/// Die Stelle des Kuerzels mit diesem Ausloeser in einer Liste von
/// `GtkShortcut` (ein Modell oder ein Kuerzel-Controller).
unsafe fn stelle(g: &Gtk, liste: P, a: P) -> Option<(c_uint, P)> {
    for i in 0..(g.g_list_model_get_n_items)(liste) {
        let k = (g.g_list_model_get_item)(liste, i);
        if k.is_null() { continue; }
        let gleich = (g.gtk_shortcut_trigger_equal)((g.gtk_shortcut_get_trigger)(k), a) != 0;
        (g.g_object_unref)(k);
        if gleich { return Some((i, k)); }
    }
    None
}

unsafe extern "C" fn kuerzel_kam(w: P, _args: P, daten: P) -> GBool {
    let v = &*(daten as *const Verbindung);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &v.ziel {
        Ziel::Kennwort(tag) => kennwort_ausliefern(tag, &v.signal),
        Ziel::Funktion(f) => funktion_ausliefern(*f, w),
    }));
    1
}

unsafe extern "C" fn verbindung_weg(daten: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Verbindung)) }
}

/// GTK4_SHORTCUT: ein Kuerzel in jedem Fenster des Programms, ohne
/// Menuepunkt. Ein zweites fuer dieselbe Taste ersetzt das erste, "" nimmt
/// es weg.
pub(crate) fn shortcut(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = r.text(0)?.to_string();
    unsafe {
        let a = ausloeser(r, g, &text)?;
        let ziel = match ziel(r, 1) { Ok(z) => z, Err(e) => { (g.g_object_unref)(a); return Err(e) } };
        let liste = eigene(g);
        if let Some((i, _)) = stelle(g, liste, a) { (g.g_list_store_remove)(liste, i) }
        if matches!(&ziel, Ziel::Kennwort(t) if t.is_empty()) { (g.g_object_unref)(a); return Ok(()); }
        let v = Box::into_raw(Box::new(Verbindung { signal: "shortcut".into(), ziel, objekt: std::ptr::null_mut() }));
        let tat = (g.gtk_callback_action_new)(kuerzel_kam as *const () as P, v as P, verbindung_weg as *const () as P);
        // gtk_shortcut_new nimmt Ausloeser und Tat
        let k = (g.gtk_shortcut_new)(a, tat);
        (g.g_list_store_append)(liste, k);
        (g.g_object_unref)(k);
    }
    Ok(())
}

/// Wie ein Tastendruck im Fenster: erst die Kuerzel der Menues, dann die
/// eigenen (fuer Tests). TRUE = jemand hat es genommen.
pub(crate) fn shortcut_send(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let text = r.text(1)?.to_string();
    let (p, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK4_WINDOW)")); }
    let ja = unsafe {
        let a = ausloeser(r, g, &text)?;
        let mut ja = false;
        for schluessel in [c"dh-kuerzel", c"dh-eigene"] {
            let c = (g.g_object_get_data)(p, schluessel.as_ptr());
            if c.is_null() { continue; }
            let Some((i, _)) = stelle(g, c, a) else { continue };
            let k = (g.g_list_model_get_item)(c, i);
            (g.g_object_ref)(p);
            ja = (g.gtk_shortcut_action_activate)((g.gtk_shortcut_get_action)(k), 0, p, std::ptr::null_mut()) != 0;
            (g.g_object_unref)(p);
            (g.g_object_unref)(k);
            if ja { break; }
        }
        (g.g_object_unref)(a);
        ja
    };
    r.gib_bool(ja);
    Ok(())
}

// ------------------------------------------------------------ Kontextmenue

/// Die Aktionsgruppe "dh" und die Kuerzel eines Widgets, fuer die Punkte
/// seiner Menues (Kontextmenue, Zusatzmenue des Textbereichs); einmal je
/// Widget -- eine zweite Gruppe "dh" verdraengte die erste.
pub(crate) unsafe fn widget_gruppe(g: &Gtk, p: P) -> (P, P) {
    let da = (g.g_object_get_data)(p, c"dh-wgruppe".as_ptr());
    if !da.is_null() { return (da, (g.g_object_get_data)(p, c"dh-wkuerzel".as_ptr())); }
    let gruppe = (g.g_simple_action_group_new)();
    (g.gtk_widget_insert_action_group)(p, c"dh".as_ptr(), gruppe);
    (g.g_object_unref)(gruppe);
    let kuerzel = (g.gtk_shortcut_controller_new)();
    (g.gtk_widget_add_controller)(p, kuerzel);
    (g.g_object_set_data)(p, c"dh-wgruppe".as_ptr(), gruppe);
    (g.g_object_set_data)(p, c"dh-wkuerzel".as_ptr(), kuerzel);
    (gruppe, kuerzel)
}

/// Ist `p` ein Kontextmenue dieses Moduls?
pub(crate) unsafe fn ist_kontextmenue(g: &Gtk, p: P) -> bool {
    ist(g, p, (g.gtk_popover_menu_get_type)()) && !(g.g_object_get_data)(p, c"dh-abschnitt".as_ptr()).is_null()
}

/// Hat ein Widget zwischen `p` (ausgenommen) und `w` (eingeschlossen) ein
/// eigenes Kontextmenue? Dann gehoert der Klick dorthin.
unsafe fn naeheres(g: &Gtk, p: P, mut w: P) -> bool {
    while !w.is_null() && w != p {
        if !(g.g_object_get_data)(w, MENUE.as_ptr()).is_null() { return true; }
        w = (g.gtk_widget_get_parent)(w);
    }
    false
}

/// Die Zeile unter dem Rechtsklick waehlen, wenn sie nicht schon gewaehlt
/// ist (sonst bliebe eine Mehrfachauswahl erhalten).
unsafe fn tabellenzeile_waehlen(g: &Gtk, p: P, x: f64, y: f64) {
    let (mut bx, mut by) = (0 as c_int, 0 as c_int);
    (g.gtk_tree_view_convert_widget_to_bin_window_coords)(p, x as c_int, y as c_int, &mut bx, &mut by);
    let mut pfad: P = std::ptr::null_mut();
    let n = std::ptr::null_mut();
    if (g.gtk_tree_view_get_path_at_pos)(p, bx, by, &mut pfad, n, n, n) == 0 || pfad.is_null() { return; }
    let sel = (g.gtk_tree_view_get_selection)(p);
    if (g.gtk_tree_selection_path_is_selected)(sel, pfad) == 0 {
        (g.gtk_tree_selection_unselect_all)(sel);
        (g.gtk_tree_selection_select_path)(sel, pfad);
    }
    (g.gtk_tree_path_free)(pfad);
}

unsafe fn aufklappen(g: &Gtk, p: P, menue: P, wo: Option<(f64, f64)>) {
    (g.gtk_widget_grab_focus)(p);
    match wo {
        Some((x, y)) => {
            let r = Rechteck { x: x as c_int, y: y as c_int, b: 1, h: 1 };
            (g.gtk_popover_set_pointing_to)(menue, &r as *const Rechteck as P);
        }
        None => (g.gtk_popover_set_pointing_to)(menue, std::ptr::null_mut()),
    }
    (g.gtk_popover_popup)(menue);
}

/// Das Menue liest der Rueckruf am Widget (GTK4_FREE kann es genommen haben).
unsafe extern "C" fn geklickt(c: P, _n: c_int, x: f64, y: f64, _d: P) {
    let Some(g) = GTK.get() else { return };
    let p = (g.gtk_event_controller_get_widget)(c);
    if p.is_null() { return; }
    let menue = (g.g_object_get_data)(p, MENUE.as_ptr());
    if menue.is_null() { return; }
    if naeheres(g, p, (g.gtk_widget_pick)(p, x, y, 0 /* DEFAULT */)) { return; }
    if ist(g, p, (g.gtk_tree_view_get_type)()) { tabellenzeile_waehlen(g, p, x, y) }
    aufklappen(g, p, menue, Some((x, y)));
    (g.gtk_gesture_set_state)(c, 1 /* CLAIMED */);
    zeichnen::genommen();
}

unsafe extern "C" fn taste(p: P, _args: P, _d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    let menue = (g.g_object_get_data)(p, MENUE.as_ptr());
    if menue.is_null() { return 0; }
    let wurzel = (g.gtk_widget_get_root)(p);
    if !wurzel.is_null() && naeheres(g, p, (g.gtk_root_get_focus)(wurzel)) { return 0; }
    aufklappen(g, p, menue, None);
    1
}

/// Der Klick-Controller des Kontextmenues (fuer GTK4_EVENT_SEND), oder NULL.
pub(crate) unsafe fn klick(g: &Gtk, p: P) -> P { (g.g_object_get_data)(p, KLICK.as_ptr()) }

/// Geht das Widget, nimmt es sein Popover mit: GTK 4 meldete sonst beim
/// Aufraeumen ein Kind, das noch daran haengt.
unsafe extern "C" fn eltern_weg(_p: P, kind: P) {
    let Some(g) = GTK.get() else { return };
    if !(g.gtk_widget_get_parent)(kind).is_null() { (g.gtk_widget_unparent)(kind) }
}

unsafe fn anhaengen(g: &Gtk, p: P, kind: P) {
    // als erstes Kind: hinter dem letzten meldete GTK bei einem Eingabefeld
    // CRITICAL (dessen letztes Kind haengt im CSS-Baum woanders)
    (g.gtk_widget_insert_after)(kind, p, std::ptr::null_mut());
    (g.g_signal_connect_data)(p, c"destroy".as_ptr(), eltern_weg as *const () as P, kind,
                              std::ptr::null_mut(), 0);
}

fn eltern_pruefen(r: &Ruf, art: Art) -> Result<(), Fehler> {
    widget_noetig(r, art)?;
    if matches!(art, Art::Fenster | Art::Menueleiste) {
        return Err(falsche_art(r, art, "bekommt kein Kontextmenue und kein Popover -- beides gehoert an ein Widget im Fenster"));
    }
    Ok(())
}

pub(crate) fn context_menu(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    eltern_pruefen(r, art)?;
    unsafe {
        let da = (g.g_object_get_data)(p, MENUE.as_ptr());
        if !da.is_null() { return neues(r, g, da); }
        // Gruppe und Kuerzel am Widget; das Menue erbt sie wie ein Menue
        // der Leiste (GTK4_MENU_ITEM, GTK4_MENU, "-").
        let (gruppe, kuerzel) = widget_gruppe(g, p);
        let modell = (g.g_menu_new)();
        let ab = (g.g_menu_new)();
        (g.g_menu_append_section)(modell, std::ptr::null(), ab);
        (g.g_object_unref)(ab);
        let m = (g.gtk_popover_menu_new_from_model)(modell);
        if m.is_null() { (g.g_object_unref)(modell); return Err(r.fehler("GTK hat das Menue nicht angelegt")); }
        (g.g_object_set_data_full)(m, c"dh-menue".as_ptr(), modell, (g.g_object_unref) as *const () as P);
        (g.g_object_set_data)(modell, c"dh-abschnitt".as_ptr(), ab);
        for (k, w) in [(c"dh-abschnitt", ab), (c"dh-gruppe", gruppe), (c"dh-kuerzel", kuerzel)] {
            (g.g_object_set_data)(m, k.as_ptr(), w);
        }
        (g.gtk_popover_set_has_arrow)(m, 0);
        (g.gtk_widget_set_halign)(m, 1 /* START */);
        anhaengen(g, p, m);
        (g.g_object_set_data)(p, MENUE.as_ptr(), m);
        // nach GTK4_FREE des Menues: die Controller sind schon da
        if !klick(g, p).is_null() { return neues(r, g, m); }
        // rechte Maustaste, vor den Gesten des Widgets selbst
        let c = (g.gtk_gesture_click_new)();
        (g.gtk_gesture_single_set_button)(c, 3);
        (g.gtk_event_controller_set_propagation_phase)(c, 1 /* CAPTURE */);
        (g.g_signal_connect_data)(c, c"pressed".as_ptr(), geklickt as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
        (g.gtk_widget_add_controller)(p, c);
        (g.g_object_set_data)(p, KLICK.as_ptr(), c);
        // Umschalt+F10 und die Menuetaste
        let t = (g.gtk_shortcut_controller_new)();
        (g.gtk_event_controller_set_propagation_phase)(t, 1);
        let a = (g.gtk_shortcut_trigger_parse_string)(c"<Shift>F10|Menu".as_ptr());
        let tat = (g.gtk_callback_action_new)(taste as *const () as P, std::ptr::null_mut(), std::ptr::null_mut());
        (g.gtk_shortcut_controller_add_shortcut)(t, (g.gtk_shortcut_new)(a, tat));
        (g.gtk_widget_add_controller)(p, t);
        neues(r, g, m)
    }
}

// ------------------------------------------------------------ Radio-Menuepunkte

/// Die Gruppe (ihre Aktion) eines Radio-Menuepunkts, oder NULL.
pub(crate) unsafe fn radiogruppe(g: &Gtk, p: P) -> P {
    if !ist(g, p, typen().action) { return std::ptr::null_mut(); }
    (g.g_object_get_data)(p, c"dh-radio".as_ptr())
}

unsafe fn name(g: &Gtk, a: P) -> String { aus_c((g.g_action_get_name)(a)) }

/// Wie der Punkt im Menue steht: "dh.aG::aK" (Gruppe mit Ziel) oder "dh.aK".
pub(crate) unsafe fn im_menue(g: &Gtk, aktion: P) -> (String, Option<String>) {
    let gr = radiogruppe(g, aktion);
    if gr.is_null() { (format!("dh.{}", name(g, aktion)), None) }
    else { (format!("dh.{}", name(g, gr)), Some(name(g, aktion))) }
}

/// Die lebenden Punkte der Gruppe (GTK4_FREE nimmt einen heraus).
unsafe fn punkte(g: &Gtk, gr: P) -> Vec<P> {
    let karte = (g.g_object_get_data)(gr, c"dh-gruppe".as_ptr());
    let namen = GRUPPEN.with(|m| m.borrow().get(&(gr as usize)).cloned()).unwrap_or_default();
    namen.iter().filter_map(|n| {
        let c = CString::new(n.as_str()).ok()?;
        let a = (g.g_action_map_lookup_action)(karte, c.as_ptr());
        (!a.is_null()).then_some(a)
    }).collect()
}

unsafe fn gewaehlt(g: &Gtk, gr: P) -> String {
    let v = (g.g_action_get_state)(gr);
    if v.is_null() { return String::new(); }
    let t = aus_c((g.g_variant_get_string)(v, std::ptr::null_mut()));
    (g.g_variant_unref)(v);
    t
}

unsafe fn waehlen(g: &Gtk, gr: P, punkt: P) {
    let c = CString::new(name(g, punkt)).unwrap_or_default();
    (g.g_action_change_state)(gr, (g.g_variant_new_string)(c.as_ptr()));
}

pub(crate) unsafe fn radio_an(g: &Gtk, p: P) -> bool {
    let gr = radiogruppe(g, p);
    !gr.is_null() && gewaehlt(g, gr) == name(g, p)
}

pub(crate) unsafe fn radio_setzen(g: &Gtk, p: P, an: bool) {
    // wie GTK 3: ein Radio laesst sich nur waehlen, nicht abwaehlen
    if an { waehlen(g, radiogruppe(g, p), p) }
}

pub(crate) unsafe fn radio_index(g: &Gtk, p: P) -> i64 {
    let gr = radiogruppe(g, p);
    let jetzt = gewaehlt(g, gr);
    punkte(g, gr).iter().position(|&a| name(g, a) == jetzt).map_or(-1, |i| i as i64)
}

pub(crate) fn radio_index_setzen(r: &Ruf, g: &Gtk, p: P, i: i64) -> Result<(), Fehler> {
    unsafe {
        let gr = radiogruppe(g, p);
        let alle = punkte(g, gr);
        match usize::try_from(i).ok().and_then(|i| alle.get(i)) {
            Some(&a) => waehlen(g, gr, a),
            None => return Err(r.fehler(&format!("index {} liegt nicht in der Gruppe (0 bis {})", i, alle.len() as i64 - 1))),
        }
    }
    Ok(())
}

/// Der Stand der Gruppe wechselte (Klick im Menue, Kuerzel, das Programm):
/// gemeldet wird nur der Punkt, der jetzt gewaehlt ist.
unsafe extern "C" fn umgeschaltet(gr: P, _spez: P, _d: P) {
    let Some(g) = GTK.get() else { return };
    let jetzt = gewaehlt(g, gr);
    let Some(p) = punkte(g, gr).into_iter().find(|&a| name(g, a) == jetzt) else { return };
    let v = (g.g_object_get_data)(p, c"dh-kennwort".as_ptr());
    if v.is_null() { return; }
    let v = &*(v as *const Verbindung);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(v)));
}

/// Die Aktion eines Punkts ausgeloest (GTK4_BUTTON_CLICK): er wird gewaehlt.
unsafe extern "C" fn punkt_ausgeloest(p: P, _param: P, _d: P) {
    let Some(g) = GTK.get() else { return };
    waehlen(g, radiogruppe(g, p), p);
}

unsafe extern "C" fn verbindung_frei(daten: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Verbindung)) }
}

pub(crate) fn menu_radio(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = r.text(1)?.to_string();
    let mit_gruppe = r.anzahl() > 2 && r.arg(2).map(|a| a.typ) != Some(typ::NIL);
    let tag = if r.anzahl() > 3 { r.text(3)?.to_string() } else { String::new() };
    let an = if r.anzahl() > 4 { r.schalter(4)? } else { false };
    if text == "-" { return Err(r.fehler("ein Trenner ist kein Radio-Menuepunkt -- GTK4_MENU_ITEM(menu, \"-\")")); }
    unsafe {
        let vorbild = if mit_gruppe {
            let (v, art) = widget(r, 2)?;
            if radiogruppe(g, v).is_null() { return Err(falsche_art(r, art, "ist kein Radio-Menuepunkt (GTK4_MENU_RADIO)")); }
            v
        } else { std::ptr::null_mut() };
        let (ziel, karte, _) = menue_ziel(r, g)?;
        let nr = |_: ()| ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let pname = format!("a{}", nr(()));
        let cp = c_text(r, &pname)?;
        let punkt = (g.g_simple_action_new)(cp.as_ptr(), std::ptr::null_mut());
        let gr = if vorbild.is_null() {
            // neue Gruppe: ihr erster Punkt ist gewaehlt (wie in GTK 3)
            let gname = c_text(r, &format!("a{}", nr(())))?;
            let gr = (g.g_simple_action_new_stateful)(gname.as_ptr(), c"s".as_ptr() as P, (g.g_variant_new_string)(cp.as_ptr()));
            (g.g_object_set_data)(gr, c"dh-gruppe".as_ptr(), karte);
            (g.g_action_map_add_action)(karte, gr);
            (g.g_object_unref)(gr);
            (g.g_signal_connect_data)(gr, c"notify::state".as_ptr(), umgeschaltet as *const () as P,
                                      std::ptr::null_mut(), std::ptr::null_mut(), 0);
            gr
        } else { radiogruppe(g, vorbild) };
        GRUPPEN.with(|m| m.borrow_mut().entry(gr as usize).or_default().push(pname.clone()));
        (g.g_object_set_data)(punkt, c"dh-radio".as_ptr(), gr);
        (g.g_action_map_add_action)(karte, punkt);
        // vor dem Kennwort: der Anfangsstand ist keine Bedienung
        if an { waehlen(g, gr, punkt) }
        if !tag.is_empty() {
            let v = Box::into_raw(Box::new(Verbindung { signal: "activate".into(), ziel: Ziel::Kennwort(tag), objekt: punkt }));
            (g.g_object_set_data_full)(punkt, c"dh-kennwort".as_ptr(), v as P, verbindung_frei as *const () as P);
        }
        (g.g_signal_connect_data)(punkt, c"activate".as_ptr(), punkt_ausgeloest as *const () as P,
                                  std::ptr::null_mut(), std::ptr::null_mut(), 0);
        let (aktion, wert) = im_menue(g, punkt);
        let detail = c_text(r, &format!("{}::{}", aktion, wert.unwrap_or_default()))?;
        let ctext = c_text(r, &text)?;
        (g.g_menu_append)(ziel, ctext.as_ptr(), detail.as_ptr());
        (g.g_object_set_data)(punkt, c"dh-abschnitt".as_ptr(), ziel);
        (g.g_object_set_data)(punkt, c"dh-gruppe".as_ptr(), karte);
        neues_eigen(r, g, punkt)
    }
}

// ------------------------------------------------------------ Popover

pub(crate) unsafe fn ist_popover(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_popover_get_type)()) }

pub(crate) fn popover(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    eltern_pruefen(r, art)?;
    let po = unsafe {
        let po = (g.gtk_popover_new)();
        if po.is_null() { return Err(r.fehler("GTK hat das Popover nicht angelegt")); }
        anhaengen(g, p, po);
        po
    };
    neues(r, g, po)
}

/// GTK4_ADD in ein Popover: sein einziges Kind.
pub(crate) fn hinein(r: &Ruf, g: &Gtk, po: P, kind: P) -> Result<(), Fehler> {
    unsafe {
        if !(g.gtk_popover_get_child)(po).is_null() {
            return Err(r.fehler("ein Popover hat schon ein Kind -- erst eine Kiste oder ein Raster hinein"));
        }
        (g.gtk_popover_set_child)(po, kind);
    }
    Ok(())
}
