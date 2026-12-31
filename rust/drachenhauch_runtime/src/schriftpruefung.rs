//! Schriftdateien pruefen, bevor raylib sie sieht.
//!
//! raylib liest TrueType/OpenType mit stb_truetype, und das vertraut der
//! Datei: eine leere oder halb geladene Datei liest es ueber das Ende hinaus
//! (0xC0000005), eine beschaedigte bricht mit einer Assertion ab -- beides
//! beendet das Programm an TRY vorbei. Hier wird vorher nachgesehen; was
//! nicht stimmt, ist ein gewoehnlicher Fehler.

use ttf_parser::{Face, GlyphId};

/// Groesser wird eine Schrift nicht gebacken: weit darueber rechnet
/// stb_truetype mit FLOAT so ungenau, dass eine Assertion faellt.
pub(crate) const GROESSTE_SCHRIFT: i32 = 4096;
/// Ueber 32768 Punkten Kante verdoppelt raylib den Schriftbogen auf 65536, und
/// dessen Flaeche passt nicht mehr in sein `int` (0xC0000005). Etwas Luft,
/// weil die Breite hier nur aus den Vorschueben geschaetzt ist.
const BOGEN_KANTE: f64 = 32000.0;

const BESCHAEDIGT: &str = "die Schriftdatei ist beschaedigt oder unvollstaendig";

fn be16(d: &[u8], o: usize) -> Option<u16> { d.get(o..o.checked_add(2)?).map(|b| u16::from_be_bytes([b[0], b[1]])) }
fn be32(d: &[u8], o: usize) -> Option<u32> { d.get(o..o.checked_add(4)?).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])) }

/// Die Kennungen, die stb_truetype als Schrift annimmt. Alles andere weist
/// raylib selbst ab, mit seiner gewohnten Meldung.
fn ist_schrift(d: &[u8]) -> bool {
    matches!(d.get(..4), Some(b"\x00\x01\x00\x00" | b"1\0\0\0" | b"typ1" | b"OTTO" | b"true"))
}

fn tabelle<'a>(d: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let n = be16(d, 4)? as usize;
    (0..n).map(|t| 12 + 16 * t).find(|&e| d.get(e..e + 4) == Some(&name[..])).and_then(|e| {
        let von = be32(d, e + 8)? as usize;
        d.get(von..von.checked_add(be32(d, e + 12)? as usize)?)
    })
}

/// Liegt alles, was das Inhaltsverzeichnis nennt, auch in der Datei?
pub(crate) fn aufbau_pruefen(d: &[u8]) -> Result<(), String> {
    if d.len() < 12 { return Err(BESCHAEDIGT.into()); }
    if !ist_schrift(d) { return Ok(()); }
    let n = be16(d, 4).unwrap_or(0) as usize;
    for t in 0..n {
        let e = 12 + 16 * t;
        let ganz = be32(d, e + 8).zip(be32(d, e + 12))
            .is_some_and(|(von, laenge)| von as u64 + laenge as u64 <= d.len() as u64);
        if !ganz { return Err(BESCHAEDIGT.into()); }
    }
    Ok(())
}

/// Stimmen die Pruefsummen der Tabellen, aus denen die Glyphen kommen?
fn pruefsummen_stimmen(d: &[u8]) -> bool {
    let n = be16(d, 4).unwrap_or(0) as usize;
    (0..n).all(|t| {
        let e = 12 + 16 * t;
        let Some(name) = d.get(e..e + 4) else { return false };
        // `head` traegt die Summe der ganzen Datei und zaehlt darum anders.
        if !matches!(name, b"glyf" | b"loca" | b"cmap" | b"hhea" | b"hmtx" | b"maxp" | b"CFF ") { return true; }
        let (Some(soll), Some(von), Some(laenge)) = (be32(d, e + 4), be32(d, e + 8), be32(d, e + 12)) else { return false };
        let Some(inhalt) = d.get(von as usize..von as usize + laenge as usize) else { return false };
        let ist = inhalt.chunks(4).fold(0u32, |s, c| {
            let mut w = [0u8; 4];
            w[..c.len()].copy_from_slice(c);
            s.wrapping_add(u32::from_be_bytes(w))
        });
        ist == soll
    })
}

struct Nichts;
impl ttf_parser::OutlineBuilder for Nichts {
    fn move_to(&mut self, _: f32, _: f32) {}
    fn line_to(&mut self, _: f32, _: f32) {}
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    fn close(&mut self) {}
}

