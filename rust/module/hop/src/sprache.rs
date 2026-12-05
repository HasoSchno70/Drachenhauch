//! Die `.hop`-Datei: Koepfe ohne Einzug (`hero`, `item`, `enemy`, `level`
//! ...), darunter eingerueckt ihre Zeilen. Ein Level traegt seine Karte als
//! Zeichen.

use std::collections::HashMap;

use crate::figur::Werte;
use crate::kamera::Raum;
use crate::kraft::{Dauer, Kraft};
use crate::welt::{Art, Fahrt, glatt, Kachel, Sorte, Takt, ARTEN, JE_SEKUNDE};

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

/// Wie eine Marke ihre Tueren schaltet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Schalt { Auf, Um, Halten }

/// Ein Ding der Datei: `item`, `mark`, `platform`, `enemy`, `shot`, `door`,
/// `block`, `crate` oder `rope`. Zeiten zaehlen Schritte.
#[derive(Clone, Debug, Default)]
pub struct Bau {
    pub name: String,
    pub sorte: Sorte,
    pub gross: (i32, i32),
    pub gibt: Option<(String, i64)>,
    // item: heilt, schuetzt (Sekunden) und staerkt
    pub heilt: i64,
    pub schutz: f64,
    pub kraefte: Vec<Kraft>,
    /// item: ein Reittier statt etwas zum Aufsammeln.
    pub reitet: bool,
    pub speicher: bool,
    pub steg: bool,
    /// platform, door, block, crate: wie glatt es darauf ist.
    pub glatt: u8,
    pub fahrt: Option<Fahrt>,
    /// platform: im Wechsel fest und durchlaessig.
    pub takt: Option<Takt>,
    /// platform: so viele Schritte nach dem Betreten faellt sie.
    pub faellt: Option<u32>,
    /// platform: eine Wippe, die so weit kippt (Grad) und dafuer so viele Schritte braucht.
    pub kippt: Option<(f64, u32)>,
    pub werte: Vec<(String, W)>,
    // mark
    pub feder: f64,
    /// Damit schleudert sie die Figur (Pixel je Sekunde).
    pub wurf: (f64, f64),
    /// Eine Kanone: so schiesst sie die Figur hinaus, und nach wie vielen Sekunden (0 = auf Sprung).
    pub kanone: Option<(f64, f64, f64)>,
    /// Durch eine Roehre (`leads`) dauert es so viele Sekunden.
    pub rohr: f64,
    pub wind: (f64, f64),
    /// Hier holt die Figur Luft.
    pub luft: bool,
    pub schaltet: Option<(Schalt, usize)>,
    /// So viele Schritte gilt das, 0 = fuer immer.
    pub frist: u32,
    /// Zu welchem Ding sie fuehrt, und mit welcher Taste (-1 hoch, 1 runter, 0 von selbst).
    pub leitet: Option<(usize, i32)>,
    // enemy
    pub k: Werte,
    pub geht: bool,
    pub kante: bool,
    pub fliegt: bool,
    pub kriecht: bool,
    /// Andere Gegner am Boden stehen ihm im Weg.
    pub stoesst: bool,
    pub frei: bool,
    pub huepft: u32,
    pub jagt: i32,
    /// Auf und ab: Pixel und Dauer.
    pub welle: (f64, f64),
    /// Womit, alle wie viele Schritte und wie viele auf einmal.
    pub schiesst: Option<(usize, u32, i32)>,
    /// Wen er ruft, alle wie viele Schritte und wie viele hoechstens.
    pub ruft: Option<(usize, u32, usize)>,
    /// Was aus ihm wird, wenn er nur noch so viel Leben hat.
    pub phase: Option<(usize, i64)>,
    pub tritt: i64,
    /// Nach einem Tritt: wie schnell sein Panzer rutscht, wie lange er darin bleibt
    /// und an wie vielen Waenden er umkehrt, bevor er liegen bleibt.
    pub panzer: Option<(f64, u32, u32)>,
    /// enemy, shot
    pub schaden: i64,
    // shot
    pub tempo: f64,
    pub schwere: f64,
    pub dauer: u32,
    pub zielt: bool,
    pub freund: bool,
    // door
    pub schluessel: Option<(String, i64)>,
    pub offen: bool,
    // crate
    pub schwer: bool,
    // block
    pub kopf: bool,
    pub hieb: bool,
    pub bricht: u32,
    /// enemy, block
    pub laesst: Option<usize>,
    /// item, enemy, block, platform
    pub zurueck: u32,
}

impl Bau {
    fn neu(name: &str, sorte: Sorte, t: i32) -> Bau {
        let gross = match sorte {
            Sorte::Gegenstand => (10, 10),
            Sorte::Marke | Sorte::Gegner => (16, 16),
            Sorte::Plattform => (32, 8),
            Sorte::Schuss => (6, 6),
            Sorte::Tuer => (t, 2 * t),
            Sorte::Block | Sorte::Kiste => (t, t),
            Sorte::Seil => (4, 64),
        };
        let k = Werte { speed: 40.0, jump_height: 32.0, safe: 250.0, ..Default::default() };
        Bau {
            name: name.into(), sorte, gross, k, tritt: 1, schaden: 1, tempo: 160.0, dauer: schritte(4000), ..Default::default()
        }
    }
}

