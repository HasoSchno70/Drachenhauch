//! Proben zu den Seilen (`seil.rs`).

use crate::figur::{Eingabe, Zustand};
use crate::kampf::spiel;
use crate::proben::{ein, lauf, Z};
use crate::spiel::Spiel;

/// Ein Seil von 64 Pixeln ueber einer Grube; die Figur steht links am Rand.
const GRUBE: &str = "......r........\n...............\n...............\n...............\n.@.............\n####.......####\n####.......####\n####^^^^^^^####";

fn grube() -> Spiel { spiel("rope r\n  length 64", GRUBE) }

/// Anlauf, Sprung und Griff: danach haengt sie am Seil.
fn am_seil(s: &mut Spiel) {
    lauf(s, 24, ein(1.0, 0.0, false));
    for _ in 0..90 {
        lauf(s, 1, ein(1.0, 0.0, true));
        if s.f[0].seil.is_some() { return; }
    }
    panic!("kein Seil erreicht: {:?}", (s.f[0].x, s.f[0].y));
}

/// Wie hoch das Seil ueber seiner Ruhe steht, samt dem Schwung, in Pixeln.
fn kraft(s: &Spiel) -> f64 {
    let d = &s.w.dinge[0];
    -d.r.1 + (d.v.0 * d.v.0 + d.v.1 * d.v.1) / 1800.0
}

#[test]
fn ueber_die_grube() {
    let mut s = grube();
    am_seil(&mut s);
    assert_eq!((s.f[0].zustand, s.f[0].boden), (Zustand::Schwingt, false));
    // Mitschwingen und im Aufwaertsschwung nach rechts abspringen.
    for _ in 0..400 {
        let v = s.w.dinge[0].v;
        if v.0 > 60.0 && s.w.dinge[0].r.0 > 25.0 { break; }
        lauf(&mut s, 1, ein(v.0.signum(), 0.0, false));
    }
    lauf(&mut s, 1, ein(1.0, 0.0, true));
    assert_eq!((s.f[0].seil, s.f[0].zustand), (None, Zustand::Springt));
    assert!(s.f[0].vx > 25.0, "{}", s.f[0].vx);
    lauf(&mut s, 120, ein(1.0, 0.0, true));
    assert!(s.f[0].boden && !s.f[0].tot() && s.f[0].x >= 11 * 16 - 10, "{:?}", (s.f[0].x, s.f[0].y));
}

#[test]
fn schwingt_allein_aus_und_nie_von_selbst_hoeher() {
    let mut s = grube();
    am_seil(&mut s);
    let mut vorher = kraft(&s);
    assert!(vorher > 2.0, "{vorher}");
    for _ in 0..20 {
        lauf(&mut s, 120, ein(0.0, 0.0, false));
        let jetzt = kraft(&s);
        assert!(s.f[0].seil.is_some() && jetzt < vorher, "{jetzt} {vorher}");
        vorher = jetzt;
    }
    // Fangen alle von vorn an, haengt es gleich still.
    assert_ne!(s.w.dinge[0].r, (0.0, 0.0));
    let mut t = grube();
    am_seil(&mut t);
    t.wieder().unwrap();
    assert_eq!((t.f[0].seil, t.w.dinge[0].r, t.w.dinge[0].v), (None, (0.0, 0.0), (0.0, 0.0)));
    // Losgelassen pendelt es aus.
    lauf(&mut s, 1, ein(0.0, 1.0, true));
    assert_eq!(s.f[0].seil, None);
    lauf(&mut s, 1200, ein(0.0, 1.0, false));
    assert_eq!((s.w.dinge[0].r, s.w.dinge[0].v), ((0.0, 0.0), (0.0, 0.0)));
}

#[test]
fn schwung_holen_hat_eine_grenze() {
    let mut s = spiel("rope r\n  length 64", "...............\n...............\n.......r.......\n...............\n...............\n.......@.......\n...............\n...............\n...............\n###############");
    lauf(&mut s, 1, ein(0.0, 0.0, false));
    assert!(s.f[0].seil.is_some());
    let mut weit: f64 = 0.0;
    for _ in 0..6000 {
        let v = s.w.dinge[0].v.0;
        lauf(&mut s, 1, ein(if v < 0.0 { -1.0 } else { 1.0 }, 0.0, false));
        let d = &s.w.dinge[0];
        weit = weit.max(d.r.0.abs());
        let l = (d.r.0 * d.r.0 + (d.r.1 + 64.0) * (d.r.1 + 64.0)).sqrt();
        assert!((l - 64.0).abs() < 1e-6 && d.r.1 + 64.0 > 8.0, "{:?}", d.r);
    }
    assert!(weit > 45.0 && s.f[0].seil.is_some(), "{weit}");
}

