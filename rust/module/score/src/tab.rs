//! Tabulatur (`clef=tab`): statt Köpfen stehen Bünde auf den Linien, eine je
//! Saite. Ein Tab-System ohne eigene Noten zeigt die Griffe des Systems
//! darüber -- gespielt und bearbeitet werden nur dessen Noten.

use std::collections::BTreeMap;

use crate::modell::{Element, Ergebnis, FLAGEOLETT, KREUZKOPF, ZIEHEN, ZUR_NAECHSTEN, Kopf, Schluessel, Stueck, MAX_STIMMEN, NAMEN, STAMM};
use crate::satz::{self, Teil};

/// Abstand zweier Saiten in Linienabständen.
pub const ABSTAND: f64 = 1.5;
/// So weit reicht das Griffbrett.
const BUENDE: i32 = 24;

pub const GITARRE: &[i32] = &[40, 45, 50, 55, 59, 64];
/// Bekannte Stimmungen, die tiefste Saite (die unterste Linie) zuerst.
const STIMMUNGEN: [(&str, &[i32]); 4] = [("guitar", GITARRE), ("dropd", &[38, 45, 50, 55, 59, 64]),
    ("bass", &[28, 33, 38, 43]), ("ukulele", &[67, 60, 64, 69])];

/// `tuning=bass` oder `tuning="d2 a2 d3 g3 a3 d4"`.
pub fn stimmung_lesen(v: &str) -> Ergebnis<Vec<i32>> {
    if let Some(s) = STIMMUNGEN.iter().find(|s| s.0 == v) { return Ok(s.1.to_vec()); }
    let fehler = || format!("tuning={} -- erwartet guitar, dropd, bass, ukulele oder die leeren Saiten von unten: tuning=\"d2 a2 d3 g3 a3 d4\"", v);
    let text = crate::modell::text_lesen("tuning", v).map_err(|_| fehler())?;
    let ton = |w: &str| -> Option<i32> {
        let stufe = NAMEN.iter().position(|&n| w.starts_with(n) || (n == 'b' && w.starts_with('h')))?;
        let rest = &w[1..];
        let vz = rest.trim_end_matches(|c: char| c.is_ascii_digit());
        let alter = match vz { "" => 0, "#" => 1, "b" => -1, _ => return None };
        let m = (rest[vz.len()..].parse::<i32>().ok()? + 1) * 12 + STAMM[stufe] + alter;
        (0..=127).contains(&m).then_some(m)
    };
    let toene: Vec<i32> = text.to_lowercase().split_whitespace().map(ton).collect::<Option<_>>().ok_or_else(fehler)?;
    if !(3..=10).contains(&toene.len()) { return Err(fehler()); }
    Ok(toene)
}

fn stimmung_text(t: &[i32]) -> String {
    if let Some(s) = STIMMUNGEN.iter().find(|s| s.1 == t) { return s.0.to_string(); }
    let namen = ["c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b"];
    let t: Vec<String> = t.iter().map(|m| format!("{}{}", namen[(m % 12) as usize], m / 12 - 1)).collect();
    format!("\"{}\"", t.join(" "))
}

/// Wo ein Ton gegriffen wird: die Saite (Stelle in der Stimmung, 0 unten), der Bund.
pub type Griff = Option<(usize, i32)>;

/// Der Griff eines Akkords (Töne aufsteigend). `fest`: je Ton die verlangte
/// Saite (1 ist die oberste Linie, 0: egal); `hand`: wo die Hand liegt. Jeder Ton
/// bekommt seine eigene Saite; gesucht ist wenig Spreizung nah an der Hand.
pub fn griff(toene: &[i32], fest: &[u8], stimmung: &[i32], hand: i32) -> Vec<Griff> {
    // Die Saiten steigen fast immer mit den Tönen; nur eine Stimmung wie die der
    // Ukulele (die tiefste Saite klingt hoch) braucht jede Reihenfolge.
    let steigend = stimmung.len() > 7 || stimmung.windows(2).all(|w| w[0] <= w[1]);
    let mut best: (i32, Vec<Griff>) = (i32::MAX, vec![None; toene.len()]);
    let mut jetzt: Vec<Griff> = Vec::new();
    suchen(toene, fest, stimmung, hand, steigend, &mut jetzt, &mut best);
    best.1
}

