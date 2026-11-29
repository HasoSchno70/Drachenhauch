//! Textkodierungen jenseits von UTF-8 (Punkt 3 aus docs/intern/allzweck-audit-2.md).
//!
//! Bis hierher war jede Textdatei UTF-8, sonst gar nicht lesbar:
//!
//! ```text
//! READLINES("kunden.csv")  ->  stream did not contain valid UTF-8
//! ```
//!
//! Genau diese Datei schreibt Excel auf einem deutschen Windows, wenn man
//! „CSV (Trennzeichen-getrennt)" waehlt: **Windows-1252**. Die haeufigste
//! Herkunft von Daten, die jemand auswerten will, war also die eine, die
//! nicht durch die Tuer passte.
//!
//! **Bewusst ohne Fremd-Crate.** `encoding_rs` kann alles, wiegt aber schwer
//! fuer zwei Ein-Byte-Kodierungen, deren Tabellen feststehen und oeffentlich
//! sind. Der Preis dafuer ist, dass die Tabelle stimmen MUSS: die Rust-Tests
//! unten pruefen alle 256 Bytes von CP1252 gegen die festen Werte der
//! WHATWG-Tabelle (aufgeschrieben, nicht aus sich selbst gerechnet).
//!
//! **Nicht dabei: UTF-16.** Excel schreibt es bei „Unicode Text (*.txt)".
//! Es braucht BOM-Erkennung, zwei Byte-Reihenfolgen und Ersatzpaare -- das
//! ist eine eigene Entscheidung und kein Nachtrag zu dieser hier.

/// Die unterstuetzten Kodierungen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kodierung {
    Utf8,
    /// UTF-8 mit Byte-Order-Mark vorn (2026-10-14, Texteditor-Runde). Lesen
    /// wie utf8 (ein BOM faellt ohnehin weg), SCHREIBEN setzt EF BB BF an
    /// den Anfang der Datei -- sonst verliert ein Editor das BOM einer Datei,
    /// die er nur oeffnet und sichert, und ein Programm, das darauf achtet
    /// (Excel liest UTF-8 nur damit richtig), sieht danach Zeichensalat.
    Utf8Bom,
    /// Windows-1252 -- was Excel und Notepad unter „ANSI" schreiben.
    Cp1252,
    /// ISO-8859-1: jedes Byte ist sein eigener Codepunkt. Kann nie scheitern.
    Latin1,
    /// Nur beim Lesen (2026-10-11, Konsolen-Runde): gueltiges UTF-8 bleibt
    /// UTF-8, sonst Windows-1252; ein Nullbyte heisst Binaerdatei und ist ein
    /// Fehler. Ein Werkzeug, das fremde Dateien durchsucht, weiss vorher
    /// nicht, was es bekommt -- ASCII ist in beiden gleich, eine Zeile mit
    /// Umlauten entscheidet sich also eindeutig.
    Auto,
}

/// Alle Namen, die eine Kodierung annimmt -- fuer die Fehlermeldung an einer
/// Stelle, statt in jedem Builtin neu aufgezaehlt.
pub const NAMEN: &str = "utf8, utf8bom, cp1252 (= ansi, windows-1252), latin1 (= iso-8859-1), auto (nur lesen)";

/// Namen aus dem DH-Programm auf die Kodierung abbilden.
///
/// Gross-/Kleinschreibung und Bindestriche sind egal (`UTF-8`, `utf8`,
/// `Windows-1252` -- alles derselbe Name); wer eine Kodierung angibt, hat sie
/// meist irgendwo abgeschrieben.
pub fn aus_name(name: &str, fn_: &str) -> Result<Kodierung, String> {
    let k: String = name.chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .flat_map(|c| c.to_lowercase())
        .collect();
    match k.as_str() {
        "utf8" | "utf" => Ok(Kodierung::Utf8),
        "utf8bom" | "utf8sig" => Ok(Kodierung::Utf8Bom),
        "cp1252" | "windows1252" | "win1252" | "ansi" | "1252" => Ok(Kodierung::Cp1252),
        "latin1" | "iso88591" | "latin" | "88591" => Ok(Kodierung::Latin1),
        "auto" => Ok(Kodierung::Auto),
        _ => Err(format!("{}: Kodierung '{}' kenne ich nicht -- moeglich sind: {}",
                         fn_, name, NAMEN)),
    }
}

