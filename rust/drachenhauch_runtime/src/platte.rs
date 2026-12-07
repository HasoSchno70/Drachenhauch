//! Platz auf einem Laufwerk: `DISK_FREE(path$)` und `DISK_SIZE(path$)` in
//! Bytes, fuer das Laufwerk, auf dem `path$` liegt. Plattenputz, Befund 2:
//! bis 2026.60 ging das nur ueber FFI (`GetDiskFreeSpaceExW`).
//!
//! "Frei" ist, was DIESER Benutzer noch schreiben darf (Kontingente und
//! die Reserve fuer root unter Unix abgezogen) -- die Zahl, die der
//! Explorer bzw. `df` als verfuegbar zeigt.

type R<T> = Result<T, String>;

/// (frei, gesamt) in Bytes.
pub(crate) fn platz(pfad: &str, f: &str) -> R<(i64, i64)> {
    let p = crate::builtins::resolve_asset_path(pfad);
    if std::fs::metadata(&p).is_err() {
        return Err(format!("{}: '{}' gibt es nicht", f, pfad));
    }
    sys::platz(std::path::Path::new(&p)).map_err(|e| format!("{}: '{}': {}", f, pfad, e))
}

#[cfg(windows)]
mod sys {
    pub(super) fn platz(p: &std::path::Path) -> Result<(i64, i64), String> {
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let w: Vec<u16> = p.to_string_lossy().encode_utf16().chain([0]).collect();
        let (mut frei, mut gesamt, mut alles_frei) = (0u64, 0u64, 0u64);
        unsafe { GetDiskFreeSpaceExW(windows::core::PCWSTR(w.as_ptr()), Some(&mut frei), Some(&mut gesamt), Some(&mut alles_frei)) }
            .map_err(|e| e.to_string())?;
        Ok((frei as i64, gesamt as i64))
    }
}

#[cfg(target_os = "linux")]
mod sys {
    pub(super) fn platz(p: &std::path::Path) -> Result<(i64, i64), String> {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|_| "Nullzeichen im Pfad".to_string())?;
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let block = s.f_frsize as u64;
        Ok(((s.f_bavail as u64 * block) as i64, (s.f_blocks as u64 * block) as i64))
    }
}

// macOS: statfs, weil statvfs dort nur 32-Bit-Blockzahlen kennt (eine
// grosse Platte liefe ueber).
#[cfg(target_os = "macos")]
mod sys {
    pub(super) fn platz(p: &std::path::Path) -> Result<(i64, i64), String> {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|_| "Nullzeichen im Pfad".to_string())?;
        let mut s: libc::statfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let block = s.f_bsize as u64;
        Ok(((s.f_bavail * block) as i64, (s.f_blocks * block) as i64))
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod sys {
    pub(super) fn platz(_: &std::path::Path) -> Result<(i64, i64), String> {
        Err("in dieser Laufzeit gibt es keine Laufwerke".into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn das_eigene_laufwerk_hat_platz() {
        let (frei, gesamt) = super::platz(".", "DISK_FREE").unwrap();
        assert!(gesamt > 0 && frei >= 0 && frei <= gesamt, "{} {}", frei, gesamt);
    }

    #[test]
    fn ein_pfad_den_es_nicht_gibt_ist_ein_fehler() {
        let e = super::platz("gibt/es/nicht/xyz", "DISK_FREE").unwrap_err();
        assert!(e.contains("gibt es nicht"), "{}", e);
    }
}
