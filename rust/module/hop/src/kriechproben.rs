//! Gegner, die an Waenden und Decken kriechen.

use crate::kampf::spiel;
use crate::kriechen::{blick, winkel};
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::welt::{Art, Kachel};

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }
fn wo(s: &Spiel) -> (i32, i32, i64) { let d = &s.w.dinge[0]; (d.x, d.y, winkel(d.haftet)) }

/// Alle Seiten, an denen er in `n` Schritten war, in der Reihenfolge.
fn seiten(s: &mut Spiel, n: usize) -> Vec<i64> {
    let mut v = vec![wo(s).2];
    for _ in 0..n {
        still(s, 1);
        if v.last() != Some(&wo(s).2) { v.push(wo(s).2); }
    }
    v
}

#[test]
fn rund_um_einen_block() {
    let mut s = spiel("enemy g\n  size 10 10\n  speed 60\n  crawl", "..........\n....g.....\n...###....\n..........\n..........\n@.........\n##########");
    // Er faengt nach links an: links hinab, unten nach rechts, rechts hinauf.
    still(&mut s, 1);
    assert_eq!(wo(&s), (67, 22, 0));
    assert_eq!(seiten(&mut s, 345), [0, 270, 180, 90, 0]);
    let (mut oben, mut unten, mut links, mut rechts) = (999, 0, 999, 0);
    for _ in 0..600 {
        still(&mut s, 1);
        let d = &s.w.dinge[0];
        assert!(!s.w.fest(d.x, d.y, d.w, d.h));
        (oben, unten, links, rechts) = (oben.min(d.y), unten.max(d.y), links.min(d.x), rechts.max(d.x));
    }
    assert_eq!((oben, unten, links, rechts), (22, 48, 38, 96));
}

#[test]
fn in_einer_kammer_ringsum() {
    let mut s = spiel("enemy g\n  size 10 10\n  speed 60\n  crawl", "##########\n#........#\n#........#\n#....g..@#\n##########");
    assert_eq!(seiten(&mut s, 640), [0, 90, 180, 270, 0]);
}

#[test]
fn mit_edge_bleibt_er_auf_seiner_seite() {
    // an der Decke: zwischen der Wand links und der Kante rechts
    let mut s = spiel("enemy g\n  size 10 10\n  speed 60\n  crawl\n  edge", "#######...\n#..g......\n#.........\n#.........\n#........@\n##########");
    let (mut links, mut rechts) = (999, 0);
    for _ in 0..1200 {
        still(&mut s, 1);
        let (x, y, w) = wo(&s);
        assert_eq!((y, w), (16, 180));
        (links, rechts) = (links.min(x), rechts.max(x + 10));
    }
    // Die Kante ist bei 112; mit einem Pixel haelt er sich noch.
    assert_eq!((links, rechts), (16, 121));
}

#[test]
fn von_der_decke_auf_die_figur() {
    let bau = |mitte: &str| spiel(
        "hero\n  health 3\nenemy g\n  size 10 10\n  speed 60\n  crawl\n  chase 200",
        &format!("####################\n....g...............\n{mitte}\n....................\n..............@.....\n####################"),
    );
    let mut s = bau("....................");
    let m = still(&mut s, 400);
    assert!(m.contains(&"hurt"), "{m:?}");
    // Danach kriecht er am Boden weiter.
    assert_eq!(wo(&s).1, 70);
    // Ein Brett dazwischen: er wartet genau ueber ihr.
    let mut s = bau("............#####...");
    let m = still(&mut s, 600);
    assert!(!m.contains(&"hurt"), "{m:?}");
    let a = wo(&s);
    still(&mut s, 60);
    assert_eq!((a, a.2), (wo(&s), 180));
    assert!((a.0 + 5 - s.f[0].mitte()).abs() <= 3, "{a:?}");
}

#[test]
fn ein_treffer_wirft_ihn_herunter() {
    let mut s = spiel("enemy g\n  size 10 10\n  crawl\n  health 3", "##########\n....g.....\n..........\n..........\n@.........\n##########");
    still(&mut s, 10);
    assert_eq!(wo(&s).2, 180);
    assert!(s.treffen(0, 1, 1, Some("hit")));
    still(&mut s, 20);
    assert!(wo(&s).1 > 17 && wo(&s).2 == 0);
    still(&mut s, 120);
    assert_eq!((wo(&s).1, s.w.dinge[0].an), (70, false));
    // Faengt alles neu an, haengt er wieder oben.
    s.wieder().unwrap();
    still(&mut s, 1);
    assert_eq!((wo(&s).1, wo(&s).2), (16, 180));
}

