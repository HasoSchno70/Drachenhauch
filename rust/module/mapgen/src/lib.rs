//! Kartenerzeugung fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md): Ebenen aus Rauschen, Inseln, Hoehlen,
//! Provinzen, Fluesse, Orte. Die Rechnungen stehen in `karte.rs` (ohne
//! Laufzeit pruefbar), hier nur die Anbindung.
//!
//! ```basic
//! IMPORT "mapgen"
//! DIM m AS MAPGEN = MAPGEN_NEW(64, 40, seed: 7)
//! MAPGEN_NOISE(m, "hoehe", scale: 12)
//! MAPGEN_FALLOFF(m, "hoehe")
//! DIM gelaende AS ARRAY OF INTEGER = MAPGEN_CLASSIFY(m, "hoehe", [0.35, 0.6, 0.8])
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-mapgen.md.

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod karte;
use karte::{ebenenname, Karte, Lage, Rauschart};

const MAPGEN: u32 = 0;
const MAX_SEITE: i64 = 4096;
const MAX_FELDER: i64 = 4_000_000;

// ---------------------------------------------------------------- Helfer

fn zahl_oder(r: &Ruf, i: usize, vorgabe: f64) -> Result<f64, Fehler> {
    if i >= r.anzahl() { Ok(vorgabe) } else { r.zahl(i) }
}

fn text_oder<'a>(r: &Ruf<'a>, i: usize, vorgabe: &'a str) -> Result<&'a str, Fehler> {
    if i >= r.anzahl() { Ok(vorgabe) } else { r.text(i) }
}

/// Der Name einer Ebene, die es geben muss.
fn ebene_da(r: &Ruf, k: &Karte, name: &str) -> Result<(), Fehler> {
    if k.ebene(name).is_some() { Ok(()) } else {
        Err(r.fehler(&format!("die Ebene '{}' gibt es nicht", ebenenname(name))))
    }
}

/// Eine Maske: leerer Name = keine.
fn maske<'a>(r: &Ruf, k: &Karte, name: &'a str) -> Result<Option<&'a str>, Fehler> {
    if name.trim().is_empty() { return Ok(None); }
    ebene_da(r, k, name)?;
    Ok(Some(name))
}

fn zahlen(r: &Ruf, i: usize, was: &str) -> Result<Vec<f64>, Fehler> {
    let werte = r.feld(i)?;
    let mut aus = Vec::with_capacity(werte.len());
    for (k, w) in werte.iter().enumerate() {
        aus.push(match w {
            Wert::Ganz(n) => *n as f64,
            Wert::Zahl(x) if x.is_finite() => *x,
            _ => return Err(r.fehler(&format!("Element {} von {} ist keine Zahl", k, was))),
        });
    }
    Ok(aus)
}

fn gib_zahlen(r: &Ruf, w: &[f64]) -> Result<(), Fehler> {
    r.gib_feld(typ::FLOAT, &w.iter().map(|v| Wert::Zahl(*v)).collect::<Vec<_>>())
}

fn gib_ganze(r: &Ruf, w: &[i64]) -> Result<(), Fehler> {
    r.gib_feld(typ::INTEGER, &w.iter().map(|v| Wert::Ganz(*v)).collect::<Vec<_>>())
}

fn positiv(r: &Ruf, name: &str, x: f64) -> Result<f64, Fehler> {
    if x > 0.0 && x.is_finite() { Ok(x) } else {
        Err(r.fehler(&format!("{} muss groesser als 0 sein, nicht {}", name, x)))
    }
}

