//! Schwung, Rollen, Aufladen und Schubfelder.

use crate::figur::Zustand;
use crate::proben::{ein, lauf, Z};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};

/// `s S z Z` sind flache Schraegen; Dinge tragen ihr Zeichen als Namen.
fn spiel(kopf: &str, karte: &str) -> Spiel {
    let mut q = format!("{kopf}\nlevel a\n  s = slope_up_low\n  S = slope_up_high\n  z = slope_down_high\n  Z = slope_down_low\n  B = bridge_up\n");
    for z in kopf.lines().filter(|z| !z.starts_with([' ', 'h'])) {
        let n = z.split(' ').nth(1).unwrap();
        q += &format!("  {n} = {n}\n");
    }
    q += "  map\n";
    for z in karte.split_whitespace() { q += &format!("    {z}\n"); }
    let k = lesen(&q, "t").unwrap();
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

/// Ein Hang nach rechts hinunter, `n` Kacheln, dann Ebene. Die Figur steht oben.
fn hang(kopf: &str, n: usize) -> Spiel {
    let mut k = format!(".@{}\n", ".".repeat(n + 60));
    for i in 0..n { k += &format!("{}\\{}\n", "#".repeat(2 + i), ".".repeat(n - 1 - i + 60)); }
    spiel(kopf, &(k + &"#".repeat(n + 62)))
}

fn schnellste(s: &mut Spiel, n: usize, x: f64, y: f64) -> f64 {
    let mut v: f64 = 0.0;
    for _ in 0..n { lauf(s, 1, ein(x, y, false)); v = v.max(s.f[0].vx.abs()); }
    v
}

#[test]
fn bergab_wird_sie_schneller_bergauf_langsamer() {
    // Ohne momentum aendert sich nichts.
    assert_eq!(schnellste(&mut hang("", 20), 400, 1.0, 0.0), 150.0);
    let mut s = hang("hero\n  momentum 320", 20);
    assert!((schnellste(&mut s, 200, 1.0, 0.0) - 320.0).abs() < 4.0);
    // Auf der Ebene behaelt sie es eine Weile, solange man in die Richtung haelt.
    while s.f[0].fuss() < 336 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    lauf(&mut s, 60, ein(1.0, 0.0, false));
    assert!(s.f[0].boden && s.f[0].vx > 200.0, "{}", s.f[0].vx);
    lauf(&mut s, 40, ein(0.0, 0.0, false));
    assert_eq!(s.f[0].vx, 0.0, "losgelassen bremst sie wie immer");
    // Steht sie am Hang, rutscht sie nicht.
    let mut s = hang("hero\n  momentum 320", 20);
    while s.f[0].x < 160 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    let x = s.f[0].x;
    lauf(&mut s, 100, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].x, s.f[0].zustand), (x, Zustand::Steht));
    // Bergauf laeuft sie langsamer.
    lauf(&mut s, 60, ein(-1.0, 0.0, false));
    assert!((-113.0..-100.0).contains(&s.f[0].vx), "{}", s.f[0].vx);
}

#[test]
fn am_ende_einer_schanze_fliegt_sie_weiter() {
    let karte = |a: &str| format!("{0}\n{0}\n{0}\n{0}\n{0}\n{0}\n.@..........{a}{1}\n############{1}", ".".repeat(40), ".".repeat(27));
    let hoch = |kopf: &str, a: &str, v: f64| {
        let mut s = spiel(kopf, &karte(a));
        lauf(&mut s, 5, ein(0.0, 0.0, false));
        while s.f[0].x < 160 { s.f[0].vx = v; lauf(&mut s, 1, ein(1.0, 0.0, false)); }
        let mut y = 999;
        for _ in 0..60 { lauf(&mut s, 1, ein(1.0, 0.0, false)); y = y.min(s.f[0].fuss()); }
        y
    };
    let schwung = "hero\n  momentum 400";
    assert!(hoch(schwung, "/", 300.0) < 70, "{}", hoch(schwung, "/", 300.0));
    // Im Laufschritt und ohne momentum geht es nur ueber die Kante.
    assert_eq!((hoch(schwung, "/", 150.0), hoch("", "/", 300.0)), (96, 96));
    // Auch ueber einen Gipfel, hinter dem es gleich wieder hinuntergeht.
    let gipfel = format!("/{}", "\\");
    assert!(hoch(schwung, &gipfel, 300.0) < 70 && hoch("", &gipfel, 300.0) > 90);
}

