//! Was ein Gegenstand der Figur gibt: Leben, Schutz und Werte, fuer immer oder
//! auf Zeit. Werte gelten fuer alle Spieler, wie die Zaehler auch.

use crate::figur::{Melder, Werte};
use crate::spiel::Spiel;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dauer { Immer, Schritte(u32), BisTreffer }

/// Eine Zeile `boost`.
#[derive(Clone, Debug, PartialEq)]
pub struct Kraft {
    pub name: String,
    pub wert: f64,
    /// `+20` kommt dazu, `20` ersetzt.
    pub dazu: bool,
    pub dauer: Dauer,
}

/// Ein Wert, der gerade anders ist, aber nicht fuer immer.
#[derive(Clone, Debug)]
pub struct Wirkt {
    name: String,
    /// Bis zu diesem Schritt des Levels, `None` = bis zum naechsten Treffer.
    bis: Option<u64>,
    /// Was danach wieder gilt, je Spieler.
    sonst: Vec<f64>,
}

/// Hoechstens und mindestens, was der Wert darf.
pub fn stellen(k: &mut Werte, name: &str, x: f64) {
    if let Some(Err((a, b))) = k.setzen(name, x) { k.setzen(name, x.clamp(a, b)); }
}

impl Spiel {
    pub fn staerken(&mut self, k: &Kraft) {
        let neu = |alt: f64| if k.dazu { alt + k.wert } else { k.wert };
        let i = self.kraefte.iter().position(|w| w.name == k.name);
        // Zweimal dasselbe auf Zeit zaehlt nicht doppelt, es dauert nur laenger.
        let sonst: Vec<f64> = match i {
            Some(i) => self.kraefte.remove(i).sonst,
            None => self.f.iter().map(|f| f.k.lesen(&k.name).unwrap_or(0.0)).collect(),
        };
        for (f, &alt) in self.f.iter_mut().zip(&sonst) {
            let vorher = f.k.health;
            stellen(&mut f.k, &k.name, neu(alt));
            // Wer mehr Leben haben kann, hat sie auch gleich.
            if !f.tot() { f.leben = (f.leben + (f.k.health - vorher).max(0.0) as i64).min(f.k.health as i64); }
        }
        let bis = match k.dauer {
            Dauer::Immer => return,
            Dauer::Schritte(n) => Some(self.w.zeit + n as u64),
            Dauer::BisTreffer => None,
        };
        self.kraefte.push(Wirkt { name: k.name.clone(), bis, sonst });
    }

    /// Den Wert wieder stellen, wie er vorher war.
    fn abklingen(&mut self, i: usize) {
        let w = self.kraefte.remove(i);
        for (p, f) in self.f.iter_mut().enumerate() {
            // Wer spaeter dazukam, konnte, was der erste konnte.
            stellen(&mut f.k, &w.name, *w.sonst.get(p).unwrap_or(&w.sonst[0]));
            f.leben = f.leben.min(f.k.health as i64);
        }
    }

    pub fn kraefte_aus(&mut self) { while !self.kraefte.is_empty() { self.abklingen(0); } }

    pub fn kraefte_pruefen(&mut self) {
        while let Some(i) = self.kraefte.iter().position(|w| w.bis.is_some_and(|b| b <= self.w.zeit)) {
            self.abklingen(i);
            self.melden_figur(0, vec!["fade"]);
        }
    }

    /// So viele Schritte wirkt es noch, -1 = bis zum naechsten Treffer.
    pub fn kraft_noch(&self, name: &str) -> i64 {
        self.kraefte.iter().find(|w| w.name == name).map_or(0, |w| w.bis.map_or(-1, |b| (b - self.w.zeit) as i64))
    }

    /// Ein Treffer fuer Spieler `p`. Was bis dahin wirkte, faengt ihn ab.
    pub fn treffer(&mut self, p: usize, n: i64, weg: i32, m: Melder) -> bool {
        // Ein Reittier faengt jeden Treffer ab und laeuft davon.
        if !self.f[p].tot() && self.f[p].ritt.is_some() {
            let f = &mut self.f[p];
            let leben = f.leben;
            f.leben = leben.saturating_add(n.max(0));
            let ja = f.verletzen(n, weg, m);
            f.leben = leben;
            if ja { self.absteigen(p, true); }
            return ja;
        }
        let f = &mut self.f[p];
        let schild = !f.tot() && self.kraefte.iter().any(|w| w.bis.is_none());
        // Wer gesammelt hat, verliert das statt Leben.
        let muenzen = !schild && self.zu_verlieren() > 0;
        let f = &mut self.f[p];
        let leben = f.leben;
        if schild || muenzen { f.leben = leben.saturating_add(n.max(0)); }
        let ja = f.verletzen(n, weg, m);
        if !schild && !muenzen { return ja; }
        f.leben = leben;
        if !ja { return false; }
        if muenzen {
            self.verstreuen(p);
            m.push("scatter");
            return true;
        }
        while let Some(i) = self.kraefte.iter().position(|w| w.bis.is_none()) { self.abklingen(i); }
        m.push("fade");
        true
    }

    /// Der Wert, wie er ohne das gilt, was nur auf Zeit wirkt.
    pub fn grundwert(&self, p: usize, name: &str) -> Option<f64> {
        let w = self.kraefte.iter().find(|w| w.name == name);
        w.map(|w| *w.sonst.get(p).unwrap_or(&w.sonst[0])).or(self.f[p].k.lesen(name))
    }

    /// HOP_SET gilt sofort und auch danach.
    pub fn grundwert_setzen(&mut self, p: usize, name: &str, x: f64) {
        if let Some(w) = self.kraefte.iter_mut().find(|w| w.name == name) {
            while w.sonst.len() <= p { w.sonst.push(w.sonst[0]); }
            w.sonst[p] = x;
        }
    }
}
