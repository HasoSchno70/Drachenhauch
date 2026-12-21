//! `dhrt ki` (englisch `dhrt ai`) -- der Leitfaden fuer KI-Assistenten und
//! die Befehlsliste zum Nachschlagen, in der Fassung dieser Laufzeit.
//!
//! Sprachmodelle kennen Drachenhauch kaum: sie raten QBasic-Formen, zaehlen
//! `MID$` ab 1 und erfinden Befehlsnamen. Der Leitfaden (`docs/ki.md`,
//! `docs/en/ki.md`) sagt auf einer Seite, was anders ist; die Befehlsliste
//! kommt aus dem eingebetteten Index (`compiler::builtin_eintraege`), die
//! Kurzbeschreibungen aus dem Hover (`lsp::builtin_doku`) -- also genau die
//! Befehle, die diese Laufzeit kennt. Alte Zweitnamen (`namen::NEU`) fehlen
//! absichtlich: ein Assistent soll die aktuellen schreiben.
//!
//!     dhrt ki                       der Leitfaden
//!     dhrt ki befehle [wort ...]    Befehle mit Signatur und Kurztext
//!     dhrt ki voll                  Leitfaden + alle Signaturen (llms-small.txt)
//!     ... -o datei                  in eine Datei (UTF-8) statt auf die Konsole

use std::collections::BTreeMap;
use std::process::ExitCode;

const LEITFADEN: &str = include_str!("../../../docs/ki.md");
const LEITFADEN_EN: &str = include_str!("../../../docs/en/ki.md");

pub const HILFE: &str = "\
dhrt ki                        Leitfaden fuer KI-Assistenten (docs/ki.md)
dhrt ki befehle [wort ...]     Befehle mit Signatur und Kurztext; ein Wort ist
                               ein Modul (gui) oder ein Teil des Namens (image_load)
dhrt ki voll                   Leitfaden und alle Befehle mit Signatur
  -o datei                     in eine Datei schreiben (UTF-8) statt auf die Konsole
Englische Zweitnamen: dhrt ai, commands, full.";

pub const HILFE_EN: &str = "\
dhrt ai                        guide for AI assistants (docs/en/ki.md)
dhrt ai commands [word ...]    commands with signature and short text; a word is
                               a module (gui) or part of a name (image_load)
dhrt ai full                   guide and every command with its signature
  -o file                      write to a file (UTF-8) instead of the console
The German names (dhrt ki, befehle, voll) work as well.";

/// Ein Befehl der Liste: Name, Signatur, Modul.
struct Eintrag {
    name: String,
    signatur: String,
    modul: String,
}

/// Die aktuellen Befehle des Index, ohne alte Zweitnamen und ohne interne
/// (`__comp_iter`), nach Modul geordnet: `core` zuerst, dann nach Namen.
fn befehle() -> BTreeMap<(u8, String), Vec<Eintrag>> {
    let mut m: BTreeMap<(u8, String), Vec<Eintrag>> = BTreeMap::new();
    for (name, sig, modul) in crate::compiler::builtin_eintraege() {
        if name.starts_with('_') { continue; }
        if crate::namen::neu(&name.to_lowercase()).is_some() { continue; }
        let modul = modul.to_lowercase();
        let schluessel = (if modul == "core" { 0 } else { 1 }, modul.clone());
        m.entry(schluessel).or_default().push(Eintrag {
            name: name.clone(),
            signatur: if sig.is_empty() { name.clone() } else { sig.clone() },
            modul,
        });
    }
    // Text-Befehle stehen im Index mit und ohne `$` (`MID`, `MID$`): einer
    // genuegt, der mit `$` -- so steht er in der Signatur.
    let basis = |n: &str| n.trim_end_matches('$').to_lowercase();
    for v in m.values_mut() {
        v.sort_by(|a, b| basis(&a.name).cmp(&basis(&b.name)).then(b.name.ends_with('$').cmp(&a.name.ends_with('$'))));
        v.dedup_by(|b, a| basis(&a.name) == basis(&b.name));
    }
    m
}