#[test]
fn runter_rollt_sie_ein() {
    let kopf = "hero\n  roll 12";
    let karte = format!(".@{}\n{}", ".".repeat(60), "#".repeat(62));
    let mut s = spiel(kopf, &karte);
    lauf(&mut s, 60, ein(1.0, 0.0, false));
    let m = lauf(&mut s, 2, ein(0.0, 1.0, false));
    assert_eq!((m, s.f[0].h, s.f[0].zustand), (vec!["roll"], 12, Zustand::Rollt));
    // Sie rollt von selbst weiter, und irgendwann steht sie auf.
    let x = s.f[0].x;
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert!(s.f[0].rollt && s.f[0].x - x > 40);
    lauf(&mut s, 200, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].h, s.f[0].rollt, s.f[0].zustand), (22, false, Zustand::Steht));
    // Ein Sprung rollt sie aus. Ohne `roll` und im Stehen geht es nicht.
    lauf(&mut s, 60, ein(1.0, 0.0, false));
    lauf(&mut s, 5, ein(1.0, 1.0, false));
    lauf(&mut s, 2, ein(1.0, 0.0, true));
    assert_eq!((s.f[0].h, s.f[0].rollt, s.f[0].boden), (22, false, false));
    for (kopf, n) in [("", 60), (kopf, 0)] {
        let mut s = spiel(kopf, &karte);
        lauf(&mut s, n, ein(1.0, 0.0, false));
        lauf(&mut s, 5, ein(0.0, 1.0, false));
        assert!(!s.f[0].rollt);
    }
    // Geduckt ist sie so klein wie immer.
    let mut s = spiel("hero
  roll 12
  duck 14", &karte);
    lauf(&mut s, 5, ein(0.0, 1.0, false));
    assert_eq!((s.f[0].h, s.f[0].zustand), (14, Zustand::Geduckt));
    // Einen Hang hinunter rollt sie immer schneller.
    let mut s = hang("hero\n  roll 12\n  momentum 320", 20);
    while !s.f[0].rollt { lauf(&mut s, 1, ein(0.5, 1.0, false)); }
    assert!(schnellste(&mut s, 200, 0.0, 0.0) > 300.0);
}

#[test]
fn rollend_besiegt_sie_gegner_und_bricht_bloecke() {
    let ende = |kopf: &str, runter: f64| {
        let rechts = if runter == 0.0 { 1.0 } else { 0.0 };
        let mut s = spiel(&format!("hero\n  roll 12\n  health 3\n{kopf}"), ".@......g....\n#############");
        lauf(&mut s, 50, ein(1.0, 0.0, false));
        let m = lauf(&mut s, 130, ein(rechts, runter, false));
        (m, s.f[0].leben, s.f[0].x)
    };
    assert_eq!(ende("enemy g\n  size 12 12", 1.0).0, ["roll", "hit", "kill"]);
    // Wer sich nicht treten laesst, tut auch so weh.
    let (m, leben, _) = ende("enemy g\n  size 12 12\n  stomp 0", 1.0);
    assert!(m.contains(&"hurt") && leben == 2, "{m:?}");
    // Ein Block mit hit bremst sie nicht, einer ohne schon.
    let (m, _, x) = ende("block g\n  size 16 16\n  hit", 1.0);
    assert!(m == ["roll", "break"] && x > 140, "{m:?} {x}");
    assert!(ende("block g\n  size 16 16\n  head", 1.0).2 < 120);
    assert!(ende("block g\n  size 16 16\n  hit", 0.0).2 < 120);
}

#[test]
fn aufladen_und_lossausen() {
    let karte = format!(".@{}\n{}", ".".repeat(90), "#".repeat(92));
    let los = |n: usize| {
        let mut s = spiel("hero\n  roll 12\n  spin 400", &karte);
        lauf(&mut s, 5, ein(0.0, 0.0, false));
        lauf(&mut s, 2, ein(0.0, 1.0, false));
        for _ in 0..n { lauf(&mut s, 3, ein(0.0, 1.0, true)); lauf(&mut s, 3, ein(0.0, 1.0, false)); }
        assert_eq!((s.f[0].x, s.f[0].zustand), (18, Zustand::Spannt));
        lauf(&mut s, 60, ein(0.0, 1.0, false));
        let m = lauf(&mut s, 1, ein(0.0, 0.0, false));
        assert_eq!((m, s.f[0].h), (vec!["roll"], 12));
        s.f[0].vx
    };
    assert!((los(1) - 268.0).abs() < 2.0 && (los(3) - 400.0).abs() < 2.0 && (los(9) - 400.0).abs() < 2.0, "{} {}", los(1), los(3));
    // Durch ein Brett faellt sie mit denselben Tasten weiter hindurch.
    let mut s = spiel("hero\n  roll 12\n  spin 400", "....\n.@..\n====\n....\n....\n####");
    lauf(&mut s, 5, ein(0.0, 1.0, false));
    lauf(&mut s, 60, ein(0.0, 1.0, true));
    assert_eq!(s.f[0].fuss(), 80);
}

