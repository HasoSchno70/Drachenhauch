//! Networking-Modul (NET_*) ueber `std::net`. Feature `net` (nur stdlib).
//!
//! NET_LISTENER/NET_SOCKET/NET_UDP sind Handles (Index in VM-Vecs, getaggt
//! nach `handle.rs`). Sockets sind nicht-blockierend: ein Programm mit
//! Bildschleife fragt je Bild nach, statt zu warten. Text ist UTF-8.
#![cfg(feature = "net")]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

/// Obergrenze fuer NET_RECV/NET_UDP_RECV(sock, n) -- ohne Cap loest ein
/// versehentlich riesiges `n` (Tippfehler, vertauschte Parameter) eine
/// Multi-GB-Allokation aus, die bei Fehlschlag den Prozess abbricht statt
/// einen fangbaren Fehler zu liefern.
const MAX_READ_BYTES: i64 = 64 * 1024 * 1024;

pub struct NetSock {
    pub stream: TcpStream,
    pub peer_host: String,
    pub peer_port: i64,
    /// Von der Gegenseite sauber geschlossen (read() == 0) oder ein Recv/Send
    /// ist mit einem echten Fehler (nicht WouldBlock) fehlgeschlagen.
    pub connected: bool,
    /// Unvollstaendiger Rest eines Mehrbyte-UTF-8-Zeichens vom letzten RECV,
    /// das quer ueber zwei TCP-Reads verteilt ankam.
    pending: Vec<u8>,
}

/// Sauber schliessen ("lingering close"): erst die eigene Richtung beenden
/// (FIN), dann weiter lesen, was die Gegenseite noch schickt, bis sie selbst
/// schliesst -- hoechstens 2 s, in einem eigenen Faden, damit NET_CLOSE das
/// Spiel nicht anhaelt. Erst danach ist der Socket wirklich zu.
///
/// Der Grund: kommt an einem geschlossenen Socket noch etwas an (oder lag
/// noch Ungelesenes darin), bricht das Betriebssystem HART ab (RST), und die
/// Gegenseite verwirft, was wir ihr gerade noch geschickt hatten. Gemessen:
/// "BESETZT" senden und schliessen -- kam das "HALLO" des Gastes erst danach
/// an, fehlte beim Gast die Absage in 5 von 5 Versuchen (in der CI unter
/// Windows gesehen; nur das Ungelesene abzulesen, half dagegen nicht).
/// Gilt fuer NET_CLOSE und das Programmende.
impl Drop for NetSock {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Write);
        // Ein zweiter Griff auf DENSELBEN Socket haelt ihn offen, waehrend
        // der erste hier freigegeben wird.
        let Ok(rest) = self.stream.try_clone() else { return };
        std::thread::spawn(move || {
            let _ = rest.set_nonblocking(false);
            let _ = rest.set_read_timeout(Some(Duration::from_millis(100)));
            let ende = std::time::Instant::now() + Duration::from_secs(2);
            let mut buf = [0u8; 4096];
            let mut r = &rest;
            while std::time::Instant::now() < ende {
                match r.read(&mut buf) {
                    Ok(0) => break,                         // Gegenseite hat auch geschlossen
                    Ok(_) => continue,
                    Err(ref e) if would_block(e) => continue,
                    Err(_) => break,
                }
            }
        });
    }
}

impl NetSock {
    fn decode_chunk(&mut self, bytes: &[u8]) -> String {
        let mut data = std::mem::take(&mut self.pending);
        data.extend_from_slice(bytes);
        let (text, leftover) = crate::text_stream::decode_utf8_streaming(data);
        self.pending = leftover;
        text
    }
}

pub struct UdpSock {
    pub sock: UdpSocket,
    pub bound_port: i64,
    pub last_from: (String, i64),
}

fn would_block(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)
}

