//! Baut `daten/beugung.fst` und `daten/muster.txt` aus demselben Auszug wie
//! `examples/woerterbuch.rs` (Zeilen `Grundform_Form_Kennzeichen`):
//!
//!     cargo run --release --example beugung -- german.txt
//!
//! Was die Zeichen eines Musters bedeuten, sagt `src/beugen.rs`.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::BufRead;

#[path = "../src/formen.rs"]
#[allow(dead_code)]
mod formen;
#[path = "../src/beugen.rs"]
#[allow(dead_code)]
mod beugen;
use beugen::*;

const PERSON: [&str; 3] = ["1", "2", "3"];

fn verb_platz(t: &[&str]) -> Option<usize> {
    let hat = |s: &str| t.contains(&s);
    if hat("INF") {
        return Some(INF);
    }
    if hat("EIZ") {
        return Some(MIT_ZU);
    }
    if hat("PA1") {
        return Some(PA1);
    }
    if hat("PA2") {
        return Some(PA2);
    }
    let mehr = hat("PLU") as usize;
    if hat("IMP") {
        return Some(BEFEHL + mehr);
    }
    let zeit = ["PRÄ", "PRT", "KJ1", "KJ2"].iter().position(|z| hat(z))?;
    let p = PERSON.iter().position(|p| hat(p))?;
    Some(GEGENWART + zeit * 6 + mehr * 3 + p)
}

fn haupt_platz(t: &[&str]) -> Option<usize> {
    let fall = ["NOM", "AKK", "DAT", "GEN"].iter().position(|f| t.contains(f))?;
    Some(fall + if t.contains(&"PLU") { 4 } else { 0 })
}

