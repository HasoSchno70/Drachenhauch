//! Eine zweite Stimme zur Melodie: in Terzen oder Sexten in der Tonart,
//! oder nach den Akkordsymbolen ein Ton des Akkords, der dazu passt.

use crate::begleiten::Griff;
use crate::modell::{Element, Ergebnis, Kopf, Stueck, Ton};
use crate::umformen::auf_stufe;

/// Wie die zweite Stimme zur ersten steht.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Abstand { Terzen, Sexten, Akkord }

/// `thirds`, `sixths` oder `chords`, dazu auf Wunsch `above`.
pub fn art_lesen(t: &str) -> Ergebnis<(Abstand, bool)> {
    let t = t.to_ascii_lowercase();
    let w: Vec<&str> = t.split_whitespace().collect();
    let (art, oben) = match w.as_slice() {
        [a] => (*a, false),
        [a, "above"] | ["above", a] => (*a, true),
        _ => ("", false),
    };
    let abstand = match art {
        "thirds" => Abstand::Terzen,
        "sixths" => Abstand::Sexten,
        "chords" => Abstand::Akkord,
        _ => return Err(format!("how \"{}\" -- erwartet thirds, sixths oder chords, auf Wunsch mit above", t.trim())),
    };
    Ok((abstand, oben))
}

/// In welchen Abständen (Halbtöne) ein Ton des Akkords zur Melodie passt,
/// das Beste zuerst: Terz, Sexte, dann Quarte und Quinte.
const PASST: [i32; 6] = [3, 4, 8, 9, 5, 7];

/// Der Ton des Akkords, der zur Melodie `m` (MIDI) am besten passt, unter
/// oder über ihr; keiner: `None`.
fn akkordton(g: &Griff, m: i32, oben: bool) -> Option<Ton> {
    let klassen: Vec<i32> = g.abstaende.iter().map(|a| (g.grund.1 + a).rem_euclid(12)).collect();
    let r = if oben { 1 } else { -1 };
    PASST.iter().map(|d| m + r * d).find(|x| klassen.contains(&x.rem_euclid(12))).map(|x| g.ton(x))
}

