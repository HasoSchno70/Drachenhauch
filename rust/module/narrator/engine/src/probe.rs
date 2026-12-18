//! Die Pruefstimme (Modell "test"): ein Ton statt Sprache, 60 ms je Zeichen,
//! ohne Modell und ohne Grafikkarte. Worte in eckigen Klammern spielen nach,
//! was einem echten Modell zustoesst: `[crash]` stuerzt ab, `[hang]` bleibt
//! stehen, `[fail]` misslingt, `[long]` redet beim ersten Versuch viel zu lange,
//! `[full]` passt nur allein in den Speicher, `[slow]` braucht 5 Sekunden.

use crate::sprecher::{Misslungen, Sprecher, Stimme};
use std::time::Duration;

pub struct Pruefstimme { pub stapel: usize }

struct Hoehe(f32);
impl Stimme for Hoehe { fn als_any(&self) -> &dyn std::any::Any { self } }

impl Sprecher for Pruefstimme {
    fn geraet(&self) -> String { "test".into() }
    fn stapel(&self) -> usize { self.stapel }

    fn stimme(&self, sprache: &str, _wortlaut: &str, ton: &[f32]) -> Result<Box<dyn Stimme>, String> {
        if sprache == "klingon" { return Err(format!("die Sprache '{sprache}' kennt das Modell nicht, nur german, english")); }
        // zwei Aufnahmen klingen verschieden: die Hoehe kommt aus ihrer Laenge
        Ok(Box::new(Hoehe(200.0 + (ton.len() % 24000) as f32 / 100.0)))
    }

    fn sprechen(&self, text: &str, stimme: &dyn Stimme, samen: i64, sekunden: f32, weiter: &(dyn Fn() -> bool + Sync)) -> Result<Vec<f32>, Misslungen> {
        let hoehe = stimme.als_any().downcast_ref::<Hoehe>().map(|h| h.0).unwrap_or(440.0);
        if text.contains("[crash]") { eprintln!("Pruefstimme: crash"); std::process::abort(); }
        if text.contains("[hang]") { loop { std::thread::sleep(Duration::from_secs(1)); } }
        if text.contains("[fail]") { return Err(Misslungen::Grund("Pruefstimme: fail".into())); }
        if text.contains("[full]") && self.stapel > 1 { return Err(Misslungen::Gestoert("Pruefstimme: kein Speicher".into())); }
        let zaeh = text.contains("[slow]");
        for _ in 0..if zaeh { 100 } else { 1 } {
            if !weiter() { return Err(Misslungen::Abgebrochen); }
            if zaeh { std::thread::sleep(Duration::from_millis(50)); }
        }
        // beim ersten Versuch verhaspelt, beim zweiten nicht mehr
        let dauer = if text.contains("[long]") && samen < 1000 { sekunden } else { text.chars().count() as f32 * 0.06 };
        Ok((0..(dauer * 24000.0) as usize).map(|i| (i as f32 * hoehe * std::f32::consts::TAU / 24000.0).sin() * 0.2).collect())
    }
}