fn main() {
    let auszug = std::env::args().nth(1).expect("beugung <german.txt>");
    let mut alles: BTreeMap<(String, u8), Vec<BTreeSet<String>>> = BTreeMap::new();
    let mut alte: BTreeSet<String> = BTreeSet::new();
    for z in std::io::BufReader::new(std::fs::File::open(&auszug).expect("Auszug")).lines() {
        let z = z.unwrap();
        let t: Vec<&str> = z.split('_').collect();
        let [grund, form, tag] = t[..] else { continue };
        // "8-jaehrig" steht auch unter "achtjaehrig"
        if form.contains(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let tag: Vec<&str> = tag.split(':').collect();
        let mut dazu = |art: u8, platz: usize, form: &str| {
            let p = alles.entry((grund.to_string(), art)).or_default();
            if p.len() <= platz {
                p.resize(platz + 1, BTreeSet::new());
            }
            p[platz].insert(form.to_string());
        };
        let gross = |s: &str| s.starts_with(char::is_uppercase);
        match tag[0] {
            "VER" if !gross(form) && !gross(grund) => {
                if let Some(p) = verb_platz(&tag) {
                    dazu(VERB, p, form);
                }
            }
            "SUB" if gross(grund) && gross(form) => {
                if tag.contains(&"ADJ") {
                    if grund.ends_with('e') {
                        alte.insert(grund.to_string());
                    }
                } else if let Some(p) = haupt_platz(&tag) {
                    let art = if tag.contains(&"MAS") { b'm' } else if tag.contains(&"FEM") { b'f' } else if tag.contains(&"NEU") { b'n' } else { b'p' };
                    dazu(art, p, form);
                }
            }
            "ADJ" if !gross(grund) => {
                let stufe = if tag.contains(&"KOM") { 2 } else if tag.contains(&"SUP") { 3 } else { 1 };
                if tag.contains(&"PRD") {
                    if stufe == 1 {
                        dazu(EIG, OHNE, form);
                    } else if stufe == 2 {
                        dazu(EIG, 2, form);
                    }
                } else if form == grund {
                    dazu(EIG, IMMER_GLEICH, form);
                } else if let Some(s) = form.strip_suffix("en").filter(|_| tag.contains(&"DAT") && tag.contains(&"PLU")) {
                    dazu(EIG, stufe, s);
                }
            }
            _ => {}
        }
    }
    // "dunkel" kennt die Quelle auch als "dunkeler": die kurze Form gilt
    let ist_eig = |s: &str| alles.contains_key(&(s.to_string(), EIG));
    let mittel: BTreeSet<&String> = alles.iter().filter(|(k, _)| k.1 == VERB).flat_map(|(_, p)| [PA1, PA2].into_iter().filter_map(|i| p.get(i)).flatten()).collect();
    // "der Schoene", "die Reisende" lassen sich ableiten
    alte.retain(|a| {
        let s = formen::unten(&a[..a.len() - 1]);
        !ist_eig(&s) && !mittel.contains(&s)
    });

    let mut nr: HashMap<String, u64> = HashMap::new();
    let mut muster: Vec<String> = vec![];
    let mut schluessel: BTreeMap<Vec<u8>, u64> = BTreeMap::new();
    let mut nummer = |m: String| {
        *nr.entry(m.clone()).or_insert_with(|| {
            muster.push(m);
            muster.len() as u64 - 1
        })
    };
    let key = |g: &str, art: u8| [g.as_bytes(), &[b'\t', art]].concat();
    for ((grund, art), plaetze) in &alles {
        // ohne Nennform ist es kein Verb, ohne Werfall kein Hauptwort
        let voll = match *art {
            VERB => plaetze[INF].contains(grund),
            EIG => plaetze.iter().any(|p| !p.is_empty()),
            _ => plaetze.iter().flatten().any(|f| f == grund),
        };
        if !voll {
            continue;
        }
        let (mut weg, mut zeile, mut davor) = (0, String::new(), None::<String>);
        for (i, p) in plaetze.iter().enumerate() {
            let r: Vec<String> = ordnen(grund, *art, i, p)
                .into_iter()
                .map(|(selten, f)| {
                    let (t, w) = regel(grund, &f, *art);
                    weg = weg.max(w);
                    format!("{}{t}", if selten { "~" } else { "" })
                })
                .collect();
            let r = r.join(",");
            if i > 0 {
                zeile.push(';');
            }
            zeile.push_str(if davor.as_ref() == Some(&r) { "=" } else { &r });
            davor = Some(r);
        }
        let z: Vec<char> = grund.chars().collect();
        let schluss: String = z[z.len() - weg..].iter().collect();
        schluessel.insert(key(grund, *art), nummer(format!("{schluss}\t{zeile}")));
    }
    let nichts = nummer("\t".into());
    for a in &alte {
        schluessel.insert(key(a, ALTE), nichts);
    }
    let mut b = fst::MapBuilder::memory();
    for (k, v) in &schluessel {
        b.insert(k, *v).unwrap();
    }
    let ort = concat!(env!("CARGO_MANIFEST_DIR"), "/daten");
    let b = b.into_inner().unwrap();
    println!("{} Grundformen ({} wie \"der Alte\"), {} Muster, {} + {} Byte", schluessel.len(), alte.len(), muster.len(), b.len(), muster.iter().map(|m| m.len() + 1).sum::<usize>());
    std::fs::write(format!("{ort}/beugung.fst"), b).unwrap();
    std::fs::write(format!("{ort}/muster.txt"), muster.join("\n") + "\n").unwrap();
}

/// Die uebliche Form zuerst; was es nur nebenher gibt, ist "selten"
fn ordnen(grund: &str, art: u8, platz: usize, p: &BTreeSet<String>) -> Vec<(bool, String)> {
    let silben = grund.to_lowercase().split(|c| !"aeiouäöüy".contains(c)).filter(|s| !s.is_empty()).count();
    let hat = |f: String| p.contains(&f);
    let haupt = HAUPT.contains(&art);
    let mut aus: Vec<(bool, String)> = p
        .iter()
        .map(|f| {
            let kurz = f.strip_suffix('e').is_some_and(|k| hat(k.into()));
            let mit_e = hat(format!("{f}e"));
            let schwach = f == grund && (hat(format!("{f}en")) || hat(format!("{f}n")));
            let selten = if haupt && (platz == 1 || platz == 2) && schwach {
                true // "dem Mensch"
            } else if haupt && platz == 2 {
                kurz // "dem Hause"
            } else if haupt && platz == 3 {
                // "des Tages", aber "des Vertrags"
                let lang = f.strip_suffix("es").is_some_and(|k| hat(format!("{k}s")));
                let knapp = f.strip_suffix('s').is_some_and(|k| hat(format!("{k}es")));
                f == grund && p.len() > 1 || if silben < 2 { knapp } else { lang }
            } else if art == VERB && platz == GEGENWART {
                mit_e // "ich geh"
            } else if art == VERB && platz == BEFEHL {
                kurz // "gehe!"
            } else {
                false
            };
            (selten, f.clone())
        })
        .collect();
    // beim Steigern gilt die kuerzere: "dunkler" vor "dunkeler"
    if art == EIG && aus.len() > 1 {
        aus.sort_by_key(|x| x.1.chars().count());
        aus.iter_mut().skip(1).for_each(|x| x.0 = true);
    }
    aus.sort_by_key(|x| x.0);
    aus
}

/// Wie aus der Grundform die Form wird, und wie viele Zeichen dabei fallen
fn regel(grund: &str, form: &str, art: u8) -> (String, usize) {
    let (g, f): (Vec<char>, Vec<char>) = (grund.chars().collect(), form.chars().collect());
    let schluss = |g: &[char], f: &[char]| {
        let gleich = g.iter().zip(f).take_while(|(a, b)| a == b).count();
        (g.len() - gleich, f[gleich..].iter().collect::<String>())
    };
    let (weg, dazu) = schluss(&g, &f);
    if art == VERB {
        for i in 0..f.len().saturating_sub(2) {
            let m: String = f[i..i + 2].iter().collect();
            if (m == "ge" || m == "zu") && g.len() > i && g[..i] == f[..i] {
                let (w, d) = schluss(&g[i..], &f[i + 2..]);
                if w < weg && w < g.len() - i {
                    return (format!("@{i}{m}:{w}{d}"), w);
                }
            }
        }
    }
    assert!(!dazu.starts_with(|c: char| c.is_ascii_digit()), "{grund} {form}");
    (format!("{weg}{dazu}"), weg)
}
