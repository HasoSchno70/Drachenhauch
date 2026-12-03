//! Ein laufendes Level: feste Schritte, Plattformen, Dinge, Ereignisse.

use std::collections::{BTreeMap, VecDeque};

use crate::figur::Figur;
use crate::sprache::{Karte, Katalog};
use crate::welt::{Art, Ding, Kachel, Sorte, Welt, JE_SEKUNDE};

/// So viele Ereignisse warten hoechstens; das aelteste faellt dann weg.
const MAX_EREIGNISSE: usize = 1000;
/// Nach einem Haenger rechnet ein Aufruf hoechstens so viel nach (Sekunden).
const MAX_DT: f64 = 0.25;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ereignis {
    pub art: &'static str,
    /// Nummer des Dings, -1 ohne.
    pub ding: i64,
    pub x: f64,
    pub y: f64,
}

pub struct Spiel {
    pub k: Katalog,
    pub karte: Karte,
    pub laeuft: bool,
    pub w: Welt,
    pub f: Figur,
    /// Wo sie wieder anfaengt (Mitte der Fuesse).
    start: (i32, i32),
    /// Angefangener Schritt, 0 bis 1.
    rest: f64,
    alt: (f64, f64),
    neu: (f64, f64),
    pub warten: VecDeque<Ereignis>,
    pub jetzt: Ereignis,
    /// Was `gives` zaehlt; Schluessel klein.
    pub zaehler: BTreeMap<String, i64>,
    am_ziel: bool,
}

impl Spiel {
    pub fn neu(k: Katalog) -> Spiel {
        let f = Figur::neu(k.werte.clone(), k.gross);
        Spiel {
            k, karte: Karte::default(), laeuft: false, w: Welt::default(), f, start: (0, 0), rest: 0.0,
            alt: (0.0, 0.0), neu: (0.0, 0.0), warten: VecDeque::new(), jetzt: Ereignis { ding: -1, ..Default::default() },
            zaehler: BTreeMap::new(), am_ziel: false,
        }
    }

    /// Ein Level anfangen. Was die Figur inzwischen kann (HOP_SET) und die
    /// Zaehler bleiben.
    pub fn starten(&mut self, karte: Karte) -> Result<(), String> {
        let mut w = Welt { breite: karte.breite, hoehe: karte.hoehe, t: karte.t, kacheln: karte.kacheln.clone(), ..Default::default() };
        for &(bau, x, y, b, h) in &karte.dinge {
            let v = &self.k.bauten[bau];
            if v.sorte == Sorte::Plattform { w.platten.push(w.dinge.len()); }
            w.dinge.push(Ding {
                bau, sorte: v.sorte, x, y, w: b, h, x0: x, y0: y, alt: (x, y), da: true, an: false, drin: false,
                steg: v.steg, fahrt: v.fahrt.clone(),
            });
        }
        let (x, y) = karte.start;
        let (b, h) = self.f.gross;
        if w.fest(x - b / 2, y - h, b, h) {
            return Err(format!("am Start von {} ist kein Platz fuer die Figur ({} x {})", karte.name, b, h));
        }
        self.w = w;
        self.start = karte.start;
        self.karte = karte;
        self.laeuft = true;
        self.warten.clear();
        self.rest = 0.0;
        self.am_ziel = false;
        self.f.aufstellen(x, y);
        self.bild_neu();
        Ok(())
    }

    /// Wieder am Start oder am letzten Speicherpunkt. Steht dort inzwischen
    /// etwas (eine Plattform, eine gesetzte Kachel), dann darueber.
    pub fn wieder(&mut self) -> Result<(), String> {
        let (x, fuss) = self.start;
        let (b, h) = self.f.gross;
        let y = (0..=fuss.max(0)).map(|n| fuss - n).find(|y| !self.w.fest(x - b / 2, y - h, b, h))
            .ok_or("am Speicherpunkt ist kein Platz fuer die Figur")?;
        self.f.aufstellen(x, y);
        self.bild_neu();
        Ok(())
    }

