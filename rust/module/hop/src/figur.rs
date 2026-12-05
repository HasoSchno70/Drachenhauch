//! Die Figur: wie sie laeuft, springt, klettert, schwimmt -- und wie sie
//! sich Pixel fuer Pixel durch die Welt bewegt (Entwurf: docs/intern/
//! entwurf-modul-hop.md, „Bewegung in ganzen Pixeln“).

use crate::looping::Bahn;
use crate::welt::{Art, Welt, DT};

macro_rules! werte {
    ($($feld:ident = $vorgabe:expr, $von:expr, $bis:expr;)*) => {
        /// Was die Figur kann; die Namen sind die der Datei und von HOP_SET.
        #[derive(Clone, Debug, PartialEq)]
        pub struct Werte { $(pub $feld: f64),* }
        impl Default for Werte { fn default() -> Self { Werte { $($feld: $vorgabe),* } } }
        impl Werte {
            pub const NAMEN: &'static [&'static str] = &[$(stringify!($feld)),*];
            pub fn lesen(&self, name: &str) -> Option<f64> {
                match name { $(stringify!($feld) => Some(self.$feld),)* _ => None }
            }
            /// `None` = gibt es nicht, `Err` = die Grenzen.
            pub fn setzen(&mut self, name: &str, x: f64) -> Option<Result<(), (f64, f64)>> {
                match name {
                    $(stringify!($feld) => Some(if x >= $von && x <= $bis { self.$feld = x; Ok(()) } else { Err(($von, $bis)) }),)*
                    _ => None,
                }
            }
        }
    };
}

werte! {
    speed = 150.0, 0.0, 5000.0;
    run = 0.0, 0.0, 5000.0;
    accel = 1200.0, 1.0, 1e6;
    brake = 1600.0, 1.0, 1e6;
    air = 0.7, 0.0, 10.0;
    momentum = 0.0, 0.0, 5000.0;
    jump_height = 56.0, 1.0, 5000.0;
    jump_time = 340.0, 20.0, 10000.0;
    fall = 1.4, 0.1, 10.0;
    max_fall = 420.0, 1.0, 5000.0;
    cut = 3.0, 1.0, 20.0;
    coyote = 90.0, 0.0, 5000.0;
    buffer = 110.0, 0.0, 5000.0;
    air_jumps = 0.0, 0.0, 1000.0;
    glide = 0.0, 0.0, 5000.0;
    pound = 0.0, 0.0, 5000.0;
    wall_slide = 0.0, 0.0, 5000.0;
    wall_jump = 0.0, 0.0, 5000.0;
    ledge = 0.0, 0.0, 5000.0;
    dash = 0.0, 0.0, 5000.0;
    dash_time = 140.0, 10.0, 5000.0;
    duck = 0.0, 0.0, 500.0;
    roll = 0.0, 0.0, 500.0;
    spin = 0.0, 0.0, 5000.0;
    grow = 0.0, 0.0, 500.0;
    push = 50.0, 0.0, 120.0;
    climb = 80.0, 0.0, 5000.0;
    swim = 100.0, 0.0, 5000.0;
    grip = 0.0, 0.0, 1.0;
    breath = 0.0, 0.0, 1e6;
    belt = 60.0, 0.0, 5000.0;
    health = 1.0, 1.0, 1e6;
    safe = 1000.0, 0.0, 60000.0;
}

/// Was der Spieler gerade haelt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eingabe {
    pub x: f64,
    pub y: f64,
    pub sprung: bool,
    pub rennen: bool,
    pub dash: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zustand { Steht, Laeuft, Bremst, Springt, Faellt, Geduckt, Rutscht, Klettert, Schwimmt, Dash, Getroffen, Tot, Fliegt, Haengt, Schiebt, Schwingt, Gleitet, Stampft, Schlittert, Rollt, Spannt, Kanone, Rohr }

impl Zustand {
    pub fn name(self) -> &'static str {
        match self {
            Zustand::Steht => "idle",
            Zustand::Laeuft => "run",
            Zustand::Bremst => "brake",
            Zustand::Springt => "jump",
            Zustand::Faellt => "fall",
            Zustand::Geduckt => "duck",
            Zustand::Rutscht => "slide",
            Zustand::Klettert => "climb",
            Zustand::Schwimmt => "swim",
            Zustand::Dash => "dash",
            Zustand::Getroffen => "hurt",
            Zustand::Tot => "dead",
            Zustand::Fliegt => "fly",
            Zustand::Haengt => "hang",
            Zustand::Schiebt => "push",
            Zustand::Schwingt => "swing",
            Zustand::Gleitet => "glide",
            Zustand::Stampft => "pound",
            Zustand::Schlittert => "slip",
            Zustand::Rollt => "roll",
            Zustand::Spannt => "spin",
            Zustand::Kanone => "cannon",
            Zustand::Rohr => "pipe",
        }
    }
}

/// So weit weicht der Kopf einer Ecke aus, an die er im Sprung stoesst.
const ECKE: i32 = 4;
/// So lange faellt sie durch eine Flaeche zum Durchspringen (Sekunden).
const DURCH: f64 = 0.12;
/// So langsam hoert sie auf zu rollen, und so wenig bremst es sie, wenn sie
/// rollt oder schneller ist, als sie laeuft (Pixel je Sekunde im Quadrat).
const ROLL_ENDE: f64 = 25.0;
const ROLL_REIBUNG: f64 = 90.0;

/// Ein Reittier: welches Ding, wie hoch es ist, wie breit die Figur ohne es
/// war, und welche Werte sie vorher hatte.
#[derive(Clone, Debug)]
pub struct Ritt {
    pub ding: usize,
    pub h: i32,
    pub w: i32,
    pub sonst: Vec<(String, f64)>,
}

