//! Eine Zwischenablage, die vergisst: der Text bleibt aus dem Verlauf (Win+V),
//! dem Abgleich mit der Cloud und aus Sammelprogrammen heraus und verschwindet
//! nach einer Frist wieder -- nur, wenn nicht inzwischen etwas anderes darin liegt.

use arboard::Clipboard;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use zeroize::Zeroizing;

/// Unter Linux lebt der Inhalt nur, solange es dieses Ding gibt.
static ABLAGE: Mutex<Option<(Clipboard, Zeroizing<String>)>> = Mutex::new(None);
/// Eine zweite Kopie darf nicht von der Frist der ersten geloescht werden.
static NUMMER: AtomicU64 = AtomicU64::new(0);

fn setzen(c: &mut Clipboard, text: &str) -> Result<(), arboard::Error> {
    let s = c.set();
    #[cfg(windows)]
    let s = {
        use arboard::SetExtWindows;
        s.exclude_from_cloud().exclude_from_history().exclude_from_monitoring()
    };
    #[cfg(target_os = "macos")]
    let s = {
        use arboard::SetExtApple;
        s.exclude_from_history()
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let s = {
        use arboard::SetExtLinux;
        s.exclude_from_history()
    };
    s.text(text.to_owned())
}

pub fn kopieren(text: &str, sekunden: u64) -> Result<(), String> {
    let f = |e: arboard::Error| format!("die Zwischenablage ist nicht erreichbar ({})", e);
    let mut c = Clipboard::new().map_err(f)?;
    setzen(&mut c, text).map_err(f)?;
    *ABLAGE.lock().unwrap_or_else(|e| e.into_inner()) = Some((c, Zeroizing::new(text.to_owned())));
    let nr = NUMMER.fetch_add(1, Ordering::SeqCst) + 1;
    if sekunden > 0 {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(sekunden));
            if NUMMER.load(Ordering::SeqCst) == nr { leeren(); }
        });
    }
    Ok(())
}

/// Nur, was dieses Modul hineingelegt hat.
pub fn leeren() {
    if let Some((mut c, text)) = ABLAGE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        if c.get_text().map(Zeroizing::new).is_ok_and(|t| *t == *text) { let _ = c.clear(); }
    }
}
