//! Die Figur schiesst.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::lesen;

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

const FELD: &str = "............\n@......g....\n############";
const DINGE: &str = "shot f\n  friendly\n  size 4 4\nenemy g";

#[test]
fn ein_schuss_trifft_und_die_pause_gilt() {
    let mut s = spiel(&format!("hero\n  shoot f 500\n{DINGE}"), FELD);
    still(&mut s, 5);
    assert_eq!(s.schuesse(), None);
    let i = s.schiessen(0).unwrap();
    assert!(s.w.dinge[i].v.0 > 0.0);
    assert_eq!(s.schiessen(0), None, "sie laedt noch");
    let m = still(&mut s, 58);
    assert_eq!(m[0], "shoot");
    assert_eq!(s.schiessen(0), None);
    still(&mut s, 3);
    s.f[0].blick = -1;
    let i = s.schiessen(0).unwrap();
    assert!(s.w.dinge[i].v.0 < 0.0, "nach hinten gedreht");
    let m = [m, still(&mut s, 60)].concat();
    assert!(m.contains(&"hit") && m.contains(&"kill") && !m.contains(&"hurt"), "{m:?}");
}

#[test]
fn er_kostet_und_der_vorrat_geht_aus() {
    let mut s = spiel(&format!("hero\n  shoot f 0 Glut\nitem k\n  gives glut 2\n{DINGE}"), FELD);
    still(&mut s, 5);
    assert_eq!((s.schuesse(), s.schiessen(0)), (Some(0), None));
    s.zaehler.insert("glut".into(), 2);
    assert!(s.schiessen(0).is_some() && s.schiessen(0).is_some());
    assert_eq!((s.schuesse(), s.schiessen(0)), (Some(0), None));
    assert_eq!(s.zaehler["glut"], 0);
}

#[test]
fn tot_oder_mit_vollen_haenden_nicht() {
    let mut s = spiel(&format!("hero\n  shoot f 0\ncrate k\n{DINGE}"), "............\n@.k....g....\n############");
    still(&mut s, 5);
    s.f[0].versetzen(24, 32);
    still(&mut s, 2);
    assert!(s.heben(0).is_some());
    assert_eq!(s.schiessen(0), None);
    s.f[0].abladen();
    assert!(s.schiessen(0).is_some());
    s.f[0].leben = 0;
    assert_eq!(s.schiessen(0), None);
}

#[test]
fn fehler_in_der_datei() {
    let f = |t: &str| lesen(t, "a").err().unwrap_or_default();
    assert_eq!(f("hero\n  shoot f 100\nshot f"), "a:2: f braucht friendly, sonst trifft er die Figur");
    assert_eq!(f("hero\n  shoot f 100\nitem f"), "a:2: f steht hier fuer ein Ding der Art shot");
    assert_eq!(f("hero\n  shoot"), "a:2: shoot: es fehlt ein Name");
}