#[derive(Clone, Debug)]
pub struct Figur {
    pub k: Werte,
    /// Groesse im Stehen.
    pub gross: (i32, i32),
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Der Rest unter einem Pixel.
    pub rx: f64,
    pub ry: f64,
    pub vx: f64,
    pub vy: f64,
    pub blick: i32,
    pub boden: bool,
    pub leben: i64,
    pub zustand: Zustand,
    pub ein: Eingabe,
    /// Geschwindigkeit der Plattform oder des Bands, von dem sie absprang.
    trag: f64,
    puffer: f64,
    dash_will: f64,
    gnade: f64,
    luft: i64,
    /// Steigt sie aus eigenem Sprung? (Loslassen kuerzt ihn.)
    springt: bool,
    /// Ohne Steuerung (Stoss, Treffer), Sekunden.
    starr: f64,
    getroffen: f64,
    pub sicher: f64,
    /// So lange schiesst sie nicht wieder.
    pub laedt: f64,
    durch: f64,
    dash_rest: f64,
    dash_frei: bool,
    dash_richtung: (f64, f64),
    stampf_will: f64,
    stampft: bool,
    /// Eingerollt, und wie weit sie sich dafuer schon aufgeladen hat (0 bis 1).
    pub rollt: bool,
    spannt: f64,
    pub klettert: bool,
    /// So lange fasst sie keine Leiter und keine Kante an.
    leiter_sperre: f64,
    /// Das Pixel der Kante, an der sie haengt, und ob sie sich hochzieht.
    pub griff: Option<(i32, i32)>,
    zieht: bool,
    /// Das Seil, an dem sie haengt, und wie weit unter seinem Haken.
    pub seil: Option<(usize, f64)>,
    /// Die Kiste ueber ihrem Kopf und wie hoch die ist; so viel groesser ist sie.
    pub last: Option<(usize, i32)>,
    /// Das Reittier unter ihr; so viel groesser ist sie auch.
    pub ritt: Option<Ritt>,
    /// Ein Reittier, von dem sie abstieg, ohne dass das Spiel dabei war
    /// (gestorben, versetzt): das Spiel laesst es davonlaufen.
    pub abgesessen: Option<usize>,
    zug: f64,
    pub nass: bool,
    /// So viel Atem ist verbraucht, in Millisekunden.
    pub atem: f64,
    /// Wer mit einer Taste durch ein Tor kam, laesst sie erst los.
    pub tor_frei: bool,
    /// Dasselbe fuer Roehren zur Seite: erst nach dem Loslassen wieder.
    pub tor_frei_x: bool,
    /// In einer Kanone oder Roehre.
    pub halt: Option<crate::kanone::Halt>,
    luftzeit: f64,
    /// Tritte in Folge, seit sie zuletzt am Boden war.
    pub kette: i64,
    /// Was an dieser Stelle weht (Pixel je Sekunde), setzt das Spiel.
    pub wind: (f64, f64),
    /// Stiess sie in diesem Schritt mit dem Kopf an?
    pub kopf: bool,
    /// Nur bei Spielern: wo sie vor und nach dem letzten Schritt zu zeichnen
    /// ist, und was beim Schieben einer Kiste unter einem Pixel blieb.
    pub alt: (f64, f64),
    pub neu: (f64, f64),
    pub schub: f64,
    /// Der Looping, in dem sie faehrt.
    pub bahn: Option<Bahn>,
}

/// Was im Schritt geschah, fuer die Ereignisse des Spiels.
pub type Melder<'a> = &'a mut Vec<&'static str>;

pub fn naeher(v: f64, ziel: f64, um: f64) -> f64 {
    if v < ziel { (v + um).min(ziel) } else { (v - um).max(ziel) }
}

impl Figur {
    pub fn neu(k: Werte, gross: (i32, i32)) -> Figur {
        let leben = k.health as i64;
        Figur {
            k, gross, x: 0, y: 0, w: gross.0, h: gross.1, rx: 0.0, ry: 0.0, vx: 0.0, vy: 0.0, blick: 1,
            boden: false, leben, zustand: Zustand::Faellt, ein: Eingabe::default(), trag: 0.0, puffer: 0.0,
            dash_will: 0.0, gnade: 0.0, luft: 0, springt: false, starr: 0.0, getroffen: 0.0, sicher: 0.0, laedt: 0.0,
            durch: 0.0, dash_rest: 0.0, dash_frei: true, dash_richtung: (1.0, 0.0), stampf_will: 0.0, stampft: false, rollt: false, spannt: 0.0, klettert: false,
            leiter_sperre: 0.0, griff: None, seil: None, last: None, ritt: None, abgesessen: None, zieht: false, zug: 0.0, nass: false, atem: 0.0, tor_frei: true, tor_frei_x: true, halt: None, luftzeit: 0.0, kette: 0, wind: (0.0, 0.0), kopf: false,
            alt: (0.0, 0.0), neu: (0.0, 0.0), schub: 0.0, bahn: None,
        }
    }

    /// Wieder von vorn an dieser Stelle (Mitte der Fuesse), mit vollem Leben.
    pub fn aufstellen(&mut self, x: i32, fuss: i32) {
        let ein = self.ein;
        let los = self.absitzen().or(self.abgesessen);
        *self = Figur::neu(self.k.clone(), self.gross);
        (self.ein, self.abgesessen) = (ein, los);
        self.versetzen(x, fuss);
    }

    pub fn versetzen(&mut self, x: i32, fuss: i32) {
        if let Some(i) = self.absitzen() { self.abgesessen = Some(i); }
        self.abladen();
        self.x = x - self.w / 2;
        self.y = fuss - self.h;
        (self.rx, self.ry, self.griff, self.seil, self.stampft, self.bahn) = (0.0, 0.0, None, None, false, None);
        self.halt = None;
    }

    pub fn fuss(&self) -> i32 { self.y + self.h }
    pub fn mitte(&self) -> i32 { self.x + self.w / 2 }
    pub fn tot(&self) -> bool { self.leben <= 0 }

    /// Lebt sie und ragt in dieses Rechteck?
    pub fn in_rechteck(&self, (x, y, w, h): (i32, i32, i32, i32)) -> bool {
        !self.tot() && x < self.x + self.w && self.x < x + w && y < self.y + self.h && self.y < y + h
    }

    /// Dasselbe ohne das, was sie traegt.
    pub fn trifft(&self, (x, y, w, h): (i32, i32, i32, i32)) -> bool {
        let k = self.koerper();
        !self.tot() && x < k.0 + k.2 && k.0 < x + w && y < k.1 + k.3 && k.1 < y + h
    }

    /// Wohin sie sich am Boden gerade stemmt (-1, 0, 1).
    pub fn stemmt(&self) -> i32 {
        if self.tot() || !self.boden || self.starr > 0.0 || self.ein.x.abs() <= 0.5 { 0 } else { self.ein.x.signum() as i32 }
    }

