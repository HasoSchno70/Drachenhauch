//! QR-Codes fuer Drachenhauch -- ein eigenes Modul (docs/eigene-module.md),
//! gebaut gegen die Schnittstelle `drachenhauch_modul`, nicht in die Laufzeit.
//!
//! ```basic
//! IMPORT "qr"
//! DIM q AS QR = QR_NEW("https://hasoschno70.github.io/Drachenhauch/")
//! QR_SAVE_PNG(q, "code.png", scale: 8)
//! PRINT QR_READ$("code.png")
//! ```
//!
//! Erzeugen: `qrcode`, Lesen: `rqrr`, Bilddateien: `image` (PNG, JPEG).

use drachenhauch_modul::{art, befehl, modul, Fehler, Ruf};
use qrcode::{Color, EcLevel, QrCode};

/// Was hinter einem QR-Handle steht: die Module als Zeilen, dunkel = true.
struct Code {
    breite: usize,
    dunkel: Vec<bool>,
}

impl Code {
    fn an(&self, x: usize, y: usize) -> bool { self.dunkel[y * self.breite + x] }
}

const QR: u32 = 0;

/// Die Fehlerkorrektur: L (7 %), M (15 %), Q (25 %), H (30 %).
fn stufe(r: &Ruf, i: usize) -> Result<EcLevel, Fehler> {
    if r.anzahl() <= i { return Ok(EcLevel::M); }
    match r.text(i)?.trim().to_ascii_uppercase().as_str() {
        "L" => Ok(EcLevel::L),
        "M" | "" => Ok(EcLevel::M),
        "Q" => Ok(EcLevel::Q),
        "H" => Ok(EcLevel::H),
        andere => Err(r.fehler(&format!("Fehlerkorrektur '{}' -- erwartet L, M, Q oder H", andere))),
    }
}

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(0)?;
    let ec = stufe(r, 1)?;
    let code = QrCode::with_error_correction_level(text.as_bytes(), ec)
        .map_err(|e| r.fehler(&format!("der Text passt nicht in einen QR-Code ({}, {} Bytes)", e, text.len())))?;
    let breite = code.width();
    let dunkel = code.to_colors().into_iter().map(|c| c == Color::Dark).collect();
    r.gib_handle(QR, Box::new(Code { breite, dunkel }));
    Ok(())
}

fn size(r: &mut Ruf) -> Result<(), Fehler> {
    let c: &mut Code = r.handle(0, QR)?;
    r.gib_ganz(c.breite as i64);
    Ok(())
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let x = r.ganz(1)?;
    let y = r.ganz(2)?;
    let c: &mut Code = r.handle(0, QR)?;
    let n = c.breite as i64;
    // Ausserhalb ist hell -- so zeichnet eine Schleife mit Rand ohne Abfrage.
    r.gib_bool(x >= 0 && y >= 0 && x < n && y < n && c.an(x as usize, y as usize));
    Ok(())
}

/// Massstab (Pixel je Modul) und Rand (Module) aus den Argumenten `i`, `i+1`.
fn mass(r: &Ruf, i: usize) -> Result<(usize, usize), Fehler> {
    let s = r.ganz_oder(i, 8)?;
    let rand = r.ganz_oder(i + 1, 4)?;
    if !(1..=100).contains(&s) { return Err(r.fehler(&format!("scale muss zwischen 1 und 100 liegen, nicht {}", s))); }
    if !(0..=40).contains(&rand) { return Err(r.fehler(&format!("border muss zwischen 0 und 40 liegen, nicht {}", rand))); }
    Ok((s as usize, rand as usize))
}

fn save_png(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(1)?;
    let (s, rand) = mass(r, 2)?;
    let c: &mut Code = r.handle(0, QR)?;
    let seite = (c.breite + 2 * rand) * s;
    let bild = image::GrayImage::from_fn(seite as u32, seite as u32, |px, py| {
        let (mx, my) = (px as usize / s, py as usize / s);
        let dunkel = mx >= rand && my >= rand && mx - rand < c.breite && my - rand < c.breite
            && c.an(mx - rand, my - rand);
        image::Luma([if dunkel { 0 } else { 255 }])
    });
    bild.save_with_format(pfad, image::ImageFormat::Png)
        .map_err(|e| r.fehler(&format!("'{}' laesst sich nicht schreiben ({})", pfad, e)))?;
    Ok(())
}

fn svg(r: &mut Ruf) -> Result<(), Fehler> {
    let (s, rand) = mass(r, 1)?;
    let c: &mut Code = r.handle(0, QR)?;
    let seite = (c.breite + 2 * rand) * s;
    let mut t = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{0}\" viewBox=\"0 0 {0} {0}\" shape-rendering=\"crispEdges\">\n<rect width=\"{0}\" height=\"{0}\" fill=\"#fff\"/>\n<path fill=\"#000\" d=\"", seite);
    for y in 0..c.breite {
        for x in 0..c.breite {
            if c.an(x, y) {
                t.push_str(&format!("M{} {}h{}v{}h-{}z", (x + rand) * s, (y + rand) * s, s, s, s));
            }
        }
    }
    t.push_str("\"/>\n</svg>\n");
    r.gib_text(&t);
    Ok(())
}

fn read(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?;
    let bild = image::open(pfad)
        .map_err(|e| r.fehler(&format!("'{}' laesst sich nicht als Bild lesen ({})", pfad, e)))?
        .to_luma8();
    let (w, h) = bild.dimensions();
    let mut vorbereitet = rqrr::PreparedImage::prepare_from_greyscale(w as usize, h as usize,
        |x, y| bild.get_pixel(x as u32, y as u32)[0]);
    // Der erste Code, der sich lesen laesst; keiner: leerer Text.
    let text = vorbereitet.detect_grids().into_iter()
        .find_map(|g| g.decode().ok().map(|(_, inhalt)| inhalt))
        .unwrap_or_default();
    r.gib_text(&text);
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, QR)?;
    Ok(())
}

modul!("qr",
    befehle: [
        befehl!("QR_NEW", "QR_NEW(text: STRING, ecc: STRING = \"M\") AS QR", neu),
        befehl!("QR_SIZE", "QR_SIZE(qr: QR) AS INTEGER", size),
        befehl!("QR_GET", "QR_GET(qr: QR, x: INTEGER, y: INTEGER) AS BOOLEAN", get),
        befehl!("QR_SAVE_PNG", "QR_SAVE_PNG(qr: QR, path: STRING, scale: INTEGER = 8, border: INTEGER = 4)", save_png),
        befehl!("QR_SVG$", "QR_SVG$(qr: QR, scale: INTEGER = 8, border: INTEGER = 4) AS STRING", svg),
        befehl!("QR_READ$", "QR_READ$(path: STRING) AS STRING", read),
        befehl!("QR_FREE", "QR_FREE(qr: QR)", free),
    ],
    arten: [art!("QR", "QR_FREE", Code)]);
