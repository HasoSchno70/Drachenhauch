//! Geheime Raeume.

use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};

const KARTE: &str = "    ................\n    ################\n    ......#...######\n    ..............##\n    .@............##\n    ################\n";

fn mit(zeilen: &str) -> Spiel {
    let k = lesen(&format!("level a\n{zeilen}  map\n{KARTE}"), "t").unwrap();
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

/// Nach rechts, bis die Figur ueber `x` hinausragt.
fn bis(s: &mut Spiel, x: i32) -> Vec<&'static str> {
    let mut m = vec![];
    for _ in 0..600 {
        if s.f[0].x + s.f[0].w > x { return m; }
        m.extend(lauf(s, 1, ein(1.0, 0.0, false)));
    }
    panic!("sie kommt nicht hin: {}", s.f[0].x);
}

#[test]
fn wer_hineingeht_findet_ihn() {
    let mut s = mit("  secret 6 2 4 3\n");
    assert_eq!((s.geheimnisse(), s.decke(5, 4), s.decke(6, 4), s.decke(9, 2), s.decke(10, 4)), ((1, 0), 0.0, 1.0, 1.0, 0.0));
    assert!(!bis(&mut s, 92).contains(&"secret"));
    assert_eq!(s.geheimnisse(), (1, 0));
    let mut m = bis(&mut s, 96);
    m.extend(lauf(&mut s, 1, ein(0.0, 0.0, false)));
    assert_eq!(m.iter().filter(|e| **e == "secret").count(), 1);
    assert_eq!(s.geheimnisse(), (1, 1));
    // Die Wand davor verblasst.
    let d = s.decke(6, 4);
    assert!(d > 0.9 && d < 1.0, "{d}");
    lauf(&mut s, 24, ein(0.0, 0.0, false));
    assert!((s.decke(9, 2) - 0.47).abs() < 0.05);
    let m = lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert!(s.decke(6, 4) == 0.0 && m.is_empty(), "{m:?}");
    // Er bleibt gefunden, auch wenn die Figur neu anfaengt, und im Stand.
    s.wieder().unwrap();
    assert_eq!(s.geheimnisse(), (1, 1));
    let mut n = Spiel::neu(s.k.clone());
    n.laden(&s.sichern()).unwrap();
    assert_eq!((n.geheimnisse(), n.decke(6, 4)), ((1, 1), 0.0));
    let k = s.k.clone();
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    assert_eq!((s.geheimnisse(), s.decke(6, 4)), ((1, 0), 1.0));
}

#[test]
fn was_sich_beruehrt_ist_ein_raum() {
    // Ein Gang um die Ecke, und einer, der nur an einer Ecke anstoesst.
    let mut s = mit("  secret 10 3 4 2\n  secret 0 0 2 1\n  secret 6 4 4 1\n  secret 14 2 2 1\n");
    assert_eq!(s.geheimnisse(), (3, 0));
    bis(&mut s, 98);
    lauf(&mut s, 2, ein(0.0, 0.0, false));
    assert_eq!(s.geheimnisse(), (3, 1));
    assert!(s.decke(12, 3) < 1.0 && s.decke(0, 0) == 1.0 && s.decke(14, 2) == 1.0);
}

#[test]
fn ausserhalb_geht_er_nicht() {
    let e = lesen(&format!("level a\n  secret 14 2 3 1\n  map\n{KARTE}"), "t").unwrap_err();
    assert_eq!(e, "t:2: der Raum 14 2 3 1 ragt aus dem Level (16 x 6 Kacheln)");
    let e = lesen(&format!("level a\n  secret 1 2 3\n  map\n{KARTE}"), "t").unwrap_err();
    assert!(e.starts_with("t:2: secret"), "{e}");
}
