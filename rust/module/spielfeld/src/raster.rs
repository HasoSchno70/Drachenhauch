//! Die Mathematik der Raster -- ohne Laufzeit, mit `cargo test` pruefbar.
//! Entwurf: docs/intern/entwurf-modul-spielfeld.md.
//!
//! Hex rechnet axial `(q, r)` (Wuerfel: `s = -q - r`), Quadrat und Dreieck
//! in `(x, y)`. Die Karte ist ein Rechteck in versetzten Koordinaten;
//! `index` ist `row * breite + col`.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// Ein Feld in den eigenen Koordinaten der Art.
pub type Feld = (i64, i64);

const S3: f64 = 1.732_050_807_568_877_2;

/// Mehr Felder hat eine Karte nicht (je Feld 10 Bytes).
pub const MAX_FELDER: i64 = 4_000_000;
/// Mehr Radius nehmen Ring, Bereich und Sicht nicht.
pub const MAX_RADIUS: i64 = 1000;
/// So viele Felder untersucht eine Suche hoechstens (unbegrenzte Ebene).
const MAX_SCHRITTE: usize = 5_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Art {
    HexSpitz,
    HexFlach,
    Quadrat4,
    Quadrat8,
    Dreieck,
}

impl Art {
    pub fn aus_text(t: &str) -> Option<Art> {
        match t.trim().to_ascii_lowercase().as_str() {
            "hex" | "hex-pointy" => Some(Art::HexSpitz),
            "hex-flat" => Some(Art::HexFlach),
            "square" | "square4" => Some(Art::Quadrat4),
            "square8" => Some(Art::Quadrat8),
            "triangle" => Some(Art::Dreieck),
            _ => None,
        }
    }

    pub fn ist_hex(self) -> bool { matches!(self, Art::HexSpitz | Art::HexFlach) }
}

const HEX_RICHTUNGEN: [Feld; 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];
const Q4_RICHTUNGEN: [Feld; 4] = [(1, 0), (0, -1), (-1, 0), (0, 1)];
const Q8_RICHTUNGEN: [Feld; 8] = [(1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1)];

/// Was eine Suche findet, wenn sie zu gross wird.
#[derive(Debug, PartialEq)]
pub struct ZuGross;

/// Ein Raster: Art, Lage auf dem Schirm und, mit Groesse, die Karte.
pub struct Raster {
    pub art: Art,
    /// Versatz "odd" (true) oder "even" -- nur Hex.
    pub ungerade: bool,
    pub groesse: f64,
    pub ox: f64,
    pub oy: f64,
    /// 0 = unbegrenzte Ebene ohne Karte.
    pub breite: i64,
    pub hoehe: i64,
    pub kosten: Vec<f64>,
    pub gesperrt: Vec<bool>,
    pub dicht: Vec<bool>,
    /// `square8`: so viel mal kostet ein Diagonalschritt.
    pub diagonal: f64,
}

/// Eintrag der Warteschlange: kleinstes `f` zuerst, bei Gleichstand das
/// tiefere `g` (naeher am Ziel), dann die Reihenfolge des Einlegens.
struct Offen {
    f: f64,
    g: f64,
    nr: u64,
    feld: Feld,
}

impl PartialEq for Offen {
    fn eq(&self, o: &Self) -> bool { self.cmp(o) == Ordering::Equal }
}
impl Eq for Offen {}
impl PartialOrd for Offen {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) }
}
impl Ord for Offen {
    // BinaryHeap ist ein Max-Heap: "groesser" heisst "kommt zuerst".
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f)
            .then(self.g.total_cmp(&o.g))
            .then(o.nr.cmp(&self.nr))
    }
}

impl Raster {
    pub fn neu(art: Art, breite: i64, hoehe: i64, ungerade: bool) -> Raster {
        let n = (breite * hoehe).max(0) as usize;
        Raster {
            art, ungerade, groesse: 32.0, ox: 0.0, oy: 0.0, breite, hoehe,
            kosten: vec![1.0; n], gesperrt: vec![false; n], dicht: vec![false; n],
            diagonal: 1.0,
        }
    }

    pub fn hat_karte(&self) -> bool { self.breite > 0 }

    pub fn leeren(&mut self) {
        self.kosten.iter_mut().for_each(|k| *k = 1.0);
        self.gesperrt.iter_mut().for_each(|b| *b = false);
        self.dicht.iter_mut().for_each(|b| *b = false);
    }

    // ------------------------------------------------------ Koordinaten

    /// Axial -> versetzt `(col, row)`; Quadrat und Dreieck sind es schon.
    pub fn zu_versatz(&self, (q, r): Feld) -> Feld {
        match self.art {
            Art::HexSpitz => {
                let col = if self.ungerade { q + (r - (r & 1)) / 2 } else { q + (r + (r & 1)) / 2 };
                (col, r)
            }
            Art::HexFlach => {
                let row = if self.ungerade { r + (q - (q & 1)) / 2 } else { r + (q + (q & 1)) / 2 };
                (q, row)
            }
            _ => (q, r),
        }
    }

    pub fn aus_versatz(&self, (c, w): Feld) -> Feld {
        match self.art {
            Art::HexSpitz => {
                let q = if self.ungerade { c - (w - (w & 1)) / 2 } else { c - (w + (w & 1)) / 2 };
                (q, w)
            }
            Art::HexFlach => {
                let r = if self.ungerade { w - (c - (c & 1)) / 2 } else { w - (c + (c & 1)) / 2 };
                (c, r)
            }
            _ => (c, w),
        }
    }

