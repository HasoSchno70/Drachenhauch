//! Ein laufendes Level: feste Schritte, Plattformen, Dinge, Ereignisse.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::figur::{Figur, Zustand};
use crate::kamera::{Kamera, Sicht};
use crate::sprache::{Karte, Katalog, Schalt};
use crate::spur::Spur;
use crate::kraft::Wirkt;
use crate::welt::{Art, Ding, Kachel, Sorte, Welt, DT, JE_SEKUNDE};

/// So viele Ereignisse warten hoechstens; das aelteste faellt dann weg.
const MAX_EREIGNISSE: usize = 1000;
/// Nach einem Haenger rechnet ein Aufruf hoechstens so viel nach (Sekunden).
const MAX_DT: f64 = 0.25;
/// So viel bewegt sich hoechstens gemeinsam um ein Pixel.
const MAX_MIT: usize = 500;
/// So viele spielen hoechstens zugleich.
pub const MAX_SPIELER: usize = 4;
/// Der erste Spieler in der Liste derer, die schon mitkamen; die anderen darunter.
const HELD: usize = usize::MAX;

/// Wer bei diesem Pixel schon mitkam.
type War<'a> = &'a mut Vec<usize>;

#[derive(Clone, Debug, PartialEq)]
pub struct Ereignis {
    pub art: &'static str,
    /// Nummer des Dings, -1 ohne.
    pub ding: i64,
    /// Der Spieler, dem es geschah, -1 ohne.
    pub wer: i64,
    pub x: f64,
    pub y: f64,
    /// Eine Zahl dazu: bei `stomp` der wievielte Tritt in Folge.
    pub n: i64,
}

impl Ereignis {
    pub const KEINS: Ereignis = Ereignis { art: "", ding: -1, wer: -1, x: 0.0, y: 0.0, n: 0 };
}

pub struct Spiel {
    pub k: Katalog,
    pub karte: Karte,
    pub laeuft: bool,
    pub w: Welt,
    /// Die Figuren der Spieler.
    pub f: Vec<Figur>,
    /// Wo sie wieder anfaengt (Mitte der Fuesse).
    pub start: (i32, i32),
    /// Angefangener Schritt, 0 bis 1.
    rest: f64,
    pub warten: VecDeque<Ereignis>,
    pub jetzt: Ereignis,
    /// Was `gives` zaehlt; Schluessel klein.
    pub zaehler: BTreeMap<String, i64>,
    /// Wer schon am Ziel war, ein Bit je Spieler.
    am_ziel: u8,
    /// Je geheimem Rechteck der Karte: in welchem Schritt es gefunden wurde.
    pub gefunden: Vec<Option<i64>>,
    pub kamera: Option<Kamera>,
    /// Spieler mit eigener Kamera, fuer ein geteiltes Bild.
    pub eigene: [Option<Kamera>; MAX_SPIELER],
    /// Passen gerade nicht alle in ein Bild?
    pub getrennt: bool,
    /// Schritte seit dem Anfang des Levels, und wie viele es bis zum Ziel waren.
    pub zeit: u32,
    pub dauer: u32,
    /// `None` nach dem Laden eines Stands: der Anfang fehlt.
    pub spur: Option<Spur>,
    pub geister: Vec<Spur>,
    /// Stemmt sich gerade jemand gegen eine Kiste? Dann haelt ein anderer
    /// Spieler dahinter sie auf.
    sanft: bool,
    /// Was gerade auf Zeit wirkt.
    pub kraefte: Vec<Wirkt>,
    /// Welche Level schon geschafft sind (Namen klein), fuer die Weltkarte.
    pub geschafft: BTreeSet<String>,
    /// Unterwegs auf einer Weltkarte.
    pub reise: Option<crate::weltkarte::Reise>,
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
        bau, sorte: b.sorte, x, y, w, h, x0: x, y0: y, alt: mitte, neu: mitte, da: true, getragen: false, an: false, drin: 0,
        steg: b.steg, glatt: b.glatt, fahrt: b.fahrt.clone(), rad: None, offen: b.offen || b.takt.is_some_and(|t| t.stand(0).0), soll: b.offen, leib, v: (0.0, 0.0), r: (0.0, 0.0),
        haftet: (0, 0), panzer: None, urform: None, gefeit: 0, gerufen: false, ruf: 0, uhr: 0, lade: 0, frisch: false, weg: 0, streut: 0, geworfen: false, neigung: 0.0, steigung: 0.0, werte: vec![],
    }
}

