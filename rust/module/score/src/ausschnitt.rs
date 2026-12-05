//! Einen Ausschnitt eines oder mehrerer Systeme als Notentext herausgeben und einen anderen
//! an seine Stelle setzen -- Kopieren und Einfügen für einen Editor.

use crate::modell::{zahl, Anweisung, Element, Ergebnis, Gabel, Grenze, Stueck, MAX_STIMMEN, PPQ};
use crate::takte::{innere_boegen, pausen};
use crate::taktart::{Taktbild, FREI};

/// Ein Notentext nach Systemen: die Nummer aus `staff=` (ab 0) und was dort
/// steht. Was vor dem ersten `staff=` kommt, ist für das erste.
fn nach_systemen(text: &str) -> Vec<(usize, String)> {
    let mut aus: Vec<(usize, String)> = vec![(0, String::new())];
    let (mut drin, mut vor) = (false, ' ');
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if !drin && vor.is_whitespace() {
            let wort = &rest[..rest.find(char::is_whitespace).unwrap_or(rest.len())];
            if let Some(n) = wort.strip_prefix("staff=").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n > 0) {
                // ein System, das noch einmal kommt, geht dort in Stimme 1 weiter
                match aus.iter().position(|a| a.0 == n - 1) {
                    Some(i) => { let mut a = aus.remove(i); if !a.1.trim().is_empty() { a.1.push_str("\nvoice=1 "); } aus.push(a); }
                    None => aus.push((n - 1, String::new())),
                }
                rest = &rest[wort.len()..];
                continue;
            }
        }
        if c == '"' && vor != '\\' { drin = !drin; }
        aus.last_mut().unwrap().1.push(c);
        vor = c;
        rest = &rest[c.len_utf8()..];
    }
    aus.retain(|a| !a.1.trim().is_empty());
    aus
}

impl Stueck {
    /// Was in `n` Systemen ab `s` von `von` bis `bis` steht: hinter dem ersten
    /// steht jedes mit `staff=`, gezählt ab dem ersten.
    pub fn ausschnitte(&self, s: usize, n: usize, von: i64, bis: i64) -> Ergebnis<String> {
        let mut aus = self.ausschnitt(s, von, bis)?;
        for k in 1..n { aus.push_str(&format!("\nstaff={}\n{}", k + 1, self.ausschnitt(s + k, von, bis)?)); }
        Ok(aus)
    }

