//! Das Aussehen des Betriebssystems: dunkler Modus und Akzentfarbe.
//!
//! `GUI_SYSTEM_DARK()`, `GUI_SYSTEM_ACCENT()` und `GUI_THEME_PRESET("system")`
//! fragen hier. Windows liest die Registry (`AppsUseLightTheme`,
//! `DWM\AccentColor`), macOS `defaults read -g`, Linux `gsettings`
//! (GNOME; `color-scheme`, `accent-color`, sonst ein `-dark` im GTK-Thema).
//! Was sich nicht feststellen laesst, ist `None` -- das Programm entscheidet
//! dann selbst.
//!
//! Fuer Pruefungen und zum Ausprobieren legen zwei Umgebungsvariablen die
//! Antwort fest: `DHRT_SYSTEM_DARK=1|0` und `DHRT_SYSTEM_ACCENT=#RRGGBB`
//! (leer oder `-` = unbekannt). Unter macOS und Linux startet eine Abfrage
//! ein Programm; die Antwort gilt darum zwei Sekunden, damit ein Programm,
//! das je Bild fragt, nicht je Bild einen Prozess startet.

#![cfg_attr(not(feature = "graphics"), allow(dead_code))]

use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aussehen {
    pub dunkel: Option<bool>,
    /// 0xRRGGBB
    pub akzent: Option<i64>,
}

static MERK: Mutex<Option<(Instant, Aussehen)>> = Mutex::new(None);
const GILT: Duration = Duration::from_secs(2);

/// Das Aussehen jetzt (hoechstens zwei Sekunden alt).
pub fn jetzt() -> Aussehen {
    let mut a = {
        let mut m = MERK.lock().unwrap_or_else(|e| e.into_inner());
        match *m {
            Some((t, a)) if t.elapsed() < GILT => a,
            _ => {
                let a = vom_system();
                *m = Some((Instant::now(), a));
                a
            }
        }
    };
    // Die Umgebung gewinnt -- und wird nicht gemerkt, damit ein Test sie
    // zwischen zwei Faellen umstellen kann.
    if let Ok(v) = crate::umgebung::var("DHRT_SYSTEM_DARK") { a.dunkel = dunkel_aus_text(&v); }
    if let Ok(v) = crate::umgebung::var("DHRT_SYSTEM_ACCENT") { a.akzent = farbe_aus_text(&v); }
    a
}

static RUHIG_MERK: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
const RUHIG_GILT: Duration = Duration::from_secs(5);

/// Will das System weniger Bewegung ("Animationen reduzieren")? Die
/// Antwort gilt fuenf Sekunden; `DHRT_SYSTEM_REDUCED_MOTION=1|0` legt sie
/// fest. Unbekannt = nein.
pub fn weniger_bewegung() -> bool {
    if let Ok(v) = crate::umgebung::var("DHRT_SYSTEM_REDUCED_MOTION") {
        if let Some(b) = dunkel_aus_text(&v) { return b; }
    }
    let mut m = RUHIG_MERK.lock().unwrap_or_else(|e| e.into_inner());
    match *m {
        Some((t, b)) if t.elapsed() < RUHIG_GILT => b,
        _ => {
            let b = ruhig_vom_system().unwrap_or(false);
            *m = Some((Instant::now(), b));
            b
        }
    }
}

static KONTRAST_MERK: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

/// Will das System hohen Kontrast? Die Antwort gilt fuenf Sekunden;
/// `DHRT_SYSTEM_HIGH_CONTRAST=1|0` legt sie fest. Unbekannt = nein.
pub fn hoher_kontrast() -> bool {
    if let Ok(v) = crate::umgebung::var("DHRT_SYSTEM_HIGH_CONTRAST") {
        if let Some(b) = dunkel_aus_text(&v) { return b; }
    }
    let mut m = KONTRAST_MERK.lock().unwrap_or_else(|e| e.into_inner());
    match *m {
        Some((t, b)) if t.elapsed() < RUHIG_GILT => b,
        _ => {
            let b = kontrast_vom_system().unwrap_or(false);
            *m = Some((Instant::now(), b));
            b
        }
    }
}

