//! EXIF lesen: Aufnahmedatum, Ausrichtung, Kamera, Groesse und Ort eines
//! Fotos (`IMAGE_EXIF$`). Ohne Fenster und ohne fremde Crate -- die Daten
//! stehen in einem kleinen TIFF-Block, der in JPEG (APP1), PNG (`eXIf`),
//! WebP (`EXIF`), TIFF (die Datei selbst) und HEIC (ein `Exif`-Eintrag)
//! steckt. Gefunden beim Bau von Bildzwilling (Befund 4): ein Werkzeug, das
//! Fotos ordnet, braucht das Aufnahmedatum, und Handyfotos stehen ohne die
//! Ausrichtung quer.
//!
//! Gelesen wird nur, was ein Programm ueber ein Foto wissen will; alles
//! andere (Belichtung, Herstellerdaten) bleibt aussen vor.

use std::collections::HashMap;

/// Die Schluessel, die `IMAGE_EXIF$` kennt (englisch, deutsch daneben).
pub(crate) const SCHLUESSEL: &crate::argument::Woerter = &[
    ("date", &["datum", "aufnahmedatum"]),
    ("orientation", &["ausrichtung"]),
    ("make", &["hersteller"]),
    ("model", &["modell", "kamera"]),
    ("software", &[]),
    ("width", &["breite"]),
    ("height", &["hoehe"]),
    ("latitude", &["breitengrad"]),
    ("longitude", &["laengengrad"]),
];

/// Was aus einem EXIF-Block gelesen wurde, je Schluessel als Text.
pub(crate) type Felder = HashMap<&'static str, String>;

/// Den EXIF-Block einer Bilddatei finden (die Bytes ab dem TIFF-Kopf).
/// `None`, wenn die Datei keinen hat.
pub(crate) fn tiff_block(b: &[u8]) -> Option<&[u8]> {
    if b.starts_with(&[0xFF, 0xD8]) { return jpeg_block(b); }
    if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") { return Some(b); }
    if b.starts_with(&[0x89, b'P', b'N', b'G']) { return png_block(b); }
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" { return webp_block(b); }
    if b.len() >= 12 && &b[4..8] == b"ftyp" { return suche_exif_kopf(b); }
    None
}

/// JPEG: die Segmente bis zum Bildanfang (SOS) durchgehen, APP1 mit
/// "Exif\0\0" ist der Block.
fn jpeg_block(b: &[u8]) -> Option<&[u8]> {
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF { return None; }
        let marke = b[i + 1];
        if marke == 0xFF { i += 1; continue; }            // Fuellbytes
        if marke == 0xD9 || marke == 0xDA { return None; } // Ende, Bilddaten
        if (0xD0..=0xD7).contains(&marke) || marke == 0x01 { i += 2; continue; }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if len < 2 || i + 2 + len > b.len() { return None; }
        let inhalt = &b[i + 4..i + 2 + len];
        if marke == 0xE1 && inhalt.starts_with(b"Exif\0\0") { return Some(&inhalt[6..]); }
        i += 2 + len;
    }
    None
}

/// PNG: der Abschnitt `eXIf` (seit PNG 1.5).
fn png_block(b: &[u8]) -> Option<&[u8]> {
    let mut i = 8;
    while i + 8 <= b.len() {
        let len = u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
        let art = &b[i + 4..i + 8];
        let ende = i.checked_add(8)?.checked_add(len)?;
        if ende > b.len() { return None; }
        if art == b"eXIf" { return Some(ohne_exif_vorsatz(&b[i + 8..ende])); }
        if art == b"IDAT" || art == b"IEND" { return None; }
        i = ende + 4; // CRC
    }
    None
}

/// WebP: der RIFF-Abschnitt `EXIF`.
fn webp_block(b: &[u8]) -> Option<&[u8]> {
    let mut i = 12;
    while i + 8 <= b.len() {
        let art = &b[i..i + 4];
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let ende = i.checked_add(8)?.checked_add(len)?;
        if ende > b.len() { return None; }
        if art == b"EXIF" { return Some(ohne_exif_vorsatz(&b[i + 8..ende])); }
        i = ende + (len & 1); // auf gerade Laenge aufgefuellt
    }
    None
}

/// Manche Schreiber setzen "Exif\0\0" vor den TIFF-Kopf, auch wo er nicht
/// hingehoert.
fn ohne_exif_vorsatz(b: &[u8]) -> &[u8] {
    if b.starts_with(b"Exif\0\0") { &b[6..] } else { b }
}

