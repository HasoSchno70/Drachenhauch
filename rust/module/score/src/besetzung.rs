//! Die Besetzung ändern: ein Instrument dazunehmen, wegnehmen, verschieben,
//! umbenennen.

use std::collections::BTreeMap;

use crate::modell::{viertel, Anweisung, Ergebnis, Stueck, MAX_STIMMEN, STRICHE};
use crate::partitur::Name;
use crate::takte::pausen;

/// So heißt, wer unter einem anderen steht und keinen Namen hat: ohne einen
/// gehörte sein System zum Instrument darüber.
const OHNE_NAMEN: &str = "Instrument";

impl Stueck {
    /// Nur die genannten Instrumente behalten, in dieser Reihenfolge. Takte,
    /// Tempo und was sonst für alle gilt, bleibt.
    fn instrumente_ordnen(&mut self, folge: &[usize]) {
        let alle = self.instrumente();
        // Zu jedem neuen System sein altes, und zurück.
        let alt: Vec<usize> = folge.iter().flat_map(|&i| alle[i].systeme.clone()).collect();
        let anfang: Vec<usize> = folge.iter().scan(0, |s, &i| { let da = *s; *s += alle[i].systeme.len(); Some(da) }).collect();
        let neu = |s: usize| alt.iter().position(|&a| a == s);
        fn karte<T: Clone>(m: &BTreeMap<usize, T>, neu: impl Fn(usize) -> Option<usize>) -> BTreeMap<usize, T> {
            m.iter().filter_map(|(&s, w)| Some((neu(s)?, w.clone()))).collect()
        }
        let mut n = self.clone();
        n.schluessel = alt.iter().map(|&s| self.schluessel[s]).collect();
        n.schluessel_wechsel = self.schluessel_wechsel.iter().filter_map(|(&(s, p), &k)| Some(((neu(s)?, p), k))).collect();
        (n.versatz, n.programme, n.linien) = (karte(&self.versatz, neu), karte(&self.programme, neu), karte(&self.linien, neu));
        (n.stimmungen, n.namen) = (karte(&self.stimmungen, neu), karte(&self.namen, neu));
        (n.lautstaerken, n.panorama, n.umfaenge) = (karte(&self.lautstaerken, neu), karte(&self.panorama, neu), karte(&self.umfaenge, neu));
        // Tempo und `rit. ---` gelten allen und stehen immer oben.
        let mut oben: BTreeMap<i64, Anweisung> = BTreeMap::new();
        let mut an = self.anweisungen.clone();
        for (&(_, p), a) in an.iter_mut().filter(|a| a.1.tempo.is_some()) {
            let o = oben.entry(p).or_default();
            o.tempo = a.tempo.take();
            o.ueber = a.ueber.take();
        }
        for (von, bis, ..) in self.tempo_linien() {
            for p in [von, bis] {
                let Some(a) = an.get_mut(&(0, p)).filter(|a| p == von || a.ueber.as_deref() == Some(STRICHE)) else { continue };
                if let Some(t) = a.ueber.take() { oben.entry(p).or_default().ueber = Some(t); }
            }
        }
        n.anweisungen = an.into_iter().filter_map(|((s, p), a)| Some(((neu(s)?, p), a))).collect();
        for (p, a) in oben { crate::takte::dazu(n.anweisungen.entry((0, p)).or_default(), a); }
        n.anweisungen.retain(|_, a| *a != Anweisung::default());
        // Geschrieben steht jeder in seiner Tonart; `key=` ist die des obersten.
        n.tonart = self.tonart_in(alt[0], -1);
        for (&p, g) in n.grenzen.iter_mut() { g.tonart = g.tonart.map(|_| self.tonart_in(alt[0], p)); }
        // Die Noten.
        let stimme = |v: usize| neu(v / MAX_STIMMEN).map(|s| s * MAX_STIMMEN + v % MAX_STIMMEN);
        n.stimmen = vec![Vec::new(); alt.len() * MAX_STIMMEN];
        (n.legato, n.kreuz) = (vec![0; n.stimmen.len()], vec![None; n.stimmen.len()]);
        for v in 0..self.stimmen.len() {
            let Some(z) = stimme(v) else { continue };
            n.stimmen[z] = self.stimmen[v].clone();
            for e in n.stimmen[z].iter_mut() { e.kreuz = e.kreuz.and_then(neu); }
            n.legato[z] = self.legato.get(v).copied().unwrap_or(0);
            n.kreuz[z] = self.kreuz.get(v).copied().flatten().and_then(neu);
        }
        n.lied = self.lied.iter().filter_map(|(&(v, st), q)| Some(((stimme(v)?, st), q.clone()))).collect();
        n.stimme = stimme(self.stimme).unwrap_or(0);
        while n.stimmen.len() > 1 && n.stimmen.last().is_some_and(Vec::is_empty) { n.stimmen.pop(); }
        // Das Stück wird nicht kürzer, wenn sein längster Spieler geht.
        let laenge = self.laenge();
        if n.laenge() < laenge { n.pause_bis(0, laenge); }
        for &s in anfang.iter().filter(|s| **s > 0) {
            n.namen.entry(s).or_insert_with(|| Name { name: OHNE_NAMEN.into(), kurz: String::new() });
        }
        // Eine Klammer hält, was von ihr noch nebeneinander steht.
        n.verbund.clear();
        for v in self.verbunde() {
            let mut k = 0;
            while k < folge.len() {
                let lang = folge[k..].iter().take_while(|i| v.contains(i)).count();
                if lang > 1 { n.verbund.insert(anfang[k], lang); }
                k += lang.max(1);
            }
        }
        *self = n;
    }