// --------------------------------------------------------------- Befehle

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let (w, h) = (r.ganz(0)?, r.ganz(1)?);
    let keim = r.ganz_oder(2, 0)?;
    let lage_t = text_oder(r, 3, "square")?;
    let versatz = text_oder(r, 4, "odd")?;
    if !(1..=MAX_SEITE).contains(&w) || !(1..=MAX_SEITE).contains(&h) {
        return Err(r.fehler(&format!("width und height muessen zwischen 1 und 4096 liegen, nicht {}x{}", w, h)));
    }
    if w * h > MAX_FELDER {
        return Err(r.fehler(&format!("{}x{} sind mehr als 4000000 Felder", w, h)));
    }
    let lage = Lage::aus_text(lage_t).ok_or_else(|| r.fehler(&format!(
        "unbekannte Lage '{}' -- erwartet square, square8, hex oder hex-flat", lage_t)))?;
    let ungerade = match versatz.trim().to_ascii_lowercase().as_str() {
        "odd" => true,
        "even" => false,
        andere => return Err(r.fehler(&format!("Versatz '{}' -- erwartet odd oder even", andere))),
    };
    r.gib_handle(MAPGEN, Box::new(Karte::neu(w as usize, h as usize, keim as u64, lage, ungerade)));
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, MAPGEN)?;
    Ok(())
}

fn width(r: &mut Ruf) -> Result<(), Fehler> {
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    r.gib_ganz(k.breite as i64);
    Ok(())
}

fn height(r: &mut Ruf) -> Result<(), Fehler> {
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    r.gib_ganz(k.hoehe as i64);
    Ok(())
}

fn set_seed(r: &mut Ruf) -> Result<(), Fehler> {
    let s = r.ganz(1)?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    k.keim = s as u64;
    Ok(())
}

fn noise(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let mass = positiv(r, "scale", zahl_oder(r, 2, 16.0)?)?;
    let oktaven = r.ganz_oder(3, 4)?;
    if !(1..=12).contains(&oktaven) {
        return Err(r.fehler(&format!("octaves muss zwischen 1 und 12 liegen, nicht {}", oktaven)));
    }
    let art_t = text_oder(r, 4, "fbm")?;
    let art = Rauschart::aus_text(art_t).ok_or_else(|| r.fehler(&format!(
        "unbekannte Art '{}' -- erwartet fbm, ridged oder billow", art_t)))?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    k.rauschen(name, mass, oktaven as u32, art);
    Ok(())
}

fn random(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    k.weiss(name);
    Ok(())
}

fn fill(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let v = r.zahl(2)?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    let n = k.n();
    k.setzen(name, vec![v; n]);
    Ok(())
}

fn apply(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let op = r.text(2)?.trim().to_ascii_lowercase();
    let x = zahl_oder(r, 3, 0.0)?;
    let f: fn(f64, f64) -> f64 = match op.as_str() {
        "add" => |v, x| v + x,
        "mul" => |v, x| v * x,
        "min" => |v, x| v.min(x),
        "max" => |v, x| v.max(x),
        "invert" => |v, _| 1.0 - v,
        "step" => |v, x| if v >= x { 1.0 } else { 0.0 },
        "abs" => |v, _| v.abs(),
        _ => return Err(r.fehler(&format!("unbekannte Rechnung '{}' -- erwartet add, mul, min, max, invert, step oder abs", op))),
    };
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, name)?;
    for v in k.ebenen.get_mut(&ebenenname(name)).expect("eben geprueft").iter_mut() { *v = f(*v, x); }
    Ok(())
}

fn combine(r: &mut Ruf) -> Result<(), Fehler> {
    let ziel = r.text(1)?;
    let quelle = r.text(2)?;
    let op = text_oder(r, 3, "add")?.trim().to_ascii_lowercase();
    let w = zahl_oder(r, 4, 1.0)?;
    let f: fn(f64, f64, f64) -> f64 = match op.as_str() {
        "add" => |a, b, w| a + b * w,
        "sub" => |a, b, w| a - b * w,
        "mul" => |a, b, w| a * (1.0 - w + b * w),
        "min" => |a, b, _| a.min(b),
        "max" => |a, b, _| a.max(b),
        "lerp" => |a, b, w| a + (b - a) * w,
        _ => return Err(r.fehler(&format!("unbekannte Rechnung '{}' -- erwartet add, sub, mul, min, max oder lerp", op))),
    };
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, ziel)?;
    ebene_da(r, k, quelle)?;
    let q = k.ebene(quelle).expect("eben geprueft").clone();
    for (v, b) in k.ebenen.get_mut(&ebenenname(ziel)).expect("eben geprueft").iter_mut().zip(q) { *v = f(*v, b, w); }
    Ok(())
}

