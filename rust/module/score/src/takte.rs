//! Takte einfügen, löschen und kopieren. Alle drei setzen das Stück aus
//! Teilen neu zusammen (`ordnen`): was an einem Takt hängt -- Wechsel,
//! Wiederholungen, Akkordsymbole, Bögen -- zieht mit ihm um, und was vor dem
//! Schnitt galt (Takt- und Tonart, Schlüssel, Tempo), gilt danach weiter.

use crate::modell::{zahl, Anweisung, Element, Ergebnis, Gabel, Grenze, Schluessel, Stueck, AM_ENDE, AN_ALLEN, GANZE, MAX_STIMMEN, STRICHE};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Art { Original, Kopie, Leer }

/// Ein Teil des neuen Stücks: die Ticks `von` bis `bis` des alten (bei
/// `Leer` nur ihre Länge).
#[derive(Clone, Copy, Debug)]
struct Teil { von: i64, bis: i64, art: Art }

/// Was an einer Stelle zu Ende geht, und was dort beginnt.
fn teilen(a: &Anweisung) -> (Anweisung, Anweisung) {
    let strich = |t: &Option<String>| t.clone().filter(|t| t == STRICHE);
    let ende = Anweisung { gabel: a.gabel.filter(|g| *g == Gabel::Ende), oktave: a.oktave.filter(|o| *o == 0), pedal: a.pedal.filter(|p| !p),
                           ueber: strich(&a.ueber), unter: strich(&a.unter), ..Default::default() };
    let mut anfang = a.clone();
    if ende.gabel.is_some() { anfang.gabel = None; }
    if ende.oktave.is_some() { anfang.oktave = None; }
    if ende.pedal.is_some() { anfang.pedal = None; }
    if ende.ueber.is_some() { anfang.ueber = None; }
    if ende.unter.is_some() { anfang.unter = None; }
    (ende, anfang)
}

/// Was `neu` sagt, steht danach in `a`.
pub(crate) fn dazu(a: &mut Anweisung, neu: Anweisung) {
    let alt = std::mem::replace(a, neu);
    a.akkord = a.akkord.take().or(alt.akkord);
    a.gabel = a.gabel.or(alt.gabel);
    a.oktave = a.oktave.or(alt.oktave);
    a.pedal = a.pedal.or(alt.pedal);
    a.tempo = a.tempo.or(alt.tempo);
    a.ueber = a.ueber.take().or(alt.ueber);
    a.unter = a.unter.take().or(alt.unter);
    a.figuren = a.figuren.take().or(alt.figuren);
}

/// Pausen von `von` bis `bis`, an den Taktstrichen geteilt.
pub(crate) fn pausen(s: &mut Vec<Element>, von: i64, bis: i64, striche: &[i64], unsichtbar: bool) {
    let mut p = von;
    while p < bis {
        let n = striche.iter().copied().find(|t| *t > p).unwrap_or(bis).min(bis);
        let mut e = Element::neu(vec![], n - p);
        e.unsichtbar = unsichtbar;
        s.push(e);
        p = n;
    }
}

/// Nur die Legatobögen behalten, die ganz in den Elementen liegen.
pub(crate) fn innere_boegen(e: &mut [Element]) {
    let mut offen: Vec<usize> = Vec::new();
    for i in 0..e.len() {
        e[i].legato_zu = e[i].legato_zu.min(offen.len() as u8);
        offen.truncate(offen.len() - e[i].legato_zu as usize);
        for _ in 0..e[i].legato_auf { offen.push(i); }
    }
    for i in offen { e[i].legato_auf -= 1; }
}

impl Stueck {
    /// Wo die Takte beginnen, und am Schluss, wo der letzte endet.
    pub fn taktanfaenge(&self) -> Vec<i64> {
        let t = self.takte_bis(self.laenge());
        t.iter().map(|t| t.start).chain(t.last().map(|t| t.ende())).collect()
    }

