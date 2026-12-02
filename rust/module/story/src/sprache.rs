//! Eine Geschichte lesen: Knoten (`=== name`), Zeilen (`Sprecher: Text`),
//! Antworten (`-> Text`, eingerueckt darunter, was folgt), Befehle
//! (`<<if>>`, `<<set>>`, `<<jump>>` ...). Heraus kommt eine flache Folge
//! von Befehlen mit Spruengen, die `lauf.rs` abarbeitet.

use std::collections::HashMap;

use crate::ausdruck::{ist_name, uebersetzen, Umwelt, A, W};

/// Ein Stueck Text: wörtlich oder `{ausdruck}`.
#[derive(Clone, Debug, PartialEq)]
pub enum Teil {
    Text(String),
    Ausdr(A),
}

/// Wohin ein Sprung geht.
#[derive(Clone, Debug, PartialEq)]
pub enum Ziel {
    /// Nummer des Knotens (nach dem Laden aufgeloest).
    Knoten(usize),
    /// Noch der Name (nur waehrend des Lesens).
    Name(String),
    /// `<<jump {ausdruck}>>`: erst beim Lauf.
    Ausdr(A),
}

/// Eine Antwort einer Auswahl.
#[derive(Clone, Debug, PartialEq)]
pub struct Antwort {
    pub text: Vec<Teil>,
    pub marken: Vec<String>,
    pub bed: Option<A>,
    pub einmal: bool,
    /// Wo ihr Teil beginnt.
    pub ziel: usize,
    /// Fuer den Spielstand: `knoten#n` (n-te Antwort im Knoten).
    pub schluessel: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Befehl {
    Zeile { sprecher: String, text: Vec<Teil>, marken: Vec<String>, bed: Option<A> },
    /// Ein eigener Befehl `<<name args>>` fuer das Programm.
    Eigener(Vec<Teil>),
    Setze { name: String, wert: A },
    /// Ist `bed` FALSE, weiter bei `ziel`.
    WennNicht { bed: A, ziel: usize },
    Gehe(usize),
    Springe(Ziel),
    Umweg(Ziel),
    Zurueck,
    Halt,
    Auswahl { antworten: Vec<Antwort>, ende: usize },
    /// Das Ende eines Knotens: zurueck aus einem Abstecher oder Schluss.
    Knotenende,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Knoten {
    /// Wie geschrieben.
    pub name: String,
    pub start: usize,
    /// Der Befehl `Knotenende`.
    pub ende: usize,
}

/// Eine gelesene Geschichte.
#[derive(Clone, Debug)]
pub struct Programm {
    /// Datei oder Name fuer Fehlerorte.
    pub name: String,
    pub befehle: Vec<Befehl>,
    /// Quellzeile je Befehl (ab 1).
    pub zeilen: Vec<usize>,
    pub knoten: Vec<Knoten>,
    /// Knotenname klein -> Nummer.
    pub index: HashMap<String, usize>,
    /// `<<declare>>` der Reihe nach: (Name wie geschrieben, Wert).
    pub deklariert: Vec<(String, W)>,
}

impl Programm {
    /// Der Knoten, in dem der Befehl `pc` steht.
    pub fn knoten_von(&self, pc: usize) -> Option<usize> {
        self.knoten.iter().position(|k| (k.start..=k.ende).contains(&pc))
    }
}

/// Eine vorsortierte Zeile.
#[derive(Debug)]
struct Q {
    nr: usize,
    einzug: usize,
    art: Art,
}

#[derive(Debug)]
enum Art {
    Knoten(String),
    /// `<<wort rest>>` allein auf der Zeile: (Wort klein, Rest, ganzer Inhalt).
    Befehl(String, String, String),
    Antwort(String),
    Text(String),
}

/// Ein Lesefehler: (Zeile, Satz).
type Fehl = (usize, String);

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

/// Steht an Stelle `i` (Byte) ein Rueckstrich davor, der nicht selbst
/// maskiert ist?
fn maskiert(s: &str, i: usize) -> bool {
    s[..i].chars().rev().take_while(|&c| c == '\\').count() % 2 == 1
}

fn vorsortieren(quelle: &str) -> Result<Vec<Q>, Fehl> {
    let mut aus = Vec::new();
    for (k, roh) in quelle.trim_start_matches('\u{feff}').lines().enumerate() {
        let nr = k + 1;
        let roh = roh.trim_end_matches('\r');
        let inhalt = roh.trim();
        if inhalt.is_empty() || inhalt.starts_with("//") { continue; }
        let art = if let Some(rest) = inhalt.strip_prefix("===") {
            let name = rest.trim().trim_end_matches('=').trim();
            if !ist_name(name) {
                return Err((nr, format!("ein Knoten braucht einen Namen aus Buchstaben, Ziffern und _: '{}'", name)));
            }
            Art::Knoten(name.to_string())
        } else if let Some(rest) = inhalt.strip_prefix("->") {
            Art::Antwort(rest.trim().to_string())
        } else if inhalt.starts_with("<<") && inhalt.ends_with(">>") && inhalt.len() >= 4
            && inhalt[2..inhalt.len() - 2].find(">>").is_none() {
            let innen = inhalt[2..inhalt.len() - 2].trim();
            let (wort, rest) = match innen.find(char::is_whitespace) {
                Some(p) => (&innen[..p], innen[p..].trim()),
                None => (innen, ""),
            };
            Art::Befehl(wort.to_lowercase(), rest.to_string(), innen.to_string())
        } else {
            Art::Text(inhalt.to_string())
        };
        aus.push(Q { nr, einzug: einzug(roh), art });
    }
    Ok(aus)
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

/// Was am Ende einer Zeile steht: Marken `#wort`, `<<if ...>>`, `<<once>>`.
struct Ende {
    rumpf: String,
    marken: Vec<String>,
    bed: Option<A>,
    einmal: bool,
}

fn ende_abtrennen(s: &str, antwort: bool) -> Result<Ende, String> {
    let mut s = s.trim_end().to_string();
    let mut e = Ende { rumpf: String::new(), marken: Vec::new(), bed: None, einmal: false };
    loop {
        s = s.trim_end().to_string();
        if s.ends_with(">>") && !maskiert(&s, s.len() - 2) {
            let auf = s.rmatch_indices("<<").map(|(p, _)| p).find(|&p| !maskiert(&s, p));
            if let Some(p) = auf {
                let innen = s[p + 2..s.len() - 2].trim().to_string();
                let wort = innen.split_whitespace().next().unwrap_or("").to_lowercase();
                if wort == "if" {
                    if e.bed.is_some() { return Err("zweimal <<if>> an einer Zeile".into()); }
                    e.bed = Some(uebersetzen(innen[2..].trim())?);
                } else if wort == "once" && innen.eq_ignore_ascii_case("once") && antwort {
                    e.einmal = true;
                } else if antwort {
                    return Err(format!("am Ende einer Antwort geht nur <<if ...>> oder <<once>>, nicht <<{}>>", innen));
                } else {
                    return Err(format!("am Ende einer Zeile geht nur <<if ...>>, nicht <<{}>>", innen));
                }
                s.truncate(p);
                continue;
            }
        }
        let start = s.rfind(char::is_whitespace).map_or(0, |p| p + 1);
        let tok = &s[start..];
        if tok.len() > 1 && tok.starts_with('#') {
            e.marken.insert(0, tok[1..].to_string());
            s.truncate(start);
            continue;
        }
        break;
    }
    if s.match_indices("<<").any(|(p, _)| !maskiert(&s, p)) {
        return Err("<<...>> steht in einer Zeile nur am Ende (if, once) -- \\<< fuer << im Text".into());
    }
    e.rumpf = s.trim().to_string();
    Ok(e)
}

/// `Sprecher: Text` -> (Sprecher, Text). Der Sprecher: bis 32 Zeichen aus
/// Buchstaben, Ziffern, Leerzeichen, `_ - ' .`, mit einem Buchstaben vorn.
fn sprecher(s: &str) -> (String, &str) {
    let Some(p) = s.char_indices().find(|&(i, c)| c == ':' && !maskiert(s, i)).map(|(i, _)| i) else {
        return (String::new(), s);
    };
    let nach = &s[p + 1..];
    if !(nach.is_empty() || nach.starts_with(char::is_whitespace)) { return (String::new(), s); }
    let name = s[..p].trim_end();
    let gut = !name.is_empty() && name.chars().count() <= 32
        && name.chars().next().is_some_and(char::is_alphabetic)
        && name.chars().all(|c| c.is_alphanumeric() || " _-'.".contains(c));
    if gut { (name.to_string(), nach.trim_start()) } else { (String::new(), s) }
}

struct Leser<'a> {
    q: &'a [Q],
    i: usize,
    befehle: Vec<Befehl>,
    zeilen: Vec<usize>,
    /// Name des Knotens, Zahl seiner Antworten (fuer die Schluessel).
    knoten: String,
    antworten: usize,
    /// Spruenge mit Namen: (Befehl, Zeile).
    offen: Vec<(usize, usize)>,
}

impl<'a> Leser<'a> {
    fn dazu(&mut self, b: Befehl, nr: usize) -> usize {
        self.befehle.push(b);
        self.zeilen.push(nr);
        self.befehle.len() - 1
    }

    fn ziel(&self, rest: &str, nr: usize, wort: &str) -> Result<Ziel, Fehl> {
        let r = rest.trim();
        if let Some(innen) = r.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
            return uebersetzen(innen).map(Ziel::Ausdr).map_err(|m| (nr, m));
        }
        if !ist_name(r) {
            return Err((nr, format!("<<{}>> braucht den Namen eines Knotens, nicht '{}'", wort, r)));
        }
        Ok(Ziel::Name(r.to_lowercase()))
    }

    /// Ein Block: alle Zeilen ab Einzug `min`, bis ein `<<elseif>>`,
    /// `<<else>>`, `<<endif>>` (nur `im_wenn`) oder ein Knoten kommt.
    fn block(&mut self, min: usize, im_wenn: bool) -> Result<(), Fehl> {
        let alle = self.q;
        while let Some(q) = alle.get(self.i) {
            if q.einzug < min { break; }
            let nr = q.nr;
            match &q.art {
                Art::Knoten(_) => break,
                Art::Befehl(w, _, _) if matches!(w.as_str(), "elseif" | "else" | "endif") => {
                    if im_wenn { break; }
                    return Err((nr, format!("<<{}>> ohne <<if>>", w)));
                }
                Art::Befehl(w, rest, innen) => {
                    let (w, rest, innen) = (w.clone(), rest.clone(), innen.clone());
                    self.i += 1;
                    self.befehl(&w, &rest, &innen, nr, min)?;
                }
                Art::Antwort(_) => self.auswahl(q.einzug)?,
                Art::Text(t) => {
                    let t = t.clone();
                    self.i += 1;
                    let e = ende_abtrennen(&t, false).map_err(|m| (nr, m))?;
                    let (wer, rest) = sprecher(&e.rumpf);
                    let text = satz(rest).map_err(|m| (nr, m))?;
                    self.dazu(Befehl::Zeile { sprecher: wer, text, marken: e.marken, bed: e.bed }, nr);
                }
            }
        }
        Ok(())
    }

    fn befehl(&mut self, w: &str, rest: &str, innen: &str, nr: usize, min: usize) -> Result<(), Fehl> {
        match w {
            "if" => self.wenn(rest, nr, min),
            "set" => {
                let (name, wert) = zuweisung(rest, "set").map_err(|m| (nr, m))?;
                self.dazu(Befehl::Setze { name, wert }, nr);
                Ok(())
            }
            "declare" => Err((nr, "<<declare>> steht vor dem ersten Knoten".into())),
            "jump" => {
                let z = self.ziel(rest, nr, "jump")?;
                let b = self.dazu(Befehl::Springe(z), nr);
                self.offen.push((b, nr));
                Ok(())
            }
            "detour" => {
                let z = self.ziel(rest, nr, "detour")?;
                let b = self.dazu(Befehl::Umweg(z), nr);
                self.offen.push((b, nr));
                Ok(())
            }
            "return" | "stop" => {
                if !rest.is_empty() { return Err((nr, format!("<<{}>> nimmt nichts dazu", w))); }
                self.dazu(if w == "stop" { Befehl::Halt } else { Befehl::Zurueck }, nr);
                Ok(())
            }
            "once" => Err((nr, "<<once>> gehoert ans Ende einer Antwort (-> Text <<once>>)".into())),
            "" => Err((nr, "<<>> ist leer".into())),
            _ => {
                let t = satz(innen).map_err(|m| (nr, m))?;
                self.dazu(Befehl::Eigener(t), nr);
                Ok(())
            }
        }
    }

    fn wenn(&mut self, bed: &str, nr: usize, min: usize) -> Result<(), Fehl> {
        let mut bed = uebersetzen(bed).map_err(|m| (nr, m))?;
        let mut ans_ende = Vec::new();
        loop {
            let pruef = self.dazu(Befehl::WennNicht { bed, ziel: 0 }, nr);
            self.block(min, true)?;
            let wort = match self.q.get(self.i) {
                Some(Q { art: Art::Befehl(w, r, _), einzug, nr: n }) if *einzug >= min => (w.clone(), r.clone(), *n),
                _ => return Err((nr, "zu diesem <<if>> fehlt <<endif>>".into())),
            };
            self.i += 1;
            match wort.0.as_str() {
                "endif" => {
                    let hier = self.befehle.len();
                    if let Befehl::WennNicht { ziel, .. } = &mut self.befehle[pruef] { *ziel = hier; }
                    break;
                }
                "elseif" => {
                    ans_ende.push(self.dazu(Befehl::Gehe(0), wort.2));
                    let hier = self.befehle.len();
                    if let Befehl::WennNicht { ziel, .. } = &mut self.befehle[pruef] { *ziel = hier; }
                    bed = uebersetzen(&wort.1).map_err(|m| (wort.2, m))?;
                }
                _ => {
                    // else: der Rest bis endif.
                    if !wort.1.is_empty() { return Err((wort.2, "<<else>> nimmt nichts dazu -- <<elseif ...>>?".into())); }
                    ans_ende.push(self.dazu(Befehl::Gehe(0), wort.2));
                    let hier = self.befehle.len();
                    if let Befehl::WennNicht { ziel, .. } = &mut self.befehle[pruef] { *ziel = hier; }
                    self.block(min, true)?;
                    match self.q.get(self.i) {
                        Some(Q { art: Art::Befehl(w, _, _), einzug, .. }) if w == "endif" && *einzug >= min => self.i += 1,
                        Some(Q { art: Art::Befehl(w, _, _), nr: n, .. }) if w == "else" || w == "elseif" => {
                            return Err((*n, format!("<<{}>> nach <<else>>", w)));
                        }
                        _ => return Err((nr, "zu diesem <<if>> fehlt <<endif>>".into())),
                    }
                    break;
                }
            }
        }
        let hier = self.befehle.len();
        for b in ans_ende {
            if let Befehl::Gehe(z) = &mut self.befehle[b] { *z = hier; }
        }
        Ok(())
    }

    fn auswahl(&mut self, spalte: usize) -> Result<(), Fehl> {
        let nr0 = self.q[self.i].nr;
        let wahl = self.dazu(Befehl::Auswahl { antworten: Vec::new(), ende: 0 }, nr0);
        let mut ans_ende = Vec::new();
        let alle = self.q;
        while let Some(Q { art: Art::Antwort(t), einzug, nr }) = alle.get(self.i) {
            if *einzug != spalte { break; }
            let (t, nr) = (t.clone(), *nr);
            self.i += 1;
            let e = ende_abtrennen(&t, true).map_err(|m| (nr, m))?;
            if e.rumpf.is_empty() { return Err((nr, "eine Antwort ohne Text".into())); }
            let text = satz(&e.rumpf).map_err(|m| (nr, m))?;
            let a = Antwort {
                text, marken: e.marken, bed: e.bed, einmal: e.einmal,
                ziel: self.befehle.len(),
                schluessel: format!("{}#{}", self.knoten, self.antworten),
            };
            self.antworten += 1;
            if let Befehl::Auswahl { antworten, .. } = &mut self.befehle[wahl] { antworten.push(a); }
            self.block(spalte + 1, false)?;
            ans_ende.push(self.dazu(Befehl::Gehe(0), nr));
        }
        let hier = self.befehle.len();
        if let Befehl::Auswahl { ende, .. } = &mut self.befehle[wahl] { *ende = hier; }
        for b in ans_ende {
            if let Befehl::Gehe(z) = &mut self.befehle[b] { *z = hier; }
        }
        Ok(())
    }
}

/// `name = ausdruck`
fn zuweisung(rest: &str, wort: &str) -> Result<(String, A), String> {
    let Some(p) = rest.find('=') else {
        return Err(format!("<<{} name = wert>> -- es fehlt =", wort));
    };
    let name = rest[..p].trim();
    if !ist_name(name) {
        return Err(format!("<<{}>>: '{}' ist kein Name", wort, name));
    }
    let wert = rest[p + 1..].trim_start_matches('=');
    Ok((name.to_string(), uebersetzen(wert)?))
}

/// Fuer `<<declare>>`: rechnet mit den schon deklarierten Werten.
struct Anfang<'a>(&'a [(String, W)]);