    pub fn versetzen(&mut self, x: i32, fuss: i32) -> bool {
        let f = &mut self.f;
        if self.w.fest(x - f.w / 2, fuss - f.h, f.w, f.h) { return false; }
        f.versetzen(x, fuss);
        self.bild_neu();
        true
    }

    /// Eine Kachel setzen, ausser die Figur steckte danach darin.
    pub fn kachel_setzen(&mut self, i: usize, k: Kachel) -> bool {
        let f = &self.f;
        let steckt = |w: &Welt| !f.tot() && w.fest(f.x, f.y, f.w, f.h);
        let alt = self.w.kacheln[i];
        let vorher = steckt(&self.w);
        self.w.kacheln[i] = k;
        if steckt(&self.w) && !vorher { self.w.kacheln[i] = alt; return false; }
        true
    }

    /// Nach einem Versetzen: nicht zwischen alt und neu zeichnen.
    pub fn bild_neu(&mut self) {
        self.neu = self.lage();
        self.alt = self.neu;
    }

    /// Die Mitte der Fuesse zum Zeichnen. Auf einer Schraege liegt eine Ecke
    /// der Figur auf und nicht ihre Mitte: das Bild rueckt auf den Boden.
    fn lage(&self) -> (f64, f64) {
        let f = &self.f;
        let x = f.x as f64 + f.w as f64 / 2.0 + f.rx;
        let mut y = f.fuss() as f64 + if f.boden { 0.0 } else { f.ry };
        if f.boden {
            if let Some((n, schraeg)) = self.w.boden_unter(f.mitte(), f.fuss(), f.w / 2 + 1) {
                let ecke = |x: i32| self.w.art_bei(x, f.fuss()).schraeg();
                if schraeg || ecke(f.x) || ecke(f.x + f.w - 1) { y += n as f64; }
            }
        }
        (x, y)
    }

    pub fn bild(&self) -> (f64, f64) {
        let m = |a: f64, b: f64| a + (b - a) * self.rest;
        (m(self.alt.0, self.neu.0), m(self.alt.1, self.neu.1))
    }

    /// Mitte der Unterkante eines Dings zum Zeichnen.
    pub fn ding_bild(&self, i: usize) -> (f64, f64) {
        let d = &self.w.dinge[i];
        let m = |a: i32, b: i32| a as f64 + (b - a) as f64 * self.rest;
        (m(d.alt.0, d.x) + d.w as f64 / 2.0, m(d.alt.1, d.y) + d.h as f64)
    }

    fn melden(&mut self, art: &'static str, ding: i64, x: f64, y: f64) {
        if self.warten.len() >= MAX_EREIGNISSE { self.warten.pop_front(); }
        self.warten.push_back(Ereignis { art, ding, x, y });
    }

    fn melden_figur(&mut self, arten: Vec<&'static str>) {
        let (x, y) = (self.f.mitte() as f64, self.f.fuss() as f64);
        for a in arten { self.melden(a, -1, x, y); }
    }

    pub fn verletzen(&mut self, n: i64) -> bool {
        let mut m = vec![];
        let ja = self.f.verletzen(n, &mut m);
        self.melden_figur(m);
        ja
    }

    pub fn schritt(&mut self, dt: f64) {
        self.rest += dt.min(MAX_DT) * JE_SEKUNDE;
        while self.rest >= 1.0 - 1e-9 {
            self.rest = (self.rest - 1.0).max(0.0);
            self.takt();
        }
    }

    fn takt(&mut self) {
        self.alt = self.neu;
        for d in &mut self.w.dinge { d.alt = (d.x, d.y); }
        self.w.zeit += 1;
        let mut m = vec![];
        self.platten(&mut m);
        self.f.schritt(&self.w, &mut m);
        if !self.f.tot() {
            if self.f.y > self.w.hoehe * self.w.t { self.f.sterben(&mut m); }
            else if self.stachelt() { self.f.verletzen(1, &mut m); }
        }
        self.melden_figur(m);
        if !self.f.tot() { self.beruehren(); }
        self.neu = self.lage();
    }

