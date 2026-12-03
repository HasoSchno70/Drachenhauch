//! Kachelsynthese fuer Drachenhauch (Wave Function Collapse) -- ein
//! eigenes Modul (docs/eigene-module.md): Karten aus Kacheln, die zu ihren
//! Nachbarn passen, nach Kanten oder gelernt aus einem Beispiel. Das
//! Verfahren steht in `synth.rs` (ohne Laufzeit pruefbar), hier nur die
//! Anbindung.
//!
//! ```basic
//! IMPORT "wfc"
//! DIM w AS WFC = WFC_NEW(24, 16, seed: 7)
//! WFC_TILE(w, "gras", "g", "g", "g", "g", weight: 4)
//! WFC_TILE(w, "gerade", "s", "g", "s", "g", rotations: 2)
//! WFC_TILE(w, "kurve", "s", "s", "g", "g", rotations: 4)
//! IF WFC_RUN(w) THEN PRINT WFC_GET(w)
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-wfc.md.

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod synth;
use synth::{Beispiel, Modell, Synth, MAX_PAARE};

const WFC: u32 = 0;
const MAX_SEITE: i64 = 4096;
const MAX_FELDER: i64 = 1_000_000;
const MAX_KACHELN: usize = 4096;

// ---------------------------------------------------------------- Helfer

fn zahl_oder(r: &Ruf, i: usize, vorgabe: f64) -> Result<f64, Fehler> {
    if i >= r.anzahl() { Ok(vorgabe) } else { r.zahl(i) }
}

fn schalter_oder(r: &Ruf, i: usize, vorgabe: bool) -> Result<bool, Fehler> {
    if i >= r.anzahl() { Ok(vorgabe) } else { r.schalter(i) }
}

fn ganze(r: &Ruf, i: usize, was: &str) -> Result<Vec<i64>, Fehler> {
    let werte = r.feld(i)?;
    let mut aus = Vec::with_capacity(werte.len());
    for (k, w) in werte.iter().enumerate() {
        aus.push(match w {
            Wert::Ganz(n) => *n,
            Wert::Zahl(x) if x.is_finite() && x.fract() == 0.0 => *x as i64,
            _ => return Err(r.fehler(&format!("Element {} von {} ist keine ganze Zahl", k, was))),
        });
    }
    Ok(aus)
}

fn gib_ganze(r: &Ruf, w: &[i64]) -> Result<(), Fehler> {
    r.gib_feld(typ::INTEGER, &w.iter().map(|v| Wert::Ganz(*v)).collect::<Vec<_>>())
}

/// Vor dem Rechnen: gibt es Regeln, und passt der Lauf in den Speicher?
fn bereit(r: &Ruf, s: &Synth) -> Result<(), Fehler> {
    if matches!(s.modell, Modell::Keins) {
        return Err(r.fehler("es gibt noch keine Regeln -- erst WFC_TILE oder WFC_SAMPLE"));
    }
    let (wb, wh) = s.wellengroesse();
    if wb * wh * s.anzahl() > MAX_PAARE {
        return Err(r.fehler(&format!("{} Felder mal {} Kacheln sind mehr als 4000000", wb * wh, s.anzahl())));
    }
    Ok(())
}

/// Ein Wert fuer eine Vorgabe: eine Kachel bzw. ein Wert des Beispiels.
fn vorgabe_pruefen(r: &Ruf, s: &Synth, v: i64) -> Result<(), Fehler> {
    if v < 0 { return Ok(()); }
    match &s.modell {
        Modell::Keins => Err(r.fehler("es gibt noch keine Regeln -- erst WFC_TILE oder WFC_SAMPLE")),
        Modell::Kacheln => if (v as usize) < s.kacheln.len() { Ok(()) } else {
            Err(r.fehler(&format!("Kachel {} gibt es nicht (0 bis {})", v, s.kacheln.len() - 1)))
        },
        Modell::Beispiel(b) => if b.muster.iter().any(|p| p.contains(&v)) { Ok(()) } else {
            Err(r.fehler(&format!("der Wert {} kommt im Beispiel nicht vor", v)))
        },
    }
}

