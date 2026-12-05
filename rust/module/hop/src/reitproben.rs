//! Reittiere.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::welt::Sorte;

const PFERD: &str = "item pferd\n  size 24 16\n  ride\n  boost speed 300\n  boost jump_height +30\n  back 1000";

fn reiten(karte: &str) -> Spiel { spiel(&format!("hero\n  duck 14\n{PFERD}\nenemy igel\n  size 14 10"), karte) }

/// Das Pferd ist das erste Ding auf der Karte.
fn pferd(s: &Spiel) -> &crate::welt::Ding { s.w.dinge.iter().find(|d| d.sorte == Sorte::Gegenstand).unwrap() }

fn pferd_nr(s: &Spiel) -> usize { s.w.dinge.iter().position(|d| d.sorte == Sorte::Gegenstand).unwrap() }

const EBENE: &str = "....................\n....................\n....................\n....................\n@....p..............\n####################";

#[test]
fn wer_es_beruehrt_reitet_und_es_geht_mit() {
    let mut s = reiten(EBENE);
    let (b, h) = (s.f[0].w, s.f[0].h);
    let ort = (pferd(&s).x, pferd(&s).y);
    let e = lauf(&mut s, 120, ein(1.0, 0.0, false));
    assert!(e.contains(&"mount"), "{e:?}");
    let f = &s.f[0];
    assert_eq!((f.w, f.h), (b.max(24), h + 16));
    assert_eq!(f.ritt.as_ref().map(|r| r.ding), Some(pferd_nr(&s)));
    // Seine Werte gelten, solange sie reitet.
    assert_eq!((f.k.speed, f.k.jump_height), (300.0, 86.0));
    // Es geht unter ihr mit; gezeichnet wird sie auf ihm.
    let d = pferd(&s);
    assert!(!d.da && d.getragen);
    assert_eq!((d.x + d.w / 2, d.y + d.h), (f.mitte(), f.fuss()));
    assert!(d.x > ort.0 + 20 && d.y == ort.1, "{} {}", d.x, ort.0);
    assert_eq!(f.neu.1, d.neu.1 - 16.0);
    assert_eq!(d.v.0, 1.0);
    lauf(&mut s, 30, ein(-1.0, 0.0, false));
    assert_eq!(pferd(&s).v.0, -1.0);
    // Ducken geht nicht auf einem Pferd, zu Fuss schon.
    lauf(&mut s, 30, ein(0.0, 1.0, false));
    assert_eq!(s.f[0].h, h + 16);
    assert!(s.absteigen(0, false));
    lauf(&mut s, 30, ein(0.0, 1.0, false));
    assert_eq!(s.f[0].h, 14);
}

#[test]
fn ein_treffer_wirft_sie_ab_und_es_laeuft_davon() {
    let mut s = reiten("....................\n....................\n....................\n....................\n@....p.....i........\n####################");
    let leben = s.f[0].leben;
    let mut e = lauf(&mut s, 60, ein(1.0, 0.0, false));
    e.extend(lauf(&mut s, 120, ein(1.0, 0.0, false)));
    assert!(e.contains(&"mount") && e.contains(&"hurt") && e.contains(&"dismount"), "{e:?}");
    let f = &s.f[0];
    assert_eq!(f.leben, leben);
    assert!(f.ritt.is_none() && f.sicher > 0.0);
    assert_eq!((f.k.speed, f.k.jump_height, f.h), (150.0, 56.0, s.k.gross.1));
    let d = pferd(&s);
    assert!(!d.da && !d.getragen);
    // Nach `back` steht es wieder an seinem Platz.
    lauf(&mut s, 130, ein(0.0, 0.0, false));
    let d = pferd(&s);
    assert!(d.da && (d.x, d.y) == (d.x0, d.y0), "{} {}", d.x, d.x0);
}

#[test]
fn absteigen_laesst_es_stehen() {
    let mut s = reiten(EBENE);
    lauf(&mut s, 60, ein(1.0, 0.0, false));
    assert!(s.f[0].ritt.is_some());
    let fuss = s.f[0].fuss();
    assert!(s.absteigen(0, false));
    assert!(!s.absteigen(0, false));
    let (f, d) = (&s.f[0], pferd(&s));
    assert!(d.da && !d.getragen && d.y + d.h == fuss && d.x + d.w / 2 == f.mitte());
    assert_eq!((f.h, f.k.speed), (s.k.gross.1, 150.0));
    // Wer darauf stehen bleibt, steigt nicht gleich wieder auf; erst nach dem Loslassen.
    let e = lauf(&mut s, 30, ein(0.0, 0.0, false));
    assert!(!e.contains(&"mount") && s.f[0].ritt.is_none());
    lauf(&mut s, 60, ein(-1.0, 0.0, false));
    let e = lauf(&mut s, 90, ein(1.0, 0.0, false));
    assert!(e.contains(&"mount"), "{e:?}");
}

#[test]
fn ohne_platz_kein_ritt() {
    // Ueber dem Pferd ist die Decke zu tief fuer beide, nicht fuer die Figur allein.
    let mut s = reiten("....................\n....................\n...#######..........\n....................\n@....p..............\n####################");
    let e = lauf(&mut s, 120, ein(1.0, 0.0, false));
    assert!(!e.contains(&"mount") && s.f[0].ritt.is_none(), "{e:?}");
    assert!(pferd(&s).da && s.f[0].mitte() > pferd(&s).x);
}

#[test]
fn wer_versetzt_wird_oder_stirbt_steigt_ab() {
    for stirbt in [false, true] {
        let mut s = reiten(EBENE);
        lauf(&mut s, 60, ein(1.0, 0.0, false));
        assert!(s.f[0].ritt.is_some());
        if stirbt {
            let mut m = vec![];
            s.f[0].sterben(&mut m);
        } else {
            assert!(s.versetzen(0, 20, 80));
        }
        let e = lauf(&mut s, 1, ein(0.0, 0.0, false));
        assert!(e.contains(&"dismount"), "{e:?}");
        assert!(s.f[0].ritt.is_none() && s.f[0].k.speed == 150.0);
        let d = pferd(&s);
        assert!(!d.da && !d.getragen);
    }
}

#[test]
fn jeder_spieler_reitet_fuer_sich() {
    let mut s = reiten(EBENE);
    s.spieler(2).unwrap();
    assert!(s.versetzen(1, 300, 80));
    lauf(&mut s, 60, ein(1.0, 0.0, false));
    assert!(s.f[0].ritt.is_some() && s.f[1].ritt.is_none());
    assert_eq!((s.f[0].k.speed, s.f[1].k.speed), (300.0, 150.0));
}

#[test]
fn in_eine_roehre_passt_es_nicht() {
    let mut s = spiel(&format!("{PFERD}\nmark rohr\n  leads ziel 300\nmark ziel"), "....................\n....................\n....................\n....................\n@....p...r.......z..\n####################");
    let mut e = vec![];
    for _ in 0..240 {
        e.extend(lauf(&mut s, 1, ein(1.0, 0.0, false)));
        if s.f[0].halt.is_some() { break; }
    }
    assert!(s.f[0].halt.is_some() && s.f[0].ritt.is_none(), "{e:?}");
    assert!(e.contains(&"mount") && e.contains(&"dismount") && e.contains(&"pipe"), "{e:?}");
    assert!(!pferd(&s).da && !pferd(&s).getragen);
}
