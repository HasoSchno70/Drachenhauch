//! Licht und Schatten in 2D fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md): Lampen und Waende, daraus eine Lichtkarte, die das
//! Programm mit `BLEND_MODE("multiply")` ueber seine Szene legt, und die
//! Helligkeit an jedem Punkt. Gerechnet wird in `licht.rs` (ohne Laufzeit
//! pruefbar), hier nur die Anbindung.
//!
//! ```basic
//! IMPORT "glow"
//! DIM g AS GLOW = GLOW_NEW(RGB(30, 30, 50))
//! GLOW_WALL_ADD_RECT(g, 300, 200, 80, 60)
//! DIM fackel AS INTEGER = GLOW_LIGHT_ADD(g, 200, 200, 180, RGB(255, 190, 110))
//! GLOW_RENDER(g, karte, 0, 0, 800, 600)
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-glow.md.

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod geo;
mod licht;

use geo::{p, P};
use licht::{Kegel, Lampe, Raster, Wand, Welt};

const GLOW: u32 = 0;
const MAX_KOORDINATE: f64 = 1e9;
const KREIS_ECKEN: usize = 24;
/// Mehr Kaestchen nimmt GLOW_LEVELS nicht.
const MAX_FELD: i64 = 4_000_000;

// ---------------------------------------------------------------- Helfer

fn welt<'a>(r: &Ruf<'a>) -> Result<&'a mut Welt, Fehler> { r.handle(0, GLOW) }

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
    if !x.is_finite() || !(0.0..=MAX_KOORDINATE).contains(&x) {
        return Err(r.fehler(&format!("{} muss eine Zahl >= 0 sein, nicht {}", name, x)));
    }
    Ok(x)
}

fn positiv(r: &Ruf, i: usize, name: &str) -> Result<f64, Fehler> {
    let x = r.zahl(i)?;
    if !x.is_finite() || x <= 0.0 || x > MAX_KOORDINATE {
        return Err(r.fehler(&format!("{} muss eine Zahl > 0 sein, nicht {}", name, x)));
    }
    Ok(x)
}

fn groesse(r: &Ruf, i: usize) -> Result<(f64, f64), Fehler> { Ok((positiv(r, i, "w")?, positiv(r, i + 1, "h")?)) }

fn farbe(r: &Ruf, i: usize) -> Result<[f64; 3], Fehler> {
    let c = r.ganz(i)?;
    Ok([16, 8, 0].map(|s| ((c >> s) & 0xFF) as f64 / 255.0))
}

/// Mehr als voll geht nicht: der hellste Kanal wird 1, die anderen gehen im
/// selben Verhaeltnis mit -- einzeln gekappt kippte Orange ins Gelbe.
fn als_rgb(f: [f32; 3]) -> [u8; 3] {
    let k = 255.0 / f[0].max(f[1]).max(f[2]).max(1.0);
    f.map(|x| (x * k + 0.5) as u8)
}

fn vieleck(r: &Ruf, i: usize) -> Result<Vec<P>, Fehler> {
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
    let mut v: Vec<P> = z.chunks(2).map(|c| p(c[0], c[1])).collect();
    v.dedup();
    if v.len() > 1 && v[0] == v[v.len() - 1] { v.pop(); }
    if v.len() < 3 { return Err(r.fehler(&format!("ein Vieleck braucht mindestens 3 Punkte, nicht {}", v.len()))); }
    Ok(v)
}

fn wand<'a>(r: &Ruf, w: &'a mut Welt) -> Result<&'a mut Wand, Fehler> {
    let id = r.ganz(1)?;
    w.waende.get_mut(&id).ok_or_else(|| r.fehler(&format!("keine Wand {} in diesem GLOW", id)))
}

fn lampe<'a>(r: &Ruf, w: &'a mut Welt) -> Result<&'a mut Lampe, Fehler> {
    let id = r.ganz(1)?;
    w.lampen.get_mut(&id).ok_or_else(|| r.fehler(&format!("keine Lampe {} in diesem GLOW", id)))
}

// ----------------------------------------------------------------- Welt

