//! Deutsche Grammatik pruefen fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md): Artikel, Faelle, Verben, leicht Verwechseltes,
//! mit Vorschlaegen. Alles laeuft im Programm, das Woerterbuch steckt in der
//! Bibliothek. `satz.rs` zerlegt den Text, `formen.rs` ist das Woerterbuch,
//! die Regeln stehen in `regeln.rs`, `verb.rs`, `valenz.rs`, `teilsatz.rs`,
//! `satzbau.rs`, `umbau.rs`, `wendung.rs`, `stark.rs` und `wechsel.rs`, die
//! Vorschlaege macht `vorschlag.rs`; hier nur die Anbindung.
//!
//! ```basic
//! IMPORT "grammar"
//! DIM g AS GRAMMAR = GRAMMAR_NEW()
//! DIM i AS INTEGER
//! FOR i = 0 TO GRAMMAR_CHECK(g, "Sie kam ohne ihrem Mantel.") - 1
//!     PRINT GRAMMAR_MESSAGE$(g, i); ": "; JOIN$(GRAMMAR_SUGGESTIONS(g, i), " | ")
//! NEXT
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-grammar.md.

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};
use std::sync::OnceLock;

mod beugen;
mod formen;
mod regeln;
mod satz;
mod satzbau;
mod stark;
mod teilsatz;
mod umbau;
mod valenz;
mod verb;
mod vorschlag;
mod wechsel;
mod wendung;

use regeln::REGELN;

const GRAMMAR: u32 = 0;

/// Das Woerterbuch ist fuer alle Pruefer dasselbe; es liegt fertig in der
/// Bibliothek, aufgebaut wird nur die kleine Tafel der Lesarten.
fn lexikon() -> &'static formen::Lexikon {
    static LEX: OnceLock<formen::Lexikon> = OnceLock::new();
    LEX.get_or_init(formen::Lexikon::neu)
}

/// Grundformen und Beugungsmuster; gelesen erst, wenn jemand danach fragt
fn beugung() -> &'static beugen::Beugung {
    static BEUGUNG: OnceLock<beugen::Beugung> = OnceLock::new();
    BEUGUNG.get_or_init(beugen::Beugung::neu)
}

/// Ein Fund, gezaehlt in Zeichen des Textes, den das Programm gab
struct Stelle {
    ab: i64,
    laenge: i64,
    regel: &'static str,
    grund: String,
    neu: Vec<String>,
}

struct Pruefer {
    /// abgeschaltete Regeln, nach ihrer Nummer in `REGELN`
    aus: [bool; REGELN.len()],
    /// Zeichen, die es uebergeht ("*" und "_" in Markdown)
    ohne: String,
    stellen: Vec<Stelle>,
}

impl Pruefer {
    fn neu() -> Pruefer { Pruefer { aus: [false; REGELN.len()], ohne: String::new(), stellen: vec![] } }

    fn pruefen(&mut self, text: &str) {
        self.stellen.clear();
        let lex = lexikon();
        // der Text ohne die uebergangenen Zeichen, dazu je Byte die Nummer
        // seines Zeichens im ganzen Text
        let mut rein = String::with_capacity(text.len());
        let mut nr: Vec<u32> = Vec::with_capacity(text.len() + 1);
        for (n, c) in text.chars().enumerate() {
            if !self.ohne.contains(c) {
                rein.push(c);
                nr.resize(rein.len(), n as u32);
            }
        }
        // wo ein Zeichen beginnt, im ganzen Text
        let ganz: Vec<usize> = if self.ohne.is_empty() { vec![] } else { text.char_indices().map(|x| x.0).chain([text.len()]).collect() };
        for s in satz::zerlegen(&rein, lex) {
            for f in regeln::pruefen(&rein, &s, lex) {
                if regel_nr(f.regel).is_some_and(|n| self.aus[n]) {
                    continue;
                }
                let (mut ab, mut bis) = (nr[f.von] as usize, nr[f.bis - 1] as usize + 1);
                // "ging *lief* nach", ein Wort faellt weg: der Stern dahinter
                // gehoert dann zur Stelle, sonst bliebe er allein stehen
                if !ganz.is_empty() && f.neu.iter().any(|n| n.split(' ').count() != text[ganz[ab]..ganz[bis]].split(' ').count()) {
                    let (zu, auf) = self.offen(&text[ganz[ab]..ganz[bis]]);
                    if let Some(z) = auf.last().filter(|z| text[ganz[bis]..].starts_with(z.as_str())) {
                        bis += z.chars().count();
                    } else if let Some(z) = zu.first().filter(|z| text[..ganz[ab]].ends_with(z.as_str())) {
                        ab -= z.chars().count();
                    }
                }
                let neu = if bis - ab == rein[f.von..f.bis].chars().count() { f.neu } else { f.neu.iter().map(|n| self.mit_zeichen(&text[ganz[ab]..ganz[bis]], n)).collect() };
                self.stellen.push(Stelle { ab: ab as i64, laenge: (bis - ab) as i64, regel: f.regel, grund: f.grund, neu });
            }
        }
        self.stellen.sort_by_key(|s| s.ab);
    }

