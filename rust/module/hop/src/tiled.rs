//! Karten aus Tiled (JSON). Die Kachelart steht in der Eigenschaft `kind`;
//! ein Tileset, das nur `solid` kennt (wie fuer tile_collide), geht auch,
//! und eines ganz ohne beides: dann ist jede Kachel fest.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value as J;

use crate::sprache::{gleich, Karte, Katalog, MAX_KACHEL, MAX_KACHELN, W};
use crate::welt::{glatt, Art, Kachel, Sorte};

const H: u64 = 0x8000_0000;
const NUMMER: u64 = 0x1FFF_FFFF;

fn ganz(v: &J, name: &str) -> i64 { v.get(name).and_then(|x| x.as_f64()).unwrap_or(0.0).round() as i64 }
fn text<'a>(v: &'a J, name: &str) -> &'a str { v.get(name).and_then(|x| x.as_str()).unwrap_or("") }
fn liste<'a>(v: &'a J, name: &str) -> &'a [J] { v.get(name).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) }

fn lesen(pfad: &Path) -> Result<J, String> {
    let t = std::fs::read_to_string(pfad).map_err(|e| format!("kann {} nicht lesen: {}", pfad.display(), e))?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("{} ist kein JSON: {}", pfad.display(), e))
}

pub fn laden(k: &Katalog, pfad: &str, ebene: &str) -> Result<Karte, String> {
    let m = lesen(Path::new(pfad))?;
    if text(&m, "type") != "map" { return Err(format!("{} ist keine Karte aus Tiled (JSON)", pfad)); }
    let ordner = Path::new(pfad).parent().unwrap_or(Path::new(""));
    bauen(k, &m, pfad, ebene, &|quelle| lesen(&ordner.join(quelle)))
}

/// `kind`, `solid` und `grip` aller Kacheln nach GID.
#[derive(Default)]
struct Satz { arten: HashMap<u64, Art>, kennt: bool, glatt: HashMap<u64, u8> }

