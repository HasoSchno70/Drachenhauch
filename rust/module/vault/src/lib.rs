//! Verschluesselte Dateien hinter einem Passwort -- ein eigenes Modul
//! (docs/eigene-module.md), gebaut gegen die Schnittstelle `drachenhauch_modul`.
//!
//! ```basic
//! IMPORT "vault"
//! DIM t AS VAULT = VAULT_NEW("ein langer Satz ist ein gutes Passwort")
//! VAULT_WRITE(t, "geheim.tresor", "Miete 890")
//! DIM u AS VAULT = VAULT_OPEN("geheim.tresor", "ein langer Satz ist ein gutes Passwort")
//! PRINT VAULT_READ$(u, "geheim.tresor")
//! ```
//!
//! Das Format und der Schluessel: `tresor.rs`, die Zwischenablage: `ablage.rs`.

mod ablage;
mod tresor;

use drachenhauch_modul::{art, befehl, doku, modul, Fehler, Ruf, Wert};
use tresor::Tresor;

const VAULT: u32 = 0;

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let t = Tresor::neu(r.text(0)?, r.ganz_oder(1, 128)?, r.ganz_oder(2, 3)?).map_err(|e| r.fehler(&e))?;
    r.gib_handle(VAULT, Box::new(t));
    Ok(())
}

fn open(r: &mut Ruf) -> Result<(), Fehler> {
    let d = tresor::anfang(r.text(0)?).map_err(|e| r.fehler(&e))?;
    let t = Tresor::oeffnen(&d, r.text(1)?).map_err(|e| r.fehler(&e))?;
    r.gib_handle(VAULT, Box::new(t));
    Ok(())
}

fn is_file(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_bool(tresor::anfang(r.text(0)?).is_ok_and(|d| d.starts_with(b"DHVAULT")));
    Ok(())
}

fn matches(r: &mut Ruf) -> Result<(), Fehler> {
    let t: &mut Tresor = r.handle(0, VAULT)?;
    r.gib_bool(tresor::anfang(r.text(1)?).is_ok_and(|d| t.gehoert(&d)));
    Ok(())
}

fn write(r: &mut Ruf) -> Result<(), Fehler> {
    let t: &mut Tresor = r.handle(0, VAULT)?;
    t.versiegeln(r.text(2)?.as_bytes()).and_then(|d| tresor::schreiben(r.text(1).unwrap_or(""), &d)).map_err(|e| r.fehler(&e))
}

fn read(r: &mut Ruf) -> Result<(), Fehler> {
    let t: &mut Tresor = r.handle(0, VAULT)?;
    let d = tresor::lesen(r.text(1)?).and_then(|d| t.entsiegeln(&d)).map_err(|e| r.fehler(&e))?;
    r.gib_text(std::str::from_utf8(&d).map_err(|_| r.fehler("der Inhalt ist kein Text -- VAULT_DECRYPT_FILE holt ihn als Datei"))?);
    Ok(())
}

fn encrypt_file(r: &mut Ruf) -> Result<(), Fehler> {
    let t: &mut Tresor = r.handle(0, VAULT)?;
    let (von, nach) = (r.text(1)?, r.text(2)?);
    tresor::lesen(von).and_then(|d| t.versiegeln(&d)).and_then(|d| tresor::schreiben(nach, &d)).map_err(|e| r.fehler(&e))
}

fn decrypt_file(r: &mut Ruf) -> Result<(), Fehler> {
    let t: &mut Tresor = r.handle(0, VAULT)?;
    let (von, nach) = (r.text(1)?, r.text(2)?);
    tresor::lesen(von).and_then(|d| t.entsiegeln(&d)).and_then(|d| tresor::schreiben(nach, &d)).map_err(|e| r.fehler(&e))
}

fn check_password(r: &mut Ruf) -> Result<(), Fehler> {
    let t: &mut Tresor = r.handle(0, VAULT)?;
    r.gib_bool(t.passt(r.text(1)?).map_err(|e| r.fehler(&e))?);
    Ok(())
}

fn set_password(r: &mut Ruf) -> Result<(), Fehler> {
    let t: &mut Tresor = r.handle(0, VAULT)?;
    t.passwort_setzen(r.text(1)?).map_err(|e| r.fehler(&e))
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, VAULT)?;
    Ok(())
}

fn generate(r: &mut Ruf) -> Result<(), Fehler> {
    let zeichen = if r.anzahl() > 1 { r.schalter(1)? } else { true };
    r.gib_text(&tresor::erzeugen(r.ganz_oder(0, 20)?, zeichen).map_err(|e| r.fehler(&e))?);
    Ok(())
}

