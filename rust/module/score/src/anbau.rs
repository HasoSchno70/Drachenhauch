//! Was ein Editor an einer einzelnen Note ändert: Haltebogen, Schreibweise,
//! Silbe, und Legatobögen, die an ihr beginnen oder enden.

use crate::modell::{self, silben_lesen, Ergebnis, Kopf, Schluessel, Stueck, Ton, Zeigen, MAX_STIMMEN, STAMM};

/// Derselbe Ton anders geschrieben: fis als ges, e als fes. Ohne eine
/// Schreibweise mit höchstens einem Vorzeichen bleibt er.
fn umgeschrieben(t: Ton) -> Ton {
    if t.trommel > 0 { return t; }
    // mit höchstens einem Vorzeichen geht es nur zu einer Seite
    for s in [1, -1] {
        let d = t.diatonisch() + s;
        let (stufe, oktave) = (d.rem_euclid(7), d.div_euclid(7));
        let alter = t.midi() - (oktave + 1) * 12 - STAMM[stufe as usize];
        if alter.abs() <= 1 { return Ton { stufe, oktave, alter, zeigen: Zeigen::default(), ..t }; }
    }
    t
}

impl Stueck {
    /// Andere Töne für ein Element (keine: eine Pause); Dauer und Zeichen
    /// bleiben. Was an einer Pause nicht sein kann, geht: ihre Bögen, und
    /// ein Haltebogen zu ihr.
    pub fn toene_setzen(&mut self, v: usize, k: usize, koepfe: Vec<Kopf>) {
        if koepfe.is_empty() { self.boegen_weg(v, k); }
        let s = &mut self.stimmen[v];
        if k > 0 { for d in s[k - 1].koepfe.iter_mut() { d.bogen &= koepfe.iter().any(|n| n.ton.klang() == d.ton.klang()); } }
        let e = &mut s[k];
        e.koepfe = koepfe;
        e.unsichtbar = false;
        e.finger.truncate(e.koepfe.len());
        e.saiten.truncate(e.koepfe.len());
        e.artikel &= if e.koepfe.is_empty() { modell::FERMATE } else { !modell::WIE_DAVOR };
    }

    /// Die Töne eines Elements, wie sie dastehen: `c#5 e5`, leer: eine Pause.
    pub fn namen_lesen(&self, v: usize, k: usize) -> String {
        self.stimmen[v][k].koepfe.iter().map(|k| k.ton.text()).collect::<Vec<_>>().join(" ")
    }

    /// Dasselbe setzen: Töne wie im Notentext, mit der Schreibweise, die dasteht.
    pub fn namen_setzen(&mut self, v: usize, k: usize, text: &str) -> Ergebnis<()> {
        let mut z = Stueck::neu();
        let start = self.stimmen[v][..k].iter().map(|e| e.dauer).sum();
        if self.schluessel_an(v / MAX_STIMMEN, start) == Schluessel::Schlagzeug { z.schluessel[0] = Schluessel::Schlagzeug; }
        if !text.trim().is_empty() { z.lesen(&format!("<{}>/4", text))?; }
        let mut koepfe = z.stimmen.first().and_then(|s| s.first()).map(|e| e.koepfe.clone()).unwrap_or_default();
        if z.stimmen.iter().map(|s| s.len()).sum::<usize>() > 1 { return Err(format!("'{}' -- erwartet Toene wie \"c#5 e5\"", text)); }
        for k in koepfe.iter_mut() { k.bogen = false; }
        self.toene_setzen(v, k, koepfe);
        Ok(())
    }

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

    /// Vorschläge und Nachschläge eines Elements, wie im Notentext:
    /// `{grace/ d5/8 } {after f5/16 g5/16 }`, leer: keine.
    pub fn vorschlaege_lesen(&self, v: usize, k: usize) -> String {
        (modell::vorschlaege_text(&self.stimmen[v][k], false) + &modell::vorschlaege_text(&self.stimmen[v][k], true)).trim().to_string()
    }

