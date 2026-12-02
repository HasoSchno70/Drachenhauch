//! Ebene Geometrie fuer nav: Punkte, Strecken, Vielecke. Alles in `f64`,
//! ohne Zufall und ohne Faeden -- dieselben Eingaben geben auf jedem System
//! dieselben Zahlen.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

pub const fn p(x: f64, y: f64) -> P { P { x, y } }

impl Add for P { type Output = P; fn add(self, o: P) -> P { p(self.x + o.x, self.y + o.y) } }
impl Sub for P { type Output = P; fn sub(self, o: P) -> P { p(self.x - o.x, self.y - o.y) } }
impl Mul<f64> for P { type Output = P; fn mul(self, k: f64) -> P { p(self.x * k, self.y * k) } }
impl Neg for P { type Output = P; fn neg(self) -> P { p(-self.x, -self.y) } }

impl P {
    pub fn dot(self, o: P) -> f64 { self.x * o.x + self.y * o.y }
    /// Kreuzprodukt (z-Anteil): > 0, wenn `o` gegen den Uhrzeigersinn von
    /// `self` liegt (in mathematischer Lage, y nach oben).
    pub fn cross(self, o: P) -> f64 { self.x * o.y - self.y * o.x }
    pub fn len2(self) -> f64 { self.dot(self) }
    pub fn len(self) -> f64 { self.len2().sqrt() }
    pub fn dist(self, o: P) -> f64 { (self - o).len() }
    pub fn dist2(self, o: P) -> f64 { (self - o).len2() }
    pub fn norm(self) -> P {
        let l = self.len();
        if l > 0.0 { self * (1.0 / l) } else { P::default() }
    }
}

/// Doppelte vorzeichenbehaftete Flaeche des Dreiecks a, b, c.
pub fn orient(a: P, b: P, c: P) -> f64 { (b - a).cross(c - a) }

/// Vorzeichenbehaftete Flaeche eines Vielecks (> 0 gegen den Uhrzeigersinn
/// in mathematischer Lage).
pub fn flaeche(v: &[P]) -> f64 {
    let n = v.len();
    let mut s = 0.0;
    for i in 0..n { s += v[i].cross(v[(i + 1) % n]); }
    s * 0.5
}

/// Liegt q im Vieleck (gerade/ungerade)?
pub fn im_vieleck(q: P, v: &[P]) -> bool {
    let n = v.len();
    let mut drin = false;
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (v[i], v[j]);
        if (a.y > q.y) != (b.y > q.y) {
            let x = a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if q.x < x { drin = !drin; }
        }
        j = i;
    }
    drin
}

/// Liegt q in einem konvexen Vieleck gegen den Uhrzeigersinn (Rand zaehlt mit)?
pub fn im_konvexen(q: P, v: &[P]) -> bool {
    let n = v.len();
    for i in 0..n {
        if orient(v[i], v[(i + 1) % n], q) < -1e-9 { return false; }
    }
    true
}

/// Der naechste Punkt der Strecke a-b zu q.
pub fn naechster_auf_strecke(q: P, a: P, b: P) -> P {
    let d = b - a;
    let l2 = d.len2();
    if l2 <= 0.0 { return a; }
    let t = ((q - a).dot(d) / l2).clamp(0.0, 1.0);
    a + d * t
}

/// Schnitt der Strecken a-b und c-d: der Anteil t auf a-b (0..1), wenn sie
/// sich schneiden.
pub fn schnitt(a: P, b: P, c: P, d: P) -> Option<f64> {
    let r = b - a;
    let s = d - c;
    let n = r.cross(s);
    if n.abs() < 1e-12 { return None; }
    let t = (c - a).cross(s) / n;
    let u = (c - a).cross(r) / n;
    if (-1e-12..=1.0 + 1e-12).contains(&t) && (-1e-12..=1.0 + 1e-12).contains(&u) { Some(t.clamp(0.0, 1.0)) } else { None }
}

/// Schneiden sich zwei Strecken echt (nicht nur an gemeinsamen Enden)?
fn kreuzen(a: P, b: P, c: P, d: P) -> bool {
    let d1 = orient(c, d, a);
    let d2 = orient(c, d, b);
    let d3 = orient(a, b, c);
    let d4 = orient(a, b, d);
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// Schneidet sich das Vieleck selbst (zwei nicht benachbarte Kanten kreuzen)?
pub fn schneidet_sich(v: &[P]) -> bool {
    let n = v.len();
    for i in 0..n {
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) { continue; }
            if kreuzen(v[i], v[(i + 1) % n], v[j], v[(j + 1) % n]) { return true; }
        }
    }
    false
}

