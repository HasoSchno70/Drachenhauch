//! Papierkorb: `FILE_TRASH` verschiebt eine Datei oder einen Ordner in den
//! Papierkorb des Systems, `FILE_TRASH_RESTORE` holt das zuletzt dorthin
//! Verschobene mit diesem Ursprung zurueck. Gefunden beim Bau von
//! Bildzwilling (Befunde 2 und 10): ein Werkzeug, das Laien Fotos loeschen
//! laesst, darf nicht endgueltig loeschen -- und bis 2026.60 ging das nur
//! ueber PowerShell, mit lokalisierten Verbnamen und kurzen 8.3-Pfaden als
//! Fallen.
//!
//! - Windows: `SHFileOperationW` mit Rueckgaengig (wie der Explorer);
//!   zurueck ueber die `$I`/`$R`-Paare in `X:\$Recycle.Bin\<SID>`.
//! - Linux und andere freedesktop-Systeme: der Papierkorb nach der
//!   Spezifikation (`~/.local/share/Trash`, auf anderen Laufwerken
//!   `<Wurzel>/.Trash-<uid>`), mit `.trashinfo`.
//! - macOS: `NSFileManager trashItemAtURL`; zurueck nur, was ein
//!   Drachenhauch-Programm selbst verschoben hat (der Finder merkt sich den
//!   Ursprung in einem Format, das er nicht hergibt) -- die Laufzeit fuehrt
//!   dafuer eine kleine Liste im Datenordner.

use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;

/// Der volle Pfad in der Schreibweise der Platte: absolut, der Ordner
/// aufgeloest (unter Windows lange Namen statt `HANSGA~1`), ohne `\\?\`.
/// Der Papierkorb merkt sich den Ursprung so -- ein Vergleich mit dem
/// kurzen Namen fand ihn nicht (Bildzwilling, Befund 10).
pub(crate) fn vollpfad(p: &str) -> R<PathBuf> {
    let p = crate::builtins::resolve_asset_path(p);
    let abs = std::path::absolute(&p).map_err(|e| format!("{}: {}", p, e))?;
    let (Some(ordner), Some(name)) = (abs.parent(), abs.file_name()) else { return Ok(abs) };
    match std::fs::canonicalize(ordner) {
        Ok(o) => Ok(crate::strip_extended_prefix(o).join(name)),
        Err(_) => Ok(abs),
    }
}

/// FILE_TRASH(path$)
pub(crate) fn wegwerfen(pfad: &str) -> R<()> {
    const F: &str = "FILE_TRASH";
    let voll = vollpfad(pfad).map_err(|e| format!("{}: {}", F, e))?;
    if std::fs::symlink_metadata(&voll).is_err() {
        crate::builtins::datei_da(pfad, F)?;
    }
    sys::wegwerfen(&voll).map_err(|e| format!("{}: '{}': {}", F, pfad, e))?;
    if std::fs::symlink_metadata(&voll).is_ok() {
        return Err(format!("{}: '{}' liegt noch da -- der Papierkorb hat es nicht genommen", F, pfad));
    }
    Ok(())
}

/// FILE_TRASH_RESTORE(path$) -- TRUE, wenn es zurueck ist; FALSE, wenn der
/// Papierkorb nichts mit diesem Ursprung hat.
pub(crate) fn zurueckholen(pfad: &str) -> R<bool> {
    const F: &str = "FILE_TRASH_RESTORE";
    let voll = vollpfad(pfad).map_err(|e| format!("{}: {}", F, e))?;
    if std::fs::symlink_metadata(&voll).is_ok() {
        return Err(format!("{}: '{}' gibt es schon -- zurueckgeholt wird nur an einen freien Platz", F, pfad));
    }
    let Some(liegt) = sys::finden(&voll).map_err(|e| format!("{}: {}", F, e))? else { return Ok(false) };
    if let Some(o) = voll.parent() {
        std::fs::create_dir_all(o).map_err(|e| format!("{}: {}: {}", F, o.display(), e))?;
    }
    std::fs::rename(&liegt.datei, &voll).map_err(|e| format!("{}: '{}': {}", F, pfad, e))?;
    sys::vergessen(&liegt);
    Ok(true)
}

