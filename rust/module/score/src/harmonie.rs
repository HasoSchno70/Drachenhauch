//! Akkorde: welche Töne ein Akkordsymbol meint, wie ein Akkord heißt, welche
//! unter eine Melodie passen und wie sie sie begleiten.

use crate::griffbild::toene;
use crate::modell::{Ergebnis, Schluessel, Stueck, MAX_STIMMEN, PPQ, STUMM};
use crate::musicxml::AKKORD_ARTEN;

/// Der Bass liegt ab hier, die anderen Töne eine Oktave höher.
const BASS: i32 = 43;

/// Wie laut begleitet wird.
const LEISE: f64 = 60.0;

/// Die Töne eines Akkordsymbols (MIDI): der tiefste, dann der Akkord in enger
/// Lage. `None`: kein Akkord (`N.C.`).
pub fn klang(akkord: &str) -> Option<Vec<i32>> {
    let (t, _, bass, _) = toene(akkord)?;
    let ab = |von: i32, q: i32| von + (q - von).rem_euclid(12);
    let mut oben: Vec<i32> = t.iter().map(|&q| ab(BASS + 12, q)).collect();
    oben.sort();
    oben.insert(0, ab(BASS, bass));
    Some(oben)
}

fn grundname(st: &Stueck, q: i32, tonart: i32) -> String {
    let t = st.schreibweise_in(60 + q, tonart).text();
    t[..1].to_ascii_uppercase() + &t[1..t.len() - 1]
}

/// Wie ein Akkord aus diesen Tönen (MIDI) heißt; der tiefste ist der Bass.
pub fn name(st: &Stueck, midi: &[i32], tonart: i32) -> Option<String> {
    let bass = midi.iter().min()?.rem_euclid(12);
    let menge = |t: &mut dyn Iterator<Item = i32>| t.fold(0u16, |m, q| m | 1 << q.rem_euclid(12));
    let gesucht = menge(&mut midi.iter().copied());
    let mut best: Option<(usize, i32, &str)> = None;
    for (i, (_, namen)) in AKKORD_ARTEN.iter().enumerate() {
        let Some((t, quinte, ..)) = toene(&format!("C{}", namen[0])) else { continue };
        for grund in 0..12 {
            let voll = menge(&mut t.iter().map(|q| q + grund));
            let ohne = menge(&mut t.iter().filter(|q| Some(**q) != quinte).map(|q| q + grund));
            if gesucht != voll && gesucht != ohne { continue; }
            let k = i + if grund == bass { 0 } else { 14 } + if gesucht != voll { 8 } else { 0 };
            if best.is_none_or(|b| k < b.0) { best = Some((k, grund, namen[0])); }
        }
    }
    let (_, grund, art) = best?;
    let b = if grund == bass { String::new() } else { format!("/{}", grundname(st, bass, tonart)) };
    Some(grundname(st, grund, tonart) + art + &b)
}

/// Womit eine Melodie begleitet wird, die einfachen zuerst.
const BEGLEITER: [&str; 7] = ["", "m", "7", "m7", "maj7", "dim", "m7b5"];

