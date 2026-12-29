//! Der Textbereich als Puffer: Schreibmarke, Auswahl, Einfuegen, Ersetzen,
//! Rollen, Auszeichnungen (GtkTextTag) und Rueckgaengig/Wiederholen.
//!
//! Stellen zaehlen Zeichen ab 0 -- wie `MID$` und `INSTR` in Drachenhauch,
//! so dass ein Programm im Text sucht und die Fundstelle hier markiert.
//!
//! **Rueckgaengig:** GtkTextView in GTK 3 hat keins. Jeder Textbereich, der
//! ein Handle bekommt, zeichnet auf, was eingefuegt und geloescht wird
//! (Signale "insert-text" und "delete-range" seines Puffers, vor dem
//! eigentlichen Aendern). Was zwischen "begin-user-action" und
//! "end-user-action" geschieht -- ein Tastendruck, Einfuegen aus der
//! Zwischenablage, GTK_TEXT_INSERT --, ist EIN Schritt; Buchstaben, die
//! hintereinander getippt werden, verschmelzen zu einem Wort. Auszeichnungen
//! zeichnet es nicht auf: sie sind Anzeige, das Programm setzt sie nach
//! "changed" neu. GTK_SET_TEXT ist ein neues Dokument und leert den Verlauf.

use super::*;
use std::time::{Duration, Instant};

/// Eine Aenderung: an `pos` (in Zeichen) wurde `text` eingefuegt oder
/// geloescht.
#[derive(Clone)]
struct Aenderung { einfuegen: bool, pos: i64, text: String }

/// Ein Schritt fuer Rueckgaengig: eine oder mehrere Aenderungen.
struct Schritt { teile: Vec<Aenderung>, zeit: Instant }

#[derive(Default)]
struct Verlauf {
    zurueck: Vec<Schritt>,
    vor: Vec<Schritt>,
    /// Tiefe von begin/end-user-action
    tiefe: u32,
    offen: Option<Schritt>,
    /// Rueckgaengig, Wiederholen oder GTK_SET_TEXT aendern gerade selbst.
    sperre: bool,
}

/// So viele Schritte reichen zurueck.
const HOECHSTENS: usize = 2000;
/// Getippte Buchstaben verschmelzen nur, wenn zwischen ihnen weniger liegt.
const PAUSE: Duration = Duration::from_millis(2500);

thread_local! {
    /// Der Verlauf je Puffer (GtkTextBuffer -> Verlauf).
    static VERLAEUFE: RefCell<HashMap<usize, Verlauf>> = RefCell::new(HashMap::new());
}

fn mit_verlauf<T>(puffer: P, f: impl FnOnce(&mut Verlauf) -> T) -> Option<T> {
    VERLAEUFE.with(|v| v.try_borrow_mut().ok().and_then(|mut v| v.get_mut(&(puffer as usize)).map(f)))
}

