//! Das Formenlexikon: zu jeder Wortform alles, was sie sein kann.
//!
//! Aus german-pos-dict (CC BY-SA 4.0, siehe LICENSE), gebaut von
//! `examples/woerterbuch.rs`. Gespeichert als fst (Form -> Nummer) und eine
//! Tafel der verschiedenen Kennzeichnungen; die sind wenige, weil sich viele
//! Formen dieselbe teilen.

/// Fall x Geschlecht/Zahl: Bit = Fall * 4 + (MAS, FEM, NEU, PLU)
pub type Lage = u16;
pub const NOM: Lage = 0x000f;
pub const AKK: Lage = 0x00f0;
pub const DAT: Lage = 0x0f00;
pub const GEN: Lage = 0xf000;
pub const PLU: Lage = 0x8888;
pub const SAECHLICH: Lage = 0x4444;
pub const ALLES: Lage = 0xffff;

pub mod art {
    pub const INF: u32 = 1;
    pub const IMP: u32 = 2;
    pub const PA2: u32 = 4;
    pub const EIZ: u32 = 8;
    pub const AUX: u32 = 16;
    pub const MOD: u32 = 32;
    pub const ADV: u32 = 64;
    pub const PRP: u32 = 128;
    pub const KON: u32 = 256;
    pub const ZAL: u32 = 512;
    pub const PRD: u32 = 1024; // Eigenschaftswort ohne Endung
    pub const ZUS: u32 = 2048;
    pub const NEG: u32 = 4096;
    #[allow(dead_code)]
    pub const EIG: u32 = 8192;
    pub const PER: u32 = 16384; // persoenliches Fuerwort
    pub const STV: u32 = 32768; // Fuerwort, das allein steht
    #[allow(dead_code)]
    pub const SONST: u32 = 65536;
    pub const PRS: u32 = 1 << 17; // Gegenwart, Wirklichkeitsform
    pub const PRT: u32 = 1 << 18; // Vergangenheit, Wirklichkeitsform
    pub const KOM: u32 = 1 << 19; // "groesser"
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub struct Wort {
    pub haupt: Lage,
    pub name: Lage,
    pub begl: Lage,
    /// stark (ohne Artikel), nach ein/kein/mein, nach der/dieser
    pub eig: [Lage; 3],
    /// Personalformen: Bit = (Person - 1) + 3 * Plural
    pub pers: u8,
    pub art: u32,
}

impl Wort {
    pub fn ist(&self, a: u32) -> bool {
        self.art & a != 0
    }
    pub fn eigenschaft(&self) -> bool {
        self.eig != [0; 3]
    }
    pub fn dazu(&mut self, o: &Wort) {
        self.haupt |= o.haupt;
        self.name |= o.name;
        self.begl |= o.begl;
        for i in 0..3 {
            self.eig[i] |= o.eig[i];
        }
        self.pers |= o.pers;
        self.art |= o.art;
    }

