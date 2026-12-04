//! Gegner mit `crawl`: sie kriechen an Boden, Waenden und Decken entlang und um
//! jede Ecke. Ihr Koerper dreht sich nicht, nur das Bild.

use crate::figur::{Eingabe, Figur};
use crate::spiel::Spiel;
use crate::welt::{Welt, DT};

/// Wo die Flaeche liegt, an der er haftet: (0, 1) = unter ihm, (0, 0) = nirgends.
pub type Seite = (i32, i32);

/// Wohin es an dieser Seite vorwaerts geht.
fn vor(n: Seite, blick: i32) -> Seite { (blick * n.1, -blick * n.0) }

/// Um so viel Grad ist sein Bild im Uhrzeigersinn gedreht.
pub fn winkel(n: Seite) -> i64 {
    match n { (1, _) => 270, (-1, _) => 90, (_, -1) => 180, _ => 0 }
}

/// Wohin er schaut: nach vorn, an einer Wand von ihr weg.
pub fn blick(l: &Figur, n: Seite) -> i32 {
    match n { (0, 0) => l.blick, (0, _) => vor(n, l.blick).0, _ => -n.0 }
}

/// Ist von `l` aus um `d` verschoben an der Seite `n` etwas zum Festhalten?
fn haelt(w: &Welt, l: &Figur, d: Seite, n: Seite) -> bool {
    w.fest(l.x + d.0 + n.0, l.y + d.1 + n.1, l.w, l.h) || (n.1 == 1 && w.steg_auf(l.x + d.0, l.w, l.fuss() + d.1))
}

/// Ein Pixel weiter. `false` = hier geht es so nicht weiter.
fn pixel(w: &Welt, l: &mut Figur, n: &mut Seite, bleibt: bool) -> bool {
    let (a, b) = (*n, vor(*n, l.blick));
    if (b.1 < 0 && l.y <= 0) || (b.1 > 0 && l.fuss() >= w.hoehe * w.t) { return false; }
    let frei = |d: Seite| !w.fest(l.x + d.0, l.y + d.1, l.w, l.h);
    let (hinauf, hinab) = ((b.0 - a.0, b.1 - a.1), (b.0 + a.0, b.1 + a.1));
    let d = if !frei(b) {
        // Eine Schraege hinauf, sonst an der Wand vor ihm weiter.
        if frei(hinauf) && haelt(w, l, hinauf, a) { hinauf }
        else if bleibt { return false }
        else { *n = b; return true }
    }
    else if haelt(w, l, b, a) { b }
    else if haelt(w, l, hinab, a) { hinab }
    else if !bleibt && haelt(w, l, hinab, (-b.0, -b.1)) {
        *n = (-b.0, -b.1);
        hinab
    }
    else { return false };
    (l.x, l.y) = (l.x + d.0, l.y + d.1);
    true
}

impl Spiel {
    /// Ein Schritt eines Gegners mit `crawl`; `zu` = wie weit es zur Figur ist,
    /// wenn er jagt.
    pub fn kriechen(&mut self, i: usize, l: &mut Figur, zu: Option<(i32, i32)>) {
        let w = &self.w;
        let d = &w.dinge[i];
        let (mut n, mut faellt) = (d.haftet, d.an);
        if n == (0, 0) && !faellt {
            n = anfangen(w, l);
            faellt = n == (0, 0);
        }
        // Was ihn trifft, wirft ihn herunter, und ohne Halt faellt er auch.
        if !faellt && (l.gestossen() || !haelt(w, l, (0, 0), n)) { faellt = true; }
        if let Some((dx, dy)) = zu.filter(|_| !faellt && n.1 == -1) {
            // Von der Decke auf die Figur, wenn nichts dazwischen ist.
            faellt = dy > 0 && dx.abs() < l.w && !w.fest(l.mitte(), l.y, 1, dy);
        }
        if faellt {
            l.griff = None;
            l.eingeben(Eingabe::default());
            l.schritt(w, &mut vec![]);
            faellt = !l.boden || l.gestossen();
            n = if faellt { (0, 0) } else { (0, 1) };
        } else {
            // Am Boden und an der Decke laeuft er der Figur nach, bis er bei ihr ist.
            let nach = zu.filter(|_| n.1 != 0).map(|z| if z.0.abs() > 2 { z.0.signum() } else { 0 });
            if let Some(r) = nach.filter(|r| *r != 0) { l.blick = r * n.1; }
            l.haften();
            if nach != Some(0) { l.rx += l.k.speed * DT; }
            while l.rx >= 1.0 {
                l.rx -= 1.0;
                if pixel(w, l, &mut n, self.k.bauten[d.bau].kante) { continue; }
                // Wer jagt, wartet an der Ecke, statt umzukehren.
                if nach.is_none() { l.blick = -l.blick; }
                l.rx = 0.0;
            }
            l.boden = n == (0, 1);
            l.griff = w.mitnehmer((l.x + n.0, l.y + n.1, l.w, l.h)).filter(|_| !l.boden);
        }
        let d = &mut self.w.dinge[i];
        (d.haftet, d.an) = (n, faellt);
    }
}

/// Woran er anfaengt: am Boden unter ihm, sonst an der Decke seiner Kachel, sonst
/// an der Wand daneben.
fn anfangen(w: &Welt, l: &mut Figur) -> Seite {
    for (n, bis) in [((0, 1), 0), ((0, -1), w.t), ((-1, 0), w.t), ((1, 0), w.t)] {
        if let Some(k) = (0..=bis).find(|k| haelt(w, l, (n.0 * k, n.1 * k), n)) {
            (l.x, l.y) = (l.x + n.0 * k, l.y + n.1 * k);
            return n;
        }
    }
    (0, 0)
}
