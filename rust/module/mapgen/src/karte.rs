//! Die Rechnungen der Kartenerzeugung -- ohne Laufzeit, mit `cargo test`
//! pruefbar. Entwurf: docs/intern/entwurf-modul-mapgen.md.
//!
//! Eine Karte ist ein Rechteck `breite` x `hoehe` in Indexfolge
//! `row * breite + col` (wie grid) mit benannten Ebenen aus f64. Alles
//! haengt nur am Keim: dieselben Argumente geben auf jedem System dieselbe
//! Karte (nur + - * /, floor, sqrt).

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};

const S3_2: f64 = 0.866_025_403_784_438_6;
const KEIN: usize = usize::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lage {
    Quadrat4,
    Quadrat8,
    HexSpitz,
    HexFlach,
}

impl Lage {
    pub fn aus_text(t: &str) -> Option<Lage> {
        match t.trim().to_ascii_lowercase().as_str() {
            "square" | "square4" => Some(Lage::Quadrat4),
            "square8" => Some(Lage::Quadrat8),
            "hex" | "hex-pointy" => Some(Lage::HexSpitz),
            "hex-flat" => Some(Lage::HexFlach),
            _ => None,
        }
    }
    fn ist_hex(self) -> bool { matches!(self, Lage::HexSpitz | Lage::HexFlach) }
}

// ------------------------------------------------------------- Zufall

/// splitmix64: klein, schnell, auf jedem System gleich.
pub struct Zufall(u64);

impl Zufall {
    pub fn neu(keim: u64) -> Zufall { Zufall(keim) }

    pub fn naechste(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Gleichverteilt in [0, 1).
    pub fn zahl(&mut self) -> f64 { (self.naechste() >> 11) as f64 / (1u64 << 53) as f64 }

    pub fn bis(&mut self, n: usize) -> usize { (self.naechste() % n as u64) as usize }
}

/// FNV-1a ueber einen Text: der Anteil des Ebenennamens am Strom.
fn fnv(t: &str) -> u64 {
    t.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

// ------------------------------------------------------------ Rauschen

/// Perlin-Gradientenrauschen (verbesserte Fassung), Tafel aus dem Keim.
pub struct Perlin {
    p: [u8; 512],
}

impl Perlin {
    pub fn neu(z: &mut Zufall) -> Perlin {
        let mut t: Vec<u8> = (0..=255).collect();
        for i in (1..256).rev() {
            let j = z.bis(i + 1);
            t.swap(i, j);
        }
        let mut p = [0u8; 512];
        for i in 0..512 { p[i] = t[i & 255]; }
        Perlin { p }
    }

    fn grad(h: u8, x: f64, y: f64) -> f64 {
        match h & 7 {
            0 => x + y,
            1 => -x + y,
            2 => x - y,
            3 => -x - y,
            4 => x,
            5 => -x,
            6 => y,
            _ => -y,
        }
    }

    fn fade(t: f64) -> f64 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }

    /// Ungefaehr in -1..1, stetig, 0 auf ganzen Zahlen.
    pub fn wert(&self, x: f64, y: f64) -> f64 {
        let (fx, fy) = (x.floor(), y.floor());
        let (xi, yi) = ((fx as i64 & 255) as usize, (fy as i64 & 255) as usize);
        let (xf, yf) = (x - fx, y - fy);
        let (u, v) = (Self::fade(xf), Self::fade(yf));
        let p = &self.p;
        let aa = p[p[xi] as usize + yi];
        let ab = p[p[xi] as usize + yi + 1];
        let ba = p[p[xi + 1] as usize + yi];
        let bb = p[p[xi + 1] as usize + yi + 1];
        let l = |a: f64, b: f64, t: f64| a + t * (b - a);
        l(l(Self::grad(aa, xf, yf), Self::grad(ba, xf - 1.0, yf), u),
          l(Self::grad(ab, xf, yf - 1.0), Self::grad(bb, xf - 1.0, yf - 1.0), u), v)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rauschart {
    Fbm,
    Grate,
    Kuppen,
}

impl Rauschart {
    pub fn aus_text(t: &str) -> Option<Rauschart> {
        match t.trim().to_ascii_lowercase().as_str() {
            "fbm" | "" => Some(Rauschart::Fbm),
            "ridged" => Some(Rauschart::Grate),
            "billow" => Some(Rauschart::Kuppen),
            _ => None,
        }
    }
}

// --------------------------------------------------------------- Karte

pub struct Karte {
    pub lage: Lage,
    pub ungerade: bool,
    pub breite: usize,
    pub hoehe: usize,
    pub keim: u64,
    pub ebenen: HashMap<String, Vec<f64>>,
}

/// Eintrag einer Warteschlange: kleinster Wert zuerst, dann Reihenfolge.
struct Eintrag {
    wert: f64,
    nr: u64,
    feld: usize,
    von: usize,
}
impl PartialEq for Eintrag {
    fn eq(&self, o: &Self) -> bool { self.cmp(o) == Ordering::Equal }
}
impl Eq for Eintrag {}
impl PartialOrd for Eintrag {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) }
}
impl Ord for Eintrag {
    fn cmp(&self, o: &Self) -> Ordering { o.wert.total_cmp(&self.wert).then(o.nr.cmp(&self.nr)) }
}

pub fn ebenenname(t: &str) -> String { t.trim().to_lowercase() }

impl Karte {
    pub fn neu(breite: usize, hoehe: usize, keim: u64, lage: Lage, ungerade: bool) -> Karte {
        Karte { lage, ungerade, breite, hoehe, keim, ebenen: HashMap::new() }
    }