impl Umwelt for Anfang<'_> {
    fn variable(&self, n: &str) -> Option<W> {
        self.0.iter().find(|(k, _)| k.to_lowercase() == n).map(|(_, w)| w.clone())
    }
    fn besuche(&self, _: &str) -> Option<i64> { None }
    fn wuerfel(&mut self, _: i64) -> i64 { 1 }
}

/// Liest eine ganze Geschichte; ein Fehler ist `name:zeile: Satz`.
pub fn lesen(quelle: &str, name: &str) -> Result<Programm, String> {
    lesen_roh(quelle, name).map_err(|(nr, m)| format!("{}:{}: {}", name, nr, m))
}

fn lesen_roh(quelle: &str, name: &str) -> Result<Programm, Fehl> {
    let q = vorsortieren(quelle)?;
    let mut deklariert: Vec<(String, W)> = Vec::new();
    let mut i = 0;
    while let Some(z) = q.get(i) {
        match &z.art {
            Art::Knoten(_) => break,
            Art::Befehl(w, rest, _) if w == "declare" => {
                let (n, a) = zuweisung(rest, "declare").map_err(|m| (z.nr, m))?;
                if deklariert.iter().any(|(k, _)| k.to_lowercase() == n.to_lowercase()) {
                    return Err((z.nr, format!("die Variable {} ist schon deklariert", n)));
                }
                let w = a.rechnen(&mut Anfang(&deklariert)).map_err(|m| (z.nr, m))?;
                deklariert.push((n, w));
            }
            _ => return Err((z.nr, "vor dem ersten Knoten (=== name) steht nur <<declare ...>>".into())),
        }
        i += 1;
    }
    let mut l = Leser { q: &q, i, befehle: Vec::new(), zeilen: Vec::new(), knoten: String::new(), antworten: 0, offen: Vec::new() };
    let mut knoten: Vec<Knoten> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut knoten_zeile: Vec<usize> = Vec::new();
    while let Some(z) = q.get(l.i) {
        let Art::Knoten(kname) = &z.art else { unreachable!("block endet nur an einem Knoten") };
        let klein = kname.to_lowercase();
        if let Some(&alt) = index.get(&klein) {
            return Err((z.nr, format!("den Knoten {} gibt es schon (Zeile {})", kname, knoten_zeile[alt])));
        }
        l.i += 1;
        l.knoten = klein.clone();
        l.antworten = 0;
        let start = l.befehle.len();
        l.block(0, false)?;
        let ende = l.dazu(Befehl::Knotenende, z.nr);
        index.insert(klein, knoten.len());
        knoten.push(Knoten { name: kname.clone(), start, ende });
        knoten_zeile.push(z.nr);
    }
    if knoten.is_empty() {
        return Err((q.last().map_or(1, |z| z.nr), "die Geschichte hat keinen Knoten (=== name)".into()));
    }
    // Spruenge aufloesen, feste Namen in visited/visits pruefen.
    for (b, nr) in std::mem::take(&mut l.offen) {
        if let Befehl::Springe(z) | Befehl::Umweg(z) = &mut l.befehle[b] {
            let k = match &*z {
                Ziel::Name(n) => *index.get(n.as_str()).ok_or_else(|| (nr, format!("den Knoten {} gibt es nicht", n)))?,
                _ => continue,
            };
            *z = Ziel::Knoten(k);
        }
    }
    for (b, befehl) in l.befehle.iter().enumerate() {
        let mut namen = Vec::new();
        let mut sieh = |a: &A| a.feste_knoten(&mut namen);
        let teile = |t: &[Teil], s: &mut dyn FnMut(&A)| t.iter().for_each(|x| if let Teil::Ausdr(a) = x { s(a) });
        match befehl {
            Befehl::Zeile { text, bed, .. } => { teile(text, &mut sieh); if let Some(a) = bed { sieh(a); } }
            Befehl::Eigener(t) => teile(t, &mut sieh),
            Befehl::Setze { wert, .. } => sieh(wert),
            Befehl::WennNicht { bed, .. } => sieh(bed),
            Befehl::Springe(Ziel::Ausdr(a)) | Befehl::Umweg(Ziel::Ausdr(a)) => sieh(a),
            Befehl::Auswahl { antworten, .. } => for a in antworten {
                teile(&a.text, &mut sieh);
                if let Some(x) = &a.bed { sieh(x); }
            },
            _ => {}
        }
        if let Some(n) = namen.into_iter().find(|n| !index.contains_key(&n.to_lowercase())) {
            return Err((l.zeilen[b], format!("den Knoten {} gibt es nicht", n)));
        }
    }
    Ok(Programm { name: name.to_string(), befehle: l.befehle, zeilen: l.zeilen, knoten, index, deklariert })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fehler(q: &str) -> String { lesen(q, "t").unwrap_err() }

    #[test]
    fn zeilen_sprecher_marken() {
        let p = lesen("=== start\nWirt: Hallo {name}! #froh #laut\nEs regnet: 3:15 Uhr.\nAlte Frau: Na?\nAchtung\\: kein Sprecher\n", "t").unwrap();
        let Befehl::Zeile { sprecher, text, marken, bed } = &p.befehle[0] else { panic!() };
        assert_eq!(sprecher, "Wirt");
        assert_eq!(marken, &["froh", "laut"]);
        assert!(bed.is_none());
        assert_eq!(text.len(), 3);
        let Befehl::Zeile { sprecher, text, .. } = &p.befehle[1] else { panic!() };
        assert_eq!(sprecher, "Es regnet");
        assert_eq!(text, &[Teil::Text("3:15 Uhr.".into())]);
        let Befehl::Zeile { sprecher, .. } = &p.befehle[2] else { panic!() };
        assert_eq!(sprecher, "Alte Frau");
        let Befehl::Zeile { sprecher, text, .. } = &p.befehle[3] else { panic!() };
        assert_eq!(sprecher, "");
        assert_eq!(text, &[Teil::Text("Achtung: kein Sprecher".into())]);
        assert_eq!(p.befehle[4], Befehl::Knotenende);
        assert_eq!(p.zeilen, vec![2, 3, 4, 5, 1]);
    }

    #[test]
    fn antworten_mit_koerper() {
        let q = "=== start\n-> Ja <<if gold > 1>> #gut\n    A: eins\n    -> innen\n        A: tief\n-> Nein <<once>>\nA: danach\n";
        let p = lesen(q, "t").unwrap();
        let Befehl::Auswahl { antworten, ende } = &p.befehle[0] else { panic!("{:?}", p.befehle) };
        assert_eq!(antworten.len(), 2);
        assert_eq!(antworten[0].marken, vec!["gut"]);
        assert!(antworten[0].bed.is_some() && !antworten[0].einmal);
        assert!(antworten[1].einmal && antworten[1].bed.is_none());
        assert_eq!((antworten[0].schluessel.as_str(), antworten[1].schluessel.as_str()), ("start#0", "start#2"));
        assert_eq!(antworten[0].ziel, 1);
        // Teil 1: Zeile, innere Auswahl (Zeile, Gehe), Gehe -- dann Teil 2.
        assert!(matches!(p.befehle[1], Befehl::Zeile { .. }));
        assert!(matches!(p.befehle[2], Befehl::Auswahl { .. }));
        assert_eq!(antworten[1].ziel, 6);
        assert_eq!(p.befehle[*ende], Befehl::Zeile { sprecher: "A".into(), text: vec![Teil::Text("danach".into())], marken: vec![], bed: None });
        assert_eq!(p.befehle[5], Befehl::Gehe(*ende));
        assert_eq!(p.befehle[6], Befehl::Gehe(*ende));
    }

    #[test]
    fn wenn_sonst() {
        let q = "<<declare a = 2>>\n<<declare b = a * 3>>\n=== start\n<<if a > 1>>\nx\n<<elseif a = 1>>\ny\n<<else>>\nz\n<<endif>>\nw\n";
        let p = lesen(q, "t").unwrap();
        assert_eq!(p.deklariert, vec![("a".to_string(), W::Ganz(2)), ("b".to_string(), W::Ganz(6))]);
        assert!(matches!(p.befehle[0], Befehl::WennNicht { ziel: 3, .. }));
        assert_eq!(p.befehle[2], Befehl::Gehe(7));
        assert!(matches!(p.befehle[3], Befehl::WennNicht { ziel: 6, .. }));
        assert_eq!(p.befehle[5], Befehl::Gehe(7));
        assert!(matches!(&p.befehle[7], Befehl::Zeile { .. }));
        assert_eq!(p.befehle[8], Befehl::Knotenende);
    }

    #[test]
    fn spruenge_und_eigene_befehle() {
        let q = "=== Start\n<<jump Wald>>\n<<detour {ziel}>>\n<<play \"tuer auf.wav\" {gold}>>\n<<return>>\n<<stop>>\n=== wald\n";
        let p = lesen(q, "t").unwrap();
        assert_eq!(p.befehle[0], Befehl::Springe(Ziel::Knoten(1)));
        assert!(matches!(p.befehle[1], Befehl::Umweg(Ziel::Ausdr(A::Var(_)))));
        assert!(matches!(&p.befehle[2], Befehl::Eigener(t) if t.len() == 2));
        assert_eq!(p.befehle[3], Befehl::Zurueck);
        assert_eq!(p.befehle[4], Befehl::Halt);
        assert_eq!(p.index.get("start"), Some(&0));
        assert_eq!(p.knoten[1], Knoten { name: "wald".into(), start: 6, ende: 6 });
        assert_eq!(p.knoten_von(3), Some(0));
    }

    #[test]
    fn lesefehler_mit_zeile() {
        assert_eq!(fehler("Hallo\n=== start\n"), "t:1: vor dem ersten Knoten (=== name) steht nur <<declare ...>>");
        assert_eq!(fehler("// nur\n"), "t:1: die Geschichte hat keinen Knoten (=== name)");
        assert_eq!(fehler("=== a b\n"), "t:1: ein Knoten braucht einen Namen aus Buchstaben, Ziffern und _: 'a b'");
        assert_eq!(fehler("=== a\n=== A\n"), "t:2: den Knoten A gibt es schon (Zeile 1)");
        assert_eq!(fehler("=== a\n<<jump b>>\n"), "t:2: den Knoten b gibt es nicht");
        assert_eq!(fehler("=== a\nx <<if visited(\"c\")>>\n"), "t:2: den Knoten c gibt es nicht");
        assert_eq!(fehler("=== a\n<<if x>>\nx\n"), "t:2: zu diesem <<if>> fehlt <<endif>>");
        assert_eq!(fehler("=== a\n<<endif>>\n"), "t:2: <<endif>> ohne <<if>>");
        assert_eq!(fehler("=== a\n<<if x>>\n<<else>>\n<<else>>\n<<endif>>\n"), "t:4: <<else>> nach <<else>>");
        assert_eq!(fehler("=== a\nHallo {x\n"), "t:2: { ohne }");
        assert_eq!(fehler("=== a\nHallo } da\n"), "t:2: } ohne {");
        assert_eq!(fehler("=== a\nHallo <<wait>> da\n"), "t:2: <<...>> steht in einer Zeile nur am Ende (if, once) -- \\<< fuer << im Text");
        assert_eq!(fehler("=== a\nHallo <<once>>\n"), "t:2: am Ende einer Zeile geht nur <<if ...>>, nicht <<once>>");
        assert_eq!(fehler("=== a\n-> Ja <<wait>>\n"), "t:2: am Ende einer Antwort geht nur <<if ...>> oder <<once>>, nicht <<wait>>");
        assert_eq!(fehler("=== a\n-> <<once>>\n"), "t:2: eine Antwort ohne Text");
        assert_eq!(fehler("=== a\n<<set 2 = 3>>\n"), "t:2: <<set>>: '2' ist kein Name");
        assert_eq!(fehler("=== a\n<<set x 3>>\n"), "t:2: <<set name = wert>> -- es fehlt =");
        assert_eq!(fehler("=== a\n<<declare x = 1>>\n"), "t:2: <<declare>> steht vor dem ersten Knoten");
        assert_eq!(fehler("<<declare x = 1>>\n<<declare X = 2>>\n=== a\n"), "t:2: die Variable X ist schon deklariert");
        assert_eq!(fehler("<<declare x = y>>\n=== a\n"), "t:1: die Variable y gibt es nicht");
        assert_eq!(fehler("=== a\n<<jump a b>>\n"), "t:2: <<jump>> braucht den Namen eines Knotens, nicht 'a b'");
        assert_eq!(fehler("=== a\n<<stop jetzt>>\n"), "t:2: <<stop>> nimmt nichts dazu");
        assert_eq!(fehler("=== a\n<<once>>\n"), "t:2: <<once>> gehoert ans Ende einer Antwort (-> Text <<once>>)");
    }

    #[test]
    fn masken_und_einzug() {
        let p = lesen("\u{feff}=== a\r\n\tX: Preis \\{5\\} \\#1 \\<<neu>>\r\n", "t").unwrap();
        let Befehl::Zeile { sprecher, text, marken, .. } = &p.befehle[0] else { panic!() };
        assert_eq!(sprecher, "X");
        assert!(marken.is_empty());
        assert_eq!(text, &[Teil::Text("Preis {5} #1 <<neu>>".into())]);
    }
}
