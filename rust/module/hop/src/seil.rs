//! Seile: sie pendeln, und wer daranhaengt, schwingt mit. Gerechnet wird mit
//! dem Ende statt mit dem Winkel, ohne Sinus: so kommt ueberall dasselbe heraus.

use crate::spiel::Spiel;
use crate::welt::{Ding, Sorte, DT};

type P = (f64, f64);

const SCHWERE: f64 = 900.0;
/// So viel Schwung verliert ein Seil je Sekunde, allein und mit jemandem daran.
const REIBUNG: (f64, f64) = (1.2, 0.15);
/// So stark holt die Figur Schwung.
const SCHWUNG: f64 = 220.0;
/// So nah am Anfang des Seils greift sie hoechstens.
pub const OBEN: f64 = 10.0;
/// Hoeher als bis zu diesem Teil seiner Laenge unter dem Haken steigt es nicht.
const FLACH: f64 = 0.25;
/// So weit duerfen ihre Haende vom Seil weg sein, ehe sie loslaesst.
const FERN: f64 = 12.0;

fn lang(p: P) -> f64 { (p.0 * p.0 + p.1 * p.1).sqrt() }

/// Nur was quer zum Seil geht, bewegt sein Ende.
pub fn quer(v: P, e: P) -> P {
    let l = lang(e);
    let n = (e.0 / l, e.1 / l);
    let d = v.0 * n.0 + v.1 * n.1;
    (v.0 - d * n.0, v.1 - d * n.1)
}

impl Ding {
    /// Wo ein Seil haengt.
    pub fn haken(&self) -> P { (self.x as f64 + self.w as f64 / 2.0, self.y as f64) }

    /// Von dort bis zum Ende; `r` ist, wie weit es aus der Ruhe ist.
    fn seil(&self) -> P { (self.r.0, self.r.1 + self.h as f64) }

    pub fn seil_setzen(&mut self, e: P, v: P) {
        let (l, h) = (lang(e), self.h as f64);
        let e = (e.0 / l * h, e.1 / l * h);
        self.r = (e.0, e.1 - h);
        self.v = quer(v, e);
    }

    fn pendeln(&mut self, zug: f64, reibung: f64) {
        let (e, b) = (self.seil(), 1.0 - reibung * DT);
        let v = quer((self.v.0 + zug * DT, self.v.1 + SCHWERE * DT), e);
        let v = if e.1 < FLACH * self.h as f64 && v.1 < 0.0 { (0.0, 0.0) } else { (v.0 * b, v.1 * b) };
        self.seil_setzen((e.0 + v.0 * DT, e.1 + v.1 * DT), v);
    }
}

impl Spiel {
    /// Ein Seil, an dem niemand haengt, pendelt aus.
    pub fn seil_frei(&mut self, i: usize) {
        if self.f.iter().any(|f| f.seil.is_some_and(|s| s.0 == i)) { return; }
        // Das Seil eines Enterhakens haelt nur, solange jemand daran haengt.
        if self.w.dinge[i].geworfen { self.entfernen(i); return; }
        let d = &mut self.w.dinge[i];
        if lang(d.v) < 1.0 && lang(d.r) < 0.5 { (d.v, d.r) = Default::default(); } else { d.pendeln(0.0, REIBUNG.0); }
    }

    /// Wer in der Luft ein Seil beruehrt, haelt sich fest.
    pub fn seil_greifen(&mut self, p: usize) {
        let f = &self.f[p];
        if !f.kann_seil() { return; }
        let hand = (f.mitte() as f64, f.y as f64);
        let (nah, tief) = (f.w as f64 / 2.0 + 1.0, f.h as f64 / 2.0);
        for i in 0..self.w.dinge.len() {
            let d = &self.w.dinge[i];
            if d.sorte != Sorte::Seil || !d.da || self.f.iter().any(|f| f.seil.is_some_and(|s| s.0 == i)) { continue; }
            let (a, e, l) = (d.haken(), d.seil(), d.h as f64);
            let weg = ((hand.0 - a.0) * e.0 + (hand.1 - a.1) * e.1) / l;
            let halt = weg.clamp(OBEN.min(l), l);
            let ab = (a.0 + e.0 / l * halt - hand.0, a.1 + e.1 / l * halt - hand.1);
            // Springt sie knapp ueber den Haken, greift sie noch hinunter.
            if ab.0.abs() > nah || ab.1 < -nah || ab.1 > tief { continue; }
            // Ihr Schwung geht auf das Seil ueber.
            let mal = (l / halt).min(1.5);
            let v = (self.f[p].vx * mal, self.f[p].vy * mal);
            self.w.dinge[i].v = quer(v, e);
            self.f[p].seil_fassen((i, halt));
            self.melden_von("grab", i, p as i64);
            return;
        }
    }

    /// Ein Schritt von Spieler `p` am Seil `i`, gehalten `halt` unter dem Haken.
    pub fn schwingen(&mut self, p: usize, (i, halt): (usize, f64), m: &mut Vec<&'static str>) {
        let f = &mut self.f[p];
        let d = &mut self.w.dinge[i];
        let l = d.h as f64;
        let teil = halt / l;
        if f.seil_wollen((d.v.0 * teil, d.v.1 * teil), m) { return; }
        let halt = (halt + f.ein.y * f.k.climb * DT).clamp(OBEN.min(l), l);
        f.seil = Some((i, halt));
        d.pendeln(f.ein.x * SCHWUNG, REIBUNG.1);
        let (a, e) = (d.haken(), d.seil());
        let soll = (a.0 + e.0 / l * halt, a.1 + e.1 / l * halt);
        let v = (d.v.0 * halt / l, d.v.1 * halt / l);
        let steht = f.seil_folgen(&self.w, (soll.0.round() as i32, soll.1.round() as i32), v);
        let ist = (f.mitte() as f64, f.y as f64);
        let fehlt = lang((ist.0 - soll.0, ist.1 - soll.1));
        if steht || fehlt > FERN { f.seil_lassen((0.0, 0.0)); return; }
        if fehlt > 1.5 {
            // An einer Wand: das Seil bleibt, wo sie ist, und federt zurueck.
            let d = &mut self.w.dinge[i];
            let v = d.v;
            d.seil_setzen((ist.0 - a.0, (ist.1 - a.1).max(1.0)), (-0.3 * v.0, -0.3 * v.1));
        }
    }
}
