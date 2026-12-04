//! Ein einzelnes Zeichen im Satz, das keine Note ist -- Stärke, Gabel,
//! Akkordsymbol, Text, Tempo, Wiederholung, Titel: was es im Notentext ist, es
//! ersetzen, verschieben, wegnehmen. Der Satz sagt, wo es steht.

use crate::modell::{Anweisung, Ergebnis, Gabel, Grenze, Stueck, ANGABEN, MAX_STIMMEN, STRICHE};
use std::mem::swap;

/// Was für ein Zeichen. Bei einer Stärke die Stimme im System, bei einer Angabe
/// im Kopf (Titel …) ihre Nummer in `ANGABEN`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Art {
    Staerke(u8), Gabel, Akkord, Oktave, Pedal, Tempo, Ueber, Unter, Figuren, Schluessel,
    // an einer Taktgrenze
    Takt, Tonart, Auf, Zu, Strich, Klammer, Probe, Segno, Coda, ZurCoda, Fine, Sprung,
    Angabe(u8),
}

impl Art {
    /// Steht es an einer Taktgrenze (für alle Systeme)?
    fn grenze(self) -> bool {
        use Art::*;
        matches!(self, Takt | Tonart | Auf | Zu | Strich | Klammer | Probe | Segno | Coda | ZurCoda | Fine | Sprung)
    }
    /// Gehört es zu dem Takt, der hier endet?
    fn davor(self) -> bool { matches!(self, Art::Zu | Art::Strich | Art::ZurCoda | Art::Fine | Art::Sprung) }
}

/// Ein Zeichen: was, in welchem System, an welcher Stelle (Ticks).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Marke { pub art: Art, pub system: usize, pub pos: i64 }

/// Das eine Zeichen aus einer Anweisung nehmen.
fn aus_anweisung(a: &mut Anweisung, art: Art) -> Anweisung {
    let mut n = Anweisung::default();
    match art {
        Art::Gabel => swap(&mut a.gabel, &mut n.gabel),
        Art::Akkord => swap(&mut a.akkord, &mut n.akkord),
        Art::Oktave => swap(&mut a.oktave, &mut n.oktave),
        Art::Pedal => swap(&mut a.pedal, &mut n.pedal),
        Art::Tempo => swap(&mut a.tempo, &mut n.tempo),
        Art::Ueber => swap(&mut a.ueber, &mut n.ueber),
        Art::Unter => swap(&mut a.unter, &mut n.unter),
        Art::Figuren => swap(&mut a.figuren, &mut n.figuren),
        _ => {}
    }
    n
}

fn aus_grenze(g: &mut Grenze, art: Art) -> Grenze {
    let mut n = Grenze::default();
    match art {
        Art::Takt => { swap(&mut g.takt, &mut n.takt); swap(&mut g.taktbild, &mut n.taktbild); }
        Art::Tonart => swap(&mut g.tonart, &mut n.tonart),
        Art::Auf => swap(&mut g.auf, &mut n.auf),
        Art::Zu => { swap(&mut g.zu, &mut n.zu); swap(&mut g.mal, &mut n.mal); }
        Art::Strich => swap(&mut g.strich, &mut n.strich),
        Art::Klammer => swap(&mut g.volta, &mut n.volta),
        Art::Probe => swap(&mut g.probe, &mut n.probe),
        Art::Segno => swap(&mut g.segno, &mut n.segno),
        Art::Coda => swap(&mut g.coda, &mut n.coda),
        Art::ZurCoda => swap(&mut g.zur_coda, &mut n.zur_coda),
        Art::Fine => swap(&mut g.fine, &mut n.fine),
        Art::Sprung => swap(&mut g.sprung, &mut n.sprung),
        _ => {}
    }
    n
}

