//! Wie eine Taktart dasteht: als C (4/4), durchgestrichen (2/2) oder als
//! Summe (3+2/8) -- und danach, welche Achtel ein Balken verbindet.

use crate::modell::{taktart_pruefen, Ergebnis, Stueck, GANZE};

#[derive(Clone, Debug, PartialEq)]
pub enum Taktbild {
    /// C in 4/4, durchgestrichen in 2/2.
    Zeichen,
    Summe(Vec<i64>),
    /// Keine: jeder Takt geht bis zu seinem Taktstrich (Kadenz). Die Zahlen
    /// dazu sind `FREI` -- so lang ist ein leerer.
    Frei,
}

pub const FREI: (i64, i64) = (1, 1);

/// Zähler, Nenner und wie sie dastehen.
pub type Taktart = ((i64, i64), Option<Taktbild>);

/// `3/4`, `3+2/8`, `common`, `cut` oder `free`.
pub fn lesen(v: &str) -> Ergebnis<Taktart> {
    match v {
        "common" => return Ok(((4, 4), Some(Taktbild::Zeichen))),
        "cut" => return Ok(((2, 2), Some(Taktbild::Zeichen))),
        "free" => return Ok((FREI, Some(Taktbild::Frei))),
        _ => {}
    }
    let fehler = || format!("time={} -- erwartet etwa time=3/4, 3+2/8, common, cut oder free", v);
    let (z, n) = v.split_once('/').ok_or_else(fehler)?;
    let n: i64 = n.parse().map_err(|_| fehler())?;
    let teile: Vec<i64> = z.split('+').map(|t| t.parse().ok().filter(|t| (1..=32).contains(t))).collect::<Option<_>>().ok_or_else(fehler)?;
    let z = teile.iter().sum();
    taktart_pruefen(z, n)?;
    Ok(((z, n), (teile.len() > 1).then_some(Taktbild::Summe(teile))))
}

/// Der Zähler, wie er dasteht.
pub fn zaehler((z, _): (i64, i64), bild: &Option<Taktbild>) -> String {
    match bild { Some(Taktbild::Summe(t)) => t.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("+"), _ => z.to_string() }
}

pub fn text(t: (i64, i64), bild: &Option<Taktbild>) -> String {
    match bild {
        Some(Taktbild::Zeichen) => if t.1 == 4 { "common" } else { "cut" }.to_string(),
        Some(Taktbild::Frei) => "free".to_string(),
        _ => format!("{}/{}", zaehler(t, bild), t.1),
    }
}

/// Als `<time>`.
pub fn xml(t: (i64, i64), bild: &Option<Taktbild>) -> String {
    if *bild == Some(Taktbild::Frei) { return "        <time>\n          <senza-misura/>\n        </time>\n".to_string(); }
    let zeichen = match bild { Some(Taktbild::Zeichen) => format!(" symbol=\"{}\"", text(t, bild)), _ => String::new() };
    format!("        <time{}>\n          <beats>{}</beats>\n          <beat-type>{}</beat-type>\n        </time>\n", zeichen, zaehler(t, bild), t.1)
}

/// In welcher Balkengruppe ein Takt an einer Stelle ist: ein Schlag, in
/// zusammengesetzten Takten eine punktierte Viertel, im Alla breve eine
/// Halbe; sonst, wie die Summe sagt (ohne: 5/8 als 3+2, 7/8 als 2+2+3).
pub fn balken_gruppe(im_takt: i64, (z, n): (i64, i64), bild: &Option<Taktbild>) -> i64 {
    if *bild == Some(Taktbild::Frei) { return im_takt / (GANZE / 4); }
    let summe: &[i64] = match bild {
        Some(Taktbild::Summe(t)) if n >= 8 => t,
        _ => match (z, n) { (5, 8) => &[3, 2], (7, 8) => &[2, 2, 3], (8, 8) => &[3, 3, 2], _ => &[] },
    };
    if !summe.is_empty() {
        let mut ende = 0;
        return summe.iter().take_while(|&&t| { ende += t * GANZE / n; ende <= im_takt }).count() as i64;
    }
    im_takt / if n == 8 && z % 3 == 0 { 3 * GANZE / 8 } else if n == 2 { GANZE / 2 } else { GANZE / n }
}

