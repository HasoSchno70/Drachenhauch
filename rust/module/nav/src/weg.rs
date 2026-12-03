//! Wege ueber das Netz: der streng kuerzeste Weg, gesucht wie in Polyanya
//! (Cui, Harabor, Grastien 2017). Ein Suchknoten ist ein Stueck einer
//! Dreieckskante, das eine Wurzel ganz sieht; er waechst durch das Dreieck
//! dahinter weiter. Wo die Sicht an einer Ecke am Rand abreisst, wird die
//! Ecke eine neue Wurzel -- nur dort knickt ein kuerzester Weg ab. Je Ecke
//! zaehlt nur der kuerzeste Weg zu ihr (Wurzel-Beschnitt). Der erste
//! Zielknoten, der aus der Schlange kommt, ist der kuerzeste Weg.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::geo::{self, P};
use crate::netz::Netz;

#[derive(PartialEq)]
struct Offen { f: f64, nr: usize }
impl Eq for Offen {}
impl Ord for Offen {
    fn cmp(&self, o: &Self) -> Ordering {
        // kleinstes f zuerst, bei Gleichstand der aeltere Knoten
        o.f.total_cmp(&self.f).then_with(|| o.nr.cmp(&self.nr))
    }
}
impl PartialOrd for Offen { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }

struct Wurzel { p: P, g: f64, vor: Option<usize>, ecke: Option<usize> }

enum Knoten {
    /// Das Stueck l..r einer Kante (l links, von der Wurzel aus gesehen),
    /// dahinter Dreieck t, betreten ueber seine Kante `ein`.
    Kante { w: usize, l: P, r: P, t: usize, ein: usize },
    /// Am Ziel: ueber die Wurzel w, vielleicht noch um die Ecke `ueber`.
    Ende { w: usize, ueber: Option<P> },
}

/// Der naechste Punkt eines Dreiecks zu q.
fn naechster_im_dreieck(n: &Netz, t: usize, q: P) -> P {
    let (a, b, c) = (n.eck(t, 0), n.eck(t, 1), n.eck(t, 2));
    if geo::orient(a, b, q) >= 0.0 && geo::orient(b, c, q) >= 0.0 && geo::orient(c, a, q) >= 0.0 { return q; }
    let mut beste = geo::naechster_auf_strecke(q, a, b);
    for (u, v) in [(b, c), (c, a)] {
        let s = geo::naechster_auf_strecke(q, u, v);
        if s.dist2(q) < beste.dist2(q) { beste = s; }
    }
    beste
}

/// Der Weg von a nach b. `naechst`: ist b nicht erreichbar, so nah heran
/// wie moeglich; sonst None.
pub fn suchen(n: &Netz, a: P, b: P, naechst: bool) -> Option<Vec<P>> {
    let sa = n.naechster(a)?;
    let sb = n.naechster(b)?;
    n.finden(sa)?;
    n.finden(sb)?;
    match Suche::neu(n, sa, sb).laufen() {
        Ok(v) => Some(v),
        Err(erreicht) => {
            if !naechst { return None; }
            // Das erreichte Dreieck, das dem Ziel am naechsten kommt.
            let mut beste: Option<(f64, P)> = None;
            for (t, &ja) in erreicht.iter().enumerate() {
                if !ja { continue; }
                let q = naechster_im_dreieck(n, t, sb);
                let d = q.dist2(sb);
                if beste.map_or(true, |(bd, _)| d < bd) { beste = Some((d, q)); }
            }
            Suche::neu(n, sa, beste?.1).laufen().ok()
        }
    }
}

/// Hat u-v die Wurzel x auf seiner Geraden (eine Ecke der Kante, oder der
/// Start liegt auf der Kante)? Dann sieht x die Kante nicht von vorn.
fn auf_der_geraden(x: P, u: P, v: P) -> bool {
    geo::orient(u, v, x).abs() <= 1e-9 * u.dist(v).max(1e-300)
}

