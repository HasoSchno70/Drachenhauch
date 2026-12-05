//! Die Weltkarte: lesen, gehen, Sperren, geschafft.

use std::collections::BTreeSet;

use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen, Katalog};
use crate::weltkarte::{anfangen, gehen, lage, losgehen};

const LEVELS: &str = "level a\n  map\n    @..>\n    ####\nlevel b\n  map\n    @..>\n    ####\nlevel c\n  map\n    @..>\n    ####\n";

/// @ links, 1 (a) daneben; von 1 geht es nach rechts zu 2 (b) und hinunter zu 3 (c).
const INSEL: &str = "world insel \"Die Insel\"\n  1 = a\n  2 = b\n  3 = c\n  map\n    @-1-2\n    ..|..\n    ..+-3\n";

fn katalog(welt: &str) -> Katalog { lesen(&format!("{LEVELS}{welt}"), "t").unwrap_or_else(|e| panic!("{e}")) }

fn fehler(welt: &str) -> String { lesen(&format!("{LEVELS}{welt}"), "t").unwrap_err() }

fn satz(namen: &[&str]) -> BTreeSet<String> { namen.iter().map(|s| s.to_string()).collect() }

#[test]
fn die_karte_wird_gelesen() {
    let k = katalog(INSEL);
    let w = &k.welten[0];
    assert_eq!((w.name.as_str(), w.titel.as_str(), w.breite, w.hoehe), ("insel", "Die Insel", 5, 3));
    assert_eq!(w.knoten.len(), 4);
    let eins = w.knoten.iter().position(|n| n.level.as_deref() == Some("a")).unwrap();
    // Nach rechts zu b ueber eine Zelle, hinunter um die Ecke zu c.
    let (rechts, unten) = (w.knoten[eins].wege[0].as_ref().unwrap(), w.knoten[eins].wege[1].as_ref().unwrap());
    assert_eq!(w.knoten[rechts.0].level.as_deref(), Some("b"));
    assert_eq!(rechts.1, [(2, 0), (3, 0), (4, 0)]);
    assert_eq!(w.knoten[unten.0].level.as_deref(), Some("c"));
    assert_eq!(unten.1, [(2, 0), (2, 1), (2, 2), (3, 2), (4, 2)]);
    assert!(w.knoten[eins].wege[3].is_none());
    // Und zurueck: von c nach links fuehrt derselbe Weg zu a.
    let c = unten.0;
    assert_eq!(w.knoten[c].wege[2].as_ref().unwrap().0, eins);
}

#[test]
fn gehen_bis_zum_naechsten_knoten_und_gesperrt_bis_geschafft() {
    let k = katalog(INSEL);
    let mut r = anfangen(&k, 0, "");
    let w = &k.welten[0];
    assert_eq!(r.knoten, w.anfang);
    let nichts = satz(&[]);
    // Vom Anfang aus ist immer offen; nach oben ist kein Weg.
    assert!(!losgehen(&k, &mut r, (0.0, -1.0), &nichts));
    assert!(losgehen(&k, &mut r, (1.0, 0.2), &nichts));
    assert!(!losgehen(&k, &mut r, (1.0, 0.0), &nichts), "schon unterwegs");
    assert!(!gehen(&mut r, 0.5));
    assert_eq!(lage(w, &r), (0.5, 0.0));
    assert!(!gehen(&mut r, 1.0));
    assert_eq!(lage(w, &r), (1.5, 0.0));
    assert!(gehen(&mut r, 0.5));
    assert_eq!(w.knoten[r.knoten].level.as_deref(), Some("a"));
    assert_eq!(lage(w, &r), (2.0, 0.0));
    // a ist nicht geschafft, b und c auch nicht: weiter geht es nicht, zurueck schon.
    assert!(!losgehen(&k, &mut r, (1.0, 0.0), &nichts));
    assert!(!losgehen(&k, &mut r, (0.0, 1.0), &nichts));
    let a = satz(&["a"]);
    assert!(losgehen(&k, &mut r, (0.0, 1.0), &a));
    assert!(!gehen(&mut r, 2.5));
    assert_eq!(lage(w, &r), (2.5, 2.0), "um die Ecke");
    assert!(gehen(&mut r, 1.5));
    assert_eq!(w.knoten[r.knoten].level.as_deref(), Some("c"));
}

