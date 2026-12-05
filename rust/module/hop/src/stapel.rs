//! Kisten als Pruefung: schieben, fallen, mitfahren, stapeln.

use crate::figur::Zustand;
use crate::kampf::spiel;
use crate::proben::{ein, lauf, Z};
use crate::spiel::Spiel;
use crate::welt::{Art, Kachel};

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }
fn ort(s: &Spiel, i: usize) -> (i32, i32) { (s.w.dinge[i].x, s.w.dinge[i].y) }

#[test]
fn schieben_bis_zur_wand() {
    let mut s = spiel("crate k", "..............\n.@.k.......#..\n##############");
    still(&mut s, 20);
    while s.f[0].x + s.f[0].w < 48 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    lauf(&mut s, 2, ein(1.0, 0.0, false));
    let x = ort(&s, 0).0;
    for _ in 0..120 {
        lauf(&mut s, 1, ein(1.0, 0.0, false));
        assert_eq!((s.f[0].x + s.f[0].w, s.f[0].zustand), (ort(&s, 0).0, Zustand::Schiebt));
    }
    assert!((ort(&s, 0).0 - x - 50).abs() <= 1, "50 Pixel je Sekunde: {}", ort(&s, 0).0 - x);
    lauf(&mut s, 300, ein(1.0, 0.0, false));
    assert_eq!(ort(&s, 0), (160, 16), "an der Wand ist Schluss");
    lauf(&mut s, 60, ein(-1.0, 0.0, false));
    assert_eq!(ort(&s, 0), (160, 16), "ziehen geht nicht");
    // Zwei hintereinander gehen auch, im Sprung keine, und mit push 0 nicht.
    let mut s = spiel("crate k", "..............\n.@.kk......#..\n##############");
    lauf(&mut s, 120, ein(1.0, 0.0, false));
    assert!(ort(&s, 0).0 > 70 && ort(&s, 1).0 == ort(&s, 0).0 + 16);
    let x = ort(&s, 0).0;
    still(&mut s, 20);
    lauf(&mut s, 20, ein(1.0, 0.0, true));
    assert!(!s.f[0].boden && ort(&s, 0).0 == x);
    let mut s = spiel("hero\n  push 0\ncrate k", "..............\n.@.k.......#..\n##############");
    lauf(&mut s, 120, ein(1.0, 0.0, false));
    assert_eq!((ort(&s, 0).0, s.f[0].zustand), (48, Zustand::Laeuft));
}

