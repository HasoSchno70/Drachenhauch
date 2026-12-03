//! Waende, Lampen und was dazwischen hell ist -- ohne Laufzeit pruefbar.
//!
//! Zwei Wege fragen dasselbe: `karte` rechnet ein Raster ueber eine
//! Schattentafel je Lampenpunkt, `hell` einen einzelnen Punkt ueber
//! Strecken. Abfall, Kegel, Lampenpunkte und Wandtiefe teilen sie sich; der
//! Test `karte_und_frage_sind_sich_einig` haelt sie zusammen.

use std::collections::BTreeMap;

use crate::geo::{abstand2, im_vieleck, p, raute, richtung, treffer, P};

/// Richtungen der Schattentafel je Viertel.
const VIERTEL: usize = 512;
const RICHTUNGEN: usize = VIERTEL * 4;
/// So viele Punkte einer Lampe werden gefragt: ohne Groesse nur so viele
/// Stellen je Kaestchen, sonst mehr, je breiter der Halbschatten wird.
fn punktzahl(groesse: f64) -> usize {
    if groesse > 0.0 { ((groesse * 1.5) as usize).clamp(8, 16) } else { 4 }
}

pub struct Wand {
    strecken: Vec<(P, P)>,
    /// was an ihr fest ist (eine Strecke hat nichts davon)
    flaechen: Vec<Vec<P>>,
    /// die Stelle, die `setzen` meint
    bezug: P,
    rahmen: (P, P),
    pub aktiv: bool,
}