fn falloff(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let staerke = zahl_oder(r, 2, 1.0)?;
    let form = text_oder(r, 3, "radial")?.trim().to_ascii_lowercase();
    let rund = match form.as_str() {
        "radial" => true,
        "square" => false,
        _ => return Err(r.fehler(&format!("unbekannte Form '{}' -- erwartet radial oder square", form))),
    };
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, name)?;
    k.abfallen(name, staerke, rund);
    Ok(())
}

fn normalize(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, name)?;
    k.strecken(name);
    Ok(())
}

fn smooth(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let n = r.ganz_oder(2, 1)?;
    if !(0..=100).contains(&n) {
        return Err(r.fehler(&format!("passes muss zwischen 0 und 100 liegen, nicht {}", n)));
    }
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, name)?;
    k.glaetten(name, n as usize);
    Ok(())
}

fn quantile(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let a = r.zahl(2)?;
    if !(0.0..=1.0).contains(&a) {
        return Err(r.fehler(&format!("fraction muss zwischen 0 und 1 liegen, nicht {}", a)));
    }
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, name)?;
    r.gib_zahl(k.quantil(name, a));
    Ok(())
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, name)?;
    gib_zahlen(r, k.ebene(name).expect("eben geprueft"))
}

fn get_int(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, name)?;
    let w: Vec<i64> = k.ebene(name).expect("eben geprueft").iter().map(|v| v.round() as i64).collect();
    gib_ganze(r, &w)
}

fn set(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let werte = zahlen(r, 2, "values")?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    if werte.len() != k.n() {
        return Err(r.fehler(&format!("{} Werte fuer {} Felder", werte.len(), k.n())));
    }
    k.setzen(name, werte);
    Ok(())
}

fn classify(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let schwellen = zahlen(r, 2, "thresholds")?;
    if schwellen.windows(2).any(|p| p[1] < p[0]) {
        return Err(r.fehler("die Schwellen muessen aufsteigen"));
    }
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, name)?;
    gib_ganze(r, &k.einteilen(name, &schwellen))
}

fn caves(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let fuellung = zahl_oder(r, 2, 0.45)?;
    let runden = r.ganz_oder(3, 4)?;
    if !(0.0..=1.0).contains(&fuellung) {
        return Err(r.fehler(&format!("fill muss zwischen 0 und 1 liegen, nicht {}", fuellung)));
    }
    if !(0..=100).contains(&runden) {
        return Err(r.fehler(&format!("steps muss zwischen 0 und 100 liegen, nicht {}", runden)));
    }
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    k.hoehlen(name, fuellung, runden as usize);
    Ok(())
}

fn label(r: &mut Ruf) -> Result<(), Fehler> {
    let ziel = r.text(1)?;
    let quelle = r.text(2)?;
    let min = zahl_oder(r, 3, 0.5)?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, quelle)?;
    r.gib_ganz(k.gebiete(ziel, quelle, min) as i64);
    Ok(())
}

fn regions(r: &mut Ruf) -> Result<(), Fehler> {
    let ziel = r.text(1)?;
    let zahl = r.ganz(2)?;
    let m = text_oder(r, 3, "")?;
    let min = zahl_oder(r, 4, 0.5)?;
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    if zahl < 1 || zahl > k.n() as i64 {
        return Err(r.fehler(&format!("count muss zwischen 1 und {} liegen, nicht {}", k.n(), zahl)));
    }
    let m = maske(r, k, m)?;
    r.gib_ganz(k.provinzen(ziel, zahl as usize, m, min) as i64);
    Ok(())
}