#[cfg(windows)]
fn kontrast_vom_system() -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    // HIGHCONTRASTW selbst -- dafuer eigens ein Feature der windows-Crate
    // (Win32_UI_Accessibility) waere zu viel.
    #[repr(C)]
    struct Hoch { groesse: u32, flaggen: u32, schema: *mut u16 }
    const AN: u32 = 0x0000_0001; // HCF_HIGHCONTRASTON
    let mut hc = Hoch { groesse: std::mem::size_of::<Hoch>() as u32, flaggen: 0, schema: std::ptr::null_mut() };
    let r = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.groesse, Some(&mut hc as *mut Hoch as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    if r.is_ok() { Some(hc.flaggen & AN != 0) } else { None }
}
#[cfg(target_os = "macos")]
fn kontrast_vom_system() -> Option<bool> {
    Some(befehl("defaults", &["read", "com.apple.universalaccess", "increaseContrast"]).map(|s| s.trim() == "1").unwrap_or(false))
}
#[cfg(target_os = "linux")]
fn kontrast_vom_system() -> Option<bool> {
    befehl("gsettings", &["get", "org.gnome.desktop.a11y.interface", "high-contrast"])
        .and_then(|s| match s.trim() { "true" => Some(true), "false" => Some(false), _ => None })
}
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn kontrast_vom_system() -> Option<bool> { None }

/// GNOME `enable-animations`: `false` heisst weniger Bewegung.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn gnome_ruhig(antwort: &str) -> Option<bool> {
    match antwort.trim() { "false" => Some(true), "true" => Some(false), _ => None }
}

#[cfg(windows)]
fn ruhig_vom_system() -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut an: i32 = 1;
    let r = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut an as *mut i32 as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    if r.is_ok() { Some(an == 0) } else { None }
}
#[cfg(target_os = "macos")]
fn ruhig_vom_system() -> Option<bool> {
    // Ohne den Schluessel (Fehler) ist die Bewegung an.
    Some(befehl("defaults", &["read", "com.apple.universalaccess", "reduceMotion"]).map(|s| s.trim() == "1").unwrap_or(false))
}
#[cfg(target_os = "linux")]
fn ruhig_vom_system() -> Option<bool> {
    befehl("gsettings", &["get", "org.gnome.desktop.interface", "enable-animations"]).and_then(|s| gnome_ruhig(&s))
}
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn ruhig_vom_system() -> Option<bool> { None }

fn dunkel_aus_text(v: &str) -> Option<bool> {
    match v.trim().to_lowercase().as_str() {
        "1" | "ja" | "true" | "dunkel" | "dark" => Some(true),
        "0" | "nein" | "false" | "hell" | "light" => Some(false),
        _ => None,
    }
}

/// Eine Farbe wie ueberall (`farbraum::hex_lesen`: `#RGB`, `#RRGGBB`,
/// `0x...`, `&H...`); bis 2026.54 nahm DHRT_SYSTEM_ACCENT nur sechs
/// Stellen und uebersah `#F80` still (Bericht 2, G6).
fn farbe_aus_text(v: &str) -> Option<i64> {
    crate::farbraum::hex_lesen(v).map(|c| c & 0xFF_FFFF)
}

/// Windows speichert die Akzentfarbe als 0xAABBGGRR.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn abgr_zu_rgb(v: u32) -> i64 {
    let (r, g, b) = (v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF);
    ((r << 16) | (g << 8) | b) as i64
}

/// macOS `AppleAccentColor`: eine Nummer statt einer Farbe; fehlt der
/// Schluessel, ist es Blau. Die Werte sind die Systemfarben von macOS.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn mac_akzent(nummer: Option<i32>) -> i64 {
    match nummer {
        Some(-1) => 0x8C8C8C, // Graphit
        Some(0) => 0xFF5257,  // Rot
        Some(1) => 0xF7821B,  // Orange
        Some(2) => 0xFFC600,  // Gelb
        Some(3) => 0x62BA46,  // Gruen
        Some(5) => 0xA550A7,  // Lila
        Some(6) => 0xF74F9E,  // Rosa
        _ => 0x007AFF,        // Blau (Vorgabe)
    }
}

/// GNOME `accent-color` (seit GNOME 47) -- die Farben von libadwaita.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn gnome_akzent(name: &str) -> Option<i64> {
    Some(match name.trim().trim_matches('\'') {
        "blue" => 0x3584E4,
        "teal" => 0x2190A4,
        "green" => 0x3A944A,
        "yellow" => 0xC88800,
        "orange" => 0xED5B00,
        "red" => 0xE62D42,
        "pink" => 0xD56199,
        "purple" => 0x9141AC,
        "slate" => 0x6F8396,
        _ => return None,
    })
}

