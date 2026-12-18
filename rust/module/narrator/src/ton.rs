//! Was mit einem gesprochenen Stueck geschieht, bevor es hinausgeht: ist es
//! ueberhaupt gelungen, und klingt es wie das vorige (ohne Stille am Rand,
//! gleich laut)? Uebersetzt wird die Datei im Sprechprogramm (engine/).

/// So laut spricht ein Stueck im Mittel (RMS der Sprache).
const LAUT: f32 = 0.1;

/// Sekunden, nach denen ein Text dieser Laenge laengst gesprochen ist.
/// Ziffern sind ausgesprochen viel laenger, als sie dastehen.
pub fn hoechstens(text: &str) -> f32 {
    let n: usize = text.chars().map(|c| if c.is_numeric() { 6 } else { 1 }).sum();
    n as f32 / 8.0 + 3.0
}

/// Schneller spricht niemand: da fehlt etwas.
pub fn mindestens(text: &str) -> f32 { text.chars().count() as f32 / 26.0 }

/// Hat sich das Modell nicht verhaspelt?
pub fn gelungen(text: &str, sekunden: f32) -> bool {
    mindestens(text) <= sekunden && sekunden < hoechstens(text) - 0.5
}

/// Wie weit ein misslungenes Stueck daneben liegt -- das naechste gewinnt.
pub fn daneben(text: &str, sekunden: f32) -> f32 {
    (sekunden - text.chars().count() as f32 / 14.0).abs()
}

/// Ohne die Stille vorn und hinten (Pausen setzt das Programm), gleich laut,
/// weich ein- und ausgeblendet.
pub fn beschnitten(ton: &[f32], rate: u32) -> Vec<f32> {
    let laut = |v: &f32| v.abs() > 0.006;
    let (Some(ab), Some(bis)) = (ton.iter().position(laut), ton.iter().rposition(laut)) else { return Vec::new() };
    let rand = (rate as f32 * 0.04) as usize;
    let mut aus = ton[ab.saturating_sub(rand)..(bis + rand).min(ton.len())].to_vec();
    // Ein Stueck geraet leiser als das naechste: groesstenteils angleichen,
    // ein leise gesprochener Satz bleibt etwas leiser.
    let (n, summe) = aus.iter().filter(|v| v.abs() > 0.01).fold((0usize, 0f64), |(n, s), v| (n + 1, s + (*v as f64).powi(2)));
    if n > 0 {
        let spitze = aus.iter().fold(0f32, |m, v| m.max(v.abs()));
        let mass = (LAUT / (summe / n as f64).sqrt() as f32).powf(0.8).min(0.95 / spitze);
        for v in &mut aus { *v *= mass; }
    }
    let blende = (aus.len() / 2).min((rate as f32 * 0.01) as usize);
    let ende = aus.len();
    for i in 0..blende {
        let m = i as f32 / blende as f32;
        aus[i] *= m;
        aus[ende - 1 - i] *= m;
    }
    aus
}

/// 16 Bit, little endian.
pub fn als_16_bit(ton: &[f32]) -> Vec<u8> {
    ton.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summen(sekunden: f32, staerke: f32) -> Vec<f32> {
        (0..(24000.0 * sekunden) as usize).map(|i| (i as f32 * 0.1).sin() * staerke).collect()
    }

    #[test]
    fn schneidet_und_gleicht_an() {
        let mut t = vec![0.0; 24000];
        t.extend(summen(1.0, 0.05));
        t.extend(vec![0.001; 12000]);
        let a = beschnitten(&t, 24000);
        // eine Sekunde und 40 ms Rand auf jeder Seite
        assert!((a.len() as i32 - 25920).abs() < 60, "{}", a.len());
        assert_eq!((a[0], *a.last().unwrap()), (0.0, 0.0));
        let rms = |t: &[f32]| (t.iter().map(|v| v * v).sum::<f32>() / t.len() as f32).sqrt();
        let (leise, laut) = (rms(&beschnitten(&summen(1.0, 0.05), 24000)), rms(&beschnitten(&summen(1.0, 0.2), 24000)));
        // viermal so laut bleibt nur noch wenig lauter
        assert!(laut / leise > 1.1 && laut / leise < 1.5, "{leise} {laut}");
        assert!((0.07..0.13).contains(&leise), "{leise}");
        // nie uebersteuert, auch wenn ein Knacks drin ist
        let mut k = summen(1.0, 0.02);
        k[9000] = 0.9;
        assert!(beschnitten(&k, 24000).iter().all(|v| v.abs() <= 0.951));
        assert!(beschnitten(&[0.0; 5000], 24000).is_empty());
        assert!(beschnitten(&[], 24000).is_empty());
    }

    #[test]
    fn erkennt_verhaspeltes() {
        let satz = "Hanne drehte den Umschlag um und las den Namen.";
        assert!(gelungen(satz, 3.0));
        assert!(!gelungen(satz, 1.0));
        assert!(!gelungen(satz, 9.0));
        // Jahreszahlen brauchen laenger, als sie dastehen
        assert!(gelungen("1987, 1993, 2004, 2011.", 12.0));
        assert!(daneben(satz, 4.0) < daneben(satz, 9.0));
        assert_eq!(als_16_bit(&[1.0, -2.0, 0.0]), [0xFF, 0x7F, 0x01, 0x80, 0, 0]);
    }
}
