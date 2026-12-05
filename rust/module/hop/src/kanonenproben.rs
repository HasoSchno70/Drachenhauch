//! Kanonen und Roehren.

use crate::figur::Zustand;
use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;

/// Bis zum ersten dieser Ereignisse, hoechstens `n` Schritte; liefert die Zahl der Schritte.
fn bis(s: &mut Spiel, n: usize, e: (f64, f64, bool), was: &str) -> Option<usize> {
    (1..=n).find(|_| lauf(s, 1, ein(e.0, e.1, e.2)).contains(&was))
}

#[test]
fn die_kanone_haelt_die_figur_und_schiesst_sie_hinaus() {
    let mut s = spiel("mark k\n  cannon 300 -400 500", "..........\n..........\n..........\n@..k......\n##########");
    let k = &s.w.dinge[0];
    let mitte = k.x + k.w / 2;
    assert!(bis(&mut s, 200, (1.0, 0.0, false), "enter").is_some());
    assert_eq!((s.f[0].zustand, s.f[0].mitte()), (Zustand::Kanone, mitte));
    // Eine halbe Sekunde lang steht sie dort, was man auch drueckt.
    let n = bis(&mut s, 200, (-1.0, 0.0, true), "fire").unwrap();
    assert!((58..=61).contains(&n), "{n}");
    // Und fliegt dann nach rechts oben.
    lauf(&mut s, 12, ein(0.0, 0.0, false));
    let f = &s.f[0];
    assert!(f.mitte() > mitte + 20 && f.vy < 0.0 && f.zustand != Zustand::Kanone, "{} {}", f.mitte(), f.vy);
}

#[test]
fn ohne_zeit_schiesst_sie_auf_sprung() {
    // Mit gehaltenem Sprung hineingefallen: erst loslassen, dann wieder druecken.
    let mut s = spiel("mark k\n  cannon 0 -500", "...@......\n..........\n..........\n...k......\n##########");
    assert!(bis(&mut s, 300, (0.0, 0.0, true), "enter").is_some());
    assert_eq!(bis(&mut s, 300, (0.0, 0.0, true), "fire"), None);
    assert_eq!(s.f[0].zustand, Zustand::Kanone);
    lauf(&mut s, 1, ein(0.0, 0.0, false));
    assert_eq!(bis(&mut s, 1, (0.0, 0.0, true), "fire"), Some(1));
    assert!(s.f[0].vy < -400.0);
}

#[test]
fn in_der_kanone_trifft_sie_nichts() {
    let mut s = spiel("hero\n  health 3\nmark k\n  cannon 0 -500\nenemy g\n  walk", "..........\n..........\n..........\n@..k....g.\n##########");
    s.w.dinge[1].leib.as_mut().unwrap().blick = -1;
    assert!(bis(&mut s, 200, (1.0, 0.0, false), "enter").is_some());
    let m = lauf(&mut s, 600, ein(0.0, 0.0, false));
    assert!(!m.contains(&"hurt") && s.f[0].leben == 3, "{m:?}");
}

#[test]
fn durch_die_roehre_zur_seite() {
    let mut s = spiel("mark r\n  leads z right 400\nmark z", "#..........#\n#..........#\n#.......z..#\n#@.r#......#\n############");
    let z = s.w.dinge.iter().find(|d| s.k.bauten[d.bau].name == "z").unwrap();
    let ziel = (z.x + z.w / 2, z.y + z.h);
    assert!(bis(&mut s, 300, (1.0, 0.0, false), "pipe").is_some());
    assert_eq!(s.f[0].zustand, Zustand::Rohr);
    let n = bis(&mut s, 200, (1.0, 0.0, false), "warp").unwrap();
    assert!((46..=49).contains(&n), "{n}");
    assert_eq!((s.f[0].mitte(), s.f[0].fuss()), ziel);
    assert_ne!(s.f[0].zustand, Zustand::Rohr);
}

#[test]
fn eine_roehre_zur_seite_erst_nach_dem_loslassen_wieder() {
    // Zwei Roehren, die zueinander fuehren, beide nach rechts.
    let mut s = spiel("mark r\n  leads r right", "#..........#\n#..........#\n#.......r#.#\n#@.r#......#\n############");
    let m = lauf(&mut s, 300, ein(1.0, 0.0, false));
    assert_eq!(m.iter().filter(|e| **e == "warp").count(), 1, "{m:?}");
    lauf(&mut s, 1, ein(0.0, 0.0, false));
    assert!(bis(&mut s, 60, (1.0, 0.0, false), "warp").is_some());
}

#[test]
fn kanone_und_roehre_falsch_geschrieben() {
    for (kopf, fehler) in [
        ("mark k\n  cannon 0 0", "nirgendwohin"),
        ("mark k\n  cannon 100", "cannon"),
        ("mark r\n  leads r sideways", "left und right"),
        ("mark r\n  leads r right 500 9", "am Ende"),
    ] {
        let e = crate::sprache::lesen(&format!("{kopf}\nlevel a\n  map\n    @.\n    ##"), "t").err().map(|e| e.to_string()).unwrap_or_default();
        assert!(e.contains(fehler), "{kopf}: {e}");
    }
}