    /// Die Stelle auf der Karte, `None` ausserhalb oder ohne Karte.
    pub fn index(&self, f: Feld) -> Option<usize> {
        if !self.hat_karte() { return None; }
        let (c, w) = self.zu_versatz(f);
        if c >= 0 && w >= 0 && c < self.breite && w < self.hoehe { Some((w * self.breite + c) as usize) } else { None }
    }

    pub fn innen(&self, f: Feld) -> bool { !self.hat_karte() || self.index(f).is_some() }

    /// Alle Felder der Karte in Indexfolge.
    pub fn felder(&self) -> Vec<Feld> {
        let mut aus = Vec::with_capacity((self.breite * self.hoehe).max(0) as usize);
        for w in 0..self.hoehe {
            for c in 0..self.breite {
                aus.push(self.aus_versatz((c, w)));
            }
        }
        aus
    }

    // ----------------------------------------------------------- Schirm

    fn dreieck_hoehe(&self) -> f64 { self.groesse * S3 / 2.0 }

    fn oben_spitz(x: i64, y: i64) -> bool { (x + y).rem_euclid(2) == 0 }

    /// Der Mittelpunkt ohne Ursprung (Feld (0, 0) liegt bei (0, 0)).
    fn roh_pixel(&self, (q, r): Feld) -> (f64, f64) {
        let s = self.groesse;
        let (q, rf) = (q as f64, r as f64);
        match self.art {
            Art::HexSpitz => (s * (S3 * q + S3 / 2.0 * rf), s * 1.5 * rf),
            Art::HexFlach => (s * 1.5 * q, s * (S3 / 2.0 * q + S3 * rf)),
            Art::Quadrat4 | Art::Quadrat8 => (s * q, s * rf),
            Art::Dreieck => {
                let h = self.dreieck_hoehe();
                let dy = if Self::oben_spitz(q as i64, r) { 0.0 } else { -h / 3.0 };
                (q * s / 2.0, rf * h + dy)
            }
        }
    }

    pub fn zu_pixel(&self, f: Feld) -> (f64, f64) {
        let (x, y) = self.roh_pixel(f);
        (self.ox + x, self.oy + y)
    }

    fn hex_runden(fq: f64, fr: f64) -> Feld {
        let fs = -fq - fr;
        let (mut q, mut r, s) = (fq.round(), fr.round(), fs.round());
        let (dq, dr, ds) = ((q - fq).abs(), (r - fr).abs(), (s - fs).abs());
        if dq > dr && dq > ds { q = -r - s; } else if dr > ds { r = -q - s; }
        (q as i64, r as i64)
    }

    /// Die drei Linienscharen des Dreiecksrasters an einem Rohpunkt:
    /// waagerecht (A), "/" (B), "\" (C). Ganzzahlig auf den Kanten.
    fn dreieck_scharen(&self, px: f64, py: f64) -> [f64; 3] {
        let h = self.dreieck_hoehe();
        let u = (px + self.groesse / 2.0) / self.groesse;
        let v = (py + 2.0 * h / 3.0) / h;
        [v, u + v / 2.0 - 0.5, u - v / 2.0 - 0.5]
    }

    fn roh_feld(&self, px: f64, py: f64) -> Feld {
        let s = self.groesse;
        match self.art {
            Art::HexSpitz => Self::hex_runden((S3 / 3.0 * px - py / 3.0) / s, (2.0 / 3.0 * py) / s),
            Art::HexFlach => Self::hex_runden((2.0 / 3.0 * px) / s, (-px / 3.0 + S3 / 3.0 * py) / s),
            Art::Quadrat4 | Art::Quadrat8 => ((px / s + 0.5).floor() as i64, (py / s + 0.5).floor() as i64),
            Art::Dreieck => {
                let [a, b, c] = self.dreieck_scharen(px, py);
                let (y, b, c) = (a.floor() as i64, b.floor() as i64, c.floor() as i64);
                match 2 * y + 1 - 2 * (b - c) {
                    1 => (2 * b + 1 - y, y),
                    -1 => (2 * b - y, y),
                    // Genau auf einer Ecke: der naechste Mittelpunkt.
                    _ => {
                        let x0 = (2.0 * (px / s)).floor() as i64;
                        (x0 - 2..=x0 + 2).map(|x| (x, y))
                            .min_by(|f, g| {
                                let (fx, fy) = self.roh_pixel(*f);
                                let (gx, gy) = self.roh_pixel(*g);
                                ((fx - px).powi(2) + (fy - py).powi(2)).total_cmp(&((gx - px).powi(2) + (gy - py).powi(2)))
                            })
                            .unwrap_or((x0, y))
                    }
                }
            }
        }
    }

    pub fn aus_pixel(&self, x: f64, y: f64) -> Feld { self.roh_feld(x - self.ox, y - self.oy) }

