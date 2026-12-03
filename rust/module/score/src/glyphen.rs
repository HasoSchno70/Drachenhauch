//! Die Maße der Zeichen von Noto Music, die der Satz braucht.
//!
//! Abgelesen mit `FONT_GLYPH_BOX(LOADFONT("noten", ...), zeichen, 1787)`:
//! bei Größe 1787 (Oberlänge 1389 + Unterlänge 398) ist ein Bildpunkt eine
//! Einheit der Schrift. Ein schwarzer Notenkopf ist 270 Einheiten hoch; ein
//! Linienabstand sind wie in `examples/199_notenblatt.dh` 268 Einheiten.
//! Der Test `tafel_passt_zur_schrift` vergleicht die Tafel mit
//! `daten/schriften/NotoMusic-Regular.ttf`.

/// Einheiten der Schrift je Linienabstand.
pub const S: f64 = 268.0;
/// Oberlänge: so weit liegt die Grundlinie unter dem Punkt, an den `TEXT`
/// eine Zeile setzt.
pub const OBERLAENGE: f64 = 1389.0;
/// Die Schriftgröße für einen Linienabstand, in Linienabständen.
pub const GROESSE: f64 = 1787.0 / S;

/// Ein Zeichen: Code, linker Rand der Tinte, ihre Breite, Ober- und
/// Unterkante über der Grundlinie, Vorschub -- in Einheiten der Schrift.
#[derive(Clone, Copy, Debug)]
pub struct Glyphe {
    pub code: u32,
    pub links: f64,
    pub breite: f64,
    pub oben: f64,
    pub unten: f64,
    pub vorschub: f64,
}

/// (x, y, breite, hoehe) aus `FONT_GLYPH_BOX` und der Vorschub aus der
/// Schriftdatei (`FONT_GLYPH_WIDTH` rundet ihn ein wenig anders).
const fn g(code: u32, x: f64, y: f64, w: f64, h: f64, vorschub: f64) -> Glyphe {
    Glyphe { code, links: x, breite: w, oben: OBERLAENGE - y, unten: OBERLAENGE - y - h, vorschub }
}

