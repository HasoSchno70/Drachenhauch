//! Verhaltensbaeume lesen: `declare` vor dem ersten Baum, `tree name`
//! und darunter eingerueckt genau eine Wurzel. Jede Zeile ist ein Knoten,
//! was tiefer eingerueckt darunter steht, sind seine Kinder. Heraus kommt
//! je Baum eine flache Liste der Knoten in Vorordnung (Wurzel = 0), in
//! der jedes `run` eine eigene Kopie des gerufenen Baums traegt.

use std::collections::HashMap;

use crate::ausdruck::{ist_name, uebersetzen, Umwelt, A, W};

/// Hoechstens so viele Knoten hat ein Baum mit allen `run`.
pub const MAX_KNOTEN: usize = 100_000;

/// Ein Stueck Text: woertlich oder `{ausdruck}`.
#[derive(Clone, Debug, PartialEq)]
pub enum Teil {
    Text(String),
    Ausdr(A),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Art {
    /// `sequence`
    Folge,
    /// `select`
    Wahl,
    /// `random`
    Zufall,
    /// `invert`
    Umkehr,
    /// `always`
    Immer,
    /// `repeat [n]`
    Wiederhole(Option<A>),
    /// `retry [n]`
    Erneut(Option<A>),
    /// `cooldown s`
    Abkuehlen(A),
    /// `timeout s`
    Frist(A),
    /// `run baum` (Name klein); das eine Kind ist die Kopie des Baums.
    Lauf(String),
    /// `check ausdruck`: ein Waechter -- eine `sequence`, die weiterlaeuft,
    /// fragt ihn jeden Tick neu.
    Pruefe(A),
    /// `require ausdruck`: gilt nur beim Erreichen, kein Waechter.
    Fordere(A),
    /// `do name args`
    Tue { name: String, args: Vec<Teil> },
    /// `wait s`
    Warte(A),
    /// `set name = ausdruck`
    Setze { name: String, wert: A },
    /// `succeed`
    Erfolg,
    /// `fail`
    Fehlschlag,
}

impl Art {
    /// Wie viele Kinder: (mindestens, hoechstens).
    fn kinder(&self) -> (usize, usize) {
        match self {
            Art::Folge | Art::Wahl | Art::Zufall => (1, usize::MAX),
            Art::Umkehr | Art::Immer | Art::Wiederhole(_) | Art::Erneut(_) | Art::Abkuehlen(_) | Art::Frist(_) => (1, 1),
            _ => (0, 0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Knoten {
    pub art: Art,
    pub kinder: Vec<usize>,
    /// Quellzeile (ab 1).
    pub zeile: usize,
    /// Die Zeile, wie sie steht (ohne Einzug) -- zum Anzeigen.
    pub text: String,
    /// 0 = Wurzel.
    pub tiefe: usize,
}

#[derive(Clone, Debug)]
pub struct Baum {
    /// Wie geschrieben.
    pub name: String,
    /// Vorordnung, die Wurzel ist 0.
    pub knoten: Vec<Knoten>,
}

/// Gelesene Baeume.
#[derive(Clone, Debug)]
pub struct Programm {
    /// Datei oder Name fuer Fehlerorte.
    pub name: String,
    pub baeume: Vec<Baum>,
    /// Baumname klein -> Nummer.
    pub index: HashMap<String, usize>,
    /// `declare` der Reihe nach: (Name wie geschrieben, Wert).
    pub deklariert: Vec<(String, W)>,
}

/// Ein Lesefehler: (Zeile, Satz).
type Fehl = (usize, String);

/// Eine vorsortierte Zeile.
#[derive(Debug)]
struct Z {
    nr: usize,
    einzug: usize,
    /// Das erste Wort, klein.
    wort: String,
    /// Was nach dem ersten Wort steht.
    rest: String,
    /// Die ganze Zeile ohne Einzug.
    inhalt: String,
}

/// Ein Knoten vor dem Ausbreiten der `run`.
#[derive(Debug)]
struct Roh {
    art: Art,
    kinder: Vec<Roh>,
    zeile: usize,
    text: String,
}

fn einzug(s: &str) -> usize {
    let mut n = 0;
    for c in s.chars() {
        match c {
            ' ' => n += 1,
            '\t' => n += 4,
            _ => break,
        }
    }
    n
}

fn vorsortieren(quelle: &str) -> Vec<Z> {
    let mut aus = Vec::new();
    for (k, roh) in quelle.trim_start_matches('\u{feff}').lines().enumerate() {
        let roh = roh.trim_end_matches('\r');
        let inhalt = roh.trim();
        if inhalt.is_empty() || inhalt.starts_with("//") { continue; }
        let (wort, rest) = match inhalt.find(char::is_whitespace) {
            Some(p) => (&inhalt[..p], inhalt[p..].trim()),
            None => (inhalt, ""),
        };
        aus.push(Z { nr: k + 1, einzug: einzug(roh), wort: wort.to_lowercase(), rest: rest.to_string(), inhalt: inhalt.to_string() });
    }
    aus
}

/// Text mit `{ausdruck}` und `\`-Masken in Teile.
fn satz(s: &str) -> Result<Vec<Teil>, String> {
    let z: Vec<char> = s.chars().collect();
    let mut aus = Vec::new();
    let mut t = String::new();
    let mut i = 0;
    while i < z.len() {
        match z[i] {
            '\\' if i + 1 < z.len() => { t.push(z[i + 1]); i += 2; }
            '{' => {
                // Bis zur schliessenden Klammer, Texte in "..." uebersprungen.
                let mut j = i + 1;
                let mut im_text = false;
                while j < z.len() && (im_text || z[j] != '}') {
                    if z[j] == '"' { im_text = !im_text; }
                    if z[j] == '\\' { j += 1; }
                    j += 1;
                }
                if j >= z.len() { return Err("{ ohne }".into()); }
                let innen: String = z[i + 1..j].iter().collect();
                if !t.is_empty() { aus.push(Teil::Text(std::mem::take(&mut t))); }
                aus.push(Teil::Ausdr(uebersetzen(&innen)?));
                i = j + 1;
            }
            '}' => return Err("} ohne {".into()),
            c => { t.push(c); i += 1; }
        }
    }
    if !t.is_empty() { aus.push(Teil::Text(t)); }
    Ok(aus)
}

/// `name = ausdruck`
fn zuweisung(rest: &str, wort: &str) -> Result<(String, A), String> {
    let Some(p) = rest.find('=') else {
        return Err(format!("{} name = wert -- es fehlt =", wort));
    };
    let name = rest[..p].trim();
    if !ist_name(name) {
        return Err(format!("{}: '{}' ist kein Name", wort, name));
    }
    let wert = rest[p + 1..].trim_start_matches('=');
    Ok((name.to_string(), uebersetzen(wert)?))
}

const WOERTER: &str = "sequence, select, random, invert, always, repeat, retry, cooldown, timeout, check, require, do, wait, set, succeed, fail und run";

/// Die Art eines Knotens aus seiner Zeile.
fn art(z: &Z) -> Result<Art, String> {
    let w = z.wort.as_str();
    let leer = |a: Art| if z.rest.is_empty() { Ok(a) } else { Err(format!("{} nimmt nichts dazu", w)) };
    let zahl = || if z.rest.is_empty() { Ok(None) } else { uebersetzen(&z.rest).map(Some) };
    match w {
        "sequence" => leer(Art::Folge),
        "select" => leer(Art::Wahl),
        "random" => leer(Art::Zufall),
        "invert" => leer(Art::Umkehr),
        "always" => leer(Art::Immer),
        "succeed" => leer(Art::Erfolg),
        "fail" => leer(Art::Fehlschlag),
        "repeat" => Ok(Art::Wiederhole(zahl()?)),
        "retry" => Ok(Art::Erneut(zahl()?)),
        "cooldown" => Ok(Art::Abkuehlen(uebersetzen(&z.rest)?)),
        "timeout" => Ok(Art::Frist(uebersetzen(&z.rest)?)),
        "wait" => Ok(Art::Warte(uebersetzen(&z.rest)?)),
        "check" => Ok(Art::Pruefe(uebersetzen(&z.rest)?)),
        "require" => Ok(Art::Fordere(uebersetzen(&z.rest)?)),
        "do" => {
            let (name, args) = match z.rest.find(char::is_whitespace) {
                Some(p) => (&z.rest[..p], z.rest[p..].trim()),
                None => (z.rest.as_str(), ""),
            };
            if !ist_name(name) {
                return Err(format!("do braucht den Namen einer Aktion, nicht '{}'", name));
            }
            Ok(Art::Tue { name: name.to_string(), args: satz(args)? })
        }
        "set" => {
            let (name, wert) = zuweisung(&z.rest, "set")?;
            Ok(Art::Setze { name, wert })
        }
        "run" => {
            if !ist_name(&z.rest) {
                return Err(format!("run braucht den Namen eines Baums, nicht '{}'", z.rest));
            }
            Ok(Art::Lauf(z.rest.to_lowercase()))
        }
        "declare" => Err("declare steht vor dem ersten Baum".into()),
        _ => Err(format!("'{}' kenne ich nicht -- es gibt {}", z.wort, WOERTER)),
    }
}

/// Ein Knoten ab Zeile `*i` samt allem, was darunter eingerueckt steht.
fn knoten(z: &[Z], i: &mut usize) -> Result<Roh, Fehl> {
    let k = &z[*i];
    let a = art(k).map_err(|m| (k.nr, m))?;
    *i += 1;
    let mut kinder = Vec::new();
    let mut spalte = None;
    while let Some(n) = z.get(*i) {
        if n.wort == "tree" || n.einzug <= k.einzug { break; }
        let s = *spalte.get_or_insert(n.einzug);
        if n.einzug != s {
            return Err((n.nr, "diese Zeile ist anders eingerueckt als die Knoten ueber ihr".into()));
        }
        kinder.push(knoten(z, i)?);
    }
    let (min, max) = a.kinder();
    if kinder.len() < min {
        return Err((k.nr, format!("{} braucht einen Knoten darunter (eingerueckt)", k.wort)));
    }
    if kinder.len() > max {
        return Err((k.nr, if max == 0 {
            format!("unter {} steht nichts eingerueckt -- Kinder haben nur sequence, select, random und Dekoratoren", k.wort)
        } else {
            format!("{} braucht genau einen Knoten darunter, nicht {}", k.wort, kinder.len())
        }));
    }
    Ok(Roh { art: a, kinder, zeile: k.nr, text: k.inhalt.clone() })
}

/// Fuer `declare`: rechnet mit den schon deklarierten Werten.
struct Anfang<'a>(&'a [(String, W)]);

impl Umwelt for Anfang<'_> {
    fn variable(&self, n: &str) -> Option<W> {
        self.0.iter().find(|(k, _)| k.to_lowercase() == n).map(|(_, w)| w.clone())
    }
    fn wuerfel(&mut self, _: i64) -> i64 { 1 }
}

struct Ausbreiter<'a> {
    roh: &'a [(String, Roh)],
    index: &'a HashMap<String, usize>,
    /// Die Baeume, in denen wir gerade stehen (gegen `run` im Kreis).
    stapel: Vec<usize>,
    aus: Vec<Knoten>,
}

impl Ausbreiter<'_> {
    fn knoten(&mut self, r: &Roh, tiefe: usize) -> Result<usize, Fehl> {
        let id = self.aus.len();
        if id >= MAX_KNOTEN {
            let b = self.stapel[0];
            return Err((r.zeile, format!("der Baum {} wird mit run zu gross (mehr als {} Knoten)", self.roh[b].0, MAX_KNOTEN)));
        }
        self.aus.push(Knoten { art: r.art.clone(), kinder: Vec::new(), zeile: r.zeile, text: r.text.clone(), tiefe });
        let mut kinder = Vec::new();
        if let Art::Lauf(n) = &r.art {
            let b = *self.index.get(n).ok_or_else(|| (r.zeile, format!("den Baum {} gibt es nicht", n)))?;
            if self.stapel.contains(&b) {
                return Err((r.zeile, format!("der Baum {} enthaelt sich ueber run selbst", self.roh[b].0)));
            }
            self.stapel.push(b);
            let roh = self.roh;
            kinder.push(self.knoten(&roh[b].1, tiefe + 1)?);
            self.stapel.pop();
        } else {
            for k in &r.kinder {
                kinder.push(self.knoten(k, tiefe + 1)?);
            }
        }
        self.aus[id].kinder = kinder;
        Ok(id)
    }
}

/// Liest eine ganze Datei; ein Fehler ist `name:zeile: Satz`.
pub fn lesen(quelle: &str, name: &str) -> Result<Programm, String> {
    lesen_roh(quelle, name).map_err(|(nr, m)| format!("{}:{}: {}", name, nr, m))
}

fn lesen_roh(quelle: &str, name: &str) -> Result<Programm, Fehl> {
    let z = vorsortieren(quelle);
    let mut deklariert: Vec<(String, W)> = Vec::new();
    let mut i = 0;
    while let Some(l) = z.get(i) {
        match l.wort.as_str() {
            "tree" => break,
            "declare" => {
                let (n, a) = zuweisung(&l.rest, "declare").map_err(|m| (l.nr, m))?;
                if deklariert.iter().any(|(k, _)| k.to_lowercase() == n.to_lowercase()) {
                    return Err((l.nr, format!("die Variable {} ist schon deklariert", n)));
                }
                let w = a.rechnen(&mut Anfang(&deklariert)).map_err(|m| (l.nr, m))?;
                deklariert.push((n, w));
            }
            _ => return Err((l.nr, "vor dem ersten Baum (tree name) steht nur declare ...".into())),
        }
        i += 1;
    }
    let mut roh: Vec<(String, Roh)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut kopf_zeile: Vec<usize> = Vec::new();
    while let Some(k) = z.get(i) {
        // Hier steht immer ein `tree`: alles andere endet als Fehler.
        let bname = k.rest.as_str();
        if !ist_name(bname) {
            return Err((k.nr, format!("tree braucht einen Namen aus Buchstaben, Ziffern und _: '{}'", bname)));
        }
        let klein = bname.to_lowercase();
        if let Some(&alt) = index.get(&klein) {
            return Err((k.nr, format!("den Baum {} gibt es schon (Zeile {})", bname, kopf_zeile[alt])));
        }
        i += 1;
        match z.get(i) {
            Some(n) if n.wort != "tree" && n.einzug > k.einzug => {}
            _ => return Err((k.nr, format!("der Baum {} hat keinen Knoten (eingerueckt darunter)", bname))),
        }
        let wurzel = knoten(&z, &mut i)?;
        if let Some(n) = z.get(i) {
            if n.wort != "tree" {
                return Err((n.nr, if n.einzug > k.einzug {
                    "ein Baum hat genau eine Wurzel -- mehrere Knoten? sequence oder select darueber".to_string()
                } else {
                    "diese Zeile gehoert zu keinem Baum -- eingerueckt unter tree name?".to_string()
                }));
            }
        }
        index.insert(klein, roh.len());
        roh.push((bname.to_string(), wurzel));
        kopf_zeile.push(k.nr);
    }
    if roh.is_empty() {
        return Err((z.last().map_or(1, |l| l.nr), "die Datei hat keinen Baum (tree name)".into()));
    }
    let mut baeume = Vec::new();
    for (b, (bname, r)) in roh.iter().enumerate() {
        let mut a = Ausbreiter { roh: &roh, index: &index, stapel: vec![b], aus: Vec::new() };
        a.knoten(r, 0)?;
        baeume.push(Baum { name: bname.clone(), knoten: a.aus });
    }
    Ok(Programm { name: name.to_string(), baeume, index, deklariert })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fehler(q: &str) -> String { lesen(q, "t").unwrap_err() }

    #[test]
    fn baum_mit_einzug() {
        let q = "// Wache\ndeclare punkt = 0\ndeclare weit = punkt + 2.5\n\ntree Wache\n    select\n        sequence\n            check sieht\n            do schlagen \"fest zu\" {punkt}\n        repeat 3\n            wait 1\ntree x\n\tsucceed\n";
        let p = lesen(q, "t").unwrap();
        assert_eq!(p.deklariert, vec![("punkt".to_string(), W::Ganz(0)), ("weit".to_string(), W::Zahl(2.5))]);
        assert_eq!(p.baeume.len(), 2);
        let b = &p.baeume[0];
        assert_eq!(b.name, "Wache");
        let texte: Vec<&str> = b.knoten.iter().map(|k| k.text.as_str()).collect();
        assert_eq!(texte, ["select", "sequence", "check sieht", "do schlagen \"fest zu\" {punkt}", "repeat 3", "wait 1"]);
        let tiefen: Vec<usize> = b.knoten.iter().map(|k| k.tiefe).collect();
        assert_eq!(tiefen, [0, 1, 2, 2, 1, 2]);
        assert_eq!(b.knoten[0].kinder, [1, 4]);
        assert_eq!(b.knoten[1].kinder, [2, 3]);
        assert_eq!(b.knoten[4].kinder, [5]);
        assert_eq!(b.knoten[3].zeile, 9);
        let Art::Tue { name, args } = &b.knoten[3].art else { panic!() };
        assert_eq!(name, "schlagen");
        assert_eq!(args.len(), 2);
        assert_eq!(p.index.get("wache"), Some(&0));
        assert_eq!(p.baeume[1].knoten[0].art, Art::Erfolg);
    }

    #[test]
    fn run_kopiert() {
        let q = "tree a\n  sequence\n    run b\n    run B\ntree b\n  invert\n    fail\n";
        let p = lesen(q, "t").unwrap();
        let a = &p.baeume[0];
        let texte: Vec<&str> = a.knoten.iter().map(|k| k.text.as_str()).collect();
        assert_eq!(texte, ["sequence", "run b", "invert", "fail", "run B", "invert", "fail"]);
        assert_eq!(a.knoten[1].kinder, [2]);
        assert_eq!(a.knoten[4].kinder, [5]);
        assert_eq!(a.knoten[6].tiefe, 3);
    }

    #[test]
    fn lesefehler_mit_zeile() {
        assert_eq!(fehler("hallo\ntree a\n  succeed\n"), "t:1: vor dem ersten Baum (tree name) steht nur declare ...");
        assert_eq!(fehler("// nur\n"), "t:1: die Datei hat keinen Baum (tree name)");
        assert_eq!(fehler("tree a b\n  succeed\n"), "t:1: tree braucht einen Namen aus Buchstaben, Ziffern und _: 'a b'");
        assert_eq!(fehler("tree a\n  succeed\ntree A\n  fail\n"), "t:3: den Baum A gibt es schon (Zeile 1)");
        assert_eq!(fehler("tree a\ntree b\n  fail\n"), "t:1: der Baum a hat keinen Knoten (eingerueckt darunter)");
        assert_eq!(fehler("tree a\n  succeed\n  fail\n"), "t:3: ein Baum hat genau eine Wurzel -- mehrere Knoten? sequence oder select darueber");
        assert_eq!(fehler("tree a\n  succeed\nfail\n"), "t:3: diese Zeile gehoert zu keinem Baum -- eingerueckt unter tree name?");
        assert_eq!(fehler("tree a\n  sequence\n      succeed\n    fail\n"), "t:4: diese Zeile ist anders eingerueckt als die Knoten ueber ihr");
        assert_eq!(fehler("tree a\n  sequence\n"), "t:2: sequence braucht einen Knoten darunter (eingerueckt)");
        assert_eq!(fehler("tree a\n  invert\n    fail\n    fail\n"), "t:2: invert braucht genau einen Knoten darunter, nicht 2");
        assert_eq!(fehler("tree a\n  check x\n    fail\n"), "t:2: unter check steht nichts eingerueckt -- Kinder haben nur sequence, select, random und Dekoratoren");
        assert_eq!(fehler("tree a\n  sequenz\n"), format!("t:2: 'sequenz' kenne ich nicht -- es gibt {}", WOERTER));
        assert_eq!(fehler("tree a\n  select jetzt\n    fail\n"), "t:2: select nimmt nichts dazu");
        assert_eq!(fehler("tree a\n  check\n"), "t:2: hier fehlt ein Ausdruck");
        assert_eq!(fehler("tree a\n  do 2x\n"), "t:2: do braucht den Namen einer Aktion, nicht '2x'");
        assert_eq!(fehler("tree a\n  do gehen {x\n"), "t:2: { ohne }");
        assert_eq!(fehler("tree a\n  set x 3\n"), "t:2: set name = wert -- es fehlt =");
        assert_eq!(fehler("tree a\n  run c\n"), "t:2: den Baum c gibt es nicht");
        assert_eq!(fehler("tree a\n  run b\ntree b\n  run a\n"), "t:4: der Baum a enthaelt sich ueber run selbst");
        assert_eq!(fehler("tree a\n  declare x = 1\n"), "t:2: declare steht vor dem ersten Baum");
        assert_eq!(fehler("declare x = 1\ndeclare X = 2\ntree a\n  fail\n"), "t:2: die Variable X ist schon deklariert");
        assert_eq!(fehler("declare x = y\ntree a\n  fail\n"), "t:1: die Variable y gibt es nicht");
    }

    #[test]
    fn run_zu_gross() {
        // Jeder Baum ruft den naechsten zweimal: 2^20 Knoten.
        let mut q = String::new();
        for n in 0..20 {
            q.push_str(&format!("tree b{}\n  sequence\n    run b{}\n    run b{}\n", n, n + 1, n + 1));
        }
        q.push_str("tree b20\n  succeed\n");
        assert!(fehler(&q).contains("der Baum b0 wird mit run zu gross (mehr als 100000 Knoten)"), "{}", fehler(&q));
    }
}