fn rivers(r: &mut Ruf) -> Result<(), Fehler> {
    let ziel = r.text(1)?;
    let hoehe = r.text(2)?;
    let meer = zahl_oder(r, 3, 0.35)?;
    let mindestens = zahl_oder(r, 4, 30.0)?;
    if !(mindestens >= 1.0 && mindestens.is_finite()) {
        return Err(r.fehler(&format!("min_flow muss mindestens 1 sein, nicht {}", mindestens)));
    }
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    ebene_da(r, k, hoehe)?;
    k.fluesse(ziel, hoehe, meer, mindestens);
    Ok(())
}

fn points(r: &mut Ruf) -> Result<(), Fehler> {
    let zahl = r.ganz(1)?;
    let abstand = positiv(r, "distance", r.zahl(2)?)?;
    let m = text_oder(r, 3, "")?;
    let min = zahl_oder(r, 4, 0.5)?;
    if !(0..=1_000_000).contains(&zahl) {
        return Err(r.fehler(&format!("count muss zwischen 0 und 1000000 liegen, nicht {}", zahl)));
    }
    let k: &mut Karte = r.handle(0, MAPGEN)?;
    let m = maske(r, k, m)?;
    let o = k.orte(zahl as usize, abstand, m, min, 0);
    let paare: Vec<i64> = o.iter().flat_map(|i| [(i % k.breite) as i64, (i / k.breite) as i64]).collect();
    gib_ganze(r, &paare)
}

modul!("mapgen",
    befehle: [
        befehl!("MAPGEN_NEW", "MAPGEN_NEW(width: INTEGER, height: INTEGER, seed: INTEGER = 0, layout: STRING = \"square\", offset: STRING = \"odd\") AS MAPGEN", neu),
        befehl!("MAPGEN_FREE", "MAPGEN_FREE(map: MAPGEN)", free),
        befehl!("MAPGEN_WIDTH", "MAPGEN_WIDTH(map: MAPGEN) AS INTEGER", width),
        befehl!("MAPGEN_HEIGHT", "MAPGEN_HEIGHT(map: MAPGEN) AS INTEGER", height),
        befehl!("MAPGEN_SET_SEED", "MAPGEN_SET_SEED(map: MAPGEN, seed: INTEGER)", set_seed),
        befehl!("MAPGEN_NOISE", "MAPGEN_NOISE(map: MAPGEN, layer: STRING, scale: FLOAT = 16.0, octaves: INTEGER = 4, kind: STRING = \"fbm\")", noise),
        befehl!("MAPGEN_RANDOM", "MAPGEN_RANDOM(map: MAPGEN, layer: STRING)", random),
        befehl!("MAPGEN_FILL", "MAPGEN_FILL(map: MAPGEN, layer: STRING, value: FLOAT)", fill),
        befehl!("MAPGEN_APPLY", "MAPGEN_APPLY(map: MAPGEN, layer: STRING, op: STRING, value: FLOAT = 0.0)", apply),
        befehl!("MAPGEN_COMBINE", "MAPGEN_COMBINE(map: MAPGEN, target: STRING, source: STRING, op: STRING = \"add\", weight: FLOAT = 1.0)", combine),
        befehl!("MAPGEN_FALLOFF", "MAPGEN_FALLOFF(map: MAPGEN, layer: STRING, strength: FLOAT = 1.0, shape: STRING = \"radial\")", falloff),
        befehl!("MAPGEN_NORMALIZE", "MAPGEN_NORMALIZE(map: MAPGEN, layer: STRING)", normalize),
        befehl!("MAPGEN_SMOOTH", "MAPGEN_SMOOTH(map: MAPGEN, layer: STRING, passes: INTEGER = 1)", smooth),
        befehl!("MAPGEN_QUANTILE", "MAPGEN_QUANTILE(map: MAPGEN, layer: STRING, fraction: FLOAT) AS FLOAT", quantile),
        befehl!("MAPGEN_GET", "MAPGEN_GET(map: MAPGEN, layer: STRING) AS ARRAY OF FLOAT", get),
        befehl!("MAPGEN_GET_INT", "MAPGEN_GET_INT(map: MAPGEN, layer: STRING) AS ARRAY OF INTEGER", get_int),
        befehl!("MAPGEN_SET", "MAPGEN_SET(map: MAPGEN, layer: STRING, values: ARRAY)", set),
        befehl!("MAPGEN_CLASSIFY", "MAPGEN_CLASSIFY(map: MAPGEN, layer: STRING, thresholds: ARRAY) AS ARRAY OF INTEGER", classify),
        befehl!("MAPGEN_CAVES", "MAPGEN_CAVES(map: MAPGEN, layer: STRING, fill: FLOAT = 0.45, steps: INTEGER = 4)", caves),
        befehl!("MAPGEN_LABEL", "MAPGEN_LABEL(map: MAPGEN, target: STRING, source: STRING, min: FLOAT = 0.5) AS INTEGER", label),
        befehl!("MAPGEN_REGIONS", "MAPGEN_REGIONS(map: MAPGEN, target: STRING, count: INTEGER, mask: STRING = \"\", min: FLOAT = 0.5) AS INTEGER", regions),
        befehl!("MAPGEN_RIVERS", "MAPGEN_RIVERS(map: MAPGEN, target: STRING, height: STRING, sea: FLOAT = 0.35, min_flow: FLOAT = 30.0)", rivers),
        befehl!("MAPGEN_POINTS", "MAPGEN_POINTS(map: MAPGEN, count: INTEGER, distance: FLOAT, mask: STRING = \"\", min: FLOAT = 0.5) AS ARRAY OF INTEGER", points),
    ],
    arten: [art!("MAPGEN", "MAPGEN_FREE", Karte)],
    abi: 2);

