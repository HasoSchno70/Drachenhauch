//! Die bekannten Ordner des Benutzers (`DIR_KNOWN$`): Bilder, Downloads,
//! Schreibtisch, Dokumente, Musik, Videos, OneDrive. Gefunden beim Bau von
//! Bildzwilling (Befund 11): `USERPROFILE\Pictures` zu raten verfehlt einen
//! umgeleiteten Bilder-Ordner (D:\Fotos) und jede deutsche Linux-Einrichtung
//! (`~/Bilder`).
//!
//! - Windows: `SHGetKnownFolderPath` (folgt jeder Umleitung, auch nach
//!   OneDrive).
//! - Linux und andere: `user-dirs.dirs` nach XDG, sonst der englische Name
//!   im Heim.
//! - macOS: die festen Namen im Heim (`~/Movies` fuer Videos), OneDrive
//!   unter `~/Library/CloudStorage`.
//!
//! Gibt es den Ordner nicht, ist die Antwort "" -- ein Programm fragt dann
//! weiter oder laesst den Knopf weg.

use std::path::{Path, PathBuf};

pub(crate) const NAMEN: &crate::argument::Woerter = &[
    ("home", &["heim", "benutzer", "profil"]),
    ("desktop", &["schreibtisch"]),
    ("documents", &["dokumente"]),
    ("downloads", &[]),
    ("pictures", &["bilder"]),
    ("music", &["musik"]),
    ("videos", &["filme"]),
    ("onedrive", &[]),
];

/// DIR_KNOWN$(name$): der Pfad oder "".
pub(crate) fn ordner(name: &str) -> String {
    sys::ordner(name).filter(|p| p.is_dir())
        .map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn heim() -> Option<PathBuf> {
    let env = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) { env("USERPROFILE").or_else(|| env("HOME")) } else { env("HOME") }
}

/// Eine Zeile aus `user-dirs.dirs`: `XDG_PICTURES_DIR="$HOME/Bilder"`.
/// Liefert den Pfad fuer `schluessel` (etwa `PICTURES`), `$HOME` eingesetzt.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn xdg_lesen(text: &str, schluessel: &str, heim: &Path) -> Option<PathBuf> {
    let vorn = format!("XDG_{}_DIR=", schluessel);
    for z in text.lines() {
        let z = z.trim();
        if z.starts_with('#') { continue; }
        let Some(wert) = z.strip_prefix(&vorn) else { continue };
        let wert = wert.trim().trim_matches('"');
        let p = if let Some(rest) = wert.strip_prefix("$HOME") {
            let rest = rest.trim_start_matches('/');
            if rest.is_empty() { heim.to_path_buf() } else { heim.join(rest) }
        } else if wert.starts_with('/') {
            PathBuf::from(wert)
        } else {
            continue; // die Spezifikation erlaubt nur diese beiden Formen
        };
        return Some(p);
    }
    None
}

#[cfg(windows)]
mod sys {
    use std::path::PathBuf;
    pub(super) fn ordner(name: &str) -> Option<PathBuf> {
        use windows::Win32::UI::Shell::*;
        let id = match name {
            "home" => FOLDERID_Profile, "desktop" => FOLDERID_Desktop,
            "documents" => FOLDERID_Documents, "downloads" => FOLDERID_Downloads,
            "pictures" => FOLDERID_Pictures, "music" => FOLDERID_Music,
            "videos" => FOLDERID_Videos, "onedrive" => FOLDERID_SkyDrive,
            _ => return None,
        };
        let gefunden = unsafe {
            match SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) {
                Ok(p) => {
                    let s = p.to_string().ok();
                    windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                    s
                }
                Err(_) => None,
            }
        };
        let gefunden = gefunden.filter(|s| !s.is_empty()).map(PathBuf::from);
        if name == "onedrive" {
            // Nicht eingerichtet: OneDrive setzt sonst die Variable.
            return gefunden.or_else(|| std::env::var_os("OneDrive").filter(|v| !v.is_empty()).map(PathBuf::from));
        }
        gefunden.or_else(|| if name == "home" { super::heim() } else { None })
    }
}

#[cfg(target_os = "macos")]
mod sys {
    use std::path::PathBuf;
    pub(super) fn ordner(name: &str) -> Option<PathBuf> {
        let heim = super::heim()?;
        Some(match name {
            "home" => heim,
            "desktop" => heim.join("Desktop"), "documents" => heim.join("Documents"),
            "downloads" => heim.join("Downloads"), "pictures" => heim.join("Pictures"),
            "music" => heim.join("Music"), "videos" => heim.join("Movies"),
            "onedrive" => {
                // Neuere Fassungen legen OneDrive unter CloudStorage ab
                // (OneDrive-Persoenlich, OneDrive-<Firma>).
                let cs = heim.join("Library").join("CloudStorage");
                let mut v: Vec<PathBuf> = std::fs::read_dir(&cs).ok()?.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("OneDrive")).unwrap_or(false))
                    .collect();
                v.sort();
                v.into_iter().next().unwrap_or_else(|| heim.join("OneDrive"))
            }
            _ => return None,
        })
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod sys {
    use std::path::PathBuf;
    pub(super) fn ordner(name: &str) -> Option<PathBuf> {
        let heim = super::heim()?;
        let (schluessel, englisch) = match name {
            "home" => return Some(heim),
            "desktop" => ("DESKTOP", "Desktop"), "documents" => ("DOCUMENTS", "Documents"),
            "downloads" => ("DOWNLOAD", "Downloads"), "pictures" => ("PICTURES", "Pictures"),
            "music" => ("MUSIC", "Music"), "videos" => ("VIDEOS", "Videos"),
            "onedrive" => return Some(heim.join("OneDrive")),
            _ => return None,
        };
        let konfig = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from)
            .unwrap_or_else(|| heim.join(".config"));
        let text = std::fs::read_to_string(konfig.join("user-dirs.dirs")).unwrap_or_default();
        Some(super::xdg_lesen(&text, schluessel, &heim).unwrap_or_else(|| heim.join(englisch)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_setzt_home_ein_und_ueberspringt_kommentare() {
        let h = Path::new("/home/anna");
        let t = "# Kommentar\nXDG_DESKTOP_DIR=\"$HOME/Schreibtisch\"\nXDG_PICTURES_DIR=\"$HOME/Bilder\"\n\
                 XDG_MUSIC_DIR=\"/daten/Musik\"\nXDG_VIDEOS_DIR=\"$HOME/\"\nXDG_DOWNLOAD_DIR=\"relativ\"\n";
        assert_eq!(xdg_lesen(t, "PICTURES", h), Some(PathBuf::from("/home/anna/Bilder")));
        assert_eq!(xdg_lesen(t, "MUSIC", h), Some(PathBuf::from("/daten/Musik")));
        assert_eq!(xdg_lesen(t, "VIDEOS", h), Some(PathBuf::from("/home/anna")));
        assert_eq!(xdg_lesen(t, "DOWNLOAD", h), None);
        assert_eq!(xdg_lesen(t, "DOCUMENTS", h), None);
        assert_eq!(xdg_lesen("# XDG_PICTURES_DIR=\"/x\"", "PICTURES", h), None);
    }
}