    pub fn eingeben(&mut self, e: Eingabe) {
        if e.sprung && !self.ein.sprung { self.puffer = self.k.buffer.max(1000.0 * DT) / 1000.0; }
        if e.dash && !self.ein.dash { self.dash_will = 0.1; }
        if e.y > 0.5 && self.ein.y <= 0.5 { self.stampf_will = 0.1; }
        if e.y.abs() <= 0.5 { self.tor_frei = true; }
        if e.x.abs() <= 0.5 { self.tor_frei_x = true; }
        self.ein = e;
    }

    /// Ein Stoss: gilt sofort, die Steuerung setzt kurz aus.
    pub fn stossen(&mut self, vx: f64, vy: f64) {
        (self.vx, self.vy, self.bahn) = (vx, vy, None);
        (self.starr, self.springt, self.klettert, self.dash_rest) = (0.2, false, false, 0.0);
        self.leiter_sperre = 0.25;
        (self.boden, self.griff, self.seil, self.stampft) = (false, None, None, false);
        (self.rollt, self.spannt) = (false, 0.0);
    }

    /// Ein Schubfeld oder eine schraege Feder. Wer schon schneller ist, bleibt es.
    pub fn schleudern(&mut self, (vx, vy): (f64, f64)) {
        let (dreht, schon) = (self.rollt, self.vx * vx.signum());
        if vy != 0.0 { self.federn(1.0); }
        if vx != 0.0 { self.vx = vx.signum() * vx.abs().max(schon); self.blick = vx.signum() as i32; }
        if vy != 0.0 { self.vy = vy; }
        (self.starr, self.trag, self.rollt, self.bahn) = (0.2, 0.0, dreht, None);
    }

    /// Eine Feder wirft sie so viele Pixel hoch; lenken kann sie dabei.
    pub fn federn(&mut self, hoehe: f64) {
        self.vy = -(2.0 * self.schwere() * hoehe).sqrt();
        (self.springt, self.klettert, self.boden, self.dash_rest, self.gnade) = (false, false, false, 0.0, 0.0);
        (self.luft, self.dash_frei, self.leiter_sperre, self.griff) = (self.k.air_jumps as i64, true, 0.25, None);
        (self.seil, self.stampft, self.rollt, self.spannt, self.bahn) = (None, false, false, 0.0, None);
    }

    /// Vom Kopf eines Gegners weg: wer die Taste haelt, springt voll.
    pub fn abprallen(&mut self) {
        self.vy = -self.absprung();
        (self.springt, self.boden, self.dash_rest, self.stampft, self.bahn) = (true, false, 0.0, false, None);
        (self.luft, self.dash_frei) = (self.k.air_jumps as i64, true);
    }

    /// Ein Treffer, der sie nach `weg` (-1, 1) stoesst; 0 = nach hinten.
    /// Liefert, ob er zaehlte.
    pub fn verletzen(&mut self, n: i64, weg: i32, m: Melder) -> bool {
        if self.tot() || self.sicher > 0.0 || n <= 0 { return false; }
        self.leben = (self.leben - n).max(0);
        self.sicher = self.k.safe / 1000.0;
        m.push("hurt");
        let hoch = self.absprung() * 0.6;
        let weg = if weg == 0 { -self.blick } else { weg };
        self.stossen(weg as f64 * self.k.speed * 0.7, -hoch);
        self.getroffen = 0.3;
        self.zustand = Zustand::Getroffen;
        self.pruefe_tod(m);
        true
    }

    /// Unter Wasser wird die Luft knapp. Ist sie weg, kostet jede Sekunde ein
    /// Leben; darueber atmet sie doppelt so schnell wieder ein.
    pub fn atmen(&mut self, w: &Welt, m: Melder) {
        let voll = self.k.breath;
        if voll <= 0.0 || self.tot() { return; }
        if w.art_bei(self.mitte(), self.y) != Art::Wasser {
            self.atem = (self.atem.min(voll) - voll * 2.0 * DT).max(0.0);
            return;
        }
        // Wie oft es bis dahin ein Leben gekostet hat.
        let mal = |a: f64| ((a - voll + 1e-6) / 1000.0).floor() as i64;
        let vorher = self.atem;
        self.atem += 1000.0 * DT;
        if self.atem < voll - 1e-6 || mal(self.atem) == mal(vorher) { return; }
        self.leben -= 1;
        m.push("drown");
        self.pruefe_tod(m);
    }

    pub fn sterben(&mut self, m: Melder) {
        if self.tot() { return; }
        self.leben = 0;
        self.pruefe_tod(m);
    }

    fn pruefe_tod(&mut self, m: Melder) {
        if !self.tot() { return; }
        m.push("dead");
        (self.zustand, self.seil, self.bahn) = (Zustand::Tot, None, None);
        self.abladen();
        if let Some(i) = self.absitzen() { self.abgesessen = Some(i); }
        (self.vx, self.vy) = (0.0, 0.0);
    }

    /// Geschwindigkeit, mit der sie `jump_height` in `jump_time` erreicht.
    fn absprung(&self) -> f64 { 2.0 * self.k.jump_height * 1000.0 / self.k.jump_time }
    fn schwere(&self) -> f64 { self.absprung() * 1000.0 / self.k.jump_time }

    // ----------------------------------------------------------- Bewegung

    fn frei(&self, w: &Welt, dx: i32, dy: i32) -> bool { !w.fest(self.x + dx, self.y + dy, self.w, self.h) }

    fn steg(&self, w: &Welt, dy: i32) -> bool { self.durch <= 0.0 && w.steg_auf(self.x, self.w, self.fuss() + dy) }

    pub fn steht(&self, w: &Welt) -> bool { !self.frei(w, 0, 1) || self.steg(w, 0) }

    /// `n` Pixel zur Seite; Schraegen geht sie hinauf und (mit `kleben`)
    /// hinunter. Liefert, ob sie anstiess.
    pub fn geh_x(&mut self, w: &Welt, n: i32, kleben: bool) -> bool {
        let s = n.signum();
        for _ in 0..n.abs() {
            if self.frei(w, s, 0) {
                self.x += s;
                if kleben {
                    if self.steg(w, -1) && self.frei(w, 0, -1) { self.y -= 1; }
                    else if !self.steht(w) && (!self.frei(w, 0, 2) || self.steg(w, 1)) { self.y += 1; }
                }
            } else if self.frei(w, s, -1) {
                self.x += s;
                self.y -= 1;
            } else {
                return true;
            }
        }
        false
    }

    pub fn geh_y(&mut self, w: &Welt, n: i32) -> bool {
        let s = n.signum();
        for _ in 0..n.abs() {
            if !self.frei(w, 0, s) || (s > 0 && self.steg(w, 0)) { return true; }
            self.y += s;
        }
        false
    }