/// Den Puffer aufzeichnen lassen (einmal je Puffer; die Marke am Objekt
/// zeigt, ob GTK ihn noch kennt -- ein neuer Puffer an derselben Adresse
/// faengt frisch an).
pub(crate) unsafe fn verlauf_anbinden(g: &Gtk, puffer: P) {
    if puffer.is_null() { return; }
    let marke = c"dh-verlauf";
    if !(g.g_object_get_data)(puffer, marke.as_ptr()).is_null() { return; }
    (g.g_object_set_data)(puffer, marke.as_ptr(), 1 as P);
    VERLAEUFE.with(|v| v.borrow_mut().insert(puffer as usize, Verlauf::default()));
    let verbinde = |signal: &CStr, f: *const ()| {
        (g.g_signal_connect_data)(puffer, signal.as_ptr(), f as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
    };
    verbinde(c"insert-text", eingefuegt as *const ());
    verbinde(c"delete-range", geloescht as *const ());
    verbinde(c"begin-user-action", aktion_an as *const ());
    verbinde(c"end-user-action", aktion_aus as *const ());
}

/// Ein neuer Text vom Programm: nicht aufzeichnen, Verlauf leeren.
pub(crate) unsafe fn text_setzen(g: &Gtk, puffer: P, t: &CStr) {
    mit_verlauf(puffer, |v| v.sperre = true);
    (g.gtk_text_buffer_set_text)(puffer, t.as_ptr(), -1);
    mit_verlauf(puffer, |v| { *v = Verlauf::default(); });
}

fn aufzeichnen(puffer: P, a: Aenderung) {
    mit_verlauf(puffer, |v| {
        if v.sperre { return; }
        v.vor.clear();
        if v.tiefe > 0 {
            v.offen.get_or_insert_with(|| Schritt { teile: Vec::new(), zeit: Instant::now() }).teile.push(a);
        } else {
            ablegen(v, Schritt { teile: vec![a], zeit: Instant::now() });
        }
    });
}

/// Einen fertigen Schritt ablegen -- ein einzelner getippter Buchstabe
/// haengt sich an den vorigen, solange es dasselbe Wort ist.
fn ablegen(v: &mut Verlauf, s: Schritt) {
    if s.teile.is_empty() { return; }
    if let Some(vorher) = v.zurueck.last_mut() {
        if verschmelzen(vorher, &s) { return; }
    }
    v.zurueck.push(s);
    if v.zurueck.len() > HOECHSTENS { v.zurueck.remove(0); }
}

fn verschmelzen(vorher: &mut Schritt, s: &Schritt) -> bool {
    if s.teile.len() != 1 || vorher.teile.len() != 1 { return false; }
    if s.zeit.duration_since(vorher.zeit) > PAUSE { return false; }
    let (a, b) = (&mut vorher.teile[0], &s.teile[0]);
    let mut zeichen = b.text.chars();
    let (Some(c), None) = (zeichen.next(), zeichen.next()) else { return false };
    if a.einfuegen != b.einfuegen || c == '\n' { return false; }
    let ende = a.pos + a.text.chars().count() as i64;
    let davor_leer = a.text.chars().last().map(char::is_whitespace).unwrap_or(false);
    let ok = if b.einfuegen {
        // ein Wort, dann sein Leerzeichen -- das naechste Wort ist ein neuer Schritt
        b.pos == ende && !(davor_leer && !c.is_whitespace())
    } else if b.pos + 1 == a.pos {
        true                                   // Rueckschritt
    } else {
        b.pos == a.pos                         // Entfernen nach vorn
    };
    if !ok { return false; }
    if b.einfuegen {
        a.text.push(c);
    } else if b.pos + 1 == a.pos {
        a.text.insert(0, c);
        a.pos = b.pos;
    } else {
        a.text.push(c);
    }
    vorher.zeit = s.zeit;
    true
}

pub(crate) unsafe fn stelle_von(g: &Gtk, iter: P) -> i64 { (g.gtk_text_iter_get_offset)(iter) as i64 }

unsafe extern "C" fn eingefuegt(puffer: P, iter: P, text: *const c_char, laenge: c_int, _d: P) {
    let Some(g) = GTK.get() else { return };
    if text.is_null() || laenge == 0 { return; }
    let bytes = if laenge < 0 { CStr::from_ptr(text).to_bytes() } else { std::slice::from_raw_parts(text as *const u8, laenge as usize) };
    let t = String::from_utf8_lossy(bytes).into_owned();
    aufzeichnen(puffer, Aenderung { einfuegen: true, pos: stelle_von(g, iter), text: t });
}

unsafe extern "C" fn geloescht(puffer: P, a: P, e: P, _d: P) {
    let Some(g) = GTK.get() else { return };
    let t = aus_c_frei(g, (g.gtk_text_buffer_get_text)(puffer, a, e, 1));
    if t.is_empty() { return; }
    let (pa, pe) = (stelle_von(g, a), stelle_von(g, e));
    aufzeichnen(puffer, Aenderung { einfuegen: false, pos: pa.min(pe), text: t });
}

unsafe extern "C" fn aktion_an(puffer: P, _d: P) {
    mit_verlauf(puffer, |v| { if v.tiefe == 0 { v.offen = None; } v.tiefe += 1; });
}

unsafe extern "C" fn aktion_aus(puffer: P, _d: P) {
    mit_verlauf(puffer, |v| {
        v.tiefe = v.tiefe.saturating_sub(1);
        if v.tiefe == 0 {
            if let Some(s) = v.offen.take() { ablegen(v, s); }
        }
    });
}

// ------------------------------------------------------------ Hilfen

/// Textbereich und Puffer am Argument `i`.
pub(crate) fn textbereich(r: &Ruf, i: usize) -> Result<(P, P), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, i)?;
    if art != Art::Textbereich { return Err(falsche_art(r, art, "ist kein Textbereich (GTK_TEXTAREA)")); }
    Ok((p, unsafe { (g.gtk_text_view_get_buffer)(p) }))
}

pub(crate) fn neuer_iter() -> TextIter { TextIter([0; 256]) }
pub(crate) fn zeiger(i: &mut TextIter) -> P { i as *mut TextIter as P }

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
    if t.is_null() { return Err(r.fehler(&format!("keine Auszeichnung '{}' -- erst GTK_TEXT_TAG_SET", name))); }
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

