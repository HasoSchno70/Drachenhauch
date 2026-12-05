//! Muenzen verlieren (`streuen.rs`).

use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};
use crate::streuen::{LEBEN, SPERRE};
use crate::welt::Sorte;

/// Eine Figur mit einem Leben auf ebenem Boden; `held` steht unter `hero`.
fn feld(held: &str, ring: &str) -> Spiel {
    let q = format!("hero\n  health 1\n{held}item ring\n  size 8 8\n{ring}level a\n  map\n{}",
        [".".repeat(30), ".".repeat(30), ".".repeat(30), ".".repeat(30), format!("{}@{}", ".".repeat(14), ".".repeat(15)), "#".repeat(30)]
            .iter().map(|z| format!("    {z}\n")).collect::<String>());
    let k = lesen(&q, "t").unwrap_or_else(|e| panic!("{e}\n{q}"));
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    s
}

fn ringe(s: &Spiel) -> i64 { s.zaehler.get("rings").copied().unwrap_or(0) }

/// Die verstreuten Ringe, die noch da sind.
fn fliegen(s: &Spiel) -> Vec<usize> {
    (0..s.w.dinge.len()).filter(|&i| { let d = &s.w.dinge[i]; d.da && d.sorte == Sorte::Gegenstand && d.streut > 0 }).collect()
}

#[test]
fn ein_treffer_kostet_die_ringe_statt_leben() {
    let mut s = feld("  scatter ring\n", "  gives rings\n");
    s.zaehler.insert("rings".into(), 5);
    assert!(s.verletzen(0, 1));
    let m: Vec<_> = s.warten.drain(..).map(|e| e.art).collect();
    assert_eq!(m, ["hurt", "scatter"]);
    assert!(!s.f[0].tot() && s.f[0].leben == 1 && ringe(&s) == 0);
    assert_eq!(fliegen(&s).len(), 5);
    // Ohne Ringe kostet der naechste Treffer das Leben.
    lauf(&mut s, 200, ein(0.0, 0.0, false));
    assert!(ringe(&s) <= 2, "{}", ringe(&s));
    s.zaehler.insert("rings".into(), 0);
    assert!(s.verletzen(0, 1) && s.f[0].tot());
}

#[test]
fn hoechstens_so_viele_fliegen() {
    let mut s = feld("  scatter ring\n", "  gives rings\n");
    s.zaehler.insert("rings".into(), 100);
    s.verletzen(0, 1);
    assert_eq!((fliegen(&s).len(), ringe(&s)), (32, 0));
    let mut s = feld("  scatter ring 20\n", "  gives rings 5\n");
    s.zaehler.insert("rings".into(), 12);
    s.verletzen(0, 1);
    assert_eq!(fliegen(&s).len(), 3);
    let mut s = feld("  scatter ring 0\n", "  gives rings\n");
    s.zaehler.insert("rings".into(), 7);
    assert!(s.verletzen(0, 1) && !s.f[0].tot() && ringe(&s) == 0 && fliegen(&s).is_empty());
}

#[test]
fn sie_springen_auf_und_vergehen() {
    let mut s = feld("  scatter ring\n", "  gives rings\n");
    s.zaehler.insert("rings".into(), 16);
    s.verletzen(0, 1);
    let start: Vec<_> = fliegen(&s).iter().map(|&i| (i, s.w.dinge[i].y)).collect();
    let (mut hoch, mut genommen, mut ruhe) = (0, 0, vec![]);
    for n in 1..LEBEN {
        genommen += lauf(&mut s, 1, ein(0.0, 0.0, false)).iter().filter(|e| **e == "item").count() as i64;
        for (k, &(i, y)) in start.iter().enumerate() {
            let d = &s.w.dinge[i];
            if !d.da { continue; }
            assert!(!s.w.fest(d.x, d.y, d.w, d.h), "{n} {:?}", (d.x, d.y));
            if n == 30 && k < 6 && d.y < y - 16 { hoch += 1; }
        }
        if n == LEBEN - 60 { ruhe = fliegen(&s).iter().map(|&i| (i, s.w.dinge[i].x)).collect(); }
    }
    // Die ersten flogen erst hinauf; was keiner aufnahm, springt am Ende flach ueber den Boden.
    let rest = fliegen(&s);
    // Der Boden bremst sie: in der letzten halben Sekunde rutscht keiner mehr weit.
    for (i, x) in ruhe { assert!(!s.w.dinge[i].da || (s.w.dinge[i].x - x).abs() <= 16, "{x} {}", s.w.dinge[i].x); }
    assert!(hoch == 6 && rest.len() >= 4 && ringe(&s) == genommen && genommen + rest.len() as i64 == 16, "{hoch} {}", rest.len());
    assert!(rest.iter().all(|&i| s.w.dinge[i].y + s.w.dinge[i].h >= 5 * 16 - 12));
    // Dann vergehen sie, ohne dass einer zaehlt.
    let vorher = ringe(&s);
    let m = lauf(&mut s, 1, ein(0.0, 0.0, false));
    assert!(start.iter().all(|&(i, _)| !s.w.dinge[i].da) && !m.contains(&"item") && ringe(&s) == vorher, "{m:?}");
}