    /// Die erste Stimme eines Systems bis `bis` mit Pausen füllen.
    fn pause_bis(&mut self, system: usize, bis: i64) {
        let v = system * MAX_STIMMEN;
        if self.stimmen.len() <= v { self.stimmen.resize(v + 1, Vec::new()); }
        let von = self.laenge_von(v);
        let striche: Vec<i64> = self.takte_bis(bis).iter().map(|t| t.start).collect();
        pausen(&mut self.stimmen[v], von, bis, &striche, false);
    }

    /// Ein Instrument aus Notentext vor dem Instrument `stelle` (so viele, wie
    /// es gibt: unten). Ohne Noten schweigt es das ganze Stück.
    pub fn instrument_dazu(&mut self, text: &str, stelle: usize) -> Ergebnis<()> {
        let zahl = self.instrumente().len();
        let mut b = Stueck::neu();
        (b.zaehler, b.nenner, b.taktbild, b.tonart) = (self.zaehler, self.nenner, self.taktbild.clone(), self.tonart);
        (b.grenzen, b.tempo, b.geschrieben) = (self.grenzen.clone(), self.tempo, self.geschrieben);
        b.lesen(text)?;
        if b.instrumente().len() > 1 { return Err(format!("'{}' -- erwartet ein Instrument, nicht mehrere", text)); }
        let laenge = self.laenge();
        let anfaenge = |s: &Stueck| s.takte_bis(laenge).iter().map(|t| t.start).collect::<Vec<_>>();
        if anfaenge(&b) != anfaenge(self) { return Err("das Instrument hat eine andere Taktart als das Stueck".into()); }
        if b.laenge() > laenge && laenge > 0 { return Err(format!("das Instrument ist {} Viertel lang, das Stueck {}", viertel(b.laenge()), viertel(laenge))); }
        for s in 0..b.systeme() { b.pause_bis(s, laenge); }
        let mut name = b.namen.remove(&0).unwrap_or_default();
        if name.name.is_empty() { name.name = OHNE_NAMEN.into(); }
        let mut n = self.clone();
        n.darunter(b, name)?;
        let mut folge: Vec<usize> = (0..zahl).collect();
        folge.insert(stelle.min(zahl), zahl);
        n.instrumente_ordnen(&folge);
        *self = n;
        Ok(())
    }

    pub fn instrument_weg(&mut self, i: usize) -> Ergebnis<()> {
        let zahl = self.instrumente().len();
        if zahl == 1 { return Err("das letzte Instrument bleibt -- ein Stueck braucht eines".into()); }
        self.instrumente_ordnen(&(0..zahl).filter(|&k| k != i).collect::<Vec<_>>());
        Ok(())
    }

    /// Das Instrument `i` an die Stelle `ziel` rücken.
    pub fn instrument_ruecken(&mut self, i: usize, ziel: usize) {
        let mut folge: Vec<usize> = (0..self.instrumente().len()).collect();
        let k = folge.remove(i);
        folge.insert(ziel, k);
        self.instrumente_ordnen(&folge);
    }

    pub fn instrument_nennen(&mut self, i: usize, name: &str, kurz: &str) -> Ergebnis<()> {
        let s = self.instrumente()[i].systeme.start;
        let n = Name { name: name.trim().into(), kurz: kurz.trim().into() };
        if n.name.is_empty() && (s > 0 || !n.kurz.is_empty()) { return Err("ein leerer Name -- nur das oberste Instrument geht ohne".into()); }
        if n.name.is_empty() { self.namen.remove(&s); } else { self.namen.insert(s, n); }
        Ok(())
    }

