//! Reittiere: ein Gegenstand mit `ride` wird nicht aufgesammelt, er traegt
//! die Figur. Solange sie reitet, gelten seine `boost`-Zeilen fuer sie (fuer
//! sie allein, nicht fuer alle Spieler), sie ist um ihn groesser, und einen
//! Treffer faengt er ab: Er laeuft davon und kommt mit `back` wieder.

use crate::figur::Ritt;
use crate::kraft::stellen;
use crate::spiel::Spiel;

impl Spiel {
    /// Spieler `p` steigt auf das Reittier `i`, wenn ueber ihm Platz ist.
    pub fn aufsteigen(&mut self, p: usize, i: usize) -> bool {
        let f = &self.f[p];
        if f.tot() || f.beladen() || f.klettert || f.seil.is_some() || f.griff.is_some() || f.bahn.is_some() || f.halt.is_some() { return false; }
        let d = &self.w.dinge[i];
        let (b, h) = (f.w.max(d.w), f.h + d.h);
        let r = (d.x + d.w / 2 - b / 2, d.y + d.h - h, b, h);
        if self.w.fest(r.0, r.1, b, h) { return false; }
        let kraefte = &self.k.bauten[d.bau].kraefte;
        let sonst = kraefte.iter().filter_map(|k| Some((k.name.clone(), f.k.lesen(&k.name)?))).collect();
        let ritt = Ritt { ding: i, h: d.h, w: f.w, sonst };
        let f = &mut self.f[p];
        for k in kraefte {
            let x = if k.dazu { f.k.lesen(&k.name).unwrap_or(0.0) + k.wert } else { k.wert };
            stellen(&mut f.k, &k.name, x);
        }
        (f.x, f.y, f.w, f.h) = r;
        f.ritt = Some(ritt);
        let d = &mut self.w.dinge[i];
        (d.da, d.getragen) = (false, true);
        self.melden_von("mount", i, p as i64);
        true
    }

    /// Spieler `p` steigt ab. Mit `flieht` laeuft das Tier davon, sonst bleibt
    /// es stehen, wo es war.
    pub fn absteigen(&mut self, p: usize, flieht: bool) -> bool {
        let Some(i) = self.f[p].absitzen() else { return false };
        let (mitte, fuss) = (self.f[p].mitte(), self.f[p].fuss());
        if flieht {
            self.davonlaufen(i);
        } else {
            let d = &mut self.w.dinge[i];
            // Ihr Bit in `drin` steht noch vom Aufsteigen: wieder auf erst, wenn
            // sie es einmal losgelassen hat.
            (d.x, d.y, d.da, d.getragen, d.v) = (mitte - d.w / 2, fuss - d.h, true, false, (0.0, 0.0));
            self.ding_lage(i);
        }
        self.melden_von("dismount", i, p as i64);
        true
    }

    fn davonlaufen(&mut self, i: usize) {
        let d = &mut self.w.dinge[i];
        (d.da, d.getragen, d.weg, d.v) = (false, false, self.w.zeit, (0.0, 0.0));
    }

    /// Jeden Schritt: das Reittier geht unter der Figur mit und schaut, wohin
    /// sie schaut. Wer ohne das Spiel abstieg, dessen Tier laeuft davon.
    pub fn reittiere(&mut self) {
        for p in 0..self.f.len() {
            if let Some(i) = self.f[p].abgesessen.take() {
                self.davonlaufen(i);
                self.melden_von("dismount", i, p as i64);
            }
            let f = &self.f[p];
            let Some(r) = &f.ritt else { continue };
            let (mitte, fuss, blick, neu, i, h) = (f.mitte(), f.fuss(), f.blick, f.neu, r.ding, r.h);
            let d = &mut self.w.dinge[i];
            (d.x, d.y) = (mitte - d.w / 2, fuss - d.h);
            d.neu = (neu.0, neu.1 + h as f64);
            d.v.0 = blick as f64;
        }
    }
}
