//! Muenzen verlieren: Mit `scatter` kostet ein Treffer nicht Leben, sondern
//! alles, was die Figur von einem Zaehler gesammelt hat. Ein Teil davon fliegt
//! als Gegenstaende umher, springt auf und verschwindet nach ein paar Sekunden.
//! Die Richtungen stehen in einer Tafel: kein Sinus, ueberall dasselbe.

use crate::spiel::Spiel;
use crate::welt::DT;

/// So viele Schritte (gut vier Sekunden) bleibt ein verstreuter Gegenstand.
pub const LEBEN: u32 = 512;
/// So lange (drei Viertel Sekunden) nimmt ihn keiner auf.
pub const SPERRE: u32 = 90;
/// So schnell fliegen die ersten sechzehn los, in Kacheln je Sekunde; die
/// naechsten sechzehn halb so schnell.
const TEMPO: f64 = 15.0;
/// Schwere und hoechstes Fallen, in Kacheln je Sekunde.
const SCHWERE: f64 = 24.0;
const FALL: f64 = 20.0;
/// So viel Tempo behaelt er, wenn er vom Boden abprallt, und so viel
/// waagerecht bei jeder Beruehrung des Bodens.
const PRALL: f64 = 0.75;
const REIBUNG: f64 = 0.8;
/// Sinus und Kosinus von 11,25 + 22,5 * j Grad, gemessen von oben.
const RICHTUNG: [(f64, f64); 8] = [
    (0.19509032201612825, 0.9807852804032304),
    (0.5555702330196022, 0.8314696123025452),
    (0.8314696123025452, 0.5555702330196022),
    (0.9807852804032304, 0.19509032201612825),
    (0.9807852804032304, -0.19509032201612825),
    (0.8314696123025452, -0.5555702330196022),
    (0.5555702330196022, -0.8314696123025452),
    (0.19509032201612825, -0.9807852804032304),
];

impl Spiel {
    /// Wie viel die Figur bei einem Treffer verloere; 0 = er kostet Leben.
    pub fn zu_verlieren(&self) -> i64 {
        let Some((bau, _)) = self.k.streut else { return 0 };
        let Some((name, _)) = &self.k.bauten[bau].gibt else { return 0 };
        self.zaehler.get(&name.to_lowercase()).copied().unwrap_or(0).max(0)
    }

    /// Der Zaehler ist leer, und was er war, fliegt aus der Mitte von Spieler `p`.
    pub fn verstreuen(&mut self, p: usize) {
        let Some((bau, max)) = self.k.streut else { return };
        let Some((name, je)) = self.k.bauten[bau].gibt.clone() else { return };
        let Some(z) = self.zaehler.get_mut(&name.to_lowercase()) else { return };
        let hatte = std::mem::take(z).max(0);
        let je = je.max(1);
        let n = ((hatte + je - 1) / je).min(max as i64) as usize;
        let f = &self.f[p];
        let (w, h) = self.k.bauten[bau].gross;
        let r = (f.mitte() - w / 2, f.y + f.h / 2 - h / 2, w, h);
        let t = self.w.t as f64;
        for k in 0..n {
            let Some(i) = self.dazu(bau, r) else { break };
            let (sx, cy) = RICHTUNG[(k / 2) % 8];
            let seite = if k % 2 == 0 { -1.0 } else { 1.0 };
            let tempo = TEMPO * t * 0.5f64.powi((k / 16) as i32);
            let d = &mut self.w.dinge[i];
            (d.v, d.streut) = ((seite * sx * tempo, -cy * tempo), LEBEN);
        }
    }

    /// Ein Schritt fuer einen verstreuten Gegenstand: fallen, abprallen, vergehen.
    pub fn verstreut(&mut self, i: usize) {
        let t = self.w.t as f64;
        let d = &mut self.w.dinge[i];
        d.streut -= 1;
        if d.streut == 0 { self.entfernen(i); return; }
        d.v.1 = (d.v.1 + SCHWERE * t * DT).min(FALL * t);
        for achse in [0, 1] {
            let d = &self.w.dinge[i];
            let weg = if achse == 0 { d.r.0 + d.v.0 * DT } else { d.r.1 + d.v.1 * DT };
            let n = weg.round() as i32;
            let s = n.signum();
            let mut stoss = false;
            for _ in 0..n.abs() {
                let d = &self.w.dinge[i];
                let (x, y) = if achse == 0 { (d.x + s, d.y) } else { (d.x, d.y + s) };
                if self.w.fest(x, y, d.w, d.h) || (achse == 1 && s > 0 && self.w.steg_auf(d.x, d.w, d.y + d.h)) {
                    stoss = true;
                    break;
                }
                let d = &mut self.w.dinge[i];
                (d.x, d.y) = (x, y);
            }
            let d = &mut self.w.dinge[i];
            match (achse, stoss) {
                (0, true) => (d.v.0, d.r.0) = (-d.v.0, 0.0),
                (0, false) => d.r.0 = weg - n as f64,
                (_, true) if s > 0 => (d.v, d.r.1) = ((d.v.0 * REIBUNG, -d.v.1 * PRALL), 0.0),
                (_, true) => (d.v.1, d.r.1) = (-d.v.1, 0.0),
                _ => d.r.1 = weg - n as f64,
            }
        }
        if self.w.dinge[i].y > self.w.hoehe * self.w.t { self.entfernen(i); }
    }
}