    /// Die uebergangenen Zeichen der Stelle in den Vorschlag setzen:
    /// "den *alte* Mann", "den alten Mann" -> "den *alten* Mann".
    /// Passt die Zahl der Woerter nicht, behaelt jedes Wort, das bleibt, seine
    /// Zeichen; was dann offen bliebe, steht um den Vorschlag herum.
    fn mit_zeichen(&self, alt: &str, neu: &str) -> String {
        let a: Vec<&str> = alt.split(' ').collect();
        let n: Vec<&str> = neu.split(' ').collect();
        if a.len() != n.len() {
            let kern = |x: &str| x.trim_matches(|c| self.ohne.contains(c)).to_string();
            let mit = n.iter().map(|n| a.iter().find(|a| kern(a) == *n).unwrap_or(n).to_string()).collect::<Vec<_>>().join(" ");
            let (zu, auf) = self.offen(alt);
            return if self.offen(&mit) == (zu.clone(), auf.clone()) { mit } else { format!("{}{neu}{}", auf.concat(), zu.concat()) };
        }
        let eins = |(a, n): (&&str, &&str)| {
            let vorn = a.len() - a.trim_start_matches(|c| self.ohne.contains(c)).len();
            let kern = a.trim_matches(|c| self.ohne.contains(c)).len();
            format!("{}{n}{}", &a[..vorn], &a[vorn + kern..])
        };
        a.iter().zip(&n).map(eins).collect::<Vec<_>>().join(" ")
    }

    /// Welche Zeichen hier nur enden und welche nur beginnen: "ging *lief"
    /// laesst einen Stern offen, "ging *lief*" keinen
    fn offen(&self, s: &str) -> (Vec<String>, Vec<String>) {
        let (mut zu, mut auf): (Vec<String>, Vec<String>) = (vec![], vec![]);
        for w in s.split(' ') {
            let ohne_vorn = w.trim_start_matches(|c| self.ohne.contains(c));
            let vorn = &w[..w.len() - ohne_vorn.len()];
            let hinten = &ohne_vorn[ohne_vorn.trim_end_matches(|c| self.ohne.contains(c)).len()..];
            if !vorn.is_empty() {
                auf.push(vorn.to_string());
            }
            if !hinten.is_empty() && auf.last().is_some_and(|a| a == hinten) {
                auf.pop();
            } else if !hinten.is_empty() {
                zu.push(hinten.to_string());
            }
        }
        (zu, auf)
    }
}

fn regel_nr(name: &str) -> Option<usize> { REGELN.iter().position(|r| r.0.eq_ignore_ascii_case(name)) }

// ---------------------------------------------------------------- Befehle

fn pruefer<'a>(r: &Ruf<'a>) -> Result<&'a mut Pruefer, Fehler> { r.handle(0, GRAMMAR) }

fn regel(r: &Ruf, i: usize) -> Result<usize, Fehler> {
    let name = r.text(i)?;
    regel_nr(name).ok_or_else(|| r.fehler(&format!("die Regel '{}' gibt es nicht -- es gibt {}", name, REGELN.iter().map(|x| x.0).collect::<Vec<_>>().join(", "))))
}

/// Der Fund am Argument 1
fn stelle<'a>(r: &Ruf<'a>) -> Result<&'a Stelle, Fehler> {
    let p = pruefer(r)?;
    let i = r.ganz(1)?;
    let n = p.stellen.len();
    usize::try_from(i).ok().and_then(|i| p.stellen.get(i)).ok_or_else(|| r.fehler(&if n == 0 { format!("den Fund {} gibt es nicht, es gibt keinen", i) } else { format!("den Fund {} gibt es nicht (0 bis {})", i, n - 1) }))
}

fn new(r: &mut Ruf) -> Result<(), Fehler> {
    let s = if r.anzahl() > 0 { r.text(0)? } else { "de" };
    if !s.eq_ignore_ascii_case("de") {
        return Err(r.fehler(&format!("die Sprache '{}' gibt es nicht, nur de", s)));
    }
    r.gib_handle(GRAMMAR, Box::new(Pruefer::neu()));
    Ok(())
}
fn free(r: &mut Ruf) -> Result<(), Fehler> { r.handle_frei(0, GRAMMAR).map(|_| ()) }