fn rahmen<'a>(punkte: impl Iterator<Item = &'a P>) -> (P, P) {
    let (mut lo, mut hi) = (p(f64::INFINITY, f64::INFINITY), p(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for q in punkte {
        lo = p(lo.x.min(q.x), lo.y.min(q.y));
        hi = p(hi.x.max(q.x), hi.y.max(q.y));
    }
    (lo, hi)
}

impl Wand {
    fn aus(strecken: Vec<(P, P)>, flaechen: Vec<Vec<P>>, bezug: P) -> Wand {
        let rahmen = rahmen(strecken.iter().flat_map(|(a, b)| [a, b]));
        Wand { strecken, flaechen, bezug, rahmen, aktiv: true }
    }

    pub fn vieleck(v: Vec<P>, bezug: P) -> Wand {
        let s = (0..v.len()).map(|i| (v[i], v[(i + 1) % v.len()])).collect();
        Wand::aus(s, vec![v], bezug)
    }

    pub fn strecke(a: P, b: P) -> Wand { Wand::aus(vec![(a, b)], Vec::new(), a) }

    /// Aus einer Kachelkarte: nur die Kanten zwischen fest und frei, gerade
    /// weiterlaufende zusammengelegt.
    pub fn kacheln(fest: &[bool], spalten: usize, w: f64, h: f64, o: P) -> Wand {
        let zeilen = fest.len() / spalten;
        let ist = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < spalten && (y as usize) < zeilen
            && fest[y as usize * spalten + x as usize];
        let ecke = |x: usize, y: usize| p(o.x + x as f64 * w, o.y + y as f64 * h);
        let mut strecken = Vec::new();
        for y in 0..=zeilen {
            let mut ab = None;
            for x in 0..=spalten {
                let kante = x < spalten && ist(x as isize, y as isize - 1) != ist(x as isize, y as isize);
                match (kante, ab) {
                    (true, None) => ab = Some(x),
                    (false, Some(a)) => { strecken.push((ecke(a, y), ecke(x, y))); ab = None; }
                    _ => {}
                }
            }
        }
        for x in 0..=spalten {
            let mut ab = None;
            for y in 0..=zeilen {
                let kante = y < zeilen && ist(x as isize - 1, y as isize) != ist(x as isize, y as isize);
                match (kante, ab) {
                    (true, None) => ab = Some(y),
                    (false, Some(a)) => { strecken.push((ecke(x, a), ecke(x, y))); ab = None; }
                    _ => {}
                }
            }
        }
        let mut flaechen = Vec::new();
        for y in 0..zeilen {
            let mut ab = None;
            for x in 0..=spalten {
                match (ist(x as isize, y as isize), ab) {
                    (true, None) => ab = Some(x),
                    (false, Some(a)) => {
                        flaechen.push(vec![ecke(a, y), ecke(x, y), ecke(x, y + 1), ecke(a, y + 1)]);
                        ab = None;
                    }
                    _ => {}
                }
            }
        }
        Wand::aus(strecken, flaechen, o)
    }

    /// Verschiebt die Wand so, dass ihre Bezugsstelle bei `q` liegt.
    pub fn setzen(&mut self, q: P) {
        let d = q - self.bezug;
        if d == P::default() { return; }
        for (a, b) in &mut self.strecken { *a = *a + d; *b = *b + d; }
        for e in self.flaechen.iter_mut().flatten() { *e = *e + d; }
        self.rahmen = (self.rahmen.0 + d, self.rahmen.1 + d);
        self.bezug = q;
    }
}

/// Ein Lichtkegel: Richtung und die Kosinus am Rand und da, wo es voll ist.
pub struct Kegel {
    richtung: P,
    aussen: f64,
    innen: f64,
    halb: f64,
}

impl Kegel {
    /// Winkel in Grad, 0 = rechts, im Uhrzeigersinn; `weich` ist der Rand,
    /// ueber den das Licht nach innen voll wird.
    pub fn neu(grad: f64, breite: f64, weich: f64) -> Kegel {
        let w = grad.to_radians();
        let halb = (breite / 2.0).to_radians();
        Kegel {
            richtung: p(w.cos(), w.sin()),
            aussen: halb.cos(),
            innen: (halb - weich.to_radians().min(halb)).cos(),
            halb,
        }
    }

    fn anteil(&self, v: P) -> f64 {
        let l = v.len();
        if l == 0.0 { return 1.0; }
        let c = v.dot(self.richtung) / l;
        if c <= self.aussen { 0.0 } else if c >= self.innen { 1.0 } else { (c - self.aussen) / (self.innen - self.aussen) }
    }
}

pub struct Lampe {
    pub ort: P,
    pub r: f64,
    /// 0..1 je Kanal
    pub farbe: [f64; 3],
    pub staerke: f64,
    /// Halbmesser der Lampe selbst: daraus werden weiche Schatten
    pub groesse: f64,
    pub kegel: Option<Kegel>,
    pub aktiv: bool,
}

impl Lampe {
    /// Wie viel bei `q` ankaeme, wenn nichts im Weg stuende.
    fn abfall(&self, q: P) -> f64 {
        let v = q - self.ort;
        let a = 1.0 - v.len2() / (self.r * self.r);
        if a <= 0.0 { return 0.0; }
        a * a * self.kegel.as_ref().map_or(1.0, |k| k.anteil(v))
    }
}

pub struct Welt {
    pub waende: BTreeMap<i64, Wand>,
    pub lampen: BTreeMap<i64, Lampe>,
    naechste_wand: i64,
    naechste_lampe: i64,
    pub grund: [f64; 3],
    pub tiefe: f64,
}

/// Was in Reichweite einer Lampe steht.
struct Nahes<'a> {
    strecken: Vec<(P, P)>,
    flaechen: Vec<&'a Vec<P>>,
}

impl Nahes<'_> {
    /// Der naechste Treffer zwischen a und b: Anteil und Strecke.
    fn naechster(&self, a: P, b: P) -> Option<(f64, (P, P))> {
        let mut best: Option<(f64, (P, P))> = None;
        for &(c, d) in &self.strecken {
            if let Some(t) = treffer(a, b, c, d) {
                if best.map_or(true, |(s, _)| t < s) { best = Some((t, (c, d))); }
            }
        }
        best
    }

    fn fest(&self, q: P) -> bool { self.flaechen.iter().any(|v| im_vieleck(q, v)) }

    /// Die Punkte, von denen die Lampe leuchtet, jeder mit seiner Stelle im
    /// Kaestchen (-0,5 bis 0,5).
    fn lampenpunkte(&self, l: &Lampe) -> Vec<(P, P)> {
        let n = punktzahl(l.groesse);
        (0..n).map(|k| {
            let i = k as f64 + 0.5;
            let stelle = p((i * 0.754_877_666_246_692_7).fract() - 0.5, (i * 0.569_840_290_998_053_2).fract() - 0.5);
            let w = i * 2.399_963_229_728_653;
            let d = p(w.cos(), w.sin()) * (l.groesse * (i / n as f64).sqrt());
            // nicht hinter eine Wand: sonst leuchtete die Lampe hindurch
            let halt = if l.groesse > 0.0 { self.naechster(l.ort, l.ort + d).map_or(1.0, |(t, _)| t * 0.9) } else { 0.0 };
            (l.ort + d * halt, stelle)
        }).collect()
    }
}

/// Je Richtung die Gerade der naechsten Wand: ein Punkt v (von der Lampe
/// aus) liegt davor, wenn `v.x * a + v.y * b <= 1`.
#[derive(Clone, Copy, Default)]
struct Schranke {
    a: f32,
    b: f32,
    /// Abstand der Geraden von der Lampe
    d: f32,
    naehe: f32,
}

