//! Eine Geschichte abspielen: `naechstes` rechnet bis zum naechsten
//! Ereignis (Zeile, Auswahl, eigener Befehl, Ende), `waehlen` nimmt eine
//! Antwort. Dazu Variablen, Besuche und der Spielstand als Text.

use std::collections::{BTreeMap, HashSet};

use crate::ausdruck::{Umwelt, A, W};
use crate::sprache::{Befehl, Programm, Teil, Ziel};

/// Wie viele Befehle `naechstes` hoechstens rechnet, bevor es aufgibt.
pub const MAX_SCHRITTE: usize = 1_000_000;
/// Wie tief Abstecher (`<<detour>>`) gehen duerfen.
pub const MAX_TIEFE: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lage { Neu, Laeuft, Wahl, Ende }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ereignis { Keins, Zeile, Auswahl, Befehl, Ende }

impl Ereignis {
    pub fn wort(self) -> &'static str {
        match self {
            Ereignis::Keins => "",
            Ereignis::Zeile => "line",
            Ereignis::Auswahl => "choices",
            Ereignis::Befehl => "command",
            Ereignis::Ende => "end",
        }
    }
}

/// Eine angebotene Antwort: (Nummer in der Auswahl, Text, Marken).
#[derive(Clone, Debug, PartialEq)]
pub struct Angebot {
    pub nr: usize,
    pub text: String,
    pub marken: Vec<String>,
}

pub struct Geschichte {
    pub prog: Programm,
    /// Name klein -> (wie zuerst geschrieben, Wert).
    vars: BTreeMap<String, (String, W)>,
    besuche: Vec<i64>,
    /// Schluessel der schon gewaehlten `<<once>>`-Antworten.
    gewaehlt: HashSet<String>,
    pc: usize,
    stapel: Vec<usize>,
    pub lage: Lage,
    zufall: u64,
    // Das aktuelle Ereignis.
    pub art: Ereignis,
    pub sprecher: String,
    pub text: String,
    pub marken: Vec<String>,
    pub angebote: Vec<Angebot>,
    pub args: Vec<String>,
    /// Der Befehl, der das Ereignis lieferte.
    pub ereignis_pc: usize,
}

/// Was ein Ausdruck sieht.
struct Sicht<'a> {
    vars: &'a BTreeMap<String, (String, W)>,
    prog: &'a Programm,
    besuche: &'a [i64],
    zufall: &'a mut u64,
}

/// splitmix64: dieselbe Folge auf jedem System.
pub fn naechste_zahl(z: &mut u64) -> u64 {
    *z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut x = *z;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

impl Umwelt for Sicht<'_> {
    fn variable(&self, n: &str) -> Option<W> { self.vars.get(n).map(|(_, w)| w.clone()) }
    fn besuche(&self, k: &str) -> Option<i64> { self.prog.index.get(k).map(|&i| self.besuche[i]) }
    fn wuerfel(&mut self, n: i64) -> i64 { (naechste_zahl(self.zufall) % n as u64) as i64 + 1 }
}

/// Argumente eines eigenen Befehls: an Leerraum getrennt, `"..."` haelt
/// zusammen.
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

/// Text mit Masken fuer den Spielstand: `\\`, `\t`, `\n`.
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

impl Geschichte {
    pub fn neu(prog: Programm) -> Geschichte {
        let mut g = Geschichte {
            besuche: vec![0; prog.knoten.len()],
            prog,
            vars: BTreeMap::new(),
            gewaehlt: HashSet::new(),
            pc: 0,
            stapel: Vec::new(),
            lage: Lage::Neu,
            zufall: 0,
            art: Ereignis::Keins,
            sprecher: String::new(),
            text: String::new(),
            marken: Vec::new(),
            angebote: Vec::new(),
            args: Vec::new(),
            ereignis_pc: 0,
        };
        g.deklarierte();
        g
    }

    /// Die `<<declare>>`-Werte fuer alle Variablen, die es noch nicht gibt.
    fn deklarierte(&mut self) {
        for (n, w) in &self.prog.deklariert {
            self.vars.entry(n.to_lowercase()).or_insert_with(|| (n.clone(), w.clone()));
        }
    }

    pub fn keim(&mut self, k: u64) { self.zufall = k; }

