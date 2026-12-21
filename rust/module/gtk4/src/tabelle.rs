//! Tabellen und Baeume mit Spalten (`GTK4_TABLE`), wie im Modul gtk: eine
//! GtkTreeView (in GTK 4 noch da, seit 4.10 abgekuendigt) ueber
//! einem GtkTreeStore aus Textspalten und einer verborgenen Spalte mit der
//! Nummer der Zeile.
//!
//! Das Programm spricht Zeilen ueber ihre NUMMER an, nie ueber ihre Stelle:
//! die Stelle wandert beim Sortieren (auch per Klick auf den Spaltenkopf),
//! Einfuegen und Loeschen. Die Nummer vergibt das Modul (1, 2, 3 ...) oder
//! das Programm (der Schluessel aus der Datenbank). Zu jeder Nummer merkt
//! sich die Tafel den Iterator -- die eines GtkTreeStore bleiben gueltig,
//! solange die Zeile lebt (GTK_TREE_MODEL_ITERS_PERSIST), auch beim
//! Sortieren.
//!
//! Sortiert wird "natuerlich" (Bild 2 vor Bild 10, ohne Gross/klein), ueber
//! den Schluessel, den GLib fuer Dateinamen bildet.

use super::*;
use std::mem::ManuallyDrop;

/// `GtkTreeIter`: ein Stempel und drei Zeiger, auf dem Stapel angelegt.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ZeilenIter { pub(crate) stamp: c_int, pub(crate) d: [P; 3] }

impl ZeilenIter {
    pub(crate) fn neu() -> ZeilenIter { ZeilenIter { stamp: 0, d: [std::ptr::null_mut(); 3] } }
}

/// Die Texte eines Feldes (Spaltenkoepfe).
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

const UNSORTIERT: c_int = -2; // GTK_TREE_SORTABLE_UNSORTED_SORT_COLUMN_ID

struct Tabelle {
    store: P,
    spalten: usize,
    ids: HashMap<i64, ZeilenIter>,
    naechste: i64,
    zeichner: Vec<P>,
    bearbeiten: HashMap<usize, std::rc::Rc<Verbindung>>,
}

thread_local! {
    // ManuallyDrop wie in ziehen.rs: die Funktionen zum Bearbeiten nicht
    // loslassen, wenn der Faden endet.
    static TABELLEN: RefCell<ManuallyDrop<HashMap<usize, Tabelle>>> = RefCell::new(ManuallyDrop::new(HashMap::new()));
    /// Zuletzt bearbeitet: Nummer der Zeile und Spalte.
    static BEARBEITET: Cell<(i64, i64)> = const { Cell::new((-1, -1)) };
}

/// Fuer das Signal "edited" eines Zeichners: welche Tabelle, welche Spalte.
struct Bearbeitung { tabelle: P, spalte: usize }

fn neuer_iter() -> ZeilenIter { ZeilenIter::neu() }

fn ip(it: &mut ZeilenIter) -> P { it as *mut ZeilenIter as P }

pub(crate) fn ist_tabelle(p: P) -> bool { TABELLEN.with(|t| t.borrow().contains_key(&(p as usize))) }

// Die Tafel wird nur kurz geliehen, nie waehrend eines Aufrufs an GTK:
// GTK sendet dabei Signale ("changed", "row-expanded" ...), deren
// Rueckrufe die Tabelle wieder fragen duerfen.

/// Die Tabelle am Argument 0: GTK, Widget, Modell, Zahl der Spalten.
fn kopf(r: &Ruf) -> Result<(&'static Gtk, P, P, usize), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    match TABELLEN.with(|t| t.borrow().get(&(p as usize)).map(|t| (t.store, t.spalten))) {
        Some((store, spalten)) => Ok((g, p, store, spalten)),
        None => Err(falsche_art(r, art, "ist keine Tabelle (GTK4_TABLE)")),
    }
}

/// Der Iterator der Zeile `id`.
fn zeile(r: &Ruf, p: P, id: i64) -> Result<ZeilenIter, Fehler> {
    TABELLEN.with(|t| t.borrow().get(&(p as usize)).and_then(|t| t.ids.get(&id).copied()))
        .ok_or_else(|| r.fehler(&format!("die Zeile {} gibt es nicht", id)))
}