/// Der Punkt aus den Argumenten 1 und 2, ohne sie der des laufenden
/// Mausereignisses: (Art des Fensters im Textbereich, Punkt darin).
pub(crate) fn punkt(r: &Ruf, g: &Gtk, ansicht: P) -> Result<Option<(c_int, c_int, c_int)>, Fehler> {
    let x = if r.anzahl() > 1 { r.ganz(1)? } else { -1 };
    let y = if r.anzahl() > 2 { r.ganz(2)? } else { -1 };
    Ok(if x == -1 && y == -1 {
        unsafe {
            let e = (g.gtk_get_current_event)();
            if e.is_null() { None } else {
                let (mut ex, mut ey) = (0.0f64, 0.0f64);
                let hat = (g.gdk_event_get_coords)(e, &mut ex, &mut ey) != 0;
                let f = (g.gdk_event_get_window)(e);
                let art = if f.is_null() { 0 } else { (g.gtk_text_view_get_window_type)(ansicht, f) };
                (g.gdk_event_free)(e);
                (hat && art > 0).then_some((art, ex as c_int, ey as c_int))
            }
        }
    } else {
        Some((1 /* GTK_TEXT_WINDOW_WIDGET */, x.clamp(-1, 100_000) as c_int, y.clamp(-1, 100_000) as c_int))
    })
}

/// Das Zeichen unter einem Punkt, -1 wenn dort keins steht (hinter dem Ende
/// einer Zeile, unter dem Text, am Rand).
pub(crate) fn pos_at(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, _) = textbereich(r, 0)?;
    let n = match punkt(r, g, ansicht)? {
        None => -1,
        Some((art, x, y)) => unsafe {
            let (mut bx, mut by) = (0, 0);
            (g.gtk_text_view_window_to_buffer_coords)(ansicht, art, x, y, &mut bx, &mut by);
            let mut it = neuer_iter();
            if (g.gtk_text_view_get_iter_at_location)(ansicht, zeiger(&mut it), bx, by) != 0 { stelle_von(g, zeiger(&mut it)) } else { -1 }
        },
    };
    r.gib_ganz(n);
    Ok(())
}

pub(crate) fn get_menu(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, _) = textbereich(r, 0)?;
    let (von, menue) = RECHTSKLICK.with(|m| m.get());
    if menue.is_null() || von != ansicht {
        return Err(r.fehler("das Rechtsklick-Menue gibt es nur, waehrend das Signal \"populate-popup\" dieses Textbereichs laeuft -- GTK_CONNECT(widget, \"populate-popup\", funktion)"));
    }
    neues(r, g, menue)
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

/// Die Auswahl an die Stelle `pos`, als ein Schritt fuer Rueckgaengig; die
/// Schreibmarke steht danach hinter ihr, nichts ist mehr ausgewaehlt.
/// FALSE = es gibt nichts zu verschieben (keine Auswahl, oder `pos` liegt darin).
pub(crate) unsafe fn auswahl_verschieben(g: &Gtk, puffer: P, pos: i64) -> bool {
    let (a, e) = auswahl(g, puffer);
    if a == e || (pos >= a && pos <= e) { return false; }
    let n = e - a;
    (g.gtk_text_buffer_begin_user_action)(puffer);
    let (mut ia, mut ie, mut ip) = (neuer_iter(), neuer_iter(), neuer_iter());
    iter_bei(g, puffer, a as c_int, &mut ia);
    iter_bei(g, puffer, e as c_int, &mut ie);
    iter_bei(g, puffer, pos as c_int, &mut ip);
    // samt den Auszeichnungen
    (g.gtk_text_buffer_insert_range)(puffer, zeiger(&mut ip), zeiger(&mut ia), zeiger(&mut ie));
    let schub = if pos <= a { n } else { 0 };
    iter_bei(g, puffer, (a + schub) as c_int, &mut ia);
    iter_bei(g, puffer, (e + schub) as c_int, &mut ie);
    (g.gtk_text_buffer_delete)(puffer, zeiger(&mut ia), zeiger(&mut ie));
    iter_bei(g, puffer, (if pos <= a { pos + n } else { pos }) as c_int, &mut ip);
    (g.gtk_text_buffer_place_cursor)(puffer, zeiger(&mut ip));
    (g.gtk_text_buffer_end_user_action)(puffer);
    true
}

