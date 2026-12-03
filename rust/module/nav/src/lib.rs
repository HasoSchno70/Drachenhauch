//! Navigation fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md): aus Umriss und Hindernissen ein Netz von
//! Dreiecken, darauf Wege (A* und Trichter), Sicht und Strahlen, dazu
//! Figuren, die ihrem Weg folgen und einander ausweichen (ORCA).
//! Das Netz baut `netz.rs`, Wege `weg.rs`, Figuren `figuren.rs` (alle
//! ohne Laufzeit pruefbar), hier nur die Anbindung.
//!
//! ```basic
//! IMPORT "nav"
//! DIM n AS NAV = NAV_NEW(10)
//! NAV_SET_RECT(n, 0, 0, 800, 600)
//! NAV_ADD_RECT(n, 300, 200, 120, 60)
//! DIM k AS INTEGER = NAV_AGENT_ADD(n, 50, 50, 10, 120)
//! NAV_AGENT_SET_TARGET(n, k, 700, 500)
//! DO
//!     NAV_UPDATE(n, DELTA())
//!     CIRCLE(NAV_AGENT_X(n, k), NAV_AGENT_Y(n, k), 10, YELLOW)
//!     FLIP
//! LOOP
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-nav.md.

use std::sync::atomic::{AtomicU64, Ordering};

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod figuren;
mod geo;
mod netz;
mod weg;

use figuren::{Auftrag, Figur, Modus, Schar, Zufall};
use geo::{p, P};
use netz::{Welt, MAX_KOORDINATE};

const NAV: u32 = 0;
const KREIS_SICHT_ECKEN: usize = 32;

/// Jedes neue Handle bekommt seinen eigenen Keim: 0, 1, 2 ...
static NAECHSTER_KEIM: AtomicU64 = AtomicU64::new(0);

pub struct Nav {
    welt: Welt,
    schar: Schar,
    zufall: Zufall,
}

// ---------------------------------------------------------------- Helfer

fn nav<'a>(r: &Ruf<'a>) -> Result<&'a mut Nav, Fehler> { r.handle(0, NAV) }

fn koord(r: &Ruf, i: usize) -> Result<f64, Fehler> {
    let x = r.zahl(i)?;
    if !x.is_finite() || x.abs() > MAX_KOORDINATE {
        return Err(r.fehler(&format!("Koordinaten muessen endlich sein und hoechstens 1e9 betragen, nicht {}", x)));
    }
    Ok(x)
}

fn punkt(r: &Ruf, i: usize) -> Result<P, Fehler> { Ok(p(koord(r, i)?, koord(r, i + 1)?)) }

fn nicht_negativ(r: &Ruf, i: usize, name: &str) -> Result<f64, Fehler> {
    let x = r.zahl(i)?;
    if !x.is_finite() || x < 0.0 { return Err(r.fehler(&format!("{} muss eine Zahl >= 0 sein, nicht {}", name, x))); }
    Ok(x)
}

fn zahlen(r: &Ruf, i: usize) -> Result<Vec<f64>, Fehler> {
    let werte = r.feld(i)?;
    let mut z = Vec::with_capacity(werte.len());
    for (k, w) in werte.iter().enumerate() {
        let x = match w {
            Wert::Zahl(x) => *x,
            Wert::Ganz(n) => *n as f64,
            _ => return Err(r.fehler(&format!("Element {} der Punkteliste ist keine Zahl", k))),
        };
        if !x.is_finite() || x.abs() > MAX_KOORDINATE {
            return Err(r.fehler(&format!("Koordinaten muessen endlich sein und hoechstens 1e9 betragen, nicht {}", x)));
        }
        z.push(x);
    }
    if z.len() % 2 != 0 {
        return Err(r.fehler(&format!("die Punkteliste braucht eine gerade Zahl von Werten (x, y, ...), nicht {}", z.len())));
    }
    Ok(z)
}

