//! Was an einer Stelle des Stücks steht -- Tonart, Wiederholung, Stärke,
//! Akkordsymbol, Text --, als Notentext gefragt und gesetzt. Gelesen wird es
//! vom selben Leser wie das Stück: er bekommt ein leeres Stück bis dorthin.

use crate::modell::{staerke_name, tonart_name, viertel, Element, Ergebnis, Stueck, MAX_STIMMEN};
use crate::takte::pausen;

impl Stueck {
    /// Die Angaben im System `s` bei `pos`: die der Taktgrenze (für alle
    /// Systeme) und die des Systems.
    pub fn angaben_an(&self, s: usize, pos: i64) -> String {
        let mut t = String::new();
        if pos == 0 {
            t.push_str(&format!(" time={} key={} clef={} tempo={}", crate::taktart::text((self.zaehler, self.nenner), &self.taktbild),
                tonart_name(self.tonart), self.schluessel[s].name(), self.tempo.text()));
        }
        if let Some(g) = self.grenzen.get(&pos) {
            let mut grenze = self.grenze_text(pos, true);
            // (ein einfacher Taktstrich steht überall)
            if pos > 0 && !g.zu && !g.auf && g.strich == Default::default() { grenze = grenze.replacen(" |", "", 1); }
            t.push_str(&grenze);
        }
        if let Some(k) = self.schluessel_wechsel.get(&(s, pos)) { t.push_str(&format!(" clef={}", k.name())); }
        if let Some(a) = self.anweisungen.get(&(s, pos)) { t.push_str(&a.text("")); }
        if let Some((_, _, st)) = self.beginnende(s, pos).into_iter().find_map(|(v, k)| Some((v, k, self.stimmen[v][k].staerke?))) {
            t.push_str(&format!(" !{}", staerke_name(st)));
        }
        t.trim_start().to_string()
    }

    /// Die Elemente eines Systems, die bei `pos` beginnen: (Stimme, Nummer).
    pub(crate) fn beginnende(&self, s: usize, pos: i64) -> Vec<(usize, usize)> {
        self.stimmen_von(s).filter_map(|v| {
            let mut p = 0;
            let k = self.stimmen.get(v)?.iter().position(|e| { let da = p == pos; p += e.dauer; da })?;
            Some((v, k))
        }).collect()
    }

    /// Die Angaben dort durch die in `text` ersetzen. Ganz vorn bleiben Takt,
    /// Tonart, Schlüssel und Tempo, wenn `text` sie nicht nennt.
    pub fn angaben_setzen(&mut self, s: usize, pos: i64, text: &str) -> Ergebnis<()> {
        let mut n = self.clone();
        n.grenzen.remove(&pos);
        n.schluessel_wechsel.remove(&(s, pos));
        n.anweisungen.remove(&(s, pos));
        let beginnt = n.beginnende(s, pos);
        for &(v, k) in &beginnt { n.stimmen[v][k].staerke = None; }
        let vorher = n.grenzen.clone();
        let stimmen = std::mem::take(&mut n.stimmen);
        let wartet = n.staerke.take();
        n.stimme = s * MAX_STIMMEN;
        n.stimmen = vec![vec![]; stimmen.len()];
        if pos > 0 { n.unsichtbar_hinzu(pos); }
        let leer = n.stimmen.clone();
        n.lesen(text)?;
        if n.stimmen != leer || n.stimme != s * MAX_STIMMEN || n.lied != self.lied {
            return Err(format!("'{}' -- erwartet nur Angaben wie key=G, |:, !f oder \"Am\", keine Noten und kein Liedtext", text));
        }
        let staerke = std::mem::replace(&mut n.staerke, wartet);
        (n.stimmen, n.stimme) = (stimmen, self.stimme);
        if staerke.is_some() {
            let &(v, k) = beginnt.first().ok_or_else(|| format!("an Schlag {} beginnt im System {} keine Note, die eine Staerke haben koennte", viertel(pos), s + 1))?;
            n.stimmen[v][k].staerke = staerke;
        }
        // Eine andere Taktart schiebt die Takte danach; was an ihren Grenzen
        // steht, muss weiter an einer stehen.
        let laenge = n.laenge();
        if n.grenzen != vorher {
            // (nach einem Auftakt nähme der Leser es als kürzeren Takt am Schluss)
            if pos < laenge && self.takt_an(pos).start != pos {
                return Err(format!("Schlag {} ist mitten im Takt -- dort steht nur, was zu einer Note gehoert", viertel(pos)));
            }
            if let Some(&p) = n.grenzen.keys().find(|&&p| p < laenge && n.takt_an(p).start != p) {
                return Err(format!("damit laege Schlag {} mitten im Takt, dort steht aber etwas am Taktstrich", viertel(p)));
            }
        }
        let anfaenge = |s: &Stueck| s.takte_bis(laenge).iter().map(|t| t.start).collect::<Vec<_>>();
        if anfaenge(&n) != anfaenge(self) { n.pausen_ordnen(pos); }
        Stueck::neu().lesen(&n.text()).map_err(|e| format!("so geht das Stueck nicht auf: {}", e))?;
        *self = n;
        Ok(())
    }