/// Millisekunden als Schritte, mindestens einer.
fn schritte(ms: i64) -> u32 { ((ms as f64 / 1000.0 * JE_SEKUNDE).round() as u32).max(1) }

/// Ein Name, der auf ein anderes Ding zeigt; aufgeloest am Ende der Datei.
enum Zeigt { Schaltet(Schalt), Schiesst(u32, i32), Ruft(u32, usize), Phase(i64), Laesst, Leitet(i32), Held(f64, Option<String>), Streut(u32), Haken(i32) }
struct Verweis { von: usize, wie: Zeigt, name: String, zeile: usize }

/// Die Koepfe der Dinge und was darunter stehen darf.
const KOEPFE: [(&str, Sorte, &str); 9] = [
    ("item", Sorte::Gegenstand, "size, gives, heals, safe, boost, ride, back"),
    ("mark", Sorte::Marke, "size, checkpoint, air, bounce, launch, wind, opens, toggles, holds, leads"),
    ("platform", Sorte::Plattform, "size, move, loop, time, wait, bridge, grip, blink, falls, tilt, back"),
    ("enemy", Sorte::Gegner, "size, walk, edge, crawl, hop, chase, fly, move, loop, time, wait, wave, shoot, calls, phase, stomp, shell, damage, drops, back, free"),
    ("shot", Sorte::Schuss, "size, speed, gravity, damage, time, aim, friendly"),
    ("door", Sorte::Tuer, "size, key, open, grip"),
    ("block", Sorte::Block, "size, head, hit, step, bridge, grip, drops, back"),
    ("crate", Sorte::Kiste, "size, heavy, grip"),
    ("rope", Sorte::Seil, "length"),
];