/// GNOME `color-scheme`: `'prefer-dark'` ist dunkel, `'default'` und
/// `'prefer-light'` hell.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn gnome_dunkel(antwort: &str) -> Option<bool> {
    match antwort.trim().trim_matches('\'') {
        "prefer-dark" => Some(true),
        "default" | "prefer-light" => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
fn vom_system() -> Aussehen {
    fn dword(schluessel: &str, wert: &str) -> Option<u32> {
        use windows::core::HSTRING;
        use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
        let mut daten: u32 = 0;
        let mut groesse: u32 = 4;
        let r = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(schluessel), &HSTRING::from(wert),
                RRF_RT_REG_DWORD, None, Some(&mut daten as *mut u32 as *mut _), Some(&mut groesse))
        };
        if r.is_ok() { Some(daten) } else { None }
    }
    let hell = dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme");
    let akzent = dword(r"Software\Microsoft\Windows\DWM", "AccentColor").map(abgr_zu_rgb);
    Aussehen { dunkel: hell.map(|h| h == 0), akzent }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn befehl(prog: &str, args: &[&str]) -> Option<String> {
    let aus = std::process::Command::new(prog).args(args)
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    if !aus.status.success() { return None; }
    Some(String::from_utf8_lossy(&aus.stdout).trim().to_string())
}

#[cfg(target_os = "macos")]
fn vom_system() -> Aussehen {
    // Ohne den Schluessel (Fehler) ist macOS hell.
    let dunkel = Some(befehl("defaults", &["read", "-g", "AppleInterfaceStyle"])
        .map(|s| s.eq_ignore_ascii_case("dark")).unwrap_or(false));
    let nummer = befehl("defaults", &["read", "-g", "AppleAccentColor"]).and_then(|s| s.parse().ok());
    Aussehen { dunkel, akzent: Some(mac_akzent(nummer)) }
}

#[cfg(target_os = "linux")]
fn vom_system() -> Aussehen {
    let schema = "org.gnome.desktop.interface";
    let mut dunkel = befehl("gsettings", &["get", schema, "color-scheme"]).and_then(|s| gnome_dunkel(&s));
    if dunkel.is_none() {
        dunkel = befehl("gsettings", &["get", schema, "gtk-theme"]).map(|s| s.to_lowercase().contains("dark"));
    }
    let akzent = befehl("gsettings", &["get", schema, "accent-color"]).and_then(|s| gnome_akzent(&s));
    Aussehen { dunkel, akzent }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn vom_system() -> Aussehen { Aussehen { dunkel: None, akzent: None } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_farbe_ist_abgr() {
        // Windows-Blau 0xFFD77800 (A=FF, B=D7, G=78, R=00) -> #0078D7
        assert_eq!(abgr_zu_rgb(0xFFD7_7800), 0x0078D7);
        assert_eq!(abgr_zu_rgb(0x0000_00FF), 0xFF0000);
    }

    #[test]
    fn mac_ohne_schluessel_ist_blau() {
        assert_eq!(mac_akzent(None), 0x007AFF);
        assert_eq!(mac_akzent(Some(4)), 0x007AFF);
        assert_eq!(mac_akzent(Some(0)), 0xFF5257);
        assert_eq!(mac_akzent(Some(-1)), 0x8C8C8C);
    }

    #[test]
    fn gnome_antworten() {
        assert_eq!(gnome_dunkel("'prefer-dark'"), Some(true));
        assert_eq!(gnome_dunkel("'default'"), Some(false));
        assert_eq!(gnome_dunkel("Kein solches Schema"), None);
        assert_eq!(gnome_akzent("'teal'"), Some(0x2190A4));
        assert_eq!(gnome_akzent("'magenta'"), None);
        assert_eq!(gnome_ruhig("false"), Some(true));
        assert_eq!(gnome_ruhig("true"), Some(false));
        assert_eq!(gnome_ruhig("No such key"), None);
    }

    #[test]
    fn umgebung_texte() {
        assert_eq!(dunkel_aus_text("1"), Some(true));
        assert_eq!(dunkel_aus_text("hell"), Some(false));
        assert_eq!(dunkel_aus_text("-"), None);
        assert_eq!(farbe_aus_text("#FF8800"), Some(0xFF8800));
        assert_eq!(farbe_aus_text("ff8800"), Some(0xFF8800));
        assert_eq!(farbe_aus_text("-"), None);
        // Der Leser der Laufzeit nimmt auch die Kurzform (Bericht 2, G6).
        assert_eq!(farbe_aus_text("#F80"), Some(0xFF8800));
    }
}
