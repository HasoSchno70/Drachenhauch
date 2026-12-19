//! Das Dateiformat und der Schluessel dazu.
//!
//! Eine Datei ist: Kopf, 24 Byte Nonce, verschluesselter Inhalt mit Pruefwert.
//!
//! ```text
//! Kopf  8  "DHVAULT" und die Fassung 1
//!      16  Nummer des Tresors (zufaellig, nicht geheim)
//!      12  Argon2id: Speicher in KiB, Durchgaenge, Bahnen (u32, little endian)
//!      16  Salz
//!      24  Nonce zum Datenschluessel
//!      48  der Datenschluessel, verschluesselt mit dem aus dem Passwort
//! ```
//!
//! Inhalte verschluesselt ein zufaelliger Datenschluessel, nicht das Passwort:
//! ein neues Passwort verschluesselt nur ihn neu, alle Dateien bleiben lesbar.
//! Beides ist XChaCha20-Poly1305; der Kopf geht als Zusatz in den Pruefwert ein.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

const MARKE: &[u8; 8] = b"DHVAULT\x01";
const KOPF: usize = 8 + 16 + 12 + 16 + 24 + 48;
const VOR_HUELLE: usize = 8 + 16 + 12 + 16;
/// Mehr nimmt kein echter Tresor; eine untergeschobene Datei soll den Rechner
/// nicht lahmlegen, bevor das Passwort geprueft ist.
const SPEICHER_HOECHSTENS: u32 = 1024 * 1024;
const DURCHGAENGE_HOECHSTENS: u32 = 64;

pub struct Tresor {
    kopf: [u8; KOPF],
    schluessel: Zeroizing<[u8; 32]>,
}

fn zufall<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| format!("das System liefert keinen Zufall ({})", e))?;
    Ok(b)
}

fn u32_aus(b: &[u8]) -> u32 { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) }

fn aus_passwort(passwort: &str, kopf: &[u8]) -> Result<Zeroizing<[u8; 32]>, String> {
    let (speicher, durchgaenge, bahnen) = (u32_aus(&kopf[24..]), u32_aus(&kopf[28..]), u32_aus(&kopf[32..]));
    if speicher > SPEICHER_HOECHSTENS || durchgaenge > DURCHGAENGE_HOECHSTENS || bahnen != 1 {
        return Err("die Datei ist beschaedigt oder veraendert".into());
    }
    let p = Params::new(speicher, durchgaenge, bahnen, Some(32)).map_err(|_| "die Datei ist beschaedigt oder veraendert".to_string())?;
    let mut s = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
        .hash_password_into(passwort.as_bytes(), &kopf[36..52], &mut *s)
        .map_err(|e| format!("der Schluessel laesst sich nicht ableiten ({})", e))?;
    Ok(s)
}

fn chiffre(s: &[u8; 32]) -> XChaCha20Poly1305 { XChaCha20Poly1305::new(Key::from_slice(s)) }

impl Tresor {
    pub fn neu(passwort: &str, speicher_mb: i64, durchgaenge: i64) -> Result<Tresor, String> {
        if !(8..=(SPEICHER_HOECHSTENS / 1024) as i64).contains(&speicher_mb) {
            return Err(format!("memory_mb muss zwischen 8 und {} liegen, nicht {}", SPEICHER_HOECHSTENS / 1024, speicher_mb));
        }
        if !(1..=DURCHGAENGE_HOECHSTENS as i64).contains(&durchgaenge) {
            return Err(format!("passes muss zwischen 1 und {} liegen, nicht {}", DURCHGAENGE_HOECHSTENS, durchgaenge));
        }
        let mut kopf = [0u8; KOPF];
        kopf[..8].copy_from_slice(MARKE);
        kopf[8..24].copy_from_slice(&zufall::<16>()?);
        kopf[24..28].copy_from_slice(&(speicher_mb as u32 * 1024).to_le_bytes());
        kopf[28..32].copy_from_slice(&(durchgaenge as u32).to_le_bytes());
        kopf[32..36].copy_from_slice(&1u32.to_le_bytes());
        let mut t = Tresor { kopf, schluessel: Zeroizing::new(zufall::<32>()?) };
        t.passwort_setzen(passwort)?;
        Ok(t)
    }

