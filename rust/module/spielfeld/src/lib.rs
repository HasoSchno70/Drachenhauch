//! Spielfelder fuer Drachenhauch -- ein eigenes Modul (docs/eigene-module.md):
//! Hex-, Quadrat- und Dreiecksraster mit Koordinaten, Pixeln, Linien,
//! Ringen, Sichtfeld und Wegsuche. Die Mathematik steht in `raster.rs`
//! (ohne Laufzeit pruefbar), hier nur die Anbindung.
//!
//! ```basic
//! IMPORT "grid"
//! DIM g AS GRID = GRID_NEW("hex", 12, 9)
//! GRID_SET_LAYOUT(g, 24, 40, 40)
//! GRID_SET_BLOCKED(g, 3, 2)
//! DIM weg AS ARRAY OF INTEGER = GRID_PATH(g, 0, 0, 6, 4)
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-spielfeld.md.

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod raster;
use raster::{Art, Feld, Raster, MAX_FELDER, MAX_RADIUS};

const GRID: u32 = 0;
const MAX_SEITE: i64 = 10_000;

// ---------------------------------------------------------------- Helfer

fn art_name(a: Art) -> &'static str {
    match a {
        Art::HexSpitz => "hex",
        Art::HexFlach => "hex-flat",
        Art::Quadrat4 => "square",
        Art::Quadrat8 => "square8",
        Art::Dreieck => "triangle",
    }
}

fn zahl_oder(r: &Ruf, i: usize, vorgabe: f64) -> Result<f64, Fehler> {
    if i >= r.anzahl() { Ok(vorgabe) } else { r.zahl(i) }
}

fn schalter_oder(r: &Ruf, i: usize, vorgabe: bool) -> Result<bool, Fehler> {
    if i >= r.anzahl() { Ok(vorgabe) } else { r.schalter(i) }
}

fn feld_arg(r: &Ruf, i: usize) -> Result<Feld, Fehler> { Ok((r.ganz(i)?, r.ganz(i + 1)?)) }

/// Felder als Paare `[q0, r0, q1, r1, ...]`.
fn gib_paare(r: &Ruf, felder: &[Feld]) -> Result<(), Fehler> {
    let mut w = Vec::with_capacity(felder.len() * 2);
    for f in felder {
        w.push(Wert::Ganz(f.0));
        w.push(Wert::Ganz(f.1));
    }
    r.gib_feld(typ::INTEGER, &w)
}

fn gib_paar(r: &Ruf, f: Feld) -> Result<(), Fehler> { gib_paare(r, &[f]) }

/// Eine Felderliste aus einem Argument (Paare von INTEGER).
fn felderliste(r: &Ruf, i: usize) -> Result<Vec<Feld>, Fehler> {
    let werte = r.feld(i)?;
    if werte.len() % 2 != 0 {
        return Err(r.fehler(&format!("die Felderliste hat {} Werte -- erwartet Paare (q, r)", werte.len())));
    }
    let mut zahlen = Vec::with_capacity(werte.len());
    for (k, w) in werte.iter().enumerate() {
        match w {
            Wert::Ganz(n) => zahlen.push(*n),
            _ => return Err(r.fehler(&format!("Element {} der Felderliste ist keine ganze Zahl", k))),
        }
    }
    Ok(zahlen.chunks(2).map(|p| (p[0], p[1])).collect())
}

fn radius(r: &Ruf, i: usize) -> Result<i64, Fehler> {
    let n = r.ganz(i)?;
    if !(0..=MAX_RADIUS).contains(&n) {
        return Err(r.fehler(&format!("radius muss zwischen 0 und 1000 liegen, nicht {}", n)));
    }
    Ok(n)
}

/// Die Stelle eines Feldes auf der Karte -- sonst ein Fehler, der es nennt.
fn auf_karte(r: &Ruf, g: &Raster, f: Feld) -> Result<usize, Fehler> {
    if !g.hat_karte() {
        return Err(r.fehler("das Raster hat keine Karte (GRID_NEW mit width und height)"));
    }
    g.index(f).ok_or_else(|| r.fehler(&format!("das Feld ({}, {}) liegt nicht auf der Karte", f.0, f.1)))
}

