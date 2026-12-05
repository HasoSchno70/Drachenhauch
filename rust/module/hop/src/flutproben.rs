//! Wasser, das steigt und faellt.

use crate::flut::Flut;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};
use crate::welt::Art;

/// Ein Level mit diesen Zeilen vor der Karte.
fn level(kopf: &str, zeilen: &str, karte: &str) -> Result<Spiel, String> {
    let mut q = format!("{kopf}\nlevel a\n");
    for z in zeilen.lines() { q += &format!("  {z}\n"); }
    q += "  map\n";
    for z in karte.split_whitespace() { q += &format!("    {z}\n"); }
    let k = lesen(&q, "t").map_err(|e| e.to_string())?;
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0)?)?;
    Ok(s)
}

const BECKEN: &str = "..@.....\n........\n........\n........\n........\n........\n........\n........\n#......#\n########";

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

#[test]
fn unter_dem_spiegel_ist_leeres_wasser() {
    let mut s = level("", "flood 4", BECKEN).unwrap();
    let t = s.w.t;
    assert_eq!(s.flut_y(), 4 * t);
    assert_eq!((s.w.art_bei(3 * t, 4 * t - 1), s.w.art_bei(3 * t, 4 * t)), (Art::Leer, Art::Wasser));
    // Eine Wand bleibt eine Wand.
    assert_eq!(s.w.art_bei(0, 8 * t), Art::Fest);
    let m = still(&mut s, 240);
    assert!(m.contains(&"splash"), "{m:?}");
    // Ohne flood steht es unter allem.
    let s = level("", "", BECKEN).unwrap();
    assert_eq!((s.flut_y(), s.w.art_bei(3 * t, 9 * t - 1)), (10 * t, Art::Leer));
}

#[test]
fn das_wasser_steigt_und_pendelt() {
    let mut s = level("", "flood 8 2 1000", BECKEN).unwrap();
    let t = s.w.t;
    let mut ys = vec![];
    for _ in 0..180 {
        still(&mut s, 1);
        ys.push(s.flut_y());
    }
    // In einer Sekunde von Reihe 8 auf Reihe 2, in ganzen Pixeln, dann steht es.
    assert_eq!((ys[59], ys[119], ys[179]), (5 * t, 2 * t, 2 * t), "{ys:?}");
    assert!(ys.windows(2).all(|p| p[1] <= p[0]));
    let mut s = level("", "flood 8 6 500 loop", BECKEN).unwrap();
    let mut ys = vec![];
    for _ in 0..240 {
        still(&mut s, 1);
        ys.push(s.flut_y());
    }
    assert_eq!((ys[59], ys[119], ys[179], ys[239]), (6 * t, 8 * t, 6 * t, 8 * t), "{ys:?}");
}

#[test]
fn wer_nicht_entkommt_ertrinkt_und_das_wasser_faengt_von_vorn_an() {
    let mut s = level("hero\n  breath 500\n  health 1", "flood 9 0 1000", BECKEN).unwrap();
    let m = still(&mut s, 360);
    assert!(m.contains(&"drown") && m.contains(&"dead"), "{m:?}");
    assert_eq!(s.flut_y(), 0);
    s.wieder().unwrap();
    assert_eq!(s.flut_y(), 9 * s.w.t);
    // Was das Programm setzte, gilt ebenso nur bis zum Neuanfang.
    s.w.flut = Flut::fahrt(s.flut_y(), 3 * s.w.t, 0, false);
    assert_eq!(s.flut_y(), 3 * s.w.t);
    s.wieder().unwrap();
    assert_eq!(s.flut_y(), 9 * s.w.t);
}

#[test]
fn flood_falsch_geschrieben() {
    for (zeilen, fehler) in [
        ("flood 3 1", "fehlt die Zeit"),
        ("flood 3 loop", "loop braucht"),
        ("flood 3 1 200 loop x", "am Ende"),
        ("flood 11", "unter dem Level"),
        ("flood 2 11 500", "unter dem Level"),
        ("flood 2\nflood 3", "schon da"),
    ] {
        let e = level("", zeilen, BECKEN).err().unwrap_or_default();
        assert!(e.contains(fehler), "{zeilen}: {e}");
    }
}
