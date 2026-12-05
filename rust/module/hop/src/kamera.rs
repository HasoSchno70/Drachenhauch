//! Die Kamera: sie folgt der Figur erst, wenn die eine Ruhezone verlaesst,
//! schaut in Laufrichtung voraus, huepft nicht jeden Sprung mit und bleibt im
//! Raum.

use crate::welt::DT;

/// Ein Rechteck der Welt: x, y, Breite, Hoehe.
pub type Raum = (i32, i32, i32, i32);

/// So schnell gleicht sie sich an (Anteil je Sekunde): voraus, Hoehe, Raumwechsel.
const VORAUS: f64 = 3.0;
const HOCH: f64 = 5.0;
const WECHSEL: f64 = 6.0;
/// Die Fuesse stehen so weit unten im Bild.
const FUSS: f64 = 0.62;
/// So weit (Anteil der Hoehe) darf die Figur steigen und fallen, ehe die
/// Kamera mitgeht.
const STEIGEN: f64 = 0.35;
const FALLEN: f64 = 0.12;
/// So weit neben dem Bild holt ihr Rand noch jeden ein, wenn sie von selbst faehrt.
const KNAPP: f64 = 40.0;
/// So weit (Anteil des Bilds) ziehen andere Spieler sie zu sich.
const NEBEN: (f64, f64) = (0.25, 0.2);

#[derive(Clone, Debug)]
pub struct Kamera {
    /// Breite und Hoehe des Ausschnitts, Vorausschau, Ruhezone.
    pub wie: (f64, f64, f64, f64),
    /// Der Punkt, dem sie folgt.
    x: f64,
    y: f64,
    /// Wohin die Figur zuletzt lief, und wie weit die Kamera schon vorausschaut.
    richtung: f64,
    schau: f64,
    raum: Option<usize>,
    /// Wo sie im Level von selbst hingefahren ist.
    fahrt: Option<(f64, f64)>,
    /// Wem sie folgt, und wie weit die anderen sie zu sich ziehen.
    wer: usize,
    neben: (f64, f64),
    /// Was beim Wechsel des Raums oder der Figur noch aufzuholen ist.
    nach: (f64, f64),
    pub alt: (f64, f64),
    pub neu: (f64, f64),
}

/// Was die Kamera von der Figur wissen muss.
pub struct Sicht<'a> {
    /// Der Spieler, dem sie folgt, und von ihm aus die Mitte aller, die leben.
    pub wer: usize,
    pub mit: (f64, f64),
    pub fuss: (f64, f64),
    /// Ihre Mitte, fuer den Raum.
    pub mitte: (i32, i32),
    pub blick: i32,
    /// Steht, klettert oder schwimmt sie? Dann zieht die Hoehe nach.
    pub ruhig: bool,
    pub level: Raum,
    pub raeume: &'a [Raum],
    /// So schnell faehrt sie von selbst, und ob sie gerade wartet.
    pub treibt: (f64, f64),
    pub steht: bool,
}

fn in_grenzen(v: f64, von: i32, gross: i32, sicht: f64) -> f64 {
    let (von, frei) = (von as f64, gross as f64 - sicht);
    // Ein Raum, der kleiner ist als das Bild, steht in der Mitte.
    if frei <= 0.0 { von + frei / 2.0 } else { v.clamp(von, von + frei) }
}

impl Kamera {
    pub fn neu(wie: (f64, f64, f64, f64), s: &Sicht) -> Kamera {
        let mut k = Kamera {
            wie, x: 0.0, y: 0.0, richtung: 0.0, schau: 0.0, raum: None, fahrt: None, wer: 0, neben: (0.0, 0.0),
            nach: (0.0, 0.0), alt: (0.0, 0.0), neu: (0.0, 0.0),
        };
        k.hin(s);
        k
    }

    /// Wenn alle neu anfangen, faehrt auch sie von vorn.
    pub fn von_vorn(&mut self) { self.fahrt = None; }

