//! Das Spielgefuehl als Pruefung: jeder Fall laesst ein kleines Level laufen.

use crate::figur::{Eingabe, Zustand};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};
use crate::welt::{Kachel, ARTEN};

fn spiel(kopf: &str, karte: &str) -> Spiel {
    let mut q = format!("{kopf}\nlevel a\n  s = slope_up_low\n  S = slope_up_high\n  z = slope_down_high\n  Z = slope_down_low\n  i = ice\n  b = belt_right\n");
    if kopf.contains("platform p") { q += "  p = p\n"; }
    if kopf.contains("item o") { q += "  o = o\n"; }
    if kopf.contains("mark m") { q += "  m = m\n"; }
    q += "  map\n";
    for z in karte.split_whitespace() { q += &format!("    {z}\n"); }
    let k = lesen(&q, "t").unwrap();
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

pub fn ein(x: f64, y: f64, sprung: bool) -> Eingabe { Eingabe { x, y, sprung, ..Default::default() } }

/// `n` Schritte mit dieser Eingabe; liefert die Ereignisse.
pub fn lauf(s: &mut Spiel, n: usize, e: Eingabe) -> Vec<&'static str> {
    s.f[0].eingeben(e);
    for _ in 0..n { s.schritt(1.0 / 120.0); }
    s.warten.drain(..).map(|e| e.art).collect()
}

pub struct Z(pub u64);
impl Z { pub fn n(&mut self, m: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) % m } }

#[test]
fn sprunghoehe_gilt_bei_jeder_bildrate() {
    for hoehe in [24, 56, 90] {
        for fps in [30.0, 60.0, 144.0] {
            let mut s = spiel(&format!("hero\n  jump_height {hoehe}"), &format!("{}.@.. ####", "....\n".repeat(10)));
            lauf(&mut s, 60, ein(0.0, 0.0, false));
            let (fuss, mut oben) = (s.f[0].fuss(), 0);
            s.f[0].eingeben(ein(0.0, 0.0, true));
            for _ in 0..fps as i32 { s.schritt(1.0 / fps); oben = oben.max(fuss - s.f[0].fuss()); }
            assert!((oben - hoehe).abs() <= 1, "{oben} statt {hoehe} bei {fps}");
        }
    }
}

#[test]
fn loslassen_kuerzt_den_sprung() {
    let mut s = spiel("", &format!("{}.@.. ####", "....\n".repeat(10)));
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    lauf(&mut s, 8, ein(0.0, 0.0, true));
    let (fuss, mut oben) = (s.f[0].fuss(), 999);
    for _ in 0..100 { lauf(&mut s, 1, ein(0.0, 0.0, false)); oben = oben.min(s.f[0].fuss()); }
    assert!(fuss - oben < 16, "{}", fuss - oben);
}

#[test]
fn schraegen_bleibt_sie_auf_dem_boden_und_gleich_schnell() {
    // hinauf und hinunter, steil und flach, und darauf stehen
    let karte = ".............................\n.@...../####\\......sS##zZ....\n#############################";
    let mut s = spiel("", karte);
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    let mut weg = vec![];
    let mut tiefste = (0, 999);
    for _ in 0..340 {
        let x = s.f[0].x;
        lauf(&mut s, 1, ein(1.0, 0.0, false));
        assert!(s.f[0].boden, "in der Luft bei {}", s.f[0].mitte());
        assert_eq!(s.f[0].zustand, Zustand::Laeuft);
        tiefste.1 = tiefste.1.min(s.f[0].fuss());
        weg.push(s.f[0].x - x);
    }
    assert_eq!(tiefste.1, 16, "sie war oben");
    let schnitt: i32 = weg[60..].iter().sum();
    assert!((schnitt as f64 - 280.0 * 1.25).abs() <= 2.0, "{schnitt}");
    // Stehen auf der Schraege rutscht nicht.
    let mut s = spiel("", "....\n.@..\n....\n../#\n####");
    lauf(&mut s, 50, ein(0.0, 0.0, false));
    assert!(s.versetzen(0, 40, 40));
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    let x = s.f[0].x;
    lauf(&mut s, 200, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].x, s.f[0].boden), (x, true));
}

