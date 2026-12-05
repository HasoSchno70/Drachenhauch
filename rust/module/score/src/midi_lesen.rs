//! Eine MIDI-Datei als Noten: Takte, Tonarten und Tempi stehen in der Datei,
//! die Töne schreibt `aus_midi` auf. Jeder Kanal einer Spur ist ein
//! Instrument; zwei Spuren hintereinander auf demselben Kanal sind die Hände
//! eines Klaviers.

use crate::aus_midi::{notieren_in, tonart_erkennen, Gespielt, Systeme, Wahl};
use crate::modell::{tonart_alter, Ergebnis, Schluessel, Stueck, Tempo, GANZE, MAX_SYSTEME, PPQ, STAMM};
use crate::partitur::Name;

pub fn ist_midi(b: &[u8]) -> bool { b.starts_with(b"MThd") || b.starts_with(b"RIFF") && b.get(8..12) == Some(b"RMID") }

/// Ein Instrument der Datei.
#[derive(Debug)]
struct Teil {
    name: String,
    kanal: u8,
    /// Nach General MIDI ab 1.
    programm: u8,
    /// Regler 7, wie er in der Datei steht, und daraus in Prozent (das lauteste Instrument 100).
    laut: Option<u8>,
    lautstaerke: u8,
    /// Regler 10 als -100 (links) bis 100 (rechts).
    panorama: i8,
    /// Seine Spuren (je eine Hand).
    spuren: Vec<usize>,
    noten: Vec<Gespielt>,
}

impl Teil {
    fn trommel(&self) -> bool { self.kanal == 9 }
    /// Wer mit zwei Händen spielt: Klavier, Orgel, Harfe.
    fn haende(&self) -> bool { matches!(self.programm, 1..=24 | 47) }
}

/// Was vor den Noten steht; Zeiten in Ticks des Moduls.
#[derive(Default)]
struct Datei {
    titel: String,
    rechte: String,
    taktarten: Vec<(i64, i64, i64)>,
    tonarten: Vec<(i64, i32, bool)>,
    tempi: Vec<(i64, f64)>,
    teile: Vec<Teil>,
    ende: i64,
}

/// Die Bytes der Reihe nach; am Ende ist Schluss statt ein Absturz.
struct Leser<'a>(&'a [u8]);

