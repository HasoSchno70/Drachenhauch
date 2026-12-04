//! Einen Ausschnitt eines Systems als Notentext herausgeben und einen anderen
//! an seine Stelle setzen -- Kopieren und Einfügen für einen Editor.

use crate::modell::{zahl, Anweisung, Element, Ergebnis, Gabel, Grenze, Stueck, MAX_STIMMEN, PPQ};
use crate::takte::{innere_boegen, pausen};
use crate::taktart::{Taktbild, FREI};

impl Stueck {
    /// Ein leeres Stück in einem freien Takt, im Schlüssel dieser Stelle.
    fn zettel(&self, s: usize, pos: i64) -> Stueck {
        let mut st = Stueck::neu();
        ((st.zaehler, st.nenner), st.taktbild) = (FREI, Some(Taktbild::Frei));
        (st.tonart, st.schluessel[0]) = (self.tonart_in(s, pos), self.schluessel_an(s, pos));
        st
    }

    /// Ob `t` mitten in einer Triole der Stimme liegt.
    fn in_triole(&self, v: usize, t: i64) -> bool {
        let Some(e) = self.stimmen.get(v) else { return false };
        let mut p = 0;
        for (i, x) in e.iter().enumerate() {
            if p < t && t < p + x.dauer { return x.tuole.is_some(); }
            if p == t { return i > 0 && x.tuole.is_some() && x.tuole.map(|t| t.ganze()) == e[i - 1].tuole.map(|t| t.ganze()); }
            p += x.dauer;
        }
        false
    }

    fn triolen_pruefen(&self, v: usize, stellen: [i64; 2]) -> Ergebnis<()> {
        match stellen.into_iter().find(|&t| self.in_triole(v, t)) {
            Some(t) => Err(format!("Schlag {} liegt mitten in einer Triole", zahl(t as f64 / PPQ as f64))),
            None => Ok(()),
        }
    }

    /// Was im System `s` von `von` bis `bis` steht, als Notentext ohne Kopf.
    pub fn ausschnitt(&self, s: usize, von: i64, bis: i64) -> Ergebnis<String> {
        let mut alt = self.clone();
        let mut neu = self.zettel(s, von);
        neu.gruppen = alt.gruppen;
        for v in self.stimmen_von(s).filter(|&v| self.stimmen.get(v).is_some_and(|e| !e.is_empty())) {
            alt.stimmen[v] = self.ausgeschrieben(v);
            self.triolen_pruefen(v, [von, bis])?;
            for t in [von, bis] { alt.schneiden(v, t); }
            let mut p = 0;
            let mut e: Vec<Element> = alt.stimmen[v].iter().filter(|e| { p += e.dauer; p > von && p <= bis }).cloned().collect();
            innere_boegen(&mut e);
            for e in e.iter_mut() { e.kreuz = None; }
            if let Some(l) = e.last_mut() { for k in l.koepfe.iter_mut() { k.bogen = false; } }
            if e.iter().all(|e| e.koepfe.is_empty()) && v % MAX_STIMMEN != 0 { continue; }
            neu.stimmen.resize(neu.stimmen.len().max(v % MAX_STIMMEN + 1), Vec::new());
            neu.stimmen[v % MAX_STIMMEN] = e;
        }
        for (&(_, p), a) in self.anweisungen.range((s, von)..(s, bis)) {
            let a = Anweisung { tempo: None, gabel: None, oktave: None, pedal: None, ..a.clone() };
            if a != Anweisung::default() { neu.anweisungen.insert((0, p - von), a); }
        }
        // die Gabeln, die ganz darin liegen
        for g in self.gabeln(s).iter().filter(|g| g.von >= von && g.bis <= bis) {
            if let Some(a) = self.anweisungen.get(&(s, g.von)).and_then(|a| a.gabel) { neu.anweisung(0, g.von - von).gabel = Some(a); }
            if g.bis < bis && self.anweisungen.get(&(s, g.bis)).is_some_and(|a| a.gabel == Some(Gabel::Ende)) { neu.anweisung(0, g.bis - von).gabel = Some(Gabel::Ende); }
        }
        let t = neu.text();
        let zeilen: Vec<&str> = t.lines().skip(1).map(|z| z.trim_end().trim_end_matches('|').trim_end()).collect();
        Ok(zeilen.join("\n").trim().to_string())
    }

