//! Proben zum Aufheben und Werfen (`last.rs`).

use crate::kampf::spiel;
use crate::proben::{ein, lauf, Z};
use crate::spiel::Spiel;

/// Eine Kiste vor der Figur, sie steht daneben.
fn davor(kopf: &str, karte: &str) -> Spiel {
    let mut s = spiel(kopf, karte);
    for _ in 0..200 {
        if s.f[0].zustand == crate::figur::Zustand::Schiebt { break; }
        lauf(&mut s, 1, ein(1.0, 0.0, false));
    }
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    s
}

fn ort(s: &Spiel) -> (i32, i32) { (s.w.dinge[0].x, s.w.dinge[0].y) }

#[test]
fn heben_tragen_abstellen() {
    let mut s = davor("crate k", "..............\n..............\n..............\n.@.k..........\n##############");
    let (fuss, h) = (s.f[0].fuss(), s.f[0].h);
    assert_eq!(s.heben(0), Some(0));
    assert_eq!((s.f[0].fuss(), s.f[0].h), (fuss, h + 16));
    // Sie haelt niemanden auf und geht ueber dem Kopf mit.
    lauf(&mut s, 60, ein(1.0, 0.0, false));
    let f = &s.f[0];
    assert_eq!((ort(&s), f.fuss()), ((f.mitte() - 8, f.fuss() - h - 16), fuss));
    let neu = s.w.dinge[0].neu;
    assert!((neu.0 - f.neu.0).abs() < 0.01 && neu.1 == f.neu.1 - h as f64, "{neu:?}");
    assert_eq!(s.heben(0), None, "nur eine");
    // Mit vx 0 steht sie danach vor ihr.
    let x = s.f[0].x + s.f[0].w;
    assert!(s.werfen(0, 0.0, 0.0));
    assert_eq!((s.f[0].fuss(), s.f[0].h), (fuss, h));
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert_eq!((ort(&s), s.w.dinge[0].da, s.f[0].last), ((x, fuss - 16), true, None));
    assert!(!s.werfen(0, 0.0, 0.0), "die Haende sind leer");
}

#[test]
fn nur_wenn_es_geht() {
    // Keine da, zu schwer, zu niedrig, in der Luft.
    let mut s = davor("crate k\n  heavy", "..........\n..........\n..........\n.@.k......\n##########");
    assert_eq!(s.heben(0), None);
    let mut s = davor("crate k", "##########\n..........\n.@.k......\n##########");
    assert_eq!((s.heben(0), s.w.dinge[0].da), (None, true));
    let mut s = davor("crate k", "..........\n..........\n..........\n@.......k.\n##########");
    s.f[0].blick = -1;
    assert_eq!(s.heben(0), None);
    // Vor einer Wand ist kein Platz zum Abstellen.
    let mut s = davor("crate k", "......#...\n......#...\n......#...\n.@.k..#...\n##########");
    assert_eq!(s.heben(0), Some(0));
    lauf(&mut s, 120, ein(1.0, 0.0, false));
    assert!(!s.werfen(0, 200.0, 0.0) && s.f[0].last.is_some());
    lauf(&mut s, 1, ein(-1.0, 0.0, false));
    assert!(s.werfen(0, 200.0, 0.0));
    // Unter den Fuessen: sie steht danach auf dem Boden.
    let mut s = spiel("crate k", ".......\n.......\n.......\n.......\n@..k...\n#######");
    s.f[0].versetzen(56, 64);
    lauf(&mut s, 5, ein(0.0, 0.0, false));
    assert_eq!(s.heben(0), Some(0));
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].fuss(), s.f[0].boden), (80, true));
}

#[test]
fn von_einem_stapel_die_oberste() {
    let mut s = spiel("crate k", "..........\n..........\n..........\n...k......\n.@.k......\n##########");
    s.f[0].versetzen(41, 80);
    (s.f[0].blick, s.f[0].vx) = (1, 0.0);
    lauf(&mut s, 2, ein(0.0, 0.0, false));
    let oben = if s.w.dinge[0].y < s.w.dinge[1].y { 0 } else { 1 };
    assert_eq!(s.heben(0), Some(oben));
}