/// Der Teil [t0, t1] von u + t*(v - u), t in 0..1, in dem f(t) >= 0 ist
/// (f linear, f(0) = fu, f(1) = fv).
fn nicht_negativ(fu: f64, fv: f64, (t0, t1): (f64, f64)) -> (f64, f64) {
    if fu >= 0.0 && fv >= 0.0 { return (t0, t1); }
    if fu < 0.0 && fv < 0.0 { return (1.0, 0.0); }
    let s = fu / (fu - fv);
    if fu < 0.0 { (t0.max(s), t1) } else { (t0, t1.min(s)) }
}

struct Suche<'a> {
    n: &'a Netz,
    z: P,
    ziel_d: Vec<bool>,
    erreicht: Vec<bool>,
    wurzeln: Vec<Wurzel>,
    beste_g: Vec<f64>,
    knoten: Vec<Knoten>,
    schlange: BinaryHeap<Offen>,
}

impl<'a> Suche<'a> {
    fn neu(n: &'a Netz, s: P, z: P) -> Suche<'a> {
        let mut ziel_d = vec![false; n.dreiecke.len()];
        for t in n.alle_mit(z) { ziel_d[t] = true; }
        let mut su = Suche {
            n, z, ziel_d,
            erreicht: vec![false; n.dreiecke.len()],
            wurzeln: vec![Wurzel { p: s, g: 0.0, vor: None, ecke: None }],
            beste_g: vec![f64::INFINITY; n.ecken.len()],
            knoten: Vec::new(),
            schlange: BinaryHeap::new(),
        };
        let start = n.alle_mit(s);
        su.saeen(0, &start);
        su
    }

    fn schieben(&mut self, k: Knoten, f: f64) {
        self.schlange.push(Offen { f, nr: self.knoten.len() });
        self.knoten.push(k);
    }

    /// Von der Wurzel w aus in jedes Dreieck, in dem sie liegt.
    fn saeen(&mut self, w: usize, dreiecke: &[usize]) {
        let (x, g) = (self.wurzeln[w].p, self.wurzeln[w].g);
        for &t in dreiecke {
            self.erreicht[t] = true;
            if self.ziel_d[t] {
                self.schieben(Knoten::Ende { w, ueber: None }, g + x.dist(self.z));
                continue;
            }
            for k in 0..3 {
                let (u, v) = (self.n.eck(t, k), self.n.eck(t, k + 1));
                if auf_der_geraden(x, u, v) { continue; }
                if let Some(nb) = self.n.nachbarn[t][k] { self.kante(w, u, v, t, k, nb); }
            }
        }
    }

    /// Ein Knoten fuer das Stueck p..q der Kante k von t, mit Dreieck nb
    /// dahinter.
    fn kante(&mut self, w: usize, p: P, q: P, t: usize, k: usize, nb: usize) {
        if p.dist2(q) < 1e-24 { return; }
        let x = self.wurzeln[w].p;
        let o = geo::orient(x, p, q);
        let (l, r) = if o > 0.0 { (q, p) } else if o < 0.0 { (p, q) } else { return };
        // nb laeuft die gemeinsame Kante andersherum: sie beginnt dort bei t[k+1].
        let anfang = self.n.dreiecke[t][(k + 1) % 3];
        let Some(ein) = (0..3).find(|&j| self.n.dreiecke[nb][j] == anfang) else { return };
        let f = self.wurzeln[w].g + schaetzung(x, l, r, self.z);
        self.schieben(Knoten::Kante { w, l, r, t: nb, ein }, f);
    }

    /// Die Ecke e wird Wurzel, wenn der Weg zu ihr ueber w kuerzer ist als
    /// jeder bisher.
    fn ecke_wurzel(&mut self, w: usize, e: usize) {
        if !self.n.am_rand[e] { return; }
        let q = self.n.ecken[e];
        let g = self.wurzeln[w].g + self.wurzeln[w].p.dist(q);
        if g >= self.beste_g[e] { return; }
        self.beste_g[e] = g;
        self.wurzeln.push(Wurzel { p: q, g, vor: Some(w), ecke: Some(e) });
        let neu = self.wurzeln.len() - 1;
        let fach = self.n.faecher[e].clone();
        self.saeen(neu, &fach);
    }

    fn laufen(mut self) -> Result<Vec<P>, Vec<bool>> {
        while let Some(Offen { nr, .. }) = self.schlange.pop() {
            match self.knoten[nr] {
                Knoten::Ende { w, ueber } => return Ok(self.weg(w, ueber)),
                Knoten::Kante { w, l, r, t, ein } => {
                    let wu = &self.wurzeln[w];
                    // ueberholt: die Ecke hat inzwischen einen kuerzeren Weg
                    if let Some(e) = wu.ecke { if wu.g > self.beste_g[e] { continue; } }
                    self.ausbauen(w, l, r, t, ein);
                }
            }
        }
        Err(self.erreicht)
    }

    fn ausbauen(&mut self, w: usize, l: P, r: P, t: usize, ein: usize) {
        let x = self.wurzeln[w].p;
        let g = self.wurzeln[w].g;
        self.erreicht[t] = true;
        if self.ziel_d[t] {
            let z = self.z;
            if geo::orient(x, l, z) <= 0.0 && geo::orient(x, r, z) >= 0.0 {
                self.schieben(Knoten::Ende { w, ueber: None }, g + x.dist(z));
            } else {
                let (dl, dr) = (x.dist(l) + l.dist(z), x.dist(r) + r.dist(z));
                let (ueber, d) = if dl <= dr { (l, dl) } else { (r, dr) };
                self.schieben(Knoten::Ende { w, ueber: Some(ueber) }, g + d);
            }
            return;
        }
        // Die beiden anderen Kanten: was die Wurzel durch l..r von ihnen sieht.
        for k in [(ein + 1) % 3, (ein + 2) % 3] {
            let Some(nb) = self.n.nachbarn[t][k] else { continue };
            let (u, v) = (self.n.eck(t, k), self.n.eck(t, k + 1));
            // rechts von x->l: -orient >= 0; links von x->r: orient >= 0
            let b = nicht_negativ(-geo::orient(x, l, u), -geo::orient(x, l, v), (0.0, 1.0));
            let (t0, t1) = nicht_negativ(geo::orient(x, r, u), geo::orient(x, r, v), b);
            if t1 - t0 <= 1e-12 { continue; }
            self.kante(w, u + (v - u) * t0, u + (v - u) * t1, t, k, nb);
        }
        // Reisst die Sicht an einer Ecke der Eintrittskante ab, wird sie Wurzel.
        for j in [ein, (ein + 1) % 3] {
            let e = self.n.dreiecke[t][j];
            let q = self.n.ecken[e];
            if q.dist2(l) < 1e-18 || q.dist2(r) < 1e-18 { self.ecke_wurzel(w, e); }
        }
    }

    fn weg(&self, w: usize, ueber: Option<P>) -> Vec<P> {
        let mut v = vec![self.z];
        if let Some(u) = ueber { v.push(u); }
        let mut w = Some(w);
        while let Some(i) = w {
            v.push(self.wurzeln[i].p);
            w = self.wurzeln[i].vor;
        }
        v.reverse();
        aufraeumen(v)
    }
}

/// Wie weit es von x durch das Stueck l..r mindestens bis z ist: liegt z
/// auf derselben Seite wie x, zaehlt sein Spiegelbild.
fn schaetzung(x: P, l: P, r: P, z: P) -> f64 {
    let (ox, oz) = (geo::orient(l, r, x), geo::orient(l, r, z));
    let zz = if ox * oz > 0.0 {
        let d = r - l;
        let s = (z - l).dot(d) / d.dot(d);
        let fuss = l + d * s;
        fuss + (fuss - z)
    } else { z };
    if geo::orient(x, l, zz) <= 0.0 && geo::orient(x, r, zz) >= 0.0 { return x.dist(zz); }
    (x.dist(l) + l.dist(zz)).min(x.dist(r) + r.dist(zz))
}

fn aufraeumen(v: Vec<P>) -> Vec<P> {
    let mut aus: Vec<P> = Vec::with_capacity(v.len());
    for q in v {
        if aus.last().map_or(true, |l: &P| l.dist2(q) > 1e-18) { aus.push(q); }
        // Eine Ecke, an der der Weg gerade weitergeht, ist keine.
        while aus.len() >= 3 {
            let (a, b, c) = (aus[aus.len() - 3], aus[aus.len() - 2], aus[aus.len() - 1]);
            if geo::orient(a, b, c).abs() <= 1e-9 * a.dist(c) && (b - a).dot(c - b) > 0.0 {
                aus.remove(aus.len() - 2);
            } else { break; }
        }
    }
    if aus.len() == 1 { aus.push(aus[0]); }
    aus
}

pub fn laenge(v: &[P]) -> f64 { v.windows(2).map(|w| w[0].dist(w[1])).sum() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::p;
    use crate::netz::Welt;

    fn rechteck(x: f64, y: f64, w: f64, h: f64) -> Vec<P> { vec![p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)] }