/// HEIC/AVIF (ISO-BMFF): der Eintrag `Exif` liegt irgendwo in den Daten,
/// eingeleitet von "Exif\0\0" und dem TIFF-Kopf. Die Kastenstruktur ganz zu
/// lesen (iinf/iloc) lohnt fuer vier Angaben nicht; die Folge aus Vorsatz und
/// Kopf kommt in Bilddaten praktisch nicht vor.
fn suche_exif_kopf(b: &[u8]) -> Option<&[u8]> {
    for kopf in [&b"Exif\0\0MM\0*"[..], &b"Exif\0\0II*\0"[..]] {
        if let Some(p) = b.windows(kopf.len()).position(|w| w == kopf) { return Some(&b[p + 6..]); }
    }
    None
}

/// Ein TIFF-Block in Bytereihenfolge.
struct Tiff<'a> { b: &'a [u8], gross: bool }

impl<'a> Tiff<'a> {
    fn u16(&self, o: usize) -> Option<u16> {
        let s = self.b.get(o..o.checked_add(2)?)?;
        Some(if self.gross { u16::from_be_bytes([s[0], s[1]]) } else { u16::from_le_bytes([s[0], s[1]]) })
    }
    fn u32(&self, o: usize) -> Option<u32> {
        let s = self.b.get(o..o.checked_add(4)?)?;
        Some(if self.gross { u32::from_be_bytes([s[0], s[1], s[2], s[3]]) } else { u32::from_le_bytes([s[0], s[1], s[2], s[3]]) })
    }

    /// Die Eintraege eines Verzeichnisses (IFD): Kennung -> (Art, Anzahl,
    /// Ort der Werte).
    fn ifd(&self, o: usize) -> HashMap<u16, (u16, u32, usize)> {
        let mut m = HashMap::new();
        let Some(n) = self.u16(o) else { return m };
        for k in 0..n as usize {
            let Some(e) = o.checked_add(2 + 12 * k) else { break };
            let (Some(tag), Some(art), Some(anzahl)) = (self.u16(e), self.u16(e + 2), self.u32(e + 4)) else { break };
            let groesse = match art { 1 | 2 | 6 | 7 => 1, 3 | 8 => 2, 4 | 9 | 11 => 4, 5 | 10 | 12 => 8, _ => continue };
            let Some(bytes) = (anzahl as usize).checked_mul(groesse) else { continue };
            let ort = if bytes <= 4 { e.saturating_add(8) } else { match self.u32(e.saturating_add(8)) { Some(x) => x as usize, None => continue } };
            m.insert(tag, (art, anzahl, ort));
        }
        m
    }

    fn text(&self, e: (u16, u32, usize)) -> Option<String> {
        let (art, anzahl, ort) = e;
        if art != 2 { return None; }
        let s = self.b.get(ort..ort.checked_add(anzahl as usize)?)?;
        let s = s.split(|&c| c == 0).next().unwrap_or(&[]);
        let t = String::from_utf8_lossy(s).trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    }

    fn zahl(&self, e: (u16, u32, usize)) -> Option<u32> {
        match e.0 { 3 => self.u16(e.2).map(|v| v as u32), 4 => self.u32(e.2), _ => None }
    }

    /// Drei RATIONAL (Grad, Minuten, Sekunden) als Grad mit Komma.
    fn grad(&self, e: (u16, u32, usize)) -> Option<f64> {
        if e.0 != 5 || e.1 < 3 { return None; }
        let mut w = [0.0; 3];
        for (k, x) in w.iter_mut().enumerate() {
            let z = self.u32(e.2.checked_add(8 * k)?)? as f64;
            let n = self.u32(e.2.checked_add(8 * k + 4)?)? as f64;
            if n == 0.0 { return None; }
            *x = z / n;
        }
        Some(w[0] + w[1] / 60.0 + w[2] / 3600.0)
    }
}