    /// Ohne Schwenk dorthin, wo die Figur ist. Faehrt sie von selbst und hat die
    /// Figur noch im Bild, bleibt sie.
    pub fn hin(&mut self, s: &Sicht) {
        let (b, h, ..) = self.wie;
        let (x, y) = (s.mitte.0 as f64 - self.neu.0, s.mitte.1 as f64 - self.neu.1);
        if !((-KNAPP..b + KNAPP).contains(&x) && (-KNAPP..h + KNAPP).contains(&y)) { self.fahrt = None; }
        (self.x, self.y) = s.fuss;
        self.richtung = s.blick as f64;
        self.schau = self.richtung * self.wie.2;
        self.raum = self.raum_von(s);
        (self.wer, self.neben) = (s.wer, self.zug(s));
        self.nach = (0.0, 0.0);
        if self.fahrt.is_none() && s.treibt != (0.0, 0.0) { self.fahrt = Some(self.ecke(s)); }
        self.neu = self.ecke(s);
        self.alt = self.neu;
    }

    /// Der Raum der Figur; wo sich zwei ueberdecken, bleibt es der bisherige.
    fn raum_von(&self, s: &Sicht) -> Option<usize> {
        let drin = |i: &usize| s.raeume.get(*i).is_some_and(|r| {
            (r.0..r.0 + r.2).contains(&s.mitte.0) && (r.1..r.1 + r.3).contains(&s.mitte.1)
        });
        self.raum.filter(drin).or_else(|| (0..s.raeume.len()).find(drin))
    }

    fn zug(&self, s: &Sicht) -> (f64, f64) {
        let (b, h) = (self.wie.0 * NEBEN.0, self.wie.1 * NEBEN.1);
        (s.mit.0.clamp(-b, b), s.mit.1.clamp(-h, h))
    }

    fn ecke(&self, s: &Sicht) -> (f64, f64) {
        let (b, h, ..) = self.wie;
        let r = self.raum.map_or(s.level, |i| s.raeume[i]);
        let (x, y) = (self.x + self.neben.0, self.y + self.neben.1);
        let (mut x, mut y) = (x + self.schau - b / 2.0, y - h * FUSS);
        if let Some(f) = self.fahrt {
            if s.treibt.0 != 0.0 { x = f.0; }
            if s.treibt.1 != 0.0 { y = f.1; }
        }
        (in_grenzen(x, r.0, r.2, b), in_grenzen(y, r.1, r.3, h))
    }

    /// Ein anderer Ausschnitt (Zoomen) gilt sofort, ohne neuen Schwenk.
    pub fn stellen(&mut self, wie: (f64, f64, f64, f64), s: &Sicht) {
        self.wie = wie;
        let e = self.ecke(s);
        let (dx, dy) = (e.0 + self.nach.0 - self.neu.0, e.1 + self.nach.1 - self.neu.1);
        self.alt = (self.alt.0 + dx, self.alt.1 + dy);
        self.neu = (self.neu.0 + dx, self.neu.1 + dy);
    }

    pub fn schritt(&mut self, s: &Sicht) {
        self.alt = self.neu;
        let (b, h, voraus, ruhe) = self.wie;
        if let Some(f) = self.fahrt.as_mut().filter(|_| !s.steht) {
            let l = s.level;
            *f = (in_grenzen(f.0 + s.treibt.0 * DT, l.0, l.2, b), in_grenzen(f.1 + s.treibt.1 * DT, l.1, l.3, h));
        }
        let (x, y) = s.fuss;
        if (x - self.x).abs() > ruhe {
            self.richtung = (x - self.x).signum();
            self.x = x - self.richtung * ruhe;
        }
        self.schau += (self.richtung * voraus - self.schau) * VORAUS * DT;
        if s.ruhig { self.y += (y - self.y) * HOCH * DT; }
        self.y = self.y.clamp(y - h * FALLEN, y + h * STEIGEN);
        let (raum, zug) = (self.raum_von(s), self.zug(s));
        self.neben.0 += (zug.0 - self.neben.0) * HOCH * DT;
        self.neben.1 += (zug.1 - self.neben.1) * HOCH * DT;
        if (raum, s.wer) != (self.raum, self.wer) {
            (self.raum, self.wer) = (raum, s.wer);
            let e = self.ecke(s);
            self.nach = (self.alt.0 - e.0, self.alt.1 - e.1);
        }
        self.nach = (self.nach.0 * (1.0 - WECHSEL * DT), self.nach.1 * (1.0 - WECHSEL * DT));
        let e = self.ecke(s);
        self.neu = (e.0 + self.nach.0, e.1 + self.nach.1);
    }
}
