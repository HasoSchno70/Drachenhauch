//! Umrechnung zwischen RGB und HSV fuer den Farbwaehler (`GUI_COLORPICKER`).
//!
//! Freie Funktionen ohne Widget -- der Rundweg RGB -> HSV -> RGB laesst sich
//! so ueber alle Farben pruefen, ohne ein Fenster zu oeffnen.
//!
//! **Warum der Waehler HSV speichert und nicht RGB:** Bei Schwarz ist der
//! Farbton unbestimmt (jeder Ton ergibt Schwarz), bei Grau die Saettigung.
//! Wer nur die RGB-Farbe behaelt und den Ton bei jedem Zeichnen neu ausrechnet,
//! verliert ihn genau dann -- der Zeiger im Farbfeld springt beim Herunterziehen
//! auf Schwarz nach links, und beim Hochziehen kommt Rot statt der Farbe zurueck,
//! die man gewaehlt hatte.
#![cfg_attr(not(feature = "graphics"), allow(dead_code))]

/// Eine Farbe der Laufzeit in [r, g, b, a]: das oberste Byte ist die
/// Deckkraft, **0 heisst deckend** -- so bleiben `&Hrrggbb` und RGB(r, g, b)
/// voll deckend, `RGBA(..., a)` und `&Haarrggbb` mit a > 0 durchscheinend.
/// EINE Stelle fuer die Regel (bis 2026.53 stand sie viermal im Code:
/// `col`, `lw_farbe`, chart `alpha_of`, ALPHA).
pub fn rgba(c: i64) -> [u8; 4] {
    let v = c as u32;
    let a = ((v >> 24) & 0xFF) as u8;
    [((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8, if a == 0 { 255 } else { a }]
}

/// Gegenstueck zu `rgba`: [r, g, b, a] als Farbe der Laufzeit. Deckend wird
/// 0 im obersten Byte; ganz durchsichtig (a = 0) laesst sich so nicht
/// schreiben und wird 1.
pub fn aus_rgba(r: u8, g: u8, b: u8, a: u8) -> i64 {
    let a = if a == 255 { 0 } else { a.max(1) };
    ((a as i64) << 24) | ((r as i64) << 16) | ((g as i64) << 8) | b as i64
}

/// Zwei Farben mischen, `t` 0..1 (geklemmt), samt Deckkraft (`rgba`: 0 im
/// obersten Byte = deckend). An den Enden unveraendert. EINE Rechnung fuer
/// COLOR_LERP, die gui-Uebergaenge und das Diagramm -- bis 2026.54 warf
/// COLOR_LERP die Deckkraft weg, das Diagramm behielt die der ersten Farbe
/// und nur die gui mischte sie mit (Bericht 2, B6).
pub fn mischen(a: i64, b: i64, t: f64) -> i64 {
    if t.is_nan() || t <= 0.0 { return a; }
    if t >= 1.0 { return b; }
    let (ca, cb) = (rgba(a), rgba(b));
    let k = |i: usize| (ca[i] as f64 + (cb[i] as f64 - ca[i] as f64) * t).round().clamp(0.0, 255.0) as u8;
    aus_rgba(k(0), k(1), k(2), k(3))
}

/// Eine Farbe aus Hex-Text: `#RGB` (jede Ziffer doppelt, wie im Web),
/// `#RRGGBB` oder `#AARRGGBB`; das `#` (oder `0x`, `&H`) darf fehlen. EIN
/// Leser fuer COLOR_FROM_HEX, die Stildatei, `@ablauf` und die `.dhform`
/// (bis 2026.53 vier: die `.dhform` las `#FFF` als 0x000FFF, `@ablauf`
/// kannte nur sechs Stellen). None, wenn es keine ist.
pub fn hex_lesen(text: &str) -> Option<i64> {
    let t = text.trim();
    let t = t.strip_prefix('#').or_else(|| t.strip_prefix("0x")).or_else(|| t.strip_prefix("0X"))
        .or_else(|| t.strip_prefix("&H")).or_else(|| t.strip_prefix("&h")).unwrap_or(t);
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
    let voll: String = match t.len() {
        3 => t.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => t.to_string(),
        _ => return None,
    };
    i64::from_str_radix(&voll, 16).ok()
}

/// `h` in Grad 0..360, `s` und `v` in 0..1 -> 0xRRGGBB.
pub fn hsv_zu_rgb(h: f32, s: f32, v: f32) -> i64 {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let f = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as i64;
    (f(r) << 16) | (f(g) << 8) | f(b)
}

/// 0xRRGGBB -> (h in Grad, s, v).
///
/// Bei Grau ist der Farbton unbestimmt; hier kommt dann 0 heraus. Der Waehler
/// darf sich darauf NICHT verlassen -- er fuehrt seinen Ton selbst mit (siehe
/// Modul-Kommentar).
pub fn rgb_zu_hsv(c: i64) -> (f32, f32, f32) {
    let r = ((c >> 16) & 0xFF) as f32 / 255.0;
    let g = ((c >> 8) & 0xFF) as f32 / 255.0;
    let b = (c & 0xFF) as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= f32::EPSILON { 0.0 }
            else if max == r { 60.0 * (((g - b) / d) % 6.0) }
            else if max == g { 60.0 * ((b - r) / d + 2.0) }
            else { 60.0 * ((r - g) / d + 4.0) };
    let s = if max <= f32::EPSILON { 0.0 } else { d / max };
    (h.rem_euclid(360.0), s, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mischen_nimmt_die_deckkraft_mit() {
        assert_eq!(mischen(0x000000, 0xFFFFFF, 0.5), 0x808080);
        // deckend bleibt deckend (0 im obersten Byte)
        assert_eq!(mischen(0xFF0000, 0x0000FF, 0.25), 0xBF0040);
        // halb durchsichtig zu deckend: die Deckkraft wandert mit
        assert_eq!(mischen(0x80FF0000u32 as i64, 0xFF0000, 0.5), 0xC0FF0000u32 as i64);
        // an den Enden unveraendert, auch ausserhalb
        assert_eq!(mischen(0x20FF0000u32 as i64, 0xFF, 0.0), 0x20FF0000u32 as i64);
        assert_eq!(mischen(0x20FF0000u32 as i64, 0xFF, 7.0), 0xFF);
    }

    fn nah(a: f32, b: f32) -> bool { (a - b).abs() < 0.01 }

    #[test]
    fn eine_regel_fuer_die_deckkraft() {
        assert_eq!(rgba(0xFF0000), [255, 0, 0, 255]);
        assert_eq!(rgba(0x80_00FF00), [0, 255, 0, 0x80]);
        assert_eq!(aus_rgba(1, 2, 3, 255), 0x010203);
        assert_eq!(aus_rgba(1, 2, 3, 0), 0x01_010203);
        assert_eq!(rgba(aus_rgba(9, 8, 7, 0x40)), [9, 8, 7, 0x40]);
    }

    #[test]
    fn hex_in_allen_formen() {
        assert_eq!(hex_lesen("#FFF"), Some(0xFFFFFF));
        assert_eq!(hex_lesen("F80"), Some(0xFF8800));
        assert_eq!(hex_lesen("#102030"), Some(0x102030));
        assert_eq!(hex_lesen("&H80FF0000"), Some(0x80FF0000));
        assert_eq!(hex_lesen("#12345"), None);
        assert_eq!(hex_lesen("#xyz"), None);
    }

    #[test]
    fn die_reinen_farben() {
        assert_eq!(hsv_zu_rgb(0.0, 1.0, 1.0), 0xFF0000);
        assert_eq!(hsv_zu_rgb(120.0, 1.0, 1.0), 0x00FF00);
        assert_eq!(hsv_zu_rgb(240.0, 1.0, 1.0), 0x0000FF);
        assert_eq!(hsv_zu_rgb(60.0, 1.0, 1.0), 0xFFFF00);
        assert_eq!(hsv_zu_rgb(180.0, 1.0, 1.0), 0x00FFFF);
        assert_eq!(hsv_zu_rgb(300.0, 1.0, 1.0), 0xFF00FF);
    }

    #[test]
    fn schwarz_und_weiss() {
        assert_eq!(hsv_zu_rgb(0.0, 0.0, 0.0), 0x000000);
        assert_eq!(hsv_zu_rgb(0.0, 0.0, 1.0), 0xFFFFFF);
        assert_eq!(hsv_zu_rgb(200.0, 0.0, 1.0), 0xFFFFFF, "ohne Saettigung ist der Ton egal");
    }

    #[test]
    fn der_rundweg_haelt_ueber_viele_farben() {
        // Nicht drei Stichproben, sondern ein Gitter -- Umrechnungsfehler
        // sitzen gern in einem einzelnen der sechs Sektoren.
        let mut geprueft = 0;
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    let c = (r << 16) | (g << 8) | b;
                    let (h, s, v) = rgb_zu_hsv(c as i64);
                    assert_eq!(hsv_zu_rgb(h, s, v), c as i64,
                               "Rundweg verliert #{:06X}", c);
                    geprueft += 1;
                }
            }
        }
        assert!(geprueft > 4000, "nur {} Farben geprueft", geprueft);
    }

    #[test]
    fn hsv_werte_stimmen() {
        let (h, s, v) = rgb_zu_hsv(0xFF0000);
        assert!(nah(h, 0.0) && nah(s, 1.0) && nah(v, 1.0));
        let (h, s, v) = rgb_zu_hsv(0x808080);
        assert!(nah(s, 0.0), "Grau hat keine Saettigung");
        assert!(nah(v, 0.502), "v={}", v);
        assert!(nah(h, 0.0), "Grau: Ton unbestimmt -> 0");
    }

    #[test]
    fn farbton_laeuft_rundum() {
        // 360 Grad sind wieder 0 -- ohne rem_euclid faellt der Waehler beim
        // Ziehen ueber den Rand auf Schwarz.
        assert_eq!(hsv_zu_rgb(360.0, 1.0, 1.0), hsv_zu_rgb(0.0, 1.0, 1.0));
        assert_eq!(hsv_zu_rgb(-60.0, 1.0, 1.0), hsv_zu_rgb(300.0, 1.0, 1.0));
    }

    #[test]
    fn werte_ausserhalb_werden_geklemmt_statt_zu_kippen() {
        assert_eq!(hsv_zu_rgb(0.0, 5.0, 5.0), 0xFF0000);
        assert_eq!(hsv_zu_rgb(0.0, -1.0, -1.0), 0x000000);
    }
}