#[test]
fn erst_nach_einer_weile_aufnehmen() {
    let mut s = feld("  scatter ring\n", "  gives rings\n");
    s.zaehler.insert("rings".into(), 3);
    s.verletzen(0, 1);
    // Sie fliegen mitten aus der Figur, aber noch nimmt sie keinen.
    lauf(&mut s, 1, ein(0.0, 0.0, false));
    assert_eq!(ringe(&s), 0);
    lauf(&mut s, SPERRE as usize, ein(0.0, 0.0, false));
    let i = fliegen(&s)[0];
    let d = &s.w.dinge[i];
    assert!(s.versetzen(0, d.x + d.w / 2, d.y + d.h));
    let m = lauf(&mut s, 1, ein(0.0, 0.0, false));
    assert!(ringe(&s) == 1 && m.contains(&"item") && !s.w.dinge[i].da, "{m:?}");
}

#[test]
fn ein_schild_haelt_sie_fest() {
    let mut s = feld("  scatter ring\n", "  gives rings\nitem stern\n  boost speed +20 hit\n");
    s.zaehler.insert("rings".into(), 4);
    let stern = s.k.bauten.iter().position(|b| b.name == "stern").unwrap();
    let i = s.hinzu(0, stern, s.f[0].mitte(), s.f[0].fuss()).unwrap().unwrap();
    lauf(&mut s, 1, ein(0.0, 0.0, false));
    assert!(!s.w.dinge[i].da);
    assert!(s.verletzen(0, 1));
    assert!(ringe(&s) == 4 && fliegen(&s).is_empty());
}

#[test]
fn scatter_braucht_einen_gegenstand_mit_gives() {
    let ebene = "level a\n  map\n    .@\n    ##\n";
    let e = lesen(&format!("hero\n  scatter ring\nitem ring\n{ebene}"), "t").unwrap_err();
    assert_eq!(e, "t:2: ring braucht gives mit mehr als 0, sonst gibt es nichts zu verlieren");
    let e = lesen(&format!("hero\n  scatter ring\nitem ring\n  gives rings 0\n{ebene}"), "t").unwrap_err();
    assert!(e.ends_with("braucht gives mit mehr als 0, sonst gibt es nichts zu verlieren"), "{e}");
    let e = lesen(&format!("hero\n  scatter ring\nenemy ring\n{ebene}"), "t").unwrap_err();
    assert_eq!(e, "t:2: ring steht hier fuer ein Ding der Art item");
    let e = lesen(&format!("hero\n  scatter ring 300\nitem ring\n  gives r\n{ebene}"), "t").unwrap_err();
    assert!(e.starts_with("t:2: scatter"), "{e}");
}

#[test]
fn ein_stand_nimmt_sie_nicht_mit() {
    let mut s = feld("  scatter ring\n", "  gives rings\n");
    s.zaehler.insert("rings".into(), 6);
    s.verletzen(0, 1);
    lauf(&mut s, 30, ein(0.0, 0.0, false));
    let mut n = Spiel::neu(s.k.clone());
    n.laden(&s.sichern()).unwrap();
    // Was umherflog, ist verloren -- auch nicht als Ringe, die liegen bleiben.
    assert!(!n.w.dinge.iter().any(|d| d.da && d.sorte == Sorte::Gegenstand), "{}", s.sichern());
    assert_eq!(ringe(&n), 0);
}