fn new(r: &mut Ruf) -> Result<(), Fehler> {
    let grund = if r.anzahl() > 0 { farbe(r, 0)? } else { [0.0; 3] };
    let tiefe = if r.anzahl() > 1 { nicht_negativ(r, 1, "depth")? } else { 12.0 };
    r.gib_handle(GLOW, Box::new(Welt::neu(grund, tiefe)));
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> { r.handle_frei(0, GLOW)?; Ok(()) }

fn set_ambient(r: &mut Ruf) -> Result<(), Fehler> {
    let f = farbe(r, 1)?;
    welt(r)?.grund = f;
    Ok(())
}

fn set_depth(r: &mut Ruf) -> Result<(), Fehler> {
    let t = nicht_negativ(r, 1, "depth")?;
    welt(r)?.tiefe = t;
    Ok(())
}

// ---------------------------------------------------------------- Waende

fn wall_add(r: &mut Ruf) -> Result<(), Fehler> {
    let v = vieleck(r, 1)?;
    if geo::flaeche(&v).abs() < 1e-12 { return Err(r.fehler("das Vieleck hat keine Flaeche")); }
    let o = v[0];
    r.gib_ganz(welt(r)?.wand(Wand::vieleck(v, o)));
    Ok(())
}

fn wall_add_rect(r: &mut Ruf) -> Result<(), Fehler> {
    let o = punkt(r, 1)?;
    let (w, h) = groesse(r, 3)?;
    r.gib_ganz(welt(r)?.wand(Wand::vieleck(vec![o, o + p(w, 0.0), o + p(w, h), o + p(0.0, h)], o)));
    Ok(())
}

fn wall_add_circle(r: &mut Ruf) -> Result<(), Fehler> {
    let m = punkt(r, 1)?;
    let kr = positiv(r, 3, "r")?;
    r.gib_ganz(welt(r)?.wand(Wand::vieleck(geo::kreis(m, kr, KREIS_ECKEN), m)));
    Ok(())
}

fn wall_add_line(r: &mut Ruf) -> Result<(), Fehler> {
    let (a, b) = (punkt(r, 1)?, punkt(r, 3)?);
    if a == b { return Err(r.fehler("Anfang und Ende der Strecke sind derselbe Punkt")); }
    r.gib_ganz(welt(r)?.wand(Wand::strecke(a, b)));
    Ok(())
}

fn wall_add_tiles(r: &mut Ruf) -> Result<(), Fehler> {
    let werte = r.feld(1)?;
    let spalten = r.ganz(2)?;
    let (b, h) = (positiv(r, 3, "tile_w")?, positiv(r, 4, "tile_h")?);
    let o = p(if r.anzahl() > 5 { koord(r, 5)? } else { 0.0 }, if r.anzahl() > 6 { koord(r, 6)? } else { 0.0 });
    let mut fest = Vec::with_capacity(werte.len());
    for (k, w) in werte.iter().enumerate() {
        fest.push(match w {
            Wert::Ganz(n) => *n != 0,
            Wert::Bool(s) => *s,
            _ => return Err(r.fehler(&format!("Kachel {} ist weder INTEGER noch BOOLEAN", k))),
        });
    }
    if spalten < 1 || werte.is_empty() || werte.len() as i64 % spalten != 0 {
        return Err(r.fehler(&format!("{} Kacheln ergeben keine ganzen Zeilen zu {} Spalten", werte.len(), spalten)));
    }
    r.gib_ganz(welt(r)?.wand(Wand::kacheln(&fest, spalten as usize, b, h, o)));
    Ok(())
}

fn wall_remove(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    wand(r, w)?;
    w.waende.remove(&r.ganz(1)?);
    Ok(())
}

fn wall_set_pos(r: &mut Ruf) -> Result<(), Fehler> {
    let q = punkt(r, 2)?;
    wand(r, welt(r)?)?.setzen(q);
    Ok(())
}

fn wall_set_active(r: &mut Ruf) -> Result<(), Fehler> {
    let an = r.schalter(2)?;
    wand(r, welt(r)?)?.aktiv = an;
    Ok(())
}

fn wall_active(r: &mut Ruf) -> Result<(), Fehler> { r.gib_bool(wand(r, welt(r)?)?.aktiv); Ok(()) }

fn wall_count(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(welt(r)?.waende.len() as i64); Ok(()) }

// ---------------------------------------------------------------- Lampen

fn light_add(r: &mut Ruf) -> Result<(), Fehler> {
    let ort = punkt(r, 1)?;
    let l = Lampe {
        ort,
        r: positiv(r, 3, "r")?,
        farbe: if r.anzahl() > 4 { farbe(r, 4)? } else { [1.0; 3] },
        staerke: if r.anzahl() > 5 { nicht_negativ(r, 5, "intensity")? } else { 1.0 },
        groesse: if r.anzahl() > 6 { nicht_negativ(r, 6, "size")? } else { 4.0 },
        kegel: None,
        aktiv: true,
    };
    r.gib_ganz(welt(r)?.lampe(l));
    Ok(())
}

fn light_remove(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    lampe(r, w)?;
    w.lampen.remove(&r.ganz(1)?);
    Ok(())
}

fn light_set_pos(r: &mut Ruf) -> Result<(), Fehler> {
    let q = punkt(r, 2)?;
    lampe(r, welt(r)?)?.ort = q;
    Ok(())
}

fn light_set_radius(r: &mut Ruf) -> Result<(), Fehler> {
    let x = positiv(r, 2, "r")?;
    lampe(r, welt(r)?)?.r = x;
    Ok(())
}

fn light_set_color(r: &mut Ruf) -> Result<(), Fehler> {
    let f = farbe(r, 2)?;
    lampe(r, welt(r)?)?.farbe = f;
    Ok(())
}

fn light_set_intensity(r: &mut Ruf) -> Result<(), Fehler> {
    let x = nicht_negativ(r, 2, "intensity")?;
    lampe(r, welt(r)?)?.staerke = x;
    Ok(())
}

fn light_set_size(r: &mut Ruf) -> Result<(), Fehler> {
    let x = nicht_negativ(r, 2, "size")?;
    lampe(r, welt(r)?)?.groesse = x;
    Ok(())
}

fn light_set_cone(r: &mut Ruf) -> Result<(), Fehler> {
    let grad = koord(r, 2)?;
    let breite = positiv(r, 3, "width_deg")?;
    let weich = if r.anzahl() > 4 { nicht_negativ(r, 4, "soft_deg")? } else { 10.0 };
    lampe(r, welt(r)?)?.kegel = if breite >= 360.0 { None } else { Some(Kegel::neu(grad, breite, weich)) };
    Ok(())
}

fn light_set_active(r: &mut Ruf) -> Result<(), Fehler> {
    let an = r.schalter(2)?;
    lampe(r, welt(r)?)?.aktiv = an;
    Ok(())
}

fn light_active(r: &mut Ruf) -> Result<(), Fehler> { r.gib_bool(lampe(r, welt(r)?)?.aktiv); Ok(()) }

fn light_count(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(welt(r)?.lampen.len() as i64); Ok(()) }

fn light_reaches(r: &mut Ruf) -> Result<(), Fehler> {
    let q = punkt(r, 2)?;
    let w = welt(r)?;
    lampe(r, w)?;
    r.gib_bool(w.trifft(&w.lampen[&r.ganz(1)?], q));
    Ok(())
}

fn light_polygon(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    lampe(r, w)?;
    let v = w.vieleck(&w.lampen[&r.ganz(1)?]);
    let z: Vec<Wert> = v.iter().flat_map(|q| [Wert::Ganz(q.x.round() as i64), Wert::Ganz(q.y.round() as i64)]).collect();
    r.gib_feld(typ::INTEGER, &z)
}

// ------------------------------------------------------- Bild und Fragen

fn raster(r: &Ruf, i: usize, spalten: usize, zeilen: usize) -> Result<Raster, Fehler> {
    let o = punkt(r, i)?;
    let (w, h) = groesse(r, i + 2)?;
    Ok(Raster { o, w, h, spalten, zeilen })
}

fn render(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let mut bild = r.bild(1)?;
    let ra = raster(r, 2, bild.breite as usize, bild.hoehe as usize)?;
    for (q, f) in bild.rgba.chunks_exact_mut(4).zip(w.karte(&ra)) {
        q[..3].copy_from_slice(&als_rgb(f));
        q[3] = 255;
    }
    r.bild_setzen(1, &bild.rgba)
}

fn levels(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let (s, z) = (r.ganz(5)?, r.ganz(6)?);
    if s < 1 || z < 1 || s.saturating_mul(z) > MAX_FELD {
        return Err(r.fehler(&format!("columns und rows muessen >= 1 sein und zusammen hoechstens {} Felder ergeben, nicht {} und {}", MAX_FELD, s, z)));
    }
    let ra = raster(r, 1, s as usize, z as usize)?;
    let v: Vec<Wert> = w.karte(&ra).iter().map(|f| Wert::Zahl(f[0].max(f[1]).max(f[2]).min(1.0) as f64)).collect();
    r.gib_feld(typ::FLOAT, &v)
}

fn level(r: &mut Ruf) -> Result<(), Fehler> {
    let f = welt(r)?.hell(punkt(r, 1)?);
    r.gib_zahl(f[0].max(f[1]).max(f[2]).min(1.0));
    Ok(())
}

fn color(r: &mut Ruf) -> Result<(), Fehler> {
    let f = als_rgb(welt(r)?.hell(punkt(r, 1)?).map(|x| x as f32));
    r.gib_ganz(f.iter().fold(0, |c, k| c << 8 | *k as i64));
    Ok(())
}

modul!("glow",
    befehle: [
        befehl!("GLOW_NEW", "GLOW_NEW(ambient: INTEGER = 0, depth: FLOAT = 12.0) AS GLOW", new),
        befehl!("GLOW_FREE", "GLOW_FREE(glow: GLOW)", free),
        befehl!("GLOW_SET_AMBIENT", "GLOW_SET_AMBIENT(glow: GLOW, color: INTEGER)", set_ambient),
        befehl!("GLOW_SET_DEPTH", "GLOW_SET_DEPTH(glow: GLOW, depth: FLOAT)", set_depth),
        befehl!("GLOW_WALL_ADD", "GLOW_WALL_ADD(glow: GLOW, points: ARRAY) AS INTEGER", wall_add),
        befehl!("GLOW_WALL_ADD_RECT", "GLOW_WALL_ADD_RECT(glow: GLOW, x: FLOAT, y: FLOAT, w: FLOAT, h: FLOAT) AS INTEGER", wall_add_rect),
        befehl!("GLOW_WALL_ADD_CIRCLE", "GLOW_WALL_ADD_CIRCLE(glow: GLOW, x: FLOAT, y: FLOAT, r: FLOAT) AS INTEGER", wall_add_circle),
        befehl!("GLOW_WALL_ADD_LINE", "GLOW_WALL_ADD_LINE(glow: GLOW, x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT) AS INTEGER", wall_add_line),
        befehl!("GLOW_WALL_ADD_TILES", "GLOW_WALL_ADD_TILES(glow: GLOW, tiles: ARRAY, columns: INTEGER, tile_w: FLOAT, tile_h: FLOAT, x: FLOAT = 0.0, y: FLOAT = 0.0) AS INTEGER", wall_add_tiles),
        befehl!("GLOW_WALL_REMOVE", "GLOW_WALL_REMOVE(glow: GLOW, wall: INTEGER)", wall_remove),
        befehl!("GLOW_WALL_SET_POS", "GLOW_WALL_SET_POS(glow: GLOW, wall: INTEGER, x: FLOAT, y: FLOAT)", wall_set_pos),
        befehl!("GLOW_WALL_SET_ACTIVE", "GLOW_WALL_SET_ACTIVE(glow: GLOW, wall: INTEGER, active: BOOLEAN)", wall_set_active),
        befehl!("GLOW_WALL_ACTIVE", "GLOW_WALL_ACTIVE(glow: GLOW, wall: INTEGER) AS BOOLEAN", wall_active),
        befehl!("GLOW_WALL_COUNT", "GLOW_WALL_COUNT(glow: GLOW) AS INTEGER", wall_count),
        befehl!("GLOW_LIGHT_ADD", "GLOW_LIGHT_ADD(glow: GLOW, x: FLOAT, y: FLOAT, r: FLOAT, color: INTEGER = 16777215, intensity: FLOAT = 1.0, size: FLOAT = 4.0) AS INTEGER", light_add),
        befehl!("GLOW_LIGHT_REMOVE", "GLOW_LIGHT_REMOVE(glow: GLOW, light: INTEGER)", light_remove),
        befehl!("GLOW_LIGHT_SET_POS", "GLOW_LIGHT_SET_POS(glow: GLOW, light: INTEGER, x: FLOAT, y: FLOAT)", light_set_pos),
        befehl!("GLOW_LIGHT_SET_RADIUS", "GLOW_LIGHT_SET_RADIUS(glow: GLOW, light: INTEGER, r: FLOAT)", light_set_radius),
        befehl!("GLOW_LIGHT_SET_COLOR", "GLOW_LIGHT_SET_COLOR(glow: GLOW, light: INTEGER, color: INTEGER)", light_set_color),
        befehl!("GLOW_LIGHT_SET_INTENSITY", "GLOW_LIGHT_SET_INTENSITY(glow: GLOW, light: INTEGER, intensity: FLOAT)", light_set_intensity),
        befehl!("GLOW_LIGHT_SET_SIZE", "GLOW_LIGHT_SET_SIZE(glow: GLOW, light: INTEGER, size: FLOAT)", light_set_size),
        befehl!("GLOW_LIGHT_SET_CONE", "GLOW_LIGHT_SET_CONE(glow: GLOW, light: INTEGER, angle_deg: FLOAT, width_deg: FLOAT, soft_deg: FLOAT = 10.0)", light_set_cone),
        befehl!("GLOW_LIGHT_SET_ACTIVE", "GLOW_LIGHT_SET_ACTIVE(glow: GLOW, light: INTEGER, active: BOOLEAN)", light_set_active),
        befehl!("GLOW_LIGHT_ACTIVE", "GLOW_LIGHT_ACTIVE(glow: GLOW, light: INTEGER) AS BOOLEAN", light_active),
        befehl!("GLOW_LIGHT_COUNT", "GLOW_LIGHT_COUNT(glow: GLOW) AS INTEGER", light_count),
        befehl!("GLOW_LIGHT_REACHES", "GLOW_LIGHT_REACHES(glow: GLOW, light: INTEGER, x: FLOAT, y: FLOAT) AS BOOLEAN", light_reaches),
        befehl!("GLOW_LIGHT_POLYGON", "GLOW_LIGHT_POLYGON(glow: GLOW, light: INTEGER) AS ARRAY OF INTEGER", light_polygon),
        befehl!("GLOW_RENDER", "GLOW_RENDER(glow: GLOW, image: IMAGE, x: FLOAT, y: FLOAT, w: FLOAT, h: FLOAT)", render),
        befehl!("GLOW_LEVEL", "GLOW_LEVEL(glow: GLOW, x: FLOAT, y: FLOAT) AS FLOAT", level),
        befehl!("GLOW_LEVELS", "GLOW_LEVELS(glow: GLOW, x: FLOAT, y: FLOAT, w: FLOAT, h: FLOAT, columns: INTEGER, rows: INTEGER) AS ARRAY OF FLOAT", levels),
        befehl!("GLOW_COLOR", "GLOW_COLOR(glow: GLOW, x: FLOAT, y: FLOAT) AS INTEGER", color),
    ],
    arten: [art!("GLOW", "GLOW_FREE", Welt)],
    abi: 2);

doku!(
    befehle: [
        ("GLOW_NEW", "eine Welt aus Lampen und Waenden; ambient = Grundlicht (0 = stockdunkel), depth = wie weit Licht in Waende dringt",
                     "a world of lamps and walls; ambient = basic light (0 = pitch dark), depth = how far light gets into walls"),
        ("GLOW_FREE", "gibt die Welt frei", "frees the world"),
        ("GLOW_SET_AMBIENT", "das Grundlicht, das ueberall ankommt", "the basic light that gets everywhere"),
        ("GLOW_SET_DEPTH", "wie weit Licht in Waende dringt (0: Waende bleiben dunkel)", "how far light gets into walls (0: walls stay dark)"),
        ("GLOW_WALL_ADD", "eine Wand als Vieleck [x0, y0, x1, y1, ...], liefert ihre Nummer", "a wall as a polygon [x0, y0, x1, y1, ...], returns its number"),
        ("GLOW_WALL_ADD_RECT", "eine rechteckige Wand, liefert ihre Nummer", "a rectangular wall, returns its number"),
        ("GLOW_WALL_ADD_CIRCLE", "eine runde Wand (Saeule), liefert ihre Nummer", "a round wall (column), returns its number"),
        ("GLOW_WALL_ADD_LINE", "eine Wand ohne Dicke, liefert ihre Nummer", "a wall without thickness, returns its number"),
        ("GLOW_WALL_ADD_TILES", "eine Kachelkarte als eine Wand (Zeile fuer Zeile, 0 = frei), liefert ihre Nummer",
                                "a tile map as one wall (row by row, 0 = free), returns its number"),
        ("GLOW_WALL_REMOVE", "entfernt eine Wand", "removes a wall"),
        ("GLOW_WALL_SET_POS", "verschiebt eine Wand; die Stelle zaehlt wie beim Anlegen (Ecke, Mitte, erster Punkt)",
                              "moves a wall; the place counts as when adding it (corner, centre, first point)"),
        ("GLOW_WALL_SET_ACTIVE", "schaltet eine Wand ein oder aus (Tuer zu, Tuer auf)", "switches a wall on or off (door shut, door open)"),
        ("GLOW_WALL_ACTIVE", "ist die Wand eingeschaltet?", "is the wall switched on?"),
        ("GLOW_WALL_COUNT", "wie viele Waende es gibt", "how many walls there are"),
        ("GLOW_LIGHT_ADD", "eine Lampe mit Reichweite r, liefert ihre Nummer; size = ihre eigene Groesse (groesser = weichere Schatten)",
                           "a lamp with reach r, returns its number; size = its own size (bigger = softer shadows)"),
        ("GLOW_LIGHT_REMOVE", "entfernt eine Lampe", "removes a lamp"),
        ("GLOW_LIGHT_SET_POS", "setzt die Lampe an einen Punkt", "puts the lamp at a point"),
        ("GLOW_LIGHT_SET_RADIUS", "wie weit die Lampe reicht", "how far the lamp reaches"),
        ("GLOW_LIGHT_SET_COLOR", "die Farbe der Lampe", "the colour of the lamp"),
        ("GLOW_LIGHT_SET_INTENSITY", "die Staerke (1 = voll; zum Flackern je Bild setzen)", "the intensity (1 = full; set it each frame to flicker)"),
        ("GLOW_LIGHT_SET_SIZE", "die eigene Groesse der Lampe: 0 = harte Schatten", "the lamp's own size: 0 = hard shadows"),
        ("GLOW_LIGHT_SET_CONE", "ein Lichtkegel: Richtung und Oeffnung in Grad (0 = rechts, im Uhrzeigersinn); ab 360 leuchtet sie rundum",
                                "a cone of light: direction and opening in degrees (0 = right, clockwise); from 360 on it shines all around"),
        ("GLOW_LIGHT_SET_ACTIVE", "schaltet die Lampe ein oder aus", "switches the lamp on or off"),
        ("GLOW_LIGHT_ACTIVE", "ist die Lampe eingeschaltet?", "is the lamp switched on?"),
        ("GLOW_LIGHT_COUNT", "wie viele Lampen es gibt", "how many lamps there are"),
        ("GLOW_LIGHT_REACHES", "trifft das Licht der Lampe den Punkt?", "does the lamp's light reach the point?"),
        ("GLOW_LIGHT_POLYGON", "was die Lampe sieht, fertig fuer POLYGON", "what the lamp sees, ready for POLYGON"),
        ("GLOW_RENDER", "rechnet das Licht des Rechtecks (x, y, w, h) in das Bild; mit BLEND_MODE(\"multiply\") ueber die Szene legen",
                        "computes the light of the rectangle (x, y, w, h) into the image; draw it over the scene with BLEND_MODE(\"multiply\")"),
        ("GLOW_LEVEL", "wie hell es an einem Punkt ist (0 bis 1)", "how bright it is at a point (0 to 1)"),
        ("GLOW_LEVELS", "die Helligkeit eines ganzen Rechtecks als Feld, Zeile fuer Zeile", "the brightness of a whole rectangle as an array, row by row"),
        ("GLOW_COLOR", "die Farbe des Lichts an einem Punkt", "the colour of the light at a point"),
    ],
    meldungen: [
        ("Koordinaten muessen endlich sein und hoechstens 1e9 betragen, nicht {}", "coordinates must be finite and at most 1e9, not {}"),
        ("{} muss eine Zahl >= 0 sein, nicht {}", "{} must be a number >= 0, not {}"),
        ("{} muss eine Zahl > 0 sein, nicht {}", "{} must be a number > 0, not {}"),
        ("Element {} der Punkteliste ist keine Zahl", "element {} of the point list is not a number"),
        ("die Punkteliste braucht eine gerade Zahl von Werten (x, y, ...), nicht {}", "the point list needs an even number of values (x, y, ...), not {}"),
        ("ein Vieleck braucht mindestens 3 Punkte, nicht {}", "a polygon needs at least 3 points, not {}"),
        ("das Vieleck hat keine Flaeche", "the polygon has no area"),
        ("Anfang und Ende der Strecke sind derselbe Punkt", "start and end of the line are the same point"),
        ("Kachel {} ist weder INTEGER noch BOOLEAN", "tile {} is neither INTEGER nor BOOLEAN"),
        ("{} Kacheln ergeben keine ganzen Zeilen zu {} Spalten", "{} tiles do not make whole rows of {} columns"),
        ("keine Wand {} in diesem GLOW", "no wall {} in this GLOW"),
        ("keine Lampe {} in diesem GLOW", "no lamp {} in this GLOW"),
        ("columns und rows muessen >= 1 sein und zusammen hoechstens {} Felder ergeben, nicht {} und {}",
         "columns and rows must be >= 1 and make at most {} cells together, not {} and {}"),
    ]);