impl<'a> Leser<'a> {
    fn nimm(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() { return None; }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn byte(&mut self) -> Option<u8> { self.nimm(1).map(|b| b[0]) }
    /// Eine Zahl zu 7 Bit, höchstens vier Bytes.
    fn zahl(&mut self) -> Option<i64> {
        let mut n = 0;
        for _ in 0..4 {
            let b = self.byte()?;
            n = n << 7 | (b & 0x7F) as i64;
            if b < 0x80 { break; }
        }
        Some(n)
    }
    /// Ein Block: Name und Inhalt (fehlt hinten etwas, was da ist).
    fn block(&mut self) -> Option<(&'a [u8], &'a [u8])> {
        let name = self.nimm(4)?;
        let n = u32::from_be_bytes(self.nimm(4)?.try_into().unwrap()) as usize;
        Some((name, self.nimm(n.min(self.0.len()))?))
    }
}

fn text(b: &[u8]) -> String {
    let t = std::str::from_utf8(b).map(str::to_string).unwrap_or_else(|_| b.iter().map(|&c| c as char).collect());
    t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
}

fn datei_lesen(b: &[u8]) -> Ergebnis<Datei> {
    let b = if b.starts_with(b"RIFF") { b.windows(4).position(|w| w == b"MThd").map(|i| &b[i..]).unwrap_or(&[]) } else { b };
    let mut l = Leser(b);
    let kopf = l.block().filter(|k| k.0 == b"MThd" && k.1.len() >= 6).ok_or("keine MIDI-Datei")?.1;
    let teilung = i16::from_be_bytes([kopf[4], kopf[5]]);
    // (negativ: Bilder je Sekunde und Ticks je Bild -- gelesen bei Tempo 120)
    let je_viertel = if teilung > 0 { teilung as f64 } else { (-(teilung >> 8)) as f64 * (teilung & 0xFF) as f64 / 2.0 };
    if je_viertel <= 0.0 { return Err("MIDI-Datei ohne Zeitmass".into()); }
    let tick = |t: i64| t as f64 * PPQ as f64 / je_viertel;
    // Takte und Tempi stehen auf einem Raster, das der Notentext schreiben kann.
    let fest = |t: i64| (tick(t) / (PPQ / 16) as f64).round() as i64 * (PPQ / 16);
    let mut d = Datei::default();
    let mut klaenge: Vec<(i64, u8, u8)> = Vec::new();
    // (Zeit, Kanal, Regler, Wert) für Lautstärke und Platz
    let mut regler: Vec<(i64, u8, u8, u8)> = Vec::new();
    let (mut nr, mut teile): (usize, Vec<Teil>) = (0, Vec::new());
    while let Some((name, inhalt)) = l.block() {
        if name != b"MTrk" { continue; }
        let mut s = Leser(inhalt);
        let (mut t, mut status, mut spurname) = (0i64, 0u8, String::new());
        let mut offen: Vec<(u8, u8, i64, u8)> = Vec::new();
        let mut noten: Vec<(u8, Gespielt)> = Vec::new();
        let mut ton_aus = |offen: &mut Vec<(u8, u8, i64, u8)>, k: u8, ton: u8, t: i64| {
            let Some(i) = offen.iter().position(|o| (o.0, o.1) == (k, ton)) else { return };
            let (_, _, an, staerke) = offen.remove(i);
            noten.push((k, Gespielt { start: tick(an), ende: tick(t.max(an + 1)), ton: ton as i32, staerke, spur: nr as i64 }));
        };
        // (eine beschädigte Spur endet, wo sie nicht weitergeht)
        while let Some(()) = (|| {
            t += s.zahl()?;
            let erstes = *s.0.first()?;
            // (was keine Note ist, lässt den laufenden Status stehen)
            let art = if erstes >= 0x80 { s.byte()? } else { status };
            if art < 0xF0 { status = art; }
            let k = art & 0x0F;
            match art {
                0x80..=0x9F => {
                    let (ton, v) = (s.byte()? & 0x7F, s.byte()? & 0x7F);
                    if art >= 0x90 && v > 0 { offen.push((k, ton, t, v)); } else { ton_aus(&mut offen, k, ton, t); }
                }
                0xB0..=0xBF => {
                    let (r, v) = (s.byte()? & 0x7F, s.byte()? & 0x7F);
                    if r == 7 || r == 10 { regler.push((t, k, r, v)); }
                }
                0xA0..=0xAF | 0xE0..=0xEF => { s.nimm(2)?; }
                0xC0..=0xCF => klaenge.push((t, k, s.byte()? & 0x7F)),
                0xD0..=0xDF => { s.byte()?; }
                0xFF => {
                    let art = s.byte()?;
                    let n = s.zahl()?;
                    let m = s.nimm(n as usize)?;
                    match (art, m) {
                        (2, _) if d.rechte.is_empty() => d.rechte = text(m),
                        (3, _) if spurname.is_empty() => spurname = text(m),
                        (0x2F, _) => { s.0 = &[]; }
                        (0x51, &[a, b, c]) if [a, b, c] != [0; 3] => {
                            // (fast immer gemeint: ab einem Viertel)
                            let (p, v) = (fest(t), (tick(t) / PPQ as f64).round() as i64 * PPQ);
                            d.tempi.push((if (p - v).abs() < PPQ / 4 { v } else { p }, 60_000_000.0 / u32::from_be_bytes([0, a, b, c]) as f64));
                        }
                        (0x58, &[z, n, ..]) if z > 0 && n <= 6 => d.taktarten.push((fest(t), z as i64, 1 << n)),
                        (0x59, &[v, moll, ..]) if (v as i8).abs() <= 7 => d.tonarten.push((fest(t), v as i8 as i32, moll == 1)),
                        _ => {}
                    }
                }
                0xF0 | 0xF7 => { let n = s.zahl()?; s.nimm(n as usize)?; }
                _ => return None,
            }
            Some(())
        })() {}
        while let Some(&(k, ton, ..)) = offen.first() { ton_aus(&mut offen, k, ton, t); }
        noten.sort_by(|a, b| a.1.start.total_cmp(&b.1.start));
        if noten.is_empty() && nr == 0 { d.titel = std::mem::take(&mut spurname); }
        let kanaele: std::collections::BTreeSet<u8> = noten.iter().map(|n| n.0).collect();
        for &kanal in &kanaele {
            let noten: Vec<Gespielt> = noten.iter().filter(|n| n.0 == kanal).map(|n| n.1).collect();
            let eins = kanaele.len() == 1;
            let davor = teile.iter_mut().find(|p| p.trommel() && kanal == 9).is_some();
            let dazu = if davor { teile.iter_mut().find(|p| p.trommel()) } else {
                teile.last_mut().filter(|p| p.kanal == kanal && p.spuren.len() == 1 && p.spuren[0] + 1 == nr && eins && (spurname.is_empty() || spurname == p.name))
            };
            match dazu {
                Some(p) => { p.noten.extend(noten); p.spuren.push(nr); }
                None => teile.push(Teil { name: if eins || kanal == 9 { spurname.clone() } else { String::new() }, kanal, programm: 1, laut: None, lautstaerke: 100, panorama: 0, spuren: vec![nr], noten }),
            }
        }
        nr += 1;
    }
    for p in &mut teile {
        if let Some(k) = klaenge.iter().filter(|k| k.1 == p.kanal).min_by_key(|k| k.0) { p.programm = k.2 + 1; }
        let kanal = p.kanal;
        let erst = |nr: u8| regler.iter().filter(|r| r.1 == kanal && r.2 == nr).min_by_key(|r| r.0).map(|r| r.3 as i64);
        p.laut = erst(7).map(|v| v as u8);
        p.panorama = erst(10).map_or(0, |v| ((v - 64) as f64 * 100.0 / if v < 64 { 64.0 } else { 63.0 }).round() as i8);
    }
    // Wie laut, zählt nur im Verhältnis: das lauteste wird 100 (ohne Regler gilt, was General MIDI vorgibt, 100 von 127).
    if let Some(lautest) = teile.iter().filter_map(|p| p.laut).max().filter(|&m| m > 0) {
        for p in &mut teile { p.lautstaerke = (p.laut.unwrap_or(100) as f64 * 100.0 / lautest as f64).round().min(100.0) as u8; }
    }
    // Ohne Namen wären mehrere Instrumente eins.
    if teile.len() > 1 { for (i, p) in teile.iter_mut().enumerate().filter(|p| p.1.name.is_empty()) { p.name = format!("Part {}", i + 1); } }
    d.teile = teile;
    if d.teile.is_empty() { return Err("MIDI-Datei ohne Noten".into()); }
    let alle = || d.teile.iter().flat_map(|p| &p.noten);
    let ende = alle().map(|n| n.ende).fold(0.0, f64::max);
    if ende > 100_000.0 * PPQ as f64 { return Err("MIDI-Datei mit mehr als 100000 Vierteln".into()); }
    d.ende = ende.round() as i64;
    d.taktarten.sort_by_key(|t| t.0);
    d.tonarten.sort_by_key(|t| t.0);
    d.tempi.sort_by_key(|t| t.0);
    Ok(d)
}

/// Wie viel der klingenden Zeit nicht in der Leiter einer Tonart liegt.
fn fremd(noten: &[Gespielt], tonart: i32) -> f64 {
    let leiter: Vec<i32> = (0..7).map(|s| (STAMM[s as usize] + tonart_alter(tonart, s)).rem_euclid(12)).collect();
    let summe = |alle: bool| noten.iter().filter(|n| alle || !leiter.contains(&n.ton.rem_euclid(12))).map(|n| n.ende - n.start).sum::<f64>();
    summe(false) / summe(true).max(1.0)
}

impl Datei {
    /// Ein Stück ohne Noten mit Takten, Tonarten und Tempi, dazu ab wo
    /// welcher Grundton einer Molltonart gilt.
    fn geruest(&self) -> Ergebnis<(Stueck, Vec<(i64, Option<i32>)>)> {
        let mut st = Stueck::neu();
        st.angaben[0] = self.titel.clone();
        st.angaben[4] = self.rechte.clone();
        // Ein kurzer erster Takt vor der eigentlichen Taktart ist ein Auftakt.
        let mut arten: Vec<(i64, i64, i64)> = Vec::new();
        for &(p, z, n) in &self.taktarten {
            if arten.last().is_some_and(|a| a.0 == p) { arten.pop(); }
            if arten.last().is_none_or(|a| (a.1, a.2) != (z, n)) { arten.push((p, z, n)); }
        }
        let lang = |a: &(i64, i64, i64)| a.1 * GANZE / a.2;
        if let [a, b, ..] = arten[..] {
            // (der letzte Takt ist dann um ihn kürzer und sagt es nicht selbst)
            let schluss = arten.len() > 2 && arten.last().is_some_and(|l| l.0 + lang(l) >= self.ende && lang(l) + b.0 == lang(&arten[arten.len() - 2]));
            if a.0 == 0 && b.0 == lang(&a) && (2 * b.0 <= lang(&b) || schluss) {
                st.grenzen.entry(0).or_default().kurz = Some(b.0);
                arten[1].0 = 0;
                arten.remove(0);
                if schluss { arten.pop(); }
            }
        }
        for (p, z, n) in arten {
            // Mitten im Takt beginnt ein neuer: der davor ist kürzer.
            let t = st.takt_an(p);
            if t.start != p { st.grenzen.entry(t.start).or_default().kurz = Some(p - t.start); }
            st.wechsel_an(p, Some(((z, n), None)), None)?;
        }
        // Viele Programme schreiben immer C-Dur; passt es nicht, zählen die Töne.
        let noten: Vec<Gespielt> = self.teile.iter().filter(|p| !p.trommel()).flat_map(|p| p.noten.iter().copied()).collect();
        let mut tonarten = self.tonarten.clone();
        if tonarten.iter().all(|t| t.1 == 0 && !t.2) && !noten.is_empty() {
            let (neu, moll) = tonart_erkennen(&noten);
            let (jetzt, dann) = (fremd(&noten, 0), fremd(&noten, neu));
            if tonarten.is_empty() || 2.0 * dann < jetzt { tonarten = vec![(0, neu, moll.is_some())]; }
        }
        // (und kaum eines sagt, dass es Moll ist)
        let moll_da = if noten.is_empty() { None } else { Some(tonart_erkennen(&noten)).filter(|t| t.1.is_some()).map(|t| t.0) };
        let mut grund = vec![(0, None)];
        for (p, k, moll) in tonarten {
            let p = st.takt_an(p).start;
            st.wechsel_an(p, None, Some(k))?;
            // (Moll liegt auf der sechsten Stufe der Durtonart)
            grund.push((p, (moll || moll_da == Some(k)).then(|| (7 * k + 9).rem_euclid(12))));
        }
        // Ein Tempo steht da, wenn es wenigstens einen Takt lang gilt: ein
        // Ritardando besteht sonst aus lauter einzelnen.
        for (i, &(p, t)) in self.tempi.iter().enumerate() {
            let bis = self.tempi.get(i + 1).map(|n| n.0).unwrap_or(st.takt_an((self.ende - 1).max(0)).ende());
            if bis == p || p > 0 && (bis - p < st.takt_an(p).laenge || p >= self.ende) { continue; }
            let t = if (t - t.round()).abs() < 0.02 { t.round() } else { (t * 10.0).round() / 10.0 };
            st.tempo_ab(p, Tempo::from(t.clamp(10.0, 1000.0)))?;
        }
        Ok((st, grund))
    }

