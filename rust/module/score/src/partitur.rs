//! Partituren: mehrere Instrumente in einem Stück, jedes mit einem oder
//! mehreren Systemen. Ein Instrument beginnt mit dem System, an dem
//! `part="..."` steht; was davor liegt, gehört einem ohne Namen.

use crate::modell::{Anweisung, Element, Ergebnis, Stueck, MAX_STIMMEN, MAX_SYSTEME, STRICHE};

/// Der Name vor der ersten Zeile und die Abkürzung vor den anderen.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Name {
    pub name: String,
    pub kurz: String,
}

/// Ein Instrument: seine Systeme (ab 0) und wie es heißt.
#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    pub systeme: std::ops::Range<usize>,
    pub name: Name,
}

impl Stueck {
    /// Die Instrumente von oben nach unten; ohne `part=` ist alles eins.
    pub fn instrumente(&self) -> Vec<Instrument> {
        let mut anfaenge: Vec<usize> = self.namen.keys().copied().filter(|&s| s > 0 && s < self.systeme()).collect();
        anfaenge.insert(0, 0);
        anfaenge.iter().enumerate().map(|(i, &s)| Instrument {
            systeme: s..anfaenge.get(i + 1).copied().unwrap_or(self.systeme()),
            name: self.namen.get(&s).cloned().unwrap_or_default(),
        }).collect()
    }

    /// Was eine eckige Klammer zusammenhält: je Klammer die Instrumente.
    pub fn verbunde(&self) -> Vec<std::ops::Range<usize>> {
        let alle = self.instrumente();
        let mut aus: Vec<std::ops::Range<usize>> = Vec::new();
        for (i, ins) in alle.iter().enumerate() {
            let Some(&n) = self.verbund.get(&ins.systeme.start) else { continue };
            let bis = (i + n).min(alle.len());
            // (die nächste beginnt, wo die davor zu Ende ist)
            if bis > i + 1 && aus.last().is_none_or(|v| v.end <= i) { aus.push(i..bis); }
        }
        aus
    }

    /// Ein Instrument als eigenes Stück: seine Systeme, dazu Takte, Tempo
    /// und Angaben des ganzen. Schweigt es am Schluss, stehen dort Pausen.
    pub fn auszug(&self, i: usize) -> Ergebnis<Stueck> {
        let alle = self.instrumente();
        let ins = alle.get(i).ok_or_else(|| format!("Instrument {} -- das Stueck hat {} (gezaehlt ab 0)", i, alle.len()))?;
        let r = ins.systeme.clone();
        let mut st = Stueck::neu();
        (st.zaehler, st.nenner, st.tonart, st.tempo, st.taktzahlen) = (self.zaehler, self.nenner, self.tonart_in(r.start, -1), self.tempo, self.taktzahlen);
        st.taktbild = self.taktbild.clone();
        (st.griffbilder, st.griffe_hand) = (self.griffbilder, self.griffe_hand.clone());
        (st.mehrtaktpausen, st.geschrieben, st.seitenzahlen) = (self.mehrtaktpausen, self.geschrieben, self.seitenzahlen);
        (st.swing, st.blatt, st.fermate) = (self.swing, self.blatt, self.fermate);
        if self.programm_von(ins) != 1 { st.programme.insert(0, self.programm_von(ins)); }
        if self.lautstaerke_von(ins) != 100 { st.lautstaerken.insert(0, self.lautstaerke_von(ins)); }
        if self.panorama_von(ins) != 0 { st.panorama.insert(0, self.panorama_von(ins)); }
        if let Some((_, &u)) = self.umfaenge.range(r.clone()).next() { st.umfaenge.insert(0, u); }
        if self.versatz_von(ins) != 0 { st.versatz.insert(0, self.versatz_von(ins)); }
        for (&s, t) in self.stimmungen.range(r.clone()) { st.stimmungen.insert(s - r.start, t.clone()); }
        for (&s, &n) in self.linien.range(r.clone()) { st.linien.insert(s - r.start, n); }
        (st.grenzen, st.angaben, st.gruppen) = (self.grenzen.clone(), self.angaben.clone(), self.gruppen);
        for (&p, g) in st.grenzen.iter_mut() { g.tonart = g.tonart.map(|_| self.tonart_in(r.start, p)); }
        st.schluessel = self.schluessel[r.clone()].to_vec();
        for (&(s, p), &k) in &self.schluessel_wechsel {
            if r.contains(&s) { st.schluessel_wechsel.insert((s - r.start, p), k); }
        }
        for (&(s, p), a) in &self.anweisungen {
            if r.contains(&s) { st.anweisungen.insert((s - r.start, p), Anweisung { tempo: None, ..a.clone() }); }
        }
        // (das Tempo steht immer im ersten System)
        for (&(_, p), a) in self.anweisungen.iter().filter(|(_, a)| a.tempo.is_some()) {
            st.anweisungen.entry((0, p)).or_default().tempo = a.tempo;
        }
        // Ein `rit. ---` über der Partitur gilt jedem und steht in jeder Stimme.
        for (von, bis, ..) in self.tempo_linien().into_iter().filter(|_| r.start > 0) {
            let text = |p: i64| self.anweisungen.get(&(0, p)).and_then(|a| a.ueber.clone());
            st.anweisungen.entry((0, von)).or_default().ueber = text(von);
            if let Some(t) = text(bis).filter(|t| t == STRICHE) { st.anweisungen.entry((0, bis)).or_default().ueber.get_or_insert(t); }
        }
        st.anweisungen.retain(|_, a| *a != Anweisung::default());
        let (von, bis) = (r.start * MAX_STIMMEN, r.end * MAX_STIMMEN);
        st.stimmen = self.stimmen.iter().take(bis).skip(von).cloned().collect();
        if st.stimmen.is_empty() { st.stimmen.push(Vec::new()); }
        for e in st.stimmen.iter_mut().flatten() {
            e.kreuz = e.kreuz.filter(|k| r.contains(k)).map(|k| k - r.start);
        }
        let rest = self.laenge() - st.laenge();
        if rest > 0 {
            let fehlt = self.laenge() - st.laenge_von(0);
            st.stimmen[0].push(Element::neu(Vec::new(), fehlt));
        }
        if ins.name != Name::default() { st.namen.insert(0, ins.name.clone()); }
        Ok(st)
    }

