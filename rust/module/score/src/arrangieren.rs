//! Arrangieren: die Töne eines Akkords auf mehrere Systeme verteilen, mehrere
//! Systeme zu Akkorden in einem zusammenziehen, aus einer Partitur einen
//! Klavierauszug machen.

use crate::modell::{Element, Ergebnis, Kopf, Schluessel, Stueck, MAX_STIMMEN, ZUR_NAECHSTEN};

/// Welche Köpfe (von oben gezählt) das `j`-te von `n` Systemen bekommt, wenn
/// ein Akkord `k` Töne hat: je einen von oben, das letzte den Rest; sind es
/// weniger Töne als Systeme, spielen manche denselben.
fn anteil(j: usize, n: usize, k: usize) -> std::ops::Range<usize> {
    if k >= n { if j + 1 < n { j..j + 1 } else { j..k } } else { let i = j * k / n; i..i + 1 }
}

impl Stueck {
    pub(crate) fn schlagzeug(&self, s: usize) -> bool { self.schluessel.get(s) == Some(&Schluessel::Schlagzeug) }

    /// In einer Partitur, die steht, wie ihre Spieler sie lesen, klingend
    /// arbeiten und danach wieder umschreiben (es klingt gleich).
    pub(crate) fn als_klingend(&mut self, f: impl FnOnce(&mut Stueck) -> Ergebnis<()>) -> Ergebnis<()> {
        let mut st = self.clone();
        st.umschreiben(false)?;
        f(&mut st)?;
        st.umschreiben(true)?;
        *self = st;
        Ok(())
    }

    /// Die Akkorde der ersten Stimme von System `s` auf die Systeme `s` bis
    /// `s + n - 1` verteilen: der oberste Ton ins erste, der nächste ins
    /// zweite ...; was übrig bleibt, spielt das letzte. Pausen gehen mit.
    pub fn verteilen(&mut self, s: usize, n: usize, von: i64, bis: i64) -> Ergebnis<()> {
        if self.geschrieben { return self.als_klingend(|st| st.verteilen(s, n, von, bis)); }
        if n < 2 { return Err("verteilen braucht mindestens zwei Systeme".into()); }
        if let Some(t) = (s..s + n).find(|&t| self.schlagzeug(t)) { return Err(format!("System {} ist ein Schlagzeug, seine Toene haben keine Stufen", t + 1)); }
        let mut quelle = self.herausnehmen(s, von, bis)?;
        quelle.anweisungen.clear();
        let erste = quelle.stimmen.first().cloned().unwrap_or_default();
        let mut st = self.clone();
        for j in 0..n {
            let mut z = quelle.clone();
            let mut e = erste.clone();
            for x in e.iter_mut() {
                let mut koepfe = x.koepfe.clone();
                koepfe.sort_by_key(|k| std::cmp::Reverse((k.ton.diatonisch(), k.ton.klang())));
                let r = anteil(j, n, koepfe.len());
                x.koepfe = koepfe.get(r.clone()).map(|k| k.to_vec()).unwrap_or_default();
                x.koepfe.reverse();
                for v in x.vorschlaege.iter_mut() {
                    let mut k = v.koepfe.clone();
                    k.sort_by_key(|k| std::cmp::Reverse(k.ton.diatonisch()));
                    v.koepfe = k.get(anteil(j, n, k.len())).map(|k| k.to_vec()).unwrap_or_default();
                    v.koepfe.reverse();
                }
                x.vorschlaege.retain(|v| !v.koepfe.is_empty());
                (x.finger, x.saiten) = (Vec::new(), Vec::new());
                if j > 0 { x.silben.clear(); }
            }
            // ein Haltebogen hält nur, wenn derselbe Ton weiterklingt
            for i in 0..e.len() {
                let weiter: Vec<i32> = e.get(i + 1).map(|w| w.koepfe.iter().map(|k| k.ton.klang()).collect()).unwrap_or_default();
                let letzte = i + 1 == e.len();
                for k in e[i].koepfe.iter_mut() { if !letzte && !weiter.contains(&k.ton.klang()) { k.bogen = false; } }
            }
            z.stimmen = vec![e];
            st.hineinsetzen(s + j, von, z)?;
        }
        Stueck::neu().lesen(&st.text()).map_err(|e| format!("so geht das Stueck nicht auf: {}", e))?;
        *self = st;
        Ok(())
    }

