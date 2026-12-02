//! Ausdruecke in einem Verhaltensbaum: `sieht and abstand < 30`.
//! Zahlen, Text, Wahrheitswerte, Variablen, Rechnen, Vergleichen, vier
//! Funktionen. Die Regeln folgen Drachenhauch: `/` liefert immer eine
//! Kommazahl, `%` rundet wie MOD nach unten, Namen ohne Gross/klein.
//! (Gleich gebaut wie im Modul story.)

use std::fmt;

/// Ein Wert einer Variable.
#[derive(Clone, Debug, PartialEq)]
pub enum W {
    Bool(bool),
    Ganz(i64),
    Zahl(f64),
    Text(String),
}

impl W {
    /// Der Typname wie in Drachenhauch.
    pub fn art(&self) -> &'static str {
        match self {
            W::Bool(_) => "BOOLEAN",
            W::Ganz(_) => "INTEGER",
            W::Zahl(_) => "FLOAT",
            W::Text(_) => "STRING",
        }
    }
}

/// Wie ein Wert in einem Text erscheint (`{punkt}`).
impl fmt::Display for W {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            W::Bool(true) => write!(f, "TRUE"),
            W::Bool(false) => write!(f, "FALSE"),
            W::Ganz(n) => write!(f, "{}", n),
            W::Zahl(x) => write!(f, "{}", x),
            W::Text(t) => write!(f, "{}", t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op1 { Minus, Nicht }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op2 {
    Plus, Minus, Mal, Durch, Rest,
    Gleich, Ungleich, Kleiner, KleinerGleich, Groesser, GroesserGleich,
    Und, Oder,
}

/// Ein uebersetzter Ausdruck.
#[derive(Clone, Debug, PartialEq)]
pub enum A {
    Wert(W),
    /// Der Name klein geschrieben.
    Var(String),
    Ruf(Fkt, Vec<A>),
    Eins(Op1, Box<A>),
    Zwei(Op2, Box<A>, Box<A>),
}

/// Die eingebauten Funktionen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fkt { Dice, Abs, Min, Max }

/// Was ein Ausdruck von seiner Umgebung braucht.
pub trait Umwelt {
    /// Der Wert der Variable (Name klein), wenn es sie gibt.
    fn variable(&self, name: &str) -> Option<W>;
    /// Eine Zufallszahl 1..=n (n >= 1).
    fn wuerfel(&mut self, n: i64) -> i64;
}

impl A {
    /// Rechnet den Ausdruck aus; ein Fehler ist ein deutscher Satz.
    pub fn rechnen(&self, u: &mut dyn Umwelt) -> Result<W, String> {
        match self {
            A::Wert(w) => Ok(w.clone()),
            A::Var(n) => u.variable(n).ok_or_else(|| format!("die Variable {} gibt es nicht", n)),
            A::Ruf(f, args) => {
                let a = args[0].rechnen(u)?;
                match f {
                    Fkt::Dice => match a {
                        W::Ganz(n) if n >= 1 => Ok(W::Ganz(u.wuerfel(n))),
                        W::Ganz(n) => Err(format!("dice braucht mindestens 1, nicht {}", n)),
                        _ => Err(format!("dice braucht INTEGER, nicht {}", a.art())),
                    },
                    Fkt::Abs => match a {
                        W::Ganz(n) => n.checked_abs().map(W::Ganz).ok_or_else(|| "Ueberlauf".to_string()),
                        W::Zahl(z) => Ok(W::Zahl(z.abs())),
                        _ => Err(format!("abs braucht eine Zahl, nicht {}", a.art())),
                    },
                    Fkt::Min | Fkt::Max => {
                        let b = args[1].rechnen(u)?;
                        let wort = if *f == Fkt::Min { "min" } else { "max" };
                        let klein = *f == Fkt::Min;
                        match (&a, &b) {
                            (W::Ganz(x), W::Ganz(y)) => Ok(W::Ganz(if klein { *x.min(y) } else { *x.max(y) })),
                            _ => match (zahl(&a), zahl(&b)) {
                                (Some(x), Some(y)) => Ok(W::Zahl(if klein { x.min(y) } else { x.max(y) })),
                                _ => Err(format!("{} braucht Zahlen, nicht {} und {}", wort, a.art(), b.art())),
                            },
                        }
                    }
                }
            }
            A::Eins(op, x) => {
                let v = x.rechnen(u)?;
                match (op, v) {
                    (Op1::Minus, W::Ganz(n)) => n.checked_neg().map(W::Ganz).ok_or_else(|| "Ueberlauf".to_string()),
                    (Op1::Minus, W::Zahl(z)) => Ok(W::Zahl(-z)),
                    (Op1::Nicht, W::Bool(b)) => Ok(W::Bool(!b)),
                    (Op1::Minus, v) => Err(format!("- braucht eine Zahl, nicht {}", v.art())),
                    (Op1::Nicht, v) => Err(format!("not braucht BOOLEAN, nicht {}", v.art())),
                }
            }
            A::Zwei(Op2::Und, a, b) | A::Zwei(Op2::Oder, a, b) => {
                let und = matches!(self, A::Zwei(Op2::Und, ..));
                let wort = if und { "and" } else { "or" };
                let x = match a.rechnen(u)? {
                    W::Bool(x) => x,
                    v => return Err(format!("{} braucht BOOLEAN, nicht {}", wort, v.art())),
                };
                if x != und { return Ok(W::Bool(x)); }
                match b.rechnen(u)? {
                    W::Bool(y) => Ok(W::Bool(y)),
                    v => Err(format!("{} braucht BOOLEAN, nicht {}", wort, v.art())),
                }
            }
            A::Zwei(op, a, b) => {
                let x = a.rechnen(u)?;
                let y = b.rechnen(u)?;
                zwei(*op, x, y)
            }
        }
    }
}

fn zeichen(op: Op2) -> &'static str {
    match op {
        Op2::Plus => "+", Op2::Minus => "-", Op2::Mal => "*", Op2::Durch => "/", Op2::Rest => "%",
        Op2::Gleich => "=", Op2::Ungleich => "<>", Op2::Kleiner => "<", Op2::KleinerGleich => "<=",
        Op2::Groesser => ">", Op2::GroesserGleich => ">=", Op2::Und => "and", Op2::Oder => "or",
    }
}

fn zahl(w: &W) -> Option<f64> {
    match w { W::Ganz(n) => Some(*n as f64), W::Zahl(z) => Some(*z), _ => None }
}

fn zwei(op: Op2, x: W, y: W) -> Result<W, String> {
    use Op2::*;
    let falsch = |x: &W, y: &W| Err(format!("{} geht nicht mit {} und {}", zeichen(op), x.art(), y.art()));
    match op {
        Plus | Minus | Mal | Durch | Rest => {
            if let (W::Text(a), W::Text(b), Plus) = (&x, &y, op) {
                return Ok(W::Text(format!("{}{}", a, b)));
            }
            if let (W::Ganz(a), W::Ganz(b)) = (&x, &y) {
                let (a, b) = (*a, *b);
                let r = match op {
                    Plus => a.checked_add(b),
                    Minus => a.checked_sub(b),
                    Mal => a.checked_mul(b),
                    Durch => {
                        if b == 0 { return Err("Division durch 0".into()); }
                        return Ok(W::Zahl(a as f64 / b as f64));
                    }
                    _ => {
                        if b == 0 { return Err("Division durch 0".into()); }
                        a.checked_rem(b).map(|r| if r != 0 && (r < 0) != (b < 0) { r + b } else { r })
                    }
                };
                return r.map(W::Ganz).ok_or_else(|| "Ueberlauf".to_string());
            }
            let (Some(a), Some(b)) = (zahl(&x), zahl(&y)) else { return falsch(&x, &y) };
            Ok(W::Zahl(match op {
                Plus => a + b,
                Minus => a - b,
                Mal => a * b,
                Durch => { if b == 0.0 { return Err("Division durch 0".into()); } a / b }
                _ => { if b == 0.0 { return Err("Division durch 0".into()); } a - b * (a / b).floor() }
            }))
        }
        Gleich | Ungleich | Kleiner | KleinerGleich | Groesser | GroesserGleich => {
            let ord = match (&x, &y) {
                (W::Text(a), W::Text(b)) => a.cmp(b),
                (W::Bool(a), W::Bool(b)) if matches!(op, Gleich | Ungleich) => a.cmp(b),
                _ => match (zahl(&x), zahl(&y)) {
                    (Some(a), Some(b)) => match a.partial_cmp(&b) {
                        Some(o) => o,
                        None => return Ok(W::Bool(op == Ungleich)),
                    },
                    _ => return falsch(&x, &y),
                },
            };
            use std::cmp::Ordering::*;
            Ok(W::Bool(match op {
                Gleich => ord == Equal,
                Ungleich => ord != Equal,
                Kleiner => ord == Less,
                KleinerGleich => ord != Greater,
                Groesser => ord == Greater,
                _ => ord != Less,
            }))
        }
        Und | Oder => unreachable!("and/or rechnet A::rechnen"),
    }
}

// ------------------------------------------------------------- Uebersetzen

#[derive(Clone, Debug, PartialEq)]
enum T {
    Zahl(W),
    Text(String),
    Name(String),
    Sym(&'static str),
}

const SYMBOLE: [&str; 19] = ["==", "!=", "<>", "<=", ">=", "&&", "||", "(", ")", ",", "+", "-", "*", "/", "%", "=", "<", ">", "!"];

fn zerlegen(s: &str) -> Result<Vec<T>, String> {
    let z: Vec<char> = s.chars().collect();
    let mut aus = Vec::new();
    let mut i = 0;
    while i < z.len() {
        let c = z[i];
        if c.is_whitespace() { i += 1; continue; }
        if c.is_ascii_digit() || (c == '.' && z.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let a = i;
            while i < z.len() && (z[i].is_ascii_digit() || z[i] == '.') { i += 1; }
            let t: String = z[a..i].iter().collect();
            aus.push(T::Zahl(if t.contains('.') {
                W::Zahl(t.parse().map_err(|_| format!("{} ist keine Zahl", t))?)
            } else {
                W::Ganz(t.parse().map_err(|_| format!("{} ist zu gross", t))?)
            }));
            continue;
        }
        if c == '"' {
            let mut t = String::new();
            i += 1;
            loop {
                match z.get(i) {
                    None => return Err("ein Text in \"...\" endet nicht".into()),
                    Some('"') => { i += 1; break; }
                    Some('\\') if i + 1 < z.len() => { t.push(z[i + 1]); i += 2; }
                    Some(&d) => { t.push(d); i += 1; }
                }
            }
            aus.push(T::Text(t));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let a = i;
            while i < z.len() && (z[i].is_alphanumeric() || z[i] == '_') { i += 1; }
            aus.push(T::Name(z[a..i].iter().collect()));
            continue;
        }
        let rest: String = z[i..z.len().min(i + 2)].iter().collect();
        match SYMBOLE.iter().find(|s| rest.starts_with(**s)) {
            Some(s) => { aus.push(T::Sym(s)); i += s.chars().count(); }
            None => return Err(format!("unerwartetes Zeichen '{}' im Ausdruck", c)),
        }
    }
    Ok(aus)
}

struct P { t: Vec<T>, i: usize }

impl P {
    fn sieh(&self) -> Option<&T> { self.t.get(self.i) }