    /// Abstand eines Punktes zu einem achsenparallelen Rechteck (0 innen).
    fn abstand_rechteck(q: P, x: f64, y: f64, w: f64, h: f64) -> f64 {
        let dx = (x - q.x).max(0.0).max(q.x - (x + w));
        let dy = (y - q.y).max(0.0).max(q.y - (y + h));
        (dx * dx + dy * dy).sqrt()
    }

    #[test]
    fn ecke_eines_l_wird_genau_beruehrt() {
        let mut w = Welt::neu(0.0);
        w.umriss_setzen(vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 20.0), p(20.0, 20.0), p(20.0, 100.0), p(0.0, 100.0)]);
        let v = suchen(w.netz(), p(90.0, 10.0), p(10.0, 90.0), false).unwrap();
        assert_eq!(v.len(), 3, "{:?}", v);
        assert!(v[1].dist(p(20.0, 20.0)) < 1e-9, "{:?}", v);
        assert!((laenge(&v) - (p(90.0, 10.0).dist(p(20.0, 20.0)) + p(20.0, 20.0).dist(p(10.0, 90.0)))).abs() < 1e-9);
    }

    #[test]
    fn gerade_wenn_frei() {
        let mut w = Welt::neu(5.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 300.0, 200.0));
        w.hindernis(rechteck(140.0, 0.0, 20.0, 50.0), None, true);
        let v = suchen(w.netz(), p(20.0, 150.0), p(280.0, 150.0), false).unwrap();
        assert_eq!(v, vec![p(20.0, 150.0), p(280.0, 150.0)]);
    }

    #[test]
    fn weg_haelt_abstand_zu_jedem_hindernis() {
        let r = 8.0;
        let mut w = Welt::neu(r);
        w.umriss_setzen(rechteck(0.0, 0.0, 600.0, 400.0));
        let kisten: Vec<(f64, f64, f64, f64)> = (0..30).map(|i| {
            let i = i as f64;
            (40.0 + (i * 137.0) % 500.0, 30.0 + (i * 71.0) % 320.0, 20.0 + (i * 13.0) % 40.0, 15.0 + (i * 29.0) % 45.0)
        }).collect();
        for &(x, y, bw, bh) in &kisten { w.hindernis(rechteck(x, y, bw, bh), None, true); }
        let n = w.netz();
        let mut z = crate::figuren::Zufall(11);
        let mut wege = 0;
        for _ in 0..200 {
            let a = n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()).unwrap();
            let b = n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()).unwrap();
            let Some(v) = suchen(n, a, b, false) else { continue };
            wege += 1;
            for s in v.windows(2) {
                for k in 0..=50 {
                    let q = s[0] + (s[1] - s[0]) * (k as f64 / 50.0);
                    for &(x, y, bw, bh) in &kisten {
                        assert!(abstand_rechteck(q, x, y, bw, bh) >= r - 1e-6, "{:?} zu nah an {:?}", q, (x, y, bw, bh));
                    }
                    assert!(q.x >= r - 1e-6 && q.y >= r - 1e-6 && q.x <= 600.0 - r + 1e-6 && q.y <= 400.0 - r + 1e-6);
                }
            }
        }
        assert!(wege > 150, "nur {} Wege", wege);
    }

    /// Der Weg ist der streng kuerzeste: gleich lang wie der kuerzeste im
    /// Sichtbarkeitsgraphen ueber die Randecken, einer ganz anderen Rechnung.
    /// (A* ueber Kantenmitten mit Trichter lag hier bis zu 60 % darueber.)
    #[test]
    fn weg_ist_der_kuerzeste() {
        const GRENZE: f64 = 1e-9;
        let mut w = Welt::neu(8.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 600.0, 400.0));
        for i in 0..15 {
            let i = i as f64;
            w.hindernis(rechteck(40.0 + (i * 137.0) % 500.0, 30.0 + (i * 71.0) % 320.0, 20.0 + (i * 13.0) % 40.0, 15.0 + (i * 29.0) % 45.0), None, true);
        }
        let n = w.netz();
        let sieht = |u: P, v: P| -> bool {
            n.strahl(u, v) >= 1.0 - 1e-7 && (1..4).all(|k| n.begehbar(u + (v - u) * (k as f64 / 4.0)))
        };
        let mut ecken: Vec<P> = Vec::new();
        for &(a, b) in &n.rand {
            for q in [a, b] { if !ecken.iter().any(|e| e.dist(q) < 1e-9) { ecken.push(q); } }
        }
        let m = ecken.len();
        let mut sicht = vec![vec![false; m]; m];
        for i in 0..m { for j in i + 1..m { let s = sieht(ecken[i], ecken[j]); sicht[i][j] = s; sicht[j][i] = s; } }
        let kuerzester = |a: P, b: P| -> f64 {
            if sieht(a, b) { return a.dist(b); }
            let von_a: Vec<bool> = ecken.iter().map(|&e| sieht(a, e)).collect();
            let zu_b: Vec<bool> = ecken.iter().map(|&e| sieht(e, b)).collect();
            let mut d: Vec<f64> = (0..m).map(|i| if von_a[i] { a.dist(ecken[i]) } else { f64::INFINITY }).collect();
            let mut fertig = vec![false; m];
            let mut best = f64::INFINITY;
            loop {
                let Some(i) = (0..m).filter(|&i| !fertig[i] && d[i].is_finite()).min_by(|&x, &y| d[x].total_cmp(&d[y])) else { break };
                if d[i] >= best { break; }
                fertig[i] = true;
                if zu_b[i] { best = best.min(d[i] + ecken[i].dist(b)); }
                for j in 0..m {
                    if sicht[i][j] && !fertig[j] { let nd = d[i] + ecken[i].dist(ecken[j]); if nd < d[j] { d[j] = nd; } }
                }
            }
            best
        };
        let mut z = crate::figuren::Zufall(5);
        let (mut schlimmste, mut summe, mut wege) = (0.0f64, 0.0, 0);
        for _ in 0..300 {
            let a = n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()).unwrap();
            let b = n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()).unwrap();
            let Some(v) = suchen(n, a, b, false) else { continue };
            let k = kuerzester(a, b);
            assert!(k.is_finite(), "kein Sichtweg von {:?} nach {:?}", a, b);
            let l = laenge(&v);
            assert!(l >= k * (1.0 - 1e-9), "Weg {} kuerzer als der kuerzeste {}", l, k);
            schlimmste = schlimmste.max(l / k - 1.0);
            summe += l / k - 1.0;
            wege += 1;
        }
        println!("{} Wege, im Mittel {:.2} %, hoechstens {:.2} % laenger", wege, 100.0 * summe / wege as f64, 100.0 * schlimmste);
        assert!(wege > 250);
        assert!(schlimmste <= GRENZE, "bis {:.4} % laenger", 100.0 * schlimmste);
    }

    #[test]
    fn ueberlappende_und_konkave_hindernisse() {
        let mut w = Welt::neu(0.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 200.0, 200.0));
        w.hindernis(rechteck(20.0, 20.0, 40.0, 40.0), None, true);
        w.hindernis(rechteck(40.0, 40.0, 40.0, 40.0), None, true);
        // ein U mit der Oeffnung nach oben
        w.hindernis(vec![p(100.0, 100.0), p(110.0, 100.0), p(110.0, 170.0), p(170.0, 170.0), p(170.0, 100.0), p(180.0, 100.0), p(180.0, 180.0), p(100.0, 180.0)], None, true);
        let n = w.netz();
        assert!(!n.begehbar(p(50.0, 50.0)));   // im Ueberlapp
        assert!(!n.begehbar(p(30.0, 30.0)));
        assert!(!n.begehbar(p(70.0, 70.0)));
        assert!(n.begehbar(p(70.0, 30.0)));    // neben dem Ueberlapp
        assert!(n.begehbar(p(140.0, 140.0)));  // im U
        assert!(!n.begehbar(p(105.0, 140.0))); // im Arm
        assert!(!n.begehbar(p(140.0, 175.0))); // im Boden
        let v = suchen(n, p(140.0, 140.0), p(140.0, 190.0), false).unwrap();
        assert!(laenge(&v) > 100.0, "um das U herum: {:?}", v);
    }

    #[test]
    fn tuer_zu_kein_weg() {
        let mut w = Welt::neu(4.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 200.0, 100.0));
        w.hindernis(rechteck(95.0, 0.0, 10.0, 40.0), None, true);
        w.hindernis(rechteck(95.0, 60.0, 10.0, 40.0), None, true);
        let tuer = w.hindernis(rechteck(95.0, 40.0, 10.0, 20.0), None, true);
        assert!(suchen(w.netz(), p(20.0, 50.0), p(180.0, 50.0), false).is_none());
        let nah = suchen(w.netz(), p(20.0, 50.0), p(180.0, 50.0), true).unwrap();
        assert!(nah.last().unwrap().x < 95.0);
        w.hindernisse.get_mut(&tuer).unwrap().aktiv = false;
        w.veraltet();
        assert!(suchen(w.netz(), p(20.0, 50.0), p(180.0, 50.0), false).is_some());
    }

    #[test]
    fn neubau_gibt_dieselben_wege() {
        let bauen = || {
            let mut w = Welt::neu(6.0);
            w.umriss_setzen(rechteck(0.0, 0.0, 500.0, 300.0));
            for i in 0..12 { let i = i as f64; w.hindernis(rechteck(30.0 + i * 37.0, 40.0 + (i * 53.0) % 200.0, 18.0, 30.0), None, true); }
            w.hindernis(geo::kreis_umschrieben(p(250.0, 150.0), 30.0, 32), Some((p(250.0, 150.0), 30.0)), true);
            let v = suchen(w.netz(), p(10.0, 10.0), p(490.0, 290.0), false).unwrap();
            v.iter().map(|q| (q.x.to_bits(), q.y.to_bits())).collect::<Vec<_>>()
        };
        assert_eq!(bauen(), bauen());
    }

    #[test]
    fn dreihundert_hindernisse_bauen() {
        let mut w = Welt::neu(8.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 2000.0, 1500.0));
        for i in 0..300 {
            let i = i as f64;
            w.hindernis(rechteck(20.0 + (i * 397.0) % 1900.0, 20.0 + (i * 211.0) % 1400.0, 10.0 + (i * 7.0) % 50.0, 10.0 + (i * 11.0) % 40.0), None, true);
        }
        let start = std::time::Instant::now();
        let n = w.netz();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(suchen(n, p(10.0, 10.0), p(1990.0, 1490.0), false).is_some());
        // Wege quer durch das Feld
        let mut z = crate::figuren::Zufall(3);
        let start = std::time::Instant::now();
        for _ in 0..200 {
            let a = n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()).unwrap();
            let b = n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()).unwrap();
            suchen(n, a, b, false);
        }
        let us = start.elapsed().as_secs_f64() * 1e6 / 200.0;
        eprintln!("300 Hindernisse: {} Dreiecke, Bau {:.1} ms, Weg im Mittel {:.0} us", n.frei_liste.len(), ms, us);
    }

    #[test]
    fn sicht_gegen_echte_umrisse() {
        let mut w = Welt::neu(10.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 300.0, 100.0));
        w.hindernis(rechteck(100.0, 20.0, 20.0, 60.0), None, true);
        w.hindernis(rechteck(200.0, 20.0, 20.0, 60.0), None, false); // Zaun
        assert!(w.sicht(p(10.0, 50.0), p(90.0, 50.0)) >= 1.0);
        assert!(w.sicht(p(10.0, 50.0), p(150.0, 50.0)) < 1.0);
        assert!(w.sicht(p(150.0, 50.0), p(290.0, 50.0)) >= 1.0); // durch den Zaun
        // knapp am Hindernis vorbei: die Sicht ist frei, obwohl der Weg dort gesperrt ist
        assert!(w.sicht(p(10.0, 15.0), p(190.0, 15.0)) >= 1.0);
        assert!(!w.netz().begehbar(p(110.0, 15.0)));
    }
}