    /// Was in den Systemen `quellen` von `von` bis `bis` klingt, als eine
    /// Stimme aus Akkorden: ein neuer Akkord, wo irgendein Ton beginnt oder
    /// endet, gebunden, wo einer weiterklingt. `nimm` wählt die Töne (MIDI).
    pub fn zusammen(&self, quellen: &[usize], von: i64, bis: i64, nimm: &dyn Fn(i32) -> bool) -> Ergebnis<Vec<Element>> {
        // (Beginn, Ende, Kopf, Zeichen am Anschlag, Stärke, aus dem ersten System)
        let mut toene: Vec<(i64, i64, Kopf, u64, Option<u8>, bool)> = Vec::new();
        for (nr, &s) in quellen.iter().enumerate() {
            if self.schlagzeug(s) { continue; }
            for v in s * MAX_STIMMEN..((s + 1) * MAX_STIMMEN).min(self.stimmen.len()) {
                let mut p = 0;
                for x in self.ausgeschrieben(v) {
                    let (an, ende) = (p, p + x.dauer);
                    p = ende;
                    if ende <= von || an >= bis { continue; }
                    if x.tuole.is_some() && !x.koepfe.is_empty() {
                        return Err(format!("System {}, Takt {}: Triolen lassen sich nicht zusammenziehen", s + 1, self.takt_an(an).zahl));
                    }
                    if x.unsichtbar { continue; }
                    for k in x.koepfe.iter().filter(|k| k.ton.trommel == 0 && nimm(k.ton.midi())) {
                        toene.push((an.max(von), ende.min(bis), Kopf { bogen: k.bogen && ende <= bis, ..k.clone() }, x.artikel & !ZUR_NAECHSTEN, x.staerke, nr == 0));
                    }
                }
            }
        }
        let striche: Vec<i64> = self.taktanfaenge().into_iter().filter(|&t| t > von && t < bis).collect();
        let mut stellen: Vec<i64> = toene.iter().flat_map(|t| [t.0, t.1]).chain([von, bis]).chain(striche.iter().copied()).collect();
        stellen.sort_unstable();
        stellen.dedup();
        let mut aus = Vec::new();
        for w in stellen.windows(2) {
            let (a, b) = (w[0], w[1]);
            let mut koepfe: Vec<Kopf> = Vec::new();
            let mut el = Element::neu(Vec::new(), b - a);
            for (an, ende, k, artikel, staerke, oben) in toene.iter().filter(|t| t.0 < b && t.1 > a) {
                let bogen = *ende > b || k.bogen;
                if *an == a {
                    el.artikel |= artikel;
                    if *oben && el.staerke.is_none() { el.staerke = *staerke; }
                }
                match koepfe.iter_mut().find(|x| x.ton.klang() == k.ton.klang()) {
                    Some(x) => x.bogen |= bogen,
                    None => koepfe.push(Kopf { bogen, ..k.clone() }),
                }
            }
            koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.klang()));
            if koepfe.is_empty() { el.artikel = 0; }
            el.koepfe = koepfe;
            aus.push(el);
        }
        // zwei Pausen hintereinander sind eine, nur nicht ueber den Taktstrich
        let mut fertig: Vec<Element> = Vec::new();
        let mut p = von;
        for e in aus {
            let lang = e.dauer;
            match fertig.last_mut() {
                Some(l) if l.koepfe.is_empty() && e.koepfe.is_empty() && l.staerke.is_none() && e.staerke.is_none() && !striche.contains(&p) => l.dauer += e.dauer,
                _ => fertig.push(e),
            }
            p += lang;
        }
        Ok(fertig)
    }

    /// Schweigen von `von` bis `bis`, je Takt eine Pause.
    fn stille(&self, von: i64, bis: i64, unsichtbar: bool) -> Vec<Element> {
        let mut stellen: Vec<i64> = self.taktanfaenge().into_iter().filter(|&t| t > von && t < bis).collect();
        stellen.insert(0, von);
        stellen.push(bis);
        stellen.windows(2).map(|w| Element { unsichtbar, ..Element::neu(Vec::new(), w[1] - w[0]) }).collect()
    }

    /// Von `von` bis `bis` in System `s` die erste Stimme durch `erste`
    /// ersetzen (keine: eine Pause), die übrigen schweigen unsichtbar.
    pub(crate) fn system_ersetzen(&mut self, s: usize, von: i64, bis: i64, erste: Option<Vec<Element>>) -> Ergebnis<()> {
        let mut z = self.herausnehmen(s, von, bis)?;
        z.anweisungen.clear();
        for v in s * MAX_STIMMEN + 1..((s + 1) * MAX_STIMMEN).min(self.stimmen.len()) {
            if self.stimmen[v].is_empty() { continue; }
            let mut leer = z.clone();
            leer.stimmen = vec![Vec::new(); v - s * MAX_STIMMEN];
            leer.stimmen.push(self.stille(von, bis, true));
            self.hineinsetzen(s, von, leer)?;
        }
        z.stimmen = vec![erste.unwrap_or_else(|| self.stille(von, bis, false))];
        self.hineinsetzen(s, von, z)?;
        Ok(())
    }

    /// Die Systeme `s` bis `s + n - 1` als Akkorde in System `ziel`. Ist das
    /// eines von ihnen, schweigen die anderen danach (zusammengezogen); sonst
    /// bleiben sie, wie sie sind (eine Kopie in `ziel`).
    pub fn zusammenziehen(&mut self, s: usize, n: usize, ziel: usize, von: i64, bis: i64) -> Ergebnis<()> {
        if self.geschrieben { return self.als_klingend(|st| st.zusammenziehen(s, n, ziel, von, bis)); }
        if self.schlagzeug(ziel) { return Err(format!("System {} ist ein Schlagzeug, seine Toene haben keine Stufen", ziel + 1)); }
        let quellen: Vec<usize> = (s..s + n).collect();
        let e = self.zusammen(&quellen, von, bis, &|_| true)?;
        let mut st = self.clone();
        if quellen.contains(&ziel) {
            for &q in quellen.iter().filter(|&&q| q != ziel && !self.schlagzeug(q)) { st.system_ersetzen(q, von, bis, None)?; }
        }
        st.system_ersetzen(ziel, von, bis, Some(e))?;
        Stueck::neu().lesen(&st.text()).map_err(|e| format!("so geht das Stueck nicht auf: {}", e))?;
        *self = st;
        Ok(())
    }

    /// Die ganze Partitur auf zwei Systemen für Klavier: Töne ab `teilung`
    /// (MIDI, 60 = c1) rechts, darunter links. Schlagzeug fehlt; Takte, Tempo,
    /// Tonart, Wiederholungen und Titel bleiben.
    pub fn klavierauszug(&self, teilung: i32) -> Ergebnis<Stueck> {
        if self.geschrieben {
            let mut st = self.clone();
            st.umschreiben(false)?;
            return st.klavierauszug(teilung);
        }
        let alle: Vec<usize> = (0..self.systeme()).filter(|&s| !self.schlagzeug(s)).collect();
        if alle.is_empty() { return Err("das Stueck hat nur Schlagzeug".into()); }
        let lang = self.laenge();
        let rechts = self.zusammen(&alle, 0, lang, &|m| m >= teilung)?;
        let links = self.zusammen(&alle, 0, lang, &|m| m < teilung)?;
        let mut st = self.clone();
        st.stimmen = vec![Vec::new(); MAX_STIMMEN + 1];
        (st.stimmen[0], st.stimmen[MAX_STIMMEN]) = (rechts, links);
        st.schluessel = vec![Schluessel::Violin, Schluessel::Bass];
        st.schluessel_wechsel.clear();
        st.anweisungen.retain(|k, _| k.0 == 0);
        st.versatz.clear();
        st.programme.clear();
        st.lautstaerken.clear();
        st.panorama.clear();
        st.umfaenge.clear();
        st.stimmungen.clear();
        st.linien.clear();
        st.verbund.clear();
        st.namen.clear();
        st.leere_weg = false;
        let mut k = Stueck::neu();
        k.lesen(&st.text()).map_err(|e| format!("so geht der Klavierauszug nicht auf: {}", e))?;
        Ok(k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::PPQ;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    fn gleich(a: &Stueck, b: &str) { assert_eq!(a.text(), stueck(b).text()); }

    #[test]
    fn anteile() {
        assert_eq!((0..3).map(|j| anteil(j, 3, 4)).collect::<Vec<_>>(), [0..1, 1..2, 2..4]);
        assert_eq!((0..3).map(|j| anteil(j, 3, 3)).collect::<Vec<_>>(), [0..1, 1..2, 2..3]);
        assert_eq!((0..4).map(|j| anteil(j, 4, 2)).collect::<Vec<_>>(), [0..1, 0..1, 1..2, 1..2]);
        assert_eq!((0..2).map(|j| anteil(j, 2, 1)).collect::<Vec<_>>(), [0..1, 0..1]);
    }

    #[test]
    fn akkorde_verteilen() {
        let mut s = stueck("<c4 e g c5>/4 <d4 f a>/4 r/4 c5/4 | staff=2 r/1 | staff=3 clef=bass r/1 |");
        s.verteilen(0, 3, 0, 4 * PPQ).unwrap();
        gleich(&s, "c5/4 a4/4 r/4 c5/4 | staff=2 g4/4 f4/4 r/4 c5/4 | staff=3 clef=bass <c4 e4>/4 d4/4 r/4 c5/4 |");
        // ein Haltebogen hält nur auf demselben Ton
        let mut s = stueck("<c4 e g>/2~ <c4 e a>/2 | staff=2 r/1 |");
        s.verteilen(0, 2, 0, 4 * PPQ).unwrap();
        gleich(&s, "g4/2 a4/2 | staff=2 <c4~ e4~>/2 <c4 e4>/2 |");
        // nur die Stelle, nur die erste Stimme; Liedtext bleibt oben
        let mut s = stueck("lyrics=\"la la\" <c4 e>/2 <d f>/2 | <e g>/1 | staff=2 r/1 | r/1 |");
        s.verteilen(0, 2, 0, 4 * PPQ).unwrap();
        assert!(s.text().contains("e4/2 f4/2 | <e4 g4>/1"), "{}", s.text());
        assert_eq!(s.stimmen[0][0].silben.len(), 1);
        assert!(s.stimmen[MAX_STIMMEN][0].silben.is_empty());
        let mut s = stueck("c4/1 | staff=2 clef=percussion bd/1 |");
        assert!(s.verteilen(0, 2, 0, 4 * PPQ).unwrap_err().contains("Schlagzeug"));
        assert!(s.verteilen(0, 1, 0, 4 * PPQ).unwrap_err().contains("zwei Systeme"));
    }

    #[test]
    fn systeme_zusammenziehen() {
        // ein neuer Akkord, wo ein Ton beginnt; gebunden, wo einer weiterklingt
        let mut s = stueck("!f e5/2 d5/2 | staff=2 c5/4 b4 a/2 | staff=3 r/1 |");
        s.zusammenziehen(0, 2, 2, 0, 4 * PPQ).unwrap();
        assert!(s.text().ends_with("staff=3 clef=treble\n!f <c5 e5~>/4 <b4 e5>/4 <a4 d5>/2 |\n"), "{}", s.text());
        let e = &s.stimmen[2 * MAX_STIMMEN];
        assert_eq!(e.iter().map(|e| (e.dauer / (PPQ / 1), e.koepfe.iter().map(|k| (k.ton.midi(), k.bogen)).collect::<Vec<_>>())).collect::<Vec<_>>(),
            [(1, vec![(72, false), (76, true)]), (1, vec![(71, false), (76, false)]), (2, vec![(69, false), (74, false)])]);
        assert_eq!(e[0].staerke, s.stimmen[0][0].staerke);
        // ein Ziel ausserhalb: die Systeme bleiben, wie sie sind
        assert!(s.text().contains("!f e5/2 d5/2 |\nstaff=2 clef=treble\nc5/4 b4/4 a4/2 |"), "{}", s.text());
        // gleiche Töne nur einmal, Pausen bleiben Pausen
        let mut s = stueck("c5/2 r/2 | staff=2 c5/2 r/2 |");
        s.zusammenziehen(0, 2, 0, 0, 4 * PPQ).unwrap();
        gleich(&s, "c5/2 r/2 | staff=2 r/1 |");
        // die zweite Stimme des Ziels steckt danach im Akkord; der zweite Takt bleibt
        let mut s = stueck("g4/1 | a4/1 | voice=2 c4/1 | d4/1 | staff=2 e4/1 | f4/1 |");
        s.zusammenziehen(0, 2, 0, 0, 4 * PPQ).unwrap();
        gleich(&s, "<c4 e4 g4>/1 | a4/1 | voice=2 s/1 | d4/1 | staff=2 r/1 | f4/1 |");
        // ein Ziel unter ihnen: die anderen schweigen, eine Pause ueber den Taktstrich
        let mut s = stueck("c5/2 d e f | staff=2 a4/1 | b4/1 | voice=2 g4/1 | g4/1 | staff=3 clef=percussion bd/1 | bd/1 |");
        s.zusammenziehen(0, 3, 0, 2 * PPQ, 5 * PPQ).unwrap();
        gleich(&s, "c5/2 <g4 a4 d5>/2 | <g4 b4 e5>/4 e5/4 f5/2 | staff=2 a4/2 r/2 | r/4 b4/2. | voice=2 g4/2 s/2 | s/4 g4/2. | staff=3 clef=percussion bd/1 | bd/1 |");
        // ein gehaltener Ton ueber den Strich wird zwei gebundene, eine Pause zwei
        let mut s = stueck("c5/2 d5/2~ | d5/4 r/2. | r/1 | staff=2 r/1 | r/1 | r/1 |");
        s.zusammenziehen(0, 2, 1, 0, 12 * PPQ).unwrap();
        assert!(s.text().ends_with("staff=2 clef=treble\nc5/2 d5/2~ | d5/4 r/2. | r/1 |\n"), "{}", s.text());
        // ein Abschnitt, der kein einzelner Notenwert ist (5/16)
        let mut s = stueck("c5/8. d5/2 e5/16 f5/4 | staff=2 g4/2 a4/2 |");
        s.zusammenziehen(0, 2, 0, 0, 4 * PPQ).unwrap();
        gleich(&s, "<g4~ c5>/8. <g4 d5>/4~ <g4 d5~>/16 <a4~ d5>/8. <a4~ e5>/16 <a4 f5>/4 | staff=2 r/1 |");
        // Triolen nicht
        let mut s = stueck("{3 c5/8 d e} f/4 g/2 | staff=2 c4/1 |");
        assert!(s.zusammenziehen(0, 2, 1, 0, 4 * PPQ).unwrap_err().contains("Triolen"));
    }

    #[test]
    fn klavierauszug_einer_partitur() {
        let s = stueck("title=\"Satz\" time=3/4 key=F tempo=90 part=\"Floete\" program=74 f5/2 g/4 | a/2. | \
            staff=2 part=\"Cello\" clef=bass c3/2. | f2/2. | staff=3 part=\"Viola\" clef=alto a3/4 c4 c | c/2. | staff=4 clef=percussion part=\"D\" bd/2. | bd/2. |");
        let k = s.klavierauszug(60).unwrap();
        assert_eq!(k.systeme(), 2);
        assert_eq!((k.zaehler, k.nenner, k.tonart, k.tempo.viertel(), k.angaben[0].as_str()), (3, 4, -1, 90.0, "Satz"));
        assert_eq!(k.schluessel, [Schluessel::Violin, Schluessel::Bass]);
        assert!(k.text().ends_with("f5/4~ <c4 f5>/4 <c4 g5>/4 | <c4 a5>/2. |\nstaff=2 clef=bass\n<c3~ a3>/4 c3/2 | f2/2. |\n"), "{}", k.text());
        let ton = |v: usize| k.stimmen[v].iter().map(|e| e.koepfe.iter().map(|k| k.ton.midi()).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(ton(0), [vec![77], vec![60, 77], vec![60, 79], vec![60, 81]]);
        assert_eq!(ton(MAX_STIMMEN), [vec![48, 57], vec![48], vec![41]]);
        assert_eq!(k.instrumente().len(), 1);
        assert_eq!(stueck(&k.text()).text(), k.text());
        // geschrieben wie gelesen: der Auszug klingt, wie die Partitur klingt
        let b = stueck("transpose=-2 part=\"Klarinette\" d5/1 | staff=2 part=\"Fagott\" clef=bass c3/1 |");
        let mut g = b.clone();
        g.umschreiben(true).unwrap();
        assert_eq!(g.klavierauszug(60).unwrap().text(), b.klavierauszug(60).unwrap().text());
        assert!(!g.klavierauszug(60).unwrap().geschrieben);
        // ebenso Verteilen und Zusammenziehen: danach steht sie wieder wie gelesen
        let mut v = g.clone();
        v.zusammenziehen(0, 2, 1, 0, 4 * PPQ).unwrap();
        let mut k = b.clone();
        k.zusammenziehen(0, 2, 1, 0, 4 * PPQ).unwrap();
        assert!(v.geschrieben);
        v.umschreiben(false).unwrap();
        assert_eq!(v.text(), k.text());
        assert!(k.text().contains("<c3 d5>/1"), "{}", k.text());
        assert!(stueck("clef=percussion bd/1").klavierauszug(60).unwrap_err().contains("nur Schlagzeug"));
    }
}
