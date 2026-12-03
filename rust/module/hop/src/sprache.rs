//! Die `.hop`-Datei: Koepfe ohne Einzug (`hero`, `item`, `mark`,
//! `platform`, `level`, `tile`), darunter eingerueckt ihre Zeilen. Ein Level
//! traegt seine Karte als Zeichen.

use std::collections::HashMap;

use crate::figur::Werte;
use crate::welt::{Art, Fahrt, Kachel, Sorte, ARTEN, JE_SEKUNDE};

/// Hoechstens so viele Kacheln hat ein Level.
pub const MAX_KACHELN: usize = 4_000_000;
pub const MAX_KACHEL: i64 = 256;

#[derive(Clone, Debug, PartialEq)]
pub enum W {
    Bool(bool),
    Ganz(i64),
    Zahl(f64),
    Text(String),
}

/// Ein `item`, `mark` oder `platform` der Datei.
#[derive(Clone, Debug)]
pub struct Bau {
    pub name: String,
    pub sorte: Sorte,
    pub gross: (i32, i32),
    pub gibt: Option<(String, i64)>,
    pub speicher: bool,
    pub steg: bool,
    pub fahrt: Option<Fahrt>,
    pub werte: Vec<(String, W)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Was { Kachel(Art), Ding(usize) }

#[derive(Clone, Debug, Default)]
pub struct Level {
    pub name: String,
    pub titel: String,
    /// Zeile des Kopfs.
    zeile: usize,
    pub zeichen: HashMap<char, Was>,
    /// (Zeile der Datei, Text)
    reihen: Vec<(usize, String)>,
}

/// Ein fertiges Level, aus der Datei, aus Tiled oder aus einem Feld.
#[derive(Clone, Debug, Default)]
pub struct Karte {
    pub name: String,
    pub titel: String,
    pub breite: i32,
    pub hoehe: i32,
    pub t: i32,
    pub kacheln: Vec<Kachel>,
    /// Mitte der Fuesse.
    pub start: (i32, i32),
    /// (Bau, x, y, Breite, Hoehe)
    pub dinge: Vec<(usize, i32, i32, i32, i32)>,
}

#[derive(Clone, Debug)]
pub struct Katalog {
    /// Datei oder Name fuer Fehlerorte.
    pub name: String,
    pub t: i32,
    pub werte: Werte,
    pub gross: (i32, i32),
    pub bauten: Vec<Bau>,
    pub levels: Vec<Level>,
}

/// Ein Lesefehler: (Zeile, Satz).
type Fehl = (usize, String);

fn ohne_kommentar(z: &str) -> &str {
    let mut in_text = false;
    let b = z.as_bytes();
    for i in 0..b.len() {
        if b[i] == b'"' { in_text = !in_text; }
        if !in_text && b[i] == b'/' && b.get(i + 1) == Some(&b'/') { return &z[..i]; }
    }
    z
}

/// Woerter; `"..."` bleibt ein Wort (mit fuehrendem `"`), `=` steht allein.
fn woerter(z: &str) -> Result<Vec<String>, String> {
    let mut aus: Vec<String> = vec![];
    let mut it = z.chars().peekable();
    while let Some(&c) = it.peek() {
        if c.is_whitespace() { it.next(); continue; }
        let mut s = String::new();
        if c == '"' {
            s.push(c);
            it.next();
            loop {
                match it.next() {
                    Some('"') => break,
                    Some(c) => s.push(c),
                    None => return Err("ein Text in \"...\" endet nicht".into()),
                }
            }
        } else {
            while let Some(&c) = it.peek() {
                if c.is_whitespace() || c == '"' || (c == '=' && !s.is_empty()) { break; }
                s.push(c);
                it.next();
                if c == '=' { break; }
            }
        }
        aus.push(s);
    }
    Ok(aus)
}

pub fn ist_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|c| c.is_alphabetic() || c == '_') && c.all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

