//! Angaben zur Datei: als ID3v2.3 vor dem MP3 (Text in UTF-16, damit
//! Umlaute in jedem Abspieler ankommen) und als Kommentare im Kopf von Opus.

/// Name in Drachenhauch, Rahmen in ID3v2.3, Name im Opus-Kommentar.
pub const SCHLUESSEL: &[(&str, &str, &str)] = &[
    ("title", "TIT2", "TITLE"),
    ("artist", "TPE1", "ARTIST"),
    ("album", "TALB", "ALBUM"),
    ("albumartist", "TPE2", "ALBUMARTIST"),
    ("track", "TRCK", "TRACKNUMBER"),
    ("year", "TYER", "DATE"),
    ("genre", "TCON", "GENRE"),
    ("comment", "COMM", "COMMENT"),
];

pub fn schluessel_nr(name: &str) -> Option<usize> {
    let n = name.trim().to_ascii_lowercase();
    SCHLUESSEL.iter().position(|s| s.0 == n)
}

pub fn schluessel_liste() -> String {
    SCHLUESSEL.iter().map(|s| s.0).collect::<Vec<_>>().join(", ")
}

fn utf16(t: &str) -> Vec<u8> {
    let mut b = vec![0xFF, 0xFE];
    for e in t.encode_utf16() { b.extend_from_slice(&e.to_le_bytes()); }
    b
}

/// Der ID3v2.3-Kopf; ohne Angaben keiner.
pub fn id3(tags: &[(usize, String)]) -> Vec<u8> {
    let mut rahmen = Vec::new();
    for (nr, wert) in tags {
        let id = SCHLUESSEL[*nr].1;
        let mut inhalt = vec![1u8]; // UTF-16 mit BOM
        if id == "COMM" {
            inhalt.extend_from_slice(b"und");
            inhalt.extend_from_slice(&utf16(""));
            inhalt.extend_from_slice(&[0, 0]);
        }
        inhalt.extend_from_slice(&utf16(wert));
        rahmen.extend_from_slice(id.as_bytes());
        rahmen.extend_from_slice(&(inhalt.len() as u32).to_be_bytes());
        rahmen.extend_from_slice(&[0, 0]);
        rahmen.extend_from_slice(&inhalt);
    }
    if rahmen.is_empty() { return rahmen; }
    let n = rahmen.len() as u32;
    let mut b = b"ID3\x03\x00\x00".to_vec();
    // Groesse "syncsafe": vier mal sieben Bit
    b.extend_from_slice(&[(n >> 21 & 0x7F) as u8, (n >> 14 & 0x7F) as u8, (n >> 7 & 0x7F) as u8, (n & 0x7F) as u8]);
    b.extend_from_slice(&rahmen);
    b
}

/// Das Paket `OpusTags` (RFC 7845, 5.2).
pub fn opus_tags(hersteller: &str, tags: &[(usize, String)]) -> Vec<u8> {
    let mut b = b"OpusTags".to_vec();
    b.extend_from_slice(&(hersteller.len() as u32).to_le_bytes());
    b.extend_from_slice(hersteller.as_bytes());
    b.extend_from_slice(&(tags.len() as u32).to_le_bytes());
    for (nr, wert) in tags {
        let e = format!("{}={}", SCHLUESSEL[*nr].2, wert);
        b.extend_from_slice(&(e.len() as u32).to_le_bytes());
        b.extend_from_slice(e.as_bytes());
    }
    b
}

/// Eine Angabe setzen; dieselbe noch einmal ersetzt die erste.
pub fn setzen(tags: &mut Vec<(usize, String)>, nr: usize, wert: &str) {
    tags.retain(|t| t.0 != nr);
    if !wert.is_empty() { tags.push((nr, wert.to_string())); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id3_kopf() {
        assert!(id3(&[]).is_empty());
        let t = id3(&[(0, "Ä".into()), (7, "x".into())]);
        assert_eq!(&t[..6], b"ID3\x03\x00\x00");
        // TIT2: 1 + BOM + Ä = 5 Bytes, COMM: 1 + und + BOM + 00 00 + BOM + x = 12
        assert_eq!(&t[6..10], &[0, 0, 0, 37]);
        assert_eq!(&t[10..24], b"TIT2\x00\x00\x00\x05\x00\x00\x01\xFF\xFE\xC4");
        assert_eq!(&t[25..29], b"COMM");
        assert_eq!(t.len(), 10 + 37);
        // ueber 127 Bytes: syncsafe
        let lang = id3(&[(0, "a".repeat(200))]);
        let n = lang.len() - 10;
        assert_eq!(((lang[8] as usize) << 7) | lang[9] as usize, n);
        assert!(lang[9] < 0x80);
    }

    #[test]
    fn opus_kommentare() {
        let b = opus_tags("x", &[(4, "3".into()), (0, "Über".into())]);
        assert_eq!(&b[..8], b"OpusTags");
        assert_eq!(&b[8..13], b"\x01\x00\x00\x00x");
        assert_eq!(&b[13..17], &[2, 0, 0, 0]);
        assert_eq!(&b[17..21], &[13, 0, 0, 0]);
        assert_eq!(&b[21..34], b"TRACKNUMBER=3");
        assert_eq!(&b[38..], "TITLE=Über".as_bytes());
    }

    #[test]
    fn schluessel() {
        assert_eq!(schluessel_nr(" Title "), Some(0));
        assert_eq!(schluessel_nr("ALBUMARTIST"), Some(3));
        assert_eq!(schluessel_nr("titel"), None);
        let mut t = Vec::new();
        setzen(&mut t, 0, "a");
        setzen(&mut t, 1, "b");
        setzen(&mut t, 0, "c");
        assert_eq!(t, [(1, "b".to_string()), (0, "c".to_string())]);
        setzen(&mut t, 1, "");
        assert_eq!(t, [(0, "c".to_string())]);
    }
}