impl Sorte {
    /// Wie sie in der Datei heisst.
    pub fn kopf(self) -> &'static str { KOEPFE.iter().find(|k| k.1 == self).map_or("", |k| k.0) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Was { Kachel(Art, u8), Ding(usize) }

#[derive(Clone, Debug, Default)]
pub struct Level {
    pub name: String,
    pub titel: String,
    /// Zeile des Kopfs.
    zeile: usize,
    pub zeichen: HashMap<char, Was>,
    /// (Zeile der Datei, Text)
    reihen: Vec<(usize, String)>,
    /// (Zeile der Datei, Raum in Kacheln)
    raeume: Vec<(usize, Raum)>,
    geheim: Vec<(usize, Raum)>,
    /// (Zeile, Quadrat in Kacheln, Tempo)
    loopings: Vec<(usize, Raum, f64)>,
    treibt: (f64, f64),
    /// (Zeile, von, nach in Kachelreihen, Schritte, hin und her)
    flut: Option<(usize, i32, i32, u32, bool)>,
    /// (Zeile, Nabe in Kacheln, Halbmesser, ms je Umdrehung, Gondeln, Name)
    raeder: Vec<(usize, (i32, i32), i32, i64, u32, String)>,
    werte: Vec<(String, W)>,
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
    /// Was die Kamera nicht verlaesst, solange die Figur darin ist.
    pub raeume: Vec<Raum>,
    /// Was verdeckt ist, bis jemand hineingeht.
    pub geheim: Vec<Raum>,
    /// Loopings in Pixeln, und wie schnell man unten sein muss, um herumzukommen.
    pub loopings: Vec<(Raum, f64)>,
    /// So schnell faehrt die Kamera von selbst (Pixel je Sekunde).
    pub treibt: (f64, f64),
    /// Der Wasserspiegel: von, nach (Pixel), Schritte, hin und her.
    pub flut: Option<(i32, i32, u32, bool)>,
    /// Je Gondel eines Riesenrads: ihr Bau und ihr Rad.
    pub raeder: Vec<(usize, crate::rad::Rad)>,
    /// Eigene Werte des Levels.
    pub werte: Vec<(String, W)>,
}

#[derive(Clone, Debug)]
pub struct Katalog {
    /// Datei oder Name fuer Fehlerorte.
    pub name: String,
    pub t: i32,
    pub werte: Werte,
    pub gross: (i32, i32),
    /// Womit die Figur schiesst, die Pause danach (Sekunden) und der Zaehler, den es kostet.
    pub schuss: Option<(usize, f64, Option<String>)>,
    /// Was die Figur bei einem Treffer verliert: der Gegenstand, der den Zaehler
    /// gibt, und wie viele davon hoechstens umherfliegen.
    pub streut: Option<(usize, u32)>,
    /// Das Seil des Enterhakens und wie weit er reicht (Pixel).
    pub haken: Option<(usize, i32)>,
    pub bauten: Vec<Bau>,
    pub levels: Vec<Level>,
    pub welten: Vec<crate::weltkarte::Weltkarte>,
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

/// Wie gut es haelt, 0 bis 1; liefert, wie glatt das ist.
fn halt(w: &[String], i: usize) -> Result<u8, String> {
    match zahl(w, i, "grip")? {
        x if (0.0..=1.0).contains(&x) => Ok(glatt(x)),
        x => Err(format!("{} muss {} bis {} sein, nicht {}", "grip", 0, 1, x)),
    }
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

enum Kopf { Kachel, Held, Bau(usize), Level(usize), Welt(usize) }

pub fn lesen(quelle: &str, name: &str) -> Result<Katalog, String> {
    lesen_(quelle, name).map_err(|(z, s)| if z > 0 { format!("{}:{}: {}", name, z, s) } else { format!("{}: {}", name, s) })
}

fn lesen_(quelle: &str, name: &str) -> Result<Katalog, Fehl> {
    let mut k = Katalog { name: name.into(), t: 16, werte: Werte::default(), gross: (12, 22), schuss: None, streut: None, haken: None, bauten: vec![], levels: vec![], welten: vec![] };
    // Zeichen eines Levels: (Level, Zeichen, Name, Zeile) -- aufgeloest, wenn alles gelesen ist.
    let mut offen: Vec<(usize, char, String, Option<u8>, usize)> = vec![];
    let mut verweise: Vec<Verweis> = vec![];
    let mut kopf: Option<Kopf> = None;
    let mut held = false;
    let mut karte: Option<usize> = None; // Einzug der Zeile `map`
    for (nr, roh) in quelle.trim_start_matches('\u{feff}').lines().enumerate() {
        let nr = nr + 1;
        let einzug = roh.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        // In der Karte ist / eine Schraege und kein Kommentar.
        if let (Some(e), Some(Kopf::Level(_) | Kopf::Welt(_))) = (karte, &kopf) {
            let t = roh.trim();
            if !t.is_empty() && einzug > e {
                if t.contains(char::is_whitespace) {
                    return Err((nr, "in der Karte steht ein Leerzeichen (leer ist .)".into()));
                }
                match &kopf {
                    Some(Kopf::Welt(i)) => k.welten[*i].reihen.push((nr, t.into())),
                    Some(Kopf::Level(l)) => k.levels[*l].reihen.push((nr, t.into())),
                    _ => {}
                }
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
            None => return Err((nr, "vor der ersten eingerueckten Zeile fehlt ein Kopf (hero, item, level ...)".into())),
            Some(Kopf::Held) => {
                let wie = held_zeile(&mut k, &w).map_err(f)?;
                if let Some(wie) = wie { verweise.push(Verweis { von: 0, wie, name: w[1].clone(), zeile: nr }); }
            }
            Some(Kopf::Bau(i)) => {
                let wie = bau_zeile(&mut k.bauten[*i], &w).map_err(f)?;
                if let Some(wie) = wie { verweise.push(Verweis { von: *i, wie, name: w[1].clone(), zeile: nr }); }
            }
            Some(Kopf::Welt(i)) => {
                let welt = &mut k.welten[*i];
                if w[0] == "map" {
                    ende(&w, 1).map_err(f)?;
                    if !welt.reihen.is_empty() { return Err((nr, "map steht schon da".into())); }
                    karte = Some(einzug);
                    continue;
                }
                let mut c = w[0].chars();
                let (Some(z), None, Some("=")) = (c.next(), c.next(), w.get(1).map(|s| s.as_str())) else {
                    return Err((nr, format!("eine Weltkarte kennt map und Zeichen fuer Level (o = level), nicht '{}'", w[0])));
                };
                let Some(n) = w.get(2) else { return Err((nr, format!("{}: es fehlt ein Level", z))) };
                ende(&w, 3).map_err(f)?;
                if welt.zeichen.iter().any(|x| x.0 == z) { return Err((nr, format!("{} steht schon da", z))); }
                welt.zeichen.push((z, n.clone(), nr));
            }
            Some(Kopf::Level(i)) => {
                if w[0] == "map" {
                    ende(&w, 1).map_err(f)?;
                    if !k.levels[*i].reihen.is_empty() { return Err((nr, "map steht schon da".into())); }
                    karte = Some(einzug);
                    continue;
                }
                if w[0] == "scroll" {
                    let z = |i: usize| ganz(&w, i, "scroll", -2000, 2000).map(|n| n as f64).map_err(f);
                    k.levels[*i].treibt = (z(1)?, if w.len() > 2 { z(2)? } else { 0.0 });
                    ende(&w, 3).map_err(f)?;
                    continue;
                }
                if w[0] == "wheel" {
                    let z = |i: usize, von: i64, bis: i64| ganz(&w, i, "wheel", von, bis).map_err(f);
                    let (x, y, r) = (z(1, 0, MAX_KACHELN as i64)? as i32, z(2, 0, MAX_KACHELN as i64)? as i32, z(3, 8, 100_000)? as i32);
                    let ms = z(4, -10_000_000, 10_000_000)?;
                    if ms.abs() < 100 { return Err((nr, "wheel: eine Umdrehung dauert mindestens 100 ms (negativ = gegen den Uhrzeigersinn)".into())); }
                    let n = z(5, 1, 64)? as u32;
                    let name = w.get(6).filter(|n| ist_name(n)).ok_or((nr, "wheel: es fehlt der Name der Gondel".to_string()))?;
                    k.levels[*i].raeder.push((nr, (x, y), r, ms, n, name.clone()));
                    ende(&w, 7).map_err(f)?;
                    continue;
                }
                if w[0] == "flood" {
                    let z = |i: usize| ganz(&w, i, "flood", 0, MAX_KACHELN as i64).map(|n| n as i32).map_err(f);
                    let pendelt = w.last().is_some_and(|s| s == "loop");
                    let n = w.len() - pendelt as usize;
                    if pendelt && n < 4 { return Err((nr, "flood: loop braucht eine zweite Reihe und eine Zeit".into())); }
                    if n == 3 { return Err((nr, "flood: nach der Reihe, bis zu der es geht, fehlt die Zeit in ms".into())); }
                    let von = z(1)?;
                    let (nach, dauer) = if n > 2 { (z(2)?, schritte(ganz(&w, 3, "flood", 1, 10_000_000).map_err(f)?)) } else { (von, 0) };
                    if k.levels[*i].flut.is_some() { return Err((nr, "flood steht schon da".into())); }
                    k.levels[*i].flut = Some((nr, von, nach, dauer, pendelt));
                    ende(&w[..n], 4).map_err(f)?;
                    continue;
                }
                if w[0] == "loop" {
                    let z = |i: usize, von: i64| ganz(&w, i, "loop", von, MAX_KACHELN as i64).map(|n| n as i32).map_err(f);
                    let (x, y, d) = (z(1, 0)?, z(2, 0)?, z(3, 3)?);
                    let tempo = if w.len() > 4 { ganz(&w, 4, "loop", 1, 5000).map_err(f)? as f64 } else { crate::looping::TEMPO };
                    k.levels[*i].loopings.push((nr, (x, y, d, d), tempo));
                    ende(&w, 5).map_err(f)?;
                    continue;
                }
                if w[0] == "room" || w[0] == "secret" {
                    let z = |i: usize, von: i64| ganz(&w, i, &w[0], von, MAX_KACHELN as i64).map(|n| n as i32).map_err(f);
                    let r = (nr, (z(1, 0)?, z(2, 0)?, z(3, 1)?, z(4, 1)?));
                    let l = &mut k.levels[*i];
                    if w[0] == "room" { l.raeume.push(r); } else { l.geheim.push(r); }
                    ende(&w, 5).map_err(f)?;
                    continue;
                }
                if w[0].chars().count() > 1 && w.get(1).is_some_and(|s| s == "=") {
                    let l = &mut k.levels[*i];
                    if l.werte.iter().any(|(n, _)| gleich(n, &w[0])) { return Err((nr, format!("{} steht schon da", w[0]))); }
                    l.werte.push((w[0].clone(), wert(&w, 2).map_err(f)?));
                    ende(&w, 3).map_err(f)?;
                    continue;
                }
                let mut c = w[0].chars();
                let (Some(z), None) = (c.next(), c.next()) else {
                    return Err((nr, format!("ein Level kennt map, room, secret, loop, scroll, flood, wheel, einzelne Zeichen (o = name) und eigene Werte (name = 1), nicht '{}'", w[0])));
                };
                if w.get(1).map(|s| s.as_str()) != Some("=") { return Err((nr, format!("{} steht hier ohne =", z))); }
                let Some(n) = w.get(2) else { return Err((nr, format!("{}: es fehlt ein Name", z))) };
                let halt = if w.get(3).map(|s| s.as_str()) == Some("grip") { Some(halt(&w, 4).map_err(f)?) } else { None };
                ende(&w, if halt.is_some() { 5 } else { 3 }).map_err(f)?;
                if z == '@' { return Err((nr, "@ ist der Start der Figur".into())); }
                offen.push((*i, z, n.clone(), halt, nr));
            }
        }
    }
    let mut phasen = vec![];
    for v in verweise {
        let i = k.bauten.iter().position(|b| gleich(&b.name, &v.name)).ok_or_else(|| (v.zeile, format!("ein Ding {} gibt es nicht", v.name)))?;
        let soll = match v.wie { Zeigt::Schaltet(_) => Some(Sorte::Tuer), Zeigt::Schiesst(..) | Zeigt::Held(..) => Some(Sorte::Schuss), Zeigt::Streut(_) => Some(Sorte::Gegenstand), Zeigt::Haken(_) => Some(Sorte::Seil), Zeigt::Ruft(..) | Zeigt::Phase(_) => Some(Sorte::Gegner), Zeigt::Leitet(_) => Some(Sorte::Marke), Zeigt::Laesst => None };
        if soll.is_some_and(|s| s != k.bauten[i].sorte) {
            let was = KOEPFE.iter().find(|p| Some(p.1) == soll).map_or("", |p| p.0);
            return Err((v.zeile, format!("{} steht hier fuer ein Ding der Art {}", v.name, was)));
        }
        if let Zeigt::Held(pause, kostet) = v.wie {
            if !k.bauten[i].freund { return Err((v.zeile, format!("{} braucht friendly, sonst trifft er die Figur", v.name))); }
            k.schuss = Some((i, pause, kostet));
            continue;
        }
        if let Zeigt::Haken(weit) = v.wie {
            k.haken = Some((i, weit));
            continue;
        }
        if let Zeigt::Streut(n) = v.wie {
            if k.bauten[i].gibt.as_ref().is_none_or(|g| g.1 <= 0) { return Err((v.zeile, format!("{} braucht gives mit mehr als 0, sonst gibt es nichts zu verlieren", v.name))); }
            k.streut = Some((i, n));
            continue;
        }
        let b = &mut k.bauten[v.von];
        match v.wie {
            Zeigt::Schaltet(s) => b.schaltet = Some((s, i)),
            Zeigt::Schiesst(n, viele) => b.schiesst = Some((i, n, viele)),
            Zeigt::Ruft(n, viele) => b.ruft = Some((i, n, viele)),
            Zeigt::Phase(n) => { b.phase = Some((i, n)); phasen.push((v.von, v.zeile)); }
            Zeigt::Laesst => b.laesst = Some(i),
            Zeigt::Leitet(t) => b.leitet = Some((i, t)),
            Zeigt::Held(..) | Zeigt::Streut(_) | Zeigt::Haken(_) => {}
        }
    }
    // Jede Phase kommt mit weniger Leben als die davor; so ist keine zweimal dran.
    for (i, zeile) in phasen {
        let Some((z, n)) = k.bauten[i].phase else { continue };
        if let Some((_, m)) = k.bauten[z].phase.filter(|p| p.1 >= n) {
            return Err((zeile, format!("{} hat selbst phase mit {}, das muss weniger sein als {}", k.bauten[z].name, m, n)));
        }
    }
    for (l, z, n, halt, nr) in offen {
        let was = match (Art::aus(&n), k.bauten.iter().position(|b| gleich(&b.name, &n))) {
            (Some(a), _) => Was::Kachel(a, halt.unwrap_or(Kachel::neu(a, 0).glatt)),
            (_, Some(_)) if halt.is_some() => return Err((nr, format!("grip steht hier nur bei einer Kachel -- bei {} gehoert es unter den Kopf", n))),
            (_, Some(i)) => Was::Ding(i),
            _ => return Err((nr, format!("'{}' ist weder eine Kachelart noch ein Ding der Datei", n))),
        };
        if k.levels[l].zeichen.insert(z, was).is_some() { return Err((nr, format!("{} steht schon da", z))); }
    }
    // Jede Karte einmal bauen: ein Fehler faellt beim Laden auf, nicht im dritten Level.
    for i in 0..k.levels.len() { karte_bauen_(&k, i)?; }
    let mut welten = std::mem::take(&mut k.welten);
    for w in &mut welten { w.bauen(&k)?; }
    k.welten = welten;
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
        "level" | "world" => None,
        s => match KOEPFE.iter().find(|p| p.0 == s) {
            Some(p) => Some(p.1),
            None => return Err(format!("ohne Einzug steht {} oder world, nicht '{}'", format!("tile, hero, {}, level", KOEPFE.map(|p| p.0).join(", ")), s)),
        },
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
        if w[0] == "world" {
            if k.welten.iter().any(|l| gleich(&l.name, name)) { return Err(format!("world {} gibt es schon", name)); }
            k.welten.push(crate::weltkarte::Weltkarte { name: name.clone(), titel, zeile: nr, ..Default::default() });
            return Ok(Kopf::Welt(k.welten.len() - 1));
        }
        if k.levels.iter().any(|l| gleich(&l.name, name)) { return Err(format!("level {} gibt es schon", name)); }
        k.levels.push(Level { name: name.clone(), titel, zeile: nr, ..Default::default() });
        return Ok(Kopf::Level(k.levels.len() - 1));
    };
    ende(w, 2)?;
    if Art::aus(name).is_some() { return Err(format!("{} ist schon eine Kachelart", name)); }
    if k.bauten.iter().any(|b| gleich(&b.name, name)) { return Err(format!("{} gibt es schon", name)); }
    k.bauten.push(Bau::neu(name, sorte, k.t));
    Ok(Kopf::Bau(k.bauten.len() - 1))
}

fn held_zeile(k: &mut Katalog, w: &[String]) -> Result<Option<Zeigt>, String> {
    if w[0] == "size" { k.gross = groesse(w)?; return Ok(None); }
    if w[0] == "shoot" {
        let name = |i: usize| w.get(i).filter(|n| ist_name(n)).cloned().ok_or("shoot: es fehlt ein Name");
        name(1)?;
        let pause = ganz(w, 2, "shoot", 0, 1_000_000)? as f64 / 1000.0;
        let kostet = if w.len() > 3 { Some(name(3)?.to_lowercase()) } else { None };
        return ende(w, 4).map(|_| Some(Zeigt::Held(pause, kostet)));
    }
    if w[0] == "hook" {
        w.get(1).filter(|n| ist_name(n)).ok_or("hook: es fehlt ein Name")?;
        let weit = if w.len() > 2 { ganz(w, 2, "hook", 16, 4000)? as i32 } else { 160 };
        return ende(w, 3).map(|_| Some(Zeigt::Haken(weit)));
    }
    if w[0] == "scatter" {
        w.get(1).filter(|n| ist_name(n)).ok_or("scatter: es fehlt ein Name")?;
        let n = if w.len() > 2 { ganz(w, 2, "scatter", 0, 256)? as u32 } else { 32 };
        return ende(w, 3).map(|_| Some(Zeigt::Streut(n)));
    }
    let x = if Werte::NAMEN.contains(&w[0].as_str()) { zahl(w, 1, &w[0])? } else { 0.0 };
    match k.werte.setzen(&w[0], x) {
        None => Err(format!("{} kennt '{}' nicht -- es gibt {}", "hero", w[0], format!("size, shoot, scatter, hook, {}", Werte::NAMEN.join(", ")))),
        Some(Err((a, b))) => Err(format!("{} muss {} bis {} sein, nicht {}", w[0], a, b, x)),
        Some(Ok(())) => ende(w, 2).map(|_| None),
    }
}

fn bau_zeile(b: &mut Bau, w: &[String]) -> Result<Option<Zeigt>, String> {
    use Sorte::*;
    if w.get(1).map(|s| s.as_str()) == Some("=") {
        if !ist_name(&w[0]) { return Err(format!("hier steht '{}' statt eines Namens", w[0])); }
        if b.werte.iter().any(|(n, _)| gleich(n, &w[0])) { return Err(format!("{} steht schon da", w[0])); }
        b.werte.push((w[0].clone(), wert(w, 2)?));
        return ende(w, 3).map(|_| None);
    }
    let n = w[0].as_str();
    let name = || w.get(1).filter(|n| ist_name(n)).cloned().ok_or_else(|| format!("{}: es fehlt ein Name", n));
    let zeit = |i: usize, von: i64| ganz(w, i, n, von, 1_000_000).map(schritte);
    let mut zeigt = None;
    // So viele Woerter darf die Zeile haben.
    let mut bis = 1;
    match (b.sorte, n) {
        (Seil, "length") => { b.gross.1 = ganz(w, 1, n, 16, 2000)? as i32; bis = 2; }
        (s, "size") if s != Seil => { b.gross = groesse(w)?; bis = 3; }
        (Gegenstand, "gives") | (Tuer, "key") => {
            let von = if n == "key" { 1 } else { -1_000_000 };
            let g = Some((name()?, if w.len() > 2 { ganz(w, 2, n, von, 1_000_000)? } else { 1 }));
            if n == "key" { b.schluessel = g } else { b.gibt = g }
            bis = 3;
        }
        (Gegenstand, "heals") => { b.heilt = ganz(w, 1, n, 1, 1_000_000)?; bis = 2; }
        (Gegenstand, "ride") => b.reitet = true,
        (Gegenstand, "safe") => { b.schutz = ganz(w, 1, n, 10, 1_000_000)? as f64 / 1000.0; bis = 2; }
        (Gegenstand, "boost") => {
            let name = name()?.to_lowercase();
            let wert = zahl(w, 2, n)?;
            let dazu = w[2].starts_with(['+', '-']);
            match Werte::default().setzen(&name, wert) {
                None => return Err(format!("die Figur hat keinen Wert {} -- es gibt {}", name, Werte::NAMEN.join(", "))),
                Some(Err((a, z))) if !dazu => return Err(format!("{} muss {} bis {} sein, nicht {}", name, a, z, wert)),
                _ => {}
            }
            b.kraefte.push(Kraft { name, wert, dazu, dauer: match w.get(3).map(|s| s.as_str()) {
                None => Dauer::Immer,
                Some("hit") => Dauer::BisTreffer,
                Some(_) => Dauer::Schritte(zeit(3, 10)?),
            } });
            bis = 4;
        }
        (Kiste, "heavy") => b.schwer = true,
        (Marke, "air") => b.luft = true,
        (Marke, "checkpoint") => b.speicher = true,
        (Marke, "bounce") => { b.feder = ganz(w, 1, n, 1, 5000)? as f64; bis = 2; }
        (Marke, "launch") => {
            b.wurf = (ganz(w, 1, n, -3000, 3000)? as f64, if w.len() > 2 { ganz(w, 2, n, -3000, 3000)? as f64 } else { 0.0 });
            bis = 3;
        }
        (Marke, "cannon") => {
            let v = (ganz(w, 1, n, -3000, 3000)? as f64, ganz(w, 2, n, -3000, 3000)? as f64);
            let t = if w.len() > 3 { ganz(w, 3, n, 0, 1_000_000)? as f64 / 1000.0 } else { 0.0 };
            if v == (0.0, 0.0) { return Err("cannon: 0 0 schiesst nirgendwohin".into()); }
            b.kanone = Some((v.0, v.1, t));
            bis = 4;
        }
        (Marke, "wind") => { b.wind = (ganz(w, 1, n, -5000, 5000)? as f64, ganz(w, 2, n, -5000, 5000)? as f64); bis = 3; }
        (Marke, "opens" | "toggles" | "holds") => {
            name()?;
            zeigt = Some(Zeigt::Schaltet(match n { "opens" => Schalt::Auf, "toggles" => Schalt::Um, _ => Schalt::Halten }));
            bis = if n == "toggles" { 2 } else { 3 };
            b.frist = if bis == 3 && w.len() > 2 { zeit(2, 10)? } else { 0 };
        }
        (Marke, "leads") => {
            name()?;
            let mut k = 2;
            let taste = match w.get(2).map(|s| s.as_str()) {
                Some("up") => -1,
                Some("down") => 1,
                Some("left") => -2,
                Some("right") => 2,
                Some(s) if s.parse::<i64>().is_err() => return Err(format!("leads kennt up, down, left und right, nicht '{}'", s)),
                _ => { k = 1; 0 }
            };
            zeigt = Some(Zeigt::Leitet(taste));
            if w.len() > k + 1 { b.rohr = ganz(w, k + 1, n, 0, 1_000_000)? as f64 / 1000.0; }
            bis = k + 2;
        }
        (Plattform | Block, "bridge") => b.steg = true,
        (Plattform | Tuer | Block | Kiste, "grip") => { b.glatt = halt(w, 1)?; bis = 2; }
        (Plattform, "blink") => {
            let fest = zeit(1, 10)?;
            let weg = if w.len() > 2 { zeit(2, 10)? } else { fest };
            let ab = if w.len() > 3 && ganz(w, 3, n, 0, 1_000_000)? > 0 { zeit(3, 0)? } else { 0 };
            b.takt = Some(Takt { fest, weg, ab });
            bis = 4;
        }
        (Plattform, "falls") => {
            b.faellt = Some(zeit(1, 0)?);
            if b.zurueck == 0 { b.zurueck = schritte(2000); }
            bis = 2;
        }
        (Plattform, "tilt") => {
            if b.fahrt.is_some() { return Err("tilt: eine Wippe faehrt nicht (move)".into()); }
            let grad = if w.len() > 1 { ganz(w, 1, n, 1, 45)? as f64 } else { 20.0 };
            b.kippt = Some((grad, if w.len() > 2 { zeit(2, 10)? } else { schritte(500) }));
            bis = 3;
        }
        (Plattform | Gegner, "move") => {
            if b.kippt.is_some() { return Err("tilt: eine Wippe faehrt nicht (move)".into()); }
            let (x, y) = (ganz(w, 1, n, -100_000, 100_000)?, ganz(w, 2, n, -100_000, 100_000)?);
            fahrt(b).weiter(x as f64, y as f64);
            bis = 3;
        }
        (Plattform | Gegner, "loop") => fahrt(b).schliessen(),
        (Plattform | Gegner, "time") => { fahrt(b).dauer = ganz(w, 1, n, 10, 1_000_000)? as f64 / 1000.0 * JE_SEKUNDE; bis = 2; }
        (Plattform | Gegner, "wait") => { fahrt(b).pause = ganz(w, 1, n, 0, 1_000_000)? as f64 / 1000.0 * JE_SEKUNDE; bis = 2; }
        (Gegner, "walk") => b.geht = true,
        (Gegner, "edge") => b.kante = true,
        (Gegner, "fly") => b.fliegt = true,
        (Gegner, "crawl") => b.kriecht = true,
        (Gegner, "bump") => b.stoesst = true,
        (Gegner, "free") => b.frei = true,
        (Gegner, "hop") => { b.huepft = zeit(1, 10)?; bis = 2; }
        (Gegner, "chase") => { b.jagt = ganz(w, 1, n, 1, 100_000)? as i32; bis = 2; }
        (Gegner, "wave") => {
            b.welle = (ganz(w, 1, n, -1000, 1000)? as f64, if w.len() > 2 { zeit(2, 100)? } else { schritte(2000) } as f64);
            bis = 3;
        }
        (Gegner, "shoot") => {
            name()?;
            zeigt = Some(Zeigt::Schiesst(zeit(2, 50)?, if w.len() > 3 { ganz(w, 3, n, 1, 18)? as i32 } else { 1 }));
            bis = 4;
        }
        (Gegner, "calls") => {
            name()?;
            zeigt = Some(Zeigt::Ruft(zeit(2, 50)?, if w.len() > 3 { ganz(w, 3, n, 1, 100)? as usize } else { 3 }));
            bis = 4;
        }
        (Gegner, "phase") => { name()?; zeigt = Some(Zeigt::Phase(ganz(w, 2, n, 1, 1_000_000)?)); bis = 3; }
        (Gegner, "stomp") => { b.tritt = ganz(w, 1, n, 0, 1_000_000)?; bis = 2; }
        (Gegner, "shell") => {
            b.panzer = Some((ganz(w, 1, n, 10, 1000)? as f64, if w.len() > 2 { zeit(2, 100)? } else { schritte(5000) },
                if w.len() > 3 { ganz(w, 3, n, 0, 1_000_000)? as u32 } else { 2 }));
            bis = 4;
        }
        (Gegner | Schuss, "damage") => { b.schaden = ganz(w, 1, n, 0, 1_000_000)?; bis = 2; }
        (Schuss, "speed") => { b.tempo = ganz(w, 1, n, 0, 3000)? as f64; bis = 2; }
        (Schuss, "gravity") => { b.schwere = ganz(w, 1, n, -5000, 5000)? as f64; bis = 2; }
        (Schuss, "time") => { b.dauer = zeit(1, 10)?; bis = 2; }
        (Schuss, "aim") => b.zielt = true,
        (Schuss, "friendly") => b.freund = true,
        (Tuer, "open") => b.offen = true,
        (Block, "head") => b.kopf = true,
        (Block, "hit") => b.hieb = true,
        (Block, "step") => { b.bricht = zeit(1, 0)?; bis = 2; }
        (Gegner | Block, "drops") => { name()?; zeigt = Some(Zeigt::Laesst); bis = 2; }
        (Gegenstand | Gegner | Block | Plattform, "back") => { b.zurueck = zeit(1, 10)?; bis = 2; }
        // Ein Gegner hat dieselben Werte wie die Figur.
        (Gegner, _) if Werte::NAMEN.contains(&n) => {
            let x = zahl(w, 1, n)?;
            if let Some(Err((a, z))) = b.k.setzen(n, x) { return Err(format!("{} muss {} bis {} sein, nicht {}", n, a, z, x)); }
            bis = 2;
        }
        (s, _) => {
            let (kopf, _, kennt) = KOEPFE.iter().find(|p| p.1 == s).unwrap();
            let kennt = if s == Gegner { format!("{}, {}", kennt, Werte::NAMEN.join(", ")) } else { kennt.to_string() };
            return Err(format!("{} kennt '{}' nicht -- es gibt {}", kopf, n, format!("{}, name = ...", kennt)));
        }
    }
    ende(w, bis)?;
    Ok(zeigt)
}

fn fahrt(b: &mut Bau) -> &mut Fahrt {
    b.fahrt.get_or_insert(Fahrt::neu(2.0 * JE_SEKUNDE))
}

impl Katalog {
    pub fn level(&self, name: &str) -> Result<usize, String> {
        self.levels.iter().position(|l| gleich(&l.name, name)).ok_or_else(|| format!("das Level {} gibt es nicht", name))
    }

    /// Wo ein Ding steht, dessen Zeichen in dieser Kachel liegt: Plattform und
    /// Block ab der Ecke, ein Seil haengt von ihrer Oberkante, alles andere
    /// steht mit den Fuessen auf dem Boden.
    fn stelle(&self, bau: usize, tx: i32, ty: i32) -> (usize, i32, i32, i32, i32) {
        let (b, t) = (&self.bauten[bau], self.t);
        let (w, h) = b.gross;
        if matches!(b.sorte, Sorte::Plattform | Sorte::Block) { (bau, tx * t, ty * t, w, h) }
        else if b.sorte == Sorte::Seil { (bau, tx * t + t / 2 - w / 2, ty * t, w, h) }
        else { (bau, tx * t + t / 2 - w / 2, (ty + 1) * t - h, w, h) }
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
                    .or_else(|| ARTEN.iter().find(|a| a.2 == c && c != '\0').map(|a| Was::Kachel(a.1, Kachel::neu(a.1, 0).glatt)));
                let mut kachel = Kachel::neu(Art::Leer, 0);
                match was {
                    Some(Was::Kachel(Art::Leer, _)) => {}
                    Some(Was::Kachel(art, glatt)) => kachel = Kachel { art, bild: c as i64, glatt },
                    Some(Was::Ding(b)) => k.dinge.push(self.stelle(b, tx as i32, ty as i32)),
                    None if c == '@' => {
                        if start.is_some() { return Err((*nr, "@ steht schon da".into())); }
                        start = Some((tx as i32 * self.t + self.t / 2, (ty as i32 + 1) * self.t));
                    }
                    None => return Err((*nr, format!("das Zeichen '{}' kennt das Level nicht", c))),
                }
                // Ein Ding im Becken steht im Wasser und nicht in einem Loch darin.
                if !matches!(was, Some(Was::Kachel(..))) {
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
    let mut q = k.aus_reihen(&l.name, &l.titel, &l.reihen, Some(i)).map_err(|(z, s)| (if z == 0 { l.zeile } else { z }, s))?;
    q.treibt = l.treibt;
    q.werte = l.werte.clone();
    if let Some((nr, von, nach, dauer, pendelt)) = l.flut {
        if von.max(nach) > q.hoehe {
            return Err((nr, format!("flood {} liegt unter dem Level ({} Kacheln hoch)", von.max(nach), q.hoehe)));
        }
        q.flut = Some((von * k.t, nach * k.t, dauer, pendelt));
    }
    for (nr, (x, y), r, ms, n, name) in &l.raeder {
        if *x >= q.breite || *y >= q.hoehe {
            return Err((*nr, format!("die Nabe {} {} liegt ausserhalb des Levels ({} x {} Kacheln)", x, y, q.breite, q.hoehe)));
        }
        let bau = k.bauten.iter().position(|b| gleich(&b.name, name)).ok_or_else(|| (*nr, format!("ein Ding {} gibt es nicht", name)))?;
        if k.bauten[bau].sorte != Sorte::Plattform { return Err((*nr, format!("{} steht hier fuer ein Ding der Art {}", name, "platform"))); }
        let dauer = schritte(ms.abs()) as u64;
        for g in 0..*n {
            let rad = crate::rad::Rad { mitte: (x * k.t + k.t / 2, y * k.t + k.t / 2), r: *r, dauer, versatz: g as f64 / *n as f64, links: *ms < 0 };
            q.raeder.push((bau, rad));
        }
    }
    for (n, &(nr, (x, y, b, h))) in l.raeume.iter().chain(&l.geheim).enumerate() {
        if x + b > q.breite || y + h > q.hoehe {
            return Err((nr, format!("der Raum {} {} {} {} ragt aus dem Level ({} x {} Kacheln)", x, y, b, h, q.breite, q.hoehe)));
        }
        let r = (x * k.t, y * k.t, b * k.t, h * k.t);
        if n < l.raeume.len() { q.raeume.push(r); } else { q.geheim.push(r); }
    }
    for &(nr, (x, y, d, _), tempo) in &l.loopings {
        if x + d > q.breite || y + d > q.hoehe {
            return Err((nr, format!("der Looping {} {} {} ragt aus dem Level ({} x {} Kacheln)", x, y, d, q.breite, q.hoehe)));
        }
        q.loopings.push(((x * k.t, y * k.t, d * k.t, d * k.t), tempo));
    }
    Ok(q)
}

pub fn karte_bauen(k: &Katalog, i: usize) -> Result<Karte, String> {
    karte_bauen_(k, i).map_err(|(z, s)| format!("{}:{}: {}", k.name, z, s))
}