/// Der Befehl, der genau so heisst (ohne Gross/klein, `$` frei): Name und
/// Signatur. Alte Zweitnamen zaehlen nicht.
pub(crate) fn genau(wort: &str) -> Option<(String, String)> {
    let w = wort.trim().trim_end_matches('$').to_lowercase();
    befehle().into_values().flatten()
        .find(|e| e.name.trim_end_matches('$').to_lowercase() == w)
        .map(|e| (e.name, e.signatur))
}

/// Passt ein Befehl zu einem der Woerter? Ein Wort ist ein Modul oder ein
/// Teil des Namens, ohne Gross/klein und ohne `$`.
fn passt(e: &Eintrag, woerter: &[String]) -> bool {
    if woerter.is_empty() { return true; }
    let name = e.name.to_lowercase().replace('$', "");
    woerter.iter().any(|w| {
        let w = w.to_lowercase().replace('$', "");
        e.modul == w || name.contains(&w)
    })
}

/// Der Anfang einer Beschreibung: die erste Zeile, bis zum ersten Satzende,
/// hoechstens 160 Zeichen.
fn kurz(text: &str) -> String {
    let zeile = text.lines().map(str::trim).find(|z| !z.is_empty()).unwrap_or("");
    let satz = match zeile.find(". ") { Some(i) => &zeile[..=i], None => zeile };
    if satz.chars().count() <= 160 { return satz.to_string(); }
    let mut s: String = satz.chars().take(157).collect();
    s.push_str("...");
    s
}

/// Ueberschrift eines Moduls in der Liste.
fn modul_kopf(modul: &str, en: bool) -> String {
    if modul == "core" {
        if en { "### core (no IMPORT needed)".into() } else { "### core (ohne IMPORT)".into() }
    } else {
        format!("### {} -- IMPORT \"{}\"", modul, modul)
    }
}

/// Die Befehlsliste als Markdown. `mit_text`: je Befehl die Kurzbeschreibung.
pub(crate) fn liste(woerter: &[String], mit_text: bool) -> (String, usize) {
    let en = crate::meldung::englisch();
    let mut t = String::new();
    let mut zahl = 0;
    for ((_, modul), eintraege) in befehle() {
        let treffer: Vec<&Eintrag> = eintraege.iter().filter(|e| passt(e, woerter)).collect();
        if treffer.is_empty() { continue; }
        t.push_str(&modul_kopf(&modul, en));
        t.push_str("\n\n");
        for e in treffer {
            zahl += 1;
            t.push_str(&e.signatur);
            if mit_text {
                let text = crate::lsp::builtin_doku(e.name.trim_end_matches('$'))
                    .map(|(_, d)| kurz(&d)).unwrap_or_default();
                if !text.is_empty() { t.push_str(" -- "); t.push_str(&text); }
            }
            t.push('\n');
        }
        t.push('\n');
    }
    (t, zahl)
}

pub(crate) fn leitfaden() -> String {
    let text = if crate::meldung::englisch() { LEITFADEN_EN } else { LEITFADEN };
    let fassung = crate::paket::kennung_anzeigen(&crate::paket::bau_kennung());
    let zeile = if crate::meldung::englisch() {
        format!("<!-- dhrt {} -- created by `dhrt ki`; it fits this version of the runtime. -->\n\n", fassung)
    } else {
        format!("<!-- dhrt {} -- erzeugt von `dhrt ki`; passt zu dieser Fassung der Laufzeit. -->\n\n", fassung)
    };
    format!("{}{}", zeile, text.replace("\r\n", "\n"))
}

pub fn hilfe() -> &'static str { crate::meldung::wort(HILFE, HILFE_EN) }

