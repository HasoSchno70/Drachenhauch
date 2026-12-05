//! Suchen: wo ein Motiv im Stück steht, genau oder versetzt, auf Wunsch mit
//! seinem Rhythmus.

use crate::modell::{Ergebnis, Schluessel, Stueck, MAX_STIMMEN, STUMM};

/// Gleiche Töne (sonst gleiche Abstände, also versetzt).
pub const TOENE: u32 = 1;
/// Gleiche Abstände, in jeder Lage.
pub const ABSTAENDE: u32 = 2;
/// Gleiche Notenwerte.
pub const RHYTHMUS: u32 = 4;

/// Ein Fund: Stelle und Länge (geschrieben), System und Stimme (ab 0) und um
/// wie viele Halbtöne das Gefundene höher steht als das Gesuchte.
#[derive(Clone, Debug, PartialEq)]
pub struct Fund {
    pub pos: i64,
    pub lang: i64,
    pub stimme: usize,
    pub versetzt: i32,
}

/// Was in einer Stimme klingt, als Linie: (Stelle, Dauer, oberster Ton);
/// übergebundene Töne sind einer, eine Pause ist `None`.
type Linie = Vec<(i64, i64, Option<i32>)>;

/// Die Wörter von `mode`.
pub fn art_lesen(t: &str) -> Result<u32, String> {
    let mut a = 0;
    for w in t.split_whitespace() {
        a |= match w.to_ascii_lowercase().as_str() {
            "pitches" => TOENE,
            "intervals" => ABSTAENDE,
            "rhythm" => RHYTHMUS,
            _ => return Err(w.to_string()),
        };
    }
    Ok(a)
}

impl Stueck {
    fn such_linie(&self, v: usize) -> Linie {
        let mut aus: Linie = Vec::new();
        let mut pos = 0;
        let mut gebunden = false;
        for e in self.ausgeschrieben(v) {
            let ton = (!e.koepfe.is_empty() && !e.unsichtbar && e.artikel & STUMM == 0).then(|| e.koepfe.iter().map(|k| k.ton.midi()).max().unwrap());
            match aus.last_mut() {
                Some(l) if gebunden && ton.is_some() && l.2 == ton => l.1 += e.dauer,
                _ => aus.push((pos, e.dauer, ton)),
            }
            gebunden = ton.is_some() && e.koepfe.iter().all(|k| k.bogen);
            pos += e.dauer;
        }
        aus
    }

