//! Eine Stelle umformen: in der Tonart verschieben, spiegeln, rückwärts, in
//! doppelten oder halben Werten.

use crate::modell::{tonart_alter, Element, Ergebnis, Stueck, Ton, KUERZESTE, MAX_STIMMEN, ZUR_NAECHSTEN};

/// Was mit der Stelle geschieht.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form { Stufen(i32), Spiegel, Rueckwaerts, Doppelt, Halb }

impl Form {
    pub fn lesen(t: &str) -> Ergebnis<Form> {
        let w: Vec<&str> = t.split_whitespace().collect();
        match w.as_slice() {
            ["steps", n] => if let Some(n) = n.parse().ok().filter(|n| (-35..=35).contains(n)) { return Ok(Form::Stufen(n)); },
            ["mirror"] => return Ok(Form::Spiegel),
            ["backwards"] => return Ok(Form::Rueckwaerts),
            ["double"] => return Ok(Form::Doppelt),
            ["halve"] => return Ok(Form::Halb),
            _ => {}
        }
        Err(format!("how '{}' -- erwartet \"steps 2\" (-35 bis 35), \"mirror\", \"backwards\", \"double\" oder \"halve\"", t))
    }
}

/// Der Ton auf einer anderen Stufe; ein Vorzeichen, das von der Tonart abweicht,
/// weicht dort ebenso ab (gespiegelt: andersherum).
pub(crate) fn auf_stufe(t: &Ton, d: i32, (alt, neu): (i32, i32), um: i32) -> Ton {
    let stufe = d.rem_euclid(7);
    let ab = (t.alter - tonart_alter(alt, t.stufe)) * um;
    Ton { stufe, oktave: d.div_euclid(7), alter: (tonart_alter(neu, stufe) + ab).clamp(-2, 2), ..*t }
}

/// Die Elemente einer Stimme rückwärts. Was zwei Noten verbindet, verbindet sie
/// weiter; Liedtext und Stärken bleiben, wo sie stehen.
fn rueckwaerts(e: &mut Vec<Element>) {
    let mut p = 0;
    let staerken: Vec<(i64, u8)> = e.iter().filter_map(|x| { let an = p; p += x.dauer; Some((an, x.staerke?)) }).collect();
    let klingt = |x: &Element| !x.koepfe.is_empty() && !x.unsichtbar;
    let mut silben: Vec<_> = e.iter().filter(|x| klingt(x)).map(|x| x.silben.clone()).collect();
    silben.reverse();
    // (ein Haltebogen hängt an der Note davor, ein Glissando ebenso)
    let binden: Vec<(Vec<i32>, u64)> = e.iter().map(|x| (x.koepfe.iter().filter(|k| k.bogen).map(|k| k.ton.klang()).collect(), x.artikel & ZUR_NAECHSTEN)).collect();
    e.reverse();
    let n = e.len();
    for (i, x) in e.iter_mut().enumerate() {
        x.staerke = None;
        std::mem::swap(&mut x.legato_auf, &mut x.legato_zu);
        if klingt(x) { x.silben = silben.pop().unwrap_or_default(); }
        // das Element, das hier folgt, stand davor
        let (boegen, weiter) = if i + 1 < n { binden[n - 2 - i].clone() } else { Default::default() };
        x.artikel = x.artikel & !ZUR_NAECHSTEN | weiter;
        for k in x.koepfe.iter_mut() { k.bogen = boegen.contains(&k.ton.klang()); }
    }
    let mut p = 0;
    for x in e.iter_mut() {
        x.staerke = staerken.iter().rev().find(|s| p <= s.0 && s.0 < p + x.dauer).map(|s| s.1);
        p += x.dauer;
    }
}