/// Wo in der Tafel die Richtung steht (`geo::raute`, hier fuer die innere
/// Schleife).
#[inline(always)]
fn stelle_in_tafel(x: f32, y: f32) -> usize {
    let s = x.abs() + y.abs();
    let q = if s > 0.0 { y / s } else { 0.0 };
    let w = if x >= 0.0 { if y >= 0.0 { q } else { 4.0 + q } } else { 2.0 - q };
    (w * VIERTEL as f32) as usize % RICHTUNGEN
}

fn tafel_fuellen(tafel: &mut [Schranke], strahlen: &[P], q: P, strecken: &[(P, P)]) {
    tafel.fill(Schranke::default());
    for &(s, e) in strecken {
        let (mut v, mut w) = (s - q, e - q);
        let mut c = v.cross(w);
        if c < 0.0 { std::mem::swap(&mut v, &mut w); c = -c; }
        let r = w - v;
        // von der Lampe aus eine Linie: wirft keinen Schatten
        if c <= 1e-12 * r.len2().max(1e-300) { continue; }
        let (a, b, d) = (r.y / c, -r.x / c, c / r.len());
        let von = raute(v);
        let mut bis = raute(w);
        if bis < von { bis += 4.0; }
        let mut i = (von * VIERTEL as f64 - 0.5).ceil().max(0.0) as usize;
        while (i as f64 + 0.5) < bis * VIERTEL as f64 {
            let k = i % RICHTUNGEN;
            let naehe = (strahlen[k].x * a + strahlen[k].y * b) as f32;
            if naehe > tafel[k].naehe { tafel[k] = Schranke { a: a as f32, b: b as f32, d: d as f32, naehe }; }
            i += 1;
        }
    }
}

/// Ein Raster ueber ein Rechteck der Welt.
pub struct Raster {
    pub o: P,
    pub w: f64,
    pub h: f64,
    pub spalten: usize,
    pub zeilen: usize,
}

impl Raster {
    fn mitte(&self, x: usize, y: usize) -> P {
        p(self.o.x + (x as f64 + 0.5) * self.w / self.spalten as f64, self.o.y + (y as f64 + 0.5) * self.h / self.zeilen as f64)
    }

    /// Welche Kaestchen (Anfang, Ende) liegen mit ihrer Mitte zwischen a und b?
    fn bereich(a: f64, b: f64, o: f64, schritt: f64, n: usize) -> (usize, usize) {
        let von = ((a - o) / schritt - 0.5).ceil().clamp(0.0, n as f64) as usize;
        let bis = ((b - o) / schritt + 0.5).floor().clamp(von as f64, n as f64) as usize;
        (von, bis)
    }

    /// Je Kaestchen: 0 = frei, 1 = fest, 2 = am Rand (genau fragen).
    fn feste(&self, welt: &Welt) -> Vec<u8> {
        let (n, m) = (self.spalten, self.zeilen);
        let mut aus = vec![0u8; n * m];
        let (sx, sy) = (self.w / n as f64, self.h / m as f64);
        let mut xs: Vec<f64> = Vec::new();
        for v in welt.waende.values().filter(|w| w.aktiv).flat_map(|w| &w.flaechen) {
            let (lo, hi) = rahmen(v.iter());
            if hi.x < self.o.x || lo.x > self.o.x + self.w { continue; }
            let (y0, y1) = Raster::bereich(lo.y, hi.y, self.o.y, sy, m);
            for y in y0..y1 {
                let qy = self.o.y + (y as f64 + 0.5) * sy;
                xs.clear();
                let mut b = v[v.len() - 1];
                for &a in v {
                    if (a.y > qy) != (b.y > qy) { xs.push(a.x + (qy - a.y) * (b.x - a.x) / (b.y - a.y)); }
                    b = a;
                }
                xs.sort_by(f64::total_cmp);
                for paar in xs.chunks_exact(2) {
                    let (x0, x1) = Raster::bereich(paar[0], paar[1], self.o.x, sx, n);
                    aus[y * n + x0..y * n + x1].fill(1);
                }
            }
        }
        let mitte = aus.clone();
        for y in 0..m {
            for x in 0..n {
                let z = mitte[y * n + x];
                let anders = (y.saturating_sub(1)..(y + 2).min(m))
                    .any(|j| mitte[j * n + x.saturating_sub(1)..j * n + (x + 2).min(n)].iter().any(|&o| o != z));
                if anders { aus[y * n + x] = 2; }
            }
        }
        aus
    }
}