#[test]
fn kiste_faellt_und_fuellt_die_grube() {
    let mut s = spiel("crate k", "............\n.@.k........\n#####.######\n#####.######\n############");
    lauf(&mut s, 400, ein(1.0, 0.0, false));
    assert_eq!(ort(&s, 0), (80, 48), "sie liegt unten in der Grube");
    // Unter Wasser sinkt sie langsam.
    let mut tief = vec![];
    for a in [".", "~"] {
        let mut s = spiel("crate k", &format!("..k...\n..{a}...\n..{a}...\n..{a}...\n..{a}..@\n######"));
        still(&mut s, 60);
        tief.push(ort(&s, 0).1);
    }
    assert!(tief[0] == 64 && tief[1] < 30, "{tief:?}");
    // Auf einem Brett bleibt sie liegen, dazwischen faellt sie nicht hindurch.
    let mut s = spiel("crate k", "...k..\n......\n..===.\n......\n@.....\n######");
    still(&mut s, 120);
    assert_eq!(ort(&s, 0), (48, 16));
    // Auch ein Aufzug, der durch das Brett hinunterfaehrt, nimmt sie nicht mit.
    let mut s = spiel("crate k\nplatform p\n  size 16 8\n  move 0 48\n  time 600\n  wait 2000", "...k..\n...p..\n......\n..===.\n......\n@.....\n######");
    still(&mut s, 120);
    assert_eq!((ort(&s, 0), ort(&s, 1)), ((48, 32), (48, 64)));
    // In eine Kiste setzt man keine Wand.
    let wand = Kachel::neu(Art::Fest, 0);
    assert!(!s.kachel_setzen(2 * 6 + 3, wand) && s.kachel_setzen(2 * 6 + 4, wand));
    // Hinausgefallen: nach einer Sekunde liegt sie wieder da.
    let mut s = spiel("crate k", "......\n.k...@\n##..##");
    s.versetzen(0, 8, 32);
    while s.w.dinge[0].da { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    s.versetzen(0, 88, 32);
    let mut weg = 0;
    while !s.w.dinge[0].da { still(&mut s, 1); weg += 1; }
    assert!((119..=121).contains(&weg) && ort(&s, 0) == (16, 16), "{weg} {:?}", ort(&s, 0));
}

#[test]
fn stapel_faehrt_mit_und_traegt() {
    for (dx, dy) in [(64, 0), (-48, 0), (0, -48), (0, 24), (32, -16)] {
        let mut s = spiel(&format!("crate k\nplatform p\n  size 48 8\n  move {dx} {dy}\n  time 900"),
            "....................\n....................\n....................\n........@...........\n.......kk...........\n.......kk...........\n.......p............\n....................\n....................\n####################");
        still(&mut s, 10);
        let p = s.w.dinge.len() - 1;
        let lage = |s: &Spiel| (0..4).map(|i| (ort(s, i).0 - ort(s, p).0, ort(s, i).1 - ort(s, p).1)).chain([(s.f[0].x - ort(s, p).0, s.f[0].fuss() - ort(s, p).1)]).collect::<Vec<_>>();
        let anfang = lage(&s);
        assert_eq!(anfang[4].1, -32, "sie steht obenauf");
        for i in 0..600 { still(&mut s, 1); assert_eq!(lage(&s), anfang, "{dx} {dy} Schritt {i}"); }
    }
    // Vom fahrenden Stapel nimmt der Absprung das Tempo mit.
    let mut s = spiel("crate k\nplatform p\n  size 48 8\n  move 96 0\n  time 1200", "..............\n..@...........\n..k...........\n..p...........\n..............\n##############");
    still(&mut s, 20);
    let x = s.f[0].x;
    lauf(&mut s, 60, ein(0.0, 0.0, true));
    assert!(s.f[0].x - x > 30, "{}", s.f[0].x - x);
}

#[test]
fn kisten_druecken_schalter_und_halten_tueren_auf() {
    let mut s = spiel("crate k\nmark m\n  size 16 4\n  holds t\ndoor t", "..............\n..............\n.@.k..m.....t.\n##############");
    still(&mut s, 10);
    while ort(&s, 0).0 < 92 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    s.versetzen(0, 20, 48);
    still(&mut s, 10);
    let t = s.w.dinge.len() - 1;
    assert!(s.w.dinge[t].offen, "die Kiste haelt die Tuer offen");
    // Eine Tuer schliesst nicht durch eine Kiste.
    let mut s = spiel("crate k\ndoor t\n  open", "..........\n..........\n.@.k.t....\n##########");
    while ort(&s, 0).0 < 76 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    s.w.dinge[1].soll = false;
    still(&mut s, 60);
    assert!(s.w.dinge[1].offen);
    while ort(&s, 0).0 < 100 { lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    s.versetzen(0, 20, 48);
    still(&mut s, 5);
    assert!(!s.w.dinge[1].offen);
}

#[test]
fn zerquetschen_und_wiederkommen() {
    // Eine Kiste faellt auf einen Gegner.
    let mut s = spiel("crate k\nenemy g\n  speed 0", ".@.k......\n####......\n..........\n....g.....\n##########");
    let m = lauf(&mut s, 200, ein(1.0, 0.0, false));
    assert!(m.contains(&"kill"), "{m:?}");
    // Ein Aufzug drueckt sie an die Decke: sie bricht und kommt wieder.
    let mut s = spiel("crate k\nplatform p\n  size 16 8\n  move 0 -32\n  time 500\n  wait 1000", "...#......\n..........\n...k......\n...p......\n@.........\n##########");
    let m = still(&mut s, 80);
    assert_eq!((m.contains(&"break"), s.w.dinge[0].da), (true, false), "{m:?}");
    while !s.w.dinge[0].da { still(&mut s, 1); }
    assert_eq!(ort(&s, 0), (48, 32));
    // Wer neu anfaengt, findet jede an ihrem Platz, auch wenn eine auf dem der anderen steht.
    let mut s = spiel("crate k", "..............\n.@.k.k.....#..\n##############");
    lauf(&mut s, 160, ein(1.0, 0.0, false));
    assert!(ort(&s, 0).0 > 76);
    let stand = s.sichern();
    s.wieder().unwrap();
    assert_eq!([ort(&s, 0), ort(&s, 1)], [(48, 16), (80, 16)]);
    s.laden(&stand).unwrap();
    assert_eq!((ort(&s, 0), s.w.dinge[0].da), ((48, 16), true));
    // Weggenommen ist sie auch nach dem Laden weg, hinausgefallen nicht.
    s.entfernen(0);
    s.verlieren(1);
    let stand = s.sichern();
    s.laden(&stand).unwrap();
    assert_eq!([s.w.dinge[0].da, s.w.dinge[1].da], [false, true]);
    still(&mut s, 200);
    assert!(!s.w.dinge[0].da);
}

/// Eine Kiste auf Boden mit diesem Halt; `e` und `a` sind Schraegen daraus.
fn eis(kopf: &str, halt: &str, karte: &str) -> Spiel {
    let q = format!("{kopf}\ncrate k\nlevel a\n  k = k\n  i = solid grip {halt}\n  e = slope_down grip {halt}\n  map\n    {}", karte.replace('\n', "\n    "));
    let k = crate::sprache::lesen(&q, "t").unwrap();
    let mut s = Spiel::neu(k.clone());
    s.starten(crate::sprache::karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

#[test]
fn auf_eis_rutscht_eine_kiste_weiter() {
    let weg = |halt: &str| {
        let mut s = eis("", halt, &format!(".@k{}#\n##{}", ".".repeat(30), "i".repeat(32)));
        for _ in 0..200 { if ort(&s, 0).0 < 36 { lauf(&mut s, 1, ein(1.0, 0.0, false)); } }
        still(&mut s, 1500);
        assert_eq!(s.w.dinge[0].v.0, 0.0);
        ort(&s, 0).0 - 36
    };
    // Ganz ohne Halt geht es bis zur Wand.
    assert!(weg("1") <= 1 && weg("0.5") <= 1 && weg("0.12") > 30, "{} {} {}", weg("1"), weg("0.5"), weg("0.12"));
    assert_eq!(weg("0"), 33 * 16 - 16 - 36);
    // Wo das Eis endet, bleibt sie liegen, und wer im Weg steht, haelt sie auf.
    let mut s = eis("", "0", ".@k............\n##iiii#########");
    lauf(&mut s, 30, ein(1.0, 0.0, false));
    still(&mut s, 600);
    assert_eq!(ort(&s, 0).0 / 16, 5);
}

#[test]
fn eine_kiste_gleitet_den_eishang_hinunter() {
    let karte = "..k..........\n##e..........\n###e.........\n####e.......@\n#####iiiiiiii";
    let mut s = eis("", "0.1", karte);
    let mut luft = 0;
    for _ in 0..150 {
        still(&mut s, 1);
        luft += !s.liegt(0) as i32;
    }
    assert!(ort(&s, 0).0 > 80 && luft < 5, "{:?} {luft}", ort(&s, 0));
    let mut s = eis("", "1", karte);
    still(&mut s, 300);
    assert!(ort(&s, 0).0 < 36);
}

/// Viele Kisten, Aufzuege, Gegner und Zufall: keine steckt je in einer Wand
/// oder in einer anderen, und derselbe Lauf gibt dieselbe Welt.
#[test]
fn kisten_stecken_nie_ineinander() {
    let lauf_ = |saat: u64| {
        let mut z = Z(saat);
        let mut karte = String::new();
        for y in 0..11 {
            for x in 0..24 {
                karte.push(match z.n(100) { _ if (x, y) == (3, 2) => '@', _ if x < 5 && y < 4 => '.', 0..=2 => 'p', 3..=4 => 'q', 5..=18 if y > 2 => '#', 19..=22 => '=', 23 => '/', _ => '.' });
            }
            karte.push('\n');
        }
        karte += &"#".repeat(24);
        let kopf = "hero\n  health 999999\n  safe 0\n  ledge 150\n  push 120\ncrate k\n  size 14 14\nplatform p\n  size 40 8\n  move 48 0\n  move 0 -40\n  loop\n  time 1500\nplatform q\n  size 32 8\n  bridge\n  move -30 60\nenemy g\n  size 12 12\n  walk\n  hop 800\n  damage 0\n  stomp 0";
        let mut s = spiel(kopf, &karte);
        for _ in 0..60 {
            let bau = if z.n(4) == 0 { "g" } else { "k" };
            let n = s.k.bauten.iter().position(|b| b.name == bau).unwrap();
            if let Some(j) = s.hinzu(0, n, z.n(384) as i32, z.n(176) as i32).unwrap() { s.w.dinge[j].frisch = false; }
        }
        assert!(s.w.kisten.len() > 5);
        // Ein Drittel der Kacheln ist glatt.
        for k in &mut s.w.kacheln { if z.n(3) == 0 { k.glatt = 40 + z.n(61) as u8; } }
        s.spieler(1 + saat as usize % 3).unwrap();
        for i in 0..4000 {
            let p = z.n(s.f.len() as u64) as usize;
            if z.n(15) == 0 { s.f[p].eingeben(ein(z.n(3) as f64 - 1.0, z.n(5) as f64 / 2.0 - 1.0, z.n(2) == 0)); }
            s.schritt(1.0 / 120.0);
            for f in &s.f { assert!(f.tot() || !s.w.fest(f.x, f.y, f.w, f.h), "Figur, Saat {saat} Schritt {i}"); }
            for &j in &s.w.kisten {
                let d = s.w.dinge[j].clone();
                if !d.da { continue; }
                s.w.ohne = [Some(j), None];
                assert!(!s.w.fest(d.x, d.y, d.w, d.h), "Kiste {j} bei {} {}, Saat {saat} Schritt {i}", d.x, d.y);
                s.w.ohne = [None; 2];
            }
            for &j in &s.w.wesen {
                let d = &s.w.dinge[j];
                assert!(!d.da || !s.w.fest(d.x, d.y, d.w, d.h), "Gegner {j}, Saat {saat} Schritt {i}");
            }
            if s.f[p].tot() && s.nachkommen(p).is_err() { break; }
        }
        format!("{:?} {:?}", s.f, s.w.dinge)
    };
    for saat in 1..60 { lauf_(saat * 7919); }
    assert_eq!(lauf_(5), lauf_(5));
}