impl Stueck {
    /// Das Zeichen herausnehmen; es kommt als Notentext zurück, leer: es steht
    /// keins da.
    fn zeichen_nehmen(&mut self, m: Marke) -> String {
        let k = (m.system, m.pos);
        match m.art {
            Art::Angabe(i) => {
                let t = std::mem::take(&mut self.angaben[i as usize]);
                if t.is_empty() { t } else { format!("{}={}", ANGABEN[i as usize], crate::modell::text_schreiben(&t)) }
            }
            Art::Staerke(v) => {
                let v = m.system * MAX_STIMMEN + v as usize;
                let Some((_, i)) = self.beginnende(m.system, m.pos).into_iter().find(|b| b.0 == v) else { return String::new() };
                self.stimmen[v][i].staerke.take().map(|s| format!("!{}", crate::modell::staerke_name(s))).unwrap_or_default()
            }
            Art::Schluessel => self.schluessel_wechsel.remove(&k).map(|s| format!("clef={}", s.name())).unwrap_or_default(),
            Art::Tempo if m.pos == 0 => format!("tempo={}", self.tempo.text()),
            a if a.grenze() => {
                let Some(g) = self.grenzen.get_mut(&m.pos) else { return String::new() };
                let mut nur = Stueck::neu();
                nur.grenzen.insert(m.pos, aus_grenze(g, a));
                if *g == Grenze::default() { self.grenzen.remove(&m.pos); }
                let t = nur.grenze_text(m.pos, true);
                // (ein einfacher Taktstrich steht überall)
                let t = t.trim();
                t.strip_prefix('|').filter(|r| r.is_empty() || r.starts_with(' ')).unwrap_or(t).trim().to_string()
            }
            a => {
                let Some(an) = self.anweisungen.get_mut(&k) else { return String::new() };
                let t = aus_anweisung(an, a).text("");
                if *an == Anweisung::default() { self.anweisungen.remove(&k); }
                t.trim().to_string()
            }
        }
    }

    /// Das Zeichen als Notentext: `!f`, `"Am"`, `above="rit."`, `title="Lied"`.
    pub fn zeichen_text(&self, m: Marke) -> String { self.clone().zeichen_nehmen(m) }

    /// Bis wohin ein Zeichen reicht (Gabel, Oktavierung, Pedal, Text mit
    /// Linie), sonst sein Anfang.
    pub fn zeichen_ende(&self, m: Marke) -> i64 {
        let s = m.system;
        let bis = match m.art {
            Art::Gabel => self.gabeln(s).iter().find(|g| g.von == m.pos).map(|g| g.bis),
            Art::Oktave => self.oktaven(s).iter().find(|o| o.0 == m.pos).map(|o| o.1),
            Art::Pedal => self.pedale(s).iter().find(|p| p.0 == m.pos).map(|p| p.1),
            Art::Ueber | Art::Unter => self.strichlinien(s, m.art == Art::Ueber).iter().find(|l| l.0 == m.pos).map(|l| l.1),
            _ => None,
        };
        bis.unwrap_or(m.pos)
    }

    /// Was nur sein Ende ist (`!end`, `loco`, `pedoff`, `above=end`): ob es bei
    /// `pos` steht.
    fn nur_ende(&self, art: Art, s: usize, pos: i64) -> bool {
        let Some(a) = self.anweisungen.get(&(s, pos)) else { return false };
        match art {
            Art::Gabel => a.gabel == Some(Gabel::Ende),
            Art::Oktave => a.oktave == Some(0),
            Art::Pedal => a.pedal == Some(false),
            Art::Ueber => a.ueber.as_deref() == Some(STRICHE),
            Art::Unter => a.unter.as_deref() == Some(STRICHE),
            _ => false,
        }
    }

    /// Bei `pos` steht danach, was in `ohne` dort steht, und `text`. Eine Stärke
    /// in `text` bekommt die Stimme `v`, die der anderen bleiben.
    fn dazu_setzen(&mut self, ohne: &Stueck, s: usize, pos: i64, v: usize, text: &str) -> Ergebnis<()> {
        let mut leise = ohne.clone();
        let mut alt = Vec::new();
        for (v, k) in ohne.beginnende(s, pos) { alt.push((v, leise.stimmen[v][k].staerke.take())); }
        let rest = leise.angaben_an(s, pos);
        self.angaben_setzen(s, pos, &format!("{} {}", rest, text))?;
        let beginnt = self.beginnende(s, pos);
        let neu = beginnt.first().and_then(|&(v, k)| self.stimmen[v][k].staerke);
        for &(w, k) in &beginnt { self.stimmen[w][k].staerke = alt.iter().find(|a| a.0 == w).and_then(|a| a.1); }
        if neu.is_some() {
            let &(v, k) = beginnt.iter().find(|b| b.0 == s * MAX_STIMMEN + v).unwrap_or(&beginnt[0]);
            self.stimmen[v][k].staerke = neu;
        }
        Ok(())
    }

