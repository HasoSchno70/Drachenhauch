//! Die Kachelsynthese ohne Laufzeit: Regeln (Kacheln mit Kanten oder
//! Ausschnitte eines Beispiels), die Welle und ihr Fortpflanzen. Pruefbar
//! mit `cargo test`; `lib.rs` bindet es an Drachenhauch.
//!
//! Richtungen: 0 rechts (+x), 1 unten (+y), 2 links, 3 oben. Felder in
//! Indexfolge `row * width + col` (wie grid und mapgen).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

pub const DX: [i64; 4] = [1, 0, -1, 0];
pub const DY: [i64; 4] = [0, 1, 0, -1];
pub const GEGEN: [usize; 4] = [2, 3, 0, 1];

/// Zellen mal Kacheln, die ein Lauf hoechstens haelt (je Paar vier Zaehler).
pub const MAX_PAARE: usize = 4_000_000;

// ------------------------------------------------------------- Zufall

/// splitmix64: klein, schnell, auf jedem System gleich.
#[derive(Clone)]
pub struct Zufall(u64);

impl Zufall {
    pub fn neu(keim: u64) -> Zufall { Zufall(keim) }

    pub fn naechste(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Gleichverteilt in [0, 1).
    pub fn zahl(&mut self) -> f64 { (self.naechste() >> 11) as f64 / (1u64 << 53) as f64 }
}

// ------------------------------------------------------------- Regeln

/// Eine Kachel mit vier Kanten: oben, rechts, unten, links -- oben/unten
/// von links nach rechts gelesen, links/rechts von oben nach unten.
#[derive(Clone, Debug)]
pub struct Kachel {
    pub name: String,
    pub kanten: [String; 4],
    pub gewicht: f64,
    pub drehung: u8,
}

pub const OBEN: usize = 0;
pub const RECHTS: usize = 1;
pub const UNTEN: usize = 2;
pub const LINKS: usize = 3;

fn umgedreht(s: &str) -> String { s.chars().rev().collect() }

/// Eine Viertelumdrehung im Uhrzeigersinn: links wird oben (umgedreht
/// gelesen), oben wird rechts, rechts wird unten (umgedreht), unten wird
/// links.
pub fn gedreht(k: &[String; 4]) -> [String; 4] {
    [umgedreht(&k[LINKS]), k[OBEN].clone(), umgedreht(&k[RECHTS]), k[UNTEN].clone()]
}

/// Die Kante einer Kachel, die in Richtung `d` zeigt.
fn kante_nach(k: &Kachel, d: usize) -> &str {
    match d { 0 => &k.kanten[RECHTS], 1 => &k.kanten[UNTEN], 2 => &k.kanten[LINKS], _ => &k.kanten[OBEN] }
}

/// Ein gelerntes Beispiel: n x n-Ausschnitte und wie oft sie vorkamen.
#[derive(Clone, Debug)]
pub struct Beispiel {
    pub n: usize,
    pub muster: Vec<Vec<i64>>,
    pub gewichte: Vec<f64>,
}

/// Die 8 Lagen eines Ausschnitts in der Folge Gumins: gedreht und
/// gespiegelt im Wechsel; `symmetrie` nimmt die ersten 1, 2, 4 oder 8.
fn lagen(p: &[i64], n: usize, symmetrie: usize) -> Vec<Vec<i64>> {
    let drehen = |q: &[i64]| -> Vec<i64> {
        (0..n * n).map(|i| { let (x, y) = (i % n, i / n); q[n - 1 - y + x * n] }).collect()
    };
    let spiegeln = |q: &[i64]| -> Vec<i64> {
        (0..n * n).map(|i| { let (x, y) = (i % n, i / n); q[n - 1 - x + y * n] }).collect()
    };
    let mut ps: Vec<Vec<i64>> = Vec::with_capacity(8);
    ps.push(p.to_vec());
    ps.push(spiegeln(&ps[0]));
    ps.push(drehen(&ps[0]));
    ps.push(spiegeln(&ps[2]));
    ps.push(drehen(&ps[2]));
    ps.push(spiegeln(&ps[4]));
    ps.push(drehen(&ps[4]));
    ps.push(spiegeln(&ps[6]));
    ps.truncate(symmetrie);
    ps
}

impl Beispiel {
    /// Alle Ausschnitte eines Beispiels `werte` (Indexfolge, `b` x `h`).
    pub fn lernen(werte: &[i64], b: usize, h: usize, n: usize, symmetrie: usize, ring: bool) -> Beispiel {
        let (xs, ys) = if ring { (b, h) } else { (b + 1 - n, h + 1 - n) };
        let mut index: HashMap<Vec<i64>, usize> = HashMap::new();
        let mut muster = Vec::new();
        let mut gewichte: Vec<f64> = Vec::new();
        for y in 0..ys {
            for x in 0..xs {
                let p: Vec<i64> = (0..n * n).map(|i| werte[(x + i % n) % b + ((y + i / n) % h) * b]).collect();
                for q in lagen(&p, n, symmetrie) {
                    match index.get(&q) {
                        Some(&k) => gewichte[k] += 1.0,
                        None => {
                            index.insert(q.clone(), muster.len());
                            muster.push(q);
                            gewichte.push(1.0);
                        }
                    }
                }
            }
        }
        Beispiel { n, muster, gewichte }
    }