    pub fn n(&self) -> usize { self.breite * self.hoehe }

    /// Ein eigener Strom je Befehl und Ebene.
    fn strom(&self, name: &str, art: u64) -> Zufall {
        let mut z = Zufall::neu(self.keim ^ fnv(name).rotate_left(17) ^ art.wrapping_mul(0x9E37_79B9));
        z.naechste();
        z
    }

    fn versetzt(&self, k: usize) -> bool { (k % 2 == 1) == self.ungerade }

    /// Wo das Feld liegt (Abstand zweier Nachbarn = 1, Diagonale bei Quadraten sqrt 2).
    pub fn lage_von(&self, i: usize) -> (f64, f64) {
        let (c, r) = ((i % self.breite) as f64, (i / self.breite) as f64);
        match self.lage {
            Lage::Quadrat4 | Lage::Quadrat8 => (c, r),
            Lage::HexSpitz => (c + if self.versetzt(i / self.breite) { 0.5 } else { 0.0 }, r * S3_2),
            Lage::HexFlach => (c * S3_2, r + if self.versetzt(i % self.breite) { 0.5 } else { 0.0 }),
        }
    }

    /// Die Nachbarn je Richtung, `None` ausserhalb der Karte. `ring` nimmt
    /// bei Quadraten die 8 ringsum (Hoehlen), sonst die der Lage.
    fn nachbarn_roh(&self, i: usize, ring: bool) -> Vec<Option<usize>> {
        let (c, r) = ((i % self.breite) as i64, (i / self.breite) as i64);
        let d: Vec<(i64, i64)> = match self.lage {
            Lage::Quadrat4 if !ring => vec![(1, 0), (0, -1), (-1, 0), (0, 1)],
            Lage::Quadrat4 | Lage::Quadrat8 => vec![(1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1)],
            Lage::HexSpitz => if self.versetzt(r as usize) {
                vec![(1, 0), (1, -1), (0, -1), (-1, 0), (0, 1), (1, 1)]
            } else {
                vec![(1, 0), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1)]
            },
            Lage::HexFlach => if self.versetzt(c as usize) {
                vec![(1, 0), (1, 1), (0, -1), (-1, 0), (-1, 1), (0, 1)]
            } else {
                vec![(1, -1), (1, 0), (0, -1), (-1, -1), (-1, 0), (0, 1)]
            },
        };
        let (b, h) = (self.breite as i64, self.hoehe as i64);
        d.into_iter().map(|(dc, dr)| {
            let (x, y) = (c + dc, r + dr);
            if x >= 0 && y >= 0 && x < b && y < h { Some((y * b + x) as usize) } else { None }
        }).collect()
    }

    pub fn nachbarn(&self, i: usize) -> Vec<usize> { self.nachbarn_roh(i, false).into_iter().flatten().collect() }

    fn abstand(&self, a: usize, b: usize) -> f64 {
        let ((ax, ay), (bx, by)) = (self.lage_von(a), self.lage_von(b));
        ((ax - bx) * (ax - bx) + (ay - by) * (ay - by)).sqrt()
    }

    pub fn ebene(&self, name: &str) -> Option<&Vec<f64>> { self.ebenen.get(&ebenenname(name)) }

    pub fn setzen(&mut self, name: &str, werte: Vec<f64>) { self.ebenen.insert(ebenenname(name), werte); }

    // ---------------------------------------------------------- Ebenen

