//! Eine Kamera, die von selbst weiterfaehrt, und was ihr Rand tut.

use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};

fn still(s: &mut Spiel, n: usize) -> Vec<&'static str> { lauf(s, n, ein(0.0, 0.0, false)) }

/// Ein Bild von 160 x 80 in einem Level von 640 Pixeln.
fn treibt(zeile: &str, karte: &[&str]) -> Spiel {
    let karte: String = karte.iter().map(|z| format!("    {z}\n")).collect();
    let k = lesen(&format!("level a\n  {zeile}\n  map\n{karte}"), "t").unwrap();
    let q = karte_bauen(&k, 0).unwrap();
    let mut s = Spiel::neu(k);
    s.starten(q).unwrap();
    s.kamera_setzen((160.0, 80.0, 0.0, 16.0), None);
    s
}

fn flach() -> Vec<String> {
    let leer = ".".repeat(40);
    vec![leer.clone(), leer.clone(), leer, format!("{}@{}", ".".repeat(5), ".".repeat(34)), "#".repeat(40)]
}

fn bei(s: &Spiel) -> i32 { s.kamera.as_ref().unwrap().neu.0.round() as i32 }

#[test]
fn sie_faehrt_und_schiebt() {
    let f = flach();
    let mut s = treibt("scroll 60", &f.iter().map(|z| z.as_str()).collect::<Vec<_>>());
    let von = bei(&s);
    still(&mut s, 120);
    assert_eq!(bei(&s), von + 60);
    // Ein neuer Ausschnitt haelt sie nicht auf.
    s.kamera_setzen((160.0, 80.0, 0.0, 16.0), None);
    assert_eq!(bei(&s), von + 60);
    s.wieder().unwrap();
    assert_eq!(bei(&s), von, "auch aus der Naehe");
    still(&mut s, 240);
    let k = bei(&s);
    assert!((s.f[0].x - k).abs() <= 1, "der Rand nimmt sie mit: {} {k}", s.f[0].x);
    assert!(!s.f[0].tot());
    // Nach vorn laeuft sie nicht hinaus.
    lauf(&mut s, 240, ein(1.0, 0.0, false));
    let k = bei(&s);
    assert!((s.f[0].x + s.f[0].w - k - 160).abs() <= 2, "{} {k}", s.f[0].x);
    // Am Ende des Levels bleibt sie stehen.
    still(&mut s, 1200);
    assert_eq!((bei(&s), s.f[0].tot()), (480, false));
    // Und faengt alles neu an, faehrt auch sie von vorn.
    s.wieder().unwrap();
    assert_eq!(bei(&s), von);
}

#[test]
fn eine_wand_drueckt_sie_hinaus() {
    let mut f = flach();
    for z in &mut f[..4] { z.replace_range(8..9, "#"); }
    let mut s = treibt("scroll 60", &f.iter().map(|z| z.as_str()).collect::<Vec<_>>());
    let m = still(&mut s, 600);
    assert!(s.f[0].tot() && m.contains(&"crush") && m.contains(&"dead"), "{m:?}");
    // Solange keiner lebt, wartet sie.
    let k = bei(&s);
    still(&mut s, 60);
    assert_eq!(bei(&s), k);
}

#[test]
fn nach_oben() {
    let mut z = vec!["..........".to_string(); 30];
    z[28] = "..@.......".into();
    z[29] = "##########".into();
    let mut s = treibt("scroll 0 -40", &z.iter().map(|z| z.as_str()).collect::<Vec<_>>());
    still(&mut s, 60);
    assert!(!s.f[0].tot());
    let m = still(&mut s, 240);
    assert!(s.f[0].tot() && !m.contains(&"crush"), "{m:?}");
}

#[test]
fn nach_unten() {
    let mut z = vec!["..........".to_string(); 30];
    z[6] = "..@.......".into();
    z[7] = "####......".into();
    let mut s = treibt("scroll 0 40", &z.iter().map(|z| z.as_str()).collect::<Vec<_>>());
    still(&mut s, 60);
    assert!(!s.f[0].tot());
    still(&mut s, 300);
    assert!(s.f[0].tot());
}

#[test]
fn am_ziel_wartet_sie() {
    let mut f = flach();
    f[3].replace_range(5..8, "@.>");
    let mut s = treibt("scroll 60", &f.iter().map(|z| z.as_str()).collect::<Vec<_>>());
    let m = lauf(&mut s, 60, ein(1.0, 0.0, false));
    assert!(m.contains(&"goal"), "{m:?}");
    let k = bei(&s);
    still(&mut s, 600);
    assert_eq!((bei(&s), s.f[0].tot()), (k, false));
    // Auch was dort noch hinauslaeuft, haelt der Rand nicht mehr auf.
    lauf(&mut s, 240, ein(1.0, 0.0, false));
    assert!(s.f[0].x > k + 160);
}

#[test]
fn wer_nachkommt_haelt_sie_nicht_auf() {
    let f = flach();
    let mut s = treibt("scroll 60", &f.iter().map(|z| z.as_str()).collect::<Vec<_>>());
    s.spieler(2).unwrap();
    still(&mut s, 200);
    let k = bei(&s);
    s.f[0].leben = 0;
    s.nachkommen(0).unwrap();
    assert_eq!(bei(&s), k);
    // Wer weit weg versetzt wird, nimmt sie mit.
    s.versetzen(0, 400, 64);
    assert!(bei(&s) > 250, "{}", bei(&s));
}