    /// Ein neues Salz, derselbe Datenschluessel. Dateien von frueher bleiben
    /// lesbar, gehen aber weiter nur mit dem Passwort von damals auf.
    pub fn passwort_setzen(&mut self, passwort: &str) -> Result<(), String> {
        if passwort.is_empty() { return Err("das Passwort darf nicht leer sein".into()); }
        let mut kopf = self.kopf;
        kopf[36..52].copy_from_slice(&zufall::<16>()?);
        kopf[52..76].copy_from_slice(&zufall::<24>()?);
        let aussen = aus_passwort(passwort, &kopf)?;
        let h = chiffre(&aussen)
            .encrypt(XNonce::from_slice(&kopf[52..76]), Payload { msg: &self.schluessel[..], aad: &kopf[..VOR_HUELLE] })
            .map_err(|_| "Verschluesseln misslungen".to_string())?;
        kopf[76..].copy_from_slice(&h);
        self.kopf = kopf;
        Ok(())
    }

    pub fn oeffnen(daten: &[u8], passwort: &str) -> Result<Tresor, String> {
        let kopf = kopf_von(daten)?;
        Ok(Tresor { kopf, schluessel: huelle_oeffnen(&kopf, passwort)?.ok_or("falsches Passwort")? })
    }

    pub fn passt(&self, passwort: &str) -> Result<bool, String> {
        Ok(huelle_oeffnen(&self.kopf, passwort)?.is_some())
    }

    pub fn gehoert(&self, daten: &[u8]) -> bool {
        kopf_von(daten).is_ok_and(|k| k[8..24] == self.kopf[8..24])
    }

    pub fn versiegeln(&self, inhalt: &[u8]) -> Result<Vec<u8>, String> {
        let nonce = zufall::<24>()?;
        let c = chiffre(&self.schluessel)
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: inhalt, aad: &self.kopf })
            .map_err(|_| "Verschluesseln misslungen".to_string())?;
        let mut aus = Vec::with_capacity(KOPF + 24 + c.len());
        aus.extend_from_slice(&self.kopf);
        aus.extend_from_slice(&nonce);
        aus.extend_from_slice(&c);
        Ok(aus)
    }

    pub fn entsiegeln(&self, daten: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
        let kopf = kopf_von(daten)?;
        if kopf[8..24] != self.kopf[8..24] { return Err("die Datei gehoert zu einem anderen Tresor".into()); }
        let rest = &daten[KOPF..];
        if rest.len() < 24 + 16 { return Err("die Datei ist beschaedigt oder veraendert".into()); }
        chiffre(&self.schluessel)
            .decrypt(XNonce::from_slice(&rest[..24]), Payload { msg: &rest[24..], aad: &kopf })
            .map(Zeroizing::new)
            .map_err(|_| "die Datei ist beschaedigt oder veraendert".into())
    }
}

fn huelle_oeffnen(kopf: &[u8; KOPF], passwort: &str) -> Result<Option<Zeroizing<[u8; 32]>>, String> {
    let aussen = aus_passwort(passwort, kopf)?;
    let innen = chiffre(&aussen).decrypt(XNonce::from_slice(&kopf[52..76]), Payload { msg: &kopf[76..], aad: &kopf[..VOR_HUELLE] });
    let Ok(innen) = innen.map(Zeroizing::new) else { return Ok(None) };
    let mut s = Zeroizing::new([0u8; 32]);
    s.copy_from_slice(&innen);
    Ok(Some(s))
}

fn kopf_von(daten: &[u8]) -> Result<[u8; KOPF], String> {
    if !daten.starts_with(&MARKE[..7]) { return Err("das ist keine Tresor-Datei".into()); }
    if daten.len() > 7 && daten[7] != MARKE[7] { return Err("die Datei stammt von einer neueren Fassung dieses Moduls".into()); }
    daten.get(..KOPF).map(|k| k.try_into().unwrap()).ok_or_else(|| "die Datei ist beschaedigt oder veraendert".into())
}

// --- Dateien ---------------------------------------------------------------

pub fn lesen(pfad: &str) -> Result<Vec<u8>, String> {
    std::fs::read(pfad).map_err(|e| format!("'{}' laesst sich nicht lesen ({})", pfad, e))
}

/// Nur der Anfang: ist das eine Tresor-Datei?
pub fn anfang(pfad: &str) -> Result<Vec<u8>, String> {
    let f = std::fs::File::open(pfad).map_err(|e| format!("'{}' laesst sich nicht lesen ({})", pfad, e))?;
    let mut b = Vec::new();
    f.take(KOPF as u64).read_to_end(&mut b).map_err(|e| format!("'{}' laesst sich nicht lesen ({})", pfad, e))?;
    Ok(b)
}

