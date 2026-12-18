//! Eine Flaeche zum Selbstzeichnen (`GTK_CANVAS`, `GTK_DRAW_...`) und was ein
//! Maus- oder Tastenereignis erzaehlt (`GTK_EVENT_...`).
//!
//! Gezeichnet wird in der Funktion, die an "draw" haengt: solange sie laeuft,
//! gehen alle `GTK_DRAW_...` auf die Zeichnung, die GTK gerade verlangt -- den
//! Bildschirm, `GTK_SNAPSHOT` oder die Datei von `GTK_CANVAS_SAVE`. Jeder
//! Befehl bringt Farbe und Strichstaerke selbst mit; gemerkt bleibt nur
//! `GTK_DRAW_SCALE`, bis die Funktion fertig ist.
//!
//! Ein Ereignis gilt genauso nur, solange die Funktion laeuft, die es
//! gerufen hat ("button-press-event", "motion-notify-event", "scroll-event",
//! "key-press-event" ...).

use super::*;
use std::rc::Rc;

/// `GdkRGBA`
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Farbe { r: f64, g: f64, b: f64, a: f64 }

/// Die Anfaenge von `GdkEventButton`, `-Motion`, `-Scroll` und `-Key`, so weit
/// das Modul sie selbst fuellt (`GTK_EVENT_SEND`); angelegt werden sie von GDK
/// und sind dort so gross wie das groesste.
#[repr(C)]
pub(crate) struct Kopf { pub(crate) typ: c_int, pub(crate) fenster: P, gesendet: i8, zeit: c_uint }
#[repr(C)]
pub(crate) struct MausKnopf { pub(crate) kopf: Kopf, pub(crate) x: f64, pub(crate) y: f64, achsen: P, zustand: c_uint, pub(crate) knopf: c_uint, geraet: P, xr: f64, yr: f64 }
#[repr(C)]
struct MausWeg { kopf: Kopf, x: f64, y: f64, achsen: P, zustand: c_uint, wink: i16, geraet: P, xr: f64, yr: f64 }
#[repr(C)]
struct MausRad { kopf: Kopf, x: f64, y: f64, zustand: c_uint, richtung: c_int, geraet: P, xr: f64, yr: f64 }
#[repr(C)]
struct Taste { kopf: Kopf, zustand: c_uint, wert: c_uint, laenge: c_int, text: P, code: u16, gruppe: u8 }
/// `GdkKeymapKey`: wo eine Taste auf der Tastatur liegt.
#[repr(C)]
struct TastenLage { code: c_uint, gruppe: c_int, ebene: c_int }

const MAUS_UND_TASTEN: c_int = 1 << 2 | 1 << 8 | 1 << 9 | 1 << 10 | 1 << 11 | 1 << 12 | 1 << 13 | 1 << 21 | 1 << 23;
const PANGO: f64 = 1024.0;
const FARBEN: usize = 256;
const ART: &str = "ist keine Zeichenflaeche (GTK_CANVAS)";

thread_local! {
    /// Worauf gerade gezeichnet wird (`cairo_t`), solange "draw" laeuft.
    static FLAECHE: Cell<P> = const { Cell::new(std::ptr::null_mut()) };
    /// Das laufende Ereignis und sein Widget.
    static EREIGNIS: Cell<(P, P)> = const { Cell::new((std::ptr::null_mut(), std::ptr::null_mut())) };
    static BEKANNT: RefCell<HashMap<String, Farbe>> = RefCell::new(HashMap::new());
    static BILDER: RefCell<Vec<(Geladen, Rc<Pixel>)>> = const { RefCell::new(Vec::new()) };
}

/// Ein geladenes Bild; es haelt seine Referenz.
struct Pixel(P);
impl Drop for Pixel {
    fn drop(&mut self) { if let Some(g) = GTK.get() { unsafe { (g.g_object_unref)(self.0) } } }
}

/// Datei samt Groesse und Alter, dazu die Stufe (`stufe`).
type Geladen = (String, u64, u128, c_int);
/// So viele Bilder bleiben geladen: ein Brett zeichnet dieselben in jedem Bild.
const BILDER_DA: usize = 64;

/// Was ein Signal waehrend seiner Funktion zugaenglich macht; zurueck kommt,
/// was vorher galt (Signale verschachteln sich).
pub(crate) enum Vorher { Nichts, Flaeche(P), Ereignis((P, P)) }

pub(crate) fn betreten(signal: &str, widget: P, a: P) -> Vorher {
    if signal == "draw" { Vorher::Flaeche(FLAECHE.with(|f| f.replace(a))) }
    else if signal == "event" || signal.ends_with("-event") { Vorher::Ereignis(EREIGNIS.with(|e| e.replace((a, widget)))) }
    else { Vorher::Nichts }
}

