//! Bilder im Textbereich: ueber einer Zeile gezeichnet, ohne dass sich am
//! Text etwas aendert.
//!
//! GTK kennt Bilder im Text nur als eigenes Zeichen im Puffer
//! (`gtk_text_buffer_insert_pixbuf`). Dann stimmen die Stellen nicht mehr mit
//! dem Text des Programms ueberein, und das Bild wandert mit in den Verlauf.
//! Hier bleibt der Text, wie er ist: eine Auszeichnung (`pixels-above-lines`)
//! schafft ueber der Zeile Platz, und nach dem Zeichnen des Textes malt der
//! Rueckruf von "draw" das Bild hinein. Eine Marke haelt die Zeile fest,
//! waehrend davor geschrieben wird.
//!
//! Ein Bild gilt, solange seine Zeile die Auszeichnung traegt -- loescht
//! jemand die Zeile oder nimmt das Programm alle Auszeichnungen ab
//! (`GTK_TEXT_TAG_REMOVE`), ist es weg, bis das Programm es neu setzt.

use super::puffer::{iter_bei, neuer_iter, punkt, stelle, stelle_von, textbereich, zeiger};
use super::*;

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

struct Bild { marke: P, punkte: std::rc::Rc<Punkte>, breit: c_int, hoch: c_int, tag: P }

#[derive(Default)]
struct Ansicht { bilder: Vec<Bild>, hoehen: Vec<(c_int, P)> }

thread_local! {
    static ANSICHTEN: RefCell<HashMap<usize, Ansicht>> = RefCell::new(HashMap::new());
    static GELADEN: RefCell<Vec<(Kennung, std::rc::Rc<Punkte>)>> = const { RefCell::new(Vec::new()) };
}

fn laden(r: &Ruf, g: &Gtk, pfad: &str, b: c_int, h: c_int) -> Result<std::rc::Rc<Punkte>, Fehler> {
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
    let p = std::rc::Rc::new(Punkte(p));
    GELADEN.with(|v| {
        let mut v = v.borrow_mut();
        v.push((k, p.clone()));
        if v.len() > VORRAT { v.remove(0); }
    });
    Ok(p)
}

/// Einmal je Textbereich: nach ihm zeichnen, und mit ihm gehen.
unsafe fn anbinden(g: &Gtk, ansicht: P) {
    let marke = c"dh-blattbild";
    if !(g.g_object_get_data)(ansicht, marke.as_ptr()).is_null() { return; }
    (g.g_object_set_data)(ansicht, marke.as_ptr(), 1 as P);
    ANSICHTEN.with(|a| a.borrow_mut().insert(ansicht as usize, Ansicht::default()));
    const DANACH: c_int = 1;            // G_CONNECT_AFTER
    (g.g_signal_connect_data)(ansicht, c"draw".as_ptr(), zeichnen as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), DANACH);
    (g.g_signal_connect_data)(ansicht, c"destroy".as_ptr(), zerstoert as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
}

unsafe extern "C" fn zerstoert(ansicht: P, _d: P) {
    let _ = ANSICHTEN.try_with(|a| a.try_borrow_mut().map(|mut a| a.remove(&(ansicht as usize))));
}

/// Was zu dem Textbereich gehoert, waehrend daran gearbeitet wird: eine
/// Auszeichnung zu setzen kann eine Funktion des Programms rufen, und die
/// darf wieder Bilder setzen.
fn herausnehmen(ansicht: P) -> Ansicht {
    ANSICHTEN.with(|a| a.borrow_mut().get_mut(&(ansicht as usize)).map(std::mem::take).unwrap_or_default())
}
fn zuruecklegen(ansicht: P, mut s: Ansicht) {
    ANSICHTEN.with(|a| {
        let mut a = a.borrow_mut();
        let Some(da) = a.get_mut(&(ansicht as usize)) else { return };
        s.bilder.append(&mut da.bilder);
        s.hoehen.append(&mut da.hoehen);
        *da = s;
    });
}

/// Der Anfang der Zeile, in der `it` steht.
unsafe fn zeilenanfang(g: &Gtk, it: &mut TextIter) { (g.gtk_text_iter_set_line_offset)(zeiger(it), 0); }