/// Erst daneben, auf die Platte gezwungen, dann umbenannt: bricht der Strom
/// ab, ist entweder die alte oder die neue Datei da, nie eine halbe.
pub fn schreiben(pfad: &str, daten: &[u8]) -> Result<(), String> {
    let mut neben = PathBuf::from(pfad).into_os_string();
    neben.push(".neu");
    let neben = PathBuf::from(neben);
    let r = daneben(&neben, daten).and_then(|_| umbenennen(&neben, Path::new(pfad)));
    if r.is_err() { let _ = std::fs::remove_file(&neben); }
    r.map_err(|e| format!("'{}' laesst sich nicht schreiben ({})", pfad, e))
}

fn daneben(pfad: &Path, daten: &[u8]) -> std::io::Result<()> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(pfad)?;
    f.write_all(daten)?;
    f.sync_all()
}

/// Unter Windows haelt ein Virenwaechter oder ein Abgleich die Datei manchmal
/// einen Augenblick fest.
fn umbenennen(von: &Path, nach: &Path) -> std::io::Result<()> {
    let mut versuch = 0;
    loop {
        match std::fs::rename(von, nach) {
            Err(e) if versuch < 10 && e.kind() == std::io::ErrorKind::PermissionDenied && !nach.is_dir() => {
                versuch += 1;
                std::thread::sleep(std::time::Duration::from_millis(20 * versuch));
            }
            r => return r,
        }
    }
}

// --- Passwoerter erzeugen --------------------------------------------------------

/// Ohne l, 1, I, O, 0: die verwechselt man beim Abtippen.
const KLASSEN: [&[u8]; 4] = [b"abcdefghijkmnopqrstuvwxyz", b"ABCDEFGHJKLMNPQRSTUVWXYZ", b"23456789", b"!#%+-=?@_.:"];

fn wuerfeln(seiten: usize) -> Result<usize, String> {
    // Verwerfen statt Rest: sonst kaemen die vorderen Zeichen oefter
    let grenze = 256 / seiten * seiten;
    loop {
        let b = zufall::<1>()?[0] as usize;
        if b < grenze { return Ok(b % seiten); }
    }
}