fn kachel_nr(r: &Ruf, s: &Synth, i: usize) -> Result<usize, Fehler> {
    let k = r.ganz(i)?;
    if !matches!(s.modell, Modell::Kacheln) {
        return Err(r.fehler("das gibt es nur fuer Kacheln mit Kanten (WFC_TILE)"));
    }
    if k < 0 || k as usize >= s.kacheln.len() {
        return Err(r.fehler(&format!("Kachel {} gibt es nicht (0 bis {})", k, s.kacheln.len() - 1)));
    }
    Ok(k as usize)
}

// --------------------------------------------------------------- Befehle

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let (w, h) = (r.ganz(0)?, r.ganz(1)?);
    let keim = r.ganz_oder(2, 0)?;
    let ring = schalter_oder(r, 3, false)?;
    if !(1..=MAX_SEITE).contains(&w) || !(1..=MAX_SEITE).contains(&h) {
        return Err(r.fehler(&format!("width und height muessen zwischen 1 und 4096 liegen, nicht {}x{}", w, h)));
    }
    if w * h > MAX_FELDER {
        return Err(r.fehler(&format!("{}x{} sind mehr als 1000000 Felder", w, h)));
    }
    r.gib_handle(WFC, Box::new(Synth::neu(w as usize, h as usize, keim as u64, ring)));
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, WFC)?;
    Ok(())
}

fn width(r: &mut Ruf) -> Result<(), Fehler> {
    let s: &mut Synth = r.handle(0, WFC)?;
    r.gib_ganz(s.breite as i64);
    Ok(())
}

fn height(r: &mut Ruf) -> Result<(), Fehler> {
    let s: &mut Synth = r.handle(0, WFC)?;
    r.gib_ganz(s.hoehe as i64);
    Ok(())
}

fn set_seed(r: &mut Ruf) -> Result<(), Fehler> {
    let k = r.ganz(1)?;
    let s: &mut Synth = r.handle(0, WFC)?;
    s.keim_setzen(k as u64);
    Ok(())
}

fn tile(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let kanten = [r.text(2)?.to_string(), r.text(3)?.to_string(), r.text(4)?.to_string(), r.text(5)?.to_string()];
    let gewicht = zahl_oder(r, 6, 1.0)?;
    let drehungen = r.ganz_oder(7, 1)?;
    if !(gewicht > 0.0 && gewicht.is_finite()) {
        return Err(r.fehler(&format!("weight muss groesser als 0 sein, nicht {}", gewicht)));
    }
    if ![1, 2, 4].contains(&drehungen) {
        return Err(r.fehler(&format!("rotations muss 1, 2 oder 4 sein, nicht {}", drehungen)));
    }
    let s: &mut Synth = r.handle(0, WFC)?;
    if matches!(s.modell, Modell::Beispiel(_)) {
        return Err(r.fehler("diese Karte lernt schon aus einem Beispiel -- Kacheln und Beispiel nicht mischen"));
    }
    if s.kacheln.len() + drehungen as usize > MAX_KACHELN {
        return Err(r.fehler("mehr als 4096 Kacheln"));
    }
    let erste = s.kachel(name, kanten, gewicht, drehungen as usize);
    r.gib_ganz(erste as i64);
    Ok(())
}

fn richtung(r: &Ruf, t: &str) -> Result<usize, Fehler> {
    match t.trim().to_ascii_lowercase().as_str() {
        "right" => Ok(0),
        "down" => Ok(1),
        "left" => Ok(2),
        "up" => Ok(3),
        _ => Err(r.fehler(&format!("unbekannte Richtung '{}' -- erwartet right, down, left oder up", t))),
    }
}

