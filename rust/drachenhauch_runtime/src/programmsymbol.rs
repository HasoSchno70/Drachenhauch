//! Programmsymbole: .ico-Dateien bauen und lesen, und (Windows) das Symbol
//! einer exportierten Exe setzen (`dhrt --export ... --symbol bild.ico`).
//! Gefunden beim Bau von Bildzwilling (Befund 17): die exportierte Exe trug
//! im Explorer, beim Anheften und unter "Apps & Features" kein eigenes
//! Symbol, und eine .ico schrieb das Programm selbst per BUFFER_*.
//!
//! Die Bilder einer .ico sind hier immer PNG (seit Windows Vista erlaubt) --
//! so braucht es keinen eigenen BMP/Masken-Weg; gelesen wird aber jede .ico,
//! auch mit BMP-Bildern (die gehen unveraendert in die Ressource).

// .ico schreiben braucht die Grafik (IMAGE_SAVE), die Ressource Windows.
#![cfg_attr(not(all(windows, feature = "graphics")), allow(dead_code))]

/// Ein Bild einer .ico: Masse, Kopfangaben und die Bytes (PNG oder BMP
/// ohne Dateikopf, so wie sie in .ico und Ressource stehen).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IcoBild {
    pub w: u32,
    pub h: u32,
    pub farben: u8,
    pub ebenen: u16,
    pub bits: u16,
    pub daten: Vec<u8>,
}

impl IcoBild {
    /// Ein PNG als Bild einer .ico.
    pub(crate) fn aus_png(daten: Vec<u8>) -> Option<IcoBild> {
        let (w, h) = png_masse(&daten)?;
        Some(IcoBild { w, h, farben: 0, ebenen: 1, bits: 32, daten })
    }
}

/// Breite und Hoehe aus dem Kopf eines PNG.
pub(crate) fn png_masse(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || &b[0..8] != b"\x89PNG\r\n\x1a\n" || &b[12..16] != b"IHDR" { return None; }
    let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
    let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
    Some((w, h))
}

/// In .ico und Ressource steht eine Seite in einem Byte, 0 heisst 256.
fn masz_byte(n: u32) -> u8 { if n >= 256 { 0 } else { n as u8 } }

/// Die Bytes einer .ico-Datei.
pub(crate) fn ico_bauen(bilder: &[IcoBild]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&(bilder.len() as u16).to_le_bytes());
    let mut ort = 6 + 16 * bilder.len() as u32;
    for i in bilder {
        b.extend_from_slice(&[masz_byte(i.w), masz_byte(i.h), i.farben, 0]);
        b.extend_from_slice(&i.ebenen.to_le_bytes());
        b.extend_from_slice(&i.bits.to_le_bytes());
        b.extend_from_slice(&(i.daten.len() as u32).to_le_bytes());
        b.extend_from_slice(&ort.to_le_bytes());
        ort += i.daten.len() as u32;
    }
    for i in bilder { b.extend_from_slice(&i.daten); }
    b
}

/// Die Bilder einer .ico-Datei; `wo` nennt sie in der Meldung.
pub(crate) fn ico_lesen(b: &[u8], wo: &str) -> Result<Vec<IcoBild>, String> {
    let kaputt = || format!("--symbol: '{}' ist keine gueltige .ico-Datei", wo);
    let u16_an = |o: usize| b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]));
    let u32_an = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    if u16_an(0) != Some(0) || u16_an(2) != Some(1) { return Err(kaputt()); }
    let n = u16_an(4).ok_or_else(kaputt)? as usize;
    if n == 0 { return Err(kaputt()); }
    let mut bilder = Vec::with_capacity(n);
    for k in 0..n {
        let e = 6 + 16 * k;
        let kopf = b.get(e..e + 16).ok_or_else(kaputt)?;
        let groesse = u32_an(e + 8).ok_or_else(kaputt)? as usize;
        let ort = u32_an(e + 12).ok_or_else(kaputt)? as usize;
        let daten = b.get(ort..ort.checked_add(groesse).ok_or_else(kaputt)?).ok_or_else(kaputt)?.to_vec();
        let seite = |x: u8| if x == 0 { 256 } else { x as u32 };
        // Ein PNG nennt seine Masse selbst (der Kopf kann luegen).
        let (w, h) = png_masse(&daten).unwrap_or((seite(kopf[0]), seite(kopf[1])));
        bilder.push(IcoBild {
            w, h, farben: kopf[2],
            ebenen: u16_an(e + 4).ok_or_else(kaputt)?,
            bits: u16_an(e + 6).ok_or_else(kaputt)?,
            daten,
        });
    }
    Ok(bilder)
}

