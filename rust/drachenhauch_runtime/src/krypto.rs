//! Verschluesseln im Speicher (`CRYPTO_*`): Argon2id macht aus einem Passwort
//! einen Schluessel, XChaCha20-Poly1305 verschluesselt. Dateien hinter einem
//! Passwort sind Sache des Moduls `vault`.
//!
//! ```text
//!  4  "DHC" und die Fassung 1
//!  1  Art: 0 = mit einem Schluessel, 1 = mit einem Passwort
//! 16  Salz (nur Art 1)
//! 24  Nonce
//!  n  Inhalt, verschluesselt, und 16 Byte Pruefwert
//! ```
//!
//! Alles vor der Nonce geht als Zusatz in den Pruefwert ein. Der Aufwand von
//! Argon2id steht NICHT in den Daten, er haengt an der Fassung: sonst bestimmte
//! eine fremde Nachricht, wie viel Speicher und Zeit das Entschluesseln kostet.
//! Wer ihn aendert, zaehlt die Fassung hoch und liest die alte weiter.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

const MARKE: &[u8; 4] = b"DHC\x01";
const MIT_SCHLUESSEL: u8 = 0;
const MIT_PASSWORT: u8 = 1;
const SALZ: usize = 16;
const NONCE: usize = 24;
const PRUEFWERT: usize = 16;
/// Was das Verschluesseln hoechstens dazutut.
pub const ZUSATZ: usize = MARKE.len() + 1 + SALZ + NONCE + PRUEFWERT;
pub const SCHLUESSEL: usize = 32;
/// Argon2 nimmt kein kuerzeres Salz.
pub const SALZ_MINDESTENS: usize = 8;

const SPEICHER_KIB: u32 = 64 * 1024;
const DURCHGAENGE: u32 = 3;

pub enum Geheimnis {
    Passwort(Zeroizing<Vec<u8>>),
    Schluessel(Zeroizing<[u8; SCHLUESSEL]>),
}