    /// Die Pausen ab `ab` auf die Takte verteilen, nachdem die sich verschoben
    /// haben: wo ein ganzer Takt schweigt, steht eine Taktpause, und der letzte
    /// Takt wird voll (nach einem Auftakt ist er kürzer), samt dem, was am
    /// Schluss steht.
    fn pausen_ordnen(&mut self, ab: i64) {
        let laenge = self.laenge();
        let takte = self.takte_bis(laenge);
        let striche: Vec<i64> = takte.iter().map(|t| t.start).collect();
        let schluss = laenge.max(takte[takte.len() - 1].ende() - self.auftakt());
        if schluss > laenge { if let Some(g) = self.grenzen.remove(&laenge) { self.grenzen.insert(schluss, g); } }
        for v in 0..self.stimmen.len() {
            let (mut neu, mut p, mut seit) = (Vec::new(), 0, None);
            for e in std::mem::take(&mut self.stimmen[v]) {
                let schlicht = e == Element::neu(Vec::new(), e.dauer);
                if p >= ab && schlicht { seit.get_or_insert(p); } else {
                    if let Some(a) = seit.take() { pausen(&mut neu, a, p, &striche, false); }
                    neu.push(e.clone());
                }
                p += e.dauer;
            }
            let bis = if p == laenge { schluss } else { p };
            if seit.is_some() || bis > p { pausen(&mut neu, seit.unwrap_or(p), bis, &striche, false); }
            self.stimmen[v] = neu;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::PPQ;

    fn stueck(t: &str) -> Stueck {
        let mut s = Stueck::neu();
        s.lesen(t).unwrap();
        s
    }

    const LIED: &str = "c4/4 d e f | g/1 | a/1 | staff=2 clef=bass c3/1 | c | c |";

    /// Setzen ist dasselbe wie gleich so schreiben.
    #[test]
    fn setzen_wie_geschrieben() {
        for (s, schlag, angaben, text) in [
            (0, 0, "|: !f \"Am\" above=\"Moderato\"", "|: !f \"Am\" above=\"Moderato\" c4/4 d e f | g/1 | a/1 | staff=2 clef=bass c3/1 | c | c |"),
            (0, 0, "time=2/2 key=G tempo=2=60 clef=alto", "time=2/2 key=G tempo=2=60 clef=alto c4/4 d e f | g/1 | a/1 | staff=2 clef=bass c3/1 | c | c |"),
            (0, 4, "key=D mark=\"B\" tempo=4.=60 !p !cresc", "c4/4 d e f | key=D mark=\"B\" tempo=4.=60 !p !cresc g/1 | a/1 | staff=2 clef=bass c3/1 | c | c |"),
            (0, 4, ":| x3 segno", "c4/4 d e f :| x3 segno g/1 | a/1 | staff=2 clef=bass c3/1 | c | c |"),
            (0, 2, "\"G7\" ped below=\"dolce\" !mf clef=treble8va", "c4/4 d \"G7\" ped below=\"dolce\" !mf clef=treble8va e f | g/1 | a/1 | staff=2 clef=bass c3/1 | c | c |"),
            (0, 5, "\"G7\"", "c4/4 d e f | \"G7\"@1 g/1 | a/1 | staff=2 clef=bass c3/1 | c | c |"),
            (1, 4, "clef=treble !ff break", "c4/4 d e f | break g/1 | a/1 | staff=2 clef=bass c3/1 | clef=treble !ff c | c |"),
            (0, 12, "fine", "c4/4 d e f | g/1 | a/1 | fine staff=2 clef=bass c3/1 | c | c |"),
            (0, 8, "time=2/4", "c4/4 d e f | g/1 | time=2/4 a/1 | staff=2 clef=bass c3/1 | c | c |"),
        ] {
            let mut a = stueck(LIED);
            a.angaben_setzen(s, schlag * PPQ, angaben).unwrap_or_else(|e| panic!("{}: {}", angaben, e));
            // (eine Note über den Taktstrich bleibt dabei ein Element)
            assert_eq!(stueck(&a.text()).text(), stueck(text).text(), "{}", angaben);
            assert!(a.staerke.is_none()); // (die nächste angehängte Note erbt nichts)
            // Gefragt kommt es zurück, und so gesetzt ändert es nichts.
            let t = a.angaben_an(s, schlag * PPQ);
            for w in angaben.split(' ').filter(|w| !w.contains('=')) { assert!(t.contains(w), "{} in {}", w, t); }
            let vorher = a.text();
            a.angaben_setzen(s, schlag * PPQ, &t).unwrap();
            assert_eq!(a.text(), vorher);
            // Leer: wie am Anfang (ganz vorn bleiben Takt, Tonart, Schlüssel, Tempo).
            a.angaben_setzen(s, schlag * PPQ, "").unwrap();
            if !angaben.starts_with("time=2/2") { assert_eq!(a.text(), stueck(LIED).text()); }
        }
    }

    #[test]
    fn andere_taktart_ordnet_die_pausen() {
        let nach = |t: &str, b: i64, a: &str| { let mut s = stueck(t); s.angaben_setzen(0, b * PPQ, a).unwrap(); s.text().split_once('\n').unwrap().1.trim().replace('\n', " ") };
        assert_eq!(nach("c4/2 r | R | R | R |", 0, "time=3/4"), "c4/2 r/4 | r/2. | r/2. | r/2. | r/2. | r/2. |");
        // eine Fermate bleibt, was vor der Stelle steht, auch; Noten gehen über den Strich
        assert_eq!(nach("r/4 r r r | R | r/4-fermata r/2. | d/1 | staff=2 c4/1 | R | R | R |", 4, "time=2/4"),
            "r/4 r/4 r/4 r/4 | time=2/4 r/2 | r/2 | r/4-fermata r/4 | r/2 | d4/1 | staff=2 clef=treble c4/1 | r/2 | r/2 | r/2 | r/2 | r/2 | r/2 |");
        assert_eq!(nach("R | R |", 4, "key=G"), "r/1 | key=G r/1 |");
        // steht am Schluss etwas, bleibt er, wo er ist
        assert_eq!(nach("R | R :|", 0, "time=3/4"), "r/2. | r/2. | r/2. :|");
        assert_eq!(nach("R | c4/1 :|", 0, "time=3/4"), "r/2. | r/4 c4/1 r/4 :|");
        assert_eq!(nach("partial=1/4 c4/4 | R | d/2 r/4 |", 0, "time=3/4 partial=1/4"), "partial=1/4 c4/4 | r/2. | r/4 d4/2 | r/2");
    }

    /// Eine Stärke, die auf die nächste Note wartet, wartet weiter.
    #[test]
    fn wartende_staerke() {
        let mut s = stueck("c4/1 | !f");
        s.angaben_setzen(0, 0, "!p").unwrap();
        s.lesen("d/1 |").unwrap();
        assert!(s.text().contains("!p c4/1 | !f d4/1"), "{}", s.text());
    }

    #[test]
    fn gefragt() {
        let s = stueck("time=3/4 key=F tempo=90 c4/2. | mark=\"a | b\" c/2. || !p \"C\" c/4 !cresc c c :| c/2. | staff=2 clef=bass !f c3/2. |");
        assert_eq!(s.angaben_an(0, 0), "time=3/4 key=F clef=treble tempo=90");
        assert_eq!(s.angaben_an(1, 0), "time=3/4 key=F clef=bass tempo=90 !f");
        assert_eq!(s.angaben_an(0, 3 * PPQ), "mark=\"a | b\"");
        assert_eq!(s.angaben_an(0, 6 * PPQ), "|| \"C\" !p");
        assert_eq!(s.angaben_an(0, 7 * PPQ), "!cresc");
        assert_eq!(s.angaben_an(0, 9 * PPQ), ":|");
        assert_eq!(s.angaben_an(0, 8 * PPQ), "");
    }

    /// Überall: was gefragt zurückkommt, ändert gesetzt nichts; und wo alles
    /// weg ist, bleibt ein lesbares Stück.
    #[test]
    fn ueberall() {
        for t in [
            "time=6/8 swing=on partial=1/8 c4/8 | !p d/4. 8va e/4 {grace f/8 } f/8 | \"Am\" !cresc g/2. :| !f loco key=Bb clef=bass tempo=4.=50 c3/2. | fine d/2. | dc",
            "segno c4/1 | d~ | d( | tocoda time=3/4 clef=bass tempo=90 e/2. | sim | time=common f/1) | ds | coda \"Am\" g | \"C\"@2 a above=\"rit. ---\" | b | c5 |",
            "|: {3 c4/4 d e } ped f/2 | [1 g/1 :| [2 a/1 ] | pagebreak mark=\"X | Y\" fig=\"6 4\" c/1 || staff=2 clef=tab !mf c3/4 e g c4 | R | R | !p below=\"x\"@1 c3/1 |",
        ] {
            let s = stueck(t);
            for sys in 0..s.systeme() {
                for pos in (0..=s.laenge()).step_by(PPQ as usize / 2) {
                    let mut a = s.clone();
                    let da = a.angaben_an(sys, pos);
                    a.angaben_setzen(sys, pos, &da).unwrap_or_else(|e| panic!("{} bei {}: {}", da, pos / PPQ, e));
                    assert_eq!(a.text(), s.text(), "{} bei {}", da, pos as f64 / PPQ as f64);
                    if a.angaben_setzen(sys, pos, "").is_ok() {
                        assert_eq!(stueck(&a.text()).text(), a.text());
                        crate::satz::setzen(&a, 60.0);
                    }
                }
            }
        }
    }

    #[test]
    fn abgelehnt_und_unveraendert() {
        let mut s = stueck(LIED);
        s.angaben_setzen(0, 8 * PPQ, "|:").unwrap();
        let vorher = s.text();
        for (schlag, t, fehler) in [
            (4, "c/4", "keine Noten"), (4, "lyrics=\"la\"", "keine Noten"), (4, "voice=2", "keine Noten"), (4, "staff=2", "keine Noten"),
            (4, "r/4", "keine Noten"), (4, "{3", "nicht geschlossen"), (4, "quark", "'quark'"), (4, "key=Q", "unbekannte Tonart"),
            (2, "key=G", "der Takt hat erst 2 von 4"), (5, "!f", "beginnt im System 1 keine Note"), (4, "time=3/4", "Schlag 8 mitten im Takt"),
        ] {
            let e = s.angaben_setzen(0, schlag * PPQ, t).unwrap_err();
            assert!(e.contains(fehler), "{}: {}", t, e);
            assert_eq!(s.text(), vorher);
        }
        // Mit einem Auftakt ist mitten im Takt nicht der Schluss.
        let mut s = stueck("partial=1/4 c4/4 | d e f g | a b c5 |");
        assert!(s.angaben_setzen(0, 4 * PPQ, ":|").is_err());
        s.angaben_setzen(0, 8 * PPQ, ":|").unwrap();
        assert_eq!(s.text(), stueck("partial=1/4 c4/4 | d e f g | a b c5 :|").text());
    }
}