/// Die Umrisse einer TrueType-Schrift (`glyf` mit ihrem Verzeichnis `loca`).
struct Umrisse<'a> { glyf: &'a [u8], loca: &'a [u8], lang: bool }

impl<'a> Umrisse<'a> {
    /// Die Bytes einer Glyphe; `Some(leer)` = kein Umriss (Leerzeichen).
    fn glyphe(&self, g: u16) -> Option<&'a [u8]> {
        let ort = |k: usize| if self.lang { be32(self.loca, k * 4).map(|v| v as usize) }
                             else { be16(self.loca, k * 2).map(|v| v as usize * 2) };
        self.glyf.get(ort(g as usize)?..ort(g as usize + 1)?)
    }

    /// Kann stb_truetype diese Glyphe lesen? Zusammengesetzte Glyphen nimmt
    /// es nur mit Versatz in Punkten (`ARGS_ARE_XY_VALUES`) -- sonst bricht
    /// es mit `assert(0)` ab --, und einen Kreis verfolgt es endlos.
    fn lesbar(&self, g: u16, tiefe: u32) -> bool {
        let Some(d) = self.glyphe(g) else { return false };
        if d.is_empty() { return true; }
        let Some(umrisse) = be16(d, 0).map(|v| v as i16) else { return false };
        if umrisse >= 0 { return d.len() >= 10; }
        if tiefe > 16 { return false; }
        let mut o = 10;
        loop {
            let (Some(art), Some(teil)) = (be16(d, o), be16(d, o + 2)) else { return false };
            if art & 2 == 0 || !self.lesbar(teil, tiefe + 1) { return false; }
            o += 4 + if art & 1 != 0 { 4 } else { 2 };
            o += if art & 8 != 0 { 2 } else if art & 0x40 != 0 { 4 } else if art & 0x80 != 0 { 8 } else { 0 };
            if o > d.len() { return false; }
            if art & 0x20 == 0 { return true; }
        }
    }

    /// Der Rahmen, den die Glyphe selbst nennt: stb_truetype legt danach das
    /// Bild an und zeichnet den Umriss hinein.
    fn rahmen(&self, g: u16) -> Option<[i16; 4]> {
        let d = self.glyphe(g)?;
        Some([be16(d, 2)? as i16, be16(d, 4)? as i16, be16(d, 6)? as i16, be16(d, 8)? as i16])
    }
}

/// Alles, was vor dem Backen feststehen muss: die Datei ist ganz, die
/// verlangten Zeichen sind lesbar, und sie passen in einen Schriftbogen.
pub(crate) fn backbar(d: &[u8], groesse: i32, zeichen: &str) -> Result<(), String> {
    aufbau_pruefen(d)?;
    if !ist_schrift(d) { return Ok(()); }
    if groesse > GROESSTE_SCHRIFT {
        return Err(format!("die Groesse {} ist zu gross, hoechstens {}", groesse, GROESSTE_SCHRIFT));
    }
    let face = Face::parse(d, 0).map_err(|_| BESCHAEDIGT.to_string())?;
    let umrisse = match (tabelle(d, b"glyf"), tabelle(d, b"loca"), tabelle(d, b"head")) {
        (Some(glyf), Some(loca), Some(head)) => Some(Umrisse { glyf, loca, lang: be16(head, 50) != Some(0) }),
        _ => None,
    };
    let heil = pruefsummen_stimmen(d);
    let hoehe = face.ascender() as f64 - face.descender() as f64;
    if hoehe <= 0.0 { return Err(BESCHAEDIGT.into()); }
    let mass = groesse as f64 / hoehe;
    let mut breite = 0.0f64;
    for c in zeichen.chars() {
        let Some(g) = face.glyph_index(c) else { continue };
        breite += face.glyph_hor_advance(g).unwrap_or(0) as f64 * mass + 8.0;
        if let Some(u) = &umrisse {
            if !u.lesbar(g.0, 0) { return Err(BESCHAEDIGT.into()); }
        }
        // Stimmt eine Pruefsumme nicht, sagt das allein noch nichts (manche
        // Werkzeuge rechnen sie nicht nach) -- dann entscheidet der Umriss.
        if !heil && !umriss_passt(&face, umrisse.as_ref(), g) { return Err(BESCHAEDIGT.into()); }
    }
    // Wie raylibs GenImageFontAtlas die Kante schaetzt.
    if (breite * (groesse as f64 + 8.0) * 1.2).sqrt() > BOGEN_KANTE {
        return Err(format!("in der Groesse {} passen die Zeichen nicht in eine Textur -- eine kleinere Groesse oder weniger Zeichen nehmen", groesse));
    }
    Ok(())
}

