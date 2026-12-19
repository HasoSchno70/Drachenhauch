//! Serielle Schnittstelle (SERIAL_*) -- nativer Port von
//! `drachenhauch/modules/serial.py` via `serialport`. Feature `serial`.
//! SERIAL_HANDLE = INTEGER-Index in einer VM-Vec.
#![cfg(feature = "serial")]

use std::io::{Read, Write};
use std::time::Duration;

use serialport::SerialPort;

/// Obergrenze fuer SERIAL_READ(port, n) -- ohne Cap loest ein versehentlich
/// riesiges `n` (Tippfehler, vertauschte Parameter) eine Multi-GB-Allokation
/// aus, die bei Fehlschlag den Prozess abbricht statt einen fangbaren Fehler
/// zu liefern (dasselbe Muster wie bei net.rs/usb.rs).
const MAX_READ_BYTES: i64 = 64 * 1024 * 1024;

pub struct Port {
    conn: Box<dyn SerialPort>,
    /// Unvollstaendiger Rest eines Mehrbyte-UTF-8-Zeichens vom letzten READ,
    /// das quer ueber zwei Reads verteilt ankam (gleiches Muster wie
    /// `net::NetSock::pending` -- siehe `crate::net::decode_utf8_streaming`
    /// fuer die Begruendung).
    pending: Vec<u8>,
    /// Was SERIAL_SET_DTR/_RTS zuletzt gesetzt haben (die Ausgangsleitungen
    /// lassen sich nicht zuruecklesen) -- SERIAL_GET_DTR/_RTS liefern es.
    dtr: bool,
    rts: bool,
}

pub fn ports() -> String {
    port_liste().join(", ")
}