#[test]
fn klettern_und_loslassen() {
    let mut s = grube();
    am_seil(&mut s);
    lauf(&mut s, 400, ein(0.0, -1.0, false));
    assert_eq!(s.f[0].seil.unwrap().1, crate::seil::OBEN);
    lauf(&mut s, 20, ein(0.0, 1.0, false));
    assert!(s.f[0].seil.unwrap().1 > crate::seil::OBEN + 5.0);
    lauf(&mut s, 400, ein(0.0, 1.0, false));
    assert_eq!(s.f[0].seil.unwrap().1, 64.0);
    // Runter und springen laesst los, ohne zu springen; gleich wieder greifen geht nicht.
    let y = s.f[0].y;
    lauf(&mut s, 1, ein(0.0, 1.0, true));
    lauf(&mut s, 10, ein(0.0, 0.0, false));
    assert!(s.f[0].seil.is_none() && s.f[0].y > y, "{y} {}", s.f[0].y);
}

#[test]
fn eine_wand_haelt_auf_und_der_boden_auch() {
    // Rechts eine Wand: sie schwingt dagegen, steckt nie darin und haengt weiter.
    let mut s = spiel("rope r\n  length 64", "....r#.....\n.....#.....\n.....#.....\n....@#.....\n.....#.....\n.....#.....\n.....#.....\n###########");
    lauf(&mut s, 5, ein(0.0, 0.0, false));
    assert!(s.f[0].seil.is_some());
    let mut an = 0;
    for _ in 0..1200 {
        lauf(&mut s, 1, ein(1.0, 0.0, false));
        let f = &s.f[0];
        assert!(!s.w.fest(f.x, f.y, f.w, f.h) && f.seil.is_some());
        an = an.max(f.x + f.w);
        // Auch das Seil bleibt bei ihren Haenden.
        let (d, teil) = (&s.w.dinge[0], f.seil.unwrap().1 / 64.0);
        let x = d.haken().0 + d.r.0 * teil - f.mitte() as f64;
        assert!(x.abs() < 3.0, "{x}");
    }
    assert_eq!(an, 80);
    // Reicht das Seil bis zum Boden, steigt sie unten ab.
    let mut s = spiel("rope r\n  length 64", "....r......\n...........\n....@......\n...........\n...........\n###########");
    lauf(&mut s, 5, ein(0.0, 0.0, false));
    assert!(s.f[0].seil.is_some());
    lauf(&mut s, 300, ein(0.0, 1.0, false));
    assert!(s.f[0].seil.is_none() && s.f[0].boden);
}

#[test]
fn knapp_ueber_dem_haken_greift_sie_hinunter() {
    for (hoch, ja) in [(0, true), (9, true), (16, false), (-10, true), (-26, false)] {
        let mut s = spiel("rope r\n  length 16", ".........\n.........\n....r....\n.........\n.........\n.........\n@........\n#########");
        // Hoechstens 10 unter dem Haken haelt sie sich fest.
        let h = s.f[0].h;
        s.f[0].versetzen(72, 32 + crate::seil::OBEN as i32 - hoch + h);
        (s.f[0].vx, s.f[0].vy) = (0.0, 0.0);
        lauf(&mut s, 1, ein(0.0, 0.0, false));
        assert_eq!(s.f[0].seil.is_some(), ja, "{hoch}");
    }
}

#[test]
fn eins_fuer_jeden_und_wer_stirbt_laesst_los() {
    let mut s = grube();
    s.spieler(2).unwrap();
    am_seil(&mut s);
    let (x, y) = (104, s.f[0].fuss());
    s.f[1].versetzen(x, y);
    lauf(&mut s, 1, ein(0.0, 0.0, false));
    assert!(s.f[0].seil.is_some() && s.f[1].seil.is_none());
    s.f[0].sterben(&mut vec![]);
    s.f[1].versetzen(x, y);
    (s.f[1].vx, s.f[1].vy) = (0.0, 0.0);
    s.f[1].ein = Eingabe::default();
    lauf(&mut s, 2, ein(0.0, 0.0, false));
    assert!(s.f[0].seil.is_none() && s.f[1].seil.is_some());
    // Nimmt das Programm das Seil weg, faellt sie.
    s.entfernen(0);
    assert!(s.f[1].seil.is_none());
    lauf(&mut s, 5, ein(0.0, 0.0, false));
    assert_eq!(s.f[1].zustand, Zustand::Faellt);
}

#[test]
fn gleicher_lauf_gleiche_welt() {
    let spielen = || {
        let (mut s, mut z) = (grube(), Z(7));
        let mut spur = vec![];
        for _ in 0..4000 {
            let e = ein((z.n(5) as f64 - 1.0).min(1.0), z.n(3) as f64 - 1.0, z.n(3) > 0);
            lauf(&mut s, 12, e);
            if s.f[0].tot() { s.wieder().unwrap(); }
            let f = &s.f[0];
            assert!(!s.w.fest(f.x, f.y, f.w, f.h));
            spur.push((f.x, f.y, f.seil, s.w.dinge[0].r));
        }
        assert!(spur.iter().filter(|p| p.2.is_some()).count() > 100);
        spur
    };
    assert_eq!(spielen(), spielen());
}
