//! Eine Flaeche zum Selbstzeichnen (`GTK4_CANVAS`, `GTK4_DRAW_...`) und was
//! ein Maus- oder Tastenereignis erzaehlt (`GTK4_EVENT_...`) -- dieselben
//! Befehle wie im Modul gtk.
//!
//! GTK 4 hat kein Signal "draw" mehr: eine `GtkDrawingArea` hat EINE
//! Zeichenfunktion. `GTK4_CONNECT(canvas, "draw", funktion)` setzt sie (ein
//! zweites Mal ersetzt die erste). Solange sie laeuft, gehen alle
//! `GTK4_DRAW_...` auf die Zeichnung, die GTK gerade verlangt -- den
//! Bildschirm, `GTK4_SNAPSHOT` oder die Datei von `GTK4_CANVAS_SAVE`.
//!
//! Ereignis-Signale gibt es in GTK 4 auch nicht mehr, dafuer Controller. Die
//! Namen aus GTK 3 ("button-press-event", "motion-notify-event",
//! "scroll-event", "key-press-event" ...) haengen das Modul an je einen
//! Controller des Widgets; ein Ereignis gilt, solange die Funktion laeuft.
//! `GTK4_EVENT_SEND` loest das Signal des Controllers aus, mit den Werten,
//! die sonst das Ereignis braechte.

use super::*;
use std::rc::Rc;

/// `GdkRGBA` (GTK 4: float)
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Farbe { r: f32, g: f32, b: f32, a: f32 }

const PANGO: f64 = 1024.0;
const FARBEN: usize = 256;
const ART: &str = "ist keine Zeichenflaeche (GTK4_CANVAS)";
const SCHIFT: c_uint = 1;
const STRG: c_uint = 4;
const ALT: c_uint = 8;
/// `GDK_BUTTON1_MASK`, dann 2 und 3.
const KNOPF1: c_uint = 1 << 8;

/// Was ein Ereignis erzaehlt; x und y sind -1, wo es keine Stelle hat.
#[derive(Clone, Copy)]
struct Ereignis { x: f64, y: f64, knopf: i64, klicks: i64, rad: f64, taste: c_uint, zustand: c_uint }

/// Was `GTK4_EVENT_SEND` an Stelle des Ereignisses mitgibt.
#[derive(Clone, Copy)]
struct Gesendet { x: f64, y: f64, knopf: i64, zustand: c_uint }

thread_local! {
    /// Worauf gerade gezeichnet wird (`cairo_t`), solange die Zeichenfunktion laeuft.
    static FLAECHE: Cell<P> = const { Cell::new(std::ptr::null_mut()) };
    /// Das laufende Ereignis.
    static EREIGNIS: Cell<Option<Ereignis>> = const { Cell::new(None) };
    static GESENDET: Cell<Option<Gesendet>> = const { Cell::new(None) };
    /// Hat eine Funktion das gesendete Ereignis genommen (TRUE geliefert)?
    static GENOMMEN: Cell<bool> = const { Cell::new(false) };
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

// ------------------------------------------------------------ Controller

/// Die Signale aus GTK 3 und ihr Platz in GTK 4.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Art4 { Druck, Los, Weg, Rad, TasteDruck, TasteLos }

impl Art4 {
    pub(crate) fn von(signal: &str) -> Option<Art4> {
        Some(match signal {
            "button-press-event" => Art4::Druck,
            "button-release-event" => Art4::Los,
            "motion-notify-event" => Art4::Weg,
            "scroll-event" => Art4::Rad,
            "key-press-event" => Art4::TasteDruck,
            "key-release-event" => Art4::TasteLos,
            _ => return None,
        })
    }
    /// Unter diesem Schluessel haengt der Controller am Widget.
    fn schluessel(self) -> &'static CStr {
        match self {
            Art4::Druck | Art4::Los => c"dh-klick",
            Art4::Weg => c"dh-bewegung",
            Art4::Rad => c"dh-rad",
            Art4::TasteDruck | Art4::TasteLos => c"dh-tasten",
        }
    }
    fn signal(self) -> &'static CStr {
        match self {
            Art4::Druck => c"pressed", Art4::Los => c"released", Art4::Weg => c"motion",
            Art4::Rad => c"scroll", Art4::TasteDruck => c"key-pressed", Art4::TasteLos => c"key-released",
        }
    }
    fn rueckruf(self) -> P {
        match self {
            Art4::Druck => gedrueckt as *const () as P,
            Art4::Los => losgelassen as *const () as P,
            Art4::Weg => bewegt as *const () as P,
            Art4::Rad => gerollt as *const () as P,
            Art4::TasteDruck => taste_runter as *const () as P,
            Art4::TasteLos => taste_hoch as *const () as P,
        }
    }
}

