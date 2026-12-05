//! Plattformen, die im Wechsel fest und durchlaessig sind.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::welt::Takt;

fn still(s: &mut Spiel, n: usize) { lauf(s, n, ein(0.0, 0.0, false)); }

const UEBER: &str = "..........\n..@.......\n..p.......\n..........\n..........\n##########";
const IN: &str = "..........\n..........\n..........\n@.p.......\n##########";

#[test]
fn der_takt_laeuft_nach_der_uhr() {
    let t = Takt { fest: 10, weg: 5, ab: 0 };
    assert_eq!([0, 9, 10, 14, 15].map(|n| t.stand(n)), [(false, 10), (false, 1), (true, 5), (true, 1), (false, 10)]);
    // Versetzt faengt sie mit dem Ende des Takts davor an.
    let t = Takt { ab: 5, ..t };
    assert_eq!([0, 4, 5].map(|n| t.stand(n)), [(true, 5), (true, 1), (false, 10)]);
    assert_eq!(Takt { ab: 35, ..t }.stand(0), (true, 5));
}

#[test]
fn sie_traegt_und_laesst_fallen() {
    let mut s = spiel("platform p\n  blink 1000 500", UEBER);
    still(&mut s, 110);
    assert_eq!((s.f[0].fuss(), s.f[0].boden), (32, true));
    still(&mut s, 60);
    assert_eq!(s.f[0].fuss(), 80, "sie ist hindurchgefallen");
    assert!(s.w.dinge[0].offen && s.w.dinge[0].da);
    still(&mut s, 20);
    assert!(!s.w.dinge[0].offen);
    // Mit der dritten Zahl faengt sie offen an.
    let mut s = spiel("platform p\n  blink 500 500 500", UEBER);
    assert!(s.w.dinge[0].offen);
    still(&mut s, 59);
    assert!(s.w.dinge[0].offen);
    still(&mut s, 2);
    assert!(!s.w.dinge[0].offen);
    // Eine Zahl: beides gleich lang.
    let mut s = spiel("platform p\n  blink 500", UEBER);
    still(&mut s, 61);
    assert!(s.w.dinge[0].offen);
    still(&mut s, 57);
    assert!(s.w.dinge[0].offen);
    still(&mut s, 3);
    assert!(!s.w.dinge[0].offen);
}

#[test]
fn niemand_steckt_fest() {
    // Er steht mittendrin, wenn sie fest werden soll: sie wartet auf ihn.
    let mut s = spiel("platform p\n  size 32 16\n  blink 2000 500 500", IN);
    s.f[0].versetzen(48, 64);
    still(&mut s, 90);
    assert!(s.w.dinge[0].offen && !s.f[0].tot());
    lauf(&mut s, 40, ein(-1.0, 0.0, false));
    assert!(!s.w.dinge[0].offen && s.f[0].x + s.f[0].w <= 32, "{}", s.f[0].x);
    // Durch einen Steg kommt man sowieso.
    let mut s = spiel("platform p\n  size 32 16\n  bridge\n  blink 2000 500 500", IN);
    s.f[0].versetzen(48, 64);
    still(&mut s, 62);
    assert!(!s.w.dinge[0].offen);
}

#[test]
fn sie_faehrt_dabei() {
    // Fest nimmt sie mit, durchlaessig faehrt sie ohne ihn weiter.
    let mut s = spiel("platform p\n  move 64 0\n  time 1000\n  blink 500 5000", UEBER);
    still(&mut s, 50);
    let x = s.f[0].mitte();
    assert!(x > 60 && s.f[0].boden, "{x}");
    still(&mut s, 70);
    assert_eq!(s.w.dinge[0].x, 96);
    assert!(s.f[0].mitte() < 90 && s.f[0].fuss() == 80);
    // Und durch ihn hindurch, ohne ihn zu schieben.
    let mut s = spiel("platform p\n  size 16 32\n  move 64 0\n  time 1000\n  blink 10 5000", "..........\n..........\n..p.@.....\n..........\n##########");
    let x = s.f[0].mitte();
    still(&mut s, 120);
    assert_eq!((s.f[0].mitte(), s.w.dinge[0].x), (x, 96));
}