    /// Nach oben; an einer Ecke weicht der Kopf zur Seite aus.
    fn steigen(&mut self, w: &Welt, n: i32) -> bool {
        for _ in 0..n {
            if !self.frei(w, 0, -1) {
                let d = (1..=ECKE).flat_map(|d| [d, -d]).find(|&d| self.frei(w, d, 0) && self.frei(w, d, -1));
                match d { Some(d) => self.x += d, None => return true }
            }
            self.y -= 1;
        }
        false
    }

    fn weg_x(&mut self, w: &Welt, weg: f64, kleben: bool) -> bool {
        self.rx += weg;
        let n = self.rx.round();
        self.rx -= n;
        let an = self.geh_x(w, n as i32, kleben);
        if an { self.rx = 0.0; }
        an
    }

    fn weg_y(&mut self, w: &Welt, weg: f64) -> bool {
        self.ry += weg;
        let n = self.ry.round();
        self.ry -= n;
        let an = if n < 0.0 { self.steigen(w, -n as i32) } else { self.geh_y(w, n as i32) };
        self.kopf |= an && n < 0.0;
        if an { self.ry = 0.0; }
        an
    }

    /// Steht links (-1) oder rechts (1) eine Wand?
    fn wand(&self, w: &Welt) -> i32 {
        if self.wand_bei(w, self.blick) { self.blick } else if self.wand_bei(w, -self.blick) { -self.blick } else { 0 }
    }

    pub fn wand_bei(&self, w: &Welt, s: i32) -> bool { !self.frei(w, s, 0) && !self.frei(w, s, -1) }

    fn hoehe_setzen(&mut self, w: &Welt, h: i32) -> bool {
        let y = self.fuss() - h;
        if h > self.h && w.fest(self.x, y, self.w, h) { return false; }
        (self.y, self.h) = (y, h);
        true
    }

    fn springen(&mut self, m: Melder) {
        self.vy = -self.absprung();
        (self.springt, self.puffer, self.gnade, self.boden, self.klettert) = (true, 0.0, 0.0, false, false);
        self.rollt = false;
        m.push("jump");
    }

    fn landen(&mut self, m: Melder) {
        if self.luftzeit > 0.1 { m.push("land"); }
        (self.luftzeit, self.springt, self.kette) = (0.0, false, 0);
    }

    // ------------------------------------------------------------- Schritt

    fn uhren(&mut self) {
        for t in [&mut self.puffer, &mut self.dash_will, &mut self.stampf_will, &mut self.gnade, &mut self.starr, &mut self.getroffen,
                  &mut self.sicher, &mut self.laedt, &mut self.durch, &mut self.leiter_sperre] {
            *t = (*t - DT).max(0.0);
        }
    }

    /// Ein Schritt ohne Schwerkraft zu einer festen Stelle (`Ok`, durch
    /// alles hindurch) oder mit einer Geschwindigkeit (`Err`, Waende halten auf).
    pub fn fliegen(&mut self, w: &Welt, wohin: Result<(i32, i32), (f64, f64)>) {
        self.uhren();
        let x = self.x;
        match wohin {
            Ok(p) => (self.x, self.y) = p,
            Err(v) => {
                let um = self.k.accel * DT;
                let v = if self.starr > 0.0 { (0.0, 0.0) } else { v };
                (self.vx, self.vy) = (naeher(self.vx, v.0, um), naeher(self.vy, v.1, um));
                // Steckt er in einer Plattform, die ihn ueberfuhr, darf er hinaus.
                if w.fest(self.x, self.y, self.w, self.h) {
                    self.x += schritt_weise(self.vx) as i32;
                    self.y += schritt_weise(self.vy) as i32;
                } else {
                    if self.weg_x(w, self.vx * DT, false) { self.vx = 0.0; }
                    self.durch = DT;
                    if self.weg_y(w, self.vy * DT) { self.vy = 0.0; }
                }
            }
        }
        if self.x != x { self.blick = (self.x - x).signum(); }
        self.zustand = if self.getroffen > 0.0 { Zustand::Getroffen } else { Zustand::Fliegt };
    }

    /// Ist sie nach einem Stoss noch ohne Steuerung?
    pub fn gestossen(&self) -> bool { self.starr > 0.0 }

    /// Ein Schritt, in dem sie an einer Flaeche haftet (kriechen.rs bewegt sie).
    pub fn haften(&mut self) {
        self.uhren();
        (self.vx, self.vy, self.ry, self.luftzeit, self.trag) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.zustand = if self.getroffen > 0.0 { Zustand::Getroffen } else { Zustand::Laeuft };
    }

    pub fn schritt(&mut self, w: &Welt, m: Melder) {
        if self.tot() { return; }
        let puffer = self.puffer;
        self.uhren();
        self.kopf = false;
        // Gedrueckt heisst: gilt mindestens diesen Schritt.
        let will = puffer > 0.0;
        let war_boden = self.boden;
        let lenkt = self.starr <= 0.0;
        let (ex, ey) = if lenkt { (self.ein.x, self.ein.y) } else { (0.0, 0.0) };
        if ex != 0.0 { self.blick = if ex > 0.0 { 1 } else { -1 }; }
        self.boden = self.vy >= 0.0 && self.steht(w);

        let nass = w.art_bei(self.mitte(), self.y + self.h / 2) == Art::Wasser;
        if nass && !self.nass { m.push("splash"); }
        self.nass = nass;

        if self.boden || nass || self.klettert || self.griff.is_some() {
            self.luft = self.k.air_jumps as i64;
            self.dash_frei = true;
        }

        self.leiter(w, ey);
        // Runter gedrueckt, waehrend sie woanders war, gilt in der Luft nicht mehr.
        if self.boden || nass || self.klettert || self.griff.is_some() { self.stampf_will = 0.0; }
        if nass || self.klettert { self.stampft = false; }
        if nass || self.klettert || self.griff.is_some() || self.dash_rest > 0.0 { (self.rollt, self.spannt) = (false, 0.0); }
        if self.dash(w, ex, ey, m) { self.zustand = Zustand::Dash; return; }
        if self.klettert { self.klettern(w, ex, ey, will, m); return; }
        if let Some(g) = self.griff { self.haengen(w, g, ex, ey, will); return; }
        if !nass { self.rollen(w, ey, will, m); }
        self.ducken(w, ey);
        if nass { self.schwimmen(w, ex, ey, will, m); return; }
        if self.stampfen(w, m) { return; }
        if self.spannt > 0.0 {
            self.landen(m);
            (self.vx, self.vy, self.rx, self.zustand) = (0.0, 0.0, 0.0, Zustand::Spannt);
            return;
        }
        self.laufen(w, ex, ey, will, war_boden, m);
    }

