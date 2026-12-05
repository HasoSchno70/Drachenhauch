//! Gegner in Phasen, Schuesse als Faecher und gerufene Gegner.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::lesen;

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }
fn name(s: &Spiel, i: usize) -> &str { &s.k.bauten[s.w.dinge[i].bau].name }
fn leben(s: &Spiel, i: usize) -> i64 { s.w.dinge[i].leib.as_ref().unwrap().leben }

const FELD: &str = "....................\n....................\n....................\n....................\n@.......g...........\n####################";
/// Drei Phasen: g bis 4 Leben, m bis 2, dann z.
const DREI: &str = "hero\n  health 9\nenemy g\n  health 6\n  safe 0\n  drops o\n  phase m 4\nenemy m\n  size 24 30\n  safe 0\n  walk\n  phase z 2\nenemy z\n  size 10 10\n  safe 0\n  drops q\nitem o\nitem q";

#[test]
fn drei_phasen_und_der_tod() {
    let mut s = spiel(DREI, FELD);
    s.treffen(0, 1, 0, None);
    assert!(still(&mut s, 5).is_empty());
    assert_eq!((name(&s, 0), leben(&s, 0)), ("g", 5));
    s.treffen(0, 1, 0, None);
    let fuss = s.w.dinge[0].y + 16;
    s.phase(0);
    let d = &s.w.dinge[0];
    assert_eq!((name(&s, 0), leben(&s, 0), d.w, d.h, d.y + d.h), ("m", 4, 24, 30, fuss));
    assert_eq!(d.leib.as_ref().unwrap().k.health, 6.0);
    assert_eq!(still(&mut s, 2), ["phase"]);
    // Eine Sekunde lang trifft ihn nichts. Wer zwei auf einmal verliert, kommt
    // trotzdem dort an, wo er hingehoert.
    assert!(!s.treffen(0, 3, 0, None));
    still(&mut s, 120);
    assert!(s.treffen(0, 3, 0, None));
    assert_eq!(still(&mut s, 2), ["phase"]);
    assert_eq!((name(&s, 0), leben(&s, 0)), ("z", 1));
    still(&mut s, 120);
    // Was er hinterlaesst, steht bei dem, was er im Level ist.
    s.treffen(0, 1, 0, None);
    assert_eq!(still(&mut s, 1), ["kill"]);
    assert_eq!((name(&s, 0), s.w.dinge[0].da), ("g", false));
    let o = s.w.dinge.last().unwrap();
    assert_eq!((name(&s, s.w.dinge.len() - 1), o.da), ("o", true));
}

#[test]
fn eine_phase_wird_uebersprungen() {
    let mut s = spiel(DREI, FELD);
    s.treffen(0, 5, 0, None);
    assert_eq!(still(&mut s, 5), ["phase", "phase"]);
    assert_eq!((name(&s, 0), leben(&s, 0)), ("z", 1));
}

#[test]
fn wer_auf_ihm_federt_kommt_nicht_durch() {
    let mut s = spiel(&DREI.replace("  walk\n", ""), FELD);
    s.treffen(0, 2, 0, None);
    still(&mut s, 5);
    s.f[0].versetzen(s.w.dinge[0].x + 12, s.w.dinge[0].y - 10);
    let m = still(&mut s, 60);
    assert!(m.contains(&"stomp") && !m.contains(&"hurt"), "{m:?}");
    assert_eq!((leben(&s, 0), s.f[0].leben), (4, 9));
    still(&mut s, 300);
    assert!(leben(&s, 0) < 4);
}

#[test]
fn am_anfang_einer_phase_tut_er_auch_nichts() {
    let mut s = spiel("hero\n  health 9\nenemy g\n  health 2\n  safe 0\n  phase m 1\nenemy m\n  safe 0\n  speed 0\n  shell 100", FELD);
    s.treffen(0, 1, 0, None);
    still(&mut s, 2);
    let (x, fuss) = (s.w.dinge[0].x + 8, 80);
    s.f[0].versetzen(x, fuss);
    assert!(!still(&mut s, 100).contains(&"hurt"));
    assert!(still(&mut s, 30).contains(&"hurt"));
    // Ein Tritt schickt ihn dann noch nicht in seinen Panzer.
    let mut s = spiel("enemy g\n  health 2\n  safe 0\n  phase m 1\nenemy m\n  safe 0\n  shell 100", FELD);
    s.treffen(0, 1, 0, None);
    still(&mut s, 2);
    s.f[0].versetzen(s.w.dinge[0].x + 8, s.w.dinge[0].y - 10);
    let m = still(&mut s, 30);
    assert!(m.contains(&"stomp") && s.w.dinge[0].panzer.is_none(), "{m:?}");
}