impl Stueck {
    /// Ob der Takt bei `pos` bis zu seinem Taktstrich geht.
    pub fn frei_an(&self, pos: i64) -> bool { *self.taktbild_an(pos) == Some(Taktbild::Frei) }
    /// Wie die Taktart dasteht, die bei `pos` gilt.
    pub fn taktbild_an(&self, pos: i64) -> &Option<Taktbild> {
        self.grenzen.range(..=pos).rev().find(|(_, g)| g.takt.is_some()).map(|(_, g)| &g.taktbild).unwrap_or(&self.taktbild)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{glyphen as gl, musicxml, satz};

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    #[test]
    fn taktarten_lesen_und_schreiben() {
        let s = stueck("time=common c4/1 | time=cut d/1 | time=3+2/8 e/4. f/4 | time=3/4 g/2. |");
        assert!(s.text().starts_with("time=common "), "{}", s.text());
        assert!(s.text().contains("| time=cut ") && s.text().contains("| time=3+2/8 ") && s.text().contains("| time=3/4 "), "{}", s.text());
        assert_eq!(stueck(&s.text()).text(), s.text());
        assert_eq!((s.taktart_an(2 * GANZE), s.takte()), ((5, 8), 4));
        let z = musicxml::lesen(&musicxml::schreiben(&s), 0).unwrap();
        assert_eq!(z.text(), s.text());
        // zwei <beats> im selben Wert sind eine Summe
        let fremd = musicxml::schreiben(&s).replace("<beats>3+2</beats>", "<beats>3</beats><beat-type>8</beat-type><beats>2</beats>");
        assert_eq!(musicxml::lesen(&fremd, 0).unwrap().text(), s.text());
        // ein neuer Kopf gilt ganz
        assert!(stueck("time=common time=4/4 c4").text().starts_with("time=4/4 "));
        for t in ["3", "3+/8", "0+2/4", "x/4", "40+2/8", "comm"] { assert!(lesen(t).is_err(), "{}", t); }
    }

    #[test]
    fn freie_takte() {
        let s = stueck("time=3/4 key=G c5/2. | time=free c5/8 d e f g a b c6 d/4 | c5/4 d | time=3/4 e/2. | staff=2 R | R | R | R |");
        let x = musicxml::schreiben(&s);
        assert_eq!(x.matches("<senza-misura/>").count(), 1);
        assert_eq!(musicxml::lesen(&x, 0).unwrap().text(), s.text());
        // ein zu langer Takt einer fremden Datei wird einer mit eigener Länge
        let lang = stueck("time=2/4 partial=3/4 c5/4 d e | f/2 | partial=5/8 c/4 d e/8 |");
        assert_eq!(musicxml::lesen(&musicxml::schreiben(&lang), 0).unwrap().text(), lang.text());
        // kein Zeichen, auch nicht am Zeilenende; Pausen füllen den Takt
        let z = satz::setzen(&s, 30.0);
        let text: String = z.glyphen.iter().filter(|g| g[4] == 1.0).map(|g| g[0] as u8 as char).collect();
        assert_eq!(text.replace("34", ""), "", "{}", text);
        assert_eq!(z.glyphen.iter().filter(|g| g[4] == 0.0 && g[0] == gl::PAUSE_1.code as f64).count(), 4);
    }

    #[test]
    fn zeichen_im_satz() {
        let z = satz::setzen(&stueck("time=common c5/1 | time=cut d5/1 | time=3+2/8 e5/4. f5/4 |"), 60.0);
        let n = |c: u32| z.glyphen.iter().filter(|g| g[4] == 0.0 && g[0] == c as f64).count();
        assert_eq!((n(gl::TAKT_C.code), n(gl::TAKT_HALB.code)), (1, 1));
        let oben: String = z.glyphen.iter().filter(|g| g[4] == 1.0).map(|g| g[0] as u8 as char).collect();
        assert_eq!(oben, "3+28");
    }
}
