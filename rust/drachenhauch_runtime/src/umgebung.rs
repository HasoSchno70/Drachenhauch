//! Umgebungsvariablen der Laufzeit: EINE Leitlinie (Bericht B8).
//!
//! Bis 2026.53 gab es drei Vorsilben (`DHRT_`, `DH_`) und zwei Sprachen
//! (`DHRT_FONT` neben `DHRT_SCHRIFT_ORDNER`, `DHRT_SCALE` neben
//! `DHRT_NATIV_MASSSTAB`, `KEIN_` neben `OHNE_`). Jetzt: Vorsilbe `DHRT_`,
//! englisch. Die alten Namen liest die Laufzeit weiter -- Skripte, CI und
//! Pruefsammlungen, die sie setzen, laufen unveraendert.
//!
//! Wer eine Variable liest, nimmt `var`/`var_os` von hier mit dem NEUEN
//! Namen; die Tafel sagt, welcher alte dazugehoert.

use std::ffi::OsString;

/// `(neu, alte Namen)` -- ein neuer Name kann mehrere alte haben
/// (`DHRT_NO_AUDIO`: `DHRT_OHNE_AUDIO` und `DH_OHNE_AUDIO` aus der
/// Python-Zeit; bis 2026.54 fuehrte audio_backend.rs dafuer eine eigene
/// Liste, Bericht 2, G3).
pub const UMBENANNT: &[(&str, &[&str])] = &[
    ("DHRT_PATH", &["DH_PATH"]),
    ("DHRT_LOG", &["DH_LOG"]),
    ("DHRT_FONT_DIR", &["DHRT_SCHRIFT_ORDNER"]),
    ("DHRT_NATIVE_SCALE", &["DHRT_NATIV_MASSSTAB"]),
    ("DHRT_FRAME_END", &["DHRT_BILD_ENDE"]),
    ("DHRT_NO_WINDOW", &["DHRT_KEIN_FENSTER"]),
    ("DHRT_NO_GRAPHICS", &["DHRT_OHNE_GRAFIK"]),
    ("DHRT_NO_INPUT", &["DHRT_OHNE_EINGABE"]),
    ("DHRT_NO_POPUP_WINDOWS", &["DHRT_OHNE_POPUP_FENSTER"]),
    ("DHRT_NO_NATIVE_WINDOWS", &["DHRT_OHNE_NATIVE_FENSTER"]),
    ("DHRT_NO_FUSION", &["DHRT_OHNE_VERSCHMELZEN"]),
    ("DHRT_SYSTEM_DARK", &["DHRT_SYSTEM_DUNKEL"]),
    ("DHRT_SYSTEM_ACCENT", &["DHRT_SYSTEM_AKZENT"]),
    ("DHRT_SYSTEM_HIGH_CONTRAST", &["DHRT_SYSTEM_HOHER_KONTRAST"]),
    ("DHRT_SYSTEM_REDUCED_MOTION", &["DHRT_SYSTEM_WENIGER_BEWEGUNG"]),
    ("DHRT_CLIPBOARD", &["DHRT_ZWISCHENABLAGE"]),
    ("DHRT_DICTIONARIES", &["DHRT_WOERTERBUECHER"]),
    ("DHRT_CHECK_TYPES", &["DHRT_TYPEN_PRUEFEN"]),
    ("DHRT_TYPES_LIST", &["DHRT_TYPEN_LISTE"]),
    ("DHRT_OPEN_LOG", &["DHRT_OEFFNEN_PROTOKOLL"]),
    ("DHRT_MICROPHONE", &["DHRT_MIKROFON"]),
    ("DHRT_DEVICES", &["DHRT_GERAETE"]),
    ("DHRT_INSPECTOR", &["DHRT_INSPEKTOR"]),
    ("DHRT_GUI_STATE", &["DHRT_GUI_ZUSTAND"]),
    ("DHRT_GUI_STATE_FILE", &["DHRT_GUI_ZUSTAND_DATEI"]),
    ("DHRT_PLAY_VERSION", &["DHRT_FASSUNG_SPIELEN"]),
    ("DHRT_RECORD", &["DHRT_AUFNEHMEN"]),
    ("DHRT_PLAYBACK", &["DHRT_ABSPIELEN"]),
    ("DHRT_OFFSCREEN", &["DHRT_ABSEITS"]),
    ("DHRT_DROP", &["DHRT_ABLEGEN"]),
    ("DHRT_JIT_STATS", &["DHRT_JIT_BILANZ"]),
    ("DHRT_NO_AUDIO", &["DHRT_OHNE_AUDIO", "DH_OHNE_AUDIO"]),
    ("DHRT_IDE_EXAMPLES", &["DH_IDE_BEISPIELE"]),
    ("DHRT_PARENT_PORT", &["DHRT_ELTERN_PORT"]),
];

fn alte(neu: &str) -> &'static [&'static str] {
    UMBENANNT.iter().find(|(n, _)| *n == neu).map(|(_, a)| *a).unwrap_or(&[])
}

