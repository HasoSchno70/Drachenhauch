//! Flache und steile Schraegen.

use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};

fn spiel(kopf: &str, karte: &str) -> Spiel {
    let mut q = format!("{kopf}\nlevel a\n  1 = slope_up_flat1\n  2 = slope_up_flat2\n  3 = slope_up_flat3\n  4 = slope_up_flat4\n");
    q += "  5 = slope_down_flat4\n  6 = slope_down_flat3\n  7 = slope_down_flat2\n  8 = slope_down_flat1\n";
    q += "  s = steep_up_low\n  S = steep_up_high\n  z = steep_down_high\n  Z = steep_down_low\n  map\n";
    for z in karte.split_whitespace() { q += &format!("    {z}\n"); }
    let k = lesen(&q, "t").unwrap_or_else(|e| panic!("{e}\n{q}"));
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

/// Der Boden ist bei 96 (Zeile 6), eine Kachel hoeher bei 80.
const FLACH: &str = "....................\n....................\n....................\n....................\n....................\n@.......1234####5678\n####################";

#[test]
fn flach_hinauf_und_wieder_hinunter() {
    let mut s = spiel("hero", FLACH);
    let mut hoehen = vec![];
    for _ in 0..600 {
        lauf(&mut s, 1, ein(1.0, 0.0, false));
        if s.f[0].boden { hoehen.push((s.f[0].mitte(), s.f[0].fuss())); }
        if s.f[0].mitte() > 19 * 16 { break; }
    }
    // Sie kommt durch, ohne zu springen, und steigt dabei hoechstens ein Pixel je Pixel.
    assert!(s.f[0].mitte() > 19 * 16, "{:?}", s.f[0].mitte());
    assert!(hoehen.iter().any(|&(_, y)| y == 80), "{hoehen:?}");
    assert!(hoehen.windows(2).all(|p| (p[1].1 - p[0].1).abs() <= (p[1].0 - p[0].0).abs().max(1)), "{hoehen:?}");
    // Halb oben auf der Rampe steht sie halb so hoch.
    let mitte = hoehen.iter().min_by_key(|&&(x, _)| (x - 10 * 16).abs()).unwrap().1;
    assert!((86..=90).contains(&mitte), "{mitte}");
}

/// Eine steile Rampe ueber zwei Kacheln bei x 160..176, oben eine Ebene.
const STEIL: &str = "....................\n....................\n....................\n....................\n..........S#########\n@.........s#########\n####################";

#[test]
fn steil_kommt_man_nicht_hinauf_und_rutscht_hinunter() {
    let mut s = spiel("hero", STEIL);
    let mut am_weitesten = 0;
    for _ in 0..360 {
        lauf(&mut s, 1, ein(1.0, 0.0, false));
        am_weitesten = am_weitesten.max(s.f[0].x + s.f[0].w);
        assert!(s.f[0].fuss() > 72, "{}", s.f[0].fuss());
    }
    assert!(am_weitesten < 170, "{am_weitesten}");
    // Oben auf die Rampe gesetzt, rutscht sie bis unten.
    assert!(s.versetzen(0, 164, 66));
    lauf(&mut s, 240, ein(0.0, 0.0, false));
    assert_eq!(s.f[0].fuss(), 96);
    assert!(s.f[0].x + s.f[0].w <= 166, "{}", s.f[0].x);
}

#[test]
fn steil_nach_rechts_hinunter_rutscht_nach_rechts() {
    let mut s = spiel("hero", "....................\n....................\n....................\n....................\n#########z..........\n#########Z.........@\n####################");
    assert!(s.versetzen(0, 156, 66));
    lauf(&mut s, 240, ein(0.0, 0.0, false));
    assert_eq!(s.f[0].fuss(), 96);
    assert!(s.f[0].x >= 160, "{}", s.f[0].x);
}

#[test]
fn mit_grip_haelt_sie_sich_auch_steil() {
    let mut s = spiel("hero\n  grip 1", STEIL);
    assert!(s.versetzen(0, 164, 66));
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    let fuss = s.f[0].fuss();
    lauf(&mut s, 240, ein(0.0, 0.0, false));
    assert!(fuss < 96 && s.f[0].fuss() == fuss && s.f[0].boden, "{fuss} {}", s.f[0].fuss());
}