    /// Notentext ab `pos` an die Stelle dessen setzen, was dort steht: das
    /// erste System nach `s`, die nächsten (`staff=2`) darunter. Liefert, wie
    /// lang er ist.
    pub fn einsetzen(&mut self, s: usize, pos: i64, text: &str) -> Ergebnis<i64> {
        let teile = nach_systemen(text);
        if let Some(t) = teile.iter().find(|t| s + t.0 >= self.systeme()) {
            return Err(format!("staff={} im Notentext -- ab System {} gibt es hier nur {}", t.0 + 1, s + 1, self.systeme() - s));
        }
        let mut st = self.clone();
        let mut lang = 0;
        for (k, t) in &teile { lang = lang.max(st.einsetzen_in(s + k, pos, t)?); }
        *self = st;
        Ok(lang)
    }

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
        let t = self.herausnehmen(s, von, bis)?.text();
        let zeilen: Vec<&str> = t.lines().skip(1).map(|z| z.trim_end().trim_end_matches('|').trim_end()).collect();
        Ok(zeilen.join("\n").trim().to_string())
    }

    /// Dasselbe als Stück für sich, in einem einzigen freien Takt.
    pub(crate) fn herausnehmen(&self, s: usize, von: i64, bis: i64) -> Ergebnis<Stueck> {
        let mut alt = self.clone();
        let mut neu = self.zettel(s, von);
        neu.gruppen = alt.gruppen;
        alt.stimmen.resize(alt.stimmen.len().max(s * MAX_STIMMEN + 1), Vec::new());
        for v in (s * MAX_STIMMEN..(s + 1) * MAX_STIMMEN).filter(|&v| v % MAX_STIMMEN == 0 || self.stimmen.get(v).is_some_and(|e| !e.is_empty())) {
            if v < self.stimmen.len() { alt.stimmen[v] = self.ausgeschrieben(v); }
            self.triolen_pruefen(v, [von, bis])?;
            // ein System, das früher endet, schweigt bis zum Schluss
            if v % MAX_STIMMEN == 0 {
                let da = alt.laenge_von(v);
                if da < bis.min(self.laenge()) { pausen(&mut alt.stimmen[v], da, bis.min(self.laenge()), &[], false); }
            }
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
        Ok(neu)
    }

    /// Dasselbe für ein System.
    fn einsetzen_in(&mut self, s: usize, pos: i64, text: &str) -> Ergebnis<i64> {
        let mut zettel = self.zettel(s, pos);
        let kopf = |z: &Stueck| z.text().lines().next().map(str::to_string);
        let davor = kopf(&zettel);
        zettel.lesen(text)?;
        let fremd = zettel.grenzen.iter().any(|(_, g)| Grenze { kurz: None, ..g.clone() } != Grenze::default());
        if fremd || kopf(&zettel) != davor || !zettel.angaben[5].is_empty() || zettel.systeme() > 1 || !zettel.schluessel_wechsel.is_empty() || zettel.anweisungen.values().any(|a| a.tempo.is_some()) {
            return Err("hier geht nur, was in einem System steht -- keine Wiederholungen, keine Wechsel von Takt, Tonart, Schluessel oder Tempo".into());
        }
        self.hineinsetzen(s, pos, zettel)
    }

    /// Ein Stück aus `herausnehmen` an die Stelle dessen setzen, was in seinen
    /// Stimmen dort steht.
    pub(crate) fn hineinsetzen(&mut self, s: usize, pos: i64, zettel: Stueck) -> Ergebnis<i64> {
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
            for t in [pos, bis] { st.stillen_takt_fuellen(v, t); }
            st.gruppen = st.stimmen.iter().flatten().filter_map(|e| e.tuole).map(|t| t.gruppe.max(t.ganze())).max().unwrap_or(0).max(st.gruppen);
        }
        // eine Gabel, die bis zum Schluss reicht, hört auch dort auf
        let offen = zettel.gabeln(0).last().is_some_and(|g| g.bis == lang && g.ziel.is_none());
        if offen && ende < st.laenge() && !st.staerken_von(s).contains_key(&ende) { st.anweisung(s, ende).gabel.get_or_insert(Gabel::Ende); }
        for ((_, p), a) in zettel.anweisungen { crate::takte::dazu(st.anweisung(s, pos + p), a); }
        *self = st;
        Ok(lang)
    }

    /// Schweigt die Stimme im Takt um `t` ganz, steht dort eine Taktpause und
    /// nicht, was der Schnitt von ihr übrig ließ.
    fn stillen_takt_fuellen(&mut self, v: usize, t: i64) {
        let takt = self.takt_an(t);
        if takt.start == t { return; }
        let (mut p, mut a, mut b) = (0, None, None);
        for (i, e) in self.stimmen[v].iter().enumerate() {
            if p == takt.start { a = Some(i); }
            if p >= takt.start && p < takt.ende() && *e != Element::neu(Vec::new(), e.dauer) { return; }
            p += e.dauer;
            if p == takt.ende() { b = Some(i + 1); }
        }
        let (Some(a), Some(b)) = (a, b) else { return };
        self.umbauen(v, |e| {
            let n = e.len();
            e.splice(a..b, [Element::neu(Vec::new(), takt.laenge)]);
            (0..n).map(|i| if i < a { Some(i) } else if i < b { None } else { Some(i + 1 + a - b) }).collect()
        });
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

    /// Ein Takt, in dem nach dem Einsetzen nichts klingt, ist eine Taktpause.
    #[test]
    fn leere_takte_bleiben_ganz() {
        assert_eq!(ein("c4/1 | r/1 | d/1( | e)", 0.0, "r/1 r/16"), "r/1 | r/1 | d4/1( | e4/1) |");
        assert_eq!(ein("c4/1 | r/1 | d/1", 4.0, "r/4 r/8"), "c4/1 | r/1 | d4/1 |");
        assert_eq!(ein("r/1 | r/1 | d/1", 0.0, "r/1 c/16"), "r/1 | c4/16 r/2.. r/16 | d4/1 |");
    }

    #[test]
    fn mehrere_systeme() {
        let t = "key=G d5/4 e f# g | a/1 |\nstaff=2 clef=bass\nvoice=1\ng2/2 d3/2 |\nvoice=2\ns/2 b2/2 |\nstaff=3\nc4/1 | d |";
        let s = stueck(t);
        let a = s.ausschnitte(0, 2, 2 * PPQ, 4 * PPQ).unwrap();
        assert_eq!(a, "f#5/4 g5/4\nstaff=2\nvoice=1\nd3/2\nvoice=2\nb2/2");
        // an dieselbe Stelle: nichts ändert sich; einen Takt weiter in beide
        let mut z = s.clone();
        assert_eq!(z.einsetzen(0, 2 * PPQ, &a), Ok(2 * PPQ));
        assert_eq!(z.text(), s.text());
        z.einsetzen(0, 4 * PPQ, &a).unwrap();
        assert_eq!(z.ausschnitte(0, 2, 4 * PPQ, 6 * PPQ).unwrap(), a);
        assert_eq!(z.ausschnitt(2, 0, 8 * PPQ), s.ausschnitt(2, 0, 8 * PPQ));
        // ein System tiefer, und was nicht mehr passt, ändert nichts
        z.einsetzen(1, 0, &a).unwrap();
        assert!(z.ausschnitt(1, 0, 2 * PPQ).unwrap().contains("f#5/4 g5/4"));
        let vorher = z.text();
        assert!(z.einsetzen(2, 0, &a).unwrap_err().contains("ab System 3 gibt es hier nur 1"));
        assert!(z.einsetzen(0, 0, "c4/4 staff=2 xyz").is_err() && z.text() == vorher);
        // ein System, das früher endet, kommt als Pause mit
        assert_eq!(s.ausschnitt(1, 4 * PPQ, 8 * PPQ).unwrap(), "r/1");
        // ein Text mit staff= darin ist keiner
        assert_eq!(nach_systemen("\"a staff=2 b\"c4 staff=2 d staff=1 e"), [(1, " d ".to_string()), (0, "\"a staff=2 b\"c4 \nvoice=1  e".to_string())]);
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
        for (t, f) in [("c4/4 | key=G d", "keine Wiederholungen"), ("|: c4/4", "keine Wiederholungen"), ("tempo=90 c4", "Tempo"), ("c4/4 staff=2 d", "staff=2 im Notentext -- ab System 1 gibt es hier nur 1"), ("xyz", "xyz")] {
            let mut z = s.clone();
            let e = z.einsetzen(0, 0, t).expect_err(t);
            assert!(e.contains(f), "{}: {}", t, e);
            assert_eq!(z.text(), s.text());
        }
    }
}