    /// Passt `q` um (dx, dy) neben `p` -- stimmt die Ueberlappung?
    fn passt(&self, p: usize, q: usize, dx: i64, dy: i64) -> bool {
        let n = self.n as i64;
        let (p, q) = (&self.muster[p], &self.muster[q]);
        let (x0, x1) = if dx < 0 { (0, dx + n) } else { (dx, n) };
        let (y0, y1) = if dy < 0 { (0, dy + n) } else { (dy, n) };
        for y in y0..y1 {
            for x in x0..x1 {
                if p[(x + n * y) as usize] != q[(x - dx + n * (y - dy)) as usize] { return false; }
            }
        }
        true
    }
}

#[derive(Clone, Debug)]
pub enum Modell {
    Keins,
    Kacheln,
    Beispiel(Beispiel),
}

// --------------------------------------------------------------- Lauf

/// Ein Versuch: welche Kachel wo noch moeglich ist.
struct Lauf {
    wb: usize,
    wh: usize,
    t: usize,
    welle: Vec<bool>,
    zahl: Vec<u32>,
    stuetze: Vec<i32>,
    stapel: Vec<(usize, usize)>,
    haufen: BinaryHeap<Reverse<(u32, u64, usize)>>,
    /// 0 laeuft, 1 fertig, -1 Widerspruch.
    stand: i8,
    /// Schon die Vorgaben widersprechen einander.
    vorgaben_schlecht: bool,
}

pub struct Synth {
    pub breite: usize,
    pub hoehe: usize,
    pub keim: u64,
    pub ring: bool,
    pub kacheln: Vec<Kachel>,
    pub erlaubt: Vec<(usize, usize, usize)>,
    pub rand: Option<String>,
    pub modell: Modell,
    /// -1 = frei, sonst Kachel bzw. Wert des Beispiels.
    pub vorgaben: Vec<i64>,
    zufall: Zufall,
    nachbarn: Vec<[Vec<usize>; 4]>,
    lauf: Option<Lauf>,
}

impl Synth {
    pub fn neu(breite: usize, hoehe: usize, keim: u64, ring: bool) -> Synth {
        Synth {
            breite, hoehe, keim, ring,
            kacheln: Vec::new(), erlaubt: Vec::new(), rand: None,
            modell: Modell::Keins,
            vorgaben: vec![-1; breite * hoehe],
            zufall: Zufall::neu(keim),
            nachbarn: Vec::new(),
            lauf: None,
        }
    }

    /// Regeln oder Vorgaben haben sich geaendert: der Lauf beginnt neu.
    pub fn vergessen(&mut self) {
        self.lauf = None;
        self.nachbarn.clear();
    }

    pub fn keim_setzen(&mut self, keim: u64) {
        self.keim = keim;
        self.zufall = Zufall::neu(keim);
        self.lauf = None;
    }

    pub fn kachel(&mut self, name: &str, kanten: [String; 4], gewicht: f64, drehungen: usize) -> usize {
        let erste = self.kacheln.len();
        let mut k = kanten;
        for d in 0..drehungen {
            self.kacheln.push(Kachel { name: name.to_string(), kanten: k.clone(), gewicht, drehung: d as u8 });
            k = gedreht(&k);
        }
        self.modell = Modell::Kacheln;
        self.vergessen();
        erste
    }

    /// Wie viele Kacheln bzw. Ausschnitte es gibt.
    pub fn anzahl(&self) -> usize {
        match &self.modell {
            Modell::Beispiel(b) => b.muster.len(),
            _ => self.kacheln.len(),
        }
    }