    /// Takte `m` bis `m + n` (ohne den) als Ticks.
    fn taktbereich(&self, m: i64, n: i64) -> Ergebnis<(i64, i64)> {
        let t = self.taktanfaenge();
        let alle = t.len() as i64 - 1;
        if !(0..alle).contains(&m) { return Err(format!("measure {} -- erwartet 0 bis {}", m, alle - 1)); }
        if n < 1 || m + n > alle { return Err(format!("count {} -- ab Takt {} sind es 1 bis {}", n, m, alle - m)); }
        Ok((t[m as usize], t[(m + n) as usize]))
    }

    /// Wohin: vor Takt `m`, oder (die Zahl der Takte) hinter den letzten.
    pub fn taktstelle(&self, m: i64, name: &str) -> Ergebnis<i64> {
        let t = self.taktanfaenge();
        usize::try_from(m).ok().and_then(|m| t.get(m).copied()).ok_or_else(|| format!("{} {} -- erwartet 0 bis {} (hinter dem letzten Takt)", name, m, t.len() - 1))
    }

    /// `n` leere Takte vor dem Takt `m`, in der Taktart davor.
    pub fn takte_einfuegen(&mut self, m: i64, n: i64) -> Ergebnis<()> {
        if !(1..=1000).contains(&n) { return Err(format!("count {} -- erwartet 1 bis 1000", n)); }
        let (leer, pos) = (self.leer(), self.taktstelle(m, "measure")?);
        self.schluss_festhalten();
        let (z, nenner) = self.taktart_an((pos - 1).max(0));
        let neu = Teil { von: 0, bis: n * GANZE * z / nenner, art: Art::Leer };
        let ende = self.ende();
        if leer { self.ordnen(&[neu]); } else { self.ordnen(&[Teil { von: 0, bis: pos, art: Art::Original }, neu, Teil { von: pos, bis: ende, art: Art::Original }]); }
        Ok(())
    }

    /// `n` Takte ab `m` vor den Takt `ziel` kopieren: ihre Noten und was an
    /// ihnen steht, ohne Wiederholungen und Sprünge, in der Tonart am Ziel.
    pub fn takte_kopieren(&mut self, m: i64, ziel: i64, n: i64) -> Ergebnis<()> {
        let ((von, bis), pos) = (self.taktbereich(m, n)?, self.taktstelle(ziel, "target")?);
        if self.laenge() + bis - von > 4000 * GANZE { return Err(format!("das Stueck waere {} Schlaege lang", zahl((self.laenge() + bis - von) as f64 / crate::modell::PPQ as f64))); }
        self.schluss_festhalten();
        let ende = self.ende();
        self.ordnen(&[Teil { von: 0, bis: pos, art: Art::Original }, Teil { von, bis, art: Art::Kopie }, Teil { von: pos, bis: ende, art: Art::Original }]);
        Ok(())
    }

    /// `n` Takte ab `m` löschen.
    pub fn takte_loeschen(&mut self, m: i64, n: i64) -> Ergebnis<()> {
        let (a, b) = self.taktbereich(m, n)?;
        self.schluss_festhalten();
        // Wiederholungszeichen, deren Gegenstück stehen bleibt, rücken an den
        // Schnitt; eine Klammer und die Ziele der Sprünge ebenso.
        let mut offen = Grenze::default();
        for (&p, g) in self.grenzen.range(a..=b) {
            if p > a {
                if g.zu && offen.auf { offen.auf = false; } else if g.zu { (offen.zu, offen.mal) = (true, g.mal); }
                if g.zu || g.volta_zu { offen.volta = None; }
            }
            if p < b {
                offen.auf |= g.auf;
                (offen.segno, offen.coda) = (offen.segno || g.segno, offen.coda || g.coda);
                offen.volta = g.volta.or(offen.volta);
            }
        }
        let ende = self.ende();
        for v in 0..self.stimmen.len() {
            self.schneiden(v, a);
            self.schneiden(v, b);
            // Die letzte Stärke darin gilt für die nächste Note weiter.
            let (mut p, mut staerke) = (0, None);
            for e in self.stimmen[v].iter_mut() {
                if p >= b { e.staerke = e.staerke.or(staerke); break; }
                if p >= a { staerke = e.staerke.or(staerke); }
                p += e.dauer;
            }
        }
        self.ordnen(&[Teil { von: 0, bis: a, art: Art::Original }, Teil { von: b, bis: ende, art: Art::Original }]);
        if self.leer() { return Ok(()); }
        let g = self.grenzen.entry(a).or_default();
        g.auf |= offen.auf && b < ende;
        if a > 0 && offen.zu { (g.zu, g.mal) = (true, offen.mal); }
        if b < ende {
            g.volta = g.volta.or(offen.volta);
            (g.segno, g.coda) = (g.segno || offen.segno, g.coda || offen.coda);
        }
        self.grenzen.retain(|_, g| *g != Grenze::default());
        Ok(())
    }

