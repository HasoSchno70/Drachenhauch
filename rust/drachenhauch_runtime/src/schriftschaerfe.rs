//! Schrift in jeder Groesse scharf.
//!
//! raylib backt eine Schrift EINMAL in ihrer Ladegroesse (`LOADFONT("sans",
//! 40)`) und zeichnet jede andere Groesse, indem es das Bild der Buchstaben
//! skaliert. Groesser wird es verschwommen, kleiner duenn und ungleichmaessig:
//! die gui backt ihre Sans in 40 und zeichnet sie in 16 -- aus zweieinhalb
//! Punkten nimmt der weiche Filter vier, der Rest faellt weg ("die Schrift
//! wird beim Verkleinern des Fensters undeutlich", 2026-12-08).
//!
//! Hier liegen dieselben Schriften noch einmal, gebacken in genau der
//! Pixelgroesse, in der sie erscheinen. Gezeichnet wird mit ihren Glyphen,
//! LAGE und VORSCHUB kommen weiter aus der Schrift des Programms -- so misst
//! TEXT_WIDTH, was dasteht, und kein Layout verschiebt sich.
//!
//! Gemerkt wird je Quelle (Datei + Zeichen), nicht je Handle: die gui-Sans in
//! 40 und ein `LOADFONT("sans", 16)` teilen sich ihre Groessen. Ein Font ohne
//! Datei (Bitmap aus einem Bild) und eine SDF-Schrift (scharf von sich aus)
//! melden sich gar nicht erst an.
//!
//! Alles im Hauptfaden: angemeldet und aufgeraeumt wird in FLIP vor dem
//! Zeichnen, gebacken beim Zeichnen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use raylib::ffi;

/// Hoechstens so viele Groessen backt ein Bild nach (je ~7 ms); was darueber
/// hinausgeht, kommt im naechsten Bild -- ein Zoom, der durch zwanzig Groessen
/// faehrt, stockt so nicht.
const JE_BILD: u32 = 4;
/// Hoechstens so viele gebackene Groessen insgesamt; die am laengsten nicht
/// gebrauchten fallen zuerst.
const HOECHSTENS: usize = 64;
/// Ausserhalb dieser Pixelgroessen bleibt es beim Skalieren (eine Schrift in
/// 600 Punkten waere ein riesiges Bild fuer eine Ueberschrift im Vorbeiflug).
const KLEINSTE: i32 = 4;
const GROESSTE: i32 = 256;

/// Woraus ein Font gebacken wurde.
struct Quelle {
    pfad: String,
    zeichen: Rc<Vec<i32>>,
    /// Datei + Zeichen in einem Wort: die Groessen gehoeren der Quelle.
    schluessel: u64,
}

struct Gebacken {
    /// `None`: liess sich nicht backen -- nicht jedes Bild neu versuchen.
    font: Option<ffi::Font>,
    zuletzt: u64,
}

#[derive(Default)]
struct Stand {
    /// Textur-Nummer des Programm-Fonts -> seine Quelle.
    quellen: HashMap<u32, Rc<Quelle>>,
    /// Woran `quellen` zuletzt gebaut wurde (Textur, Laenge von Pfad und
    /// Zeichen) -- gleich = nichts neu zu rechnen.
    unterschrift: Vec<(u32, usize, usize)>,
    gebacken: HashMap<(u64, i32), Gebacken>,
    /// Die Bytes je Datei, einmal gelesen.
    dateien: HashMap<String, Option<Rc<(Vec<u8>, &'static str)>>>,
    bild: u64,
    budget: u32,
}

thread_local! {
    static STAND: RefCell<Stand> = RefCell::new(Stand::default());
    /// Aus mit DHRT_NO_SHARP_TEXT: wie bis 2026.60, nur skaliert.
    static AN: bool = !crate::umgebung::schalter("DHRT_NO_SHARP_TEXT");
}

fn an() -> bool { AN.with(|a| *a) }

fn schluessel(pfad: &str, zeichen: &[i32]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    pfad.hash(&mut h);
    zeichen.hash(&mut h);
    h.finish()
}

/// Einmal je Bild, vor dem Zeichnen: welche Fonts es gibt und woraus sie
/// gebacken sind -- `(Textur, Pfad, Zeichen)`. Danach fallen gebackene
/// Groessen weg, deren Quelle es nicht mehr gibt oder die zu lange ruhten.
pub fn bild_beginnen<'a>(fonts: impl Iterator<Item = (u32, &'a str, &'a str)>) {
    if !an() { return; }
    let liste: Vec<(u32, &str, &str)> = fonts.filter(|(t, p, _)| *t != 0 && !p.is_empty()).collect();
    STAND.with(|s| {
        let mut s = s.borrow_mut();
        s.bild += 1;
        s.budget = JE_BILD;
        let unterschrift: Vec<(u32, usize, usize)> = liste.iter().map(|(t, p, z)| (*t, p.len(), z.len())).collect();
        if unterschrift != s.unterschrift {
            let mut quellen = HashMap::new();
            for (t, p, z) in &liste {
                let zeichen: Vec<i32> = z.chars().map(|c| c as i32).collect();
                let k = schluessel(p, &zeichen);
                quellen.insert(*t, Rc::new(Quelle { pfad: p.to_string(), zeichen: Rc::new(zeichen), schluessel: k }));
            }
            s.quellen = quellen;
            s.unterschrift = unterschrift;
        }
        // Aufraeumen nur HIER, vor dem Zeichnen: eine Textur, die in diesem
        // Bild schon im Stapel von rlgl steht, darf nicht verschwinden.
        let lebend: std::collections::HashSet<u64> = s.quellen.values().map(|q| q.schluessel).collect();
        let jetzt = s.bild;
        let mut weg: Vec<(u64, i32)> = s.gebacken.iter()
            .filter(|((k, _), g)| !lebend.contains(k) || jetzt.saturating_sub(g.zuletzt) > 3600)
            .map(|(k, _)| *k).collect();
        if s.gebacken.len() - weg.len() > HOECHSTENS {
            let mut rest: Vec<((u64, i32), u64)> = s.gebacken.iter()
                .filter(|(k, _)| !weg.contains(k)).map(|(k, g)| (*k, g.zuletzt)).collect();
            rest.sort_by_key(|(_, z)| *z);
            let zu_viel = rest.len() - HOECHSTENS;
            weg.extend(rest.into_iter().take(zu_viel).map(|(k, _)| k));
        }
        for k in weg {
            if let Some(Gebacken { font: Some(f), .. }) = s.gebacken.remove(&k) {
                unsafe { ffi::UnloadFont(f); }
            }
        }
        let dateien_noetig: std::collections::HashSet<String> = s.quellen.values().map(|q| q.pfad.clone()).collect();
        s.dateien.retain(|p, _| dateien_noetig.contains(p));
    });
}