    /// Das Zeichen durch `text` ersetzen; leer: es kommt weg, samt seinem Ende.
    pub fn zeichen_setzen(&mut self, m: Marke, text: &str) -> Ergebnis<()> {
        let mut n = self.clone();
        let bis = n.zeichen_ende(m);
        if n.zeichen_nehmen(m).is_empty() { return Err("das Zeichen steht nicht im Stueck".into()); }
        let leer = text.trim().is_empty();
        if let Art::Angabe(i) = m.art {
            let mut neu = Stueck::neu();
            neu.lesen(text)?;
            n.angaben[i as usize] = std::mem::take(&mut neu.angaben[i as usize]);
            if n.angaben[i as usize].is_empty() != leer || neu.text() != Stueck::neu().text() {
                return Err(format!("'{}' -- erwartet {}=\"...\"", text, ANGABEN[i as usize]));
            }
            *self = n;
            return Ok(());
        }
        if m.art == Art::Tempo && m.pos == 0 && leer {
            // (es steht nur da, wenn es einen Notenwert nennt oder später eins folgt)
            n.tempo = n.tempo.viertel().into();
            if n.tempo_zeigen() { return Err("das erste Tempo steht da, solange spaeter ein anderes kommt".into()); }
            *self = n;
            return Ok(());
        }
        let v = if let Art::Staerke(v) = m.art { v as usize } else { 0 };
        // (vom alten Stand aus: ein anderer Takt ordnet die Takte danach)
        let ohne = std::mem::replace(&mut n, self.clone());
        n.dazu_setzen(&ohne, m.system, m.pos, v, text)?;
        if n.zeichen_text(m).is_empty() {
            if bis > m.pos && n.nur_ende(m.art, m.system, bis) { n.zeichen_nehmen(Marke { pos: bis, ..m }); }
            // die Klammer einer Wiederholung bis zu ihrem Haken
            let haken = n.grenzen.range_mut(m.pos + 1..).find(|g| g.1.zu || g.1.volta_zu || g.1.volta.is_some()).filter(|_| m.art == Art::Klammer);
            if let Some((_, g)) = haken { g.volta_zu = false; }
            n.grenzen.retain(|_, g| *g != Grenze::default());
        }
        *self = n;
        Ok(())
    }

