//! Wie das Stück gesetzt und gedruckt werden soll: die Angaben im Kopf, die
//! ein Programm auch einzeln fragt und setzt, und das Papier dazu.

use crate::modell::{Ergebnis, Namen, Stueck};

/// Papier, Rand und Linienabstand, alles in Hundertstel Millimetern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blatt {
    pub papier: (i32, i32),
    pub rand: i32,
    pub raum: i32,
}

impl Default for Blatt {
    fn default() -> Blatt { Blatt { papier: PAPIERE[0].1, rand: 1500, raum: 175 } }
}

/// Die Papiere mit Namen, hochkant; ein `l` dahinter legt sie quer.
const PAPIERE: [(&str, (i32, i32)); 5] = [("a4", (21000, 29700)), ("a3", (29700, 42000)), ("a5", (14800, 21000)), ("letter", (21590, 27940)), ("legal", (21590, 35560))];

/// Was im Kopf an- und ausgeht oder einen Wert hat, mit seiner Vorgabe.
pub const WAHLEN: [(&str, &str); 13] = [("numbers", "off"), ("pages", "off"), ("written", "off"), ("multirest", "off"), ("bars", "auto"), ("names", "off"),
    ("hide", "off"), ("swing", "off"), ("frames", "off"), ("paper", "a4"), ("margin", "15"), ("space", "1.75"), ("fermata", "2")];

fn mm(h: i32) -> String { format!("{}", h as f64 / 100.0) }

/// Millimeter zwischen `von` und `bis`, auf Hundertstel gerundet.
fn mm_lesen(t: &str, von: f64, bis: f64) -> Option<i32> {
    t.parse::<f64>().ok().filter(|m| (von..=bis).contains(m)).map(|m| (m * 100.0).round() as i32)
}

impl Blatt {
    /// `a4`, quer `a4l`, oder Breite und Höhe in Millimetern: `170x240`.
    fn papier_text(&self) -> String {
        let (b, h) = self.papier;
        for (n, p) in PAPIERE {
            if p == (b, h) { return n.into(); }
            if p == (h, b) { return format!("{}l", n); }
        }
        format!("{}x{}", mm(b), mm(h))
    }

    /// Papier in Millimetern, etwa aus einer Datei: gerundet, und was fast ein
    /// Papier mit Namen ist, ist es.
    pub fn papier_setzen(&mut self, breite: f64, hoehe: f64) -> Ergebnis<()> {
        let nah = |p: (i32, i32)| (p.0 as f64 - breite * 100.0).abs() < 100.0 && (p.1 as f64 - hoehe * 100.0).abs() < 100.0;
        let p = PAPIERE.iter().flat_map(|p| [p.1, (p.1 .1, p.1 .0)]).find(|&p| nah(p));
        let p = p.unwrap_or(((breite.round() * 100.0) as i32, (hoehe.round() * 100.0) as i32));
        self.setzen("paper", &format!("{}x{}", mm(p.0), mm(p.1)))
    }

    pub fn setzen(&mut self, k: &str, v: &str) -> Ergebnis<()> {
        let mut n = *self;
        match k {
            "paper" => {
                let hoch = PAPIERE.iter().find(|p| p.0 == v).map(|p| p.1);
                let quer = v.strip_suffix('l').and_then(|w| PAPIERE.iter().find(|p| p.0 == w)).map(|p| (p.1 .1, p.1 .0));
                let frei = v.split_once('x').and_then(|(b, h)| Some((mm_lesen(b, 50.0, 2000.0)?, mm_lesen(h, 50.0, 2000.0)?)));
                n.papier = hoch.or(quer).or(frei).ok_or_else(|| format!("paper={} -- erwartet a3, a4, a5, letter, legal (quer: a4l) oder Breite und Hoehe in mm wie 170x240", v))?;
            }
            "margin" => n.rand = mm_lesen(v, 0.0, 100.0).ok_or_else(|| format!("margin={} -- erwartet den Rand in mm, 0 bis 100", v))?,
            _ => n.raum = mm_lesen(v, 0.5, 10.0).ok_or_else(|| format!("space={} -- erwartet den Abstand zweier Notenlinien in mm, 0.5 bis 10", v))?,
        }
        if 2 * n.rand + 10 * n.raum > n.papier.0.min(n.papier.1) { return Err(format!("{}={} -- so bleibt auf dem Papier kein Platz fuer Noten", k, v)); }
        *self = n;
        Ok(())
    }
}