    fn gewicht(&self, t: usize) -> f64 {
        match &self.modell {
            Modell::Beispiel(b) => b.gewichte[t],
            _ => self.kacheln[t].gewicht,
        }
    }

    /// Darf `b` in Richtung `d` neben `a` liegen?
    pub fn passt(&self, a: usize, b: usize, d: usize) -> bool {
        match &self.modell {
            Modell::Beispiel(bsp) => bsp.passt(a, b, DX[d], DY[d]),
            _ => {
                kante_nach(&self.kacheln[a], d) == kante_nach(&self.kacheln[b], GEGEN[d])
                    || self.erlaubt.iter().any(|&(x, y, r)| (x == a && y == b && r == d) || (x == b && y == a && r == GEGEN[d]))
            }
        }
    }

    /// Die Groesse der Welle: im Beispielmodell ohne Ring nur die Lagen,
    /// an denen ein ganzer Ausschnitt Platz hat.
    pub fn wellengroesse(&self) -> (usize, usize) {
        match &self.modell {
            Modell::Beispiel(b) if !self.ring => (self.breite + 1 - b.n, self.hoehe + 1 - b.n),
            _ => (self.breite, self.hoehe),
        }
    }

    /// Welle und Ausgabefeld: welche Zelle der Welle ein Feld der Ausgabe
    /// bestimmt, und wo darin.
    fn zelle_von(&self, x: usize, y: usize) -> (usize, usize, usize) {
        let (wb, wh) = self.wellengroesse();
        let (cx, cy) = (x.min(wb - 1), y.min(wh - 1));
        (cx + cy * wb, x - cx, y - cy)
    }

    fn nachbar(&self, i: usize, d: usize, wb: usize, wh: usize) -> Option<usize> {
        let (x, y) = ((i % wb) as i64 + DX[d], (i / wb) as i64 + DY[d]);
        if self.ring {
            let x = x.rem_euclid(wb as i64);
            let y = y.rem_euclid(wh as i64);
            Some(x as usize + y as usize * wb)
        } else if x < 0 || y < 0 || x >= wb as i64 || y >= wh as i64 {
            None
        } else {
            Some(x as usize + y as usize * wb)
        }
    }

    /// Beginnt einen Versuch: alles moeglich, dann Rand und Vorgaben.
    pub fn beginnen(&mut self) {
        let t = self.anzahl();
        if self.nachbarn.len() != t {
            let mut nb: Vec<[Vec<usize>; 4]> = vec![Default::default(); t];
            for a in 0..t {
                for d in 0..4 {
                    nb[a][d] = (0..t).filter(|&b| self.passt(a, b, d)).collect();
                }
            }
            self.nachbarn = nb;
        }
        let (wb, wh) = self.wellengroesse();
        let zellen = wb * wh;
        let mut stuetze = vec![0i32; zellen * t * 4];
        for i in 0..zellen {
            for k in 0..t {
                for d in 0..4 {
                    stuetze[(i * t + k) * 4 + d] = self.nachbarn[k][GEGEN[d]].len() as i32;
                }
            }
        }
        self.lauf = Some(Lauf {
            wb, wh, t,
            welle: vec![true; zellen * t],
            zahl: vec![t as u32; zellen],
            stuetze,
            stapel: Vec::new(),
            haufen: BinaryHeap::new(),
            stand: 0,
            vorgaben_schlecht: false,
        });
        // Was keinen Nachbarn haben kann, wo einer ist, faellt gleich.
        for i in 0..zellen {
            for k in 0..t {
                for d in 0..4 {
                    if self.nachbar(i, GEGEN[d], wb, wh).is_some() && self.nachbarn[k][GEGEN[d]].is_empty() {
                        self.streichen(i, k);
                        break;
                    }
                }
            }
        }
        // Der Rand verlangt eine Kante.
        if let (Modell::Kacheln, Some(r), false) = (&self.modell, self.rand.clone(), self.ring) {
            for i in 0..zellen {
                let (x, y) = (i % wb, i / wb);
                for k in 0..t {
                    let kn = &self.kacheln[k].kanten;
                    let falsch = (x == 0 && kn[LINKS] != r) || (x == wb - 1 && kn[RECHTS] != r)
                        || (y == 0 && kn[OBEN] != r) || (y == wh - 1 && kn[UNTEN] != r);
                    if falsch { self.streichen(i, k); }
                }
            }
        }
        // Vorgaben.
        for y in 0..self.hoehe {
            for x in 0..self.breite {
                let v = self.vorgaben[x + y * self.breite];
                if v < 0 { continue; }
                let (i, dx, dy) = self.zelle_von(x, y);
                for k in 0..t {
                    let passt = match &self.modell {
                        Modell::Beispiel(b) => b.muster[k][dx + dy * b.n] == v,
                        _ => k as i64 == v,
                    };
                    if !passt { self.streichen(i, k); }
                }
            }
        }
        self.fortpflanzen();
        let lauf = self.lauf.as_mut().expect("eben angelegt");
        if lauf.stand < 0 {
            lauf.vorgaben_schlecht = true;
        } else {
            for i in 0..zellen {
                if lauf.zahl[i] > 1 {
                    let s = self.zufall.naechste();
                    lauf.haufen.push(Reverse((lauf.zahl[i], s, i)));
                }
            }
        }
    }

