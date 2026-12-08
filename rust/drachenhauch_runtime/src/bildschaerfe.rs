//! SVG-Bilder in jeder Groesse scharf.
//!
//! Ein IMAGE aus einem SVG (`LOADIMAGE("logo.svg")`, `IMAGE_LOAD_SVG`,
//! `IMAGE_FROM_SVG`) ist in EINER Groesse gerastert. Wird es groesser oder
//! kleiner gezeichnet -- `DRAWIMAGE` mit Breite und Hoehe, ein gui-Bild, ein
//! Sinnbild bei `GUI_SCALE` oder `GUI_WINDOW_ZOOM` --, nimmt die Laufzeit
//! eine Fassung, die in genau dieser Pixelgroesse aus dem SVG gerastert ist,
//! statt die Punkte zu strecken. Wie schriftschaerfe.rs fuer Schriften.
//!
//! Angemeldet wird beim Laden, abgemeldet bei IMAGE_FREE und sobald das Bild
//! bemalt wird (`IMAGE_DRAW_*` ueber `reupload_tex`): dann zeigt es nicht
//! mehr nur das SVG. Aufgeraeumt wird in FLIP vor dem Zeichnen, gerastert
//! beim Zeichnen. Alles im Hauptfaden.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use raylib::ffi;

/// Hoechstens so viele Fassungen rastert ein Bild; der Rest folgt im naechsten.
const JE_BILD: u32 = 4;
/// Hoechstens so viele Fassungen insgesamt (die am laengsten ungenutzten fallen).
const HOECHSTENS: usize = 48;
/// Groesser als 4096 Punkte je Seite wird keine Fassung (dann gestreckt).
const GROESSTE: i32 = 4096;

struct Quelle {
    /// Die Textur des IMAGE, fuer die die Anmeldung gilt -- eine andere
    /// Textur unter derselben Nummer meint ein anderes Bild.
    textur: u32,
    daten: Rc<Vec<u8>>,
    ordner: Option<PathBuf>,
}

struct Fassung {
    tex: Option<ffi::Texture2D>,
    zuletzt: u64,
}

#[derive(Default)]
struct Stand {
    quellen: HashMap<usize, Quelle>,
    fassungen: HashMap<(usize, i32, i32), Fassung>,
    /// Abgemeldete Fassungen: erst vor dem naechsten Zeichnen freigeben.
    weg: Vec<ffi::Texture2D>,
    bild: u64,
    budget: u32,
}

thread_local! {
    static STAND: RefCell<Stand> = RefCell::new(Stand::default());
}

/// IMAGE `h` (mit Textur `textur`) kommt aus diesem SVG.
pub fn anmelden(h: usize, textur: u32, daten: Rc<Vec<u8>>, ordner: Option<PathBuf>) {
    STAND.with(|s| {
        let mut s = s.borrow_mut();
        fassungen_weg(&mut s, h);
        s.quellen.insert(h, Quelle { textur, daten, ordner });
    });
}

/// IMAGE `h` ist kein reines SVG mehr (freigegeben oder bemalt).
pub fn abmelden(h: usize) {
    STAND.with(|s| {
        let mut s = s.borrow_mut();
        if s.quellen.remove(&h).is_some() { fassungen_weg(&mut s, h); }
    });
}

/// Kommt IMAGE `h` aus einem SVG? (IMAGE_IS_SVG)
pub fn ist_svg(h: usize) -> bool { STAND.with(|s| s.borrow().quellen.contains_key(&h)) }

fn fassungen_weg(s: &mut Stand, h: usize) {
    let keys: Vec<(usize, i32, i32)> = s.fassungen.keys().filter(|k| k.0 == h).copied().collect();
    for k in keys {
        if let Some(Fassung { tex: Some(t), .. }) = s.fassungen.remove(&k) { s.weg.push(t); }
    }
}