/// TRASH_SIZE() / TRASH_COUNT(): Bytes und Eintraege im Papierkorb des
/// Benutzers (unter Windows alle Laufwerke). Plattenputz, Befund 1: bis
/// 2026.60 ging das nur ueber FFI (`SHQueryRecycleBinW`).
pub(crate) fn inhalt(f: &str) -> R<(i64, i64)> {
    sys::inhalt().map_err(|e| format!("{}: {}", f, e))
}

/// TRASH_EMPTY(): den Papierkorb endgueltig leeren -- ohne Rueckfrage,
/// das Fragen ist Sache des Programms.
pub(crate) fn leeren() -> R<()> {
    sys::leeren().map_err(|e| format!("TRASH_EMPTY: {}", e))
}

/// Groesse eines Baums ohne Links zu folgen, und die Zahl der Eintraege
/// oben (Linux, macOS: ein Ordner im Papierkorb zaehlt als einer).
#[allow(dead_code)]
fn baum_groesse(p: &Path) -> i64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if !m.is_dir() { return m.len() as i64; }
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.flatten().map(|e| baum_groesse(&e.path())).sum()
}

/// Inhalt eines Papierkorb-Ordners (`files`): (Bytes, Eintraege).
#[allow(dead_code)]
fn ordner_inhalt(files: &Path) -> R<(i64, i64)> {
    let rd = match std::fs::read_dir(files) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((0, 0)),
        Err(e) => return Err(format!("{}: {}", files.display(), e)),
    };
    let (mut bytes, mut n) = (0i64, 0i64);
    for e in rd.flatten() {
        n += 1;
        bytes += baum_groesse(&e.path());
    }
    Ok((bytes, n))
}

/// Alles in einem Papierkorb-Ordner endgueltig loeschen (Links selbst,
/// nicht ihr Ziel).
#[allow(dead_code)]
fn ordner_leeren(o: &Path) -> R<()> {
    let rd = match std::fs::read_dir(o) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {}", o.display(), e)),
    };
    for e in rd.flatten() {
        let p = e.path();
        let ordner = std::fs::symlink_metadata(&p).map(|m| m.is_dir()).unwrap_or(false);
        let r = if ordner { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        r.map_err(|e| format!("{}: {}", p.display(), e))?;
    }
    Ok(())
}

/// Ein Eintrag im Papierkorb: wo das Ding liegt, und was es sonst noch
/// wegzuraeumen gibt (die `$I`- bzw. `.trashinfo`-Datei).
#[allow(dead_code)]
struct Liegt { datei: PathBuf, info: Option<PathBuf>, zeit: String }

/// Von mehreren Eintraegen mit demselben Ursprung das zuletzt verschobene.
fn juengster(v: Vec<Liegt>) -> Option<Liegt> {
    v.into_iter().filter(|l| l.datei.exists() || std::fs::symlink_metadata(&l.datei).is_ok())
        .max_by(|a, b| a.zeit.cmp(&b.zeit))
}