    fn streichen(&mut self, i: usize, k: usize) {
        let lauf = self.lauf.as_mut().expect("Lauf");
        let t = lauf.t;
        if !lauf.welle[i * t + k] { return; }
        lauf.welle[i * t + k] = false;
        for d in 0..4 { lauf.stuetze[(i * t + k) * 4 + d] = 0; }
        lauf.zahl[i] -= 1;
        lauf.stapel.push((i, k));
        if lauf.zahl[i] == 0 {
            lauf.stand = -1;
        } else if lauf.zahl[i] > 1 {
            let s = self.zufall.naechste();
            lauf.haufen.push(Reverse((lauf.zahl[i], s, i)));
        }
    }

    fn fortpflanzen(&mut self) {
        loop {
            let (i1, k1, wb, wh, t) = {
                let lauf = self.lauf.as_mut().expect("Lauf");
                if lauf.stand < 0 { lauf.stapel.clear(); return; }
                match lauf.stapel.pop() {
                    Some((i, k)) => (i, k, lauf.wb, lauf.wh, lauf.t),
                    None => return,
                }
            };
            for d in 0..4 {
                let Some(i2) = self.nachbar(i1, d, wb, wh) else { continue };
                for j in 0..self.nachbarn[k1][d].len() {
                    let k2 = self.nachbarn[k1][d][j];
                    let lauf = self.lauf.as_mut().expect("Lauf");
                    let s = &mut lauf.stuetze[(i2 * t + k2) * 4 + d];
                    *s -= 1;
                    if *s == 0 && lauf.welle[i2 * t + k2] { self.streichen(i2, k2); }
                }
            }
        }
    }

    /// Eine Beobachtung samt Fortpflanzen; liefert den Stand.
    fn beobachten(&mut self) -> i8 {
        let gewaehlt = {
            let lauf = self.lauf.as_mut().expect("Lauf");
            if lauf.stand != 0 { return lauf.stand; }
            loop {
                match lauf.haufen.pop() {
                    None => break None,
                    Some(Reverse((z, _, i))) => if lauf.zahl[i] == z && z > 1 { break Some(i) },
                }
            }
        };
        let Some(i) = gewaehlt else {
            let lauf = self.lauf.as_mut().expect("Lauf");
            lauf.stand = 1;
            return 1;
        };
        let t = self.anzahl();
        let moeglich: Vec<usize> = {
            let lauf = self.lauf.as_ref().expect("Lauf");
            (0..t).filter(|&k| lauf.welle[i * t + k]).collect()
        };
        let summe: f64 = moeglich.iter().map(|&k| self.gewicht(k)).sum();
        let mut r = self.zufall.zahl() * summe;
        let mut wahl = *moeglich.last().expect("mehr als eine");
        for &k in &moeglich {
            r -= self.gewicht(k);
            if r < 0.0 { wahl = k; break; }
        }
        for &k in &moeglich {
            if k != wahl { self.streichen(i, k); }
        }
        self.fortpflanzen();
        self.lauf.as_ref().expect("Lauf").stand
    }

    fn lauf_da(&mut self) {
        if self.lauf.is_none() { self.beginnen(); }
    }