/// Konvexe Huelle (gegen den Uhrzeigersinn, ohne Punkte auf Kanten).
pub fn huelle(punkte: &[P]) -> Vec<P> {
    let mut v: Vec<P> = punkte.to_vec();
    v.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    v.dedup();
    if v.len() < 3 { return v; }
    let mut h: Vec<P> = Vec::with_capacity(v.len() * 2);
    for &q in &v {
        while h.len() >= 2 && orient(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 { h.pop(); }
        h.push(q);
    }
    let unten = h.len() + 1;
    for &q in v.iter().rev().skip(1) {
        while h.len() >= unten && orient(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 { h.pop(); }
        h.push(q);
    }
    h.pop();
    h
}

/// Zerlegt ein einfaches Vieleck in Dreiecke (Ohren abschneiden).
pub fn in_dreiecke(v: &[P]) -> Vec<[P; 3]> {
    let mut w: Vec<P> = v.to_vec();
    if flaeche(&w) < 0.0 { w.reverse(); }
    let mut aus = Vec::new();
    let mut idx: Vec<usize> = (0..w.len()).collect();
    let mut schutz = 0;
    while idx.len() > 3 && schutz < 10_000 {
        schutz += 1;
        let n = idx.len();
        let mut gefunden = false;
        for k in 0..n {
            let (a, b, c) = (w[idx[(k + n - 1) % n]], w[idx[k]], w[idx[(k + 1) % n]]);
            if orient(a, b, c) <= 1e-12 { continue; }
            let leer = idx.iter().all(|&j| {
                let q = w[j];
                if q == a || q == b || q == c { return true; }
                !(orient(a, b, q) >= 0.0 && orient(b, c, q) >= 0.0 && orient(c, a, q) >= 0.0)
            });
            if leer {
                aus.push([a, b, c]);
                idx.remove(k);
                gefunden = true;
                break;
            }
        }
        if !gefunden { break; }
    }
    if idx.len() == 3 {
        let (a, b, c) = (w[idx[0]], w[idx[1]], w[idx[2]]);
        if orient(a, b, c).abs() > 1e-12 { aus.push([a, b, c]); }
    }
    aus
}

/// Ein Kreis als Vieleck mit n Ecken, umschrieben: der Kreis liegt ganz darin.
pub fn kreis_umschrieben(m: P, r: f64, n: usize) -> Vec<P> {
    let k = r / (std::f64::consts::PI / n as f64).cos();
    (0..n).map(|i| {
        let w = (i as f64 + 0.5) * std::f64::consts::TAU / n as f64;
        p(m.x + k * w.cos(), m.y + k * w.sin())
    }).collect()
}

/// Minkowski-Summe eines konvexen Vielecks mit einem Kreis vom Radius r,
/// angenaehert durch ein umschriebenes Achteck (liegt ganz aussen).
pub fn aufgeblasen(konvex: &[P], r: f64) -> Vec<P> {
    if r <= 0.0 { return huelle(konvex); }
    let acht = kreis_umschrieben(P::default(), r, 8);
    let mut pkt = Vec::with_capacity(konvex.len() * 8);
    for &q in konvex { for &o in &acht { pkt.push(q + o); } }
    huelle(&pkt)
}

/// Rahmen (min, max) einer Punktmenge.
pub fn rahmen(v: &[P]) -> (P, P) {
    let mut lo = p(f64::INFINITY, f64::INFINITY);
    let mut hi = p(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for q in v {
        lo.x = lo.x.min(q.x); lo.y = lo.y.min(q.y);
        hi.x = hi.x.max(q.x); hi.y = hi.y.max(q.y);
    }
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn huelle_eines_quadrats_mit_innerem_punkt() {
        let h = huelle(&[p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0), p(1.0, 1.0)]);
        assert_eq!(h.len(), 4);
        assert!(flaeche(&h) > 0.0);
    }

    #[test]
    fn ohren_eines_l_ergeben_seine_flaeche() {
        let l = [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 1.0), p(1.0, 1.0), p(1.0, 4.0), p(0.0, 4.0)];
        let d = in_dreiecke(&l);
        assert_eq!(d.len(), 4);
        let summe: f64 = d.iter().map(|t| flaeche(t)).sum();
        assert!((summe - flaeche(&l).abs()).abs() < 1e-9);
    }

    #[test]
    fn achteck_umschliesst_den_kreis() {
        let v = kreis_umschrieben(p(0.0, 0.0), 10.0, 8);
        for i in 0..360 {
            let w = (i as f64).to_radians();
            assert!(im_konvexen(p(9.999 * w.cos(), 9.999 * w.sin()), &v));
        }
    }

    #[test]
    fn selbstschnitt_erkannt() {
        assert!(schneidet_sich(&[p(0.0, 0.0), p(2.0, 2.0), p(2.0, 0.0), p(0.0, 2.0)]));
        assert!(!schneidet_sich(&[p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0)]));
    }
}