    fn ort(&self, pc: usize) -> String {
        format!("{}:{}", self.prog.name, self.prog.zeilen.get(pc).copied().unwrap_or(0))
    }

    fn sicht(&mut self) -> Sicht<'_> {
        Sicht { vars: &self.vars, prog: &self.prog, besuche: &self.besuche, zufall: &mut self.zufall }
    }

    fn rechne(&mut self, a: &A, pc: usize) -> Result<W, String> {
        let ort = self.ort(pc);
        a.rechnen(&mut self.sicht()).map_err(|m| format!("{}: {}", ort, m))
    }

    fn satz(&mut self, t: &[Teil], pc: usize) -> Result<String, String> {
        let mut s = String::new();
        for x in t {
            match x {
                Teil::Text(z) => s.push_str(z),
                Teil::Ausdr(a) => s.push_str(&self.rechne(a, pc)?.to_string()),
            }
        }
        Ok(s)
    }

    fn betreten(&mut self, k: usize) {
        self.besuche[k] += 1;
        self.pc = self.prog.knoten[k].start;
    }

    fn knoten_nr(&self, name: &str) -> Result<usize, String> {
        self.prog.index.get(&name.to_lowercase()).copied().ok_or_else(|| format!("den Knoten {} gibt es nicht", name))
    }

    /// Beginnt bei einem Knoten; Variablen und Besuche bleiben.
    pub fn starten(&mut self, knoten: &str) -> Result<(), String> {
        let k = self.knoten_nr(knoten)?;
        self.stapel.clear();
        self.betreten(k);
        self.lage = Lage::Laeuft;
        self.leeren(Ereignis::Keins);
        Ok(())
    }

    fn leeren(&mut self, art: Ereignis) {
        self.art = art;
        self.sprecher.clear();
        self.text.clear();
        self.marken.clear();
        self.angebote.clear();
        self.args.clear();
    }

    fn ziel(&mut self, z: &Ziel, pc: usize) -> Result<usize, String> {
        match z {
            Ziel::Knoten(k) => Ok(*k),
            Ziel::Name(n) => self.knoten_nr(n).map_err(|m| format!("{}: {}", self.ort(pc), m)),
            Ziel::Ausdr(a) => match self.rechne(a, pc)? {
                W::Text(n) => self.knoten_nr(&n).map_err(|m| format!("{}: {}", self.ort(pc), m)),
                w => Err(format!("{}: ein Sprungziel ist der Name eines Knotens (STRING), nicht {}", self.ort(pc), w.art())),
            },
        }
    }

    fn schluss(&mut self) -> Ereignis {
        self.stapel.clear();
        self.lage = Lage::Ende;
        self.leeren(Ereignis::Ende);
        Ereignis::Ende
    }

    /// Bis zum naechsten Ereignis.
    pub fn naechstes(&mut self) -> Result<Ereignis, String> {
        match self.lage {
            Lage::Neu => return Err("erst STORY_START".into()),
            Lage::Wahl => return Err("die Auswahl wartet -- erst STORY_CHOOSE".into()),
            Lage::Ende => return Ok(self.schluss()),
            Lage::Laeuft => {}
        }
        let prog_befehle = self.prog.befehle.len();
        for _ in 0..MAX_SCHRITTE {
            let pc = self.pc;
            if pc >= prog_befehle { return Ok(self.schluss()); }
            // Ein Klon je Schritt waere teuer: nur, was gebraucht wird.
            match &self.prog.befehle[pc] {
                Befehl::Zeile { sprecher, text, marken, bed } => {
                    let (sprecher, text, marken, bed) = (sprecher.clone(), text.clone(), marken.clone(), bed.clone());
                    self.pc += 1;
                    if let Some(b) = bed {
                        if !self.bedingung(&b, pc)? { continue; }
                    }
                    let t = self.satz(&text, pc)?;
                    self.leeren(Ereignis::Zeile);
                    self.sprecher = sprecher;
                    self.text = t;
                    self.marken = marken;
                    self.ereignis_pc = pc;
                    return Ok(Ereignis::Zeile);
                }
                Befehl::Eigener(t) => {
                    let t = t.clone();
                    self.pc += 1;
                    let s = self.satz(&t, pc)?;
                    let args = trennen(&s);
                    if args.is_empty() { continue; }
                    self.leeren(Ereignis::Befehl);
                    self.text = s.trim().to_string();
                    self.args = args;
                    self.ereignis_pc = pc;
                    return Ok(Ereignis::Befehl);
                }
                Befehl::Setze { name, wert } => {
                    let (name, wert) = (name.clone(), wert.clone());
                    let w = self.rechne(&wert, pc)?;
                    self.setzen(&name, w).map_err(|m| format!("{}: {}", self.ort(pc), m))?;
                    self.pc += 1;
                }
                Befehl::WennNicht { bed, ziel } => {
                    let (bed, ziel) = (bed.clone(), *ziel);
                    self.pc = if self.bedingung(&bed, pc)? { pc + 1 } else { ziel };
                }
                Befehl::Gehe(z) => self.pc = *z,
                Befehl::Springe(z) => {
                    let z = z.clone();
                    let k = self.ziel(&z, pc)?;
                    self.betreten(k);
                }
                Befehl::Umweg(z) => {
                    let z = z.clone();
                    if self.stapel.len() >= MAX_TIEFE {
                        return Err(format!("{}: mehr als 100 <<detour>> ineinander", self.ort(pc)));
                    }
                    let k = self.ziel(&z, pc)?;
                    self.stapel.push(pc + 1);
                    self.betreten(k);
                }
                Befehl::Zurueck | Befehl::Knotenende => match self.stapel.pop() {
                    Some(r) => self.pc = r,
                    None => return Ok(self.schluss()),
                },
                Befehl::Halt => return Ok(self.schluss()),
                Befehl::Auswahl { antworten, ende } => {
                    let (antworten, ende) = (antworten.clone(), *ende);
                    let mut angebote = Vec::new();
                    for (nr, a) in antworten.iter().enumerate() {
                        if a.einmal && self.gewaehlt.contains(&a.schluessel) { continue; }
                        if let Some(b) = &a.bed {
                            if !self.bedingung(b, pc)? { continue; }
                        }
                        let text = self.satz(&a.text, pc)?;
                        angebote.push(Angebot { nr, text, marken: a.marken.clone() });
                    }
                    if angebote.is_empty() {
                        self.pc = ende;
                        continue;
                    }
                    self.leeren(Ereignis::Auswahl);
                    self.angebote = angebote;
                    self.ereignis_pc = pc;
                    self.lage = Lage::Wahl;
                    return Ok(Ereignis::Auswahl);
                }
            }
        }
        Err(format!("{}: mehr als 1000000 Schritte ohne Zeile, Auswahl oder Befehl -- eine Schleife aus <<jump>>?", self.ort(self.pc)))
    }

    fn bedingung(&mut self, a: &A, pc: usize) -> Result<bool, String> {
        match self.rechne(a, pc)? {
            W::Bool(b) => Ok(b),
            w => Err(format!("{}: eine Bedingung braucht BOOLEAN, nicht {}", self.ort(pc), w.art())),
        }
    }

    /// Nimmt die Antwort `i` (ab 0) der wartenden Auswahl.
    pub fn waehlen(&mut self, i: i64) -> Result<(), String> {
        if self.lage != Lage::Wahl { return Err("es wartet keine Auswahl".into()); }
        if i < 0 || i as usize >= self.angebote.len() {
            return Err(format!("Antwort {} gibt es nicht (0 bis {})", i, self.angebote.len() - 1));
        }
        let nr = self.angebote[i as usize].nr;
        let Befehl::Auswahl { antworten, .. } = &self.prog.befehle[self.ereignis_pc] else {
            unreachable!("ereignis_pc zeigt auf die Auswahl")
        };
        let a = &antworten[nr];
        if a.einmal { self.gewaehlt.insert(a.schluessel.clone()); }
        self.pc = a.ziel;
        self.lage = Lage::Laeuft;
        Ok(())
    }

    pub fn setzen(&mut self, name: &str, w: W) -> Result<(), String> {
        let klein = name.to_lowercase();
        let alt = self.vars.get(&klein);
        let w = passend(alt.map(|(_, w)| w), w, name)?;
        let anzeige = alt.map_or_else(|| name.to_string(), |(n, _)| n.clone());
        self.vars.insert(klein, (anzeige, w));
        Ok(())
    }

    pub fn lesen(&self, name: &str) -> Option<&W> { self.vars.get(&name.to_lowercase()).map(|(_, w)| w) }

    pub fn variablen(&self) -> Vec<String> { self.vars.values().map(|(n, _)| n.clone()).collect() }

    pub fn besuche_von(&self, knoten: &str) -> Result<i64, String> {
        Ok(self.besuche[self.knoten_nr(knoten)?])
    }

    /// Der Knoten des aktuellen Ereignisses ("" vor dem Start und am Ende).
    pub fn knoten_jetzt(&self) -> String {
        match self.lage {
            Lage::Neu | Lage::Ende => String::new(),
            _ => {
                let pc = if self.art == Ereignis::Keins { self.pc } else { self.ereignis_pc };
                self.prog.knoten_von(pc).map_or_else(String::new, |k| self.prog.knoten[k].name.clone())
            }
        }
    }

    /// Die Quellzeile des aktuellen Ereignisses, 0 ohne.
    pub fn zeile_jetzt(&self) -> usize {
        match self.art {
            Ereignis::Zeile | Ereignis::Auswahl | Ereignis::Befehl => self.prog.zeilen[self.ereignis_pc],
            _ => 0,
        }
    }

    /// Stelle als (Knoten, Abstand im Knoten).
    fn stelle(&self, pc: usize) -> (String, usize) {
        let k = self.prog.knoten_von(pc).unwrap_or(0);
        (self.prog.knoten[k].name.to_lowercase(), pc - self.prog.knoten[k].start)
    }

    /// Der Spielstand als Text, eine Angabe je Zeile.
    pub fn sichern(&self) -> String {
        let mut s = String::from("story\t1\n");
        for (n, w) in self.vars.values() {
            let (a, t) = match w {
                W::Bool(b) => ("b", if *b { "1".to_string() } else { "0".to_string() }),
                W::Ganz(x) => ("i", x.to_string()),
                W::Zahl(x) => ("f", format!("{:?}", x)),
                W::Text(x) => ("s", maske(x)),
            };
            s.push_str(&format!("var\t{}\t{}\t{}\n", maske(n), a, t));
        }
        for (k, n) in self.besuche.iter().enumerate() {
            if *n > 0 { s.push_str(&format!("visits\t{}\t{}\n", self.prog.knoten[k].name.to_lowercase(), n)); }
        }
        let mut g: Vec<&String> = self.gewaehlt.iter().collect();
        g.sort();
        for k in g { s.push_str(&format!("once\t{}\n", k)); }
        s.push_str(&format!("seed\t{}\n", self.zufall));
        let weiter = match (self.lage, self.art) {
            (Lage::Neu | Lage::Ende, _) => None,
            // Eine Zeile oder Auswahl kommt nach dem Laden noch einmal.
            (_, Ereignis::Zeile | Ereignis::Auswahl) => Some(self.ereignis_pc),
            _ => Some(self.pc),
        };
        if let Some(pc) = weiter {
            for &r in &self.stapel {
                let (k, a) = self.stelle(r);
                s.push_str(&format!("back\t{}\t{}\n", k, a));
            }
            let (k, a) = self.stelle(pc);
            s.push_str(&format!("at\t{}\t{}\n", k, a));
        }
        s
    }

    /// Liest einen Spielstand von `sichern`. Variablen, Besuche, gewaehlte
    /// Antworten und Stelle werden ersetzt; deklarierte Variablen, die im
    /// Stand fehlen, bekommen ihren Anfangswert.
    pub fn laden(&mut self, text: &str) -> Result<(), String> {
        let mut vars = BTreeMap::new();
        let mut besuche = vec![0; self.prog.knoten.len()];
        let mut gewaehlt = HashSet::new();
        let mut stapel = Vec::new();
        let mut stelle = None;
        let mut zufall = self.zufall;
        let mut kopf = false;
        for (k, z) in text.lines().enumerate() {
            let z = z.trim_end_matches('\r');
            if z.is_empty() { continue; }
            let f: Vec<&str> = z.split('\t').collect();
            let kaputt = || format!("Zeile {} des Spielstands ist kaputt: {}", k + 1, z);
            let pos = |k: &str, a: &str| -> Result<usize, String> {
                let n = self.knoten_nr(k).map_err(|_| format!("den Knoten {} gibt es in dieser Geschichte nicht", k))?;
                let a: usize = a.parse().map_err(|_| kaputt())?;
                let kn = &self.prog.knoten[n];
                if kn.start + a > kn.ende { return Err(format!("der Spielstand passt nicht zum Knoten {} (geaendert?)", kn.name)); }
                Ok(kn.start + a)
            };
            match f.as_slice() {
                ["story", "1"] => kopf = true,
                ["story", v] => return Err(format!("Spielstand Fassung {} kenne ich nicht", v)),
                _ if !kopf => return Err("das ist kein Spielstand von STORY_SAVE$".into()),
                ["var", n, a, t] => {
                    let n = entmaske(n);
                    let w = match *a {
                        "b" => W::Bool(*t == "1"),
                        "i" => W::Ganz(t.parse().map_err(|_| kaputt())?),
                        "f" => W::Zahl(t.parse().map_err(|_| kaputt())?),
                        "s" => W::Text(entmaske(t)),
                        _ => return Err(kaputt()),
                    };
                    vars.insert(n.to_lowercase(), (n, w));
                }
                ["visits", k, n] => {
                    let i = self.knoten_nr(k).map_err(|_| format!("den Knoten {} gibt es in dieser Geschichte nicht", k))?;
                    besuche[i] = n.parse().map_err(|_| kaputt())?;
                }
                ["once", k] => { gewaehlt.insert(k.to_string()); }
                ["seed", n] => zufall = n.parse().map_err(|_| kaputt())?,
                ["back", k, a] => stapel.push(pos(k, a)?),
                ["at", k, a] => stelle = Some(pos(k, a)?),
                _ => return Err(kaputt()),
            }
        }
        if !kopf { return Err("das ist kein Spielstand von STORY_SAVE$".into()); }
        self.vars = vars;
        self.deklarierte();
        self.besuche = besuche;
        self.gewaehlt = gewaehlt;
        self.zufall = zufall;
        self.leeren(Ereignis::Keins);
        match stelle {
            Some(pc) => { self.pc = pc; self.stapel = stapel; self.lage = Lage::Laeuft; }
            None => { self.stapel.clear(); self.lage = Lage::Neu; }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sprache::lesen;

    fn g(q: &str) -> Geschichte { Geschichte::neu(lesen(q, "t").unwrap()) }

    /// Spielt bis zum Ende; Antworten nach `wahl` der Reihe nach.
    fn spielen(g: &mut Geschichte, start: &str, wahl: &[i64]) -> Vec<String> {
        g.starten(start).unwrap();
        let mut aus = Vec::new();
        let mut w = wahl.iter();
        loop {
            match g.naechstes().unwrap() {
                Ereignis::Zeile => aus.push(if g.sprecher.is_empty() { g.text.clone() } else { format!("{}: {}", g.sprecher, g.text) }),
                Ereignis::Befehl => aus.push(format!("<{}>", g.args.join("|"))),
                Ereignis::Auswahl => {
                    aus.push(format!("[{}]", g.angebote.iter().map(|a| a.text.clone()).collect::<Vec<_>>().join("/")));
                    g.waehlen(*w.next().expect("eine Wahl zu wenig")).unwrap();
                }
                Ereignis::Ende => return aus,
                Ereignis::Keins => unreachable!(),
            }
        }
    }

    const TAVERNE: &str = "<<declare gold = 3>>
=== start
Wirt: Willkommen!
<<if visited(\"geruechte\")>>
Wirt: Noch mehr Neues?
<<endif>>
-> Ein Bier <<if gold >= 2>>
    <<set gold = gold - 2>>
    <<play \"zapfen 2.wav\" {gold}>>
    Wirt: Du hast noch {gold} Gold.
-> Neues? <<once>>
    <<jump geruechte>>
-> Tschuess
    <<stop>>
<<jump start>>
=== geruechte
Wirt: Ein Drache!
<<jump start>>
";

    #[test]
    fn eine_runde_in_der_taverne() {
        let mut t = g(TAVERNE);
        let aus = spielen(&mut t, "start", &[1, 0, 0]);
        assert_eq!(aus, vec![
            "Wirt: Willkommen!", "[Ein Bier/Neues?/Tschuess]",
            "Wirt: Ein Drache!",
            "Wirt: Willkommen!", "Wirt: Noch mehr Neues?", "[Ein Bier/Tschuess]",
            "<play|zapfen 2.wav|1>", "Wirt: Du hast noch 1 Gold.",
            "Wirt: Willkommen!", "Wirt: Noch mehr Neues?", "[Tschuess]",
        ]);
        assert_eq!(t.lesen("GOLD"), Some(&W::Ganz(1)));
        assert_eq!(t.besuche_von("start").unwrap(), 3);
        assert_eq!(t.besuche_von("Geruechte").unwrap(), 1);
        assert_eq!(t.lage, Lage::Ende);
        // Nach dem Ende bleibt es beim Ende.
        assert_eq!(t.naechstes().unwrap(), Ereignis::Ende);
    }

    #[test]
    fn abstecher_kehren_zurueck() {
        let mut t = g("=== start\na\n<<detour b>>\nd\n<<detour c>>\nf\n=== b\nb\n=== c\nc\n<<return>>\nnie\n");
        assert_eq!(spielen(&mut t, "start", &[]), vec!["a", "b", "d", "c", "f"]);
        // stop beendet auch aus einem Abstecher heraus.
        let mut t = g("=== start\n<<detour b>>\nnie\n=== b\nb\n<<stop>>\n");
        assert_eq!(spielen(&mut t, "start", &[]), vec!["b"]);
        let mut t = g("=== start\n<<detour start>>\n");
        t.starten("start").unwrap();
        assert_eq!(t.naechstes(), Err("t:2: mehr als 100 <<detour>> ineinander".into()));
    }

    #[test]
    fn auswahl_ohne_angebot_geht_weiter() {
        let mut t = g("=== start\n-> nur einmal <<once>>\n    x\n-> nie <<if false>>\n<<jump start>>\n");
        t.starten("start").unwrap();
        assert_eq!(t.naechstes().unwrap(), Ereignis::Auswahl);
        t.waehlen(0).unwrap();
        assert_eq!(t.naechstes().unwrap(), Ereignis::Zeile);
        // Danach gibt es nichts mehr anzubieten: die Schleife aus jump ohne Zeile.
        assert_eq!(t.naechstes(), Err("t:2: mehr als 1000000 Schritte ohne Zeile, Auswahl oder Befehl -- eine Schleife aus <<jump>>?".into()));
    }

    #[test]
    fn fehler_beim_lauf() {
        let mut t = g("=== start\nHallo {nirgends}\n");
        assert_eq!(t.naechstes(), Err("erst STORY_START".into()));
        t.starten("start").unwrap();
        assert_eq!(t.naechstes(), Err("t:2: die Variable nirgends gibt es nicht".into()));
        let mut t = g("<<declare n = 1>>\n=== start\n<<set n = \"viel\">>\n");
        t.starten("start").unwrap();
        assert_eq!(t.naechstes(), Err("t:3: n ist INTEGER, nicht STRING".into()));
        let mut t = g("=== start\n<<if 1>>\n<<endif>>\n");
        t.starten("start").unwrap();
        assert_eq!(t.naechstes(), Err("t:2: eine Bedingung braucht BOOLEAN, nicht INTEGER".into()));
        let mut t = g("<<declare z = 5>>\n=== start\n<<jump {z}>>\n");
        t.starten("start").unwrap();
        assert_eq!(t.naechstes(), Err("t:3: ein Sprungziel ist der Name eines Knotens (STRING), nicht INTEGER".into()));
        let mut t = g("<<declare z = \"wald\">>\n=== start\n<<jump {z}>>\n");
        t.starten("start").unwrap();
        assert_eq!(t.naechstes(), Err("t:3: den Knoten wald gibt es nicht".into()));
        let mut t = g("=== start\n-> a\n");
        assert_eq!(t.starten("Ende"), Err("den Knoten Ende gibt es nicht".into()));
        t.starten("start").unwrap();
        assert_eq!(t.waehlen(0), Err("es wartet keine Auswahl".into()));
        t.naechstes().unwrap();
        assert_eq!(t.naechstes(), Err("die Auswahl wartet -- erst STORY_CHOOSE".into()));
        assert_eq!(t.waehlen(1), Err("Antwort 1 gibt es nicht (0 bis 0)".into()));
    }

    #[test]
    fn variablen_streng() {
        let mut t = g("<<declare rate = 0.5>>\n=== start\n<<set rate = 2>>\n<<set neu = true>>\n{rate} {neu}\n");
        assert_eq!(spielen(&mut t, "start", &[]), vec!["2 TRUE"]);
        assert_eq!(t.lesen("rate"), Some(&W::Zahl(2.0)));
        assert_eq!(t.setzen("Name", W::Text("Ida".into())), Ok(()));
        assert_eq!(t.setzen("NAME", W::Ganz(1)), Err("NAME ist STRING, nicht INTEGER".into()));
        assert_eq!(t.variablen(), vec!["Name", "neu", "rate"]);
    }

    #[test]
    fn wuerfel_mit_keim() {
        let q = "=== start\n{dice(6)} {dice(6)} {dice(6)} {dice(6)}\n";
        let mut a = g(q);
        a.keim(7);
        let mut b = g(q);
        b.keim(7);
        let x = spielen(&mut a, "start", &[]);
        assert_eq!(x, spielen(&mut b, "start", &[]));
        assert!(x[0].split(' ').all(|w| (1..=6).contains(&w.parse::<i64>().unwrap())));
    }

    #[test]
    fn spielstand_hin_und_zurueck() {
        let mut t = g(TAVERNE);
        t.setzen("name", W::Text("Ida\tvon\\Berg".into())).unwrap();
        t.starten("start").unwrap();
        assert_eq!(t.naechstes().unwrap(), Ereignis::Zeile);
        assert_eq!(t.naechstes().unwrap(), Ereignis::Auswahl);
        t.waehlen(1).unwrap();
        assert_eq!(t.naechstes().unwrap(), Ereignis::Zeile);
        assert_eq!(t.text, "Ein Drache!");
        let stand = t.sichern();
        assert_eq!(stand, "story\t1\nvar\tgold\ti\t3\nvar\tname\ts\tIda\\tvon\\\\Berg\nvisits\tstart\t1\nvisits\tgeruechte\t1\nonce\tstart#1\nseed\t0\nat\tgeruechte\t0\n");
        let mut neu = g(TAVERNE);
        neu.laden(&stand).unwrap();
        assert_eq!(neu.lesen("name"), Some(&W::Text("Ida\tvon\\Berg".into())));
        // Die Zeile kommt noch einmal, dann geht es weiter wie im Original.
        assert_eq!(neu.naechstes().unwrap(), Ereignis::Zeile);
        assert_eq!(neu.text, "Ein Drache!");
        assert_eq!(neu.naechstes().unwrap(), Ereignis::Zeile);
        assert_eq!(neu.naechstes().unwrap(), Ereignis::Zeile);
        assert_eq!(neu.text, "Noch mehr Neues?");
        assert_eq!(neu.naechstes().unwrap(), Ereignis::Auswahl);
        assert_eq!(neu.angebote.len(), 2);
        // Ohne Stelle: neu starten.
        let mut ruhe = g(TAVERNE);
        ruhe.laden("story\t1\nvar\tgold\ti\t9\n").unwrap();
        assert_eq!(ruhe.lage, Lage::Neu);
        assert_eq!(ruhe.lesen("gold"), Some(&W::Ganz(9)));
        assert_eq!(ruhe.laden("hallo"), Err("das ist kein Spielstand von STORY_SAVE$".into()));
        assert_eq!(ruhe.laden("story\t2\n"), Err("Spielstand Fassung 2 kenne ich nicht".into()));
        assert_eq!(ruhe.laden("story\t1\nvisits\tsee\t1\n"), Err("den Knoten see gibt es in dieser Geschichte nicht".into()));
        assert_eq!(ruhe.laden("story\t1\nat\tstart\t999\n"), Err("der Spielstand passt nicht zum Knoten start (geaendert?)".into()));
        assert_eq!(ruhe.laden("story\t1\nvar\tx\ti\tzwei\n"), Err("Zeile 2 des Spielstands ist kaputt: var\tx\ti\tzwei".into()));
        // Ein gescheiterter Versuch laesst den Stand, wie er war.
        assert_eq!(ruhe.lesen("gold"), Some(&W::Ganz(9)));
    }

    #[test]
    fn befehle_trennen() {
        assert_eq!(trennen("play \"tuer auf.wav\"  2 \"\""), vec!["play", "tuer auf.wav", "2", ""]);
        assert!(trennen("   ").is_empty());
    }
}