fn allow(r: &mut Ruf) -> Result<(), Fehler> {
    let d = richtung(r, r.text(3)?)?;
    let s: &mut Synth = r.handle(0, WFC)?;
    let a = kachel_nr(r, s, 1)?;
    let b = kachel_nr(r, s, 2)?;
    s.erlaubt.push((a, b, d));
    s.vergessen();
    Ok(())
}

fn border(r: &mut Ruf) -> Result<(), Fehler> {
    let kante = r.text(1)?;
    let s: &mut Synth = r.handle(0, WFC)?;
    if s.ring {
        return Err(r.fehler("eine Karte mit periodic hat keinen Rand"));
    }
    if matches!(s.modell, Modell::Beispiel(_)) {
        return Err(r.fehler("das gibt es nur fuer Kacheln mit Kanten (WFC_TILE)"));
    }
    s.rand = if kante.is_empty() { None } else { Some(kante.to_string()) };
    s.vergessen();
    Ok(())
}

fn tile_count(r: &mut Ruf) -> Result<(), Fehler> {
    let s: &mut Synth = r.handle(0, WFC)?;
    r.gib_ganz(s.anzahl() as i64);
    Ok(())
}

fn tile_name(r: &mut Ruf) -> Result<(), Fehler> {
    let s: &mut Synth = r.handle(0, WFC)?;
    let k = kachel_nr(r, s, 1)?;
    r.gib_text(&s.kacheln[k].name);
    Ok(())
}

fn tile_rotation(r: &mut Ruf) -> Result<(), Fehler> {
    let s: &mut Synth = r.handle(0, WFC)?;
    let k = kachel_nr(r, s, 1)?;
    r.gib_ganz(s.kacheln[k].drehung as i64);
    Ok(())
}

fn sample(r: &mut Ruf) -> Result<(), Fehler> {
    let werte = ganze(r, 1, "values")?;
    let (b, h) = (r.ganz(2)?, r.ganz(3)?);
    let n = r.ganz_oder(4, 3)?;
    let sym = r.ganz_oder(5, 8)?;
    let ring = schalter_oder(r, 6, true)?;
    if !(2..=5).contains(&n) {
        return Err(r.fehler(&format!("n muss zwischen 2 und 5 liegen, nicht {}", n)));
    }
    if ![1, 2, 4, 8].contains(&sym) {
        return Err(r.fehler(&format!("symmetry muss 1, 2, 4 oder 8 sein, nicht {}", sym)));
    }
    if b < n || h < n || b > MAX_SEITE || h > MAX_SEITE {
        return Err(r.fehler(&format!("das Beispiel {}x{} ist kleiner als n = {} (oder groesser als 4096)", b, h, n)));
    }
    if werte.len() as i64 != b * h {
        return Err(r.fehler(&format!("{} Werte fuer ein Beispiel {}x{}", werte.len(), b, h)));
    }
    if let Some(v) = werte.iter().find(|&&v| v < 0) {
        return Err(r.fehler(&format!("das Beispiel enthaelt {} -- Werte ab 0", v)));
    }
    let s: &mut Synth = r.handle(0, WFC)?;
    if matches!(s.modell, Modell::Kacheln) {
        return Err(r.fehler("diese Karte hat schon Kacheln -- Kacheln und Beispiel nicht mischen"));
    }
    if !s.ring && ((s.breite as i64) < n || (s.hoehe as i64) < n) {
        return Err(r.fehler(&format!("die Karte {}x{} ist kleiner als n = {}", s.breite, s.hoehe, n)));
    }
    let bsp = Beispiel::lernen(&werte, b as usize, h as usize, n as usize, sym as usize, ring);
    if bsp.muster.len() > MAX_KACHELN {
        return Err(r.fehler(&format!("{} Ausschnitte sind mehr als 4096", bsp.muster.len())));
    }
    let zahl = bsp.muster.len();
    s.modell = Modell::Beispiel(bsp);
    s.vergessen();
    r.gib_ganz(zahl as i64);
    Ok(())
}

