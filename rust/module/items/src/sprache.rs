//! Gegenstaende lesen: Koepfe ohne Einzug (`item`, `bag`, `loot`,
//! `recipe`), darunter eingerueckt ihre Zeilen. Zwei Durchgaenge: erst
//! alle Namen, dann die Zeilen -- so darf eine Tafel einen Gegenstand
//! nennen, der weiter unten steht.

use std::collections::HashMap;

/// Hoechstens so viele Stueck in einem Stapel und so viele auf einmal.
pub const MAX_STAPEL: i64 = 1_000_000;
/// Hoechstens so viele Plaetze hat ein Behaelter.
pub const MAX_PLAETZE: usize = 10_000;
/// Gewicht je Stueck in Tausendsteln: 100 000.
pub const MAX_GEWICHT: i64 = 100_000_000;
/// Grenze eines Behaelters in Tausendsteln.
pub const MAX_LAST: i64 = 1_000_000_000_000_000;
const MAX_ZUEGE: i64 = 10_000;

#[derive(Clone, Debug, PartialEq)]
pub enum W {
    Bool(bool),
    Ganz(i64),
    Zahl(f64),
    Text(String),
}

impl W {
    pub fn typ(&self) -> &'static str {
        match self {
            W::Bool(_) => "BOOLEAN",
            W::Ganz(_) => "INTEGER",
            W::Zahl(_) => "FLOAT",
            W::Text(_) => "STRING",
        }
    }

    fn zahl(&self) -> Option<f64> {
        match self {
            W::Ganz(n) => Some(*n as f64),
            W::Zahl(x) => Some(*x),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op { Gleich, Ungleich, Kleiner, KleinerGleich, Groesser, GroesserGleich }

/// `need staerke >= 4`
#[derive(Clone, Debug, PartialEq)]
pub struct Bedingung {
    /// Wie geschrieben.
    pub name: String,
    pub op: Op,
    pub wert: W,
}

impl Bedingung {
    /// `staerke >= 4`
    pub fn zeigen(&self) -> String {
        let op = match self.op {
            Op::Gleich => "=",
            Op::Ungleich => "<>",
            Op::Kleiner => "<",
            Op::KleinerGleich => "<=",
            Op::Groesser => ">",
            Op::GroesserGleich => ">=",
        };
        let w = match &self.wert {
            W::Bool(b) => b.to_string(),
            W::Ganz(n) => n.to_string(),
            W::Zahl(x) => x.to_string(),
            W::Text(t) => format!("\"{}\"", t),
        };
        format!("{} {} {}", self.name, op, w)
    }

    /// Gilt sie fuer diesen Wert? `None` = die Typen passen nicht.
    pub fn gilt(&self, w: &W) -> Option<bool> {
        if let (Some(a), Some(b)) = (w.zahl(), self.wert.zahl()) {
            return Some(match self.op {
                Op::Gleich => a == b,
                Op::Ungleich => a != b,
                Op::Kleiner => a < b,
                Op::KleinerGleich => a <= b,
                Op::Groesser => a > b,
                Op::GroesserGleich => a >= b,
            });
        }
        let gleich = match (w, &self.wert) {
            (W::Bool(a), W::Bool(b)) => a == b,
            (W::Text(a), W::Text(b)) => a == b,
            _ => return None,
        };
        Some(if self.op == Op::Ungleich { !gleich } else { gleich })
    }
}

#[derive(Clone, Debug)]
pub struct Gegenstand {
    pub name: String,
    pub titel: String,
    pub stapel: i64,
    /// In Tausendsteln.
    pub gewicht: i64,
    pub wert: i64,
    /// Wie geschrieben, ohne `#`.
    pub marken: Vec<String>,
    /// Freie Eigenschaften der Reihe nach.
    pub werte: Vec<(String, W)>,
    pub braucht: Vec<Bedingung>,
    /// Namen von Plaetzen, klein.
    pub sperrt: Vec<String>,
}

impl Gegenstand {
    pub fn hat_marke(&self, m: &str) -> bool { hat_marke(&self.marken, m) }
}

/// `m` mit oder ohne `#`, ohne Gross/klein.
pub fn hat_marke(marken: &[String], m: &str) -> bool {
    let m = m.trim_start_matches('#').to_lowercase();
    marken.iter().any(|x| x.to_lowercase() == m)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Platz {
    /// "" = ein Platz ohne Namen (Lager).
    pub name: String,
    /// Wie geschrieben; leer = alles.
    pub marken: Vec<String>,
}

/// Ein `bag` der Datei.
#[derive(Clone, Debug)]
pub struct Vorlage {
    pub name: String,
    pub titel: String,
    /// `None` = grenzenlos.
    pub plaetze: Option<Vec<Platz>>,
    /// In Tausendsteln, 0 = ohne Grenze.
    pub max_gewicht: i64,
    pub werte: Vec<(String, W)>,
    /// `holds`: (Zeile, Gegenstand, Menge).
    pub inhalt: Vec<(usize, usize, i64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Zug {
    Nichts,
    Ding { was: usize, von: i64, bis: i64 },
    Tafel(usize),
}

#[derive(Clone, Debug)]
pub struct Tafel {
    pub name: String,
    pub zuege: (i64, i64),
    pub immer: Vec<Zug>,
    pub zeilen: Vec<(i64, Zug)>,
}

#[derive(Clone, Debug)]
pub struct Rezept {
    pub name: String,
    pub titel: String,
    pub marken: Vec<String>,
    pub braucht: Vec<(usize, i64)>,
    pub behaelt: Vec<(usize, i64)>,
    pub macht: Vec<(usize, i64)>,
}

pub type Index = HashMap<String, usize>;

#[derive(Clone, Debug, Default)]
pub struct Katalog {
    /// Datei oder Name fuer Fehlerorte.
    pub name: String,
    pub dinge: Vec<Gegenstand>,
    pub vorlagen: Vec<Vorlage>,
    pub tafeln: Vec<Tafel>,
    pub rezepte: Vec<Rezept>,
    pub ding: Index,
    pub vorlage: Index,
    pub tafel: Index,
    pub rezept: Index,
}

/// Ein Lesefehler: (Zeile, Satz).
type Fehl = (usize, String);

// ------------------------------------------------------------- Zeichen

#[derive(Clone, Debug, PartialEq)]
enum T {
    Name(String),
    /// Wie geschrieben, ohne Vorzeichen.
    Zahl(String),
    Text(String),
    Marke(String),
    Z(&'static str),
}

impl T {
    fn zeigen(&self) -> String {
        match self {
            T::Name(s) | T::Zahl(s) => s.clone(),
            T::Text(s) => format!("\"{}\"", s),
            T::Marke(s) => format!("#{}", s),
            T::Z(s) => s.to_string(),
        }
    }
}

pub fn ist_name(s: &str) -> bool {
    let mut z = s.chars();
    z.next().is_some_and(|c| c.is_alphabetic() || c == '_') && z.all(|c| c.is_alphanumeric() || c == '_')
}

fn teilen(z: &str) -> Result<Vec<T>, String> {
    let c: Vec<char> = z.chars().collect();
    let wort = |mut i: usize| { while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') { i += 1; } i };
    let mut aus = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let x = c[i];
        if x.is_whitespace() { i += 1; continue; }
        if x == '/' && c.get(i + 1) == Some(&'/') { break; }
        if x == '"' {
            let mut t = String::new();
            i += 1;
            loop {
                match c.get(i) {
                    None => return Err("ein Text in \"...\" endet nicht".into()),
                    Some('"') => break,
                    Some('\\') if matches!(c.get(i + 1), Some('"') | Some('\\')) => { t.push(c[i + 1]); i += 2; }
                    Some(&d) => { t.push(d); i += 1; }
                }
            }
            i += 1;
            aus.push(T::Text(t));
        } else if x == '#' {
            let e = wort(i + 1);
            if e == i + 1 { return Err("nach # fehlt der Name der Marke".into()); }
            aus.push(T::Marke(c[i + 1..e].iter().collect()));
            i = e;
        } else if x.is_ascii_digit() {
            let mut e = i;
            while e < c.len() && c[e].is_ascii_digit() { e += 1; }
            if e + 1 < c.len() && c[e] == '.' && c[e + 1].is_ascii_digit() {
                e += 1;
                while e < c.len() && c[e].is_ascii_digit() { e += 1; }
            }
            let z = wort(e);
            if z > e { return Err(format!("'{}' ist weder Zahl noch Name", c[i..z].iter().collect::<String>())); }
            aus.push(T::Zahl(c[i..e].iter().collect()));
            i = e;
        } else if x.is_alphabetic() || x == '_' {
            let e = wort(i);
            aus.push(T::Name(c[i..e].iter().collect()));
            i = e;
        } else {
            let zwei: String = c[i..(i + 2).min(c.len())].iter().collect();
            let z = ["==", "<>", "!=", "<=", ">=", "=", "<", ">", "-", ":"]
                .into_iter()
                .find(|z| zwei.starts_with(z))
                .ok_or_else(|| format!("unerwartetes Zeichen '{}'", x))?;
            aus.push(T::Z(z));
            i += z.len();
        }
    }
    Ok(aus)
}

/// Eine Zeile beim Lesen.
struct Z {
    nr: usize,
    t: Vec<T>,
    i: usize,
}

impl Z {
    fn fehl<X>(&self, m: impl Into<String>) -> Result<X, Fehl> { Err((self.nr, m.into())) }
    fn da(&self) -> Option<&T> { self.t.get(self.i) }
    fn rest(&self) -> String { self.t[self.i.min(self.t.len())..].iter().map(T::zeigen).collect::<Vec<_>>().join(" ") }

    fn zeichen(&mut self, z: &str) -> bool {
        let ja = matches!(self.da(), Some(T::Z(x)) if *x == z);
        if ja { self.i += 1; }
        ja
    }

    fn name(&mut self, was: &str) -> Result<String, Fehl> {
        match self.da() {
            Some(T::Name(n)) => { let n = n.clone(); self.i += 1; Ok(n) }
            Some(t) => { let t = t.zeigen(); self.fehl(format!("{}: hier steht '{}' statt eines Namens", was, t)) }
            None => self.fehl(format!("{}: es fehlt ein Name", was)),
        }
    }

    fn ende(&self) -> Result<(), Fehl> {
        if self.i < self.t.len() { return self.fehl(format!("am Ende steht noch '{}'", self.rest())); }
        Ok(())
    }

    fn roh_zahl(&mut self, was: &str) -> Result<String, Fehl> {
        match self.da() {
            Some(T::Zahl(n)) => { let n = n.clone(); self.i += 1; Ok(n) }
            Some(t) => { let t = t.zeigen(); self.fehl(format!("{}: hier steht '{}' statt einer Zahl", was, t)) }
            None => self.fehl(format!("{}: es fehlt eine Zahl", was)),
        }
    }

    fn ganz(&mut self, was: &str, von: i64, bis: i64) -> Result<i64, Fehl> {
        let t = self.roh_zahl(was)?;
        match t.parse::<i64>() {
            Ok(n) if n >= von && n <= bis => Ok(n),
            _ => self.fehl(format!("{} braucht eine ganze Zahl von {} bis {}, nicht {}", was, von, bis, t)),
        }
    }

    /// `3` oder `2-6`.
    fn spanne(&mut self, was: &str, von: i64, bis: i64) -> Result<(i64, i64), Fehl> {
        let a = self.ganz(was, von, bis)?;
        if !self.zeichen("-") { return Ok((a, a)); }
        let b = self.ganz(was, von, bis)?;
        if b < a { return self.fehl(format!("{}-{} laeuft rueckwaerts", a, b)); }
        Ok((a, b))
    }

    /// In Tausendsteln, auf den Punkt genau.
    fn gewicht(&mut self, max: i64) -> Result<i64, Fehl> {
        let t = self.roh_zahl("weight")?;
        let (g, n) = t.split_once('.').unwrap_or((&t, ""));
        let n = n.trim_end_matches('0');
        if n.len() > 3 { return self.fehl(format!("weight nimmt hoechstens drei Nachkommastellen, nicht {}", t)); }
        let tausend = g.parse::<i64>().ok().and_then(|g| g.checked_mul(1000)).and_then(|g| g.checked_add(format!("{:0<3}", n).parse::<i64>().unwrap_or(0)));
        match tausend {
            Some(x) if x <= max => Ok(x),
            _ => self.fehl(format!("weight {} ist zu gross", t)),
        }
    }

    fn wert(&mut self) -> Result<W, Fehl> {
        let minus = self.zeichen("-");
        let w = match self.da() {
            Some(T::Zahl(z)) => {
                let z = if minus { format!("-{}", z) } else { z.clone() };
                if z.contains('.') { z.parse().ok().map(W::Zahl) } else { z.parse().ok().map(W::Ganz) }
            }
            Some(T::Text(t)) if !minus => Some(W::Text(t.clone())),
            Some(T::Name(n)) if !minus && n.eq_ignore_ascii_case("true") => Some(W::Bool(true)),
            Some(T::Name(n)) if !minus && n.eq_ignore_ascii_case("false") => Some(W::Bool(false)),
            _ => None,
        };
        match w {
            Some(w) => { self.i += 1; Ok(w) }
            None => { let r = self.rest(); self.fehl(format!("ein Wert ist eine Zahl, \"Text\", true oder false, nicht '{}'", r)) }
        }
    }

    /// Alle Marken ab hier.
    fn marken(&mut self) -> Vec<String> {
        let mut aus = Vec::new();
        while let Some(T::Marke(m)) = self.da() { aus.push(m.clone()); self.i += 1; }
        aus
    }

    /// `[menge] name`
    fn menge_und_ding(&mut self, was: &str, k: &Katalog) -> Result<(usize, i64), Fehl> {
        let n = if matches!(self.da(), Some(T::Zahl(_))) { self.ganz(was, 1, MAX_STAPEL)? } else { 1 };
        let d = self.ding(was, k)?;
        Ok((d, n))
    }

    fn ding(&mut self, was: &str, k: &Katalog) -> Result<usize, Fehl> {
        let n = self.name(was)?;
        match k.ding.get(&n.to_lowercase()) {
            Some(&i) => Ok(i),
            None => self.fehl(format!("den Gegenstand {} gibt es nicht", n)),
        }
    }
}

// --------------------------------------------------------------- Lesen

struct Abschnitt {
    art: String,
    kopf: Z,
    zeilen: Vec<Z>,
    name: String,
    titel: String,
}

/// Liest eine Quelle; Fehler tragen `name:zeile:` vorn.
pub fn lesen(quelle: &str, name: &str) -> Result<Katalog, String> {
    lesen_roh(quelle, name).map_err(|(z, m)| if z == 0 { format!("{}: {}", name, m) } else { format!("{}:{}: {}", name, z, m) })
}

fn lesen_roh(quelle: &str, name: &str) -> Result<Katalog, Fehl> {
    let mut k = Katalog { name: name.to_string(), ..Default::default() };
    let teile = abschnitte(quelle)?;
    let mut zeile: HashMap<(String, String), usize> = HashMap::new();
    for a in &teile {
        let klein = a.name.to_lowercase();
        if let Some(z) = zeile.insert((a.art.clone(), klein.clone()), a.kopf.nr) {
            return Err((a.kopf.nr, format!("{} {} gibt es schon (Zeile {})", a.art, a.name, z)));
        }
        let ix = match a.art.as_str() {
            "item" => &mut k.ding,
            "bag" => &mut k.vorlage,
            "loot" => &mut k.tafel,
            _ => &mut k.rezept,
        };
        let n = ix.len();
        ix.insert(klein, n);
    }
    if k.ding.is_empty() { return Err((0, "es steht kein Gegenstand (item) darin".into())); }
    let mut sperren: Vec<(usize, String)> = Vec::new();
    for mut a in teile {
        match a.art.as_str() {
            "item" => { let g = item(&mut a, &mut sperren)?; k.dinge.push(g); }
            "bag" => { let b = bag(&mut a, &k)?; k.vorlagen.push(b); }
            "loot" => { let t = loot(&mut a, &k)?; k.tafeln.push(t); }
            _ => { let r = recipe(&mut a, &k)?; k.rezepte.push(r); }
        }
    }
    // Ein Platz, den niemand hat, ist ein Tippfehler.
    let gibt = |p: &str| k.vorlagen.iter().flat_map(|v| v.plaetze.iter().flatten()).any(|x| !x.name.is_empty() && x.name.to_lowercase() == p.to_lowercase());
    if let Some((z, p)) = sperren.iter().find(|(_, p)| !gibt(p)) {
        return Err((*z, format!("kein Behaelter hat einen Platz {}", p)));
    }
    kreis(&k)?;
    Ok(k)
}

fn abschnitte(quelle: &str) -> Result<Vec<Abschnitt>, Fehl> {
    let mut aus: Vec<Abschnitt> = Vec::new();
    for (nr, roh) in quelle.trim_start_matches('\u{feff}').lines().enumerate() {
        let nr = nr + 1;
        let t = teilen(roh).map_err(|m| (nr, m))?;
        if t.is_empty() { continue; }
        let mut z = Z { nr, t, i: 0 };
        if roh.starts_with([' ', '\t']) {
            match aus.last_mut() {
                Some(a) => a.zeilen.push(z),
                None => return z.fehl("vor der ersten eingerueckten Zeile fehlt item, bag, loot oder recipe"),
            }
            continue;
        }
        let art = match z.da() { Some(T::Name(n)) => n.to_lowercase(), _ => String::new() };
        if !["item", "bag", "loot", "recipe"].contains(&art.as_str()) {
            let t = z.t[0].zeigen();
            return z.fehl(format!("ohne Einzug steht item, bag, loot oder recipe, nicht '{}'", t));
        }
        z.i = 1;
        let name = z.name(&art)?;
        if art == "item" && (name.eq_ignore_ascii_case("nothing") || name.eq_ignore_ascii_case("loot")) {
            return z.fehl(format!("{} ist ein Wort der Beutetafeln und kein Name eines Gegenstands", name));
        }
        let titel = match z.da() { Some(T::Text(t)) => { let t = t.clone(); z.i += 1; t } _ => name.clone() };
        z.ende()?;
        aus.push(Abschnitt { art, kopf: z, zeilen: Vec::new(), name, titel });
    }
    Ok(aus)
}

/// `name = wert`? Dann ist die Zeile eine freie Eigenschaft.
fn eigenschaft(z: &mut Z, werte: &mut Vec<(String, W)>, fest: &[&str]) -> Result<bool, Fehl> {
    let (n, gleich) = match (z.t.first(), z.t.get(1)) {
        (Some(T::Name(n)), Some(T::Z("="))) => (n.clone(), true),
        _ => (String::new(), false),
    };
    if !gleich { return Ok(false); }
    if fest.contains(&n.to_lowercase().as_str()) { return z.fehl(format!("{} steht hier ohne =", n)); }
    if werte.iter().any(|(x, _)| x.to_lowercase() == n.to_lowercase()) { return z.fehl(format!("{} steht schon da", n)); }
    z.i = 2;
    let w = z.wert()?;
    z.ende()?;
    werte.push((n, w));
    Ok(true)
}

/// Das erste Wort der Zeile, klein; eine Marke ist `#`.
fn wort(z: &mut Z) -> String {
    match z.da() {
        Some(T::Marke(_)) => "#".into(),
        Some(T::Name(n)) => { let n = n.to_lowercase(); z.i = 1; n }
        Some(T::Zahl(_)) => "0".into(),
        _ => String::new(),
    }
}

fn unbekannt<X>(z: &Z, art: &str, kennt: &str) -> Result<X, Fehl> {
    z.fehl(format!("{} kennt '{}' nicht -- es gibt {}", art, z.t[0].zeigen(), kennt))
}

fn item(a: &mut Abschnitt, sperren: &mut Vec<(usize, String)>) -> Result<Gegenstand, Fehl> {
    let mut g = Gegenstand {
        name: a.name.clone(), titel: a.titel.clone(), stapel: 1, gewicht: 0, wert: 0,
        marken: vec![], werte: vec![], braucht: vec![], sperrt: vec![],
    };
    for z in &mut a.zeilen {
        if eigenschaft(z, &mut g.werte, &["stack", "weight", "value", "title", "need", "blocks"])? { continue; }
        match wort(z).as_str() {
            "#" => g.marken.extend(z.marken()),
            "stack" => g.stapel = z.ganz("stack", 1, MAX_STAPEL)?,
            "weight" => g.gewicht = z.gewicht(MAX_GEWICHT)?,
            "value" => g.wert = z.ganz("value", 0, 1_000_000_000)?,
            "need" => {
                let name = z.name("need")?;
                let op = match z.da() {
                    Some(T::Z("=" | "==")) => Op::Gleich,
                    Some(T::Z("<>" | "!=")) => Op::Ungleich,
                    Some(T::Z("<")) => Op::Kleiner,
                    Some(T::Z("<=")) => Op::KleinerGleich,
                    Some(T::Z(">")) => Op::Groesser,
                    Some(T::Z(">=")) => Op::GroesserGleich,
                    _ => return z.fehl("need name >= wert -- es fehlt der Vergleich"),
                };
                z.i += 1;
                let wert = z.wert()?;
                if wert.zahl().is_none() && !matches!(op, Op::Gleich | Op::Ungleich) {
                    return z.fehl("< und > vergleichen nur Zahlen");
                }
                g.braucht.push(Bedingung { name, op, wert });
            }
            "blocks" => {
                let p = z.name("blocks")?;
                g.sperrt.push(p.to_lowercase());
                sperren.push((z.nr, p));
            }
            _ => return unbekannt(z, "item", "#tag, stack, weight, value, need, blocks, name = value"),
        }
        z.ende()?;
    }
    Ok(g)
}

fn bag(a: &mut Abschnitt, k: &Katalog) -> Result<Vorlage, Fehl> {
    let mut v = Vorlage { name: a.name.clone(), titel: a.titel.clone(), plaetze: None, max_gewicht: 0, werte: vec![], inhalt: vec![] };
    for z in &mut a.zeilen {
        if eigenschaft(z, &mut v.werte, &["slots", "slot", "weight", "holds", "title"])? { continue; }
        let w = wort(z);
        match w.as_str() {
            "slots" | "slot" => {
                let p = v.plaetze.get_or_insert_with(Vec::new);
                if p.first().is_some_and(|x| x.name.is_empty() != (w == "slots")) {
                    return z.fehl("ein Behaelter hat entweder slots (Lager) oder slot (Ausruestung), nicht beides");
                }
                if w == "slots" {
                    let n = z.ganz("slots", 1, MAX_PLAETZE as i64)? as usize;
                    let marken = z.marken();
                    if p.len() + n > MAX_PLAETZE { return z.fehl(format!("mehr als {} Plaetze", MAX_PLAETZE)); }
                    p.extend(std::iter::repeat_with(|| Platz { name: String::new(), marken: marken.clone() }).take(n));
                } else {
                    let name = z.name("slot")?;
                    if p.iter().any(|x| x.name.to_lowercase() == name.to_lowercase()) { return z.fehl(format!("{} steht schon da", name)); }
                    let marken = z.marken();
                    p.push(Platz { name, marken });
                }
            }
            "weight" => v.max_gewicht = z.gewicht(MAX_LAST)?,
            "holds" => { let (d, n) = z.menge_und_ding("holds", k)?; v.inhalt.push((z.nr, d, n)); }
            _ => return unbekannt(z, "bag", "slots, slot, weight, holds, name = value"),
        }
        z.ende()?;
    }
    Ok(v)
}

fn loot(a: &mut Abschnitt, k: &Katalog) -> Result<Tafel, Fehl> {
    let mut t = Tafel { name: a.name.clone(), zuege: (1, 1), immer: vec![], zeilen: vec![] };
    for z in &mut a.zeilen {
        let gewicht = match wort(z).as_str() {
            "rolls" => { t.zuege = z.spanne("rolls", 0, MAX_ZUEGE)?; z.ende()?; continue; }
            "always" => None,
            "0" => Some(z.ganz("loot", 1, 1_000_000)?),
            _ => return unbekannt(z, "loot", "rolls, always:, 10:"),
        };
        if !z.zeichen(":") { return z.fehl("es fehlt der Doppelpunkt (10: apfel)"); }
        let spanne = if matches!(z.da(), Some(T::Zahl(_))) { Some(z.spanne("loot", 0, MAX_STAPEL)?) } else { None };
        let zug = match z.da() {
            Some(T::Name(n)) if spanne.is_none() && n.eq_ignore_ascii_case("nothing") => { z.i += 1; Zug::Nichts }
            Some(T::Name(n)) if spanne.is_none() && n.eq_ignore_ascii_case("loot") => {
                z.i += 1;
                let n = z.name("loot")?;
                match k.tafel.get(&n.to_lowercase()) {
                    Some(&i) => Zug::Tafel(i),
                    None => return z.fehl(format!("die Beutetafel {} gibt es nicht", n)),
                }
            }
            _ => {
                let was = z.ding("loot", k)?;
                let (von, bis) = spanne.unwrap_or((1, 1));
                Zug::Ding { was, von, bis }
            }
        };
        z.ende()?;
        match gewicht {
            Some(g) => t.zeilen.push((g, zug)),
            None => t.immer.push(zug),
        }
    }
    Ok(t)
}

fn recipe(a: &mut Abschnitt, k: &Katalog) -> Result<Rezept, Fehl> {
    let mut r = Rezept { name: a.name.clone(), titel: a.titel.clone(), marken: vec![], braucht: vec![], behaelt: vec![], macht: vec![] };
    for z in &mut a.zeilen {
        let w = wort(z);
        let liste = match w.as_str() {
            "#" => { r.marken.extend(z.marken()); z.ende()?; continue; }
            "needs" => &mut r.braucht,
            "keeps" => &mut r.behaelt,
            "makes" => &mut r.macht,
            _ => return unbekannt(z, "recipe", "#tag, needs, keeps, makes"),
        };
        let (d, n) = z.menge_und_ding(&w, k)?;
        z.ende()?;
        match liste.iter_mut().find(|x| x.0 == d) {
            Some(x) => x.1 += n,
            None => liste.push((d, n)),
        }
    }
    if r.macht.is_empty() { return a.kopf.fehl(format!("das Rezept {} stellt nichts her (makes fehlt)", r.name)); }
    Ok(r)
}

/// Tafeln, die im Kreis aufeinander zeigen, kaemen nie zum Ende.
fn kreis(k: &Katalog) -> Result<(), Fehl> {
    // 0 = neu, 1 = auf dem Weg hierher, 2 = fertig. Mit eigenem Stapel:
    // eine lange Kette von Tafeln soll den Stapel des Prozesses nicht fuellen.
    let ziele: Vec<Vec<usize>> = k.tafeln.iter()
        .map(|t| t.immer.iter().chain(t.zeilen.iter().map(|(_, z)| z)).filter_map(|z| if let Zug::Tafel(i) = z { Some(*i) } else { None }).collect())
        .collect();
    let mut stand = vec![0u8; k.tafeln.len()];
    for s in 0..k.tafeln.len() {
        if stand[s] != 0 { continue; }
        let mut weg = vec![(s, 0)];
        stand[s] = 1;
        while let Some((t, i)) = weg.last_mut() {
            let t = *t;
            if let Some(&z) = ziele[t].get(*i) {
                *i += 1;
                match stand[z] {
                    0 => { stand[z] = 1; weg.push((z, 0)); }
                    1 => return Err((0, format!("die Beutetafel {} kommt in sich selbst vor", k.tafeln[z].name))),
                    _ => {}
                }
            } else {
                stand[t] = 2;
                weg.pop();
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fehler(q: &str) -> String { lesen(q, "t").unwrap_err() }

    #[test]
    fn alles_gelesen() {
        let k = lesen(concat!(
            "\u{feff}// Kopf\nitem apfel \"Roter Apfel\" // Rest\n    #essen #obst\n\tstack 20\n  weight 0.25\n  value 2\n  heilt = -5\n  faul=false\n  art = \"a \\\"b\\\"\"\n  q = 1.5\n",
            "item helm\n  #Helm\n  need staerke>=4\n  blocks schild\n",
            "bag r \"Rucksack\"\n  slots 2\n  slots 1 #essen\n  weight 10\n  holds 3 apfel\n",
            "bag held\n  slot kopf #helm\n  slot schild\n  staerke = 3\n",
            "loot a\n  rolls 2-3\n  always: 5-20 apfel\n  10: helm\n  1: loot b\n  2: nothing\nloot b\n  1: apfel\n",
            "recipe x \"X brauen\"\n  #herd\n  needs 2 apfel\n  needs apfel\n  keeps helm\n  makes 2 helm\n"), "t").unwrap();
        let a = &k.dinge[0];
        assert_eq!((a.titel.as_str(), a.stapel, a.gewicht, a.wert), ("Roter Apfel", 20, 250, 2));
        assert_eq!(a.marken, ["essen", "obst"]);
        assert_eq!(a.werte, [("heilt".to_string(), W::Ganz(-5)), ("faul".into(), W::Bool(false)), ("art".into(), W::Text("a \"b\"".into())), ("q".into(), W::Zahl(1.5))]);
        assert_eq!(k.dinge[1].braucht, [Bedingung { name: "staerke".into(), op: Op::GroesserGleich, wert: W::Ganz(4) }]);
        assert!(k.dinge[1].hat_marke("#HELM"));
        let r = &k.vorlagen[0];
        assert_eq!((r.titel.as_str(), r.max_gewicht, r.plaetze.as_ref().unwrap().len()), ("Rucksack", 10_000, 3));
        assert_eq!(r.inhalt, [(19, 0, 3)]);
        assert_eq!(k.tafeln[0].zuege, (2, 3));
        assert_eq!(k.tafeln[0].immer, [Zug::Ding { was: 0, von: 5, bis: 20 }]);
        assert_eq!(k.tafeln[0].zeilen[1..], [(1, Zug::Tafel(1)), (2, Zug::Nichts)]);
        assert_eq!((k.rezepte[0].braucht.clone(), k.rezepte[0].macht.clone()), (vec![(0, 3)], vec![(1, 2)]));
    }

    #[test]
    fn gewichte_sind_genau() {
        let g = |t: &str| lesen(&format!("item a\n  weight {}\n", t), "t").map(|k| k.dinge[0].gewicht);
        assert_eq!(g("0.1"), Ok(100));
        assert_eq!(g("12.305"), Ok(12305));
        assert_eq!(g("2.5000"), Ok(2500));
        assert!(g("0.0001").is_err());
        assert!(g("100001").is_err());
        assert!(g("99999999999999999999").is_err());
    }

    #[test]
    fn fehler_mit_zeile() {
        let i = "item a\n";
        assert_eq!(fehler(""), "t: es steht kein Gegenstand (item) darin");
        assert_eq!(fehler("  stack 1\n"), "t:1: vor der ersten eingerueckten Zeile fehlt item, bag, loot oder recipe");
        assert_eq!(fehler("ding a\n"), "t:1: ohne Einzug steht item, bag, loot oder recipe, nicht 'ding'");
        assert_eq!(fehler("item a\nitem A\n"), "t:2: item A gibt es schon (Zeile 1)");
        assert_eq!(fehler("item a\n  stapel 5\n"), "t:2: item kennt 'stapel' nicht -- es gibt #tag, stack, weight, value, need, blocks, name = value");
        assert_eq!(fehler("item a\n  stack = 5\n"), "t:2: stack steht hier ohne =");
        assert_eq!(fehler("item a\n  stack 0\n"), "t:2: stack braucht eine ganze Zahl von 1 bis 1000000, nicht 0");
        assert_eq!(fehler("item a\n  stack 5 6\n"), "t:2: am Ende steht noch '6'");
        assert_eq!(fehler("item a\n  x = \n"), "t:2: ein Wert ist eine Zahl, \"Text\", true oder false, nicht ''");
        assert_eq!(fehler("item a\n  x = \"abc\n"), "t:2: ein Text in \"...\" endet nicht");
        assert_eq!(fehler("item a\n  need name < \"b\"\n"), "t:2: < und > vergleichen nur Zahlen");
        assert_eq!(fehler("item a\n  blocks hand\n"), "t:2: kein Behaelter hat einen Platz hand");
        assert_eq!(fehler("item 2x\n"), "t:1: '2x' ist weder Zahl noch Name");
        assert_eq!(fehler(&format!("{}bag b\n  slots 2\n  slot kopf\n", i)), "t:4: ein Behaelter hat entweder slots (Lager) oder slot (Ausruestung), nicht beides");
        assert_eq!(fehler(&format!("{}bag b\n  holds 2 birne\n", i)), "t:3: den Gegenstand birne gibt es nicht");
        assert_eq!(fehler(&format!("{}loot b\n  5 a\n", i)), "t:3: es fehlt der Doppelpunkt (10: apfel)");
        assert_eq!(fehler(&format!("{}loot b\n  5: 6-2 a\n", i)), "t:3: 6-2 laeuft rueckwaerts");
        assert_eq!(fehler(&format!("{}loot b\n  5: loot c\n", i)), "t:3: die Beutetafel c gibt es nicht");
        assert_eq!(fehler(&format!("{}loot b\n  5: loot c\nloot c\n  always: loot b\n", i)), "t: die Beutetafel b kommt in sich selbst vor");
        assert_eq!(fehler(&format!("{}recipe r\n  needs a\n", i)), "t:2: das Rezept r stellt nichts her (makes fehlt)");
    }

    #[test]
    fn lange_kette_von_tafeln() {
        let mut q = String::from("item a\n");
        for i in 0..20_000 { q.push_str(&format!("loot t{}\n  1: loot t{}\n", i, i + 1)); }
        q.push_str("loot t20000\n  1: a\n");
        assert!(lesen(&q, "t").is_ok());
    }
}