/// Wo das Bild im Textbereich liegt: (x, y, Stelle der Zeile). None = seine
/// Zeile gibt es nicht mehr.
unsafe fn lage(g: &Gtk, ansicht: P, b: &Bild) -> Option<(c_int, c_int, i64)> {
    let puffer = (g.gtk_text_view_get_buffer)(ansicht);
    let mut it = neuer_iter();
    (g.gtk_text_buffer_get_iter_at_mark)(puffer, zeiger(&mut it), b.marke);
    zeilenanfang(g, &mut it);
    if (g.gtk_text_iter_has_tag)(zeiger(&mut it), b.tag) == 0 { return None; }
    let (mut y, mut h, mut wx, mut wy) = (0, 0, 0, 0);
    (g.gtk_text_view_get_line_yrange)(ansicht, zeiger(&mut it), &mut y, &mut h);
    (g.gtk_text_view_buffer_to_window_coords)(ansicht, 1 /* GTK_TEXT_WINDOW_WIDGET */, 0, y, &mut wx, &mut wy);
    let (links, rechts) = ((g.gtk_text_view_get_left_margin)(ansicht), (g.gtk_text_view_get_right_margin)(ansicht));
    let platz = (g.gtk_widget_get_allocated_width)(ansicht) - links - rechts;
    Some((wx + links + ((platz - b.breit) / 2).max(0), wy + OBEN, stelle_von(g, zeiger(&mut it))))
}

unsafe extern "C" fn zeichnen(ansicht: P, cr: P, _d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    let hoehe = (g.gtk_widget_get_allocated_height)(ansicht);
    ANSICHTEN.with(|a| {
        let Ok(a) = a.try_borrow() else { return };
        let Some(a) = a.get(&(ansicht as usize)) else { return };
        for b in &a.bilder {
            let Some((x, y, _)) = lage(g, ansicht, b) else { continue };
            if y >= hoehe || y + b.hoch <= 0 { continue; }
            (g.cairo_save)(cr);
            (g.cairo_translate)(cr, x as f64, y as f64);
            // auf feinen Bildschirmen hat das Bild mehr Punkte als Platz
            let fein = (g.gdk_pixbuf_get_width)(b.punkte.0).max(1);
            (g.cairo_scale)(cr, b.breit as f64 / fein as f64, b.breit as f64 / fein as f64);
            (g.gdk_cairo_set_source_pixbuf)(cr, b.punkte.0, 0.0, 0.0);
            (g.cairo_paint)(cr);
            (g.cairo_restore)(cr);
        }
    });
    0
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

/// GTK_TEXT_IMAGE_SET(widget, pos, path, width, height)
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
            (g.gtk_text_buffer_remove_tag)(puffer, b.tag, zeiger(&mut a), zeiger(&mut e));
            (g.gtk_text_buffer_delete_mark)(puffer, b.marke);
            false
        });
        let tag = platz_tag(g, puffer, &mut s, hoch);
        // obenauf: auch die Auszeichnungen des Programms nennen Abstaende, und
        // eine spaeter angelegte gewaenne sonst
        let tafel = (g.gtk_text_buffer_get_tag_table)(puffer);
        (g.gtk_text_tag_set_priority)(tag, (g.gtk_text_tag_table_get_size)(tafel) - 1);
        (g.gtk_text_buffer_apply_tag)(puffer, tag, zeiger(&mut a), zeiger(&mut e));
        let marke = (g.gtk_text_buffer_create_mark)(puffer, std::ptr::null(), zeiger(&mut a), 0);
        s.bilder.push(Bild { marke, punkte, breit, hoch, tag });
        zuruecklegen(ansicht, s);
        (g.gtk_widget_queue_draw)(ansicht);
    }
    Ok(())
}

/// GTK_TEXT_IMAGE_CLEAR(widget)
pub(crate) fn clear(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, puffer) = textbereich(r, 0)?;
    let mut s = herausnehmen(ansicht);
    unsafe {
        let (mut a, mut e) = (neuer_iter(), neuer_iter());
        (g.gtk_text_buffer_get_bounds)(puffer, zeiger(&mut a), zeiger(&mut e));
        for b in s.bilder.drain(..) {
            (g.gtk_text_buffer_remove_tag)(puffer, b.tag, zeiger(&mut a), zeiger(&mut e));
            (g.gtk_text_buffer_delete_mark)(puffer, b.marke);
        }
        if s.hoehen.len() > HOEHEN {
            let tafel = (g.gtk_text_buffer_get_tag_table)(puffer);
            for (_, t) in s.hoehen.drain(..) { (g.gtk_text_tag_table_remove)(tafel, t); }
        }
        (g.gtk_widget_queue_draw)(ansicht);
    }
    zuruecklegen(ansicht, s);
    Ok(())
}

