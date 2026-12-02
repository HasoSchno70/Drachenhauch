//! Einen Verhaltensbaum Tick fuer Tick rechnen. Jeder Tick geht von der
//! Wurzel aus; ein Knoten, der im letzten Tick lief, macht weiter, alle
//! anderen fangen frisch an. Eine `sequence`, die weitermacht, fragt die
//! `check`s vor ihrem laufenden Kind neu (Waechter), `select` fragt jeden
//! Tick von vorn (Vorrang). Es laeuft hoechstens eine Aktion (`do`); ihr
//! Ende meldet das Programm.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::ausdruck::{Umwelt, A, W};
use crate::sprache::{Art, Baum, Programm, Teil};

/// Spielraum beim Vergleich von Sekunden: 60 mal 1/60 ist nicht genau 1.
const EPS: f64 = 1e-9;

/// Was ein Knoten in einem Tick liefert.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum St {
    Laeuft,
    Erfolg,
    Fehl,
}

impl St {
    pub fn wort(self) -> &'static str {
        match self {
            St::Laeuft => "running",
            St::Erfolg => "success",
            St::Fehl => "failure",
        }
    }
}

/// Was ein Knoten sich merkt.
#[derive(Clone, Debug, Default)]
struct Zust {
    /// Der Tick, in dem er zuletzt dran war, und was er da lieferte.
    tick: u64,
    st: Option<St>,
    /// sequence/random: das laufende Kind; repeat/retry: gezaehlte Runden.
    idx: usize,
    zahl: i64,
    /// repeat/retry: die Zahl; wait/timeout: die Sekunden.
    soll: i64,
    dauer: f64,
    /// Sekunden seit dem Beginn (0 im ersten Tick).
    zeit: f64,
    /// random: die Reihenfolge der Kinder.
    ordnung: Vec<usize>,
}

/// Die laufende Aktion.
#[derive(Clone, Debug)]
pub struct Aktion {
    pub knoten: usize,
    pub name: String,
    pub args: Vec<String>,
    /// Sekunden seit dem Beginn.
    pub zeit: f64,
    /// Was das Programm gemeldet hat.
    pub ergebnis: Option<bool>,
    /// Der Tick, in dem sie begann.
    pub tick: u64,
}

/// splitmix64: dieselbe Folge auf jedem System.
pub fn naechste_zahl(z: &mut u64) -> u64 {
    *z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut x = *z;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Argumente einer Aktion: an Leerraum getrennt, `"..."` haelt zusammen.
pub fn trennen(s: &str) -> Vec<String> {
    let mut aus = Vec::new();
    let mut t = String::new();
    let mut im = false;
    let mut da = false;
    for c in s.chars() {
        match c {
            '"' => { im = !im; da = true; }
            c if c.is_whitespace() && !im => {
                if da { aus.push(std::mem::take(&mut t)); da = false; }
            }
            c => { t.push(c); da = true; }
        }
    }
    if da { aus.push(t); }
    aus
}

/// Ein Wert in eine Variable: die Art bleibt (eine ganze Zahl darf in
/// eine FLOAT-Variable).
pub fn passend(alt: Option<&W>, neu: W, name: &str) -> Result<W, String> {
    match (alt, neu) {
        (None, w) => Ok(w),
        (Some(W::Zahl(_)), W::Ganz(n)) => Ok(W::Zahl(n as f64)),
        (Some(a), w) if a.art() == w.art() => Ok(w),
        (Some(a), w) => Err(format!("{} ist {}, nicht {}", name, a.art(), w.art())),
    }
}

type Vars = BTreeMap<String, (String, W)>;

struct Sicht<'a> {
    vars: &'a Vars,
    zufall: &'a mut u64,
}

impl Umwelt for Sicht<'_> {
    fn variable(&self, n: &str) -> Option<W> { self.vars.get(n).map(|(_, w)| w.clone()) }
    fn wuerfel(&mut self, n: i64) -> i64 { (naechste_zahl(self.zufall) % n as u64) as i64 + 1 }
}

/// Ist der Knoten ein Waechter (`check`, auch umgekehrt)? Solche
/// fragt eine `sequence` als Waechter jeden Tick neu.
fn rein(b: &Baum, id: usize) -> bool {
    match &b.knoten[id].art {
        Art::Pruefe(_) => true,
        Art::Umkehr => rein(b, b.knoten[id].kinder[0]),
        _ => false,
    }
}

