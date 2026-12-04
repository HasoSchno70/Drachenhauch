//! Gegner in Phasen, ihre Faecher aus Schuessen und wen sie rufen.

use crate::figur::Figur;
use crate::spiel::Spiel;
use crate::welt::{Ding, Sorte};

/// Kosinus und Sinus von 10 Grad, als Zahlen, damit es ueberall bitgleich ist.
const ZEHN: (f64, f64) = (0.984807753012208, 0.17364817766693033);

/// Um `n` mal zehn Grad gedreht.
fn gedreht(mut v: (f64, f64), n: i32) -> (f64, f64) {
    let (c, s) = (ZEHN.0, ZEHN.1 * n.signum() as f64);
    for _ in 0..n.abs() { v = (v.0 * c - v.1 * s, v.0 * s + v.1 * c); }
    v
}

/// So viele Schritte (eine Sekunde) trifft ihn nichts, wenn eine Phase anfaengt.
const GEFEIT: u64 = 120;

impl Ding {
    /// Was es im Level ist, auch wenn es gerade in einer spaeteren Phase steckt.
    pub fn eigentlich(&self) -> usize { self.urform.map_or(self.bau, |u| u.0) }

    /// Seine Groesse als das, was es im Level ist.
    pub fn urmass(&self) -> (i32, i32) { self.urform.map_or((self.w, self.h), |u| (u.1, u.2)) }
}

impl Spiel {
    /// Hat er so wenig Leben, dass die naechste Phase anfaengt? Ist die groesser und
    /// es ist zu eng, wartet sie.
    pub fn phase(&mut self, i: usize) {
        let d = &self.w.dinge[i];
        let (Some((bau, ab)), Some(l)) = (self.k.bauten[d.bau].phase, &d.leib) else { return };
        let b = &self.k.bauten[bau];
        let (w, h) = b.gross;
        if l.leben > ab || (!b.fliegt && self.w.fest(l.mitte() - w / 2, l.fuss() - h, w, h)) { return; }
        let ur = d.urform.or(Some((d.bau, d.w, d.h)));
        self.wandeln(i, bau, (w, h));
        let bis = self.w.zeit + GEFEIT;
        let d = &mut self.w.dinge[i];
        (d.urform, d.gefeit) = (ur, bis);
        self.melden_ding("phase", i);
    }

    /// Wieder das, was er im Level ist.
    pub fn urform(&mut self, i: usize) {
        if let Some((bau, w, h)) = self.w.dinge[i].urform.take() { self.wandeln(i, bau, (w, h)); }
    }

    /// Ein Gegner wird zu einem anderen. Seine Fuesse bleiben, wo sie sind, und sein
    /// Platz im Level auch.
    fn wandeln(&mut self, i: usize, bau: usize, (w, h): (i32, i32)) {
        let b = &self.k.bauten[bau];
        let d = &mut self.w.dinge[i];
        (d.x0, d.y0) = (d.x0 + d.w / 2 - w / 2, d.y0 + d.h - h);
        (d.bau, d.w, d.h, d.fahrt) = (bau, w, h, b.fahrt.clone());
        (d.uhr, d.lade, d.ruf, d.gefeit, d.panzer, d.haftet) = (0, 0, 0, 0, None, (0, 0));
        // Ein Flieger sucht seine Bahn, ein Kriecher faellt erst auf den Boden.
        d.an = b.fliegt || b.kriecht;
        if let Some(l) = &mut d.leib {
            l.werden(b.k.clone(), (w, h));
            (d.x, d.y) = (l.x, l.y);
        }
    }

    /// Schiesst, wenn es so weit ist; mehrere Schuesse sind ein Faecher.
    pub fn feuern(&mut self, i: usize, (x, y): (i32, i32), blick: i32) {
        let Some((s, alle, viele)) = self.k.bauten[self.w.dinge[i].bau].schiesst else { return };
        let d = &mut self.w.dinge[i];
        d.lade += 1;
        if d.lade < alle { return; }
        d.lade = 0;
        let (w, h) = self.k.bauten[s].gross;
        for n in 0..viele {
            let Some(j) = self.dazu(s, (x - w / 2, y - h / 2, w, h)) else { return };
            self.abfeuern(j, blick);
            let d = &mut self.w.dinge[j];
            d.v = gedreht(d.v, 2 * n - (viele - 1));
        }
    }

    /// Ruft einen anderen Gegner, solange es davon zu wenige gibt; der schaut nach `r`.
    pub fn rufen(&mut self, i: usize, l: (i32, i32), r: i32) {
        let Some((wen, alle, viele)) = self.k.bauten[self.w.dinge[i].bau].ruft else { return };
        let da = self.w.dinge.iter().filter(|d| d.da && d.gerufen && d.eigentlich() == wen).count();
        if da >= viele { return; }
        let d = &mut self.w.dinge[i];
        d.ruf += 1;
        if d.ruf < alle { return; }
        d.ruf = 0;
        let Ok(Some(j)) = self.hinzu(0, wen, l.0, l.1) else { return };
        let d = &mut self.w.dinge[j];
        d.gerufen = true;
        if let Some(f) = d.leib.as_mut().filter(|_| r != 0) { f.blick = r.signum(); }
        self.melden_ding("call", j);
    }

    /// Wen ein Gegner rief, der geht, wenn die Figur neu anfaengt.
    pub fn gerufene_weg(&mut self) {
        for i in 0..self.w.dinge.len() {
            if self.w.dinge[i].gerufen && self.w.dinge[i].sorte == Sorte::Gegner { self.entfernen(i); }
        }
    }
}

impl Figur {
    /// Ein anderer Koerper an derselben Stelle; Leben, Schwung und sichere Zeit bleiben.
    fn werden(&mut self, mut k: crate::figur::Werte, gross: (i32, i32)) {
        let (x, fuss) = (self.mitte(), self.fuss());
        k.health = self.k.health;
        (self.k, self.gross, self.w, self.h, self.rollt) = (k, gross, gross.0, gross.1, false);
        self.versetzen(x, fuss);
    }
}
