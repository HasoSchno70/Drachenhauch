//! Programme mit Fenster ohne leeres Konsolenfenster daneben (Windows).
//!
//! `dhrt.exe` ist ein Konsolenprogramm: aus einem Terminal gestartet schreibt
//! es dorthin, wie es ein Werkzeug soll. Aus dem Startmenue oder per
//! Doppelklick gestartet oeffnet Windows aber fuer jedes Konsolenprogramm
//! ein eigenes Terminalfenster -- neben der IDE, neben jedem exportierten
//! Spiel stand so ein leeres schwarzes Fenster (gefunden 2026-12-07 an
//! Plattenputz).
//!
//! Darum zwei Wege, beide ueber das Subsystem im Kopf der Exe (zwei Bytes,
//! wie `editbin /SUBSYSTEM:WINDOWS`):
//! - `dhrt --export` setzt bei einem Programm mit Fenster (SCREEN, gui, ui,
//!   g3d, Tray) das Subsystem "Fenster"; ein Programm, das nur PRINTet,
//!   bleibt ein Konsolenprogramm. `--fenster` / `--konsole` entscheiden
//!   selbst.
//! - `dhrtw.exe` (wie `pythonw.exe`) ist dieselbe Laufzeit als
//!   Fensterprogramm; IDE, Studio und die Werkzeuge im Startmenue starten
//!   ueber sie. `rust/build_runtime.py` legt sie neben `dhrt.exe`.
//!
//! Ohne Konsole gingen Fehlermeldungen ins Leere. `fangen` leitet darum
//! stderr in einen Puffer, wenn es keinen gibt, und zeigt ihn am Ende in
//! einem Meldungsfenster, wenn das Programm mit einem Fehler endet.

/// Offset des Subsystems im optionalen Kopf (PE32 und PE32+ gleich).
const SUBSYSTEM_OFFSET: usize = 68;
pub(crate) const SUBSYSTEM_FENSTER: u16 = 2;
pub(crate) const SUBSYSTEM_KONSOLE: u16 = 3;

/// Die Stelle des Subsystems in einer PE-Datei; `None`, wenn es keine ist
/// (macOS, Linux: dort gibt es keine Konsolenfenster).
fn subsystem_stelle(b: &[u8]) -> Option<usize> {
    if b.len() < 0x40 || &b[..2] != b"MZ" { return None; }
    let pe = u32::from_le_bytes(b[0x3c..0x40].try_into().ok()?) as usize;
    if b.get(pe..pe + 4)? != b"PE\0\0" { return None; }
    // Signatur (4) + Dateikopf (20) = Beginn des optionalen Kopfs
    let opt = pe + 24;
    let magic = u16::from_le_bytes(b.get(opt..opt + 2)?.try_into().ok()?);
    if magic != 0x10b && magic != 0x20b { return None; }
    let s = opt + SUBSYSTEM_OFFSET;
    b.get(s..s + 2)?;
    Some(s)
}

/// Das Subsystem einer Exe (2 = Fenster, 3 = Konsole).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn subsystem(b: &[u8]) -> Option<u16> {
    let s = subsystem_stelle(b)?;
    Some(u16::from_le_bytes([b[s], b[s + 1]]))
}

/// Setzt das Subsystem; FALSE, wenn `b` keine Windows-Exe ist.
pub(crate) fn subsystem_setzen(b: &mut [u8], wert: u16) -> bool {
    let Some(s) = subsystem_stelle(b) else { return false };
    b[s..s + 2].copy_from_slice(&wert.to_le_bytes());
    // Die Pruefsumme im Kopf prueft Windows nur bei Treibern; sie bleibt.
    true
}

/// Braucht ein Programm mit diesen gerufenen Befehlen ein Fenster? Dann
/// soll keine Konsole daneben aufgehen. Gefragt wird nach dem, was ein
/// Fenster OEFFNET oder ohne eines lebt (Tray) -- ein Programm, das nur
/// PRINTet und einmal MSGBOX zeigt, bleibt ein Konsolenprogramm.
pub(crate) fn braucht_fenster<'a>(namen: impl IntoIterator<Item = &'a String>) -> bool {
    namen.into_iter().any(|n| {
        let n = n.to_lowercase();
        n == "screen" || n == "flip" || n.starts_with("screen_") || n.starts_with("gui_") || n.starts_with("ui_")
            || n.starts_with("g3d_") || n.starts_with("tray_") || n == "window_open"
    })
}

/// Haelt den Puffer fuer stderr, solange das Programm laeuft.
pub(crate) struct Fang {
    #[cfg(windows)]
    puffer: Option<std::sync::Arc<std::sync::Mutex<Vec<u8>>>>,
}

/// Ohne Konsole und ohne umgeleitetes stderr (Fensterprogramm aus dem
/// Explorer gestartet): stderr in einen Puffer leiten.
pub(crate) fn fangen() -> Fang {
    #[cfg(windows)]
    {
        Fang { puffer: sys::fangen() }
    }
    #[cfg(not(windows))]
    {
        Fang {}
    }
}

impl Fang {
    /// Wird stderr gefangen (Fensterprogramm ohne Konsole)?
    pub(crate) fn aktiv(&self) -> bool {
        #[cfg(windows)]
        { self.puffer.is_some() }
        #[cfg(not(windows))]
        { false }
    }

    /// Am Ende: mit Fehler beendet und etwas auf stderr? Dann zeigen.
    pub(crate) fn ende(&self, fehler: bool) {
        #[cfg(windows)]
        if let (true, Some(p)) = (fehler, &self.puffer) {
            // Der Lesefaden braucht einen Augenblick fuer die letzte Zeile.
            std::thread::sleep(std::time::Duration::from_millis(60));
            let text = String::from_utf8_lossy(&p.lock().map(|g| g.clone()).unwrap_or_default()).trim().to_string();
            if !text.is_empty() { sys::zeigen(&text); }
        }
        #[cfg(not(windows))]
        let _ = fehler;
    }
}