fn zahl(w: &[String], i: usize, was: &str) -> Result<f64, String> {
    let s = w.get(i).ok_or_else(|| format!("{}: es fehlt eine Zahl", was))?;
    match s.parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(x),
        _ => Err(format!("{}: hier steht '{}' statt einer Zahl", was, s)),
    }
}

fn ganz(w: &[String], i: usize, was: &str, von: i64, bis: i64) -> Result<i64, String> {
    let x = zahl(w, i, was)?;
    if x.fract() != 0.0 || x < von as f64 || x > bis as f64 {
        return Err(format!("{} braucht eine ganze Zahl von {} bis {}, nicht {}", was, von, bis, x));
    }
    Ok(x as i64)
}

fn ende(w: &[String], n: usize) -> Result<(), String> {
    match w.get(n) { Some(s) => Err(format!("am Ende steht noch '{}'", s.trim_start_matches('"'))), None => Ok(()) }
}

fn wert(w: &[String], i: usize) -> Result<W, String> {
    let s = w.get(i).map(|s| s.as_str()).unwrap_or("");
    if let Some(t) = s.strip_prefix('"') { return Ok(W::Text(t.into())); }
    match s {
        "true" => return Ok(W::Bool(true)),
        "false" => return Ok(W::Bool(false)),
        _ => {}
    }
    if let Ok(n) = s.parse::<i64>() { return Ok(W::Ganz(n)); }
    match s.parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(W::Zahl(x)),
        _ => Err(format!("ein Wert ist eine Zahl, \"Text\", true oder false, nicht '{}'", s)),
    }
}

fn groesse(w: &[String]) -> Result<(i32, i32), String> {
    let g = (ganz(w, 1, "size", 1, 4096)? as i32, ganz(w, 2, "size", 1, 4096)? as i32);
    ende(w, 3)?;
    Ok(g)
}

enum Kopf { Kachel, Held, Bau(usize), Level(usize) }

pub fn lesen(quelle: &str, name: &str) -> Result<Katalog, String> {
    lesen_(quelle, name).map_err(|(z, s)| if z > 0 { format!("{}:{}: {}", name, z, s) } else { format!("{}: {}", name, s) })
}