    /// Wo der letzte Takt endet.
    fn ende(&self) -> i64 { *self.taktanfaenge().last().unwrap() }

    /// Nach einem Auftakt ist der letzte Takt von selbst kürzer; ist er gleich
    /// nicht mehr der letzte, muss es dastehen.
    fn schluss_festhalten(&mut self) {
        let t = *self.takte_bis(self.laenge()).last().unwrap();
        if t.laenge < self.takt_an(t.start).laenge { self.grenzen.entry(t.start).or_default().kurz = Some(t.laenge); }
    }

    /// Ein Element, das über `t` reicht, dort teilen.
    pub(crate) fn schneiden(&mut self, v: usize, t: i64) {
        let mut p = 0;
        let Some(k) = self.stimmen[v].iter().position(|e| { p += e.dauer; p > t }) else { return };
        let vorn = t - (p - self.stimmen[v][k].dauer);
        if vorn == 0 { return; }
        self.umbauen(v, |s| {
            let n = s.len();
            let mut hinten = Element::neu(s[k].koepfe.clone(), s[k].dauer - vorn);
            (hinten.artikel, hinten.unsichtbar, hinten.kreuz) = (s[k].artikel & (AN_ALLEN | AM_ENDE), s[k].unsichtbar, s[k].kreuz);
            s[k].dauer = vorn;
            s[k].artikel &= !AM_ENDE;
            for h in s[k].koepfe.iter_mut() { h.bogen = true; }
            s.insert(k + 1, hinten);
            (0..n).map(|i| Some(if i <= k { i } else { i + 1 })).collect()
        });
    }

    /// Ein `sim` an der Stelle `t` ausschreiben (sein Takt davor bleibt nicht).
    pub(crate) fn sim_ausschreiben(&mut self, v: usize, t: i64) {
        let mut p = 0;
        let Some(k) = self.stimmen[v].iter().position(|e| { p += e.dauer; p > t }) else { return };
        let e = &self.stimmen[v][k];
        if p - e.dauer != t || !self.wie_davor(t, e) { return; }
        let mut q = 0;
        let mut takt: Vec<Element> = self.ausgeschrieben(v).into_iter().filter(|e| { q += e.dauer; q > t && q <= p }).collect();
        self.gruppen = takt.iter().filter_map(|e| e.tuole).map(|t| t.gruppe.max(t.ganze())).max().unwrap_or(0).max(self.gruppen);
        innere_boegen(&mut takt);
        self.stimmen[v].splice(k..=k, takt);
    }