    /// Um wie viele Halbtöne ein Instrument anders klingt, als der Spieler liest.
    pub fn versatz_von(&self, i: &Instrument) -> i32 { self.versatz.range(i.systeme.clone()).next().map(|(_, &n)| n).unwrap_or(0) }

    /// Der Klang eines Instruments nach General MIDI (1: Klavier, 41: Violine).
    pub fn programm_von(&self, i: &Instrument) -> u8 { self.programme.range(i.systeme.clone()).next().map(|(_, &n)| n).unwrap_or(1) }

    /// Wie laut ein Instrument klingt, 0 bis 100 Prozent.
    pub fn lautstaerke_von(&self, i: &Instrument) -> u8 { self.lautstaerken.range(i.systeme.clone()).next().map(|(_, &n)| n).unwrap_or(100) }

    /// Wo ein Instrument steht, -100 (links) bis 100 (rechts).
    pub fn panorama_von(&self, i: &Instrument) -> i8 { self.panorama.range(i.systeme.clone()).next().map(|(_, &n)| n).unwrap_or(0) }

    /// Dasselbe für das Instrument eines Systems.
    pub fn versatz_in(&self, system: usize) -> i32 {
        let von = self.namen.range(..=system).next_back().map(|(&s, _)| s).unwrap_or(0);
        let bis = self.namen.range(system + 1..).next().map(|(&s, _)| s).unwrap_or(usize::MAX);
        self.versatz.range(von..bis).next().map(|(_, &n)| n).unwrap_or(0)
    }

    /// Die Tonart eines Systems bei `pos`. `key=` ist die des ersten; steht die
    /// Partitur geschrieben (`written=on`), hat ein anders gestimmtes
    /// Instrument seine eigene.
    pub fn tonart_in(&self, system: usize, pos: i64) -> i32 {
        let t = self.tonart_an(pos);
        if !self.geschrieben { return t; }
        t + crate::modell::quinten(t, self.versatz_in(0) - self.versatz_in(system))
    }

    /// Die Tonart, in der das Stück an dieser Stelle klingt.
    pub fn tonart_klingend(&self, pos: i64) -> i32 {
        let t = self.tonart_an(pos);
        if self.geschrieben { t + crate::modell::quinten(t, self.versatz_in(0)) } else { t }
    }