    /// Bis zu `zahl` Beobachtungen; 0 laeuft noch, 1 fertig, -1 Widerspruch.
    pub fn schritte(&mut self, zahl: usize) -> i8 {
        self.lauf_da();
        for _ in 0..zahl {
            let s = self.beobachten();
            if s != 0 { return s; }
        }
        let lauf = self.lauf.as_mut().expect("Lauf");
        if lauf.stand == 0 && lauf.zahl.iter().all(|&z| z == 1) { lauf.stand = 1; }
        lauf.stand
    }

    /// Bis zum Ende, nach einem Widerspruch neu, hoechstens `versuche` Mal.
    pub fn rechnen(&mut self, versuche: usize) -> bool {
        self.lauf_da();
        let mut n = 0;
        loop {
            if self.schritte(usize::MAX) == 1 { return true; }
            n += 1;
            if n >= versuche || self.lauf.as_ref().expect("Lauf").vorgaben_schlecht { return false; }
            self.beginnen();
        }
    }

    pub fn neu_beginnen(&mut self) { self.beginnen(); }

    /// Das Ergebnis je Feld der Ausgabe, -1 wo noch offen.
    pub fn ergebnis(&mut self) -> Vec<i64> {
        self.lauf_da();
        let lauf = self.lauf.as_ref().expect("Lauf");
        let t = lauf.t;
        let mut aus = Vec::with_capacity(self.breite * self.hoehe);
        for y in 0..self.hoehe {
            for x in 0..self.breite {
                let (i, dx, dy) = self.zelle_von(x, y);
                let v = if lauf.zahl[i] == 1 {
                    let k = (0..t).find(|&k| lauf.welle[i * t + k]).expect("genau eine");
                    match &self.modell {
                        Modell::Beispiel(b) => b.muster[k][dx + dy * b.n],
                        _ => k as i64,
                    }
                } else { -1 };
                aus.push(v);
            }
        }
        aus
    }

    /// Wie viele Moeglichkeiten jedes Feld der Ausgabe noch hat.
    pub fn moeglichkeiten(&mut self) -> Vec<i64> {
        self.lauf_da();
        let mut aus = Vec::with_capacity(self.breite * self.hoehe);
        for y in 0..self.hoehe {
            for x in 0..self.breite {
                let (i, _, _) = self.zelle_von(x, y);
                aus.push(self.lauf.as_ref().expect("Lauf").zahl[i] as i64);
            }
        }
        aus
    }
}

// -------------------------------------------------------------- Tests

#[cfg(test)]
mod tests {
    use super::*;

    fn k(o: &str, r: &str, u: &str, l: &str) -> [String; 4] {
        [o.to_string(), r.to_string(), u.to_string(), l.to_string()]
    }

    /// Strassen: Gras, Gerade, Kurve, T, Kreuzung -- Kante "s" = Strasse.
    fn strassen(s: &mut Synth) {
        s.kachel("gras", k("g", "g", "g", "g"), 6.0, 1);
        s.kachel("gerade", k("s", "g", "s", "g"), 2.0, 2);
        s.kachel("kurve", k("s", "s", "g", "g"), 1.0, 4);
        s.kachel("t", k("s", "s", "g", "s"), 0.5, 4);
        s.kachel("kreuz", k("s", "s", "s", "s"), 0.3, 1);
    }

    /// Jede Regel gilt in der fertigen Ausgabe des Kachelmodells.
    fn regeln_halten(s: &Synth, aus: &[i64]) {
        let (b, h) = (s.breite, s.hoehe);
        for y in 0..h {
            for x in 0..b {
                let a = aus[x + y * b];
                assert!(a >= 0, "offenes Feld {},{}", x, y);
                for d in 0..2 {
                    let (nx, ny) = (x as i64 + DX[d], y as i64 + DY[d]);
                    let (nx, ny) = if s.ring { (nx.rem_euclid(b as i64), ny.rem_euclid(h as i64)) } else { (nx, ny) };
                    if nx >= b as i64 || ny >= h as i64 { continue; }
                    let n = aus[nx as usize + ny as usize * b];
                    assert!(s.passt(a as usize, n as usize, d), "{} und {} passen nicht bei {},{} Richtung {}", a, n, x, y, d);
                }
            }
        }
    }

    #[test]
    fn drehen_kehrt_die_leserichtung_um() {
        // Eine Kachel mit Kanten, die die Leserichtung zeigen.
        let kn = k("ab", "cd", "ef", "gh");
        let g = gedreht(&kn);
        assert_eq!(g, k("hg", "ab", "dc", "ef"));
        // Vier Drehungen = wieder die Kachel.
        assert_eq!(gedreht(&gedreht(&gedreht(&g))), kn);
    }