/// Einmal je Bild, vor dem Zeichnen.
pub fn bild_beginnen() {
    STAND.with(|s| {
        let mut s = s.borrow_mut();
        s.bild += 1;
        s.budget = JE_BILD;
        let jetzt = s.bild;
        let mut alt: Vec<(usize, i32, i32)> = s.fassungen.iter()
            .filter(|(_, f)| jetzt.saturating_sub(f.zuletzt) > 3600).map(|(k, _)| *k).collect();
        if s.fassungen.len() - alt.len() > HOECHSTENS {
            let mut rest: Vec<((usize, i32, i32), u64)> = s.fassungen.iter()
                .filter(|(k, _)| !alt.contains(k)).map(|(k, f)| (*k, f.zuletzt)).collect();
            rest.sort_by_key(|(_, z)| *z);
            let n = rest.len() - HOECHSTENS;
            alt.extend(rest.into_iter().take(n).map(|(k, _)| k));
        }
        for k in alt {
            if let Some(Fassung { tex: Some(t), .. }) = s.fassungen.remove(&k) { s.weg.push(t); }
        }
        for t in std::mem::take(&mut s.weg) { unsafe { ffi::UnloadTexture(t); } }
    });
}

/// Fuer IMAGE `h` mit der Textur `basis`, dessen Ausschnitt `src` in
/// `dw` x `dh` Pixeln erscheint: eine Fassung in passender Groesse und der
/// Ausschnitt darin. `None` = mit `basis` zeichnen wie bisher.
pub fn fuer(h: usize, basis: &ffi::Texture2D, src: ffi::Rectangle, dw: f32, dh: f32) -> Option<(ffi::Texture2D, ffi::Rectangle)> {
    if src.width == 0.0 || src.height == 0.0 || !dw.is_finite() || !dh.is_finite() { return None; }
    if basis.width <= 0 || basis.height <= 0 { return None; }
    STAND.with(|s| {
        let mut s = s.borrow_mut();
        let q = s.quellen.get(&h)?;
        if q.textur != basis.id { return None; }
        let fx = dw.abs() / src.width.abs();
        let fy = dh.abs() / src.height.abs();
        let w = (basis.width as f32 * fx).round() as i32;
        let hh = (basis.height as f32 * fy).round() as i32;
        if (w == basis.width && hh == basis.height) || w < 1 || hh < 1 || w > GROESSTE || hh > GROESSTE { return None; }
        let (daten, ordner) = (q.daten.clone(), q.ordner.clone());
        let jetzt = s.bild;
        let tex = match s.fassungen.get_mut(&(h, w, hh)) {
            Some(f) => { f.zuletzt = jetzt; f.tex? }
            None => {
                if s.budget == 0 {
                    crate::leerlauf::wecken();
                    return None;
                }
                s.budget -= 1;
                let tex = rastern(&daten, ordner.as_deref(), w, hh);
                s.fassungen.insert((h, w, hh), Fassung { tex, zuletzt: jetzt });
                tex?
            }
        };
        let (kx, ky) = (tex.width as f32 / basis.width as f32, tex.height as f32 / basis.height as f32);
        Some((tex, ffi::Rectangle { x: src.x * kx, y: src.y * ky, width: src.width * kx, height: src.height * ky }))
    })
}

fn rastern(daten: &[u8], ordner: Option<&std::path::Path>, w: i32, h: i32) -> Option<ffi::Texture2D> {
    let (mut px, bw, bh) = crate::svg::rastern(daten, ordner, w as i64, h as i64, "SVG").ok()?;
    let img = ffi::Image {
        data: px.as_mut_ptr() as *mut std::ffi::c_void,
        width: bw as i32, height: bh as i32, mipmaps: 1,
        format: 7, // PIXELFORMAT_UNCOMPRESSED_R8G8B8A8
    };
    // LoadTextureFromImage kopiert die Punkte auf die Grafikkarte; `px`
    // bleibt bis dahin am Leben.
    let t = unsafe { ffi::LoadTextureFromImage(img) };
    if t.id == 0 { return None; }
    unsafe { ffi::SetTextureFilter(t, 1 /*BILINEAR*/); }
    Some(t)
}
