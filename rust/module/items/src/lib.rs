//! Gegenstaende fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md): Rucksack, Truhe, Ausruestung, Beute und
//! Rezepte aus einer kleinen Textdatei. Die Datei liest `sprache.rs`, die
//! Regeln rechnet `lager.rs` (beide ohne Laufzeit pruefbar), hier nur die
//! Anbindung.
//!
//! ```basic
//! IMPORT "items"
//! DIM w AS ITEMS = ITEMS_LOAD("dorf.items")
//! PRINT ITEMS_ADD(w, "rucksack", "apfel", 5); " passten hinein"
//! IF ITEMS_REASON$(w) = "weight" THEN PRINT "zu schwer!"
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-items.md.

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod lager;
mod sprache;

use lager::{Grund, Mengen, Welt, SORTEN};
use sprache::{hat_marke, ist_name, Gegenstand, MAX_LAST, W};

const ITEMS: u32 = 0;
const MAX_GROESSE: usize = 4 * 1024 * 1024;
const MAX_MENGE: i64 = 1_000_000_000;

// ---------------------------------------------------------------- Helfer

fn welt<'a>(r: &Ruf<'a>) -> Result<&'a mut Welt, Fehler> { r.handle(0, ITEMS) }

/// Ein Satz des Rechenkerns als Fehler des Befehls.
fn f<T>(r: &Ruf, e: Result<T, String>) -> Result<T, Fehler> { e.map_err(|m| r.fehler(&m)) }

/// Der Behaelter am Argument `i`.
fn beh(r: &Ruf, w: &Welt, i: usize) -> Result<usize, Fehler> { f(r, w.nr(r.text(i)?)) }
fn ding(r: &Ruf, w: &Welt, i: usize) -> Result<usize, Fehler> { f(r, w.ding(r.text(i)?)) }
fn platz(r: &Ruf, w: &Welt, b: usize, i: usize) -> Result<usize, Fehler> { f(r, w.platz(b, r.ganz(i)?)) }

fn text_oder(r: &Ruf, i: usize, vorgabe: &str) -> Result<String, Fehler> {
    if r.anzahl() > i { Ok(r.text(i)?.to_string()) } else { Ok(vorgabe.to_string()) }
}

/// Eine Anzahl ab 0; mit `alle` heisst -1 alles.
fn menge(r: &Ruf, i: usize, vorgabe: i64, alle: bool) -> Result<i64, Fehler> {
    let n = r.ganz_oder(i, vorgabe)?;
    if n > MAX_MENGE || n < if alle { -1 } else { 0 } {
        return Err(r.fehler(&if alle {
            format!("count ist 0 bis {} oder -1 fuer alle, nicht {}", MAX_MENGE, n)
        } else {
            format!("count ist 0 bis {}, nicht {}", MAX_MENGE, n)
        }));
    }
    Ok(n)
}

fn texte<S: AsRef<str>>(r: &Ruf, t: &[S]) -> Result<(), Fehler> {
    r.gib_feld(typ::STRING, &t.iter().map(|s| Wert::Text(s.as_ref().to_string())).collect::<Vec<_>>())
}