    #[test]
    fn drehungen_werden_eigene_kacheln() {
        let mut s = Synth::neu(4, 4, 1, false);
        let erste = s.kachel("kurve", k("s", "s", "g", "g"), 1.0, 4);
        assert_eq!(erste, 0);
        assert_eq!(s.anzahl(), 4);
        assert_eq!(s.kacheln[1].kanten, k("g", "s", "s", "g"));
        assert_eq!(s.kacheln[3].drehung, 3);
    }

    #[test]
    fn kanten_entscheiden_wer_passt() {
        let mut s = Synth::neu(4, 4, 1, false);
        let g = s.kachel("gras", k("g", "g", "g", "g"), 1.0, 1);
        let w = s.kachel("waagrecht", k("g", "s", "g", "s"), 1.0, 1);
        assert!(s.passt(w, w, 0));
        assert!(!s.passt(w, g, 0));
        assert!(s.passt(w, g, 1));
        // Ausdruecklich erlaubt gilt in beide Richtungen.
        s.erlaubt.push((w, g, 0));
        assert!(s.passt(w, g, 0));
        assert!(s.passt(g, w, 2));
        assert!(!s.passt(g, w, 0));
    }

    #[test]
    fn strassen_erfuellen_jede_regel() {
        for keim in 0..20 {
            let mut s = Synth::neu(24, 16, keim, false);
            strassen(&mut s);
            assert!(s.rechnen(10), "Keim {}", keim);
            let aus = s.ergebnis();
            regeln_halten(&s, &aus);
        }
    }

    #[test]
    fn der_rand_verlangt_seine_kante() {
        let mut s = Synth::neu(12, 9, 5, false);
        strassen(&mut s);
        s.rand = Some("g".to_string());
        assert!(s.rechnen(10));
        let aus = s.ergebnis();
        regeln_halten(&s, &aus);
        for x in 0..12 {
            assert_eq!(s.kacheln[aus[x] as usize].kanten[OBEN], "g");
            assert_eq!(s.kacheln[aus[x + 8 * 12] as usize].kanten[UNTEN], "g");
        }
        for y in 0..9 {
            assert_eq!(s.kacheln[aus[y * 12] as usize].kanten[LINKS], "g");
            assert_eq!(s.kacheln[aus[11 + y * 12] as usize].kanten[RECHTS], "g");
        }
    }

    #[test]
    fn im_ring_passt_auch_der_rand() {
        let mut s = Synth::neu(10, 8, 3, true);
        strassen(&mut s);
        assert!(s.rechnen(20));
        let aus = s.ergebnis();
        regeln_halten(&s, &aus);
        // Ueber den Rand hinweg: rechte Spalte an die linke.
        for y in 0..8 {
            assert!(s.passt(aus[9 + y * 10] as usize, aus[y * 10] as usize, 0));
        }
    }

    #[test]
    fn vorgaben_bleiben_stehen() {
        let mut s = Synth::neu(10, 10, 9, false);
        strassen(&mut s);
        let kreuz = 11; // gras, gerade x2, kurve x4, t x4, kreuz
        assert_eq!(s.kacheln[kreuz].name, "kreuz");
        s.vorgaben[5 + 5 * 10] = kreuz as i64;
        assert!(s.rechnen(10));
        let aus = s.ergebnis();
        assert_eq!(aus[55], kreuz as i64);
        regeln_halten(&s, &aus);
    }

    #[test]
    fn unvereinbare_vorgaben_scheitern_gleich() {
        let mut s = Synth::neu(6, 6, 1, false);
        let g = s.kachel("gras", k("g", "g", "g", "g"), 1.0, 1);
        let w = s.kachel("wasser", k("w", "w", "w", "w"), 1.0, 1);
        s.vorgaben[0] = g as i64;
        s.vorgaben[1] = w as i64;
        assert!(!s.rechnen(10));
        assert_eq!(s.schritte(1), -1);
    }

    #[test]
    fn gleicher_keim_gleiches_ergebnis() {
        let mut a = Synth::neu(20, 12, 42, false);
        let mut b = Synth::neu(20, 12, 42, false);
        strassen(&mut a);
        strassen(&mut b);
        assert!(a.rechnen(10) && b.rechnen(10));
        assert_eq!(a.ergebnis(), b.ergebnis());
        let mut c = Synth::neu(20, 12, 43, false);
        strassen(&mut c);
        assert!(c.rechnen(10));
        assert_ne!(a.ergebnis(), c.ergebnis());
    }

