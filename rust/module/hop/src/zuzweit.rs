//! Mehrere Spieler zugleich als Pruefung.

use crate::figur::Zustand;
use crate::kampf::spiel;
use crate::proben::ein;
use crate::spiel::Spiel;

/// `n` Schritte; jeder Spieler haelt seine Richtung. Liefert Ereignis und Spieler.
fn los(s: &mut Spiel, n: usize, x: &[f64]) -> Vec<(&'static str, i64)> {
    for (f, x) in s.f.iter_mut().zip(x) { f.eingeben(ein(*x, 0.0, false)); }
    for _ in 0..n { s.schritt(1.0 / 120.0); }
    s.warten.drain(..).map(|e| (e.art, e.wer)).collect()
}

fn zu_zweit(kopf: &str, karte: &str) -> Spiel {
    let mut s = spiel(kopf, karte);
    s.spieler(2).unwrap();
    los(&mut s, 10, &[0.0, 0.0]);
    s
}

fn orte(s: &Spiel) -> Vec<i32> { s.f.iter().map(|f| f.mitte()).collect() }

#[test]
fn jeder_laeuft_fuer_sich_und_sammelt_fuer_alle() {
    let kopf = "item o\n  gives licht\nmark m\n  checkpoint";
    let mut s = zu_zweit(kopf, "............\n.o..@.m..o>.\n############");
    let b = s.f[0].w + 2;
    assert_eq!(orte(&s), [72, 72 - b], "nebeneinander");
    let m = los(&mut s, 80, &[1.0, -1.0]);
    assert!(orte(&s)[0] > 130 && orte(&s)[1] < 30, "{:?}", orte(&s));
    for e in [("item", 0), ("item", 1), ("checkpoint", 0), ("goal", 0)] { assert!(m.contains(&e), "{m:?}"); }
    assert_eq!(s.zaehler["licht"], 2);
    // Das Ziel meldet jeder einmal, die Uhr steht ab dem ersten.
    let dauer = s.dauer;
    let m = los(&mut s, 300, &[0.0, 1.0]);
    assert_eq!(m.iter().filter(|e| e.0 == "goal").collect::<Vec<_>>(), [&("goal", 1)]);
    assert_eq!(s.dauer, dauer);
    // Auch dieselbe Marke betritt jeder fuer sich.
    assert!(m.contains(&("enter", 1)) && !m.contains(&("checkpoint", 1)), "{m:?}");
}

#[test]
fn wer_stirbt_kommt_neben_einen_der_lebt() {
    let mut s = zu_zweit("enemy g\n  walk", "............\n.@.......g..\n############");
    los(&mut s, 60, &[1.0, 0.0]);
    let g = s.w.dinge[0].x;
    assert!(g != s.w.dinge[0].x0);
    s.f[1].sterben(&mut vec![]);
    s.nachkommen(1).unwrap();
    assert_eq!(orte(&s)[0] - orte(&s)[1], s.f[0].w + 2);
    assert!(!s.f[1].tot() && s.f[1].sicher > 0.0 && s.w.dinge[0].x == g, "der Gegner bleibt, wo er ist");
    // Auch der erste kommt zum zweiten.
    los(&mut s, 60, &[0.0, 1.0]);
    s.f[0].sterben(&mut vec![]);
    s.nachkommen(0).unwrap();
    assert_eq!(orte(&s)[1] - orte(&s)[0], s.f[0].w + 2);
    // Lebt keiner mehr, fangen alle neu an.
    for f in &mut s.f { f.sterben(&mut vec![]); }
    s.nachkommen(1).unwrap();
    assert!(s.f.iter().all(|f| !f.tot() && f.x < 40) && s.w.dinge[0].x == s.w.dinge[0].x0);
    // Neben einer Wand oder am Abgrund stehen sie ineinander statt darin.
    let mut s = spiel("", "#@#.\n###.");
    s.spieler(4).unwrap();
    assert_eq!(orte(&s), [24; 4]);
    // Neben wem, der sich duckt, duckt auch der andere sich.
    let mut s = zu_zweit("hero\n  size 10 20\n  duck 12", "....\n.@..\n....\n####\n....\n####");
    (s.f[0].y, s.f[0].h) = (68, 12);
    s.nachkommen(1).unwrap();
    los(&mut s, 30, &[0.0, 0.0]);
    assert_eq!((s.f[1].y, s.f[1].h), (68, 12));
}