    fn leiter(&mut self, w: &Welt, ey: f64) {
        let da = w.art_bei(self.mitte(), self.fuss() - 1) == Art::Leiter;
        let drunter = w.art_bei(self.mitte(), self.fuss()) == Art::Leiter;
        if self.klettert {
            if !da && !(ey > 0.5 && drunter) { self.klettert = false; self.vy = 0.0; }
        } else if self.k.climb > 0.0 && !self.beladen() && self.leiter_sperre <= 0.0
            && ((ey < -0.5 && da) || (ey > 0.5 && drunter && self.frei(w, 0, 1)))
        {
            self.klettert = true;
            (self.springt, self.trag, self.dash_rest, self.griff) = (false, 0.0, 0.0, None);
            self.hoehe_setzen(w, self.stehend());
        }
    }

    fn klettern(&mut self, w: &Welt, ex: f64, ey: f64, will: bool, m: Melder) {
        self.zustand = Zustand::Klettert;
        self.luftzeit = 0.0;
        if will {
            self.leiter_sperre = 0.25;
            if ey > 0.5 { self.klettert = false; self.puffer = 0.0; self.vy = 0.0; } else { self.springen(m); }
            return;
        }
        self.vx = ex * self.k.climb * 0.6;
        self.vy = ey * self.k.climb;
        self.weg_x(w, self.vx * DT, false);
        if ex == 0.0 {
            // zur Mitte der Leiter ruecken
            let mitte = self.mitte().div_euclid(w.t) * w.t + w.t / 2;
            self.geh_x(w, (mitte - self.mitte()).signum(), false);
        }
        self.durch = DT; // die Leiter selbst haelt nicht auf
        let an = self.weg_y(w, self.vy * DT);
        self.durch = 0.0;
        if an && ey > 0.0 { self.klettert = false; self.vy = 0.0; }
        // Oben angekommen steht sie auf dem Ende der Leiter.
        if ey < 0.0 && w.art_bei(self.mitte(), self.fuss() - 1) != Art::Leiter { self.klettert = false; self.vy = 0.0; self.ry = 0.0; }
    }

    /// Im Fallen nach der Kante einer Wand greifen, gegen die sie drueckt: sie
    /// liegt auf Kopfhoehe oder war es in diesem Schritt (`weit` Pixel).
    fn greifen(&mut self, w: &Welt, s: i32, weit: i32, m: Melder) {
        let gx = if s > 0 { self.x + self.w } else { self.x - 1 };
        for y in (self.y - weit..=self.y).rev() {
            let kante = w.fest(gx, y, 1, 1) && !w.fest(gx, y - 1, 1, 1);
            // Platz zum Haengen, darueber und auf der Kante
            let h = self.h;
            if !kante || w.fest(self.x, y - h, self.w, 2 * h) || w.fest(self.x + s, y - h, self.w, h) { continue; }
            (self.y, self.rx, self.ry, self.vx, self.vy) = (y, 0.0, 0.0, 0.0, 0.0);
            (self.griff, self.zieht, self.zug, self.springt, self.trag, self.blick) = (Some((gx, y)), false, 0.0, false, 0.0, s);
            self.zustand = Zustand::Haengt;
            m.push("grab");
            return;
        }
    }

    fn haengen(&mut self, w: &Welt, (gx, gy): (i32, i32), ex: f64, ey: f64, will: bool) {
        let s = (gx - self.mitte()).signum();
        (self.luftzeit, self.boden) = (0.0, false);
        if s != 0 { self.blick = s; }
        let weg = ex * (s as f64) < -0.5;
        if !w.fest(gx, gy, 1, 1) || (!self.zieht && (weg || ey > 0.5)) {
            (self.griff, self.leiter_sperre) = (None, 0.25);
            // Wer sich abwendet, darf noch springen.
            if weg { self.gnade = self.k.coyote / 1000.0; }
            return;
        }
        self.zustand = if self.zieht { Zustand::Klettert } else { Zustand::Haengt };
        if !self.zieht && (will || ey < -0.5) { (self.zieht, self.puffer) = (true, 0.0); }
        if !self.zieht { return; }
        // Erst hinauf, dann zur Seite, bis ihre Mitte ueber der Kante ist.
        self.zug += (self.h + self.w / 2) as f64 * 1000.0 * DT / self.k.ledge.max(1.0);
        while self.zug >= 1.0 {
            self.zug -= 1.0;
            let (dx, dy) = if self.fuss() > gy { (0, -1) } else { ((gx - self.mitte()).signum(), 0) };
            if (dx, dy) == (0, 0) || !self.frei(w, dx, dy) {
                (self.griff, self.leiter_sperre) = (None, 0.25);
                return;
            }
            (self.x, self.y) = (self.x + dx, self.y + dy);
        }
    }

    // ---------------------------------------------------------------- Last

    /// So gross ist sie im Stehen, ohne das, was sie traegt.
    fn stehend(&self) -> i32 { self.gross.1 + self.k.grow as i32 }

    fn hoch(&self) -> i32 { self.stehend() + self.last.map_or(0, |l| l.1) + self.ritt.as_ref().map_or(0, |r| r.h) }

    /// Traegt sie etwas oder wird sie getragen? Dann duckt, rollt und klettert sie nicht.
    pub fn beladen(&self) -> bool { self.last.is_some() || self.ritt.is_some() }

    pub fn kann_heben(&self) -> bool { !self.tot() && self.boden && !self.klettert && self.last.is_none() && self.h == self.stehend() }

    /// Die Figur ohne das, was sie traegt: nur das sammelt und nur das tut weh.
    pub fn koerper(&self) -> (i32, i32, i32, i32) {
        let l = self.last.map_or(0, |l| l.1);
        (self.x, self.y + l, self.w, self.h - l)
    }

    /// Eine Kiste ueber den Kopf, wenn dort Platz ist.
    pub fn aufladen(&mut self, w: &Welt, last: (usize, i32)) -> bool {
        let h = self.h + last.1;
        if !self.hoehe_setzen(w, h) { return false; }
        self.last = Some(last);
        true
    }

