//! Den Satz prüfen: Töne außerhalb des Umfangs eines Instruments, Quint- und
//! Oktavparallelen zwischen zwei Stimmen.

use crate::modell::{Ergebnis, Schluessel, Stueck, MAX_STIMMEN};
use crate::partitur::Instrument;

/// Was `SCORE_CHECK` sucht, als Nummer im Befund.
pub const UMFANG: u8 = 1;
pub const QUINTEN: u8 = 2;
pub const OKTAVEN: u8 = 3;

/// Der klingende Umfang eines Klangs nach General MIDI (ab 1), soweit ihn das
/// Modul kennt -- wie weit ein geübter Spieler kommt, nicht nur bequem.
pub fn gm_umfang(programm: u8) -> Option<(i32, i32)> {
    Some(match programm {
        1..=8 => (21, 108),                     // Klaviere, Cembalo, Clavinet
        9 => (60, 108),                         // Celesta
        10 => (79, 108),                        // Glockenspiel
        12 => (53, 89),                         // Vibraphon
        13 => (45, 96),                         // Marimba
        14 => (65, 108),                        // Xylophon
        15 => (60, 77),                         // Röhrenglocken
        17..=21 => (24, 96),                    // Orgeln
        22 | 24 => (41, 89),                    // Akkordeon, Bandoneon
        23 => (60, 96),                         // Mundharmonika
        25..=32 => (40, 88),                    // Gitarren
        33..=40 => (28, 67),                    // Bässe
        41 => (55, 103),                        // Violine
        42 => (48, 91),                         // Viola
        43 => (36, 76),                         // Violoncello
        44 => (28, 67),                         // Kontrabass
        47 => (23, 103),                        // Harfe
        48 => (40, 57),                         // Pauken
        49..=52 => (28, 103),                   // Streicher zusammen
        53..=55 => (40, 81),                    // Chor
        57 | 60 => (54, 82),                    // Trompete
        58 => (40, 72),                         // Posaune
        59 => (28, 65),                         // Tuba
        61 => (34, 77),                         // Horn
        62 => (28, 82),                         // Blechbläser zusammen
        65 => (56, 88),                         // Sopransaxophon
        66 => (49, 81),                         // Altsaxophon
        67 => (44, 76),                         // Tenorsaxophon
        68 => (36, 69),                         // Baritonsaxophon
        69 => (58, 91),                         // Oboe
        70 => (52, 81),                         // Englischhorn
        71 => (34, 75),                         // Fagott
        72 => (50, 94),                         // Klarinette
        73 => (74, 108),                        // Piccolo
        74 => (60, 96),                         // Flöte
        75 => (72, 98),                         // Blockflöte (Sopran)
        _ => return None,
    })
}

/// Ein Ton aus dem Notentext, nur Name und Oktave (`c4`, `f#5`, `bb2`).
pub fn ton_lesen(w: &str) -> Option<i32> {
    let z: Vec<char> = w.chars().collect();
    let stufe = [0, 2, 4, 5, 7, 9, 11]["cdefgab".find(z.first()?.to_ascii_lowercase()).or_else(|| (z[0].to_ascii_lowercase() == 'h').then_some(6))?];
    let mut i = 1;
    let mut alter = 0;
    while i < z.len() && matches!(z[i], '#' | 'b') { alter += if z[i] == '#' { 1 } else { -1 }; i += 1; }
    let oktave: i32 = z[i..].iter().collect::<String>().parse().ok().filter(|o| (0..=9).contains(o))?;
    if !(-2..=2).contains(&alter) { return None; }
    Some((oktave + 1) * 12 + stufe + alter).filter(|m| (0..=127).contains(m))
}

/// `range=c4-a5`: der Umfang als zwei MIDI-Töne.
pub fn umfang_lesen(v: &str) -> Ergebnis<(u8, u8)> {
    let falsch = || format!("range={} -- erwartet zwei Toene wie c4-a5 (der tiefste zuerst)", v);
    let (a, b) = v.split_once('-').ok_or_else(falsch)?;
    let (a, b) = (ton_lesen(a).ok_or_else(falsch)?, ton_lesen(b).ok_or_else(falsch)?);
    if a > b { return Err(falsch()); }
    Ok((a as u8, b as u8))
}

/// Ein MIDI-Ton als Name im Notentext (schwarze Tasten wie gewohnt: c#, eb, f#, ab, bb).
pub fn ton_text(m: i32) -> String {
    const NAME: [&str; 12] = ["c", "c#", "d", "eb", "e", "f", "f#", "g", "ab", "a", "bb", "b"];
    format!("{}{}", NAME[m.rem_euclid(12) as usize], m.div_euclid(12) - 1)
}

