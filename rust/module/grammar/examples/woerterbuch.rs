//! Baut `daten/formen.fst` und `daten/tafel.bin` aus einem Textauszug von
//! german-pos-dict, eine Zeile je Lesart: `Grundform_Form_Kennzeichen`
//! (`Haus_Hauses_SUB:GEN:SIN:NEU`). Nur noetig, wenn das Woerterbuch neu
//! kommt:
//!
//!     cargo run --release --example woerterbuch -- german.txt
//!
//! Den Auszug schreibt das Werkzeug von morfologik-stemming
//! (`fsa_decompile` auf `german.dict`).
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, Write};

#[allow(dead_code)]
#[path = "../src/formen.rs"]
mod formen;
use formen::Wort;

fn main() {
    let auszug = std::env::args().nth(1).expect("woerterbuch <german.txt>");
    let mut alles: BTreeMap<Vec<u8>, Wort> = BTreeMap::new();
    for z in std::io::BufReader::new(std::fs::File::open(&auszug).expect("Auszug")).lines() {
        let z = z.unwrap();
        let t: Vec<&str> = z.split('_').collect();
        let [grund, form, tag] = t[..] else { continue };
        if falsch(grund, form, tag) {
            continue;
        }
        alles.entry(form.as_bytes().to_vec()).or_default().lesen(tag);
    }
    for z in EIGENE.lines().filter(|z| !z.trim().is_empty()) {
        let (form, tag) = z.trim().split_once(' ').unwrap();
        alles.entry(form.as_bytes().to_vec()).or_default().lesen(tag);
    }
    let mut nr: HashMap<Wort, u64> = HashMap::new();
    let mut tafel: Vec<Wort> = vec![];
    let mut b = fst::MapBuilder::memory();
    for (form, w) in &alles {
        let n = *nr.entry(*w).or_insert_with(|| {
            tafel.push(*w);
            tafel.len() as u64 - 1
        });
        b.insert(form, n).unwrap();
    }
    let ort = concat!(env!("CARGO_MANIFEST_DIR"), "/daten");
    std::fs::write(format!("{ort}/formen.fst"), b.into_inner().unwrap()).unwrap();
    let mut f = std::fs::File::create(format!("{ort}/tafel.bin")).unwrap();
    for w in &tafel {
        for x in [w.haupt, w.name, w.begl, w.eig[0], w.eig[1], w.eig[2]] {
            f.write_all(&x.to_le_bytes()).unwrap();
        }
        f.write_all(&[w.pers]).unwrap();
        f.write_all(&w.art.to_le_bytes()).unwrap();
    }
    println!("{} Formen, {} verschiedene Kennzeichnungen", alles.len(), tafel.len());
}

/// Eintraege, die nicht stimmen.
fn falsch(grund: &str, form: &str, tag: &str) -> bool {
    // "seine", "ihre", "unsere" stehen auch bei "mein", mit falschen Faellen
    if grund == "mein" && !form.starts_with("mein") && !form.starts_with("Mein") {
        return true;
    }
    // "der Kaiser" ist kein Eigenschaftswort
    tag.starts_with("ADJ") && grund.starts_with(char::is_uppercase) && form == grund
}

/// Was fehlt oder unvollstaendig ist: Form und Kennzeichen.
const EIGENE: &str = "
";