    pub fn abladen(&mut self) {
        let (_, y, _, h) = self.koerper();
        (self.y, self.h, self.last) = (y, h, None);
    }

    /// Vom Reittier herunter: die Werte wie vorher, die Groesse ohne es, die
    /// Fuesse bleiben, wo sie sind. Liefert das Reittier.
    pub fn absitzen(&mut self) -> Option<usize> {
        let r = self.ritt.take()?;
        for (name, x) in &r.sonst { self.k.setzen(name, *x); }
        let (mitte, fuss) = (self.mitte(), self.fuss());
        (self.w, self.h) = (r.w, self.h - r.h);
        (self.x, self.y) = (mitte - self.w / 2, fuss - self.h);
        self.leben = self.leben.min(self.k.health as i64);
        Some(r.ding)
    }

    // ---------------------------------------------------------------- Seil

    pub fn kann_seil(&self) -> bool {
        !self.tot() && self.k.climb > 0.0 && !self.boden && !self.klettert && self.griff.is_none() && self.seil.is_none() && !self.beladen()
            && self.leiter_sperre <= 0.0 && self.starr <= 0.0 && !self.nass && self.dash_rest <= 0.0 && !self.stampft && !self.rollt && self.ein.y <= 0.5 && self.bahn.is_none()
    }

    pub fn seil_fassen(&mut self, s: (usize, f64)) {
        (self.seil, self.springt, self.trag, self.luftzeit) = (Some(s), false, 0.0, 0.0);
        (self.luft, self.dash_frei, self.zustand) = (self.k.air_jumps as i64, true, Zustand::Schwingt);
    }

    /// Loslassen und mit dieser Geschwindigkeit weiterfliegen.
    pub fn seil_lassen(&mut self, v: (f64, f64)) {
        // Was ueber ihr eigenes Tempo geht, traegt sie, bis sie landet.
        self.vx = v.0.clamp(-self.k.speed, self.k.speed);
        (self.trag, self.vy, self.seil, self.leiter_sperre, self.stampf_will) = (v.0 - self.vx, v.1, None, 0.3, 0.0);
        self.zustand = Zustand::Faellt;
    }

    /// Was sie am Seil tut, ausser zu schwingen; liefert, ob sie losliess.
    pub fn seil_wollen(&mut self, v: (f64, f64), m: Melder) -> bool {
        let will = self.puffer > 0.0;
        self.uhren();
        (self.kopf, self.luftzeit) = (false, 0.0);
        if !will { return false; }
        self.seil_lassen(v);
        if self.ein.y > 0.5 { self.puffer = 0.0; return true; }
        self.springen(m);
        self.vy += v.1.min(0.0) * 0.5;
        self.zustand = Zustand::Springt;
        true
    }

    /// Die Haende gehoeren an diese Stelle. Liefert, ob sie auf dem Boden ankam.
    pub fn seil_folgen(&mut self, w: &Welt, (x, y): (i32, i32), v: (f64, f64)) -> bool {
        self.durch = DT;
        self.geh_x(w, x - self.mitte(), false);
        let unten = self.geh_y(w, y - self.y) && y > self.y;
        self.durch = 0.0;
        (self.vx, self.vy, self.zustand) = (v.0, v.1, Zustand::Schwingt);
        if self.ein.x != 0.0 { self.blick = if self.ein.x > 0.0 { 1 } else { -1 }; }
        unten
    }

    /// Kann sie in einen Looping fahren?
    pub fn kann_bahn(&self) -> bool {
        !self.tot() && self.boden && self.bahn.is_none() && self.last.is_none() && self.seil.is_none() && self.griff.is_none()
            && !self.klettert && !self.nass && self.dash_rest <= 0.0
    }

    /// Ein Schritt im Looping mit der Mitte `c`, dem Halbmesser `r` und der
    /// Schwere `g`. Nur der Schwung zaehlt, springen geht.
    pub fn fahren(&mut self, w: &Welt, c: (f64, f64), r: f64, g: f64, m: Melder) {
        let will = self.puffer > 0.0;
        self.uhren();
        (self.kopf, self.luftzeit, self.boden, self.trag) = (false, 0.0, false, 0.0);
        let Some(mut b) = self.bahn else { return };
        let (ux, uy) = b.u;
        if will {
            // Ab, von der Bahn weg zur Mitte hin.
            let (tx, ty) = (b.v * uy, -b.v * ux);
            self.bahn_lassen(b, b.u);
            self.springen(m);
            let a = self.absprung();
            (self.vx, self.vy) = (tx - ux * a, ty - uy * a);
            self.zustand = Zustand::Springt;
            return;
        }
        b.v -= g * ux * DT;
        let d = b.v * DT / r;
        let (nx, ny) = (ux + d * uy, uy - d * ux);
        let l = (nx * nx + ny * ny).sqrt();
        let n = (nx / l, ny / l);
        if uy > 0.0 && ux != 0.0 && ux * n.0 <= 0.0 {
            // Unten angekommen: weiter auf dem Boden, schon ein Stueck hinter der Mitte.
            self.bahn_lassen(b, n);
            let (x, fuss) = ((c.0 + b.v.signum() * (r * n.0).abs().ceil().max(1.0)) as i32, (c.1 + r) as i32);
            (self.x, self.y, self.vy, self.ry) = (x - self.w / 2, fuss - self.h, 0.0, 0.0);
            self.boden = true;
            self.zustand = if self.rollt { Zustand::Rollt } else { Zustand::Laeuft };
            return;
        }
        // Zu langsam, um oben zu bleiben: herunter.
        if b.v * b.v / r + g * n.1 < 0.0 { self.bahn_lassen(b, n); self.zustand = Zustand::Faellt; return; }
        let fuss = (c.0 + r * n.0, c.1 + r * n.1);
        let (h, bw) = (self.h as f64, self.w as f64);
        let (x, y) = ((fuss.0 - n.0 * h / 2.0 - bw / 2.0).round() as i32, (fuss.1 - n.1 * h / 2.0 - h / 2.0).round() as i32);
        if w.fest(x, y, self.w, self.h) { self.bahn_lassen(b, b.u); self.zustand = Zustand::Faellt; return; }
        (self.x, self.y, self.rx, self.ry) = (x, y, 0.0, 0.0);
        (self.vx, self.vy) = (b.v * n.1, -b.v * n.0);
        if b.v != 0.0 { self.blick = b.v.signum() as i32; }
        (b.u, b.fuss) = (n, fuss);
        self.bahn = Some(b);
        self.zustand = if self.rollt { Zustand::Rollt } else { Zustand::Laeuft };
    }