#[test]
fn dazukommen_und_gehen() {
    let mut s = spiel("", "............\n.@..........\n############");
    s.f[0].k.air_jumps = 2.0;
    los(&mut s, 80, &[1.0]);
    s.spieler(2).unwrap();
    assert_eq!((s.f[1].k.air_jumps, orte(&s)[0] - orte(&s)[1]), (2.0, s.f[0].w + 2));
    // Der Stand haelt fest, was jeder kann; die Zahl der Spieler bestimmt das Programm.
    s.f[1].k.air_jumps = 5.0;
    let stand = s.sichern();
    for (n, kann) in [(1, vec![2.0]), (3, vec![2.0, 5.0, 2.0])] {
        let mut t = Spiel::neu(s.k.clone());
        t.spieler(n).unwrap();
        t.laden(&stand).unwrap();
        assert_eq!(t.f.iter().map(|f| f.k.air_jumps).collect::<Vec<_>>(), kann);
    }
    s.spieler(1).unwrap();
    assert_eq!((s.f.len(), s.f[0].tot()), (1, false));
}

#[test]
fn plattform_traegt_beide_und_zerdrueckt_nur_einen() {
    let mut s = zu_zweit("platform p\n  size 48 8\n  move 64 0\n  time 1000", "..@.........\n..p.........\n............\n############");
    let d = |s: &Spiel| s.f.iter().map(|f| f.x - s.w.dinge[0].x).collect::<Vec<_>>();
    let vorher = d(&s);
    for _ in 0..300 { los(&mut s, 1, &[0.0, 0.0]); assert_eq!(d(&s), vorher); }
    assert!(s.f.iter().all(|f| f.boden && f.zustand == Zustand::Steht));
    let mut s = zu_zweit("platform p\n  size 16 8\n  move 0 64\n  time 1000", "p......\n.......\n.......\n.@.....\n#######");
    s.versetzen(1, 8, 64);
    let m = los(&mut s, 130, &[0.0, 0.0]);
    assert_eq!((s.f[0].tot(), s.f[1].tot()), (false, true));
    assert!(m.contains(&("crush", 1)) && m.contains(&("dead", 1)), "{m:?}");
}

#[test]
fn ein_mitspieler_haelt_die_kiste_auf() {
    let mut s = zu_zweit("crate k", "............\n.@.k...#....\n############");
    s.versetzen(1, 106, 32);
    los(&mut s, 300, &[1.0, 0.0]);
    assert_eq!((s.w.dinge[0].x + 16, s.f[1].x, s.f[1].tot()), (s.f[1].x, 100, false));
    // Auf derselben Seite schieben beide zusammen, so schnell wie einer.
    let mut s = zu_zweit("crate k", "....................\n.@.k................\n####################");
    s.versetzen(1, orte(&s)[0], 32);
    los(&mut s, 60, &[1.0, 1.0]);
    let x = s.w.dinge[0].x;
    for _ in 0..120 {
        los(&mut s, 1, &[1.0, 1.0]);
        let d = s.w.dinge[0].x;
        assert!(s.f.iter().all(|f| f.x + f.w == d && f.zustand == Zustand::Schiebt));
    }
    assert!((s.w.dinge[0].x - x - 50).abs() <= 1, "{}", s.w.dinge[0].x - x);
}

#[test]
fn gegner_nehmen_den_naechsten() {
    let karte = "....................\n.@...........g......\n####################";
    let mut s = zu_zweit("enemy g\n  chase 80\n  stomp 0\nshot b", karte);
    let x0 = s.w.dinge[0].x;
    los(&mut s, 60, &[0.0, 0.0]);
    assert_eq!(s.w.dinge[0].x, x0, "beide zu weit weg");
    s.versetzen(1, 280, 32);
    let m = los(&mut s, 240, &[0.0, 0.0]);
    assert!(s.w.dinge[0].x > x0 && m.contains(&("hurt", 1)) && !m.contains(&("hurt", 0)), "{m:?}");
    // Ein Toter lockt keinen mehr.
    let x = s.w.dinge[0].x;
    s.versetzen(1, x - 50, 32);
    s.f[1].sterben(&mut vec![]);
    los(&mut s, 60, &[0.0, 0.0]);
    assert!((s.w.dinge[0].x - x).abs() < 12);
    // Geschosse treffen den, der im Weg steht, und fliegen, wohin der Werfer schaut.
    let mut s = zu_zweit("enemy g\n  shoot b 200\n  speed 0\nshot b\n  aim\nshot w\n  friendly", "..............\n.@......g.....\n##############");
    s.versetzen(0, 20, 32);
    s.versetzen(1, 90, 32);
    s.f[1].sicher = 0.0;
    let m = los(&mut s, 90, &[0.0, 0.0]);
    assert!(m.contains(&("hurt", 1)) && !m.contains(&("hurt", 0)), "{m:?}");
    (s.f[0].blick, s.f[1].blick) = (1, -1);
    let w = s.k.bauten.iter().position(|b| b.name == "w").unwrap();
    let v: Vec<f64> = (0..2).map(|p| { let i = s.hinzu(p, w, 60, 20).unwrap().unwrap(); s.w.dinge[i].v.0 }).collect();
    assert!(v[0] > 0.0 && v[1] < 0.0);
}