    /// Die Ecken, im Uhrzeigersinn auf dem Schirm, um `mass` um die Mitte
    /// gestreckt.
    pub fn ecken(&self, f: Feld, mass: f64) -> Vec<(f64, f64)> {
        let (cx, cy) = self.zu_pixel(f);
        let s = self.groesse * mass;
        let rel: Vec<(f64, f64)> = match self.art {
            Art::HexSpitz | Art::HexFlach => {
                let start = if self.art == Art::HexSpitz { -30.0f64 } else { 0.0 };
                (0..6).map(|i| {
                    let w = (start + 60.0 * i as f64).to_radians();
                    (s * w.cos(), s * w.sin())
                }).collect()
            }
            Art::Quadrat4 | Art::Quadrat8 => {
                let h = s / 2.0;
                vec![(-h, -h), (h, -h), (h, h), (-h, h)]
            }
            Art::Dreieck => {
                let h = s * S3 / 2.0;
                if Self::oben_spitz(f.0, f.1) {
                    vec![(0.0, -2.0 * h / 3.0), (s / 2.0, h / 3.0), (-s / 2.0, h / 3.0)]
                } else {
                    vec![(-s / 2.0, -h / 3.0), (s / 2.0, -h / 3.0), (0.0, 2.0 * h / 3.0)]
                }
            }
        };
        rel.into_iter().map(|(x, y)| (cx + x, cy + y)).collect()
    }

    // ---------------------------------------------------- Nachbarschaft

    pub fn richtungen(&self, f: Feld) -> Vec<Feld> {
        match self.art {
            Art::HexSpitz | Art::HexFlach => HEX_RICHTUNGEN.to_vec(),
            Art::Quadrat4 => Q4_RICHTUNGEN.to_vec(),
            Art::Quadrat8 => Q8_RICHTUNGEN.to_vec(),
            Art::Dreieck => {
                if Self::oben_spitz(f.0, f.1) { vec![(1, 0), (0, 1), (-1, 0)] } else { vec![(1, 0), (0, -1), (-1, 0)] }
            }
        }
    }

    pub fn richtungen_zahl(&self) -> usize {
        match self.art {
            Art::HexSpitz | Art::HexFlach => 6,
            Art::Quadrat4 => 4,
            Art::Quadrat8 => 8,
            Art::Dreieck => 3,
        }
    }

    pub fn nachbar(&self, f: Feld, richtung: usize) -> Option<Feld> {
        self.richtungen(f).get(richtung).map(|d| (f.0 + d.0, f.1 + d.1))
    }

    /// Die Nachbarn auf der Karte.
    pub fn nachbarn(&self, f: Feld) -> Vec<Feld> {
        self.richtungen(f).into_iter().map(|d| (f.0 + d.0, f.1 + d.1)).filter(|n| self.innen(*n)).collect()
    }

    fn dreieck_linien(x: i64, y: i64) -> [i64; 3] {
        [y, (x + y).div_euclid(2), (x - y - 1).div_euclid(2)]
    }

    pub fn abstand(&self, a: Feld, b: Feld) -> i64 {
        let (dq, dr) = (b.0 - a.0, b.1 - a.1);
        match self.art {
            Art::HexSpitz | Art::HexFlach => (dq.abs() + dr.abs() + (dq + dr).abs()) / 2,
            Art::Quadrat4 => dq.abs() + dr.abs(),
            Art::Quadrat8 => dq.abs().max(dr.abs()),
            Art::Dreieck => {
                let (la, lb) = (Self::dreieck_linien(a.0, a.1), Self::dreieck_linien(b.0, b.1));
                (la[0] - lb[0]).abs() + (la[1] - lb[1]).abs() + (la[2] - lb[2]).abs()
            }
        }
    }

    /// Die Linie von `a` nach `b`; `seite` (+1/-1) schiebt sie um einen
    /// winzigen Betrag, der Gleichstaende entscheidet.
    pub fn linie_seite(&self, a: Feld, b: Feld, seite: f64) -> Vec<Feld> {
        if a == b { return vec![a]; }
        let e = 1e-6 * self.groesse * seite;
        let (ax, ay) = self.roh_pixel(a);
        let (bx, by) = self.roh_pixel(b);
        let (ax, ay, bx, by) = (ax + e, ay + 2.0 * e, bx + e, by + 2.0 * e);
        let punkt = |t: f64| (ax + (bx - ax) * t, ay + (by - ay) * t);
        let mut aus: Vec<Feld> = Vec::new();
        let dazu = |f: Feld, aus: &mut Vec<Feld>| if aus.last() != Some(&f) { aus.push(f) };
        match self.art {
            Art::HexSpitz | Art::HexFlach | Art::Quadrat8 => {
                let n = self.abstand(a, b);
                for i in 0..=n {
                    let (x, y) = punkt(i as f64 / n as f64);
                    dazu(self.roh_feld(x, y), &mut aus);
                }
            }
            Art::Quadrat4 | Art::Dreieck => {
                // Jede Kante, die die Strecke kreuzt, der Reihe nach: die
                // Felder dazwischen sind Nachbarn.
                let scharen = |x: f64, y: f64| -> Vec<f64> {
                    if self.art == Art::Dreieck { self.dreieck_scharen(x, y).to_vec() }
                    else { vec![x / self.groesse - 0.5, y / self.groesse - 0.5] }
                };
                let (fa, fb) = (scharen(ax, ay), scharen(bx, by));
                let mut ts = vec![0.0, 1.0];
                for (f0, f1) in fa.iter().zip(&fb) {
                    if f0 == f1 { continue; }
                    let (lo, hi) = (f0.min(*f1), f0.max(*f1));
                    let mut m = lo.floor() + 1.0;
                    while m <= hi {
                        ts.push((m - f0) / (f1 - f0));
                        m += 1.0;
                    }
                }
                ts.sort_by(|x, y| x.total_cmp(y));
                dazu(a, &mut aus);
                for w in ts.windows(2) {
                    let (x, y) = punkt((w[0] + w[1]) / 2.0);
                    dazu(self.roh_feld(x, y), &mut aus);
                }
                dazu(b, &mut aus);
            }
        }
        aus
    }