impl Stueck {
    /// Akkordsymbole zu den Noten: je Schlag der Akkord, der am besten passt,
    /// und kein Wechsel ohne Grund. Sie stehen im System `s`, an der Stelle
    /// derer, die dort standen. Liefert ihre Zahl.
    pub fn akkorde_finden(&mut self, s: usize) -> usize {
        // was wie lange klingt: (von, bis, Ton)
        let mut noten: Vec<(i64, i64, i32)> = Vec::new();
        for v in 0..self.stimmen.len() {
            let mut p = 0;
            for e in self.ausgeschrieben(v) {
                let k = self.schluessel_an(v / MAX_STIMMEN, p);
                if e.artikel & STUMM == 0 && k != Schluessel::Schlagzeug { noten.extend(e.koepfe.iter().map(|k| (p, p + e.dauer, k.ton.midi()))); }
                p += e.dauer;
            }
        }
        let ende = self.laenge();
        // die Schläge und wie schwer sie sind: die Eins, die Mitte eines geraden Takts
        let mut schlaege: Vec<(i64, f64)> = Vec::new();
        for t in self.takte_bis(ende) {
            let da = self.schlaege_im(&t);
            let n = da.len();
            for (i, &p) in da.iter().enumerate().filter(|p| *p.1 >= t.start) {
                schlaege.push((p, if i == 0 { 2.0 } else if 2 * i == n && n > 2 { 1.5 } else { 0.7 }));
            }
        }
        if schlaege.first().is_none_or(|p| p.0 > 0) { schlaege.insert(0, (0, 0.7)); }
        // Moll, wenn es auf dessen Grundton schließt
        let moll = noten.iter().filter(|n| n.1 == ende).map(|n| n.2).min().is_some_and(|t| (t - 7 * self.tonart_in(s, ende)).rem_euclid(12) == 9);
        let wahl: Vec<(i32, &str)> = (0..12).flat_map(|g| BEGLEITER.iter().map(move |&a| (g, a))).collect();
        let formen: Vec<Vec<i32>> = BEGLEITER.iter().map(|a| toene(&format!("C{}", a)).unwrap().0).collect();
        // der beste Weg durch die Schläge
        let mut wert = vec![0.0; wahl.len()];
        let mut woher: Vec<Vec<usize>> = Vec::new();
        let mut stumm = Vec::new();
        for (i, &(von, schwer)) in schlaege.iter().enumerate() {
            let bis = schlaege.get(i + 1).map(|p| p.0).unwrap_or(ende);
            let mut w = [0.0; 12];
            let (mut tief, mut stimmen): (Option<i32>, i32) = (None, 0);
            for n in noten.iter().filter(|n| n.0 < bis && n.1 > von) {
                w[n.2.rem_euclid(12) as usize] += (n.1.min(bis) - n.0.max(von)) as f64 / PPQ as f64;
                stimmen += (n.0 <= von) as i32;
                tief = Some(tief.map_or(n.2, |t| t.min(n.2)));
            }
            let alles: f64 = w.iter().sum();
            stumm.push(alles == 0.0);
            let (bester, hoch) = wert.iter().copied().enumerate().fold((0, f64::MIN), |b, (k, x)| if x > b.1 { (k, x) } else { b });
            let wechsel = 2.0 - 0.75 * schwer;
            let tonart = self.tonart_in(s, von);
            // die Tonika, die eigenen Töne
            let dur = (7 * tonart).rem_euclid(12);
            let tonika = if moll { (dur + 9) % 12 } else { dur };
            let eigen: Vec<i32> = (0..7).map(|q| (q * 7 + dur - 7).rem_euclid(12)).collect();
            let alt = wert.clone();
            woher.push(vec![0; wahl.len()]);
            for (k, &(g, art)) in wahl.iter().enumerate() {
                let form = &formen[k % BEGLEITER.len()];
                let drin: f64 = form.iter().map(|q| w[((q + g) % 12) as usize]).sum();
                let fehlt = form.iter().take(3).filter(|&&q| w[((q + g) % 12) as usize] == 0.0).count() as f64;
                let fremd = form.iter().filter(|&&q| !eigen.contains(&((q + g) % 12))).count() as f64;
                let passt = if alles == 0.0 { 0.0 } else {
                    (2.0 * drin - alles) / alles.max(1.0) - 0.15 * fehlt - 0.25 * fremd - 0.12 * (form.len() - 3) as f64
                        - if form.len() > 3 && w[((form[3] + g) % 12) as usize] == 0.0 { 0.3 } else { 0.0 }
                        + if stimmen > 1 && tief.is_some_and(|t| t.rem_euclid(12) == g) { 0.3 } else { 0.0 }
                        // im Zweifel die Hauptdreiklänge der Tonart
                        + match ((g - tonika).rem_euclid(12), art) {
                            (0, "") if !moll => 0.3,
                            (0, "m") if moll => 0.3,
                            (7, "" | "7") => 0.2,
                            (5, "") if !moll => 0.15,
                            (5, "m") if moll => 0.15,
                            _ => 0.0,
                        }
                };
                let (aus, x) = if alt[k] >= hoch - wechsel { (k, alt[k]) } else { (bester, hoch - wechsel) };
                woher[i][k] = aus;
                wert[k] = x + schwer * passt;
            }
        }
        let mut k = wert.iter().enumerate().fold(0, |b, (k, x)| if *x > wert[b] { k } else { b });
        let mut weg = vec![0; schlaege.len()];
        for i in (0..schlaege.len()).rev() { weg[i] = k; k = woher[i][k]; }
        // in einem Takt kein D und dann D7
        let takt: Vec<i64> = schlaege.iter().map(|p| self.takt_an(p.0).start).collect();
        for i in (0..weg.len()).chain((0..weg.len()).rev()) {
            for j in [i.wrapping_sub(1), i + 1] {
                if takt.get(j) != Some(&takt[i]) || weg[j] / BEGLEITER.len() != weg[i] / BEGLEITER.len() { continue; }
                let (a, b) = (&formen[weg[i] % BEGLEITER.len()], &formen[weg[j] % BEGLEITER.len()]);
                if b.len() > a.len() && b.starts_with(a) { weg[i] = weg[j]; }
            }
        }
        for (_, a) in self.anweisungen.range_mut((s, i64::MIN)..=(s, i64::MAX)) { a.akkord = None; }
        let (mut davor, mut n) = (None, 0);
        for (i, &(p, _)) in schlaege.iter().enumerate() {
            if stumm[i] || davor == Some(weg[i]) { continue; }
            davor = Some(weg[i]);
            let (g, art) = wahl[weg[i]];
            let name = grundname(self, g, self.tonart_in(s, p)) + art;
            self.anweisung(s, p).akkord = Some(name);
            n += 1;
        }
        self.anweisungen.retain(|_, a| *a != Default::default());
        n
    }