impl Stueck {
    /// Der Wert einer Angabe aus `WAHLEN`, wie er im Notentext steht.
    pub fn wahl(&self, k: &str) -> String {
        let an = |b: bool| if b { "on" } else { "off" }.to_string();
        match k {
            "numbers" => an(self.taktzahlen),
            "pages" => an(self.seitenzahlen),
            "written" => an(self.geschrieben),
            "multirest" => an(self.mehrtaktpausen),
            "bars" => if self.takte_je_zeile > 0 { self.takte_je_zeile.to_string() } else { "auto".into() },
            "names" => self.notennamen.and_then(|n| Namen::WERTE.iter().find(|w| w.1 == n)).map_or("off", |w| w.0).into(),
            "hide" => an(self.leere_weg),
            "swing" => an(self.swing),
            "frames" => an(self.griffbilder),
            "paper" => self.blatt.papier_text(),
            "margin" => mm(self.blatt.rand),
            "fermata" => format!("{}", self.fermate),
            _ => mm(self.blatt.raum),
        }
    }

    /// Eine Angabe aus `WAHLEN` setzen (`written` schreibt die Noten um).
    pub fn wahl_setzen(&mut self, k: &str, v: &str) -> Ergebnis<()> {
        let mut neu = self.clone();
        neu.kopf(k, v)?;
        if k == "written" {
            neu = self.clone();
            neu.umschreiben(v == "on")?;
        }
        *self = neu;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musicxml;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    fn kopf(s: &Stueck) -> String { s.text().lines().next().unwrap().split_once("tempo=120").unwrap().1.trim().to_string() }

    #[test]
    fn jede_angabe_im_kopf() {
        // alle auf einen anderen Wert, einzeln gesetzt und als Notentext gelesen
        let werte = ["on", "on", "on", "on", "3", "german", "on", "on", "on", "a5l", "12.5", "2", "1.5"];
        let mut s = stueck("c4/1 |");
        for ((k, v), w) in WAHLEN.iter().zip(werte) {
            assert_eq!(s.wahl(k), *v, "{}", k);
            s.wahl_setzen(k, w).unwrap();
            assert_eq!(s.wahl(k), w, "{}", k);
        }
        assert_eq!(kopf(&s), "numbers=on pages=on written=on multirest=on bars=3 names=german hide=on swing=on frames=on paper=a5l margin=12.5 space=2 fermata=1.5");
        let z = stueck(&s.text());
        for ((k, v), w) in WAHLEN.iter().zip(werte) {
            assert_eq!(z.wahl(k), w, "{}", k);
            s.wahl_setzen(k, v).unwrap();
        }
        assert_eq!(kopf(&s), "");
    }

    #[test]
    fn papier() {
        let mut b = Blatt::default();
        for (v, w) in [("a4", (21000, 29700)), ("a3l", (42000, 29700)), ("letter", (21590, 27940)), ("170x240.5", (17000, 24050))] {
            b.setzen("paper", v).unwrap();
            assert_eq!((b.papier, b.papier_text()), (w, v.to_string()));
        }
        b.setzen("paper", "297x210").unwrap();
        assert_eq!(b.papier_text(), "a4l");
        for (k, v) in [("paper", "a9"), ("paper", "20x300"), ("paper", "l"), ("margin", "-1"), ("margin", "100"), ("space", "0"), ("space", "nan")] {
            assert!(b.setzen(k, v).is_err(), "{}={}", k, v);
        }
        assert_eq!(b.papier_text(), "a4l");
    }

    #[test]
    fn papier_in_musicxml() {
        let um = |t: &str| musicxml::alle_lesen(&musicxml::schreiben(&stueck(t))).unwrap().blatt;
        let b = stueck("paper=170x240 margin=12 space=1.6 c4/1 |").blatt;
        assert_eq!(um("paper=170x240 margin=12 space=1.6 c4/1 |"), b);
        assert!(!musicxml::schreiben(&stueck("c4/1 |")).contains("<defaults>"));
        // so schreibt es MuseScore: gerundet ist es die Vorgabe
        let x = musicxml::schreiben(&stueck("c4/1 |")).replace("</identification>", "</identification>\n<defaults><scaling><millimeters>6.99911</millimeters><tenths>40</tenths></scaling>\
            <page-layout><page-height>1696.94</page-height><page-width>1200.48</page-width><page-margins type=\"both\"><left-margin>85.7252</left-margin></page-margins></page-layout></defaults>");
        assert_eq!(musicxml::alle_lesen(&x).unwrap().blatt, Blatt::default());
        let x2 = x.replace("1696.94", "1596.60").replace("1200.48", "1233.87");
        assert_eq!(musicxml::alle_lesen(&x2).unwrap().blatt.papier, (21590, 27940));
        // Unsinn darin ist kein Fehler, das Papier bleibt
        let x = x.replace("1696.94", "3");
        assert_eq!(musicxml::alle_lesen(&x).unwrap().blatt.papier, (21000, 29700));
        // der Auszug hat dasselbe Papier
        assert_eq!(stueck("paper=a5 part=\"A\" c4/1 | staff=2 part=\"B\" c4/1 |").auszug(1).unwrap().blatt.papier, (14800, 21000));
    }
}