impl Stueck {
    /// Die Stelle von `von` bis `bis` in `n` Systemen ab `s` umformen, `stimme`
    /// 0 alle, sonst nur diese. Liefert, wie lang sie danach ist; doppelt so
    /// lange Noten nehmen den Platz derer dahinter, halb so lange lassen Pausen.
    pub fn umformen(&mut self, s: usize, n: usize, stimme: usize, von: i64, bis: i64, form: Form) -> Ergebnis<i64> {
        let mut st = self.clone();
        for s in s..s + n {
            let mut z = self.herausnehmen(s, von, bis)?;
            z.anweisungen.clear();
            if stimme > 0 { for (v, e) in z.stimmen.iter_mut().enumerate() { if v + 1 != stimme { e.clear(); } } }
            if z.stimmen.iter().flatten().any(|e| e.koepfe.iter().any(|k| k.ton.trommel > 0)) && matches!(form, Form::Stufen(_) | Form::Spiegel) {
                return Err(format!("System {} ist ein Schlagzeug, seine Toene haben keine Stufen", s + 1));
            }
            // gespiegelt wird am ersten Ton
            let achse = z.stimmen.iter().flatten().find_map(|e| e.koepfe.first()).map_or(0, |k| k.ton.diatonisch());
            for e in z.stimmen.iter_mut() {
                let mut p = von;
                for x in e.iter_mut() {
                    let t = self.tonart_in(s, p);
                    p += x.dauer;
                    match form {
                        Form::Stufen(_) | Form::Spiegel => {
                            for k in x.koepfe.iter_mut().chain(x.vorschlaege.iter_mut().flat_map(|v| v.koepfe.iter_mut())) {
                                let d = k.ton.diatonisch();
                                let (d, um) = if let Form::Stufen(n) = form { (d + n, 1) } else { (2 * achse - d, -1) };
                                k.ton = auf_stufe(&k.ton, d, (t, t), um);
                                if !(0..=127).contains(&k.ton.midi()) { return Err(format!("ein Ton laege bei {} -- erwartet 0 bis 127", k.ton.midi())); }
                            }
                            for v in x.vorschlaege.iter_mut() { v.koepfe.sort_by_key(|k| k.ton.diatonisch()); }
                            x.koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen()));
                            x.saiten.clear();
                            if form == Form::Spiegel { x.finger.reverse(); }
                        }
                        Form::Doppelt => x.dauer *= 2,
                        Form::Halb => {
                            if x.geschrieben() % (2 * KUERZESTE) != 0 { return Err("kuerzer als Vierundsechzigstel geht es nicht".into()); }
                            x.dauer /= 2;
                        }
                        Form::Rueckwaerts => {}
                    }
                }
                if form == Form::Rueckwaerts { rueckwaerts(e); }
                if form == Form::Halb && !e.is_empty() { e.push(Element::neu(Vec::new(), (bis - von) / 2)); }
            }
            if z.stimmen.iter().all(|e| e.is_empty()) { continue; }
            debug_assert!(z.stimmen.len() <= MAX_STIMMEN);
            st.hineinsetzen(s, von, z)?;
        }
        Stueck::neu().lesen(&st.text()).map_err(|e| format!("so geht das Stueck nicht auf: {}", e))?;
        *self = st;
        Ok(match form { Form::Doppelt => 2 * (bis - von), Form::Halb => (bis - von) / 2, _ => bis - von })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::PPQ;

    fn nach(t: &str, von: i64, bis: i64, form: &str) -> String {
        let mut s = Stueck::neu();
        s.lesen(t).unwrap();
        s.umformen(0, s.systeme(), 0, von * PPQ, bis * PPQ, Form::lesen(form).unwrap()).unwrap_or_else(|e| panic!("{}: {}", t, e));
        s.text()
    }
    fn gleich(a: String, b: &str) {
        let mut s = Stueck::neu();
        s.lesen(b).unwrap();
        assert_eq!(a, s.text());
    }

    #[test]
    fn stufen_und_spiegel() {
        // in der Tonart; was von ihr abweicht, weicht auch dort ab
        gleich(nach("key=G c5/4 e f#  g | gb4/4 \"Am\" <c e>/2 r/4 | c5/1", 0, 8, "steps 1"), "key=G d5/4 f# g a | ab4/4 \"Am\" <d f#>/2 r/4 | c5/1");
        gleich(nach("key=F a4/4 bb c5 d", 0, 4, "steps -7"), "key=F a3/4 bb c4 d");
        gleich(nach("c5/4 d e f | g/1", 0, 4, "mirror"), "c5/4 b4 a g | g5/1");
        gleich(nach("c5/4 d# <e g>/2", 0, 4, "mirror"), "c5/4 bb4 <f a>/2");
        // ein Haltebogen darin bleibt, der hinein geht auf
        gleich(nach("c5/2~ c/4~ c/4~ | c/1", 2, 4, "steps 1"), "c5/2 d/4~ d/4 | c/1");
        // jedes System für sich
        gleich(nach("c5/1 | staff=2 c4/2 d", 0, 4, "mirror"), "c5/1 | staff=2 c4/2 b3");
        // zweimal gespiegelt ist wieder dasselbe
        let t = "key=Eb eb5/8 f gb a3 {3 bb4/8 c5 d } <eb g bb>/4~ <eb g bb>/4";
        let mut s = Stueck::neu();
        s.lesen(t).unwrap();
        let vorher = s.text();
        for _ in 0..2 { s.umformen(0, 1, 0, 0, 5 * PPQ, Form::Spiegel).unwrap(); }
        assert_eq!(s.text(), vorher);
    }

    #[test]
    fn rueckwaerts_mit_boegen() {
        gleich(nach("!p c5/4 d/2 e/4 | g/1", 0, 4, "backwards"), "!p e5/4 d/2 c/4 | g/1");
        gleich(nach("c5/4~ c/8 d( e) f/4.-gliss g", 0, 4, "backwards"), "f5/4. e/8( d) c~ c/4 g");
        gleich(nach("c5/4 d e-gliss f", 0, 4, "backwards"), "f5/4-gliss e d c");
        gleich(nach("{3 c5/8 d e } f/4 g/2", 0, 4, "backwards"), "g5/2 f/4 {3 e/8 d c }");
        gleich(nach("lyrics=\"Al-le mei-ne\" c5/4 d e f", 0, 4, "backwards"), "lyrics=\"Al-le mei-ne\" f5/4 e d c");
    }

    #[test]
    fn werte() {
        gleich(nach("c5/8 d e/4 f/2 | g/1", 0, 2, "double"), "c5/4 d e/2 | g/1");
        gleich(nach("c5/4 d e/2 | g/1", 0, 4, "halve"), "c5/8 d e/4 r/2 | g/1");
        gleich(nach("{3 c5/8 d e } f/4 g/2", 0, 2, "double"), "{3 c5/4 d e } f/2");
        let mut s = Stueck::neu();
        s.lesen("c5/64 d e f r/16 r/8 r/4 r/2").unwrap();
        assert!(s.umformen(0, 1, 0, 0, PPQ, Form::Halb).unwrap_err().contains("Vierundsechzigstel"));
    }

    #[test]
    fn eine_stimme_und_was_nicht_geht() {
        let mut s = Stueck::neu();
        s.lesen("c5/2 d | voice=2 e4/2 f | staff=2 clef=percussion bd/4 sn bd sn").unwrap();
        let alt = s.text();
        s.umformen(0, 1, 2, 0, 4 * PPQ, Form::Stufen(1)).unwrap();
        assert_eq!(s.text(), alt.replace("e4/2 f4", "f4/2 g4").replace("e4/2 f", "f4/2 g"));
        assert_ne!(s.text(), alt);
        let alt = s.text();
        assert!(s.umformen(0, 2, 0, 0, 4 * PPQ, Form::Spiegel).unwrap_err().contains("Schlagzeug"));
        assert!(s.umformen(0, 1, 1, 0, 4 * PPQ, Form::Stufen(35)).unwrap_err().contains("bei 1"));
        assert_eq!(s.text(), alt);
        for t in ["", "steps", "steps 40", "steps x", "up 2", "mirror 1"] { assert!(Form::lesen(t).unwrap_err().contains("erwartet"), "{}", t); }
    }
}