/// Die Gegenseite ist weg -- hart abgebrochen (RST), Programm beendet, Kabel
/// gezogen. Das ist ein ZUSTAND, kein Fehler des Programms: NET_RECV liefert
/// dann leer, NET_SEND 0, und NET_IS_CONNECTED wird FALSE (so stand es in der
/// Doku). Bis 2026-10-11 brach das Programm hier mit einem Laufzeitfehler ab
/// ("Eine vorhandene Verbindung wurde vom Remotehost geschlossen", 10054) --
/// ein Spielwirt starb, sobald sein Gast das Fenster schloss.
fn verbindung_weg(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::*;
    matches!(e.kind(), ConnectionReset | ConnectionAborted | BrokenPipe | NotConnected | UnexpectedEof)
}

pub fn set_timeout_tcp(s: &TcpStream, ms: i64) {
    if ms == 0 {
        let _ = s.set_nonblocking(true);
    } else if ms < 0 {
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(None);
        let _ = s.set_write_timeout(None);
    } else {
        let _ = s.set_nonblocking(false);
        let d = Some(Duration::from_millis(ms as u64));
        let _ = s.set_read_timeout(d);
        let _ = s.set_write_timeout(d);
    }
}

pub fn set_timeout_udp(s: &UdpSocket, ms: i64) {
    if ms == 0 {
        let _ = s.set_nonblocking(true);
    } else if ms < 0 {
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(None);
    } else {
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_millis(ms as u64)));
    }
}

/// Bind-Adresse aus dem optionalen `bind_addr`-Arg: leer -> alle IPv4-Interfaces
/// (bisheriges Default-Verhalten, unveraendert). `"::"` bindet einen reinen
/// IPv6-Listener/-Socket (z.B. fuer IPv6-Only-Netze) -- fuer "sowohl v4 als
/// auch v6" zwei Listener/Sockets auf demselben Port oeffnen (einen mit "",
/// einen mit "::"), echtes Dual-Stack-Binding braucht plattformspezifisches
/// IPV6_V6ONLY-Tuning und wird hier bewusst nicht per unsafe FFI nachgebaut.
fn resolve_bind_host(bind_addr: &str) -> &str {
    if bind_addr.is_empty() {
        "0.0.0.0"
    } else {
        bind_addr
    }
}

/// Ein Port liegt in 0..65535 (0 = das System waehlt). EINE Pruefung und
/// ein Wortlaut fuer alle NET-Befehle (bis 2026.53 englisch).
fn port_pruefen(port: i64, fn_: &str) -> Result<(), String> {
    // Verbinden und Senden brauchen ein Ziel 1..65535, Lauschen darf 0.
    let lauschen = matches!(fn_, "NET_TCP_LISTEN" | "NET_UDP_BIND");
    crate::argument::port(port, fn_, lauschen).map(|_| ())
}

pub fn listen(port: i64, bind_addr: &str) -> Result<(TcpListener, i64), String> {
    port_pruefen(port, "NET_TCP_LISTEN")?;
    let host = resolve_bind_host(bind_addr);
    let l = TcpListener::bind((host, port as u16))
        .map_err(|e| format!("NET_TCP_LISTEN: {}", e))?;
    l.set_nonblocking(true).ok();
    let actual = l.local_addr().map(|a| a.port() as i64).unwrap_or(port);
    Ok((l, actual))
}

pub fn accept(l: &TcpListener) -> Result<Option<NetSock>, String> {
    match l.accept() {
        Ok((stream, addr)) => {
            stream.set_nonblocking(true).ok();
            Ok(Some(NetSock {
                stream,
                peer_host: addr.ip().to_string(),
                peer_port: addr.port() as i64,
                connected: true,
                pending: Vec::new(),
            }))
        }
        Err(ref e) if would_block(e) => Ok(None),
        Err(e) => Err(format!("NET_TCP_ACCEPT: {}", e)),
    }
}