#[test]
fn kamera_behaelt_beide_und_springt_nicht() {
    let karte = format!("{}{}@{}\n{}", format!("{}\n", ".".repeat(100)).repeat(24), ".".repeat(50), ".".repeat(49), format!("{}\n", "#".repeat(100)).repeat(5));
    let mut s = zu_zweit("", &karte);
    s.kamera_setzen((320.0, 180.0, 40.0, 16.0), None);
    let bild = |s: &Spiel, p: usize| s.f[p].neu.0 - s.kamera_bild(None).unwrap().0;
    let weiter = |s: &mut Spiel, n: usize, x: &[f64], ruck: f64| for _ in 0..n {
        let vorher = s.kamera_bild(None).unwrap();
        los(s, 1, x);
        let nachher = s.kamera_bild(None).unwrap();
        assert!((vorher.0 - nachher.0).abs() < ruck, "Sprung von {vorher:?} nach {nachher:?}");
    };
    // 200 Pixel auseinander: beide im Bild, gleich weit vom Rand (bis auf die Vorausschau).
    weiter(&mut s, 160, &[-1.0, 0.0], 4.0);
    weiter(&mut s, 200, &[0.0, 0.0], 4.0);
    assert!((orte(&s)[0] - orte(&s)[1]).abs() > 160);
    assert!(bild(&s, 0) > 30.0 && bild(&s, 1) < 300.0, "{} {}", bild(&s, 0), bild(&s, 1));
    // Kommt der andere woanders wieder, ruckt sie nicht.
    let vorher = s.kamera_bild(None);
    s.nachkommen(1).unwrap();
    assert_eq!(s.kamera_bild(None), vorher);
    // Viel weiter: den ersten behaelt sie.
    weiter(&mut s, 400, &[-1.0, 0.0], 4.0);
    assert!((20.0..300.0).contains(&bild(&s, 0)), "{}", bild(&s, 0));
    // Faellt der erste aus, gleitet sie zum zweiten.
    s.f[0].sterben(&mut vec![]);
    let fern = bild(&s, 1) - 160.0;
    weiter(&mut s, 200, &[0.0, 0.0], fern * 0.08);
    assert!((60.0..260.0).contains(&bild(&s, 1)), "{}", bild(&s, 1));
}

#[test]
fn der_zweite_bewegt_dieselbe_welt() {
    // Bruechiger Boden, Druckplatte, Schluessel, Kopfstoss, Hieb: alles geht auch dem zweiten.
    let kopf = "block b\n  step 100\nblock k\n  head\nitem s\n  gives rot\nmark m\n  holds t\ndoor t\ndoor r\n  key rot\nenemy g";
    let karte = "....................\n......k.............\n....................\n.@..s...m..t...r..g.\n####b###############";
    let mut s = zu_zweit(kopf, karte);
    let nr = |s: &Spiel, n: &str| s.w.dinge.iter().position(|d| s.k.bauten[d.bau].name == n).unwrap();
    let (b, k, t, r) = (nr(&s, "b"), nr(&s, "k"), nr(&s, "t"), nr(&s, "r"));
    assert!(s.versetzen(1, 104, 64));
    s.f[1].eingeben(ein(0.0, 0.0, true));
    for _ in 0..60 { s.schritt(1.0 / 120.0); }
    assert!(!s.w.dinge[k].da && s.w.dinge[b].da, "Kopfstoss");
    s.warten.clear();
    s.versetzen(1, 72, 64);
    assert_eq!(los(&mut s, 40, &[0.0, 0.0]), [("item", 1), ("break", -1)]);
    s.versetzen(1, 136, 64);
    let m = los(&mut s, 10, &[0.0, 0.0]);
    assert!(s.w.dinge[t].offen && m.contains(&("enter", 1)), "{m:?}");
    s.versetzen(1, 233, 64);
    los(&mut s, 20, &[0.0, 1.0]);
    assert!(s.w.dinge[r].offen && s.zaehler["rot"] == 0);
    s.versetzen(1, 270, 64);
    s.f[1].blick = 1;
    assert_eq!((s.angriff(0, 30, 0, 1), s.angriff(1, 30, 0, 1)), (0, 1));
    // Der Geist geht den Weg des ersten, gleich was der zweite tut.
    let mut allein = spiel(kopf, karte);
    los(&mut allein, s.zeit as usize, &[0.0]);
    assert_eq!(allein.spur, s.spur);
}

