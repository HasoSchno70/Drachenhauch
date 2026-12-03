//! Jump-and-Run-Spiele fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md). Die Welt steht in `welt.rs`, die Figur in
//! `figur.rs`, der Ablauf in `spiel.rs`, die Dateien lesen `sprache.rs` und
//! `tiled.rs` (alles ohne Laufzeit pruefbar), hier nur die Anbindung.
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
#[cfg(test)]
mod proben;
mod spiel;
mod sprache;
mod tiled;
mod welt;

use figur::Eingabe;
use spiel::Spiel;
use sprache::{gleich, ist_name, W};
use welt::{Art, Kachel, Sorte, ARTEN};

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

fn set_tile(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let Some(i) = kachel_lage(r, s, 1)? else {
        return Err(r.fehler(&format!("die Kachel {}, {} liegt ausserhalb ({} x {})", r.ganz(1)?, r.ganz(2)?, s.w.breite, s.w.hoehe)));
    };
    let name = r.text(3)?;
    let art = Art::aus(name).ok_or_else(|| r.fehler(&format!("die Kachelart '{}' gibt es nicht", name)))?;
    let bild = r.ganz_oder(4, -1)?;
    let bild = if art == Art::Leer && bild < 0 { 0 } else if bild >= 0 { bild } else {
        // So, wie das Level diese Art sonst zeichnet.
        s.karte.kacheln.iter().find(|k| k.art == art).map(|k| k.bild)
            .unwrap_or_else(|| ARTEN.iter().find(|a| a.1 == art).map_or(0, |a| a.2 as i64))
    };
    r.gib_bool(s.kachel_setzen(i, Kachel { art, bild }));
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

fn set_input(r: &mut Ruf) -> Result<(), Fehler> {
    let achse = |x: f64| if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) };
    let e = Eingabe { x: achse(r.zahl(1)?), y: achse(r.zahl(2)?), sprung: r.schalter(3)?, rennen: schalter_oder(r, 4)?, dash: schalter_oder(r, 5)? };
    lauf(r)?.f.eingeben(e);
    Ok(())
}

fn step(r: &mut Ruf) -> Result<(), Fehler> {
    let dt = r.zahl(1)?;
    if !(dt >= 0.0) { return Err(r.fehler(&format!("dt sind die Sekunden seit dem letzten Bild, nicht {}", dt))); }
    lauf(r)?.schritt(dt);
    Ok(())
}

fn x(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(lauf(r)?.bild().0); Ok(()) }
fn y(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(lauf(r)?.bild().1); Ok(()) }
fn vx(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(lauf(r)?.f.vx); Ok(()) }
fn vy(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(lauf(r)?.f.vy); Ok(()) }
fn state(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(lauf(r)?.f.zustand.name()); Ok(()) }
fn facing(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(lauf(r)?.f.blick as i64); Ok(()) }
fn on_ground(r: &mut Ruf) -> Result<(), Fehler> { r.gib_bool(lauf(r)?.f.boden); Ok(()) }

fn push(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (zahl(r, 1, "vx")?, zahl(r, 2, "vy")?);
    let s = lauf(r)?;
    if !s.f.tot() { s.f.stossen(a, b); }
    Ok(())
}

fn set_pos(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (zahl(r, 1, "x")?, zahl(r, 2, "y")?);
    let s = lauf(r)?;
    if !s.versetzen(a.round() as i32, b.round() as i32) {
        return Err(r.fehler(&format!("bei {}, {} ist kein Platz fuer die Figur", a, b)));
    }
    Ok(())
}

fn set(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let (name, x) = (r.text(1)?.to_lowercase(), r.zahl(2)?);
    match s.f.k.setzen(&name, x) {
        None => return Err(r.fehler(&format!("die Figur hat keinen Wert {} -- es gibt {}", name, figur::Werte::NAMEN.join(", ")))),
        Some(Err((a, b))) => return Err(r.fehler(&format!("{} muss {} bis {} sein, nicht {}", name, a, b, x))),
        Some(Ok(())) => {}
    }
    s.f.leben = s.f.leben.min(s.f.k.health as i64);
    Ok(())
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let name = r.text(1)?.to_lowercase();
    match (name.as_str(), s.f.k.lesen(&name)) {
        ("width", _) => r.gib_zahl(s.f.w as f64),
        ("height", _) => r.gib_zahl(s.f.h as f64),
        (_, Some(x)) => r.gib_zahl(x),
        _ => return Err(r.fehler(&format!("die Figur hat keinen Wert {} -- es gibt {}", name, figur::Werte::NAMEN.join(", ")))),
    }
    Ok(())
}

