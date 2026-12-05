//! Begleitung schreiben: die Akkordsymbole als Noten in einem System, in
//! einer von sechs Arten, mit Stimmführung von Akkord zu Akkord.

use std::collections::BTreeMap;

use crate::griffbild::toene;
use crate::modell::{Element, Ergebnis, Kopf, Schluessel, Stueck, Ton, Zeigen, PPQ, STAMM};

/// Die Arten, wie begleitet wird.
pub const ARTEN: [&str; 6] = ["hold", "beat", "strum", "arpeggio", "alberti", "walking"];

/// Ein Akkordsymbol, gelesen: Grundton und Bass als (Stufe, Tonklasse), die
/// Abstände seiner Töne über dem Grundton und welche Tonklassen oben liegen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Griff {
    pub(crate) grund: (i32, i32),
    pub(crate) bass: (i32, i32),
    pub(crate) abstaende: Vec<i32>,
    oben: Vec<i32>,
}

/// Die Stufe (0 = C) eines Buchstabens, wie ihn ein Akkordsymbol schreibt.
fn stufe_von(c: char) -> i32 { "CDEFGAB".find(c).unwrap_or(0) as i32 }

fn griff(name: &str) -> Option<Griff> {
    let (t, quinte, bass, _) = toene(name)?;
    let (_, g, a, _) = crate::musicxml::grundton(name)?;
    let grund = (stufe_von(g), (STAMM[stufe_von(g) as usize] + a).rem_euclid(12));
    let bass_stufe = match name.rsplit_once('/').and_then(|(_, b)| crate::musicxml::grundton(b)) {
        Some((_, b, _, "")) => stufe_von(b),
        _ => grund.0,
    };
    let abstaende: Vec<i32> = t.iter().map(|q| (q - grund.1).rem_euclid(12)).collect();
    let mut oben: Vec<i32> = t.clone();
    // ein Bass, der nicht der Grundton ist, liegt nur unten
    if bass != grund.1 && oben.len() > 2 { oben.retain(|&q| q != bass); }
    // ab fünf Tönen fehlt oben die Quinte
    if let Some(q) = quinte.filter(|_| oben.len() > 4) { oben.retain(|&x| x != q); }
    Some(Griff { grund, bass: (bass_stufe, bass), abstaende, oben })
}

impl Griff {
    /// Wie ein Ton (MIDI) dieses Akkords geschrieben wird: vom Grundton aus
    /// gezählt, der Bass mit dem Buchstaben des Symbols.
    pub(crate) fn ton(&self, m: i32) -> Ton {
        let pc = m.rem_euclid(12);
        let stufe = if pc == self.bass.1 && self.bass != self.grund { self.bass.0 } else {
            let hat = |x: i32| self.abstaende.contains(&x);
            let schritt = match (pc - self.grund.1).rem_euclid(12) {
                0 => 0, 1 | 2 => 1,
                3 => if hat(4) { 1 } else { 2 },
                4 => 2, 5 => 3,
                6 => if hat(7) { 3 } else { 4 },
                7 => 4,
                8 => if hat(7) { 5 } else { 4 },
                9 => 5, _ => 6,
            };
            (self.grund.0 + schritt) % 7
        };
        let basis = STAMM[stufe as usize];
        let alter = (m - basis + 6).rem_euclid(12) - 6;
        let oktave = (m - alter - basis).div_euclid(12) - 1;
        Ton { stufe, alter, oktave, zeigen: Zeigen::Regel, trommel: 0, hoeher: false }
    }
}

/// Wie weit zwei Lagen auseinander liegen: jeder Ton zum nächsten der anderen.
fn abstand(a: &[i32], b: &[i32]) -> i32 {
    let naechster = |x: i32, l: &[i32]| l.iter().map(|y| (x - y).abs()).min().unwrap_or(0);
    a.iter().map(|&x| naechster(x, b)).sum::<i32>() + b.iter().map(|&y| naechster(y, a)).sum::<i32>()
}