/// Eine Figur mit ihrem Baum, ihren Variablen und ihrem Zustand.
#[derive(Clone, Debug)]
pub struct Instanz {
    pub prog: Arc<Programm>,
    pub baum: usize,
    vars: Vars,
    zust: Vec<Zust>,
    /// cooldown: ab welcher Uhrzeit das Kind wieder dran ist.
    bereit: Vec<f64>,
    /// Zaehlt die Ticks (der erste ist 1).
    pub tick: u64,
    /// Summe aller dt.
    uhr: f64,
    dt: f64,
    zufall: u64,
    pub aktion: Option<Aktion>,
    /// Die Aktion, die im letzten Tick abgebrochen wurde.
    pub abgebrochen: String,
    /// Was der letzte Tick lieferte.
    pub status: Option<St>,
}

impl Instanz {
    pub fn neu(prog: Arc<Programm>, baum: usize, keim: u64) -> Instanz {
        let mut vars = Vars::new();
        for (n, w) in &prog.deklariert {
            vars.insert(n.to_lowercase(), (n.clone(), w.clone()));
        }
        let mut i = Instanz {
            prog, baum, vars, zust: Vec::new(), bereit: Vec::new(), tick: 0, uhr: 0.0, dt: 0.0,
            zufall: keim, aktion: None, abgebrochen: String::new(), status: None,
        };
        i.frisch_anfangen();
        i
    }

    /// Eine weitere Figur derselben Baeume: Variablen wie diese, sonst frisch.
    pub fn kopie(&self, keim: u64) -> Instanz {
        let mut i = Instanz::neu(self.prog.clone(), self.baum, keim);
        i.vars = self.vars.clone();
        i
    }

    fn frisch_anfangen(&mut self) {
        let n = self.prog.baeume[self.baum].knoten.len();
        self.zust = vec![Zust::default(); n];
        self.bereit = vec![f64::NEG_INFINITY; n];
        self.tick = 0;
        self.uhr = 0.0;
        self.status = None;
    }

    /// Die Nummer eines Baums; `""` = der jetzige.
    pub fn baum_von(&self, name: &str) -> Result<usize, String> {
        if name.is_empty() { return Ok(self.baum); }
        self.prog.index.get(&name.to_lowercase()).copied().ok_or_else(|| format!("den Baum {} gibt es nicht", name))
    }

    /// Faengt (im Baum `baum`) von vorn an; eine laufende Aktion gilt als
    /// abgebrochen, Variablen bleiben.
    pub fn zuruecksetzen(&mut self, baum: usize) {
        self.abgebrochen.clear();
        if let Some(a) = self.aktion.take() {
            if a.ergebnis.is_none() { self.abgebrochen = a.name; }
        }
        self.baum = baum;
        self.frisch_anfangen();
    }

    pub fn keim(&mut self, k: u64) { self.zufall = k; }

    pub fn setzen(&mut self, name: &str, w: W) -> Result<(), String> {
        let klein = name.to_lowercase();
        let alt = self.vars.get(&klein);
        let w = passend(alt.map(|(_, w)| w), w, name)?;
        let schreibweise = alt.map_or_else(|| name.to_string(), |(n, _)| n.clone());
        self.vars.insert(klein, (schreibweise, w));
        Ok(())
    }

    pub fn lesen(&self, name: &str) -> Option<&W> { self.vars.get(&name.to_lowercase()).map(|(_, w)| w) }

    pub fn variablen(&self) -> Vec<String> { self.vars.values().map(|(n, _)| n.clone()).collect() }

    /// Das Programm meldet das Ende der laufenden Aktion.
    pub fn melden(&mut self, ok: bool) -> Result<(), String> {
        match &mut self.aktion {
            Some(a) => { a.ergebnis = Some(ok); Ok(()) }
            None => Err("es laeuft keine Aktion".into()),
        }
    }

    /// Hat die laufende Aktion im letzten Tick begonnen?
    pub fn begonnen(&self) -> bool { self.aktion.as_ref().is_some_and(|a| a.tick == self.tick) }

    /// Die Quellzeile der laufenden Aktion, 0 ohne.
    pub fn zeile_jetzt(&self) -> usize {
        self.aktion.as_ref().map_or(0, |a| self.prog.baeume[self.baum].knoten[a.knoten].zeile)
    }

