//! WAV als Bytes: der EINE Schreiber (PCM, 8 oder 16 Bit) und der Leser, der
//! die Kanaele mittelt. Bis 2026.53 standen zwei
//! Kopien da -- `Audio::save_wav` und `mikrofon::wav_bytes` (Bericht A19).

/// `werte`: Abtastwerte -1..1, bei Stereo abwechselnd links/rechts.
pub fn bytes(kanaele: u16, rate: u32, bits: u16, werte: &[f32]) -> Vec<u8> {
    let bytes_pro_wert: u16 = if bits == 8 { 1 } else { 2 };
    let daten = werte.len() * bytes_pro_wert as usize;
    let block_align = kanaele * bytes_pro_wert;
    let mut b = Vec::with_capacity(44 + daten);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&((36 + daten) as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());          // fmt-Laenge
    b.extend_from_slice(&1u16.to_le_bytes());           // PCM
    b.extend_from_slice(&kanaele.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * block_align as u32).to_le_bytes());
    b.extend_from_slice(&block_align.to_le_bytes());
    b.extend_from_slice(&bits.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(daten as u32).to_le_bytes());
    for &w in werte {
        let v = w.clamp(-1.0, 1.0);
        if bits == 8 {
            b.push((v * 127.0 + 128.0).round().clamp(0.0, 255.0) as u8);
        } else {
            b.extend_from_slice(&((v * 32767.0).round() as i16).to_le_bytes());
        }
    }
    b
}

/// RIFF/WAVE -> (Mono-Abtastwerte -1..1, Abtastrate), fuer SPEAK und das
/// Mikrofon aus einer Datei; mehrere Kanaele werden gemittelt. Gelesen wird mit
/// dem EINEN Leser (`pruefsammlung::wav_lesen`: PCM 8/16/24/32 Bit, Float 32
/// Bit) -- bis 2026.54 hatte SPEAK einen eigenen, der WAVE_FORMAT_EXTENSIBLE
/// nicht kannte (Bericht 2, G6). Eine Datenlaenge, die ueber das Ende
/// hinausreicht (Stroeme schreiben sie nicht nach), gilt bis zum Ende. Die
/// Meldung nennt nur, was an den Bytes nicht stimmt -- wessen Bytes es sind,
/// sagt der Aufrufer.
pub fn mono(b: &[u8]) -> Result<(Vec<f64>, u32), String> {
    let w = crate::pruefsammlung::wav_lesen(b)?;
    let n = w.kanaele.iter().map(|k| k.len()).max().unwrap_or(0);
    let k = w.kanaele.len().max(1) as f64;
    let werte = (0..n).map(|i| (w.kanaele.iter().map(|c| c.get(i).copied().unwrap_or(0.0)).sum::<f64>() / k).clamp(-1.0, 1.0)).collect();
    Ok((werte, w.abtastrate))
}

#[cfg(test)]
mod tests {
    use super::mono;

    #[test]
    fn kopf_und_werte() {
        let b = super::bytes(1, 22050, 16, &[0.0, 1.0, -1.0, 2.0]);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(b.len(), 44 + 8);
        assert_eq!(u32::from_le_bytes([b[28], b[29], b[30], b[31]]), 44100);
        assert_eq!(i16::from_le_bytes([b[46], b[47]]), 32767);
        let acht = super::bytes(2, 8000, 8, &[0.0, -1.0]);
        assert_eq!(&acht[44..], &[128, 1]);
        assert_eq!(u16::from_le_bytes([acht[32], acht[33]]), 2);
    }

    fn wav(kanaele: u16, bits: u16, rate: u32, format: u16, daten: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&((36 + daten.len()) as u32).to_le_bytes());
        b.extend_from_slice(b"WAVE");
        b.extend_from_slice(b"fmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&format.to_le_bytes());
        b.extend_from_slice(&kanaele.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * kanaele as u32 * bits as u32 / 8).to_le_bytes());
        b.extend_from_slice(&(kanaele * bits / 8).to_le_bytes());
        b.extend_from_slice(&bits.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(daten.len() as u32).to_le_bytes());
        b.extend_from_slice(daten);
        b
    }

    #[test]
    fn sechzehn_bit_stereo_wird_gemittelt() {
        let mut d = Vec::new();
        for (l, r) in [(16384i16, -16384i16), (32767, 32767), (0, -32768)] {
            d.extend_from_slice(&l.to_le_bytes()); d.extend_from_slice(&r.to_le_bytes());
        }
        let (s, rate) = mono(&wav(2, 16, 16000, 1, &d)).unwrap();
        assert_eq!(rate, 16000);
        assert_eq!(s.len(), 3);
        assert!(s[0].abs() < 1e-9, "{}", s[0]);
        // Voller Ausschlag ist 32767, wie ihn `bytes` schreibt: -32768 laege
        // einen Schritt unter -1 und wird mitgemittelt, nicht gekappt.
        assert!((s[1] - 1.0).abs() < 1e-9, "{}", s[1]);
        assert!((s[2] + 32768.0 / 32767.0 / 2.0).abs() < 1e-9, "{}", s[2]);
    }

    #[test]
    fn acht_bit_ist_vorzeichenlos() {
        let (s, _) = mono(&wav(1, 8, 8000, 1, &[128, 255, 0])).unwrap();
        assert!(s[0].abs() < 1e-9);
        assert!(s[1] > 0.99 && s[2] <= -1.0 + 1e-9);
    }

    #[test]
    fn float_und_unbekannter_block() {
        let mut d = Vec::new();
        for v in [0.25f32, -0.5] { d.extend_from_slice(&v.to_le_bytes()); }
        let mut b = wav(1, 32, 22050, 3, &d);
        // Einen fremden Block VOR "fmt " einschieben -- espeak und say
        // schreiben LIST/FLLR-Bloecke, die ein Leser ueberspringen muss.
        let mut fremd = Vec::new();
        fremd.extend_from_slice(b"LIST");
        fremd.extend_from_slice(&3u32.to_le_bytes());
        fremd.extend_from_slice(&[b'a', b'b', b'c', 0]);
        b.splice(12..12, fremd);
        let (s, rate) = mono(&b).unwrap();
        assert_eq!(rate, 22050);
        assert_eq!(s, vec![0.25, -0.5]);
    }

    #[test]
    fn datenlaenge_ueber_das_ende_hinaus_gilt_bis_zum_ende() {
        // `espeak-ng --stdout` kennt die Laenge beim Schreiben des Kopfs nicht.
        let mut b = wav(1, 16, 16000, 1, &[0, 0, 0, 64, 0, 0x40]);
        let p = b.len() - 6 - 4;
        b[p..p + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        let (s, _) = mono(&b).unwrap();
        assert_eq!(s.len(), 3);
        assert!((s[2] - 16384.0 / 32767.0).abs() < 1e-9, "{}", s[2]);
    }

    #[test]
    fn kein_wav_ist_ein_fehler_im_klartext() {
        assert!(mono(b"hallo welt, das ist kein wav").unwrap_err().contains("kein RIFF/WAVE-Kopf"));
        assert!(mono(&wav(1, 12, 8000, 1, &[0, 0])).unwrap_err().contains("12 Bit"));
    }
}
