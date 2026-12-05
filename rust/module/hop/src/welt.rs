//! Die Welt eines Levels: Kacheln und Dinge, alles auf ganzen Pixeln.
//!
//! Zwei Fragen traegt das ganze Modul: `fest` (steckt dieses Rechteck in
//! etwas Festem?) und `steg_auf` (liegt eine Flaeche zum Durchspringen genau
//! unter diesen Fuessen?). Bewegt wird Pixel fuer Pixel, siehe figur.rs.

use crate::figur::Figur;
use crate::kriechen::Seite;
use crate::sprache::W;

/// Innen rechnet alles mit 120 Schritten je Sekunde.
pub const JE_SEKUNDE: f64 = 120.0;
pub const DT: f64 = 1.0 / JE_SEKUNDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Leer,
    Fest,
    /// 45 Grad, steigt nach rechts bzw. nach links.
    Auf,
    Ab,
    /// Halb so steil, ueber zwei Kacheln.
    AufTief,
    AufHoch,
    AbHoch,
    AbTief,
    /// Zum Durchspringen.
    Steg,
    StegAuf,
    StegAb,
    Leiter,
    Wasser,
    Stacheln,
    Eis,
    BandLinks,
    BandRechts,
    Ziel,
    /// Ein Viertel so steil, ueber vier Kacheln; die Zahl ist das Viertel der
    /// Hoehe, auf dem die Kachel anfaengt (0 = unten).
    AufFlach(u8),
    AbFlach(u8),
    /// Doppelt so steil, ueber zwei Kacheln uebereinander (0 = die untere).
    /// Zu steil zum Hinaufgehen: Wer darauf steht, rutscht hinunter.
    SteilAuf(u8),
    SteilAb(u8),
}

/// Name in Datei und Befehl, Art, festes Zeichen der Karte (`\0` = keins).
pub const ARTEN: [(&str, Art, char); 30] = [
    ("empty", Art::Leer, '.'),
    ("solid", Art::Fest, '#'),
    ("slope_up", Art::Auf, '/'),
    ("slope_down", Art::Ab, '\\'),
    ("slope_up_low", Art::AufTief, '\0'),
    ("slope_up_high", Art::AufHoch, '\0'),
    ("slope_down_high", Art::AbHoch, '\0'),
    ("slope_down_low", Art::AbTief, '\0'),
    ("bridge", Art::Steg, '='),
    ("bridge_up", Art::StegAuf, '\0'),
    ("bridge_down", Art::StegAb, '\0'),
    ("ladder", Art::Leiter, 'H'),
    ("water", Art::Wasser, '~'),
    ("spikes", Art::Stacheln, '^'),
    ("ice", Art::Eis, '\0'),
    ("belt_left", Art::BandLinks, '\0'),
    ("belt_right", Art::BandRechts, '\0'),
    ("goal", Art::Ziel, '>'),
    ("slope_up_flat1", Art::AufFlach(0), '\0'),
    ("slope_up_flat2", Art::AufFlach(1), '\0'),
    ("slope_up_flat3", Art::AufFlach(2), '\0'),
    ("slope_up_flat4", Art::AufFlach(3), '\0'),
    ("slope_down_flat4", Art::AbFlach(3), '\0'),
    ("slope_down_flat3", Art::AbFlach(2), '\0'),
    ("slope_down_flat2", Art::AbFlach(1), '\0'),
    ("slope_down_flat1", Art::AbFlach(0), '\0'),
    ("steep_up_low", Art::SteilAuf(0), '\0'),
    ("steep_up_high", Art::SteilAuf(1), '\0'),
    ("steep_down_high", Art::SteilAb(1), '\0'),
    ("steep_down_low", Art::SteilAb(0), '\0'),
];

impl Art {
    pub fn aus(name: &str) -> Option<Art> {
        let n = name.to_lowercase();
        ARTEN.iter().find(|a| a.0 == n).map(|a| a.1)
    }

