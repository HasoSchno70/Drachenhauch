//! Kisten aufheben, tragen und werfen. Eine getragene Kiste ist nicht `da`:
//! sie haelt niemanden auf, dafuer ist die Figur so viel groesser.

use crate::figur::naeher;
use crate::leben::FALL;
use crate::spiel::Spiel;
use crate::welt::DT;

type Rechteck = (i32, i32, i32, i32);

/// So weit reichen ihre Arme.
const NAH: i32 = 4;
/// Was eine Kiste auf Eis bremst, waere es ganz stumpf (Pixel je Sekunde im
/// Quadrat), und so schnell wird sie dort bergab.
const REIBUNG: f64 = 200.0;
const BERGAB: f64 = 225.0;

impl Spiel {
    /// Hebt die Kiste vor Spieler `p` ueber den Kopf, sonst die unter ihm.
    pub fn heben(&mut self, p: usize) -> Option<usize> {
        let f = &self.f[p];
        if !f.kann_heben() { return None; }
        let in_reichweite = |(x, y, w, h): Rechteck| self.w.kisten.iter().copied()
            .filter(|&j| { let d = &self.w.dinge[j]; d.da && !self.k.bauten[d.bau].schwer && d.trifft(x, y, w, h) })
            .min_by_key(|&j| self.w.dinge[j].y);
        let vorn = if f.blick > 0 { f.x + f.w } else { f.x - NAH };
        let i = in_reichweite((vorn, f.y, NAH, f.h)).or_else(|| in_reichweite((f.x, f.fuss(), f.w, 1)))?;
        let d = &mut self.w.dinge[i];
        d.da = false;
        let hoch = d.h;
        let passt = self.f[p].aufladen(&self.w, (i, hoch));
        let d = &mut self.w.dinge[i];
        (d.da, d.getragen) = (!passt, passt);
        passt.then_some(i)
    }

    /// Wirft, was Spieler `p` traegt, nach vorn. `false`, wenn dort kein Platz ist.
    pub fn werfen(&mut self, p: usize, vx: f64, vy: f64) -> bool {
        let f = &self.f[p];
        let Some((i, h)) = f.last else { return false };
        let (blick, w) = (f.blick, self.w.dinge[i].w);
        let r = (if blick > 0 { f.x + f.w } else { f.x - w }, f.y, w, h);
        if vx > 0.0 { self.anprall(r, blick); }
        if self.w.fest(r.0, r.1, w, h) || self.jemand_in(r, None) { return false; }
        self.f[p].abladen();
        let d = &mut self.w.dinge[i];
        (d.x, d.y, d.da, d.getragen) = (r.0, r.1, true, false);
        (d.v, d.r) = ((vx * blick as f64, vy), (0.0, 0.0));
        true
    }

    /// Wen eine geworfene Kiste trifft; liefert, ob da jemand war.
    fn anprall(&mut self, (x, y, w, h): Rechteck, richtung: i32) -> bool {
        let wer: Vec<usize> = self.w.wesen.iter().copied().filter(|&j| { let d = &self.w.dinge[j]; d.da && d.trifft(x, y, w, h) }).collect();
        for &j in &wer { self.treffen(j, 1, richtung, Some("hit")); }
        !wer.is_empty()
    }

    /// Liegt die Kiste auf Eis?
    pub fn auf_eis(&self, i: usize) -> bool {
        let d = &self.w.dinge[i];
        self.liegt(i) && self.w.halt_unter(d.x, d.w, d.y + d.h).1 < 0.5
    }

    /// Eine Kiste am Boden haelt sofort an, ausser auf Eis. Dort zieht es sie
    /// auch bergab.
    pub fn kiste_gleitet(&mut self, i: usize) {
        if !self.auf_eis(i) {
            let d = &mut self.w.dinge[i];
            (d.v.0, d.r.0) = (0.0, 0.0);
            return;
        }
        let d = &self.w.dinge[i];
        let (art, halt) = self.w.halt_unter(d.x, d.w, d.y + d.h);
        let zug = FALL.0 * art.hang() * (1.0 - halt);
        let hin = zug.signum();
        self.w.ohne = [Some(i), None];
        let zieht = zug != 0.0 && d.v.0 * hin < BERGAB && !self.w.fest(d.x + hin as i32, d.y, d.w, d.h);
        self.w.ohne = [None; 2];
        let d = &mut self.w.dinge[i];
        if zieht { d.v.0 = hin * (d.v.0 * hin + zug.abs() * DT).min(BERGAB); }
        d.v.0 = naeher(d.v.0, 0.0, REIBUNG * halt * DT);
    }

    /// Eine Kiste in Fahrt, ein Schritt zur Seite. Mit `kleben` bleibt sie bergab
    /// am Boden, statt jeden Pixel neu zu fallen.
    pub fn kiste_fliegt(&mut self, i: usize, kleben: bool) {
        let d = &mut self.w.dinge[i];
        let weg = d.r.0 + d.v.0 * DT;
        d.r.0 = weg - weg.round();
        let s = weg.signum() as i32;
        for _ in 0..weg.round().abs() as i32 {
            let d = &self.w.dinge[i];
            let r = (d.x + s, d.y, d.w, d.h);
            self.w.ohne = [Some(i), None];
            let wand = self.w.fest(r.0, r.1, r.2, r.3);
            self.w.ohne = [None; 2];
            if wand { self.hauen(r); }
            if self.anprall(r, s) || wand || self.jemand_in(r, Some(i)) {
                let d = &mut self.w.dinge[i];
                (d.v.0, d.r.0) = (0.0, 0.0);
                return;
            }
            self.schieben(i, s, 0, &mut vec![]);
            let d = &self.w.dinge[i];
            let (x, w, fuss) = (d.x, d.w, d.y + d.h + 1);
            if kleben && !self.liegt(i) && (self.w.fest(x, fuss, w, 1) || self.w.steg_auf(x, w, fuss)) { self.schieben(i, 0, 1, &mut vec![]); }
        }
    }

    /// Getragenes geht mit; was keiner mehr traegt, kommt an seinen Platz zurueck.
    pub fn lasten(&mut self) {
        for n in 0..self.w.kisten.len() {
            let i = self.w.kisten[n];
            if !self.w.dinge[i].getragen { continue; }
            let wer = self.f.iter().find(|f| f.last.is_some_and(|l| l.0 == i));
            let d = &mut self.w.dinge[i];
            match wer {
                Some(f) => {
                    (d.x, d.y) = (f.mitte() - d.w / 2, f.y);
                    d.neu = (f.neu.0, f.neu.1 - (f.h - d.h) as f64);
                }
                None => (d.getragen, d.an, d.weg) = (false, true, self.w.zeit),
            }
        }
    }
}