impl Stueck {
    /// Von `von` bis `bis` eine zweite Stimme zur ersten von System `s`
    /// schreiben: unter ihr (`oben`: über ihr) in Terzen oder Sexten der
    /// Tonart, oder nach den Akkordsymbolen. Was dort in Stimme 2 stand, geht;
    /// die Melodie bleibt. Im Akkord zählt der oberste Ton.
    pub fn zweite_stimme(&mut self, s: usize, von: i64, bis: i64, abstand: Abstand, oben: bool) -> Ergebnis<()> {
        if self.schlagzeug(s) { return Err(format!("System {} ist ein Schlagzeug, seine Toene haben keine Stufen", s + 1)); }
        let symbole = if abstand == Abstand::Akkord { self.symbole() } else { Vec::new() };
        if abstand == Abstand::Akkord && symbole.is_empty() { return Err("das Stueck hat keine Akkordsymbole -- erst SCORE_FIND_CHORDS oder \"Am\" im Notentext".into()); }
        if self.geschrieben { return self.als_klingend(|st| st.zweite_stimme(s, von, bis, abstand, oben)); }
        let mut z = self.herausnehmen(s, von, bis)?;
        z.anweisungen.clear();
        let erste = z.stimmen.first().cloned().unwrap_or_default();
        let schritte = match abstand { Abstand::Sexten => 5, _ => 2 } * if oben { 1 } else { -1 };
        let mut zweite: Vec<Element> = Vec::with_capacity(erste.len());
        // (Ton der Melodie, gebunden; Ton der zweiten Stimme) davor
        let mut davor: Option<(i32, bool, Ton)> = None;
        let mut p = von;
        for x in &erste {
            let an = p;
            p += x.dauer;
            let mut y = Element { koepfe: Vec::new(), staerke: None, finger: Vec::new(), saiten: Vec::new(), legato_auf: 0, legato_zu: 0,
                                  vorschlaege: Vec::new(), kreuz: None, silben: Vec::new(), ..x.clone() };
            let Some(k) = x.koepfe.last().filter(|_| !x.unsichtbar) else {
                // wo die Melodie schweigt, steht nur ihre Pause
                y.unsichtbar = true;
                y.artikel = 0;
                zweite.push(y);
                davor = None;
                continue;
            };
            let m = k.ton.midi();
            let ton = match davor {
                // ein Haltebogen hält auch unten
                Some((dm, true, t)) if dm == m => t,
                _ => {
                    let g = if abstand == Abstand::Akkord { symbole.iter().rev().find(|x| x.0 <= an).and_then(|x| x.1.as_ref()) } else { None };
                    match g.and_then(|g| akkordton(g, m, oben)) {
                        Some(t) => t,
                        None => {
                            let t = self.tonart_in(s, an);
                            auf_stufe(&k.ton, k.ton.diatonisch() + schritte, (t, t), 1)
                        }
                    }
                }
            };
            if ton.oktave < 0 || ton.midi() > 127 { return Err(format!("ein Ton laege bei {} -- erwartet c0 bis g9", ton.text())); }
            y.koepfe = vec![Kopf { ton, bogen: k.bogen }];
            davor = Some((m, k.bogen, ton));
            zweite.push(y);
        }
        z.stimmen = vec![Vec::new(), zweite];
        let mut st = self.clone();
        st.hineinsetzen(s, von, z)?;
        Stueck::neu().lesen(&st.text()).map_err(|e| format!("so geht das Stueck nicht auf: {}", e))?;
        *self = st;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::PPQ;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    /// Der Notentext nach der zweiten Stimme über das ganze Stück.
    fn zweistimmig(t: &str, art: &str) -> String {
        let mut st = stueck(t);
        let ende = st.laenge();
        let (a, o) = art_lesen(art).unwrap();
        st.zweite_stimme(0, 0, ende, a, o).unwrap_or_else(|e| panic!("{}: {}", t, e));
        st.text().split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn terzen_und_sexten_in_der_tonart() {
        let t = zweistimmig("key=G g4/4 a b c5 | d5/2 r/2 |", "thirds");
        assert!(t.ends_with("voice=2 e4/4 f#4/4 g4/4 a4/4 | b4/2 s/2 |"), "{}", t);
        let t = zweistimmig("key=G g4/4 a b c5 | d5/2 r/2 |", "sixths");
        assert!(t.ends_with("voice=2 b3/4 c4/4 d4/4 e4/4 | f#4/2 s/2 |"), "{}", t);
        let t = zweistimmig("key=F f4/4 g a bb |", "thirds above");
        assert!(t.ends_with("voice=2 a4/4 bb4/4 c5/4 d5/4 |"), "{}", t);
        // ein Vorzeichen, das von der Tonart abweicht, weicht unten ebenso ab
        let t = zweistimmig("c5/4 c#5 d5 r |", "thirds");
        assert!(t.ends_with("voice=2 a4/4 a#4/4 b4/4 s/4 |"), "{}", t);
        // im Akkord der oberste Ton; gebunden bleibt gebunden
        let t = zweistimmig("<c4 e g>/2 g4/4~ g/4 | g4/1 |", "thirds");
        assert!(t.ends_with("voice=2 e4/2 e4/4~ e4/4 | e4/1 |"), "{}", t);
        // Artikulation geht mit, eine Fermate auf der Pause bleibt oben
        let t = zweistimmig("c5/4-. d5/4-fermata e5/4 r/4-fermata |", "thirds");
        assert!(t.ends_with("voice=2 a4/4-. b4/4-fermata c5/4 s/4 |"), "{}", t);
    }

    #[test]
    fn nach_den_akkordsymbolen() {
        // Terz, wo sie im Akkord liegt, sonst Sexte, dann Quarte oder Quinte
        let t = zweistimmig("\"C\"e5/4 c5 g4 d5 | \"G7\"f5/4 d5 b4 g4 |", "chords");
        assert!(t.ends_with("voice=2 c5/4 e4/4 e4/4 g4/4 | d5/4 b4/4 g4/4 b3/4 |"), "{}", t);
        // passt kein Ton des Akkords, eine Terz in der Tonart
        let t = zweistimmig("\"C\"f#5/1 |", "chords");
        assert!(t.ends_with("voice=2 d#5/1 |"), "{}", t);
        let t = zweistimmig("\"C\"e4/4 c4 g4 c4 |", "chords above");
        assert!(t.ends_with("voice=2 g4/4 e4/4 e5/4 e4/4 |"), "{}", t);
        // geschrieben nach dem Akkord: unter E ein gis
        let t = zweistimmig("\"E\"b4/1 |", "chords");
        assert!(t.ends_with("voice=2 g#4/1 |"), "{}", t);
        // ein gebundener Ton behält seinen Partner, auch wenn der Akkord wechselt
        let t = zweistimmig("\"C\"g4/2 g4/2~ | \"G\"g4/2 b4/2 |", "chords");
        assert!(t.ends_with("voice=2 e4/2 e4/2~ | e4/2 g4/2 |"), "{}", t);
        // der Bass eines Schrägstrichs gehört dazu
        let t = zweistimmig("\"D/C\"e5/1 |", "chords");
        assert!(t.ends_with("voice=2 c5/1 |"), "{}", t);
        // die Symbole klingen: die Klarinette wird klingend gesetzt und so geschrieben, wie sie liest
        let mut st = stueck("written=on \"C\"e5/4 c5 g4 d5 | staff=2 part=\"Klarinette\" transpose=-2 f#5/4 d5 a4 e5 |");
        st.zweite_stimme(1, 0, 4 * PPQ, Abstand::Akkord, false).unwrap();
        assert!(st.text().trim_end().ends_with("d5/4 f#4/4 f#4/4 a4/4 |"), "{}", st.text());
    }

    #[test]
    fn stelle_und_was_dort_stand() {
        // nur der zweite Takt; die alte zweite Stimme dort geht, davor bleibt sie
        let mut st = stueck("c5/1 | e5/2 d5 | c5/1 | voice=2 g4/1 | g4/1 | g4/1 |");
        st.zweite_stimme(0, 4 * PPQ, 8 * PPQ, Abstand::Terzen, false).unwrap();
        let t = st.text().split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(t.ends_with("voice=2 g4/1 | c5/2 b4/2 | g4/1 |"), "{}", t);
        // die Melodie bleibt, wie sie war, Liedtext und Stärke nur oben
        let mut st = stueck("lyrics=\"la la la\" !p c5/4 d e r |");
        st.zweite_stimme(0, 0, 4 * PPQ, Abstand::Terzen, false).unwrap();
        let t = st.text();
        assert!(t.contains("!p c5/4 d5/4 e5/4 r/4"), "{}", t);
        assert_eq!(t.matches("!p").count(), 1, "{}", t);
        assert!(t.contains("voice=2") && t.contains("a4/4 b4/4 c5/4 s/4"), "{}", t);
        // geschrieben, wie die Klarinette liest
        let mut st = stueck("written=on staff=1 part=\"Klarinette\" transpose=-2 key=D d5/4 e f# g |");
        st.zweite_stimme(0, 0, 4 * PPQ, Abstand::Terzen, false).unwrap();
        assert!(st.text().trim_end().ends_with("b4/4 c#5/4 d5/4 e5/4 |"), "{}", st.text());
    }

    #[test]
    fn was_nicht_geht() {
        for (t, s, a, f) in [("c4/1 |", 0, "chords", "keine Akkordsymbole"),
                             ("c4/1 | staff=2 clef=percussion bd/1 |", 1, "thirds", "System 2 ist ein Schlagzeug"),
                             ("c0/1 |", 0, "thirds", "ein Ton laege bei a-1 -- erwartet c0 bis g9"),
                             ("g9/1 |", 0, "thirds above", "ein Ton laege bei b9")] {
            let mut st = stueck(t);
            let e = st.laenge();
            let (a, o) = art_lesen(a).unwrap();
            let fehler = st.zweite_stimme(s, 0, e, a, o).unwrap_err();
            assert!(fehler.contains(f), "{}", fehler);
            assert_eq!(st.text(), stueck(t).text());
        }
        for t in ["", "fourths", "thirds below", "above", "thirds sixths"] {
            assert!(art_lesen(t).unwrap_err().contains("erwartet thirds, sixths oder chords"), "{}", t);
        }
        assert_eq!(art_lesen("Above Sixths").unwrap(), (Abstand::Sexten, true));
    }
}