#[test]
fn plattformen_tragen_in_jede_richtung() {
    for (dx, dy) in [(96i32, 0i32), (-64, 0), (0, 64), (0, -32), (48, 48)] {
        for steg in ["", "\n  bridge"] {
            let kopf = format!("platform p\n  size 32 8\n  move {dx} {dy}\n  time 900\n  wait 200{steg}");
            let karte = format!("{}.......@............\n......p.............\n{}####################", "....................\n".repeat(5), "....................\n".repeat(7));
            let mut s = spiel(&kopf, &karte);
            lauf(&mut s, 20, ein(0.0, 0.0, false));
            let d = s.f[0].x - s.w.dinge[0].x;
            let mut bereich = (9999, -9999);
            for i in 0..1200 {
                lauf(&mut s, 1, ein(0.0, 0.0, false));
                assert_eq!((s.f[0].x - s.w.dinge[0].x, s.f[0].fuss()), (d, s.w.dinge[0].y), "{dx} {dy} {steg} Schritt {i}");
                assert!(s.f[0].boden && s.f[0].zustand == Zustand::Steht);
                bereich = (bereich.0.min(s.w.dinge[0].x + s.w.dinge[0].y), bereich.1.max(s.w.dinge[0].x + s.w.dinge[0].y));
            }
            assert_eq!(bereich.1 - bereich.0, (dx + dy).abs(), "sie faehrt den ganzen Weg");
        }
    }
}

