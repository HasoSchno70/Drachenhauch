//! Bilder ohne OpenGL: das Bildlager, wenn kein Fenster aufgeht.
//!
//! Ein Bildbefehl ohne SCREEN legt sonst ein verstecktes Fenster an, nur
//! fuer den GL-Kontext (`Graphics::new_headless`). Auf einem Rechner ohne
//! passendes OpenGL (virtuelle Maschine, Remotedesktop, der Windows-Laeufer
//! von GitHub) oder ohne Bildschirm geht das nicht -- und bis 2026.62 war
//! damit jedes Bild ein Fehler, auch fuer ein Programm, das gar kein
//! raylib-Fenster will (eine GTK-Oberflaeche, die ihre Berichte als PDF
//! setzt und die Seiten mit PDF_PREVIEW zeigt; gefunden an Ahnenglut).
//!
//! Was ein Bild nur im Speicher braucht, rechnet raylib auf der CPU; nur
//! Texturen brauchen den Kontext. Das Lager haelt die Bilder deshalb ohne
//! Textur und kann die Befehle in [`BEFEHLE`]. Gerechnet wird mit denselben
//! Funktionen wie in `graphics.rs` (`bild_leer`, `bild_speichern` ...). Was
//! eine Textur oder den Schirm braucht, bleibt ein Fehler mit der Meldung
//! „Kein Fenster moeglich“ ([`nicht_ohne_gl`]), ebenso SCREEN.
//!
//! Die Handles zaehlen wie in der Grafik ab 0, ein freigegebener Platz wird
//! nicht neu vergeben (die Handle-Regeln der CLAUDE.md). Ein Programm hat
//! entweder die Grafik oder das Lager: gewaehlt wird beim ersten Bild.

use raylib::prelude::*;

use crate::graphics::{bild_leer, rgba_bild};

/// Die Bildbefehle, die das Lager rechnet (Namen, wie die VM sie ruft).
pub const BEFEHLE: &[&str] = &[
    "image_new", "loadimage", "image_from_buffer", "image_load_svg", "image_from_svg",
    "image_save", "image_to_buffer", "image_free", "imagewidth", "imageheight",
    "image_scale", "image_crop", "image_copy", "getpixel", "getalpha",
];

/// Dieselben fuer Menschen, mit den neuen Namen -- und die Befehle anderer
/// Module, die das Lager mitbedient (dazu die Bilder eigener Module wie
/// GTK_DRAW_IMAGE). Ohne „und“: die Liste steht so auch im Englischen.
const LISTE: &str = "IMAGE_NEW, IMAGE_LOAD, IMAGE_FROM_BUFFER, IMAGE_LOAD_SVG, IMAGE_FROM_SVG, \
    IMAGE_SAVE, IMAGE_TO_BUFFER, IMAGE_FREE, IMAGE_WIDTH, IMAGE_HEIGHT, IMAGE_SCALE, IMAGE_CROP, \
    IMAGE_COPY, IMAGE_GET_PIXEL, IMAGE_GET_ALPHA, PDF_PREVIEW, PDF_IMAGE";

/// Die Warnung, wenn ein Programm ins Lager wechselt (einmal je Lauf).
///
/// Sie sagt mit Absicht NICHT „Kein Fenster moeglich“: an diesen Worten
/// erkennt `dhrt test` eine Maschine ohne Bildschirm und uebergeht einen
/// fallenden Fall (`pruefsammlung::KEIN_FENSTER`). Stuende es in der
/// Warnung, galte jeder falsch gerechnete Fall mit Bildern als „nicht
/// pruefbar“ -- auf dem Laeufer ohne OpenGL ebenso wie in den Faellen, die
/// das Lager mit `DHRT_NO_WINDOW` pruefen.
pub fn warnung(befehl: &str) -> String {
    format!("{}: kein Fenster (kein passendes OpenGL oder kein Bildschirm) -- dhrt rechnet die Bilder darum ohne Grafik. So gehen nur {}; SCREEN und alles Zeichnen nicht.",
            befehl.to_uppercase(), LISTE)
}