#[test]
fn werfen_trifft_und_haelt_an() {
    let karte = "................\n................\n................\n.@.k.....g.......\n################";
    let mut s = davor("crate k\nenemy g\n  health 2", karte);
    let g = s.w.wesen[0];
    let start = s.heben(0).unwrap();
    assert!(s.werfen(0, 260.0, -120.0));
    let m = lauf(&mut s, 90, ein(0.0, 0.0, false));
    assert_eq!((s.w.dinge[g].leib.as_ref().unwrap().leben, m.iter().filter(|m| **m == "hit").count()), (1, 1));
    // Sie blieb vor ihm liegen und steckt in niemandem.
    let (k, e) = (&s.w.dinge[start], &s.w.dinge[g]);
    assert!(k.da && k.v.0 == 0.0 && !k.trifft(e.x, e.y, e.w, e.h) && k.x > 100, "{}", k.x);
    // Ein Wurf bricht, was ein Hieb bricht, und prallt an allem anderen ab.
    let mut s = davor("crate k\nblock b\n  hit", "................\n................\n........b.......\n.@.k....b.......\n################");
    s.heben(0).unwrap();
    assert!(s.werfen(0, 300.0, -60.0));
    lauf(&mut s, 120, ein(0.0, 0.0, false));
    assert!(s.w.dinge.iter().any(|d| !d.da));
    assert!(ort(&s).0 < 144, "{:?}", ort(&s));
}

#[test]
fn nach_oben_bis_zur_decke() {
    let mut s = davor("crate k", "############\n............\n............\n............\n............\n.@.k........\n############");
    s.heben(0).unwrap();
    assert!(s.werfen(0, 0.0, -600.0));
    let mut oben = 999;
    for _ in 0..200 { lauf(&mut s, 1, ein(0.0, 0.0, false)); oben = oben.min(ort(&s).1); }
    assert_eq!((oben, ort(&s).1), (16, 80));
}

#[test]
fn wer_stirbt_laesst_sie_zurueck() {
    let karte = "..............\n..............\n..............\n.@.k..........\n##############";
    let mut s = davor("crate k", karte);
    s.heben(0).unwrap();
    let h = s.f[0].h;
    s.f[0].sterben(&mut vec![]);
    assert_eq!(s.f[0].h, h - 16);
    lauf(&mut s, 2, ein(0.0, 0.0, false));
    assert!(!s.w.dinge[0].getragen && !s.w.dinge[0].da);
    lauf(&mut s, 130, ein(0.0, 0.0, false));
    assert_eq!((s.w.dinge[0].da, ort(&s)), (true, (48, 48)));
    // Faengt alles neu an, liegt sie gleich wieder da.
    let mut s = davor("crate k", karte);
    s.heben(0).unwrap();
    s.wieder().unwrap();
    assert_eq!((s.w.dinge[0].da, s.w.dinge[0].getragen, ort(&s), s.f[0].h), (true, false, (48, 48), 22));
    // Und im Spielstand fehlt sie nicht.
    let mut s = davor("crate k", karte);
    s.heben(0).unwrap();
    let stand = s.sichern();
    s.laden(&stand).unwrap();
    assert!(s.w.dinge[0].da);
    // Nimmt das Programm sie weg, sind die Haende leer und sie kommt nicht wieder.
    s.f[0].blick = 1;
    let mut s = davor("crate k", karte);
    s.heben(0).unwrap();
    s.entfernen(0);
    lauf(&mut s, 200, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].last, s.f[0].h, s.w.dinge[0].da), (None, 22, false));
}

#[test]
fn an_der_last_tut_nichts_weh() {
    // Ein Falter auf Hoehe der Kiste: er trifft nur sie.
    let mut s = davor("crate k\nenemy f\n  fly", "..........\n..........\n..........\n..........\n.@.k......\n##########");
    s.heben(0).unwrap();
    let (x, y) = (s.f[0].mitte(), s.f[0].y);
    let i = s.hinzu(0, 1, x, y + 8).unwrap().unwrap();
    lauf(&mut s, 5, ein(0.0, 0.0, false));
    assert!(s.w.dinge[i].da && s.w.dinge[i].trifft(s.f[0].x, s.f[0].y, s.f[0].w, s.f[0].h) && !s.f[0].tot());
}

