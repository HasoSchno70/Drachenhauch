//! Gleiten, Stampfen und Tore.

use crate::figur::Zustand;
use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

/// Sie steht 160 Pixel ueber dem Boden in der Luft.
fn hoch(kopf: &str) -> Spiel { spiel(kopf, &format!("{}..........\n##########", ".....@....\n..........\n..........\n..........\n..........\n..........\n..........\n..........\n..........\n..........\n")) }

#[test]
fn gleiten() {
    let fall = |kopf: &str, halten: bool| {
        let mut s = hoch(kopf);
        lauf(&mut s, 60, ein(0.0, 0.0, halten));
        (s.f[0].vy, s.f[0].zustand)
    };
    assert_eq!(fall("hero\n  glide 40", true), (40.0, Zustand::Gleitet));
    assert!(fall("hero\n  glide 40", false).0 > 200.0);
    assert!(fall("hero", true).0 > 200.0);
    // Schneller als sie faellt, gleitet sie nicht.
    assert_eq!(fall("hero\n  max_fall 50\n  glide 90", true).0, 50.0);
    // Faengt sie erst spaeter an, bremst sie sofort; steigen kann sie wie sonst.
    let mut s = hoch("hero\n  glide 40");
    still(&mut s, 60);
    lauf(&mut s, 1, ein(0.0, 0.0, true));
    assert_eq!(s.f[0].vy, 40.0);
}

#[test]
fn ein_geist_gleitet_und_stampft_als_fall() {
    let mut s = hoch("hero\n  glide 40\n  pound 100");
    lauf(&mut s, 60, ein(0.0, 0.0, true));
    assert_eq!(s.f[0].zustand, Zustand::Gleitet);
    let t = s.spur.as_ref().unwrap().text("a");
    s.geister.push(crate::spur::Spur::aus(&t).unwrap().0);
    assert_eq!(s.geist(0).1, Some(Zustand::Faellt));
}

#[test]
fn tore() {
    let karte = "..........\n@..t....t.\n##########";
    // Von selbst, und am anderen Ende geht es nicht gleich zurueck.
    let mut s = spiel("mark t\n  leads t", karte);
    let m = lauf(&mut s, 60, ein(1.0, 0.0, false));
    assert_eq!(m.iter().filter(|m| **m == "warp").count(), 1, "{m:?}");
    assert!(s.f[0].mitte() > 136, "{}", s.f[0].mitte());
    // Zurueck geht es, wenn sie wiederkommt.
    let m = lauf(&mut s, 60, ein(-1.0, 0.0, false));
    assert!(m.contains(&"warp") && s.f[0].mitte() < 60, "{m:?} {}", s.f[0].mitte());
    // Mit Taste: erst wenn sie dort steht und drueckt, und je Druck einmal.
    let mut s = spiel("mark t\n  leads t up", karte);
    let m = lauf(&mut s, 30, ein(1.0, 0.0, false));
    assert!(!m.contains(&"warp"));
    s.f[0].versetzen(56, 32);
    still(&mut s, 30);
    let m = lauf(&mut s, 60, ein(0.0, -1.0, false));
    assert_eq!((m.iter().filter(|m| **m == "warp").count(), s.f[0].mitte()), (1, 136), "{m:?}");
    still(&mut s, 2);
    lauf(&mut s, 2, ein(0.0, -1.0, false));
    assert_eq!(s.f[0].mitte(), 56);
    still(&mut s, 2);
    let m = lauf(&mut s, 2, ein(0.0, 1.0, false));
    assert!(!m.contains(&"warp"));
    // In die andere Richtung, zu einer Marke, die selbst meldet.
    let mut s = spiel("mark t\n  leads z down\nmark z\n  checkpoint", "..........\n@..t....z.\n##########");
    s.f[0].versetzen(56, 32);
    still(&mut s, 30);
    let m = lauf(&mut s, 5, ein(0.0, 1.0, false));
    assert!(m.contains(&"warp") && m.contains(&"checkpoint"), "{m:?}");
    // Fuehrt es ins Leere oder in eine Wand, bleibt sie, wo sie ist.
    for wand in [false, true] {
        let mut s = spiel("mark t\n  leads t", if wand { "......\n@..t.t\n######" } else { "......\n@..t..\n######" });
        if wand { s.w.kacheln[11].art = crate::welt::Art::Fest; }
        let m = lauf(&mut s, 40, ein(1.0, 0.0, false));
        assert!(m.contains(&"enter") && !m.contains(&"warp"), "{m:?}");
    }
}

#[test]
fn stampfen() {
    let mut s = hoch("hero\n  pound 500");
    still(&mut s, 30);
    let x = s.f[0].x;
    let m = lauf(&mut s, 10, ein(1.0, 1.0, false));
    assert_eq!((s.f[0].vy, s.f[0].zustand, s.f[0].x), (500.0, Zustand::Stampft, x));
    assert!(!m.contains(&"pound"));
    let m = lauf(&mut s, 60, ein(0.0, 1.0, false));
    assert_eq!(m, ["land", "pound"]);
    assert!(s.f[0].boden);
    // Wer Runter schon am Boden hielt, stampft nicht, sobald er springt.
    lauf(&mut s, 3, ein(0.0, 0.0, false));
    lauf(&mut s, 2, ein(0.0, 1.0, false));
    let m = lauf(&mut s, 100, ein(0.0, 1.0, true));
    assert!(m.contains(&"jump") && !m.contains(&"pound"), "{m:?}");
    // Ohne pound faellt sie wie sonst.
    let mut s = hoch("");
    still(&mut s, 30);
    let m = lauf(&mut s, 120, ein(0.0, 1.0, false));
    assert_eq!(m, ["land"]);
}

#[test]
fn stampfen_bricht_bloecke() {
    for (wie, bricht) in [("hit", true), ("head", false)] {
        let mut s = spiel(&format!("hero\n  pound 500\nblock b\n  {wie}"), "...@...\n.......\n.......\n...b...\n.......\n#######");
        still(&mut s, 20);
        let m = lauf(&mut s, 30, ein(0.0, 1.0, false));
        assert_eq!(m.contains(&"break"), bricht, "{m:?}");
        still(&mut s, 60);
        assert_eq!(s.f[0].fuss() == 80, bricht);
    }
    // Vom Kopf eines Gegners prallt sie auch dabei ab.
    let mut s = spiel("hero\n  pound 500\nenemy g", "...@...\n.......\n.......\n...g...\n#######");
    let mut m = still(&mut s, 5);
    m.extend(lauf(&mut s, 20, ein(0.0, 1.0, false)));
    assert!(m.contains(&"stomp") && !m.contains(&"pound") && s.f[0].vy < 0.0, "{m:?} {}", s.f[0].vy);
}