/// Der Fehler eines Befehls, der ohne Grafik nicht geht, nachdem das Lager
/// gewaehlt ist. Er beginnt wie jeder Fehler ohne Fenster -- `dhrt test`
/// erkennt die Maschine daran.
pub fn nicht_ohne_gl(befehl: &str) -> String {
    let b = befehl.to_uppercase();
    format!("{}: Kein Fenster moeglich -- dhrt rechnet die Bilder hier ohne Grafik, und das kann {} nicht. Ohne Grafik gehen nur {}.",
            b, b, LISTE)
}

pub struct Bildlager {
    /// `None` = freigegeben (der Platz bleibt).
    bilder: Vec<Option<Image>>,
    /// LOADIMAGE: Pfad -> Handle, und je Handle der Stand der Datei (Groesse,
    /// Aenderung) -- wie `Graphics::load_texture_intern`.
    pfade: std::collections::HashMap<String, i64>,
    stand: std::collections::HashMap<i64, (u64, Option<std::time::SystemTime>)>,
    #[cfg(feature = "pdf")]
    vorrat: crate::graphics::VorschauSchriften,
}

impl Bildlager {
    pub fn neu() -> Bildlager {
        // Ohne InitWindow redet raylib auf der Stufe INFO -- auf stdout,
        // mitten in die Ausgabe des Programms.
        unsafe { raylib::ffi::SetTraceLogLevel(crate::graphics::raylib_meldestufe() as i32); }
        Bildlager {
            bilder: Vec::new(),
            pfade: Default::default(),
            stand: Default::default(),
            #[cfg(feature = "pdf")]
            vorrat: Default::default(),
        }
    }

    pub fn ablegen(&mut self, img: Image) -> i64 {
        self.bilder.push(Some(img));
        (self.bilder.len() - 1) as i64
    }

    /// Das Bild hinter einem Handle, oder die Meldung wie in der Grafik
    /// („ungueltiges IMAGE-Handle“, „wurde mit IMAGE_FREE freigegeben“).
    pub fn bild(&mut self, idx: i64, fn_: &str) -> Result<&mut Image, String> {
        match usize::try_from(idx).ok().and_then(|i| self.bilder.get_mut(i)) {
            Some(Some(img)) => Ok(img),
            Some(None) => Err(crate::handle::frei_meldung(fn_, "IMAGE", idx, "IMAGE_FREE")),
            None => Err(crate::handle::ungueltig(fn_, "IMAGE", idx)),
        }
    }

    pub fn kopie(&mut self, idx: i64, fn_: &str) -> Result<Image, String> {
        Ok(self.bild(idx, fn_)?.clone())
    }

    /// IMAGE_FREE: still, auch doppelt; nur ein Handle, das es nie gab, ist
    /// ein Fehler.
    pub fn freigeben(&mut self, idx: i64) -> Result<(), String> {
        match usize::try_from(idx).ok().and_then(|i| self.bilder.get_mut(i)) {
            Some(platz) => {
                *platz = None;
                // sonst gaebe LOADIMAGE fuer denselben Pfad das freie Handle
                self.pfade.retain(|_, h| *h != idx);
                Ok(())
            }
            None => Err(crate::handle::ungueltig("IMAGE_FREE", "IMAGE", idx)),
        }
    }