/// Die Mitte der Fuesse zum Zeichnen. Auf einer Schraege liegt eine Ecke
/// auf und nicht die Mitte: das Bild rueckt auf den Boden.
fn lage_von(w: &Welt, f: &Figur) -> (f64, f64) {
    if let Some(b) = f.bahn { return b.fuss; }
    let x = f.x as f64 + f.w as f64 / 2.0 + f.rx;
    // Wer reitet, steht auf seinem Tier.
    let mut y = f.fuss() as f64 + if f.boden { 0.0 } else { f.ry } - f.ritt.as_ref().map_or(0, |r| r.h) as f64;
    if f.boden {
        if let Some((n, schraeg)) = w.boden_unter(f.mitte(), f.fuss(), f.w / 2 + 1) {
            let ecke = |x: i32| w.art_bei(x, f.fuss()).schraeg();
            if schraeg || ecke(f.x) || ecke(f.x + f.w - 1) { y += n as f64; }
        }
    }
    (x, y)
}

/// Die eigene Kamera von Spieler `wer` kuemmert sich um keinen anderen.
fn sicht_von<'a>(w: &Welt, alle: &[Figur], karte: &'a Karte, wer: usize) -> Sicht<'a> {
    Sicht { mit: (0.0, 0.0), treibt: (0.0, 0.0), ..sicht_auf(w, alle, karte, wer) }
}

/// Die Kamera folgt dem ersten, der lebt; die anderen ziehen sie zu sich.
fn sicht<'a>(w: &Welt, alle: &[Figur], karte: &'a Karte) -> Sicht<'a> { sicht_auf(w, alle, karte, vorn(alle)) }

fn sicht_auf<'a>(w: &Welt, alle: &[Figur], karte: &'a Karte, wer: usize) -> Sicht<'a> {
    let f = &alle[wer];
    let da = alle.iter().filter(|g| !g.tot());
    let n = da.clone().count().max(1) as f64;
    let mit = da.fold((0.0, 0.0), |m, g| (m.0 + (g.neu.0 - f.neu.0) / n, m.1 + (g.neu.1 - f.neu.1) / n));
    Sicht {
        wer, mit, fuss: f.neu, mitte: (f.mitte(), f.y + f.h / 2), blick: f.blick, level: (0, 0, w.breite * w.t, w.hoehe * w.t), raeume: &karte.raeume, treibt: karte.treibt, steht: false,
        ruhig: f.boden || matches!(f.zustand, Zustand::Klettert | Zustand::Schwimmt | Zustand::Haengt),
    }
}

fn vorn(alle: &[Figur]) -> usize { alle.iter().position(|f| !f.tot()).unwrap_or(0) }

impl Spiel {
    pub fn neu(k: Katalog) -> Spiel {
        let f = vec![Figur::neu(k.werte.clone(), k.gross)];
        Spiel {
            k, karte: Karte::default(), laeuft: false, w: Welt::default(), f, start: (0, 0), rest: 0.0,
            warten: VecDeque::new(), jetzt: Ereignis::KEINS,
            zaehler: BTreeMap::new(), am_ziel: 0, gefunden: vec![], kamera: None, eigene: Default::default(), getrennt: false, zeit: 0, dauer: 0, spur: None, geister: vec![],
            sanft: false, kraefte: vec![], geschafft: BTreeSet::new(), reise: None,
        }
    }