fn zu_gross(r: &Ruf) -> Fehler { r.fehler("die Suche wurde zu gross (mehr als 5000000 Felder)") }

fn nur_hex(r: &Ruf, g: &Raster) -> Result<(), Fehler> {
    if g.art.ist_hex() { Ok(()) } else {
        Err(r.fehler(&format!("nur fuer Hexfelder (hex, hex-flat), dieses Raster ist {}", art_name(g.art))))
    }
}

// --------------------------------------------------------------- Befehle

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let kind = r.text(0)?;
    let art = Art::aus_text(kind).ok_or_else(|| r.fehler(&format!(
        "unbekannte Art '{}' -- erwartet hex, hex-pointy, hex-flat, square, square8 oder triangle", kind)))?;
    let w = r.ganz_oder(1, 0)?;
    let h = r.ganz_oder(2, 0)?;
    if !(0..=MAX_SEITE).contains(&w) || !(0..=MAX_SEITE).contains(&h) {
        return Err(r.fehler(&format!("width und height muessen zwischen 0 und 10000 liegen, nicht {}x{}", w, h)));
    }
    if (w == 0) != (h == 0) {
        return Err(r.fehler(&format!("width und height sind beide 0 (ohne Karte) oder beide groesser, nicht {}x{}", w, h)));
    }
    if w * h > MAX_FELDER {
        return Err(r.fehler(&format!("{}x{} sind mehr als 4000000 Felder", w, h)));
    }
    let ungerade = if r.anzahl() > 3 {
        match r.text(3)?.trim().to_ascii_lowercase().as_str() {
            "odd" => true,
            "even" => false,
            andere => return Err(r.fehler(&format!("Versatz '{}' -- erwartet odd oder even", andere))),
        }
    } else { true };
    r.gib_handle(GRID, Box::new(Raster::neu(art, w, h, ungerade)));
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, GRID)?;
    Ok(())
}

fn set_layout(r: &mut Ruf) -> Result<(), Fehler> {
    let s = r.zahl(1)?;
    let x = zahl_oder(r, 2, 0.0)?;
    let y = zahl_oder(r, 3, 0.0)?;
    if !(s > 0.0 && s.is_finite()) {
        return Err(r.fehler(&format!("size muss groesser als 0 sein, nicht {}", s)));
    }
    let g: &mut Raster = r.handle(0, GRID)?;
    g.groesse = s;
    g.ox = x;
    g.oy = y;
    Ok(())
}

fn width(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_ganz(g.breite);
    Ok(())
}

fn height(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_ganz(g.hoehe);
    Ok(())
}

fn inside(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_bool(g.innen(f));
    Ok(())
}

fn index(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_ganz(g.index(f).map_or(-1, |i| i as i64));
    Ok(())
}

fn cells(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Raster = r.handle(0, GRID)?;
    gib_paare(r, &g.felder())
}

fn to_offset(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    gib_paar(r, g.zu_versatz(f))
}

fn from_offset(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    gib_paar(r, g.aus_versatz(f))
}

fn to_cube(r: &mut Ruf) -> Result<(), Fehler> {
    let (q, rr) = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    nur_hex(r, g)?;
    r.gib_feld(typ::INTEGER, &[Wert::Ganz(q), Wert::Ganz(rr), Wert::Ganz(-q - rr)])
}

fn from_cube(r: &mut Ruf) -> Result<(), Fehler> {
    let (q, rr, s) = (r.ganz(1)?, r.ganz(2)?, r.ganz(3)?);
    let g: &mut Raster = r.handle(0, GRID)?;
    nur_hex(r, g)?;
    if q.wrapping_add(rr).wrapping_add(s) != 0 {
        return Err(r.fehler(&format!("Wuerfelkoordinaten ({}, {}, {}) -- die Summe muss 0 sein", q, rr, s)));
    }
    gib_paar(r, (q, rr))
}

