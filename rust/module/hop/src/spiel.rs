//! Ein laufendes Level: feste Schritte, Plattformen, Dinge, Ereignisse.

use std::collections::{BTreeMap, VecDeque};

use crate::figur::{Figur, Zustand};
use crate::kamera::{Kamera, Sicht};
use crate::sprache::{Karte, Katalog, Schalt};
use crate::spur::Spur;
use crate::welt::{Art, Ding, Kachel, Sorte, Welt, DT, JE_SEKUNDE};

/// So viele Ereignisse warten hoechstens; das aelteste faellt dann weg.
const MAX_EREIGNISSE: usize = 1000;
/// Nach einem Haenger rechnet ein Aufruf hoechstens so viel nach (Sekunden).
const MAX_DT: f64 = 0.25;
/// So viel bewegt sich hoechstens gemeinsam um ein Pixel.
const MAX_MIT: usize = 500;
/// Die Figur in der Liste derer, die schon mitkamen.
const HELD: usize = usize::MAX;

/// Wer bei diesem Pixel schon mitkam.
type War<'a> = &'a mut Vec<usize>;
type Melder<'a> = &'a mut Vec<&'static str>;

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
    pub start: (i32, i32),
    /// Angefangener Schritt, 0 bis 1.
    rest: f64,
    alt: (f64, f64),
    neu: (f64, f64),
    pub warten: VecDeque<Ereignis>,
    pub jetzt: Ereignis,
    /// Was `gives` zaehlt; Schluessel klein.
    pub zaehler: BTreeMap<String, i64>,
    am_ziel: bool,
    pub kamera: Option<Kamera>,
    /// Schritte seit dem Anfang des Levels, und wie viele es bis zum Ziel waren.
    pub zeit: u32,
    pub dauer: u32,
    /// `None` nach dem Laden eines Stands: der Anfang fehlt.
    pub spur: Option<Spur>,
    pub geister: Vec<Spur>,
    /// Was beim Schieben einer Kiste unter einem Pixel blieb.
    schub: f64,
}

/// Ein Ding, wie es im Level anfaengt (Ecke und Groesse).
pub fn ding_bauen(k: &Katalog, bau: usize, (x, y, w, h): (i32, i32, i32, i32)) -> Ding {
    let b = &k.bauten[bau];
    let leib = (b.sorte == Sorte::Gegner).then(|| {
        let mut f = Figur::neu(b.k.clone(), (w, h));
        f.versetzen(x + w / 2, y + h);
        f.blick = -1;
        Box::new(f)
    });
    let mitte = (x as f64 + w as f64 / 2.0, (y + h) as f64);
    Ding {
        bau, sorte: b.sorte, x, y, w, h, x0: x, y0: y, alt: mitte, neu: mitte, da: true, an: false, drin: false,
        steg: b.steg, fahrt: b.fahrt.clone(), offen: b.offen, soll: b.offen, leib, v: (0.0, 0.0), r: (0.0, 0.0),
        uhr: 0, lade: 0, frisch: false, weg: 0, werte: vec![],
    }
}

/// Die Mitte der Fuesse zum Zeichnen. Auf einer Schraege liegt eine Ecke
/// auf und nicht die Mitte: das Bild rueckt auf den Boden.
fn lage_von(w: &Welt, f: &Figur) -> (f64, f64) {
    let x = f.x as f64 + f.w as f64 / 2.0 + f.rx;
    let mut y = f.fuss() as f64 + if f.boden { 0.0 } else { f.ry };
    if f.boden {
        if let Some((n, schraeg)) = w.boden_unter(f.mitte(), f.fuss(), f.w / 2 + 1) {
            let ecke = |x: i32| w.art_bei(x, f.fuss()).schraeg();
            if schraeg || ecke(f.x) || ecke(f.x + f.w - 1) { y += n as f64; }
        }
    }
    (x, y)
}

fn sicht<'a>(w: &Welt, f: &Figur, karte: &'a Karte, fuss: (f64, f64)) -> Sicht<'a> {
    Sicht {
        fuss, mitte: (f.mitte(), f.y + f.h / 2), blick: f.blick, level: (0, 0, w.breite * w.t, w.hoehe * w.t), raeume: &karte.raeume,
        ruhig: f.boden || matches!(f.zustand, Zustand::Klettert | Zustand::Schwimmt | Zustand::Haengt),
    }
}