fn spalte(r: &Ruf, i: usize, spalten: usize) -> Result<usize, Fehler> {
    let s = r.ganz(i)?;
    if s < 0 || s as usize >= spalten {
        return Err(r.fehler(&format!("column {} -- erwartet 0 bis {}", s, spalten as i64 - 1)));
    }
    Ok(s as usize)
}

/// Ein Wert als Text fuer eine Zelle.
fn zelltext(r: &Ruf, w: &Wert, n: usize) -> Result<CString, Fehler> {
    let s = match w {
        Wert::Text(t) => t.clone(),
        Wert::Ganz(i) => i.to_string(),
        Wert::Zahl(z) => z.to_string(),
        Wert::Bool(b) => (if *b { "TRUE" } else { "FALSE" }).to_string(),
        _ => return Err(r.fehler(&format!("cells: Eintrag {} ist kein Text und keine Zahl", n))),
    };
    c_text(r, &s)
}

unsafe fn text_setzen(g: &Gtk, store: P, it: &mut ZeilenIter, spalte: usize, t: &CStr) {
    let mut v = GValue { typ: 0, daten: [0; 2] };
    let pv = &mut v as *mut GValue as P;
    (g.g_value_init)(pv, T_STRING);
    (g.g_value_set_string)(pv, t.as_ptr());
    (g.gtk_tree_store_set_value)(store, ip(it), spalte as c_int, pv);
    (g.g_value_unset)(pv);
}

unsafe fn text_lesen(g: &Gtk, modell: P, it: P, spalte: c_int) -> String {
    let mut v = GValue { typ: 0, daten: [0; 2] };
    let pv = &mut v as *mut GValue as P;
    (g.gtk_tree_model_get_value)(modell, it, spalte, pv);
    let s = aus_c((g.g_value_get_string)(pv));
    (g.g_value_unset)(pv);
    s
}

unsafe fn id_lesen(g: &Gtk, modell: P, it: P, spalten: usize) -> i64 {
    let mut v = GValue { typ: 0, daten: [0; 2] };
    let pv = &mut v as *mut GValue as P;
    (g.gtk_tree_model_get_value)(modell, it, spalten as c_int, pv);
    let id = (g.g_value_get_int64)(pv);
    (g.g_value_unset)(pv);
    id
}

/// Die Kinder von `eltern` (NULL = oberste Ebene) in der Reihenfolge der Anzeige.
unsafe fn kinder(g: &Gtk, store: P, spalten: usize, eltern: P) -> Vec<i64> {
    let mut v = Vec::new();
    let mut it = neuer_iter();
    if (g.gtk_tree_model_iter_children)(store, ip(&mut it), eltern) == 0 { return v; }
    loop {
        v.push(id_lesen(g, store, ip(&mut it), spalten));
        if (g.gtk_tree_model_iter_next)(store, ip(&mut it)) == 0 { break; }
    }
    v
}

/// Die Zeile und alle darunter.
unsafe fn mit_nachkommen(g: &Gtk, store: P, spalten: usize, it: &mut ZeilenIter, aus: &mut Vec<i64>) {
    aus.push(id_lesen(g, store, ip(it), spalten));
    let mut k = neuer_iter();
    if (g.gtk_tree_model_iter_children)(store, ip(&mut k), ip(it)) == 0 { return; }
    loop {
        mit_nachkommen(g, store, spalten, &mut k, aus);
        if (g.gtk_tree_model_iter_next)(store, ip(&mut k)) == 0 { break; }
    }
}

/// Natuerlich sortieren (Bild 2 vor Bild 10), ohne Gross/klein.
unsafe extern "C" fn vergleichen(modell: P, a: P, b: P, spalte: P) -> c_int {
    let Some(g) = GTK.get() else { return 0 };
    let schluessel = |it: P| {
        let mut v = GValue { typ: 0, daten: [0; 2] };
        let pv = &mut v as *mut GValue as P;
        (g.gtk_tree_model_get_value)(modell, it, spalte as usize as c_int, pv);
        let s = (g.g_value_get_string)(pv);
        let k = if s.is_null() { Vec::new() } else {
            let klein = (g.g_utf8_casefold)(s, -1);
            let k = (g.g_utf8_collate_key_for_filename)(klein, -1);
            let b = CStr::from_ptr(k).to_bytes().to_vec();
            (g.g_free)(k as P);
            (g.g_free)(klein as P);
            b
        };
        (g.g_value_unset)(pv);
        k
    };
    schluessel(a).cmp(&schluessel(b)) as c_int
}

