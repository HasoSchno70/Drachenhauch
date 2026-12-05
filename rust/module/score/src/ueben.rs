//! Für Programme zum Üben: die Schläge des Metronoms, und welche gespielten
//! Töne zu welcher Note gehören.

use std::collections::BTreeMap;

use crate::aus_midi::Gespielt;
use crate::modell::{Stueck, Takt, GANZE, MAX_STIMMEN, PPQ};
use crate::taktart::balken_gruppe;

impl Stueck {
    /// Wo in einem Takt gezählt wird, geschrieben (bei einem Auftakt auch davor).
    pub fn schlaege_im(&self, t: &Takt) -> Vec<i64> {
        let (art, bild) = (self.taktart_an(t.start), self.taktbild_an(t.start));
        // (kürzer als ein Achtel ist kein Schlag)
        let raster = GANZE / art.1.clamp(4, 8);
        let schlag = |p: i64| if art.1 == 2 { p / (GANZE / 2) } else { balken_gruppe(p, art, bild) };
        let mut davor = None;
        (0..t.versatz + t.laenge).step_by((raster / 2) as usize).filter(|&p| {
            let nr = Some(schlag(p));
            std::mem::replace(&mut davor, nr) != nr
        }).map(|p| t.start + p - t.versatz).collect()
    }

    /// Die Schläge über die gespielte Zeit: wann (in Vierteln), und ob mit ihm
    /// ein Takt beginnt. Gezählt wird, wie die Taktart zählt (6/8: zwei).
    pub fn schlaege(&self) -> Vec<[f64; 2]> {
        let takte = self.takte_bis(self.laenge());
        let mut aus = Vec::new();
        for (von, bis, ab) in self.ablauf() {
            for t in takte.iter().filter(|t| t.start < bis && t.ende() > von) {
                for p in self.schlaege_im(t) {
                    // ein Auftakt zählt am Ende ihres vollen Takts
                    if p < t.start || p < von || p >= bis { continue; }
                    aus.push([(ab + p - von) as f64 / PPQ as f64, (p == t.start - t.versatz) as i64 as f64]);
                }
            }
        }
        aus
    }