    /// Notentext ab `pos` ins System `s` setzen, an die Stelle dessen, was dort
    /// steht. Liefert, wie lang er ist.
    pub fn einsetzen(&mut self, s: usize, pos: i64, text: &str) -> Ergebnis<i64> {
        let mut zettel = self.zettel(s, pos);
        let kopf = |z: &Stueck| z.text().lines().next().map(str::to_string);
        let davor = kopf(&zettel);
        zettel.lesen(text)?;
        let fremd = zettel.grenzen.iter().any(|(_, g)| Grenze { kurz: None, ..g.clone() } != Grenze::default());
        if fremd || kopf(&zettel) != davor || !zettel.angaben[5].is_empty() || zettel.systeme() > 1 || !zettel.schluessel_wechsel.is_empty() || zettel.anweisungen.values().any(|a| a.tempo.is_some()) {
            return Err("hier geht nur, was in einem System steht -- keine Wiederholungen, keine Wechsel von Takt, Tonart, Schluessel oder Tempo".into());
        }
        let lang = zettel.laenge();
        let ende = pos + lang;
        let mut st = self.clone();
        let striche: Vec<i64> = st.takte_bis(st.laenge().max(ende)).iter().map(|t| t.start).collect();
        for (w, neu) in zettel.stimmen.iter().enumerate().filter(|w| !w.1.is_empty()) {
            let v = s * MAX_STIMMEN + w;
            if st.stimmen.len() <= v { st.stimmen.resize(v + 1, Vec::new()); }
            let da = st.laenge_von(v);
            if da < pos { pausen(&mut st.stimmen[v], da, pos, &striche, w > 0); }
            let bis = pos + neu.iter().map(|e| e.dauer).sum::<i64>();
            st.sim_aufloesen(v, pos, bis);
            st.triolen_pruefen(v, [pos, bis])?;
            st.schneiden(v, pos);
            st.schneiden(v, bis);
            let gruppen = st.gruppen + 1;
            let mut neu = neu.clone();
            for t in neu.iter_mut().filter_map(|e| e.tuole.as_mut()) { t.umnummern(|g| g + gruppen); }
            let boegen: Vec<(u8, u8)> = neu.iter().map(|e| (e.legato_auf, e.legato_zu)).collect();
            let mut p = 0;
            let a = st.stimmen[v].iter().take_while(|e| { p += e.dauer; p <= pos }).count();
            p = 0;
            let b = st.stimmen[v].iter().take_while(|e| { p += e.dauer; p <= bis }).count();
            let mehr = neu.len();
            st.umbauen(v, |e| {
                let n = e.len();
                if a > 0 { for k in e[a - 1].koepfe.iter_mut() { k.bogen = false; } }
                e.splice(a..b, neu);
                (0..n).map(|i| if i < a { Some(i) } else if i < b { None } else { Some(i + mehr - (b - a)) }).collect()
            });
            for (e, (auf, zu)) in st.stimmen[v][a..].iter_mut().zip(boegen) { e.legato_auf += auf; e.legato_zu += zu; }
            st.gruppen = st.stimmen.iter().flatten().filter_map(|e| e.tuole).map(|t| t.gruppe.max(t.ganze())).max().unwrap_or(0).max(st.gruppen);
        }
        // eine Gabel, die bis zum Schluss reicht, hört auch dort auf
        let offen = zettel.gabeln(0).last().is_some_and(|g| g.bis == lang && g.ziel.is_none());
        if offen && ende < st.laenge() && !st.staerken_von(s).contains_key(&ende) { st.anweisung(s, ende).gabel.get_or_insert(Gabel::Ende); }
        for ((_, p), a) in zettel.anweisungen { crate::takte::dazu(st.anweisung(s, pos + p), a); }
        *self = st;
        Ok(lang)
    }