/// Der Weg darf Ecken haben, und `loop` schliesst ihn.
#[test]
fn plattformen_fahren_um_ecken() {
    for (weg, orte) in [
        // zurueck geht es denselben Weg
        ("move 32 0
  move 0 -32
  time 800", vec![(48, (128, 80)), (96, (128, 48)), (120, (128, 48)), (168, (128, 80)), (216, (96, 80)), (240, (96, 80)), (288, (128, 80))]),
        // ein Dreieck mit 40, 30 und 50 Pixeln, eines je Schritt
        ("move 40 0
  move 0 -30
  loop
  time 1000", vec![(40, (136, 80)), (70, (136, 50)), (95, (116, 65)), (120, (96, 80)), (144, (96, 80)), (184, (136, 80))]),
    ] {
        let karte = format!("{}.......@............
......p.............
{}####################", "....................
".repeat(4), "....................
".repeat(7));
        let mut s = spiel(&format!("platform p
  size 32 8
  wait 200
  {weg}"), &karte);
        let mut lage = None;
        for i in 1..=600 {
            let (x, y) = (s.w.dinge[0].x, s.w.dinge[0].y);
            lauf(&mut s, 1, ein(0.0, 0.0, false));
            let p = &s.w.dinge[0];
            assert!((p.x - x).abs() <= 1 && (p.y - y).abs() <= 1, "kein Sprung: {x} {y} {} {}", p.x, p.y);
            if let Some(o) = orte.iter().find(|o| o.0 == i) { assert_eq!((p.x, p.y), o.1, "{weg} Schritt {i}"); }
            let l = (s.f[0].x - p.x, s.f[0].fuss() - p.y);
            if i > 20 { assert_eq!(*lage.get_or_insert(l), l, "sie faehrt um jede Ecke mit, Schritt {i}"); }
        }
    }
    // Was ein Absprung mitnimmt: 64 Pixel in 800 ms, erst nach rechts, dann hinauf.
    let mut s = spiel("platform p
  move 0 0
  move 32 0
  move 0 -32
  time 800", "@.....
......
..p...
######");
    let t = s.w.tempo(0);
    assert!((t.0 - 80.0).abs() < 1e-9 && t.1 == 0.0, "{t:?}");
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    let t = s.w.tempo(0);
    assert!((t.1 + 80.0).abs() < 1e-9 && t.0 == 0.0, "{t:?}");
    // Schluss in einem Punkt, der schon der Anfang ist, und ein Weg ohne Laenge.
    for weg in ["move 32 0\n  move -32 0\n  loop", "move 0 0", "wait 100\n  loop"] {
        let mut s = spiel(&format!("platform p\n  {weg}"), ".@....\n......\np.....\n######");
        lauf(&mut s, 300, ein(0.0, 0.0, false));
        assert!(s.w.dinge[0].y == 32 && (0..=32).contains(&s.w.dinge[0].x), "{weg}");
    }
}

#[test]
fn plattform_schiebt_und_zerquetscht() {
    // Der Weg ist frei: sie schiebt.
    let mut s = spiel("platform p\n  size 16 16\n  move 64 0\n  time 1000", "............\np.@.........\n############");
    lauf(&mut s, 100, ein(0.0, 0.0, false));
    assert!(!s.f[0].tot() && s.f[0].x == s.w.dinge[0].x + 16);
    // Am Ende steht eine Wand.
    let mut s = spiel("platform p\n  size 16 16\n  move 64 0\n  time 1000", ".........\np.@.#####\n#########");
    let m = lauf(&mut s, 120, ein(0.0, 0.0, false));
    assert_eq!(m, ["crush", "dead"]);
    assert_eq!(s.f[0].zustand, Zustand::Tot);
}

#[test]
fn nie_in_einer_wand_auch_in_verrueckten_leveln() {
    let mut z = Z(0x2545F4914F6CDD1D);
    for runde in 0..60 {
        let mut s = spiel("hero\n  dash 400\n  wall_slide 60\n  wall_jump 160\n  ledge 200\n  air_jumps 1\n  duck 12\n  health 999999\n  safe 0\nplatform p\n  size 32 8\n  move 40 -24\n  time 700\n  wait 100",
            &format!("{}.@.......p..........\n####################", "....p.........p.....\n".repeat(9)));
        s.f[0].gross = (6 + z.n(20) as i32, 14 + z.n(24) as i32);
        for i in 0..s.w.kacheln.len() {
            if z.n(100) < 45 && i % 20 != 1 { s.w.kacheln[i] = Kachel { glatt: z.n(101) as u8, ..Kachel::neu(ARTEN[z.n(ARTEN.len() as u64) as usize].1, 0) }; }
        }
        let _ = s.wieder();
        for schritt in 0..3000 {
            if z.n(12) == 0 {
                s.f[0].eingeben(Eingabe { x: z.n(3) as f64 - 1.0, y: z.n(3) as f64 - 1.0, sprung: z.n(2) == 0, rennen: false, dash: z.n(9) == 0 });
            }
            if z.n(200) == 0 { s.f[0].stossen(z.n(2000) as f64 - 1000.0, z.n(2000) as f64 - 1000.0); }
            let vorher = s.w.fest(s.f[0].x, s.f[0].y, s.f[0].w, s.f[0].h);
            s.schritt(1.0 / 120.0);
            assert!(vorher || s.f[0].tot() || !s.w.fest(s.f[0].x, s.f[0].y, s.f[0].w, s.f[0].h), "Runde {runde} Schritt {schritt} {:?}", s.f);
            if s.f[0].tot() && s.wieder().is_err() { break; }
        }
    }
}

#[test]
fn gleiche_eingaben_gleiche_welt() {
    let bau = || {
        let mut s = spiel("hero\n  dash 300\n  air_jumps 1\nplatform p\n  move 60 0",
            &format!("{}...@....p...../###..\n####################", "........====........\n....................\n".repeat(4)));
        let mut z = Z(99);
        for _ in 0..10_000 {
            if z.n(10) == 0 { s.f[0].eingeben(Eingabe { x: z.n(3) as f64 - 1.0, y: 0.0, sprung: z.n(2) == 0, rennen: false, dash: z.n(5) == 0 }); }
            s.schritt(1.0 / 60.0);
        }
        format!("{:?} {:?} {}", s.f, s.w.dinge, s.w.zeit)
    };
    assert_eq!(bau(), bau());
}

#[test]
fn nachsicht_an_der_kante_und_vor_der_landung() {
    let karte = "............\n............\n............\n.@..........\n###.........\n............\n............\n............\n............\n############";
    for (spaet, erwartet) in [(8, true), (14, false)] {
        let mut s = spiel("", karte);
        lauf(&mut s, 30, ein(0.0, 0.0, false));
        while s.f[0].boden { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
        lauf(&mut s, spaet, ein(1.0, 0.0, false));
        assert_eq!(lauf(&mut s, 2, ein(1.0, 0.0, true)).contains(&"jump"), erwartet, "{spaet} Schritte nach der Kante");
    }
    for (frueh, erwartet) in [(10, true), (20, false)] {
        let mut s = spiel("", karte);
        lauf(&mut s, 30, ein(0.0, 0.0, false));
        s.versetzen(0, 100, 100);
        lauf(&mut s, 1, ein(0.0, 0.0, false));
        // so lange faellt sie von hier
        let mut probe = 0;
        while !s.f[0].boden { lauf(&mut s, 1, ein(0.0, 0.0, false)); probe += 1; }
        s.versetzen(0, 100, 100);
        s.f[0].vy = 0.0;
        s.f[0].boden = false;
        lauf(&mut s, 1 + probe - frueh, ein(0.0, 0.0, false));
        assert_eq!(lauf(&mut s, frueh + 5, ein(0.0, 0.0, true)).contains(&"jump"), erwartet, "{frueh} Schritte vor der Landung");
    }
}

#[test]
fn durch_flaechen_hinauf_und_hinunter() {
    let mut s = spiel("", "......\n......\n......\n......\n======\n......\n.@....\n######");
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    lauf(&mut s, 100, ein(0.0, 0.0, true));
    assert_eq!((s.f[0].fuss(), s.f[0].boden), (64, true));
    lauf(&mut s, 1, ein(0.0, 1.0, false));
    lauf(&mut s, 100, ein(0.0, 1.0, true));
    assert_eq!((s.f[0].fuss(), s.f[0].boden), (112, true));
}

#[test]
fn leiter_hinauf_und_oben_stehen_bleiben() {
    let mut s = spiel("", ".......\n.......\n.......\n...H...\n...H...\n...H...\n.@.H...\n#######");
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    while s.f[0].mitte() < 54 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    lauf(&mut s, 20, ein(0.0, -1.0, false));
    assert_eq!(s.f[0].zustand, Zustand::Klettert);
    let y = s.f[0].y;
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].zustand, s.f[0].y, s.f[0].mitte()), (Zustand::Klettert, y, 56), "sie haelt sich fest und rueckt zur Mitte");
    lauf(&mut s, 200, ein(0.0, -1.0, false));
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].fuss(), s.f[0].boden, s.f[0].zustand), (48, true, Zustand::Steht));
    lauf(&mut s, 200, ein(0.0, 1.0, false));
    assert_eq!((s.f[0].fuss(), s.f[0].boden), (112, true), "und wieder hinunter");
}

#[test]
fn wasser_traegt_und_laesst_hinaus() {
    let mut s = spiel("", "........\n........\n........\n@.......\n#~~~~~~#\n#~~~~~~#\n#~~~~~~#\n########");
    assert!(lauf(&mut s, 60, ein(1.0, 0.0, false)).contains(&"splash"));
    assert_eq!(s.f[0].zustand, Zustand::Schwimmt);
    lauf(&mut s, 60, ein(0.0, 1.0, false));
    let tief = s.f[0].y;
    lauf(&mut s, 100, ein(0.0, -1.0, false));
    assert!(s.f[0].y < tief - 8);
    for _ in 0..6 { lauf(&mut s, 2, ein(1.0, -1.0, false)); lauf(&mut s, 20, ein(1.0, -1.0, true)); }
    let mut oben = 999;
    for i in 0..200 { lauf(&mut s, 1, ein(1.0, -1.0, i % 20 < 10)); oben = oben.min(s.f[0].fuss()); }
    assert!(oben < 64, "sie springt heraus: {oben}");
}

#[test]
fn wandsprung_rutschen_und_luftsprung() {
    let karte = format!("{}#@.#\n####", "#..#\n".repeat(14));
    let mut s = spiel("hero\n  wall_slide 50\n  wall_jump 180\n  air_jumps 1", &karte);
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    lauf(&mut s, 60, ein(-1.0, 0.0, true));
    lauf(&mut s, 60, ein(-1.0, 0.0, false));
    assert_eq!(s.f[0].zustand, Zustand::Rutscht);
    assert!(s.f[0].vy <= 50.0);
    let fuss = s.f[0].fuss();
    assert!(lauf(&mut s, 3, ein(-1.0, 0.0, true)).contains(&"jump"));
    assert!(s.f[0].vx > 100.0 && s.f[0].blick == 1, "von der Wand weg");
    lauf(&mut s, 30, ein(1.0, 0.0, true));
    assert!(s.f[0].fuss() < fuss - 30);
    // Ein Luftsprung, nicht zwei.
    let mut s = spiel("hero\n  air_jumps 1", &format!("{}.....@......\n############", "............\n".repeat(12)));
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    let mut n = 0;
    for _ in 0..3 { n += lauf(&mut s, 10, ein(0.0, 0.0, true)).len(); lauf(&mut s, 10, ein(0.0, 0.0, false)); }
    assert_eq!(n, 2);
}

#[test]
fn an_kanten_festhalten() {
    let karte = "..............\n..............\n......####....\n......####....\n......####....\n......####....\n..@...####....\n##############";
    let kopf = "hero\n  ledge 250\n  jump_height 70";
    // Wer gegen die Wand springt, haengt danach mit dem Kopf an ihrer Kante.
    let haengt = |kopf: &str, karte: &str, dx: f64| {
        let mut s = spiel(kopf, karte);
        lauf(&mut s, 30, ein(0.0, 0.0, false));
        lauf(&mut s, 60, ein(dx, 0.0, false));
        let m = lauf(&mut s, 120, ein(dx, 0.0, true));
        (s, m)
    };
    let (s, m) = haengt(kopf, karte, 1.0);
    assert_eq!((m, s.f[0].zustand, s.f[0].y, s.f[0].x + s.f[0].w), (vec!["jump", "grab"], Zustand::Haengt, 32, 96));
    // Mehrere Pixel je Schritt: sie faellt an keiner Kante vorbei.
    for hoehe in 60..78 {
        let (s, _) = haengt(&format!("hero\n  ledge 250\n  jump_height {hoehe}"), karte, 1.0);
        assert_eq!((s.f[0].zustand, s.f[0].y), (Zustand::Haengt, 32), "{hoehe}");
    }
    let (s, _) = haengt("hero\n  jump_height 70", karte, 1.0);
    assert!(s.f[0].boden, "ohne ledge faellt sie");
    // Sie haelt sich ohne Taste, Hoch zieht sie hinauf, in 250 ms.
    let (mut s, _) = haengt(kopf, karte, 1.0);
    lauf(&mut s, 200, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].zustand, s.f[0].y), (Zustand::Haengt, 32));
    let mut n = 0;
    while !s.f[0].boden { lauf(&mut s, 1, ein(0.0, -1.0, false)); n += 1; assert!(n < 99 && !s.w.fest(s.f[0].x, s.f[0].y, s.f[0].w, s.f[0].h)); }
    assert!((28..=34).contains(&n), "{n} Schritte");
    lauf(&mut s, 20, ein(0.0, 0.0, false));
    assert_eq!((s.f[0].fuss(), s.f[0].mitte(), s.f[0].zustand), (32, 96, Zustand::Steht));
    // Runter laesst los, und sie greift nicht gleich wieder zu.
    let (mut s, _) = haengt(kopf, karte, 1.0);
    lauf(&mut s, 1, ein(0.0, 1.0, false));
    assert!(lauf(&mut s, 120, ein(1.0, 0.0, false)).contains(&"land") && s.f[0].boden);
    // Abwenden und springen geht noch.
    let (mut s, _) = haengt(kopf, karte, 1.0);
    lauf(&mut s, 4, ein(-1.0, 0.0, false));
    assert_eq!(lauf(&mut s, 4, ein(-1.0, 0.0, true)), ["jump"]);
    assert!(s.f[0].vy < 0.0);
    // Auch nach links; unter einer Decke ist kein Platz zum Hochziehen.
    let links: String = karte.lines().map(|z| z.chars().rev().collect::<String>() + "\n").collect();
    let (s, _) = haengt(kopf, &links, -1.0);
    assert_eq!((s.f[0].zustand, s.f[0].y, s.f[0].x), (Zustand::Haengt, 32, 128));
    let (s, _) = haengt(kopf, &karte.replacen("..............", "......####....", 1), 1.0);
    assert!(s.f[0].boden, "{:?}", s.f[0].zustand);
    // Eine Plattform nimmt mit, wer an ihr haengt, auch beim Hochziehen.
    for (dx, dy) in [(48, 0), (0, 8), (0, -8), (-32, 8)] {
        let mut s = spiel(&format!("hero\n  ledge 250\n  jump_height 84\nplatform p\n  size 32 96\n  move {dx} {dy}\n  time 900"),
            &format!("{0}{0}{0}..........p.........\n{0}{0}{0}{0}.......@............\n####################", "....................\n"));
        lauf(&mut s, 30, ein(0.0, 0.0, false));
        let mut e = ein(1.0, 0.0, true);
        for i in 0..2000 { lauf(&mut s, 1, e); e.sprung = i % 100 < 60; if s.f[0].griff.is_some() { break; } }
        let lage = (s.f[0].x - s.w.dinge[0].x, s.f[0].y - s.w.dinge[0].y);
        for i in 0..400 {
            lauf(&mut s, 1, ein(0.0, 0.0, false));
            assert_eq!((s.f[0].x - s.w.dinge[0].x, s.f[0].y - s.w.dinge[0].y, s.f[0].zustand), (lage.0, lage.1, Zustand::Haengt), "{dx} {dy} Schritt {i}");
        }
        lauf(&mut s, 50, ein(0.0, -1.0, false));
        assert!(s.f[0].boden && s.f[0].fuss() == s.w.dinge[0].y, "{dx} {dy} {:?}", s.f[0].zustand);
    }
}