/// Der Controller dieser Art am Widget, mit `neu` angelegt, wenn es noch
/// keinen gibt.
unsafe fn controller(g: &Gtk, p: P, art: Art4, neu: bool) -> P {
    let k = art.schluessel();
    let da = (g.g_object_get_data)(p, k.as_ptr());
    if !da.is_null() || !neu { return da; }
    let c = match art {
        Art4::Druck | Art4::Los => {
            let c = (g.gtk_gesture_click_new)();
            (g.gtk_gesture_single_set_button)(c, 0);       // jeder Knopf
            c
        }
        Art4::Weg => (g.gtk_event_controller_motion_new)(),
        Art4::Rad => (g.gtk_event_controller_scroll_new)(3),  // beide Richtungen
        Art4::TasteDruck | Art4::TasteLos => (g.gtk_event_controller_key_new)(),
    };
    (g.gtk_widget_add_controller)(p, c);       // das Widget haelt ihn
    (g.g_object_set_data)(p, k.as_ptr(), c);
    c
}

/// `GTK4_CONNECT` mit einem Ereignis-Namen aus GTK 3.
pub(crate) unsafe fn ereignis_verbinden(g: &Gtk, p: P, art: Art4, signal: &str, ziel: Ziel) {
    let c = controller(g, p, art, true);
    let v = Box::into_raw(Box::new(Verbindung { signal: signal.to_string(), ziel, objekt: p }));
    let id = (g.g_signal_connect_data)(c, art.signal().as_ptr(), art.rueckruf(), v as P,
                                       verbindung_frei as *const () as P, 0);
    if id == 0 { drop(Box::from_raw(v)); }
}

/// Wo das laufende Mausereignis geschah (im Widget des Controllers).
pub(crate) fn ereignis_stelle() -> Option<(f64, f64)> {
    EREIGNIS.with(|e| e.get()).filter(|e| e.x >= 0.0 && e.y >= 0.0).map(|e| (e.x, e.y))
}

/// Ein gesendetes Ereignis wurde genommen (GTK4_EVENT_SEND liefert TRUE).
pub(crate) fn genommen() { GENOMMEN.with(|n| n.set(true)) }

/// Die Funktion des Programms rufen, waehrend das Ereignis gilt.
unsafe fn melden(d: P, e: Ereignis) -> GBool {
    let v = &*(d as *const Verbindung);
    let vorher = EREIGNIS.with(|x| x.replace(Some(e)));
    let antwort = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(v))).unwrap_or(0);
    EREIGNIS.with(|x| x.set(vorher));
    if antwort != 0 { GENOMMEN.with(|n| n.set(true)) }
    antwort
}

/// Wo im Widget des Controllers das laufende Ereignis geschah: GDK nennt die
/// Stelle in seiner Flaeche (dem Fenster).
unsafe fn stelle(g: &Gtk, c: P) -> (f64, f64) {
    let e = (g.gtk_event_controller_get_current_event)(c);
    let w = (g.gtk_event_controller_get_widget)(c);
    let (mut x, mut y) = (0.0, 0.0);
    if e.is_null() || w.is_null() || (g.gdk_event_get_position)(e, &mut x, &mut y) == 0 { return (-1.0, -1.0); }
    let n = (g.gtk_widget_get_native)(w);
    if n.is_null() { return (x, y); }
    let (mut nx, mut ny) = (0.0, 0.0);
    (g.gtk_native_get_surface_transform)(n, &mut nx, &mut ny);
    let (mut a, mut b) = (x, y);
    if (g.gtk_widget_translate_coordinates)(n, w, x - nx, y - ny, &mut a, &mut b) == 0 { return (x, y); }
    (a, b)
}

