//! Jump-and-Run-Spiele fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md). Die Welt steht in `welt.rs`, die Figur in
//! `figur.rs`, Gegner, Tueren und Bloecke in `leben.rs`, der Ablauf in
//! `spiel.rs`, der Spielstand in `stand.rs`, Kamera und Geist in `kamera.rs`
//! und `spur.rs`, die Dateien lesen `sprache.rs` und `tiled.rs` (alles ohne
//! Laufzeit pruefbar), hier nur die Anbindung.
//!
//! ```basic
//! IMPORT "hop"
//! DIM h AS HOP = HOP_LOAD("wald.hop")
//! HOP_LEVEL_START(h, "waldrand")
//! HOP_SET_INPUT(h, AXISX(), 0, KEYDOWN(KEY_SPACE))
//! HOP_STEP(h, DELTA())
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-hop.md.

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod figur;
mod kamera;
#[cfg(test)]
mod atem;
mod boss;
mod geheim;
#[cfg(test)]
mod kampf;
mod kraft;
mod kriechen;
mod last;
mod leben;
mod looping;
mod flut;
mod kanone;
mod haken;
mod rad;
mod reiten;
mod wippe;
mod weltkarte;
mod streuen;
#[cfg(test)]
mod kraftproben;
#[cfg(test)]
mod kriechproben;
#[cfg(test)]
mod fallproben;
#[cfg(test)]
mod fristproben;
#[cfg(test)]
mod treibproben;
#[cfg(test)]
mod feuerproben;
#[cfg(test)]
mod glatteis;
#[cfg(test)]
mod luftproben;
#[cfg(test)]
mod panzerproben;
#[cfg(test)]
mod proben;
#[cfg(test)]
mod rollproben;
#[cfg(test)]
mod geheimproben;
#[cfg(test)]
mod loopingproben;
#[cfg(test)]
mod streuproben;
#[cfg(test)]
mod folgeproben;
#[cfg(test)]
mod stossproben;
#[cfg(test)]
mod flutproben;
#[cfg(test)]
mod kanonenproben;
#[cfg(test)]
mod hakenproben;
#[cfg(test)]
mod radproben;
#[cfg(test)]
mod wippenproben;
#[cfg(test)]
mod reitproben;
#[cfg(test)]
mod schraegproben;
#[cfg(test)]
mod weltproben;
#[cfg(test)]
mod bossproben;
mod seil;
mod spiel;
mod sprache;
mod spur;
mod stand;
#[cfg(test)]
mod stapel;
mod tiled;
mod welt;
#[cfg(test)]
mod seile;
#[cfg(test)]
mod takt;
#[cfg(test)]
mod traegt;
#[cfg(test)]
mod wettlauf;
#[cfg(test)]
mod zuzweit;

use figur::Eingabe;
use spiel::Spiel;
use sprache::{gleich, ist_name, W};
use spur::Spur;
use welt::{glatt, Art, Kachel, Sorte, ARTEN, JE_SEKUNDE};

const HOP: u32 = 0;
const MAX_GROESSE: usize = 16 * 1024 * 1024;

// ---------------------------------------------------------------- Helfer

fn spiel<'a>(r: &Ruf<'a>) -> Result<&'a mut Spiel, Fehler> { r.handle(0, HOP) }

/// Wie `spiel`, aber es muss ein Level laufen.
fn lauf<'a>(r: &Ruf<'a>) -> Result<&'a mut Spiel, Fehler> {
    let s = spiel(r)?;
    if s.laeuft { Ok(s) } else { Err(r.fehler("es laeuft kein Level -- erst HOP_LEVEL_START")) }
}

/// Ein Satz des Rechenkerns als Fehler des Befehls.
fn f<T>(r: &Ruf, e: Result<T, String>) -> Result<T, Fehler> { e.map_err(|m| r.fehler(&m)) }

fn text_oder(r: &Ruf, i: usize, vorgabe: &str) -> Result<String, Fehler> {
    if r.anzahl() > i { Ok(r.text(i)?.to_string()) } else { Ok(vorgabe.to_string()) }
}

fn schalter_oder(r: &Ruf, i: usize) -> Result<bool, Fehler> { if r.anzahl() > i { r.schalter(i) } else { Ok(false) } }

/// Eine Zahl fuer die Rechnung: endlich und nicht riesig.
fn zahl(r: &Ruf, i: usize, name: &str) -> Result<f64, Fehler> {
    let x = r.zahl(i)?;
    if x.abs() <= 1e7 { Ok(x) } else { Err(r.fehler(&format!("{} ist {} -- moeglich sind -10000000 bis 10000000", name, x))) }
}

fn texte<S: AsRef<str>>(r: &Ruf, t: &[S]) -> Result<(), Fehler> {
    r.gib_feld(typ::STRING, &t.iter().map(|s| Wert::Text(s.as_ref().to_string())).collect::<Vec<_>>())
}

fn ganze(r: &Ruf, t: Vec<i64>) -> Result<(), Fehler> {
    r.gib_feld(typ::INTEGER, &t.into_iter().map(Wert::Ganz).collect::<Vec<_>>())
}

fn gib_wert(r: &Ruf, w: &W) {
    match w {
        W::Bool(b) => r.gib_bool(*b),
        W::Ganz(n) => r.gib_ganz(*n),
        W::Zahl(x) => r.gib_zahl(*x),
        W::Text(t) => r.gib_text(t),
    }
}

fn wert_lesen(r: &Ruf, i: usize, name: &str) -> Result<W, Fehler> {
    match r.arg(i).map(|a| a.typ) {
        Some(typ::BOOLEAN) => Ok(W::Bool(r.schalter(i)?)),
        Some(typ::INTEGER) => Ok(W::Ganz(r.ganz(i)?)),
        Some(typ::FLOAT) => Ok(W::Zahl(r.zahl(i)?)),
        Some(typ::STRING) => Ok(W::Text(r.text(i)?.to_string())),
        _ => Err(r.fehler(&format!("{} muss BOOLEAN, INTEGER, FLOAT oder STRING sein (Arg {})", name, i + 1))),
    }
}

/// Der Spieler am Argument `i`, ohne Angabe der erste.
fn wer(r: &Ruf, s: &Spiel, i: usize) -> Result<usize, Fehler> {
    let p = r.ganz_oder(i, 0)?;
    if p >= 0 && (p as usize) < s.f.len() { return Ok(p as usize); }
    Err(r.fehler(&format!("den Spieler {} gibt es nicht (Anzahl: {})", p, s.f.len())))
}

/// Wie `lauf`, dazu der Spieler.
fn figur<'a>(r: &Ruf<'a>, i: usize) -> Result<(&'a mut Spiel, usize), Fehler> {
    let s = lauf(r)?;
    let p = wer(r, s, i)?;
    Ok((s, p))
}

/// Das Ding am Argument 1.
fn ding(r: &Ruf, s: &Spiel) -> Result<usize, Fehler> {
    let n = r.ganz(1)?;
    if n >= 0 && (n as usize) < s.w.dinge.len() { return Ok(n as usize); }
    Err(r.fehler(&format!("das Ding {} gibt es nicht (das Level hat {})", n, s.w.dinge.len())))
}

fn laden(r: &mut Ruf, quelle: &str, name: &str) -> Result<(), Fehler> {
    if quelle.len() > MAX_GROESSE { return Err(r.fehler(&format!("{} ist groesser als 16 MB", name))); }
    let k = f(r, sprache::lesen(quelle, name))?;
    r.gib_handle(HOP, Box::new(Spiel::neu(k)));
    Ok(())
}

// ------------------------------------------------------------------ Datei

fn load(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?.to_string();
    let bytes = std::fs::read(&pfad).map_err(|e| r.fehler(&format!("kann {} nicht lesen: {}", pfad, e)))?;
    let quelle = String::from_utf8(bytes).map_err(|_| r.fehler(&format!("{} ist kein UTF-8", pfad)))?;
    laden(r, &quelle, &pfad)
}

fn new(r: &mut Ruf) -> Result<(), Fehler> {
    let quelle = r.text(0)?.to_string();
    let name = text_oder(r, 1, "hop")?;
    laden(r, &quelle, &name)
}

fn free(r: &mut Ruf) -> Result<(), Fehler> { r.handle_frei(0, HOP)?; Ok(()) }

// ------------------------------------------------------------------ Level

fn levels(r: &mut Ruf) -> Result<(), Fehler> { texte(r, &spiel(r)?.k.levels.iter().map(|l| &l.name).collect::<Vec<_>>()) }
fn level(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(&spiel(r)?.karte.name); Ok(()) }

fn level_title(r: &mut Ruf) -> Result<(), Fehler> {
    let name = text_oder(r, 1, "")?;
    let s = spiel(r)?;
    if name.is_empty() { r.gib_text(&s.karte.titel); return Ok(()); }
    let i = f(r, s.k.level(&name))?;
    r.gib_text(&s.k.levels[i].titel);
    Ok(())
}

fn level_get(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let name = r.text(1)?;
    match s.karte.werte.iter().find(|(n, _)| sprache::gleich(n, name)) {
        Some((_, w)) => gib_wert(r, w),
        None if r.anzahl() > 2 => gib_wert(r, &wert_lesen(r, 2, "fallback")?),
        None => return Err(r.fehler(&format!("{} hat keinen Wert {}", s.karte.name, name))),
    }
    Ok(())
}

fn level_start(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let karte = f(r, s.k.level(r.text(1)?).and_then(|i| sprache::karte_bauen(&s.k, i)))?;
    f(r, s.starten(karte))
}

fn level_load(r: &mut Ruf) -> Result<(), Fehler> {
    let ebene = text_oder(r, 2, "")?;
    let s = spiel(r)?;
    let karte = f(r, tiled::laden(&s.k, r.text(1)?, &ebene))?;
    f(r, s.starten(karte))
}

fn level_new(r: &mut Ruf) -> Result<(), Fehler> {
    let wie = text_oder(r, 2, "")?;
    let s = spiel(r)?;
    let mut reihen = vec![];
    for (i, w) in r.feld(1)?.into_iter().enumerate() {
        match w {
            Wert::Text(t) => reihen.push((i, t)),
            _ => return Err(r.fehler("rows muss ein Feld aus Texten sein")),
        }
    }
    let l = if wie.is_empty() { None } else { Some(f(r, s.k.level(&wie))?) };
    let karte = s.k.aus_reihen("rows", "", &reihen, l).map_err(|(z, m)| r.fehler(&format!("rows[{}]: {}", z, m)))?;
    f(r, s.starten(karte))
}

fn level_width(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; r.gib_ganz((s.w.breite * s.w.t) as i64); Ok(()) }
fn level_height(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; r.gib_ganz((s.w.hoehe * s.w.t) as i64); Ok(()) }
fn water_y(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; r.gib_ganz(s.flut_y() as i64); Ok(()) }