pub const VIOLINSCHLUESSEL: Glyphe = g(0x1D11E, 50.0, 55.0, 611.0, 1732.0, 711.0);
pub const BASSSCHLUESSEL: Glyphe = g(0x1D122, 50.0, 489.0, 692.0, 799.0, 791.0);
pub const ALTSCHLUESSEL: Glyphe = g(0x1D121, 50.0, 377.0, 674.0, 1022.0, 774.0);
pub const KOPF_SCHWARZ: Glyphe = g(0x1D158, 50.0, 1120.0, 297.0, 270.0, 397.0);
pub const KOPF_HOHL: Glyphe = g(0x1D157, 50.0, 1120.0, 297.0, 270.0, 397.0);
pub const KOPF_GANZ: Glyphe = g(0x1D15D, 50.0, 1129.0, 414.0, 252.0, 514.0);
pub const KOPF_KREUZ: Glyphe = g(0x1D143, 50.0, 1105.0, 301.0, 300.0, 401.0);
pub const KOPF_KREIS: Glyphe = g(0x1D145, 50.0, 1098.0, 315.0, 314.0, 415.0);
pub const KOPF_RAUTE: Glyphe = g(0x1D1BA, 50.0, 1100.0, 309.0, 310.0, 409.0);
pub const KOPF_RAUTE_HOHL: Glyphe = g(0x1D1B9, 50.0, 1100.0, 309.0, 310.0, 409.0);
pub const PAUSE_1: Glyphe = g(0x1D13B, 50.0, 877.0, 683.0, 134.0, 783.0);
pub const PAUSE_2: Glyphe = g(0x1D13C, 50.0, 1011.0, 683.0, 134.0, 783.0);
pub const PAUSE_4: Glyphe = g(0x1D13D, 51.0, 511.0, 256.0, 755.0, 357.0);
pub const PAUSE_8: Glyphe = g(0x1D13E, 50.0, 659.0, 262.0, 461.0, 362.0);
pub const PAUSE_16: Glyphe = g(0x1D13F, 50.0, 537.0, 330.0, 705.0, 430.0);
pub const PAUSE_32: Glyphe = g(0x1D140, 50.0, 434.0, 401.0, 959.0, 501.0);
pub const PAUSE_64: Glyphe = g(0x1D141, 50.0, 308.0, 471.0, 1211.0, 571.0);
pub const KREUZ: Glyphe = g(0x266F, 50.0, 880.0, 225.0, 756.0, 325.0);
pub const BE: Glyphe = g(0x266D, 50.0, 774.0, 199.0, 670.0, 299.0);
pub const AUFLOESUNG: Glyphe = g(0x266E, 50.0, 903.0, 176.0, 707.0, 276.0);
pub const DOPPELKREUZ: Glyphe = g(0x1D12A, 50.0, 1127.0, 260.0, 262.0, 360.0);
pub const DOPPEL_BE: Glyphe = g(0x1D12B, 50.0, 774.0, 367.0, 670.0, 467.0);
pub const DYN_P: Glyphe = g(0x1D18F, -87.0, 755.0, 435.0, 440.0, 372.0);
pub const DYN_M: Glyphe = g(0x1D190, -26.0, 755.0, 494.0, 284.0, 470.0);
pub const DYN_F: Glyphe = g(0x1D191, -135.0, 608.0, 516.0, 584.0, 292.0);
pub const DYN_S: Glyphe = g(0x1D18D, 25.0, 755.0, 224.0, 283.0, 273.0);
pub const DYN_Z: Glyphe = g(0x1D18E, -48.0, 770.0, 299.0, 268.0, 272.0);
pub const TAKT_C: Glyphe = g(0x1D134, 50.0, 635.0, 422.0, 510.0, 522.0);
pub const TAKT_HALB: Glyphe = g(0x1D135, 50.0, 467.0, 422.0, 850.0, 522.0);
pub const FERMATE_OBEN: Glyphe = g(0x1D110, 50.0, 389.0, 658.0, 352.0, 758.0);
pub const FERMATE_UNTEN: Glyphe = g(0x1D111, 50.0, 1389.0, 658.0, 354.0, 758.0);
pub const STACCATO: Glyphe = g(0x1D17C, 50.0, 1409.0, 94.0, 94.0, 0.0);
pub const AKZENT: Glyphe = g(0x1D17B, 50.0, 1409.0, 416.0, 252.0, 0.0);
pub const TENUTO: Glyphe = g(0x1D17D, 50.0, 1409.0, 299.0, 38.0, 0.0);
pub const MARCATO: Glyphe = g(0x1D17F, 50.0, 1409.0, 312.0, 276.0, 0.0);
pub const SEGNO: Glyphe = g(0x1D10B, 50.0, 550.0, 515.0, 676.0, 615.0);
pub const CODA: Glyphe = g(0x1D10C, 50.0, 635.0, 443.0, 508.0, 543.0);
pub const PEDAL: Glyphe = g(0x1D1AE, 50.0, 659.0, 795.0, 460.0, 895.0);
pub const PEDAL_AUF: Glyphe = g(0x1D1AF, 50.0, 715.0, 361.0, 350.0, 461.0);
pub const OKTAVE_8VA: Glyphe = g(0x1D136, 50.0, 707.0, 605.0, 363.0, 705.0);
pub const OKTAVE_8VB: Glyphe = g(0x1D137, 50.0, 702.0, 603.0, 368.0, 703.0);
pub const OKTAVE_15MA: Glyphe = g(0x1D138, 50.0, 707.0, 868.0, 363.0, 968.0);
pub const OKTAVE_15MB: Glyphe = g(0x1D139, 50.0, 702.0, 856.0, 368.0, 956.0);
pub const TRILLER: Glyphe = g(0x1D196, 50.0, 636.0, 450.0, 403.0, 550.0);
pub const KEIL: Glyphe = g(0x1D17E, 50.0, 1409.0, 102.0, 169.0, 0.0);
pub const DOPPELSCHLAG: Glyphe = g(0x1D197, 50.0, 757.0, 643.0, 266.0, 743.0);
pub const DOPPELSCHLAG_UM: Glyphe = g(0x1D198, 50.0, 755.0, 643.0, 266.0, 743.0);
/// Der Pralltriller besteht aus zwei Stücken nebeneinander.
pub const PRALLER_1: Glyphe = g(0x1D19C, -37.0, 776.0, 302.0, 241.0, 244.0);
pub const PRALLER_2: Glyphe = g(0x1D19D, -37.0, 777.0, 356.0, 238.0, 244.0);
pub const ABSTRICH: Glyphe = g(0x1D1AA, 50.0, 389.0, 238.0, 232.0, 0.0);
pub const AUFSTRICH: Glyphe = g(0x1D1AB, 50.0, 389.0, 156.0, 270.0, 0.0);
pub const ATEM: Glyphe = g(0x1D112, 50.0, 389.0, 180.0, 300.0, 280.0);