#[allow(dead_code)]
fn gleicher_pfad(a: &Path, b: &Path) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// Die Merkliste, die unter macOS festhaelt, was ein Drachenhauch-Programm
/// in den Papierkorb gelegt hat: je Zeile Zeit, Ursprung und Lage im
/// Papierkorb, durch Tabs getrennt. Mehrere Programme (und die Faelle einer
/// Pruefsammlung) schreiben sie zugleich -- jeder Zugriff haelt darum eine
/// Sperre auf `<liste>.lock`. Ohne sie las `streichen` die Liste, ein
/// anderer Prozess haengte an, und das Zurueckschreiben warf dessen Zeile
/// weg: sein `FILE_TRASH_RESTORE` fand nichts mehr (macOS-CI, 2026-12-09).
/// Ausserhalb von macOS nur in den Tests benutzt.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod merkliste {
    use std::fs::{File, OpenOptions};
    use std::io::Write;
    use std::path::{Path, PathBuf};

    /// Haelt die Sperre, bis er fallen gelassen wird. Klappt das Sperren
    /// nicht (Datenordner schreibgeschuetzt), geht es ungesperrt weiter
    /// wie bisher -- die Liste ist eine Hilfe, kein Muss.
    struct Sperre(Option<File>);
    impl Drop for Sperre {
        fn drop(&mut self) { if let Some(f) = &self.0 { let _ = f.unlock(); } }
    }
    fn sperren(liste: &Path) -> Sperre {
        if let Some(o) = liste.parent() { let _ = std::fs::create_dir_all(o); }
        let mut name = liste.as_os_str().to_owned();
        name.push(".lock");
        let f = OpenOptions::new().create(true).truncate(false).write(true).open(PathBuf::from(name)).ok();
        Sperre(f.filter(|f| f.lock().is_ok()))
    }

    pub(super) fn eintragen(liste: &Path, zeit: u128, ursprung: &Path, liegt: &str) {
        let _s = sperren(liste);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(liste) {
            let _ = writeln!(f, "{:030}\t{}\t{}", zeit, ursprung.display(), liegt);
        }
    }

    /// Alle Zeilen als (Zeit, Ursprung, Lage).
    pub(super) fn lesen(liste: &Path) -> Vec<(String, PathBuf, PathBuf)> {
        let _s = sperren(liste);
        let text = std::fs::read_to_string(liste).unwrap_or_default();
        text.lines().filter_map(|z| {
            let mut t = z.splitn(3, '\t');
            Some((t.next()?.to_string(), PathBuf::from(t.next()?), PathBuf::from(t.next()?)))
        }).collect()
    }

    /// Die Zeile zu `datei` streichen, dazu alle, deren Ding nicht mehr im
    /// Papierkorb liegt.
    pub(super) fn streichen(liste: &Path, datei: &Path) {
        let _s = sperren(liste);
        let text = std::fs::read_to_string(liste).unwrap_or_default();
        let rest: String = text.lines()
            .filter(|z| z.split('\t').nth(2).map(|p| Path::new(p) != datei && Path::new(p).exists()).unwrap_or(false))
            .map(|z| format!("{}\n", z)).collect();
        let _ = std::fs::write(liste, rest);
    }

    pub(super) fn loeschen(liste: &Path) {
        let _s = sperren(liste);
        let _ = std::fs::remove_file(liste);
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Viele Schreiber zugleich: jeder legt ein Ding ab, traegt es ein
        /// und streicht danach ein anderes, schon verschwundenes. Ohne
        /// Sperre gingen Eintraege verloren.
        #[test]
        fn gleichzeitig_geht_nichts_verloren() {
            let ordner = std::env::temp_dir().join(format!("dh_merkliste_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&ordner);
            std::fs::create_dir_all(&ordner).unwrap();
            let liste = ordner.join("papierkorb.txt");
            let n = 8usize;
            let runden = 40usize;
            std::thread::scope(|s| {
                for t in 0..n {
                    let (liste, ordner) = (&liste, &ordner);
                    s.spawn(move || {
                        for r in 0..runden {
                            let ding = ordner.join(format!("ding_{}_{}", t, r));
                            std::fs::write(&ding, "x").unwrap();
                            eintragen(liste, (t * runden + r) as u128, Path::new("/ursprung"), &ding.to_string_lossy());
                            streichen(liste, &ordner.join("gibt_es_nicht"));
                        }
                    });
                }
            });
            let zeilen = lesen(&liste);
            let _ = std::fs::remove_dir_all(&ordner);
            assert_eq!(zeilen.len(), n * runden, "Eintraege verloren");
        }
    }
}

#[cfg(windows)]
mod sys {
    use super::{Liegt, R};
    use std::path::{Path, PathBuf};

    fn breit(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

    pub(super) fn wegwerfen(voll: &Path) -> R<()> {
        use windows::Win32::UI::Shell::*;
        let text = voll.to_string_lossy().replace('/', "\\");
        // Nur auf festen Laufwerken gibt es einen Papierkorb; auf einem
        // Stick oder im Netz loeschte der Explorer endgueltig.
        if let Some(wurzel) = laufwerk(&text) {
            let w: Vec<u16> = breit(&wurzel).into_iter().chain([0]).collect();
            let art = unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(windows::core::PCWSTR(w.as_ptr())) };
            if art != 3 { // DRIVE_FIXED
                return Err(format!("das Laufwerk {} hat keinen Papierkorb (Wechseldatentraeger oder Netz) -- FILE_DELETE loescht endgueltig", wurzel));
            }
        } else {
            return Err("ein Netzpfad hat keinen Papierkorb -- FILE_DELETE loescht endgueltig".into());
        }
        // Zwei Nullen am Ende: pFrom ist eine Liste.
        let von: Vec<u16> = breit(&text).into_iter().chain([0, 0]).collect();
        let mut op = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: windows::core::PCWSTR(von.as_ptr()),
            // Was zu gross fuer den Papierkorb ist, fragt nach, statt still
            // endgueltig zu loeschen (wie der Explorer).
            fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_NOERRORUI.0 | FOF_SILENT.0 | FOF_WANTNUKEWARNING.0) as u16,
            ..Default::default()
        };
        let r = unsafe { SHFileOperationW(&mut op) };
        if op.fAnyOperationsAborted.as_bool() { return Err("abgebrochen".into()); }
        if r != 0 { return Err(format!("der Papierkorb meldet Fehler {:#x}", r)); }
        Ok(())
    }

    /// `C:\` aus `C:\...`; `None` fuer `\\server\...`.
    fn laufwerk(p: &str) -> Option<String> {
        let b = p.as_bytes();
        if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' { Some(format!("{}:\\", &p[..1])) } else { None }
    }

    /// Die SID des Benutzers als Text (`S-1-5-21-...`): sein Teil des
    /// Papierkorbs heisst so.
    fn sid() -> R<String> {
        use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
        use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
        use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).map_err(|e| e.to_string())?;
            let mut n = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut n);
            let mut puffer = vec![0u64; (n as usize).div_ceil(8).max(1)];
            let r = GetTokenInformation(token, TokenUser, Some(puffer.as_mut_ptr() as *mut _), n, &mut n);
            let _ = CloseHandle(token);
            r.map_err(|e| e.to_string())?;
            let tu = &*(puffer.as_ptr() as *const TOKEN_USER);
            let mut text = windows::core::PWSTR::null();
            ConvertSidToStringSidW(tu.User.Sid, &mut text).map_err(|e| e.to_string())?;
            let s = text.to_string().map_err(|e| e.to_string());
            let _ = LocalFree(Some(HLOCAL(text.0 as *mut _)));
            s
        }
    }

    /// Eine `$I`-Datei: Fassung 1 (Vista bis 8) mit festen 260 Zeichen,
    /// Fassung 2 (ab 10) mit Laenge. Liefert Ursprung und Loeschzeit.
    fn i_lesen(b: &[u8]) -> Option<(String, u64)> {
        let zahl = |o: usize| b.get(o..o + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap()));
        let fassung = zahl(0)?;
        let zeit = zahl(16)?;
        let (start, n) = match fassung {
            1 => (24, 260),
            2 => { let n = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize; (28, n) }
            _ => return None,
        };
        let roh = b.get(start..start + 2 * n)?;
        let w: Vec<u16> = roh.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
        Some((String::from_utf16_lossy(&w), zeit))
    }

    pub(super) fn finden(voll: &Path) -> R<Option<Liegt>> {
        let text = voll.to_string_lossy().replace('/', "\\");
        let Some(wurzel) = laufwerk(&text) else { return Ok(None) };
        let ordner = PathBuf::from(wurzel).join("$Recycle.Bin").join(sid()?);
        let Ok(rd) = std::fs::read_dir(&ordner) else { return Ok(None) };
        let mut treffer = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(rest) = name.strip_prefix("$I") else { continue };
            let Ok(b) = std::fs::read(e.path()) else { continue };
            let Some((ursprung, zeit)) = i_lesen(&b) else { continue };
            if !super::gleicher_pfad(Path::new(&ursprung), Path::new(&text)) { continue; }
            treffer.push(Liegt { datei: ordner.join(format!("$R{}", rest)), info: Some(e.path()), zeit: format!("{:020}", zeit) });
        }
        Ok(super::juengster(treffer))
    }

    pub(super) fn vergessen(l: &Liegt) {
        if let Some(i) = &l.info { let _ = std::fs::remove_file(i); }
    }

    pub(super) fn inhalt() -> R<(i64, i64)> {
        use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
        let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        // Ohne Wurzel: alle Laufwerke zusammen.
        unsafe { SHQueryRecycleBinW(windows::core::PCWSTR::null(), &mut info) }.map_err(|e| e.to_string())?;
        Ok((info.i64Size, info.i64NumItems))
    }

    pub(super) fn leeren() -> R<()> {
        use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND};
        // Ein leerer Papierkorb meldet beim Leeren E_UNEXPECTED -- das ist
        // kein Fehler.
        if inhalt()?.1 == 0 { return Ok(()); }
        unsafe { SHEmptyRecycleBinW(None, windows::core::PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) }
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod sys {
    use super::{Liegt, R};
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::path::{Path, PathBuf};

    type Id = *mut c_void;
    type Sel = *mut c_void;
    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(p: *mut c_void);
    }
    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    fn sel(n: &CStr) -> Sel { unsafe { sel_registerName(n.as_ptr()) } }

    /// Die Liste der von Drachenhauch verschobenen Dinge: je Zeile
    /// Zeit, Ursprung und Lage im Papierkorb, durch Tabs getrennt.
    fn liste() -> Option<PathBuf> {
        crate::builtins::benutzer_datenordner().map(|d| d.join("Drachenhauch").join("papierkorb.txt"))
    }

    pub(super) fn wegwerfen(voll: &Path) -> R<()> {
        let c = CString::new(voll.to_string_lossy().as_bytes()).map_err(|_| "Nullzeichen im Pfad".to_string())?;
        let liegt = unsafe {
            let pool = objc_autoreleasePoolPush();
            let s_text: extern "C" fn(Id, Sel, *const c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let s_id: extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let s_url: extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let s_trash: extern "C" fn(Id, Sel, Id, *mut Id, *mut Id) -> i8 = std::mem::transmute(objc_msgSend as *const ());
            let pfad = s_text(objc_getClass(c"NSString".as_ptr()), sel(c"stringWithUTF8String:"), c.as_ptr());
            let url = s_url(objc_getClass(c"NSURL".as_ptr()), sel(c"fileURLWithPath:"), pfad);
            let fm = s_id(objc_getClass(c"NSFileManager".as_ptr()), sel(c"defaultManager"));
            let mut neu: Id = std::ptr::null_mut();
            let mut fehler: Id = std::ptr::null_mut();
            let ok = s_trash(fm, sel(c"trashItemAtURL:resultingItemURL:error:"), url, &mut neu, &mut fehler) != 0;
            let mut ergebnis: R<Option<String>> = Ok(None);
            if !ok {
                let mut text = "der Papierkorb hat es nicht genommen".to_string();
                if !fehler.is_null() {
                    let d = s_id(fehler, sel(c"localizedDescription"));
                    let u = if d.is_null() { std::ptr::null() } else { s_id(d, sel(c"UTF8String")) as *const c_char };
                    if !u.is_null() { text = CStr::from_ptr(u).to_string_lossy().into_owned(); }
                }
                ergebnis = Err(text);
            } else if !neu.is_null() {
                let p = s_id(neu, sel(c"path"));
                let u = if p.is_null() { std::ptr::null() } else { s_id(p, sel(c"UTF8String")) as *const c_char };
                if !u.is_null() { ergebnis = Ok(Some(CStr::from_ptr(u).to_string_lossy().into_owned())); }
            }
            objc_autoreleasePoolPop(pool);
            ergebnis?
        };
        if let (Some(l), Some(liegt)) = (liste(), liegt) {
            let jetzt = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            super::merkliste::eintragen(&l, jetzt, voll, &liegt);
        }
        Ok(())
    }

    pub(super) fn finden(voll: &Path) -> R<Option<Liegt>> {
        let Some(l) = liste() else { return Ok(None) };
        let treffer = super::merkliste::lesen(&l).into_iter()
            .filter(|(_, ursprung, _)| super::gleicher_pfad(ursprung, voll))
            .map(|(zeit, _, liegt)| Liegt { datei: liegt, info: None, zeit })
            .collect();
        Ok(super::juengster(treffer))
    }

    pub(super) fn vergessen(l: &Liegt) {
        if let Some(datei) = liste() { super::merkliste::streichen(&datei, &l.datei); }
    }

    fn korb() -> R<PathBuf> {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".Trash")).ok_or_else(|| "kein Heimordner (HOME ist nicht gesetzt)".to_string())
    }

    /// ~/.Trash -- ab macOS 10.15 nur mit "Festplattenvollzugriff" lesbar.
    pub(super) fn inhalt() -> R<(i64, i64)> {
        super::ordner_inhalt(&korb()?).map_err(|e| format!("{} (macOS gibt den Papierkorb nur mit Festplattenvollzugriff in den Systemeinstellungen her)", e))
    }

    pub(super) fn leeren() -> R<()> {
        super::ordner_leeren(&korb()?)?;
        if let Some(l) = liste() { super::merkliste::loeschen(&l); }
        Ok(())
    }
}