/// Der Zustand der Tasten und Knoepfe; ein gesendetes Ereignis bringt ihn mit.
unsafe fn zustand(g: &Gtk, c: P) -> c_uint {
    match GESENDET.with(|s| s.get()) {
        Some(s) => s.zustand,
        None => (g.gtk_event_controller_get_current_event_state)(c) as c_uint,
    }
}

/// Der gehaltene Knopf aus dem Zustand.
fn gehalten(z: c_uint) -> i64 { (1..=3).find(|i| z & (KNOPF1 << (i - 1)) != 0).unwrap_or(0) }

unsafe fn klick(c: P, n: c_int, x: f64, y: f64, d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    let knopf = match GESENDET.with(|s| s.get()) {
        Some(s) => s.knopf,
        None => (g.gtk_gesture_single_get_current_button)(c) as i64,
    };
    melden(d, Ereignis { x, y, knopf, klicks: n as i64, rad: 0.0, taste: 0, zustand: zustand(g, c) })
}

unsafe extern "C" fn gedrueckt(c: P, n: c_int, x: f64, y: f64, d: P) {
    if klick(c, n, x, y, d) != 0 {
        // genommen: die anderen Gesten (und GTK selbst) sehen den Klick nicht
        if let Some(g) = GTK.get() { (g.gtk_gesture_set_state)(c, 1 /* CLAIMED */); }
    }
}

unsafe extern "C" fn losgelassen(c: P, n: c_int, x: f64, y: f64, d: P) { klick(c, n, x, y, d); }

unsafe extern "C" fn bewegt(c: P, x: f64, y: f64, d: P) {
    let Some(g) = GTK.get() else { return };
    let z = zustand(g, c);
    melden(d, Ereignis { x, y, knopf: gehalten(z), klicks: 0, rad: 0.0, taste: 0, zustand: z });
}

unsafe extern "C" fn gerollt(c: P, _dx: f64, dy: f64, d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    let (x, y) = match GESENDET.with(|s| s.get()) { Some(s) => (s.x, s.y), None => stelle(g, c) };
    let z = zustand(g, c);
    melden(d, Ereignis { x, y, knopf: gehalten(z), klicks: 0, rad: dy, taste: 0, zustand: z })
}

unsafe fn taste(wert: c_uint, z: c_uint, d: P) -> GBool {
    melden(d, Ereignis { x: -1.0, y: -1.0, knopf: 0, klicks: 0, rad: 0.0, taste: wert, zustand: z })
}

unsafe extern "C" fn taste_runter(_c: P, wert: c_uint, _code: c_uint, z: c_uint, d: P) -> GBool { taste(wert, z, d) }
unsafe extern "C" fn taste_hoch(_c: P, wert: c_uint, _code: c_uint, z: c_uint, d: P) { taste(wert, z, d); }

// ------------------------------------------------------------ die Flaeche

/// GTK4_CANVAS()
pub(crate) fn canvas(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    unsafe {
        let p = (g.gtk_drawing_area_new)();
        if !p.is_null() {
            (g.gtk_widget_set_focusable)(p, 1);
            // wer hineinklickt, dem gehoeren die Tasten -- als erster an
            // der Geste der Klicks, damit eine Funktion daran es schon sieht
            let c = controller(g, p, Art4::Druck, true);
            (g.g_signal_connect_data)(c, c"pressed".as_ptr(), fokus as *const () as P,
                                      std::ptr::null_mut(), std::ptr::null_mut(), 0);
        }
        neues(r, g, p)
    }
}

unsafe extern "C" fn fokus(c: P, _n: c_int, _x: f64, _y: f64, _d: P) {
    if let Some(g) = GTK.get() {
        let w = (g.gtk_event_controller_get_widget)(c);
        if !w.is_null() { (g.gtk_widget_grab_focus)(w); }
    }
}

unsafe fn ist_flaeche(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_drawing_area_get_type)()) }