    /// Ein Level anfangen. Was die Figur inzwischen kann (HOP_SET) und die
    /// Zaehler bleiben.
    pub fn starten(&mut self, karte: Karte) -> Result<(), String> {
        let mut w = Welt { breite: karte.breite, hoehe: karte.hoehe, t: karte.t, kacheln: karte.kacheln.clone(), ..Default::default() };
        // Die Gondeln der Riesenraeder stehen, wo sie zur Zeit 0 sind.
        let gondeln = karte.raeder.iter().map(|&(bau, rad)| {
            let (b, h) = self.k.bauten[bau].gross;
            let (x, y) = rad.stelle(0);
            (bau, x - b / 2, y, b, h, Some(rad))
        });
        let dinge = karte.dinge.iter().map(|&(bau, x, y, b, h)| (bau, x, y, b, h, None)).chain(gondeln).collect::<Vec<_>>();
        for (bau, x, y, b, h, rad) in dinge {
            let mut d = ding_bauen(&self.k, bau, (x, y, b, h));
            d.rad = rad;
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
        let (b, h) = self.k.gross;
        if w.fest(x - b / 2, y - h, b, h) {
            return Err(format!("am Start von {} ist kein Platz fuer die Figur ({} x {})", karte.name, b, h));
        }
        self.kraefte_aus();
        if let Some(k) = &mut self.kamera { k.von_vorn(); }
        self.w = w;
        self.start = karte.start;
        self.gefunden = vec![None; karte.geheim.len()];
        self.karte = karte;
        self.flut_anfangen();
        self.getrennt = false;
        self.laeuft = true;
        self.warten.clear();
        self.rest = 0.0;
        self.am_ziel = 0;
        for p in 0..self.f.len() { self.hinstellen(p, x, y, p); }
        for i in 0..self.w.dinge.len() { self.ding_lage(i); }
        for d in &mut self.w.dinge { d.alt = d.neu; }
        for p in 0..self.f.len() { self.bild_neu(p); }
        (self.zeit, self.dauer) = (0, 0);
        self.geister.clear();
        let mut spur = Spur::default();
        spur.merken(0, self.f[0].neu, self.f[0].zustand, self.f[0].blick);
        self.spur = Some(spur);
        Ok(())
    }

    /// Wieder am Start oder am letzten Speicherpunkt. Steht dort inzwischen
    /// etwas (eine Plattform, eine gesetzte Kachel), dann darueber.
    pub fn wieder(&mut self) -> Result<(), String> {
        let (x, fuss) = self.start;
        let (b, h) = self.k.gross;
        let y = (0..=fuss.max(0)).map(|n| fuss - n).find(|y| !self.w.fest(x - b / 2, y - h, b, h))
            .ok_or("am Speicherpunkt ist kein Platz fuer die Figur")?;
        self.kraefte_aus();
        if let Some(k) = &mut self.kamera { k.von_vorn(); }
        for p in 0..self.f.len() { self.hinstellen(p, x, y, p); }
        self.alle_heim();
        self.flut_anfangen();
        for p in 0..self.f.len() { self.bild_neu(p); }
        Ok(())
    }

    /// Nur dieser Spieler kommt wieder, neben einem, der noch lebt. Lebt keiner
    /// mehr, fangen alle neu an.
    pub fn nachkommen(&mut self, p: usize) -> Result<(), String> {
        let Some(q) = (0..self.f.len()).find(|&q| q != p && !self.f[q].tot()) else { return self.wieder() };
        let (x, fuss, h) = (self.f[q].mitte(), self.f[q].fuss(), self.f[q].h);
        self.hinstellen(p, x, fuss, p.max(1));
        let f = &mut self.f[p];
        // Wer sich unter etwas duckt, hat nur geduckt Platz neben sich.
        if h < f.h && self.w.fest(f.x, f.y, f.w, f.h) { (f.y, f.h) = (fuss - h, h); }
        f.sicher = f.k.safe / 1000.0;
        self.bild_neu(p);
        Ok(())
    }

    /// So viele spielen mit. Wer dazukommt, kann, was der erste kann.
    pub fn spieler(&mut self, n: usize) -> Result<(), String> {
        for d in &mut self.w.dinge { d.drin &= (1 << n) - 1; }
        self.am_ziel &= (1 << n) - 1;
        self.f.truncate(n);
        while self.f.len() < n {
            self.f.push(Figur::neu(self.f[0].k.clone(), self.k.gross));
            if self.laeuft { self.nachkommen(self.f.len() - 1)?; }
        }
        Ok(())
    }

    /// Von vorn an dieser Stelle oder so viele Plaetze daneben, wo frei ist.
    fn hinstellen(&mut self, p: usize, x: i32, fuss: i32, neben: usize) {
        let (b, h) = self.k.gross;
        let w = &self.w;
        let passt = |d: &i32| !w.fest(x.min(x + d) - b / 2, fuss - h, b + d.abs(), h)
            && (w.fest(x + d - b / 2, fuss, b, 1) || w.steg_auf(x + d - b / 2, b, fuss));
        let n = neben as i32 * (b + 2);
        let d = [-n, n].into_iter().find(passt).unwrap_or(0);
        self.f[p].aufstellen(x + d, fuss);
    }

    pub fn versetzen(&mut self, p: usize, x: i32, fuss: i32) -> bool {
        let f = &mut self.f[p];
        if self.w.fest(x - f.w / 2, fuss - f.h, f.w, f.h) { return false; }
        f.versetzen(x, fuss);
        self.bild_neu(p);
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
            n + s.f.iter().filter(|f| !f.tot() && w.fest(f.x, f.y, f.w, f.h)).count()
        };
        let vorher = stecken(self);
        let alt = std::mem::replace(&mut self.w.kacheln[i], k);
        if stecken(self) > vorher { self.w.kacheln[i] = alt; return false; }
        true
    }

    /// Nach einem Versetzen: nicht zwischen alt und neu zeichnen.
    pub fn bild_neu(&mut self, p: usize) {
        let neu = lage_von(&self.w, &self.f[p]);
        (self.f[p].alt, self.f[p].neu) = (neu, neu);
        if p == vorn(&self.f) {
            if let Some(k) = &mut self.kamera { k.hin(&sicht(&self.w, &self.f, &self.karte)); }
        }
        if let Some(k) = &mut self.eigene[p] { k.hin(&sicht_von(&self.w, &self.f, &self.karte, p)); }
        if let Some(s) = self.spur.as_mut().filter(|_| p == 0) { s.versetzen(); }
    }