/// Ein Vieleck aus `[x0, y0, x1, y1, ...]`.
fn vieleck(r: &Ruf, i: usize) -> Result<Vec<P>, Fehler> {
    let z = zahlen(r, i)?;
    let mut v: Vec<P> = z.chunks(2).map(|c| p(c[0], c[1])).collect();
    v.dedup();
    if v.len() > 1 && v[0] == v[v.len() - 1] { v.pop(); }
    if v.len() < 3 { return Err(r.fehler(&format!("ein Vieleck braucht mindestens 3 Punkte, nicht {}", v.len()))); }
    if geo::flaeche(&v).abs() < 1e-12 { return Err(r.fehler("das Vieleck hat keine Flaeche")); }
    if geo::schneidet_sich(&v) { return Err(r.fehler("das Vieleck schneidet sich selbst")); }
    Ok(v)
}

fn rechteck(r: &Ruf, i: usize) -> Result<Vec<P>, Fehler> {
    let (x, y) = (koord(r, i)?, koord(r, i + 1)?);
    let (w, h) = (koord(r, i + 2)?, koord(r, i + 3)?);
    if w <= 0.0 || h <= 0.0 { return Err(r.fehler(&format!("w und h muessen > 0 sein, nicht {} und {}", w, h))); }
    Ok(vec![p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)])
}

fn sicht_arg(r: &Ruf, i: usize) -> Result<bool, Fehler> {
    if r.anzahl() > i { r.schalter(i) } else { Ok(true) }
}

fn gib_punkte(r: &Ruf, v: &[P]) -> Result<(), Fehler> {
    let w: Vec<Wert> = v.iter().flat_map(|q| [Wert::Zahl(q.x), Wert::Zahl(q.y)]).collect();
    r.gib_feld(typ::FLOAT, &w)
}

fn figur<'a>(r: &Ruf, n: &'a mut Nav, i: usize) -> Result<&'a mut Figur, Fehler> {
    let id = r.ganz(i)?;
    n.schar.figuren.get_mut(&id).ok_or_else(|| r.fehler(&format!("keine Figur {} in diesem NAV", id)))
}

fn hindernis_nr(r: &Ruf, n: &Nav, i: usize) -> Result<i64, Fehler> {
    let id = r.ganz(i)?;
    if n.welt.hindernisse.contains_key(&id) { Ok(id) } else { Err(r.fehler(&format!("kein Hindernis {} in diesem NAV", id))) }
}

// ----------------------------------------------------------------- Welt