fn satz(m: &J, holen: &dyn Fn(&str) -> Result<J, String>) -> Result<Satz, String> {
    let Satz { arten: mut aus, mut kennt, glatt: mut glatte } = Satz::default();
    for ts in liste(m, "tilesets") {
        let erste = ganz(ts, "firstgid").max(1) as u64;
        let fremd;
        let t = match ts.get("source").and_then(|s| s.as_str()) {
            Some(q) => { fremd = holen(q)?; &fremd }
            None => ts,
        };
        for kachel in liste(t, "tiles") {
            let gid = erste + ganz(kachel, "id").max(0) as u64;
            for p in liste(kachel, "properties") {
                match text(p, "name") {
                    "kind" => {
                        let n = text(p, "value");
                        let a = Art::aus(n).ok_or_else(|| format!("Kachel {}: die Art '{}' gibt es nicht", gid, n))?;
                        aus.insert(gid, a);
                        kennt = true;
                    }
                    "solid" => {
                        kennt = true;
                        if p.get("value").and_then(|v| v.as_bool()) == Some(true) { aus.entry(gid).or_insert(Art::Fest); }
                    }
                    "grip" => {
                        let x = p.get("value").and_then(|v| v.as_f64()).unwrap_or(1.0);
                        if !(0.0..=1.0).contains(&x) { return Err(format!("Kachel {}: grip muss 0 bis 1 sein, nicht {}", gid, x)); }
                        glatte.insert(gid, glatt(x));
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(Satz { arten: aus, kennt, glatt: glatte })
}

fn bauen(k: &Katalog, m: &J, pfad: &str, ebene: &str, holen: &dyn Fn(&str) -> Result<J, String>) -> Result<Karte, String> {
    let t = ganz(m, "tilewidth");
    if t != ganz(m, "tileheight") || t % 2 != 0 || !(4..=MAX_KACHEL).contains(&t) {
        return Err(format!("{}: die Kacheln muessen quadratisch sein, mit gerader Seite von 4 bis {}", pfad, MAX_KACHEL));
    }
    let l = liste(m, "layers").iter()
        .find(|l| text(l, "type") == "tilelayer" && (ebene.is_empty() || text(l, "name") == ebene))
        .ok_or_else(|| if ebene.is_empty() { format!("{} hat keine Kachelebene", pfad) } else { format!("{} hat keine Kachelebene {}", pfad, ebene) })?;
    let Some(daten) = l.get("data").and_then(|d| d.as_array()) else {
        return Err(format!("{}: die Kacheln muessen als CSV gespeichert sein (Karteneigenschaften in Tiled)", pfad));
    };
    let (breite, hoehe) = (ganz(l, "width"), ganz(l, "height"));
    if breite < 1 || hoehe < 1 || breite.saturating_mul(hoehe) > MAX_KACHELN as i64 || daten.len() as i64 != breite * hoehe {
        return Err(format!("{}: die Ebene nennt {} x {} Kacheln und hat {}", pfad, breite, hoehe, daten.len()));
    }
    let Satz { arten, kennt, glatt } = satz(m, holen)?;
    let kacheln = daten.iter().map(|v| {
        let roh = v.as_u64().unwrap_or(0);
        let gid = roh & NUMMER;
        let a = if gid == 0 { Art::Leer } else if kennt { arten.get(&gid).copied().unwrap_or(Art::Leer) } else { Art::Fest };
        let k = Kachel::neu(if roh & H != 0 { a.gespiegelt() } else { a }, roh as i64);
        Kachel { glatt: glatt.get(&gid).copied().unwrap_or(k.glatt), ..k }
    }).collect();
    let mut karte = Karte {
        name: pfad.into(), titel: pfad.into(), breite: breite as i32, hoehe: hoehe as i32, t: t as i32, kacheln, ..Default::default()
    };
    for p in liste(m, "properties") {
        let w = match p.get("value") {
            Some(J::Bool(b)) => W::Bool(*b),
            Some(J::String(t)) => W::Text(t.clone()),
            Some(J::Number(n)) => n.as_i64().map_or(W::Zahl(n.as_f64().unwrap_or(0.0)), W::Ganz),
            _ => continue,
        };
        karte.werte.push((text(p, "name").into(), w));
    }
    let mut start = None;
    for o in liste(m, "layers").iter().filter(|l| text(l, "type") == "objectgroup").flat_map(|l| liste(l, "objects")) {
        let art = if text(o, "type").is_empty() { text(o, "class") } else { text(o, "type") };
        if art.is_empty() { continue; }
        let (x, mut y, w, h) = (ganz(o, "x") as i32, ganz(o, "y") as i32, ganz(o, "width") as i32, ganz(o, "height") as i32);
        // Ein Kachel-Objekt nennt seine untere linke Ecke.
        if o.get("gid").is_some() { y -= h; }
        if gleich(art, "start") { start = Some((x + w / 2, y + h)); continue; }
        if gleich(art, "secret") { karte.geheim.push((x, y, w, h)); continue; }
        if gleich(art, "room") { karte.raeume.push((x, y, w, h)); continue; }
        if gleich(art, "loop") {
            let tempo = liste(o, "properties").iter().find(|p| gleich(text(p, "name"), "speed")).and_then(|p| p.get("value")).and_then(|v| v.as_f64());
            let d = w.min(h);
            if d < 2 * karte.t || tempo.is_some_and(|t| t <= 0.0) { return Err(format!("{}: der Looping ({}, {}) ist zu klein oder hat kein Tempo", pfad, x, y)); }
            karte.loopings.push(((x, y + h - d, d, d), tempo.unwrap_or(crate::looping::TEMPO)));
            continue;
        }
        let i = k.bauten.iter().position(|b| gleich(&b.name, art))
            .ok_or_else(|| format!("{}: das Objekt {} ({}, {}) steht nicht in der .hop-Datei", pfad, art, x, y))?;
        let b = &k.bauten[i];
        // Ein Punkt nimmt die Groesse aus der Datei: Fuesse auf dem Punkt.
        karte.dinge.push(if w > 0 && h > 0 { (i, x, y, w, h) }
            else if matches!(b.sorte, Sorte::Plattform | Sorte::Block) { (i, x, y, b.gross.0, b.gross.1) }
            else if b.sorte == Sorte::Seil { (i, x - b.gross.0 / 2, y, b.gross.0, b.gross.1) }
            else { (i, x - b.gross.0 / 2, y - b.gross.1, b.gross.0, b.gross.1) });
    }
    karte.start = start.ok_or_else(|| format!("{}: es fehlt ein Objekt mit dem Typ start", pfad))?;
    Ok(karte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn karte_aus_tiled() {
        let k = crate::sprache::lesen("item licht\nplatform brett\nrope ranke\n", "t").unwrap();
        let fremd = serde_json::json!({"tiles": [
            {"id": 0, "properties": [{"name": "solid", "value": true}]},
            {"id": 1, "properties": [{"name": "kind", "value": "slope_up"}, {"name": "grip", "value": 0.1}]}]});
        let m = serde_json::json!({"type": "map", "tilewidth": 16, "tileheight": 16,
            "properties": [{"name": "weather", "value": "rain"}, {"name": "fog", "value": 0.5}],
            "tilesets": [{"firstgid": 5, "source": "wald.tsj"}],
            "layers": [
                {"type": "tilelayer", "name": "boden", "width": 4, "height": 1, "data": [5, 6, 0x8000_0006u64, 7]},
                {"type": "objectgroup", "objects": [
                    {"type": "start", "x": 10, "y": 16, "width": 0, "height": 0},
                    {"class": "Licht", "x": 30, "y": 16, "width": 0, "height": 0},
                    {"type": "brett", "x": 0, "y": 0, "width": 48, "height": 6},
                    {"type": "ranke", "x": 40, "y": 3, "width": 0, "height": 0},
                    {"type": "room", "x": 0, "y": 0, "width": 32, "height": 16},
                    {"type": "secret", "x": 32, "y": 0, "width": 16, "height": 16},
                    {"type": "loop", "x": 8, "y": 0, "width": 40, "height": 32, "properties": [{"name": "speed", "value": 260}]},
                    {"type": "loop", "x": 0, "y": 0, "width": 32, "height": 32},
                    {"type": "", "x": 0, "y": 0}]}]});
        let q = bauen(&k, &m, "a.json", "", &|_| Ok(fremd.clone())).unwrap();
        let a: Vec<Art> = q.kacheln.iter().map(|k| k.art).collect();
        assert_eq!(a, [Art::Fest, Art::Auf, Art::Ab, Art::Leer]);
        assert_eq!(q.kacheln.iter().map(|k| k.glatt).collect::<Vec<_>>(), [0, 90, 90, 0]);
        assert_eq!((q.start, &q.raeume[..]), ((10, 16), &[(0, 0, 32, 16)][..]));
        assert_eq!(q.geheim, [(32, 0, 16, 16)]);
        assert_eq!(q.loopings, [((8, 0, 32, 32), 260.0), ((0, 0, 32, 32), 300.0)]);
        assert_eq!(format!("{:?}", q.werte), r#"[("weather", Text("rain")), ("fog", Zahl(0.5))]"#);
        assert_eq!(q.dinge, [(0, 25, 6, 10, 10), (1, 0, 0, 48, 6), (2, 38, 3, 4, 64)]);
        // ohne solid und kind ist jede Kachel fest
        let q = bauen(&k, &m, "a.json", "boden", &|_| Ok(serde_json::json!({}))).unwrap();
        assert!(q.kacheln.iter().all(|k| k.art == Art::Fest));
        assert!(bauen(&k, &m, "a.json", "x", &|_| Ok(fremd.clone())).unwrap_err().contains("keine Kachelebene x"));
    }
}