    /// Dasselbe setzen; Dauer und Töne des Elements bleiben.
    pub fn vorschlaege_setzen(&mut self, v: usize, k: usize, text: &str) -> Ergebnis<()> {
        if self.stimmen[v][k].koepfe.is_empty() && !text.trim().is_empty() { return Err("ein Vorschlag gehoert zu einer Note, nicht zu einer Pause".into()); }
        let mut z = Stueck::neu();
        let start = self.stimmen[v][..k].iter().map(|e| e.dauer).sum();
        if self.schluessel_an(v / MAX_STIMMEN, start) == Schluessel::Schlagzeug { z.schluessel[0] = Schluessel::Schlagzeug; }
        let (vor, nach) = text.split_at(text.find("{after").unwrap_or(text.len()));
        let mut leer = z.clone();
        leer.lesen("c4/1")?;
        z.lesen(&format!("{} c4/1 {}", vor, nach))?;
        // Außer den Vorschlägen darf nichts dazugekommen sein.
        let neu = z.stimmen.first_mut().and_then(|s| s.first_mut()).map(|e| std::mem::take(&mut e.vorschlaege)).unwrap_or_default();
        if z.text() != leer.text() { return Err(format!("'{}' -- erwartet Vorschlaege wie {{grace/ d5/8}} oder {{after f5/16 g5/16}}", text)); }
        self.stimmen[v][k].vorschlaege = neu;
        Ok(())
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
    fn vorschlaege_an_der_note() {
        let mut s = stueck("c5/4 d r f |");
        s.vorschlaege_setzen(0, 1, "{grace/ e5/8}").unwrap();
        s.vorschlaege_setzen(0, 3, "{grace e5/16 d} {after g5/16 f#}").unwrap();
        assert_eq!(noten(&s), "c5/4 {grace/ e5/8 } d5/4 r/4 {grace e5/16 d5/16 } f5/4 {after g5/16 f#5/16 } |");
        assert_eq!([s.vorschlaege_lesen(0, 0), s.vorschlaege_lesen(0, 1), s.vorschlaege_lesen(0, 3)], ["", "{grace/ e5/8 }", "{grace e5/16 d5/16 } {after g5/16 f#5/16 }"]);
        // was man liest, kann man setzen
        for k in [0, 1, 3] { let t = s.vorschlaege_lesen(0, k); s.vorschlaege_setzen(0, k, &t).unwrap(); assert_eq!(s.vorschlaege_lesen(0, k), t); }
        let vorher = s.text();
        for (k, t) in [(2, "{grace e5/16}"), (0, "e5/16"), (0, "{grace e5/16} f5/4"), (0, "{grace"), (0, "voice=2 {grace e5/8}"), (0, "lyrics=\"a\" {grace e5/8}")] { assert!(s.vorschlaege_setzen(0, k, t).is_err(), "{}", t); }
        assert_eq!(s.text(), vorher);
        s.vorschlaege_setzen(0, 1, "").unwrap();
        s.vorschlaege_setzen(0, 2, "").unwrap();
        s.vorschlaege_setzen(0, 3, "").unwrap();
        assert_eq!(noten(&s), "c5/4 d5/4 r/4 f5/4 |");
        let mut s = stueck("clef=percussion bd/2 sn/2 |");
        s.vorschlaege_setzen(0, 1, "{grace/ sn/8}").unwrap();
        assert!(s.text().contains("{grace/ sn/8 } sn/2"), "{}", s.text());
    }

    #[test]
    fn beim_namen() {
        let mut s = stueck("key=Eb <c#5 e5>/4-. d( e f) |");
        assert_eq!([s.namen_lesen(0, 0), s.namen_lesen(0, 1)], ["c#5 e5", "d5"]);
        s.namen_setzen(0, 0, "f4 db5").unwrap();
        s.namen_setzen(0, 1, "fb5").unwrap();
        assert_eq!(noten(&s), "<f4 db5>/4-. fb5/4( e5/4 f5/4) |");
        // eine Pause trägt keinen Bogen, und keiner bleibt offen
        s.namen_setzen(0, 3, "").unwrap();
        assert_eq!(noten(&s), "<f4 db5>/4-. fb5/4 e5/4 r/4 |");
        for t in ["x", "c5 /8", "c5>/4 d5 <e"] { assert!(s.namen_setzen(0, 0, t).is_err(), "{}", t); }
        assert_eq!(s.namen_lesen(0, 0), "f4 db5");
        // der Haltebogen zu einem Ton, den es nicht mehr gibt
        let mut s = stueck("<c4 e>/4~ <c e> r/2 |");
        s.namen_setzen(0, 1, "c4 f").unwrap();
        assert_eq!(noten(&s), "<c4~ e4>/4 <c4 f4>/4 r/2 |");
        let mut s = stueck("clef=percussion <bd hh>/4 sn r/2 |");
        assert_eq!(s.namen_lesen(0, 1), "sn");
        s.namen_setzen(0, 1, "bd cr").unwrap();
        assert_eq!(s.namen_lesen(0, 1), "bd cr");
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
    fn alle_auf_einmal() {
        let s = stueck("c4/4 {3:2 d/8 e f } g/2 | voice=2 r/2 cross=2 a3/2 | cross=1 staff=2 c3/1 |");
        let alle = s.elemente();
        assert_eq!(alle.len(), s.anzahl());
        for (nr, e) in alle.iter().enumerate() {
            let (v, k, t) = s.element_nr(nr).unwrap();
            assert_eq!((e[0], e[1]), (t as f64 / modell::PPQ as f64, s.stimmen[v][k].dauer as f64 / modell::PPQ as f64), "{}", nr);
        }
        // (das a steht im unteren System, gehoert aber zur Stimme 2 des oberen)
        assert_eq!(alle[6], [2.0, 2.0, 2.0, 2.0], "{:?}", alle);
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