fn suchen(toene: &[i32], fest: &[u8], stimmung: &[i32], hand: i32, steigend: bool, jetzt: &mut Vec<Griff>, best: &mut (i32, Vec<Griff>)) {
    let i = jetzt.len();
    if i == toene.len() {
        let k = kosten(jetzt, hand);
        if k < best.0 { *best = (k, jetzt.clone()); }
        return;
    }
    let letzte = jetzt.iter().flatten().map(|g| g.0).max();
    for s in 0..stimmung.len() {
        let wahl = fest.get(i).copied().unwrap_or(0) as usize;
        if wahl > 0 && s + wahl != stimmung.len() { continue; }
        if steigend && letzte.is_some_and(|l| s <= l) || jetzt.iter().flatten().any(|g| g.0 == s) { continue; }
        let bund = toene[i] - stimmung[s];
        if !(0..=BUENDE).contains(&bund) { continue; }
        jetzt.push(Some((s, bund)));
        suchen(toene, fest, stimmung, hand, steigend, jetzt, best);
        jetzt.pop();
    }
    jetzt.push(None);
    suchen(toene, fest, stimmung, hand, steigend, jetzt, best);
    jetzt.pop();
}

fn kosten(g: &[Griff], hand: i32) -> i32 {
    let gegriffen: Vec<i32> = g.iter().flatten().map(|g| g.1).filter(|&b| b > 0).collect();
    let fehlt = 1000 * g.iter().filter(|g| g.is_none()).count() as i32;
    let Some(&lage) = gegriffen.iter().min() else { return fehlt };
    let hoch = *gegriffen.iter().max().unwrap();
    // was in vier Bünden ab der Hand liegt, kostet keinen Lagenwechsel
    let wechsel = (hand - lage).max(hoch - hand - 3).max(0);
    fehlt + gegriffen.iter().sum::<i32>() + 2 * wechsel + 40 * (hoch - lage - 3).max(0)
}

/// Wo die Hand nach einem Griff liegt.
fn hand_danach(g: &[Griff], hand: i32) -> i32 {
    let b = || g.iter().flatten().map(|g| g.1).filter(|&b| b > 0);
    match (b().min(), b().max()) {
        (Some(lage), Some(hoch)) => hand.min(lage).max(hoch - 3).max(1),
        _ => hand,
    }
}

impl Stueck {
    pub fn tab(&self, s: usize) -> bool { self.schluessel.get(s) == Some(&Schluessel::Tab) }
    /// Die leeren Saiten eines Tab-Systems, von unten.
    pub fn stimmung(&self, s: usize) -> &[i32] { self.stimmungen.get(&s).map(|t| t.as_slice()).unwrap_or(GITARRE) }
    pub fn stimmung_als_text(&self, s: usize) -> String {
        self.stimmungen.get(&s).map(|t| format!(" tuning={}", stimmung_text(t))).unwrap_or_default()
    }
    /// Die Höhe der Linien eines Systems.
    pub fn hoehe(&self, s: usize) -> f64 { if self.tab(s) { ABSTAND * (self.stimmung(s).len() - 1) as f64 } else { 4.0 } }
    /// Ein Tab-System ohne eigene Noten unter Noten desselben Instruments
    /// zeigt deren Griffe: das System darüber.
    pub fn tab_von(&self, s: usize) -> Option<usize> {
        let frei = self.tab(s) && s > 0 && !self.tab(s - 1) && !self.namen.contains_key(&s)
            && self.stimmen_von(s).all(|v| self.stimmen.get(v).is_none_or(|e| e.is_empty()));
        frei.then(|| s - 1)
    }

