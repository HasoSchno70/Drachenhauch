//! Zeigt Grundformen und gebeugte Formen, ohne ein Programm:
//! `cargo run --release --example beugen -- ging laufen eilen`
#[path = "../src/beugen.rs"]
#[allow(dead_code)]
mod beugen;
#[path = "../src/formen.rs"]
#[allow(dead_code)]
mod formen;

fn main() {
    let t = std::time::Instant::now();
    let (b, l) = (beugen::Beugung::neu(), formen::Lexikon::neu());
    eprintln!("gelesen in {:?}", t.elapsed());
    let mut w = std::env::args().skip(1);
    let Some(wie) = w.next() else { return println!("beugen <Wort> [Grundform ...]") };
    let t = std::time::Instant::now();
    println!("{wie}: {}", b.grundformen(&wie, &l).join(", "));
    for g in w {
        println!("  {g}: {}", b.beugen(&g, &wie, formen::ALLES, &l).join(", "));
    }
    eprintln!("in {:?}", t.elapsed());
}