    /// Je Knoten: was er im letzten Tick lieferte, `""` = nicht dran.
    pub fn knoten_status(&self) -> Vec<&'static str> {
        self.zust.iter().map(|z| match z.st {
            Some(s) if z.tick == self.tick && self.tick > 0 => s.wort(),
            _ => "",
        }).collect()
    }

    /// Ein Tick: `dt` Sekunden seit dem letzten.
    pub fn ticken(&mut self, dt: f64) -> Result<St, String> {
        if !(dt >= 0.0) || !dt.is_finite() {
            return Err(format!("dt muss eine Zahl >= 0 sein, nicht {}", dt));
        }
        self.tick += 1;
        self.uhr += dt;
        self.dt = dt;
        self.abgebrochen.clear();
        let prog = self.prog.clone();
        let b = &prog.baeume[self.baum];
        let st = self.lauf(b, 0)?;
        // Eine Aktion, die der Baum in diesem Tick nicht erreicht hat, ist
        // vorbei -- abgebrochen, wenn das Programm sie nicht beendet hatte.
        if let Some(a) = &self.aktion {
            let z = &self.zust[a.knoten];
            if !(z.tick == self.tick && z.st == Some(St::Laeuft)) {
                if a.ergebnis.is_none() { self.abgebrochen = a.name.clone(); }
                self.aktion = None;
            }
        }
        self.status = Some(st);
        Ok(st)
    }

    fn ort(&self, b: &Baum, id: usize) -> String {
        format!("{}:{}", self.prog.name, b.knoten[id].zeile)
    }

    fn rechne(&mut self, b: &Baum, id: usize, a: &A) -> Result<W, String> {
        let mut s = Sicht { vars: &self.vars, zufall: &mut self.zufall };
        a.rechnen(&mut s).map_err(|m| format!("{}: {}", self.ort(b, id), m))
    }

    fn fehler(&self, b: &Baum, id: usize, m: String) -> String {
        format!("{}: {}", self.ort(b, id), m)
    }

    /// Sekunden fuer wait, timeout und cooldown.
    fn sekunden(&mut self, b: &Baum, id: usize, a: &A, wort: &str) -> Result<f64, String> {
        let s = match self.rechne(b, id, a)? {
            W::Ganz(n) => n as f64,
            W::Zahl(x) => x,
            w => return Err(self.fehler(b, id, format!("{} braucht eine Zahl (Sekunden), nicht {}", wort, w.art()))),
        };
        if !(s >= 0.0) {
            return Err(self.fehler(b, id, format!("{} braucht Sekunden >= 0, nicht {}", wort, s)));
        }
        Ok(s)
    }

    /// Wie oft fuer repeat und retry; -1 = ohne Ende.
    fn anzahl(&mut self, b: &Baum, id: usize, a: &Option<A>, wort: &str) -> Result<i64, String> {
        let Some(a) = a else { return Ok(-1) };
        match self.rechne(b, id, a)? {
            W::Ganz(n) if n >= 1 => Ok(n),
            W::Ganz(n) => Err(self.fehler(b, id, format!("{} braucht mindestens 1, nicht {}", wort, n))),
            w => Err(self.fehler(b, id, format!("{} braucht INTEGER, nicht {}", wort, w.art()))),
        }
    }

    fn satz(&mut self, b: &Baum, id: usize, t: &[Teil]) -> Result<String, String> {
        let mut s = String::new();
        for x in t {
            match x {
                Teil::Text(z) => s.push_str(z),
                Teil::Ausdr(a) => s.push_str(&self.rechne(b, id, a)?.to_string()),
            }
        }
        Ok(s)
    }

    /// Bricht alles ab, was unter `id` (samt `id`) in diesem Tick lief: es
    /// faengt beim naechsten Mal frisch an, eine Aktion darin ist am Ende
    /// des Ticks abgebrochen.
    fn abbrechen(&mut self, b: &Baum, id: usize) {
        let mut ende = id;
        while let Some(&l) = b.knoten[ende].kinder.last() { ende = l; }
        for z in &mut self.zust[id..=ende] {
            if z.tick == self.tick && z.st == Some(St::Laeuft) { z.st = Some(St::Fehl); }
        }
    }

    fn lauf(&mut self, b: &Baum, id: usize) -> Result<St, String> {
        let z = &mut self.zust[id];
        let frisch = !(z.tick + 1 == self.tick && z.st == Some(St::Laeuft));
        if frisch {
            z.idx = 0;
            z.zahl = 0;
            z.zeit = 0.0;
            z.ordnung.clear();
        } else {
            z.zeit += self.dt;
        }
        let k = &b.knoten[id];
        let st = match &k.art {
            Art::Folge => {
                let mut i = self.zust[id].idx;
                let mut st = None;
                if !frisch {
                    for &c in &k.kinder[..i] {
                        if rein(b, c) && self.lauf(b, c)? == St::Fehl {
                            st = Some(St::Fehl);
                            break;
                        }
                    }
                }
                while st.is_none() && i < k.kinder.len() {
                    match self.lauf(b, k.kinder[i])? {
                        St::Erfolg => i += 1,
                        s => st = Some(s),
                    }
                }
                self.zust[id].idx = i;
                st.unwrap_or(St::Erfolg)
            }
            Art::Wahl => {
                let mut st = St::Fehl;
                for &c in &k.kinder {
                    st = self.lauf(b, c)?;
                    if st != St::Fehl { break; }
                }
                st
            }
            Art::Zufall => {
                if frisch {
                    let mut o = k.kinder.clone();
                    for j in (1..o.len()).rev() {
                        let r = (naechste_zahl(&mut self.zufall) % (j as u64 + 1)) as usize;
                        o.swap(j, r);
                    }
                    self.zust[id].ordnung = o;
                }
                let mut i = self.zust[id].idx;
                let mut st = St::Fehl;
                while i < k.kinder.len() {
                    let c = self.zust[id].ordnung[i];
                    st = self.lauf(b, c)?;
                    if st != St::Fehl { break; }
                    i += 1;
                }
                self.zust[id].idx = i;
                st
            }
            Art::Umkehr => match self.lauf(b, k.kinder[0])? {
                St::Erfolg => St::Fehl,
                St::Fehl => St::Erfolg,
                St::Laeuft => St::Laeuft,
            },
            Art::Immer => match self.lauf(b, k.kinder[0])? {
                St::Laeuft => St::Laeuft,
                _ => St::Erfolg,
            },
            Art::Wiederhole(n) | Art::Erneut(n) => {
                let wiederhole = matches!(k.art, Art::Wiederhole(_));
                if frisch {
                    let s = self.anzahl(b, id, n, if wiederhole { "repeat" } else { "retry" })?;
                    self.zust[id].soll = s;
                }
                // repeat zaehlt Erfolge, retry Fehlschlaege; das andere Ende
                // gibt es gleich weiter.
                let zaehlt = if wiederhole { St::Erfolg } else { St::Fehl };
                match self.lauf(b, k.kinder[0])? {
                    s if s == zaehlt => {
                        let z = &mut self.zust[id];
                        z.zahl += 1;
                        if z.soll > 0 && z.zahl >= z.soll { s } else { St::Laeuft }
                    }
                    s => s,
                }
            }
            Art::Abkuehlen(s) => {
                if self.uhr < self.bereit[id] - EPS {
                    St::Fehl
                } else {
                    let st = self.lauf(b, k.kinder[0])?;
                    if st != St::Laeuft {
                        let d = self.sekunden(b, id, s, "cooldown")?;
                        self.bereit[id] = self.uhr + d;
                    }
                    st
                }
            }
            Art::Frist(s) => {
                if frisch {
                    let d = self.sekunden(b, id, s, "timeout")?;
                    self.zust[id].dauer = d;
                }
                // Das Kind kommt erst dran: meldet es gerade sein Ende, gilt
                // das noch. Laeuft es dann noch, ist die Zeit um.
                let st = self.lauf(b, k.kinder[0])?;
                let z = &self.zust[id];
                if st == St::Laeuft && z.zeit >= z.dauer - EPS {
                    self.abbrechen(b, k.kinder[0]);
                    St::Fehl
                } else {
                    st
                }
            }
            Art::Lauf(_) => self.lauf(b, k.kinder[0])?,
            Art::Pruefe(a) | Art::Fordere(a) => match self.rechne(b, id, a)? {
                W::Bool(true) => St::Erfolg,
                W::Bool(false) => St::Fehl,
                w => {
                    let wort = if matches!(k.art, Art::Pruefe(_)) { "check" } else { "require" };
                    return Err(self.fehler(b, id, format!("{} braucht BOOLEAN, nicht {}", wort, w.art())));
                }
            },
            Art::Setze { name, wert } => {
                let w = self.rechne(b, id, wert)?;
                let ort = self.ort(b, id);
                self.setzen(name, w).map_err(|m| format!("{}: {}", ort, m))?;
                St::Erfolg
            }
            Art::Erfolg => St::Erfolg,
            Art::Fehlschlag => St::Fehl,
            Art::Warte(s) => {
                if frisch {
                    let d = self.sekunden(b, id, s, "wait")?;
                    self.zust[id].dauer = d;
                }
                let z = &self.zust[id];
                if z.zeit >= z.dauer - EPS { St::Erfolg } else { St::Laeuft }
            }
            Art::Tue { name, args } => {
                let weiter = !frisch && self.aktion.as_ref().is_some_and(|a| a.knoten == id);
                if weiter {
                    let a = self.aktion.as_mut().expect("eben geprueft");
                    match a.ergebnis {
                        Some(ok) => {
                            self.aktion = None;
                            if ok { St::Erfolg } else { St::Fehl }
                        }
                        None => {
                            a.zeit += self.dt;
                            St::Laeuft
                        }
                    }
                } else {
                    let args = trennen(&self.satz(b, id, args)?);
                    if let Some(alt) = self.aktion.take() {
                        if alt.ergebnis.is_none() { self.abgebrochen = alt.name; }
                    }
                    self.aktion = Some(Aktion { knoten: id, name: name.clone(), args, zeit: 0.0, ergebnis: None, tick: self.tick });
                    St::Laeuft
                }
            }
        };
        let z = &mut self.zust[id];
        z.tick = self.tick;
        z.st = Some(st);
        Ok(st)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sprache::lesen;

    fn inst(q: &str) -> Instanz {
        Instanz::neu(Arc::new(lesen(q, "t").unwrap()), 0, 0)
    }

    /// Ein Tick: (Ergebnis, laufende Aktion, abgebrochene).
    fn t(i: &mut Instanz, dt: f64) -> (&'static str, String, String) {
        let st = i.ticken(dt).unwrap();
        (st.wort(), i.aktion.as_ref().map_or(String::new(), |a| a.name.clone()), i.abgebrochen.clone())
    }

    fn s(a: &str, b: &str, c: &str) -> (&'static str, String, String) {
        let w = match a { "running" => "running", "success" => "success", _ => "failure" };
        (w, b.to_string(), c.to_string())
    }

    const WACHE: &str = "declare sieht = false\ndeclare punkt = 0\n\
tree wache\n  select\n    sequence\n      check sieht\n      do verfolgen\n    sequence\n      do gehe_zu {punkt}\n      wait 1\n      set punkt = (punkt + 1) % 4\n";

    #[test]
    fn folge_mit_aktion_und_warten() {
        let mut w = inst(WACHE);
        assert_eq!(t(&mut w, 0.5), s("running", "gehe_zu", ""));
        assert!(w.begonnen());
        assert_eq!(w.aktion.as_ref().unwrap().args, ["0"]);
        assert_eq!(t(&mut w, 0.5), s("running", "gehe_zu", ""));
        assert!(!w.begonnen());
        assert_eq!(w.aktion.as_ref().unwrap().zeit, 0.5);
        w.melden(true).unwrap();
        // Die Aktion ist fertig, jetzt wartet die Folge eine Sekunde.
        assert_eq!(t(&mut w, 0.5), s("running", "", ""));
        assert_eq!(t(&mut w, 0.5), s("running", "", ""));
        assert_eq!(t(&mut w, 0.5), s("success", "", ""));
        assert_eq!(w.lesen("punkt"), Some(&W::Ganz(1)));
        assert_eq!(t(&mut w, 0.5), s("running", "gehe_zu", ""));
        assert_eq!(w.aktion.as_ref().unwrap().args, ["1"]);
        assert_eq!(w.knoten_status(), ["running", "failure", "failure", "", "running", "running", "", ""]);
    }

    #[test]
    fn vorrang_bricht_ab() {
        let mut w = inst(WACHE);
        assert_eq!(t(&mut w, 0.1), s("running", "gehe_zu", ""));
        w.setzen("sieht", W::Bool(true)).unwrap();
        assert_eq!(t(&mut w, 0.1), s("running", "verfolgen", "gehe_zu"));
        assert!(w.begonnen());
        assert_eq!(t(&mut w, 0.1), s("running", "verfolgen", ""));
        // Waechter: check sieht faellt -> verfolgen abgebrochen, gehe_zu frisch.
        w.setzen("sieht", W::Bool(false)).unwrap();
        assert_eq!(t(&mut w, 0.1), s("running", "gehe_zu", "verfolgen"));
        assert!(w.begonnen());
        // Ein gemeldetes Ende ist kein Abbruch, auch wenn der Baum woanders hingeht.
        w.melden(false).unwrap();
        w.setzen("sieht", W::Bool(true)).unwrap();
        assert_eq!(t(&mut w, 0.1), s("running", "verfolgen", ""));
    }

    #[test]
    fn waechter_in_der_folge() {
        let q = "declare a = true\ntree x\n  sequence\n    check a\n    do eins\n    invert\n      check not a\n    do zwei\n";
        let mut w = inst(q);
        assert_eq!(t(&mut w, 0.1), s("running", "eins", ""));
        w.melden(true).unwrap();
        assert_eq!(t(&mut w, 0.1), s("running", "zwei", ""));
        // eins laeuft nicht noch einmal, aber beide Waechter werden gefragt.
        assert_eq!(t(&mut w, 0.1), s("running", "zwei", ""));
        // check not a scheitert, das invert darueber gelingt.
        assert_eq!(w.knoten_status(), ["running", "success", "", "success", "failure", "running"]);
        w.setzen("a", W::Bool(false)).unwrap();
        assert_eq!(t(&mut w, 0.1), s("failure", "", "zwei"));
        // require gilt nur beim Erreichen: die Aktion laeuft weiter.
        let mut w = inst("declare a = true\ntree x\n  sequence\n    require a\n    do eins\n");
        assert_eq!(t(&mut w, 0.1), s("running", "eins", ""));
        w.setzen("a", W::Bool(false)).unwrap();
        assert_eq!(t(&mut w, 0.1), s("running", "eins", ""));
        assert_eq!(w.knoten_status(), ["running", "", "running"]);
        w.melden(true).unwrap();
        assert_eq!(t(&mut w, 0.1), s("success", "", ""));
        assert_eq!(t(&mut w, 0.1), s("failure", "", ""));
        let mut w = inst("tree x\n  require 2\n");
        assert_eq!(w.ticken(0.0), Err("t:2: require braucht BOOLEAN, nicht INTEGER".into()));
    }

    #[test]
    fn dekoratoren() {
        // repeat 3: je Tick eine Runde.
        let mut w = inst("declare n = 0\ntree x\n  repeat 3\n    set n = n + 1\n");
        assert_eq!(t(&mut w, 0.0).0, "running");
        assert_eq!(t(&mut w, 0.0).0, "running");
        assert_eq!(t(&mut w, 0.0).0, "success");
        assert_eq!(w.lesen("n"), Some(&W::Ganz(3)));
        // retry 2: zwei Versuche.
        let mut w = inst("declare n = 0\ntree x\n  retry 2\n    sequence\n      set n = n + 1\n      fail\n");
        assert_eq!(t(&mut w, 0.0).0, "running");
        assert_eq!(t(&mut w, 0.0).0, "failure");
        assert_eq!(w.lesen("n"), Some(&W::Ganz(2)));
        // always und invert.
        assert_eq!(t(&mut inst("tree x\n  always\n    fail\n"), 0.0).0, "success");
        assert_eq!(t(&mut inst("tree x\n  invert\n    succeed\n"), 0.0).0, "failure");
        // timeout 1 bricht eine Aktion nach einer Sekunde ab.
        let mut w = inst("tree x\n  timeout 1\n    do suchen\n");
        assert_eq!(t(&mut w, 0.25), s("running", "suchen", ""));
        for _ in 0..3 { assert_eq!(t(&mut w, 0.25), s("running", "suchen", "")); }
        assert_eq!(t(&mut w, 0.25), s("failure", "", "suchen"));
        assert_eq!(w.knoten_status(), ["failure", "failure"]);
        assert_eq!(t(&mut w, 0.25), s("running", "suchen", ""));
        assert!(w.begonnen());
        // Ein Ende, das genau mit der Frist kommt, gilt noch.
        let mut w = inst("tree x\n  timeout 0.5\n    do a\n");
        assert_eq!(t(&mut w, 0.25), s("running", "a", ""));
        assert_eq!(t(&mut w, 0.25), s("running", "a", ""));
        w.melden(true).unwrap();
        assert_eq!(t(&mut w, 0.25), s("success", "", ""));
    }

    #[test]
    fn abkuehlen() {
        let mut w = inst("declare n = 0\ntree x\n  select\n    cooldown 1\n      set n = n + 1\n    do warten\n");
        assert_eq!(t(&mut w, 0.5), s("success", "", ""));
        assert_eq!(t(&mut w, 0.5), s("running", "warten", ""));
        assert_eq!(t(&mut w, 0.5), s("success", "", "warten"));
        assert_eq!(w.lesen("n"), Some(&W::Ganz(2)));
        // 60 Ticks zu 1/60 sind eine Sekunde, auch mit Rundung.
        let mut w = inst("tree x\n  wait 1\n");
        for _ in 0..60 { assert_eq!(t(&mut w, 1.0 / 60.0).0, "running"); }
        assert_eq!(t(&mut w, 1.0 / 60.0).0, "success");
    }

    #[test]
    fn zufall_mit_keim() {
        let q = "declare n = 0\ntree x\n  random\n    set n = 1\n    set n = 2\n    set n = 3\n";
        let wurf = |k: u64| {
            let mut w = Instanz::neu(Arc::new(lesen(q, "t").unwrap()), 0, k);
            (0..20).map(|_| { w.ticken(0.0).unwrap(); w.lesen("n").cloned().unwrap() }).collect::<Vec<_>>()
        };
        assert_eq!(wurf(7), wurf(7));
        let alle = wurf(3);
        for n in 1..=3 { assert!(alle.contains(&W::Ganz(n)), "{:?}", alle); }
        // random mit Gedaechtnis: das laufende Kind bleibt.
        let mut w = inst("tree x\n  random\n    do a\n    do b\n");
        let erste = t(&mut w, 0.1).1;
        w.melden(false).unwrap();
        let zweite = t(&mut w, 0.1).1;
        assert_ne!(erste, zweite);
        w.melden(false).unwrap();
        assert_eq!(t(&mut w, 0.1).0, "failure");
    }

    #[test]
    fn laufzeitfehler_mit_zeile() {
        let mut w = inst("tree x\n  sequence\n    check n > 1\n");
        assert_eq!(w.ticken(0.0), Err("t:3: die Variable n gibt es nicht".into()));
        let mut w = inst("tree x\n  check 1\n");
        assert_eq!(w.ticken(0.0), Err("t:2: check braucht BOOLEAN, nicht INTEGER".into()));
        let mut w = inst("tree x\n  wait \"lang\"\n");
        assert_eq!(w.ticken(0.0), Err("t:2: wait braucht eine Zahl (Sekunden), nicht STRING".into()));
        let mut w = inst("tree x\n  repeat 0\n    succeed\n");
        assert_eq!(w.ticken(0.0), Err("t:2: repeat braucht mindestens 1, nicht 0".into()));
        let mut w = inst("declare n = 1\ntree x\n  set n = \"eins\"\n");
        assert_eq!(w.ticken(0.0), Err("t:3: n ist INTEGER, nicht STRING".into()));
        assert_eq!(inst(WACHE).ticken(-1.0), Err("dt muss eine Zahl >= 0 sein, nicht -1".into()));
        assert_eq!(inst(WACHE).melden(true), Err("es laeuft keine Aktion".into()));
    }

    #[test]
    fn zuruecksetzen_und_kopie() {
        let mut w = inst("declare n = 0\ntree a\n  do eins\ntree b\n  do zwei\n");
        assert_eq!(t(&mut w, 0.1), s("running", "eins", ""));
        w.setzen("N", W::Ganz(5)).unwrap();
        let b = w.baum_von("B").unwrap();
        w.zuruecksetzen(b);
        assert_eq!(w.abgebrochen, "eins");
        assert!(w.aktion.is_none());
        assert_eq!(t(&mut w, 0.1), s("running", "zwei", ""));
        let k = w.kopie(1);
        assert_eq!(k.lesen("n"), Some(&W::Ganz(5)));
        assert!(k.aktion.is_none() && k.tick == 0 && k.baum == 1);
        assert_eq!(w.variablen(), ["n"]);
        assert_eq!(w.baum_von("c"), Err("den Baum c gibt es nicht".into()));
    }
}