const LANG: &str = "............................................................\n............................................................\n............................................................\n.............................@..............................\n############################################################";

#[test]
fn jeder_hat_seine_kamera() {
    let mut s = zu_zweit("", LANG);
    for p in 0..2 { s.kamera_setzen((160.0, 80.0, 0.0, 0.0), Some(p)); }
    assert_eq!(s.kamera_bild(None), None);
    los(&mut s, 240, &[1.0, -1.0]);
    for p in 0..2 {
        let mitte = s.kamera_bild(Some(p)).unwrap().0 + 80.0;
        assert!((mitte - s.f[p].neu.0).abs() < 4.0, "{p}: {mitte} {}", s.f[p].neu.0);
    }
    // Wer versetzt wird, den hat seine Kamera sofort.
    assert!(s.versetzen(1, 200, 64));
    assert_eq!(s.kamera_bild(Some(1)).unwrap().0, 120.0);
}

#[test]
fn das_bild_teilt_sich_und_findet_wieder_zusammen() {
    let mut s = zu_zweit("", LANG);
    s.kamera_setzen((240.0, 80.0, 0.0, 0.0), None);
    let mut wechsel = vec![];
    let mut weiter = |s: &mut Spiel, n: usize, x: &[f64]| {
        for _ in 0..n {
            let war = s.getrennt;
            los(s, 1, x);
            if s.getrennt != war { wechsel.push((s.getrennt, (s.f[0].x - s.f[1].x).abs())); }
        }
    };
    weiter(&mut s, 100, &[1.0, 0.0]);
    assert!(!s.getrennt);
    weiter(&mut s, 140, &[1.0, -1.0]);
    assert!(s.getrennt);
    weiter(&mut s, 60, &[0.0, 0.0]);
    weiter(&mut s, 210, &[-1.0, 1.0]);
    assert!(!s.getrennt);
    // Genau einmal hin und einmal zurueck, und das erst, wenn sie nah genug sind.
    assert_eq!(wechsel.iter().map(|w| w.0).collect::<Vec<_>>(), [true, false], "{wechsel:?}");
    assert!(wechsel[0].1 > 150 && wechsel[1].1 <= 120, "{wechsel:?}");
}

#[test]
fn allein_und_mit_fahrender_kamera_bleibt_es_ein_bild() {
    let mut s = zu_zweit("", LANG);
    s.kamera_setzen((120.0, 80.0, 0.0, 0.0), None);
    los(&mut s, 200, &[1.0, -1.0]);
    assert!(s.getrennt);
    // Nur noch einer, auch wenn die Kamera erst zu ihm schwenken muss.
    s.f[0].sterben(&mut vec![]);
    los(&mut s, 1, &[0.0, 0.0]);
    assert!(!s.getrennt);
    s.nachkommen(0).unwrap();
    s.karte.treibt = (0.0, -1.0);
    los(&mut s, 200, &[1.0, -1.0]);
    assert!(!s.getrennt && (s.f[0].x - s.f[1].x).abs() > 150);
    // Ein neues Level beginnt mit einem Bild.
    s.karte.treibt = (0.0, 0.0);
    los(&mut s, 1, &[0.0, 0.0]);
    assert!(s.getrennt);
    let karte = s.karte.clone();
    s.starten(karte).unwrap();
    assert!(!s.getrennt);
}

#[test]
fn in_zwei_raeumen_bleibt_es_geteilt() {
    let mut s = zu_zweit("", LANG);
    s.karte.raeume = vec![(0, 0, 480, 80), (480, 0, 480, 80)];
    s.kamera_setzen((240.0, 80.0, 0.0, 0.0), None);
    // Dicht beieinander, aber einer ist schon nebenan.
    assert!(s.versetzen(0, 500, 64) && s.versetzen(1, 460, 64));
    let mut wechsel = 0;
    for _ in 0..240 {
        let war = s.getrennt;
        los(&mut s, 1, &[0.0, 0.0]);
        wechsel += (war != s.getrennt) as i32;
    }
    assert_eq!((s.getrennt, wechsel), (true, 1));
}