    /// Das feinste Raster: Zweiunddreißigstel, wenn die Noten genau liegen
    /// und welche dabei sind.
    fn raster(&self) -> i64 {
        let fern = |x: f64, r: i64| (x - (x / r as f64).round() * r as f64).abs();
        let (mut genau, mut fein, mut alle) = (0, 0, 0);
        for n in self.teile.iter().flat_map(|p| &p.noten) {
            alle += 1;
            let nah = |r: i64| fern(n.start, r) < (PPQ / 96) as f64;
            genau += (nah(PPQ / 8) || nah(PPQ / 6)) as usize;
            fein += (nah(PPQ / 8) && !nah(PPQ / 4)) as usize;
        }
        if fein > 0 && genau * 20 >= alle * 19 { PPQ / 8 } else { PPQ / 4 }
    }

    /// Ein Instrument als Stück; `knapp`: nur ein System.
    fn notieren(&self, p: &Teil, knapp: bool) -> Ergebnis<Stueck> {
        let (st, moll) = self.geruest()?;
        // Bis zum Schluss des letzten Takts (nach einem Auftakt eines kürzeren).
        let t = st.takt_an((self.ende - PPQ / 16).max(0));
        let kurz = t.ende() - if t.start > 0 { st.auftakt() } else { 0 };
        let ende = if self.ende <= kurz + PPQ / 16 { kurz } else { t.ende() };
        let mut w = Wahl { raster: self.raster(), ende, ..Wahl::default() };
        w.systeme = if knapp || p.trommel() { Systeme::Eins } else if p.spuren.len() > 1 { Systeme::Spuren } else if p.haende() { Systeme::Auto } else { Systeme::Eins };
        w.schluessel = match p.programm {
            _ if p.trommel() => vec![Schluessel::Schlagzeug],
            25..=32 => vec![Schluessel::Violin8],
            33..=40 | 44 => vec![Schluessel::Bass8],
            42 => vec![Schluessel::Alt],
            _ => vec![],
        };
        let mut st = notieren_in(st, &p.noten, &w, &moll)?;
        if p.programm > 1 && !p.trommel() { st.programme.insert(0, p.programm); }
        if p.lautstaerke != 100 { st.lautstaerken.insert(0, p.lautstaerke); }
        if p.panorama != 0 { st.panorama.insert(0, p.panorama); }
        Ok(st)
    }
}

/// Die Namen der Instrumente einer Datei.
pub fn namen(b: &[u8]) -> Ergebnis<Vec<String>> { Ok(datei_lesen(b)?.teile.into_iter().map(|p| p.name).collect()) }

/// Ein Instrument der Datei (ab 0) oder alle untereinander (None).
pub fn lesen(b: &[u8], teil: Option<usize>) -> Ergebnis<Stueck> {
    let d = datei_lesen(b)?;
    let name = |p: &Teil| Name { name: p.name.clone(), kurz: String::new() };
    if let Some(i) = teil {
        let p = d.teile.get(i).ok_or_else(|| format!("part {} -- die Datei hat {} Instrumente (gezaehlt ab 0)", i, d.teile.len()))?;
        let mut st = d.notieren(p, false)?;
        if !p.name.is_empty() { st.namen.insert(0, name(p)); }
        return Ok(st);
    }
    let alle = |knapp: bool| d.teile.iter().map(|p| d.notieren(p, knapp)).collect::<Ergebnis<Vec<_>>>();
    let mut stuecke = alle(false)?;
    if stuecke.iter().map(Stueck::systeme).sum::<usize>() > MAX_SYSTEME { stuecke = alle(true)?; }
    let mut aus: Option<Stueck> = None;
    for (mut st, p) in stuecke.into_iter().zip(&d.teile) {
        match &mut aus {
            None => {
                if d.teile.len() > 1 || !p.name.is_empty() { st.namen.insert(0, name(p)); }
                aus = Some(st);
            }
            Some(a) => a.darunter(st, name(p))?,
        }
    }
    Ok(aus.unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ausgabe::midi;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    fn zurueck(t: &str) -> String { lesen(&midi(&stueck(t)), None).unwrap().text() }

    #[test]
    fn rundweg_ueber_die_datei() {
        for t in [
            "time=3/4 key=D tempo=96 !f d4/4 f#/8 a {3 b/8 c#5 d} | <a4 d5>/2. | !p e5/8 d c# b4 a/4 | d4/2. |",
            // Takt-, Tonart- und Tempowechsel
            "time=3/4 key=G tempo=90 !mf g4/4 a b | time=4/4 key=Eb tempo=60 eb5/4 d c bb4 | eb4/1 | time=6/8 key=C c4/8 d e f g a | c5/2. |",
            // Auftakt, der letzte Takt ist kuerzer
            "time=4/4 partial=1/4 key=F !mf c4/4 | f/4 a c5 a4 | f/2. |",
            // Triolen und Triolensechzehntel, Zweiunddreissigstel
            "key=C !mf {3 c4/8 d e} {3 f/16 g a} g/8 c/4 {3 c/16 d e} {3 f/16 e d} | c/1 |",
            "key=C !mf c4/32 d e f g/8 c/4 c/2 | c/1 |",
            // Moll: der Leitton
            "key=Dm !mf d4/4 f a d | bb c#5 a4/2 | a/4 f d/2 |",
            // zwei Haende, ein Schlagzeug, ein Bass
            "key=G part=\"Klavier\" !mf g4/4 a b g | g/1 | staff=2 clef=bass !mf g2/1 | <g2 d3> | staff=3 clef=bass8vb part=\"Bass\" program=33 !mf g1/2 d2 | g1/1 | staff=4 clef=percussion part=\"Trommeln\" !mf bd/4 sn bd sn | bd/1 |",
            "key=G program=26 clef=treble8vb !mf g3/4 b d4 g | g/1 |",
            // Lautstärke und Platz je Instrument, auch für die Trommeln
            "key=G part=\"Klavier\" volume=80 pan=-30 !mf g4/4 a b g | g/1 | staff=2 clef=bass !mf g2/1 | <g2 d3> | staff=3 clef=bass8vb part=\"Bass\" program=33 pan=40 !mf g1/2 d2 | g1/1 | staff=4 clef=percussion part=\"Trommeln\" volume=60 pan=100 !mf bd/4 sn bd sn | bd/1 |",
        ] {
            assert_eq!(zurueck(t), stueck(t).text(), "{}", t);
        }
    }

    #[test]
    fn lautstaerke_und_platz_als_regler() {
        let m = midi(&stueck("volume=80 pan=-100 !mf c4/1 |"));
        assert!(m.windows(3).any(|w| w == [0xB0, 7, 102]) && m.windows(3).any(|w| w == [0xB0, 10, 0]));
        assert!(!midi(&stueck("!mf c4/1 |")).windows(2).any(|w| w[0] == 0xB0));
        // es zählt das Verhältnis: allein ist ein Instrument so laut, wie es geht
        assert!(!zurueck("volume=80 !mf c4/1 |").contains("volume="));
        // Regler 7 auf 100 (die Vorgabe von General MIDI) und 50, Regler 10 ganz rechts
        let s = lesen(&datei(&[0, 0xB0, 7, 50, 0, 0xB0, 10, 127, 0, 0x90, 60, 80, 0x83, 0x00, 0x80, 60, 0, 0, 0xB1, 7, 100, 0, 0x91, 48, 80, 0x83, 0x00, 0x81, 48, 0, 0, 0xFF, 0x2F, 0]), None).unwrap();
        assert_eq!(s.instrumente().iter().map(|i| (s.lautstaerke_von(i), s.panorama_von(i))).collect::<Vec<_>>(), [(50, 100), (100, 0)]);
    }

    /// Eine Datei mit einer Spur, 96 Ticks je Viertel.
    fn datei(spur: &[u8]) -> Vec<u8> {
        let mut b = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
        b.extend((spur.len() as u32).to_be_bytes());
        b.extend(spur);
        b
    }

    #[test]
    fn schluss_mitten_in_der_triole() {
        // zwei von drei Triolenachteln, dann nichts mehr; die andere Spur geht weiter
        let d = datei(&[0, 0x91, 48, 80, 0, 0x90, 60, 80, 32, 60, 0, 0, 62, 80, 32, 62, 0, 0x82, 0x40, 0x81, 48, 0]);
        let s = lesen(&d, None).unwrap();
        assert!(s.text().contains("{3:2 c4/8 d4/8 r/8 } r/2."), "{}", s.text());
        assert_eq!(stueck(&s.text()).text(), s.text());
    }

    #[test]
    fn eine_spur_viele_kanaele() {
        // laufender Status, Anschlag 0 als Ende, Kanal 2 und das Schlagzeug
        // in derselben Spur, der Klang nach der ersten Note
        let d = datei(&[0, 0x90, 60, 80, 0, 0x91, 48, 80, 0, 0x99, 36, 80, 0, 0xC1, 40, 96, 0x90, 60, 0, 0, 0xFF, 1, 1, 65, 0, 62, 80, 0, 0x89, 36, 0,
                        0x82, 0x20, 0x90, 62, 0, 0, 0x81, 48, 0, 0, 0xFF, 0x2F, 0]);
        let s = lesen(&d, None).unwrap();
        assert_eq!(s.text().lines().skip(1).collect::<Vec<_>>(), [
            "!mf c4/4 d4/2. |", "staff=2 clef=bass part=\"Part 2\" program=41", "!mf c3/1 |", "staff=3 clef=percussion part=\"Part 3\"", "!mf bd/4 r/2. |"], "{}", s.text());
        assert_eq!(lesen(&d, Some(1)).unwrap().systeme(), 1);
        assert!(lesen(&d, Some(3)).unwrap_err().contains("hat 3 Instrumente"));
        assert_eq!(namen(&d).unwrap().len(), 3);
        // abgeschnitten: was da ist, klingt bis dorthin; sonst ein Fehler
        assert_eq!(lesen(&d[..40], None).unwrap().instrumente().len(), 3);
        for n in 0..d.len() { let _ = lesen(&d[..n], None); }
        assert!(lesen(&d[..22], None).unwrap_err().contains("ohne Noten"));
        assert!(lesen(&datei(&[0xFF, 0xFF, 0xFF, 0x7F, 0x90, 60, 80, 1, 60, 0]), None).unwrap_err().contains("100000"));
        assert!(lesen(b"MThd", None).unwrap_err().contains("keine MIDI"));
    }

    #[test]
    fn tonart_und_tempo_der_datei() {
        // C-Dur steht da, gespielt wird E-Dur: die Toene zaehlen
        let mut d = vec![0, 0xFF, 0x59, 2, 0, 0];
        // ein Tempo je Viertel: nur das erste steht da
        for (i, t) in [64, 68, 71, 76, 75, 71, 68, 64].into_iter().enumerate() {
            d.extend([0, 0xFF, 0x51, 3, 0x07, 0xA1 + 8 * i as u8, 0x20, 0, 0x90, t, 80, 96, 0x80, t, 0]);
        }
        let s = lesen(&datei(&d), None).unwrap();
        assert_eq!((s.tonart, s.tempi()), (4, vec![(0, 120.0)]));
        // ohne ein einziges Kreuz bleibt es bei C
        let mut d = vec![0, 0xFF, 0x59, 2, 0, 0];
        for t in [67, 71, 74, 67] { d.extend([0, 0x90, t, 80, 96, 0x80, t, 0]); }
        assert_eq!(lesen(&datei(&d), None).unwrap().tonart, 0);
    }

    #[test]
    fn zwei_haende_auf_einem_kanal() {
        let mut d = b"MThd\0\0\0\x06\0\x01\0\x02\0\x60".to_vec();
        for t in [72, 48] {
            let spur = [0, 0x90, t, 80, 0x83, 0, t, 0];
            d.extend(b"MTrk\0\0\0\x08");
            d.extend(spur);
        }
        let s = lesen(&d, Some(0)).unwrap();
        assert_eq!((s.systeme(), s.instrumente().len()), (2, 1));
        assert_eq!(s.schluessel[1], Schluessel::Bass);
    }
}