    /// Aus dem Looping, mit dem Tempo entlang der Bahn an der Stelle `u`.
    fn bahn_lassen(&mut self, b: Bahn, u: (f64, f64)) {
        (self.vx, self.vy, self.bahn) = (b.v * u.1, -b.v * u.0, None);
    }

    fn dash(&mut self, w: &Welt, ex: f64, ey: f64, m: Melder) -> bool {
        if self.dash_rest <= 0.0 {
            if self.dash_will <= 0.0 || self.k.dash <= 0.0 || !self.dash_frei || self.starr > 0.0 { return false; }
            let (mut x, y) = (schritt_weise(ex), schritt_weise(ey));
            if x == 0.0 && y == 0.0 { x = self.blick as f64; }
            let l = if x != 0.0 && y != 0.0 { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
            self.dash_richtung = (x * l, y * l);
            self.dash_rest = self.k.dash_time / 1000.0;
            (self.dash_frei, self.dash_will, self.klettert, self.springt) = (false, 0.0, false, false);
            (self.leiter_sperre, self.trag, self.griff, self.stampft) = (0.25, 0.0, None, false);
            m.push("dash");
        }
        self.dash_rest -= DT;
        let (x, y) = self.dash_richtung;
        let an_x = self.weg_x(w, x * self.k.dash * DT, self.boden);
        let an_y = self.weg_y(w, y * self.k.dash * DT);
        (self.vx, self.vy) = (x * self.k.dash, y * self.k.dash);
        self.luftzeit += DT;
        // Beide Richtungen zu, oder die einzige: vorbei.
        if (an_x || x == 0.0) && (an_y || y == 0.0) { self.dash_rest = 0.0; }
        if self.dash_rest <= 0.0 {
            self.dash_rest = 0.0;
            self.vx = x * self.k.speed.max(self.k.run);
            self.vy = (y * self.k.speed).max(-self.absprung() * 0.5);
        }
        true
    }

    /// Senkrecht hinunter, bis sie aufkommt; lenken kann sie dabei nicht.
    fn stampfen(&mut self, w: &Welt, m: Melder) -> bool {
        if !self.stampft {
            if self.stampf_will <= 0.0 || self.k.pound <= 0.0 || self.boden || self.starr > 0.0 { return false; }
            (self.stampft, self.stampf_will, self.springt, self.trag, self.puffer, self.rollt) = (true, 0.0, false, 0.0, 0.0, false);
        }
        (self.vx, self.vy, self.zustand) = (0.0, self.k.pound, Zustand::Stampft);
        self.luftzeit += DT;
        if self.weg_y(w, self.vy * DT) {
            self.landen(m);
            (self.vy, self.boden, self.stampft) = (0.0, true, false);
            m.push("pound");
        }
        true
    }

    /// Faengt an zu rollen oder sich aufzuladen, und hoert wieder auf.
    fn rollen(&mut self, w: &Welt, ey: f64, will: bool, m: Melder) {
        let k = &self.k;
        if k.roll <= 0.0 || k.roll as i32 >= self.stehend() || self.beladen() {
            (self.rollt, self.spannt) = (false, 0.0);
            return;
        }
        if !self.boden { self.spannt = 0.0; return; }
        let (runter, tempo) = (ey > 0.5, self.vx.abs());
        if self.spannt > 0.0 && !runter {
            // Losgelassen: ab die Post.
            self.vx = self.blick as f64 * k.spin * (0.5 + 0.5 * self.spannt);
            (self.rollt, self.spannt) = (true, 0.0);
            m.push("roll");
        } else if self.rollt {
            self.rollt = tempo >= ROLL_ENDE;
        } else if runter && tempo >= k.speed * 0.4 && self.spannt == 0.0 {
            self.rollt = true;
            m.push("roll");
        } else if runter && will && k.spin > 0.0 && !(self.steg(w, 0) && self.frei(w, 0, 1)) {
            (self.spannt, self.puffer) = ((self.spannt + 0.34).min(1.0), 0.0);
            m.push("charge");
        }
    }

    fn ducken(&mut self, w: &Welt, ey: f64) {
        let kugel = self.rollt || self.spannt > 0.0;
        let klein = if kugel { self.k.roll } else { self.k.duck } as i32;
        if klein <= 0 || klein >= self.stehend() || self.beladen() {
            if self.h != self.hoch() { self.hoehe_setzen(w, self.hoch()); }
        } else if kugel || (self.boden && ey > 0.5) {
            if self.h != klein { self.hoehe_setzen(w, klein); }
        } else if self.h != self.stehend() {
            self.hoehe_setzen(w, self.stehend());
        }
    }

    fn schwimmen(&mut self, w: &Welt, ex: f64, ey: f64, will: bool, m: Melder) {
        self.zustand = Zustand::Schwimmt;
        self.luftzeit = 0.0;
        self.trag = 0.0;
        let s = self.k.swim;
        if will {
            // An der Oberflaeche ein echter Sprung hinaus, sonst ein Zug.
            if w.art_bei(self.mitte(), self.y) != Art::Wasser { self.springen(m); }
            else { self.vy = -s * 1.4; self.puffer = 0.0; }
        }
        self.vx = naeher(self.vx, ex * s, 700.0 * DT);
        self.vy = naeher(self.vy, if ey == 0.0 { s * 0.25 } else { ey * s }, 500.0 * DT);
        if self.weg_x(w, self.vx * DT, false) { self.vx = 0.0; }
        if self.weg_y(w, self.vy * DT) { self.vy = 0.0; }
    }

    fn laufen(&mut self, w: &Welt, ex: f64, ey: f64, will: bool, war_boden: bool, m: Melder) {
        let k = self.k.clone();
        let geduckt = self.h != self.hoch();
        let fuss = self.fuss();
        // Worauf sie steht, wie gut es dort haelt und wohin es zieht.
        let (unter, halt) = w.halt_unter(self.x, self.w, fuss);
        let halt = halt.max(k.grip);

        // Was sie traegt: ein Band sofort, eine Plattform beim Absprung (am
        // Boden faehrt sie schon mit, siehe Spiel::platten).
        let mut mit = self.trag;
        if self.boden {
            if !war_boden { self.landen(m); }
            let band = match unter { Art::BandLinks => -k.belt, Art::BandRechts => k.belt, _ => 0.0 };
            let platte = w.platte_unter(self.x, self.w, fuss).map_or(0.0, |i| w.tempo(i).0);
            self.trag = band + platte;
            mit = band;
            self.gnade = k.coyote / 1000.0;
        }

        // waagerecht
        let tempo = if self.ein.rennen && k.run > 0.0 { k.run } else { k.speed } * if geduckt { 0.4 } else { 1.0 };
        let hang = if self.boden { unter.hang() } else { 0.0 };
        let schwung = self.rollt || k.momentum > 0.0;
        // Auf einer glatten Schraege zieht es sie bergab, bis etwas im Weg ist,
        // mit Schwung auf jeder.
        let zug = self.schwere() * hang * if schwung { 1.0 } else { 1.0 - halt };
        let hin = zug.signum();
        let hoechstens = (k.speed.max(k.run) * 1.5).max(k.momentum);
        if zug != 0.0 && self.vx * hin < hoechstens && self.frei(w, hin as i32, 0) {
            self.vx = hin * (self.vx * hin + zug.abs() * DT).min(hoechstens);
        }
        let mut ziel = ex * tempo;
        if k.momentum > 0.0 && ex * hang < 0.0 { ziel *= 1.0 - hang.abs() * 0.5; }
        let mut um = if ziel * self.vx >= 0.0 && ziel.abs() >= self.vx.abs() && ziel != 0.0 { k.accel } else { k.brake };
        if !self.boden { um *= k.air }
        if self.rollt {
            // Lenken kann sie nur gegenan.
            um = if ex * self.vx < 0.0 { um * 0.3 } else if self.boden { ROLL_REIBUNG } else { 0.0 };
            ziel = 0.0;
        } else if schwung && ex * self.vx > 0.0 && self.vx.abs() > ziel.abs() {
            um = if self.boden { ROLL_REIBUNG } else { 0.0 };
        }
        if self.boden { um *= halt; }
        if self.starr > 0.0 { um *= 0.15; }
        let bremst = self.boden && ex * self.vx < 0.0 && self.vx.abs() > k.speed * 0.3;
        self.vx = naeher(self.vx, ziel, um * DT);

        // springen
        let wand = if self.boden { 0 } else { self.wand(w) };
        if will && self.starr <= 0.0 {
            if self.boden && ey > 0.5 && self.steg(w, 0) && self.frei(w, 0, 1) {
                (self.durch, self.puffer, self.gnade, self.boden) = (DURCH, 0.0, 0.0, false);
            } else if self.boden || self.gnade > 0.0 {
                self.springen(m);
                mit = self.trag;
            } else if wand != 0 && k.wall_jump > 0.0 {
                self.vx = -wand as f64 * k.wall_jump;
                (self.blick, self.starr, self.trag, mit) = (-wand, 0.12, 0.0, 0.0);
                self.springen(m);
            } else if self.luft > 0 {
                self.luft -= 1;
                self.springen(m);
            }
        }

        // senkrecht
        if self.wind.1 < 0.0 { self.boden = false; }
        let rutscht = !self.boden && self.vy >= 0.0 && wand != 0 && k.wall_slide > 0.0 && ex * wand as f64 > 0.5;
        let gleitet = !self.boden && !rutscht && self.vy >= 0.0 && k.glide > 0.0 && self.ein.sprung && self.starr <= 0.0;
        let mut weg_y = 0.0;
        if self.boden {
            (self.vy, self.ry) = (0.0, 0.0);
        } else if self.wind.1 != 0.0 {
            self.vy = naeher(self.vy, self.wind.1, 2.0 * self.schwere() * DT);
            weg_y = self.vy * DT;
        } else {
            let g = self.schwere() * if self.vy >= 0.0 { k.fall } else if self.springt && !self.ein.sprung { k.cut } else { 1.0 };
            weg_y = self.vy * DT + 0.5 * g * DT * DT;
            self.vy = (self.vy + g * DT).min(if rutscht { k.wall_slide } else if gleitet { k.glide } else { k.max_fall }).min(k.max_fall);
            if rutscht || gleitet { weg_y = weg_y.min(self.vy * DT); }
        }

        // Schneller, als sie laeuft, fliegt sie ueber das Ende einer Schraege hinaus.
        let schanze = schwung && hang * self.vx < 0.0 && self.vx.abs() > k.speed.max(k.run) * 1.1 && !matches!(unter, Art::StegAuf | Art::StegAb);
        if self.weg_x(w, (self.vx + mit + self.wind.0) * DT, self.boden && !schanze) { (self.vx, self.trag) = (0.0, 0.0); }
        if schanze && self.boden && !self.steht(w) {
            (self.boden, self.gnade) = (false, 0.0);
            self.vy = -self.vx.abs() * if hang.abs() == 0.5 { 1.0 } else { 0.5 };
        }
        let oben = self.y;
        if weg_y != 0.0 && self.weg_y(w, weg_y) {
            if self.vy >= 0.0 {
                self.landen(m);
                self.boden = true;
            }
            (self.vy, self.springt) = (0.0, false);
        }
        self.luftzeit = if self.boden { 0.0 } else { self.luftzeit + DT };

        self.zustand = if self.getroffen > 0.0 { Zustand::Getroffen }
            else if self.rollt { Zustand::Rollt }
            else if !self.boden {
                if rutscht { Zustand::Rutscht } else if gleitet { Zustand::Gleitet } else if self.vy < 0.0 { Zustand::Springt }
                // ein Schritt ohne Boden ist noch kein Fall
                else if self.luftzeit < 0.05 && war_boden { self.zustand } else { Zustand::Faellt }
            }
            else if self.h != self.hoch() { Zustand::Geduckt }
            else if bremst { Zustand::Bremst }
            else if ex == 0.0 && self.vx != 0.0 && halt < 0.5 { Zustand::Schlittert }
            else if self.vx != 0.0 || ex != 0.0 { Zustand::Laeuft }
            else { Zustand::Steht };

        let greift = k.ledge > 0.0 && !self.boden && self.vy >= 0.0 && ex.abs() > 0.5 && ey <= 0.5;
        if greift && self.leiter_sperre <= 0.0 && self.wind.1 == 0.0 && self.h == self.stehend() {
            self.greifen(w, self.blick, (self.y - oben).max(0), m);
        }
    }
}

/// -1, 0 oder 1 fuer die acht Richtungen eines Dashs.
fn schritt_weise(v: f64) -> f64 { if v > 0.4 { 1.0 } else if v < -0.4 { -1.0 } else { 0.0 } }
