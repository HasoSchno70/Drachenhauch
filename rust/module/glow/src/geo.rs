//! Ebene Geometrie fuer glow: Punkte, Vielecke, der Rautenwinkel. `f64`, ohne
//! Zufall und ohne Faeden.

use std::ops::{Add, Mul, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

pub const fn p(x: f64, y: f64) -> P { P { x, y } }

impl Add for P { type Output = P; fn add(self, o: P) -> P { p(self.x + o.x, self.y + o.y) } }
impl Sub for P { type Output = P; fn sub(self, o: P) -> P { p(self.x - o.x, self.y - o.y) } }
impl Mul<f64> for P { type Output = P; fn mul(self, k: f64) -> P { p(self.x * k, self.y * k) } }

impl P {
    pub fn dot(self, o: P) -> f64 { self.x * o.x + self.y * o.y }
    pub fn cross(self, o: P) -> f64 { self.x * o.y - self.y * o.x }
    pub fn len2(self) -> f64 { self.dot(self) }
    pub fn len(self) -> f64 { self.len2().sqrt() }
}

/// Vorzeichenbehaftete Flaeche eines Vielecks.
pub fn flaeche(v: &[P]) -> f64 {
    let n = v.len();
    (0..n).map(|i| v[i].cross(v[(i + 1) % n])).sum::<f64>() * 0.5
}

/// Liegt q im Vieleck (gerade/ungerade)?
pub fn im_vieleck(q: P, v: &[P]) -> bool {
    let mut drin = false;
    let mut b = v[v.len() - 1];
    for &a in v {
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y) { drin = !drin; }
        b = a;
    }
    drin
}

/// Wie weit von a nach b, bis die Strecke c-d im Weg ist (0..1)? Enden der
/// Strecke zaehlen mit, eine parallele nicht.
pub fn treffer(a: P, b: P, c: P, d: P) -> Option<f64> {
    let (r, s) = (b - a, d - c);
    let n = r.cross(s);
    if n == 0.0 { return None; }
    let t = (c - a).cross(s) / n;
    let u = (c - a).cross(r) / n;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) { Some(t) } else { None }
}

/// Wie nah kommt die Strecke a-b dem Punkt q (Quadrat des Abstands)?
pub fn abstand2(q: P, a: P, b: P) -> f64 {
    let d = b - a;
    let l2 = d.len2();
    let t = if l2 > 0.0 { ((q - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (a + d * t - q).len2()
}

/// Der Rautenwinkel, 0 bis unter 4: waechst wie der Winkel, braucht aber nur
/// eine Division.
pub fn raute(v: P) -> f64 {
    let s = v.x.abs() + v.y.abs();
    if s == 0.0 { return 0.0; }
    let w = if v.y >= 0.0 {
        if v.x >= 0.0 { v.y / s } else { 1.0 - v.x / s }
    } else if v.x < 0.0 { 2.0 - v.y / s } else { 3.0 + v.x / s };
    if w >= 4.0 { 0.0 } else { w }
}

/// Die Richtung zum Rautenwinkel (auf der Raute |x| + |y| = 1).
pub fn richtung(w: f64) -> P {
    if w < 1.0 { p(1.0 - w, w) }
    else if w < 2.0 { p(1.0 - w, 2.0 - w) }
    else if w < 3.0 { p(w - 3.0, 2.0 - w) }
    else { p(w - 3.0, w - 4.0) }
}

/// Ein Kreis als Vieleck mit n Ecken.
pub fn kreis(m: P, r: f64, n: usize) -> Vec<P> {
    (0..n).map(|i| {
        let w = i as f64 * std::f64::consts::TAU / n as f64;
        p(m.x + r * w.cos(), m.y + r * w.sin())
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raute_und_richtung_sind_ein_rundweg() {
        for i in 0..4000 {
            let w = i as f64 / 1000.0;
            assert!((raute(richtung(w)) - w).abs() < 1e-12, "{}", w);
        }
        // und sie waechst mit dem Winkel
        let mut vor = -1.0;
        for i in 0..3600 {
            let a = (i as f64 / 10.0).to_radians();
            let w = raute(p(a.cos() * 7.0, a.sin() * 7.0));
            assert!(w > vor, "{} Grad", i as f64 / 10.0);
            vor = w;
        }
    }
}