pub(crate) fn verlassen(v: Vorher) {
    match v {
        Vorher::Nichts => {}
        Vorher::Flaeche(f) => FLAECHE.with(|x| x.set(f)),
        Vorher::Ereignis(e) => EREIGNIS.with(|x| x.set(e)),
    }
}

// ------------------------------------------------------------ die Flaeche

/// GTK_CANVAS()
pub(crate) fn canvas(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    unsafe {
        let p = (g.gtk_drawing_area_new)();
        if !p.is_null() {
            (g.gtk_widget_add_events)(p, MAUS_UND_TASTEN);
            (g.gtk_widget_set_can_focus)(p, 1);
            // wer hineinklickt, dem gehoeren die Tasten
            (g.g_signal_connect_data)(p, c"button-press-event".as_ptr(), gedrueckt as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
        }
        neues(r, g, p)
    }
}

unsafe extern "C" fn gedrueckt(p: P, _e: P, _d: P) -> GBool {
    if let Some(g) = GTK.get() { (g.gtk_widget_grab_focus)(p) }
    0
}

/// GTK_REDRAW(widget)
pub(crate) fn redraw(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    unsafe { (g.gtk_widget_queue_draw)(p) };
    Ok(())
}

/// GTK_SET_CURSOR(widget, name): der Mauszeiger ueber dem Widget, mit den
/// Namen aus CSS; "" = wieder der uebliche.
pub(crate) fn set_cursor(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let name = r.text(1)?;
    let c = c_text(r, name)?;
    unsafe {
        let fenster = (g.gtk_widget_get_window)(p);
        if fenster.is_null() { return Err(falsche_art(r, art, "ist nicht zu sehen")); }
        if name.is_empty() {
            (g.gdk_window_set_cursor)(fenster, std::ptr::null_mut());
            return Ok(());
        }
        let z = (g.gdk_cursor_new_from_name)((g.gdk_display_get_default)(), c.as_ptr());
        if z.is_null() {
            return Err(r.fehler(&format!("einen Mauszeiger '{}' gibt es nicht (etwa \"pointer\", \"grab\", \"crosshair\")", name)));
        }
        (g.gdk_window_set_cursor)(fenster, z);
        (g.g_object_unref)(z);
    }
    Ok(())
}

unsafe extern "C" fn anhaengen(ziel: P, daten: *const u8, n: c_uint) -> c_int {
    (*(ziel as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(daten, n as usize));
    0
}

/// GTK_CANVAS_SAVE(canvas, path, width, height, scale = 1): laesst die
/// Funktion an "draw" in eine Datei zeichnen -- PNG, PDF oder SVG.
pub(crate) fn save(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if !unsafe { ist(g, p, (g.gtk_drawing_area_get_type)()) } { return Err(falsche_art(r, art, ART)); }
    let pfad = r.text(1)?;
    let (b, h) = (r.zahl(2)?, r.zahl(3)?);
    let fein = if r.anzahl() > 4 { r.zahl(4)? } else { 1.0 };
    for (name, n) in [("width", b * fein), ("height", h * fein)] {
        if !(1.0..=16384.0).contains(&n) { return Err(r.fehler(&format!("{} mal scale muss zwischen 1 und 16384 liegen, nicht {}", name, n))); }
    }
    let (b, h) = (b * fein, h * fein);
    let endung = Path::new(pfad).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let c = c_text(r, pfad)?;
    let mut strom: Vec<u8> = Vec::new();
    let an = &mut strom as *mut Vec<u8> as P;
    unsafe {
        let flaeche = match endung.as_str() {
            "png" => (g.cairo_image_surface_create)(0 /* ARGB32 */, b.round() as c_int, h.round() as c_int),
            "pdf" => (g.cairo_pdf_surface_create_for_stream)(anhaengen as *const () as P, an, b, h),
            "svg" => (g.cairo_svg_surface_create_for_stream)(anhaengen as *const () as P, an, b, h),
            _ => return Err(r.fehler(&format!("'{}': erwartet eine Datei .png, .pdf oder .svg", pfad))),
        };
        let cr = (g.cairo_create)(flaeche);
        (g.cairo_scale)(cr, fein, fein);
        let mut antwort: GBool = 0;
        (g.g_signal_emit_by_name)(p, c"draw".as_ptr(), cr, &mut antwort as *mut GBool);
        (g.cairo_destroy)(cr);
        let fertig = if endung == "png" {
            let bild = (g.gdk_pixbuf_get_from_surface)(flaeche, 0, 0, b.round() as c_int, h.round() as c_int);
            if bild.is_null() { Err("kein Bild".to_string()) } else {
                let mut fehler: P = std::ptr::null_mut();
                let ging = (g.gdk_pixbuf_savev)(bild, c.as_ptr(), c"png".as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), &mut fehler);
                (g.g_object_unref)(bild);
                if ging == 0 { Err(gerror(g, fehler)) } else { Ok(()) }
            }
        } else {
            (g.cairo_surface_finish)(flaeche);
            std::fs::write(pfad, &strom).map_err(|e| e.to_string())
        };
        (g.cairo_surface_destroy)(flaeche);
        fertig.map_err(|e| r.fehler(&format!("'{}' laesst sich nicht schreiben ({})", pfad, e)))
    }
}

// ------------------------------------------------------------ zeichnen

/// Die Zeichnung, die gerade entsteht.
fn cr(r: &Ruf) -> Result<P, Fehler> {
    let c = FLAECHE.with(|f| f.get());
    if c.is_null() {
        return Err(r.fehler("gezeichnet wird in der Funktion an \"draw\" -- GTK_CONNECT(canvas, \"draw\", funktion)"));
    }
    Ok(c)
}

fn farbe(r: &Ruf, g: &Gtk, i: usize) -> Result<Farbe, Fehler> {
    let t = r.text(i)?;
    if let Some(f) = BEKANNT.with(|b| b.borrow().get(t).copied()) { return Ok(f); }
    let c = c_text(r, t)?;
    let mut f = Farbe::default();
    if unsafe { (g.gdk_rgba_parse)(&mut f as *mut Farbe as P, c.as_ptr()) } == 0 {
        return Err(r.fehler(&format!("'{}' ist keine Farbe (etwa \"#b3541e\" oder \"rgba(0,0,0,0.5)\")", t)));
    }
    BEKANNT.with(|b| {
        let mut b = b.borrow_mut();
        if b.len() >= FARBEN { b.clear(); }
        b.insert(t.to_string(), f);
    });
    Ok(f)
}

fn zahl_oder(r: &Ruf, i: usize, vorgabe: f64) -> Result<f64, Fehler> {
    if r.anzahl() > i { r.zahl(i) } else { Ok(vorgabe) }
}

/// Alles, womit ein Strich beginnt: Farbe, Staerke, Strichelung.
unsafe fn stift(g: &Gtk, c: P, f: Farbe, breit: f64, strichel: f64) {
    (g.cairo_new_path)(c);
    (g.cairo_set_source_rgba)(c, f.r, f.g, f.b, f.a);
    (g.cairo_set_line_width)(c, breit.max(0.0));
    if strichel > 0.0 { (g.cairo_set_dash)(c, &strichel, 1, 0.0) } else { (g.cairo_set_dash)(c, std::ptr::null(), 0, 0.0) }
    let rund = if strichel > 0.0 { 0 } else { 1 };      // CAIRO_LINE_CAP_ROUND
    (g.cairo_set_line_cap)(c, rund);
    (g.cairo_set_line_join)(c, 1);
}

/// Den Pfad ziehen oder fuellen: `strich` 0 = gefuellt.
unsafe fn fertig(g: &Gtk, c: P, strich: f64) {
    if strich > 0.0 { (g.cairo_stroke)(c) } else { (g.cairo_fill)(c) }
}

/// GTK_DRAW_SCALE(scale, x = 0, y = 0): ab hier liegt der Nullpunkt bei x, y,
/// und alles ist `scale` mal so gross.
pub(crate) fn scale(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let s = r.zahl(0)?;
    if !(0.001..=1000.0).contains(&s) { return Err(r.fehler(&format!("scale muss zwischen 0.001 und 1000 liegen, nicht {}", s))); }
    let (x, y) = (zahl_oder(r, 1, 0.0)?, zahl_oder(r, 2, 0.0)?);
    unsafe {
        (g.cairo_translate)(c, x, y);
        (g.cairo_scale)(c, s, s);
    }
    Ok(())
}

/// GTK_DRAW_ROTATE(degrees, x = 0, y = 0): alles Folgende gedreht, im
/// Uhrzeigersinn (y zeigt nach unten), um den Punkt x, y. Wie GTK_DRAW_SCALE
/// wirkt es auf das Folgende und auf ein spaeteres Drehen oder Vergroessern.
pub(crate) fn rotate(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let grad = r.zahl(0)?;
    if !grad.is_finite() { return Err(r.fehler(&format!("degrees muss eine endliche Zahl sein, nicht {}", grad))); }
    let (x, y) = (zahl_oder(r, 1, 0.0)?, zahl_oder(r, 2, 0.0)?);
    unsafe {
        (g.cairo_translate)(c, x, y);
        (g.cairo_rotate)(c, grad.to_radians());
        (g.cairo_translate)(c, -x, -y);
    }
    Ok(())
}

/// GTK_DRAW_LINE(x1, y1, x2, y2, color, width = 1, dash = 0)
pub(crate) fn line(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let (a, b, d, e) = (r.zahl(0)?, r.zahl(1)?, r.zahl(2)?, r.zahl(3)?);
    let f = farbe(r, g, 4)?;
    let (breit, strichel) = (zahl_oder(r, 5, 1.0)?, zahl_oder(r, 6, 0.0)?);
    unsafe {
        stift(g, c, f, breit, strichel);
        (g.cairo_move_to)(c, a, b);
        (g.cairo_line_to)(c, d, e);
        (g.cairo_stroke)(c);
    }
    Ok(())
}

/// GTK_DRAW_CURVE(x1, y1, x2, y2, x3, y3, x4, y4, color, width = 1, dash = 0):
/// eine Bezierkurve von 1 nach 4; 2 und 3 ziehen an ihr.
pub(crate) fn curve(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let mut p = [0.0; 8];
    for (i, z) in p.iter_mut().enumerate() { *z = r.zahl(i)?; }
    let f = farbe(r, g, 8)?;
    let (breit, strichel) = (zahl_oder(r, 9, 1.0)?, zahl_oder(r, 10, 0.0)?);
    unsafe {
        stift(g, c, f, breit, strichel);
        (g.cairo_move_to)(c, p[0], p[1]);
        (g.cairo_curve_to)(c, p[2], p[3], p[4], p[5], p[6], p[7]);
        (g.cairo_stroke)(c);
    }
    Ok(())
}

/// GTK_DRAW_RECT(x, y, width, height, color, radius = 0, line = 0)
pub(crate) fn rect(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let (x, y, b, h) = (r.zahl(0)?, r.zahl(1)?, r.zahl(2)?, r.zahl(3)?);
    let f = farbe(r, g, 4)?;
    let rund = zahl_oder(r, 5, 0.0)?;
    let strich = zahl_oder(r, 6, 0.0)?;
    unsafe {
        stift(g, c, f, strich, 0.0);
        eckig(g, c, x, y, b, h, rund);
        fertig(g, c, strich);
    }
    Ok(())
}

/// Der Pfad eines Rechtecks, die Ecken um `rund` gerundet.
unsafe fn eckig(g: &Gtk, c: P, x: f64, y: f64, b: f64, h: f64, rund: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let rund = rund.min(b / 2.0).min(h / 2.0);
    if rund > 0.0 {
        (g.cairo_arc)(c, x + b - rund, y + rund, rund, -FRAC_PI_2, 0.0);
        (g.cairo_arc)(c, x + b - rund, y + h - rund, rund, 0.0, FRAC_PI_2);
        (g.cairo_arc)(c, x + rund, y + h - rund, rund, FRAC_PI_2, PI);
        (g.cairo_arc)(c, x + rund, y + rund, rund, PI, 3.0 * FRAC_PI_2);
        (g.cairo_close_path)(c);
    } else {
        (g.cairo_rectangle)(c, x, y, b, h);
    }
}

/// GTK_DRAW_CIRCLE(x, y, r, color, line = 0)
pub(crate) fn circle(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let (x, y, radius) = (r.zahl(0)?, r.zahl(1)?, r.zahl(2)?);
    let f = farbe(r, g, 3)?;
    let strich = zahl_oder(r, 4, 0.0)?;
    unsafe {
        stift(g, c, f, strich, 0.0);
        (g.cairo_arc)(c, x, y, radius.max(0.0), 0.0, std::f64::consts::TAU);
        fertig(g, c, strich);
    }
    Ok(())
}

/// GTK_DRAW_POLYGON(points, color, line = 0): points = x, y, x, y ...
pub(crate) fn polygon(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let mut p = Vec::new();
    for w in r.feld(0)? {
        p.push(match w { Wert::Ganz(n) => n as f64, Wert::Zahl(x) => x, _ => return Err(r.fehler("points erwartet Zahlen: x, y, x, y ...")) });
    }
    if p.len() < 6 || p.len() % 2 != 0 { return Err(r.fehler(&format!("points braucht mindestens drei Punkte, je x und y, nicht {} Zahlen", p.len()))); }
    let f = farbe(r, g, 1)?;
    let strich = zahl_oder(r, 2, 0.0)?;
    unsafe {
        stift(g, c, f, strich, 0.0);
        (g.cairo_move_to)(c, p[0], p[1]);
        for i in (2..p.len()).step_by(2) { (g.cairo_line_to)(c, p[i], p[i + 1]); }
        (g.cairo_close_path)(c);
        fertig(g, c, strich);
    }
    Ok(())
}

/// So viele Punkte bekommt die kurze Seite eines Bildes: eine Zweierpotenz
/// ab 64, damit nicht jede Stufe beim Zoomen neu laedt -- den Rest
/// verkleinert cairo.
fn stufe(n: f64) -> c_int {
    let mut s: c_int = 64;
    while (s as f64) < n && s < 4096 { s *= 2 }
    s
}

/// Das Bild, die kurze Seite `kurz` Punkte (nie groesser als die Datei), so
/// gedreht, wie die Kamera es vermerkt hat.
fn bild_laden(r: &Ruf, g: &Gtk, pfad: &str, kurz: c_int) -> Result<Rc<Pixel>, Fehler> {
    let m = std::fs::metadata(pfad).ok().filter(|m| m.is_file());
    let Some(m) = m else { return Err(r.fehler(&format!("ein Bild '{}' gibt es nicht", pfad))) };
    let alter = m.modified().ok().and_then(|z| z.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    let k: Geladen = (pfad.to_string(), m.len(), alter, kurz);
    if let Some(p) = BILDER.with(|v| {
        let mut v = v.borrow_mut();
        let i = v.iter().position(|(x, _)| *x == k)?;
        let e = v.remove(i);
        let p = e.1.clone();
        v.push(e);                      // das juengste steht hinten
        Some(p)
    }) { return Ok(p); }
    let c = c_text(r, pfad)?;
    let nicht = |e: String| r.fehler(&format!("'{}' laesst sich nicht als Bild laden ({})", pfad, e));
    let p = unsafe {
        let (mut w, mut h) = (0, 0);
        let art = (g.gdk_pixbuf_get_file_info)(c.as_ptr(), &mut w, &mut h);
        if art.is_null() || w <= 0 || h <= 0 { return Err(nicht("unbekanntes Format".into())); }
        let s = (kurz as f64 / w.min(h) as f64).min(1.0);
        let (bw, bh) = (((w as f64 * s).round() as c_int).max(1), ((h as f64 * s).round() as c_int).max(1));
        let mut fehler: P = std::ptr::null_mut();
        let p = (g.gdk_pixbuf_new_from_file_at_scale)(c.as_ptr(), bw, bh, 0, &mut fehler);
        if p.is_null() { return Err(nicht(gerror(g, fehler))); }
        let gedreht = (g.gdk_pixbuf_apply_embedded_orientation)(p);
        if gedreht.is_null() { p } else { (g.g_object_unref)(p); gedreht }
    };
    let p = Rc::new(Pixel(p));
    BILDER.with(|v| {
        let mut v = v.borrow_mut();
        v.push((k, p.clone()));
        if v.len() > BILDER_DA { v.remove(0); }
    });
    Ok(p)
}

/// GTK_DRAW_IMAGE(path, x, y, width, height, radius = 0, opacity = 1): das
/// Bild fuellt das Rechteck, die Mitte bleibt in der Mitte; was uebersteht,
/// faellt weg.
pub(crate) fn image(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let pfad = r.text(0)?.to_string();
    let (x, y, b, h) = (r.zahl(1)?, r.zahl(2)?, r.zahl(3)?, r.zahl(4)?);
    let rund = zahl_oder(r, 5, 0.0)?;
    let deck = zahl_oder(r, 6, 1.0)?;
    if !(0.0..=1.0).contains(&deck) { return Err(r.fehler(&format!("opacity muss zwischen 0 und 1 liegen, nicht {}", deck))); }
    unsafe {
        // so viele Punkte hat das Rechteck dort, wo es ankommt
        let (mut dx, mut dy) = (b, h);
        (g.cairo_user_to_device_distance)(c, &mut dx, &mut dy);
        let ziel = (g.cairo_get_target)(c);
        let (mut fx, mut fy) = (1.0, 1.0);
        (g.cairo_surface_get_device_scale)(ziel, &mut fx, &mut fy);
        let mut noetig = (dx.abs() * fx).max(dy.abs() * fy);
        // PDF und SVG zaehlen in Punkten: fein genug fuer den Druck
        if matches!((g.cairo_surface_get_type)(ziel), 1 | 10) { noetig *= 3.0 }      // CAIRO_SURFACE_TYPE_PDF, _SVG
        let bild = bild_laden(r, g, &pfad, stufe(noetig))?;
        if b <= 0.0 || h <= 0.0 { return Ok(()); }
        let (bw, bh) = ((g.gdk_pixbuf_get_width)(bild.0) as f64, (g.gdk_pixbuf_get_height)(bild.0) as f64);
        let k = (b / bw).max(h / bh);
        (g.cairo_save)(c);
        (g.cairo_new_path)(c);
        eckig(g, c, x, y, b, h, rund.max(0.0));
        (g.cairo_clip)(c);
        (g.cairo_translate)(c, x + (b - bw * k) / 2.0, y + (h - bh * k) / 2.0);
        (g.cairo_scale)(c, k, k);
        (g.gdk_cairo_set_source_pixbuf)(c, bild.0, 0.0, 0.0);
        (g.cairo_pattern_set_filter)((g.cairo_get_source)(c), 1);     // CAIRO_FILTER_GOOD
        if deck < 1.0 { (g.cairo_paint_with_alpha)(c, deck) } else { (g.cairo_paint)(c) }
        (g.cairo_restore)(c);
    }
    Ok(())
}

/// Ein Text in seiner Schrift; freigeben mit g_object_unref.
unsafe fn satz(r: &Ruf, g: &Gtk, text: &str, schrift: &str) -> Result<P, Fehler> {
    let (t, s) = (c_text(r, text)?, c_text(r, if schrift.is_empty() { "Sans 10" } else { schrift })?);
    let k = (g.gdk_pango_context_get)();
    let l = (g.pango_layout_new)(k);
    (g.g_object_unref)(k);
    (g.pango_layout_set_text)(l, t.as_ptr(), -1);
    let d = (g.pango_font_description_from_string)(s.as_ptr());
    (g.pango_layout_set_font_description)(l, d);
    (g.pango_font_description_free)(d);
    Ok(l)
}

/// GTK_DRAW_TEXT(text, x, y, color, font = "", width = 0, align = "left", lines = 1)
pub(crate) fn text(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = cr(r)?;
    let t = r.text(0)?;
    let (x, y) = (r.zahl(1)?, r.zahl(2)?);
    let f = farbe(r, g, 3)?;
    let schrift = if r.anzahl() > 4 { r.text(4)? } else { "" };
    let breit = zahl_oder(r, 5, 0.0)?;
    let lage = match if r.anzahl() > 6 { r.text(6)? } else { "left" } {
        "left" => 0, "center" => 1, "right" => 2,
        andere => return Err(r.fehler(&format!("align '{}' -- erwartet left, center oder right", andere))),
    };
    let zeilen = r.ganz_oder(7, 1)?;
    if !(1..=1000).contains(&zeilen) { return Err(r.fehler(&format!("lines muss zwischen 1 und 1000 liegen, nicht {}", zeilen))); }
    unsafe {
        let l = satz(r, g, t, schrift)?;
        let mut links = x;
        if breit > 0.0 {
            (g.pango_layout_set_width)(l, (breit * PANGO) as c_int);
            (g.pango_layout_set_wrap)(l, 2);            // PANGO_WRAP_WORD_CHAR
            (g.pango_layout_set_ellipsize)(l, 3);       // PANGO_ELLIPSIZE_END
            (g.pango_layout_set_height)(l, -(zeilen as c_int));
            (g.pango_layout_set_alignment)(l, lage);
        } else {
            // ohne Breite liegt x an der Kante oder in der Mitte des Textes
            let (mut b, mut h) = (0, 0);
            (g.pango_layout_get_size)(l, &mut b, &mut h);
            links -= lage as f64 * b as f64 / PANGO / 2.0;
        }
        (g.cairo_new_path)(c);
        (g.cairo_set_source_rgba)(c, f.r, f.g, f.b, f.a);
        (g.cairo_move_to)(c, links, y);
        (g.pango_cairo_update_layout)(c, l);
        (g.pango_cairo_show_layout)(c, l);
        (g.cairo_new_path)(c);
        (g.g_object_unref)(l);
    }
    Ok(())
}

/// GTK_DRAW_TEXT_WIDTH(text, font = "")
pub(crate) fn text_width(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = r.text(0)?;
    let schrift = if r.anzahl() > 1 { r.text(1)? } else { "" };
    unsafe {
        let l = satz(r, g, t, schrift)?;
        let (mut b, mut h) = (0, 0);
        (g.pango_layout_get_size)(l, &mut b, &mut h);
        (g.g_object_unref)(l);
        r.gib_zahl(b as f64 / PANGO);
    }
    Ok(())
}

// ------------------------------------------------------------ Ereignisse

fn ereignis(r: &Ruf) -> Result<(&'static Gtk, P, P), Fehler> {
    let g = gtk(r)?;
    let (e, p) = EREIGNIS.with(|e| e.get());
    if e.is_null() {
        return Err(r.fehler("kein Ereignis -- das gibt es nur in einer Funktion an \"button-press-event\", \"motion-notify-event\", \"scroll-event\", \"key-press-event\" ..."));
    }
    Ok((g, e, p))
}

/// Wo im Widget das Ereignis geschah. GDK nennt die Stelle in dem Fenster,
/// das es bekam -- bei einem Widget ohne eigenes Fenster ist das das der
/// Eltern, bei einem Eingabefeld eines darin.
pub(crate) unsafe fn stelle(g: &Gtk, e: P, p: P) -> Option<(f64, f64)> {
    let (mut x, mut y) = (0.0, 0.0);
    if (g.gdk_event_get_coords)(e, &mut x, &mut y) == 0 { return None; }
    let eigenes = (g.gtk_widget_get_window)(p);
    let mut f = (g.gdk_event_get_window)(e);
    let (mut dx, mut dy) = (0, 0);
    while !f.is_null() && f != eigenes {
        let (mut a, mut b) = (0, 0);
        (g.gdk_window_get_position)(f, &mut a, &mut b);
        dx += a;
        dy += b;
        f = (g.gdk_window_get_parent)(f);
    }
    if f.is_null() { return Some((x, y)); }
    if (g.gtk_widget_get_has_window)(p) == 0 {
        // GtkAllocation: x, y, width, height
        let mut a = [0 as c_int; 4];
        (g.gtk_widget_get_allocation)(p, a.as_mut_ptr() as P);
        dx -= a[0];
        dy -= a[1];
    }
    Some((x + dx as f64, y + dy as f64))
}

pub(crate) fn event_x(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, e, p) = ereignis(r)?;
    r.gib_zahl(unsafe { stelle(g, e, p) }.map_or(-1.0, |s| s.0));
    Ok(())
}

pub(crate) fn event_y(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, e, p) = ereignis(r)?;
    r.gib_zahl(unsafe { stelle(g, e, p) }.map_or(-1.0, |s| s.1));
    Ok(())
}

