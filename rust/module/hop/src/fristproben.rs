//! Schalter, die nach einer Weile von selbst zurueckgehen.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

fn hin(s: &mut Spiel, x: i32) { assert!(s.versetzen(0, x, 32)); }

const KARTE: &str = "............\n.@..m...t...\n############";

#[test]
fn die_tuer_geht_wieder_zu() {
    let mut s = spiel("mark m\n  opens t 500\ndoor t\n  size 8 32", KARTE);
    still(&mut s, 5);
    hin(&mut s, 72);
    assert_eq!(still(&mut s, 2), ["enter", "switch", "door"]);
    hin(&mut s, 20);
    assert_eq!(still(&mut s, 50), [""; 0]);
    // Noch einmal darauf: die Zeit laeuft von vorn.
    hin(&mut s, 72);
    assert_eq!(still(&mut s, 2), ["enter", "switch"]);
    hin(&mut s, 20);
    assert_eq!(still(&mut s, 57), [""; 0]);
    assert!(s.w.dinge[0].an && s.w.dinge[1].offen);
    assert_eq!(still(&mut s, 3), ["switch", "door"]);
    assert!(!s.w.dinge[0].an && !s.w.dinge[1].offen);
    assert_eq!(still(&mut s, 200), [""; 0]);
}

#[test]
fn die_platte_haelt_noch_nach() {
    let mut s = spiel("mark m\n  holds t 500\ndoor t\n  size 8 32", KARTE);
    still(&mut s, 5);
    hin(&mut s, 72);
    assert_eq!(still(&mut s, 200), ["switch", "enter", "door"]);
    hin(&mut s, 20);
    assert_eq!(still(&mut s, 57), [""; 0]);
    assert_eq!(still(&mut s, 4), ["switch", "door"]);
    assert!(!s.w.dinge[0].an && !s.w.dinge[1].offen);
}

#[test]
fn ein_anderer_schalter_haelt_sie_offen() {
    let mut s = spiel("mark m\n  opens t\nmark n\n  holds t\nmark o\n  opens t 100\ndoor t\n  size 8 32", "............\n.@..m.n.o.t.\n############");
    still(&mut s, 5);
    for x in [72, 104, 20] { hin(&mut s, x); still(&mut s, 2); }
    assert!(s.w.dinge[3].offen && !s.w.dinge[1].an, "die Platte ist aus, der Hebel nicht");
    for x in [136, 20] { hin(&mut s, x); still(&mut s, 2); }
    still(&mut s, 100);
    assert!(s.w.dinge[3].offen && !s.w.dinge[2].an && !s.w.dinge[1].an);
}

#[test]
fn der_stand_haelt_ihn_nicht_fest() {
    let mut s = spiel("mark m\n  opens t 5000\ndoor t\n  size 8 32", KARTE);
    still(&mut s, 5);
    hin(&mut s, 72);
    still(&mut s, 2);
    let t = s.sichern();
    s.laden(&t).unwrap();
    still(&mut s, 3);
    assert!(!s.w.dinge[0].an && !s.w.dinge[1].offen);
}
