//! Wie Modul und Sprechprogramm (engine/) miteinander reden: Rahmen ueber
//! stdin und stdout, je `Art (1 Byte), Nummer (u32), Laenge (u32), Daten`.
//! Beide Seiten uebersetzen diese Datei mit.

use std::io::{self, Read, Write};

// Modul -> Sprechprogramm
/// Laden: Ordner des Modells oder `test`, Nummer = so viele Texte zugleich
pub const LADEN: u8 = b'L';
/// Eine Stimme: Sprache, Wortlaut (durch \0 getrennt), \0, f32 mit 24 kHz
pub const STIMME: u8 = b'V';
/// Ein Text mit der zuletzt geschickten Stimme, Nummer = Auftrag
pub const TEXT: u8 = b'T';
/// Alles Offene vergessen
pub const ABBRUCH: u8 = b'A';

// Sprechprogramm -> Modul
/// Geladen: Geraet, Nummer = so viele Texte zugleich wirklich
pub const BEREIT: u8 = b'B';
/// Laesst sich nicht laden: warum
pub const UNLADBAR: u8 = b'U';
/// Ein Lebenszeichen beim Rechnen
#[allow(dead_code)] // das Modul nimmt jeden Rahmen als Lebenszeichen
pub const LEBT: u8 = b'.';
/// Auftrag fertig: 16 Bit, 24 kHz, mono
pub const FERTIG: u8 = b'F';
/// Auftrag misslungen: warum
pub const MISSLUNGEN: u8 = b'X';
/// Die Karte kam beim Auftrag nicht mit (kein Speicher): warum. Mit einem
/// kleineren Stapel gelingt er vielleicht.
pub const GESTOERT: u8 = b'G';

/// Die Rate, mit der das Modell hoert und spricht.
pub const RATE: u32 = 24000;

/// Mehr steht in keinem Rahmen; was groesser tut, ist Muell in der Leitung.
const HOECHSTENS: u32 = 256 << 20;

pub struct Rahmen {
    pub art: u8,
    pub nr: u32,
    pub daten: Vec<u8>,
}

pub fn schreiben(w: &mut impl Write, art: u8, nr: u32, daten: &[u8]) -> io::Result<()> {
    let mut kopf = [0u8; 9];
    kopf[0] = art;
    kopf[1..5].copy_from_slice(&nr.to_le_bytes());
    kopf[5..9].copy_from_slice(&(daten.len() as u32).to_le_bytes());
    w.write_all(&kopf)?;
    w.write_all(daten)?;
    w.flush()
}

/// Der naechste Rahmen; `None`, wenn die Leitung zu ist.
pub fn lesen(r: &mut impl Read) -> io::Result<Option<Rahmen>> {
    let mut kopf = [0u8; 9];
    let mut da = 0;
    while da < 9 {
        match r.read(&mut kopf[da..]) {
            Ok(0) if da == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => da += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let nr = u32::from_le_bytes(kopf[1..5].try_into().unwrap());
    let n = u32::from_le_bytes(kopf[5..9].try_into().unwrap());
    if n > HOECHSTENS { return Err(io::Error::new(io::ErrorKind::InvalidData, "Rahmen zu gross")); }
    let mut daten = vec![0u8; n as usize];
    r.read_exact(&mut daten)?;
    Ok(Some(Rahmen { art: kopf[0], nr, daten }))
}

/// Sprache, Wortlaut und Aufnahme einer Stimme in einen Rahmen.
#[allow(dead_code)] // packt nur das Modul, hier packt niemand
pub fn stimme_packen(sprache: &str, wortlaut: &str, ton: &[f32]) -> Vec<u8> {
    let mut b = Vec::with_capacity(sprache.len() + wortlaut.len() + 2 + ton.len() * 4);
    b.extend_from_slice(sprache.as_bytes());
    b.push(0);
    b.extend_from_slice(wortlaut.as_bytes());
    b.push(0);
    for v in ton { b.extend_from_slice(&v.to_le_bytes()); }
    b
}

#[allow(dead_code)] // packt nur das Sprechprogramm aus
pub fn stimme_auspacken(b: &[u8]) -> Option<(String, String, Vec<f32>)> {
    let a = b.iter().position(|&c| c == 0)?;
    let e = a + 1 + b[a + 1..].iter().position(|&c| c == 0)?;
    let text = |t: &[u8]| String::from_utf8_lossy(t).into_owned();
    let ton = b[e + 1..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    Some((text(&b[..a]), text(&b[a + 1..e]), ton))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hin_und_zurueck() {
        let mut b = Vec::new();
        schreiben(&mut b, TEXT, 7, "Grüße".as_bytes()).unwrap();
        schreiben(&mut b, ABBRUCH, 0, &[]).unwrap();
        let mut r = &b[..];
        let a = lesen(&mut r).unwrap().unwrap();
        assert_eq!((a.art, a.nr, a.daten.as_slice()), (TEXT, 7, "Grüße".as_bytes()));
        assert_eq!(lesen(&mut r).unwrap().unwrap().art, ABBRUCH);
        assert!(lesen(&mut r).unwrap().is_none());
        // mittendrin zu Ende, und Muell statt eines Rahmens
        assert!(lesen(&mut &b[..5]).is_err());
        assert!(lesen(&mut &[b'x'; 40][..]).is_err());
        let p = stimme_packen("german", "Hallo Welt", &[0.5, -1.0]);
        assert_eq!(stimme_auspacken(&p).unwrap(), ("german".into(), "Hallo Welt".into(), vec![0.5, -1.0]));
        assert!(stimme_auspacken(b"german").is_none());
    }
}