unsafe extern "C" fn tabelle_weg(p: P, _d: P) {
    let alt = TABELLEN.try_with(|t| t.try_borrow_mut().ok().and_then(|mut t| t.remove(&(p as usize))));
    if let Ok(Some(tab)) = alt {
        if let Some(g) = GTK.get() { (g.g_object_unref)(tab.store) }
    }
}

pub(crate) fn table(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let titel = texte_aus(r, 0, "columns")?;
    let mehrere = if r.anzahl() > 1 { r.schalter(1)? } else { false };
    if titel.is_empty() { return Err(r.fehler("columns: mindestens eine Spalte")); }
    let n = titel.len();
    unsafe {
        let mut arten: Vec<GType> = vec![T_STRING; n];
        arten.push(T_INT64);
        let store = (g.gtk_tree_store_newv)(arten.len() as c_int, arten.as_mut_ptr());
        let p = (g.gtk_tree_view_new_with_model)(store);
        if p.is_null() { (g.g_object_unref)(store); return Err(r.fehler("GTK hat die Tabelle nicht angelegt")); }
        let mut zeichner = Vec::new();
        for (i, t) in titel.iter().enumerate() {
            let z = (g.gtk_cell_renderer_text_new)();
            let s = (g.gtk_tree_view_column_new)();
            (g.gtk_tree_view_column_set_title)(s, t.as_ptr());
            (g.gtk_tree_view_column_pack_start)(s, z, 1);
            (g.gtk_tree_view_column_add_attribute)(s, z, c"text".as_ptr(), i as c_int);
            (g.gtk_tree_view_column_set_resizable)(s, 1);
            (g.gtk_tree_view_column_set_sort_column_id)(s, i as c_int);
            (g.gtk_tree_sortable_set_sort_func)(store, i as c_int, vergleichen as *const () as P, i as P, std::ptr::null_mut());
            (g.gtk_tree_view_append_column)(p, s);
            zeichner.push(z);
        }
        // Eine flache Liste ohne Platz fuer Pfeile; die erste Unterzeile schaltet sie ein.
        (g.gtk_tree_view_set_show_expanders)(p, 0);
        (g.gtk_tree_selection_set_mode)((g.gtk_tree_view_get_selection)(p), if mehrere { 3 } else { 1 });
        (g.g_signal_connect_data)(p, c"destroy".as_ptr(), tabelle_weg as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
        TABELLEN.with(|t| t.borrow_mut().insert(p as usize, Tabelle {
            store, spalten: n, ids: HashMap::new(), naechste: 1, zeichner, bearbeiten: HashMap::new(),
        }));
        neues(r, g, p)
    }
}

pub(crate) fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, spalten) = kopf(r)?;
    let werte = r.feld(1)?;
    let eltern = r.ganz_oder(2, -1)?;
    let wunsch = r.ganz_oder(3, -1)?;
    if werte.len() > spalten {
        return Err(r.fehler(&format!("cells: {} Werte, die Tabelle hat {} Spalten", werte.len(), spalten)));
    }
    let texte = werte.iter().enumerate().map(|(i, w)| zelltext(r, w, i)).collect::<Result<Vec<_>, _>>()?;
    let mut oben = if eltern < 0 { None } else { Some(zeile(r, p, eltern)?) };
    // Die Nummer gleich belegen: ein Rueckruf mitten im Einfuegen vergibt sie nicht doppelt.
    let id = TABELLEN.with(|t| {
        let mut t = t.borrow_mut();
        let tab = t.get_mut(&(p as usize)).expect("kopf");
        let id = if wunsch < 0 { tab.naechste } else { wunsch };
        if tab.ids.contains_key(&id) { return Err(r.fehler(&format!("die Zeile {} gibt es schon", id))); }
        tab.naechste = tab.naechste.max(id + 1);
        tab.ids.insert(id, neuer_iter());
        Ok(id)
    })?;
    unsafe {
        let mut it = neuer_iter();
        let op = oben.as_mut().map_or(std::ptr::null_mut(), ip);
        (g.gtk_tree_store_append)(store, ip(&mut it), op);
        let mut v = GValue { typ: 0, daten: [0; 2] };
        let pv = &mut v as *mut GValue as P;
        (g.g_value_init)(pv, T_INT64);
        (g.g_value_set_int64)(pv, id);
        (g.gtk_tree_store_set_value)(store, ip(&mut it), spalten as c_int, pv);
        (g.g_value_unset)(pv);
        TABELLEN.with(|t| { if let Some(tab) = t.borrow_mut().get_mut(&(p as usize)) { tab.ids.insert(id, it); } });
        for (i, t) in texte.iter().enumerate() { text_setzen(g, store, &mut it, i, t) }
        if oben.is_some() { (g.gtk_tree_view_set_show_expanders)(p, 1) }
    }
    r.gib_ganz(id);
    Ok(())
}