/// Der Kopf einer Symbolgruppe (RT_GROUP_ICON): wie der .ico-Kopf, aber
/// statt des Orts die Nummer der RT_ICON-Ressource.
pub(crate) fn gruppe(bilder: &[IcoBild], erste_id: u16) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&(bilder.len() as u16).to_le_bytes());
    for (k, i) in bilder.iter().enumerate() {
        b.extend_from_slice(&[masz_byte(i.w), masz_byte(i.h), i.farben, 0]);
        b.extend_from_slice(&i.ebenen.to_le_bytes());
        b.extend_from_slice(&i.bits.to_le_bytes());
        b.extend_from_slice(&(i.daten.len() as u32).to_le_bytes());
        b.extend_from_slice(&(erste_id + k as u16).to_le_bytes());
    }
    b
}

/// Das Symbol einer Exe setzen: Gruppe 1, Bilder ab Nummer 1. Explorer,
/// Taskleiste und "Apps & Features" nehmen die erste Gruppe. Die Laufzeit
/// selbst hat keine, es gibt also nichts zu verdraengen.
#[cfg(windows)]
pub(crate) fn in_exe_setzen(exe: &std::path::Path, bilder: &[IcoBild]) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW};
    use windows::Win32::UI::WindowsAndMessaging::{RT_GROUP_ICON, RT_ICON};
    let fehler = |e: windows::core::Error| format!("das Symbol liess sich nicht in '{}' schreiben: {}", exe.display(), e.message());
    let breit: Vec<u16> = exe.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let nummer = |n: u16| PCWSTR(n as usize as *const u16);
    unsafe {
        let h = BeginUpdateResourceW(PCWSTR(breit.as_ptr()), false).map_err(fehler)?;
        let mut alles = Ok(());
        for (k, i) in bilder.iter().enumerate() {
            alles = UpdateResourceW(h, RT_ICON, nummer(1 + k as u16), 0,
                Some(i.daten.as_ptr() as *const _), i.daten.len() as u32);
            if alles.is_err() { break; }
        }
        let g = gruppe(bilder, 1);
        if alles.is_ok() {
            alles = UpdateResourceW(h, RT_GROUP_ICON, nummer(1), 0, Some(g.as_ptr() as *const _), g.len() as u32);
        }
        match alles {
            Ok(()) => EndUpdateResourceW(h, false).map_err(fehler),
            Err(e) => { let _ = EndUpdateResourceW(h, true); Err(fehler(e)) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0, 1, 2, 3, 4]);
        b
    }

    #[test]
    fn ico_hin_und_zurueck() {
        let bilder = vec![IcoBild::aus_png(png(256, 256)).unwrap(), IcoBild::aus_png(png(16, 16)).unwrap()];
        let ico = ico_bauen(&bilder);
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(ico[6], 0, "256 steht als 0");
        assert_eq!(ico_lesen(&ico, "x.ico").unwrap(), bilder);
    }

    #[test]
    fn kaputte_ico_wird_gemeldet() {
        assert!(ico_lesen(b"\0\0\x01\0\x01\0", "a.ico").unwrap_err().contains("a.ico"));
        let mut ico = ico_bauen(&[IcoBild::aus_png(png(16, 16)).unwrap()]);
        ico.truncate(ico.len() - 3);
        assert!(ico_lesen(&ico, "b.ico").is_err());
        assert!(ico_lesen(&png(16, 16), "c.png").is_err());
    }

    #[test]
    fn gruppe_nennt_die_nummern() {
        let bilder = vec![IcoBild::aus_png(png(48, 48)).unwrap(), IcoBild::aus_png(png(32, 32)).unwrap()];
        let g = gruppe(&bilder, 1);
        assert_eq!(g.len(), 6 + 2 * 14);
        assert_eq!(&g[6..8], &[48, 48]);
        assert_eq!(u16::from_le_bytes([g[18], g[19]]), 1);
        assert_eq!(u16::from_le_bytes([g[32], g[33]]), 2);
    }
}
