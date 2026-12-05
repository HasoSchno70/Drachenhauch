//! Gegner, die sich in ihren Panzer zurueckziehen, und was der anrichtet.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

/// Die Figur ist gerade auf `k` gesprungen, der in seinem Panzer liegt; sie steht
/// danach links davon.
fn platt(mehr: &str, karte: &str) -> Spiel {
    let mut s = spiel(&format!("hero\n  health 3\nenemy k\n  shell 180 1000{mehr}"), karte);
    let (x, y) = (s.w.dinge[0].x + 8, s.w.dinge[0].y);
    s.f[0].versetzen(x, y - 20);
    let m = still(&mut s, 30);
    assert!(m.contains(&"stomp") && !m.contains(&"kill"), "{m:?}");
    assert_eq!(s.w.dinge[0].panzer, Some(0));
    s.f[0].versetzen(x - 40, y + 16);
    still(&mut s, 2);
    s
}

const FELD: &str = "....................\n....................\n....................\n....................\n@.......k...........\n####################";

#[test]
fn liegen_und_aufwachen() {
    let mut s = platt("", FELD);
    let x = s.w.dinge[0].x;
    still(&mut s, 60);
    assert_eq!((s.w.dinge[0].panzer, s.w.dinge[0].x), (Some(0), x));
    still(&mut s, 60);
    assert_eq!(s.w.dinge[0].panzer, None);
    // Danach ist er wieder, was er war.
    assert_eq!(s.w.dinge[0].leib.as_ref().unwrap().k.speed, 40.0);
}

#[test]
fn treten_und_umwerfen() {
    let mut s = platt("\nenemy g", &FELD.replace("k......", "k.....g"));
    // Er liegt ganz rechts in ihrem Weg; sie laeuft dagegen.
    let mut m = vec![];
    for _ in 0..60 { m.extend(lauf(&mut s, 1, ein(1.0, 0.0, false))); if m.contains(&"kick") { break; } }
    assert_eq!((s.w.dinge[0].panzer, m.contains(&"hurt")), (Some(1), false), "{m:?}");
    let x = s.w.dinge[0].x;
    let m = still(&mut s, 60);
    assert!(m.contains(&"hit") && m.contains(&"kill") && !m.contains(&"hurt"), "{m:?}");
    assert!((85..=95).contains(&(s.w.dinge[0].x - x)), "{}", s.w.dinge[0].x - x);
    assert!(!s.w.dinge[1].da && s.w.dinge[0].da);
    // An der Wand kehrt er um, und dann tut er ihr weh.
    let m = still(&mut s, 200);
    assert!(m.contains(&"hurt"), "{m:?}");
    assert_eq!((s.w.dinge[0].panzer, s.f[0].leben), (Some(-1), 2));
}

#[test]
fn zwischen_zwei_waenden_bleibt_er_liegen() {
    const ENG: &str = "....................\n....................\n....................\n....................\n@...#...k...#.......\n####################";
    let drei = |mehr: &str, n: usize| {
        let mut s = platt(mehr, ENG);
        s.f[0].versetzen(8, 80);
        (s.w.dinge[0].panzer, s.w.dinge[0].lade) = (Some(1), 0);
        let mut um = vec![1];
        for _ in 0..n {
            still(&mut s, 1);
            let r = s.w.dinge[0].panzer.unwrap_or(9);
            if um.last() != Some(&r) { um.push(r); }
        }
        (um, s)
    };
    let (um, s) = drei("", 200);
    assert_eq!(um, [1, -1, 1, 0], "zweimal kehrt er um");
    assert!(s.w.dinge[0].x > 160, "an der dritten Wand");
    // Danach wacht er auf.
    assert_eq!(drei("", 330).0, [1, -1, 1, 0, 9]);
    assert_eq!(drei("\n  shell 180 5000 0", 200).0, [1, 0]);
    assert_eq!(drei("\n  shell 180 5000 1", 200).0, [1, -1, 0]);
}

#[test]
fn ein_tritt_haelt_ihn_an() {
    let mut s = platt("", FELD);
    (s.w.dinge[0].panzer, s.w.dinge[0].lade) = (Some(1), 0);
    still(&mut s, 10);
    let (x, y) = (s.w.dinge[0].x + 8, s.w.dinge[0].y);
    s.f[0].versetzen(x + 10, y - 6);
    let m = still(&mut s, 12);
    assert!(m.contains(&"stomp") && s.f[0].vy < 0.0, "{m:?}");
    assert_eq!((s.w.dinge[0].panzer, s.f[0].leben), (Some(0), 3));
    // Auf einen, der liegt, gesprungen: er rutscht von ihr weg.
    still(&mut s, 200);
    let mut s = platt("", FELD);
    let (x, y) = (s.w.dinge[0].x + 8, s.w.dinge[0].y);
    s.f[0].versetzen(x + 4, y - 20);
    let m = still(&mut s, 30);
    assert!(m.contains(&"kick") && !m.contains(&"hurt"), "{m:?}");
    assert_eq!(s.w.dinge[0].panzer, Some(-1));
}

#[test]
fn wer_noch_darin_steckt() {
    // Tief getroffen: der Tritt, der ihn hineinschickt, tritt ihn nicht gleich weg.
    let mut s = spiel("enemy k\n  shell 180", FELD);
    let (x, y) = (s.w.dinge[0].x + 8, s.w.dinge[0].y);
    s.f[0].versetzen(x + 4, y + 6);
    s.f[0].vy = 60.0;
    let m = still(&mut s, 5);
    assert!(m.contains(&"stomp") && !m.contains(&"kick"), "{m:?}");
    // Von hinten eingeholt tut er nichts.
    let mut s = platt("", FELD);
    (s.w.dinge[0].panzer, s.k.bauten[0].panzer) = (Some(1), Some((30.0, 600, 2)));
    let m = lauf(&mut s, 70, ein(1.0, 0.0, false));
    assert!(s.f[0].x + s.f[0].w > s.w.dinge[0].x && !m.contains(&"hurt"), "{m:?}");
}

#[test]
fn er_bricht_bloecke_und_faengt_neu_an() {
    let mut s = platt("\nblock b\n  hit", "....................\n....................\n....................\n....................\n@.......k...b.......\n####################");
    (s.w.dinge[0].panzer, s.w.dinge[0].lade) = (Some(1), 0);
    let m = still(&mut s, 60);
    assert!(m.contains(&"break") && s.w.dinge[0].panzer == Some(-1), "{m:?}");
    assert_eq!(s.w.dinge[0].lade, 0, "ein Block zaehlt nicht als Wand");
    s.wieder().unwrap();
    assert_eq!((s.w.dinge[0].panzer, s.w.dinge[0].x), (None, s.w.dinge[0].x0));
    // Wer fliegt, hat keinen.
    let mut s = spiel("enemy k\n  shell 100\n  fly", FELD);
    let (x, y) = (s.w.dinge[0].x + 8, s.w.dinge[0].y);
    s.f[0].versetzen(x, y - 20);
    let m = still(&mut s, 30);
    assert!(m.contains(&"kill"), "{m:?}");
}
