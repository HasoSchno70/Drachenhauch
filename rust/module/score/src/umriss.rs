//! Die Umrisse der Musikzeichen, für alles, was keine Schrift lädt (ein PDF,
//! ein Plotter): Noto Music steckt im Modul (SIL OFL 1.1, siehe LICENSE).

use crate::glyphen::{GROESSE, OBERLAENGE, S};

static SCHRIFT: &[u8] = include_bytes!("../../../../daten/schriften/NotoMusic-Regular.ttf");

/// So viele Stücke hat eine Kurve.
const STUECKE: usize = 6;

#[derive(Default)]
struct Sammler { konturen: Vec<Vec<[f64; 2]>> }

impl Sammler {
    fn jetzt(&self) -> [f64; 2] { self.konturen.last().and_then(|k| k.last()).copied().unwrap_or_default() }
    fn kurve(&mut self, f: impl Fn(f64) -> [f64; 2]) {
        let Some(k) = self.konturen.last_mut() else { return };
        k.extend((1..=STUECKE).map(|i| f(i as f64 / STUECKE as f64)));
    }
}

impl ttf_parser::OutlineBuilder for Sammler {
    fn move_to(&mut self, x: f32, y: f32) { self.konturen.push(vec![[x as f64, y as f64]]); }
    fn line_to(&mut self, x: f32, y: f32) { if let Some(k) = self.konturen.last_mut() { k.push([x as f64, y as f64]); } }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.jetzt(), [x1 as f64, y1 as f64], [x as f64, y as f64]);
        self.kurve(|t| [0, 1].map(|i| (1.0 - t).powi(2) * a[i] + 2.0 * t * (1.0 - t) * b[i] + t * t * c[i]));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.jetzt(), [x1 as f64, y1 as f64], [x2 as f64, y2 as f64], [x as f64, y as f64]);
        self.kurve(|t| [0, 1].map(|i| {
            let u = 1.0 - t;
            u.powi(3) * a[i] + 3.0 * t * u * u * b[i] + 3.0 * t * t * u * c[i] + t.powi(3) * d[i]
        }));
    }
    fn close(&mut self) {}
}

/// Der Umriss eines Zeichens als EIN Vieleck, bezogen auf den Punkt, an den
/// `TEXT` es setzt, bei Schriftgröße 1 (y nach unten). Mehrere Ränder (die
/// Löcher auch) hängen an Stegen ohne Breite zusammen; weil ein Loch
/// andersherum läuft, bleibt es beim Füllen frei.
pub fn umriss(code: u32) -> Option<Vec<[f64; 2]>> {
    let f = ttf_parser::Face::parse(SCHRIFT, 0).ok()?;
    let mut s = Sammler::default();
    f.outline_glyph(f.glyph_index(char::from_u32(code)?)?, &mut s)?;
    let mut aus: Vec<[f64; 2]> = Vec::new();
    for k in &s.konturen {
        aus.extend(k);
        aus.push(k[0]);
        if aus[0] != k[0] { aus.push(aus[0]); }
    }
    let g = GROESSE * S;
    Some(aus.into_iter().map(|[x, y]| [x / g, (OBERLAENGE - y) / g]).collect())
}

/// Der Umriss als Pfad für ein SVG, bezogen wie `umriss`.
pub fn pfad(code: u32) -> Option<String> {
    let f = ttf_parser::Face::parse(SCHRIFT, 0).ok()?;
    let mut p = Pfad::default();
    f.outline_glyph(f.glyph_index(char::from_u32(code)?)?, &mut p)?;
    Some(p.0)
}

#[derive(Default)]
struct Pfad(String);

impl Pfad {
    fn dazu(&mut self, art: char, punkte: &[[f32; 2]]) {
        let g = GROESSE * S;
        let z = |x: f64| crate::modell::zahl((x * 10_000.0).round() / 10_000.0);
        let p: Vec<String> = punkte.iter().map(|[x, y]| format!("{} {}", z(*x as f64 / g), z((OBERLAENGE - *y as f64) / g))).collect();
        self.0.push_str(&format!("{}{}", art, p.join(" ")));
    }
}

impl ttf_parser::OutlineBuilder for Pfad {
    fn move_to(&mut self, x: f32, y: f32) { self.dazu('M', &[[x, y]]); }
    fn line_to(&mut self, x: f32, y: f32) { self.dazu('L', &[[x, y]]); }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) { self.dazu('Q', &[[x1, y1], [x, y]]); }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) { self.dazu('C', &[[x1, y1], [x2, y2], [x, y]]); }
    fn close(&mut self) { self.0.push('Z'); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glyphen as gl;

    /// Fläche mit Vorzeichen (Trapeze).
    fn flaeche(p: &[[f64; 2]]) -> f64 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); (a[0] * b[1] - b[0] * a[1]) / 2.0 }).sum() }

    #[test]
    fn umrisse_passen_zur_tafel() {
        for g in gl::ALLE {
            let u = umriss(g.code).unwrap_or_else(|| panic!("{:X}", g.code));
            let g0 = GROESSE * S;
            let rand = |i: usize, f: fn(f64, f64) -> f64, s: f64| u.iter().map(|p| p[i]).fold(s, f) * g0;
            let (links, rechts) = (rand(0, f64::min, f64::MAX), rand(0, f64::max, f64::MIN));
            let (oben, unten) = (rand(1, f64::min, f64::MAX), rand(1, f64::max, f64::MIN));
            assert!((links - g.links).abs() < 3.0 && (rechts - links - g.breite).abs() < 6.0, "{:X} {} {}", g.code, links, rechts);
            assert!((OBERLAENGE - oben - g.oben).abs() < 6.0 && (OBERLAENGE - unten - g.unten).abs() < 6.0, "{:X} {} {}", g.code, oben, unten);
        }
        // Ein hohler Kopf hat ein Loch: weniger Fläche als der schwarze.
        let f = |g: gl::Glyphe| flaeche(&umriss(g.code).unwrap()).abs();
        assert!(f(gl::KOPF_HOHL) < 0.75 * f(gl::KOPF_SCHWARZ), "{} {}", f(gl::KOPF_HOHL), f(gl::KOPF_SCHWARZ));
        assert!(umriss('A' as u32).is_none_or(|u| u.is_empty()) || umriss(0x10FFFF).is_none());
    }
}
