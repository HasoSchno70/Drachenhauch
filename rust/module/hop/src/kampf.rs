//! Gegner, Schalter, Tueren, Bloecke und Spielstand als Pruefung.

use crate::figur::{Eingabe, Zustand};
use crate::proben::{ein, lauf, Z};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};
use crate::welt::Sorte;

/// Jedes Ding der Datei traegt auf der Karte seinen ersten Buchstaben.
pub fn spiel(kopf: &str, karte: &str) -> Spiel {
    let mut q = format!("{kopf}\nlevel a\n");
    for z in kopf.lines().filter(|z| !z.starts_with(' ') && !z.starts_with("hero")) {
        let name = z.split_whitespace().nth(1).unwrap();
        if karte.contains(&name[..1]) { q += &format!("  {} = {name}\n", &name[..1]); }
    }
    q += "  map\n";
    for z in karte.split_whitespace() { q += &format!("    {z}\n"); }
    let k = lesen(&q, "t").unwrap_or_else(|e| panic!("{e}\n{q}"));
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

#[test]
fn gegner_dreht_an_wand_und_kante() {
    // ohne edge faellt er hinunter, mit edge bleibt er oben
    for (edge, faellt) in [("", true), ("\n  edge", false)] {
        let mut s = spiel(&format!("enemy g\n  walk{edge}"), "............\n............\n...g........\n.######.....\n............\n@...........\n############");
        let (mut links, mut rechts, mut tief) = (9999, 0, 0);
        for _ in 0..2400 {
            still(&mut s, 1);
            let d = &s.w.dinge[0];
            (links, rechts, tief) = (links.min(d.x), rechts.max(d.x + d.w), tief.max(d.y + d.h));
        }
        assert_eq!(tief > 48, faellt, "{edge}");
        if !faellt { assert!((8..=10).contains(&links) && (118..=120).contains(&rechts), "bis ihre Mitte ueber der Kante ist: {links} {rechts}"); }
    }
    // eine Wand, und eine Schraege ist keine Kante
    let mut s = spiel("enemy g\n  size 14 12\n  walk\n  edge", "#.............#\n#.............#\n#.......g.....#\n#....../#\\....#\n#@..../###\\...#\n###############");
    let (mut links, mut rechts) = (9999, 0);
    for _ in 0..4000 {
        s.f[0].sicher = 1.0;
        still(&mut s, 1);
        let d = &s.w.dinge[0];
        assert!(d.leib.as_ref().unwrap().boden || s.w.zeit < 10, "in der Luft bei {}", d.x);
        (links, rechts) = (links.min(d.x), rechts.max(d.x + d.w));
    }
    assert_eq!((links, rechts), (16, 224));
}

#[test]
fn tritt_toetet_beruehrung_verletzt() {
    let kopf = "hero\n  health 3\nenemy g\n  health 2\n  drops o\nitem o";
    let karte = "......\n......\n.@....\n......\n......\n.g....\n######";
    let mut s = spiel(kopf, karte);
    let mut m = vec![];
    while m.is_empty() { m = still(&mut s, 1); }
    assert_eq!(m, ["stomp"]);
    assert!(s.f[0].vy < 0.0 && s.f[0].leben == 3 && s.w.dinge[0].leib.as_ref().unwrap().leben == 1);
    let m = still(&mut s, 200);
    assert_eq!(m[..2], ["stomp", "kill"]);
    assert_eq!((s.w.dinge[0].da, s.f[0].leben), (false, 3));
    assert!(s.w.dinge.len() == 2 && m.contains(&"item"), "er liess etwas fallen: {m:?}");
    // Wer die Taste haelt, springt hoeher ab.
    let mut hoch = vec![];
    for taste in [false, true] {
        let mut s = spiel(kopf, karte);
        // gedrueckt, ohne dass vorher ein Sprung daraus wird
        s.f[0].ein.sprung = taste;
        let mut oben = 999;
        while still_oder(&mut s, taste) != ["stomp"] {}
        for _ in 0..60 { still_oder(&mut s, taste); oben = oben.min(s.f[0].fuss()); }
        hoch.push(80 - oben);
    }
    assert!(hoch[1] > 50 && hoch[0] < 30, "{hoch:?}");
    // Was einer in der Luft fallen laesst, liegt auf dem Boden, ueber einem Abgrund bleibt es haengen.
    let mut s = spiel("enemy g
  fly
  drops o
item o", ".g......g.
..........
..........
....@.....
######....");
    s.toeten(0);
    s.toeten(1);
    assert_eq!([s.w.dinge[2].y + s.w.dinge[2].h, s.w.dinge[3].y + s.w.dinge[3].h], [64, 16]);
    // von der Seite, und weg vom Gegner
    let mut s = spiel("hero\n  health 3\nenemy g\n  damage 2", "......\n.@.g..\n######");
    still(&mut s, 10);
    let mut m = vec![];
    while m.is_empty() { m = lauf(&mut s, 1, ein(1.0, 0.0, false)); }
    assert_eq!((m, s.f[0].leben), (vec!["hurt"], 1));
    assert!(s.f[0].vx < 0.0);
    // stachelig: auch der Tritt tut weh
    let mut s = spiel("enemy g\n  stomp 0", "......\n.@....\n......\n......\n.g....\n######");
    assert_eq!(still(&mut s, 60), ["hurt", "dead"]);
    // ein Freund meldet nur
    let mut s = spiel("enemy g\n  stomp 0\n  damage 0", "......\n.@....\n......\n......\n.g....\n######");
    assert_eq!(still(&mut s, 90), ["enter", "land"]);
}

fn still_oder(s: &mut Spiel, taste: bool) -> Vec<&'static str> { lauf(s, 1, ein(0.0, 0.0, taste)) }

#[test]
fn huepfen_jagen_fliegen() {
    // Ein Frosch steht, springt und bleibt mit edge auf seiner Insel.
    let mut s = spiel("enemy g\n  hop 500\n  edge\n  speed 60", ".................\n.................\n.................\n.................\n.......g.........\n....########.....\n@................\n#################");
    let (mut gruesst, mut in_luft) = (0, false);
    for _ in 0..6000 {
        still(&mut s, 1);
        let l = s.w.dinge[0].leib.as_ref().unwrap();
        if !l.boden && !in_luft { gruesst += 1; }
        if l.boden { assert_eq!(l.fuss(), 80, "bei {}", l.x); }
        in_luft = !l.boden;
    }
    assert!((35..=60).contains(&gruesst), "{gruesst} Spruenge in 50 Sekunden");
    // Er jagt erst, wenn sie nah ist, und in ihre Richtung.
    let mut s = spiel("enemy g\n  chase 60\n  speed 50", "............\n.@......g...\n############");
    still(&mut s, 60);
    let x = s.w.dinge[0].x;
    still(&mut s, 60);
    assert_eq!(s.w.dinge[0].x, x);
    s.versetzen(0, 100, 32);
    still(&mut s, 30);
    assert!(s.w.dinge[0].x < x - 8 && s.w.dinge[0].leib.as_ref().unwrap().blick == -1);
    // Fliegen: hin und her auf dem Pixel genau, dazu eine Welle, auch durch Waende.
    let mut s = spiel("enemy g\n  fly\n  move 64 0\n  time 1000\n  wave 10 1000", "...........\n...........\n....g..#...\n...........\n@..........\n###########");
    let (mut x, mut y) = ((999, 0), (999, 0));
    for _ in 0..480 {
        still(&mut s, 1);
        let d = &s.w.dinge[0];
        (x, y) = ((x.0.min(d.x), x.1.max(d.x)), (y.0.min(d.y), y.1.max(d.y)));
    }
    assert_eq!((x, y), ((64, 128), (22, 42)));
    assert_eq!(s.w.dinge[0].leib.as_ref().unwrap().zustand, Zustand::Fliegt);
    // Einer, der fliegend jagt, kommt hinterher und kehrt heim.
    let mut s = spiel("hero\n  health 99\nenemy g\n  fly\n  chase 80\n  damage 0\n  speed 70", "..........\n..g.......\n..........\n..........\n.....@....\n##########");
    still(&mut s, 120);
    let d = &s.w.dinge[0];
    assert!((d.x - s.f[0].x).abs() < 6 && (d.y - s.f[0].y).abs() < 8, "{} {} bei {} {}", d.x, d.y, s.f[0].x, s.f[0].y);
    s.versetzen(0, 150, 80);
    s.f[0].leben = 0;
    still(&mut s, 200);
    assert!((s.w.dinge[0].x - 32).abs() <= 2 && (s.w.dinge[0].y - 16).abs() <= 2);
}

#[test]
fn schuesse() {
    let kopf = "hero\n  health 9\nenemy g\n  shoot s 500\nshot s\n  speed 200\nblock b\n  hit\nshot f\n  friendly\n  damage 1";
    let mut s = spiel(kopf, "..............\n.@......g...b.\n##############");
    let m = still(&mut s, 59);
    assert!(m.is_empty());
    still(&mut s, 1);
    assert_eq!(s.w.dinge.iter().filter(|d| d.sorte == Sorte::Schuss).count(), 1, "nach einer halben Sekunde");
    let m = still(&mut s, 70);
    assert_eq!(m, ["hurt", "burst"]);
    assert!(s.f[0].vx <= 0.0 && s.f[0].leben == 8);
    // eigener Schuss: trifft den Gegner, dann die Kiste dahinter
    s.f[0].blick = 1;
    let n = s.k.bauten.iter().position(|b| b.name == "f").unwrap();
    let mut alles = vec![];
    for _ in 0..2 {
        let i = s.hinzu(0, n, 60, 28).unwrap().unwrap();
        assert!(s.w.dinge[i].v.0 > 0.0);
        alles.extend(still(&mut s, 100).into_iter().filter(|e| !["hurt", "land"].contains(e)));
    }
    alles.retain(|e| *e != "burst");
    assert_eq!(alles, ["hit", "kill", "break"]);
    // 25 Pixel je Schritt: er fliegt trotzdem nicht durch sie hindurch.
    for ab in 0..25 {
        let mut s = spiel("hero
  size 3 16
shot s
  speed 3000", "....................
.............@......
####################");
        s.f[0].blick = 1;
        s.hinzu(0, 0, 20 + ab, 28).unwrap();
        assert!(still(&mut s, 12).contains(&"hurt"), "ab {ab}");
    }
    // Gezielt trifft er auch nach oben.
    let mut s = spiel("hero\n  health 9\n  jump_time 10000\nenemy g\n  shoot s 100\nshot s\n  aim\n  speed 3000\n  size 2 2", "..........\n.@........\n##........\n..........\n........g.\n##########");
    assert!(still(&mut s, 20).starts_with(&["hurt", "burst"]));
    // Nummern von Schuessen kommen wieder: das Level waechst nicht endlos.
    let mut s = spiel("enemy g\n  shoot s 100\n  damage 0\nshot s\n  damage 0\n  time 100", "....\n@.g.\n####");
    still(&mut s, 12_000);
    assert!(s.w.dinge.len() < 120, "{}", s.w.dinge.len());
}

#[test]
fn feder_wind_und_bloecke() {
    for hoehe in [40, 80, 130] {
        let mut s = spiel(&format!("mark f\n  size 16 4\n  bounce {hoehe}"), &format!("{}.@f... ######", "......\n".repeat(12)));
        still(&mut s, 20);
        let mut m = vec![];
        while m.is_empty() { m = lauf(&mut s, 1, ein(1.0, 0.0, false)); }
        assert_eq!(m, ["spring"]);
        let (fuss, mut oben) = (s.f[0].fuss(), 999);
        for _ in 0..90 { still(&mut s, 1); oben = oben.min(s.f[0].fuss()); }
        assert!((fuss - oben - hoehe).abs() <= 1, "{} statt {hoehe}", fuss - oben);
    }
    // Wind traegt zur Seite und hebt; danach faellt sie wieder.
    let mut s = spiel("mark w\n  size 64 32\n  wind 60 0", "............\n.@.w........\n############");
    s.versetzen(0, 60, 32);
    still(&mut s, 2);
    let x = s.f[0].x;
    still(&mut s, 60);
    assert!((s.f[0].x - x - 30).abs() <= 1);
    let mut s = spiel("mark w\n  size 16 80\n  wind 0 -90", "......\n......\n......\n......\n......\n......\n......\n@.w...\n######");
    s.versetzen(0, 40, 128);
    still(&mut s, 200);
    assert!(s.f[0].fuss() < 64, "{}", s.f[0].fuss());
    // von unten, beim Betreten, und wieder da
    let kopf = "block k\n  head\n  drops o\nitem o\nblock b\n  step 250\n  back 1000\n  bridge";
    let mut s = spiel(kopf, "......\n......\n......\n.k....\n......\n.@..b.\n######");
    still(&mut s, 10);
    assert_eq!(lauf(&mut s, 40, ein(0.0, 0.0, true))[..2], ["jump", "break"]);
    let mut s = spiel(kopf, "......\n....@.\n......\n....b.\n......\n......\n######");
    let m = still(&mut s, 35);
    assert_eq!((m, s.f[0].fuss(), s.w.dinge[0].an), (vec!["land"], 48, true));
    assert_eq!(still(&mut s, 80), ["break", "land"]);
    assert!(!s.w.dinge[0].da && s.f[0].fuss() == 96);
    still(&mut s, 100);
    assert!(s.w.dinge[0].da && !s.w.dinge[0].an);
}

#[test]
fn schalter_tueren_schluessel() {
    let tuer = "door t\n  size 8 32";
    let karte = "............\n.@..m...t...\n############";
    // opens: einmal, dann frei
    let mut s = spiel(&format!("mark m\n  opens t\n{tuer}"), karte);
    still(&mut s, 5);
    assert_eq!(lauf(&mut s, 180, ein(1.0, 0.0, false)), ["enter", "switch", "door"]);
    assert!(s.f[0].x > 150);
    // ohne Schalter bleibt sie davor stehen
    let mut s = spiel(&format!("mark m\n{tuer}"), karte);
    lauf(&mut s, 180, ein(1.0, 0.0, false));
    assert_eq!(s.f[0].x + s.f[0].w, s.w.dinge[1].x);
    // toggles: auf, zu, auf -- aber nie auf jemanden zu
    let mut s = spiel(&format!("mark m\n  toggles t\n{tuer}"), karte);
    let mut zu = vec![];
    for _ in 0..3 {
        s.versetzen(0, 72, 32);
        still(&mut s, 2);
        zu.push(s.w.dinge[1].offen);
        s.versetzen(0, 20, 32);
        still(&mut s, 2);
    }
    assert_eq!(zu, [true, false, true]);
    s.versetzen(0, s.w.dinge[1].x + 4, 32);
    s.w.dinge[1].soll = false;
    still(&mut s, 30);
    assert!(s.w.dinge[1].offen, "sie steht darin");
    s.versetzen(0, 20, 32);
    still(&mut s, 2);
    assert!(!s.w.dinge[1].offen);
    // holds: solange jemand daraufsteht, auch ein Gegner
    let mut s = spiel(&format!("mark m\n  holds t\n{tuer}\nenemy g\n  damage 0"), "............\n.@..m...t.g.\n############");
    still(&mut s, 5);
    s.versetzen(0, 72, 32);
    assert_eq!(still(&mut s, 2), ["switch", "enter", "door"]);
    s.versetzen(0, 20, 32);
    assert_eq!(still(&mut s, 2), ["switch", "door"]);
    let l = s.w.dinge[2].leib.as_mut().unwrap();
    l.versetzen(72, 32);
    still(&mut s, 2);
    assert!(s.w.dinge[1].offen);
    // key: verschlossen, dann mit Schluessel (einer wird verbraucht)
    let mut s = spiel("item k\n  gives schluessel 3\ndoor t\n  size 8 32\n  key schluessel 2", "............\n.@......t.k.\n############");
    assert_eq!(lauf(&mut s, 150, ein(1.0, 0.0, false)), ["locked"]);
    s.zaehler.insert("schluessel".into(), 2);
    assert_eq!(lauf(&mut s, 20, ein(1.0, 0.0, false)), ["door"]);
    assert_eq!(s.zaehler["schluessel"], 0);
}

#[test]
fn hieb_nach_vorn() {
    let mut s = spiel("enemy g\n  health 2\n  safe 100\nblock b\n  hit", ".........\n.@.g...b.\n#########");
    still(&mut s, 5);
    assert_eq!(s.angriff(0, 6, 0, 1), 0, "zu kurz");
    assert_eq!((s.angriff(0, 24, 0, 1), s.angriff(0, 24, 0, 1)), (1, 0), "einmal je Schonzeit");
    s.f[0].blick = -1;
    still(&mut s, 60);
    assert_eq!(s.angriff(0, 200, 0, 1), 0, "nach hinten nicht");
    s.f[0].blick = 1;
    assert_eq!(s.angriff(0, 200, 0, 1), 2);
    let m = still(&mut s, 1);
    assert_eq!(m.iter().filter(|e| ["hit", "kill", "break"].contains(e)).count(), 3, "{m:?}");
}

#[test]
fn gegner_fahren_mit_und_kommen_heim() {
    let mut s = spiel("enemy g\n  size 10 10\nplatform p\n  move 64 0\n  time 1000", "..........\n.g........\n.p........\n..........\n@.........\n##########");
    still(&mut s, 60);
    let d = s.w.dinge[0].x - s.w.dinge[1].x;
    for _ in 0..500 { still(&mut s, 1); assert_eq!(s.w.dinge[0].x - s.w.dinge[1].x, d); }
    // Nach dem Tod der Figur stehen Lebende am Platz, Besiegte bleiben weg.
    let mut s = spiel("enemy g\n  walk", "............\n.@..g...g...\n############");
    let fest = crate::welt::Kachel { art: crate::welt::Art::Fest, bild: 35 };
    assert!(!s.kachel_setzen(12 + 8, fest), "auch ein Gegner ist im Weg");
    assert!(s.kachel_setzen(8, fest));
    s.toeten(0);
    still(&mut s, 60);
    s.wieder().unwrap();
    assert_eq!((s.w.dinge[0].da, s.w.dinge[1].x), (false, s.w.dinge[1].x0));
}

#[test]
fn stand_und_wieder_laden() {
    let kopf = "hero\n  air_jumps 0\nitem o\n  gives licht\nmark m\n  checkpoint\ndoor t\n  key k\nenemy g\n  drops o\nmark s\n  farbe = \"rot\"\nenemy r\n  back 500";
    let karte = ".............\n.@.o.m.....t.\n#############\n.g..r..s.....\n#############";
    let mut s = spiel(kopf, karte);
    lauf(&mut s, 70, ein(1.0, 0.0, false));
    s.f[0].k.air_jumps = 2.0;
    let nr = |s: &Spiel, n: &str| s.w.dinge.iter().position(|d| s.k.bauten[d.bau].name == n).unwrap();
    for n in ["g", "r"] { let i = nr(&s, n); s.toeten(i); }
    let (t, f) = (nr(&s, "t"), nr(&s, "s"));
    s.w.dinge[t].soll = true;
    s.w.dinge[f].werte.push(("farbe".into(), crate::sprache::W::Text("blau".into())));
    s.kachel_setzen(2, crate::welt::Kachel { art: crate::welt::Art::Eis, bild: 5 });
    let stand = s.sichern();
    let mut n = Spiel::neu(s.k.clone());
    n.laden(&stand).unwrap();
    assert_eq!((n.f[0].mitte(), n.f[0].fuss(), n.f[0].k.air_jumps, n.zaehler["licht"]), (88, 32, 2.0, 1));
    let da = |s: &Spiel| s.w.dinge.iter().map(|d| (s.k.bauten[d.bau].name.clone(), d.da, d.soll, d.an)).collect::<Vec<_>>();
    let (mut a, b) = (da(&s), da(&n));
    a[nr(&s, "r")].1 = true; // kommt von selbst wieder
    assert_eq!(a, b);
    assert_eq!((n.w.kacheln[2].bild, &n.w.dinge[f].werte), (5, &s.w.dinge[f].werte));
    assert_eq!(n.sichern(), stand);
    // Was der Gegner fallen liess, liegt noch da.
    assert!(n.w.dinge.last().is_some_and(|d| d.frisch && d.da));
    for q in ["", "{}", "[1]", "{\"hop\":1,\"level\":5}"] { assert!(n.laden(q).unwrap_err().contains("kein Stand"), "{q}"); }
    assert!(n.laden(&stand.replace("\"a\"", "\"weg\"")).unwrap_err().contains("gehoert zum Level weg"));
}

#[test]
fn volle_welt_bleibt_heil_und_gleich() {
    let bau = |keim: u64| {
        let kopf = "hero\n  health 99999\n  safe 100\n  air_jumps 1\nenemy g\n  walk\n  hop 700\n  shoot s 300\n  health 9\nenemy j\n  chase 90\n  edge\n  back 400\nenemy f\n  fly\n  chase 70\nenemy c\n  size 10 10\n  speed 90\n  crawl\n  chase 60\n  shell 200 300\n  back 400\nshot s\n  aim\nplatform p\n  move 40 -24\n  time 700\nblock b\n  step 100\n  back 300\ndoor t\n  size 8 24\nmark m\n  holds t\nmark w\n  wind 30 -80";
        let mut s = spiel(kopf, "....................\n.@....g....j....f...\n====================\n..p.......p..c......\n.....b.b.b....t..m..\n.g..j....g....t.....\n########....########\n....w..c.....w..c...\n.j......g......p....\n####################");
        let mut z = Z(keim);
        for schritt in 0..20_000 {
            if z.n(10) == 0 { s.f[0].eingeben(Eingabe { x: z.n(3) as f64 - 1.0, y: z.n(3) as f64 - 1.0, sprung: z.n(2) == 0, ..Default::default() }); }
            if z.n(300) == 0 { s.angriff(0, 30, 0, 1); }
            s.schritt(1.0 / 120.0);
            if s.f[0].tot() { s.wieder().unwrap(); }
            let frei = |x, y, w, h| !s.w.fest(x, y, w, h);
            assert!(frei(s.f[0].x, s.f[0].y, s.f[0].w, s.f[0].h), "Figur, Schritt {schritt}");
            for &i in &s.w.wesen {
                let d = &s.w.dinge[i];
                assert!(!d.da || s.k.bauten[d.bau].fliegt || frei(d.x, d.y, d.w, d.h), "{} Schritt {schritt}", s.k.bauten[d.bau].name);
            }
        }
        format!("{:?} {:?} {:?}", s.f, s.w.dinge, s.zaehler)
    };
    for keim in [7, 99, 12345] { assert!(bau(keim) == bau(keim)); }
}

#[test]
fn fehler_der_neuen_zeilen() {
    for (q, satz) in [
        ("enemy g\n  shoot s 100", "t:2: ein Ding s gibt es nicht"),
        ("enemy g\n  shoot s 100\nitem s", "t:2: s steht hier fuer ein Ding der Art shot"),
        ("mark m\n  opens m", "t:2: m steht hier fuer ein Ding der Art door"),
        ("enemy g\n  speed -4", "t:2: speed muss 0 bis 5000 sein"),
        ("door t\n  walk", "t:2: door kennt 'walk' nicht -- es gibt size, key, open, name = ..."),
        ("block b\n  head 3", "t:2: am Ende steht noch '3'"),
        ("boss b", "t:1: ohne Einzug steht tile, hero, item"),
    ] {
        let e = lesen(q, "t").unwrap_err();
        assert!(e.starts_with(satz), "{e}");
    }
}
