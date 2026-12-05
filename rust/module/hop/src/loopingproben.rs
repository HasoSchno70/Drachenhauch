//! Loopings (`looping.rs`).

use crate::figur::Zustand;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};

/// Ein Looping von 4 Kacheln (Halbmesser 32) ab Spalte 12 auf ebenem Boden.
/// Die Figur steht links, das Schubfeld `m` gibt ihr `tempo`; nach links
/// gespiegelt steht sie rechts.
fn bahn(zeile: &str, tempo: i32, links: bool) -> Spiel { bahn_mit(zeile, tempo, links, 9) }

/// Dasselbe mit einer festen Kachel in Spalte 15 und dieser Reihe.
fn bahn_mit(zeile: &str, tempo: i32, links: bool, wand: usize) -> Spiel {
    let mut reihe = format!(".@{}m{}", ".".repeat(8), ".".repeat(19));
    if links { reihe = reihe.chars().rev().collect(); }
    let mut reihen = vec![".".repeat(30); 6];
    if wand < 6 { reihen[wand].replace_range(15..16, "#"); }
    let karte = format!("{}\n{reihe}\n{}\n", reihen.join("\n"), "#".repeat(30));
    let q = format!("hero\n  momentum 600\nmark m\n  launch {}\nlevel a\n  m = m\n{zeile}  map\n{}",
        if links { -tempo } else { tempo }, karte.lines().map(|z| format!("    {z}\n")).collect::<String>());
    let k = lesen(&q, "t").unwrap_or_else(|e| panic!("{e}\n{q}"));
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

/// Was waehrend der Fahrt geschah: Ereignisse, hoechster Punkt der Fuesse,
/// groesste Neigung, und wie die Figur hinauskam.
struct Fahrt { m: Vec<&'static str>, oben: f64, kipp: f64, raus: Option<(bool, f64, f64)> }

/// Haelt `x` gedrueckt, ohne `halten` nur bis in den Looping.
fn fahren(s: &mut Spiel, x: f64, n: usize, halten: bool) -> Fahrt {
    let mut f = Fahrt { m: vec![], oben: 1e9, kipp: 0.0, raus: None };
    for _ in 0..n {
        let drin = s.f[0].bahn.map(|b| b.fuss.1);
        let x = if halten || !f.m.contains(&"loop") { x } else { 0.0 };
        f.m.extend(lauf(s, 1, ein(x, 0.0, false)));
        if let Some(b) = s.f[0].bahn { f.oben = f.oben.min(b.fuss.1); f.kipp = f.kipp.max(s.neigung(0).abs()); }
        if let (Some(y), None, None) = (drin, s.f[0].bahn, f.raus) {
            let g = &s.f[0];
            f.raus = Some((g.boden, g.vx, y));
        }
    }
    f
}

#[test]
fn mit_schwung_einmal_herum() {
    for links in [false, true] {
        let mut s = bahn("  loop 12 3 4\n", 400, links);
        let f = fahren(&mut s, if links { -1.0 } else { 1.0 }, 400, true);
        assert_eq!(f.m.iter().filter(|e| **e == "loop").count(), 1, "{:?}", f.m);
        // Oben ist die Figur kopfueber.
        assert!(f.oben < 50.0 && f.kipp > 170.0, "{} {}", f.oben, f.kipp);
        let (boden, vx, fuss) = f.raus.unwrap();
        assert!(boden && fuss > 110.0 && vx.abs() > 250.0 && (vx < 0.0) == links, "{vx}");
        // Hinterher ist sie hinter dem Looping und faehrt nicht noch einmal.
        let x = s.f[0].mitte();
        assert!(if links { x < 12 * 16 } else { x > 16 * 16 } && !s.f[0].tot(), "{x}");
        assert!(!f.m.contains(&"land") && !f.m.contains(&"jump"), "{:?}", f.m);
    }
}

#[test]
fn zu_langsam_rollt_sie_zurueck() {
    for links in [false, true] {
        let mut s = bahn("  loop 12 3 4\n", 200, links);
        let f = fahren(&mut s, if links { -1.0 } else { 1.0 }, 400, false);
        assert!(f.m.contains(&"loop"));
        // Nicht einmal bis zur halben Hoehe, und dann wieder hinaus, wo sie herkam.
        assert!(f.oben > 80.0, "{}", f.oben);
        let (boden, vx, _) = f.raus.unwrap();
        assert!(boden && (vx > 0.0) == links, "{vx}");
        let x = s.f[0].mitte();
        assert!(if links { x > 14 * 16 } else { x < 14 * 16 }, "{x}");
    }
}

#[test]
fn knapp_zu_langsam_faellt_sie_oben_herunter() {
    let mut s = bahn("  loop 12 3 4\n", 285, false);
    let f = fahren(&mut s, 1.0, 400, false);
    let (boden, _, fuss) = f.raus.unwrap();
    // Ueber der Mitte, aber nicht ganz oben.
    assert!(!boden && fuss < 80.0 && f.oben > 48.0, "{fuss} {}", f.oben);
    assert!(f.m.contains(&"land") && s.f[0].boden && !s.f[0].tot());
    // Mit einem eigenen Tempo reicht es.
    let mut s = bahn("  loop 12 3 4 220\n", 285, false);
    assert!(fahren(&mut s, 1.0, 400, false).raus.unwrap().0);
}

#[test]
fn langsam_laeuft_sie_unten_durch() {
    let mut s = bahn("  loop 12 3 4 400\n", 190, false);
    let f = fahren(&mut s, 1.0, 400, true);
    assert!(f.raus.is_none() && !f.m.contains(&"loop") && s.f[0].mitte() > 16 * 16, "{:?}", f.m);
    assert_eq!(s.neigung(0), 0.0);
}

#[test]
fn abspringen_zur_mitte_hin() {
    let mut s = bahn("  loop 12 3 4\n", 400, false);
    for _ in 0..200 {
        lauf(&mut s, 1, ein(1.0, 0.0, false));
        if s.f[0].bahn.is_some_and(|b| b.u.0 > 0.9) { break; }
    }
    // An der rechten Wand liegt sie, Kopf nach links: gegen den Uhrzeigersinn gekippt.
    assert!((s.neigung(0) + 90.0).abs() < 30.0, "{}", s.neigung(0));
    // Ein Sprung geht nach links, und weiter hinauf.
    let m = lauf(&mut s, 1, ein(1.0, 0.0, true));
    let f = &s.f[0];
    assert!(m.contains(&"jump") && f.bahn.is_none() && f.vx < -150.0 && f.vy < -200.0, "{m:?} {} {}", f.vx, f.vy);
    assert_eq!(f.zustand, Zustand::Springt);
}

#[test]
fn ein_looping_muss_ins_level_passen() {
    let e = lesen("level a\n  loop 1 0 4\n  map\n    ......\n    .@....\n    ######", "t").unwrap_err();
    assert_eq!(e, "t:2: der Looping 1 0 4 ragt aus dem Level (6 x 3 Kacheln)");
    let e = lesen("level a\n  loop 1 0 2\n  map\n    .@\n    ##", "t").unwrap_err();
    assert!(e.starts_with("t:2: loop"), "{e}");
}

#[test]
fn eine_wand_im_ring_haelt_auf() {
    // Rechts im Ring steht eine Kachel: dort faellt sie heraus, statt hindurchzufahren.
    let mut s = bahn_mit("  loop 12 3 4\n", 400, false, 4);
    let mut m = vec![];
    for _ in 0..300 {
        m.extend(lauf(&mut s, 1, ein(1.0, 0.0, false)));
        let f = &s.f[0];
        assert!(!s.w.fest(f.x, f.y, f.w, f.h), "{:?}", (f.x, f.y));
    }
    assert!(m.contains(&"loop") && s.f[0].bahn.is_none() && s.f[0].boden, "{m:?}");
}