    /// Die Griffe der Teile eines Systems auf dem Tab-System `s`, in ihrer Folge.
    pub(crate) fn griffe(&self, teile: &[Teil], von: usize, s: usize) -> BTreeMap<usize, Vec<Griff>> {
        let klingt = self.instrumente().iter().find(|i| i.systeme.contains(&s)).map(|i| self.klingt(i)).unwrap_or(0);
        let auf_einer = self.auf_einer_saite(teile, von, s, klingt);
        let mut hand = 1;
        let mut aus = BTreeMap::new();
        for (k, t) in teile.iter().enumerate().filter(|(_, t)| t.system == von && !t.pause()) {
            if t.koepfe.iter().all(|k| k.fortsetzung) { continue; }
            let toene: Vec<i32> = t.koepfe.iter().map(|k| k.ton.midi() + klingt).collect();
            let g = griff(&toene, auf_einer.get(&k).unwrap_or(&t.saiten), self.stimmung(s), hand);
            hand = hand_danach(&g, hand);
            aus.insert(k, g);
        }
        aus
    }

    /// Aufschlagen, Abziehen und Rutschen gehen nur auf einer Saite: je Teil
    /// solcher Reihen einzelner Töne die Saite mit den kleinsten Bünden, auf der
    /// alle liegen (oder die verlangte).
    fn auf_einer_saite(&self, teile: &[Teil], von: usize, s: usize, klingt: i32) -> BTreeMap<usize, Vec<u8>> {
        let mut aus: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
        for (k, t) in teile.iter().enumerate().filter(|(_, t)| t.system == von && t.koepfe.len() == 1) {
            if aus.contains_key(&k) || t.koepfe[0].fortsetzung { continue; }
            let mut reihe = vec![k];
            let mut i = k;
            while let Some(n) = teile[i].naechster.filter(|&n| teile[n].koepfe.len() == 1 && teile[n].system == von) {
                let bindet = teile[i].koepfe[0].bogen;
                if !bindet && teile[i].artikel & ZUR_NAECHSTEN == 0 { break; }
                if !bindet { reihe.push(n); }
                i = n;
            }
            if reihe.len() < 2 { continue; }
            let verlangt = reihe.iter().find_map(|&k| teile[k].saiten.first().copied().filter(|&s| s > 0));
            let stimmung = self.stimmung(s);
            let summe = |saite: usize| -> Option<i32> {
                reihe.iter().map(|&k| Some(teile[k].koepfe[0].ton.midi() + klingt - stimmung[saite]).filter(|b| (0..=BUENDE).contains(b))).sum()
            };
            let frei = (0..stimmung.len()).filter(|&i| verlangt.is_none_or(|v| i + v as usize == stimmung.len()));
            if let Some((_, i)) = frei.filter_map(|i| summe(i).map(|b| (b, i))).min() {
                for k in reihe { aus.insert(k, vec![(stimmung.len() - i) as u8]); }
            }
        }
        aus
    }

    /// Für andere Programme: ein Tab-System, das die Noten darüber zeigt, bekommt
    /// sie selbst.
    pub fn tab_ausschreiben(&self) -> Stueck {
        let mut st = self.clone();
        for s in (0..self.systeme()).filter(|&s| self.tab_von(s).is_some()) {
            st.stimmen.resize(st.stimmen.len().max((s + 1) * MAX_STIMMEN), Vec::new());
            for (v, w) in self.stimmen_von(s - 1).zip(self.stimmen_von(s)) {
                st.stimmen[w] = self.stimmen.get(v).into_iter().flatten().map(|e| Element {
                    tuole: e.tuole, unsichtbar: e.unsichtbar, saiten: e.saiten.clone(), artikel: e.artikel & (ZUR_NAECHSTEN | KREUZKOPF | FLAGEOLETT | ZIEHEN.iter().sum::<u64>()),
                    ..Element::neu(e.koepfe.clone(), e.dauer)
                }).collect();
            }
        }
        st
    }

