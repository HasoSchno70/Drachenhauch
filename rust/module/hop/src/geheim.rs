//! Geheime Raeume: Rechtecke des Levels, die wie Wand aussehen, bis jemand
//! hineingeht. Sie sind nur verdeckt; fest ist darin, was in der Karte fest ist.

use crate::kamera::Raum;
use crate::spiel::{Ereignis, Spiel};
use crate::welt::JE_SEKUNDE;

/// So lange braucht die Decke, bis sie ganz weg ist (Schritte).
const SICHT: f64 = 0.4 * JE_SEKUNDE;
/// In einem geladenen Stand ist sie schon lange weg.
const LANGE: i64 = -1_000_000;

/// Beruehren sie sich mit mehr als einer Ecke?
fn gehoeren_zusammen(a: &Raum, b: &Raum) -> bool {
    let x = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let y = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    x >= 0 && y >= 0 && (x > 0 || y > 0)
}

impl Spiel {
    /// Alle Rechtecke, die mit `i` einen Raum bilden.
    fn geheimraum(&self, i: usize) -> Vec<usize> {
        let g = &self.karte.geheim;
        let mut raum = vec![i];
        let mut n = 0;
        while n < raum.len() {
            let a = &g[raum[n]];
            let neu: Vec<usize> = (0..g.len()).filter(|j| !raum.contains(j) && gehoeren_zusammen(a, &g[*j])).collect();
            raum.extend(neu);
            n += 1;
        }
        raum
    }

    /// Wie viele geheime Raeume das Level hat, und wie viele davon gefunden sind.
    pub fn geheimnisse(&self) -> (i64, i64) {
        let erste: Vec<usize> = (0..self.gefunden.len()).filter(|&i| self.geheimraum(i).iter().all(|&j| j >= i)).collect();
        (erste.len() as i64, erste.iter().filter(|&&i| self.gefunden[i].is_some()).count() as i64)
    }

    /// Steht Spieler `p` in einem, den noch niemand kennt?
    pub fn entdecken(&mut self, p: usize) {
        for i in 0..self.gefunden.len() {
            let r = self.karte.geheim[i];
            if self.gefunden[i].is_some() || !self.f[p].in_rechteck(r) { continue; }
            for j in self.geheimraum(i) { self.gefunden[j] = Some(self.w.zeit as i64); }
            let (x, y) = (r.0 as f64 + r.2 as f64 / 2.0, (r.1 + r.3) as f64);
            self.melden(Ereignis { art: "secret", ding: -1, wer: p as i64, x, y, n: 0 });
        }
    }

    /// Wie dicht diese Kachel verdeckt ist: 1 = ganz, 0 = gar nicht.
    pub fn decke(&self, spalte: i64, reihe: i64) -> f64 {
        let t = self.w.t as i64;
        let mitte = |n: i64| n.saturating_mul(t).saturating_add(t / 2);
        let (x, y) = (mitte(spalte), mitte(reihe));
        let drin = |r: &Raum| x >= r.0 as i64 && y >= r.1 as i64 && x < r.0 as i64 + r.2 as i64 && y < r.1 as i64 + r.3 as i64;
        self.karte.geheim.iter().zip(&self.gefunden).filter(|(r, _)| drin(r))
            .map(|(_, g)| g.map_or(1.0, |seit| (1.0 - (self.w.zeit as i64 - seit) as f64 / SICHT).max(0.0)))
            .fold(0.0, f64::max)
    }

    /// Die Ecken der gefundenen, fuer den Stand.
    pub fn geheim_stand(&self) -> Vec<(i32, i32)> {
        self.karte.geheim.iter().zip(&self.gefunden).filter(|(_, g)| g.is_some()).map(|(r, _)| (r.0, r.1)).collect()
    }

    pub fn geheim_laden(&mut self, ecke: (i32, i32)) {
        for (r, g) in self.karte.geheim.iter().zip(&mut self.gefunden) {
            if (r.0, r.1) == ecke { *g = Some(LANGE); }
        }
    }
}
