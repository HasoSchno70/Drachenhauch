//! Eine WAV-Datei lesen, fuer AUDIOENC_CONVERT: PCM mit 8, 16, 24 oder 32
//! Bit und 32-Bit-Gleitkomma, als 16 Bit.

pub struct Wav {
    pub rate: u32,
    pub kanaele: u16,
    pub werte: Vec<i16>, // verschraenkt
}

fn u16_an(b: &[u8], i: usize) -> u16 { u16::from_le_bytes([b[i], b[i + 1]]) }
fn u32_an(b: &[u8], i: usize) -> u32 { u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }

pub fn lesen(b: &[u8]) -> Result<Wav, String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("keine WAV-Datei".into());
    }
    let mut pos = 12;
    let mut form: Option<(u16, u16, u32, u16)> = None; // Art, Kanaele, Rate, Bits
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let n = u32_an(b, pos + 4) as usize;
        let ab = pos + 8;
        let bis = (ab + n).min(b.len());
        if id == b"fmt " {
            if bis - ab < 16 { return Err("der Abschnitt fmt ist zu kurz".into()); }
            let mut art = u16_an(b, ab);
            if art == 0xFFFE && bis - ab >= 26 { art = u16_an(b, ab + 24); }
            form = Some((art, u16_an(b, ab + 2), u32_an(b, ab + 4), u16_an(b, ab + 14)));
        } else if id == b"data" {
            let (art, kanaele, rate, bits) = form.ok_or("die Form steht hinter den Daten")?;
            if kanaele == 0 || rate == 0 { return Err("Kanaele oder Rate fehlen".into()); }
            let d = &b[ab..bis];
            let werte: Vec<i16> = match (art, bits) {
                (1, 8) => d.iter().map(|&v| ((v as i16) - 128) << 8).collect(),
                (1, 16) => d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(),
                (1, 24) => d.chunks_exact(3).map(|c| i16::from_le_bytes([c[1], c[2]])).collect(),
                (1, 32) => d.chunks_exact(4).map(|c| i16::from_le_bytes([c[2], c[3]])).collect(),
                (3, 32) => d.chunks_exact(4)
                    .map(|c| (f32::from_le_bytes([c[0], c[1], c[2], c[3]]).clamp(-1.0, 1.0) * 32767.0).round() as i16)
                    .collect(),
                _ => return Err(format!("Art {} mit {} Bit kann es nicht lesen (nur PCM mit 8, 16, 24, 32 Bit oder 32-Bit-Gleitkomma)", art, bits)),
            };
            let ganz = werte.len() / kanaele as usize * kanaele as usize;
            let mut werte = werte;
            werte.truncate(ganz);
            return Ok(Wav { rate, kanaele, werte });
        }
        pos = ab + n + n % 2;
    }
    Err(if form.is_some() { "ohne Daten" } else { "keine WAV-Datei" }.into())
}

#[cfg(test)]
pub fn schreiben(rate: u32, kanaele: u16, art: u16, bits: u16, daten: &[u8]) -> Vec<u8> {
    let mut b = b"RIFF".to_vec();
    b.extend_from_slice(&(36 + daten.len() as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt \x10\x00\x00\x00");
    b.extend_from_slice(&art.to_le_bytes());
    b.extend_from_slice(&kanaele.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    let block = kanaele * bits / 8;
    b.extend_from_slice(&(rate * block as u32).to_le_bytes());
    b.extend_from_slice(&block.to_le_bytes());
    b.extend_from_slice(&bits.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(daten.len() as u32).to_le_bytes());
    b.extend_from_slice(daten);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arten() {
        let w = lesen(&schreiben(8000, 1, 1, 8, &[128, 255, 0])).unwrap();
        assert_eq!((w.rate, w.kanaele), (8000, 1));
        assert_eq!(w.werte, [0, 127 << 8, -128 << 8]);
        let w = lesen(&schreiben(16000, 2, 1, 16, &[1, 0, 0xFF, 0xFF, 5])).unwrap();
        assert_eq!(w.werte, [1, -1]);
        assert_eq!(lesen(&schreiben(1, 1, 1, 24, &[9, 0x34, 0x12])).unwrap().werte, [0x1234]);
        assert_eq!(lesen(&schreiben(1, 1, 1, 32, &[9, 9, 0x34, 0x12])).unwrap().werte, [0x1234]);
        let f: Vec<u8> = [0.5f32, -2.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(lesen(&schreiben(1, 1, 3, 32, &f)).unwrap().werte, [16384, -32767]);
    }

    #[test]
    fn fehler() {
        assert_eq!(lesen(b"Hallo, das ist Text.").err().unwrap(), "keine WAV-Datei");
        let mut b = schreiben(8000, 1, 1, 16, &[0, 0]);
        b[20] = 2;
        assert!(lesen(&b).err().unwrap().contains("Art 2"));
        let b = schreiben(8000, 1, 1, 16, &[]);
        assert!(lesen(&b[..36]).err().unwrap().contains("ohne Daten"));
        // ein fremder Abschnitt ungerader Laenge davor
        let mut b = schreiben(8000, 1, 1, 16, &[7, 0]);
        let fremd = b"LIST\x03\x00\x00\x00abc\x00";
        b.splice(36..36, fremd.iter().copied());
        assert_eq!(lesen(&b).unwrap().werte, [7]);
    }
}
