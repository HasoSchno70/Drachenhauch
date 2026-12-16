//! Bilder im Textbereich: ueber einer Zeile, ohne dass sich am Text etwas
//! aendert -- wie im Modul gtk.
//!
//! GTK kennt Bilder im Text nur als eigenes Zeichen im Puffer
//! (`gtk_text_buffer_insert_paintable`). Dann stimmen die Stellen nicht mehr
//! mit dem Text des Programms ueberein, und das Bild wandert mit in den
//! Verlauf. Hier bleibt der Text, wie er ist: eine Auszeichnung
//! (`pixels-above-lines`) schafft ueber der Zeile Platz, und das Bild ist
//! eine kleine Zeichenflaeche, die als Overlay-Kind des Textbereichs dort
//! liegt (`gtk_text_view_add_overlay`, in Pufferkoordinaten). GTK 4 hat kein
//! "draw" mehr, an dem das Modul nach dem Text malen koennte; dafuer fuehrt
//! es die Lage nach, wenn sich Text, Auszeichnungen oder Groesse aendern
//! (ein Bild lang, `gtk_widget_add_tick_callback`). Eine Marke haelt die
//! Zeile fest, waehrend davor geschrieben wird. Ein Overlay-Kind nimmt
//! GTK 4.14 nicht wieder heraus (`gtk_text_view_remove` kennt nur verankerte
//! Kinder): eine Zeichenflaeche, deren Bild geht, wartet verborgen auf das
//! naechste.
//!
//! Ein Bild gilt, solange seine Zeile die Auszeichnung traegt -- loescht
//! jemand die Zeile oder nimmt das Programm alle Auszeichnungen ab
//! (`GTK4_TEXT_TAG_REMOVE`), ist es weg, bis das Programm es neu setzt.

use super::puffer::{iter_bei, neuer_iter, punkt, stelle, stelle_von, textbereich, zeiger};
use super::*;
use std::rc::Rc;

/// Luft ueber und unter dem Bild.
const OBEN: c_int = 12;
const UNTEN: c_int = 8;
/// So viele verkleinerte Bilder bleiben geladen: nach jedem Tastendruck
/// setzt ein Programm dieselben wieder.
const VORRAT: usize = 48;
/// So viele Hoehen duerfen als Auszeichnung herumliegen, bevor aufgeraeumt wird.
const HOEHEN: usize = 24;

/// Das verkleinerte Bild; es haelt seine Referenz.
struct Punkte(P);
impl Drop for Punkte {
    fn drop(&mut self) { if let Some(g) = GTK.get() { unsafe { (g.g_object_unref)(self.0) } } }
}

/// Datei samt Alter und Groesse, Breite und Hoehe in Geraetepunkten.
type Kennung = (String, u64, u128, c_int, c_int);

/// Ein Bild: seine Zeile (Marke), die Auszeichnung, die Zeichenflaeche und
/// wo sie zuletzt lag (Pufferkoordinaten, sichtbar).
struct Bild { marke: P, tag: P, flaeche: P, breit: c_int, hoch: c_int, lag: Cell<(c_int, c_int, bool)> }

#[derive(Default)]
struct Ansicht { bilder: Vec<Bild>, hoehen: Vec<(c_int, P)>, frei: Vec<P>, takt: Cell<bool> }

thread_local! {
    static ANSICHTEN: RefCell<HashMap<usize, Ansicht>> = RefCell::new(HashMap::new());
    static GELADEN: RefCell<Vec<(Kennung, Rc<Punkte>)>> = const { RefCell::new(Vec::new()) };
}