    /// Um wie viele Halbtöne es anders klingt, als es hier steht: eine
    /// Partitur steht klingend, nur wer um Oktaven versetzt ist (Gitarre,
    /// Kontrabass), steht immer, wie er liest.
    pub fn klingt(&self, i: &Instrument) -> i32 {
        let n = self.versatz_von(i);
        if self.geschrieben || n % 12 == 0 { n } else { 0 }
    }

    /// Ein Instrument als Stimme für seinen Spieler: wie er sie liest.
    pub fn einzelstimme(&self, i: usize) -> Ergebnis<Stueck> {
        let mut st = self.auszug(i)?;
        st.umschreiben(true)?;
        st.geschrieben = !st.versatz.is_empty();
        Ok(st)
    }

    /// Ein Stück als weiteres Instrument unter dieses setzen. Takte, Tempo
    /// und Angaben bleiben die von hier; was dort an einer Grenze steht, an
    /// der hier nichts ist, kommt dazu.
    pub fn darunter(&mut self, mut b: Stueck, name: Name) -> Ergebnis<()> {
        let s0 = self.systeme();
        if s0 + b.systeme() > MAX_SYSTEME {
            return Err(format!("{} Systeme -- das Modul kann hoechstens {}", s0 + b.systeme(), MAX_SYSTEME));
        }
        self.schluessel.extend(&b.schluessel);
        for ((s, p), k) in std::mem::take(&mut b.schluessel_wechsel) { self.schluessel_wechsel.insert((s + s0, p), k); }
        // (was jede Stimme zeigt, steht in der Partitur nur oben)
        for (von, bis, ..) in b.tempo_linien() {
            if self.anweisungen.get(&(0, von)).map(|a| &a.ueber) != b.anweisungen.get(&(0, von)).map(|a| &a.ueber) { continue; }
            for p in [von, bis] {
                if let Some(a) = b.anweisungen.get_mut(&(0, p)).filter(|a| p == von || a.ueber.as_deref() == Some(STRICHE)) { a.ueber = None; }
            }
        }
        for ((s, p), a) in b.anweisungen {
            let a = Anweisung { tempo: None, ..a };
            if a != Anweisung::default() { self.anweisungen.insert((s + s0, p), a); }
        }
        self.stimmen.resize(s0 * MAX_STIMMEN, Vec::new());
        for mut v in b.stimmen {
            for e in v.iter_mut() {
                e.kreuz = e.kreuz.map(|k| k + s0);
                if let Some(t) = &mut e.tuole { t.umnummern(|g| g + self.gruppen); }
            }
            self.stimmen.push(v);
        }
        self.gruppen += b.gruppen;
        for (s, n) in b.programme { self.programme.insert(s + s0, n); }
        for (s, n) in b.lautstaerken { self.lautstaerken.insert(s + s0, n); }
        for (s, n) in b.panorama { self.panorama.insert(s + s0, n); }
        for (s, n) in b.umfaenge { self.umfaenge.insert(s + s0, n); }
        for (s, n) in b.versatz { self.versatz.insert(s + s0, n); }
        self.griffbilder |= b.griffbilder;
        for (a, g) in b.griffe_hand { self.griffe_hand.entry(a).or_insert(g); }
        for (s, n) in b.verbund { self.verbund.insert(s + s0, n); }
        for (s, t) in b.stimmungen { self.stimmungen.insert(s + s0, t); }
        for (s, n) in b.linien { self.linien.insert(s + s0, n); }
        for (p, g) in b.grenzen { self.grenzen.entry(p).or_insert(g); }
        self.namen.insert(s0, name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musicxml;
    use crate::satz;

    fn neu(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    const TRIO: &str = "time=4/4 key=G tempo=90 part=\"Violine\" abbr=\"Vl.\" {3 g5/4 a b} d5/2 | g5/1 || tempo=60 mark=\"A\" b4/1 \
        staff=2 part=\"Klavier\" abbr=\"Kl.\" {3 d4/4 e f#} g4/2 | r/1 | d4/1 staff=3 clef=bass g2/2 cross=2 b3 | cross=3 d3/1";

    #[test]
    fn instrumente_und_notentext() {
        let s = neu(TRIO);
        let i = s.instrumente();
        assert_eq!(i.iter().map(|i| (i.systeme.clone(), i.name.name.as_str(), i.name.kurz.as_str())).collect::<Vec<_>>(),
            vec![(0..1, "Violine", "Vl."), (1..3, "Klavier", "Kl.")]);
        let t = s.text();
        assert!(t.contains("part=\"Klavier\" abbr=\"Kl.\""), "{}", t);
        assert_eq!(neu(&t).text(), t);
        // ohne Namen ist alles ein Instrument, vor dem ersten Namen eins ohne
        assert_eq!(neu("c4 staff=2 c3").instrumente().len(), 1);
        let v = neu("c4 staff=2 part=\"Cello\" c3").instrumente();
        assert_eq!((v.len(), v[0].name.name.as_str()), (2, ""));
        assert_eq!(neu("part=\"X\" part=\"\" c4").instrumente()[0].name, Name::default());
        let mut f = Stueck::neu();
        assert!(f.lesen("abbr=\"Vl.\" c4").unwrap_err().contains("ohne part="));
    }

    #[test]
    fn ritardando_steht_in_jeder_stimme() {
        let s = neu("part=\"A\" c5/4 d above=\"rit. ---\" e f | above=\"a tempo\" g/1 | staff=2 part=\"B\" c4/1 | above=\"dolce\" d |");
        let b = s.auszug(1).unwrap();
        assert!(b.text().contains("above=\"rit. ---\"@2 c4/1"), "{}", b.text());
        // das Ende dort ist ein Text, den die Stimme schon hat
        assert_eq!(b.anweisungen[&(0, 4 * crate::modell::PPQ)].ueber.as_deref(), Some("dolce"));
        assert_eq!(b.tempi(), s.tempi());
        assert_eq!(musicxml::alle_lesen(&musicxml::schreiben(&s)).unwrap().text(), s.text());
    }

    #[test]
    fn auszug_eines_instruments() {
        let s = neu(TRIO);
        let k = s.auszug(1).unwrap();
        assert_eq!((k.systeme(), k.tonart, k.tempo.viertel()), (2, 1, 90.0));
        assert_eq!(k.schluessel[1], crate::modell::Schluessel::Bass);
        assert_eq!(k.instrumente()[0].name.name, "Klavier");
        // überkreuzt zeigt auf das eigene obere System, nicht auf das alte
        assert_eq!(k.stimmen[4][1].kreuz, Some(0));
        // das Tempo steht im ersten System des Auszugs
        assert_eq!(k.tempi(), s.tempi());
        assert_eq!(k.laenge(), s.laenge());
        assert_eq!(neu(&k.text()).text(), k.text());
        // wer früher aufhört, schweigt bis zum Schluss
        let kurz = neu("c4/1 | d4/1 staff=2 part=\"Cello\" c3/1").auszug(1).unwrap();
        assert_eq!(kurz.takte(), 2);
        assert!(kurz.stimmen[0][1].koepfe.is_empty());
        assert!(s.auszug(2).unwrap_err().contains("das Stueck hat 2"));
        // eine neue Triole im Auszug bekommt eine eigene Gruppe
        let mut k = s.auszug(0).unwrap();
        let alt: Vec<u32> = k.stimmen.iter().flatten().filter_map(|e| e.tuole.map(|t| t.gruppe)).collect();
        assert!(!alt.contains(&k.neue_gruppe()));
    }

    #[test]
    fn musicxml_mit_mehreren_teilen() {
        let s = neu(TRIO);
        let x = musicxml::schreiben(&s);
        assert_eq!(musicxml::stimmen(&x).unwrap(), vec!["Violine", "Klavier"]);
        let a = musicxml::alle_lesen(&x).unwrap();
        assert_eq!(a.instrumente(), s.instrumente());
        assert_eq!(musicxml::schreiben(&a), x);
        assert_eq!(a.tempi(), s.tempi());
        // die Triolen der beiden Teile bleiben zwei Gruppen
        let g = |v: usize| a.stimmen[v][0].tuole.unwrap().gruppe;
        assert_ne!(g(0), g(4));
        // ein Teil allein wie bisher, ohne Namen
        let k = musicxml::lesen(&x, 1).unwrap();
        assert_eq!((k.systeme(), k.instrumente()[0].name.clone()), (2, Name::default()));
        // eine Datei mit einem Teil ohne Namen bleibt ohne
        assert!(musicxml::alle_lesen(&musicxml::schreiben(&neu("c4/1"))).unwrap().namen.is_empty());
    }

    /// Zwei Teile, der untere eine Klarinette in B; ihr zweiter Takt endet
    /// ohne <forward> (kürzer als der der Flöte).
    #[test]
    fn transponierende_instrumente_und_luecken() {
        let teil = |id: &str, fifths: i32, transpose: &str, noten: &str| format!(
            "<part id=\"{}\"><measure number=\"1\"><attributes><divisions>1</divisions><key><fifths>{}</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time>{}</attributes>{}</part>",
            id, fifths, transpose, noten);
        let note = |s: &str, d: i32| format!("<note><pitch><step>{}</step><octave>4</octave></pitch><duration>{}</duration><voice>1</voice></note>", s, d);
        let x = format!("<score-partwise><part-list><score-part id=\"P1\"><part-name>Floete</part-name></score-part><score-part id=\"P2\"><part-name></part-name></score-part></part-list>{}{}</score-partwise>",
            teil("P1", 0, "", &format!("{}</measure><measure number=\"2\">{}</measure><measure number=\"3\">{}</measure>", note("C", 4), note("D", 4), note("E", 4))),
            teil("P2", 2, "<transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose>",
                &format!("{}</measure><measure number=\"2\">{}</measure><measure number=\"3\">{}</measure>", note("D", 4), note("E", 2), note("F", 4))));
        let s = musicxml::alle_lesen(&x).unwrap();
        assert_eq!((s.systeme(), s.takte(), s.tonart), (2, 3, 0));
        assert_eq!(s.instrumente()[1].name.name, "P2");
        let t: Vec<i32> = s.stimmen[4].iter().filter(|e| !e.koepfe.is_empty()).map(|e| e.koepfe[0].ton.midi()).collect();
        assert_eq!(t, vec![60, 62, 63]);
        assert_eq!(s.laenge_von(0), s.laenge_von(4));
    }

    #[test]
    fn satz_mit_namen_und_klammern() {
        let s = neu(&format!("{} | {}", TRIO.replace(" staff=2", " | c5/1 | c5/1 staff=2"), "d3/1 | d3/1"));
        let z = satz::setzen(&s, 30.0);
        let oben = |w: &str| z.glyphen.iter().find(|g| g[4] >= 2.0 && z.woerter[g[0] as usize] == w).map(|g| (g[1], g[2]));
        // volle Namen vor der ersten Zeile, Abkürzungen vor den weiteren
        assert!(oben("Violine").unwrap().1 < oben("Klavier").unwrap().1);
        assert!(oben("Vl.").unwrap().1 > oben("Klavier").unwrap().1);
        assert_eq!(z.woerter.iter().filter(|w| *w == "Violine").count(), 1);
        // alles bleibt im Rand, und die Zeilen enden an derselben Stelle
        let rechts: Vec<f64> = z.linien.iter().filter(|l| l[1] == l[3]).map(|l| l[2]).collect();
        assert!(rechts.iter().all(|x| *x < 30.01), "{:?}", rechts);
        assert!(rechts.iter().filter(|x| (**x - 30.0).abs() < 0.01).count() >= 30, "{:?}", rechts);
        // die zweite Zeile beginnt weiter links: ihre Namen sind kürzer
        let links: Vec<f64> = z.linien.iter().filter(|l| l[1] == l[3]).map(|l| l[0]).collect();
        assert!(links.iter().copied().fold(f64::INFINITY, f64::min) < links[0] - 3.0, "{:?}", links);
        // der Name steht vor den Linien, beginnend am Rand
        let (x, _) = oben("Violine").unwrap();
        let linien_links = z.linien.iter().take(5).map(|l| l[0]).fold(f64::INFINITY, f64::min);
        assert!(x < linien_links && x > 5.0, "{} {}", x, linien_links);
        // Taktstriche verbinden das Klavier, aber nicht die Violine mit ihm
        let senkrecht: Vec<f64> = z.linien.iter().filter(|l| l[0] == l[2] && l[0] > linien_links + 8.0).map(|l| l[3] - l[1]).collect();
        let ganz = z.linien.iter().filter(|l| l[0] == l[2]).map(|l| l[3] - l[1]).fold(0.0, f64::max);
        assert!(senkrecht.iter().any(|h| (*h - 4.0).abs() < 1e-9));
        assert!(senkrecht.iter().any(|h| *h > 10.0 && *h < ganz - 8.0));
        assert!(!senkrecht.iter().any(|h| (*h - ganz).abs() < 1e-9));
    }

    const VIER: &str = "hide=on tempo=100 part=\"Sopran\" c5/1 | R | break R mark=\"B\" | R | break c5/1 |
        staff=2 part=\"Violine\" group=3 c5/1 | R | c5/1 | tempo=80 c5/1 | R |
        staff=3 part=\"Cello\" clef=bass c3/1 | R | c3/1 | c3/1 | R |
        staff=4 part=\"Bass\" clef=bass c3/1 | R | R | R | R |";

    /// Je Zeile die Höhen der Systeme (ihre oberste Linie).
    fn linien(z: &satz::Satz) -> Vec<f64> {
        let mut y: Vec<f64> = z.linien.iter().filter(|l| l[1] == l[3] && l[2] - l[0] > 6.0).map(|l| l[1]).collect();
        y.sort_by(f64::total_cmp);
        y.dedup();
        y.chunks(5).map(|c| c[0]).collect()
    }

    #[test]
    fn eckige_klammern() {
        let s = neu(VIER);
        assert_eq!(s.verbunde(), vec![1..4]);
        // weiter als das Stück reicht keine, und keine in einer anderen
        assert_eq!(neu("part=\"A\" group=9 c staff=2 part=\"B\" group=2 c staff=3 part=\"C\" c").verbunde(), vec![0..3]);
        assert_eq!(neu("part=\"A\" group=2 c").verbunde(), vec![]);
        assert!(!neu(&VIER.replace("group=3", "group=3 group=1")).text().contains("group="));
        assert_eq!(neu(&s.text()).text(), s.text());
        let m = musicxml::alle_lesen(&musicxml::schreiben(&s)).unwrap();
        assert_eq!(m.verbunde(), vec![1..4]);
        assert!(Stueck::neu().lesen("group=0").unwrap_err().contains("wie viele Instrumente"));
        // verschachtelt gilt die aeussere
        let x = musicxml::schreiben(&s).replace("<score-part id=\"P3\">",
            "<part-group type=\"start\" number=\"2\"><group-symbol>brace</group-symbol></part-group><score-part id=\"P3\">")
            .replace("<part-group type=\"stop\" number=\"1\"/>", "<part-group type=\"stop\" number=\"2\"/><part-group type=\"stop\" number=\"1\"/>");
        assert_eq!(musicxml::alle_lesen(&x).unwrap().verbunde(), vec![1..4]);
        // die Taktstriche gehen durch die Klammer, nicht durch Liedtext
        let striche = |t: &str| {
            let z = satz::setzen(&neu(t), 80.0);
            let mut h: Vec<f64> = z.linien.iter().filter(|l| l[0] == l[2] && l[0] > 79.0 && l[1] < 30.0).map(|l| l[3] - l[1]).collect();
            h.sort_by(f64::total_cmp);
            h
        };
        let h = striche(VIER);
        assert!(h.len() == 2 && h[0] < 4.1 && h[1] > 19.0, "{:?}", h);
        let h = striche(&VIER.replace("group=3", "group=3 lyrics=\"la\""));
        assert!(h.len() == 3 && h[1] < 4.1 && h[2] > 10.0, "{:?}", h);
    }

    #[test]
    fn leere_systeme_fehlen() {
        let z = satz::setzen(&neu(VIER), 80.0);
        assert_eq!(linien(&z).len(), 4 + 2 + 1);
        assert_eq!(linien(&satz::setzen(&neu(&VIER.replace("hide=on", "")), 80.0)).len(), 12);
        // Text haelt ein System, Tempo und Uebungszeichen stehen ueber dem obersten
        let text = VIER.replace("staff=4 part=\"Bass\" clef=bass c3/1 | R | R", "staff=4 part=\"Bass\" clef=bass c3/1 | R | above=\"solo\" R");
        assert_eq!(linien(&satz::setzen(&neu(&text), 80.0)).len(), 8);
        let y = |w: &str| z.glyphen.iter().find(|g| g[4] >= 2.0 && z.woerter[g[0] as usize] == w).map(|g| g[2]).unwrap();
        let zweite = linien(&z)[4];
        for w in ["= 80", "B"] { assert!((zweite - 8.0..zweite).contains(&y(w)), "{} {} {}", w, y(w), zweite); }
        // die erste Zeile zeigt alle
        assert_eq!(linien(&satz::setzen(&neu("hide=on c/1 | break c/1 | staff=2 part=\"B\" R | R |"), 80.0)).len(), 3);
        // schweigen alle, stehen alle da
        assert_eq!(linien(&satz::setzen(&neu("hide=on c/1 | break R | staff=2 part=\"B\" c/1 | R |"), 80.0)).len(), 4);
        assert!(neu(VIER).text().contains(" hide=on"));
    }

    #[test]
    fn pedal_haelt_nur_sein_instrument() {
        let s = neu("part=\"Floete\" c5/4 d e f staff=2 part=\"Klavier\" ped c4/4 d e f");
        let dauer = |v: f64| s.ereignisse().iter().find(|e| e[4] == v).unwrap()[1];
        assert_eq!((dauer(0.0), dauer(4.0)), (1.0, 4.0));
    }

    #[test]
    fn geschriebene_partitur() {
        let text = "key=Eb part=\"Floete\" eb5/4 f g ab | key=C c5/1 | staff=2 part=\"Klarinette\" transpose=-2 \"Eb\" eb4/4 f g g | c4/1 |             staff=3 part=\"Horn\" transpose=-7 bb3/1 | c4/1 | staff=4 part=\"Gitarre\" transpose=-12 c4/1 | c4/1 |";
        let s = neu(text);
        let mut k = s.clone();
        k.umschreiben(true).unwrap();
        // jedes Instrument in seiner Tonart, auch nach dem Wechsel
        assert_eq!((0..4).map(|i| (k.tonart_in(i, 0), k.tonart_in(i, 4 * crate::modell::PPQ))).collect::<Vec<_>>(), vec![(-3, 0), (-1, 2), (-2, 1), (-3, 0)]);
        assert!(k.text().contains("\"F\" f4/4 g4/4 a4/4 a4/4 |") && k.text().contains("f4/1 | g4/1"), "{}", k.text());
        assert_eq!(k.ereignisse(), s.ereignisse());
        assert_eq!(neu(&k.text()).text(), k.text());
        // im Satz braucht keine Note ein Vorzeichen, die es klingend nicht braucht
        let zeichen = |s: &Stueck| { let mut t = satz::teile(s); satz::vorzeichen(s, &mut t); t.iter().flat_map(|t| &t.koepfe).filter(|k| k.vorzeichen.is_some()).count() };
        assert_eq!((zeichen(&s), zeichen(&k)), (0, 0));
        // die Einzelstimme ist dieselbe, aus beiden
        for i in 0..4 { assert_eq!(k.einzelstimme(i).unwrap().text(), s.einzelstimme(i).unwrap().text(), "{}", i); }
        assert_eq!(musicxml::schreiben(&k), musicxml::schreiben(&s));
        // gemeinsam weiter: alles bleibt ein Ganzton hoeher, jede Tonart fuer sich
        let mut h = k.clone();
        h.transponieren(2).unwrap();
        assert_eq!((h.tonart_in(0, 0), h.tonart_in(1, 0), h.tonart_in(2, 0), zeichen(&h)), (-1, 1, 0, 0));
        // eine neue Note schreibt sich nach der Tonart ihres Instruments
        let x = neu("written=on key=Bb part=\"A\" c5/1 | staff=2 part=\"Altsaxofon\" transpose=-9 d5/1 |");
        assert_eq!((x.schreibweise_an(63, 0, 0).alter, x.schreibweise_an(63, 1, 0).alter), (-1, 1));
        k.umschreiben(false).unwrap();
        assert_eq!(k.text(), s.text());
        // gezeichnet: D-Dur (2 Kreuze), beim Wechsel nach G ein Aufloeser und ein Kreuz;
        // um eine Oktave versetzt nichts und dann ein b
        let glyphen = |n: i32| satz::setzen(&neu(&format!("written=on part=\"A\" c5/1 | key=F f5/1 | staff=2 part=\"B\" transpose={} d5/1 | d5/1 |", n)), 80.0).glyphen.len();
        assert_eq!(glyphen(-2), glyphen(-12) + 3);
        // die Taktarten stehen trotzdem untereinander, vorn und beim Wechsel
        let z = satz::setzen(&neu("time=4/4 written=on part=\"A\" c5/1 | key=F time=3/4 f5/2. | staff=2 part=\"B\" transpose=-2 d5/1 | d5/2. |"), 80.0);
        for (c, n) in [('4', 4), ('3', 2)] {
            let x: Vec<f64> = z.glyphen.iter().filter(|g| g[4] == 1.0 && g[0] as u32 == c as u32).map(|g| g[1]).collect();
            assert_eq!(x.iter().filter(|b| x[0] == **b).count(), n, "{:?}", x);
        }
        // steht das anders gestimmte oben, ist key= seine
        let mut o = neu("key=C part=\"Klarinette\" transpose=-2 c5/1 | staff=2 part=\"Floete\" c5/1 |");
        o.umschreiben(true).unwrap();
        assert_eq!((o.tonart, o.tonart_in(1, 0), o.einzelstimme(1).unwrap().tonart), (2, 0, 0));
        // zu hoch geschrieben: es bleibt, wie es war
        let mut f = neu("part=\"X\" transpose=-5 g9/1");
        assert!(f.umschreiben(true).is_err() && !f.geschrieben);
    }

    #[test]
    fn triller_in_der_eigenen_tonart() {
        // die Klarinette liest in D-Dur: ueber dem h liegt cis, klingend h
        let mut s = neu("part=\"Floete\" c5/1 | staff=2 part=\"Klarinette\" transpose=-2 a4/1-tr |");
        let vorher = s.ereignisse();
        s.umschreiben(true).unwrap();
        assert_eq!(s.ereignisse(), vorher);
        assert!(vorher.iter().any(|e| e[2] == 71.0));
    }

    #[test]
    fn transponierende_instrumente() {
        let toene = |s: &Stueck| s.ereignisse().iter().map(|e| e[2] as i32).collect::<Vec<_>>();
        let s = neu("part=\"Floete\" c5/4 d e f | staff=2 part=\"Klarinette\" transpose=-2 c4/4 d e f | staff=3 part=\"Gitarre\" transpose=-12 c4/4 d e f |");
        assert_eq!(neu(&s.text()).text(), s.text());
        // Die Partitur steht klingend, die Gitarre eine Oktave hoeher notiert.
        assert_eq!(toene(&s)[..3], [72, 60, 48]);
        // Der Auszug steht, wie der Spieler liest -- und klingt gleich.
        let k = s.einzelstimme(1).unwrap();
        assert_eq!((k.tonart, k.stimmen[0][0].koepfe[0].ton.midi(), k.geschrieben), (2, 62, true));
        assert_eq!(toene(&k), vec![60, 62, 64, 65]);
        assert_eq!(neu(&k.text()).text(), k.text());
        assert!(k.text().contains(" written=on") && k.text().contains(" transpose=-2"), "{}", k.text());
        // ... auch noch einmal ausgezogen
        assert_eq!(k.einzelstimme(0).unwrap().text(), k.text());
        let g = s.einzelstimme(2).unwrap();
        assert_eq!((g.tonart, g.stimmen[0][0].koepfe[0].ton.midi(), toene(&g)[0]), (0, 60, 48));
        assert!(!s.einzelstimme(0).unwrap().geschrieben);
        // In MusicXML steht jede Stimme geschrieben, gelesen wieder klingend.
        let x = musicxml::schreiben(&s);
        assert!(x.contains("<diatonic>-1</diatonic>\n          <chromatic>-2</chromatic>\n        </transpose>"), "{}", x);
        assert!(x.contains("<octave-change>-1</octave-change>\n        </transpose>") && x.contains("<fifths>2</fifths>"));
        let z = musicxml::alle_lesen(&x).unwrap();
        assert_eq!(z.text(), s.text());
        // Eine einzelne bleibt geschrieben.
        assert_eq!(musicxml::alle_lesen(&musicxml::schreiben(&k)).unwrap().text(), k.text());
        // Bassklarinette: Oktave und Ton
        let b = neu("part=\"B\" transpose=-14 c3/1 |");
        assert!(musicxml::schreiben(&b).contains("<chromatic>-2</chromatic>\n          <octave-change>-1</octave-change>"));
        assert_eq!(b.einzelstimme(0).unwrap().stimmen[0][0].koepfe[0].ton.midi(), 62);
        let mut f = Stueck::neu();
        assert!(f.lesen("transpose=40").unwrap_err().contains("-36 bis 36"));
    }
}
