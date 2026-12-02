//! Die Welt und ihr Netz: Umriss, Hindernisse, und daraus die begehbare
//! Flaeche als Dreiecke (eingeschraenkte Delaunay-Triangulierung mit spade).
//!
//! Jedes Hindernis waechst beim Bau um den Radius der Figuren: es wird in
//! konvexe Teile zerlegt, jeder Teil mit einem umschriebenen Achteck
//! aufgeblasen (Minkowski-Summe). Alle Kanten aller Stuecke gehen als
//! Zwangskanten in die Triangulierung; danach liegt jedes Dreieck ganz in
//! oder ganz ausser jedem Stueck, und sein Schwerpunkt entscheidet. So
//! vereinigen sich ueberlappende und konkave Hindernisse ohne eigene
//! Vieleck-Rechnung.

use std::collections::{BTreeMap, HashMap};

use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

use crate::geo::{self, p, P};

/// Ohne Umriss reicht die Ebene so weit ueber die Hindernisse hinaus.
pub const RAND_OHNE_UMRISS: f64 = 1.0e6;
/// Groesster Betrag einer Koordinate.
pub const MAX_KOORDINATE: f64 = 1.0e9;
/// Ecken eines Kreises als Hindernis.
const KREIS_ECKEN: usize = 16;

#[derive(Debug, Clone)]
pub struct Hindernis {
    /// Der echte Umriss (fuer die Sicht), gegen den Uhrzeigersinn.
    pub punkte: Vec<P>,
    /// Ein Kreis: Mitte und Radius (waechst als Kreis, nicht als Vieleck).
    pub kreis: Option<(P, f64)>,
    pub aktiv: bool,
    pub sicht: bool,
}

/// Faecher ueber einem Rechteck: je Fach die Nummern der Dinge, deren
/// Rahmen es beruehrt.
#[derive(Debug, Clone, Default)]
pub struct Raster {
    lo: P,
    zelle: f64,
    nx: usize,
    ny: usize,
    faecher: Vec<Vec<u32>>,
}

impl Raster {
    pub fn neu(lo: P, hi: P, anzahl: usize) -> Raster {
        let w = (hi.x - lo.x).max(1e-9);
        let h = (hi.y - lo.y).max(1e-9);
        let n = (anzahl.max(1) as f64).sqrt().ceil().clamp(1.0, 512.0);
        let zelle = (w.max(h) / n).max(1e-6);
        let nx = ((w / zelle).ceil() as usize).clamp(1, 1024);
        let ny = ((h / zelle).ceil() as usize).clamp(1, 1024);
        Raster { lo, zelle, nx, ny, faecher: vec![Vec::new(); nx * ny] }
    }

    fn fach(&self, q: P) -> (usize, usize) {
        let x = ((q.x - self.lo.x) / self.zelle).floor();
        let y = ((q.y - self.lo.y) / self.zelle).floor();
        (x.clamp(0.0, (self.nx - 1) as f64) as usize, y.clamp(0.0, (self.ny - 1) as f64) as usize)
    }

    pub fn einfuegen(&mut self, nr: u32, lo: P, hi: P) {
        let (x0, y0) = self.fach(lo);
        let (x1, y1) = self.fach(hi);
        for y in y0..=y1 { for x in x0..=x1 { self.faecher[y * self.nx + x].push(nr); } }
    }

    pub fn bei(&self, q: P) -> &[u32] {
        let (x, y) = self.fach(q);
        &self.faecher[y * self.nx + x]
    }
}

/// Das gebaute Netz.
#[derive(Debug, Clone, Default)]
pub struct Netz {
    pub ecken: Vec<P>,
    /// Ecken jedes Dreiecks, gegen den Uhrzeigersinn (mathematisch).
    pub dreiecke: Vec<[usize; 3]>,
    /// Nachbar ueber Kante k (Ecke k nach Ecke k+1), nur begehbare.
    pub nachbarn: Vec<[Option<usize>; 3]>,
    /// Kanten am Rand der begehbaren Flaeche.
    pub rand: Vec<(P, P)>,
    /// Begehbare Dreiecke und ihre aufsummierten Flaechen (Zufallspunkt).
    pub frei_liste: Vec<usize>,
    pub frei_summe: Vec<f64>,
    /// Je Ecke die begehbaren Dreiecke um sie herum.
    pub faecher: Vec<Vec<usize>>,
    /// Liegt die Ecke am Rand der begehbaren Flaeche? Nur dort knickt ein
    /// kuerzester Weg ab.
    pub am_rand: Vec<bool>,
    raster: Raster,
}

impl Netz {
    pub fn eck(&self, t: usize, k: usize) -> P { self.ecken[self.dreiecke[t][k % 3]] }