    fn wort(&self, w: &str) -> bool {
        matches!(self.sieh(), Some(T::Name(n)) if n.eq_ignore_ascii_case(w))
    }

    fn sym(&self, s: &str) -> bool { matches!(self.sieh(), Some(T::Sym(x)) if *x == s) }

    fn oder(&mut self) -> Result<A, String> {
        let mut a = self.und()?;
        while self.wort("or") || self.sym("||") {
            self.i += 1;
            a = A::Zwei(Op2::Oder, Box::new(a), Box::new(self.und()?));
        }
        Ok(a)
    }

    fn und(&mut self) -> Result<A, String> {
        let mut a = self.nicht()?;
        while self.wort("and") || self.sym("&&") {
            self.i += 1;
            a = A::Zwei(Op2::Und, Box::new(a), Box::new(self.nicht()?));
        }
        Ok(a)
    }

    fn nicht(&mut self) -> Result<A, String> {
        if self.wort("not") || self.sym("!") {
            self.i += 1;
            return Ok(A::Eins(Op1::Nicht, Box::new(self.nicht()?)));
        }
        self.vergleich()
    }

    fn vergleich(&mut self) -> Result<A, String> {
        let a = self.summe()?;
        let op = match self.sieh() {
            Some(T::Sym("=" | "==")) => Op2::Gleich,
            Some(T::Sym("<>" | "!=")) => Op2::Ungleich,
            Some(T::Sym("<")) => Op2::Kleiner,
            Some(T::Sym("<=")) => Op2::KleinerGleich,
            Some(T::Sym(">")) => Op2::Groesser,
            Some(T::Sym(">=")) => Op2::GroesserGleich,
            _ => return Ok(a),
        };
        self.i += 1;
        Ok(A::Zwei(op, Box::new(a), Box::new(self.summe()?)))
    }

