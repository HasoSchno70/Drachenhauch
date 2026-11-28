//! USB-HID (USB_*) -- nativer Port von `drachenhauch/modules/usb.py` via
//! `hidapi`. Feature `usb`. USB_HANDLE = INTEGER-Index in einer VM-Vec.
//! Bytes <-> STRING via latin-1 (Codepoint 0..255 == ein Byte).
#![cfg(feature = "usb")]

use std::sync::{Mutex, OnceLock};

use hidapi::{HidApi, HidDevice};

/// `Mutex` statt `OnceLock<HidApi>` (frueher), weil `USB_LIST()` neu
/// angesteckte/entfernte Geraete nur sieht, wenn `refresh_devices(&mut self)`
/// aufgerufen werden kann -- ueber `OnceLock::get()` gibt es nie eine `&mut
/// HidApi`, `USB_LIST()` haette also strukturell fuer immer den Snapshot vom
/// allerersten Aufruf geliefert.
static API: OnceLock<Mutex<HidApi>> = OnceLock::new();

fn api() -> Result<&'static Mutex<HidApi>, String> {
    if let Some(a) = API.get() {
        return Ok(a);
    }
    let a = HidApi::new().map_err(|e| format!("USB: hidapi-Init fehlgeschlagen: {}", e))?;
    let _ = API.set(Mutex::new(a));
    API.get().ok_or_else(|| "USB: hidapi nicht verfuegbar".into())
}

/// Die Geraete samt HID-Pfad, je eins "VID:PID|Produkt|Hersteller|Pfad"
/// (USB_DEVICES) -- der Pfad ist, was USB_OPEN_PATH braucht; bis 2026.53
/// lieferte ihn kein Befehl.
pub fn geraete() -> Result<Vec<String>, String> {
    let mutex = api()?;
    let mut a = mutex.lock().map_err(|_| "USB: hidapi-Lock vergiftet".to_string())?;
    a.refresh_devices().map_err(|e| format!("USB_DEVICES: {}", e))?;
    Ok(a.device_list().map(|d| format!("{:04X}:{:04X}|{}|{}|{}", d.vendor_id(), d.product_id(),
        d.product_string().unwrap_or(""), d.manufacturer_string().unwrap_or(""),
        d.path().to_string_lossy())).collect())
}

pub fn list() -> Result<String, String> {
    let mutex = api()?;
    let mut a = mutex.lock().map_err(|_| "USB: hidapi-Lock vergiftet".to_string())?;
    // Ohne Refresh bliebe das immer der Geraete-Snapshot vom allerersten
    // USB_LIST()/USB_OPEN()-Aufruf -- neu angesteckte Geraete wuerden nie
    // auftauchen, entfernte nie verschwinden.
    a.refresh_devices().map_err(|e| format!("USB_LIST: {}", e))?;
    let mut lines = Vec::new();
    for d in a.device_list() {
        let prod = d.product_string().unwrap_or("");
        let manu = d.manufacturer_string().unwrap_or("");
        lines.push(format!("{:04X}:{:04X}|{}|{}", d.vendor_id(), d.product_id(), prod, manu));
    }
    Ok(lines.join("\n"))
}

pub fn open(vid: i64, pid: i64) -> Result<HidDevice, String> {
    // Review-Fund: `vid as u16`/`pid as u16` truncated einen ausserhalb
    // 0..=0xFFFF liegenden Wert lautlos -- USB_OPEN(&H10000, &H1234) haette
    // VID 0x0000 versucht (moeglicherweise ein VOELLIG ANDERES Geraet
    // getroffen), waehrend die Fehlermeldung im Misserfolgsfall trotzdem die
    // UNGETRUNCATEN Werte zeigte ("10000:1234 nicht gefunden") -- irrefuehrend
    // beim Debuggen, weil diese IDs nie tatsaechlich angefragt wurden.
    if !(0..=0xFFFF).contains(&vid) || !(0..=0xFFFF).contains(&pid) {
        return Err(format!("USB_OPEN: VID/PID muessen 0..0xFFFF sein (erhalten {:X}:{:X})", vid, pid));
    }
    let mutex = api()?;
    let a = mutex.lock().map_err(|_| "USB: hidapi-Lock vergiftet".to_string())?;
    a.open(vid as u16, pid as u16)
        .map_err(|e| format!("USB_OPEN: {:04X}:{:04X} nicht gefunden oder belegt ({})", vid, pid, e))
}