pub(crate) fn set(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, spalten) = kopf(r)?;
    let mut it = zeile(r, p, r.ganz(1)?)?;
    let s = spalte(r, 2, spalten)?;
    let c = c_text(r, r.text(3)?)?;
    unsafe { text_setzen(g, store, &mut it, s, &c) };
    Ok(())
}

pub(crate) fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, spalten) = kopf(r)?;
    let mut it = zeile(r, p, r.ganz(1)?)?;
    let s = spalte(r, 2, spalten)?;
    let t = unsafe { text_lesen(g, store, ip(&mut it), s as c_int) };
    r.gib_text(&t);
    Ok(())
}

pub(crate) fn remove(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, spalten) = kopf(r)?;
    let mut it = zeile(r, p, r.ganz(1)?)?;
    unsafe {
        let mut weg = Vec::new();
        mit_nachkommen(g, store, spalten, &mut it, &mut weg);
        // erst austragen: GTK meldet beim Entfernen vielleicht eine neue Auswahl
        TABELLEN.with(|t| { if let Some(tab) = t.borrow_mut().get_mut(&(p as usize)) { for w in &weg { tab.ids.remove(w); } } });
        (g.gtk_tree_store_remove)(store, ip(&mut it));
    }
    Ok(())
}

pub(crate) fn clear(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, _) = kopf(r)?;
    TABELLEN.with(|t| { if let Some(tab) = t.borrow_mut().get_mut(&(p as usize)) { tab.ids.clear(); tab.naechste = 1; } });
    unsafe {
        (g.gtk_tree_store_clear)(store);
        (g.gtk_tree_view_set_show_expanders)(p, 0);
    }
    Ok(())
}

pub(crate) fn rows(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, spalten) = kopf(r)?;
    let eltern = r.ganz_oder(1, -1)?;
    let mut oben = if eltern < 0 { None } else { Some(zeile(r, p, eltern)?) };
    let ids = unsafe { kinder(g, store, spalten, oben.as_mut().map_or(std::ptr::null_mut(), ip)) };
    let werte: Vec<Wert> = ids.into_iter().map(Wert::Ganz).collect();
    r.gib_feld(typ::INTEGER, &werte)
}

pub(crate) fn parent(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, spalten) = kopf(r)?;
    let mut it = zeile(r, p, r.ganz(1)?)?;
    let mut oben = neuer_iter();
    let e = unsafe {
        if (g.gtk_tree_model_iter_parent)(store, ip(&mut oben), ip(&mut it)) != 0 {
            id_lesen(g, store, ip(&mut oben), spalten)
        } else { -1 }
    };
    r.gib_ganz(e);
    Ok(())
}

/// Der Pfad einer Zeile (freigeben mit gtk_tree_path_free).
unsafe fn pfad(g: &Gtk, store: P, it: &mut ZeilenIter) -> P { (g.gtk_tree_model_get_path)(store, ip(it)) }

pub(crate) fn expand(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, _) = kopf(r)?;
    let id = r.ganz_oder(1, -1)?;
    let auf = if r.anzahl() > 2 { r.schalter(2)? } else { true };
    unsafe {
        if id < 0 {
            if auf { (g.gtk_tree_view_expand_all)(p) } else { (g.gtk_tree_view_collapse_all)(p) }
            return Ok(());
        }
        let mut it = zeile(r, p, id)?;
        let pf = pfad(g, store, &mut it);
        if auf { (g.gtk_tree_view_expand_to_path)(p, pf) } else { (g.gtk_tree_view_collapse_row)(p, pf); }
        (g.gtk_tree_path_free)(pf);
    }
    Ok(())
}

