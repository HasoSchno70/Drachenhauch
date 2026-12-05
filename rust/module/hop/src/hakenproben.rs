//! Der Enterhaken.

use crate::figur::Zustand;
use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;

const HALLE: &str = "############\n............\n............\n............\n............\n............\n.....@......\n############";

/// In die Luft: ein paar Schritte springen.
fn hoch(s: &mut Spiel) {
    lauf(s, 10, ein(0.0, 0.0, true));
    assert!(!s.f[0].boden);
}

fn seile(s: &Spiel) -> Vec<usize> { (0..s.w.dinge.len()).filter(|&i| s.w.dinge[i].da && s.w.dinge[i].geworfen).collect() }

#[test]
fn der_haken_greift_die_decke_und_sie_schwingt() {
    let mut s = spiel("hero\n  hook ranke 160\nrope ranke", HALLE);
    hoch(&mut s);
    let hand = (s.f[0].mitte(), s.f[0].y);
    assert_eq!(s.haken_werfen(0, (1.0, -2.0)), Some(true));
    let i = seile(&s)[0];
    let (a, d) = (s.w.dinge[i].haken(), &s.w.dinge[i]);
    // Er sitzt unter der Decke, in der Richtung, in die er flog.
    assert!((15.5..=16.5).contains(&a.1), "{a:?}");
    assert!(((a.0 - hand.0 as f64) * 2.0 - (hand.1 as f64 - a.1)).abs() <= 3.0, "{a:?} {hand:?}");
    assert_eq!((s.f[0].seil.map(|q| q.0), s.f[0].zustand), (Some(i), Zustand::Schwingt));
    assert_eq!(s.warten.back().map(|e| e.art), Some("hook"));
    // Die Hand ist am Ende des Seils.
    let ende = (a.0 + d.r.0, a.1 + d.r.1 + d.h as f64);
    assert!((ende.0 - hand.0 as f64).abs() <= 1.5 && (ende.1 - hand.1 as f64).abs() <= 1.5, "{ende:?} {hand:?}");
    // Sie schwingt hin und her und haengt noch.
    let (mut links, mut rechts) = (i32::MAX, 0);
    for n in 0..240 {
        lauf(&mut s, 1, ein(if n % 120 < 60 { 1.0 } else { -1.0 }, 0.0, false));
        (links, rechts) = (links.min(s.f[0].mitte()), rechts.max(s.f[0].mitte()));
    }
    assert!(s.f[0].seil.is_some() && rechts - links > 40, "{links} {rechts}");
    // Springen laesst los, und das Seil ist weg.
    lauf(&mut s, 2, ein(0.0, 0.0, true));
    assert!(s.f[0].seil.is_none());
    assert!(seile(&s).is_empty());
}

#[test]
fn der_haken_reicht_nicht_ueberall_hin() {
    // Zu weit, am Boden, und ohne hook gar nicht.
    let mut s = spiel("hero\n  hook ranke 40\nrope ranke", HALLE);
    hoch(&mut s);
    assert_eq!(s.haken_werfen(0, (0.0, -1.0)), Some(false));
    let mut s = spiel("hero\n  hook ranke 160\nrope ranke", HALLE);
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    assert_eq!(s.haken_werfen(0, (0.0, -1.0)), Some(false));
    hoch(&mut s);
    // Nicht nach unten und nicht waagerecht: Ein Seil haengt.
    assert_eq!(s.haken_werfen(0, (0.0, 1.0)), Some(false));
    assert_eq!(s.haken_werfen(0, (1.0, 0.0)), Some(false));
    assert_eq!(s.haken_werfen(0, (0.0, -1.0)), Some(true));
    // Am Seil wirft sie keinen zweiten.
    assert_eq!(s.haken_werfen(0, (1.0, -1.0)), Some(false));
    assert_eq!(seile(&s).len(), 1);
    let mut s = spiel("rope ranke", HALLE);
    hoch(&mut s);
    assert_eq!(s.haken_werfen(0, (0.0, -1.0)), None);
}

#[test]
fn das_seil_des_hakens_bleibt_nicht_im_stand_und_nicht_beim_neuanfang() {
    let mut s = spiel("hero\n  hook ranke 160\nrope ranke", HALLE);
    hoch(&mut s);
    assert_eq!(s.haken_werfen(0, (0.0, -1.0)), Some(true));
    let stand = s.sichern();
    assert!(!stand.contains("ranke"), "{stand}");
    s.wieder().unwrap();
    assert!(seile(&s).is_empty() && s.f[0].seil.is_none());
    s.laden(&stand).unwrap();
    assert!(seile(&s).is_empty());
}

#[test]
fn hook_falsch_geschrieben() {
    for (kopf, fehler) in [
        ("hero\n  hook", "es fehlt ein Name"),
        ("hero\n  hook ranke\nitem ranke", "der Art rope"),
        ("hero\n  hook ranke 5\nrope ranke", "hook braucht"),
        ("hero\n  hook ranke 100 9\nrope ranke", "am Ende"),
    ] {
        let e = crate::sprache::lesen(&format!("{kopf}\nlevel a\n  map\n    @.\n    ##"), "t").err().map(|e| e.to_string()).unwrap_or_default();
        assert!(e.contains(fehler), "{kopf}: {e}");
    }
}
