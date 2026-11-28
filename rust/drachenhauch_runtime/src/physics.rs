//! Broadphase-Kollision (PHYSICS_BROAD_*) fuer viele Kreis-Entities.
//!
//! (Urspruenglich portiert aus dem geloeschten PyO3-Helfer gb_native.)
//! Die Paar-Reihenfolge ist deterministisch (pro i aufsteigende j, j > i) --
//! DH-Programme sollten sich trotzdem nicht auf die Reihenfolge verlassen.
//!
//! Uniform-Grid mit Zellgroesse = 2 * max(radius): jede Entity liegt in genau
//! EINER Zelle, ueberlappende Kreise sind in derselben oder einer Nachbarzelle
//! -> 3x3-Nachbarschaft genuegt, O(n) statt O(n^2). Exakter Kreis-Test
//! (Abstand^2 < (r_i + r_j)^2, strikt `<`). Paar-Reihenfolge: pro i aufsteigende
//! j (j > i).

use std::collections::HashMap;

pub struct BroadPhase {
    xs: Vec<f64>,
    ys: Vec<f64>,
    rs: Vec<f64>,
    pairs: Vec<(i64, i64)>,
}

impl BroadPhase {
    pub fn new() -> Self {
        BroadPhase { xs: Vec::new(), ys: Vec::new(), rs: Vec::new(), pairs: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.xs.clear();
        self.ys.clear();
        self.rs.clear();
        self.pairs.clear();
    }

    /// Fuegt einen Kreis hinzu, liefert seinen 0-basierten Index.
    pub fn add(&mut self, x: f64, y: f64, r: f64) -> i64 {
        self.xs.push(x);
        self.ys.push(y);
        self.rs.push(r);
        (self.xs.len() - 1) as i64
    }

    pub fn count(&self) -> i64 {
        self.xs.len() as i64
    }

    /// Berechnet alle ueberlappenden Paare, speichert sie und liefert die Anzahl.
    pub fn query(&mut self) -> i64 {
        self.pairs.clear();
        let n = self.xs.len();
        if n < 2 {
            return 0;
        }
        let mut max_r = 0.0f64;
        for &r in &self.rs {
            if r > max_r {
                max_r = r;
            }
        }
        if max_r <= 0.0 {
            // Ohne positiven Radius keine Ueberlappung (strikt `<`).
            return 0;
        }
        let cs = 2.0 * max_r;
        let cell = |x: f64, y: f64| -> (i64, i64) {
            ((x / cs).floor() as i64, (y / cs).floor() as i64)
        };

        let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for i in 0..n {
            grid.entry(cell(self.xs[i], self.ys[i])).or_default().push(i);
        }

        let mut cands: Vec<usize> = Vec::new();
        for i in 0..n {
            let (cx, cy) = cell(self.xs[i], self.ys[i]);
            cands.clear();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if let Some(v) = grid.get(&(cx + dx, cy + dy)) {
                        for &j in v {
                            if j > i {
                                cands.push(j);
                            }
                        }
                    }
                }
            }
            cands.sort_unstable();
            for &j in &cands {
                let ddx = self.xs[i] - self.xs[j];
                let ddy = self.ys[i] - self.ys[j];
                let rsum = self.rs[i] + self.rs[j];
                if ddx * ddx + ddy * ddy < rsum * rsum {
                    self.pairs.push((i as i64, j as i64));
                }
            }
        }
        self.pairs.len() as i64
    }

    pub fn pair_count(&self) -> i64 {
        self.pairs.len() as i64
    }
    pub fn pair_a(&self, i: usize) -> i64 {
        self.pairs[i].0
    }
    pub fn pair_b(&self, i: usize) -> i64 {
        self.pairs[i].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paare(b: &BroadPhase) -> Vec<(i64, i64)> {
        (0..b.pair_count() as usize).map(|i| (b.pair_a(i), b.pair_b(i))).collect()
    }

    #[test]
    fn ueberlappung_ist_strikt() {
        let mut b = BroadPhase::new();
        assert_eq!(b.add(0.0, 0.0, 5.0), 0);
        b.add(9.0, 0.0, 5.0);    // Abstand 9 < 10: Treffer
        b.add(19.0, 0.0, 5.0);   // zu 1 genau 10: Beruehrung zaehlt nicht
        b.add(100.0, 0.0, 5.0);  // weit weg
        assert_eq!(b.count(), 4);
        assert_eq!(b.query(), 1);
        assert_eq!(paare(&b), vec![(0, 1)]);
        b.clear();
        assert_eq!(b.count(), 0);
        assert_eq!(b.pair_count(), 0);
    }

    #[test]
    fn ohne_radius_keine_paare() {
        let mut b = BroadPhase::new();
        b.add(1.0, 1.0, 0.0);
        b.add(1.0, 1.0, 0.0);
        assert_eq!(b.query(), 0);
    }

    #[test]
    fn gitter_findet_dasselbe_wie_alle_paare() {
        // Pseudo-Zufall (LCG), auch negative Koordinaten und Zellgrenzen
        let mut s: u64 = 12345;
        let mut rnd = || { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) as f64 / (1u64 << 31) as f64 };
        let mut b = BroadPhase::new();
        let mut k = Vec::new();
        for _ in 0..200 {
            let (x, y, r) = (rnd() * 200.0 - 100.0, rnd() * 200.0 - 100.0, 1.0 + rnd() * 6.0);
            b.add(x, y, r);
            k.push((x, y, r));
        }
        let mut soll = Vec::new();
        for i in 0..k.len() {
            for j in (i + 1)..k.len() {
                let (dx, dy, rs) = (k[i].0 - k[j].0, k[i].1 - k[j].1, k[i].2 + k[j].2);
                if dx * dx + dy * dy < rs * rs { soll.push((i as i64, j as i64)); }
            }
        }
        assert!(!soll.is_empty());
        assert_eq!(b.query(), soll.len() as i64);
        // Reihenfolge: je i aufsteigende j -- wie die Doppelschleife
        assert_eq!(paare(&b), soll);
    }
}