#[test]
fn wie_die_felder_aussehen() {
    let k = katalog(INSEL);
    let w = &k.welten[0];
    let st = |x, y, g: &[&str]| w.stand(x, y, &satz(g));
    assert_eq!([st(0, 0, &[]), st(1, 0, &[]), st(2, 0, &[]), st(4, 0, &[]), st(0, 1, &[]), st(9, 9, &[])],
               ["start", "path", "open", "locked", "", ""]);
    assert_eq!([st(2, 0, &["a"]), st(4, 0, &["a"]), st(4, 2, &["a"])], ["done", "open", "open"]);
}

#[test]
fn eine_neue_reise_beginnt_am_letzten_level() {
    let k = katalog(INSEL);
    let r = anfangen(&k, 0, "B");
    assert_eq!(k.welten[0].knoten[r.knoten].level.as_deref(), Some("b"));
    let r = anfangen(&k, 0, "gibtsnicht");
    assert_eq!(r.knoten, k.welten[0].anfang);
}

#[test]
fn am_ziel_ist_das_level_geschafft_und_bleibt_im_stand() {
    let k = katalog(INSEL);
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    assert!(s.geschafft.is_empty());
    let m = lauf(&mut s, 240, ein(1.0, 0.0, false));
    assert!(m.contains(&"goal"), "{m:?}");
    assert_eq!(s.geschafft, satz(&["a"]));
    let stand = s.sichern();
    // Ein neues Level aendert nichts daran.
    s.starten(karte_bauen(&k, 1).unwrap()).unwrap();
    assert_eq!(s.geschafft, satz(&["a"]));
    let mut t = Spiel::neu(k.clone());
    t.starten(karte_bauen(&k, 0).unwrap()).unwrap();
    t.laden(&stand).unwrap();
    assert_eq!(t.geschafft, satz(&["a"]));
}

#[test]
fn fehler_in_der_karte() {
    let kopf = "world w\n  1 = a\n  map\n";
    let f = |karte: &str| fehler(&format!("{kopf}{karte}"));
    assert!(f("    @-1\n    @..\n").contains("@ steht zweimal"), "{}", f("    @-1\n    @..\n"));
    assert!(f("    .-1\n").contains("fehlt der Anfang @"));
    assert!(f("    @-1-\n").contains("Spalte 3 endet ohne Knoten"), "{}", f("    @-1-\n"));
    assert!(f("    @-+-1\n    ..|..\n").contains("Spalte 2 verzweigt sich ohne Knoten"), "{}", f("    @-+-1\n    ..|..\n"));
    assert!(f("    @-1-2\n").contains("2 steht auf der Weltkarte ohne ="));
    assert!(fehler("world w\n  1 = d\n  map\n    @-1\n").contains("das Level d gibt es nicht"));
    assert!(fehler("world w\n  @ = a\n  map\n    @-1\n").contains("@ ist auf der Weltkarte schon vergeben"));
    assert!(fehler("world w\n  1 = a\n").contains("world w: es fehlt map"));
    assert!(fehler("world w\n  1 = a\n  1 = b\n").contains("1 steht schon da"));
    assert!(fehler("world w\n  speed 3\n").contains("eine Weltkarte kennt map"));
    assert!(fehler("world w\n  map\n    @\nworld W\n").contains("world W gibt es schon"));
    // Die Zeile stimmt: der Weg endet in der zweiten Reihe der Karte.
    let n = LEVELS.lines().count();
    assert!(f("    @-1\n    ..|\n").starts_with(&format!("t:{}:", n + 5)), "{}", f("    @-1\n    ..|\n"));
}