pub fn connect(host: &str, port: i64) -> Result<NetSock, String> {
    port_pruefen(port, "NET_TCP_CONNECT")?;
    // Alle Adressen des Namens (verbinden.rs) -- bis 2026.53 nur die erste,
    // und "localhost" fand unter Windows einen Dienst auf IPv4 nicht.
    let stream = crate::verbinden::tcp(host, port as u16, crate::verbinden::aufbau(), "NET_TCP_CONNECT")?;
    stream.set_nonblocking(true).ok();
    Ok(NetSock {
        stream,
        peer_host: host.to_string(),
        peer_port: port,
        connected: true,
        pending: Vec::new(),
    })
}

pub fn send(s: &mut NetSock, text: &str) -> Result<i64, String> {
    send_bytes(s, text.as_bytes())
}

pub fn recv(s: &mut NetSock, n: i64) -> Result<String, String> {
    if n <= 0 {
        return Err("NET_RECV: max_bytes muss > 0 sein".into());
    }
    if n > MAX_READ_BYTES {
        return Err(format!("NET_RECV: max_bytes {} ueberschreitet das Limit von {} Byte", n, MAX_READ_BYTES));
    }
    let mut buf = vec![0u8; n as usize];
    match s.stream.read(&mut buf) {
        Ok(0) => {
            // Gegenseite hat die Verbindung sauber geschlossen (TCP-FIN).
            s.connected = false;
            Ok(String::new())
        }
        Ok(got) => Ok(s.decode_chunk(&buf[..got])),
        Err(ref e) if would_block(e) => Ok(String::new()),
        Err(ref e) if verbindung_weg(e) => { s.connected = false; Ok(String::new()) }
        Err(e) => {
            s.connected = false;
            Err(format!("NET_RECV: {}", e))
        }
    }
}

/// Rohe Bytes senden -- fuer Binaerprotokolle und Daten, die kein UTF-8 sind
/// (ein Bild, eine gepackte Datei, ein Geraet mit eigenem Format).
pub fn send_bytes(s: &mut NetSock, bytes: &[u8]) -> Result<i64, String> {
    if !s.connected { return Ok(0); }
    match s.stream.write(bytes) {
        Ok(n) => Ok(n as i64),
        Err(ref e) if would_block(e) => Ok(0),
        Err(ref e) if verbindung_weg(e) => { s.connected = false; Ok(0) }
        Err(e) => {
            s.connected = false;
            Err(format!("NET_SEND: {}", e))
        }
    }
}

/// Rohe Bytes empfangen, ohne UTF-8-Dekodierung. Was ein vorheriges NET_RECV
/// als angefangenes Mehrbyte-Zeichen zurueckgehalten hat, kommt ZUERST -- sonst
/// ginge beim Wechsel von Text auf Bytes ein Stueck des Stroms verloren.
pub fn recv_bytes(s: &mut NetSock, n: i64) -> Result<Vec<u8>, String> {
    if n <= 0 {
        return Err("NET_RECV_BYTES: max_bytes muss > 0 sein".into());
    }
    if n > MAX_READ_BYTES {
        return Err(format!("NET_RECV_BYTES: max_bytes {} ueberschreitet das Limit von {} Byte", n, MAX_READ_BYTES));
    }
    let mut raus = std::mem::take(&mut s.pending);
    if raus.len() >= n as usize {
        s.pending = raus.split_off(n as usize);
        return Ok(raus);
    }
    let mut buf = vec![0u8; n as usize - raus.len()];
    match s.stream.read(&mut buf) {
        Ok(0) => { s.connected = false; Ok(raus) }
        Ok(got) => { raus.extend_from_slice(&buf[..got]); Ok(raus) }
        Err(ref e) if would_block(e) => Ok(raus),
        Err(ref e) if verbindung_weg(e) => { s.connected = false; Ok(raus) }
        Err(e) => {
            s.connected = false;
            if raus.is_empty() { Err(format!("NET_RECV_BYTES: {}", e)) } else { Ok(raus) }
        }
    }
}

pub fn is_connected(s: &NetSock) -> bool {
    s.connected
}