fn lesen_(quelle: &str, name: &str) -> Result<Katalog, Fehl> {
    let mut k = Katalog { name: name.into(), t: 16, werte: Werte::default(), gross: (12, 22), bauten: vec![], levels: vec![] };
    // Zeichen eines Levels: (Level, Zeichen, Name, Zeile) -- aufgeloest, wenn alles gelesen ist.
    let mut offen: Vec<(usize, char, String, usize)> = vec![];
    let mut kopf: Option<Kopf> = None;
    let mut held = false;
    let mut karte: Option<usize> = None; // Einzug der Zeile `map`
    for (nr, roh) in quelle.trim_start_matches('\u{feff}').lines().enumerate() {
        let nr = nr + 1;
        let einzug = roh.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        // In der Karte ist / eine Schraege und kein Kommentar.
        if let (Some(e), Some(Kopf::Level(l))) = (karte, &kopf) {
            let t = roh.trim();
            if !t.is_empty() && einzug > e {
                if t.contains(char::is_whitespace) {
                    return Err((nr, "in der Karte steht ein Leerzeichen (leer ist .)".into()));
                }
                k.levels[*l].reihen.push((nr, t.into()));
                continue;
            }
            karte = None;
        }
        let z = ohne_kommentar(roh);
        if z.trim().is_empty() { continue; }
        let w = woerter(z).map_err(|s| (nr, s))?;
        let f = |s: String| (nr, s);
        if einzug == 0 {
            kopf = Some(kopf_lesen(&mut k, &w, nr, &mut held).map_err(f)?);
            continue;
        }
        match &kopf {
            Some(Kopf::Kachel) => return Err((nr, "unter tile steht nichts".into())),
            None => return Err((nr, "vor der ersten eingerueckten Zeile fehlt hero, item, mark, platform oder level".into())),
            Some(Kopf::Held) => held_zeile(&mut k, &w).map_err(f)?,
            Some(Kopf::Bau(i)) => bau_zeile(&mut k.bauten[*i], &w).map_err(f)?,
            Some(Kopf::Level(i)) => {
                if w[0] == "map" {
                    ende(&w, 1).map_err(f)?;
                    if !k.levels[*i].reihen.is_empty() { return Err((nr, "map steht schon da".into())); }
                    karte = Some(einzug);
                    continue;
                }
                let mut c = w[0].chars();
                let (Some(z), None) = (c.next(), c.next()) else {
                    return Err((nr, format!("ein Level kennt map und einzelne Zeichen (o = name), nicht '{}'", w[0])));
                };
                if w.get(1).map(|s| s.as_str()) != Some("=") { return Err((nr, format!("{} steht hier ohne =", z))); }
                let Some(n) = w.get(2) else { return Err((nr, format!("{}: es fehlt ein Name", z))) };
                ende(&w, 3).map_err(f)?;
                if z == '@' { return Err((nr, "@ ist der Start der Figur".into())); }
                offen.push((*i, z, n.clone(), nr));
            }
        }
    }
    for (l, z, n, nr) in offen {
        let was = match (Art::aus(&n), k.bauten.iter().position(|b| gleich(&b.name, &n))) {
            (Some(a), _) => Was::Kachel(a),
            (_, Some(i)) => Was::Ding(i),
            _ => return Err((nr, format!("'{}' ist weder eine Kachelart noch ein item, mark oder platform", n))),
        };
        if k.levels[l].zeichen.insert(z, was).is_some() { return Err((nr, format!("{} steht schon da", z))); }
    }
    // Jede Karte einmal bauen: ein Fehler faellt beim Laden auf, nicht im dritten Level.
    for i in 0..k.levels.len() { karte_bauen_(&k, i)?; }
    Ok(k)
}

pub fn gleich(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }

fn kopf_lesen(k: &mut Katalog, w: &[String], nr: usize, held: &mut bool) -> Result<Kopf, String> {
    let sorte = match w[0].as_str() {
        "tile" => {
            let t = ganz(w, 1, "tile", 4, MAX_KACHEL)?;
            ende(w, 2)?;
            if t % 2 != 0 { return Err(format!("tile braucht eine gerade Zahl, nicht {}", t)); }
            k.t = t as i32;
            return Ok(Kopf::Kachel);
        }
        "hero" => {
            ende(w, 1)?;
            if *held { return Err("hero steht schon da".into()); }
            *held = true;
            return Ok(Kopf::Held);
        }
        "level" => None,
        "item" => Some(Sorte::Gegenstand),
        "mark" => Some(Sorte::Marke),
        "platform" => Some(Sorte::Plattform),
        s => return Err(format!("ohne Einzug steht tile, hero, item, mark, platform oder level, nicht '{}'", s)),
    };
    let name = w.get(1).ok_or_else(|| format!("{}: es fehlt ein Name", w[0]))?;
    if !ist_name(name) { return Err(format!("{}: hier steht '{}' statt eines Namens", w[0], name.trim_start_matches('"'))); }
    let Some(sorte) = sorte else {
        let titel = match w.get(2) {
            Some(t) if t.starts_with('"') => t[1..].to_string(),
            Some(t) => return Err(format!("am Ende steht noch '{}'", t)),
            None => name.clone(),
        };
        ende(w, 3)?;
        if k.levels.iter().any(|l| gleich(&l.name, name)) { return Err(format!("level {} gibt es schon", name)); }
        k.levels.push(Level { name: name.clone(), titel, zeile: nr, ..Default::default() });
        return Ok(Kopf::Level(k.levels.len() - 1));
    };
    ende(w, 2)?;
    if Art::aus(name).is_some() { return Err(format!("{} ist schon eine Kachelart", name)); }
    if k.bauten.iter().any(|b| gleich(&b.name, name)) { return Err(format!("{} gibt es schon", name)); }
    let gross = match sorte { Sorte::Gegenstand => (10, 10), Sorte::Marke => (16, 16), Sorte::Plattform => (32, 8) };
    k.bauten.push(Bau { name: name.clone(), sorte, gross, gibt: None, speicher: false, steg: false, fahrt: None, werte: vec![] });
    Ok(Kopf::Bau(k.bauten.len() - 1))
}