fn set(r: &mut Ruf) -> Result<(), Fehler> {
    let (x, y, v) = (r.ganz(1)?, r.ganz(2)?, r.ganz(3)?);
    let s: &mut Synth = r.handle(0, WFC)?;
    if x < 0 || y < 0 || x >= s.breite as i64 || y >= s.hoehe as i64 {
        return Err(r.fehler(&format!("das Feld {},{} liegt ausserhalb der Karte {}x{}", x, y, s.breite, s.hoehe)));
    }
    vorgabe_pruefen(r, s, v)?;
    let b = s.breite;
    s.vorgaben[x as usize + y as usize * b] = v.max(-1);
    s.vergessen();
    Ok(())
}

fn set_all(r: &mut Ruf) -> Result<(), Fehler> {
    let werte = ganze(r, 1, "values")?;
    let s: &mut Synth = r.handle(0, WFC)?;
    if werte.len() != s.breite * s.hoehe {
        return Err(r.fehler(&format!("{} Werte fuer {} Felder", werte.len(), s.breite * s.hoehe)));
    }
    for &v in &werte { vorgabe_pruefen(r, s, v)?; }
    s.vorgaben = werte.into_iter().map(|v| v.max(-1)).collect();
    s.vergessen();
    Ok(())
}

fn reset(r: &mut Ruf) -> Result<(), Fehler> {
    let s: &mut Synth = r.handle(0, WFC)?;
    bereit(r, s)?;
    s.neu_beginnen();
    Ok(())
}

fn run(r: &mut Ruf) -> Result<(), Fehler> {
    let versuche = r.ganz_oder(1, 10)?;
    if !(1..=1000).contains(&versuche) {
        return Err(r.fehler(&format!("tries muss zwischen 1 und 1000 liegen, nicht {}", versuche)));
    }
    let s: &mut Synth = r.handle(0, WFC)?;
    bereit(r, s)?;
    let ok = s.rechnen(versuche as usize);
    r.gib_bool(ok);
    Ok(())
}

fn step(r: &mut Ruf) -> Result<(), Fehler> {
    let zahl = r.ganz_oder(1, 1)?;
    if zahl < 1 {
        return Err(r.fehler(&format!("count muss mindestens 1 sein, nicht {}", zahl)));
    }
    let s: &mut Synth = r.handle(0, WFC)?;
    bereit(r, s)?;
    r.gib_ganz(s.schritte(zahl as usize) as i64);
    Ok(())
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let s: &mut Synth = r.handle(0, WFC)?;
    bereit(r, s)?;
    let aus = s.ergebnis();
    gib_ganze(r, &aus)
}

fn options(r: &mut Ruf) -> Result<(), Fehler> {
    let s: &mut Synth = r.handle(0, WFC)?;
    bereit(r, s)?;
    let aus = s.moeglichkeiten();
    gib_ganze(r, &aus)
}