    #[test]
    fn schritte_lassen_felder_offen() {
        let mut s = Synth::neu(16, 16, 2, false);
        strassen(&mut s);
        assert_eq!(s.schritte(3), 0);
        let aus = s.ergebnis();
        assert!(aus.iter().any(|&v| v < 0));
        assert!(aus.iter().any(|&v| v >= 0));
        let m = s.moeglichkeiten();
        for (v, z) in aus.iter().zip(&m) {
            assert_eq!(*v >= 0, *z == 1);
        }
        assert!(s.rechnen(10));
        assert!(s.moeglichkeiten().iter().all(|&z| z == 1));
    }

    #[test]
    fn ausschnitte_mit_lagen() {
        // 2x2 aus einem 3x3-Beispiel mit Ring, ohne Lagen.
        let w = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        let b = Beispiel::lernen(&w, 3, 3, 2, 1, true);
        assert_eq!(b.muster.len(), 9);
        assert_eq!(b.muster[0], vec![1, 2, 4, 5]);
        assert_eq!(b.muster[2], vec![3, 1, 6, 4]);
        // Ohne Ring nur die vier, die ganz hineinpassen.
        let b = Beispiel::lernen(&w, 3, 3, 2, 1, false);
        assert_eq!(b.muster.len(), 4);
        // Mit allen acht Lagen eines einzigen Ausschnitts.
        let b = Beispiel::lernen(&[1, 2, 3, 4], 2, 2, 2, 8, false);
        assert_eq!(b.muster.len(), 8);
        let b = Beispiel::lernen(&[1, 1, 1, 1], 2, 2, 2, 8, false);
        assert_eq!(b.muster.len(), 1);
        assert_eq!(b.gewichte[0], 8.0);
    }

    #[test]
    fn ueberlappung_muss_stimmen() {
        let b = Beispiel { n: 2, muster: vec![vec![1, 2, 3, 4], vec![2, 9, 4, 9], vec![9, 9, 9, 9]], gewichte: vec![1.0; 3] };
        assert!(b.passt(0, 1, 1, 0));
        assert!(!b.passt(0, 2, 1, 0));
        assert!(!b.passt(1, 0, 1, 0));
        assert!(b.passt(1, 0, -1, 0));
    }

    /// Ein Beispiel: Wege (1) in Gras (0), nie diagonal beruehrend.
    fn beispiel_wege() -> Vec<i64> {
        let z = [
            "00000000",
            "01111100",
            "01000100",
            "01000111",
            "01000100",
            "01111100",
            "00010000",
            "00010000",
        ];
        z.iter().flat_map(|r| r.chars().map(|c| if c == '1' { 1 } else { 0 })).collect()
    }

    #[test]
    fn beispiel_gibt_nur_bekannte_ausschnitte() {
        let w = beispiel_wege();
        let mut s = Synth::neu(20, 14, 7, false);
        let bsp = Beispiel::lernen(&w, 8, 8, 3, 8, true);
        s.modell = Modell::Beispiel(bsp.clone());
        assert!(s.rechnen(20));
        let aus = s.ergebnis();
        assert!(aus.iter().all(|&v| v == 0 || v == 1));
        // Jeder 3x3-Ausschnitt der Ausgabe kommt im Beispiel vor.
        for y in 0..12 {
            for x in 0..18 {
                let p: Vec<i64> = (0..9).map(|i| aus[x + i % 3 + (y + i / 3) * 20]).collect();
                assert!(bsp.muster.contains(&p), "Ausschnitt bei {},{} unbekannt: {:?}", x, y, p);
            }
        }
    }

    #[test]
    fn beispiel_mit_vorgabe() {
        let w = beispiel_wege();
        let mut s = Synth::neu(12, 12, 4, false);
        s.modell = Modell::Beispiel(Beispiel::lernen(&w, 8, 8, 3, 8, true));
        s.vorgaben[11 + 11 * 12] = 1; // die Ecke unten rechts: am Ende der Welle
        s.vorgaben[3 + 4 * 12] = 1;
        assert!(s.rechnen(20));
        let aus = s.ergebnis();
        assert_eq!(aus[11 + 11 * 12], 1);
        assert_eq!(aus[3 + 4 * 12], 1);
    }
}