/// Windows-1252 in den Bytes 0x80..0x9F. Alles darunter ist ASCII, alles
/// darueber deckt sich mit Latin-1.
///
/// Die fuenf Bytes, die Windows-1252 offiziell NICHT belegt (0x81, 0x8D,
/// 0x8F, 0x90, 0x9D), stehen hier als ihr eigener Codepunkt -- so macht es
/// die WHATWG-Norm, die jeder Browser umsetzt. Die Alternative waere ein
/// Fehler (so macht es Python), und der waere hier falsch: wer eine alte
/// Datei einliest, will sie lesen und nicht an einem Steuerzeichen scheitern,
/// das ohnehin niemand gemeint hat.
const CP1252_HOCH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

/// Bytes zu Text. `pfad` erscheint in der Fehlermeldung (leer = weglassen).
pub fn dekodieren(bytes: &[u8], k: Kodierung, fn_: &str, pfad: &str)
    -> Result<String, String>
{
    match k {
        Kodierung::Utf8 | Kodierung::Utf8Bom => match std::str::from_utf8(bytes) {
            Ok(s) => Ok(s.to_string()),
            Err(e) => Err(utf8_meldung(fn_, pfad, bytes, e.valid_up_to())),
        },
        Kodierung::Latin1 => Ok(bytes.iter().map(|&b| b as char).collect()),
        Kodierung::Cp1252 => Ok(cp1252_lesen(bytes)),
        Kodierung::Auto => {
            if let Some(stelle) = bytes.iter().position(|&b| b == 0) {
                let wo = if pfad.is_empty() { String::new() } else { format!("{}: ", pfad) };
                return Err(format!("{}: {}sieht nach einer Binaerdatei aus (Nullbyte an Stelle {}) \
                                    -- \"auto\" liest nur Text", fn_, wo, stelle));
            }
            match std::str::from_utf8(bytes) {
                Ok(s) => Ok(s.to_string()),
                Err(_) => Ok(cp1252_lesen(bytes)),
            }
        }
    }
}

fn cp1252_lesen(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| {
        if (0x80..0xA0).contains(&b) { CP1252_HOCH[(b - 0x80) as usize] }
        else { b as char }
    }).collect()
}

/// Die Meldung, um die es bei diesem ganzen Modul geht.
///
/// Vorher stand da wortwoertlich „stream did not contain valid UTF-8" -- ein
/// durchgereichter Rust-Fehler, der weder sagt, was los ist, noch was man tun
/// kann. Jetzt nennt sie die Stelle, die wahrscheinliche Ursache und den
/// Ausweg.
fn utf8_meldung(fn_: &str, pfad: &str, bytes: &[u8], bis: usize) -> String {
    let wo = if pfad.is_empty() { String::new() } else { format!("{}: ", pfad) };
    // Die Zeile ist fuer den Menschen nuetzlicher als der Byte-Versatz.
    let zeile = bytes[..bis].iter().filter(|&&b| b == b'\n').count() + 1;
    // Und wo in der Zeile -- in Zeichen, davor ist alles gueltiges UTF-8.
    // (Bis 2026-11-22 stand hier der Abstand vom Dateianfang: "Zeile 2 ...
    // an Stelle 53" fuer das dreissigste Zeichen der Zeile.)
    let anfang = bytes[..bis].iter().rposition(|&b| b == b'\n').map(|p| p + 1).unwrap_or(0);
    let zeichen = std::str::from_utf8(&bytes[anfang..bis]).map(|s| s.chars().count()).unwrap_or(bis - anfang) + 1;
    let byte = bytes.get(bis).copied().unwrap_or(0);
    format!("{}: {}Zeile {} ist kein UTF-8 (Byte 0x{:02X}, Zeichen {} der Zeile). \
             Kommt die Datei aus Excel oder einem alten Windows-Programm, ist sie \
             meist cp1252 -- dann als letztes Argument \"cp1252\" mitgeben. \
             Moeglich sind: {}",
            fn_, wo, zeile, byte, zeichen, NAMEN)
}

