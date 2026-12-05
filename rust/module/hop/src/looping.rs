//! Loopings: ein Kreis, an dessen Innenseite die Figur mit genug Schwung
//! einmal herumfaehrt. Er ist keine Kachel; fest ist nur der Boden darunter.
//! Gerechnet wird wie bei den Seilen ohne Sinus, mit der Richtung von der
//! Mitte zu den Fuessen: so kommt ueberall dasselbe heraus.

use crate::figur::Melder;
use crate::spiel::Spiel;

/// So schnell muss man ohne Angabe unten sein, um ganz herumzukommen.
pub const TEMPO: f64 = 300.0;
/// Wer langsamer als dieser Teil davon ankommt, laeuft unten durch.
const ANLAUF: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bahn {
    /// Welcher Looping der Karte.
    pub i: usize,
    /// Von der Mitte zu den Fuessen, Laenge 1.
    pub u: (f64, f64),
    /// Tempo entlang der Bahn; positiv heisst unten nach rechts.
    pub v: f64,
    /// Wo die Fuesse sind, zum Zeichnen.
    pub fuss: (f64, f64),
}

impl Spiel {
    /// Mitte, Halbmesser und Schwere eines Loopings. Die Schwere ist so gewaehlt,
    /// dass gerade herumkommt, wer unten so schnell ist wie angegeben.
    pub fn looping_mass(&self, i: usize) -> ((f64, f64), f64, f64) {
        let ((x, y, d, _), tempo) = self.karte.loopings[i];
        let r = d as f64 / 2.0;
        ((x as f64 + r, y as f64 + r), r, tempo * tempo / (5.0 * r))
    }

    /// Lief Spieler `p` in diesem Schritt unten durch die Mitte eines Loopings
    /// (vorher war seine Mitte bei `vorher`), faehrt er hinein, wenn er schnell genug ist.
    pub fn looping_fassen(&mut self, p: usize, vorher: i32, m: Melder) {
        let f = &self.f[p];
        if !f.kann_bahn() { return; }
        let (jetzt, fuss, vx) = (f.mitte(), f.fuss(), f.vx);
        for (i, &((x, y, d, _), tempo)) in self.karte.loopings.iter().enumerate() {
            let c = x + d / 2;
            let durch = (vorher < c && jetzt >= c && vx > 0.0) || (vorher > c && jetzt <= c && vx < 0.0);
            if !durch || fuss != y + d || vx.abs() < tempo * ANLAUF { continue; }
            let f = &mut self.f[p];
            let u = (0.0, 1.0);
            f.bahn = Some(crate::looping::Bahn { i, u, v: vx, fuss: (c as f64, fuss as f64) });
            m.push("loop");
            return;
        }
    }

    /// Wie weit die Figur im Looping gekippt ist, in Grad im Uhrzeigersinn; sonst 0.
    pub fn neigung(&self, p: usize) -> f64 {
        self.f[p].bahn.map_or(0.0, |b| (-b.u.0).atan2(b.u.1).to_degrees())
    }

    /// Ein Schritt fuer Spieler `p`, der im Looping ist.
    pub fn im_looping(&mut self, p: usize, m: Melder) {
        let Some(b) = self.f[p].bahn else { return };
        let (c, r, g) = self.looping_mass(b.i);
        self.f[p].fahren(&self.w, c, r, g, m);
    }
}