/// Alle Zeichen der Tafel (für den Vergleich mit der Schrift).
#[cfg(test)]
pub const ALLE: &[Glyphe] = &[
    VIOLINSCHLUESSEL, BASSSCHLUESSEL, ALTSCHLUESSEL, KOPF_SCHWARZ, KOPF_HOHL, KOPF_GANZ, KOPF_KREUZ, KOPF_KREIS, KOPF_RAUTE, KOPF_RAUTE_HOHL,
    PAUSE_1, PAUSE_2, PAUSE_4, PAUSE_8, PAUSE_16, PAUSE_32, PAUSE_64,
    KREUZ, BE, AUFLOESUNG, DOPPELKREUZ, DOPPEL_BE, DYN_P, DYN_M, DYN_F, DYN_S, DYN_Z, TAKT_C, TAKT_HALB,
    FERMATE_OBEN, FERMATE_UNTEN, STACCATO, AKZENT, TENUTO, MARCATO, SEGNO, CODA, TRILLER,
    KEIL, DOPPELSCHLAG, DOPPELSCHLAG_UM, PRALLER_1, PRALLER_2, ABSTRICH, AUFSTRICH, ATEM,
    PEDAL, PEDAL_AUF, OKTAVE_8VA, OKTAVE_8VB, OKTAVE_15MA, OKTAVE_15MB,
];

/// Wo die Bezugspunkte liegen (Einheiten über der Grundlinie): der
/// G-Schlüssel mit der Schnecke auf der G-Linie, der F-Schlüssel mit dem
/// Kopf auf der F-Linie (wie 199), die Ganze Pause hängt mit der Oberkante an
/// der Linie, die halbe sitzt mit der Unterkante auf ihr.
pub const BEZUG_VIOLIN: f64 = 244.0;
pub const BEZUG_BASS: f64 = 512.0;
/// Die Grundlinie der Dynamik-Buchstaben: die Unterkante des m.
pub const BEZUG_DYNAMIK: f64 = 350.0;

impl Glyphe {
    /// Die Mitte der Tinte über der Grundlinie.
    pub fn mitte(&self) -> f64 { (self.oben + self.unten) / 2.0 }
    /// Breite der Tinte in Linienabständen.
    pub fn b(&self) -> f64 { self.breite / S }
    /// Vorschub in Linienabständen.
    pub fn v(&self) -> f64 { self.vorschub / S }
    /// Höhe der Tinte in Linienabständen.
    pub fn h(&self) -> f64 { (self.oben - self.unten) / S }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Tafel gegen die Schriftdatei der Laufzeit: eine andere Fassung
    /// von Noto Music verschiebt die Zeichen, ohne dass jemand es merkt.
    #[test]
    fn tafel_passt_zur_schrift() {
        let pfad = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../daten/schriften/NotoMusic-Regular.ttf");
        let daten = std::fs::read(pfad).expect("NotoMusic-Regular.ttf");
        let f = ttf_parser::Face::parse(&daten, 0).unwrap();
        assert_eq!(f.ascender() as f64, OBERLAENGE);
        assert_eq!((f.ascender() - f.descender()) as f64, 1787.0);
        for z in ALLE {
            let id = f.glyph_index(char::from_u32(z.code).unwrap()).unwrap_or_else(|| panic!("{:X} fehlt", z.code));
            let r = f.glyph_bounding_box(id).unwrap();
            let v = f.glyph_hor_advance(id).unwrap() as f64;
            let w = (r.x_max - r.x_min) as f64;
            let oben = r.y_max as f64;
            let unten = r.y_min as f64;
            assert!((w - z.breite).abs() <= 2.0, "{:X} breite {} statt {}", z.code, w, z.breite);
            assert!((oben - z.oben).abs() <= 2.0, "{:X} oben {} statt {}", z.code, oben, z.oben);
            assert!((unten - z.unten).abs() <= 2.0, "{:X} unten {} statt {}", z.code, unten, z.unten);
            assert!((v - z.vorschub).abs() <= 2.0, "{:X} vorschub {} statt {}", z.code, v, z.vorschub);
        }
    }
}