#[test]
fn dash_einmal_je_luftfahrt() {
    let mut s = spiel("hero\n  dash 360\n  dash_time 150", &format!("{}.@...................\n####################", "....................\n".repeat(8)));
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    lauf(&mut s, 20, ein(0.0, 0.0, true));
    let (x, y) = (s.f[0].x, s.f[0].y);
    let d = Eingabe { x: 1.0, dash: true, sprung: true, ..Default::default() };
    assert_eq!(lauf(&mut s, 17, d), ["dash"]);
    assert!((s.f[0].x - x - 51).abs() <= 1 && s.f[0].y == y, "gerade hinueber: {} {}", s.f[0].x - x, s.f[0].y - y);
    lauf(&mut s, 6, ein(1.0, 0.0, true));
    assert_eq!(lauf(&mut s, 5, d).len(), 0, "der zweite erst nach dem Boden");
    lauf(&mut s, 200, ein(0.0, 0.0, false));
    assert_eq!(lauf(&mut s, 5, d), ["dash"], "am Boden wieder");
}

#[test]
fn ducken_unter_der_decke() {
    let mut s = spiel("hero\n  duck 14", "........\n.@.###..\n........\n########");
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    lauf(&mut s, 60, ein(1.0, 0.0, false));
    assert_eq!(s.f[0].x + s.f[0].w, 48, "im Stehen passt sie nicht darunter");
    lauf(&mut s, 80, ein(1.0, 1.0, false));
    assert_eq!((s.f[0].h, s.f[0].zustand), (14, Zustand::Geduckt));
    lauf(&mut s, 5, ein(0.0, 0.0, false));
    assert_eq!(s.f[0].h, 14, "unter der Decke bleibt sie geduckt");
    lauf(&mut s, 200, ein(1.0, 0.0, false));
    assert_eq!(s.f[0].h, 22);
}