/// Liegt der Umriss in dem Rahmen, den die Glyphe nennt (mit Luft)?
fn umriss_passt(face: &Face, umrisse: Option<&Umrisse>, g: GlyphId) -> bool {
    let gezeichnet = face.outline_glyph(g, &mut Nichts);
    let Some(u) = umrisse else { return true };
    if u.glyphe(g.0).is_some_and(|d| d.is_empty()) { return true; }
    let (Some(b), Some(r)) = (gezeichnet, u.rahmen(g.0)) else { return false };
    let luft = face.units_per_em() as i32 / 8;
    r[0] <= r[2] && r[1] <= r[3]
        && b.x_min as i32 >= r[0] as i32 - luft && b.y_min as i32 >= r[1] as i32 - luft
        && b.x_max as i32 <= r[2] as i32 + luft && b.y_max as i32 <= r[3] as i32 + luft
}

#[cfg(all(test, feature = "schriften"))]
mod tests {
    use super::*;

    const TEXT: &str = "Hallo Welt äöüÄÖÜß 0123456789";

    #[test]
    fn heile_schrift_ist_backbar() {
        let d = dejavu::sans::regular();
        assert_eq!(backbar(d, 24, TEXT), Ok(()));
        assert!(pruefsummen_stimmen(d));
    }

    #[test]
    fn jede_abgeschnittene_schrift_ist_ein_fehler() {
        let d = dejavu::sans::regular();
        assert!(backbar(&[], 24, TEXT).is_err());
        for n in (0..d.len() - 4).step_by(d.len() / 200) {
            assert!(backbar(&d[..n], 24, TEXT).is_err(), "nach {} Bytes abgeschnitten", n);
        }
    }

    #[test]
    fn groesse_hat_eine_grenze() {
        let d = dejavu::sans::regular();
        assert!(backbar(d, 20000, "A").unwrap_err().contains("hoechstens 4096"));
        let latein: String = (32u8..=255).map(char::from).collect();
        assert_eq!(backbar(d, 1000, &latein), Ok(()));
        assert!(backbar(d, 4000, &latein).unwrap_err().contains("passen die Zeichen nicht"));
    }

    /// Eine zusammengesetzte Glyphe ohne `ARGS_ARE_XY_VALUES` ist ein
    /// `assert(0)` in stb_truetype, eine, die sich selbst enthaelt, endlos.
    #[test]
    fn zusammengesetzte_glyphen_werden_nachgesehen() {
        let heil = dejavu::sans::regular();
        let glyf = tabelle(heil, b"glyf").unwrap();
        let u = Umrisse { glyf, loca: tabelle(heil, b"loca").unwrap(), lang: true };
        let g = Face::parse(heil, 0).unwrap().glyph_index('\u{e4}').unwrap().0;
        let ort = u.glyphe(g).unwrap().as_ptr() as usize - heil.as_ptr() as usize;
        assert!((be16(heil, ort).unwrap() as i16) < 0, "keine zusammengesetzte Glyphe");
        let mut d = heil.to_vec();
        d[ort + 11] &= !2;
        assert!(backbar(&d, 24, "\u{e4}").is_err());
        assert_eq!(backbar(&d, 24, "a"), Ok(()));
        let mut d = heil.to_vec();
        d[ort + 12..ort + 14].copy_from_slice(&g.to_be_bytes());
        assert!(backbar(&d, 24, "\u{e4}").is_err());
    }

    /// Verfaelschte Bytes duerfen die Pruefung selbst nie umwerfen.
    #[test]
    fn verfaelschte_schrift_wirft_nichts_um() {
        let mut d = dejavu::sans::regular().to_vec();
        let mut z = 7u64;
        for _ in 0..60 {
            z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let k = (z >> 20) as usize % d.len();
            let alt = d[k];
            d[k] ^= 0x5A;
            let _ = backbar(&d, 24, TEXT);
            d[k] = alt;
        }
    }
}