fn check(r: &mut Ruf) -> Result<(), Fehler> {
    let p = pruefer(r)?;
    p.pruefen(r.text(1)?);
    r.gib_ganz(p.stellen.len() as i64);
    Ok(())
}
fn count(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(pruefer(r)?.stellen.len() as i64); Ok(()) }
fn start(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(stelle(r)?.ab); Ok(()) }
fn length(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(stelle(r)?.laenge); Ok(()) }
fn message(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(&stelle(r)?.grund); Ok(()) }
fn rule(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(stelle(r)?.regel); Ok(()) }
fn suggestions(r: &mut Ruf) -> Result<(), Fehler> {
    let w: Vec<Wert> = stelle(r)?.neu.iter().map(|s| Wert::Text(s.clone())).collect();
    r.gib_feld(typ::STRING, &w)
}

fn rules(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_feld(typ::STRING, &REGELN.iter().map(|x| Wert::Text(x.0.to_string())).collect::<Vec<_>>())
}
fn rule_title(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(REGELN[regel(r, 0)?].1); Ok(()) }
fn set_rule(r: &mut Ruf) -> Result<(), Fehler> {
    let p = pruefer(r)?;
    p.aus[regel(r, 1)?] = !r.schalter(2)?;
    Ok(())
}
fn get_rule(r: &mut Ruf) -> Result<(), Fehler> {
    let p = pruefer(r)?;
    r.gib_bool(!p.aus[regel(r, 1)?]);
    Ok(())
}
fn set_ignore(r: &mut Ruf) -> Result<(), Fehler> {
    let p = pruefer(r)?;
    let t = r.text(1)?;
    if let Some(c) = t.chars().find(|c| c.is_alphanumeric() || c.is_whitespace()) {
        return Err(r.fehler(&format!("chars nimmt nur Zeichen wie * und _, nicht '{}'", c)));
    }
    p.ohne = t.to_string();
    Ok(())
}
fn get_ignore(r: &mut Ruf) -> Result<(), Fehler> { r.gib_text(&pruefer(r)?.ohne); Ok(()) }

fn knows(r: &mut Ruf) -> Result<(), Fehler> {
    let t = r.text(0)?;
    let l = lexikon();
    r.gib_bool(l.genau(t).is_some() || l.genau(&formen::unten(t)).is_some() || t.starts_with(char::is_uppercase) && l.zusammen(t).is_some());
    Ok(())
}

fn base_forms(r: &mut Ruf) -> Result<(), Fehler> {
    let w: Vec<Wert> = beugung().grundformen(r.text(0)?, lexikon()).into_iter().map(Wert::Text).collect();
    r.gib_feld(typ::STRING, &w)
}
fn inflect(r: &mut Ruf) -> Result<(), Fehler> {
    let w: Vec<Wert> = in_der_form(r.text(0)?, r.text(1)?).into_iter().map(Wert::Text).collect();
    r.gib_feld(typ::STRING, &w)
}

fn inflect_group(r: &mut Ruf) -> Result<(), Fehler> {
    let w: Vec<Wert> = gruppe_in_der_form(r.text(0)?, r.text(1)?).into_iter().map(Wert::Text).collect();
    r.gib_feld(typ::STRING, &w)
}

/// `grund` wie das letzte Wort von `wie`; was davor steht, sagt, welcher Fall
/// gemeint ist: "Sie sah die Maedchen", "mit dem alten Haus"
fn in_der_form(grund: &str, wie: &str) -> Vec<String> {
    let w: Vec<&str> = wie.split_whitespace().collect();
    let Some((wort, davor)) = w.split_last() else { return vec![] };
    beugung().beugen(grund, wort, umgebung(davor), lexikon())
}

