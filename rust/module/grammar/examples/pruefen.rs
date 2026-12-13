//! Prueft Textdateien Zeile um Zeile und nennt jeden Fund -- das Werkzeug zum
//! Messen, ohne Laufzeit:
//!
//!     cargo run --release --example pruefen -- [kurz] [nur] datei.txt ...
//!
//! `nur` zeigt nur gemeldete Zeilen, `kurz` nur die Zahlen. Von einer Zeile mit
//! Tabulatoren gilt der Teil vor dem ersten.
#![allow(dead_code)]
#[path = "../src/formen.rs"]
mod formen;
#[path = "../src/regeln.rs"]
mod regeln;
#[path = "../src/satz.rs"]
mod satz;
#[path = "../src/satzbau.rs"]
mod satzbau;
#[path = "../src/stark.rs"]
mod stark;
#[path = "../src/teilsatz.rs"]
mod teilsatz;
#[path = "../src/umbau.rs"]
mod umbau;
#[path = "../src/valenz.rs"]
mod valenz;
#[path = "../src/verb.rs"]
mod verb;
#[path = "../src/vorschlag.rs"]
mod vorschlag;
#[path = "../src/wechsel.rs"]
mod wechsel;
#[path = "../src/wendung.rs"]
mod wendung;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let hat = |s: &str| a.iter().any(|x| x == s);
    let lex = formen::Lexikon::neu();
    for d in a.iter().filter(|x| !matches!(x.as_str(), "kurz" | "nur")) {
        let text = std::fs::read_to_string(d).unwrap();
        let t0 = std::time::Instant::now();
        let (mut n, mut mit, mut woerter) = (0, 0, 0);
        for z in text.lines().map(|z| z.split('\t').next().unwrap()).filter(|z| !z.trim().is_empty()) {
            let mut alle = vec![];
            for s in satz::zerlegen(z, &lex) {
                woerter += s.iter().filter(|x| x.wort).count();
                alle.extend(regeln::pruefen(z, &s, &lex));
            }
            n += 1;
            mit += !alle.is_empty() as usize;
            if !hat("kurz") && (!alle.is_empty() || !hat("nur")) {
                println!("{} {}", if alle.is_empty() { " " } else { "*" }, z);
                for f in &alle {
                    println!("      {} [{}] {} -> {}", f.regel, &z[f.von..f.bis], f.grund, f.neu.join(" | "));
                }
            }
        }
        println!("{d}: {mit} von {n} Zeilen gemeldet, {woerter} Woerter in {:?}", t0.elapsed());
    }
}
