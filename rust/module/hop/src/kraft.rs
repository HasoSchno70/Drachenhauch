//! Was ein Gegenstand der Figur gibt: Leben, Schutz und Werte, fuer immer oder
//! auf Zeit. Werte gelten fuer alle Spieler, wie die Zaehler auch.

use crate::figur::Werte;
use crate::spiel::Spiel;

/// Eine Zeile `boost`.
#[derive(Clone, Debug, PartialEq)]
pub struct Kraft {
    pub name: String,
    pub wert: f64,
    /// `+20` kommt dazu, `20` ersetzt.
    pub dazu: bool,
    /// So viele Schritte lang, sonst fuer immer.
    pub dauer: Option<u32>,
}

/// Ein Wert, der gerade auf Zeit anders ist.
#[derive(Clone, Debug)]
pub struct Wirkt {
    name: String,
    /// Bis zu diesem Schritt des Levels.
    bis: u64,
    /// Was danach wieder gilt, je Spieler.
    sonst: Vec<f64>,
}

/// Hoechstens und mindestens, was der Wert darf.
fn stellen(k: &mut Werte, name: &str, x: f64) {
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
        if let Some(n) = k.dauer { self.kraefte.push(Wirkt { name: k.name.clone(), bis: self.w.zeit + n as u64, sonst }); }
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
        while let Some(i) = self.kraefte.iter().position(|w| w.bis <= self.w.zeit) {
            self.abklingen(i);
            self.melden_figur(0, vec!["fade"]);
        }
    }

    /// So viele Schritte wirkt es noch.
    pub fn kraft_noch(&self, name: &str) -> u64 { self.kraefte.iter().find(|w| w.name == name).map_or(0, |w| w.bis - self.w.zeit) }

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