    /// Das Stück aus Teilen neu zusammensetzen.
    fn ordnen(&mut self, teile: &[Teil]) {
        let teile: Vec<Teil> = teile.iter().copied().filter(|t| t.bis > t.von).collect();
        for t in teile.iter().filter(|t| t.art != Art::Leer) {
            for v in 0..self.stimmen.len() {
                for p in [t.von, t.bis] {
                    self.schneiden(v, p);
                    self.sim_ausschreiben(v, p);
                }
            }
        }
        let mut neu = self.clone();
        neu.stimmen.clear();
        (neu.grenzen, neu.anweisungen, neu.schluessel_wechsel) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let mut ab = Vec::new();
        let mut o = 0;
        for t in &teile {
            ab.push(o);
            if t.art != Art::Leer { self.zeichen_uebernehmen(&mut neu, *t, o); }
            o += t.bis - t.von;
        }
        // (ein Wechsel zu dem, was an der neuen Stelle schon gilt, ist keiner)
        let mut tonart = neu.tonart;
        for g in neu.grenzen.values_mut() {
            if g.tonart == Some(tonart) { g.tonart = None; }
            tonart = g.tonart.unwrap_or(tonart);
        }
        let mut tempo = neu.tempo;
        for (_, a) in neu.anweisungen.range_mut((0, 0)..(1, 0)) {
            if a.tempo.is_some_and(|t| t.gleich(tempo)) { a.tempo = None; }
            tempo = a.tempo.unwrap_or(tempo);
        }
        let mut davor: Option<(usize, Schluessel)> = None;
        let erste = neu.schluessel.clone();
        neu.schluessel_wechsel.retain(|&(s, _), k| {
            let alt = davor.filter(|d| d.0 == s).map(|d| d.1).unwrap_or(erste[s]);
            davor = Some((s, *k));
            *k != alt
        });
        neu.grenzen.retain(|_, g| *g != Grenze::default());
        neu.anweisungen.retain(|_, a| *a != Anweisung::default());
        let striche: Vec<i64> = neu.takte_bis(o).iter().map(|t| t.start).chain([o]).collect();
        let leer = self.leer();
        let gruppen = self.gruppen + 1;
        for v in 0..self.stimmen.len() {
            let unsichtbar = v % MAX_STIMMEN != 0;
            let mut boegen: Vec<(usize, u8, u8)> = Vec::new();
            self.umbauen(v, |s| {
                let alt = std::mem::take(s);
                let mut karte = vec![None; alt.len()];
                let mut lang = 0;
                for (t, &o) in teile.iter().zip(&ab) {
                    if t.art == Art::Leer {
                        // Wer bis hierher spielt, pausiert; wer schon fertig ist, nicht.
                        let davor = striche.iter().rev().find(|p| **p < o).copied().unwrap_or(-1);
                        if if alt.is_empty() { leer && !unsichtbar } else { lang > davor } {
                            pausen(s, lang, o + t.bis - t.von, &striche, unsichtbar);
                            lang = o + t.bis - t.von;
                        }
                        continue;
                    }
                    let mut p = 0;
                    let drin: Vec<usize> = (0..alt.len()).filter(|&i| { p += alt[i].dauer; p > t.von && p <= t.bis }).collect();
                    if drin.is_empty() { continue; }
                    pausen(s, lang, o, &striche, unsichtbar);
                    let start = s.len();
                    for i in drin {
                        if t.art == Art::Original { karte[i] = Some(s.len()); }
                        s.push(alt[i].clone());
                    }
                    if t.art == Art::Kopie {
                        innere_boegen(&mut s[start..]);
                        for (i, e) in s.iter_mut().enumerate().skip(start) {
                            if let Some(t) = e.tuole.as_mut() { t.umnummern(|g| g + gruppen); }
                            boegen.push((i, e.legato_auf, e.legato_zu));
                        }
                    }
                    lang = o + s[start..].iter().map(|e| e.dauer).sum::<i64>();
                }
                // Haltebögen, deren Ziel nicht mehr folgt
                for i in 1..s.len() {
                    let (a, b) = s.split_at_mut(i);
                    for k in a[i - 1].koepfe.iter_mut().filter(|k| k.bogen) { k.bogen = b[0].koepfe.iter().any(|z| z.ton.klang() == k.ton.klang()); }
                }
                karte
            });
            for (i, auf, zu) in boegen { (self.stimmen[v][i].legato_auf, self.stimmen[v][i].legato_zu) = (auf, zu); }
        }
        // Die Triolen neu zählen: die der Kopien liefen sonst davon.
        let mut nummern = BTreeMap::new();
        for t in self.stimmen.iter_mut().flatten().filter_map(|e| e.tuole.as_mut()) {
            t.umnummern(|g| { let n = nummern.len() as u32 + 1; *nummern.entry(g).or_insert(n) });
        }
        self.gruppen = nummern.len() as u32;
        (self.zaehler, self.nenner, self.taktbild, self.tonart, self.tempo) = (neu.zaehler, neu.nenner, neu.taktbild, neu.tonart, neu.tempo);
        (self.grenzen, self.anweisungen, self.schluessel, self.schluessel_wechsel) = (neu.grenzen, neu.anweisungen, neu.schluessel, neu.schluessel_wechsel);
        let t = *self.takte_bis(self.laenge()).last().unwrap();
        let voll = { let (z, n) = self.taktart_an(t.start); GANZE * z / n };
        let auftakt = self.auftakt();
        if let Some(g) = self.grenzen.get_mut(&t.start).filter(|g| t.start > 0 && g.kurz == Some(voll - auftakt)) { g.kurz = None; }
    }