fn to_pixel(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    let (x, y) = g.zu_pixel(f);
    r.gib_feld(typ::FLOAT, &[Wert::Zahl(x), Wert::Zahl(y)])
}

fn from_pixel(r: &mut Ruf) -> Result<(), Fehler> {
    let (x, y) = (r.zahl(1)?, r.zahl(2)?);
    let g: &mut Raster = r.handle(0, GRID)?;
    gib_paar(r, g.aus_pixel(x, y))
}

fn gerundet(punkte: &[(f64, f64)]) -> Vec<Wert> {
    punkte.iter().flat_map(|(x, y)| [Wert::Ganz(x.round() as i64), Wert::Ganz(y.round() as i64)]).collect()
}

fn corners(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let mass = zahl_oder(r, 3, 1.0)?;
    if !(mass > 0.0 && mass.is_finite()) {
        return Err(r.fehler(&format!("scale muss groesser als 0 sein, nicht {}", mass)));
    }
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_feld(typ::INTEGER, &gerundet(&g.ecken(f, mass)))
}

fn centers(r: &mut Ruf) -> Result<(), Fehler> {
    let liste = felderliste(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    let punkte: Vec<(f64, f64)> = liste.iter().map(|f| g.zu_pixel(*f)).collect();
    r.gib_feld(typ::INTEGER, &gerundet(&punkte))
}

fn direction_count(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_ganz(g.richtungen_zahl() as i64);
    Ok(())
}

fn neighbor(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let d = r.ganz(3)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    let n = g.richtungen_zahl() as i64;
    let ziel = if (0..n).contains(&d) { g.nachbar(f, d as usize) } else { None };
    let ziel = ziel.ok_or_else(|| r.fehler(&format!("direction muss zwischen 0 und {} liegen, nicht {}", n - 1, d)))?;
    gib_paar(r, ziel)
}

fn neighbors(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    gib_paare(r, &g.nachbarn(f))
}

fn distance(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (feld_arg(r, 1)?, feld_arg(r, 3)?);
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_ganz(g.abstand(a, b));
    Ok(())
}

fn line(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (feld_arg(r, 1)?, feld_arg(r, 3)?);
    let g: &mut Raster = r.handle(0, GRID)?;
    if g.abstand(a, b) > 100_000 {
        return Err(r.fehler(&format!("die Linie ist laenger als 100000 Felder ({})", g.abstand(a, b))));
    }
    gib_paare(r, &g.linie(a, b))
}

fn ring(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let n = radius(r, 3)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    gib_paare(r, &g.ring(f, n))
}

fn range(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let n = radius(r, 3)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    gib_paare(r, &g.bereich(f, n))
}

fn set_cost(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let k = r.zahl(3)?;
    if !(k >= 0.0 && k.is_finite()) {
        return Err(r.fehler(&format!("die Kosten muessen 0 oder mehr sein, nicht {}", k)));
    }
    let g: &mut Raster = r.handle(0, GRID)?;
    let i = auf_karte(r, g, f)?;
    g.kosten[i] = k;
    Ok(())
}

fn get_cost(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    if !g.hat_karte() {
        r.gib_zahl(1.0);
        return Ok(());
    }
    let i = auf_karte(r, g, f)?;
    r.gib_zahl(g.kosten[i]);
    Ok(())
}

fn set_blocked(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let an = schalter_oder(r, 3, true)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    let i = auf_karte(r, g, f)?;
    g.gesperrt[i] = an;
    Ok(())
}

fn get_blocked(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_bool(g.ist_gesperrt(f));
    Ok(())
}

fn set_opaque(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let an = schalter_oder(r, 3, true)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    let i = auf_karte(r, g, f)?;
    g.dicht[i] = an;
    Ok(())
}

fn get_opaque(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    r.gib_bool(g.ist_dicht(f));
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Was { Kosten, Gesperrt, Dicht }

fn was(r: &Ruf, i: usize) -> Result<Was, Fehler> {
    match r.text(i)?.trim().to_ascii_lowercase().as_str() {
        "cost" => Ok(Was::Kosten),
        "blocked" => Ok(Was::Gesperrt),
        "opaque" => Ok(Was::Dicht),
        andere => Err(r.fehler(&format!("unbekannte Angabe '{}' -- erwartet cost, blocked oder opaque", andere))),
    }
}

fn set_all(r: &mut Ruf) -> Result<(), Fehler> {
    let w = was(r, 1)?;
    let werte = r.feld(2)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    if !g.hat_karte() {
        return Err(r.fehler("das Raster hat keine Karte (GRID_NEW mit width und height)"));
    }
    let n = (g.breite * g.hoehe) as usize;
    if werte.len() != n {
        return Err(r.fehler(&format!("{} Werte fuer {} Felder", werte.len(), n)));
    }
    // Erst alles pruefen, dann schreiben: ein Fehler laesst die Karte, wie sie war.
    if w == Was::Kosten {
        let mut k = Vec::with_capacity(n);
        for (i, v) in werte.iter().enumerate() {
            let x = match v { Wert::Ganz(z) => *z as f64, Wert::Zahl(z) => *z, _ => f64::NAN };
            if !(x >= 0.0 && x.is_finite()) {
                return Err(r.fehler(&format!("Element {} ist keine Zahl >= 0", i)));
            }
            k.push(x);
        }
        g.kosten = k;
    } else {
        let mut b = Vec::with_capacity(n);
        for (i, v) in werte.iter().enumerate() {
            b.push(match v {
                Wert::Bool(x) => *x,
                Wert::Ganz(z) => *z != 0,
                _ => return Err(r.fehler(&format!("Element {} ist kein BOOLEAN", i))),
            });
        }
        if w == Was::Gesperrt { g.gesperrt = b; } else { g.dicht = b; }
    }
    Ok(())
}

fn get_all(r: &mut Ruf) -> Result<(), Fehler> {
    let w = was(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    match w {
        Was::Kosten => r.gib_feld(typ::FLOAT, &g.kosten.iter().map(|k| Wert::Zahl(*k)).collect::<Vec<_>>()),
        Was::Gesperrt => r.gib_feld(typ::BOOLEAN, &g.gesperrt.iter().map(|b| Wert::Bool(*b)).collect::<Vec<_>>()),
        Was::Dicht => r.gib_feld(typ::BOOLEAN, &g.dicht.iter().map(|b| Wert::Bool(*b)).collect::<Vec<_>>()),
    }
}

fn clear(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Raster = r.handle(0, GRID)?;
    g.leeren();
    Ok(())
}

fn set_diagonal_cost(r: &mut Ruf) -> Result<(), Fehler> {
    let k = r.zahl(1)?;
    if !(k > 0.0 && k.is_finite()) {
        return Err(r.fehler(&format!("factor muss groesser als 0 sein, nicht {}", k)));
    }
    let g: &mut Raster = r.handle(0, GRID)?;
    g.diagonal = k;
    Ok(())
}

fn path(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (feld_arg(r, 1)?, feld_arg(r, 3)?);
    let g: &mut Raster = r.handle(0, GRID)?;
    let w = g.weg(a, b).map_err(|_| zu_gross(r))?;
    gib_paare(r, &w)
}

fn path_cost(r: &mut Ruf) -> Result<(), Fehler> {
    let liste = felderliste(r, 1)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    let k = g.weg_kosten(&liste)
        .map_err(|f| r.fehler(&format!("das Feld ({}, {}) liegt nicht auf der Karte", f.0, f.1)))?;
    r.gib_zahl(k);
    Ok(())
}

fn reachable(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let budget = r.zahl(3)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    if !g.hat_karte() && budget > 1000.0 {
        return Err(r.fehler(&format!("ohne Karte hoechstens budget 1000, nicht {}", budget)));
    }
    let e = g.erreichbar(f, budget).map_err(|_| zu_gross(r))?;
    gib_paare(r, &e.into_iter().map(|(f, _)| f).collect::<Vec<_>>())
}

fn fov(r: &mut Ruf) -> Result<(), Fehler> {
    let f = feld_arg(r, 1)?;
    let n = radius(r, 3)?;
    let g: &mut Raster = r.handle(0, GRID)?;
    gib_paare(r, &g.sicht(f, n))
}

modul!("grid",
    befehle: [
        befehl!("GRID_NEW", "GRID_NEW(kind: STRING, width: INTEGER = 0, height: INTEGER = 0, offset: STRING = \"odd\") AS GRID", neu),
        befehl!("GRID_FREE", "GRID_FREE(grid: GRID)", free),
        befehl!("GRID_SET_LAYOUT", "GRID_SET_LAYOUT(grid: GRID, size: FLOAT, x: FLOAT = 0.0, y: FLOAT = 0.0)", set_layout),
        befehl!("GRID_WIDTH", "GRID_WIDTH(grid: GRID) AS INTEGER", width),
        befehl!("GRID_HEIGHT", "GRID_HEIGHT(grid: GRID) AS INTEGER", height),
        befehl!("GRID_INSIDE", "GRID_INSIDE(grid: GRID, q: INTEGER, r: INTEGER) AS BOOLEAN", inside),
        befehl!("GRID_INDEX", "GRID_INDEX(grid: GRID, q: INTEGER, r: INTEGER) AS INTEGER", index),
        befehl!("GRID_CELLS", "GRID_CELLS(grid: GRID) AS ARRAY OF INTEGER", cells),
        befehl!("GRID_TO_OFFSET", "GRID_TO_OFFSET(grid: GRID, q: INTEGER, r: INTEGER) AS ARRAY OF INTEGER", to_offset),
        befehl!("GRID_FROM_OFFSET", "GRID_FROM_OFFSET(grid: GRID, col: INTEGER, row: INTEGER) AS ARRAY OF INTEGER", from_offset),
        befehl!("GRID_TO_CUBE", "GRID_TO_CUBE(grid: GRID, q: INTEGER, r: INTEGER) AS ARRAY OF INTEGER", to_cube),
        befehl!("GRID_FROM_CUBE", "GRID_FROM_CUBE(grid: GRID, q: INTEGER, r: INTEGER, s: INTEGER) AS ARRAY OF INTEGER", from_cube),
        befehl!("GRID_TO_PIXEL", "GRID_TO_PIXEL(grid: GRID, q: INTEGER, r: INTEGER) AS ARRAY OF FLOAT", to_pixel),
        befehl!("GRID_FROM_PIXEL", "GRID_FROM_PIXEL(grid: GRID, x: FLOAT, y: FLOAT) AS ARRAY OF INTEGER", from_pixel),
        befehl!("GRID_CORNERS", "GRID_CORNERS(grid: GRID, q: INTEGER, r: INTEGER, scale: FLOAT = 1.0) AS ARRAY OF INTEGER", corners),
        befehl!("GRID_CENTERS", "GRID_CENTERS(grid: GRID, cells: ARRAY) AS ARRAY OF INTEGER", centers),
        befehl!("GRID_DIRECTION_COUNT", "GRID_DIRECTION_COUNT(grid: GRID) AS INTEGER", direction_count),
        befehl!("GRID_NEIGHBOR", "GRID_NEIGHBOR(grid: GRID, q: INTEGER, r: INTEGER, direction: INTEGER) AS ARRAY OF INTEGER", neighbor),
        befehl!("GRID_NEIGHBORS", "GRID_NEIGHBORS(grid: GRID, q: INTEGER, r: INTEGER) AS ARRAY OF INTEGER", neighbors),
        befehl!("GRID_DISTANCE", "GRID_DISTANCE(grid: GRID, q1: INTEGER, r1: INTEGER, q2: INTEGER, r2: INTEGER) AS INTEGER", distance),
        befehl!("GRID_LINE", "GRID_LINE(grid: GRID, q1: INTEGER, r1: INTEGER, q2: INTEGER, r2: INTEGER) AS ARRAY OF INTEGER", line),
        befehl!("GRID_RING", "GRID_RING(grid: GRID, q: INTEGER, r: INTEGER, radius: INTEGER) AS ARRAY OF INTEGER", ring),
        befehl!("GRID_RANGE", "GRID_RANGE(grid: GRID, q: INTEGER, r: INTEGER, radius: INTEGER) AS ARRAY OF INTEGER", range),
        befehl!("GRID_SET_COST", "GRID_SET_COST(grid: GRID, q: INTEGER, r: INTEGER, cost: FLOAT)", set_cost),
        befehl!("GRID_GET_COST", "GRID_GET_COST(grid: GRID, q: INTEGER, r: INTEGER) AS FLOAT", get_cost),
        befehl!("GRID_SET_BLOCKED", "GRID_SET_BLOCKED(grid: GRID, q: INTEGER, r: INTEGER, blocked: BOOLEAN = TRUE)", set_blocked),
        befehl!("GRID_GET_BLOCKED", "GRID_GET_BLOCKED(grid: GRID, q: INTEGER, r: INTEGER) AS BOOLEAN", get_blocked),
        befehl!("GRID_SET_OPAQUE", "GRID_SET_OPAQUE(grid: GRID, q: INTEGER, r: INTEGER, opaque: BOOLEAN = TRUE)", set_opaque),
        befehl!("GRID_GET_OPAQUE", "GRID_GET_OPAQUE(grid: GRID, q: INTEGER, r: INTEGER) AS BOOLEAN", get_opaque),
        befehl!("GRID_SET_ALL", "GRID_SET_ALL(grid: GRID, what: STRING, values: ARRAY)", set_all),
        befehl!("GRID_GET_ALL", "GRID_GET_ALL(grid: GRID, what: STRING) AS ARRAY", get_all),
        befehl!("GRID_CLEAR", "GRID_CLEAR(grid: GRID)", clear),
        befehl!("GRID_SET_DIAGONAL_COST", "GRID_SET_DIAGONAL_COST(grid: GRID, factor: FLOAT)", set_diagonal_cost),
        befehl!("GRID_PATH", "GRID_PATH(grid: GRID, q1: INTEGER, r1: INTEGER, q2: INTEGER, r2: INTEGER) AS ARRAY OF INTEGER", path),
        befehl!("GRID_PATH_COST", "GRID_PATH_COST(grid: GRID, path: ARRAY) AS FLOAT", path_cost),
        befehl!("GRID_REACHABLE", "GRID_REACHABLE(grid: GRID, q: INTEGER, r: INTEGER, budget: FLOAT) AS ARRAY OF INTEGER", reachable),
        befehl!("GRID_FOV", "GRID_FOV(grid: GRID, q: INTEGER, r: INTEGER, radius: INTEGER) AS ARRAY OF INTEGER", fov),
    ],
    arten: [art!("GRID", "GRID_FREE", Raster)],
    abi: 2);

doku!(
    befehle: [
        ("GRID_NEW", "ein Raster: kind hex, hex-flat, square, square8 oder triangle; mit width und height eine Karte (versetzte Reihen/Spalten, offset odd oder even)",
                     "a grid: kind hex, hex-flat, square, square8 or triangle; with width and height a map (offset rows/columns, offset odd or even)"),
        ("GRID_FREE", "gibt das Raster frei", "frees the grid"),
        ("GRID_SET_LAYOUT", "Lage auf dem Schirm: size (Hex Mitte bis Ecke, sonst Kante), x und y = Mitte des Feldes (0, 0)",
                            "position on screen: size (hex centre to corner, else edge), x and y = centre of cell (0, 0)"),
        ("GRID_WIDTH", "Spalten der Karte, 0 ohne Karte", "columns of the map, 0 without a map"),
        ("GRID_HEIGHT", "Reihen der Karte, 0 ohne Karte", "rows of the map, 0 without a map"),
        ("GRID_INSIDE", "liegt das Feld auf der Karte? ohne Karte immer TRUE", "is the cell on the map? always TRUE without a map"),
        ("GRID_INDEX", "Stelle des Feldes (row * width + col), -1 ausserhalb", "position of the cell (row * width + col), -1 outside"),
        ("GRID_CELLS", "alle Felder der Karte als Paare [q, r, ...] in Indexfolge", "all cells of the map as pairs [q, r, ...] in index order"),
        ("GRID_TO_OFFSET", "axial -> versetzt: [col, row]", "axial -> offset: [col, row]"),
        ("GRID_FROM_OFFSET", "versetzt -> axial: [q, r]", "offset -> axial: [q, r]"),
        ("GRID_TO_CUBE", "Hex: Wuerfelkoordinaten [q, r, s] mit s = -q - r", "hex: cube coordinates [q, r, s] with s = -q - r"),
        ("GRID_FROM_CUBE", "Hex: Wuerfel -> axial [q, r]; die Summe muss 0 sein", "hex: cube -> axial [q, r]; the sum must be 0"),
        ("GRID_TO_PIXEL", "Mittelpunkt des Feldes als [x, y] (FLOAT)", "centre of the cell as [x, y] (FLOAT)"),
        ("GRID_FROM_PIXEL", "das Feld unter dem Punkt als [q, r]", "the cell under the point as [q, r]"),
        ("GRID_CORNERS", "Ecken des Feldes [x0, y0, ...] fuer POLYGON, um scale gestreckt", "corners of the cell [x0, y0, ...] for POLYGON, scaled by scale"),
        ("GRID_CENTERS", "Mittelpunkte einer Felderliste [x0, y0, ...], gerundet", "centres of a list of cells [x0, y0, ...], rounded"),
        ("GRID_DIRECTION_COUNT", "Zahl der Richtungen: 6, 4, 8 oder 3", "number of directions: 6, 4, 8 or 3"),
        ("GRID_NEIGHBOR", "der Nachbar in Richtung direction (0 = rechts, gegen den Uhrzeigersinn)", "the neighbour in direction (0 = right, counter-clockwise)"),
        ("GRID_NEIGHBORS", "die Nachbarn auf der Karte als Paare", "the neighbours on the map as pairs"),
        ("GRID_DISTANCE", "Abstand in Schritten", "distance in steps"),
        ("GRID_LINE", "die Felder auf der Linie von (q1, r1) nach (q2, r2) als Paare", "the cells on the line from (q1, r1) to (q2, r2) as pairs"),
        ("GRID_RING", "die Felder im Abstand radius als Paare", "the cells at distance radius as pairs"),
        ("GRID_RANGE", "die Felder bis radius, von innen nach aussen", "the cells up to radius, from the inside out"),
        ("GRID_SET_COST", "Kosten, das Feld zu betreten (Vorgabe 1)", "cost to enter the cell (default 1)"),
        ("GRID_GET_COST", "Kosten, das Feld zu betreten", "cost to enter the cell"),
        ("GRID_SET_BLOCKED", "sperrt das Feld fuer Wege", "blocks the cell for paths"),
        ("GRID_GET_BLOCKED", "ist das Feld gesperrt? ausserhalb TRUE", "is the cell blocked? TRUE outside"),
        ("GRID_SET_OPAQUE", "macht das Feld sichtdicht", "makes the cell block sight"),
        ("GRID_GET_OPAQUE", "ist das Feld sichtdicht? ausserhalb TRUE", "does the cell block sight? TRUE outside"),
        ("GRID_SET_ALL", "setzt cost, blocked oder opaque fuer die ganze Karte in Indexfolge", "sets cost, blocked or opaque for the whole map in index order"),
        ("GRID_GET_ALL", "cost, blocked oder opaque der ganzen Karte in Indexfolge", "cost, blocked or opaque of the whole map in index order"),
        ("GRID_CLEAR", "Karte zurueck: Kosten 1, frei, durchsichtig", "resets the map: cost 1, free, transparent"),
        ("GRID_SET_DIAGONAL_COST", "square8: ein Diagonalschritt kostet factor mal (Vorgabe 1)", "square8: a diagonal step costs factor times (default 1)"),
        ("GRID_PATH", "der billigste Weg (A*) als Paare, Anfang und Ziel eingeschlossen; leer: kein Weg", "the cheapest path (A*) as pairs, start and goal included; empty: no path"),
        ("GRID_PATH_COST", "Kosten eines Weges (jedes betretene Feld nach dem ersten)", "cost of a path (every cell entered after the first)"),
        ("GRID_REACHABLE", "die Felder, die mit budget erreichbar sind, billigste zuerst", "the cells reachable with budget, cheapest first"),
        ("GRID_FOV", "die Felder, die bis radius zu sehen sind (sichtdichte Felder verdecken)", "the cells visible up to radius (opaque cells hide)"),
    ],
    meldungen: [
        ("unbekannte Art '{}' -- erwartet hex, hex-pointy, hex-flat, square, square8 oder triangle",
         "unknown kind '{}' -- expected hex, hex-pointy, hex-flat, square, square8 or triangle"),
        ("width und height muessen zwischen 0 und 10000 liegen, nicht {}x{}", "width and height must be between 0 and 10000, not {}x{}"),
        ("width und height sind beide 0 (ohne Karte) oder beide groesser, nicht {}x{}", "width and height are both 0 (no map) or both larger, not {}x{}"),
        ("{}x{} sind mehr als 4000000 Felder", "{}x{} are more than 4000000 cells"),
        ("Versatz '{}' -- erwartet odd oder even", "offset '{}' -- expected odd or even"),
        ("size muss groesser als 0 sein, nicht {}", "size must be greater than 0, not {}"),
        ("scale muss groesser als 0 sein, nicht {}", "scale must be greater than 0, not {}"),
        ("factor muss groesser als 0 sein, nicht {}", "factor must be greater than 0, not {}"),
        ("die Felderliste hat {} Werte -- erwartet Paare (q, r)", "the list of cells has {} values -- expected pairs (q, r)"),
        ("Element {} der Felderliste ist keine ganze Zahl", "element {} of the list of cells is not an integer"),
        ("radius muss zwischen 0 und 1000 liegen, nicht {}", "radius must be between 0 and 1000, not {}"),
        ("das Raster hat keine Karte (GRID_NEW mit width und height)", "the grid has no map (GRID_NEW with width and height)"),
        ("das Feld ({}, {}) liegt nicht auf der Karte", "the cell ({}, {}) is not on the map"),
        ("die Suche wurde zu gross (mehr als 5000000 Felder)", "the search grew too large (more than 5000000 cells)"),
        ("nur fuer Hexfelder (hex, hex-flat), dieses Raster ist {}", "only for hex grids (hex, hex-flat), this grid is {}"),
        ("Wuerfelkoordinaten ({}, {}, {}) -- die Summe muss 0 sein", "cube coordinates ({}, {}, {}) -- the sum must be 0"),
        ("direction muss zwischen 0 und {} liegen, nicht {}", "direction must be between 0 and {}, not {}"),
        ("die Linie ist laenger als 100000 Felder ({})", "the line is longer than 100000 cells ({})"),
        ("die Kosten muessen 0 oder mehr sein, nicht {}", "the cost must be 0 or more, not {}"),
        ("unbekannte Angabe '{}' -- erwartet cost, blocked oder opaque", "unknown property '{}' -- expected cost, blocked or opaque"),
        ("{} Werte fuer {} Felder", "{} values for {} cells"),
        ("Element {} ist keine Zahl >= 0", "element {} is not a number >= 0"),
        ("Element {} ist kein BOOLEAN", "element {} is not a BOOLEAN"),
        ("ohne Karte hoechstens budget 1000, nicht {}", "without a map at most budget 1000, not {}"),
    ]);