#[cfg(all(unix, not(target_os = "macos"), not(target_os = "emscripten")))]
mod sys {
    use super::{Liegt, R};
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    extern "C" { fn getuid() -> u32; }
    fn uid() -> u32 { unsafe { getuid() } }

    fn daten_heim() -> Option<PathBuf> { crate::builtins::benutzer_datenordner() }

    /// Der naechste Ordner nach oben, den es gibt.
    fn vorhanden(p: &Path) -> Option<PathBuf> {
        let mut p = p.to_path_buf();
        loop { if p.exists() { return Some(p); } if !p.pop() { return None; } }
    }

    /// Wurzel des Laufwerks, auf dem `p` liegt (der oberste Ordner mit
    /// demselben Geraet).
    fn wurzel(p: &Path) -> Option<PathBuf> {
        let mut p = vorhanden(p)?;
        let dev = std::fs::metadata(&p).ok()?.dev();
        while let Some(o) = p.parent() {
            if std::fs::metadata(o).map(|m| m.dev()).ok()? != dev { break; }
            p = o.to_path_buf();
        }
        Some(p)
    }

    /// Die Papierkoerbe, die fuer `p` in Frage kommen: der im Heim, wenn
    /// `p` auf demselben Laufwerk liegt, sonst `<Wurzel>/.Trash-<uid>`.
    fn korb_fuer(p: &Path, anlegen: bool) -> R<PathBuf> {
        let heim = daten_heim().ok_or("kein Heimordner (HOME ist nicht gesetzt)")?;
        let dev_p = vorhanden(p).and_then(|v| std::fs::metadata(v).ok()).map(|m| m.dev());
        let dev_h = vorhanden(&heim).and_then(|v| std::fs::metadata(v).ok()).map(|m| m.dev());
        let korb = if dev_p.is_some() && dev_p == dev_h {
            heim.join("Trash")
        } else {
            wurzel(p).ok_or("Laufwerk nicht gefunden")?.join(format!(".Trash-{}", uid()))
        };
        if anlegen {
            for t in ["files", "info"] {
                std::fs::create_dir_all(korb.join(t)).map_err(|e| format!("{}: {}", korb.display(), e))?;
            }
            let _ = std::fs::set_permissions(&korb, std::fs::Permissions::from_mode(0o700));
        }
        Ok(korb)
    }