doku!(
    befehle: [
        ("MAPGEN_NEW", "eine Karte width x height mit Keim seed; layout square, square8, hex oder hex-flat (wie grid), offset odd oder even",
                       "a map width x height with seed; layout square, square8, hex or hex-flat (as in grid), offset odd or even"),
        ("MAPGEN_FREE", "gibt die Karte frei", "frees the map"),
        ("MAPGEN_WIDTH", "Spalten der Karte", "columns of the map"),
        ("MAPGEN_HEIGHT", "Reihen der Karte", "rows of the map"),
        ("MAPGEN_SET_SEED", "neuer Keim fuer die folgenden Befehle", "new seed for the following commands"),
        ("MAPGEN_NOISE", "Rauschen in die Ebene: scale = Groesse der Formen in Feldern, octaves, kind fbm, ridged oder billow; Werte 0..1",
                         "noise into the layer: scale = size of the shapes in cells, octaves, kind fbm, ridged or billow; values 0..1"),
        ("MAPGEN_RANDOM", "weisses Rauschen 0..1 in die Ebene", "white noise 0..1 into the layer"),
        ("MAPGEN_FILL", "die Ebene mit einem Wert fuellen", "fills the layer with one value"),
        ("MAPGEN_APPLY", "je Feld rechnen: add, mul, min, max, invert, step, abs", "computes per cell: add, mul, min, max, invert, step, abs"),
        ("MAPGEN_COMBINE", "source in target einrechnen: add, sub, mul, min, max, lerp mit weight", "combines source into target: add, sub, mul, min, max, lerp with weight"),
        ("MAPGEN_FALLOFF", "zum Rand hin absenken: radial (Insel) oder square (Festland)", "lowers towards the edge: radial (island) or square (mainland)"),
        ("MAPGEN_NORMALIZE", "die Ebene auf 0..1 strecken", "stretches the layer to 0..1"),
        ("MAPGEN_SMOOTH", "mit den Nachbarn mitteln, passes mal", "averages with the neighbours, passes times"),
        ("MAPGEN_QUANTILE", "der Wert, unter dem fraction der Felder liegen", "the value below which fraction of the cells lie"),
        ("MAPGEN_GET", "die Ebene als ARRAY OF FLOAT in Indexfolge (row * width + col)", "the layer as ARRAY OF FLOAT in index order (row * width + col)"),
        ("MAPGEN_GET_INT", "die Ebene gerundet als ARRAY OF INTEGER", "the layer rounded as ARRAY OF INTEGER"),
        ("MAPGEN_SET", "eine Ebene aus einem Feld in Indexfolge", "a layer from an array in index order"),
        ("MAPGEN_CLASSIFY", "je Feld, wie viele Schwellen der Wert erreicht (Gelaende aus Hoehe)", "per cell, how many thresholds the value reaches (terrain from height)"),
        ("MAPGEN_CAVES", "Hoehlen per Zellautomat: 1 = Fels, 0 = frei, der Rand ist Fels", "caves by cellular automaton: 1 = rock, 0 = free, the edge is rock"),
        ("MAPGEN_LABEL", "zusammenhaengende Gebiete mit Wert >= min, groesstes = 0, sonst -1; liefert ihre Zahl", "connected areas with value >= min, largest = 0, else -1; returns their number"),
        ("MAPGEN_REGIONS", "count Provinzen (0..count-1) in der Maske, sonst -1; liefert ihre Zahl", "count regions (0..count-1) inside the mask, else -1; returns their number"),
        ("MAPGEN_RIVERS", "Fluesse: Einzugsgebiet je Landfeld, wo es >= min_flow ist, sonst 0", "rivers: catchment per land cell where it is >= min_flow, else 0"),
        ("MAPGEN_POINTS", "bis zu count Orte mit mindestens distance Abstand als Paare [col, row, ...]", "up to count places at least distance apart as pairs [col, row, ...]"),
    ],
    meldungen: [
        ("die Ebene '{}' gibt es nicht", "there is no layer '{}'"),
        ("width und height muessen zwischen 1 und 4096 liegen, nicht {}x{}", "width and height must be between 1 and 4096, not {}x{}"),
        ("{}x{} sind mehr als 4000000 Felder", "{}x{} are more than 4000000 cells"),
        ("unbekannte Lage '{}' -- erwartet square, square8, hex oder hex-flat", "unknown layout '{}' -- expected square, square8, hex or hex-flat"),
        ("Versatz '{}' -- erwartet odd oder even", "offset '{}' -- expected odd or even"),
        ("{} muss groesser als 0 sein, nicht {}", "{} must be greater than 0, not {}"),
        ("octaves muss zwischen 1 und 12 liegen, nicht {}", "octaves must be between 1 and 12, not {}"),
        ("unbekannte Art '{}' -- erwartet fbm, ridged oder billow", "unknown kind '{}' -- expected fbm, ridged or billow"),
        ("unbekannte Rechnung '{}' -- erwartet add, mul, min, max, invert, step oder abs", "unknown operation '{}' -- expected add, mul, min, max, invert, step or abs"),
        ("unbekannte Rechnung '{}' -- erwartet add, sub, mul, min, max oder lerp", "unknown operation '{}' -- expected add, sub, mul, min, max or lerp"),
        ("unbekannte Form '{}' -- erwartet radial oder square", "unknown shape '{}' -- expected radial or square"),
        ("passes muss zwischen 0 und 100 liegen, nicht {}", "passes must be between 0 and 100, not {}"),
        ("fraction muss zwischen 0 und 1 liegen, nicht {}", "fraction must be between 0 and 1, not {}"),
        ("Element {} von {} ist keine Zahl", "element {} of {} is not a number"),
        ("{} Werte fuer {} Felder", "{} values for {} cells"),
        ("die Schwellen muessen aufsteigen", "the thresholds must ascend"),
        ("fill muss zwischen 0 und 1 liegen, nicht {}", "fill must be between 0 and 1, not {}"),
        ("steps muss zwischen 0 und 100 liegen, nicht {}", "steps must be between 0 and 100, not {}"),
        ("count muss zwischen 1 und {} liegen, nicht {}", "count must be between 1 and {}, not {}"),
        ("min_flow muss mindestens 1 sein, nicht {}", "min_flow must be at least 1, not {}"),
        ("count muss zwischen 0 und 1000000 liegen, nicht {}", "count must be between 0 and 1000000, not {}"),
    ]);