/// Die Angaben aus einem TIFF-Block. Kaputte Bloecke liefern, was sich
/// lesen liess -- ein Foto ohne lesbares Datum ist kein Fehler.
pub(crate) fn lesen(block: &[u8]) -> Felder {
    let mut f = Felder::new();
    let gross = if block.starts_with(b"MM\0*") { true } else if block.starts_with(b"II*\0") { false } else { return f };
    let t = Tiff { b: block, gross };
    let Some(ifd0) = t.u32(4).map(|o| t.ifd(o as usize)) else { return f };
    let exif = ifd0.get(&0x8769).and_then(|&e| t.zahl(e)).map(|o| t.ifd(o as usize)).unwrap_or_default();
    let gps = ifd0.get(&0x8825).and_then(|&e| t.zahl(e)).map(|o| t.ifd(o as usize)).unwrap_or_default();

    // Aufnahmedatum: wann das Bild entstand, sonst wann es digitalisiert,
    // sonst wann die Datei zuletzt geaendert wurde. "2024:05:17 14:03:22"
    // wird zu "2024-05-17 14:03:22" -- so liest es TIME_PARSE.
    let datum = [exif.get(&0x9003), exif.get(&0x9004), ifd0.get(&0x0132)].into_iter()
        .flatten().find_map(|&e| t.text(e).filter(|s| !s.starts_with("0000")));
    if let Some(d) = datum {
        let d = if d.len() >= 10 && d.as_bytes()[4] == b':' && d.as_bytes()[7] == b':' {
            format!("{}-{}-{}", &d[0..4], &d[5..7], &d[8..])
        } else { d };
        f.insert("date", d);
    }
    if let Some(o) = ifd0.get(&0x0112).and_then(|&e| t.zahl(e)) { f.insert("orientation", o.to_string()); }
    if let Some(s) = ifd0.get(&0x010F).and_then(|&e| t.text(e)) { f.insert("make", s); }
    if let Some(s) = ifd0.get(&0x0110).and_then(|&e| t.text(e)) { f.insert("model", s); }
    if let Some(s) = ifd0.get(&0x0131).and_then(|&e| t.text(e)) { f.insert("software", s); }
    let breite = exif.get(&0xA002).or(ifd0.get(&0x0100)).and_then(|&e| t.zahl(e));
    let hoehe = exif.get(&0xA003).or(ifd0.get(&0x0101)).and_then(|&e| t.zahl(e));
    if let Some(w) = breite { f.insert("width", w.to_string()); }
    if let Some(h) = hoehe { f.insert("height", h.to_string()); }
    for (wert, bezug, schluessel, minus) in [(2u16, 1u16, "latitude", "S"), (4, 3, "longitude", "W")] {
        if let Some(g) = gps.get(&wert).and_then(|&e| t.grad(e)) {
            let r = gps.get(&bezug).and_then(|&e| t.text(e)).unwrap_or_default();
            let g = if r.eq_ignore_ascii_case(minus) { -g } else { g };
            f.insert(schluessel, format!("{:.6}", g));
        }
    }
    f
}

/// Alles aus einer Bilddatei (die Bytes).
pub(crate) fn aus_datei(b: &[u8]) -> Felder {
    tiff_block(b).map(lesen).unwrap_or_default()
}

/// Drehen LOADIMAGE und IMAGE_FROM_BUFFER ein Foto nach seiner
/// Ausrichtung? Vorgabe ja, wie jeder Browser; `IMAGE_SET_AUTO_ORIENT`
/// schaltet es ab (bis 2026.61 lag ein Hochkant-Foto vom Handy quer).
pub(crate) static AUSRICHTEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub(crate) fn ausrichten_an() -> bool {
    AUSRICHTEN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Die Ausrichtung (Tag 0x0112) einer Bilddatei, 2..=8 -- None, wenn das
/// Bild so bleibt, wie es gespeichert ist (kein EXIF, 1, Unsinn).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub(crate) fn ausrichtung(b: &[u8]) -> Option<u16> {
    let o: u16 = aus_datei(b).get("orientation")?.parse().ok()?;
    (2..=8).contains(&o).then_some(o)
}

/// Ein Schritt, wie raylib ihn kann (`ImageRotateCW` ...).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Schritt { Rechts, Links, Waagrecht, Senkrecht }