/// Bytes eines Geraets als Text (USB_READ, BT_READ): UTF-8 wie bei
/// SERIAL_READ; was keines ist, meldet sich mit dem Befehl, der die Bytes
/// roh liefert (Regel 13; bis 2026.54 latin-1, latin1_lesen/_schreiben).
#[cfg_attr(not(any(feature = "bt", feature = "usb")), allow(dead_code))]
pub fn utf8_oder_fehler(bytes: &[u8], fn_: &str, roh: &str) -> Result<String, String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| format!("{}: die Bytes sind kein UTF-8-Text -- {} liefert sie roh", fn_, roh))
}

/// Text zu Bytes.
///
/// Latin-1 und Windows-1252 kennen nur 256 Zeichen. Ein Zeichen, das dort
/// fehlt, ist ein FEHLER und wird nicht durch `?` ersetzt: eine Rechnung, in
/// der aus „€" still ein Fragezeichen wird, ist schlimmer als eine, die gar
/// nicht erst geschrieben wird.
pub fn kodieren(text: &str, k: Kodierung, fn_: &str) -> Result<Vec<u8>, String> {
    match k {
        Kodierung::Auto => Err(format!("{}: \"auto\" gilt nur beim Lesen -- zum Schreiben \
                                        eine Kodierung angeben (utf8, cp1252, latin1)", fn_)),
        // Ohne das BOM: es gehoert an den Anfang der DATEI, nicht vor jede
        // geschriebene Zeile -- wer es setzt, fragt `bom_vorn`.
        Kodierung::Utf8 | Kodierung::Utf8Bom => Ok(text.as_bytes().to_vec()),
        Kodierung::Latin1 => {
            let mut raus = Vec::with_capacity(text.len());
            for c in text.chars() {
                let n = c as u32;
                if n > 0xFF { return Err(unmappbar(fn_, c, "latin1")); }
                raus.push(n as u8);
            }
            Ok(raus)
        }
        Kodierung::Cp1252 => {
            let mut raus = Vec::with_capacity(text.len());
            for c in text.chars() {
                if let Some(i) = CP1252_HOCH.iter().position(|&t| t == c) {
                    raus.push(0x80 + i as u8);
                    continue;
                }
                let n = c as u32;
                // 0x80..0x9F sind in cp1252 die Tabelle oben -- ein Text, der
                // diese Codepunkte direkt enthaelt, darf nicht auf sie
                // abgebildet werden (ausser den fuenf unbelegten, die die
                // Tabelle selbst auf sich zeigen laesst und die oben schon
                // getroffen haben).
                if n <= 0xFF && !(0x80..0xA0).contains(&n) {
                    raus.push(n as u8);
                    continue;
                }
                return Err(unmappbar(fn_, c, "cp1252"));
            }
            Ok(raus)
        }
    }
}

fn unmappbar(fn_: &str, c: char, k: &str) -> String {
    format!("{}: das Zeichen '{}' (U+{:04X}) gibt es in {} nicht -- \
             die Datei in utf8 schreiben oder das Zeichen ersetzen",
            fn_, c, c as u32, k)
}

/// Das BOM, das vor eine leere Datei gehoert -- leer bei allem ausser utf8bom.
pub fn bom_vorn(k: Kodierung) -> &'static [u8] {
    if k == Kodierung::Utf8Bom { &[0xEF, 0xBB, 0xBF] } else { &[] }
}

/// Welche Kodierung `auto` fuer diese Bytes waehlt -- als Name, den das
/// Schreiben wieder annimmt (`FILE_ENCODING$`). "binaer" bei einem Nullbyte
/// (darunter UTF-16, das hier nicht gelesen wird); ein UTF-8-BOM vor
/// gueltigem UTF-8 heisst "utf8bom", damit Oeffnen und Sichern es behalten.
pub fn erkennen(bytes: &[u8]) -> &'static str {
    if bytes.contains(&0) { return "binaer"; }
    match std::str::from_utf8(bytes) {
        Ok(_) if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) => "utf8bom",
        Ok(_) => "utf8",
        Err(_) => "cp1252",
    }
}

