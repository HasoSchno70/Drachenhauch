//! Treffer in Folge: `HOP_EVENT_VALUE` bei `stomp`.

use crate::kampf::spiel;
use crate::proben::ein;

/// Die Tritte der naechsten `n` Schritte, mit ihrer Zahl.
fn tritte(s: &mut crate::spiel::Spiel, n: usize) -> Vec<(&'static str, i64)> {
    s.f[0].eingeben(ein(0.0, 0.0, false));
    let mut aus = vec![];
    for _ in 0..n {
        s.schritt(1.0 / 120.0);
        aus.extend(s.warten.drain(..).filter(|e| ["stomp", "land", "kill"].contains(&e.art)).map(|e| (e.art, e.n)));
    }
    aus
}

#[test]
fn tritte_in_folge_zaehlen_bis_zum_boden() {
    // Ein Gegner, der in der Luft steht und viel aushaelt: Die Figur springt
    // von ihm ab, faellt wieder auf ihn, und so fort.
    let mut s = spiel("enemy g\n  health 4\n  fly", "......\n.@....\n......\n......\n.g....\n......\n######");
    let m = tritte(&mut s, 900);
    assert_eq!(m[..5], [("stomp", 1), ("stomp", 2), ("stomp", 3), ("stomp", 4), ("kill", 0)], "{m:?}");
    // Erst am Boden faengt es von vorn an.
    assert_eq!(m[5..], [("land", 0)], "{m:?}");
    assert_eq!(s.f[0].kette, 0);
    let g = s.k.bauten.iter().position(|b| b.name == "g").unwrap();
    // Ein neuer Gegner ueber dem Boden, die Figur hoch darueber.
    let (x, fuss) = (s.f[0].mitte(), s.f[0].fuss());
    s.hinzu(0, g, x, fuss - 20).unwrap().unwrap();
    s.f[0].versetzen(x, fuss - 120);
    let m = tritte(&mut s, 200);
    assert_eq!(m.first(), Some(&("stomp", 1)), "{m:?}");
}