pub fn main(args: &[String]) -> ExitCode {
    let mut ziel: Option<String> = None;
    let mut woerter: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-o" {
            match args.get(i + 1) {
                Some(z) => { ziel = Some(z.clone()); i += 2; continue; }
                None => {
                    eprintln!("{}", crate::meldung::t("dhrt ki: nach -o fehlt der Dateiname"));
                    return ExitCode::from(2);
                }
            }
        }
        if a == "--help" || a == "-h" || a == "hilfe" || a == "help" {
            println!("{}", hilfe());
            return ExitCode::SUCCESS;
        }
        woerter.push(a.clone());
        i += 1;
    }
    let was = woerter.first().map(String::as_str).unwrap_or("");
    let text = match was {
        "" => {
            if woerter.len() > 1 { println!("{}", hilfe()); return ExitCode::from(2); }
            leitfaden()
        }
        "befehle" | "commands" => {
            let (t, zahl) = liste(&woerter[1..], true);
            if zahl == 0 {
                eprintln!("{}", crate::meldung::t(&format!("dhrt ki: kein Befehl passt zu {}", woerter[1..].join(" "))));
                return ExitCode::from(1);
            }
            t
        }
        "voll" | "full" => {
            if woerter.len() > 1 { println!("{}", hilfe()); return ExitCode::from(2); }
            let kopf = if crate::meldung::englisch() { "## All commands" } else { "## Alle Befehle" };
            let (t, _) = liste(&[], false);
            format!("{}\n\n{}\n\n{}", leitfaden().trim_end(), kopf, t)
        }
        _ => { println!("{}", hilfe()); return ExitCode::from(2); }
    };
    match ziel {
        None => { print!("{}", text); ExitCode::SUCCESS }
        Some(z) => match std::fs::write(&z, text) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{}", crate::meldung::t(&format!("dhrt ki: {} laesst sich nicht schreiben: {}", z, e)));
                ExitCode::from(1)
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_befehle_stehen_einmal_da_mit_dollar() {
        // Der Index nennt `MID` und `MID$`; die Liste nur `MID$`.
        let (t, _) = liste(&["mid$".to_string()], false);
        assert_eq!(t.matches("MID$(").count(), 1, "{}", t);
        assert_eq!(genau("mid").map(|g| g.0), Some("MID$".to_string()));
    }

    #[test]
    fn alte_namen_fehlen_neue_sind_da() {
        let alle: Vec<String> = befehle().into_values().flatten().map(|e| e.name.to_uppercase()).collect();
        assert!(alle.iter().any(|n| n == "IMAGE_LOAD"), "IMAGE_LOAD fehlt");
        assert!(!alle.iter().any(|n| n == "LOADIMAGE"), "der alte Name LOADIMAGE steht in der Liste");
        assert!(!alle.iter().any(|n| n.starts_with('_')), "ein interner Name steht in der Liste");
    }

    #[test]
    fn ein_wort_ist_modul_oder_namensteil() {
        let e = Eintrag { name: "GUI_GET_TEXT$".into(), signatur: String::new(), modul: "gui".into() };
        assert!(passt(&e, &["gui".into()]));
        assert!(passt(&e, &["get_text$".into()]));
        assert!(passt(&e, &["GET_TEXT".into()]));
        assert!(!passt(&e, &["json".into()]));
    }

    #[test]
    fn kurz_endet_am_ersten_satz() {
        assert_eq!(kurz("Erster Satz. Zweiter Satz."), "Erster Satz.");
        assert_eq!(kurz("\nnur eine Zeile\nnoch eine"), "nur eine Zeile");
        assert_eq!(kurz(&"x".repeat(300)).chars().count(), 160);
    }

    #[test]
    fn jedes_modul_der_liste_ist_importierbar() {
        // Die Ueberschrift sagt IMPORT "<modul>" -- das muss es geben.
        for (_, modul) in befehle().keys() {
            if modul == "core" { continue; }
            assert!(crate::preprocess::ist_eingebautes_modul(modul), "IMPORT \"{}\" kennt der Preprocessor nicht", modul);
        }
    }
}