    /// Takte `sim`, die der Bereich trifft oder die auf so einen folgen,
    /// ausschreiben -- sonst änderten sie sich mit.
    fn sim_aufloesen(&mut self, v: usize, von: i64, bis: i64) {
        let (mut p, mut betroffen) = (0, false);
        let mut stellen = Vec::new();
        for e in &self.stimmen[v] {
            let hier = p < bis && p + e.dauer > von;
            if self.wie_davor(p, e) {
                betroffen |= hier;
                if betroffen { stellen.push(p); }
            } else {
                betroffen = hier || betroffen && self.takt_an(p).start != p;
            }
            p += e.dauer;
        }
        for t in stellen.into_iter().rev() { self.sim_ausschreiben(v, t); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    fn aus(s: &Stueck, von: f64, lang: f64) -> Ergebnis<String> { s.ausschnitt(0, (von * PPQ as f64) as i64, ((von + lang) * PPQ as f64) as i64) }
    /// Text ab einem Schlag einsetzen; der Notentext danach, ohne Kopf.
    fn ein(t: &str, pos: f64, neu: &str) -> String {
        let mut s = stueck(t);
        s.einsetzen(0, (pos * PPQ as f64) as i64, neu).unwrap_or_else(|e| panic!("{}", e));
        assert_eq!(stueck(&s.text()).text(), s.text());
        s.text().split_once('\n').unwrap().1.trim().to_string()
    }

    #[test]
    fn ausschneiden() {
        let s = stueck("key=G !p c4/4( d) f#-. {3 g/8 a b } | \"Am\"c5/1 | staff=2 clef=bass c3/1 | d |");
        assert_eq!(aus(&s, 0.0, 2.0).unwrap(), "!p c4/4( d4/4)");
        assert_eq!(aus(&s, 2.0, 2.0).unwrap(), "f#4/4-. {3:2 g4/8 a4/8 b4/8 }");
        // was hineinragt, wird geschnitten; ein Bogen aus dem Ausschnitt fällt weg
        assert_eq!(aus(&s, 1.0, 1.0).unwrap(), "d4/4");
        assert_eq!(aus(&s, 4.0, 3.0).unwrap(), "\"Am\" c5/2.");
        assert_eq!(aus(&s, 5.0, 1.0).unwrap(), "c5/4");
        assert!(aus(&s, 3.5, 1.0).unwrap_err().contains("mitten in einer Triole"));
        assert_eq!(s.ausschnitt(1, 0, 2 * PPQ).unwrap(), "c3/2");
        // mehrere Stimmen
        let z = stueck("c5/4 d e f | voice=2 c4/2 d |");
        assert_eq!(aus(&z, 2.0, 2.0).unwrap(), "voice=1\ne5/4 f5/4\nvoice=2\nd4/2");
    }

    #[test]
    fn einsetzen_an_die_stelle() {
        assert_eq!(ein("c4/4 d e f | g/1 |", 1.0, "a4/8 b c5/4"), "c4/4 a4/8 b4/8 c5/4 f4/4 | g4/1 |");
        // was darunter lag, behält den Rest; ein Haltebogen dorthin entfällt
        assert_eq!(ein("c4/1 | d |", 1.0, "g4/4"), "c4/4 g4/4 c4/2 | d4/1 |");
        assert_eq!(ein("c4/2~ c | d/1 |", 2.0, "c4/2"), "c4/2 c4/2 | d4/1 |");
        // über den Schluss hinaus, über den Taktstrich, in eine andere Stimme
        assert_eq!(ein("c4/4 d e f |", 3.0, "g4/2"), "c4/4 d4/4 e4/4 g4/2");
        assert_eq!(ein("c4/4 d e f |", 2.0, "voice=2 g3/2"), "voice=1\nc4/4 d4/4 e4/4 f4/4 |\nvoice=2\ns/2 g3/2 |");
        // Triolen, Bögen und Akkordsymbole ziehen mit
        assert_eq!(ein("{3 c4/8 d e } f/4 g/2 |", 2.0, "{3 c5/8( d e) } \"G\"f/4"), "{3:2 c4/8 d4/8 e4/8 } f4/4 {3:2 c5/8( d5/8 e5/8) } \"G\" f5/4 |");
        assert_eq!(ein("{3 c4/8 d e } f/4 g/2 |", 1.0, "{3 c5/8 d e }"), "{3:2 c4/8 d4/8 e4/8 } {3:2 c5/8 d5/8 e5/8 } g4/2 |");
        // ein Bogen darüber hinweg bleibt, `sim` danach wird ausgeschrieben
        assert_eq!(ein("c4/4( d e f) |", 1.0, "a4/4"), "c4/4( a4/4 e4/4 f4/4) |");
        assert_eq!(ein("c4/1 | sim | sim |", 0.0, "d4/1"), "d4/1 | c4/1 | c4/1 |");
        // eine Gabel endet mit dem Ausschnitt
        assert_eq!(ein("c4/4 d e f |", 0.0, "!cresc g4/4 a"), "!cresc g4/4 a4/4 !end e4/4 f4/4 |");
    }

    #[test]
    fn hin_und_zurueck() {
        let t = "key=Eb !mf eb4/8-.( f g ab) {3 bb/4 c5 d } | eb5/2.-tr r/4 |\nvoice=2\nr/2 eb3/2 | bb3/1 |";
        let s = stueck(t);
        for (von, lang) in [(0.0, 8.0), (0.0, 2.0), (2.0, 2.0), (4.0, 4.0)] {
            let mut z = s.clone();
            z.einsetzen(0, (von * PPQ as f64) as i64, &aus(&s, von, lang).unwrap()).unwrap();
            assert_eq!(z.text(), s.text(), "{} {}", von, lang);
        }
        for (t, f) in [("c4/4 | key=G d", "keine Wiederholungen"), ("|: c4/4", "keine Wiederholungen"), ("tempo=90 c4", "Tempo"), ("c4/4 staff=2 d", "einem System"), ("xyz", "xyz")] {
            let mut z = s.clone();
            let e = z.einsetzen(0, 0, t).expect_err(t);
            assert!(e.contains(f), "{}: {}", t, e);
            assert_eq!(z.text(), s.text());
        }
    }
}
