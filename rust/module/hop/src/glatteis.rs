//! Glatter Boden: ausrutschen, hinuntergleiten, hinaufkommen.

use crate::figur::Zustand;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};
use crate::welt::{Art, Kachel};

/// `e` ist die Schraege, `i` der Boden, beide mit diesem Halt.
fn glatt(kopf: &str, halt: &str, karte: &str) -> Spiel {
    let mut q = format!("{kopf}\nlevel a\n  e = slope_down grip {halt}\n  a = slope_up grip {halt}\n  i = solid grip {halt}\n  n = bridge_down grip {halt}\n");
    q += &format!("  l = slope_down_high grip {halt}\n  L = slope_down_low grip {halt}\n");
    for n in ["p", "w"] { if kopf.contains(&format!(" {n}\n")) { q += &format!("  {n} = {n}\n"); } }
    q += "  map\n";
    for z in karte.split_whitespace() { q += &format!("    {z}\n"); }
    let k = lesen(&q, "t").unwrap();
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

const HANG: &str = "...............\n..@............\n##e............\n###e...........\n####e..........\n#####e.........\n######iiiiiiii#";

#[test]
fn auf_einer_glatten_schraege_gleitet_sie_hinunter() {
    let mut s = glatt("", "0.12", HANG);
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert!(s.f[0].boden && s.f[0].vx > 30.0, "{:?}", s.f[0]);
    assert_eq!(s.f[0].zustand, Zustand::Schlittert);
    // Unten rutscht sie aus, bis sie steht.
    lauf(&mut s, 600, ein(0.0, 0.0, false));
    assert!(s.f[0].mitte() > 130 && s.f[0].vx == 0.0, "{:?}", s.f[0]);
    assert_eq!(s.f[0].zustand, Zustand::Steht);
    // Eine gewoehnliche Schraege haelt, auch eine, die nur etwas glatt ist.
    for halt in ["1", "0.3"] {
        let mut s = glatt("", halt, HANG);
        lauf(&mut s, 30, ein(0.0, 0.0, false));
        let x = s.f[0].x;
        lauf(&mut s, 200, ein(0.0, 0.0, false));
        assert_eq!((s.f[0].x, s.f[0].zustand), (x, Zustand::Steht), "{halt}");
    }
}

#[test]
fn jede_schraege_zieht_bergab() {
    for (karte, hin) in [
        ("......\n..@...\n##e...\n###e..\n######", 1),
        ("......\n...@..\n...a##\n..a###\n######", -1),
        ("......\n..@...\n..n...\n...n..\n######", 1),
        ("......\n..@...\n##lL..\n######", 1),
    ] {
        let mut s = glatt("", "0.1", karte);
        let x = s.f[0].x;
        lauf(&mut s, 70, ein(0.0, 0.0, false));
        assert!((s.f[0].x - x) * hin > 4, "{karte} {}", s.f[0].x - x);
    }
}

#[test]
fn schneller_als_das_anderthalbfache_wird_sie_nicht() {
    let mut karte = "@".to_string() + &".".repeat(40);
    for n in 0..39 { karte += &format!("\n{}e{}", "#".repeat(n), ".".repeat(40 - n)); }
    karte += &format!("\n{}", "#".repeat(41));
    let mut s = glatt("hero\n  speed 100", "0.1", &karte);
    let mut v: f64 = 0.0;
    for _ in 0..300 { lauf(&mut s, 1, ein(0.0, 0.0, false)); v = v.max(s.f[0].vx); }
    assert!(s.f[0].boden && v <= 150.0 && v > 148.0, "{v} {:?}", s.f[0]);
}

#[test]
fn hinauf_nur_mit_anlauf() {
    let karte = |start: &str| format!("...............\n...............\n............###\n...........a###\n..........a####\n.{start}a#####\n###############");
    // Aus dem Stand kommt sie nicht weit, mit Anlauf schon.
    let mut s = glatt("", "0.12", &karte(".......@"));
    lauf(&mut s, 300, ein(1.0, 0.0, false));
    assert!(s.f[0].fuss() > 70, "{:?}", s.f[0]);
    let mut s = glatt("hero\n  speed 260", "0.12", &karte("@......."));
    let mut oben = 999;
    for _ in 0..200 { lauf(&mut s, 1, ein(1.0, 0.0, false)); oben = oben.min(s.f[0].fuss()); }
    assert_eq!(oben, 48);
    // Mit Steigeisen geht es immer.
    let mut s = glatt("hero\n  grip 1", "0.12", &karte(".......@"));
    lauf(&mut s, 120, ein(1.0, 0.0, false));
    assert_eq!(s.f[0].fuss(), 48);
}

#[test]
fn je_glatter_desto_weiter_rutscht_sie() {
    let weg = |halt: &str| {
        let mut s = glatt("", halt, &format!(".@{0}\n{1}", ".".repeat(60), "i".repeat(62)));
        while s.f[0].x < 300 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
        let x = s.f[0].x;
        lauf(&mut s, 5, ein(0.0, 0.0, false));
        let z = s.f[0].zustand;
        lauf(&mut s, 400, ein(0.0, 0.0, false));
        (s.f[0].x - x, z)
    };
    let w: Vec<_> = ["1", "0.4", "0.12"].iter().map(|h| weg(h)).collect();
    assert!(w[0].0 < 10 && w[1].0 > 2 * w[0].0 && w[2].0 > 2 * w[1].0, "{w:?}");
    assert_eq!((w[0].1, w[1].1), (Zustand::Laeuft, Zustand::Schlittert));
}

#[test]
fn eine_wand_haelt_sie_ruhig() {
    // Gegen die Wand gezogen steht sie, ohne zu zappeln.
    let mut s = glatt("", "0.1", ".....\n.@#..\n.e#..\n#####");
    lauf(&mut s, 200, ein(0.0, 0.0, false));
    for _ in 0..60 {
        lauf(&mut s, 1, ein(0.0, 0.0, false));
        assert_eq!((s.f[0].vx, s.f[0].zustand), (0.0, Zustand::Steht));
    }
}

#[test]
fn auch_ein_brett_und_eine_kiste_sind_glatt() {
    for (kopf, karte) in [
        ("platform p\n  size 640 8\n  grip 0.1", format!(".@{0}\np.{0}\n..{0}\n##{0}", ".".repeat(60))),
        ("crate w\n  size 640 16\n  grip 0.1", format!(".@{0}\n..{0}\n{0}w{0}\n{1}", ".".repeat(21), "#".repeat(43))),
    ] {
        let mut s = glatt(&format!("{kopf}\n"), "1", &karte);
        lauf(&mut s, 60, ein(0.0, 0.0, false));
        lauf(&mut s, 60, ein(1.0, 0.0, false));
        let v = s.f[0].vx;
        lauf(&mut s, 6, ein(0.0, 0.0, false));
        assert!(s.f[0].boden && v > 40.0 && s.f[0].vx > v - 10.0, "{kopf} {v} {}", s.f[0].vx);
    }
}

#[test]
fn glatte_kacheln_bleiben_im_stand() {
    let mut s = glatt("", "0.12", HANG);
    let neu = Kachel { glatt: 70, ..Kachel::neu(Art::Fest, 35) };
    assert!(s.kachel_setzen(6 * 15 + 7, neu));
    let t = s.sichern();
    s.kachel_setzen(6 * 15 + 7, Kachel::neu(Art::Leer, 0));
    s.laden(&t).unwrap();
    assert_eq!(s.w.kacheln[6 * 15 + 7], neu);
    // Ein Stand von frueher kennt nur die Art.
    s.laden(&t.replace("\"solid\",35,70]", "\"ice\",35]")).unwrap();
    assert_eq!(s.w.kacheln[6 * 15 + 7], Kachel::neu(Art::Eis, 35));
}

#[test]
fn ein_geist_schlittert_als_bremsen() {
    let mut s = glatt("", "0.12", HANG);
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    let t = s.spur.as_ref().unwrap().text("a");
    s.geister.push(crate::spur::Spur::aus(&t).unwrap().0);
    assert_eq!(s.geist(0).1, Some(Zustand::Bremst));
}

#[test]
fn ein_panzer_liegt_auf_eis_fest() {
    let mut s = glatt("enemy w\n  size 10 10\n  shell 200\n  stomp 1\n", "0.1", "........\n.@......\n........\n..w.....\n##e.....\n###e....\n########");
    lauf(&mut s, 5, ein(0.0, 0.0, false));
    s.w.dinge[0].panzer = Some(0);
    lauf(&mut s, 40, ein(0.0, 0.0, false));
    let x = s.w.dinge[0].x;
    lauf(&mut s, 300, ein(0.0, 0.0, false));
    assert_eq!(s.w.dinge[0].x, x);
}

#[test]
fn fehler_beim_halt() {
    for (q, satz) in [
        ("level a\n  e = slope_up grip 2", "t:2: grip muss 0 bis 1 sein, nicht 2"),
        ("level a\n  e = slope_up grip", "t:2: grip: es fehlt eine Zahl"),
        ("level a\n  e = slope_up glatt", "t:2: am Ende steht noch 'glatt'"),
        ("level a\n  e = slope_up grip 1 2", "t:2: am Ende steht noch '2'"),
        ("crate k\nlevel a\n  e = k grip 1", "t:3: grip steht hier nur bei einer Kachel -- bei k gehoert es unter den Kopf"),
        ("crate k\n  grip -1", "t:2: grip muss 0 bis 1 sein, nicht -1"),
    ] {
        assert_eq!(lesen(q, "t").unwrap_err(), satz);
    }
}