    pub fn linie(&self, a: Feld, b: Feld) -> Vec<Feld> { self.linie_seite(a, b, 1.0) }

    /// Winkel auf dem Schirm ab rechts gegen den Uhrzeigersinn, 0..2pi.
    fn winkel(&self, mitte: Feld, f: Feld) -> (f64, f64) {
        let (mx, my) = self.roh_pixel(mitte);
        let (x, y) = self.roh_pixel(f);
        let w = (-(y - my)).atan2(x - mx);
        let w = if w < -1e-9 { w + std::f64::consts::TAU } else { w.max(0.0) };
        (w, (x - mx).hypot(y - my))
    }

    /// Alle Felder bis `radius` (ohne Kartenfilter), von innen nach aussen,
    /// je Ring ab rechts gegen den Uhrzeigersinn.
    fn um(&self, m: Feld, radius: i64, nur_ring: bool) -> Vec<Feld> {
        let n = radius;
        let mut aus: Vec<(i64, f64, f64, Feld)> = Vec::new();
        let rein = |f: Feld, aus: &mut Vec<(i64, f64, f64, Feld)>| {
            let d = self.abstand(m, f);
            if d <= n && (!nur_ring || d == n) {
                let (w, l) = self.winkel(m, f);
                aus.push((d, w, l, f));
            }
        };
        match self.art {
            Art::HexSpitz | Art::HexFlach => {
                for dq in -n..=n {
                    for dr in (-n).max(-dq - n)..=n.min(-dq + n) {
                        rein((m.0 + dq, m.1 + dr), &mut aus);
                    }
                }
            }
            _ => {
                let rx = if self.art == Art::Dreieck { n + 2 } else { n };
                for dy in -n..=n {
                    for dx in -rx..=rx {
                        rein((m.0 + dx, m.1 + dy), &mut aus);
                    }
                }
            }
        }
        aus.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));
        aus.into_iter().map(|e| e.3).collect()
    }

    pub fn ring(&self, m: Feld, radius: i64) -> Vec<Feld> {
        self.um(m, radius, true).into_iter().filter(|f| self.innen(*f)).collect()
    }

    pub fn bereich(&self, m: Feld, radius: i64) -> Vec<Feld> {
        self.um(m, radius, false).into_iter().filter(|f| self.innen(*f)).collect()
    }

    // ------------------------------------------------------------ Karte

    pub fn kosten_von(&self, f: Feld) -> Option<f64> {
        if !self.hat_karte() { return Some(1.0); }
        self.index(f).map(|i| self.kosten[i])
    }

    pub fn ist_gesperrt(&self, f: Feld) -> bool {
        if !self.hat_karte() { return false; }
        self.index(f).map(|i| self.gesperrt[i]).unwrap_or(true)
    }

    pub fn ist_dicht(&self, f: Feld) -> bool {
        if !self.hat_karte() { return false; }
        self.index(f).map(|i| self.dicht[i]).unwrap_or(true)
    }

    fn kleinste_kosten(&self) -> f64 {
        if !self.hat_karte() { return 1.0; }
        self.kosten.iter().zip(&self.gesperrt).filter(|(_, g)| !**g).map(|(k, _)| *k)
            .fold(f64::INFINITY, f64::min)
            .min(1e300)
    }

    fn ist_diagonal(&self, a: Feld, b: Feld) -> bool {
        self.art == Art::Quadrat8 && a.0 != b.0 && a.1 != b.1
    }

    /// Wohin man von `f` aus geht, mit den Kosten des Schritts.
    fn schritte(&self, f: Feld) -> Vec<(Feld, f64)> {
        let frei = |g: Feld| self.innen(g) && !self.ist_gesperrt(g);
        let mut aus = Vec::new();
        for d in self.richtungen(f) {
            let n = (f.0 + d.0, f.1 + d.1);
            if !frei(n) { continue; }
            let mut k = self.kosten_von(n).unwrap_or(1.0);
            if d.0 != 0 && d.1 != 0 && self.art == Art::Quadrat8 {
                // Keine Ecke schneiden.
                if !frei((f.0 + d.0, f.1)) || !frei((f.0, f.1 + d.1)) { continue; }
                k *= self.diagonal;
            }
            aus.push((n, k));
        }
        aus
    }

    /// Nie zu hoch: Abstand mal kleinste Kosten.
    fn schaetzung(&self, a: Feld, b: Feld, minc: f64) -> f64 {
        if self.art == Art::Quadrat8 {
            let (dx, dy) = ((b.0 - a.0).abs() as f64, (b.1 - a.1).abs() as f64);
            let (mx, mn) = (dx.max(dy), dx.min(dy));
            let f = self.diagonal;
            minc * if f >= 1.0 { (mx - mn) + f.min(2.0) * mn } else { mx * f }
        } else {
            minc * self.abstand(a, b) as f64
        }
    }

    /// Der billigste Weg von `a` nach `b`, beide eingeschlossen; leer, wenn
    /// es keinen gibt.
    pub fn weg(&self, a: Feld, b: Feld) -> Result<Vec<Feld>, ZuGross> {
        if !self.innen(a) || !self.innen(b) || self.ist_gesperrt(b) { return Ok(Vec::new()); }
        if a == b { return Ok(vec![a]); }
        let minc = self.kleinste_kosten();
        let mut offen = BinaryHeap::new();
        let mut beste: HashMap<Feld, (f64, Feld)> = HashMap::new();
        let mut nr = 0u64;
        beste.insert(a, (0.0, a));
        offen.push(Offen { f: self.schaetzung(a, b, minc), g: 0.0, nr, feld: a });
        let mut schritte = 0usize;
        while let Some(o) = offen.pop() {
            if o.feld == b { break; }
            if o.g > beste[&o.feld].0 { continue; }
            schritte += 1;
            if schritte > MAX_SCHRITTE { return Err(ZuGross); }
            for (n, k) in self.schritte(o.feld) {
                let g = o.g + k;
                if beste.get(&n).map_or(true, |(alt, _)| g < *alt) {
                    beste.insert(n, (g, o.feld));
                    nr += 1;
                    offen.push(Offen { f: g + self.schaetzung(n, b, minc), g, nr, feld: n });
                }
            }
        }
        if !beste.contains_key(&b) { return Ok(Vec::new()); }
        let mut aus = vec![b];
        let mut f = b;
        while f != a {
            f = beste[&f].1;
            aus.push(f);
        }
        aus.reverse();
        Ok(aus)
    }

    /// Was ein Weg kostet: jedes betretene Feld nach dem ersten. `None` mit
    /// dem ersten Feld, das nicht auf der Karte liegt.
    pub fn weg_kosten(&self, weg: &[Feld]) -> Result<f64, Feld> {
        let mut summe = 0.0;
        for (i, f) in weg.iter().enumerate() {
            let k = self.kosten_von(*f).ok_or(*f)?;
            if i > 0 {
                summe += if self.ist_diagonal(weg[i - 1], *f) { k * self.diagonal } else { k };
            }
        }
        Ok(summe)
    }

    /// Was von `a` aus mit `budget` erreichbar ist, billigste zuerst.
    pub fn erreichbar(&self, a: Feld, budget: f64) -> Result<Vec<(Feld, f64)>, ZuGross> {
        if !self.innen(a) || budget < 0.0 { return Ok(Vec::new()); }
        let mut offen = BinaryHeap::new();
        let mut beste: HashMap<Feld, f64> = HashMap::new();
        let mut aus = Vec::new();
        let mut nr = 0u64;
        beste.insert(a, 0.0);
        offen.push(Offen { f: 0.0, g: 0.0, nr, feld: a });
        while let Some(o) = offen.pop() {
            if o.f > beste[&o.feld] { continue; }
            aus.push((o.feld, o.f));
            if aus.len() > MAX_SCHRITTE { return Err(ZuGross); }
            for (n, k) in self.schritte(o.feld) {
                let g = o.f + k;
                if g <= budget + 1e-9 && beste.get(&n).map_or(true, |alt| g < *alt) {
                    beste.insert(n, g);
                    nr += 1;
                    // Gleiche Kosten: in der Reihenfolge des Findens.
                    offen.push(Offen { f: g, g: 0.0, nr, feld: n });
                }
            }
        }
        Ok(aus)
    }

    fn frei_bis(&self, a: Feld, b: Feld, seite: f64) -> bool {
        let l = self.linie_seite(a, b, seite);
        l.iter().skip(1).take(l.len().saturating_sub(2)).all(|f| self.innen(*f) && !self.ist_dicht(*f))
    }

    /// Was von `a` aus bis `radius` zu sehen ist, von innen nach aussen.
    pub fn sicht(&self, a: Feld, radius: i64) -> Vec<Feld> {
        if !self.innen(a) { return Vec::new(); }
        self.bereich(a, radius).into_iter()
            .filter(|f| *f == a || self.frei_bis(a, *f, 1.0) || self.frei_bis(a, *f, -1.0))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    const ARTEN: [Art; 5] = [Art::HexSpitz, Art::HexFlach, Art::Quadrat4, Art::Quadrat8, Art::Dreieck];

    fn ebene(art: Art) -> Raster { Raster::neu(art, 0, 0, true) }

    /// Abstand ueber eine Breitensuche, unabhaengig von der Formel.
    fn bfs_abstand(g: &Raster, a: Feld, b: Feld) -> i64 {
        let mut gesehen = HashSet::from([a]);
        let mut schlange = VecDeque::from([(a, 0)]);
        while let Some((f, d)) = schlange.pop_front() {
            if f == b { return d; }
            for n in g.richtungen(f).into_iter().map(|r| (f.0 + r.0, f.1 + r.1)) {
                if gesehen.insert(n) { schlange.push_back((n, d + 1)); }
            }
        }
        unreachable!()
    }

    fn sind_nachbarn(g: &Raster, a: Feld, b: Feld) -> bool {
        g.richtungen(a).into_iter().any(|d| (a.0 + d.0, a.1 + d.1) == b)
    }

    #[test]
    fn versatz_hin_und_zurueck() {
        for art in ARTEN {
            for ungerade in [true, false] {
                let g = Raster::neu(art, 0, 0, ungerade);
                for q in -7..7 {
                    for r in -7..7 {
                        assert_eq!(g.aus_versatz(g.zu_versatz((q, r))), (q, r), "{:?} {}", art, ungerade);
                    }
                }
            }
        }
    }

    #[test]
    fn versatz_wie_red_blob() {
        // odd-r: die ungeraden Reihen sind nach rechts geschoben.
        let g = Raster::neu(Art::HexSpitz, 0, 0, true);
        assert_eq!(g.zu_versatz((0, 1)), (0, 1));
        assert_eq!(g.zu_versatz((-1, 2)), (0, 2));
        assert_eq!(g.zu_versatz((-1, 3)), (0, 3));
        assert_eq!(g.aus_versatz((0, -1)), (1, -1));
        // even-r
        let g = Raster::neu(Art::HexSpitz, 0, 0, false);
        assert_eq!(g.zu_versatz((0, 1)), (1, 1));
        // odd-q
        let g = Raster::neu(Art::HexFlach, 0, 0, true);
        assert_eq!(g.zu_versatz((1, 0)), (1, 0));
        assert_eq!(g.zu_versatz((2, -1)), (2, 0));
        // even-q
        let g = Raster::neu(Art::HexFlach, 0, 0, false);
        assert_eq!(g.zu_versatz((1, 0)), (1, 1));
    }

    #[test]
    fn pixel_hin_und_zurueck() {
        for art in ARTEN {
            let mut g = ebene(art);
            g.groesse = 17.5;
            g.ox = 100.0;
            g.oy = -40.0;
            for q in -9..9 {
                for r in -9..9 {
                    let (x, y) = g.zu_pixel((q, r));
                    assert_eq!(g.aus_pixel(x, y), (q, r), "{:?} Mitte", art);
                    // Auch nahe an den Ecken (90 % des Weges dorthin).
                    for (ex, ey) in g.ecken((q, r), 0.9) {
                        assert_eq!(g.aus_pixel(ex, ey), (q, r), "{:?} Ecke ({}, {})", art, q, r);
                    }
                }
            }
        }
    }

    #[test]
    fn ursprung_ist_die_mitte_von_null() {
        for art in ARTEN {
            let mut g = ebene(art);
            g.ox = 50.0;
            g.oy = 60.0;
            assert_eq!(g.zu_pixel((0, 0)), (50.0, 60.0), "{:?}", art);
        }
        let g = ebene(Art::HexSpitz);
        let (x, y) = g.zu_pixel((1, 0));
        assert!((x - 32.0 * S3).abs() < 1e-9 && y.abs() < 1e-9);
        let g = ebene(Art::HexFlach);
        let (x, y) = g.zu_pixel((0, 1));
        assert!(x.abs() < 1e-9 && (y - 32.0 * S3).abs() < 1e-9);
    }

    #[test]
    fn ecken_im_uhrzeigersinn() {
        for art in ARTEN {
            let g = ebene(art);
            for f in [(0, 0), (1, 0), (3, -2)] {
                let e = g.ecken(f, 1.0);
                assert_eq!(e.len(), match art { Art::Dreieck => 3, Art::Quadrat4 | Art::Quadrat8 => 4, _ => 6 });
                // Flaeche mit y nach unten positiv = im Uhrzeigersinn auf dem Schirm.
                let mut a = 0.0;
                for i in 0..e.len() {
                    let (p, q) = (e[i], e[(i + 1) % e.len()]);
                    a += p.0 * q.1 - q.0 * p.1;
                }
                assert!(a > 0.0, "{:?} {:?}", art, f);
            }
        }
    }

    #[test]
    fn dreiecke_teilen_kanten_mit_den_nachbarn() {
        let g = ebene(Art::Dreieck);
        for x in -4..4 {
            for y in -4..4 {
                let e = g.ecken((x, y), 1.0);
                for n in g.nachbarn((x, y)) {
                    let en = g.ecken(n, 1.0);
                    let gemeinsam = e.iter().filter(|p| en.iter().any(|q| (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9)).count();
                    assert_eq!(gemeinsam, 2, "({}, {}) und {:?}", x, y, n);
                }
            }
        }
    }

    #[test]
    fn abstand_wie_breitensuche() {
        for art in ARTEN {
            let g = ebene(art);
            for a in [(0, 0), (1, 0), (-2, 3)] {
                for q in -5..=5 {
                    for r in -5..=5 {
                        assert_eq!(g.abstand(a, (q, r)), bfs_abstand(&g, a, (q, r)), "{:?} {:?} -> ({}, {})", art, a, q, r);
                    }
                }
            }
        }
    }

    #[test]
    fn nachbarn_sind_gegenseitig() {
        for art in ARTEN {
            let g = ebene(art);
            for q in -3..3 {
                for r in -3..3 {
                    for n in g.nachbarn((q, r)) {
                        assert_eq!(g.abstand((q, r), n), 1);
                        assert!(sind_nachbarn(&g, n, (q, r)), "{:?}", art);
                    }
                }
            }
        }
    }

    #[test]
    fn linien_haengen_zusammen() {
        for art in ARTEN {
            let g = ebene(art);
            for b in [(5, -2), (-4, 7), (0, 6), (7, 0), (-3, -3), (1, 1)] {
                for seite in [1.0, -1.0] {
                    let l = g.linie_seite((0, 0), b, seite);
                    assert_eq!(l.first(), Some(&(0, 0)));
                    assert_eq!(l.last(), Some(&b));
                    for w in l.windows(2) {
                        assert!(sind_nachbarn(&g, w[0], w[1]), "{:?} -> {:?}: {:?}", art, b, l);
                    }
                    // Hex und square8: genau Abstand + 1 Felder.
                    if matches!(art, Art::HexSpitz | Art::HexFlach | Art::Quadrat8) {
                        assert_eq!(l.len() as i64, g.abstand((0, 0), b) + 1);
                    }
                }
            }
        }
    }

    #[test]
    fn hex_linie_wie_red_blob() {
        let g = ebene(Art::HexSpitz);
        assert_eq!(g.linie((0, 0), (3, 0)), vec![(0, 0), (1, 0), (2, 0), (3, 0)]);
        assert_eq!(g.linie((0, 0), (0, -2)), vec![(0, 0), (0, -1), (0, -2)]);
    }

    #[test]
    fn ringe_und_bereiche() {
        let g = ebene(Art::HexSpitz);
        assert_eq!(g.ring((0, 0), 0), vec![(0, 0)]);
        for n in 1..6 {
            assert_eq!(g.ring((2, -1), n).len() as i64, 6 * n);
            assert_eq!(g.bereich((2, -1), n).len() as i64, 3 * n * (n + 1) + 1);
        }
        // Ab rechts gegen den Uhrzeigersinn.
        assert_eq!(g.ring((0, 0), 1), vec![(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)]);
        let q = ebene(Art::Quadrat4);
        assert_eq!(q.ring((0, 0), 2).len(), 8);
        assert_eq!(q.bereich((0, 0), 2).len(), 13);
        let q = ebene(Art::Quadrat8);
        assert_eq!(q.ring((0, 0), 2).len(), 16);
        assert_eq!(q.bereich((0, 0), 2).len(), 25);
        // Dreieck: so viele, wie die Breitensuche findet.
        let d = ebene(Art::Dreieck);
        for n in 0..5 {
            let mut zahl = 0;
            for x in -15..15 {
                for y in -8..8 {
                    if bfs_abstand(&d, (1, 0), (x, y)) == n { zahl += 1; }
                }
            }
            assert_eq!(d.ring((1, 0), n).len(), zahl, "Dreieck Ring {}", n);
        }
        // Bereich von innen nach aussen.
        let b = g.bereich((0, 0), 3);
        assert!(b.windows(2).all(|w| g.abstand((0, 0), w[0]) <= g.abstand((0, 0), w[1])));
    }

    #[test]
    fn karte_schneidet_ab() {
        let g = Raster::neu(Art::HexSpitz, 5, 4, true);
        assert_eq!(g.felder().len(), 20);
        for (i, f) in g.felder().into_iter().enumerate() {
            assert_eq!(g.index(f), Some(i));
        }
        assert!(g.innen((0, 0)) && !g.innen((-1, 0)) && !g.innen((0, 4)));
        // (0, 0) in der Ecke: 2 Nachbarn auf der Karte (odd-r).
        assert_eq!(g.nachbarn((0, 0)), vec![(1, 0), (0, 1)]);
        assert!(g.bereich((0, 0), 10).len() == 20);
    }

    #[test]
    fn weg_ist_der_billigste() {
        // Eine Mauer mit Luecke unten; ein Sumpf mitten im kurzen Weg.
        let mut g = Raster::neu(Art::Quadrat4, 7, 5, true);
        for y in 0..4 {
            let i = g.index((3, y)).unwrap();
            g.gesperrt[i] = true;
        }
        let w = g.weg((0, 0), (6, 0)).unwrap();
        assert_eq!(w.first(), Some(&(0, 0)));
        assert_eq!(w.last(), Some(&(6, 0)));
        assert!(w.contains(&(3, 4)));
        assert_eq!(w.len(), 15);
        assert_eq!(g.weg_kosten(&w), Ok(14.0));
        // Ganz zu: kein Weg.
        let i = g.index((3, 4)).unwrap();
        g.gesperrt[i] = true;
        assert_eq!(g.weg((0, 0), (6, 0)).unwrap(), Vec::<Feld>::new());
        // Ziel gesperrt: leer; Start gesperrt: geht.
        g.gesperrt[i] = false;
        let s = g.index((0, 0)).unwrap();
        g.gesperrt[s] = true;
        assert_eq!(g.weg((0, 0), (6, 0)).unwrap().len(), 15);
        assert_eq!(g.weg((6, 0), (0, 0)).unwrap(), Vec::<Feld>::new());
    }

    #[test]
    fn weg_umgeht_teures_gelaende() {
        let mut g = Raster::neu(Art::HexSpitz, 8, 8, true);
        let a = g.aus_versatz((1, 3));
        let b = g.aus_versatz((6, 3));
        let gerade = g.weg(a, b).unwrap();
        assert_eq!(gerade.len() as i64, g.abstand(a, b) + 1);
        // Den geraden Weg verteuern: der neue ist laenger, aber billiger.
        for f in &gerade[1..gerade.len() - 1] {
            let i = g.index(*f).unwrap();
            g.kosten[i] = 10.0;
        }
        let w = g.weg(a, b).unwrap();
        assert!(w.len() > gerade.len());
        assert!(g.weg_kosten(&w).unwrap() < g.weg_kosten(&gerade).unwrap());
        for p in w.windows(2) {
            assert!(sind_nachbarn(&g, p[0], p[1]));
        }
        // Derselbe Aufruf, derselbe Weg.
        assert_eq!(g.weg(a, b).unwrap(), w);
    }

    #[test]
    fn weg_gegen_dijkstra() {
        // Zufaellige Kosten (fester Keim): A* findet so billig wie Dijkstra.
        let mut keim = 12345u64;
        let mut zufall = || { keim = keim.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (keim >> 33) as f64 / (1u64 << 31) as f64 };
        for art in ARTEN {
            let mut g = Raster::neu(art, 12, 10, true);
            for i in 0..120 {
                g.kosten[i] = 1.0 + (zufall() * 5.0).floor();
                g.gesperrt[i] = zufall() < 0.15;
            }
            g.diagonal = 1.4;
            let f = g.felder();
            let (a, b) = (f[13], f[100]);
            g.gesperrt[13] = false;
            g.gesperrt[100] = false;
            let w = g.weg(a, b).unwrap();
            let alle = g.erreichbar(a, 1e9).unwrap();
            let dijkstra = alle.iter().find(|(x, _)| *x == b).map(|(_, k)| *k);
            match dijkstra {
                Some(k) => assert!((g.weg_kosten(&w).unwrap() - k).abs() < 1e-9, "{:?}", art),
                None => assert!(w.is_empty()),
            }
        }
    }

    #[test]
    fn square8_schneidet_keine_ecken() {
        let mut g = Raster::neu(Art::Quadrat8, 3, 3, true);
        let i = g.index((1, 0)).unwrap();
        g.gesperrt[i] = true;
        let w = g.weg((0, 0), (1, 1)).unwrap();
        assert_eq!(w, vec![(0, 0), (0, 1), (1, 1)]);
        g.gesperrt[i] = false;
        assert_eq!(g.weg((0, 0), (1, 1)).unwrap(), vec![(0, 0), (1, 1)]);
        g.diagonal = 3.0;
        assert_eq!(g.weg((0, 0), (1, 1)).unwrap().len(), 3);
    }

    #[test]
    fn erreichbar_mit_budget() {
        let mut g = Raster::neu(Art::HexSpitz, 9, 9, true);
        let m = g.aus_versatz((4, 4));
        let e = g.erreichbar(m, 2.0).unwrap();
        assert_eq!(e.len(), 19);
        assert_eq!(e[0], (m, 0.0));
        assert!(e.windows(2).all(|w| w[0].1 <= w[1].1));
        // Ein Nachbar kostet 3: er und was dahinter liegt, faellt weg.
        let n = (m.0 + 1, m.1);
        let i = g.index(n).unwrap();
        g.kosten[i] = 3.0;
        let e = g.erreichbar(m, 2.0).unwrap();
        assert!(!e.iter().any(|(f, _)| *f == n));
        assert_eq!(e.len(), 17);
    }

    #[test]
    fn sicht_hinter_mauern() {
        let mut g = Raster::neu(Art::Quadrat8, 11, 11, true);
        let m = (5, 5);
        assert_eq!(g.sicht(m, 3).len(), 49);
        // Eine Mauer rechts: dahinter ist es dunkel, die Mauer selbst sichtbar.
        for y in 3..=7 {
            let i = g.index((6, y)).unwrap();
            g.dicht[i] = true;
        }
        let s = g.sicht(m, 3);
        assert!(s.contains(&(6, 5)));
        assert!(!s.contains(&(7, 5)) && !s.contains(&(8, 5)));
        assert!(s.contains(&(4, 5)) && s.contains(&(2, 5)));
        // Ein einzelnes Feld verdeckt die Felder genau dahinter, nicht die daneben.
        let mut h = Raster::neu(Art::HexSpitz, 11, 11, true);
        let m = h.aus_versatz((5, 5));
        let w = (m.0 + 1, m.1);
        let i = h.index(w).unwrap();
        h.dicht[i] = true;
        let s = h.sicht(m, 3);
        assert!(s.contains(&w));
        assert!(!s.contains(&(m.0 + 2, m.1)) && !s.contains(&(m.0 + 3, m.1)));
        assert!(s.contains(&(m.0 + 2, m.1 - 1)) && s.contains(&(m.0 + 1, m.1 - 1)));
        assert_eq!(s[0], m);
    }

    #[test]
    fn unbegrenzte_ebene() {
        let g = ebene(Art::HexFlach);
        assert!(g.innen((1000, -5000)));
        let w = g.weg((0, 0), (30, -10)).unwrap();
        assert_eq!(w.len() as i64, g.abstand((0, 0), (30, -10)) + 1);
        assert_eq!(g.sicht((0, 0), 2).len(), 19);
        assert_eq!(g.kosten_von((5, 5)), Some(1.0));
        assert!(!g.ist_gesperrt((5, 5)) && !g.ist_dicht((5, 5)));
    }
}
