//! TLS fuer die Netz-Module: EIN Strom (Klartext oder TLS) und EIN Aufbau.
//!
//! Bis 2026.53 stand derselbe Code viermal da -- websocket.rs, mqtt.rs,
//! smtp.rs (je ein eigenes `enum Strom` samt Read/Write) und db.rs (die
//! Konfiguration) --, mit kleinen Abweichungen bei Wurzeln und Meldungen
//! (Bericht A15). Der Anbieter wird ausdruecklich genannt statt ueber
//! `ClientConfig::builder()` geraten: waeren einmal zwei Krypto-Anbieter im
//! Baum, liefe der Ratepfad in einen Absturz.

// Mit http allein (ohne net/smtp/pg) braucht html.rs nur `anbieter()`.
#![cfg_attr(not(any(feature = "net", feature = "smtp", feature = "pg")), allow(dead_code, unused_imports))]

#[cfg(any(feature = "net", feature = "smtp"))]
use std::io::{Read, Write};
#[cfg(any(feature = "net", feature = "smtp"))]
use std::net::TcpStream;
use std::sync::Arc;

#[cfg(any(feature = "net", feature = "smtp"))]
/// Klartext oder TLS -- der Rest des Codes soll den Unterschied nicht sehen.
pub enum Strom {
    Klar(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

#[cfg(any(feature = "net", feature = "smtp"))]
impl Strom {
    /// Der TCP-Strom darunter (Fristen, Abschalten, nicht-blockierend).
    pub fn tcp(&self) -> &TcpStream {
        match self { Strom::Klar(s) => s, Strom::Tls(s) => s.get_ref() }
    }

    /// Auf TLS hochschalten (SMTP STARTTLS).
    #[cfg_attr(not(feature = "smtp"), allow(dead_code))]
    pub fn verschluesseln(self, host: &str, fn_: &str) -> Result<Strom, String> {
        match self {
            Strom::Klar(tcp) => strom(tcp, host, None, fn_),
            Strom::Tls(_) => Err(format!("{}die Verbindung ist bereits verschluesselt", praefix(fn_))),
        }
    }
}

#[cfg(any(feature = "net", feature = "smtp"))]
impl Read for Strom {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        match self { Strom::Klar(s) => s.read(b), Strom::Tls(s) => s.read(b) }
    }
}

#[cfg(any(feature = "net", feature = "smtp"))]
impl Write for Strom {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        match self { Strom::Klar(s) => s.write(b), Strom::Tls(s) => s.write(b) }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self { Strom::Klar(s) => s.flush(), Strom::Tls(s) => s.flush() }
    }
}

fn praefix(fn_: &str) -> String {
    if fn_.is_empty() { String::new() } else { format!("{}: ", fn_) }
}

/// Die Wurzeln, denen TLS glaubt: ohne eigene CA die von webpki-roots, mit
/// `ca` NUR die aus dieser PEM-Datei (ein Broker mit selbst ausgestelltem
/// Zertifikat).
pub fn wurzeln(ca: Option<&str>, fn_: &str) -> Result<rustls::RootCertStore, String> {
    match ca {
        None => {
            let mut w = rustls::RootCertStore::empty();
            w.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            Ok(w)
        }
        Some(pfad) => ca_lesen(pfad, fn_).map(|(w, _)| w),
    }
}

/// Die Zertifikate einer eigenen CA-Datei, geprueft wie bei `wurzeln` --
/// fuer HTTP, dessen Client (ureq) seine Wurzeln als Liste nimmt statt als
/// rustls-Konfiguration.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
pub fn ca_zertifikate(pfad: &str, fn_: &str)
    -> Result<Vec<rustls::pki_types::CertificateDer<'static>>, String>
{
    ca_lesen(pfad, fn_).map(|(_, z)| z)
}