pub(crate) fn is_expanded(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, _) = kopf(r)?;
    let mut it = zeile(r, p, r.ganz(1)?)?;
    let ja = unsafe {
        let pf = pfad(g, store, &mut it);
        let ja = (g.gtk_tree_view_row_expanded)(p, pf) != 0;
        (g.gtk_tree_path_free)(pf);
        ja
    };
    r.gib_bool(ja);
    Ok(())
}

unsafe extern "C" fn gewaehlt_sammeln(modell: P, _pfad: P, it: P, daten: P) {
    let (g, spalten, aus) = &mut *(daten as *mut (&Gtk, usize, Vec<i64>));
    aus.push(id_lesen(g, modell, it, *spalten));
}

/// Die gewaehlten Zeilen in der Reihenfolge der Anzeige.
pub(crate) unsafe fn auswahl(g: &Gtk, p: P) -> Vec<i64> {
    let spalten = TABELLEN.with(|t| t.borrow().get(&(p as usize)).map_or(0, |t| t.spalten));
    let mut sammel: (&Gtk, usize, Vec<i64>) = (g, spalten, Vec::new());
    (g.gtk_tree_selection_selected_foreach)((g.gtk_tree_view_get_selection)(p), gewaehlt_sammeln as *const () as P,
                                            &mut sammel as *mut _ as P);
    sammel.2
}

/// Eine Zeile waehlen (dazu oder allein), bis zu ihr aufklappen, zeigen.
unsafe fn waehlen(g: &Gtk, p: P, store: P, it: &mut ZeilenIter, allein: bool) {
    let sel = (g.gtk_tree_view_get_selection)(p);
    if allein && (g.gtk_tree_selection_get_mode)(sel) == 3 {
        // Ein "changed" fuer den ganzen Wechsel, nicht eins fuer "keine" dazwischen.
        // (Bei nur einer Zeile ersetzt select_iter die Auswahl ohnehin.)
        let signal = (g.g_signal_lookup)(c"changed".as_ptr(), typ_von(sel));
        (g.g_signal_handlers_block_matched)(sel, 1 /* SIGNAL */, signal, 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        (g.gtk_tree_selection_unselect_all)(sel);
        (g.g_signal_handlers_unblock_matched)(sel, 1, signal, 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    }
    // bis zur Zeile aufklappen, sie selbst nicht (expand_to_path oeffnete sie mit)
    let pf = pfad(g, store, it);
    if (g.gtk_tree_path_up)(pf) != 0 && (g.gtk_tree_path_get_depth)(pf) > 0 { (g.gtk_tree_view_expand_to_path)(p, pf) }
    (g.gtk_tree_path_free)(pf);
    (g.gtk_tree_selection_select_iter)(sel, ip(it));
    let pf = pfad(g, store, it);
    (g.gtk_tree_view_scroll_to_cell)(p, pf, std::ptr::null_mut(), 0, 0.0, 0.0);
    (g.gtk_tree_path_free)(pf);
}

/// GTK4_SET_SELECTED an einer Tabelle: die Zeile `id` allein, -1 = keine.
pub(crate) fn auswahl_setzen(r: &Ruf, g: &Gtk, p: P, id: i64) -> Result<(), Fehler> {
    let (_, _, store, _) = kopf(r)?;
    unsafe {
        if id < 0 { (g.gtk_tree_selection_unselect_all)((g.gtk_tree_view_get_selection)(p)); return Ok(()); }
        let mut it = zeile(r, p, id)?;
        waehlen(g, p, store, &mut it, true);
    }
    Ok(())
}

pub(crate) fn select(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, _) = kopf(r)?;
    let mut it = zeile(r, p, r.ganz(1)?)?;
    let an = if r.anzahl() > 2 { r.schalter(2)? } else { true };
    unsafe {
        if an { waehlen(g, p, store, &mut it, false) }
        else { (g.gtk_tree_selection_unselect_iter)((g.gtk_tree_view_get_selection)(p), ip(&mut it)) }
    }
    Ok(())
}

pub(crate) fn selection(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, _, _) = kopf(r)?;
    let ids = unsafe { auswahl(g, p) };
    let werte: Vec<Wert> = ids.into_iter().map(Wert::Ganz).collect();
    r.gib_feld(typ::INTEGER, &werte)
}

pub(crate) fn sort(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, _, store, spalten) = kopf(r)?;
    let s = if r.ganz(1)? < 0 { UNSORTIERT } else { spalte(r, 1, spalten)? as c_int };
    let ab = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    unsafe { (g.gtk_tree_sortable_set_sort_column_id)(store, s, ab as c_int) };
    Ok(())
}