/// Seit wann niemand Maus oder Tastatur dieses Rechners benutzt hat.
#[cfg(windows)]
fn unbenutzt() -> f64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut i = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { GetLastInputInfo(&mut i) } == 0 { return -1.0; }
    unsafe { GetTickCount() }.wrapping_sub(i.dwTime) as f64 / 1000.0
}
#[cfg(target_os = "macos")]
fn unbenutzt() -> f64 {
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" { fn CGEventSourceSecondsSinceLastEventType(quelle: i32, art: u32) -> f64; }
    unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) }
}
#[cfg(not(any(windows, target_os = "macos")))]
fn unbenutzt() -> f64 { -1.0 }

fn idle(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_zahl(unbenutzt());
    Ok(())
}

/// Was bei einer privaten Ablage zuletzt hineinkam.
static PRIVAT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Die Pruefungen der Laufzeit haben eine eigene Ablage; dann geht es durch sie.
fn privat() -> bool { std::env::var_os("DHRT_CLIPBOARD").is_some_and(|w| !w.is_empty()) }

fn copy(r: &mut Ruf) -> Result<(), Fehler> {
    let (text, sekunden) = (r.text(0)?, r.ganz_oder(1, 30)?);
    if !(0..=3600).contains(&sekunden) { return Err(r.fehler(&format!("seconds muss zwischen 0 und 3600 liegen, nicht {}", sekunden))); }
    if privat() {
        let text = text.to_string();
        *PRIVAT.lock().unwrap_or_else(|e| e.into_inner()) = text.clone();
        r.laufzeit("CLIPBOARD_SET", &[Wert::Text(text)])?;
        return Ok(());
    }
    ablage::kopieren(text, sekunden as u64).map_err(|e| r.fehler(&e))
}

fn copy_clear(r: &mut Ruf) -> Result<(), Fehler> {
    if privat() {
        let meins = std::mem::take(&mut *PRIVAT.lock().unwrap_or_else(|e| e.into_inner()));
        if !meins.is_empty() && matches!(r.laufzeit("CLIPBOARD_GET", &[])?, Wert::Text(t) if t == meins) {
            r.laufzeit("CLIPBOARD_SET", &[Wert::Text(String::new())])?;
        }
        return Ok(());
    }
    ablage::leeren();
    Ok(())
}

modul!("vault",
    befehle: [
        befehl!("VAULT_NEW", "VAULT_NEW(password: STRING, memory_mb: INTEGER = 128, passes: INTEGER = 3) AS VAULT", neu),
        befehl!("VAULT_OPEN", "VAULT_OPEN(path: STRING, password: STRING) AS VAULT", open),
        befehl!("VAULT_IS_FILE", "VAULT_IS_FILE(path: STRING) AS BOOLEAN", is_file),
        befehl!("VAULT_MATCHES", "VAULT_MATCHES(vault: VAULT, path: STRING) AS BOOLEAN", matches),
        befehl!("VAULT_WRITE", "VAULT_WRITE(vault: VAULT, path: STRING, text: STRING)", write),
        befehl!("VAULT_READ$", "VAULT_READ$(vault: VAULT, path: STRING) AS STRING", read),
        befehl!("VAULT_ENCRYPT_FILE", "VAULT_ENCRYPT_FILE(vault: VAULT, source: STRING, target: STRING)", encrypt_file),
        befehl!("VAULT_DECRYPT_FILE", "VAULT_DECRYPT_FILE(vault: VAULT, source: STRING, target: STRING)", decrypt_file),
        befehl!("VAULT_CHECK_PASSWORD", "VAULT_CHECK_PASSWORD(vault: VAULT, password: STRING) AS BOOLEAN", check_password),
        befehl!("VAULT_SET_PASSWORD", "VAULT_SET_PASSWORD(vault: VAULT, password: STRING)", set_password),
        befehl!("VAULT_FREE", "VAULT_FREE(vault: VAULT)", free),
        befehl!("VAULT_GENERATE$", "VAULT_GENERATE$(length: INTEGER = 20, symbols: BOOLEAN = TRUE) AS STRING", generate),
        befehl!("VAULT_COPY", "VAULT_COPY(text: STRING, seconds: INTEGER = 30)", copy),
        befehl!("VAULT_COPY_CLEAR", "VAULT_COPY_CLEAR()", copy_clear),
        befehl!("VAULT_IDLE_SECONDS", "VAULT_IDLE_SECONDS() AS FLOAT", idle),
    ],
    arten: [art!("VAULT", "VAULT_FREE", Tresor)],
    abi: 4);

