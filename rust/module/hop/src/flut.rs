//! Wasser, das steigt und faellt: `flood` im Level, `HOP_WATER_SET` im Programm.
//!
//! Unter dem Spiegel ist jede leere Kachel Wasser (`Welt::art_bei`). Der Spiegel
//! geht in ganzen Pixeln und rechnet in ganzen Zahlen, damit er ueberall gleich
//! steigt.

use crate::spiel::Spiel;

/// Der Wasserspiegel eines Levels, in Pixeln von oben.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flut {
    pub y: i32,
    von: i32,
    nach: i32,
    dauer: u32,
    schritt: u32,
    pendelt: bool,
}

/// Ohne `flood` steht das Wasser unter allem.
impl Default for Flut {
    fn default() -> Flut { Flut::fahrt(i32::MAX, i32::MAX, 0, false) }
}

impl Flut {
    /// Geht in `dauer` Schritten von `von` nach `nach`; mit `pendelt` danach
    /// wieder zurueck, immer weiter. Ohne Dauer steht es gleich dort.
    pub fn fahrt(von: i32, nach: i32, dauer: u32, pendelt: bool) -> Flut {
        if dauer == 0 { return Flut { y: nach, von: nach, nach, dauer: 0, schritt: 0, pendelt: false }; }
        Flut { y: von, von, nach, dauer, schritt: 0, pendelt }
    }

    pub fn schritt(&mut self) {
        if self.schritt >= self.dauer { return; }
        self.schritt += 1;
        self.y = self.von + ((self.nach - self.von) as i64 * self.schritt as i64 / self.dauer as i64) as i32;
        if self.schritt == self.dauer && self.pendelt { (self.von, self.nach, self.schritt) = (self.nach, self.von, 0); }
    }
}

impl Spiel {
    /// Das Wasser steht wieder, wie das Level es sagt (Start, Neuanfang, Laden).
    pub fn flut_anfangen(&mut self) {
        self.w.flut = match self.karte.flut {
            Some((von, nach, dauer, pendelt)) => Flut::fahrt(von, nach, dauer, pendelt),
            None => Flut::default(),
        };
    }

    /// Wo der Spiegel steht; ohne Wasser die Unterkante des Levels.
    pub fn flut_y(&self) -> i32 { self.w.flut.y.min(self.w.hoehe * self.w.t) }
}