/// Wie `in_der_form`, samt Artikel und Eigenschaftswoertern davor: "Bahn" wie
/// "und der Zug" ist "die Bahn". "der Bahn" gibt es auch, aber in einem
/// anderen Fall -- den merkt sich nur, wer das alte Hauptwort noch kennt.
fn gruppe_in_der_form(grund: &str, wie: &str) -> Vec<String> {
    let lex = lexikon();
    let wie = wie.trim_end();
    // "welcher" fuehrt das Woerterbuch als Fuerwort; es beugt sich wie "dieser"
    for (welch, dies) in [("welche", "diese"), ("Welche", "Diese")] {
        if let Some((vorn, hinten)) = wie.rsplit_once(welch) {
            let l = gruppe_in_der_form(grund, &format!("{vorn}{dies}{hinten}"));
            return l.into_iter().map(|g| if g.starts_with(dies) { g.replacen(dies, welch, 1) } else { g }).collect();
        }
    }
    let saetze = satz::zerlegen(wie, lex);
    let Some(s) = saetze.last() else { return vec![] };
    let alt = regeln::Satz { text: wie, lex, s, funde: vec![] };
    let Some((ab, faelle)) = alt.gruppe_am_ende() else { return vec![] };
    let bis = s.len() - 1;
    let mut aus: Vec<String> = vec![];
    for f in in_der_form(grund, wie) {
        let text = format!("{}{f}", &wie[..s[bis].von]);
        let saetze = satz::zerlegen(&text, lex);
        let Some(s) = saetze.last().filter(|x| x.len() == bis + 1) else { continue };
        let neu = regeln::Satz { text: &text, lex, s, funde: vec![] };
        let l = if neu.gruppe_ab(ab).or_else(|| neu.gruppe(ab, None, true)).is_some_and(|g| g.lage & faelle != 0) {
            vec![neu.wortlaut(ab, bis).to_string()]
        } else {
            let l = neu.gruppe_richtig(ab, ab, bis, faelle);
            if l.is_empty() { neu.gruppe_gebeugt(ab, bis, faelle) } else { l }
        };
        // nur was davor steht, zieht mit: das Hauptwort ist schon gebeugt
        for g in l {
            if g.split_whitespace().last() == Some(f.as_str()) && !aus.contains(&g) {
                aus.push(g);
            }
        }
    }
    aus
}

/// Faelle, die Verhaeltniswort, Artikel und Eigenschaftswoerter vor einem
/// Hauptwort zulassen
fn umgebung(davor: &[&str]) -> formen::Lage {
    let lex = lexikon();
    let mut lage = formen::ALLES;
    let mut dazu = |l: formen::Lage| {
        if l != 0 && lage & l != 0 {
            lage &= l;
        }
    };
    let mut artikel = false;
    for (n, wort) in davor.iter().rev().enumerate() {
        let k = formen::unten(wort.trim_end_matches(','));
        let eins = regeln::verschmolzen(&k) | regeln::verhaelt(&k);
        if eins != 0 {
            dazu(eins);
            break;
        }
        let Some(w) = lex.genau(&k) else { break };
        // "dem Mann, der Frauen": hinter dem Komma beginnt etwas Neues
        if artikel || w.begl == 0 && !w.eigenschaft() || wort.ends_with(',') && (n == 0 || w.begl != 0) {
            break;
        }
        artikel = w.begl != 0;
        dazu(if artikel { w.begl } else { w.eig[0] | w.eig[1] | w.eig[2] });
    }
    lage
}

modul!("grammar",
    befehle: [
        befehl!("GRAMMAR_NEW", "GRAMMAR_NEW(language: STRING = \"de\") AS GRAMMAR", new),
        befehl!("GRAMMAR_FREE", "GRAMMAR_FREE(grammar: GRAMMAR)", free),
        befehl!("GRAMMAR_CHECK", "GRAMMAR_CHECK(grammar: GRAMMAR, text: STRING) AS INTEGER", check),
        befehl!("GRAMMAR_COUNT", "GRAMMAR_COUNT(grammar: GRAMMAR) AS INTEGER", count),
        befehl!("GRAMMAR_START", "GRAMMAR_START(grammar: GRAMMAR, index: INTEGER) AS INTEGER", start),
        befehl!("GRAMMAR_LENGTH", "GRAMMAR_LENGTH(grammar: GRAMMAR, index: INTEGER) AS INTEGER", length),
        befehl!("GRAMMAR_MESSAGE$", "GRAMMAR_MESSAGE$(grammar: GRAMMAR, index: INTEGER) AS STRING", message),
        befehl!("GRAMMAR_RULE$", "GRAMMAR_RULE$(grammar: GRAMMAR, index: INTEGER) AS STRING", rule),
        befehl!("GRAMMAR_SUGGESTIONS", "GRAMMAR_SUGGESTIONS(grammar: GRAMMAR, index: INTEGER) AS ARRAY OF STRING", suggestions),
        befehl!("GRAMMAR_RULES", "GRAMMAR_RULES() AS ARRAY OF STRING", rules),
        befehl!("GRAMMAR_RULE_TITLE$", "GRAMMAR_RULE_TITLE$(rule: STRING) AS STRING", rule_title),
        befehl!("GRAMMAR_SET_RULE", "GRAMMAR_SET_RULE(grammar: GRAMMAR, rule: STRING, on: BOOLEAN)", set_rule),
        befehl!("GRAMMAR_GET_RULE", "GRAMMAR_GET_RULE(grammar: GRAMMAR, rule: STRING) AS BOOLEAN", get_rule),
        befehl!("GRAMMAR_SET_IGNORE", "GRAMMAR_SET_IGNORE(grammar: GRAMMAR, chars: STRING)", set_ignore),
        befehl!("GRAMMAR_GET_IGNORE$", "GRAMMAR_GET_IGNORE$(grammar: GRAMMAR) AS STRING", get_ignore),
        befehl!("GRAMMAR_KNOWS", "GRAMMAR_KNOWS(word: STRING) AS BOOLEAN", knows),
        befehl!("GRAMMAR_BASE_FORMS", "GRAMMAR_BASE_FORMS(word: STRING) AS ARRAY OF STRING", base_forms),
        befehl!("GRAMMAR_INFLECT", "GRAMMAR_INFLECT(base: STRING, like: STRING) AS ARRAY OF STRING", inflect),
        befehl!("GRAMMAR_INFLECT_GROUP", "GRAMMAR_INFLECT_GROUP(base: STRING, like: STRING) AS ARRAY OF STRING", inflect_group),
    ],
    arten: [art!("GRAMMAR", "GRAMMAR_FREE", Pruefer)],
    abi: 2);

