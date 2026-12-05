//! Die Weltkarte: ein Block `world` mit einer Karte aus Wegen (`-`, `|`, `+`)
//! und Knoten (`@` der Anfang, sonst ein Zeichen fuer ein Level). Eine Figur
//! geht darauf von Knoten zu Knoten; von einem Knoten fort kommt sie, wenn sein
//! Level geschafft ist oder das am anderen Ende des Wegs.

use std::collections::BTreeSet;

use crate::sprache::{gleich, Katalog};

/// Rechts, unten, links, oben.
pub const RICHTUNGEN: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

#[derive(Clone, Debug, Default)]
pub struct Weltkarte {
    pub name: String,
    pub titel: String,
    /// Zeile des Kopfs.
    pub zeile: usize,
    /// (Zeile der Datei, Text)
    pub reihen: Vec<(usize, String)>,
    /// Zeichen eines Knotens, sein Level und die Zeile.
    pub zeichen: Vec<(char, String, usize)>,
    pub breite: i32,
    pub hoehe: i32,
    pub knoten: Vec<Knoten>,
    /// Der Knoten `@`.
    pub anfang: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Knoten {
    pub x: i32,
    pub y: i32,
    /// `None` = der Anfang.
    pub level: Option<String>,
    /// Je Richtung der Weg: der Knoten am Ende und die Zellen bis dorthin (mit beiden Knoten).
    pub wege: [Option<(usize, Vec<(i32, i32)>)>; 4],
}

/// Unterwegs auf der Weltkarte.
#[derive(Clone, Debug)]
pub struct Reise {
    pub welt: usize,
    pub knoten: usize,
    /// Wohin, auf welchen Zellen, und wie weit schon (in Zellen).
    pub weg: Option<(usize, Vec<(i32, i32)>, f64)>,
}

fn ist_weg(c: char) -> bool { matches!(c, '-' | '|' | '+') }

impl Weltkarte {
    fn zeichen_bei(&self, x: i32, y: i32) -> char {
        if y < 0 || x < 0 || y >= self.hoehe { return '.'; }
        self.reihen[y as usize].1.chars().nth(x as usize).unwrap_or('.')
    }

    fn knoten_bei(&self, x: i32, y: i32) -> Option<usize> { self.knoten.iter().position(|k| (k.x, k.y) == (x, y)) }

    /// Die Karte lesen, wenn die ganze Datei gelesen ist: Knoten finden und jeden
    /// Weg bis zum naechsten Knoten verfolgen.
    pub fn bauen(&mut self, k: &Katalog) -> Result<(), (usize, String)> {
        let kopf = self.zeile;
        if self.reihen.is_empty() { return Err((kopf, format!("world {}: es fehlt map", self.name))); }
        self.hoehe = self.reihen.len() as i32;
        self.breite = self.reihen.iter().map(|r| r.1.chars().count()).max().unwrap_or(0) as i32;
        for (z, level, nr) in &self.zeichen {
            k.level(level).map_err(|e| (*nr, e))?;
            if *z == '@' || *z == '.' || ist_weg(*z) { return Err((*nr, format!("{} ist auf der Weltkarte schon vergeben", z))); }
        }
        let mut anfang = None;
        for (y, (nr, reihe)) in self.reihen.iter().enumerate() {
            for (x, c) in reihe.chars().enumerate() {
                if c == '.' || ist_weg(c) { continue; }
                let level = if c == '@' {
                    if anfang.is_some() { return Err((*nr, "@ steht zweimal auf der Weltkarte".into())); }
                    anfang = Some(self.knoten.len());
                    None
                } else {
                    let l = self.zeichen.iter().find(|z| z.0 == c).ok_or_else(|| (*nr, format!("{} steht auf der Weltkarte ohne = (o = level)", c)))?;
                    Some(l.1.clone())
                };
                self.knoten.push(Knoten { x: x as i32, y: y as i32, level, wege: Default::default() });
            }
        }
        self.anfang = anfang.ok_or((kopf, format!("world {}: auf der Karte fehlt der Anfang @", self.name)))?;
        for i in 0..self.knoten.len() {
            for (r, (dx, dy)) in RICHTUNGEN.iter().enumerate() {
                let (kx, ky) = (self.knoten[i].x, self.knoten[i].y);
                let mut zellen = vec![(kx, ky)];
                let (mut vor, mut jetzt) = ((kx, ky), (kx + dx, ky + dy));
                if self.zeichen_bei(jetzt.0, jetzt.1) == '.' { continue; }
                loop {
                    zellen.push(jetzt);
                    if let Some(j) = self.knoten_bei(jetzt.0, jetzt.1) {
                        self.knoten[i].wege[r] = Some((j, zellen));
                        break;
                    }
                    let weiter: Vec<(i32, i32)> = RICHTUNGEN.iter().map(|(a, b)| (jetzt.0 + a, jetzt.1 + b))
                        .filter(|&p| p != vor && self.zeichen_bei(p.0, p.1) != '.').collect();
                    if weiter.len() != 1 {
                        let nr = self.reihen[jetzt.1 as usize].0;
                        return Err((nr, if weiter.is_empty() { format!("der Weg in Spalte {} endet ohne Knoten", jetzt.0) }
                            else { format!("der Weg in Spalte {} verzweigt sich ohne Knoten", jetzt.0) }));
                    }
                    (vor, jetzt) = (jetzt, weiter[0]);
                }
            }
        }
        Ok(())
    }