pub fn aus_passwort(passwort: &[u8], salz: &[u8]) -> Result<Zeroizing<[u8; SCHLUESSEL]>, String> {
    let p = Params::new(SPEICHER_KIB, DURCHGAENGE, 1, Some(SCHLUESSEL)).map_err(|e| e.to_string())?;
    let mut s = Zeroizing::new([0u8; SCHLUESSEL]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
        .hash_password_into(passwort, salz, &mut s[..])
        .map_err(|e| format!("der Schluessel laesst sich nicht ableiten: {}", e))?;
    Ok(s)
}

fn chiffre(s: &[u8; SCHLUESSEL]) -> XChaCha20Poly1305 { XChaCha20Poly1305::new(s.into()) }

pub fn verschluesseln(inhalt: &[u8], geheimnis: &Geheimnis) -> Result<Vec<u8>, String> {
    let mut zufall = [0u8; SALZ + NONCE];
    getrandom::fill(&mut zufall).map_err(|e| format!("Zufallsquelle des Systems nicht verfuegbar: {}", e))?;
    mit_zufall(inhalt, geheimnis, &zufall)
}

fn mit_zufall(inhalt: &[u8], geheimnis: &Geheimnis, zufall: &[u8; SALZ + NONCE]) -> Result<Vec<u8>, String> {
    let (salz, nonce) = zufall.split_at(SALZ);
    let nonce: [u8; NONCE] = nonce.try_into().expect("feste Laenge");
    let mut aus = Vec::with_capacity(inhalt.len() + ZUSATZ);
    aus.extend_from_slice(MARKE);
    let abgeleitet;
    let schluessel = match geheimnis {
        Geheimnis::Schluessel(s) => { aus.push(MIT_SCHLUESSEL); s }
        Geheimnis::Passwort(p) => {
            aus.push(MIT_PASSWORT);
            aus.extend_from_slice(salz);
            abgeleitet = aus_passwort(p, salz)?;
            &abgeleitet
        }
    };
    let c = chiffre(schluessel)
        .encrypt(&XNonce::from(nonce), Payload { msg: inhalt, aad: &aus })
        .map_err(|_| "Verschluesseln misslungen".to_string())?;
    aus.extend_from_slice(&nonce);
    aus.extend_from_slice(&c);
    Ok(aus)
}

pub fn entschluesseln(daten: &[u8], geheimnis: &Geheimnis) -> Result<Vec<u8>, String> {
    const FREMD: &str = "das sind keine mit CRYPTO_ENCRYPT verschluesselten Daten";
    if daten.len() < MARKE.len() + 1 || daten[..3] != MARKE[..3] { return Err(FREMD.into()); }
    if daten[3] != MARKE[3] {
        return Err("die Daten kommen aus einer neueren Fassung von Drachenhauch".into());
    }
    let art = daten[4];
    let kopf = MARKE.len() + 1 + match art { MIT_SCHLUESSEL => 0, MIT_PASSWORT => SALZ, _ => return Err(FREMD.into()) };
    if daten.len() < kopf + NONCE + PRUEFWERT { return Err("die Daten sind unvollstaendig".into()); }
    let abgeleitet;
    let (schluessel, falsch) = match (art, geheimnis) {
        (MIT_SCHLUESSEL, Geheimnis::Schluessel(s)) => (s, "falscher Schluessel oder veraenderte Daten"),
        (MIT_PASSWORT, Geheimnis::Passwort(p)) => {
            abgeleitet = aus_passwort(p, &daten[MARKE.len() + 1..kopf])?;
            (&abgeleitet, "falsches Passwort oder veraenderte Daten")
        }
        (MIT_SCHLUESSEL, _) => return Err("verschluesselt wurde mit einem Schluessel (BUFFER), nicht mit einem Passwort".into()),
        _ => return Err("verschluesselt wurde mit einem Passwort (STRING), nicht mit einem Schluessel".into()),
    };
    let nonce: [u8; NONCE] = daten[kopf..kopf + NONCE].try_into().expect("Laenge geprueft");
    chiffre(schluessel)
        .decrypt(&XNonce::from(nonce), Payload { msg: &daten[kopf + NONCE..], aad: &daten[..kopf] })
        .map_err(|_| falsch.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folge<const N: usize>(ab: u8) -> [u8; N] { std::array::from_fn(|i| ab + i as u8) }

    /// Beide Muster hat OpenSSL gerechnet (Node: argon2id, chacha20-poly1305,
    /// dazu HChaCha20 nach dem Entwurf der IETF), nicht dieser Code.
    #[test]
    fn schreibt_was_openssl_schreibt() {
        let mut zufall = [0u8; SALZ + NONCE];
        zufall[..SALZ].copy_from_slice(&folge::<SALZ>(0x40));
        zufall[SALZ..].copy_from_slice(&folge::<NONCE>(0x60));
        let text = "Käse kostet 3,50 €".as_bytes();
        for (geheimnis, muster) in [
            (Geheimnis::Schluessel(Zeroizing::new(folge(0))),
             "4448430100606162636465666768696a6b6c6d6e6f7071727374757677fe1a155533283f475063985b21432f8b02de79aea2a2ea244c477f90883d29133cf233dbec"),
            (Geheimnis::Passwort(Zeroizing::new("Maus und Käse".as_bytes().to_vec())),
             "4448430101404142434445464748494a4b4c4d4e4f606162636465666768696a6b6c6d6e6f70717273747576776a4e3281ff510dc9150a33d2c393962ee6c31359f930e9fddd7442a35410949e4123399982"),
        ] {
            let c = mit_zufall(text, &geheimnis, &zufall).unwrap();
            assert_eq!(crate::kodierung::hex_klein(&c), muster);
            assert_eq!(entschluesseln(&c, &geheimnis).unwrap(), text);
        }
    }

    #[test]
    fn jedes_veraenderte_oder_fehlende_byte_faellt_auf() {
        let g = Geheimnis::Schluessel(Zeroizing::new(folge(0)));
        let c = verschluesseln(b"abc", &g).unwrap();
        for i in 0..c.len() {
            let mut k = c.clone();
            k[i] ^= 1;
            assert!(entschluesseln(&k, &g).is_err(), "Byte {}", i);
            assert!(entschluesseln(&c[..i], &g).is_err(), "Laenge {}", i);
        }
    }
}