/// Liest eine CA-Datei (PEM): die Wurzeln und die Zertifikate selbst.
fn ca_lesen(pfad: &str, fn_: &str)
    -> Result<(rustls::RootCertStore, Vec<rustls::pki_types::CertificateDer<'static>>), String>
{
    use rustls::pki_types::pem::PemObject;
    let p = praefix(fn_);
    let daten = std::fs::read(pfad).map_err(|e| format!("{}CA-Datei {}: {}", p, pfad, e))?;
    let mut w = rustls::RootCertStore::empty();
    let mut alle = Vec::new();
    for z in rustls::pki_types::CertificateDer::pem_slice_iter(&daten) {
        let z = z.map_err(|e| format!("{}CA-Datei {}: {:?}", p, pfad, e))?;
        w.add(z.clone()).map_err(|e| format!("{}CA-Datei {}: {}", p, pfad, e))?;
        alle.push(z);
    }
    if alle.is_empty() {
        return Err(format!("{}in der CA-Datei {} steht kein Zertifikat (erwartet PEM, -----BEGIN CERTIFICATE-----)", p, pfad));
    }
    Ok((w, alle))
}

/// Der Krypto-Anbieter aller TLS-Verbindungen: ring.
///
/// rustls 0.23.48 markiert `ring::default_provider` als veraltet, weil ring
/// keine Post-Quanten-Schluesselvereinbarung kann. Der empfohlene Ersatz
/// aws-lc-rs braeuchte eine C-Toolchain (cmake, nasm) -- dieselbe Abwaegung,
/// die ureq und mysql (`rustls-tls-ring`) getroffen haben. Darum bleibt es bei
/// ring, und die Warnung ist hier an EINER Stelle abgeschaltet.
#[allow(deprecated)]
pub fn anbieter() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// Die Konfiguration eines Clients mit diesen Wurzeln.
pub fn konfig(w: rustls::RootCertStore, fn_: &str) -> Result<rustls::ClientConfig, String> {
    Ok(rustls::ClientConfig::builder_with_provider(Arc::new(anbieter()))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("{}TLS liess sich nicht einrichten: {}", praefix(fn_), e))?
        .with_root_certificates(w)
        .with_no_client_auth())
}

#[cfg(any(feature = "net", feature = "smtp"))]
/// Einen TCP-Strom in TLS packen (Servername `name`, Wurzeln wie `wurzeln`).
pub fn strom(tcp: TcpStream, name: &str, ca: Option<&str>, fn_: &str) -> Result<Strom, String> {
    let k = konfig(wurzeln(ca, fn_)?, fn_)?;
    let p = praefix(fn_);
    let sn = rustls::pki_types::ServerName::try_from(name.to_string())
        .map_err(|_| format!("{}{:?} ist kein gueltiger Servername fuer TLS", p, name))?;
    let v = rustls::ClientConnection::new(Arc::new(k), sn)
        .map_err(|e| format!("{}TLS-Verbindung fehlgeschlagen: {}", p, e))?;
    Ok(Strom::Tls(Box::new(rustls::StreamOwned::new(v, tcp))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdatei(name: &str, inhalt: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dh_tls_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(name);
        std::fs::write(&p, inhalt).unwrap();
        p
    }

    #[test]
    fn ohne_ca_die_mitgelieferten_wurzeln() {
        let w = wurzeln(None, "T").unwrap();
        assert!(!w.is_empty());
        assert_eq!(w.len(), webpki_roots::TLS_SERVER_ROOTS.len());
        assert!(konfig(w, "T").is_ok());
    }

    #[test]
    fn pem_ohne_zertifikat_ist_fehler() {
        let p = tempdatei("leer.pem", "nur Text, kein PEM-Block\n");
        let pfad = p.to_string_lossy().into_owned();
        let e = wurzeln(Some(&pfad), "MQTT_CONNECT").err().unwrap();
        assert!(e.starts_with("MQTT_CONNECT: "), "{}", e);
        assert!(e.contains("kein Zertifikat") && e.contains(&pfad), "{}", e);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn fehlende_datei_ist_fehler() {
        let p = std::env::temp_dir().join("dh_tls_gibt_es_nicht_42.pem");
        let pfad = p.to_string_lossy().into_owned();
        let e = wurzeln(Some(&pfad), "").err().unwrap();
        // ohne Befehlsnamen kein Praefix
        assert!(e.starts_with("CA-Datei "), "{}", e);
        assert!(e.contains(&pfad), "{}", e);
    }
}
