//! Wohin ein Klick im Satz zeigt: System, Schlag und Ton -- damit eine Note
//! mit der Maus gesetzt werden kann.

use crate::modell::{stelle, tonart_alter, Schluessel, Stueck, Ton, Zeigen, PPQ};
use crate::satz::Satz;
use crate::trommel;

/// So weit über und unter einem System gilt ein Klick noch ihm.
const RAND: f64 = 6.0;

/// Ein Ort im Satz: System, Schlag (Ticks), Ton, und wo sein Kopf läge (links,
/// Mitte).
#[derive(Debug, PartialEq)]
pub struct Ort { pub system: usize, pub pos: i64, pub ton: Ton, pub x: f64, pub y: f64 }

impl Stueck {
    /// Was bei (x, y) liegt, der Schlag auf dem Raster seines Takts (in
    /// Vierteln) oder wo schon etwas beginnt, je nachdem, was näher ist.
    pub fn ort(&self, satz: &Satz, x: f64, y: f64, raster: f64) -> Option<Ort> {
        let abstand = |s: &[f64; 4]| (s[2] - y).max(y - s[2] - s[3]);
        let sys = satz.systeme.iter().filter(|s| abstand(s) <= RAND).min_by(|a, b| abstand(a).total_cmp(&abstand(b)))?;
        let s = sys[1] as usize;
        let (mut best, mut naechster) = (None, f64::MAX);
        let mitte = sys[2] + sys[3] / 2.0;
        for c in satz.spalten.iter().filter(|c| c[4] <= mitte && mitte <= c[5]) {
            let (von, bis) = (stelle(c[0]), stelle(c[1]));
            let takt = self.takt_an(von).start;
            let r = ((raster * PPQ as f64).round() as i64).max(1);
            let erste = takt + ((von - takt) / r + 1) * r;
            for p in std::iter::once(von).chain((erste..bis).step_by(r as usize)) {
                let px = c[2] + (p - von) as f64 / (bis - von).max(1) as f64 * (c[3] - c[2]);
                let d = (px + 0.6 - x).abs();
                if d < naechster { (best, naechster) = (Some((p, px)), d); }
            }
        }
        let (pos, px) = best?;
        let k = self.schluessel_an(s, pos);
        if k == Schluessel::Tab {
            // die leere Saite, auf die der Klick fällt
            let st = self.stimmung(s);
            let i = ((y - sys[2]) / crate::tab::ABSTAND).round().clamp(0.0, (st.len() - 1) as f64);
            let ton = self.schreibweise_in(st[st.len() - 1 - i as usize], self.tonart_in(s, pos));
            return Some(Ort { system: s, pos, ton, x: px, y: sys[2] + i * crate::tab::ABSTAND });
        }
        let p = ((4.0 - (y - sys[2])) * 2.0).round() as i32;
        let d = p + k.unten() + 7 * self.oktave_an(s, pos);
        let (stufe, oktave) = (d.rem_euclid(7), d.div_euclid(7));
        let ton = if k == Schluessel::Schlagzeug { trommel::ton(trommel::an_der_lage(stufe, oktave, trommel::Form::Normal)) } else {
            Ton { stufe, alter: tonart_alter(self.tonart_in(s, pos), stufe), oktave, zeigen: Zeigen::Regel, trommel: 0, hoeher: false }
        };
        Some(Ort { system: s, pos, ton, x: px, y: sys[2] + 4.0 - p as f64 / 2.0 })
    }
}