    /// Umgekehrt: hat ein Tab-System dieselben Noten wie das darüber, stehen sie
    /// nur dort -- sonst klänge alles doppelt. Eine Saite bleibt nur an der Note,
    /// wenn der Griff ohne sie ein anderer wäre.
    pub fn tab_falten(&mut self) {
        for s in 0..self.systeme() {
            if !self.tab(s) { continue; }
            let noten = |st: &Stueck, s: usize| {
                let mut n: Vec<(i64, i64, Vec<i32>)> = Vec::new();
                for v in st.stimmen_von(s) {
                    let mut p = 0;
                    for e in st.stimmen.get(v).into_iter().flatten() {
                        if !e.koepfe.is_empty() { n.push((p, e.dauer, e.koepfe.iter().map(|k: &Kopf| k.ton.midi()).collect())); }
                        p += e.dauer;
                    }
                }
                n.sort();
                n
            };
            if s > 0 && !self.tab(s - 1) && noten(self, s) == noten(self, s - 1) {
                for (v, w) in self.stimmen_von(s - 1).zip(self.stimmen_von(s)) {
                    let tab: Vec<Element> = self.stimmen.get_mut(w).map(std::mem::take).unwrap_or_default();
                    if let Some(st) = self.stimmen.get_mut(v) {
                        for (e, t) in st.iter_mut().zip(&tab) { if e.koepfe.len() == t.koepfe.len() { e.saiten = t.saiten.clone(); } }
                    }
                }
            }
            let von = self.tab_von(s).unwrap_or(s);
            // der Reihe nach wie beim Setzen: die Hand liegt, wo sie wirklich war
            let teile = satz::teile(self);
            let wirklich = self.griffe(&teile, von, s);
            let mut ohne = self.clone();
            for v in ohne.stimmen_von(von) { for e in ohne.stimmen.get_mut(v).into_iter().flatten() { e.saiten.clear(); } }
            if ohne.griffe(&satz::teile(&ohne), von, s) == wirklich { *self = ohne; continue; }
            let mut hand = 1;
            for (k, g) in wirklich {
                let (Some((v, i, _)), false) = (teile[k].element.and_then(|e| self.element_nr(e)), teile[k].saiten.is_empty()) else {
                    hand = hand_danach(&g, hand);
                    continue;
                };
                let toene: Vec<i32> = g.iter().zip(&teile[k].koepfe).map(|(g, k)| g.map(|(s2, b)| self.stimmung(s)[s2] + b).unwrap_or(k.ton.midi())).collect();
                if griff(&toene, &[], self.stimmung(s), hand) == g { self.stimmen[v][i].saiten.clear(); }
                hand = hand_danach(&g, hand);
            }
        }
    }
}