#[test]
fn eis_und_band() {
    let mut weg = vec![];
    for boden in ["#", "i"] {
        let mut s = spiel("", &format!("{0}\n.@..{0}\n....{0}\n{1}", ".".repeat(60), boden.repeat(64)));
        lauf(&mut s, 60, ein(0.0, 0.0, false));
        while s.f[0].x < 300 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
        let x = s.f[0].x;
        lauf(&mut s, 300, ein(0.0, 0.0, false));
        weg.push(s.f[0].x - x);
    }
    assert!(weg[0] < 12 && weg[1] > 40, "{weg:?}");
    let mut s = spiel("hero\n  belt 60", "........\n.@......\nbbbbbbb#\n########");
    lauf(&mut s, 10, ein(0.0, 0.0, false));
    let x = s.f[0].x;
    lauf(&mut s, 60, ein(0.0, 0.0, false));
    assert_eq!(s.f[0].x - x, 30);
}

#[test]
fn dinge_speicherpunkt_und_ziel() {
    let mut s = spiel("item o\n  gives licht 2\nmark m\n  checkpoint", ".............\n.@.o.m..>..^.\n#############");
    let m = lauf(&mut s, 110, ein(1.0, 0.0, false));
    assert_eq!(m, ["item", "enter", "checkpoint", "goal"]);
    assert_eq!(s.zaehler["licht"], 2);
    let m = lauf(&mut s, 120, ein(1.0, 0.0, false));
    assert_eq!(m, ["hurt", "dead"]);
    s.wieder().unwrap();
    assert_eq!((s.f[0].mitte(), s.f[0].fuss(), s.f[0].leben), (88, 32, 1));
    assert!(!s.w.dinge[0].da, "Gesammeltes bleibt gesammelt");
    // Ein Ding im Becken steht im Wasser, eines am Ufer nicht.
    let s = spiel("item o", "@o..o
#~o~#
#o~~#
#####");
    let art = |x, y| s.w.art(x, y).name();
    assert_eq!([art(1, 0), art(4, 0), art(2, 1), art(1, 2)], ["empty", "empty", "water", "water"]);
    // Hinausgefallen
    let mut s = spiel("", "....\n.@..\n##..");
    assert_eq!(lauf(&mut s, 200, ein(1.0, 0.0, false)), ["dead"]);
}

#[test]
fn treffer_mit_schonzeit() {
    let mut s = spiel("hero\n  health 3\n  safe 500", "......\n...@..\n######");
    lauf(&mut s, 10, ein(0.0, 0.0, false));
    assert!(s.verletzen(0, 1) && !s.verletzen(0, 1));
    assert_eq!((s.f[0].leben, s.f[0].zustand), (2, Zustand::Getroffen));
    let x = s.f[0].x;
    lauf(&mut s, 70, ein(0.0, 0.0, false));
    assert!(s.f[0].x < x, "zurueckgestossen");
    assert!(s.verletzen(0, 5) && s.f[0].tot());
}

#[test]
fn fehler_nennen_die_zeile() {
    for (q, satz) in [
        ("hero\n  spped 4", "t:2: hero kennt 'spped' nicht"),
        ("tile 15", "t:1: tile braucht eine gerade Zahl"),
        ("tile 16\n  x 1", "t:2: unter tile steht nichts"),
        ("level a\n  map\n    @x", "t:3: das Zeichen 'x' kennt das Level nicht"),
        ("level a\n  map\n    ..\n    ##", "t:3: es fehlt der Start"),
        ("level a\n", "t:1: das Level a hat keine Karte"),
        ("level a\n  o = licht\n  map\n    @", "t:2: 'licht' ist weder"),
        ("item a\n  move 3 4", "t:2: item kennt 'move' nicht"),
        ("hero\n  speed -4", "t:2: speed muss 0 bis 5000 sein, nicht -4"),
    ] {
        let e = lesen(q, "t").unwrap_err();
        assert!(e.starts_with(satz), "{e}");
    }
}

/// Das Beispiel laesst sich zu Ende spielen, und jedes Licht ist zu holen:
/// eine Suche probiert Tasten, bis sie alles beruehrt hat. Gegner fehlen
/// dabei, was sie fallen lassen, liegt schon da.
#[test]
fn laternenwald_ist_zu_schaffen() {
    use std::collections::{BinaryHeap, HashSet};
    let q = include_str!("../../../../examples/laternenwald/wald.hop");
    let k = lesen(q, "wald.hop").unwrap();
    for i in 0..k.levels.len() {
        let mut s = Spiel::neu(k.clone());
        s.starten(karte_bauen(&k, i).unwrap()).unwrap();
        // Wo die Kamera von selbst faehrt, muss es auch vor ihrem Rand gehen.
        if s.karte.treibt != (0.0, 0.0) { s.kamera_setzen((480.0, 270.0, 40.0, 16.0), None); }
        for j in 0..s.w.dinge.len() {
            let d = s.w.dinge[j].clone();
            if d.leib.is_none() { continue; }
            s.entfernen(j);
            if let Some(b) = k.bauten[d.bau].laesst { s.hinzu(0, b, d.x0 + d.w / 2, d.y0 + d.h).unwrap(); }
        }
        let mut offen: HashSet<i64> = (0..s.w.dinge.len()).filter(|&i| s.w.dinge[i].da && !s.w.dinge[i].sorte.fest()).map(|i| i as i64).collect();
        offen.insert(-1); // das Ziel
        // Was sich ausser der Figur merken muss, wo sie war: auch, ob ein Reittier
        // getragen wird, wie eine Wippe steht und wo das Wasser.
        let merken = |s: &Spiel| (s.f[0].clone(), s.kamera.clone(), s.w.zeit, s.zaehler.clone(), s.kraefte.clone(), s.w.flut,
            s.w.dinge.iter().map(|d| (d.da, d.an, d.soll, d.offen, d.uhr, d.weg, (d.x, d.y), (d.v, d.r), (d.getragen, d.neigung, d.steigung))).collect::<Vec<_>>());
        let mut orte = vec![merken(&s)];
        // Zuerst von dort weiter, wo zuletzt etwas Neues kam, sonst der Reihe nach.
        let mut heap = BinaryHeap::from([(0, 0i64, 0usize)]);
        let mut war = HashSet::new();
        while let Some((neues, _, n)) = heap.pop() {
            if offen.is_empty() || orte.len() > 400_000 { break; }
            for (x, y, sprung) in [(1.0, 0.0, false), (1.0, 0.0, true), (0.0, 0.0, false), (0.0, 0.0, true), (-1.0, 0.0, false), (-1.0, 0.0, true), (0.0, -1.0, false), (0.0, 1.0, false)] {
                let dinge;
                (s.f[0], s.kamera, s.w.zeit, s.zaehler, s.kraefte, s.w.flut, dinge) = orte[n].clone();
                for (j, d) in dinge.into_iter().enumerate() {
                    let z = &mut s.w.dinge[j];
                    (z.da, z.an, z.soll, z.offen, z.uhr, z.weg, (z.x, z.y), (z.v, z.r), (z.getragen, z.neigung, z.steigung)) = d;
                    z.drin = 0;
                }
                let war_offen = offen.len();
                s.f[0].eingeben(ein(x, y, sprung));
                // Warten und Schieben dauern laenger, sonst waere der Ort derselbe.
                for _ in 0..if s.f[0].boden && (x, y, sprung) == (0.0, 0.0, false) { 60 } else if s.f[0].zustand == Zustand::Schiebt { 30 } else { 12 } {
                    s.schritt(1.0 / 120.0);
                    while let Some(e) = s.warten.pop_front() {
                        if e.ding >= 0 || e.art == "goal" { offen.remove(&e.ding); }
                    }
                }
                let f = &s.f[0];
                if f.leben < 3 { continue; }
                let phase = if f.boden { s.w.zeit / 60 % 14 } else { (f.vy / 100.0).round() as i64 as u64 };
                let tore: Vec<usize> = (0..s.w.dinge.len()).filter(|&j| s.w.dinge[j].soll).collect();
                let kisten: Vec<i32> = s.w.kisten.iter().map(|&j| s.w.dinge[j].x / 16).collect();
                let schluessel = s.zaehler.get("schluessel").copied();
                if !war.insert((f.mitte() / 8, f.fuss() / 8, phase, f.boden, sprung, (f.vx / 70.0) as i32, f.k.air_jumps as i32, tore, schluessel, kisten)) { continue; }
                orte.push(merken(&s));
                heap.push((neues + (offen.len() < war_offen) as i32, -(orte.len() as i64), orte.len() - 1));
            }
        }
        let rest: Vec<String> = offen.iter().map(|&i| if i < 0 { "Ziel".into() } else {
            let d = &s.w.dinge[i as usize];
            format!("{} bei {}, {}", k.bauten[d.bau].name, d.x0 / 16, d.y0 / 16)
        }).collect();
        assert!(rest.is_empty(), "{}: nicht erreicht nach {} Orten: {:?}", k.levels[i].name, orte.len(), rest);
        println!("{}: {} Orte", k.levels[i].name, orte.len());
    }
}

/// Auch wenn der letzte Schritt genau auf dem Boden endet, statt anzustossen.
#[test]
fn jede_landung_meldet_sich_einmal() {
    for hoehe in 10..60 {
        let mut s = spiel(&format!("hero\n  jump_height {hoehe}"), &format!("{}.@.. ####", "....\n".repeat(10)));
        lauf(&mut s, 60, ein(0.0, 0.0, false));
        assert_eq!(lauf(&mut s, 160, ein(0.0, 0.0, true)), ["jump", "land"], "{hoehe}");
    }
}