pub fn open_path(path: &str) -> Result<HidDevice, String> {
    let c = std::ffi::CString::new(path).map_err(|_| "USB_OPEN_PATH: ungueltiger Pfad".to_string())?;
    let mutex = api()?;
    let a = mutex.lock().map_err(|_| "USB: hidapi-Lock vergiftet".to_string())?;
    a.open_path(&c)
        .map_err(|e| format!("USB_OPEN_PATH: '{}' nicht erreichbar ({})", path, e))
}

/// Text als UTF-8 wie bei SERIAL_WRITE und NET_SEND (Regel 13; bis 2026.54
/// latin-1 -- einzelne Bytes schickt USB_WRITE_BYTES). Ein abgezogenes Geraet
/// ist kein Fehler: 0 Bytes gingen hinaus.
pub fn write(d: &HidDevice, data: &str) -> Result<i64, String> {
    Ok(d.write(data.as_bytes()).map(|n| n as i64).unwrap_or(0))
}

/// Obergrenze fuer USB_READ(dev, n, ...) -- ohne Cap loest ein versehentlich
/// riesiges `n` (Tippfehler, vertauschte Parameter mit timeout_ms) eine
/// Multi-GB-Allokation aus, die bei Fehlschlag den Prozess abbricht statt
/// einen fangbaren Fehler zu liefern.
const MAX_READ_BYTES: i64 = 64 * 1024 * 1024;

/// Bytes, wie sie sind (USB_WRITE_BYTES, BUFFER statt latin-1-Text).
pub fn write_bytes(d: &HidDevice, data: &[u8]) -> Result<i64, String> {
    Ok(d.write(data).map(|n| n as i64).unwrap_or(0))
}

/// Bis zu `n` Bytes als BUFFER (USB_READ_BYTES).
pub fn read_bytes(d: &HidDevice, n: i64, timeout_ms: i64) -> Result<Vec<u8>, String> {
    if n < 0 { return Err("USB_READ_BYTES: Anzahl muss >= 0 sein".into()); }
    if n > MAX_READ_BYTES {
        return Err(format!("USB_READ_BYTES: Anzahl {} ueberschreitet das Limit von {} Byte", n, MAX_READ_BYTES));
    }
    let mut buf = vec![0u8; n as usize];
    let t = timeout_ms.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    let got = d.read_timeout(&mut buf, t).map_err(|e| format!("USB_READ_BYTES: {}", e))?;
    buf.truncate(got);
    Ok(buf)
}

pub fn read(d: &HidDevice, n: i64, timeout_ms: i64) -> Result<String, String> {
    if n < 0 {
        return Err("USB_READ: Anzahl muss >= 0 sein".into());
    }
    if n > MAX_READ_BYTES {
        return Err(format!("USB_READ: Anzahl {} ueberschreitet das Limit von {} Byte", n, MAX_READ_BYTES));
    }
    let mut buf = vec![0u8; n as usize];
    // `timeout_ms as i32` waere ein truncating Cast -- ein Wert > i32::MAX
    // (~24,8 Tage in ms) wuerde unbemerkt ins Negative kippen und
    // ungewollt "blockiere fuer immer" ausloesen. Stattdessen clampen.
    let timeout_i32 = timeout_ms.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    let got = d.read_timeout(&mut buf, timeout_i32).map_err(|e| format!("USB_READ: {}", e))?;
    crate::kodierung::utf8_oder_fehler(&buf[..got], "USB_READ", "USB_READ_BYTES")
}

pub fn product(d: &HidDevice) -> String {
    d.get_product_string().ok().flatten().unwrap_or_default()
}
pub fn manufacturer(d: &HidDevice) -> String {
    d.get_manufacturer_string().ok().flatten().unwrap_or_default()
}
pub fn serial(d: &HidDevice) -> String {
    d.get_serial_number_string().ok().flatten().unwrap_or_default()
}