/// Der Knopf des Ereignisses; beim Bewegen der, der gehalten wird.
pub(crate) fn event_button(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, e, _) = ereignis(r)?;
    let (mut n, mut z) = (0, 0);
    unsafe {
        if (g.gdk_event_get_button)(e, &mut n) == 0 && (g.gdk_event_get_state)(e, &mut z) != 0 {
            n = (1..=3).find(|i| z & (1 << (7 + i)) != 0).unwrap_or(0);
        }
    }
    r.gib_ganz(n as i64);
    Ok(())
}

/// 1 = ein Klick, 2 = der zweite eines Doppelklicks, 3 eines Dreifachklicks.
pub(crate) fn event_clicks(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, e, _) = ereignis(r)?;
    let mut n = 0;
    unsafe { (g.gdk_event_get_click_count)(e, &mut n) };
    r.gib_ganz(n as i64);
    Ok(())
}

/// Wie weit das Rad drehte: 1 = ein Schritt nach unten, -1 nach oben; ein
/// Tastfeld meldet auch Bruchteile.
pub(crate) fn event_scroll(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, e, _) = ereignis(r)?;
    let (mut x, mut y, mut richtung) = (0.0, 0.0, 0);
    unsafe {
        if (g.gdk_event_get_scroll_direction)(e, &mut richtung) != 0 {
            y = match richtung { 0 => -1.0, 1 => 1.0, _ => 0.0 };
        } else if (g.gdk_event_get_scroll_deltas)(e, &mut x, &mut y) == 0 { y = 0.0 }
    }
    r.gib_zahl(y);
    Ok(())
}