    fn stachelt(&self) -> bool {
        let f = &self.f;
        self.w.beruehrt(Art::Stacheln, f.x + 2, f.y, (f.w - 4).max(1), f.h, self.w.t / 2)
    }

    fn platten(&mut self, m: &mut Vec<&'static str>) {
        for n in 0..self.w.platten.len() {
            let i = self.w.platten[n];
            let (zx, zy) = self.w.ziel_der_platte(i);
            loop {
                let d = &self.w.dinge[i];
                let (dx, dy) = ((zx - d.x).signum(), (zy - d.y).signum());
                if dx == 0 && dy == 0 { break; }
                if dx != 0 { self.schieben(i, dx, 0, m); }
                if dy != 0 { self.schieben(i, 0, dy, m); }
            }
        }
    }

    /// Eine Plattform um ein Pixel: wer daraufsteht, faehrt mit, wer im Weg
    /// ist, wird geschoben. Sie selbst zaehlt dabei nicht als Wand.
    fn schieben(&mut self, i: usize, dx: i32, dy: i32, m: &mut Vec<&'static str>) {
        let f = &mut self.f;
        let d = &mut self.w.dinge[i];
        let drauf = !f.tot() && f.boden && f.vy >= 0.0 && d.y == f.fuss() && f.x < d.x + d.w && d.x < f.x + f.w;
        d.x += dx;
        d.y += dy;
        let steg = d.steg;
        if f.tot() || !(drauf || (!steg && d.trifft(f.x, f.y, f.w, f.h))) { return; }
        self.w.ohne = Some(i);
        if dx != 0 { f.geh_x(&self.w, dx, false); } else { f.geh_y(&self.w, dy); }
        self.w.ohne = None;
        if !steg && self.w.dinge[i].trifft(f.x, f.y, f.w, f.h) {
            m.push("crush");
            f.sterben(m);
        }
    }

    fn beruehren(&mut self) {
        let (x, y, b, h) = (self.f.x, self.f.y, self.f.w, self.f.h);
        for i in 0..self.w.dinge.len() {
            let d = &mut self.w.dinge[i];
            if !d.da || d.sorte == Sorte::Plattform { continue; }
            let trifft = d.trifft(x, y, b, h);
            let neu = trifft && !d.drin;
            d.drin = trifft;
            if !neu { continue; }
            let (mx, my) = (d.x as f64 + d.w as f64 / 2.0, (d.y + d.h) as f64);
            let erstmals = !d.an;
            d.an = true;
            let bau = &self.k.bauten[d.bau];
            if d.sorte == Sorte::Gegenstand {
                d.da = false;
                if let Some((name, n)) = &bau.gibt {
                    let z = self.zaehler.entry(name.to_lowercase()).or_insert(0);
                    *z = z.saturating_add(*n);
                }
                self.melden("item", i as i64, mx, my);
                continue;
            }
            let speichert = bau.speicher;
            if speichert {
                // Die Marke kann halb in der Wand stehen, die Figur nicht.
                let (gb, gh) = self.f.gross;
                let (sx, sy) = (mx as i32, my as i32);
                self.start = if self.w.fest(sx - gb / 2, sy - gh, gb, gh) { (self.f.mitte(), self.f.fuss()) } else { (sx, sy) };
            }
            self.melden("enter", i as i64, mx, my);
            if speichert && erstmals { self.melden("checkpoint", i as i64, mx, my); }
        }
        let ziel = self.w.beruehrt(Art::Ziel, x, y, b, h, 0);
        if ziel && !self.am_ziel { self.melden("goal", -1, x as f64 + b as f64 / 2.0, (y + h) as f64); }
        self.am_ziel |= ziel;
    }
}