modul!("wfc",
    befehle: [
        befehl!("WFC_NEW", "WFC_NEW(width: INTEGER, height: INTEGER, seed: INTEGER = 0, periodic: BOOLEAN = FALSE) AS WFC", neu),
        befehl!("WFC_FREE", "WFC_FREE(wfc: WFC)", free),
        befehl!("WFC_WIDTH", "WFC_WIDTH(wfc: WFC) AS INTEGER", width),
        befehl!("WFC_HEIGHT", "WFC_HEIGHT(wfc: WFC) AS INTEGER", height),
        befehl!("WFC_SET_SEED", "WFC_SET_SEED(wfc: WFC, seed: INTEGER)", set_seed),
        befehl!("WFC_TILE", "WFC_TILE(wfc: WFC, name: STRING, up: STRING, right: STRING, down: STRING, left: STRING, weight: FLOAT = 1.0, rotations: INTEGER = 1) AS INTEGER", tile),
        befehl!("WFC_ALLOW", "WFC_ALLOW(wfc: WFC, a: INTEGER, b: INTEGER, direction: STRING)", allow),
        befehl!("WFC_BORDER", "WFC_BORDER(wfc: WFC, edge: STRING)", border),
        befehl!("WFC_TILE_COUNT", "WFC_TILE_COUNT(wfc: WFC) AS INTEGER", tile_count),
        befehl!("WFC_TILE_NAME$", "WFC_TILE_NAME$(wfc: WFC, tile: INTEGER) AS STRING", tile_name),
        befehl!("WFC_TILE_ROTATION", "WFC_TILE_ROTATION(wfc: WFC, tile: INTEGER) AS INTEGER", tile_rotation),
        befehl!("WFC_SAMPLE", "WFC_SAMPLE(wfc: WFC, values: ARRAY, width: INTEGER, height: INTEGER, n: INTEGER = 3, symmetry: INTEGER = 8, periodic_input: BOOLEAN = TRUE) AS INTEGER", sample),
        befehl!("WFC_SET", "WFC_SET(wfc: WFC, col: INTEGER, row: INTEGER, value: INTEGER)", set),
        befehl!("WFC_SET_ALL", "WFC_SET_ALL(wfc: WFC, values: ARRAY)", set_all),
        befehl!("WFC_RESET", "WFC_RESET(wfc: WFC)", reset),
        befehl!("WFC_RUN", "WFC_RUN(wfc: WFC, tries: INTEGER = 10) AS BOOLEAN", run),
        befehl!("WFC_STEP", "WFC_STEP(wfc: WFC, count: INTEGER = 1) AS INTEGER", step),
        befehl!("WFC_GET", "WFC_GET(wfc: WFC) AS ARRAY OF INTEGER", get),
        befehl!("WFC_OPTIONS", "WFC_OPTIONS(wfc: WFC) AS ARRAY OF INTEGER", options),
    ],
    arten: [art!("WFC", "WFC_FREE", Synth)],
    abi: 2);