impl Satz {
    /// Wo ein geschriebener Schlag im System `s` liegt: x, oberste Linie,
    /// Breite bis zum nächsten, Höhe. Am Schluss die Stelle dahinter.
    pub fn schlag_rechteck(&self, beat: f64, s: usize) -> Option<[f64; 4]> {
        let c = self.spalten.iter().find(|c| beat < c[1]).or(self.spalten.last())?;
        let sys = self.systeme.iter().find(|y| y[1] as usize == s && c[4] <= y[2] + y[3] / 2.0 && y[2] + y[3] / 2.0 <= c[5])?;
        let anteil = ((beat - c[0]) / (c[1] - c[0])).clamp(0.0, 1.0);
        let x = c[2] + anteil * (c[3] - c[2]);
        Some([x, sys[2], (c[3] - x).max(0.0), sys[3]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    #[test]
    fn jede_note_liegt_wo_sie_steht() {
        let t = "key=G c5/4 f# a4 g | {3 c5/8 d e } f#/4 g/2 | 8va c7/1 loco | clef=bass e3/4 g b d4 |
            staff=2 clef=alto c4/4 d e f# | R | R | g4/1 | staff=3 clef=percussion bd/4 sn bd sn | R | R | R |";
        let st = stueck(t);
        for breite in [300.0, 30.0] {
            let satz = crate::satz::setzen(&st, breite);
            let mut p = [0i64; 12];
            let mut nr = 0;
            for (v, e) in st.stimmen.iter().enumerate().flat_map(|(v, s)| s.iter().map(move |e| (v, e))) {
                if let [k] = e.koepfe.as_slice() {
                    let r = satz.rechteck(nr).unwrap();
                    let (x, y) = ((r[0] + r[0] + r[2]) / 2.0, r[1] + r[3] / 2.0);
                    let o = st.ort(&satz, x, y, 1.0).unwrap();
                    assert_eq!((o.system, o.pos, o.ton.midi()), (v / 4, p[v], k.ton.midi()), "{} {:?}", breite, o);
                    assert!((o.y - y).abs() < 0.3 && (o.x - r[0]).abs() < 0.6, "{:?} {:?}", o, r);
                }
                p[v] += e.dauer;
                nr += 1;
            }
        }
    }

    #[test]
    fn ein_schlag_hat_seine_stelle() {
        let st = stueck("time=2/4 c5/2 | e/4 f | g/2 | staff=2 c4/2 | d/2 | e/2 |");
        for breite in [60.0, 20.0] {
            let satz = crate::satz::setzen(&st, breite);
            let r = |b: f64, s: usize| satz.schlag_rechteck(b, s).unwrap();
            // die Note auf Schlag 3 steht dort, im System darunter in der Mitte ihrer Halben
            let n = satz.rechteck(2).unwrap();
            assert!((r(3.0, 0)[0] - n[0]).abs() < 0.6, "{:?} {:?}", r(3.0, 0), n);
            assert_eq!(r(3.0, 0)[0], r(3.0, 1)[0]);
            assert!(r(3.0, 1)[1] > r(3.0, 0)[1] + 4.0 && r(3.0, 0)[3] == 4.0);
            assert!((r(0.0, 0)[0] + r(0.0, 0)[2] - r(1.0, 0)[0] - r(1.0, 0)[2]).abs() < 1e-9);
            // dahinter die Stelle nach dem letzten Takt, ohne Breite
            assert!(r(6.0, 0)[0] > r(5.0, 0)[0] && r(6.0, 0)[2] == 0.0);
            assert_eq!(satz.schlag_rechteck(0.0, 2), None);
        }
    }

    #[test]
    fn dazwischen_und_daneben() {
        let st = stueck("time=2/4 c5/2 | e/4 f |");
        let satz = crate::satz::setzen(&st, 60.0);
        let x = |b: f64| satz.cursor(b)[0] + 0.6;
        let y0 = satz.systeme[0][2];
        let bei = |b: f64, r: f64| st.ort(&satz, x(b), y0 + 2.0, r).unwrap().pos as f64 / PPQ as f64;
        assert_eq!([bei(1.1, 1.0), bei(0.6, 2.0), bei(0.45, 0.5), bei(2.6, 0.5)], [1.0, 0.0, 0.5, 2.5]);
        assert_eq!(st.ort(&satz, x(0.0), y0 + 2.0, 1.0).unwrap().ton.text(), "b4");
        // vier Linienabstände über dem System: Hilfslinien; weiter weg nichts
        assert_eq!(st.ort(&satz, x(0.0), y0 - 4.0, 1.0).unwrap().ton.text(), "g6");
        assert_eq!(st.ort(&satz, x(0.0), y0 - 7.0, 1.0), None);
        // in einer Tabulatur die leere Saite
        let st = stueck("e4/1 | staff=2 clef=tab");
        let satz = crate::satz::setzen(&st, 60.0);
        let y = satz.systeme[1][2];
        assert_eq!(st.ort(&satz, 10.0, y, 1.0).unwrap().ton.text(), "e4");
        assert_eq!(st.ort(&satz, 10.0, y + crate::tab::ABSTAND * 5.2, 1.0).unwrap().ton.text(), "e2");
    }
}
