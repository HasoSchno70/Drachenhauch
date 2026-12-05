//! Riesenraeder: Gondeln (Plattformen), die auf einem Kreis umlaufen und dabei
//! waagerecht bleiben. Wo eine steht, folgt allein aus der Zeit; gerechnet wird
//! mit Polynomen statt `sin`/`cos`, damit es auf jedem Rechner dasselbe ist.

use std::f64::consts::FRAC_PI_4;

/// Ein Rad, an dem eine Gondel haengt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rad {
    /// Die Nabe in Pixeln.
    pub mitte: (i32, i32),
    pub r: i32,
    /// Schritte je Umdrehung.
    pub dauer: u64,
    /// Wo die Gondel zur Zeit 0 steht, in Umdrehungen.
    pub versatz: f64,
    /// Gegen den Uhrzeigersinn.
    pub links: bool,
}

/// sin und cos fuer 0 bis pi/4, aus der Reihe: genauer als ein Pixel je Million.
fn achtel(a: f64) -> (f64, f64) {
    let q = a * a;
    let s = a * (1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0 * (1.0 - q / 72.0 * (1.0 - q / 110.0)))));
    let c = 1.0 - q / 2.0 * (1.0 - q / 12.0 * (1.0 - q / 30.0 * (1.0 - q / 56.0 * (1.0 - q / 90.0 * (1.0 - q / 132.0)))));
    (s, c)
}

/// cos und sin nach `teil` Umdrehungen (0 = rechts, 1/4 = unten).
pub fn kreis(teil: f64) -> (f64, f64) {
    let x = teil.rem_euclid(1.0) * 8.0;
    let o = (x.floor() as i32).clamp(0, 7);
    let f = x - o as f64;
    let (s, c) = if o % 2 == 0 { achtel(f * FRAC_PI_4) } else { let (s, c) = achtel((1.0 - f) * FRAC_PI_4); (c, s) };
    match o / 2 {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

impl Rad {
    /// Wo die Oberkante der Gondel mittig steht, nach `zeit` Schritten.
    pub fn stelle(&self, zeit: u64) -> (i32, i32) {
        let lauf = (zeit % self.dauer) as f64 / self.dauer as f64;
        let (c, s) = kreis(self.versatz + if self.links { -lauf } else { lauf });
        (self.mitte.0 + (self.r as f64 * c).round() as i32, self.mitte.1 + (self.r as f64 * s).round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn der_kreis_stimmt() {
        for n in 0..=4000 {
            let t = n as f64 / 4000.0 - 0.5;
            let (c, s) = kreis(t);
            let w = t * std::f64::consts::TAU;
            assert!((c - w.cos()).abs() < 1e-9 && (s - w.sin()).abs() < 1e-9, "{t}: {c} {s}");
        }
        assert_eq!(kreis(0.25), (0.0, 1.0));
    }
}