doku!(
    befehle: [
        ("WFC_NEW", "eine Karte width x height mit Keim seed; periodic = TRUE: die Raender passen aneinander",
                    "a map width x height with seed; periodic = TRUE: the edges fit each other"),
        ("WFC_FREE", "gibt die Karte frei", "frees the map"),
        ("WFC_WIDTH", "Spalten der Karte", "columns of the map"),
        ("WFC_HEIGHT", "Reihen der Karte", "rows of the map"),
        ("WFC_SET_SEED", "neuer Keim, faengt von vorn an", "new seed, starts over"),
        ("WFC_TILE", "eine Kachel mit Kanten oben, rechts, unten, links (Text), weight, rotations 1, 2 oder 4; liefert die erste Nummer",
                     "a tile with edges up, right, down, left (text), weight, rotations 1, 2 or 4; returns the first number"),
        ("WFC_ALLOW", "erlaubt Kachel b in Richtung direction (right, down, left, up) neben Kachel a",
                      "allows tile b in direction (right, down, left, up) next to tile a"),
        ("WFC_BORDER", "die Kante, die am Kartenrand liegen muss", "the edge that must lie at the map border"),
        ("WFC_TILE_COUNT", "Zahl der Kacheln (mit Drehungen) bzw. der gelernten Ausschnitte", "number of tiles (with rotations) or learned patterns"),
        ("WFC_TILE_NAME$", "der Name einer Kachel", "the name of a tile"),
        ("WFC_TILE_ROTATION", "Viertelumdrehungen der Kachel im Uhrzeigersinn, 0..3", "quarter turns of the tile clockwise, 0..3"),
        ("WFC_SAMPLE", "lernt n x n-Ausschnitte aus einem Beispiel (Indexfolge) samt symmetry Lagen; liefert ihre Zahl",
                       "learns n x n patterns from a sample (index order) with symmetry variants; returns their number"),
        ("WFC_SET", "gibt ein Feld vor (Kachel bzw. Wert des Beispiels, -1 = frei)", "fixes a cell (tile or sample value, -1 = free)"),
        ("WFC_SET_ALL", "gibt alle Felder vor, -1 = frei", "fixes all cells, -1 = free"),
        ("WFC_RESET", "faengt von vorn an (mit den Vorgaben)", "starts over (with the fixed cells)"),
        ("WFC_RUN", "rechnet bis zum Ende, nach einem Widerspruch neu (tries Mal); TRUE = gelungen",
                    "computes to the end, after a contradiction again (tries times); TRUE = success"),
        ("WFC_STEP", "count Schritte; 0 laeuft noch, 1 fertig, -1 Widerspruch", "count steps; 0 still running, 1 done, -1 contradiction"),
        ("WFC_GET", "das Ergebnis in Indexfolge (row * width + col), -1 = noch offen", "the result in index order (row * width + col), -1 = still open"),
        ("WFC_OPTIONS", "je Feld, wie viele Kacheln noch moeglich sind", "per cell, how many tiles are still possible"),
    ],
    meldungen: [
        ("es gibt noch keine Regeln -- erst WFC_TILE oder WFC_SAMPLE", "there are no rules yet -- first WFC_TILE or WFC_SAMPLE"),
        ("{} Felder mal {} Kacheln sind mehr als 4000000", "{} cells times {} tiles are more than 4000000"),
        ("Kachel {} gibt es nicht (0 bis {})", "there is no tile {} (0 to {})"),
        ("der Wert {} kommt im Beispiel nicht vor", "the value {} does not occur in the sample"),
        ("das gibt es nur fuer Kacheln mit Kanten (WFC_TILE)", "this exists only for tiles with edges (WFC_TILE)"),
        ("width und height muessen zwischen 1 und 4096 liegen, nicht {}x{}", "width and height must be between 1 and 4096, not {}x{}"),
        ("{}x{} sind mehr als 1000000 Felder", "{}x{} are more than 1000000 cells"),
        ("weight muss groesser als 0 sein, nicht {}", "weight must be greater than 0, not {}"),
        ("rotations muss 1, 2 oder 4 sein, nicht {}", "rotations must be 1, 2 or 4, not {}"),
        ("diese Karte lernt schon aus einem Beispiel -- Kacheln und Beispiel nicht mischen", "this map already learns from a sample -- do not mix tiles and sample"),
        ("mehr als 4096 Kacheln", "more than 4096 tiles"),
        ("unbekannte Richtung '{}' -- erwartet right, down, left oder up", "unknown direction '{}' -- expected right, down, left or up"),
        ("eine Karte mit periodic hat keinen Rand", "a map with periodic has no border"),
        ("n muss zwischen 2 und 5 liegen, nicht {}", "n must be between 2 and 5, not {}"),
        ("symmetry muss 1, 2, 4 oder 8 sein, nicht {}", "symmetry must be 1, 2, 4 or 8, not {}"),
        ("das Beispiel {}x{} ist kleiner als n = {} (oder groesser als 4096)", "the sample {}x{} is smaller than n = {} (or larger than 4096)"),
        ("{} Werte fuer ein Beispiel {}x{}", "{} values for a sample {}x{}"),
        ("das Beispiel enthaelt {} -- Werte ab 0", "the sample contains {} -- values from 0"),
        ("diese Karte hat schon Kacheln -- Kacheln und Beispiel nicht mischen", "this map already has tiles -- do not mix tiles and sample"),
        ("die Karte {}x{} ist kleiner als n = {}", "the map {}x{} is smaller than n = {}"),
        ("{} Ausschnitte sind mehr als 4096", "{} patterns are more than 4096"),
        ("das Feld {},{} liegt ausserhalb der Karte {}x{}", "the cell {},{} lies outside the map {}x{}"),
        ("{} Werte fuer {} Felder", "{} values for {} cells"),
        ("tries muss zwischen 1 und 1000 liegen, nicht {}", "tries must be between 1 and 1000, not {}"),
        ("count muss mindestens 1 sein, nicht {}", "count must be at least 1, not {}"),
        ("Element {} von {} ist keine ganze Zahl", "element {} of {} is not a whole number"),
    ]);