    /// Ein Kennzeichen des Woerterbuchs ("SUB:NOM:SIN:MAS") dazunehmen.
    #[allow(dead_code)] // nur examples/woerterbuch.rs
    pub fn lesen(&mut self, tag: &str) {
        let t: Vec<&str> = tag.split(':').collect();
        let hat = |s: &str| t.iter().any(|x| *x == s);
        let mut lage: Lage = 0;
        let fall = [("NOM", 0), ("AKK", 4), ("DAT", 8), ("GEN", 12)];
        for (f, b) in fall {
            if hat(f) {
                if hat("PLU") {
                    lage |= 8 << b;
                } else {
                    let g = hat("MAS") as u16 | (hat("FEM") as u16) << 1 | (hat("NEU") as u16) << 2;
                    lage |= (if g == 0 { 7 } else { g }) << b;
                }
            }
        }
        match t[0] {
            "SUB" => self.haupt |= lage,
            "EIG" => {
                self.name |= lage;
                self.art |= art::EIG
            }
            "ART" => self.begl |= lage,
            "PRO" => {
                if hat("PER") {
                    self.art |= art::PER
                } else if hat("STV") || hat("RIN") || hat("REF") {
                    self.art |= art::STV
                } else {
                    self.begl |= lage
                }
            }
            "ADJ" | "PA1" | "PA2" => {
                if lage == 0 {
                    self.art |= art::PRD | if hat("KOM") { art::KOM } else { 0 }
                } else if hat("SOL") {
                    self.eig[0] |= lage
                } else if hat("IND") {
                    self.eig[1] |= lage
                } else if hat("DEF") {
                    self.eig[2] |= lage
                } else {
                    self.eig = [self.eig[0] | lage, self.eig[1] | lage, self.eig[2] | lage]
                }
                if t[0] == "PA2" && lage == 0 {
                    self.art |= art::PA2
                }
            }
            "VER" => {
                if hat("AUX") {
                    self.art |= art::AUX
                }
                if hat("MOD") {
                    self.art |= art::MOD
                }
                if hat("INF") {
                    self.art |= art::INF
                } else if hat("EIZ") {
                    self.art |= art::EIZ
                } else if hat("PA2") {
                    self.art |= art::PA2
                } else if hat("PA1") {
                    self.art |= art::PRD
                } else if hat("IMP") {
                    self.art |= art::IMP
                } else {
                    if !hat("KJ1") && !hat("KJ2") {
                        self.art |= if hat("PRT") { art::PRT } else { art::PRS };
                    }
                    for p in 0..3u8 {
                        if hat(["1", "2", "3"][p as usize]) {
                            self.pers |= 1 << (p + if hat("PLU") { 3 } else { 0 });
                        }
                    }
                }
            }
            "ADV" => self.art |= art::ADV,
            "PRP" => self.art |= art::PRP,
            "KON" => self.art |= art::KON,
            "ZAL" => self.art |= art::ZAL,
            "ZUS" => self.art |= art::ZUS,
            "NEG" => self.art |= art::NEG,
            _ => self.art |= art::SONST,
        }
    }
}

/// So viele Bytes hat ein Eintrag der Tafel.
const FELDER: usize = 2 * 6 + 1 + 4;

pub struct Lexikon {
    formen: fst::Map<&'static [u8]>,
    tafel: Vec<Wort>,
}

impl Lexikon {
    /// Das eingebaute Woerterbuch.
    pub fn neu() -> Lexikon {
        let formen = fst::Map::new(include_bytes!("../daten/formen.fst").as_slice()).expect("formen.fst");
        let tafel = include_bytes!("../daten/tafel.bin")
            .chunks_exact(FELDER)
            .map(|b| {
                let z = |i: usize| u16::from_le_bytes([b[i * 2], b[i * 2 + 1]]);
                Wort {
                    haupt: z(0),
                    name: z(1),
                    begl: z(2),
                    eig: [z(3), z(4), z(5)],
                    pers: b[12],
                    art: u32::from_le_bytes([b[13], b[14], b[15], b[16]]),
                }
            })
            .collect();
        Lexikon { formen, tafel }
    }

    pub fn genau(&self, form: &str) -> Option<Wort> {
        self.formen.get(form).map(|n| self.tafel[n as usize])
    }

    /// Ein Hauptwort, das nicht im Lexikon steht: sein letzter Teil bestimmt
    /// Geschlecht, Fall und Zahl ("Glockenturm" wie "Turm").
    pub fn zusammen(&self, form: &str) -> Option<Wort> {
        if let Some((vorn, hinten)) = form.rsplit_once('-') {
            if vorn.is_empty() || !hinten.starts_with(char::is_uppercase) {
                return None;
            }
            return self.genau(hinten).or_else(|| self.zusammen(hinten)).map(nur_haupt).filter(|w| w.haupt != 0);
        }
        let z: Vec<(usize, char)> = form.char_indices().collect();
        if z.len() < 7 {
            return None;
        }
        // alle Teilungen zaehlen: "Maler-arbeiten" und "Mal-erarbeiten"
        let mut aus = Wort::default();
        for k in 3..z.len() - 3 {
            let (vorn, hinten) = form.split_at(z[k].0);
            if !vorn.to_lowercase().contains(['a', 'e', 'i', 'o', 'u', 'ä', 'ö', 'ü', 'y']) {
                continue;
            }
            let mut w = self.genau(&oben(hinten)).unwrap_or_default();
            // "Streitschlichten": die Nennform eines Verbs als Hauptwort
            if self.genau(hinten).is_some_and(|v| v.ist(art::INF)) {
                w.haupt |= 0x0444;
            }
            if w.haupt == 0 {
                continue;
            }
            let vorn_klein = unten(vorn);
            let ohne = |e: &str| vorn.strip_suffix(e).is_some_and(|v| v.len() > 2 && self.kennt(v, &unten(v)));
            if self.kennt(vorn, &vorn_klein) || ohne("s") || ohne("es") || ohne("n") || ohne("en") || ohne("e") || ohne("er") {
                aus.haupt |= w.haupt;
            }
        }
        (aus.haupt != 0).then_some(aus)
    }

    fn kennt(&self, gross: &str, klein: &str) -> bool {
        self.formen.get(gross).is_some() || self.formen.get(klein).is_some()
    }
}

fn nur_haupt(w: Wort) -> Wort {
    Wort { haupt: w.haupt, ..Default::default() }
}

pub fn oben(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|e| e.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

pub fn unten(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|e| e.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