/// Die eigenen Adressen im Netz: IPv4 zuerst, ohne die des Rechners selbst
/// (127.0.0.1) und ohne die, die nur am eigenen Kabel gelten (169.254.*,
/// fe80::) -- mit beiden kann ein Mitspieler nichts anfangen.
pub fn eigene_adressen() -> Vec<String> {
    ordnen(if_addrs::get_if_addrs().map(|l| l.into_iter().map(|i| i.ip()).collect()).unwrap_or_default())
}

fn ordnen(ips: Vec<std::net::IpAddr>) -> Vec<String> {
    let mut v: Vec<std::net::IpAddr> = ips.into_iter().filter(|ip| match ip {
        std::net::IpAddr::V4(a) => !a.is_loopback() && !a.is_link_local() && !a.is_unspecified(),
        std::net::IpAddr::V6(a) => !a.is_loopback() && !a.is_unspecified() && (a.segments()[0] & 0xffc0) != 0xfe80,
    }).collect();
    v.sort_by_key(|ip| ip.is_ipv6());
    let mut aus: Vec<String> = Vec::new();
    for ip in v { let t = ip.to_string(); if !aus.contains(&t) { aus.push(t); } }
    aus
}

/// Die eine Adresse, unter der andere diesen Rechner erreichen: die des
/// Netzes, ueber das er hinausgeht. `connect` an einem UDP-Socket sendet
/// nichts, es waehlt nur den Weg (192.0.2.1 ist eine Adresse fuer
/// Beispiele). Ohne Weg hinaus die erste der Liste; ohne Netz leer.
pub fn eigene_adresse() -> String {
    let weg = UdpSocket::bind(("0.0.0.0", 0)).and_then(|s| { s.connect(("192.0.2.1", 9))?; s.local_addr() });
    let gewaehlt = weg.map(|a| ordnen(vec![a.ip()])).unwrap_or_default();
    gewaehlt.into_iter().chain(eigene_adressen()).next().unwrap_or_default()
}

/// Rundruf (`255.255.255.255`, `192.168.178.255`) erlauben: ohne SO_BROADCAST
/// lehnt das System ihn ab (Windows 10013, Linux 13), und Mitspieler im
/// eigenen Netz liessen sich nicht finden. Bis 2026.62 fehlte es hier,
/// OSC_OPEN hatte es schon. An andere Adressen aendert es nichts.
fn rundruf_erlauben(s: &UdpSocket) {
    s.set_broadcast(true).ok();
}

pub fn udp_bind(port: i64, bind_addr: &str) -> Result<UdpSock, String> {
    port_pruefen(port, "NET_UDP_BIND")?;
    let host = resolve_bind_host(bind_addr);
    let s = UdpSocket::bind((host, port as u16)).map_err(|e| format!("NET_UDP_BIND: {}", e))?;
    s.set_nonblocking(true).ok();
    rundruf_erlauben(&s);
    let actual = s.local_addr().map(|a| a.port() as i64).unwrap_or(port);
    Ok(UdpSock { sock: s, bound_port: actual, last_from: (String::new(), 0) })
}

pub fn udp_open() -> Result<UdpSock, String> {
    let s = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| format!("NET_UDP_OPEN: {}", e))?;
    s.set_nonblocking(true).ok();
    rundruf_erlauben(&s);
    Ok(UdpSock { sock: s, bound_port: 0, last_from: (String::new(), 0) })
}

pub fn udp_send(s: &UdpSock, host: &str, port: i64, text: &str) -> Result<i64, String> {
    udp_send_bytes(s, host, port, text.as_bytes())
}