    /// Je gespieltem Ton die Nummer der Note, zu der er gehört, und um wie
    /// viele Viertel er zu spät begann und zu lang klang. Jeder Ton des Stücks
    /// gehört zu höchstens einem gespielten, dem nächsten in höchstens `spanne`
    /// Vierteln. Es zählen nur die Noten dieser Systeme (ab 0): so nimmt eine
    /// Singstimme dem Klavier nicht ihren gemeinsamen Ton weg.
    pub fn zuordnen(&self, gespielt: &[Gespielt], spanne: f64, systeme: std::ops::Range<usize>) -> Vec<Option<(usize, [f64; 2])>> {
        let ppq = PPQ as f64;
        // je Ton: (wann er klingt, welche Note es ist, wie lang), der Zeit nach
        let mut soll: BTreeMap<i32, Vec<(f64, usize, f64)>> = BTreeMap::new();
        let anfaenge: Vec<Vec<i64>> = self.stimmen.iter().map(|s| {
            let mut p = 0;
            s.iter().map(|e| { p += e.dauer; p - e.dauer }).collect()
        }).collect();
        for e in self.ereignisse() {
            let v = e[4] as usize;
            if !systeme.contains(&(v / MAX_STIMMEN)) { continue; }
            let t = self.geschrieben_an((e[0] * ppq).round() as i64);
            let i = anfaenge[v].partition_point(|&a| a <= t).max(1) - 1;
            soll.entry(e[2].floor() as i32).or_default().push((e[0], self.erste_nr(v) + i, e[1]));
        }
        let mut paare: Vec<(f64, usize, i32, usize)> = Vec::new();
        for (g, n) in gespielt.iter().enumerate() {
            let Some(toene) = soll.get(&n.ton) else { continue };
            let wann = n.start / ppq;
            let ab = toene.partition_point(|t| t.0 < wann - spanne - 1e-9);
            for (i, t) in toene.iter().enumerate().skip(ab).take_while(|t| t.1.0 <= wann + spanne + 1e-9) { paare.push(((t.0 - wann).abs(), g, n.ton, i)); }
        }
        paare.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut aus = vec![None; gespielt.len()];
        let mut vergeben = std::collections::BTreeSet::new();
        for (_, g, ton, i) in paare {
            if aus[g].is_some() || !vergeben.insert((ton, i)) { continue; }
            let (n, (start, nr, dauer)) = (&gespielt[g], soll[&ton][i]);
            aus[g] = Some((nr, [n.start / ppq - start, (n.ende - n.start) / ppq - dauer]));
        }
        aus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::MAX_SYSTEME;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    fn schlaege(t: &str) -> String {
        stueck(t).schlaege().iter().map(|s| format!("{}{}", s[0], if s[1] > 0.0 { "! " } else { " " })).collect::<String>().trim_end().to_string()
    }

    #[test]
    fn das_metronom_schlaegt_wie_die_taktart() {
        assert_eq!(schlaege("time=3/4 c4/2. | d/2. |"), "0! 1 2 3! 4 5");
        assert_eq!(schlaege("time=6/8 c4/2. |"), "0! 1.5");
        assert_eq!(schlaege("time=7/8 c4/2.. |"), "0! 1 2");
        assert_eq!(schlaege("time=3+2/8 c4/4. d/4 |"), "0! 1.5");
        assert_eq!(schlaege("time=cut c4/1 |"), "0! 2");
        assert_eq!(schlaege("time=3/8 c4/4. |"), "0!");
        // ein Auftakt ist der Schluss seines Takts
        assert_eq!(schlaege("time=3/4 partial=1/4 c4/4 | d/2. |"), "0 1! 2 3");
        // ein geteilter Takt zählt durch
        assert_eq!(schlaege("time=3/4 c4/2. | partial=2/4 d4/2 :| partial=1/4 e4/4 | f4/2. |"), "0! 1 2 3! 4 5! 6 7 8! 9 10 11! 12 13");
        // Wiederholungen und ein Taktwechsel
        assert_eq!(schlaege("time=2/4 |: c4/2 :| time=3/4 d/2. |"), "0! 1 2! 3 4! 5 6");
    }

    #[test]
    fn gespieltes_gehoert_zu_noten() {
        let g = |t: &[(f64, i32)]| -> Vec<Gespielt> { t.iter().map(|&(b, ton)| Gespielt { start: b * PPQ as f64, ende: (b + 0.5) * PPQ as f64, ton, staerke: 80, spur: 0 }).collect() };
        let nr = |s: &Stueck, t: &[(f64, i32)], spanne: f64| -> Vec<i64> { s.zuordnen(&g(t), spanne, 0..MAX_SYSTEME).iter().map(|z| z.map_or(-1, |z| z.0 as i64)).collect() };
        let s = stueck("c4/4 <e g> r c | staff=2 c3/1");
        // etwas zu früh, zu spät, daneben, zu viel
        assert_eq!(nr(&s, &[(0.1, 60), (0.9, 64), (1.2, 67), (1.0, 65), (3.5, 60), (2.9, 60), (0.0, 48)], 0.25), [0, 1, 1, -1, -1, 3, 4]);
        // zweimal derselbe Ton: der nähere gilt
        assert_eq!(nr(&s, &[(0.2, 60), (0.0, 60)], 0.25), [-1, 0]);
        assert_eq!(nr(&s, &[(0.6, 60)], 3.0), [0]);
        // Wiederholung: dieselbe Note noch einmal; ein Triller gehört zu seiner
        let s = stueck("time=2/4 |: c4/4 d :| e/2-tr |");
        assert_eq!(nr(&s, &[(0.0, 60), (2.0, 60), (3.0, 62), (4.0, 64), (4.125, 65)], 0.1), [0, 0, 1, 2, 2]);
        // gespielt wird 0.5 lang: eine Halbe zu kurz, eine Achtel eben recht
        let s = stueck("c4/2 d/8 e/8 f/4 |");
        let z = s.zuordnen(&g(&[(0.25, 60), (1.75, 62), (2.5, 61)]), 0.3, 0..MAX_SYSTEME);
        assert_eq!(z, [Some((0, [0.25, -1.5])), Some((1, [-0.25, 0.0])), None]);
        // derselbe Ton in zwei Systemen: gemeint ist das untere
        let s = stueck("c4/2 d | staff=2 c4/2 e |");
        let unten = |t: &[(f64, i32)]| s.zuordnen(&g(t), 0.25, 1..2).iter().map(|z| z.map(|z| z.0)).collect::<Vec<_>>();
        assert_eq!(unten(&[(0.0, 60), (2.0, 62)]), [Some(2), None]);
    }
}
