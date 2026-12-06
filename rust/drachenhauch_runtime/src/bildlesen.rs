//! Bildformate, die raylib nicht liest: WebP und TIFF, beide in reinem Rust
//! (`image-webp`, `tiff` -- dieselben Crates, die krilla und arboard schon in
//! den Baum bringen). Liefert RGBA-Punkte, aus denen graphics.rs ein IMAGE
//! macht; ohne Fenster pruefbar. Gefunden beim Bau von Bildzwilling
//! (Befund 3): Fotos aus dem Netz sind oft WebP, Scans oft TIFF.
//!
//! HEIC (iPhone-Fotos) bringt dhrt keinen eigenen Decoder mit: libheif/
//! libde265 sind C-Code unter LGPL, und HEVC ist patentbelastet -- beides
//! passt nicht in eine Laufzeit, die mit jedem Programm ausgeliefert wird.
//! Unter Windows liest es WIC, das System selbst (mit den Erweiterungen
//! "HEIF-Bilderweiterungen" und "HEVC-Videoerweiterungen", auf vielen
//! Rechnern vorinstalliert); fehlen sie, oder auf anderen Systemen, sagt
//! die Meldung, warum und was hilft, statt "kein Bild".

use std::io::Cursor;

/// Was die ersten Bytes ueber eine Datei sagen, die raylib nicht liest.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Art { Webp, Tiff, Heic }

pub(crate) fn art(b: &[u8]) -> Option<Art> {
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" { return Some(Art::Webp); }
    if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") { return Some(Art::Tiff); }
    if b.len() >= 12 && &b[4..8] == b"ftyp" {
        let marke = &b[8..12];
        if [&b"heic"[..], b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1", b"avif"].contains(&marke) {
            return Some(Art::Heic);
        }
    }
    None
}

/// Ein Bild als RGBA: Punkte Zeile fuer Zeile, Breite, Hoehe.
pub(crate) type Rgba = (Vec<u8>, u32, u32);

/// Bilder ueber dieser Punktzahl lehnen beide Leser ab (ein kaputter Kopf
/// verspricht sonst Gigabytes).
const MAX_PUNKTE: u64 = 1 << 28;

pub(crate) fn lesen(b: &[u8], art: Art, fn_: &str) -> Result<Rgba, String> {
    match art {
        Art::Webp => webp(b, fn_),
        Art::Tiff => tiff(b, fn_),
        Art::Heic => heic(b, fn_),
    }
}

#[cfg(not(windows))]
fn heic(_b: &[u8], fn_: &str) -> Result<Rgba, String> {
    Err(format!(
        "{}: HEIC/HEIF (Fotos von iPhone und manchen Android-Geraeten) liest Drachenhauch nur unter Windows -- das Bild vorher als JPG speichern (Kamera-Einstellung 'Maximal kompatibel'); IMAGE_EXIF$ liest das Aufnahmedatum trotzdem",
        fn_))
}

/// HEIC ueber WIC. Der Decoder gehoert zur Store-Erweiterung "HEIF-
/// Bilderweiterungen", das Bild darin dekodiert die "HEVC-
/// Videoerweiterungen"; fehlt eine, scheitert ein anderer Schritt.
#[cfg(windows)]
fn heic(b: &[u8], fn_: &str) -> Result<Rgba, String> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    let fehlt = |e: windows::core::Error| format!(
        "{}: HEIC/HEIF liest Windows erst mit den Erweiterungen 'HEIF-Bilderweiterungen' und 'HEVC-Videoerweiterungen' aus dem Microsoft Store ({}) -- oder das Bild vorher als JPG speichern (Kamera-Einstellung 'Maximal kompatibel'); IMAGE_EXIF$ liest das Aufnahmedatum trotzdem",
        fn_, format!("0x{:08X}", e.code().0 as u32));
    unsafe {
        // Wie rechtschreibung.rs: STA, damit OLE (Ablage, Ziehen) danach
        // noch geht; war COM schon an, ist die Antwort egal.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(fehlt)?;
        let s = f.CreateStream().map_err(fehlt)?;
        s.InitializeFromMemory(b).map_err(fehlt)?;
        let dec = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).map_err(fehlt)?;
        let bild = dec.GetFrame(0).map_err(fehlt)?;
        let (mut w, mut h) = (0u32, 0u32);
        bild.GetSize(&mut w, &mut h).map_err(fehlt)?;
        if w == 0 || h == 0 || (w as u64) * (h as u64) > MAX_PUNKTE {
            return Err(format!("{}: HEIC mit {}x{} Punkten geht nicht", fn_, w, h));
        }
        let conv = f.CreateFormatConverter().map_err(fehlt)?;
        conv.Initialize(&bild, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).map_err(fehlt)?;
        let mut px = vec![0u8; (w as usize) * (h as usize) * 4];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px).map_err(fehlt)?;
        Ok((px, w, h))
    }
}