pub(crate) fn event_key(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, e, _) = ereignis(r)?;
    let mut n = 0;
    let t = unsafe { if (g.gdk_event_get_keyval)(e, &mut n) != 0 { aus_c((g.gdk_keyval_name)(n)) } else { String::new() } };
    r.gib_text(&t);
    Ok(())
}

/// GTK_EVENT_HAS(key): ist dabei "ctrl", "shift" oder "alt" gehalten?
pub(crate) fn event_has(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, e, _) = ereignis(r)?;
    let bit = match r.text(0)?.to_ascii_lowercase().as_str() {
        "shift" => 1, "ctrl" => 4, "alt" => 8,
        andere => return Err(r.fehler(&format!("key '{}' -- erwartet ctrl, shift oder alt", andere))),
    };
    let mut z = 0;
    let da = unsafe { (g.gdk_event_get_state)(e, &mut z) } != 0 && z & bit != 0;
    r.gib_bool(da);
    Ok(())
}

/// GTK_EVENT_SEND(widget, signal, x = 0, y = 0, button = 1, clicks = 1,
/// keys = ""): dasselbe Ereignis, als kaeme es von Maus oder Tastatur.
/// Liefert, ob es jemand genommen hat.
pub(crate) fn event_send(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let signal = r.text(1)?;
    let (x, y) = (zahl_oder(r, 2, 0.0)?, zahl_oder(r, 3, 0.0)?);
    let (knopf, klicks) = (r.ganz_oder(4, 1)?, r.ganz_oder(5, 1)?);
    let tasten = if r.anzahl() > 6 { r.text(6)? } else { "" };
    let c = c_text(r, tasten)?;
    let (mut wert, mut zustand) = (0, 0);
    unsafe { (g.gtk_accelerator_parse)(c.as_ptr(), &mut wert, &mut zustand) };
    if !(-100..=100).contains(&knopf) || !(1..=3).contains(&klicks) { return Err(r.fehler("button oder clicks liegt zu weit weg")); }
    // GdkEventType
    let typ = match signal {
        "motion-notify-event" => 3,
        "button-press-event" => 3 + klicks as c_int,
        "button-release-event" => 7,
        "key-press-event" => 8,
        "key-release-event" => 9,
        "scroll-event" => 31,
        _ => return Err(r.fehler(&format!("'{}' laesst sich nicht senden (button-press-event, button-release-event, motion-notify-event, scroll-event, key-press-event, key-release-event)", signal))),
    };
    if (8..=9).contains(&typ) && wert == 0 { return Err(r.fehler(&format!("keys '{}' nennt keine Taste (etwa \"Delete\" oder \"<Control>z\")", tasten))); }
    let genommen = unsafe {
        let fenster = (g.gtk_widget_get_window)(p);
        if fenster.is_null() { return Err(falsche_art(r, art, "ist nicht zu sehen")); }
        let mut lage = [0 as c_int; 4];
        if (g.gtk_widget_get_has_window)(p) == 0 { (g.gtk_widget_get_allocation)(p, lage.as_mut_ptr() as P); }
        let (x, y) = (x + lage[0] as f64, y + lage[1] as f64);
        let sitz = (g.gdk_display_get_default_seat)((g.gdk_display_get_default)());
        let e = (g.gdk_event_new)(typ);
        (g.g_object_ref)(fenster);
        (*(e as *mut Kopf)).fenster = fenster;
        (*(e as *mut Kopf)).gesendet = 1;
        match typ {
            3 => {
                let m = &mut *(e as *mut MausWeg);
                let gehalten = if (1..=3).contains(&knopf) { 1 << (7 + knopf) } else { 0 };
                (m.x, m.y, m.xr, m.yr, m.zustand) = (x, y, x, y, zustand | gehalten);
            }
            4..=7 => {
                let m = &mut *(e as *mut MausKnopf);
                (m.x, m.y, m.xr, m.yr, m.zustand, m.knopf) = (x, y, x, y, zustand, knopf as c_uint);
            }
            8 | 9 => {
                let t = &mut *(e as *mut Taste);
                (t.zustand, t.wert) = (zustand, wert);
                // GTKs Tastenbelegungen (Enter im Eingabefeld, Pfeile, Strg+A)
                // suchen nach dem Code der Taste, nicht nach ihrem Wert: ohne
                // ihn nimmt niemand die Taste als die, die sie ist
                let karte = (g.gdk_keymap_get_for_display)((g.gdk_display_get_default)());
                let (mut lagen, mut n) = (std::ptr::null_mut(), 0 as c_int);
                if !karte.is_null() && (g.gdk_keymap_get_entries_for_keyval)(karte, wert, &mut lagen, &mut n) != 0 && !lagen.is_null() {
                    let alle = std::slice::from_raw_parts(lagen as *const TastenLage, n.max(0) as usize);
                    if let Some(l) = alle.iter().min_by_key(|l| (l.ebene, l.gruppe)) {
                        (t.code, t.gruppe) = (l.code as u16, l.gruppe as u8);
                    }
                    (g.g_free)(lagen);
                }
            }
            _ => {
                let m = &mut *(e as *mut MausRad);
                (m.x, m.y, m.xr, m.yr, m.zustand, m.richtung) = (x, y, x, y, zustand, (knopf > 0) as c_int);
            }
        }
        (g.gdk_event_set_device)(e, if (8..=9).contains(&typ) { (g.gdk_seat_get_keyboard)(sitz) } else { (g.gdk_seat_get_pointer)(sitz) });
        (g.g_object_ref)(p);
        let n = (g.gtk_widget_event)(p, e);
        (g.g_object_unref)(p);
        (g.gdk_event_free)(e);
        n != 0
    };
    r.gib_bool(genommen);
    Ok(())
}