/// Die Ports als Liste (SERIAL_DEVICES liefert sie als ARRAY OF STRING).
pub fn port_liste() -> Vec<String> {
    match serialport::available_ports() {
        Ok(list) => list.iter().map(|p| p.port_name.clone()).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn open(port: &str, baud: i64) -> Result<Port, String> {
    let conn = oeffnen(port, baud, Duration::from_secs(1)).map_err(|e| format!("SERIAL_OPEN: {}", e))?;
    Ok(Port { conn, pending: Vec::new(), dtr: true, rts: true })
}

/// Einen Port oeffnen, mit DTR und RTS an -- wie pyserial, der serielle
/// Monitor der Arduino IDE und Linux/macOS beim Oeffnen von selbst. Die Crate
/// schaltet DTR unter Windows sonst AUS, und Boards mit eigenem USB (UNO R4,
/// Leonardo, Micro, ESP32-S3, Pico) schicken dem Rechner dann nichts: ihre
/// USB-Schnittstelle wartet auf DTR. Bis 2026.60 kamen so unter Windows
/// keine Antworten an, waehrend das Senden ging (Fund beim Leuchtfeld).
/// RTS gehoert dazu: an ESP32-Boards mit Reset-Schaltung haelt DTR ohne RTS
/// IO0 unten, und der naechste Reset startete im Lademodus. Auch FIRMATA_OPEN
/// oeffnet hierueber.
pub fn oeffnen(port: &str, baud: i64, frist: Duration) -> serialport::Result<Box<dyn SerialPort>> {
    let mut conn = serialport::new(port, baud as u32)
        .timeout(frist)
        .dtr_on_open(true)
        .open()?;
    let _ = conn.write_request_to_send(true);
    Ok(conn)
}

/// SERIAL_SET_DTR / SERIAL_SET_RTS: die Steuerleitungen von Hand, etwa um
/// ein Board zurueckzusetzen (DTR kurz aus und wieder an).
pub fn set_dtr(p: &mut Port, an: bool) -> Result<(), String> {
    p.conn.write_data_terminal_ready(an).map_err(|e| format!("SERIAL_SET_DTR: {}", e))?;
    p.dtr = an;
    Ok(())
}

pub fn set_rts(p: &mut Port, an: bool) -> Result<(), String> {
    p.conn.write_request_to_send(an).map_err(|e| format!("SERIAL_SET_RTS: {}", e))?;
    p.rts = an;
    Ok(())
}

pub fn dtr(p: &Port) -> bool { p.dtr }
pub fn rts(p: &Port) -> bool { p.rts }

// Senden ueber eine Verbindung, die abriss (Kabel gezogen), ist kein
// Fehler: 0 Bytes gingen hinaus -- wie NET_SEND (Regel 13; bis 2026.54 ein
// Abbruch, waehrend NET_SEND 0 lieferte, Bericht 2, C5).
pub fn write(p: &mut Port, s: &str) -> Result<i64, String> {
    Ok(p.conn.write(s.as_bytes()).map(|n| n as i64).unwrap_or(0))
}

/// Bytes, wie sie sind (SERIAL_WRITE_BYTES) -- SERIAL_WRITE schickt Text
/// als UTF-8, `CHR$(200)` gingen dort als zwei Bytes hinaus.
pub fn write_bytes(p: &mut Port, d: &[u8]) -> Result<i64, String> {
    Ok(p.conn.write(d).map(|n| n as i64).unwrap_or(0))
}

/// Bis zu `n` Bytes, wie sie kommen (SERIAL_READ_BYTES) -- SERIAL_READ
/// dekodiert UTF-8 und machte aus 0xFF ein U+FFFD. Was SERIAL_READ als
/// halbes Zeichen zurueckhielt, kommt zuerst.
pub fn read_bytes(p: &mut Port, n: i64) -> Result<Vec<u8>, String> {
    if n < 0 { return Err("SERIAL_READ_BYTES: Anzahl muss >= 0 sein".into()); }
    if n > MAX_READ_BYTES {
        return Err(format!("SERIAL_READ_BYTES: Anzahl {} ueberschreitet das Limit von {} Byte", n, MAX_READ_BYTES));
    }
    let mut out = std::mem::take(&mut p.pending);
    if out.len() >= n as usize { p.pending = out.split_off(n as usize); return Ok(out); }
    let mut buf = vec![0u8; n as usize - out.len()];
    match p.conn.read(&mut buf) {
        Ok(got) => { out.extend_from_slice(&buf[..got]); Ok(out) }
        Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => Ok(out),
        Err(e) => Err(format!("SERIAL_READ_BYTES: {}", e)),
    }
}

pub fn read(p: &mut Port, n: i64) -> Result<String, String> {
    if n < 0 {
        return Err("SERIAL_READ: Anzahl muss >= 0 sein".into());
    }
    if n > MAX_READ_BYTES {
        return Err(format!("SERIAL_READ: Anzahl {} ueberschreitet das Limit von {} Byte", n, MAX_READ_BYTES));
    }
    let mut buf = vec![0u8; n as usize];
    match p.conn.read(&mut buf) {
        Ok(got) => {
            let mut data = std::mem::take(&mut p.pending);
            data.extend_from_slice(&buf[..got]);
            let (text, leftover) = crate::text_stream::decode_utf8_streaming(data);
            p.pending = leftover;
            Ok(text)
        }
        Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => Ok(String::new()),
        Err(e) => Err(format!("SERIAL_READ: {}", e)),
    }
}

pub fn readline(p: &mut Port) -> Result<String, String> {
    let mut out: Vec<u8> = std::mem::take(&mut p.pending);
    let mut byte = [0u8; 1];
    loop {
        match p.conn.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                out.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => break,
            Err(e) => return Err(format!("SERIAL_READLINE: {}", e)),
        }
    }
    // Anders als SERIAL_READ liest READLINE bis zu einem Zeilenende (oder
    // Timeout) durch -- ein an einer Zwischenpause zerschnittenes Zeichen ist
    // hier kein Dauerzustand, daher genuegt eine einmalige lossy Dekodierung
    // OHNE Rest fuer den naechsten Aufruf aufzuheben (sonst wuerde ein echt
    // kaputtes letztes Byte vor einem Timeout den naechsten READLINE-Aufruf
    // unbemerkt verunreinigen). Das Zeilenende faellt nach der Regel aller
    // Zeilenleser weg -- bis 2026.54 kam die Zeile MIT "\r\n" (Bericht 3, F9).
    crate::kodierung::zeilenende_ab(&mut out);
    Ok(String::from_utf8_lossy(&out).into_owned())
}

pub fn available(p: &Port) -> Result<i64, String> {
    p.conn.bytes_to_read().map(|n| n as i64).map_err(|e| format!("SERIAL_AVAILABLE: {}", e))
}

pub fn flush(p: &Port) {
    let _ = p.conn.clear(serialport::ClearBuffer::All);
}

/// SERIAL_SET_TIMEOUT: ms nach `argument::frist` (0 = nicht warten,
/// `OHNE_FRIST_MS` = ohne Frist).
pub fn set_timeout_ms(p: &mut Port, ms: u64) {
    let _ = p.conn.set_timeout(Duration::from_millis(ms));
}

pub fn set_timeout(p: &mut Port, secs: f64) {
    // secs.max(0.0) faengt NaN ab (Rust: max() mit NaN liefert den anderen
    // Operanden), aber NICHT +Infinity -- Duration::from_secs_f64 dort wuerde
    // panicen (gleiche Bug-Klasse wie BT_SCAN mit NaN/Infinity-Timeout).
    // Review-Fund: das faengt auch NUR NaN/Infinity ab, nicht einen riesigen
    // aber ENDLICHEN Wert (z.B. 1e300) -- Duration::from_secs_f64 paniked
    // auch dafuer ("value is either too big or NaN"). 1h ist bereits weit
    // jenseits jedes sinnvollen Timeouts, deckelt aber diesen Fall mit ab.
    let clamped = if secs.is_finite() { secs.clamp(0.0, 3600.0) } else { 0.0 };
    let _ = p.conn.set_timeout(Duration::from_secs_f64(clamped));
}