    pub fn name(self) -> &'static str { ARTEN.iter().find(|a| a.1 == self).unwrap().0 }

    /// Wie hoch die Kachel in Spalte `c` fest ist, von unten gezaehlt.
    fn hoehe(self, c: i32, t: i32) -> i32 {
        match self {
            Art::Fest | Art::Eis | Art::BandLinks | Art::BandRechts => t,
            Art::Auf => c + 1,
            Art::Ab => t - c,
            Art::AufTief => c / 2 + 1,
            Art::AufHoch => t / 2 + c / 2 + 1,
            Art::AbHoch => t / 2 + (t - 1 - c) / 2 + 1,
            Art::AbTief => (t - 1 - c) / 2 + 1,
            Art::AufFlach(k) => k as i32 * t / 4 + c / 4 + 1,
            Art::AbFlach(k) => k as i32 * t / 4 + (t - 1 - c) / 4 + 1,
            Art::SteilAuf(k) => (2 * (c + 1) - k as i32 * t).clamp(0, t),
            Art::SteilAb(k) => (2 * (t - c) - k as i32 * t).clamp(0, t),
            _ => 0,
        }
    }

    /// Wie stark es auf ihr bergab zieht, nach rechts positiv (Anteil der Schwere).
    pub fn hang(self) -> f64 {
        match self {
            Art::Auf | Art::StegAuf => -0.5,
            Art::Ab | Art::StegAb => 0.5,
            Art::AufTief | Art::AufHoch => -0.4,
            Art::AbHoch | Art::AbTief => 0.4,
            Art::AufFlach(_) => -0.25,
            Art::AbFlach(_) => 0.25,
            Art::SteilAuf(_) => -0.9,
            Art::SteilAb(_) => 0.9,
            _ => 0.0,
        }
    }

    pub fn schraeg(self) -> bool {
        matches!(self, Art::Auf | Art::Ab | Art::AufTief | Art::AufHoch | Art::AbHoch | Art::AbTief | Art::StegAuf | Art::StegAb
            | Art::AufFlach(_) | Art::AbFlach(_) | Art::SteilAuf(_) | Art::SteilAb(_))
    }

    /// Links und rechts vertauscht (gespiegelte Kacheln aus Tiled).
    pub fn gespiegelt(self) -> Art {
        match self {
            Art::Auf => Art::Ab,
            Art::Ab => Art::Auf,
            Art::AufTief => Art::AbTief,
            Art::AbTief => Art::AufTief,
            Art::AufHoch => Art::AbHoch,
            Art::AbHoch => Art::AufHoch,
            Art::StegAuf => Art::StegAb,
            Art::StegAb => Art::StegAuf,
            Art::BandLinks => Art::BandRechts,
            Art::BandRechts => Art::BandLinks,
            Art::AufFlach(k) => Art::AbFlach(k),
            Art::AbFlach(k) => Art::AufFlach(k),
            Art::SteilAuf(k) => Art::SteilAb(k),
            Art::SteilAb(k) => Art::SteilAuf(k),
            a => a,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kachel {
    pub art: Art,
    /// Zum Zeichnen: das Zeichen der Karte (Unicode) oder die GID aus Tiled.
    pub bild: i64,
    /// Was ihr zu vollem Halt fehlt, in Prozent.
    pub glatt: u8,
}

impl Kachel {
    /// So glatt, wie diese Art von sich aus ist.
    pub fn neu(art: Art, bild: i64) -> Kachel { Kachel { art, bild, glatt: if art == Art::Eis { 88 } else { 0 } } }
}

/// Aus einem Halt von 0 bis 1.
pub fn glatt(halt: f64) -> u8 { 100 - (halt * 100.0).round() as u8 }

/// Eine Plattform, die im Wechsel fest und durchlaessig ist, in Schritten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Takt {
    pub fest: u32,
    pub weg: u32,
    /// So viel spaeter faengt sie damit an; vorher laeuft schon der Takt davor.
    pub ab: u32,
}

impl Takt {
    /// Ist sie nach `t` Schritten durchlaessig, und wie lange bleibt es so?
    pub fn stand(&self, t: u64) -> (bool, u64) {
        let (fest, um) = (self.fest as u64, self.fest as u64 + self.weg as u64);
        let r = (t + um - self.ab as u64 % um) % um;
        if r < fest { (false, fest - r) } else { (true, um - r) }
    }
}

/// Der Weg einer Plattform, Zeiten in Schritten.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fahrt {
    /// Die Ecken ab ihrem Platz im Level, ohne ihn.
    ecken: Vec<(f64, f64)>,
    /// Von der letzten Ecke geht es zum Anfang, nicht denselben Weg zurueck.
    kreis: bool,
    pub dauer: f64,
    pub pause: f64,
    /// Je Stueck: Anfang, Ende und bis zu welchem Anteil des Wegs es reicht.
    stuecke: Vec<((f64, f64), (f64, f64), f64)>,
}

impl Fahrt {
    pub fn neu(dauer: f64) -> Fahrt { Fahrt { dauer, ..Default::default() } }

