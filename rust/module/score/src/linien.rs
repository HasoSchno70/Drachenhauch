//! Schlagzeug auf weniger als fünf Linien (`lines=1`): die Instrumente eines
//! Systems verteilen sich auf seine Linien, in der Folge ihrer gewohnten Lagen.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::modell::{Kopf, Schluessel, Stueck};

impl Stueck {
    /// So viele Linien hat ein System (eine Tabulatur zählt ihre Saiten selbst).
    pub fn linien_von(&self, s: usize) -> usize {
        self.linien.get(&s).map(|&n| n as usize).filter(|_| self.schluessel.get(s) == Some(&Schluessel::Schlagzeug)).unwrap_or(5)
    }

    /// Das Stück mit den Schlaginstrumenten da, wo sie auf weniger Linien
    /// stehen (None: überall fünf). Die unterste Linie liegt auf `unten`, gezählt
    /// in halben Linienabständen ab E4; ohne Angabe liegen sie mittig.
    pub(crate) fn auf_linien(&self, unten: Option<i32>) -> Option<Stueck> {
        let hier: Vec<usize> = (0..self.systeme()).filter(|&s| self.linien_von(s) < 5).collect();
        if hier.is_empty() { return None; }
        let mut st = self.clone();
        for s in hier {
            let n = self.linien_von(s) as i32;
            // (General MIDI nennt von einem Paar das hohe zuerst)
            let mut da: BTreeSet<(i32, Reverse<u8>)> = BTreeSet::new();
            st.koepfe_in(s, &mut |k| da.extend(k.iter().filter(|k| k.ton.trommel > 0).map(|k| (k.ton.diatonisch(), Reverse(k.ton.trommel)))));
            // nebeneinander; wo es aufgeht, jedes auf seiner Linie (zwei auf einer: darüber und darunter)
            let k = da.len() as i32;
            let schritt = if k == 2 || k <= n { 2 } else { 1 };
            let erste = unten.map(|u| u + n - 1).unwrap_or(4) - schritt * (k - 1) / 2;
            let lage: BTreeMap<u8, i32> = da.iter().enumerate().map(|(i, t)| (t.1.0, erste + schritt * i as i32)).collect();
            // E4 ist die dritte Stufe der vierten Oktave
            st.koepfe_in(s, &mut |koepfe| {
                for t in koepfe.iter_mut().map(|k| &mut k.ton) {
                    if let Some(&p) = lage.get(&t.trommel) { (t.stufe, t.oktave) = ((p + 2).rem_euclid(7), 4 + (p + 2).div_euclid(7)); }
                }
                koepfe.sort_by_key(|k| k.ton.diatonisch());
            });
        }
        Some(st)
    }

    fn koepfe_in(&mut self, s: usize, f: &mut dyn FnMut(&mut Vec<Kopf>)) {
        for v in self.stimmen_von(s) {
            for e in self.stimmen.get_mut(v).into_iter().flatten() {
                f(&mut e.koepfe);
                for g in e.vorschlaege.iter_mut() { f(&mut g.koepfe); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{musicxml, satz};

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    fn p(t: &str) -> Vec<Vec<i32>> {
        let s = stueck(t);
        let s = s.auf_linien(None).unwrap_or(s);
        satz::teile(&s).iter().filter(|t| !t.pause()).map(|t| t.koepfe.iter().map(|k| k.p).collect()).collect()
    }

    #[test]
    fn instrumente_verteilen_sich() {
        assert_eq!(p("clef=percussion lines=1 x81/4 x81/2."), [[4], [4]]);
        // zwei auf einer Linie: darüber und darunter, das hohe Bongo oben
        assert_eq!(p("clef=percussion lines=1 x60/4 x61 <x60 x61>/2"), [vec![5], vec![3], vec![3, 5]]);
        assert_eq!(p("clef=percussion lines=3 th/4 tm tl tm"), [[6], [4], [2], [4]]);
        assert_eq!(p("clef=percussion lines=2 th/2 tl"), [[5], [3]]);
        assert_eq!(p("clef=percussion lines=1 th/4 tm tl r"), [[5], [4], [3]]);
        assert_eq!(p("clef=percussion th/4 tm tl r"), p("clef=percussion lines=5 th/4 tm tl r"));
        // Vorschläge gehen mit
        let s = stueck("clef=percussion lines=1 {grace x81/8} x81/1").auf_linien(None).unwrap();
        assert_eq!(s.stimmen[0][0].vorschlaege[0].koepfe[0].ton.diatonisch(), s.stimmen[0][0].koepfe[0].ton.diatonisch());
    }

    #[test]
    fn linien_im_satz() {
        let z = |t: &str| satz::setzen(&stueck(t), 200.0);
        let lang = |z: &satz::Satz| z.linien.iter().filter(|l| l[1] == l[3] && l[2] - l[0] > 8.0).count();
        for n in 1..=5 { assert_eq!(lang(&z(&format!("clef=percussion lines={} r/1 x81/1", n))), n); }
        // der Taktstrich ragt über die eine Linie hinaus, und nicht weiter
        let z = z("clef=percussion lines=1 x81/1 x81/1");
        let strich = z.linien.iter().find(|l| l[0] == l[2] && l[0] > 12.0).unwrap();
        assert_eq!(strich[3] - strich[1], 2.0);
    }

    #[test]
    fn linien_gehen_hin_und_zurueck() {
        let s = stueck("part=\"Triangle\" clef=percussion lines=1 x81/4 x81/2. staff=2 part=\"Toms\" clef=percussion lines=3 th/2 tl");
        assert!(s.text().contains("lines=1") && s.text().contains("lines=3"), "{}", s.text());
        assert_eq!(s.text(), stueck(&s.text()).text());
        let x = musicxml::schreiben(&s);
        assert!(x.contains("<staff-lines>1</staff-lines>") && x.contains("<staff-lines>3</staff-lines>"));
        // das eine Instrument steht auf der einen Linie: E4
        assert!(x.contains("<display-step>E</display-step>\n          <display-octave>4</display-octave>"));
        assert_eq!(musicxml::alle_lesen(&x).unwrap().text(), s.text());
        let eins = musicxml::lesen(&x, 1).unwrap();
        assert!(eins.text().contains("lines=3"), "{}", eins.text());
        for (t, f) in [("clef=percussion lines=6", "erwartet 1 bis 5"), ("lines=1 c4/4", "clef=percussion")] {
            assert!(Stueck::neu().lesen(t).unwrap_err().contains(f), "{}", t);
        }
    }
}