/// `GTK4_CONNECT(canvas, "draw", ziel)`: die Zeichenfunktion der Flaeche.
pub(crate) unsafe fn draw_verbinden(g: &Gtk, p: P, ziel: Ziel) -> bool {
    if !ist_flaeche(g, p) { return false; }
    let v = Box::into_raw(Box::new(Verbindung { signal: "draw".into(), ziel, objekt: p }));
    // GTK gibt die vorige Funktion frei (verbindung_frei)
    (g.gtk_drawing_area_set_draw_func)(p, zeichnen_kam as *const () as P, v as P, verbindung_frei as *const () as P);
    (g.g_object_set_data)(p, c"dh-zeichnen".as_ptr(), v as P);
    true
}

unsafe extern "C" fn zeichnen_kam(_p: P, cr: P, _b: c_int, _h: c_int, d: P) {
    zeichnen_mit(d, cr);
}

/// Die Zeichenfunktion mit `cr` als Zeichnung.
unsafe fn zeichnen_mit(d: P, cr: P) {
    if d.is_null() { return; }
    let v = &*(d as *const Verbindung);
    let vorher = FLAECHE.with(|f| f.replace(cr));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(v)));
    FLAECHE.with(|f| f.set(vorher));
}

/// GTK4_REDRAW(widget)
pub(crate) fn redraw(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    unsafe { (g.gtk_widget_queue_draw)(p) };
    Ok(())
}

/// Die Namen der Mauszeiger aus CSS -- GTK 4 nimmt jeden Namen und zeigt
/// bei einem unbekannten still den ueblichen.
const ZEIGER: &[&str] = &[
    "default", "none", "help", "pointer", "context-menu", "progress", "wait", "cell", "crosshair", "text",
    "vertical-text", "alias", "copy", "no-drop", "move", "not-allowed", "grab", "grabbing", "all-scroll",
    "col-resize", "row-resize", "n-resize", "e-resize", "s-resize", "w-resize", "ne-resize", "nw-resize",
    "sw-resize", "se-resize", "ew-resize", "ns-resize", "nesw-resize", "nwse-resize", "zoom-in", "zoom-out",
    "dnd-ask", "all-resize",
];

/// GTK4_SET_CURSOR(widget, name): der Mauszeiger ueber dem Widget, mit den
/// Namen aus CSS; "" = wieder der uebliche.
pub(crate) fn set_cursor(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    let name = r.text(1)?;
    if !name.is_empty() && !ZEIGER.contains(&name) {
        return Err(r.fehler(&format!("einen Mauszeiger '{}' gibt es nicht (etwa \"pointer\", \"grab\", \"crosshair\")", name)));
    }
    let c = c_text(r, name)?;
    unsafe { (g.gtk_widget_set_cursor_from_name)(p, if name.is_empty() { std::ptr::null() } else { c.as_ptr() }) };
    Ok(())
}

/// GTK4_GET_CURSOR$(widget): der Name des Mauszeigers, "" = der uebliche.
pub(crate) fn get_cursor(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    let t = unsafe {
        let z = (g.gtk_widget_get_cursor)(p);
        if z.is_null() { String::new() } else { aus_c((g.gdk_cursor_get_name)(z)) }
    };
    r.gib_text(&t);
    Ok(())
}

unsafe extern "C" fn anhaengen(ziel: P, daten: *const u8, n: c_uint) -> c_int {
    (*(ziel as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(daten, n as usize));
    0
}

/// Eine Flaeche von cairo als PNG in eine Datei.
unsafe fn png_schreiben(r: &Ruf, g: &Gtk, flaeche: P, pfad: &str) -> Result<(), Fehler> {
    let mut strom: Vec<u8> = Vec::new();
    let s = (g.cairo_surface_write_to_png_stream)(flaeche, anhaengen as *const () as P, &mut strom as *mut Vec<u8> as P);
    let fertig = if s != 0 { Err(aus_c((g.cairo_status_to_string)(s))) } else { std::fs::write(pfad, &strom).map_err(|e| e.to_string()) };
    fertig.map_err(|e| r.fehler(&format!("'{}' laesst sich nicht schreiben ({})", pfad, e)))
}

/// GTK4_CANVAS_SAVE(canvas, path, width, height, scale = 1): laesst die
/// Zeichenfunktion in eine Datei zeichnen -- PNG, PDF oder SVG.
pub(crate) fn save(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if !unsafe { ist_flaeche(g, p) } { return Err(falsche_art(r, art, ART)); }
    let pfad = r.text(1)?;
    let (b, h) = (r.zahl(2)?, r.zahl(3)?);
    let fein = if r.anzahl() > 4 { r.zahl(4)? } else { 1.0 };
    for (name, n) in [("width", b * fein), ("height", h * fein)] {
        if !(1.0..=16384.0).contains(&n) { return Err(r.fehler(&format!("{} mal scale muss zwischen 1 und 16384 liegen, nicht {}", name, n))); }
    }
    let (b, h) = (b * fein, h * fein);
    let endung = Path::new(pfad).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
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
        zeichnen_mit((g.g_object_get_data)(p, c"dh-zeichnen".as_ptr()), cr);
        (g.cairo_destroy)(cr);
        let fertig = if endung == "png" { png_schreiben(r, g, flaeche, pfad) } else {
            (g.cairo_surface_finish)(flaeche);
            std::fs::write(pfad, &strom).map_err(|e| r.fehler(&format!("'{}' laesst sich nicht schreiben ({})", pfad, e)))
        };
        (g.cairo_surface_destroy)(flaeche);
        fertig
    }
}