/// Ein fuehrendes BOM abschneiden.
///
/// Excel schreibt es, und ohne dieses Abschneiden heisst die erste Spalte
/// fuer immer `\u{feff}Name`. Stand vorher nur in `CSV_LOAD`; jetzt gilt es
/// fuer jeden Textleser, denn dieselbe Datei liest man mal so und mal so.
/// Die Zeilenregel fuer alle Zeilenleser (READLINE, READLINES, TEXT_LINES,
/// SERIAL_READLINE, INPUT): eine Zeile endet an `\n` und verliert genau EIN
/// `\r` davor. Bis 2026.54 gab es fuenf Regeln -- READLINE schnitt jedes
/// `\r` am Ende ab, SERIAL_READLINE keins (Bericht 3, F9). Ein `\r` mitten in
/// der Zeile oder am Ende ohne `\n` bleibt.
pub fn zeilenende_ab(roh: &mut Vec<u8>) {
    if roh.last() == Some(&b'\n') {
        roh.pop();
        if roh.last() == Some(&b'\r') { roh.pop(); }
    }
}

/// Dasselbe fuer Text.
pub fn zeilenende_ab_text(z: &mut String) {
    if z.ends_with('\n') {
        z.pop();
        if z.ends_with('\r') { z.pop(); }
    }
}

/// Text in Zeilen nach derselben Regel (TEXT_LINES, READLINES): ein
/// Zeilenende am Schluss macht keine leere Zeile mehr.
pub fn zeilen(text: &str) -> Vec<String> {
    // `str::lines` trennt an `\n` und nimmt genau ein `\r` davor mit.
    text.lines().map(str::to_string).collect()
}

#[cfg(test)]
mod zeilen_tests {
    #[test]
    fn eine_regel_fuer_jedes_zeilenende() {
        let t = "eins\r\ndrei\r\r\nvier\rfuenf\r\n\r\n";
        assert_eq!(super::zeilen(t), vec!["eins", "drei\r", "vier\rfuenf", ""]);
        let mut b = b"drei\r\r\n".to_vec();
        super::zeilenende_ab(&mut b);
        assert_eq!(b, b"drei\r");
        let mut s = String::from("x\r");
        super::zeilenende_ab_text(&mut s);
        assert_eq!(s, "x\r");
    }
}

pub fn ohne_bom(s: String) -> String {
    match s.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => s,
    }
}

/// Bytes als Hex-Text, klein (`"0a1b"`) -- EINE Stelle (bis 2026.54 sechs
/// Kopien; Bericht 2, G6).
pub fn hex_klein(b: &[u8]) -> String {
    const Z: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(b.len() * 2);
    for x in b { s.push(Z[(x >> 4) as usize] as char); s.push(Z[(x & 15) as usize] as char); }
    s
}

/// Eine Kopfzeile pruefen (HTTP-Anfrage, Webserver): der Name ein Token
/// nach RFC 9110 (Buchstaben, Ziffern und ``!#$%&'*+-.^_`|~``), der Wert wie
/// `kopfwert_pruefen`. EINE Regel; bis 2026.54 drei Pruefer mit drei Regeln
/// (HTTP nahm jedes sichtbare Zeichen, der Webserver nur Buchstaben, Ziffern,
/// - und _; Bericht 2, G5).
pub fn kopfzeile_pruefen(fn_: &str, name: &str, wert: &str) -> Result<(), String> {
    let token = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    if name.is_empty() || !name.bytes().all(token) {
        return Err(format!("{}: Kopfzeilen-Name '{}' ist kein Token (erlaubt: Buchstaben, Ziffern und !#$%&'*+-.^_`|~)", fn_, name));
    }
    if wert.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err(format!("{}: der Wert der Kopfzeile '{}' enthaelt einen Zeilenumbruch -- damit liessen sich weitere Kopfzeilen einschmuggeln", fn_, name));
    }
    Ok(())
}

/// Ein Wert, der in eine Kopfzeile geht (auch Betreff und Adressen einer
/// E-Mail): ohne Zeilenumbruch und Nullbyte -- sonst haengt er weitere
/// Kopfzeilen an (Header-Injection).
#[cfg_attr(not(feature = "smtp"), allow(dead_code))]
pub fn kopfwert_pruefen(was: &str, wert: &str) -> Result<(), String> {
    if wert.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err(format!("{} enthaelt einen Zeilenumbruch -- damit liessen sich weitere Kopfzeilen einschmuggeln", was));
    }
    Ok(())
}

