//! Wippen.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::lesen;
use crate::welt::{Ding, Sorte};

/// Das Brett liegt bei x 112..176, Oberkante 80; der Boden ist bei 144.
const KARTE: &str = "................\n................\n................\n................\n................\n.......w........\n................\n................\n@...............\n################";

fn wippe(zeile: &str) -> Spiel { wippe_auf(zeile, KARTE) }

fn wippe_auf(zeile: &str, karte: &str) -> Spiel { spiel(&format!("platform wippe\n  size 64 6\n  {zeile}\ncrate kiste"), karte) }

fn brett(s: &Spiel) -> &Ding { s.w.dinge.iter().find(|d| d.sorte == Sorte::Plattform).unwrap() }

fn still(s: &mut Spiel, n: usize) { lauf(s, n, ein(0.0, 0.0, false)); }

/// Steht die Figur mit den Fuessen genau auf dem Brett?
fn steht_drauf(s: &Spiel) -> bool {
    let f = &s.f[0];
    f.boden && brett(s).traegt(f.x, f.w, f.fuss())
}

#[test]
fn sie_kippt_zur_schweren_seite_und_nimmt_mit() {
    for (x, grad) in [(168, 20.0), (120, -20.0)] {
        let mut s = wippe("tilt");
        assert!(s.versetzen(0, x, 80));
        still(&mut s, 2);
        assert!(steht_drauf(&s));
        // 500 ms bis ganz gekippt, und die Figur bleibt dabei auf dem Brett.
        let mut wege = vec![];
        for _ in 0..80 {
            still(&mut s, 1);
            assert!(steht_drauf(&s), "{} {} {}", s.f[0].x, s.f[0].fuss(), brett(&s).neigung);
            wege.push(brett(&s).neigung);
        }
        assert_eq!(brett(&s).neigung, grad);
        assert!(wege[50] != grad && wege[60] == grad, "{wege:?}");
        // Sie ist mit hinunter gefahren (rechts tiefer bei positivem Winkel).
        assert!(s.f[0].fuss() > 84, "{}", s.f[0].fuss());
        // Ohne Last wird sie wieder gerade.
        assert!(s.versetzen(0, 20, 144));
        still(&mut s, 70);
        assert_eq!(brett(&s).neigung, 0.0);
        assert!((112..176).all(|px| brett(&s).oben_bei(px) == 80));
    }
}

#[test]
fn in_der_mitte_bleibt_sie_gerade() {
    let mut s = wippe("tilt 30 200");
    assert!(s.versetzen(0, 144, 80));
    still(&mut s, 60);
    assert!(steht_drauf(&s));
    assert_eq!(brett(&s).neigung, 0.0);
}

#[test]
fn sie_setzt_auf_einer_kachel_auf() {
    // Unter dem rechten Ende steht ein Block: weiter als bis dahin kippt sie nicht.
    let karte = KARTE.replace("................\n................\n@", "..........#.....\n................\n@");
    let mut s = wippe_auf("tilt 30", &karte);
    assert!(s.versetzen(0, 168, 80));
    still(&mut s, 120);
    let d = brett(&s);
    assert!(d.neigung > 5.0 && d.neigung < 30.0, "{}", d.neigung);
    assert!((d.x..d.x + d.w).all(|px| !s.w.kacheln_fest(px, d.oben_bei(px), 1, d.h)));
    // Sie liegt auf: ein Schritt weiter steckte sie im Block.
    assert!(s.w.kacheln_fest(d.x + d.w - 1, d.oben_bei(d.x + d.w - 1) + 1, 1, d.h));
    assert!(steht_drauf(&s));
}

#[test]
fn man_geht_ueber_die_schraege_wie_ueber_kacheln() {
    let mut s = wippe("tilt 45 100");
    assert!(s.versetzen(0, 124, 80));
    still(&mut s, 30);
    assert_eq!(brett(&s).neigung, -45.0);
    // Hinauf zur Mitte und dahinter: das Brett kippt unter ihr um, sie geht weiter.
    let mut weiteste = 0;
    for _ in 0..120 {
        lauf(&mut s, 1, ein(1.0, 0.0, false));
        weiteste = weiteste.max(s.f[0].mitte());
        if s.f[0].mitte() > 170 { break; }
    }
    assert!(weiteste > 170, "{weiteste} {}", brett(&s).neigung);
}

#[test]
fn eine_kiste_wiegt_auch() {
    // Die Kiste faellt auf die rechte Seite.
    let karte = KARTE.replace("................\n.......w", "..........k.....\n.......w");
    let mut s = wippe_auf("tilt", &karte);
    still(&mut s, 150);
    let d = brett(&s);
    assert_eq!(d.neigung, 20.0);
    let k = s.w.dinge.iter().find(|d| d.sorte == Sorte::Kiste).unwrap();
    assert!(brett(&s).traegt(k.x, k.w, k.y + k.h), "{} {}", k.x, k.y);
}

#[test]
fn tilt_falsch_geschrieben() {
    let k = lesen("platform w\n  tilt 30 1000\nlevel a\n  map\n    @.\n    ##\n", "t").unwrap();
    assert_eq!(k.bauten[0].kippt, Some((30.0, 120)));
    for (zeilen, fehler) in [("tilt\n  move 10 0", "faehrt nicht"), ("move 10 0\n  tilt", "faehrt nicht"), ("tilt 46", "tilt"), ("tilt 0", "tilt")] {
        let e = lesen(&format!("platform w\n  {zeilen}\nlevel a\n  map\n    @.\n    ##\n"), "t").err().map(|e| e.to_string()).unwrap_or_default();
        assert!(e.contains(fehler), "{zeilen}: {e}");
    }
}