    pub fn rauschen(&mut self, name: &str, mass: f64, oktaven: u32, art: Rauschart) {
        let mut z = self.strom(&ebenenname(name), 1);
        let perlin = Perlin::neu(&mut z);
        // Je Oktave ein eigener Versatz, damit die Oktaven nicht auf
        // denselben Gitterpunkten null werden.
        let versatz: Vec<(f64, f64)> = (0..oktaven).map(|_| (z.zahl() * 256.0, z.zahl() * 256.0)).collect();
        let mut werte = Vec::with_capacity(self.n());
        for i in 0..self.n() {
            let (x, y) = self.lage_von(i);
            let (mut summe, mut staerke, mut frequenz, mut gesamt) = (0.0, 1.0, 1.0 / mass, 0.0);
            for (ox, oy) in &versatz {
                let n = perlin.wert(x * frequenz + ox, y * frequenz + oy);
                summe += staerke * match art {
                    Rauschart::Fbm => n,
                    Rauschart::Grate => 1.0 - n.abs(),
                    Rauschart::Kuppen => n.abs(),
                };
                gesamt += staerke;
                staerke *= 0.5;
                frequenz *= 2.0;
            }
            let v = summe / gesamt;
            let v = if art == Rauschart::Fbm { v * 0.5 + 0.5 } else { v };
            werte.push(v.clamp(0.0, 1.0));
        }
        self.setzen(name, werte);
    }

    pub fn weiss(&mut self, name: &str) {
        let mut z = self.strom(&ebenenname(name), 2);
        let w = (0..self.n()).map(|_| z.zahl()).collect();
        self.setzen(name, w);
    }