#[test]
fn wo_es_zu_eng_ist_wartet_sie() {
    let eng = "....................\n....................\n....................\n.......###..........\n@......#g#..........\n####################";
    let mut s = spiel(DREI, eng);
    s.treffen(0, 2, 0, None);
    assert!(still(&mut s, 30).is_empty());
    assert_eq!(name(&s, 0), "g");
    for x in 7..10 { for y in 3..5 { s.w.kacheln[y * 20 + x] = crate::welt::Kachel::neu(crate::welt::Art::Leer, 0); } }
    assert_eq!(still(&mut s, 2), ["phase"]);
    assert_eq!(name(&s, 0), "m");
}

#[test]
fn von_vorn_und_im_stand() {
    let mut s = spiel(DREI, FELD);
    let (x, y) = (s.w.dinge[0].x, s.w.dinge[0].y);
    s.treffen(0, 2, 0, None);
    still(&mut s, 60);
    assert!(s.w.dinge[0].x != x && name(&s, 0) == "m");
    // Im Stand ist er unverletzt und an seinem Platz -- so wie jeder Gegner, der lebt.
    let stand = s.sichern();
    let mut n = Spiel::neu(s.k.clone());
    n.laden(&stand).unwrap();
    assert_eq!((name(&n, 0), leben(&n, 0)), ("g", 6));
    // Und tot bleibt er tot.
    s.wieder().unwrap();
    let d = &s.w.dinge[0];
    assert_eq!((name(&s, 0), leben(&s, 0), d.x, d.y, d.w, d.h), ("g", 6, x, y, 16, 16));
    s.treffen(0, 2, 0, None);
    still(&mut s, 150);
    s.treffen(0, 9, 0, None);
    n.laden(&s.sichern()).unwrap();
    assert!(!n.w.dinge[0].da);
}

#[test]
fn was_er_als_wert_hat_bleibt_im_stand() {
    let mut s = spiel(&DREI.replace("enemy g", "enemy g\n  ruf = 1"), FELD);
    s.w.dinge[0].werte.push(("ruf".into(), crate::sprache::W::Ganz(7)));
    s.treffen(0, 2, 0, None);
    still(&mut s, 60);
    let mut n = Spiel::neu(s.k.clone());
    n.laden(&s.sichern()).unwrap();
    assert_eq!(n.w.dinge[0].werte, [("ruf".to_string(), crate::sprache::W::Ganz(7))]);
}

#[test]
fn ein_flieger_findet_seine_bahn() {
    let mut s = spiel("hero\n  health 9\nenemy g\n  health 2\n  walk\n  speed 100\n  safe 0\n  phase f 1\nenemy f\n  fly\n  speed 100\n  move 0 -40", FELD);
    still(&mut s, 60);
    let x = s.w.dinge[0].x;
    assert!((s.w.dinge[0].x0 - x).abs() > 30);
    s.treffen(0, 1, 0, None);
    let mut vor = (x, s.w.dinge[0].y);
    for _ in 0..240 {
        still(&mut s, 1);
        let d = &s.w.dinge[0];
        assert!((d.x - vor.0).abs() <= 2 && (d.y - vor.1).abs() <= 2, "ein Sprung von {vor:?} nach {}, {}", d.x, d.y);
        vor = (d.x, d.y);
    }
    let d = &s.w.dinge[0];
    assert_eq!((name(&s, 0), d.x, d.an), ("f", d.x0, false));
    assert_eq!((d.x, d.y), s.w.ziel_der_platte(0));
}

#[test]
fn schuesse_als_faecher() {
    let mut s = spiel("hero\n  health 9\nenemy g\n  shoot s 500 3\nshot s\n  speed 100", FELD);
    still(&mut s, 60);
    let v: Vec<_> = s.w.dinge.iter().filter(|d| d.da && d.leib.is_none()).map(|d| d.v).collect();
    assert_eq!(v.len(), 3);
    for (v, soll) in v.iter().zip([(-94.0, 34.0), (-100.0, 0.0), (-94.0, -34.0)]) {
        assert_eq!((v.0.round(), v.1.round()), soll);
    }
    let mut s = spiel("hero\n  health 9\nenemy g\n  shoot s 500 18\nshot s\n  speed 100", FELD);
    still(&mut s, 60);
    let v: Vec<_> = s.w.dinge.iter().filter(|d| d.leib.is_none()).map(|d| d.v).collect();
    let summe = v.iter().fold((0.0, 0.0), |a, v| (a.0 + v.0, a.1 + v.1));
    assert!(v.len() == 18 && summe.0.abs() < 0.01 && summe.1.abs() < 0.01, "{summe:?}");
}