/// Was ein Bild mit Ausrichtung `o` braucht, um aufrecht zu stehen:
/// 2 gespiegelt, 3 auf dem Kopf, 4 senkrecht gespiegelt, 5 an der
/// Hauptdiagonale gespiegelt, 6 nach rechts drehen, 7 an der Nebendiagonale
/// gespiegelt, 8 nach links drehen.
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub(crate) fn schritte(o: u16) -> &'static [Schritt] {
    use Schritt::*;
    match o {
        2 => &[Waagrecht],
        3 => &[Rechts, Rechts],
        4 => &[Senkrecht],
        5 => &[Rechts, Waagrecht],
        6 => &[Rechts],
        7 => &[Rechts, Senkrecht],
        8 => &[Links],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein kleiner TIFF-Block in Intel-Reihenfolge: IFD0 mit Hersteller,
    /// Ausrichtung und Verweisen auf EXIF- und GPS-Verzeichnis.
    fn block(gross: bool) -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        let u16b = |v: u16| if gross { v.to_be_bytes() } else { v.to_le_bytes() };
        let u32b = |v: u32| if gross { v.to_be_bytes() } else { v.to_le_bytes() };
        b.extend_from_slice(if gross { b"MM\0*" } else { b"II*\0" });
        b.extend_from_slice(&u32b(8));
        // IFD0 bei 8: 4 Eintraege -> 2 + 48 + 4 = 54 Bytes, Daten ab 62.
        let daten0 = 8 + 2 + 4 * 12 + 4;
        let make = b"Drachen AG\0";
        let exif_ort = daten0 + make.len();
        // EXIF-IFD: 2 Eintraege -> 2 + 24 + 4 = 30, Datum dahinter.
        let datum = b"2024:05:17 14:03:22\0";
        let gps_ort = exif_ort + 30 + datum.len();
        b.extend_from_slice(&u16b(4));
        let eintrag = |b: &mut Vec<u8>, tag: u16, art: u16, n: u32, wert: [u8; 4]| {
            b.extend_from_slice(&u16b(tag)); b.extend_from_slice(&u16b(art));
            b.extend_from_slice(&u32b(n)); b.extend_from_slice(&wert);
        };
        eintrag(&mut b, 0x010F, 2, make.len() as u32, u32b(daten0 as u32));
        let mut o = [0u8; 4]; o[..2].copy_from_slice(&u16b(6));
        eintrag(&mut b, 0x0112, 3, 1, o);
        eintrag(&mut b, 0x8769, 4, 1, u32b(exif_ort as u32));
        eintrag(&mut b, 0x8825, 4, 1, u32b(gps_ort as u32));
        b.extend_from_slice(&u32b(0));
        assert_eq!(b.len(), daten0);
        b.extend_from_slice(make);
        // EXIF-IFD
        b.extend_from_slice(&u16b(2));
        eintrag(&mut b, 0x9003, 2, datum.len() as u32, u32b((exif_ort + 30) as u32));
        eintrag(&mut b, 0xA002, 4, 1, u32b(4032));
        b.extend_from_slice(&u32b(0));
        b.extend_from_slice(datum);
        // GPS-IFD: 2 Eintraege (Bezug S, Breite 33 Grad 51' 54")
        assert_eq!(b.len(), gps_ort);
        b.extend_from_slice(&u16b(2));
        eintrag(&mut b, 1, 2, 2, *b"S\0\0\0");
        let werte_ort = gps_ort + 2 + 24 + 4;
        eintrag(&mut b, 2, 5, 3, u32b(werte_ort as u32));
        b.extend_from_slice(&u32b(0));
        for (z, n) in [(33u32, 1u32), (51, 1), (54, 1)] { b.extend_from_slice(&u32b(z)); b.extend_from_slice(&u32b(n)); }
        b
    }

    #[test]
    fn liest_datum_ausrichtung_hersteller_und_ort_in_beiden_reihenfolgen() {
        for gross in [false, true] {
            let f = lesen(&block(gross));
            assert_eq!(f.get("date").map(String::as_str), Some("2024-05-17 14:03:22"), "gross {}", gross);
            assert_eq!(f.get("orientation").map(String::as_str), Some("6"));
            assert_eq!(f.get("make").map(String::as_str), Some("Drachen AG"));
            assert_eq!(f.get("width").map(String::as_str), Some("4032"));
            assert_eq!(f.get("latitude").map(String::as_str), Some("-33.865000"));
            assert_eq!(f.get("model"), None);
        }
    }

    #[test]
    fn findet_den_block_in_jpeg_png_webp_und_heic() {
        let t = block(false);
        // JPEG: SOI, APP0 (JFIF), APP1 (Exif), SOS
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xE1];
        j.extend_from_slice(&((t.len() + 8) as u16).to_be_bytes());
        j.extend_from_slice(b"Exif\0\0"); j.extend_from_slice(&t);
        j.extend_from_slice(&[0xFF, 0xDA, 0, 2]);
        assert_eq!(aus_datei(&j).get("orientation").map(String::as_str), Some("6"));
        // PNG: Signatur, eXIf, IEND
        let mut p = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        p.extend_from_slice(&(t.len() as u32).to_be_bytes()); p.extend_from_slice(b"eXIf");
        p.extend_from_slice(&t); p.extend_from_slice(&[0; 4]);
        assert_eq!(aus_datei(&p).get("make").map(String::as_str), Some("Drachen AG"));
        // WebP: RIFF-Kopf, ein ungerader Abschnitt davor, dann EXIF
        let mut w = b"RIFF\0\0\0\0WEBPVP8X".to_vec();
        w.extend_from_slice(&3u32.to_le_bytes()); w.extend_from_slice(&[1, 2, 3, 0]);
        w.extend_from_slice(b"EXIF"); w.extend_from_slice(&(t.len() as u32).to_le_bytes()); w.extend_from_slice(&t);
        assert_eq!(aus_datei(&w).get("date").map(String::as_str), Some("2024-05-17 14:03:22"));
        // HEIC: ftyp-Kasten, irgendwo der Eintrag
        let mut h = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic....mdat".to_vec();
        h.extend_from_slice(&[0, 0, 0, 6]); h.extend_from_slice(b"Exif\0\0"); h.extend_from_slice(&t);
        assert_eq!(aus_datei(&h).get("width").map(String::as_str), Some("4032"));
        // TIFF: die Datei selbst
        assert_eq!(aus_datei(&t).get("orientation").map(String::as_str), Some("6"));
    }

    #[test]
    fn ohne_oder_mit_kaputtem_block_leer() {
        assert!(aus_datei(b"").is_empty());
        assert!(aus_datei(&[0xFF, 0xD8, 0xFF, 0xDA, 0, 2]).is_empty());
        assert!(aus_datei(b"GIF89a....").is_empty());
        let mut t = block(false);
        t.truncate(40);   // mitten im IFD0 abgeschnitten
        let f = lesen(&t);
        assert!(f.get("date").is_none());
        assert!(lesen(b"II*\0\xff\xff\xff\xff").is_empty());
    }

    #[test]
    fn ausrichtung_nur_2_bis_8() {
        let t = block(false);
        assert_eq!(ausrichtung(&t), Some(6));
        assert_eq!(ausrichtung(b"GIF89a...."), None);
        // Wert 1 (aufrecht) und Unsinn: nichts zu tun
        let ort = t.windows(4).position(|w| w == [0x12, 0x01, 3, 0]).unwrap() + 8;
        for (wert, erwartet) in [(1u8, None), (9, None), (0, None), (8, Some(8))] {
            let mut b = t.clone();
            b[ort] = wert;
            assert_eq!(ausrichtung(&b), erwartet, "wert {}", wert);
        }
    }

    /// Ein Raster aus Buchstaben, so wie raylib es dreht und spiegelt.
    fn anwenden(z: &[&str], o: u16) -> Vec<String> {
        let mut g: Vec<Vec<char>> = z.iter().map(|s| s.chars().collect()).collect();
        for s in schritte(o) {
            let (w, h) = (g[0].len(), g.len());
            g = match s {
                // rechts: neu(x, y) = alt(y, h-1-x), Breite und Hoehe tauschen
                Schritt::Rechts => (0..w).map(|y| (0..h).map(|x| g[h - 1 - x][y]).collect()).collect(),
                Schritt::Links => (0..w).map(|y| (0..h).map(|x| g[x][w - 1 - y]).collect()).collect(),
                Schritt::Waagrecht => g.iter().map(|r| r.iter().rev().copied().collect()).collect(),
                Schritt::Senkrecht => g.iter().rev().cloned().collect(),
            };
        }
        g.into_iter().map(|r| r.into_iter().collect()).collect()
    }

    #[test]
    fn schritte_ergeben_die_ausrichtung_nach_exif() {
        // Gespeichert: oben rot, gruen, blau; unten weiss, schwarz, gelb.
        // Erwartet nach der Festlegung in EXIF 2.32, Tag 0x0112.
        let alt = ["RGB", "WKY"];
        let erwartet: [&[&str]; 8] = [
            &["RGB", "WKY"], &["BGR", "YKW"], &["YKW", "BGR"], &["WKY", "RGB"],
            &["RW", "GK", "BY"], &["WR", "KG", "YB"], &["YB", "KG", "WR"], &["BY", "GK", "RW"],
        ];
        for (i, e) in erwartet.iter().enumerate() {
            assert_eq!(anwenden(&alt, i as u16 + 1), *e, "ausrichtung {}", i + 1);
        }
    }
}
