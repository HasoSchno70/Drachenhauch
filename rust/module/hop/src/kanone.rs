//! Kanonen und Roehren: Die Figur ist eine Weile darin, unsichtbar und
//! unverwundbar, und kommt dann heraus -- aus der Kanone geschossen, aus der
//! Roehre am anderen Ende.

use crate::figur::{Melder, Zustand};
use crate::spiel::Spiel;

/// Worin die Figur gerade steckt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Halt {
    /// In der Kanone `ding`: Sie schiesst nach `rest` Sekunden, ohne Zeit auf
    /// Sprung (`los`: der Sprung war seit dem Hineinfallen einmal los).
    Kanone { ding: usize, rest: Option<f64>, los: bool },
    /// In der Roehre `ding` auf dem Weg zum naechsten `ziel`.
    Rohr { ding: usize, ziel: usize, rest: f64 },
}

impl Spiel {
    /// Spieler `p` faellt in die Kanone `i`. `false`, wenn dort kein Platz ist.
    pub fn kanone_laden(&mut self, p: usize, i: usize) -> bool {
        let d = &self.w.dinge[i];
        let (x, fuss, bau) = (d.x + d.w / 2, d.y + d.h, d.bau);
        if !self.versetzen(p, x, fuss) { return false; }
        let rest = self.k.bauten[bau].kanone.map(|k| k.2).filter(|&t| t > 0.0);
        let f = &mut self.f[p];
        f.halt = Some(Halt::Kanone { ding: i, rest, los: !f.ein.sprung });
        f.zustand = Zustand::Kanone;
        true
    }

    /// Spieler `p` geht in die Roehre `i`, die nach `ziel` fuehrt.
    pub fn einsteigen(&mut self, p: usize, i: usize, ziel: usize, zeit: f64) {
        // Ein Reittier passt nicht mit hinein.
        self.absteigen(p, true);
        let f = &mut self.f[p];
        (f.vx, f.vy, f.rx, f.ry) = (0.0, 0.0, 0.0, 0.0);
        f.halt = Some(Halt::Rohr { ding: i, ziel, rest: zeit });
        f.zustand = Zustand::Rohr;
        f.tor_frei = false;
        self.melden_von("pipe", i, p as i64);
    }

    /// Ein Schritt in der Kanone oder in der Roehre.
    pub fn gehalten(&mut self, p: usize, m: Melder) {
        let dt = crate::welt::DT;
        let f = &mut self.f[p];
        (f.vx, f.vy, f.rx, f.ry) = (0.0, 0.0, 0.0, 0.0);
        match f.halt {
            Some(Halt::Kanone { ding, rest, los }) => {
                f.zustand = Zustand::Kanone;
                let rest = rest.map(|t| t - dt);
                let feuer = match rest { Some(t) => t <= 1e-9, None => los && f.ein.sprung };
                f.halt = Some(Halt::Kanone { ding, rest, los: los || !f.ein.sprung });
                if !feuer { return; }
                let Some((vx, vy, _)) = self.k.bauten[self.w.dinge[ding].bau].kanone else { return };
                let f = &mut self.f[p];
                f.halt = None;
                f.stossen(vx, vy);
                f.zustand = if vy < 0.0 { Zustand::Springt } else { Zustand::Faellt };
                m.push("fire");
            }
            Some(Halt::Rohr { ding, ziel, rest }) => {
                f.zustand = Zustand::Rohr;
                if rest - dt > 1e-9 {
                    f.halt = Some(Halt::Rohr { ding, ziel, rest: rest - dt });
                    return;
                }
                f.halt = None;
                // Kommt sie nirgends heraus, steht sie wieder vor der Roehre. Sichtbar
                // ist sie gleich; was sie tut, rechnet der naechste Schritt.
                self.durchs_tor(p, ding, ziel);
                self.f[p].zustand = Zustand::Steht;
            }
            None => {}
        }
    }
}