/// GTK4_SNAPSHOT(widget, path): das Widget, wie es auf dem Schirm steht, als PNG.
pub(crate) fn snapshot(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    let pfad = r.text(1)?;
    unsafe {
        let (b, h) = ((g.gtk_widget_get_width)(p), (g.gtk_widget_get_height)(p));
        if (g.gtk_widget_get_mapped)(p) == 0 || b < 1 || h < 1 { return Err(falsche_art(r, art, "ist nicht zu sehen")); }
        // Was eben erst geaendert wurde, hat noch keine Lage (die bekaeme es
        // erst mit dem naechsten Bild), und so zeichnete GTK es nicht: das
        // Fenster jetzt verteilen.
        let wurzel = (g.gtk_widget_get_root)(p);
        if !wurzel.is_null() {
            (g.gtk_widget_allocate)(wurzel, (g.gtk_widget_get_width)(wurzel), (g.gtk_widget_get_height)(wurzel), -1, std::ptr::null_mut());
        }
        let (b, h) = ((g.gtk_widget_get_width)(p), (g.gtk_widget_get_height)(p));
        // frisch gezeichnet: ein GtkWidgetPaintable naehme den Stand des
        // letzten Bilds auf dem Schirm
        let s = (g.gtk_snapshot_new)();
        let eltern = (g.gtk_widget_get_parent)(p);
        if eltern.is_null() {
            let bild = (g.gtk_widget_paintable_new)(p);
            (g.gdk_paintable_snapshot)(bild, s, b as f64, h as f64);
            (g.g_object_unref)(bild);
        } else {
            // snapshot_child setzt das Widget an seine Lage im Elternteil
            let (mut x, mut y) = (0f64, 0f64);
            (g.gtk_widget_translate_coordinates)(p, eltern, 0.0, 0.0, &mut x, &mut y);
            (g.gtk_snapshot_translate)(s, &[-x as f32, -y as f32]);
            (g.gtk_widget_snapshot_child)(eltern, p, s);
        }
        let knoten = (g.gtk_snapshot_free_to_node)(s);
        let flaeche = (g.cairo_image_surface_create)(0 /* ARGB32 */, b, h);
        let cr = (g.cairo_create)(flaeche);
        if !knoten.is_null() {
            (g.gsk_render_node_draw)(knoten, cr);
            (g.gsk_render_node_unref)(knoten);
        }
        (g.cairo_destroy)(cr);
        let fertig = png_schreiben(r, g, flaeche, pfad);
        (g.cairo_surface_destroy)(flaeche);
        fertig
    }
}

// ------------------------------------------------------------ zeichnen

