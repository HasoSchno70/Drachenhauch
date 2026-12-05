//! `bump`: Gegner stehen einander im Weg.

use crate::kampf::spiel;
use crate::proben::{ein, lauf};

/// Zwei Gegner `g` und `h` gehen aufeinander zu. Liefert, ob sie je ineinander
/// steckten, und wie weit `g` nach rechts kam.
fn begegnung(bump: &str) -> (bool, i32) {
    let mut s = spiel(
        &format!("enemy g\n  walk{bump}\nenemy h\n  walk{bump}"),
        ".@.................\n####...............\n...................\n#..g.........h....#\n###################",
    );
    let (g, h) = (0, 1);
    assert_eq!((s.k.bauten[s.w.dinge[g].bau].name.as_str(), s.k.bauten[s.w.dinge[h].bau].name.as_str()), ("g", "h"));
    s.w.dinge[h].leib.as_mut().unwrap().blick = -1;
    s.w.dinge[g].leib.as_mut().unwrap().blick = 1;
    let (mut drin, mut rechts) = (false, 0);
    for _ in 0..3000 {
        lauf(&mut s, 1, ein(0.0, 0.0, false));
        let (a, b) = (&s.w.dinge[g], &s.w.dinge[h]);
        drin |= a.trifft(b.x, b.y, b.w, b.h);
        rechts = rechts.max(a.x + a.w);
    }
    (drin, rechts)
}

#[test]
fn mit_bump_kehren_gegner_voreinander_um() {
    // Ohne `bump` gehen sie durcheinander hindurch bis an die Wand.
    let (drin, rechts) = begegnung("");
    assert!(drin && rechts > 250, "{rechts}");
    let (drin, rechts) = begegnung("\n  bump");
    assert!(!drin && rechts < 200, "{rechts}");
}

#[test]
fn wer_mit_bump_jagt_bleibt_hinter_dem_anderen() {
    for (bump, steckt) in [("", true), ("\n  bump", false)] {
        let mut s = spiel(&format!("enemy k\n  chase 400{bump}\nenemy w"), "#..k....w......@..#\n###################");
        let (k, w) = (0, 1);
        assert_eq!(s.k.bauten[s.w.dinge[k].bau].name, "k");
        let mut drin = false;
        for _ in 0..1200 {
            s.f[0].sicher = 1.0;
            lauf(&mut s, 1, ein(0.0, 0.0, false));
            let (a, b) = (&s.w.dinge[k], &s.w.dinge[w]);
            drin |= a.trifft(b.x, b.y, b.w, b.h);
        }
        assert_eq!(drin, steckt, "{bump:?}");
        let (a, b) = (&s.w.dinge[k], &s.w.dinge[w]);
        if !steckt { assert!(b.x - (a.x + a.w) <= 4, "dicht dahinter: {} {}", a.x + a.w, b.x); }
    }
}
