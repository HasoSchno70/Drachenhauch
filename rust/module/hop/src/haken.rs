//! Der Enterhaken: Die Figur wirft ihn, er greift in die erste feste Kachel in
//! Reichweite, und sie schwingt an einem Seil dorthin wie an jedem anderen. Laesst
//! sie los, ist das Seil weg.

use crate::seil::{quer, OBEN};
use crate::spiel::Spiel;

impl Spiel {
    /// Spieler `p` wirft den Haken nach (`dx`, `dy`). Liefert, ob er griff; ohne
    /// `hook` in der Datei `None`.
    pub fn haken_werfen(&mut self, p: usize, (dx, dy): (f64, f64)) -> Option<bool> {
        let (bau, weit) = self.k.haken?;
        let f = &self.f[p];
        let frei = !f.tot() && !f.boden && f.seil.is_none() && f.halt.is_none() && f.bahn.is_none()
            && f.griff.is_none() && f.last.is_none() && !f.klettert && !f.nass;
        if !frei { return Some(false); }
        let hand = (f.mitte() as f64, f.y as f64);
        let l = (dx * dx + dy * dy).sqrt();
        let n = (dx / l, dy / l);
        // In ganzen Pixeln die Richtung entlang, bis es fest wird.
        let mut fest = None;
        for s in 1..=weit {
            let q = ((hand.0 + n.0 * s as f64).round() as i32, (hand.1 + n.1 * s as f64).round() as i32);
            if self.w.kacheln_fest(q.0, q.1, 1, 1) { fest = Some(q); break; }
        }
        let Some((x, y)) = fest else { return Some(false) };
        // Der Haken sitzt an der Kante, gerade vor dem Festen.
        let haken = (x as f64 - n.0, y as f64 - n.1);
        let e = (hand.0 - haken.0, hand.1 - haken.1);
        let lang = (e.0 * e.0 + e.1 * e.1).sqrt();
        // Ein Seil haengt nach unten: Er greift nur, was ueber ihrer Hand ist.
        if lang < 2.0 * OBEN || e.1 < OBEN { return Some(false); }
        let b = self.k.bauten[bau].gross.0;
        let hx = haken.0.round() as i32;
        let Some(i) = self.dazu(bau, (hx - b / 2, haken.1.round() as i32, b, lang.round() as i32)) else { return Some(false) };
        let v = (self.f[p].vx, self.f[p].vy);
        let d = &mut self.w.dinge[i];
        d.geworfen = true;
        d.seil_setzen((e.0 + (haken.0 - hx as f64), e.1), quer(v, e));
        self.ding_lage(i);
        self.w.dinge[i].alt = self.w.dinge[i].neu;
        let halt = self.w.dinge[i].h as f64;
        self.f[p].seil_fassen((i, halt));
        self.melden_von("hook", i, p as i64);
        Some(true)
    }
}