fn new(r: &mut Ruf) -> Result<(), Fehler> {
    let radius = if r.anzahl() > 0 { nicht_negativ(r, 0, "radius")? } else { 0.0 };
    let keim = NAECHSTER_KEIM.fetch_add(1, Ordering::Relaxed);
    r.gib_handle(NAV, Box::new(Nav { welt: Welt::neu(radius), schar: Schar::neu(), zufall: Zufall(keim) }));
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> { r.handle_frei(0, NAV)?; Ok(()) }

fn set_bounds(r: &mut Ruf) -> Result<(), Fehler> {
    let v = vieleck(r, 1)?;
    nav(r)?.welt.umriss_setzen(v);
    Ok(())
}

fn set_rect(r: &mut Ruf) -> Result<(), Fehler> {
    let v = rechteck(r, 1)?;
    nav(r)?.welt.umriss_setzen(v);
    Ok(())
}

fn add_obstacle(r: &mut Ruf) -> Result<(), Fehler> {
    let v = vieleck(r, 1)?;
    let s = sicht_arg(r, 2)?;
    let id = nav(r)?.welt.hindernis(v, None, s);
    r.gib_ganz(id);
    Ok(())
}

fn add_rect(r: &mut Ruf) -> Result<(), Fehler> {
    let v = rechteck(r, 1)?;
    let s = sicht_arg(r, 5)?;
    let id = nav(r)?.welt.hindernis(v, None, s);
    r.gib_ganz(id);
    Ok(())
}

fn add_circle(r: &mut Ruf) -> Result<(), Fehler> {
    let m = punkt(r, 1)?;
    let kr = koord(r, 3)?;
    if kr <= 0.0 { return Err(r.fehler(&format!("r muss > 0 sein, nicht {}", kr))); }
    let s = sicht_arg(r, 4)?;
    let v = geo::kreis_umschrieben(m, kr, KREIS_SICHT_ECKEN);
    let id = nav(r)?.welt.hindernis(v, Some((m, kr)), s);
    r.gib_ganz(id);
    Ok(())
}

fn remove_obstacle(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let id = hindernis_nr(r, n, 1)?;
    n.welt.hindernisse.remove(&id);
    n.welt.veraltet();
    Ok(())
}

fn set_obstacle_active(r: &mut Ruf) -> Result<(), Fehler> {
    let an = r.schalter(2)?;
    let n = nav(r)?;
    let id = hindernis_nr(r, n, 1)?;
    let h = n.welt.hindernisse.get_mut(&id).unwrap();
    if h.aktiv != an { h.aktiv = an; n.welt.veraltet(); }
    Ok(())
}

fn obstacle_active(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let id = hindernis_nr(r, n, 1)?;
    r.gib_bool(n.welt.hindernisse[&id].aktiv);
    Ok(())
}

fn build(r: &mut Ruf) -> Result<(), Fehler> { nav(r)?.welt.netz(); Ok(()) }

fn triangles(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let netz = n.welt.netz();
    let v: Vec<P> = netz.frei_liste.iter().flat_map(|&t| [netz.eck(t, 0), netz.eck(t, 1), netz.eck(t, 2)]).collect();
    gib_punkte(r, &v)
}

fn triangle_count(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    r.gib_ganz(n.welt.netz().frei_liste.len() as i64);
    Ok(())
}

// ------------------------------------------------------------- Fragen

fn weg_rufen(r: &mut Ruf, naechst: bool) -> Result<(), Fehler> {
    let (a, b) = (punkt(r, 1)?, punkt(r, 3)?);
    let n = nav(r)?;
    let w = weg::suchen(n.welt.netz(), a, b, naechst).unwrap_or_default();
    gib_punkte(r, &w)
}

fn path(r: &mut Ruf) -> Result<(), Fehler> { weg_rufen(r, false) }
fn path_to_nearest(r: &mut Ruf) -> Result<(), Fehler> { weg_rufen(r, true) }

fn path_length(r: &mut Ruf) -> Result<(), Fehler> {
    let z = zahlen(r, 0)?;
    let v: Vec<P> = z.chunks(2).map(|c| p(c[0], c[1])).collect();
    r.gib_zahl(weg::laenge(&v));
    Ok(())
}

fn is_walkable(r: &mut Ruf) -> Result<(), Fehler> {
    let q = punkt(r, 1)?;
    let n = nav(r)?;
    r.gib_bool(n.welt.netz().begehbar(q));
    Ok(())
}

fn nearest(r: &mut Ruf) -> Result<(), Fehler> {
    let q = punkt(r, 1)?;
    let n = nav(r)?;
    let v: Vec<P> = n.welt.netz().naechster(q).into_iter().collect();
    gib_punkte(r, &v)
}

fn random_point(r: &mut Ruf) -> Result<(), Fehler> {
    let m = if r.anzahl() > 2 { punkt(r, 1)? } else { P::default() };
    let rad = if r.anzahl() > 3 { r.zahl(3)? } else { -1.0 };
    if !rad.is_finite() { return Err(r.fehler(&format!("r muss eine Zahl sein, nicht {}", rad))); }
    let n = nav(r)?;
    n.welt.netz();
    let netz = n.welt.netz_gebaut().unwrap();
    let v: Vec<P> = figuren::zufallspunkt(netz, &mut n.zufall, m, rad).into_iter().collect();
    gib_punkte(r, &v)
}

fn raycast(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (punkt(r, 1)?, punkt(r, 3)?);
    let modus = if r.anzahl() > 5 { r.text(5)?.to_ascii_lowercase() } else { "walk".to_string() };
    let n = nav(r)?;
    let t = match modus.as_str() {
        "walk" => n.welt.netz().strahl(a, b),
        "sight" => n.welt.sicht(a, b),
        _ => return Err(r.fehler(&format!("mode ist walk oder sight, nicht '{}'", modus))),
    };
    gib_punkte(r, &[a + (b - a) * t])
}

fn line_of_sight(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (punkt(r, 1)?, punkt(r, 3)?);
    let n = nav(r)?;
    r.gib_bool(n.welt.sicht(a, b) >= 1.0);
    Ok(())
}

fn set_seed(r: &mut Ruf) -> Result<(), Fehler> {
    let k = r.ganz(1)?;
    nav(r)?.zufall = Zufall(k as u64);
    Ok(())
}

// ------------------------------------------------------------- Figuren

fn agent_add(r: &mut Ruf) -> Result<(), Fehler> {
    let q = punkt(r, 1)?;
    let rad = nicht_negativ(r, 3, "radius")?;
    let tempo = nicht_negativ(r, 4, "speed")?;
    let n = nav(r)?;
    let id = n.schar.naechste;
    n.schar.naechste += 1;
    n.schar.figuren.insert(id, Figur::neu(q, rad, tempo));
    r.gib_ganz(id);
    Ok(())
}

fn agent_remove(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let id = r.ganz(1)?;
    if n.schar.figuren.remove(&id).is_none() { return Err(r.fehler(&format!("keine Figur {} in diesem NAV", id))); }
    Ok(())
}

fn agent_count(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    r.gib_ganz(n.schar.figuren.len() as i64);
    Ok(())
}

fn agent_ids(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let w: Vec<Wert> = n.schar.figuren.keys().map(|&i| Wert::Ganz(i)).collect();
    r.gib_feld(typ::INTEGER, &w)
}

fn agent_set_target(r: &mut Ruf) -> Result<(), Fehler> {
    let z = punkt(r, 2)?;
    let n = nav(r)?;
    figur(r, n, 1)?.auftrag(Auftrag::Ziel(z));
    Ok(())
}

fn agent_stop(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let f = figur(r, n, 1)?;
    f.auftrag(Auftrag::Nichts);
    f.vel = P::default();
    Ok(())
}

fn agent_wander(r: &mut Ruf) -> Result<(), Fehler> {
    let m = punkt(r, 2)?;
    let rad = nicht_negativ(r, 4, "r")?;
    let n = nav(r)?;
    figur(r, n, 1)?.auftrag(Auftrag::Streifen { mitte: m, r: rad });
    Ok(())
}

fn agent_flee(r: &mut Ruf) -> Result<(), Fehler> {
    let von = punkt(r, 2)?;
    let d = nicht_negativ(r, 4, "distance")?;
    let n = nav(r)?;
    figur(r, n, 1)?.auftrag(Auftrag::Fliehen { von, abstand: d });
    Ok(())
}

fn agent_follow(r: &mut Ruf) -> Result<(), Fehler> {
    let wem = r.ganz(2)?;
    let d = nicht_negativ(r, 3, "distance")?;
    let n = nav(r)?;
    if r.ganz(1)? == wem { return Err(r.fehler("eine Figur folgt nicht sich selbst")); }
    if !n.schar.figuren.contains_key(&wem) { return Err(r.fehler(&format!("keine Figur {} in diesem NAV", wem))); }
    figur(r, n, 1)?.auftrag(Auftrag::Folgen { wem, abstand: d });
    Ok(())
}

fn agent_set_mode(r: &mut Ruf) -> Result<(), Fehler> {
    let w = r.text(2)?.to_string();
    let m = Modus::aus(&w).ok_or_else(|| r.fehler(&format!("mode ist move, steer oder obstacle, nicht '{}'", w)))?;
    let n = nav(r)?;
    let f = figur(r, n, 1)?;
    f.modus = m;
    if m == Modus::Hindernis { f.auftrag(Auftrag::Nichts); }
    Ok(())
}

fn agent_set_speed(r: &mut Ruf) -> Result<(), Fehler> {
    let v = nicht_negativ(r, 2, "speed")?;
    let n = nav(r)?;
    figur(r, n, 1)?.tempo = v;
    Ok(())
}

fn agent_set_pos(r: &mut Ruf) -> Result<(), Fehler> {
    let q = punkt(r, 2)?;
    let n = nav(r)?;
    figur(r, n, 1)?.pos = q;
    Ok(())
}

fn update(r: &mut Ruf) -> Result<(), Fehler> {
    let dt = nicht_negativ(r, 1, "dt")?;
    let n = nav(r)?;
    figuren::schritt(&mut n.welt, &mut n.schar, &mut n.zufall, dt);
    Ok(())
}

fn agent_x(r: &mut Ruf) -> Result<(), Fehler> { let n = nav(r)?; let x = figur(r, n, 1)?.pos.x; r.gib_zahl(x); Ok(()) }
fn agent_y(r: &mut Ruf) -> Result<(), Fehler> { let n = nav(r)?; let y = figur(r, n, 1)?.pos.y; r.gib_zahl(y); Ok(()) }
fn agent_angle(r: &mut Ruf) -> Result<(), Fehler> { let n = nav(r)?; let w = figur(r, n, 1)?.winkel; r.gib_zahl(w); Ok(()) }

fn agent_velocity(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let v = figur(r, n, 1)?.vel;
    gib_punkte(r, &[v])
}

fn agent_state(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let z = figur(r, n, 1)?.zustand.wort();
    r.gib_text(z);
    Ok(())
}

fn agent_path(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let w = figur(r, n, 1)?.restweg();
    gib_punkte(r, &w)
}

fn agent_positions(r: &mut Ruf) -> Result<(), Fehler> {
    let n = nav(r)?;
    let w: Vec<Wert> = n.schar.figuren.values()
        .flat_map(|f| [Wert::Zahl(f.pos.x), Wert::Zahl(f.pos.y), Wert::Zahl(f.winkel)])
        .collect();
    r.gib_feld(typ::FLOAT, &w)
}

modul!("nav",
    befehle: [
        befehl!("NAV_NEW", "NAV_NEW(radius: FLOAT = 0.0) AS NAV", new),
        befehl!("NAV_FREE", "NAV_FREE(nav: NAV)", free),
        befehl!("NAV_SET_BOUNDS", "NAV_SET_BOUNDS(nav: NAV, points: ARRAY)", set_bounds),
        befehl!("NAV_SET_RECT", "NAV_SET_RECT(nav: NAV, x: FLOAT, y: FLOAT, w: FLOAT, h: FLOAT)", set_rect),
        befehl!("NAV_ADD_OBSTACLE", "NAV_ADD_OBSTACLE(nav: NAV, points: ARRAY, blocks_sight: BOOLEAN = TRUE) AS INTEGER", add_obstacle),
        befehl!("NAV_ADD_RECT", "NAV_ADD_RECT(nav: NAV, x: FLOAT, y: FLOAT, w: FLOAT, h: FLOAT, blocks_sight: BOOLEAN = TRUE) AS INTEGER", add_rect),
        befehl!("NAV_ADD_CIRCLE", "NAV_ADD_CIRCLE(nav: NAV, x: FLOAT, y: FLOAT, r: FLOAT, blocks_sight: BOOLEAN = TRUE) AS INTEGER", add_circle),
        befehl!("NAV_REMOVE_OBSTACLE", "NAV_REMOVE_OBSTACLE(nav: NAV, obstacle: INTEGER)", remove_obstacle),
        befehl!("NAV_SET_OBSTACLE_ACTIVE", "NAV_SET_OBSTACLE_ACTIVE(nav: NAV, obstacle: INTEGER, active: BOOLEAN)", set_obstacle_active),
        befehl!("NAV_OBSTACLE_ACTIVE", "NAV_OBSTACLE_ACTIVE(nav: NAV, obstacle: INTEGER) AS BOOLEAN", obstacle_active),
        befehl!("NAV_BUILD", "NAV_BUILD(nav: NAV)", build),
        befehl!("NAV_TRIANGLES", "NAV_TRIANGLES(nav: NAV) AS ARRAY OF FLOAT", triangles),
        befehl!("NAV_TRIANGLE_COUNT", "NAV_TRIANGLE_COUNT(nav: NAV) AS INTEGER", triangle_count),
        befehl!("NAV_PATH", "NAV_PATH(nav: NAV, x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT) AS ARRAY OF FLOAT", path),
        befehl!("NAV_PATH_TO_NEAREST", "NAV_PATH_TO_NEAREST(nav: NAV, x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT) AS ARRAY OF FLOAT", path_to_nearest),
        befehl!("NAV_PATH_LENGTH", "NAV_PATH_LENGTH(path: ARRAY) AS FLOAT", path_length),
        befehl!("NAV_IS_WALKABLE", "NAV_IS_WALKABLE(nav: NAV, x: FLOAT, y: FLOAT) AS BOOLEAN", is_walkable),
        befehl!("NAV_NEAREST", "NAV_NEAREST(nav: NAV, x: FLOAT, y: FLOAT) AS ARRAY OF FLOAT", nearest),
        befehl!("NAV_RANDOM_POINT", "NAV_RANDOM_POINT(nav: NAV, x: FLOAT = 0.0, y: FLOAT = 0.0, r: FLOAT = -1.0) AS ARRAY OF FLOAT", random_point),
        befehl!("NAV_RAYCAST", "NAV_RAYCAST(nav: NAV, x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT, mode: STRING = \"walk\") AS ARRAY OF FLOAT", raycast),
        befehl!("NAV_LINE_OF_SIGHT", "NAV_LINE_OF_SIGHT(nav: NAV, x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT) AS BOOLEAN", line_of_sight),
        befehl!("NAV_SET_SEED", "NAV_SET_SEED(nav: NAV, seed: INTEGER)", set_seed),
        befehl!("NAV_AGENT_ADD", "NAV_AGENT_ADD(nav: NAV, x: FLOAT, y: FLOAT, radius: FLOAT, speed: FLOAT) AS INTEGER", agent_add),
        befehl!("NAV_AGENT_REMOVE", "NAV_AGENT_REMOVE(nav: NAV, agent: INTEGER)", agent_remove),
        befehl!("NAV_AGENT_COUNT", "NAV_AGENT_COUNT(nav: NAV) AS INTEGER", agent_count),
        befehl!("NAV_AGENT_IDS", "NAV_AGENT_IDS(nav: NAV) AS ARRAY OF INTEGER", agent_ids),
        befehl!("NAV_AGENT_SET_TARGET", "NAV_AGENT_SET_TARGET(nav: NAV, agent: INTEGER, x: FLOAT, y: FLOAT)", agent_set_target),
        befehl!("NAV_AGENT_STOP", "NAV_AGENT_STOP(nav: NAV, agent: INTEGER)", agent_stop),
        befehl!("NAV_AGENT_WANDER", "NAV_AGENT_WANDER(nav: NAV, agent: INTEGER, x: FLOAT, y: FLOAT, r: FLOAT)", agent_wander),
        befehl!("NAV_AGENT_FLEE", "NAV_AGENT_FLEE(nav: NAV, agent: INTEGER, x: FLOAT, y: FLOAT, distance: FLOAT)", agent_flee),
        befehl!("NAV_AGENT_FOLLOW", "NAV_AGENT_FOLLOW(nav: NAV, agent: INTEGER, other: INTEGER, distance: FLOAT)", agent_follow),
        befehl!("NAV_AGENT_SET_MODE", "NAV_AGENT_SET_MODE(nav: NAV, agent: INTEGER, mode: STRING)", agent_set_mode),
        befehl!("NAV_AGENT_SET_SPEED", "NAV_AGENT_SET_SPEED(nav: NAV, agent: INTEGER, speed: FLOAT)", agent_set_speed),
        befehl!("NAV_AGENT_SET_POS", "NAV_AGENT_SET_POS(nav: NAV, agent: INTEGER, x: FLOAT, y: FLOAT)", agent_set_pos),
        befehl!("NAV_UPDATE", "NAV_UPDATE(nav: NAV, dt: FLOAT)", update),
        befehl!("NAV_AGENT_X", "NAV_AGENT_X(nav: NAV, agent: INTEGER) AS FLOAT", agent_x),
        befehl!("NAV_AGENT_Y", "NAV_AGENT_Y(nav: NAV, agent: INTEGER) AS FLOAT", agent_y),
        befehl!("NAV_AGENT_ANGLE", "NAV_AGENT_ANGLE(nav: NAV, agent: INTEGER) AS FLOAT", agent_angle),
        befehl!("NAV_AGENT_VELOCITY", "NAV_AGENT_VELOCITY(nav: NAV, agent: INTEGER) AS ARRAY OF FLOAT", agent_velocity),
        befehl!("NAV_AGENT_STATE$", "NAV_AGENT_STATE$(nav: NAV, agent: INTEGER) AS STRING", agent_state),
        befehl!("NAV_AGENT_PATH", "NAV_AGENT_PATH(nav: NAV, agent: INTEGER) AS ARRAY OF FLOAT", agent_path),
        befehl!("NAV_AGENT_POSITIONS", "NAV_AGENT_POSITIONS(nav: NAV) AS ARRAY OF FLOAT", agent_positions),
    ],
    arten: [art!("NAV", "NAV_FREE", Nav)],
    abi: 2);

doku!(
    befehle: [
        ("NAV_NEW", "eine Welt fuer Wege und Figuren; radius = Abstand der Figurenmitten zu Waenden",
                    "a world for paths and agents; radius = distance of the agents' centres from walls"),
        ("NAV_FREE", "gibt die Welt frei", "frees the world"),
        ("NAV_SET_BOUNDS", "der Umriss als Vieleck [x0, y0, x1, y1, ...]; ausserhalb ist nichts begehbar",
                           "the outline as a polygon [x0, y0, x1, y1, ...]; nothing outside is walkable"),
        ("NAV_SET_RECT", "der Umriss als Rechteck", "the outline as a rectangle"),
        ("NAV_ADD_OBSTACLE", "ein Hindernis als Vieleck, liefert seine Nummer; blocks_sight = FALSE laesst den Blick durch",
                             "an obstacle as a polygon, returns its number; blocks_sight = FALSE lets the view through"),
        ("NAV_ADD_RECT", "ein rechteckiges Hindernis, liefert seine Nummer", "a rectangular obstacle, returns its number"),
        ("NAV_ADD_CIRCLE", "ein rundes Hindernis, liefert seine Nummer", "a round obstacle, returns its number"),
        ("NAV_REMOVE_OBSTACLE", "entfernt ein Hindernis", "removes an obstacle"),
        ("NAV_SET_OBSTACLE_ACTIVE", "schaltet ein Hindernis ein oder aus (Tuer zu, Tuer auf)", "switches an obstacle on or off (door shut, door open)"),
        ("NAV_OBSTACLE_ACTIVE", "ist das Hindernis eingeschaltet?", "is the obstacle switched on?"),
        ("NAV_BUILD", "baut das Netz jetzt (sonst bei der naechsten Frage)", "builds the mesh now (otherwise at the next query)"),
        ("NAV_TRIANGLES", "die begehbaren Dreiecke zum Zeichnen, je 6 Werte x1, y1, x2, y2, x3, y3",
                          "the walkable triangles for drawing, 6 values each x1, y1, x2, y2, x3, y3"),
        ("NAV_TRIANGLE_COUNT", "wie viele begehbare Dreiecke das Netz hat", "how many walkable triangles the mesh has"),
        ("NAV_PATH", "der kuerzeste Weg [x0, y0, ...] mit den Ecken, an denen er abknickt; leer, wenn das Ziel nicht erreichbar ist",
                     "the shortest path [x0, y0, ...] with the corners where it bends; empty if the target cannot be reached"),
        ("NAV_PATH_TO_NEAREST", "wie NAV_PATH, aber so nah ans Ziel wie moeglich, wenn es nicht erreichbar ist",
                                "like NAV_PATH, but as close to the target as possible if it cannot be reached"),
        ("NAV_PATH_LENGTH", "die Laenge eines Weges", "the length of a path"),
        ("NAV_IS_WALKABLE", "ist der Punkt begehbar?", "is the point walkable?"),
        ("NAV_NEAREST", "der naechste begehbare Punkt [x, y]; leer, wenn nichts begehbar ist",
                        "the nearest walkable point [x, y]; empty if nothing is walkable"),
        ("NAV_RANDOM_POINT", "ein zufaelliger begehbarer Punkt [x, y], im Kreis um (x, y) mit Radius r (r < 0: ueberall)",
                             "a random walkable point [x, y], within the circle around (x, y) with radius r (r < 0: anywhere)"),
        ("NAV_RAYCAST", "wie weit ein Strahl kommt [x, y]: walk gegen das Netz, sight gegen die echten Umrisse",
                        "how far a ray gets [x, y]: walk against the mesh, sight against the real outlines"),
        ("NAV_LINE_OF_SIGHT", "ist der Blick von Punkt zu Punkt frei?", "is the view from point to point clear?"),
        ("NAV_SET_SEED", "Keim fuer Zufallspunkte und Umherstreifen", "seed for random points and wandering"),
        ("NAV_AGENT_ADD", "eine Figur (Kreis mit radius, speed Einheiten je Sekunde), liefert ihre Nummer",
                          "an agent (circle with radius, speed units per second), returns its number"),
        ("NAV_AGENT_REMOVE", "entfernt eine Figur", "removes an agent"),
        ("NAV_AGENT_COUNT", "wie viele Figuren es gibt", "how many agents there are"),
        ("NAV_AGENT_IDS", "die Nummern aller Figuren", "the numbers of all agents"),
        ("NAV_AGENT_SET_TARGET", "die Figur geht zum Punkt", "the agent walks to the point"),
        ("NAV_AGENT_STOP", "die Figur bleibt stehen", "the agent stops"),
        ("NAV_AGENT_WANDER", "die Figur streift im Kreis um (x, y) umher", "the agent wanders within the circle around (x, y)"),
        ("NAV_AGENT_FLEE", "die Figur flieht vor dem Punkt, bis distance erreicht ist", "the agent flees from the point until distance is reached"),
        ("NAV_AGENT_FOLLOW", "die Figur folgt einer anderen mit Abstand distance", "the agent follows another one at distance"),
        ("NAV_AGENT_SET_MODE", "move: das Modul bewegt sie, steer: nur die Geschwindigkeit, obstacle: die anderen weichen aus",
                               "move: the module moves it, steer: only the velocity, obstacle: the others avoid it"),
        ("NAV_AGENT_SET_SPEED", "die hoechste Geschwindigkeit der Figur", "the agent's top speed"),
        ("NAV_AGENT_SET_POS", "setzt die Figur an einen Punkt", "puts the agent at a point"),
        ("NAV_UPDATE", "ein Schritt fuer alle Figuren (dt Sekunden): Weg folgen, ausweichen, auf dem Netz bleiben",
                       "one step for all agents (dt seconds): follow the path, avoid each other, stay on the mesh"),
        ("NAV_AGENT_X", "wo die Figur steht (x)", "where the agent stands (x)"),
        ("NAV_AGENT_Y", "wo die Figur steht (y)", "where the agent stands (y)"),
        ("NAV_AGENT_ANGLE", "wohin sie zuletzt ging, in Grad (0 = rechts, im Uhrzeigersinn)", "where it last walked, in degrees (0 = right, clockwise)"),
        ("NAV_AGENT_VELOCITY", "ihre Geschwindigkeit [vx, vy]", "its velocity [vx, vy]"),
        ("NAV_AGENT_STATE$", "idle, moving, arrived, unreachable oder stuck", "idle, moving, arrived, unreachable or stuck"),
        ("NAV_AGENT_PATH", "der Rest ihres Weges ab ihr", "the rest of its path from where it stands"),
        ("NAV_AGENT_POSITIONS", "alle Figuren auf einmal [x, y, Winkel, ...] in der Folge von NAV_AGENT_IDS",
                                "all agents at once [x, y, angle, ...] in the order of NAV_AGENT_IDS"),
    ],
    meldungen: [
        ("Koordinaten muessen endlich sein und hoechstens 1e9 betragen, nicht {}", "coordinates must be finite and at most 1e9, not {}"),
        ("{} muss eine Zahl >= 0 sein, nicht {}", "{} must be a number >= 0, not {}"),
        ("Element {} der Punkteliste ist keine Zahl", "element {} of the point list is not a number"),
        ("die Punkteliste braucht eine gerade Zahl von Werten (x, y, ...), nicht {}", "the point list needs an even number of values (x, y, ...), not {}"),
        ("ein Vieleck braucht mindestens 3 Punkte, nicht {}", "a polygon needs at least 3 points, not {}"),
        ("das Vieleck hat keine Flaeche", "the polygon has no area"),
        ("das Vieleck schneidet sich selbst", "the polygon intersects itself"),
        ("w und h muessen > 0 sein, nicht {} und {}", "w and h must be > 0, not {} and {}"),
        ("r muss > 0 sein, nicht {}", "r must be > 0, not {}"),
        ("r muss eine Zahl sein, nicht {}", "r must be a number, not {}"),
        ("keine Figur {} in diesem NAV", "no agent {} in this NAV"),
        ("kein Hindernis {} in diesem NAV", "no obstacle {} in this NAV"),
        ("mode ist walk oder sight, nicht '{}'", "mode is walk or sight, not '{}'"),
        ("mode ist move, steer oder obstacle, nicht '{}'", "mode is move, steer or obstacle, not '{}'"),
        ("eine Figur folgt nicht sich selbst", "an agent does not follow itself"),
    ]);
