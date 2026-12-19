//! Was sprechen kann: das Modell (qwen.rs) oder die Pruefstimme (probe.rs).

pub enum Misslungen {
    Abgebrochen,
    /// Es liegt am Auftrag.
    Grund(String),
    /// Es liegt an der Karte: kein Speicher, ein Schritt misslang.
    Gestoert(String),
}

pub trait Sprecher: Send + Sync {
    /// Worauf es rechnet, so wie die Grafikkarte sich nennt.
    fn geraet(&self) -> String;
    /// So viele Texte zugleich.
    fn stapel(&self) -> usize;
    /// Die Aufnahme ansehen (24 kHz, mono), die es nachahmen soll.
    fn stimme(&self, sprache: &str, wortlaut: &str, ton: &[f32]) -> Result<Box<dyn Stimme>, String>;
    /// Ein Versuch; `weiter` sagt dann und wann, ob es noch gewollt ist.
    fn sprechen(&self, text: &str, stimme: &dyn Stimme, samen: i64, sekunden: f32, weiter: &(dyn Fn() -> bool + Sync)) -> Result<Vec<f32>, Misslungen>;
}

pub trait Stimme: Send + Sync {
    fn als_any(&self) -> &dyn std::any::Any;
}
