//! Behaelter, Beute und Rezepte zur Laufzeit. Alles, was an mehr als
//! einer Stelle etwas aendert, rechnet auf Kopien und uebernimmt nur das
//! Ganze: kein Stueck entsteht doppelt, keins geht still verloren.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::sprache::{Katalog, Platz, Vorlage, Zug, MAX_LAST, MAX_PLAETZE, MAX_STAPEL, W};

/// Hoechstens so viele Zuege rechnet ein Wurf samt allen Tafeln darin.
const MAX_SCHRITTE: usize = 1_000_000;

/// Warum es nicht (ganz) ging.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grund { Kein, Voll, Gewicht, Marke, Braucht, Gesperrt, Leer, Fehlt }

impl Grund {
    pub fn wort(self) -> &'static str {
        match self {
            Grund::Kein => "",
            Grund::Voll => "full",
            Grund::Gewicht => "weight",
            Grund::Marke => "tag",
            Grund::Braucht => "need",
            Grund::Gesperrt => "blocked",
            Grund::Leer => "empty",
            Grund::Fehlt => "missing",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stapel {
    pub was: usize,
    pub zahl: i64,
}

/// Wie ein Behaelter gebaut ist -- geteilt, damit eine Kopie zum Rechnen
/// nur den Inhalt kopiert.
#[derive(Clone, Debug)]
pub struct Bau {
    pub name: String,
    pub titel: String,
    /// Name des `bag` in der Datei, klein; "" = ohne.
    vorlage: String,
    /// `None` = grenzenlos.
    pub plaetze: Option<Vec<Platz>>,
    /// In Tausendsteln, 0 = ohne Grenze.
    pub max_gewicht: i64,
    /// Name klein -> (wie geschrieben, Wert).
    pub werte: BTreeMap<String, (String, W)>,
    /// Was das Programm selbst gesetzt hat: nur das steht im Stand.
    eigene_plaetze: bool,
    eigenes_gewicht: bool,
    eigene_werte: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Behaelter {
    pub bau: Arc<Bau>,
    pub inhalt: Vec<Option<Stapel>>,
}

/// Gegenstand und Menge, jeder einmal, in der Reihenfolge des ersten.
pub type Mengen = Vec<(usize, i64)>;

fn dazu(m: &mut Mengen, was: usize, n: i64) {
    if n <= 0 { return; }
    match m.iter_mut().find(|x| x.0 == was) {
        Some(x) => x.1 += n,
        None => m.push((was, n)),
    }
}

/// splitmix64: dieselbe Folge auf jedem System.
fn naechste_zahl(z: &mut u64) -> u64 {
    *z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut x = *z;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// 0 bis n - 1, nur mit ganzen Zahlen.
fn unter(z: &mut u64, n: u64) -> u64 { ((naechste_zahl(z) as u128 * n as u128) >> 64) as u64 }

fn zwischen(z: &mut u64, von: i64, bis: i64) -> i64 {
    if von == bis { von } else { von + unter(z, (bis - von + 1) as u64) as i64 }
}

impl Behaelter {
    fn aus(v: Option<&Vorlage>, name: &str) -> Behaelter {
        let bau = Bau {
            name: name.to_string(),
            titel: v.map_or(name, |v| &v.titel).to_string(),
            vorlage: v.map_or(String::new(), |v| v.name.to_lowercase()),
            plaetze: v.and_then(|v| v.plaetze.clone()),
            max_gewicht: v.map_or(0, |v| v.max_gewicht),
            werte: v.iter().flat_map(|v| &v.werte).map(|(n, w)| (n.to_lowercase(), (n.clone(), w.clone()))).collect(),
            eigene_plaetze: false,
            eigenes_gewicht: false,
            eigene_werte: vec![],
        };
        let n = bau.plaetze.as_ref().map_or(0, |p| p.len());
        Behaelter { bau: Arc::new(bau), inhalt: vec![None; n] }
    }

    /// Hat er benannte Plaetze?
    pub fn ausruestung(&self) -> bool { self.platz(0).is_some_and(|p| !p.name.is_empty()) }

    /// In Tausendsteln.
    pub fn gewicht(&self, k: &Katalog) -> i64 { self.inhalt.iter().flatten().map(|s| k.dinge[s.was].gewicht * s.zahl).sum() }

    pub fn zahl(&self, was: usize) -> i64 { self.inhalt.iter().flatten().filter(|s| s.was == was).map(|s| s.zahl).sum() }

    pub fn platz(&self, i: usize) -> Option<&Platz> { self.bau.plaetze.as_ref().and_then(|p| p.get(i)) }

    fn marke_passt(&self, k: &Katalog, i: usize, was: usize) -> bool {
        self.platz(i).is_none_or(|p| p.marken.is_empty() || p.marken.iter().any(|m| k.dinge[was].hat_marke(m)))
    }

    /// Darf `was` an den Platz `i`? Was dort liegt, zaehlt nicht mit.
    pub fn darf(&self, k: &Katalog, i: usize, was: usize) -> Result<Grund, String> {
        if !self.marke_passt(k, i, was) { return Ok(Grund::Marke); }
        let Some(p) = self.platz(i).filter(|p| !p.name.is_empty()) else { return Ok(Grund::Kein) };
        let g = &k.dinge[was];
        for b in &g.braucht {
            let Some((_, w)) = self.bau.werte.get(&b.name.to_lowercase()) else {
                return Err(format!("{} braucht den Wert {}, den {} nicht hat", g.name, b.name, self.bau.name));
            };
            match b.gilt(w) {
                Some(true) => {}
                Some(false) => return Ok(Grund::Braucht),
                None => return Err(format!("{} braucht {} als {}, bei {} ist es {}", g.name, b.name, b.wert.typ(), self.bau.name, w.typ())),
            }
        }
        let hier = p.name.to_lowercase();
        for (j, s) in self.inhalt.iter().enumerate() {
            let (Some(s), Some(q)) = (s, self.platz(j)) else { continue };
            if j != i && (g.sperrt.contains(&q.name.to_lowercase()) || k.dinge[s.was].sperrt.contains(&hier)) { return Ok(Grund::Gesperrt); }
        }
        Ok(Grund::Kein)
    }

    /// Wie viele Stueck `was` das Gewicht noch erlaubt.
    fn traegt(&self, k: &Katalog, was: usize) -> i64 {
        let g = k.dinge[was].gewicht;
        if self.bau.max_gewicht == 0 || g == 0 { return i64::MAX; }
        (self.bau.max_gewicht - self.gewicht(k)).max(0) / g
    }

    /// An EINEN Platz, der leer ist oder dasselbe traegt. Was schon liegt,
    /// wird nicht neu gefragt.
    fn an_platz(&mut self, k: &Katalog, i: usize, was: usize, n: i64) -> Result<(i64, Grund), String> {
        let liegt = self.inhalt[i].map_or(0, |s| s.zahl);
        if liegt == 0 {
            let g = self.darf(k, i, was)?;
            if g != Grund::Kein { return Ok((0, g)); }
        }
        let passt = n.min(k.dinge[was].stapel - liegt).max(0);
        if passt > 0 { self.inhalt[i] = Some(Stapel { was, zahl: liegt + passt }); }
        Ok((passt, if passt < n { Grund::Voll } else { Grund::Kein }))
    }

    /// Wohin es passt: erst auf gleiche Stapel, dann an freie Plaetze, von
    /// denen die mit Marken zuerst. Liefert, wie viele es wurden.
    fn hinein(&mut self, k: &Katalog, was: usize, n: i64, wiegen: bool) -> Result<(i64, Grund), String> {
        let ziel = if wiegen { n.min(self.traegt(k, was)) } else { n };
        let mut rest = ziel;
        for i in 0..self.inhalt.len() {
            if rest > 0 && self.inhalt[i].is_some_and(|s| s.was == was) { rest -= self.an_platz(k, i, was, rest)?.0; }
        }
        for mit_marke in [true, false] {
            for i in 0..self.inhalt.len() {
                if rest == 0 { break; }
                if self.inhalt[i].is_some() || self.platz(i).is_some_and(|p| !p.marken.is_empty()) != mit_marke { continue; }
                rest -= self.an_platz(k, i, was, rest)?.0;
            }
        }
        if self.bau.plaetze.is_none() {
            while rest > 0 && self.inhalt.len() < MAX_PLAETZE {
                let z = rest.min(k.dinge[was].stapel);
                self.inhalt.push(Some(Stapel { was, zahl: z }));
                rest -= z;
            }
        }
        let grund = if rest > 0 { self.warum(k, was)? } else if ziel < n { Grund::Gewicht } else { Grund::Kein };
        Ok((ziel - rest, grund))
    }

    /// Warum kein Platz mehr `was` nimmt: gibt es einen, der es duerfte, ist
    /// er voll. Ein Nein wegen Kraft oder Sperre sagt mehr als die Marke.
    fn warum(&self, k: &Katalog, was: usize) -> Result<Grund, String> {
        let mut grund = if self.inhalt.is_empty() { Grund::Voll } else { Grund::Marke };
        for i in 0..self.inhalt.len() {
            match self.darf(k, i, was)? {
                Grund::Kein => return Ok(Grund::Voll),
                Grund::Marke => {}
                g => grund = g,
            }
        }
        Ok(grund)
    }

    /// Nimmt bis zu `n` Stueck heraus, von hinten.
    fn heraus(&mut self, was: usize, n: i64) -> i64 {
        let mut rest = n;
        for i in (0..self.inhalt.len()).rev() {
            let Some(s) = self.inhalt[i].filter(|s| s.was == was) else { continue };
            let w = s.zahl.min(rest);
            rest -= w;
            self.vom_platz(i, w);
        }
        self.stutzen();
        n - rest
    }

    fn vom_platz(&mut self, i: usize, n: i64) {
        if let Some(s) = &mut self.inhalt[i] {
            s.zahl -= n;
            if s.zahl <= 0 { self.inhalt[i] = None; }
        }
    }

    /// Ein grenzenloser Behaelter hat hinten keine leeren Plaetze.
    fn stutzen(&mut self) {
        if self.bau.plaetze.is_some() { return; }
        while matches!(self.inhalt.last(), Some(None)) { self.inhalt.pop(); }
    }

    /// Plaetze mit denselben Marken bilden eine Gruppe; sortiert wird nur
    /// darin, so bleibt jeder Gegenstand, wo er liegen darf.
    fn sortieren(&mut self, k: &Katalog, nach: &str) {
        let mut gruppen: Vec<(Vec<String>, Vec<usize>)> = Vec::new();
        for i in 0..self.inhalt.len() {
            let m = self.platz(i).map_or(vec![], |p| p.marken.clone());
            match gruppen.iter_mut().find(|g| g.0 == m) {
                Some(g) => g.1.push(i),
                None => gruppen.push((m, vec![i])),
            }
        }
        for (_, plaetze) in gruppen {
            let mut m: Mengen = Vec::new();
            for &i in &plaetze {
                if let Some(s) = self.inhalt[i].take() { dazu(&mut m, s.was, s.zahl); }
            }
            m.sort_by(|a, b| {
                let (x, y) = (&k.dinge[a.0], &k.dinge[b.0]);
                let o = match nach {
                    "title" => sortierwort(&x.titel).cmp(&sortierwort(&y.titel)),
                    "value" => y.wert.cmp(&x.wert),
                    "weight" => y.gewicht.cmp(&x.gewicht),
                    "amount" => b.1.cmp(&a.1),
                    _ => Ordering::Equal,
                };
                o.then(a.0.cmp(&b.0))
            });
            // Verbinden braucht nie mehr Plaetze als vorher.
            let mut frei = plaetze.into_iter();
            for (was, mut n) in m {
                while n > 0 {
                    let z = n.min(k.dinge[was].stapel);
                    if let Some(i) = frei.next() { self.inhalt[i] = Some(Stapel { was, zahl: z }); }
                    n -= z;
                }
            }
        }
        self.stutzen();
    }
}

/// Umlaute bei ihrem Grundbuchstaben, ohne Gross/klein.
fn sortierwort(s: &str) -> String {
    let mut aus = String::new();
    for c in s.to_lowercase().chars() {
        match c {
            'ä' | 'á' | 'à' | 'â' => aus.push('a'),
            'ö' | 'ó' | 'ò' | 'ô' => aus.push('o'),
            'ü' | 'ú' | 'ù' | 'û' => aus.push('u'),
            'é' | 'è' | 'ê' => aus.push('e'),
            'ß' => aus.push_str("ss"),
            c => aus.push(c),
        }
    }
    aus
}

/// Wonach sortiert werden kann.
pub const SORTEN: [&str; 5] = ["file", "title", "value", "weight", "amount"];

pub struct Welt {
    pub k: Katalog,
    pub behaelter: Vec<Behaelter>,
    index: HashMap<String, usize>,
    /// `bag`s der Datei, die das Programm entfernt hat (klein).
    weg: Vec<String>,
    pub zufall: u64,
    pub grund: Grund,
}

impl Welt {
    pub fn neu(k: Katalog) -> Result<Welt, String> {
        let mut w = Welt { k, behaelter: vec![], index: HashMap::new(), weg: vec![], zufall: 0, grund: Grund::Kein };
        for i in 0..w.k.vorlagen.len() {
            let name = w.k.vorlagen[i].name.clone();
            let b = w.bauen(i, &name)?;
            w.behaelter.push(b);
        }
        w.zaehlen();
        Ok(w)
    }

    fn zaehlen(&mut self) {
        self.index = self.behaelter.iter().enumerate().map(|(i, b)| (b.bau.name.to_lowercase(), i)).collect();
    }

    /// Nach einem `bag` der Datei, mit seinem Anfangsinhalt.
    fn bauen(&self, v: usize, name: &str) -> Result<Behaelter, String> {
        let vorlage = &self.k.vorlagen[v];
        let mut b = Behaelter::aus(Some(vorlage), name);
        for &(zeile, was, n) in &vorlage.inhalt {
            let ort = |m: String| format!("{}:{}: {}", self.k.name, zeile, m);
            let (gelegt, g) = b.hinein(&self.k, was, n, true).map_err(ort)?;
            if gelegt < n { return Err(ort(format!("{} {} passen nicht in {} ({})", n, self.k.dinge[was].name, vorlage.name, g.wort()))); }
        }
        Ok(b)
    }

    pub fn ding(&self, n: &str) -> Result<usize, String> {
        self.k.ding.get(&n.to_lowercase()).copied().ok_or_else(|| format!("den Gegenstand {} gibt es nicht", n))
    }

    pub fn tafel(&self, n: &str) -> Result<usize, String> {
        self.k.tafel.get(&n.to_lowercase()).copied().ok_or_else(|| format!("die Beutetafel {} gibt es nicht", n))
    }

    pub fn rezept(&self, n: &str) -> Result<usize, String> {
        self.k.rezept.get(&n.to_lowercase()).copied().ok_or_else(|| format!("das Rezept {} gibt es nicht", n))
    }

    pub fn gibt(&self, n: &str) -> bool { self.index.contains_key(&n.to_lowercase()) }

    pub fn nr(&self, n: &str) -> Result<usize, String> {
        self.index.get(&n.to_lowercase()).copied().ok_or_else(|| format!("den Behaelter {} gibt es nicht", n))
    }

    pub fn platz(&self, b: usize, i: i64) -> Result<usize, String> {
        let b = &self.behaelter[b];
        let n = b.inhalt.len();
        if i >= 0 && (i as usize) < n { return Ok(i as usize); }
        Err(if n == 0 { format!("{} ist leer und hat keinen Platz {}", b.bau.name, i) } else { format!("{} hat keinen Platz {} (0 bis {})", b.bau.name, i, n - 1) })
    }

    // ------------------------------------------------------- Behaelter

    pub fn anlegen(&mut self, name: &str, wie: &str) -> Result<(), String> {
        if name.trim().is_empty() { return Err("ein Behaelter braucht einen Namen".into()); }
        if self.gibt(name) { return Err(format!("den Behaelter {} gibt es schon", name)); }
        let b = if wie.is_empty() {
            Behaelter::aus(None, name)
        } else {
            let v = self.k.vorlage.get(&wie.to_lowercase()).copied().ok_or_else(|| format!("{} hat kein bag {}", self.k.name, wie))?;
            self.bauen(v, name)?
        };
        self.index.insert(name.to_lowercase(), self.behaelter.len());
        self.behaelter.push(b);
        Ok(())
    }

    pub fn entfernen(&mut self, b: usize) {
        let klein = self.behaelter.remove(b).bau.name.to_lowercase();
        if self.k.vorlage.contains_key(&klein) && !self.weg.contains(&klein) { self.weg.push(klein); }
        self.zaehlen();
    }

    pub fn leeren(&mut self, b: usize) {
        let b = &mut self.behaelter[b];
        b.inhalt.fill(None);
        b.stutzen();
    }

    pub fn plaetze_setzen(&mut self, b: usize, n: i64) -> Result<(), String> {
        let b = &mut self.behaelter[b];
        if b.ausruestung() { return Err(format!("{} hat benannte Plaetze, ihre Zahl steht fest", b.bau.name)); }
        if n < 1 || n > MAX_PLAETZE as i64 { return Err(format!("count muss 1 bis {} sein, nicht {}", MAX_PLAETZE, n)); }
        let n = n as usize;
        if let Some(i) = b.inhalt.iter().skip(n).position(|s| s.is_some()) { return Err(format!("auf Platz {} von {} liegt noch etwas", n + i, b.bau.name)); }
        b.inhalt.resize(n, None);
        let bau = Arc::make_mut(&mut b.bau);
        bau.plaetze.get_or_insert_with(Vec::new).resize(n, Platz { name: String::new(), marken: vec![] });
        bau.eigene_plaetze = true;
        Ok(())
    }

    pub fn gewicht_setzen(&mut self, b: usize, tausendstel: i64) {
        let bau = Arc::make_mut(&mut self.behaelter[b].bau);
        bau.max_gewicht = tausendstel;
        bau.eigenes_gewicht = true;
    }

    /// Ein Wert behaelt seinen Typ; eine ganze Zahl darf in einen FLOAT.
    pub fn wert_setzen(&mut self, b: usize, name: &str, w: W) -> Result<(), String> {
        let bau = Arc::make_mut(&mut self.behaelter[b].bau);
        let klein = name.to_lowercase();
        let (n, w) = match (bau.werte.get(&klein), w) {
            (None, w) => (name.to_string(), w),
            (Some((n, W::Zahl(_))), W::Ganz(x)) => (n.clone(), W::Zahl(x as f64)),
            (Some((n, alt)), w) if alt.typ() == w.typ() => (n.clone(), w),
            (Some((n, alt)), w) => return Err(format!("{} ist {}, nicht {}", n, alt.typ(), w.typ())),
        };
        bau.werte.insert(klein.clone(), (n, w));
        if !bau.eigene_werte.contains(&klein) { bau.eigene_werte.push(klein); }
        Ok(())
    }

    // ------------------------------------------------- hinein, heraus

    pub fn hinein(&mut self, b: usize, was: usize, n: i64) -> Result<i64, String> {
        let mut neu = self.behaelter[b].clone();
        let (gelegt, g) = neu.hinein(&self.k, was, n, true)?;
        self.behaelter[b] = neu;
        self.grund = g;
        Ok(gelegt)
    }

    pub fn passt(&mut self, b: usize, was: usize, n: i64) -> Result<bool, String> {
        let (gelegt, g) = self.behaelter[b].clone().hinein(&self.k, was, n, true)?;
        self.grund = g;
        Ok(gelegt == n)
    }

    pub fn heraus(&mut self, b: usize, was: usize, n: i64) -> i64 {
        let w = self.behaelter[b].heraus(was, n);
        self.grund = if w < n { Grund::Fehlt } else { Grund::Kein };
        w
    }

    /// `n` < 0 = alle.
    pub fn vom_platz(&mut self, b: usize, i: usize, n: i64) -> i64 {
        let b = &mut self.behaelter[b];
        let da = b.inhalt[i].map_or(0, |s| s.zahl);
        let w = if n < 0 { da } else { n.min(da) };
        b.vom_platz(i, w);
        b.stutzen();
        self.grund = if da == 0 { Grund::Leer } else if n > da { Grund::Fehlt } else { Grund::Kein };
        w
    }

    // ------------------------------------------------------ verschieben

    /// `j` ohne: wohin es passt, `n` < 0: alle. Liegt am Ziel etwas
    /// anderes, tauschen die beiden -- nur der ganze Stapel und nur, wenn
    /// beide duerfen.
    pub fn verschieben(&mut self, a: usize, i: usize, b: usize, j: Option<usize>, n: i64) -> Result<i64, String> {
        let (zahl, g) = self.verschieben_roh(a, i, b, j, n)?;
        self.grund = g;
        Ok(zahl)
    }

    fn verschieben_roh(&mut self, a: usize, i: usize, b: usize, j: Option<usize>, n: i64) -> Result<(i64, Grund), String> {
        let Some(st) = self.behaelter[a].inhalt[i] else { return Ok((0, Grund::Leer)) };
        let n = if n < 0 { st.zahl } else { n.min(st.zahl) };
        let selbst = a == b;
        if n == 0 || (selbst && j == Some(i)) { return Ok((0, Grund::Kein)); }
        // p[0] = woher, p[z] = wohin; derselbe Behaelter steht nur einmal da.
        let mut p = vec![self.behaelter[a].clone()];
        if !selbst { p.push(self.behaelter[b].clone()); }
        let z = p.len() - 1;
        let k = &self.k;
        let anderes = j.and_then(|j| p[z].inhalt[j].filter(|s| s.was != st.was).map(|s| (j, s)));
        let (zahl, g) = if let Some((j, dort)) = anderes {
            if n < st.zahl { return Ok((0, Grund::Voll)); }
            let vorher: Vec<i64> = p.iter().map(|b| b.gewicht(k)).collect();
            p[0].inhalt[i] = None;
            p[z].inhalt[j] = None;
            for (wo, platz, s) in [(z, j, st), (0, i, dort)] {
                let g = p[wo].darf(k, platz, s.was)?;
                if g != Grund::Kein { return Ok((0, g)); }
                p[wo].inhalt[platz] = Some(s);
            }
            for (b, v) in p.iter().zip(vorher) {
                let jetzt = b.gewicht(k);
                if b.bau.max_gewicht > 0 && jetzt > b.bau.max_gewicht && jetzt > v { return Ok((0, Grund::Gewicht)); }
            }
            (n, Grund::Kein)
        } else {
            p[0].vom_platz(i, n);
            let (gelegt, g) = match j {
                None => p[z].hinein(k, st.was, n, !selbst)?,
                Some(j) => {
                    let m = if selbst { n } else { n.min(p[z].traegt(k, st.was)) };
                    let (gelegt, g) = if m == 0 { (0, Grund::Kein) } else { p[z].an_platz(k, j, st.was, m)? };
                    (gelegt, if g == Grund::Kein && gelegt < n { Grund::Gewicht } else { g })
                }
            };
            // Was nicht passte, bleibt, wo es lag.
            if gelegt < n {
                let liegt = p[0].inhalt[i].filter(|s| s.was == st.was).map_or(0, |s| s.zahl);
                p[0].inhalt[i] = Some(Stapel { was: st.was, zahl: liegt + n - gelegt });
            }
            (gelegt, g)
        };
        for b in &mut p { b.stutzen(); }
        if !selbst { self.behaelter[b] = p.remove(1); }
        self.behaelter[a] = p.remove(0);
        Ok((zahl, g))
    }

    pub fn alles_verschieben(&mut self, a: usize, b: usize) -> Result<i64, String> {
        let (mut summe, mut grund) = (0, Grund::Kein);
        for i in 0..self.behaelter[a].inhalt.len() {
            // Ein grenzenloser Behaelter wird dabei kuerzer.
            if a == b || self.behaelter[a].inhalt.get(i).copied().flatten().is_none() { continue; }
            let (n, g) = self.verschieben_roh(a, i, b, None, -1)?;
            summe += n;
            if grund == Grund::Kein { grund = g; }
        }
        self.grund = grund;
        Ok(summe)
    }

    /// `n` < 0 = die Haelfte. Liefert den neuen Platz.
    pub fn teilen(&mut self, b: usize, i: usize, n: i64) -> Result<Option<usize>, String> {
        let Some(st) = self.behaelter[b].inhalt[i] else { self.grund = Grund::Leer; return Ok(None) };
        let n = if n < 0 { st.zahl / 2 } else { n };
        if n == 0 || n >= st.zahl { self.grund = Grund::Fehlt; return Ok(None); }
        let mut neu = self.behaelter[b].clone();
        neu.vom_platz(i, n);
        if neu.bau.plaetze.is_none() && neu.inhalt.len() < MAX_PLAETZE { neu.inhalt.push(None); }
        self.grund = Grund::Voll;
        for j in 0..neu.inhalt.len() {
            if neu.inhalt[j].is_some() || neu.darf(&self.k, j, st.was)? != Grund::Kein { continue; }
            neu.inhalt[j] = Some(Stapel { was: st.was, zahl: n });
            neu.stutzen();
            self.behaelter[b] = neu;
            self.grund = Grund::Kein;
            return Ok(Some(j));
        }
        Ok(None)
    }

    pub fn sortieren(&mut self, b: usize, nach: &str) -> Result<(), String> {
        let b = &mut self.behaelter[b];
        if b.ausruestung() { return Err(format!("{} hat benannte Plaetze, da gibt es nichts zu sortieren", b.bau.name)); }
        b.sortieren(&self.k, nach);
        Ok(())
    }

    /// Legt den Stapel an den ersten benannten Platz, der ihn nimmt: erst
    /// ein freier, sonst tauscht er.
    pub fn anziehen(&mut self, a: usize, i: usize, b: usize) -> Result<Option<usize>, String> {
        let ziel = &self.behaelter[b];
        if !ziel.ausruestung() { return Err(format!("{} hat keine benannten Plaetze", ziel.bau.name)); }
        let frei: Vec<bool> = ziel.inhalt.iter().map(|s| s.is_none()).collect();
        let mut grund = Grund::Marke;
        for leere in [true, false] {
            for (j, f) in frei.iter().enumerate() {
                if *f != leere { continue; }
                let (n, g) = self.verschieben_roh(a, i, b, Some(j), -1)?;
                if n > 0 { self.grund = g; return Ok(Some(j)); }
                if grund == Grund::Marke && g != Grund::Kein { grund = g; }
            }
        }
        self.grund = grund;
        Ok(None)
    }

    // ------------------------------------------------------------ Beute

    pub fn wuerfeln(&mut self, tafel: usize) -> Result<Mengen, String> {
        let zu_viel = || format!("mehr als {} Zuege -- zu viele Tafeln ineinander", MAX_SCHRITTE);
        let mut aus: Mengen = Vec::new();
        let mut z = self.zufall;
        let mut schritte = 0;
        // Ein eigener Stapel: Tafeln duerfen tief ineinander liegen.
        let mut offen = vec![Zug::Tafel(tafel)];
        while let Some(zug) = offen.pop() {
            schritte += 1;
            match zug {
                Zug::Nichts => {}
                Zug::Ding { was, von, bis } => dazu(&mut aus, was, zwischen(&mut z, von, bis)),
                Zug::Tafel(t) => {
                    let t = &self.k.tafeln[t];
                    let mut liste = t.immer.clone();
                    let summe: i64 = t.zeilen.iter().map(|(g, _)| g).sum();
                    let zuege = if summe > 0 { zwischen(&mut z, t.zuege.0, t.zuege.1) } else { 0 };
                    for _ in 0..zuege {
                        let mut x = unter(&mut z, summe as u64) as i64;
                        for (g, zug) in &t.zeilen {
                            if x < *g { liste.push(zug.clone()); break; }
                            x -= g;
                        }
                    }
                    if schritte + offen.len() + liste.len() > MAX_SCHRITTE { return Err(zu_viel()); }
                    offen.extend(liste.into_iter().rev());
                }
            }
        }
        self.zufall = z;
        Ok(aus)
    }

    // ---------------------------------------------------------- Rezepte

    pub fn fehlt(&self, b: usize, r: usize) -> Mengen {
        let r = &self.k.rezepte[r];
        let mut soll: Mengen = Vec::new();
        for &(was, n) in r.braucht.iter().chain(&r.behaelt) { dazu(&mut soll, was, n); }
        soll.into_iter().map(|(was, n)| (was, n - self.behaelter[b].zahl(was))).filter(|x| x.1 > 0).collect()
    }

    /// Verbraucht die Zutaten und legt das Ergebnis hinein -- alles oder
    /// nichts. `nur_fragen` aendert nichts.
    pub fn herstellen(&mut self, b: usize, r: usize, nur_fragen: bool) -> Result<bool, String> {
        if !self.fehlt(b, r).is_empty() { self.grund = Grund::Fehlt; return Ok(false); }
        let mut neu = self.behaelter[b].clone();
        for &(was, n) in &self.k.rezepte[r].braucht { neu.heraus(was, n); }
        for &(was, n) in &self.k.rezepte[r].macht {
            let (gelegt, g) = neu.hinein(&self.k, was, n, true)?;
            if gelegt < n { self.grund = g; return Ok(false); }
        }
        if !nur_fragen { self.behaelter[b] = neu; }
        self.grund = Grund::Kein;
        Ok(true)
    }

    // ------------------------------------------------------------- Stand

    pub fn sichern(&self) -> String {
        let mut s = format!("items\t1\nseed\t{}\n", self.zufall);
        for n in &self.weg { s.push_str(&format!("gone\t{}\n", maske(n))); }
        for b in &self.behaelter {
            let bau = &b.bau;
            s.push_str(&format!("bag\t{}\t{}\n", maske(&bau.name), bau.vorlage));
            if bau.eigene_plaetze { s.push_str(&format!("slots\t{}\n", b.inhalt.len())); }
            if bau.eigenes_gewicht { s.push_str(&format!("weight\t{}\n", bau.max_gewicht)); }
            for (name, w) in bau.eigene_werte.iter().filter_map(|n| bau.werte.get(n)) {
                let (a, t) = match w {
                    W::Bool(b) => ("b", if *b { "1".to_string() } else { "0".to_string() }),
                    W::Ganz(x) => ("i", x.to_string()),
                    W::Zahl(x) => ("f", format!("{:?}", x)),
                    W::Text(x) => ("s", maske(x)),
                };
                s.push_str(&format!("value\t{}\t{}\t{}\n", maske(name), a, t));
            }
            for (i, st) in b.inhalt.iter().enumerate() {
                if let Some(st) = st { s.push_str(&format!("put\t{}\t{}\t{}\n", i, self.k.dinge[st.was].name, st.zahl)); }
            }
        }
        s
    }

    /// Liest einen Stand von `sichern` und liefert, was keinen Platz mehr
    /// fand (Name, Menge): Gegenstaende, die es nicht mehr gibt, oder
    /// Behaelter, die kleiner geworden sind. Geht es schief, bleibt alles,
    /// wie es war.
    pub fn laden(&mut self, text: &str) -> Result<Vec<(String, i64)>, String> {
        let mut neu = Welt { k: std::mem::take(&mut self.k), behaelter: vec![], index: HashMap::new(), weg: vec![], zufall: self.zufall, grund: Grund::Kein };
        match neu.lesen(text) {
            Ok(rest) => { *self = neu; Ok(rest) }
            Err(m) => { self.k = neu.k; Err(m) }
        }
    }

    fn lesen(&mut self, text: &str) -> Result<Vec<(String, i64)>, String> {
        let mut rest: Vec<(String, i64)> = Vec::new();
        let uebrig = |rest: &mut Vec<(String, i64)>, n: &str, z: i64| match rest.iter_mut().find(|x| x.0 == n) {
            Some(x) => x.1 = x.1.saturating_add(z),
            None => rest.push((n.to_string(), z)),
        };
        let kein_stand = || "das ist kein Stand von ITEMS_SAVE$".to_string();
        let mut kopf = false;
        // Was nicht an seinen Platz kann, sucht sich danach einen anderen.
        let mut spaeter: Vec<(usize, usize, i64)> = Vec::new();
        for (nr, z) in text.lines().enumerate() {
            let z = z.trim_end_matches('\r');
            if z.is_empty() { continue; }
            let kaputt = || format!("Zeile {} des Stands ist kaputt: {}", nr + 1, z);
            let f: Vec<&str> = z.split('\t').collect();
            let hier = self.behaelter.len().wrapping_sub(1);
            match f.as_slice() {
                ["items", "1"] => kopf = true,
                ["items", v] => return Err(format!("Stand Fassung {} kenne ich nicht", v)),
                _ if !kopf => return Err(kein_stand()),
                ["seed", n] => self.zufall = n.parse().map_err(|_| kaputt())?,
                ["gone", n] => self.weg.push(entmaske(n)),
                ["bag", n, v] => {
                    let n = entmaske(n);
                    if self.gibt(&n) { return Err(kaputt()); }
                    let b = Behaelter::aus(self.k.vorlage.get(*v).map(|&i| &self.k.vorlagen[i]), &n);
                    self.index.insert(n.to_lowercase(), self.behaelter.len());
                    self.behaelter.push(b);
                }
                _ if self.behaelter.is_empty() => return Err(kaputt()),
                ["slots", n] => {
                    let n = n.parse().map_err(|_| kaputt())?;
                    // Wurde in der Datei eine Ausruestung daraus, gilt die Datei.
                    if !self.behaelter[hier].ausruestung() { self.plaetze_setzen(hier, n).map_err(|_| kaputt())?; }
                }
                ["weight", n] => {
                    let g = n.parse().ok().filter(|g| (0..=MAX_LAST).contains(g)).ok_or_else(kaputt)?;
                    self.gewicht_setzen(hier, g);
                }
                ["value", n, a, t] => {
                    let w = match *a {
                        "b" => W::Bool(*t == "1"),
                        "i" => W::Ganz(t.parse().map_err(|_| kaputt())?),
                        "f" => W::Zahl(t.parse().map_err(|_| kaputt())?),
                        "s" => W::Text(entmaske(t)),
                        _ => return Err(kaputt()),
                    };
                    // Hat der Wert in der Datei jetzt einen anderen Typ, gilt die Datei.
                    let _ = self.wert_setzen(hier, &entmaske(n), w);
                }
                ["put", i, n, zahl] => {
                    let i: usize = i.parse().map_err(|_| kaputt())?;
                    let zahl: i64 = zahl.parse().ok().filter(|z| (1..=MAX_STAPEL).contains(z)).ok_or_else(kaputt)?;
                    let Some(&was) = self.k.ding.get(&n.to_lowercase()) else { uebrig(&mut rest, n, zahl); continue };
                    let b = &mut self.behaelter[hier];
                    if b.bau.plaetze.is_none() && i < MAX_PLAETZE && i >= b.inhalt.len() { b.inhalt.resize(i + 1, None); }
                    // Nur die Marke zaehlt: was angelegt war, bleibt es, auch wenn ein Wert gesunken ist.
                    let darf = i < b.inhalt.len() && b.inhalt[i].is_none() && b.marke_passt(&self.k, i, was);
                    let da = if darf { zahl.min(self.k.dinge[was].stapel) } else { 0 };
                    if da > 0 { b.inhalt[i] = Some(Stapel { was, zahl: da }); }
                    if da < zahl { spaeter.push((hier, was, zahl - da)); }
                }
                _ => return Err(kaputt()),
            }
        }
        if !kopf { return Err(kein_stand()); }
        for (b, was, n) in spaeter {
            // Braucht der Gegenstand einen Wert, den der Behaelter nicht hat, bleibt er uebrig.
            let mut neu = self.behaelter[b].clone();
            let gelegt = neu.hinein(&self.k, was, n, false).map_or(0, |x| x.0);
            if gelegt > 0 { self.behaelter[b] = neu; }
            if gelegt < n { uebrig(&mut rest, &self.k.dinge[was].name, n - gelegt); }
        }
        // Behaelter, die der Stand nicht kennt, kommen frisch aus der Datei.
        for i in 0..self.k.vorlagen.len() {
            let name = self.k.vorlagen[i].name.clone();
            if self.gibt(&name) || self.weg.contains(&name.to_lowercase()) { continue; }
            let b = self.bauen(i, &name)?;
            self.behaelter.push(b);
        }
        for b in &mut self.behaelter { b.stutzen(); }
        self.zaehlen();
        Ok(rest)
    }
}

fn maske(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

fn entmaske(s: &str) -> String {
    let mut aus = String::new();
    let mut z = s.chars();
    while let Some(c) = z.next() {
        if c != '\\' { aus.push(c); continue; }
        match z.next() {
            Some('t') => aus.push('\t'),
            Some('n') => aus.push('\n'),
            Some('r') => aus.push('\r'),
            Some(d) => aus.push(d),
            None => {}
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sprache::lesen;

    const Q: &str = r#"
item apfel "Apfel"
    #essen
    stack 5
    weight 0.2
    value 2
item trank "Heiltrank"
    #trank
    stack 3
    weight 0.5
    value 12
item schwert "Schwert"
    #waffe
    weight 3
    value 40
    need kraft >= 4
item zweihaender "Zweihänder"
    #waffe
    weight 6
    value 90
    blocks schild
item schild "Schild"
    #schild
    weight 4
item muenze "Münze"
    stack 1000
item kraut
    stack 10
item moerser
    weight 1

bag sack
    slots 3
    slots 1 #trank
    weight 12
bag held
    slot hand #waffe
    slot schild #schild
    kraft = 5
bag kiste
bag klein
    slots 1

loot truhe
    rolls 2-4
    always: 5-9 muenze
    5: 1-3 apfel
    1: loot edel
    3: nothing
loot edel
    1: schwert
    2: trank

recipe trank
    needs 2 kraut
    keeps moerser
    makes trank
recipe karren
    needs apfel
    makes 2 schild
"#;

    fn welt() -> Welt { Welt::neu(lesen(Q, "t").unwrap()).unwrap() }

    fn bild(w: &Welt, b: &str) -> String {
        let b = &w.behaelter[w.nr(b).unwrap()];
        b.inhalt.iter().map(|s| s.map_or("-".into(), |s| format!("{}{}", s.zahl, w.k.dinge[s.was].name))).collect::<Vec<_>>().join(" ")
    }

    fn rein(w: &mut Welt, b: &str, was: &str, n: i64) -> i64 {
        let (b, was) = (w.nr(b).unwrap(), w.ding(was).unwrap());
        w.hinein(b, was, n).unwrap()
    }

    fn schieben(w: &mut Welt, a: &str, i: usize, b: &str, j: i64, n: i64) -> (i64, &'static str) {
        let (a, b) = (w.nr(a).unwrap(), w.nr(b).unwrap());
        let j = if j < 0 { None } else { Some(j as usize) };
        (w.verschieben(a, i, b, j, n).unwrap(), w.grund.wort())
    }

    #[test]
    fn hinein_stapelt_und_kennt_grenzen() {
        let mut w = welt();
        assert_eq!(rein(&mut w, "sack", "apfel", 7), 7);
        assert_eq!(rein(&mut w, "sack", "apfel", 2), 2);
        // Der Trank sucht zuerst den Platz, der nur fuer Traenke ist.
        assert_eq!(rein(&mut w, "sack", "trank", 4), 4);
        assert_eq!(bild(&w, "sack"), "5apfel 4apfel 1trank 3trank");
        assert_eq!((rein(&mut w, "sack", "kraut", 1), w.grund), (0, Grund::Voll));
        let mut w = welt();
        // 10 von 12 kg: vier Traenke duerften noch, drei haben Platz.
        rein(&mut w, "sack", "schwert", 2);
        rein(&mut w, "sack", "schild", 1);
        assert_eq!((rein(&mut w, "sack", "trank", 9), w.grund), (3, Grund::Voll));
        let mut w = welt();
        assert_eq!((rein(&mut w, "sack", "schild", 5), w.grund), (3, Grund::Gewicht));
    }

    #[test]
    fn gewicht_auf_den_punkt() {
        let mut w = Welt::neu(lesen("item rune\n  weight 0.1\n  stack 9\nbag b\n  weight 0.3\n", "t").unwrap()).unwrap();
        assert_eq!((rein(&mut w, "b", "rune", 9), w.grund), (3, Grund::Gewicht));
    }

    #[test]
    fn grenzenlos() {
        let mut w = welt();
        assert_eq!(rein(&mut w, "kiste", "schwert", 3), 3);
        assert_eq!(bild(&w, "kiste"), "1schwert 1schwert 1schwert");
        let k = w.nr("kiste").unwrap();
        assert_eq!(w.vom_platz(k, 2, -1), 1);
        assert_eq!(bild(&w, "kiste"), "1schwert 1schwert");
        assert_eq!((rein(&mut w, "kiste", "schild", 20_000), w.grund), (9998, Grund::Voll));
    }

    #[test]
    fn ausruestung() {
        let mut w = welt();
        rein(&mut w, "sack", "schwert", 1);
        rein(&mut w, "sack", "schild", 1);
        assert_eq!(schieben(&mut w, "sack", 0, "held", 1, -1), (0, "tag"));
        let (s, h) = (w.nr("sack").unwrap(), w.nr("held").unwrap());
        assert_eq!(w.anziehen(s, 1, h).unwrap(), Some(1));
        w.wert_setzen(h, "Kraft", W::Ganz(3)).unwrap();
        assert_eq!((w.anziehen(s, 0, h).unwrap(), w.grund), (None, Grund::Braucht));
        w.wert_setzen(h, "kraft", W::Ganz(4)).unwrap();
        assert_eq!(w.anziehen(s, 0, h).unwrap(), Some(0));
        assert_eq!(bild(&w, "held"), "1schwert 1schild");
        // Der Zweihaender braucht die Schildhand frei.
        rein(&mut w, "sack", "zweihaender", 1);
        assert_eq!((w.anziehen(s, 0, h).unwrap(), w.grund), (None, Grund::Gesperrt));
        assert_eq!(schieben(&mut w, "held", 1, "sack", -1, -1), (1, ""));
        assert_eq!(w.anziehen(s, 0, h).unwrap(), Some(0));
        assert_eq!((bild(&w, "held"), bild(&w, "sack")), ("1zweihaender -".into(), "1schwert 1schild - -".into()));
        // ... und der Schild nicht neben den Zweihaender.
        assert_eq!((w.anziehen(s, 1, h).unwrap(), w.grund), (None, Grund::Gesperrt));
    }

    #[test]
    fn verschieben_verbinden_tauschen() {
        let mut w = welt();
        rein(&mut w, "sack", "apfel", 8);
        assert_eq!(schieben(&mut w, "sack", 0, "sack", 1, -1), (2, "full"));
        assert_eq!(bild(&w, "sack"), "3apfel 5apfel - -");
        assert_eq!(schieben(&mut w, "sack", 1, "sack", 2, 2), (2, ""));
        assert_eq!(bild(&w, "sack"), "3apfel 3apfel 2apfel -");
        assert_eq!(schieben(&mut w, "sack", 0, "sack", 3, -1), (0, "tag"));
        assert_eq!(schieben(&mut w, "sack", 0, "sack", 0, -1), (0, ""));
        rein(&mut w, "kiste", "schwert", 1);
        // Nur der ganze Stapel tauscht.
        assert_eq!(schieben(&mut w, "sack", 0, "kiste", 0, 1), (0, "full"));
        assert_eq!(schieben(&mut w, "sack", 0, "kiste", 0, -1), (3, ""));
        assert_eq!((bild(&w, "sack"), bild(&w, "kiste")), ("1schwert 3apfel 2apfel -".into(), "3apfel".into()));
        // Ein Tausch darf nicht ueber das Gewicht: 3 + 6 + 1 kg Aepfel, dann fuer 2 Aepfel ein Schild.
        rein(&mut w, "kiste", "zweihaender", 2);
        assert_eq!(schieben(&mut w, "kiste", 1, "sack", 1, -1), (1, ""));
        assert_eq!(schieben(&mut w, "kiste", 2, "sack", 2, -1), (0, "weight"));
        assert_eq!(bild(&w, "sack"), "1schwert 1zweihaender 2apfel -");
        // Aus einem leeren Platz kommt nichts.
        assert_eq!(schieben(&mut w, "sack", 3, "kiste", -1, -1), (0, "empty"));
    }

    #[test]
    fn rest_bleibt_liegen() {
        let mut w = welt();
        rein(&mut w, "klein", "apfel", 3);
        rein(&mut w, "kiste", "apfel", 5);
        assert_eq!(schieben(&mut w, "kiste", 0, "klein", -1, -1), (2, "full"));
        assert_eq!((bild(&w, "klein"), bild(&w, "kiste")), ("5apfel".into(), "3apfel".into()));
        rein(&mut w, "kiste", "muenze", 20);
        let (a, b) = (w.nr("kiste").unwrap(), w.nr("sack").unwrap());
        assert_eq!(w.alles_verschieben(a, b).unwrap(), 23);
        assert_eq!((bild(&w, "kiste"), bild(&w, "sack")), ("".into(), "3apfel 20muenze - -".into()));
    }

    #[test]
    fn teilen_und_sortieren() {
        let mut w = welt();
        rein(&mut w, "sack", "apfel", 5);
        let s = w.nr("sack").unwrap();
        assert_eq!(w.teilen(s, 0, -1).unwrap(), Some(1));
        assert_eq!(w.teilen(s, 0, 3).unwrap(), None);
        assert_eq!(w.teilen(s, 0, 1).unwrap(), Some(2));
        assert_eq!((bild(&w, "sack"), w.teilen(s, 0, 1).unwrap(), w.grund), ("2apfel 2apfel 1apfel -".into(), None, Grund::Voll));
        w.sortieren(s, "file").unwrap();
        assert_eq!(bild(&w, "sack"), "5apfel - - -");
        rein(&mut w, "sack", "schwert", 1);
        rein(&mut w, "sack", "trank", 4);
        for (nach, soll) in [("value", "1schwert 1trank 5apfel 3trank"), ("title", "5apfel 1trank 1schwert 3trank"), ("weight", "1schwert 1trank 5apfel 3trank"), ("amount", "5apfel 1trank 1schwert 3trank")] {
            w.sortieren(s, nach).unwrap();
            assert_eq!(bild(&w, "sack"), soll, "{}", nach);
        }
        let h = w.nr("held").unwrap();
        assert!(w.sortieren(h, "file").is_err());
        // Grenzenlos: der neue Platz kommt hinten dazu.
        rein(&mut w, "kiste", "apfel", 4);
        let k = w.nr("kiste").unwrap();
        assert_eq!((w.teilen(k, 0, 1).unwrap(), bild(&w, "kiste")), (Some(1), "3apfel 1apfel".into()));
    }

    #[test]
    fn beute_mit_keim() {
        let mut w = welt();
        let t = w.tafel("truhe").unwrap();
        w.zufall = 7;
        let eins: Vec<Mengen> = (0..5).map(|_| w.wuerfeln(t).unwrap()).collect();
        w.zufall = 7;
        let zwei: Vec<Mengen> = (0..5).map(|_| w.wuerfeln(t).unwrap()).collect();
        assert_eq!(eins, zwei);
        // Fest verdrahtet: so muss es auf jedem System aussehen.
        let text = |m: &Mengen| m.iter().map(|(i, n)| format!("{}{}", n, w.k.dinge[*i].name)).collect::<Vec<_>>().join(" ");
        assert_eq!(eins.iter().map(text).collect::<Vec<_>>(), ["7muenze 1apfel 1trank", "5muenze 6apfel", "8muenze 6apfel", "9muenze 4apfel", "5muenze 2apfel"]);
    }

    #[test]
    fn beute_verteilung() {
        let mut w = Welt::neu(lesen("item a\nitem b\nloot t\n  9: a\n  1: b\nloot n\n  rolls 0\n  1: a\nloot l\n  rolls 5\n", "t").unwrap()).unwrap();
        let mut z = [0; 2];
        for _ in 0..10_000 { for (i, n) in w.wuerfeln(0).unwrap() { z[i] += n; } }
        assert!((8850..9150).contains(&z[0]) && z[0] + z[1] == 10_000, "{:?}", z);
        assert_eq!((w.wuerfeln(1).unwrap(), w.wuerfeln(2).unwrap()), (vec![], vec![]));
    }

    #[test]
    fn beute_kommt_zum_ende() {
        // 3 Tafeln ineinander mit je 10000 Zuegen: 1e12 Zuege, ein Fehler statt einer Ewigkeit.
        let mut w = Welt::neu(lesen("item a\nloot x\n  rolls 10000\n  1: loot y\nloot y\n  rolls 10000\n  1: loot z\nloot z\n  rolls 10000\n  1: a\n", "t").unwrap()).unwrap();
        assert!(w.wuerfeln(0).unwrap_err().starts_with("mehr als 1000000 Zuege"));
    }

    #[test]
    fn rezepte() {
        let mut w = welt();
        let (s, r) = (w.nr("sack").unwrap(), w.rezept("Trank").unwrap());
        rein(&mut w, "sack", "kraut", 3);
        assert_eq!(w.fehlt(s, r), [(w.ding("moerser").unwrap(), 1)]);
        assert_eq!((w.herstellen(s, r, false).unwrap(), w.grund), (false, Grund::Fehlt));
        rein(&mut w, "sack", "moerser", 1);
        assert!(w.herstellen(s, r, true).unwrap());
        assert_eq!(bild(&w, "sack"), "3kraut 1moerser - -");
        assert!(w.herstellen(s, r, false).unwrap());
        assert_eq!(bild(&w, "sack"), "1kraut 1moerser - 1trank");
        // Kein Platz fuer das Ergebnis: auch die Zutat bleibt.
        let (k, r) = (w.nr("klein").unwrap(), w.rezept("karren").unwrap());
        rein(&mut w, "klein", "apfel", 1);
        assert_eq!((w.herstellen(k, r, false).unwrap(), w.grund, bild(&w, "klein")), (false, Grund::Voll, "1apfel".into()));
    }

    #[test]
    fn stand_hin_und_zurueck() {
        let mut w = welt();
        rein(&mut w, "sack", "apfel", 7);
        rein(&mut w, "sack", "trank", 2);
        rein(&mut w, "held", "schwert", 1);
        w.anlegen("truhe\t7", "").unwrap();
        rein(&mut w, "truhe\t7", "muenze", 30);
        w.anlegen("Ida", "held").unwrap();
        let (i, s, k) = (w.nr("ida").unwrap(), w.nr("sack").unwrap(), w.nr("klein").unwrap());
        w.wert_setzen(i, "kraft", W::Ganz(1)).unwrap();
        w.wert_setzen(i, "spruch", W::Text("a\nb".into())).unwrap();
        w.plaetze_setzen(s, 6).unwrap();
        w.gewicht_setzen(s, 99_000);
        w.entfernen(k);
        w.zufall = 42;
        let t = w.sichern();
        let mut x = welt();
        assert_eq!(x.laden(&t).unwrap(), []);
        assert_eq!(x.sichern(), t);
        assert!(!x.gibt("klein"));
        assert_eq!((bild(&x, "sack"), bild(&x, "truhe\t7")), ("5apfel 2apfel - 2trank - -".into(), "30muenze".into()));
        let i = x.nr("ida").unwrap();
        assert_eq!(x.behaelter[i].bau.werte["spruch"].1, W::Text("a\nb".into()));
        assert_eq!(x.behaelter[x.nr("sack").unwrap()].bau.max_gewicht, 99_000);
    }

    #[test]
    fn stand_aus_aelterer_fassung() {
        let mut w = welt();
        rein(&mut w, "sack", "apfel", 10);
        rein(&mut w, "sack", "kraut", 4);
        rein(&mut w, "sack", "trank", 1);
        let h = w.nr("held").unwrap();
        rein(&mut w, "held", "schwert", 1);
        w.wert_setzen(h, "kraft", W::Ganz(1)).unwrap();
        let t = w.sichern();
        // In der neuen Fassung: kein Kraut mehr, der Sack hat zwei Plaetze, Aepfel stapeln zu 4, ein neuer Beutel.
        let q = Q.replace("item kraut\n    stack 10", "item halm").replace("2 kraut", "2 halm")
            .replace("    slots 3\n    slots 1 #trank\n", "    slots 2\n").replace("stack 5", "stack 4")
            + "bag neu\n  holds 2 apfel\n";
        let mut x = Welt::neu(lesen(&q, "t").unwrap()).unwrap();
        assert_eq!(x.laden(&t).unwrap(), [("kraut".to_string(), 4), ("apfel".into(), 2), ("trank".into(), 1)]);
        assert_eq!((bild(&x, "sack"), bild(&x, "neu")), ("4apfel 4apfel".into(), "2apfel".into()));
        // Das Schwert bleibt in der Hand, obwohl die Kraft nicht mehr reicht.
        assert_eq!(bild(&x, "held"), "1schwert -");
    }

    #[test]
    fn kaputter_stand_aendert_nichts() {
        let mut w = welt();
        rein(&mut w, "sack", "apfel", 3);
        for (t, m) in [
            ("", "das ist kein Stand von ITEMS_SAVE$"),
            ("hallo", "das ist kein Stand von ITEMS_SAVE$"),
            ("items\t9", "Stand Fassung 9 kenne ich nicht"),
            ("items\t1\nput\t0\tapfel\t1", "Zeile 2 des Stands ist kaputt: put\t0\tapfel\t1"),
            ("items\t1\nbag\tsack\tsack\nput\t0\tapfel\t-1", "Zeile 3 des Stands ist kaputt: put\t0\tapfel\t-1"),
            ("items\t1\nbag\ta\t\nbag\tA\t", "Zeile 3 des Stands ist kaputt: bag\tA\t"),
        ] {
            assert_eq!(w.laden(t).unwrap_err(), m);
        }
        assert_eq!(bild(&w, "sack"), "3apfel - - -");
    }

    /// Viele zufaellige Zuege: die Zahl der Stuecke bleibt gleich, kein
    /// Stapel wird zu gross, kein Behaelter schwerer als erlaubt.
    #[test]
    fn nichts_entsteht_und_nichts_verschwindet() {
        let mut w = welt();
        for (b, was, n) in [("kiste", "apfel", 23), ("kiste", "schwert", 2), ("kiste", "zweihaender", 1), ("kiste", "schild", 2), ("kiste", "trank", 8), ("sack", "muenze", 1500)] { rein(&mut w, b, was, n); }
        let soll: Vec<i64> = (0..w.k.dinge.len()).map(|d| w.behaelter.iter().map(|b| b.zahl(d)).sum()).collect();
        let mut z = 1;
        let mut geschoben = 0;
        for _ in 0..50_000 {
            let mut r = |n: usize| unter(&mut z, n as u64) as usize;
            let (a, b, art) = (r(4), r(4), r(10));
            let (na, nb) = (w.behaelter[a].inhalt.len(), w.behaelter[b].inhalt.len());
            if na == 0 { continue; }
            let i = r(na);
            let j = if nb == 0 || r(3) == 0 { None } else { Some(r(nb)) };
            let n = if r(2) == 0 { -1 } else { r(7) as i64 };
            match art {
                0 => { w.teilen(a, i, n).unwrap(); }
                1 => { let _ = w.sortieren(a, SORTEN[r(5)]); }
                2 => { let _ = w.anziehen(a, i, 1); }
                3 => { w.alles_verschieben(a, b).unwrap(); }
                _ => geschoben += w.verschieben(a, i, b, j, n).unwrap(),
            }
            for (d, s) in soll.iter().enumerate() {
                assert_eq!(w.behaelter.iter().map(|b| b.zahl(d)).sum::<i64>(), *s, "{}", w.k.dinge[d].name);
            }
            for b in &w.behaelter {
                assert!(b.inhalt.iter().flatten().all(|s| s.zahl >= 1 && s.zahl <= w.k.dinge[s.was].stapel));
                assert!(b.bau.max_gewicht == 0 || b.gewicht(&w.k) <= b.bau.max_gewicht);
                for (i, s) in b.inhalt.iter().enumerate() { if let Some(s) = s { assert_eq!(b.darf(&w.k, i, s.was), Ok(Grund::Kein)); } }
            }
        }
        assert!(geschoben > 10_000, "{}", geschoben);
    }
}