pub fn erzeugen(laenge: i64, zeichen: bool) -> Result<String, String> {
    if !(8..=128).contains(&laenge) { return Err(format!("length muss zwischen 8 und 128 liegen, nicht {}", laenge)); }
    let klassen = &KLASSEN[..if zeichen { 4 } else { 3 }];
    let alle: Vec<u8> = klassen.concat();
    loop {
        let mut p = Vec::with_capacity(laenge as usize);
        for _ in 0..laenge { p.push(alle[wuerfeln(alle.len())?]); }
        // jede Art kommt vor: viele Anbieter verlangen das
        if klassen.iter().all(|k| p.iter().any(|b| k.contains(b))) {
            return Ok(String::from_utf8(p).unwrap());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(p: &str) -> Tresor { Tresor::neu(p, 8, 1).unwrap() }

    #[test]
    fn hin_und_zurueck() {
        let a = t("Öl und Brot");
        let d = a.versiegeln("Miete 890 €".as_bytes()).unwrap();
        assert!(!d.windows(5).any(|w| w == b"Miete"));
        let b = Tresor::oeffnen(&d, "Öl und Brot").unwrap();
        assert_eq!(&b.entsiegeln(&d).unwrap()[..], "Miete 890 €".as_bytes());
        // zweimal dasselbe ergibt nie dieselbe Datei
        assert_ne!(d, a.versiegeln("Miete 890 €".as_bytes()).unwrap());
        assert!(a.entsiegeln(&a.versiegeln(b"").unwrap()).unwrap().is_empty());
    }

    #[test]
    fn falsches_passwort() {
        let a = t("richtig");
        let d = a.versiegeln(b"x").unwrap();
        assert_eq!(Tresor::oeffnen(&d, "falsch").err().unwrap(), "falsches Passwort");
        assert!(a.passt("richtig").unwrap());
        assert!(!a.passt("Richtig").unwrap());
        assert!(Tresor::neu("", 8, 1).is_err());
    }

    #[test]
    fn salz_ist_jedes_mal_neu() {
        let (mut a, b) = (t("gleich"), t("gleich"));
        let salz = |x: &Tresor| x.kopf[36..52].to_vec();
        let vorher = salz(&a);
        assert_ne!(vorher, salz(&b));
        a.passwort_setzen("gleich").unwrap();
        assert_ne!(vorher, salz(&a));
    }

    /// Mit dem blossen Rest kaeme die vordere Haelfte doppelt so oft.
    #[test]
    fn wuerfel_ist_gerecht() {
        let vorn = (0..20000).filter(|_| wuerfeln(171).unwrap() < 85).count();
        assert!((9300..10600).contains(&vorn), "{vorn}");
    }

    #[test]
    fn jedes_byte_zaehlt() {
        let a = t("p");
        let d = a.versiegeln(b"Kontostand").unwrap();
        for i in 0..d.len() {
            let mut v = d.clone();
            v[i] ^= 1;
            assert!(a.entsiegeln(&v).is_err(), "Byte {i} veraendert und nicht bemerkt");
        }
        for n in 0..d.len() { assert!(a.entsiegeln(&d[..n]).is_err(), "auf {n} gekuerzt"); }
    }

    #[test]
    fn neues_passwort() {
        let mut a = t("alt");
        let d = a.versiegeln(b"frueher").unwrap();
        a.passwort_setzen("neu").unwrap();
        let e = a.versiegeln(b"heute").unwrap();
        assert!(Tresor::oeffnen(&e, "alt").is_err());
        let b = Tresor::oeffnen(&e, "neu").unwrap();
        // die Datei von frueher liest der offene Tresor weiter
        assert_eq!(&b.entsiegeln(&d).unwrap()[..], b"frueher");
        assert!(b.gehoert(&d));
        assert!(a.passwort_setzen("").is_err());
        assert!(a.passt("neu").unwrap());
    }

    #[test]
    fn fremdes() {
        let (a, b) = (t("p"), t("p"));
        let d = b.versiegeln(b"x").unwrap();
        assert!(a.entsiegeln(&d).unwrap_err().contains("anderen Tresor"));
        assert!(!a.gehoert(&d));
        assert!(a.entsiegeln(b"SQLite format 3").unwrap_err().contains("keine Tresor-Datei"));
        let mut n = d.clone();
        n[7] = 2;
        assert!(a.entsiegeln(&n).unwrap_err().contains("neueren Fassung"));
        // ein Kopf, der allen Speicher verlangt, wird nicht gerechnet
        let mut g = d.clone();
        g[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Tresor::oeffnen(&g, "p").err().unwrap().contains("beschaedigt"));
    }

    /// Von libsodium geschrieben (PyNaCl), nicht von diesem Modul. Kopf: Marke,
    /// Tresor-Nummer 0..16, 8192 KiB, 2 Durchgaenge, 1 Spur, Salz 100..116; darauf
    /// Nonce 0..24 und der Schluessel 32..64, versiegelt mit dem aus dem Passwort
    /// (crypto_pwhash, argon2id13); dann Nonce 200..224 und der Text, versiegelt mit
    /// dem Schluessel. Beides mit dem Kopf davor als mitgeprueften Daten.
    #[test]
    fn bekannte_datei() {
        let d: Vec<u8> = include_str!("vorlage.hex").split_whitespace().collect::<String>()
            .as_bytes().chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap()).collect();
        let a = Tresor::oeffnen(&d, "Maus & Käse").unwrap();
        assert_eq!(&a.entsiegeln(&d).unwrap()[..], "Vorlage: 12,34 €".as_bytes());
    }

    #[test]
    fn datei_ersetzen() {
        let o = std::env::temp_dir().join(format!("vault-test-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        let p = o.join("a.tresor");
        let p = p.to_str().unwrap();
        schreiben(p, b"eins").unwrap();
        schreiben(p, b"zwei").unwrap();
        assert_eq!(lesen(p).unwrap(), b"zwei");
        assert!(!Path::new(&format!("{p}.neu")).exists());
        // geht es nicht, bleibt nichts Halbes liegen
        let dir = o.join("ordner");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(schreiben(dir.to_str().unwrap(), b"x").is_err());
        assert!(!o.join("ordner.neu").exists());
        std::fs::remove_dir_all(&o).unwrap();
    }

    #[test]
    fn erzeugte() {
        let mut n = [0usize; 256];
        for _ in 0..3000 {
            let p = erzeugen(20, true).unwrap();
            assert_eq!(p.len(), 20);
            for k in KLASSEN { assert!(p.bytes().any(|b| k.contains(&b))); }
            for b in p.bytes() { n[b as usize] += 1; }
        }
        assert!(b"l1IO0".iter().all(|b| n[*b as usize] == 0));
        let alle = KLASSEN.concat();
        let mittel = 60000 / alle.len();
        assert!(KLASSEN[0].iter().all(|b| n[*b as usize] > mittel * 7 / 10 && n[*b as usize] < mittel * 13 / 10));
        assert!(erzeugen(12, false).unwrap().bytes().all(|b| b.is_ascii_alphanumeric()));
        assert!(erzeugen(7, true).is_err());
    }
}