/// Die Lage der oberen Töne: ohne Vorgänger alle über `unten` in einer
/// Oktave, sonst die Umkehrung, die sich am wenigsten bewegt.
fn lage(oben: &[i32], unten: i32, davor: Option<&[i32]>) -> Vec<i32> {
    let eng = |tief: i32| -> Vec<i32> {
        let mut l: Vec<i32> = oben.iter().map(|&q| tief + (q - tief).rem_euclid(12)).collect();
        l.sort();
        l
    };
    let Some(d) = davor else { return eng(unten) };
    let mut best: Option<(i32, Vec<i32>)> = None;
    for tief in unten - 5..unten + 7 {
        if !oben.contains(&tief.rem_euclid(12)) { continue; }
        let l = eng(tief);
        let k = abstand(&l, d);
        if best.as_ref().is_none_or(|b| k < b.0) { best = Some((k, l)); }
    }
    best.map(|b| b.1).unwrap_or_else(|| eng(unten))
}

/// Ein Stück der Begleitung: (Beginn, Dauer, Töne, gebunden zum nächsten,
/// nach welchem Symbol geschrieben -- sonst dem, das dort gilt).
type Note = (i64, i64, Vec<i32>, bool, Option<usize>);

impl Stueck {
    /// Die Akkordsymbole, nach denen begleitet wird: die des ersten Systems,
    /// das welche hat. (Stelle, Akkord; `None` für `N.C.`)
    pub(crate) fn symbole(&self) -> Vec<(i64, Option<Griff>)> {
        let Some(s) = (0..self.systeme()).find(|&s| self.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)).any(|a| a.1.akkord.is_some())) else { return vec![] };
        self.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)).filter_map(|(&(_, p), a)| Some((p, griff(a.akkord.as_ref()?)))).collect()
    }

    /// Von `von` bis `bis` die erste Stimme von System `s` durch eine
    /// Begleitung nach den Akkordsymbolen ersetzen: `hold` gehalten, `beat`
    /// Bass auf eins und der Akkord danach, `strum` der Akkord auf jedem
    /// Schlag, `arpeggio` gebrochen in Achteln, `alberti` unten-oben-Mitte-oben,
    /// `walking` ein laufender Bass in Vierteln.
    pub fn begleiten(&mut self, s: usize, von: i64, bis: i64, art: &str) -> Ergebnis<()> {
        if !ARTEN.contains(&art) { return Err(format!("style \"{}\" -- erwartet hold, beat, strum, arpeggio, alberti oder walking", art)); }
        if self.schlagzeug(s) { return Err(format!("System {} ist ein Schlagzeug, seine Toene haben keine Stufen", s + 1)); }
        let symbole = self.symbole();
        if symbole.is_empty() { return Err("das Stueck hat keine Akkordsymbole -- erst SCORE_FIND_CHORDS oder \"Am\" im Notentext".into()); }
        if self.geschrieben { return self.als_klingend(|st| st.begleiten(s, von, bis, art)); }
        let noten = self.begleitung_noten(s, von, bis, art, &symbole);
        let mut aus: Vec<Element> = Vec::new();
        let striche = self.taktanfaenge();
        for (a, d, toene, bogen, nach) in noten {
            let griff = match nach { Some(k) => symbole[k].1.clone(), None => symbole.iter().rev().find(|x| x.0 <= a).and_then(|x| x.1.clone()) };
            match (aus.last_mut(), &griff) {
                // zwei Pausen in einem Takt sind eine
                (Some(l), _) if toene.is_empty() && l.koepfe.is_empty() && !striche.contains(&a) => l.dauer += d,
                (_, Some(g)) => {
                    let mut t = toene.clone();
                    t.sort();
                    t.dedup();
                    aus.push(Element::neu(t.iter().map(|&m| Kopf { ton: g.ton(m), bogen }).collect(), d));
                }
                _ => aus.push(Element::neu(Vec::new(), d)),
            }
        }
        let mut st = self.clone();
        st.system_ersetzen(s, von, bis, Some(aus))?;
        Stueck::neu().lesen(&st.text()).map_err(|e| format!("so geht das Stueck nicht auf: {}", e))?;
        *self = st;
        Ok(())
    }

    /// Wo in System `s` eine Begleitung liegt: ein Violinschlüssel eine
    /// Oktave höher als ein Bassschlüssel.
    fn begleitung_hoehe(&self, s: usize, pos: i64) -> i32 {
        use Schluessel::*;
        match self.schluessel_an(s, pos) {
            Violin | ViolinHoch | Violin15 | Sopran | Mezzo | Franzoesisch => 12,
            _ => 0,
        }
    }

    fn begleitung_noten(&self, s: usize, von: i64, bis: i64, art: &str, symbole: &[(i64, Option<Griff>)]) -> Vec<Note> {
        // die Stellen: Taktanfänge, Schläge und Akkordwechsel; (eins, neu)
        let mut stellen: BTreeMap<i64, (bool, bool)> = BTreeMap::new();
        for t in self.takte_bis(bis).iter().filter(|t| t.ende() > von) {
            if t.start >= von { stellen.entry(t.start).or_default().0 = true; }
            for p in self.schlaege_im(t).into_iter().filter(|&p| p >= t.start.max(von) && p < bis) { stellen.entry(p).or_default(); }
        }
        for (p, _) in symbole.iter().filter(|x| x.0 >= von && x.0 < bis) { stellen.entry(*p).or_default().1 = true; }
        stellen.entry(von).or_default().1 = true;
        let liste: Vec<(i64, i64, bool, bool)> = {
            let v: Vec<(i64, (bool, bool))> = stellen.into_iter().collect();
            v.iter().enumerate().map(|(i, &(a, (eins, neu)))| (a, v.get(i + 1).map(|x| x.0).unwrap_or(bis), eins, neu)).collect()
        };
        let welcher = |p: i64| symbole.iter().rposition(|x| x.0 <= p);
        let mut aus: Vec<Note> = Vec::new();
        let mut davor: Option<Vec<i32>> = None;
        // (welches Symbol, wie viele Stücke seit dem Anschlag)
        let mut lauf: (Option<usize>, usize) = (None, 0);
        let mut zuletzt: Option<i32> = None;
        let mut lauf_bass = 0;
        for (i, &(a, b, eins, neu)) in liste.iter().enumerate() {
            let o = self.begleitung_hoehe(s, a);
            let nr = welcher(a);
            let Some(g) = nr.and_then(|n| symbole[n].1.as_ref()) else {
                aus.push((a, b - a, vec![], false, None));
                lauf = (None, 0);
                continue;
            };
            let frisch = neu || lauf.0 != nr || (eins && art != "hold");
            if frisch { lauf = (nr, 0); }
            let bass = 43 + o + (g.bass.1 - 43 - o).rem_euclid(12);
            let mut oben = lage(&g.oben, 55 + o, davor.as_deref());
            if oben.first().is_some_and(|&t| t <= bass) { oben.iter_mut().for_each(|t| *t += 12); }
            davor = Some(oben.clone());
            let voll: Vec<i32> = std::iter::once(bass).chain(oben.iter().copied()).collect();
            match art {
                "hold" => match aus.last_mut() {
                    Some(l) if !frisch && !eins && !l.2.is_empty() => l.1 += b - a,
                    Some(l) if !frisch && !l.2.is_empty() => { l.3 = true; let t = l.2.clone(); aus.push((a, b - a, t, false, None)); }
                    _ => aus.push((a, b - a, voll, false, None)),
                },
                "strum" => aus.push((a, b - a, voll, false, None)),
                "beat" => aus.push((a, b - a, if frisch { vec![bass] } else { oben.clone() }, false, None)),
                "walking" => {
                    // ein Lauf vom Bass durch die Töne des Akkords und zurück, hinab,
                    // wenn der Bass hoch liegt; vor einem neuen Akkord ein Halbton
                    // daneben (der Bass, der dem letzten Ton am nächsten liegt)
                    let nah = |pc: i32, o: i32| (40 + o..=57 + o).filter(|x| x.rem_euclid(12) == pc).min_by_key(|x| zuletzt.map_or((x - 43 - o).rem_euclid(12), |z| (x - z).abs())).unwrap_or(bass);
                    if lauf.1 == 0 { lauf_bass = nah(g.bass.1, o); }
                    let bass = lauf_bass;
                    let hinab = bass - (40 + o) > 9;
                    let mut auf: Vec<i32> = std::iter::once(bass).chain(g.oben.iter()
                        .map(|&q| if hinab { bass - (bass - q).rem_euclid(12) } else { bass + (q - bass).rem_euclid(12) }).filter(|&t| t != bass)).collect();
                    auf.sort();
                    if hinab { auf.reverse(); }
                    auf.dedup();
                    let kreis: Vec<i32> = auf.iter().copied().chain(auf.iter().rev().skip(1).take(auf.len().saturating_sub(2)).copied()).collect();
                    let naechster = liste.get(i + 1).and_then(|n| welcher(n.0).filter(|&k| k != nr.unwrap_or(usize::MAX) || n.3)).filter(|&k| symbole[k].1.is_some());
                    let (ton, nach) = match naechster {
                        Some(k) if lauf.1 > 0 => {
                            let ziel = nah(symbole[k].1.as_ref().unwrap().bass.1, self.begleitung_hoehe(s, b));
                            // (nicht derselbe Ton zweimal)
                            let t = if zuletzt.is_some_and(|z| z < ziel) { ziel - 1 } else { ziel + 1 };
                            (if zuletzt == Some(t) { 2 * ziel - t } else { t }, Some(k))
                        }
                        _ => (kreis[lauf.1 % kreis.len()], None),
                    };
                    zuletzt = Some(ton);
                    aus.push((a, b - a, vec![ton], false, nach));
                }
                _ => {
                    // gebrochen in Achteln, gezählt ab dem Anschlag (jeder Takt, jeder Akkord neu)
                    let folge: Vec<i32> = if art == "alberti" {
                        let (u, m, h) = (oben[0], oben[1.min(oben.len() - 1)], oben[oben.len() - 1]);
                        if oben.len() > 2 { vec![u, h, m, h] } else { vec![u, h] }
                    } else {
                        oben.iter().copied().chain(oben.iter().rev().skip(1).take(oben.len().saturating_sub(2)).copied()).collect()
                    };
                    let mut p = a;
                    while p < b {
                        let d = (PPQ / 2).min(b - p);
                        let k = lauf.1;
                        let ton = if art == "arpeggio" && k == 0 { bass } else if art == "arpeggio" { folge[(k - 1) % folge.len()] } else { folge[k % folge.len()] };
                        aus.push((p, d, vec![ton], false, None));
                        lauf.1 += 1;
                        p += d;
                    }
                    continue;
                }
            }
            lauf.1 += 1;
        }
        aus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    /// Die erste Stimme von System `s` als Notentext.
    fn begleitet(t: &str, s: usize, art: &str) -> String {
        let mut st = stueck(t);
        let ende = st.laenge();
        st.begleiten(s, 0, ende, art).unwrap();
        let text = st.text();
        let teil = text.split("staff=").nth(s).unwrap_or(&text).to_string();
        teil.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn schreibweise_nach_dem_akkord() {
        let g = griff("E").unwrap();
        assert_eq!(g.ton(68).text(), "g#4");
        let g = griff("Ab").unwrap();
        assert_eq!(g.ton(60).text(), "c4");
        assert_eq!(g.ton(63).text(), "eb4");
        let g = griff("Cdim7").unwrap();
        assert_eq!(g.ton(66).text(), "gb4");
        let g = griff("C+").unwrap();
        assert_eq!(g.ton(68).text(), "g#4");
        let g = griff("G7/B").unwrap();
        assert_eq!(g.ton(47).text(), "b2");
        assert!(!g.oben.contains(&11), "{:?}", g.oben);
        let g = griff("D/F#").unwrap();
        assert_eq!(g.ton(54).text(), "f#3");
        // der Bass, wie das Symbol ihn schreibt
        let g = griff("C/A#").unwrap();
        assert_eq!(g.ton(46).text(), "a#2");
        assert_eq!(g.ton(70).text(), "a#4");
    }

    #[test]
    fn sechs_arten() {
        let t = "\"C\"c5/2 e \"F\"f/4 a \"G7\"g/2 | \"C\"c5/1 | staff=2 clef=bass r/1 | r/1 |";
        let soll = [
            "<c3 g3 c4 e4>/1 | <f3 a3 c4 f4>/2 <g2 g3 b3 d4 f4>/2 | <c3 g3 c4 e4>/1 |",
            "c3/4 <g3 c4 e4>/4 <g3 c4 e4>/4 <g3 c4 e4>/4 | f3/4 <a3 c4 f4>/4 g2/4 <g3 b3 d4 f4>/4 | c3/4 <g3 c4 e4>/4 <g3 c4 e4>/4 <g3 c4 e4>/4 |",
            "<c3 g3 c4 e4>/4 <c3 g3 c4 e4>/4 <c3 g3 c4 e4>/4 <c3 g3 c4 e4>/4 | <f3 a3 c4 f4>/4 <f3 a3 c4 f4>/4 <g2 g3 b3 d4 f4>/4 <g2 g3 b3 d4 f4>/4 | <c3 g3 c4 e4>/4 <c3 g3 c4 e4>/4 <c3 g3 c4 e4>/4 <c3 g3 c4 e4>/4 |",
            "c3/8 g3/8 c4/8 e4/8 c4/8 g3/8 c4/8 e4/8 | f3/8 a3/8 c4/8 f4/8 g2/8 g3/8 b3/8 d4/8 | c3/8 g3/8 c4/8 e4/8 c4/8 g3/8 c4/8 e4/8 |",
            "g3/8 e4/8 c4/8 e4/8 g3/8 e4/8 c4/8 e4/8 | a3/8 f4/8 c4/8 f4/8 g3/8 f4/8 b3/8 f4/8 | g3/8 e4/8 c4/8 e4/8 g3/8 e4/8 c4/8 e4/8 |",
            // vor einem neuen Akkord ein Halbton daneben, geschrieben nach dem neuen
            "c3/4 e3/4 g3/4 gb3/4 | f3/4 f#3/4 g3/4 db3/4 | c3/4 e3/4 g3/4 e3/4 |",
        ];
        for (art, soll) in ARTEN.iter().zip(soll) { assert_eq!(begleitet(t, 1, art), format!("2 clef=bass {}", soll), "{}", art); }
        // ein neuer Akkord auf jedem Schlag: der Bass
        let t = "time=3/4 \"Am\"a4/2. | \"E\"b/4 \"E7\"d5 \"Am\"c | staff=2 clef=bass r/2. | r/2. |";
        assert_eq!(begleitet(t, 1, "beat"), "2 clef=bass a2/4 <a3 c4 e4>/4 <a3 c4 e4>/4 | e3/4 e3/4 a2/4 |");
        assert_eq!(begleitet(t, 1, "walking"), "2 clef=bass a2/4 c3/4 d#3/4 | e3/4 e3/4 a3/4 |");
        // liegt der Bass hoch, läuft die Linie hinab; nie derselbe Ton als Annäherung
        let t = "\"C\"c5/2 e5 | \"G\"d5/2 b4 | \"C\"c5/1 | staff=2 clef=bass r/1 | r/1 | r/1 |";
        assert_eq!(begleitet(t, 1, "walking"), "2 clef=bass c3/4 e3/4 g3/4 ab3/4 | g3/4 d3/4 b2/4 db3/4 | c3/4 e3/4 g3/4 e3/4 |");
    }

    #[test]
    fn gebunden_pausen_und_stellen() {
        // gehalten über den Taktstrich; N.C. und vor dem ersten Symbol schweigt es
        let t = "r/1 | \"C\"c5/1 | c5/1 | \"N.C.\"r/1 | r/1 | staff=2 r/1 | r/1 | r/1 | r/1 | r/1 |";
        assert_eq!(begleitet(t, 1, "hold"), "2 clef=treble r/1 | <c4 g4 c5 e5>/1~ | <c4 g4 c5 e5>/1 | r/1 | r/1 |");
        assert_eq!(begleitet(t, 1, "walking"), "2 clef=treble r/1 | c4/4 e4/4 g4/4 e4/4 | c4/4 e4/4 g4/4 e4/4 | r/1 | r/1 |");
        // jeder Takt beginnt mit dem Bass
        assert_eq!(begleitet(t, 1, "beat"), "2 clef=treble r/1 | c4/4 <g4 c5 e5>/4 <g4 c5 e5>/4 <g4 c5 e5>/4 | c4/4 <g4 c5 e5>/4 <g4 c5 e5>/4 <g4 c5 e5>/4 | r/1 | r/1 |");
        assert_eq!(begleitet(t, 1, "arpeggio"), "2 clef=treble r/1 | c4/8 g4/8 c5/8 e5/8 c5/8 g4/8 c5/8 e5/8 | c4/8 g4/8 c5/8 e5/8 c5/8 g4/8 c5/8 e5/8 | r/1 | r/1 |");
        // Auftakt, Wechsel mitten im Schlag
        let t = "partial=1/4 \"G\"d5/4 | \"C\"c5/2 \"F\"f5/8 \"G\"g5/8 a5/4 | staff=2 clef=bass r/4 | r/1 |";
        assert_eq!(begleitet(t, 1, "beat"), "2 clef=bass g2/4 | c3/4 <g3 c4 e4>/4 f3/8 g2/8 <b3 d4 g4>/4 |");
        assert_eq!(begleitet(t, 1, "alberti"), "2 clef=bass g3/8 d4/8 | g3/8 e4/8 c4/8 e4/8 a3/8 b3/8 g4/8 d4/8 |");
        // nur eine Stelle; was dort stand, geht
        let mut st = stueck("\"C\"c5/1 | \"G\"d5/1 | \"C\"c5/1 | staff=2 clef=bass r/1 | e3/1 | r/1 |");
        st.begleiten(1, 4 * PPQ, 8 * PPQ, "hold").unwrap();
        assert!(st.text().contains("staff=2 clef=bass\nr/1 | <g2 g3 b3 d4>/1 | r/1 |"), "{}", st.text());
        // im System mit den Symbolen bleiben sie
        let mut st = stueck("\"C\"c5/2 e5 | staff=2 r/1 |");
        st.begleiten(0, 0, 4 * PPQ, "beat").unwrap();
        assert!(st.text().contains("\"C\" c4/4 <g4 c5 e5>/4 <g4 c5 e5>/4 <g4 c5 e5>/4 |"), "{}", st.text());
        // geschrieben, wie die Klarinette liest
        let mut st = stueck("written=on \"C\"c5/1 | staff=2 part=\"Klarinette\" transpose=-2 r/1 |");
        st.begleiten(1, 0, 4 * PPQ, "strum").unwrap();
        assert!(st.text().ends_with("<d4 a4 d5 f#5>/4 <d4 a4 d5 f#5>/4 <d4 a4 d5 f#5>/4 <d4 a4 d5 f#5>/4 |\n"), "{}", st.text());
    }

    #[test]
    fn was_nicht_geht() {
        for (t, s, a, f) in [("c4/1 |", 0, "hold", "keine Akkordsymbole"),
                             ("\"C\"c4/1 | staff=2 clef=percussion bd/1 |", 1, "hold", "System 2 ist ein Schlagzeug"),
                             ("\"C\"c4/1 |", 0, "bossa", "style \"bossa\" -- erwartet hold, beat, strum, arpeggio, alberti oder walking")] {
            let mut st = stueck(t);
            let e = st.laenge();
            let fehler = st.begleiten(s, 0, e, a).unwrap_err();
            assert!(fehler.contains(f), "{}", fehler);
            assert_eq!(st.text(), stueck(t).text());
        }
    }

    #[test]
    fn lagen_mit_stimmfuehrung() {
        let c = lage(&[0, 4, 7], 55, None);
        assert_eq!(c, [55, 60, 64]);
        // F nach C: c bleibt, e und g gehen einen Schritt
        assert_eq!(lage(&[5, 9, 0], 55, Some(&c)), [57, 60, 65]);
        // G nach C: g bleibt
        assert_eq!(lage(&[7, 11, 2], 55, Some(&c)), [55, 59, 62]);
    }
}