    /// LOADIMAGE (`path` schon aufgeloest): derselbe Pfad gibt dasselbe
    /// Handle, solange die Datei dieselbe ist -- dieselbe Regel wie in der
    /// Grafik (`Graphics::load_texture_intern`, dort die Gruende).
    pub fn laden(&mut self, path: &str) -> Result<i64, String> {
        let stand = std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()));
        let roh = !crate::exif::ausrichten_an();
        let schluessel = |p: &str| if roh { format!("{}|roh", p) } else { p.to_string() };
        if let Some(&h) = self.pfade.get(&schluessel(path)) {
            match (self.stand.get(&h), stand) {
                (Some(alt), Some(jetzt)) if *alt != jetzt => {}
                _ => return Ok(h),
            }
        }
        let (img, _) = crate::graphics::bild_datei_laden(path)?;
        let h = self.ablegen(img);
        if let Some(st) = stand { self.stand.insert(h, st); }
        self.pfade.insert(schluessel(path), h);
        if let Ok(abs) = std::fs::canonicalize(path) {
            self.pfade.insert(schluessel(&abs.to_string_lossy()), h);
        }
        Ok(h)
    }

    pub fn neu_leer(&mut self, w: i32, h: i32, farbe: Option<i64>) -> Result<i64, String> {
        Ok(self.ablegen(bild_leer(w, h, farbe)?))
    }

    /// Die Punkte eines Bildes fuer ein eigenes Modul (wie
    /// `Graphics::image_punkte_zugriff`, nur ohne Textur zum Nachladen).
    pub fn punkte(&mut self, idx: i64, fn_: &str, f: &mut dyn FnMut(&mut [u8], i32, i32)) -> Result<(), String> {
        let img = self.bild(idx, fn_)?;
        let rgba = raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8;
        if img.format != rgba as i32 { img.set_format(rgba); }
        let (w, h) = (img.width, img.height);
        let n = (w.max(0) as usize) * (h.max(0) as usize) * 4;
        let px: &mut [u8] = unsafe { std::slice::from_raw_parts_mut(img.data as *mut u8, n) };
        f(px, w, h);
        Ok(())
    }

    /// SVG-Daten in `breite` x `hoehe` (IMAGE_LOAD_SVG, IMAGE_FROM_SVG).
    pub fn svg(&mut self, daten: &[u8], ordner: Option<&std::path::Path>, breite: i64, hoehe: i64, fn_: &str) -> Result<i64, String> {
        let (px, w, h) = crate::svg::rastern(daten, ordner, breite, hoehe, fn_)?;
        Ok(self.ablegen(rgba_bild(&px, w, h)))
    }

    #[cfg(feature = "pdf")]
    pub fn pdf_vorschau(&mut self, ops: &[crate::pdf::Op], breite_mm: f64, hoehe_mm: f64, breite_px: i32,
                        schriften: &[Option<(String, crate::pdf::SchriftDaten)>]) -> i64 {
        let img = crate::graphics::Graphics::pdf_vorschau_bild(ops, breite_mm, hoehe_mm, breite_px, schriften, &mut self.vorrat);
        self.ablegen(img)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Ohne Fenster, wie auf einem Rechner ohne OpenGL: `cargo test` legt
    // nie eins an.
    #[test]
    fn handles_wie_in_der_grafik() {
        let mut l = Bildlager::neu();
        let a = l.neu_leer(4, 3, Some(0xFF0000)).unwrap();
        let b = l.neu_leer(2, 2, None).unwrap();
        assert_eq!((a, b), (0, 1));
        assert_eq!(l.bild(a, "IMAGEWIDTH").unwrap().width, 4);
        let p = crate::graphics::bild_punkt(l.bild(a, "GETPIXEL").unwrap(), 1, 1, false);
        assert_eq!(p, 0xFF0000);
        l.freigeben(a).unwrap();
        l.freigeben(a).unwrap();
        assert!(l.bild(a, "IMAGEWIDTH").unwrap_err().contains("IMAGE_FREE"));
        assert!(l.bild(7, "IMAGEWIDTH").unwrap_err().contains("ungueltig"));
        assert!(l.freigeben(7).is_err());
        // ein neues Bild bekommt nicht den freien Platz
        assert_eq!(l.neu_leer(1, 1, None).unwrap(), 2);
    }

    #[test]
    fn png_hin_und_zurueck() {
        let mut l = Bildlager::neu();
        let a = l.neu_leer(5, 2, Some(0x00FF00)).unwrap();
        let png = crate::graphics::bild_als_png(l.kopie(a, "IMAGE_TO_BUFFER").unwrap(), false).unwrap();
        let zurueck = crate::graphics::bild_dekodieren(&png, "IMAGE_FROM_BUFFER", None).unwrap();
        assert_eq!((zurueck.width, zurueck.height), (5, 2));
    }
}