    fn summe(&mut self) -> Result<A, String> {
        let mut a = self.produkt()?;
        loop {
            let op = if self.sym("+") { Op2::Plus } else if self.sym("-") { Op2::Minus } else { return Ok(a) };
            self.i += 1;
            a = A::Zwei(op, Box::new(a), Box::new(self.produkt()?));
        }
    }

    fn produkt(&mut self) -> Result<A, String> {
        let mut a = self.vorzeichen()?;
        loop {
            let op = if self.sym("*") { Op2::Mal } else if self.sym("/") { Op2::Durch }
                     else if self.sym("%") || self.wort("mod") { Op2::Rest } else { return Ok(a) };
            self.i += 1;
            a = A::Zwei(op, Box::new(a), Box::new(self.vorzeichen()?));
        }
    }

    fn vorzeichen(&mut self) -> Result<A, String> {
        if self.sym("-") {
            self.i += 1;
            return Ok(A::Eins(Op1::Minus, Box::new(self.vorzeichen()?)));
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<A, String> {
        let t = self.sieh().cloned().ok_or_else(|| "der Ausdruck endet zu frueh".to_string())?;
        self.i += 1;
        match t {
            T::Zahl(w) => Ok(A::Wert(w)),
            T::Text(s) => Ok(A::Wert(W::Text(s))),
            T::Sym("(") => {
                let a = self.oder()?;
                if !self.sym(")") { return Err("es fehlt )".into()); }
                self.i += 1;
                Ok(a)
            }
            T::Name(n) => {
                let klein = n.to_lowercase();
                match klein.as_str() {
                    "true" => return Ok(A::Wert(W::Bool(true))),
                    "false" => return Ok(A::Wert(W::Bool(false))),
                    "and" | "or" | "not" | "mod" => return Err(format!("{} steht an der falschen Stelle", n)),
                    _ => {}
                }
                if !self.sym("(") { return Ok(A::Var(klein)); }
                self.i += 1;
                let mut args = Vec::new();
                if !self.sym(")") {
                    loop {
                        args.push(self.oder()?);
                        if self.sym(",") { self.i += 1; continue; }
                        break;
                    }
                }
                if !self.sym(")") { return Err("es fehlt )".into()); }
                self.i += 1;
                let (f, soll) = match klein.as_str() {
                    "dice" => (Fkt::Dice, 1),
                    "abs" => (Fkt::Abs, 1),
                    "min" => (Fkt::Min, 2),
                    "max" => (Fkt::Max, 2),
                    _ => return Err(format!("die Funktion {} gibt es nicht -- es gibt dice, abs, min und max", n)),
                };
                if args.len() != soll {
                    return Err(if soll == 1 {
                        format!("{} braucht 1 Argument, nicht {}", klein, args.len())
                    } else {
                        format!("{} braucht 2 Argumente, nicht {}", klein, args.len())
                    });
                }
                Ok(A::Ruf(f, args))
            }
            T::Sym(s) => Err(format!("{} steht an der falschen Stelle", s)),
        }
    }
}

/// Uebersetzt einen ganzen Ausdruck.
pub fn uebersetzen(s: &str) -> Result<A, String> {
    let t = zerlegen(s)?;
    if t.is_empty() { return Err("hier fehlt ein Ausdruck".into()); }
    let mut p = P { t, i: 0 };
    let a = p.oder()?;
    if p.i < p.t.len() {
        let rest = match &p.t[p.i] {
            T::Zahl(w) => w.to_string(),
            T::Text(s) => format!("\"{}\"", s),
            T::Name(n) => n.clone(),
            T::Sym(s) => s.to_string(),
        };
        return Err(format!("nach dem Ausdruck steht noch {}", rest));
    }
    Ok(a)
}

/// Ist das ein Name (Variable, Baum)?
pub fn ist_name(s: &str) -> bool {
    let mut z = s.chars();
    z.next().is_some_and(|c| c.is_alphabetic() || c == '_') && z.all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct U { v: HashMap<String, W>, wurf: i64 }

    impl Umwelt for U {
        fn variable(&self, n: &str) -> Option<W> { self.v.get(n).cloned() }
        fn wuerfel(&mut self, n: i64) -> i64 { self.wurf = self.wurf % n + 1; self.wurf }
    }

    fn u() -> U {
        let mut v = HashMap::new();
        v.insert("gold".into(), W::Ganz(5));
        v.insert("name".into(), W::Text("Ida".into()));
        v.insert("mut".into(), W::Bool(true));
        v.insert("rate".into(), W::Zahl(0.5));
        U { v, wurf: 0 }
    }

    fn r(s: &str) -> Result<W, String> { uebersetzen(s)?.rechnen(&mut u()) }

    #[test]
    fn rechnen_wie_drachenhauch() {
        assert_eq!(r("1 + 2 * 3"), Ok(W::Ganz(7)));
        assert_eq!(r("(1 + 2) * 3"), Ok(W::Ganz(9)));
        assert_eq!(r("7 / 2"), Ok(W::Zahl(3.5)));
        assert_eq!(r("6 / 3"), Ok(W::Zahl(2.0)));
        assert_eq!(r("-7 % 3"), Ok(W::Ganz(2)));
        assert_eq!(r("7 mod -3"), Ok(W::Ganz(-2)));
        assert_eq!(r("gold - 2.5"), Ok(W::Zahl(2.5)));
        assert_eq!(r("-gold"), Ok(W::Ganz(-5)));
        assert_eq!(r("\"Hallo \" + name"), Ok(W::Text("Hallo Ida".into())));
        assert_eq!(r("1 / 0"), Err("Division durch 0".into()));
        assert_eq!(r("9223372036854775807 + 1"), Err("Ueberlauf".into()));
    }

    #[test]
    fn vergleichen_und_verknuepfen() {
        assert_eq!(r("gold >= 2 and not (rate > 1)"), Ok(W::Bool(true)));
        assert_eq!(r("gold = 5"), Ok(W::Bool(true)));
        assert_eq!(r("gold == 5.0"), Ok(W::Bool(true)));
        assert_eq!(r("gold <> 5 || mut"), Ok(W::Bool(true)));
        assert_eq!(r("name < \"Jo\""), Ok(W::Bool(true)));
        // Kurzschluss: rechts steht ein Fehler, der nie gerechnet wird.
        assert_eq!(r("false and nirgends"), Ok(W::Bool(false)));
        assert_eq!(r("true or nirgends"), Ok(W::Bool(true)));
        assert_eq!(r("NOT Mut OR rate > 0.25"), Ok(W::Bool(true)));
    }

    #[test]
    fn fehler_als_satz() {
        assert_eq!(r("nirgends + 1"), Err("die Variable nirgends gibt es nicht".into()));
        assert_eq!(r("name + 1"), Err("+ geht nicht mit STRING und INTEGER".into()));
        assert_eq!(r("gold and mut"), Err("and braucht BOOLEAN, nicht INTEGER".into()));
        assert_eq!(r("mut < true"), Err("< geht nicht mit BOOLEAN und BOOLEAN".into()));
        assert_eq!(r("dice(0)"), Err("dice braucht mindestens 1, nicht 0".into()));
        assert_eq!(r("abs(name)"), Err("abs braucht eine Zahl, nicht STRING".into()));
        assert_eq!(r("max(gold, mut)"), Err("max braucht Zahlen, nicht INTEGER und BOOLEAN".into()));
        assert_eq!(uebersetzen("wurzel(2)"), Err("die Funktion wurzel gibt es nicht -- es gibt dice, abs, min und max".into()));
        assert_eq!(uebersetzen("dice(1, 2)"), Err("dice braucht 1 Argument, nicht 2".into()));
        assert_eq!(uebersetzen("min(1)"), Err("min braucht 2 Argumente, nicht 1".into()));
        assert_eq!(uebersetzen("(1 + 2"), Err("es fehlt )".into()));
        assert_eq!(uebersetzen("1 2"), Err("nach dem Ausdruck steht noch 2".into()));
        assert_eq!(uebersetzen("gold ?"), Err("unerwartetes Zeichen '?' im Ausdruck".into()));
        assert_eq!(uebersetzen("\"offen"), Err("ein Text in \"...\" endet nicht".into()));
        assert_eq!(uebersetzen(""), Err("hier fehlt ein Ausdruck".into()));
    }

    #[test]
    fn wuerfel_und_funktionen() {
        let mut x = u();
        assert_eq!(uebersetzen("dice(6)").unwrap().rechnen(&mut x), Ok(W::Ganz(1)));
        assert_eq!(uebersetzen("dice(6)").unwrap().rechnen(&mut x), Ok(W::Ganz(2)));
        assert_eq!(r("abs(-gold)"), Ok(W::Ganz(5)));
        assert_eq!(r("abs(-2.5)"), Ok(W::Zahl(2.5)));
        assert_eq!(r("min(gold, 3)"), Ok(W::Ganz(3)));
        assert_eq!(r("max(gold, rate)"), Ok(W::Zahl(5.0)));
        assert_eq!(r("MIN(rate, -1)"), Ok(W::Zahl(-1.0)));
    }

    #[test]
    fn werte_als_text() {
        assert_eq!(W::Zahl(2.0).to_string(), "2");
        assert_eq!(W::Zahl(2.5).to_string(), "2.5");
        assert_eq!(W::Bool(true).to_string(), "TRUE");
        assert!(ist_name("gold_2") && ist_name("Höhle") && !ist_name("2a") && !ist_name("a-b"));
    }
}