#[test]
fn faehrt_mit_einer_plattform() {
    // Um eine fahrende Plattform herum, ohne sie zu verlieren.
    for bewegt in ["move 64 0", "move 0 48", "move 48 -24"] {
        let leer = "....................\n";
        let mut s = spiel(
            &format!("enemy g\n  size 8 8\n  speed 50\n  crawl\nplatform p\n  size 32 16\n  {bewegt}\n  time 1500"),
            &format!("{}......g.............\n.....p..............\n{}@...................\n####################", leer.repeat(4), leer.repeat(5)),
        );
        let mut v = vec![];
        for schritt in 0..3000 {
            still(&mut s, 1);
            assert!(!s.w.dinge[0].an, "{bewegt} {schritt}: er faellt");
            if !v.contains(&wo(&s).2) { v.push(wo(&s).2); }
        }
        assert_eq!(v.len(), 4, "{bewegt} {v:?}");
    }
}

#[test]
fn schraegen_und_der_rand_des_levels() {
    let mut s = spiel("enemy g\n  size 10 10\n  speed 60\n  crawl", "....................\n....................\n..........g.........\n......./####\\.......\n@...../######\\......\n####################");
    let (mut v, mut oben) = (vec![], 999);
    for _ in 0..4000 {
        still(&mut s, 1);
        let (_, y, w) = wo(&s);
        assert!(!s.w.dinge[0].an);
        oben = oben.min(y);
        if v.last() != Some(&w) { v.push(w); }
    }
    // Ueber den Huegel ohne Ecke, die Waende am Rand hinauf bis oben und wieder hinab.
    assert_eq!((oben, &v[..6]), (0, &[0, 90, 0, 270, 0, 90][..]), "{v:?}");
}

#[test]
fn ohne_halt_faellt_er() {
    let mut s = spiel("enemy g\n  size 10 10\n  crawl", "..........\n....#.....\n....g.....\n..........\n..........\n@.........\n##########");
    still(&mut s, 2);
    assert_eq!(wo(&s).2, 180);
    assert!(s.kachel_setzen(14, Kachel { art: Art::Leer, bild: 0 }));
    still(&mut s, 120);
    assert_eq!((wo(&s).1, wo(&s).2), (86, 0));
}

#[test]
fn an_der_ecke_wartet_wer_jagt() {
    // Die Figur steht jenseits der Kante; er schaut weiter zu ihr.
    let mut s = spiel("enemy g\n  size 10 10\n  speed 60\n  crawl\n  edge\n  chase 300", "##########..........\n#..g................\n#...................\n#...................\n#................@..\n####################");
    still(&mut s, 400);
    let x = wo(&s).0;
    for _ in 0..60 {
        still(&mut s, 1);
        let d = &s.w.dinge[0];
        assert_eq!((d.x, blick(d.leib.as_ref().unwrap(), d.haftet)), (x, 1));
    }
    assert_eq!(x, 159);
}

#[test]
fn eine_kachel_haelt_fester_als_eine_plattform() {
    let s = spiel("platform p\n  size 32 16\n  move 64 0", "..........\n..##p.....\n..........\n@.........\n##########");
    assert_eq!(s.w.mitnehmer((58, 31, 10, 10)), None);
    assert_eq!(s.w.mitnehmer((70, 31, 10, 10)), Some((70, 31)));
    assert_eq!(s.w.mitnehmer((70, 32, 10, 10)), None);
}

#[test]
fn im_panzer_haelt_ihn_keine_wand() {
    let mut s = spiel("hero\n  health 3\nenemy g\n  size 10 10\n  speed 20\n  crawl\n  shell 150 1000", "..........\n..........\n....#.....\n...g#.....\n....#.....\n....#.....\n@...#.....\n##########");
    still(&mut s, 2);
    assert_eq!((wo(&s).2, wo(&s).0), (270, 54));
    let (x, y, _) = wo(&s);
    s.f[0].versetzen(x - 2, y - 12);
    let m = still(&mut s, 30);
    assert!(m.contains(&"stomp"), "{m:?}");
    s.f[0].versetzen(8, 112);
    still(&mut s, 10);
    assert_eq!((s.w.dinge[0].panzer, wo(&s).2), (Some(0), 0));
    still(&mut s, 60);
    assert_eq!(wo(&s).1, 102);
    // Wacht er auf, kriecht er wieder.
    still(&mut s, 240);
    assert_eq!((s.w.dinge[0].panzer, s.w.dinge[0].an), (None, false));
}