fn gib_mengen(r: &Ruf, w: &Welt, m: &Mengen) -> Result<(), Fehler> {
    let e: Vec<(String, Wert)> = m.iter().map(|&(i, n)| (w.k.dinge[i].name.clone(), Wert::Ganz(n))).collect();
    r.gib_map(typ::INTEGER, &e)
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

fn laden(r: &mut Ruf, quelle: &str, name: &str) -> Result<(), Fehler> {
    if quelle.len() > MAX_GROESSE { return Err(r.fehler(&format!("{} ist groesser als 4 MB", name))); }
    let w = f(r, sprache::lesen(quelle, name).and_then(Welt::neu))?;
    r.gib_handle(ITEMS, Box::new(w));
    Ok(())
}

// ----------------------------------------------------------- Gegenstaende

fn load(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?.to_string();
    let bytes = std::fs::read(&pfad).map_err(|e| r.fehler(&format!("kann {} nicht lesen: {}", pfad, e)))?;
    let quelle = String::from_utf8(bytes).map_err(|_| r.fehler(&format!("{} ist kein UTF-8", pfad)))?;
    laden(r, &quelle, &pfad)
}

fn new(r: &mut Ruf) -> Result<(), Fehler> {
    let quelle = r.text(0)?.to_string();
    let name = text_oder(r, 1, "items")?;
    laden(r, &quelle, &name)
}

fn free(r: &mut Ruf) -> Result<(), Fehler> { r.handle_frei(0, ITEMS)?; Ok(()) }

fn names(r: &mut Ruf) -> Result<(), Fehler> {
    let m = text_oder(r, 1, "")?;
    let w = welt(r)?;
    texte(r, &w.k.dinge.iter().filter(|g| m.is_empty() || g.hat_marke(&m)).map(|g| &g.name).collect::<Vec<_>>())
}

fn exists(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_bool(w.ding(r.text(1)?).is_ok());
    Ok(())
}

fn title(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_text(&w.k.dinge[ding(r, w, 1)?].titel);
    Ok(())
}

fn tags(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    texte(r, &w.k.dinge[ding(r, w, 1)?].marken)
}

fn has_tag(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_bool(w.k.dinge[ding(r, w, 1)?].hat_marke(r.text(2)?));
    Ok(())
}

fn needs(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    texte(r, &w.k.dinge[ding(r, w, 1)?].braucht.iter().map(|b| b.zeigen()).collect::<Vec<_>>())
}

/// Feste und freie Eigenschaften.
fn eigenschaft(g: &Gegenstand, name: &str) -> Option<W> {
    let n = name.to_lowercase();
    Some(match n.as_str() {
        "title" => W::Text(g.titel.clone()),
        "stack" => W::Ganz(g.stapel),
        "weight" => W::Zahl(g.gewicht as f64 / 1000.0),
        "value" => W::Ganz(g.wert),
        _ => return g.werte.iter().find(|(x, _)| x.to_lowercase() == n).map(|(_, w)| w.clone()),
    })
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let g = &w.k.dinge[ding(r, w, 1)?];
    let name = r.text(2)?;
    match eigenschaft(g, name) {
        Some(x) => gib_wert(r, &x),
        None if r.anzahl() > 3 => gib_wert(r, &wert_lesen(r, 3, "fallback")?),
        None => return Err(r.fehler(&format!("{} hat keine Eigenschaft {}", g.name, name))),
    }
    Ok(())
}

fn has(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let d = ding(r, w, 1)?;
    r.gib_bool(eigenschaft(&w.k.dinge[d], r.text(2)?).is_some());
    Ok(())
}

// -------------------------------------------------------------- Behaelter

fn bags(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    texte(r, &w.behaelter.iter().map(|b| &b.bau.name).collect::<Vec<_>>())
}

fn bag_new(r: &mut Ruf) -> Result<(), Fehler> {
    let wie = text_oder(r, 2, "")?;
    let w = welt(r)?;
    f(r, w.anlegen(r.text(1)?, &wie))
}

fn bag_remove(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    w.entfernen(b);
    Ok(())
}

fn bag_exists(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_bool(w.gibt(r.text(1)?));
    Ok(())
}

fn bag_title(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_text(&w.behaelter[beh(r, w, 1)?].bau.titel);
    Ok(())
}

fn bag_clear(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    w.leeren(b);
    Ok(())
}

fn bag_slot_count(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_ganz(w.behaelter[beh(r, w, 1)?].inhalt.len() as i64);
    Ok(())
}

fn bag_set_slot_count(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    f(r, w.plaetze_setzen(b, r.ganz(2)?))
}

fn bag_weight(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_zahl(w.behaelter[beh(r, w, 1)?].gewicht(&w.k) as f64 / 1000.0);
    Ok(())
}

fn bag_get_max_weight(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_zahl(w.behaelter[beh(r, w, 1)?].bau.max_gewicht as f64 / 1000.0);
    Ok(())
}

fn bag_set_max_weight(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let x = r.zahl(2)?;
    let g = (x * 1000.0).round();
    if !(g >= 0.0 && g <= MAX_LAST as f64) { return Err(r.fehler(&format!("weight ist 0 (ohne Grenze) oder mehr, nicht {}", x))); }
    w.gewicht_setzen(b, g as i64);
    Ok(())
}

fn bag_set(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let name = r.text(2)?;
    if !ist_name(name) { return Err(r.fehler(&format!("'{}' ist kein Name eines Werts", name))); }
    let x = wert_lesen(r, 3, "value")?;
    f(r, w.wert_setzen(b, name, x))
}

fn bag_get(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let bau = &w.behaelter[beh(r, w, 1)?].bau;
    let name = r.text(2)?;
    match bau.werte.get(&name.to_lowercase()) {
        Some((_, x)) => gib_wert(r, x),
        None if r.anzahl() > 3 => gib_wert(r, &wert_lesen(r, 3, "fallback")?),
        None => return Err(r.fehler(&format!("{} hat keinen Wert {}", bau.name, name))),
    }
    Ok(())
}

// ----------------------------------------------------------------- Plaetze

fn slot(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let bau = &w.behaelter[beh(r, w, 1)?].bau;
    let name = r.text(2)?;
    let i = bau.plaetze.iter().flatten().position(|p| !p.name.is_empty() && p.name.to_lowercase() == name.to_lowercase());
    match i {
        Some(i) => r.gib_ganz(i as i64),
        None => return Err(r.fehler(&format!("{} hat keinen Platz {}", bau.name, name))),
    }
    Ok(())
}

fn slot_name(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let i = platz(r, w, b, 2)?;
    r.gib_text(w.behaelter[b].platz(i).map_or("", |p| &p.name));
    Ok(())
}

fn slot_tags(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let i = platz(r, w, b, 2)?;
    texte(r, w.behaelter[b].platz(i).map_or(&[][..], |p| &p.marken))
}

fn slot_item(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let i = platz(r, w, b, 2)?;
    r.gib_text(w.behaelter[b].inhalt[i].map_or("", |s| &w.k.dinge[s.was].name));
    Ok(())
}

fn slot_amount(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let i = platz(r, w, b, 2)?;
    r.gib_ganz(w.behaelter[b].inhalt[i].map_or(0, |s| s.zahl));
    Ok(())
}

fn slot_accepts(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let i = platz(r, w, b, 2)?;
    let d = ding(r, w, 3)?;
    w.grund = f(r, w.behaelter[b].darf(&w.k, i, d))?;
    r.gib_bool(w.grund == Grund::Kein);
    Ok(())
}

// --------------------------------------------------------- hinein, heraus

fn count(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = &w.behaelter[beh(r, w, 1)?];
    r.gib_ganz(b.zahl(ding(r, w, 2)?));
    Ok(())
}

fn fits(r: &mut Ruf) -> Result<(), Fehler> {
    let n = menge(r, 3, 1, false)?;
    let w = welt(r)?;
    let (b, d) = (beh(r, w, 1)?, ding(r, w, 2)?);
    r.gib_bool(f(r, w.passt(b, d, n))?);
    Ok(())
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let n = menge(r, 3, 1, false)?;
    let w = welt(r)?;
    let (b, d) = (beh(r, w, 1)?, ding(r, w, 2)?);
    r.gib_ganz(f(r, w.hinein(b, d, n))?);
    Ok(())
}

/// Erst alles lesen, dann hineinlegen: ein falscher Name aendert nichts.
fn add_all(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let mut was: Mengen = Vec::new();
    for (name, x) in r.map(2)? {
        let d = f(r, w.ding(&name))?;
        match x {
            Wert::Ganz(n) if (0..=MAX_MENGE).contains(&n) => was.push((d, n)),
            _ => return Err(r.fehler(&format!("amounts nennt zu {} eine ganze Zahl von 0 bis {}", name, MAX_MENGE))),
        }
    }
    let mut rest: Mengen = Vec::new();
    let mut grund = Grund::Kein;
    for (d, n) in was {
        let gelegt = f(r, w.hinein(b, d, n))?;
        if gelegt < n { rest.push((d, n - gelegt)); }
        if grund == Grund::Kein { grund = w.grund; }
    }
    w.grund = grund;
    gib_mengen(r, w, &rest)
}

fn take(r: &mut Ruf) -> Result<(), Fehler> {
    let n = menge(r, 3, 1, false)?;
    let w = welt(r)?;
    let (b, d) = (beh(r, w, 1)?, ding(r, w, 2)?);
    r.gib_ganz(w.heraus(b, d, n));
    Ok(())
}

fn take_slot(r: &mut Ruf) -> Result<(), Fehler> {
    let n = menge(r, 3, -1, true)?;
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let i = platz(r, w, b, 2)?;
    r.gib_ganz(w.vom_platz(b, i, n));
    Ok(())
}

// ------------------------------------------------------------- verschieben

fn move_(r: &mut Ruf) -> Result<(), Fehler> {
    let n = menge(r, 5, -1, true)?;
    let w = welt(r)?;
    let a = beh(r, w, 1)?;
    let i = platz(r, w, a, 2)?;
    let b = beh(r, w, 3)?;
    let j = if r.ganz_oder(4, -1)? == -1 { None } else { Some(platz(r, w, b, 4)?) };
    r.gib_ganz(f(r, w.verschieben(a, i, b, j, n))?);
    Ok(())
}

fn move_all(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let (a, b) = (beh(r, w, 1)?, beh(r, w, 2)?);
    r.gib_ganz(f(r, w.alles_verschieben(a, b))?);
    Ok(())
}

fn split(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz_oder(3, -1)?;
    if n < -1 { return Err(r.fehler(&format!("count ist die Zahl der Stuecke oder -1 fuer die Haelfte, nicht {}", n))); }
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    let i = platz(r, w, b, 2)?;
    r.gib_ganz(f(r, w.teilen(b, i, n))?.map_or(-1, |j| j as i64));
    Ok(())
}

fn sort(r: &mut Ruf) -> Result<(), Fehler> {
    let nach = text_oder(r, 2, "file")?.to_ascii_lowercase();
    if !SORTEN.contains(&nach.as_str()) { return Err(r.fehler(&format!("by ist file, title, value, weight oder amount, nicht '{}'", nach))); }
    let w = welt(r)?;
    let b = beh(r, w, 1)?;
    f(r, w.sortieren(b, &nach))
}

fn equip(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let a = beh(r, w, 1)?;
    let i = platz(r, w, a, 2)?;
    let b = beh(r, w, 3)?;
    r.gib_ganz(f(r, w.anziehen(a, i, b))?.map_or(-1, |j| j as i64));
    Ok(())
}

fn reason(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(welt(r)?.grund.wort()); Ok(()) }

// ------------------------------------------------------------------- Beute

fn loots(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    texte(r, &w.k.tafeln.iter().map(|t| &t.name).collect::<Vec<_>>())
}

fn roll(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let t = f(r, w.tafel(r.text(1)?))?;
    let m = f(r, w.wuerfeln(t))?;
    gib_mengen(r, w, &m)
}

fn set_seed(r: &mut Ruf) -> Result<(), Fehler> { welt(r)?.zufall = r.ganz(1)? as u64; Ok(()) }

// ----------------------------------------------------------------- Rezepte

fn recipes(r: &mut Ruf) -> Result<(), Fehler> {
    let m = text_oder(r, 1, "")?;
    let w = welt(r)?;
    texte(r, &w.k.rezepte.iter().filter(|x| m.is_empty() || hat_marke(&x.marken, &m)).map(|x| &x.name).collect::<Vec<_>>())
}

fn rezept(r: &Ruf, w: &Welt, i: usize) -> Result<usize, Fehler> { f(r, w.rezept(r.text(i)?)) }

fn recipe_title(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    r.gib_text(&w.k.rezepte[rezept(r, w, 1)?].titel);
    Ok(())
}

fn recipe_needs(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    gib_mengen(r, w, &w.k.rezepte[rezept(r, w, 1)?].braucht)
}

fn recipe_keeps(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    gib_mengen(r, w, &w.k.rezepte[rezept(r, w, 1)?].behaelt)
}

fn recipe_makes(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    gib_mengen(r, w, &w.k.rezepte[rezept(r, w, 1)?].macht)
}

fn missing(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let m = w.fehlt(beh(r, w, 1)?, rezept(r, w, 2)?);
    gib_mengen(r, w, &m)
}

fn can_craft(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let (b, x) = (beh(r, w, 1)?, rezept(r, w, 2)?);
    r.gib_bool(f(r, w.herstellen(b, x, true))?);
    Ok(())
}

fn craft(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let (b, x) = (beh(r, w, 1)?, rezept(r, w, 2)?);
    r.gib_bool(f(r, w.herstellen(b, x, false))?);
    Ok(())
}

// ------------------------------------------------------------------- Stand

fn save(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(&welt(r)?.sichern()); Ok(()) }

fn restore(r: &mut Ruf) -> Result<(), Fehler> {
    let w = welt(r)?;
    let rest = f(r, w.laden(r.text(1)?))?;
    r.gib_map(typ::INTEGER, &rest.into_iter().map(|(n, z)| (n, Wert::Ganz(z))).collect::<Vec<_>>())
}

modul!("items",
    befehle: [
        befehl!("ITEMS_LOAD", "ITEMS_LOAD(path: STRING) AS ITEMS", load),
        befehl!("ITEMS_NEW", "ITEMS_NEW(source: STRING, name: STRING = \"items\") AS ITEMS", new),
        befehl!("ITEMS_FREE", "ITEMS_FREE(items: ITEMS)", free),
        befehl!("ITEMS_NAMES", "ITEMS_NAMES(items: ITEMS, tag: STRING = \"\") AS ARRAY OF STRING", names),
        befehl!("ITEMS_EXISTS", "ITEMS_EXISTS(items: ITEMS, item: STRING) AS BOOLEAN", exists),
        befehl!("ITEMS_TITLE$", "ITEMS_TITLE$(items: ITEMS, item: STRING) AS STRING", title),
        befehl!("ITEMS_TAGS", "ITEMS_TAGS(items: ITEMS, item: STRING) AS ARRAY OF STRING", tags),
        befehl!("ITEMS_HAS_TAG", "ITEMS_HAS_TAG(items: ITEMS, item: STRING, tag: STRING) AS BOOLEAN", has_tag),
        befehl!("ITEMS_NEEDS", "ITEMS_NEEDS(items: ITEMS, item: STRING) AS ARRAY OF STRING", needs),
        befehl!("ITEMS_GET", "ITEMS_GET(items: ITEMS, item: STRING, name: STRING [, fallback])", get),
        befehl!("ITEMS_HAS", "ITEMS_HAS(items: ITEMS, item: STRING, name: STRING) AS BOOLEAN", has),
        befehl!("ITEMS_BAGS", "ITEMS_BAGS(items: ITEMS) AS ARRAY OF STRING", bags),
        befehl!("ITEMS_BAG_NEW", "ITEMS_BAG_NEW(items: ITEMS, bag: STRING, like: STRING = \"\")", bag_new),
        befehl!("ITEMS_BAG_REMOVE", "ITEMS_BAG_REMOVE(items: ITEMS, bag: STRING)", bag_remove),
        befehl!("ITEMS_BAG_EXISTS", "ITEMS_BAG_EXISTS(items: ITEMS, bag: STRING) AS BOOLEAN", bag_exists),
        befehl!("ITEMS_BAG_TITLE$", "ITEMS_BAG_TITLE$(items: ITEMS, bag: STRING) AS STRING", bag_title),
        befehl!("ITEMS_BAG_CLEAR", "ITEMS_BAG_CLEAR(items: ITEMS, bag: STRING)", bag_clear),
        befehl!("ITEMS_BAG_SLOT_COUNT", "ITEMS_BAG_SLOT_COUNT(items: ITEMS, bag: STRING) AS INTEGER", bag_slot_count),
        befehl!("ITEMS_BAG_SET_SLOT_COUNT", "ITEMS_BAG_SET_SLOT_COUNT(items: ITEMS, bag: STRING, count: INTEGER)", bag_set_slot_count),
        befehl!("ITEMS_BAG_WEIGHT", "ITEMS_BAG_WEIGHT(items: ITEMS, bag: STRING) AS FLOAT", bag_weight),
        befehl!("ITEMS_BAG_GET_MAX_WEIGHT", "ITEMS_BAG_GET_MAX_WEIGHT(items: ITEMS, bag: STRING) AS FLOAT", bag_get_max_weight),
        befehl!("ITEMS_BAG_SET_MAX_WEIGHT", "ITEMS_BAG_SET_MAX_WEIGHT(items: ITEMS, bag: STRING, weight: FLOAT)", bag_set_max_weight),
        befehl!("ITEMS_BAG_SET", "ITEMS_BAG_SET(items: ITEMS, bag: STRING, name: STRING, value)", bag_set),
        befehl!("ITEMS_BAG_GET", "ITEMS_BAG_GET(items: ITEMS, bag: STRING, name: STRING [, fallback])", bag_get),
        befehl!("ITEMS_SLOT", "ITEMS_SLOT(items: ITEMS, bag: STRING, name: STRING) AS INTEGER", slot),
        befehl!("ITEMS_SLOT_NAME$", "ITEMS_SLOT_NAME$(items: ITEMS, bag: STRING, slot: INTEGER) AS STRING", slot_name),
        befehl!("ITEMS_SLOT_TAGS", "ITEMS_SLOT_TAGS(items: ITEMS, bag: STRING, slot: INTEGER) AS ARRAY OF STRING", slot_tags),
        befehl!("ITEMS_SLOT_ITEM$", "ITEMS_SLOT_ITEM$(items: ITEMS, bag: STRING, slot: INTEGER) AS STRING", slot_item),
        befehl!("ITEMS_SLOT_AMOUNT", "ITEMS_SLOT_AMOUNT(items: ITEMS, bag: STRING, slot: INTEGER) AS INTEGER", slot_amount),
        befehl!("ITEMS_SLOT_ACCEPTS", "ITEMS_SLOT_ACCEPTS(items: ITEMS, bag: STRING, slot: INTEGER, item: STRING) AS BOOLEAN", slot_accepts),
        befehl!("ITEMS_COUNT", "ITEMS_COUNT(items: ITEMS, bag: STRING, item: STRING) AS INTEGER", count),
        befehl!("ITEMS_FITS", "ITEMS_FITS(items: ITEMS, bag: STRING, item: STRING, count: INTEGER = 1) AS BOOLEAN", fits),
        befehl!("ITEMS_ADD", "ITEMS_ADD(items: ITEMS, bag: STRING, item: STRING, count: INTEGER = 1) AS INTEGER", add),
        befehl!("ITEMS_ADD_ALL", "ITEMS_ADD_ALL(items: ITEMS, bag: STRING, amounts: MAP OF INTEGER) AS MAP OF INTEGER", add_all),
        befehl!("ITEMS_TAKE", "ITEMS_TAKE(items: ITEMS, bag: STRING, item: STRING, count: INTEGER = 1) AS INTEGER", take),
        befehl!("ITEMS_TAKE_SLOT", "ITEMS_TAKE_SLOT(items: ITEMS, bag: STRING, slot: INTEGER, count: INTEGER = -1) AS INTEGER", take_slot),
        befehl!("ITEMS_MOVE", "ITEMS_MOVE(items: ITEMS, bag: STRING, slot: INTEGER, to_bag: STRING, to_slot: INTEGER = -1, count: INTEGER = -1) AS INTEGER", move_),
        befehl!("ITEMS_MOVE_ALL", "ITEMS_MOVE_ALL(items: ITEMS, bag: STRING, to_bag: STRING) AS INTEGER", move_all),
        befehl!("ITEMS_SPLIT", "ITEMS_SPLIT(items: ITEMS, bag: STRING, slot: INTEGER, count: INTEGER = -1) AS INTEGER", split),
        befehl!("ITEMS_SORT", "ITEMS_SORT(items: ITEMS, bag: STRING, by: STRING = \"file\")", sort),
        befehl!("ITEMS_EQUIP", "ITEMS_EQUIP(items: ITEMS, bag: STRING, slot: INTEGER, to_bag: STRING) AS INTEGER", equip),
        befehl!("ITEMS_REASON$", "ITEMS_REASON$(items: ITEMS) AS STRING", reason),
        befehl!("ITEMS_LOOTS", "ITEMS_LOOTS(items: ITEMS) AS ARRAY OF STRING", loots),
        befehl!("ITEMS_ROLL", "ITEMS_ROLL(items: ITEMS, loot: STRING) AS MAP OF INTEGER", roll),
        befehl!("ITEMS_SET_SEED", "ITEMS_SET_SEED(items: ITEMS, seed: INTEGER)", set_seed),
        befehl!("ITEMS_RECIPES", "ITEMS_RECIPES(items: ITEMS, tag: STRING = \"\") AS ARRAY OF STRING", recipes),
        befehl!("ITEMS_RECIPE_TITLE$", "ITEMS_RECIPE_TITLE$(items: ITEMS, recipe: STRING) AS STRING", recipe_title),
        befehl!("ITEMS_RECIPE_NEEDS", "ITEMS_RECIPE_NEEDS(items: ITEMS, recipe: STRING) AS MAP OF INTEGER", recipe_needs),
        befehl!("ITEMS_RECIPE_KEEPS", "ITEMS_RECIPE_KEEPS(items: ITEMS, recipe: STRING) AS MAP OF INTEGER", recipe_keeps),
        befehl!("ITEMS_RECIPE_MAKES", "ITEMS_RECIPE_MAKES(items: ITEMS, recipe: STRING) AS MAP OF INTEGER", recipe_makes),
        befehl!("ITEMS_MISSING", "ITEMS_MISSING(items: ITEMS, bag: STRING, recipe: STRING) AS MAP OF INTEGER", missing),
        befehl!("ITEMS_CAN_CRAFT", "ITEMS_CAN_CRAFT(items: ITEMS, bag: STRING, recipe: STRING) AS BOOLEAN", can_craft),
        befehl!("ITEMS_CRAFT", "ITEMS_CRAFT(items: ITEMS, bag: STRING, recipe: STRING) AS BOOLEAN", craft),
        befehl!("ITEMS_SAVE$", "ITEMS_SAVE$(items: ITEMS) AS STRING", save),
        befehl!("ITEMS_RESTORE", "ITEMS_RESTORE(items: ITEMS, state: STRING) AS MAP OF INTEGER", restore),
    ],
    arten: [art!("ITEMS", "ITEMS_FREE", Welt)],
    abi: 2);

doku!(
    befehle: [
        ("ITEMS_LOAD", "liest Gegenstaende, Behaelter, Beute und Rezepte aus einer Datei (UTF-8); Fehler nennen Datei und Zeile",
                       "reads items, bags, loot and recipes from a file (UTF-8); errors name file and line"),
        ("ITEMS_NEW", "liest sie aus einem Text; name steht in Fehlern statt der Datei", "reads them from a text; name stands in errors instead of the file"),
        ("ITEMS_FREE", "gibt alles frei", "frees everything"),
        ("ITEMS_NAMES", "die Namen der Gegenstaende, mit tag nur die mit dieser Marke", "the names of the items, with tag only those with that tag"),
        ("ITEMS_EXISTS", "gibt es den Gegenstand?", "does the item exist?"),
        ("ITEMS_TITLE$", "der Name zum Anzeigen", "the name to display"),
        ("ITEMS_TAGS", "die Marken (#wort) des Gegenstands", "the tags (#word) of the item"),
        ("ITEMS_HAS_TAG", "hat der Gegenstand die Marke tag?", "does the item have the tag?"),
        ("ITEMS_NEEDS", "was der Gegenstand zum Anlegen braucht: ein Feld mit einer Bedingung je Eintrag (\"kraft >= 4\"), leer, wenn nichts", "what the item needs to be worn: an array with one condition per entry (\"strength >= 4\"), empty if nothing"),
        ("ITEMS_GET", "eine Eigenschaft: title, stack, weight, value oder eine eigene; fallback, wenn es sie nicht gibt",
                      "a property: title, stack, weight, value or one of your own; fallback if there is none"),
        ("ITEMS_HAS", "hat der Gegenstand die Eigenschaft name?", "does the item have the property name?"),
        ("ITEMS_BAGS", "die Namen aller Behaelter", "the names of all bags"),
        ("ITEMS_BAG_NEW", "legt einen Behaelter an, gebaut und gefuellt wie das bag like der Datei, sonst grenzenlos",
                          "creates a bag, built and filled like the file's bag like, otherwise without limits"),
        ("ITEMS_BAG_REMOVE", "entfernt einen Behaelter samt Inhalt", "removes a bag with its contents"),
        ("ITEMS_BAG_EXISTS", "gibt es den Behaelter?", "does the bag exist?"),
        ("ITEMS_BAG_TITLE$", "der Name des Behaelters zum Anzeigen", "the bag's name to display"),
        ("ITEMS_BAG_CLEAR", "leert den Behaelter", "empties the bag"),
        ("ITEMS_BAG_SLOT_COUNT", "wie viele Plaetze er hat (grenzenlos: bis zum letzten belegten)", "how many slots it has (without limits: up to the last one in use)"),
        ("ITEMS_BAG_SET_SLOT_COUNT", "setzt die Zahl der Plaetze eines Lagers", "sets the number of slots of a storage bag"),
        ("ITEMS_BAG_WEIGHT", "was der Inhalt wiegt", "what the contents weigh"),
        ("ITEMS_BAG_GET_MAX_WEIGHT", "wie viel hineindarf, 0 = ohne Grenze", "how much may go in, 0 = no limit"),
        ("ITEMS_BAG_SET_MAX_WEIGHT", "setzt, wie viel hineindarf, 0 = ohne Grenze", "sets how much may go in, 0 = no limit"),
        ("ITEMS_BAG_SET", "setzt einen Wert des Behaelters (nach ihm fragt need)", "sets a value of the bag (need asks for it)"),
        ("ITEMS_BAG_GET", "ein Wert des Behaelters; fallback, wenn es ihn nicht gibt", "a value of the bag; fallback if there is none"),
        ("ITEMS_SLOT", "die Nummer des benannten Platzes", "the number of the named slot"),
        ("ITEMS_SLOT_NAME$", "der Name des Platzes, \"\" ohne", "the name of the slot, \"\" without one"),
        ("ITEMS_SLOT_TAGS", "welche Marken der Platz nimmt, leer = alles", "which tags the slot takes, empty = anything"),
        ("ITEMS_SLOT_ITEM$", "welcher Gegenstand dort liegt, \"\" = leer", "which item lies there, \"\" = empty"),
        ("ITEMS_SLOT_AMOUNT", "wie viele Stueck dort liegen", "how many pieces lie there"),
        ("ITEMS_SLOT_ACCEPTS", "duerfte der Gegenstand dorthin? (was dort liegt, zaehlt nicht mit)", "may the item go there? (what lies there does not count)"),
        ("ITEMS_COUNT", "wie viele Stueck im ganzen Behaelter liegen", "how many pieces lie in the whole bag"),
        ("ITEMS_FITS", "passen count Stueck hinein?", "do count pieces fit in?"),
        ("ITEMS_ADD", "legt Stuecke hinein und liefert, wie viele es wurden", "puts pieces in and returns how many went in"),
        ("ITEMS_ADD_ALL", "legt alles aus der MAP hinein und liefert, was nicht passte", "puts everything of the MAP in and returns what did not fit"),
        ("ITEMS_TAKE", "nimmt Stuecke heraus und liefert, wie viele es waren", "takes pieces out and returns how many there were"),
        ("ITEMS_TAKE_SLOT", "nimmt Stuecke von einem Platz, -1 = alle", "takes pieces from one slot, -1 = all"),
        ("ITEMS_MOVE", "verschiebt, stapelt oder tauscht; liefert die Zahl der Stuecke (to_slot -1 = wohin es passt)",
                       "moves, stacks or swaps; returns the number of pieces (to_slot -1 = wherever it fits)"),
        ("ITEMS_MOVE_ALL", "verschiebt alles, was passt", "moves everything that fits"),
        ("ITEMS_SPLIT", "teilt einen Stapel, -1 = die Haelfte; liefert den neuen Platz oder -1", "splits a stack, -1 = half; returns the new slot or -1"),
        ("ITEMS_SORT", "verbindet Stapel und sortiert nach file, title, value, weight oder amount", "joins stacks and sorts by file, title, value, weight or amount"),
        ("ITEMS_EQUIP", "legt den Stapel an den ersten benannten Platz, der ihn nimmt; liefert ihn oder -1", "puts the stack on the first named slot that takes it; returns it or -1"),
        ("ITEMS_REASON$", "warum der letzte Befehl nicht alles tat: full, weight, tag, need, blocked, empty, missing oder \"\"",
                          "why the last command did not do everything: full, weight, tag, need, blocked, empty, missing or \"\""),
        ("ITEMS_LOOTS", "die Namen der Beutetafeln", "the names of the loot tables"),
        ("ITEMS_ROLL", "zieht Beute aus einer Tafel: Gegenstand und Menge", "rolls loot from a table: item and amount"),
        ("ITEMS_SET_SEED", "Keim fuer ITEMS_ROLL", "seed for ITEMS_ROLL"),
        ("ITEMS_RECIPES", "die Namen der Rezepte, mit tag nur die mit dieser Marke", "the names of the recipes, with tag only those with that tag"),
        ("ITEMS_RECIPE_TITLE$", "der Name des Rezepts zum Anzeigen", "the recipe's name to display"),
        ("ITEMS_RECIPE_NEEDS", "was das Rezept verbraucht", "what the recipe uses up"),
        ("ITEMS_RECIPE_KEEPS", "was dabei sein muss und bleibt", "what must be there and stays"),
        ("ITEMS_RECIPE_MAKES", "was entsteht", "what it makes"),
        ("ITEMS_MISSING", "was im Behaelter zum Rezept fehlt", "what the bag lacks for the recipe"),
        ("ITEMS_CAN_CRAFT", "ist alles da und Platz fuer das Ergebnis?", "is everything there and room for the result?"),
        ("ITEMS_CRAFT", "stellt her, alles oder nichts", "makes it, all or nothing"),
        ("ITEMS_SAVE$", "der Stand als Text: Behaelter mit Inhalt und Werten, Keim", "the state as text: bags with contents and values, seed"),
        ("ITEMS_RESTORE", "liest einen Stand von ITEMS_SAVE$ und liefert, was keinen Platz mehr fand", "reads a state from ITEMS_SAVE$ and returns what no longer found room"),
    ],
    meldungen: [
        // Anbindung
        ("{} ist groesser als 4 MB", "{} is larger than 4 MB"),
        ("kann {} nicht lesen: {}", "cannot read {}: {}"),
        ("{} ist kein UTF-8", "{} is not UTF-8"),
        ("count ist 0 bis {} oder -1 fuer alle, nicht {}", "count is 0 to {} or -1 for all, not {}"),
        ("count ist 0 bis {}, nicht {}", "count is 0 to {}, not {}"),
        ("{} muss BOOLEAN, INTEGER, FLOAT oder STRING sein (Arg {})", "{} must be BOOLEAN, INTEGER, FLOAT or STRING (arg {})"),
        ("{} hat keine Eigenschaft {}", "{} has no property {}"),
        ("weight ist 0 (ohne Grenze) oder mehr, nicht {}", "weight is 0 (no limit) or more, not {}"),
        ("'{}' ist kein Name eines Werts", "'{}' is not the name of a value"),
        ("{} hat keinen Wert {}", "{} has no value {}"),
        ("{} hat keinen Platz {}", "{} has no slot {}"),
        ("amounts nennt zu {} eine ganze Zahl von 0 bis {}", "amounts gives a whole number from 0 to {2} for {1}"),
        ("count ist die Zahl der Stuecke oder -1 fuer die Haelfte, nicht {}", "count is the number of pieces or -1 for half, not {}"),
        ("by ist file, title, value, weight oder amount, nicht '{}'", "by is file, title, value, weight or amount, not '{}'"),
        // Lesen der Datei
        ("ein Text in \"...\" endet nicht", "a text in \"...\" does not end"),
        ("nach # fehlt der Name der Marke", "the name of the tag is missing after #"),
        ("'{}' ist weder Zahl noch Name", "'{}' is neither a number nor a name"),
        ("unerwartetes Zeichen '{}'", "unexpected character '{}'"),
        ("{}: hier steht '{}' statt eines Namens", "{}: here stands '{}' instead of a name"),
        ("{}: es fehlt ein Name", "{}: a name is missing"),
        ("am Ende steht noch '{}'", "at the end there is still '{}'"),
        ("{}: hier steht '{}' statt einer Zahl", "{}: here stands '{}' instead of a number"),
        ("{}: es fehlt eine Zahl", "{}: a number is missing"),
        ("{} braucht eine ganze Zahl von {} bis {}, nicht {}", "{} needs a whole number from {} to {}, not {}"),
        ("{}-{} laeuft rueckwaerts", "{}-{} runs backwards"),
        ("weight nimmt hoechstens drei Nachkommastellen, nicht {}", "weight takes at most three decimals, not {}"),
        ("weight {} ist zu gross", "weight {} is too large"),
        ("ein Wert ist eine Zahl, \"Text\", true oder false, nicht '{}'", "a value is a number, \"text\", true or false, not '{}'"),
        ("den Gegenstand {} gibt es nicht", "there is no item {}"),
        ("{} {} gibt es schon (Zeile {})", "{} {} already exists (line {})"),
        ("es steht kein Gegenstand (item) darin", "there is no item in it"),
        ("kein Behaelter hat einen Platz {}", "no bag has a slot {}"),
        ("vor der ersten eingerueckten Zeile fehlt item, bag, loot oder recipe", "before the first indented line item, bag, loot or recipe is missing"),
        ("ohne Einzug steht item, bag, loot oder recipe, nicht '{}'", "without indentation stands item, bag, loot or recipe, not '{}'"),
        ("{} ist ein Wort der Beutetafeln und kein Name eines Gegenstands", "{} is a word of the loot tables and not the name of an item"),
        ("{} steht hier ohne =", "{} stands here without ="),
        ("{} steht schon da", "{} is already there"),
        ("{} kennt '{}' nicht -- es gibt {}", "{} does not know '{}' -- there are {}"),
        ("need name >= wert -- es fehlt der Vergleich", "need name >= value -- the comparison is missing"),
        ("< und > vergleichen nur Zahlen", "< and > compare only numbers"),
        ("ein Behaelter hat entweder slots (Lager) oder slot (Ausruestung), nicht beides", "a bag has either slots (storage) or slot (equipment), not both"),
        ("mehr als {} Plaetze", "more than {} slots"),
        ("es fehlt der Doppelpunkt (10: apfel)", "the colon is missing (10: apple)"),
        ("die Beutetafel {} gibt es nicht", "there is no loot table {}"),
        ("das Rezept {} stellt nichts her (makes fehlt)", "the recipe {} makes nothing (makes is missing)"),
        ("die Beutetafel {} kommt in sich selbst vor", "the loot table {} contains itself"),
        ("{} {} passen nicht in {} ({})", "{} {} do not fit into {} ({})"),
        // Ablauf
        ("{} braucht den Wert {}, den {} nicht hat", "{} needs the value {}, which {} does not have"),
        ("{} braucht {} als {}, bei {} ist es {}", "{} needs {} as {}, for {} it is {}"),
        ("das Rezept {} gibt es nicht", "there is no recipe {}"),
        ("den Behaelter {} gibt es nicht", "there is no bag {}"),
        ("den Behaelter {} gibt es schon", "the bag {} already exists"),
        ("ein Behaelter braucht einen Namen", "a bag needs a name"),
        ("{} ist leer und hat keinen Platz {}", "{} is empty and has no slot {}"),
        ("{} hat keinen Platz {} (0 bis {})", "{} has no slot {} (0 to {})"),
        ("{} hat kein bag {}", "{} has no bag {}"),
        ("{} hat benannte Plaetze, ihre Zahl steht fest", "{} has named slots, their number is fixed"),
        ("count muss 1 bis {} sein, nicht {}", "count must be 1 to {}, not {}"),
        ("auf Platz {} von {} liegt noch etwas", "something still lies on slot {} of {}"),
        ("{} ist {}, nicht {}", "{} is {}, not {}"),
        ("{} hat benannte Plaetze, da gibt es nichts zu sortieren", "{} has named slots, there is nothing to sort"),
        ("{} hat keine benannten Plaetze", "{} has no named slots"),
        ("mehr als {} Zuege -- zu viele Tafeln ineinander", "more than {} rolls -- too many tables inside each other"),
        // Stand
        ("das ist kein Stand von ITEMS_SAVE$", "this is not a state from ITEMS_SAVE$"),
        ("Stand Fassung {} kenne ich nicht", "state version {} is unknown"),
        ("Zeile {} des Stands ist kaputt: {}", "line {} of the state is broken: {}"),
    ]);
