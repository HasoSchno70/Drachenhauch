//! Die Luft beim Tauchen.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;

const BECKEN: &str = "........\n.@......\n##~~~~##\n##~~~~##\n##~~~~##\n##~~~~##\n########";

/// Taucht auf den Grund und bleibt dort.
fn unten(s: &mut Spiel) -> Vec<&'static str> {
    s.f[0].versetzen(64, 96);
    lauf(s, 1, ein(0.0, 1.0, false))
}

#[test]
fn unter_wasser_wird_die_luft_knapp() {
    let mut s = spiel("hero\n  breath 2000\n  health 3", BECKEN);
    unten(&mut s);
    let m = lauf(&mut s, 237, ein(0.0, 1.0, false));
    assert!((s.f[0].atem - 1983.3).abs() < 1.0 && !m.contains(&"drown"), "{}", s.f[0].atem);
    // Danach kostet jede Sekunde ein Leben, ohne sie wegzustossen.
    let m = lauf(&mut s, 3, ein(0.0, 1.0, false));
    assert_eq!((s.f[0].leben, s.f[0].fuss(), m), (2, 96, vec!["drown"]));
    lauf(&mut s, 118, ein(0.0, 1.0, false));
    assert_eq!(s.f[0].leben, 2);
    lauf(&mut s, 3, ein(0.0, 1.0, false));
    assert_eq!(s.f[0].leben, 1);
    assert!(s.f[0].atem >= 3000.0, "leer bleibt leer: {}", s.f[0].atem);
    let m = lauf(&mut s, 120, ein(0.0, 1.0, false));
    assert!(s.f[0].tot() && m.contains(&"dead"), "{m:?}");
    // Wieder da, wieder Luft.
    s.wieder().unwrap();
    assert_eq!(s.f[0].atem, 0.0);
}

#[test]
fn oben_holt_sie_luft() {
    let mut s = spiel("hero\n  breath 2000\n  health 3", BECKEN);
    unten(&mut s);
    lauf(&mut s, 180, ein(0.0, 1.0, false));
    s.f[0].versetzen(24, 32);
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    assert!((s.f[0].atem - 508.3).abs() < 1.0, "{}", s.f[0].atem);
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert_eq!(s.f[0].atem, 0.0);
    // Auch wer schon lange keine hatte, ist nach einer halben Sekunde voll.
    s.f[0].atem = 4900.0;
    lauf(&mut s, 61, ein(0.0, 0.0, false));
    assert_eq!(s.f[0].atem, 0.0);
    // Wer nur bis zum Bauch im Wasser steht, atmet.
    let mut s = spiel("hero\n  breath 500", "........\n........\n.@~~....\n########");
    s.f[0].versetzen(48, 48);
    lauf(&mut s, 200, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].atem, s.f[0].tot()), (0.0, false));
}

#[test]
fn eine_luftblase_hilft() {
    let mut s = spiel("hero\n  breath 1000\nmark b\n  air", &BECKEN.replace("##~~~~##\n########", "##~b~~##\n########"));
    let x = s.w.dinge[0].x + 8;
    s.f[0].versetzen(x, 96);
    lauf(&mut s, 400, ein(0.0, 1.0, false));
    assert_eq!((s.f[0].atem, s.f[0].tot()), (0.0, false));
}

#[test]
fn ohne_breath_taucht_sie_ewig() {
    let mut s = spiel("", BECKEN);
    unten(&mut s);
    lauf(&mut s, 2000, ein(0.0, 1.0, false));
    assert!(!s.f[0].tot());
    // Erst mitten im Tauchen gesetzt, ist sie noch voll.
    s.f[0].k.breath = 3000.0;
    lauf(&mut s, 300, ein(0.0, 1.0, false));
    assert!(!s.f[0].tot());
}