#[cfg(windows)]
mod sys {
    use std::sync::{Arc, Mutex};

    pub(super) fn fangen() -> Option<Arc<Mutex<Vec<u8>>>> {
        use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
        use windows::Win32::System::Console::{GetConsoleWindow, GetStdHandle, SetStdHandle, STD_ERROR_HANDLE};
        use windows::Win32::System::Pipes::CreatePipe;
        unsafe {
            let h = GetStdHandle(STD_ERROR_HANDLE).unwrap_or(INVALID_HANDLE_VALUE);
            // Eine Konsole oder ein umgeleitetes stderr: alles wie immer.
            if !GetConsoleWindow().is_invalid() || (!h.is_invalid() && !h.0.is_null()) { return None; }
            let (mut lesen, mut schreiben) = (HANDLE::default(), HANDLE::default());
            CreatePipe(&mut lesen, &mut schreiben, None, 0).ok()?;
            SetStdHandle(STD_ERROR_HANDLE, schreiben).ok()?;
            let puffer = Arc::new(Mutex::new(Vec::new()));
            let p = puffer.clone();
            let lesen = lesen.0 as usize;
            std::thread::spawn(move || {
                use std::io::Read;
                use std::os::windows::io::FromRawHandle;
                let mut f = std::fs::File::from_raw_handle(lesen as *mut std::ffi::c_void);
                let mut b = [0u8; 4096];
                while let Ok(n) = f.read(&mut b) {
                    if n == 0 { break; }
                    if let Ok(mut g) = p.lock() {
                        // Nur das Ende zaehlt; ein Programm, das viel
                        // warnt, soll den Speicher nicht fuellen.
                        g.extend_from_slice(&b[..n]);
                        if g.len() > 64 * 1024 { let weg = g.len() - 32 * 1024; g.drain(..weg); }
                    }
                }
            });
            // Auch eine Panik zeigen, nicht nur still beenden.
            let p = puffer.clone();
            let vorher = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                vorher(info);
                std::thread::sleep(std::time::Duration::from_millis(60));
                let text = String::from_utf8_lossy(&p.lock().map(|g| g.clone()).unwrap_or_default()).trim().to_string();
                zeigen(if text.is_empty() { "Die Laufzeit ist abgestuerzt." } else { &text });
            }));
            Some(puffer)
        }
    }

    pub(super) fn zeigen(text: &str) {
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        // Die letzten Zeilen genuegen; ein Meldungsfenster waechst sonst
        // ueber den Bildschirm hinaus.
        let zeilen: Vec<&str> = text.lines().collect();
        let kurz = zeilen[zeilen.len().saturating_sub(25)..].join("\n");
        let titel = std::env::current_exe().ok()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            // Ein exportiertes Programm heisst wie seine Exe, die Laufzeit selbst
            // (IDE, Studio ueber dhrtw.exe) "Drachenhauch".
            .filter(|s| !s.eq_ignore_ascii_case("dhrt") && !s.eq_ignore_ascii_case("dhrtw"))
            .unwrap_or_else(|| "Drachenhauch".into());
        let t: Vec<u16> = kurz.encode_utf16().chain([0]).collect();
        let k: Vec<u16> = titel.encode_utf16().chain([0]).collect();
        unsafe { MessageBoxW(None, windows::core::PCWSTR(t.as_ptr()), windows::core::PCWSTR(k.as_ptr()), MB_OK | MB_ICONERROR); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein kleinster PE-Kopf: MZ, Verweis auf PE, Dateikopf, optionaler Kopf.
    fn kopf(magic: u16, sub: u16) -> Vec<u8> {
        let mut b = vec![0u8; 0x200];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x98..0x9a].copy_from_slice(&magic.to_le_bytes());
        b[0x98 + 68..0x98 + 70].copy_from_slice(&sub.to_le_bytes());
        b
    }

    #[test]
    fn subsystem_lesen_und_setzen() {
        for magic in [0x10b, 0x20b] {
            let mut b = kopf(magic, SUBSYSTEM_KONSOLE);
            assert_eq!(subsystem(&b), Some(SUBSYSTEM_KONSOLE));
            assert!(subsystem_setzen(&mut b, SUBSYSTEM_FENSTER));
            assert_eq!(subsystem(&b), Some(SUBSYSTEM_FENSTER));
        }
    }

    #[test]
    fn keine_exe_bleibt_unberuehrt() {
        let mut b = b"\x7fELF.................................................................".to_vec();
        let vorher = b.clone();
        assert!(!subsystem_setzen(&mut b, SUBSYSTEM_FENSTER));
        assert_eq!(b, vorher);
        assert_eq!(subsystem(&kopf(0x999, 3)), None);
    }

    #[test]
    fn die_eigene_exe_ist_ein_konsolenprogramm() {
        let b = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        if cfg!(windows) { assert_eq!(subsystem(&b), Some(SUBSYSTEM_KONSOLE)); } else { assert_eq!(subsystem(&b), None); }
    }

    #[test]
    fn fenster_oder_konsole() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(braucht_fenster(&s(&["print_x", "screen"])));
        assert!(braucht_fenster(&s(&["GUI_WINDOW"])));
        assert!(braucht_fenster(&s(&["tray_icon"])));
        assert!(!braucht_fenster(&s(&["len", "msgbox", "readall$"])));
    }
}