fn held_zeile(k: &mut Katalog, w: &[String]) -> Result<(), String> {
    if w[0] == "size" { k.gross = groesse(w)?; return Ok(()); }
    let x = if Werte::NAMEN.contains(&w[0].as_str()) { zahl(w, 1, &w[0])? } else { 0.0 };
    match k.werte.setzen(&w[0], x) {
        None => Err(format!("{} kennt '{}' nicht -- es gibt {}", "hero", w[0], format!("size, {}", Werte::NAMEN.join(", ")))),
        Some(Err((a, b))) => Err(format!("{} muss {} bis {} sein, nicht {}", w[0], a, b, x)),
        Some(Ok(())) => ende(w, 2),
    }
}

fn bau_zeile(b: &mut Bau, w: &[String]) -> Result<(), String> {
    if w.get(1).map(|s| s.as_str()) == Some("=") {
        if !ist_name(&w[0]) { return Err(format!("hier steht '{}' statt eines Namens", w[0])); }
        if b.werte.iter().any(|(n, _)| gleich(n, &w[0])) { return Err(format!("{} steht schon da", w[0])); }
        b.werte.push((w[0].clone(), wert(w, 2)?));
        return ende(w, 3);
    }
    match (b.sorte, w[0].as_str()) {
        (_, "size") => { b.gross = groesse(w)?; Ok(()) }
        (Sorte::Gegenstand, "gives") => {
            let n = w.get(1).filter(|n| ist_name(n)).ok_or("gives: es fehlt ein Name")?;
            let menge = if w.len() > 2 { ganz(w, 2, "gives", -1_000_000, 1_000_000)? } else { 1 };
            b.gibt = Some((n.clone(), menge));
            ende(w, 3)
        }
        (Sorte::Marke, "checkpoint") => { b.speicher = true; ende(w, 1) }
        (Sorte::Plattform, "bridge") => { b.steg = true; ende(w, 1) }
        (Sorte::Plattform, "move") => {
            let (x, y) = (ganz(w, 1, "move", -100_000, 100_000)?, ganz(w, 2, "move", -100_000, 100_000)?);
            let f = fahrt(b);
            (f.dx, f.dy) = (x as f64, y as f64);
            ende(w, 3)
        }
        (Sorte::Plattform, "time") => { fahrt(b).dauer = ganz(w, 1, "time", 10, 1_000_000)? as f64 / 1000.0 * JE_SEKUNDE; ende(w, 2) }
        (Sorte::Plattform, "wait") => { fahrt(b).pause = ganz(w, 1, "wait", 0, 1_000_000)? as f64 / 1000.0 * JE_SEKUNDE; ende(w, 2) }
        (s, n) => {
            let (a, g) = match s {
                Sorte::Gegenstand => ("item", "size, gives und name = wert"),
                Sorte::Marke => ("mark", "size, checkpoint und name = wert"),
                Sorte::Plattform => ("platform", "size, move, time, wait, bridge und name = wert"),
            };
            Err(format!("{} kennt '{}' nicht -- es gibt {}", a, n, g))
        }
    }
}

fn fahrt(b: &mut Bau) -> &mut Fahrt {
    b.fahrt.get_or_insert(Fahrt { dx: 0.0, dy: 0.0, dauer: 2.0 * JE_SEKUNDE, pause: 0.0 })
}

impl Katalog {
    pub fn level(&self, name: &str) -> Result<usize, String> {
        self.levels.iter().position(|l| gleich(&l.name, name)).ok_or_else(|| format!("das Level {} gibt es nicht", name))
    }