pub fn umfang_text((a, b): (u8, u8)) -> String { format!("{}-{}", ton_text(a as i32), ton_text(b as i32)) }

/// Ein Befund: wo (Beginn, Länge), in welchem System (ab 0), welche Regel,
/// mit welchem anderen System (Parallelen) und welcher Ton (Umfang).
#[derive(Clone, Debug, PartialEq)]
pub struct Befund {
    pub pos: i64,
    pub lang: i64,
    pub system: usize,
    pub regel: u8,
    pub anderes: Option<usize>,
    pub ton: Option<i32>,
}

/// Eine Linie: je Abschnitt Beginn, Ende und der klingende Ton (keiner bei
/// Pausen und Akkorden).
type Linie = Vec<(i64, i64, Option<i32>)>;

impl Stueck {
    /// Der Umfang eines Instruments: wie gesetzt (`range=`), sonst nach
    /// seinem Klang; keiner beim Schlagzeug und bei unbekanntem Klang.
    pub fn umfang_von(&self, i: &Instrument) -> Option<(i32, i32)> {
        if i.systeme.clone().all(|s| self.schluessel.get(s) == Some(&Schluessel::Schlagzeug)) { return None; }
        if let Some((_, &(a, b))) = self.umfaenge.range(i.systeme.clone()).next() { return Some((a as i32, b as i32)); }
        gm_umfang(self.programm_von(i))
    }

    /// Den Umfang eines Instruments setzen; `None`: wieder nach seinem Klang.
    pub fn instrument_umfang(&mut self, i: usize, umfang: Option<(u8, u8)>) {
        let r = self.instrumente()[i].systeme.clone();
        self.umfaenge.retain(|s, _| !r.contains(s));
        if let Some(u) = umfang { self.umfaenge.insert(r.start, u); }
    }

    /// Um so viel klingt, was in System `s` steht, höher als notiert.
    fn klingt_um(&self, s: usize) -> i32 { if self.geschrieben { self.versatz_in(s) } else { 0 } }

    fn linie(&self, v: usize) -> Linie {
        let s = v / MAX_STIMMEN;
        let um = self.klingt_um(s);
        let mut p = 0;
        self.ausgeschrieben(v).iter().map(|e| {
            let a = p;
            p += e.dauer;
            let ton = (e.koepfe.len() == 1 && !e.unsichtbar).then(|| e.koepfe[0].ton.midi() + um);
            (a, p, ton)
        }).collect()
    }

    /// Die Befunde der Regeln `regeln` (Bits `1 << UMFANG` usw.), nach Stelle.
    pub fn pruefen(&self, regeln: u32) -> Vec<Befund> {
        let mut aus = Vec::new();
        let schlagzeug = |s: usize| self.schluessel.get(s) == Some(&Schluessel::Schlagzeug);
        if regeln & 1 << UMFANG != 0 {
            for i in self.instrumente() {
                let Some((tief, hoch)) = self.umfang_von(&i) else { continue };
                for s in i.systeme.clone().filter(|&s| !schlagzeug(s)) {
                    let um = self.klingt_um(s);
                    for v in s * MAX_STIMMEN..((s + 1) * MAX_STIMMEN).min(self.stimmen.len()) {
                        let mut p = 0;
                        for e in &self.stimmen[v] {
                            let toene = e.koepfe.iter().map(|k| k.ton.midi() + um);
                            // der weiteste Ton draußen
                            if let Some(t) = toene.filter(|t| *t < tief || *t > hoch).max_by_key(|t| (*t - tief).abs().min((*t - hoch).abs())) {
                                aus.push(Befund { pos: p, lang: e.dauer, system: s, regel: UMFANG, anderes: None, ton: Some(t) });
                            }
                            p += e.dauer;
                        }
                    }
                }
            }
        }
        if regeln & (1 << QUINTEN | 1 << OKTAVEN) != 0 {
            let stimmen: Vec<usize> = (0..self.stimmen.len())
                .filter(|&v| !schlagzeug(v / MAX_STIMMEN) && self.stimmen[v].iter().any(|e| !e.koepfe.is_empty()))
                .collect();
            let linien: Vec<Linie> = stimmen.iter().map(|&v| self.linie(v)).collect();
            for a in 0..stimmen.len() {
                for b in a + 1..stimmen.len() {
                    aus.extend(parallelen(&linien[a], &linien[b], regeln).into_iter().map(|(pos, lang, regel)| {
                        Befund { pos, lang, system: stimmen[a] / MAX_STIMMEN, regel, anderes: Some(stimmen[b] / MAX_STIMMEN), ton: None }
                    }));
                }
            }
        }
        aus.sort_by_key(|b| (b.pos, b.system, b.regel, b.anderes));
        aus
    }
}