    /// Ist der Knoten geschafft? Der Anfang ist es immer.
    pub fn fertig(&self, i: usize, geschafft: &BTreeSet<String>) -> bool {
        self.knoten[i].level.as_ref().is_none_or(|l| geschafft.contains(&l.to_lowercase()))
    }

    /// Wie ein Feld aussieht: "" leer, "path", "start", "done", "open" oder "locked".
    pub fn stand(&self, x: i32, y: i32, geschafft: &BTreeSet<String>) -> &'static str {
        let Some(i) = self.knoten_bei(x, y) else { return if ist_weg(self.zeichen_bei(x, y)) { "path" } else { "" } };
        if self.knoten[i].level.is_none() { return "start"; }
        if self.fertig(i, geschafft) { return "done"; }
        let offen = self.knoten[i].wege.iter().flatten().any(|(j, _)| self.fertig(*j, geschafft));
        if offen { "open" } else { "locked" }
    }
}

/// Wo die Figur auf der Weltkarte steht, in Zellen (Mitte = +0.5).
pub fn lage(welt: &Weltkarte, r: &Reise) -> (f64, f64) {
    match &r.weg {
        None => (welt.knoten[r.knoten].x as f64, welt.knoten[r.knoten].y as f64),
        Some((_, zellen, s)) => {
            let n = (s.floor() as usize).min(zellen.len() - 2);
            let f = s - n as f64;
            let (a, b) = (zellen[n], zellen[n + 1]);
            (a.0 as f64 + (b.0 - a.0) as f64 * f, a.1 as f64 + (b.1 - a.1) as f64 * f)
        }
    }
}

/// Wo eine neue Reise anfaengt: am Knoten des Levels `zuletzt`, sonst am Anfang.
pub fn anfangen(k: &Katalog, welt: usize, zuletzt: &str) -> Reise {
    let w = &k.welten[welt];
    let knoten = w.knoten.iter().position(|n| n.level.as_ref().is_some_and(|l| gleich(l, zuletzt))).unwrap_or(w.anfang);
    Reise { welt, knoten, weg: None }
}

/// Los in diese Richtung, wenn dort ein Weg ist und er offen ist.
pub fn losgehen(k: &Katalog, r: &mut Reise, (dx, dy): (f64, f64), geschafft: &BTreeSet<String>) -> bool {
    if r.weg.is_some() || (dx == 0.0 && dy == 0.0) { return false; }
    let richtung = if dx.abs() >= dy.abs() { if dx > 0.0 { 0 } else { 2 } } else if dy > 0.0 { 1 } else { 3 };
    let w = &k.welten[r.welt];
    let Some((ziel, zellen)) = &w.knoten[r.knoten].wege[richtung] else { return false };
    if !w.fertig(r.knoten, geschafft) && !w.fertig(*ziel, geschafft) { return false; }
    r.weg = Some((*ziel, zellen.clone(), 0.0));
    true
}

/// `zellen` Zellen weiter; liefert, ob sie dabei ankam.
pub fn gehen(r: &mut Reise, zellen: f64) -> bool {
    let Some((ziel, weg, s)) = &mut r.weg else { return false };
    *s += zellen;
    if *s < (weg.len() - 1) as f64 { return false; }
    r.knoten = *ziel;
    r.weg = None;
    true
}