#[test]
fn was_davor_steht_bekommt_sie_ab() {
    // Dicht vor ihr: ein Treffer, aber Platz ist dort keiner.
    let mut s = davor("crate k\nenemy g\n  health 2\n  damage 0", "..............\n..............\n..............\n.@.k..........\n##############");
    s.heben(0).unwrap();
    let (x, fuss) = (s.f[0].x + s.f[0].w + 10, s.f[0].fuss());
    let g = s.hinzu(0, 1, x, fuss - 10).unwrap().unwrap();
    assert!(!s.werfen(0, 200.0, 0.0));
    assert_eq!((s.w.dinge[g].leib.as_ref().unwrap().leben, s.f[0].last.is_some()), (1, true));
    // Ein anderer Spieler haelt sie nur auf.
    let mut s = davor("crate k", "................\n................\n................\n@...k...........\n################");
    s.heben(0).unwrap();
    s.spieler(2).unwrap();
    s.f[1].versetzen(140, 64);
    assert!(s.werfen(0, 300.0, -60.0));
    lauf(&mut s, 120, ein(0.0, 0.0, false));
    assert_eq!((s.f[1].mitte(), s.f[1].tot()), (140, false));
    assert!(ort(&s).0 + 16 <= s.f[1].x && s.w.dinge[0].da, "{:?}", ort(&s));
}

#[test]
fn gelandet_rutscht_sie_nicht() {
    let mut s = davor("crate k", "....................\n....................\n....................\n@..k................\n####################");
    s.heben(0).unwrap();
    let x = s.f[0].x;
    assert!(s.werfen(0, 200.0, -140.0));
    lauf(&mut s, 80, ein(0.0, 0.0, false));
    let da = ort(&s);
    assert!(da.0 > x + 70 && da.1 == 48, "{da:?}");
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert_eq!(ort(&s), da);
    // Auch von einer Kante aus, auf der sie schon liegt, fliegt sie hoch.
    let mut s = davor("hero\n  size 12 16\ncrate k", "..........\n..........\n..........\n..........\n.@.k......\n##########");
    s.heben(0).unwrap();
    s.w.kacheln[4 * 10 + 3].art = crate::welt::Art::Fest;
    s.f[0].x = 48 - s.f[0].w;
    assert!(s.werfen(0, 0.0, -200.0));
    lauf(&mut s, 10, ein(0.0, 0.0, false));
    assert!(ort(&s).1 < 44, "{:?}", ort(&s));
}

#[test]
fn mit_last_duckt_sie_sich_nicht_und_versetzt_ist_sie_leer() {
    let mut s = davor("hero\n  duck 12\ncrate k", "..............\n..............\n..............\n.@.k..........\n##############");
    s.heben(0).unwrap();
    lauf(&mut s, 10, ein(0.0, 1.0, false));
    assert_eq!(s.f[0].h, 38);
    s.f[0].versetzen(100, 64);
    assert_eq!((s.f[0].h, s.f[0].fuss(), s.f[0].last), (22, 64, None));
}

/// Heben und Werfen mit allem anderen zugleich: nie steckt etwas ineinander.
#[test]
fn zufall_steckt_nie_ineinander() {
    for saat in 1..=60 {
        let mut z = Z(saat * 7919);
        let mut q = String::new();
        for y in 0..8 {
            for x in 0..18 {
                q.push(match (y, z.n(12)) { (5, _) if x == 1 => '.', (6, _) if x == 1 => '@', (7, _) => '#', (_, 0) if y < 6 => '#', (2.., 1 | 2) => 'k', (_, 3) if y > 3 => 'g', _ => '.' });
            }
            q.push('\n');
        }
        let mut s = spiel("crate k\nenemy g\n  walk\n  health 9", &q);
        s.spieler(2).unwrap();
        let mut getragen = 0;
        for _ in 0..300 {
            let e = ein(z.n(3) as f64 - 1.0, 0.0, z.n(4) == 0);
            s.f[1].eingeben(ein(z.n(3) as f64 - 1.0, 0.0, z.n(4) == 0));
            lauf(&mut s, 10, e);
            for p in 0..2 {
                if z.n(2) == 0 { s.heben(p); } else { s.werfen(p, z.n(400) as f64, -(z.n(300) as f64)); }
                if s.f[p].tot() { s.wieder().unwrap(); }
            }
            getragen += s.w.dinge.iter().filter(|d| d.getragen).count();
            for f in &s.f { assert!(f.tot() || !s.w.fest(f.x, f.y, f.w, f.h), "{saat}: Figur in {:?}", (f.x, f.y, f.last)); }
            let kisten: Vec<_> = s.w.kisten.iter().map(|&i| &s.w.dinge[i]).filter(|d| d.da).collect();
            for (n, a) in kisten.iter().enumerate() {
                assert!(!s.w.kacheln_fest(a.x, a.y, a.w, a.h), "{saat}");
                assert!(kisten[..n].iter().all(|b| !a.trifft(b.x, b.y, b.w, b.h)), "{saat}");
            }
        }
        if saat == 1 { assert!(getragen > 0); }
    }
}