/// Die Schrift zu `basis` in der Pixelgroesse von `size`, wenn es sich lohnt
/// (andere Groesse als gebacken, Quelle bekannt). `None` = mit `basis`
/// zeichnen wie bisher.
pub fn fuer(basis: &ffi::Font, size: f32) -> Option<ffi::Font> {
    if !an() || !size.is_finite() { return None; }
    let px = size.round() as i32;
    if px == basis.baseSize || !(KLEINSTE..=GROESSTE).contains(&px) { return None; }
    STAND.with(|s| {
        let mut s = s.borrow_mut();
        let q = s.quellen.get(&basis.texture.id)?.clone();
        let jetzt = s.bild;
        if let Some(g) = s.gebacken.get_mut(&(q.schluessel, px)) {
            g.zuletzt = jetzt;
            return g.font;
        }
        if s.budget == 0 {
            // Das naechste Bild holt es nach -- auch, wenn das Programm auf
            // Eingaben wartet (WINDOW_WAIT_EVENTS).
            crate::leerlauf::wecken();
            return None;
        }
        s.budget -= 1;
        let daten = match s.dateien.get(&q.pfad) {
            Some(d) => d.clone(),
            None => {
                let d = crate::graphics::schrift_daten(&q.pfad).ok().map(Rc::new);
                s.dateien.insert(q.pfad.clone(), d.clone());
                d
            }
        };
        let font = daten.and_then(|d| backen(&d.0, d.1, px, &q.zeichen));
        s.gebacken.insert((q.schluessel, px), Gebacken { font, zuletzt: jetzt });
        font
    })
}

fn backen(daten: &[u8], art: &str, px: i32, zeichen: &[i32]) -> Option<ffi::Font> {
    let art = std::ffi::CString::new(art).ok()?;
    let mut cps = zeichen.to_vec();
    let f = crate::graphics::ohne_warnungen(|| unsafe {
        ffi::LoadFontFromMemory(art.as_ptr(), daten.as_ptr(), daten.len() as i32, px,
                                cps.as_mut_ptr(), cps.len() as i32)
    });
    if f.texture.id == 0 || f.glyphs.is_null() || f.recs.is_null() || f.baseSize != px {
        if f.texture.id != 0 { unsafe { ffi::UnloadFont(f); } }
        return None;
    }
    unsafe { ffi::SetTextureFilter(f.texture, 1 /*BILINEAR*/); }
    Some(f)
}

/// Einen Lauf OHNE Zeilenumbruch zeichnen wie raylibs `DrawTextEx` -- Lage
/// und Vorschub aus `basis` (so misst ihn TEXT_WIDTH), die Glyphen aus
/// `scharf`. Mit `einrasten` sitzt jede Glyphe auf ganzen Punkten (auf einem
/// halben mischte der weiche Filter sie wieder mit dem Nachbarn); gedrehter
/// Text rastet nicht ein.
#[allow(clippy::too_many_arguments)]
pub fn lauf_zeichnen(basis: &ffi::Font, scharf: &ffi::Font, txt: &str, x: f32, y: f32,
                     size: f32, spacing: f32, farbe: ffi::Color, einrasten: bool) {
    if basis.baseSize <= 0 || basis.glyphs.is_null() || basis.recs.is_null() { return; }
    let skala = size / basis.baseSize as f32;
    let rund = |v: f32| if einrasten { v.round() } else { v };
    let y = rund(y);
    let mut dx = 0.0f32;
    for ch in txt.chars() {
        let cp = ch as i32;
        if ch != ' ' && ch != '\t' {
            unsafe { ffi::DrawTextCodepoint(*scharf, cp, ffi::Vector2 { x: rund(x + dx), y }, size, farbe); }
        }
        let i = unsafe { ffi::GetGlyphIndex(*basis, cp) }.max(0) as usize;
        let (g, rec) = unsafe { (&*basis.glyphs.add(i), &*basis.recs.add(i)) };
        dx += if g.advanceX == 0 { rec.width * skala } else { g.advanceX as f32 * skala } + spacing;
    }
}