    /// Noch ein Stueck Weg, vom Ende des vorigen aus.
    pub fn weiter(&mut self, dx: f64, dy: f64) {
        let (x, y) = self.ecken.last().copied().unwrap_or_default();
        self.ecken.push((x + dx, y + dy));
        self.messen();
    }

    pub fn schliessen(&mut self) {
        self.kreis = true;
        self.messen();
    }

    fn messen(&mut self) {
        let mut bis = 0.0;
        let mut von = (0.0, 0.0);
        self.stuecke.clear();
        for &p in self.ecken.iter().chain(self.kreis.then_some(&(0.0, 0.0))) {
            let (dx, dy): (f64, f64) = (p.0 - von.0, p.1 - von.1);
            let lang = (dx * dx + dy * dy).sqrt();
            if lang == 0.0 { continue; }
            bis += lang;
            self.stuecke.push((von, p, bis));
            von = p;
        }
        for s in &mut self.stuecke { s.2 /= bis; }
    }

    /// Anteil des Wegs (0 bis 1) und Richtung (-1, 0, 1) nach `t` Schritten.
    fn anteil(&self, t: u64) -> (f64, f64) {
        let halb = self.dauer + self.pause;
        let r = (t as f64) % if self.kreis { halb } else { 2.0 * halb };
        if r < self.dauer { (r / self.dauer, 1.0) }
        else if r < halb { (1.0, 0.0) }
        else if r < halb + self.dauer { (1.0 - (r - halb) / self.dauer, -1.0) }
        else { (0.0, 0.0) }
    }