// ------------------------------------------------------------ bearbeiten

unsafe extern "C" fn bearbeitet(_z: P, pfad: *const c_char, text: *const c_char, daten: P) {
    let Some(g) = GTK.get() else { return };
    let b = &*(daten as *const Bearbeitung);
    let Some((store, spalten, v)) = TABELLEN.with(|t| {
        let t = t.borrow();
        let tab = t.get(&(b.tabelle as usize))?;
        Some((tab.store, tab.spalten, tab.bearbeiten.get(&b.spalte)?.clone()))
    }) else { return };
    let mut it = neuer_iter();
    if (g.gtk_tree_model_get_iter_from_string)(store, ip(&mut it), pfad) == 0 { return; }
    let id = id_lesen(g, store, ip(&mut it), spalten);
    text_setzen(g, store, &mut it, b.spalte, CStr::from_ptr(text));
    BEARBEITET.with(|e| e.set((id, b.spalte as i64)));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(&v)));
}

unsafe extern "C" fn bearbeitung_frei(daten: P, _c: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Bearbeitung)) }
}

pub(crate) fn editable(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, _, spalten) = kopf(r)?;
    let s = spalte(r, 1, spalten)?;
    let ziel = ziel(r, 2)?;
    let aus = matches!(&ziel, Ziel::Kennwort(t) if t.is_empty());
    let z = TABELLEN.with(|t| {
        let mut t = t.borrow_mut();
        let tab = t.get_mut(&(p as usize)).expect("kopf");
        if aus { tab.bearbeiten.remove(&s); }
        else { tab.bearbeiten.insert(s, std::rc::Rc::new(Verbindung { signal: "edited".into(), ziel, objekt: p })); }
        tab.zeichner[s]
    });
    unsafe {
        let mut v = GValue { typ: 0, daten: [0; 2] };
        let pv = &mut v as *mut GValue as P;
        (g.g_value_init)(pv, T_BOOLEAN);
        (g.g_value_set_boolean)(pv, (!aus) as GBool);
        (g.g_object_set_property)(z, c"editable".as_ptr(), pv);
        (g.g_value_unset)(pv);
        if !aus && (g.g_object_get_data)(z, c"dh-bearbeitet".as_ptr()).is_null() {
            (g.g_object_set_data)(z, c"dh-bearbeitet".as_ptr(), 1 as P);
            let b = Box::into_raw(Box::new(Bearbeitung { tabelle: p, spalte: s }));
            (g.g_signal_connect_data)(z, c"edited".as_ptr(), bearbeitet as *const () as P, b as P,
                                      bearbeitung_frei as *const () as P, 0);
        }
    }
    Ok(())
}

/// Wie eine Eingabe in der Zelle: das Signal "edited" des Zeichners mit dem
/// Pfad der Zeile, durch denselben Weg wie eine echte Bearbeitung.
pub(crate) fn edit_send(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, p, store, spalten) = kopf(r)?;
    let mut it = zeile(r, p, r.ganz(1)?)?;
    let s = spalte(r, 2, spalten)?;
    let t = c_text(r, r.text(3)?)?;
    let Some(z) = TABELLEN.with(|t| t.borrow().get(&(p as usize)).and_then(|tab| tab.bearbeiten.contains_key(&s).then(|| tab.zeichner[s])))
    else { return Err(r.fehler(&format!("die Spalte {} ist nicht bearbeitbar -- erst GTK4_TABLE_EDITABLE", s))) };
    unsafe {
        let pf = pfad(g, store, &mut it);
        let text = (g.gtk_tree_path_to_string)(pf);
        (g.gtk_tree_path_free)(pf);
        (g.g_signal_emit_by_name)(z, c"edited".as_ptr(), text, t.as_ptr());
        (g.g_free)(text as P);
    }
    Ok(())
}

pub(crate) fn edited_row(r: &mut Ruf) -> Result<(), Fehler> {
    gtk(r)?;
    r.gib_ganz(BEARBEITET.with(|e| e.get().0));
    Ok(())
}

pub(crate) fn edited_column(r: &mut Ruf) -> Result<(), Fehler> {
    gtk(r)?;
    r.gib_ganz(BEARBEITET.with(|e| e.get().1));
    Ok(())
}
