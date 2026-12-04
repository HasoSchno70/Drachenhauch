//! Plattformen, die fallen, sobald jemand daraufsteht.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

const KARTE: &str = "..........\n..@.......\n..p.......\n..........\n..........\n..........\n##########";

#[test]
fn sie_wartet_faellt_und_kommt_wieder() {
    let mut s = spiel("platform p\n  back 1000\n  falls 500", KARTE);
    let m = still(&mut s, 59);
    assert_eq!((s.w.dinge[0].y, s.w.dinge[0].an, m.contains(&"break")), (32, true, false));
    // Die Figur faehrt mit hinunter.
    still(&mut s, 20);
    let y = s.w.dinge[0].y;
    assert!(y > 40 && s.f[0].fuss() == y && s.f[0].boden, "{y} {}", s.f[0].fuss());
    let m = still(&mut s, 60);
    assert!(m.contains(&"break") && !m.contains(&"crush"), "{m:?}");
    assert_eq!((s.w.dinge[0].da, s.f[0].fuss()), (false, 96));
    // Nach einer Sekunde ist sie wieder da und wartet von vorn.
    still(&mut s, 120);
    assert_eq!((s.w.dinge[0].da, s.w.dinge[0].y, s.w.dinge[0].an), (true, 32, false));
    for _ in 0..200 { still(&mut s, 1); assert_eq!((s.w.dinge[0].y, s.w.dinge[0].da), (32, true), "niemand steht darauf"); }
}

#[test]
fn aus_dem_level_und_beim_neuanfang() {
    let mut s = spiel("platform p\n  falls 100\n  back 900000", "..........\n..@.......\n..p.......\n..........");
    let m = still(&mut s, 200);
    assert!(!s.w.dinge[0].da && m.contains(&"dead"), "{m:?}");
    s.start = (120, 32);
    s.wieder().unwrap();
    assert_eq!((s.w.dinge[0].da, s.w.dinge[0].y), (true, 32));
}

#[test]
fn sie_faehrt_bis_sie_faellt() {
    let mut s = spiel("platform p\n  move 64 0\n  time 1000\n  falls 500\n  back 500", "..........\n..@.......\n..p.......\n..........\n..........\n..........\n..........\n..........\n..........\n..........\n##########");
    still(&mut s, 59);
    let x = s.w.dinge[0].x;
    assert!(x > 60, "{x}");
    still(&mut s, 20);
    assert!((s.w.dinge[0].x - x).abs() <= 1 && s.w.dinge[0].y > 32);
    // Ein Sprung von ihr nimmt nichts von der alten Fahrt mit.
    let x = s.f[0].x;
    lauf(&mut s, 10, ein(0.0, 0.0, true));
    assert!(s.f[0].vy < 0.0 && s.f[0].x == x, "{} {x}", s.f[0].x);
    // Sie kommt dorthin zurueck, wo sie jetzt waere.
    let mut n = 0;
    while !s.w.dinge[0].da || s.w.dinge[0].y > 32 { still(&mut s, 1); n += 1; assert!(n < 900); }
    assert_eq!((s.w.dinge[0].x, s.w.dinge[0].y), s.w.ziel_der_platte(0));
}

#[test]
fn eine_entfernte_schiebt_niemanden() {
    let mut s = spiel("platform p\n  size 16 32\n  move 64 0\n  time 1000", "..........\n..........\n..p.@.....\n..........\n##########");
    s.entfernen(0);
    let x = s.f[0].x;
    still(&mut s, 120);
    assert_eq!(s.f[0].x, x);
}
