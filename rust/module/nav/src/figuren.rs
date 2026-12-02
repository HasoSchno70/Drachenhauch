//! Figuren: Weg folgen, einander ausweichen (ORCA, Optimal Reciprocal
//! Collision Avoidance nach van den Berg, Guy, Lin und Manocha -- das
//! Verfahren hinter RVO2), auf dem Netz bleiben.
//!
//! Gleich auf jedem System: erst die neuen Geschwindigkeiten aller
//! Figuren, dann alle bewegen; Nachbarn in fester Folge (Abstand, Nummer).

use std::collections::BTreeMap;

use crate::geo::{p, P};
use crate::netz::{Netz, Welt};
use crate::weg;

/// Wie weit ORCA vorausschaut (Sekunden).
const HORIZONT: f64 = 1.0;
/// Hoechstens so viele Nachbarn je Figur.
const MAX_NACHBARN: usize = 12;
/// So lange kaum voran, dann `stuck`.
const STECKT_NACH: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modus { Bewegen, Steuern, Hindernis }

impl Modus {
    pub fn aus(w: &str) -> Option<Modus> {
        match w.to_ascii_lowercase().as_str() {
            "move" => Some(Modus::Bewegen),
            "steer" => Some(Modus::Steuern),
            "obstacle" => Some(Modus::Hindernis),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zustand { Ruht, Unterwegs, Angekommen, Unerreichbar, Steckt }

impl Zustand {
    pub fn wort(self) -> &'static str {
        match self {
            Zustand::Ruht => "idle",
            Zustand::Unterwegs => "moving",
            Zustand::Angekommen => "arrived",
            Zustand::Unerreichbar => "unreachable",
            Zustand::Steckt => "stuck",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Auftrag {
    Nichts,
    Ziel(P),
    Streifen { mitte: P, r: f64 },
    Fliehen { von: P, abstand: f64 },
    Folgen { wem: i64, abstand: f64 },
}

#[derive(Debug, Clone)]
pub struct Figur {
    pub pos: P,
    pub vel: P,
    pub radius: f64,
    pub tempo: f64,
    pub modus: Modus,
    pub auftrag: Auftrag,
    pub zustand: Zustand,
    pub winkel: f64,
    pub weg: Vec<P>,
    pub weg_i: usize,
    /// Fassung des Netzes, fuer die der Weg gilt (0 = keiner).
    weg_fassung: u64,
    /// Wohin der Weg fuehrt (Folgen: wo der andere stand).
    weg_ziel: P,
    steckt_zeit: f64,
    pruef_zeit: f64,
    vorher: P,
}

impl Figur {
    pub fn neu(pos: P, radius: f64, tempo: f64) -> Figur {
        Figur {
            pos, vel: P::default(), radius, tempo, modus: Modus::Bewegen, auftrag: Auftrag::Nichts,
            zustand: Zustand::Ruht, winkel: 0.0, weg: Vec::new(), weg_i: 0, weg_fassung: 0,
            weg_ziel: P::default(), steckt_zeit: 0.0, pruef_zeit: 0.0, vorher: pos,
        }
    }

    pub fn auftrag(&mut self, a: Auftrag) {
        self.auftrag = a;
        self.weg.clear();
        self.weg_i = 0;
        self.weg_fassung = 0;
        self.steckt_zeit = 0.0;
        self.zustand = if a == Auftrag::Nichts { Zustand::Ruht } else { Zustand::Unterwegs };
    }

    /// Der Rest des Weges ab der Figur.
    /// Lage und die Ecken, die noch kommen; leer, wenn die Figur keinen
    /// Weg geht (ruht, angekommen, unerreichbar, flieht geradeaus).
    pub fn restweg(&self) -> Vec<P> {
        if self.zustand != Zustand::Unterwegs || self.weg_i >= self.weg.len() { return Vec::new(); }
        let mut v = vec![self.pos];
        if self.weg_i < self.weg.len() { v.extend_from_slice(&self.weg[self.weg_i..]); }
        v
    }
}

/// Ein Zufall, der auf jedem System gleich laeuft (SplitMix64).
#[derive(Debug, Clone)]
pub struct Zufall(pub u64);

impl Zufall {
    pub fn zahl(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Ein Zufallspunkt auf dem Netz, im Kreis um m (r < 0: ueberall).
pub fn zufallspunkt(n: &Netz, z: &mut Zufall, m: P, r: f64) -> Option<P> {
    if r < 0.0 { return n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()); }
    for _ in 0..64 {
        let w = z.zahl() * std::f64::consts::TAU;
        let d = r * z.zahl().sqrt();
        let q = p(m.x + d * w.cos(), m.y + d * w.sin());
        if n.begehbar(q) { return Some(q); }
    }
    n.naechster(m)
}

// ------------------------------------------------------------------ ORCA

#[derive(Debug, Clone, Copy)]
struct Linie { punkt: P, richtung: P }

const EPS: f64 = 1e-9;

fn det(a: P, b: P) -> f64 { a.cross(b) }

fn lp1(linien: &[Linie], nr: usize, radius: f64, opt: P, richtung_opt: bool, ergebnis: &mut P) -> bool {
    let l = linien[nr];
    let skalar = l.punkt.dot(l.richtung);
    let diskr = skalar * skalar + radius * radius - l.punkt.len2();
    if diskr < 0.0 { return false; }
    let wurzel = diskr.sqrt();
    let mut t_links = -skalar - wurzel;
    let mut t_rechts = -skalar + wurzel;
    for i in 0..nr {
        let nenner = det(l.richtung, linien[i].richtung);
        let zaehler = det(linien[i].richtung, l.punkt - linien[i].punkt);
        if nenner.abs() <= EPS {
            if zaehler < 0.0 { return false; }
            continue;
        }
        let t = zaehler / nenner;
        if nenner >= 0.0 { t_rechts = t_rechts.min(t); } else { t_links = t_links.max(t); }
        if t_links > t_rechts { return false; }
    }
    if richtung_opt {
        *ergebnis = if opt.dot(l.richtung) > 0.0 { l.punkt + l.richtung * t_rechts } else { l.punkt + l.richtung * t_links };
    } else {
        let t = l.richtung.dot(opt - l.punkt);
        *ergebnis = l.punkt + l.richtung * t.clamp(t_links, t_rechts);
    }
    true
}

fn lp2(linien: &[Linie], radius: f64, opt: P, richtung_opt: bool, ergebnis: &mut P) -> usize {
    *ergebnis = if richtung_opt { opt * radius } else if opt.len2() > radius * radius { opt.norm() * radius } else { opt };
    for i in 0..linien.len() {
        if det(linien[i].richtung, linien[i].punkt - *ergebnis) > 0.0 {
            let vorher = *ergebnis;
            if !lp1(linien, i, radius, opt, richtung_opt, ergebnis) {
                *ergebnis = vorher;
                return i;
            }
        }
    }
    linien.len()
}

fn lp3(linien: &[Linie], beginn: usize, radius: f64, ergebnis: &mut P) {
    let mut abstand = 0.0;
    for i in beginn..linien.len() {
        if det(linien[i].richtung, linien[i].punkt - *ergebnis) > abstand {
            let mut proj: Vec<Linie> = Vec::with_capacity(i);
            for j in 0..i {
                let d = det(linien[i].richtung, linien[j].richtung);
                let punkt = if d.abs() <= EPS {
                    if linien[i].richtung.dot(linien[j].richtung) > 0.0 { continue; }
                    (linien[i].punkt + linien[j].punkt) * 0.5
                } else {
                    linien[i].punkt + linien[i].richtung * (det(linien[j].richtung, linien[i].punkt - linien[j].punkt) / d)
                };
                proj.push(Linie { punkt, richtung: (linien[j].richtung - linien[i].richtung).norm() });
            }
            let vorher = *ergebnis;
            let opt = p(-linien[i].richtung.y, linien[i].richtung.x);
            if lp2(&proj, radius, opt, true, ergebnis) < proj.len() { *ergebnis = vorher; }
            abstand = det(linien[i].richtung, linien[i].punkt - *ergebnis);
        }
    }
}

/// Die Halbebene, die Figur a gegen Figur b einhaelt (`anteil` = wie viel
/// des Ausweichens a uebernimmt: 0,5 gegenseitig, 1 gegen ein Hindernis).
fn orca_linie(a: &Figur, b: &Figur, anteil: f64, dt: f64) -> Linie {
    let rel_pos = b.pos - a.pos;
    let rel_vel = a.vel - b.vel;
    let dist2 = rel_pos.len2();
    let r = a.radius + b.radius;
    let r2 = r * r;
    let inv_h = 1.0 / HORIZONT;
    let (richtung, u);
    if dist2 > r2 {
        let w = rel_vel - rel_pos * inv_h;
        let w_len2 = w.len2();
        let skalar1 = w.dot(rel_pos);
        if skalar1 < 0.0 && skalar1 * skalar1 > r2 * w_len2 {
            let w_len = w_len2.sqrt();
            let einheit = w * (1.0 / w_len);
            richtung = p(einheit.y, -einheit.x);
            u = einheit * (r * inv_h - w_len);
        } else {
            let bein = (dist2 - r2).sqrt();
            richtung = if det(rel_pos, w) > 0.0 {
                p(rel_pos.x * bein - rel_pos.y * r, rel_pos.x * r + rel_pos.y * bein) * (1.0 / dist2)
            } else {
                -(p(rel_pos.x * bein + rel_pos.y * r, -rel_pos.x * r + rel_pos.y * bein) * (1.0 / dist2))
            };
            u = richtung * rel_vel.dot(richtung) - rel_vel;
        }
    } else {
        // Schon ueberlappt: in diesem Schritt auseinander.
        let inv_dt = 1.0 / dt;
        let w = rel_vel - rel_pos * inv_dt;
        let w_len = w.len();
        let einheit = if w_len > 0.0 { w * (1.0 / w_len) } else { p(1.0, 0.0) };
        richtung = p(einheit.y, -einheit.x);
        u = einheit * (r * inv_dt - w_len);
    }
    Linie { punkt: a.vel + u * anteil, richtung }
}

/// Die neue Geschwindigkeit nach ORCA.
fn ausweichen(linien: &[Linie], tempo: f64, wunsch: P) -> P {
    let mut v = P::default();
    let fehl = lp2(linien, tempo, wunsch, false, &mut v);
    if fehl < linien.len() { lp3(linien, fehl, tempo, &mut v); }
    v
}

// -------------------------------------------------------------- Schritt

pub struct Schar {
    pub figuren: BTreeMap<i64, Figur>,
    pub naechste: i64,
}

impl Schar {
    pub fn neu() -> Schar { Schar { figuren: BTreeMap::new(), naechste: 1 } }
}

/// Der Weg der Figur, frisch gesucht, wenn noetig. Liefert die Ecke, die
/// sie ansteuert, und ob es die letzte ist.
fn weg_pflegen(f: &mut Figur, n: &Netz, fassung: u64, ziel: P, nah: f64, dt: f64) -> Option<(P, bool)> {
    let mut neu = f.weg_fassung != fassung || f.weg.is_empty() || f.weg_ziel.dist(ziel) > nah;
    // Abgedraengt? Alle Viertelsekunde nachsehen, ob die naechste Ecke
    // noch frei zu sehen ist; sonst den Weg von hier neu suchen.
    f.pruef_zeit += dt;
    if !neu && f.pruef_zeit >= 0.25 {
        f.pruef_zeit = 0.0;
        let i = f.weg_i.min(f.weg.len() - 1);
        if n.strahl(f.pos, f.weg[i]) < 1.0 - 1e-6 { neu = true; }
    }
    if neu {
        f.pruef_zeit = 0.0;
        f.weg_ziel = ziel;
        f.weg_fassung = fassung;
        match weg::suchen(n, f.pos, ziel, false) {
            Some(w) => { f.weg = w; f.weg_i = 1; }
            None => { f.weg.clear(); f.weg_i = 0; return None; }
        }
    }
    let wechsel = (f.radius * 0.75).max(2.0);
    while f.weg_i + 1 < f.weg.len() && f.pos.dist(f.weg[f.weg_i]) < wechsel { f.weg_i += 1; }
    let i = f.weg_i.min(f.weg.len() - 1);
    Some((f.weg[i], i + 1 == f.weg.len()))
}

fn ansteuern(f: &Figur, ecke: P, letzte: bool) -> P {
    let d = ecke - f.pos;
    let l = d.len();
    if l <= 0.0 { return P::default(); }
    let tempo = if letzte {
        let bremsweg = (2.0 * f.radius).max(f.tempo * 0.25).max(1e-9);
        f.tempo * (l / bremsweg).min(1.0)
    } else { f.tempo };
    d * (tempo / l)
}

/// Ein Schritt fuer alle Figuren.
pub fn schritt(welt: &mut Welt, schar: &mut Schar, zufall: &mut Zufall, dt: f64) {
    let fassung = { welt.netz(); welt.fassung };
    let n = welt.netz_gebaut().expect("gerade gebaut");
    let ids: Vec<i64> = schar.figuren.keys().copied().collect();
    let lagen: BTreeMap<i64, P> = schar.figuren.iter().map(|(&i, f)| (i, f.pos)).collect();

    // 1. Wunschgeschwindigkeiten
    let mut wunsch: BTreeMap<i64, P> = BTreeMap::new();
    for &id in &ids {
        let f = schar.figuren.get_mut(&id).unwrap();
        if f.modus == Modus::Hindernis { continue; }
        let ankunft = (f.radius * 0.25).max(1.0);
        let w = match f.auftrag {
            Auftrag::Nichts => P::default(),
            Auftrag::Ziel(z) => match weg_pflegen(f, n, fassung, z, 0.0, dt) {
                None => { f.zustand = Zustand::Unerreichbar; f.auftrag = Auftrag::Nichts; P::default() }
                Some((ecke, letzte)) => {
                    if letzte && f.pos.dist(ecke) < ankunft {
                        f.zustand = Zustand::Angekommen;
                        f.auftrag = Auftrag::Nichts;
                        P::default()
                    } else { ansteuern(f, ecke, letzte) }
                }
            },
            Auftrag::Streifen { mitte, r } => {
                let am_ziel = f.weg.is_empty() || (f.weg_i + 1 >= f.weg.len() && f.pos.dist(f.weg_ziel) < ankunft * 4.0);
                if am_ziel || f.weg_fassung != fassung {
                    if let Some(q) = zufallspunkt(n, zufall, mitte, r) { f.weg.clear(); f.weg_ziel = q; f.weg_fassung = 0; }
                }
                let ziel = f.weg_ziel;
                match weg_pflegen(f, n, fassung, ziel, 0.0, dt) {
                    Some((ecke, _)) => ansteuern(f, ecke, false),
                    None => { f.weg.clear(); P::default() }
                }
            }
            Auftrag::Fliehen { von, abstand } => {
                let d = f.pos - von;
                if d.len() >= abstand {
                    f.zustand = Zustand::Angekommen;
                    P::default()
                } else {
                    f.zustand = Zustand::Unterwegs;
                    let r = if d.len2() > 0.0 { d.norm() } else { let w = zufall.zahl() * std::f64::consts::TAU; p(w.cos(), w.sin()) };
                    r * f.tempo
                }
            }
            Auftrag::Folgen { wem, abstand } => match lagen.get(&wem) {
                None => { f.auftrag = Auftrag::Nichts; f.zustand = Zustand::Ruht; P::default() }
                Some(&ziel) => {
                    if f.pos.dist(ziel) <= abstand {
                        f.zustand = Zustand::Angekommen;
                        P::default()
                    } else {
                        f.zustand = Zustand::Unterwegs;
                        let nah = f.radius.max(1.0);
                        match weg_pflegen(f, n, fassung, ziel, nah, dt) {
                            Some((ecke, letzte)) => {
                                let mut v = ansteuern(f, ecke, false);
                                if letzte {
                                    let rest = f.pos.dist(ziel) - abstand;
                                    let bremsweg = (2.0 * f.radius).max(f.tempo * 0.25).max(1e-9);
                                    v = v * (rest / bremsweg).clamp(0.0, 1.0);
                                }
                                v
                            }
                            None => { f.zustand = Zustand::Unerreichbar; P::default() }
                        }
                    }
                }
            },
        };
        // Ein Hauch Zufall gegen Patt bei genau gegenueber stehenden Figuren.
        let w = if w.len2() > 0.0 {
            let winkel = zufall.zahl() * std::f64::consts::TAU;
            w + p(winkel.cos(), winkel.sin()) * (f.tempo * 1e-3)
        } else { w };
        wunsch.insert(id, w);
    }

    // 2. Ausweichen (alle neuen Geschwindigkeiten, bevor sich jemand bewegt)
    let max_r = schar.figuren.values().map(|f| f.radius).fold(0.0, f64::max);
    let max_v = schar.figuren.values().map(|f| f.tempo).fold(0.0, f64::max);
    let zelle = (HORIZONT * 2.0 * max_v + 2.0 * max_r).max(1.0);
    let mut faecher: BTreeMap<(i64, i64), Vec<i64>> = BTreeMap::new();
    for (&id, f) in &schar.figuren {
        faecher.entry(((f.pos.x / zelle).floor() as i64, (f.pos.y / zelle).floor() as i64)).or_default().push(id);
    }
    let mut neu: BTreeMap<i64, P> = BTreeMap::new();
    for (&id, &w) in &wunsch {
        let a = &schar.figuren[&id];
        let reichweite = HORIZONT * (a.tempo + max_v) + a.radius + max_r;
        let (cx, cy) = ((a.pos.x / zelle).floor() as i64, (a.pos.y / zelle).floor() as i64);
        let mut nachbarn: Vec<(f64, i64)> = Vec::new();
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(v) = faecher.get(&(cx + dx, cy + dy)) {
                    for &j in v {
                        if j == id { continue; }
                        let d = schar.figuren[&j].pos.dist2(a.pos);
                        if d < reichweite * reichweite { nachbarn.push((d, j)); }
                    }
                }
            }
        }
        nachbarn.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        nachbarn.truncate(MAX_NACHBARN);
        let linien: Vec<Linie> = nachbarn.iter().map(|&(_, j)| {
            let b = &schar.figuren[&j];
            let anteil = if b.modus == Modus::Hindernis { 1.0 } else { 0.5 };
            orca_linie(a, b, anteil, dt.max(1e-6))
        }).collect();
        neu.insert(id, if linien.is_empty() { if w.len() > a.tempo { w.norm() * a.tempo } else { w } } else { ausweichen(&linien, a.tempo, w) });
    }

    // 3. Bewegen, auf dem Netz bleiben, Zustand
    for &id in &ids {
        let f = schar.figuren.get_mut(&id).unwrap();
        match f.modus {
            Modus::Hindernis => {
                f.vel = if dt > 0.0 { (f.pos - f.vorher) * (1.0 / dt) } else { P::default() };
            }
            Modus::Steuern => { f.vel = neu[&id]; }
            Modus::Bewegen => {
                let v = neu[&id];
                let alt = f.pos;
                let mut ziel = alt + v * dt;
                if !n.begehbar(ziel) { ziel = n.naechster(ziel).unwrap_or(alt); }
                f.pos = ziel;
                f.vel = if dt > 0.0 { (ziel - alt) * (1.0 / dt) } else { v };
                let will = wunsch.get(&id).map_or(false, |w| w.len2() > 0.0);
                if will && dt > 0.0 {
                    if f.vel.len() < 0.1 * f.tempo { f.steckt_zeit += dt; } else { f.steckt_zeit = 0.0; }
                    if f.steckt_zeit >= STECKT_NACH { f.zustand = Zustand::Steckt; }
                    else if f.zustand == Zustand::Steckt || f.zustand == Zustand::Ruht { f.zustand = Zustand::Unterwegs; }
                } else { f.steckt_zeit = 0.0; }
            }
        }
        if f.vel.len2() > 1e-12 { f.winkel = f.vel.y.atan2(f.vel.x).to_degrees(); }
        f.vorher = f.pos;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netz::Welt;

    fn raum() -> Welt {
        let mut w = Welt::neu(5.0);
        w.umriss_setzen(vec![p(0.0, 0.0), p(400.0, 0.0), p(400.0, 300.0), p(0.0, 300.0)]);
        w
    }

    #[test]
    fn zwei_auf_gegenkurs_beruehren_sich_nie() {
        let mut w = raum();
        let mut s = Schar::neu();
        let mut z = Zufall(1);
        s.figuren.insert(1, Figur::neu(p(50.0, 150.0), 10.0, 80.0));
        s.figuren.insert(2, Figur::neu(p(350.0, 150.0), 10.0, 80.0));
        s.figuren.get_mut(&1).unwrap().auftrag(Auftrag::Ziel(p(350.0, 150.0)));
        s.figuren.get_mut(&2).unwrap().auftrag(Auftrag::Ziel(p(50.0, 150.0)));
        let mut naechst = f64::INFINITY;
        for _ in 0..600 {
            schritt(&mut w, &mut s, &mut z, 1.0 / 60.0);
            naechst = naechst.min(s.figuren[&1].pos.dist(s.figuren[&2].pos));
        }
        assert!(naechst >= 19.0, "zu nah: {}", naechst);
        assert_eq!(s.figuren[&1].zustand, Zustand::Angekommen);
        assert_eq!(s.figuren[&2].zustand, Zustand::Angekommen);
    }

    #[test]
    fn achtzig_durch_eine_tuer() {
        // Zwei Raeume, eine Tuer von 60 Einheiten in der Mitte.
        let mut w = Welt::neu(6.0);
        w.umriss_setzen(vec![p(0.0, 0.0), p(800.0, 0.0), p(800.0, 400.0), p(0.0, 400.0)]);
        w.hindernis(vec![p(390.0, 0.0), p(410.0, 0.0), p(410.0, 170.0), p(390.0, 170.0)], None, true);
        w.hindernis(vec![p(390.0, 230.0), p(410.0, 230.0), p(410.0, 400.0), p(390.0, 400.0)], None, true);
        let mut s = Schar::neu();
        let mut z = Zufall(7);
        for i in 0..80 {
            let (x, y) = (40.0 + (i % 8) as f64 * 40.0, 40.0 + (i / 8) as f64 * 34.0);
            let mut f = Figur::neu(p(x, y), 6.0, 90.0);
            f.auftrag(Auftrag::Ziel(p(800.0 - x, y)));
            s.figuren.insert(i + 1, f);
        }
        let mut sekunden = 0.0;
        while sekunden < 60.0 && s.figuren.values().any(|f| f.zustand != Zustand::Angekommen) {
            schritt(&mut w, &mut s, &mut z, 1.0 / 30.0);
            sekunden += 1.0 / 30.0;
        }
        let fehlt: Vec<_> = s.figuren.iter().filter(|(_, f)| f.zustand != Zustand::Angekommen).map(|(i, f)| (*i, f.zustand, f.pos, f.auftrag, f.vel, f.weg_i, f.weg.len())).collect();
        assert!(fehlt.is_empty(), "nicht angekommen nach {:.0} s: {:?}", sekunden, fehlt);
        eprintln!("alle angekommen nach {:.1} s", sekunden);
        // keine Figur steht in einer Wand
        let n = w.netz();
        for f in s.figuren.values() { assert!(n.begehbar(f.pos), "in der Wand: {:?}", f.pos); }
    }

    #[test]
    fn gleiche_eingaben_gleiche_lagen() {
        let lauf = || {
            let mut w = raum();
            w.hindernis(vec![p(180.0, 100.0), p(220.0, 100.0), p(220.0, 200.0), p(180.0, 200.0)], None, true);
            let mut s = Schar::neu();
            let mut z = Zufall(3);
            for i in 0..20 {
                let mut f = Figur::neu(p(20.0 + i as f64 * 3.0, 20.0 + i as f64 * 12.0), 5.0, 70.0);
                f.auftrag(Auftrag::Streifen { mitte: p(200.0, 150.0), r: 150.0 });
                s.figuren.insert(i + 1, f);
            }
            for _ in 0..1000 { schritt(&mut w, &mut s, &mut z, 1.0 / 60.0); }
            s.figuren.values().map(|f| (f.pos.x.to_bits(), f.pos.y.to_bits())).collect::<Vec<_>>()
        };
        assert_eq!(lauf(), lauf());
    }

    #[test]
    fn hindernis_figur_wird_umgangen() {
        let mut w = raum();
        let mut s = Schar::neu();
        let mut z = Zufall(5);
        let mut spieler = Figur::neu(p(200.0, 150.0), 12.0, 100.0);
        spieler.modus = Modus::Hindernis;
        s.figuren.insert(1, spieler);
        let mut f = Figur::neu(p(60.0, 150.0), 8.0, 80.0);
        f.auftrag(Auftrag::Ziel(p(340.0, 150.0)));
        s.figuren.insert(2, f);
        let mut naechst = f64::INFINITY;
        for _ in 0..600 {
            schritt(&mut w, &mut s, &mut z, 1.0 / 60.0);
            naechst = naechst.min(s.figuren[&2].pos.dist(p(200.0, 150.0)));
        }
        assert!(naechst >= 19.0, "zu nah am Spieler: {}", naechst);
        assert_eq!(s.figuren[&1].pos, p(200.0, 150.0));
        assert_eq!(s.figuren[&2].zustand, Zustand::Angekommen);
    }
}