    /// Zum Zeichnen: zwischen den letzten beiden Schritten.
    fn zwischen(&self, a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
        (a.0 + (b.0 - a.0) * self.rest, a.1 + (b.1 - a.1) * self.rest)
    }

    pub fn bild(&self, p: usize) -> (f64, f64) { self.zwischen(self.f[p].alt, self.f[p].neu) }

    /// Die gemeinsame Kamera oder die eines Spielers.
    pub fn kamera_setzen(&mut self, wie: (f64, f64, f64, f64), p: Option<usize>) {
        let (s, k) = match p {
            Some(p) => (sicht_von(&self.w, &self.f, &self.karte, p), &mut self.eigene[p]),
            None => (sicht(&self.w, &self.f, &self.karte), &mut self.kamera),
        };
        match k {
            Some(k) => k.stellen(wie, &s),
            None => *k = Some(Kamera::neu(wie, &s)),
        }
    }

    pub fn kamera_bild(&self, p: Option<usize>) -> Option<(f64, f64)> {
        p.map_or(&self.kamera, |p| &self.eigene[p]).as_ref().map(|k| self.zwischen(k.alt, k.neu))
    }

    /// Getrennt ist, wer ganz aus dem gemeinsamen Bild ist. Zusammen kommen sie
    /// erst, wenn alle ganz darin und nicht weiter als ein halbes auseinander sind.
    fn trennen(&mut self) {
        let Some(k) = self.kamera.as_ref().filter(|_| self.karte.treibt == (0.0, 0.0)) else { self.getrennt = false; return };
        let (x, y, b, h) = (k.neu.0 as i32, k.neu.1 as i32, k.wie.0 as i32, k.wie.1 as i32);
        let da = || self.f.iter().filter(|f| !f.tot());
        if da().count() < 2 { self.getrennt = false; return; }
        let hoch = |f: &Figur| f.y.max(0);
        self.getrennt = if self.getrennt {
            let weit = |von: i32, bis: i32, sicht: i32| bis - von > sicht / 2;
            let (links, rechts) = da().fold((i32::MAX, 0), |a, f| (a.0.min(f.x), a.1.max(f.x)));
            let (oben, unten) = da().fold((i32::MAX, 0), |a, f| (a.0.min(hoch(f)), a.1.max(hoch(f))));
            weit(links, rechts, b) || weit(oben, unten, h) || da().any(|f| f.x < x || f.x + f.w > x + b || hoch(f) < y || f.fuss() > y + h)
        } else {
            da().any(|f| f.x + f.w <= x || f.x >= x + b || f.fuss().max(1) <= y || f.y >= y + h)
        };
    }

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

    pub fn melden(&mut self, e: Ereignis) {
        if self.warten.len() >= MAX_EREIGNISSE { self.warten.pop_front(); }
        self.warten.push_back(e);
    }

