#![allow(dead_code)]
#[path = "../src/formen.rs"]
mod formen;
fn main() {
    let l = formen::Lexikon::neu();
    for a in std::env::args().skip(1) {
        match l.genau(&a) {
            Some(w) => {
                let n = ["INF", "IMP", "PA2", "EIZ", "AUX", "MOD", "ADV", "PRP", "KON", "ZAL", "PRD", "ZUS", "NEG", "EIG", "PER", "STV", "SONST", "PRS", "PRT", "KOM"];
                let t: Vec<&str> = n.iter().enumerate().filter(|(i, _)| w.art & 1 << i != 0).map(|x| *x.1).collect();
                println!("{a}: haupt {:04x} name {:04x} begl {:04x} eig {:04x?} pers {:06b} {}", w.haupt, w.name, w.begl, w.eig, w.pers, t.join(" "));
            }
            None => println!("{a}: -"),
        }
    }
}