// ---------------------------------------------------------- Leben, Zaehler

fn hurt(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz_oder(1, 1)?;
    if n < 1 { return Err(r.fehler(&format!("amount muss mindestens 1 sein, nicht {}", n))); }
    r.gib_bool(lauf(r)?.verletzen(n));
    Ok(())
}

fn health(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(lauf(r)?.f.leben); Ok(()) }
fn respawn(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; f(r, s.wieder()) }

fn count(r: &mut Ruf) -> Result<(), Fehler> {
    let s = spiel(r)?;
    let name = r.text(1)?;
    match s.zaehler.get(&name.to_lowercase()) {
        Some(n) => r.gib_ganz(*n),
        None if s.k.bauten.iter().any(|b| b.gibt.as_ref().is_some_and(|g| gleich(&g.0, name))) => r.gib_ganz(0),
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
    s.jetzt = s.warten.pop_front().unwrap_or(spiel::Ereignis { ding: -1, ..Default::default() });
    r.gib_text(s.jetzt.art);
    Ok(())
}

fn event_thing(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(spiel(r)?.jetzt.ding); Ok(()) }
fn event_x(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(spiel(r)?.jetzt.x); Ok(()) }
fn event_y(r: &mut Ruf) -> Result<(), Fehler> { r.gib_zahl(spiel(r)?.jetzt.y); Ok(()) }

// ------------------------------------------------------------------- Dinge

fn things(r: &mut Ruf) -> Result<(), Fehler> {
    let name = text_oder(r, 1, "")?;
    let s = lauf(r)?;
    let nur = if name.is_empty() { None } else {
        match s.k.bauten.iter().position(|b| gleich(&b.name, &name)) {
            Some(i) => Some(i),
            None => return Err(r.fehler(&format!("ein Ding {} gibt es nicht", name))),
        }
    };
    ganze(r, s.w.dinge.iter().enumerate().filter(|(_, d)| d.da && nur.is_none_or(|n| n == d.bau)).map(|(i, _)| i as i64).collect())
}

fn thing_kind(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    r.gib_text(&s.k.bauten[s.w.dinge[ding(r, s)?].bau].name);
    Ok(())
}

fn thing_x(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; r.gib_zahl(s.ding_bild(ding(r, s)?).0); Ok(()) }
fn thing_y(r: &mut Ruf) -> Result<(), Fehler> { let s = lauf(r)?; r.gib_zahl(s.ding_bild(ding(r, s)?).1); Ok(()) }

fn thing_state(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let d = &s.w.dinge[ding(r, s)?];
    r.gib_text(match d.sorte { _ if !d.da => "gone", Sorte::Marke if d.an => "on", _ => "idle" });
    Ok(())
}

fn thing_get(r: &mut Ruf) -> Result<(), Fehler> {
    let s = lauf(r)?;
    let d = &s.w.dinge[ding(r, s)?];
    let b = &s.k.bauten[d.bau];
    let name = r.text(2)?;
    match name.to_lowercase().as_str() {
        "width" => r.gib_ganz(d.w as i64),
        "height" => r.gib_ganz(d.h as i64),
        n => match b.werte.iter().find(|(x, _)| x.to_lowercase() == n) {
            Some((_, w)) => gib_wert(r, w),
            None if r.anzahl() > 3 => gib_wert(r, &wert_lesen(r, 3, "fallback")?),
            None => return Err(r.fehler(&format!("{} hat keinen Wert {}", b.name, name))),
        },
    }
    Ok(())
}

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
        befehl!("HOP_LEVEL_NEW", "HOP_LEVEL_NEW(hop: HOP, rows: ARRAY OF STRING, like: STRING = \"\")", level_new),
        befehl!("HOP_LEVEL_WIDTH", "HOP_LEVEL_WIDTH(hop: HOP) AS INTEGER", level_width),
        befehl!("HOP_LEVEL_HEIGHT", "HOP_LEVEL_HEIGHT(hop: HOP) AS INTEGER", level_height),
        befehl!("HOP_TILE_SIZE", "HOP_TILE_SIZE(hop: HOP) AS INTEGER", tile_size),
        befehl!("HOP_TILE$", "HOP_TILE$(hop: HOP, column: INTEGER, row: INTEGER) AS STRING", tile),
        befehl!("HOP_SET_TILE", "HOP_SET_TILE(hop: HOP, column: INTEGER, row: INTEGER, kind: STRING, image: INTEGER = -1) AS BOOLEAN", set_tile),
        befehl!("HOP_TILES", "HOP_TILES(hop: HOP, column: INTEGER, row: INTEGER, columns: INTEGER, rows: INTEGER) AS ARRAY OF INTEGER", tiles),
        befehl!("HOP_SET_INPUT", "HOP_SET_INPUT(hop: HOP, x: FLOAT, y: FLOAT, jump: BOOLEAN, run: BOOLEAN = FALSE, dash: BOOLEAN = FALSE)", set_input),
        befehl!("HOP_STEP", "HOP_STEP(hop: HOP, dt: FLOAT)", step),
        befehl!("HOP_X", "HOP_X(hop: HOP) AS FLOAT", x),
        befehl!("HOP_Y", "HOP_Y(hop: HOP) AS FLOAT", y),
        befehl!("HOP_VX", "HOP_VX(hop: HOP) AS FLOAT", vx),
        befehl!("HOP_VY", "HOP_VY(hop: HOP) AS FLOAT", vy),
        befehl!("HOP_STATE$", "HOP_STATE$(hop: HOP) AS STRING", state),
        befehl!("HOP_FACING", "HOP_FACING(hop: HOP) AS INTEGER", facing),
        befehl!("HOP_ON_GROUND", "HOP_ON_GROUND(hop: HOP) AS BOOLEAN", on_ground),
        befehl!("HOP_PUSH", "HOP_PUSH(hop: HOP, vx: FLOAT, vy: FLOAT)", push),
        befehl!("HOP_SET_POS", "HOP_SET_POS(hop: HOP, x: FLOAT, y: FLOAT)", set_pos),
        befehl!("HOP_SET", "HOP_SET(hop: HOP, name: STRING, value: FLOAT)", set),
        befehl!("HOP_GET", "HOP_GET(hop: HOP, name: STRING) AS FLOAT", get),
        befehl!("HOP_HURT", "HOP_HURT(hop: HOP, amount: INTEGER = 1) AS BOOLEAN", hurt),
        befehl!("HOP_HEALTH", "HOP_HEALTH(hop: HOP) AS INTEGER", health),
        befehl!("HOP_RESPAWN", "HOP_RESPAWN(hop: HOP)", respawn),
        befehl!("HOP_COUNT", "HOP_COUNT(hop: HOP, name: STRING) AS INTEGER", count),
        befehl!("HOP_SET_COUNT", "HOP_SET_COUNT(hop: HOP, name: STRING, value: INTEGER)", set_count),
        befehl!("HOP_NEXT$", "HOP_NEXT$(hop: HOP) AS STRING", next),
        befehl!("HOP_EVENT_THING", "HOP_EVENT_THING(hop: HOP) AS INTEGER", event_thing),
        befehl!("HOP_EVENT_X", "HOP_EVENT_X(hop: HOP) AS FLOAT", event_x),
        befehl!("HOP_EVENT_Y", "HOP_EVENT_Y(hop: HOP) AS FLOAT", event_y),
        befehl!("HOP_THINGS", "HOP_THINGS(hop: HOP, name: STRING = \"\") AS ARRAY OF INTEGER", things),
        befehl!("HOP_THING_KIND$", "HOP_THING_KIND$(hop: HOP, thing: INTEGER) AS STRING", thing_kind),
        befehl!("HOP_THING_X", "HOP_THING_X(hop: HOP, thing: INTEGER) AS FLOAT", thing_x),
        befehl!("HOP_THING_Y", "HOP_THING_Y(hop: HOP, thing: INTEGER) AS FLOAT", thing_y),
        befehl!("HOP_THING_STATE$", "HOP_THING_STATE$(hop: HOP, thing: INTEGER) AS STRING", thing_state),
        befehl!("HOP_THING_GET", "HOP_THING_GET(hop: HOP, thing: INTEGER, name: STRING [, fallback])", thing_get),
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
        ("HOP_LEVEL_WIDTH", "Breite des Levels in Pixeln", "width of the level in pixels"),
        ("HOP_LEVEL_HEIGHT", "Hoehe des Levels in Pixeln", "height of the level in pixels"),
        ("HOP_TILE_SIZE", "Seite einer Kachel in Pixeln", "side of a tile in pixels"),
        ("HOP_TILE$", "die Art einer Kachel (solid, slope_up ...), \"\" ausserhalb", "the kind of a tile (solid, slope_up ...), \"\" outside"),
        ("HOP_SET_TILE", "setzt eine Kachel; FALSE, wenn dort gerade die Figur im Weg ist", "sets a tile; FALSE if the hero is in the way there"),
        ("HOP_TILES", "die Bildnummern eines Ausschnitts, Reihe um Reihe: Zeichen der Karte oder GID aus Tiled, 0 = leer",
                      "the image numbers of a section, row by row: character of the map or GID from Tiled, 0 = empty"),
        ("HOP_SET_INPUT", "was der Spieler haelt: Richtung -1 bis 1, Springen, Rennen, Dash", "what the player holds: direction -1 to 1, jump, run, dash"),
        ("HOP_STEP", "rechnet die vergangenen Sekunden weiter", "moves on by the seconds that passed"),
        ("HOP_X", "Mitte der Fuesse zum Zeichnen", "middle of the feet for drawing"),
        ("HOP_Y", "Hoehe der Fuesse zum Zeichnen", "height of the feet for drawing"),
        ("HOP_VX", "Geschwindigkeit nach rechts in Pixeln je Sekunde", "speed to the right in pixels per second"),
        ("HOP_VY", "Geschwindigkeit nach unten in Pixeln je Sekunde", "speed downwards in pixels per second"),
        ("HOP_STATE$", "was die Figur tut: idle, run, brake, jump, fall, duck, slide, climb, swim, dash, hurt, dead",
                       "what the hero does: idle, run, brake, jump, fall, duck, slide, climb, swim, dash, hurt, dead"),
        ("HOP_FACING", "Blickrichtung, 1 = rechts, -1 = links", "facing, 1 = right, -1 = left"),
        ("HOP_ON_GROUND", "steht die Figur?", "does the hero stand on something?"),
        ("HOP_PUSH", "stoesst die Figur; die Steuerung setzt kurz aus", "pushes the hero; the controls pause for a moment"),
        ("HOP_SET_POS", "versetzt die Figur (Mitte der Fuesse)", "moves the hero there (middle of the feet)"),
        ("HOP_SET", "aendert einen Wert der Figur, mit den Namen aus hero (speed, jump_height, air_jumps ...)", "changes a value of the hero, by the names of hero (speed, jump_height, air_jumps ...)"),
        ("HOP_GET", "ein Wert der Figur, dazu width und height, wie gross sie gerade ist", "a value of the hero, also width and height, how big it is right now"),
        ("HOP_HURT", "verletzt die Figur; FALSE, solange sie nach einem Treffer sicher ist", "hurts the hero; FALSE while it is safe after a hit"),
        ("HOP_HEALTH", "Leben der Figur, 0 = tot", "the hero's health, 0 = dead"),
        ("HOP_RESPAWN", "stellt die Figur mit vollem Leben an den Start oder den letzten Speicherpunkt", "puts the hero with full health at the start or the last checkpoint"),
        ("HOP_COUNT", "wie viel gesammelt ist (gives)", "how much has been collected (gives)"),
        ("HOP_SET_COUNT", "setzt einen Zaehler", "sets a count"),
        ("HOP_NEXT$", "das naechste Ereignis, \"\" = keins mehr: jump, land, dash, splash, item, enter, checkpoint, hurt, crush, dead, goal",
                      "the next event, \"\" = none left: jump, land, dash, splash, item, enter, checkpoint, hurt, crush, dead, goal"),
        ("HOP_EVENT_THING", "das Ding des Ereignisses, -1 ohne", "the thing of the event, -1 without one"),
        ("HOP_EVENT_X", "wo es geschah", "where it happened"),
        ("HOP_EVENT_Y", "wo es geschah", "where it happened"),
        ("HOP_THINGS", "die Nummern der Dinge, die da sind, mit name nur diese", "the numbers of the things that are there, with name only those"),
        ("HOP_THING_KIND$", "der Name des Dings in der Datei", "the thing's name in the file"),
        ("HOP_THING_X", "Mitte des Dings zum Zeichnen", "middle of the thing for drawing"),
        ("HOP_THING_Y", "Unterkante des Dings zum Zeichnen", "lower edge of the thing for drawing"),
        ("HOP_THING_STATE$", "idle, on (eine betretene Marke) oder gone (aufgesammelt)", "idle, on (a mark that was entered) or gone (collected)"),
        ("HOP_THING_GET", "ein eigener Wert des Dings, dazu width und height; fallback, wenn es ihn nicht gibt",
                          "an own value of the thing, also width and height; fallback if there is none"),
    ],
    meldungen: [
        // Anbindung
        ("es laeuft kein Level -- erst HOP_LEVEL_START", "no level is running -- HOP_LEVEL_START first"),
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
        // Lesen der Datei
        ("ein Text in \"...\" endet nicht", "a text in \"...\" does not end"),
        ("{}: es fehlt eine Zahl", "{}: a number is missing"),
        ("{}: hier steht '{}' statt einer Zahl", "{}: here stands '{}' instead of a number"),
        ("{} braucht eine ganze Zahl von {} bis {}, nicht {}", "{} needs a whole number from {} to {}, not {}"),
        ("am Ende steht noch '{}'", "at the end there is still '{}'"),
        ("ein Wert ist eine Zahl, \"Text\", true oder false, nicht '{}'", "a value is a number, \"text\", true or false, not '{}'"),
        ("in der Karte steht ein Leerzeichen (leer ist .)", "there is a space in the map (empty is .)"),
        ("unter tile steht nichts", "nothing stands below tile"),
        ("vor der ersten eingerueckten Zeile fehlt hero, item, mark, platform oder level", "before the first indented line hero, item, mark, platform or level is missing"),
        ("map steht schon da", "map is already there"),
        ("ein Level kennt map und einzelne Zeichen (o = name), nicht '{}'", "a level knows map and single characters (o = name), not '{}'"),
        ("{} steht hier ohne =", "{} stands here without ="),
        ("{}: es fehlt ein Name", "{}: a name is missing"),
        ("@ ist der Start der Figur", "@ is the start of the hero"),
        ("'{}' ist weder eine Kachelart noch ein item, mark oder platform", "'{}' is neither a kind of tile nor an item, mark or platform"),
        ("{} steht schon da", "{} is already there"),
        ("tile braucht eine gerade Zahl, nicht {}", "tile needs an even number, not {}"),
        ("ohne Einzug steht tile, hero, item, mark, platform oder level, nicht '{}'", "without indentation stands tile, hero, item, mark, platform or level, not '{}'"),
        ("{}: hier steht '{}' statt eines Namens", "{}: here stands '{}' instead of a name"),
        ("hier steht '{}' statt eines Namens", "here stands '{}' instead of a name"),
        ("level {} gibt es schon", "level {} already exists"),
        ("{} ist schon eine Kachelart", "{} is already a kind of tile"),
        ("{} gibt es schon", "{} already exists"),
        ("{} kennt '{}' nicht -- es gibt size, gives und name = wert", "{} does not know '{}' -- there are size, gives and name = value"),
        ("{} kennt '{}' nicht -- es gibt size, checkpoint und name = wert", "{} does not know '{}' -- there are size, checkpoint and name = value"),
        ("{} kennt '{}' nicht -- es gibt size, move, time, wait, bridge und name = wert", "{} does not know '{}' -- there are size, move, time, wait, bridge and name = value"),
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
        ("{}: die Kacheln muessen quadratisch sein, mit gerader Seite von 4 bis {}", "{}: the tiles must be square, with an even side from 4 to {}"),
        ("{} hat keine Kachelebene", "{} has no tile layer"),
        ("{} hat keine Kachelebene {}", "{} has no tile layer {}"),
        ("{}: die Kacheln muessen als CSV gespeichert sein (Karteneigenschaften in Tiled)", "{}: the tiles must be saved as CSV (map properties in Tiled)"),
        ("{}: die Ebene nennt {} x {} Kacheln und hat {}", "{}: the layer names {} x {} tiles and has {}"),
        ("{}: das Objekt {} ({}, {}) ist kein start, item, mark oder platform", "{}: the object {} ({}, {}) is no start, item, mark or platform"),
        ("{}: es fehlt ein Objekt mit dem Typ start", "{}: an object with the type start is missing"),
    ]);