    /// Zum Rand hin absenken: Abstand von der Mitte, 0 dort, 1 am Rand.
    pub fn abfallen(&mut self, name: &str, staerke: f64, rund: bool) {
        let n = self.n();
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for i in 0..n {
            let (x, y) = self.lage_von(i);
            x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y);
        }
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (hx, hy) = (((x1 - x0) / 2.0).max(1e-9), ((y1 - y0) / 2.0).max(1e-9));
        let lagen: Vec<(f64, f64)> = (0..n).map(|i| self.lage_von(i)).collect();
        let w = self.ebenen.get_mut(&ebenenname(name)).expect("Ebene geprueft");
        for (i, (x, y)) in lagen.into_iter().enumerate() {
            let (dx, dy) = ((x - cx) / hx, (y - cy) / hy);
            let d: f64 = if rund { (dx * dx + dy * dy).sqrt() } else { dx.abs().max(dy.abs()) };
            let d = d.min(1.0);
            // Innen fast 0, zum Rand steil auf 1: das Rauschen formt die
            // Kueste, der Rand ist sicher Meer.
            let (d3, g) = (d * d * d, (2.2 - 2.2 * d) * (2.2 - 2.2 * d) * (2.2 - 2.2 * d));
            let glatt = d3 / (d3 + g);
            w[i] *= (1.0 - staerke * glatt).max(0.0);
        }
    }

    pub fn strecken(&mut self, name: &str) {
        let w = self.ebenen.get_mut(&ebenenname(name)).expect("Ebene geprueft");
        let (lo, hi) = w.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        for v in w.iter_mut() { *v = if hi > lo { (*v - lo) / (hi - lo) } else { 0.0 }; }
    }

    pub fn glaetten(&mut self, name: &str, durchgaenge: usize) {
        let nachbarn: Vec<Vec<usize>> = (0..self.n()).map(|i| self.nachbarn(i)).collect();
        let w = self.ebenen.get_mut(&ebenenname(name)).expect("Ebene geprueft");
        for _ in 0..durchgaenge {
            let alt = w.clone();
            for (i, nb) in nachbarn.iter().enumerate() {
                let s: f64 = alt[i] + nb.iter().map(|j| alt[*j]).sum::<f64>();
                w[i] = s / (1 + nb.len()) as f64;
            }
        }
    }

    pub fn quantil(&self, name: &str, anteil: f64) -> f64 {
        let mut w = self.ebene(name).expect("Ebene geprueft").clone();
        w.sort_by(|a, b| a.total_cmp(b));
        let k = (anteil * (w.len() - 1) as f64).round() as usize;
        w[k.min(w.len() - 1)]
    }

    pub fn einteilen(&self, name: &str, schwellen: &[f64]) -> Vec<i64> {
        self.ebene(name).expect("Ebene geprueft").iter()
            .map(|v| schwellen.iter().filter(|s| *v >= **s).count() as i64).collect()
    }

    /// Hoehlen: 1 = Fels, 0 = frei. Ausserhalb zaehlt als Fels.
    pub fn hoehlen(&mut self, name: &str, fuellung: f64, runden: usize) {
        let mut z = self.strom(&ebenenname(name), 3);
        let n = self.n();
        let mut fels: Vec<bool> = (0..n).map(|_| z.zahl() < fuellung).collect();
        let ringe: Vec<Vec<Option<usize>>> = (0..n).map(|i| self.nachbarn_roh(i, true)).collect();
        let (geburt, bleibt) = if self.lage.ist_hex() { (4, 3) } else { (5, 4) };
        for _ in 0..runden {
            let alt = fels.clone();
            for i in 0..n {
                let k = ringe[i].iter().filter(|j| j.map_or(true, |j| alt[j])).count();
                fels[i] = k >= geburt || (alt[i] && k >= bleibt);
            }
        }
        // Der Rand ist Fels: eine Hoehle laeuft nie aus der Karte.
        for i in 0..n {
            if ringe[i].len() != ringe[i].iter().flatten().count() { fels[i] = true; }
        }
        self.setzen(name, fels.into_iter().map(|f| if f { 1.0 } else { 0.0 }).collect());
    }

    /// Ein Schritt schraeg von `a` nach `b` (nur `square8`) schneidet eine
    /// Ecke, wenn eines der beiden Felder daneben nicht `frei` ist -- dann
    /// geht er nicht, wie bei den Wegen in `grid`. Sonst haengen Gebiete an
    /// einer Ecke zusammen, die man dort nicht betreten kann.
    fn ecke_versperrt(&self, a: usize, b: usize, frei: impl Fn(usize) -> bool) -> bool {
        if self.lage != Lage::Quadrat8 { return false; }
        let (ac, ar) = (a % self.breite, a / self.breite);
        let (bc, br) = (b % self.breite, b / self.breite);
        if ac == bc || ar == br { return false; }
        !frei(ar * self.breite + bc) || !frei(br * self.breite + ac)
    }

    /// Zusammenhaengende Gebiete (Wert >= `min`), groesstes = 0, sonst -1.
    pub fn gebiete(&mut self, ziel: &str, quelle: &str, min: f64) -> usize {
        let q = self.ebene(quelle).expect("Ebene geprueft").clone();
        let n = self.n();
        let mut kennung = vec![-1i64; n];
        let mut stuecke: Vec<Vec<usize>> = Vec::new();
        for s in 0..n {
            if q[s] < min || kennung[s] != -1 { continue; }
            let k = stuecke.len() as i64;
            let mut teil = vec![s];
            kennung[s] = k;
            let mut schlange = VecDeque::from([s]);
            while let Some(f) = schlange.pop_front() {
                for j in self.nachbarn(f) {
                    if q[j] >= min && kennung[j] == -1 && !self.ecke_versperrt(f, j, |e| q[e] >= min) {
                        kennung[j] = k;
                        teil.push(j);
                        schlange.push_back(j);
                    }
                }
            }
            stuecke.push(teil);
        }
        // Nach Groesse, bei Gleichstand nach dem ersten Feld (stabil).
        let mut folge: Vec<usize> = (0..stuecke.len()).collect();
        folge.sort_by(|a, b| stuecke[*b].len().cmp(&stuecke[*a].len()).then(a.cmp(b)));
        let mut aus = vec![-1.0; n];
        for (neu, alt) in folge.iter().enumerate() {
            for f in &stuecke[*alt] { aus[*f] = neu as f64; }
        }
        self.setzen(ziel, aus);
        stuecke.len()
    }

    fn erlaubt(&self, maske: Option<&str>, min: f64) -> Vec<bool> {
        match maske {
            Some(m) => self.ebene(m).expect("Ebene geprueft").iter().map(|v| *v >= min).collect(),
            None => vec![true; self.n()],
        }
    }

    /// Bis zu `zahl` Felder mit mindestens `abstand` zueinander, in
    /// zufaelliger Folge gewaehlt.
    pub fn orte(&self, zahl: usize, abstand: f64, maske: Option<&str>, min: f64, salz: u64) -> Vec<usize> {
        let ok = self.erlaubt(maske, min);
        let mut kandidaten: Vec<usize> = (0..self.n()).filter(|i| ok[*i]).collect();
        let mut z = self.strom(maske.unwrap_or(""), 5 ^ salz.wrapping_mul(31));
        for i in (1..kandidaten.len()).rev() {
            let j = z.bis(i + 1);
            kandidaten.swap(i, j);
        }
        let mut eimer: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        let mut aus = Vec::new();
        for f in kandidaten {
            if aus.len() >= zahl { break; }
            let (x, y) = self.lage_von(f);
            let (ex, ey) = ((x / abstand).floor() as i64, (y / abstand).floor() as i64);
            let nah = (-1..=1).any(|dx| (-1..=1).any(|dy| {
                eimer.get(&(ex + dx, ey + dy)).map_or(false, |v| v.iter().any(|g| self.abstand(f, *g) < abstand - 1e-9))
            }));
            if nah { continue; }
            eimer.entry((ex, ey)).or_default().push(f);
            aus.push(f);
        }
        aus
    }

    /// `zahl` Provinzen: Keime weit verteilt, dann waechst jede vom Keim
    /// aus, die naechste gewinnt. Erlaubte Stuecke ohne Keim gehoeren zur
    /// naechstgelegenen Provinz; ausserhalb der Maske -1.
    pub fn provinzen(&mut self, ziel: &str, zahl: usize, maske: Option<&str>, min: f64) -> usize {
        let ok = self.erlaubt(maske, min);
        let frei = ok.iter().filter(|b| **b).count();
        let mut keime: Vec<usize> = Vec::new();
        if frei > 0 {
            let mut abstand = ((frei as f64) / zahl as f64).sqrt() * 0.9;
            let mut runde = 0u64;
            while keime.len() < zahl.min(frei) && abstand >= 0.5 {
                keime = self.orte(zahl, abstand, maske, min, 100 + runde);
                abstand *= 0.85;
                runde += 1;
            }
            if keime.len() < zahl.min(frei) {
                keime = self.orte(zahl, 0.5, maske, min, 999);
            }
        }
        let aus = self.wachsen(&keime, &ok);
        self.setzen(ziel, aus);
        keime.len()
    }

    /// Jede Provinz waechst von ihrem Keim aus ueber erlaubte Nachbarn, die
    /// naechste gewinnt. Erlaubte Stuecke ohne Keim gehoeren zum naechsten
    /// Keim in der Ebene; nicht erlaubte Felder -1.
    fn wachsen(&self, keime: &[usize], ok: &[bool]) -> Vec<f64> {
        let n = self.n();
        let mut besitzer = vec![usize::MAX; n];
        let mut entfernung = vec![f64::INFINITY; n];
        let mut offen = BinaryHeap::new();
        let mut nr = 0u64;
        for (k, s) in keime.iter().enumerate() {
            entfernung[*s] = 0.0;
            besitzer[*s] = k;
            offen.push(Eintrag { wert: 0.0, nr: k as u64, feld: *s, von: k });
            nr = nr.max(k as u64 + 1);
        }
        while let Some(e) = offen.pop() {
            if e.wert > entfernung[e.feld] || besitzer[e.feld] != e.von { continue; }
            for j in self.nachbarn(e.feld) {
                if !ok[j] { continue; }
                let d = e.wert + self.abstand(e.feld, j);
                if d < entfernung[j] - 1e-12 {
                    entfernung[j] = d;
                    besitzer[j] = e.von;
                    nr += 1;
                    offen.push(Eintrag { wert: d, nr, feld: j, von: e.von });
                }
            }
        }
        let mut aus = vec![-1.0; n];
        for i in 0..n {
            if !ok[i] { continue; }
            let k = if besitzer[i] != usize::MAX { besitzer[i] } else {
                // Ein Stueck ohne Keim: der naechste Keim in der Ebene.
                match keime.iter().enumerate().min_by(|a, b| self.abstand(i, *a.1).total_cmp(&self.abstand(i, *b.1))) {
                    Some((k, _)) => k,
                    None => continue,
                }
            };
            aus[i] = k as f64;
        }
        aus
    }

    /// Fluesse: Priority-Flood vom Rand und vom Meer aus; jedes Landfeld
    /// fliesst zu dem Feld, von dem aus es erreicht wurde. Liefert je Feld
    /// das Einzugsgebiet (Felder, die ueber es abfliessen).
    pub fn abfluss(&self, hoehe: &str, meer: f64) -> (Vec<f64>, Vec<usize>) {
        let h = self.ebene(hoehe).expect("Ebene geprueft");
        let n = self.n();
        let mut gesehen = vec![false; n];
        let mut runter = vec![KEIN; n];
        let mut offen = BinaryHeap::new();
        let mut nr = 0u64;
        for i in 0..n {
            let rand = self.nachbarn_roh(i, false).iter().any(|j| j.is_none());
            if h[i] <= meer || rand {
                gesehen[i] = true;
                offen.push(Eintrag { wert: h[i], nr, feld: i, von: KEIN });
                nr += 1;
            }
        }
        let mut folge = Vec::with_capacity(n);
        while let Some(e) = offen.pop() {
            folge.push(e.feld);
            for j in self.nachbarn(e.feld) {
                if gesehen[j] { continue; }
                gesehen[j] = true;
                runter[j] = e.feld;
                // Eine Senke laeuft ueber: das Wasser steht bis zum Rand.
                let w = h[j].max(e.wert + 1e-9);
                nr += 1;
                offen.push(Eintrag { wert: w, nr, feld: j, von: e.feld });
            }
        }
        let mut menge = vec![1.0; n];
        for f in folge.iter().rev() {
            if runter[*f] != KEIN { menge[runter[*f]] += menge[*f]; }
        }
        (menge, runter)
    }

    pub fn fluesse(&mut self, ziel: &str, hoehe: &str, meer: f64, mindestens: f64) {
        let (menge, _) = self.abfluss(hoehe, meer);
        let h = self.ebene(hoehe).expect("Ebene geprueft").clone();
        let aus = (0..self.n()).map(|i| if h[i] > meer && menge[i] >= mindestens { menge[i] } else { 0.0 }).collect();
        self.setzen(ziel, aus);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAGEN: [Lage; 4] = [Lage::Quadrat4, Lage::Quadrat8, Lage::HexSpitz, Lage::HexFlach];

    fn karte(lage: Lage) -> Karte { Karte::neu(40, 30, 7, lage, true) }

    #[test]
    fn gleicher_keim_gleiche_ebene() {
        for lage in LAGEN {
            let mut a = karte(lage);
            let mut b = karte(lage);
            a.rauschen("hoehe", 8.0, 4, Rauschart::Fbm);
            b.rauschen("HOEHE", 8.0, 4, Rauschart::Fbm);
            assert_eq!(a.ebene("hoehe"), b.ebene("hoehe"));
            // Andere Ebene, anderer Strom; anderer Keim, andere Karte.
            a.rauschen("feuchte", 8.0, 4, Rauschart::Fbm);
            assert_ne!(a.ebene("hoehe"), a.ebene("feuchte"));
            let mut c = Karte::neu(40, 30, 8, lage, true);
            c.rauschen("hoehe", 8.0, 4, Rauschart::Fbm);
            assert_ne!(a.ebene("hoehe"), c.ebene("hoehe"));
        }
    }

    #[test]
    fn rauschen_ist_stetig_und_im_bereich() {
        let mut z = Zufall::neu(3);
        let p = Perlin::neu(&mut z);
        let mut groesste: f64 = 0.0;
        for i in 0..2000 {
            let (x, y) = (i as f64 * 0.137, i as f64 * 0.071);
            let v = p.wert(x, y);
            assert!(v.abs() <= 1.0 + 1e-9, "{}", v);
            assert!((p.wert(x + 1e-6, y) - v).abs() < 1e-4);
            groesste = groesste.max(v.abs());
        }
        assert!(groesste > 0.5, "das Rauschen ist zu flach: {}", groesste);
        assert_eq!(p.wert(3.0, 5.0), 0.0);
        for art in [Rauschart::Fbm, Rauschart::Grate, Rauschart::Kuppen] {
            let mut k = karte(Lage::Quadrat4);
            k.rauschen("h", 6.0, 5, art);
            let w = k.ebene("h").unwrap();
            assert!(w.iter().all(|v| (0.0..=1.0).contains(v)));
            let (lo, hi) = w.iter().fold((1.0f64, 0.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
            assert!(hi - lo > 0.3, "{:?}: {}..{}", art, lo, hi);
            // Grosses `scale`: Nachbarn liegen dicht beieinander.
            let mut g = karte(Lage::Quadrat4);
            g.rauschen("h", 40.0, 1, art);
            let w = g.ebene("h").unwrap();
            assert!((0..g.n() - 1).filter(|i| (i + 1) % g.breite != 0).all(|i| (w[i] - w[i + 1]).abs() < 0.1));
        }
    }

    #[test]
    fn nachbarn_liegen_einen_schritt_weit() {
        for lage in LAGEN {
            for ungerade in [true, false] {
                let k = Karte::neu(9, 7, 1, lage, ungerade);
                for i in 0..k.n() {
                    for j in k.nachbarn(i) {
                        assert!(k.nachbarn(j).contains(&i), "{:?} {} {}", lage, i, j);
                        let d = k.abstand(i, j);
                        let erlaubt = if lage == Lage::Quadrat8 { d < 1.5 } else { (d - 1.0).abs() < 1e-9 };
                        assert!(erlaubt, "{:?} {} -> {}: {}", lage, i, j, d);
                    }
                }
                let innen = 3 * 9 + 4;
                let soll = match lage { Lage::Quadrat4 => 4, Lage::Quadrat8 => 8, _ => 6 };
                assert_eq!(k.nachbarn(innen).len(), soll);
            }
        }
    }

    #[test]
    fn abfallen_macht_eine_insel() {
        let mut k = karte(Lage::HexSpitz);
        k.setzen("h", vec![1.0; k.n()]);
        k.abfallen("h", 1.0, true);
        let w = k.ebene("h").unwrap();
        let mitte = 15 * 40 + 20;
        assert!(w[mitte] > 0.95);
        assert!(w[0] < 1e-9 && w[39] < 1e-9 && w[k.n() - 1] < 1e-9);
        k.strecken("h");
        let w = k.ebene("h").unwrap();
        assert!(w.iter().cloned().fold(0.0, f64::max) == 1.0 && w.iter().cloned().fold(1.0, f64::min) == 0.0);
    }

    #[test]
    fn quantil_und_einteilen() {
        let mut k = Karte::neu(10, 10, 1, Lage::Quadrat4, true);
        k.setzen("h", (0..100).map(|i| i as f64 / 99.0).collect());
        let q = k.quantil("h", 0.4);
        assert_eq!(k.ebene("h").unwrap().iter().filter(|v| **v < q).count(), 40);
        let e = k.einteilen("h", &[0.25, 0.5, 0.75]);
        assert_eq!(e[0], 0);
        assert_eq!(e[99], 3);
        assert_eq!(e.iter().filter(|v| **v == 1).count(), 25);
    }

    #[test]
    fn glaetten_mittelt() {
        let mut k = Karte::neu(5, 5, 1, Lage::Quadrat4, true);
        let mut w = vec![0.0; 25];
        w[12] = 5.0;
        k.setzen("h", w);
        k.glaetten("h", 1);
        let w = k.ebene("h").unwrap();
        assert!((w[12] - 1.0).abs() < 1e-12 && (w[13] - 1.0).abs() < 1e-12 && w[0] == 0.0);
        assert!((w.iter().sum::<f64>() - 5.0).abs() < 1e-9);
    }

    #[test]
    fn hoehlen_haben_festen_rand() {
        for lage in LAGEN {
            let mut k = Karte::neu(50, 40, 11, lage, true);
            k.hoehlen("c", 0.45, 4);
            let w = k.ebene("c").unwrap();
            for c in 0..50 { assert_eq!(w[c], 1.0); assert_eq!(w[39 * 50 + c], 1.0); }
            for r in 0..40 { assert_eq!(w[r * 50], 1.0); assert_eq!(w[r * 50 + 49], 1.0); }
            let frei = w.iter().filter(|v| **v == 0.0).count();
            assert!(frei > 300 && frei < 1600, "{:?}: {} frei", lage, frei);
        }
    }

    #[test]
    fn gebiete_nach_groesse() {
        let mut k = Karte::neu(10, 3, 1, Lage::Quadrat4, true);
        // Drei Stuecke: 1 Feld, 4 Felder, 2 Felder.
        let mut w = vec![0.0; 30];
        for i in [0, 3, 4, 5, 6, 8, 9] { w[i] = 1.0; }
        k.setzen("land", w);
        assert_eq!(k.gebiete("teil", "land", 0.5), 3);
        let t = k.ebene("teil").unwrap();
        assert_eq!(&t[0..10], &[2.0, -1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 1.0, 1.0]);
        assert!(t[10..].iter().all(|v| *v == -1.0));
    }

    #[test]
    fn gebiete_square8_ohne_eckenschnitt() {
        // Zwei Felder, die sich nur an einer Ecke beruehren: in grid kommt
        // man nicht hinueber, also sind es zwei Gebiete.
        let mut k = Karte::neu(3, 3, 1, Lage::Quadrat8, true);
        let mut w = vec![0.0; 9];
        w[0] = 1.0;
        w[4] = 1.0;
        k.setzen("land", w.clone());
        assert_eq!(k.gebiete("teil", "land", 0.5), 2);
        // Mit einem Feld daneben ist es ein Gebiet: man geht aussen herum.
        w[1] = 1.0;
        k.setzen("land", w);
        assert_eq!(k.gebiete("teil", "land", 0.5), 1);
    }

    fn zusammenhaengend(k: &Karte, felder: &[usize]) -> bool {
        let menge: std::collections::HashSet<usize> = felder.iter().cloned().collect();
        let mut gesehen = std::collections::HashSet::from([felder[0]]);
        let mut s = vec![felder[0]];
        while let Some(f) = s.pop() {
            for j in k.nachbarn(f) {
                if menge.contains(&j) && gesehen.insert(j) { s.push(j); }
            }
        }
        gesehen.len() == menge.len()
    }

    #[test]
    fn provinzen_wachsen_nicht_uebers_wasser() {
        // Ein U aus Land: zwei schmale Arme, nur ueber die unterste Reihe
        // verbunden, beide Keime auf dem linken Arm. Ueber das Wasser laege
        // der rechte Arm oben dem oberen Keim naeher als ueber Land.
        for lage in LAGEN {
            let k = Karte::neu(41, 30, 3, lage, true);
            let ok: Vec<bool> = (0..k.n()).map(|i| i % 41 < 5 || i % 41 > 35 || i / 41 == 29).collect();
            let keime = [2 * 41 + 2, 27 * 41 + 2];
            let p = k.wachsen(&keime, &ok);
            assert!((0..k.n()).all(|i| ok[i] == (p[i] >= 0.0)));
            for prov in 0..2 {
                let felder: Vec<usize> = (0..k.n()).filter(|i| p[*i] == prov as f64).collect();
                assert!(zusammenhaengend(&k, &felder), "{:?}: Provinz {}", lage, prov);
            }
        }
    }

    #[test]
    fn provinzen_haengen_zusammen() {
        for lage in LAGEN {
            let mut k = Karte::neu(60, 40, 5, lage, true);
            let z = k.provinzen("p", 12, None, 0.5);
            assert_eq!(z, 12);
            let p = k.ebene("p").unwrap().clone();
            assert!(p.iter().all(|v| (0.0..12.0).contains(v)));
            for prov in 0..12 {
                let felder: Vec<usize> = (0..k.n()).filter(|i| p[*i] == prov as f64).collect();
                assert!(felder.len() > 2400 / 12 / 4, "{:?}: Provinz {} hat {}", lage, prov, felder.len());
                assert!(zusammenhaengend(&k, &felder), "{:?}: Provinz {}", lage, prov);
            }
        }
        // Mit Maske: ausserhalb -1.
        let mut k = Karte::neu(20, 10, 5, Lage::HexSpitz, true);
        k.setzen("m", (0..200).map(|i| if i % 20 < 10 { 1.0 } else { 0.0 }).collect());
        k.provinzen("p", 3, Some("m"), 0.5);
        let p = k.ebene("p").unwrap();
        assert!((0..200).all(|i| (i % 20 < 10) == (p[i] >= 0.0)));
    }

    #[test]
    fn fluesse_enden_im_meer_oder_am_rand() {
        let mut k = Karte::neu(64, 48, 21, Lage::HexSpitz, true);
        k.rauschen("h", 14.0, 5, Rauschart::Fbm);
        k.abfallen("h", 1.0, true);
        k.strecken("h");
        let meer = k.quantil("h", 0.4);
        let (menge, runter) = k.abfluss("h", meer);
        let h = k.ebene("h").unwrap().clone();
        for i in 0..k.n() {
            // Von jedem Feld aus erreicht man Meer oder Rand, immer ueber Nachbarn.
            let (mut f, mut schritte) = (i, 0);
            while runter[f] != KEIN {
                assert!(k.nachbarn(f).contains(&runter[f]));
                f = runter[f];
                schritte += 1;
                assert!(schritte <= k.n());
            }
            assert!(h[f] <= meer || k.nachbarn(f).len() < 6, "Feld {} endet in {}", i, f);
        }
        // Einzugsgebiete: alles Land fliesst irgendwo hin, also summieren
        // die Mengen an den Muendungen die Feldzahl.
        let muendungen: f64 = (0..k.n()).filter(|i| runter[*i] == KEIN).map(|i| menge[i]).sum();
        assert_eq!(muendungen as usize, k.n());
        k.fluesse("f", "h", meer, 20.0);
        let f = k.ebene("f").unwrap();
        let fluss = f.iter().filter(|v| **v > 0.0).count();
        assert!(fluss > 20, "{} Flussfelder", fluss);
        assert!((0..k.n()).all(|i| f[i] == 0.0 || h[i] > meer));
    }

    #[test]
    fn orte_halten_abstand() {
        for lage in LAGEN {
            let k = Karte::neu(50, 40, 9, lage, true);
            let o = k.orte(30, 6.0, None, 0.5, 0);
            assert!(o.len() >= 15, "{:?}: {}", lage, o.len());
            for a in 0..o.len() {
                for b in a + 1..o.len() {
                    assert!(k.abstand(o[a], o[b]) >= 6.0 - 1e-9);
                }
            }
            assert_eq!(k.orte(30, 6.0, None, 0.5, 0), o);
        }
    }
}
