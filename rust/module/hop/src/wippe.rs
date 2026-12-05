//! Wippen: ein Brett (`tilt`), das zur schwereren Seite kippt, bis es
//! aufsetzt, und ohne Last wieder gerade wird. Wer darauf steht, geht mit
//! hinauf und hinunter. Schraeg ist es Spalte fuer Spalte (`Ding::oben_bei`),
//! so geht die Figur darauf wie auf einer Schraege aus Kacheln.

use crate::figur::Figur;
use crate::spiel::{geht_er, Spiel};

/// Wer auf der Wippe steht: Spieler, Gegner (Ding) oder Kiste (Ding).
#[derive(Clone, Copy)]
enum Last { Figur(usize), Wesen(usize), Kiste(usize) }

/// Ab so viel Pixel Hebel (Summe der Abstaende zur Mitte) kippt sie.
const SPIEL: f64 = 2.0;

fn steht_auf(s: &Spiel, i: usize, f: &Figur) -> bool {
    !f.tot() && f.boden && f.vy >= 0.0 && s.w.dinge[i].traegt(f.x, f.w, f.fuss())
}

impl Spiel {
    pub fn wippen(&mut self) {
        for n in 0..self.w.platten.len() {
            let i = self.w.platten[n];
            let d = &self.w.dinge[i];
            let Some((weit, dauer)) = self.k.bauten[d.bau].kippt else { continue };
            if !d.da || d.offen || d.rad.is_some() { continue; }
            let lasten = self.auf_der_wippe(i);
            let mitte = d.x as f64 + d.w as f64 / 2.0;
            let hebel: f64 = lasten.iter().map(|&l| self.lage(l).0 as f64 + self.lage(l).2 as f64 / 2.0 - mitte).sum();
            let ziel = if hebel > SPIEL { weit } else if hebel < -SPIEL { -weit } else { 0.0 };
            let (alt, je) = (d.neigung, weit / dauer as f64);
            let neu = if ziel > alt { (alt + je).min(ziel) } else { (alt - je).max(ziel) };
            if neu != alt { self.kippen(i, alt, neu, &lasten); }
        }
    }

    fn auf_der_wippe(&self, i: usize) -> Vec<Last> {
        let d = &self.w.dinge[i];
        let mut v: Vec<Last> = (0..self.f.len()).filter(|&p| steht_auf(self, i, &self.f[p])).map(Last::Figur).collect();
        v.extend(self.w.wesen.iter().copied()
            .filter(|&j| geht_er(self, j) && self.w.dinge[j].leib.as_ref().is_some_and(|l| steht_auf(self, i, l)))
            .map(Last::Wesen));
        v.extend(self.w.kisten.iter().copied()
            .filter(|&j| { let k = &self.w.dinge[j]; j != i && k.da && d.traegt(k.x, k.w, k.y + k.h) })
            .map(Last::Kiste));
        v
    }

    /// Ecke und Groesse einer Last.
    fn lage(&self, l: Last) -> (i32, i32, i32, i32) {
        match l {
            Last::Figur(p) => { let f = &self.f[p]; (f.x, f.y, f.w, f.h) }
            Last::Wesen(j) => { let f = self.w.dinge[j].leib.as_deref().expect("Gegner mit Leib"); (f.x, f.y, f.w, f.h) }
            Last::Kiste(j) => { let k = &self.w.dinge[j]; (k.x, k.y, k.w, k.h) }
        }
    }

    /// Auf `neu` Grad kippen und die Lasten mitnehmen. Stiesse das Brett an eine
    /// Kachel oder eine Last an die Decke, bleibt es, wie es ist.
    fn kippen(&mut self, i: usize, alt: f64, neu: f64, lasten: &[Last]) {
        self.w.dinge[i].neigen(neu);
        let d = &self.w.dinge[i];
        let hakt = (d.x..d.x + d.w).any(|px| self.w.kacheln_fest(px, d.oben_bei(px), 1, d.h));
        let wege: Vec<i32> = lasten.iter().map(|&l| {
            let (x, y, w, h) = self.lage(l);
            let (lo, _) = d.oben_unten(x, w);
            lo - (y + h)
        }).collect();
        let mut frei = true;
        for (&l, &dy) in lasten.iter().zip(&wege) {
            let (x, y, w, h) = self.lage(l);
            // Eine Kiste ist selbst etwas Festes.
            self.w.ohne = [if let Last::Kiste(j) = l { Some(j) } else { None }, None];
            frei &= dy == 0 || !self.w.fest(x, y + dy, w, h);
            self.w.ohne = [None; 2];
        }
        if hakt || !frei {
            self.w.dinge[i].neigen(alt);
            return;
        }
        for (&l, &dy) in lasten.iter().zip(&wege) {
            match l {
                Last::Figur(p) => self.f[p].y += dy,
                Last::Wesen(j) => {
                    let d = &mut self.w.dinge[j];
                    if let Some(f) = d.leib.as_deref_mut() { f.y += dy; d.y = f.y; }
                }
                Last::Kiste(j) => self.w.dinge[j].y += dy,
            }
        }
    }
}
