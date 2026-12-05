//! Kamera, Zeit und Geist als Pruefung.

use crate::figur::Zustand;
use crate::proben::{ein, lauf, Z};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};
use crate::spur::Spur;

fn spiel(kopf: &str, karte: &str) -> Spiel {
    let mut q = format!("hero\n  speed 150\nmark m\n  checkpoint\nlevel a\n  m = m\n{kopf}  map\n");
    for z in karte.split_whitespace() { q += &format!("    {z}\n"); }
    let k = lesen(&q, "t").unwrap();
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

/// 100 x 30 Kacheln, der Boden bei y = 400, die Figur bei x = 808.
fn weit() -> String { format!("{}{}@{}\n{}", format!("{}\n", ".".repeat(100)).repeat(24), ".".repeat(50), ".".repeat(49), format!("{}\n", "#".repeat(100)).repeat(5)) }

fn kamera(s: &Spiel) -> (f64, f64) { s.kamera_bild(None).unwrap() }

#[test]
fn kamera_ruht_schaut_voraus_und_huepft_nicht_mit() {
    let mut s = spiel("", &weit());
    s.kamera_setzen((320.0, 180.0, 40.0, 16.0), None);
    let anfang = kamera(&s);
    assert_eq!(anfang, (808.0 + 40.0 - 160.0, 400.0 - 180.0 * 0.62));
    // In der Ruhezone bleibt sie stehen, beim Springen auch.
    let (mut weg, mut hoch) = (0, 0);
    for i in 0..600 {
        let x = (808 + if i / 60 % 2 == 0 { 5 } else { -5 } - s.f[0].mitte()).signum() as f64;
        lauf(&mut s, 1, ein(x, 0.0, i % 100 < 40));
        (weg, hoch) = (weg.max((s.f[0].mitte() - 808).abs()), hoch.max(400 - s.f[0].fuss()));
        assert!((kamera(&s).1 - anfang.1).abs() < 1.0, "{} {}", kamera(&s).1, anfang.1);
    }
    assert!((6..16).contains(&weg) && hoch > 40, "{weg} {hoch}");
    assert_eq!(kamera(&s).0, anfang.0);
    // Laufen: voraus, in beide Richtungen, nie ein Ruck.
    for richtung in [1.0, -1.0] {
        let mut vor = kamera(&s).0;
        for _ in 0..240 {
            lauf(&mut s, 1, ein(richtung, 0.0, false));
            assert!((kamera(&s).0 - vor).abs() < 4.0);
            vor = kamera(&s).0;
        }
        let mitte = kamera(&s).0 + 160.0 - s.bild(0).0;
        assert!((mitte - richtung * 24.0).abs() < 1.0, "{mitte}");
    }
}

#[test]
fn kamera_bleibt_im_level_und_folgt_dem_fall() {
    let mut s = spiel("", &weit());
    s.kamera_setzen((320.0, 180.0, 40.0, 16.0), None);
    lauf(&mut s, 1200, ein(-1.0, 0.0, false));
    assert_eq!(kamera(&s).0, 0.0);
    // Ein langer Fall: die Figur bleibt immer im Bild.
    assert!(s.versetzen(0, 800, 40));
    assert_eq!(kamera(&s), (800.0 - 40.0 - 160.0, 0.0), "versetzt heisst ohne Schwenk");
    for _ in 0..300 {
        lauf(&mut s, 1, ein(0.0, 0.0, false));
        let y = s.bild(0).1 - kamera(&s).1;
        assert!((0.0..=180.0 * 0.75).contains(&y), "{y}");
    }
    assert_eq!(s.f[0].fuss(), 400);
    // Ein Bild, das groesser ist als das Level, steht in der Mitte.
    s.kamera_setzen((2000.0, 180.0, 0.0, 0.0), None);
    assert_eq!(kamera(&s).0, -200.0);
}

#[test]
fn raeume_halten_die_kamera() {
    let mut s = spiel("  room 0 0 60 30\n  room 60 10 40 20\n", &weit());
    s.kamera_setzen((320.0, 180.0, 40.0, 16.0), None);
    while s.f[0].mitte() < 958 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    assert_eq!(kamera(&s).0, 960.0 - 320.0, "der erste Raum endet bei 960");
    let mut vor = kamera(&s).0;
    let mut schwenk = 0;
    for _ in 0..240 {
        lauf(&mut s, 1, ein(0.0, 0.0, false));
        s.f[0].vx = if s.f[0].mitte() < 970 { 100.0 } else { 0.0 };
        let x = kamera(&s).0;
        assert!(x >= vor - 1e-9 && x - vor < 20.0, "ein Schwenk und kein Schnitt: {vor} {x}");
        schwenk += (x > vor + 0.5) as i32;
        vor = x;
    }
    assert!(schwenk > 40 && (vor - 960.0).abs() < 0.1, "{schwenk} {vor}");
    let e = lesen("level a\n  room 0 0 3 1\n  map\n    @.\n    ##", "t").unwrap_err();
    assert_eq!(e, "t:2: der Raum 0 0 3 1 ragt aus dem Level (2 x 2 Kacheln)");
}

/// Derselbe Lauf noch einmal: der Geist deckt sich mit der Figur.
#[test]
fn geist_laeuft_wie_die_figur() {
    let karte = "..............................\n.@..m...../#\\......=====......\n##############################";
    let mut s = spiel("", karte);
    let mut z = Z(7);
    let tasten: Vec<_> = (0..60).map(|_| (z.n(7) as usize + 1, ein(z.n(3) as f64 - 0.7, 0.0, z.n(3) > 0))).collect();
    let rennen = |s: &mut Spiel, mut je: Box<dyn FnMut(&Spiel)>| for (i, &(n, e)) in tasten.iter().enumerate() {
        for _ in 0..n { lauf(s, 1, e); s.schritt(1.0 / 300.0); je(s); }
        // zurueck zum Speicherpunkt: ein Sprung in der Spur
        if i == 40 { s.wieder().unwrap(); }
    };
    rennen(&mut s, Box::new(|_| {}));
    let text = s.spur.as_ref().unwrap().text("a:b");
    let dauer = s.dauer;
    assert!(text.len() < dauer as usize * 2, "{} Zeichen fuer {} Schritte", text.len(), dauer);
    let (spur, level) = Spur::aus(&text).unwrap();
    assert_eq!((level, spur.dauer), ("a:b", dauer));
    let mut s = spiel("", karte);
    s.geister.push(spur);
    let mut daneben = 0;
    rennen(&mut s, Box::new(move |s| {
        let ((x, y), was, _) = s.geist(0);
        let (a, b) = s.bild(0);
        // Nach dem Versetzen darf er einen Ort lang (vier Schritte) nachhaengen.
        daneben += ((a - x).abs() > 3.0 || (b - y).abs() > 4.0) as i32;
        assert!(daneben <= 5, "{x} {y} statt {a} {b} nach {}", s.zeit);
        assert!(was.is_some());
    }));
    let ((x, _), was, blick) = s.geist(0);
    assert!((s.bild(0).0 - x).abs() < 1.0 && blick == s.f[0].blick && was == Some(s.f[0].zustand), "{was:?} {:?}", s.f[0].zustand);
    lauf(&mut s, 8, ein(0.0, 0.0, false));
    assert_eq!(s.geist(0).1, None, "der Lauf ist vorbei");
}

#[test]
fn nach_dem_versetzen_gleitet_der_geist_nicht() {
    let mut s = spiel("", &weit());
    lauf(&mut s, 41, ein(0.0, 0.0, false));
    s.versetzen(0, 1400, 400);
    lauf(&mut s, 40, ein(0.0, 0.0, false));
    let (spur, _) = Spur::aus(&s.spur.as_ref().unwrap().text("a")).map(|(s, l)| (s, l.to_string())).unwrap();
    for i in 0..160 { assert!([808.0, 1400.0].contains(&spur.bei(i as f64 / 2.0).0 .0), "{i}"); }
}

#[test]
fn uhr_steht_am_ziel_und_ueberlebt_den_stand() {
    let mut s = spiel("", ".@...>......\n############");
    let mut n = 0;
    while !lauf(&mut s, 1, ein(1.0, 0.0, false)).contains(&"goal") { n += 1; }
    assert_eq!(s.dauer, n + 1);
    let text = s.spur.as_ref().unwrap().text("a");
    lauf(&mut s, 50, ein(1.0, 0.0, false));
    assert_eq!((s.dauer, s.spur.as_ref().unwrap().text("a")), (n + 1, text));
    // Aus der Mitte geladen geht die Zeit weiter, der Lauf ist unvollstaendig.
    let mut s = spiel("", "......m.\n.@......\n########");
    lauf(&mut s, 90, ein(0.0, 0.0, false));
    let stand = s.sichern();
    s.laden(&stand).unwrap();
    lauf(&mut s, 10, ein(0.0, 0.0, false));
    assert_eq!((s.dauer, s.spur.is_none()), (100, true));
    let karte = s.karte.clone();
    s.starten(karte).unwrap();
    assert_eq!((s.dauer, s.spur.is_some()), (0, true));
}

#[test]
fn kaputte_laeufe_sind_ein_fehler() {
    for t in ["", "hop1", "hop1:9::a", "hop1:9:AAA", "hop1:x:AAA:a", "hop1:9:AA:a", "hop1:9:AA?:a", "hop2:9:AAA:a", "hop1:9:ggggggggggggA:a"] {
        assert!(Spur::aus(t).is_err(), "{t}");
    }
    let (s, l) = Spur::aus("hop1:9:AAA:a").unwrap();
    assert_eq!((l, s.bei(500.0), s.bei(0.0).1), ("a", ((0.0, 0.0), None, -1), Some(Zustand::Steht)));
    // Was jemand von Hand hineinschreibt, darf nie abstuerzen.
    let mut z = Z(3);
    for _ in 0..20_000 {
        let n = z.n(20);
        let t: String = (0..n).map(|_| b"ABgz09-_"[z.n(8) as usize] as char).collect();
        if let Ok((s, _)) = Spur::aus(&format!("hop1:{}:{t}:a", z.n(50))) { for i in 0..20 { s.bei(i as f64 * 1.7); } }
    }
}