    pub fn schwerpunkt(&self, t: usize) -> P {
        let (a, b, c) = (self.eck(t, 0), self.eck(t, 1), self.eck(t, 2));
        p((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0)
    }

    fn enthaelt(&self, t: usize, q: P) -> bool {
        let (a, b, c) = (self.eck(t, 0), self.eck(t, 1), self.eck(t, 2));
        let eps = -1e-7;
        geo::orient(a, b, q) >= eps && geo::orient(b, c, q) >= eps && geo::orient(c, a, q) >= eps
    }

    /// Das begehbare Dreieck, in dem q liegt.
    pub fn finden(&self, q: P) -> Option<usize> {
        if self.frei_liste.is_empty() { return None; }
        let mut beste: Option<usize> = None;
        for &t in self.raster.bei(q) {
            let t = t as usize;
            if self.enthaelt(t, q) && beste.map_or(true, |b| t < b) { beste = Some(t); }
        }
        beste
    }

    pub fn begehbar(&self, q: P) -> bool { self.finden(q).is_some() }

    /// Alle begehbaren Dreiecke, in denen q liegt (auf einer Kante zwei,
    /// auf einer Ecke ihr ganzer Faecher), aufsteigend.
    pub fn alle_mit(&self, q: P) -> Vec<usize> {
        if self.frei_liste.is_empty() { return Vec::new(); }
        let mut v: Vec<usize> = self.raster.bei(q).iter().map(|&t| t as usize).filter(|&t| self.enthaelt(t, q)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Der naechste begehbare Punkt (q selbst, wenn begehbar).
    pub fn naechster(&self, q: P) -> Option<P> {
        if self.frei_liste.is_empty() { return None; }
        if self.begehbar(q) { return Some(q); }
        let mut beste: Option<(f64, P)> = None;
        for &(a, b) in &self.rand {
            let s = geo::naechster_auf_strecke(q, a, b);
            let d = s.dist2(q);
            if beste.map_or(true, |(bd, _)| d < bd) { beste = Some((d, s)); }
        }
        let s = beste?.1;
        // Ein Hauch nach innen, damit der Punkt sicher in einem Dreieck liegt.
        if self.begehbar(s) { return Some(s); }
        for &t in &self.frei_liste {
            let m = self.schwerpunkt(t);
            let r = s + (m - s) * 1e-6;
            if self.enthaelt(t, r) { return Some(r); }
        }
        Some(s)
    }

    /// Strahl von a nach b: wie weit (0..1) er auf begehbarem Grund bleibt.
    pub fn strahl(&self, a: P, b: P) -> f64 {
        if !self.begehbar(a) { return 0.0; }
        let mut t_min = 1.0f64;
        let (lo, hi) = geo::rahmen(&[a, b]);
        for &(c, d) in &self.rand {
            if c.x.max(d.x) < lo.x || c.x.min(d.x) > hi.x || c.y.max(d.y) < lo.y || c.y.min(d.y) > hi.y { continue; }
            if let Some(t) = geo::schnitt(a, b, c, d) {
                if t > 1e-9 && t < t_min { t_min = t; }
            }
        }
        t_min
    }

    pub fn zufallspunkt(&self, z1: f64, z2: f64, z3: f64) -> Option<P> {
        let summe = *self.frei_summe.last()?;
        let ziel = z1 * summe;
        let i = self.frei_summe.partition_point(|&s| s < ziel).min(self.frei_liste.len() - 1);
        let t = self.frei_liste[i];
        let (mut u, mut v) = (z2, z3);
        if u + v > 1.0 { u = 1.0 - u; v = 1.0 - v; }
        let (a, b, c) = (self.eck(t, 0), self.eck(t, 1), self.eck(t, 2));
        Some(a + (b - a) * u + (c - a) * v)
    }
}

#[derive(Debug, Clone)]
pub struct Welt {
    pub radius: f64,
    pub umriss: Option<Vec<P>>,
    pub hindernisse: BTreeMap<i64, Hindernis>,
    pub naechstes: i64,
    netz: Option<Netz>,
    /// Zaehlt jeden Neubau -- Figuren suchen ihren Weg dann neu.
    pub fassung: u64,
}

fn ccw(mut v: Vec<P>) -> Vec<P> {
    if geo::flaeche(&v) < 0.0 { v.reverse(); }
    v
}

pub fn ist_konvex(v: &[P]) -> bool {
    let n = v.len();
    (0..n).all(|i| geo::orient(v[i], v[(i + 1) % n], v[(i + 2) % n]) >= -1e-12)
}

impl Welt {
    pub fn neu(radius: f64) -> Welt {
        Welt { radius, umriss: None, hindernisse: BTreeMap::new(), naechstes: 1, netz: None, fassung: 0 }
    }

    pub fn veraltet(&mut self) { self.netz = None; }

    pub fn umriss_setzen(&mut self, v: Vec<P>) { self.umriss = Some(ccw(v)); self.veraltet(); }

    pub fn hindernis(&mut self, punkte: Vec<P>, kreis: Option<(P, f64)>, sicht: bool) -> i64 {
        let id = self.naechstes;
        self.naechstes += 1;
        self.hindernisse.insert(id, Hindernis { punkte: ccw(punkte), kreis, aktiv: true, sicht });
        self.veraltet();
        id
    }

    pub fn netz(&mut self) -> &Netz {
        if self.netz.is_none() {
            self.netz = Some(self.bauen());
            self.fassung += 1;
        }
        self.netz.as_ref().unwrap()
    }

    pub fn netz_gebaut(&self) -> Option<&Netz> { self.netz.as_ref() }

    /// Die Stuecke, die die Figuren sperren: konvex, gegen den Uhrzeigersinn.
    fn stuecke(&self) -> Vec<Vec<P>> {
        let r = self.radius;
        let mut st = Vec::new();
        for h in self.hindernisse.values().filter(|h| h.aktiv) {
            if let Some((m, kr)) = h.kreis {
                st.push(geo::kreis_umschrieben(m, kr + r, KREIS_ECKEN));
            } else if ist_konvex(&h.punkte) {
                st.push(geo::aufgeblasen(&h.punkte, r));
            } else {
                for d in geo::in_dreiecke(&h.punkte) { st.push(geo::aufgeblasen(&d, r)); }
            }
        }
        if let (Some(u), true) = (&self.umriss, r > 0.0) {
            for i in 0..u.len() { st.push(geo::aufgeblasen(&[u[i], u[(i + 1) % u.len()]], r)); }
        }
        st.retain(|s| s.len() >= 3);
        st
    }

    fn bauen(&self) -> Netz {
        let stuecke = self.stuecke();
        let gebiet: Vec<P> = match &self.umriss {
            Some(u) => u.clone(),
            None => {
                let mut alle: Vec<P> = stuecke.iter().flatten().copied().collect();
                alle.push(P::default());
                let (lo, hi) = geo::rahmen(&alle);
                let m = RAND_OHNE_UMRISS;
                vec![p(lo.x - m, lo.y - m), p(hi.x + m, lo.y - m), p(hi.x + m, hi.y + m), p(lo.x - m, hi.y + m)]
            }
        };

        let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
        let zug = |cdt: &mut ConstrainedDelaunayTriangulation<Point2<f64>>, v: &[P]| {
            let h: Vec<_> = v.iter().filter_map(|q| cdt.insert(Point2::new(q.x, q.y)).ok()).collect();
            if h.len() != v.len() { return; }
            for i in 0..h.len() {
                let (a, b) = (h[i], h[(i + 1) % h.len()]);
                if a != b { cdt.add_constraint_and_split(a, b, |q| q); }
            }
        };
        zug(&mut cdt, &gebiet);
        for s in &stuecke { zug(&mut cdt, s); }

        let mut ecken = vec![P::default(); cdt.num_vertices()];
        for v in cdt.vertices() {
            let q = v.position();
            ecken[v.fix().index()] = p(q.x, q.y);
        }
        let mut dreiecke: Vec<[usize; 3]> = cdt.inner_faces()
            .map(|f| { let v = f.vertices(); [v[0].fix().index(), v[1].fix().index(), v[2].fix().index()] })
            .collect();
        for d in &mut dreiecke {
            if geo::orient(ecken[d[0]], ecken[d[1]], ecken[d[2]]) < 0.0 { d.swap(1, 2); }
        }

        // Stuecke in Faecher, dann jedes Dreieck an seinem Schwerpunkt pruefen.
        let (glo, ghi) = geo::rahmen(&gebiet);
        let mut st_raster = Raster::neu(glo, ghi, stuecke.len());
        let st_rahmen: Vec<(P, P)> = stuecke.iter().map(|s| geo::rahmen(s)).collect();
        for (i, (lo, hi)) in st_rahmen.iter().enumerate() { st_raster.einfuegen(i as u32, *lo, *hi); }
        let frei: Vec<bool> = dreiecke.iter().map(|d| {
            let (a, b, c) = (ecken[d[0]], ecken[d[1]], ecken[d[2]]);
            let m = p((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0);
            if geo::orient(a, b, c).abs() < 1e-12 { return false; }
            if self.umriss.is_some() && !geo::im_vieleck(m, &gebiet) { return false; }
            !st_raster.bei(m).iter().any(|&i| {
                let (lo, hi) = st_rahmen[i as usize];
                m.x >= lo.x && m.x <= hi.x && m.y >= lo.y && m.y <= hi.y && geo::im_konvexen(m, &stuecke[i as usize])
            })
        }).collect();

        // Nachbarn ueber gemeinsame Kanten, nur zwischen begehbaren.
        // Gerichtete Kante (a, b) -> Dreieck; das Dreieck auf der anderen
        // Seite hat dieselbe Kante andersherum (b, a).
        let mut kanten: HashMap<(usize, usize), usize> = HashMap::with_capacity(dreiecke.len() * 3);
        for (t, d) in dreiecke.iter().enumerate() {
            for k in 0..3 { kanten.insert((d[k], d[(k + 1) % 3]), t); }
        }
        let mut nachbarn = vec![[None; 3]; dreiecke.len()];
        let mut rand = Vec::new();
        for (t, d) in dreiecke.iter().enumerate() {
            if !frei[t] { continue; }
            for k in 0..3 {
                let (a, b) = (d[k], d[(k + 1) % 3]);
                nachbarn[t][k] = kanten.get(&(b, a)).copied().filter(|&u| frei[u]);
                if nachbarn[t][k].is_none() { rand.push((ecken[a], ecken[b])); }
            }
        }

        let frei_liste: Vec<usize> = (0..dreiecke.len()).filter(|&t| frei[t]).collect();
        let mut frei_summe = Vec::with_capacity(frei_liste.len());
        let mut s = 0.0;
        for &t in &frei_liste {
            let d = dreiecke[t];
            s += geo::orient(ecken[d[0]], ecken[d[1]], ecken[d[2]]).abs() * 0.5;
            frei_summe.push(s);
        }
        let mut faecher = vec![Vec::new(); ecken.len()];
        let mut am_rand = vec![false; ecken.len()];
        for &t in &frei_liste {
            for k in 0..3 {
                faecher[dreiecke[t][k]].push(t);
                if nachbarn[t][k].is_none() {
                    am_rand[dreiecke[t][k]] = true;
                    am_rand[dreiecke[t][(k + 1) % 3]] = true;
                }
            }
        }
        let mut netz = Netz { ecken, dreiecke, nachbarn, rand, frei_liste, frei_summe, faecher, am_rand, raster: Raster::default() };
        let pkt: Vec<P> = netz.frei_liste.iter().flat_map(|&t| [netz.eck(t, 0), netz.eck(t, 1), netz.eck(t, 2)]).collect();
        let (lo, hi) = if pkt.is_empty() { (P::default(), p(1.0, 1.0)) } else { geo::rahmen(&pkt) };
        let mut raster = Raster::neu(lo, hi, netz.frei_liste.len());
        for &t in &netz.frei_liste {
            let (a, b) = geo::rahmen(&[netz.eck(t, 0), netz.eck(t, 1), netz.eck(t, 2)]);
            raster.einfuegen(t as u32, a, b);
        }
        netz.raster = raster;
        netz
    }

    /// Sicht von a nach b gegen die echten Umrisse: der Anteil (0..1), bis
    /// zu dem der Blick frei ist.
    pub fn sicht(&self, a: P, b: P) -> f64 {
        let mut t_min = 1.0f64;
        let pruefen = |v: &[P], t_min: &mut f64| {
            for i in 0..v.len() {
                if let Some(t) = geo::schnitt(a, b, v[i], v[(i + 1) % v.len()]) {
                    if t < *t_min { *t_min = t; }
                }
            }
        };
        for h in self.hindernisse.values().filter(|h| h.aktiv && h.sicht) {
            let drin = match h.kreis {
                Some((m, r)) => a.dist(m) < r,
                None => geo::im_vieleck(a, &h.punkte),
            };
            if drin { return 0.0; }
            match h.kreis {
                Some((m, r)) => {
                    // Strecke gegen Kreis genau.
                    let d = b - a;
                    let f = a - m;
                    let (qa, qb, qc) = (d.dot(d), 2.0 * f.dot(d), f.dot(f) - r * r);
                    let disk = qb * qb - 4.0 * qa * qc;
                    if qa > 0.0 && disk >= 0.0 {
                        let t = (-qb - disk.sqrt()) / (2.0 * qa);
                        if (0.0..=1.0).contains(&t) && t < t_min { t_min = t; }
                    }
                }
                None => pruefen(&h.punkte, &mut t_min),
            }
        }
        if let Some(u) = &self.umriss {
            if !geo::im_vieleck(a, u) { return 0.0; }
            pruefen(u, &mut t_min);
        }
        t_min
    }
}
