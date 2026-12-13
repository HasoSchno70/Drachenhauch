//! Ein Text als Saetze aus Woertern und Zeichen, jedes Wort mit dem, was es
//! sein kann.
use crate::formen::{unten, Lexikon, Wort};

#[derive(Clone, Debug)]
pub struct Stueck {
    pub t: String,
    pub klein: String,
    pub von: usize,
    pub bis: usize,
    pub wort: bool,
    /// Wort oder Zahl am Satzanfang: das grosse Schreiben sagt nichts
    pub anfang: bool,
    pub bekannt: bool,
    /// "Schweisse" zu "Schweiss"
    pub dativ_e: bool,
    pub w: Wort,
}

impl Stueck {
    pub fn gross(&self) -> bool {
        self.t.starts_with(char::is_uppercase)
    }
}

const ABK: &[&str] = &["z", "b", "d", "h", "u", "a", "dr", "nr", "bzw", "usw", "ca", "st", "prof", "hr", "fr", "evtl", "ggf", "vgl", "s", "o", "etc", "inkl", "max", "min", "mio", "mrd", "jh", "chr", "v", "art", "abs"];

pub fn zerlegen(text: &str, lex: &Lexikon) -> Vec<Vec<Stueck>> {
    let z: Vec<(usize, char)> = text.char_indices().collect();
    let ende = |i: usize| z.get(i).map_or(text.len(), |x| x.0);
    let mut alle = vec![];
    let mut satz: Vec<Stueck> = vec![];
    let mut anfang = true;
    let mut i = 0;
    while i < z.len() {
        let c = z[i].1;
        if c.is_whitespace() {
            if c == '\n' && !satz.is_empty() {
                alle.push(std::mem::take(&mut satz));
                anfang = true;
            }
            i += 1;
            continue;
        }
        let a = i;
        if c.is_alphanumeric() {
            while i < z.len() {
                let d = z[i].1;
                let weiter = z.get(i + 1).is_some_and(|x| x.1.is_alphanumeric());
                if d.is_alphanumeric() || (matches!(d, '-' | '’' | '\'' | '.' | ',') && weiter && (matches!(d, '-' | '’' | '\'') || z[i - 1].1.is_ascii_digit())) || (d == '-' && i > a) {
                    i += 1
                } else {
                    break;
                }
            }
        } else {
            i += 1;
        }
        // "web.de", "main.dh": kein Wort, kein Satzende
        let mut adresse = false;
        while c.is_alphabetic() && i + 1 < z.len() && z[i].1 == '.' && z[i + 1].1.is_lowercase() && i > a + 1 {
            adresse = true;
            i += 1;
            while i < z.len() && (z[i].1.is_alphanumeric() || matches!(z[i].1, '-' | '_' | '/')) {
                i += 1;
            }
        }
        let t = &text[ende(a)..ende(i)];
        let wort = c.is_alphabetic() && !adresse;
        let mut w = Wort::default();
        let mut bekannt = false;
        let klein = if t.chars().filter(|c| c.is_uppercase()).count() > 1 { t.to_lowercase() } else { unten(t) };
        if wort {
            if let Some(x) = lex.genau(t) {
                w = x;
                bekannt = true;
            }
            if anfang && klein != t {
                if let Some(x) = lex.genau(&klein) {
                    w.dazu(&x);
                    bekannt = true;
                }
            }
            // "Fußende": im Lexikon nur als "der Fußende", gemeint ist das Ende
            if t.starts_with(char::is_uppercase) && (t.ends_with("ende") || t.ends_with("enden")) {
                if let Some(x) = lex.zusammen(t) {
                    w.haupt |= x.haupt;
                    bekannt = true;
                }
            }
            // "ein Vielfaches"
            if !anfang && t.starts_with(char::is_uppercase) && (w.haupt == 0 || t.ends_with("es")) {
                if let Some(x) = lex.genau(&klein).filter(|x| x.eigenschaft()) {
                    w.haupt |= x.eig[0] | x.eig[1] | x.eig[2];
                    bekannt = true;
                }
            }
            if !bekannt && t.starts_with(char::is_uppercase) {
                if let Some(x) = lex.zusammen(t) {
                    w = x;
                    bekannt = true;
                }
            }
        }
        // "das Zwischenspeichern": das Verb dahinter, nicht der Speicher
        if wort && bekannt && !anfang && t.ends_with('n') && t.starts_with(char::is_uppercase) && lex.genau(t).is_none() {
            let verb = klein.char_indices().skip(3).map(|x| x.0).filter(|p| klein.len() - p > 4).any(|p| lex.genau(&klein[p..]).is_some_and(|x| x.ist(crate::formen::art::INF)));
            if verb {
                w.haupt |= 0x0444;
            }
        }
        // "das Vierfache"
        if wort && !anfang && (klein.ends_with("fache") || klein.ends_with("fachen")) {
            w = Wort::default();
            bekannt = false;
        }
        let dativ_e = wort && t.ends_with('e') && lex.genau(&t[..t.len() - 1]).is_some_and(|x| x.haupt & 0x0500 != 0);
        satz.push(Stueck { dativ_e, t: t.to_string(), klein, von: ende(a), bis: ende(i), wort, anfang, bekannt, w });
        if c.is_alphanumeric() {
            anfang = false;
        }
        if matches!(c, '„' | '“' | '”' | '"' | '»' | '«' | '‚' | '‘' | ':' | '–' | '(' | '…' | '›' | '‹') {
            anfang = true;
        }
        if matches!(c, '.' | '!' | '?') {
            let abk = c == '.' && satz.len() > 1 && (ABK.contains(&satz[satz.len() - 2].klein.as_str()) || satz[satz.len() - 2].t.chars().all(|x| x.is_ascii_digit()));
            let mut j = i;
            while j < z.len() && matches!(z[j].1, '.' | '!' | '?' | '“' | '”' | '"' | '«' | '»' | '‘' | '…' | ')') {
                j += 1;
            }
            let gross = z[j..].iter().find(|x| !x.1.is_whitespace()).is_none_or(|x| !x.1.is_lowercase() && x.1 != ',');
            if !abk && gross {
                while i < j {
                    satz.push(Stueck { dativ_e: false, t: text[ende(i)..ende(i + 1)].into(), klein: String::new(), von: ende(i), bis: ende(i + 1), wort: false, anfang: false, bekannt: false, w: Wort::default() });
                    i += 1;
                }
                alle.push(std::mem::take(&mut satz));
                anfang = true;
            }
        }
    }
    if !satz.is_empty() {
        alle.push(satz);
    }
    alle
}