doku!(
    befehle: [
        ("GRAMMAR_NEW", "ein Prüfer für deutsche Texte", "a checker for German texts"),
        ("GRAMMAR_FREE", "den Prüfer freigeben", "frees the checker"),
        ("GRAMMAR_CHECK", "prüft einen Text und sagt, wie viele Fehler es fand", "checks a text and returns the number of mistakes found"),
        ("GRAMMAR_COUNT", "wie viele Fehler die letzte Prüfung fand", "how many mistakes the last check found"),
        ("GRAMMAR_START", "wo der Fund beginnt, in Zeichen ab 0 (wie MID$)", "where the finding starts, in characters from 0 (like MID$)"),
        ("GRAMMAR_LENGTH", "wie viele Zeichen der Fund lang ist", "how many characters the finding covers"),
        ("GRAMMAR_MESSAGE$", "was dort nicht stimmt, in einem deutschen Satz", "what is wrong there, as a German sentence"),
        ("GRAMMAR_RULE$", "der Name der Regel, etwa case oder person", "the name of the rule, such as case or person"),
        ("GRAMMAR_SUGGESTIONS", "was an der Stelle stehen könnte, das Beste zuerst", "what could stand there, the best first"),
        ("GRAMMAR_RULES", "die Namen aller Regeln", "the names of all rules"),
        ("GRAMMAR_RULE_TITLE$", "was eine Regel prüft, als deutscher Text für Einstellungen", "what a rule checks, as a German text for settings"),
        ("GRAMMAR_SET_RULE", "eine Regel ein- oder ausschalten", "switches a rule on or off"),
        ("GRAMMAR_GET_RULE", "ist die Regel eingeschaltet?", "is the rule switched on?"),
        ("GRAMMAR_SET_IGNORE", "Zeichen, die es übergeht, etwa * und _ in Markdown", "characters it passes over, such as * and _ in Markdown"),
        ("GRAMMAR_GET_IGNORE$", "die Zeichen, die es übergeht", "the characters it passes over"),
        ("GRAMMAR_KNOWS", "kennt das Wörterbuch dieses Wort?", "does the dictionary know this word?"),
        ("GRAMMAR_BASE_FORMS", "die Grundformen eines Worts: zu ging gehen, zu Häuser Haus", "the base forms of a word: gehen for ging, Haus for Häuser"),
        ("GRAMMAR_INFLECT", "die Grundform base in der Form, die like hat: laufen wie ging ist lief; like darf mit den Wörtern davor beginnen", "the base form base in the form that like has: laufen like ging is lief; like may start with the words before it"),
        ("GRAMMAR_INFLECT_GROUP", "das Hauptwort base samt Artikel und Eigenschaftswörtern in dem Fall, in dem like endet: Bahn wie der alte Zug ist die alte Bahn; leer, wenn like nicht so endet", "the noun base with article and adjectives in the case like ends in: Bahn like der alte Zug is die alte Bahn; empty if like does not end that way"),
    ],
    meldungen: [
        ("die Sprache '{}' gibt es nicht, nur de", "there is no language '{}', only de"),
        ("die Regel '{}' gibt es nicht -- es gibt {}", "there is no rule '{}' -- there are {}"),
        ("den Fund {} gibt es nicht (0 bis {})", "there is no finding {} (0 to {})"),
        ("den Fund {} gibt es nicht, es gibt keinen", "there is no finding {}, there are none"),
        ("chars nimmt nur Zeichen wie * und _, nicht '{}'", "chars takes only characters such as * and _, not '{}'"),
    ]);