/// Die Zeichnung, die gerade entsteht.
fn cr(r: &Ruf) -> Result<P, Fehler> {
    let c = FLAECHE.with(|f| f.get());
    if c.is_null() {
        return Err(r.fehler("gezeichnet wird in der Funktion an \"draw\" -- GTK4_CONNECT(canvas, \"draw\", funktion)"));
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

unsafe fn quelle(g: &Gtk, c: P, f: Farbe) {
    (g.cairo_set_source_rgba)(c, f.r as f64, f.g as f64, f.b as f64, f.a as f64);
}

/// Alles, womit ein Strich beginnt: Farbe, Staerke, Strichelung.
unsafe fn stift(g: &Gtk, c: P, f: Farbe, breit: f64, strichel: f64) {
    (g.cairo_new_path)(c);
    quelle(g, c, f);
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

/// GTK4_DRAW_SCALE(scale, x = 0, y = 0): ab hier liegt der Nullpunkt bei x, y,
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

/// GTK4_DRAW_ROTATE(degrees, x = 0, y = 0): alles Folgende gedreht, im
/// Uhrzeigersinn (y zeigt nach unten), um den Punkt x, y.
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

/// GTK4_DRAW_LINE(x1, y1, x2, y2, color, width = 1, dash = 0)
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

/// GTK4_DRAW_CURVE(x1, y1, x2, y2, x3, y3, x4, y4, color, width = 1, dash = 0):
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

/// GTK4_DRAW_RECT(x, y, width, height, color, radius = 0, line = 0)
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

/// GTK4_DRAW_CIRCLE(x, y, r, color, line = 0)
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

/// GTK4_DRAW_POLYGON(points, color, line = 0): points = x, y, x, y ...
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

/// GTK4_DRAW_IMAGE(path, x, y, width, height, radius = 0, opacity = 1): das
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
    let k = (g.pango_font_map_create_context)((g.pango_cairo_font_map_get_default)());
    let l = (g.pango_layout_new)(k);
    (g.g_object_unref)(k);
    (g.pango_layout_set_text)(l, t.as_ptr(), -1);
    let d = (g.pango_font_description_from_string)(s.as_ptr());
    (g.pango_layout_set_font_description)(l, d);
    (g.pango_font_description_free)(d);
    Ok(l)
}

/// GTK4_DRAW_TEXT(text, x, y, color, font = "", width = 0, align = "left", lines = 1)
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
        quelle(g, c, f);
        (g.cairo_move_to)(c, links, y);
        (g.pango_cairo_update_layout)(c, l);
        (g.pango_cairo_show_layout)(c, l);
        (g.cairo_new_path)(c);
        (g.g_object_unref)(l);
    }
    Ok(())
}

/// GTK4_DRAW_TEXT_WIDTH(text, font = "")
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

fn ereignis(r: &Ruf) -> Result<(&'static Gtk, Ereignis), Fehler> {
    let g = gtk(r)?;
    EREIGNIS.with(|e| e.get()).map(|e| (g, e)).ok_or_else(|| r.fehler(
        "kein Ereignis -- das gibt es nur in einer Funktion an \"button-press-event\", \"motion-notify-event\", \"scroll-event\", \"key-press-event\" ..."))
}

pub(crate) fn event_x(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, e) = ereignis(r)?;
    r.gib_zahl(e.x);
    Ok(())
}

pub(crate) fn event_y(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, e) = ereignis(r)?;
    r.gib_zahl(e.y);
    Ok(())
}

/// Der Knopf des Ereignisses; beim Bewegen der, der gehalten wird.
pub(crate) fn event_button(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, e) = ereignis(r)?;
    r.gib_ganz(e.knopf);
    Ok(())
}

/// 1 = ein Klick, 2 = der zweite eines Doppelklicks, 3 eines Dreifachklicks.
pub(crate) fn event_clicks(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, e) = ereignis(r)?;
    r.gib_ganz(e.klicks);
    Ok(())
}

/// Wie weit das Rad drehte: 1 = ein Schritt nach unten, -1 nach oben; ein
/// Tastfeld meldet auch Bruchteile.
pub(crate) fn event_scroll(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, e) = ereignis(r)?;
    r.gib_zahl(e.rad);
    Ok(())
}

pub(crate) fn event_key(r: &mut Ruf) -> Result<(), Fehler> {
    let (g, e) = ereignis(r)?;
    let t = if e.taste == 0 { String::new() } else { unsafe { aus_c((g.gdk_keyval_name)(e.taste)) } };
    r.gib_text(&t);
    Ok(())
}