/// `%XX` in einer URL zurueckuebersetzen -- auf BYTES, damit ein `%` vor
/// einem Mehrbyte-Zeichen nicht mitten in ihm schneidet. `plus_ist_leer`:
/// Formular-Kodierung (`a+b` = `a b`, httpd); URL_DECODE laesst `+` stehen.
/// Ein `%` ohne zwei Hexziffern bleibt, wie es ist.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
pub fn prozent_auf(s: &str, plus_ist_leer: bool) -> String {
    fn hex(b: u8) -> Option<u8> { (b as char).to_digit(16).map(|d| d as u8) }
    let b = s.as_bytes();
    let mut raus: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => { raus.push(h * 16 + l); i += 3; }
                _ => { raus.push(b'%'); i += 1; }
            },
            b'+' if plus_ist_leer => { raus.push(b' '); i += 1; }
            c => { raus.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&raus).into_owned()
}

/// Prozent-Kodierung streng (URL_DECODE): ein `%` ohne zwei Hex-Ziffern
/// und Bytes, die kein UTF-8 ergeben, sind ein Fehler (Regel 13: kaputte
/// Daten melden sich). Bis 2026.54 blieb `%zz` still stehen. Der Webserver
/// liest weiter nachsichtig (`prozent_auf`) -- ein Abbruch dort hiesse, ein
/// fremder Aufruf legt ihn lahm.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
pub fn prozent_streng(s: &str, fn_: &str) -> Result<String, String> {
    fn hex(b: u8) -> Option<u8> { (b as char).to_digit(16).map(|d| d as u8) }
    let b = s.as_bytes();
    let mut raus: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            match (b.get(i + 1).and_then(|&x| hex(x)), b.get(i + 2).and_then(|&x| hex(x))) {
                (Some(h), Some(l)) => { raus.push(h * 16 + l); i += 3; continue; }
                _ => {
                    let stueck: String = s[i..].chars().take(3).collect();
                    return Err(format!("{}: '{}' an Stelle {} ist keine Prozent-Folge (%XX)", fn_, stueck, s[..i].chars().count()));
                }
            }
        }
        raus.push(b[i]); i += 1;
    }
    String::from_utf8(raus).map_err(|_| format!("{}: die dekodierten Bytes sind kein UTF-8", fn_))
}