/// GTK_TEXT_IMAGE_AT(widget, x = -1, y = -1): der Anfang der Zeile, zu der das
/// Bild unter dem Punkt gehoert, sonst -1.
pub(crate) fn at(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (ansicht, _) = textbereich(r, 0)?;
    let n = match punkt(r, g, ansicht)? {
        None => -1,
        Some((art, x, y)) => unsafe {
            let (mut bx, mut by, mut wx, mut wy) = (0, 0, 0, 0);
            (g.gtk_text_view_window_to_buffer_coords)(ansicht, art, x, y, &mut bx, &mut by);
            (g.gtk_text_view_buffer_to_window_coords)(ansicht, 1, bx, by, &mut wx, &mut wy);
            ANSICHTEN.with(|s| {
                let s = s.borrow();
                let Some(s) = s.get(&(ansicht as usize)) else { return -1 };
                s.bilder.iter().find_map(|b| {
                    let (x, y, stelle) = lage(g, ansicht, b)?;
                    (wx >= x && wx < x + b.breit && wy >= y && wy < y + b.hoch).then_some(stelle)
                }).unwrap_or(-1)
            })
        },
    };
    r.gib_ganz(n);
    Ok(())
}

/// GTK_SNAPSHOT(widget, path): was ein Widget gerade zeigt, als PNG.
pub(crate) fn snapshot(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let pfad = r.text(1)?;
    let c = c_text(r, pfad)?;
    unsafe {
        let (b, h) = ((g.gtk_widget_get_allocated_width)(p), (g.gtk_widget_get_allocated_height)(p));
        if (g.gtk_widget_get_mapped)(p) == 0 || b < 1 || h < 1 { return Err(falsche_art(r, art, "ist nicht zu sehen")); }
        // Was eben erst geaendert wurde, hat noch keine Lage (sonst kaeme das
        // erst mit dem naechsten Bild), und so zeichnet GTK es nicht.
        (g.gtk_container_check_resize)((g.gtk_widget_get_ancestor)(p, typen().window));
        let (b, h) = ((g.gtk_widget_get_allocated_width)(p), (g.gtk_widget_get_allocated_height)(p));
        // Auf eine Flaeche der Art, auf die auch das Fenster zeichnet: auf
        // einer fremden Art nimmt der Pixel-Cache von GTK (Tabelle,
        // Textbereich, Viewport) einen Umweg, der den Clip auf seinen Bereich
        // stehen laesst -- die Spaltenkoepfe einer Tabelle, gezeichnet danach,
        // fielen weg (gtkpixelcache.c, _gtk_pixel_cache_draw, GTK 3.24).
        let fenster = (g.gtk_widget_get_window)(p);
        let flaeche = if fenster.is_null() {
            (g.cairo_image_surface_create)(0 /* ARGB32 */, b, h)
        } else {
            (g.gdk_window_create_similar_surface)(fenster, 0x3000 /* CAIRO_CONTENT_COLOR_ALPHA */, b, h)
        };
        let cr = (g.cairo_create)(flaeche);
        (g.gtk_widget_draw)(p, cr);
        (g.cairo_destroy)(cr);
        let bild = (g.gdk_pixbuf_get_from_surface)(flaeche, 0, 0, b, h);
        (g.cairo_surface_destroy)(flaeche);
        if bild.is_null() { return Err(falsche_art(r, art, "ist nicht zu sehen")); }
        let mut fehler: P = std::ptr::null_mut();
        let ging = (g.gdk_pixbuf_savev)(bild, c.as_ptr(), c"png".as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), &mut fehler);
        (g.g_object_unref)(bild);
        if ging == 0 {
            let e = gerror(g, fehler);
            return Err(r.fehler(&format!("'{}' laesst sich nicht schreiben ({})", pfad, e)));
        }
    }
    Ok(())
}