fn laden(r: &Ruf, g: &Gtk, pfad: &str, b: c_int, h: c_int) -> Result<Rc<Punkte>, Fehler> {
    let (gross, alter) = std::fs::metadata(pfad)
        .map(|m| (m.len(), m.modified().ok().and_then(|z| z.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0)))
        .unwrap_or((0, 0));
    let k: Kennung = (pfad.to_string(), gross, alter, b, h);
    if let Some(p) = GELADEN.with(|v| {
        let mut v = v.borrow_mut();
        let i = v.iter().position(|(x, _)| *x == k)?;
        let e = v.remove(i);
        let p = e.1.clone();
        v.push(e);                      // das juengste steht hinten
        Some(p)
    }) { return Ok(p); }
    let c = c_text(r, pfad)?;
    let mut fehler: P = std::ptr::null_mut();
    let p = unsafe { (g.gdk_pixbuf_new_from_file_at_scale)(c.as_ptr(), b, h, 0, &mut fehler) };
    if p.is_null() {
        let e = unsafe { gerror(g, fehler) };
        return Err(r.fehler(&format!("'{}' laesst sich nicht als Bild laden ({})", pfad, e)));
    }
    let p = Rc::new(Punkte(p));
    GELADEN.with(|v| {
        let mut v = v.borrow_mut();
        v.push((k, p.clone()));
        if v.len() > VORRAT { v.remove(0); }
    });
    Ok(p)
}

// ------------------------------------------------------------ die Zeichenflaeche

unsafe extern "C" fn malen(_f: P, cr: P, b: c_int, _h: c_int, daten: P) {
    let Some(g) = GTK.get() else { return };
    let punkte = &*(daten as *const Rc<Punkte>);
    // auf feinen Bildschirmen hat das Bild mehr Punkte als Platz
    let fein = (g.gdk_pixbuf_get_width)(punkte.0).max(1);
    (g.cairo_save)(cr);
    (g.cairo_scale)(cr, b as f64 / fein as f64, b as f64 / fein as f64);
    (g.gdk_cairo_set_source_pixbuf)(cr, punkte.0, 0.0, 0.0);
    (g.cairo_paint)(cr);
    (g.cairo_restore)(cr);
}

unsafe extern "C" fn punkte_frei(daten: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Rc<Punkte>)) }
}

/// Die Zeichenflaeche eines Bilds: eine wartende oder eine neue; sie liegt
/// sichtbar bei (x, y).
unsafe fn flaeche(g: &Gtk, ansicht: P, frei: &mut Vec<P>, punkte: Rc<Punkte>, breit: c_int, hoch: c_int, x: c_int, y: c_int) -> P {
    let f = match frei.pop() {
        Some(f) => {
            (g.gtk_text_view_move_overlay)(ansicht, f, x, y);
            (g.gtk_widget_set_visible)(f, 1);
            f
        }
        None => {
            let f = (g.gtk_drawing_area_new)();
            // ein Bild nimmt keine Klicks: die gehoeren dem Text darunter
            (g.gtk_widget_set_can_target)(f, 0);
            (g.gtk_text_view_add_overlay)(ansicht, f, x, y);
            f
        }
    };
    (g.gtk_drawing_area_set_content_width)(f, breit);
    (g.gtk_drawing_area_set_content_height)(f, hoch);
    // das vorige Bild gibt GTK dabei frei (punkte_frei)
    let d = Box::into_raw(Box::new(punkte));
    (g.gtk_drawing_area_set_draw_func)(f, malen as *const () as P, d as P, punkte_frei as *const () as P);
    (g.gtk_widget_queue_draw)(f);
    f
}

// ------------------------------------------------------------ Lage nachfuehren