/// Was in einer Linie bei `t` klingt, und bis wann.
fn an(l: &Linie, t: i64) -> Option<(i32, i64)> {
    let i = l.partition_point(|x| x.1 <= t);
    l.get(i).filter(|x| x.0 <= t).and_then(|x| x.2.map(|m| (m, x.1)))
}

/// Quinten und Oktaven, die zwei Linien nacheinander bilden, während beide
/// sich bewegen: je (Beginn des ersten Klangs, Länge bis zum Ende des
/// zweiten, Regel). Gehen zwei Linien fast immer in Oktaven (oder Quinten)
/// zusammen, ist das eine Verdopplung und kein Fehler.
fn parallelen(a: &Linie, b: &Linie, regeln: u32) -> Vec<(i64, i64, u8)> {
    let mut stellen: Vec<i64> = a.iter().chain(b).map(|x| x.0).collect();
    stellen.sort_unstable();
    stellen.dedup();
    let mut funde: Vec<(i64, i64, u8)> = Vec::new();
    let (mut schritte, mut gleich) = (0, [0; 2]);
    let mut davor: Option<(i64, i32, i32)> = None;
    for &t in &stellen {
        let jetzt = an(a, t).zip(an(b, t));
        if let (Some((t0, x0, y0)), Some(((x1, ea), (y1, eb)))) = (davor, jetzt) {
            if x0 != x1 && y0 != y1 {
                schritte += 1;
                let (i0, i1) = ((x0 - y0).abs() % 12, (x1 - y1).abs() % 12);
                let regel = match (i0, i1) { (7, 7) => Some(QUINTEN), (0, 0) => Some(OKTAVEN), _ => None };
                if let Some(r) = regel {
                    gleich[(r - QUINTEN) as usize] += 1;
                    if regeln & 1 << r != 0 { funde.push((t0, ea.min(eb) - t0, r)); }
                }
            }
        }
        davor = jetzt.map(|((x, _), (y, _))| (t, x, y));
    }
    // eine Verdopplung: wenigstens vier Schritte, mehr als die Hälfte gleich
    funde.retain(|f| schritte < 4 || 2 * gleich[(f.2 - QUINTEN) as usize] <= schritte);
    funde
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::PPQ;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }
    fn befunde(t: &str) -> Vec<(f64, f64, usize, u8, Option<usize>, Option<i32>)> {
        stueck(t).pruefen(!0).into_iter()
            .map(|b| (b.pos as f64 / PPQ as f64, b.lang as f64 / PPQ as f64, b.system + 1, b.regel, b.anderes.map(|s| s + 1), b.ton)).collect()
    }

    #[test]
    fn toene_und_umfang_lesen() {
        assert_eq!((ton_lesen("c4"), ton_lesen("F#5"), ton_lesen("bb2"), ton_lesen("h3"), ton_lesen("c"), ton_lesen("x4")), (Some(60), Some(78), Some(46), Some(59), None, None));
        assert_eq!(umfang_lesen("g3-e7"), Ok((55, 100)));
        assert!(umfang_lesen("e7-g3").unwrap_err().contains("der tiefste zuerst"));
        assert!(umfang_lesen("g3").is_err());
        assert_eq!(umfang_text((55, 100)), "g3-e7");
        assert_eq!((ton_text(61), ton_text(46), ton_text(75)), ("c#4".to_string(), "bb2".to_string(), "eb5".to_string()));
    }

    #[test]
    fn umfang_im_notentext() {
        let s = stueck("part=\"Floete\" program=74 range=d4-a6 d4/1 | staff=2 part=\"Cello\" clef=bass program=43 c2/1 | staff=3 clef=percussion part=\"D\" bd/1 |");
        let i = s.instrumente();
        assert_eq!((s.umfang_von(&i[0]), s.umfang_von(&i[1]), s.umfang_von(&i[2])), (Some((62, 93)), Some((36, 76)), None));
        assert_eq!(gm_umfang(74), Some((60, 96)));
        assert!(s.text().contains("program=74 range=d4-a6"), "{}", s.text());
        assert_eq!(stueck(&s.text()).text(), s.text());
        let mut s = s;
        s.instrument_umfang(0, None);
        assert_eq!(s.umfang_von(&s.instrumente()[0]), Some((60, 96)));
        assert!(!s.text().contains("range="));
        // ein unbekannter Klang hat keinen
        assert_eq!(stueck("program=100 c4/1").umfang_von(&stueck("program=100 c4/1").instrumente()[0]), None);
        assert!(Stueck::neu().lesen("range=c4").unwrap_err().contains("zwei Toene"));
    }

    #[test]
    fn toene_ausserhalb_des_umfangs() {
        // die Floete reicht bis c7: d7 ist draussen, im Akkord der weiteste (e7)
        // das Cello reicht bis c2 hinab: b1 ist draussen
        let b = befunde("program=74 c5/4 d7 <c7 d7 e7>/2 | staff=2 clef=bass program=43 b1/1 |");
        assert_eq!(b, [(0.0, 4.0, 2, UMFANG, None, Some(35)), (1.0, 1.0, 1, UMFANG, None, Some(98)), (2.0, 2.0, 1, UMFANG, None, Some(100))]);
        // ein eigener Umfang gilt statt dem des Klangs
        assert_eq!(befunde("program=74 range=c5-g6 c5/4 d7 <b3 a3>/2 |").len(), 2);
        assert_eq!(befunde("program=74 <a3 b3 c4>/1 |"), [(0.0, 4.0, 1, UMFANG, None, Some(57))]);
        assert_eq!(befunde("program=74 range=c5-g6 a6/1 |"), [(0.0, 4.0, 1, UMFANG, None, Some(93))]);
        assert!(befunde("program=74 range=c5-g6 g6/1 |").is_empty());
    }

    #[test]
    fn quinten_und_oktaven() {
        // c-g nach d-a: Quinten; e-e nach f-f: Oktaven (auch eine Oktave auseinander)
        let b = befunde("c5/4 d e f | staff=2 clef=bass f3/4 g3 c4 d4 |");
        assert_eq!(b, [(0.0, 2.0, 1, QUINTEN, Some(2), None)]);
        let b = befunde("c5/4 e5 f5 a5 | staff=2 a3/4 e4 f4 c4 |");
        assert_eq!(b, [(1.0, 2.0, 1, OKTAVEN, Some(2), None)]);
        // ein liegender Ton, eine Pause oder ein Akkord unterbricht
        assert!(befunde("c5/4 d c d | staff=2 f4/4 f4 r f4 |").is_empty());
        assert!(befunde("c5/4 c6 c5 c6 | staff=2 c4/1 |").is_empty());
        assert!(befunde("c5/4 <d5 f5> c5 d5 | staff=2 f4/4 g4 r g4 |").is_empty());
        // Gegenbewegung in die Quinte (verdeckt ist keine Parallele)
        assert!(befunde("time=2/4 c5/4 d5 | staff=2 e4/4 g4 |").is_empty());
        // zwei Stimmen in einem System zaehlen auch, und eine Quinte ueber zwei Oktaven
        let b = befunde("g5/4 a5 b5 c6 | voice=2 c4/4 d4 g3 a3 |");
        assert_eq!(b, [(0.0, 2.0, 1, QUINTEN, Some(1), None)]);
        // eine Verdopplung (fast immer Oktaven) ist kein Fehler
        assert!(befunde("c5/4 d e f | g/4 a b c6 | staff=2 c4/4 d e f | g/4 a b c5 |").is_empty());
        // Schlagzeug zaehlt nicht
        assert!(befunde("c5/4 d e f | staff=2 clef=percussion bd/4 sn bd sn |").is_empty());
        // nur die gewaehlten Regeln
        let s = stueck("c5/4 d e f | staff=2 clef=bass f3/4 g3 c4 d4 |");
        assert!(s.pruefen(1 << OKTAVEN | 1 << UMFANG).is_empty());
    }

    #[test]
    fn geschrieben_zaehlt_der_klang() {
        // Klarinette in B: d5 geschrieben klingt c5, gegen f4 eine Quinte
        let mut s = stueck("time=2/4 transpose=-2 program=72 c5/4 d5 | staff=2 part=\"Fagott\" program=71 clef=bass f4/4 g4 |");
        let klingend = s.pruefen(!0);
        s.umschreiben(true).unwrap();
        assert_eq!(s.pruefen(!0), klingend);
        assert_eq!(klingend.len(), 1);
        assert_eq!(klingend[0].regel, QUINTEN);
    }
}