    /// Das Zeichen an eine andere Stelle: was am Taktstrich steht, an den
    /// nächsten. Was reicht (eine Gabel …), reicht danach bis `bis`, ohne
    /// bleibt ein eigenes Ende gleich weit weg.
    pub fn zeichen_schieben(&mut self, m: Marke, system: usize, pos: i64, bis: Option<i64>) -> Ergebnis<Marke> {
        let text = self.zeichen_text(m);
        if matches!(m.art, Art::Angabe(_)) || m.art == Art::Tempo && m.pos == 0 { return Err(format!("{} hat seinen festen Platz", text)); }
        let alt = self.zeichen_ende(m);
        let laenge = if alt > m.pos && self.nur_ende(m.art, m.system, alt) { Some(alt - m.pos) } else { None };
        let mut n = self.clone();
        n.zeichen_setzen(m, "")?;
        let mut neu = Marke { system: if m.art == Art::Tempo { 0 } else { system }, pos, ..m };
        if m.art.grenze() {
            let t = n.takt_an(pos);
            neu.pos = if 2 * (pos - t.start) < t.laenge { t.start } else { t.ende() };
            if m.art.davor() && neu.pos == 0 { neu.pos = n.takt_an(0).ende(); }
            if !m.art.davor() && neu.pos >= n.laenge() { neu.pos = n.takt_an(n.laenge() - 1).start; }
            neu.system = 0;
        }
        let mut v = if let Art::Staerke(v) = m.art { v as usize } else { 0 };
        let da = n.beginnende(neu.system, neu.pos);
        if matches!(m.art, Art::Staerke(_)) && !da.iter().any(|b| b.0 % MAX_STIMMEN == v) {
            v = da.first().map_or(v, |b| b.0 % MAX_STIMMEN);
            neu.art = Art::Staerke(v as u8);
        }
        let ohne = n.clone();
        n.dazu_setzen(&ohne, neu.system, neu.pos, v, &text)?;
        if let Some(e) = bis.or(laenge.map(|l| neu.pos + l)).filter(|&e| e > neu.pos && e < n.laenge()) {
            let wort = match m.art { Art::Gabel => "!end", Art::Oktave => "loco", Art::Pedal => "pedoff", Art::Ueber => "above=end", Art::Unter => "below=end", _ => "" };
            // (endet es vorher von selbst, braucht es kein Ende)
            if !wort.is_empty() && n.zeichen_ende(neu) > e {
                let ohne = n.clone();
                n.dazu_setzen(&ohne, neu.system, e, 0, wort)?;
            }
        }
        *self = n;
        Ok(neu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::PPQ;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    /// Das Zeichen mit diesem Notentext im Satz.
    fn finden(s: &Stueck, text: &str) -> Marke {
        let z = crate::satz::setzen(s, 200.0).zeichen;
        z.iter().map(|z| z.0).find(|&m| s.zeichen_text(m) == text)
            .unwrap_or_else(|| panic!("{} in {:?}", text, z.iter().map(|z| s.zeichen_text(z.0)).collect::<Vec<_>>()))
    }

    const LIED: &str = "title=\"Lied\" composer=\"Wer\" copyright=\"Frei\" tempo=4=90 !p \"Am7\" c5/4 !cresc d e !end f | \
        mark=\"B\" segno above=\"rit. ---\" g/2 above=end a | key=G clef=alto fig=\"6 4\" ped b4/2 pedoff c5 || \
        [1 8va c6/1 loco :| x3 [2 below=\"dolce\" !dim. d5/2 !end e | tocoda tempo=60 time=3/4 coda f#/2. | g/2. ds | |: a/2. | b/2. |final c/2. |";

    /// Jedes Zeichen steht als es selbst im Satz, jedes lässt sich wegnehmen,
    /// und mehr als es geht dabei nicht.
    #[test]
    fn jedes_zeichen_fuer_sich() {
        let s = stueck(LIED);
        for (text, ende) in [("title=\"Lied\"", ""), ("composer=\"Wer\"", ""), ("copyright=\"Frei\"", ""), ("!p", ""), ("\"Am7\"", ""),
            ("!cresc", " !end"), ("mark=\"B\"", ""), ("segno", ""), ("above=\"rit. ---\"", " above=end"), ("key=G", ""), ("clef=alto", ""),
            ("fig=\"6 4\"", ""), ("ped", " pedoff"), ("||", ""), ("[1", ""), ("8va", " loco"), ("below=\"dolce\"", ""), ("!dim.", " !end"),
            ("tocoda", ""), ("tempo=60", ""), ("coda", ""), ("ds", ""), ("|:", ""), ("|final", "")] {
            let m = finden(&s, text);
            let mut n = s.clone();
            // ohne die 1. Klammer beginnt keine zweite, ohne Segno kein D.S.
            match n.zeichen_setzen(m, "") {
                Err(e) => { assert!(["[1", "segno", "coda", "tocoda"].contains(&text), "{}: {}", text, e); continue; }
                Ok(()) => {}
            }
            assert_eq!(n.zeichen_text(m), "", "{}", text);
            let worte = |t: &Stueck| { let mut w: Vec<String> = t.text().split_whitespace().map(String::from).collect(); w.retain(|w| w != "|"); w };
            let (alt, neu) = (worte(&s), worte(&n));
            let mehr: Vec<&String> = alt.iter().filter(|w| alt.iter().filter(|x| x == w).count() > neu.iter().filter(|x| x == w).count()).collect();
            let weg = format!("{}{}", text, ende);
            assert!(mehr.iter().all(|w| weg.contains(w.as_str()) || text == "key=G" || text == "|:"), "{}: {:?}", text, mehr);
            assert!(!mehr.is_empty() && (ende.is_empty() || alt.len() - neu.len() >= 2), "{}: {:?}", text, mehr);
        }
        // das erste Tempo bleibt, solange ein anderes folgt
        let mut n = s.clone();
        assert!(n.zeichen_setzen(finden(&s, "tempo=4=90"), "").is_err());
        n.zeichen_setzen(finden(&s, "tempo=4=90"), "tempo=100").unwrap();
        assert_eq!(n.tempo.zahl, 100.0);
    }

    /// Liegen zwei übereinander, ist das kleinere gemeint.
    #[test]
    fn treffen() {
        let mut s = crate::satz::setzen(&stueck("!f c5/1"), 60.0);
        let m = s.zeichen[0].0;
        s.zeichen = vec![(m, [0.0, 0.0, 10.0, 10.0]), (m, [4.0, 4.0, 5.0, 5.0])];
        assert_eq!([s.zeichen_bei(4.5, 4.5), s.zeichen_bei(1.0, 1.0), s.zeichen_bei(20.0, 1.0)], [1, 0, -1]);
    }

    #[test]
    fn ersetzen() {
        let nach = |t: &str, was: &str, neu: &str| { let mut s = stueck(t); let m = finden(&s, was); s.zeichen_setzen(m, neu).unwrap(); s.text() };
        assert_eq!(nach("\"Am\" !f c5/1", "\"Am\"", "\"G7\""), stueck("\"G7\" !f c5/1").text());
        // aus der Gabel wird eine andere, ihr Ende bleibt; aus ihr wird eine Stärke: das Ende geht
        assert_eq!(nach("!cresc c5/2 d/4 !end e", "!cresc", "!dim"), stueck("!dim c5/2 d/4 !end e").text());
        assert_eq!(nach("!cresc c5/2 d/4 !end e", "!cresc", "!f"), stueck("!f c5/2 d/4 e").text());
        assert_eq!(nach("title=\"A\" c5/1", "title=\"A\"", "title=\"B \\\"C\\\"\""), stueck("title=\"B \\\"C\\\"\" c5/1").text());
        assert_eq!(nach("[1 c5/1 ] d/1", "[1", ""), stueck("c5/1 | d/1").text());
        assert_eq!(nach("c5/1 | time=3/4 d/2. | R |", "time=3/4", "").trim_end(), stueck("c5/1 | d/2. r/4 | R |").text().trim_end());
        // die Stärke der anderen Stimme bleibt, wo sie ist
        let zwei = "!p c5/1 | voice=2 !f c4/1";
        assert_eq!(nach(zwei, "!f", ""), stueck("!p c5/1 | voice=2 c4/1").text());
        assert_eq!(nach(zwei, "!f", "!mf"), stueck("!p c5/1 | voice=2 !mf c4/1").text());
        assert_eq!(nach(zwei, "!p", ""), stueck("c5/1 | voice=2 !f c4/1").text());
        assert_eq!(nach(&format!("\"Am\" {}", zwei), "\"Am\"", "\"C\""), stueck(&format!("\"C\" {}", zwei)).text());
        let mut s = stueck("title=\"A\" \"Am\" c5/1");
        let (m, t) = (finden(&s, "\"Am\""), finden(&s, "title=\"A\""));
        for (m, was) in [(m, "d5/4"), (t, "c5/4"), (t, "composer=\"B\""), (t, "title=\"B\" !f c5/1")] { assert!(s.zeichen_setzen(m, was).is_err(), "{}", was); }
        s.zeichen_setzen(m, "").unwrap();
        assert!(s.zeichen_setzen(m, "\"C\"").unwrap_err().contains("steht nicht"));
    }

    #[test]
    fn verschieben() {
        let nach = |t: &str, was: &str, s2: usize, b: f64, bis: Option<f64>| {
            let mut s = stueck(t);
            let m = finden(&s, was);
            let n = s.zeichen_schieben(m, s2, (b * PPQ as f64) as i64, bis.map(|b| (b * PPQ as f64) as i64)).unwrap_or_else(|e| panic!("{}: {}", was, e));
            assert_eq!(s.zeichen_text(n), was, "{:?}", n);
            s.text()
        };
        let gleich = |a: String, b: &str| assert_eq!(a, stueck(b).text());
        gleich(nach("\"Am\" c5/4 d e f", "\"Am\"", 0, 2.0, None), "c5/4 d \"Am\" e f");
        gleich(nach("!f c5/4 d e f | staff=2 c4/1", "!f", 1, 0.0, None), "c5/4 d e f | staff=2 !f c4/1");
        // mit eigenem Ende bleibt sie gleich lang, sonst endet sie, wo sie endete
        gleich(nach("!cresc c5/4 d !end e f | g/1", "!cresc", 0, 1.0, None), "c5/4 !cresc d e !end f | g/1");
        gleich(nach("!cresc c5/4 d e !f f", "!cresc", 0, 1.0, None), "c5/4 !cresc d e !f f");
        gleich(nach("!cresc c5/4 d e !f f", "!cresc", 0, 0.0, Some(2.0)), "!cresc c5/4 d !end e !f f");
        gleich(nach("ped c5/4 d e pedoff f", "ped", 0, 1.0, Some(2.0)), "c5/4 ped d pedoff e f");
        gleich(nach("8va c6/4 d loco e5 f", "8va", 0, 0.0, Some(3.0)), "8va c6/4 d e5 loco f");
        gleich(nach("above=\"rit. ---\" c5/4 d above=end e f", "above=\"rit. ---\"", 0, 0.0, Some(3.0)), "above=\"rit. ---\" c5/4 d e above=end f");
        // an den nächsten Taktstrich; was den Takt davor schließt, nicht an den Anfang
        gleich(nach("c5/1 | mark=\"A\" d | e | f", "mark=\"A\"", 0, 9.0, None), "c5/1 | d | mark=\"A\" e | f");
        gleich(nach("c5/1 | mark=\"A\" d | e | f", "mark=\"A\"", 0, 11.0, None), "c5/1 | d | e | mark=\"A\" f");
        // vor der Stärke endet sie von selbst
        gleich(nach("!cresc c5/4 d e !f f", "!cresc", 0, 1.0, Some(3.0)), "c5/4 !cresc d e !f f");
        gleich(nach("c5/1 | d fine | e | f", "fine", 0, 0.5, None), "c5/1 fine | d | e | f");
        gleich(nach("c5/1 | d | key=G e | f", "key=G", 0, 4.0, None), "c5/1 | key=G d | e | f");
        gleich(nach("c5/1 | d :| e | f", ":|", 0, 12.5, None), "c5/1 | d | e :| f");
        // die Stärke der zweiten Stimme bleibt in ihr, wenn dort eine Note beginnt
        gleich(nach("c5/2 d | voice=2 !f c4/2 d", "!f", 0, 2.0, None), "c5/2 d | voice=2 c4/2 !f d");
        gleich(nach("c5/2 d | voice=2 !f c4/1", "!f", 0, 2.0, None), "c5/2 !f d | voice=2 c4/1");
        let mut s = stueck("title=\"A\" !f c5/1 | d/1");
        assert!(s.zeichen_schieben(finden(&s, "title=\"A\""), 0, 0, None).unwrap_err().contains("festen Platz"));
        assert!(s.zeichen_schieben(finden(&s, "!f"), 0, PPQ, None).is_err());
    }

    #[test]
    fn getroffen_wird_das_kleinste() {
        let s = stueck("time=4/4 !cresc c5/4 d e !end f !f g/1 | \"Am\" c5/1 :|");
        for breite in [200.0, 30.0] {
            let z = crate::satz::setzen(&s, breite);
            for (i, (m, r)) in z.zeichen.iter().enumerate() {
                let n = z.zeichen_bei((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
                assert_eq!(z.zeichen[n as usize].0, *m, "{} {:?}", i, r);
                assert!(r[0] > -0.1 && r[2] <= breite + 0.5 && r[3] <= z.hoehe + 0.5);
            }
            assert_eq!(z.zeichen_bei(5.0, z.hoehe + 3.0), -1);
        }
    }
}