/// Einmal je Textbereich: was die Lage der Bilder verschieben kann, fuehrt
/// sie im naechsten Bild nach; und mit dem Textbereich geht alles.
unsafe fn anbinden(g: &Gtk, ansicht: P) {
    let marke = c"dh-blattbild";
    if !(g.g_object_get_data)(ansicht, marke.as_ptr()).is_null() { return; }
    (g.g_object_set_data)(ansicht, marke.as_ptr(), 1 as P);
    ANSICHTEN.with(|a| a.borrow_mut().insert(ansicht as usize, Ansicht::default()));
    let puffer = (g.gtk_text_view_get_buffer)(ansicht);
    // Text, Auszeichnungen; die Rollbalken aendern sich, wenn GTK Zeilen neu
    // vermessen oder die Breite neu verteilt hat
    const DANACH: c_int = 1 | 2;        // G_CONNECT_AFTER | G_CONNECT_SWAPPED
    for (o, s) in [(puffer, c"changed"), (puffer, c"apply-tag"), (puffer, c"remove-tag"),
                   ((g.gtk_scrollable_get_hadjustment)(ansicht), c"changed"),
                   ((g.gtk_scrollable_get_vadjustment)(ansicht), c"changed")] {
        if o.is_null() { continue; }
        (g.g_signal_connect_data)(o, s.as_ptr(), anstossen as *const () as P, ansicht, std::ptr::null_mut(), DANACH);
    }
    (g.g_signal_connect_data)(ansicht, c"destroy".as_ptr(), zerstoert as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
}

unsafe extern "C" fn zerstoert(ansicht: P, _d: P) {
    let _ = ANSICHTEN.try_with(|a| a.try_borrow_mut().map(|mut a| a.remove(&(ansicht as usize))));
}

/// Im naechsten Bild die Lage nachfuehren (einmal, auch bei vielen Anstoessen).
unsafe extern "C" fn anstossen(ansicht: P) {
    let Some(g) = GTK.get() else { return };
    let schon = ANSICHTEN.with(|a| a.try_borrow().ok().and_then(|a| a.get(&(ansicht as usize)).map(|s| s.takt.replace(true))));
    if schon != Some(false) { return; }
    (g.gtk_widget_add_tick_callback)(ansicht, im_takt as *const () as P, std::ptr::null_mut(), std::ptr::null_mut());
}

unsafe extern "C" fn im_takt(ansicht: P, _uhr: P, _d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    ANSICHTEN.with(|a| {
        if let Some(s) = a.try_borrow().ok().as_ref().and_then(|a| a.get(&(ansicht as usize))) { s.takt.set(false) }
    });
    nachfuehren(g, ansicht);
    0 // G_SOURCE_REMOVE
}

/// Die Zeile (Anfang) des Bilds.
unsafe fn zeilenanfang(g: &Gtk, it: &mut TextIter) { (g.gtk_text_iter_set_line_offset)(zeiger(it), 0); }

/// Wo das Bild im Textbereich liegt: (x, y in Pufferkoordinaten, Stelle der
/// Zeile). None = seine Zeile traegt die Auszeichnung nicht mehr.
unsafe fn lage(g: &Gtk, ansicht: P, b: &Bild) -> Option<(c_int, c_int, i64)> {
    let puffer = (g.gtk_text_view_get_buffer)(ansicht);
    let mut it = neuer_iter();
    (g.gtk_text_buffer_get_iter_at_mark)(puffer, zeiger(&mut it), b.marke);
    zeilenanfang(g, &mut it);
    if (g.gtk_text_iter_has_tag)(zeiger(&mut it), b.tag) == 0 { return None; }
    let (mut y, mut h) = (0, 0);
    (g.gtk_text_view_get_line_yrange)(ansicht, zeiger(&mut it), &mut y, &mut h);
    let (links, rechts) = ((g.gtk_text_view_get_left_margin)(ansicht), (g.gtk_text_view_get_right_margin)(ansicht));
    let platz = (g.gtk_widget_get_width)(ansicht) - links - rechts;
    Some((links + ((platz - b.breit) / 2).max(0), y + OBEN, stelle_von(g, zeiger(&mut it))))
}

/// Jede Zeichenflaeche an ihre Zeile; ohne Auszeichnung unsichtbar.
unsafe fn nachfuehren(g: &Gtk, ansicht: P) {
    ANSICHTEN.with(|a| {
        let Ok(a) = a.try_borrow() else { return };
        let Some(a) = a.get(&(ansicht as usize)) else { return };
        for b in &a.bilder {
            let jetzt = match lage(g, ansicht, b) { Some((x, y, _)) => (x, y, true), None => (b.lag.get().0, b.lag.get().1, false) };
            if jetzt == b.lag.get() { continue; }
            if (jetzt.0, jetzt.1) != (b.lag.get().0, b.lag.get().1) { (g.gtk_text_view_move_overlay)(ansicht, b.flaeche, jetzt.0, jetzt.1) }
            if jetzt.2 != b.lag.get().2 { (g.gtk_widget_set_visible)(b.flaeche, jetzt.2 as GBool) }
            b.lag.set(jetzt);
        }
    });
}

/// Was zu dem Textbereich gehoert, waehrend daran gearbeitet wird: eine
/// Auszeichnung zu setzen kann eine Funktion des Programms rufen, und die
/// darf wieder Bilder setzen.
fn herausnehmen(ansicht: P) -> Ansicht {
    ANSICHTEN.with(|a| a.borrow_mut().get_mut(&(ansicht as usize)).map(|s| Ansicht {
        bilder: std::mem::take(&mut s.bilder), hoehen: std::mem::take(&mut s.hoehen),
        frei: std::mem::take(&mut s.frei), takt: Cell::new(s.takt.get()),
    }).unwrap_or_default())
}
fn zuruecklegen(ansicht: P, mut s: Ansicht) {
    ANSICHTEN.with(|a| {
        let mut a = a.borrow_mut();
        let Some(da) = a.get_mut(&(ansicht as usize)) else { return };
        s.bilder.append(&mut da.bilder);
        s.hoehen.append(&mut da.hoehen);
        s.frei.append(&mut da.frei);
        da.bilder = s.bilder;
        da.hoehen = s.hoehen;
        da.frei = s.frei;
    });
}

/// Die Auszeichnung, die ueber einer Zeile `hoch` Punkte Platz schafft.
unsafe fn platz_tag(g: &Gtk, puffer: P, a: &mut Ansicht, hoch: c_int) -> P {
    if let Some((_, t)) = a.hoehen.iter().find(|(h, _)| *h == hoch) { return *t; }
    let tafel = (g.gtk_text_buffer_get_tag_table)(puffer);
    let t = (g.gtk_text_tag_new)(std::ptr::null());
    (g.gtk_text_tag_table_add)(tafel, t);
    (g.g_object_unref)(t);              // die Tafel haelt ihn
    let mut w = GValue { typ: 0, daten: [0; 2] };
    let w = &mut w as *mut GValue as P;
    (g.g_value_init)(w, T_INT);
    (g.g_value_set_int)(w, OBEN + hoch + UNTEN);
    (g.g_object_set_property)(t, c"pixels-above-lines".as_ptr(), w);
    (g.g_value_unset)(w);
    a.hoehen.push((hoch, t));
    t
}

unsafe fn weg(g: &Gtk, puffer: P, frei: &mut Vec<P>, b: &Bild, a: &mut TextIter, e: &mut TextIter) {
    (g.gtk_text_buffer_remove_tag)(puffer, b.tag, zeiger(a), zeiger(e));
    (g.gtk_text_buffer_delete_mark)(puffer, b.marke);
    (g.gtk_widget_set_visible)(b.flaeche, 0);
    frei.push(b.flaeche);
}

// ------------------------------------------------------------ Befehle

/// GTK4_TEXT_IMAGE_SET(widget, pos, path, width, height)
pub(crate) fn set(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let pos = stelle(r, g, puffer, 1, true)?;
    let pfad = r.text(2)?;
    let (breit, hoch) = (r.ganz(3)?, r.ganz(4)?);
    for (name, n) in [("width", breit), ("height", hoch)] {
        if !(1..=8192).contains(&n) { return Err(r.fehler(&format!("{} muss zwischen 1 und 8192 liegen, nicht {}", name, n))); }
    }
    let (breit, hoch) = (breit as c_int, hoch as c_int);
    let fein = unsafe { (g.gtk_widget_get_scale_factor)(ansicht) }.clamp(1, 4);
    let punkte = laden(r, g, pfad, breit * fein, hoch * fein)?;
    unsafe {
        anbinden(g, ansicht);
        let (mut a, mut e) = (neuer_iter(), neuer_iter());
        iter_bei(g, puffer, pos, &mut a);
        zeilenanfang(g, &mut a);
        let hier = stelle_von(g, zeiger(&mut a));
        iter_bei(g, puffer, hier as c_int, &mut e);
        (g.gtk_text_iter_forward_line)(zeiger(&mut e));
        let mut s = herausnehmen(ansicht);
        // je Zeile eines: das neue tritt an die Stelle des alten
        s.bilder.retain(|b| {
            let mut it = neuer_iter();
            (g.gtk_text_buffer_get_iter_at_mark)(puffer, zeiger(&mut it), b.marke);
            zeilenanfang(g, &mut it);
            // ... und eines ohne Auszeichnung ist keins mehr
            if stelle_von(g, zeiger(&mut it)) != hier && (g.gtk_text_iter_has_tag)(zeiger(&mut it), b.tag) != 0 { return true; }
            weg(g, puffer, &mut s.frei, b, &mut a, &mut e);
            false
        });
        let tag = platz_tag(g, puffer, &mut s, hoch);
        // obenauf: auch die Auszeichnungen des Programms nennen Abstaende, und
        // eine spaeter angelegte gewaenne sonst
        let tafel = (g.gtk_text_buffer_get_tag_table)(puffer);
        (g.gtk_text_tag_set_priority)(tag, (g.gtk_text_tag_table_get_size)(tafel) - 1);
        (g.gtk_text_buffer_apply_tag)(puffer, tag, zeiger(&mut a), zeiger(&mut e));
        let marke = (g.gtk_text_buffer_create_mark)(puffer, std::ptr::null(), zeiger(&mut a), 0);
        let mut b = Bild { marke, tag, flaeche: std::ptr::null_mut(), breit, hoch, lag: Cell::new((0, 0, true)) };
        let (x, y) = lage(g, ansicht, &b).map(|(x, y, _)| (x, y)).unwrap_or((0, 0));
        b.lag.set((x, y, true));
        b.flaeche = flaeche(g, ansicht, &mut s.frei, punkte, breit, hoch, x, y);
        s.bilder.push(b);
        zuruecklegen(ansicht, s);
        anstossen(ansicht);
    }
    Ok(())
}

/// GTK4_TEXT_IMAGE_CLEAR(widget)
pub(crate) fn clear(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let mut s = herausnehmen(ansicht);
    unsafe {
        let (mut a, mut e) = (neuer_iter(), neuer_iter());
        (g.gtk_text_buffer_get_bounds)(puffer, zeiger(&mut a), zeiger(&mut e));
        let mut frei = std::mem::take(&mut s.frei);
        for b in s.bilder.drain(..) { weg(g, puffer, &mut frei, &b, &mut a, &mut e) }
        s.frei = frei;
        if s.hoehen.len() > HOEHEN {
            let tafel = (g.gtk_text_buffer_get_tag_table)(puffer);
            for (_, t) in s.hoehen.drain(..) { (g.gtk_text_tag_table_remove)(tafel, t); }
        }
    }
    zuruecklegen(ansicht, s);
    Ok(())
}

/// GTK4_TEXT_IMAGE_AT(widget, x = -1, y = -1): der Anfang der Zeile, zu der
/// das Bild unter dem Punkt gehoert, sonst -1.
pub(crate) fn at(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, _) = textbereich(r, 0)?;
    let n = match punkt(r)? {
        None => -1,
        Some((x, y)) => unsafe {
            let (mut bx, mut by) = (0, 0);
            (g.gtk_text_view_window_to_buffer_coords)(ansicht, 1 /* GTK_TEXT_WINDOW_WIDGET */, x, y, &mut bx, &mut by);
            ANSICHTEN.with(|s| {
                let s = s.borrow();
                let Some(s) = s.get(&(ansicht as usize)) else { return -1 };
                s.bilder.iter().find_map(|b| {
                    let (x, y, stelle) = lage(g, ansicht, b)?;
                    (bx >= x && bx < x + b.breit && by >= y && by < y + b.hoch).then_some(stelle)
                }).unwrap_or(-1)
            })
        },
    };
    r.gib_ganz(n);
    Ok(())
}
