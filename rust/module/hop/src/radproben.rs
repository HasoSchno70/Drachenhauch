//! Riesenraeder.

use crate::proben::{ein, lauf};
use crate::spiel::Spiel;
use crate::sprache::{karte_bauen, lesen};

const PLATZ: &str = "................\n................\n................\n................\n................\n................\n................\n................\n.............@..\n################";

fn rad(zeile: &str) -> Result<Spiel, String> {
    let mut q = format!("platform gondel\n  size 24 6\nitem stern\nlevel a\n  {zeile}\n  map\n");
    for z in PLATZ.lines() { q += &format!("    {z}\n"); }
    let k = lesen(&q, "t").map_err(|e| e.to_string())?;
    let mut s = Spiel::neu(k.clone());
    s.starten(karte_bauen(&k, 0)?)?;
    Ok(s)
}

/// Wo die Gondeln mit der Mitte ihrer Oberkante stehen.
fn gondeln(s: &Spiel) -> Vec<(i32, i32)> {
    s.w.dinge.iter().filter(|d| d.rad.is_some()).map(|d| (d.x + d.w / 2, d.y)).collect()
}

#[test]
fn die_gondeln_laufen_im_kreis_und_bleiben_waagerecht() {
    let mut s = rad("wheel 6 4 48 4000 4 gondel").unwrap();
    let (cx, cy) = (6 * 16 + 8, 4 * 16 + 8);
    assert_eq!(gondeln(&s), [(cx + 48, cy), (cx, cy + 48), (cx - 48, cy), (cx, cy - 48)]);
    // Eine Sekunde ist eine Vierteldrehung, im Uhrzeigersinn: rechts geht nach unten.
    lauf(&mut s, 120, ein(0.0, 0.0, false));
    assert_eq!(gondeln(&s), [(cx, cy + 48), (cx - 48, cy), (cx, cy - 48), (cx + 48, cy)]);
    // Dazwischen bleiben sie auf dem Kreis, ganz und waagerecht.
    for _ in 0..60 {
        lauf(&mut s, 1, ein(0.0, 0.0, false));
        for (d, (x, y)) in s.w.dinge.iter().filter(|d| d.rad.is_some()).zip(gondeln(&s)) {
            let r = (((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f64).sqrt();
            assert!((r - 48.0).abs() < 1.0 && (d.w, d.h) == (24, 6), "{x} {y} {r}");
        }
    }
    // Mit negativer Zeit andersherum.
    let mut s = rad("wheel 6 4 48 -4000 1 gondel").unwrap();
    lauf(&mut s, 120, ein(0.0, 0.0, false));
    assert_eq!(gondeln(&s), [(cx, cy - 48)]);
}

#[test]
fn wer_auf_der_gondel_steht_faehrt_mit() {
    let mut s = rad("wheel 6 4 48 4000 1 gondel").unwrap();
    // Auf die Gondel, die rechts steht, und eine Achteldrehung mitfahren.
    let (x, y) = gondeln(&s)[0];
    assert!(s.versetzen(0, x, y));
    lauf(&mut s, 20, ein(0.0, 0.0, false));
    assert!(s.f[0].boden);
    let mut wege = vec![];
    for _ in 0..60 {
        lauf(&mut s, 1, ein(0.0, 0.0, false));
        let (gx, gy) = gondeln(&s)[0];
        wege.push((s.f[0].mitte() - gx, s.f[0].fuss() - gy));
    }
    assert!(wege.iter().all(|&(dx, dy)| dx.abs() <= 1 && dy == 0), "{wege:?}");
    // Und die Gondel ist dabei ein gutes Stueck nach unten gefahren.
    assert!(gondeln(&s)[0].1 - y > 15, "{:?} {y}", gondeln(&s));
}

#[test]
fn wheel_falsch_geschrieben() {
    for (zeile, fehler) in [
        ("wheel 6 4 48 50 4 gondel", "mindestens 100 ms"),
        ("wheel 6 4 48 4000 4", "Name der Gondel"),
        ("wheel 6 4 48 4000 4 stern", "der Art platform"),
        ("wheel 6 4 48 4000 4 wolke", "gibt es nicht"),
        ("wheel 30 4 48 4000 4 gondel", "ausserhalb"),
        ("wheel 6 4 48 4000 65 gondel", "wheel"),
    ] {
        let e = rad(zeile).err().unwrap_or_default();
        assert!(e.contains(fehler), "{zeile}: {e}");
    }
}