    /// Wo die Noten von `gesucht` (Notentext) stehen, in jeder Stimme außer
    /// dem Schlagzeug: mit denselben Tönen (`TOENE`) oder denselben
    /// Abständen (`ABSTAENDE`), mit `RHYTHMUS` auch in denselben
    /// Notenwerten; ohne beides zählt nur der Rhythmus. Ein Akkord zählt mit
    /// seinem obersten Ton, eine Pause unterbricht.
    pub fn suchen(&self, gesucht: &str, art: u32) -> Ergebnis<Vec<Fund>> {
        let mut muster = Stueck::neu();
        muster.lesen(&format!("time=free {}", gesucht)).map_err(|e| format!("notes \"{}\" -- {}", gesucht, e))?;
        let m: Vec<(i64, i32)> = muster.such_linie(0).into_iter().filter_map(|(_, d, t)| Some((d, t?))).collect();
        if m.is_empty() { return Err(format!("notes \"{}\" -- erwartet Noten wie c5/4 d e", gesucht)); }
        let mut aus = Vec::new();
        for v in 0..self.stimmen.len() {
            if self.schluessel.get(v / MAX_STIMMEN) == Some(&Schluessel::Schlagzeug) { continue; }
            let l = self.such_linie(v);
            for i in 0..l.len() {
                let Some(erster) = l[i].2 else { continue };
                if i + m.len() > l.len() { break; }
                let versetzt = erster - m[0].1;
                let passt = (0..m.len()).all(|k| {
                    let (_, d, t) = l[i + k];
                    let Some(t) = t else { return false };
                    (art & RHYTHMUS == 0 || d == m[k].0)
                        && (art & TOENE == 0 || t == m[k].1)
                        && (art & ABSTAENDE == 0 || t - m[k].1 == versetzt)
                });
                if passt {
                    let ende = l[i + m.len() - 1].0 + l[i + m.len() - 1].1;
                    aus.push(Fund { pos: l[i].0, lang: ende - l[i].0, stimme: v, versetzt: if art & (TOENE | ABSTAENDE) == 0 { 0 } else { versetzt } });
                }
            }
        }
        aus.sort_by_key(|f| (f.pos, f.stimme));
        Ok(aus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::PPQ;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    /// Die Funde als "Schlag:System.Stimme+versetzt".
    fn funde(t: &str, gesucht: &str, art: &str) -> String {
        let f = stueck(t).suchen(gesucht, art_lesen(art).unwrap()).unwrap();
        f.iter().map(|f| format!("{}-{}:{}.{}{:+}", f.pos as f64 / PPQ as f64, (f.pos + f.lang) as f64 / PPQ as f64, f.stimme / MAX_STIMMEN + 1, f.stimme % MAX_STIMMEN + 1, f.versetzt)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn genau_versetzt_und_rhythmus() {
        // Bruder Jakob: zweimal c d e c, dann e f g
        let t = "c4/4 d e c | c d e c | e f g/2 | staff=2 clef=bass r/1 | g3/4 a b g | r/1 |";
        assert_eq!(funde(t, "c4 d e", "pitches"), "0-3:1.1+0 4-7:1.1+0");
        assert_eq!(funde(t, "c4 d e", "intervals"), "0-3:1.1+0 4-7:1.1+0 4-7:2.1-5");
        // die Rhythmen
        assert_eq!(funde(t, "e4/4 f g/2", "pitches rhythm"), "8-12:1.1+0");
        assert_eq!(funde(t, "e4/4 f g/4", "pitches rhythm"), "");
        assert_eq!(funde(t, "e4/4 f g/4", "pitches"), "8-12:1.1+0");
        assert_eq!(funde(t, "c4/4 c c/2", "rhythm"), "8-12:1.1+0");
    }

    #[test]
    fn linien_mit_boegen_pausen_akkorden() {
        // gebunden ist eine Note; eine Pause unterbricht; vom Akkord zählt der oberste
        let t = "c5/4~ c5/4 d5/2 | c5/4 r/4 d5/2 | <e4 g4 c5>/2 <f4 a4 d5>/2 | c5/2 d5/2 voice=2 c4/1 | c4/1 | c4/1 | e4/2 f#4/2 |";
        assert_eq!(funde(t, "c5/2 d5/2", "pitches rhythm"), "0-4:1.1+0 8-12:1.1+0 12-16:1.1+0");
        assert_eq!(funde(t, "c5 d5", "pitches"), "0-4:1.1+0 8-12:1.1+0 12-16:1.1+0");
        assert_eq!(funde(t, "c5 d5", "intervals"), "0-4:1.1+0 8-12:1.1+0 12-16:1.1+0 12-16:1.2-8");
        // Schlagzeug sucht es nicht
        assert_eq!(funde("c4/2 d4 | staff=2 clef=percussion c4/2 d4 |", "c4 d4", "pitches"), "0-4:1.1+0");
    }

    #[test]
    fn was_nicht_geht() {
        let s = stueck("c4/1 |");
        assert!(s.suchen("r/4", TOENE).unwrap_err().contains("erwartet Noten wie c5/4 d e"));
        assert!(s.suchen("quark", TOENE).unwrap_err().starts_with("notes \"quark\" -- "));
        assert_eq!(art_lesen("pitches Rhythm"), Ok(TOENE | RHYTHMUS));
        assert_eq!(art_lesen("pitch"), Err("pitch".into()));
    }
}
