//! Die Spur der Figur durch ein Level: 30 Orte je Sekunde, dazu was sie tat.
//! Als Text gespeichert laeuft sie spaeter als Geist mit. Es ist die Spur und
//! nicht die Tasten: sie stimmt auch, wenn das Programm die Figur stoesst
//! oder die Karte sich aendert.

use crate::figur::Zustand;
use crate::welt::JE_SEKUNDE;

const KEIN: &str = "das ist kein Lauf von HOP_REPLAY$";
/// So viele Schritte liegen zwischen zwei Orten.
const TEIL: u32 = 4;
/// Nach einer Stunde hoert die Aufzeichnung auf.
const MAX_ORTE: usize = 108_000;
const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// Die Reihenfolge steht in gespeicherten Laeufen. Mehr als 16 fasst ein
/// Zeichen nicht: ein weiterer Zustand braucht ein neues Format.
const ZUSTAENDE: [Zustand; 16] = [
    Zustand::Steht, Zustand::Laeuft, Zustand::Bremst, Zustand::Springt, Zustand::Faellt, Zustand::Geduckt, Zustand::Rutscht,
    Zustand::Klettert, Zustand::Schwimmt, Zustand::Dash, Zustand::Getroffen, Zustand::Tot, Zustand::Fliegt,
    Zustand::Haengt, Zustand::Schiebt, Zustand::Schwingt,
];

/// Ein Ort in halben Pixeln (Mitte der Fuesse).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ort {
    x: i32,
    y: i32,
    zustand: u8,
    rechts: bool,
    /// Hierher wurde sie versetzt: dazwischen liegt kein Weg.
    sprung: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spur {
    /// Schritte, bis der Lauf zu Ende war.
    pub dauer: u32,
    orte: Vec<Ort>,
    versetzt: bool,
}

/// Eine Zahl in Haeppchen zu 5 Bit, das Vorzeichen im niedrigsten Bit.
fn schreiben(aus: &mut String, n: i32) {
    let mut u = ((n as u32) << 1) ^ ((n >> 31) as u32);
    loop {
        let teil = u & 31;
        u >>= 5;
        aus.push(ZEICHEN[(teil | if u > 0 { 32 } else { 0 }) as usize] as char);
        if u == 0 { return; }
    }
}

fn zeichen(it: &mut std::slice::Iter<u8>) -> Option<u32> {
    let c = it.next()?;
    ZEICHEN.iter().position(|z| z == c).map(|i| i as u32)
}

fn lesen(it: &mut std::slice::Iter<u8>) -> Option<i32> {
    let mut u = 0u32;
    for n in 0..7 {
        let c = zeichen(it)?;
        u |= (c & 31) << (5 * n);
        if c < 32 { return Some((u >> 1) as i32 ^ -((u & 1) as i32)); }
    }
    None
}

impl Spur {
    pub fn versetzen(&mut self) { self.versetzt = true; }

    /// Ein Schritt ist vorbei, der `dauer`-te des Laufs (0 = der Anfang).
    pub fn merken(&mut self, dauer: u32, (x, y): (f64, f64), z: Zustand, blick: i32) {
        self.dauer = dauer;
        // Neuere Zustaende als die 16 sieht man einem Geist nicht an.
        let z = match z { Zustand::Gleitet | Zustand::Stampft => Zustand::Faellt, Zustand::Schlittert => Zustand::Bremst, Zustand::Rollt | Zustand::Spannt => Zustand::Geduckt, Zustand::Kanone | Zustand::Rohr => Zustand::Steht, z => z };
        if dauer % TEIL != 0 || self.orte.len() >= MAX_ORTE { return; }
        self.orte.push(Ort {
            x: (x * 2.0).round() as i32, y: (y * 2.0).round() as i32, rechts: blick > 0, sprung: self.versetzt,
            zustand: ZUSTAENDE.iter().position(|a| *a == z).unwrap_or(0) as u8,
        });
        self.versetzt = false;
    }

    pub fn text(&self, level: &str) -> String {
        let mut aus = format!("hop1:{}:", self.dauer);
        let (mut x, mut y) = (0, 0);
        for o in &self.orte {
            schreiben(&mut aus, o.x - x);
            schreiben(&mut aus, o.y - y);
            (x, y) = (o.x, o.y);
            aus.push(ZEICHEN[(o.zustand as usize) * 4 + o.rechts as usize * 2 + o.sprung as usize] as char);
        }
        aus + ":" + level
    }

    /// Der Lauf und der Name seines Levels.
    pub fn aus(text: &str) -> Result<(Spur, &str), String> {
        Spur::aus_(text).ok_or_else(|| KEIN.to_string())
    }

    fn aus_(text: &str) -> Option<(Spur, &str)> {
        let mut t = text.trim().splitn(4, ':');
        if t.next()? != "hop1" { return None; }
        let dauer = t.next()?.parse().ok()?;
        let mut it = t.next()?.as_bytes().iter();
        let (mut x, mut y) = (0i32, 0i32);
        let mut orte = vec![];
        while !it.as_slice().is_empty() {
            x = x.checked_add(lesen(&mut it)?)?;
            y = y.checked_add(lesen(&mut it)?)?;
            let n = zeichen(&mut it)?;
            if orte.len() >= MAX_ORTE { return None; }
            orte.push(Ort { x, y, zustand: (n / 4) as u8, rechts: n & 2 > 0, sprung: n & 1 > 0 });
        }
        if orte.is_empty() { return None; }
        Some((Spur { dauer, orte, versetzt: false }, t.next()?))
    }

    pub fn sekunden(&self) -> f64 { self.dauer as f64 / JE_SEKUNDE }

    /// Wo die Figur nach so vielen Schritten war, was sie tat (`None`, wenn
    /// der Lauf vorbei ist) und wohin sie schaute.
    pub fn bei(&self, schritte: f64) -> ((f64, f64), Option<Zustand>, i32) {
        let t = schritte.max(0.0) / TEIL as f64;
        let i = (t as usize).min(self.orte.len() - 1);
        let a = self.orte[i];
        let b = self.orte.get(i + 1).copied().filter(|b| !b.sprung).unwrap_or(a);
        let teil = (t - i as f64).min(1.0);
        let m = |a: i32, b: i32| (a as f64 + (b as f64 - a as f64) * teil) / 2.0;
        let zustand = (schritte < self.dauer as f64).then(|| ZUSTAENDE[a.zustand as usize]);
        ((m(a.x, b.x), m(a.y, b.y)), zustand, if a.rechts { 1 } else { -1 })
    }
}
