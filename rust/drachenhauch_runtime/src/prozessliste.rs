//! Welche Programme laufen? `PROCESS_LIST()` liefert die Namen aller
//! laufenden Prozesse des Systems (jeden Namen einmal, sortiert),
//! `PROCESS_EXISTS(name$)` fragt nach einem. Plattenputz, Befund 3: "ist
//! Edge offen?" ging bis 2026.60 nur ueber `SHELL_OUT$("tasklist", ...)`
//! (langsam, und die Ausgabe ist je nach Sprache des Systems anders).
//!
//! Der Name ist der der ausfuehrbaren Datei ohne Ordner: unter Windows
//! `msedge.exe`, unter Linux und macOS `firefox`. `PROCESS_EXISTS` nimmt
//! unter Windows den Namen mit oder ohne `.exe` und vergleicht ohne
//! Gross/klein (wie das Dateisystem dort), unter Linux genau.

type R<T> = Result<T, String>;

pub(crate) fn liste() -> R<Vec<String>> {
    let mut v = sys::namen().map_err(|e| format!("PROCESS_LIST: {}", e))?;
    v.retain(|n| !n.is_empty());
    v.sort_by_key(|n| n.to_lowercase());
    v.dedup();
    Ok(v)
}

/// Ohne `.exe` und klein -- so vergleicht Windows Programmnamen.
fn vergleichsname(n: &str) -> String {
    if cfg!(any(windows, target_os = "macos")) {
        let k = n.to_lowercase();
        if cfg!(windows) { k.strip_suffix(".exe").map(str::to_string).unwrap_or(k) } else { k }
    } else {
        n.to_string()
    }
}

pub(crate) fn gibt_es(name: &str) -> R<bool> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err("PROCESS_EXISTS: erwartet den Namen eines Programms ohne Ordner (\"msedge.exe\", \"firefox\")".into());
    }
    let gesucht = vergleichsname(name);
    let v = sys::namen().map_err(|e| format!("PROCESS_EXISTS: {}", e))?;
    Ok(v.iter().any(|n| vergleichsname(n) == gesucht))
}

#[cfg(windows)]
mod sys {
    pub(super) fn namen() -> Result<Vec<String>, String> {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        };
        let mut v = Vec::new();
        unsafe {
            let schnapp = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|e| e.to_string())?;
            let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut ok = Process32FirstW(schnapp, &mut e).is_ok();
            while ok {
                let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                v.push(String::from_utf16_lossy(&e.szExeFile[..n]));
                ok = Process32NextW(schnapp, &mut e).is_ok();
            }
            let _ = CloseHandle(schnapp);
        }
        Ok(v)
    }
}

#[cfg(target_os = "linux")]
mod sys {
    /// Je Prozess der Name der Exe (`/proc/<pid>/exe`); wo der nicht lesbar
    /// ist (fremder Benutzer, Kernel-Faden), `comm` -- der ist auf 15
    /// Zeichen gekuerzt.
    pub(super) fn namen() -> Result<Vec<String>, String> {
        let rd = std::fs::read_dir("/proc").map_err(|e| format!("/proc: {}", e))?;
        let mut v = Vec::new();
        for e in rd.flatten() {
            let pid = e.file_name();
            if !pid.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) { continue; }
            let p = e.path();
            let exe = std::fs::read_link(p.join("exe")).ok()
                .and_then(|x| x.file_name().map(|n| n.to_string_lossy().into_owned()))
                .map(|n| n.trim_end_matches(" (deleted)").to_string());
            let name = exe.or_else(|| std::fs::read_to_string(p.join("comm")).ok().map(|s| s.trim().to_string()));
            if let Some(n) = name { v.push(n); }
        }
        Ok(v)
    }
}

#[cfg(target_os = "macos")]
mod sys {
    extern "C" {
        fn proc_listallpids(buffer: *mut std::ffi::c_void, buffersize: i32) -> i32;
        fn proc_name(pid: i32, buffer: *mut std::ffi::c_void, buffersize: u32) -> i32;
    }
    pub(super) fn namen() -> Result<Vec<String>, String> {
        let mut pids = vec![0i32; 4096];
        let n = unsafe { proc_listallpids(pids.as_mut_ptr() as *mut _, (pids.len() * 4) as i32) };
        if n < 0 { return Err(std::io::Error::last_os_error().to_string()); }
        let mut v = Vec::new();
        for &pid in pids.iter().take(n as usize) {
            let mut b = [0u8; 256];
            let l = unsafe { proc_name(pid, b.as_mut_ptr() as *mut _, b.len() as u32) };
            if l > 0 { v.push(String::from_utf8_lossy(&b[..l as usize]).into_owned()); }
        }
        Ok(v)
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod sys {
    pub(super) fn namen() -> Result<Vec<String>, String> {
        Err("in dieser Laufzeit gibt es keine Prozesse".into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn der_eigene_prozess_steht_in_der_liste() {
        let eigen = std::env::current_exe().unwrap();
        let name = eigen.file_name().unwrap().to_string_lossy().into_owned();
        let v = super::liste().unwrap();
        assert!(v.iter().any(|n| super::vergleichsname(n) == super::vergleichsname(&name)), "{} fehlt in {:?}", name, v);
        assert!(super::gibt_es(&name).unwrap());
        assert!(!super::gibt_es("gibt_es_nicht_dh_7311").unwrap());
    }

    #[test]
    fn ein_pfad_ist_kein_name() {
        assert!(super::gibt_es("C:\\x\\y.exe").is_err());
        assert!(super::gibt_es("").is_err());
    }
}