/// Wie `std::env::var_os`, mit den alten Namen als Rueckfall.
pub fn var_os(neu: &str) -> Option<OsString> {
    std::env::var_os(neu).or_else(|| alte(neu).iter().find_map(std::env::var_os))
}

/// Wie `std::env::var`, mit den alten Namen als Rueckfall.
pub fn var(neu: &str) -> Result<String, std::env::VarError> {
    match std::env::var(neu) {
        Err(std::env::VarError::NotPresent) => {
            for a in alte(neu) {
                if let Ok(v) = std::env::var(a) { return Ok(v); }
            }
            Err(std::env::VarError::NotPresent)
        }
        r => r,
    }
}

/// Ein Schalter: an, wenn gesetzt und nicht leer, `0`, `false`, `no`,
/// `off`, `nein` oder `aus` (Gross/klein egal). EINE Regel fuer alle --
/// bis 2026.54 sechs: `DHRT_NO_WINDOW=0` schaltete an, `DHRT_JIT=off` liess
/// den Maschinencode an, `DHRT_INSPECTOR=ja` war aus (Bericht 2, G3).
pub fn schalter(neu: &str) -> bool {
    match var(neu) {
        Ok(v) => !ist_aus(&v),
        Err(_) => false,
    }
}

/// Heisst dieser Wert "aus"?
pub fn ist_aus(v: &str) -> bool {
    crate::argument::schalter_wort(v) == Some(false)
}

/// Eine Zahl aus der Umgebung (Leerraum egal), None ohne oder bei Unsinn.
pub fn zahl<T: std::str::FromStr>(neu: &str) -> Option<T> {
    var(neu).ok().and_then(|s| s.trim().parse().ok())
}

/// Der Ort, von dem aus `dhrt` gerufen wurde (`DHRT_START_DIR`, sonst das
/// Arbeitsverzeichnis) -- EIN Weg fuer STARTDIR$, ARGPATH$ und die Pfade
/// aus der Umgebung (bis 2026.54 zwei Auswertungen mit eigenen Regeln).
pub fn start_ordner() -> std::path::PathBuf {
    match std::env::var_os("DHRT_START_DIR") {
        Some(s) if !s.is_empty() => std::path::PathBuf::from(s),
        _ => std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")),
    }
}

/// Ein Pfad aus der Umgebung: ein relativer gilt vom Startort aus, wie
/// ein Pfad auf der Kommandozeile. Bis 2026.54 galten DHRT_RECORD und
/// DHRT_PLAYBACK vom Startort, DHRT_SCREENSHOT, DHRT_CONTACT,
/// DHRT_GUI_STATE_FILE und DHRT_OPEN_LOG vom Ordner der Quelle (G3).
pub fn pfad(neu: &str) -> Option<std::path::PathBuf> {
    let v = var(neu).ok()?;
    let v = v.trim();
    if v.is_empty() { return None; }
    let p = std::path::Path::new(v);
    Some(if p.is_absolute() { p.to_path_buf() } else { start_ordner().join(p) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leitlinie() {
        for (n, al) in UMBENANNT {
            assert!(n.starts_with("DHRT_"), "{}", n);
            assert!(n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'), "{}", n);
            for a in *al {
                assert_ne!(n, a);
                assert!(alte(a).is_empty(), "{} ist selbst ein neuer Name", a);
            }
        }
    }

    #[test]
    fn schalter_eine_regel() {
        for v in ["", "0", "false", "No", "OFF", "nein", " aus "] { assert!(ist_aus(v), "{:?}", v); }
        for v in ["1", "ja", "true", "on", "yes", "2"] { assert!(!ist_aus(v), "{:?}", v); }
    }

    /// Wer eine DHRT_-Variable liest, geht ueber diese Datei -- sonst gilt
    /// die alte Schreibweise dort nicht, und der Schalter hat eine eigene
    /// Regel (Bericht 2, G3: rund 30 Stellen lasen direkt).
    #[test]
    fn niemand_liest_dhrt_direkt() {
        let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut funde = Vec::new();
        for e in std::fs::read_dir(&ordner).unwrap() {
            let p = e.unwrap().path();
            if p.extension().and_then(|x| x.to_str()) != Some("rs") { continue; }
            if p.file_name().and_then(|x| x.to_str()) == Some("umgebung.rs") { continue; }
            let t = std::fs::read_to_string(&p).unwrap();
            for (i, z) in t.lines().enumerate() {
                for muster in ["env::var(\"DHRT_", "env::var_os(\"DHRT_", "env::var(\"DH_", "env::var_os(\"DH_"] {
                    if z.contains(muster) { funde.push(format!("{}:{}", p.display(), i + 1)); }
                }
            }
        }
        assert!(funde.is_empty(), "DHRT_ direkt gelesen (umgebung::var nehmen): {:?}", funde);
    }
}
