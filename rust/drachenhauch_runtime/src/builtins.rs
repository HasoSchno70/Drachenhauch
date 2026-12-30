//! Die reinen Builtins: alles, was ohne VM- und Fensterzustand auskommt
//! (Text, Zahlen, Felder, Dateien, JSON, Zeit, Zufall ...). Was Zustand
//! braucht, steht in den `try_*`-Familien der VM (`vm_*.rs`); die letzte
//! Familie ruft hier herein (`Vm::familie_rufen`).

use zeroize::Zeroizing;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Seek, Write};
use std::rc::Rc;

use crate::tiled::{TiledLayer, TiledMap, TiledObject};
// Die Argument-Regeln stehen in argument.rs -- bis Pruefrunde 2 hiessen sie
// hier need_int_an & Co. (eigene Kopien mit `&a[i]`; Bericht 2, G6).
use crate::argument::{a_boolean, a_int, a_int_gerundet, a_num, a_schalter, a_text};
use crate::value::{as_f64, is_num, value_eq, Cells, FileH, DhArray, DhFile, DhMap, Particle, ParticleSys, SaveHandle, SpriteObj, TweenObj, Value};

type R = Result<Value, String>;

fn err(msg: impl Into<String>) -> R {
    Err(msg.into())
}

/// Loest einen (relativen) Asset-Pfad auf. Existiert die Datei wie angegeben,
/// bleibt der Pfad unveraendert. Sonst werden fuehrende `../` (bzw. `..\`)
/// Schritt fuer Schritt abgestreift und erneut geprueft.
///
/// Hintergrund: Beim Standalone-Export werden Assets normalisiert ins Bundle
/// kopiert (`../assets/x` -> `<bundle>/assets/x`), waehrend der gebuendelte
/// Code weiterhin den Original-Pfad `../assets/x` verwendet und vom Exe-
/// Verzeichnis aus laeuft. Diese Aufloesung findet die gebuendelte Kopie. Im
/// Dev-Modus (Original existiert) bleibt alles unveraendert.
/// Nummer eines Tilesets pruefen -- EINE Stelle fuer TILED_TILESET_TILES,
/// _IMAGE und _FIRSTGID. Bis 2026.54 lieferte _TILES bei -5 still Tileset 0
/// und bei 99 still 0, _FIRSTGID meldete ohne Nummer (Bericht 2, C8).
fn tileset_nr(anzahl: usize, v: &Value, fn_: &str) -> Result<usize, String> {
    let i = need_int(v, fn_)?;
    if i < 0 || i as usize >= anzahl {
        return Err(crate::argument::index_ausserhalb(fn_, "Index", i, anzahl as usize));
    }
    Ok(i as usize)
}

pub fn resolve_asset_path(p: &str) -> String {
    if p.is_empty() || std::path::Path::new(p).exists() {
        return p.to_string();
    }
    let mut rest = p;
    while let Some(t) = rest.strip_prefix("../").or_else(|| rest.strip_prefix("..\\")) {
        if std::path::Path::new(t).exists() {
            return t.to_string();
        }
        rest = t;
    }
    p.to_string()
}

/// Gibt es die Datei? Sonst eine Meldung, die den ORT nennt.
///
/// Ein Programm laeuft im Verzeichnis seiner Quelle (dhrt wechselt dorthin),
/// und genau da sucht jeder relative Pfad -- wer aus einem anderen Ordner
/// startet, sucht den Fehler sonst in der Datei statt im Pfad. Die Lader von
/// Bild, Klang, Sample und Musik teilen sich den Satz: die Bibliotheken
/// darunter melden sonst jede etwas anderes, von "os error 2" bis
/// `IoError(Os { .. })`.
pub fn datei_da(pfad: &str, befehl: &str) -> Result<(), String> {
    if std::path::Path::new(pfad).is_file() { return Ok(()); }
    let ort = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
    Err(format!("{}: Datei '{}' nicht gefunden (gesucht relativ zu {})", befehl, pfad, ort))
}

/// Ein Dateifehler mit Pfad: fehlt die Datei, derselbe Satz wie `datei_da`
/// (mit dem Ort, an dem gesucht wurde), sonst der Grund des Systems hinter
/// dem Pfad. Bis 2026.53 meldete COPYFILE nur "Das System kann die
/// angegebene Datei nicht finden. (os error 2)" -- welche, stand nirgends.
pub fn datei_fehler(befehl: &str, pfad: &str, e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        if let Err(m) = datei_da(pfad, befehl) { return m; }
    }
    format!("{}: '{}': {}", befehl, pfad, e)
}

/// Wie `datei_fehler`, fuer ein Verzeichnis.
pub fn ordner_fehler(befehl: &str, pfad: &str, e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound && !std::path::Path::new(pfad).exists() {
        let ort = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
        return format!("{}: Verzeichnis '{}' nicht gefunden (gesucht relativ zu {})", befehl, pfad, ort);
    }
    format!("{}: '{}': {}", befehl, pfad, e)
}

/// Der EINE Weg, mit dem ein Befehl eine Datei liest: der Pfad wie bei allen
/// (`resolve_asset_path` -- `../assets/x` findet im exportierten Buendel
/// `assets/x`), der Fehler wie bei allen (`datei_fehler`). Bis 2026.54 gingen
/// acht Lader am Pfad-Helfer vorbei (ein Programm brach erst nach `--export`
/// ab), und "Datei fehlt" hatte neun Wortlaute (Bericht 2, C1, C2).
pub fn datei_lesen(pfad: &str, befehl: &str) -> Result<Vec<u8>, String> {
    let gefunden = resolve_asset_path(pfad);
    std::fs::read(&gefunden).map_err(|e| datei_fehler(befehl, pfad, &e))
}

/// Wie `datei_lesen`, als offene Datei (zum Lesen in Stuecken).
pub fn datei_oeffnen(pfad: &str, befehl: &str) -> Result<std::fs::File, String> {
    let gefunden = resolve_asset_path(pfad);
    std::fs::File::open(&gefunden).map_err(|e| datei_fehler(befehl, pfad, &e))
}

/// Warum sich eine Datei, die es gibt, nicht als Bild lesen liess. raylib
/// sagt nur "image data is null, either the file doesnt exist or the image
/// type is unsupported" -- ohne Dateinamen, und "doesnt exist" fuehrt in
/// die Irre (gefunden mit dem Buch "Kleine Wunder", Kapitel 23: drei kaputte
/// Dateien in einer Diaschau gaben drei gleiche Zeilen).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub fn bild_unlesbar(pfad: &str, befehl: &str) -> String {
    use std::io::Read;
    let laenge = std::fs::metadata(pfad).map(|m| m.len()).unwrap_or(0);
    let mut kopf = [0u8; 8];
    let n = std::fs::File::open(pfad).and_then(|mut f| f.read(&mut kopf)).unwrap_or(0);
    bild_unlesbar_aus(pfad, befehl, laenge, &kopf[..n])
}

#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
fn bild_unlesbar_aus(pfad: &str, befehl: &str, laenge: u64, kopf: &[u8]) -> String {
    if laenge == 0 {
        return format!("{}: '{}' ist leer (0 Byte)", befehl, pfad);
    }
    let art = if kopf.starts_with(b"\x89PNG") { Some("PNG") }
        else if kopf.starts_with(&[0xFF, 0xD8]) { Some("JPG") }
        else if kopf.starts_with(b"GIF8") { Some("GIF") }
        else if kopf.starts_with(b"BM") { Some("BMP") }
        else if kopf.starts_with(b"qoif") { Some("QOI") }
        else if kopf.len() >= 4 && &kopf[..4] == b"RIFF" { Some("WebP") }
        else if kopf.starts_with(b"II*\0") || kopf.starts_with(b"MM\0*") { Some("TIFF") }
        else { None };
    match art {
        Some(a) => format!("{}: '{}' beginnt wie ein {}-Bild, ist aber beschaedigt oder unvollstaendig ({} Byte)",
                           befehl, pfad, a, laenge),
        None => format!("{}: '{}' ist kein Bild, das sich lesen laesst -- gelesen werden PNG, JPG, BMP, GIF, QOI, WebP und TIFF",
                        befehl, pfad),
    }
}

// --- PRNG fuer RND/RANDOMIZE: xorshift64, ohne RANDOMIZE(seed) zeitbasiert
// geseedet -- Laeufe sind dann bewusst nicht reproduzierbar.
thread_local! {
    static RNG: std::cell::Cell<u64> = std::cell::Cell::new(seed_from_time());
    /// Das zuletzt mit MODULE_EVENT_NEXT geholte Ereignis (Art, Daten).
    static EREIGNIS: std::cell::RefCell<(String, String)> = std::cell::RefCell::new((String::new(), String::new()));
}
fn seed_from_time() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x2545F4914F6CDD1D) | 1
}

/// Startzeitpunkt des Programms fuer MILLIS/TIMER.
///
/// Bewusst `Instant` und nicht die Uhrzeit des Rechners: eine monotone Uhr
/// laeuft gleichmaessig weiter, auch wenn die Systemzeit springt (Zeitumstellung,
/// NTP-Korrektur). Sonst koennte eine Zeitmessung mitten im Programm um eine
/// Stunde springen -- oder negativ werden.
///
/// Fuer Datum und Uhrzeit ist `ZEIT_JETZT()` (Modul `zeit`) zustaendig.
fn programmstart() -> std::time::Instant {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    *START.get_or_init(std::time::Instant::now)
}

/// Setzt die Uhr fuer MILLIS/TIMER auf jetzt. Einmal beim Programmstart
/// aufrufen -- sonst begaenne sie erst beim ersten MILLIS-Aufruf, und ein
/// Programm, das nach dem Laden von Bildern misst, faenge nicht bei 0 an.
pub fn uhr_starten() { let _ = programmstart(); }

/// Argumente, die dem DH-PROGRAMM gehoeren (nicht der Runtime) -- Quelle fuer
/// `ARGC()`/`ARG$(n)`.
///
/// Wird von `main.rs` genau einmal beim Start gesetzt; wer nie setzt (Tests,
/// eingebettete Nutzung), bekommt eine leere Liste statt eines Fehlers.
/// `OnceLock` statt `thread_local`, weil die Argumente prozessweit gelten und
/// sich nach dem Start nicht mehr aendern.
static PROGRAMM_ARGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Einmal beim Start aufrufen. Ein zweiter Aufruf ist wirkungslos (kein Panic) --
/// so kann ein zweiter Einstiegspunkt sie gefahrlos ebenfalls setzen wollen.
pub fn set_programm_args(args: Vec<String>) { let _ = PROGRAMM_ARGS.set(args); }

/// Geht die Standardausgabe in ein Terminal (nicht in eine Datei, eine Pipe,
/// die IDE)?
pub fn ausgabe_ist_terminal() -> bool {
    use std::io::IsTerminal;
    std::io::stdout().is_terminal()
}

/// Spalten des Terminals der Standardausgabe; 0, wenn sie in keines geht oder
/// die Breite sich nicht erfragen laesst.
pub fn terminal_breite() -> i64 {
    if !ausgabe_ist_terminal() { return 0; }
    if let Some(b) = terminal_breite_system() { return b; }
    std::env::var("COLUMNS").ok().and_then(|s| s.trim().parse::<i64>().ok()).filter(|&b| b > 0).unwrap_or(0)
}

#[cfg(windows)]
fn terminal_breite_system() -> Option<i64> {
    use windows::Win32::System::Console::{GetConsoleScreenBufferInfo, GetStdHandle, CONSOLE_SCREEN_BUFFER_INFO, STD_OUTPUT_HANDLE};
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE).ok()?;
        let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
        GetConsoleScreenBufferInfo(h, &mut info).ok()?;
        let b = (info.srWindow.Right - info.srWindow.Left + 1) as i64;
        if b > 0 { Some(b) } else { None }
    }
}

#[cfg(all(unix, not(target_os = "emscripten")))]
fn terminal_breite_system() -> Option<i64> {
    #[repr(C)]
    struct Winsize { zeilen: u16, spalten: u16, x: u16, y: u16 }
    extern "C" { fn ioctl(fd: i32, anfrage: std::os::raw::c_ulong, ...) -> i32; }
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    const TIOCGWINSZ: std::os::raw::c_ulong = 0x4008_7468;
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "freebsd")))]
    const TIOCGWINSZ: std::os::raw::c_ulong = 0x5413;
    let mut w = Winsize { zeilen: 0, spalten: 0, x: 0, y: 0 };
    let r = unsafe { ioctl(1, TIOCGWINSZ, &mut w as *mut Winsize) };
    if r == 0 && w.spalten > 0 { Some(w.spalten as i64) } else { None }
}

#[cfg(not(any(windows, all(unix, not(target_os = "emscripten")))))]
fn terminal_breite_system() -> Option<i64> { None }

/// Der Ort, von dem aus das Programm aufgerufen wurde: `DHRT_START_DIR`
/// (setzen `dhrt run` und die exportierte Exe vor dem Ordnerwechsel), sonst
/// das Arbeitsverzeichnis.
pub fn startort() -> Result<String, String> {
    Ok(crate::umgebung::start_ordner().to_string_lossy().into_owned())
}

/// Ein Argument als Pfad vom Aufrufort aus: absolut (auch mit Wurzel ohne
/// Laufwerk) bleibt, leer und `-` (Standardeingabe) bleiben, sonst steht der
/// Startort davor.
pub fn arg_pfad(arg: &str, start: &str) -> String {
    let p = std::path::Path::new(arg);
    if arg.is_empty() || arg == "-" || p.is_absolute() || p.has_root() { return arg.to_string(); }
    std::path::Path::new(start).join(p).to_string_lossy().into_owned()
}

/// Die .dh-Datei, die gerade laeuft.
///
/// `TASK_START` startet einen Kindprozess `dhrt call <datei> <funktion>` --
/// dafuer muss das Programm wissen, aus welcher Datei es selbst stammt. Die
/// Programm-Argumente (oben) helfen nicht: sie enthalten nur, was nach `--`
/// steht.
static QUELLDATEI: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn set_quelldatei(pfad: String) { let _ = QUELLDATEI.set(pfad); }

pub fn quelldatei() -> Option<&'static String> { QUELLDATEI.get() }

fn programm_args() -> &'static [String] {
    PROGRAMM_ARGS.get().map(|v| v.as_slice()).unwrap_or(&[])
}

fn seit_start() -> std::time::Duration { programmstart().elapsed() }

/// Die Wanduhr seit dem Programmstart in ms (fuer die Spieluhr).
pub(crate) fn seit_start_ms() -> f64 { seit_start().as_secs_f64() * 1000.0 }
/// Eine Zufallszahl 0..1 aus der Quelle von RND -- auch fuer das Rauschen
/// des Tons, damit RANDOMIZE dort wirkt (Bericht 2, G6).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub(crate) fn zufall_0_1() -> f64 { (next_rand() >> 11) as f64 / (1u64 << 53) as f64 }

fn next_rand() -> u64 {
    RNG.with(|s| {
        let mut x = s.get();
        if x == 0 { x = 0x9E3779B97F4A7C15; }
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        s.set(x);
        x
    })
}

/// Lokale Datum/Uhrzeit als (Jahr, Monat, Tag, Stunde, Minute, Sekunde) fuer
/// TIME$/DATE$/ZEIT_JETZT. Auf Windows liefert `GetLocalTime` die Felder direkt
/// (inkl. Zeitzone), sonst `localtime_r` (unten).
#[cfg(windows)]
pub(crate) fn local_datetime() -> (i64, i64, i64, i64, i64, i64) {
    #[repr(C)]
    struct SystemTimeW {
        w_year: u16, w_month: u16, w_day_of_week: u16, w_day: u16,
        w_hour: u16, w_minute: u16, w_second: u16, w_milliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTimeW);
    }
    unsafe {
        let mut st: SystemTimeW = std::mem::zeroed();
        GetLocalTime(&mut st);
        (st.w_year as i64, st.w_month as i64, st.w_day as i64,
         st.w_hour as i64, st.w_minute as i64, st.w_second as i64)
    }
}

/// Versatz der Ortszeit zu UTC in Sekunden fuer einen UTC-Zeitpunkt (Sekunden
/// seit 1970) -- samt der Sommerzeit an GENAU diesem Tag, damit ein Zeitstempel
/// aus dem Winter auch im Sommer richtig umgerechnet wird. Fuer `ZEIT_PARSE`
/// mit Zeitzone (zeit.rs). Windows rechnet ueber die Zonenregeln des Systems.
#[cfg(windows)]
pub(crate) fn lokaler_versatz(utc: i64) -> i64 {
    #[repr(C)]
    struct SystemTimeW {
        w_year: u16, w_month: u16, w_day_of_week: u16, w_day: u16,
        w_hour: u16, w_minute: u16, w_second: u16, w_milliseconds: u16,
    }
    extern "system" {
        fn SystemTimeToTzSpecificLocalTime(tz: *const std::ffi::c_void,
            u: *const SystemTimeW, l: *mut SystemTimeW) -> i32;
    }
    let (j, mo, d, h, mi, s) = crate::zeit::in_teile(utc);
    if !(1601..=30827).contains(&j) { return 0; }
    let u = SystemTimeW { w_year: j as u16, w_month: mo as u16, w_day_of_week: 0,
        w_day: d as u16, w_hour: h as u16, w_minute: mi as u16, w_second: s as u16,
        w_milliseconds: 0 };
    unsafe {
        let mut l: SystemTimeW = std::mem::zeroed();
        if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l) == 0 { return 0; }
        crate::zeit::aus_teilen(l.w_year as i64, l.w_month as i64, l.w_day as i64,
            l.w_hour as i64, l.w_minute as i64, l.w_second as i64) - utc
    }
}

/// Ausserhalb von Windows: die Ortszeit aus der C-Bibliothek (`localtime_r`),
/// unter Linux und macOS samt Zonenregeln aus `TZ` bzw. `/etc/localtime`, im
/// Browser (emscripten) aus JavaScripts `Date`. Bis 2026.31 war die "Ortszeit"
/// dort schlicht UTC: `DATE$`/`TIME$`/`ZEIT_JETZT` gingen in Berlin im Sommer
/// zwei Stunden nach, und `ZEIT_PARSE("...Z")` rechnete nicht um.
///
/// `struct tm` ist unter glibc, macOS und musl gleich aufgebaut: neun `int`,
/// dann `tm_gmtoff` (Sekunden oestlich von UTC, samt Sommerzeit) und
/// `tm_zone`. Der Versatz kommt aus `tm_gmtoff` -- dieselbe Quelle wie die
/// Felder, also passen Uhr und Umrechnung zusammen.
#[cfg(not(windows))]
mod ortszeit_c {
    use std::os::raw::{c_char, c_int, c_long};
    #[repr(C)]
    struct Tm {
        sec: c_int, min: c_int, hour: c_int, mday: c_int, mon: c_int, year: c_int,
        wday: c_int, yday: c_int, isdst: c_int, gmtoff: c_long, zone: *const c_char,
    }
    extern "C" {
        fn localtime_r(t: *const i64, ergebnis: *mut Tm) -> *mut Tm;
        fn tzset();
    }
    static TZ: std::sync::Once = std::sync::Once::new();

    /// (Jahr, Monat, Tag, Stunde, Minute, Sekunde, Versatz) fuer einen
    /// UTC-Zeitpunkt; `None`, wenn die C-Bibliothek ihn nicht darstellen kann.
    pub(crate) fn lokal(utc: i64) -> Option<(i64, i64, i64, i64, i64, i64, i64)> {
        // POSIX verlangt von localtime_r nicht, TZ zu lesen -- tzset tut es.
        TZ.call_once(|| unsafe { tzset() });
        unsafe {
            let mut tm: Tm = std::mem::zeroed();
            if localtime_r(&utc, &mut tm).is_null() { return None; }
            Some((tm.year as i64 + 1900, tm.mon as i64 + 1, tm.mday as i64,
                  tm.hour as i64, tm.min as i64, tm.sec as i64, tm.gmtoff as i64))
        }
    }
}

#[cfg(not(windows))]
pub(crate) fn lokaler_versatz(utc: i64) -> i64 {
    ortszeit_c::lokal(utc).map(|t| t.6).unwrap_or(0)
}

#[cfg(not(windows))]
pub(crate) fn local_datetime() -> (i64, i64, i64, i64, i64, i64) {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    if let Some((j, mo, d, h, mi, s, _)) = ortszeit_c::lokal(secs) {
        return (j, mo, d, h, mi, s);
    }
    crate::zeit::in_teile(secs)
}

fn need_str<'a>(v: &'a Value, fn_: &str) -> Result<&'a str, String> {
    crate::argument::text(v, fn_, None)
}

// Die Argument-Leser mit der Stelle in der Meldung ("(Arg 2)") sind die
// aus argument.rs (`a_int`, `a_text` ...), wie in den try_*-Familien. Bis
// 2026.54 liessen die rund 830 Aufrufe der reinen Familie sie weg (Bericht
// 2, C4), bis Pruefrunde 2 hatten sie hier eigene Kopien (G6).

/// Byte-Stelle des Zeichens Nummer `n` (ab 0); hinter dem Ende das Ende.
///
/// Fuer LEFT$/RIGHT$/MID$/INSTR: die zaehlen in ZEICHEN, und bis 2026-09-24
/// legte jeder Aufruf dafuer den ganzen Text als `Vec<char>` an -- ein
/// `MID$(s, 5, 1)` auf 200 000 Zeichen kostete so 90 Mikrosekunden. Jetzt
/// laeuft die Suche nur bis zur gefragten Stelle.
fn zeichen_stelle(s: &str, n: usize) -> usize {
    // Steht davor nur ASCII (der Normalfall), ist die Byte-Stelle die
    // Zeichenstelle -- `is_ascii` prueft wortweise statt Zeichen fuer Zeichen.
    // Gemessen: 28000 x MID$ in einem Text aus 200000 Zeichen 700 ms -> 23 ms;
    // die Schleife je Zeichen schwankte zudem um den Faktor 1,6 mit der Lage
    // des Codes (M2, 2026-09-25).
    // Ein grosser Text mit Index (textindex.rs) weiss die Stelle sofort.
    if let Some(b) = crate::textindex::stelle(s, n) { return b.unwrap_or(s.len()); }
    let k = n.min(s.len());
    if s.as_bytes()[..k].is_ascii() {
        return k;
    }
    s.char_indices().nth(n).map_or(s.len(), |(b, _)| b)
}

/// Einen grossen Text fuer den Zeichenindex anmelden (MID$, INSTR, LEN ...):
/// fragt man ihn zum zweiten Mal hintereinander, bekommt er einen.
fn text_anmelden(v: &Value) {
    if let Value::Str(rc) = v { crate::textindex::anmelden(rc); }
}

/// Zeichen vor der Byte-Stelle `byte` -- mit Index sofort, sonst `sonst`.
fn zeichen_vor(s: &str, byte: usize, sonst: impl FnOnce() -> usize) -> usize {
    crate::textindex::zeichen_vor(s, byte).unwrap_or_else(sonst)
}

/// Woerter eines Bezeichners fuer CAMEL$/SNAKE$/PASCAL$: getrennt an Leerraum,
/// `_`, `-` und `.`, am Wechsel von klein (oder Ziffer) auf gross und vor dem
/// letzten Grossbuchstaben einer Abkuerzung ("HTTPServer" -> HTTP, Server).
fn woerter_fuer_bezeichner(s: &str) -> Vec<String> {
    let mut woerter = Vec::new();
    let mut akt = String::new();
    let z: Vec<char> = s.chars().collect();
    for (i, &c) in z.iter().enumerate() {
        if c.is_whitespace() || c == '_' || c == '-' || c == '.' {
            if !akt.is_empty() { woerter.push(std::mem::take(&mut akt)); }
            continue;
        }
        if c.is_uppercase() && !akt.is_empty() {
            let vorher = z[i - 1];
            let danach_klein = z.get(i + 1).is_some_and(|n| n.is_lowercase());
            if vorher.is_lowercase() || vorher.is_ascii_digit() || (vorher.is_uppercase() && danach_klein) {
                woerter.push(std::mem::take(&mut akt));
            }
        }
        akt.push(c);
    }
    if !akt.is_empty() { woerter.push(akt); }
    woerter
}

/// Erstes `links` ab Byte-Stelle `ab` und das naechste `rechts` danach:
/// (Anfang, Ende) des Stuecks dazwischen als Byte-Stellen.
fn zwischen(s: &str, ab: usize, links: &str, rechts: &str) -> Option<(usize, usize)> {
    let von = ab + s.get(ab..)?.find(links)? + links.len();
    let bis = von + s[von..].find(rechts)?;
    Some((von, bis))
}

/// Zeichenzahl eines Textes -- bei reinem ASCII die Bytezahl, ohne Zaehlen.
fn zeichen_zahl(s: &str) -> usize {
    if let Some(z) = crate::textindex::zahl(s) { return z; }
    if s.is_ascii() { s.len() } else { s.chars().count() }
}

/// Byte-Stelle des n-ten Zeichens; genau am Ende die Laenge, dahinter None.
fn zeichen_stelle_genau(s: &str, n: usize) -> Option<usize> {
    if let Some(r) = crate::textindex::stelle(s, n) { return r; }
    if n <= s.len() && s.as_bytes()[..n].is_ascii() {
        return Some(n);
    }
    match s.char_indices().nth(n) {
        Some((b, _)) => Some(b),
        None if zeichen_zahl(s) == n => Some(s.len()),
        None => None,
    }
}

fn need_int(v: &Value, fn_: &str) -> Result<i64, String> {
    // Ein Text, wo eine Zahl steht, ist fast immer einer von drei Faellen
    // (Dateiname, Taste, Hex-Farbe) -- der Satz dazu steht in umstieg.rs.
    crate::argument::int(v, fn_, None)
}

/// Eine Kommazahl ohne Nachkommastellen als INTEGER -- dieselbe Regel wie
/// eine Zuweisung an eine INTEGER-Variable. `/` liefert immer FLOAT (seit
/// 2026-09-24); `GUI_WINDOW("...", BREITE / 2 - 170, ...)` brach deshalb mit
/// "erwartet INTEGER" ab, obwohl `x = BREITE / 2` ging (Web-Runde 2026-10-13).
pub(crate) fn glatt_int(f: f64) -> Option<i64> {
    if f.is_finite() && f.fract() == 0.0 && f.abs() < 9.0e15 { Some(f as i64) } else { None }
}
pub(crate) const KEIN_GANZ_HINWEIS: &str = " -- keine ganze Zahl; INT(x) schneidet ab, ROUND(x) rundet, \\ teilt ganzzahlig";

/// Wie `need_int`, nimmt aber auch eine Kommazahl und rundet sie.
///
/// Fuer Groessen, Dauern und Stueckzahlen, die im Programm typischerweise
/// AUSGERECHNET werden (`dt * 1000.0`, `2.5 * skala`). Dort ein INTEGER zu
/// verlangen zwingt den Aufrufer zu einem `INT(...)` um jeden Ausdruck --
/// und wer es vergisst, bekommt einen Typfehler fuer etwas, das rechnerisch
/// voellig in Ordnung ist.
/// Die Bildzeit in Millisekunden fuer PARTICLE_/SPRITE_/ANIM_FSM_UPDATE.
/// `DELTA()` liefert SEKUNDEN -- `PARTICLE_UPDATE(p, DELTA())` wurde zu 0 ms
/// gerundet, und die Partikel alterten nie, ohne Meldung (Dogfooding
/// 2026-10-10). Eine Kommazahl zwischen 0 und 1 ist darum ein Fehler mit dem
/// richtigen Aufruf; sonst gerundet wie bisher, auch 16.7.
fn dt_ms(v: &Value, fn_: &str) -> Result<f64, String> {
    if let Value::Float(f) = v {
        if *f > 0.0 && *f < 1.0 {
            return Err(format!("{}: {} ms ist weniger als eine Millisekunde -- dt_ms zaehlt Millisekunden, DELTA() liefert Sekunden: DELTA() * 1000 (oder {}_STEP mit Sekunden)", fn_, f, fn_.trim_end_matches("_UPDATE")));
        }
    }
    // Mit Komma: der Bruchteil wartet im Objekt auf den naechsten Schritt
    // (`update_f`); bis 2026.54 wurde auf ganze ms gerundet (Bericht 2, B1).
    crate::argument::ms(v, fn_, None)
}

/// Der Schritt eines Bildes in SEKUNDEN (wie DELTA()) -- EIN Leser fuer alle
/// Sekunden-Schritte (PHYS2D/3D_STEP, CHAR_UPDATE, CHART_UPDATE,
/// SPRITE/PARTICLE/ANIM_FSM_STEP). Eine Zahl ab 1 ist fast sicher eine Angabe
/// in Millisekunden -- ausser es ist genau das zuletzt gelieferte DELTA():
/// ein Bild, das hing (Fenster gezogen, Rechner beschaeftigt), dauert auch
/// einmal zwei Sekunden, und `CHART_UPDATE(c, DELTA())` darf dann nicht
/// abbrechen. Bis 2026.54 hatte jeder Befehl seine eigene Grenze (Physik ab
/// 1.0, die Figur erst ueber 1.0, das Diagramm gar keine), Bericht 2, B2.
fn bild_schritt_s(v: &Value, fn_: &str) -> Result<f64, String> {
    let dt = need_num(v, fn_)?;
    if !(dt >= 0.0) || !dt.is_finite() { return Err(format!("{}: dt muss eine Zahl >= 0 sein (Sekunden), erhalten {}", fn_, v.fmt())); }
    if dt >= 1.0 && dt.to_bits() != ZULETZT_DELTA.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(format!("{}: dt {} ist in Sekunden gemeint (DELTA() liefert Sekunden) -- fuer Millisekunden durch 1000 teilen", fn_, dt));
    }
    Ok(dt)
}

/// Das zuletzt von DELTA() gelieferte Bild (als f64-Bits), fuer
/// `bild_schritt_s`.
static ZULETZT_DELTA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub(crate) fn delta_geliefert(d: f64) -> f64 {
    ZULETZT_DELTA.store(d.to_bits(), std::sync::atomic::Ordering::Relaxed);
    d
}

/// Der Schritt einer Physik-Welt in SEKUNDEN (wie DELTA()) -- das
/// Gegenstueck zu `dt_ms`. Eine Zahl ab 1 ist fast sicher eine Angabe in
/// Millisekunden (PHYS2D_STEP(w, 16)); bis 2026.53 wurde sie still auf
/// 0,05 s geklemmt, und die Welt lief dreimal zu langsam.
#[cfg_attr(not(feature = "physik"), allow(dead_code))]
fn physik_dt(v: &Value, fn_: &str) -> Result<f64, String> { bild_schritt_s(v, fn_) }

fn need_num(v: &Value, fn_: &str) -> Result<f64, String> {
    crate::argument::num(v, fn_, None)
}

/// NUMFMT$: grosse Zahlen kurz+lesbar formatieren (Idle-/Incremental-Game-
/// Stil: 1234567 -> "1.23M"). Unterhalb 1000 kein Suffix. Ab 10^36 (jenseits
/// des benannten Suffix-Bereichs) faellt es auf wissenschaftliche Notation
/// zurueck, statt sich unbenannte Namen auszudenken.
const NUMFMT_SUFFIXES: &[&str] = &["", "K", "M", "B", "T", "Qa", "Qi", "Sx", "Sp", "Oc", "No", "Dc"];

pub(crate) fn numfmt(n: f64, decimals: i64) -> String {
    let dec = decimals.clamp(0, 15) as usize;
    if n.is_nan() { return "NaN".to_string(); }
    if n.is_infinite() { return if n > 0.0 { "Inf".to_string() } else { "-Inf".to_string() }; }
    let sign = if n < 0.0 { "-" } else { "" };
    let mag = n.abs();
    if mag < 1000.0 {
        return format!("{}{:.*}", sign, dec, mag);
    }
    let raw_tier = (mag.log10() / 3.0).floor() as i64;
    if raw_tier < 0 || raw_tier as usize >= NUMFMT_SUFFIXES.len() {
        // Jenseits Dc (10^33) oder rechnerisch entartet -> wissenschaftlich.
        return format!("{}{:.*e}", sign, dec, mag);
    }
    let mut tier = raw_tier as usize;
    let round_to = |v: f64, d: usize| { let f = 10f64.powi(d as i32); (v * f).round() / f };
    let mut scaled = round_to(mag / 10f64.powi((tier * 3) as i32), dec);
    // Rundungs-Ueberlauf: z.B. 999999 (=999.999K) rundet bei dec=2 auf
    // "1000.00K" statt "1.00M" -- muss am GERUNDETEN Wert geprueft werden
    // (999.999 selbst ist < 1000, aber rundet ueber die Grenze). Tier bei
    // Bedarf um eins hochsetzen und mit dem neuen Faktor neu runden.
    if scaled >= 1000.0 && tier + 1 < NUMFMT_SUFFIXES.len() {
        tier += 1;
        scaled = round_to(mag / 10f64.powi((tier * 3) as i32), dec);
    }
    format!("{}{:.*}{}", sign, dec, scaled, NUMFMT_SUFFIXES[tier])
}

/// Validiert + liefert ein 1D-ARRAY OF INTEGER/FLOAT fuer die Array-Aggregat-
/// Builtins (ARRAY_SUM/AVG/MIN/MAX) -- eine gemeinsame Pruefung statt vier
/// fast identischer Kopien, die frueher leicht divergierten (ARRAY_SUM prüfte
/// z.B. ueber die Cells-Variante statt `element_type`). Leere Arrays werden
/// hier NICHT abgelehnt -- ARRAY_SUM erlaubt sie (Summe 0), AVG/MIN/MAX prüfen
/// das selbst mit ihrer je eigenen "Array ist leer"-Meldung.
fn numeric_1d_array<'a>(v: &'a Value, fn_: &str) -> Result<std::cell::Ref<'a, DhArray>, String> {
    let arr = match v {
        Value::Array(arr) => arr.borrow(),
        _ => return Err(crate::argument::erwartet(fn_, "ARRAY", None, v)),
    };
    if arr.dims.len() != 1 { return Err(format!("{}: nur 1D-Arrays", fn_)); }
    // Ein leeres Feld ohne Elementtyp -- etwa aus einer Comprehension, deren
    // WHERE nichts durchliess -- ist kein Typfehler: Es meldet sich danach
    // mit "Array ist leer", das sagt, was los ist (Buch "Kleine Wunder",
    // Kapitel 22: ein vertippter Monat).
    let leer_ohne_typ = arr.cells.len() == 0 && arr.element_type == "any";
    if !matches!(arr.element_type.as_str(), "integer" | "float") && !leer_ohne_typ {
        return Err(format!("{}: nur ARRAY OF INTEGER/FLOAT", fn_));
    }
    Ok(arr)
}

/// Nach Wachsen/Schrumpfen eines 1D-Feldes: dims = [Laenge], strides = [1].
/// An Ort und Stelle -- vorher legte jeder ARRAY_PUSH/POP zwei neue Vecs an.
fn laenge_setzen(b: &mut DhArray) -> i64 {
    let n = b.cells.len() as i64;
    b.dims.clear();
    b.dims.push(n);
    b.strides.clear();
    b.strides.push(1);
    n
}

fn type_default(t: &str) -> Value {
    match t {
        "integer" => Value::Int(0),
        "float" => Value::Float(0.0),
        "string" => Value::str_rc(""),
        "boolean" => Value::Bool(false),
        _ => Value::Nil,
    }
}

/// Parst einen String robust zu INTEGER (ganzzahlig, kein '.'/'e') oder FLOAT,
/// sonst None. Basis fuer ISNUMERIC (.is_some()) und TRYVAL (.unwrap_or(default)).
/// Ist der GANZE Text eine Zahl (ISNUMERIC, TRYVAL)? Dieselben Schreibweisen
/// wie VAL -- auch `&HFF`, `&O17`, `&B101`, `0x`, `0b` --, aber keine
/// "inf"/"NaN" (Rusts f64-Leser nahm sie bis 2026.53 an, VAL nicht).
/// Ist der GANZE Text eine Zahl -- fuer INPUT (vm_helfer::coerce_input).
pub(crate) fn zahl_ganz_lesen(s: &str) -> Option<Value> { parse_number(s) }

fn parse_number(s: &str) -> Option<Value> {
    let t = s.trim();
    if t.is_empty() { return None; }
    let (neg, rest) = match t.as_bytes()[0] { b'-' => (true, &t[1..]), b'+' => (false, &t[1..]), _ => (false, t) };
    let klein = rest.to_ascii_lowercase();
    for (vor, basis) in [("&h", 16), ("0x", 16), ("&o", 8), ("&b", 2), ("0b", 2)] {
        if let Some(z) = klein.strip_prefix(vor) {
            return ziffern_muster(z, basis).map(|n| Value::Int(if neg { n.wrapping_neg() } else { n }));
        }
    }
    if !t.contains('.') && !t.contains('e') && !t.contains('E') {
        if let Ok(i) = t.parse::<i64>() { return Some(Value::Int(i)); }
    }
    if rest.chars().any(|c| c.is_alphabetic() && c != 'e' && c != 'E') { return None; }
    t.parse::<f64>().ok().filter(|f| f.is_finite()).map(Value::Float)
}

/// Element-Coercion fuer Array-Schreibzugriffe (ARRAY_FILL/PUSH/INSERT/REDIM)
/// -- dieselbe `coerce` wie die VM. Bis 2026.53 eine eigene Kopie: sie liess
/// `ARRAY_PUSH(a, 1e19)` still auf i64::MAX saettigen und nahm eine Zahl in
/// ein ARRAY OF GELD.
fn coerce_elem(value: Value, target: &str, ctx: &str) -> R {
    crate::vm::coerce(value, target, ctx)
}

/// STR$-Semantik (`_b_str`). `pub(crate)`, damit `EPRINT` (vm.rs `try_os`)
/// seinen Wert genauso stringifiziert wie `PRINT`/`STR$`.
pub(crate) fn str_of(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => {
            if f.is_finite() && f.fract() == 0.0 {
                format!("{:.1}", f)
            } else {
                format!("{}", f)
            }
        }
        Value::Str(s) => s.to_string(),
        other => other.fmt(),
    }
}

// --- regex-Modul (REGEX_*) -------------------------------------------------
// Pattern-Cache (wie Python: 256 Eintraege, dann leeren). regex::Regex ist
// Clone (intern Arc) -> billig.
thread_local! {
    static RE_CACHE: RefCell<HashMap<String, regex::Regex>> = RefCell::new(HashMap::new());
}

/// Ein Muster uebersetzen (mit Cache). Die Meldung nennt den Befehl und das
/// GESCHRIEBENE Muster mit dem Grund in einer Zeile -- bis 2026.54 hiess sie
/// "Ungueltige Regex '^(?:()$': regex parse error: ..." ueber drei Zeilen,
/// ohne Befehl und mit dem intern verankerten Muster von REGEX_MATCH
/// (Bericht 2, C3).
fn regex_compile(pat: &str, fn_: &str) -> Result<regex::Regex, String> {
    regex_muster(pat, fn_, pat)
}

fn regex_muster(pat: &str, fn_: &str, geschrieben: &str) -> Result<regex::Regex, String> {
    RE_CACHE.with(|c| {
        if let Some(r) = c.borrow().get(pat) {
            return Ok(r.clone());
        }
        match regex::Regex::new(pat) {
            Ok(r) => {
                let mut m = c.borrow_mut();
                if m.len() >= 256 { m.clear(); }
                m.insert(pat.to_string(), r.clone());
                Ok(r)
            }
            Err(e) => {
                let roh = e.to_string();
                let grund = roh.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                let grund = grund.strip_prefix("error: ").unwrap_or(grund);
                Err(format!("{}: ungueltiges Muster '{}' -- {}", fn_, geschrieben, grund))
            }
        }
    })
}

/// Uebersetzt einen Python-`re.sub`-Replacement-String in die Rust-regex-
/// Syntax: `\1`->`${1}`, `\g<name>`->`${name}`, literales `$`->`$$`, `\\`->`\`.
fn translate_repl(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '$' => out.push_str("$$"),
            '\\' => match it.peek().copied() {
                Some(d) if d.is_ascii_digit() => {
                    let mut num = String::new();
                    while let Some(d) = it.peek().copied() {
                        if d.is_ascii_digit() { num.push(d); it.next(); } else { break; }
                    }
                    out.push_str(&format!("${{{}}}", num));
                }
                Some('g') => {
                    it.next();
                    if it.peek() == Some(&'<') {
                        it.next();
                        let mut name = String::new();
                        while let Some(ch) = it.peek().copied() {
                            it.next();
                            if ch == '>' { break; }
                            name.push(ch);
                        }
                        out.push_str(&format!("${{{}}}", name));
                    } else {
                        out.push('g');
                    }
                }
                Some('\\') => { it.next(); out.push('\\'); }
                Some(other) => { it.next(); out.push(other); }
                None => out.push('\\'),
            },
            other => out.push(other),
        }
    }
    out
}

/// Zeilen unterschiedlicher Laenge in ein 2D-ARRAY OF STRING giessen.
///
/// CSV-Zeilen duerfen verschieden lang sein, ein DH-Array muss rechteckig
/// sein. Aufgefuellt wird mit Leerstrings auf die BREITESTE Zeile -- abzu-
/// schneiden hiesse, Daten stillschweigend wegzuwerfen.
fn csv_tabelle(zeilen: Vec<Vec<String>>) -> Value {
    let rows = zeilen.len() as i64;
    let cols = zeilen.iter().map(|z| z.len()).max().unwrap_or(0) as i64;
    let mut arr = DhArray::new("string".to_string(), vec![rows.max(0), cols.max(0)],
                               || Value::str_rc(""));
    for (r, zeile) in zeilen.iter().enumerate() {
        for (c, feld) in zeile.iter().enumerate() {
            arr.cells.set(r * cols as usize + c, Value::str_rc(feld));
        }
    }
    Value::Array(Rc::new(RefCell::new(arr)))
}

/// Ein 1D- oder 2D-ARRAY OF STRING als Zeilenliste lesen.
///
/// 1D gilt als EINE Zeile -- so kann `CSV_ROW$` dieselbe Pruefung benutzen wie
/// `CSV_SAVE`, und wer eine einzelne Zeile schreiben will, muss kein
/// 1xN-Array bauen.
fn csv_aus_array(v: &Value, fn_: &str) -> Result<Vec<Vec<String>>, String> {
    let arr = match v {
        Value::Array(a) => a.borrow(),
        _ => return Err(format!("{}: erwartet ein ARRAY OF STRING", fn_)),
    };
    let text = |x: Value| -> String {
        match x {
            Value::Str(s) => s.to_string(),
            andere => str_of(&andere),
        }
    };
    match arr.dims.len() {
        // Ein Feld aus Feldern ([["a", "b"], ["c", "d"]]) ist eine Zeile je
        // Feld -- bis zur Pruefrunde 2 stand "<ARRAY[2] OF STRING>" in jeder
        // Zelle einer einzigen Zeile.
        1 if arr.cells.len() > 0 && (0..arr.cells.len()).all(|i| matches!(arr.cells.get(i), Value::Array(_))) => {
            Ok((0..arr.cells.len()).map(|i| match arr.cells.get(i) {
                Value::Array(z) => { let z = z.borrow(); (0..z.cells.len()).map(|k| text(z.cells.get(k))).collect() }
                _ => Vec::new(),
            }).collect())
        }
        1 => Ok(vec![(0..arr.cells.len()).map(|i| text(arr.cells.get(i))).collect()]),
        2 => {
            let cols = arr.dims[1].max(0) as usize;
            Ok((0..arr.dims[0].max(0) as usize)
                .map(|r| (0..cols).map(|c| text(arr.cells.get(r * cols + c))).collect())
                .collect())
        }
        n => Err(format!("{}: erwartet ein 1D- oder 2D-ARRAY, erhalten {}D", fn_, n)),
    }
}

/// 1D-ARRAY OF STRING -> `Vec<String>` (Dateilisten, Eintragsnamen).
pub(crate) fn str_array(v: &Value, fn_: &str) -> Result<Vec<String>, String> {
    match v {
        Value::Array(a) => {
            let arr = a.borrow();
            Ok((0..arr.cells.len()).map(|i| str_of(&arr.cells.get(i))).collect())
        }
        _ => Err(format!("{}: erwartet ein ARRAY OF STRING", fn_)),
    }
}

/// `ARRAY OF STRING` aus einer Rust-Liste -- der EINE Bauer (bis 2026.53
/// standen daneben `new_string_array` und `text_feld` mit derselben Arbeit,
/// Bericht D3).
pub(crate) fn new_str_array(items: Vec<String>) -> Value {
    let n = items.len() as i64;
    let mut arr = DhArray::new("string".to_string(), vec![n], || Value::str_rc(""));
    for (i, s) in items.into_iter().enumerate() {
        arr.cells.set(i, Value::str_rc(&s));
    }
    Value::Array(Rc::new(RefCell::new(arr)))
}

/// 1D-Zahlen-ARRAY -> `Vec<f64>` (Polygon-Koordinaten, Kerne, Messreihen).
fn num_array(v: &Value, fn_: &str) -> Result<Vec<f64>, String> {
    match v {
        Value::Array(arr) => {
            let arr = arr.borrow();
            if arr.dims.len() != 1 {
                return Err(format!("{}: erwartet 1D-ARRAY", fn_));
            }
            arr.cells.iter()
                .map(|c| need_num(&c, fn_))
                .collect()
        }
        _ => Err(format!("{}: erwartet 1D-ARRAY von Zahlen", fn_)),
    }
}

/// 1D `ARRAY OF GELD` -- fuer GELD_TEILEN.
pub fn new_geld_array(items: Vec<i64>) -> Value {
    let n = items.len() as i64;
    let mut arr = DhArray::new("geld".to_string(), vec![n], || Value::Geld(0));
    for (i, v) in items.into_iter().enumerate() {
        arr.cells.set(i, Value::Geld(v));
    }
    Value::Array(Rc::new(RefCell::new(arr)))
}

/// 1D `ARRAY OF INTEGER` aus einer Zahlenliste (Gegenstueck zu new_str_array).
/// `ARRAY OF FLOAT` aus einer Rust-Liste (Gegenstueck zu `new_int_array`).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub fn new_float_array(items: Vec<f64>) -> Value {
    let n = items.len() as i64;
    let mut arr = DhArray::new("float".to_string(), vec![n], || Value::Float(0.0));
    for (i, v) in items.into_iter().enumerate() {
        arr.cells.set(i, Value::Float(v));
    }
    Value::Array(Rc::new(RefCell::new(arr)))
}


pub fn new_int_array(items: Vec<i64>) -> Value {
    let n = items.len() as i64;
    let mut arr = DhArray::new("integer".to_string(), vec![n], || Value::Int(0));
    for (i, v) in items.into_iter().enumerate() {
        arr.cells.set(i, Value::Int(v));
    }
    Value::Array(Rc::new(RefCell::new(arr)))
}

/// Banker's Rounding (Python `round`), Ergebnis als i64.

// ===================== Geld =====================
//
// Warum es diese drei Helfer gibt: Fliesskomma und Geld vertragen sich
// nicht, und der uebliche Rat dagegen ("rechne in ganzen Cent") ist SELBST
// eine Falle -- der Schritt dorthin lautet `INT(preis * 100)`, und der
// ergibt fuer 19.99 die Zahl 1998. Denn 19.99 liegt als Fliesskommazahl
// minimal UNTER 19,99, und INT schneidet ab.
//
// Der Kern ist deshalb `dez_runden`: gerundet wird die Zahl, die DASTEHT --
// also die kuerzeste Dezimaldarstellung, die wieder auf denselben f64
// zurueckliest (Rusts `{}`) --, nicht ihr binaeres Innenleben. Damit wird
// aus 2.675 wie erwartet 2,68 und nicht 2,67. Wer stattdessen die exakte
// Binaerentwicklung rundet (2.67499999999999982...), bekommt formal Recht
// und praktisch eine Rechnung, die niemand nachvollziehen kann.

/// Eine Zahl auf `n` Nachkommastellen runden, kaufmaennisch (von der Null
/// weg) und auf der Dezimaldarstellung. Liefert (negativ, Vorkomma,
/// Nachkomma) -- als Ziffern, damit der Aufrufer daraus eine Zahl ODER
/// ganze Cent bauen kann, ohne noch einmal mit 100 zu multiplizieren.
pub(crate) fn dez_runden(x: f64, n: usize) -> Result<(bool, String, String), String> {
    if !x.is_finite() {
        return Err("kein endlicher Wert (NAN oder unendlich)".to_string());
    }
    let neg = x < 0.0;
    let s = format!("{}", x.abs());
    let (ganz, bruch) = match s.split_once('.') {
        Some((g, b)) => (g.to_string(), b.to_string()),
        None => (s.clone(), String::new()),
    };
    // Rusts Display fuer f64 kennt keine Exponentialschreibweise; die
    // Pruefung steht trotzdem da, damit ein Sonderfall nicht still
    // durchrutscht.
    if ganz.is_empty() || !ganz.bytes().all(|c| c.is_ascii_digit())
        || !bruch.bytes().all(|c| c.is_ascii_digit()) {
        return Err(format!("unerwartete Zahlendarstellung {:?}", s));
    }
    dez_runden_ziffern(neg, &ganz, &bruch, n)
}

/// Derselbe Rundungsschritt, aber auf schon zerlegten Ziffern.
pub(crate) fn dez_runden_ziffern(neg: bool, ganz: &str, bruch: &str, n: usize)
        -> Result<(bool, String, String), String> {
    let mut ziffern: Vec<u8> = ganz.bytes().chain(bruch.bytes().take(n)).collect();
    while ziffern.len() < ganz.len() + n { ziffern.push(b'0'); }
    let aufrunden = matches!(bruch.as_bytes().get(n), Some(c) if *c >= b'5');
    let mut vorkomma = ganz.len();
    if aufrunden {
        let mut i = ziffern.len();
        loop {
            if i == 0 {
                // Uebertrag ganz nach vorn: 9,99 -> 10,0
                ziffern.insert(0, b'1');
                vorkomma += 1;
                break;
            }
            i -= 1;
            if ziffern[i] == b'9' { ziffern[i] = b'0'; } else { ziffern[i] += 1; break; }
        }
    }
    let text = String::from_utf8(ziffern).map_err(|_| "Zifferfehler".to_string())?;
    Ok((neg, text[..vorkomma].to_string(), text[vorkomma..].to_string()))
}

/// Einen geschriebenen Betrag zerlegen: "19,99", "19.99", "1.234,56",
/// "-1 234,56". Ohne Umweg ueber f64 -- der waere genau die Ungenauigkeit,
/// die hier vermieden werden soll.
pub(crate) fn geld_text_teile(roh: &str) -> Result<(bool, String, String), String> {
    let s: String = roh.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').collect();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r.to_string()),
        None => (false, s.strip_prefix('+').unwrap_or(&s).to_string()),
    };
    if s.is_empty() { return Err("leerer Betrag".to_string()); }

    let punkte = s.matches('.').count();
    let kommas = s.matches(',').count();
    // Welches Zeichen trennt die Nachkommastellen? Wenn beide vorkommen,
    // das HINTERE; wenn eines mehrfach vorkommt, ist es Tausendertrenner.
    let dezimal: Option<char> = if punkte > 0 && kommas > 0 {
        if s.rfind('.') > s.rfind(',') { Some('.') } else { Some(',') }
    } else if punkte == 1 { Some('.') }
    else if kommas == 1 { Some(',') }
    else { None };

    let mut ganz = String::new();
    let mut bruch = String::new();
    let mut nach_trenner = false;
    let trennstelle = dezimal.and_then(|d| s.rfind(d));
    for (i, c) in s.char_indices() {
        if Some(i) == trennstelle { nach_trenner = true; continue; }
        if c == '.' || c == ',' { continue; }          // Tausendertrenner
        if !c.is_ascii_digit() {
            return Err(format!("{:?} ist kein Betrag -- erlaubt sind Ziffern, \
                                ein Vorzeichen und ein Komma (oder Punkt)", roh));
        }
        if nach_trenner { bruch.push(c); } else { ganz.push(c); }
    }
    if ganz.is_empty() { ganz.push('0'); }
    Ok((neg, ganz, bruch))
}

/// Zerlegte Ziffern in eine ganze Zahl mit `stellen` Nachkommastellen --
/// mit Ueberlauf-Pruefung, denn eine stumm umlaufende Summe waere das
/// Schlimmste, was Geld passieren kann.
///
/// `stellen = 2` ergibt ganze Cent (CENT), `stellen = 4` die Hundertstel-Cent
/// des Moduls `geld`. Eine Quelle fuer beide -- zwei Rundungsregeln im Haus
/// waeren eine zu viel.
pub(crate) fn skaliert_aus_teilen(neg: bool, ganz: &str, bruch: &str, stellen: usize,
                                  wer: &str) -> Result<i64, String> {
    let (_, g, b) = dez_runden_ziffern(neg, ganz, bruch, stellen)?;
    let zahl = format!("{}{}", g.trim_start_matches('0'), b);
    let zahl = zahl.trim_start_matches('0');
    let zahl = if zahl.is_empty() { "0" } else { zahl };
    let wert: i64 = zahl.parse().map_err(|_| format!(
        "{}: {},{} ist zu gross (INTEGER ist 64-bit)", wer, ganz, bruch))?;
    Ok(if neg { -wert } else { wert })
}

fn cent_aus_teilen(neg: bool, ganz: &str, bruch: &str, wer: &str) -> Result<i64, String> {
    skaliert_aus_teilen(neg, ganz, bruch, 2, wer)
}

/// "1234567" -> "1.234.567" (deutsche Tausendertrennung).
pub(crate) fn tausender_punkte(ganz: &str) -> String {
    let mut out = String::with_capacity(ganz.len() + ganz.len() / 3);
    for (i, c) in ganz.chars().enumerate() {
        if i > 0 && (ganz.len() - i) % 3 == 0 { out.push('.'); }
        out.push(c);
    }
    out
}

/// Eine Zahl deutsch: Tausenderpunkte, Dezimalkomma. Ohne `stellen` bleibt
/// eine Ganzzahl ganz und eine Kommazahl behaelt ihre Stellen; mit `stellen`
/// wird am Dezimaltext gerundet (wie CENT, ab 5 auf).
pub(crate) fn zahl_text(v: &Value, stellen: Option<usize>) -> Result<String, String> {
    let (neg, ganz, bruch) = match v {
        Value::Int(i) => {
            let ganz = (*i as i128).abs().to_string();
            match stellen {
                None | Some(0) => (*i < 0, ganz, String::new()),
                Some(n) => (*i < 0, ganz, "0".repeat(n)),
            }
        }
        Value::Float(f) => match stellen {
            Some(n) => dez_runden(*f, n)?,
            None => {
                if !f.is_finite() { return Err("kein endlicher Wert (NAN oder unendlich)".to_string()); }
                let s = format!("{}", f.abs());
                let (g, b) = s.split_once('.').map(|(g, b)| (g.to_string(), b.to_string()))
                    .unwrap_or((s.clone(), String::new()));
                (*f < 0.0, g, b)
            }
        },
        v => return Err(format!("erwartet eine Zahl, erhalten {}", v.type_name())),
    };
    let ganz = { let t = ganz.trim_start_matches('0'); if t.is_empty() { "0".to_string() } else { t.to_string() } };
    let null = ganz == "0" && bruch.bytes().all(|c| c == b'0');
    let mut out = String::new();
    if neg && !null { out.push('-'); }
    out.push_str(&tausender_punkte(&ganz));
    if !bruch.is_empty() { out.push(','); out.push_str(&bruch); }
    Ok(out)
}

/// Cent in deutscher Schreibweise: 1234567 -> "1.234.567" + ",89".
fn euro_text(cent: i64, symbol: &str) -> String {
    let neg = cent < 0;
    let roh = (cent as i128).abs();
    let ganz = (roh / 100).to_string();
    let rest = roh % 100;
    let mit_punkten = tausender_punkte(&ganz);
    let mut out = String::new();
    if neg { out.push('-'); }
    out.push_str(&format!("{},{:02}", mit_punkten, rest));
    if !symbol.is_empty() {
        out.push(' ');
        out.push_str(symbol);
    }
    out
}

/// Eine gerundete Kommazahl als INTEGER -- oder ein Ueberlauf-Fehler.
/// `f as i64` saettigt (seit Rust 1.45): FLOOR(1e19) lieferte bis 2026.53
/// still i64::MAX, waehrend INT(1e19) schon meldete. NaN ebenso.
fn ganz_aus(f: f64, fn_: &str) -> Result<i64, String> {
    // 2^63 ist genau darstellbar, i64::MAX als f64 dagegen schon 2^63.
    const GRENZE: f64 = 9_223_372_036_854_775_808.0;
    if f >= -GRENZE && f < GRENZE {
        Ok(f as i64)
    } else {
        Err(format!("{}: Ganzzahl-Ueberlauf (INTEGER ist 64-bit; Wertebereich ueberschritten)", fn_))
    }
}

fn round_half_even(x: f64) -> f64 {
    let f = x.floor();
    let diff = x - f;
    let r = if diff < 0.5 {
        f
    } else if diff > 0.5 {
        f + 1.0
    } else {
        // exakt .5 -> zur geraden Zahl
        if f.rem_euclid(2.0) == 0.0 { f } else { f + 1.0 }
    };
    r
}

/// Minimaler printf fuer FORMAT$ / f-String-Specs: %[-][0][width][.prec](d|i|f|s|x|X).
fn format_one(mask: &str, v: &Value) -> R {
    // Eine Maske ohne Platzhalter gab bis 2026.28 sich selbst zurueck, und der
    // Wert verschwand still -- etwa bei der VB-Maske "#,##0.00" (gefunden in
    // der Konsolen-Runde). Die Doku versprach schon eine Meldung.
    if !mask.replace("%%", "").contains('%') {
        return err(format!("FORMAT$: die Maske {:?} hat keinen Platzhalter -- der Wert kaeme nicht vor. FORMAT$ arbeitet im printf-Stil (\"%.2f\", \"%05d\"); Tausenderpunkte und Dezimalkomma schreibt ZAHL$(wert, stellen)", mask));
    }
    let bytes: Vec<char> = mask.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != '%' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i < bytes.len() && bytes[i] == '%' {
            out.push('%');
            i += 1;
            continue;
        }
        let mut left = false;
        let mut zero = false;
        while i < bytes.len() && (bytes[i] == '-' || bytes[i] == '0' || bytes[i] == '+' || bytes[i] == ' ') {
            if bytes[i] == '-' { left = true; }
            if bytes[i] == '0' { zero = true; }
            i += 1;
        }
        // Review-Fund: unbegrenzter Multiply-Akku -- eine absurd lange
        // Ziffernfolge (z.B. "%99999999999999999999d") ueberlief `usize` in
        // release lautlos zu einem beliebigen Wert, in debug paniked es.
        // Ein Deckel weit ueber jeder sinnvollen Spaltenbreite genuegt.
        const MAX_WIDTH: usize = 4096;
        let mut width = 0usize;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            width = (width * 10 + (bytes[i] as usize - '0' as usize)).min(MAX_WIDTH + 1);
            i += 1;
        }
        if width > MAX_WIDTH {
            return err(format!("FORMAT$: Breite zu gross (max. {})", MAX_WIDTH));
        }
        let mut prec: Option<usize> = None;
        if i < bytes.len() && bytes[i] == '.' {
            i += 1;
            let mut p = 0usize;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                p = (p * 10 + (bytes[i] as usize - '0' as usize)).min(MAX_WIDTH + 1);
                i += 1;
            }
            if p > MAX_WIDTH {
                return err(format!("FORMAT$: Genauigkeit zu gross (max. {})", MAX_WIDTH));
            }
            prec = Some(p);
        }
        if i >= bytes.len() {
            return err(format!("FORMAT$: unvollstaendige Maske '{}'", mask));
        }
        let conv = bytes[i];
        i += 1;
        let s = match conv {
            'd' | 'i' => {
                // Eine ganze Zahl nach der Regel aller INTEGER-Argumente
                // (argument.rs): 2.0 geht, 2.7 ist ein Fehler wie bei %x.
                // Bis 2026.54 schnitt %d 2.7 still auf 2 ab (Bericht 2, C7).
                need_int(v, "FORMAT$")?.to_string()
            }
            'f' => {
                let f = need_num(v, "FORMAT$")?;
                format!("{:.*}", prec.unwrap_or(6), f)
            }
            'x' => format!("{:x}", need_int(v, "FORMAT$")?),
            'X' => format!("{:X}", need_int(v, "FORMAT$")?),
            's' => {
                let raw = match v {
                    Value::Str(s) => s.to_string(),
                    Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
                    other => str_of(other),
                };
                // Review-Fund: `%.Ns`-Praezision wurde geparst, aber nie
                // angewendet -- FORMAT$("abcdef", "%.3s") lieferte "abcdef"
                // statt auf 3 Zeichen zu kuerzen.
                match prec {
                    Some(p) => raw.chars().take(p).collect(),
                    None => raw,
                }
            }
            c => return err(format!("FORMAT$: unbekannter Spezifizierer %{}", c)),
        };
        // Padding. Review-Fund: `s.len()` ist die BYTE-Laenge, nicht die
        // Zeichenanzahl -- bei jedem Nicht-ASCII-Zeichen (Umlaute etc., in
        // diesem deutschsprachigen Projekt haeufig) driftete die Spalten-
        // breite um 1+ Spalten pro Mehrbyte-Zeichen. Der Rest der Datei ist
        // konsequent Zeichen-basiert (LEN/PADL$/LEFT$/MID$/INSTR).
        let char_count = s.chars().count();
        if char_count < width {
            let pad = width - char_count;
            if left {
                out.push_str(&s);
                out.push_str(&" ".repeat(pad));
            } else if zero && conv != 's' {
                // Zero-Pad nach evtl. Vorzeichen
                if let Some(rest) = s.strip_prefix('-') {
                    out.push('-');
                    out.push_str(&"0".repeat(pad));
                    out.push_str(rest);
                } else {
                    out.push_str(&"0".repeat(pad));
                    out.push_str(&s);
                }
            } else {
                out.push_str(&" ".repeat(pad));
                out.push_str(&s);
            }
        } else {
            out.push_str(&s);
        }
    }
    Ok(Value::str_rc(&out))
}

/// Liefert `Some(Result)` wenn `name` ein bekanntes pures Builtin ist;
/// `None`, wenn unbekannt (dann pruefen die Aufrufer auf Grafik/etc.).
// --- tiled-Modul (TILED_*) -------------------------------------------------
fn tiled_h(v: &Value, fn_: &str) -> Result<Rc<RefCell<TiledMap>>, String> {
    match v {
        Value::Tiled(m) => Ok(m.clone()),
        _ => Err(crate::argument::erwartet(fn_, "TILED_MAP", None, v)),
    }
}

/// Ein Drachenhauch-Wert als Tiled-Eigenschaft. Tiled kennt genau diese vier
/// Arten; alles andere (ARRAY, MAP, Handles) haette dort keine Entsprechung
/// und wuerde beim Speichern still zu Text zerfallen.
fn prop_val(v: &Value, fn_: &str) -> Result<crate::tiled::PropVal, String> {
    use crate::tiled::PropVal;
    match v {
        Value::Bool(b) => Ok(PropVal::Bool(*b)),
        Value::Int(i) => Ok(PropVal::Int(*i)),
        Value::Float(f) => Ok(PropVal::Float(*f)),
        Value::Str(s) => Ok(PropVal::Str(s.to_string())),
        _ => Err(format!("{}: der Wert muss BOOLEAN, INTEGER, FLOAT oder STRING sein", fn_)),
    }
}

fn layer_by_idx<'a>(m: &'a TiledMap, idx: i64, fn_: &str) -> Result<&'a TiledLayer, String> {
    if idx < 0 || idx as usize >= m.layers.len() {
        return Err(crate::argument::index_ausserhalb(fn_, "Layer", idx, m.layers.len()));
    }
    Ok(&m.layers[idx as usize])
}

fn tile_layer_idx(m: &TiledMap, idx: i64, fn_: &str) -> Result<usize, String> {
    let l = layer_by_idx(m, idx, fn_)?;
    if l.kind != "tile" {
        return Err(format!("{}: Layer {} ('{}') ist kein Tile-Layer", fn_, idx, l.name));
    }
    Ok(idx as usize)
}

fn layer_by_name<'a>(m: &'a TiledMap, name: &str, fn_: &str) -> Result<&'a TiledLayer, String> {
    match m.layer_by_name.get(name) {
        Some(&i) => Ok(&m.layers[i]),
        None => Err(format!("{}: Layer '{}' nicht gefunden", fn_, name)),
    }
}

fn get_obj<'a>(m: &'a TiledMap, name: &str, idx: i64, fn_: &str) -> Result<&'a TiledObject, String> {
    let layer = layer_by_name(m, name, fn_)?;
    if layer.kind != "object" {
        return Err(format!("{}: Layer '{}' ist kein Object-Layer", fn_, name));
    }
    if idx < 0 || idx as usize >= layer.objects.len() {
        return Err(crate::argument::index_ausserhalb(fn_, "Objekt", idx, layer.objects.len()));
    }
    Ok(&layer.objects[idx as usize])
}

// Ein Wahrheitswert, der als solcher gespeichert wird (JSON_SET_BOOL,
// SAVE_SET_BOOL, ECS_ADD_BOOL): nur BOOLEAN -- `need_bool_an`.

/// Ein Schalter (an/aus-Option): BOOLEAN oder Zahl (`TRUE`/`FALSE` oder `1`/`0`).
fn need_flag(v: &Value, fn_: &str) -> Result<bool, String> {
    crate::argument::schalter(v, fn_, None)
}

fn char_h(v: &Value, fn_: &str) -> Result<Rc<RefCell<crate::controller::CharController>>, String> {
    match v {
        Value::CharController(c) => Ok(c.clone()),
        _ => Err(crate::argument::erwartet(fn_, "CHAR_CONTROLLER", None, v)),
    }
}

pub fn call_builtin(name: &str, args: &[Value]) -> Option<R> {
    // Felder von `STRUCT ... LAYOUT C` (cstruct.rs) -- nur der Compiler setzt sie ein.
    if name.starts_with("__struct_") {
        if let Some(r) = crate::cstruct::befehl(name, args) { return Some(r); }
    }
    Some(call_inner(name, args))
}

fn call_inner(name: &str, a: &[Value]) -> R {
    macro_rules! arity {
        ($n:expr) => {
            if a.len() != $n {
                // Die Aufrufform haengt mit_signatur aus dem Index an (bis
                // 2026.53 eine zweite, eigene Tabelle builtin_signature --
                // die Meldung trug sie dann doppelt).
                // Derselbe Wortlaut wie der Compiler (arity_text).
                return err(format!("{}: erwartet {}, erhalten {}", name.to_uppercase(), crate::compiler::arity_text($n, $n), a.len()));
            }
        };
        // Spanne, fuer Builtins mit optionalen Argumenten.
        ($lo:expr, $hi:expr) => {
            if !($lo..=$hi).contains(&a.len()) {
                return err(format!("{}: erwartet {}, erhalten {}",
                                   name.to_uppercase(), crate::compiler::arity_text($lo, $hi), a.len()));
            }
        };
    }
    match name {
        "str$" | "str" => { arity!(1); Ok(Value::str_rc(str_of(&a[0]))) }
        "val" => {
            arity!(1);
            Ok(val_lesen(a_text(a, 0, "VAL")?))
        }
        // INT/FLOOR/CEIL/ROUND einer Ganzzahl: sie selbst. Bis 2026.54 ging
        // auch sie ueber f64 -- `INT(2^53 + 1)` verlor die letzte Stelle,
        // `INT(9223372036854775807)` meldete Ueberlauf (Bericht 3, C2). Der
        // Maschinencode macht es genauso (`jit::zahl_rechnen`).
        "int" | "floor" | "ceil" | "round" if a.len() == 1 && matches!(a[0], Value::Int(_)) => Ok(a[0].clone()),
        "int" => {
            arity!(1);
            Ok(Value::Int(ganz_aus(a_num(a, 0, "INT")?.floor(), "INT")?))
        }
        // FLT(x): Int/Float -> Float (Gegenstueck zu INT). Im Tree-Walker laengst
        // vorhanden; hier nachgezogen, damit `FLT(...)` auch nativ laeuft.
        "flt" => { arity!(1); Ok(Value::Float(a_num(a, 0, "FLT")?)) }
        "numfmt$" => {
            if a.is_empty() || a.len() > 2 {
                return err(format!("NUMFMT$: erwartet 1 bis 2 Argumente, erhalten {}", a.len()));
            }
            let n = a_num(a, 0, "NUMFMT$")?;
            let dec = if a.len() == 2 { crate::argument::stellen(a_int(a, 1, "NUMFMT$")?, 15, "NUMFMT$", "decimals")? } else { 2 };
            Ok(Value::str_rc(numfmt(n, dec)))
        }
        "abs" => {
            arity!(1);
            match &a[0] {
                // Review-Fund: i64::MIN.abs() ueberlaeuft (der positive Wert
                // passt nicht in i64) -- release wrapt lautlos zurueck auf
                // i64::MIN (ABS(x) < 0!), debug paniked. checked_abs faengt
                // exakt diesen einen Wert ab.
                Value::Int(i) => i.checked_abs().map(Value::Int).ok_or_else(||
                    "ABS: Ganzzahl-Ueberlauf (INTEGER ist 64-bit; Wertebereich ueberschritten)".to_string()),
                Value::Float(f) => Ok(Value::Float(f.abs())),
                v => err(format!("ABS: erwartet Zahl, erhalten {}", v.type_name())),
            }
        }
        "is_nil" => { arity!(1); Ok(Value::Bool(matches!(a[0], Value::Nil))) }
        "rnd" => {
            // RND() -> Float [0,1); RND(n) -> Int [0, n-1].
            if a.is_empty() {
                Ok(Value::Float((next_rand() >> 11) as f64 / (1u64 << 53) as f64))
            } else {
                let n = a_int(a, 0, "RND")?;
                if n <= 0 { return err("RND: erwartet positives INTEGER"); }
                Ok(Value::Int((next_rand() % n as u64) as i64))
            }
        }
        "randomize" => {
            // `RANDOMIZE(TIMER())` -- das klassische Idiom -- reicht eine
            // Kommazahl herein. Deren Bits sind ein ebenso guter Startwert.
            // Die Saat geht UNVERAENDERT in den Zustand: xorshift64 braucht
            // nur einen Zustand ungleich 0 (das faengt `next_rand` ab), kein
            // ungerades. Bis 2026.60 stand hier `| 1` -- RANDOMIZE(102) und
            // RANDOMIZE(103) lieferten dieselbe Folge (Bildzwilling, Befund 1).
            // Ungerade Saaten liefern dieselbe Folge wie vorher.
            let seed = if a.is_empty() { seed_from_time() }
                else if let Value::Float(f) = &a[0] { f.to_bits() }
                else { a_int(a, 0, "RANDOMIZE")? as u64 };
            RNG.with(|s| s.set(seed));
            Ok(Value::Nil)
        }
        "randint" => {
            // RANDINT(lo, hi) -> Int [lo, hi] (inklusiv).
            arity!(2);
            let lo = a_int(a, 0, "RANDINT")?;
            let hi = a_int(a, 1, "RANDINT")?;
            if lo > hi { return err("RANDINT: lo darf nicht groesser als hi sein".to_string()); }
            let span = (hi - lo) as u64 + 1;
            Ok(Value::Int(lo + (next_rand() % span) as i64))
        }
        "randf" => {
            arity!(2);
            let lo = a_num(a, 0, "RANDF")?;
            let hi = a_num(a, 1, "RANDF")?;
            let r = (next_rand() >> 11) as f64 / (1u64 << 53) as f64;
            Ok(Value::Float(lo + r * (hi - lo)))
        }
        "choice" => {
            arity!(1);
            if let Value::Array(arr) = &a[0] {
                let arr = arr.borrow();
                if arr.dims.len() != 1 { return err("CHOICE: nur 1D-Arrays".to_string()); }
                let n = arr.cells.len();
                if n == 0 { return err("CHOICE: Array ist leer".to_string()); }
                Ok(arr.cells.get((next_rand() % n as u64) as usize))
            } else { err(crate::argument::erwartet("CHOICE", "ARRAY", Some(1), &a[0])) }
        }
        "shuffle" => {
            arity!(1);
            if let Value::Array(arr) = &a[0] {
                let mut arr = arr.borrow_mut();
                if arr.dims.len() != 1 { return err("SHUFFLE: nur 1D-Arrays".to_string()); }
                let n = arr.cells.len();
                // Fisher-Yates, rueckwaerts (klassische Formulierung).
                for i in (1..n).rev() {
                    let j = (next_rand() % (i as u64 + 1)) as usize;
                    arr.cells.swap(i, j);
                }
                Ok(Value::Nil)
            } else { err(crate::argument::erwartet("SHUFFLE", "ARRAY", Some(1), &a[0])) }
        }
        "weighted_choice" => {
            // WEIGHTED_CHOICE(werte, gewichte) -> Element aus `werte`, gewaehlt
            // proportional zu `gewichte` (beide 1D-Arrays gleicher Laenge).
            // Klassiker fuer Loot-Tabellen.
            arity!(2);
            let (vals, wts) = match (&a[0], &a[1]) {
                (Value::Array(v), Value::Array(w)) => (v.borrow(), w.borrow()),
                _ => return err("WEIGHTED_CHOICE: erwartet zwei ARRAYs".to_string()),
            };
            if vals.dims.len() != 1 || wts.dims.len() != 1 { return err("WEIGHTED_CHOICE: nur 1D-Arrays".to_string()); }
            if vals.cells.len() != wts.cells.len() { return err("WEIGHTED_CHOICE: werte und gewichte muessen gleich lang sein".to_string()); }
            if vals.cells.is_empty() { return err("WEIGHTED_CHOICE: Arrays sind leer".to_string()); }
            let mut total = 0.0;
            for w in wts.cells.iter() {
                let x = as_f64(&w);
                if !is_num(&w) || x < 0.0 { return err("WEIGHTED_CHOICE: Gewichte muessen Zahlen >= 0 sein".to_string()); }
                total += x;
            }
            if total <= 0.0 { return err("WEIGHTED_CHOICE: Summe der Gewichte muss > 0 sein".to_string()); }
            let r = (next_rand() >> 11) as f64 / (1u64 << 53) as f64 * total;
            let mut acc = 0.0;
            for (i, w) in wts.cells.iter().enumerate() {
                acc += as_f64(&w);
                if r < acc { return Ok(vals.cells.get(i)); }
            }
            Ok(vals.cells.get(vals.cells.len() - 1))   // Rundungs-Fallback
        }
        "millis" => Ok(Value::Int(seit_start().as_millis() as i64)),
        "timer" => {
            // Dieselbe Uhr wie MILLIS, nur in Sekunden als FLOAT -- TIMER() * 1000
            // und MILLIS() meinen denselben Zeitpunkt. Wichtig u.a. fuer
            // FPS-Messungen: elapsed >= 0.5 s.
            Ok(Value::Float(seit_start().as_secs_f64()))
        }
        "time$" | "time" => {
            arity!(0);
            let (_, _, _, h, mi, s) = local_datetime();
            Ok(Value::str_rc(format!("{:02}:{:02}:{:02}", h, mi, s)))
        }
        "date$" | "date" => {
            arity!(0);
            let (y, mo, d, _, _, _) = local_datetime();
            Ok(Value::str_rc(format!("{:04}-{:02}-{:02}", y, mo, d)))
        }
        // Die Fassung der Laufzeit, die GERADE laeuft -- dieselbe Zahl, die
        // `dhrt --version` nennt. Ein Programm hatte bisher keinen Weg, sie
        // zu erfahren; ein fest eingetippter Text im Quelltext veraltet.
        "version$" | "version" => {
            arity!(0);
            let v = env!("CARGO_PKG_VERSION");
            Ok(Value::str_rc(v.strip_suffix(".0").unwrap_or(v)))
        }
        "range" => {
            for (i, v) in a.iter().enumerate() {
                if !matches!(v, Value::Int(_)) {
                    return err(crate::argument::erwartet("RANGE", "INTEGER", Some(i + 1), v));
                }
            }
            let (start, stop, step) = match a.len() {
                1 => (0, a_int(a, 0, "RANGE")?, 1),
                2 => (a_int(a, 0, "RANGE")?, a_int(a, 1, "RANGE")?, 1),
                3 => {
                    let st = a_int(a, 2, "RANGE")?;
                    if st == 0 { return err("RANGE: step darf nicht 0 sein".to_string()); }
                    (a_int(a, 0, "RANGE")?, a_int(a, 1, "RANGE")?, st)
                }
                _ => return err(format!("RANGE: erwartet 1 bis 3 Argumente, erhalten {}", a.len())),
            };
            // Wie viele es werden, vorher -- sonst hing RANGE(2147483648).
            let anzahl = if step > 0 { (stop as i128 - start as i128 + step as i128 - 1) / step as i128 }
                         else { (start as i128 - stop as i128 + (-(step as i128)) - 1) / -(step as i128) };
            elemente_pruefen("RANGE", anzahl.clamp(0, i64::MAX as i128) as i64)?;
            let mut out = Vec::new();
            let mut k = start;
            if step > 0 { while k < stop { out.push(Value::Int(k)); k += step; } }
            else { while k > stop { out.push(Value::Int(k)); k += step; } }
            Ok(Value::Tuple(Rc::new(out)))
        }
        "__comp_iter" => {
            arity!(1);
            match &a[0] {
                Value::Str(s) => Ok(Value::Tuple(Rc::new(s.chars().map(|c| Value::str_rc(&c.to_string())).collect()))),
                Value::Tuple(t) => Ok(Value::Tuple(t.clone())),
                Value::Array(arr) => {
                    let arr = arr.borrow();
                    if arr.dims.len() != 1 { return err("Comprehension: nur 1D-Arrays".to_string()); }
                    Ok(Value::Tuple(Rc::new(arr.cells.to_values())))
                }
                Value::Map(m) => {
                    let m = m.borrow();
                    Ok(Value::Tuple(Rc::new(m.entries().iter().map(|(k, _)| Value::str_rc(k)).collect())))
                }
                v => err(format!("Comprehension: nicht iterierbar ({})", v.type_name())),
            }
        }
        "__set_dedup" => {
            arity!(1);
            if let Value::Tuple(t) = &a[0] {
                let mut out: Vec<Value> = Vec::new();
                for x in t.iter() {
                    if !out.iter().any(|y| value_eq(x, y)) { out.push(x.clone()); }
                }
                Ok(Value::Tuple(Rc::new(out)))
            } else { err("__SET_DEDUP erwartet TUPLE".to_string()) }
        }
        "__dict_from_pairs" => {
            arity!(1);
            if let Value::Tuple(t) = &a[0] {
                // Der Werttyp nur, wenn ALLE Werte dieselbe Art haben -- bis
                // 2026.34 gab ihn der erste Wert vor, und `{"a": 1, "b": "x"}`
                // galt als MAP OF INTEGER mit einem Text darin.
                let art = |p: &Value| match p {
                    Value::Tuple(kv) if kv.len() == 2 => match &kv[1] {
                        Value::Bool(_) => "boolean", Value::Int(_) => "integer",
                        Value::Float(_) => "float", Value::Str(_) => "string", _ => "any",
                    },
                    _ => "any",
                };
                let erste = t.first().map(art).unwrap_or("any");
                let vt = if t.iter().all(|p| art(p) == erste) { erste } else { "any" }.to_string();
                let mut m = DhMap::new(vt);
                for p in t.iter() {
                    if let Value::Tuple(kv) = p {
                        if kv.len() == 2 {
                            let k = need_str(&kv[0], "MAP-Schluessel")?.to_string();
                            m.put(k, kv[1].clone());
                            continue;
                        }
                    }
                    return err("__DICT_FROM_PAIRS: erwartet 2-Tupel".to_string());
                }
                Ok(Value::Map(Rc::new(RefCell::new(m))))
            } else { err("__DICT_FROM_PAIRS erwartet TUPLE".to_string()) }
        }
        // Kleinster und groesster Index einer Dimension (ab 1 gezaehlt, ohne
        // Angabe die erste). Bei einem leeren Feld ist UBOUND = LBOUND - 1,
        // also `FOR i = LBOUND(a) TO UBOUND(a)` laeuft dann nicht.
        "lbound" | "ubound" => {
            let gross = name.to_uppercase();
            if a.is_empty() || a.len() > 2 {
                return err(format!("{}: erwartet 1 bis 2 Argumente, erhalten {}",
                                   gross, a.len()));
            }
            let Value::Array(arr) = &a[0] else {
                return err(format!("{}: erwartet ARRAY, erhalten {}", gross, a[0].type_name()));
            };
            let arr = arr.borrow();
            let k = if a.len() == 2 { a_int(a, 1, &gross)? } else { 1 };
            let n_dims = arr.dims.len().max(1) as i64;
            if k < 1 || k > n_dims {
                return err(format!("{}: Dimension {} gibt es nicht -- das Feld hat {} (gezaehlt ab 1)",
                                   gross, k, n_dims));
            }
            let k = (k - 1) as usize;
            let lo = arr.unten_von(k);
            let n = arr.dims.get(k).copied().unwrap_or(0);
            Ok(Value::Int(if name == "lbound" { lo } else { lo + n - 1 }))
        }
        "len" => {
            arity!(1);
            match &a[0] {
                Value::Str(s) => { text_anmelden(&a[0]); Ok(Value::Int(zeichen_zahl(s) as i64)) }
                Value::Tuple(t) => Ok(Value::Int(t.len() as i64)),
                // Die Bytes eines BUFFER, wie BUFFER_LEN (Bericht B5).
                Value::Buffer(b) => Ok(Value::Int(b.borrow().len() as i64)),
                Value::Array(arr) => {
                    let arr = arr.borrow();
                    Ok(Value::Int(if arr.dims.is_empty() { 0 } else { arr.dims[0] }))
                }
                // Die Zahl der Eintraege, wie MAPSIZE -- LEN(m) schreibt jeder zuerst.
                Value::Map(m) => Ok(Value::Int(m.borrow().len() as i64)),
                Value::Int(_) | Value::Float(_) => err(
                    "LEN: erwartet STRING, TUPLE, ARRAY oder MAP -- die Stellen einer Zahl: LEN(STR$(zahl))".to_string()),
                Value::Nil => err("LEN auf NIL -- die Variable hat noch keinen Wert".to_string()),
                _ => err("LEN: erwartet STRING, TUPLE, ARRAY oder MAP".to_string()),
            }
        }
        "dimsize" => {
            arity!(2);
            if let Value::Array(arr) = &a[0] {
                let arr = arr.borrow();
                let n = crate::argument::a_index(a, 1, "DIMSIZE")?;
                if n < 0 || n as usize >= arr.dims.len() {
                    return err(format!("DIMSIZE: Dimension {} ausserhalb", n));
                }
                Ok(Value::Int(arr.dims[n as usize]))
            } else { err(crate::argument::erwartet("DIMSIZE", "ARRAY", Some(1), &a[0])) }
        }
        "dimcount" => {
            arity!(1);
            if let Value::Array(arr) = &a[0] { Ok(Value::Int(arr.borrow().dims.len() as i64)) }
            else { err(crate::argument::erwartet("DIMCOUNT", "ARRAY", Some(1), &a[0])) }
        }
        "chr$" | "chr" => {
            arity!(1);
            let n = a_int(a, 0, "CHR$")?;
            let c = char::from_u32(n as u32).ok_or_else(|| format!("CHR$: ungueltiger Codepoint {}", n))?;
            let mut puffer = [0u8; 4];
            Ok(Value::str_stueck(c.encode_utf8(&mut puffer)))
        }
        "asc" => {
            arity!(1);
            let s = a_text(a, 0, "ASC")?;
            let c = s.chars().next().ok_or("ASC: erwartet nicht-leeren STRING")?;
            Ok(Value::Int(c as i64))
        }
        "sqr" | "sqrt" => {   // SQRT = BASIC-Alias fuer SQR
            arity!(1);
            // Die Meldung nennt den gerufenen Namen -- bis 2026.54 meldete
            // SQRT("x") sich als "SQR" (Bericht 3, E7).
            let fn_ = name.to_uppercase();
            let x = a_num(a, 0, &fn_)?;
            if x < 0.0 { return err(format!("{}: erwartet eine Zahl >= 0, erhalten {}", fn_, x)); }
            Ok(Value::Float(x.sqrt()))
        }
        "upper$" | "upper" => { arity!(1); Ok(Value::str_rc(a_text(a, 0, "UPPER$")?.to_uppercase())) }
        "lower$" | "lower" => { arity!(1); Ok(Value::str_rc(a_text(a, 0, "LOWER$")?.to_lowercase())) }
        "rgb" => {
            // Gerundet statt streng: `RGB` war der einzige Ausreisser unter den
            // Zeichen-Befehlen. CIRCLE/BOX/LINE/PLOT/TEXT/SETFPS nehmen alle
            // eine Kommazahl an -- ausgerechnet die Farbe nicht, obwohl sie am
            // haeufigsten ausgerechnet wird (`x * 255 / 640` fuer einen
            // Verlauf; eine Division liefert IMMER FLOAT). `dhrt --check` kann
            // davor nicht warnen, weil der Fehler am WERT haengt, nicht am
            // Text -- im Einsteigerbuch fiel er deshalb fuenfmal an.
            //
            // Ein einzelner Text ist eine Hex-Farbe (`RGB("FF0000")`): die
            // Argumentzahl stimmt dann nicht, und die Meldung darueber sagt
            // nichts ueber den eigentlichen Wunsch.
            if a.len() == 1 {
                if let Value::Str(s) = &a[0] {
                    return err(format!("RGB: erwartet 3 Zahlen (r, g, b){}",
                                       crate::umstieg::text_statt_zahl("rgb", s)));
                }
            }
            arity!(3);
            let (r, g, b) = (a_int_gerundet(a, 0, "RGB")?, a_int_gerundet(a, 1, "RGB")?,
                             a_int_gerundet(a, 2, "RGB")?);
            for v in [r, g, b] { if v < 0 || v > 255 { return err(format!("RGB: die Werte muessen 0..255 sein, erhalten {}", v)); } }
            Ok(Value::Int((r << 16) | (g << 8) | b))
        }
        "rgba" => {
            // Farbe mit Alpha (0..255). Wird beim Zeichnen ueber den
            // Standard-Blendmodus "alpha" eingemischt. Alpha 0 (voll
            // transparent) ist als Farb-Zahl nicht von "deckend" zu
            // unterscheiden (oberes Byte 0 = deckend, Rueckwaerts-Kompat.)
            // -> wird auf 1 angehoben (praktisch unsichtbar; fuer ganz
            // transparent einfach nicht zeichnen).
            arity!(4);
            // Gerundet wie bei RGB -- Begruendung dort.
            let (r, g, b, al) = (a_int_gerundet(a, 0, "RGBA")?, a_int_gerundet(a, 1, "RGBA")?,
                                 a_int_gerundet(a, 2, "RGBA")?, a_int_gerundet(a, 3, "RGBA")?);
            for v in [r, g, b, al] { if v < 0 || v > 255 { return err("RGBA-Werte muessen 0..255 sein".to_string()); } }
            let al = if al == 0 { 1 } else { al };
            Ok(Value::Int((al << 24) | (r << 16) | (g << 8) | b))
        }
        // Farbe <-> Text. Es gibt sonst KEINEN Weg von "#FF8800" zu einer
        // Farbe: `VAL` kennt keine Hexzahlen (`VAL("&HFF8800")` ist 0), und
        // `&H`-Literale gibt es nur im Quelltext, nicht zur Laufzeit. Ohne
        // diese beiden kann ein Programm also weder eine Farbe aus einer
        // Einstellungsdatei lesen noch eine eingetippte uebernehmen.
        "color_hex$" => {
            arity!(1);
            let c = a_int_gerundet(a, 0, "COLOR_HEX$")?;
            let a8 = (c >> 24) & 0xFF;
            // Alpha 0 heisst DECKEND (Rueckwaerts-Kompatibilitaet der
            // 24-bit-Farben) -- dann gehoert es auch nicht in den Text.
            Ok(Value::str_rc(&if a8 == 0 {
                std::format!("#{:06X}", c & 0xFF_FFFF)
            } else {
                std::format!("#{:08X}", c & 0xFFFF_FFFFu32 as i64)
            }))
        }
        "color_from_hex" => {
            arity!(1);
            let t = a_text(a, 0, "COLOR_FROM_HEX")?;
            let t = t.trim().trim_start_matches('#').trim_start_matches("0x")
                     .trim_start_matches("0X").trim_start_matches("&H")
                     .trim_start_matches("&h");
            let ziffern: String = t.chars().collect();
            if !ziffern.chars().all(|c| c.is_ascii_hexdigit()) || ziffern.is_empty() {
                return err(std::format!(
                    "COLOR_FROM_HEX: '{}' ist keine Farbe -- erwartet #RGB, #RRGGBB oder #AARRGGBB", t));
            }
            // Die Kurzform verdoppelt jede Ziffer, wie im Web: #F80 = #FF8800
            // (farbraum::hex_lesen, derselbe Leser wie Stildatei und .dhform).
            if ![3, 6, 8].contains(&ziffern.len()) {
                return err(std::format!(
                    "COLOR_FROM_HEX: '{}' hat {} Stellen -- erlaubt sind 3, 6 oder 8", t, ziffern.len()));
            }
            let v = crate::farbraum::hex_lesen(&ziffern)
                .ok_or_else(|| std::format!("COLOR_FROM_HEX: '{}' liess sich nicht lesen", t))?;
            Ok(Value::Int(v))
        }
        "sin" => { arity!(1); Ok(Value::Float(a_num(a, 0, "SIN")?.sin())) }
        "cos" => { arity!(1); Ok(Value::Float(a_num(a, 0, "COS")?.cos())) }
        "tan" => { arity!(1); Ok(Value::Float(a_num(a, 0, "TAN")?.tan())) }
        "atan" => { arity!(1); Ok(Value::Float(a_num(a, 0, "ATAN")?.atan())) }
        "atan2" => { arity!(2); Ok(Value::Float(a_num(a, 0, "ATAN2")?.atan2(a_num(a, 1, "ATAN2")?))) }
        "floor" => { arity!(1); Ok(Value::Int(ganz_aus(a_num(a, 0, "FLOOR")?.floor(), "FLOOR")?)) }
        "ceil" => { arity!(1); Ok(Value::Int(ganz_aus(a_num(a, 0, "CEIL")?.ceil(), "CEIL")?)) }
        "round" => {
            if a.len() == 1 {
                Ok(Value::Int(ganz_aus(round_half_even(a_num(a, 0, "ROUND")?), "ROUND")?))
            } else if a.len() == 2 {
                let x = a_num(a, 0, "ROUND")?;
                // Mehr als 15 Stellen kann ein FLOAT nicht halten; ROUND nahm
                // sie immer schon (sie aendern nichts) und behaelt das.
                let n = crate::argument::stellen(a_int(a, 1, "ROUND")?, i64::MAX, "ROUND", "digits")?;
                // Auf n Nachkommastellen runden via Decimal-Formatierung
                // (Half-to-even) -- exakt wie Python f"{x:.{n}f}". Ein FLOAT
                // hat hoechstens 1074 Nachkommastellen; mehr aendern nichts,
                // und ab 65536 geriet `format!` in Panik (ROUND(1.5, 65536)).
                let s = format!("{:.*}", n.min(1100) as usize, x);
                Ok(Value::Float(s.parse::<f64>().unwrap_or(x)))
            } else {
                err(format!("ROUND: erwartet 1 bis 2 Argumente, erhalten {}", a.len()))
            }
        }
        // --- Geld: siehe den Block "Geld" weiter oben ---
        "cent" => {
            arity!(1);
            let (neg, ganz, bruch) = match &a[0] {
                Value::Str(s) => geld_text_teile(s).map_err(|e| format!("CENT: {}", e))?,
                v => {
                    let x = need_num(v, "CENT")?;
                    dez_runden(x, 4).map_err(|e| format!("CENT: {}", e))?
                }
            };
            Ok(Value::Int(cent_aus_teilen(neg, &ganz, &bruch, "CENT")?))
        }
        // ZAHL$ (2026-10-11, Konsolen-Runde): Tausenderpunkte und
        // Dezimalkomma fuer jede Zahl, nicht nur fuer Geld -- vorher gab es das
        // nur ueber EURO$ mit ganzen Cent, und NUMFMT$ schreibt "1.2K".
        "zahl$" => {
            if a.is_empty() || a.len() > 2 {
                return err(format!("ZAHL$: erwartet 1 bis 2 Argumente, erhalten {}", a.len()));
            }
            let stellen = match a.get(1) {
                None => None,
                Some(v) => {
                    Some(crate::argument::stellen(need_int(v, "ZAHL$")?, 15, "ZAHL$", "digits")? as usize)
                }
            };
            Ok(Value::str_rc(zahl_text(&a[0], stellen).map_err(|e| format!("ZAHL$: {}", e))?))
        }
        "euro$" => {
            if a.is_empty() || a.len() > 2 {
                return err(format!("EURO$: erwartet 1 bis 2 Argumente, erhalten {}", a.len()));
            }
            // Bewusst KEIN FLOAT: wer EURO$(19.99) schreibt, hat den Punkt
            // verfehlt, um den es hier geht -- also sagen wir es ihm.
            let cent = match &a[0] {
                Value::Int(i) => *i,
                Value::Float(f) => {
                    let (neg, g, b) = dez_runden(*f, 4).map_err(|e| format!("EURO$: {}", e))?;
                    let c = cent_aus_teilen(neg, &g, &b, "EURO$")?;
                    return err(format!("EURO$: erwartet GANZE CENT, keine Kommazahl -- \
                                        aus {} macht CENT({}) die Zahl {}", f, f, c));
                }
                v => return err(format!("EURO$: erwartet INTEGER, erhalten {}", v.type_name())),
            };
            let symbol = match a.get(1) {
                Some(Value::Str(s)) => s.to_string(),
                None => "\u{20ac}".to_string(),
                Some(v) => return err(format!("EURO$: das Symbol muss ein STRING sein, \
                                               erhalten {}", v.type_name())),
            };
            Ok(Value::str_rc(euro_text(cent, &symbol)))
        }
        "round_half_up" => {
            if a.is_empty() || a.len() > 2 {
                return err(format!("ROUND_HALF_UP: erwartet 1 bis 2 Argumente, erhalten {}", a.len()));
            }
            let x = a_num(a, 0, "ROUND_HALF_UP")?;
            let n = if a.len() == 2 {
                crate::argument::stellen(a_int(a, 1, "ROUND_HALF_UP")?, 15, "ROUND_HALF_UP", "decimals")? as usize
            } else { 0 };
            let (neg, ganz, bruch) = dez_runden(x, n)
                .map_err(|e| format!("ROUND_HALF_UP: {}", e))?;
            if a.len() == 1 {
                let wert: i64 = ganz.parse().map_err(|_| format!(
                    "ROUND_HALF_UP: {} passt nicht in eine ganze Zahl", x))?;
                Ok(Value::Int(if neg { -wert } else { wert }))
            } else {
                let text = format!("{}{}.{}", if neg { "-" } else { "" }, ganz,
                                   if bruch.is_empty() { "0" } else { &bruch });
                Ok(Value::Float(text.parse::<f64>().unwrap_or(x)))
            }
        }
        "log" => {
            // Review-Fund: keinerlei Arity-Pruefung -- LOG() indizierte a[0]
            // direkt und paniked (statt "LOG: erwartet ..."), LOG(x,y,z)
            // wurde stillschweigend akzeptiert (Extra-Argument ignoriert).
            if a.is_empty() || a.len() > 2 {
                return err(format!("LOG: erwartet 1 bis 2 Argumente, erhalten {}", a.len()));
            }
            let x = a_num(a, 0, "LOG")?;
            if x <= 0.0 { return err("LOG: Argument muss > 0 sein".to_string()); }
            if a.len() == 2 {
                let base = a_num(a, 1, "LOG")?;
                if base <= 0.0 || base == 1.0 {
                    return err("LOG: Basis muss > 0 und <> 1 sein".to_string());
                }
                Ok(Value::Float(x.log(base)))
            } else { Ok(Value::Float(x.ln())) }
        }
        "exp" => { arity!(1); Ok(Value::Float(a_num(a, 0, "EXP")?.exp())) }
        "pow" => {
            arity!(2);
            // base ** exponent (Python): int**int>=0 -> int, sonst float
            // Review-Fund: `b.pow(*e as u32)` ist die UNCHECKED Variante --
            // in release (kein overflow-checks) liefert POW(2,64) still 0
            // statt eines Fehlers, waehrend der `^`-Operator (vm.rs) fuer
            // dieselbe Rechnung ueber checked_pow korrekt einen
            // Ganzzahl-Ueberlauf-Fehler wirft. `*e as u32` truncated ausserdem
            // einen zu grossen Exponenten lautlos (POW(2,4294967296) -> 1).
            // Jetzt identisch zum `^`-Operator abgesichert.
            match (&a[0], &a[1]) {
                (Value::Int(b), Value::Int(e)) if *e >= 0 => {
                    if *e > u32::MAX as i64 {
                        return err("POW: Ganzzahl-Ueberlauf (INTEGER ist 64-bit; Wertebereich ueberschritten)".to_string());
                    }
                    b.checked_pow(*e as u32).map(Value::Int).ok_or_else(||
                        "POW: Ganzzahl-Ueberlauf (INTEGER ist 64-bit; Wertebereich ueberschritten)".to_string())
                }
                _ => Ok(Value::Float(a_num(a, 0, "POW")?.powf(a_num(a, 1, "POW")?))),
            }
        }
        "min" | "max" => {
            if a.is_empty() { return err(format!("{}: erwartet mindestens 1 Argument(e), erhalten 0", name.to_uppercase())); }
            for (i, v) in a.iter().enumerate() { if !is_num(v) { return err(crate::argument::erwartet(&name.to_uppercase(), "Zahl", Some(i + 1), v)); } }
            let want_min = name == "min";
            let mut best = a[0].clone();
            for v in &a[1..] {
                let o = crate::value::zahl_ordnung(v, &best);
                let take = if want_min { o == Some(std::cmp::Ordering::Less) } else { o == Some(std::cmp::Ordering::Greater) };
                if take { best = v.clone(); }
            }
            Ok(typ_der_argumente(best, a))
        }
        "clamp" => {
            arity!(3);
            for (i, x) in a[..3].iter().enumerate() { if !is_num(x) { return err(crate::argument::erwartet("CLAMP", "Zahl", Some(i + 1), x)); } }
            use std::cmp::Ordering::{Greater, Less};
            let r = if crate::value::zahl_ordnung(&a[0], &a[1]) == Some(Less) { a[1].clone() }
                    else if crate::value::zahl_ordnung(&a[0], &a[2]) == Some(Greater) { a[2].clone() }
                    else { a[0].clone() };
            Ok(typ_der_argumente(r, &a[..3]))
        }
        "sign" | "sgn" => {   // SGN = BASIC-Alias fuer SIGN
            arity!(1);
            let v = a_num(a, 0, &name.to_uppercase())?;
            Ok(Value::Int(if v > 0.0 { 1 } else if v < 0.0 { -1 } else { 0 }))
        }
        "asin" => {
            arity!(1);
            let x = a_num(a, 0, "ASIN")?;
            if x < -1.0 || x > 1.0 { return err("ASIN: Argument muss in [-1, 1] liegen".to_string()); }
            Ok(Value::Float(x.asin()))
        }
        "acos" => {
            arity!(1);
            let x = a_num(a, 0, "ACOS")?;
            if x < -1.0 || x > 1.0 { return err("ACOS: Argument muss in [-1, 1] liegen".to_string()); }
            Ok(Value::Float(x.acos()))
        }
        "hypot" => { arity!(2); Ok(Value::Float(a_num(a, 0, "HYPOT")?.hypot(a_num(a, 1, "HYPOT")?))) }
        "deg" => { arity!(1); Ok(Value::Float(a_num(a, 0, "DEG")? * 180.0 / std::f64::consts::PI)) }
        "rad" => { arity!(1); Ok(Value::Float(a_num(a, 0, "RAD")? * std::f64::consts::PI / 180.0)) }
        "lerp" => {
            arity!(3);
            let (av, bv, t) = (a_num(a, 0, "LERP")?, a_num(a, 1, "LERP")?, a_num(a, 2, "LERP")?);
            Ok(Value::Float(av + (bv - av) * t))
        }
        "remap" => {
            arity!(5);
            let v = a_num(a, 0, "REMAP")?;
            let (in_lo, in_hi) = (a_num(a, 1, "REMAP")?, a_num(a, 2, "REMAP")?);
            let (out_lo, out_hi) = (a_num(a, 3, "REMAP")?, a_num(a, 4, "REMAP")?);
            if in_hi == in_lo { return err("REMAP: in_lo und in_hi duerfen nicht gleich sein".to_string()); }
            Ok(Value::Float(out_lo + (v - in_lo) * (out_hi - out_lo) / (in_hi - in_lo)))
        }
        "frac" => {
            arity!(1);
            let x = a_num(a, 0, "FRAC")?;
            Ok(Value::Float(x - x.trunc()))
        }
        // --- Game-Math-Helfer ---
        "wrap" => {
            // WRAP(v, lo, hi): v zyklisch in [lo, hi) falten (Winkel/Index-Umlauf).
            arity!(3);
            let (v, lo, hi) = (a_num(a, 0, "WRAP")?, a_num(a, 1, "WRAP")?, a_num(a, 2, "WRAP")?);
            // Lauter Ganzzahlen: exakt und als INTEGER (bis 2026.54 immer
            // FLOAT, `WRAP(12, 0, 10)` = 2.0, Bericht 3, C5).
            if let (Value::Int(v), Value::Int(lo), Value::Int(hi)) = (&a[0], &a[1], &a[2]) {
                let range = (*hi as i128) - (*lo as i128);
                if range == 0 { return Ok(Value::Int(*lo)); }
                // dieselbe Regel wie die Kommazahl darunter (Rest mit dem
                // Vorzeichen des Geteilten, dann einmal verschoben)
                let mut t = ((*v as i128) - (*lo as i128)) % range;
                if t < 0 { t += range; }
                return Ok(Value::Int((*lo as i128 + t) as i64));
            }
            let range = hi - lo;
            if range == 0.0 { return Ok(Value::Float(lo)); }
            let mut t = (v - lo) % range;
            if t < 0.0 { t += range; }
            Ok(Value::Float(lo + t))
        }
        "pingpong" => {
            // PINGPONG(t, len): in [0, len] hin- und herpendeln (Dreieckswelle).
            arity!(2);
            let (t, len) = (a_num(a, 0, "PINGPONG")?, a_num(a, 1, "PINGPONG")?);
            if len <= 0.0 { return Ok(Value::Float(0.0)); }
            let m = ((t % (2.0 * len)) + 2.0 * len) % (2.0 * len);
            Ok(Value::Float(if m <= len { m } else { 2.0 * len - m }))
        }
        "movetoward" => {
            // MOVETOWARD(cur, ziel, maxdelta): cur um max. maxdelta Richtung ziel.
            arity!(3);
            let (cur, target, md) = (a_num(a, 0, "MOVETOWARD")?, a_num(a, 1, "MOVETOWARD")?, a_num(a, 2, "MOVETOWARD")?);
            let d = target - cur;
            Ok(Value::Float(if d.abs() <= md.abs() { target } else { cur + d.signum() * md.abs() }))
        }
        "smoothstep" => {
            // SMOOTHSTEP(edge0, edge1, x): weicher 0->1-Uebergang (Hermite).
            arity!(3);
            let (e0, e1, x) = (a_num(a, 0, "SMOOTHSTEP")?, a_num(a, 1, "SMOOTHSTEP")?, a_num(a, 2, "SMOOTHSTEP")?);
            if e1 == e0 { return Ok(Value::Float(0.0)); }
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            Ok(Value::Float(t * t * (3.0 - 2.0 * t)))
        }
        "clamp01" => {
            arity!(1);
            Ok(Value::Float(a_num(a, 0, "CLAMP01")?.clamp(0.0, 1.0)))
        }
        "approx" => {
            // APPROX(a, b [, eps]): True, wenn |a-b| <= eps (Default 1e-6).
            if a.len() != 2 && a.len() != 3 { return err(format!("APPROX: erwartet 2 bis 3 Argumente, erhalten {}", a.len())); }
            let (x, y) = (a_num(a, 0, "APPROX")?, a_num(a, 1, "APPROX")?);
            let eps = if a.len() == 3 { a_num(a, 2, "APPROX")? } else { 1e-6 };
            Ok(Value::Bool((x - y).abs() <= eps))
        }
        "log10" => { arity!(1); Ok(Value::Float(a_num(a, 0, "LOG10")?.log10())) }
        // --- Perlin-Noise (deterministisch, Wert in ~[-1, 1]) ---
        "noise" => { arity!(1); Ok(Value::Float(perlin3(a_num(a, 0, "NOISE")?, 0.0, 0.0))) }
        "noise2" => { arity!(2); Ok(Value::Float(perlin3(a_num(a, 0, "NOISE2")?, a_num(a, 1, "NOISE2")?, 0.0))) }
        "noise3" => { arity!(3); Ok(Value::Float(perlin3(a_num(a, 0, "NOISE3")?, a_num(a, 1, "NOISE3")?, a_num(a, 2, "NOISE3")?))) }
        "fbm" => {
            // FBM(x, y, octaves): fraktales 2D-Noise (Lacunarity 2.0, Gain 0.5).
            arity!(3);
            let (x, y) = (a_num(a, 0, "FBM")?, a_num(a, 1, "FBM")?);
            let oct = crate::argument::bereich(a_int(a, 2, "FBM")? as f64, 1.0, 12.0, "FBM", "octaves")? as i64;
            Ok(Value::Float(fbm3(x, y, 0.0, oct)))
        }
        "fbm3" => {
            arity!(4);
            let (x, y, z) = (a_num(a, 0, "FBM3")?, a_num(a, 1, "FBM3")?, a_num(a, 2, "FBM3")?);
            let oct = crate::argument::bereich(a_int(a, 3, "FBM3")? as f64, 1.0, 12.0, "FBM3", "octaves")? as i64;
            Ok(Value::Float(fbm3(x, y, z, oct)))
        }
        // --- Laufzeit-Typen ---
        // TYPEOF liefert bei einer Instanz den KLASSENNAMEN, nicht das
        // pauschale "OBJECT" -- sonst laesst sich einer polymorph gehaltenen
        // Referenz nicht ansehen, was sie ist. Grossgeschrieben wie alle
        // anderen Antworten von TYPEOF, damit ein Vergleich nicht davon
        // abhaengt, wie die Klasse deklariert wurde.
        "typeof" => {
            arity!(1);
            Ok(match &a[0] {
                // Eine Klasse aus einem Namensraum heisst intern `alias@klasse`;
                // nach aussen `ALIAS.KLASSE`, wie man sie schreibt.
                Value::Instance(rc) => Value::str_rc(crate::namensraum::lesbar_text(&rc.borrow().class_name).to_uppercase()),
                v => Value::str_rc(v.type_name()),
            })
        }
        // ENUM_NAME(Enum, wert) -- der Weg zurueck vom Zahlenwert zum Namen.
        // Wofuer: Fehlersuche und Speicherstaende. `PRINT zustand` zeigte
        // bisher nur `2`, und wer den Wert in eine Datei schrieb, konnte ihn
        // beim Lesen nicht wieder benennen.
        //
        // Kein Treffer -> leerer String. Das ist ein Nachschlagen, und ein
        // Nachschlagen darf danebengehen (wie MAPGETOR); ein gespeicherter
        // Wert aus einer aelteren Fassung ist der Normalfall, nicht der
        // Ausnahmefall. Bei mehreren Namen mit demselben Wert gewinnt der
        // alphabetisch erste -- damit die Antwort wenigstens stabil ist.
        "enum_name" => {
            arity!(2);
            let ns = match &a[0] {
                Value::Namespace(n) => n.clone(),
                v => return err(crate::argument::erwartet("ENUM_NAME", "ENUM", Some(1), v)),
            };
            let gesucht = a_int(a, 1, "ENUM_NAME")?;
            let mut treffer: Vec<&String> = ns.members.iter()
                .filter(|(_, v)| matches!(v, Value::Int(i) if *i == gesucht))
                .map(|(k, _)| k).collect();
            treffer.sort();
            Ok(Value::str_rc(&treffer.first().map(|k| k.to_uppercase()).unwrap_or_default()))
        }
        "isnum" => { arity!(1); Ok(Value::Bool(is_num(&a[0]))) }
        "isint" => { arity!(1); Ok(Value::Bool(matches!(a[0], Value::Int(_)))) }
        "isstr" => { arity!(1); Ok(Value::Bool(matches!(a[0], Value::Str(_)))) }
        "isbool" => { arity!(1); Ok(Value::Bool(matches!(a[0], Value::Bool(_)))) }
        // --- Encoding / Hash ---
        "base64_encode" => { arity!(1); Ok(Value::str_rc(b64_encode(a_text(a, 0, "BASE64_ENCODE")?.as_bytes()))) }
        "base64_decode" => {
            arity!(1);
            let bytes = b64_decode(a_text(a, 0, "BASE64_DECODE")?)?;
            match String::from_utf8(bytes) {
                Ok(s) => Ok(Value::str_rc(&s)),
                Err(_) => err("BASE64_DECODE: dekodierte Bytes sind kein gueltiges UTF-8".to_string()),
            }
        }
        // COMPRESS$/DECOMPRESS$: DEFLATE, danach Base64. Der Umweg ueber Base64
        // ist noetig, weil DH-Strings UTF-8 sind -- roher Deflate-Output waere
        // kein gueltiges UTF-8 und liesse sich weder in eine Datei noch durch
        // JSON schleusen. Damit passen Ergebnisse ueberall dorthin, wo heute
        // schon BASE64_ENCODE-Ausgaben stehen (Savegames, Cloud-Slots).
        "compress$" => {
            arity!(1);
            let raw = a_text(a, 0, "COMPRESS$")?;
            let packed = miniz_oxide::deflate::compress_to_vec(raw.as_bytes(), 6);
            Ok(Value::str_rc(b64_encode(&packed)))
        }
        "decompress$" => {
            arity!(1);
            let bytes = b64_decode(a_text(a, 0, "DECOMPRESS$")?)?;
            let raw = miniz_oxide::inflate::decompress_to_vec(&bytes)
                .map_err(|_| "DECOMPRESS$: Daten sind nicht mit COMPRESS$ gepackt".to_string())?;
            match String::from_utf8(raw) {
                Ok(s) => Ok(Value::str_rc(&s)),
                Err(_) => err("DECOMPRESS$: entpackte Bytes sind kein gueltiges UTF-8".to_string()),
            }
        }
        // Rechtschreibung (rechtschreibung.rs): ein Woerterbuch ist ein Handle.
        "spell_load" => {
            arity!(1, 2);
            let dic = a_text(a, 0, "SPELL_LOAD")?;
            let aff = if a.len() > 1 { a_text(a, 1, "SPELL_LOAD")? } else { "" };
            Ok(Value::Int(crate::rechtschreibung::laden(dic, aff)?))
        }
        "spell_system" => {
            arity!(1);
            Ok(Value::Int(crate::rechtschreibung::system(a_text(a, 0, "SPELL_SYSTEM")?)?))
        }
        "spell_languages" => { arity!(0); Ok(new_str_array(crate::rechtschreibung::sprachen())) }
        "spell_language$" => {
            arity!(1);
            Ok(Value::str_rc(crate::rechtschreibung::sprache(a_int(a, 0, "SPELL_LANGUAGE$")?)?))
        }
        "spell_check" => {
            arity!(2);
            Ok(Value::Bool(crate::rechtschreibung::pruefen(a_int(a, 0, "SPELL_CHECK")?, a_text(a, 1, "SPELL_CHECK")?)?))
        }
        "spell_suggest" => {
            arity!(2, 3);
            let max = if a.len() > 2 { a_int(a, 2, "SPELL_SUGGEST")? } else { 8 };
            if max < 1 { return err(format!("SPELL_SUGGEST: hoechstens {} Vorschlaege -- erwartet 1 oder mehr", max)); }
            Ok(new_str_array(crate::rechtschreibung::vorschlaege(a_int(a, 0, "SPELL_SUGGEST")?, a_text(a, 1, "SPELL_SUGGEST")?, max as usize)?))
        }
        "spell_ignore" => {
            arity!(2);
            crate::rechtschreibung::ignorieren(a_int(a, 0, "SPELL_IGNORE")?, a_text(a, 1, "SPELL_IGNORE")?)?;
            Ok(Value::Nil)
        }
        "spell_errors" => {
            arity!(2);
            let f = crate::rechtschreibung::fehler(a_int(a, 0, "SPELL_ERRORS")?, a_text(a, 1, "SPELL_ERRORS")?)?;
            let starts = new_int_array(f.iter().map(|x| x.0 as i64).collect());
            let laengen = new_int_array(f.iter().map(|x| x.1 as i64).collect());
            Ok(Value::Tuple(Rc::new(vec![starts, laengen])))
        }
        "spell_free" => {
            arity!(1);
            crate::rechtschreibung::freigeben(a_int(a, 0, "SPELL_FREE")?)?;
            Ok(Value::Nil)
        }
        "crc32" => { arity!(1); Ok(Value::Int(crc32(a_text(a, 0, "CRC32")?.as_bytes()) as i64)) }
        "hash" => { arity!(1); Ok(Value::Int(fnv1a64(a_text(a, 0, "HASH")?.as_bytes()) as i64)) }
        "red" => { arity!(1); Ok(Value::Int((a_int(a, 0, "RED")? >> 16) & 0xFF)) }
        "green" => { arity!(1); Ok(Value::Int((a_int(a, 0, "GREEN")? >> 8) & 0xFF)) }
        "blue" => { arity!(1); Ok(Value::Int(a_int(a, 0, "BLUE")? & 0xFF)) }
        "alpha" => {
            // Alpha-Anteil einer Farbe. Oberes Byte; 0 == deckend -> 255
            // (passend zur Zeichen-Semantik, siehe col() in graphics.rs).
            arity!(1);
            Ok(Value::Int(crate::farbraum::rgba(a_int(a, 0, "ALPHA")?)[3] as i64))
        }
        "color_lerp" => {
            arity!(3);
            let c1 = a_int(a, 0, "COLOR_LERP")?;
            let c2 = a_int(a, 1, "COLOR_LERP")?;
            let t = a_num(a, 2, "COLOR_LERP")?;
            // Samt Deckkraft (farbraum::mischen); bis 2026.54 fiel sie weg --
            // zwei halb durchsichtige Farben ergaben eine deckende (Bericht 2, B6).
            Ok(Value::Int(crate::farbraum::mischen(c1, c2, t)))
        }
        "hsv" => {
            arity!(3);
            let h = a_num(a, 0, "HSV")?.rem_euclid(360.0);
            // Der Farbton laeuft im Kreis; s und v sind Anteile 0..1 und
            // melden sich ausserhalb (bis 2026.54 still geklemmt, Regel 13).
            let s = crate::argument::bereich(a_num(a, 1, "HSV")?, 0.0, 1.0, "HSV", "s")?;
            let v = crate::argument::bereich(a_num(a, 2, "HSV")?, 0.0, 1.0, "HSV", "v")?;
            let c = v * s;
            let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
            let m = v - c;
            let (r1, g1, b1) = if h < 60.0 { (c, x, 0.0) }
                else if h < 120.0 { (x, c, 0.0) }
                else if h < 180.0 { (0.0, c, x) }
                else if h < 240.0 { (0.0, x, c) }
                else if h < 300.0 { (x, 0.0, c) }
                else { (c, 0.0, x) };
            let u8c = |val: f64| -> i64 { ((val + m) * 255.0 + 0.5).floor() as i64 };
            Ok(Value::Int((u8c(r1) << 16) | (u8c(g1) << 8) | u8c(b1)))
        }
        "padl$" | "padl" | "padr$" | "padr" => {
            // Review-Fund: keine Arity-Pruefung (PADL$("x") indizierte a[1]
            // direkt -> Panic statt Fehlermeldung) und keine Untergrenze fuer
            // `n` (PADL$("x", -1) liess `n - count` als riesigen `take()`-
            // Count durchlaufen -> capacity-overflow-Panic beim Allozieren).
            // Jeder Textbefehl (LEFT$, RIGHT$, MID$, REPEAT$, SPACE$) klemmt
            // eine negative Laenge oder Anzahl auf 0 (Bericht 3, E8).
            let fn_ = if name.starts_with("padl") { "PADL$" } else { "PADR$" };
            if a.len() < 2 || a.len() > 3 {
                return err(format!("{}: erwartet 2 bis 3 Argumente, erhalten {}", fn_, a.len()));
            }
            let s = a_text(a, 0, fn_)?;
            let n = a_int(a, 1, fn_)?.max(0) as usize;
            let fill = if a.len() == 3 {
                let f = a_text(a, 2, fn_)?;
                f.chars().next().unwrap_or(' ')
            } else { ' ' };
            let count = s.chars().count();
            if count >= n { return Ok(Value::str_rc(s)); }
            text_laenge_pruefen(fn_, (n - count).checked_mul(fill.len_utf8()).and_then(|p| p.checked_add(s.len())))?;
            let pad: String = std::iter::repeat(fill).take(n - count).collect();
            let left = name.starts_with("padl");
            Ok(Value::str_rc(&if left { format!("{}{}", pad, s) } else { format!("{}{}", s, pad) }))
        }
        "format$" => { arity!(2); format_one(a_text(a, 1, "FORMAT$")?, &a[0]) }
        "repeat$" => {
            arity!(2);
            let s = a_text(a, 0, "REPEAT$")?;
            // Eine Anzahl unter 0 ist 0 wie in jedem Textbefehl (LEFT$, MID$,
            // PADL$ ...). 2026.54 machte REPEAT$/SPACE$ zum Fehler (Regel 13
            // aus Runde 2); entschieden ist seit 2026.55 Klemmen fuer alle
            // (Bericht 3, E8).
            let n = a_int(a, 1, "REPEAT$")?.max(0) as usize;
            text_laenge_pruefen("REPEAT$", s.len().checked_mul(n))?;
            Ok(Value::str_rc(&s.repeat(n)))
        }
        "space$" | "space" => {
            arity!(1);
            let n = a_int(a, 0, "SPACE$")?.max(0) as usize;   // wie REPEAT$
            text_laenge_pruefen("SPACE$", Some(n))?;
            Ok(Value::str_rc(&" ".repeat(n)))
        }
        "hex$" | "hex" => {
            arity!(1);
            // Eine negative Zahl als 64-Bit-Muster wie das Literal: HEX$(-1) =
            // "FFFFFFFFFFFFFFFF", und VAL("&H" + HEX$(n)) = n. Bis 2026.54 mit
            // Vorzeichen ("-1"), was kein Literal zurueckliest (Bericht 3, C4).
            let n = a_int(a, 0, "HEX$")?;
            Ok(Value::str_rc(&format!("{:X}", n as u64)))
        }
        // --- Map ---
        "mapput" => {
            arity!(3);
            if let Value::Map(m) = &a[0] {
                let k = a_text(a, 1, "MAPPUT")?;
                let v = coerce_map_value(&a[2], &m.borrow().value_type, "MAPPUT")?;
                m.borrow_mut().put_str(k, v);
                Ok(Value::Nil)
            } else { err(crate::argument::erwartet("MAPPUT", "MAP", Some(1), &a[0])) }
        }
        "mapget" => {
            arity!(2);
            if let Value::Map(m) = &a[0] {
                let k = a_text(a, 1, "MAPGET")?;
                m.borrow().get(k).cloned().ok_or_else(|| crate::argument::schluessel_fehlt("MAPGET", k, "MAP_HAS", "MAP_GET_OR"))
            } else { err(crate::argument::erwartet("MAPGET", "MAP", Some(1), &a[0])) }
        }
        "mapgetor" => {
            arity!(3);
            if let Value::Map(m) = &a[0] {
                let k = a_text(a, 1, "MAPGETOR")?;
                // Die Vorgabe passt sich dem Werttyp an wie bei MAP_PUT
                // (bis 2026.54 kam ein Text aus einer MAP OF INTEGER, E1).
                let vorgabe = coerce_map_value(&a[2], &m.borrow().value_type, "MAPGETOR")?;
                Ok(m.borrow().get(k).cloned().unwrap_or(vorgabe))
            } else { err(crate::argument::erwartet("MAPGETOR", "MAP", Some(1), &a[0])) }
        }
        "maphas" => {
            arity!(2);
            if let Value::Map(m) = &a[0] {
                Ok(Value::Bool(m.borrow().get(a_text(a, 1, "MAPHAS")?).is_some()))
            } else { err(crate::argument::erwartet("MAPHAS", "MAP", Some(1), &a[0])) }
        }
        "mapremove" => {
            arity!(2);
            if let Value::Map(m) = &a[0] {
                Ok(Value::Bool(m.borrow_mut().remove(a_text(a, 1, "MAPREMOVE")?)))
            } else { err(crate::argument::erwartet("MAPREMOVE", "MAP", Some(1), &a[0])) }
        }
        "mapsize" => {
            arity!(1);
            if let Value::Map(m) = &a[0] { Ok(Value::Int(m.borrow().len() as i64)) }
            else { err(crate::argument::erwartet("MAPSIZE", "MAP", Some(1), &a[0])) }
        }
        "mapkeys" => {
            arity!(1);
            if let Value::Map(m) = &a[0] {
                Ok(new_str_array(m.borrow().entries().iter().map(|(k, _)| k.clone()).collect()))
            } else { err(crate::argument::erwartet("MAPKEYS", "MAP", Some(1), &a[0])) }
        }
        "mapclear" => {
            arity!(1);
            if let Value::Map(m) = &a[0] { m.borrow_mut().clear(); Ok(Value::Nil) }
            else { err(crate::argument::erwartet("MAPCLEAR", "MAP", Some(1), &a[0])) }
        }
        "mapvalues" => {
            arity!(1);
            if let Value::Map(m) = &a[0] {
                let m = m.borrow();
                let vals: Vec<Value> = m.entries().iter().map(|(_, v)| v.clone()).collect();
                let n = vals.len() as i64;
                let mut arr = DhArray::new(m.value_type.clone(), vec![n], || type_default(&m.value_type));
                for (i, v) in vals.into_iter().enumerate() { arr.cells.set(i, v); }
                Ok(Value::Array(Rc::new(RefCell::new(arr))))
            } else { err(crate::argument::erwartet("MAPVALUES", "MAP", Some(1), &a[0])) }
        }
        // `FOR EACH k, v IN x`: der Compiler schiebt den Behaelter hier durch.
        // Eine MAP liefert ihre PAARE (nicht die Schluessel wie bei einer
        // Variablen) -- alles andere geht unveraendert weiter, damit auch
        // ein Tupel/Array aus 2-Tupeln passt.
        // Ein Lambda mit kopierten Locals: Name der erzeugten Funktion, dann
        // die Werte (der Compiler emittiert den Aufruf, siehe expr_lambda).
        "__closure" => {
            let name = match a.first() {
                Some(Value::Str(n)) => Rc::from(n.as_str()),
                _ => return err("__closure: erwartet den Funktionsnamen".to_string()),
            };
            Ok(Value::Closure(Rc::new((name, a[1..].to_vec()))))
        }
        "__paare" => {
            arity!(1);
            if matches!(&a[0], Value::Map(_)) { return call_inner("mapitems", a); }
            Ok(a[0].clone())
        }
        "mapitems" => {
            arity!(1);
            if let Value::Map(m) = &a[0] {
                let m = m.borrow();
                let items: Vec<Value> = m.entries().iter()
                    .map(|(k, v)| Value::Tuple(Rc::new(vec![Value::str_rc(k), v.clone()]))).collect();
                let n = items.len() as i64;
                let mut arr = DhArray::new("tuple".to_string(), vec![n], || Value::Tuple(Rc::new(vec![])));
                for (i, v) in items.into_iter().enumerate() { arr.cells.set(i, v); }
                Ok(Value::Array(Rc::new(RefCell::new(arr))))
            } else { err(crate::argument::erwartet("MAPITEMS", "MAP", Some(1), &a[0])) }
        }
        // --- Array ---
        "sort" => {
            // SORT(arr) aufsteigend, SORT(arr, descending?) BOOL-Flag.
            // SORT(arr, comparator-FUNCREF) wird vorher in vm.rs abgefangen
            // (braucht die VM, um die User-Funktion zu rufen).
            if a.is_empty() || a.len() > 2 {
                return err(format!("SORT: erwartet 1 bis 2 Argumente, erhalten {}", a.len()));
            }
            let desc = match a.get(1) {
                None => false,
                Some(Value::Bool(b)) => *b,
                Some(v @ (Value::Int(_) | Value::Float(_))) => need_flag(v, "SORT")?,
                Some(_) => return err("SORT: 2. Argument muss BOOLEAN (absteigend) oder FUNCREF (Comparator) sein".to_string()),
            };
            if let Value::Array(arr) = &a[0] {
                let mut arr = arr.borrow_mut();
                if !matches!(arr.element_type.as_str(), "integer" | "float" | "string") {
                    return err("SORT: nur ARRAY OF INTEGER/FLOAT/STRING".to_string());
                }
                if arr.dims.len() != 1 { return err("SORT: nur 1D-Arrays".to_string()); }
                match &mut arr.cells {
                    Cells::Int(v) => v.sort_unstable(),
                    Cells::Float(v) => v.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)),
                    Cells::Val(v) => v.sort_by(|x, y| cmp_value(x, y)),
                }
                if desc { arr.cells.reverse(); }
                Ok(Value::Nil)
            } else { err(crate::argument::erwartet("SORT", "ARRAY", Some(1), &a[0])) }
        }
        // Umlaute beim Grundbuchstaben, "Datei 9" vor "Datei 10" (sortierung.rs).
        "array_sort_natural" => {
            if a.is_empty() || a.len() > 2 {
                return err(format!("ARRAY_SORT_NATURAL: erwartet 1 bis 2 Argumente, erhalten {}", a.len()));
            }
            let absteigend = if a.len() > 1 { crate::argument::a_boolean(a, 1, "ARRAY_SORT_NATURAL")? } else { false };
            let Value::Array(arr) = &a[0] else { return err(crate::argument::erwartet("ARRAY_SORT_NATURAL", "ARRAY OF STRING", Some(1), &a[0])) };
            let mut arr = arr.borrow_mut();
            if arr.element_type != "string" { return err("ARRAY_SORT_NATURAL: nur ARRAY OF STRING".to_string()); }
            if arr.dims.len() != 1 { return err("ARRAY_SORT_NATURAL: nur 1D-Arrays".to_string()); }
            if let Cells::Val(v) = &mut arr.cells {
                crate::sortierung::sortieren(v, |x| if let Value::Str(s) = x { s.as_ref() } else { "" });
            }
            if absteigend { arr.cells.reverse(); }
            Ok(Value::Nil)
        }
        "text_compare" => {
            arity!(2);
            let (x, y) = (crate::argument::a_text(a, 0, "TEXT_COMPARE")?, crate::argument::a_text(a, 1, "TEXT_COMPARE")?);
            Ok(Value::Int(crate::sortierung::vergleichen(x, y) as i64))
        }
        "reverse" => {
            arity!(1);
            if let Value::Array(arr) = &a[0] {
                let mut arr = arr.borrow_mut();
                if arr.dims.len() != 1 { return err("REVERSE: nur 1D-Arrays".to_string()); }
                arr.cells.reverse();
                Ok(Value::Nil)
            } else { err(crate::argument::erwartet("REVERSE", "ARRAY", Some(1), &a[0])) }
        }
        "array_indexof" => {
            arity!(2);
            if let Value::Array(arr) = &a[0] {
                let arr = arr.borrow();
                if arr.dims.len() != 1 { return err("ARRAY_INDEXOF: nur 1D".to_string()); }
                // Mit eigener Untergrenze zaehlt das Ergebnis wie der Index,
                // und "nicht gefunden" ist LBOUND - 1 (bei 0 also wie immer -1).
                let lo = arr.unten_von(0);
                for (i, v) in arr.cells.iter().enumerate() {
                    if value_eq(&v, &a[1]) { return Ok(Value::Int(lo + i as i64)); }
                }
                Ok(Value::Int(lo - 1))
            } else { err(crate::argument::erwartet("ARRAY_INDEXOF", "ARRAY", Some(1), &a[0])) }
        }
        // --- Array-Aggregate (1D) ---
        "array_sum" => {
            arity!(1);
            let arr = numeric_1d_array(&a[0], "ARRAY_SUM")?;
            // Ein leeres Feld ohne Typ (eine leere Comprehension) summiert
            // sich wie eines aus Ganzzahlen zu 0.
            if arr.element_type == "integer" || arr.element_type == "any" {
                let mut s: i64 = 0;
                // Ueberlauf -> Fehler (konsistent mit Skalar-Arithmetik).
                for v in arr.cells.iter() {
                    match v {
                        Value::Int(i) => s = s.checked_add(i).ok_or_else(||
                            "ARRAY_SUM: Ganzzahl-Ueberlauf (INTEGER ist 64-bit)".to_string())?,
                        _ => return err("ARRAY_SUM: nicht-INTEGER-Element".to_string()),
                    }
                }
                Ok(Value::Int(s))
            } else {
                // fold ab 0.0: `sum()` beginnt bei -0.0, und ein leeres
                // ARRAY OF FLOAT ergab so "-0.0".
                Ok(Value::Float(arr.cells.iter().fold(0.0, |s, v| s + as_f64(&v))))
            }
        }
        "array_avg" => {
            arity!(1);
            let arr = numeric_1d_array(&a[0], "ARRAY_AVG")?;
            let n = arr.cells.len();
            if n == 0 { return err("ARRAY_AVG: Array ist leer".to_string()); }
            let s: f64 = arr.cells.iter().map(|v| as_f64(&v)).sum();
            Ok(Value::Float(s / n as f64))
        }
        "array_min" | "array_max" => {
            arity!(1);
            let fn_ = name.to_uppercase();
            let arr = numeric_1d_array(&a[0], &fn_)?;
            if arr.cells.is_empty() { return err(format!("{}: Array ist leer", fn_)); }
            let want_min = name == "array_min";
            let mut best = arr.cells.get(0);
            for i in 1..arr.cells.len() {
                let v = arr.cells.get(i);
                let o = crate::value::zahl_ordnung(&v, &best);
                let take = if want_min { o == Some(std::cmp::Ordering::Less) } else { o == Some(std::cmp::Ordering::Greater) };
                if take { best = v; }
            }
            Ok(best)
        }
        "array_fill" => {
            arity!(2);
            if let Value::Array(arr) = &a[0] {
                let et = arr.borrow().element_type.clone();
                let v = coerce_elem(a[1].clone(), &et, "ARRAY_FILL")?;
                let mut arr = arr.borrow_mut();
                match (&mut arr.cells, &v) {
                    (Cells::Int(vec), Value::Int(x)) => vec.fill(*x),
                    (Cells::Float(vec), Value::Float(x)) => vec.fill(*x),
                    (Cells::Float(vec), Value::Int(x)) => vec.fill(*x as f64),
                    (cells, _) => { let n = cells.len(); for i in 0..n { cells.set(i, v.clone()); } }
                }
                Ok(Value::Nil)
            } else { err(crate::argument::erwartet("ARRAY_FILL", "ARRAY", Some(1), &a[0])) }
        }
        "array_copy" => {
            arity!(1);
            if let Value::Array(arr) = &a[0] {
                let arr = arr.borrow();
                let new = DhArray {
                    element_type: arr.element_type.clone(),
                    dims: arr.dims.clone(),
                    strides: arr.strides.clone(),
                    cells: arr.cells.clone(),
                    unten: arr.unten.clone(),
                };
                Ok(Value::Array(Rc::new(RefCell::new(new))))
            } else { err(crate::argument::erwartet("ARRAY_COPY", "ARRAY", Some(1), &a[0])) }
        }
        // --- Dynamische 1D-Arrays (wachsen/schrumpfen) ---
        // Mutieren das Array IN PLACE: values + dims=[len] + strides=[1].
        "array_push" => {
            arity!(2);
            if let Value::Array(arr) = &a[0] {
                // Alles unter EINER Leihe: coerce_elem ruft keinen fremden
                // Code, also braucht der Elementtyp keine Kopie.
                let mut b = arr.borrow_mut();
                if b.dims.len() != 1 { return err("ARRAY_PUSH: nur 1D-Arrays".to_string()); }
                let v = coerce_elem(a[1].clone(), &b.element_type, "ARRAY_PUSH")?;
                b.cells.push(v);
                Ok(Value::Int(laenge_setzen(&mut b)))
            } else { err(crate::argument::erwartet("ARRAY_PUSH", "ARRAY", Some(1), &a[0])) }
        }
        "array_pop" => {
            arity!(1);
            if let Value::Array(arr) = &a[0] {
                let mut b = arr.borrow_mut();
                if b.dims.len() != 1 { return err("ARRAY_POP: nur 1D-Arrays".to_string()); }
                match b.cells.pop() {
                    Some(v) => { laenge_setzen(&mut b); Ok(v) }
                    None => err("ARRAY_POP: Array ist leer".to_string()),
                }
            } else { err(crate::argument::erwartet("ARRAY_POP", "ARRAY", Some(1), &a[0])) }
        }
        "array_insert" => {
            arity!(3);
            if let Value::Array(arr) = &a[0] {
                let mut b = arr.borrow_mut();
                if b.dims.len() != 1 { return err("ARRAY_INSERT: nur 1D-Arrays".to_string()); }
                let idx = crate::argument::a_index(a, 1, "ARRAY_INSERT")?;
                let v = coerce_elem(a[2].clone(), &b.element_type, "ARRAY_INSERT")?;
                let n = b.cells.len() as i64;
                let lo = b.unten_von(0);
                let rel = idx.wrapping_sub(lo);
                if rel < 0 || rel > n { return err(crate::argument::index_ausserhalb_ab("ARRAY_INSERT", "Index", idx, lo, n as usize + 1)); }
                b.cells.insert(rel as usize, v);
                Ok(Value::Int(laenge_setzen(&mut b)))
            } else { err(crate::argument::erwartet("ARRAY_INSERT", "ARRAY", Some(1), &a[0])) }
        }
        "array_remove_at" => {
            arity!(2);
            if let Value::Array(arr) = &a[0] {
                { let b = arr.borrow(); if b.dims.len() != 1 { return err("ARRAY_REMOVE_AT: nur 1D-Arrays".to_string()); } }
                let idx = crate::argument::a_index(a, 1, "ARRAY_REMOVE_AT")?;
                let mut b = arr.borrow_mut();
                let n = b.cells.len() as i64;
                let lo = b.unten_von(0);
                let rel = idx.wrapping_sub(lo);
                if rel < 0 || rel >= n { return err(crate::argument::index_ausserhalb_ab("ARRAY_REMOVE_AT", "Index", idx, lo, n as usize)); }
                let v = b.cells.remove(rel as usize);
                laenge_setzen(&mut b);
                Ok(v)
            } else { err(crate::argument::erwartet("ARRAY_REMOVE_AT", "ARRAY", Some(1), &a[0])) }
        }
        "redim" => {
            // REDIM(arr, neue_laenge): 1D-Array vergroessern (mit Typ-Default
            // auffuellen) oder verkleinern (abschneiden), Bestand bleibt erhalten.
            arity!(2);
            if let Value::Array(arr) = &a[0] {
                let et = { let b = arr.borrow(); if b.dims.len() != 1 { return err("REDIM: nur 1D-Arrays".to_string()); } b.element_type.clone() };
                let new_len = crate::argument::a_index(a, 1, "REDIM")?;
                if new_len < 0 { return err("REDIM: Groesse darf nicht negativ sein".to_string()); }
                elemente_pruefen("REDIM", new_len)?;
                let mut b = arr.borrow_mut();
                let cur = b.cells.len() as i64;
                if new_len < cur {
                    b.cells.truncate(new_len as usize);
                } else {
                    for _ in cur..new_len { b.cells.push(type_default(&et)); }
                }
                laenge_setzen(&mut b);
                Ok(Value::Nil)
            } else { err(crate::argument::erwartet("REDIM", "ARRAY", Some(1), &a[0])) }
        }
        "collides" => {
            arity!(8);
            let mut n = [0f64; 8];
            for i in 0..8 { n[i] = need_num(&a[i], "COLLIDES")?; }
            Ok(Value::Bool(n[0] < n[4] + n[6] && n[0] + n[2] > n[4] && n[1] < n[5] + n[7] && n[1] + n[3] > n[5]))
        }
        // --- Strings ---
        "left$" | "left" => {
            arity!(2);
            let s = a_text(a, 0, "LEFT$")?;
            let n = a_int(a, 1, "LEFT$")?.max(0) as usize;
            text_anmelden(&a[0]);
            Ok(Value::str_stueck(&s[..zeichen_stelle(s, n)]))
        }
        "right$" | "right" => {
            arity!(2);
            let s = a_text(a, 0, "RIGHT$")?;
            let n = a_int(a, 1, "RIGHT$")?;
            if n <= 0 { return Ok(Value::str_rc("")); }
            text_anmelden(&a[0]);
            let anzahl = zeichen_zahl(s);
            let n = (n as usize).min(anzahl);
            Ok(Value::str_stueck(&s[zeichen_stelle(s, anzahl - n)..]))
        }
        "mid$" | "mid" => {
            if a.len() < 2 || a.len() > 3 { return err(format!("MID$: erwartet 2 bis 3 Argumente, erhalten {}", a.len())); }
            let s = a_text(a, 0, "MID$")?;
            let start = a_int(a, 1, "MID$")?.max(0) as usize;
            text_anmelden(&a[0]);
            // Hinter dem Ende beginnt der leere Rest -- wie vorher, als die
            // Stelle auf die Zeichenzahl geklemmt wurde.
            let rest = &s[zeichen_stelle(s, start)..];
            if a.len() == 3 {
                let cnt = a_int(a, 2, "MID$")?.max(0) as usize;
                Ok(Value::str_stueck(&rest[..zeichen_stelle(rest, cnt)]))
            } else {
                Ok(Value::str_rc(rest))
            }
        }
        "instr" => {
            if a.len() < 2 || a.len() > 3 { return err(format!("INSTR: erwartet 2 bis 3 Argumente, erhalten {}", a.len())); }
            if a.len() == 3 && matches!(a[0], Value::Int(_)) && matches!(a[1], Value::Str(_)) {
                return err("INSTR: die Startstelle steht in Drachenhauch HINTEN -- INSTR(text, suche, start), und gezaehlt wird ab 0 (nicht gefunden = -1)".to_string());
            }
            let hay = a_text(a, 0, "INSTR")?;
            let needle = a_text(a, 1, "INSTR")?;
            let start = if a.len() == 3 { a_int(a, 2, "INSTR")?.max(0) as usize } else { 0 };
            text_anmelden(&a[0]);
            // 0-basiert in *Zeichen*. Gesucht wird auf den Bytes (ein Treffer
            // in UTF-8 ist immer einer auf Zeichengrenzen), die Stelle dann in
            // Zeichen zurueckgerechnet.
            // Start genau am Ende ist erlaubt (leere Suche findet dort),
            // dahinter -> -1, auch bei leerem Suchstring (wie Python
            // str.find).
            let ab = match zeichen_stelle_genau(hay, start) {
                Some(b) => b,
                None => return Ok(Value::Int(-1)),
            };
            match hay[ab..].find(needle) {
                Some(off) => Ok(Value::Int(zeichen_vor(hay, ab + off, || start + zeichen_zahl(&hay[ab..ab + off])) as i64)),
                None => Ok(Value::Int(-1)),
            }
        }
        "instrrev" => {
            // Die LETZTE Fundstelle, 0-basiert in Zeichen wie INSTR; mit
            // `start` die letzte, die dort oder davor beginnt (VB InStrRev,
            // Pythons str.rfind). Gemeldet beim Dogfooding (2026-10-09):
            // ohne den Befehl brauchte ein Umbruch an der letzten Wortgrenze
            // eine eigene Schleife.
            if a.len() < 2 || a.len() > 3 { return err(format!("INSTRREV: erwartet 2 bis 3 Argumente, erhalten {}", a.len())); }
            let hay = a_text(a, 0, "INSTRREV")?;
            let needle = a_text(a, 1, "INSTRREV")?;
            text_anmelden(&a[0]);
            let bis = if a.len() == 3 {
                let s = a_int(a, 2, "INSTRREV")?;
                if s < 0 { return Ok(Value::Int(-1)); }
                zeichen_stelle(hay, s as usize)
            } else { hay.len() };
            match hay.rmatch_indices(needle).find(|(o, _)| *o <= bis) {
                Some((o, _)) => Ok(Value::Int(zeichen_vor(hay, o, || zeichen_zahl(&hay[..o])) as i64)),
                None => Ok(Value::Int(-1)),
            }
        }
        "replace$" | "replace" => {
            arity!(3);
            let s = a_text(a, 0, "REPLACE$")?;
            let old = a_text(a, 1, "REPLACE$")?;
            let new = a_text(a, 2, "REPLACE$")?;
            Ok(Value::str_rc(&if old.is_empty() { s.to_string() } else { s.replace(old, new) }))
        }
        "trim$" | "trim" => { arity!(1); Ok(Value::str_rc(a_text(a, 0, "TRIM$")?.trim())) }
        "split$" | "split" => {
            arity!(2);
            let s = a_text(a, 0, "SPLIT$")?;
            let delim = a_text(a, 1, "SPLIT$")?;
            let parts: Vec<String> = if delim.is_empty() {
                s.chars().map(|c| c.to_string()).collect()
            } else {
                s.split(delim).map(|x| x.to_string()).collect()
            };
            Ok(new_str_array(parts))
        }
        "join$" | "join" => {
            arity!(2);
            if let Value::Array(arr) = &a[0] {
                let arr = arr.borrow();
                // Texte, Zahlen und Wahrheitswerte -- je wie STR$ geschrieben.
                // Vorher nur ARRAY OF STRING: wer Zahlen verbinden wollte,
                // musste sie erst einzeln umwandeln (Glutfaden, 2026-10-15).
                if arr.cells.iter().any(|v| !matches!(v, Value::Str(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) {
                    return err("JOIN$: Feld aus Texten, Zahlen oder Wahrheitswerten noetig".to_string());
                }
                let delim = a_text(a, 1, "JOIN$")?;
                let parts: Vec<String> = arr.cells.iter().map(|v| match v { Value::Str(s) => s.to_string(), o => o.fmt() }).collect();
                Ok(Value::str_rc(&parts.join(delim)))
            } else { err("JOIN$: erwartet ein Feld".to_string()) }
        }
        // --- String-Erweiterungen (WP3) ---
        "ltrim$" | "ltrim" => { arity!(1); Ok(Value::str_rc(a_text(a, 0, "LTRIM$")?.trim_start())) }
        "rtrim$" | "rtrim" => { arity!(1); Ok(Value::str_rc(a_text(a, 0, "RTRIM$")?.trim_end())) }
        "text_visual$" => {
            // Der Text so, wie er dasteht: Rechts-nach-links-Stuecke umgedreht,
            // Arabisch in seinen Formen. Fuer eigene Ausgaben (PDF, Dateien).
            arity!(1, 2);
            let s = a_text(a, 0, "TEXT_VISUAL$")?;
            let aus = if a.len() == 2 {
                match a_text(a, 1, "TEXT_VISUAL$")?.to_lowercase().as_str() {
                    "auto" | "" => crate::schreibrichtung::anzeige(&s),
                    "rtl" | "rechts" | "right" => crate::schreibrichtung::anzeige_mit(&s, true),
                    "ltr" | "links" | "left" => crate::schreibrichtung::anzeige_mit(&s, false),
                    r => return err(format!("TEXT_VISUAL$: Richtung '{}' gibt es nicht -- moeglich sind auto, rtl (right/rechts), ltr (left/links)", r)),
                }
            } else { crate::schreibrichtung::anzeige(&s) };
            Ok(Value::str_rc(aus))
        }
        "reverse$" => { arity!(1); Ok(Value::str_rc(a_text(a, 0, "REVERSE$")?.chars().rev().collect::<String>())) }
        "startswith" => { arity!(2); Ok(Value::Bool(a_text(a, 0, "STARTSWITH")?.starts_with(a_text(a, 1, "STARTSWITH")?))) }
        "endswith" => { arity!(2); Ok(Value::Bool(a_text(a, 0, "ENDSWITH")?.ends_with(a_text(a, 1, "ENDSWITH")?))) }
        "contains" => { arity!(2); Ok(Value::Bool(a_text(a, 0, "CONTAINS")?.contains(a_text(a, 1, "CONTAINS")?))) }
        "count" => {
            // COUNT(text$, teil$) -> Anzahl nicht-ueberlappender Vorkommen.
            arity!(2);
            let hay = a_text(a, 0, "COUNT")?;
            let needle = a_text(a, 1, "COUNT")?;
            Ok(Value::Int(if needle.is_empty() { 0 } else { hay.matches(needle).count() as i64 }))
        }
        "title$" | "title" => {
            // TITLE$(s$) -> Anfangsbuchstabe jedes Wortes gross, Rest klein.
            arity!(1);
            let s = a_text(a, 0, "TITLE$")?;
            let mut out = String::with_capacity(s.len());
            let mut start = true;   // Wortanfang
            for ch in s.chars() {
                if ch.is_whitespace() {
                    start = true;
                    out.push(ch);
                } else if start {
                    out.extend(ch.to_uppercase());
                    start = false;
                } else {
                    out.extend(ch.to_lowercase());
                }
            }
            Ok(Value::str_rc(&out))
        }
        "camel$" | "camel" | "snake$" | "snake" | "pascal$" | "pascal" => {
            // Schreibweisen fuer Bezeichner: aus "hallo welt", "HalloWelt",
            // "hallo_welt" oder "hallo-welt" wird helloWelt / hallo_welt /
            // HalloWelt. Woerter trennen Leerraum, _ und -, dazu der Wechsel
            // von klein auf gross und das Ende einer Abkuerzung (HTTPServer).
            arity!(1);
            let art = name.trim_end_matches('$');
            let f = match art { "camel" => "CAMEL$", "snake" => "SNAKE$", _ => "PASCAL$" };
            let woerter = woerter_fuer_bezeichner(a_text(a, 0, f)?);
            let gross = |w: &str| -> String {
                let mut c = w.chars();
                match c.next() {
                    Some(e) => e.to_uppercase().chain(c.flat_map(|x| x.to_lowercase())).collect(),
                    None => String::new(),
                }
            };
            let out: String = match art {
                "snake" => woerter.iter().map(|w| w.to_lowercase()).collect::<Vec<_>>().join("_"),
                "pascal" => woerter.iter().map(|w| gross(w)).collect(),
                _ => woerter.iter().enumerate()
                    .map(|(i, w)| if i == 0 { w.to_lowercase() } else { gross(w) }).collect(),
            };
            Ok(Value::str_rc(out))
        }
        "between$" => {
            // BETWEEN$(text$, links$, rechts$ [, ab]) -> was zwischen dem ersten
            // `links` (ab Zeichen `ab`, 0-basiert wie MID$) und dem naechsten
            // `rechts` danach steht; "" wenn eins fehlt.
            if a.len() < 3 || a.len() > 4 { return Err(crate::vm::falsche_argumente("BETWEEN$", a.len())); }
            let s = a_text(a, 0, "BETWEEN$")?;
            let (l, r) = (a_text(a, 1, "BETWEEN$")?, a_text(a, 2, "BETWEEN$")?);
            if l.is_empty() || r.is_empty() { return Err("BETWEEN$: die Markierungen duerfen nicht leer sein".into()); }
            let ab = if a.len() == 4 { a_int(a, 3, "BETWEEN$")?.max(0) as usize } else { 0 };
            text_anmelden(&a[0]);
            let start = zeichen_stelle(s, ab);
            Ok(Value::str_rc(match zwischen(s, start, l, r) {
                Some((von, bis)) => &s[von..bis],
                None => "",
            }))
        }
        "replace_between$" => {
            // REPLACE_BETWEEN$(text$, links$, rechts$, neu$) -> jedes Stueck
            // zwischen links und rechts ersetzt; die Markierungen bleiben.
            arity!(4);
            let s = a_text(a, 0, "REPLACE_BETWEEN$")?;
            let (l, r) = (a_text(a, 1, "REPLACE_BETWEEN$")?, a_text(a, 2, "REPLACE_BETWEEN$")?);
            let neu = a_text(a, 3, "REPLACE_BETWEEN$")?;
            if l.is_empty() || r.is_empty() { return Err("REPLACE_BETWEEN$: die Markierungen duerfen nicht leer sein".into()); }
            let mut out = String::with_capacity(s.len());
            let mut pos = 0;
            while let Some((von, bis)) = zwischen(s, pos, l, r) {
                out.push_str(&s[pos..von]);
                out.push_str(neu);
                out.push_str(r);
                pos = bis + r.len();
            }
            out.push_str(&s[pos..]);
            Ok(Value::str_rc(out))
        }
        "nospaces$" => {
            // NOSPACES$(s$) -> ohne jeden Leerraum (Leerzeichen, Tabulator,
            // Umbruch) -- fuer Eingaben wie "12 34 56" oder "DE89 3704 ...".
            arity!(1);
            let s = a_text(a, 0, "NOSPACES$")?;
            Ok(Value::str_rc(s.chars().filter(|c| !c.is_whitespace()).collect::<String>()))
        }
        "bin$" | "bin" => {
            arity!(1);
            let n = a_int(a, 0, "BIN$")?;
            Ok(Value::str_rc(&format!("{:b}", n as u64)))   // wie HEX$: 64-Bit-Muster
        }
        "oct$" | "oct" => {
            arity!(1);
            let n = a_int(a, 0, "OCT$")?;
            Ok(Value::str_rc(&format!("{:o}", n as u64)))   // wie HEX$: 64-Bit-Muster
        }
        "isnumeric" => { arity!(1); Ok(Value::Bool(parse_number(a_text(a, 0, "ISNUMERIC")?).is_some())) }
        "tryval" => {
            arity!(2);
            let s = a_text(a, 0, "TRYVAL")?;
            if !is_num(&a[1]) { return err("TRYVAL: default muss eine Zahl sein".to_string()); }
            Ok(parse_number(s).unwrap_or_else(|| a[1].clone()))
        }
        // ===== Modul: vec2 =====
        "vec2_new" => { arity!(2); Ok(Value::Vec2(a_num(a, 0, "VEC2_NEW")?, a_num(a, 1, "VEC2_NEW")?)) }
        "vec2_zero" => { arity!(0); Ok(Value::Vec2(0.0, 0.0)) }
        "vec2_x" => { arity!(1); Ok(Value::Float(vec2(&a[0], "VEC2_X")?.0)) }
        "vec2_y" => { arity!(1); Ok(Value::Float(vec2(&a[0], "VEC2_Y")?.1)) }
        "vec2_length" => { arity!(1); let (x, y) = vec2(&a[0], "VEC2_LENGTH")?; Ok(Value::Float(x.hypot(y))) }
        "vec2_length_sq" => { arity!(1); let (x, y) = vec2(&a[0], "VEC2_LENGTH_SQ")?; Ok(Value::Float(x * x + y * y)) }
        "vec2_normalize" => {
            arity!(1); let (x, y) = vec2(&a[0], "VEC2_NORMALIZE")?;
            let l = x.hypot(y);
            Ok(if l == 0.0 { Value::Vec2(0.0, 0.0) } else { Value::Vec2(x / l, y / l) })
        }
        "vec2_dot" => { arity!(2); let (ax, ay) = vec2(&a[0], "VEC2_DOT")?; let (bx, by) = vec2(&a[1], "VEC2_DOT")?; Ok(Value::Float(ax * bx + ay * by)) }
        "vec2_cross" => { arity!(2); let (ax, ay) = vec2(&a[0], "VEC2_CROSS")?; let (bx, by) = vec2(&a[1], "VEC2_CROSS")?; Ok(Value::Float(ax * by - ay * bx)) }
        "vec2_distance" => { arity!(2); let (ax, ay) = vec2(&a[0], "VEC2_DISTANCE")?; let (bx, by) = vec2(&a[1], "VEC2_DISTANCE")?; Ok(Value::Float((ax - bx).hypot(ay - by))) }
        "vec2_lerp" => {
            arity!(3); let (ax, ay) = vec2(&a[0], "VEC2_LERP")?; let (bx, by) = vec2(&a[1], "VEC2_LERP")?; let t = a_num(a, 2, "VEC2_LERP")?;
            Ok(Value::Vec2(ax + (bx - ax) * t, ay + (by - ay) * t))
        }
        "vec2_perp" => { arity!(1); let (x, y) = vec2(&a[0], "VEC2_PERP")?; Ok(Value::Vec2(-y, x)) }
        "vec2_reflect" => {
            arity!(2); let (vx, vy) = vec2(&a[0], "VEC2_REFLECT")?; let (nx, ny) = vec2(&a[1], "VEC2_REFLECT")?;
            let nlen2 = nx * nx + ny * ny;
            if nlen2 == 0.0 { return Ok(Value::Vec2(vx, vy)); }
            let dot = (vx * nx + vy * ny) / nlen2;
            Ok(Value::Vec2(vx - 2.0 * dot * nx, vy - 2.0 * dot * ny))
        }
        "vec2_angle" => { arity!(1); let (x, y) = vec2(&a[0], "VEC2_ANGLE")?; Ok(Value::Float(y.atan2(x))) }
        "vec2_from_angle" => { arity!(2); let an = a_num(a, 0, "VEC2_FROM_ANGLE")?; let len = a_num(a, 1, "VEC2_FROM_ANGLE")?; Ok(Value::Vec2(an.cos() * len, an.sin() * len)) }

        // ===== Modul: m3d (VEC3/VEC4/QUAT/MAT4) =====
        // --- VEC3 ---
        "vec3_new" => { arity!(3); Ok(Value::Vec3(need_num(&a[0],"VEC3_NEW")? as f32, need_num(&a[1],"VEC3_NEW")? as f32, need_num(&a[2],"VEC3_NEW")? as f32)) }
        "vec3_zero" => { arity!(0); Ok(Value::Vec3(0.0,0.0,0.0)) }
        "vec3_x" => { arity!(1); Ok(Value::Float(vec3(&a[0],"VEC3_X")?.0 as f64)) }
        "vec3_y" => { arity!(1); Ok(Value::Float(vec3(&a[0],"VEC3_Y")?.1 as f64)) }
        "vec3_z" => { arity!(1); Ok(Value::Float(vec3(&a[0],"VEC3_Z")?.2 as f64)) }
        "vec3_length" => { arity!(1); let (x,y,z)=vec3(&a[0],"VEC3_LENGTH")?; Ok(Value::Float(((x*x+y*y+z*z).sqrt()) as f64)) }
        "vec3_length_sq" => { arity!(1); let (x,y,z)=vec3(&a[0],"VEC3_LENGTH_SQ")?; Ok(Value::Float((x*x+y*y+z*z) as f64)) }
        "vec3_normalize" => { arity!(1); let (x,y,z)=normalize3(vec3(&a[0],"VEC3_NORMALIZE")?); Ok(Value::Vec3(x,y,z)) }
        "vec3_dot" => { arity!(2); Ok(Value::Float(dot3(vec3(&a[0],"VEC3_DOT")?, vec3(&a[1],"VEC3_DOT")?) as f64)) }
        "vec3_cross" => { arity!(2); let (x,y,z)=cross3(vec3(&a[0],"VEC3_CROSS")?, vec3(&a[1],"VEC3_CROSS")?); Ok(Value::Vec3(x,y,z)) }
        "vec3_distance" => { arity!(2); let d=sub3(vec3(&a[0],"VEC3_DISTANCE")?, vec3(&a[1],"VEC3_DISTANCE")?); Ok(Value::Float((d.0*d.0+d.1*d.1+d.2*d.2).sqrt() as f64)) }
        "vec3_lerp" => { arity!(3); let (ax,ay,az)=vec3(&a[0],"VEC3_LERP")?; let (bx,by,bz)=vec3(&a[1],"VEC3_LERP")?; let t=need_num(&a[2],"VEC3_LERP")? as f32; Ok(Value::Vec3(ax+(bx-ax)*t, ay+(by-ay)*t, az+(bz-az)*t)) }
        "vec3_neg" => { arity!(1); let (x,y,z)=vec3(&a[0],"VEC3_NEG")?; Ok(Value::Vec3(-x,-y,-z)) }
        "vec3_scale" => { arity!(2); let (x,y,z)=vec3(&a[0],"VEC3_SCALE")?; let s=need_num(&a[1],"VEC3_SCALE")? as f32; Ok(Value::Vec3(x*s,y*s,z*s)) }
        "vec3_reflect" => { arity!(2); let v=vec3(&a[0],"VEC3_REFLECT")?; let n=vec3(&a[1],"VEC3_REFLECT")?; let nl2=n.0*n.0+n.1*n.1+n.2*n.2; if nl2==0.0 { return Ok(Value::Vec3(v.0,v.1,v.2)); } let d=2.0*(v.0*n.0+v.1*n.1+v.2*n.2)/nl2; Ok(Value::Vec3(v.0-d*n.0, v.1-d*n.1, v.2-d*n.2)) }
        "vec3_transform" => { arity!(2); let v=vec3(&a[0],"VEC3_TRANSFORM")?; let m=mat4_arr(&a[1],"VEC3_TRANSFORM")?; let (x,y,z)=m3_transform_point(&m, v.0,v.1,v.2); Ok(Value::Vec3(x,y,z)) }
        "vec3_transform_dir" => { arity!(2); let v=vec3(&a[0],"VEC3_TRANSFORM_DIR")?; let m=mat4_arr(&a[1],"VEC3_TRANSFORM_DIR")?; let (x,y,z)=m3_transform_dir(&m, v.0,v.1,v.2); Ok(Value::Vec3(x,y,z)) }

        // --- VEC4 ---
        "vec4_new" => { arity!(4); Ok(Value::Vec4(need_num(&a[0],"VEC4_NEW")? as f32, need_num(&a[1],"VEC4_NEW")? as f32, need_num(&a[2],"VEC4_NEW")? as f32, need_num(&a[3],"VEC4_NEW")? as f32)) }
        "vec4_from_vec3" => { arity!(2); let (x,y,z)=vec3(&a[0],"VEC4_FROM_VEC3")?; let w=need_num(&a[1],"VEC4_FROM_VEC3")? as f32; Ok(Value::Vec4(x,y,z,w)) }
        "vec4_x" => { arity!(1); Ok(Value::Float(vec4(&a[0],"VEC4_X")?.0 as f64)) }
        "vec4_y" => { arity!(1); Ok(Value::Float(vec4(&a[0],"VEC4_Y")?.1 as f64)) }
        "vec4_z" => { arity!(1); Ok(Value::Float(vec4(&a[0],"VEC4_Z")?.2 as f64)) }
        "vec4_w" => { arity!(1); Ok(Value::Float(vec4(&a[0],"VEC4_W")?.3 as f64)) }
        "vec4_dot" => { arity!(2); let a4=vec4(&a[0],"VEC4_DOT")?; let b4=vec4(&a[1],"VEC4_DOT")?; Ok(Value::Float((a4.0*b4.0+a4.1*b4.1+a4.2*b4.2+a4.3*b4.3) as f64)) }
        "vec4_length" => { arity!(1); let (x,y,z,w)=vec4(&a[0],"VEC4_LENGTH")?; Ok(Value::Float(((x*x+y*y+z*z+w*w).sqrt()) as f64)) }
        "vec4_normalize" => { arity!(1); let (x,y,z,w)=vec4(&a[0],"VEC4_NORMALIZE")?; let l=(x*x+y*y+z*z+w*w).sqrt(); Ok(if l==0.0 { Value::Vec4(0.0,0.0,0.0,0.0) } else { Value::Vec4(x/l,y/l,z/l,w/l) }) }
        "vec4_lerp" => { arity!(3); let (ax,ay,az,aw)=vec4(&a[0],"VEC4_LERP")?; let (bx,by,bz,bw)=vec4(&a[1],"VEC4_LERP")?; let t=need_num(&a[2],"VEC4_LERP")? as f32; Ok(Value::Vec4(ax+(bx-ax)*t, ay+(by-ay)*t, az+(bz-az)*t, aw+(bw-aw)*t)) }

        // --- QUAT ---
        "quat_identity" => { arity!(0); Ok(Value::Quat(0.0,0.0,0.0,1.0)) }
        "quat_new" => { arity!(4); Ok(Value::Quat(need_num(&a[0],"QUAT_NEW")? as f32, need_num(&a[1],"QUAT_NEW")? as f32, need_num(&a[2],"QUAT_NEW")? as f32, need_num(&a[3],"QUAT_NEW")? as f32)) }
        "quat_x" => { arity!(1); Ok(Value::Float(quat_arg(&a[0],"QUAT_X")?.0 as f64)) }
        "quat_y" => { arity!(1); Ok(Value::Float(quat_arg(&a[0],"QUAT_Y")?.1 as f64)) }
        "quat_z" => { arity!(1); Ok(Value::Float(quat_arg(&a[0],"QUAT_Z")?.2 as f64)) }
        "quat_w" => { arity!(1); Ok(Value::Float(quat_arg(&a[0],"QUAT_W")?.3 as f64)) }
        "quat_from_axis_angle" => { arity!(4); let (x,y,z,w)=m3_quat_from_axis_angle(need_num(&a[0],"QUAT_FROM_AXIS_ANGLE")? as f32, need_num(&a[1],"QUAT_FROM_AXIS_ANGLE")? as f32, need_num(&a[2],"QUAT_FROM_AXIS_ANGLE")? as f32, need_num(&a[3],"QUAT_FROM_AXIS_ANGLE")? as f32); Ok(Value::Quat(x,y,z,w)) }
        "quat_from_euler" => { arity!(3); let (x,y,z,w)=m3_quat_from_euler(need_num(&a[0],"QUAT_FROM_EULER")? as f32, need_num(&a[1],"QUAT_FROM_EULER")? as f32, need_num(&a[2],"QUAT_FROM_EULER")? as f32); Ok(Value::Quat(x,y,z,w)) }
        "quat_mul" => { arity!(2); let (x,y,z,w)=m3_quat_mul(quat_arg(&a[0],"QUAT_MUL")?, quat_arg(&a[1],"QUAT_MUL")?); Ok(Value::Quat(x,y,z,w)) }
        "quat_normalize" => { arity!(1); let (x,y,z,w)=m3_quat_normalize(quat_arg(&a[0],"QUAT_NORMALIZE")?); Ok(Value::Quat(x,y,z,w)) }
        "quat_conjugate" => { arity!(1); let (x,y,z,w)=quat_arg(&a[0],"QUAT_CONJUGATE")?; Ok(Value::Quat(-x,-y,-z,w)) }
        "quat_slerp" => { arity!(3); let (x,y,z,w)=m3_quat_slerp(quat_arg(&a[0],"QUAT_SLERP")?, quat_arg(&a[1],"QUAT_SLERP")?, need_num(&a[2],"QUAT_SLERP")? as f32); Ok(Value::Quat(x,y,z,w)) }
        "quat_to_mat4" => { arity!(1); Ok(Value::Mat4(Rc::new(m3_quat_to_mat(quat_arg(&a[0],"QUAT_TO_MAT4")?)))) }
        "quat_rotate_vec3" => { arity!(2); let (x,y,z)=m3_quat_rotate_vec3(quat_arg(&a[0],"QUAT_ROTATE_VEC3")?, vec3(&a[1],"QUAT_ROTATE_VEC3")?); Ok(Value::Vec3(x,y,z)) }

        // --- MAT4 (column-major, raylib/OpenGL) ---
        "mat4_identity" => { arity!(0); Ok(Value::Mat4(Rc::new(m3_identity()))) }
        "mat4_translate" => { arity!(3); Ok(Value::Mat4(Rc::new(m3_translate(need_num(&a[0],"MAT4_TRANSLATE")? as f32, need_num(&a[1],"MAT4_TRANSLATE")? as f32, need_num(&a[2],"MAT4_TRANSLATE")? as f32)))) }
        "mat4_scale" => { arity!(3); Ok(Value::Mat4(Rc::new(m3_scale(need_num(&a[0],"MAT4_SCALE")? as f32, need_num(&a[1],"MAT4_SCALE")? as f32, need_num(&a[2],"MAT4_SCALE")? as f32)))) }
        "mat4_rotate_x" => { arity!(1); Ok(Value::Mat4(Rc::new(m3_rot_x(need_num(&a[0],"MAT4_ROTATE_X")? as f32)))) }
        "mat4_rotate_y" => { arity!(1); Ok(Value::Mat4(Rc::new(m3_rot_y(need_num(&a[0],"MAT4_ROTATE_Y")? as f32)))) }
        "mat4_rotate_z" => { arity!(1); Ok(Value::Mat4(Rc::new(m3_rot_z(need_num(&a[0],"MAT4_ROTATE_Z")? as f32)))) }
        "mat4_rotate_axis" => { arity!(4); Ok(Value::Mat4(Rc::new(m3_rot_axis(need_num(&a[0],"MAT4_ROTATE_AXIS")? as f32, need_num(&a[1],"MAT4_ROTATE_AXIS")? as f32, need_num(&a[2],"MAT4_ROTATE_AXIS")? as f32, need_num(&a[3],"MAT4_ROTATE_AXIS")? as f32)))) }
        "mat4_from_quat" => { arity!(1); Ok(Value::Mat4(Rc::new(m3_quat_to_mat(quat_arg(&a[0],"MAT4_FROM_QUAT")?)))) }
        "mat4_trs" => { arity!(3); let (px,py,pz)=vec3(&a[0],"MAT4_TRS")?; let q=quat_arg(&a[1],"MAT4_TRS")?; let (sx,sy,sz)=vec3(&a[2],"MAT4_TRS")?; let m=m3_mul(&m3_mul(&m3_translate(px,py,pz), &m3_quat_to_mat(q)), &m3_scale(sx,sy,sz)); Ok(Value::Mat4(Rc::new(m))) }
        "mat4_mul" => { arity!(2); let m=m3_mul(&*mat4_arr(&a[0],"MAT4_MUL")?, &*mat4_arr(&a[1],"MAT4_MUL")?); Ok(Value::Mat4(Rc::new(m))) }
        "mat4_invert" => { arity!(1); match m3_invert(&*mat4_arr(&a[0],"MAT4_INVERT")?) { Some(m)=>Ok(Value::Mat4(Rc::new(m))), None=>err("MAT4_INVERT: Matrix nicht invertierbar (Determinante 0)".to_string()) } }
        "mat4_transpose" => { arity!(1); Ok(Value::Mat4(Rc::new(m3_transpose(&*mat4_arr(&a[0],"MAT4_TRANSPOSE")?)))) }
        "mat4_lookat" => { arity!(3); let m=m3_lookat(vec3(&a[0],"MAT4_LOOKAT")?, vec3(&a[1],"MAT4_LOOKAT")?, vec3(&a[2],"MAT4_LOOKAT")?); Ok(Value::Mat4(Rc::new(m))) }
        "mat4_perspective" => { arity!(4); let m=m3_perspective(need_num(&a[0],"MAT4_PERSPECTIVE")? as f32, need_num(&a[1],"MAT4_PERSPECTIVE")? as f32, need_num(&a[2],"MAT4_PERSPECTIVE")? as f32, need_num(&a[3],"MAT4_PERSPECTIVE")? as f32); Ok(Value::Mat4(Rc::new(m))) }
        "mat4_ortho" => { arity!(6); let m=m3_ortho(need_num(&a[0],"MAT4_ORTHO")? as f32, need_num(&a[1],"MAT4_ORTHO")? as f32, need_num(&a[2],"MAT4_ORTHO")? as f32, need_num(&a[3],"MAT4_ORTHO")? as f32, need_num(&a[4],"MAT4_ORTHO")? as f32, need_num(&a[5],"MAT4_ORTHO")? as f32); Ok(Value::Mat4(Rc::new(m))) }
        "mat4_get" => { arity!(3); let m=mat4_arr(&a[0],"MAT4_GET")?; let row=need_int(&a[1],"MAT4_GET")?; let c=need_int(&a[2],"MAT4_GET")?; if !(0..4).contains(&row) || !(0..4).contains(&c) { return err("MAT4_GET: row/col muss 0..3 sein".to_string()); } Ok(Value::Float(m[(c*4+row) as usize] as f64)) }
        "mat4_transform_vec3" => { arity!(2); let m=mat4_arr(&a[0],"MAT4_TRANSFORM_VEC3")?; let v=vec3(&a[1],"MAT4_TRANSFORM_VEC3")?; let (x,y,z)=m3_transform_point(&m, v.0,v.1,v.2); Ok(Value::Vec3(x,y,z)) }
        "mat4_transform_vec4" => { arity!(2); let m=mat4_arr(&a[0],"MAT4_TRANSFORM_VEC4")?; let v=vec4(&a[1],"MAT4_TRANSFORM_VEC4")?; let (x,y,z,w)=m3_transform4(&m, v.0,v.1,v.2,v.3); Ok(Value::Vec4(x,y,z,w)) }

        // ===== Modul: curves =====
        "curve_lerp" => { arity!(3); let (av, bv, t) = (a_num(a, 0, "CURVE_LERP")?, a_num(a, 1, "CURVE_LERP")?, a_num(a, 2, "CURVE_LERP")?); Ok(Value::Float(av + (bv - av) * t)) }
        "curve_smoothstep" => {
            arity!(3); let (e0, e1, x) = (a_num(a, 0, "CURVE_SMOOTHSTEP")?, a_num(a, 1, "CURVE_SMOOTHSTEP")?, a_num(a, 2, "CURVE_SMOOTHSTEP")?);
            if e1 == e0 { return Ok(Value::Float(0.0)); }
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            Ok(Value::Float(t * t * (3.0 - 2.0 * t)))
        }
        "curve_smootherstep" => {
            arity!(3); let (e0, e1, x) = (a_num(a, 0, "CURVE_SMOOTHERSTEP")?, a_num(a, 1, "CURVE_SMOOTHERSTEP")?, a_num(a, 2, "CURVE_SMOOTHERSTEP")?);
            if e1 == e0 { return Ok(Value::Float(0.0)); }
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            Ok(Value::Float(t * t * t * (t * (t * 6.0 - 15.0) + 10.0)))
        }
        "curve_bezier" => {
            arity!(5);
            Ok(Value::Float(bezier_1d(a_num(a, 0, "CURVE_BEZIER")?, a_num(a, 1, "CURVE_BEZIER")?, a_num(a, 2, "CURVE_BEZIER")?, a_num(a, 3, "CURVE_BEZIER")?, a_num(a, 4, "CURVE_BEZIER")?)))
        }
        "curve_bezier2" => {
            arity!(9); let t = a_num(a, 0, "CURVE_BEZIER2")?;
            let x = bezier_1d(t, a_num(a, 1, "CURVE_BEZIER2")?, a_num(a, 3, "CURVE_BEZIER2")?, a_num(a, 5, "CURVE_BEZIER2")?, a_num(a, 7, "CURVE_BEZIER2")?);
            let y = bezier_1d(t, a_num(a, 2, "CURVE_BEZIER2")?, a_num(a, 4, "CURVE_BEZIER2")?, a_num(a, 6, "CURVE_BEZIER2")?, a_num(a, 8, "CURVE_BEZIER2")?);
            Ok(Value::Tuple(Rc::new(vec![Value::Float(x), Value::Float(y)])))
        }
        "curve_catmull" => {
            arity!(5);
            Ok(Value::Float(catmull_1d(a_num(a, 0, "CURVE_CATMULL")?, a_num(a, 1, "CURVE_CATMULL")?, a_num(a, 2, "CURVE_CATMULL")?, a_num(a, 3, "CURVE_CATMULL")?, a_num(a, 4, "CURVE_CATMULL")?)))
        }
        "curve_catmull2" => {
            arity!(9); let t = a_num(a, 0, "CURVE_CATMULL2")?;
            let x = catmull_1d(t, a_num(a, 1, "CURVE_CATMULL2")?, a_num(a, 3, "CURVE_CATMULL2")?, a_num(a, 5, "CURVE_CATMULL2")?, a_num(a, 7, "CURVE_CATMULL2")?);
            let y = catmull_1d(t, a_num(a, 2, "CURVE_CATMULL2")?, a_num(a, 4, "CURVE_CATMULL2")?, a_num(a, 6, "CURVE_CATMULL2")?, a_num(a, 8, "CURVE_CATMULL2")?);
            Ok(Value::Tuple(Rc::new(vec![Value::Float(x), Value::Float(y)])))
        }
        "curve_bspline" => {
            arity!(5);
            Ok(Value::Float(bspline_1d(a_num(a, 0, "CURVE_BSPLINE")?, a_num(a, 1, "CURVE_BSPLINE")?, a_num(a, 2, "CURVE_BSPLINE")?, a_num(a, 3, "CURVE_BSPLINE")?, a_num(a, 4, "CURVE_BSPLINE")?)))
        }
        "curve_bspline2" => {
            arity!(9); let t = a_num(a, 0, "CURVE_BSPLINE2")?;
            let x = bspline_1d(t, a_num(a, 1, "CURVE_BSPLINE2")?, a_num(a, 3, "CURVE_BSPLINE2")?, a_num(a, 5, "CURVE_BSPLINE2")?, a_num(a, 7, "CURVE_BSPLINE2")?);
            let y = bspline_1d(t, a_num(a, 2, "CURVE_BSPLINE2")?, a_num(a, 4, "CURVE_BSPLINE2")?, a_num(a, 6, "CURVE_BSPLINE2")?, a_num(a, 8, "CURVE_BSPLINE2")?);
            Ok(Value::Tuple(Rc::new(vec![Value::Float(x), Value::Float(y)])))
        }
        "image_gif_delays" => {
            // IMAGE_GIF_DELAYS(pfad$) -> Dauer je Einzelbild in ms, in der
            // Reihenfolge, in der IMAGE_LOAD_GIF die Bilder liefert.
            arity!(1);
            let pfad = resolve_asset_path(a_text(a, 0, "IMAGE_GIF_DELAYS")?);
            datei_da(&pfad, "IMAGE_GIF_DELAYS")?;
            let daten = datei_lesen(&pfad, "IMAGE_GIF_DELAYS")?;
            let d = crate::gifschreiber::dauern(&daten).map_err(|e| format!("IMAGE_GIF_DELAYS: '{}' ist {}", pfad, e))?;
            Ok(new_int_array(d))
        }
        "curve_hermite" => {
            arity!(5); let t = a_num(a, 0, "CURVE_HERMITE")?; let p0 = a_num(a, 1, "CURVE_HERMITE")?; let p1 = a_num(a, 2, "CURVE_HERMITE")?; let m0 = a_num(a, 3, "CURVE_HERMITE")?; let m1 = a_num(a, 4, "CURVE_HERMITE")?;
            let t2 = t * t; let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0; let h10 = t3 - 2.0 * t2 + t; let h01 = -2.0 * t3 + 3.0 * t2; let h11 = t3 - t2;
            Ok(Value::Float(h00 * p0 + h10 * m0 + h01 * p1 + h11 * m1))
        }

        // ===== Modul: physics (pure) =====
        "physics_box_box" => { arity!(8); let v = nums(a, "PHYSICS_BOX_BOX")?; Ok(Value::Bool(v[0] < v[4] + v[6] && v[0] + v[2] > v[4] && v[1] < v[5] + v[7] && v[1] + v[3] > v[5])) }
        "physics_circle_circle" => { arity!(6); let v = nums(a, "PHYSICS_CIRCLE_CIRCLE")?; let dx = v[0] - v[3]; let dy = v[1] - v[4]; let rs = v[2] + v[5]; Ok(Value::Bool(dx * dx + dy * dy < rs * rs)) }
        "physics_box_circle" => { arity!(7); let v = nums(a, "PHYSICS_BOX_CIRCLE")?; let nx = v[0].max(v[4].min(v[0] + v[2])); let ny = v[1].max(v[5].min(v[1] + v[3])); let dx = v[4] - nx; let dy = v[5] - ny; Ok(Value::Bool(dx * dx + dy * dy < v[6] * v[6])) }
        // PHYSICS_POINT_POLY(px, py, xs, ys): Punkt in beliebigem Polygon
        // (Strahl-Verfahren, ungerade Kreuzungszahl = innen). Fuer unregelmaessige
        // Klickflaechen, Laender-/Zonen-Karten, Sichtbereiche.
        "physics_point_poly" => {
            arity!(4);
            let px = a_num(a, 0, "PHYSICS_POINT_POLY")?;
            let py = a_num(a, 1, "PHYSICS_POINT_POLY")?;
            let xs = num_array(&a[2], "PHYSICS_POINT_POLY")?;
            let ys = num_array(&a[3], "PHYSICS_POINT_POLY")?;
            if xs.len() != ys.len() {
                return err("PHYSICS_POINT_POLY: xs und ys muessen gleich lang sein".to_string());
            }
            if xs.len() < 3 {
                return err("PHYSICS_POINT_POLY: Polygon braucht mindestens 3 Punkte".to_string());
            }
            let n = xs.len();
            let mut inside = false;
            let mut j = n - 1;
            for i in 0..n {
                if (ys[i] > py) != (ys[j] > py)
                    && px < (xs[j] - xs[i]) * (py - ys[i]) / (ys[j] - ys[i]) + xs[i]
                {
                    inside = !inside;
                }
                j = i;
            }
            Ok(Value::Bool(inside))
        }
        "physics_point_box" => { arity!(6); let v = nums(a, "PHYSICS_POINT_BOX")?; Ok(Value::Bool(v[2] <= v[0] && v[0] < v[2] + v[4] && v[3] <= v[1] && v[1] < v[3] + v[5])) }
        "physics_point_circle" => { arity!(5); let v = nums(a, "PHYSICS_POINT_CIRCLE")?; let dx = v[0] - v[2]; let dy = v[1] - v[3]; Ok(Value::Bool(dx * dx + dy * dy < v[4] * v[4])) }
        // --- Linien-/Polygon-Geometrie (fehlte bisher ganz) -------------------
        // PHYSICS_LINES_HIT(ax,ay,bx,by, cx,cy,dx,dy): schneiden sich die
        // Strecken A-B und C-D? Der klassische Fall fuer Laser/Sichtlinie gegen
        // Wand, Wegkreuzung, Schnittpunkt-Pruefung.
        "physics_lines_hit" | "physics_lines_x" | "physics_lines_y" => {
            arity!(8);
            let v = nums(a, "PHYSICS_LINES_HIT")?;
            let (r_x, r_y) = (v[2] - v[0], v[3] - v[1]);
            let (s_x, s_y) = (v[6] - v[4], v[7] - v[5]);
            let den = r_x * s_y - r_y * s_x;
            // den == 0 -> parallel oder kollinear: kein eindeutiger Schnittpunkt.
            if den.abs() < 1e-12 {
                return Ok(match name {
                    "physics_lines_hit" => Value::Bool(false),
                    _ => Value::Float(f64::NAN),
                });
            }
            let t = ((v[4] - v[0]) * s_y - (v[5] - v[1]) * s_x) / den;
            let u = ((v[4] - v[0]) * r_y - (v[5] - v[1]) * r_x) / den;
            let hit = (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u);
            Ok(match name {
                "physics_lines_hit" => Value::Bool(hit),
                // Kein Schnitt -> NAN statt einer erfundenen Koordinate; der
                // Aufrufer soll erst PHYSICS_LINES_HIT fragen.
                "physics_lines_x" => Value::Float(if hit { v[0] + t * r_x } else { f64::NAN }),
                _ => Value::Float(if hit { v[1] + t * r_y } else { f64::NAN }),
            })
        }
        // PHYSICS_POINT_LINE(px,py, ax,ay, bx,by, dicke): liegt der Punkt auf der
        // Strecke (mit Toleranz)? Fuer Klick-auf-Linie / Treffer an duennen Kanten.
        "physics_point_line" => {
            arity!(7);
            let v = nums(a, "PHYSICS_POINT_LINE")?;
            let (dx, dy) = (v[4] - v[2], v[5] - v[3]);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((v[0] - v[2]) * dx + (v[1] - v[3]) * dy) / len2).clamp(0.0, 1.0)
            } else { 0.0 };                       // entartete Strecke = Punkt
            let (cx, cy) = (v[2] + t * dx, v[3] + t * dy);
            let half = (v[6] / 2.0).max(0.0);
            Ok(Value::Bool((v[0] - cx).hypot(v[1] - cy) <= half))
        }
        // PHYSICS_CIRCLE_LINE(cx,cy,r, ax,ay, bx,by): Kreis gegen Strecke --
        // Geschoss gegen Wand, Ball gegen Schlaeger.
        "physics_circle_line" => {
            arity!(7);
            let v = nums(a, "PHYSICS_CIRCLE_LINE")?;
            let (dx, dy) = (v[5] - v[3], v[6] - v[4]);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((v[0] - v[3]) * dx + (v[1] - v[4]) * dy) / len2).clamp(0.0, 1.0)
            } else { 0.0 };
            let (px, py) = (v[3] + t * dx, v[4] + t * dy);
            Ok(Value::Bool((v[0] - px).hypot(v[1] - py) < v[2]))
        }
        // PHYSICS_POINT_TRI(px,py, ax,ay, bx,by, cx,cy): Punkt im Dreieck
        // (baryzentrisch). Fuer dreieckige Klickflaechen -- PHYSICS_POINT_POLY
        // kann das auch, aber ohne Array-Aufbau fuer den haeufigsten Fall.
        "physics_point_tri" => {
            arity!(8);
            let v = nums(a, "PHYSICS_POINT_TRI")?;
            // Vorzeichen der drei Kanten-Kreuzprodukte: alle gleich = innen.
            // (Funktioniert unabhaengig vom Umlaufsinn des Dreiecks.)
            let side = |ax: f64, ay: f64, bx: f64, by: f64| {
                (v[0] - bx) * (ay - by) - (ax - bx) * (v[1] - by)
            };
            let d1 = side(v[2], v[3], v[4], v[5]);
            let d2 = side(v[4], v[5], v[6], v[7]);
            let d3 = side(v[6], v[7], v[2], v[3]);
            let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
            let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
            Ok(Value::Bool(!(neg && pos)))
        }
        // PHYSICS_SPHERE_SPHERE(x1,y1,z1,r1, x2,y2,z2,r2): das 3D-Gegenstueck
        // zu PHYSICS_CIRCLE_CIRCLE -- Naeherungs-/Treffer-Pruefung in 3D ohne
        // eine ganze Physik-Welt (physics3d) aufzusetzen.
        "physics_sphere_sphere" => {
            arity!(8);
            let v = nums(a, "PHYSICS_SPHERE_SPHERE")?;
            let (dx, dy, dz) = (v[0] - v[4], v[1] - v[5], v[2] - v[6]);
            let rs = v[3] + v[7];
            Ok(Value::Bool(dx * dx + dy * dy + dz * dz < rs * rs))
        }
        // PHYSICS_DISTANCE3(x1,y1,z1, x2,y2,z2): Abstand in 3D.
        "physics_distance3" => {
            arity!(6);
            let v = nums(a, "PHYSICS_DISTANCE3")?;
            let (dx, dy, dz) = (v[3] - v[0], v[4] - v[1], v[5] - v[2]);
            Ok(Value::Float((dx * dx + dy * dy + dz * dz).sqrt()))
        }
        "physics_distance" => { arity!(4); let v = nums(a, "PHYSICS_DISTANCE")?; Ok(Value::Float((v[2] - v[0]).hypot(v[3] - v[1]))) }
        "physics_distance2" => { arity!(4); let v = nums(a, "PHYSICS_DISTANCE2")?; let dx = v[2] - v[0]; let dy = v[3] - v[1]; Ok(Value::Float(dx * dx + dy * dy)) }
        "physics_length" => { arity!(2); let v = nums(a, "PHYSICS_LENGTH")?; Ok(Value::Float(v[0].hypot(v[1]))) }
        "physics_norm_x" => { arity!(2); let v = nums(a, "PHYSICS_NORM_X")?; let l = v[0].hypot(v[1]); Ok(Value::Float(if l > 0.0 { v[0] / l } else { 0.0 })) }
        "physics_norm_y" => { arity!(2); let v = nums(a, "PHYSICS_NORM_Y")?; let l = v[0].hypot(v[1]); Ok(Value::Float(if l > 0.0 { v[1] / l } else { 0.0 })) }
        "physics_reflect_x" => { arity!(4); let v = nums(a, "PHYSICS_REFLECT_X")?; Ok(Value::Float(reflect(v[0], v[1], v[2], v[3], true))) }
        "physics_reflect_y" => { arity!(4); let v = nums(a, "PHYSICS_REFLECT_Y")?; Ok(Value::Float(reflect(v[0], v[1], v[2], v[3], false))) }
        "physics_ray_box" => { arity!(8); let v = nums(a, "PHYSICS_RAY_BOX")?; Ok(Value::Float(ray_box(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]))) }
        "physics_ray_circle" => { arity!(7); let v = nums(a, "PHYSICS_RAY_CIRCLE")?; Ok(Value::Float(ray_circle(v[0], v[1], v[2], v[3], v[4], v[5], v[6]))) }

        // --- physics: Broadphase (PHYSICS_BROAD_*) ---
        "physics_broad_new" => {
            arity!(0);
            Ok(Value::PhysicsBroad(Rc::new(RefCell::new(crate::physics::BroadPhase::new()))))
        }
        "physics_broad_clear" => { arity!(1); broad_h(&a[0], "PHYSICS_BROAD_CLEAR")?.borrow_mut().clear(); Ok(Value::Nil) }
        "physics_broad_add" => {
            arity!(4);
            let b = broad_h(&a[0], "PHYSICS_BROAD_ADD")?;
            let (x, y, r) = (a_num(a, 1, "PHYSICS_BROAD_ADD")?, a_num(a, 2, "PHYSICS_BROAD_ADD")?, a_num(a, 3, "PHYSICS_BROAD_ADD")?);
            if r < 0.0 { return err("PHYSICS_BROAD_ADD: Radius muss >= 0 sein"); }
            Ok(Value::Int(b.borrow_mut().add(x, y, r)))
        }
        "physics_broad_count" => { arity!(1); Ok(Value::Int(broad_h(&a[0], "PHYSICS_BROAD_COUNT")?.borrow().count())) }
        "physics_broad_query" => { arity!(1); Ok(Value::Int(broad_h(&a[0], "PHYSICS_BROAD_QUERY")?.borrow_mut().query())) }
        "physics_broad_pair_count" => { arity!(1); Ok(Value::Int(broad_h(&a[0], "PHYSICS_BROAD_PAIR_COUNT")?.borrow().pair_count())) }
        "physics_broad_pair_a" | "physics_broad_pair_b" => {
            arity!(2);
            let fn_ = if name == "physics_broad_pair_a" { "PHYSICS_BROAD_PAIR_A" } else { "PHYSICS_BROAD_PAIR_B" };
            let b = broad_h(&a[0], fn_)?;
            let b = b.borrow();
            let i = a_int(a, 1, fn_)?;
            let pc = b.pair_count();
            if i < 0 || i >= pc {
                return err(crate::argument::index_ausserhalb(fn_, "Index", i, pc.max(0) as usize));
            }
            Ok(Value::Int(if name == "physics_broad_pair_a" { b.pair_a(i as usize) } else { b.pair_b(i as usize) }))
        }

        // ===== Modul: physics3d (Rapier3D-Starrkoerper) =====
        #[cfg(feature = "physik")]
        "phys3d_new" => {
            arity!(0);
            Ok(Value::Phys3d(Rc::new(RefCell::new(crate::physics3d::Phys3dWorld::new()))))
        }
        #[cfg(feature = "physik")]
        "phys3d_set_gravity" => {
            arity!(4);
            phys3d_h(&a[0], "PHYS3D_SET_GRAVITY")?.borrow_mut().set_gravity(
                a_num(a, 1, "PHYS3D_SET_GRAVITY")? as f32,
                a_num(a, 2, "PHYS3D_SET_GRAVITY")? as f32,
                a_num(a, 3, "PHYS3D_SET_GRAVITY")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys3d_add_box" => {
            arity!(9);
            let idx = phys3d_h(&a[0], "PHYS3D_ADD_BOX")?.borrow_mut().add_box(
                a_num(a, 1, "PHYS3D_ADD_BOX")? as f32, a_num(a, 2, "PHYS3D_ADD_BOX")? as f32,
                a_num(a, 3, "PHYS3D_ADD_BOX")? as f32, a_num(a, 4, "PHYS3D_ADD_BOX")? as f32,
                a_num(a, 5, "PHYS3D_ADD_BOX")? as f32, a_num(a, 6, "PHYS3D_ADD_BOX")? as f32,
                a_schalter(a, 7, "PHYS3D_ADD_BOX")?, a_num(a, 8, "PHYS3D_ADD_BOX")? as f32);
            Ok(Value::Int(idx))
        }
        #[cfg(feature = "physik")]
        "phys3d_add_sphere" => {
            arity!(7);
            let idx = phys3d_h(&a[0], "PHYS3D_ADD_SPHERE")?.borrow_mut().add_sphere(
                a_num(a, 1, "PHYS3D_ADD_SPHERE")? as f32, a_num(a, 2, "PHYS3D_ADD_SPHERE")? as f32,
                a_num(a, 3, "PHYS3D_ADD_SPHERE")? as f32, a_num(a, 4, "PHYS3D_ADD_SPHERE")? as f32,
                a_schalter(a, 5, "PHYS3D_ADD_SPHERE")?, a_num(a, 6, "PHYS3D_ADD_SPHERE")? as f32);
            Ok(Value::Int(idx))
        }
        #[cfg(feature = "physik")]
        "phys3d_step" => {
            arity!(2);
            phys3d_h(&a[0], "PHYS3D_STEP")?.borrow_mut().step(physik_dt(&a[1], "PHYS3D_STEP")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys3d_body_x" | "phys3d_body_y" | "phys3d_body_z" => {
            arity!(2);
            let f = name.to_uppercase();
            let w = phys3d_h(&a[0], &f)?.borrow();
            let p = w.pos(phys3d_koerper(&w, &a[1], &f)?);
            let v = match name { "phys3d_body_x" => p.0, "phys3d_body_y" => p.1, _ => p.2 };
            Ok(Value::Float(v as f64))
        }
        #[cfg(feature = "physik")]
        "phys3d_body_qx" | "phys3d_body_qy" | "phys3d_body_qz" | "phys3d_body_qw" => {
            arity!(2);
            let f = name.to_uppercase();
            let w = phys3d_h(&a[0], &f)?.borrow();
            let q = w.rot(phys3d_koerper(&w, &a[1], &f)?);
            let v = match name { "phys3d_body_qx" => q.0, "phys3d_body_qy" => q.1, "phys3d_body_qz" => q.2, _ => q.3 };
            Ok(Value::Float(v as f64))
        }
        #[cfg(feature = "physik")]
        "phys3d_set_vel" => {
            arity!(5);
            let mut w = phys3d_h(&a[0], "PHYS3D_SET_VEL")?.borrow_mut();
            let k = phys3d_koerper(&w, &a[1], "PHYS3D_SET_VEL")?;
            w.set_vel(
                k,
                a_num(a, 2, "PHYS3D_SET_VEL")? as f32, a_num(a, 3, "PHYS3D_SET_VEL")? as f32,
                a_num(a, 4, "PHYS3D_SET_VEL")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys3d_apply_impulse" => {
            arity!(5);
            let mut w = phys3d_h(&a[0], "PHYS3D_APPLY_IMPULSE")?.borrow_mut();
            let k = phys3d_koerper(&w, &a[1], "PHYS3D_APPLY_IMPULSE")?;
            w.apply_impulse(
                k,
                a_num(a, 2, "PHYS3D_APPLY_IMPULSE")? as f32, a_num(a, 3, "PHYS3D_APPLY_IMPULSE")? as f32,
                a_num(a, 4, "PHYS3D_APPLY_IMPULSE")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys3d_set_pos" => {
            arity!(5);
            let mut w = phys3d_h(&a[0], "PHYS3D_SET_POS")?.borrow_mut();
            let k = phys3d_koerper(&w, &a[1], "PHYS3D_SET_POS")?;
            w.set_pos(
                k,
                a_num(a, 2, "PHYS3D_SET_POS")? as f32, a_num(a, 3, "PHYS3D_SET_POS")? as f32,
                a_num(a, 4, "PHYS3D_SET_POS")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys3d_remove" => {
            arity!(2);
            let k = a_int(a, 1, "PHYS3D_REMOVE")?;
            if !phys3d_h(&a[0], "PHYS3D_REMOVE")?.borrow_mut().remove(k) {
                return err(format!("PHYS3D_REMOVE: einen Koerper {} gibt es in dieser Welt nicht", k));
            }
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys3d_sleep" => {
            if a.len() != 2 && a.len() != 3 {
                return Err(format!("PHYS3D_SLEEP: erwartet 2 bis 3 Argumente, erhalten {}", a.len()));
            }
            let an = if a.len() == 3 { a_schalter(a, 2, "PHYS3D_SLEEP")? } else { true };
            let mut w = phys3d_h(&a[0], "PHYS3D_SLEEP")?.borrow_mut();
            let k = phys3d_koerper(&w, &a[1], "PHYS3D_SLEEP")?;
            w.sleep(k, an);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys3d_sleeping" => {
            arity!(2);
            let w = phys3d_h(&a[0], "PHYS3D_SLEEPING")?.borrow();
            Ok(Value::Bool(w.is_sleeping(phys3d_koerper(&w, &a[1], "PHYS3D_SLEEPING")?)))
        }
        #[cfg(feature = "physik")]
        "phys3d_count" => {
            arity!(1);
            Ok(Value::Int(phys3d_h(&a[0], "PHYS3D_COUNT")?.borrow().count()))
        }

        // ===== Modul: physics2d (echte 2D-Starrkoerper-Physik via Rapier2D) =====
        #[cfg(feature = "physik")]
        "phys2d_new" => {
            arity!(0);
            Ok(Value::Phys2d(Rc::new(RefCell::new(crate::physics2d::Phys2dWorld::new()))))
        }
        #[cfg(feature = "physik")]
        "phys2d_set_gravity" => {
            arity!(3);
            phys2d_h(&a[0], "PHYS2D_SET_GRAVITY")?.borrow_mut().set_gravity(
                a_num(a, 1, "PHYS2D_SET_GRAVITY")? as f32,
                a_num(a, 2, "PHYS2D_SET_GRAVITY")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys2d_add_box" => {
            arity!(7);
            let idx = phys2d_h(&a[0], "PHYS2D_ADD_BOX")?.borrow_mut().add_box(
                a_num(a, 1, "PHYS2D_ADD_BOX")? as f32, a_num(a, 2, "PHYS2D_ADD_BOX")? as f32,
                a_num(a, 3, "PHYS2D_ADD_BOX")? as f32, a_num(a, 4, "PHYS2D_ADD_BOX")? as f32,
                a_schalter(a, 5, "PHYS2D_ADD_BOX")?, a_num(a, 6, "PHYS2D_ADD_BOX")? as f32);
            Ok(Value::Int(idx))
        }
        #[cfg(feature = "physik")]
        "phys2d_add_circle" => {
            arity!(6);
            let idx = phys2d_h(&a[0], "PHYS2D_ADD_CIRCLE")?.borrow_mut().add_circle(
                a_num(a, 1, "PHYS2D_ADD_CIRCLE")? as f32, a_num(a, 2, "PHYS2D_ADD_CIRCLE")? as f32,
                a_num(a, 3, "PHYS2D_ADD_CIRCLE")? as f32,
                a_schalter(a, 4, "PHYS2D_ADD_CIRCLE")?, a_num(a, 5, "PHYS2D_ADD_CIRCLE")? as f32);
            Ok(Value::Int(idx))
        }
        #[cfg(feature = "physik")]
        "phys2d_step" => {
            arity!(2);
            phys2d_h(&a[0], "PHYS2D_STEP")?.borrow_mut().step(physik_dt(&a[1], "PHYS2D_STEP")? as f32);
            Ok(Value::Nil)
        }
        // Jeder Befehl, der einen Koerper meint, prueft seine Nummer
        // (`phys2d_koerper`): vorher lieferte ein entfernter oder nie
        // angelegter Koerper still die Lage (0, 0) und das Tempo 0.
        #[cfg(feature = "physik")]
        "phys2d_body_x" | "phys2d_body_y" => {
            arity!(2);
            let f = if name == "phys2d_body_x" { "PHYS2D_BODY_X" } else { "PHYS2D_BODY_Y" };
            let w = phys2d_h(&a[0], f)?.borrow();
            let p = w.pos(phys2d_koerper(&w, &a[1], f)?);
            Ok(Value::Float((if name == "phys2d_body_x" { p.0 } else { p.1 }) as f64))
        }
        #[cfg(feature = "physik")]
        // In Grad, wie DRAWIMAGEROT sie nimmt (positiv = im Uhrzeigersinn auf
        // dem Schirm) -- PHYS2D_BODY_ANGLE liefert Bogenmass (Regel 10).
        "phys2d_body_angle_deg" => {
            arity!(2);
            let w = phys2d_h(&a[0], "PHYS2D_BODY_ANGLE_DEG")?.borrow();
            Ok(Value::Float((w.angle(phys2d_koerper(&w, &a[1], "PHYS2D_BODY_ANGLE_DEG")?) as f64).to_degrees()))
        }
        #[cfg(feature = "physik")]
        "phys2d_body_angle" => {
            arity!(2);
            let w = phys2d_h(&a[0], "PHYS2D_BODY_ANGLE")?.borrow();
            Ok(Value::Float(w.angle(phys2d_koerper(&w, &a[1], "PHYS2D_BODY_ANGLE")?) as f64))
        }
        #[cfg(feature = "physik")]
        "phys2d_body_vx" | "phys2d_body_vy" => {
            arity!(2);
            let f = if name == "phys2d_body_vx" { "PHYS2D_BODY_VX" } else { "PHYS2D_BODY_VY" };
            let w = phys2d_h(&a[0], f)?.borrow();
            let v = w.vel(phys2d_koerper(&w, &a[1], f)?);
            Ok(Value::Float((if name == "phys2d_body_vx" { v.0 } else { v.1 }) as f64))
        }
        #[cfg(feature = "physik")]
        "phys2d_body_exists" => {
            arity!(2);
            let w = phys2d_h(&a[0], "PHYS2D_BODY_EXISTS")?.borrow();
            Ok(Value::Bool(w.gibt_es(a_int(a, 1, "PHYS2D_BODY_EXISTS")?)))
        }
        #[cfg(feature = "physik")]
        "phys2d_set_vel" => {
            arity!(4);
            let mut w = phys2d_h(&a[0], "PHYS2D_SET_VEL")?.borrow_mut();
            let i = phys2d_koerper(&w, &a[1], "PHYS2D_SET_VEL")?;
            w.set_vel(i, a_num(a, 2, "PHYS2D_SET_VEL")? as f32, a_num(a, 3, "PHYS2D_SET_VEL")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys2d_apply_impulse" => {
            arity!(4);
            let mut w = phys2d_h(&a[0], "PHYS2D_APPLY_IMPULSE")?.borrow_mut();
            let i = phys2d_koerper(&w, &a[1], "PHYS2D_APPLY_IMPULSE")?;
            w.apply_impulse(i, a_num(a, 2, "PHYS2D_APPLY_IMPULSE")? as f32,
                            a_num(a, 3, "PHYS2D_APPLY_IMPULSE")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys2d_set_pos" => {
            arity!(4);
            let mut w = phys2d_h(&a[0], "PHYS2D_SET_POS")?.borrow_mut();
            let i = phys2d_koerper(&w, &a[1], "PHYS2D_SET_POS")?;
            w.set_pos(i, a_num(a, 2, "PHYS2D_SET_POS")? as f32, a_num(a, 3, "PHYS2D_SET_POS")? as f32);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys2d_set_dynamic" => {
            arity!(3);
            let mut w = phys2d_h(&a[0], "PHYS2D_SET_DYNAMIC")?.borrow_mut();
            let i = phys2d_koerper(&w, &a[1], "PHYS2D_SET_DYNAMIC")?;
            w.set_dynamic(i, a_schalter(a, 2, "PHYS2D_SET_DYNAMIC")?);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys2d_sleep" => {
            if a.len() != 2 && a.len() != 3 {
                return Err(format!("PHYS2D_SLEEP: erwartet 2 bis 3 Argumente, erhalten {}", a.len()));
            }
            let an = if a.len() == 3 { a_schalter(a, 2, "PHYS2D_SLEEP")? } else { true };
            let mut w = phys2d_h(&a[0], "PHYS2D_SLEEP")?.borrow_mut();
            let i = phys2d_koerper(&w, &a[1], "PHYS2D_SLEEP")?;
            w.sleep(i, an);
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys2d_sleeping" => {
            arity!(2);
            let w = phys2d_h(&a[0], "PHYS2D_SLEEPING")?.borrow();
            Ok(Value::Bool(w.is_sleeping(phys2d_koerper(&w, &a[1], "PHYS2D_SLEEPING")?)))
        }
        #[cfg(feature = "physik")]
        "phys2d_is_dynamic" => {
            arity!(2);
            let w = phys2d_h(&a[0], "PHYS2D_IS_DYNAMIC")?.borrow();
            Ok(Value::Bool(w.is_dynamic(phys2d_koerper(&w, &a[1], "PHYS2D_IS_DYNAMIC")?)))
        }
        #[cfg(feature = "physik")]
        "phys2d_lock_rotation" => {
            arity!(3);
            let mut w = phys2d_h(&a[0], "PHYS2D_LOCK_ROTATION")?.borrow_mut();
            let i = phys2d_koerper(&w, &a[1], "PHYS2D_LOCK_ROTATION")?;
            w.lock_rotation(i, a_schalter(a, 2, "PHYS2D_LOCK_ROTATION")?);
            Ok(Value::Nil)
        }
        // Entfernen, was schon weg ist, schadet nicht -- kein Fehler.
        #[cfg(feature = "physik")]
        "phys2d_remove" => {
            arity!(2);
            let k = a_int(a, 1, "PHYS2D_REMOVE")?;
            if !phys2d_h(&a[0], "PHYS2D_REMOVE")?.borrow_mut().remove(k) {
                return err(format!("PHYS2D_REMOVE: einen Koerper {} gibt es in dieser Welt nicht", k));
            }
            Ok(Value::Nil)
        }
        // Gelenke: ein Scharnier um einen Punkt der Welt, ein Seil zwischen
        // den Mittelpunkten. Beide liefern eine Nummer fuer REMOVE_JOINT.
        #[cfg(feature = "physik")]
        "phys2d_add_hinge" => {
            arity!(5);
            let f = "PHYS2D_ADD_HINGE";
            let mut w = phys2d_h(&a[0], f)?.borrow_mut();
            let (ka, kb) = (phys2d_koerper(&w, &a[1], f)?, phys2d_koerper(&w, &a[2], f)?);
            if ka == kb { return Err(format!("{}: ein Koerper kann nicht mit sich selbst verbunden werden ({})", f, ka)); }
            let (x, y) = (a_num(a, 3, f)? as f32, a_num(a, 4, f)? as f32);
            Ok(Value::Int(w.add_hinge(ka, kb, x, y)))
        }
        #[cfg(feature = "physik")]
        "phys2d_add_rope" => {
            arity!(4);
            let f = "PHYS2D_ADD_ROPE";
            let mut w = phys2d_h(&a[0], f)?.borrow_mut();
            let (ka, kb) = (phys2d_koerper(&w, &a[1], f)?, phys2d_koerper(&w, &a[2], f)?);
            if ka == kb { return Err(format!("{}: ein Koerper kann nicht mit sich selbst verbunden werden ({})", f, ka)); }
            let laenge = a_num(a, 3, f)?;
            if laenge < 0.0 { return Err(format!("{}: die Laenge muss 0 oder mehr sein, nicht {}", f, laenge)); }
            Ok(Value::Int(w.add_rope(ka, kb, laenge as f32)))
        }
        #[cfg(feature = "physik")]
        "phys2d_remove_joint" => {
            arity!(2);
            phys2d_h(&a[0], "PHYS2D_REMOVE_JOINT")?.borrow_mut()
                .remove_joint(a_int(a, 1, "PHYS2D_REMOVE_JOINT")?)?;
            Ok(Value::Nil)
        }
        #[cfg(feature = "physik")]
        "phys2d_count" => {
            arity!(1);
            Ok(Value::Int(phys2d_h(&a[0], "PHYS2D_COUNT")?.borrow().count()))
        }

        // ===== Modul: sprite (ohne SPRITE_DRAW -> das ist Grafik, in vm.rs) =====
        "sprite_new" => {
            arity!(3);
            let img = a_int(a, 0, "SPRITE_NEW")?;
            let (fw, fh) = (a_int(a, 1, "SPRITE_NEW")? as i32, a_int(a, 2, "SPRITE_NEW")? as i32);
            if fw <= 0 || fh <= 0 { return err("SPRITE_NEW: frame_w und frame_h muessen > 0 sein"); }
            Ok(Value::Sprite(Rc::new(RefCell::new(SpriteObj::new(img, fw, fh)))))
        }
        "sprite_set_pos" => { arity!(3); let s = spr(&a[0], "SPRITE_SET_POS")?; let mut s = s.borrow_mut(); s.x = a_num(a, 1, "SPRITE_SET_POS")?; s.y = a_num(a, 2, "SPRITE_SET_POS")?; Ok(Value::Nil) }
        "sprite_set_velocity" => { arity!(3); let s = spr(&a[0], "SPRITE_SET_VELOCITY")?; let mut s = s.borrow_mut(); s.vx = a_num(a, 1, "SPRITE_SET_VELOCITY")?; s.vy = a_num(a, 2, "SPRITE_SET_VELOCITY")?; Ok(Value::Nil) }
        "sprite_get_x" => { arity!(1); Ok(Value::Float(spr(&a[0], "SPRITE_GET_X")?.borrow().x)) }
        "sprite_get_y" => { arity!(1); Ok(Value::Float(spr(&a[0], "SPRITE_GET_Y")?.borrow().y)) }
        "sprite_get_width" => { arity!(1); Ok(Value::Int(spr(&a[0], "SPRITE_GET_WIDTH")?.borrow().frame_w as i64)) }
        "sprite_get_height" => { arity!(1); Ok(Value::Int(spr(&a[0], "SPRITE_GET_HEIGHT")?.borrow().frame_h as i64)) }
        "sprite_set_flip" => {
            arity!(3); let s = spr(&a[0], "SPRITE_SET_FLIP")?; let mut s = s.borrow_mut();
            s.flip_x = a_schalter(a, 1, "SPRITE_SET_FLIP")?; s.flip_y = a_schalter(a, 2, "SPRITE_SET_FLIP")?; Ok(Value::Nil)
        }
        "sprite_set_scale" => {
            arity!(3); let sx = a_num(a, 1, "SPRITE_SET_SCALE")?; let sy = a_num(a, 2, "SPRITE_SET_SCALE")?;
            if sx <= 0.0 || sy <= 0.0 { return err("SPRITE_SET_SCALE: Skalierung muss > 0 sein"); }
            let s = spr(&a[0], "SPRITE_SET_SCALE")?; let mut s = s.borrow_mut(); s.scale_x = sx; s.scale_y = sy; Ok(Value::Nil)
        }
        "sprite_tint" => {
            arity!(2); let c = a_int(a, 1, "SPRITE_TINT")?;
            // Mit Deckkraft wie jede Farbe (bis 2026.53 nur 0..0xFFFFFF).
            if !(0..=0xFFFF_FFFF).contains(&c) { return err("SPRITE_TINT: Farbe muss 0..&HFFFFFFFF sein"); }
            spr(&a[0], "SPRITE_TINT")?.borrow_mut().tint = Some(c); Ok(Value::Nil)
        }
        "sprite_tint_clear" => { arity!(1); spr(&a[0], "SPRITE_TINT_CLEAR")?.borrow_mut().tint = None; Ok(Value::Nil) }
        "sprite_add_anim" => {
            arity!(5);
            let name = a_text(a, 1, "SPRITE_ADD_ANIM")?.to_string();
            if name.is_empty() { return err("SPRITE_ADD_ANIM: name muss nicht-leerer STRING sein"); }
            let first = a_int(a, 2, "SPRITE_ADD_ANIM")? as i32;
            let last = a_int(a, 3, "SPRITE_ADD_ANIM")? as i32;
            let fps = a_num(a, 4, "SPRITE_ADD_ANIM")?;
            if first < 0 || last < first { return err("SPRITE_ADD_ANIM: first >= 0 und last >= first noetig"); }
            if fps < 0.0 { return err("SPRITE_ADD_ANIM: fps muss >= 0 sein"); }
            spr(&a[0], "SPRITE_ADD_ANIM")?.borrow_mut().anims.insert(name, (first, last, fps)); Ok(Value::Nil)
        }
        "sprite_play" => { arity!(2); let n = a_text(a, 1, "SPRITE_PLAY")?.to_string(); spr(&a[0], "SPRITE_PLAY")?.borrow_mut().play(&n, true)?; Ok(Value::Nil) }
        "sprite_play_once" => { arity!(2); let n = a_text(a, 1, "SPRITE_PLAY_ONCE")?.to_string(); spr(&a[0], "SPRITE_PLAY_ONCE")?.borrow_mut().play(&n, false)?; Ok(Value::Nil) }
        "sprite_current_anim" => { arity!(1); Ok(Value::str_rc(&spr(&a[0], "SPRITE_CURRENT_ANIM")?.borrow().current_anim)) }
        "sprite_is_finished" => { arity!(1); Ok(Value::Bool(spr(&a[0], "SPRITE_IS_FINISHED")?.borrow().finished)) }
        "sprite_set_frame" => {
            arity!(2); let idx = a_int(a, 1, "SPRITE_SET_FRAME")?;
            if idx < 0 { return err("SPRITE_SET_FRAME: idx muss >= 0 sein"); }
            spr(&a[0], "SPRITE_SET_FRAME")?.borrow_mut().current_frame = idx as i32; Ok(Value::Nil)
        }
        "sprite_get_frame" => { arity!(1); Ok(Value::Int(spr(&a[0], "SPRITE_GET_FRAME")?.borrow().current_frame as i64)) }
        "sprite_update" => {
            arity!(2); let dt = dt_ms(&a[1], "SPRITE_UPDATE")?;
            spr(&a[0], "SPRITE_UPDATE")?.borrow_mut().update_f(dt); Ok(Value::Nil)
        }
        // Die Frist fuer den Aufbau JEDER Verbindung (verbinden.rs): NET, WS,
        // MQTT, SMTP, Modbus, Firmata, Datenbank. Vorgabe 5000 ms.
        "net_set_connect_timeout" => {
            arity!(1);
            crate::verbinden::aufbau_setzen(crate::argument::a_frist(a, 0, "NET_SET_CONNECT_TIMEOUT", false)?);
            Ok(Value::Nil)
        }
        "net_get_connect_timeout" => { arity!(0); Ok(Value::Int(crate::verbinden::aufbau().as_millis() as i64)) }
        // Der Bild-Schritt in Sekunden wie DELTA() (Regel 9); SPRITE_UPDATE
        // bleibt bei ms (Bericht 2, B1).
        "sprite_step" => {
            arity!(2); let dt = bild_schritt_s(&a[1], "SPRITE_STEP")?;
            spr(&a[0], "SPRITE_STEP")?.borrow_mut().update_f(dt * 1000.0); Ok(Value::Nil)
        }
        // Treffer rechnen mit dem Kasten, den SPRITE_DRAW zeichnet: ab (x, y),
        // Bildgroesse mal SPRITE_SET_SCALE. Bis 2026.53 ohne Skala -- ein
        // dreifach gross gezeichneter Sprite traf nur in seiner linken oberen
        // Ecke (Bericht A6.6).
        "sprite_collides" => {
            arity!(2);
            let (ax, ay, aw, ah) = sprite_kasten(&spr(&a[0], "SPRITE_COLLIDES")?.borrow());
            let (bx, by, bw, bh) = sprite_kasten(&spr(&a[1], "SPRITE_COLLIDES")?.borrow());
            Ok(Value::Bool(ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by))
        }
        "sprite_hit_box" => {
            arity!(5);
            let (sx, sy, sw, sh) = sprite_kasten(&spr(&a[0], "SPRITE_HIT_BOX")?.borrow());
            let (x, y, w, h) = (a_num(a, 1, "SPRITE_HIT_BOX")?, a_num(a, 2, "SPRITE_HIT_BOX")?, a_num(a, 3, "SPRITE_HIT_BOX")?, a_num(a, 4, "SPRITE_HIT_BOX")?);
            Ok(Value::Bool(sx < x + w && sx + sw > x && sy < y + h && sy + sh > y))
        }
        "sprite_hit_point" => {
            arity!(3);
            let (sx, sy, sw, sh) = sprite_kasten(&spr(&a[0], "SPRITE_HIT_POINT")?.borrow());
            let (x, y) = (a_num(a, 1, "SPRITE_HIT_POINT")?, a_num(a, 2, "SPRITE_HIT_POINT")?);
            Ok(Value::Bool(sx <= x && x < sx + sw && sy <= y && y < sy + sh))
        }

        // ===== Modul: animfsm (Animations-State-Machine, datengetrieben) =====
        "anim_fsm_load" => {
            arity!(1);
            let path = a_text(a, 0, "ANIM_FSM_LOAD")?;
            let resolved = resolve_asset_path(path);
            let text = text_lesen(&resolved, None, "ANIM_FSM_LOAD")?;
            let data: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| format!("ANIM_FSM_LOAD: '{}': {}", resolved, json_fehler_text(&e)))?;
            let fsm = crate::animfsm::AnimFsmObj::from_json(&data)?;
            Ok(Value::AnimFsm(std::rc::Rc::new(std::cell::RefCell::new(fsm))))
        }
        "anim_fsm_setup" => {
            arity!(2);
            let f = fsm_h(&a[0], "ANIM_FSM_SETUP")?;
            let sp = spr(&a[1], "ANIM_FSM_SETUP")?;
            f.borrow().setup(&mut sp.borrow_mut())?;
            Ok(Value::Nil)
        }
        "anim_fsm_update" => {
            arity!(3);
            let dt = dt_ms(&a[2], "ANIM_FSM_UPDATE")?;
            let f = fsm_h(&a[0], "ANIM_FSM_UPDATE")?;
            let sp = spr(&a[1], "ANIM_FSM_UPDATE")?;
            let changed = f.borrow_mut().update(&mut sp.borrow_mut(), dt)?;
            Ok(Value::Bool(changed))
        }
        "anim_fsm_step" => {
            arity!(3);
            let dt = bild_schritt_s(&a[2], "ANIM_FSM_STEP")?;
            let f = fsm_h(&a[0], "ANIM_FSM_STEP")?;
            let sp = spr(&a[1], "ANIM_FSM_STEP")?;
            let changed = f.borrow_mut().update(&mut sp.borrow_mut(), dt * 1000.0)?;
            Ok(Value::Bool(changed))
        }
        "anim_fsm_force" => {
            arity!(3);
            let state = a_text(a, 2, "ANIM_FSM_FORCE")?.to_string();
            let f = fsm_h(&a[0], "ANIM_FSM_FORCE")?;
            let sp = spr(&a[1], "ANIM_FSM_FORCE")?;
            let changed = f.borrow_mut().force(&mut sp.borrow_mut(), &state)?;
            Ok(Value::Bool(changed))
        }
        "anim_fsm_set_bool" => {
            arity!(3);
            let name = a_text(a, 1, "ANIM_FSM_SET_BOOL")?.to_string();
            let v = match &a[2] {
                Value::Bool(b) => *b,
                _ => return err("ANIM_FSM_SET_BOOL: erwartet BOOLEAN als 3. Argument"),
            };
            fsm_h(&a[0], "ANIM_FSM_SET_BOOL")?.borrow_mut().set_bool(&name, v)?;
            Ok(Value::Nil)
        }
        "anim_fsm_set_float" => {
            arity!(3);
            let name = a_text(a, 1, "ANIM_FSM_SET_FLOAT")?.to_string();
            let v = a_num(a, 2, "ANIM_FSM_SET_FLOAT")?;
            fsm_h(&a[0], "ANIM_FSM_SET_FLOAT")?.borrow_mut().set_float(&name, v)?;
            Ok(Value::Nil)
        }
        "anim_fsm_set_int" => {
            arity!(3);
            let name = a_text(a, 1, "ANIM_FSM_SET_INT")?.to_string();
            let v = a_int(a, 2, "ANIM_FSM_SET_INT")?;
            fsm_h(&a[0], "ANIM_FSM_SET_INT")?.borrow_mut().set_int(&name, v)?;
            Ok(Value::Nil)
        }
        "anim_fsm_trigger" => {
            arity!(2);
            let name = a_text(a, 1, "ANIM_FSM_TRIGGER")?.to_string();
            fsm_h(&a[0], "ANIM_FSM_TRIGGER")?.borrow_mut().trigger(&name)?;
            Ok(Value::Nil)
        }
        "anim_fsm_state" => {
            arity!(1);
            Ok(Value::str_rc(&fsm_h(&a[0], "ANIM_FSM_STATE")?.borrow().current))
        }
        "anim_fsm_get_float" => {
            arity!(2);
            let name = a_text(a, 1, "ANIM_FSM_GET_FLOAT")?;
            Ok(Value::Float(fsm_h(&a[0], "ANIM_FSM_GET_FLOAT")?.borrow().get_num(name)?))
        }
        "anim_fsm_get_int" => {
            arity!(2);
            let name = a_text(a, 1, "ANIM_FSM_GET_INT")?;
            Ok(Value::Int(fsm_h(&a[0], "ANIM_FSM_GET_INT")?.borrow().get_num(name)? as i64))
        }
        "anim_fsm_get_bool" => {
            arity!(2);
            let name = a_text(a, 1, "ANIM_FSM_GET_BOOL")?;
            Ok(Value::Bool(fsm_h(&a[0], "ANIM_FSM_GET_BOOL")?.borrow().get_num(name)? != 0.0))
        }

        // ===== Core File-I/O =====
        "fileexists" => { arity!(1); Ok(Value::Bool(std::path::Path::new(&resolve_asset_path(a_text(a, 0, "FILEEXISTS")?)).is_file())) }
        // Datei-Mgmt + Pfad-Zerlegung (ergaenzt die WP3-Pfad-API DIRLIST/RENAME/
        // PATHJOIN/MKDIR/DIREXISTS weiter unten -- KEINE Duplikate anlegen!).
        "copyfile" => {
            arity!(2);
            // Die Quelle wie jede gelesene Datei (resolve_asset_path) -- bis
            // 2026.53 fand FILEEXISTS sie, COPYFILE nicht.
            let quelle = resolve_asset_path(a_text(a, 0, "COPYFILE")?);
            let ziel = a_text(a, 1, "COPYFILE")?;
            std::fs::copy(&quelle, ziel).map_err(|e| {
                if !std::path::Path::new(&quelle).is_file() { datei_fehler("COPYFILE", &quelle, &e) }
                else { format!("COPYFILE: '{}' -> '{}': {}", quelle, ziel, e) }
            })?;
            Ok(Value::Nil)
        }
        "appendfile" => {
            // APPENDFILE(pfad$, text$ [, kodierung$]) -- Text ans Dateiende
            // haengen (legt sie an).
            arity!(2, 3);
            let kod = if a.len() > 2 { Some(a_text(a, 2, "APPENDFILE")?) } else { None };
            text_schreiben(a_text(a, 0, "APPENDFILE")?, a_text(a, 1, "APPENDFILE")?,
                           kod, "APPENDFILE", true)?;
            Ok(Value::Nil)
        }
        "basename" => {
            // BASENAME(pfad$) -> letzter Pfad-Bestandteil (Datei-/Ordnername).
            arity!(1);
            let p = a_text(a, 0, "BASENAME")?;
            let name = std::path::Path::new(p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            Ok(Value::str_rc(&name))
        }
        "dirname" => {
            // DIRNAME(pfad$) -> Verzeichnis-Anteil (ohne letzten Bestandteil).
            arity!(1);
            let p = a_text(a, 0, "DIRNAME")?;
            let dir = std::path::Path::new(p).parent().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            Ok(Value::str_rc(&dir))
        }
        "realpath$" => {
            // REALPATH$(pfad$) -> der volle, bereinigte Pfad: absolut, `.`/`..`
            // aufgeloest, Verknuepfungen verfolgt, die Schreibweise der Platte.
            // Gibt es die Datei nicht, wird nur absolut gemacht und bereinigt.
            arity!(1);
            Ok(Value::str_rc(echter_pfad(a_text(a, 0, "REALPATH$")?)))
        }
        "samefile" => {
            // SAMEFILE(a$, b$) -> meinen beide Pfade dieselbe Datei? Ein Text-
            // vergleich irrt bei `/` gegen `\`, bei `lib/../x.dh`, bei kurzen
            // 8.3-Namen und (unter Windows) bei Gross/klein.
            arity!(2);
            let x = echter_pfad(a_text(a, 0, "SAMEFILE")?);
            let y = echter_pfad(a_text(a, 1, "SAMEFILE")?);
            #[cfg(windows)]
            let gleich = x.to_lowercase() == y.to_lowercase();
            #[cfg(not(windows))]
            let gleich = x == y;
            Ok(Value::Bool(gleich))
        }
        "openfile" => {
            arity!(2, 3);
            let path = a_text(a, 0, "OPENFILE")?.to_string();
            let mode = a_text(a, 1, "OPENFILE")?;
            let kod = match a.len() > 2 {
                true => crate::kodierung::aus_name(a_text(a, 2, "OPENFILE")?, "OPENFILE")?,
                false => crate::kodierung::Kodierung::Utf8,
            };
            let h = match mode {
                // Die Meldung nennt die Datei: "OPENFILE: Das System kann die
                // angegebene Datei nicht finden" sagte nicht, welche (Buch
                // "Kleine Wunder", Kapitel 23).
                "r" => {
                    let p = resolve_asset_path(&path);
                    datei_da(&p, "OPENFILE")?;
                    FileH::Read(std::io::BufReader::new(std::fs::File::open(&p)
                        .map_err(|e| format!("OPENFILE: '{}': {}", path, e))?))
                }
                "w" => FileH::Write(std::fs::File::create(&path).map_err(|e| format!("OPENFILE: '{}': {}", path, e))?),
                "a" => FileH::Write(std::fs::OpenOptions::new().append(true).create(true).open(&path)
                    .map_err(|e| format!("OPENFILE: '{}': {}", path, e))?),
                _ => return err(format!("OPENFILE: ungueltiger Modus '{}' (erlaubt: r, w, a)", mode)),
            };
            Ok(Value::File(Rc::new(RefCell::new(DhFile { path, h, kod, am_anfang: true }))))
        }
        "closefile" => {
            arity!(1);
            let f = file_h(&a[0], "CLOSEFILE")?;
            f.borrow_mut().h = FileH::Closed;
            Ok(Value::Nil)
        }
        "readline" => {
            arity!(1);
            let f = file_h(&a[0], "READLINE")?;
            let mut f = f.borrow_mut();
            let (kod, anfang, pfad) = (f.kod, f.am_anfang, f.path.clone());
            f.am_anfang = false;
            match f.leser() {
                Some(r) => {
                    // Bewusst byteweise bis zum Zeilenende statt read_line:
                    // read_line kann nur UTF-8, und seine Fehlermeldung waere
                    // wieder das nackte "stream did not contain valid UTF-8".
                    // Bei allen drei Kodierungen ist 0x0A ausserdem eindeutig
                    // ein Zeilenende (Ein-Byte-Kodierungen bzw. UTF-8, wo
                    // Folgebytes immer >= 0x80 sind) -- das Trennen VOR dem
                    // Dekodieren zerschneidet also nie ein Zeichen.
                    let mut roh: Vec<u8> = Vec::new();
                    r.read_until(b'\n', &mut roh).map_err(|e| format!("READLINE: {}", e))?;
                    crate::kodierung::zeilenende_ab(&mut roh);   // eine Regel fuer alle Zeilenleser
                    let line = crate::kodierung::dekodieren(&roh, kod, "READLINE", &pfad)?;
                    let line = if anfang { crate::kodierung::ohne_bom(line) } else { line };
                    Ok(Value::str_rc(&line))
                }
                None => err("READLINE: Datei wurde nicht im Lese-Modus geoeffnet"),
            }
        }
        "readall$" | "readall" => {
            arity!(1, 2);
            // Mit einem PFAD statt eines FILE-Handles: die ganze Datei auf
            // einmal -- so schreibt es jeder zuerst, und vorher war es ein
            // Fehler ("READALL$ erwartet FILE"). Die Kodierung wie bei
            // READLINES: die Meldung fuer eine Datei, die kein UTF-8 ist,
            // raet dazu, und vorher lehnte READALL das zweite Argument ab.
            if let Value::Str(pfad) = &a[0] {
                let kod = if a.len() > 1 { Some(a_text(a, 1, "READALL$")?) } else { None };
                return Ok(Value::str_rc(text_lesen(pfad, kod, "READALL$")?));
            }
            if a.len() > 1 {
                return err("READALL$: die Kodierung einer offenen Datei steht schon bei FILE_OPEN(pfad, modus, kodierung)");
            }
            let f = file_h(&a[0], "READALL$")?;
            let mut f = f.borrow_mut();
            let (kod, anfang, pfad) = (f.kod, f.am_anfang, f.path.clone());
            f.am_anfang = false;
            match f.leser() {
                Some(r) => {
                    let mut roh: Vec<u8> = Vec::new();
                    r.read_to_end(&mut roh).map_err(|e| format!("READALL$: {}", e))?;
                    let s = crate::kodierung::dekodieren(&roh, kod, "READALL$", &pfad)?;
                    let s = if anfang { crate::kodierung::ohne_bom(s) } else { s };
                    Ok(Value::str_rc(&s))
                }
                None => err("READALL$: Datei wurde nicht im Lese-Modus geoeffnet"),
            }
        }
        "endoffile" => {
            arity!(1);
            let f = file_h(&a[0], "ENDOFFILE")?;
            // EOF ist derselbe Befehl (namen::GLEICH); die Meldung nennt den
            // geschriebenen Namen (Vm::fehler_benennen).
            let mut f = f.borrow_mut();
            match f.leser() {
                // fill_buf blockiert an einer Pipe, bis entweder Daten da sind
                // oder die Gegenseite schliesst -- genau das ist die Frage
                // "ist noch etwas da?", und genau deshalb funktioniert die
                // Schleife `WHILE NOT ENDOFFILE(f)` auch an der
                // Standardeingabe.
                Some(r) => Ok(Value::Bool(r.fill_buf().map_err(|e| format!("ENDOFFILE: {}", e))?.is_empty())),
                None => err("ENDOFFILE: Datei wurde nicht im Lese-Modus geoeffnet"),
            }
        }
        "writeline" | "write" => {
            arity!(2);
            let ruf = name.to_uppercase();
            let text = a_text(a, 1, &ruf)?.to_string();
            let f = file_h(&a[0], &ruf)?;
            let mut f = f.borrow_mut();
            let kod = f.kod;
            match &mut f.h {
                FileH::Write(w) => {
                    let payload = if name == "writeline" { format!("{}\n", text) } else { text };
                    let bytes = crate::kodierung::kodieren(&payload, kod, &ruf)?;
                    // utf8bom: das BOM gehoert vor die leere Datei, nicht vor jede Zeile.
                    let bom = crate::kodierung::bom_vorn(kod);
                    if !bom.is_empty() && w.metadata().map(|m| m.len() == 0).unwrap_or(false) {
                        w.write_all(bom).map_err(|e| format!("WRITE: {}", e))?;
                    }
                    w.write_all(&bytes).map_err(|e| format!("WRITE: {}", e))?;
                    Ok(Value::Nil)
                }
                _ => err("WRITE: Datei wurde nicht im Schreib-Modus geoeffnet"),
            }
        }
        // --- Datei/Verzeichnis (WP3, pfadbasiert -- kein FILE-Handle) ---
        "file_is_link" => {
            // FILE_IS_LINK(path$) -- ein symbolischer Link oder (Windows) eine
            // Junction, ohne ihm zu folgen; FALSE, wenn es den Pfad nicht gibt
            // (Bildzwilling, Befund 8).
            arity!(1);
            let p = resolve_asset_path(a_text(a, 0, "FILE_IS_LINK")?);
            Ok(Value::Bool(std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink()).unwrap_or(false)))
        }
        "direxists" => { arity!(1); Ok(Value::Bool(std::path::Path::new(&resolve_asset_path(a_text(a, 0, "DIREXISTS")?)).is_dir())) }
        "dirlist" => {
            // DIR_LIST(pfad [, muster [, recursive [, kind$]]]) -- mit
            // recursive = TRUE wie DIR_LIST_REC. Ein leeres Muster heisst
            // "alles", damit `DIR_LIST(p, recursive: TRUE)` ohne Muster geht.
            // kind$ waehlt Dateien, Ordner oder beides mit "/" an Ordnern --
            // ohne ein DIR_EXISTS je Eintrag (Bildzwilling, Befund 8).
            arity!(1, 4);
            let path_r = resolve_asset_path(a_text(a, 0, "DIRLIST")?);
            let path = path_r.as_str();
            let muster = if a.len() > 1 { Some(a_text(a, 1, "DIRLIST")?).filter(|m| !m.is_empty()) } else { None };
            let rekursiv = a.len() > 2 && crate::argument::a_schalter(a, 2, "DIRLIST")?;
            let art = if a.len() > 3 {
                crate::argument::optionswort("DIR_LIST", "Art", a_text(a, 3, "DIRLIST")?, LISTEN_ARTEN)?
            } else { "all" };
            if rekursiv {
                // Rekursiv heisst "alles" wie bisher: nur Dateien.
                let art = if art == "all" { "files" } else { art };
                let mut raus: Vec<String> = Vec::new();
                baum_lesen(std::path::Path::new(path), "", muster, art, &mut raus, "DIRLIST")?;
                return Ok(new_str_array(raus));
            }
            Ok(new_str_array(verzeichnis_lesen(path, muster, art, "DIRLIST")?))
        }
        "dirlist_rec" => {
            // Rekursiv -- liefert DATEIEN (keine Ordner) als Pfade relativ
            // zum Startordner, immer mit `/` getrennt.
            arity!(1, 2);
            let path_r = resolve_asset_path(a_text(a, 0, "DIRLIST_REC")?);
            let path = path_r.as_str();
            // Ein leeres Muster heisst "alles" wie bei DIRLIST -- bis 2026.53
            // passte es hier auf nichts (eine leere Filtervariable lieferte
            // still ein leeres Feld).
            let muster = if a.len() > 1 { Some(a_text(a, 1, "DIRLIST_REC")?).filter(|m| !m.is_empty()) } else { None };
            let mut raus: Vec<String> = Vec::new();
            baum_lesen(std::path::Path::new(path), "", muster, "files", &mut raus, "DIRLIST_REC")?;
            Ok(new_str_array(raus))
        }
        "rmdir" => {
            // RMDIR(pfad$ [, mit_inhalt]) -- ohne das zweite Argument nur ein
            // LEERES Verzeichnis. Ein Aufruf, der versehentlich einen ganzen
            // Baum loescht, ist der teuerste Tippfehler, den ein Dateibefehl
            // anrichten kann; das Mitloeschen muss man deshalb hinschreiben.
            arity!(1, 2);
            let path = a_text(a, 0, "RMDIR")?;
            let alles = match a.get(1) {
                None => false,
                // Bewusst streng, anders als jeder andere Schalter: das
                // Mitloeschen muss man mit TRUE hinschreiben.
                Some(Value::Bool(b)) => *b,
                Some(_) => return err("RMDIR: 2. Argument muss BOOLEAN sein (Inhalt mitloeschen?)"),
            };
            let r = if alles { std::fs::remove_dir_all(path) } else { std::fs::remove_dir(path) };
            r.map_err(|e| {
                if !alles && std::path::Path::new(path).is_dir() {
                    format!("RMDIR: '{}': {} -- fuer ein Verzeichnis MIT Inhalt: RMDIR(pfad, TRUE)", path, e)
                } else {
                    ordner_fehler("RMDIR", path, &e)
                }
            })?;
            Ok(Value::Nil)
        }
        "filetime" => {
            // Wann wurde die Datei zuletzt geaendert? Sekunden seit 1970 --
            // dieselbe Zeitrechnung wie das Modul `zeit`, damit sich
            // ZEIT_DIFF(FILETIME(f), ZEIT_JETZT()) rechnen laesst.
            arity!(1);
            let path = a_text(a, 0, "FILETIME")?;
            let md = std::fs::metadata(resolve_asset_path(path))
                .map_err(|e| datei_fehler("FILETIME", path, &e))?;
            let m = md.modified().map_err(|e| format!("FILETIME: {}: {}", path, e))?;
            let utc = m.duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                // Vor 1970 geaenderte Dateien gibt es (falsch gestellte Uhr) --
                // dann der negative Abstand statt eines Fehlers.
                .unwrap_or_else(|e| -(e.duration().as_secs() as i64));
            // Ortszeit mit dem Versatz vom TAG DER DATEI (Sommer- oder
            // Winterzeit), wie ZEIT_AUS_UNIX. Bis 2026.53 galt der Versatz
            // von heute: eine Datei vom Juli stand im Winter eine Stunde frueh.
            Ok(Value::Int(crate::zeit::aus_unix_mit(utc, lokaler_versatz)))
        }
        "tempdir$" => {
            arity!(0);
            Ok(Value::str_rc(std::env::temp_dir().to_string_lossy()))
        }
        "dir_user_data$" => {
            // DIR_USER_DATA$(app$) -- der Ordner, in dem ein Programm die Daten
            // seines Benutzers ablegt, angelegt, wenn es ihn noch nicht gibt.
            // Ein Programm unter "Programme" darf neben sich nichts schreiben
            // (Buch "Fenster, Formulare, Daten", Kapitel 23).
            arity!(1);
            let app = a_text(a, 0, "DIR_USER_DATA$")?.trim();
            if app.is_empty() || app == "." || app == ".." || app.contains(['/', '\\']) {
                return err("DIR_USER_DATA$: erwartet den Namen des Programms (ohne / und \\)");
            }
            let Some(basis) = benutzer_datenordner() else {
                return err("DIR_USER_DATA$: kein Benutzerordner (APPDATA bzw. HOME ist nicht gesetzt)");
            };
            let ordner = basis.join(app);
            std::fs::create_dir_all(&ordner).map_err(|e| format!("DIR_USER_DATA$: {}: {}", ordner.display(), e))?;
            Ok(Value::str_rc(ordner.to_string_lossy()))
        }
        "dir_known$" => {
            // DIR_KNOWN$(name$) -- Bilder, Downloads, Schreibtisch ... wie das
            // System sie kennt (auch umgeleitet); "" wenn es den Ordner nicht
            // gibt (Bildzwilling, Befund 11). bekannte_ordner.rs.
            arity!(1);
            let name = crate::argument::optionswort("DIR_KNOWN$", "Ordner", a_text(a, 0, "DIR_KNOWN$")?, crate::bekannte_ordner::NAMEN)?;
            Ok(Value::str_rc(crate::bekannte_ordner::ordner(name)))
        }
        "file_trash" => {
            // FILE_TRASH(path$) -- in den Papierkorb statt endgueltig
            // loeschen (Bildzwilling, Befund 2). papierkorb.rs.
            arity!(1);
            crate::papierkorb::wegwerfen(a_text(a, 0, "FILE_TRASH")?)?;
            Ok(Value::Nil)
        }
        "file_trash_restore" => {
            // FILE_TRASH_RESTORE(path$) -- das zuletzt von diesem Ort in den
            // Papierkorb Verschobene zurueckholen; FALSE, wenn dort nichts
            // von hier liegt (Bildzwilling, Befund 10).
            arity!(1);
            Ok(Value::Bool(crate::papierkorb::zurueckholen(a_text(a, 0, "FILE_TRASH_RESTORE")?)?))
        }
        // TRASH_SIZE() / TRASH_COUNT() / TRASH_EMPTY() -- der Papierkorb als
        // Ganzes (Plattenputz, Befund 1). papierkorb.rs.
        "trash_size" => { arity!(0); Ok(Value::Int(crate::papierkorb::inhalt("TRASH_SIZE")?.0)) }
        "trash_count" => { arity!(0); Ok(Value::Int(crate::papierkorb::inhalt("TRASH_COUNT")?.1)) }
        "trash_empty" => { arity!(0); crate::papierkorb::leeren()?; Ok(Value::Nil) }
        // DISK_FREE(path$) / DISK_SIZE(path$) -- Bytes auf dem Laufwerk von
        // path$ (Plattenputz, Befund 2). platte.rs.
        "disk_free" => { arity!(1); Ok(Value::Int(crate::platte::platz(a_text(a, 0, "DISK_FREE")?, "DISK_FREE")?.0)) }
        "disk_size" => { arity!(1); Ok(Value::Int(crate::platte::platz(a_text(a, 0, "DISK_SIZE")?, "DISK_SIZE")?.1)) }
        // PROCESS_LIST() / PROCESS_EXISTS(name$) -- laufende Programme des
        // Systems (Plattenputz, Befund 3). prozessliste.rs.
        "process_list" => { arity!(0); Ok(new_str_array(crate::prozessliste::liste()?)) }
        "process_exists" => { arity!(1); Ok(Value::Bool(crate::prozessliste::gibt_es(a_text(a, 0, "PROCESS_EXISTS")?)?)) }
        "file_set_time" => {
            // FILE_SET_TIME(path$, time) -- die Aenderungszeit setzen, in der
            // Zeitrechnung von FILE_TIME (Ortszeit, Sekunden seit 1970):
            // FILE_SET_TIME(p, FILE_TIME(q)) uebertraegt sie genau. Fuer
            // Pruefungen mit "alten" Dateien und zum Erhalten der Zeit beim
            // Kopieren (Plattenputz, Befund 4).
            arity!(2);
            let path = a_text(a, 0, "FILE_SET_TIME")?;
            let t = need_int(&a[1], "FILE_SET_TIME")?;
            let utc = crate::zeit::nach_unix_mit(t, lokaler_versatz);
            let zeit = if utc >= 0 {
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(utc as u64)
            } else {
                std::time::UNIX_EPOCH - std::time::Duration::from_secs(utc.unsigned_abs())
            };
            let p = resolve_asset_path(path);
            // Nur mit dem Recht, Attribute zu schreiben (FILE_WRITE_ATTRIBUTES),
            // und mit BACKUP_SEMANTICS -- so geht es auch an einem Ordner und
            // an einer schreibgeschuetzten Datei. Unter Unix genuegt ein
            // lesend geoeffneter Griff (futimens) fuer den Besitzer.
            #[cfg(windows)]
            let f = {
                use std::os::windows::fs::OpenOptionsExt;
                std::fs::OpenOptions::new().access_mode(0x0100).custom_flags(0x0200_0000).open(&p)
            };
            #[cfg(not(windows))]
            let f = std::fs::File::open(&p);
            let f = f.map_err(|e| datei_fehler("FILE_SET_TIME", path, &e))?;
            f.set_modified(zeit).map_err(|e| format!("FILE_SET_TIME: '{}': {}", path, e))?;
            Ok(Value::Nil)
        }
        "dir_list_info" => {
            // DIR_LIST_INFO(path$ [, pattern$]) -- je Eintrag ein Tupel
            // (name$, size, time, kind$) mit kind$ "file", "dir" oder "link"
            // (Links und Junctions, ohne ihnen zu folgen; Groesse und Zeit des
            // Links selbst). Groesse und Zeit kommen unter Windows aus dem
            // Auflisten selbst -- ohne FILE_SIZE und FILE_TIME je Datei
            // (Plattenputz, Befund 5: der Benutzerordner brauchte so vier
            // Minuten). Zeit wie FILE_TIME, Ordner haben Groesse 0.
            arity!(1, 2);
            let pfad = a_text(a, 0, "DIR_LIST_INFO")?;
            let p = resolve_asset_path(pfad);
            let muster = if a.len() > 1 { Some(a_text(a, 1, "DIR_LIST_INFO")?).filter(|m| !m.is_empty()) } else { None };
            let rd = std::fs::read_dir(&p).map_err(|e| ordner_fehler("DIR_LIST_INFO", pfad, &e))?;
            let mut v: Vec<(String, i64, i64, &'static str)> = Vec::new();
            for e in rd {
                let Ok(e) = e else { continue };
                let name = e.file_name().to_string_lossy().into_owned();
                if !muster.map(|m| passt_muster(&name, m)).unwrap_or(true) { continue; }
                // DirEntry::metadata folgt keinem Link (Windows: aus den
                // Daten des Auflistens, Unix: lstat).
                let Ok(md) = e.metadata() else { continue };
                let art = if md.file_type().is_symlink() { "link" } else if md.is_dir() { "dir" } else { "file" };
                let groesse = if art == "file" { md.len() as i64 } else { 0 };
                let zeit = md.modified().ok().map(|m| m.duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64).unwrap_or_else(|e| -(e.duration().as_secs() as i64)))
                    .map(|utc| crate::zeit::aus_unix_mit(utc, lokaler_versatz)).unwrap_or(0);
                v.push((name, groesse, zeit, art));
            }
            v.sort_by(|x, y| x.0.cmp(&y.0));
            let n = v.len() as i64;
            let mut arr = DhArray::new("tuple".to_string(), vec![n], || Value::Tuple(Rc::new(vec![])));
            for (i, (name, groesse, zeit, art)) in v.into_iter().enumerate() {
                arr.cells.set(i, Value::Tuple(Rc::new(vec![Value::str_rc(&name), Value::Int(groesse), Value::Int(zeit), Value::str_rc(art)])));
            }
            Ok(Value::Array(Rc::new(RefCell::new(arr))))
        }
        "image_exif$" => {
            // IMAGE_EXIF$(path$, key$) -- eine Angabe aus den EXIF-Daten eines
            // Fotos (Aufnahmedatum, Ausrichtung, Kamera, Ort); "" wenn das
            // Foto sie nicht hat. Ohne Fenster: gelesen wird nur die Datei
            // (exif.rs). Auch fuer HEIC, das LOADIMAGE nicht liest
            // (Bildzwilling, Befund 4).
            arity!(2);
            let pfad = a_text(a, 0, "IMAGE_EXIF$")?;
            let schluessel = crate::argument::optionswort("IMAGE_EXIF$", "Schluessel", a_text(a, 1, "IMAGE_EXIF$")?, crate::exif::SCHLUESSEL)?;
            let bytes = datei_lesen(pfad, "IMAGE_EXIF$")?;
            let felder = crate::exif::aus_datei(&bytes);
            Ok(Value::str_rc(felder.get(schluessel).map(String::as_str).unwrap_or("")))
        }
        "image_set_auto_orient" => {
            // IMAGE_SET_AUTO_ORIENT(on) -- drehen LOADIMAGE und
            // IMAGE_FROM_BUFFER ein Foto nach seiner EXIF-Ausrichtung?
            // Vorgabe TRUE (seit 2026.62); gilt fuer Bilder, die danach
            // geladen werden.
            arity!(1);
            let an = need_flag(&a[0], "IMAGE_SET_AUTO_ORIENT")?;
            crate::exif::AUSRICHTEN.store(an, std::sync::atomic::Ordering::Relaxed);
            Ok(Value::Nil)
        }
        "image_get_auto_orient" => {
            arity!(0);
            Ok(Value::Bool(crate::exif::ausrichten_an()))
        }
        "tempfile$" => {
            // TEMPFILE$([praefix$ [, endung$]]) -- ein noch nicht vergebener
            // Name im Temp-Ordner. Die Datei wird LEER ANGELEGT: sonst
            // koennte zwischen "Name ausgedacht" und "Datei geschrieben" ein
            // zweiter Lauf denselben Namen bekommen.
            arity!(0, 2);
            let praefix = match a.first() { Some(v) => need_str(v, "TEMPFILE$")?, None => "dh" };
            let endung = match a.get(1) { Some(v) => need_str(v, "TEMPFILE$")?, None => ".tmp" };
            let ordner = std::env::temp_dir();
            for _ in 0..64 {
                let mut roh = [0u8; 8];
                if getrandom::fill(&mut roh).is_err() { return err("TEMPFILE$: keine Zufallsquelle"); }
                let name = format!("{}{}{}", praefix,
                                   crate::kodierung::hex_klein(&roh),
                                   endung);
                let p = ordner.join(&name);
                // create_new: legt an ODER schlaegt fehl, wenn es die Datei
                // schon gibt -- als eine Handlung, ohne Luecke dazwischen.
                match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
                    Ok(_) => return Ok(Value::str_rc(p.to_string_lossy().into_owned())),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return err(format!("TEMPFILE$: {}: {}", p.display(), e)),
                }
            }
            err("TEMPFILE$: 64-mal keinen freien Namen gefunden")
        }
        "mkdir" => {
            arity!(1);
            std::fs::create_dir_all(a_text(a, 0, "MKDIR")?).map_err(|e| format!("MKDIR: {}", e))?;
            Ok(Value::Nil)
        }
        // Derselbe Pfad wie beim Lesen (resolve_asset_path) und dieselbe
        // Meldung mit Pfad und Suchort (datei_fehler) -- bis 2026.53 sagten
        // beide nur "os error 2" ohne Datei (Bericht A11.1).
        "deletefile" => {
            arity!(1);
            let pfad = resolve_asset_path(a_text(a, 0, "DELETEFILE")?);
            std::fs::remove_file(&pfad).map_err(|e| datei_fehler("DELETEFILE", &pfad, &e))?;
            Ok(Value::Nil)
        }
        "rename" => {
            arity!(2);
            let von = resolve_asset_path(a_text(a, 0, "RENAME")?);
            std::fs::rename(&von, a_text(a, 1, "RENAME")?).map_err(|e| datei_fehler("RENAME", &von, &e))?;
            Ok(Value::Nil)
        }
        "writeall" => {
            arity!(2, 3);
            // Ein offenes FILE-Handle wie FILE_WRITE_TEXT (Regel 13).
            if !matches!(a[0], Value::Str(_)) && matches!(a[0], Value::File(_)) {
                if a.len() > 2 {
                    return err("WRITEALL: die Kodierung einer offenen Datei steht schon bei FILE_OPEN(pfad, modus, kodierung)");
                }
                return match call_builtin("write", &a[..2]) { Some(r) => r.map_err(|e| e.replace("WRITE:", "WRITEALL:")), None => Ok(Value::Nil) };
            }
            let kod = if a.len() > 2 { Some(a_text(a, 2, "WRITEALL")?) } else { None };
            text_schreiben(a_text(a, 0, "WRITEALL")?, a_text(a, 1, "WRITEALL")?,
                           kod, "WRITEALL", false)?;
            Ok(Value::Nil)
        }
        "readlines" => {
            arity!(1, 2);
            // Ein offenes FILE-Handle wie bei READALL$ (Regel 13; bis
            // 2026.54 nur ein Pfad).
            if !matches!(a[0], Value::Str(_)) {
                if a.len() > 1 {
                    return err("READLINES: die Kodierung einer offenen Datei steht schon bei FILE_OPEN(pfad, modus, kodierung)");
                }
                let rest = match call_builtin("readall$", &a[..1]) { Some(Ok(v)) => v, Some(Err(e)) => return err(e.replace("READALL$", "READLINES")), None => Value::Nil };
                let t = match &rest { Value::Str(t) => t.to_string(), _ => String::new() };
                return Ok(new_str_array(crate::kodierung::zeilen(&t)));
            }
            let pfad = a_text(a, 0, "READLINES")?;
            let kod = if a.len() > 1 { Some(a_text(a, 1, "READLINES")?) } else { None };
            let text = text_lesen(pfad, kod, "READLINES")?;
            Ok(new_str_array(crate::kodierung::zeilen(&text)))
        }
        // TEXT_LINES(text$): Text in Zeilen nach der Regel der Zeilenleser --
        // statt SPLIT$(t, CHR$(10)) mit einem REPLACE$ fuer jedes \r danach
        // (42 Stellen im Repo, Bericht 3, F9). SPLIT$ bleibt woertlich.
        "text_lines" => {
            arity!(1);
            Ok(new_str_array(crate::kodierung::zeilen(a_text(a, 0, "TEXT_LINES")?)))
        }
        // FILE_ENCODING$(pfad$) -- welche Kodierung "auto" fuer diese Datei
        // waehlt (2026-10-14, Texteditor-Runde). Ohne die Antwort liest ein
        // Editor eine cp1252-Datei richtig und schreibt sie als UTF-8 zurueck:
        // "auto" gilt nur beim Lesen, und wer sichert, muss den Namen kennen.
        "file_encoding$" => {
            arity!(1);
            let pfad = a_text(a, 0, "FILE_ENCODING$")?;
            let bytes = datei_lesen(pfad, "FILE_ENCODING$")?;
            Ok(Value::str_rc(crate::kodierung::erkennen(&bytes)))
        }
        "filesize" => {
            arity!(1);
            let p = a_text(a, 0, "FILESIZE")?;
            let m = std::fs::metadata(resolve_asset_path(p)).map_err(|e| datei_fehler("FILESIZE", p, &e))?;
            Ok(Value::Int(m.len() as i64))
        }
        "pathjoin" => {
            if a.len() < 2 { return err(format!("PATHJOIN: erwartet mindestens 2 Argument(e), erhalten {}", a.len())); }
            // Mit '/' verbinden (deterministisch, plattformuebergreifend; raylib/
            // std akzeptieren '/' auch auf Windows). Erstes Teil behaelt fuehrendes
            // '/', folgende werden beidseitig getrimmt.
            let mut cleaned: Vec<String> = Vec::new();
            for (i, v) in a.iter().enumerate() {
                let s = need_str(v, "PATHJOIN")?;
                let t = if i == 0 { s.trim_end_matches('/') } else { s.trim_matches('/') };
                if !t.is_empty() { cleaned.push(t.to_string()); }
            }
            Ok(Value::str_rc(&cleaned.join("/")))
        }




        // ===== Mengen (WP J) =====
        // Kein eigener Typ, sondern sechs Befehle ueber einer MAP OF INTEGER,
        // deren Werte niemanden interessieren. Gemessen kostet der
        // STR$()-Umweg, den man sonst von Hand geht, 0,35 us je Aufnahme --
        // es ging hier nie um Tempo, sondern darum, dass
        // `MAPPUT(m, STR$(x), 1)` die Absicht verdeckt.
        // Siehe docs/intern/entwurf-set-builtins.md.
        "set_add" | "set_has" | "set_remove" => {
            arity!(2);
            let anz = name.to_uppercase();
            let m = match &a[0] {
                Value::Map(m) => m,
                _ => return err(format!("{}: erwartet eine MAP OF INTEGER als Menge", anz)),
            };
            let (art, key) = match &a[1] {
                Value::Int(i) => ('i', i.to_string()),
                Value::Str(s) => ('s', s.to_string()),
                andere => return err(format!(
                    "{}: Elemente sind INTEGER oder STRING, nicht {}",
                    anz, andere.type_name())),
            };
            let mut m = m.borrow_mut();
            // Auch beim Nachfragen pruefen: `SET_HAS(zahlen, "5")` ist ein
            // Tippfehler, keine Frage -- und stumm FALSE zu liefern waere die
            // unfreundlichste Antwort darauf.
            m.set_art_pruefen(art, &anz)?;
            match name {
                "set_add" => { m.put(key, Value::Int(1)); Ok(Value::Nil) }
                "set_has" => Ok(Value::Bool(m.get(&key).is_some())),
                _ => Ok(Value::Bool(m.remove(&key))),
            }
        }
        "set_size" => {
            arity!(1);
            match &a[0] {
                Value::Map(m) => Ok(Value::Int(m.borrow().len() as i64)),
                _ => err("SET_SIZE: erwartet eine MAP OF INTEGER als Menge"),
            }
        }
        "set_clear" => {
            arity!(1);
            match &a[0] {
                Value::Map(m) => { m.borrow_mut().clear(); Ok(Value::Nil) }
                _ => err("SET_CLEAR: erwartet eine MAP OF INTEGER als Menge"),
            }
        }
        "set_items" => {
            arity!(1);
            let m = match &a[0] {
                Value::Map(m) => m.borrow(),
                _ => return err("SET_ITEMS: erwartet eine MAP OF INTEGER als Menge"),
            };
            // Aufnahme-Reihenfolge ist zugesagt, nicht zufaellig: `eintraege`
            // haelt sie, und ein Test haelt die Zusage fest.
            let schluessel: Vec<String> = m.entries().iter().map(|(k, _)| k.clone()).collect();
            if m.set_art() == Some('i') {
                Ok(new_int_array(schluessel.iter()
                    .map(|k| k.parse::<i64>().unwrap_or(0)).collect()))
            } else {
                Ok(new_str_array(schluessel))
            }
        }

        // ===== ZIP (WP J) =====
        // Beim Entpacken geht jeder Eintragsname durch eine Zip-Slip-Pruefung
        // (siehe zipdatei.rs) -- ein Archiv darf `../../autoexec.bat` heissen.
        "zip_list" => {
            arity!(1);
            let roh = a_text(a, 0, "ZIP_LIST")?;
            let pfad = resolve_asset_path(roh);
            datei_da(&pfad, "ZIP_LIST")?;
            Ok(new_str_array(crate::zipdatei::liste(std::path::Path::new(&pfad)).map_err(|e| format!("ZIP_LIST: {}", e))?))
        }
        "zip_read" => {
            arity!(2);
            let pfad = resolve_asset_path(a_text(a, 0, "ZIP_READ")?);
            let name = a_text(a, 1, "ZIP_READ")?;
            datei_da(&pfad, "ZIP_READ")?;
            let daten = crate::zipdatei::lies(std::path::Path::new(&pfad), name).map_err(|e| format!("ZIP_READ: {}", e))?;
            Ok(Value::Buffer(Rc::new(RefCell::new(daten))))
        }
        "zip_read$" => {
            // ZIP_READ$(archiv$, name$ [, kodierung$]) -- liest wie READALL$:
            // BOM weg, eine andere Kodierung als UTF-8 hinten. Bis 2026.53
            // wurde ungueltiges UTF-8 still zu U+FFFD ("caf\u{fffd}").
            arity!(2, 3);
            let pfad = resolve_asset_path(a_text(a, 0, "ZIP_READ$")?);
            let name = a_text(a, 1, "ZIP_READ$")?;
            let k = match a.get(2) {
                Some(v) => crate::kodierung::aus_name(need_str(v, "ZIP_READ$")?, "ZIP_READ$")?,
                None => crate::kodierung::Kodierung::Utf8,
            };
            datei_da(&pfad, "ZIP_READ$")?;
            let daten = crate::zipdatei::lies(std::path::Path::new(&pfad), name).map_err(|e| format!("ZIP_READ$: {}", e))?;
            let text = crate::kodierung::ohne_bom(crate::kodierung::dekodieren(&daten, k, "ZIP_READ$", name)?);
            Ok(Value::str_rc(text))
        }
        "zip_extract" => {
            arity!(2);
            let pfad = resolve_asset_path(a_text(a, 0, "ZIP_EXTRACT")?);
            let ziel = a_text(a, 1, "ZIP_EXTRACT")?;
            datei_da(&pfad, "ZIP_EXTRACT")?;
            Ok(Value::Int(crate::zipdatei::entpacke(
                std::path::Path::new(&pfad), std::path::Path::new(ziel)).map_err(|e| format!("ZIP_EXTRACT: {}", e))?))
        }
        "zip_create" => {
            arity!(2);
            let pfad = a_text(a, 0, "ZIP_CREATE")?;
            let dateien = str_array(&a[1], "ZIP_CREATE")?;
            Ok(Value::Int(crate::zipdatei::packe(std::path::Path::new(pfad), &dateien).map_err(|e| format!("ZIP_CREATE: {}", e))?))
        }
        "zip_write" => {
            arity!(3);
            let pfad = a_text(a, 0, "ZIP_WRITE")?;
            let namen = str_array(&a[1], "ZIP_WRITE")?;
            // Texte ODER Puffer: bis 2026-10-16 ging jede Zelle durch
            // `str_of`, und ein BUFFER (ein PNG, ein PDF) landete still als
            // Text "<BUFFER 123 Bytes>" im Archiv.
            let inhalte: Vec<Vec<u8>> = match &a[2] {
                Value::Array(arr) => {
                    let arr = arr.borrow();
                    let mut v = Vec::with_capacity(arr.cells.len());
                    for i in 0..arr.cells.len() {
                        match arr.cells.get(i) {
                            Value::Str(t) => v.push(t.as_bytes().to_vec()),
                            Value::Buffer(b) => v.push(b.borrow().clone()),
                            andere => return err(format!(
                                "ZIP_WRITE: Inhalt {} ist {} -- erwartet wird ein Text oder ein BUFFER",
                                i, andere.type_name())),
                        }
                    }
                    v
                }
                _ => return err("ZIP_WRITE: erwartet ein ARRAY OF STRING oder ARRAY OF BUFFER".to_string()),
            };
            if namen.len() != inhalte.len() {
                return err(format!(
                    "ZIP_WRITE: {} Namen, aber {} Inhalte -- die Arrays muessen \
                     gleich lang sein", namen.len(), inhalte.len()));
            }
            let paare: Vec<(String, Vec<u8>)> = namen.into_iter()
                .zip(inhalte)
                .collect();
            Ok(Value::Int(crate::zipdatei::packe_daten(
                std::path::Path::new(pfad), &paare)?))
        }

        // ===== CSV (WP J) =====
        // Der haeufigste Datenaustausch ueberhaupt -- und bis hierher
        // Handarbeit mit SPLIT$, die bei der ersten Zelle mit Trennzeichen
        // darin falsche Ergebnisse liefert, ohne es zu melden.
        "csv_parse" => {
            arity!(1, 2);
            let text = a_text(a, 0, "CSV_PARSE")?;
            let t = crate::csv::trenner_aus(
                if a.len() > 1 { Some(a_text(a, 1, "CSV_PARSE")?) } else { None },
                "CSV_PARSE")?;
            Ok(csv_tabelle(crate::csv::lesen(text, t).map_err(|e| format!("CSV_PARSE: {}", e))?))
        }
        "csv_load" => {
            arity!(1, 3);
            let pfad = a_text(a, 0, "CSV_LOAD")?;
            let t = crate::csv::trenner_aus(
                if a.len() > 1 { Some(a_text(a, 1, "CSV_LOAD")?) } else { None },
                "CSV_LOAD")?;
            // Genau hier faellt es am haeufigsten auf: eine aus Excel
            // exportierte CSV ist auf einem deutschen Windows cp1252.
            // (Das BOM-Abschneiden steckt jetzt in text_lesen -- es gilt fuer
            // jeden Textleser, denn dieselbe Datei liest man mal so, mal so.)
            let kod = if a.len() > 2 { Some(a_text(a, 2, "CSV_LOAD")?) } else { None };
            let text = text_lesen(pfad, kod, "CSV_LOAD")?;
            Ok(csv_tabelle(crate::csv::lesen(&text, t).map_err(|e| format!("CSV_LOAD: {}", e))?))
        }
        "csv_format$" => {
            arity!(1, 2);
            let t = crate::csv::trenner_aus(
                if a.len() > 1 { Some(a_text(a, 1, "CSV_FORMAT$")?) } else { None },
                "CSV_FORMAT$")?;
            let zeilen = csv_aus_array(&a[0], "CSV_FORMAT$")?;
            Ok(Value::str_rc(crate::csv::schreiben(&zeilen, t)))
        }
        "csv_save" => {
            arity!(2, 4);
            // Das Ding zuerst, der Pfad danach (Regel 13) -- CSV_SAVE nannte
            // den Pfad zuerst und nimmt seit 2026.55 beide Reihenfolgen.
            let (pi, di) = if matches!(a[0], Value::Str(_)) { (0, 1) } else { (1, 0) };
            let pfad = a_text(a, pi, "CSV_SAVE")?;
            let t = crate::csv::trenner_aus(
                if a.len() > 2 { Some(a_text(a, 2, "CSV_SAVE")?) } else { None },
                "CSV_SAVE")?;
            let kod = if a.len() > 3 { Some(a_text(a, 3, "CSV_SAVE")?) } else { None };
            let zeilen = csv_aus_array(&a[di], "CSV_SAVE")?;
            text_schreiben(pfad, &crate::csv::schreiben(&zeilen, t), kod, "CSV_SAVE", false)?;
            Ok(Value::Nil)
        }
        "csv_row$" => {
            arity!(1, 2);
            let t = crate::csv::trenner_aus(
                if a.len() > 1 { Some(a_text(a, 1, "CSV_ROW$")?) } else { None },
                "CSV_ROW$")?;
            let zeilen = csv_aus_array(&a[0], "CSV_ROW$")?;
            let felder: Vec<String> = zeilen.into_iter().flatten().collect();
            Ok(Value::str_rc(crate::csv::zeile_schreiben(&felder, t)))
        }

        // ===== Pruefsummen und Identitaet (WP D) =====
        // CRC32/HASH (weiter oben) sind zum WIEDERERKENNEN da -- sie sagen
        // "vermutlich dieselben Daten". Die hier sind fuer Faelle, in denen
        // jemand die Antwort faelschen KOENNTE: Signaturen, Tokens, Belege.
        "sha256$" | "sha256" | "sha1$" | "sha1" | "md5$" => {
            arity!(1);
            let anz = name.to_uppercase();
            let daten = need_daten(&a[0], &anz)?;
            // Der Digest-Trait kommt ueber sha2 herein -- `digest` selbst ist nur
    // transitiv da und steht darum nicht als eigener Name zur Verfuegung.
    use sha2::Digest;
            Ok(Value::str_rc(&match name.trim_end_matches('$') {
                "sha256" => hex_string(&sha2::Sha256::digest(&daten)),
                "sha1" => hex_string(&sha1::Sha1::digest(&daten)),
                _ => hex_string(&md5::Md5::digest(&daten)),
            }))
        }
        "sha256_file$" | "sha1_file$" | "md5_file$" => {
            arity!(1);
            let anz = name.to_uppercase();
            let pfad = a_text(a, 0, &anz)?;
            let algo = name.trim_end_matches('$').trim_end_matches("_file");
            Ok(Value::str_rc(datei_hash(pfad, algo, &anz)?))
        }
        "hmac_sha256$" => {
            // HMAC_SHA256$(schluessel, daten) -- der Standard fuer signierte
            // Web-Aufrufe (Webhooks, S3, viele APIs).
            arity!(2);
            use hmac::Mac;
            let schluessel = need_daten(&a[0], "HMAC_SHA256$")?;
            let daten = need_daten(&a[1], "HMAC_SHA256$")?;
            // `new_from_slice` scheitert bei HMAC nie (jede Schluessellaenge
            // ist zulaessig, zu lange werden gehasht) -- der Fehlerzweig ist
            // trotzdem ausgeschrieben statt unwrap().
            // Seit hmac 0.13 liegt new_from_slice im Trait KeyInit, nicht in Mac.
            let mut m = <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(&schluessel)
                .map_err(|e| format!("HMAC_SHA256$: Schluessel nicht verwendbar: {}", e))?;
            m.update(&daten);
            Ok(Value::str_rc(hex_string(&m.finalize().into_bytes())))
        }
        "secure_equals" => {
            // Zwei Pruefsummen in KONSTANTER Zeit vergleichen.
            //
            // Ein gewoehnliches `=` bricht beim ersten ungleichen Zeichen ab.
            // Wer eine Signatur raten will, misst die Zeit und hat sie nach
            // wenigen hundert Versuchen Zeichen fuer Zeichen -- genau der
            // Fall, fuer den HMAC_SHA256$ da ist. Darum dieser Vergleich.
            arity!(2);
            let x = need_daten(&a[0], "SECURE_EQUALS")?;
            let y = need_daten(&a[1], "SECURE_EQUALS")?;
            // Ungleiche Laenge ist ohnehin nicht geheim (sie steht dem
            // Angreifer frei zur Verfuegung); alles andere wird vollstaendig
            // durchlaufen.
            if x.len() != y.len() { return Ok(Value::Bool(false)); }
            let mut diff = 0u8;
            for i in 0..x.len() { diff |= x[i] ^ y[i]; }
            Ok(Value::Bool(diff == 0))
        }
        // ===== Verschluesseln (krypto.rs) =====
        // Das zweite Argument entscheidet: STRING ist ein Passwort (langsam mit
        // Absicht), BUFFER ein fertiger Schluessel von 32 Bytes.
        "crypto_key" => {
            arity!(2);
            let passwort = Zeroizing::new(a_text(a, 0, "CRYPTO_KEY")?.as_bytes().to_vec());
            if passwort.is_empty() { return err("CRYPTO_KEY: das Passwort darf nicht leer sein".to_string()); }
            let salz = need_daten(&a[1], "CRYPTO_KEY")?;
            if salz.len() < crate::krypto::SALZ_MINDESTENS {
                return err(format!("CRYPTO_KEY: das Salz braucht mindestens {} Bytes, erhalten {}", crate::krypto::SALZ_MINDESTENS, salz.len()));
            }
            let s = crate::krypto::aus_passwort(&passwort, &salz).map_err(|e| format!("CRYPTO_KEY: {}", e))?;
            Ok(neuer_buffer(s.to_vec()))
        }
        "crypto_encrypt" | "crypto_encrypt_text$" => {
            arity!(2);
            let gross = name.to_uppercase();
            let als_text = name.ends_with('$');
            let inhalt = Zeroizing::new(if als_text { a_text(a, 0, &gross)?.as_bytes().to_vec() } else { need_daten(&a[0], &gross)? });
            let geheimnis = krypto_geheimnis(a, &gross)?;
            if inhalt.len() as i64 > MAX_BUFFER - crate::krypto::ZUSATZ as i64 {
                return err(format!("{}: {} Bytes sind zu viel (hoechstens {})", gross, inhalt.len(), MAX_BUFFER - crate::krypto::ZUSATZ as i64));
            }
            let c = crate::krypto::verschluesseln(&inhalt, &geheimnis).map_err(|e| format!("{}: {}", gross, e))?;
            Ok(if als_text { Value::str_rc(b64_encode(&c)) } else { neuer_buffer(c) })
        }
        "crypto_decrypt" => {
            arity!(2);
            let daten = buf_h(&a[0], "CRYPTO_DECRYPT")?.borrow().clone();
            let geheimnis = krypto_geheimnis(a, "CRYPTO_DECRYPT")?;
            crate::krypto::entschluesseln(&daten, &geheimnis)
                .map(neuer_buffer)
                .map_err(|e| format!("CRYPTO_DECRYPT: {}", e))
        }
        "crypto_decrypt_text$" => {
            arity!(2);
            // Was kein Base64 ist, kann auch nichts Verschluesseltes sein --
            // die leere Bytefolge meldet genau das.
            let daten = b64_decode(a_text(a, 0, "CRYPTO_DECRYPT_TEXT$")?).unwrap_or_default();
            let geheimnis = krypto_geheimnis(a, "CRYPTO_DECRYPT_TEXT$")?;
            let klar = crate::krypto::entschluesseln(&daten, &geheimnis).map_err(|e| format!("CRYPTO_DECRYPT_TEXT$: {}", e))?;
            match String::from_utf8(klar) {
                Ok(s) => Ok(Value::str_rc(s)),
                Err(_) => err("CRYPTO_DECRYPT_TEXT$: der Inhalt ist kein Text (CRYPTO_DECRYPT liefert ihn als BUFFER)".to_string()),
            }
        }
        "uuid4$" => {
            arity!(0);
            Ok(Value::str_rc(&uuid::Uuid::new_v4().to_string()))
        }
        "random_bytes" => {
            arity!(1);
            let n = a_int(a, 0, "RANDOM_BYTES")?;
            if n < 0 { return err(format!("RANDOM_BYTES: Anzahl {} ist negativ", n)); }
            if n > MAX_BUFFER {
                return err(format!("RANDOM_BYTES: Anzahl {} ueberschreitet die Obergrenze von {} Bytes", n, MAX_BUFFER));
            }
            let mut out = vec![0u8; n as usize];
            // Aus der Quelle des BETRIEBSSYSTEMS, ausdruecklich NICHT aus dem
            // RND-Generator dieser Datei: der ist gesaet und vorhersagbar
            // (RANDOMIZE(1) liefert zweimal dieselbe Folge). Fuer ein
            // Wuerfelspiel richtig, fuer ein Passwort ein Fehler.
            getrandom::fill(&mut out)
                .map_err(|e| format!("RANDOM_BYTES: Zufallsquelle des Systems nicht verfuegbar: {}", e))?;
            Ok(neuer_buffer(out))
        }

        // ===== BUFFER: Bytefolgen (WP B) =====
        // Referenz-Typ wie ARRAY: BUFFER_SET & Co. veraendern IN PLACE, alles
        // was "neu" heisst (SLICE/CONCAT) liefert einen eigenen Puffer.
        "buffer_new" => {
            arity!(1);
            let n = a_int(a, 0, "BUFFER_NEW")?;
            if n < 0 { return err(format!("BUFFER_NEW: Groesse {} ist negativ", n)); }
            if n > MAX_BUFFER {
                return err(format!("BUFFER_NEW: Groesse {} ueberschreitet die Obergrenze von {} Bytes", n, MAX_BUFFER));
            }
            Ok(neuer_buffer(vec![0u8; n as usize]))
        }
        "buffer_len" => { arity!(1); Ok(Value::Int(buf_h(&a[0], "BUFFER_LEN")?.borrow().len() as i64)) }
        "buffer_get" => {
            arity!(2);
            let b = buf_h(&a[0], "BUFFER_GET")?.borrow();
            let i = buf_bereich(b.len(), a_int(a, 1, "BUFFER_GET")?, 1, "BUFFER_GET")?;
            Ok(Value::Int(b[i] as i64))
        }
        "buffer_set" => {
            arity!(3);
            let wert = need_byte(&a[2], "BUFFER_SET")?;
            let b = buf_h(&a[0], "BUFFER_SET")?;
            let mut b = b.borrow_mut();
            let i = buf_bereich(b.len(), a_int(a, 1, "BUFFER_SET")?, 1, "BUFFER_SET")?;
            b[i] = wert;
            Ok(Value::Nil)
        }
        "buffer_fill" => {
            arity!(2);
            let wert = need_byte(&a[1], "BUFFER_FILL")?;
            buf_h(&a[0], "BUFFER_FILL")?.borrow_mut().fill(wert);
            Ok(Value::Nil)
        }
        "buffer_resize" => {
            arity!(2);
            let n = a_int(a, 1, "BUFFER_RESIZE")?;
            if n < 0 { return err(format!("BUFFER_RESIZE: Groesse {} ist negativ", n)); }
            if n > MAX_BUFFER {
                return err(format!("BUFFER_RESIZE: Groesse {} ueberschreitet die Obergrenze von {} Bytes", n, MAX_BUFFER));
            }
            // Waechst mit Nullen, schrumpft durch Abschneiden -- wie REDIM.
            buf_h(&a[0], "BUFFER_RESIZE")?.borrow_mut().resize(n as usize, 0);
            Ok(Value::Nil)
        }
        "buffer_slice" => {
            arity!(3);
            let b = buf_h(&a[0], "BUFFER_SLICE")?.borrow();
            let von = a_int(a, 1, "BUFFER_SLICE")?;
            let bis = a_int(a, 2, "BUFFER_SLICE")?;
            // Klemmt statt zu werfen -- genau wie das Array-Slicing `a[i:j]`
            // (siehe docs/sprache.md: "Index-Zugriff ist streng, Slicing klemmt").
            let von = von.clamp(0, b.len() as i64) as usize;
            let bis = bis.clamp(0, b.len() as i64) as usize;
            Ok(neuer_buffer(if von >= bis { Vec::new() } else { b[von..bis].to_vec() }))
        }
        "buffer_concat" => {
            arity!(2);
            let x = buf_h(&a[0], "BUFFER_CONCAT")?;
            let y = buf_h(&a[1], "BUFFER_CONCAT")?;
            // BUFFER_CONCAT(b, b) waere sonst ein doppeltes borrow() auf
            // dieselbe RefCell -> Panik statt Ergebnis.
            let mut out = x.borrow().clone();
            if Rc::ptr_eq(x, y) {
                let kopie = out.clone();
                out.extend_from_slice(&kopie);
            } else {
                out.extend_from_slice(&y.borrow());
            }
            Ok(neuer_buffer(out))
        }
        "buffer_indexof" => {
            // BUFFER_INDEXOF(heu, nadel [, ab]) -> Position oder -1.
            if a.len() < 2 || a.len() > 3 { return err(format!("BUFFER_INDEXOF: erwartet 2 bis 3 Argumente, erhalten {}", a.len())); }
            let heu = buf_h(&a[0], "BUFFER_INDEXOF")?;
            // Die Nadel mit Stelle: "erwartet BUFFER" ohne sie las sich, als
            // sei der Heuhaufen falsch (Bericht 3, E10).
            let nadel = match &a[1] { Value::Buffer(b) => b, v => return err(crate::argument::erwartet("BUFFER_INDEXOF", "BUFFER", Some(2), v)) };
            let ab = if a.len() == 3 { a_int(a, 2, "BUFFER_INDEXOF")?.max(0) as usize } else { 0 };
            let h = heu.borrow();
            let n_eigen;
            let n: &[u8] = if Rc::ptr_eq(heu, nadel) { n_eigen = h.clone(); &n_eigen } else { n_eigen = nadel.borrow().clone(); &n_eigen };
            if n.is_empty() || ab >= h.len() || n.len() > h.len() { return Ok(Value::Int(-1)); }
            let treffer = h[ab..].windows(n.len()).position(|w| w == n);
            Ok(Value::Int(treffer.map(|p| (p + ab) as i64).unwrap_or(-1)))
        }
        // --- BUFFER <-> Text/Hex/Base64 ---
        "buffer_from_string" => {
            arity!(1);
            Ok(neuer_buffer(a_text(a, 0, "BUFFER_FROM_STRING")?.as_bytes().to_vec()))
        }
        "buffer_to_string$" => {
            arity!(1);
            let b = buf_h(&a[0], "BUFFER_TO_STRING$")?.borrow();
            // STRENG, nicht ersetzend: bei Bytes, die kein UTF-8 sind, ist ein
            // Fehler die ehrliche Antwort. Ein stilles U+FFFD faelschte die
            // Daten und faellt erst viel spaeter auf (BUFFER_TO_HEX$ nehmen,
            // wenn es gar kein Text sein soll).
            match std::str::from_utf8(&b) {
                Ok(s) => Ok(Value::str_rc(s)),
                Err(e) => err(format!(
                    "BUFFER_TO_STRING$: Byte {} ist kein gueltiges UTF-8 -- der Puffer \
                     enthaelt keinen Text (fuer Binaerdaten BUFFER_TO_HEX$ nehmen)", e.valid_up_to())),
            }
        }
        "buffer_to_hex$" => {
            arity!(1);
            let b = buf_h(&a[0], "BUFFER_TO_HEX$")?.borrow();
            Ok(Value::str_rc(&crate::kodierung::hex_klein(&b)))
        }
        "buffer_from_hex" => {
            arity!(1);
            let s = a_text(a, 0, "BUFFER_FROM_HEX")?;
            // Leerzeichen duerfen drin stehen -- Hex-Dumps schreibt man
            // ueblicherweise gruppiert ("de ad be ef").
            let z: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
            if z.len() % 2 != 0 {
                return err(format!("BUFFER_FROM_HEX: ungerade Zahl von Hex-Ziffern ({})", z.len()));
            }
            let mut out = Vec::with_capacity(z.len() / 2);
            for paar in z.chunks(2) {
                let hi = paar[0].to_digit(16).ok_or_else(|| format!("BUFFER_FROM_HEX: '{}' ist keine Hex-Ziffer", paar[0]))?;
                let lo = paar[1].to_digit(16).ok_or_else(|| format!("BUFFER_FROM_HEX: '{}' ist keine Hex-Ziffer", paar[1]))?;
                out.push((hi * 16 + lo) as u8);
            }
            Ok(neuer_buffer(out))
        }
        "buffer_to_base64$" => {
            arity!(1);
            Ok(Value::str_rc(b64_encode(&buf_h(&a[0], "BUFFER_TO_BASE64$")?.borrow())))
        }
        "buffer_from_base64" => {
            // Anders als BASE64_DECODE (das UTF-8 verlangt) kommen hier rohe
            // Bytes heraus -- genau dafuer gibt es den Typ.
            arity!(1);
            Ok(neuer_buffer(b64_decode(a_text(a, 0, "BUFFER_FROM_BASE64")?)?))
        }
        // --- Packen: DEFLATE auf rohen Bytes ---
        // Anders als COMPRESS$/DECOMPRESS$ (Text rein, Base64 raus) arbeiten
        // diese beiden auf Bytes und sprechen per Vorgabe das ZLIB-Format --
        // so steckt Deflate in PDF-Seiten (FlateDecode), PNG und vielen
        // Netzprotokollen; "roh" ist der nackte Strom ohne Kopf und Pruefsumme.
        "buffer_deflate" | "buffer_inflate" => {
            let gross = name.to_uppercase();
            if a.is_empty() || a.len() > 2 {
                return err(format!("{}: erwartet 1 bis 2 Argumente, erhalten {}", gross, a.len()));
            }
            let zlib = if a.len() == 2 {
                match a_text(a, 1, &gross)?.to_lowercase().as_str() {
                    "zlib" => true,
                    "roh" | "raw" => false,
                    anders => return err(format!("{}: unbekanntes Format \"{}\" (erlaubt: \"zlib\", \"roh\")", gross, anders)),
                }
            } else { true };
            let b = buf_h(&a[0], &gross)?.borrow().clone();
            if name == "buffer_deflate" {
                let aus = if zlib { miniz_oxide::deflate::compress_to_vec_zlib(&b, 6) }
                          else { miniz_oxide::deflate::compress_to_vec(&b, 6) };
                return Ok(neuer_buffer(aus));
            }
            // Obergrenze gegen eine "Zip-Bombe": wenige Kilobyte koennen sich
            // auf Gigabytes entpacken und den Speicher sprengen.
            const GRENZE: usize = 512 * 1024 * 1024;
            let r = if zlib { miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&b, GRENZE) }
                    else { miniz_oxide::inflate::decompress_to_vec_with_limit(&b, GRENZE) };
            match r {
                Ok(v) => Ok(neuer_buffer(v)),
                Err(e) if e.status == miniz_oxide::inflate::TINFLStatus::HasMoreOutput =>
                    err(format!("{}: entpackt groesser als 512 MB -- abgebrochen", gross)),
                Err(_) => err(format!("{}: keine gueltigen {}-Daten", gross, if zlib { "zlib" } else { "Deflate" })),
            }
        }
        // --- Zahlen packen/lesen ---
        "buffer_get_i16" | "buffer_get_u16" | "buffer_get_i32" | "buffer_get_u32"
        | "buffer_get_i64" | "buffer_get_f32" | "buffer_get_f64" => {
            if a.len() < 2 || a.len() > 3 {
                return err(format!("{}: erwartet 2 bis 3 Argumente, erhalten {}",
                                   name.to_uppercase(), a.len()));
            }
            let anz = name.to_uppercase();
            let breite = zahl_breite(name);
            let be = endian_be(a.get(2), &anz)?;
            let b = buf_h(&a[0], &anz)?.borrow();
            let p = buf_bereich(b.len(), a_int(a, 1, &anz)?, breite, &anz)?;
            let roh = &b[p..p + breite];
            // Bytes in der gewuenschten Reihenfolge einsammeln, dann EINMAL
            // umwandeln -- so steht die Endianness an genau einer Stelle.
            let mut le = [0u8; 8];
            for (i, byte) in roh.iter().enumerate() {
                le[if be { breite - 1 - i } else { i }] = *byte;
            }
            Ok(match name {
                "buffer_get_i16" => Value::Int(i16::from_le_bytes([le[0], le[1]]) as i64),
                "buffer_get_u16" => Value::Int(u16::from_le_bytes([le[0], le[1]]) as i64),
                "buffer_get_i32" => Value::Int(i32::from_le_bytes([le[0], le[1], le[2], le[3]]) as i64),
                "buffer_get_u32" => Value::Int(u32::from_le_bytes([le[0], le[1], le[2], le[3]]) as i64),
                "buffer_get_f32" => Value::Float(f32::from_le_bytes([le[0], le[1], le[2], le[3]]) as f64),
                "buffer_get_i64" => Value::Int(i64::from_le_bytes(le)),
                _ => Value::Float(f64::from_le_bytes(le)),
            })
        }
        "buffer_set_i16" | "buffer_set_u16" | "buffer_set_i32" | "buffer_set_u32"
        | "buffer_set_i64" | "buffer_set_f32" | "buffer_set_f64" => {
            if a.len() < 3 || a.len() > 4 {
                return err(format!("{}: erwartet 3 bis 4 Argumente, erhalten {}",
                                   name.to_uppercase(), a.len()));
            }
            let anz = name.to_uppercase();
            let breite = zahl_breite(name);
            let be = endian_be(a.get(3), &anz)?;
            // Wertebereich pruefen statt still abzuschneiden: eine Zahl, die
            // nicht hineinpasst, wuerde sonst als voellig andere wieder
            // herauskommen.
            let mut le = [0u8; 8];
            match name {
                "buffer_set_f32" => le[..4].copy_from_slice(&(a_num(a, 2, &anz)? as f32).to_le_bytes()),
                "buffer_set_f64" => le.copy_from_slice(&a_num(a, 2, &anz)?.to_le_bytes()),
                _ => {
                    let n = a_int(a, 2, &anz)?;
                    let (lo, hi): (i64, i64) = match name {
                        "buffer_set_i16" => (i16::MIN as i64, i16::MAX as i64),
                        "buffer_set_u16" => (0, u16::MAX as i64),
                        "buffer_set_i32" => (i32::MIN as i64, i32::MAX as i64),
                        "buffer_set_u32" => (0, u32::MAX as i64),
                        _ => (i64::MIN, i64::MAX),
                    };
                    if n < lo || n > hi {
                        return err(format!("{}: Wert {} liegt ausserhalb {}..{}", anz, n, lo, hi));
                    }
                    le.copy_from_slice(&n.to_le_bytes());
                }
            }
            let b = buf_h(&a[0], &anz)?;
            let mut b = b.borrow_mut();
            let p = buf_bereich(b.len(), a_int(a, 1, &anz)?, breite, &anz)?;
            for i in 0..breite {
                b[p + i] = le[if be { breite - 1 - i } else { i }];
            }
            Ok(Value::Nil)
        }
        // --- Binaerdateien ---
        // KEINE eigenen "rb"/"wb"-Modi: Rust uebersetzt in Textmodus nichts
        // (kein CRLF-Gefummel wie in C), Dateien sind hier immer byte-genau.
        // Getrennte Modi wuerden also einen Unterschied vorgaukeln, den es
        // nicht gibt -- READ_BYTES/WRITE_BYTES/SEEK arbeiten auf denselben
        // Handles wie READLINE/WRITELINE.
        "readall_bytes" => {
            arity!(1);
            Ok(neuer_buffer(datei_lesen(a_text(a, 0, "READALL_BYTES")?, "READALL_BYTES")?))
        }
        "writeall_bytes" => {
            arity!(2);
            let p = a_text(a, 0, "WRITEALL_BYTES")?.to_string();
            let b = buf_h(&a[1], "WRITEALL_BYTES")?.borrow();
            std::fs::write(&p, &b[..]).map_err(|e| format!("WRITEALL_BYTES: {} ({})", e, p))?;
            Ok(Value::Nil)
        }
        "read_bytes" => {
            arity!(2);
            let n = a_int(a, 1, "READ_BYTES")?;
            if n < 0 { return err(format!("READ_BYTES: Anzahl {} ist negativ", n)); }
            if n > MAX_BUFFER {
                return err(format!("READ_BYTES: Anzahl {} ueberschreitet die Obergrenze von {} Bytes", n, MAX_BUFFER));
            }
            let f = file_h(&a[0], "READ_BYTES")?;
            let mut f = f.borrow_mut();
            match f.leser() {
                Some(r) => {
                    // Am Dateiende kommen WENIGER als n Bytes zurueck (bis hin
                    // zu keinem) -- das ist kein Fehler, sondern die uebliche
                    // Abbruchbedingung: `WHILE BUFFER_LEN(stueck) > 0`.
                    let mut out = vec![0u8; n as usize];
                    let mut gelesen = 0usize;
                    while gelesen < out.len() {
                        match r.read(&mut out[gelesen..]) {
                            Ok(0) => break,
                            Ok(k) => gelesen += k,
                            Err(e) => return err(format!("READ_BYTES: {}", e)),
                        }
                    }
                    out.truncate(gelesen);
                    Ok(neuer_buffer(out))
                }
                _ => err("READ_BYTES: Datei wurde nicht im Lese-Modus geoeffnet"),
            }
        }
        "write_bytes" => {
            arity!(2);
            let daten = buf_h(&a[1], "WRITE_BYTES")?.borrow().clone();
            let f = file_h(&a[0], "WRITE_BYTES")?;
            let mut f = f.borrow_mut();
            match &mut f.h {
                FileH::Write(w) => {
                    w.write_all(&daten).map_err(|e| format!("WRITE_BYTES: {}", e))?;
                    Ok(Value::Nil)
                }
                _ => err("WRITE_BYTES: Datei wurde nicht im Schreib-Modus geoeffnet"),
            }
        }
        "seek" => {
            arity!(2);
            let pos = a_int(a, 1, "SEEK")?;
            if pos < 0 { return err(format!("SEEK: Position {} ist negativ", pos)); }
            let f = file_h(&a[0], "SEEK")?;
            let mut f = f.borrow_mut();
            let r = match &mut f.h {
                // BufReader::seek verwirft den Lesepuffer selbst -- ein
                // anschliessendes READLINE liest also wirklich ab `pos`.
                FileH::Read(r) => r.seek(std::io::SeekFrom::Start(pos as u64)),
                FileH::Write(w) => w.seek(std::io::SeekFrom::Start(pos as u64)),
                FileH::Strom(_) => return err("SEEK: die Standardeingabe laesst sich nicht zurueckspulen -- was gelesen ist, ist gelesen"),
                FileH::Closed => return err("SEEK: Datei ist geschlossen"),
            };
            r.map_err(|e| format!("SEEK: {}", e))?;
            Ok(Value::Nil)
        }
        "tell" => {
            arity!(1);
            let f = file_h(&a[0], "TELL")?;
            let mut f = f.borrow_mut();
            let p = match &mut f.h {
                FileH::Read(r) => r.stream_position(),
                FileH::Write(w) => w.stream_position(),
                FileH::Strom(_) => return err("TELL: die Standardeingabe kennt keine Position"),
                FileH::Closed => return err("TELL: Datei ist geschlossen"),
            };
            Ok(Value::Int(p.map_err(|e| format!("TELL: {}", e))? as i64))
        }

        // ===== Betriebssystem: Argumente, Umgebung, Arbeitsverzeichnis (WP A) =====
        // EXIT/EPRINT/SHELL brauchen VM-Zustand (Ausgabe-Puffer, Abbruch) und
        // stehen darum in vm.rs `try_os` -- hier nur die zustandsfreien.
        "argc" => { arity!(0); Ok(Value::Int(programm_args().len() as i64)) }
        "arg$" => {
            arity!(1);
            let i = a_int(a, 0, "ARG$")?;
            let args = programm_args();
            // Bewusst KEIN Fehler bei Ueberlauf: Argumente sind Benutzereingabe,
            // und `IF ARG$(0) = "" THEN` ist die natuerliche Abfrage. Ein
            // Laufzeitfehler zwaenge jeden Aufruf in ein ARGC()-Geruest.
            if i < 0 || i as usize >= args.len() { return Ok(Value::str_rc("")); }
            Ok(Value::str_rc(&args[i as usize]))
        }
        // STARTDIR$ / ARGPATH$ (2026-10-11, Konsolen-Runde): `dhrt run` und
        // die exportierte Exe wechseln in den Ordner des Programms (damit
        // Bilder und Klaenge gefunden werden) -- ein relativer Pfad, den der
        // Nutzer aus SEINEM Ordner angibt, zeigte dann ins Leere. Auch
        // examples/172_filter.dh als Exe fand `daten/obst.txt` nicht.
        "startdir$" => {
            arity!(0);
            Ok(Value::str_rc(startort().map_err(|e| format!("STARTDIR$: {}", e))?))
        }
        "argpath$" => {
            arity!(1);
            let i = a_int(a, 0, "ARGPATH$")?;
            let args = programm_args();
            if i < 0 || i as usize >= args.len() { return Ok(Value::str_rc("")); }
            Ok(Value::str_rc(arg_pfad(&args[i as usize], &startort().map_err(|e| format!("ARGPATH$: {}", e))?)))
        }
        // TERMINAL / TERMINAL_WIDTH (2026-10-11, Konsolen-Runde): Farben und
        // eine Fortschrittszeile gehoeren ins Terminal, nicht in eine Datei,
        // in die jemand mit `> ergebnis.txt` umleitet -- vorher liess sich
        // das nicht unterscheiden.
        "terminal" => { arity!(0); Ok(Value::Bool(ausgabe_ist_terminal())) }
        "terminal_width" => { arity!(0); Ok(Value::Int(terminal_breite())) }
        // Die Sprache des Systems (`"de"`, `"en"`, `"fr"`, leer = unbekannt)
        // und die, in der die Laufzeit gerade spricht (`"de"`/`"en"`:
        // DHRT_LANG, sonst das System). IDE und Studio nehmen die zweite als
        // Vorgabe; ein Programm kann mit der ersten seine Texte waehlen.
        "system_language$" => { arity!(0); Ok(Value::str_rc(crate::meldung::systemsprache())) }
        "runtime_language$" => { arity!(0); Ok(Value::str_rc(crate::meldung::sprache().to_string())) }
        "getenv$" => {
            if a.is_empty() || a.len() > 2 { return err(format!("GETENV$: erwartet 1 bis 2 Argumente, erhalten {}", a.len())); }
            let name_ = a_text(a, 0, "GETENV$")?;
            let vorgabe = if a.len() == 2 { a_text(a, 1, "GETENV$")? } else { "" };
            // `var_os` + lossy: eine Umgebungsvariable mit ungueltigem UTF-8
            // (unter Unix moeglich) soll nicht den ganzen Lauf abbrechen.
            Ok(Value::str_rc(std::env::var_os(name_)
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| vorgabe.to_string())))
        }
        "setenv" => {
            arity!(2);
            let name_ = a_text(a, 0, "SETENV")?;
            if name_.is_empty() || name_.contains('=') || name_.contains('\0') {
                return err(format!("SETENV: ungueltiger Name '{}' (leer, '=' oder Null-Byte)", name_));
            }
            let wert = a_text(a, 1, "SETENV")?;
            if wert.contains('\0') { return err("SETENV: Wert darf kein Null-Byte enthalten"); }
            // Wirkt nur auf diesen Prozess und seine Kinder (SHELL) -- die
            // Umgebung des Aufrufers bleibt unberuehrt. Das kann kein Programm
            // aendern, das ist Sache des Betriebssystems.
            std::env::set_var(name_, wert);
            Ok(Value::Nil)
        }
        "cwd$" => {
            arity!(0);
            let p = std::env::current_dir().map_err(|e| format!("CWD$: {}", e))?;
            Ok(Value::str_rc(p.to_string_lossy().into_owned()))
        }
        "chdir" => {
            arity!(1);
            let p = a_text(a, 0, "CHDIR")?;
            std::env::set_current_dir(p).map_err(|e| format!("CHDIR: {} ({})", e, p))?;
            Ok(Value::Nil)
        }
        "exepath$" => {
            arity!(0);
            // Die Datei, die gerade LAEUFT: unter `dhrt run x.dh` die Laufzeit,
            // in einem exportierten Spiel dessen eigene Exe. Ein Programm hatte
            // bisher keinen Weg dorthin -- `PROCESS_START("dhrt", ...)` kennt
            // die Laufzeit zwar unter diesem Namen, `SHELL`/`SHELL_OUT$` aber
            // nicht, und wer seine Beilagen NEBEN der Exe sucht (statt im
            // Startverzeichnis, DHRT_START_DIR) fand sie gar nicht.
            let p = std::env::current_exe().map_err(|e| format!("EXEPATH$: {}", e))?;
            Ok(Value::str_rc(p.to_string_lossy().into_owned()))
        }
        // Ereignisse eigener Module (Schnittstelle 2a, nachgeladen.rs): das
        // naechste holen, dann Art und Daten lesen.
        "module_event_next" => {
            arity!(1);
            let m = a_text(a, 0, "MODULE_EVENT_NEXT")?;
            if !crate::nachgeladen::ist_modul(m) {
                return err(format!("MODULE_EVENT_NEXT: kein geladenes Modul '{}' -- erst IMPORT \"{}\"", m, m));
            }
            let e = crate::nachgeladen::ereignis_naechstes(m);
            let da = e.is_some();
            EREIGNIS.with(|x| *x.borrow_mut() = e.unwrap_or_default());
            Ok(Value::Bool(da))
        }
        "module_event_kind$" | "module_event_kind" => {
            arity!(0);
            Ok(Value::str_rc(&EREIGNIS.with(|x| x.borrow().0.clone())))
        }
        "module_event_data$" | "module_event_data" => {
            arity!(0);
            Ok(Value::str_rc(&EREIGNIS.with(|x| x.borrow().1.clone())))
        }
        "module_event_count" => {
            arity!(1);
            let m = a_text(a, 0, "MODULE_EVENT_COUNT")?;
            Ok(Value::Int(crate::nachgeladen::ereignis_anzahl(m) as i64))
        }
        "module_available" => {
            arity!(1);
            // Ist das Modul in DIESEM Bau benutzbar? Die Hardware-Module
            // (serial, usb, bt, wifi, firmata, midi) fehlen in Bauten ohne
            // --hardware -- ein Programm, das sie wahlweise benutzt
            // (`IMPORT "serial" OPTIONAL`), fragt hier, statt jeden Aufruf in
            // TRY zu legen.
            let m = a_text(a, 0, "MODULE_AVAILABLE")?;
            Ok(Value::Bool(crate::preprocess::modul_verfuegbar(m)))
        }

        // ===== Modul: tween (zeitbasiert -> nicht deterministisch) =====
        "tween_new" | "tween_new_loop" | "tween_new_pingpong" => {
            if a.len() < 3 || a.len() > 4 { return err(format!("{}: erwartet 3 bis 4 Argumente, erhalten {}", name.to_uppercase(), a.len())); }
            let fn_ = match name { "tween_new_loop" => "TWEEN_NEW_LOOP", "tween_new_pingpong" => "TWEEN_NEW_PINGPONG", _ => "TWEEN_NEW" };
            let start = a_num(a, 0, fn_)?;
            let end = a_num(a, 1, fn_)?;
            let duration = crate::argument::a_ms(a, 2, fn_)?;
            let mode = match name { "tween_new_loop" => "loop", "tween_new_pingpong" => "pingpong", _ => "once" };
            if (mode == "loop" || mode == "pingpong") && duration == 0 { return err(format!("{}: duration_ms muss > 0 sein", fn_)); }
            // Die Kurve: ein Name ("out_quad") oder eine eigene Funktion, die
            // den Fortschritt 0..1 bekommt und den Anteil des Wegs liefert.
            let (easing, kurve) = match a.get(3) {
                None => ("linear".to_string(), None),
                Some(v) if crate::value::Rueckruf::aus_wert(v).is_some() => ("funktion".to_string(), Some(v.clone())),
                // Dieselbe Tafel wie die Ton-Fades (argument::KURVEN): "in"
                // ist in_quad. Mit Vorschlag: "out_bonce" ist fast immer
                // "out_bounce" (Bericht 3, E3).
                Some(Value::Str(s)) => match crate::argument::kurve(&fn_, s) {
                    Ok(k) => (k.to_string(), None),
                    Err(e) => {
                        let w = s.trim().to_lowercase();
                        return err(format!("{}{}", e, crate::aehnlich::hinweis_klein(&w, EASINGS.split(", "))));
                    }
                },
                Some(v) => return err(format!("{}: die Kurve ist ein Name wie \"out_quad\" oder eine Funktion, nicht {}",
                                              name.to_uppercase(), v.type_name())),
            };
            debug_assert!(kurve.is_some() || is_easing(&easing));
            Ok(Value::Tween(Rc::new(RefCell::new(TweenObj { start, end, duration, easing, start_ms: now_ms(), paused_at: None, mode: mode.to_string(), kurve }))))
        }
        "tween_value" => {
            arity!(1);
            let t = tween_h(&a[0], "TWEEN_VALUE")?.borrow();
            if t.kurve.is_some() { return err("TWEEN_VALUE: eine eigene Kurve rechnet nur die VM"); }
            let p = ease(&t.easing, progress(&t));
            Ok(Value::Float(t.start + (t.end - t.start) * p))
        }
        "tween_progress" => { arity!(1); Ok(Value::Float(progress(&tween_h(&a[0], "TWEEN_PROGRESS")?.borrow()))) }
        "tween_done" => { arity!(1); let t = tween_h(&a[0], "TWEEN_DONE")?.borrow(); Ok(Value::Bool(t.mode == "once" && progress(&t) >= 1.0)) }
        "tween_restart" => { arity!(1); let mut t = tween_h(&a[0], "TWEEN_RESTART")?.borrow_mut(); t.start_ms = now_ms(); t.paused_at = None; Ok(Value::Nil) }
        "tween_pause" => { arity!(1); let mut t = tween_h(&a[0], "TWEEN_PAUSE")?.borrow_mut(); if t.paused_at.is_none() { t.paused_at = Some(elapsed(&t)); } Ok(Value::Nil) }
        "tween_resume" => { arity!(1); let mut t = tween_h(&a[0], "TWEEN_RESUME")?.borrow_mut(); if let Some(p) = t.paused_at { t.start_ms = now_ms() - p; t.paused_at = None; } Ok(Value::Nil) }
        "tween_reverse" => { arity!(1); let mut t = tween_h(&a[0], "TWEEN_REVERSE")?.borrow_mut(); let s = t.start; t.start = t.end; t.end = s; t.start_ms = now_ms(); t.paused_at = None; Ok(Value::Nil) }
        "tween_easings" => { arity!(0); Ok(Value::str_rc(EASINGS)) }

        // ===== Modul: xml =====
        //
        // Nur LESEND: ein XML-Baum, den ein DH-Programm selbst baut, ist die
        // Ausnahme -- wer eine Datei schreiben muss, klebt sie mit
        // XML_ESCAPE$ zusammen. (Bei JSON war das Schreiben die eigentliche
        // Luecke, hier ist es das Lesen.)
        "xml_parse" => {
            arity!(1);
            let text = a_text(a, 0, "XML_PARSE")?;
            match crate::xml::lesen(text) {
                Ok(k) => Ok(Value::Xml(k)),
                Err(e) => err(format!("XML_PARSE: Zeile {}: {}", e.zeile, e.was)),
            }
        }
        "xml_load" => {
            arity!(1, 2);
            let pfad = a_text(a, 0, "XML_LOAD")?;
            let kod = if a.len() > 1 { Some(a_text(a, 1, "XML_LOAD")?) } else { None };
            let text = text_lesen(pfad, kod, "XML_LOAD")?;
            match crate::xml::lesen(&text) {
                Ok(k) => Ok(Value::Xml(k)),
                Err(e) => err(format!("XML_LOAD: {}: Zeile {}: {}", pfad, e.zeile, e.was)),
            }
        }
        "xml_escape$" => {
            arity!(1);
            Ok(Value::str_rc(crate::xml::entity_zu(a_text(a, 0, "XML_ESCAPE$")?)))
        }
        "xml_name$" => { arity!(1); Ok(Value::str_rc(&xml_h(&a[0], "XML_NAME$")?.name)) }
        "xml_text$" => {
            arity!(1, 2);
            let k = xml_h(&a[0], "XML_TEXT$")?;
            let ziel = match a.get(1) {
                None => k.clone(),
                Some(v) => xml_folge(k, need_str(v, "XML_TEXT$")?, "XML_TEXT$")?,
            };
            // Der TIEFE Text: `<p>Hallo <b>du</b></p>` soll "Hallo du"
            // liefern, nicht "Hallo ". Wer nur den eigenen will, hat mit
            // XML_CHILD den genauen Knoten.
            Ok(Value::str_rc(ziel.text_tief().trim()))
        }
        "xml_attr$" => {
            arity!(2, 3);
            let k = xml_h(&a[0], "XML_ATTR$")?;
            let name = a_text(a, 1, "XML_ATTR$")?;
            let vorgabe = match a.get(2) { Some(v) => need_str(v, "XML_ATTR$")?, None => "" };
            // Fehlendes Attribut -> Vorgabe, kein Fehler: eine fremde Datei
            // laesst weg, was sie nicht braucht, und das ist der Normalfall.
            Ok(Value::str_rc(k.attr(name).unwrap_or(vorgabe)))
        }
        "xml_has" => {
            arity!(2);
            let k = xml_h(&a[0], "XML_HAS")?;
            Ok(Value::Bool(crate::xml::folge(k, a_text(a, 1, "XML_HAS")?).is_some()))
        }
        "xml_find" => {
            arity!(2);
            let k = xml_h(&a[0], "XML_FIND")?;
            let p = a_text(a, 1, "XML_FIND")?;
            Ok(Value::Xml(xml_folge(k, p, "XML_FIND")?))
        }
        "xml_count" => {
            arity!(2);
            let k = xml_h(&a[0], "XML_COUNT")?;
            Ok(Value::Int(crate::xml::alle(k, a_text(a, 1, "XML_COUNT")?).len() as i64))
        }
        "xml_at" => {
            arity!(3);
            let k = xml_h(&a[0], "XML_AT")?;
            let p = a_text(a, 1, "XML_AT")?;
            let i = a_int(a, 2, "XML_AT")?;
            let treffer = crate::xml::alle(k, p);
            if i < 0 || i as usize >= treffer.len() {
                return err(format!("XML_AT: '{}' gibt es {}-mal, gefragt war Nummer {}",
                                   p, treffer.len(), i));
            }
            Ok(Value::Xml(treffer[i as usize].clone()))
        }
        "xml_child_count" => { arity!(1); Ok(Value::Int(xml_h(&a[0], "XML_CHILD_COUNT")?.anzahl_kinder() as i64)) }
        "xml_child" => {
            arity!(2);
            let k = xml_h(&a[0], "XML_CHILD")?;
            let i = a_int(a, 1, "XML_CHILD")?;
            let kinder: Vec<_> = k.kinder().cloned().collect();
            if i < 0 || i as usize >= kinder.len() {
                return err(crate::argument::index_ausserhalb("XML_CHILD", "Index", i, kinder.len()));
            }
            Ok(Value::Xml(kinder[i as usize].clone()))
        }
        "xml_attr_names" => {
            arity!(1);
            let k = xml_h(&a[0], "XML_ATTR_NAMES")?;
            Ok(new_str_array(k.attribute.iter().map(|(n, _)| n.clone()).collect()))
        }

        // ===== Modul: ini =====
        //
        // Eine INI-Datei IST hier eine `MAP OF STRING` mit Punkt-Schluesseln
        // (`[fenster] breite=1280` -> `"fenster.breite"`). Damit braucht das
        // Modul kein eigenes Handle und keine zwei Dutzend Getter: MAPGETOR,
        // MAPPUT, MAPKEYS und VAL koennen das alles schon.
        "ini_parse" => {
            arity!(1);
            let text = a_text(a, 0, "INI_PARSE")?;
            Ok(ini_map(crate::ini::lesen(text)))
        }
        "ini_load" => {
            arity!(1, 2);
            let pfad = a_text(a, 0, "INI_LOAD")?;
            let kod = if a.len() > 1 { Some(a_text(a, 1, "INI_LOAD")?) } else { None };
            let text = text_lesen(pfad, kod, "INI_LOAD")?;
            Ok(ini_map(crate::ini::lesen(&text)))
        }
        "ini_text$" => {
            arity!(1);
            Ok(Value::str_rc(crate::ini::schreiben(&ini_paare(&a[0], "INI_TEXT$")?)))
        }
        "ini_save" => {
            arity!(2, 3);
            // Wie CSV_SAVE: beide Reihenfolgen (Regel 13).
            let (pi, di) = if matches!(a[0], Value::Str(_)) { (0, 1) } else { (1, 0) };
            let pfad = a_text(a, pi, "INI_SAVE")?;
            let kod = if a.len() > 2 { Some(a_text(a, 2, "INI_SAVE")?) } else { None };
            let text = crate::ini::schreiben(&ini_paare(&a[di], "INI_SAVE")?);
            text_schreiben(pfad, &text, kod, "INI_SAVE", false)?;
            Ok(Value::Nil)
        }

        // ===== Modul: json =====
        "json_parse" => {
            arity!(1);
            let s = a_text(a, 0, "JSON_PARSE")?;
            let v: serde_json::Value = serde_json::from_str(s).map_err(|e| format!("JSON_PARSE: {}", json_fehler_text(&e)))?;
            Ok(json_wert(v))
        }
        "json_load" => {
            // Lesen wie READALL$/INI_LOAD/XML_LOAD/CSV_LOAD (text_lesen): eine
            // BOM faellt weg, die Kodierung ist waehlbar, die Meldung nennt
            // den Pfad. Bis 2026.53 las JSON_LOAD selbst und scheiterte an
            // einer Datei mit BOM ("expected value at line 1 column 1").
            arity!(1, 2);
            let path = a_text(a, 0, "JSON_LOAD")?;
            let kod = match a.get(1) { Some(v) => Some(need_str(v, "JSON_LOAD")?), None => None };
            let text = text_lesen(path, kod, "JSON_LOAD")?;
            let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("JSON_LOAD: '{}': {}", path, json_fehler_text(&e)))?;
            Ok(json_wert(v))
        }
        "json_stringify" => { arity!(1); Ok(Value::str_rc(serde_json::to_string(&*json_h(&a[0], "JSON_STRINGIFY")?.borrow()).unwrap_or_default())) }
        "json_pretty" => { arity!(1); Ok(Value::str_rc(serde_json::to_string_pretty(&*json_h(&a[0], "JSON_PRETTY")?.borrow()).unwrap_or_default())) }
        "json_get_string" => {
            arity!(2); let h = json_h(&a[0], "JSON_GET_STRING")?.borrow(); let v = json_resolve(&h, a_text(a, 1, "JSON_GET_STRING")?, "JSON_GET_STRING")?;
            v.as_str().map(Value::str_rc).ok_or_else(|| format!("JSON_GET_STRING: Pfad '{}' ist kein String", a_text(a, 1, "JSON_GET_STRING").unwrap_or("")))
        }
        "json_get_int" => {
            arity!(2); let h = json_h(&a[0], "JSON_GET_INT")?.borrow(); let v = json_resolve(&h, a_text(a, 1, "JSON_GET_INT")?, "JSON_GET_INT")?;
            if let Some(i) = v.as_i64() { Ok(Value::Int(i)) }
            else if let Some(f) = v.as_f64() { if f.fract() == 0.0 { Ok(Value::Int(f as i64)) } else { err("JSON_GET_INT: kein Integer") } }
            else { err("JSON_GET_INT: kein Integer") }
        }
        "json_get_float" => {
            arity!(2); let h = json_h(&a[0], "JSON_GET_FLOAT")?.borrow(); let v = json_resolve(&h, a_text(a, 1, "JSON_GET_FLOAT")?, "JSON_GET_FLOAT")?;
            v.as_f64().map(Value::Float).ok_or_else(|| "JSON_GET_FLOAT: keine Zahl".to_string())
        }
        "json_get_bool" => {
            arity!(2); let h = json_h(&a[0], "JSON_GET_BOOL")?.borrow(); let v = json_resolve(&h, a_text(a, 1, "JSON_GET_BOOL")?, "JSON_GET_BOOL")?;
            v.as_bool().map(Value::Bool).ok_or_else(|| "JSON_GET_BOOL: kein Boolean".to_string())
        }
        // Lesen mit Vorgabe wie SAVE_GET_INT_OR (Regel 13): fehlt der Pfad
        // oder passt der Typ nicht, kommt die Vorgabe. Ein Handle, das kein
        // JSON ist, bleibt ein Fehler.
        "json_get_int_or" | "json_get_float_or" | "json_get_string_or" | "json_get_bool_or" => {
            arity!(3);
            let f = name.to_uppercase();
            let vorgabe = vorgabe_typ(name, a, 2, &f)?;
            let da = { let h = json_h(&a[0], &f)?.borrow(); json_try_resolve(&h, a_text(a, 1, &f)?).is_some() };
            if !da { return Ok(vorgabe); }
            match call_builtin(name.trim_end_matches("_or"), &a[..2]) {
                Some(Ok(v)) => Ok(v),
                _ => Ok(vorgabe),
            }
        }
        "json_has" => {
            arity!(2); let h = json_h(&a[0], "JSON_HAS")?.borrow();
            Ok(Value::Bool(json_try_resolve(&h, a_text(a, 1, "JSON_HAS")?).is_some()))
        }
        "json_len" => {
            arity!(2); let h = json_h(&a[0], "JSON_LEN")?.borrow(); let v = json_resolve(&h, a_text(a, 1, "JSON_LEN")?, "JSON_LEN")?;
            match v {
                serde_json::Value::Array(a) => Ok(Value::Int(a.len() as i64)),
                serde_json::Value::Object(o) => Ok(Value::Int(o.len() as i64)),
                serde_json::Value::String(s) => Ok(Value::Int(s.chars().count() as i64)),
                _ => err("JSON_LEN: weder Array, Objekt noch String"),
            }
        }
        "json_type" => {
            arity!(2); let h = json_h(&a[0], "JSON_TYPE")?.borrow();
            let t = match json_try_resolve(&h, a_text(a, 1, "JSON_TYPE")?) {
                None => "missing",
                Some(serde_json::Value::Null) => "null",
                Some(serde_json::Value::Bool(_)) => "boolean",
                Some(serde_json::Value::Number(_)) => "number",
                Some(serde_json::Value::String(_)) => "string",
                Some(serde_json::Value::Array(_)) => "array",
                Some(serde_json::Value::Object(_)) => "object",
            };
            Ok(Value::str_rc(t))
        }

        // --- json schreiben ---
        //
        // Bis 2026-08 liess sich JSON nur LESEN. Wer eines bauen wollte, klebte
        // Zeichenketten zusammen -- und brach am ersten Anfuehrungszeichen in
        // einem Namen. Seit HTTP_REQUEST mit PUT/PATCH kann Drachenhauch jede
        // angemeldete Schnittstelle anrufen; ihren Rumpf konnte es nicht bauen.
        "json_new_object" => { arity!(0); Ok(json_wert(serde_json::json!({}))) }
        "json_new_array" => { arity!(0); Ok(json_wert(serde_json::json!([]))) }
        "json_set_string" => { arity!(3); let p = a_text(a, 1, "JSON_SET_STRING")?.to_string();
            let w = a_text(a, 2, "JSON_SET_STRING")?.to_string();
            json_setze(&a[0], &p, serde_json::Value::String(w), "JSON_SET_STRING") }
        "json_set_int" => { arity!(3); let p = a_text(a, 1, "JSON_SET_INT")?.to_string();
            let w = a_int(a, 2, "JSON_SET_INT")?;
            json_setze(&a[0], &p, serde_json::Value::from(w), "JSON_SET_INT") }
        "json_set_float" => { arity!(3); let p = a_text(a, 1, "JSON_SET_FLOAT")?.to_string();
            let w = a_num(a, 2, "JSON_SET_FLOAT")?;
            json_setze(&a[0], &p, serde_json::json!(w), "JSON_SET_FLOAT") }
        "json_set_bool" => { arity!(3); let p = a_text(a, 1, "JSON_SET_BOOL")?.to_string();
            let w = a_boolean(a, 2, "JSON_SET_BOOL")?;
            json_setze(&a[0], &p, serde_json::Value::Bool(w), "JSON_SET_BOOL") }
        "json_set_null" => { arity!(2); let p = a_text(a, 1, "JSON_SET_NULL")?.to_string();
            json_setze(&a[0], &p, serde_json::Value::Null, "JSON_SET_NULL") }
        // Das Gegenstueck zu JSON_SET_JSON: einen Teilbaum als eigenes
        // Dokument herausholen -- ebenfalls eine KOPIE. Ohne das liess sich
        // ein Stueck, das ein Programm nicht versteht, nicht unveraendert
        // mitfuehren (gefunden am Tracker-Piloten: Sample-Instrumente aus der
        // Qt-Fassung gingen beim Sichern verloren).
        "json_get_json" => {
            arity!(2);
            let v = {
                let h = json_h(&a[0], "JSON_GET_JSON")?.borrow();
                json_resolve(&h, a_text(a, 1, "JSON_GET_JSON")?, "JSON_GET_JSON")?.clone()
            };
            Ok(json_wert(v))
        }
        "json_set_json" => {
            arity!(3); let p = a_text(a, 1, "JSON_SET_JSON")?.to_string();
            // Die Quelle ZUERST kopieren und den Borrow beenden: sonst
            // paniked  bei JSON_SET_JSON(h, "x", h). Eine
            // KOPIE ist es ohnehin -- ein JSON-Baum kann sich keinen Teilbaum
            // mit einem anderen teilen, spaetere Aenderungen an der Quelle
            // schlagen also NICHT durch (steht so in der Doku).
            let w = json_h(&a[2], "JSON_SET_JSON")?.borrow().clone();
            json_setze(&a[0], &p, w, "JSON_SET_JSON") }
        "json_append_string" => { arity!(3); let p = a_text(a, 1, "JSON_APPEND_STRING")?.to_string();
            let w = a_text(a, 2, "JSON_APPEND_STRING")?.to_string();
            json_haenge_an(&a[0], &p, serde_json::Value::String(w), "JSON_APPEND_STRING") }
        "json_append_int" => { arity!(3); let p = a_text(a, 1, "JSON_APPEND_INT")?.to_string();
            let w = a_int(a, 2, "JSON_APPEND_INT")?;
            json_haenge_an(&a[0], &p, serde_json::Value::from(w), "JSON_APPEND_INT") }
        "json_append_float" => { arity!(3); let p = a_text(a, 1, "JSON_APPEND_FLOAT")?.to_string();
            let w = a_num(a, 2, "JSON_APPEND_FLOAT")?;
            json_haenge_an(&a[0], &p, serde_json::json!(w), "JSON_APPEND_FLOAT") }
        "json_append_bool" => { arity!(3); let p = a_text(a, 1, "JSON_APPEND_BOOL")?.to_string();
            let w = a_boolean(a, 2, "JSON_APPEND_BOOL")?;
            json_haenge_an(&a[0], &p, serde_json::Value::Bool(w), "JSON_APPEND_BOOL") }
        // Ohne diese Form liess sich eine Liste mit LEEREN Plaetzen gar nicht
        // schreiben -- und genau so notiert ein Tracker eine Zeile ohne Note.
        "json_append_null" => { arity!(2); let p = a_text(a, 1, "JSON_APPEND_NULL")?.to_string();
            json_haenge_an(&a[0], &p, serde_json::Value::Null, "JSON_APPEND_NULL") }
        "json_append_json" => {
            arity!(3); let p = a_text(a, 1, "JSON_APPEND_JSON")?.to_string();
            let w = json_h(&a[2], "JSON_APPEND_JSON")?.borrow().clone();
            json_haenge_an(&a[0], &p, w, "JSON_APPEND_JSON") }
        "json_remove" => {
            arity!(2); let p = a_text(a, 1, "JSON_REMOVE")?.to_string();
            if p.is_empty() { return err("JSON_REMOVE: leerer Pfad -- das Dokument selbst laesst sich nicht entfernen"); }
            let mut root = json_h(&a[0], "JSON_REMOVE")?.borrow_mut();
            let (eltern, letztes, _) = json_eltern(&mut root, &p, "JSON_REMOVE")?;
            match eltern {
                // shift_remove, NICHT remove: mit dem Feature `preserve_order`
                // (Cargo.toml) behalten Objekt-Schluessel ihre Einfuege-
                // Reihenfolge, und `remove` ist dort IndexMaps swap_remove --
                // es zieht den LETZTEN Schluessel an die frei gewordene
                // Stelle. Fuer JSON ist die Reihenfolge zwar bedeutungslos,
                // aber wer einen Rumpf signiert oder zwei Ausgaben
                // vergleicht, sieht den Unterschied.
                serde_json::Value::Object(obj) => Ok(Value::Bool(obj.shift_remove(&letztes).is_some())),
                serde_json::Value::Array(arr) => {
                    let idx: usize = letztes.parse().map_err(|_| format!(
                        "JSON_REMOVE: Ziel ist ein Array, '{}' ist kein Index", letztes))?;
                    if idx < arr.len() { arr.remove(idx); Ok(Value::Bool(true)) }
                    else { Ok(Value::Bool(false)) }
                }
                _ => Ok(Value::Bool(false)),
            }
        }
        // JSON_KEY$(name$) -- ein Schluessel als Pfad-Segment: ein Punkt darin
        // trennt dann nicht mehr ("a.b" -> "a\.b"), ein Rueckstrich wird "\\".
        // Fuer Schluessel, die man nicht selbst gewaehlt hat (aus JSON_KEYS,
        // Nutzertext).
        "json_key$" => {
            arity!(1);
            Ok(Value::str_rc(json_schluessel_segment(a_text(a, 0, "JSON_KEY$")?)))
        }
        "json_keys" => {
            // Zugabe beim Schreib-Ausbau: JSON_LEN lieferte fuer ein Objekt
            // schon immer die Anzahl seiner Schluessel -- an die Schluessel
            // selbst kam man nicht heran, ein Objekt liess sich also nicht
            // durchlaufen.
            arity!(2); let h = json_h(&a[0], "JSON_KEYS")?.borrow();
            let v = json_resolve(&h, a_text(a, 1, "JSON_KEYS")?, "JSON_KEYS")?;
            match v {
                serde_json::Value::Object(obj) => {
                    let keys: Vec<Value> = obj.keys().map(|k| Value::str_rc(k)).collect();
                    let n = keys.len() as i64;
                    let mut arr = DhArray::new("string".to_string(), vec![n], || Value::str_rc(""));
                    for (i, k) in keys.into_iter().enumerate() { arr.cells.set(i, k); }
                    Ok(Value::Array(Rc::new(RefCell::new(arr))))
                }
                andere => Err(format!("JSON_KEYS: '{}' ist {}, kein Objekt",
                                      a_text(a, 1, "JSON_KEYS")?, json_art(andere))),
            }
        }

        // ===== Modul: save =====
        "save_new" => { arity!(0); Ok(Value::Save(Rc::new(RefCell::new(SaveHandle { version: 1, data: Vec::new() })))) }
        // SAVE_EXISTS und SAVE_LOAD_OR_NEW suchen wie SAVE_LOAD (resolve_asset_path):
        // ein mitgelieferter Stand `../daten/stand.json` im exportierten Spiel.
        // Bis 2026.53 prueften beide den Pfad wortlich -- SAVE_EXISTS sagte
        // FALSE, SAVE_LOAD lud trotzdem, und SAVE_LOAD_OR_NEW legte still einen
        // neuen Stand an.
        "save_exists" => { arity!(1); Ok(Value::Bool(std::path::Path::new(&resolve_asset_path(a_text(a, 0, "SAVE_EXISTS")?)).is_file())) }
        "save_load" => { arity!(1); save_load(a_text(a, 0, "SAVE_LOAD")?) }
        "save_load_or_new" => {
            arity!(1); let p = a_text(a, 0, "SAVE_LOAD_OR_NEW")?;
            if !std::path::Path::new(&resolve_asset_path(p)).exists() { Ok(Value::Save(Rc::new(RefCell::new(SaveHandle { version: 1, data: Vec::new() })))) }
            else { save_load(p) }
        }
        "save_write" => {
            arity!(2); let s = save_h(&a[0], "SAVE_WRITE")?.borrow(); let path = a_text(a, 1, "SAVE_WRITE")?;
            let mut data_obj = serde_json::Map::new();
            for (k, v) in &s.data { data_obj.insert(k.clone(), val_to_json(v)); }
            let mut root = serde_json::Map::new();
            root.insert("_version".to_string(), serde_json::Value::from(s.version));
            root.insert("data".to_string(), serde_json::Value::Object(data_obj));
            let text = serde_json::to_string_pretty(&serde_json::Value::Object(root)).unwrap_or_default();
            std::fs::write(path, text).map_err(|e| format!("SAVE_WRITE: {}", e))?;
            Ok(Value::Nil)
        }
        "save_delete_file" => {
            arity!(1); let p = a_text(a, 0, "SAVE_DELETE_FILE")?;
            match std::fs::remove_file(p) { Ok(_) => {}, Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}, Err(e) => return err(format!("SAVE_DELETE_FILE: {}", e)) }
            Ok(Value::Nil)
        }
        "save_version" => { arity!(1); Ok(Value::Int(save_h(&a[0], "SAVE_VERSION")?.borrow().version)) }
        "save_set_version" => { arity!(2); save_h(&a[0], "SAVE_SET_VERSION")?.borrow_mut().version = a_int(a, 1, "SAVE_SET_VERSION")?; Ok(Value::Nil) }
        "save_set_int" => { arity!(3); let k = a_text(a, 1, "SAVE_SET_INT")?.to_string(); let v = Value::Int(a_int(a, 2, "SAVE_SET_INT")?); save_h(&a[0], "SAVE_SET_INT")?.borrow_mut().set(k, v); Ok(Value::Nil) }
        "save_set_float" => { arity!(3); let k = a_text(a, 1, "SAVE_SET_FLOAT")?.to_string(); let v = Value::Float(a_num(a, 2, "SAVE_SET_FLOAT")?); save_h(&a[0], "SAVE_SET_FLOAT")?.borrow_mut().set(k, v); Ok(Value::Nil) }
        "save_set_string" => { arity!(3); let k = a_text(a, 1, "SAVE_SET_STRING")?.to_string(); let v = Value::str_rc(a_text(a, 2, "SAVE_SET_STRING")?); save_h(&a[0], "SAVE_SET_STRING")?.borrow_mut().set(k, v); Ok(Value::Nil) }
        "save_set_bool" => { arity!(3); let k = a_text(a, 1, "SAVE_SET_BOOL")?.to_string(); let v = Value::Bool(a_boolean(a, 2, "SAVE_SET_BOOL")?); save_h(&a[0], "SAVE_SET_BOOL")?.borrow_mut().set(k, v); Ok(Value::Nil) }
        "save_get_int" => { arity!(2); let s = save_h(&a[0], "SAVE_GET_INT")?.borrow(); let k = a_text(a, 1, "SAVE_GET_INT")?; match s.get(k) { Some(Value::Int(i)) => Ok(Value::Int(*i)), Some(Value::Float(f)) if f.fract() == 0.0 => Ok(Value::Int(*f as i64)), Some(v) => err(crate::argument::schluessel_typ("SAVE_GET_INT", k, v.type_name(), "INTEGER")), None => err(crate::argument::schluessel_fehlt("SAVE_GET_INT", k, "SAVE_HAS", "SAVE_GET_INT_OR")) } }
        "save_get_float" => { arity!(2); let s = save_h(&a[0], "SAVE_GET_FLOAT")?.borrow(); let k = a_text(a, 1, "SAVE_GET_FLOAT")?; match s.get(k) { Some(v) if is_num(v) => Ok(Value::Float(as_f64(v))), Some(v) => err(crate::argument::schluessel_typ("SAVE_GET_FLOAT", k, v.type_name(), "FLOAT")), None => err(crate::argument::schluessel_fehlt("SAVE_GET_FLOAT", k, "SAVE_HAS", "SAVE_GET_FLOAT_OR")) } }
        "save_get_string" => { arity!(2); let s = save_h(&a[0], "SAVE_GET_STRING")?.borrow(); let k = a_text(a, 1, "SAVE_GET_STRING")?; match s.get(k) { Some(Value::Str(st)) => Ok(Value::Str(st.clone())), Some(v) => err(crate::argument::schluessel_typ("SAVE_GET_STRING", k, v.type_name(), "STRING")), None => err(crate::argument::schluessel_fehlt("SAVE_GET_STRING", k, "SAVE_HAS", "SAVE_GET_STRING_OR")) } }
        "save_get_bool" => { arity!(2); let s = save_h(&a[0], "SAVE_GET_BOOL")?.borrow(); let k = a_text(a, 1, "SAVE_GET_BOOL")?; match s.get(k) { Some(Value::Bool(b)) => Ok(Value::Bool(*b)), Some(v) => err(crate::argument::schluessel_typ("SAVE_GET_BOOL", k, v.type_name(), "BOOLEAN")), None => err(crate::argument::schluessel_fehlt("SAVE_GET_BOOL", k, "SAVE_HAS", "SAVE_GET_BOOL_OR")) } }
        // Die Vorgabe hat den Typ des Getters -- bis 2026.53 pruefte das nur
        // FLOAT_OR; SAVE_GET_INT_OR(s, k, "kein int") lieferte den Text aus
        // einem INT-Getter. Dazu nannten die Meldungen "S" statt des Befehls.
        "save_get_int_or" => { arity!(3); const F: &str = "SAVE_GET_INT_OR"; let vorgabe = a_int(a, 2, F)?; let s = save_h(&a[0], F)?.borrow(); match s.get(a_text(a, 1, F)?) { Some(Value::Int(i)) => Ok(Value::Int(*i)), Some(Value::Float(f)) if f.fract() == 0.0 => Ok(Value::Int(*f as i64)), _ => Ok(Value::Int(vorgabe)) } }
        "save_get_float_or" => { arity!(3); const F: &str = "SAVE_GET_FLOAT_OR"; let vorgabe = a_num(a, 2, F)?; let s = save_h(&a[0], F)?.borrow(); match s.get(a_text(a, 1, F)?) { Some(v) if is_num(v) => Ok(Value::Float(as_f64(v))), _ => Ok(Value::Float(vorgabe)) } }
        "save_get_string_or" => { arity!(3); const F: &str = "SAVE_GET_STRING_OR"; let vorgabe = a_text(a, 2, F)?.to_string(); let s = save_h(&a[0], F)?.borrow(); match s.get(a_text(a, 1, F)?) { Some(Value::Str(st)) => Ok(Value::Str(st.clone())), _ => Ok(Value::str_rc(&vorgabe)) } }
        "save_get_bool_or" => { arity!(3); const F: &str = "SAVE_GET_BOOL_OR"; let vorgabe = a_boolean(a, 2, F)?; let s = save_h(&a[0], F)?.borrow(); match s.get(a_text(a, 1, F)?) { Some(Value::Bool(b)) => Ok(Value::Bool(*b)), _ => Ok(Value::Bool(vorgabe)) } }
        "save_has" => { arity!(2); Ok(Value::Bool(save_h(&a[0], "SAVE_HAS")?.borrow().get(a_text(a, 1, "SAVE_HAS")?).is_some())) }
        // TRUE, wenn es den Schluessel gab -- wie die _REMOVE-Befehle (bis
        // 2026.53 NIL, Bericht B5).
        "save_delete" => { arity!(2); let k = a_text(a, 1, "SAVE_DELETE")?.to_string(); Ok(Value::Bool(save_h(&a[0], "SAVE_DELETE")?.borrow_mut().remove(&k))) }
        "save_clear" => { arity!(1); save_h(&a[0], "SAVE_CLEAR")?.borrow_mut().data.clear(); Ok(Value::Nil) }
        // Die Schluessel als Feld, sortiert -- wie MAP_KEYS und JSON_KEYS.
        // SAVE_KEYS liefert sie als einen Text "a, b" (Bericht B5).
        "save_get_keys" => { arity!(1); let s = save_h(&a[0], "SAVE_GET_KEYS")?.borrow(); let mut keys: Vec<String> = s.data.iter().map(|(k, _)| k.clone()).collect(); keys.sort(); Ok(new_str_array(keys)) }
        "save_keys" => { arity!(1); let s = save_h(&a[0], "SAVE_KEYS")?.borrow(); let mut keys: Vec<String> = s.data.iter().map(|(k, _)| k.clone()).collect(); keys.sort(); Ok(Value::str_rc(&keys.join(", "))) }

        // ===== Modul: astar =====
        "astar_new" => {
            arity!(2); let (w, h) = (a_int(a, 0, "ASTAR_NEW")?, a_int(a, 1, "ASTAR_NEW")?);
            if w <= 0 || h <= 0 { return err(format!("ASTAR_NEW: Breite und Hoehe muessen > 0 sein (erhalten {}x{})", w, h)); }
            // Review-Fund: `w as i32`/`h as i32` truncated einen zu grossen
            // i64 (z.B. 4294967296) VOR der `>0`-Pruefung stillschweigend auf
            // einen kleinen/falschen Wert, und selbst ein plausibel
            // aussehendes `ASTAR_NEW(100000,100000)` liess `w*h` (i32-
            // Multiplikation in AStarGrid::new) ueberlaufen -- in beiden
            // Faellen entstand ein Grid, dessen tatsaechliche Groesse nicht
            // zu w/h passte, mit Panic-Risiko bei jedem spaeteren Zugriff.
            const MAX_ASTAR_CELLS: i64 = 50_000_000;
            if w > i32::MAX as i64 || h > i32::MAX as i64 {
                return err(format!("ASTAR_NEW: Breite/Hoehe zu gross ({}/{})", w, h));
            }
            match w.checked_mul(h) {
                Some(cells) if cells <= MAX_ASTAR_CELLS => {}
                _ => return err(format!(
                    "ASTAR_NEW: Grid zu gross ({}x{} Zellen, max. {})", w, h, MAX_ASTAR_CELLS)),
            }
            Ok(Value::AStar(Rc::new(RefCell::new(crate::astar::AStarGrid::new(w as i32, h as i32)))))
        }
        "astar_clear" => { arity!(1); astar_h(&a[0], "ASTAR_CLEAR")?.borrow_mut().clear(); Ok(Value::Nil) }
        "astar_width" => { arity!(1); Ok(Value::Int(astar_h(&a[0], "ASTAR_WIDTH")?.borrow().w as i64)) }
        "astar_height" => { arity!(1); Ok(Value::Int(astar_h(&a[0], "ASTAR_HEIGHT")?.borrow().h as i64)) }
        "astar_set_wall" => { arity!(3); let g = astar_h(&a[0], "ASTAR_SET_WALL")?; astar_xy(&g.borrow(), &a[1], &a[2], "ASTAR_SET_WALL")?; let (x, y) = (a_int(a, 1, "ASTAR_SET_WALL")? as i32, a_int(a, 2, "ASTAR_SET_WALL")? as i32); g.borrow_mut().set_wall(x, y); Ok(Value::Nil) }
        "astar_set_passable" => { arity!(3); let g = astar_h(&a[0], "ASTAR_SET_PASSABLE")?; astar_xy(&g.borrow(), &a[1], &a[2], "ASTAR_SET_PASSABLE")?; let (x, y) = (a_int(a, 1, "ASTAR_SET_PASSABLE")? as i32, a_int(a, 2, "ASTAR_SET_PASSABLE")? as i32); g.borrow_mut().set_passable(x, y); Ok(Value::Nil) }
        "astar_is_wall" => { arity!(3); let g = astar_h(&a[0], "ASTAR_IS_WALL")?; astar_xy(&g.borrow(), &a[1], &a[2], "ASTAR_IS_WALL")?; Ok(Value::Bool(g.borrow().is_wall(a_int(a, 1, "ASTAR_IS_WALL")? as i32, a_int(a, 2, "ASTAR_IS_WALL")? as i32))) }
        "astar_set_diagonal" => { arity!(2); let allow = a_schalter(a, 1, "ASTAR_SET_DIAGONAL")?; astar_h(&a[0], "ASTAR_SET_DIAGONAL")?.borrow_mut().set_diagonal(allow); Ok(Value::Nil) }
        "astar_set_heuristic" => {
            arity!(2); let key = a_text(a, 1, "ASTAR_SET_HEURISTIC")?.to_lowercase();
            if !matches!(key.as_str(), "manhattan" | "euclid" | "chebyshev") { return err(format!("ASTAR_SET_HEURISTIC: unbekannte Heuristik '{}' (erlaubt: chebyshev, euclid, manhattan)", key)); }
            astar_h(&a[0], "ASTAR_SET_HEURISTIC")?.borrow_mut().set_heuristic(&key); Ok(Value::Nil)
        }
        "astar_set_diagonal_cost" => { arity!(2); let c = a_num(a, 1, "ASTAR_SET_DIAGONAL_COST")?; if c <= 0.0 { return err(format!("ASTAR_SET_DIAGONAL_COST: cost muss > 0 sein (erhalten {})", c)); } astar_h(&a[0], "ASTAR_SET_DIAGONAL_COST")?.borrow_mut().set_diagonal_cost(c); Ok(Value::Nil) }
        "astar_find" => {
            arity!(5); let g = astar_h(&a[0], "ASTAR_FIND")?;
            { let gb = g.borrow(); astar_xy(&gb, &a[1], &a[2], "ASTAR_FIND")?; astar_xy(&gb, &a[3], &a[4], "ASTAR_FIND")?; }
            let (sx, sy, ex, ey) = (a_int(a, 1, "ASTAR_FIND")? as i32, a_int(a, 2, "ASTAR_FIND")? as i32, a_int(a, 3, "ASTAR_FIND")? as i32, a_int(a, 4, "ASTAR_FIND")? as i32);
            Ok(Value::Bool(g.borrow_mut().find(sx, sy, ex, ey)))
        }
        "astar_path_len" => { arity!(1); Ok(Value::Int(astar_h(&a[0], "ASTAR_PATH_LEN")?.borrow().path_len() as i64)) }
        "astar_path_x" | "astar_path_y" => {
            let f = name.to_uppercase();
            arity!(2); let g = astar_h(&a[0], &f)?.borrow(); let idx = a_int(a, 1, &f)?;
            if idx < 0 || idx as usize >= g.path_len() { return err(crate::argument::index_ausserhalb(&name.to_uppercase(), "Index", idx, g.path_len())); }
            Ok(Value::Int(if name == "astar_path_x" { g.path_x(idx as usize) } else { g.path_y(idx as usize) } as i64))
        }
        "astar_path_cost" => { arity!(1); Ok(Value::Float(astar_h(&a[0], "ASTAR_PATH_COST")?.borrow().path_cost())) }
        "astar_clear_path" => { arity!(1); astar_h(&a[0], "ASTAR_CLEAR_PATH")?.borrow_mut().clear_path(); Ok(Value::Nil) }

        // ===== Modul: chart (Diagramme) =====
        // Aufbau/Daten/Stil sind pure Handle-Operationen; nur CHART_DRAW braucht
        // das Fenster und sitzt darum in vm.rs::try_graphics.
        "chart_new" => {
            arity!(5);
            let art = a_text(a, 0, "CHART_NEW")?;
            let kind = crate::chart::Kind::parse(art).ok_or_else(|| format!(
                "CHART_NEW: unbekannte Art '{}' (gueltig: kuchen, balken, linie, tacho)", art))?;
            // Pixel wie ueberall: abgeschnitten (bis 2026.54 gerundet, Bericht 3, C6).
            let (x, y) = (crate::argument::a_koord(a, 1, "CHART_NEW")?, crate::argument::a_koord(a, 2, "CHART_NEW")?);
            let (w, h) = (crate::argument::a_koord(a, 3, "CHART_NEW")?, crate::argument::a_koord(a, 4, "CHART_NEW")?);
            if w <= 0 || h <= 0 { return err("CHART_NEW: Breite und Hoehe muessen > 0 sein"); }
            Ok(Value::Chart(Rc::new(RefCell::new(crate::chart::ChartObj::new(
                kind, x as i32, y as i32, w as i32, h as i32)))))
        }
        "chart_bounds" => {
            arity!(5);
            let c = chart_h(&a[0], "CHART_BOUNDS")?; let mut c = c.borrow_mut();
            c.x = crate::argument::a_koord(a, 1, "CHART_BOUNDS")? as i32;
            c.y = crate::argument::a_koord(a, 2, "CHART_BOUNDS")? as i32;
            c.w = (crate::argument::a_koord(a, 3, "CHART_BOUNDS")? as i32).max(1);
            c.h = (crate::argument::a_koord(a, 4, "CHART_BOUNDS")? as i32).max(1);
            Ok(Value::Nil)
        }
        // CHART_GET_BOUNDS(chart) -> [x, y, breite, hoehe]: die Abfrage zu
        // CHART_NEW/CHART_BOUNDS (Bericht 3, C6 -- ohne sie liess sich nicht
        // fragen, wohin ein Diagramm gelegt wurde).
        "chart_get_bounds" => {
            arity!(1);
            let c = chart_h(&a[0], "CHART_GET_BOUNDS")?; let c = c.borrow();
            Ok(new_int_array(vec![c.x as i64, c.y as i64, c.w as i64, c.h as i64]))
        }
        "chart_series" => {
            if a.len() < 2 || a.len() > 3 { return err(format!("CHART_SERIES: erwartet 2 bis 3 Argumente, erhalten {}", a.len())); }
            let farbe = match a.get(2) { Some(v) => need_int(v, "CHART_SERIES")?, None => -1 };
            let c = chart_h(&a[0], "CHART_SERIES")?;
            let name = a_text(a, 1, "CHART_SERIES")?.to_string();
            Ok(Value::Int(c.borrow_mut().add_series(&name, farbe)))
        }
        "chart_add" => {
            if a.len() < 3 || a.len() > 4 { return err(format!("CHART_ADD: erwartet 3 bis 4 Argumente, erhalten {}", a.len())); }
            let farbe = match a.get(3) { Some(v) => need_int(v, "CHART_ADD")?, None => -1 };
            let c = chart_h(&a[0], "CHART_ADD")?;
            let label = a_text(a, 1, "CHART_ADD")?.to_string();
            let wert = a_num(a, 2, "CHART_ADD")?;
            Ok(Value::Int(c.borrow_mut().add_point(&label, wert, farbe)))
        }
        "chart_data" => {
            arity!(3);
            let werte = num_array(&a[2], "CHART_DATA")?;
            let c = chart_h(&a[0], "CHART_DATA")?;
            let s = a_int(a, 1, "CHART_DATA")?;
            if s < 0 { return err("CHART_DATA: Reihe darf nicht negativ sein"); }
            c.borrow_mut().set_data(s as usize, &werte)?;
            Ok(Value::Nil)
        }
        "chart_x" => {
            arity!(2);
            let xs = num_array(&a[1], "CHART_X")?;
            let c = chart_h(&a[0], "CHART_X")?;
            c.borrow_mut().set_x(&xs)?;
            Ok(Value::Nil)
        }
        "chart_set_point" => {
            arity!(4);
            let c = chart_h(&a[0], "CHART_SET_POINT")?;
            let s = a_int(a, 1, "CHART_SET_POINT")?;
            let i = a_int(a, 2, "CHART_SET_POINT")?;
            if s < 0 || i < 0 { return err("CHART_SET_POINT: Reihe und Punkt duerfen nicht negativ sein"); }
            let v = a_num(a, 3, "CHART_SET_POINT")?;
            c.borrow_mut().set_point(s as usize, i as usize, v)?;
            Ok(Value::Nil)
        }
        "chart_push" => {
            arity!(3);
            let c = chart_h(&a[0], "CHART_PUSH")?;
            let s = a_int(a, 1, "CHART_PUSH")?;
            if s < 0 { return err("CHART_PUSH: Reihe darf nicht negativ sein"); }
            let v = a_num(a, 2, "CHART_PUSH")?;
            c.borrow_mut().push(s as usize, v)?;
            Ok(Value::Nil)
        }
        "chart_value" => {
            arity!(2);
            let c = chart_h(&a[0], "CHART_VALUE")?;
            let v = a_num(a, 1, "CHART_VALUE")?;
            let mut c = c.borrow_mut();
            if c.series.is_empty() { c.add_series("", -1); }
            if c.series[0].values.is_empty() {
                c.series[0].values.push(v);
                c.series[0].shown.push(v);
            } else {
                c.series[0].values[0] = v;
            }
            Ok(Value::Nil)
        }
        "chart_label" => {
            arity!(3);
            let c = chart_h(&a[0], "CHART_LABEL")?;
            let i = a_int(a, 1, "CHART_LABEL")?;
            let t = a_text(a, 2, "CHART_LABEL")?.to_string();
            let mut c = c.borrow_mut();
            if i < 0 || i as usize >= c.labels.len() {
                return err(&format!("CHART_LABEL: Punkt {} gibt es nicht", i));
            }
            c.labels[i as usize] = t;
            Ok(Value::Nil)
        }
        "chart_clear" => { arity!(1); chart_h(&a[0], "CHART_CLEAR")?.borrow_mut().clear(); Ok(Value::Nil) }
        "chart_count" => { arity!(1); Ok(Value::Int(chart_h(&a[0], "CHART_COUNT")?.borrow().labels.len() as i64)) }
        "chart_series_count" => { arity!(1); Ok(Value::Int(chart_h(&a[0], "CHART_SERIES_COUNT")?.borrow().series.len() as i64)) }
        "chart_get" => {
            arity!(3);
            let c = chart_h(&a[0], "CHART_GET")?;
            let s = a_int(a, 1, "CHART_GET")?;
            let i = a_int(a, 2, "CHART_GET")?;
            let c = c.borrow();
            let reihe = if s >= 0 { c.series.get(s as usize) } else { None }
                .ok_or_else(|| format!("CHART_GET: Reihe {} gibt es nicht", s))?;
            let v = if i >= 0 { reihe.values.get(i as usize) } else { None }
                .ok_or_else(|| format!("CHART_GET: Punkt {} gibt es nicht", i))?;
            Ok(Value::Float(*v))
        }
        "chart_set" => {
            arity!(3);
            let c = chart_h(&a[0], "CHART_SET")?;
            let k = a_text(a, 1, "CHART_SET")?.to_string();
            let v = a_text(a, 2, "CHART_SET")?.to_string();
            c.borrow_mut().set_str(&k, &v)?;
            Ok(Value::Nil)
        }
        "chart_set_num" => {
            arity!(3);
            let c = chart_h(&a[0], "CHART_SET_NUM")?;
            let k = a_text(a, 1, "CHART_SET_NUM")?.to_string();
            let v = a_num(a, 2, "CHART_SET_NUM")?;
            c.borrow_mut().set_num(&k, v)?;
            Ok(Value::Nil)
        }
        "chart_set_color" => {
            arity!(3);
            let c = chart_h(&a[0], "CHART_SET_COLOR")?;
            let k = a_text(a, 1, "CHART_SET_COLOR")?.to_string();
            let v = a_int(a, 2, "CHART_SET_COLOR")?;
            c.borrow_mut().set_color(&k, v)?;
            Ok(Value::Nil)
        }
        "chart_set_flag" => {
            arity!(3);
            let c = chart_h(&a[0], "CHART_SET_FLAG")?;
            let k = a_text(a, 1, "CHART_SET_FLAG")?.to_string();
            let v = a_schalter(a, 2, "CHART_SET_FLAG")?;
            c.borrow_mut().set_flag(&k, v)?;
            Ok(Value::Nil)
        }
        "chart_theme" => {
            arity!(2);
            let c = chart_h(&a[0], "CHART_THEME")?;
            let n = a_text(a, 1, "CHART_THEME")?.to_string();
            if !crate::chart::apply_theme(&mut c.borrow_mut().style, &n) {
                return err(&format!("CHART_THEME: unbekanntes Thema '{}' (gueltig: {})",
                                    n, crate::chart::THEMES.join(", ")));
            }
            Ok(Value::Nil)
        }
        "chart_palette" => {
            arity!(2);
            let farben: Vec<i64> = num_array(&a[1], "CHART_PALETTE")?.iter().map(|f| *f as i64).collect();
            if farben.is_empty() { return err("CHART_PALETTE: Farbliste ist leer"); }
            chart_h(&a[0], "CHART_PALETTE")?.borrow_mut().set_palette(&farben);
            Ok(Value::Nil)
        }
        "chart_zone" => {
            if a.len() < 4 || a.len() > 5 { return err(format!("CHART_ZONE: erwartet 4 bis 5 Argumente, erhalten {}", a.len())); }
            let name = match a.get(4) { Some(v) => need_str(v, "CHART_ZONE")?.to_string(), None => String::new() };
            let c = chart_h(&a[0], "CHART_ZONE")?;
            let von = a_num(a, 1, "CHART_ZONE")?;
            let bis = a_num(a, 2, "CHART_ZONE")?;
            let farbe = a_int(a, 3, "CHART_ZONE")?;
            c.borrow_mut().zones.push(crate::chart::Zone { from: von, to: bis, color: farbe, name });
            Ok(Value::Nil)
        }
        "chart_zone_clear" => { arity!(1); chart_h(&a[0], "CHART_ZONE_CLEAR")?.borrow_mut().zones.clear(); Ok(Value::Nil) }
        "chart_update" => {
            arity!(2);
            let c = chart_h(&a[0], "CHART_UPDATE")?;
            let dt = bild_schritt_s(&a[1], "CHART_UPDATE")?;
            c.borrow_mut().advance(dt);
            Ok(Value::Nil)
        }
        // --- Interaktion: von CHART_DRAW gefuellt, hier nur ausgelesen ---
        "chart_hover" => { arity!(1); Ok(Value::Int(chart_h(&a[0], "CHART_HOVER")?.borrow().hover as i64)) }
        "chart_hover_series" => { arity!(1); Ok(Value::Int(chart_h(&a[0], "CHART_HOVER_SERIES")?.borrow().hover_serie as i64)) }
        "chart_hover_label$" => {
            arity!(1);
            Ok(Value::str_rc(chart_h(&a[0], "CHART_HOVER_LABEL$")?.borrow().hover_label()))
        }
        "chart_hover_value" => { arity!(1); Ok(Value::Float(chart_h(&a[0], "CHART_HOVER_VALUE")?.borrow().hover_value())) }
        "chart_clicked" => { arity!(1); Ok(Value::Int(chart_h(&a[0], "CHART_CLICKED")?.borrow().geklickt as i64)) }
        "chart_clicked_series" => { arity!(1); Ok(Value::Int(chart_h(&a[0], "CHART_CLICKED_SERIES")?.borrow().geklickt_serie as i64)) }

        "chart_stat" => {
            arity!(3);
            let c = chart_h(&a[0], "CHART_STAT")?;
            let s = a_int(a, 1, "CHART_STAT")?;
            let was = a_text(a, 2, "CHART_STAT")?.to_lowercase();
            let c = c.borrow();
            let reihe = if s >= 0 { c.series.get(s as usize) } else { None }
                .ok_or_else(|| format!("CHART_STAT: Reihe {} gibt es nicht", s))?;
            let st = crate::chart::stats(&reihe.values);
            st.get(was.as_str()).copied().map(Value::Float).ok_or_else(|| format!(
                "CHART_STAT: unbekannte Kennzahl '{}' (gueltig: anzahl, summe, mittel, min, max)", was))
        }

        // ===== Modul: particles (RNG-Emit -> nicht deterministisch) =====
        "particle_system_new" => { arity!(2); Ok(Value::Particles(Rc::new(RefCell::new(ParticleSys::new(a_num(a, 0, "PARTICLE_SYSTEM_NEW")?, a_num(a, 1, "PARTICLE_SYSTEM_NEW")?))))) }
        "particle_set_pos" => { arity!(3); let s = psys(&a[0], "PARTICLE_SET_POS")?; let mut s = s.borrow_mut(); s.x = a_num(a, 1, "PARTICLE_SET_POS")?; s.y = a_num(a, 2, "PARTICLE_SET_POS")?; Ok(Value::Nil) }
        "particle_count" => { arity!(1); Ok(Value::Int(psys(&a[0], "PARTICLE_COUNT")?.borrow().particles.len() as i64)) }
        "particle_clear" => { arity!(1); psys(&a[0], "PARTICLE_CLEAR")?.borrow_mut().particles.clear(); Ok(Value::Nil) }
        "particle_set_velocity" => {
            arity!(5); let s = psys(&a[0], "PARTICLE_SET_VELOCITY")?; let mut s = s.borrow_mut();
            s.vx_min = a_num(a, 1, "PARTICLE_SET_VELOCITY")?; s.vx_max = a_num(a, 2, "PARTICLE_SET_VELOCITY")?; s.vy_min = a_num(a, 3, "PARTICLE_SET_VELOCITY")?; s.vy_max = a_num(a, 4, "PARTICLE_SET_VELOCITY")?;
            if s.vx_max < s.vx_min || s.vy_max < s.vy_min { return err("PARTICLE_SET_VELOCITY: max muss >= min sein"); }
            Ok(Value::Nil)
        }
        "particle_set_lifetime" => {
            arity!(3); let (mi, ma) = (crate::argument::a_ms(a, 1, "PARTICLE_SET_LIFETIME")? as i32, crate::argument::a_ms(a, 2, "PARTICLE_SET_LIFETIME")? as i32);
            if ma < mi { return err("PARTICLE_SET_LIFETIME: ms_min >= 0 und ms_max >= ms_min noetig"); }
            let s = psys(&a[0], "PARTICLE_SET_LIFETIME")?; let mut s = s.borrow_mut(); s.lifetime_min = mi; s.lifetime_max = ma; Ok(Value::Nil)
        }
        "particle_set_gravity" => { arity!(3); let s = psys(&a[0], "PARTICLE_SET_GRAVITY")?; let mut s = s.borrow_mut(); s.gravity_x = a_num(a, 1, "PARTICLE_SET_GRAVITY")?; s.gravity_y = a_num(a, 2, "PARTICLE_SET_GRAVITY")?; Ok(Value::Nil) }
        "particle_set_color" => { arity!(2); let c = a_int(a, 1, "PARTICLE_SET_COLOR")?; if !(0..=0xFFFF_FFFF).contains(&c) { return err("PARTICLE_SET_COLOR: Farbe muss 0..&HFFFFFFFF sein"); } psys(&a[0], "PARTICLE_SET_COLOR")?.borrow_mut().color = c; Ok(Value::Nil) }
        "particle_set_size" => {
            arity!(3); let (mi, ma) = (crate::argument::a_koord(a, 1, "PARTICLE_SET_SIZE")? as i32, crate::argument::a_koord(a, 2, "PARTICLE_SET_SIZE")? as i32);
            if mi < 1 || ma < mi { return err("PARTICLE_SET_SIZE: min >= 1 und max >= min noetig"); }
            let s = psys(&a[0], "PARTICLE_SET_SIZE")?; let mut s = s.borrow_mut(); s.size_min = mi; s.size_max = ma; Ok(Value::Nil)
        }
        "particle_set_fade" => { arity!(2); let an = a_schalter(a, 1, "PARTICLE_SET_FADE")?; psys(&a[0], "PARTICLE_SET_FADE")?.borrow_mut().fade = an; Ok(Value::Nil) }
        "particle_set_mode" => {
            // Beide Sprachen, Fehler mit Liste (Regel 14; bis 2026.54 nur englisch).
            const MODI: &crate::argument::Woerter = &[("circle", &["kreis"]), ("pixel", &[]),
                ("square", &["quadrat"]), ("streak", &["streifen", "schweif"]), ("glow", &["gluehen", "glimmen"])];
            arity!(2); let m = crate::argument::optionswort("PARTICLE_SET_MODE", "Modus", &a_text(a, 1, "PARTICLE_SET_MODE")?, MODI)?;
            psys(&a[0], "PARTICLE_SET_MODE")?.borrow_mut().mode = m.to_string(); Ok(Value::Nil)
        }
        "particle_set_color_end" => { arity!(2); let c = a_int(a, 1, "PARTICLE_SET_COLOR_END")?; if !(0..=0xFFFF_FFFF).contains(&c) { return err("PARTICLE_SET_COLOR_END: Farbe muss 0..&HFFFFFFFF sein"); } let s = psys(&a[0], "PARTICLE_SET_COLOR_END")?; let mut s = s.borrow_mut(); s.color_end = c; s.has_color_end = true; Ok(Value::Nil) }
        "particle_emit" => {
            arity!(2); let count = a_int(a, 1, "PARTICLE_EMIT")?;   // eine Anzahl: glatte Kommazahl (Bericht 3, C6)
            if count < 0 { return err("PARTICLE_EMIT: count muss >= 0 sein"); }
            elemente_pruefen("PARTICLE_EMIT", count)?;
            let s = psys(&a[0], "PARTICLE_EMIT")?; let mut s = s.borrow_mut();
            for _ in 0..count {
                let p = Particle {
                    x: s.x, y: s.y,
                    vx: rng_uniform(s.vx_min, s.vx_max), vy: rng_uniform(s.vy_min, s.vy_max),
                    lifetime: rng_randint(s.lifetime_min, s.lifetime_max), age: 0,
                    size: rng_randint(s.size_min, s.size_max), color: s.color,
                };
                s.particles.push(p);
            }
            Ok(Value::Nil)
        }
        "particle_update" => { arity!(2); let dt = dt_ms(&a[1], "PARTICLE_UPDATE")?; psys(&a[0], "PARTICLE_UPDATE")?.borrow_mut().update_f(dt); Ok(Value::Nil) }
        "particle_step" => { arity!(2); let dt = bild_schritt_s(&a[1], "PARTICLE_STEP")?; psys(&a[0], "PARTICLE_STEP")?.borrow_mut().update_f(dt * 1000.0); Ok(Value::Nil) }

        // ===== Modul: ecs =====
        "ecs_new_world" => { arity!(0); Ok(Value::Ecs(Rc::new(RefCell::new(crate::ecs::World::new())))) }
        "ecs_new_entity" => { arity!(1); Ok(Value::Int(ecs_h(&a[0], "ECS_NEW_ENTITY")?.borrow_mut().new_entity())) }
        "ecs_destroy" => { arity!(2); Ok(Value::Bool(ecs_h(&a[0], "ECS_DESTROY")?.borrow_mut().destroy(a_int(a, 1, "ECS_DESTROY")?))) }
        "ecs_alive" => { arity!(2); Ok(Value::Bool(ecs_h(&a[0], "ECS_ALIVE")?.borrow().alive(a_int(a, 1, "ECS_ALIVE")?))) }
        "ecs_count" => { arity!(1); Ok(Value::Int(ecs_h(&a[0], "ECS_COUNT")?.borrow().count() as i64)) }
        "ecs_add_int" => { arity!(4); let v = Value::Int(a_int(a, 3, "ECS_ADD_INT")?); ecs_set(&a[0], &a[1], &a[2], v, "ECS_ADD_INT") }
        "ecs_add_float" => { arity!(4); let v = Value::Float(a_num(a, 3, "ECS_ADD_FLOAT")?); ecs_set(&a[0], &a[1], &a[2], v, "ECS_ADD_FLOAT") }
        "ecs_add_string" => { arity!(4); let v = Value::str_rc(a_text(a, 3, "ECS_ADD_STRING")?); ecs_set(&a[0], &a[1], &a[2], v, "ECS_ADD_STRING") }
        "ecs_add_bool" => { arity!(4); let v = Value::Bool(a_boolean(a, 3, "ECS_ADD_BOOL")?); ecs_set(&a[0], &a[1], &a[2], v, "ECS_ADD_BOOL") }
        "ecs_add_obj" => { arity!(4); ecs_set(&a[0], &a[1], &a[2], a[3].clone(), "ECS_ADD_OBJ") }
        "ecs_has" => { arity!(3); Ok(Value::Bool(ecs_h(&a[0], "ECS_HAS")?.borrow().has_component(a_int(a, 1, "ECS_HAS")?, a_text(a, 2, "ECS_HAS")?))) }
        "ecs_remove" => { arity!(3); Ok(Value::Bool(ecs_h(&a[0], "ECS_REMOVE")?.borrow_mut().remove_component(a_int(a, 1, "ECS_REMOVE")?, a_text(a, 2, "ECS_REMOVE")?))) }
        "ecs_get" => { arity!(3); ecs_h(&a[0], "ECS_GET")?.borrow().get(a_int(a, 1, "ECS_GET")?, a_text(a, 2, "ECS_GET")?, "ECS_GET") }
        "ecs_get_int" => { arity!(3); match ecs_get_v(&a, "ECS_GET_INT")? { Value::Int(i) => Ok(Value::Int(i)), _ => err("ECS_GET_INT: Component ist nicht INTEGER") } }
        "ecs_get_float" => { arity!(3); let v = ecs_get_v(&a, "ECS_GET_FLOAT")?; if is_num(&v) { Ok(Value::Float(as_f64(&v))) } else { err("ECS_GET_FLOAT: Component ist nicht Zahl") } }
        "ecs_get_string" => { arity!(3); match ecs_get_v(&a, "ECS_GET_STRING")? { Value::Str(s) => Ok(Value::Str(s)), _ => err("ECS_GET_STRING: Component ist nicht STRING") } }
        "ecs_get_bool" => { arity!(3); match ecs_get_v(&a, "ECS_GET_BOOL")? { Value::Bool(b) => Ok(Value::Bool(b)), _ => err("ECS_GET_BOOL: Component ist nicht BOOLEAN") } }
        "ecs_get_or_int" => { arity!(4); let vorgabe = vorgabe_typ(name, a, 3, &name.to_uppercase())?; match ecs_or(&a, &name.to_uppercase())? { Some(Value::Int(i)) => Ok(Value::Int(i)), _ => Ok(vorgabe) } }
        "ecs_get_or_float" => { arity!(4); let vorgabe = vorgabe_typ(name, a, 3, &name.to_uppercase())?; match ecs_or(&a, &name.to_uppercase())? { Some(v) if is_num(&v) => Ok(Value::Float(as_f64(&v))), _ => Ok(vorgabe) } }
        "ecs_get_or_string" => { arity!(4); let vorgabe = vorgabe_typ(name, a, 3, &name.to_uppercase())?; match ecs_or(&a, &name.to_uppercase())? { Some(Value::Str(s)) => Ok(Value::Str(s)), _ => Ok(vorgabe) } }
        "ecs_get_or_bool" => { arity!(4); let vorgabe = vorgabe_typ(name, a, 3, &name.to_uppercase())?; match ecs_or(&a, &name.to_uppercase())? { Some(Value::Bool(b)) => Ok(Value::Bool(b)), _ => Ok(vorgabe) } }
        "ecs_query" => { arity!(2); Ok(int_array(ecs_h(&a[0], "ECS_QUERY")?.borrow().query(&[a_text(a, 1, "ECS_QUERY")?]))) }
        "ecs_query2" => { arity!(3); Ok(int_array(ecs_h(&a[0], "ECS_QUERY2")?.borrow().query(&[a_text(a, 1, "ECS_QUERY2")?, a_text(a, 2, "ECS_QUERY2")?]))) }
        "ecs_query3" => { arity!(4); Ok(int_array(ecs_h(&a[0], "ECS_QUERY3")?.borrow().query(&[a_text(a, 1, "ECS_QUERY3")?, a_text(a, 2, "ECS_QUERY3")?, a_text(a, 3, "ECS_QUERY3")?]))) }
        "ecs_integrate_float" => { arity!(3); Ok(Value::Int(ecs_h(&a[0], "ECS_INTEGRATE_FLOAT")?.borrow_mut().integrate_float(a_text(a, 1, "ECS_INTEGRATE_FLOAT")?, a_text(a, 2, "ECS_INTEGRATE_FLOAT")?))) }
        "ecs_integrate_int" => { arity!(3); Ok(Value::Int(ecs_h(&a[0], "ECS_INTEGRATE_INT")?.borrow_mut().integrate_int(a_text(a, 1, "ECS_INTEGRATE_INT")?, a_text(a, 2, "ECS_INTEGRATE_INT")?))) }
        "ecs_scale_float" => { arity!(3); Ok(Value::Int(ecs_h(&a[0], "ECS_SCALE_FLOAT")?.borrow_mut().scale_float(a_text(a, 1, "ECS_SCALE_FLOAT")?, a_num(a, 2, "ECS_SCALE_FLOAT")?))) }
        "ecs_fill_float" => { arity!(3); Ok(Value::Int(ecs_h(&a[0], "ECS_FILL_FLOAT")?.borrow_mut().fill_float(a_text(a, 1, "ECS_FILL_FLOAT")?, a_num(a, 2, "ECS_FILL_FLOAT")?))) }
        "ecs_fill_int" => { arity!(3); Ok(Value::Int(ecs_h(&a[0], "ECS_FILL_INT")?.borrow_mut().fill_int(a_text(a, 1, "ECS_FILL_INT")?, a_int(a, 2, "ECS_FILL_INT")?))) }
        "ecs_clamp_float" => { arity!(4); let n = ecs_h(&a[0], "ECS_CLAMP_FLOAT")?.borrow_mut().clamp_float(a_text(a, 1, "ECS_CLAMP_FLOAT")?, a_num(a, 2, "ECS_CLAMP_FLOAT")?, a_num(a, 3, "ECS_CLAMP_FLOAT")?)?; Ok(Value::Int(n)) }
        "ecs_remove_dead" => { arity!(3); Ok(Value::Int(ecs_h(&a[0], "ECS_REMOVE_DEAD")?.borrow_mut().remove_dead(a_text(a, 1, "ECS_REMOVE_DEAD")?, a_num(a, 2, "ECS_REMOVE_DEAD")?))) }
        "ecs_count_with" => { arity!(2); Ok(Value::Int(ecs_h(&a[0], "ECS_COUNT_WITH")?.borrow().count_with(a_text(a, 1, "ECS_COUNT_WITH")?))) }

        // --- tiled-Modul (TILED_*) ---
        "tiled_load" => { arity!(1); Ok(Value::Tiled(crate::tiled::load(a_text(a, 0, "TILED_LOAD")?)?)) }
        // Anlegen und Speichern -- ohne die beiden kann ein Programm Karten
        // nur BENUTZEN, nicht bauen.
        "tiled_new" => {
            arity!(4);
            Ok(Value::Tiled(crate::tiled::neu(
                a_int(a, 0, "TILED_NEW")?, a_int(a, 1, "TILED_NEW")?,
                a_int(a, 2, "TILED_NEW")?, a_int(a, 3, "TILED_NEW")?)?))
        }
        "tiled_add_layer" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_ADD_LAYER")?;
            Ok(Value::Int(crate::tiled::ebene_anhaengen(&m, a_text(a, 1, "TILED_ADD_LAYER")?)?))
        }
        "tiled_add_object_layer" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_ADD_OBJECT_LAYER")?;
            Ok(Value::Int(crate::tiled::objekt_ebene_anhaengen(
                &m, a_text(a, 1, "TILED_ADD_OBJECT_LAYER")?)?))
        }
        "tiled_add_object" => {
            arity!(8);
            let m = tiled_h(&a[0], "TILED_ADD_OBJECT")?;
            Ok(Value::Int(crate::tiled::objekt_anhaengen(
                &m, a_text(a, 1, "TILED_ADD_OBJECT")?,
                a_text(a, 2, "TILED_ADD_OBJECT")?,
                a_text(a, 3, "TILED_ADD_OBJECT")?,
                a_num(a, 4, "TILED_ADD_OBJECT")?, a_num(a, 5, "TILED_ADD_OBJECT")?,
                a_num(a, 6, "TILED_ADD_OBJECT")?, a_num(a, 7, "TILED_ADD_OBJECT")?)?))
        }
        // EIN Setzer je Ziel statt vier. Die LESER muessen typisiert sein --
        // der Aufrufer sagt dort, was er erwartet. Beim Schreiben traegt der
        // Wert seinen Typ schon mit sich: Drachenhauch unterscheidet BOOLEAN,
        // INTEGER, FLOAT und STRING, also gibt es nichts zu waehlen.
        "tiled_tile_set_prop" | "tiled_object_set_prop"
        | "tiled_tile_remove_prop" | "tiled_object_remove_prop" => {
            let kachel = name.starts_with("tiled_tile");
            let setzen = name.ends_with("set_prop");
            let fn_ = match (kachel, setzen) {
                (true, true) => "TILED_TILE_SET_PROP",
                (true, false) => "TILED_TILE_REMOVE_PROP",
                (false, true) => "TILED_OBJECT_SET_PROP",
                (false, false) => "TILED_OBJECT_REMOVE_PROP",
            };
            // Kachel: (map, gid, key[, wert]) -- Objekt: (map, ebene, idx, key[, wert])
            let n = if kachel { 3 } else { 4 } + if setzen { 1 } else { 0 };
            if a.len() != n {
                return err(crate::vm::falsche_argumente(fn_, a.len()));
            }
            let wert = if setzen { Some(prop_val(&a[n - 1], fn_)?) } else { None };
            let m = tiled_h(&a[0], fn_)?;
            if kachel {
                crate::tiled::kachel_eigenschaft(
                    &m, a_int(a, 1, fn_)?, a_text(a, 2, fn_)?, wert)?;
            } else {
                crate::tiled::objekt_eigenschaft(
                    &m, a_text(a, 1, fn_)?, a_int(a, 2, fn_)?,
                    a_text(a, 3, fn_)?, wert)?;
            }
            Ok(Value::Nil)
        }
        "tiled_remove_object" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_REMOVE_OBJECT")?;
            crate::tiled::objekt_entfernen(&m, a_text(a, 1, "TILED_REMOVE_OBJECT")?,
                                           a_int(a, 2, "TILED_REMOVE_OBJECT")?)?;
            Ok(Value::Nil)
        }
        "tiled_object_set_name" | "tiled_object_set_type" => {
            arity!(4);
            let ist_name = name.ends_with("name");
            let fn_ = if ist_name { "TILED_OBJECT_SET_NAME" } else { "TILED_OBJECT_SET_TYPE" };
            let m = tiled_h(&a[0], fn_)?;
            crate::tiled::objekt_benennen(&m, a_text(a, 1, fn_)?, a_int(a, 2, fn_)?,
                                          a_text(a, 3, fn_)?, ist_name)?;
            Ok(Value::Nil)
        }
        "tiled_object_set_rect" => {
            arity!(7);
            let m = tiled_h(&a[0], "TILED_OBJECT_SET_RECT")?;
            crate::tiled::objekt_rechteck(
                &m, a_text(a, 1, "TILED_OBJECT_SET_RECT")?,
                a_int(a, 2, "TILED_OBJECT_SET_RECT")?,
                a_num(a, 3, "TILED_OBJECT_SET_RECT")?, a_num(a, 4, "TILED_OBJECT_SET_RECT")?,
                a_num(a, 5, "TILED_OBJECT_SET_RECT")?, a_num(a, 6, "TILED_OBJECT_SET_RECT")?)?;
            Ok(Value::Nil)
        }
        "tiled_add_tileset" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_ADD_TILESET")?;
            Ok(Value::Int(crate::tiled::tileset_anhaengen(
                &m, a_text(a, 1, "TILED_ADD_TILESET")?,
                a_int(a, 2, "TILED_ADD_TILESET")?)?))
        }
        "tiled_layer_rename" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_LAYER_RENAME")?;
            crate::tiled::ebene_umbenennen(
                &m, a_int(a, 1, "TILED_LAYER_RENAME")?,
                a_text(a, 2, "TILED_LAYER_RENAME")?)?;
            Ok(Value::Nil)
        }
        "tiled_layer_set_visible" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_LAYER_SET_VISIBLE")?;
            crate::tiled::ebene_sichtbar_setzen(
                &m, a_int(a, 1, "TILED_LAYER_SET_VISIBLE")?,
                a_schalter(a, 2, "TILED_LAYER_SET_VISIBLE")?)?;
            Ok(Value::Nil)
        }
        "tiled_layer_visible" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_LAYER_VISIBLE")?;
            let mb = m.borrow();
            let i = a_int(a, 1, "TILED_LAYER_VISIBLE")?;
            if i < 0 || i as usize >= mb.layers.len() {
                return Err(std::format!("TILED_LAYER_VISIBLE: Ebene {} gibt es nicht", i));
            }
            Ok(Value::Bool(mb.layers[i as usize].visible))
        }
        "tiled_remove_layer" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_REMOVE_LAYER")?;
            crate::tiled::ebene_entfernen(&m, a_int(a, 1, "TILED_REMOVE_LAYER")?)?;
            Ok(Value::Nil)
        }
        "tiled_move_layer" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_MOVE_LAYER")?;
            crate::tiled::ebene_verschieben(&m, a_int(a, 1, "TILED_MOVE_LAYER")?,
                                            a_int(a, 2, "TILED_MOVE_LAYER")?)?;
            Ok(Value::Nil)
        }
        "tiled_save" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_SAVE")?;
            crate::tiled::speichern(&m, a_text(a, 1, "TILED_SAVE")?)?;
            Ok(Value::Nil)
        }
        "tiled_tileset_tiles" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_TILESET_TILES")?; let mb = m.borrow();
            let i = tileset_nr(mb.tilesets.len(), &a[1], "TILED_TILESET_TILES")?;
            Ok(Value::Int(mb.tilesets[i].tile_count))
        }
        "tiled_width" => { arity!(1); Ok(Value::Int(tiled_h(&a[0], "TILED_WIDTH")?.borrow().width)) }
        "tiled_height" => { arity!(1); Ok(Value::Int(tiled_h(&a[0], "TILED_HEIGHT")?.borrow().height)) }
        "tiled_tile_width" => { arity!(1); Ok(Value::Int(tiled_h(&a[0], "TILED_TILE_WIDTH")?.borrow().tile_w)) }
        "tiled_tile_height" => { arity!(1); Ok(Value::Int(tiled_h(&a[0], "TILED_TILE_HEIGHT")?.borrow().tile_h)) }
        "tiled_layer_count" => { arity!(1); Ok(Value::Int(tiled_h(&a[0], "TILED_LAYER_COUNT")?.borrow().layers.len() as i64)) }
        "tiled_layer_name" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_LAYER_NAME")?; let mb = m.borrow();
            Ok(Value::str_rc(&layer_by_idx(&mb, a_int(a, 1, "TILED_LAYER_NAME")?, "TILED_LAYER_NAME")?.name))
        }
        "tiled_layer_type" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_LAYER_TYPE")?; let mb = m.borrow();
            Ok(Value::str_rc(&layer_by_idx(&mb, a_int(a, 1, "TILED_LAYER_TYPE")?, "TILED_LAYER_TYPE")?.kind))
        }
        "tiled_layer_index" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_LAYER_INDEX")?; let mb = m.borrow();
            let name = a_text(a, 1, "TILED_LAYER_INDEX")?;
            Ok(Value::Int(mb.layer_by_name.get(name).map(|&i| i as i64).unwrap_or(-1)))
        }
        "tiled_layer_width" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_LAYER_WIDTH")?; let mb = m.borrow();
            Ok(Value::Int(layer_by_idx(&mb, a_int(a, 1, "TILED_LAYER_WIDTH")?, "TILED_LAYER_WIDTH")?.width))
        }
        "tiled_layer_height" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_LAYER_HEIGHT")?; let mb = m.borrow();
            Ok(Value::Int(layer_by_idx(&mb, a_int(a, 1, "TILED_LAYER_HEIGHT")?, "TILED_LAYER_HEIGHT")?.height))
        }
        "tiled_tile_at" => {
            arity!(4);
            let m = tiled_h(&a[0], "TILED_TILE_AT")?; let mb = m.borrow();
            let li = tile_layer_idx(&mb, a_int(a, 1, "TILED_TILE_AT")?, "TILED_TILE_AT")?;
            let (tx, ty) = (a_int(a, 2, "TILED_TILE_AT")?, a_int(a, 3, "TILED_TILE_AT")?);
            let layer = &mb.layers[li];
            if tx < 0 || ty < 0 || tx >= layer.width || ty >= layer.height {
                Ok(Value::Int(0))
            } else {
                Ok(Value::Int(layer.tiles[(ty * layer.width + tx) as usize]))
            }
        }
        "tiled_tile_set" => {
            arity!(5);
            let m = tiled_h(&a[0], "TILED_TILE_SET")?; let mut mb = m.borrow_mut();
            let li = tile_layer_idx(&mb, a_int(a, 1, "TILED_TILE_SET")?, "TILED_TILE_SET")?;
            let (tx, ty, gid) = (a_int(a, 2, "TILED_TILE_SET")?, a_int(a, 3, "TILED_TILE_SET")?, a_int(a, 4, "TILED_TILE_SET")?);
            let layer = &mut mb.layers[li];
            if tx < 0 || ty < 0 || tx >= layer.width || ty >= layer.height {
                Ok(Value::Int(0))
            } else {
                let i = (ty * layer.width + tx) as usize;
                let old = layer.tiles[i]; layer.tiles[i] = gid; Ok(Value::Int(old))
            }
        }
        "tiled_count_gid" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_COUNT_GID")?; let mb = m.borrow();
            let li = tile_layer_idx(&mb, a_int(a, 1, "TILED_COUNT_GID")?, "TILED_COUNT_GID")?;
            let gid = a_int(a, 2, "TILED_COUNT_GID")?;
            Ok(Value::Int(mb.layers[li].tiles.iter().filter(|&&g| g == gid).count() as i64))
        }
        "tiled_fill_rect" => {
            arity!(7);
            let m = tiled_h(&a[0], "TILED_FILL_RECT")?; let mut mb = m.borrow_mut();
            let li = tile_layer_idx(&mb, a_int(a, 1, "TILED_FILL_RECT")?, "TILED_FILL_RECT")?;
            let (tx, ty, w, h, gid) = (a_int(a, 2, "TILED_FILL_RECT")?, a_int(a, 3, "TILED_FILL_RECT")?, a_int(a, 4, "TILED_FILL_RECT")?, a_int(a, 5, "TILED_FILL_RECT")?, a_int(a, 6, "TILED_FILL_RECT")?);
            let layer = &mut mb.layers[li];
            let (lw, lh) = (layer.width, layer.height);
            let (x0, y0) = (tx.max(0), ty.max(0));
            let (x1, y1) = ((tx + w).min(lw), (ty + h).min(lh));
            let mut n = 0i64;
            let mut yy = y0;
            while yy < y1 {
                let base = yy * lw;
                let mut xx = x0;
                while xx < x1 {
                    let i = (base + xx) as usize;
                    if layer.tiles[i] != gid { layer.tiles[i] = gid; n += 1; }
                    xx += 1;
                }
                yy += 1;
            }
            Ok(Value::Int(n))
        }
        "tiled_replace" => {
            arity!(4);
            let m = tiled_h(&a[0], "TILED_REPLACE")?; let mut mb = m.borrow_mut();
            let li = tile_layer_idx(&mb, a_int(a, 1, "TILED_REPLACE")?, "TILED_REPLACE")?;
            let (from, to) = (a_int(a, 2, "TILED_REPLACE")?, a_int(a, 3, "TILED_REPLACE")?);
            let layer = &mut mb.layers[li];
            let mut n = 0i64;
            for g in layer.tiles.iter_mut() {
                if *g == from { *g = to; n += 1; }
            }
            Ok(Value::Int(n))
        }
        "tiled_flood_fill" => {
            arity!(5);
            let m = tiled_h(&a[0], "TILED_FLOOD_FILL")?; let mut mb = m.borrow_mut();
            let li = tile_layer_idx(&mb, a_int(a, 1, "TILED_FLOOD_FILL")?, "TILED_FLOOD_FILL")?;
            let (tx, ty, gid) = (a_int(a, 2, "TILED_FLOOD_FILL")?, a_int(a, 3, "TILED_FLOOD_FILL")?, a_int(a, 4, "TILED_FLOOD_FILL")?);
            let layer = &mut mb.layers[li];
            let (w, h) = (layer.width, layer.height);
            Ok(Value::Int(crate::tiled::flood_fill(&mut layer.tiles, w, h, tx, ty, gid)))
        }
        "tiled_tile_prop_bool" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_TILE_PROP_BOOL")?; let mb = m.borrow();
            Ok(Value::Bool(mb.tile_property(a_int(a, 1, "TILED_TILE_PROP_BOOL")?, a_text(a, 2, "TILED_TILE_PROP_BOOL")?).map(|p| p.as_bool()).unwrap_or(false)))
        }
        "tiled_tile_prop_int" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_TILE_PROP_INT")?; let mb = m.borrow();
            Ok(Value::Int(mb.tile_property(a_int(a, 1, "TILED_TILE_PROP_INT")?, a_text(a, 2, "TILED_TILE_PROP_INT")?).map(|p| p.as_int()).unwrap_or(0)))
        }
        "tiled_tile_prop_float" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_TILE_PROP_FLOAT")?; let mb = m.borrow();
            Ok(Value::Float(mb.tile_property(a_int(a, 1, "TILED_TILE_PROP_FLOAT")?, a_text(a, 2, "TILED_TILE_PROP_FLOAT")?).map(|p| p.as_float()).unwrap_or(0.0)))
        }
        "tiled_tile_prop_string" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_TILE_PROP_STRING")?; let mb = m.borrow();
            Ok(Value::str_rc(&mb.tile_property(a_int(a, 1, "TILED_TILE_PROP_STRING")?, a_text(a, 2, "TILED_TILE_PROP_STRING")?).map(|p| p.as_string()).unwrap_or_default()))
        }
        "tiled_tile_has_prop" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_TILE_HAS_PROP")?; let mb = m.borrow();
            Ok(Value::Bool(mb.tile_property(a_int(a, 1, "TILED_TILE_HAS_PROP")?, a_text(a, 2, "TILED_TILE_HAS_PROP")?).is_some()))
        }
        // Die Schluessel einer Kachel bzw. eines Objekts. Ohne sie liesse
        // sich nicht ANZEIGEN, was ein Tile hat -- `TILED_TILE_HAS_PROP`
        // beantwortet nur eine Frage, die man schon kennt. Aufgefallen beim
        // Eigenschaften-Kasten des Tilemap-Piloten.
        //
        // SORTIERT: die Ablage ist eine HashMap, ihre Reihenfolge also
        // beliebig und von Lauf zu Lauf verschieden. Eine Liste, die sich
        // bei jedem Auffrischen neu mischt, waere nicht zu bedienen.
        "tiled_tile_prop_keys" | "tiled_object_prop_keys" => {
            let kachel = name.starts_with("tiled_tile");
            let fn_ = if kachel { "TILED_TILE_PROP_KEYS" } else { "TILED_OBJECT_PROP_KEYS" };
            let n = if kachel { 2 } else { 3 };
            if a.len() != n {
                return err(crate::vm::falsche_argumente(fn_, a.len()));
            }
            let m = tiled_h(&a[0], fn_)?;
            let mb = m.borrow();
            let mut keys: Vec<String> = if kachel {
                mb.tile_properties_of(a_int(a, 1, fn_)?)
                    .map(|p| p.keys().cloned().collect()).unwrap_or_default()
            } else {
                get_obj(&mb, a_text(a, 1, fn_)?, a_int(a, 2, fn_)?, fn_)?
                    .properties.keys().cloned().collect()
            };
            keys.sort();
            let mut arr = DhArray::new("string".to_string(), vec![keys.len() as i64],
                                       || Value::str_rc(""));
            for (i, k) in keys.iter().enumerate() { arr.cells.set(i, Value::str_rc(k)); }
            Ok(Value::Array(Rc::new(RefCell::new(arr))))
        }
        "tiled_object_count" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_OBJECT_COUNT")?; let mb = m.borrow();
            let layer = layer_by_name(&mb, a_text(a, 1, "TILED_OBJECT_COUNT")?, "TILED_OBJECT_COUNT")?;
            if layer.kind != "object" {
                return err(format!("TILED_OBJECT_COUNT: Layer '{}' ist kein Object-Layer", layer.name));
            }
            Ok(Value::Int(layer.objects.len() as i64))
        }
        "tiled_object_name" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_OBJECT_NAME")?; let mb = m.borrow();
            Ok(Value::str_rc(&get_obj(&mb, a_text(a, 1, "TILED_OBJECT_NAME")?, a_int(a, 2, "TILED_OBJECT_NAME")?, "TILED_OBJECT_NAME")?.name))
        }
        "tiled_object_type" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_OBJECT_TYPE")?; let mb = m.borrow();
            Ok(Value::str_rc(&get_obj(&mb, a_text(a, 1, "TILED_OBJECT_TYPE")?, a_int(a, 2, "TILED_OBJECT_TYPE")?, "TILED_OBJECT_TYPE")?.type_))
        }
        "tiled_object_x" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_OBJECT_X")?; let mb = m.borrow();
            Ok(Value::Float(get_obj(&mb, a_text(a, 1, "TILED_OBJECT_X")?, a_int(a, 2, "TILED_OBJECT_X")?, "TILED_OBJECT_X")?.x))
        }
        "tiled_object_y" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_OBJECT_Y")?; let mb = m.borrow();
            Ok(Value::Float(get_obj(&mb, a_text(a, 1, "TILED_OBJECT_Y")?, a_int(a, 2, "TILED_OBJECT_Y")?, "TILED_OBJECT_Y")?.y))
        }
        "tiled_object_width" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_OBJECT_WIDTH")?; let mb = m.borrow();
            Ok(Value::Float(get_obj(&mb, a_text(a, 1, "TILED_OBJECT_WIDTH")?, a_int(a, 2, "TILED_OBJECT_WIDTH")?, "TILED_OBJECT_WIDTH")?.width))
        }
        "tiled_object_height" => {
            arity!(3);
            let m = tiled_h(&a[0], "TILED_OBJECT_HEIGHT")?; let mb = m.borrow();
            Ok(Value::Float(get_obj(&mb, a_text(a, 1, "TILED_OBJECT_HEIGHT")?, a_int(a, 2, "TILED_OBJECT_HEIGHT")?, "TILED_OBJECT_HEIGHT")?.height))
        }
        "tiled_object_prop_bool" => {
            arity!(4);
            let m = tiled_h(&a[0], "TILED_OBJECT_PROP_BOOL")?; let mb = m.borrow();
            let o = get_obj(&mb, a_text(a, 1, "TILED_OBJECT_PROP_BOOL")?, a_int(a, 2, "TILED_OBJECT_PROP_BOOL")?, "TILED_OBJECT_PROP_BOOL")?;
            Ok(Value::Bool(o.properties.get(a_text(a, 3, "TILED_OBJECT_PROP_BOOL")?).map(|p| p.as_bool()).unwrap_or(false)))
        }
        "tiled_object_prop_int" => {
            arity!(4);
            let m = tiled_h(&a[0], "TILED_OBJECT_PROP_INT")?; let mb = m.borrow();
            let o = get_obj(&mb, a_text(a, 1, "TILED_OBJECT_PROP_INT")?, a_int(a, 2, "TILED_OBJECT_PROP_INT")?, "TILED_OBJECT_PROP_INT")?;
            Ok(Value::Int(o.properties.get(a_text(a, 3, "TILED_OBJECT_PROP_INT")?).map(|p| p.as_int()).unwrap_or(0)))
        }
        "tiled_object_prop_float" => {
            arity!(4);
            let m = tiled_h(&a[0], "TILED_OBJECT_PROP_FLOAT")?; let mb = m.borrow();
            let o = get_obj(&mb, a_text(a, 1, "TILED_OBJECT_PROP_FLOAT")?, a_int(a, 2, "TILED_OBJECT_PROP_FLOAT")?, "TILED_OBJECT_PROP_FLOAT")?;
            Ok(Value::Float(o.properties.get(a_text(a, 3, "TILED_OBJECT_PROP_FLOAT")?).map(|p| p.as_float()).unwrap_or(0.0)))
        }
        "tiled_object_prop_string" => {
            arity!(4);
            let m = tiled_h(&a[0], "TILED_OBJECT_PROP_STRING")?; let mb = m.borrow();
            let o = get_obj(&mb, a_text(a, 1, "TILED_OBJECT_PROP_STRING")?, a_int(a, 2, "TILED_OBJECT_PROP_STRING")?, "TILED_OBJECT_PROP_STRING")?;
            Ok(Value::str_rc(&o.properties.get(a_text(a, 3, "TILED_OBJECT_PROP_STRING")?).map(|p| p.as_string()).unwrap_or_default()))
        }
        "tiled_tileset_count" => { arity!(1); Ok(Value::Int(tiled_h(&a[0], "TILED_TILESET_COUNT")?.borrow().tilesets.len() as i64)) }
        "tiled_tileset_image" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_TILESET_IMAGE")?; let mb = m.borrow();
            let i = tileset_nr(mb.tilesets.len(), &a[1], "TILED_TILESET_IMAGE")?;
            Ok(Value::str_rc(&mb.tilesets[i].image))
        }
        "tiled_tileset_firstgid" => {
            arity!(2);
            let m = tiled_h(&a[0], "TILED_TILESET_FIRSTGID")?; let mb = m.borrow();
            let i = tileset_nr(mb.tilesets.len(), &a[1], "TILED_TILESET_FIRSTGID")?;
            Ok(Value::Int(mb.tilesets[i].first_gid))
        }

        // --- controller-Modul (CHAR_*) ---
        "char_new" => {
            arity!(4);
            let x = a_num(a, 0, "CHAR_NEW")?;
            let y = a_num(a, 1, "CHAR_NEW")?;
            let w = a_num(a, 2, "CHAR_NEW")?;
            let h = a_num(a, 3, "CHAR_NEW")?;
            if w <= 0.0 || h <= 0.0 {
                return err("CHAR_NEW: w und h muessen > 0 sein".to_string());
            }
            Ok(Value::CharController(Rc::new(RefCell::new(crate::controller::CharController::new(x, y, w, h)))))
        }
        "char_set_pos" => {
            arity!(3);
            let c = char_h(&a[0], "CHAR_SET_POS")?; let mut cc = c.borrow_mut();
            cc.x = a_num(a, 1, "CHAR_SET_POS")?;
            cc.y = a_num(a, 2, "CHAR_SET_POS")?;
            Ok(Value::Nil)
        }
        "char_set_move_speed" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_MOVE_SPEED")?;
            c.borrow_mut().move_speed = crate::argument::nicht_negativ(a_num(a, 1, "CHAR_SET_MOVE_SPEED")?, "CHAR_SET_MOVE_SPEED", "speed")?;
            Ok(Value::Nil)
        }
        "char_set_gravity" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_GRAVITY")?;
            c.borrow_mut().gravity = a_num(a, 1, "CHAR_SET_GRAVITY")?;
            Ok(Value::Nil)
        }
        "char_set_max_fall" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_MAX_FALL")?;
            c.borrow_mut().max_fall = crate::argument::nicht_negativ(a_num(a, 1, "CHAR_SET_MAX_FALL")?, "CHAR_SET_MAX_FALL", "max_vy")?;
            Ok(Value::Nil)
        }
        "char_set_jump_velocity" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_JUMP_VELOCITY")?;
            c.borrow_mut().jump_velocity = a_num(a, 1, "CHAR_SET_JUMP_VELOCITY")?.abs();
            Ok(Value::Nil)
        }
        "char_set_coyote_time" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_COYOTE_TIME")?;
            c.borrow_mut().coyote_max = crate::argument::nicht_negativ(a_int(a, 1, "CHAR_SET_COYOTE_TIME")? as f64, "CHAR_SET_COYOTE_TIME", "frames")?;
            Ok(Value::Nil)
        }
        // Dieselben Fristen in ms (Leitlinie: Dauern in ms, Regel 9 in
        // docs/builtins-namen.md); die alten zaehlen Bilder zu 1/60 s.
        "char_set_coyote_ms" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_COYOTE_MS")?;
            c.borrow_mut().coyote_max = crate::argument::a_ms_f(a, 1, "CHAR_SET_COYOTE_MS")? * 0.06;
            Ok(Value::Nil)
        }
        "char_set_jump_buffer_ms" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_JUMP_BUFFER_MS")?;
            c.borrow_mut().jump_buffer_max = crate::argument::a_ms_f(a, 1, "CHAR_SET_JUMP_BUFFER_MS")? * 0.06;
            Ok(Value::Nil)
        }
        "char_set_jump_buffer" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_JUMP_BUFFER")?;
            c.borrow_mut().jump_buffer_max = crate::argument::nicht_negativ(a_int(a, 1, "CHAR_SET_JUMP_BUFFER")? as f64, "CHAR_SET_JUMP_BUFFER", "frames")?;
            Ok(Value::Nil)
        }
        "char_set_variable_jump" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_VARIABLE_JUMP")?;
            c.borrow_mut().variable_jump = crate::argument::a_schalter(a, 1, "CHAR_SET_VARIABLE_JUMP")?;   // wie jeder Schalter auch 0/1 (Bericht 3, F7)
            Ok(Value::Nil)
        }
        "char_set_variable_jump_cut" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_VARIABLE_JUMP_CUT")?;
            c.borrow_mut().variable_jump_cut = crate::argument::bereich(a_num(a, 1, "CHAR_SET_VARIABLE_JUMP_CUT")?, 0.0, 1.0, "CHAR_SET_VARIABLE_JUMP_CUT", "factor")?;
            Ok(Value::Nil)
        }
        "char_set_input" => {
            arity!(4);
            let c = char_h(&a[0], "CHAR_SET_INPUT")?;
            let ax = a_int(a, 1, "CHAR_SET_INPUT")?;
            let jp = crate::argument::a_schalter(a, 2, "CHAR_SET_INPUT")?;
            let jh = crate::argument::a_schalter(a, 3, "CHAR_SET_INPUT")?;
            c.borrow_mut().set_input(ax, jp, jh);
            Ok(Value::Nil)
        }
        "char_update" => {
            // Optional dt in Sekunden (wie DELTA); ohne ein Schritt je Bild.
            // Ein dt ueber 0.1 s wird geteilt, damit ein Ruckler die Figur
            // nicht durch duenne Boeden traegt (wie PHYS*_STEP).
            if a.len() != 3 && a.len() != 4 {
                return Err(format!("CHAR_UPDATE: erwartet 3 bis 4 Argumente, erhalten {}", a.len()));
            }
            let c = char_h(&a[0], "CHAR_UPDATE")?;
            let m = tiled_h(&a[1], "CHAR_UPDATE")?; let mb = m.borrow();
            let li = tile_layer_idx(&mb, a_int(a, 2, "CHAR_UPDATE")?, "CHAR_UPDATE")?;
            if a.len() == 4 {
                let dt = bild_schritt_s(&a[3], "CHAR_UPDATE")?;
                let mut rest = dt * 60.0;
                while rest > 1e-9 {
                    let s = rest.min(6.0);
                    c.borrow_mut().update(&mb, &mb.layers[li], s);
                    rest -= s;
                }
            } else {
                c.borrow_mut().update(&mb, &mb.layers[li], 1.0);
            }
            Ok(Value::Nil)
        }
        "char_x" => { arity!(1); Ok(Value::Float(char_h(&a[0], "CHAR_X")?.borrow().x)) }
        "char_y" => { arity!(1); Ok(Value::Float(char_h(&a[0], "CHAR_Y")?.borrow().y)) }
        "char_w" => { arity!(1); Ok(Value::Float(char_h(&a[0], "CHAR_W")?.borrow().w)) }
        "char_h" => { arity!(1); Ok(Value::Float(char_h(&a[0], "CHAR_H")?.borrow().h)) }
        "char_vx" => { arity!(1); Ok(Value::Float(char_h(&a[0], "CHAR_VX")?.borrow().vx)) }
        "char_vy" => { arity!(1); Ok(Value::Float(char_h(&a[0], "CHAR_VY")?.borrow().vy)) }
        "char_on_ground" => { arity!(1); Ok(Value::Bool(char_h(&a[0], "CHAR_ON_GROUND")?.borrow().on_ground)) }
        "char_on_wall_left" => { arity!(1); Ok(Value::Bool(char_h(&a[0], "CHAR_ON_WALL_LEFT")?.borrow().on_wall_left)) }
        "char_on_wall_right" => { arity!(1); Ok(Value::Bool(char_h(&a[0], "CHAR_ON_WALL_RIGHT")?.borrow().on_wall_right)) }
        "char_facing" => { arity!(1); Ok(Value::Int(char_h(&a[0], "CHAR_FACING")?.borrow().facing)) }
        "char_set_vx" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_VX")?;
            let v = a_num(a, 1, "CHAR_SET_VX")?;
            c.borrow_mut().stossen(v);
            Ok(Value::Nil)
        }
        "char_set_vy" => {
            arity!(2);
            let c = char_h(&a[0], "CHAR_SET_VY")?;
            c.borrow_mut().vy = a_num(a, 1, "CHAR_SET_VY")?;
            Ok(Value::Nil)
        }

        // --- tile_collide-Modul (TILE_*) ---
        "tile_sweep_x" | "tile_sweep_y" => {
            arity!(7);
            let axis = if name == "tile_sweep_x" { 0 } else { 1 };
            let fname = if axis == 0 { "TILE_SWEEP_X" } else { "TILE_SWEEP_Y" };
            let m = tiled_h(&a[0], fname)?; let mb = m.borrow();
            let li = tile_layer_idx(&mb, a_int(a, 1, fname)?, fname)?;
            let x = a_num(a, 2, fname)?;
            let y = a_num(a, 3, fname)?;
            let w = a_num(a, 4, fname)?;
            let h = a_num(a, 5, fname)?;
            let d = a_num(a, 6, fname)?;
            if w <= 0.0 || h <= 0.0 {
                return err(format!("{}: w und h muessen > 0 sein", fname));
            }
            let (np, hit) = mb.sweep_axis(&mb.layers[li], x, y, w, h, d, axis);
            Ok(Value::Tuple(Rc::new(vec![Value::Float(np), Value::Bool(hit)])))
        }
        "tile_is_solid" => {
            arity!(4);
            let m = tiled_h(&a[0], "TILE_IS_SOLID")?; let mb = m.borrow();
            let li = tile_layer_idx(&mb, a_int(a, 1, "TILE_IS_SOLID")?, "TILE_IS_SOLID")?;
            let tx = a_int(a, 2, "TILE_IS_SOLID")?;
            let ty = a_int(a, 3, "TILE_IS_SOLID")?;
            Ok(Value::Bool(mb.tile_is_solid_at(&mb.layers[li], tx, ty)))
        }
        "tile_at_pixel" => {
            arity!(4);
            let m = tiled_h(&a[0], "TILE_AT_PIXEL")?; let mb = m.borrow();
            let li = tile_layer_idx(&mb, a_int(a, 1, "TILE_AT_PIXEL")?, "TILE_AT_PIXEL")?;
            let px = a_num(a, 2, "TILE_AT_PIXEL")?;
            let py = a_num(a, 3, "TILE_AT_PIXEL")?;
            let (tw, th) = (mb.tile_w, mb.tile_h);
            if tw <= 0 || th <= 0 {
                Ok(Value::Int(0))
            } else {
                let tx = (px / tw as f64).floor() as i64;
                let ty = (py / th as f64).floor() as i64;
                let layer = &mb.layers[li];
                let g = if tx < 0 || ty < 0 || tx >= layer.width || ty >= layer.height {
                    0
                } else {
                    layer.tiles[(ty * layer.width + tx) as usize]
                };
                Ok(Value::Int(g))
            }
        }

        // --- regex-Modul (REGEX_*) ---
        "regex_match" => {
            arity!(2);
            let pat = format!("^(?:{})$", a_text(a, 1, "REGEX_MATCH")?);
            Ok(Value::Bool(regex_muster(&pat, "REGEX_MATCH", a_text(a, 1, "REGEX_MATCH")?)?.is_match(a_text(a, 0, "REGEX_MATCH")?)))
        }
        "regex_test" => {
            arity!(2);
            Ok(Value::Bool(regex_compile(a_text(a, 1, "REGEX_TEST")?, "REGEX_TEST")?
                .is_match(a_text(a, 0, "REGEX_TEST")?)))
        }
        "regex_find" => {
            arity!(2);
            let re = regex_compile(a_text(a, 1, "REGEX_FIND")?, "REGEX_FIND")?;
            let t = a_text(a, 0, "REGEX_FIND")?;
            Ok(Value::str_rc(re.find(t).map(|m| m.as_str()).unwrap_or("")))
        }
        "regex_find_all" => {
            arity!(2);
            let re = regex_compile(a_text(a, 1, "REGEX_FIND_ALL")?, "REGEX_FIND_ALL")?;
            let t = a_text(a, 0, "REGEX_FIND_ALL")?;
            let mut flat: Vec<String> = Vec::new();
            if re.captures_len() > 1 {
                // mind. eine Capture-Gruppe -> Gruppe 1 (wie Python findall)
                for cap in re.captures_iter(t) {
                    flat.push(cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string());
                }
            } else {
                for m in re.find_iter(t) { flat.push(m.as_str().to_string()); }
            }
            Ok(new_str_array(flat))
        }
        "regex_replace" => {
            arity!(3);
            let re = regex_compile(a_text(a, 1, "REGEX_REPLACE")?, "REGEX_REPLACE")?;
            let t = a_text(a, 0, "REGEX_REPLACE")?;
            let rep = translate_repl(a_text(a, 2, "REGEX_REPLACE")?);
            Ok(Value::str_rc(re.replace_all(t, rep.as_str()).as_ref()))
        }
        "regex_replace_once" => {
            arity!(3);
            let re = regex_compile(a_text(a, 1, "REGEX_REPLACE_ONCE")?, "REGEX_REPLACE_ONCE")?;
            let t = a_text(a, 0, "REGEX_REPLACE_ONCE")?;
            let rep = translate_repl(a_text(a, 2, "REGEX_REPLACE_ONCE")?);
            Ok(Value::str_rc(re.replace(t, rep.as_str()).as_ref()))
        }
        // Wo steht der Treffer? REGEX_FIND sagt nur WAS -- wer ihn im Text
        // markieren will, suchte bisher mit INSTR nach dem gefundenen Text und
        // traf damit das erste Vorkommen, nicht den Treffer (`\bhp\b` fand
        // das `hp` in `hpmax`, wenn es davor stand). Zaehlung in ZEICHEN wie
        // INSTR/MID$, ab 0; `ab` sucht ab diesem Zeichen weiter, sieht aber
        // davor stehende Zeichen noch (`find_at`) -- sonst hielte `\b` jeden
        // Suchbeginn fuer eine Wortgrenze.
        "regex_find_pos" => {
            if a.len() < 2 || a.len() > 3 {
                return err(crate::vm::falsche_argumente("REGEX_FIND_POS", a.len()));
            }
            let t = a_text(a, 0, "REGEX_FIND_POS")?;
            let re = regex_compile(a_text(a, 1, "REGEX_FIND_POS")?, "REGEX_FIND_POS")?;
            let ab = if a.len() == 3 { a_int(a, 2, "REGEX_FIND_POS")? } else { 0 };
            text_anmelden(&a[0]);
            let keins = || -> R { Ok(Value::Tuple(Rc::new(vec![Value::Int(-1), Value::Int(0)]))) };
            if ab < 0 { return keins(); }
            let byte_ab = match zeichen_stelle_genau(t, ab as usize) {
                Some(b) => b,
                None => return keins(),
            };
            match re.find_at(t, byte_ab) {
                Some(m) => {
                    let start = zeichen_vor(t, m.start(), || zeichen_zahl(&t[..m.start()])) as i64;
                    let laenge = zeichen_zahl(m.as_str()) as i64;
                    Ok(Value::Tuple(Rc::new(vec![Value::Int(start), Value::Int(laenge)])))
                }
                None => keins(),
            }
        }
        // Text als Muster, das nur sich selbst trifft -- fuer eine Suche, die
        // wahlweise woertlich oder als Ausdruck laeuft und dafuer EINEN Weg
        // nehmen will.
        "regex_escape$" => {
            arity!(1);
            Ok(Value::str_rc(regex::escape(a_text(a, 0, "REGEX_ESCAPE$")?)))
        }
        "regex_split" => {
            arity!(2);
            let re = regex_compile(a_text(a, 1, "REGEX_SPLIT")?, "REGEX_SPLIT")?;
            let t = a_text(a, 0, "REGEX_SPLIT")?;
            Ok(new_str_array(re.split(t).map(|s| s.to_string()).collect()))
        }

        _ => err(format!("__UNKNOWN_BUILTIN__:{}", name)),
    }
}

fn ecs_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<crate::ecs::World>>, String> {
    match v { Value::Ecs(w) => Ok(w), _ => Err(crate::argument::erwartet(fn_, "ECS_WORLD", None, v)) }
}
fn ecs_set(w: &Value, ent: &Value, name: &Value, value: Value, fn_: &str) -> R {
    let ent = need_int(ent, fn_)?;
    let name = need_str(name, fn_)?.to_string();
    ecs_h(w, fn_)?.borrow_mut().set(&name, ent, value, fn_)?;
    Ok(Value::Nil)
}
fn ecs_get_v(a: &[Value], fn_: &str) -> R {
    ecs_h(&a[0], fn_)?.borrow().get(a_int(a, 1, fn_)?, a_text(a, 2, fn_)?, fn_)
}
fn ecs_or(a: &[Value], fn_: &str) -> Result<Option<Value>, String> {
    Ok(ecs_h(&a[0], fn_)?.borrow().get_or(a_int(a, 1, fn_)?, a_text(a, 2, fn_)?))
}
fn int_array(values: Vec<i64>) -> Value {
    let n = values.len() as i64;
    let mut arr = DhArray::new("integer".to_string(), vec![n], || Value::Int(0));
    for (i, v) in values.into_iter().enumerate() { arr.cells.set(i, Value::Int(v)); }
    Value::Array(Rc::new(RefCell::new(arr)))
}

// ===================== Perlin-Noise (Ken Perlin "Improved Noise") =====================
// Deterministische 256er-Permutation -> NOISE/FBM sind reproduzierbar (gleiche
// Eingabe = gleicher Wert, ohne Seed-State). Rueckgabe ~[-1, 1].
const PERLIN_PERM: [u8; 256] = [
    151,160,137,91,90,15,131,13,201,95,96,53,194,233,7,225,140,36,103,30,69,142,
    8,99,37,240,21,10,23,190,6,148,247,120,234,75,0,26,197,62,94,252,219,203,117,
    35,11,32,57,177,33,88,237,149,56,87,174,20,125,136,171,168,68,175,74,165,71,
    134,139,48,27,166,77,146,158,231,83,111,229,122,60,211,133,230,220,105,92,41,
    55,46,245,40,244,102,143,54,65,25,63,161,1,216,80,73,209,76,132,187,208,89,18,
    169,200,196,135,130,116,188,159,86,164,100,109,198,173,186,3,64,52,217,226,
    250,124,123,5,202,38,147,118,126,255,82,85,212,207,206,59,227,47,16,58,17,182,
    189,28,42,223,183,170,213,119,248,152,2,44,154,163,70,221,153,101,155,167,43,
    172,9,129,22,39,253,19,98,108,110,79,113,224,232,178,185,112,104,218,246,97,
    228,251,34,242,193,238,210,144,12,191,179,162,241,81,51,145,235,249,14,239,
    107,49,192,214,31,181,199,106,157,184,84,204,176,115,121,50,45,127,4,150,254,
    138,236,205,93,222,114,67,29,24,72,243,141,128,195,78,66,215,61,156,180,
];
fn perlin_fade(t: f64) -> f64 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }
fn perlin_grad(hash: usize, x: f64, y: f64, z: f64) -> f64 {
    let h = hash & 15;
    let u = if h < 8 { x } else { y };
    let v = if h < 4 { y } else if h == 12 || h == 14 { x } else { z };
    (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
}
fn perlin3(x: f64, y: f64, z: f64) -> f64 {
    let p = |i: usize| PERLIN_PERM[i & 255] as usize;
    let lerp = |t: f64, a: f64, b: f64| a + t * (b - a);
    let (xi, yi, zi) = (x.floor() as i64 as usize, y.floor() as i64 as usize, z.floor() as i64 as usize);
    let (xf, yf, zf) = (x - x.floor(), y - y.floor(), z - z.floor());
    let (u, v, w) = (perlin_fade(xf), perlin_fade(yf), perlin_fade(zf));
    let aa = p(p(p(xi) + yi) + zi);
    let ab = p(p(p(xi) + yi + 1) + zi);
    let ba = p(p(p(xi + 1) + yi) + zi);
    let bb = p(p(p(xi + 1) + yi + 1) + zi);
    let aa1 = p(p(p(xi) + yi) + zi + 1);
    let ab1 = p(p(p(xi) + yi + 1) + zi + 1);
    let ba1 = p(p(p(xi + 1) + yi) + zi + 1);
    let bb1 = p(p(p(xi + 1) + yi + 1) + zi + 1);
    let x1 = lerp(u, perlin_grad(aa, xf, yf, zf), perlin_grad(ba, xf - 1.0, yf, zf));
    let x2 = lerp(u, perlin_grad(ab, xf, yf - 1.0, zf), perlin_grad(bb, xf - 1.0, yf - 1.0, zf));
    let y1 = lerp(v, x1, x2);
    let x3 = lerp(u, perlin_grad(aa1, xf, yf, zf - 1.0), perlin_grad(ba1, xf - 1.0, yf, zf - 1.0));
    let x4 = lerp(u, perlin_grad(ab1, xf, yf - 1.0, zf - 1.0), perlin_grad(bb1, xf - 1.0, yf - 1.0, zf - 1.0));
    let y2 = lerp(v, x3, x4);
    lerp(w, y1, y2)
}
fn fbm3(x: f64, y: f64, z: f64, octaves: i64) -> f64 {
    let (mut freq, mut amp, mut sum, mut norm) = (1.0, 1.0, 0.0, 0.0);
    for _ in 0..octaves {
        sum += amp * perlin3(x * freq, y * freq, z * freq);
        norm += amp;
        freq *= 2.0;
        amp *= 0.5;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

// ===================== Encoding / Hash =====================
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub(crate) fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32);
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { B64[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[(n & 63) as usize] as char } else { '=' });
    }
    out
}
pub(crate) fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    let val = |c: u8| -> Result<u32, String> {
        match c {
            b'A'..=b'Z' => Ok((c - b'A') as u32),
            b'a'..=b'z' => Ok((c - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((c - b'0' + 52) as u32),
            b'+' => Ok(62), b'/' => Ok(63),
            _ => Err("BASE64_DECODE: ungueltiges Zeichen".to_string()),
        }
    };
    let clean: Vec<u8> = s.bytes().filter(|&c| !c.is_ascii_whitespace()).collect();
    let body: Vec<u8> = clean.iter().copied().filter(|&c| c != b'=').collect();
    let mut out = Vec::with_capacity(body.len() / 4 * 3);
    for chunk in body.chunks(4) {
        if chunk.len() == 1 { return Err("BASE64_DECODE: ungueltige Laenge".to_string()); }
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() { n |= val(c)? << (18 - 6 * i); }
        out.push((n >> 16) as u8);
        if chunk.len() >= 3 { out.push((n >> 8) as u8); }
        if chunk.len() >= 4 { out.push(n as u8); }
    }
    Ok(out)
}
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
fn fnv1a64(data: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn psys<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<ParticleSys>>, String> {
    match v { Value::Particles(p) => Ok(p), _ => Err(crate::argument::erwartet(fn_, "PARTICLE_SYSTEM", None, v)) }
}

pub(crate) fn chart_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<crate::chart::ChartObj>>, String> {
    match v { Value::Chart(c) => Ok(c), _ => Err(crate::argument::erwartet(fn_, "CHART", None, v)) }
}

pub(crate) fn rng_uniform(a: f64, b: f64) -> f64 {
    let r = (next_rand() >> 11) as f64 / (1u64 << 53) as f64;
    a + (b - a) * r
}
fn rng_randint(a: i32, b: i32) -> i32 {
    if b <= a { return a; }
    let span = (b - a + 1) as u64;
    a + (next_rand() % span) as i32
}

fn astar_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<crate::astar::AStarGrid>>, String> {
    match v { Value::AStar(g) => Ok(g), _ => Err(crate::argument::erwartet(fn_, "ASTAR_GRID", None, v)) }
}

fn broad_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<crate::physics::BroadPhase>>, String> {
    match v { Value::PhysicsBroad(b) => Ok(b), _ => Err(crate::argument::erwartet(fn_, "PHYSICS_BROAD", None, v)) }
}

#[cfg(feature = "physik")]
fn phys3d_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<crate::physics3d::Phys3dWorld>>, String> {
    match v { Value::Phys3d(w) => Ok(w), _ => Err(crate::argument::erwartet(fn_, "PHYS_WORLD", None, v)) }
}

#[cfg(feature = "physik")]
fn phys2d_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<crate::physics2d::Phys2dWorld>>, String> {
    match v { Value::Phys2d(w) => Ok(w), _ => Err(crate::argument::erwartet(fn_, "PHYS2D_WORLD", None, v)) }
}

/// Wie `phys2d_koerper`: eine Koerpernummer, die es nicht gibt, ist ein
/// Fehler. Bis 2026.53 lieferte physics3d dafuer still (0, 0, 0) und
/// schluckte SET_POS/SET_VEL/APPLY_IMPULSE.
#[cfg(feature = "physik")]
fn phys3d_koerper(w: &crate::physics3d::Phys3dWorld, v: &Value, fn_: &str) -> Result<i64, String> {
    let idx = need_int(v, fn_)?;
    if w.gibt_es(idx) { return Ok(idx); }
    Err(koerper_fehlt(fn_, idx, w.je_angelegt(idx), "PHYS3D_BODY_FREE"))
}

/// Die Nummer eines Koerpers, den es gibt -- sonst eine Meldung statt der
/// stillen Lage (0, 0), die ein entfernter Koerper frueher lieferte.
#[cfg(feature = "physik")]
fn phys2d_koerper(w: &crate::physics2d::Phys2dWorld, v: &Value, fn_: &str) -> Result<i64, String> {
    let idx = need_int(v, fn_)?;
    if w.gibt_es(idx) { return Ok(idx); }
    Err(koerper_fehlt(fn_, idx, w.je_angelegt(idx), "PHYS2D_BODY_FREE"))
}

/// Ein Koerper, den es nicht (mehr) gibt -- nach der Handle-Regel getrennt:
/// entfernt („wurde mit … entfernt“) oder nie angelegt („gibt es in dieser
/// Welt nicht“, wie PHYS2D_BODY_FREE einer fremden Nummer). Bis 2026.54 ein
/// Satz fuer beides und ein dritter beim Entfernen (Bericht 3, D12).
#[cfg(feature = "physik")]
fn koerper_fehlt(fn_: &str, idx: i64, angelegt: bool, frei: &str) -> String {
    if angelegt {
        format!("{}: der Koerper {} wurde mit {} entfernt", fn_, idx, frei)
    } else {
        format!("{}: einen Koerper {} gibt es in dieser Welt nicht", fn_, idx)
    }
}

fn astar_xy(g: &crate::astar::AStarGrid, x: &Value, y: &Value, fn_: &str) -> Result<(), String> {
    let (xi, yi) = (need_int(x, fn_)?, need_int(y, fn_)?);
    if !g.in_bounds(xi as i32, yi as i32) {
        return Err(format!("{}: ({}, {}) ausserhalb des Grids [{}x{}]", fn_, xi, yi, g.w, g.h));
    }
    Ok(())
}

fn save_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<SaveHandle>>, String> {
    match v { Value::Save(s) => Ok(s), _ => Err(format!("{}: erwartet SAVE_HANDLE (aus SAVE_NEW/SAVE_LOAD)", fn_)) }
}

fn val_to_json(v: &Value) -> serde_json::Value {
    match v {
        Value::Int(i) => serde_json::Value::from(*i),
        Value::Float(f) => serde_json::json!(f),
        Value::Str(s) => serde_json::Value::String(s.to_string()),
        Value::Bool(b) => serde_json::Value::Bool(*b),
        Value::Json(j) => j.borrow().clone(),
        _ => serde_json::Value::Null,
    }
}

fn json_to_val(j: &serde_json::Value) -> Value {
    match j {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() { Value::Int(i) } else { Value::Float(n.as_f64().unwrap_or(0.0)) }
        }
        serde_json::Value::String(s) => Value::str_rc(s),
        other => Value::Json(Rc::new(RefCell::new(other.clone()))),
    }
}

fn save_load(path: &str) -> R {
    // Wie jede gelesene Textdatei (text_lesen): eine BOM vorn bricht das
    // JSON nicht mehr (ein Spielstand, den ein Editor mit BOM speicherte).
    let text = text_lesen(path, None, "SAVE_LOAD")?;
    let raw: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("SAVE_LOAD: '{}': {}", path, json_fehler_text(&e)))?;
    let obj = raw.as_object().ok_or("SAVE_LOAD: Save-Datei muss ein JSON-Objekt sein")?;
    let version = obj.get("_version").and_then(|v| v.as_i64()).unwrap_or(1);
    let mut data = Vec::new();
    if let Some(d) = obj.get("data").and_then(|v| v.as_object()) {
        for (k, v) in d { data.push((k.clone(), json_to_val(v))); }
    }
    Ok(Value::Save(Rc::new(RefCell::new(SaveHandle { version, data }))))
}

fn json_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<serde_json::Value>>, String> {
    match v { Value::Json(j) => Ok(j), _ => Err(format!("{}: erwartet ein JSON_HANDLE (aus JSON_PARSE), erhalten {}", fn_, v.type_name())) }
}

/// Navigiert den Pfad ("user.name" / "items.0"); Fehler wenn nicht gefunden.
fn json_resolve<'a>(root: &'a serde_json::Value, path: &str, fn_: &str) -> Result<&'a serde_json::Value, String> {
    json_try_resolve(root, path).ok_or_else(|| crate::argument::pfad_fehlt(fn_, path, "JSON_HAS"))
}

/// Die Segmente eines Pfads: getrennt an `.`, aber `\.` ist ein Punkt IM
/// Schluessel und `\\` ein Rueckstrich (JSON_KEY$ schreibt einen Schluessel
/// so). Ohne das war ein Schluessel mit Punkt weder les- noch schreibbar --
/// der Garn-Vorrat in Glutfaden hat welche ("unknown::unknown::Farbe 1.5").
/// Ein Rueckstrich vor etwas anderem bleibt stehen, wie er ist.
pub(crate) fn json_segmente(path: &str) -> Vec<String> {
    let mut teile = vec![String::new()];
    let mut it = path.chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some(n @ ('.' | '\\')) => teile.last_mut().unwrap().push(n),
                Some(n) => { let s = teile.last_mut().unwrap(); s.push('\\'); s.push(n); }
                None => teile.last_mut().unwrap().push('\\'),
            },
            '.' => teile.push(String::new()),
            _ => teile.last_mut().unwrap().push(c),
        }
    }
    teile
}

/// Ein Schluessel als Pfad-Segment: Punkt und Rueckstrich geschuetzt (JSON_KEY$).
pub(crate) fn json_schluessel_segment(name: &str) -> String {
    name.replace('\\', "\\\\").replace('.', "\\.")
}

fn json_try_resolve<'a>(root: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    if path.is_empty() { return Some(root); }
    let mut cur = root;
    for part in json_segmente(path) {
        match cur {
            serde_json::Value::Array(arr) => {
                let idx: usize = part.parse().ok()?;
                cur = arr.get(idx)?;
            }
            serde_json::Value::Object(obj) => { cur = obj.get(&part)?; }
            _ => return None,
        }
    }
    Some(cur)
}

/// Wo Programme die Daten ihres Benutzers ablegen (DIR_USER_DATA$): Windows
/// %APPDATA%, macOS ~/Library/Application Support, sonst $XDG_DATA_HOME
/// bzw. ~/.local/share. `None`, wenn die Umgebung keinen nennt.
pub(crate) fn benutzer_datenordner() -> Option<std::path::PathBuf> {
    let env = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    if cfg!(windows) {
        return env("APPDATA");
    }
    if cfg!(target_os = "macos") {
        return env("HOME").map(|h| h.join("Library").join("Application Support"));
    }
    env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local").join("share")))
}

/// Passt `name` auf das Muster? Erlaubt sind `*` (beliebig viele Zeichen,
/// auch keine) und `?` (genau eines).
///
/// **Immer ohne Ruecksicht auf Gross-/Kleinschreibung.** Windows unterscheidet
/// bei Dateinamen nicht, Linux schon -- waere das Muster hier
/// plattformabhaengig, liefe dasselbe Programm auf zwei Rechnern
/// unterschiedlich. Und die Sprache selbst ignoriert Gross-/Kleinschreibung
/// ohnehin ueberall sonst.
///
/// Iterativ mit Rueckfallpunkt statt Rekursion: `*` in einem langen Namen
/// laesst eine naive rekursive Fassung exponentiell laufen
/// (`aaaaaaaaaaaaaaaaaaaa` gegen `*a*a*a*a*a*a*a*b`).
pub fn passt_muster(name: &str, muster: &str) -> bool {
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let m: Vec<char> = muster.to_lowercase().chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    // Wo im Muster stand der letzte Stern, und wo im Namen wurde er zuletzt
    // angesetzt? Damit kann ein Fehlschlag ihn ein Zeichen weiterschieben.
    let (mut stern, mut merk) = (usize::MAX, 0usize);
    while i < n.len() {
        if j < m.len() && (m[j] == '?' || m[j] == n[i]) {
            i += 1; j += 1;
        } else if j < m.len() && m[j] == '*' {
            stern = j; merk = i; j += 1;
        } else if stern != usize::MAX {
            j = stern + 1; merk += 1; i = merk;
        } else {
            return false;
        }
    }
    while j < m.len() && m[j] == '*' { j += 1; }
    j == m.len()
}

/// Die Eintraege eines Verzeichnisses, sortiert und ggf. gefiltert.
/// Was `DIR_LIST` liefert (viertes Argument).
const LISTEN_ARTEN: &crate::argument::Woerter = &[
    ("all", &["", "alles"]),
    ("files", &["dateien"]),
    ("dirs", &["ordner", "folders"]),
    ("marked", &["markiert", "gekennzeichnet"]),
];

/// Ist der Eintrag ein Ordner? Aus dem Verzeichniseintrag selbst (unter
/// Windows ohne weiteren Systemaufruf); nur ein Link wird nachgefragt.
fn eintrag_ist_ordner(e: &std::fs::DirEntry) -> bool {
    match e.file_type() {
        Ok(t) if t.is_symlink() => e.path().is_dir(),
        Ok(t) => t.is_dir(),
        Err(_) => e.path().is_dir(),
    }
}

/// Ein Name in die Liste, je nach Art (`all`, `files`, `dirs`, `marked`).
fn nach_art(name: String, ordner: bool, art: &str) -> Option<String> {
    match (art, ordner) {
        ("files", true) | ("dirs", false) => None,
        ("marked", true) => Some(name + "/"),
        _ => Some(name),
    }
}

fn verzeichnis_lesen(pfad: &str, muster: Option<&str>, art: &str, fn_: &str)
    -> Result<Vec<String>, String>
{
    let rd = std::fs::read_dir(pfad).map_err(|e| format!("{}: {}: {}", fn_, pfad, e))?;
    let mut namen: Vec<String> = Vec::new();
    for e in rd {
        let e = e.map_err(|e| format!("{}: {}", fn_, e))?;
        let name = e.file_name().to_string_lossy().into_owned();
        if muster.map(|m| passt_muster(&name, m)).unwrap_or(true) {
            let ordner = art != "all" && eintrag_ist_ordner(&e);
            namen.extend(nach_art(name, ordner, art));
        }
    }
    namen.sort();   // OS-Reihenfolge ist undefiniert -> deterministisch sortieren
    Ok(namen)
}

/// Rekursiv alle DATEIEN unterhalb von `wurzel` sammeln, als Pfade relativ
/// zu ihr.
///
/// Immer mit `/` als Trenner, auch unter Windows: ein Programm, das die Liste
/// weiterverarbeitet oder speichert, soll auf beiden Systemen dieselben
/// Zeichenketten sehen. `PATHJOIN` macht es genauso.
///
/// Fuer ganze Laufwerke (Bildzwilling, Befund 7): nur die Wurzel muss sich
/// lesen lassen -- ein gesperrter Unterordner (`System Volume Information`,
/// fremde Profile) wird uebersprungen statt die ganze Liste abzubrechen.
/// Links und Junctions werden nicht betreten (`Application Data` zeigt
/// zurueck nach `AppData\Roaming`: Kreise und Doppelte); ein Link auf
/// eine Datei zaehlt als Datei.
fn baum_lesen(wurzel: &std::path::Path, unter: &str, muster: Option<&str>, art: &str,
              raus: &mut Vec<String>, fn_: &str) -> Result<(), String>
{
    let hier = if unter.is_empty() { wurzel.to_path_buf() } else { wurzel.join(unter) };
    let rd = match std::fs::read_dir(&hier) {
        Ok(rd) => rd,
        Err(_) if !unter.is_empty() => return Ok(()),
        Err(e) => return Err(format!("{}: {}: {}", fn_, hier.display(), e)),
    };
    // (Name, Ordner, betreten)
    let mut eintraege: Vec<(String, bool, bool)> = Vec::new();
    for e in rd {
        let Ok(e) = e else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        let (ordner, betreten) = match e.file_type() {
            Ok(t) if t.is_symlink() => (e.path().is_dir(), false),
            Ok(t) => (t.is_dir(), t.is_dir()),
            Err(_) => (e.path().is_dir(), false),
        };
        eintraege.push((name, ordner, betreten));
    }
    eintraege.sort();
    for (name, ordner, betreten) in eintraege {
        let rel = if unter.is_empty() { name.clone() } else { format!("{}/{}", unter, name) };
        // Das Muster gilt fuer den NAMEN, nicht den ganzen Pfad -- `*.csv`
        // soll auch tief unten treffen.
        if muster.map(|m| passt_muster(&name, m)).unwrap_or(true) {
            raus.extend(nach_art(rel.clone(), ordner, art));
        }
        if betreten {
            baum_lesen(wurzel, &rel, muster, art, raus, fn_)?;
        }
    }
    Ok(())
}

fn xml_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a std::rc::Rc<crate::xml::Knoten>, String> {
    match v { Value::Xml(k) => Ok(k),
              _ => Err(format!("{}: erwartet ein XML_HANDLE (aus XML_PARSE/XML_LOAD/XML_FIND)", fn_)) }
}

/// Einem Pfad folgen -- mit einer Meldung, die den Pfad nennt.
fn xml_folge(k: &std::rc::Rc<crate::xml::Knoten>, pfad: &str, fn_: &str)
    -> Result<std::rc::Rc<crate::xml::Knoten>, String>
{
    crate::xml::folge(k, pfad).ok_or_else(|| format!(
        "{}: '{}' gibt es unter <{}> nicht -- mit XML_HAS vorher fragen", fn_, pfad, k.name))
}

/// Paare aus `ini::lesen` in eine `MAP OF STRING` umsetzen.
fn ini_map(paare: Vec<(String, String)>) -> Value {
    let mut m = DhMap::new("string".to_string());
    for (k, v) in paare { m.put(k, Value::str_rc(&v)); }
    Value::Map(Rc::new(RefCell::new(m)))
}

/// Und zurueck -- in der Reihenfolge, in der die Eintraege in der Map stehen.
///
/// Werte anderer Art (eine `MAP OF INTEGER`) werden mit `fmt`
/// geschrieben, statt abgelehnt zu werden: eine INI-Datei kennt ohnehin nur
/// Text, und wer seine Zahlen in einer Zahlen-Map haelt, soll sie speichern
/// koennen.
fn ini_paare(v: &Value, fn_: &str) -> Result<Vec<(String, String)>, String> {
    let Value::Map(m) = v else {
        return Err(format!("{}: erwartet eine MAP (INI ist eine MAP OF STRING mit Punkt-Schluesseln)", fn_));
    };
    Ok(m.borrow().entries().iter()
        .map(|(k, w)| (k.clone(), match w {
            Value::Str(s) => s.to_string(),
            andere => andere.fmt(),
        }))
        .collect())
}

/// Eine Textdatei lesen -- mit der angegebenen Kodierung, sonst UTF-8.
///
/// Ein fuehrendes BOM faellt immer weg: Excel schreibt es, und sonst hiesse
/// die erste Spalte fuer immer BOM+"Name".
pub fn text_lesen(pfad: &str, kodierung: Option<&str>, fn_: &str) -> Result<String, String> {
    let k = match kodierung {
        Some(n) => crate::kodierung::aus_name(n, fn_)?,
        None => crate::kodierung::Kodierung::Utf8,
    };
    let bytes = datei_lesen(pfad, fn_)?;
    Ok(crate::kodierung::ohne_bom(crate::kodierung::dekodieren(&bytes, k, fn_, pfad)?))
}

/// Text in eine Datei schreiben -- mit der angegebenen Kodierung, sonst UTF-8.
fn text_schreiben(pfad: &str, text: &str, kodierung: Option<&str>, fn_: &str,
                  anhaengen: bool) -> Result<(), String> {
    let k = match kodierung {
        Some(n) => crate::kodierung::aus_name(n, fn_)?,
        None => crate::kodierung::Kodierung::Utf8,
    };
    let mut bytes = crate::kodierung::kodieren(text, k, fn_)?;
    // utf8bom: nur vor eine leere Datei -- beim Anhaengen an eine volle
    // stuende es sonst mitten im Text.
    let bom = crate::kodierung::bom_vorn(k);
    let leer = !anhaengen || std::fs::metadata(pfad).map(|m| m.len() == 0).unwrap_or(true);
    if !bom.is_empty() && leer {
        bytes.splice(0..0, bom.iter().copied());
    }
    if anhaengen {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().append(true).create(true).open(pfad)
            .map_err(|e| format!("{}: {}: {}", fn_, pfad, e))?;
        f.write_all(&bytes).map_err(|e| format!("{}: {}: {}", fn_, pfad, e))
    } else {
        std::fs::write(pfad, &bytes).map_err(|e| format!("{}: {}: {}", fn_, pfad, e))
    }
}

/// Ein JSON-Handle aus einem serde-Wert bauen.
fn json_wert(v: serde_json::Value) -> Value {
    Value::Json(Rc::new(RefCell::new(v)))
}

/// Navigiert zum ELTERNknoten des Pfades und liefert ihn zusammen mit dem
/// letzten Segment -- die Stelle, an die geschrieben wird.
///
/// **Fehlende Zwischenstufen entstehen als Objekt.** Ohne das waere
/// `JSON_SET_STRING(h, "kunde.name", "Anna")` auf einem frischen Dokument
/// nicht ein Aufruf, sondern drei (Objekt anlegen, einhaengen, setzen) -- und
/// genau dieser eine Aufruf ist der Grund, warum es die Funktion gibt.
///
/// **Ein ZAHL-Segment legt aber nichts an.** `"posten.0"` auf einem leeren
/// Dokument koennte ein Array meinen oder ein Objekt mit dem Schluessel "0";
/// beides ist gueltiges JSON, und die falsche Wahl faellt erst dem Empfaenger
/// auf. Statt zu raten sagt die Meldung, wie ein Array entsteht.
///
/// Der dritte Rueckgabewert sagt, ob der Elternknoten in DIESEM Aufruf erst
/// entstanden ist -- nur dann ist auch ein Zahl-Segment am ENDE zweideutig
/// (`"posten.0"` haette sonst still ein Objekt mit dem Schluessel "0"
/// angelegt). Steht das Objekt schon da, ist "0" ein gewollter Schluessel.
fn json_eltern<'a>(root: &'a mut serde_json::Value, path: &str, fn_: &str)
    -> Result<(&'a mut serde_json::Value, String, bool), String>
{
    let teile: Vec<String> = json_segmente(path);
    let (letztes, zwischen) = teile.split_last().unwrap();   // split immer >= 1
    let mut cur = root;
    let mut bisher = String::new();
    let mut neu_angelegt = false;
    for seg in zwischen {
        if !bisher.is_empty() { bisher.push('.'); }
        bisher.push_str(seg);
        // Ein NULL an dieser Stelle heisst "da ist nichts" -- daraus darf ein
        // Objekt werden, ohne dass etwas verloren geht.
        if cur.is_null() { *cur = serde_json::json!({}); }
        match cur {
            serde_json::Value::Object(obj) => {
                if !obj.contains_key(seg.as_str()) {
                    if seg.parse::<usize>().is_ok() {
                        return Err(json_zahl_hinweis(fn_, &bisher, seg));
                    }
                    obj.insert(seg.to_string(), serde_json::json!({}));
                    neu_angelegt = true;
                }
                cur = obj.get_mut(seg.as_str()).unwrap();
            }
            serde_json::Value::Array(arr) => {
                let laenge = arr.len();
                let idx: usize = seg.parse().map_err(|_| format!(
                    "{}: '{}' ist ein Array, '{}' ist kein Index", fn_, bisher, seg))?;
                cur = arr.get_mut(idx).ok_or_else(|| format!("{} (in '{}')",
                    crate::argument::index_ausserhalb(fn_, "Index", idx as i64, laenge), bisher))?;
            }
            _ => return Err(format!(
                "{}: '{}' ist {} -- da laesst sich nichts hineinschreiben",
                fn_, bisher, json_art(cur))),
        }
    }
    Ok((cur, letztes.to_string(), neu_angelegt))
}

/// Die Meldung fuer ein Zahl-Segment, das an einer Stelle steht, die es noch
/// nicht gibt: dort koennte ein Array gemeint sein oder ein Objekt mit dem
/// Schluessel "0". Beides ist gueltiges JSON, und die falsche Wahl faellt erst
/// dem Empfaenger auf -- statt zu raten sagt die Meldung, wie beides geht.
fn json_zahl_hinweis(fn_: &str, pfad: &str, seg: &str) -> String {
    // Das Array gehoert an die Stelle OHNE das Zahl-Segment -- bei "posten.0"
    // also nach "posten". Ein Hinweis, der den falschen Pfad nennt, waere
    // schlimmer als keiner.
    let wo = match pfad.rsplit_once('.') {
        Some((eltern, _)) => format!("JSON_SET_JSON(h, \"{}\", JSON_NEW_ARRAY())", eltern),
        None => "h = JSON_NEW_ARRAY()".to_string(),
    };
    format!("{}: '{}' gibt es noch nicht, und '{}' ist eine Zahl -- meintest du ein Array? Dann zuerst anlegen ({}), danach mit JSON_APPEND_* fuellen. Ein Objekt-Schluessel darf keine reine Zahl sein.",
            fn_, pfad, seg, wo)
}

/// Kurzname der JSON-Art fuer Fehlermeldungen.
fn json_art(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "NULL",
        serde_json::Value::Bool(_) => "ein Wahrheitswert",
        serde_json::Value::Number(_) => "eine Zahl",
        serde_json::Value::String(_) => "ein Text",
        // (Alle Formen stehen im Nominativ -- die Meldungen sind darum
        // durchgehend als "'x' ist <art>" gebaut, nie als "zeigt auf <art>".)
        serde_json::Value::Array(_) => "ein Array",
        serde_json::Value::Object(_) => "ein Objekt",
    }
}

/// `JSON_SET_*`: Wert an den Pfad schreiben (anlegen oder ersetzen).
fn json_setze(h: &Value, path: &str, wert: serde_json::Value, fn_: &str) -> R {
    if path.is_empty() {
        // Bewusst ein Fehler, obwohl der leere Pfad beim LESEN die Wurzel
        // meint: hier hiesse er "das ganze Dokument wegwerfen", und ein
        // versehentlich leerer Pfad (eine Variable, die nichts enthaelt)
        // duerfte nicht stillschweigend alles loeschen.
        return Err(format!("{}: leerer Pfad -- das Dokument selbst laesst sich nicht ersetzen", fn_));
    }
    let mut root = json_h(h, fn_)?.borrow_mut();
    let (eltern, letztes, neu) = json_eltern(&mut root, path, fn_)?;
    if eltern.is_null() { *eltern = serde_json::json!({}); }
    match eltern {
        serde_json::Value::Object(obj) => {
            // Frisch angelegte Zwischenstufe + Zahl als Schluessel: dasselbe
            // Raten wie in json_eltern, nur eine Ebene tiefer.
            if neu && letztes.parse::<usize>().is_ok() {
                return Err(json_zahl_hinweis(fn_, path, &letztes));
            }
            obj.insert(letztes, wert);
        }
        serde_json::Value::Array(arr) => {
            let laenge = arr.len();
            let idx: usize = letztes.parse().map_err(|_| format!(
                "{}: Ziel ist ein Array, '{}' ist kein Index", fn_, letztes))?;
            match arr.get_mut(idx) {
                Some(slot) => *slot = wert,
                None => return Err(format!("{} -- zum Anhaengen JSON_APPEND_* nehmen", crate::argument::index_ausserhalb(fn_, "Index", idx as i64, laenge))),
            }
        }
        _ => return Err(format!(
            "{}: '{}' ist {} -- da laesst sich kein Feld setzen", fn_, path, json_art(eltern))),
    }
    Ok(Value::Nil)
}

/// `JSON_APPEND_*`: Wert an das Array am Pfad anhaengen. Leerer Pfad = das
/// Dokument selbst (dort ist er harmlos -- es geht nichts verloren).
fn json_haenge_an(h: &Value, path: &str, wert: serde_json::Value, fn_: &str) -> R {
    let mut root = json_h(h, fn_)?.borrow_mut();
    let ziel = if path.is_empty() { &mut *root }
               else {
                   let (eltern, letztes, _) = json_eltern(&mut root, path, fn_)?;
                   match eltern {
                       serde_json::Value::Object(obj) => obj.get_mut(&letztes).ok_or_else(|| format!(
                           "{}: '{}' gibt es nicht -- ein Array entsteht mit JSON_SET_JSON(..., JSON_NEW_ARRAY())", fn_, path))?,
                       serde_json::Value::Array(arr) => {
                           let laenge = arr.len();
                           let idx: usize = letztes.parse().map_err(|_| format!(
                               "{}: Ziel ist ein Array, '{}' ist kein Index", fn_, letztes))?;
                           arr.get_mut(idx).ok_or_else(|| crate::argument::index_ausserhalb(fn_, "Index", idx as i64, laenge))?
                       }
                       _ => return Err(format!(
                           "{}: '{}' ist {}", fn_, path, json_art(eltern))),
                   }
               };
    match ziel {
        serde_json::Value::Array(arr) => { arr.push(wert); Ok(Value::Nil) }
        andere => Err(format!("{}: '{}' ist {}, kein Array", fn_,
                              if path.is_empty() { "das Dokument" } else { path }, json_art(andere))),
    }
}

fn file_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<DhFile>>, String> {
    match v {
        Value::File(f) => Ok(f),
        // `DIM f AS FILE` legt kein Handle an -- die Variable ist NIL, bis
        // OPENFILE eins liefert. Ohne diesen Zweig stand da "WRITE erwartet
        // FILE", und die Datei war ja als FILE deklariert.
        Value::Nil => Err(format!(
            concat!("{}: die Datei ist nicht geoeffnet -- f = FILE_OPEN(\"name.txt\", \"w\") ",
                    "(\"r\" zum Lesen, \"a\" zum Anhaengen) muss davor stehen"), fn_)),
        v => Err(format!("{}: erwartet eine Datei aus FILE_OPEN, erhalten {}", fn_, v.type_name())),
    }
}

// ===== BUFFER-Helfer (WP B) =====

/// Obergrenze fuer BUFFER_NEW/RESIZE. Ohne sie macht ein Tippfehler
/// (`BUFFER_NEW(1000000000000)`) den ganzen Rechner unbenutzbar, statt eine
/// Meldung zu geben. 1 GiB ist weit jenseits dessen, was ein DH-Programm
/// sinnvoll im Speicher haelt, und immer noch eine klare Ansage.
const MAX_BUFFER: i64 = 1 << 30;

/// Obergrenze fuer einen Text, den ein Befehl baut (REPEAT$, SPACE$, PADL$,
/// `"ab" * n`): dieselbe wie fuer einen Puffer. Ohne sie brach
/// `SPACE$(9223372036854775807)` den Prozess ab ("memory allocation failed").
pub(crate) const MAX_TEXT_BYTES: usize = MAX_BUFFER as usize;

/// Obergrenze fuer die Elemente eines Feldes -- dieselbe wie bei DIM. Ohne
/// sie hing `RANGE(2147483648)` oder brach mit "capacity overflow" ab.
pub(crate) const MAX_ARRAY_ELEMENTS: i64 = 100_000_000;

/// Ein Text dieser Laenge in Bytes, oder die Meldung.
pub(crate) fn text_laenge_pruefen(fn_: &str, bytes: Option<usize>) -> Result<(), String> {
    match bytes {
        Some(n) if n <= MAX_TEXT_BYTES => Ok(()),
        Some(n) => Err(format!("{}: Laenge {} ueberschreitet die Obergrenze von {} Bytes", fn_, n, MAX_TEXT_BYTES)),
        None => Err(format!("{}: Laenge ueberschreitet die Obergrenze von {} Bytes", fn_, MAX_TEXT_BYTES)),
    }
}

/// So viele Elemente, oder die Meldung.
pub(crate) fn elemente_pruefen(fn_: &str, n: i64) -> Result<(), String> {
    if n > MAX_ARRAY_ELEMENTS {
        return Err(format!("{}: {} Elemente ueberschreiten die Obergrenze von {}", fn_, n, MAX_ARRAY_ELEMENTS));
    }
    Ok(())
}

pub(crate) fn buf_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<Vec<u8>>>, String> {
    match v { Value::Buffer(b) => Ok(b), _ => Err(crate::argument::erwartet(fn_, "BUFFER", None, v)) }
}

pub(crate) fn neuer_buffer(bytes: Vec<u8>) -> Value {
    Value::Buffer(Rc::new(RefCell::new(bytes)))
}

/// Ein einzelnes Byte aus einem DH-Wert. 0..255 -- alles andere ist ein Fehler
/// und wird NICHT stillschweigend beschnitten: `BUFFER_SET(b, i, 256)` als 0
/// durchgehen zu lassen waere die Art Fehler, die man erst in der Ausgabedatei
/// bemerkt.
fn need_byte(v: &Value, fn_: &str) -> Result<u8, String> {
    let n = need_int(v, fn_)?;
    if !(0..=255).contains(&n) {
        return Err(format!("{}: Byte-Wert {} liegt ausserhalb 0..255", fn_, n));
    }
    Ok(n as u8)
}

/// Byte-Reihenfolge aus einem optionalen letzten Argument.
///
/// Vorgabe ist **little-endian**. Wer einen Puffer selbst schreibt und wieder
/// liest, ist damit immer richtig -- egal welche Vorgabe gaelte, solange sie
/// auf beiden Seiten dieselbe ist. Die Angabe braucht nur, wer ein FREMDES
/// Format bedient (PNG, ZIP und die meisten Netz-Protokolle sind big-endian),
/// und wer das tut, denkt ohnehin darueber nach.
fn endian_be(v: Option<&Value>, fn_: &str) -> Result<bool, String> {
    match v {
        None => Ok(false),
        Some(Value::Str(s)) => match s.to_ascii_lowercase().as_str() {
            "le" => Ok(false),
            "be" => Ok(true),
            other => Err(format!(
                "{}: Byte-Reihenfolge '{}' unbekannt (erlaubt: \"le\" = little-endian, \
                 \"be\" = big-endian)", fn_, other)),
        },
        Some(_) => Err(format!("{}: Byte-Reihenfolge erwartet STRING (\"le\" oder \"be\")", fn_)),
    }
}

/// Prueft, ob `breite` Bytes ab `pos` noch im Puffer liegen, und liefert die
/// Startposition. Bewusst streng (wie der direkte ARRAY-Index): wer daneben
/// greift, liest sonst Nullen und merkt den Fehler nie.
fn buf_bereich(len: usize, pos: i64, breite: usize, fn_: &str) -> Result<usize, String> {
    if pos < 0 || (pos as i128) + (breite as i128) > len as i128 {
        return Err(format!(
            "{}: {} Byte(s) ab Position {} liegen ausserhalb des Puffers (Laenge {})",
            fn_, breite, pos, len));
    }
    Ok(pos as usize)
}

// ===== Pruefsummen und Identitaet (WP D) =====

/// Daten fuer eine Pruefsumme: STRING (als UTF-8-Bytes) ODER BUFFER.
///
/// Beides zuzulassen ist hier kein Komfort, sondern noetig: eine Signatur
/// bildet man ueber die Bytes, die tatsaechlich uebertragen werden, und die
/// liegen bei einem Datei-Upload nun mal als BUFFER vor.
fn need_daten(v: &Value, fn_: &str) -> Result<Vec<u8>, String> {
    match v {
        Value::Str(s) => Ok(s.as_bytes().to_vec()),
        Value::Buffer(b) => Ok(b.borrow().clone()),
        andere => Err(format!("{}: erwartet STRING oder BUFFER, erhalten {}", fn_, andere.type_name())),
    }
}

/// Das zweite Argument der CRYPTO-Befehle: Passwort (STRING) oder Schluessel
/// (BUFFER, genau 32 Bytes).
fn krypto_geheimnis(a: &[Value], fn_: &str) -> Result<crate::krypto::Geheimnis, String> {
    use crate::krypto::{Geheimnis, SCHLUESSEL};
    match &a[1] {
        Value::Str(s) if s.is_empty() => Err(format!("{}: das Passwort darf nicht leer sein", fn_)),
        Value::Str(s) => Ok(Geheimnis::Passwort(Zeroizing::new(s.as_bytes().to_vec()))),
        Value::Buffer(b) => {
            let b = b.borrow();
            match <[u8; SCHLUESSEL]>::try_from(&b[..]) {
                Ok(s) => Ok(Geheimnis::Schluessel(Zeroizing::new(s))),
                Err(_) => Err(format!("{}: ein Schluessel hat {} Bytes, erhalten {} (CRYPTO_KEY macht einen aus einem Passwort)", fn_, SCHLUESSEL, b.len())),
            }
        }
        anderes => Err(crate::argument::erwartet(fn_, "STRING oder BUFFER", Some(2), anderes)),
    }
}

fn hex_string(bytes: &[u8]) -> String { crate::kodierung::hex_klein(bytes) }

/// Pruefsumme einer Datei, ohne sie ganz in den Speicher zu holen.
/// Blockweise -- eine 4-GB-Datei ueber READALL_BYTES zu hashen waere die
/// naheliegende, aber unbrauchbare Alternative.
fn datei_hash(pfad: &str, algo: &str, fn_: &str) -> Result<String, String> {
    // Der Digest-Trait kommt ueber sha2 herein -- `digest` selbst ist nur
    // transitiv da und steht darum nicht als eigener Name zur Verfuegung.
    use sha2::Digest;
    let datei = datei_oeffnen(pfad, fn_)?;
    let mut leser = std::io::BufReader::new(datei);
    let mut block = vec![0u8; 64 * 1024];
    macro_rules! lauf {
        ($h:ty) => {{
            let mut h = <$h>::new();
            loop {
                let n = leser.read(&mut block).map_err(|e| format!("{}: {}", fn_, e))?;
                if n == 0 { break; }
                h.update(&block[..n]);
            }
            hex_string(&h.finalize())
        }};
    }
    Ok(match algo {
        "sha256" => lauf!(sha2::Sha256),
        "sha1" => lauf!(sha1::Sha1),
        _ => lauf!(md5::Md5),
    })
}

/// Wie viele Bytes eine Zahlen-Variante belegt (aus dem Builtin-Namen).
fn zahl_breite(name: &str) -> usize {
    if name.ends_with("i16") || name.ends_with("u16") { 2 }
    else if name.ends_with("i32") || name.ends_with("u32") || name.ends_with("f32") { 4 }
    else { 8 }
}

fn tween_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a Rc<RefCell<TweenObj>>, String> {
    match v { Value::Tween(t) => Ok(t), _ => Err(crate::argument::erwartet(fn_, "TWEEN", None, v)) }
}

/// Zeitbasis der Tweens -- dieselbe monotone Uhr wie MILLIS. Mit der
/// Systemuhr wuerde eine Animation bei einer Zeitumstellung springen.
/// TWEEN laeuft nach der Spieluhr (spieluhr.rs): im Testlauf mit den Bildern.
fn now_ms() -> i64 { crate::spieluhr::jetzt_ms() as i64 }

fn elapsed(t: &TweenObj) -> i64 {
    t.paused_at.unwrap_or_else(|| now_ms() - t.start_ms)
}

pub(crate) fn progress(t: &TweenObj) -> f64 {
    if t.duration == 0 { return 1.0; }
    let e = elapsed(t);
    if e <= 0 { return 0.0; }
    let d = t.duration;
    match t.mode.as_str() {
        "loop" => (e % d) as f64 / d as f64,
        "pingpong" => {
            let cycle = e % (2 * d);
            if cycle <= d { cycle as f64 / d as f64 } else { 2.0 - cycle as f64 / d as f64 }
        }
        _ => if e >= d { 1.0 } else { e as f64 / d as f64 },
    }
}

/// Alle Kurvennamen, wie TWEEN_EASINGS sie liefert.
const EASINGS: &str = "in_back, in_bounce, in_cubic, in_elastic, in_quad, in_sine, inout_back, inout_bounce, inout_cubic, inout_elastic, inout_quad, inout_sine, linear, out_back, out_bounce, out_cubic, out_elastic, out_quad, out_sine";

fn is_easing(n: &str) -> bool {
    matches!(n, "linear" | "in_quad" | "out_quad" | "inout_quad" | "in_cubic" | "out_cubic" | "inout_cubic"
        | "in_sine" | "out_sine" | "inout_sine" | "in_bounce" | "out_bounce" | "inout_bounce"
        | "in_elastic" | "out_elastic" | "inout_elastic" | "in_back" | "out_back" | "inout_back")
}

fn ease_out_bounce(t: f64) -> f64 {
    let (n1, d1) = (7.5625f64, 2.75f64);
    if t < 1.0 / d1 { n1 * t * t }
    else if t < 2.0 / d1 { let t = t - 1.5 / d1; n1 * t * t + 0.75 }
    else if t < 2.5 / d1 { let t = t - 2.25 / d1; n1 * t * t + 0.9375 }
    else { let t = t - 2.625 / d1; n1 * t * t + 0.984375 }
}

pub(crate) fn ease(name: &str, t: f64) -> f64 {
    use std::f64::consts::PI;
    match name {
        "linear" => t,
        "in_quad" => t * t,
        "out_quad" => 1.0 - (1.0 - t).powi(2),
        "inout_quad" => if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t).powi(2) },
        "in_cubic" => t.powi(3),
        "out_cubic" => 1.0 - (1.0 - t).powi(3),
        "inout_cubic" => if t < 0.5 { 4.0 * t.powi(3) } else { 1.0 - 4.0 * (1.0 - t).powi(3) },
        "in_sine" => 1.0 - (t * PI / 2.0).cos(),
        "out_sine" => (t * PI / 2.0).sin(),
        "inout_sine" => -((PI * t).cos() - 1.0) / 2.0,
        "out_bounce" => ease_out_bounce(t),
        "in_bounce" => 1.0 - ease_out_bounce(1.0 - t),
        "inout_bounce" => if t < 0.5 { (1.0 - ease_out_bounce(1.0 - 2.0 * t)) / 2.0 } else { (1.0 + ease_out_bounce(2.0 * t - 1.0)) / 2.0 },
        "out_elastic" => { if t == 0.0 || t == 1.0 { t } else { let c4 = (2.0 * PI) / 3.0; 2f64.powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0 } },
        "in_elastic" => { if t == 0.0 || t == 1.0 { t } else { let c4 = (2.0 * PI) / 3.0; -(2f64.powf(10.0 * t - 10.0)) * ((t * 10.0 - 10.75) * c4).sin() } },
        "inout_elastic" => {
            if t == 0.0 || t == 1.0 { t } else {
                let c5 = (2.0 * PI) / 4.5;
                if t < 0.5 { -(2f64.powf(20.0 * t - 10.0)) * ((20.0 * t - 11.125) * c5).sin() / 2.0 }
                else { 2f64.powf(-20.0 * t + 10.0) * ((20.0 * t - 11.125) * c5).sin() / 2.0 + 1.0 }
            }
        }
        "in_back" => { let c1 = 1.70158; let c3 = c1 + 1.0; c3 * t.powi(3) - c1 * t.powi(2) },
        "out_back" => { let c1 = 1.70158; let c3 = c1 + 1.0; 1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2) },
        "inout_back" => {
            let c1 = 1.70158; let c2 = c1 * 1.525;
            if t < 0.5 { ((2.0 * t).powi(2) * ((c2 + 1.0) * 2.0 * t - c2)) / 2.0 }
            else { ((2.0 * t - 2.0).powi(2) * ((c2 + 1.0) * (2.0 * t - 2.0) + c2) + 2.0) / 2.0 }
        }
        _ => t,
    }
}

fn spr<'a>(v: &'a Value, fn_: &str) -> Result<&'a std::rc::Rc<std::cell::RefCell<SpriteObj>>, String> {
    match v {
        Value::Sprite(s) => Ok(s),
        _ => Err(format!("{}: erwartet SPRITE, erhalten {}", fn_, v.type_name())),
    }
}

fn fsm_h<'a>(v: &'a Value, fn_: &str) -> Result<&'a std::rc::Rc<std::cell::RefCell<crate::animfsm::AnimFsmObj>>, String> {
    match v {
        Value::AnimFsm(f) => Ok(f),
        _ => Err(format!("{}: erwartet ANIM_FSM, erhalten {}", fn_, v.type_name())),
    }
}

fn vec2(v: &Value, fn_: &str) -> Result<(f64, f64), String> {
    match v {
        Value::Vec2(x, y) => Ok((*x, *y)),
        _ => Err(crate::argument::erwartet(fn_, "VEC2", None, v)),
    }
}

// ===================== Modul m3d: Typ-Extraktoren =====================
fn vec3(v: &Value, fn_: &str) -> Result<(f32, f32, f32), String> {
    match v {
        Value::Vec3(x, y, z) => Ok((*x, *y, *z)),
        _ => Err(crate::argument::erwartet(fn_, "VEC3", None, v)),
    }
}
fn vec4(v: &Value, fn_: &str) -> Result<(f32, f32, f32, f32), String> {
    match v {
        Value::Vec4(x, y, z, w) => Ok((*x, *y, *z, *w)),
        _ => Err(crate::argument::erwartet(fn_, "VEC4", None, v)),
    }
}
fn quat_arg(v: &Value, fn_: &str) -> Result<(f32, f32, f32, f32), String> {
    match v {
        Value::Quat(x, y, z, w) => Ok((*x, *y, *z, *w)),
        _ => Err(crate::argument::erwartet(fn_, "QUAT", None, v)),
    }
}
fn mat4_arr(v: &Value, fn_: &str) -> Result<Rc<[f32; 16]>, String> {
    match v {
        Value::Mat4(m) => Ok(m.clone()),
        _ => Err(crate::argument::erwartet(fn_, "MAT4", None, v)),
    }
}

// ===================== Modul m3d: pure Mathe =====================
// VEC3-Helfer.
fn sub3(a: (f32, f32, f32), b: (f32, f32, f32)) -> (f32, f32, f32) { (a.0 - b.0, a.1 - b.1, a.2 - b.2) }
fn cross3(a: (f32, f32, f32), b: (f32, f32, f32)) -> (f32, f32, f32) {
    (a.1 * b.2 - a.2 * b.1, a.2 * b.0 - a.0 * b.2, a.0 * b.1 - a.1 * b.0)
}
fn dot3(a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 { a.0 * b.0 + a.1 * b.1 + a.2 * b.2 }
fn normalize3(a: (f32, f32, f32)) -> (f32, f32, f32) {
    let l = (a.0 * a.0 + a.1 * a.1 + a.2 * a.2).sqrt();
    if l == 0.0 { (0.0, 0.0, 0.0) } else { (a.0 / l, a.1 / l, a.2 / l) }
}

// MAT4 = [f32;16] column-major: arr[col*4 + row] (= raylib::ffi::Matrix-Memory).
/// Einheitsmatrix -- auch die Vorbelegung fuer `DIM ... AS MAT4` (vm.rs).
pub(crate) fn mat4_identity() -> [f32; 16] { m3_identity() }

fn m3_identity() -> [f32; 16] {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
}
pub(crate) fn m3_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut r = [0f32; 16];
    for c in 0..4 {
        for row in 0..4 {
            let mut s = 0f32;
            for k in 0..4 { s += a[k * 4 + row] * b[c * 4 + k]; }
            r[c * 4 + row] = s;
        }
    }
    r
}
fn m3_translate(x: f32, y: f32, z: f32) -> [f32; 16] {
    let mut m = m3_identity(); m[12] = x; m[13] = y; m[14] = z; m
}
fn m3_scale(x: f32, y: f32, z: f32) -> [f32; 16] {
    let mut m = m3_identity(); m[0] = x; m[5] = y; m[10] = z; m
}
fn m3_rot_x(a: f32) -> [f32; 16] {
    let (s, c) = a.sin_cos(); let mut m = m3_identity();
    m[5] = c; m[6] = s; m[9] = -s; m[10] = c; m
}
fn m3_rot_y(a: f32) -> [f32; 16] {
    let (s, c) = a.sin_cos(); let mut m = m3_identity();
    m[0] = c; m[2] = -s; m[8] = s; m[10] = c; m
}
fn m3_rot_z(a: f32) -> [f32; 16] {
    let (s, c) = a.sin_cos(); let mut m = m3_identity();
    m[0] = c; m[1] = s; m[4] = -s; m[5] = c; m
}
fn m3_rot_axis(x: f32, y: f32, z: f32, a: f32) -> [f32; 16] {
    let len = (x * x + y * y + z * z).sqrt();
    if len == 0.0 { return m3_identity(); }
    let (x, y, z) = (x / len, y / len, z / len);
    let (s, c) = a.sin_cos(); let t = 1.0 - c;
    let mut m = m3_identity();
    m[0] = t * x * x + c;   m[1] = t * x * y + s * z; m[2] = t * x * z - s * y;
    m[4] = t * x * y - s * z; m[5] = t * y * y + c;   m[6] = t * y * z + s * x;
    m[8] = t * x * z + s * y; m[9] = t * y * z - s * x; m[10] = t * z * z + c;
    m
}
pub(crate) fn m3_transform_point(m: &[f32; 16], x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    (m[0] * x + m[4] * y + m[8] * z + m[12],
     m[1] * x + m[5] * y + m[9] * z + m[13],
     m[2] * x + m[6] * y + m[10] * z + m[14])
}
fn m3_transform_dir(m: &[f32; 16], x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    (m[0] * x + m[4] * y + m[8] * z,
     m[1] * x + m[5] * y + m[9] * z,
     m[2] * x + m[6] * y + m[10] * z)
}
pub(crate) fn m3_transform4(m: &[f32; 16], x: f32, y: f32, z: f32, w: f32) -> (f32, f32, f32, f32) {
    (m[0] * x + m[4] * y + m[8] * z + m[12] * w,
     m[1] * x + m[5] * y + m[9] * z + m[13] * w,
     m[2] * x + m[6] * y + m[10] * z + m[14] * w,
     m[3] * x + m[7] * y + m[11] * z + m[15] * w)
}
fn m3_transpose(m: &[f32; 16]) -> [f32; 16] {
    let mut r = [0f32; 16];
    for c in 0..4 { for row in 0..4 { r[row * 4 + c] = m[c * 4 + row]; } }
    r
}
fn m3_invert(m: &[f32; 16]) -> Option<[f32; 16]> {
    let (a00, a01, a02, a03) = (m[0], m[1], m[2], m[3]);
    let (a10, a11, a12, a13) = (m[4], m[5], m[6], m[7]);
    let (a20, a21, a22, a23) = (m[8], m[9], m[10], m[11]);
    let (a30, a31, a32, a33) = (m[12], m[13], m[14], m[15]);
    let b00 = a00 * a11 - a01 * a10;
    let b01 = a00 * a12 - a02 * a10;
    let b02 = a00 * a13 - a03 * a10;
    let b03 = a01 * a12 - a02 * a11;
    let b04 = a01 * a13 - a03 * a11;
    let b05 = a02 * a13 - a03 * a12;
    let b06 = a20 * a31 - a21 * a30;
    let b07 = a20 * a32 - a22 * a30;
    let b08 = a20 * a33 - a23 * a30;
    let b09 = a21 * a32 - a22 * a31;
    let b10 = a21 * a33 - a23 * a31;
    let b11 = a22 * a33 - a23 * a32;
    let det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
    if det == 0.0 { return None; }
    let id = 1.0 / det;
    Some([
        (a11 * b11 - a12 * b10 + a13 * b09) * id,
        (-a01 * b11 + a02 * b10 - a03 * b09) * id,
        (a31 * b05 - a32 * b04 + a33 * b03) * id,
        (-a21 * b05 + a22 * b04 - a23 * b03) * id,
        (-a10 * b11 + a12 * b08 - a13 * b07) * id,
        (a00 * b11 - a02 * b08 + a03 * b07) * id,
        (-a30 * b05 + a32 * b02 - a33 * b01) * id,
        (a20 * b05 - a22 * b02 + a23 * b01) * id,
        (a10 * b10 - a11 * b08 + a13 * b06) * id,
        (-a00 * b10 + a01 * b08 - a03 * b06) * id,
        (a30 * b04 - a31 * b02 + a33 * b00) * id,
        (-a20 * b04 + a21 * b02 - a23 * b00) * id,
        (-a10 * b09 + a11 * b07 - a12 * b06) * id,
        (a00 * b09 - a01 * b07 + a02 * b06) * id,
        (-a30 * b03 + a31 * b01 - a32 * b00) * id,
        (a20 * b03 - a21 * b01 + a22 * b00) * id,
    ])
}
fn m3_lookat(eye: (f32, f32, f32), target: (f32, f32, f32), up: (f32, f32, f32)) -> [f32; 16] {
    let vz = normalize3(sub3(eye, target));
    let vx = normalize3(cross3(up, vz));
    let vy = cross3(vz, vx);
    [vx.0, vy.0, vz.0, 0.0,
     vx.1, vy.1, vz.1, 0.0,
     vx.2, vy.2, vz.2, 0.0,
     -dot3(vx, eye), -dot3(vy, eye), -dot3(vz, eye), 1.0]
}
fn m3_frustum(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> [f32; 16] {
    let rl = right - left; let tb = top - bottom; let fnn = far - near;
    let mut m = [0f32; 16];
    m[0] = (near * 2.0) / rl;
    m[5] = (near * 2.0) / tb;
    m[8] = (right + left) / rl;
    m[9] = (top + bottom) / tb;
    m[10] = -(far + near) / fnn;
    m[11] = -1.0;
    m[14] = -(far * near * 2.0) / fnn;
    m
}
fn m3_perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let top = near * (fovy * 0.5).tan();
    let right = top * aspect;
    m3_frustum(-right, right, -top, top, near, far)
}
fn m3_ortho(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> [f32; 16] {
    let rl = right - left; let tb = top - bottom; let fnn = far - near;
    let mut m = [0f32; 16];
    m[0] = 2.0 / rl;
    m[5] = 2.0 / tb;
    m[10] = -2.0 / fnn;
    m[12] = -(left + right) / rl;
    m[13] = -(top + bottom) / tb;
    m[14] = -(far + near) / fnn;
    m[15] = 1.0;
    m
}
// QUAT (x,y,z,w).
fn m3_quat_from_axis_angle(x: f32, y: f32, z: f32, a: f32) -> (f32, f32, f32, f32) {
    let len = (x * x + y * y + z * z).sqrt();
    if len == 0.0 { return (0.0, 0.0, 0.0, 1.0); }
    let (x, y, z) = (x / len, y / len, z / len);
    let half = a * 0.5; let s = half.sin();
    (x * s, y * s, z * s, half.cos())
}
fn m3_quat_from_euler(pitch: f32, yaw: f32, roll: f32) -> (f32, f32, f32, f32) {
    let (x1, x0) = (pitch * 0.5).sin_cos();
    let (y1, y0) = (yaw * 0.5).sin_cos();
    let (z1, z0) = (roll * 0.5).sin_cos();
    (x1 * y0 * z0 - x0 * y1 * z1,
     x0 * y1 * z0 + x1 * y0 * z1,
     x0 * y0 * z1 - x1 * y1 * z0,
     x0 * y0 * z0 + x1 * y1 * z1)
}
pub(crate) fn m3_quat_mul(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (ax, ay, az, aw) = a; let (bx, by, bz, bw) = b;
    (aw * bx + ax * bw + ay * bz - az * by,
     aw * by - ax * bz + ay * bw + az * bx,
     aw * bz + ax * by - ay * bx + az * bw,
     aw * bw - ax * bx - ay * by - az * bz)
}
fn m3_quat_normalize(q: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (x, y, z, w) = q; let l = (x * x + y * y + z * z + w * w).sqrt();
    if l == 0.0 { (0.0, 0.0, 0.0, 1.0) } else { (x / l, y / l, z / l, w / l) }
}
fn m3_quat_slerp(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), t: f32) -> (f32, f32, f32, f32) {
    let (ax, ay, az, aw) = a;
    let (mut bx, mut by, mut bz, mut bw) = b;
    let mut cos = ax * bx + ay * by + az * bz + aw * bw;
    if cos < 0.0 { bx = -bx; by = -by; bz = -bz; bw = -bw; cos = -cos; }
    if cos > 0.9995 {
        return m3_quat_normalize((ax + (bx - ax) * t, ay + (by - ay) * t, az + (bz - az) * t, aw + (bw - aw) * t));
    }
    let theta0 = cos.clamp(-1.0, 1.0).acos();
    let s0 = ((1.0 - t) * theta0).sin() / theta0.sin();
    let s1 = (t * theta0).sin() / theta0.sin();
    (ax * s0 + bx * s1, ay * s0 + by * s1, az * s0 + bz * s1, aw * s0 + bw * s1)
}
fn m3_quat_to_mat(q: (f32, f32, f32, f32)) -> [f32; 16] {
    let (x, y, z, w) = m3_quat_normalize(q);
    let (xx, yy, zz) = (x * x, y * y, z * z);
    let (xy, xz, yz) = (x * y, x * z, y * z);
    let (wx, wy, wz) = (w * x, w * y, w * z);
    let mut m = m3_identity();
    m[0] = 1.0 - 2.0 * (yy + zz); m[1] = 2.0 * (xy + wz);       m[2] = 2.0 * (xz - wy);
    m[4] = 2.0 * (xy - wz);       m[5] = 1.0 - 2.0 * (xx + zz); m[6] = 2.0 * (yz + wx);
    m[8] = 2.0 * (xz + wy);       m[9] = 2.0 * (yz - wx);       m[10] = 1.0 - 2.0 * (xx + yy);
    m
}
fn m3_quat_rotate_vec3(q: (f32, f32, f32, f32), v: (f32, f32, f32)) -> (f32, f32, f32) {
    let (qx, qy, qz, qw) = q; let (vx, vy, vz) = v;
    let tx = 2.0 * (qy * vz - qz * vy);
    let ty = 2.0 * (qz * vx - qx * vz);
    let tz = 2.0 * (qx * vy - qy * vx);
    (vx + qw * tx + (qy * tz - qz * ty),
     vy + qw * ty + (qz * tx - qx * tz),
     vz + qw * tz + (qx * ty - qy * tx))
}

fn nums(a: &[Value], fn_: &str) -> Result<Vec<f64>, String> {
    let mut v = Vec::with_capacity(a.len());
    for (i, x) in a.iter().enumerate() { v.push(crate::argument::num(x, fn_, Some(i + 1))?); }
    Ok(v)
}

fn bezier_1d(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
}

/// Gleichmaessiger kubischer B-Spline: laeuft NICHT durch die Punkte, sondern
/// glatt an ihnen vorbei (wie SPLINE_BASIS, dieselbe Formel wie raylibs
/// GetSplinePointBasis).
fn bspline_1d(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    let t2 = t * t; let t3 = t2 * t;
    ((1.0 - t).powi(3) * p0 + (3.0 * t3 - 6.0 * t2 + 4.0) * p1 + (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) * p2 + t3 * p3) / 6.0
}

fn catmull_1d(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    let t2 = t * t; let t3 = t2 * t;
    0.5 * (2.0 * p1 + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

fn reflect(vx: f64, vy: f64, nx: f64, ny: f64, want_x: bool) -> f64 {
    let nl2 = nx * nx + ny * ny;
    if nl2 == 0.0 { return if want_x { vx } else { vy }; }
    let nl = nl2.sqrt();
    let (nxh, nyh) = (nx / nl, ny / nl);
    let dot = vx * nxh + vy * nyh;
    if want_x { vx - 2.0 * dot * nxh } else { vy - 2.0 * dot * nyh }
}

fn ray_box(rx: f64, ry: f64, dx: f64, dy: f64, bx: f64, by: f64, bw: f64, bh: f64) -> f64 {
    let (tx_min, tx_max);
    if dx == 0.0 {
        if rx < bx || rx >= bx + bw { return -1.0; }
        tx_min = f64::NEG_INFINITY; tx_max = f64::INFINITY;
    } else {
        let t1 = (bx - rx) / dx; let t2 = (bx + bw - rx) / dx;
        tx_min = t1.min(t2); tx_max = t1.max(t2);
    }
    let (ty_min, ty_max);
    if dy == 0.0 {
        if ry < by || ry >= by + bh { return -1.0; }
        ty_min = f64::NEG_INFINITY; ty_max = f64::INFINITY;
    } else {
        let t1 = (by - ry) / dy; let t2 = (by + bh - ry) / dy;
        ty_min = t1.min(t2); ty_max = t1.max(t2);
    }
    let t_enter = tx_min.max(ty_min);
    let t_exit = tx_max.min(ty_max);
    if t_enter > t_exit || t_exit < 0.0 || t_enter > 1.0 { return -1.0; }
    t_enter.max(0.0)
}

fn ray_circle(rx: f64, ry: f64, dx: f64, dy: f64, cx: f64, cy: f64, cr: f64) -> f64 {
    let fx = rx - cx; let fy = ry - cy;
    let a = dx * dx + dy * dy;
    if a == 0.0 {
        return if fx * fx + fy * fy <= cr * cr { 0.0 } else { -1.0 };
    }
    let b = 2.0 * (fx * dx + fy * dy);
    let c = fx * fx + fy * fy - cr * cr;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 { return -1.0; }
    let sq = disc.sqrt();
    let t1 = (-b - sq) / (2.0 * a);   // Eintritt (kleinere Wurzel)
    let t2 = (-b + sq) / (2.0 * a);   // Austritt (groessere Wurzel)
    // Review-Fund: die alte Version verlangte, dass EINE der beiden Wurzeln
    // in [0,1] liegt -- ein Segment, das komplett INNERHALB des Kreises
    // startet und endet (t1<0 UND t2>1), erfuellte das nie und meldete
    // faelschlich "kein Treffer", obwohl der Ray den Kreis eindeutig
    // schneidet. `ray_box` (selbe Datei) loest genau das schon richtig:
    // pruefen, ob das Intervall [t1,t2] das Segment [0,1] ueberhaupt
    // ueberlappt, und den Eintritt auf 0 klemmen (schon-drinnen = Treffer
    // bei t=0, nicht der Austrittspunkt).
    if t2 < 0.0 || t1 > 1.0 { return -1.0; }
    t1.max(0.0)
}

/// Ziffern einer Basis (16, 8, 2) als 64-Bit-Muster -- EINE Regel fuer das
/// Literal (`lexer::radix_i64`), VAL, ISNUMERIC/TRYVAL und INPUT:
/// `&HFFFFFFFFFFFFFFFF` ist -1 (Zweierkomplement), mehr als 64 Bit sind
/// None. Bis 2026.54 hoerte VAL beim Ueberlauf still nach 15 Ziffern auf
/// (`VAL("&HFFFFFFFFFFFFFFFF")` = 1152921504606846975) und ISNUMERIC sagte
/// FALSE (Bericht 3, C3).
pub(crate) fn ziffern_muster(ziffern: &str, basis: u32) -> Option<i64> {
    let z: String = ziffern.chars().filter(|c| *c != '_').collect();
    if z.is_empty() { return None; }
    u64::from_str_radix(&z, basis).ok().map(|v| v as i64)
}

/// Map-Wert-Coercion (`_coerce_map_value`).
/// `VAL(text)` wie in klassischem BASIC: die Zahl AM ANFANG des Textes
/// (`VAL("3 Aepfel")` = 3, `VAL("1e3")` = 1000.0), `&H`/`&O`/`&B` und
/// `0x`/`0b` als Hex-/Oktal-/Binaerzahl, sonst 0. Fuehrender Leerraum zaehlt
/// nicht. Mit Punkt oder Exponent eine Kommazahl, sonst eine ganze Zahl.
///
/// Vorher las VAL nur Texte, die GANZ eine Zahl sind -- "3 0 R" war 0, "1e3"
/// ebenfalls, und `VAL("&HFF")` auch: Hex-Text liess sich gar nicht wandeln.
pub(crate) fn val_lesen(text: &str) -> Value {
    let t: Vec<char> = text.trim_start().chars().collect();
    let mut i = 0;
    let mut neg = false;
    if i < t.len() && (t[i] == '+' || t[i] == '-') { neg = t[i] == '-'; i += 1; }
    // Basis-Vorsatz
    let basis = if i + 1 < t.len() && (t[i] == '&' || t[i] == '0') {
        match (t[i], t[i + 1].to_ascii_lowercase()) {
            ('&', 'h') | ('0', 'x') => Some(16),
            ('&', 'o') => Some(8),
            ('&', 'b') | ('0', 'b') => Some(2),
            _ => None,
        }
    } else { None };
    if let Some(b) = basis {
        let mut j = i + 2;
        while j < t.len() && (t[j].is_digit(b) || t[j] == '_') { j += 1; }
        let ziffern: String = t[i + 2..j].iter().collect();
        if ziffern.chars().any(|c| c != '_') {
            // Wie das Literal: ein 64-Bit-Muster. Mehr als 64 Bit sind keine
            // Ganzzahl -- dann die Kommazahl des Betrags, wie bei zu langen
            // Dezimalzahlen, nie still ein Bruchstueck.
            return match ziffern_muster(&ziffern, b) {
                Some(n) => Value::Int(if neg { n.wrapping_neg() } else { n }),
                None => {
                    let f = ziffern.chars().filter(|c| *c != '_')
                        .fold(0.0f64, |acc, c| acc * b as f64 + c.to_digit(b).unwrap_or(0) as f64);
                    Value::Float(if neg { -f } else { f })
                }
            };
        }
        // "0b" ohne Ziffern dahinter: dann ist es die Zahl 0 mit Rest.
    }
    let anfang = i;
    while i < t.len() && t[i].is_ascii_digit() { i += 1; }
    let mut komma = false;
    if i < t.len() && t[i] == '.' {
        let mut j = i + 1;
        while j < t.len() && t[j].is_ascii_digit() { j += 1; }
        if j > i + 1 || i > anfang { komma = true; i = j; }
    }
    if i == anfang { return Value::Int(0); }
    // Exponent nur, wenn wirklich Ziffern folgen ("3e" bleibt 3).
    if i < t.len() && (t[i] == 'e' || t[i] == 'E') {
        let mut j = i + 1;
        if j < t.len() && (t[j] == '+' || t[j] == '-') { j += 1; }
        let z = j;
        while j < t.len() && t[j].is_ascii_digit() { j += 1; }
        if j > z { komma = true; i = j; }
    }
    let zahl: String = t[anfang..i].iter().collect();
    if komma {
        let f = zahl.parse::<f64>().unwrap_or(0.0);
        Value::Float(if neg { -f } else { f })
    } else {
        // Mit Vorzeichen lesen: "-9223372036854775808" ist eine Ganzzahl
        // (bis 2026.54 lief der Betrag ueber und es wurde eine Kommazahl).
        let mit = if neg { format!("-{}", zahl) } else { zahl.clone() };
        match mit.parse::<i64>() {
            Ok(n) => Value::Int(n),
            // Zu gross fuer INTEGER: als Kommazahl statt still 0.
            Err(_) => {
                let f = zahl.parse::<f64>().unwrap_or(0.0);
                Value::Float(if neg { -f } else { f })
            }
        }
    }
}

pub(crate) fn coerce_map_value(v: &Value, vt: &str, ctx: &str) -> R {
    // Dieselbe `coerce` wie Variablen und Felder (bis 2026.53 eine Kopie
    // ohne Ueberlaufpruefung, die als "Map-Wert" meldete).
    crate::vm::coerce(v.clone(), vt, ctx)
}

/// MIN/MAX/CLAMP liefern einen der Werte -- seine Art folgt den ARGUMENTEN,
/// nicht dem Gewinner: ist eins eine Kommazahl, ist das Ergebnis FLOAT.
/// Bis 2026.54 war `MAX(1, 2.0)` FLOAT, `MAX(3, 2.0)` INTEGER (Bericht 3, C5)
/// -- derselbe Grund, aus dem `/` seit 2026-09 immer FLOAT liefert.
fn typ_der_argumente(w: Value, a: &[Value]) -> Value {
    if a.iter().any(|v| matches!(v, Value::Float(_))) {
        if let Value::Int(i) = w { return Value::Float(i as f64); }
    }
    w
}

/// Die Vorgabe eines typisierten `…_GET_<TYP>_OR`, gelesen mit dem Leser
/// seines Typs -- EINE Regel fuer JSON, ECS, SCENE und SAVE. Bis 2026.54
/// pruefte nur SAVE: `JSON_GET_INT_OR(j, "x", "text")` lieferte einen Text
/// (Bericht 3, E1). Der Typ steht im Namen (`_int_`, `_float_`, `_string_`,
/// `_bool_`).
pub(crate) fn vorgabe_typ(name: &str, a: &[Value], i: usize, fn_: &str) -> Result<Value, String> {
    let n = name.to_ascii_lowercase();
    Ok(if n.contains("_int") { Value::Int(a_int(a, i, fn_)?) }
       else if n.contains("_float") { Value::Float(a_num(a, i, fn_)?) }
       else if n.contains("_string") { Value::str_rc(a_text(a, i, fn_)?) }
       else if n.contains("_bool") { Value::Bool(a_boolean(a, i, fn_)?) }
       else { a.get(i).cloned().unwrap_or(Value::Nil) })
}

/// Ordering fuer SORT (homogene Arrays).
fn cmp_value(x: &Value, y: &Value) -> std::cmp::Ordering {
    use std::cmp::Ordering::Equal;
    if is_num(x) && is_num(y) {
        crate::value::zahl_ordnung(x, y).unwrap_or(Equal)
    } else if let (Value::Str(a), Value::Str(b)) = (x, y) {
        a.as_ref().cmp(b.as_ref())
    } else {
        Equal
    }
}



/// Der Kasten eines Sprites, wie SPRITE_DRAW ihn zeichnet: (x, y, Breite,
/// Hoehe) mit der Skala (Betrag -- eine negative Skala spiegelt nur).
fn sprite_kasten(s: &crate::value::SpriteObj) -> (f64, f64, f64, f64) {
    (s.x, s.y, s.frame_w as f64 * s.scale_x.abs(), s.frame_h as f64 * s.scale_y.abs())
}
/// Ein JSON-Lesefehler auf Deutsch mit Zeile und Spalte -- serde nennt ihn
/// englisch ("expected value at line 1 column 1"), und das stand bis 2026.53
/// so in JSON_PARSE/JSON_LOAD/SAVE_LOAD.
pub(crate) fn json_fehler_text(e: &serde_json::Error) -> String {
    use serde_json::error::Category;
    let was = match e.classify() {
        Category::Eof => "der Text endet mitten im JSON",
        Category::Syntax => "kein gueltiges JSON",
        Category::Data => "unpassende Daten",
        Category::Io => "Lesefehler",
    };
    format!("{} (Zeile {}, Spalte {})", was, e.line(), e.column())
}

#[cfg(test)]
mod zahl_text_tests {
    use super::zahl_text;
    use crate::value::Value;
    #[test]
    fn deutsch_mit_tausenderpunkten() {
        assert_eq!(zahl_text(&Value::Int(400000), None).unwrap(), "400.000");
        assert_eq!(zahl_text(&Value::Int(-1234), Some(2)).unwrap(), "-1.234,00");
        assert_eq!(zahl_text(&Value::Float(1234567.891), Some(2)).unwrap(), "1.234.567,89");
        assert_eq!(zahl_text(&Value::Float(3.75), None).unwrap(), "3,75");
        assert_eq!(zahl_text(&Value::Float(2.5), Some(0)).unwrap(), "3");
        assert_eq!(zahl_text(&Value::Float(-0.001), Some(2)).unwrap(), "0,00");
        assert_eq!(zahl_text(&Value::Float(999.995), Some(2)).unwrap(), "1.000,00");
        assert_eq!(zahl_text(&Value::Int(7), None).unwrap(), "7");
        assert!(zahl_text(&Value::Float(f64::NAN), None).is_err());
    }
}

#[cfg(test)]
mod bild_unlesbar_tests {
    use super::bild_unlesbar_aus;
    #[test]
    fn sagt_welche_datei_und_warum() {
        assert_eq!(bild_unlesbar_aus("b/leer.png", "LOADIMAGE", 0, b""),
                   "LOADIMAGE: 'b/leer.png' ist leer (0 Byte)");
        assert_eq!(bild_unlesbar_aus("halb.png", "LOADIMAGE", 6662, b"\x89PNG\r\n\x1a\n"),
                   "LOADIMAGE: 'halb.png' beginnt wie ein PNG-Bild, ist aber beschaedigt oder unvollstaendig (6662 Byte)");
        assert!(bild_unlesbar_aus("f.jpg", "X", 9, &[0xFF, 0xD8, 0xFF]).contains("wie ein JPG-Bild"));
        assert_eq!(bild_unlesbar_aus("notiz.png", "LOADIMAGE", 33, b"Hier feh"),
                   "LOADIMAGE: 'notiz.png' ist kein Bild, das sich lesen laesst -- gelesen werden PNG, JPG, BMP, GIF, QOI, WebP und TIFF");
    }
}

#[cfg(test)]
mod arg_pfad_tests {
    use super::arg_pfad;
    #[test]
    fn relativ_wird_vom_startort_aus_gelesen() {
        let s = if cfg!(windows) { r"C:\a" } else { "/a" };
        let erwartet = std::path::Path::new(s).join("b/c.txt").to_string_lossy().into_owned();
        assert_eq!(arg_pfad("b/c.txt", s), erwartet);
        assert_eq!(arg_pfad("", s), "");
        assert_eq!(arg_pfad("-", s), "-");
        let abs = if cfg!(windows) { r"D:\x.txt" } else { "/x.txt" };
        assert_eq!(arg_pfad(abs, s), abs);
        assert_eq!(arg_pfad("/wurzel", s), "/wurzel");
    }
}

#[cfg(test)]
mod muster_tests {
    use super::passt_muster;

    #[test]
    fn stern_und_fragezeichen() {
        assert!(passt_muster("a.csv", "*.csv"));
        assert!(passt_muster("lang.name.csv", "*.csv"));
        assert!(!passt_muster("a.txt", "*.csv"));
        assert!(passt_muster("a.csv", "?.csv"));
        assert!(!passt_muster("ab.csv", "?.csv"));
        assert!(passt_muster("alles", "*"));
        assert!(passt_muster("", "*"));
        assert!(passt_muster("genau", "genau"));
    }

    #[test]
    fn ohne_ruecksicht_auf_gross_klein() {
        // Windows unterscheidet bei Dateinamen nicht, Linux schon -- waere
        // das hier plattformabhaengig, liefe dasselbe Programm auf zwei
        // Rechnern unterschiedlich.
        assert!(passt_muster("Bild.PNG", "*.png"));
        assert!(passt_muster("bild.png", "*.PNG"));
    }

    #[test]
    fn mehrere_sterne() {
        assert!(passt_muster("lang.name.csv", "*a*a*"));
        assert!(passt_muster("abc", "*b*"));
        assert!(!passt_muster("abc", "*d*"));
        assert!(passt_muster("abc", "a*c"));
        assert!(passt_muster("ac", "a*c"));
    }

    #[test]
    fn viele_sterne_laufen_nicht_davon() {
        // Eine naive rekursive Fassung braucht hier exponentiell lange.
        // Der Rueckfallpunkt macht daraus lineares Zuruecksetzen; wenn
        // dieser Test in Millisekunden durchlaeuft, stimmt das.
        let name = "a".repeat(40);
        assert!(!passt_muster(&name, "*a*a*a*a*a*a*a*a*b"));
    }
}

#[cfg(test)]
mod geld_tests {
    use super::{cent_aus_teilen, dez_runden, euro_text, geld_text_teile};

    fn cent(x: f64) -> i64 {
        let (n, g, b) = dez_runden(x, 4).unwrap();
        cent_aus_teilen(n, &g, &b, "T").unwrap()
    }

    #[test]
    fn der_klassiker_ist_zu() {
        // `INT(19.99 * 100)` ergibt 1998 -- genau dagegen gibt es CENT.
        assert_eq!(cent(19.99), 1999);
        assert_eq!(cent(0.29), 29);
        assert_eq!(cent(0.1 + 0.2), 30);
        assert_eq!(cent(-19.99), -1999);
        assert_eq!(cent(0.0), 0);
    }

    #[test]
    fn kaufmaennisch_heisst_von_der_null_weg() {
        assert_eq!(dez_runden(2.5, 0).unwrap().1, "3");
        assert_eq!(dez_runden(3.5, 0).unwrap().1, "4");
        let (neg, g, _) = dez_runden(-2.5, 0).unwrap();
        assert!(neg && g == "3");
    }

    #[test]
    fn gerundet_wird_die_zahl_die_dasteht() {
        // 2.675 ist als f64 in Wahrheit 2.67499999999999982...; wer die
        // Binaerentwicklung rundet, bekommt 2,67 und eine Rechnung, die
        // niemand nachvollziehen kann.
        let (_, g, b) = dez_runden(2.675, 2).unwrap();
        assert_eq!((g.as_str(), b.as_str()), ("2", "68"));
    }

    #[test]
    fn uebertrag_bis_ganz_nach_vorn() {
        let (_, g, b) = dez_runden(9.99, 1).unwrap();
        assert_eq!((g.as_str(), b.as_str()), ("10", "0"));
        assert_eq!(dez_runden(0.5, 0).unwrap().1, "1");
        assert_eq!(cent(9.999), 1000);
    }

    #[test]
    fn zu_wenig_nachkommastellen_werden_aufgefuellt() {
        let (_, g, b) = dez_runden(7.0, 2).unwrap();
        assert_eq!((g.as_str(), b.as_str()), ("7", "00"));
    }

    #[test]
    fn geschriebene_betraege() {
        let f = |s: &str| {
            let (n, g, b) = geld_text_teile(s).unwrap();
            cent_aus_teilen(n, &g, &b, "T").unwrap()
        };
        assert_eq!(f("19,99"), 1999);
        assert_eq!(f("19.99"), 1999);
        assert_eq!(f("-19,99"), -1999);
        assert_eq!(f(" 1.234,56 "), 123456);   // Punkt = Tausender
        assert_eq!(f("1,234.56"), 123456);     // englisch herum
        assert_eq!(f("1.234.567"), 123456700); // mehrfach -> Tausender
        assert_eq!(f("0,005"), 1);             // rundet von der Null weg
        assert_eq!(f(",5"), 50);
        assert!(geld_text_teile("19,99 EUR").is_err());
        assert!(geld_text_teile("").is_err());
    }

    #[test]
    fn anzeige_in_deutscher_schreibweise() {
        assert_eq!(euro_text(1999, "\u{20ac}"), "19,99 \u{20ac}");
        assert_eq!(euro_text(123456789, "\u{20ac}"), "1.234.567,89 \u{20ac}");
        assert_eq!(euro_text(-1999, "\u{20ac}"), "-19,99 \u{20ac}");
        assert_eq!(euro_text(5, ""), "0,05");
        assert_eq!(euro_text(0, ""), "0,00");
        assert_eq!(euro_text(1999, "CHF"), "19,99 CHF");
        assert_eq!(euro_text(100000, ""), "1.000,00");
    }

    #[test]
    fn unendlich_ist_kein_betrag() {
        assert!(dez_runden(f64::NAN, 2).is_err());
        assert!(dez_runden(f64::INFINITY, 2).is_err());
    }
}

/// Der volle, bereinigte Pfad (REALPATH$/SAMEFILE): kanonisch, wenn es die
/// Datei gibt; sonst absolut gemacht und `.`/`..` von Hand aufgeloest. Ohne
/// das `\\?\`, das Windows beim Kanonisieren voranstellt.
pub fn echter_pfad(p: &str) -> String {
    use std::path::{Component, PathBuf};
    let roh = PathBuf::from(p);
    let s = match std::fs::canonicalize(&roh) {
        Ok(c) => c.to_string_lossy().to_string(),
        Err(_) => {
            let abs = if roh.is_absolute() { roh } else {
                std::env::current_dir().map(|d| d.join(&roh)).unwrap_or(roh)
            };
            let mut out = PathBuf::new();
            for c in abs.components() {
                match c {
                    Component::CurDir => {}
                    Component::ParentDir => { out.pop(); }
                    other => out.push(other.as_os_str()),
                }
            }
            out.to_string_lossy().to_string()
        }
    };
    s.strip_prefix(r"\\?\").map(|x| x.to_string()).unwrap_or(s)
}

#[cfg(test)]
mod json_segment_tests {
    use super::{json_schluessel_segment, json_segmente};

    #[test]
    fn punkt_im_schluessel_und_rueckweg() {
        assert_eq!(json_segmente("a.b"), vec!["a", "b"]);
        assert_eq!(json_segmente(r"a\.b.c"), vec!["a.b", "c"]);
        assert_eq!(json_segmente(r"a\\.b"), vec![r"a\", "b"]);
        assert_eq!(json_segmente(r"a\xb"), vec![r"a\xb"]);
        assert_eq!(json_segmente(""), vec![""]);
        for name in ["Farbe 1.5", r"C:\pfad\x.y", "ohne", "..", r"\"] {
            let seg = json_schluessel_segment(name);
            assert_eq!(json_segmente(&seg), vec![name.to_string()], "{}", name);
            assert_eq!(json_segmente(&format!("stock.{}", seg)), vec!["stock".to_string(), name.to_string()]);
        }
    }
}

/// Jeder Befehl liest Dateien ueber `datei_lesen`/`datei_oeffnen`/
/// `text_lesen` (Bericht 2, C1, C2). Ein direkter Aufruf von `fs::read`,
/// `fs::read_to_string` oder `File::open` in den Dateien der Befehle steht
/// hier mit Grund -- sonst findet ein exportiertes Programm die Datei nicht,
/// und die Meldung hat einen eigenen Wortlaut.
#[cfg(test)]
mod ein_weg_zum_lesen {
    const DATEIEN: &[&str] = &[
        "builtins.rs", "vm.rs", "vm_dienste.rs", "vm_geraete.rs", "vm_system.rs", "vm_gui.rs",
        "vm_grafik.rs", "vm_ton.rs", "vm_spiel.rs", "vm_helfer.rs", "gui.rs", "gui_form.rs",
        "gui_stil.rs", "gui_aussehen.rs", "gui_bindung.rs", "gui_widgets.rs", "graphics.rs",
        "audio.rs", "tiled.rs", "rechtschreibung.rs", "video.rs", "fenster.rs", "zipdatei.rs",
        "midi.rs", "midifile.rs", "pdf.rs", "db.rs", "sprache.rs", "animfsm.rs", "xlsx.rs",
        "csv.rs", "ini.rs", "xml.rs", "httpd.rs", "smtp.rs",
    ];
    /// (Datei, Stueck der Zeile, Grund)
    const ERLAUBT: &[(&str, &str, &str)] = &[
        ("builtins.rs", "std::fs::read(&gefunden).map_err(|e| datei_fehler(befehl, pfad, &e))", "der Helfer selbst"),
        ("builtins.rs", "std::fs::File::open(&gefunden).map_err(|e| datei_fehler(befehl, pfad, &e))", "der Helfer selbst"),
        ("builtins.rs", "let n = std::fs::File::open(pfad).and_then(", "Kopf einer schon gefundenen Bilddatei fuer die Meldung"),
        ("builtins.rs", "FileH::Read(std::io::BufReader::new(std::fs::File::open(&p)", "OPENFILE: nach resolve_asset_path + datei_da"),
        ("builtins.rs", "let f = std::fs::File::open(&p);", "FILE_SET_TIME (Unix): nur ein Griff fuer set_modified, gelesen wird nichts"),
        ("vm_dienste.rs", "match std::fs::read(&ziel) {", "HTTPD_SEND_DIR: ein fehlender Pfad ist eine 404, kein Fehler"),
        ("vm_grafik.rs", "let code = match std::fs::read_to_string(&resolved) {", "SHADER_LOAD: Pfad ODER Quelltext; danach datei_da"),
        ("gui_aussehen.rs", "if let Ok(d) = std::fs::read(&aufgeloest)", "Bildlaufzeiten einer GIF der Stildatei; das Bild selbst lud LOADIMAGE"),
        ("gui_stil.rs", "let neu = std::fs::read_to_string(&pfad);", "Beobachten einer schon geladenen Stildatei"),
        ("audio.rs", "let bytes = std::fs::read(&resolved)", "AUDIO_MUSIC_LOAD: nach resolve_asset_path + datei_da"),
        ("video.rs", "let f = File::open(pfad).map_err(|e| crate::builtins::datei_fehler(", "VIDEO_LOAD: Pfad schon aufgeloest"),
        ("zipdatei.rs", "let datei = std::fs::File::open(archiv)", "ZIP_*: die Befehle pruefen vorher mit datei_da"),
        ("sprache.rs", "let bytes = std::fs::read(&datei)", "SPEAK: die Datei, die `say` eben schrieb"),
    ];

    #[test]
    fn befehle_lesen_ueber_den_einen_weg() {
        let wurzel = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut funde = Vec::new();
        for d in DATEIEN {
            let text = std::fs::read_to_string(wurzel.join(d)).unwrap_or_default();
            for (nr, z) in text.lines().enumerate() {
                // Ab dem ersten Testmodul nichts mehr zaehlen.
                if z.trim_start().starts_with("#[cfg(test)]") { break; }
                let t = z.trim_start();
                if t.starts_with("//") { continue; }
                if !(z.contains("fs::read_to_string(") || z.contains("fs::read(") || z.contains("File::open(")) { continue; }
                if ERLAUBT.iter().any(|(f, stueck, _)| f == d && z.contains(stueck)) { continue; }
                funde.push(format!("{}:{}: {}", d, nr + 1, t));
            }
        }
        assert!(funde.is_empty(), "Dateien lesen ueber builtins::datei_lesen/datei_oeffnen/text_lesen (oder mit Grund in ERLAUBT):\n{}", funde.join("\n"));
    }
}