#[cfg(test)]
mod auto_tests {
    use super::*;
    #[test]
    fn auto_nimmt_utf8_sonst_cp1252_und_lehnt_binaer_ab() {
        assert_eq!(aus_name("AUTO", "T").unwrap(), Kodierung::Auto);
        assert_eq!(aus_name("UTF-8-BOM", "T").unwrap(), Kodierung::Utf8Bom);
        assert_eq!(aus_name("utf-8-sig", "T").unwrap(), Kodierung::Utf8Bom);
        assert_eq!(erkennen(b""), "utf8");
        assert_eq!(erkennen("Müller".as_bytes()), "utf8");
        assert_eq!(erkennen(&[0xEF, 0xBB, 0xBF, b'a']), "utf8bom");
        assert_eq!(erkennen(&[b'M', 0xFC]), "cp1252");
        assert_eq!(erkennen(&[0xFF, 0xFE, b'a', 0]), "binaer");
        assert_eq!(kodieren("ä", Kodierung::Utf8Bom, "T").unwrap(), "ä".as_bytes());
        assert_eq!(bom_vorn(Kodierung::Utf8Bom), &[0xEF, 0xBB, 0xBF]);
        assert!(bom_vorn(Kodierung::Utf8).is_empty());
        assert_eq!(dekodieren("Müller".as_bytes(), Kodierung::Auto, "T", "").unwrap(), "Müller");
        assert_eq!(dekodieren(&[b'M', 0xFC, b'l', 0x80], Kodierung::Auto, "T", "").unwrap(), "Mül€");
        let e = dekodieren(&[b'a', 0, b'b'], Kodierung::Auto, "READLINES", "x.bin").unwrap_err();
        assert!(e.contains("Binaerdatei") && e.contains("x.bin") && e.contains("Stelle 1"), "{}", e);
        assert!(kodieren("x", Kodierung::Auto, "WRITEALL").unwrap_err().contains("nur beim Lesen"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen_sind_nachsichtig() {
        for n in ["utf8", "UTF-8", "Utf 8"] {
            assert_eq!(aus_name(n, "T").unwrap(), Kodierung::Utf8);
        }
        for n in ["cp1252", "CP-1252", "windows-1252", "ANSI"] {
            assert_eq!(aus_name(n, "T").unwrap(), Kodierung::Cp1252);
        }
        for n in ["latin1", "Latin-1", "ISO-8859-1"] {
            assert_eq!(aus_name(n, "T").unwrap(), Kodierung::Latin1);
        }
        let e = aus_name("klingonisch", "T").unwrap_err();
        assert!(e.contains("kenne ich nicht") && e.contains("cp1252"), "{}", e);
    }

    #[test]
    fn latin1_ist_die_identitaet_auf_bytes() {
        let bytes: Vec<u8> = (0u8..=255).collect();
        let s = dekodieren(&bytes, Kodierung::Latin1, "T", "").unwrap();
        assert_eq!(s.chars().count(), 256);
        assert_eq!(s.chars().nth(0xE4).unwrap(), 'ä');
        // ... und zurueck ergibt wieder dieselben Bytes.
        assert_eq!(kodieren(&s, Kodierung::Latin1, "T").unwrap(), bytes);
    }

    #[test]
    fn cp1252_gegen_die_whatwg_tafel() {
        // 0x80..0x9F nach der WHATWG-Tafel "windows-1252", aufgeschrieben --
        // nicht aus der eigenen Tafel gerechnet; darueber gilt Latin-1.
        let soll: [u32; 32] = [
            0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021,
            0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F,
            0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
            0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
        ];
        let soll: String = soll.iter().map(|&c| char::from_u32(c).unwrap()).collect();
        let bytes: Vec<u8> = (0x80u8..=0x9F).collect();
        assert_eq!(dekodieren(&bytes, Kodierung::Cp1252, "T", "").unwrap(), soll);
        let hoch: Vec<u8> = (0xA0u8..=0xFF).collect();
        let latin: String = (0xA0u32..=0xFF).map(|c| char::from_u32(c).unwrap()).collect();
        assert_eq!(dekodieren(&hoch, Kodierung::Cp1252, "T", "").unwrap(), latin);
    }

    #[test]
    fn cp1252_hin_und_zurueck() {
        let bytes: Vec<u8> = (0u8..=255).collect();
        let s = dekodieren(&bytes, Kodierung::Cp1252, "T", "").unwrap();
        assert_eq!(kodieren(&s, Kodierung::Cp1252, "T").unwrap(), bytes);
        assert!(s.contains('€'));      // 0x80
        assert!(s.contains('ä'));      // 0xE4
    }

    #[test]
    fn euro_passt_nicht_in_latin1() {
        let e = kodieren("Preis: 5 €", Kodierung::Latin1, "T").unwrap_err();
        assert!(e.contains("U+20AC") && e.contains("utf8"), "{}", e);
    }

    #[test]
    fn kein_stilles_ersatzzeichen() {
        // Ein Zeichen, das in KEINER der beiden Ein-Byte-Kodierungen liegt.
        assert!(kodieren("Smiley 😀", Kodierung::Cp1252, "T").is_err());
        assert!(kodieren("Smiley 😀", Kodierung::Latin1, "T").is_err());
    }

    #[test]
    fn utf8_meldung_nennt_zeile_und_ausweg() {
        let mut bytes = b"erste\nzweite\n".to_vec();
        bytes.push(0xE4);              // ein einzelnes Latin-1-'ae'
        let e = dekodieren(&bytes, Kodierung::Utf8, "READLINES", "k.csv").unwrap_err();
        assert!(e.contains("Zeile 3"), "{}", e);
        assert!(e.contains("Zeichen 1 der Zeile"), "{}", e);
        assert!(e.contains("0xE4"), "{}", e);
        // Davor ein Umlaut in UTF-8: gezaehlt werden Zeichen, nicht Bytes.
        let mut b2 = "Name\nM\u{fc}l\u{fc}".as_bytes().to_vec();
        b2.push(0xFC);
        let e2 = dekodieren(&b2, Kodierung::Utf8, "READLINES", "k.csv").unwrap_err();
        assert!(e2.contains("Zeile 2") && e2.contains("Zeichen 5 der Zeile"), "{}", e2);
        assert!(e.contains("cp1252"), "{}", e);
        assert!(e.contains("k.csv"), "{}", e);
    }

    #[test]
    fn bom_faellt_weg() {
        assert_eq!(ohne_bom("\u{feff}Name".to_string()), "Name");
        assert_eq!(ohne_bom("Name".to_string()), "Name");
    }
}