fn webp(b: &[u8], fn_: &str) -> Result<Rgba, String> {
    let mut d = image_webp::WebPDecoder::new(Cursor::new(b))
        .map_err(|e| format!("{}: WebP liess sich nicht lesen ({})", fn_, e))?;
    let (w, h) = d.dimensions();
    if w == 0 || h == 0 || (w as u64) * (h as u64) > MAX_PUNKTE {
        return Err(format!("{}: WebP mit {}x{} Punkten geht nicht", fn_, w, h));
    }
    let n = d.output_buffer_size().ok_or_else(|| format!("{}: WebP zu gross", fn_))?;
    let mut roh = vec![0u8; n];
    // Bei einem bewegten WebP das erste Bild.
    d.read_image(&mut roh).map_err(|e| format!("{}: WebP liess sich nicht lesen ({})", fn_, e))?;
    let px = if d.has_alpha() { roh } else { rgb_zu_rgba(&roh) };
    Ok((px, w, h))
}

fn rgb_zu_rgba(rgb: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(rgb.len() / 3 * 4);
    for p in rgb.chunks_exact(3) { v.extend_from_slice(&[p[0], p[1], p[2], 255]); }
    v
}

fn tiff(b: &[u8], fn_: &str) -> Result<Rgba, String> {
    use tiff::decoder::{Decoder, DecodingResult};
    use tiff::ColorType;
    let fehler = |e: tiff::TiffError| format!("{}: TIFF liess sich nicht lesen ({})", fn_, e);
    let mut d = Decoder::new(Cursor::new(b)).map_err(fehler)?;
    let (w, h) = d.dimensions().map_err(fehler)?;
    if w == 0 || h == 0 || (w as u64) * (h as u64) > MAX_PUNKTE {
        return Err(format!("{}: TIFF mit {}x{} Punkten geht nicht", fn_, w, h));
    }
    let farbe = d.colortype().map_err(fehler)?;
    // Alles auf 8 Bit je Kanal: 16 Bit behalten das obere Byte.
    let werte: Vec<u8> = match d.read_image().map_err(fehler)? {
        DecodingResult::U8(v) => v,
        DecodingResult::U16(v) => v.iter().map(|x| (x >> 8) as u8).collect(),
        _ => return Err(format!("{}: TIFF mit Gleitkomma- oder 32-Bit-Werten liest Drachenhauch nicht ({})", fn_, format!("{:?}", farbe))),
    };
    let n = (w as usize) * (h as usize);
    let kanaele = match farbe {
        ColorType::Gray(8 | 16) => 1, ColorType::GrayA(8 | 16) => 2,
        ColorType::RGB(8 | 16) => 3, ColorType::RGBA(8 | 16) => 4,
        ColorType::CMYK(8 | 16) => 4,
        andere => return Err(format!("{}: diese TIFF-Farbart liest Drachenhauch nicht ({}) -- gelesen werden Grau, RGB, RGBA und CMYK mit 8 oder 16 Bit", fn_, format!("{:?}", andere))),
    };
    if werte.len() < n * kanaele {
        return Err(format!("{}: TIFF ist unvollstaendig ({} statt {} Werte)", fn_, werte.len(), n * kanaele));
    }
    let mut px = Vec::with_capacity(n * 4);
    for p in werte.chunks_exact(kanaele).take(n) {
        match (farbe, kanaele) {
            (_, 1) => px.extend_from_slice(&[p[0], p[0], p[0], 255]),
            (_, 2) => px.extend_from_slice(&[p[0], p[0], p[0], p[1]]),
            (_, 3) => px.extend_from_slice(&[p[0], p[1], p[2], 255]),
            (ColorType::CMYK(_), _) => {
                let k = 255 - p[3] as u32;
                let c = |x: u8| ((255 - x as u32) * k / 255) as u8;
                px.extend_from_slice(&[c(p[0]), c(p[1]), c(p[2]), 255]);
            }
            _ => px.extend_from_slice(&[p[0], p[1], p[2], p[3]]),
        }
    }
    Ok((px, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein unkomprimiertes TIFF (Intel) mit 2x1 Punkten, RGB 8 Bit.
    fn tiff_2x1() -> Vec<u8> {
        let mut b = b"II*\0".to_vec();
        b.extend_from_slice(&8u32.to_le_bytes());
        let eintraege: [(u16, u16, u32, u32); 9] = [
            (256, 3, 1, 2),     // Breite
            (257, 3, 1, 1),     // Hoehe
            (258, 3, 1, 8),     // Bits je Kanal (eine Zahl gilt fuer alle)
            (259, 3, 1, 1),     // keine Kompression
            (262, 3, 1, 2),     // RGB
            (273, 4, 1, 8 + 2 + 9 * 12 + 4), // Ort der Punkte
            (277, 3, 1, 3),     // drei Kanaele
            (278, 3, 1, 1),     // Zeilen je Streifen
            (279, 4, 1, 6),     // Bytes im Streifen
        ];
        b.extend_from_slice(&(eintraege.len() as u16).to_le_bytes());
        for (tag, art, n, wert) in eintraege {
            b.extend_from_slice(&tag.to_le_bytes()); b.extend_from_slice(&art.to_le_bytes());
            b.extend_from_slice(&n.to_le_bytes());
            if art == 3 { b.extend_from_slice(&(wert as u16).to_le_bytes()); b.extend_from_slice(&[0, 0]); }
            else { b.extend_from_slice(&wert.to_le_bytes()); }
        }
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&[255, 0, 0, 0, 0, 255]);
        b
    }

    #[test]
    fn erkennt_webp_tiff_und_heic() {
        assert_eq!(art(b"RIFF\0\0\0\0WEBPVP8 "), Some(Art::Webp));
        assert_eq!(art(b"II*\0...."), Some(Art::Tiff));
        assert_eq!(art(b"MM\0*...."), Some(Art::Tiff));
        assert_eq!(art(b"\0\0\0\x18ftypheic\0\0\0\0"), Some(Art::Heic));
        assert_eq!(art(b"\0\0\0\x18ftypmp42\0\0\0\0"), None);
        assert_eq!(art(&[0x89, b'P', b'N', b'G']), None);
    }

    #[test]
    fn liest_ein_kleines_tiff() {
        let (px, w, h) = lesen(&tiff_2x1(), Art::Tiff, "LOADIMAGE").unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(px, vec![255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn kaputtes_und_heic_melden_den_befehl() {
        let e = lesen(b"RIFF\0\0\0\0WEBPxxxx", Art::Webp, "LOADIMAGE").unwrap_err();
        assert!(e.starts_with("LOADIMAGE: WebP"), "{}", e);
        let mut t = tiff_2x1(); t.truncate(20);
        assert!(lesen(&t, Art::Tiff, "IMAGE_FROM_BUFFER").unwrap_err().starts_with("IMAGE_FROM_BUFFER: TIFF"));
        assert!(lesen(b"\0\0\0\x18ftypheic\0\0\0\0", Art::Heic, "LOADIMAGE").unwrap_err().contains("HEIC"));
    }
}