doku!(
    befehle: [
        ("VAULT_NEW", "ein neuer Tresor mit zufälligem Schlüssel, den dieses Passwort schützt; memory_mb und passes sagen, wie teuer ein Versuch ist", "a new vault with a random key protected by this password; memory_mb and passes set how costly one guess is"),
        ("VAULT_OPEN", "öffnet den Tresor, zu dem eine Datei gehört; ein falsches Passwort ist ein Fehler", "opens the vault a file belongs to; a wrong password is an error"),
        ("VAULT_IS_FILE", "ist das eine Datei eines Tresors?", "is this a file of a vault?"),
        ("VAULT_MATCHES", "gehört die Datei zu diesem Tresor?", "does the file belong to this vault?"),
        ("VAULT_WRITE", "schreibt einen Text verschlüsselt; die alte Datei bleibt ganz, bis die neue fertig ist", "writes a text encrypted; the old file stays whole until the new one is complete"),
        ("VAULT_READ$", "liest einen verschlüsselten Text; eine veränderte Datei ist ein Fehler", "reads an encrypted text; a file that was tampered with is an error"),
        ("VAULT_ENCRYPT_FILE", "verschlüsselt eine Datei in eine andere", "encrypts one file into another"),
        ("VAULT_DECRYPT_FILE", "entschlüsselt eine Datei in eine andere", "decrypts one file into another"),
        ("VAULT_CHECK_PASSWORD", "stimmt das Passwort?", "is this the password?"),
        ("VAULT_SET_PASSWORD", "ein neues Passwort; es gilt für alles, was danach geschrieben wird", "a new password; it applies to everything written afterwards"),
        ("VAULT_FREE", "schließt den Tresor und überschreibt seinen Schlüssel im Speicher", "closes the vault and wipes its key from memory"),
        ("VAULT_GENERATE$", "ein zufälliges Passwort ohne leicht verwechselbare Zeichen", "a random password without easily confused characters"),
        ("VAULT_COPY", "legt einen Text in die Zwischenablage, an ihrem Verlauf vorbei, und nimmt ihn nach seconds wieder heraus (0 = nie)", "puts a text on the clipboard, bypassing its history, and removes it after seconds (0 = never)"),
        ("VAULT_COPY_CLEAR", "nimmt ihn sofort heraus, wenn er noch darin liegt", "removes it now if it is still there"),
        ("VAULT_IDLE_SECONDS", "so lange hat niemand Maus oder Tastatur dieses Rechners benutzt, zum Sperren nach einer Pause; -1 = nicht zu erfahren (Linux)", "how long nobody has used the mouse or keyboard of this computer, for locking after a break; -1 = unknown (Linux)"),
    ],
    meldungen: [
        ("falsches Passwort", "wrong password"),
        ("das Passwort darf nicht leer sein", "the password must not be empty"),
        ("die Datei ist beschaedigt oder veraendert", "the file is damaged or has been changed"),
        ("die Datei gehoert zu einem anderen Tresor", "the file belongs to another vault"),
        ("das ist keine Tresor-Datei", "this is not a vault file"),
        ("die Datei stammt von einer neueren Fassung dieses Moduls", "the file comes from a newer version of this module"),
        ("'{}' laesst sich nicht lesen ({})", "cannot read '{}' ({})"),
        ("'{}' laesst sich nicht schreiben ({})", "cannot write '{}' ({})"),
        ("der Inhalt ist kein Text -- VAULT_DECRYPT_FILE holt ihn als Datei", "the content is not text -- VAULT_DECRYPT_FILE gets it as a file"),
        ("memory_mb muss zwischen 8 und {} liegen, nicht {}", "memory_mb must be between 8 and {}, not {}"),
        ("passes muss zwischen 1 und {} liegen, nicht {}", "passes must be between 1 and {}, not {}"),
        ("length muss zwischen 8 und 128 liegen, nicht {}", "length must be between 8 and 128, not {}"),
        ("seconds muss zwischen 0 und 3600 liegen, nicht {}", "seconds must be between 0 and 3600, not {}"),
        ("die Zwischenablage ist nicht erreichbar ({})", "the clipboard cannot be reached ({})"),
        ("das System liefert keinen Zufall ({})", "the system provides no randomness ({})"),
        ("der Schluessel laesst sich nicht ableiten ({})", "the key cannot be derived ({})"),
    ]);