    /// Wie die Akkordsymbole klingen, über die gespielte Zeit wie `ereignisse`:
    /// `hold` gehalten, `beat` der Bass auf eins und der Akkord danach, `strum`
    /// auf jedem Schlag.
    pub fn begleitung(&self, art: &str) -> Ergebnis<Vec<[f64; 5]>> {
        if !["hold", "beat", "strum"].contains(&art) { return Err(format!("style \"{}\" -- erwartet hold, beat oder strum", art)); }
        let Some(s) = (0..self.systeme()).find(|&s| self.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)).any(|a| a.1.akkord.is_some())) else { return Ok(vec![]) };
        let symbole: Vec<(i64, Option<Vec<i32>>)> = self.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)).filter_map(|(&(_, p), a)| Some((p, klang(a.akkord.as_ref()?)))).collect();
        // gespielt: wann, ist es eine Eins, beginnt ein Akkord
        let ppq = PPQ as f64;
        let mut wann: std::collections::BTreeMap<i64, (bool, bool)> = Default::default();
        for c in self.schlaege() { wann.insert((c[0] * ppq).round() as i64, (c[1] > 0.0, false)); }
        let mut ende = 0;
        for (von, bis, ab) in self.ablauf() {
            for (p, _) in symbole.iter().filter(|a| a.0 >= von && a.0 < bis) { wann.entry(ab + p - von).or_default().1 = true; }
            wann.entry(ab).or_default().1 = true;
            ende = ab + bis - von;
        }
        let wann: Vec<(i64, (bool, bool))> = wann.into_iter().filter(|w| art != "hold" || w.1 .0 || w.1 .1).collect();
        let mut aus = Vec::new();
        for (i, &(t, (eins, neu))) in wann.iter().enumerate() {
            let dauer = wann.get(i + 1).map(|w| w.0).unwrap_or(ende) - t;
            let hier = self.geschrieben_an(t);
            let Some((_, Some(toene))) = symbole.iter().rev().find(|a| a.0 <= hier) else { continue };
            let toene = match art { "beat" if eins || neu => &toene[..1], "beat" => &toene[1..], _ => &toene[..] };
            let d = if art == "hold" { dauer } else { dauer * 4 / 5 };
            for &n in toene { aus.push([t as f64 / ppq, d as f64 / ppq, n as f64, LEISE, (s * MAX_STIMMEN) as f64]); }
        }
        Ok(aus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    #[test]
    fn akkorde_und_ihre_namen() {
        assert_eq!(klang("C").unwrap(), [48, 55, 60, 64]);
        assert_eq!(klang("G7/B").unwrap(), [47, 55, 59, 62, 65]);
        assert_eq!(klang("N.C."), None);
        let st = Stueck::neu();
        for (t, n) in [(vec![60, 64, 67], "C"), (vec![64, 67, 72], "C/E"), (vec![57, 60, 64], "Am"), (vec![60, 64, 69], "Am/C"), (vec![43, 59, 65], "G7"), (vec![62, 65, 69, 72], "Dm7"),
                       (vec![60, 64, 67, 69], "C6"), (vec![57, 60, 64, 67], "Am7"), (vec![60, 65, 67], "Csus4"), (vec![60, 67], "C5"), (vec![59, 62, 65], "Bdim")] {
            assert_eq!(name(&st, &t, 0).as_deref(), Some(n), "{:?}", t);
        }
        assert_eq!(name(&st, &[58, 62, 65], -2).as_deref(), Some("Bb"));
        assert_eq!(name(&st, &[58, 62, 65], 3).as_deref(), Some("A#"));
        assert_eq!(name(&st, &[60, 61, 62], 0), None);
        // jeder Name ergibt wieder sich selbst
        for a in AKKORD_ARTEN.iter().filter(|a| !a.0.contains("11th") && !a.0.contains("13th")) {
            let k = klang(&format!("D{}", a.1[0])).unwrap();
            assert_eq!(name(&st, &k, 0).unwrap(), format!("D{}", a.1[0]));
        }
    }

    #[test]
    fn akkorde_unter_einer_melodie() {
        let akkorde = |t: &str| -> String {
            let mut s = stueck(t);
            let n = s.akkorde_finden(0);
            let a: Vec<String> = s.anweisungen.iter().filter_map(|((_, p), a)| Some(format!("{}:{}", p / PPQ, a.akkord.as_ref()?))).collect();
            assert_eq!(n, a.len());
            a.join(" ")
        };
        // Alle meine Entchen
        assert_eq!(akkorde("c4/4 d e f | g/2 g | a/4 a a a | g/1 | f/4 f f f | e/2 e | d/4 d d d | c/1 |"), "0:C 8:F 12:C 16:F 20:C 24:G 28:C");
        assert_eq!(akkorde("time=3/4 a4/4 c5 e | g#4 b e | a/2. |"), "0:Am 3:E 6:Am");
        assert_eq!(akkorde("<c4 e g>/1 | <a3 c4 e>/1 | <f3 a c4>/2 <g3 b d4 f>/2 | <c4 e g>/1 |"), "0:C 4:Am 8:F 10:G7 12:C");
        // ein Durchgangston ist kein Wechsel; gebrochene Akkorde zählen zusammen
        assert_eq!(akkorde("key=G g4/8 a b d5 g5 d b4 g | d4/8 f# a d5 c5 a4 f# d |"), "0:G 4:D7");
        assert_eq!(akkorde("key=F r/1 | <f4 a c5>/1 | r/1 | <bb3 d4 f>/1 | \"X\" r/1 |"), "4:F 12:Bb");
    }

    #[test]
    fn akkordsymbole_klingen() {
        let b = |t: &str, art: &str| -> String {
            stueck(t).begleitung(art).unwrap().iter().map(|e| format!("{}+{}:{} ", e[0], e[1], e[2])).collect::<String>().trim_end().to_string()
        };
        let t = "time=3/4 \"C\" c5/4 d e | \"G5\" g/2. |";
        assert_eq!(b(t, "hold"), "0+3:48 0+3:55 0+3:60 0+3:64 3+3:43 3+3:55 3+3:62");
        assert_eq!(b(t, "beat").split(' ').map(|w| w.split('+').next().unwrap()).collect::<String>(), "011122234455");
        assert_eq!(b(t, "strum").matches(":55").count(), 6);
        // wiederholt, mit N.C. und ohne Symbole
        assert_eq!(b("time=1/4 |: \"G5\" c5/4 | \"N.C.\" d/4 :|", "hold"), "0+1:43 0+1:55 0+1:62 2+1:43 2+1:55 2+1:62");
        assert_eq!(b("c4/1", "hold"), "");
        // zurück mitten in einen geteilten Takt: dort gilt wieder das G
        let g = b("time=2/4 \"G5\" c5/2 | partial=1/4 d/4 |: partial=1/4 e/4 | \"C5\" f/2 :|", "hold");
        assert!(g.contains("4+2:48") && g.contains("6+1:43"), "{}", g);
        // ein Wechsel neben dem Schlag
        assert!(b("\"C\" c4/4. \"G5\" d/8 e/2 |", "hold").contains("1.5+2.5:43"));
        assert!(stueck("c4").begleitung("x").unwrap_err().contains("hold, beat"));
    }
}