#[test]
fn unter_einer_decke_bleibt_sie_klein() {
    let mut s = spiel("hero\n  roll 12", "...................\n.@.................\n.......############\n...................\n###################");
    s.f[0].versetzen(24, 64);
    lauf(&mut s, 40, ein(1.0, 0.0, false));
    lauf(&mut s, 3, ein(0.0, 1.0, false));
    lauf(&mut s, 400, ein(0.0, 0.0, false));
    assert!(s.f[0].mitte() > 120, "{}", s.f[0].mitte());
    assert_eq!((s.f[0].h, s.f[0].rollt, s.f[0].zustand), (12, false, Zustand::Geduckt));
}

fn lauf_still(s: &mut Spiel) {
    s.f[0].eingeben(ein(1.0, 0.0, false));
    s.schritt(1.0 / 120.0);
}

#[test]
fn schubfeld_und_schraege_feder() {
    let karte = format!("{0}\n{0}\n{0}\n.@..m{1}\n{2}", ".".repeat(60), ".".repeat(55), "#".repeat(60));
    let mut s = spiel("hero\n  momentum 400\nmark m\n  launch 380", &karte);
    let m = lauf(&mut s, 45, ein(1.0, 0.0, false));
    assert!(m == ["spring"] && s.f[0].boden && s.f[0].vx > 330.0, "{m:?} {}", s.f[0].vx);
    // Auch ohne momentum traegt es sie erst einmal.
    let mut s = spiel("mark m
  launch 380", &karte);
    while s.warten.is_empty() { lauf_still(&mut s); }
    for _ in 0..20 { lauf_still(&mut s); }
    assert!(s.f[0].vx > 320.0, "{}", s.f[0].vx);
    // Wer schneller ist, wird nicht gebremst; von der anderen Seite dreht es ihn um.
    for (v, soll) in [(600.0, 560.0..601.0), (-300.0, 370.0..381.0)] {
        let mut s = spiel("hero\n  momentum 400\nmark m\n  launch 380", &karte);
        s.f[0].versetzen(if v > 0.0 { 50 } else { 90 }, 64);
        lauf(&mut s, 2, ein(0.0, 0.0, false));
        while s.warten.is_empty() { s.f[0].vx = v; s.schritt(1.0 / 120.0); }
        assert!(soll.contains(&s.f[0].vx), "{v} {}", s.f[0].vx);
    }
    // Schraeg nach oben, rueckwaerts.
    let mut s = spiel("mark m\n  launch -200 -260", &karte);
    while s.f[0].vy >= 0.0 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    assert_eq!((s.f[0].vx, s.f[0].vy, s.f[0].blick, s.f[0].boden), (-200.0, -260.0, -1, false));
}

#[test]
fn ein_geist_rollt_geduckt() {
    let mut s = hang("hero\n  roll 12\n  momentum 320", 20);
    while !s.f[0].rollt { lauf(&mut s, 1, ein(0.5, 1.0, false)); }
    lauf(&mut s, 20, ein(0.0, 0.0, false));
    let t = s.spur.as_ref().unwrap().text("a");
    s.geister.push(crate::spur::Spur::aus(&t).unwrap().0);
    assert_eq!(s.geist(0).1, Some(Zustand::Geduckt));
}

/// Schnell durch wirre Level: sie steckt nie in einer Wand, und derselbe Lauf
/// gibt dasselbe.
#[test]
fn auch_schnell_nie_in_einer_wand() {
    let einmal = |saat: u64| {
        let mut z = Z(saat);
        let mut karte = String::new();
        for y in 0..10 {
            for x in 0..40 {
                karte.push(if (x, y) == (2, 2) { '@' } else if x < 5 && y < 4 { '.' } else {
                    match z.n(30) { 0..=3 => '#', 4..=6 => '/', 7..=9 => '\\', 10 => 's', 11 => 'S', 12 => 'z', 13 => 'Z', 14 => 'B', 15 => 'm', 16 => 'n', 17 => 'b', 18 => 'g', _ => '.' }
                });
            }
            karte.push('\n');
        }
        karte += &"#".repeat(40);
        let kopf = "hero\n  momentum 500\n  roll 10\n  spin 700\n  duck 14\n  health 999999\n  safe 0\nmark m\n  launch 600 -300\nmark n\n  launch -700\nblock b\n  hit\n  back 900\nenemy g\n  size 10 10\n  walk\n  back 500";
        let mut s = spiel(kopf, &karte);
        for i in 0..6000 {
            if z.n(14) == 0 { s.f[0].eingeben(ein(z.n(3) as f64 - 1.0, z.n(3) as f64 - 1.0, z.n(3) == 0)); }
            s.schritt(1.0 / 120.0);
            let f = &s.f[0];
            assert!(f.tot() || !s.w.fest(f.x, f.y, f.w, f.h), "Saat {saat} Schritt {i} {f:?}");
            if f.tot() && s.wieder().is_err() { break; }
        }
        format!("{:?}", s.f)
    };
    for saat in 1..80 { einmal(saat * 104_729); }
    assert_eq!(einmal(77), einmal(77));
}