/// Ein Datagramm aus rohen Bytes -- Spielstaende, Kommazahlen, alles, was
/// kein UTF-8 ist. NET_UDP_SEND nimmt dafuer einen BUFFER.
pub fn udp_send_bytes(s: &UdpSock, host: &str, port: i64, bytes: &[u8]) -> Result<i64, String> {
    // Review-Fund: `(host, port).to_socket_addrs()` (versteckt hinter dem
    // Tupel-ToSocketAddrs-Impl, den send_to hier nutzt) macht einen
    // SYNCHRONEN, nicht abbrechbaren OS-Resolver-Aufruf VOR jedem einzelnen
    // Datagramm -- genau das, wofuer NET_TCP_CONNECT extra
    // resolve_with_timeout() bekommen hat ("ein haengender/langsamer DNS-
    // Server soll NET_TCP_CONNECT nicht den Game-Loop einfrieren lassen").
    // Bei einer hostname-basierten UDP-Position-Sync (dokumentiertes 30-Hz-
    // Beispiel) haette ein antwortloser DNS-Server das Spiel bei JEDEM
    // Frame kurz eingefroren. Port wurde ausserdem gar nicht validiert
    // (NET_UDP_SEND(s,"host",70000,"x") sendete lautlos an Port 4464).
    port_pruefen(port, "NET_UDP_SEND")?;
    // Eine Adresse derselben Art wie der eigene Socket: ein IPv4-Socket kann
    // nicht an `::1` senden (die erste Adresse von "localhost" unter Windows).
    let alle = crate::verbinden::adressen(host, port as u16, "NET_UDP_SEND")?;
    let v4 = s.sock.local_addr().map(|a| a.is_ipv4()).unwrap_or(true);
    let addr = alle.iter().copied().find(|a| a.is_ipv4() == v4).unwrap_or(alle[0]);
    s.sock.send_to(bytes, addr)
        .map(|n| n as i64)
        .map_err(|e| format!("NET_UDP_SEND: {}", e))
}

pub fn udp_recv(s: &mut UdpSock, n: i64) -> Result<String, String> {
    let bytes = udp_recv_bytes(s, n, "NET_UDP_RECV")?;
    // Ein UDP-Datagramm kommt immer komplett-oder-gar-nicht an -- der
    // einzige Fall fuer einen unvollstaendigen Zeichen-Rest ist ein zu
    // kleiner `max_bytes`-Puffer, der das Datagramm abschneidet. Dieser
    // Rest wird verworfen statt in ein naechstes (unabhaengiges!)
    // Datagramm hineingemischt zu werden.
    let (text, _leftover) = crate::text_stream::decode_utf8_streaming(bytes);
    Ok(text)
}

/// Ein Datagramm als rohe Bytes (leer = keins da).
///
/// **Windows meldet beim Lesen, was beim Senden schiefging:** ging ein
/// Datagramm an einen Port, an dem niemand lauscht, kommt die ICMP-Antwort
/// als WSAECONNRESET (10054) beim NAECHSTEN recv_from an -- ein Spielwirt,
/// dessen Gast gegangen ist, brach so mit einem Laufzeitfehler ab. Fuer UDP
/// heisst das nur "ein frueheres Paket kam nicht an", und das sagt UDP
/// ohnehin nicht zu: weiterlesen.
pub fn udp_recv_bytes(s: &mut UdpSock, n: i64, fn_: &str) -> Result<Vec<u8>, String> {
    if n <= 0 {
        return Err(format!("{}: max_bytes muss > 0 sein", fn_));
    }
    if n > MAX_READ_BYTES {
        return Err(format!("{}: max_bytes {} ueberschreitet das Limit von {} Byte", fn_, n, MAX_READ_BYTES));
    }
    let mut buf = vec![0u8; n as usize];
    for _ in 0..64 {
        match s.sock.recv_from(&mut buf) {
            Ok((got, addr)) => {
                s.last_from = (addr.ip().to_string(), addr.port() as i64);
                buf.truncate(got);
                return Ok(buf);
            }
            Err(ref e) if would_block(e) => return Ok(Vec::new()),
            Err(ref e) if verbindung_weg(e) => continue,
            Err(e) => return Err(format!("{}: {}", fn_, e)),
        }
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigene_adressen_ohne_die_unbrauchbaren() {
        let ips = ["::1", "fe80::1", "2001:db8::5", "127.0.0.1", "169.254.3.4", "192.168.0.7", "10.0.0.2", "192.168.0.7"];
        assert_eq!(ordnen(ips.iter().map(|s| s.parse().unwrap()).collect()), ["192.168.0.7", "10.0.0.2", "2001:db8::5"]);
    }
}