impl Welt {
    pub fn neu(grund: [f64; 3], tiefe: f64) -> Welt {
        Welt { waende: BTreeMap::new(), lampen: BTreeMap::new(), naechste_wand: 1, naechste_lampe: 1, grund, tiefe }
    }

    pub fn wand(&mut self, w: Wand) -> i64 {
        let id = self.naechste_wand;
        self.naechste_wand += 1;
        self.waende.insert(id, w);
        id
    }

    pub fn lampe(&mut self, l: Lampe) -> i64 {
        let id = self.naechste_lampe;
        self.naechste_lampe += 1;
        self.lampen.insert(id, l);
        id
    }

    fn nahes(&self, l: &Lampe) -> Nahes<'_> {
        let weit = l.r + l.groesse;
        let da = |lo: P, hi: P| lo.x <= l.ort.x + weit && hi.x >= l.ort.x - weit && lo.y <= l.ort.y + weit && hi.y >= l.ort.y - weit;
        let mut n = Nahes { strecken: Vec::new(), flaechen: Vec::new() };
        for w in self.waende.values().filter(|w| w.aktiv && da(w.rahmen.0, w.rahmen.1)) {
            n.strecken.extend(w.strecken.iter().filter(|(a, b)| abstand2(l.ort, *a, *b) <= weit * weit));
            n.flaechen.extend(w.flaechen.iter().filter(|v| { let (lo, hi) = rahmen(v.iter()); da(lo, hi) }));
        }
        n
    }

    /// Wie viel Licht ein Punkt der Wand noch bekommt, `t` hinter ihrer Kante.
    fn in_der_wand(&self, t: f64) -> f64 { if t < self.tiefe { 1.0 - t / self.tiefe } else { 0.0 } }

    /// Die Farbe des Lichts an einem Punkt (nicht auf 1 begrenzt).
    pub fn hell(&self, q: P) -> [f64; 3] {
        let mut aus = self.grund;
        for l in self.lampen.values().filter(|l| l.aktiv) {
            let f = l.abfall(q) * l.staerke;
            if f <= 0.0 { continue; }
            let nah = self.nahes(l);
            let fest = nah.fest(q);
            let punkte = nah.lampenpunkte(l);
            let summe: f64 = punkte.iter().map(|&(s, _)| match nah.naechster(s, q) {
                Some((t, (c, d))) if t < 1.0 => {
                    let r = d - c;
                    if fest { self.in_der_wand(((q - c).cross(r) / r.len()).abs()) } else { 0.0 }
                }
                _ => 1.0,
            }).sum();
            let f = f * summe / punkte.len() as f64;
            for k in 0..3 { aus[k] += f * l.farbe[k]; }
        }
        aus
    }

    /// Sieht die Lampe den Punkt (im Umkreis, im Kegel, nichts im Weg)?
    pub fn trifft(&self, l: &Lampe, q: P) -> bool {
        l.aktiv && l.abfall(q) > 0.0 && self.nahes(l).naechster(l.ort, q).map_or(true, |(t, _)| t >= 1.0)
    }

    /// Das Licht eines ganzen Rasters, Zeile fuer Zeile.
    pub fn karte(&self, r: &Raster) -> Vec<[f32; 3]> {
        let (n, m) = (r.spalten, r.zeilen);
        let (sx, sy) = (r.w / n as f64, r.h / m as f64);
        let mut aus = vec![[self.grund[0] as f32, self.grund[1] as f32, self.grund[2] as f32]; n * m];
        let strahlen: Vec<P> = (0..RICHTUNGEN).map(|i| richtung((i as f64 + 0.5) / VIERTEL as f64)).collect();
        let mut tafel = vec![Schranke::default(); RICHTUNGEN];
        let mut fest: Option<Vec<u8>> = None;
        let mut stufe: Vec<f32> = Vec::new();
        let mut sicht: Vec<f32> = Vec::new();
        let mut spannen: Vec<(usize, usize)> = Vec::new();
        let tiefe = self.tiefe as f32;
        for l in self.lampen.values().filter(|l| l.aktiv && l.staerke > 0.0) {
            let (x0, x1) = Raster::bereich(l.ort.x - l.r, l.ort.x + l.r, r.o.x, sx, n);
            let (y0, y1) = Raster::bereich(l.ort.y - l.r, l.ort.y + l.r, r.o.y, sy, m);
            if x0 >= x1 || y0 >= y1 { continue; }
            let breit = x1 - x0;
            stufe.clear();
            for y in y0..y1 { for x in x0..x1 { stufe.push((l.abfall(r.mitte(x, y)) * l.staerke) as f32); } }
            // je Zeile das Stueck, in dem ueberhaupt Licht ankommen kann
            spannen.clear();
            spannen.extend(stufe.chunks_exact(breit).map(|z| match z.iter().position(|f| *f > 0.0) {
                Some(a) => (a, z.iter().rposition(|f| *f > 0.0).unwrap() + 1),
                None => (0, 0),
            }));
            let nah = self.nahes(l);
            let fest: &[u8] = fest.get_or_insert_with(|| if self.tiefe > 0.0 { r.feste(self) } else { vec![0; n * m] });
            let punkte = nah.lampenpunkte(l);
            sicht.clear();
            sicht.resize(stufe.len(), 0.0);
            for &(s, stelle) in &punkte {
                tafel_fuellen(&mut tafel, &strahlen, s, &nah.strecken);
                // ab hier f32 und von der Lampe aus gezaehlt: das ist die Schleife,
                // in der die Zeit vergeht
                let (ax, dx) = ((r.o.x + (x0 as f64 + 0.5 + stelle.x) * sx - s.x) as f32, sx as f32);
                for y in y0..y1 {
                    let vy = (r.o.y + (y as f64 + 0.5 + stelle.y) * sy - s.y) as f32;
                    let ab = (y - y0) * breit;
                    let (von, bis) = spannen[y - y0];
                    let zeile = &mut sicht[ab..ab + breit];
                    for k in von..bis {
                        let vx = ax + k as f32 * dx;
                        let t = &tafel[stelle_in_tafel(vx, vy)];
                        let u = vx * t.a + vy * t.b;
                        if u <= 1.0 { zeile[k] += 1.0; continue; }
                        let hinter = (u - 1.0) * t.d;
                        if hinter >= tiefe { continue; }
                        let drin = match fest[y * n + x0 + k] { 0 => false, 1 => true, _ => nah.fest(p(vx as f64, vy as f64) + s) };
                        if drin { zeile[k] += 1.0 - hinter / tiefe; }
                    }
                }
            }
            let teil = 1.0 / punkte.len() as f32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let k = (y - y0) * breit + x - x0;
                    let f = stufe[k] * sicht[k] * teil;
                    for c in 0..3 { aus[y * n + x][c] += f * l.farbe[c] as f32; }
                }
            }
        }
        aus
    }

    /// Was die Lampe sieht, als Faecher: zuerst sie selbst, dann der Rand im
    /// Uhrzeigersinn (beim vollen Kreis schliesst der erste Randpunkt ihn).
    pub fn vieleck(&self, l: &Lampe) -> Vec<P> {
        let nah = self.nahes(l);
        // die Richtungen, in denen sich etwas aendern kann
        let mut ziele: Vec<P> = crate::geo::kreis(P::default(), l.r, 96);
        let s = &nah.strecken;
        let knapp = |v: P, aus: &mut Vec<P>| {
            let quer = p(-v.y, v.x) * 1e-6;
            aus.extend([v - quer, v, v + quer]);
        };
        for (i, &(a, b)) in s.iter().enumerate() {
            knapp(a - l.ort, &mut ziele);
            knapp(b - l.ort, &mut ziele);
            for &(c, d) in &s[i + 1..] {
                if let Some(t) = treffer(a, b, c, d) { knapp(a + (b - a) * t - l.ort, &mut ziele); }
            }
            // wo die Wand den Kreis schneidet
            let (v, r) = (a - l.ort, b - a);
            let (qa, qb, qc) = (r.len2(), v.dot(r), v.len2() - l.r * l.r);
            let w = qb * qb - qa * qc;
            if qa > 0.0 && w > 0.0 {
                for t in [(-qb - w.sqrt()) / qa, (-qb + w.sqrt()) / qa] {
                    if (0.0..=1.0).contains(&t) { ziele.push(v + r * t); }
                }
            }
        }
        let mut anfang = 0.0;
        if let Some(k) = &l.kegel {
            let rand = |w: f64| p(k.richtung.x * w.cos() - k.richtung.y * w.sin(), k.richtung.x * w.sin() + k.richtung.y * w.cos());
            ziele.retain(|v| v.dot(k.richtung) > v.len() * k.aussen);
            // gezaehlt wird vom ersten Rand des Kegels an
            ziele.extend([rand(-k.halb), rand(k.halb)]);
            anfang = raute(rand(-k.halb));
        }
        let mut folge: Vec<(f64, P)> = ziele.into_iter().filter(|v| v.len2() > 0.0)
            .map(|v| ((raute(v) - anfang).rem_euclid(4.0), v)).collect();
        if l.kegel.is_some() {
            // der erste Rand liegt bei 0, auch wenn die Rechnung knapp darunter faellt
            for (w, _) in &mut folge { if *w > 4.0 - 1e-9 { *w = 0.0; } }
        }
        folge.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut aus = vec![l.ort];
        for (_, v) in folge {
            let ende = l.ort + v * (l.r / v.len());
            let q = match nah.naechster(l.ort, ende) { Some((t, _)) => l.ort + (ende - l.ort) * t, None => ende };
            aus.push(q);
        }
        if l.kegel.is_none() && aus.len() > 1 { let a = aus[1]; aus.push(a); }
        // was gerade weiterlaeuft, braucht es nicht
        let mut knapp: Vec<P> = Vec::with_capacity(aus.len());
        for q in aus {
            while knapp.len() > 2 {
                let (a, b) = (knapp[knapp.len() - 2], knapp[knapp.len() - 1]);
                let gerade = (b - a).cross(q - a).abs() <= 1e-3 * (q - a).len().max(1e-9) && (b - a).dot(q - b) >= 0.0;
                if gerade || (q - b).len2() < 1e-6 { knapp.pop(); } else { break; }
            }
            knapp.push(q);
        }
        knapp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::flaeche;

    fn kiste(x: f64, y: f64, w: f64, h: f64) -> Wand {
        Wand::vieleck(vec![p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)], p(x, y))
    }
    fn lampe(x: f64, y: f64, r: f64, groesse: f64) -> Lampe {
        Lampe { ort: p(x, y), r, farbe: [1.0; 3], staerke: 1.0, groesse, kegel: None, aktiv: true }
    }
    fn zahl(keim: &mut u64) -> f64 {
        *keim = keim.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*keim >> 33) as f64 / (1u64 << 31) as f64
    }

    #[test]
    fn hinter_der_wand_ist_es_dunkel() {
        let mut w = Welt::neu([0.0; 3], 10.0);
        let k = w.wand(kiste(100.0, 80.0, 20.0, 40.0));
        w.lampe(lampe(50.0, 100.0, 200.0, 0.0));
        assert!(w.hell(p(50.0, 100.0))[0] == 1.0);
        assert!(w.hell(p(90.0, 100.0))[0] > 0.9);
        assert_eq!(w.hell(p(150.0, 100.0)), [0.0; 3]);
        // die Wand selbst leuchtet vorn mit, nach der Tiefe nicht mehr
        let (vorn, mitte) = (w.hell(p(102.0, 100.0))[0], w.hell(p(112.0, 100.0))[0]);
        assert!(vorn > 0.6 && mitte == 0.0, "{} {}", vorn, mitte);
        // weggeschoben und ausgeschaltet
        w.waende.get_mut(&k).unwrap().setzen(p(100.0, 180.0));
        assert!(w.hell(p(150.0, 100.0))[0] > 0.5);
        w.waende.get_mut(&k).unwrap().setzen(p(100.0, 80.0));
        assert_eq!(w.hell(p(150.0, 100.0)), [0.0; 3]);
        // ihre Flaeche geht mit: vorn leuchtet sie auch an der neuen Stelle
        w.waende.get_mut(&k).unwrap().setzen(p(130.0, 80.0));
        assert!(w.hell(p(132.0, 100.0))[0] > 0.5);
        w.waende.get_mut(&k).unwrap().aktiv = false;
        assert!(w.hell(p(150.0, 100.0))[0] > 0.5);
        // von weit her geholt wirft sie ihren Schatten
        let fern = w.wand(kiste(5000.0, 5000.0, 20.0, 40.0));
        w.waende.get_mut(&fern).unwrap().setzen(p(100.0, 80.0));
        assert_eq!(w.hell(p(150.0, 100.0)), [0.0; 3]);
    }

    #[test]
    fn karte_und_frage_sind_sich_einig() {
        let mut keim = 7;
        for runde in 0..24 {
            let mut w = Welt::neu([0.1, 0.0, 0.2], 12.0);
            for _ in 0..14 {
                let (x, y) = (zahl(&mut keim) * 360.0, zahl(&mut keim) * 260.0);
                w.wand(kiste(x, y, 10.0 + zahl(&mut keim) * 60.0, 10.0 + zahl(&mut keim) * 60.0));
            }
            for _ in 0..3 {
                let mut l = lampe(zahl(&mut keim) * 400.0, zahl(&mut keim) * 300.0, 80.0 + zahl(&mut keim) * 150.0, (runde % 3) as f64 * 4.0);
                if runde % 2 == 1 { l.kegel = Some(Kegel::neu(zahl(&mut keim) * 360.0, 60.0 + zahl(&mut keim) * 200.0, 10.0)); }
                w.lampe(l);
            }
            // fein gerastert, damit die Stelle im Kaestchen kaum zaehlt
            let r = Raster { o: p(0.0, 0.0), w: 400.0, h: 300.0, spalten: 400, zeilen: 300 };
            let k = w.karte(&r);
            let (mut daneben, mut summe, mut zahl) = (0, 0.0, 0);
            for y in (0..300).step_by(7) {
                for x in (0..400).step_by(7) {
                    let a = w.hell(r.mitte(x, y));
                    let d = (a[0] - k[y * 400 + x][0] as f64).abs();
                    summe += d;
                    zahl += 1;
                    if d > 0.15 { daneben += 1; }
                }
            }
            assert!(summe / (zahl as f64) < 0.008, "Runde {}: im Mittel {}", runde, summe / zahl as f64);
            assert!(daneben * 60 < zahl, "Runde {}: {} von {} daneben", runde, daneben, zahl);
        }
    }

    #[test]
    fn aus_einem_geschlossenen_raum_dringt_nichts() {
        for groesse in [0.0, 25.0] {
            let mut w = Welt::neu([0.0; 3], 6.0);
            // vier Kisten, die sich an den Ecken ueberlappen
            for (x, y, b, h) in [(100.0, 100.0, 100.0, 10.0), (100.0, 190.0, 100.0, 10.0), (100.0, 100.0, 10.0, 100.0), (190.0, 100.0, 10.0, 100.0)] {
                w.wand(kiste(x, y, b, h));
            }
            // die Lampe haengt dicht an der Wand: ihr Rand ragt hinein
            w.lampe(lampe(114.0, 150.0, 300.0, groesse));
            let r = Raster { o: p(0.0, 0.0), w: 300.0, h: 300.0, spalten: 150, zeilen: 150 };
            for (i, f) in w.karte(&r).iter().enumerate() {
                let q = r.mitte(i % 150, i / 150);
                if q.x < 98.0 || q.x > 202.0 || q.y < 98.0 || q.y > 202.0 { assert_eq!(f[0], 0.0, "{:?}", q); }
            }
            assert!(w.hell(p(150.0, 150.0))[0] > 0.5);
            assert_eq!(w.hell(p(90.0, 150.0))[0], 0.0);
        }
    }

    #[test]
    fn eine_grosse_lampe_gibt_halbschatten() {
        let mut w = Welt::neu([0.0; 3], 0.0);
        w.wand(Wand::strecke(p(100.0, 0.0), p(100.0, 100.0)));
        w.lampe(lampe(50.0, 100.0, 400.0, 0.0));
        let frei = w.hell(p(150.0, 105.0))[0];
        assert!(frei > 0.8 && w.hell(p(150.0, 95.0))[0] == 0.0);
        w.lampen.get_mut(&1).unwrap().groesse = 10.0;
        // auf der Schattengrenze kommt etwa die Haelfte an, beiderseits weniger und mehr
        let h: Vec<f64> = [92.0, 96.0, 100.0, 104.0, 108.0].iter().map(|&y| w.hell(p(150.0, y))[0]).collect();
        assert!(h.windows(2).all(|z| z[0] < z[1]), "{:?}", h);
        assert!((h[2] / h[4] - 0.5).abs() < 0.15, "{:?}", h);
    }

    #[test]
    fn kegel_leuchtet_nur_nach_vorn() {
        let mut w = Welt::neu([0.0; 3], 0.0);
        let mut l = lampe(0.0, 0.0, 100.0, 0.0);
        l.kegel = Some(Kegel::neu(90.0, 60.0, 10.0));
        w.lampe(l);
        // 90 Grad ist unten
        assert!(w.hell(p(0.0, 50.0))[0] > 0.5);
        assert_eq!(w.hell(p(0.0, -50.0))[0], 0.0);
        assert_eq!(w.hell(p(50.0, 0.0))[0], 0.0);
        let (innen, rand) = (w.hell(p(0.0, 50.0))[0], w.hell(p(50.0 * 25f64.to_radians().sin(), 50.0 * 25f64.to_radians().cos()))[0]);
        assert!(rand > 0.1 && rand < innen * 0.9);
    }

    #[test]
    fn kacheln_leuchten_wie_einzelne_kisten() {
        let plan = "#####...#.#...###.##....#";
        let fest: Vec<bool> = plan.chars().map(|c| c == '#').collect();
        let mut a = Welt::neu([0.0; 3], 8.0);
        let mut b = Welt::neu([0.0; 3], 8.0);
        a.wand(Wand::kacheln(&fest, 5, 40.0, 40.0, p(0.0, 0.0)));
        for (i, _) in fest.iter().enumerate().filter(|(_, f)| **f) {
            b.wand(kiste((i % 5) as f64 * 40.0, (i / 5) as f64 * 40.0, 40.0, 40.0));
        }
        for w in [&mut a, &mut b] { w.lampe(lampe(102.0, 61.0, 160.0, 0.0)); }
        let mut hell = 0;
        for y in 0..60 { for x in 0..60 {
            let q = p(x as f64 * 3.4 + 0.3, y as f64 * 3.4 + 0.3);
            let (u, v) = (a.hell(q)[0], b.hell(q)[0]);
            assert!((u - v).abs() < 1e-9, "{:?}: {} {}", q, u, v);
            if u > 0.0 { hell += 1; }
        } }
        assert!(hell > 300);
        // eine leere Karte ist eine Wand, die nichts tut
        a.waende.clear();
        a.wand(Wand::kacheln(&[false; 4], 2, 1.0, 1.0, p(0.0, 0.0)));
        assert!(a.hell(p(102.0, 190.0))[0] > 0.0);
    }

    #[test]
    fn sichtvieleck_fuellt_den_raum() {
        let mut w = Welt::neu([0.0; 3], 0.0);
        w.wand(kiste(0.0, 0.0, 100.0, 80.0));
        w.lampe(lampe(30.0, 30.0, 500.0, 0.0));
        let v = w.vieleck(&w.lampen[&1]);
        assert_eq!(v[0], p(30.0, 30.0));
        assert_eq!(v[1], v[v.len() - 1]);
        assert!((flaeche(&v[1..v.len() - 1]).abs() - 8000.0).abs() < 1.0, "{} {:?}", flaeche(&v[1..]), v);
        assert!(v.len() < 12, "{:?}", v);
        // ohne Wand der Kreis, als Kegel ein Stueck davon
        w.waende.clear();
        w.lampen.get_mut(&1).unwrap().r = 100.0;
        let kreis = flaeche(&w.vieleck(&w.lampen[&1])[1..]).abs();
        assert!((kreis / (std::f64::consts::PI * 10000.0) - 1.0).abs() < 0.01, "{}", kreis);
        for (grad, breite) in [(0.0, 90.0), (200.0, 60.0), (45.0, 270.0)] {
            w.lampen.get_mut(&1).unwrap().kegel = Some(Kegel::neu(grad, breite, 0.0));
            let stueck = flaeche(&w.vieleck(&w.lampen[&1])).abs();
            assert!((stueck / kreis - breite / 360.0).abs() < 0.01, "{} {}", grad, stueck / kreis);
        }
    }

    #[test]
    fn lampe_trifft_den_dieb_nur_im_freien() {
        let mut w = Welt::neu([0.0; 3], 10.0);
        w.wand(kiste(100.0, 80.0, 20.0, 40.0));
        w.lampe(lampe(50.0, 100.0, 200.0, 5.0));
        let l = &w.lampen[&1];
        assert!(w.trifft(l, p(90.0, 100.0)) && !w.trifft(l, p(150.0, 100.0)) && !w.trifft(l, p(50.0, 301.0)));
    }

    /// Kein Vergleich, nur eine Messung: `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn tempo() {
        let mut w = Welt::neu([0.1; 3], 12.0);
        let mut keim = 3;
        for _ in 0..80 { let (x, y) = (zahl(&mut keim) * 780.0, zahl(&mut keim) * 580.0); w.wand(kiste(x, y, 24.0, 24.0)); }
        for _ in 0..10 { let (x, y) = (zahl(&mut keim) * 800.0, zahl(&mut keim) * 600.0); w.lampe(lampe(x, y, 200.0, 5.0)); }
        let r = Raster { o: p(0.0, 0.0), w: 800.0, h: 600.0, spalten: 200, zeilen: 150 };
        for (name, tiefe, groesse) in [("ganz", 12.0, 5.0), ("ohne Wandtiefe", 0.0, 5.0), ("harte Schatten", 12.0, 0.0)] {
            w.tiefe = tiefe;
            for l in w.lampen.values_mut() { l.groesse = groesse; }
            let t = std::time::Instant::now();
            for _ in 0..100 { std::hint::black_box(w.karte(&r)); }
            println!("10 Lampen, 80 Kisten, 200x150, {}: {:.2} ms", name, t.elapsed().as_secs_f64() * 10.0);
        }
    }
}