/// GTK4_EVENT_HAS(key): ist dabei "ctrl", "shift" oder "alt" gehalten?
pub(crate) fn event_has(r: &mut Ruf) -> Result<(), Fehler> {
    let (_, e) = ereignis(r)?;
    let bit = match r.text(0)?.to_ascii_lowercase().as_str() {
        "shift" => SCHIFT, "ctrl" => STRG, "alt" => ALT,
        andere => return Err(r.fehler(&format!("key '{}' -- erwartet ctrl, shift oder alt", andere))),
    };
    r.gib_bool(e.zustand & bit != 0);
    Ok(())
}

/// GTK4_EVENT_SEND(widget, signal, x = 0, y = 0, button = 1, clicks = 1,
/// keys = ""): dasselbe Ereignis, als kaeme es von Maus oder Tastatur.
/// Liefert, ob es jemand genommen hat.
pub(crate) fn event_send(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    let signal = r.text(1)?;
    let (x, y) = (zahl_oder(r, 2, 0.0)?, zahl_oder(r, 3, 0.0)?);
    let (knopf, klicks) = (r.ganz_oder(4, 1)?, r.ganz_oder(5, 1)?);
    let tasten = if r.anzahl() > 6 { r.text(6)? } else { "" };
    let c = c_text(r, tasten)?;
    let (mut wert, mut zustand) = (0, 0);
    unsafe { (g.gtk_accelerator_parse)(c.as_ptr(), &mut wert, &mut zustand) };
    if !(-100..=100).contains(&knopf) || !(1..=3).contains(&klicks) { return Err(r.fehler("button oder clicks liegt zu weit weg")); }
    let Some(a) = Art4::von(signal) else {
        return Err(r.fehler(&format!("'{}' laesst sich nicht senden (button-press-event, button-release-event, motion-notify-event, scroll-event, key-press-event, key-release-event)", signal)));
    };
    if matches!(a, Art4::TasteDruck | Art4::TasteLos) && wert == 0 {
        return Err(r.fehler(&format!("keys '{}' nennt keine Taste (etwa \"Delete\" oder \"<Control>z\")", tasten)));
    }
    let ctl = unsafe { controller(g, p, a, false) };
    // Das Kontextmenue faengt die rechte Taste vorher (Phase CAPTURE).
    let kontext = if a == Art4::Druck && knopf == 3 { unsafe { crate::kontext::klick(g, p) } } else { std::ptr::null_mut() };
    if ctl.is_null() && kontext.is_null() { r.gib_bool(false); return Ok(()); }      // niemand hoert zu
    if a == Art4::Weg && (1..=3).contains(&knopf) { zustand |= KNOPF1 << (knopf - 1) }
    let vorher = GESENDET.with(|s| s.replace(Some(Gesendet { x, y, knopf, zustand })));
    let genommen_vorher = GENOMMEN.with(|n| n.replace(false));
    let mut antwort: GBool = 0;
    let sig = a.signal().as_ptr();
    unsafe {
        (g.g_object_ref)(p);
        if !kontext.is_null() { (g.g_signal_emit_by_name)(kontext, sig, klicks as c_int, x, y) }
        let ctl = if GENOMMEN.with(|n| n.get()) { std::ptr::null_mut() } else { ctl };
        if !ctl.is_null() { match a {
            Art4::Druck | Art4::Los => (g.g_signal_emit_by_name)(ctl, sig, klicks as c_int, x, y),
            Art4::Weg => (g.g_signal_emit_by_name)(ctl, sig, x, y),
            Art4::Rad => (g.g_signal_emit_by_name)(ctl, sig, 0.0f64, if knopf > 0 { 1.0f64 } else { -1.0f64 }, &mut antwort as *mut GBool),
            Art4::TasteDruck => (g.g_signal_emit_by_name)(ctl, sig, wert, 0 as c_uint, zustand, &mut antwort as *mut GBool),
            Art4::TasteLos => (g.g_signal_emit_by_name)(ctl, sig, wert, 0 as c_uint, zustand),
        } }
        (g.g_object_unref)(p);
    }
    GESENDET.with(|s| s.set(vorher));
    let genommen = GENOMMEN.with(|n| n.replace(genommen_vorher)) || antwort != 0;
    r.gib_bool(genommen);
    Ok(())
}
