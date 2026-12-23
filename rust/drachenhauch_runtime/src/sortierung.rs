//! Texte ordnen, wie ein Mensch es erwartet (ARRAY_SORT_NATURAL, TEXT_COMPARE).
//!
//! `SORT` vergleicht Zeichennummern: "Zoo" vor "apfel", "Öl" hinter "Zoo",
//! "Datei 10" vor "Datei 9". Das bleibt so (schnell, und Programme bauen
//! darauf). Hier gilt die Ordnung eines Woerterbuchs (DIN 5007-1: ä wie a,
//! ß wie ss) und Ziffernfolgen zaehlen als Zahl.
//!
//! Verglichen wird in Stufen: erst die Buchstaben ohne Zeichen und ohne
//! Gross/klein samt den Zahlen, und nur bei Gleichstand der Rest. So steht
//! "Müller" neben "Muller", aber die beiden gelten nicht als derselbe Name.

use std::cmp::Ordering;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Ein Stueck des Schluessels. Die Reihenfolge der Arten ist die Ordnung:
/// Leerraum, Satzzeichen, Zahlen, Buchstaben.
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Stueck {
    Leer,
    Zeichen(char),
    /// Laenge ohne fuehrende Nullen, dann die Ziffern -- so vergleicht sich
    /// eine Zahl beliebiger Laenge, ohne je ueberzulaufen.
    Zahl(usize, String),
    Buchstabe(char),
}

fn schluessel(text: &str) -> Vec<Stueck> {
    let mut aus = Vec::with_capacity(text.len());
    let buchstabe = |c: char, aus: &mut Vec<Stueck>| aus.push(Stueck::Buchstabe(c));
    let mut z = text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).peekable();
    while let Some(c) = z.next() {
        match c {
            // Buchstaben, die sich nicht in Grundbuchstabe und Zeichen zerlegen
            'ß' => { buchstabe('s', &mut aus); buchstabe('s', &mut aus); }
            'æ' => { buchstabe('a', &mut aus); buchstabe('e', &mut aus); }
            'œ' => { buchstabe('o', &mut aus); buchstabe('e', &mut aus); }
            'ø' => buchstabe('o', &mut aus),
            'ł' => buchstabe('l', &mut aus),
            'đ' => buchstabe('d', &mut aus),
            '0'..='9' => {
                let mut ziffern = String::new();
                let mut n = Some(c);
                while let Some(d) = n {
                    if d != '0' || !ziffern.is_empty() { ziffern.push(d); }
                    n = z.next_if(char::is_ascii_digit);
                }
                aus.push(Stueck::Zahl(ziffern.len(), ziffern));
            }
            c if c.is_whitespace() => aus.push(Stueck::Leer),
            c if c.is_alphanumeric() => buchstabe(c, &mut aus),
            c => aus.push(Stueck::Zeichen(c)),
        }
    }
    aus
}

/// Gleichstand der Grundbuchstaben: erst ohne Zeichen vor mit ("Muller" vor
/// "Müller"), dann klein vor gross, zuletzt die Zeichennummern -- nur gleiche
/// Texte sind gleich, sonst haenge die Reihenfolge am Zufall.
fn feinheit(a: &str, b: &str) -> Ordering {
    let klein = |s: &str| s.to_lowercase();
    klein(a).cmp(&klein(b)).then_with(|| {
        let gross = |s: &str| s.chars().map(char::is_uppercase).collect::<Vec<_>>();
        gross(a).cmp(&gross(b))
    }).then_with(|| a.cmp(b))
}

pub fn vergleichen(a: &str, b: &str) -> Ordering {
    schluessel(a).cmp(&schluessel(b)).then_with(|| feinheit(a, b))
}

/// Ein ganzes Feld: der Schluessel wird je Text EINMAL gebildet, nicht je
/// Vergleich.
pub fn sortieren<T>(v: &mut [T], text: impl Fn(&T) -> &str) {
    let mut plan: Vec<(Vec<Stueck>, usize)> = v.iter().enumerate().map(|(i, x)| (schluessel(text(x)), i)).collect();
    plan.sort_by(|x, y| x.0.cmp(&y.0).then_with(|| feinheit(text(&v[x.1]), text(&v[y.1]))));
    // Platz i bekommt das Element plan[i]; an Ort und Stelle getauscht.
    let mut quelle: Vec<usize> = plan.into_iter().map(|(_, i)| i).collect();
    for i in 0..v.len() {
        let mut j = quelle[i];
        while j < i { j = quelle[j]; }
        v.swap(i, j);
        quelle[i] = j;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sortiert(v: &[&str]) -> Vec<String> {
        let mut v: Vec<String> = v.iter().map(|s| s.to_string()).collect();
        sortieren(&mut v, |s| s);
        v
    }

    #[test]
    fn umlaute_stehen_beim_grundbuchstaben() {
        assert_eq!(sortiert(&["Zoo", "Öl", "apfel", "Ofen", "Äpfel", "Straße", "Strasse", "Strand"]),
                   ["apfel", "Äpfel", "Ofen", "Öl", "Strand", "Strasse", "Straße", "Zoo"]);
        assert_eq!(sortiert(&["Müller", "Muller", "muller", "Mumm"]), ["muller", "Muller", "Müller", "Mumm"]);
        // auch zerlegt geschrieben (macOS-Dateinamen): o + Trema
        assert_eq!(vergleichen("O\u{308}l", "Ofen"), Ordering::Greater);
        assert_eq!(vergleichen("O\u{308}l", "Zoo"), Ordering::Less);
    }

    #[test]
    fn zahlen_zaehlen_als_zahl() {
        assert_eq!(sortiert(&["Datei 10", "Datei 9", "Datei", "Datei 010", "datei 1"]),
                   ["Datei", "datei 1", "Datei 9", "Datei 010", "Datei 10"]);
        assert_eq!(vergleichen("v99999999999999999999999", "v100000000000000000000000"), Ordering::Less);
        assert_eq!(sortiert(&["1.10", "1.9", "1"]), ["1", "1.9", "1.10"]);
    }

    #[test]
    fn nur_gleiche_texte_sind_gleich() {
        assert_eq!(vergleichen("Öl", "Öl"), Ordering::Equal);
        for (a, b) in [("Öl", "Ol"), ("a", "A"), ("007", "7"), ("ß", "ss"), ("a b", "a\tb")] {
            assert_ne!(vergleichen(a, b), Ordering::Equal, "{a:?} {b:?}");
            assert_eq!(vergleichen(a, b), vergleichen(b, a).reverse());
        }
    }

    #[test]
    fn das_feld_stimmt_mit_dem_vergleich_ueberein() {
        // viele Tauschwege: eine feste, durchmischte Folge
        let v: Vec<String> = (0..500u32).map(|i| format!("{} {}", ["Öl", "oel", "Zug", "ähre"][(i * 7 % 4) as usize], i * 263 % 500)).collect();
        let mut a = v.clone();
        let mut b = v;
        sortieren(&mut a, |s| s);
        b.sort_by(|x, y| vergleichen(x, y));
        assert_eq!(a, b);
    }
}