pub(crate) fn move_selection(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let pos = stelle(r, g, puffer, 1, true)?;
    unsafe { if auswahl_verschieben(g, puffer, pos as i64) { marke_zeigen(g, ansicht, puffer) } }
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

/// Eine Aenderung anwenden (`vorwaerts`) oder zuruecknehmen; liefert, wo
/// die Schreibmarke danach steht.
unsafe fn anwenden(g: &Gtk, puffer: P, a: &Aenderung, vorwaerts: bool) -> c_int {
    let laenge = a.text.chars().count() as c_int;
    let pos = a.pos as c_int;
    let (mut ia, mut ie) = (neuer_iter(), neuer_iter());
    if a.einfuegen == vorwaerts {
        iter_bei(g, puffer, pos, &mut ia);
        (g.gtk_text_buffer_insert)(puffer, zeiger(&mut ia), a.text.as_ptr() as *const c_char, a.text.len() as c_int);
        pos + laenge
    } else {
        iter_bei(g, puffer, pos, &mut ia);
        iter_bei(g, puffer, pos + laenge, &mut ie);
        (g.gtk_text_buffer_delete)(puffer, zeiger(&mut ia), zeiger(&mut ie));
        pos
    }
}

fn zurueck_oder_vor(r: &mut Ruf, rueckwaerts: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let schritt = mit_verlauf(puffer, |v| {
        let s = if rueckwaerts { v.zurueck.pop() } else { v.vor.pop() };
        if s.is_some() { v.sperre = true; }
        s
    }).flatten();
    let Some(s) = schritt else { r.gib_bool(false); return Ok(()) };
    unsafe {
        let mut marke = 0;
        if rueckwaerts {
            for a in s.teile.iter().rev() { marke = anwenden(g, puffer, a, false); }
        } else {
            for a in s.teile.iter() { marke = anwenden(g, puffer, a, true); }
        }
        let mut it = neuer_iter();
        iter_bei(g, puffer, marke, &mut it);
        (g.gtk_text_buffer_place_cursor)(puffer, zeiger(&mut it));
        marke_zeigen(g, ansicht, puffer);
    }
    mit_verlauf(puffer, |v| {
        v.sperre = false;
        // ein Wiederholen schliesst nicht an das Tippen davor an
        let s = Schritt { teile: s.teile, zeit: Instant::now().checked_sub(PAUSE * 2).unwrap_or_else(Instant::now) };
        if rueckwaerts { v.vor.push(s) } else { v.zurueck.push(s) }
    });
    r.gib_bool(true);
    Ok(())
}

pub(crate) fn undo(r: &mut Ruf) -> Result<(), Fehler> { zurueck_oder_vor(r, true) }
pub(crate) fn redo(r: &mut Ruf) -> Result<(), Fehler> { zurueck_oder_vor(r, false) }

pub(crate) fn can_undo(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, puffer) = textbereich(r, 0)?;
    r.gib_bool(mit_verlauf(puffer, |v| !v.zurueck.is_empty()).unwrap_or(false));
    Ok(())
}

pub(crate) fn can_redo(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, puffer) = textbereich(r, 0)?;
    r.gib_bool(mit_verlauf(puffer, |v| !v.vor.is_empty()).unwrap_or(false));
    Ok(())
}

pub(crate) fn undo_clear(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, puffer) = textbereich(r, 0)?;
    mit_verlauf(puffer, |v| { v.zurueck.clear(); v.vor.clear(); v.offen = None; });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tippen(v: &mut Verlauf, pos: i64, t: &str) {
        ablegen(v, Schritt { teile: vec![Aenderung { einfuegen: true, pos, text: t.into() }], zeit: Instant::now() });
    }

    #[test]
    fn woerter_verschmelzen_leerzeichen_trennt() {
        let mut v = Verlauf::default();
        for (i, c) in "Hallo Welt".chars().enumerate() { tippen(&mut v, i as i64, &c.to_string()); }
        let texte: Vec<_> = v.zurueck.iter().map(|s| s.teile[0].text.clone()).collect();
        assert_eq!(texte, vec!["Hallo ", "Welt"]);
    }

    #[test]
    fn zeilenende_und_luecke_trennen() {
        let mut v = Verlauf::default();
        tippen(&mut v, 0, "a");
        tippen(&mut v, 1, "\n");
        tippen(&mut v, 2, "b");
        tippen(&mut v, 7, "c");    // woanders weiter
        assert_eq!(v.zurueck.len(), 4);
    }

    #[test]
    fn rueckschritt_und_entfernen_verschmelzen() {
        let mut v = Verlauf::default();
        let weg = |v: &mut Verlauf, pos: i64, t: &str| ablegen(v, Schritt { teile: vec![Aenderung { einfuegen: false, pos, text: t.into() }], zeit: Instant::now() });
        weg(&mut v, 4, "o");
        weg(&mut v, 3, "l");
        weg(&mut v, 2, "l");
        assert_eq!(v.zurueck.len(), 1);
        assert_eq!((v.zurueck[0].teile[0].pos, v.zurueck[0].teile[0].text.as_str()), (2, "llo"));
        weg(&mut v, 0, "H");
        weg(&mut v, 0, "a");
        assert_eq!(v.zurueck.len(), 2);
        assert_eq!(v.zurueck[1].teile[0].text, "Ha");
    }

    #[test]
    fn mehrere_zeichen_auf_einmal_verschmelzen_nicht() {
        let mut v = Verlauf::default();
        tippen(&mut v, 0, "a");
        tippen(&mut v, 1, "bc");
        assert_eq!(v.zurueck.len(), 2);
    }
}