    /// Wo ein Ding steht, dessen Zeichen in dieser Kachel liegt: eine
    /// Plattform ab der Ecke, alles andere mit den Fuessen auf dem Boden.
    fn stelle(&self, bau: usize, tx: i32, ty: i32) -> (usize, i32, i32, i32, i32) {
        let (b, t) = (&self.bauten[bau], self.t);
        let (w, h) = b.gross;
        if b.sorte == Sorte::Plattform { (bau, tx * t, ty * t, w, h) } else { (bau, tx * t + t / 2 - w / 2, (ty + 1) * t - h, w, h) }
    }

    /// Ein Level aus Zeichenreihen; `wie` gibt die eigenen Zeichen.
    pub fn aus_reihen(&self, name: &str, titel: &str, reihen: &[(usize, String)], wie: Option<usize>) -> Result<Karte, Fehl> {
        let erste = reihen.first().map_or(0, |r| r.0);
        if reihen.is_empty() { return Err((0, format!("das Level {} hat keine Karte", name))); }
        let breite = reihen.iter().map(|r| r.1.chars().count()).max().unwrap_or(0);
        if breite == 0 || breite * reihen.len() > MAX_KACHELN {
            return Err((erste, format!("die Karte hat {} x {} Kacheln, hoechstens {} sind moeglich", breite, reihen.len(), MAX_KACHELN)));
        }
        let mut k = Karte { name: name.into(), titel: titel.into(), breite: breite as i32, hoehe: reihen.len() as i32, t: self.t, ..Default::default() };
        let mut start = None;
        for (ty, (nr, r)) in reihen.iter().enumerate() {
            let mut z = r.chars();
            for tx in 0..breite {
                let c = z.next().unwrap_or('.');
                let was = wie.and_then(|l| self.levels[l].zeichen.get(&c).copied())
                    .or_else(|| ARTEN.iter().find(|a| a.2 == c && c != '\0').map(|a| Was::Kachel(a.1)));
                let mut art = Art::Leer;
                match was {
                    Some(Was::Kachel(a)) => art = a,
                    Some(Was::Ding(b)) => k.dinge.push(self.stelle(b, tx as i32, ty as i32)),
                    None if c == '@' => {
                        if start.is_some() { return Err((*nr, "@ steht schon da".into())); }
                        start = Some((tx as i32 * self.t + self.t / 2, (ty as i32 + 1) * self.t));
                    }
                    None => return Err((*nr, format!("das Zeichen '{}' kennt das Level nicht", c))),
                }
                let mut kachel = Kachel { art, bild: if art == Art::Leer { 0 } else { c as i64 } };
                // Ein Ding im Becken steht im Wasser und nicht in einem Loch darin.
                if !matches!(was, Some(Was::Kachel(_))) {
                    let i = k.kacheln.len();
                    let nass = |j: Option<usize>| j.map(|j| k.kacheln[j]).filter(|k| k.art == Art::Wasser);
                    let links = if tx > 0 { i.checked_sub(1) } else { None };
                    if let Some(w) = nass(links).or(nass(i.checked_sub(breite))) { kachel = w; }
                }
                k.kacheln.push(kachel);
            }
        }
        k.start = start.ok_or((erste, "es fehlt der Start der Figur (@)".to_string()))?;
        Ok(k)
    }
}

fn karte_bauen_(k: &Katalog, i: usize) -> Result<Karte, Fehl> {
    let l = &k.levels[i];
    k.aus_reihen(&l.name, &l.titel, &l.reihen, Some(i)).map_err(|(z, s)| (if z == 0 { l.zeile } else { z }, s))
}

pub fn karte_bauen(k: &Katalog, i: usize) -> Result<Karte, String> {
    karte_bauen_(k, i).map_err(|(z, s)| format!("{}:{}: {}", k.name, z, s))
}