#[cfg(test)]
mod tests {
    use super::*;

    fn funde(text: &str) -> Vec<(String, &'static str, String)> {
        let mut p = Pruefer::neu();
        p.pruefen(text);
        let z: Vec<char> = text.chars().collect();
        p.stellen.iter().map(|s| (z[s.ab as usize..(s.ab + s.laenge) as usize].iter().collect(), s.regel, s.neu.first().cloned().unwrap_or_default())).collect()
    }

    /// Je Zeile: Satz | Stelle | Regel | erster Vorschlag
    const FALSCH: &str = include_str!("../pruefung/falsch.txt");
    /// Nichts davon darf sich melden
    const RICHTIG: &str = include_str!("../pruefung/richtig.txt");

    #[test]
    fn falsche_saetze() {
        let mut nicht = vec![];
        for z in FALSCH.lines().filter(|z| !z.trim().is_empty() && !z.starts_with("//")) {
            let t: Vec<&str> = z.split('|').map(|x| x.trim()).collect();
            let soll = vec![(t[1].to_string(), t[2].to_string(), t[3].to_string())];
            let ist: Vec<(String, String, String)> = funde(t[0]).into_iter().map(|x| (x.0, x.1.to_string(), x.2)).collect();
            if ist != soll {
                nicht.push(format!("{}\n  soll {:?}\n  ist  {:?}", t[0], soll, ist));
            }
        }
        assert!(nicht.is_empty(), "\n{}", nicht.join("\n"));
    }

    #[test]
    fn richtige_saetze() {
        let nicht: Vec<String> = RICHTIG.lines().filter(|z| !z.starts_with("//")).filter(|z| !funde(z).is_empty()).map(|z| format!("{} {:?}", z, funde(z))).collect();
        assert!(nicht.is_empty(), "\n{}", nicht.join("\n"));
    }

    fn grund(w: &str) -> String { beugung().grundformen(w, lexikon()).join(" ") }
    fn wie(g: &str, w: &str) -> String { in_der_form(g, w).join("|") }

    #[test]
    fn grundformen() {
        let nicht: Vec<String> = [
            ("ging", "gehen"),
            ("Ging", "gehen"),
            ("gegangen", "gehen gegangen"),
            ("aufzubrechen", "aufbrechen"),
            ("war", "sein"),
            ("isst", "essen"),
            ("aufgebrochen", "aufbrechen aufgebrochen"),
            ("Häusern", "Haus"),
            ("Glockentürme", "Glockenturm"),
            ("schönsten", "schön"),
            ("größer", "groß"),
            ("dunklen", "dunkel"),
            ("hohes", "hoch"),
            ("verlorene", "verloren"),
            ("lächelnder", "lächelnd"),
            ("Beamten", "Beamte beamen"),
            ("Alter", "Alter Alte alt altern"),
            ("Drachenhauch", "Drachenhauch"),
            ("xyzzy", ""),
            ("", ""),
        ]
        .iter()
        .filter(|(w, soll)| grund(w) != *soll)
        .map(|(w, _)| format!("{w}: {}", grund(w)))
        .collect();
        assert!(nicht.is_empty(), "\n{}", nicht.join("\n"));
    }

