//! Was Gegenstaende der Figur geben.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::figur::Zustand;
use crate::spiel::Spiel;

/// Sie steht gleich darauf und hat es nach dem ersten Schritt.
fn mit(zeilen: &str) -> Spiel {
    let mut s = spiel(&format!("hero\n  health 3\n  speed 100\nitem i\n{zeilen}"), "........\n.@i.....\n########");
    s.f[0].leben = 1;
    s.f[0].versetzen(40, 32);
    s
}

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

#[test]
fn heilen_und_schuetzen() {
    let mut s = mit("  heals 1\n  safe 2000");
    still(&mut s, 1);
    assert_eq!(s.f[0].leben, 2);
    still(&mut s, 235);
    assert!(!s.verletzen(0, 1));
    still(&mut s, 10);
    assert!(s.verletzen(0, 1));
    let mut s = mit("  heals 9");
    still(&mut s, 1);
    assert_eq!(s.f[0].leben, 3, "hoechstens volle Leben");
}

#[test]
fn fuer_immer() {
    let mut s = mit("  boost air_jumps 1\n  boost speed +20\n  boost health +1");
    s.spieler(2).unwrap();
    still(&mut s, 1);
    for f in &s.f { assert_eq!((f.k.air_jumps, f.k.speed, f.k.health), (1.0, 120.0, 4.0)); }
    assert_eq!(s.f[0].leben, 2, "das neue Leben ist gleich da");
    s.wieder().unwrap();
    assert_eq!((s.f[0].k.speed, s.f[0].leben), (120.0, 4));
    // Ueber die Grenze hinaus geht es nicht.
    let mut s = mit("  boost speed -900");
    still(&mut s, 1);
    assert_eq!(s.f[0].k.speed, 0.0);
}

#[test]
fn auf_zeit() {
    let mut s = mit("  boost speed +50 1000\n  back 100");
    still(&mut s, 1);
    assert_eq!((s.f[0].k.speed, s.kraft_noch("speed")), (150.0, 120));
    // Kommt jemand dazu, wirkt es auch bei ihm, und nur so lange.
    s.spieler(2).unwrap();
    assert_eq!(s.f[1].k.speed, 150.0);
    // Im Spielstand steht, was sie ohne kann.
    assert_eq!((s.grundwert(0, "speed"), s.grundwert(1, "speed")), (Some(100.0), Some(100.0)));
    assert!(!s.sichern().contains("speed"), "{}", s.sichern());
    let m = still(&mut s, 119);
    assert!(s.f[0].k.speed == 150.0 && !m.contains(&"fade"));
    let m = still(&mut s, 1);
    assert_eq!((s.f[0].k.speed, s.f[1].k.speed, s.kraft_noch("speed")), (100.0, 100.0, 0));
    assert!(m.contains(&"fade"));
}

#[test]
fn wachsen_bis_zum_treffer() {
    let mut s = mit("  boost grow 10 hit");
    s.f[0].leben = 1;
    let h = s.f[0].h;
    still(&mut s, 2);
    assert_eq!((s.f[0].h, s.f[0].fuss(), s.kraft_noch("grow")), (h + 10, 32, -1));
    assert!(s.f[0].zustand != Zustand::Geduckt);
    // Der Treffer kostet die Groesse und kein Leben.
    assert!(s.verletzen(0, 5));
    let m = still(&mut s, 1);
    assert!(m.contains(&"hurt") && m.contains(&"fade") && !m.contains(&"dead"), "{m:?}");
    assert_eq!((s.f[0].h, s.f[0].leben, s.kraefte.len()), (h, 1, 0));
    assert!(!s.verletzen(0, 5), "und danach ist sie kurz sicher");
    still(&mut s, 130);
    assert!(s.verletzen(0, 5) && s.f[0].tot());
    assert!(!s.verletzen(0, 5));
}

#[test]
fn solange_sie_sicher_ist_bleibt_es() {
    let mut s = mit("  boost grow 10 hit\n  safe 1000");
    still(&mut s, 2);
    assert!(!s.verletzen(0, 1));
    assert_eq!((s.f[0].leben, s.kraefte.len()), (1, 1));
    // Und wer tot ist, steht davon nicht auf.
    (s.f[0].leben, s.f[0].sicher) = (0, 0.0);
    assert!(!s.verletzen(0, 1) && s.f[0].tot());
}

#[test]
fn auch_stacheln_nehmen_nur_die_groesse() {
    let mut s = spiel("hero\n  health 3\nitem i\n  boost grow 10 hit", ".......\n@i..^..\n#######");
    lauf(&mut s, 20, ein(1.0, 0.0, false));
    assert_eq!(s.kraefte.len(), 1);
    for _ in 0..200 { lauf(&mut s, 1, ein(1.0, 0.0, false)); if s.kraefte.is_empty() { break; } }
    assert_eq!((s.kraefte.len(), s.f[0].leben), (0, 3));
}

#[test]
fn unter_einer_decke_waechst_sie_erst_danach() {
    let mut s = spiel("item i\n  boost grow 20", "####....\n........\n@i......\n########");
    s.f[0].versetzen(24, 48);
    let h = s.f[0].h;
    still(&mut s, 5);
    assert_eq!((s.f[0].k.grow, s.f[0].h), (20.0, h));
    s.f[0].versetzen(100, 48);
    still(&mut s, 2);
    assert_eq!((s.f[0].h, s.f[0].fuss()), (h + 20, 48));
}

#[test]
fn zweimal_dauert_laenger() {
    let mut s = mit("  boost speed +50 1000\n  back 100");
    still(&mut s, 60);
    s.f[0].versetzen(90, 32);
    still(&mut s, 5);
    s.f[0].versetzen(40, 32);
    still(&mut s, 1);
    assert_eq!((s.f[0].k.speed, s.kraft_noch("speed")), (150.0, 120));
    // Was HOP_SET stellt, gilt auch danach.
    s.f[0].k.speed = 80.0;
    s.grundwert_setzen(0, "speed", 80.0);
    s.f[0].versetzen(90, 32);
    still(&mut s, 120);
    assert_eq!(s.f[0].k.speed, 80.0);
    // Und wer neu anfaengt, faengt ohne an.
    s.f[0].versetzen(40, 32);
    still(&mut s, 1);
    assert_eq!(s.f[0].k.speed, 130.0);
    s.wieder().unwrap();
    assert_eq!((s.f[0].k.speed, s.kraefte.len()), (80.0, 0));
    still(&mut s, 60);
    s.f[0].versetzen(40, 32);
    still(&mut s, 1);
    assert_eq!(s.f[0].k.speed, 130.0);
    let karte = s.karte.clone();
    s.starten(karte).unwrap();
    assert_eq!((s.f[0].k.speed, s.kraefte.len()), (80.0, 0));
}