fn water_set(r: &mut Ruf) -> Result<(), Fehler> {
    let (y, ms) = (zahl(r, 1, "y")?.round(), r.ganz_oder(2, 0)?);
    let s = lauf(r)?;
    let unten = s.w.hoehe * s.w.t;
    if !(0.0..=unten as f64).contains(&y) { return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", "y", 0, unten, y))); }
    if !(0..=10_000_000).contains(&ms) { return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", "ms", 0, 10_000_000, ms))); }
    let dauer = (ms as f64 / 1000.0 * JE_SEKUNDE).round() as u32;
    s.w.flut = flut::Flut::fahrt(s.flut_y(), y as i32, dauer, false);
    Ok(())
}

// ---------------------------------------------------------------- Kacheln

fn tile_size(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    r.gib_ganz(if s.laeuft { s.w.t } else { s.k.t } as i64);
    Ok(())
}

fn kachel_lage(r: &Ruf, s: &Spiel, i: usize) -> Result<Option<usize>, Fehler> {
    let (x, y) = (r.ganz(i)?, r.ganz(i + 1)?);
    let da = x >= 0 && y >= 0 && x < s.w.breite as i64 && y < s.w.hoehe as i64;
    Ok(da.then(|| (y * s.w.breite as i64 + x) as usize))
}

fn tile(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    r.gib_text(match kachel_lage(r, s, 1)? { Some(i) => s.w.kacheln[i].art.name(), None => "" });
    Ok(())
}

fn tile_grip(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    r.gib_zahl(kachel_lage(r, s, 1)?.map_or(1.0, |i| (100 - s.w.kacheln[i].glatt) as f64 / 100.0));
    Ok(())
}

fn secrets(r: &mut Ruf) -> Result<(), Fehler> {
    let (alle, gefunden) = lauf(r)?.geheimnisse();
    r.gib_ganz(if r.anzahl() > 1 && r.schalter(1)? { gefunden } else { alle });
    Ok(())
}

fn cover(r: &mut Ruf) -> Result<(), Fehler> {
    let (x, y) = (r.ganz(1)?, r.ganz(2)?);
    r.gib_zahl(lauf(r)?.decke(x, y));
    Ok(())
}

fn loops(r: &mut Ruf) -> Result<(), Fehler> { let n = lauf(r)?.karte.loopings.len(); r.gib_ganz(n as i64); Ok(()) }

/// Mitte und Halbmesser des Loopings am Argument 1.
fn looping(r: &Ruf) -> Result<((f64, f64), f64), Fehler> {
    let (s, n) = (lauf(r)?, r.ganz(1)?);
    if n < 0 || n as usize >= s.karte.loopings.len() {
        return Err(r.fehler(&format!("den Looping {} gibt es nicht (im Level sind {})", n, s.karte.loopings.len())));
    }
    let (c, h, _) = s.looping_mass(n as usize);
    Ok((c, h))
}

fn loop_x(r: &mut Ruf) -> Result<(), Fehler> { let (c, _) = looping(r)?; r.gib_zahl(c.0); Ok(()) }
fn loop_y(r: &mut Ruf) -> Result<(), Fehler> { let (c, _) = looping(r)?; r.gib_zahl(c.1); Ok(()) }
fn loop_radius(r: &mut Ruf) -> Result<(), Fehler> { let (_, h) = looping(r)?; r.gib_zahl(h); Ok(()) }

fn set_tile(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let Some(i) = kachel_lage(r, s, 1)? else {
        return Err(r.fehler(&format!("die Kachel {}, {} liegt ausserhalb ({} x {})", r.ganz(1)?, r.ganz(2)?, s.w.breite, s.w.hoehe)));
    };
    let name = r.text(3)?;
    let art = Art::aus(name).ok_or_else(|| r.fehler(&format!("die Kachelart '{}' gibt es nicht", name)))?;
    let bild = r.ganz_oder(4, -1)?;
    let halt = if r.anzahl() > 5 { r.zahl(5)? } else { -1.0 };
    if halt > 1.0 { return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", "grip", 0, 1, halt))); }
    let neu = Kachel::neu(art, 0);
    let neu = if halt < 0.0 { neu } else { Kachel { glatt: glatt(halt), ..neu } };
    let bild = if art == Art::Leer && bild < 0 { 0 } else if bild >= 0 { bild } else {
        // So, wie das Level diese Art sonst zeichnet.
        let gibt = |genau: bool| s.karte.kacheln.iter().find(|k| k.art == art && (!genau || k.glatt == neu.glatt));
        gibt(true).or(gibt(false)).map(|k| k.bild)
            .unwrap_or_else(|| ARTEN.iter().find(|a| a.1 == art).map_or(0, |a| a.2 as i64))
    };
    r.gib_bool(s.kachel_setzen(i, Kachel { bild, ..neu }));
    Ok(())
}

fn tiles(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let (x, y, b, h) = (r.ganz(1)?, r.ganz(2)?, r.ganz(3)?, r.ganz(4)?);
    if b < 1 || h < 1 || b.saturating_mul(h) > sprache::MAX_KACHELN as i64 {
        return Err(r.fehler(&format!("ein Ausschnitt von {} x {} Kacheln geht nicht", b, h)));
    }
    let mut aus = Vec::with_capacity((b * h) as usize);
    for ty in y..y.saturating_add(h) {
        for tx in x..x.saturating_add(b) {
            let da = tx >= 0 && ty >= 0 && tx < s.w.breite as i64 && ty < s.w.hoehe as i64;
            aus.push(if da { s.w.kacheln[(ty * s.w.breite as i64 + tx) as usize].bild } else { 0 });
        }
    }
    // Am Rand von i64 waere der Ausschnitt kuerzer als b * h.
    aus.resize((b * h) as usize, 0);
    ganze(r, aus)
}

// ------------------------------------------------------------------ Figur

/// Richtung und Tasten ab Argument `i`.
fn eingabe(r: &Ruf, i: usize) -> Result<Eingabe, Fehler> {
    let achse = |x: f64| if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) };
    Ok(Eingabe {
        x: achse(r.zahl(i)?), y: achse(r.zahl(i + 1)?), sprung: schalter_oder(r, i + 2)?,
        rennen: schalter_oder(r, i + 3)?, dash: schalter_oder(r, i + 4)?,
    })
}

fn set_input(r: &mut Ruf) -> Result<(), Fehler> {
    let e = eingabe(r, 1)?;
    let (s, p) = figur(r, 6)?;
    s.f[p].eingeben(e);
    Ok(())
}

fn step(r: &mut Ruf) -> Result<(), Fehler> {
    let dt = r.zahl(1)?;
    if !(dt >= 0.0) { return Err(r.fehler(&format!("dt sind die Sekunden seit dem letzten Bild, nicht {}", dt))); }
    lauf(r)?.schritt(dt);
    Ok(())
}

fn x(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_zahl(s.bild(p).0); Ok(()) }
fn y(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_zahl(s.bild(p).1); Ok(()) }
fn vx(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_zahl(s.f[p].vx); Ok(()) }
fn vy(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_zahl(s.f[p].vy); Ok(()) }
fn state(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_text(s.f[p].zustand.name()); Ok(()) }
fn angle(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_zahl(s.neigung(p)); Ok(()) }
fn facing(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_ganz(s.f[p].blick as i64); Ok(()) }
fn on_ground(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_bool(s.f[p].boden); Ok(()) }

fn push(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (zahl(r, 1, "vx")?, zahl(r, 2, "vy")?);
    let (s, p) = figur(r, 3)?;
    if !s.f[p].tot() { s.f[p].stossen(a, b); }
    Ok(())
}

fn set_pos(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (zahl(r, 1, "x")?, zahl(r, 2, "y")?);
    let (s, p) = figur(r, 3)?;
    if !s.versetzen(p, a.round() as i32, b.round() as i32) {
        return Err(r.fehler(&format!("bei {}, {} ist kein Platz fuer die Figur", a, b)));
    }
    Ok(())
}

fn set(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let p = wer(r, s, 3)?;
    let k = &mut s.f[p].k;
    let (name, x) = (r.text(1)?.to_lowercase(), r.zahl(2)?);
    match k.setzen(&name, x) {
        None => return Err(r.fehler(&format!("die Figur hat keinen Wert {} -- es gibt {}", name, figur::Werte::NAMEN.join(", ")))),
        Some(Err((a, b))) => return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", name, a, b, x))),
        Some(Ok(())) => {}
    }
    s.f[p].leben = s.f[p].leben.min(s.f[p].k.health as i64);
    s.grundwert_setzen(p, &name, x);
    Ok(())
}

fn boost_left(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let name = r.text(1)?.to_lowercase();
    if s.k.werte.lesen(&name).is_none() {
        return Err(r.fehler(&format!("die Figur hat keinen Wert {} -- es gibt {}", name, figur::Werte::NAMEN.join(", "))));
    }
    let n = s.kraft_noch(&name);
    r.gib_zahl(if n < 0 { -1.0 } else { (n as f64 * 1000.0 / JE_SEKUNDE).round() });
    Ok(())
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let l = &s.f[wer(r, s, 2)?];
    let name = r.text(1)?.to_lowercase();
    match (name.as_str(), l.k.lesen(&name)) {
        // Wer reitet, ist ohne sein Tier so gross.
        ("width", _) => r.gib_zahl(l.ritt.as_ref().map_or(l.w, |t| t.w) as f64),
        ("height", _) => r.gib_zahl((l.h - l.ritt.as_ref().map_or(0, |t| t.h)) as f64),
        ("mount", _) => r.gib_ganz(l.ritt.as_ref().map_or(-1, |t| t.ding as i64)),
        ("shots", _) => r.gib_ganz(s.schuesse().unwrap_or(-1)),
        ("breath_left", _) => r.gib_zahl((l.k.breath - l.atem).max(0.0).round()),
        (_, Some(x)) => r.gib_zahl(x),
        _ => return Err(r.fehler(&format!("die Figur hat keinen Wert {} -- es gibt {}", name, figur::Werte::NAMEN.join(", ")))),
    }
    Ok(())
}

// ---------------------------------------------------------- Leben, Zaehler

/// Wie viel Leben ein Treffer kostet.
fn menge(r: &Ruf, i: usize) -> Result<i64, Fehler> {
    let n = r.ganz_oder(i, 1)?;
    if n >= 1 { Ok(n) } else { Err(r.fehler(&format!("amount muss mindestens 1 sein, nicht {}", n))) }
}

fn hurt(r: &mut Ruf) -> Result<(), Fehler> {
    let n = menge(r, 1)?;
    let (s, p) = figur(r, 2)?;
    r.gib_bool(s.verletzen(p, n));
    Ok(())
}

fn health(r: &mut Ruf) -> Result<(), Fehler> { let (s, p) = figur(r, 1)?; r.gib_ganz(s.f[p].leben); Ok(()) }

fn respawn(r: &mut Ruf) -> Result<(), Fehler> {
    if r.ganz_oder(1, -1)? == -1 { return f(r, lauf(r)?.wieder()); }
    let (s, p) = figur(r, 1)?;
    f(r, s.nachkommen(p))
}

fn set_players(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz(1)?;
    let max = spiel::MAX_SPIELER;
    if n < 1 || n > max as i64 { return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", "count", 1, max, n))); }
    f(r, spiel(r)?.spieler(n as usize))
}

fn players(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(spiel(r)?.f.len() as i64); Ok(()) }

fn count(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let name = r.text(1)?;
    match s.zaehler.get(&name.to_lowercase()) {
        Some(n) => r.gib_ganz(*n),
        None if s.k.bauten.iter().any(|b| [&b.gibt, &b.schluessel].into_iter().flatten().any(|g| gleich(&g.0, name))) => r.gib_ganz(0),
        None => return Err(r.fehler(&format!("nichts zaehlt {} (gives oder HOP_SET_COUNT)", name))),
    }
    Ok(())
}

fn set_count(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let name = r.text(1)?;
    if !ist_name(name) { return Err(r.fehler(&format!("'{}' ist kein Name", name))); }
    s.zaehler.insert(name.to_lowercase(), r.ganz(2)?);
    Ok(())
}

// -------------------------------------------------------------- Ereignisse

fn next(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    s.jetzt = s.warten.pop_front().unwrap_or(spiel::Ereignis::KEINS);
    r.gib_text(s.jetzt.art);
    Ok(())
}

fn event_thing(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(spiel(r)?.jetzt.ding); Ok(()) }
fn event_player(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(spiel(r)?.jetzt.wer); Ok(()) }
fn event_x(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(spiel(r)?.jetzt.x); Ok(()) }
fn event_y(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(spiel(r)?.jetzt.y); Ok(()) }
fn event_value(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(spiel(r)?.jetzt.n); Ok(()) }

// ------------------------------------------------------------------- Dinge

/// Ein Ding der Datei; "" = jedes.
fn bau(r: &Ruf, s: &Spiel, name: &str) -> Result<Option<usize>, Fehler> {
    if name.is_empty() { return Ok(None); }
    match s.k.bauten.iter().position(|b| gleich(&b.name, name)) {
        Some(i) => Ok(Some(i)),
        None => Err(r.fehler(&format!("ein Ding {} gibt es nicht", name))),
    }
}

fn things(r: &mut Ruf) -> Result<(), Fehler> {
    let name = text_oder(r, 1, "")?;
    let s = lauf(r)?;
    let nur = bau(r, s, &name)?;
    ganze(r, s.w.dinge.iter().enumerate().filter(|(_, d)| (d.da || d.getragen) && nur.is_none_or(|n| n == d.bau || n == d.eigentlich())).map(|(i, _)| i as i64).collect())
}

fn thing_kind(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    r.gib_text(&s.k.bauten[s.w.dinge[ding(r, s)?].bau].name);
    Ok(())
}

fn thing_type(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    r.gib_text(s.w.dinge[ding(r, s)?].sorte.kopf());
    Ok(())
}

fn thing_x(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; r.gib_zahl(s.ding_bild(ding(r, s)?).0); Ok(()) }
fn thing_y(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; r.gib_zahl(s.ding_bild(ding(r, s)?).1); Ok(()) }

fn thing_state(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let d = &s.w.dinge[ding(r, s)?];
    r.gib_text(match (&d.leib, d.sorte) {
        _ if d.getragen => "carried",
        _ if !d.da => "gone",
        (Some(_), _) if d.panzer.is_some() => if d.panzer == Some(0) { "shell" } else { "roll" },
        (Some(l), _) => l.zustand.name(),
        (_, Sorte::Tuer) => if d.offen { "open" } else { "closed" },
        _ if d.offen => "open",
        _ => if d.an { "on" } else { "idle" },
    });
    Ok(())
}

fn thing_facing(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let d = &s.w.dinge[ding(r, s)?];
    r.gib_ganz(match &d.leib { Some(l) => l.blick as i64, None => if d.v.0 < 0.0 { -1 } else { 1 } });
    Ok(())
}

fn thing_get(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let d = &s.w.dinge[ding(r, s)?];
    let b = &s.k.bauten[d.bau];
    let name = r.text(2)?;
    let n = name.to_lowercase();
    if let Some((_, w)) = d.werte.iter().chain(&b.werte).chain(&s.k.bauten[d.eigentlich()].werte).find(|(x, _)| x.to_lowercase() == n) {
        gib_wert(r, w);
        return Ok(());
    }
    match (n.as_str(), &d.leib) {
        ("width", _) => r.gib_ganz(d.w as i64),
        ("height", _) => r.gib_ganz(d.h as i64),
        ("left", _) if d.streut > 0 => r.gib_zahl((d.streut as f64 * 1000.0 / JE_SEKUNDE).round()),
        ("left", _) if b.takt.is_some() => r.gib_zahl((b.takt.map_or(0, |t| t.stand(s.w.zeit).1) as f64 * 1000.0 / JE_SEKUNDE).round()),
        ("left", _) if d.panzer == Some(0) => r.gib_zahl((b.panzer.map_or(0, |p| p.1.saturating_sub(d.lade)) as f64 * 1000.0 / JE_SEKUNDE).round()),
        ("left", _) if b.frist > 0 => r.gib_zahl((if d.an { d.uhr } else { 0 } as f64 * 1000.0 / JE_SEKUNDE).round()),
        ("open", _) if d.sorte == Sorte::Tuer => r.gib_bool(d.soll),
        ("top_x", _) if d.sorte == Sorte::Seil => r.gib_zahl(d.haken().0),
        ("top_y", _) if d.sorte == Sorte::Seil => r.gib_zahl(d.haken().1),
        ("angle", _) if b.kippt.is_some() => r.gib_zahl(d.neigung),
        ("hub_x", _) if d.rad.is_some() => r.gib_zahl(d.rad.map_or(0, |a| a.mitte.0) as f64),
        ("hub_y", _) if d.rad.is_some() => r.gib_zahl(d.rad.map_or(0, |a| a.mitte.1) as f64),
        ("angle", Some(_)) => r.gib_ganz(kriechen::winkel(d.haftet)),
        ("health", Some(l)) => r.gib_ganz(l.leben),
        ("max_health", Some(l)) => r.gib_ganz(l.k.health as i64),
        (n, Some(l)) if l.k.lesen(n).is_some() => r.gib_zahl(l.k.lesen(n).unwrap_or(0.0)),
        _ if r.anzahl() > 3 => gib_wert(r, &wert_lesen(r, 3, "fallback")?),
        _ => return Err(r.fehler(&format!("{} hat keinen Wert {}", b.name, name))),
    }
    Ok(())
}

fn thing_set(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let i = ding(r, s)?;
    let d = &mut s.w.dinge[i];
    let b = &s.k.bauten[d.bau];
    let name = r.text(2)?;
    let n = name.to_lowercase();
    if let Some((eigen, _)) = b.werte.iter().chain(&s.k.bauten[d.eigentlich()].werte).find(|(x, _)| x.to_lowercase() == n) {
        let w = wert_lesen(r, 3, "value")?;
        d.werte.retain(|(x, _)| x != eigen);
        d.werte.push((eigen.clone(), w));
        return Ok(());
    }
    match (&mut d.leib, n.as_str()) {
        (None, "open") if d.sorte == Sorte::Tuer => d.soll = r.schalter(3)?,
        (Some(l), n) => {
            let x = r.zahl(3)?;
            match l.k.setzen(n, x) {
                None => return Err(r.fehler(&format!("{} hat keinen Wert {}", b.name, name))),
                Some(Err((a, z))) => return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", n, a, z, x))),
                Some(Ok(())) => if n == "health" { l.leben = x as i64 },
            }
        }
        _ => return Err(r.fehler(&format!("{} hat keinen Wert {}", b.name, name))),
    }
    Ok(())
}

fn thing_add(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (zahl(r, 2, "x")?, zahl(r, 3, "y")?);
    let (s, p) = figur(r, 4)?;
    let Some(i) = bau(r, s, r.text(1)?)? else { return Err(r.fehler("name: es fehlt ein Name")) };
    let n = f(r, s.hinzu(p, i, a.round() as i32, b.round() as i32))?;
    r.gib_ganz(n.map_or(-1, |n| n as i64));
    Ok(())
}

fn thing_remove(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; s.entfernen(ding(r, s)?); Ok(()) }

fn thing_at(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (zahl(r, 1, "x")?.floor() as i32, zahl(r, 2, "y")?.floor() as i32);
    let name = text_oder(r, 3, "")?;
    let s = lauf(r)?;
    let nur = bau(r, s, &name)?;
    let i = s.w.dinge.iter().position(|d| d.da && d.trifft(a, b, 1, 1) && nur.is_none_or(|n| n == d.bau || n == d.eigentlich()));
    r.gib_ganz(i.map_or(-1, |i| i as i64));
    Ok(())
}

fn thing_push(r: &mut Ruf) -> Result<(), Fehler> {
    let v = (zahl(r, 2, "vx")?, zahl(r, 3, "vy")?);
    let s = lauf(r)?;
    let i = ding(r, s)?;
    let d = &mut s.w.dinge[i];
    match (&mut d.leib, d.sorte) {
        (Some(l), _) => l.stossen(v.0, v.1),
        (_, Sorte::Schuss) => d.v = (v.0.clamp(-3000.0, 3000.0), v.1.clamp(-3000.0, 3000.0)),
        _ => return Err(r.fehler(&format!("{} laesst sich nicht stossen", s.k.bauten[d.bau].name))),
    }
    Ok(())
}

/// Ein Gegner am Argument 1.
fn gegner(r: &Ruf, s: &Spiel) -> Result<usize, Fehler> {
    let i = ding(r, s)?;
    let d = &s.w.dinge[i];
    if d.leib.is_some() { Ok(i) } else { Err(r.fehler(&format!("{} ist kein Gegner (enemy)", s.k.bauten[d.bau].name))) }
}

fn thing_hurt(r: &mut Ruf) -> Result<(), Fehler> {
    let n = menge(r, 2)?;
    let s = lauf(r)?;
    let i = gegner(r, s)?;
    r.gib_bool(s.treffen(i, n, 0, Some("hit")));
    Ok(())
}

fn thing_set_input(r: &mut Ruf) -> Result<(), Fehler> {
    let e = eingabe(r, 2)?;
    let s = lauf(r)?;
    let i = gegner(r, s)?;
    let d = &mut s.w.dinge[i];
    let b = &s.k.bauten[d.bau];
    if !b.frei { return Err(r.fehler(&format!("{} lenkt sich selbst (ohne free in der Datei)", b.name))); }
    if let Some(l) = &mut d.leib { l.eingeben(e); }
    Ok(())
}

// ---------------------------------------------------------- Kampf und Stand

fn attack(r: &mut Ruf) -> Result<(), Fehler> {
    let (weite, hoch) = (r.ganz(1)?, r.ganz_oder(2, 0)?);
    let n = menge(r, 3)?;
    for (name, x) in [("reach", weite), ("height", hoch)] {
        if !(0..=10_000).contains(&x) { return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", name, 0, 10_000, x))); }
    }
    let (s, p) = figur(r, 4)?;
    r.gib_ganz(s.angriff(p, weite as i32, hoch as i32, n));
    Ok(())
}

fn shoot(r: &mut Ruf) -> Result<(), Fehler> {
    let (s, p) = figur(r, 1)?;
    if s.k.schuss.is_none() { return Err(r.fehler(&format!("in {} steht unter hero kein shoot", s.k.name))); }
    r.gib_ganz(s.schiessen(p).map_or(-1, |i| i as i64));
    Ok(())
}

fn hook(r: &mut Ruf) -> Result<(), Fehler> {
    let (dx, dy) = (zahl(r, 1, "dx")?, zahl(r, 2, "dy")?);
    let (s, p) = figur(r, 3)?;
    if dx == 0.0 && dy == 0.0 { return Err(r.fehler("dx und dy sind beide 0 -- wohin soll der Haken?")); }
    match s.haken_werfen(p, (dx, dy)) {
        None => Err(r.fehler(&format!("in {} steht unter hero kein hook", s.k.name))),
        Some(griff) => { r.gib_bool(griff); Ok(()) }
    }
}

fn dismount(r: &mut Ruf) -> Result<(), Fehler> {
    let (s, p) = figur(r, 1)?;
    r.gib_bool(s.absteigen(p, false));
    Ok(())
}

fn lift(r: &mut Ruf) -> Result<(), Fehler> {
    let (s, p) = figur(r, 1)?;
    r.gib_ganz(s.heben(p).map_or(-1, |i| i as i64));
    Ok(())
}

fn throw(r: &mut Ruf) -> Result<(), Fehler> {
    let oder = |i: usize, sonst: f64| if r.anzahl() > i { r.zahl(i) } else { Ok(sonst) };
    let v = (oder(1, 200.0)?, oder(2, -140.0)?);
    for (name, x, von) in [("vx", v.0, 0.0), ("vy", v.1, -1000.0)] {
        if !(von..=1000.0).contains(&x) { return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", name, von, 1000, x))); }
    }
    let (s, p) = figur(r, 3)?;
    r.gib_bool(s.werfen(p, v.0, v.1));
    Ok(())
}

fn carried(r: &mut Ruf) -> Result<(), Fehler> {
    let (s, p) = figur(r, 1)?;
    r.gib_ganz(s.f[p].last.map_or(-1, |l| l.0 as i64));
    Ok(())
}

fn save(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(&lauf(r)?.sichern()); Ok(()) }
fn restore(r: &mut Ruf) -> Result<(), Fehler> { let t = r.text(1)?; let s = spiel(r)?; f(r, s.laden(t)) }

// ---------------------------------------------------------------- Weltkarte

/// Das Spiel und die laufende Reise samt ihrer Weltkarte.
fn reise<'a>(r: &Ruf<'a>) -> Result<&'a mut Spiel, Fehler> {
    let s = spiel(r)?;
    if s.reise.is_some() { Ok(s) } else { Err(r.fehler("es laeuft keine Weltkarte -- erst HOP_WORLD_START")) }
}

fn worlds(r: &mut Ruf) -> Result<(), Fehler> { texte(r, &spiel(r)?.k.welten.iter().map(|w| &w.name).collect::<Vec<_>>()) }

fn world_start(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?.to_string();
    let s = spiel(r)?;
    let Some(i) = s.k.welten.iter().position(|w| gleich(&w.name, &name)) else {
        return Err(r.fehler(&format!("die Weltkarte {} gibt es nicht", name)));
    };
    s.reise = Some(weltkarte::anfangen(&s.k, i, &s.karte.name));
    Ok(())
}

fn world_go(r: &mut Ruf) -> Result<(), Fehler> {
    let (dx, dy) = (r.zahl(1)?, r.zahl(2)?);
    let s = reise(r)?;
    let Spiel { k, reise, geschafft, .. } = s;
    r.gib_bool(weltkarte::losgehen(k, reise.as_mut().unwrap(), (dx, dy), geschafft));
    Ok(())
}

fn world_step(r: &mut Ruf) -> Result<(), Fehler> {
    let dt = r.zahl(1)?;
    if !(dt >= 0.0) { return Err(r.fehler(&format!("dt sind die Sekunden seit dem letzten Bild, nicht {}", dt))); }
    let tempo = if r.anzahl() > 2 { r.zahl(2)? } else { 4.0 };
    if !(tempo > 0.0 && tempo <= 1000.0) { return Err(r.fehler(&format!("speed sind Felder je Sekunde, 0 bis 1000, nicht {}", tempo))); }
    let s = reise(r)?;
    r.gib_bool(weltkarte::gehen(s.reise.as_mut().unwrap(), (dt * tempo).min(1000.0)));
    Ok(())
}

/// Die Mitte der Figur auf der Weltkarte in Pixeln (eine Kachel je Feld).
fn welt_lage(s: &Spiel) -> (f64, f64) {
    let rs = s.reise.as_ref().unwrap();
    let (x, y) = weltkarte::lage(&s.k.welten[rs.welt], rs);
    let t = s.k.t as f64;
    ((x + 0.5) * t, (y + 0.5) * t)
}

fn world_x(r: &mut Ruf) -> Result<(), Fehler> { let s = reise(r)?; r.gib_zahl(welt_lage(s).0); Ok(()) }
fn world_y(r: &mut Ruf) -> Result<(), Fehler> { let s = reise(r)?; r.gib_zahl(welt_lage(s).1); Ok(()) }

fn world(r: &mut Ruf) -> Result<(), Fehler> {
    let s = reise(r)?;
    r.gib_text(&s.k.welten[s.reise.as_ref().unwrap().welt].name);
    Ok(())
}

fn world_title(r: &mut Ruf) -> Result<(), Fehler> {
    let name = text_oder(r, 1, "")?;
    let s = if name.is_empty() { reise(r)? } else { spiel(r)? };
    let i = if name.is_empty() { s.reise.as_ref().unwrap().welt } else {
        s.k.welten.iter().position(|w| gleich(&w.name, &name)).ok_or_else(|| r.fehler(&format!("die Weltkarte {} gibt es nicht", name)))?
    };
    r.gib_text(&s.k.welten[i].titel);
    Ok(())
}

fn world_level(r: &mut Ruf) -> Result<(), Fehler> {
    let s = reise(r)?;
    let rs = s.reise.as_ref().unwrap();
    let level = if rs.weg.is_some() { None } else { s.k.welten[rs.welt].knoten[rs.knoten].level.as_deref() };
    r.gib_text(level.unwrap_or(""));
    Ok(())
}

fn world_rows(r: &mut Ruf) -> Result<(), Fehler> {
    let s = reise(r)?;
    texte(r, &s.k.welten[s.reise.as_ref().unwrap().welt].reihen.iter().map(|z| &z.1).collect::<Vec<_>>())
}

fn world_state(r: &mut Ruf) -> Result<(), Fehler> {
    let (x, y) = (r.ganz(1)?, r.ganz(2)?);
    let s = reise(r)?;
    let w = &s.k.welten[s.reise.as_ref().unwrap().welt];
    let (x, y) = (i32::try_from(x).unwrap_or(-1), i32::try_from(y).unwrap_or(-1));
    r.gib_text(w.stand(x, y, &s.geschafft));
    Ok(())
}

fn level_done(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?.to_string();
    let s = spiel(r)?;
    let i = f(r, s.k.level(&name))?;
    r.gib_bool(s.geschafft.contains(&s.k.levels[i].name.to_lowercase()));
    Ok(())
}

fn level_set_done(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?.to_string();
    let ja = if r.anzahl() > 2 { r.schalter(2)? } else { true };
    let s = spiel(r)?;
    let i = f(r, s.k.level(&name))?;
    let n = s.k.levels[i].name.to_lowercase();
    if ja { s.geschafft.insert(n); } else { s.geschafft.remove(&n); }
    Ok(())
}

// --------------------------------------------------------- Kamera und Geist

fn camera_set(r: &mut Ruf) -> Result<(), Fehler> {
    let mut wie = [0.0, 0.0, 40.0, 16.0];
    for (i, (name, von)) in [("width", 1.0), ("height", 1.0), ("ahead", 0.0), ("zone", 0.0)].into_iter().enumerate() {
        if r.anzahl() > i + 1 { wie[i] = r.zahl(i + 1)?; }
        if !(von..=100_000.0).contains(&wie[i]) { return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", name, von, 100_000, wie[i]))); }
    }
    let p = kamera_von(r, 5)?;
    lauf(r)?.kamera_setzen((wie[0], wie[1], wie[2], wie[3]), p);
    Ok(())
}

/// Wessen Kamera das Argument `i` meint; `None` = die gemeinsame.
fn kamera_von(r: &Ruf, i: usize) -> Result<Option<usize>, Fehler> {
    if r.anzahl() <= i || r.ganz(i)? == -1 { return Ok(None); }
    Ok(Some(figur(r, i)?.1))
}

fn kamera(r: &Ruf) -> Result<(f64, f64), Fehler> {
    let p = kamera_von(r, 1)?;
    lauf(r)?.kamera_bild(p).ok_or_else(|| r.fehler(&match p {
        Some(p) => format!("Spieler {} hat noch keine eigene Kamera -- erst HOP_CAMERA_SET mit player", p),
        None => "es gibt noch keine Kamera -- erst HOP_CAMERA_SET".into(),
    }))
}

fn apart(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; r.gib_bool(s.getrennt); Ok(()) }

fn camera_x(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(kamera(r)?.0); Ok(()) }
fn camera_y(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(kamera(r)?.1); Ok(()) }

fn time(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(lauf(r)?.dauer as f64 * welt::DT); Ok(()) }

fn replay(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    r.gib_text(&s.spur.as_ref().map_or(String::new(), |t| t.text(&s.karte.name)));
    Ok(())
}

fn ghost_add(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let (spur, level) = f(r, Spur::aus(r.text(1)?))?;
    if !gleich(level, &s.karte.name) { return Err(r.fehler(&format!("der Lauf gehoert zum Level {}, nicht zu {}", level, s.karte.name))); }
    s.geister.push(spur);
    r.gib_ganz(s.geister.len() as i64 - 1);
    Ok(())
}

/// Der Geist am Argument 1.
fn geist<'a>(r: &Ruf<'a>) -> Result<(&'a mut Spiel, usize), Fehler> {
    let (s, n) = (lauf(r)?, r.ganz(1)?);
    if n >= 0 && (n as usize) < s.geister.len() { return Ok((s, n as usize)); }
    Err(r.fehler(&format!("den Geist {} gibt es nicht (im Level sind {})", n, s.geister.len())))
}

fn ghost_x(r: &mut Ruf) -> Result<(), Fehler> { let (s, i) = geist(r)?; r.gib_zahl(s.geist(i).0.0); Ok(()) }
fn ghost_y(r: &mut Ruf) -> Result<(), Fehler> { let (s, i) = geist(r)?; r.gib_zahl(s.geist(i).0.1); Ok(()) }
fn ghost_state(r: &mut Ruf) -> Result<(), Fehler> { let (s, i) = geist(r)?; r.gib_text(s.geist(i).1.map_or("gone", |z| z.name())); Ok(()) }
fn ghost_facing(r: &mut Ruf) -> Result<(), Fehler> { let (s, i) = geist(r)?; r.gib_ganz(s.geist(i).2 as i64); Ok(()) }
fn ghost_time(r: &mut Ruf) -> Result<(), Fehler> { let (s, i) = geist(r)?; r.gib_zahl(s.geister[i].sekunden()); Ok(()) }

modul!("hop",
    befehle: [
        befehl!("HOP_LOAD", "HOP_LOAD(path: STRING) AS HOP", load),
        befehl!("HOP_NEW", "HOP_NEW(source: STRING, name: STRING = \"hop\") AS HOP", new),
        befehl!("HOP_FREE", "HOP_FREE(hop: HOP)", free),
        befehl!("HOP_LEVELS", "HOP_LEVELS(hop: HOP) AS ARRAY OF STRING", levels),
        befehl!("HOP_LEVEL$", "HOP_LEVEL$(hop: HOP) AS STRING", level),
        befehl!("HOP_LEVEL_TITLE$", "HOP_LEVEL_TITLE$(hop: HOP, level: STRING = \"\") AS STRING", level_title),
        befehl!("HOP_LEVEL_START", "HOP_LEVEL_START(hop: HOP, level: STRING)", level_start),
        befehl!("HOP_LEVEL_LOAD", "HOP_LEVEL_LOAD(hop: HOP, path: STRING, layer: STRING = \"\")", level_load),
        befehl!("HOP_LEVEL_DONE", "HOP_LEVEL_DONE(hop: HOP, level: STRING) AS BOOLEAN", level_done),
        befehl!("HOP_LEVEL_SET_DONE", "HOP_LEVEL_SET_DONE(hop: HOP, level: STRING, done: BOOLEAN = TRUE)", level_set_done),
        befehl!("HOP_WORLDS", "HOP_WORLDS(hop: HOP) AS ARRAY OF STRING", worlds),
        befehl!("HOP_WORLD_START", "HOP_WORLD_START(hop: HOP, world: STRING)", world_start),
        befehl!("HOP_WORLD$", "HOP_WORLD$(hop: HOP) AS STRING", world),
        befehl!("HOP_WORLD_TITLE$", "HOP_WORLD_TITLE$(hop: HOP, world: STRING = \"\") AS STRING", world_title),
        befehl!("HOP_WORLD_GO", "HOP_WORLD_GO(hop: HOP, dx: FLOAT, dy: FLOAT) AS BOOLEAN", world_go),
        befehl!("HOP_WORLD_STEP", "HOP_WORLD_STEP(hop: HOP, dt: FLOAT, speed: FLOAT = 4) AS BOOLEAN", world_step),
        befehl!("HOP_WORLD_X", "HOP_WORLD_X(hop: HOP) AS FLOAT", world_x),
        befehl!("HOP_WORLD_Y", "HOP_WORLD_Y(hop: HOP) AS FLOAT", world_y),
        befehl!("HOP_WORLD_LEVEL$", "HOP_WORLD_LEVEL$(hop: HOP) AS STRING", world_level),
        befehl!("HOP_WORLD_ROWS", "HOP_WORLD_ROWS(hop: HOP) AS ARRAY OF STRING", world_rows),
        befehl!("HOP_WORLD_STATE$", "HOP_WORLD_STATE$(hop: HOP, col: INTEGER, row: INTEGER) AS STRING", world_state),
        befehl!("HOP_LEVEL_NEW", "HOP_LEVEL_NEW(hop: HOP, rows: ARRAY OF STRING, like: STRING = \"\")", level_new),
        befehl!("HOP_LEVEL_GET", "HOP_LEVEL_GET(hop: HOP, name: STRING [, fallback])", level_get),
        befehl!("HOP_LEVEL_WIDTH", "HOP_LEVEL_WIDTH(hop: HOP) AS INTEGER", level_width),
        befehl!("HOP_LEVEL_HEIGHT", "HOP_LEVEL_HEIGHT(hop: HOP) AS INTEGER", level_height),
        befehl!("HOP_WATER_Y", "HOP_WATER_Y(hop: HOP) AS INTEGER", water_y),
        befehl!("HOP_WATER_SET", "HOP_WATER_SET(hop: HOP, y: FLOAT, ms: INTEGER = 0)", water_set),
        befehl!("HOP_TILE_SIZE", "HOP_TILE_SIZE(hop: HOP) AS INTEGER", tile_size),
        befehl!("HOP_TILE$", "HOP_TILE$(hop: HOP, column: INTEGER, row: INTEGER) AS STRING", tile),
        befehl!("HOP_SET_TILE", "HOP_SET_TILE(hop: HOP, column: INTEGER, row: INTEGER, kind: STRING, image: INTEGER = -1, grip: FLOAT = -1) AS BOOLEAN", set_tile),
        befehl!("HOP_TILE_GRIP", "HOP_TILE_GRIP(hop: HOP, column: INTEGER, row: INTEGER) AS FLOAT", tile_grip),
        befehl!("HOP_TILES", "HOP_TILES(hop: HOP, column: INTEGER, row: INTEGER, columns: INTEGER, rows: INTEGER) AS ARRAY OF INTEGER", tiles),
        befehl!("HOP_SECRETS", "HOP_SECRETS(hop: HOP, found: BOOLEAN = FALSE) AS INTEGER", secrets),
        befehl!("HOP_COVER", "HOP_COVER(hop: HOP, column: INTEGER, row: INTEGER) AS FLOAT", cover),
        befehl!("HOP_LOOPS", "HOP_LOOPS(hop: HOP) AS INTEGER", loops),
        befehl!("HOP_LOOP_X", "HOP_LOOP_X(hop: HOP, loop: INTEGER) AS FLOAT", loop_x),
        befehl!("HOP_LOOP_Y", "HOP_LOOP_Y(hop: HOP, loop: INTEGER) AS FLOAT", loop_y),
        befehl!("HOP_LOOP_RADIUS", "HOP_LOOP_RADIUS(hop: HOP, loop: INTEGER) AS FLOAT", loop_radius),
        befehl!("HOP_SET_INPUT", "HOP_SET_INPUT(hop: HOP, x: FLOAT, y: FLOAT, jump: BOOLEAN, run: BOOLEAN = FALSE, dash: BOOLEAN = FALSE, player: INTEGER = 0)", set_input),
        befehl!("HOP_STEP", "HOP_STEP(hop: HOP, dt: FLOAT)", step),
        befehl!("HOP_X", "HOP_X(hop: HOP, player: INTEGER = 0) AS FLOAT", x),
        befehl!("HOP_Y", "HOP_Y(hop: HOP, player: INTEGER = 0) AS FLOAT", y),
        befehl!("HOP_VX", "HOP_VX(hop: HOP, player: INTEGER = 0) AS FLOAT", vx),
        befehl!("HOP_VY", "HOP_VY(hop: HOP, player: INTEGER = 0) AS FLOAT", vy),
        befehl!("HOP_STATE$", "HOP_STATE$(hop: HOP, player: INTEGER = 0) AS STRING", state),
        befehl!("HOP_ANGLE", "HOP_ANGLE(hop: HOP, player: INTEGER = 0) AS FLOAT", angle),
        befehl!("HOP_FACING", "HOP_FACING(hop: HOP, player: INTEGER = 0) AS INTEGER", facing),
        befehl!("HOP_ON_GROUND", "HOP_ON_GROUND(hop: HOP, player: INTEGER = 0) AS BOOLEAN", on_ground),
        befehl!("HOP_PUSH", "HOP_PUSH(hop: HOP, vx: FLOAT, vy: FLOAT, player: INTEGER = 0)", push),
        befehl!("HOP_SET_POS", "HOP_SET_POS(hop: HOP, x: FLOAT, y: FLOAT, player: INTEGER = 0)", set_pos),
        befehl!("HOP_SET", "HOP_SET(hop: HOP, name: STRING, value: FLOAT, player: INTEGER = 0)", set),
        befehl!("HOP_GET", "HOP_GET(hop: HOP, name: STRING, player: INTEGER = 0) AS FLOAT", get),
        befehl!("HOP_BOOST_LEFT", "HOP_BOOST_LEFT(hop: HOP, name: STRING) AS FLOAT", boost_left),
        befehl!("HOP_HURT", "HOP_HURT(hop: HOP, amount: INTEGER = 1, player: INTEGER = 0) AS BOOLEAN", hurt),
        befehl!("HOP_HEALTH", "HOP_HEALTH(hop: HOP, player: INTEGER = 0) AS INTEGER", health),
        befehl!("HOP_RESPAWN", "HOP_RESPAWN(hop: HOP, player: INTEGER = -1)", respawn),
        befehl!("HOP_SET_PLAYERS", "HOP_SET_PLAYERS(hop: HOP, count: INTEGER)", set_players),
        befehl!("HOP_PLAYERS", "HOP_PLAYERS(hop: HOP) AS INTEGER", players),
        befehl!("HOP_COUNT", "HOP_COUNT(hop: HOP, name: STRING) AS INTEGER", count),
        befehl!("HOP_SET_COUNT", "HOP_SET_COUNT(hop: HOP, name: STRING, value: INTEGER)", set_count),
        befehl!("HOP_NEXT$", "HOP_NEXT$(hop: HOP) AS STRING", next),
        befehl!("HOP_EVENT_THING", "HOP_EVENT_THING(hop: HOP) AS INTEGER", event_thing),
        befehl!("HOP_EVENT_PLAYER", "HOP_EVENT_PLAYER(hop: HOP) AS INTEGER", event_player),
        befehl!("HOP_EVENT_X", "HOP_EVENT_X(hop: HOP) AS FLOAT", event_x),
        befehl!("HOP_EVENT_Y", "HOP_EVENT_Y(hop: HOP) AS FLOAT", event_y),
        befehl!("HOP_EVENT_VALUE", "HOP_EVENT_VALUE(hop: HOP) AS INTEGER", event_value),
        befehl!("HOP_THINGS", "HOP_THINGS(hop: HOP, name: STRING = \"\") AS ARRAY OF INTEGER", things),
        befehl!("HOP_THING_KIND$", "HOP_THING_KIND$(hop: HOP, thing: INTEGER) AS STRING", thing_kind),
        befehl!("HOP_THING_TYPE$", "HOP_THING_TYPE$(hop: HOP, thing: INTEGER) AS STRING", thing_type),
        befehl!("HOP_THING_X", "HOP_THING_X(hop: HOP, thing: INTEGER) AS FLOAT", thing_x),
        befehl!("HOP_THING_Y", "HOP_THING_Y(hop: HOP, thing: INTEGER) AS FLOAT", thing_y),
        befehl!("HOP_THING_STATE$", "HOP_THING_STATE$(hop: HOP, thing: INTEGER) AS STRING", thing_state),
        befehl!("HOP_THING_GET", "HOP_THING_GET(hop: HOP, thing: INTEGER, name: STRING [, fallback])", thing_get),
        befehl!("HOP_THING_SET", "HOP_THING_SET(hop: HOP, thing: INTEGER, name: STRING, value)", thing_set),
        befehl!("HOP_THING_FACING", "HOP_THING_FACING(hop: HOP, thing: INTEGER) AS INTEGER", thing_facing),
        befehl!("HOP_THING_ADD", "HOP_THING_ADD(hop: HOP, name: STRING, x: FLOAT, y: FLOAT, player: INTEGER = 0) AS INTEGER", thing_add),
        befehl!("HOP_THING_REMOVE", "HOP_THING_REMOVE(hop: HOP, thing: INTEGER)", thing_remove),
        befehl!("HOP_THING_AT", "HOP_THING_AT(hop: HOP, x: FLOAT, y: FLOAT, name: STRING = \"\") AS INTEGER", thing_at),
        befehl!("HOP_THING_PUSH", "HOP_THING_PUSH(hop: HOP, thing: INTEGER, vx: FLOAT, vy: FLOAT)", thing_push),
        befehl!("HOP_THING_HURT", "HOP_THING_HURT(hop: HOP, thing: INTEGER, amount: INTEGER = 1) AS BOOLEAN", thing_hurt),
        befehl!("HOP_THING_SET_INPUT", "HOP_THING_SET_INPUT(hop: HOP, thing: INTEGER, x: FLOAT, y: FLOAT, jump: BOOLEAN = FALSE, run: BOOLEAN = FALSE, dash: BOOLEAN = FALSE)", thing_set_input),
        befehl!("HOP_ATTACK", "HOP_ATTACK(hop: HOP, reach: INTEGER, height: INTEGER = 0, amount: INTEGER = 1, player: INTEGER = 0) AS INTEGER", attack),
        befehl!("HOP_SHOOT", "HOP_SHOOT(hop: HOP, player: INTEGER = 0) AS INTEGER", shoot),
        befehl!("HOP_HOOK", "HOP_HOOK(hop: HOP, dx: FLOAT, dy: FLOAT, player: INTEGER = 0) AS BOOLEAN", hook),
        befehl!("HOP_DISMOUNT", "HOP_DISMOUNT(hop: HOP, player: INTEGER = 0) AS BOOLEAN", dismount),
        befehl!("HOP_LIFT", "HOP_LIFT(hop: HOP, player: INTEGER = 0) AS INTEGER", lift),
        befehl!("HOP_THROW", "HOP_THROW(hop: HOP, vx: FLOAT = 200, vy: FLOAT = -140, player: INTEGER = 0) AS BOOLEAN", throw),
        befehl!("HOP_CARRIED", "HOP_CARRIED(hop: HOP, player: INTEGER = 0) AS INTEGER", carried),
        befehl!("HOP_SAVE$", "HOP_SAVE$(hop: HOP) AS STRING", save),
        befehl!("HOP_RESTORE", "HOP_RESTORE(hop: HOP, state: STRING)", restore),
        befehl!("HOP_CAMERA_SET", "HOP_CAMERA_SET(hop: HOP, width: FLOAT, height: FLOAT, ahead: FLOAT = 40, zone: FLOAT = 16, player: INTEGER = -1)", camera_set),
        befehl!("HOP_CAMERA_X", "HOP_CAMERA_X(hop: HOP, player: INTEGER = -1) AS FLOAT", camera_x),
        befehl!("HOP_CAMERA_Y", "HOP_CAMERA_Y(hop: HOP, player: INTEGER = -1) AS FLOAT", camera_y),
        befehl!("HOP_APART", "HOP_APART(hop: HOP) AS BOOLEAN", apart),
        befehl!("HOP_TIME", "HOP_TIME(hop: HOP) AS FLOAT", time),
        befehl!("HOP_REPLAY$", "HOP_REPLAY$(hop: HOP) AS STRING", replay),
        befehl!("HOP_GHOST_ADD", "HOP_GHOST_ADD(hop: HOP, replay: STRING) AS INTEGER", ghost_add),
        befehl!("HOP_GHOST_X", "HOP_GHOST_X(hop: HOP, ghost: INTEGER) AS FLOAT", ghost_x),
        befehl!("HOP_GHOST_Y", "HOP_GHOST_Y(hop: HOP, ghost: INTEGER) AS FLOAT", ghost_y),
        befehl!("HOP_GHOST_STATE$", "HOP_GHOST_STATE$(hop: HOP, ghost: INTEGER) AS STRING", ghost_state),
        befehl!("HOP_GHOST_FACING", "HOP_GHOST_FACING(hop: HOP, ghost: INTEGER) AS INTEGER", ghost_facing),
        befehl!("HOP_GHOST_TIME", "HOP_GHOST_TIME(hop: HOP, ghost: INTEGER) AS FLOAT", ghost_time),
    ],
    arten: [art!("HOP", "HOP_FREE", Spiel)],
    abi: 2);

doku!(
    befehle: [
        ("HOP_LOAD", "liest Figur, Dinge und Level aus einer Datei (UTF-8); Fehler nennen Datei und Zeile",
                     "reads hero, things and levels from a file (UTF-8); errors name file and line"),
        ("HOP_NEW", "liest sie aus einem Text; name steht in Fehlern statt der Datei", "reads them from a text; name stands in errors instead of the file"),
        ("HOP_FREE", "gibt alles frei", "frees everything"),
        ("HOP_LEVELS", "die Namen der Level in der Datei", "the names of the levels in the file"),
        ("HOP_LEVEL$", "das laufende Level, \"\" ohne", "the running level, \"\" without one"),
        ("HOP_LEVEL_TITLE$", "der Titel eines Levels, ohne Namen der des laufenden", "the title of a level, without a name that of the running one"),
        ("HOP_LEVEL_START", "faengt ein Level der Datei an; Werte und Zaehler der Figur bleiben", "starts a level of the file; the hero's values and counts stay"),
        ("HOP_LEVEL_LOAD", "faengt eine Karte aus Tiled (JSON) an; layer waehlt die Kachelebene, sonst die erste", "starts a map from Tiled (JSON); layer picks the tile layer, otherwise the first"),
        ("HOP_LEVEL_NEW", "faengt ein Level aus Zeichenreihen an, mit den eigenen Zeichen des Levels like", "starts a level from rows of characters, with the own characters of the level like"),
        ("HOP_LEVEL_GET", "ein eigener Wert des laufenden Levels; fallback, wenn es ihn nicht gibt", "an own value of the running level; fallback if it has none"),
        ("HOP_LEVEL_WIDTH", "Breite des Levels in Pixeln", "width of the level in pixels"),
        ("HOP_LEVEL_HEIGHT", "Hoehe des Levels in Pixeln", "height of the level in pixels"),
        ("HOP_WATER_Y", "wo der Wasserspiegel steht (flood), in Pixeln; ohne Wasser die Unterkante des Levels", "where the water surface is (flood), in pixels; without water the bottom of the level"),
        ("HOP_WATER_SET", "laesst den Wasserspiegel in ms Millisekunden nach y gehen, 0 = sofort; die Unterkante des Levels = kein Wasser", "moves the water surface to y within ms milliseconds, 0 = at once; the bottom of the level = no water"),
        ("HOP_TILE_SIZE", "Seite einer Kachel in Pixeln", "side of a tile in pixels"),
        ("HOP_TILE$", "die Art einer Kachel (solid, slope_up ...), \"\" ausserhalb", "the kind of a tile (solid, slope_up ...), \"\" outside"),
        ("HOP_TILE_GRIP", "wie gut es auf einer Kachel haelt: 1 = fest, 0 = spiegelglatt", "how well a tile holds: 1 = firm, 0 = slick as glass"),
        ("HOP_SET_TILE", "setzt eine Kachel; FALSE, wenn dort gerade jemand im Weg ist", "sets a tile; FALSE if somebody is in the way there"),
        ("HOP_TILES", "die Bildnummern eines Ausschnitts, Reihe um Reihe: Zeichen der Karte oder GID aus Tiled, 0 = leer",
                      "the image numbers of a section, row by row: character of the map or GID from Tiled, 0 = empty"),
        ("HOP_SECRETS", "wie viele geheime Raeume das Level hat, mit found wie viele davon gefunden sind", "how many secret rooms the level has, with found how many of them have been found"),
        ("HOP_COVER", "wie dicht eine Kachel verdeckt ist: 1 = ganz (geheimer Raum), 0 = gar nicht", "how much a tile is covered: 1 = wholly (secret room), 0 = not at all"),
        ("HOP_LOOPS", "wie viele Loopings das Level hat", "how many loops the level has"),
        ("HOP_LOOP_X", "Mitte eines Loopings, waagerecht", "middle of a loop, horizontally"),
        ("HOP_LOOP_Y", "Mitte eines Loopings, senkrecht", "middle of a loop, vertically"),
        ("HOP_LOOP_RADIUS", "Halbmesser eines Loopings bis zu den Fuessen", "radius of a loop out to the feet"),
        ("HOP_SET_INPUT", "was der Spieler haelt: Richtung -1 bis 1, Springen, Rennen, Dash", "what the player holds: direction -1 to 1, jump, run, dash"),
        ("HOP_STEP", "rechnet die vergangenen Sekunden weiter", "moves on by the seconds that passed"),
        ("HOP_X", "Mitte der Fuesse zum Zeichnen", "middle of the feet for drawing"),
        ("HOP_Y", "Hoehe der Fuesse zum Zeichnen", "height of the feet for drawing"),
        ("HOP_VX", "Geschwindigkeit nach rechts in Pixeln je Sekunde", "speed to the right in pixels per second"),
        ("HOP_VY", "Geschwindigkeit nach unten in Pixeln je Sekunde", "speed downwards in pixels per second"),
        ("HOP_STATE$", "was die Figur tut: idle, run, brake, slip, jump, fall, glide, pound, duck, roll, spin, slide, hang, push, swing, climb, swim, dash, hurt, cannon, pipe, dead",
                       "what the hero does: idle, run, brake, slip, jump, fall, glide, pound, duck, roll, spin, slide, hang, push, swing, climb, swim, dash, hurt, cannon, pipe, dead"),
        ("HOP_ANGLE", "wie weit die Figur im Looping gekippt ist, in Grad im Uhrzeigersinn um die Fuesse; sonst 0", "how far the hero is tilted in a loop, in degrees clockwise about the feet; otherwise 0"),
        ("HOP_FACING", "Blickrichtung, 1 = rechts, -1 = links", "facing, 1 = right, -1 = left"),
        ("HOP_ON_GROUND", "steht die Figur?", "does the hero stand on something?"),
        ("HOP_PUSH", "stoesst die Figur; die Steuerung setzt kurz aus", "pushes the hero; the controls pause for a moment"),
        ("HOP_SET_POS", "versetzt die Figur (Mitte der Fuesse)", "moves the hero there (middle of the feet)"),
        ("HOP_SET", "aendert einen Wert der Figur, mit den Namen aus hero (speed, jump_height, air_jumps ...)", "changes a value of the hero, by the names of hero (speed, jump_height, air_jumps ...)"),
        ("HOP_GET", "ein Wert der Figur, dazu width und height, wie gross sie gerade ist (ohne Reittier), mount, das Reittier (-1 = keins), breath_left, wie viele Millisekunden die Luft noch reicht, und shots, wie oft sie schiessen kann (-1 = beliebig oft)",
                    "a value of the hero, also width and height, how big it is right now (without a mount), mount, the mount (-1 = none), breath_left, for how many milliseconds the air lasts, and shots, how often it can shoot (-1 = any number of times)"),
        ("HOP_BOOST_LEFT", "wie viele Millisekunden ein boost auf diesen Wert noch wirkt, 0 = keiner, -1 = bis zum naechsten Treffer", "for how many milliseconds a boost of this value lasts, 0 = none, -1 = until the next hit"),
        ("HOP_HURT", "verletzt die Figur; FALSE, solange sie nach einem Treffer sicher ist", "hurts the hero; FALSE while it is safe after a hit"),
        ("HOP_HEALTH", "Leben der Figur, 0 = tot", "the hero's health, 0 = dead"),
        ("HOP_RESPAWN", "stellt alle mit vollem Leben an den Start oder den letzten Speicherpunkt, lebende Gegner auf ihren Platz; mit player kommt nur dieser wieder, neben einem, der noch lebt",
                        "puts everyone with full health at the start or the last checkpoint, living enemies to their places; with player only that one returns, next to one who is still alive"),
        ("HOP_SET_PLAYERS", "so viele spielen mit, 1 bis 4; auch mitten im Level", "so many play along, 1 to 4; also in the middle of a level"),
        ("HOP_PLAYERS", "wie viele mitspielen", "how many play along"),
        ("HOP_COUNT", "wie viel gesammelt ist (gives)", "how much has been collected (gives)"),
        ("HOP_SET_COUNT", "setzt einen Zaehler", "sets a count"),
        ("HOP_NEXT$", "das naechste Ereignis, \"\" = keins mehr: jump, land, dash, splash, item, enter, checkpoint, spring, switch, door, locked, break, stomp, hit, phase, call, kill, shoot, burst, hurt, crush, dead, secret, loop, pipe, fire, warp, hook, mount, dismount, goal",
                      "the next event, \"\" = none left: jump, land, dash, splash, item, enter, checkpoint, spring, switch, door, locked, break, stomp, hit, phase, call, kill, shoot, burst, hurt, crush, dead, secret, loop, pipe, fire, warp, hook, mount, dismount, goal"),
        ("HOP_EVENT_THING", "das Ding des Ereignisses, -1 ohne", "the thing of the event, -1 without one"),
        ("HOP_EVENT_PLAYER", "der Spieler, dem es geschah, ab 0; -1 = keinem", "the player it happened to, from 0; -1 = none"),
        ("HOP_EVENT_X", "wo es geschah", "where it happened"),
        ("HOP_EVENT_Y", "wo es geschah", "where it happened"),
        ("HOP_EVENT_VALUE", "eine Zahl zum Ereignis: bei stomp der wievielte Tritt in Folge, ohne dazwischen den Boden zu beruehren; sonst 0", "a number for the event: for stomp which stomp in a row it was, without touching the ground in between; otherwise 0"),
        ("HOP_THINGS", "die Nummern der Dinge, die da sind, mit name nur diese, in jeder Phase", "the numbers of the things that are there, with name only those, in every phase"),
        ("HOP_THING_KIND$", "der Name des Dings in der Datei; bei einem Gegner mit phase der seiner Phase", "the thing's name in the file; for an enemy with phase that of its phase"),
        ("HOP_THING_TYPE$", "was fuer ein Ding es ist: item, mark, platform, enemy, shot, door, block, crate oder rope",
                            "what sort of thing it is: item, mark, platform, enemy, shot, door, block, crate or rope"),
        ("HOP_THING_X", "Mitte des Dings zum Zeichnen", "middle of the thing for drawing"),
        ("HOP_THING_Y", "Unterkante des Dings zum Zeichnen", "lower edge of the thing for drawing"),
        ("HOP_THING_STATE$", "idle, on (betreten, gedrueckt, broeckelt), open oder closed (Tuer), gone (weg); ein Gegner wie HOP_STATE$, dazu fly",
                             "idle, on (entered, pressed, crumbling), open or closed (door), gone; an enemy like HOP_STATE$, also fly"),
        ("HOP_THING_GET", "ein Wert des Dings: eigene, width, height, angle eines Gegners mit crawl, open einer Tuer, top_x und top_y eines Seils, left einer Plattform mit blink, eines Gegners im Panzer, eines Schalters auf Zeit und eines verlorenen Gegenstands, health, max_health und speed ... eines Gegners; fallback, wenn es ihn nicht gibt",
                          "a value of the thing: own ones, width, height, angle of an enemy with crawl, open of a door, top_x and top_y of a rope, left of a platform with blink, of an enemy in its shell, of a timed switch and of a lost item, health, max_health and speed ... of an enemy; fallback if there is none"),
        ("HOP_THING_SET", "aendert einen eigenen Wert, open einer Tuer oder health, speed ... eines Gegners", "changes an own value, open of a door or health, speed ... of an enemy"),
        ("HOP_THING_FACING", "Blickrichtung eines Gegners oder Schusses, 1 = rechts, -1 = links", "facing of an enemy or shot, 1 = right, -1 = left"),
        ("HOP_THING_ADD", "stellt ein Ding ins Level (Mitte der Unterkante) und liefert seine Nummer, -1 = kein Platz; ein Schuss fliegt, wohin die Figur schaut",
                          "puts a thing into the level (middle of the lower edge) and returns its number, -1 = no room; a shot flies where the hero looks"),
        ("HOP_THING_REMOVE", "nimmt ein Ding weg, ohne Ereignis", "takes a thing away, without an event"),
        ("HOP_THING_AT", "das Ding an dieser Stelle, -1 = keins; mit name nur ein solches", "the thing at this place, -1 = none; with name only such a one"),
        ("HOP_THING_PUSH", "stoesst einen Gegner oder lenkt einen Schuss um", "pushes an enemy or redirects a shot"),
        ("HOP_THING_HURT", "trifft einen Gegner; FALSE, solange er nach einem Treffer sicher ist", "hits an enemy; FALSE while it is safe after a hit"),
        ("HOP_THING_SET_INPUT", "lenkt einen Gegner mit free, wie HOP_SET_INPUT die Figur", "steers an enemy with free, like HOP_SET_INPUT the hero"),
        ("HOP_ATTACK", "ein Hieb nach vorn, reach Pixel weit; liefert, wie viele Gegner und Bloecke er traf", "a blow to the front, reach pixels far; returns how many enemies and blocks it hit"),
        ("HOP_LEVEL_DONE", "ob das Level geschafft ist: die Figur war am Ziel (bleibt ueber HOP_LEVEL_START und steht im Stand)", "whether the level is done: the hero reached the goal (stays across HOP_LEVEL_START and is in the saved state)"),
        ("HOP_LEVEL_SET_DONE", "setzt ein Level als geschafft oder nicht, etwa aus einem eigenen Spielstand", "marks a level done or not, say from a saved game of your own"),
        ("HOP_WORLDS", "die Namen der Weltkarten (world) in der Datei", "the names of the world maps (world) in the file"),
        ("HOP_WORLD_START", "betritt eine Weltkarte: am Knoten des zuletzt angefangenen Levels, sonst am Anfang @", "enters a world map: at the node of the level started last, otherwise at the start @"),
        ("HOP_WORLD$", "der Name der laufenden Weltkarte", "the name of the running world map"),
        ("HOP_WORLD_TITLE$", "der Titel einer Weltkarte (world name \"Titel\"), ohne Namen der laufenden", "the title of a world map (world name \"Title\"), without a name the running one's"),
        ("HOP_WORLD_GO", "geht los in die Richtung (die groessere von dx, dy zaehlt), wenn dort ein Weg ist und ein Ende davon geschafft. FALSE = kein Weg, gesperrt oder schon unterwegs", "sets off in the direction (the larger of dx, dy counts) if there is a path and one end of it is done. FALSE = no path, locked or already walking"),
        ("HOP_WORLD_STEP", "geht dt Sekunden weiter, speed Felder je Sekunde; TRUE, wenn sie dabei an einem Knoten ankam", "walks on for dt seconds, speed fields per second; TRUE when it arrived at a node"),
        ("HOP_WORLD_X", "wo die Figur auf der Weltkarte steht, Mitte in Pixeln (ein Feld = eine Kachel)", "where the hero stands on the world map, centre in pixels (one field = one tile)"),
        ("HOP_WORLD_Y", "ebenso senkrecht", "the same, vertically"),
        ("HOP_WORLD_LEVEL$", "das Level des Knotens, an dem sie steht; leer am Anfang und unterwegs", "the level of the node it stands on; empty at the start and while walking"),
        ("HOP_WORLD_ROWS", "die Reihen der Karte, wie sie in der Datei stehen", "the rows of the map as they stand in the file"),
        ("HOP_WORLD_STATE$", "ein Feld der Karte: leer, path, start, done (geschafft), open (erreichbar) oder locked", "a field of the map: empty, path, start, done, open (reachable) or locked"),
        ("HOP_DISMOUNT", "steigt vom Reittier (ride unter item) ab; es bleibt stehen, wo es war. FALSE = sie reitet nicht", "gets off the mount (ride in item); it stays where it was. FALSE = the hero is not riding"),
        ("HOP_HOOK", "wirft den Enterhaken (hook unter hero) in diese Richtung; liefert, ob er griff. Er greift nur in der Luft, in die erste feste Kachel ueber ihr in Reichweite", "throws the grappling hook (hook in hero) in this direction; returns whether it caught. It only works in the air, into the first solid tile above the hero within reach"),
        ("HOP_SHOOT", "die Figur schiesst nach vorn, wie unter hero bei shoot steht; liefert den Schuss, -1 = gerade nicht", "the hero shoots to the front, as shoot says in hero; returns the shot, -1 = not now"),
        ("HOP_LIFT", "hebt die Kiste vor der Figur ueber den Kopf und liefert ihre Nummer, -1 = keine da oder kein Platz",
                     "lifts the crate in front of the hero overhead and returns its number, -1 = none there or no room"),
        ("HOP_THROW", "wirft die getragene Kiste nach vorn, mit vx 0 stellt sie sie ab; FALSE = kein Platz",
                      "throws the carried crate to the front, with vx 0 it is put down; FALSE = no room"),
        ("HOP_CARRIED", "die Nummer der Kiste, die die Figur traegt, -1 = keine", "the number of the crate the hero carries, -1 = none"),
        ("HOP_SAVE$", "was geschafft ist, als Text", "what has been achieved, as a text"),
        ("HOP_RESTORE", "liest einen Stand von HOP_SAVE$; die Figur steht am letzten Speicherpunkt", "reads a state from HOP_SAVE$; the hero stands at the last checkpoint"),
        ("HOP_CAMERA_SET", "stellt die Kamera ein: so viele Pixel der Welt sind zu sehen, so weit schaut sie voraus, so weit laeuft die Figur, ehe sie mitgeht",
                           "sets up the camera: so many pixels of the world are visible, it looks so far ahead, the hero walks so far before it follows"),
        ("HOP_CAMERA_X", "linker Rand des Bilds in der Welt, fuer CAMERA_SET", "left edge of the picture in the world, for CAMERA_SET"),
        ("HOP_CAMERA_Y", "oberer Rand des Bilds in der Welt, fuer CAMERA_SET", "upper edge of the picture in the world, for CAMERA_SET"),
        ("HOP_APART", "passen gerade nicht alle Spieler in ein Bild? Dann ist es Zeit, es zu teilen", "do the players not fit into one picture right now? Then it is time to split it"),
        ("HOP_TIME", "Sekunden seit dem Anfang des Levels; am Ziel bleibt die Uhr stehen", "seconds since the level started; the clock stops at the goal"),
        ("HOP_REPLAY$", "der Lauf durch das Level als Text, fuer HOP_GHOST_ADD; nach HOP_RESTORE mitten im Level leer",
                        "the run through the level as a text, for HOP_GHOST_ADD; empty after HOP_RESTORE in the middle of a level"),
        ("HOP_GHOST_ADD", "laesst einen Lauf von HOP_REPLAY$ als Geist mitlaufen, bis das naechste Level anfaengt; liefert seine Nummer",
                          "lets a run from HOP_REPLAY$ come along as a ghost until the next level starts; returns its number"),
        ("HOP_GHOST_X", "Mitte der Fuesse des Geists", "middle of the ghost's feet"),
        ("HOP_GHOST_Y", "Hoehe der Fuesse des Geists", "height of the ghost's feet"),
        ("HOP_GHOST_STATE$", "was der Geist tut, wie HOP_STATE$; gone, wenn sein Lauf vorbei ist", "what the ghost does, like HOP_STATE$; gone when its run is over"),
        ("HOP_GHOST_FACING", "Blickrichtung des Geists, 1 = rechts, -1 = links", "facing of the ghost, 1 = right, -1 = left"),
        ("HOP_GHOST_TIME", "wie viele Sekunden der Lauf des Geists dauerte", "how many seconds the ghost's run took"),
    ],
    meldungen: [
        // Anbindung
        ("es laeuft kein Level -- erst HOP_LEVEL_START", "no level is running -- HOP_LEVEL_START first"),
        ("es laeuft keine Weltkarte -- erst HOP_WORLD_START", "no world map is running -- HOP_WORLD_START first"),
        ("die Weltkarte {} gibt es nicht", "there is no world map {}"),
        ("speed sind Felder je Sekunde, 0 bis 1000, nicht {}", "speed is fields per second, 0 to 1000, not {}"),
        ("world {} gibt es schon", "world {} already exists"),
        ("world {}: es fehlt map", "world {}: map is missing"),
        ("world {}: auf der Karte fehlt der Anfang @", "world {}: the start @ is missing on the map"),
        ("{} ist auf der Weltkarte schon vergeben", "{} is already taken on the world map"),
        ("@ steht zweimal auf der Weltkarte", "@ stands twice on the world map"),
        ("{} steht auf der Weltkarte ohne = (o = level)", "{} stands on the world map without = (o = level)"),
        ("der Weg in Spalte {} endet ohne Knoten", "the path in column {} ends without a node"),
        ("der Weg in Spalte {} verzweigt sich ohne Knoten", "the path in column {} branches without a node"),
        ("eine Weltkarte kennt map und Zeichen fuer Level (o = level), nicht '{}'", "a world map knows map and characters for levels (o = level), not '{}'"),
        ("{}: es fehlt ein Level", "{}: a level is missing"),
        ("{} ist {} -- moeglich sind -10000000 bis 10000000", "{} is {} -- possible are -10000000 to 10000000"),
        ("{} muss BOOLEAN, INTEGER, FLOAT oder STRING sein (Arg {})", "{} must be BOOLEAN, INTEGER, FLOAT or STRING (arg {})"),
        ("das Ding {} gibt es nicht (das Level hat {})", "there is no thing {} (the level has {})"),
        ("{} ist groesser als 16 MB", "{} is larger than 16 MB"),
        ("kann {} nicht lesen: {}", "cannot read {}: {}"),
        ("{} ist kein UTF-8", "{} is not UTF-8"),
        ("rows muss ein Feld aus Texten sein", "rows must be an array of texts"),
        ("rows[{}]: {}", "rows[{}]: {}"),
        ("die Kachel {}, {} liegt ausserhalb ({} x {})", "the tile {}, {} lies outside ({} x {})"),
        ("die Kachelart '{}' gibt es nicht", "there is no kind of tile '{}'"),
        ("ein Ausschnitt von {} x {} Kacheln geht nicht", "a section of {} x {} tiles is not possible"),
        ("dt sind die Sekunden seit dem letzten Bild, nicht {}", "dt is the seconds since the last frame, not {}"),
        ("den Spieler {} gibt es nicht (Anzahl: {})", "there is no player {} (count: {})"),
        ("bei {}, {} ist kein Platz fuer die Figur", "at {}, {} there is no room for the hero"),
        ("die Figur hat keinen Wert {} -- es gibt {}", "the hero has no value {} -- there are {}"),
        ("{} muss {} bis {} sein, nicht {}", "{} must be {} to {}, not {}"),
        ("amount muss mindestens 1 sein, nicht {}", "amount must be at least 1, not {}"),
        ("nichts zaehlt {} (gives oder HOP_SET_COUNT)", "nothing counts {} (gives or HOP_SET_COUNT)"),
        ("'{}' ist kein Name", "'{}' is not a name"),
        ("ein Ding {} gibt es nicht", "there is no thing {}"),
        ("{} hat keinen Wert {}", "{} has no value {}"),
        ("am Start von {} ist kein Platz fuer die Figur ({} x {})", "at the start of {} there is no room for the hero ({} x {})"),
        ("am Speicherpunkt ist kein Platz fuer die Figur", "at the checkpoint there is no room for the hero"),
        ("{} steckt in {} bei {}, {} in einer Wand", "{} is stuck in a wall in {} at {}, {}"),
        ("das Level hat schon {} Dinge", "the level already has {} things"),
        ("{} laesst sich nicht stossen", "{} cannot be pushed"),
        ("{} ist kein Gegner (enemy)", "{} is not an enemy"),
        ("{} lenkt sich selbst (ohne free in der Datei)", "{} steers itself (no free in the file)"),
        ("das ist kein Stand von HOP_SAVE$", "this is not a state from HOP_SAVE$"),
        ("der Stand gehoert zum Level {} -- erst das anfangen", "the state belongs to the level {} -- start that first"),
        ("es gibt noch keine Kamera -- erst HOP_CAMERA_SET", "there is no camera yet -- HOP_CAMERA_SET first"),
        ("Spieler {} hat noch keine eigene Kamera -- erst HOP_CAMERA_SET mit player", "player {} has no camera of their own yet -- HOP_CAMERA_SET with player first"),
        ("das ist kein Lauf von HOP_REPLAY$", "this is not a run from HOP_REPLAY$"),
        ("der Lauf gehoert zum Level {}, nicht zu {}", "the run belongs to the level {}, not to {}"),
        ("den Geist {} gibt es nicht (im Level sind {})", "there is no ghost {} (the level has {})"),
        ("den Looping {} gibt es nicht (im Level sind {})", "there is no loop {} (the level has {})"),
        // Lesen der Datei
        ("der Raum {} {} {} {} ragt aus dem Level ({} x {} Kacheln)", "the room {} {} {} {} sticks out of the level ({} x {} tiles)"),
        ("der Looping {} {} {} ragt aus dem Level ({} x {} Kacheln)", "the loop {} {} {} sticks out of the level ({} x {} tiles)"),
        ("ein Text in \"...\" endet nicht", "a text in \"...\" does not end"),
        ("{}: es fehlt eine Zahl", "{}: a number is missing"),
        ("{}: hier steht '{}' statt einer Zahl", "{}: here stands '{}' instead of a number"),
        ("leads kennt up, down, left und right, nicht '{}'", "leads knows up and down, not '{}'"),
        ("{} braucht eine ganze Zahl von {} bis {}, nicht {}", "{} needs a whole number from {} to {}, not {}"),
        ("am Ende steht noch '{}'", "at the end there is still '{}'"),
        ("ein Wert ist eine Zahl, \"Text\", true oder false, nicht '{}'", "a value is a number, \"text\", true or false, not '{}'"),
        ("in der Karte steht ein Leerzeichen (leer ist .)", "there is a space in the map (empty is .)"),
        ("unter tile steht nichts", "nothing stands below tile"),
        ("vor der ersten eingerueckten Zeile fehlt ein Kopf (hero, item, level ...)", "before the first indented line a heading is missing (hero, item, level ...)"),
        ("map steht schon da", "map is already there"),
        ("ein Level kennt map, room, secret, loop, scroll, flood, wheel, einzelne Zeichen (o = name) und eigene Werte (name = 1), nicht '{}'", "a level knows map, room, secret, loop, scroll, flood, wheel, single characters (o = name) and own values (name = 1), not '{}'"),
        ("tilt: eine Wippe faehrt nicht (move)", "tilt: a seesaw does not move (move)"),
        ("wheel: eine Umdrehung dauert mindestens 100 ms (negativ = gegen den Uhrzeigersinn)", "wheel: one turn takes at least 100 ms (negative = counterclockwise)"),
        ("wheel: es fehlt der Name der Gondel", "wheel: the name of the gondola is missing"),
        ("die Nabe {} {} liegt ausserhalb des Levels ({} x {} Kacheln)", "the hub {} {} lies outside the level ({} x {} tiles)"),
        ("flood: nach der Reihe, bis zu der es geht, fehlt die Zeit in ms", "flood: after the row it goes to, the time in ms is missing"),
        ("flood: loop braucht eine zweite Reihe und eine Zeit", "flood: loop needs a second row and a time"),
        ("flood steht schon da", "flood is already there"),
        ("flood {} liegt unter dem Level ({} Kacheln hoch)", "flood {} lies below the level ({} tiles high)"),
        ("{} steht hier ohne =", "{} stands here without ="),
        ("{}: es fehlt ein Name", "{}: a name is missing"),
        ("@ ist der Start der Figur", "@ is the start of the hero"),
        ("'{}' ist weder eine Kachelart noch ein Ding der Datei", "'{}' is neither a kind of tile nor a thing of the file"),
        ("{} steht schon da", "{} is already there"),
        ("tile braucht eine gerade Zahl, nicht {}", "tile needs an even number, not {}"),
        ("{} braucht friendly, sonst trifft er die Figur", "{} needs friendly, otherwise it hits the hero"),
        ("{} braucht gives mit mehr als 0, sonst gibt es nichts zu verlieren", "{} needs gives above 0, otherwise there is nothing to lose"),
        ("in {} steht unter hero kein shoot", "{} has no shoot in hero"),
        ("in {} steht unter hero kein hook", "{} has no hook in hero"),
        ("dx und dy sind beide 0 -- wohin soll der Haken?", "dx and dy are both 0 -- where should the hook go?"),
        ("ohne Einzug steht {} oder world, nicht '{}'", "without indentation stands {} or world, not '{}'"),
        ("{} steht hier fuer ein Ding der Art {}", "{} stands here for a thing of the kind {}"),
        ("{}: hier steht '{}' statt eines Namens", "{}: here stands '{}' instead of a name"),
        ("hier steht '{}' statt eines Namens", "here stands '{}' instead of a name"),
        ("level {} gibt es schon", "level {} already exists"),
        ("{} ist schon eine Kachelart", "{} is already a kind of tile"),
        ("{} gibt es schon", "{} already exists"),
        ("{} kennt '{}' nicht -- es gibt {}", "{} does not know '{}' -- there are {}"),
        ("das Level {} gibt es nicht", "there is no level {}"),
        ("das Level {} hat keine Karte", "the level {} has no map"),
        ("die Karte hat {} x {} Kacheln, hoechstens {} sind moeglich", "the map has {} x {} tiles, at most {} are possible"),
        ("das Zeichen '{}' kennt das Level nicht", "the level does not know the character '{}'"),
        ("es fehlt der Start der Figur (@)", "the start of the hero is missing (@)"),
        // Tiled
        ("{} ist kein JSON: {}", "{} is not JSON: {}"),
        ("{} ist keine Karte aus Tiled (JSON)", "{} is not a map from Tiled (JSON)"),
        ("Kachel {}: die Art '{}' gibt es nicht", "tile {}: there is no kind '{}'"),
        ("Kachel {}: grip muss 0 bis 1 sein, nicht {}", "tile {}: grip must be 0 to 1, not {}"),
        ("grip steht hier nur bei einer Kachel -- bei {} gehoert es unter den Kopf", "grip only follows a tile here -- for {} it goes below the head"),
        ("{}: die Kacheln muessen quadratisch sein, mit gerader Seite von 4 bis {}", "{}: the tiles must be square, with an even side from 4 to {}"),
        ("{} hat keine Kachelebene", "{} has no tile layer"),
        ("{} hat keine Kachelebene {}", "{} has no tile layer {}"),
        ("{}: die Kacheln muessen als CSV gespeichert sein (Karteneigenschaften in Tiled)", "{}: the tiles must be saved as CSV (map properties in Tiled)"),
        ("{}: die Ebene nennt {} x {} Kacheln und hat {}", "{}: the layer names {} x {} tiles and has {}"),
        ("{}: der Looping ({}, {}) ist zu klein oder hat kein Tempo", "{}: the loop ({}, {}) is too small or has no speed"),
        ("{}: das Objekt {} ({}, {}) steht nicht in der .hop-Datei", "{}: the object {} ({}, {}) is not in the .hop file"),
        ("{}: es fehlt ein Objekt mit dem Typ start", "{}: an object with the type start is missing"),
    ]);