    /// Prozentkodierung wie in einer URL; `/` bleibt.
    fn kodieren(s: &str) -> String {
        let mut o = String::new();
        for &b in s.as_bytes() {
            if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { o.push(b as char) } else { o.push_str(&format!("%{:02X}", b)) }
        }
        o
    }
    fn dekodieren(s: &str) -> String {
        let b = s.as_bytes();
        let mut o = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                if let Some(x) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(x); i += 3; continue; }
            }
            o.push(b[i]); i += 1;
        }
        String::from_utf8_lossy(&o).into_owned()
    }

    pub(super) fn wegwerfen(voll: &Path) -> R<()> {
        let korb = korb_fuer(voll, true)?;
        let name = voll.file_name().ok_or("kein Dateiname")?.to_string_lossy().into_owned();
        let (j, mo, t, h, mi, s) = crate::builtins::local_datetime();
        let datum = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", j, mo, t, h, mi, s);
        for k in 1..10000 {
            let n = if k == 1 { name.clone() } else { format!("{}.{}", name, k) };
            let info = korb.join("info").join(format!("{}.trashinfo", n));
            let ziel = korb.join("files").join(&n);
            if std::fs::symlink_metadata(&ziel).is_ok() { continue; }
            // Zuerst die Info, exklusiv angelegt -- so nimmt kein zweiter
            // denselben Namen.
            let f = std::fs::OpenOptions::new().write(true).create_new(true).open(&info);
            let Ok(mut f) = f else { continue };
            use std::io::Write;
            let inhalt = format!("[Trash Info]\nPath={}\nDeletionDate={}\n", kodieren(&voll.to_string_lossy()), datum);
            if let Err(e) = f.write_all(inhalt.as_bytes()) { let _ = std::fs::remove_file(&info); return Err(e.to_string()); }
            drop(f);
            return match std::fs::rename(voll, &ziel) {
                Ok(()) => Ok(()),
                Err(e) => { let _ = std::fs::remove_file(&info); Err(e.to_string()) }
            };
        }
        Err("kein freier Name im Papierkorb".into())
    }

    pub(super) fn finden(voll: &Path) -> R<Option<Liegt>> {
        let mut koerbe = Vec::new();
        if let Some(h) = daten_heim() { koerbe.push((h.join("Trash"), None)); }
        if let Some(w) = wurzel(voll) { koerbe.push((w.join(format!(".Trash-{}", uid())), Some(w))); }
        let mut treffer = Vec::new();
        for (korb, wurzel) in koerbe {
            let Ok(rd) = std::fs::read_dir(korb.join("info")) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let Some(n) = name.strip_suffix(".trashinfo") else { continue };
                let text = std::fs::read_to_string(e.path()).unwrap_or_default();
                let wert = |k: &str| text.lines().find_map(|z| z.strip_prefix(k)).map(|v| v.trim().to_string());
                let Some(p) = wert("Path=") else { continue };
                let p = dekodieren(&p);
                let ursprung = match &wurzel { Some(w) if !p.starts_with('/') => w.join(&p), _ => PathBuf::from(&p) };
                if !super::gleicher_pfad(&ursprung, voll) { continue; }
                treffer.push(Liegt { datei: korb.join("files").join(n), info: Some(e.path()), zeit: wert("DeletionDate=").unwrap_or_default() });
            }
        }
        Ok(super::juengster(treffer))
    }

    pub(super) fn vergessen(l: &Liegt) {
        if let Some(i) = &l.info { let _ = std::fs::remove_file(i); }
    }

    /// Der Papierkorb im Heim (`~/.local/share/Trash`); die `.Trash-<uid>`
    /// anderer Laufwerke zaehlen nicht mit.
    pub(super) fn inhalt() -> R<(i64, i64)> {
        let heim = daten_heim().ok_or("kein Heimordner (HOME ist nicht gesetzt)")?;
        super::ordner_inhalt(&heim.join("Trash").join("files"))
    }

    pub(super) fn leeren() -> R<()> {
        let heim = daten_heim().ok_or("kein Heimordner (HOME ist nicht gesetzt)")?;
        let korb = heim.join("Trash");
        super::ordner_leeren(&korb.join("files"))?;
        super::ordner_leeren(&korb.join("info"))?;
        // Ordnergroessen-Zwischenspeicher der Spezifikation
        let _ = std::fs::remove_file(korb.join("directorysizes"));
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "macos", all(unix, not(target_os = "emscripten")))))]
mod sys {
    use super::{Liegt, R};
    use std::path::Path;
    pub(super) fn wegwerfen(_: &Path) -> R<()> { Err("einen Papierkorb gibt es in dieser Laufzeit nicht".into()) }
    pub(super) fn finden(_: &Path) -> R<Option<Liegt>> { Err("einen Papierkorb gibt es in dieser Laufzeit nicht".into()) }
    pub(super) fn vergessen(_: &Liegt) {}
    pub(super) fn inhalt() -> R<(i64, i64)> { Err("einen Papierkorb gibt es in dieser Laufzeit nicht".into()) }
    pub(super) fn leeren() -> R<()> { Err("einen Papierkorb gibt es in dieser Laufzeit nicht".into()) }
}
