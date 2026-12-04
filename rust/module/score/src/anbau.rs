//! Was ein Editor an einer einzelnen Note ändert: Haltebogen, Schreibweise,
//! Silbe, und Legatobögen, die an ihr beginnen oder enden.

use crate::modell::{silben_lesen, Ergebnis, Stueck, Ton, Zeigen, STAMM};

/// Derselbe Ton anders geschrieben: fis als ges, e als fes. Ohne eine
/// Schreibweise mit höchstens einem Vorzeichen bleibt er.
fn umgeschrieben(t: Ton) -> Ton {
    if t.trommel > 0 { return t; }
    // erst die Seite, zu der das Vorzeichen zeigt: ein Kreuz nach oben
    let seiten = if t.alter < 0 { [-1, 1] } else { [1, -1] };
    for s in seiten {
        let d = t.diatonisch() + s;
        let (stufe, oktave) = (d.rem_euclid(7), d.div_euclid(7));
        let alter = t.midi() - (oktave + 1) * 12 - STAMM[stufe as usize];
        if alter.abs() <= 1 { return Ton { stufe, oktave, alter, zeigen: Zeigen::default(), ..t }; }
    }
    t
}

impl Stueck {
    /// Einen Haltebogen von Element `k` zur nächsten Note, oder keinen.
    pub fn halten(&mut self, v: usize, k: usize, an: bool) -> Ergebnis<()> {
        let s = &mut self.stimmen[v];
        let danach: Vec<i32> = s.get(k + 1).map(|e| e.koepfe.iter().map(|k| k.ton.klang()).collect()).unwrap_or_default();
        if an && !s[k].koepfe.iter().any(|k| danach.contains(&k.ton.klang())) {
            return Err("die naechste Note hat keinen gleichen Ton -- ein Haltebogen geht nur dorthin".into());
        }
        for k in s[k].koepfe.iter_mut() { k.bogen = an && danach.contains(&k.ton.klang()); }
        Ok(())
    }

    /// Die Töne eines Elements anders schreiben, samt dem, was daran gehalten
    /// hängt.
    pub fn anders_schreiben(&mut self, v: usize, k: usize) {
        let s = &mut self.stimmen[v];
        let (mut a, mut b) = (k, k);
        while a > 0 && s[a].fortsetzung_von(Some(&s[a - 1])) { a -= 1; }
        while b + 1 < s.len() && s[b + 1].fortsetzung_von(Some(&s[b])) { b += 1; }
        for e in &mut s[a..=b] {
            for k in e.koepfe.iter_mut() { k.ton = umgeschrieben(k.ton); }
            e.koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen()));
        }
    }

    /// Die Legatobögen wegnehmen, die an Element `k` beginnen oder enden.
    /// Liefert, ob es welche gab.
    pub fn boegen_weg(&mut self, v: usize, k: usize) -> bool {
        let alle = self.boegen(v);
        let bleiben: Vec<(usize, usize)> = alle.iter().copied().filter(|b| b.0 != k && b.1 != k).collect();
        self.boegen_setzen(v, &bleiben);
        bleiben.len() < alle.len()
    }

    /// Die Silbe eines Elements in einer Strophe (ab 0), wie im Liedtext:
    /// `Al-` geht weiter, `_` hält die Silbe davor, leer nimmt sie weg.
    pub fn silbe_setzen(&mut self, v: usize, k: usize, strophe: u8, text: &str) -> Ergebnis<()> {
        let mut neu = silben_lesen(text);
        if neu.len() > 1 { return Err(format!("'{}' -- erwartet eine Silbe, etwa \"Al-\" oder \"_\"", text)); }
        let e = &mut self.stimmen[v][k];
        if e.koepfe.is_empty() && !neu.is_empty() { return Err("an einer Pause steht kein Liedtext".into()); }
        e.silben.retain(|s| s.0 != strophe);
        if let Some(s) = neu.pop() { e.silben.push((strophe, s)); }
        e.silben.sort_by_key(|s| s.0);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    fn noten(s: &Stueck) -> String { s.text().split_once('\n').unwrap().1.trim().to_string() }

    #[test]
    fn haltebogen() {
        let mut s = stueck("<c4 e>/4 <c e> d e |");
        s.halten(0, 0, true).unwrap();
        assert_eq!(noten(&s), "<c4 e4>/4~ <c4 e4>/4 d4/4 e4/4 |");
        s.halten(0, 0, false).unwrap();
        assert_eq!(noten(&s), "<c4 e4>/4 <c4 e4>/4 d4/4 e4/4 |");
        // nur die Töne, die weitergehen
        let mut s = stueck("<c4 e>/4 <c f> d e |");
        s.halten(0, 0, true).unwrap();
        assert_eq!(noten(&s), "<c4~ e4>/4 <c4 f4>/4 d4/4 e4/4 |");
        assert!(s.halten(0, 1, true).is_err() && s.halten(0, 3, true).is_err());
        assert!(s.halten(0, 3, false).is_ok());
    }

    #[test]
    fn anders_geschrieben() {
        let um = |t: &str, k: usize| { let mut s = stueck(t); s.anders_schreiben(0, k); noten(&s) };
        assert_eq!(um("f#4/4", 0), "gb4/4");
        assert_eq!(um("gb4/4", 0), "f#4/4");
        assert_eq!(um("e4/4", 0), "fb4/4");
        assert_eq!(um("b4/4", 0), "cb5/4");
        assert_eq!(um("c4/4", 0), "b#3/4");
        assert_eq!(um("d4/4", 0), "d4/4");
        // was gehalten ist, geht mit; im Akkord bleibt die Ordnung
        assert_eq!(um("f#4/4~ f# f#", 1), "gb4/4~ gb4/4 f#4/4");
        assert_eq!(um("<f#4 g>/4", 0), "<gb4 g4>/4");
        for t in ["f#4/4", "bb3/4", "c#+4/4"] { let mut s = stueck(t); s.anders_schreiben(0, 0); s.anders_schreiben(0, 0); assert_eq!(s.text(), stueck(t).text()); }
    }

    #[test]
    fn boegen_wegnehmen() {
        let mut s = stueck("c4/4(( d) e f) |");
        assert!(s.boegen_weg(0, 1));
        assert_eq!(noten(&s), "c4/4( d4/4 e4/4 f4/4) |");
        assert!(!s.boegen_weg(0, 1));
        assert!(s.boegen_weg(0, 0));
        assert_eq!(noten(&s), "c4/4 d4/4 e4/4 f4/4 |");
        // ein offener Bogen geht weiter, ein weggenommener lässt nichts offen
        let mut s = stueck("c4/4( d e( f |");
        assert!(s.boegen_weg(0, 2));
        s.lesen("g/4)").unwrap();
        assert!(s.lesen("a/4)").is_err());
    }

    #[test]
    fn eine_silbe() {
        let mut s = stueck("lyrics=\"Al-le mei\" c4/4 d e r |");
        s.silbe_setzen(0, 1, 0, "so-").unwrap();
        s.silbe_setzen(0, 0, 1, "Zwei").unwrap();
        s.silbe_setzen(0, 2, 0, "").unwrap();
        let t = s.text();
        assert!(t.contains("lyrics=\"Al-so-\"") && t.contains("lyrics2=\"Zwei\""), "{}", t);
        assert!(s.silbe_setzen(0, 0, 0, "Al-le").unwrap_err().contains("eine Silbe"));
        assert!(s.silbe_setzen(0, 3, 0, "la").is_err() && s.silbe_setzen(0, 3, 0, "").is_ok());
    }
}