/// Die Teile auf eigenen Tab-Systemen: jeder Kopf auf seine Saite.
pub(crate) fn auf_saiten(st: &Stueck, teile: &mut [Teil]) {
    for s in (0..st.systeme()).filter(|&s| st.tab(s)) {
        let saiten = st.stimmung(s).len();
        let griffe = st.griffe(teile, s, s);
        for (k, t) in teile.iter_mut().enumerate().filter(|(_, t)| t.system == s) {
            t.tab = Some(saiten);
            t.vorschlaege.clear();
            let g = griffe.get(&k);
            for (i, kopf) in t.koepfe.iter_mut().enumerate() {
                kopf.griff = g.map(|g| g[i]);
                kopf.p = 8 - 3 * (saiten - 1 - g.and_then(|g| g[i]).map(|g| g.0).unwrap_or(0)) as i32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musicxml;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    const GITARRE: &[i32] = STIMMUNGEN[0].1;

    #[test]
    fn gitarrentechniken() {
        let t = "clef=treble8vb a3/8-ho b3 a3-gliss b3 g3/4-po d3 | a3/4~ a3/8-ho b3 <e3 g3>/4-x e4-bend2 | (c4/2-ho d4) staff=2 clef=tab".replace("(c4/2-ho d4)", "c4/2-ho( d4)");
        let s = stueck(&t);
        assert_eq!(s.text(), stueck(&s.text()).text());
        assert!(s.text().contains("-ho") && s.text().contains("-bend2"), "{}", s.text());
        // a b: auf der dritten Saite (2, 4), nicht b auf der leeren zweiten
        let b = |s: &Stueck| -> Vec<Vec<(usize, i32)>> {
            s.griffe(&satz::teile(s), 0, 1).values().map(|g| g.iter().flatten().map(|g| (6 - g.0, g.1)).collect()).collect()
        };
        let erwartet = vec![vec![(3, 2)], vec![(3, 4)], vec![(3, 2)], vec![(3, 4)], vec![(4, 5)], vec![(4, 0)], vec![(3, 2)], vec![(3, 4)], vec![(4, 2), (3, 0)]];
        assert_eq!(b(&s)[..9], erwartet);
        // eine verlangte Saite gilt für die Reihe
        assert_eq!(b(&stueck("clef=treble8vb a3/8-ho-s4 b3 r/2. staff=2 clef=tab")), vec![vec![(4, 7)], vec![(4, 9)]]);
        // der Bogen und die Buchstaben: in der Tabulatur, der Bogen auch über den Noten
        let z = satz::setzen(&s, 400.0);
        let w = |x: &str| z.woerter.iter().filter(|w| *w == x).count();
        assert_eq!((w("H"), w("P"), w("full")), (3, 1, 1));
        let allein = satz::setzen(&stueck("a3/8-ho b3-po a3 c4-bend1 r/2"), 400.0);
        assert_eq!(allein.woerter, ["H", "P", "½"]);
        // ein geschriebener Bogen wird nicht verdoppelt
        let dreiecke = |t: &str| satz::setzen(&stueck(t), 400.0).dreiecke.len();
        assert_eq!(dreiecke("a3/4-ho( b3) r/2"), dreiecke("a3/4-ho b3 r/2"));
        assert!(dreiecke("a3/4-ho b3 r/2") > dreiecke("a3/4 b3 r/2"));
        // MusicXML, hin und zurück
        let x = musicxml::schreiben(&s);
        assert_eq!(x.matches("<hammer-on type=\"start\"").count(), x.matches("<hammer-on type=\"stop\"").count());
        assert!(x.contains("<bend-alter>2</bend-alter>"));
        let zurueck = musicxml::lesen(&x, 0).unwrap();
        assert_eq!(b(&zurueck), b(&s));
        assert_eq!(zurueck.text(), s.text());
        // ohne eine Note danach führt nichts hin
        assert!(satz::teile(&stueck("a3/2-ho r/2"))[0].artikel == 0);
        let v = stueck("g4/2-vib a4-tr");
        assert_eq!(musicxml::lesen(&musicxml::schreiben(&v), 0).unwrap().text(), v.text());
    }

    #[test]
    fn gezogene_saite_klingt() {
        let t: Vec<(f64, f64)> = stueck("tempo=60 d4/1-bend2").ereignisse().iter().map(|e| (e[0], e[2])).collect();
        assert_eq!(t, vec![(0.0, 62.0), (0.25, 63.0), (0.375, 64.0)]);
        let t: f64 = stueck("d4/1-bend4").ereignisse().iter().map(|e| e[1]).sum();
        assert_eq!(t, 4.0);
    }

    #[test]
    fn griffe_finden() {
        let g = |t: &[i32], fest: &[u8], hand: i32| griff(t, fest, GITARRE, hand).into_iter().map(|g| g.map(|(s, b)| (6 - s, b)).unwrap_or((0, -1))).collect::<Vec<_>>();
        // C-Dur offen: x32010
        assert_eq!(g(&[48, 52, 55, 60, 64], &[], 1), vec![(5, 3), (4, 2), (3, 0), (2, 1), (1, 0)]);
        // G-Dur: 320003
        assert_eq!(g(&[43, 47, 50, 55, 59, 67], &[], 1), vec![(6, 3), (5, 2), (4, 0), (3, 0), (2, 0), (1, 3)]);
        // die Hand liegt im fünften Bund: e5 auf der obersten Saite, nicht anders möglich; c5 dort, nicht auf der ersten
        assert_eq!(g(&[72], &[], 5), vec![(1, 8)]);
        assert_eq!(g(&[60], &[], 5), vec![(3, 5)]);
        assert_eq!(g(&[60], &[], 1), vec![(2, 1)]);
        // lieber weiter oben als fünf Bünde gespreizt
        assert_eq!(g(&[48, 72], &[], 1), vec![(6, 8), (1, 8)]);
        // eine verlangte Saite gilt, eine unmögliche gibt keinen Griff
        assert_eq!(g(&[60], &[4], 1), vec![(4, 10)]);
        assert_eq!(g(&[60], &[1], 1), vec![(0, -1)]);
        // zu tief; zwei Töne, die nur auf einer Saite liegen
        assert_eq!(g(&[30], &[], 1), vec![(0, -1)]);
        assert_eq!(g(&[41, 42], &[], 1).iter().filter(|x| x.1 < 0).count(), 1);
        // Ukulele: die unterste Linie klingt hoch (0003)
        assert_eq!(griff(&[60, 64, 67, 72], &[], STIMMUNGEN[3].1, 1), vec![Some((1, 0)), Some((2, 0)), Some((0, 0)), Some((3, 3))]);
    }

    #[test]
    fn stimmungen_und_notentext() {
        let s = stueck("clef=treble8vb <c3 e g>/4 e4/4-s2 <a2 e3>/2-s0-s4-1 staff=2 clef=tab tuning=\"d2 a2 d3 g3 a3 d4\"");
        assert_eq!((s.stimmung(1), s.hoehe(0), s.hoehe(1)), (&[38, 45, 50, 55, 57, 62][..], 4.0, 7.5));
        assert_eq!((s.tab_von(1), s.tab_von(0)), (Some(0), None));
        assert!(s.text().contains("tuning=\"d2 a2 d3 g3 a3 d4\"") && s.text().contains("e4/4-s2") && s.text().contains("-1-s0-s4"), "{}", s.text());
        assert_eq!(stueck(&s.text()).text(), s.text());
        assert!(stueck("clef=tab tuning=bass e1/4").text().contains("clef=tab tempo=120 tuning=bass"));
        // ein eigenes hat seine Noten selbst
        assert_eq!(stueck("clef=treble c4/1 staff=2 clef=tab c4/1").tab_von(1), None);
        for (t, f) in [("tuning=harp", "guitar"), ("tuning=\"e2 x\"", "guitar"), ("c4/4 clef=tab", "vor der ersten Note"), ("clef=tab c4/4 clef=bass", "vor der ersten Note"), ("c4/4-s11", "Saite 11"), ("c4/4-s1-s2", "Saiten")] {
            let m = Stueck::neu().lesen(t).unwrap_err();
            assert!(m.contains(f), "{}: {}", t, m);
        }
    }

    #[test]
    fn tabulatur_ueber_musicxml() {
        let s = stueck("clef=treble8vb <c3 e g>/4 e4/4-s2 {3 c4/8 d e } r/4 | a3/1 | staff=2 clef=tab tuning=dropd");
        let x = musicxml::schreiben(&s);
        // die Griffe stehen für andere Programme in der Tabulatur
        assert!(x.contains("<sign>TAB</sign>") && x.contains("<staff-lines>6</staff-lines>") && x.contains("<tuning-step>D</tuning-step>"), "{}", x);
        assert!(x.contains("<string>2</string>\n            <fret>5</fret>"), "{}", x);
        // zurück: keine Note doppelt, dieselbe Saite, sonst keine
        let z = musicxml::lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
        assert_eq!(z.ereignisse().len(), s.ereignisse().len());
        // eine eigene Tabulatur bleibt eine
        let e = stueck("clef=tab tuning=bass e1/4 g a/2-s4 |");
        assert_eq!(musicxml::lesen(&musicxml::schreiben(&e), 0).unwrap().text(), e.text());
    }

    #[test]
    fn tabulatur_im_satz() {
        let zahlen = |z: &satz::Satz, ab: f64| -> Vec<char> {
            let mut g: Vec<_> = z.glyphen.iter().filter(|g| g[4] == 1.0 && g[2] > ab && g[1] > 4.0 && char::from_u32(g[0] as u32).unwrap().is_ascii_digit()).collect();
            g.sort_by(|a, b| (a[1], a[2]).partial_cmp(&(b[1], b[2])).unwrap());
            g.iter().map(|g| char::from_u32(g[0] as u32).unwrap()).collect()
        };
        let s = stueck("clef=treble8vb <c3 e g>/4 e4/4-s2 g4/2~ | g4/1 | staff=2 clef=tab");
        let z = satz::setzen(&s, 60.0);
        // Akkord von oben (0, 2, 3), e auf der zweiten Saite im 5. Bund, g im 3.; die Fortsetzung nicht noch einmal
        assert_eq!(zahlen(&z, 7.5), vec!['0', '2', '3', '5', '3']);
        // ein gehaltener Ton im Akkord steht nicht noch einmal da
        assert_eq!(zahlen(&satz::setzen(&stueck("<c4~ e>/2 <c4 g>/2 | staff=2 clef=tab"), 60.0), 7.5).len(), 3);
        // sechs Linien, hinter jeder Zahl unterbrochen
        let mut ys: Vec<i64> = z.linien.iter().filter(|l| l[1] == l[3] && l[1] > 7.9 && l[4] == 0.13).map(|l| (l[1] * 100.0).round() as i64).collect();
        assert_eq!(ys.len(), 6 + 5);
        ys.sort(); ys.dedup();
        assert_eq!(ys.len(), 6);
        assert!(ys.windows(2).all(|w| w[1] - w[0] == 150));
        // anklicken lässt sich auch die Zahl
        let g = z.glyphen.iter().find(|g| g[0] as u32 == '5' as u32 && g[4] == 1.0).unwrap();
        assert_eq!(z.treffer_bei(g[1], g[2]), 1);
        // ein eigenes System: die Hälse unter den Linien, keine Köpfe, keine Tonart
        let z = satz::setzen(&stueck("key=D clef=tab e4/8 f g a <c3 e g c4 e>/2 |"), 60.0);
        assert!(!z.glyphen.iter().any(|g| g[4] == 0.0), "{:?}", z.glyphen);
        assert!(z.linien.iter().filter(|l| l[0] == l[2] && l[4] == 0.12).all(|l| l[1].min(l[3]) > 7.5));
        // eine ganze Pause hängt an einer Saite
        let z = satz::setzen(&stueck("clef=tab R | c4/1 |"), 60.0);
        let pause = z.glyphen.iter().find(|g| g[4] == 0.0).unwrap();
        assert!((z.rechteck(0).unwrap()[1] + 0.1 - 3.0).abs() < 0.2, "{:?} {:?}", z.rechteck(0), pause);
        // was sich nicht greifen lässt, ist ein Fragezeichen
        assert!(satz::setzen(&stueck("clef=tab c2/1 |"), 60.0).glyphen.iter().any(|g| g[0] as u32 == '?' as u32));
    }
}