    /// Was über den Noten eines Teils gilt und steht, nach `neu` ab `o`.
    fn zeichen_uebernehmen(&self, neu: &mut Stueck, Teil { von, bis, art }: Teil, o: i64) {
        let kopie = art == Art::Kopie;
        let (takt, bild) = (self.taktart_an(von), self.taktbild_an(von).clone());
        if o == 0 {
            (neu.zaehler, neu.nenner, neu.taktbild) = (takt.0, takt.1, bild);
        } else if neu.taktart_an(o) != takt {
            let g = neu.grenzen.entry(o).or_default();
            (g.takt, g.taktbild) = (Some(takt), bild);
        }
        if !kopie {
            let t = self.tonart_an(von);
            if o == 0 { neu.tonart = t; } else if neu.tonart_an(o) != t { neu.grenzen.entry(o).or_default().tonart = Some(t); }
            let _ = neu.tempo_ab(o, self.tempo_an(von));
        }
        for s in 0..self.systeme() {
            let k = self.schluessel_an(s, von);
            if !kopie {
                if o == 0 { neu.schluessel[s] = k; } else if neu.schluessel_an(s, o) != k { neu.schluessel_wechsel.insert((s, o), k); }
            }
            for (&(_, p), &k) in self.schluessel_wechsel.range((s, von + 1)..(s, bis)) { neu.schluessel_wechsel.insert((s, o + p - von), k); }
            for (&(_, p), a) in self.anweisungen.range((s, von)..=(s, bis)) {
                let (ende, mut anfang) = teilen(a);
                if p == von { (anfang.tempo, anfang.oktave) = (None, None); }
                let a = neu.anweisung(s, o + p - von);
                if p > von { dazu(a, ende); }
                if p < bis { dazu(a, anfang); }
            }
            let w = self.oktave_an(s, von);
            if neu.oktave_an(s, o) != w { neu.anweisung(s, o).oktave = Some(w); }
        }
        for (&p, g) in self.grenzen.range(von..=bis) {
            let h = neu.grenzen.entry(o + p - von).or_default();
            if p > von {
                h.strich = g.strich;
                if !kopie { (h.zu, h.mal, h.volta_zu, h.zur_coda, h.fine, h.sprung) = (g.zu, g.mal, g.volta_zu, g.zur_coda, g.fine, g.sprung); }
            }
            if p < bis {
                if p > von { (h.takt, h.taktbild, h.tonart) = (g.takt, g.taktbild.clone(), g.tonart); }
                h.kurz = g.kurz;
                if !kopie {
                    (h.auf, h.volta, h.segno, h.coda, h.probe) = (g.auf, g.volta, g.segno, g.coda, g.probe.clone());
                    if o + p > von { h.umbruch = g.umbruch; }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap_or_else(|e| panic!("{}: {}", e, t)); s }

    /// Nach der Änderung steht da, was `soll` sagt, und der Text liest sich wieder.
    fn wird(t: &str, was: impl FnOnce(&mut Stueck) -> Ergebnis<()>, soll: &str) {
        let mut s = stueck(t);
        was(&mut s).unwrap();
        assert_eq!(s.text(), stueck(soll).text(), "aus {}", t);
        assert_eq!(stueck(&s.text()).text(), s.text());
    }

    /// Beliebige Folgen: der Text liest sich danach immer wieder.
    #[test]
    fn durcheinander() {
        let stuecke = ["time=3/4 key=G partial=1/4 d5/8 e | |: !mp d4/4 g4/8.( a/16 b/8 c5) | d5/4-> {3 b4/8( c5 b4)} a4/4 | [1 c5/8( e d c b4 a) :| [2 g4/4. fn/8 e d# ] || key=D !cresc e4/8-. g-. b-. d5-. g-> a5 | !end 8va <c#5 f# a>/2 loco <b4 d5 g>/4 | above=\"rit. ---\" f#5/2 |",
            "segno c4/1 | d~ | d( | tocoda time=3/4 clef=bass tempo=90 e/2. | sim | time=common f/1) | ds | coda \"Am\" g | \"C\"@2 a lyrics=\"la le\" | b | c5 |",
            "part=\"A\" voice=1 c5/1 | {trem2 d/1 f } | e/1 | voice=2 c4/1 | R | staff=2 part=\"B\" clef=bass program=41 ped c3/1 | pedoff d | fine e | staff=3 clef=treble {3 c4/4 d e } f/2 |",
            "|: c4/4 d e f :| x3 time=2/4 g/2 |: a | [1,2 b :| [3 c5 ] | mark=\"B\" d |"];
        let mut z = 12345u64;
        let mut zufall = |n: i64| { z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((z >> 33) as i64) % n };
        for t in stuecke {
            for lauf in 0..150 {
                let mut s = stueck(t);
                let mut weg = Vec::new();
                for _ in 0..5 {
                    let takte = s.takte();
                    let (a, b, n) = (zufall(takte + 1), zufall(takte + 1), 1 + zufall(2));
                    let was = zufall(3);
                    let _ = match was { 0 => s.takte_einfuegen(a, n), 1 => s.takte_loeschen(a, n), _ => s.takte_kopieren(a, b, n) };
                    weg.push((was, a, b, n));
                    let text = s.text();
                    let mut r = Stueck::neu();
                    if let Err(e) = r.lesen(&text) { panic!("{} {:?}: {}\n{}", lauf, weg, e, text); }
                    assert_eq!(r.text(), text, "{:?}", weg);
                    s.ereignisse();
                    crate::musicxml::schreiben(&s);
                    if lauf % 15 == 0 { crate::satz::setzen(&s, 60.0); }
                }
            }
        }
    }

    #[test]
    fn einfuegen() {
        wird("c4/1 | d | e |", |s| s.takte_einfuegen(1, 2), "c4/1 | r | r | d | e |");
        wird("c4/1 | d |", |s| s.takte_einfuegen(2, 1), "c4/1 | d | r |");
        wird("c4/1 | d |", |s| s.takte_einfuegen(0, 1), "r/1 | c4 | d |");
        // ein leeres Stueck, ein angefangener Takt, ein Auftakt
        wird("time=3/4", |s| s.takte_einfuegen(1, 2), "time=3/4 r/2. | r/2. |");
        wird("c4/4 d", |s| s.takte_einfuegen(1, 1), "c4/4 d r/2 | r/1 |");
        wird("time=3/4 partial=1/4 c4/4 | d/2. | e/2 |", |s| s.takte_einfuegen(3, 1), "time=3/4 partial=1/4 c4/4 | d/2. | partial=1/2 e/2 | r/2. |");
        wird("time=3/4 partial=1/4 c4/4 | d/2. | e/2 |", |s| s.takte_einfuegen(1, 1), "time=3/4 partial=1/4 c4/4 | r/2. | d/2. | e/2 |");
        // in der Taktart davor; der Wechsel zieht mit seinem Takt um
        wird("c4/1 | time=3/4 key=G \"G\" g/2. | clef=bass tempo=90 a |".replace("tempo=90 a", "tempo=90 a/2.").as_str(), |s| s.takte_einfuegen(1, 1),
            "c4/1 | r | time=3/4 key=G \"G\" g/2. | clef=bass tempo=90 a/2. |");
        // eine zweite Stimme und ein zweites System; wer schon fertig ist, pausiert nicht
        wird("voice=1 c5/1 | d | e | voice=2 c4/1 | d | staff=2 c3 | d | e |", |s| s.takte_einfuegen(1, 1),
            "voice=1 c5/1 | r | d | e | voice=2 c4/1 | s | d | staff=2 c3 | r | d | e |");
        wird("voice=1 c5/1 | d | e | voice=2 c4/1 |", |s| s.takte_einfuegen(2, 1), "voice=1 c5/1 | d | r | e | voice=2 c4/1 |");
        // ein Bogen geht darueber, ein Haltebogen nicht, eine Gabel endet davor
        wird("!cresc c4/1( | !end d~ | d) |", |s| s.takte_einfuegen(2, 1), "!cresc c4/1( | !end d | r | d) |");
        wird("!cresc c4/1 | !end d |", |s| s.takte_einfuegen(1, 1), "!cresc c4/1 | !end r | d |");
        wird("c4/1 | sim |", |s| s.takte_einfuegen(1, 1), "c4/1 | r | c |");
        assert_eq!(stueck("c4/1").takte_einfuegen(2, 1).unwrap_err(), "measure 2 -- erwartet 0 bis 1 (hinter dem letzten Takt)");
        assert!(stueck("c4/1").takte_einfuegen(0, 0).unwrap_err().contains("1 bis 1000"));
        // eine Note ueber den Strich hinaus wird geteilt
        let mut s = stueck("c4/2.");
        s.hinzu(stueck("d4/2").stimmen[0][0].koepfe.clone(), GANZE / 2);
        s.takte_einfuegen(1, 1).unwrap();
        assert_eq!(s.text(), stueck("c4/2. d/4 | r/1 | d/4").text());
    }

    #[test]
    fn loeschen() {
        wird("c4/1 | d | e |", |s| s.takte_loeschen(1, 1), "c4/1 | e |");
        wird("c4/1 | d | e |", |s| s.takte_loeschen(0, 2), "e4/1 |");
        wird("c4/1 | d | e |", |s| s.takte_loeschen(2, 1), "c4/1 | d |");
        wird("key=G c4/1 | d |", |s| s.takte_loeschen(0, 2), "key=G");
        // was darin begann, gilt weiter
        wird("c4/1 | time=3/4 key=G clef=bass tempo=90 !p g3/2. | a/2. |", |s| s.takte_loeschen(1, 1), "c4/1 | time=3/4 key=G clef=bass tempo=90 !p a3/2. |");
        wird("c4/1 | time=3/4 key=G clef=bass tempo=90 !p g3/2. | a/2. |", |s| s.takte_loeschen(0, 2), "time=3/4 key=G clef=bass tempo=90 !p a3/2. |");
        wird("c4/1 | 8va d5 | e | loco f |", |s| s.takte_loeschen(1, 1), "c4/1 | 8va e5 | loco f |");
        // Wiederholungszeichen ohne Gegenstueck ruecken an den Schnitt
        wird("a4/1 |: c4/1 | d | e :| f |", |s| s.takte_loeschen(1, 1), "a4/1 |: d4 | e :| f |");
        wird("a4/1 |: c4/1 | d | e :| f |", |s| s.takte_loeschen(3, 1), "a4/1 |: c4 | d :| f |");
        wird("a4/1 |: c4/1 :| f |", |s| s.takte_loeschen(1, 1), "a4/1 | f |");
        wird("|: c4/1 | [1 d | e :| [2 f | g ] | a |", |s| s.takte_loeschen(1, 1), "|: c4/1 | [1 e :| [2 f | g ] | a |");
        // Das Ziel eines D.S. rueckt weiter
        wird("segno c4/1 | d | e | ds f |", |s| s.takte_loeschen(0, 1), "segno d4/1 | e | ds f |");
        wird("c4/1 | segno d | ds f |", |s| s.takte_loeschen(1, 1), "c4/1 | segno f |");
        // Auftakt und Schluss
        wird("time=3/4 partial=1/4 c4/4 | d/2. | e/2 |", |s| s.takte_loeschen(0, 1), "time=3/4 d4/2. | partial=1/2 e/2 |");
        wird("time=3/4 partial=1/4 c4/4 | d/2. | e/2 |", |s| s.takte_loeschen(1, 1), "time=3/4 partial=1/4 c4/4 | e/2 |");
        wird("c4/1( | d) | e | e/4( f) g/2 |", |s| s.takte_loeschen(1, 1), "c4/1 | e | e/4( f) g/2 |");
        let mut s = stueck("c4/1 | d( |");
        s.takte_loeschen(1, 1).unwrap();
        assert!(s.lesen("e4/1)").unwrap_err().contains("ohne '('"));
        wird("c4/1 | d | sim |", |s| s.takte_loeschen(1, 1), "c4/1 | d |");
        assert_eq!(stueck("c4/1 | d").takte_loeschen(1, 2).unwrap_err(), "count 2 -- ab Takt 1 sind es 1 bis 1");
        assert_eq!(stueck("c4/1 | d").takte_loeschen(2, 1).unwrap_err(), "measure 2 -- erwartet 0 bis 1");
    }

    #[test]
    fn kopieren() {
        wird("c4/1 | d | e |", |s| s.takte_kopieren(0, 3, 2), "c4/1 | d | e | c | d |");
        wird("c4/1 | d | e |", |s| s.takte_kopieren(0, 1, 2), "c4/1 | c | d | d | e |");
        // mit Akkordsymbolen, Boegen darin, Triolen und Liedtext, ohne Wiederholung und Sprung
        wird("|: \"C\" lyrics=\"la le\" {3 c4/8( d e) } f/4-. g/2( :| a/1) |", |s| s.takte_kopieren(0, 2, 1),
            "|: \"C\" lyrics=\"la le la lu li\" {3 c4/8( d e) } f/4-. g/2( :| a/1) | \"C\" lyrics=\"la le\" {3 c4/8( d e) } f/4-. g/2 |".replace(" la lu li", "").as_str());
        // die Tonart des Ziels, die Taktart der Kopie; danach gilt wieder die alte
        wird("key=G f#4/1 | time=3/4 key=C c/2. | time=4/4 d/1 |", |s| s.takte_kopieren(0, 2, 1), "key=G f#4/1 | time=3/4 key=C c/2. | time=4/4 f#/1 | d |");
        wird("c4/1 | time=3/4 d/2. |", |s| s.takte_kopieren(1, 0, 1), "time=3/4 d4/2. | time=4/4 c/1 | time=3/4 d/2. |");
        wird("voice=1 c5/1 | d | e | voice=2 c4/1 |", |s| s.takte_kopieren(0, 3, 1), "voice=1 c5/1 | d | e | c | voice=2 c4/1 | s | s | c |");
        let mut s = stueck("{3 c4/4 d e } {3 c d e } |");
        s.takte_kopieren(0, 1, 1).unwrap();
        let g: std::collections::BTreeSet<u32> = s.stimmen[0].iter().map(|e| e.tuole.unwrap().gruppe).collect();
        assert_eq!(g, [1, 2, 3, 4].into());
        wird("time=2/4 {3 c5/4 {3 d/8 e f } g/4 } |", |s| s.takte_kopieren(0, 1, 1), "time=2/4 {3 c5/4 {3 d/8 e f } g/4 } | {3 c5/4 {3 d/8 e f } g/4 } |");
        assert!(stueck("c4/1").takte_kopieren(0, 3, 1).unwrap_err().starts_with("target 3"));
    }
}