impl Spiel {
    pub fn neu(k: Katalog) -> Spiel {
        let f = Figur::neu(k.werte.clone(), k.gross);
        Spiel {
            k, karte: Karte::default(), laeuft: false, w: Welt::default(), f, start: (0, 0), rest: 0.0,
            alt: (0.0, 0.0), neu: (0.0, 0.0), warten: VecDeque::new(), jetzt: Ereignis { ding: -1, ..Default::default() },
            zaehler: BTreeMap::new(), am_ziel: false, kamera: None, zeit: 0, dauer: 0, spur: None, geister: vec![],
            schub: 0.0,
        }
    }

    /// Ein Level anfangen. Was die Figur inzwischen kann (HOP_SET) und die
    /// Zaehler bleiben.
    pub fn starten(&mut self, karte: Karte) -> Result<(), String> {
        let mut w = Welt { breite: karte.breite, hoehe: karte.hoehe, t: karte.t, kacheln: karte.kacheln.clone(), ..Default::default() };
        for &(bau, x, y, b, h) in &karte.dinge {
            let d = ding_bauen(&self.k, bau, (x, y, b, h));
            if d.sorte.fest() { w.platten.push(w.dinge.len()); }
            if d.leib.is_some() { w.wesen.push(w.dinge.len()); }
            if d.sorte == Sorte::Kiste { w.kisten.push(w.dinge.len()); }
            w.dinge.push(d);
        }
        for i in w.wesen.iter().chain(&w.kisten).copied().collect::<Vec<_>>() {
            w.ohne = [Some(i), None];
            let d = &w.dinge[i];
            let b = &self.k.bauten[d.bau];
            if !b.fliegt && w.fest(d.x, d.y, d.w, d.h) {
                return Err(format!("{} steckt in {} bei {}, {} in einer Wand", b.name, karte.name, d.x + d.w / 2, d.y + d.h));
            }
        }
        w.ohne = [None; 2];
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
        for i in 0..self.w.dinge.len() { self.ding_lage(i); }
        for d in &mut self.w.dinge { d.alt = d.neu; }
        self.bild_neu();
        (self.zeit, self.dauer) = (0, 0);
        self.geister.clear();
        let mut spur = Spur::default();
        spur.merken(0, self.neu, self.f.zustand, self.f.blick);
        self.spur = Some(spur);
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
        self.alle_heim();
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

    /// Eine Kachel setzen, ausser danach steckte jemand darin.
    pub fn kachel_setzen(&mut self, i: usize, k: Kachel) -> bool {
        let stecken = |s: &Spiel| {
            let w = &s.w;
            let n = w.wesen.iter().filter(|&&j| {
                let d = &w.dinge[j];
                d.da && !s.k.bauten[d.bau].fliegt && w.fest(d.x, d.y, d.w, d.h)
            }).count();
            let n = n + w.kisten.iter().map(|&j| &w.dinge[j]).filter(|d| d.da && w.kacheln_fest(d.x, d.y, d.w, d.h)).count();
            n + (!s.f.tot() && w.fest(s.f.x, s.f.y, s.f.w, s.f.h)) as usize
        };
        let vorher = stecken(self);
        let alt = std::mem::replace(&mut self.w.kacheln[i], k);
        if stecken(self) > vorher { self.w.kacheln[i] = alt; return false; }
        true
    }

    /// Nach einem Versetzen: nicht zwischen alt und neu zeichnen.
    pub fn bild_neu(&mut self) {
        self.neu = lage_von(&self.w, &self.f);
        self.alt = self.neu;
        if let Some(k) = &mut self.kamera { k.hin(&sicht(&self.w, &self.f, &self.karte, self.neu)); }
        if let Some(s) = &mut self.spur { s.versetzen(); }
    }

    /// Zum Zeichnen: zwischen den letzten beiden Schritten.
    fn zwischen(&self, a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
        (a.0 + (b.0 - a.0) * self.rest, a.1 + (b.1 - a.1) * self.rest)
    }

    pub fn bild(&self) -> (f64, f64) { self.zwischen(self.alt, self.neu) }

    pub fn kamera_setzen(&mut self, wie: (f64, f64, f64, f64)) {
        let s = sicht(&self.w, &self.f, &self.karte, self.neu);
        match &mut self.kamera {
            Some(k) => k.stellen(wie, &s),
            None => self.kamera = Some(Kamera::neu(wie, &s)),
        }
    }

    pub fn kamera_bild(&self) -> Option<(f64, f64)> { self.kamera.as_ref().map(|k| self.zwischen(k.alt, k.neu)) }

    /// Wo der Geist gerade ist, was er tut und wohin er schaut.
    pub fn geist(&self, i: usize) -> ((f64, f64), Option<Zustand>, i32) { self.geister[i].bei(self.zeit as f64 - 1.0 + self.rest) }

    /// Mitte der Unterkante eines Dings zum Zeichnen.
    pub fn ding_bild(&self, i: usize) -> (f64, f64) {
        let d = &self.w.dinge[i];
        self.zwischen(d.alt, d.neu)
    }

    pub fn ding_lage(&mut self, i: usize) {
        let d = &self.w.dinge[i];
        let neu = match &d.leib {
            Some(l) => lage_von(&self.w, l),
            None => (d.x as f64 + d.w as f64 / 2.0 + d.r.0, (d.y + d.h) as f64 + d.r.1),
        };
        self.w.dinge[i].neu = neu;
    }

    fn melden(&mut self, art: &'static str, ding: i64, x: f64, y: f64) {
        if self.warten.len() >= MAX_EREIGNISSE { self.warten.pop_front(); }
        self.warten.push_back(Ereignis { art, ding, x, y });
    }

    pub fn melden_ding(&mut self, art: &'static str, i: usize) {
        let d = &self.w.dinge[i];
        let (x, y) = (d.x as f64 + d.w as f64 / 2.0, (d.y + d.h) as f64);
        self.melden(art, i as i64, x, y);
    }

    pub fn melden_figur(&mut self, arten: Vec<&'static str>) {
        let (x, y) = (self.f.mitte() as f64, self.f.fuss() as f64);
        for a in arten { self.melden(a, -1, x, y); }
    }

    pub fn verletzen(&mut self, n: i64) -> bool { self.verletzen_nach(n, 0) }

    pub fn verletzen_nach(&mut self, n: i64, weg: i32) -> bool {
        let mut m = vec![];
        let ja = self.f.verletzen(n, weg, &mut m);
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
        for d in &mut self.w.dinge { d.alt = d.neu; }
        self.w.zeit += 1;
        self.zeit = self.zeit.saturating_add(1);
        let im_lauf = !self.am_ziel;
        let mut m = vec![];
        self.platten(&mut m);
        self.f.schritt(&self.w, &mut m);
        self.druecken(&mut m);
        if !self.f.tot() {
            if self.f.y > self.w.hoehe * self.w.t { self.f.sterben(&mut m); }
            else if self.stachelt() { self.f.verletzen(1, 0, &mut m); }
        }
        self.melden_figur(m);
        if !self.f.tot() { self.kopfstoss(); }
        self.leben();
        if !self.f.tot() { self.beruehren(); }
        self.neu = lage_von(&self.w, &self.f);
        for i in 0..self.w.dinge.len() { if self.w.dinge[i].da { self.ding_lage(i); } }
        if let Some(k) = &mut self.kamera { k.schritt(&sicht(&self.w, &self.f, &self.karte, self.neu)); }
        if im_lauf {
            self.dauer = self.zeit;
            if let Some(s) = &mut self.spur { s.merken(self.zeit, self.neu, self.f.zustand, self.f.blick); }
        }
    }

    fn stachelt(&self) -> bool {
        let f = &self.f;
        self.w.beruehrt(Art::Stacheln, f.x + 2, f.y, (f.w - 4).max(1), f.h, self.w.t / 2)
    }

    fn platten(&mut self, m: Melder) {
        for n in 0..self.w.platten.len() {
            let i = self.w.platten[n];
            let (zx, zy) = self.w.ziel_der_platte(i);
            loop {
                let d = &self.w.dinge[i];
                let (dx, dy) = ((zx - d.x).signum(), (zy - d.y).signum());
                if dx == 0 && dy == 0 { break; }
                if dx != 0 { self.schieben(i, dx, 0, &mut vec![], m); }
                if dy != 0 { self.schieben(i, 0, dy, &mut vec![], m); }
            }
        }
    }

    /// Eine Plattform oder Kiste um ein Pixel: wer daraufsteht, faehrt mit, wer
    /// im Weg ist, wird geschoben. Sie selbst zaehlt dabei nicht als Wand.
    pub fn schieben(&mut self, i: usize, dx: i32, dy: i32, war: War, m: Melder) {
        let d = &self.w.dinge[i];
        let steg = d.steg;
        let auf = |x: i32, w: i32, fuss: i32| d.y == fuss && x < d.x + d.w && d.x < x + w;
        let drauf = |f: &Figur| !f.tot()
            && ((f.boden && f.vy >= 0.0 && auf(f.x, f.w, f.fuss())) || f.griff.is_some_and(|(x, y)| d.trifft(x, y, 1, 1)));
        let held = drauf(&self.f);
        let mit: Vec<usize> = self.w.wesen.iter().copied().filter(|&j| geht_er(self, j) && self.w.dinge[j].leib.as_ref().is_some_and(|l| drauf(l)))
            .chain(self.w.kisten.iter().copied().filter(|&j| { let k = &self.w.dinge[j]; j != i && k.da && auf(k.x, k.w, k.y + k.h) }))
            .collect();
        let d = &mut self.w.dinge[i];
        d.x += dx;
        d.y += dy;
        // Mitfahren einmal je Pixel; wer im Weg steht, muss immer weichen.
        let soll = |s: &Spiel, l: &Figur, faehrt: bool| !l.tot() && (faehrt || (!steg && s.w.dinge[i].trifft(l.x, l.y, l.w, l.h)));
        if soll(self, &self.f, held && !war.contains(&HELD)) {
            war.push(HELD);
            let f = &self.f;
            self.davor((f.x + dx, f.y + dy, f.w, f.h), dx, dy, war, m);
            if mitnehmen(&mut self.w, &mut self.f, i, held, dx, dy) {
                m.push("crush");
                self.f.sterben(m);
            }
        }
        for n in 0..self.w.wesen.len() {
            let j = self.w.wesen[n];
            if !geht_er(self, j) { continue; }
            let Some(mut l) = self.w.dinge[j].leib.take() else { continue };
            let platt = soll(self, &l, mit.contains(&j) && !war.contains(&j)) && {
                war.push(j);
                self.davor((l.x + dx, l.y + dy, l.w, l.h), dx, dy, war, m);
                mitnehmen(&mut self.w, &mut l, i, mit.contains(&j), dx, dy)
            };
            let d = &mut self.w.dinge[j];
            (d.x, d.y) = (l.x, l.y);
            d.leib = Some(l);
            if platt { self.toeten(j); }
        }
        for n in 0..self.w.kisten.len() {
            let j = self.w.kisten[n];
            let stoesst = |s: &Spiel| { let k = &s.w.dinge[j]; j != i && k.da && !steg && s.w.dinge[i].trifft(k.x, k.y, k.w, k.h) };
            if !war.contains(&j) && (mit.contains(&j) || stoesst(self)) { self.ruecken(j, dx, dy, Some(i), war, m); }
            if stoesst(self) {
                self.verlieren(j);
                self.melden_ding("break", j);
            }
        }
    }

    /// Kisten, die in diesem Rechteck stehen, ruecken weiter.
    fn davor(&mut self, (x, y, w, h): (i32, i32, i32, i32), dx: i32, dy: i32, war: War, m: Melder) {
        for n in 0..self.w.kisten.len() {
            let j = self.w.kisten[n];
            let d = &self.w.dinge[j];
            if d.da && d.trifft(x, y, w, h) && !war.contains(&j) { self.ruecken(j, dx, dy, None, war, m); }
        }
    }

    /// Eine Kiste um ein Pixel, wenn dort Platz ist; `von` schiebt sie.
    fn ruecken(&mut self, j: usize, dx: i32, dy: i32, von: Option<usize>, war: War, m: Melder) {
        if war.len() >= MAX_MIT { return; }
        war.push(j);
        // Was schon faellt, schiebt keiner: sonst rutschte sie ueber ein Loch
        // hinweg, das genau so breit ist wie sie.
        if von.is_none() && dx != 0 && !self.liegt(j) { return; }
        let d = &self.w.dinge[j];
        let (x, y, w, h) = (d.x, d.y, d.w, d.h);
        self.davor((x + dx, y + dy, w, h), dx, dy, war, m);
        self.w.ohne = [von, Some(j)];
        let zu = self.w.fest(x + dx, y + dy, w, h) || (dy > 0 && self.w.steg_auf(x, w, y + h));
        self.w.ohne = [None; 2];
        if !zu { self.schieben(j, dx, dy, war, m); }
    }

    /// Die Figur stemmt sich gegen eine Kiste und geht mit ihr.
    fn druecken(&mut self, m: Melder) {
        let f = &self.f;
        let s = f.stemmt();
        let r = (f.x + s, f.y, f.w, f.h);
        let da = s != 0 && f.k.push > 0.0 && self.w.kisten.iter().any(|&j| { let d = &self.w.dinge[j]; d.da && d.trifft(r.0, r.1, r.2, r.3) });
        if !da { self.schub = 0.0; return; }
        if matches!(f.zustand, Zustand::Steht | Zustand::Laeuft) { self.f.zustand = Zustand::Schiebt; }
        self.schub += self.f.k.push * DT;
        if self.schub < 1.0 { return; }
        self.schub -= 1.0;
        self.davor(r, s, 0, &mut vec![], m);
        self.f.geh_x(&self.w, s, true);
    }

    fn beruehren(&mut self) {
        let (x, y, b, h) = (self.f.x, self.f.y, self.f.w, self.f.h);
        let mut wind = (0.0, 0.0);
        for i in 0..self.w.dinge.len() {
            let d = &mut self.w.dinge[i];
            if !d.da || d.sorte.fest() || d.sorte == Sorte::Schuss { continue; }
            let trifft = d.trifft(x, y, b, h);
            let neu = trifft && !d.drin;
            d.drin = trifft;
            match d.sorte {
                Sorte::Gegner if trifft => {
                    self.begegnen(i, neu);
                    if self.f.tot() { return; }
                }
                Sorte::Gegenstand if neu => self.aufnehmen(i),
                Sorte::Marke => {
                    let bau = &self.k.bauten[d.bau];
                    if trifft { wind = (wind.0 + bau.wind.0, wind.1 + bau.wind.1); }
                    if bau.feder > 0.0 {
                        if trifft && self.f.vy >= 0.0 {
                            self.f.federn(bau.feder);
                            self.melden_ding("spring", i);
                        }
                        continue;
                    }
                    if let Some((Schalt::Halten, tuer)) = bau.schaltet {
                        let an = self.gedrueckt(i);
                        if an != self.w.dinge[i].an {
                            self.w.dinge[i].an = an;
                            self.schalten(Schalt::Halten, tuer);
                            self.melden_ding("switch", i);
                        }
                    }
                    if neu { self.betreten(i); }
                }
                _ => {}
            }
        }
        self.f.wind = wind;
        let ziel = self.w.beruehrt(Art::Ziel, x, y, b, h, 0);
        if ziel && !self.am_ziel { self.melden("goal", -1, x as f64 + b as f64 / 2.0, (y + h) as f64); }
        self.am_ziel |= ziel;
    }

    fn aufnehmen(&mut self, i: usize) {
        self.entfernen(i);
        if let Some((name, n)) = &self.k.bauten[self.w.dinge[i].bau].gibt {
            let z = self.zaehler.entry(name.to_lowercase()).or_insert(0);
            *z = z.saturating_add(*n);
        }
        self.melden_ding("item", i);
    }

    fn betreten(&mut self, i: usize) {
        let d = &mut self.w.dinge[i];
        let bau = &self.k.bauten[d.bau];
        let erstmals = !d.an;
        match bau.schaltet {
            Some((Schalt::Um, _)) => d.an = !d.an,
            Some((Schalt::Halten, _)) => {}
            _ => d.an = true,
        }
        let (speichert, schaltet) = (bau.speicher, bau.schaltet);
        if speichert {
            // Die Marke kann halb in der Wand stehen, die Figur nicht.
            let (gb, gh) = self.f.gross;
            let (sx, sy) = (d.x + d.w / 2, d.y + d.h);
            self.start = if self.w.fest(sx - gb / 2, sy - gh, gb, gh) { (self.f.mitte(), self.f.fuss()) } else { (sx, sy) };
        }
        self.melden_ding("enter", i);
        if speichert && erstmals { self.melden_ding("checkpoint", i); }
        match schaltet {
            Some((s @ Schalt::Um, tuer)) => self.umlegen(s, tuer, i),
            Some((s @ Schalt::Auf, tuer)) if erstmals => self.umlegen(s, tuer, i),
            _ => {}
        }
    }

    fn umlegen(&mut self, s: Schalt, tuer: usize, i: usize) {
        self.schalten(s, tuer);
        self.melden_ding("switch", i);
    }
}

fn geht_er(s: &Spiel, j: usize) -> bool { let d = &s.w.dinge[j]; d.da && !s.k.bauten[d.bau].fliegt }

/// Einen Koerper mit der Plattform `i` bewegen. Liefert, ob er zerquetscht ist.
fn mitnehmen(w: &mut Welt, f: &mut Figur, i: usize, drauf: bool, dx: i32, dy: i32) -> bool {
    w.ohne = [Some(i), None];
    if dx != 0 { f.geh_x(w, dx, false); } else { f.geh_y(w, dy); }
    if let Some((x, y)) = f.griff.filter(|_| drauf) { f.griff = Some((x + dx, y + dy)); }
    w.ohne = [None; 2];
    let d = &w.dinge[i];
    !d.steg && d.trifft(f.x, f.y, f.w, f.h)
}