    #[test]
    fn beugen() {
        let nicht: Vec<String> = [
            ("laufen", "ging", "lief"),
            ("laufen", "Ging", "Lief"),
            ("laufen", "geht", "läuft|lauft"),
            ("laufen", "gegangen", "gelaufen"),
            ("aufbrechen", "ging", "aufbrach|brach auf"),
            ("aufbrechen", "gehen", "aufbrechen|brechen auf"),
            ("zugreifen", "ging", "zugriff|griff zu"),
            ("eilen", "gingst", "eiltest"),
            ("sein", "ging", "war"),
            ("bleiben", "war", "blieb"),
            ("Gebäude", "Häusern", "Gebäuden"),
            ("Hütte", "Hauses", "Hütte"),
            ("Bau", "Hauses", "Baues"),
            ("Göre", "Mädchen", "Göre|Gören"),
            ("Göre", "Sie sah die Mädchen", "Gören"),
            ("Göre", "das kleine, müde Mädchen", "Göre"),
            ("Mensch", "Der Mann", "Mensch"),
            ("Mensch", "Sie ging mit dem alten Mann", "Menschen"),
            ("Mensch", "im Mann", "Menschen"),
            ("Mensch", "Als er kam, Mann", "Mensch|Menschen"),
            ("laufen", "Sie ging", "lief"),
            ("Kirchturm", "Häusern", "Kirchtürmen"),
            ("Mensch", "Mann", "Mensch|Menschen"),
            ("hübsch", "schönsten", "hübschsten"),
            ("gut", "schöner", "guter|besser"),
            ("dunkel", "schönen", "dunklen"),
            ("hoch", "großes", "hohes"),
            ("lila", "rotes", "lila"),
            ("verloren", "schöne", "verlorene"),
            ("schön", "verlorene", "schöne"),
            ("flugs", "schnell", "flugs"),
            ("flugs", "schnelle", ""),
            ("detektieren", "gesehen", ""),
            ("äußerst", "sehr", "äußerst"),
            ("Haus", "ging", ""),
            ("gehen", "Haus", ""),
            ("Fremde", "Alter", "Fremder|Fremde|Fremden"),
            ("Greis", "Alten", "Greis|Greises|Greise|Greisen"),
        ]
        .iter()
        .filter(|(g, w, soll)| wie(g, w) != *soll)
        .map(|(g, w, _)| format!("{g} wie {w}: {}", wie(g, w)))
        .collect();
        assert!(nicht.is_empty(), "\n{}", nicht.join("\n"));
    }

    #[test]
    fn gruppe_beugen() {
        let nicht: Vec<String> = [
            ("Bahn", "der Zug", "die Bahn"),
            ("Bahn", "Der Zug", "Die Bahn"),
            ("Bahn", "fahren, und der Zug", "die Bahn"),
            ("Bahn", "Er sah den alten Zug", "die alte Bahn"),
            ("Bahn", "mit dem Zug", "der Bahn"),
            ("Bahn", "ein schneller Zug", "eine schnelle Bahn"),
            ("Bahn", "des Zuges", "der Bahn"),
            ("Bahn", "ein langer, leerer Zug", "eine lange, leere Bahn"),
            ("Zug", "in der langen leeren Bahn", "dem langen leeren Zug"),
            ("Kahn", "eine lange, leere Bahn", "ein langer, leerer Kahn|einen langen, leeren Kahn"),
            ("Bahn", "die Züge", "die Bahnen"),
            ("Weg", "auf der Straße", "dem Weg"),
            ("Wald", "Er lief in die Stadt", "den Wald"),
            ("Gegend", "Dunkler Wald", "Dunkle Gegend"),
            ("Wald", "Er mag dunkle Gegend", "dunklen Wald|dunkler Wald"),
            ("Straße", "Welcher Weg", "Welche Straße"),
            ("Straße", "dieser Weg", "diese Straße"),
            ("Straße", "manchem Weg", "mancher Straße"),
            ("Bahn", "er nahm Zug", ""),
            ("Wald", "Er rief, und das Haus", "der Wald|den Wald"),
            ("Wald", "Er sah Wiesen und das Haus", "den Wald|der Wald"),
            ("Hütte", "Das alte Haus", "Die alte Hütte"),
            ("Gebäude", "das alte Haus", "das alte Gebäude"),
            ("Bahn", "Zug", ""),
            ("Bahn", "im Zug", "in der Bahn"),
            ("Gebäude", "im alten Haus", "im alten Gebäude"),
            ("Straße", "vom nassen Weg", "von der nassen Straße"),
            ("Zug", "zur Bahn", "zum Zug"),
            ("Bahn", "der Zug fuhr", ""),
            ("laufen", "der Zug", ""),
            ("Bahn", "", ""),
        ]
        .iter()
        .filter(|(g, w, soll)| gruppe_in_der_form(g, w).join("|") != *soll)
        .map(|(g, w, _)| format!("{g} wie {w}: {}", gruppe_in_der_form(g, w).join("|")))
        .collect();
        assert!(nicht.is_empty(), "\n{}", nicht.join("\n"));
    }

    #[test]
    fn jede_regel_hat_einen_satz() {
        for (r, _) in REGELN {
            assert!(FALSCH.lines().any(|z| z.split('|').nth(2).is_some_and(|x| x.trim() == *r)), "kein Satz zu {r}");
        }
    }