    pub fn instrument_klingt_als(&mut self, i: usize, programm: u8) {
        let r = self.instrumente()[i].systeme.clone();
        self.programme.retain(|s, _| !r.contains(s));
        if programm != 1 { self.programme.insert(r.start, programm); }
    }

    /// Lautstärke (0 bis 100) oder Platz (-100 bis 100) eines Instruments.
    pub fn instrument_mischen(&mut self, i: usize, lautstaerke: Option<u8>, panorama: Option<i8>) {
        let r = self.instrumente()[i].systeme.clone();
        if let Some(l) = lautstaerke {
            self.lautstaerken.retain(|s, _| !r.contains(s));
            if l != 100 { self.lautstaerken.insert(r.start, l); }
        }
        if let Some(p) = panorama {
            self.panorama.retain(|s, _| !r.contains(s));
            if p != 0 { self.panorama.insert(r.start, p); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap_or_else(|e| panic!("{}: {}", e, t)); s }

    /// Nach der Änderung steht dasselbe da, als wäre es so geschrieben, und der
    /// Text liest sich wieder so.
    fn wird(t: &str, was: impl FnOnce(&mut Stueck) -> Ergebnis<()>, soll: &str) {
        let mut s = stueck(t);
        was(&mut s).unwrap();
        assert_eq!(s.text(), stueck(soll).text(), "{}", t);
        assert_eq!(stueck(&s.text()).text(), s.text());
    }

    const TRIO: &str = "time=3/4 key=D part=\"Floete\" abbr=\"Fl.\" program=74 d5/4( e f#) | g/2. | \
        staff=2 part=\"Klavier\" !p <d4 f#>/2. | g/2. | voice=2 d4/4 e f# | d/2. | staff=3 clef=bass \"D\" d3/2. | clef=tenor g3/2. | \
        staff=4 part=\"Bass\" program=34 clef=bass d2/2. | g2/2. |";

    #[test]
    fn verschieben() {
        wird(TRIO, |s| { s.instrument_ruecken(2, 0); Ok(()) },
            "time=3/4 key=D clef=bass part=\"Bass\" program=34 d2/2. | g2/2. | staff=2 clef=treble part=\"Floete\" abbr=\"Fl.\" program=74 d5/4( e f#) | g/2. | \
             staff=3 clef=treble part=\"Klavier\" !p <d4 f#>/2. | g/2. | voice=2 d4/4 e f# | d/2. | staff=4 clef=bass \"D\" d3/2. | clef=tenor g3/2. |");
        // hin und zurück ist nichts
        wird(TRIO, |s| { s.instrument_ruecken(0, 2); s.instrument_ruecken(2, 0); Ok(()) }, TRIO);
    }

    #[test]
    fn weg_und_dazu() {
        wird(TRIO, |s| s.instrument_weg(1),
            "time=3/4 key=D part=\"Floete\" abbr=\"Fl.\" program=74 d5/4( e f#) | g/2. | staff=2 part=\"Bass\" program=34 clef=bass d2/2. | g2/2. |");
        wird("c4/1 | d |", |s| s.instrument_dazu("part=\"Cello\" clef=bass program=43", 1), "c4/1 | d | staff=2 part=\"Cello\" program=43 clef=bass r/1 | r |");
        wird("c4/1 | d |", |s| s.instrument_dazu("part=\"Klavier\" e5/1 | staff=2 clef=bass c3/1 | c", 0),
            "part=\"Klavier\" e5/1 | r | staff=2 clef=bass c3/1 | c | staff=3 clef=treble part=\"Instrument\" c4/1 | d |");
        // der Längste geht, die Takte bleiben
        wird("part=\"A\" c4/1 | staff=2 part=\"B\" c4/1 | d | e |", |s| s.instrument_weg(1), "part=\"A\" c4/1 | r | r |");
        let mut s = stueck("c4/1 |");
        assert!(s.instrument_weg(0).unwrap_err().contains("das letzte"));
        assert!(s.instrument_dazu("time=3/4 part=\"X\"", 0).unwrap_err().contains("Taktart"));
        assert!(s.instrument_dazu("part=\"X\" c4/1 | d", 0).unwrap_err().contains("lang"));
        assert!(s.instrument_dazu("part=\"X\" c4/1 | staff=2 part=\"Y\" c4/1", 0).unwrap_err().contains("mehrere"));
        assert_eq!(s.text(), stueck("c4/1 |").text());
    }

    /// Was für alle gilt, bleibt oben; was dem Instrument gehört, geht mit.
    #[test]
    fn tempo_bleibt_oben() {
        let t = "tempo=90 part=\"A\" above=\"solo\" c4/4 above=\"rit. ---\" d e f | tempo=60 above=\"Adagio\" !f g/1 | staff=2 part=\"B\" c4/1 | below=\"dolce\" d |";
        let soll = "tempo=90 part=\"B\" c4/4~ above=\"rit. ---\" c/2. | tempo=60 above=\"Adagio\" below=\"dolce\" d/1 | staff=2 part=\"A\" above=\"solo\" c4/4 d e f | !f g/1 |";
        let (mut s, z) = (stueck(t), stueck(soll));
        s.instrument_ruecken(1, 0);
        assert_eq!(s.anweisungen, z.anweisungen);
        assert_eq!(s.tempi(), stueck(t).tempi());
        assert_eq!(s.instrumente(), z.instrumente());
    }

    #[test]
    fn klammern_und_saiten() {
        wird("group=3 part=\"A\" c4/1 | staff=2 part=\"B\" c4/1 | staff=3 part=\"C\" c4/1 | staff=4 part=\"D\" c4/1 |", |s| { s.instrument_ruecken(3, 2); Ok(()) },
            "group=2 part=\"A\" c4/1 | staff=2 part=\"B\" c4/1 | staff=3 part=\"D\" c4/1 | staff=4 part=\"C\" c4/1 |");
        wird("part=\"A\" c4/1 | staff=2 part=\"G\" tuning=bass clef=bass e2/1 | staff=3 clef=tab r/1 |", |s| s.instrument_weg(0),
            "part=\"G\" tuning=bass clef=bass e2/1 | staff=2 clef=tab r/1 |");
        // eine Stimme, die ins andere System schreibt, zeigt weiter auf das richtige
        wird("part=\"A\" c4/1 | staff=2 part=\"K\" c5/2 cross=3 c4 | staff=3 clef=bass r/1 |", |s| s.instrument_weg(0),
            "part=\"K\" c5/2 cross=2 c4 | staff=2 clef=bass r/1 |");
    }

    /// In einer geschriebenen Partitur hat jeder seine Tonart.
    #[test]
    fn geschrieben_bleibt_die_tonart() {
        let mut s = stueck("written=on key=D part=\"Klar.\" transpose=-2 d5/1 | key=E e | staff=2 part=\"Geige\" c5/1 | d |");
        let spaet = s.laenge() - 1;
        let davor = [s.tonart_in(0, -1), s.tonart_in(1, -1), s.tonart_in(0, spaet), s.tonart_in(1, spaet)];
        s.instrument_ruecken(1, 0);
        assert_eq!([s.tonart_in(1, -1), s.tonart_in(0, -1), s.tonart_in(1, spaet), s.tonart_in(0, spaet)], davor);
    }

    #[test]
    fn name_und_klang() {
        wird(TRIO, |s| { s.instrument_klingt_als(0, 1); s.instrument_klingt_als(1, 7); s.instrument_nennen(1, "Cembalo", "Cemb.") },
            &TRIO.replace(" program=74", "").replace("part=\"Klavier\"", "part=\"Cembalo\" abbr=\"Cemb.\" program=7"));
        // Lautstärke und Platz gehen mit, wenn das Instrument rückt oder ein anderes geht
        let ab = "part=\"A\" volume=50 c4/1 | staff=2 part=\"B\" pan=40 c4/1 |";
        wird(ab, |s| { s.instrument_ruecken(1, 0); Ok(()) }, "part=\"B\" pan=40 c4/1 | staff=2 part=\"A\" volume=50 c4/1 |");
        wird(ab, |s| s.instrument_weg(0), "part=\"B\" pan=40 c4/1 |");
        wird(ab, |s| { s.instrument_mischen(0, Some(100), Some(-100)); s.instrument_mischen(1, Some(0), None); Ok(()) },
            "part=\"A\" pan=-100 c4/1 | staff=2 part=\"B\" volume=0 pan=40 c4/1 |");
        let mut s = stueck("part=\"A\" c4/1 | staff=2 part=\"B\" c4/1 |");
        assert!(s.instrument_nennen(1, " ", "").is_err() && s.instrument_nennen(0, "", "").is_ok());
        assert_eq!(s.instrumente().len(), 2);
    }
}