#[test]
fn er_ruft_bis_genug_da_sind() {
    let mut s = spiel("hero\n  health 9\nenemy g\n  calls k 250 2\nenemy k\n  damage 0\n  walk\n  speed 60\n  size 8 8", FELD);
    let m = still(&mut s, 31);
    assert_eq!(m, ["call"]);
    let k = s.w.dinge.last().unwrap();
    // Er kommt aus dem, der rief, und geht auf die Figur zu.
    assert!(k.x < s.w.dinge[0].x + 8 && k.leib.as_ref().unwrap().blick == -1);
    assert_eq!(still(&mut s, 600).iter().filter(|e| **e == "call").count(), 1);
    let i = s.w.dinge.iter().position(|d| d.da && d.gerufen).unwrap();
    s.toeten(i);
    assert_eq!(still(&mut s, 40).iter().filter(|e| **e == "call").count(), 1);
    // Im Stand stehen sie nicht, und beim Neuanfang sind sie weg.
    let mut n = Spiel::neu(s.k.clone());
    n.laden(&s.sichern()).unwrap();
    assert_eq!(n.w.dinge.iter().filter(|d| d.da).count(), 1);
    s.wieder().unwrap();
    assert_eq!(s.w.dinge.iter().filter(|d| d.da).count(), 1);
}

#[test]
fn aus_der_ferne_ruft_er_nicht() {
    let weit = FELD.replace("....................", "........................................").replace("@.......g...........", "@..............................g........").replace("####################", "########################################");
    let mut s = spiel("enemy g\n  calls k 250 2\nenemy k", &weit);
    assert!(still(&mut s, 200).is_empty());
}

#[test]
fn fehler_der_phasen() {
    for (q, satz) in [
        ("enemy a\n  phase b 2\nenemy b\n  phase a 2", "t:2: b hat selbst phase mit 2, das muss weniger sein als 2"),
        ("enemy a\n  phase a 1", "t:2: a hat selbst phase mit 1"),
        ("enemy a\n  phase b 1\nitem b", "t:2: b steht hier fuer ein Ding der Art enemy"),
        ("enemy a\n  calls b 100\nshot b", "t:2: b steht hier fuer ein Ding der Art enemy"),
        ("enemy a\n  phase b 0\nenemy b", "t:2: phase"),
        ("enemy a\n  shoot s 100 19\nshot s", "t:2: shoot"),
    ] {
        let e = lesen(q, "t").err().unwrap_or_default();
        assert!(e.starts_with(satz), "{q}: {e}");
    }
}

#[test]
fn volle_welt_mit_phasen_bleibt_heil_und_gleich() {
    let bau = |keim: u64| {
        let mut s = spiel(
            "hero\n  health 99999\n  safe 100\n  air_jumps 1\nenemy g\n  walk\n  hop 700\n  health 9\n  back 900\n  shoot s 300 3\n  phase c 6\nenemy c\n  size 24 28\n  crawl\n  speed 80\n  calls j 400 3\n  phase f 4\nenemy f\n  size 10 12\n  fly\n  speed 90\n  move 60 -30\n  phase r 2\nenemy r\n  size 20 20\n  chase 200\n  shell 200 300\nenemy j\n  size 10 10\n  chase 90\n  edge\n  health 2\n  phase k 1\nenemy k\n  size 22 22\n  chase 99\nshot s\n  aim\nblock b\n  step 100\n  back 300\nplatform p\n  move 40 -24\n  time 700",
            "....................\n.@....g....g....g...\n====================\n..p.......p.........\n.....b.b.b..........\n.g.......g....g.....\n########....########\n....................\n.g......g......p....\n####################");
        let mut z = crate::proben::Z(keim);
        let mut phasen = 0;
        for schritt in 0..20_000 {
            if z.n(10) == 0 { s.f[0].eingeben(ein(z.n(3) as f64 - 1.0, z.n(3) as f64 - 1.0, z.n(2) == 0)); }
            if z.n(60) == 0 { let i = s.w.wesen[z.n(s.w.wesen.len() as u64) as usize]; s.treffen(i, 1, z.n(3) as i32 - 1, None); }
            if z.n(4000) == 0 { s.wieder().unwrap(); }
            s.schritt(1.0 / 120.0);
            phasen += s.warten.drain(..).filter(|e| e.art == "phase").count();
            if s.f[0].tot() { s.wieder().unwrap(); }
            for &i in &s.w.wesen {
                let d = &s.w.dinge[i];
                assert!(!d.da || s.k.bauten[d.bau].fliegt || !s.w.fest(d.x, d.y, d.w, d.h), "{} Schritt {schritt}", s.k.bauten[d.bau].name);
                let l = d.leib.as_ref().unwrap();
                assert!(!d.da || (d.x, d.y, d.w, d.h) == (l.x, l.y, l.w, l.h));
            }
        }
        assert!(phasen > 30 && s.w.dinge.len() < 1500, "{phasen} {}", s.w.dinge.len());
        format!("{:?} {:?}", s.f, s.w.dinge)
    };
    for keim in [7, 99, 12345] { assert!(bau(keim) == bau(keim)); }
}