    #[test]
    fn vorschlaege_der_reihe_nach() {
        // am Satzanfang zuerst, wer es tut; "das Schulen" meint niemand
        let mut p = Pruefer::neu();
        p.pruefen("Das kleinen Mädchen weinte. Ich gehe in das Schule.");
        let l: Vec<String> = p.stellen.iter().map(|x| x.neu.join(", ")).collect();
        assert_eq!(l, ["Das kleine Mädchen, Die kleinen Mädchen, Dem kleinen Mädchen, Den kleinen Mädchen", "die Schule, der Schule"]);
    }

    #[test]
    fn stellen_in_zeichen() {
        // Umlaute und Emoji vor der Stelle: gezaehlt wird in Zeichen
        let mut p = Pruefer::neu();
        p.pruefen("Überrascht 🐉 schwieg er. Für seinem Vater tat er es.");
        assert_eq!((p.stellen.len(), p.stellen[0].ab, p.stellen[0].laenge), (1, 25, 16));
    }

    #[test]
    fn uebergangene_zeichen() {
        let mut p = Pruefer::neu();
        p.ohne = "*_".into();
        p.pruefen("*Er* nahm seinen **alte** Mantel.");
        assert_eq!((p.stellen.len(), p.stellen[0].ab, p.stellen[0].laenge), (1, 10, 22));
        assert_eq!(p.stellen[0].neu[0], "seinen **alten** Mantel");
        // die Sterne am Rand gehoeren nicht zur Stelle
        p.pruefen("Er kam *ohne ihrem Mantel*.");
        assert_eq!((p.stellen[0].ab, p.stellen[0].laenge, p.stellen[0].neu[0].as_str()), (8, 17, "ohne ihren Mantel"));
    }

    /// Faellt ein Wort weg, darf kein Stern allein stehen bleiben
    #[test]
    fn uebergangene_zeichen_fallen_mit() {
        let mut p = Pruefer::neu();
        p.ohne = "*_".into();
        let mut setzen = |t: &str| {
            p.pruefen(t);
            assert_eq!(p.stellen.len(), 1, "{t}");
            let s = &p.stellen[0];
            let z: Vec<char> = t.chars().collect();
            let teil = |a: usize, b: usize| z[a..b].iter().collect::<String>();
            let (ab, bis) = (s.ab as usize, (s.ab + s.laenge) as usize);
            s.neu.iter().map(|n| format!("{}{n}{}", teil(0, ab), teil(bis, z.len()))).collect::<Vec<_>>()
        };
        assert_eq!(setzen("Er ging *lief* nach Hause."), ["Er *lief* nach Hause.", "Er ging nach Hause."]);
        assert_eq!(setzen("Er **ging** lief nach Hause."), ["Er lief nach Hause.", "Er **ging** nach Hause."]);
        assert_eq!(setzen("*Er ging* lief nach Hause."), ["*Er lief* nach Hause.", "*Er ging* nach Hause."]);
        assert_eq!(setzen("Er ging *lief nach Hause*."), ["Er *lief nach Hause*.", "Er *ging nach Hause*."]);
        assert_eq!(setzen("Er *ging lief* nach Hause."), ["Er *lief* nach Hause.", "Er *ging* nach Hause."]);
        assert_eq!(setzen("Er ging lief nach Hause."), ["Er lief nach Hause.", "Er ging nach Hause."]);
    }

    #[test]
    fn regel_aus() {
        let mut p = Pruefer::neu();
        p.aus[regel_nr("case").unwrap()] = true;
        p.pruefen("Sie kam ohne ihrem Mantel.");
        assert_eq!(p.stellen.len(), 0);
    }

    /// Kein Text darf es umwerfen: Saetze zerschnitten, vertauscht, ohne Ende.
    #[test]
    fn beliebiges() {
        let alles = format!("{FALSCH}{RICHTIG}");
        let w: Vec<&str> = alles.split_whitespace().collect();
        let mut p = Pruefer::neu();
        p.ohne = "*_".into();
        let mut z: u64 = 7;
        for _ in 0..20000 {
            let mut t = String::new();
            for _ in 0..12 {
                z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                t.push_str(w[(z >> 33) as usize % w.len()]);
                t.push_str(["", " ", " ", " ", ", ", ". ", "\n", "* ", "ß", "’"][(z >> 20) as usize % 10]);
            }
            p.pruefen(&t);
            for s in &p.stellen {
                assert!(s.ab >= 0 && s.laenge > 0 && (s.ab + s.laenge) as usize <= t.chars().count(), "{t}");
            }
        }
        for t in ["", " ", "\n\n", ".", "„", "Der", "der", "und und", "- ", "1.", "zu", "Nachdem", "*"] {
            p.pruefen(t);
        }
    }
}