    /// Wo sie nach `t` Schritten ist und wie viele Pixel sie je Schritt faehrt.
    fn stand(&self, t: u64) -> ((f64, f64), (f64, f64)) {
        let (teil, richtung) = self.anteil(t);
        let Some(i) = self.stuecke.iter().position(|s| teil <= s.2).or(self.stuecke.len().checked_sub(1)) else { return Default::default() };
        let (a, b, bis) = self.stuecke[i];
        let von = if i > 0 { self.stuecke[i - 1].2 } else { 0.0 };
        let u = ((teil - von) / (bis - von)).min(1.0);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let v = richtung / (self.dauer * (bis - von));
        ((a.0 + dx * u, a.1 + dy * u), (dx * v, dy * v))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sorte {
    #[default]
    Gegenstand,
    Marke,
    Plattform,
    Gegner,
    Schuss,
    Tuer,
    Block,
    Kiste,
    Seil,
}

impl Sorte {
    /// Steht man darauf und stoesst man daran?
    pub fn fest(self) -> bool { matches!(self, Sorte::Plattform | Sorte::Tuer | Sorte::Block | Sorte::Kiste) }
}

/// Ein Ding im Level.
#[derive(Clone, Debug)]
pub struct Ding {
    /// Welcher Kopf der Datei (`item`, `enemy` ...).
    pub bau: usize,
    pub sorte: Sorte,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Wo es im Level steht (eine Plattform faehrt von hier aus).
    pub x0: i32,
    pub y0: i32,
    /// Vorige und jetzige Lage zum Zeichnen (Mitte der Unterkante).
    pub alt: (f64, f64),
    pub neu: (f64, f64),
    pub da: bool,
    /// Eine Kiste, die jemand traegt; sie ist dann nicht `da`.
    pub getragen: bool,
    /// Eine Marke: schon betreten. Ein Block: er broeckelt. Ein Gegner: im
    /// Sprung. Eine Plattform: sie faellt gleich. Eine Kiste, die weg ist: sie kommt an ihren Platz zurueck.
    pub an: bool,
    /// Die Figur beruehrt es gerade.
    pub drin: u8,
    /// Zum Durchspringen.
    pub steg: bool,
    /// Wie eine Kachel.
    pub glatt: u8,
    pub fahrt: Option<Fahrt>,
    /// Eine Gondel an einem Riesenrad.
    pub rad: Option<crate::rad::Rad>,
    /// Eine Tuer: ist sie offen, und soll sie es sein? Eine Plattform ist
    /// `offen`, solange man hindurchkommt.
    pub offen: bool,
    pub soll: bool,
    /// Ein Gegner bewegt sich mit dem Koerper der Figur.
    pub leib: Option<Box<Figur>>,
    /// Schuss und Kiste: Geschwindigkeit und der Rest unter einem Pixel. Seil:
    /// wie schnell sein Ende ist und wie weit es aus der Ruhe ist.
    pub v: (f64, f64),
    pub r: (f64, f64),
    /// Ein Gegner mit `crawl`: an welcher Seite er gerade haftet.
    pub haftet: Seite,
    /// Ein Gegner steckt in seinem Panzer: 0 = er liegt, sonst rutscht er dorthin.
    pub panzer: Option<i32>,
    /// Ein Gegner in einer spaeteren Phase: was er im Level ist, und wie gross.
    pub urform: Option<(usize, i32, i32)>,
    /// Bis zu diesem Schritt trifft ihn nichts, auch kein Tritt.
    pub gefeit: u64,
    /// Ein Gegner rief ihn.
    pub gerufen: bool,
    /// So lange rief er selbst keinen.
    pub ruf: u32,
    /// Schritte: Sprung, Broeckeln oder Alter; und bis zum naechsten Schuss oder
    /// wie lange der Panzer schon liegt.
    pub uhr: u32,
    pub lade: u32,
    /// Im Spiel dazugekommen, und seit wann es weg ist.
    pub frisch: bool,
    pub weg: u64,
    /// Ein verstreuter Gegenstand: so viele Schritte bleibt er noch.
    pub streut: u32,
    /// Das Seil eines Enterhakens.
    pub geworfen: bool,
    /// Eine Wippe: wie weit sie gekippt ist (Grad, positiv = rechts tiefer),
    /// und wie steil das ist (Pixel je Pixel).
    pub neigung: f64,
    pub steigung: f64,
    /// Mit HOP_THING_SET geaenderte eigene Werte.
    pub werte: Vec<(String, W)>,
}

impl Ding {
    pub fn trifft(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if !(x < self.x + self.w && self.x < x + w) { return false; }
        let (oben, unten) = self.oben_unten(x, w);
        y < unten + self.h && oben < y + h
    }

    /// Die Oberkante ueber der Spalte `px`; eine Wippe dreht sich um ihre Mitte.
    pub fn oben_bei(&self, px: i32) -> i32 {
        if self.steigung == 0.0 { return self.y; }
        self.y + (self.steigung * (px as f64 + 0.5 - (self.x as f64 + self.w as f64 / 2.0))).round() as i32
    }

    /// Die hoechste und die tiefste Oberkante ueber `x..x+w`. Bis 45 Grad
    /// liegen dazwischen alle Hoehen: jede Spalte steigt hoechstens ein Pixel.
    pub fn oben_unten(&self, x: i32, w: i32) -> (i32, i32) {
        if self.steigung == 0.0 { return (self.y, self.y); }
        let (a, b) = (self.oben_bei(x.max(self.x)), self.oben_bei((x + w).min(self.x + self.w) - 1));
        (a.min(b), a.max(b))
    }

    /// Steht, was bei `x..x+w` mit den Fuessen auf `fuss` ist, hierauf?
    pub fn traegt(&self, x: i32, w: i32, fuss: i32) -> bool {
        x < self.x + self.w && self.x < x + w && self.oben_unten(x, w).0 == fuss
    }

    /// Kippen: die Steigung kommt aus dem Winkel, mit dem Kreis der Raeder.
    pub fn neigen(&mut self, grad: f64) {
        self.neigung = grad;
        let (c, s) = crate::rad::kreis(grad / 360.0);
        self.steigung = if grad == 0.0 { 0.0 } else { s / c };
    }

    fn im_weg(&self) -> bool { self.da && !self.offen }
}

#[derive(Clone, Debug, Default)]
pub struct Welt {
    pub breite: i32,
    pub hoehe: i32,
    /// Kachelgroesse in Pixeln, gerade.
    pub t: i32,
    pub kacheln: Vec<Kachel>,
    pub dinge: Vec<Ding>,
    /// Nummern der festen Dinge (die Bewegung fragt nur sie), darunter der
    /// Kisten, und der Gegner.
    pub platten: Vec<usize>,
    pub kisten: Vec<usize>,
    pub wesen: Vec<usize>,
    /// Diese festen Dinge zaehlen gerade nicht (sie schieben).
    pub ohne: [Option<usize>; 2],
    /// Schritte seit dem Start des Levels.
    pub zeit: u64,
    /// Der Wasserspiegel (`flood`).
    pub flut: crate::flut::Flut,
}

impl Welt {
    /// Die Kachel an einer Stelle. Links und rechts ist die Welt fest zu,
    /// oben und unten offen (unten faellt man hinaus).
    pub fn kachel(&self, tx: i32, ty: i32) -> Kachel {
        if tx < 0 || tx >= self.breite { Kachel::neu(Art::Fest, 0) }
        else if ty < 0 || ty >= self.hoehe { Kachel::neu(Art::Leer, 0) }
        else { self.kacheln[(ty * self.breite + tx) as usize] }
    }

    pub fn art(&self, tx: i32, ty: i32) -> Art { self.kachel(tx, ty).art }

    /// Die Art an einem Pixel. Unter dem Wasserspiegel ist, was leer ist, Wasser.
    pub fn art_bei(&self, x: i32, y: i32) -> Art {
        let a = self.art(x.div_euclid(self.t), y.div_euclid(self.t));
        if a == Art::Leer && y >= self.flut.y { Art::Wasser } else { a }
    }

    pub fn kacheln_fest(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let t = self.t;
        for ty in y.div_euclid(t)..=(y + h - 1).div_euclid(t) {
            for tx in x.div_euclid(t)..=(x + w - 1).div_euclid(t) {
                let a = self.art(tx, ty);
                let l = (x - tx * t).max(0);
                let r = (x + w - 1 - tx * t).min(t - 1);
                // Schraegen steigen gleichmaessig: die hoechste Stelle liegt
                // an einem der beiden Raender.
                let fest = a.hoehe(l, t).max(a.hoehe(r, t));
                if fest > 0 && (y + h).min((ty + 1) * t) - ty * t > t - fest { return true; }
            }
        }
        false
    }

    /// Steckt das Rechteck in etwas Festem?
    pub fn fest(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.kacheln_fest(x, y, w, h)
            || self.platten.iter().any(|&i| {
                let d = &self.dinge[i];
                !d.steg && d.im_weg() && !self.ohne.contains(&Some(i)) && d.trifft(x, y, w, h)
            })
    }

    /// Liegt eine Flaeche zum Durchspringen genau auf Hoehe `fuss` unter
    /// `x..x+w`? Das obere Ende einer Leiter ist auch eine.
    pub fn steg_auf(&self, x: i32, w: i32, fuss: i32) -> bool {
        self.kachel_steg(x, w, fuss) || self.platten.iter().any(|&i| {
            let d = &self.dinge[i];
            d.steg && d.im_weg() && !self.ohne.contains(&Some(i)) && d.traegt(x, w, fuss)
        })
    }

    fn kachel_steg(&self, x: i32, w: i32, fuss: i32) -> bool {
        let t = self.t;
        let ty = fuss.div_euclid(t);
        let o = fuss - ty * t;
        for tx in x.div_euclid(t)..=(x + w - 1).div_euclid(t) {
            let l = (x - tx * t).max(0);
            let r = (x + w - 1 - tx * t).min(t - 1);
            let ja = match self.art(tx, ty) {
                Art::Steg => o == 0,
                Art::Leiter => o == 0 && self.art(tx, ty - 1) != Art::Leiter,
                Art::StegAuf => (l..=r).contains(&(t - 1 - o)),
                Art::StegAb => (l..=r).contains(&o),
                _ => false,
            };
            if ja { return true; }
        }
        false
    }

    /// Die Kachel, auf der diese Fuesse stehen: die unter der Mitte, sonst die
    /// unter einer Ecke (auf einer Schraege traegt nur eine).
    fn kachel_unter(&self, x: i32, w: i32, fuss: i32) -> Option<Kachel> {
        [x + w / 2, x, x + w - 1].into_iter()
            .find(|&x| self.kacheln_fest(x, fuss, 1, 1) || self.kachel_steg(x, 1, fuss))
            .map(|x| self.kachel(x.div_euclid(self.t), fuss.div_euclid(self.t)))
    }

    /// Worauf das steht und wie gut es dort haelt (0 bis 1).
    pub fn halt_unter(&self, x: i32, w: i32, fuss: i32) -> (Art, f64) {
        let k = self.kachel_unter(x, w, fuss);
        let glatt = k.map(|k| k.glatt).or_else(|| self.platte_unter(x, w, fuss).map(|i| self.dinge[i].glatt)).unwrap_or(0);
        let art = k.map_or(Art::Leer, |k| k.art);
        // Auf einer steilen Schraege haelt nichts.
        (art, if matches!(art, Art::SteilAuf(_) | Art::SteilAb(_)) { 0.0 } else { 1.0 - glatt as f64 / 100.0 })
    }

    /// Die Plattform, auf der diese Fuesse stehen.
    pub fn platte_unter(&self, x: i32, w: i32, fuss: i32) -> Option<usize> {
        self.platten.iter().copied().find(|&i| {
            let d = &self.dinge[i];
            d.im_weg() && d.traegt(x, w, fuss)
        })
    }

    /// Eine Stelle an einem festen Ding in diesem Rechteck; `None`, wenn dort auch
    /// eine Kachel haelt.
    pub fn mitnehmer(&self, (x, y, w, h): (i32, i32, i32, i32)) -> Option<(i32, i32)> {
        if self.kacheln_fest(x, y, w, h) { return None; }
        let d = self.platten.iter().map(|&i| &self.dinge[i]).find(|d| !d.steg && d.im_weg() && d.trifft(x, y, w, h))?;
        Some((x.max(d.x), y.max(d.y)))
    }

    /// Ihre Geschwindigkeit in Pixeln je Sekunde.
    pub fn tempo(&self, i: usize) -> (f64, f64) {
        let d = &self.dinge[i];
        // Eine Kiste faehrt so schnell wie das, worauf sie steht.
        if d.sorte == Sorte::Kiste { return self.platte_unter(d.x, d.w, d.y + d.h).map_or((0.0, 0.0), |j| self.tempo(j)); }
        // Wer faellt, faehrt nicht mehr.
        match d.fahrt.as_ref().filter(|_| d.v.1 == 0.0) {
            Some(f) => {
                let v = f.stand(self.zeit).1;
                (v.0 * JE_SEKUNDE, v.1 * JE_SEKUNDE)
            }
            None => (0.0, 0.0),
        }
    }

    /// Wohin die Plattform im Schritt `zeit` gehoert.
    pub fn ziel_der_platte(&self, i: usize) -> (i32, i32) {
        let d = &self.dinge[i];
        if let Some(rad) = d.rad {
            let (x, y) = rad.stelle(self.zeit);
            return (x - d.w / 2, y);
        }
        match &d.fahrt {
            Some(f) => {
                let s = f.stand(self.zeit).0;
                (d.x0 + s.0.round() as i32, d.y0 + s.1.round() as i32)
            }
            None if d.sorte == Sorte::Kiste => (d.x, d.y),
            None => (d.x0, d.y0),
        }
    }

    /// Liegt unter dieser Spalte Boden, hoechstens `bis` Pixel tiefer?
    pub fn grund(&self, x: i32, fuss: i32, bis: i32) -> bool {
        self.fest(x, fuss, 1, bis + 1) || (0..=bis).any(|n| self.steg_auf(x, 1, fuss + n))
    }

    /// Beruehrt das Rechteck eine Kachel dieser Art? `oben` laesst so viele
    /// Pixel der Kachel frei (Stacheln fuellen nur die untere Haelfte).
    pub fn beruehrt(&self, art: Art, x: i32, y: i32, w: i32, h: i32, oben: i32) -> bool {
        let t = self.t;
        for ty in y.div_euclid(t)..=(y + h - 1).div_euclid(t) {
            if y + h <= ty * t + oben { continue; }
            for tx in x.div_euclid(t)..=(x + w - 1).div_euclid(t) {
                if self.art(tx, ty) == art { return true; }
            }
        }
        false
    }

    /// Wie tief unter `fuss` der Boden in Spalte `x` beginnt, hoechstens
    /// `bis` Pixel, und ob er schraeg ist. Nur zum Zeichnen.
    pub fn boden_unter(&self, x: i32, fuss: i32, bis: i32) -> Option<(i32, bool)> {
        (0..=bis).find(|n| self.kacheln_fest(x, fuss + n, 1, 1) || self.steg_auf(x, 1, fuss + n))
            .map(|n| (n, self.art_bei(x, fuss + n).schraeg()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schnelle_pruefung_wie_pixel_fuer_pixel() {
        let mut z = 88172645463325252u64;
        let mut n = |m: u64| { z ^= z << 13; z ^= z >> 7; z ^= z << 17; (z >> 11) % m };
        for t in [8, 16, 32] {
            let mut w = Welt { breite: 12, hoehe: 10, t, ..Default::default() };
            for _ in 0..120 { w.kacheln.push(Kachel::neu(ARTEN[n(ARTEN.len() as u64) as usize].1, 0)); }
            for _ in 0..4000 {
                let (x, y) = (n((12 * t + 40) as u64) as i32 - 20, n((10 * t) as u64) as i32 - 10);
                let (b, h) = (1 + n(30) as i32, 1 + n(40) as i32);
                let mut pixel = false;
                let mut steg = false;
                for px in x..x + b {
                    for py in y..y + h {
                        let a = w.art_bei(px, py);
                        pixel |= py.rem_euclid(t) >= t - a.hoehe(px.rem_euclid(t), t);
                    }
                    let (a, c, o) = (w.art_bei(px, y), px.rem_euclid(t), y.rem_euclid(t));
                    steg |= match a {
                        Art::Steg => o == 0,
                        Art::StegAuf => o == t - 1 - c,
                        Art::StegAb => o == c,
                        Art::Leiter => o == 0 && w.art_bei(px, y - 1) != Art::Leiter,
                        _ => false,
                    };
                }
                assert_eq!(w.fest(x, y, b, h), pixel, "fest {t} {x} {y} {b} {h}");
                assert_eq!(w.steg_auf(x, b, y), steg, "steg {t} {x} {y} {b}");
            }
        }
    }

    #[test]
    fn schraegen_gehen_ohne_stufe_ineinander_ueber() {
        for t in [8, 16, 32] {
            let mut h = vec![0];
            for a in [Art::AufTief, Art::AufHoch, Art::Fest] { h.extend((0..t).map(|c| a.hoehe(c, t))); }
            assert!(h.windows(2).all(|p| p[1] - p[0] == 0 || p[1] - p[0] == 1), "{h:?}");
            let runter: Vec<i32> = [Art::AbHoch, Art::AbTief].iter().flat_map(|a| (0..t).map(|c| a.hoehe(c, t))).collect();
            let mut rauf: Vec<i32> = [Art::AufTief, Art::AufHoch].iter().flat_map(|a| (0..t).map(|c| a.hoehe(c, t))).collect();
            rauf.reverse();
            assert_eq!(runter, rauf);
        }
        for (_, a, _) in ARTEN { assert_eq!(a.gespiegelt().gespiegelt(), a); }
    }

    /// Hoehen nebeneinanderliegender Kacheln, von links nach rechts.
    fn verlauf(arten: &[Art], t: i32) -> Vec<i32> { arten.iter().flat_map(|a| (0..t).map(move |c| a.hoehe(c, t))).collect() }

    #[test]
    fn flache_und_steile_schraegen_gehen_ineinander_ueber() {
        for t in [8, 10, 12, 16, 32] {
            // Flach: hoechstens ein Pixel je Spalte, vom Boden bis zur vollen Kachel.
            let mut h = vec![0];
            h.extend(verlauf(&[Art::AufFlach(0), Art::AufFlach(1), Art::AufFlach(2), Art::AufFlach(3), Art::Fest], t));
            assert!(h.windows(2).all(|p| (0..=1).contains(&(p[1] - p[0]))), "{t} {h:?}");
            let mut rauf = verlauf(&[Art::AufFlach(0), Art::AufFlach(1), Art::AufFlach(2), Art::AufFlach(3)], t);
            rauf.reverse();
            assert_eq!(verlauf(&[Art::AbFlach(3), Art::AbFlach(2), Art::AbFlach(1), Art::AbFlach(0)], t), rauf);
            // Steil: zwei Pixel je Spalte, unten und oben zusammen eine Rampe ueber zwei Kacheln.
            let unten = verlauf(&[Art::SteilAuf(0)], t);
            let oben = verlauf(&[Art::SteilAuf(1)], t);
            let ganz: Vec<i32> = unten.iter().zip(&oben).map(|(u, o)| u + o).collect();
            assert_eq!(ganz, (0..t).map(|c| 2 * (c + 1)).collect::<Vec<_>>(), "{t}");
            let mut ab = verlauf(&[Art::SteilAb(0)], t);
            ab.reverse();
            assert_eq!(ab, unten);
            // Gespiegelt heisst jede Schraege wie ihr Gegenstueck und steigt andersherum.
            for (name, a, _) in ARTEN.iter().filter(|a| a.0.contains("_up")) {
                assert_eq!(a.gespiegelt().name(), name.replace("_up", "_down"));
                assert!((0..t).all(|c| a.hoehe(c, t) == a.gespiegelt().hoehe(t - 1 - c, t)), "{name} {t}");
            }
        }
    }
}