    pub fn melden_ding(&mut self, art: &'static str, i: usize) { self.melden_von(art, i, -1); }

    /// Was Spieler `wer` mit einem Ding tat.
    pub fn melden_von(&mut self, art: &'static str, i: usize, wer: i64) { self.melden_mit(art, i, wer, 0); }

    /// Dasselbe mit einer Zahl dazu (`HOP_EVENT_VALUE`).
    pub fn melden_mit(&mut self, art: &'static str, i: usize, wer: i64, n: i64) {
        let d = &self.w.dinge[i];
        let (x, y) = (d.x as f64 + d.w as f64 / 2.0, (d.y + d.h) as f64);
        self.melden(Ereignis { art, ding: i as i64, wer, x, y, n });
    }

    pub fn melden_figur(&mut self, p: usize, arten: Vec<&'static str>) {
        let (x, y) = (self.f[p].mitte() as f64, self.f[p].fuss() as f64);
        for art in arten { self.melden(Ereignis { art, ding: -1, wer: p as i64, x, y, n: 0 }); }
    }

    pub fn verletzen(&mut self, p: usize, n: i64) -> bool { self.verletzen_nach(p, n, 0) }

    pub fn verletzen_nach(&mut self, p: usize, n: i64, weg: i32) -> bool {
        let mut m = vec![];
        let ja = self.treffer(p, n, weg, &mut m);
        self.melden_figur(p, m);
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
        for f in &mut self.f { f.alt = f.neu; }
        for d in &mut self.w.dinge { d.alt = d.neu; }
        self.w.zeit += 1;
        self.w.flut.schritt();
        self.zeit = self.zeit.saturating_add(1);
        let im_lauf = self.am_ziel == 0;
        self.kraefte_pruefen();
        self.platten();
        self.wippen();
        for p in 0..self.f.len() {
            let mut m = vec![];
            self.ueberrollen(p);
            match self.f[p].seil {
                Some(s) => self.schwingen(p, s, &mut m),
                None if self.f[p].halt.is_some() => self.gehalten(p, &mut m),
                None if self.f[p].bahn.is_some() => self.im_looping(p, &mut m),
                None => {
                    let vorher = self.f[p].mitte();
                    self.f[p].schritt(&self.w, &mut m);
                    self.looping_fassen(p, vorher, &mut m);
                }
            }
            let frei = self.f[p].halt.is_none();
            if frei {
                self.seil_greifen(p);
                self.druecken(p);
            }
            let unten = self.f[p].y > self.w.hoehe * self.w.t;
            if unten { self.f[p].sterben(&mut m); } else if frei && self.stachelt(p) { self.treffer(p, 1, 0, &mut m); }
            self.f[p].atmen(&self.w, &mut m);
            let wucht = m.contains(&"pound");
            self.melden_figur(p, m);
            if !self.f[p].tot() { self.kopfstoss(p); }
            if wucht {
                let f = &self.f[p];
                self.hauen((f.x, f.fuss(), f.w, 1));
            }
        }
        self.am_rand();
        self.leben();
        for p in 0..self.f.len() {
            if self.f[p].tot() || self.f[p].halt.is_some() { continue; }
            self.beruehren(p);
            self.entdecken(p);
        }
        for f in &mut self.f { f.neu = lage_von(&self.w, f); }
        for i in 0..self.w.dinge.len() { if self.w.dinge[i].da { self.ding_lage(i); } }
        self.lasten();
        self.reittiere();
        let steht = self.am_ziel != 0 || self.f.iter().all(|f| f.tot());
        if let Some(k) = &mut self.kamera { k.schritt(&Sicht { steht, ..sicht(&self.w, &self.f, &self.karte) }); }
        for p in 0..self.f.len() {
            if let Some(k) = &mut self.eigene[p] { k.schritt(&sicht_von(&self.w, &self.f, &self.karte, p)); }
        }
        self.trennen();
        if im_lauf {
            self.dauer = self.zeit;
            let f = &self.f[0];
            if let Some(s) = &mut self.spur { s.merken(self.zeit, f.neu, f.zustand, f.blick); }
        }
    }

    /// Faehrt die Kamera von selbst, nimmt ihr Rand jeden mit. Wen eine Wand dabei
    /// aus dem Bild drueckt, der ist platt; wer hinter einer zurueckbleibt, die
    /// steigt oder sinkt, auch.
    fn am_rand(&mut self) {
        let (tx, ty) = self.karte.treibt;
        let Some(k) = self.kamera.as_ref().filter(|_| (tx, ty) != (0.0, 0.0) && self.am_ziel == 0) else { return };
        let (links, oben) = (k.neu.0.floor() as i32, k.neu.1.floor() as i32);
        let (rechts, unten) = (links + k.wie.0 as i32, oben + k.wie.1 as i32);
        for p in 0..self.f.len() {
            let f = &mut self.f[p];
            if f.tot() { continue; }
            let weg = if tx == 0.0 { 0 } else { (links - f.x).max(0) + (rechts - f.x - f.w).min(0) };
            if weg != 0 {
                f.griff = None;
                if f.seil.is_some() { f.seil_lassen((0.0, 0.0)); }
                f.geh_x(&self.w, weg, f.boden);
            }
            let platt = tx != 0.0 && (f.x + f.w <= links || f.x >= rechts);
            if platt || (ty < 0.0 && f.y >= unten) || (ty > 0.0 && f.fuss() <= oben) {
                let mut m = if platt { vec!["crush"] } else { vec![] };
                f.sterben(&mut m);
                self.melden_figur(p, m);
            }
        }
    }

    fn stachelt(&self, p: usize) -> bool {
        let (x, y, w, h) = self.f[p].koerper();
        self.w.beruehrt(Art::Stacheln, x + 2, y, (w - 4).max(1), h, self.w.t / 2)
    }

    fn platten(&mut self) {
        for n in 0..self.w.platten.len() {
            let i = self.w.platten[n];
            if !self.w.dinge[i].da || self.fallen(i) { continue; }
            let (zx, zy) = self.w.ziel_der_platte(i);
            if let Some(t) = self.k.bauten[self.w.dinge[i].bau].takt {
                let d = &mut self.w.dinge[i];
                // Durchlaessig schiebt sie niemanden und nimmt niemanden mit.
                if d.offen { (d.x, d.y) = (zx, zy); }
                let (war, steg, r) = (d.offen, d.steg, (d.x, d.y, d.w, d.h));
                // Fest wird sie erst, wenn niemand mehr darin steckt.
                self.w.dinge[i].offen = t.stand(self.w.zeit).0 || (war && !steg && self.jemand_in(r, None));
            }
            loop {
                let d = &self.w.dinge[i];
                let (dx, dy) = ((zx - d.x).signum(), (zy - d.y).signum());
                if dx == 0 && dy == 0 { break; }
                if dx != 0 { self.schieben(i, dx, 0, &mut vec![]); }
                if dy != 0 { self.schieben(i, 0, dy, &mut vec![]); }
            }
        }
    }

    /// Eine Plattform oder Kiste um ein Pixel: wer daraufsteht, faehrt mit, wer
    /// im Weg ist, wird geschoben. Sie selbst zaehlt dabei nicht als Wand.
    pub fn schieben(&mut self, i: usize, dx: i32, dy: i32, war: War) {
        let d = &self.w.dinge[i];
        let steg = d.steg;
        let auf = |x: i32, w: i32, fuss: i32| d.traegt(x, w, fuss);
        let drauf = |f: &Figur| !f.tot()
            && ((f.boden && f.vy >= 0.0 && auf(f.x, f.w, f.fuss())) || f.griff.is_some_and(|(x, y)| d.trifft(x, y, 1, 1)));
        let mut held = [false; MAX_SPIELER];
        for (da, f) in held.iter_mut().zip(&self.f) { *da = drauf(f); }
        let mit: Vec<usize> = self.w.wesen.iter().copied().filter(|&j| geht_er(self, j) && self.w.dinge[j].leib.as_ref().is_some_and(|l| drauf(l)))
            .chain(self.w.kisten.iter().copied().filter(|&j| { let k = &self.w.dinge[j]; j != i && k.da && auf(k.x, k.w, k.y + k.h) }))
            .collect();
        let d = &mut self.w.dinge[i];
        d.x += dx;
        d.y += dy;
        // Mitfahren einmal je Pixel; wer im Weg steht, muss immer weichen.
        let soll = |s: &Spiel, l: &Figur, faehrt: bool| !l.tot() && (faehrt || (!steg && s.w.dinge[i].trifft(l.x, l.y, l.w, l.h)));
        for p in 0..self.f.len() {
            let f = &self.f[p];
            if !soll(self, f, held[p] && !war.contains(&(HELD - p))) { continue; }
            war.push(HELD - p);
            self.davor((f.x + dx, f.y + dy, f.w, f.h), dx, dy, war);
            if mitnehmen(&mut self.w, &mut self.f[p], i, held[p], dx, dy) {
                let mut m = vec!["crush"];
                self.f[p].sterben(&mut m);
                self.melden_figur(p, m);
            }
        }
        for n in 0..self.w.wesen.len() {
            let j = self.w.wesen[n];
            if !geht_er(self, j) { continue; }
            let Some(mut l) = self.w.dinge[j].leib.take() else { continue };
            let platt = soll(self, &l, mit.contains(&j) && !war.contains(&j)) && {
                war.push(j);
                self.davor((l.x + dx, l.y + dy, l.w, l.h), dx, dy, war);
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
            if !war.contains(&j) && (mit.contains(&j) || stoesst(self)) { self.ruecken(j, dx, dy, Some(i), war); }
            if stoesst(self) {
                self.verlieren(j);
                self.melden_ding("break", j);
            }
        }
    }

    /// Kisten, die in diesem Rechteck stehen, ruecken weiter.
    fn davor(&mut self, (x, y, w, h): (i32, i32, i32, i32), dx: i32, dy: i32, war: War) {
        for n in 0..self.w.kisten.len() {
            let j = self.w.kisten[n];
            let d = &self.w.dinge[j];
            if d.da && d.trifft(x, y, w, h) && !war.contains(&j) { self.ruecken(j, dx, dy, None, war); }
        }
    }

    /// Eine Kiste um ein Pixel, wenn dort Platz ist; `von` schiebt sie.
    fn ruecken(&mut self, j: usize, dx: i32, dy: i32, von: Option<usize>, war: War) {
        if war.len() >= MAX_MIT { return; }
        war.push(j);
        // Was schon faellt, schiebt keiner: sonst rutschte sie ueber ein Loch
        // hinweg, das genau so breit ist wie sie.
        if von.is_none() && dx != 0 && !self.liegt(j) { return; }
        let d = &self.w.dinge[j];
        let (x, y, w, h) = (d.x, d.y, d.w, d.h);
        if self.sanft && dx != 0 && self.f.iter().any(|f| f.in_rechteck((x + dx, y, w, h))) { return; }
        self.davor((x + dx, y + dy, w, h), dx, dy, war);
        self.w.ohne = [von, Some(j)];
        let zu = self.w.fest(x + dx, y + dy, w, h) || (dy > 0 && self.w.steg_auf(x, w, y + h));
        self.w.ohne = [None; 2];
        if !zu { self.schieben(j, dx, dy, war); }
    }

    /// Die Kiste, gegen die sich ein Spieler stemmt, und wohin.
    fn stemmt_an(&self, p: usize) -> Option<(usize, i32)> {
        let f = &self.f[p];
        let s = f.stemmt();
        if s == 0 || f.k.push <= 0.0 { return None; }
        self.w.kisten.iter().copied().find(|&j| { let d = &self.w.dinge[j]; d.da && d.trifft(f.x + s, f.y, f.w, f.h) }).map(|j| (j, s))
    }

    /// Wer sich gegen eine Kiste stemmt, geht mit ihr; mehrere gehen zusammen,
    /// das Tempo gibt der erste an.
    fn druecken(&mut self, p: usize) {
        let an = self.stemmt_an(p);
        let Some((_, s)) = an else { self.f[p].schub = 0.0; return };
        let f = &mut self.f[p];
        if matches!(f.zustand, Zustand::Steht | Zustand::Laeuft) { f.zustand = Zustand::Schiebt; }
        if (0..p).any(|q| self.stemmt_an(q) == an) { return; }
        let f = &mut self.f[p];
        let tempo = f.k.push;
        f.schub += tempo * DT;
        if f.schub < 1.0 { return; }
        f.schub -= 1.0;
        let r = (f.x + s, f.y, f.w, f.h);
        let mit: Vec<usize> = (p..self.f.len()).filter(|&q| self.stemmt_an(q) == an).collect();
        self.sanft = true;
        self.davor(r, s, 0, &mut vec![]);
        self.sanft = false;
        // Auf Eis genuegt ein Schubs.
        if let Some((j, _)) = an.filter(|a| self.auf_eis(a.0)) {
            let v = &mut self.w.dinge[j].v.0;
            if *v * (s as f64) < tempo { *v = s as f64 * tempo; }
        }
        for q in mit { self.f[q].geh_x(&self.w, s, true); }
    }

    fn beruehren(&mut self, p: usize) {
        let (x, y, b, h) = self.f[p].koerper();
        let (bit, wer) = (1 << p, p as i64);
        let mut wind = (0.0, 0.0);
        for i in 0..self.w.dinge.len() {
            let d = &mut self.w.dinge[i];
            if !d.da || d.sorte.fest() || d.sorte == Sorte::Schuss { continue; }
            let trifft = d.trifft(x, y, b, h);
            let neu = trifft && d.drin & bit == 0;
            d.drin = if trifft { d.drin | bit } else { d.drin & !bit };
            match d.sorte {
                Sorte::Gegner if trifft => {
                    self.begegnen(p, i, neu);
                    if self.f[p].tot() { return; }
                }
                Sorte::Gegenstand if neu && d.streut + crate::streuen::SPERRE > crate::streuen::LEBEN => d.drin &= !bit,
                Sorte::Gegenstand if neu => self.aufnehmen(p, i),
                Sorte::Marke => {
                    let bau = &self.k.bauten[d.bau];
                    if trifft && bau.luft { self.f[p].atem = 0.0; }
                    if trifft { wind = (wind.0 + bau.wind.0, wind.1 + bau.wind.1); }
                    if let Some((ziel, taste)) = bau.leitet {
                        let f = &self.f[p];
                        let will = match taste {
                            0 => neu,
                            -1 | 1 => trifft && f.boden && f.tor_frei && f.ein.y * taste as f64 > 0.5,
                            _ => trifft && f.boden && f.tor_frei_x && f.ein.x * taste.signum() as f64 > 0.5,
                        };
                        if will && bau.rohr > 0.0 {
                            let zeit = bau.rohr;
                            self.einsteigen(p, i, ziel, zeit);
                            return;
                        }
                        if will && self.durchs_tor(p, i, ziel) { return; }
                    }
                    let bau = &self.k.bauten[self.w.dinge[i].bau];
                    if bau.wurf != (0.0, 0.0) {
                        if neu {
                            self.f[p].schleudern(bau.wurf);
                            self.melden_von("spring", i, wer);
                        }
                        continue;
                    }
                    if bau.feder > 0.0 {
                        if trifft && self.f[p].vy >= 0.0 {
                            self.f[p].federn(bau.feder);
                            self.melden_von("spring", i, wer);
                        }
                        continue;
                    }
                    if let Some((Schalt::Halten, tuer)) = bau.schaltet {
                        let frist = bau.frist;
                        let drauf = self.gedrueckt(i);
                        let d = &mut self.w.dinge[i];
                        if drauf { d.uhr = frist; }
                        let an = drauf || (d.an && d.uhr > 0);
                        if an != self.w.dinge[i].an {
                            self.w.dinge[i].an = an;
                            self.schalten(Schalt::Halten, tuer);
                            self.melden_ding("switch", i);
                        }
                    }
                    if neu && self.k.bauten[self.w.dinge[i].bau].kanone.is_some() && self.kanone_laden(p, i) {
                        self.betreten(p, i);
                        return;
                    }
                    if neu { self.betreten(p, i); }
                }
                _ => {}
            }
        }
        self.f[p].wind = wind;
        let ziel = self.w.beruehrt(Art::Ziel, x, y, b, h, 0);
        if !ziel || self.am_ziel & bit != 0 { return; }
        self.melden(Ereignis { art: "goal", ding: -1, wer, x: x as f64 + b as f64 / 2.0, y: (y + h) as f64, n: 0 });
        self.am_ziel |= bit;
        self.geschafft.insert(self.karte.name.to_lowercase());
    }

    /// Von Tor `i` zum naechsten Ding `ziel` im Level. `false`, wenn es dort nicht
    /// hinausgeht.
    pub fn durchs_tor(&mut self, p: usize, i: usize, ziel: usize) -> bool {
        let n = self.w.dinge.len();
        let da = |j: &usize| { let d = &self.w.dinge[*j]; d.da && d.bau == ziel };
        let Some(j) = (i + 1..n).chain(0..i).find(da) else { return false };
        let d = &self.w.dinge[j];
        if !self.versetzen(p, d.x + d.w / 2, d.y + d.h) { return false; }
        (self.f[p].tor_frei, self.f[p].tor_frei_x) = (false, false);
        // Wer ankommt, geht nicht gleich weiter.
        if self.k.bauten[ziel].leitet.is_some() { self.w.dinge[j].drin |= 1 << p; }
        self.melden_von("warp", i, p as i64);
        true
    }

    fn aufnehmen(&mut self, p: usize, i: usize) {
        if self.k.bauten[self.w.dinge[i].bau].reitet {
            self.aufsteigen(p, i);
            return;
        }
        self.entfernen(i);
        if let Some((name, n)) = &self.k.bauten[self.w.dinge[i].bau].gibt {
            let z = self.zaehler.entry(name.to_lowercase()).or_insert(0);
            *z = z.saturating_add(*n);
        }
        let bau = &self.k.bauten[self.w.dinge[i].bau];
        let f = &mut self.f[p];
        f.leben = f.leben.saturating_add(bau.heilt).min(f.k.health as i64);
        f.sicher = f.sicher.max(bau.schutz);
        for k in bau.kraefte.clone() { self.staerken(&k); }
        self.melden_von("item", i, p as i64);
    }

    fn betreten(&mut self, p: usize, i: usize) {
        let d = &mut self.w.dinge[i];
        let bau = &self.k.bauten[d.bau];
        let erstmals = !d.an;
        match bau.schaltet {
            Some((Schalt::Um, _)) => d.an = !d.an,
            Some((Schalt::Halten, _)) => {}
            _ => (d.an, d.uhr) = (true, bau.frist),
        }
        let (speichert, schaltet, frist) = (bau.speicher, bau.schaltet, bau.frist);
        if speichert {
            // Die Marke kann halb in der Wand stehen, die Figur nicht.
            let (gb, gh) = self.k.gross;
            let (sx, sy) = (d.x + d.w / 2, d.y + d.h);
            self.start = if self.w.fest(sx - gb / 2, sy - gh, gb, gh) { (self.f[p].mitte(), self.f[p].fuss()) } else { (sx, sy) };
        }
        self.melden_von("enter", i, p as i64);
        if speichert && erstmals { self.melden_von("checkpoint", i, p as i64); }
        match schaltet {
            Some((s @ Schalt::Um, tuer)) => self.schalten(s, tuer),
            Some((s @ Schalt::Auf, tuer)) if erstmals || frist > 0 => self.schalten(s, tuer),
            _ => return,
        }
        self.melden_von("switch", i, p as i64);
    }
}

pub fn geht_er(s: &Spiel, j: usize) -> bool { let d = &s.w.dinge[j]; d.da && !s.k.bauten[d.bau].fliegt }

/// Einen Koerper mit der Plattform `i` bewegen. Liefert, ob er zerquetscht ist.
fn mitnehmen(w: &mut Welt, f: &mut Figur, i: usize, drauf: bool, dx: i32, dy: i32) -> bool {
    w.ohne = [Some(i), None];
    if dx != 0 { f.geh_x(w, dx, false); } else { f.geh_y(w, dy); }
    if let Some((x, y)) = f.griff.filter(|_| drauf) { f.griff = Some((x + dx, y + dy)); }
    w.ohne = [None; 2];
    let d = &w.dinge[i];
    !d.steg && d.trifft(f.x, f.y, f.w, f.h)
}
