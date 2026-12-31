//! raylib-Grafik-Backend (Schritt 4). Nur mit `--features graphics`.
//!
//! Modell: Draw-Builtins zeichnen NICHT sofort, sondern haengen ein `Cmd`
//! an eine Liste. `CLS` leert die Liste + merkt die Clear-Farbe. `FLIP`
//! rendert alle Cmds in einem `begin_drawing`/`end_drawing`-Block und
//! praesentiert. Das vermeidet, raylibs Draw-Handle ueber Builtin-Aufrufe
//! hinweg zu halten (Borrow-Checker) und braucht keine Render-Texture.
//!
//! Pixel-Output ist renderer-abhaengig (raylib/GPU) und nicht golden-testbar
//! -- verifiziert wird per Headless-Screenshot (DHRT_FRAMES/DHRT_SCREENSHOT);
//! deterministisch testbar ist nur `PRINT`/stdout.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use raylib::prelude::*;

// Web (emscripten): yieldet ans Browser-Event-Loop. Mit `-s ASYNCIFY` (vom
// build_wasm.py gesetzt) wickelt das den kompletten Rust-Stack ab und setzt ihn
// beim naechsten Tick fort -- so kooperiert der blockierende DH-Render-Loop
// (`WHILE ... FLIP() ... WEND`) mit dem Browser, statt den Tab einzufrieren.
#[cfg(target_os = "emscripten")]
extern "C" {
    /// rust/web_bibliothek.js: bis zum naechsten Bild des Bildschirms warten,
    /// fruehestens `ms` nach dem vorigen (0 = beim naechsten).
    fn dhrt_bild_abwarten(ms: f64);
}

/// Browser: wann das Programm zuletzt an den Browser abgegeben hat.
#[cfg(target_os = "emscripten")]
static WEB_ABGEGEBEN: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Will jemand das Fenster schliessen? Im Browser nie -- raylib wartet dort
/// aber bei JEDER Frage 12 ms, und eine Schleife `WHILE NOT QUITREQUESTED()`
/// kam so nie auf 60 Bilder. FLIP gibt schon ab; gewartet wird darum nur, wenn
/// das lange her ist (eine Schleife ohne FLIP hinge sonst fest).
fn fenster_soll_zu(rl: &RaylibHandle) -> bool {
    #[cfg(target_os = "emscripten")]
    {
        let zuletzt = *WEB_ABGEGEBEN.lock().unwrap_or_else(|e| e.into_inner());
        if zuletzt.is_some_and(|t| t.elapsed().as_millis() < 100) { return false; }
    }
    let zu = rl.window_should_close();
    #[cfg(target_os = "emscripten")]
    web_abgegeben();
    zu
}

#[cfg(target_os = "emscripten")]
fn web_abgegeben() {
    *WEB_ABGEGEBEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
}
use raylib::core::shaders::RaylibShader;   // get_shader_location auf Shader
use raylib::core::texture::RaylibRenderTexture2D;   // .texture() auf RenderTexture2D

/// Die Handle-Regel (CLAUDE.md, Handles) fuer eine Art mit Freigabe: einen
/// Platz, den es nie gab, und einen freigegebenen melden verschiedene Saetze
/// (`handle::griff_merker`, dieselben wie bei allen Arten).
fn griff(fn_: &str, art: &str, frei_befehl: &str, h: i64, frei: &[bool]) -> Result<usize, String> {
    crate::handle::griff_merker(fn_, art, frei_befehl, h, frei)
}

/// Shader aus Quelltext, so wie raylib ihn liefert: scheitert das Uebersetzen,
/// ist es raylibs Vorgabe-Shader. sola-raylib meldet dafuer ein `Err` ohne
/// Shader; die Aufrufer hier pruefen selbst (`id == 0`, Vorgabe-Shader,
/// `is_shader_valid`) und brauchen den Shader auch im Fehlerfall -- so wie
/// `load_shader_from_memory` von raylib-rs 6.0 ihn lieferte.
fn shader_aus_quelltext(vs: Option<&str>, fs: Option<&str>) -> Shader {
    let vs = vs.map(|t| std::ffi::CString::new(t).unwrap_or_default());
    let fs = fs.map(|t| std::ffi::CString::new(t).unwrap_or_default());
    let vs_p = vs.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
    let fs_p = fs.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
    // SAFETY: raylib liefert einen eigenen Shader, den nur dieser Wert besitzt.
    unsafe { Shader::from_raw(raylib::ffi::LoadShaderFromMemory(vs_p as _, fs_p as _)) }
}

/// Das Format einer Bilddatei an ihren ersten Bytes, als Endung fuer
/// raylibs LoadImageFromMemory. None = keins, das dhrt laden kann.
fn bildformat(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) { Some(".png") }
    else if b.starts_with(&[0xFF, 0xD8, 0xFF]) { Some(".jpg") }
    else if b.starts_with(b"BM") && b.len() > 14 { Some(".bmp") }
    else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") { Some(".gif") }
    else if b.starts_with(b"qoif") { Some(".qoi") }
    else if b.starts_with(b"DDS ") { Some(".dds") }
    else { None }
}

/// Bytes einer Bilddatei zu einem Bild -- EIN Weg fuer LOADIMAGE und
/// IMAGE_FROM_BUFFER. raylib liest, was es an den ersten Bytes erkennt;
/// WebP und TIFF liest `bildlesen` (HEIC meldet es mit Grund). Was keiner
/// erkennt, bekommt raylib mit der Endung der Datei (so wie frueher
/// `LoadImage`, das nur nach der Endung ging). Ein Foto mit
/// EXIF-Ausrichtung steht danach aufrecht (`IMAGE_SET_AUTO_ORIENT`).
pub(crate) fn bild_dekodieren(bytes: &[u8], fn_: &str, pfad: Option<&str>) -> Result<Image, String> {
    let mut img = bild_dekodieren_roh(bytes, fn_, pfad)?;
    // HEIC/AVIF tragen die Drehung im Container (`irot`/`imir`), und die
    // gilt -- EXIF ist dort nach der Norm nur Auskunft. Der Leser (WIC)
    // wendet sie selbst an; iPhones schreiben sie zusaetzlich als EXIF 6,
    // nach EXIF gedreht stuende das Foto doppelt gedreht auf dem Kopf.
    let heif = crate::bildlesen::art(bytes) == Some(crate::bildlesen::Art::Heic);
    if crate::exif::ausrichten_an() && !heif {
        if let Some(o) = crate::exif::ausrichtung(bytes) {
            use crate::exif::Schritt;
            for s in crate::exif::schritte(o) {
                match s {
                    Schritt::Rechts => img.rotate_cw(),
                    Schritt::Links => img.rotate_ccw(),
                    Schritt::Waagrecht => img.flip_horizontal(),
                    Schritt::Senkrecht => img.flip_vertical(),
                }
            }
        }
    }
    Ok(img)
}

fn bild_dekodieren_roh(bytes: &[u8], fn_: &str, pfad: Option<&str>) -> Result<Image, String> {
    let unlesbar = || match pfad {
        Some(p) => crate::builtins::bild_unlesbar(p, fn_),
        None => format!("{}: die Bytes sind kein bekanntes Bildformat (PNG, JPG, BMP, GIF, QOI, DDS, WebP, TIFF)", fn_),
    };
    // Ein SVG wird in seiner natuerlichen Groesse gerastert (svg.rs);
    // gezeichnet in einer anderen, rastert bildschaerfe.rs es neu.
    if crate::svg::ist_svg(bytes, pfad) {
        let ordner = pfad.and_then(|p| std::path::Path::new(p).parent());
        let (px, w, h) = crate::svg::rastern(bytes, ordner, -1, -1, fn_)?;
        return Ok(rgba_bild(&px, w, h));
    }
    if let Some(a) = crate::bildlesen::art(bytes) {
        let (px, w, h) = crate::bildlesen::lesen(bytes, a, fn_)?;
        return Ok(rgba_bild(&px, w, h));
    }
    let art = match bildformat(bytes) {
        Some(a) => a.to_string(),
        None => match pfad.and_then(|p| std::path::Path::new(p).extension()).and_then(|e| e.to_str()) {
            Some(e) => format!(".{}", e.to_ascii_lowercase()),
            None => return Err(unlesbar()),
        },
    };
    if i32::try_from(bytes.len()).is_err() { return Err(unlesbar()); }
    match ohne_warnungen(|| Image::load_image_from_mem(&art, bytes)) {
        Ok(img) if img.width > 0 && img.height > 0 => Ok(img),
        _ => Err(match pfad {
            Some(_) => unlesbar(),
            None => format!("{}: {} liess sich nicht lesen", fn_, &art[1..]),
        }),
    }
}

/// RGBA-Punkte (Zeile fuer Zeile) als raylib-Bild.
pub(crate) fn rgba_bild(px: &[u8], w: u32, h: u32) -> Image {
    let img = Image::gen_image_color(w as i32, h as i32, Color::new(0, 0, 0, 0));
    unsafe { std::ptr::copy_nonoverlapping(px.as_ptr(), img.data as *mut u8, px.len().min((w as usize) * (h as usize) * 4)); }
    img
}

// --- Bilder auf der CPU ----------------------------------------------------
//
// Was ein Bild nur im Speicher braucht, steht hier als freie Funktion. Die
// Grafik (mit einer GL-Textur daneben) und das Bildlager ohne OpenGL
// (bildlager.rs) rechnen mit denselben -- nie eine zweite Regel. raylibs
// Bildbefehle (`Image*`, `GenImage*`, `LoadFontFromMemory`) laufen ohne
// Fenster; nur Texturen brauchen den GL-Kontext.

/// IMAGE_NEW: ein neues Bild. Ohne Farbe vollstaendig DURCHSICHTIG (siehe
/// `Graphics::image_new`).
pub(crate) fn bild_leer(w: i32, h: i32, farbe: Option<i64>) -> Result<Image, String> {
    let (w, h) = Graphics::check_gentex_dims("IMAGE_NEW", w, h)?;
    let c = match farbe { Some(v) => col(v), None => Color::new(0, 0, 0, 0) };
    Ok(Image::gen_image_color(w, h, c))
}

/// LOADIMAGE: eine Bilddatei lesen (`path` schon aufgeloest). Liefert das
/// Bild und die Bytes (ein SVG braucht sie spaeter zum Neurastern).
pub(crate) fn bild_datei_laden(path: &str) -> Result<(Image, Vec<u8>), String> {
    // Vorher pruefen: raylib sagt sonst nur "image data is null, either
    // the file doesnt exist or the image type is unsupported".
    crate::builtins::datei_da(path, "LOADIMAGE")?;
    // Die Bytes liest Rust (`std::fs` kann jeden Pfad), nicht raylib: dessen
    // `fopen` scheiterte unter Windows an Umlauten im Pfad und meldete dann
    // "beschaedigt" (Bildzwilling, Befund 6).
    let bytes = crate::builtins::datei_lesen(path, "LOADIMAGE")?;
    let img = bild_dekodieren(&bytes, "LOADIMAGE", Some(path))?;
    Ok((img, bytes))
}

/// IMAGE_SAVE: die Endung entscheidet ueber das Format.
pub(crate) fn bild_speichern(img: &Image, pfad: &str, ohne_alpha: bool) -> Result<(), String> {
    if ohne_alpha {
        // Ohne Deckkraft-Kanal (RGB): Druckdienste lehnen ein PNG mit
        // Alphakanal ab, auch wenn jeder Punkt deckend ist. Die Deckkraft
        // wird dabei WEGGELASSEN, nicht verrechnet -- wer einen Grund will,
        // legt das Bild vorher mit IMAGE_DRAW_IMAGE auf ein deckendes.
        let mut kopie = img.clone();
        kopie.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8);
        bild_schreiben(&kopie, pfad, "IMAGE_SAVE")
    } else {
        bild_schreiben(img, pfad, "IMAGE_SAVE")
    }
}

/// IMAGE_TO_BUFFER: das Bild als PNG-Bytes (raylib schreibt in den Speicher
/// nur PNG). `ohne_alpha` wie bei IMAGE_SAVE.
pub(crate) fn bild_als_png(mut img: Image, ohne_alpha: bool) -> Result<Vec<u8>, String> {
    let ziel = if ohne_alpha { raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8 }
               else { raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 };
    // ExportImageToMemory kennt nur die unkomprimierten 8-Bit-Formate.
    img.set_format(ziel);
    let daten = img.export_image_to_memory(".png")
        .map_err(|e| format!("IMAGE_TO_BUFFER: {}", e))?;
    if daten.is_empty() { return Err("IMAGE_TO_BUFFER: raylib hat nichts geschrieben".into()); }
    Ok(daten.to_vec())
}

/// Die Punkte eines Bildes als RGBA (Zeile fuer Zeile) -- fuer PDF_IMAGE.
pub(crate) fn bild_rgba(mut img: Image, fn_: &str) -> Result<(Vec<u8>, u32, u32), String> {
    img.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
    let (w, h) = (img.width.max(0) as usize, img.height.max(0) as usize);
    if w == 0 || h == 0 { return Err(format!("{}: das Bild ist leer", fn_)); }
    let px = unsafe { std::slice::from_raw_parts(img.data as *const u8, w * h * 4) }.to_vec();
    Ok((px, w as u32, h as u32))
}

/// Die Masse von IMAGE_SCALE pruefen -- vor dem Handle, wie bisher.
pub(crate) fn skalier_mass_pruefen(w: i32, h: i32) -> Result<(), String> {
    if w <= 0 || h <= 0 { return Err("IMAGE_SCALE: w und h muessen > 0 sein".into()); }
    // Dieselbe Grenze wie IMAGE_NEW: IMAGE_SCALE(b, 50000, 50000) war ein
    // Speicherzugriffsfehler in raylib (0xC0000005).
    Graphics::check_gentex_dims("IMAGE_SCALE", w, h).map(|_| ())
}

/// IMAGE_SCALE: ohne Filter raylibs Glaetten, mit Filter wie Pillow
/// (resample.rs).
pub(crate) fn bild_skaliert(mut img: Image, w: i32, h: i32, filter: Option<crate::resample::Filter>) -> Result<Image, String> {
    skalier_mass_pruefen(w, h)?;
    match filter {
        None => { img.resize(w, h); Ok(img) }
        Some(f) => {
            let (px, b, hh) = bild_rgba(img, "IMAGE_SCALE")?;
            let neu = crate::resample::skalieren(&px, b as usize, hh as usize, w as usize, h as usize, f);
            Ok(rgba_bild(&neu, w as u32, h as u32))
        }
    }
}

/// Text fuer raylibs C-Aufrufe: ohne Nullzeichen, an denen sie enden.
fn ohne_null(t: &str) -> std::borrow::Cow<'_, str> {
    if t.contains('\0') { t.replace('\0', "").into() } else { t.into() }
}

/// Die Nummer eines Fingers fuer raylib. Es nimmt sie als `int`: darueber
/// wuerde sie negativ und laese vor dem Feld der Finger (Absturz).
fn finger_nr(i: i64) -> u32 { i.clamp(0, i32::MAX as i64) as u32 }

/// Ein Kreis, der weit ueber das Bild reicht: Zeile fuer Zeile IM Bild.
/// raylibs ImageDrawCircle laeuft den ganzen Umfang ab und rechnet dabei in
/// `int` -- mit einem riesigen Radius kam es nie zurueck.
fn riesenkreis(img: &mut Image, cx: i64, cy: i64, r: i64, farbe: Color) {
    for y in 0..img.height as i64 {
        let dy = y - cy;
        if dy.abs() > r { continue; }
        let halb = ((r as f64 + dy as f64) * (r as f64 - dy as f64)).sqrt().round() as i64;
        let (von, bis) = ((cx - halb).max(0), (cx + halb).min(img.width as i64 - 1));
        if von <= bis { img.draw_rectangle(von as i32, y as i32, (bis - von + 1) as i32, 1, farbe); }
    }
}

/// IMAGE_CROP: ein Ausschnitt.
pub(crate) fn bild_zugeschnitten(mut img: Image, x: i32, y: i32, w: i32, h: i32) -> Result<Image, String> {
    if w <= 0 || h <= 0 { return Err("IMAGE_CROP: w und h muessen > 0 sein".into()); }
    // Den Teil nehmen, der im Bild liegt -- hier gerechnet, nicht in raylib:
    // ImageCrop zieht einen Ausschnitt links oder oberhalb des Bildes auf eine
    // negative Breite und stuerzt ab (0xC0000005) oder liefert "5 x -15".
    let (links, oben) = (x.max(0) as i64, y.max(0) as i64);
    let rechts = (x as i64 + w as i64).min(img.width as i64);
    let unten = (y as i64 + h as i64).min(img.height as i64);
    if rechts <= links || unten <= oben {
        return Err(format!("IMAGE_CROP: der Ausschnitt ({}, {}, {}x{}) liegt ausserhalb des Bildes ({}x{})",
                           x, y, w, h, img.width, img.height));
    }
    img.crop(Rectangle::new(links as f32, oben as f32, (rechts - links) as f32, (unten - oben) as f32));
    Ok(img)
}

/// GETPIXEL (0xRRGGBB) bzw. GETALPHA (0..255); -1 ausserhalb des Bildes.
pub(crate) fn bild_punkt(img: &mut Image, x: i32, y: i32, alpha: bool) -> i64 {
    if x < 0 || y < 0 || x >= img.width || y >= img.height { return -1; }
    let c = img.get_color(x, y);
    if alpha { c.a as i64 } else { ((c.r as i64) << 16) | ((c.g as i64) << 8) | (c.b as i64) }
}

/// Die Schriften der PDF-Vorschau, je (Name, Pixelgroesse) mit den Zeichen,
/// die sie schon kennen.
#[cfg(feature = "pdf")]
pub(crate) type VorschauSchriften = HashMap<(String, i32), (Font, String)>;

/// Eine Schrift aus TTF-Bytes in `groesse` Pixeln, mit den Zeichen von
/// `zeichen`. Ueber raylibs C-Aufruf statt `RaylibHandle::load_font_from_memory`:
/// der will ein Fenster, und ohne OpenGL (bildlager.rs) gibt es keins. raylib
/// legt dann keine Textur an (seine GL-Aufrufe fragen `isGpuReady`), die
/// Zeichenbilder fuer ImageDrawTextEx entstehen trotzdem.
#[cfg(feature = "pdf")]
fn schrift_aus_speicher(daten: &[u8], groesse: i32, zeichen: &str) -> Option<Font> {
    crate::schriftpruefung::backbar(daten, groesse, zeichen).ok()?;
    let text = std::ffi::CString::new(zeichen).ok()?;
    let art = std::ffi::CString::new(".ttf").ok()?;
    let laenge = i32::try_from(daten.len()).ok()?;
    let f = ohne_warnungen(|| unsafe {
        let mut n = 0;
        let cps = raylib::ffi::LoadCodepoints(text.as_ptr(), &mut n);
        let f = raylib::ffi::LoadFontFromMemory(art.as_ptr(), daten.as_ptr(), laenge, groesse, cps, n);
        raylib::ffi::UnloadCodepoints(cps);
        f
    });
    if f.glyphs.is_null() { return None; }
    let mut f = f;
    // Ohne GL keine Textur -- und raylibs MeasureTextEx misst eine Schrift
    // ohne Textur als leer, ImageDrawTextEx setzte nichts (gemessen: die
    // Vorschau ohne Fenster blieb ohne Text). Die Kennung sagt nur
    // „geladen“; eine Textur braucht ohne Fenster niemand, und
    // sola-raylib gibt ohne Fenster nur die Zeichendaten frei.
    if f.texture.id == 0 { f.texture.id = OHNE_TEXTUR; }
    Some(unsafe { Font::from_raw(f) })
}

/// Die Kennung einer Schrift ohne Textur (siehe `schrift_aus_speicher`).
#[cfg(feature = "pdf")]
const OHNE_TEXTUR: u32 = u32::MAX;

/// raylibs eingebaute Pixelschrift bereithalten. InitWindow laedt sie; ohne
/// Fenster (bildlager.rs) fehlt sie, und ImageText griffe in leere Zeichen.
/// ImageDrawText laedt sie selbst nach -- einmal angestossen, bleibt sie.
#[cfg(feature = "pdf")]
fn standardschrift_sichern() {
    unsafe {
        if !raylib::ffi::GetFontDefault().glyphs.is_null() { return; }
        let mut leer = raylib::ffi::GenImageColor(1, 1, Color::BLANK.into());
        ohne_warnungen(|| raylib::ffi::ImageDrawText(&mut leer, c" ".as_ptr(), 0, 0, 10, Color::BLANK.into()));
        raylib::ffi::UnloadImage(leer);
    }
}

/// raylibs Pixelschrift fuer Text in Bildern, und ob sie ohne Textur ist
/// (ohne Fenster). Dann traegt die Kopie die Kennung `OHNE_TEXTUR`, sonst
/// misst raylib jeden Text als leer (siehe `schrift_aus_speicher`).
#[cfg(feature = "pdf")]
fn standardschrift() -> (raylib::ffi::Font, bool) {
    standardschrift_sichern();
    let mut f = unsafe { raylib::ffi::GetFontDefault() };
    let ohne = f.texture.id == 0;
    if ohne { f.texture.id = OHNE_TEXTUR; }
    (f, ohne)
}

/// raylibs ImageTextEx in der Pixelschrift, ohne Fenster. raylib setzt den
/// Text in der Grundgroesse und vergroessert ihn dann; seine Pixelschrift
/// erkennt es an der Textur und nimmt fuer sie ResizeNN (Punkt fuer Punkt).
/// Die Kopie mit Kennung hielte es fuer eine fremde Schrift und glaettete --
/// darum hier derselbe Weg von Hand, damit das Bild dasselbe ist wie mit
/// Fenster.
#[cfg(feature = "pdf")]
fn text_bild_ohne_textur(f: raylib::ffi::Font, text: &str, groesse: f32, abstand: f32, farbe: Color) -> Option<Image> {
    use raylib::ffi;
    let t = std::ffi::CString::new(text).ok()?;
    unsafe {
        let basis = f.baseSize as f32;
        let im_mass = ffi::MeasureTextEx(f, t.as_ptr(), basis, abstand);
        let text_mass = ffi::MeasureTextEx(f, t.as_ptr(), groesse, abstand);
        let mut im = ffi::ImageTextEx(f, t.as_ptr(), basis, abstand, farbe.into());
        if text_mass.y != im_mass.y {
            let faktor = text_mass.y / im_mass.y;
            ffi::ImageResizeNN(&mut im, (im_mass.x * faktor) as i32, (im_mass.y * faktor) as i32);
        }
        Some(Image::from_raw(im))
    }
}

/// Text in raylibs Pixelschrift in ein Bild -- ImageDrawText. Ohne Fenster
/// derselbe Weg von Hand (`text_bild_ohne_textur`); ImageDrawText selbst
/// hielte die Schrift dort bei jedem Aufruf fuer ungeladen und laede sie neu.
#[cfg(feature = "pdf")]
fn bild_text_standard(img: &mut Image, text: &str, x: i32, y: i32, groesse: i32, farbe: Color) {
    let (f, ohne) = standardschrift();
    if !ohne {
        img.draw_text(text, x, y, groesse, farbe);
        return;
    }
    // ImageDrawText = ImageDrawTextEx(Pixelschrift, Groesse, Abstand 1)
    let Some(t) = text_bild_ohne_textur(f, text, groesse as f32, 1.0, farbe) else { return };
    let (w, h) = (t.width as f32, t.height as f32);
    unsafe {
        raylib::ffi::ImageDrawImagePro(img.as_mut(), *t.as_ref(), Rectangle::new(0.0, 0.0, w, h).into(),
            Rectangle::new(x as f32, y as f32, w, h).into(), Vector2::new(0.0, 0.0).into(), 0.0, Color::WHITE.into());
    }
}

/// Text in raylibs Pixelschrift als eigenes Bild -- ImageText (gedrehter
/// Text der PDF-Vorschau). Ohne Fenster wie `bild_text_standard`.
#[cfg(feature = "pdf")]
fn text_bild_standard(text: &str, groesse: i32, farbe: Color) -> Image {
    let (f, ohne) = standardschrift();
    if !ohne { return Image::image_text(text, groesse, farbe); }
    // ImageText: mindestens 10 Punkte, Abstand Groesse/10 (ganzzahlig)
    let g = groesse.max(10);
    text_bild_ohne_textur(f, text, g as f32, (g / 10) as f32, farbe)
        .unwrap_or_else(|| Image::gen_image_color(1, 1, Color::BLANK))
}

#[cfg(test)]
mod ziel_folge_tests {
    use super::ziel_folge;
    fn folge(w: &[usize], kanten: &[(usize, usize)]) -> Vec<usize> {
        ziel_folge(w, |i| kanten.iter().filter(|k| k.0 == i).map(|k| k.1).collect())
    }
    #[test]
    fn gezeigtes_kommt_zuerst() {
        assert_eq!(folge(&[0, 1, 2], &[(0, 1), (1, 2)]), [2, 1, 0]);
        assert_eq!(folge(&[2, 1, 0], &[(0, 1), (1, 2)]), [2, 1, 0]);
        // Zweimal gezeigt, einmal gespielt
        assert_eq!(folge(&[0], &[(0, 1), (0, 2), (1, 3), (2, 3), (0, 3)]), [3, 1, 2, 0]);
    }
    #[test]
    fn im_kreis_kommt_die_vorderste_wurzel_zuletzt() {
        assert_eq!(folge(&[1, 0], &[(0, 1), (1, 0)]), [0, 1]);
        assert_eq!(folge(&[0, 1], &[(0, 1), (1, 0)]), [1, 0]);
        assert_eq!(folge(&[0], &[(0, 0)]), [0]);
    }
    #[test]
    fn eine_lange_kette_braucht_keinen_stapel() {
        let n = 200_000;
        assert_eq!(ziel_folge(&[0], |i| if i < n { vec![i + 1] } else { vec![] }).len(), n + 1);
    }
}

#[cfg(test)]
mod bildformat_tests {
    use super::bildformat;
    #[test]
    fn erkennt_die_formate_an_den_ersten_bytes() {
        assert_eq!(bildformat(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]), Some(".png"));
        assert_eq!(bildformat(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(".jpg"));
        assert_eq!(bildformat(b"BM\x36\x00\x00\x00\x00\x00\x00\x00\x36\x00\x00\x00\x28"), Some(".bmp"));
        assert_eq!(bildformat(b"GIF89a.."), Some(".gif"));
        assert_eq!(bildformat(b"qoif...."), Some(".qoi"));
        assert_eq!(bildformat(b"DDS |..."), Some(".dds"));
        assert_eq!(bildformat(b"BM"), None);
        assert_eq!(bildformat(b"hallo welt"), None);
        assert_eq!(bildformat(&[]), None);
    }
}

#[derive(Clone)]
enum Cmd {
    Clear(Color),
    Pixel(i32, i32, Color),
    Line(i32, i32, i32, i32, Color),
    BoxFill(i32, i32, i32, i32, Color),
    RectLines(i32, i32, i32, i32, Color),
    Circle(i32, i32, f32, Color),
    Triangle(i32, i32, i32, i32, i32, i32, Color),
    TriLines(i32, i32, i32, i32, i32, i32, Color),
    Ellipse(i32, i32, i32, i32, Color, bool), // cx, cy, rh, rv, color, filled
    Poly(Vec<(i32, i32)>, f32, Color, bool),  // points, thick, color, closed
    FillPoly(Vec<(i32, i32)>, Color),
    // x, y, text, size, color, font_idx (-1 = Default), spacing
    Text(i32, i32, String, i32, Color, i64, f32),
    /// Text mit Stil, der nachgebildet werden muss: Bits aus `schnitt`
    /// (fett = zweiter Zug, kursiv = geneigte Glyphen, Linien darunter
    /// bzw. hindurch). Ein echter Schnitt steckt schon im Font-Handle.
    TextStil(i32, i32, String, i32, Color, i64, f32, u8),
    // TEXTROT: (cx, cy, text, groesse, farbe, font, spacing, winkel_grad, skala)
    TextRot(i32, i32, String, i32, Color, i64, f32, f32, f32),
    // Review-Fund: Texture/TexturePart/TextureFlipped/AtlasDraw hatten keine
    // vom cam_zoom unabhaengige Ziel-Groesse -- die Ziel-Rechtecke wurden beim
    // Replay entweder aus der Quell-Groesse (sw,sh) uebernommen oder aus der
    // rohen Textur-Breite/-Hoehe gelesen, in beiden Faellen NUR mit dem
    // SCREEN()-Skalierungsfaktor `s` multipliziert, nie mit `cam_zoom`
    // (CAMERA_SET-Zoom). TextureRect/SpriteDraw machten es schon richtig
    // (ssize()/cam_zoom-Multiplikation beim EMIT, bevor der Cmd gebaut wird)
    // -- jetzt tragen auch diese Varianten eine explizite, bereits
    // zoom-skalierte Ziel-Groesse.
    Texture(usize, i32, i32, i32, i32),               // tex, x, y, dw, dh (zoom-skaliert)
    TexturePart(usize, i32, i32, i32, i32, i32, i32, i32, i32), // tex, sx,sy,sw,sh, dx,dy, dw,dh
    TexturePartEx(usize, i32, i32, i32, i32, i32, i32, i32, i32), // +dw,dh (skaliert)
    TextureRect(usize, i32, i32, i32, i32),           // tex skaliert in dx,dy,dw,dh (bounds-safe)
    TextureRectTint(usize, i32, i32, i32, i32, Color), // dasselbe mit Toenung/Deckkraft
    TexturePartExTint(usize, i32, i32, i32, i32, i32, i32, i32, i32, Color), // Ausschnitt skaliert, getoent
    TextureFlipped(usize, i32, i32, i32, i32, bool, bool), // tex, x, y, dw, dh, flip_h, flip_v
    TextureRot(usize, i32, i32, f32, f32, Color),      // tex, cx, cy, winkel_grad, skala (inkl. cam_zoom), tint (um Zentrum)
    // DRAW_IMAGE mit allem: tex, src(sx,sy,sw,sh), dst(dx,dy,dw,dh; dw/dh zoom-skaliert),
    // winkel_grad (um die Mitte des Ziels), flip_x, flip_y, tint
    TextureVoll(usize, i32, i32, i32, i32, i32, i32, i32, i32, f32, bool, bool, Color),
    AtlasDraw(usize, i32, i32, i32, i32, i32, i32, i32, i32, bool, bool, Color), // tex, sx,sy,sw,sh, dx,dy, dw,dh, flip_h, flip_v, tint
    // tex, src(sx,sy,sw,sh), dst(dx,dy,dw,dh), flip_x, flip_y, tint
    SpriteDraw(usize, i32, i32, i32, i32, i32, i32, i32, i32, bool, bool, Color),
    // Clip-Stack (Scissor): Push schneidet mit dem aktuellen Clip, Pop stellt
    // den vorigen wieder her. Koordinaten logisch (pre-scale), beim Replay * s.
    ScissorPush(i32, i32, i32, i32),
    ScissorPop,
    /// Verformung um (cx, cy): verschieben (dx, dy), drehen (Grad),
    /// vergroessern je Achse -- bis VerformungEnde (Animationen und Gleiten
    /// der gui).
    Verformung(i32, i32, f32, f32, f32, f32, f32),
    /// Was bisher gezeichnet ist, in diesem Rechteck unscharf (Glas):
    /// x1, y1, x2, y2, Radius der Unschaerfe, Eckenradius -- nur auf der
    /// Hauptflaeche (`UNSCHAERFE_ZIEL`), sonst nichts.
    Unschaerfe(i32, i32, i32, i32, i32, i32),
    /// Eine Schicht: was bis SchichtEnde kommt, in ein Renderziel, das dann
    /// mit Deckkraft und Farbton aufgelegt wird (Ablaeufe der gui) -- nur
    /// auf der Hauptflaeche ohne POSTFX (`SCHICHT_ZIEL`), sonst wie ohne.
    SchichtAnfang(Color),
    SchichtEnde,
    VerformungEnde,
    // 2D-Extras (Batch 1): dicke Linien, runde Rechtecke, Gradienten, Splines.
    LineEx(i32, i32, i32, i32, f32, Color),            // x1,y1,x2,y2, thick, color
    RoundRect(i32, i32, i32, i32, i32, Color, bool),   // x1,y1,x2,y2, radius, color, filled
    GradientRect(i32, i32, i32, i32, Color, Color, bool), // x1,y1,x2,y2, c1, c2, vertical
    Spline(Vec<(i32, i32)>, f32, Color),               // points, thick, color
    /// Rundes Rechteck mit SENKRECHTEM Verlauf: x1,y1,x2,y2, Eckenradius,
    /// Farbe oben, Farbe unten.
    ///
    /// Der Baustein fuer alles, was plastisch aussehen soll (Knoepfe, Leisten,
    /// Felder). `RoundRect` + `GradientRect` uebereinander geht NICHT sauber:
    /// der Verlauf ist rechteckig und muesste um den Eckenradius eingerueckt
    /// werden, was bei kleinen Widgets als Rand sichtbar bleibt. Hier wird
    /// stattdessen zeilenweise gefuellt und der Eckeneinzug aus dem Radius
    /// gerechnet -- eine Zeichenanweisung, die Schleife laeuft beim Abspielen.
    /// Alpha wird mitinterpoliert, damit auch Glanzkanten (weiss -> unsichtbar)
    /// damit gehen.
    RoundGradient(i32, i32, i32, i32, i32, Color, Color),
    /// Farbverlauf ueber mehrere Farben, in jedem Winkel, rund wie
    /// `RoundGradient` (zeilenweise, Eckeneinzug aus dem Radius): Rechteck,
    /// Radius, Farben, Winkel (Grad, 0 = nach rechts, 90 = nach unten),
    /// Phase 0..1 und ob die Farben im Kreis laufen (die letzte geht wieder
    /// in die erste ueber -- so wandert der Verlauf ohne Naht).
    Farbbahn(i32, i32, i32, i32, i32, Vec<Color>, f32, f32, bool),
    /// Drachenhauch-Nebel ueber einer Flaeche (gui `nebel`): Rechteck, Radius,
    /// Farbe, Staerke 0..1, Zeit der Nebeluhr. Weiche Schwaden aus verdrehtem
    /// Rauschen (NEBEL_GLSL), additiv -- in Bildschirmlage, darum laufen sie
    /// ueber benachbarte Flaechen ohne Naht weiter.
    Nebel(i32, i32, i32, i32, i32, Color, f32, f32),
    /// Kreisring-Ausschnitt: cx, cy, r_innen, r_aussen, winkel_von, winkel_bis,
    /// Farbe, gefuellt. Deckt Kuchenstueck (r_innen = 0), Donut-Segment und
    /// Tacho-Bogen mit EINER Variante ab -- raylibs `draw_ring` kann alle drei.
    /// Winkel in Grad, 0 = rechts, wachsend im Uhrzeigersinn (Bildschirm-y).
    Ring(i32, i32, f32, f32, f32, f32, Color, bool),
    /// Weicher Lichtfleck: Mitte, Halbachsen, Farbe (ihr Alpha = Deckkraft in
    /// der Mitte). Nach aussen laeuft er glockenfoermig auf null aus -- EIN
    /// Faecher aus Dreiecken mit Farbe je Ecke statt gestapelter Ellipsen,
    /// deren Kanten man als Stufen saehe.
    Lichtfleck(i32, i32, f32, f32, Color),
    /// Kreis mit Verlauf von der Mitte (innen) zum Rand (aussen): cx, cy, r.
    CircleGradient(i32, i32, f32, Color, Color),
    /// Rechteck um seine Mitte gedreht: cx, cy, breite, hoehe, winkel (Grad).
    RectPro(i32, i32, i32, i32, f32, Color),
    /// Rechteck mit je einer Farbe in jeder Ecke: x1,y1,x2,y2 und die Farben
    /// oben links, oben rechts, unten rechts, unten links (im Uhrzeigersinn).
    Gradient4(i32, i32, i32, i32, [Color; 4]),
    /// Regelmaessiges Vieleck: cx, cy, ecken, radius, winkel (Grad), Farbe,
    /// Strichbreite (0 = gefuellt).
    Ngon(i32, i32, i32, f32, f32, Color, f32),
    /// Gestrichelte Linie: x1,y1,x2,y2, Strich- und Lueckenlaenge, Farbe.
    LineDashed(i32, i32, i32, i32, i32, i32, Color),
    /// 9-Slice: ein Bild in ein Rechteck gestreckt, die Ecken in ihrer Groesse,
    /// die Raender nur in einer Richtung. tex, Ziel (x, y, b, h), Raender in
    /// der QUELLE (links, oben, rechts, unten) und dieselben im Ziel (mit dem
    /// Kamera-Zoom), Toenung. Neun DrawTexturePro statt DrawTextureNPatch:
    /// raylib zeichnet die Ecken dort in Quellpixeln, sie passten dann weder
    /// zur SCREEN-Skala noch zum Zoom.
    NinePatch(usize, [i32; 4], [i32; 4], [i32; 4], Color),
    /// Kurven aus raylibs Spline-Familie: Art (0 B-Spline, 1 Bezier
    /// quadratisch, 2 Bezier kubisch), Punkte, Strichbreite, Farbe.
    Kurve(u8, Vec<(i32, i32)>, f32, Color),
    BlendMode(i32),                                    // 0=alpha,1=additive,2=multiplied,4=subtract
    RtDraw(usize, i32, i32, f32, Color, bool),         // render-target idx, x, y, scale, tint, flip_v
    /// Ein Ausschnitt eines Render-Targets, vergroessert gestempelt (GUI_WINDOW_ZOOM):
    /// idx, Quelle (x, y, b, h) und Ziel (x, y, b, h) in logischen Punkten.
    RtDrawTeil(usize, [f32; 4], [f32; 4]),
}

/// 3D-Zeichenbefehle (Modul `g3d`). Werden beim FLIP in einem
/// `begin_mode3D`-Block VOR den 2D-Layern gerendert -- das 2D-HUD liegt also
/// immer obenauf. Koordinaten sind Welt-Einheiten (kein Screen-Scale `s`).
#[derive(Clone)]
enum Cmd3D {
    Cube(f32, f32, f32, f32, f32, f32, Color),       // x,y,z, w,h,d
    CubeWires(f32, f32, f32, f32, f32, f32, Color),
    CubeMatrixWires(Rc<[f32; 16]>, Color),
    Sphere(f32, f32, f32, f32, Color),               // cx,cy,cz, r
    SphereWires(f32, f32, f32, f32, Color),
    Cylinder(f32, f32, f32, f32, f32, f32, Color),   // x,y,z, r_top,r_bot, h
    Plane(f32, f32, f32, f32, f32, Color),           // cx,cy,cz, size_x,size_z
    Line(f32, f32, f32, f32, f32, f32, Color),       // x1,y1,z1, x2,y2,z2
    Point(f32, f32, f32, Color),
    Grid(i32, f32),                                  // slices, spacing
    // Geladene/prozedurale Modelle (Index in Graphics.models).
    Model(usize, f32, f32, f32, f32, Color),         // idx, x,y,z, scale, tint
    // idx, x,y,z, achse_x,achse_y,achse_z, winkel, scale, tint
    ModelEx(usize, f32, f32, f32, f32, f32, f32, f32, f32, Color),
    ModelWires(usize, f32, f32, f32, f32, Color),    // idx, x,y,z, scale, tint
    // Modul m3d: Modell mit beliebiger Welt-Matrix (column-major, OpenGL-Order).
    // idx, mat, tint. Gerendert via rl-Matrix-Stack (rlMultMatrixf) -> kein
    // mutabler Model-Borrow noetig; DrawMesh honoriert rlGetMatrixTransform().
    ModelMatrix(usize, Rc<[f32; 16]>, Color),
    ModelMatrixWires(usize, Rc<[f32; 16]>, Color),
    // Modul m3d: GPU-Instancing -- dasselbe Modell mit N Welt-Matrizen in EINEM
    // Draw-Call (raylib DrawMeshInstanced). idx, Matrizen (column-major), tint.
    ModelInstanced(usize, Rc<Vec<[f32; 16]>>, Color),
    // Billboard: Textur (Index), die immer zur Kamera zeigt. idx, x,y,z, size, tint
    Billboard(usize, f32, f32, f32, f32, Color),
    /// Kapsel zwischen zwei Punkten: Anfang, Ende, Radius, Farbe, nur Kanten.
    Capsule([f32; 6], f32, Color, bool),
    /// Zylinder (Kegel) zwischen zwei Punkten: Anfang, Ende, Radien, Farbe.
    CylinderEx([f32; 6], f32, f32, Color),
    /// Zylinder als Kanten, wie Cylinder.
    CylinderWires(f32, f32, f32, f32, f32, f32, Color),
    /// Freies Dreieck, von beiden Seiten sichtbar.
    Triangle3D([f32; 9], Color),
    /// Kreislinie flach auf dem Boden (Ebene y = konstant): Mitte, Radius.
    Circle3D(f32, f32, f32, f32, Color),
    /// Quader als Kanten zwischen zwei Ecken (min, max).
    BBox([f32; 6], Color),
    /// Billboard aus einem Ausschnitt (Sprite-Blatt): idx, Quelle, Mitte,
    /// Hoehe (die Breite folgt dem Seitenverhaeltnis der Quelle), Toenung.
    BillboardPart(usize, [f32; 4], f32, f32, f32, f32, Color),
    /// Billboard mit Breite, Hoehe und Drehung um seine Mitte.
    BillboardEx(usize, f32, f32, f32, f32, f32, f32, Color),
}

struct Layer {
    z: i32,
    cmds: Vec<Cmd>,
}

/// Render-Target (RENDERTARGET_*): eine RenderTexture2D mit eigenem Command-
/// Buffer. RENDERTARGET_BEGIN lenkt `emit` hierher um; beim FLIP wird der Buffer
/// (falls nicht leer) auf die Textur gerendert, bevor die Hauptszene laeuft.
/// Ein natives Fenster (Weg E) mit seinem Render-Ziel und dem Stand der
/// Eingabe ueber die Bilder hinweg.
struct NativPlatz {
    id: u32,
    f: crate::nativfenster::Fenster,
    /// Index in `render_targets`.
    rt: usize,
    /// Groesse in Punkten der gui.
    b: i32,
    h: i32,
    /// Massstab gegen das Hauptfenster (`nativfenster::verhaeltnis`) und
    /// die Groesse in Pixeln, die das Fenster und sein Ziel danach haben.
    k: f32,
    pb: i32,
    ph: i32,
    sichtbar: bool,
    /// Eingang des letzten Bildes (Zustand und Ereignisse).
    e: crate::nativfenster::Eingang,
    knopf_vorher: [bool; crate::nativfenster::MAUSTASTEN],
    knopf_halt: [crate::flanken::Halt; crate::nativfenster::MAUSTASTEN],
    taste_vorher: Vec<bool>,
    taste_halt: Vec<crate::flanken::Halt>,
    /// Getippte Zeichen, bis die gui sie abholt.
    zeichen: Vec<char>,
    schliessen: bool,
    groesse_neu: Option<(i32, i32)>,
    /// Die letzte Groesse vom System: (Punkte, Pixel).
    system_groesse: Option<((i32, i32), (i32, i32))>,
    /// Ist das Hauptfenster sein Besitzer (modaler Dialog)?
    besessen: bool,
    /// Der Adapter fuer Bildschirmleser dieses Fensters (Stufe 4) -- jedes
    /// Fenster des Systems hat seinen eigenen Baum.
    a11y: Option<crate::a11y::A11y>,
    /// Ein Popup-Fenster (Menue ueber den Rand): zeigt den Ausschnitt ab
    /// (x, y) der Flaeche `eigner`; Zeiger und Knoepfe darin gelten fuer
    /// sie, in ihren Koordinaten.
    alias: Option<(u32, i32, i32)>,
}
impl NativPlatz {
    fn neu(id: u32, f: crate::nativfenster::Fenster, rt: usize, b: i32, h: i32, k: f32) -> Self {
        use crate::nativfenster::{MAUSTASTEN, TASTATUR, pixel};
        NativPlatz {
            id, f, rt, b, h, k, pb: pixel(b, k), ph: pixel(h, k), sichtbar: true, e: Default::default(),
            knopf_vorher: [false; MAUSTASTEN], knopf_halt: [crate::flanken::Halt::default(); MAUSTASTEN],
            taste_vorher: vec![false; TASTATUR], taste_halt: vec![crate::flanken::Halt::default(); TASTATUR],
            zeichen: Vec::new(), schliessen: false, groesse_neu: None, system_groesse: None, besessen: false, a11y: None, alias: None,
        }
    }
}

struct RenderTarget {
    rt: RenderTexture2D,
    cmds: Vec<Cmd>,
    /// Bleibt der Inhalt ueber das Bild hinaus stehen?
    ///
    /// Normalerweise wird ein Target vor jedem Bild transparent geleert -- das
    /// ist die richtige Voreinstellung fuer "Szene zwischenspeichern".
    /// Stehenbleiben ist die Voraussetzung fuer RUECKKOPPLUNG: das Bild von
    /// eben leicht verschoben wieder hineinzeichnen, was Schweife, Nachzieher
    /// und den klassischen Demo-Feedback-Effekt ergibt.
    behalten: bool,
    /// Abspiel-Massstab: 1 fuer alle Ziele des Programms. Ein natives
    /// Fenster (Weg E) auf einem Schirm anderer Pixeldichte bekommt hier sein
    /// Verhaeltnis zum Hauptfenster -- seine Befehle sind in Punkten der gui,
    /// sein Ziel ist in Pixeln seines Schirms (`RT_MASS`).
    mass: f32,
    /// Abspiel-Versatz in Punkten: das Ziel zeigt die Flaeche ab dieser
    /// Stelle (ein Popup-Fenster zeigt einen Ausschnitt seines Eigners).
    versatz: (f32, f32),
    /// Der wievielte begonnene ist es (RENDERTARGET_BEGIN, zaehlt durch)?
    /// Entscheidet nur, wenn sich zwei Ziele gegenseitig zeichnen.
    begonnen: u64,
}
impl RenderTarget {
    fn neu(rt: RenderTexture2D, behalten: bool) -> Self { RenderTarget { rt, cmds: Vec::new(), behalten, mass: 1.0, versatz: (0.0, 0.0), begonnen: 0 } }
    /// Ein Platz ohne Ziel (id 0): raylib zeichnet es nicht und gibt es
    /// nicht frei.
    fn leer() -> Self {
        let roh: raylib::ffi::RenderTexture2D = unsafe { std::mem::zeroed() };
        Self::neu(unsafe { RenderTexture2D::from_raw(roh) }, false)
    }
    /// Die Ziele, die seine anstehenden Befehle zeigen.
    fn braucht(&self) -> Vec<usize> {
        self.cmds.iter().filter_map(|c| match c {
            Cmd::RtDraw(i, ..) | Cmd::RtDrawTeil(i, ..) => Some(*i),
            _ => None,
        }).collect()
    }
}

/// In welcher Reihenfolge Ziele abzuspielen sind, damit jedes nach denen
/// kommt, die es zeigt. `wurzeln` und alles, was sie ueber `braucht`
/// erreichen, steht genau einmal darin. Zeichnen sich Ziele im Kreis, kommt
/// die vorderste Wurzel zuletzt; das erste in der Folge zeigt dann
/// notgedrungen ein voriges Bild.
fn ziel_folge(wurzeln: &[usize], braucht: impl Fn(usize) -> Vec<usize>) -> Vec<usize> {
    let mut gesehen = std::collections::HashSet::new();
    let mut folge = Vec::new();
    for &w in wurzeln {
        if !gesehen.insert(w) { continue; }
        // Ein eigener Stapel statt Rekursion: eine lange Kette von Zielen
        // soll nicht am Stapel des Systems enden.
        let mut stapel = vec![(w, braucht(w), 0usize)];
        while let Some((i, naechste, k)) = stapel.last_mut() {
            match naechste.get(*k).copied() {
                Some(n) => {
                    *k += 1;
                    if gesehen.insert(n) { stapel.push((n, braucht(n), 0)); }
                }
                None => { folge.push(*i); stapel.pop(); }
            }
        }
    }
    folge
}

/// Was beim Abspielen eines Ziels mit hineinspielt -- die Vorraete, aus
/// denen seine Befehle zeichnen.
struct ZielVorrat<'a> {
    textures: &'a [Tex],
    fonts: &'a [Font],
    ausweich: &'a [Ausweich],
    font_glyphs: &'a [std::collections::HashSet<u32>],
    cam: Camera3D,
}

/// Die anstehenden Befehle eines Render-Ziels auf seine Textur zeichnen.
/// 2D-only: eine eigene Szene mit einem Layer, transparent geleert (ausser
/// ein behaltenes), kein 3D und kein Licht. `nochmal`: die Befehle eines
/// nicht behaltenen Ziels bleiben stehen und werden beim FLIP noch einmal
/// gezeichnet -- es wird dann ohnehin geleert, und was bis dahin dazukommt,
/// soll das Fruehere nicht verdraengen.
fn ziel_abspielen(rl: &mut RaylibHandle, thread: &RaylibThread, ziele: &mut [RenderTarget], i: usize, v: &ZielVorrat, nochmal: bool) {
    if ziele[i].cmds.is_empty() { return; }
    // Herausgenommen, damit die uebrigen Ziele lesbar sind; an seinem Platz
    // steht solange eines, das nichts zeichnet.
    let mut ziel = std::mem::replace(&mut ziele[i], RenderTarget::leer());
    let synth = [Layer { z: 0, cmds: std::mem::take(&mut ziel.cmds) }];
    let empty_set = std::collections::HashSet::new();
    let empty_map = std::collections::HashMap::new();
    let empty_emis = std::collections::HashMap::new();
    let m = ziel.mass;
    let (vx, vy) = ziel.versatz;
    let abbild = m != 1.0 || vx != 0.0 || vy != 0.0;
    // Glas darf aus diesem Ziel zuruecklesen (echte Fenster,
    // Renderziele des Programms) -- in seiner Groesse.
    let (rw, rh) = (ziel.rt.texture.width, ziel.rt.texture.height);
    let roh: raylib::ffi::RenderTexture2D = *ziel.rt;
    // Ein behaltenes Target wird NICHT geleert -- der neue Inhalt
    // legt sich ueber den alten. Das ist der ganze Trick hinter
    // Rueckkopplung/Nachzieheffekten.
    let clear = if ziel.behalten { None } else { Some(Color::new(0, 0, 0, 0)) };
    {
        let mut tx = rl.begin_texture_mode(thread, &mut ziel.rt);
        UNSCHAERFE_ZIEL.with(|z| z.set(Some((rw, rh))));
        SCHICHT_ZIEL.with(|z| z.set(Some((rw, rh, Some(roh)))));
        // Maßstab 1, NICHT der Fenster-Maßstab `s`: ein Render-Target
        // hat seine EIGENE Pixelgroesse. Mit `s` wurde der Inhalt im
        // Vollbild (s=2) doppelt so gross in ein Ziel fester Groesse
        // gezeichnet -- alles rechts/unten davon fiel weg, und in einem
        // behaltenen Target blieben die abgeschnittenen Raender stehen
        // ("die Kurven kleben am rechten Rand"). Hochskaliert wird beim
        // Stempeln (Cmd::RtDraw rechnet dort mit `s`), nicht hier.
        // Ein natives Fenster auf einem Schirm anderer Dichte: die
        // Matrix vergroessert die Geometrie (glatt, ohne Rundung je
        // Ecke), Text und Scissor lesen `RT_MASS`.
        // Ein Popup-Fenster zeigt seinen Eigner ab dem Versatz.
        if abbild {
            RT_MASS.with(|c| c.set(m));
            RT_VERSATZ.with(|c| c.set((vx, vy)));
            unsafe { raylib::ffi::rlPushMatrix(); raylib::ffi::rlScalef(m, m, 1.0); raylib::ffi::rlTranslatef(-vx, -vy, 0.0); }
        }
        render_scene(&mut tx, 1, clear, &synth, &[0], v.textures, v.fonts, v.ausweich, v.font_glyphs,
            &[], v.cam, &[], None, (-1, -1, -1, -1), &empty_set, &empty_map, &empty_emis,
            (false, 0, 0, 0), ziele, None, None, None, None);
        schicht_abschliessen();
        if abbild { unsafe { raylib::ffi::rlPopMatrix(); } RT_MASS.with(|c| c.set(1.0)); RT_VERSATZ.with(|c| c.set((0.0, 0.0))); }
        UNSCHAERFE_ZIEL.with(|z| z.set(None));
        SCHICHT_ZIEL.with(|z| z.set(None));
    }
    if nochmal && !ziel.behalten {
        let [l] = synth;
        ziel.cmds = l.cmds;
    }
    ziele[i] = ziel;
}

thread_local! {
    /// Groesse (Pixel) des Ziels, aus dem `Cmd::Unschaerfe` zuruecklesen
    /// darf -- nur waehrend die Hauptflaeche abgespielt wird (direkt oder in
    /// die Szene fuer POSTFX). Renderziele und echte Fenster: None, dort
    /// bleibt es bei der durchscheinenden Flaeche darueber.
    static UNSCHAERFE_ZIEL: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
    /// Wohin `Cmd::SchichtAnfang` umlenken darf: Groesse (Pixel) des Ziels,
    /// das gerade abgespielt wird, und das Renderziel, in das die Schicht
    /// danach zurueckkehrt (None = der Schirm). Gesetzt fuer die Hauptflaeche
    /// (direkt und in die Szene fuer POSTFX), Renderziele und echte Fenster
    /// -- vorher nur direkt, weil EndTextureMode aus einem Renderziel auf
    /// den Schirm fuehrte statt zurueck.
    static SCHICHT_ZIEL: std::cell::Cell<Option<(i32, i32, Option<raylib::ffi::RenderTexture2D>)>> = const { std::cell::Cell::new(None) };
    /// Die laufende Schicht: (Deckkraft, Farbton), None = keine.
    static SCHICHT_LAEUFT: std::cell::Cell<Option<(u8, Color)>> = const { std::cell::Cell::new(None) };
    /// Die Renderziele der Schichten je Groesse (Hauptflaeche, Fenster und
    /// Renderziele sind verschieden gross; eins je Groesse, sonst wuerde in
    /// jedem Bild neu angelegt).
    static SCHICHT_RT: std::cell::RefCell<Vec<(raylib::ffi::RenderTexture2D, i32, i32)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Massstab des Ziels, das gerade abgespielt wird (siehe
    /// `RenderTarget::mass`). Die Geometrie skaliert eine Matrix; Text und
    /// Scissor fragen hier nach -- Text wird in voller Groesse gesetzt statt
    /// vergroessert (sonst unscharf), und der Scissor spricht Pixel.
    static RT_MASS: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    /// Versatz des Ziels, das gerade abgespielt wird (`RenderTarget::versatz`),
    /// in Punkten -- wie der Massstab fuer Text und Scissor.
    static RT_VERSATZ: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
    /// Der Nebel-Shader (einmal geladen, `Graphics::nebel`) samt den Lagen
    /// seiner Uniforms: Zeit, Massstab, Farbe, Staerke. Echte Fenster teilen
    /// den Kontext mit dem Hauptfenster, also auch ihn.
    static NEBEL_SH: std::cell::Cell<Option<(raylib::ffi::Shader, [i32; 4])>> = const { std::cell::Cell::new(None) };
}

/// Der Nebel: weiche Schwaden aus fbm-Rauschen mit Domain-Warping, die mit
/// der Zeit treiben. Ausgabe ist die Farbe mit der Deckkraft des Nebels;
/// gezeichnet wird additiv.
const NEBEL_GLSL: &str = r#"#version 330
in vec2 fragTexCoord;
in vec4 fragColor;
uniform float uZeit;
uniform float uMass;
uniform vec3 uFarbe;
uniform float uStaerke;
out vec4 finalColor;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p); vec2 f = fract(p); vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
    float v = 0.0; float a = 0.5;
    for (int k = 0; k < 5; k++) { v += a * noise(p); p = p * 2.03 + vec2(17.1, 9.2); a *= 0.5; }
    return v;
}
void main() {
    vec2 uv = gl_FragCoord.xy / (430.0 * uMass);
    float t = uZeit;
    vec2 q = vec2(fbm(uv + vec2(0.0, t * 0.020)), fbm(uv + vec2(5.2, 1.3) - vec2(t * 0.016, 0.0)));
    float n = fbm(uv * 0.8 + 1.8 * q + vec2(t * 0.011, -t * 0.007));
    n = smoothstep(0.30, 0.92, n);
    finalColor = vec4(uFarbe, uStaerke * n * fragColor.a);
}
"#;

/// Einen Mischmodus aus `BLEND_MODE` einschalten (1 = add, 2 = mult,
/// 4 = subtract). "subtract" ist NICHT raylibs `BLEND_SUBTRACT_COLORS`: das
/// rechnet Farbe minus Hintergrund (GL_FUNC_SUBTRACT) und zieht auch die
/// Deckkraft ab -- eine dunkle Fuellung loeschte so alles Helle und machte
/// das Ziel durchsichtig. Gemeint ist Hintergrund minus Farbe (wie in jedem
/// Malprogramm), gewichtet mit der Deckkraft der Farbe, und die Deckkraft des
/// Hintergrunds bleibt.
fn blend_an(m: i32) {
    use raylib::ffi;
    const GL_ZERO: i32 = 0;
    const GL_ONE: i32 = 1;
    const GL_SRC_ALPHA: i32 = 0x0302;
    const GL_FUNC_ADD: i32 = 0x8006;
    const GL_FUNC_REVERSE_SUBTRACT: i32 = 0x800B;
    unsafe {
        if m == 4 {
            ffi::rlSetBlendFactorsSeparate(GL_SRC_ALPHA, GL_ONE, GL_ZERO, GL_ONE,
                                           GL_FUNC_REVERSE_SUBTRACT, GL_FUNC_ADD);
            ffi::BeginBlendMode(ffi::BlendMode::BLEND_CUSTOM_SEPARATE as i32);
        } else {
            ffi::BeginBlendMode(m);
        }
    }
}

/// Zeichnet `f` ohne die Matrix des Abspiel-Massstabs und gibt ihm den
/// Faktor mit, um den es Lage und Groesse selbst vergroessern soll.
fn ohne_rt_matrix<R>(f: impl FnOnce(f32) -> R) -> R {
    let m = RT_MASS.with(|c| c.get());
    let (vx, vy) = RT_VERSATZ.with(|c| c.get());
    if m == 1.0 && vx == 0.0 && vy == 0.0 { return f(1.0); }
    // Die Matrix des Abspielens ist S(m) * T(-v); Text setzt seine Lage
    // selbst mal m. Gebraucht wird T(-v*m) = S(m) T(-v) * T(v) S(1/m) T(-v*m).
    unsafe {
        raylib::ffi::rlPushMatrix();
        raylib::ffi::rlTranslatef(vx, vy, 0.0);
        raylib::ffi::rlScalef(1.0 / m, 1.0 / m, 1.0);
        raylib::ffi::rlTranslatef(-vx * m, -vy * m, 0.0);
    }
    let r = f(m);
    unsafe { raylib::ffi::rlPopMatrix(); }
    r
}

struct Atlas {
    tex_idx: usize,
    frames: HashMap<String, (i32, i32, i32, i32)>,
}

/// GPU-Textur + CPU-Image (Image noetig fuer imgfx-Transformationen).
struct Tex {
    tex: Texture2D,
    img: Image,
}

/// Beleuchtung (Blinn-Phong via Standard-rlights-Shader). Bis zu 4 Lichter.
const MAX_LIGHTS: usize = 4;

/// Wie oft `clipboard_set` es hoechstens versucht und wie lange es dazwischen
/// wartet. Windows gibt die Zwischenablage jeweils nur EINEM Prozess; wer sie
/// gerade offen hat, laesst sie ueblicherweise nach Millisekunden los.
///
/// **Beide Zahlen sind gemessen, nicht gegriffen** (2026-09-20, Blocker haelt
/// sie per OpenClipboard fest):
///
/// * EIN Aufruf von `SetClipboardText` braucht gegen eine gehaltene
///   Zwischenablage schon **261 ms** -- GLFW wiederholt selbst
///   (win32_window.c), und seine `Sleep(1)` haengen an Windows'
///   Timer-Granularitaet. Viele Versuche waeren also nicht billig: zehn
///   ergaeben rund 2,6 SEKUNDEN Stillstand.
/// * Eine KURZE Pause bringt dabei nichts: mit 5 ms scheiterte der ganze
///   Aufruf weiter nach 259 ms, die Folgeversuche liefen also ins Leere.
///   Erst 150 ms Pause deckt echte Blockaden ab -- gemessen gelingt das
///   Setzen bei 100/400/700 ms Blockade (nach 239/538/701 ms), und bei
///   1500 ms gibt es nach **711 ms** auf.
///
/// Diese 711 ms sind die Obergrenze, und sie faellt nur dort an, wo es ohne
/// die Schleife STILL schiefgegangen waere.
/// Eine Zwischenablage nur fuer diesen Prozess (`DHRT_CLIPBOARD=privat`).
///
/// `dhrt test` setzt das fuer jedes Programm, das es startet: die Pruefungen
/// der IDE und der Werkzeuge "tippen" ueber CLIPBOARD_SET und Strg+V, weil
/// eine Aufnahme keine Zeichen einspeist -- und die Zwischenablage des
/// Systems gibt es nur einmal. Zwei Faelle zugleich fuegten den Text des
/// anderen ein; darum liefen diese Sammlungen nacheinander (`--- seriell`),
/// 84 % der Zeit eines vollen Laufs. Mit einer eigenen Ablage je Prozess
/// duerfen sie parallel laufen. Wer die echte Ablage prueft, setzt in
/// `--- umgebung` `DHRT_CLIPBOARD=system`.
fn private_ablage() -> Option<&'static std::sync::Mutex<String>> { crate::ablage::private_text() }

const CLIP_VERSUCHE: u32 = 4;
const CLIP_WARTE_MS: u64 = 150;

/// Ein Licht + die gecachten Uniform-Locations im Lighting-Shader.
struct LightData {
    enabled: bool,
    kind: i32,        // 0 = directional, 1 = point
    pos: [f32; 3],
    target: [f32; 3],
    color: [f32; 4],
    loc_enabled: i32,
    loc_type: i32,
    loc_pos: i32,
    loc_target: i32,
    loc_color: i32,
}

/// GLSL fuer die laufende Grafik-Schnittstelle zurechtlegen.
///
/// Unsere Shader sind in Desktop-GLSL 330 geschrieben. Der Browser faehrt
/// WebGL 2, und dessen Sprache (GLSL ES 3.00) ist bis auf ZWEI Dinge dieselbe:
/// die Versionszeile, und dass Genauigkeiten ausdruecklich angegeben werden
/// muessen. Statt jeden Shader doppelt zu pflegen -- zwei Fassungen laufen
/// unweigerlich auseinander -- wird hier nur der Kopf getauscht. Der Rumpf
/// (`in`/`out`/`texture()`/`textureLod()`) ist in beiden Sprachen gueltig.
///
/// Das gilt auch fuer SHADER_LOAD: ein Shader, den jemand fuer den Desktop
/// geschrieben hat, laeuft dadurch unveraendert im Browser mit.
/// Kopf fuer WebGL 2. Die Genauigkeits-Angaben sind in GLSL ES Pflicht -- und
/// `sampler2D` steht dort ohne Angabe auf `lowp`, was fuer eine Tiefenkarte
/// (Schatten) zu grob waere.
///
/// Auf dem Desktop nur vom Test benutzt -- die Logik soll dort trotzdem
/// nachweisbar sein, statt nur im Browser zu existieren.
#[cfg_attr(not(any(target_os = "emscripten", feature = "gles")), allow(dead_code))]
const GLSL_KOPF_WEB: &str = "#version 300 es\n\
                             precision highp float;\n\
                             precision highp int;\n\
                             precision highp sampler2D;\n\
                             precision highp samplerCube;\n";

/// Die Versionszeile durch `kopf` ersetzen (bzw. ihn voranstellen).
///
/// Absichtlich plattform-unabhaengig, damit die Logik auf dem Desktop
/// **getestet** werden kann -- ein `#[cfg(emscripten)]`-Rumpf waere hier nie
/// unter einem Test gelaufen. Gesucht wird ZEILENWEISE: ein "#version" mitten
/// in einem Kommentar ist keine Versionsangabe.
#[cfg_attr(not(any(target_os = "emscripten", feature = "gles")), allow(dead_code))]
fn kopf_ersetzen(src: &str, kopf: &str) -> String {
    let mut ausgabe = String::with_capacity(src.len() + kopf.len());
    let mut ersetzt = false;
    for zeile in src.split_inclusive('\n') {
        if !ersetzt && zeile.trim_start().starts_with("#version") {
            ausgabe.push_str(kopf);
            ersetzt = true;
        } else {
            ausgabe.push_str(zeile);
        }
    }
    // Ohne Versionszeile gilt GLSL 1.10 bzw. ES 1.00 -- der Kopf muss trotzdem
    // nach vorne, sonst uebersetzt gar nichts davon.
    if !ersetzt { return format!("{kopf}{src}"); }
    ausgabe
}

// Auch der GLES-Bau fuer den Raspberry Pi (Feature `gles`): OpenGL ES 3.x
// spricht dieselbe Sprache wie WebGL 2.
#[cfg(any(target_os = "emscripten", feature = "gles"))]
pub fn fuer_ziel_uebersetzen(src: &str) -> std::borrow::Cow<'_, str> {
    std::borrow::Cow::Owned(kopf_ersetzen(src, GLSL_KOPF_WEB))
}

#[cfg(not(any(target_os = "emscripten", feature = "gles")))]
pub fn fuer_ziel_uebersetzen(src: &str) -> std::borrow::Cow<'_, str> {
    std::borrow::Cow::Borrowed(src)
}

#[cfg(test)]
mod glsl_kopf_tests {
    use super::{kopf_ersetzen, GLSL_KOPF_WEB};

    #[test]
    fn versionszeile_wird_getauscht_und_rumpf_bleibt() {
        let quelle = "#version 330\nin vec2 fragTexCoord;\nvoid main() {}\n";
        let neu = kopf_ersetzen(quelle, GLSL_KOPF_WEB);
        assert!(neu.starts_with("#version 300 es\n"));
        assert!(!neu.contains("#version 330"), "alte Version blieb stehen: {neu}");
        assert!(neu.contains("in vec2 fragTexCoord;"), "Rumpf ging verloren");
        assert!(neu.contains("void main() {}"));
        // Genau EINE Versionszeile -- eine zweite waere ein Uebersetzungsfehler.
        assert_eq!(neu.matches("#version").count(), 1);
    }

    #[test]
    fn ohne_versionszeile_kommt_der_kopf_nach_vorne() {
        let neu = kopf_ersetzen("void main() {}\n", GLSL_KOPF_WEB);
        assert!(neu.starts_with("#version 300 es\n"));
        assert!(neu.ends_with("void main() {}\n"));
    }

    #[test]
    fn version_im_kommentar_ist_keine_versionszeile() {
        // Sonst landete der Kopf mitten im Shader -- und die echte Angabe
        // bliebe stehen.
        let quelle = "#version 330\n// nutzt #version 330 Merkmale\nvoid main() {}\n";
        let neu = kopf_ersetzen(quelle, GLSL_KOPF_WEB);
        assert!(neu.starts_with("#version 300 es\n"));
        assert!(neu.contains("// nutzt #version 330 Merkmale"),
                "der Kommentar wurde angetastet: {neu}");
    }
}

/// Fragment-Shader fuer SDF-Schriften (LOADFONT_SDF): der Atlas traegt im
/// Alphakanal den Abstand zur Kante (0.5 = auf der Kante). `fwidth` sagt,
/// wie viel davon ein Bildpunkt ausmacht -- so ist die Kante bei JEDER
/// Groesse genau einen Punkt weich, statt mit der Vergroesserung mitzuwachsen.
const SDF_FS: &str = r#"#version 330
in vec2 fragTexCoord;
in vec4 fragColor;
uniform sampler2D texture0;
out vec4 finalColor;
void main() {
    float d = texture(texture0, fragTexCoord).a - 0.5;
    float w = max(length(vec2(dFdx(d), dFdy(d))), 0.0001);
    float a = smoothstep(-w, w, d);
    finalColor = vec4(fragColor.rgb, fragColor.a * a);
}
"#;

/// Welche Font-Nummern ein Abstandsfeld tragen, und der Shader dazu. Ein
/// Merker im Faden statt eines weiteren Parameters durch alle Zeichenwege
/// (render_scene, zeichne_text, die Stil-Nachbildung, gedrehter Text) --
/// gezeichnet wird ohnehin nur im Hauptfaden.
mod sdf {
    use std::cell::RefCell;
    thread_local! {
        static STAND: RefCell<(Option<raylib::ffi::Shader>, Vec<bool>)> = const { RefCell::new((None, Vec::new())) };
    }
    /// Font `nr` als SDF-Schrift anmelden.
    pub fn anmelden(shader: raylib::ffi::Shader, nr: usize) {
        STAND.with(|s| {
            let mut s = s.borrow_mut();
            s.0 = Some(shader);
            if s.1.len() <= nr { s.1.resize(nr + 1, false); }
            s.1[nr] = true;
        });
    }
    pub fn ist(h: i64) -> bool {
        h >= 0 && STAND.with(|s| s.borrow().1.get(h as usize).copied().unwrap_or(false))
    }
    /// `f` ausfuehren, bei einer SDF-Schrift mit ihrem Shader. raylib leert
    /// beim Wechsel des Shaders den Stapel selbst (rlSetShader), davor
    /// Gezeichnetes bleibt also beim alten.
    pub fn mit<R>(h: i64, f: impl FnOnce() -> R) -> R {
        let sh = if ist(h) { STAND.with(|s| s.borrow().0) } else { None };
        match sh {
            Some(sh) => unsafe {
                raylib::ffi::BeginShaderMode(sh);
                let r = f();
                raylib::ffi::EndShaderMode();
                r
            },
            None => f(),
        }
    }
}

/// Eingebetteter Lighting-Vertex-Shader (raylib rlights, GLSL 330).
const LIGHT_VS: &str = r#"#version 330
in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
in vec4 vertexColor;
in vec4 vertexTangent;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
out vec3 fragPosition;
out vec2 fragTexCoord;
out vec4 fragColor;
out vec3 fragNormal;
out vec3 fragTangent;
void main()
{
    fragPosition = vec3(matModel*vec4(vertexPosition, 1.0));
    fragTexCoord = vertexTexCoord;
    fragColor = vertexColor;
    fragNormal = normalize(vec3(matNormal*vec4(vertexNormal, 1.0)));
    fragTangent = normalize(vec3(matModel*vec4(vertexTangent.xyz, 0.0)));
    gl_Position = mvp*vec4(vertexPosition, 1.0);
}
"#;

/// Eingebetteter Lighting-Fragment-Shader (raylib rlights, GLSL 330).
const LIGHT_FS: &str = r#"#version 330
in vec3 fragPosition;
in vec2 fragTexCoord;
in vec4 fragColor;
in vec3 fragNormal;
in vec3 fragTangent;
uniform sampler2D texture0;
uniform sampler2D texture2;   // MATERIAL_MAP_NORMAL (nur wenn useNormalMap == 1)
uniform int useNormalMap;
uniform vec4 colDiffuse;
out vec4 finalColor;
#define MAX_LIGHTS 4
#define LIGHT_DIRECTIONAL 0
#define LIGHT_POINT 1
const float PI = 3.14159265359;
struct Light {
    int enabled;
    int type;
    vec3 position;
    vec3 target;
    vec4 color;
};
uniform Light lights[MAX_LIGHTS];
uniform vec4 ambient;
uniform vec3 viewPos;
uniform float metalness;   // 0 = Dielektrikum, 1 = Metall
uniform float roughness;   // 0 = spiegelnd, 1 = matt
uniform vec4 emissive;     // rgb = Eigenleucht-Farbe, a = Staerke (0 = aus)
uniform vec4 fogColor;
uniform float fogDensity;
// Analytisches Environment-Lighting (IBL-Approximation). envIntensity 0 = aus.
uniform vec3 envSky;
uniform vec3 envGround;
uniform float envIntensity;
// Echtes HDR-Cubemap-IBL (LIGHT_ENV_HDR). useIBLMaps 1 => die drei Maps statt
// des analytischen envSample-Pfades. Default 0 -> LIGHT_ENV-Naeherung.
uniform int useIBLMaps;
uniform samplerCube irradianceMap;   // diffuse Hemisphaeren-Irradiance
uniform samplerCube prefilterMap;    // spekulare GGX-Prefilter (Roughness-Mips)
uniform sampler2D brdfLUT;           // Environment-BRDF (NoV x roughness)
// Shadow-Mapping (lights[0] = schattenwerfendes directional light).
uniform mat4 lightVP;
uniform sampler2D shadowMap;
uniform int shadowMapResolution;
uniform int shadowsEnabled;

// --- Cook-Torrance BRDF ---
float DistributionGGX(vec3 N, vec3 H, float r) {
    float a = r*r; float a2 = a*a;
    float NdotH = max(dot(N, H), 0.0); float d = NdotH*NdotH*(a2 - 1.0) + 1.0;
    return a2/(PI*d*d + 1e-7);
}
float GeometrySchlickGGX(float NdotV, float r) {
    float k = (r + 1.0); k = (k*k)/8.0;
    return NdotV/(NdotV*(1.0 - k) + k);
}
float GeometrySmith(vec3 N, vec3 V, vec3 L, float r) {
    return GeometrySchlickGGX(max(dot(N, V), 0.0), r)*GeometrySchlickGGX(max(dot(N, L), 0.0), r);
}
vec3 fresnelSchlick(float cosT, vec3 F0) {
    return F0 + (1.0 - F0)*pow(clamp(1.0 - cosT, 0.0, 1.0), 5.0);
}
vec3 fresnelSchlickRough(float cosT, vec3 F0, float r) {
    vec3 fr = max(vec3(1.0 - r), F0);
    return F0 + (fr - F0)*pow(clamp(1.0 - cosT, 0.0, 1.0), 5.0);
}
// Prozedurale Umgebung: vertikaler Gradient Boden<->Himmel.
vec3 envSample(vec3 dir) { return mix(envGround, envSky, dir.y*0.5 + 0.5); }
// Analytische Environment-BRDF (Karis-Mobile-Approximation, ersetzt die LUT).
vec2 envBRDFApprox(float NoV, float r) {
    vec4 c0 = vec4(-1.0, -0.0275, -0.572, 0.022);
    vec4 c1 = vec4(1.0, 0.0425, 1.04, -0.04);
    vec4 rr = r*c0 + c1;
    float a004 = min(rr.x*rr.x, exp2(-9.28*NoV))*rr.x + rr.y;
    return vec2(-1.04, 1.04)*a004 + rr.zw;
}
float shadowFactor(vec3 N, vec3 l0) {
    if (shadowsEnabled != 1) return 0.0;
    vec4 p = lightVP*vec4(fragPosition, 1.0);
    vec3 proj = p.xyz/p.w; proj = proj*0.5 + 0.5;
    if (proj.z > 1.0 || proj.x < 0.0 || proj.x > 1.0 || proj.y < 0.0 || proj.y > 1.0) return 0.0;
    float bias = max(0.0015*(1.0 - dot(N, l0)), 0.00015);
    vec2 texel = vec2(1.0/float(shadowMapResolution));
    int cnt = 0;
    for (int x = -1; x <= 1; x++)
        for (int y = -1; y <= 1; y++) {
            float d = texture(shadowMap, proj.xy + vec2(x, y)*texel).r;
            if (proj.z - bias > d) cnt++;
        }
    return float(cnt)/9.0;
}
void main()
{
    vec3 albedo = colDiffuse.rgb*texture(texture0, fragTexCoord).rgb;
    float metal = clamp(metalness, 0.0, 1.0);
    float rough = clamp(roughness, 0.04, 1.0);
    // Normale aus Geometrie + (optionaler) Normal-Map ueber TBN.
    vec3 geomN = normalize(fragNormal);
    vec3 T = normalize(fragTangent - dot(fragTangent, geomN)*geomN);
    vec3 B = cross(geomN, T);
    vec3 nmap = texture(texture2, fragTexCoord).rgb*2.0 - 1.0;
    vec3 N = (useNormalMap == 1) ? normalize(mat3(T, B, geomN)*nmap) : geomN;
    vec3 V = normalize(viewPos - fragPosition);
    vec3 F0 = mix(vec3(0.04), albedo, metal);
    vec3 l0dir = -normalize(lights[0].target - lights[0].position);
    float shadow = shadowFactor(N, l0dir);
    vec3 Lo = vec3(0.0);
    for (int i = 0; i < MAX_LIGHTS; i++)
    {
        if (lights[i].enabled != 1) continue;
        vec3 L; float atten = 1.0;
        if (lights[i].type == LIGHT_DIRECTIONAL) {
            L = -normalize(lights[i].target - lights[i].position);
        } else {
            vec3 d = lights[i].position - fragPosition;
            // Derselbe Abfall wie im Instancing-Shader: mit 1/d^2 kam in 4
            // Einheiten ein Sechzehntel an, ein Punktlicht war ausserhalb
            // einer Armlaenge kaum zu sehen (Buch "Kleine Wunder", Kap. 24).
            L = normalize(d); float dist = length(d);
            atten = 1.0/(1.0 + 0.09*dist + 0.032*dist*dist);
        }
        vec3 H = normalize(V + L);
        vec3 radiance = lights[i].color.rgb*atten;
        float NDF = DistributionGGX(N, H, rough);
        float G = GeometrySmith(N, V, L, rough);
        vec3 F = fresnelSchlick(max(dot(H, V), 0.0), F0);
        vec3 spec = (NDF*G*F)/(4.0*max(dot(N, V), 0.0)*max(dot(N, L), 0.0) + 1e-4);
        vec3 kD = (vec3(1.0) - F)*(1.0 - metal);
        float NdotL = max(dot(N, L), 0.0);
        vec3 contrib = (kD*albedo/PI + spec)*radiance*NdotL;
        if (i == 0) contrib *= (1.0 - shadow*0.9);   // nur Schattenlicht dimmen
        Lo += contrib;
    }
    vec3 ambientTerm = ambient.rgb*albedo;
    // Image-Based-Lighting (analytische Umgebung): diffuse Hemisphaeren-Irradiance
    // + spiegelnde Sky-Reflexion (roughness-abhaengig verschwommen) + Env-BRDF.
    if (envIntensity > 0.0) {
        float NoV = max(dot(N, V), 0.0);
        vec3 F = fresnelSchlickRough(NoV, F0, rough);
        vec3 kD = (vec3(1.0) - F)*(1.0 - metal);
        vec3 R = reflect(-V, N);
        vec3 diffuseIBL;
        vec3 specularIBL;
        if (useIBLMaps == 1) {
            // Echtes HDR-Cubemap-IBL: vorberechnete Maps abtasten.
            vec3 irradiance = texture(irradianceMap, N).rgb;
            diffuseIBL = irradiance*albedo;
            const float MAX_REFLECTION_LOD = 4.0;   // prefilterMap hat 5 Mips (0..4)
            vec3 prefiltered = textureLod(prefilterMap, R, rough*MAX_REFLECTION_LOD).rgb;
            vec2 brdf = texture(brdfLUT, vec2(NoV, rough)).rg;
            specularIBL = prefiltered*(F*brdf.x + brdf.y);
        } else {
            // Analytische Naeherung (LIGHT_ENV): vertikaler Gradient + Karis-BRDF.
            vec3 irradiance = envSample(N);
            diffuseIBL = irradiance*albedo;
            vec3 avg = (envSky + envGround)*0.5;
            vec3 prefiltered = mix(envSample(R), avg, rough);
            vec2 brdf = envBRDFApprox(NoV, rough);
            specularIBL = prefiltered*(F0*brdf.x + brdf.y);
        }
        ambientTerm += (kD*diffuseIBL + specularIBL)*envIntensity;
    }
    vec3 color = ambientTerm + Lo;
    color = color/(color + vec3(1.0));        // Reinhard-Tonemapping
    color = pow(color, vec3(1.0/2.2));         // Gamma
    // Deckkraft aus der Farbe (RGBA) und der Textur -- bis 2026.27 stand hier
    // 1.0, und ein beleuchtetes Modell blieb trotz RGBA(..., 100) deckend.
    float alpha = colDiffuse.a*texture(texture0, fragTexCoord).a;
    finalColor = vec4(color, alpha);
    // Exponentieller Tiefen-Fog (fogDensity 0 => kein Effekt). Nur die Farbe:
    // sonst wuerde ein Modell mit der Entfernung durchsichtig.
    float fd = length(viewPos - fragPosition)*fogDensity;
    float fog = clamp(1.0/exp(fd*fd), 0.0, 1.0);
    finalColor.rgb = mix(fogColor.rgb, finalColor.rgb, fog);
    // Eigenleuchten (durchschlaegt den Fog -> Neon/Glow, mit Bloom-POSTFX).
    finalColor.rgb += emissive.rgb * emissive.a;
}
"#;

// === GPU-Instancing (MODEL_INSTANCED) ===
// Eigener Shader-Pfad: derselbe Mesh wird via raylib `DrawMeshInstanced` mit N
// Per-Instance-Welt-Matrizen in EINEM Draw-Call gerendert. Der Lighting-Shader
// (LIGHT_VS/FS) taugt dafuer NICHT -- er liest die Welt-Transform aus dem
// `matModel`-Uniform; Instancing liefert sie stattdessen als Vertex-Attribut
// `instanceTransform` (4 vec4-Spalten, location = SHADER_LOC_MATRIX_MODEL).
// raylib laedt `mvp` = view*projection ins MVP-Uniform und identitaet in
// matModel/matNormal -> die Modell-Transform MUSS aus instanceTransform kommen,
// inkl. der Normalen (matNormal ist bei Instancing unbrauchbar).
//
// Die Farbe JE INSTANZ reist in der Matrix mit: deren unterste Zeile ist bei
// Lage, Drehung und Groesse immer (0, 0, 0, 1) und traegt hier stattdessen
// Rot, Gruen, Blau, Deckkraft (0..1, `instanz_farben`). Der Shader liest sie
// und setzt die Zeile vor dem Rechnen zurueck. raylibs DrawMeshInstanced
// uebertraegt nur Matrizen -- ohne den Kniff hiesse jede Farbe ein eigener
// Zeichenaufruf (vorher: nach Farben gruppiert, 2600 Farben = 2600 Aufrufe).
const INST_VS: &str = r#"#version 330
in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
in vec4 vertexColor;
in mat4 instanceTransform;       // per-Instanz (location = SHADER_LOC_MATRIX_MODEL)
uniform mat4 mvp;                 // = view*projection (raylib setzt es bei Instancing)
out vec3 fragPosition;
out vec2 fragTexCoord;
out vec4 fragColor;
out vec3 fragNormal;
void main()
{
    // unterste Zeile = Farbe der Instanz; fuers Rechnen zurueck auf (0,0,0,1)
    vec4 instFarbe = vec4(instanceTransform[0][3], instanceTransform[1][3],
                          instanceTransform[2][3], instanceTransform[3][3]);
    mat4 m = instanceTransform;
    m[0][3] = 0.0; m[1][3] = 0.0; m[2][3] = 0.0; m[3][3] = 1.0;
    fragPosition = vec3(m*vec4(vertexPosition, 1.0));
    fragTexCoord = vertexTexCoord;
    fragColor = vertexColor*instFarbe;
    // Normale aus der Instanz-Matrix ableiten (matNormal ist hier Identitaet);
    // korrekt fuer Rotation + (uniforme) Skalierung.
    fragNormal = normalize(mat3(m)*vertexNormal);
    gl_Position = mvp*m*vec4(vertexPosition, 1.0);
}
"#;

// Eigenstaendiger Instancing-Fragment-Shader: Ambient + bis MAX_LIGHTS
// Blinn-Phong-Lichter (directional/point), Fallback auf flaches Albedo wenn kein
// Licht aktiv (lightCount==0). Bewusst schlanker als LIGHT_FS -- ohne PBR/IBL/
// Schatten/Normal-Maps (Grenze des Instancing-Pfades, siehe docs/module-m3d.md).
const INST_FS: &str = r#"#version 330
in vec3 fragPosition;
in vec2 fragTexCoord;
in vec4 fragColor;
in vec3 fragNormal;
uniform sampler2D texture0;
uniform vec4 colDiffuse;
out vec4 finalColor;
#define MAX_LIGHTS 4
struct Light { int enabled; int type; vec3 position; vec3 target; vec4 color; };
uniform Light lights[MAX_LIGHTS];
uniform vec4 ambient;
uniform vec3 viewPos;
uniform int lightCount;
// Derselbe Tiefen-Fog wie im Licht-Shader -- ohne ihn standen tausend
// Baeume aus MODEL_INSTANCED scharf vor Bergen im Dunst (Buch "Kleine
// Wunder", Kapitel 25).
uniform vec4 fogColor;
uniform float fogDensity;
vec3 nebel(vec3 c)
{
    float fd = length(viewPos - fragPosition)*fogDensity;
    return mix(fogColor.rgb, c, clamp(1.0/exp(fd*fd), 0.0, 1.0));
}
void main()
{
    vec3 albedo = colDiffuse.rgb*texture(texture0, fragTexCoord).rgb*fragColor.rgb;
    float alpha = colDiffuse.a*texture(texture0, fragTexCoord).a*fragColor.a;
    if (lightCount == 0) { finalColor = vec4(nebel(albedo), alpha); return; }
    vec3 N = normalize(fragNormal);
    vec3 V = normalize(viewPos - fragPosition);
    vec3 lit = ambient.rgb*albedo;
    for (int i = 0; i < MAX_LIGHTS; i++)
    {
        if (lights[i].enabled != 1) continue;
        vec3 L; float atten = 1.0;
        if (lights[i].type == 0) {
            L = -normalize(lights[i].target - lights[i].position);
        } else {
            vec3 dd = lights[i].position - fragPosition;
            L = normalize(dd); float dist = length(dd);
            atten = 1.0/(1.0 + 0.09*dist + 0.032*dist*dist);
        }
        float NdotL = max(dot(N, L), 0.0);
        vec3 H = normalize(V + L);
        float spec = pow(max(dot(N, H), 0.0), 32.0)*0.3;
        lit += (albedo*NdotL + vec3(spec))*lights[i].color.rgb*atten;
    }
    finalColor = vec4(nebel(lit), alpha);
}
"#;

// === HDR-Cubemap-IBL (LIGHT_ENV_HDR) ===
// Vorberechnungs-Shader, Port von raylibs `shaders_basic_pbr`-Beispiel /
// learnopengl IBL. Gerendert in FBOs ueber `rlLoadDrawCube`/`rlLoadDrawQuad`
// (immediate glDrawArrays mit dem via rlEnableShader gebundenen Shader; die
// matProjection/matView-Uniforms werden pro Face per rlSetUniformMatrix gesetzt).

/// Gemeinsamer Cubemap-Vertex-Shader (equirect / irradiance / prefilter).
/// vertexPosition liegt auf Attrib-Location 0 (rlLoadDrawCube-Layout).
const CUBEMAP_VS: &str = r#"#version 330
in vec3 vertexPosition;
uniform mat4 matProjection;
uniform mat4 matView;
out vec3 fragPosition;
void main()
{
    fragPosition = vertexPosition;
    gl_Position = matProjection*matView*vec4(vertexPosition, 1.0);
}
"#;

/// equirectangular Panorama -> Cubemap (sphaerische Projektion).
const EQUIRECT_FS: &str = r#"#version 330
in vec3 fragPosition;
uniform sampler2D equirectangularMap;   // Texture-Unit 0
out vec4 finalColor;
vec2 SampleSphericalMap(vec3 v)
{
    vec2 uv = vec2(atan(v.z, v.x), asin(v.y));
    uv *= vec2(0.1591, 0.3183);   // 1/(2*PI), 1/PI
    uv += 0.5;
    return uv;
}
void main()
{
    vec2 uv = SampleSphericalMap(normalize(fragPosition));
    finalColor = vec4(texture(equirectangularMap, uv).rgb, 1.0);
}
"#;

/// Diffuse Irradiance-Convolution ueber die Environment-Cubemap (Hemisphaere).
const IRRADIANCE_FS: &str = r#"#version 330
in vec3 fragPosition;
uniform samplerCube environmentMap;   // Texture-Unit 0
out vec4 finalColor;
const float PI = 3.14159265359;
void main()
{
    vec3 N = normalize(fragPosition);
    vec3 irradiance = vec3(0.0);
    vec3 up = vec3(0.0, 1.0, 0.0);
    vec3 right = normalize(cross(up, N));
    up = normalize(cross(N, right));
    float sampleDelta = 0.025;
    float nrSamples = 0.0;
    for (float phi = 0.0; phi < 2.0*PI; phi += sampleDelta)
    {
        for (float theta = 0.0; theta < 0.5*PI; theta += sampleDelta)
        {
            vec3 tangent = vec3(sin(theta)*cos(phi), sin(theta)*sin(phi), cos(theta));
            vec3 sampleVec = tangent.x*right + tangent.y*up + tangent.z*N;
            irradiance += texture(environmentMap, sampleVec).rgb*cos(theta)*sin(theta);
            nrSamples++;
        }
    }
    irradiance = PI*irradiance*(1.0/nrSamples);
    finalColor = vec4(irradiance, 1.0);
}
"#;

/// Prefilter: GGX-Importance-Sampling der Environment-Cubemap pro Roughness-Mip.
const PREFILTER_FS: &str = r#"#version 330
in vec3 fragPosition;
uniform samplerCube environmentMap;   // Texture-Unit 0
uniform float roughness;
out vec4 finalColor;
const float PI = 3.14159265359;
float DistributionGGX(vec3 N, vec3 H, float r)
{
    float a = r*r; float a2 = a*a;
    float NdotH = max(dot(N, H), 0.0);
    float d = NdotH*NdotH*(a2 - 1.0) + 1.0;
    return a2/(PI*d*d);
}
float RadicalInverse_VdC(uint bits)
{
    bits = (bits << 16u) | (bits >> 16u);
    bits = ((bits & 0x55555555u) << 1u) | ((bits & 0xAAAAAAAAu) >> 1u);
    bits = ((bits & 0x33333333u) << 2u) | ((bits & 0xCCCCCCCCu) >> 2u);
    bits = ((bits & 0x0F0F0F0Fu) << 4u) | ((bits & 0xF0F0F0F0u) >> 4u);
    bits = ((bits & 0x00FF00FFu) << 8u) | ((bits & 0xFF00FF00u) >> 8u);
    return float(bits)*2.3283064365386963e-10;
}
vec2 Hammersley(uint i, uint n) { return vec2(float(i)/float(n), RadicalInverse_VdC(i)); }
vec3 ImportanceSampleGGX(vec2 Xi, vec3 N, float r)
{
    float a = r*r;
    float phi = 2.0*PI*Xi.x;
    float cosTheta = sqrt((1.0 - Xi.y)/(1.0 + (a*a - 1.0)*Xi.y));
    float sinTheta = sqrt(1.0 - cosTheta*cosTheta);
    vec3 H = vec3(cos(phi)*sinTheta, sin(phi)*sinTheta, cosTheta);
    vec3 up = abs(N.z) < 0.999 ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
    vec3 tangent = normalize(cross(up, N));
    vec3 bitangent = cross(N, tangent);
    return normalize(tangent*H.x + bitangent*H.y + N*H.z);
}
void main()
{
    vec3 N = normalize(fragPosition);
    vec3 R = N; vec3 V = R;
    const uint SAMPLE_COUNT = 1024u;
    vec3 prefiltered = vec3(0.0);
    float totalWeight = 0.0;
    for (uint i = 0u; i < SAMPLE_COUNT; i++)
    {
        vec2 Xi = Hammersley(i, SAMPLE_COUNT);
        vec3 H = ImportanceSampleGGX(Xi, N, roughness);
        vec3 L = normalize(2.0*dot(V, H)*H - V);
        float NdotL = max(dot(N, L), 0.0);
        if (NdotL > 0.0)
        {
            float D = DistributionGGX(N, H, roughness);
            float NdotH = max(dot(N, H), 0.0);
            float HdotV = max(dot(H, V), 0.0);
            float pdf = D*NdotH/(4.0*HdotV) + 0.0001;
            float resolution = 512.0;   // Quell-Cubemap-Face-Aufloesung
            float saTexel = 4.0*PI/(6.0*resolution*resolution);
            float saSample = 1.0/(float(SAMPLE_COUNT)*pdf + 0.0001);
            float mipLevel = roughness == 0.0 ? 0.0 : 0.5*log2(saSample/saTexel);
            prefiltered += textureLod(environmentMap, L, mipLevel).rgb*NdotL;
            totalWeight += NdotL;
        }
    }
    prefiltered = prefiltered/totalWeight;
    finalColor = vec4(prefiltered, 1.0);
}
"#;

/// BRDF-LUT-Vertex-Shader (Fullscreen-Quad via rlLoadDrawQuad: pos@0, uv@2).
const BRDF_VS: &str = r#"#version 330
in vec3 vertexPosition;
in vec2 vertexTexCoord;
out vec2 fragTexCoord;
void main()
{
    fragTexCoord = vertexTexCoord;
    gl_Position = vec4(vertexPosition, 1.0);
}
"#;

/// BRDF-Integration (Environment-BRDF-LUT: x=NdotV, y=roughness).
const BRDF_FS: &str = r#"#version 330
in vec2 fragTexCoord;
out vec4 finalColor;
const float PI = 3.14159265359;
float RadicalInverse_VdC(uint bits)
{
    bits = (bits << 16u) | (bits >> 16u);
    bits = ((bits & 0x55555555u) << 1u) | ((bits & 0xAAAAAAAAu) >> 1u);
    bits = ((bits & 0x33333333u) << 2u) | ((bits & 0xCCCCCCCCu) >> 2u);
    bits = ((bits & 0x0F0F0F0Fu) << 4u) | ((bits & 0xF0F0F0F0u) >> 4u);
    bits = ((bits & 0x00FF00FFu) << 8u) | ((bits & 0xFF00FF00u) >> 8u);
    return float(bits)*2.3283064365386963e-10;
}
vec2 Hammersley(uint i, uint n) { return vec2(float(i)/float(n), RadicalInverse_VdC(i)); }
vec3 ImportanceSampleGGX(vec2 Xi, vec3 N, float r)
{
    float a = r*r;
    float phi = 2.0*PI*Xi.x;
    float cosTheta = sqrt((1.0 - Xi.y)/(1.0 + (a*a - 1.0)*Xi.y));
    float sinTheta = sqrt(1.0 - cosTheta*cosTheta);
    vec3 H = vec3(cos(phi)*sinTheta, sin(phi)*sinTheta, cosTheta);
    vec3 up = abs(N.z) < 0.999 ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
    vec3 tangent = normalize(cross(up, N));
    vec3 bitangent = cross(N, tangent);
    return normalize(tangent*H.x + bitangent*H.y + N*H.z);
}
float GeometrySchlickGGX(float NdotV, float r)
{
    float k = (r*r)/2.0;   // IBL-Variante
    return NdotV/(NdotV*(1.0 - k) + k);
}
float GeometrySmith(vec3 N, vec3 V, vec3 L, float r)
{
    return GeometrySchlickGGX(max(dot(N, L), 0.0), r)*GeometrySchlickGGX(max(dot(N, V), 0.0), r);
}
vec2 IntegrateBRDF(float NdotV, float roughness)
{
    vec3 V = vec3(sqrt(1.0 - NdotV*NdotV), 0.0, NdotV);
    float A = 0.0; float B = 0.0;
    vec3 N = vec3(0.0, 0.0, 1.0);
    const uint SAMPLE_COUNT = 1024u;
    for (uint i = 0u; i < SAMPLE_COUNT; i++)
    {
        vec2 Xi = Hammersley(i, SAMPLE_COUNT);
        vec3 H = ImportanceSampleGGX(Xi, N, roughness);
        vec3 L = normalize(2.0*dot(V, H)*H - V);
        float NdotL = max(L.z, 0.0);
        float NdotH = max(H.z, 0.0);
        float VdotH = max(dot(V, H), 0.0);
        if (NdotL > 0.0)
        {
            float G = GeometrySmith(N, V, L, roughness);
            float G_Vis = (G*VdotH)/(NdotH*NdotV);
            float Fc = pow(1.0 - VdotH, 5.0);
            A += (1.0 - Fc)*G_Vis;
            B += Fc*G_Vis;
        }
    }
    return vec2(A, B)/float(SAMPLE_COUNT);
}
void main()
{
    finalColor = vec4(IntegrateBRDF(fragTexCoord.x, fragTexCoord.y), 0.0, 1.0);
}
"#;

/// Skybox-Vertex-Shader: Translation aus der View-Matrix entfernen (mat3),
/// damit die Cubemap immer um die Kamera zentriert (unendlich weit) erscheint.
const SKYBOX_VS: &str = r#"#version 330
in vec3 vertexPosition;
uniform mat4 matProjection;
uniform mat4 matView;
out vec3 fragPosition;
void main()
{
    fragPosition = vertexPosition;
    mat4 rotView = mat4(mat3(matView));   // Translation raus -> folgt der Kamera
    gl_Position = matProjection*rotView*vec4(vertexPosition, 1.0);
}
"#;

/// Skybox-Fragment-Shader: Cubemap in Blickrichtung sampeln (+ Gamma, da die
/// env-Cubemap linear-geclampte HDR-Werte haelt).
const SKYBOX_FS: &str = r#"#version 330
in vec3 fragPosition;
uniform samplerCube environmentMap;   // Texture-Unit 0
uniform int ldr;                      // 1 = Cubemap aus einem Bild (schon sRGB)
out vec4 finalColor;
void main()
{
    vec3 color = texture(environmentMap, fragPosition).rgb;
    if (ldr == 0) color = pow(color, vec3(1.0/2.2));   // HDR linear -> sRGB
    finalColor = vec4(color, 1.0);
}
"#;

/// Schnappschuss des ZEICHENZUSTANDS fuer `GFX_PUSH`/`GFX_POP`.
///
/// Warum es das gibt: Licht, Nebel, Himmel, Schatten, Kamera, Schrift und der
/// Post-Effekt sind GLOBAL. Wer sie in einer Szene umstellt, muss sie beim
/// Verlassen von Hand zurueckstellen -- und vergisst man eine Zeile, sieht man
/// den Fehler erst zwei Szenen spaeter (der HDR-Himmel hinter dem naechsten
/// Bild, der Nebel in der falschen Szene). Mit PUSH/POP wird daraus eine
/// Eigenschaft der Sprache statt einer Disziplinfrage.
///
/// **Enthalten** ist ausschliesslich EINSTELLUNG, keine RESSOURCE:
/// 2D-Kamera samt Ruetteln, aktive Layer, Hintergrundfarbe, Licht (Ambient,
/// Nebel, alle Lichtquellen), Umgebung (analytisch + IBL-Schalter + Himmel),
/// Schatten (an/aus, Bereich, Ziel), 3D-Kamera samt View-/Projektions-
/// Ueberschreibung, Schrift (Groesse, Font, Abstaende) und der Post-Effekt.
///
/// **Nicht enthalten** (und das ist Absicht):
/// * geladene Ressourcen -- Modelle, Texturen, Shader, Schriften,
///   Render-Targets, IBL-Maps. Die bleiben geladen; POP schaltet nur ihre
///   Benutzung zurueck.
/// * die Schatten-AUFLOESUNG (`SHADOW_ENABLE(res)`) -- sie haengt an einem
///   allozierten Tiefenpuffer, den ein POP nicht neu bauen soll.
/// * der Blend-Modus -- der ist ohnehin nur ein Bild lang gueltig (er steht im
///   Zeichenpuffer, nicht im Zustand) und braucht kein Zuruecksetzen.
/// * Fenster/Vollbild, Automation, Kontaktbogen -- das ist Programm-Rahmen,
///   nicht Szenen-Zustand.
#[derive(Clone)]
struct GfxState {
    cam: (f64, f64, f64, f64),
    shake: (f64, f64, Option<f64>, f64, f64),
    active_layer: usize,
    clear_color: Color,
    light_ambient: [f32; 4],
    light_fog: [f32; 4],
    light_fog_density: f32,
    /// Nur die WERTE der Lichter -- die Uniform-Locations bleiben, wo sie sind.
    lights: Vec<(bool, i32, [f32; 3], [f32; 3], [f32; 4])>,
    env: ([f32; 3], [f32; 3], f32),
    use_ibl_maps: bool,
    skybox_enabled: bool,
    shadow: (bool, f32, f32, [f32; 3]),
    cam3d: Camera3D,
    cam3d_view: Option<[f32; 16]>,
    cam3d_proj: Option<[f32; 16]>,
    text: (i32, i64, f32, u8),
    post_shader_idx: Option<usize>,
    post_massstab: f32,
}

/// Web: den PUFFER der HTML-Leinwand auf die Fenstergroesse bringen.
///
/// Nachgemessen im Browser: nach `SCREEN(480,320)` meldet die Laufzeit brav
/// 480x320 -- der Puffer der `<canvas>` blieb aber 1x1, und per CSS auf volle
/// Breite gestreckt wurde daraus eine einzige Farbflaeche. raylibs Web-Pfad
/// setzt die Groesse offenbar spaeter selbst noch einmal, deshalb wird sie in
/// den ersten Bildern erneut gesetzt (siehe `web_canvas_ticks`) statt nur
/// einmal beim Anlegen.
#[cfg(target_os = "emscripten")]
fn web_leinwand_groesse(w: i32, h: i32) {
    extern "C" {
        fn emscripten_set_canvas_element_size(
            target: *const std::os::raw::c_char,
            width: std::os::raw::c_int,
            height: std::os::raw::c_int,
        ) -> std::os::raw::c_int;
    }
    if let Ok(ziel) = std::ffi::CString::new("#canvas") {
        unsafe { emscripten_set_canvas_element_size(ziel.as_ptr(), w, h); }
    }
}

/// Ein wartendes Fenster nicht mehr wecken, sobald es abgeraeumt ist
/// (glfwPostEmptyEvent nach glfwTerminate meldete einen GLFW-Fehler).
impl Drop for Graphics {
    // Ein Tray-Symbol bliebe sonst als Geist stehen, bis jemand mit der Maus
    // darueberfaehrt.
    fn drop(&mut self) { crate::leerlauf::aus(); crate::tray::weg(); }
}

pub struct Graphics {
    /// Barrierefreiheit (a11y.rs): der Adapter am Fenster, ob in DIESEM Bild
    /// schon ein Baum geschickt wurde (sonst schickt FLIP einen ohne Widgets),
    /// und der Fenstertitel als Name des Wurzelknotens.
    a11y: Option<crate::a11y::A11y>,
    a11y_versorgt: bool,
    /// Gibt es ein Fenster, das der Nutzer auch SIEHT? Ein Bildbefehl
    /// (LOADIMAGE, IMAGE_NEW, imgfx) legt bei Bedarf ein VERSTECKTES an -- nur
    /// fuer den GL-Kontext. Wer ohne SCREEN auf den Schirm zeichnet, malt in
    /// genau dieses versteckte Fenster: kein Fehler, kein Bild, kein Wort.
    /// `vm::try_graphics` fragt das Flag, bevor ein Schirmbefehl laeuft.
    pub sichtbar: bool,
    /// Hat FLIP je gezeichnet? Ein Programm mit SCREEN und Zeichenbefehlen,
    /// aber ohne FLIP, zeigt ebenfalls ein leeres Fenster (dhrt sammelt die
    /// Befehle und spielt sie erst beim FLIP ab) -- am Programmende ein Satz.
    pub flips: u64,
    titel: String,
    /// Das Bild aus WINDOW_ICON -- TRAY_SHOW ohne Bild nimmt es.
    fenster_symbol: Option<i64>,
    /// Hat das Programm `WINDOW_ESC_QUIT` selbst aufgerufen? Dann bleibt die
    /// ESC-Taste, wie es sie gesetzt hat -- auch wenn es die gui benutzt
    /// (`esc_der_gui`).
    esc_ausdruecklich: bool,
    /// Mauszeiger (M4 Schritt 22): Form des Programms (MOUSE_CURSOR, bleibt
    /// stehen), Wunsch der gui fuer dieses Bild, und was raylib gerade hat.
    zeiger_prog: Option<&'static str>,
    zeiger_gui: Option<&'static str>,
    zeiger_gesetzt: Option<&'static str>,
    /// Zeiger aus Bildern (eingebaute und MOUSE_CURSOR_NEW), einmal bei GLFW
    /// angelegt und dann wiederverwendet -- `GLFWcursor*`.
    zeiger_glfw: std::collections::HashMap<&'static str, usize>,
    /// Die Bilder der eigenen Zeiger: RGBA, Breite, Hoehe, Brennpunkt.
    zeiger_eigene: std::collections::HashMap<&'static str, (Vec<u8>, i32, i32, (i32, i32))>,
    /// SPEAK bei laufendem Bildschirmleser ohne gui: die Ansage fuer den
    /// Baum, den FLIP ohne GUI_UPDATE schickt (wie `Gui::ansage`).
    ansage: String,
    ansage_dringend: bool,
    ansage_nr: u64,
    width: i32,
    height: i32,
    scale: i32,
    /// MOUSE_OFFSET / MOUSE_SCALE, wie an raylib gegeben -- gemerkt, weil
    /// raylib sie nur in GetMousePosition einrechnet, nicht in
    /// SetMousePosition (siehe `mouse_set_pos`).
    maus_versatz: (f32, f32),
    maus_massstab: (f32, f32),
    // SET_FULLSCREEN(TRUE): merkt sich, ob wir gerade im (pixel-skalierten,
    // borderless) Vollbild-Modus sind + die windowed (width,height,scale) zum
    // Zurueckschalten. Siehe set_fullscreen() fuer die Technik.
    fullscreen: bool,
    pre_fullscreen: Option<(i32, i32, i32)>,
    // Z-Layer: Index 0 ist der Default-/Main-Layer (z=0). LAYER(name) schaltet
    // `active` um. FLIP komponiert alle Layer aufsteigend nach z und leert sie.
    layers: Vec<Layer>,
    layer_names: HashMap<String, usize>,
    active: usize,
    // Render-Targets (RENDERTARGET_*): leben ueber Frames; active_rt lenkt `emit`
    // um, solange ein Target via RENDERTARGET_BEGIN aktiv ist.
    render_targets: Vec<RenderTarget>,
    /// Die Zeichenflaeche fuer vergroesserte gui-Fenster (GUI_WINDOW_ZOOM):
    /// (Index in render_targets, Breite, Hoehe) -- so gross wie der Schirm,
    /// das Fenster wird an seiner echten Lage hineingezeichnet und der
    /// Ausschnitt vergroessert gestempelt. Dazu das Ziel, das vorher galt.
    zoom_rt: Option<(usize, i32, i32)>,
    zoom_vorher: Option<Option<usize>>,
    active_rt: Option<usize>,
    /// Die Ziele, die das Programm mit RENDERTARGET_NEW angelegt hat (nur die
    /// darf es freigeben -- native Fenster und GUI_WINDOW_ZOOM haben eigene),
    /// und die freigegebenen davon (gesperrt sofort, abgeraeumt nach dem FLIP).
    rt_eigene: std::collections::HashSet<usize>,
    rt_frei: std::collections::HashSet<usize>,
    rt_abraeumen: Vec<usize>,
    /// Zaehlt die RENDERTARGET_BEGIN durch (`RenderTarget::begonnen`).
    rt_begonnen: u64,
    /// Seit dem BEGIN hat sich das Ziel selbst gezeichnet (RENDERTARGET_END
    /// meldet es).
    rt_selbst: bool,
    /// Hat das PROGRAMM ein Render-Ziel begonnen (RENDERTARGET_BEGIN) und noch
    /// nicht beendet? Getrennt von `active_rt`, das auch native Fenster und
    /// die Lupe setzen -- FLIP fragt nur nach dem, was das Programm vergass.
    pub rt_vom_programm: bool,
    clear_color: Color,
    // Transparenter Fenster-Framebuffer (SCREEN_TRANSPARENT): der Desktop scheint
    // dort durch, wo mit Alpha < 255 gecleart/gezeichnet wird. Steuert, ob CLS das
    // Alpha-Byte woertlich nimmt (statt es auf 255 zu zwingen).
    transparent: bool,
    // Kamera (Modul `camera`): World->Screen-Transform fuer alle Draws.
    cam_x: f64,
    cam_y: f64,
    cam_zoom: f64,
    // Rotation in Grad, um den Bildschirm-Mittelpunkt (logische width/height/2),
    // NACH Translation+Zoom angewandt -- bei 0.0 bit-identisch zum alten
    // (translate+scale-only) Verhalten. Positiv = Kamera dreht sich im
    // Uhrzeigersinn -> die Welt erscheint gegen den Uhrzeigersinn gedreht
    // (Standard-View-Matrix-Konvention). Wirkt ausschliesslich auf POSITIONEN
    // (w2s, damit auf jeden Draw automatisch) -- KEINE automatische Kontur-
    // Rotation von Formen/Bildern/Sprites (die behalten ihre eigene Achse;
    // wer ein Objekt auch optisch mitdrehen will, addiert CAMERA_ROTATION()
    // selbst zum eigenen Rotationswinkel, z.B. bei DRAWIMAGEROT). Siehe
    // docs/module-camera.md.
    cam_rotation: f64,
    // CAMERA_SHAKE: zufaelliger Kamera-Offset, klingt linear ueber die Dauer
    // ab. Pro Frame EIN Offset (in flip() fuer den naechsten Frame gewuerfelt).
    shake_amp: f64,
    shake_dur_ms: f64,
    /// Beginn in ms der Spieluhr (spieluhr.rs).
    shake_start: Option<f64>,
    shake_x: f64,
    shake_y: f64,
    // 3D (Modul `g3d`): Befehlsliste + Perspektiv-Kamera. cmds3d wird pro
    // FLIP geleert; cam3d wird von CAMERA3D gesetzt (sonst Default-Blick).
    cmds3d: Vec<Cmd3D>,
    cam3d: Camera3D,
    // Modul m3d: optionale View-/Projektions-Matrix-Overrides (CAMERA3D_VIEW/
    // _PROJECTION). Wenn gesetzt, ueberschreiben sie nach begin_mode3D die von
    // raylib aus cam3d gebauten Matrizen (Ortho, Custom-Frustum, Shadow-Tricks).
    // CAMERA3D(...) loescht beide -> zurueck zur Standard-Perspektive.
    cam3d_view: Option<[f32; 16]>,
    cam3d_proj: Option<[f32; 16]>,
    // 3D-Modelle (LOADMODEL / MESH_*): bleiben ueber Frames erhalten.
    models: Vec<Model>,
    /// MODEL_FREE: der Platz bleibt (ein altes Handle soll sich melden statt
    /// auf ein fremdes Modell zu zeigen), das Modell selbst geht nach dem
    /// FLIP (`model_abraeumen`) -- was schon zum Zeichnen ansteht, braucht es.
    model_frei: Vec<bool>,
    model_abraeumen: Vec<usize>,
    // Skelett-Animationen (MODEL_LOAD_ANIMS): je Set die Animationen einer
    // Datei. sola-raylib kopiert sie aus raylibs Feld heraus und gibt das Feld
    // frei; jede `ModelAnimation` raeumt beim Drop nur ihre eigenen
    // Schluesselbilder ab (nicht mehr UnloadModelAnimations auf eine Kopie --
    // daran hing im 5.x-Wrapper von raylib-rs ein Use-after-free).
    model_anims: Vec<Vec<ModelAnimation>>,
    /// Freigegebene Animationssaetze (MODEL_ANIMS_FREE).
    anims_frei: Vec<bool>,
    // Beleuchtung (Blinn-Phong via rlights-Shader). light_shader wird beim
    // ersten LIGHT_ENABLE geladen; lights[] sind bis zu MAX_LIGHTS Lichter.
    light_shader: Option<Shader>,
    // Modell-Indizes mit Normal-Map (useNormalMap=1 nur fuer diese).
    normal_mapped: std::collections::HashSet<usize>,
    loc_use_normal: i32,
    // Per-Modell PBR-Parameter (metalness, roughness); Default (0, 0.6).
    pbr_params: std::collections::HashMap<usize, (f32, f32)>,
    loc_metalness: i32,
    loc_roughness: i32,
    // Per-Modell Eigenleuchten (r, g, b, staerke); Default (0,0,0,0) = aus.
    emissive: std::collections::HashMap<usize, (f32, f32, f32, f32)>,
    loc_emissive: i32,
    lights: Vec<LightData>,
    /// Freigegebene Lichter (LIGHT_FREE) -- ihr Platz bleibt, aus.
    light_frei: Vec<bool>,
    /// Handle -> Platz im Shader (`lights`). Die Nummer wird nie neu
    /// vergeben, der Platz eines freigegebenen Lichts schon (Bericht 3, D3).
    licht_platz: Vec<Option<usize>>,
    light_ambient: [f32; 4],
    light_fog: [f32; 4],
    light_fog_density: f32,
    // Analytisches Environment-Lighting (IBL): Sky/Ground-Farbe + Intensitaet.
    env_sky: [f32; 3],
    env_ground: [f32; 3],
    env_intensity: f32,
    loc_env_sky: i32,
    loc_env_ground: i32,
    loc_env_intensity: i32,
    // Echtes HDR-Cubemap-IBL (LIGHT_ENV_HDR): vorberechnete GL-Texturen +
    // Locs. use_ibl_maps gatet den Cubemap-Pfad im Shader (sonst analytisch).
    ibl_irradiance: u32,
    ibl_prefilter: u32,
    ibl_brdf: u32,
    // env-Cubemap (LDR) -- fuer die Skybox aufbewahrt (sonst nach IBL-Gen frei).
    ibl_env: u32,
    skybox_enabled: bool,
    /// SKYBOX_IMAGE: eine Cubemap aus einem gewoehnlichen Bild; hat Vorrang
    /// vor der HDR-Umgebung. Dazu der Ort des ldr-Schalters im Shader.
    skybox_bild: Option<Texture2D>,
    skybox_loc_ldr: i32,
    /// IMAGE_MIPMAPS: Bilder, deren Textur Mipmaps hat -- nach jedem Hochladen
    /// neu erzeugt, sonst zeigten die kleineren Stufen den alten Inhalt.
    tex_mipmaps: std::collections::HashSet<usize>,
    /// IMAGE_SET_SMOOTH (und IMAGE_MIPMAPS): Bilder, die beim Vergroessern
    /// weich gefiltert werden statt in scharfen Punkten. Gilt auch fuer eine
    /// neue Textur desselben Bildes (filter_anwenden).
    tex_glatt: std::collections::HashSet<usize>,
    skybox_shader: Option<Shader>,
    skybox_loc_proj: i32,
    skybox_loc_view: i32,
    use_ibl_maps: bool,
    loc_use_ibl: i32,
    loc_irradiance: i32,
    loc_prefilter: i32,
    loc_brdf: i32,
    loc_view: i32,
    loc_ambient: i32,
    loc_fog_color: i32,
    loc_fog_density: i32,
    // Shadow-Mapping: eigenes Depth-FBO (sampleable) + Light-Space-Uniforms.
    shadow_enabled: bool,
    shadow_fbo: u32,
    shadow_depth: u32,
    shadow_res: i32,
    shadow_area: f32,
    shadow_dist: f32,
    shadow_target: [f32; 3],
    loc_light_vp: i32,
    loc_shadow_map: i32,
    loc_shadow_res: i32,
    loc_shadows_on: i32,
    // GPU-Instancing (MODEL_INSTANCED): eigener Shader (INST_VS/FS), lazy geladen.
    // inst_light_locs sind die pro-Licht-Uniform-Locations IN DIESEM Programm
    // (parallel zu `lights`); werden bei Bedarf in update_inst_light_uniforms
    // (re)aufgeloest, wenn sich die Lichter-Anzahl aendert.
    inst_shader: Option<Shader>,
    inst_loc_view: i32,
    inst_loc_ambient: i32,
    inst_loc_count: i32,
    inst_loc_fog_color: i32,
    inst_loc_fog_density: i32,
    inst_light_locs: Vec<[i32; 5]>,
    text_size: i32,
    // TTF-Fonts (LOADFONT): via raylib load_font_ex geladen. active_font = -1
    // -> raylib-Default-Font; text_spacing = Buchstabenabstand fuer DrawTextEx.
    fonts: Vec<Font>,
    /// FONT_FREE (wie `model_frei`).
    font_frei: Vec<bool>,
    font_abraeumen: Vec<usize>,
    // Render-Groesse je geladenem Font (parallel zu `fonts`). Von LOADFONT
    // gesetzt -> SETFONT uebernimmt sie als text_size (ergonomisch: die in
    // LOADFONT gewaehlte Groesse "wirkt" direkt). 0 = Sentinel (DHRT_FONT-
    // Default): NICHT auto-anwenden, damit der hoch gebackene Default bei der
    // programmweiten text_size bleibt.
    font_sizes: Vec<i32>,
    /// Je Font: Datei, gebackene Zeichen und Groesse, mit denen er geladen
    /// wurde -- noetig, um seinen fetten oder kursiven Schnitt in derselben
    /// Groesse mit denselben Zeichen nachzuladen. Leerer Pfad = kein Schnitt
    /// moeglich (Bitmap-Schrift aus einem Bild).
    font_herkunft: Vec<(String, String, i32)>,
    /// Shader fuer SDF-Schriften, beim ersten LOADFONT_SDF angelegt. Hier
    /// gehalten, damit er lebt; gezeichnet wird ueber den Merker in `sdf`.
    sdf_shader: Option<Shader>,
    /// (Font, Schnitt-Bits) -> (Handle des Schnitts, nachzubildende Bits).
    /// Einmal gesucht, auch erfolglos -- sonst stuende jedes Bild am
    /// Dateisystem an.
    schnitte: HashMap<(i64, u8), (i64, u8)>,
    /// TEXT_STYLE: Stil fuer TEXT (Bits aus `schnitt`).
    text_stil: u8,
    active_font: i64,
    /// Ausweich-Font fuer Text mit Umlauten, solange kein eigener Font gesetzt
    /// ist: die eingebaute raylib-Schrift kennt nur ASCII und zeichnet sonst
    /// `K?ln`. `None` = kein System-Font gefunden (dann bleibt es beim `?`).
    ///
    /// Bewusst NEBEN `fonts` und nicht darin: sonst waere er Handle 0 und
    /// jedes `LOADFONT` bekaeme eine um eins verschobene Nummer.
    /// Reiner ASCII-Text geht weiterhin durch die eingebaute Schrift -- so
    /// sieht jedes bestehende Programm aus wie zuvor.
    /// Ausweich-Schriften, Glyphen auf Zuruf: [0] die Grundschrift mit dem
    /// ganzen `zeichensatz()`, danach je eine je Datei, gebacken nur mit den
    /// Zeichen, die bisher gebraucht wurden (`ausweich_nachladen`).
    ausweich: Vec<Ausweich>,
    /// Je LOADFONT-Handle die Codepunkte, die der Font wirklich hat --
    /// parallel zu `fonts`.
    font_glyphs: Vec<std::collections::HashSet<u32>>,
    /// Codepunkte, fuer die beim Messen oder Aufzeichnen keine Glyphe da war;
    /// FLIP backt daraus nach. RefCell, weil das Messen `&self` ist.
    glyphen_fehlend: std::cell::RefCell<std::collections::HashSet<u32>>,
    /// Text ist schon in Anzeige-Reihenfolge (schreibrichtung.rs) -- die gui
    /// setzt das, wenn sie eine Zeile selbst geordnet hat und Stuecke davon
    /// zeichnet oder misst. Sonst drehte sich ein Stueck ein zweites Mal.
    richtung_roh: std::cell::Cell<bool>,
    /// Codepunkte, die keine Datei liefern konnte -- nicht jedes Bild neu.
    glyphen_unmoeglich: std::collections::HashSet<u32>,
    /// Zaehlt jedes Nachladen von Glyphen (ausweich_nachladen).
    schrift_stand: u64,
    /// Welche Ausweich-Datei ein Zeichen schon nicht hatte: dann fragt das
    /// naechste Bild die naechste der Liste. Vorher galt das Zeichen nach der
    /// ersten vorhandenen Datei als unmoeglich -- 🗘 kam als "?", weil Segoe
    /// UI Emoji es nicht hat, Segoe UI Symbol dahinter aber schon
    /// (Kuehlschrank-App, Produktdialog).
    glyphen_versucht: std::collections::HashSet<(u32, String)>,
    /// Je LOADFONT-Handle Zeichen, die der Font NICHT gebacken hat, die aber
    /// in seiner eigenen Datei stehen koennten. FLIP backt den Font damit
    /// neu (`eigene_nachbacken`) -- vorher kam z.B. das Dreieck von
    /// `LOADFONT("sans")` als "?", obwohl DejaVu es hat: gefragt wurden nur
    /// die Ausweich-Schriften des Systems.
    eigen_fehlt: std::cell::RefCell<std::collections::HashMap<i64, std::collections::BTreeSet<u32>>>,
    /// (Handle, Zeichen), die die eigene Datei auch nicht hat -- nicht noch
    /// einmal backen; sie gehen an die Ausweich-Schriften.
    eigen_nie: std::collections::HashSet<(i64, u32)>,
    /// Die Bytes je Font fuer FONT_GLYPH_BOX/FONT_BASELINE (beim ersten
    /// Fragen gelesen).
    font_bytes: std::cell::RefCell<HashMap<i64, std::rc::Rc<Vec<u8>>>>,
    /// Schriften der PDF-Vorschau je (Schrift, Pixelgroesse), mit den Zeichen,
    /// die geladen sind.
    #[cfg(feature = "pdf")]
    vorschau_schriften: HashMap<(String, i32), (Font, String)>,
    /// Groesse, in der die Ausweich-Schriften gebacken werden.
    ausweich_groesse: i32,
    /// Zuletzt gemeldete Lage des IME-Umwandlungsfensters (Client-Pixel).
    ime_zuletzt: Option<(i32, i32, i32)>,
    text_spacing: f32,
    textures: Vec<Tex>,
    image_cache: HashMap<String, i64>,
    /// Bilder, die das PROGRAMM in der Hand hat (LOADIMAGE, LOAD_ASSETS) --
    /// ein Atlas, der dasselbe Bild ueber den Cache bekam, gibt es beim
    /// ATLAS_FREE dann nicht mit frei (Bericht 3, D2).
    bild_vom_programm: std::collections::HashSet<i64>,
    /// Bilder, die einem anderen Handle gehoeren (VIDEO_IMAGE, WEBCAM_IMAGE):
    /// Handle -> der Befehl, der sie freigibt. IMAGE_FREE darauf ist ein
    /// Fehler; nach dessen Freigeben nennt die Meldung ihn (Bericht 3, D5).
    bild_besitzer: HashMap<i64, &'static str>,
    /// Wer ein Bild freigegeben hat, wenn nicht IMAGE_FREE (fuer die Meldung).
    bild_frei_durch: HashMap<i64, &'static str>,
    /// Groesse und Aenderungszeit der Datei, als LOADIMAGE sie las -- je
    /// Handle. Hat sich die Datei seitdem geaendert, gilt der Cache nicht.
    bild_stand: HashMap<i64, (u64, Option<std::time::SystemTime>)>,
    /// Platz je Textur: wurde sie mit IMAGE_FREE freigegeben? Der Platz
    /// bleibt stehen und wird NICHT neu vergeben -- sonst zeigte ein
    /// stehengebliebenes Handle spaeter still auf ein fremdes Bild.
    tex_frei: Vec<bool>,
    /// Bilder, in die seit dem letzten FLIP mit den Leinwand-Befehlen
    /// (IMAGE_FILL_* & Co.) gezeichnet wurde. Ihre Textur wird erst am Anfang
    /// des naechsten FLIP hochgeladen -- tausend Formen in ein Bild kosteten
    /// sonst tausendmal die ganze Textur. Gelesen wird ohnehin `img`.
    tex_veraltet: Vec<usize>,
    /// Mit IMAGE_FREE freigegebene Plaetze, deren Textur noch in einem
    /// aufgezeichneten Befehl dieses Bildes stecken kann. Gezeichnet wird
    /// erst beim FLIP; wer `DRAWIMAGE(b, ...) : IMAGE_FREE(b)` schreibt,
    /// bekaeme sonst still nichts (Buch "Kleine Wunder", Kapitel 17:
    /// Rueckgaengig legte ein Foto zurueck und gab es gleich frei). Das
    /// Handle ist sofort gesperrt, die Textur geht erst nach dem FLIP.
    tex_abraeumen: Vec<usize>,
    atlases: Vec<Atlas>,
    /// ATLAS_FREE: gesperrte Plaetze.
    atlas_frei: Vec<bool>,
    pub frame_count: u64,
    max_frames: Option<u64>,
    /// WINDOW_WAIT_EVENTS: hoechstens so lange wartet FLIP (0 = nie).
    warten_max: f64,
    /// Browser: Mindestabstand zweier Bilder in ms aus SETFPS (0 = jedes Bild
    /// des Bildschirms).
    #[cfg(target_os = "emscripten")]
    web_bildabstand: f64,
    /// Was die gui fuer dieses Bild meldete (Sekunden bis zum naechsten).
    bild_bedarf: f64,
    /// Stand des Eingabezaehlers (leerlauf.rs) und wann er sich zuletzt aenderte.
    leerlauf_stand: u64,
    leerlauf_eingabe: std::time::Instant,
    /// Die Frist des letzten FLIP (Sekunden, 0 = ohne Warten).
    leerlauf_frist_zuletzt: f64,
    screenshot: Option<String>,
    // --- Kontaktbogen (DHRT_CONTACT) ---------------------------------------
    // Ein einzelner Screenshot zeigt einen AUGENBLICK. Vieles geht aber erst
    // ueber die Zeit schief: etwas kippt zu frueh um, ein Rand bleibt stehen,
    // eine Bewegung ruckelt. Der Kontaktbogen nimmt in festen Abstaenden Bilder
    // auf und setzt sie als beschriftetes Raster in EINE PNG -- damit wird ein
    // Ablauf pruefbar, nicht nur ein Standbild.
    contact_path: Option<String>,
    contact_every: u64,
    contact_cols: usize,
    contact_max: usize,
    contact_shots: Vec<(u64, Image)>,
    contact_written: bool,
    shot_taken: bool,
    // --- Eingabe aufzeichnen/abspielen (AUTOMATION_*) --------------------
    // Die Liste liegt in einer Box, weil `SetAutomationEventList` sich einen
    // ROHEN ZEIGER auf sie merkt: laege sie direkt im Graphics-Struct, wuerde
    // jedes Verschieben von Graphics den Zeiger ins Leere zeigen lassen.
    auto_list: Option<Box<AutomationEventList>>,
    auto_recording: bool,
    /// Zieldatei der laufenden Aufnahme (beim Stoppen geschrieben).
    auto_path: Option<String>,
    /// Kopien der abzuspielenden Ereignisse (die Liste selbst besitzt raylib).
    auto_events: Vec<AutomationEvent>,
    auto_playing: bool,
    auto_play_idx: usize,
    /// Frame-Zaehler der Wiedergabe (0 = erster Frame nach AUTOMATION_PLAY).
    auto_play_frame: u32,
    /// Frame-Nummer des ersten Ereignisses -- die Aufnahme beginnt nicht
    /// zwingend bei 0 (raylibs Zaehler laeuft seit Programmstart durch).
    auto_play_base: u32,
    /// raylib-Tastencodes, die die laufende Wiedergabe zuletzt selbst
    /// eingespeist hat. Noetig, weil raylib eingespeiste Tasten auch in seine
    /// "zuletzt gedrueckt"-Warteschlange legt -- ohne diese Liste meldet
    /// `KEY_ANY_HIT` die Demo-Tasten als Nutzereingabe, und ein Attract-Modus
    /// ("bei Tastendruck abbrechen") wuerde sich selbst sofort beenden.
    auto_injected_keys: Vec<i32>,
    /// Maustasten, deren Klick ganz zwischen zwei Bildern lag (flanken.rs):
    /// sie gelten ein Bild lang als gedrueckt, sonst saehe sie niemand.
    maus_halt: [crate::flanken::Halt; crate::flanken::TASTEN],
    /// Dasselbe fuer die Tastatur, je GLFW-Tastencode.
    tasten_halt: Vec<crate::flanken::Halt>,
    /// Weg E: native Fenster der gui (nativfenster.rs), je mit ihrem
    /// Render-Ziel und dem Eingang des letzten Bildes.
    nativ: Vec<NativPlatz>,
    nativ_naechste: u32,
    /// Plaetze in `render_targets`, die ein geschlossenes natives Fenster
    /// freigab (Indizes bleiben fest, darum wiederverwenden statt loeschen).
    nativ_frei: Vec<usize>,
    nativ_vorher: Option<Option<usize>>,
    /// raylibs Fenster als GLFW-Fenster -- einmal nach dem Anlegen gemerkt,
    /// statt sich auf "der aktuelle Kontext" zu verlassen.
    haupt_glfw: usize,
    /// Liest gerade die gui (GUI_UPDATE/GUI_DRAW), und fuer welche
    /// Oberflaeche (0 = Hauptfenster)? Nur dann liefern die Eingabe-
    /// abfragen den Stand eines nativen Fensters -- MOUSEX & Co. des
    /// Programms bleiben beim Hauptfenster.
    sicht: Option<u32>,
    /// In welchem nativen Fenster eine Maustaste gedrueckt ist (der Zeiger
    /// gehoert dann dorthin, auch wenn er den Rand verlaesst).
    nativ_gefangen: Option<u32>,
    /// Die Flaeche, fuer die `ime_zuletzt` gilt.
    ime_flaeche: i32,
    /// Auf welcher Taste jeder Buchstabe NACH DER BELEGUNG liegt (Index 0 =
    /// a): der dhrt-Code der Taste nach Lage (97..122). raylib/GLFW benennen
    /// Tasten nach ihrer Lage auf einer US-Tastatur -- auf einer deutschen
    /// liegt das Z dort, wo die US-Tastatur das Y hat. Ohne das bekam, wer
    /// in der IDE Strg+Z drueckte, Wiederholen statt Rueckgaengig. Einmal je
    /// Bild aufgefrischt (die Belegung laesst sich zur Laufzeit wechseln).
    belegung: [i64; 26],
    /// Das zuletzt abgespielte Positions-Ereignis der Wiedergabe. raylib
    /// zeichnet eine Mausposition NUR auf, wenn sie sich geaendert hat
    /// (`rcore.c`: "only saved if changed") -- zwischen zwei solchen
    /// Ereignissen sagt die Aufnahme also "die Maus steht still". Stellt die
    /// Wiedergabe das nicht in JEDEM Bild her, fuellt der echte Rechner die
    /// Luecke: schon ein Fenster, das unter dem Zeiger auftaucht oder
    /// verschwindet, schickt unter Windows ein WM_MOUSEMOVE, und GLFW
    /// schreibt damit raylibs Mausposition um. Ein aufgezeichneter Klick
    /// steht aber in drei Bildern (Position, Taste runter, Taste hoch), und
    /// ein Knopf zaehlt ihn erst beim LOSLASSEN auf demselben Knopf -- die
    /// Bildzaehlung stimmt dann noch, der Klick landet nur woanders.
    auto_maus: Option<usize>,
    /// Weg E, Stufe 4: Ereignisse an native Fenster in einer Aufnahme
    /// (Zeilen `n Bild Flaeche Art a b`), sortiert, und wie weit gespielt.
    auto_nativ: Vec<(u32, u32, i32, f64, f64)>,
    auto_nativ_idx: usize,
    /// Beim Aufnehmen: die Zeilen fuer native Fenster, das Bild der
    /// Aufnahme, und der Versatz zu raylibs Bildzaehler (an der ersten
    /// Zeile `e` abgelesen), damit beide Arten zusammen abspielen.
    auto_rec_nativ: Vec<(u32, String)>,
    auto_rec_bild: u32,
    auto_rec_versatz: Option<i64>,
    /// Gemerkte Anzeigenamen je Tastencode (siehe `key_name`).
    key_names: HashMap<i64, String>,
    // Post-Processing (Shader): die Szene wird in `scene_rt` gerendert und beim
    // FLIP per Fragment-Shader (Index in `shaders`) auf den Screen praesentiert.
    shaders: Vec<Shader>,
    /// SHADER_FREE (wie `model_frei`): gesperrt sofort, abgeraeumt nach dem FLIP.
    shader_frei: Vec<bool>,
    shader_abraeumen: Vec<usize>,
    /// Der Nebel-Shader: Platz in `shaders` + 1; 0 = noch nicht geladen, -1 = geht nicht.
    nebel_sh: i64,
    /// Zusaetzliche Sampler je Shader: (Uniform-Position, Textur).
    /// Sie werden ERST beim Zeichnen gesetzt -- `SetShaderValueTexture` ruft
    /// intern `glUniform1i` und wirkt damit auf das GERADE AKTIVE Programm.
    /// Ausserhalb von `BeginShaderMode` landet die Zuweisung also am falschen
    /// Shader und der Sampler bleibt schwarz.
    shader_textures: HashMap<usize, Vec<(i32, raylib::ffi::Texture2D)>>,
    /// Die Uniforms, die der Quelltext eines Shaders aus `SHADER_LOAD`
    /// deklariert (`glsl::uniforme`), und die Namen, zu denen schon gewarnt
    /// wurde -- `SHADER_SET` mit einem Namen, den es nicht gibt, sagt es
    /// einmal, statt still nichts zu tun.
    shader_uniforme: HashMap<usize, Vec<String>>,
    shader_gewarnt: HashSet<(usize, String)>,
    /// Die Warnung des letzten `SHADER_SET*`, bis die VM sie mit Datei und
    /// Zeile ausgibt (`Vm::shader_warnung_zeigen`) -- hier kennt man keine.
    pub(crate) shader_warnung: Option<String>,
    post_shader_idx: Option<usize>,
    /// Rechenaufloesung des Post-Shaders (POSTFX(h, massstab)): 1 = volle
    /// Fenstergroesse. Darunter rechnet der Shader in `post_klein` und das
    /// Ergebnis wird weich auf das Fenster vergroessert -- ein Raymarching-
    /// Shader kostet je Bildpunkt, bei 0,7 also rund die Haelfte.
    post_massstab: f32,
    post_klein: Option<(RenderTexture2D, u32, u32)>,
    /// Stapel fuer GFX_PUSH/GFX_POP.
    gfx_stack: Vec<GfxState>,
    /// Wie viele Clip-Rechtecke gerade offen sind. Wird pro Bild
    /// zurueckgesetzt -- der Abspieler raeumt unbalancierte Clips ohnehin
    /// am Bildende weg, der Zaehler muss ihm darin folgen.
    clip_tiefe: u32,
    scene_rt: Option<RenderTexture2D>,
    /// Abgelegte Dateien DIESES Bildes: ins Fenster gezogen oder vom Finder
    /// uebergeben (finder.rs). Eingesammelt EINMAL je Bild in `flip` -- vorher
    /// holte jeder FILES_DROPPED/FILE_DROPPED-Aufruf die Liste bei raylib ab,
    /// und raylib-rs gibt sie dabei frei: nach FILES_DROPPED() fand
    /// FILE_DROPPED(0) nichts mehr.
    abgelegt: Vec<String>,
    /// Das Fenster steht mit Absicht ZULETZT: Rust raeumt Felder in der
    /// Reihenfolge ihrer Deklaration ab, und `RaylibHandle` schliesst beim
    /// Abraeumen das Fenster samt GL-Kontext. Stand es vorn, gaben Schriften,
    /// Texturen, Shader und Render-Ziele ihren Grafikspeicher erst DANACH
    /// frei -- ohne Kontext. Windows verzeiht das, Mesa unter Linux nicht:
    /// jedes Programm mit Fenster stuerzte dort beim Beenden ab (gemessen
    /// 2026-09-19, gdb: drop(Graphics) -> UnloadFont -> rlUnloadTexture).
    rl: RaylibHandle,
    thread: RaylibThread,
}

/// Welche Zeichen in einen geladenen Font gebacken werden: ASCII, der ganze
/// Latin-1-Bereich (deutsche Umlaute, Akzente franzoesischer und spanischer
/// Vereinsnamen) und gaengige Typografie/Pfeile. raylib backt ohne diese
/// Liste nur die 95 ASCII-Glyphen und zeichnet fuer alles andere ein `?`.
/// Der Grund-Zeichenvorrat jeder Schrift (eingebaute Ausweich-Schrift und
/// LOADFONT ohne Zeichenwahl): ASCII, Latin-1, Latin Extended-A/B (die
/// Sprachen Mitteleuropas: ő ł č ş), Griechisch, Kyrillisch, die allgemeine
/// Interpunktion (Gedankenstriche, Anfuehrungszeichen, Auslassungspunkte)
/// und das Euro-Zeichen. Bis 2026-09-06 fehlte alles ab Latin Extended --
/// auch das `€`, das damit in jedem Preis ein Fragezeichen war (gemessen,
/// docs/intern/entwurf-eingabemethoden.md). Was hier nicht steht (CJK, Hangul,
/// Emoji, Arabisch, ...), holt `ausweich_nachladen` auf Zuruf.
fn zeichensatz() -> String {
    let mut chars = String::new();
    let bereiche: [(u32, u32); 7] = [
        (0x20, 0x7E), (0xA0, 0xFF), (0x100, 0x17F), (0x180, 0x24F),
        (0x370, 0x3FF), (0x400, 0x4FF), (0x2010, 0x2027),
    ];
    for (a, b) in bereiche {
        for c in a..=b { if let Some(ch) = char::from_u32(c) { chars.push(ch); } }
    }
    chars.push_str("€‹›→←↑↓≈≠≤≥™");
    chars
}

/// Eine Ausweich-Schrift: eine Datei, gebacken mit genau den Zeichen in
/// `zeichen` (bei der Grundschrift der ganze `zeichensatz()`, sonst nur
/// das, was bisher gebraucht wurde), und `hat` = die Codepunkte, die die
/// Datei wirklich liefern konnte.
struct Ausweich {
    datei: String,
    font: Font,
    zeichen: std::collections::BTreeSet<u32>,
    hat: std::collections::HashSet<u32>,
}

/// Welche Codepunkte ein gebackener Font wirklich hat (raylib traegt jede
/// gefundene Glyphe mit ihrem Codepunkt ein; fehlende fallen weg).
fn glyph_menge(f: &Font) -> std::collections::HashSet<u32> {
    let n = f.glyphCount.max(0) as usize;
    if n == 0 || f.glyphs.is_null() { return std::collections::HashSet::new(); }
    let glyphen = unsafe { std::slice::from_raw_parts(f.glyphs, n) };
    glyphen.iter().map(|g| g.value as u32).collect()
}

/// Schriftbloecke mit Namen -- fuer LOADFONT(pfad$, groesse, zeichen$) und
/// fuer die Wahl der Datei beim Nachladen. Bereiche einschliesslich.
const BLOECKE: &[(&str, &[(u32, u32)])] = &[
    ("latein",     &[(0x20, 0x7E), (0xA0, 0x24F), (0x2010, 0x2027), (0x20AC, 0x20AC)]),
    ("griechisch", &[(0x370, 0x3FF), (0x1F00, 0x1FFF)]),
    ("kyrillisch", &[(0x400, 0x52F)]),
    ("hebraeisch", &[(0x590, 0x5FF)]),
    ("arabisch",   &[(0x600, 0x6FF), (0x750, 0x77F), (0xFB50, 0xFDFF), (0xFE70, 0xFEFF)]),
    ("thai",       &[(0xE00, 0xE7F)]),
    ("japanisch",  &[(0x3000, 0x30FF), (0x31F0, 0x31FF), (0x4E00, 0x9FFF), (0xFF00, 0xFFEF)]),
    ("chinesisch", &[(0x3000, 0x303F), (0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xFF00, 0xFFEF)]),
    ("koreanisch", &[(0x1100, 0x11FF), (0x3130, 0x318F), (0xAC00, 0xD7A3)]),
    ("emoji",      &[(0x2600, 0x27BF), (0x1F300, 0x1F5FF), (0x1F600, 0x1F64F), (0x1F680, 0x1F6FF), (0x1F900, 0x1F9FF)]),
    ("symbole",    &[(0x2000, 0x2BFF)]),
];

/// Englische Zweitnamen der Bloecke.
fn block_name(n: &str) -> Option<&'static str> {
    let n = n.trim().to_lowercase();
    Some(match n.as_str() {
        "latein" | "latin" => "latein",
        "griechisch" | "greek" => "griechisch",
        "kyrillisch" | "cyrillic" => "kyrillisch",
        "hebraeisch" | "hebräisch" | "hebrew" => "hebraeisch",
        "arabisch" | "arabic" => "arabisch",
        "thai" => "thai",
        "japanisch" | "japanese" => "japanisch",
        "chinesisch" | "chinese" => "chinesisch",
        "koreanisch" | "korean" => "koreanisch",
        "emoji" => "emoji",
        "symbole" | "symbols" => "symbole",
        _ => return None,
    })
}

/// Die Zeichen fuer LOADFONT aus dem dritten Argument: Blocknamen (durch
/// Komma oder Leerzeichen getrennt, deutsch oder englisch) ODER eine
/// Zeichenkette mit genau den Zeichen, die gebacken werden sollen. Der
/// Grundvorrat ist immer dabei -- ein Programm, das "japanisch" sagt, will
/// die Zahlen und Satzzeichen nicht verlieren.
fn zeichen_aus_namen(spez: &str) -> Result<String, String> {
    let mut menge: std::collections::BTreeSet<u32> = zeichensatz().chars().map(|c| c as u32).collect();
    let woerter: Vec<&str> = spez.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|w| !w.is_empty()).collect();
    let alle_namen = !woerter.is_empty() && woerter.iter().all(|w| block_name(w).is_some());
    if alle_namen {
        for w in woerter {
            let name = block_name(w).unwrap();
            let (_, bereiche) = BLOECKE.iter().find(|(n, _)| *n == name).unwrap();
            for &(a, b) in bereiche.iter() { for c in a..=b { menge.insert(c); } }
        }
    } else if spez.chars().any(|c| c.is_alphabetic()) && spez.chars().all(|c| c.is_ascii_alphabetic() || c == ',' || c == ';' || c.is_whitespace()) {
        // Sieht aus wie eine Namensliste, aber ein Name ist unbekannt.
        let bekannt: Vec<&str> = BLOECKE.iter().map(|(n, _)| *n).collect();
        return Err(format!("LOADFONT: unbekannter Schriftblock '{}' -- bekannt sind {} (oder eine Zeichenkette mit den gewuenschten Zeichen)",
                           spez.trim(), bekannt.join(", ")));
    } else {
        for c in spez.chars() { menge.insert(c as u32); }
    }
    Ok(menge.into_iter().filter_map(char::from_u32).collect())
}

/// Zeichen, die die Emoji-Schrift liefert: die Bloecke Dingbats/Symbole
/// und Emoji, dazu die Emoji im Block "Verschiedene technische Zeichen"
/// (Uhr und Sanduhr, Wecker, Stoppuhr, Vor/Zurueck: U+231A..U+23FF) und in
/// "Pfeile und Symbole" (Stern, Quadrate: U+2B00..U+2BFF). Vorher landeten
/// Wecker und Stoppuhr bei Segoe UI, das sie nicht hat -- in der
/// Kuehlschrank-App stand "? Vorbereitung" und "? Ablaufende verwerten".
/// Zeichen, die aus der Emoji-Schrift kommen sollen, auch wenn die eigene
/// Datei eines Fonts eine einfarbige Glyphe haette -- DejaVu Sans, die
/// Schrift der gui, hat 😀 als Umriss (`glyphen_pruefen` fragt dann nicht
/// die eigene Datei). Symbole wie ☀ oder ✔ bleiben im Font: ohne
/// Variantenwahl werden sie als Text dargestellt.
fn farb_emoji(c: u32) -> bool {
    c >= 0x1F000 || matches!(c, 0x200D | 0xFE0F | 0x20E3)
}

fn ist_emoji(c: u32) -> bool {
    // Was eine Emoji-Folge zusammenhaelt, gehoert in DIESELBE Schrift --
    // sonst zerfiele die Folge in zwei Laeufe, und die Formung saehe sie nie.
    if matches!(c, 0x200D | 0xFE0F | 0x20E3 | 0x1F1E6..=0x1F1FF | 0x1FA70..=0x1FAFF | 0x1F3FB..=0x1F3FF) { return true; }
    matches!(c, 0x231A..=0x23FF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x1F000..=0x1FAFF)
}

/// Welche Datei ein Zeichen liefern koennte, das keine geladene Schrift hat
/// -- je Block eine Kandidatenliste, der erste vorhandene Pfad gewinnt.
/// Chinesisch bekommt hier die japanische Schrift: dieselben Codepunkte,
/// leicht andere Glyphenformen -- besser als ein Fragezeichen.
fn ausweich_datei_fuer(c: u32) -> &'static [&'static str] {
    let cjk = matches!(c, 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF);
    let hangul = matches!(c, 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF);
    let emoji = ist_emoji(c);
    let thai = matches!(c, 0xE00..=0xE7F);
    // Schriften, die erst die Formung richtig setzt (formung.rs) -- hier nur,
    // WELCHE Datei sie hat.
    let indisch = matches!(c, 0x0900..=0x0DFF | 0xA8E0..=0xA8FF | 0x1CD0..=0x1CFF);
    let myanmar = matches!(c, 0x1000..=0x109F | 0xA9E0..=0xA9FF | 0xAA60..=0xAA7F);
    let khmer_lao = matches!(c, 0x0E80..=0x0EFF | 0x1780..=0x17FF | 0x19E0..=0x19FF);
    let tibet = matches!(c, 0x0F00..=0x0FFF);
    #[cfg(target_os = "windows")]
    {
        // Sammlungen (.ttc) loest `schrift_laden` auf -- MS Gothic (japanische
        // Formen) zuerst, dann die chinesischen; wer eine bestimmte Form
        // will, laedt seine Schrift selbst ueber LOADFONT.
        if cjk { return &["C:/Windows/Fonts/msgothic.ttc", "C:/Windows/Fonts/YuGothR.ttc", "C:/Windows/Fonts/msyh.ttc",
                          "C:/Windows/Fonts/simsun.ttc", "C:/Windows/Fonts/simhei.ttf"]; }
        if hangul { return &["C:/Windows/Fonts/malgun.ttf", "C:/Windows/Fonts/gulim.ttc"]; }
        if emoji { return &["C:/Windows/Fonts/seguiemj.ttf", "C:/Windows/Fonts/seguisym.ttf"]; }
        if thai { return &["C:/Windows/Fonts/leelawui.ttf", "C:/Windows/Fonts/segoeui.ttf"]; }
        if indisch { return &["C:/Windows/Fonts/Nirmala.ttc", "C:/Windows/Fonts/Nirmala.ttf", "C:/Windows/Fonts/mangal.ttf"]; }
        if myanmar { return &["C:/Windows/Fonts/mmrtext.ttf"]; }
        if khmer_lao { return &["C:/Windows/Fonts/leelawui.ttf", "C:/Windows/Fonts/LeelawUI.ttf"]; }
        if tibet { return &["C:/Windows/Fonts/himalaya.ttf"]; }
        return &["C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/seguisym.ttf", "C:/Windows/Fonts/arial.ttf"];
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (hangul, emoji, thai, myanmar, khmer_lao, tibet);
        if indisch { return &["/System/Library/Fonts/Kohinoor.ttc", "/System/Library/Fonts/Supplemental/ITFDevanagari.ttc",
                              "/System/Library/Fonts/Supplemental/Arial Unicode.ttf"]; }
        if cjk || hangul || thai { return &["/System/Library/Fonts/Supplemental/Arial Unicode.ttf", "/Library/Fonts/Arial Unicode.ttf",
                                             "/System/Library/Fonts/PingFang.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc"]; }
        return &["/System/Library/Fonts/Supplemental/Arial Unicode.ttf", "/System/Library/Fonts/Helvetica.ttc"];
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = emoji;
        if cjk || hangul {
            return &["/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                     "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
                     "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
                     "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"];
        }
        if thai { return &["/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]; }
        if indisch {
            // Je Block die Noto-Schrift (fonts-noto-core), dazu Lohit.
            return match c {
                0x0980..=0x09FF => &["/usr/share/fonts/truetype/noto/NotoSansBengali-Regular.ttf"],
                0x0A00..=0x0A7F => &["/usr/share/fonts/truetype/noto/NotoSansGurmukhi-Regular.ttf"],
                0x0A80..=0x0AFF => &["/usr/share/fonts/truetype/noto/NotoSansGujarati-Regular.ttf"],
                0x0B00..=0x0B7F => &["/usr/share/fonts/truetype/noto/NotoSansOriya-Regular.ttf"],
                0x0B80..=0x0BFF => &["/usr/share/fonts/truetype/noto/NotoSansTamil-Regular.ttf"],
                0x0C00..=0x0C7F => &["/usr/share/fonts/truetype/noto/NotoSansTelugu-Regular.ttf"],
                0x0C80..=0x0CFF => &["/usr/share/fonts/truetype/noto/NotoSansKannada-Regular.ttf"],
                0x0D00..=0x0D7F => &["/usr/share/fonts/truetype/noto/NotoSansMalayalam-Regular.ttf"],
                0x0D80..=0x0DFF => &["/usr/share/fonts/truetype/noto/NotoSansSinhala-Regular.ttf"],
                _ => &["/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
                       "/usr/share/fonts/truetype/lohit-devanagari/Lohit-Devanagari.ttf"],
            };
        }
        if myanmar { return &["/usr/share/fonts/truetype/noto/NotoSansMyanmar-Regular.ttf"]; }
        if khmer_lao { return &["/usr/share/fonts/truetype/noto/NotoSansKhmer-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSansLao-Regular.ttf"]; }
        if tibet { return &["/usr/share/fonts/truetype/noto/NotoSerifTibetan-Regular.ttf"]; }
        return &["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf",
                 "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"];
    }
}

/// Die erste Schrift einer Schriftsammlung (.ttc) als eigenstaendige
/// TrueType-Datei herausloesen. raylib (stb_truetype) liest ab Versatz 0
/// und findet in einer Sammlung dort nur den Sammlungskopf -- und tauscht
/// die Schrift dann STILL gegen seine Bitmapschrift. Unter Windows liegen
/// aber genau die Schriften, die ein Programm fuer Japan, China oder
/// Taiwan braucht, nur als Sammlung vor (msgothic.ttc, msyh.ttc,
/// YuGothR.ttc, simsun.ttc, msjh.ttc; gemessen 2026-09-06: kein einziges
/// CJK-.ttf auf einer deutschen Windows-11-Maschine).
///
/// Aufbau: `ttcf`, Version, Anzahl, je Schrift ein Versatz auf einen
/// sfnt-Kopf (Version, Tabellenzahl, drei Suchfelder) mit Tabellenverzeichnis
/// (Kennung, Pruefsumme, Versatz, Laenge; die Versaetze zaehlen ab Dateianfang).
/// Herausgeloest wird durch Kopieren des Verzeichnisses mit neuen Versaetzen
/// und der Tabellen dahinter; die Pruefsummen bleiben, stb prueft sie nicht.
fn ttc_erste_schrift(daten: &[u8]) -> Option<Vec<u8>> {
    let be32 = |o: usize| -> Option<u32> { daten.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])) };
    let be16 = |o: usize| -> Option<u16> { daten.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]])) };
    if daten.get(0..4)? != b"ttcf" { return None; }
    let anzahl = be32(8)? as usize;
    if anzahl == 0 { return None; }
    let kopf = be32(12)? as usize;
    let tabellen = be16(kopf + 4)? as usize;
    let mut aus: Vec<u8> = Vec::new();
    aus.extend_from_slice(daten.get(kopf..kopf + 12)?);
    let mut versatz = 12 + 16 * tabellen;
    let mut inhalte: Vec<(usize, usize)> = Vec::with_capacity(tabellen);
    for t in 0..tabellen {
        let e = kopf + 12 + 16 * t;
        let tag = daten.get(e..e + 4)?;
        let pruef = daten.get(e + 4..e + 8)?;
        let von = be32(e + 8)? as usize;
        let laenge = be32(e + 12)? as usize;
        daten.get(von..von + laenge)?;   // muss in der Datei liegen
        aus.extend_from_slice(tag);
        aus.extend_from_slice(pruef);
        aus.extend_from_slice(&(versatz as u32).to_be_bytes());
        aus.extend_from_slice(&(laenge as u32).to_be_bytes());
        inhalte.push((von, laenge));
        versatz += (laenge + 3) & !3;
    }
    for (von, laenge) in inhalte {
        aus.extend_from_slice(&daten[von..von + laenge]);
        while aus.len() % 4 != 0 { aus.push(0); }
    }
    Some(aus)
}

/// Eine Schriftdatei fuer raylib laden: Sammlungen werden vorher aufgeloest,
/// alles laeuft ueber `LoadFontFromMemory`. EINE Stelle fuer LOADFONT, die
/// Standardschrift (DHRT_FONT) und die Ausweich-Schriften.
fn schrift_laden(rl: &mut RaylibHandle, thread: &RaylibThread, pfad: &str, groesse: i32, zeichen: &str) -> Result<Font, String> {
    let (daten, art) = schrift_daten(pfad)?;
    let zeichen = &*ohne_null(zeichen);
    if zeichen.is_empty() { return Err(format!("'{}': kein Zeichen verlangt", pfad)); }
    crate::schriftpruefung::backbar(&daten, groesse, zeichen).map_err(|e| format!("'{}': {}", pfad, e))?;
    ohne_warnungen(|| rl.load_font_from_memory(thread, art, &daten, groesse.max(4), Some(zeichen)))
        .map_err(|e| format!("'{}': {}", pfad, e))
}

/// Die Bytes einer Schriftdatei, Sammlungen (.ttc) auf ihre erste Schrift
/// verkleinert, dazu die Endung, unter der raylib sie lesen soll.
pub(crate) fn schrift_daten(pfad: &str) -> Result<(Vec<u8>, &'static str), String> {
    if let Some(name) = pfad.strip_prefix(EINGEBAUT_VORSATZ) {
        return eingebaute_schrift(name).map(|d| (d.to_vec(), ".ttf"))
            .ok_or_else(|| format!("'{}' ist keine eingebaute Schrift", name));
    }
    let daten = std::fs::read(pfad).map_err(|e| format!("'{}': {}", pfad, e))?;
    crate::schriftpruefung::aufbau_pruefen(&daten).map_err(|e| format!("'{}': {}", pfad, e))?;
    Ok(match ttc_erste_schrift(&daten) {
        Some(erste) => (erste, ".ttf"),
        None => {
            let art = if daten.starts_with(b"OTTO") { ".otf" } else { ".ttf" };
            (daten, art)
        }
    })
}

/// Das Fenster-Handle des Systems -- im Browser gibt es keins (raylib warnt
/// dort bei jedem Aufruf; FLIP fragte es in jedem Bild).
fn fenster_handle(rl: &mut RaylibHandle) -> *mut std::ffi::c_void {
    #[cfg(target_os = "emscripten")]
    { let _ = rl; std::ptr::null_mut() }
    #[cfg(not(target_os = "emscripten"))]
    unsafe { rl.get_window_handle() }
}

/// Ein Render-Ziel (Farbe + Tiefe) anlegen -- EINE Stelle fuer alle.
///
/// Unter Linux war jedes Ziel aus raylibs `LoadRenderTexture` "incomplete
/// attachment": jede Szene ueber POSTFX und jedes RENDERTARGET blieb schwarz,
/// die HDR-Umgebung ohne BRDF-Tabelle -- im gewoehnlichen Bau (Mesa, OpenGL
/// 4.5) genauso wie im GLES-Bau fuer den Raspberry Pi (OpenGL ES 3.2),
/// gefunden erst beim GLES-Bau, weil die Grafik-Proben bis dahin nur unter
/// Windows liefen. Ursache, mit gdb verfolgt: das mit gcc uebersetzte
/// `rlLoadTexture` ruft fuer eine Farb-Textur OHNE Anfangsdaten (data =
/// NULL, wie fuer jedes Render-Ziel) `glCompressedTexImage2D` statt
/// `glTexImage2D`; Mesa lehnt GL_RGBA dort ab, und die Textur bleibt ohne
/// Speicher. Mit Daten nimmt raylib den richtigen Weg -- darum legt dhrt
/// das Ziel selbst an, mit einem leeren Puffer, auf jedem System gleich.
/// Eine Linie in ein Bild, Punkt fuer Punkt wie raylibs `ImageDrawLine` bis
/// 6.0: ohne den Endpunkt und ohne die halbe Rundung, die raylib 6.2 dazunahm.
/// Mit 6.2 wurde jede Linie einen Punkt laenger und eine schraege anders
/// gerastert -- eine gestrichelte Linie der Druckvorschau hatte 9 statt 8
/// Punkte je Strich, und jedes Bild aus IMAGE_DRAW_LINE sah anders aus als in
/// der Fassung davor.
fn bild_linie(img: &mut Image, x1: i32, y1: i32, x2: i32, y2: i32, farbe: Color) {
    let (mut kurz, mut lang) = (y2.wrapping_sub(y1), x2.wrapping_sub(x1));
    let y_laenger = kurz.wrapping_abs() > lang.wrapping_abs();
    if y_laenger { std::mem::swap(&mut kurz, &mut lang); }
    let ende = lang;
    let schritt = if lang < 0 { lang = lang.wrapping_neg(); -1 } else { 1 };
    let zuwachs = if lang == 0 { 0 } else { kurz.wrapping_shl(16) / lang };
    let (mut i, mut j) = (0i32, 0i32);
    while i != ende {
        if y_laenger { img.draw_pixel(x1.wrapping_add(j >> 16), y1.wrapping_add(i), farbe); }
        else { img.draw_pixel(x1.wrapping_add(i), y1.wrapping_add(j >> 16), farbe); }
        i = i.wrapping_add(schritt);
        j = j.wrapping_add(zuwachs);
    }
}

/// Steckt in Slot `n` ein Pad? raylibs eigene Antwort. sola-raylibs
/// `is_gamepad_available` verlangt zusaetzlich eine Zuordnung
/// (glfwJoystickIsGamepad) und laesst Joysticks ohne sie weg -- dann zaehlte
/// JOYSTICK_COUNT einen Flugknueppel nicht mehr, den JOYSTICK_MAPPINGS erst
/// belegen soll.
fn pad_da(n: i32) -> bool {
    // SAFETY: reine Abfrage, nach InitWindow (alle Aufrufer haben ein Fenster).
    unsafe { raylib::ffi::IsGamepadAvailable(n) }
}

/// Der Wortlaut von raylib-rs (`LoadTextureError::CreateRenderTextureFailed`);
/// sola-raylib hat keinen eigenen Fehlertyp dafuer.
const RENDER_ZIEL_FEHLT: &str = "failed to create render texture";

fn render_ziel(_rl: &mut RaylibHandle, _thread: &RaylibThread, w: u32, h: u32)
    -> Result<RenderTexture2D, &'static str> {
    use raylib::ffi;
    unsafe {
        let (wi, hi) = (w.max(1) as i32, h.max(1) as i32);
        let id = ffi::rlLoadFramebuffer();
        if id == 0 { return Err(RENDER_ZIEL_FEHLT); }
        ffi::rlEnableFramebuffer(id);
        let farbe = leere_textur(wi, hi);
        let tiefe = ffi::rlLoadTextureDepth(wi, hi, true);
        // Farbe: COLOR0 (0) als Textur (100); Tiefe: DEPTH (100) als
        // Renderbuffer (200) -- wie in raylibs LoadRenderTexture.
        ffi::rlFramebufferAttach(id, farbe, 0, 100, 0);
        ffi::rlFramebufferAttach(id, tiefe, 100, 200, 0);
        let fertig = ffi::rlFramebufferComplete(id);
        ffi::rlDisableFramebuffer();
        let roh = ffi::RenderTexture2D {
            id,
            texture: ffi::Texture { id: farbe, width: wi, height: hi, mipmaps: 1, format: 7 },
            depth: ffi::Texture { id: tiefe, width: wi, height: hi, mipmaps: 1, format: 19 },
        };
        if !fertig {
            ffi::UnloadRenderTexture(roh);
            return Err(RENDER_ZIEL_FEHLT);
        }
        Ok(RenderTexture2D::from_raw(roh))
    }
}

/// Eine leere RGBA8-Textur (Format 7) fuer ein Render-Ziel -- mit Nullen
/// statt NULL, warum, steht bei `render_ziel`.
unsafe fn leere_textur(w: i32, h: i32) -> u32 {
    let leer = vec![0u8; w.max(1) as usize * h.max(1) as usize * 4];
    unsafe { raylib::ffi::rlLoadTexture(leer.as_ptr() as *const std::ffi::c_void, w, h, 7, 1) }
}

/// Eine eingebaute Schrift steht in `font_herkunft` als "eingebaut:sans" --
/// so laufen sie und eine Datei durch dieselben Wege (Laden, Schnitte).
pub(crate) const EINGEBAUT_VORSATZ: &str = "eingebaut:";

#[cfg(feature = "schriften")]
pub(crate) fn eingebaute_schrift(name: &str) -> Option<&'static [u8]> { crate::schriften::eingebaute_schrift(name) }
#[cfg(not(feature = "schriften"))]
pub(crate) fn eingebaute_schrift(_name: &str) -> Option<&'static [u8]> { None }

/// LOADFONT("sans", 32): ein Name der eingebauten DejaVu-Schriften (sans,
/// serif, mono, je mit -fett/-kursiv/-fett-kursiv). Eine Datei gleichen
/// Namens gewinnt. Bis 2026.30 bekam ein Programm eine normale Schrift nur
/// ueber einen festen Pfad wie C:/Windows/Fonts/segoeui.ttf -- unter macOS
/// und Linux gab es den nicht.
fn eingebauter_pfad(pfad: &str, befehl: &str) -> Result<Option<String>, String> {
    if std::path::Path::new(pfad).exists() { return Ok(None); }
    if eingebaute_schrift(pfad).is_some() {
        return Ok(Some(format!("{}{}", EINGEBAUT_VORSATZ, pfad.trim().to_lowercase())));
    }
    // Ein Name, der eine eingebaute Schrift meint, in einem Bau ohne sie: das
    // sagen, statt "Datei 'sans' nicht gefunden" zu melden.
    let k = pfad.trim().to_lowercase();
    let familie = k.split('-').next().unwrap_or("");
    if !k.contains('.') && !k.contains('/') && !k.contains('\\')
        && ["sans", "serif", "mono", "helvetica", "times", "courier", "noten"].contains(&familie) {
        return Err(format!("{} -- '{}' ist eine eingebaute Schrift; eine .ttf-Datei angeben",
                           crate::bau::fehlt_meldung(befehl, "schriften"), pfad));
    }
    Ok(None)
}

/// Fuehrt `f` aus, waehrend raylib nur Fehler meldet.
///
/// Beim Laden einer Schrift zaehlt raylib nach, wie viele der angeforderten
/// Zeichen wirklich drin sind, und meldet jedes fehlende als Warnung auf
/// stdout: "Requested codepoints glyphs found: [209/213]". Eine Pixel-Schrift
/// ohne französische Akzente ist aber kein Fehler, und stdout gehoert der
/// Programmausgabe -- ein PRINT-Ergebnis darf nicht zwischen Font-Meldungen
/// stehen.
pub(crate) fn ohne_warnungen<T>(f: impl FnOnce() -> T) -> T {
    use raylib::consts::TraceLogLevel;
    unsafe { raylib::ffi::SetTraceLogLevel(TraceLogLevel::LOG_ERROR as i32); }
    let r = f();
    unsafe { raylib::ffi::SetTraceLogLevel(raylib_meldestufe() as i32); }
    r
}

/// Wie gespraechig raylib ist: per Vorgabe nur Warnungen. `DHRT_RAYLIB_LOG=info`
/// zeigt alles, was raylib beim Anlegen sagt (OpenGL-Fassung und -Treiber,
/// Framebuffer, Shader) -- fuer die Fehlersuche auf fremder Hardware wie dem
/// Raspberry Pi.
pub(crate) fn raylib_meldestufe() -> raylib::consts::TraceLogLevel {
    use raylib::consts::TraceLogLevel;
    match crate::umgebung::var("DHRT_RAYLIB_LOG").as_deref() {
        Ok("info") | Ok("alles") => TraceLogLevel::LOG_INFO,
        _ => TraceLogLevel::LOG_WARNING,
    }
}

/// Handle des Ausweich-Fonts in einem Zeichen-Befehl. Nicht -1 (eingebaute
/// Schrift) und kein Index in `fonts`, damit die von LOADFONT vergebenen
/// Nummern unveraendert bei 0, 1, 2 ... beginnen.
const FONT_AUSWEICH: i64 = -2;

/// Kandidaten fuer den Ausweich-Font: die eingebaute raylib-Bitmapschrift
/// kennt nur ASCII, deshalb braucht "Köln" eine echte Schrift vom System.
/// Der erste vorhandene Pfad gewinnt.
fn ausweich_schriften() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    { &["C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf",
        "C:/Windows/Fonts/tahoma.ttf"] }
    #[cfg(target_os = "macos")]
    { &["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc",
        "/Library/Fonts/Arial.ttf"] }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    { &["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf"] }
}

/// DH-Farbe (0xRRGGBB INTEGER) -> raylib Color.
/// Schreibt eine Farbe (0..1) in die unterste Zeile einer Matrix
/// (column-major: Stellen 3, 7, 11, 15) -- siehe INST_VS.
fn instanz_farbe_setzen(m: &mut [f32; 16], r: f32, g: f32, b: f32, a: f32) {
    m[3] = r; m[7] = g; m[11] = b; m[15] = a;
}

/// Je Matrix ihre Farbe (wie `col`: Deckkraft 0 = deckend) in die unterste
/// Zeile.
fn instanz_farben(mats: &mut [[f32; 16]], farben: &[i64]) {
    for (m, &c) in mats.iter_mut().zip(farben) {
        let f = col(c);
        instanz_farbe_setzen(m, f.r as f32 / 255.0, f.g as f32 / 255.0, f.b as f32 / 255.0, f.a as f32 / 255.0);
    }
}

fn col(c: i64) -> Color {
    // Oberes Byte = Alpha, 0 = deckend (farbraum::rgba, die eine Regel).
    let [r, g, b, a] = crate::farbraum::rgba(c);
    Color::new(r, g, b, a)
}

/// Warum kein Fenster aufgeht -- so genau, wie es sich von aussen sagen laesst.
/// Die Einzelheiten stehen in den GLFW-Warnungen direkt darueber.
fn kein_fenster_meldung() -> String {
    let mut m = String::from("Kein Fenster moeglich");
    #[allow(unused_mut)] // nur unter Linux umgesetzt
    let mut grund = " -- das System stellt kein passendes OpenGL (3.3) bereit (Einzelheiten in den GLFW-Warnungen davor, falls es welche gibt).";
    #[cfg(target_os = "linux")]
    {
        let leer = |n: &str| std::env::var(n).map(|v| v.is_empty()).unwrap_or(true);
        if leer("DISPLAY") && leer("WAYLAND_DISPLAY") {
            grund = " -- es gibt keinen Bildschirm (weder DISPLAY noch WAYLAND_DISPLAY ist gesetzt). \
                     Auf einem Rechner ohne Bildschirm etwa ueber `xvfb-run` starten.";
        }
    }
    m.push_str(grund);
    // Beide Gruende enden mit demselben Satz: was OHNE Fenster geht.
    m.push_str(" Ein Fenster brauchen SCREEN und alle Zeichen-, Bild- und gui-Befehle; PRINT, Dateien, Netz und Datenbank gehen ohne.");
    m
}

impl Graphics {
    /// Lazy-Init ohne SCREEN: ein verstecktes Fenster, nur fuer den GL-Kontext
    /// (LOADIMAGE/imgfx-Texturen, Kamera-/Sprite-Logik ohne sichtbares Fenster).
    /// Damit funktionieren LOADIMAGE & Co. auch VOR (oder ganz ohne) SCREEN.
    /// Ein spaeteres SCREEN macht das Fenster via `reconfigure` sichtbar.
    pub fn new_headless() -> Result<Graphics, String> {
        Graphics::new_impl(64, 64, "Drachenhauch", 1, true, false)
    }
    /// Fenster mit transparentem Framebuffer (SCREEN_TRANSPARENT). Das Flag muss
    /// schon bei der Fenster-Erzeugung gesetzt sein -- nicht nachtraeglich machbar.
    pub fn new_transparent(width: i32, height: i32, title: &str, scale: i32) -> Result<Graphics, String> {
        Graphics::new_impl(width.max(1), height.max(1), title, scale, false, true)
    }
    /// Das (bereits erzeugte) Fenster den ganzen aktuellen Monitor abdecken lassen:
    /// auf native Aufloesung umkonfigurieren und an die Monitor-Ecke setzen. Fuer
    /// transparente Vollbild-Overlays (Monitor-Query braucht ein offenes Fenster,
    /// darum NACH der Erzeugung). DHRT_SCALE wird wie bei SCREEN_NATIVE respektiert.
    pub fn cover_current_monitor(&mut self, title: &str) {
        let m = get_current_monitor();
        let mw = get_monitor_width(m).max(1);
        let mh = get_monitor_height(m).max(1);
        let scale = crate::umgebung::zahl::<i32>("DHRT_SCALE").filter(|&n| n >= 1).unwrap_or(1);
        let lw = (mw / scale).max(1);
        let lh = (mh / scale).max(1);
        self.reconfigure_raw(lw, lh, title, scale);
        let pos = get_monitor_position(m);
        self.rl.set_window_position(pos.x as i32, pos.y as i32);
    }

    pub fn new(width: i32, height: i32, title: &str, scale: i32) -> Result<Graphics, String> {
        Graphics::new_impl(width, height, title, scale, false, false)
    }

    /// Das Fenster anlegen -- ein Scheitern ist ein FEHLER, kein Absturz.
    /// raylib-rs bricht mit `panic!("Attempting to create window failed!")`
    /// ab, wenn InitWindow scheitert: kein Bildschirm (Linux ohne DISPLAY),
    /// kein passendes OpenGL (gemessen auf den macOS-Laeufern der CI). Das
    /// kam als Panic samt Rust-Rueckverfolgung beim Nutzer an und liess sich
    /// im Programm nicht abfangen. Der Panic wird hier gefangen (ohne dass der
    /// Panic-Hook ihn ausgibt) und in eine Meldung verwandelt, die die VM als
    /// gewoehnlichen Laufzeitfehler weitergibt -- mit Zeile, per TRY abfangbar.
    ///
    /// `DHRT_NO_WINDOW` tut so, als ginge keins: auf einem Rechner mit
    /// Bildschirm ist der Weg sonst nicht zu pruefen
    /// (tests/pruef/laufzeit/kein_fenster.dhtest). Der echte Weg laeuft im Paket-Lauf
    /// der CI (package.yml: Linux ohne xvfb, macOS ohne OpenGL).
    fn fenster_bauen(builder: raylib::RaylibBuilder) -> Result<(RaylibHandle, RaylibThread), String> {
        // Der Schalter loest DENSELBEN Panic aus wie raylib-rs, und zwar an
        // derselben Stelle -- so geht auch die Pruefung durch das Fangen.
        // Dateien vom Finder: der Delegate muss die Methode haben, BEVOR GLFW
        // sein NSApplication hochfaehrt -- das Start-Ereignis kommt dort an.
        crate::finder::einhaengen();
        crate::finder::vortaeuschen();
        let vorgetaeuscht = crate::umgebung::schalter("DHRT_NO_WINDOW");
        let alter_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let ergebnis = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            if vorgetaeuscht { panic!("Attempting to create window failed!"); }
            builder.build()
        }));
        std::panic::set_hook(alter_hook);
        ergebnis.map_err(|_| kein_fenster_meldung())
    }

    fn new_impl(width: i32, height: i32, title: &str, scale: i32, hidden: bool, transparent: bool) -> Result<Graphics, String> {
        // DHRT_SCALE erlaubt es, JEDEN SCREEN-Aufruf hochskaliert zu rendern
        // (z.B. fuer scharfe Buch-Screenshots), ohne die .dh-Quelle zu aendern.
        let scale = crate::umgebung::zahl::<i32>("DHRT_SCALE").filter(|&n| n >= 1).unwrap_or(scale);
        let win_w = width * scale;
        let win_h = height * scale;
        // raylib loggt sonst seinen INFO-Startup-Spam auf stdout und verschmutzt
        // die Konsolen-Ausgabe (TW ist sauber). WARNING zeigt weiter echte
        // Warnungen/Fehler (z.B. fehlgeschlagenes Texture-Load).
        let mut builder = raylib::init();
        builder.size(win_w, win_h)
            .title(&title.replace('\0', " "))
            .log_level(raylib_meldestufe());
        // FLAG_WINDOW_TRANSPARENT MUSS vor build() gesetzt sein (GLFW-Hint).
        if transparent { builder.transparent(); }
        // IMMER versteckt anlegen: der Barrierefreiheits-Adapter (a11y.rs)
        // verlangt ein Fenster, das noch nie sichtbar war. Gezeigt wird es
        // gleich darunter -- ausser der Aufrufer wollte es ohnehin versteckt.
        // Im Browser gibt es kein verstecktes Fenster (raylib warnt nur).
        #[cfg(not(target_os = "emscripten"))]
        builder.hidden();
        let (mut rl, thread) = Graphics::fenster_bauen(builder)?;
        // Klicks zwischen zwei Bildern mitzaehlen (flanken.rs).
        crate::flanken::einhaengen();
        // Eingaben fuer den Leerlauf zaehlen (leerlauf.rs).
        crate::leerlauf::einhaengen();
        let haupt_glfw = crate::nativfenster::aktueller_kontext();
        let _ = crate::flanken::abholen();
        let _ = crate::flanken::tasten_abholen();
        let hwnd = fenster_handle(&mut rl);
        let a11y = crate::a11y::A11y::neu(hwnd);
        // Eingabemethoden (ime.rs): zweiter Subclass fuer die Umwandlung im Feld.
        crate::ime::einhaengen(hwnd);
        crate::systemzeiger::einhaengen(hwnd);
        crate::stillfenster::einrichten(hwnd);
        crate::tray::einhaengen(hwnd);
        #[cfg(not(target_os = "emscripten"))]
        if !hidden {
            rl.clear_window_state(WindowState::default().set_window_hidden(true));
        }
        #[cfg(target_os = "emscripten")]
        let _ = hidden;
        // `dhrt bild` setzt DHRT_OFFSCREEN: das Fenster wird aus dem Blick
        // geschoben, statt fuer eine Sekunde aufzublitzen. Das BILD stimmt
        // trotzdem -- gesichert wird der Zeichenpuffer, nicht der Bildschirm
        // (nachgemessen: derselbe Punkt, dieselbe Farbe).
        if crate::umgebung::schalter("DHRT_OFFSCREEN") {
            rl.set_window_position(-3000, -3000);
        }
        #[cfg(not(target_os = "emscripten"))]
        rl.set_target_fps(60);
        // Web: die HTML-Leinwand auf die Fenstergroesse bringen.
        //
        // Nachgemessen im Browser: die Laufzeit meldet nach SCREEN(480,320)
        // brav 480x320 -- der PUFFER der <canvas> blieb aber 1x1, und per CSS
        // auf volle Breite gestreckt wurde daraus eine einzige Farbflaeche.
        // raylibs Web-Pfad setzt die Groesse hier nicht durch; emscriptens
        // eigener Aufruf tut es zuverlaessig.
        #[cfg(target_os = "emscripten")]
        web_leinwand_groesse(win_w, win_h);
        // Headless-Verifizierung: DHRT_FRAMES begrenzt die Frames, DHRT_SCREENSHOT
        // legt den PNG-Pfad fest (Screenshot beim letzten Frame).
        let max_frames = crate::umgebung::zahl("DHRT_FRAMES");
        let screenshot = crate::umgebung::pfad("DHRT_SCREENSHOT").map(|p| p.to_string_lossy().into_owned());
        // Kontaktbogen: DHRT_CONTACT=pfad.png. Ohne eigene Angaben verteilt er
        // DHRT_CONTACT_MAX Bilder gleichmaessig ueber DHRT_FRAMES -- man setzt
        // also im Normalfall nur zwei Umgebungsvariablen und bekommt einen
        // Ueberblick ueber den ganzen Lauf.
        let contact_path = crate::umgebung::pfad("DHRT_CONTACT").map(|p| p.to_string_lossy().into_owned());
        let contact_max: usize = crate::umgebung::var("DHRT_CONTACT_MAX").ok()
            .and_then(|s| s.parse().ok()).filter(|&n: &usize| n > 0).unwrap_or(12);
        let contact_cols: usize = crate::umgebung::var("DHRT_CONTACT_COLS").ok()
            .and_then(|s| s.parse().ok()).filter(|&n: &usize| n > 0).unwrap_or(4);
        let contact_every: u64 = crate::umgebung::var("DHRT_CONTACT_EVERY").ok()
            .and_then(|s| s.parse().ok()).filter(|&n: &u64| n > 0)
            .or_else(|| max_frames.map(|mx: u64| (mx / contact_max as u64).max(1)))
            .unwrap_or(30);
        let mut layer_names = HashMap::new();
        layer_names.insert(String::new(), 0usize); // Main-Layer
        // Szene-Render-Target (Fenstergroesse) fuer Post-Processing.
        let scene_rt = render_ziel(&mut rl, &thread, win_w as u32, win_h as u32).ok();
        let mut g = Graphics {
            rl, thread, width, height, scale, maus_versatz: (0.0, 0.0), maus_massstab: (1.0, 1.0),
            a11y, a11y_versorgt: false, sichtbar: !hidden, flips: 0,
            titel: title.to_string(), fenster_symbol: None, esc_ausdruecklich: false,
            zeiger_prog: None, zeiger_gui: None, zeiger_gesetzt: None,
            zeiger_glfw: std::collections::HashMap::new(), zeiger_eigene: std::collections::HashMap::new(),
            ansage: String::new(), ansage_dringend: false, ansage_nr: 0,
            fullscreen: false, pre_fullscreen: None,
            shaders: Vec::new(), shader_frei: Vec::new(), shader_abraeumen: Vec::new(), nebel_sh: 0, shader_textures: HashMap::new(),
            shader_uniforme: HashMap::new(), shader_gewarnt: HashSet::new(), shader_warnung: None,
            post_shader_idx: None, post_massstab: 1.0, post_klein: None,
            gfx_stack: Vec::new(), clip_tiefe: 0, scene_rt,
            abgelegt: Vec::new(),
            layers: vec![Layer { z: 0, cmds: Vec::new() }],
            layer_names,
            active: 0,
            render_targets: Vec::new(),
            zoom_rt: None,
            zoom_vorher: None,
            active_rt: None,
            rt_begonnen: 0,
            rt_selbst: false,
            rt_eigene: std::collections::HashSet::new(),
            rt_frei: std::collections::HashSet::new(),
            rt_abraeumen: Vec::new(),
            rt_vom_programm: false,
            // Transparente Fenster starten voll durchsichtig (Alpha 0), normale deckend schwarz.
            clear_color: if transparent { Color::new(0, 0, 0, 0) } else { Color::BLACK },
            transparent,
            cam_x: 0.0, cam_y: 0.0, cam_zoom: 1.0, cam_rotation: 0.0,
            shake_amp: 0.0, shake_dur_ms: 0.0, shake_start: None,
            shake_x: 0.0, shake_y: 0.0,
            cmds3d: Vec::new(),
            models: Vec::new(),
            model_frei: Vec::new(),
            model_abraeumen: Vec::new(),
            model_anims: Vec::new(),
            anims_frei: Vec::new(),
            light_shader: None,
            normal_mapped: std::collections::HashSet::new(),
            loc_use_normal: -1,
            pbr_params: std::collections::HashMap::new(),
            loc_metalness: -1,
            loc_roughness: -1,
            emissive: std::collections::HashMap::new(),
            loc_emissive: -1,
            lights: Vec::new(),
            light_frei: Vec::new(),
            licht_platz: Vec::new(),
            light_ambient: [0.1, 0.1, 0.1, 1.0],
            light_fog: [0.0, 0.0, 0.0, 1.0],
            light_fog_density: 0.0,
            env_sky: [0.5, 0.7, 1.0],
            env_ground: [0.2, 0.2, 0.2],
            env_intensity: 0.0,
            loc_env_sky: -1,
            loc_env_ground: -1,
            loc_env_intensity: -1,
            ibl_irradiance: 0,
            ibl_prefilter: 0,
            ibl_brdf: 0,
            ibl_env: 0,
            skybox_enabled: false,
            skybox_bild: None,
            skybox_loc_ldr: -1,
            tex_mipmaps: std::collections::HashSet::new(),
            tex_glatt: std::collections::HashSet::new(),
            skybox_shader: None,
            skybox_loc_proj: -1,
            skybox_loc_view: -1,
            use_ibl_maps: false,
            loc_use_ibl: -1,
            loc_irradiance: -1,
            loc_prefilter: -1,
            loc_brdf: -1,
            loc_view: -1,
            loc_ambient: -1,
            loc_fog_color: -1,
            loc_fog_density: -1,
            shadow_enabled: false,
            shadow_fbo: 0,
            shadow_depth: 0,
            shadow_res: 1024,
            shadow_area: 25.0,
            shadow_dist: 50.0,
            shadow_target: [0.0, 0.0, 0.0],
            loc_light_vp: -1,
            loc_shadow_map: -1,
            loc_shadow_res: -1,
            loc_shadows_on: -1,
            inst_shader: None,
            inst_loc_view: -1,
            inst_loc_ambient: -1,
            inst_loc_count: -1,
            inst_loc_fog_color: -1,
            inst_loc_fog_density: -1,
            inst_light_locs: Vec::new(),
            // Default-Blick: schraeg von vorn-oben auf den Ursprung.
            cam3d: Camera3D::perspective(
                Vector3::new(6.0, 5.0, 6.0),
                Vector3::new(0.0, 0.0, 0.0),
                Vector3::new(0.0, 1.0, 0.0),
                45.0),
            cam3d_view: None,
            cam3d_proj: None,
            text_size: 20,
            fonts: Vec::new(), font_frei: Vec::new(), font_abraeumen: Vec::new(),
            font_sizes: Vec::new(),
            font_herkunft: Vec::new(), sdf_shader: None, schnitte: HashMap::new(), text_stil: 0,
            active_font: -1,
            ausweich: Vec::new(), font_glyphs: Vec::new(),
            glyphen_fehlend: std::cell::RefCell::new(std::collections::HashSet::new()),
            richtung_roh: std::cell::Cell::new(false),
            glyphen_unmoeglich: std::collections::HashSet::new(),
            schrift_stand: 0,
            glyphen_versucht: std::collections::HashSet::new(),
            eigen_fehlt: std::cell::RefCell::new(std::collections::HashMap::new()),
            eigen_nie: std::collections::HashSet::new(),
            font_bytes: std::cell::RefCell::new(HashMap::new()),
            #[cfg(feature = "pdf")]
            vorschau_schriften: HashMap::new(),
            ausweich_groesse: 32, ime_zuletzt: None,
            text_spacing: 0.0,
            textures: Vec::new(),
            image_cache: HashMap::new(),
            bild_vom_programm: std::collections::HashSet::new(),
            bild_besitzer: HashMap::new(),
            bild_frei_durch: HashMap::new(),
            bild_stand: HashMap::new(),
            tex_frei: Vec::new(),
            tex_veraltet: Vec::new(),
            tex_abraeumen: Vec::new(),
            atlases: Vec::new(), atlas_frei: Vec::new(),
            frame_count: 0,
            max_frames,
            #[cfg(target_os = "emscripten")]
            web_bildabstand: 1000.0 / 60.0,
            warten_max: 0.0, bild_bedarf: f64::INFINITY, leerlauf_stand: 0,
            // Ohne Eingabe seit dem Start kein Nachlauf: eine Sekunde zurueck.
            leerlauf_eingabe: std::time::Instant::now().checked_sub(std::time::Duration::from_secs(1)).unwrap_or_else(std::time::Instant::now),
            leerlauf_frist_zuletzt: 0.0,
            screenshot,
            contact_path, contact_every, contact_cols, contact_max,
            contact_shots: Vec::new(), contact_written: false,
            shot_taken: false,
            auto_list: None,
            auto_recording: false,
            auto_path: None,
            auto_events: Vec::new(),
            auto_playing: false,
            auto_play_idx: 0,
            auto_play_frame: 0,
            auto_play_base: 0,
            auto_injected_keys: Vec::new(),
            maus_halt: [crate::flanken::Halt::default(); crate::flanken::TASTEN],
            tasten_halt: vec![crate::flanken::Halt::default(); crate::flanken::TASTATUR],
            nativ: Vec::new(),
            nativ_naechste: 1,
            nativ_frei: Vec::new(),
            nativ_vorher: None,
            haupt_glfw,
            sicht: None,
            nativ_gefangen: None,
            ime_flaeche: 0,
            belegung: std::array::from_fn(|i| 97 + i as i64),
            auto_maus: None,
            auto_nativ: Vec::new(), auto_nativ_idx: 0,
            auto_rec_nativ: Vec::new(), auto_rec_bild: 0, auto_rec_versatz: None,
            key_names: HashMap::new(),
        };
        // DHRT_FONT setzt einen TTF als Default-Font (scharfe Schrift in
        // Screenshots statt der pixeligen raylib-Bitmap-Schrift). Basis-Groesse
        // an die Skala gekoppelt, damit Text bei sz*scale knackig bleibt.
        if let Ok(fp) = crate::umgebung::var("DHRT_FONT") {
            if !fp.is_empty() {
                let bake = (32 * scale.max(1)).clamp(32, 256);
                if let Ok(h) = g.load_font_ext(&fp, bake) {
                    let _ = g.set_font(h);
                }
            }
        }
        // Ausweich-Font fuer Umlaute laden, solange kein Default gesetzt wurde.
        // Einmal beim Fensterstart, nicht beim ersten Umlaut: TEXT_WIDTH muss
        // dieselbe Schrift messen, die TEXT spaeter zeichnet -- sonst rechnet
        // ein Layout mit anderen Breiten, als am Ende dastehen.
        if g.active_font < 0 {
            let bake = (32 * scale.max(1)).clamp(32, 256);
            g.ausweich_groesse = bake;
            let chars = zeichensatz();
            for pfad in ausweich_schriften() {
                if !std::path::Path::new(pfad).exists() { continue; }
                let rl = &mut g.rl;
                let thread = &g.thread;
                if let Ok(f) = schrift_laden(rl, thread, pfad, bake, &chars) {
                    unsafe { raylib::ffi::SetTextureFilter(f.texture, 1 /*BILINEAR*/); }
                    let hat = glyph_menge(&f);
                    g.ausweich.push(Ausweich { datei: pfad.to_string(), font: f,
                                               zeichen: chars.chars().map(|c| c as u32).collect(), hat });
                }
                break;
            }
        }
        Ok(g)
    }

    /// Welcher Font zeichnet diesen Text? Der aktive, sonst die eingebaute
    /// Bitmapschrift (-1). Fehlt ihr ein Zeichen, zerlegen Zeichnen und Messen
    /// den Text in Laeufe (`zeichne_text`, `std_breite`): nur das Zeichen kommt
    /// aus der Ausweichschrift. Bis 2026-10-01 ging jeder Text mit einem Zeichen
    /// ueber ASCII GANZ an die Ausweichschrift, bis 2026.27 noch jeder mit
    /// einem Zeichen jenseits von Latin-1 (`„`, `–`, `€`).
    /// Text so, wie er dasteht: rechts nach links geordnet, arabisch
    /// verbunden. Ohne solche Zeichen (oder im rohen Modus) unveraendert.
    pub fn visuell<'a>(&self, s: &'a str) -> std::borrow::Cow<'a, str> {
        if self.richtung_roh.get() || !crate::schreibrichtung::braucht(s) { return std::borrow::Cow::Borrowed(s); }
        std::borrow::Cow::Owned(crate::schreibrichtung::anzeige(s))
    }
    fn visuell_string(&self, s: String) -> String {
        if self.richtung_roh.get() || !crate::schreibrichtung::braucht(&s) { return s; }
        crate::schreibrichtung::anzeige(&s)
    }
    /// Rohen Modus setzen (Text schon geordnet) -> alter Wert.
    pub fn richtung_roh(&self, an: bool) -> bool { self.richtung_roh.replace(an) }

    fn font_fuer(&self, _s: &str) -> i64 {
        if self.active_font >= 0 { self.active_font } else { -1 }
    }

    /// Fuer GEDREHTEN Text (TEXTROT): `DrawTextPro` dreht einen Text als
    /// Ganzes, Laeufe aus zwei Schriften liessen sich nicht sauber
    /// zusammensetzen -- hier wechselt darum weiter der ganze Text, aber erst,
    /// wenn nach dem Ersetzen der Satzzeichen noch ein Zeichen fehlt.
    fn font_fuer_gedreht(&self, s: &str) -> i64 {
        if self.active_font >= 0 { return self.active_font; }
        let s = pixel_ersatz(s);
        if !self.ausweich.is_empty() && s.chars().any(|c| !std_hat(c as u32)) { return FONT_AUSWEICH; }
        -1
    }

    /// Font zu einem Handle -- inklusive des Ausweich-Fonts, den `fonts`
    /// nicht enthaelt. `None` = eingebaute Schrift.
    fn font_von(&self, h: i64) -> Option<&Font> {
        if h == FONT_AUSWEICH { return self.ausweich.first().map(|a| &a.font); }
        if h < 0 || self.font_frei.get(h as usize).copied().unwrap_or(false) { return None; }
        self.fonts.get(h as usize)
    }

    /// Hat der Font mit Handle `h` (LOADFONT-Nummer, -1 eingebaut, -2
    /// Ausweich-Grundschrift) eine Glyphe fuer `c`?
    fn font_hat(&self, h: i64, c: u32) -> bool {
        if h == FONT_AUSWEICH { return self.ausweich.first().map_or(false, |a| a.hat.contains(&c)); }
        if h < 0 { return c < 0x7F || (0xA0..=0xFF).contains(&c); }   // raylibs Bitmapschrift
        self.font_glyphs.get(h as usize).map_or(false, |m| m.contains(&c))
    }

    /// Codepunkte eines Textes vormerken, fuer die weder der gewaehlte Font
    /// noch eine Ausweich-Schrift eine Glyphe hat -- FLIP laedt nach.
    fn glyphen_pruefen(&self, h: i64, s: &str) {
        if s.is_ascii() { return; }
        let s = if h < 0 && h != FONT_AUSWEICH { pixel_ersatz(s) } else { std::borrow::Cow::Borrowed(s) };
        let mut fehlend = self.glyphen_fehlend.borrow_mut();
        // Ein geladener Font mit einer Datei dahinter fragt zuerst seine
        // eigene Datei (FLIP backt nach), erst danach die Ausweich-Schriften.
        let eigene_datei = h >= 0 && self.font_herkunft.get(h as usize).map_or(false, |(p, _, n)| !p.is_empty() && *n > 0);
        for ch in s.chars() {
            let c = ch as u32;
            let farb = farb_emoji(c);
            if c < 0x80 || self.font_hat(h, c) { continue; }
            // Ein Emoji nicht aus der eigenen Datei nachbacken: dort waere
            // es eine Silhouette, die Ausweich-Schrift hat es in Farbe.
            if eigene_datei && !farb && !self.eigen_nie.contains(&(h, c)) {
                self.eigen_fehlt.borrow_mut().entry(h).or_default().insert(c);
                continue;
            }
            if self.glyphen_unmoeglich.contains(&c) { continue; }
            if self.ausweich.iter().any(|a| a.hat.contains(&c)) { continue; }
            fehlend.insert(c);
        }
    }

    /// Textbreite mit Font `h`, Zeichen ohne Glyphe im Font laufen ueber die
    /// Ausweich-Schriften -- dieselbe Aufteilung wie `zeichne_text`, sonst
    /// misst ein Layout etwas anderes, als am Ende dasteht.
    fn breite_mit(&self, h: i64, s: &str, size: f32) -> f32 {
        // Gemessen wird, was dasteht -- geformte Glyphen sind anders breit,
        // und Nullzeichen zeichnet `emit` nicht.
        let s = &*ohne_null(s);
        let s = &*self.visuell(s);
        self.glyphen_pruefen(h, s);
        let basis = self.font_von(h);
        if (s.is_ascii() && !formen_noetig(h, 0, s)) || basis.is_none() {
            return match basis {
                Some(f) => f.measure_text(s, size, self.text_spacing).x,
                None => std_breite(s, size, &self.ausweich),
            };
        }
        let mut breite = 0.0f32;
        let mut erster = true;
        for (fi, lauf) in text_laeufe(h, s, |c| self.font_hat(h, c), &self.ausweich) {
            let f = if fi == 0 { basis.unwrap() } else { &self.ausweich[fi - 1].font };
            if !erster { breite += self.text_spacing; }
            erster = false;
            let geformt = if formen_noetig(h, fi, &lauf) { lauf_pfad(h, fi, &self.ausweich).and_then(|p| breite_geformt(&p, &lauf, size)) } else { None };
            breite += geformt.unwrap_or_else(|| f.measure_text(&lauf, size, self.text_spacing).x);
        }
        breite
    }

    /// Nach dem Bild: fuer vorgemerkte Zeichen ohne Glyphe die passende
    /// Datei (neu) backen -- mit ALLEN bisher gebrauchten Zeichen dieser
    /// Datei, damit nichts verloren geht. Ein Zeichen, das keine Datei
    /// liefert, wandert nach `glyphen_unmoeglich` und bleibt ein `?`.
    fn ausweich_nachladen(&mut self) {
        // Was jetzt nachgeladen wird, misst kuenftig anders: wer Breiten
        // aufhebt (der gesetzte Text der gui), setzt neu (`schrift_stand`).
        if !self.eigen_fehlt.borrow().is_empty() || !self.glyphen_fehlend.borrow().is_empty() { self.schrift_stand += 1; }
        for c in self.eigene_nachbacken() { self.glyphen_fehlend.borrow_mut().insert(c); }
        let fehlend: Vec<u32> = self.glyphen_fehlend.borrow_mut().drain().collect();
        if fehlend.is_empty() { return; }
        let mut je_datei: std::collections::BTreeMap<String, Vec<u32>> = std::collections::BTreeMap::new();
        for c in fehlend {
            if self.glyphen_unmoeglich.contains(&c) { continue; }
            let versucht = &self.glyphen_versucht;
            let datei = ausweich_datei_fuer(c).iter()
                .find(|p| !versucht.contains(&(c, p.to_string())) && std::path::Path::new(p).exists());
            match datei {
                Some(p) => je_datei.entry(p.to_string()).or_default().push(c),
                None => { self.glyphen_unmoeglich.insert(c); }
            }
        }
        for (datei, neue) in je_datei {
            // Nur die Nachlade-Eintraege (ab 1) werden ersetzt; die Grundschrift
            // (0) bleibt, auch wenn dieselbe Datei nachgeladen wird -- sie
            // bekommt dann einen eigenen Eintrag mit den Zusatzzeichen.
            let pos = self.ausweich.iter().enumerate().skip(1).find(|(_, a)| a.datei == datei).map(|(i, _)| i);
            let mut zeichen: std::collections::BTreeSet<u32> = match pos {
                Some(i) => self.ausweich[i].zeichen.clone(),
                None => zeichensatz().chars().filter(|c| c.is_ascii()).map(|c| c as u32).collect(),
            };
            zeichen.extend(neue.iter().copied());
            let text: String = zeichen.iter().filter_map(|&c| char::from_u32(c)).collect();
            let groesse = self.ausweich_groesse;
            let rl = &mut self.rl;
            let thread = &self.thread;
            let f = match schrift_laden(rl, thread, &datei, groesse, &text) {
                Ok(f) => f,
                Err(_) => { for c in neue { self.naechste_datei(c, &datei); } continue; }
            };
            unsafe { raylib::ffi::SetTextureFilter(f.texture, 1 /*BILINEAR*/); }
            let hat = glyph_menge(&f);
            for c in &neue { if !hat.contains(c) { self.naechste_datei(*c, &datei); } }
            let eintrag = Ausweich { datei: datei.clone(), font: f, zeichen, hat };
            match pos {
                Some(i) => self.ausweich[i] = eintrag,
                None => self.ausweich.push(eintrag),
            }
        }
    }

    /// Die Datei hatte das Zeichen nicht: im naechsten Bild die naechste der
    /// Liste -- erst wenn keine mehr bleibt, ist es unmoeglich (ein `?`).
    fn naechste_datei(&mut self, c: u32, datei: &str) {
        self.glyphen_versucht.insert((c, datei.to_string()));
        let versucht = &self.glyphen_versucht;
        let noch = ausweich_datei_fuer(c).iter()
            .any(|p| !versucht.contains(&(c, p.to_string())) && std::path::Path::new(p).exists());
        if noch {
            self.glyphen_fehlend.borrow_mut().insert(c);
        } else {
            self.glyphen_unmoeglich.insert(c);
        }
    }

    /// Fonts, denen Zeichen fehlten, mit diesen Zeichen aus ihrer EIGENEN
    /// Datei neu backen. Liefert die Zeichen, die auch dort nicht stehen --
    /// die fragt danach die Ausweich-Schrift. Das Handle bleibt dasselbe, nur
    /// der Font dahinter wird ersetzt; im selben Bild Gemessenes hatte noch
    /// die alte Breite (wie bei den Ausweich-Schriften: ein Bild lang).
    fn eigene_nachbacken(&mut self) -> Vec<u32> {
        let auftraege: Vec<(i64, std::collections::BTreeSet<u32>)> = self.eigen_fehlt.borrow_mut().drain().collect();
        let mut weiter = Vec::new();
        for (h, neue) in auftraege {
            // Freigegeben (FONT_FREE): nicht wieder laden.
            if self.font_frei.get(h as usize).copied().unwrap_or(true) { continue; }
            let Some((pfad, zeichen, groesse)) = self.font_herkunft.get(h as usize).cloned() else { continue };
            let mut alle: std::collections::BTreeSet<char> = zeichen.chars().collect();
            for &c in &neue { if let Some(ch) = char::from_u32(c) { alle.insert(ch); } }
            let text: String = alle.into_iter().collect();
            let rl = &mut self.rl;
            let thread = &self.thread;
            let f = match schrift_laden(rl, thread, &pfad, groesse, &text) {
                Ok(f) => f,
                Err(_) => {
                    for c in neue { self.eigen_nie.insert((h, c)); weiter.push(c); }
                    continue;
                }
            };
            let hat = glyph_menge(&f);
            let gewonnen = neue.iter().any(|c| hat.contains(c));
            for c in neue {
                if !hat.contains(&c) { self.eigen_nie.insert((h, c)); weiter.push(c); }
            }
            if gewonnen {
                unsafe { raylib::ffi::SetTextureFilter(f.texture, 1 /*BILINEAR*/); }
                self.font_glyphs[h as usize] = hat;
                self.fonts[h as usize] = f;
                self.font_herkunft[h as usize].1 = text;
            }
        }
        weiter
    }

    /// GUI_FONT: die gui zeichnet mit IHRER Schrift, unabhaengig davon, was
    /// das Programm gerade mit SETFONT eingestellt hat. Die VM tauscht dafuer
    /// die aktive Schrift fuer die Dauer eines gui-Befehls aus und stellt sie
    /// danach zurueck. Liefert die vorige (Schrift, Groesse).
    pub fn schrift_tauschen(&mut self, font: i64, groesse: i32) -> (i64, i32) {
        let vorher = (self.active_font, self.text_size);
        self.active_font = font;
        self.text_size = groesse.max(1);
        vorher
    }

    /// Ist `h` ein gueltiges Font-Handle (-1 = Standardschrift)?
    pub fn font_gueltig(&self, h: i64) -> bool { h == -1 || (h >= 0 && (h as usize) < self.fonts.len() && !self.font_frei[h as usize]) }

    /// Ein FONT-Handle, das ein Befehl nur ablegt (GUI_SET_FONT): -1 heisst
    /// keins; freigegeben und nie vergeben melden sich verschieden -- wie
    /// bei SETFONT (bis 2026.54 hiess beides "ungueltig", Bericht 3, D6).
    pub fn font_pruefen(&self, h: i64, fn_: &str) -> Result<(), String> {
        if self.font_gueltig(h) { return Ok(()); }
        if h >= 0 && self.font_frei.get(h as usize) == Some(&true) {
            Err(crate::handle::frei_meldung(fn_, "FONT", h, "FONT_FREE"))
        } else {
            Err(crate::handle::ungueltig(fn_, "FONT", h))
        }
    }

    /// FONT_FREE: die Schrift und ihre Schnitte (FONT_STYLE) freigeben. Still,
    /// auch doppelt. Ist sie die aktive, gilt wieder die eingebaute; eine
    /// gui, die mit ihr zeichnet, bekommt die eingebaute zu sehen.
    pub fn font_free(&mut self, h: i64) -> Result<(), String> {
        if h >= 0 && (h as usize) < self.font_frei.len() && self.font_frei[h as usize] { return Ok(()); }
        let i = griff("FONT_FREE", "FONT", "FONT_FREE", h, &self.font_frei)?;
        // Die Schnitte, die aus ihr geladen wurden, gehoeren ihr.
        let schnitte: Vec<i64> = self.schnitte.iter()
            .filter(|((b, _), (v, _))| *b == h && *v != h).map(|(_, (v, _))| *v).collect();
        self.schnitte.retain(|(b, _), (v, _)| *b != h && *v != h);
        for k in std::iter::once(i).chain(schnitte.into_iter().filter(|v| *v >= 0).map(|v| v as usize)) {
            if self.font_frei[k] { continue; }
            self.font_frei[k] = true;
            self.font_glyphs[k].clear();
            if self.active_font == k as i64 { self.active_font = -1; }
            self.font_bytes.borrow_mut().remove(&(k as i64));
            self.font_abraeumen.push(k);
        }
        Ok(())
    }

    /// Den Platz mit einer genullten Schrift belegen: raylib zeichnet mit ihr
    /// die eingebaute, und ihre Freigabe beim Beenden laeuft ueber leere Felder.
    fn font_abraeumen_jetzt(&mut self, i: usize) {
        let leer: raylib::ffi::Font = unsafe { std::mem::zeroed() };
        let alt = std::mem::replace(&mut self.fonts[i], unsafe { Font::from_raw(leer) });
        drop(alt);
    }

    /// Die Bytes der Schriftdatei hinter einem Handle -- fuer die Masse.
    fn font_daten(&self, h: i64, befehl: &str) -> Result<std::rc::Rc<Vec<u8>>, String> {
        if let Some(d) = self.font_bytes.borrow().get(&h) { return Ok(d.clone()); }
        let pfad = if h >= 0 { self.font_herkunft.get(h as usize).map(|(p, _, _)| p.clone()).unwrap_or_default() } else { String::new() };
        if pfad.is_empty() {
            return Err(format!("{}: Font {} hat keine Schriftdatei (Masse haben nur Fonts, die LOADFONT aus einer TrueType-/OpenType-Datei geladen hat)", befehl, h));
        }
        let (daten, _) = schrift_daten(&pfad).map_err(|e| format!("{}: {}", befehl, e))?;
        let d = std::rc::Rc::new(daten);
        self.font_bytes.borrow_mut().insert(h, d.clone());
        Ok(d)
    }

    /// Massstab wie raylib (stb_truetype `ScaleForPixelHeight`): die Groesse
    /// ist Oberlaenge minus Unterlaenge aus der hhea-Tabelle.
    fn font_massstab(face: &ttf_parser::Face, groesse: f64) -> f64 {
        let h = face.tables().hhea;
        groesse / ((h.ascender as f64) - (h.descender as f64)).max(1.0)
    }

    /// FONT_BASELINE(font, groesse): wie weit unter der Oberkante, an die
    /// TEXT den Text setzt, die Grundlinie liegt (Pixel).
    pub fn font_baseline(&self, h: i64, groesse: f64) -> Result<f64, String> {
        let d = self.font_daten(h, "FONT_BASELINE")?;
        let face = ttf_parser::Face::parse(&d, 0).map_err(|e| format!("FONT_BASELINE: Schrift nicht lesbar: {}", e))?;
        Ok(face.tables().hhea.ascender as f64 * Self::font_massstab(&face, groesse))
    }

    /// FONT_GLYPH_BOX(font, zeichen$, groesse): das Rechteck, das die Glyphe
    /// wirklich bedeckt -- (x, y, breite, hoehe) relativ zu dem Punkt, an den
    /// TEXT(x, y, zeichen$) den Text setzt. Ein Zeichen ohne Umriss (das
    /// Leerzeichen) liefert eine leere Flaeche an der Grundlinie.
    pub fn font_glyph_box(&self, h: i64, zeichen: char, groesse: f64) -> Result<(f64, f64, f64, f64), String> {
        let d = self.font_daten(h, "FONT_GLYPH_BOX")?;
        let face = ttf_parser::Face::parse(&d, 0).map_err(|e| format!("FONT_GLYPH_BOX: Schrift nicht lesbar: {}", e))?;
        let m = Self::font_massstab(&face, groesse);
        let gid = face.glyph_index(zeichen).ok_or_else(|| format!("FONT_GLYPH_BOX: die Schrift hat kein Zeichen '{}' (U+{:04X})", zeichen, zeichen as u32))?;
        let asc = face.tables().hhea.ascender as f64;
        Ok(match face.glyph_bounding_box(gid) {
            Some(b) => (b.x_min as f64 * m, (asc - b.y_max as f64) * m,
                        (b.x_max as f64 - b.x_min as f64) * m, (b.y_max as f64 - b.y_min as f64) * m),
            None => (0.0, asc * m, 0.0, 0.0),
        })
    }

    /// SCREEN nach einem Lazy-Init (oder erneutes SCREEN): das bestehende Fenster
    /// sichtbar machen und auf die gewuenschte Groesse/Titel umstellen, statt ein
    /// zweites raylib-Fenster zu erzeugen (raylib paniced bei Doppel-Init).
    pub fn reconfigure(&mut self, width: i32, height: i32, title: &str, scale: i32) {
        let scale = crate::umgebung::zahl::<i32>("DHRT_SCALE").filter(|&n| n >= 1).unwrap_or(scale);
        self.reconfigure_raw(width, height, title, scale);
    }

    /// Wie `reconfigure`, aber `scale` wird direkt uebernommen (kein DHRT_SCALE-
    /// Override). Gemeinsame Basis fuer SCREEN und SCREEN_NATIVE.
    fn reconfigure_raw(&mut self, width: i32, height: i32, title: &str, scale: i32) {
        self.sichtbar = true;
        self.width = width;
        self.height = height;
        self.scale = scale;
        let win_w = width * scale;
        let win_h = height * scale;
        self.rl.clear_window_state(WindowState::default().set_window_hidden(true));
        self.rl.set_window_size(win_w, win_h);
        self.set_window_title(title);
        // Szene-Render-Target an die neue Groesse anpassen (Post-Processing).
        self.scene_rt = render_ziel(&mut self.rl, &self.thread, win_w as u32, win_h as u32).ok();
    }

    /// SCREEN_NATIVE([titel$]) -- Vollbild in der ECHTEN Aufloesung des aktuellen
    /// Monitors. Anders als `SCREEN(w,h)` + `SET_FULLSCREEN(TRUE)` (das ein kleines
    /// Backbuffer auf den Monitor hochskaliert -> unscharf) rendert die Szene hier
    /// 1:1 in nativen Pixeln: logisches Raster = Monitor-Aufloesung, scene_rt und
    /// Replay-Viewport sind nativ gross. SCREENWIDTH()/HEIGHT() liefern dann die
    /// Monitor-Aufloesung. DHRT_SCALE (Dev-Screenshot-Knopf) wird respektiert:
    /// das logische Raster wird entsprechend geteilt, das Fenster bleibt nativ.
    ///
    /// Wir nutzen BORDERLESS-WINDOWED (randloses Fenster ueber den ganzen Monitor),
    /// nicht exklusives Vollbild (`toggle_fullscreen`): letzteres macht auf manchen
    /// Setups einen unsauberen Video-Mode-Wechsel (GLFW „failed to query video mode",
    /// Hoehe landet z.B. bei 1421 statt 1440). Borderless wechselt KEINEN Video-Modus
    /// und deckt den Monitor exakt nativ ab.
    pub fn screen_native(&mut self, title: &str) {
        let m = get_current_monitor();
        let mw = get_monitor_width(m).max(1);
        let mh = get_monitor_height(m).max(1);
        let scale = crate::umgebung::zahl::<i32>("DHRT_SCALE").filter(|&n| n >= 1).unwrap_or(1);
        let lw = (mw / scale).max(1);
        let lh = (mh / scale).max(1);
        self.reconfigure_raw(lw, lh, title, scale);
        self.rl.toggle_borderless_windowed();
    }

    fn emit(&mut self, mut c: Cmd) {
        // EINE Stelle fuer jeden gezeichneten Text, auch den der gui: raylib
        // nimmt C-Zeichenketten, und ein Nullzeichen darin beendete erst FLIP
        // (`CString::new(..).unwrap()`), weit weg von der Ursache.
        if let Cmd::Text(_, _, t, ..) | Cmd::TextStil(_, _, t, ..) | Cmd::TextRot(_, _, t, ..) = &mut c {
            if t.contains('\0') { t.retain(|z| z != '\0'); }
        }
        // Ist ein Render-Target aktiv (RENDERTARGET_BEGIN), gehen alle Draws in
        // dessen Command-Buffer statt in den aktiven Layer.
        if let Some(rt) = self.active_rt {
            self.render_targets[rt].cmds.push(c);
        } else {
            let a = self.active;
            self.layers[a].cmds.push(c);
        }
    }

    // --- Render-Targets (RENDERTARGET_*) ---
    /// Legt ein neues Render-Target (RenderTexture2D) an -> Handle (Index).
    pub fn rendertarget_new(&mut self, w: i32, h: i32, behalten: bool) -> Result<i64, String> {
        // Vor dem Anlegen: die leere Textur belegt Breite*Hoehe*4 Bytes.
        let (w, h) = Self::check_gentex_dims("RENDERTARGET_NEW", w, h)?;
        let rt = render_ziel(&mut self.rl, &self.thread, w as u32, h as u32)
            .map_err(|e| format!("RENDERTARGET_NEW: {}", e))?;
        self.render_targets.push(RenderTarget::neu(rt, behalten));
        self.rt_eigene.insert(self.render_targets.len() - 1);
        Ok((self.render_targets.len() - 1) as i64)
    }

    /// RENDERTARGET_FREE: still, auch doppelt. Ein Ziel, in das gerade
    /// gezeichnet wird, laesst sich nicht freigeben.
    pub fn rendertarget_free(&mut self, idx: i64) -> Result<(), String> {
        if idx >= 0 && self.rt_frei.contains(&(idx as usize)) { return Ok(()); }
        if idx < 0 || !self.rt_eigene.contains(&(idx as usize)) {
            return Err(crate::handle::ungueltig("RENDERTARGET_FREE", "RENDERTARGET", idx));
        }
        let i = idx as usize;
        if self.active_rt == Some(i) {
            return Err("RENDERTARGET_FREE: in das Ziel wird gerade gezeichnet -- erst RENDERTARGET_END()".into());
        }
        self.rt_frei.insert(i);
        self.render_targets[i].cmds.clear();
        self.rt_abraeumen.push(i);
        Ok(())
    }

    /// Den Platz mit einem genullten Ziel belegen: raylibs Freigabe
    /// ueberspringt es (id 0), und gezeichnet wird nur, wo Befehle anstehen.
    fn rt_abraeumen_jetzt(&mut self, i: usize) {
        let alt = std::mem::replace(&mut self.render_targets[i], RenderTarget::leer());
        drop(alt);
    }

    /// RENDERTARGET_CLEAR(rt [, farbe]): ein behaltenes Target von Hand leeren.
    /// Ohne Farbe transparent -- so wie es ein normales Target jedes Bild tut.
    pub fn rendertarget_clear(&mut self, idx: i64, farbe: Option<i64>) -> Result<(), String> {
        let i = self.check_rt(idx, "RENDERTARGET_CLEAR")?;
        let c = match farbe { Some(v) => col(v), None => Color::new(0, 0, 0, 0) };
        // Als erster Befehl des Puffers -- alles, was in diesem Bild schon
        // hineingezeichnet wurde, soll ja auch weg sein.
        self.render_targets[i].cmds.insert(0, Cmd::Clear(c));
        Ok(())
    }
    /// Ein Render-Ziel des PROGRAMMS: im selben Vorrat liegen die Ziele der
    /// gui (Zoom, native Fenster); deren Nummern gab RENDERTARGET_NEW nie aus.
    /// Bis 2026.54 nahmen BEGIN/DRAW/CLEAR/IMAGE sie an -- das Programm
    /// zeichnete in den Zoom-Puffer der gui (Bericht 2, A6).
    fn check_rt(&self, idx: i64, fn_: &str) -> Result<usize, String> {
        let i = idx as usize;
        if idx < 0 || i >= self.render_targets.len() || !self.rt_eigene.contains(&i) {
            return Err(crate::handle::ungueltig(fn_, "RENDERTARGET", idx));
        }
        if self.rt_frei.contains(&i) {
            return Err(crate::handle::frei_meldung(fn_, "RENDERTARGET", idx, "RENDERTARGET_FREE"));
        }
        Ok(i)
    }
    /// Folgende Draws gehen in das Target, bis RENDERTARGET_END.
    pub fn rendertarget_begin(&mut self, idx: i64) -> Result<(), String> {
        let i = self.check_rt(idx, "RENDERTARGET_BEGIN")?;
        self.active_rt = Some(i);
        self.rt_vom_programm = true;
        // Nur der erste Beginn im Bild zaehlt: ab da steht etwas an.
        if self.render_targets[i].cmds.is_empty() {
            self.rt_begonnen += 1;
            self.render_targets[i].begonnen = self.rt_begonnen;
        }
        Ok(())
    }
    pub fn rendertarget_end(&mut self) -> Result<(), String> {
        self.active_rt = None;
        self.rt_vom_programm = false;
        if std::mem::take(&mut self.rt_selbst) {
            return Err("RENDERTARGET_END: ein RENDERTARGET_DRAW hat das Ziel in sich selbst gezeichnet, das geht nicht -- fuer Schweife und Rueckkopplung ein zweites Ziel dazwischen nehmen".into());
        }
        Ok(())
    }

    /// RENDERTARGET_IMAGE(rt): der Inhalt eines Render-Targets als IMAGE --
    /// was seit RENDERTARGET_BEGIN aufgezeichnet ist, wird dafuer SOFORT
    /// abgespielt, nicht erst beim FLIP.
    ///
    /// Bis 2026.30 gab es keinen Weg von Gezeichnetem zu einem Bild: ein
    /// Diagramm liess sich zeigen, aber nicht in einen PDF-Bericht oder eine
    /// PNG-Datei bringen, ohne den Bildschirm abzufotografieren
    /// (Messdaten-Runde, 2026-10-13).
    pub fn rendertarget_image(&mut self, idx: i64) -> Result<i64, String> {
        let i = self.check_rt(idx, "RENDERTARGET_IMAGE")?;
        if self.active_rt == Some(i) {
            return Err("RENDERTARGET_IMAGE: das Ziel ist noch offen -- erst RENDERTARGET_END".into());
        }
        if !self.render_targets[i].cmds.is_empty() {
            self.ausweich_nachladen();
            let Graphics { rl, thread, textures, fonts, ausweich, font_glyphs, render_targets, cam3d, .. } = self;
            let v = ZielVorrat { textures, fonts, ausweich, font_glyphs, cam: *cam3d };
            // Erst, was dieses Ziel zeigt -- sonst stuende dort das vorige Bild.
            for k in ziel_folge(&[i], |k| render_targets[k].braucht()) {
                ziel_abspielen(rl, thread, render_targets, k, &v, k != i);
            }
        }
        let mut img = self.render_targets[i].rt.texture().load_image()
            .map_err(|e| format!("RENDERTARGET_IMAGE: {}", e))?;
        // Eine RenderTexture steht in OpenGL auf dem Kopf.
        img.flip_vertical();
        self.push_tex_from_image(img)
    }

    // ------------------------------------------------ native Fenster (Weg E)

    /// Ein natives Fenster anlegen (b x h Punkte, an der Bildschirmstelle
    /// x, y) samt Render-Ziel. `None`, wo es keine gibt -- dann bleibt die
    /// gui beim gui-Fenster im Hauptfenster.
    pub fn nativ_anlegen(&mut self, titel: &str, b: i32, h: i32, x: i32, y: i32, aenderbar: bool, rahmen: bool) -> Option<u32> {
        use crate::nativfenster::pixel;
        let (b, h) = (b.max(1), h.max(1));
        let dichte = self.haupt_dichte();
        let mut a11y = None;
        let (f, k) = crate::nativfenster::Fenster::anlegen(self.haupt_glfw as *mut std::ffi::c_void, dichte, titel, b, h, x, y, aenderbar, rahmen,
            None, &mut |os| { a11y = crate::a11y::A11y::neu(os as *mut std::ffi::c_void); })?;
        let rt = match render_ziel(&mut self.rl, &self.thread, pixel(b, k) as u32, pixel(h, k) as u32) {
            Ok(rt) => rt,
            Err(_) => { f.schliessen(self.haupt_glfw as *mut std::ffi::c_void); return None; }
        };
        let mut ziel = RenderTarget::neu(rt, false);
        ziel.mass = k;
        let platz = match self.nativ_frei.pop() {
            Some(i) => { self.render_targets[i] = ziel; i }
            None => { self.render_targets.push(ziel); self.render_targets.len() - 1 }
        };
        let id = self.nativ_naechste;
        self.nativ_naechste += 1;
        let mut p = NativPlatz::neu(id, f, platz, b, h, k);
        p.a11y = a11y;
        self.nativ.push(p);
        Some(id)
    }
    /// Popups als eigene Fenster ueber den Rand der nativen (nicht unter
    /// Wayland, siehe `nativfenster::popups_moeglich`).
    pub fn nativ_popups_moeglich(&self) -> bool { crate::nativfenster::popups_moeglich() }
    /// Ein Popup-Fenster ueber dem Rand der Flaeche `eigner`: es zeigt deren
    /// Ausschnitt (x, y, b, h) -- Punkte in ihren Koordinaten, auch
    /// ausserhalb ihres Fensters. Zeiger und Knoepfe darin gehen an `eigner`.
    pub fn nativ_popup_anlegen(&mut self, eigner: u32, x: i32, y: i32, b: i32, h: i32) -> Option<u32> {
        use crate::nativfenster::pixel;
        let (b, h) = (b.max(1), h.max(1));
        let ep = self.nativ_platz(eigner)?;
        let (k, besitzer, titel) = (ep.k, ep.f.handle() as *mut std::ffi::c_void, format!("{} Popup", ep.f.titel()));
        let (lx, ly) = ep.f.lage();
        let (f, k) = crate::nativfenster::Fenster::anlegen(self.haupt_glfw as *mut std::ffi::c_void, self.haupt_dichte(), &titel, b, h,
            lx + pixel(x, k), ly + pixel(y, k), false, false, Some((besitzer, k)), &mut |_| {})?;
        let rt = match render_ziel(&mut self.rl, &self.thread, pixel(b, k) as u32, pixel(h, k) as u32) {
            Ok(rt) => rt,
            Err(_) => { f.schliessen(self.haupt_glfw as *mut std::ffi::c_void); return None; }
        };
        let mut ziel = RenderTarget::neu(rt, false);
        ziel.mass = k;
        ziel.versatz = (x as f32, y as f32);
        let platz = match self.nativ_frei.pop() {
            Some(i) => { self.render_targets[i] = ziel; i }
            None => { self.render_targets.push(ziel); self.render_targets.len() - 1 }
        };
        let id = self.nativ_naechste;
        self.nativ_naechste += 1;
        let mut p = NativPlatz::neu(id, f, platz, b, h, k);
        p.alias = Some((eigner, x, y));
        self.nativ.push(p);
        Some(id)
    }
    /// Ausschnitt eines Popup-Fensters neu setzen (ein Untermenue wandert,
    /// eine Liste waechst); Lage und Groesse folgen.
    pub fn nativ_popup_setzen(&mut self, id: u32, x: i32, y: i32, b: i32, h: i32) {
        use crate::nativfenster::pixel;
        let Some((eigner, ax, ay)) = self.nativ_platz(id).and_then(|p| p.alias) else { return };
        let Some(lage) = self.nativ_platz(eigner).map(|e| e.f.lage()) else { return };
        let k = self.nativ_platz(id).map(|p| p.k).unwrap_or(1.0);
        self.nativ_groesse(id, b, h, true);
        if let Some(p) = self.nativ_platz_mut(id) {
            let rt = p.rt;
            if (ax, ay) != (x, y) { p.alias = Some((eigner, x, y)); }
            p.f.lage_setzen(lage.0 + pixel(x, k), lage.1 + pixel(y, k));
            self.render_targets[rt].versatz = (x as f32, y as f32);
        }
    }
    /// Wie weit darf ein Popup der Flaeche `id` reichen? Der Arbeitsbereich
    /// ihres Schirms, in Punkten ihrer Koordinaten: (x0, y0, x1, y1).
    pub fn nativ_arbeitsflaeche(&self, id: u32) -> Option<(i32, i32, i32, i32)> {
        let p = self.nativ_platz(id)?;
        let (ax, ay, ab, ah) = p.f.arbeitsflaeche()?;
        let (lx, ly) = p.f.lage();
        let pt = |v: i32| crate::nativfenster::punkte(v as f64, p.k).floor() as i32;
        Some((pt(ax - lx), pt(ay - ly), pt(ax + ab - lx), pt(ay + ah - ly)))
    }
    /// Groesse einer Flaeche in Punkten.
    pub fn nativ_punkte(&self, id: u32) -> Option<(i32, i32)> { self.nativ_platz(id).map(|p| (p.b, p.h)) }
    /// Dichte des Schirms, auf dem das Hauptfenster steht (Bezug fuer den
    /// Massstab der nativen Fenster).
    fn haupt_dichte(&self) -> f32 { self.rl.get_window_scale_dpi().x }
    /// Der Massstab eines nativen Fensters gegen das Hauptfenster
    /// (GUI_WINDOW_NATIVE_SCALE); 1, wenn es keines ist.
    pub fn nativ_massstab(&self, id: u32) -> f32 { self.nativ_platz(id).map(|p| p.k).unwrap_or(1.0) }
    /// Ziel und Fenster auf Groesse (Punkte) und Massstab bringen.
    fn nativ_ziel_neu(&mut self, id: u32, b: i32, h: i32, k: f32, auch_fenster: bool) {
        use crate::nativfenster::pixel;
        let Some(p) = self.nativ_platz(id) else { return };
        let platz = p.rt;
        // Kam die Groesse eben vom System (der Nutzer zieht am Rand), gelten
        // dessen Pixel -- zurueckgerechnet waeren sie um eins daneben, und
        // das Fenster zuckte unter der Hand.
        let (pb, ph) = match p.system_groesse {
            Some((punkte, px)) if punkte == (b, h) && p.k == k => px,
            _ => (pixel(b, k), pixel(h, k)),
        };
        let Ok(rt) = render_ziel(&mut self.rl, &self.thread, pb as u32, ph as u32) else { return };
        let mut ziel = RenderTarget::neu(rt, false);
        ziel.mass = k;
        self.render_targets[platz] = ziel;
        if let Some(p) = self.nativ_platz_mut(id) {
            p.b = b; p.h = h; p.k = k;
            // Erst merken, dann setzen: die Meldung des Systems ueber genau
            // diese Groesse ist dann keine Bedienung (nativ_bild).
            let alt = (p.pb, p.ph);
            p.pb = pb; p.ph = ph;
            if auch_fenster && alt != (pb, ph) { p.f.groesse_setzen(pb, ph); }
        }
    }
    /// Das native Fenster schliessen; sein Render-Ziel wird frei.
    pub fn nativ_schliessen(&mut self, id: u32) {
        let Some(i) = self.nativ.iter().position(|p| p.id == id) else { return };
        let p = self.nativ.remove(i);
        self.render_targets[p.rt].cmds.clear();
        self.nativ_frei.push(p.rt);
        if self.nativ_gefangen == Some(id) { self.nativ_gefangen = None; }
        p.f.schliessen(self.haupt_glfw as *mut std::ffi::c_void);
    }
    fn nativ_platz(&self, id: u32) -> Option<&NativPlatz> { self.nativ.iter().find(|p| p.id == id) }
    pub fn nativ_ids(&self) -> Vec<u32> { self.nativ.iter().map(|p| p.id).collect() }
    fn nativ_platz_mut(&mut self, id: u32) -> Option<&mut NativPlatz> { self.nativ.iter_mut().find(|p| p.id == id) }
    /// Ab jetzt in das Render-Ziel des nativen Fensters zeichnen.
    pub fn nativ_beginnen(&mut self, id: u32) -> bool {
        let Some(rt) = self.nativ_platz(id).map(|p| p.rt) else { return false };
        self.nativ_vorher = Some(self.active_rt);
        self.active_rt = Some(rt);
        true
    }
    pub fn nativ_beenden(&mut self) { self.active_rt = self.nativ_vorher.take().unwrap_or(None); }
    /// Groesse (Punkte) -- vom Programm gesetzt; das Render-Ziel waechst mit.
    pub fn nativ_groesse(&mut self, id: u32, b: i32, h: i32, auch_fenster: bool) {
        let (b, h) = (b.max(1), h.max(1));
        let Some(p) = self.nativ_platz(id) else { return };
        if (p.b, p.h) == (b, h) { return; }
        let k = p.k;
        self.nativ_ziel_neu(id, b, h, k, auch_fenster);
    }
    pub fn nativ_titel(&mut self, id: u32, titel: &str) { if let Some(p) = self.nativ_platz_mut(id) { p.f.titel_setzen(titel); } }
    pub fn nativ_sichtbar(&mut self, id: u32, an: bool) {
        if let Some(p) = self.nativ_platz_mut(id) { if p.sichtbar != an { p.sichtbar = an; p.f.sichtbar(an); } }
    }
    pub fn nativ_fokussieren(&mut self, id: u32) { if let Some(p) = self.nativ_platz(id) { p.f.fokussieren(); } }
    /// Das Hauptfenster als Besitzer setzen oder loesen (modaler Dialog).
    pub fn nativ_besitzer(&mut self, id: u32, an: bool) {
        let haupt = self.haupt_glfw as *mut std::ffi::c_void;
        if let Some(p) = self.nativ_platz_mut(id) {
            if p.besessen != an { p.besessen = an; p.f.besitzer_setzen(haupt, an); }
        }
    }
    /// Lage auf dem Bildschirm (Systempunkte).
    pub fn nativ_lage(&self, id: u32) -> Option<(i32, i32)> { self.nativ_platz(id).map(|p| p.f.lage()) }
    pub fn nativ_lage_setzen(&mut self, id: u32, x: i32, y: i32) { if let Some(p) = self.nativ_platz(id) { p.f.lage_setzen(x, y); } }
    /// Wollte das System das Fenster schliessen (Kreuz)? Einmal je Wunsch.
    pub fn nativ_schliessen_gewuenscht(&mut self, id: u32) -> bool {
        match self.nativ_platz_mut(id) { Some(p) => std::mem::take(&mut p.schliessen), None => false }
    }
    /// Hat der Nutzer das Fenster in der Groesse geaendert? Einmal je Aenderung.
    pub fn nativ_groesse_neu(&mut self, id: u32) -> Option<(i32, i32)> {
        self.nativ_platz_mut(id).and_then(|p| p.groesse_neu.take())
    }
    /// Die Lage des Hauptfensters auf dem Bildschirm (Systempunkte).
    pub fn fenster_lage(&self) -> (i32, i32) { let v = self.rl.get_window_position(); (v.x as i32, v.y as i32) }
    /// Wo steht der Zeiger auf dem Bildschirm (Systempunkte)? Aus der Sicht
    /// der Oberflaeche, die ihn gerade hat: Lage ihres Fensters plus Zeiger
    /// darin. Nicht der Zeiger des Systems -- so folgt ein Zug auch
    /// geschickten Fensternachrichten (Pruefungen), und waehrend eine Taste
    /// haengt, meldet das Fenster mit dem Druck den Zeiger auch ausserhalb.
    pub fn zeiger_bildschirm(&self) -> (i32, i32) {
        let z = self.zeiger_fenster();
        if z != 0 {
            if let Some(p) = self.nativ_platz(z) {
                let (x, y) = p.f.lage();
                return (x + p.e.maus.0.floor() as i32, y + p.e.maus.1.floor() as i32);
            }
        }
        let (x, y) = self.fenster_lage();
        (x + self.rl.get_mouse_x(), y + self.rl.get_mouse_y())
    }
    /// Das Hauptfenster des Systems (HWND unter Windows, sonst 0).
    pub fn haupt_os_handle(&self) -> usize { crate::nativfenster::os_handle(self.haupt_glfw as *mut std::ffi::c_void) }
    /// Alles bis `verformung_beenden` um (cx, cy) verschoben, gedreht
    /// (Grad) und vergroessert zeichnen -- die Animationen der gui.
    pub fn verformung_beginnen(&mut self, cx: i32, cy: i32, dx: f32, dy: f32, ang: f32, sx: f32, sy: f32) {
        let (cx, cy) = self.w2s(cx, cy);
        self.emit(Cmd::Verformung(cx, cy, dx, dy, ang, sx, sy));
    }
    pub fn verformung_beenden(&mut self) { self.emit(Cmd::VerformungEnde); }
    /// Glas: was bis hierher gezeichnet ist, im Rechteck unscharf zeichnen
    /// (gui `unschaerfe`). Radius und Ecke in Punkten.
    /// Schicht mit Deckkraft (0..255) und Farbton (0xRRGGBB, weiss = keiner).
    pub fn schicht_anfang(&mut self, deckkraft: u8, farbton: i64) {
        let c = Color::new(((farbton >> 16) & 0xFF) as u8, ((farbton >> 8) & 0xFF) as u8, (farbton & 0xFF) as u8, deckkraft);
        self.emit(Cmd::SchichtAnfang(c));
    }
    pub fn schicht_ende(&mut self) { self.emit(Cmd::SchichtEnde); }
    pub fn unschaerfe(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, ecke: i32) {
        let (x1, y1) = self.w2s(x, y); let (x2, y2) = self.w2s(x + w - 1, y + h - 1);
        self.emit(Cmd::Unschaerfe(x1, y1, x2, y2, self.ssize(radius), self.ssize(ecke)));
    }
    /// Der Massstab von SCREEN (Systempunkte je Punkt des Programms).
    pub fn haupt_massstab(&self) -> i32 { self.scale.max(1) }
    /// Die gui liest (Some) oder das Programm (None); Some(k) = durch die
    /// Brille der Oberflaeche k.
    pub fn sicht_setzen(&mut self, s: Option<u32>) { self.sicht = s; }
    /// Ueber welcher Oberflaeche steht der Zeiger? (0 = Hauptfenster)
    pub fn zeiger_flaeche(&self) -> u32 {
        let roh = self.zeiger_fenster();
        self.nativ_platz(roh).and_then(|p| p.alias).map(|a| a.0).unwrap_or(roh)
    }
    /// Ueber welchem Fenster steht der Zeiger wirklich -- ein Popup-Fenster
    /// ist hier es selbst, nicht sein Eigner.
    fn zeiger_fenster(&self) -> u32 {
        let drinnen: Vec<(u32, bool)> = self.nativ.iter().map(|p| (p.id, p.e.drinnen && p.sichtbar)).collect();
        crate::nativfenster::zeiger_flaeche(self.nativ_gefangen, &drinnen)
    }
    /// Welche Oberflaeche hat den Tastaturfokus des Systems? (0 = das
    /// Hauptfenster oder keine der nativen)
    pub fn fokus_flaeche(&self) -> u32 {
        self.nativ.iter().find(|p| p.e.fokus).map(|p| p.alias.map(|a| a.0).unwrap_or(p.id)).unwrap_or(0)
    }
    /// Mauslage in der Sicht der gui: Some, wenn sie gerade durch eine
    /// Oberflaeche schaut -- weit draussen, wenn der Zeiger nicht dort ist.
    fn nativ_maus(&self) -> Option<(i64, i64)> {
        let s = self.sicht?;
        let z = self.zeiger_flaeche();
        if s != z { return Some((-100_000, -100_000)); }
        if s == 0 { return None; }
        // Pixel des Fensters -> Punkte der gui (Massstab des Schirms); in
        // einem Popup-Fenster dazu dessen Versatz in der Flaeche.
        use crate::nativfenster::punkte;
        let p = self.nativ_platz(self.zeiger_fenster())?;
        let (vx, vy) = p.alias.map(|a| (a.1 as i64, a.2 as i64)).unwrap_or((0, 0));
        Some((punkte(p.e.maus.0, p.k).floor() as i64 + vx, punkte(p.e.maus.1, p.k).floor() as i64 + vy))
    }
    /// (unten, neu, los) einer Maustaste in der Sicht der gui, wenn sie
    /// durch ein natives Fenster schaut oder der Zeiger nicht in ihrer ist.
    fn nativ_knopf(&self, b: i64) -> Option<(bool, bool, bool)> {
        let s = self.sicht?;
        if b < 0 || b as usize >= crate::nativfenster::MAUSTASTEN { return None; }
        let z = self.zeiger_flaeche();
        if s != z { return Some((false, false, false)); }
        if s == 0 { return None; }
        let p = self.nativ_platz(self.zeiger_fenster())?;
        let k = b as usize;
        let (jetzt, vorher, h) = (p.e.knopf_unten[k], p.knopf_vorher[k], p.knopf_halt[k]);
        Some((jetzt || h.unten, (jetzt && !vorher) || h.neu, (!jetzt && vorher) || h.los))
    }
    /// (unten, neu, los) einer Taste im nativen Fenster mit Fokus -- nur
    /// fuer die gui; das Hauptfenster bekommt dann ohnehin nichts.
    fn nativ_taste(&self, t: usize) -> (bool, bool, bool) {
        if self.sicht.is_none() || t >= crate::nativfenster::TASTATUR { return (false, false, false); }
        let Some(p) = self.nativ.iter().find(|p| p.e.fokus) else { return (false, false, false) };
        let (jetzt, vorher, h) = (p.e.taste_unten[t], p.taste_vorher[t], p.taste_halt[t]);
        (jetzt || h.unten, (jetzt && !vorher) || h.neu, (!jetzt && vorher) || h.los)
    }
    fn nativ_wiederholt(&self, t: usize) -> bool {
        self.sicht.is_some() && self.nativ.iter().any(|p| p.e.fokus && p.e.wiederholt.contains(&t))
    }
    fn nativ_rad(&self) -> Option<(f64, f64)> {
        let s = self.sicht?;
        let z = self.zeiger_flaeche();
        if s != z { return Some((0.0, 0.0)); }
        if s == 0 { return None; }
        self.nativ_platz(self.zeiger_fenster()).map(|p| p.e.rad)
    }
    /// Einmal je Bild, nach EndDrawing: zeigen, Eingang abholen.
    fn nativ_bild(&mut self) {
        let haupt = self.haupt_glfw as *mut std::ffi::c_void;
        let Graphics { nativ, render_targets, auto_recording, auto_rec_nativ, auto_rec_bild, .. } = self;
        for p in nativ.iter_mut() {
            if p.sichtbar {
                let tex = render_targets[p.rt].rt.texture.id;
                p.f.zeigen(haupt, tex, p.pb, p.ph);
            }
            let e = p.f.abholen();
            p.knopf_vorher = p.e.knopf_unten;
            for k in 0..crate::nativfenster::MAUSTASTEN {
                let flanke = e.knopf_unten[k] && !p.knopf_vorher[k];
                p.knopf_halt[k] = crate::flanken::weiter(p.knopf_halt[k], e.knopf_druck[k], e.knopf_los[k], e.knopf_unten[k], flanke);
            }
            p.taste_vorher.copy_from_slice(&p.e.taste_unten);
            for t in 0..crate::nativfenster::TASTATUR {
                if e.taste_druck[t] == 0 && e.taste_los[t] == 0 && !p.taste_halt[t].unten && !p.taste_halt[t].los { continue; }
                let flanke = e.taste_unten[t] && !p.taste_vorher[t];
                p.taste_halt[t] = crate::flanken::weiter(p.taste_halt[t], e.taste_druck[t], e.taste_los[t], e.taste_unten[t], flanke);
            }
            p.zeichen.extend(e.zeichen.iter().copied());
            // AUTOMATION_RECORD: was an diesem Fenster geschah, mitschreiben.
            if *auto_recording {
                for (art, a, b) in crate::nativfenster::ereignisse_von(&p.e, &e) {
                    auto_rec_nativ.push((*auto_rec_bild, format!("{} {} {} {}", p.id, art, a, b)));
                }
            }
            // Pixel des Systems -> Punkte der gui. Die Groesse, die wir eben
            // selbst gesetzt haben, ist keine Bedienung.
            if let Some(g) = e.groesse {
                if g != (p.pb, p.ph) {
                    use crate::nativfenster::punkte;
                    let pt = ((punkte(g.0 as f64, p.k).round() as i32).max(1), (punkte(g.1 as f64, p.k).round() as i32).max(1));
                    p.pb = g.0; p.ph = g.1;
                    p.system_groesse = Some((pt, g));
                    p.groesse_neu = Some(pt);
                }
            }
            if p.f.schliessen_gewuenscht() { p.schliessen = true; }
            p.e = e;
        }
        // Gedrueckt in einem nativen Fenster: der Zeiger gehoert ihm, bis
        // alle Tasten los sind -- auch ohne "drinnen". Ein Druck IST der
        // Beweis, dass der Zeiger dort ist; Windows meldet das Verlassen
        // (WM_MOUSELEAVE) mitunter, bevor der Druck ankommt (gemessen mit
        // geschickten Fensternachrichten: drinnen 1, drinnen 0, dann Druck).
        // Ein Klick ganz zwischen zwei Bildern (knopf_halt) haelt ihn ebenso.
        let aktiv = |p: &NativPlatz| p.e.knopf_unten.iter().any(|&u| u)
            || p.e.knopf_druck.iter().any(|&d| d > 0)
            // Das Bild des Loslassens gehoert noch dem Fenster -- erst darin
            // wird aus Druecken ein Klick.
            || p.e.knopf_los.iter().any(|&l| l > 0)
            || p.knopf_halt.iter().any(|h| h.unten || h.los);
        if let Some(k) = self.nativ_gefangen {
            if !self.nativ_platz(k).map(aktiv).unwrap_or(false) { self.nativ_gefangen = None; }
        }
        if self.nativ_gefangen.is_none() {
            self.nativ_gefangen = self.nativ.iter().find(|p| aktiv(p)).map(|p| p.id);
        }
        // AUTOMATION_RECORD: Bilder zaehlen; den Versatz zu raylibs Zaehler
        // an dessen erster Zeile ablesen -- sie kam in DIESEM Bild an.
        if self.auto_recording {
            if self.auto_rec_versatz.is_none() {
                if let Some(e0) = self.auto_list.as_ref().filter(|l| l.count() > 0).and_then(|l| l.events().first().map(|e| e.frame())) {
                    self.auto_rec_versatz = Some(e0 as i64 - self.auto_rec_bild as i64);
                }
            }
            self.auto_rec_bild += 1;
        }
        // Auf einen Schirm anderer Dichte gezogen (oder das Hauptfenster):
        // neuer Massstab, gleiche Groesse in Punkten. Nicht waehrend eine
        // Taste gedrueckt ist -- das Fenster wuchse unter dem Ziehen.
        let haupt_d = self.haupt_dichte();
        let wechsel: Vec<(u32, i32, i32, f32)> = self.nativ.iter()
            .filter(|p| self.nativ_gefangen != Some(p.id))
            // Ein Popup-Fenster behaelt den Massstab seines Eigners.
            .filter(|p| p.alias.is_none())
            .filter_map(|p| {
                let k = crate::nativfenster::verhaeltnis(p.f.dichte(), haupt_d, crate::nativfenster::massstab_vorgabe());
                ((k - p.k).abs() > 0.005).then_some((p.id, p.b, p.h, k))
            }).collect();
        for (id, b, h, k) in wechsel { self.nativ_ziel_neu(id, b, h, k, true); }
    }

    /// GUI_WINDOW_ZOOM: ab jetzt in die Zoom-Flaeche zeichnen. FALSE, wenn
    /// es keine gibt (dann zeichnet der Aufrufer unvergroessert).
    pub fn zoom_beginnen(&mut self) -> bool {
        let (sw, sh) = (self.screen_width().max(1) as i32, self.screen_height().max(1) as i32);
        let neu = match self.zoom_rt { Some((_, w, h)) => w != sw || h != sh, None => true };
        if neu {
            let rt = match render_ziel(&mut self.rl, &self.thread, sw as u32, sh as u32) { Ok(rt) => rt, Err(_) => return false };
            // Weich vergroessert -- mit dem Vorgabefilter (naechster Punkt)
            // waeren Schrift und Linien bei 150 % treppig.
            unsafe { raylib::ffi::SetTextureFilter(rt.texture, 1 /*BILINEAR*/); }
            match self.zoom_rt {
                Some((i, _, _)) => self.render_targets[i] = RenderTarget::neu(rt, false),
                None => self.render_targets.push(RenderTarget::neu(rt, false)),
            }
            let i = match self.zoom_rt { Some((i, _, _)) => i, None => self.render_targets.len() - 1 };
            self.zoom_rt = Some((i, sw, sh));
        }
        self.zoom_vorher = Some(self.active_rt);
        self.active_rt = self.zoom_rt.map(|z| z.0);
        true
    }
    /// Zurueck zum vorigen Ziel und den Ausschnitt (x, y, b, h) mit Faktor
    /// `z` an (x, y) stempeln.
    /// `clip`: nur dieser Teil des Schirms (GUI_WINDOW_CLIP) -- gesetzt erst
    /// hier, nachdem wieder auf den Schirm gezeichnet wird; davor gingen die
    /// Befehle in die Zwischenflaeche.
    pub fn zoom_beenden(&mut self, x: i32, y: i32, b: i32, h: i32, z: f32, clip: Option<(i32, i32, i32, i32)>) {
        self.active_rt = self.zoom_vorher.take().unwrap_or(None);
        if let Some((i, _, _)) = self.zoom_rt {
            let q = [x as f32, y as f32, b as f32, h as f32];
            let d = [x as f32, y as f32, b as f32 * z, h as f32 * z];
            if let Some((cx, cy, cb, ch)) = clip { self.push_clip(cx, cy, cb, ch); }
            self.emit(Cmd::RtDrawTeil(i, q, d));
            if clip.is_some() { self.pop_clip(); }
        }
    }
    /// Zeichnet das Target (seine Textur) an Position x,y, skaliert + getoent.
    pub fn rendertarget_draw(&mut self, idx: i64, x: i32, y: i32, scale: f64, tint: Option<i64>, flip_v: bool) -> Result<(), String> {
        let i = self.check_rt(idx, "RENDERTARGET_DRAW")?;
        // Sich selbst zeichnen geht nicht. Gemeldet wird es erst beim
        // RENDERTARGET_END: meist ist naemlich genau das vergessen, und dann
        // sagt FLIP, was fehlt.
        if self.active_rt == Some(i) { self.rt_selbst = true; return Ok(()); }
        let (x, y) = self.w2s(x, y);
        let tcol = match tint { Some(c) => col(c), None => Color::WHITE };
        // Wie w2s/ssize: in einem Ziel gilt die Kamera nicht.
        let zoom = if self.active_rt.is_some() { 1.0 } else { self.cam_zoom };
        self.emit(Cmd::RtDraw(i, x, y, (scale * zoom).max(0.0) as f32, tcol, flip_v));
        Ok(())
    }

    // --- Kamera (Modul `camera`) ---
    // World->Screen: sx = int((x - cam_x) * zoom). Bei Identitaet (0,0,1) No-Op.
    //
    // Review-Fund: while RENDERTARGET_BEGIN/END ist aktiv, liefen Draws bisher
    // trotzdem durch w2s()/ssize() -- Inhalt, der IN ein Target gezeichnet
    // wird, bekam so die aktuelle Kamera-Transformation eingebrannt. Wird das
    // Target danach per RENDERTARGET_DRAW auf den Screen gestempelt, ist DAS
    // selbst wiederum ein camera-aware Draw (eigener w2s()/ssize()-Aufruf in
    // rendertarget_draw) -- die Kamera wirkte damit doppelt. Ein Render-Target
    // ist konzeptionell eine eigene, kamera-unabhaengige Leinwand (das Stempeln
    // selbst bleibt camera-aware, weil active_rt dabei bereits None ist) --
    // daher hier gaten: waehrend active_rt gesetzt ist, No-Op/Identitaet.
    fn w2s(&self, x: i32, y: i32) -> (i32, i32) {
        if self.active_rt.is_some() { return (x, y); }
        let px = (x as f64 - self.cam_x + self.shake_x) * self.cam_zoom;
        let py = (y as f64 - self.cam_y + self.shake_y) * self.cam_zoom;
        if self.cam_rotation == 0.0 { return (px as i32, py as i32); }
        let (rx, ry) = self.rotate_around_screen_center(px, py, -self.cam_rotation);
        (rx as i32, ry as i32)
    }
    fn ssize(&self, s: i32) -> i32 {
        if self.active_rt.is_some() { return s.max(0); }
        ((s as f64 * self.cam_zoom) as i32).max(0)
    }
    /// Dreht einen bereits translatierten/gezoomten Screen-Punkt um den
    /// logischen Bildschirm-Mittelpunkt (width/height/2) -- der Punkt genau
    /// im Zentrum bleibt fix, weshalb CAMERA_FOLLOW's "target landet in der
    /// Mitte"-Rechnung auch bei aktiver Rotation unveraendert stimmt.
    fn rotate_around_screen_center(&self, px: f64, py: f64, deg: f64) -> (f64, f64) {
        rotate_point_around(px, py, self.width as f64 / 2.0, self.height as f64 / 2.0, deg)
    }
    pub fn set_camera(&mut self, x: f64, y: f64, zoom: f64) { self.cam_x = x; self.cam_y = y; self.cam_zoom = zoom; }
    pub fn reset_camera(&mut self) { self.cam_x = 0.0; self.cam_y = 0.0; self.cam_zoom = 1.0; self.cam_rotation = 0.0; }
    pub fn set_camera_rotation(&mut self, deg: f64) { self.cam_rotation = deg; }
    pub fn camera_rotation(&self) -> f64 { self.cam_rotation }

    /// CAMERA_SHAKE(staerke, dauer_ms) -- zufaelliger Kamera-Ruckel-Offset
    /// (Welt-Pixel), klingt linear ueber dauer_ms ab. Liegt im selben
    /// World->Screen-Pfad wie CAMERA_SET und wirkt damit auf ALLE 2D-Draws
    /// (bewusst: der ganze Screen wackelt, inkl. HUD -- das ist der Effekt).
    /// staerke=0 stoppt einen laufenden Shake sofort.
    pub fn camera_shake(&mut self, amp: f64, dur_ms: f64) {
        if amp <= 0.0 {
            self.shake_start = None;
            self.shake_x = 0.0;
            self.shake_y = 0.0;
            return;
        }
        self.shake_amp = amp;
        self.shake_dur_ms = dur_ms;
        self.shake_start = Some(crate::spieluhr::jetzt_ms());
        self.update_shake();              // wirkt schon im aktuellen Frame
    }
    /// Pro Frame (flip-Ende) den Offset fuer den naechsten Frame wuerfeln.
    fn update_shake(&mut self) {
        if let Some(start) = self.shake_start {
            let rem = shake_remaining(crate::spieluhr::jetzt_ms() - start, self.shake_dur_ms);
            if rem <= 0.0 {
                self.shake_start = None;
                self.shake_x = 0.0;
                self.shake_y = 0.0;
            } else {
                let a = self.shake_amp * rem;
                self.shake_x = crate::builtins::rng_uniform(-a, a);
                self.shake_y = crate::builtins::rng_uniform(-a, a);
            }
        }
    }
    pub fn camera(&self) -> (f64, f64, f64) { (self.cam_x, self.cam_y, self.cam_zoom) }
    pub fn s2w_x(&self, sx: f64) -> f64 { if self.cam_zoom == 0.0 { sx } else { sx / self.cam_zoom + self.cam_x } }
    pub fn s2w_y(&self, sy: f64) -> f64 { if self.cam_zoom == 0.0 { sy } else { sy / self.cam_zoom + self.cam_y } }
    /// Rotations-bewusste Umkehrung von w2s: braucht BEIDE Screen-Koordinaten
    /// (Rotation mischt x/y), darum eigene _rot-Varianten statt s2w_x/y direkt
    /// zu aendern -- CAMERA_S2W_X(sx) ohne sy bleibt bei Rotation=0 exakt wie
    /// bisher (Abwaertskompatibel fuer alle Scripte ohne CAMERA_SET_ROTATION).
    pub fn s2w_x_rot(&self, sx: f64, sy: f64) -> f64 {
        if self.cam_rotation == 0.0 { return self.s2w_x(sx); }
        let (ux, _) = self.rotate_around_screen_center(sx, sy, self.cam_rotation);
        self.s2w_x(ux)
    }
    pub fn s2w_y_rot(&self, sx: f64, sy: f64) -> f64 {
        if self.cam_rotation == 0.0 { return self.s2w_y(sy); }
        let (_, uy) = self.rotate_around_screen_center(sx, sy, self.cam_rotation);
        self.s2w_y(uy)
    }

    // --- 3D (Modul `g3d`) ---
    #[allow(clippy::too_many_arguments)]
    pub fn set_camera3d(&mut self, px: f32, py: f32, pz: f32,
                        tx: f32, ty: f32, tz: f32, fovy: f32) {
        self.cam3d = Camera3D::perspective(
            Vector3::new(px, py, pz),
            Vector3::new(tx, ty, tz),
            Vector3::new(0.0, 1.0, 0.0),
            fovy);
        // Standard-Perspektive -> etwaige Matrix-Overrides verwerfen.
        self.cam3d_view = None;
        self.cam3d_proj = None;
    }
    /// Orbit-Kamera: blickt aus `radius` Abstand auf das Ziel, gesteuert ueber
    /// `yaw`/`pitch` (Grad). Spart die manuelle Kugelkoordinaten-Trigonometrie.
    /// `fovy <= 0` behaelt die aktuelle Brennweite (sonst 45).
    pub fn camera_orbit(&mut self, tx: f32, ty: f32, tz: f32,
                        radius: f32, yaw_deg: f32, pitch_deg: f32, fovy: f32) {
        // Pitch knapp unter +-90 halten -> kein Gimbal-Flip am Pol.
        let pitch = pitch_deg.clamp(-89.9, 89.9).to_radians();
        let yaw = yaw_deg.to_radians();
        let cp = pitch.cos();
        let px = tx + radius * cp * yaw.sin();
        let py = ty + radius * pitch.sin();
        let pz = tz + radius * cp * yaw.cos();
        let f = if fovy > 0.0 { fovy }
                else if self.cam3d.fovy > 0.0 { self.cam3d.fovy }
                else { 45.0 };
        self.set_camera3d(px, py, pz, tx, ty, tz, f);
    }
    /// Modul m3d: View-Matrix-Override (CAMERA3D_VIEW). `mat` column-major.
    pub fn set_camera3d_view(&mut self, mat: [f32; 16]) { self.cam3d_view = Some(mat); }
    /// Modul m3d: Projektions-Matrix-Override (CAMERA3D_PROJECTION).
    pub fn set_camera3d_projection(&mut self, mat: [f32; 16]) { self.cam3d_proj = Some(mat); }
    /// Kamera per raylib-Controller bewegen (liest Tastatur/Maus). mode:
    /// 1=free, 2=orbital, 3=first_person, 4=third_person (sonst custom/no-op).
    /// cam3d bleibt zwischen Frames erhalten -> CAMERA3D einmal initial setzen,
    /// dann jeden Frame CAMERA3D_UPDATE(mode).
    pub fn camera3d_update(&mut self, mode: i64) {
        use raylib::consts::CameraMode::*;
        let m = match mode {
            1 => CAMERA_FREE,
            2 => CAMERA_ORBITAL,
            3 => CAMERA_FIRST_PERSON,
            4 => CAMERA_THIRD_PERSON,
            _ => CAMERA_CUSTOM,
        };
        self.rl.update_camera(&mut self.cam3d, m);
    }
    /// CAMERA3D_MOVE: die 3D-Kamera vom Programm aus bewegen (vor, rechts,
    /// hoch in Einheiten, auf der Bodenebene) und drehen (gieren nach rechts,
    /// neigen nach oben, in Grad; steiler als 89 Grad wird nicht geneigt).
    /// `zoom` aendert den Abstand zum Ziel (positiv = weiter weg). Gilt ab
    /// der Lage, die CAMERA3D zuletzt gesetzt hat -- wer bewegt, ruft
    /// CAMERA3D nicht in jedem Bild neu.
    #[allow(clippy::too_many_arguments)]
    pub fn camera3d_move(&mut self, vor: f32, rechts: f32, hoch: f32, gieren: f32, neigen: f32, zoom: f32) {
        // raylib: positives rotation.x dreht nach rechts, positives
        // rotation.y neigt nach UNTEN (wie die Maus) -- darum das Minus.
        self.rl.update_camera_pro(&mut self.cam3d, Vector3::new(vor, rechts, hoch), Vector3::new(gieren, -neigen, 0.0), zoom);
    }
    pub fn cam3d_pos(&self) -> (f64, f64, f64) {
        (self.cam3d.position.x as f64, self.cam3d.position.y as f64, self.cam3d.position.z as f64)
    }
    pub fn cam3d_target(&self) -> (f64, f64, f64) {
        (self.cam3d.target.x as f64, self.cam3d.target.y as f64, self.cam3d.target.z as f64)
    }

    fn emit3d(&mut self, c: Cmd3D) { self.cmds3d.push(c); }

    #[allow(clippy::too_many_arguments)]
    pub fn cube(&mut self, x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, col_: i64, wires: bool) {
        let c = col(col_);
        if wires { self.emit3d(Cmd3D::CubeWires(x, y, z, w, h, d, c)); }
        else { self.emit3d(Cmd3D::Cube(x, y, z, w, h, d, c)); }
    }
    pub fn sphere(&mut self, x: f32, y: f32, z: f32, r: f32, col_: i64, wires: bool) {
        let c = col(col_);
        if wires { self.emit3d(Cmd3D::SphereWires(x, y, z, r, c)); }
        else { self.emit3d(Cmd3D::Sphere(x, y, z, r, c)); }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn cylinder(&mut self, x: f32, y: f32, z: f32, rt: f32, rb: f32, h: f32, col_: i64) {
        self.emit3d(Cmd3D::Cylinder(x, y, z, rt, rb, h, col(col_)));
    }
    pub fn plane(&mut self, x: f32, y: f32, z: f32, sx: f32, sz: f32, col_: i64) {
        self.emit3d(Cmd3D::Plane(x, y, z, sx, sz, col(col_)));
    }
    #[allow(clippy::too_many_arguments)]
    pub fn line3d(&mut self, x1: f32, y1: f32, z1: f32, x2: f32, y2: f32, z2: f32, col_: i64) {
        self.emit3d(Cmd3D::Line(x1, y1, z1, x2, y2, z2, col(col_)));
    }
    pub fn point3d(&mut self, x: f32, y: f32, z: f32, col_: i64) {
        self.emit3d(Cmd3D::Point(x, y, z, col(col_)));
    }
    pub fn grid3d(&mut self, slices: i32, spacing: f32) {
        self.emit3d(Cmd3D::Grid(slices.max(0), spacing));
    }

    // --- 3D-Modelle ---
    /// Laedt ein Modell von Datei (OBJ/GLTF/...) -> MODEL-Handle (Index).
    pub fn load_model(&mut self, path: &str) -> Result<i64, String> {
        let resolved = crate::builtins::resolve_asset_path(path);
        // raylib liefert fuer eine fehlende oder unlesbare Datei ein Modell
        // ohne Netz (und ein weisses Material) -- bis 2026.53 kam so Handle 0
        // ohne jede Meldung zurueck, und das Bild blieb leer.
        crate::builtins::datei_da(&resolved, "LOADMODEL")?;
        let m = self.rl.load_model(&self.thread, resolved.as_str())
            .map_err(|e| format!("LOADMODEL: '{}' nicht ladbar: {}", path, e))?;
        // Ohne Eckpunkte (raylibs Ersatz, oder eine OBJ ohne Flaechen) ist es
        // kein Modell.
        let roh: &raylib::ffi::Model = m.as_ref();
        let punkte: i64 = (0..roh.meshCount.max(0) as usize)
            .map(|k| unsafe { (*roh.meshes.add(k)).vertexCount.max(0) as i64 }).sum();
        if punkte == 0 {
            return Err(format!("LOADMODEL: '{}' laesst sich nicht als Modell lesen (gelesen werden OBJ, GLTF/GLB, IQM, VOX und M3D)", path));
        }
        Ok(self.model_neu(m))
    }

    /// Ein neues Modell ablegen -> Handle.
    fn model_neu(&mut self, m: Model) -> i64 {
        self.models.push(m);
        self.model_frei.push(false);
        (self.models.len() - 1) as i64
    }

    /// MODEL_FREE: Netze und Materialfelder des Modells freigeben. Still,
    /// auch doppelt; nur ein Handle, das es nie gab, ist ein Fehler.
    /// Texturen (MODEL_TEXTURE) und Shader (MODEL_LIT) bleiben -- sie
    /// gehoeren dem Bild bzw. dem Licht, nicht dem Modell.
    pub fn model_free(&mut self, idx: i64) -> Result<(), String> {
        if idx < 0 || idx as usize >= self.models.len() {
            return Err(crate::handle::ungueltig("MODEL_FREE", "MODEL", idx));
        }
        let i = idx as usize;
        if self.model_frei[i] { return Ok(()); }
        self.model_frei[i] = true;
        self.normal_mapped.remove(&i);
        if self.cmds3d.is_empty() { self.modell_abraeumen(i); } else { self.model_abraeumen.push(i); }
        Ok(())
    }

    /// Den Speicher eines freigegebenen Modells abgeben. Zurueck bleibt ein
    /// genulltes Modell: ohne Netze zeichnet es nichts, und raylibs
    /// UnloadModel beim Beenden laeuft ueber leere Felder.
    fn modell_abraeumen(&mut self, i: usize) {
        let raw: &mut raylib::ffi::Model = self.models[i].as_mut();
        unsafe {
            raylib::ffi::UnloadModel(*raw);
            *raw = std::mem::zeroed();
        }
    }
    /// Laedt Skelett-Animationen (GLTF/IQM/M3D) aus einer Datei -> ANIM_SET-Index.
    pub fn load_model_anims(&mut self, path: &str) -> Result<i64, String> {
        // Eine Datei, die es nicht gibt, meldet sich als solche -- bis 2026.54
        // hiess es "enthaelt keine Animationen" (Bericht 2, A7).
        let resolved = crate::builtins::resolve_asset_path(path);
        crate::builtins::datei_da(&resolved, "MODEL_LOAD_ANIMS").map_err(|e| e.replace(&resolved, path))?;
        let anims = self.rl.load_model_animations(&self.thread, resolved.as_str())
            .map_err(|_| format!("MODEL_LOAD_ANIMS: '{}' enthaelt keine Animationen", path))?;
        self.model_anims.push(anims);
        self.anims_frei.push(false);
        Ok((self.model_anims.len() - 1) as i64)
    }
    /// MODEL_ANIMS_FREE: die Animationen freigeben (die Handle-Regel). Bis
    /// 2026.54 gab es keinen Freigeber (Bericht 2, A7).
    pub fn model_anims_free(&mut self, set: i64) -> Result<(), String> {
        if set >= 0 && self.anims_frei.get(set as usize) == Some(&true) { return Ok(()); }
        let i = crate::handle::griff_merker("MODEL_ANIMS_FREE", "MODEL_ANIMS", "MODEL_ANIMS_FREE", set, &self.anims_frei)?;
        self.model_anims[i] = Vec::new();
        self.anims_frei[i] = true;
        Ok(())
    }
    fn check_anim(&self, set: i64, idx: i64, fn_: &str) -> Result<(usize, usize), String> {
        let s = crate::handle::griff_merker(fn_, "MODEL_ANIMS", "MODEL_ANIMS_FREE", set, &self.anims_frei)?;
        let cnt = self.model_anims[s].len() as i64;
        if idx < 0 || idx >= cnt {
            return Err(crate::argument::index_ausserhalb(fn_, "Animation", idx, cnt.max(0) as usize));
        }
        Ok((s, idx as usize))
    }
    /// Anzahl Animationen im Set.
    pub fn anim_count(&self, set: i64) -> Result<i64, String> {
        let s = crate::handle::griff_merker("MODEL_ANIM_COUNT", "MODEL_ANIMS", "MODEL_ANIMS_FREE", set, &self.anims_frei)?;
        Ok(self.model_anims[s].len() as i64)
    }
    /// Frame-Anzahl einer Animation.
    pub fn anim_frames(&self, set: i64, idx: i64) -> Result<i64, String> {
        let (s, a) = self.check_anim(set, idx, "MODEL_ANIM_FRAMES")?;
        Ok(self.model_anims[s][a].keyframeCount as i64)
    }
    /// Name einer Animation (leer falls keiner gesetzt).
    pub fn anim_name(&self, set: i64, idx: i64) -> Result<String, String> {
        let (s, a) = self.check_anim(set, idx, "MODEL_ANIM_NAME")?;
        let raw = self.model_anims[s][a].name;
        let bytes: Vec<u8> = raw.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
    /// Setzt das Modell auf Frame `frame` der Animation `anim_idx` aus `set`.
    pub fn model_animate(&mut self, model_idx: i64, set: i64, anim_idx: i64, frame: i32) -> Result<(), String> {
        let mi = self.check_model(model_idx, "MODEL_ANIMATE")?;
        let (s, a) = self.check_anim(set, anim_idx, "MODEL_ANIMATE")?;
        let frames = self.model_anims[s][a].keyframeCount.max(1);
        let f = frame.rem_euclid(frames) as f32;                   // loopt automatisch
        self.rl.update_model_animation(&self.thread, &mut self.models[mi], &self.model_anims[s][a], f);
        Ok(())
    }
    /// Blendet zwischen zwei Animationen desselben Sets (neu in raylib 6.0:
    /// `UpdateModelAnimationEx`). `blend` 0.0 = ganz `anim_a`, 1.0 = ganz
    /// `anim_b`, dazwischen interpoliert -- fuer weiche Uebergaenge (z.B.
    /// Walk->Run) statt hartem Anim-Wechsel.
    #[allow(clippy::too_many_arguments)]
    pub fn model_animate_blend(&mut self, model_idx: i64, set: i64,
                                anim_a: i64, frame_a: i32,
                                anim_b: i64, frame_b: i32, blend: f32) -> Result<(), String> {
        let mi = self.check_model(model_idx, "MODEL_ANIMATE_BLEND")?;
        let (s, ia) = self.check_anim(set, anim_a, "MODEL_ANIMATE_BLEND")?;
        let (_, ib) = self.check_anim(set, anim_b, "MODEL_ANIMATE_BLEND")?;
        let frames_a = self.model_anims[s][ia].keyframeCount.max(1);
        let fa = frame_a.rem_euclid(frames_a) as f32;
        let frames_b = self.model_anims[s][ib].keyframeCount.max(1);
        let fb = frame_b.rem_euclid(frames_b) as f32;
        let blend = blend.clamp(0.0, 1.0);
        self.rl.update_model_animation_ex(&self.thread, &mut self.models[mi],
            &self.model_anims[s][ia], fa, &self.model_anims[s][ib], fb, blend);
        Ok(())
    }
    /// Baut aus einem generierten Mesh ein Modell und gibt das Handle zurueck.
    fn push_model_from_mesh(&mut self, mesh: Mesh, fn_: &str) -> Result<i64, String> {
        // load_model_from_mesh uebernimmt das Mesh (WeakMesh = kein Drop).
        let weak = unsafe { mesh.make_weak() };
        let m = self.rl.load_model_from_mesh(&self.thread, weak)
            .map_err(|e| format!("{}: Mesh-Modell fehlgeschlagen: {}", fn_, e))?;
        Ok(self.model_neu(m))
    }
    // Review-Fund: Segment-Zahlen wurden nur nach UNTEN geklemmt (.max(3)
    // etc.), nie nach oben -- `MESH_SPHERE(1, 100000, 100000)` fordert von
    // raylib/par_shapes ~1e10 Vertices an (Allocator-Abort/Hang), direkt aus
    // gewoehnlichem BASIC-Code heraus. Dimensionen (w/h/d/r/size) wurden
    // GAR NICHT geprueft -- negative/NaN-Werte gingen unveraendert an den
    // C-Generator. Ein Deckel + eine Endlichkeits-/Positiv-Pruefung schliessen
    // beides an einer Stelle.
    const MAX_MESH_SEGMENTS: i32 = 256;
    fn check_mesh_dim(name: &str, label: &str, v: f32) -> Result<(), String> {
        if !v.is_finite() || v <= 0.0 {
            return Err(format!("{}: '{}' muss eine endliche Zahl > 0 sein, erhalten {}", name, label, v));
        }
        Ok(())
    }
    pub fn mesh_cube(&mut self, w: f32, h: f32, d: f32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_CUBE", "w", w)?;
        Self::check_mesh_dim("MESH_CUBE", "h", h)?;
        Self::check_mesh_dim("MESH_CUBE", "d", d)?;
        let mesh = Mesh::gen_mesh_cube(&self.thread, w, h, d);
        self.push_model_from_mesh(mesh, "MESH_CUBE")
    }
    pub fn mesh_sphere(&mut self, r: f32, rings: i32, slices: i32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_SPHERE", "r", r)?;
        let mesh = Mesh::gen_mesh_sphere(&self.thread, r,
            rings.clamp(3, Self::MAX_MESH_SEGMENTS), slices.clamp(3, Self::MAX_MESH_SEGMENTS));
        self.push_model_from_mesh(mesh, "MESH_SPHERE")
    }
    pub fn mesh_cylinder(&mut self, r: f32, h: f32, slices: i32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_CYLINDER", "r", r)?;
        Self::check_mesh_dim("MESH_CYLINDER", "h", h)?;
        let mesh = Mesh::gen_mesh_cylinder(&self.thread, r, h, slices.clamp(3, Self::MAX_MESH_SEGMENTS));
        self.push_model_from_mesh(mesh, "MESH_CYLINDER")
    }
    /// MESH_TORUS(radius, thickness): ein Ring, dessen Rohr in der Mitte
    /// `radius` vom Zentrum entfernt ist und `thickness` dick ist. raylib
    /// nimmt andere Zahlen -- GenMeshTorus(verhaeltnis, groesse) baut einen
    /// Ring mit Radius groesse/2 und Rohr groesse/2 * verhaeltnis (auf
    /// 0.1..1 begrenzt). Bis 2026.52 gingen radius und thickness ungeaendert
    /// hinein: MESH_TORUS(1.0, 0.3) war ein Klumpen von 0.3 statt eines
    /// Rings von 1 (Buch "Kleine Wunder", Kapitel 25).
    pub fn mesh_torus(&mut self, r: f32, dicke: f32, rad_seg: i32, sides: i32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_TORUS", "radius", r)?;
        Self::check_mesh_dim("MESH_TORUS", "thickness", dicke)?;
        let (verhaeltnis, groesse) = torus_fuer_raylib(r, dicke);
        let mesh = Mesh::gen_mesh_torus(&self.thread, verhaeltnis, groesse,
            rad_seg.clamp(3, Self::MAX_MESH_SEGMENTS), sides.clamp(3, Self::MAX_MESH_SEGMENTS));
        self.push_model_from_mesh(mesh, "MESH_TORUS")
    }
    /// MESH_KNOT(radius, thickness): ein Kleeblattknoten, der etwa `radius`
    /// weit reicht. raylibs GenMeshKnot(verhaeltnis, groesse) reicht 0.85
    /// seiner Groesse weit, sein Rohr ist 0.2 * verhaeltnis * groesse dick
    /// und laesst sich nur zwischen einem Zehntel und einem Fuenftel der
    /// Groesse einstellen (verhaeltnis 0.5..1). Bis 2026.52 wie beim Torus
    /// ungeaendert durchgereicht.
    pub fn mesh_knot(&mut self, r: f32, dicke: f32, rad_seg: i32, sides: i32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_KNOT", "radius", r)?;
        Self::check_mesh_dim("MESH_KNOT", "thickness", dicke)?;
        let (verhaeltnis, groesse) = knoten_fuer_raylib(r, dicke);
        let mesh = Mesh::gen_mesh_knot(&self.thread, verhaeltnis, groesse,
            rad_seg.clamp(3, Self::MAX_MESH_SEGMENTS), sides.clamp(3, Self::MAX_MESH_SEGMENTS));
        self.push_model_from_mesh(mesh, "MESH_KNOT")
    }
    pub fn mesh_plane(&mut self, w: f32, l: f32, res_x: i32, res_z: i32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_PLANE", "w", w)?;
        Self::check_mesh_dim("MESH_PLANE", "l", l)?;
        let mesh = Mesh::gen_mesh_plane(&self.thread, w, l,
            res_x.clamp(1, Self::MAX_MESH_SEGMENTS), res_z.clamp(1, Self::MAX_MESH_SEGMENTS));
        self.push_model_from_mesh(mesh, "MESH_PLANE")
    }
    pub fn mesh_cone(&mut self, r: f32, h: f32, slices: i32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_CONE", "r", r)?;
        Self::check_mesh_dim("MESH_CONE", "h", h)?;
        let mesh = Mesh::gen_mesh_cone(&self.thread, r, h, slices.clamp(3, Self::MAX_MESH_SEGMENTS));
        self.push_model_from_mesh(mesh, "MESH_CONE")
    }
    pub fn mesh_hemisphere(&mut self, r: f32, rings: i32, slices: i32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_HEMISPHERE", "r", r)?;
        let mesh = Mesh::gen_mesh_hemisphere(&self.thread, r,
            rings.clamp(3, Self::MAX_MESH_SEGMENTS), slices.clamp(3, Self::MAX_MESH_SEGMENTS));
        self.push_model_from_mesh(mesh, "MESH_HEMISPHERE")
    }
    pub fn mesh_poly(&mut self, sides: i32, r: f32) -> Result<i64, String> {
        Self::check_mesh_dim("MESH_POLY", "r", r)?;
        let mesh = Mesh::gen_mesh_poly(&self.thread, sides.clamp(3, Self::MAX_MESH_SEGMENTS), r);
        self.push_model_from_mesh(mesh, "MESH_POLY")
    }
    /// MESH_CUBICMAP: aus einem Bild ein Gebaeude aus Wuerfeln -- jeder
    /// helle Punkt wird ein Wuerfel der Groesse (b, h, t), jeder dunkle bleibt
    /// frei. So entsteht ein begehbares Labyrinth aus einer kleinen Karte.
    pub fn mesh_cubicmap(&mut self, tex_idx: i64, b: f32, h: f32, t: f32) -> Result<i64, String> {
        if !self.tex_ok(tex_idx) { return Err(self.tex_fehler(tex_idx, "MESH_CUBICMAP")); }
        Self::check_mesh_dim("MESH_CUBICMAP", "breite", b)?;
        Self::check_mesh_dim("MESH_CUBICMAP", "hoehe", h)?;
        Self::check_mesh_dim("MESH_CUBICMAP", "tiefe", t)?;
        let (w, hh) = (self.textures[tex_idx as usize].img.width, self.textures[tex_idx as usize].img.height);
        if (w as i64) * (hh as i64) > 1_000_000 {
            return Err(format!("MESH_CUBICMAP: eine Karte von {}x{} Punkten ist zu gross (hoechstens eine Million)", w, hh));
        }
        let mesh = {
            let img = &self.textures[tex_idx as usize].img;
            Mesh::gen_mesh_cubicmap(&self.thread, img, Vector3::new(b, h, t))
        };
        self.push_model_from_mesh(mesh, "MESH_CUBICMAP")
    }
    /// Terrain-Mesh aus einer (Graustufen-)Image (LOADIMAGE-Handle): Helligkeit
    /// = Hoehe. size = (Breite, Hoehenskalierung, Tiefe) in Welt-Einheiten.
    pub fn mesh_heightmap(&mut self, tex_idx: i64, sx: f32, sy: f32, sz: f32) -> Result<i64, String> {
        let ti = tex_idx as usize;
        if !self.tex_ok(tex_idx) { return Err(self.tex_fehler(tex_idx, "MESH_HEIGHTMAP")); }
        // Mesh aus dem CPU-Image bauen (haelt danach keinen Borrow auf self).
        let mesh = {
            let img = &self.textures[ti].img;
            Mesh::gen_mesh_heightmap(&self.thread, img, Vector3::new(sx, sy, sz))
        };
        self.push_model_from_mesh(mesh, "MESH_HEIGHTMAP")
    }
    fn check_model(&self, idx: i64, fn_: &str) -> Result<usize, String> {
        let i = idx as usize;
        if idx < 0 || i >= self.models.len() {
            return Err(crate::handle::ungueltig(fn_, "MODEL", idx));
        }
        if self.model_frei[i] {
            return Err(crate::handle::frei_meldung(fn_, "MODEL", idx, "MODEL_FREE"));
        }
        Ok(i)
    }
    pub fn draw_model(&mut self, idx: i64, x: f32, y: f32, z: f32, scale: f32, col_: i64) -> Result<(), String> {
        let i = self.check_model(idx, "MODEL")?;
        self.emit3d(Cmd3D::Model(i, x, y, z, scale, col(col_)));
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw_model_ex(&mut self, idx: i64, x: f32, y: f32, z: f32,
                         ax: f32, ay: f32, az: f32, angle: f32, scale: f32, col_: i64) -> Result<(), String> {
        let i = self.check_model(idx, "MODEL_EX")?;
        self.emit3d(Cmd3D::ModelEx(i, x, y, z, ax, ay, az, angle, scale, col(col_)));
        Ok(())
    }
    pub fn draw_model_wires(&mut self, idx: i64, x: f32, y: f32, z: f32, scale: f32, col_: i64) -> Result<(), String> {
        let i = self.check_model(idx, "MODEL_WIRES")?;
        self.emit3d(Cmd3D::ModelWires(i, x, y, z, scale, col(col_)));
        Ok(())
    }
    /// Modul m3d: Modell mit beliebiger Welt-Matrix zeichnen (MODEL_MATRIX).
    /// `mat` ist column-major (OpenGL-Order, wie m3d MAT4 sie liefert).
    pub fn draw_model_matrix(&mut self, idx: i64, mat: Rc<[f32; 16]>, col_: i64) -> Result<(), String> {
        let i = self.check_model(idx, "MODEL_MATRIX")?;
        self.emit3d(Cmd3D::ModelMatrix(i, mat, col(col_)));
        Ok(())
    }
    /// MODEL_MATRIX_WIRES: das Drahtgitter zu MODEL_MATRIX -- MODEL_WIRES
    /// kennt nur Lage und Groesse, ein gedrehter Koerper hatte keinen Umriss.
    /// CUBE_MATRIX_WIRES: die 12 Kanten eines Einheitswuerfels (Mitte im
    /// Ursprung, Kante 1) durch eine Welt-Matrix -- der Umriss eines gedrehten
    /// Klotzes. MODEL_MATRIX_WIRES zeichnet jedes Dreieck, also mit Diagonalen.
    pub fn draw_cube_matrix_wires(&mut self, mat: Rc<[f32; 16]>, col_: i64) {
        self.emit3d(Cmd3D::CubeMatrixWires(mat, col(col_)));
    }
    pub fn draw_model_matrix_wires(&mut self, idx: i64, mat: Rc<[f32; 16]>, col_: i64) -> Result<(), String> {
        let i = self.check_model(idx, "MODEL_MATRIX_WIRES")?;
        self.emit3d(Cmd3D::ModelMatrixWires(i, mat, col(col_)));
        Ok(())
    }
    /// Laedt den Instancing-Shader (einmal). Das `instanceTransform`-Attribut wird
    /// auf SHADER_LOC_MATRIX_MODEL gelegt (raylib bindet dort die Per-Instance-VBO);
    /// view/ambient/lightCount-Locations werden gecacht.
    fn ensure_inst_shader(&mut self) {
        if self.inst_shader.is_some() { return; }
        let mut sh = shader_aus_quelltext(Some(&fuer_ziel_uebersetzen(INST_VS)), Some(&fuer_ziel_uebersetzen(INST_FS)));
        // instanceTransform-Attribut-Location -> SHADER_LOC_MATRIX_MODEL.
        let cname = std::ffi::CString::new("instanceTransform").unwrap();
        let attr = unsafe { raylib::ffi::rlGetLocationAttrib(sh.id, cname.as_ptr()) };
        sh.locs_mut()[raylib::consts::ShaderLocationIndex::SHADER_LOC_MATRIX_MODEL as usize] = attr;
        self.inst_loc_view = sh.get_shader_location("viewPos");
        self.inst_loc_ambient = sh.get_shader_location("ambient");
        self.inst_loc_count = sh.get_shader_location("lightCount");
        self.inst_loc_fog_color = sh.get_shader_location("fogColor");
        self.inst_loc_fog_density = sh.get_shader_location("fogDensity");
        self.inst_shader = Some(sh);
        self.inst_light_locs.clear();   // wird in update_inst_light_uniforms gefuellt
    }
    /// Modul m3d: GPU-Instancing -- dasselbe Modell mit N Welt-Matrizen in EINEM
    /// Draw-Call (raylib DrawMeshInstanced). `mats` column-major (OpenGL-Order).
    /// Eine Farbe fuer alle: die unterste Zeile wird (1,1,1,1), die Farbe
    /// geht als Tint ans Material.
    pub fn draw_model_instanced(&mut self, idx: i64, mut mats: Vec<[f32; 16]>, col_: i64) -> Result<(), String> {
        let i = self.check_model(idx, "MODEL_INSTANCED")?;
        if mats.is_empty() { return Ok(()); }   // nichts zu zeichnen
        for m in mats.iter_mut() { instanz_farbe_setzen(m, 1.0, 1.0, 1.0, 1.0); }
        self.ensure_inst_shader();
        self.emit3d(Cmd3D::ModelInstanced(i, Rc::new(mats), col(col_)));
        Ok(())
    }
    /// Eine Farbe je Instanz -- trotzdem EIN Zeichenaufruf (siehe INST_VS).
    pub fn draw_model_instanced_farben(&mut self, idx: i64, mut mats: Vec<[f32; 16]>, farben: &[i64]) -> Result<(), String> {
        let i = self.check_model(idx, "MODEL_INSTANCED")?;
        if mats.is_empty() { return Ok(()); }
        instanz_farben(&mut mats, farben);
        self.ensure_inst_shader();
        self.emit3d(Cmd3D::ModelInstanced(i, Rc::new(mats), col(0xFF_FFFF)));
        Ok(())
    }
    /// Legt eine via LOADIMAGE geladene Textur als Diffuse-/Albedo-Map an.
    pub fn model_set_texture(&mut self, model_idx: i64, tex_idx: i64) -> Result<(), String> {
        let mi = self.check_model(model_idx, "MODEL_TEXTURE")?;
        let ti = tex_idx as usize;
        if !self.tex_ok(tex_idx) { return Err(self.tex_fehler(tex_idx, "MODEL_TEXTURE")); }
        let mats = self.models[mi].materials_mut();
        if mats.is_empty() {
            return Err("MODEL_TEXTURE: Modell hat kein Material".into());
        }
        mats[0].set_material_texture(
            raylib::consts::MaterialMapIndex::MATERIAL_MAP_ALBEDO,
            &self.textures[ti].tex);
        Ok(())
    }

    /// CAPSULE / CAPSULE_WIRES: Kapsel zwischen zwei Punkten.
    pub fn capsule(&mut self, p: [f32; 6], r: f32, col_: i64, wires: bool) {
        self.emit3d(Cmd3D::Capsule(p, r, col(col_), wires));
    }
    /// CYLINDER_EX: Zylinder (oder Kegel) von Punkt zu Punkt.
    pub fn cylinder_ex(&mut self, p: [f32; 6], r1: f32, r2: f32, col_: i64) {
        self.emit3d(Cmd3D::CylinderEx(p, r1, r2, col(col_)));
    }
    /// CYLINDER_WIRES: wie CYLINDER, nur die Kanten.
    #[allow(clippy::too_many_arguments)]
    pub fn cylinder_wires(&mut self, x: f32, y: f32, z: f32, rt: f32, rb: f32, h: f32, col_: i64) {
        self.emit3d(Cmd3D::CylinderWires(x, y, z, rt, rb, h, col(col_)));
    }
    /// TRIANGLE3D: ein freies Dreieck im Raum.
    pub fn triangle3d(&mut self, p: [f32; 9], col_: i64) {
        self.emit3d(Cmd3D::Triangle3D(p, col(col_)));
    }
    /// CIRCLE3D: Kreislinie flach auf dem Boden.
    pub fn circle3d(&mut self, x: f32, y: f32, z: f32, r: f32, col_: i64) {
        self.emit3d(Cmd3D::Circle3D(x, y, z, r, col(col_)));
    }
    /// BBOX_WIRES: Quader als Kanten zwischen zwei Ecken; die Reihenfolge der
    /// Ecken ist egal.
    pub fn bbox_wires(&mut self, p: [f32; 6], col_: i64) {
        let q = [p[0].min(p[3]), p[1].min(p[4]), p[2].min(p[5]),
                 p[0].max(p[3]), p[1].max(p[4]), p[2].max(p[5])];
        self.emit3d(Cmd3D::BBox(q, col(col_)));
    }
    /// MODEL_BBOX: der Huellquader eines Modells in seinen eigenen
    /// Koordinaten (ohne Lage und Skalierung beim Zeichnen).
    /// MODEL_SAVE: alle Netze des Modells als Wavefront-OBJ (siehe
    /// objschreiber.rs) -- ohne Material, Textur und Animation.
    pub fn model_save(&self, idx: i64, pfad: &str) -> Result<(), String> {
        let i = self.check_model(idx, "MODEL_SAVE")?;
        if !pfad.to_lowercase().ends_with(".obj") {
            return Err(format!("MODEL_SAVE: geschrieben wird Wavefront-OBJ, der Name muss auf .obj enden, nicht '{}'", pfad));
        }
        let m: &raylib::ffi::Model = self.models[i].as_ref();
        let mut netze = Vec::new();
        for k in 0..m.meshCount.max(0) as usize {
            let mesh = unsafe { *m.meshes.add(k) };
            let nv = mesh.vertexCount.max(0) as usize;
            if mesh.vertices.is_null() || nv == 0 { continue; }
            let teil = |p: *mut f32, je: usize| -> Option<Vec<f32>> {
                if p.is_null() { None } else { Some(unsafe { std::slice::from_raw_parts(p, nv * je) }.to_vec()) }
            };
            let indizes = if mesh.indices.is_null() { None } else {
                Some(unsafe { std::slice::from_raw_parts(mesh.indices, mesh.triangleCount.max(0) as usize * 3) }.to_vec())
            };
            netze.push(crate::objschreiber::Netz {
                punkte: teil(mesh.vertices, 3).unwrap_or_default(),
                uv: teil(mesh.texcoords, 2), normalen: teil(mesh.normals, 3), indizes,
            });
        }
        if netze.is_empty() { return Err("MODEL_SAVE: das Modell hat keine Eckpunkte".into()); }
        std::fs::write(pfad, crate::objschreiber::obj_text(&netze))
            .map_err(|e| format!("MODEL_SAVE: '{}': {}", pfad, e))
    }

    pub fn model_bbox(&self, idx: i64) -> Result<[f32; 6], String> {
        use raylib::core::models::RaylibModel;
        let i = self.check_model(idx, "MODEL_BBOX")?;
        let b = self.models[i].get_model_bounding_box();
        Ok([b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z])
    }
    /// BILLBOARD_PART: ein Ausschnitt eines Bildes (Einzelbild eines
    /// Sprite-Blatts) als Billboard.
    #[allow(clippy::too_many_arguments)]
    pub fn billboard_part(&mut self, tex_idx: i64, quelle: [f32; 4], x: f32, y: f32, z: f32,
                          groesse: f32, col_: i64) -> Result<(), String> {
        if !self.tex_ok(tex_idx) { return Err(self.tex_fehler(tex_idx, "BILLBOARD_PART")); }
        if quelle[2] <= 0.0 || quelle[3] <= 0.0 {
            return Err("BILLBOARD_PART: Breite und Hoehe des Ausschnitts muessen groesser als 0 sein".into());
        }
        self.emit3d(Cmd3D::BillboardPart(tex_idx as usize, quelle, x, y, z, groesse, col(col_)));
        Ok(())
    }
    /// BILLBOARD_EX: Billboard mit eigener Breite und Hoehe, um seine Mitte
    /// gedreht (Grad).
    #[allow(clippy::too_many_arguments)]
    pub fn billboard_ex(&mut self, tex_idx: i64, x: f32, y: f32, z: f32, w: f32, h: f32,
                        winkel: f32, col_: i64) -> Result<(), String> {
        if !self.tex_ok(tex_idx) { return Err(self.tex_fehler(tex_idx, "BILLBOARD_EX")); }
        self.emit3d(Cmd3D::BillboardEx(tex_idx as usize, x, y, z, w, h, winkel, col(col_)));
        Ok(())
    }

    /// Billboard: eine Textur (LOADIMAGE-Handle), die im 3D-Raum immer zur
    /// Kamera zeigt -- ideal fuer Baeume/Sprites/Funken in 3D.
    pub fn billboard(&mut self, tex_idx: i64, x: f32, y: f32, z: f32, size: f32, col_: i64) -> Result<(), String> {
        let i = tex_idx as usize;
        if !self.tex_ok(tex_idx) { return Err(self.tex_fehler(tex_idx, "BILLBOARD")); }
        self.emit3d(Cmd3D::Billboard(i, x, y, z, size, col(col_)));
        Ok(())
    }

    // --- Ray-Kollision / Picking (3D) ---
    // Liefern die Distanz vom Ray-Ursprung zum Treffer (Welt-Einheiten) oder
    // -1.0 bei keinem Treffer. Trefferpunkt = ursprung + richtung * distanz.
    #[allow(clippy::too_many_arguments)]
    pub fn ray_hit_box(&self, ox: f32, oy: f32, oz: f32, dx: f32, dy: f32, dz: f32,
                       cx: f32, cy: f32, cz: f32, sx: f32, sy: f32, sz: f32) -> f64 {
        // Normalisiert wie bei Dreieck/Viereck/Kugel: sonst kam die Entfernung
        // in Vielfachen der Richtungslaenge (bis 2026.27: Richtung 2 -> halbe
        // Entfernung), und der naechste Treffer ueber verschiedene RAY_HIT_*
        // liess sich nicht vergleichen.
        let Some(ray) = Self::unit_ray(ox, oy, oz, dx, dy, dz) else { return -1.0; };
        let bb = BoundingBox::new(
            Vector3::new(cx - sx / 2.0, cy - sy / 2.0, cz - sz / 2.0),
            Vector3::new(cx + sx / 2.0, cy + sy / 2.0, cz + sz / 2.0));
        let rc = bb.get_ray_collision_box(ray);
        if rc.hit { rc.distance as f64 } else { -1.0 }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ray_hit_sphere(&self, ox: f32, oy: f32, oz: f32, dx: f32, dy: f32, dz: f32,
                          cx: f32, cy: f32, cz: f32, r: f32) -> f64 {
        // Review-Fund: raylibs GetRayCollisionSphere ist ein reiner
        // Abstand-zur-Gerade-Test (`hit = d >= 0.0`), OHNE zu pruefen, ob der
        // Treffer VOR dem Ursprung liegt -- ein Objekt HINTER der Kamera,
        // das die rueckwaertige Verlaengerung des Mausstrahls kreuzt, liefert
        // `hit=true` mit einer NEGATIVEN `distance`. Der dokumentierte
        // Vertrag ("Distanz oder -1") wird dadurch verletzt: `PICK_SPHERE(...)
        // <> -1` waehlt so ein Objekt hinter der Kamera aus. Ausserdem
        // erwartet die zugrundeliegende Formel eine NORMALISIERTE Richtung --
        // ein unnormalisierter Vektor (aus DH-Code plausibel, z.B. eine
        // Differenz zweier Punkte) liefert nicht nur einen skalierten,
        // sondern einen tatsaechlich FALSCHEN Treffer/Kein-Treffer-Ausschlag.
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len < 1e-6 { return -1.0; }
        let (ndx, ndy, ndz) = (dx / len, dy / len, dz / len);
        let ray = Ray::new(Vector3::new(ox, oy, oz), Vector3::new(ndx, ndy, ndz));
        let rc = get_ray_collision_sphere(ray, Vector3::new(cx, cy, cz), r);
        if rc.hit && rc.distance >= 0.0 { rc.distance as f64 } else { -1.0 }
    }
    /// Strahl aus Ursprung + Richtung mit NORMALISIERTER Richtung. Alle
    /// raylib-Strahl-Tests liefern die Distanz in Vielfachen der Richtungs-
    /// laenge -- nur bei Einheitslaenge ist das Ergebnis eine Weltdistanz.
    /// Eine Nullrichtung gibt es nicht als Strahl -> None.
    fn unit_ray(ox: f32, oy: f32, oz: f32, dx: f32, dy: f32, dz: f32) -> Option<Ray> {
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len < 1e-6 { return None; }
        Some(Ray::new(Vector3::new(ox, oy, oz),
                      Vector3::new(dx / len, dy / len, dz / len)))
    }
    /// Strahl gegen ein einzelnes Dreieck (Moeller-Trumbore). raylib cullt
    /// bewusst NICHT -- ein Treffer von der Rueckseite zaehlt genauso. Punkte
    /// je (x,y,z), Ergebnis Distanz oder -1.
    #[allow(clippy::too_many_arguments)]
    pub fn ray_hit_tri(&self, o: [f32; 3], d: [f32; 3], p: [[f32; 3]; 3]) -> f64 {
        let Some(ray) = Self::unit_ray(o[0], o[1], o[2], d[0], d[1], d[2]) else { return -1.0; };
        let v = |q: [f32; 3]| Vector3::new(q[0], q[1], q[2]);
        let rc = get_ray_collision_triangle(ray, v(p[0]), v(p[1]), v(p[2]));
        if rc.hit { rc.distance as f64 } else { -1.0 }
    }
    /// Strahl gegen ein Viereck (zwei Dreiecke). Die Punkte muessen REIHUM
    /// liegen (p1-p2-p3-p4 im Kreis) -- bei einer Ueberkreuz-Reihenfolge
    /// testet raylib zwei sich ueberlappende Dreiecke und der Treffer fehlt.
    pub fn ray_hit_quad(&self, o: [f32; 3], d: [f32; 3], p: [[f32; 3]; 4]) -> f64 {
        let Some(ray) = Self::unit_ray(o[0], o[1], o[2], d[0], d[1], d[2]) else { return -1.0; };
        let v = |q: [f32; 3]| Vector3::new(q[0], q[1], q[2]);
        let rc = get_ray_collision_quad(ray, v(p[0]), v(p[1]), v(p[2]), v(p[3]));
        if rc.hit { rc.distance as f64 } else { -1.0 }
    }
    /// Mausstrahl durch die aktuelle 3D-Kamera (Fenster-Pixel -> Welt-Ray).
    fn mouse_ray(&self) -> Ray {
        let m = self.rl.get_mouse_position();
        self.rl.get_screen_to_world_ray(m, self.cam3d)
    }
    /// Schnittpunkt des Mausstrahls mit der horizontalen Ebene y = plane_y.
    /// Liefert (welt_x, welt_z, getroffen). Bei (fast) parallelem Strahl oder
    /// Treffer "hinter" der Kamera: Ursprung-xz + getroffen=false.
    pub fn mouse_ground(&self, plane_y: f32) -> (f32, f32, bool) {
        let r = self.mouse_ray();
        let dy = r.direction.y;
        if dy.abs() < 1e-6 {
            return (r.position.x, r.position.z, false);
        }
        let t = (plane_y - r.position.y) / dy;
        if t < 0.0 {
            return (r.position.x, r.position.z, false);
        }
        (r.position.x + t * r.direction.x, r.position.z + t * r.direction.z, true)
    }
    pub fn pick_box(&self, cx: f32, cy: f32, cz: f32, sx: f32, sy: f32, sz: f32) -> f64 {
        let r = self.mouse_ray();
        self.ray_hit_box(r.position.x, r.position.y, r.position.z,
                         r.direction.x, r.direction.y, r.direction.z, cx, cy, cz, sx, sy, sz)
    }
    pub fn pick_sphere(&self, cx: f32, cy: f32, cz: f32, radius: f32) -> f64 {
        let r = self.mouse_ray();
        self.ray_hit_sphere(r.position.x, r.position.y, r.position.z,
                            r.direction.x, r.direction.y, r.direction.z, cx, cy, cz, radius)
    }
    pub fn pick_tri(&self, p: [[f32; 3]; 3]) -> f64 {
        let r = self.mouse_ray();
        self.ray_hit_tri([r.position.x, r.position.y, r.position.z],
                         [r.direction.x, r.direction.y, r.direction.z], p)
    }
    pub fn pick_quad(&self, p: [[f32; 3]; 4]) -> f64 {
        let r = self.mouse_ray();
        self.ray_hit_quad([r.position.x, r.position.y, r.position.z],
                          [r.direction.x, r.direction.y, r.direction.z], p)
    }
    /// 3D-Weltpunkt -> Bildschirm-Pixel (durch die aktuelle 3D-Kamera).
    pub fn world_to_screen(&self, wx: f32, wy: f32, wz: f32) -> (f32, f32) {
        let v = self.rl.get_world_to_screen(Vector3::new(wx, wy, wz), self.cam3d);
        (v.x, v.y)
    }
    /// Strahl-RICHTUNG vom Screen-Punkt durch die 3D-Kamera. Der Ursprung des
    /// Strahls ist die Kameraposition (CAMERA3D_X/Y/Z).
    pub fn screen_ray_dir(&self, sx: f32, sy: f32) -> (f32, f32, f32) {
        let r = self.rl.get_screen_to_world_ray(Vector2::new(sx, sy), self.cam3d);
        (r.direction.x, r.direction.y, r.direction.z)
    }
    /// Raycast gegen ein geladenes Modell (alle Meshes), platziert bei
    /// (px,py,pz) mit uniformer Skalierung `scale`. Liefert die Distanz zum
    /// naechsten Treffer oder -1 bei Verfehlen.
    #[allow(clippy::too_many_arguments)]
    pub fn ray_hit_model(&self, idx: i64, ox: f32, oy: f32, oz: f32, dx: f32, dy: f32, dz: f32,
                         px: f32, py: f32, pz: f32, scale: f32) -> f64 {
        if idx < 0 || idx as usize >= self.models.len() || self.model_frei[idx as usize] { return -1.0; }
        let Some(ray) = Self::unit_ray(ox, oy, oz, dx, dy, dz) else { return -1.0; };
        // Gleiche Transform-Reihenfolge wie DrawModel: erst skalieren, dann verschieben.
        let transform = Matrix::scale(scale, scale, scale) * Matrix::translate(px, py, pz);
        let mut best = -1.0f64;
        for mesh in self.models[idx as usize].meshes() {
            // WeakMesh und Mesh sind beide #[repr(transparent)] ueber ffi::Mesh.
            let m: &Mesh = unsafe { std::mem::transmute::<&WeakMesh, &Mesh>(mesh) };
            let rc = get_ray_collision_model(ray, m, &transform);
            if rc.hit {
                let d = rc.distance as f64;
                if best < 0.0 || d < best { best = d; }
            }
        }
        best
    }
    /// Wie ray_hit_model, aber mit dem Mausstrahl (analog PICK_BOX/PICK_SPHERE).
    pub fn pick_model(&self, idx: i64, px: f32, py: f32, pz: f32, scale: f32) -> f64 {
        let r = self.mouse_ray();
        self.ray_hit_model(idx, r.position.x, r.position.y, r.position.z,
                           r.direction.x, r.direction.y, r.direction.z, px, py, pz, scale)
    }
    /// Pixelfarbe eines geladenen Bildes lesen -> 0xRRGGBB, -1 wenn ungueltig.
    pub fn get_pixel(&mut self, idx: i64, x: i32, y: i32) -> i64 {
        if !self.tex_ok(idx) { return -1; }
        bild_punkt(&mut self.textures[idx as usize].img, x, y, false)
    }

    // --- Beleuchtung (Blinn-Phong via rlights-Shader) ---
    /// Laedt den Lighting-Shader (einmal) und aktiviert die Beleuchtung. Die
    /// Uniform-Locations fuer viewPos/ambient werden gecacht.
    pub fn light_enable(&mut self) {
        if self.light_shader.is_some() { return; }
        let mut sh = shader_aus_quelltext(Some(&fuer_ziel_uebersetzen(LIGHT_VS)), Some(&fuer_ziel_uebersetzen(LIGHT_FS)));
        // matModel fuer fragPosition (Weltkoordinaten) explizit binden.
        let loc_model = sh.get_shader_location("matModel");
        sh.locs_mut()[raylib::consts::ShaderLocationIndex::SHADER_LOC_MATRIX_MODEL as usize] = loc_model;
        self.loc_view = sh.get_shader_location("viewPos");
        self.loc_ambient = sh.get_shader_location("ambient");
        self.loc_fog_color = sh.get_shader_location("fogColor");
        self.loc_fog_density = sh.get_shader_location("fogDensity");
        self.loc_use_normal = sh.get_shader_location("useNormalMap");
        self.loc_metalness = sh.get_shader_location("metalness");
        self.loc_roughness = sh.get_shader_location("roughness");
        self.loc_emissive = sh.get_shader_location("emissive");
        self.loc_env_sky = sh.get_shader_location("envSky");
        self.loc_env_ground = sh.get_shader_location("envGround");
        self.loc_env_intensity = sh.get_shader_location("envIntensity");
        self.loc_use_ibl = sh.get_shader_location("useIBLMaps");
        self.loc_irradiance = sh.get_shader_location("irradianceMap");
        self.loc_prefilter = sh.get_shader_location("prefilterMap");
        self.loc_brdf = sh.get_shader_location("brdfLUT");
        self.light_shader = Some(sh);
    }
    pub fn light_fog(&mut self, col_: i64, density: f64) {
        let v = col_ as u32;
        self.light_fog = [((v >> 16) & 0xFF) as f32 / 255.0, ((v >> 8) & 0xFF) as f32 / 255.0,
                          (v & 0xFF) as f32 / 255.0, 1.0];
        self.light_fog_density = density.max(0.0) as f32;
    }
    fn rgb3(col_: i64) -> [f32; 3] {
        let v = col_ as u32;
        [((v >> 16) & 0xFF) as f32 / 255.0, ((v >> 8) & 0xFF) as f32 / 255.0, (v & 0xFF) as f32 / 255.0]
    }
    /// Analytisches Environment-Lighting (IBL): Sky-/Ground-Farbe + Intensitaet
    /// (0 = aus). Metalle reflektieren die Umgebung, roughness verwischt sie.
    pub fn light_env(&mut self, sky: i64, ground: i64, intensity: f64) {
        self.env_sky = Self::rgb3(sky);
        self.env_ground = Self::rgb3(ground);
        self.env_intensity = intensity.max(0.0) as f32;
    }
    // --- Echtes HDR-Cubemap-IBL (LIGHT_ENV_HDR) ---
    // Port von raylibs `shaders_basic_pbr`-Beispiel: equirect -> Cubemap,
    // Irradiance-Convolution, Prefilter-Mips, BRDF-LUT. Gerendert ueber FBOs +
    // `rlLoadDrawCube`/`rlLoadDrawQuad` (immediate glDrawArrays, kein Render-
    // Batch -> die per rlSetUniformMatrix gesetzten View/Proj-Uniforms bleiben
    // stehen). Wie das Shadow-Mapping rein rlgl-/ffi-basiert.
    //
    // WICHTIG: raylibs `rlLoadTextureCubemap` legt fuer NULL-Daten KEINE Float-
    // Cubemaps an (R32/R16 werden abgelehnt) -> wir nutzen R8G8B8A8 (LDR). Sehr
    // helle Werte (Sonne) clampen; fuer Reflexionen/IBL visuell ausreichend.

    /// Die 6 Cubemap-View-Matrizen (Blick aus dem Zentrum auf jede Achse),
    /// direkt als ffi::Matrix (Copy) fuer rlSetUniformMatrix.
    fn ibl_cube_views() -> [raylib::ffi::Matrix; 6] {
        let o = Vector3::zero();
        [
            Matrix::look_at(o, Vector3::new( 1.0,  0.0,  0.0), Vector3::new(0.0, -1.0,  0.0)).into(),
            Matrix::look_at(o, Vector3::new(-1.0,  0.0,  0.0), Vector3::new(0.0, -1.0,  0.0)).into(),
            Matrix::look_at(o, Vector3::new( 0.0,  1.0,  0.0), Vector3::new(0.0,  0.0,  1.0)).into(),
            Matrix::look_at(o, Vector3::new( 0.0, -1.0,  0.0), Vector3::new(0.0,  0.0, -1.0)).into(),
            Matrix::look_at(o, Vector3::new( 0.0,  0.0,  1.0), Vector3::new(0.0, -1.0,  0.0)).into(),
            Matrix::look_at(o, Vector3::new( 0.0,  0.0, -1.0), Vector3::new(0.0, -1.0,  0.0)).into(),
        ]
    }

    /// 90deg-Projektion fuer die Cubemap-Passes (aspect 1).
    fn ibl_cube_proj() -> raylib::ffi::Matrix {
        let (near, far) = unsafe {
            (raylib::ffi::rlGetCullDistanceNear(), raylib::ffi::rlGetCullDistanceFar())
        };
        Matrix::perspective(90.0_f32.to_radians(), 1.0, near as f32, far as f32).into()
    }

    /// Rendert eine einfache (1-Mip) Cubemap mit `fs` ueber die 6 Faces. Quelle ist
    /// eine 2D-Textur (equirect) oder eine Cubemap (irradiance). Liefert die GL-ID.
    fn ibl_render_cube(&mut self, fs: &str, src_id: u32, src_cubemap: bool, size: i32) -> Result<u32, String> {
        let sh = shader_aus_quelltext(Some(&fuer_ziel_uebersetzen(CUBEMAP_VS)), Some(&fuer_ziel_uebersetzen(fs)));
        let id = sh.id;
        if id == 0 {
            // Der Grund steht dabei, weil er nicht am Aufruf liegt: unser
            // Cubemap-Shader ist Desktop-GLSL (#version 330) und uebersetzt auf
            // WebGL nicht. Ein Programm kann das abfangen (TRY/CATCH) und auf
            // das analytische LIGHT_ENV ausweichen -- die Demo tut genau das.
            return Err("LIGHT_ENV_HDR: Cubemap-Shader nicht ladbar \
                        (auf dieser Grafik-Schnittstelle nicht uebersetzbar, z.B. WebGL)".into());
        }
        let loc_proj = sh.get_shader_location("matProjection");
        let loc_view = sh.get_shader_location("matView");
        let views = Self::ibl_cube_views();
        let proj = Self::ibl_cube_proj();
        let (win_w, win_h) = (self.width * self.scale, self.height * self.scale);
        let cubemap;
        unsafe {
            raylib::ffi::rlDisableBackfaceCulling();
            let rbo = raylib::ffi::rlLoadTextureDepth(size, size, true);   // Renderbuffer
            // R8G8B8A8 (=7): einzige fuer leere Cubemaps unterstuetzte Form.
            cubemap = raylib::ffi::rlLoadTextureCubemap(std::ptr::null(), size, 7, 1);
            let fbo = raylib::ffi::rlLoadFramebuffer();
            // RL_ATTACHMENT_DEPTH=100, RL_ATTACHMENT_RENDERBUFFER=200.
            raylib::ffi::rlFramebufferAttach(fbo, rbo, 100, 200, 0);
            // RL_ATTACHMENT_COLOR_CHANNEL0=0, RL_ATTACHMENT_CUBEMAP_POSITIVE_X=0.
            raylib::ffi::rlFramebufferAttach(fbo, cubemap, 0, 0, 0);
            raylib::ffi::rlEnableShader(id);
            raylib::ffi::rlSetUniformMatrix(loc_proj, proj);
            raylib::ffi::rlActiveTextureSlot(0);
            if src_cubemap { raylib::ffi::rlEnableTextureCubemap(src_id); }
            else { raylib::ffi::rlEnableTexture(src_id); }
            raylib::ffi::rlViewport(0, 0, size, size);
            for i in 0..6 {
                raylib::ffi::rlSetUniformMatrix(loc_view, views[i as usize]);
                raylib::ffi::rlFramebufferAttach(fbo, cubemap, 0, i, 0);   // +X + i
                // rlFramebufferAttach unbindet das FBO (glBindFramebuffer 0) ->
                // pro Face neu binden, sonst landet der Cube auf dem Screen.
                raylib::ffi::rlEnableFramebuffer(fbo);
                raylib::ffi::rlClearScreenBuffers();
                raylib::ffi::rlLoadDrawCube();
            }
            raylib::ffi::rlDisableShader();
            if src_cubemap { raylib::ffi::rlDisableTextureCubemap(); }
            else { raylib::ffi::rlDisableTexture(); }
            raylib::ffi::rlDisableFramebuffer();
            raylib::ffi::rlUnloadFramebuffer(fbo);
            raylib::ffi::rlEnableBackfaceCulling();
            raylib::ffi::rlViewport(0, 0, win_w, win_h);
        }
        Ok(cubemap)
    }

    /// Prefilter-Cubemap: GGX-Importance-Sampling pro Roughness-Mip-Level.
    /// `rlLoadTextureCubemap(.., mips)` legt die Mip-Speicher direkt an (kein
    /// rlGenTextureMipmaps fuer Cubemaps moeglich -> bindet GL_TEXTURE_2D).
    fn ibl_render_prefilter(&mut self, env_cubemap: u32, size: i32) -> Result<u32, String> {
        const MIPS: i32 = 5;
        let sh = shader_aus_quelltext(Some(&fuer_ziel_uebersetzen(CUBEMAP_VS)), Some(&fuer_ziel_uebersetzen(PREFILTER_FS)));
        let id = sh.id;
        if id == 0 { return Err("LIGHT_ENV_HDR: Prefilter-Shader nicht ladbar".into()); }
        let loc_proj = sh.get_shader_location("matProjection");
        let loc_view = sh.get_shader_location("matView");
        let loc_rough = sh.get_shader_location("roughness");
        let views = Self::ibl_cube_views();
        let proj = Self::ibl_cube_proj();
        let (win_w, win_h) = (self.width * self.scale, self.height * self.scale);
        let prefilter;
        // Voller Mip-Chain (128->1 = 8 Level), damit die Cubemap mit
        // LINEAR_MIPMAP_LINEAR *mipmap-complete* ist (sonst sampelt sie komplett
        // schwarz). Prefiltert werden nur die ersten MIPS Roughness-Level
        // (MAX_REFLECTION_LOD im PBR-Shader = MIPS-1); hoehere Mips bleiben leer,
        // werden aber nie gesampelt (max lod = MIPS-1).
        let full_mips = (32 - (size as u32).leading_zeros()) as i32;
        unsafe {
            raylib::ffi::rlDisableBackfaceCulling();
            prefilter = raylib::ffi::rlLoadTextureCubemap(std::ptr::null(), size, 7, full_mips);
            let rbo = raylib::ffi::rlLoadTextureDepth(size, size, true);
            let fbo = raylib::ffi::rlLoadFramebuffer();
            raylib::ffi::rlFramebufferAttach(fbo, rbo, 100, 200, 0);   // DEPTH, RENDERBUFFER
            raylib::ffi::rlEnableShader(id);
            raylib::ffi::rlSetUniformMatrix(loc_proj, proj);
            raylib::ffi::rlActiveTextureSlot(0);
            raylib::ffi::rlEnableTextureCubemap(env_cubemap);
            for mip in 0..MIPS {
                let msize = (size as f32 * 0.5f32.powi(mip)).max(1.0) as i32;
                raylib::ffi::rlViewport(0, 0, msize, msize);
                let roughness = mip as f32 / (MIPS - 1) as f32;
                raylib::ffi::rlSetUniform(
                    loc_rough, &roughness as *const f32 as *const std::os::raw::c_void, 0 /*FLOAT*/, 1);
                for i in 0..6 {
                    raylib::ffi::rlSetUniformMatrix(loc_view, views[i as usize]);
                    raylib::ffi::rlFramebufferAttach(fbo, prefilter, 0, i, mip);
                    raylib::ffi::rlEnableFramebuffer(fbo);
                    raylib::ffi::rlClearScreenBuffers();
                    raylib::ffi::rlLoadDrawCube();
                }
            }
            raylib::ffi::rlDisableShader();
            raylib::ffi::rlDisableTextureCubemap();
            raylib::ffi::rlDisableFramebuffer();
            raylib::ffi::rlUnloadFramebuffer(fbo);
            raylib::ffi::rlEnableBackfaceCulling();
            raylib::ffi::rlViewport(0, 0, win_w, win_h);
        }
        Ok(prefilter)
    }

    /// BRDF-Integrations-LUT (2D, NdotV x roughness) via Fullscreen-Quad.
    fn ibl_render_brdf(&mut self, size: i32) -> Result<u32, String> {
        let sh = shader_aus_quelltext(Some(&fuer_ziel_uebersetzen(BRDF_VS)), Some(&fuer_ziel_uebersetzen(BRDF_FS)));
        let id = sh.id;
        if id == 0 { return Err("LIGHT_ENV_HDR: BRDF-Shader nicht ladbar".into()); }
        let (win_w, win_h) = (self.width * self.scale, self.height * self.scale);
        let brdf;
        unsafe {
            brdf = leere_textur(size, size);
            let fbo = raylib::ffi::rlLoadFramebuffer();
            raylib::ffi::rlFramebufferAttach(fbo, brdf, 0, 100, 0);   // COLOR0, TEXTURE2D
            raylib::ffi::rlEnableFramebuffer(fbo);
            raylib::ffi::rlViewport(0, 0, size, size);
            raylib::ffi::rlEnableShader(id);
            raylib::ffi::rlClearScreenBuffers();
            raylib::ffi::rlLoadDrawQuad();
            raylib::ffi::rlDisableShader();
            raylib::ffi::rlDisableFramebuffer();
            raylib::ffi::rlUnloadFramebuffer(fbo);
            raylib::ffi::rlViewport(0, 0, win_w, win_h);
        }
        Ok(brdf)
    }

    /// Laedt ein `.hdr`-Equirect-Panorama und berechnet die drei IBL-Maps
    /// (Irradiance + Prefilter + BRDF-LUT) einmalig. Aktiviert den Cubemap-IBL-
    /// Pfad im Shader (useIBLMaps=1). `intensity` skaliert den IBL-Beitrag
    /// (= envIntensity; 0 = aus). Idempotent: weitere Aufrufe setzen nur die
    /// Intensitaet (kein Neu-Generieren).
    pub fn light_env_hdr(&mut self, path: &str, intensity: f64) -> Result<(), String> {
        let resolved = crate::builtins::resolve_asset_path(path);
        let path = resolved.as_str();
        if self.light_shader.is_none() { self.light_enable(); }
        self.env_intensity = intensity.max(0.0) as f32;
        if self.use_ibl_maps { return Ok(()); }
        // 1) HDR-Equirect laden. raylib-sys ist OHNE SUPPORT_FILEFORMAT_HDR
        // gebaut -> wir dekodieren das Radiance-RGBE selbst zu RGBA32F und laden
        // es als 2D-Float-Textur (rlLoadTexture unterstuetzt Float mit Daten).
        let (hdr, hw, hh) = load_hdr_rgbe(path)
            .map_err(|e| format!("LIGHT_ENV_HDR: '{}' -- {}", path, e))?;
        let pano_id = unsafe {
            // RL_PIXELFORMAT_UNCOMPRESSED_R32G32B32A32 = 10.
            raylib::ffi::rlLoadTexture(hdr.as_ptr() as *const std::os::raw::c_void, hw, hh, 10, 1)
        };
        if pano_id == 0 { return Err("LIGHT_ENV_HDR: Panorama-Textur fehlgeschlagen".into()); }
        unsafe {
            // Bilineare Filterung + Clamp fuer sauberes equirect-Sampling.
            let tex = raylib::ffi::Texture2D { id: pano_id, width: hw, height: hh, mipmaps: 1, format: 10 };
            raylib::ffi::SetTextureFilter(tex, 1 /*BILINEAR*/);
            raylib::ffi::SetTextureWrap(tex, 1 /*CLAMP*/);
        }
        // Review-Fund: die vier folgenden Schritte erzeugen der Reihe nach
        // GPU-Cubemaps/-Texturen; schlaegt ein SPAETERER Schritt fehl (z.B.
        // Shader-Kompilierung), leakten die bereits erzeugten Texturen der
        // vorherigen Schritte -- nur der Erfolgspfad rief bislang
        // rlUnloadTexture auf. `built` sammelt jede erfolgreich erzeugte
        // Textur-ID (inkl. der Panorama-Textur); im Fehlerfall werden alle
        // hier explizit freigegeben, bevor der Fehler propagiert wird.
        let mut built: Vec<u32> = vec![pano_id];
        let step = |g: &mut Self, built: &mut Vec<u32>| -> Result<(u32, u32, u32, u32), String> {
            // 2) equirect -> Cubemap (512).
            let env = g.ibl_render_cube(EQUIRECT_FS, pano_id, false, 512)?;
            built.push(env);
            // 3) Irradiance-Cubemap (32, diffuse).
            let irradiance = g.ibl_render_cube(IRRADIANCE_FS, env, true, 32)?;
            built.push(irradiance);
            // 4) Prefilter-Cubemap (128 + Roughness-Mips, specular).
            let prefilter = g.ibl_render_prefilter(env, 128)?;
            built.push(prefilter);
            // 5) BRDF-LUT (512, 2D).
            let brdf = g.ibl_render_brdf(512)?;
            built.push(brdf);
            Ok((env, irradiance, prefilter, brdf))
        };
        match step(self, &mut built) {
            Ok((env, irradiance, prefilter, brdf)) => {
                // Equirect freigeben; env-Cubemap fuer die Skybox aufbewahren.
                unsafe { raylib::ffi::rlUnloadTexture(pano_id); }
                self.ibl_env = env;
                self.ibl_irradiance = irradiance;
                self.ibl_prefilter = prefilter;
                self.ibl_brdf = brdf;
                self.use_ibl_maps = true;
                Ok(())
            }
            Err(e) => {
                for id in built { unsafe { raylib::ffi::rlUnloadTexture(id); } }
                Err(e)
            }
        }
    }

    /// Skybox an/aus: zeichnet die env-Cubemap (von LIGHT_ENV_HDR) als 3D-
    /// Hintergrund. Ohne vorheriges LIGHT_ENV_HDR (ibl_env == 0) ein No-Op.
    pub fn skybox(&mut self, on: bool) {
        if on && self.skybox_shader.is_none() {
            let sh = shader_aus_quelltext(Some(&fuer_ziel_uebersetzen(SKYBOX_VS)), Some(&fuer_ziel_uebersetzen(SKYBOX_FS)));
            self.skybox_loc_proj = sh.get_shader_location("matProjection");
            self.skybox_loc_view = sh.get_shader_location("matView");
            self.skybox_loc_ldr = sh.get_shader_location("ldr");
            self.skybox_shader = Some(sh);
        }
        self.skybox_enabled = on;
    }

    /// SKYBOX_IMAGE: eine Cubemap aus einem Bild als Himmel. raylib erkennt
    /// die Anordnung: ein Kreuz (4x3 oder 3x4 Felder) oder ein Streifen
    /// (6x1 oder 1x6, Reihenfolge +X, -X, +Y, -Y, +Z, -Z).
    pub fn skybox_image(&mut self, idx: i64) -> Result<(), String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "SKYBOX_IMAGE")); }
        let (w, h) = (self.textures[idx as usize].img.width, self.textures[idx as usize].img.height);
        let passt = (w * 3 == h * 4) || (w * 4 == h * 3) || (w == h * 6) || (h == w * 6);
        if !passt {
            return Err(format!(
                "SKYBOX_IMAGE: ein Bild von {}x{} ist keine Cubemap -- erwartet ein Kreuz (4:3 oder 3:4) oder einen Streifen aus sechs Feldern (6:1 oder 1:6)",
                w, h));
        }
        let t = self.rl.load_texture_cubemap(&self.thread, &self.textures[idx as usize].img,
                    raylib::consts::CubemapLayout::CUBEMAP_LAYOUT_AUTO_DETECT)
            .map_err(|e| format!("SKYBOX_IMAGE: {}", e))?;
        self.skybox_bild = Some(t);
        self.skybox(true);
        Ok(())
    }

    /// IMAGE_MIPMAPS: verkleinerte Stufen der Textur erzeugen und trilinear
    /// filtern -- eine fein gemusterte Textur flimmert in der Ferne sonst.
    /// Liefert die Zahl der Stufen.
    pub fn image_mipmaps(&mut self, idx: i64) -> Result<i64, String> {
        use raylib::core::texture::RaylibTexture2D;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_MIPMAPS")); }
        let i = idx as usize;
        self.textures[i].tex.gen_texture_mipmaps();
        self.tex_mipmaps.insert(i);
        self.tex_glatt.insert(i);
        self.filter_anwenden(i);
        Ok(self.textures[i].tex.mipmaps as i64)
    }

    /// IMAGE_SET_SMOOTH: beim Vergroessern weich (bilinear, mit Mipmaps
    /// trilinear) oder in scharfen Punkten zeichnen -- ohne Mipmaps anzulegen.
    pub fn image_set_smooth(&mut self, idx: i64, an: bool) -> Result<(), String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_SET_SMOOTH")); }
        let i = idx as usize;
        if an { self.tex_glatt.insert(i); } else { self.tex_glatt.remove(&i); }
        self.filter_anwenden(i);
        Ok(())
    }
    pub fn image_get_smooth(&self, idx: i64) -> Result<bool, String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_GET_SMOOTH")); }
        Ok(self.tex_glatt.contains(&(idx as usize)))
    }

    /// Der Filter einer Textur aus EINER Quelle: geglaettet oder nicht, mit
    /// oder ohne Mipmaps. Wer eine Textur neu anlegt, ruft das danach.
    fn filter_anwenden(&mut self, i: usize) {
        use raylib::core::texture::RaylibTexture2D;
        use raylib::consts::TextureFilter;
        let f = if !self.tex_glatt.contains(&i) { TextureFilter::TEXTURE_FILTER_POINT }
            else if self.tex_mipmaps.contains(&i) { TextureFilter::TEXTURE_FILTER_TRILINEAR }
            else { TextureFilter::TEXTURE_FILTER_BILINEAR };
        self.textures[i].tex.set_texture_filter(&self.thread, f);
    }

    /// WINDOW_RENDER_WIDTH/HEIGHT: die echte Pixelgroesse der Zeichenflaeche
    /// (bei einem HiDPI-Schirm groesser als SCREENWIDTH/SCREENHEIGHT).
    pub fn render_size(&self) -> (i64, i64) {
        (self.rl.get_render_width() as i64, self.rl.get_render_height() as i64)
    }

    /// MOUSE_OFFSET / MOUSE_SCALE: Mauskoordinaten = (roh + Versatz) * Massstab,
    /// fuer Spiele, die in eine kleinere Pixel-Aufloesung zeichnen und sie
    /// vergroessert (mit Rand) zeigen.
    pub fn mouse_offset(&mut self, x: i32, y: i32) {
        self.maus_versatz = (x as f32, y as f32);
        self.rl.set_mouse_offset(Vector2::new(x as f32, y as f32));
    }
    pub fn mouse_scale(&mut self, sx: f32, sy: f32) {
        self.maus_massstab = (sx, sy);
        self.rl.set_mouse_scale(sx, sy);
    }

    /// WINDOW_WAIT_EVENTS(sekunden): FLIP wartet auf eine Eingabe, hoechstens
    /// so lange -- eine Anwendung, die nur auf den Benutzer reagiert, braucht
    /// dann keine Rechenzeit, waehrend nichts passiert. 0 schaltet ab.
    /// raylibs EnableEventWaiting wartet unbegrenzt; die Hoechstdauer kommt
    /// aus einem Faden, der das Fenster mit glfwPostEmptyEvent weckt.
    ///
    /// Wie lange GENAU, entscheidet `leerlauf_frist` je Bild: nach einer
    /// Eingabe laeuft es kurz ohne Warten nach, und die gui kuerzt die Frist
    /// auf das Bild, das sie als naechstes braucht (leerlauf.rs).
    pub fn wait_events(&mut self, sekunden: f64) {
        self.warten_max = if sekunden > 0.0 { sekunden } else { 0.0 };
        if self.warten_max <= 0.0 { crate::leerlauf::frist(0.0); }
    }
    /// WINDOW_WAIT_EVENTS() ohne Argument: die eingestellte Grenze.
    pub fn wait_events_get(&self) -> f64 { self.warten_max }

    /// Die gui sagt vor FLIP, in wie vielen Sekunden sie das naechste Bild
    /// braucht (unendlich = keins).
    pub fn bild_bedarf(&mut self, sekunden: f64) {
        if sekunden < self.bild_bedarf { self.bild_bedarf = sekunden; }
    }

    /// Wie lange das letzte FLIP warten durfte (Sekunden, 0 = gar nicht) --
    /// fuer Pruefungen (WINDOW_IDLE_WAIT).
    pub fn leerlauf_zuletzt(&self) -> f64 { self.leerlauf_frist_zuletzt }

    /// Einmal je Bild, vor dem Zeigen: die Frist fuer das Warten in
    /// PollInputEvents setzen.
    fn leerlauf_frist(&mut self) {
        let bedarf = std::mem::replace(&mut self.bild_bedarf, f64::INFINITY);
        if self.warten_max <= 0.0 { self.leerlauf_frist_zuletzt = 0.0; return; }
        let jetzt = std::time::Instant::now();
        let n = crate::leerlauf::ereignisse();
        if n != self.leerlauf_stand { self.leerlauf_stand = n; self.leerlauf_eingabe = jetzt; }
        let ruhe = jetzt.duration_since(self.leerlauf_eingabe).as_secs_f64();
        // Eine gehaltene Maustaste (Ziehen ueber den Rand rollt weiter, ohne
        // dass sich etwas bewegt), eine laufende Aufnahme oder ein Testlauf
        // mit fester Bildzahl: nicht warten.
        let gehalten = [MouseButton::MOUSE_BUTTON_LEFT, MouseButton::MOUSE_BUTTON_RIGHT, MouseButton::MOUSE_BUTTON_MIDDLE]
            .iter().any(|&k| self.rl.is_mouse_button_down(k))
            || self.nativ.iter().any(|p| p.e.knopf_unten.iter().any(|&k| k));
        let f = if self.auto_playing || self.max_frames.is_some() { 0.0 }
            else { crate::leerlauf::frist_berechnen(self.warten_max, ruhe, bedarf, gehalten) };
        self.leerlauf_frist_zuletzt = f;
        crate::leerlauf::frist(f);
    }

    pub fn light_ambient(&mut self, col_: i64, intensity: f64) {
        let v = col_ as u32;
        let f = intensity as f32;
        self.light_ambient = [
            ((v >> 16) & 0xFF) as f32 / 255.0 * f,
            ((v >> 8) & 0xFF) as f32 / 255.0 * f,
            (v & 0xFF) as f32 / 255.0 * f,
            1.0,
        ];
    }
    /// Fuegt ein Licht hinzu (kind: 0=directional, 1=point) und liefert sein
    /// Handle. Der Shader hat MAX_LIGHTS Plaetze; ein freigegebenes Licht
    /// macht seinen Platz frei. Sind alle belegt, ist das ein Fehler -- bis
    /// 2026.54 lieferte es still -1, und freigegebene Lichter zaehlten weiter
    /// gegen die Grenze (Bericht 3, D3). Bei directional ist (x,y,z) die
    /// Richtung (Ziel), die Position liegt im Ursprung.
    pub fn light_add(&mut self, kind: i64, x: f32, y: f32, z: f32, col_: i64, fn_: &str) -> Result<i64, String> {
        if self.light_shader.is_none() { self.light_enable(); }
        let belegt: Vec<usize> = self.licht_platz.iter().flatten().copied().collect();
        let i = match (0..self.lights.len()).find(|k| !belegt.contains(k)) {
            Some(k) => k,
            None if self.lights.len() < MAX_LIGHTS => self.lights.len(),
            None => return Err(format!(
                "{}: mehr als {} Lichter gleichzeitig gibt es nicht -- erst eines mit LIGHT_FREE freigeben", fn_, MAX_LIGHTS)),
        };
        let v = col_ as u32;
        let color = [((v >> 16) & 0xFF) as f32 / 255.0, ((v >> 8) & 0xFF) as f32 / 255.0,
                     (v & 0xFF) as f32 / 255.0, 1.0];
        let (pos, target) = if kind == 0 {
            ([0.0, 0.0, 0.0], [x, y, z])   // directional: Richtung = target
        } else {
            ([x, y, z], [0.0, 0.0, 0.0])   // point: Position
        };
        let sh = self.light_shader.as_mut().unwrap();
        let ld = LightData {
            enabled: true, kind: kind as i32, pos, target, color,
            loc_enabled: sh.get_shader_location(&format!("lights[{}].enabled", i)),
            loc_type:    sh.get_shader_location(&format!("lights[{}].type", i)),
            loc_pos:     sh.get_shader_location(&format!("lights[{}].position", i)),
            loc_target:  sh.get_shader_location(&format!("lights[{}].target", i)),
            loc_color:   sh.get_shader_location(&format!("lights[{}].color", i)),
        };
        if i < self.lights.len() { self.lights[i] = ld; } else { self.lights.push(ld); }
        self.light_frei.push(false);
        self.licht_platz.push(Some(i));
        Ok((self.licht_platz.len() - 1) as i64)
    }
    /// LIGHT_FREE: das Licht geht aus und sein Platz bleibt frei (die
    /// Handle-Regel: doppelt still, nie vergeben ein Fehler). Bis 2026.54 gab
    /// es keinen Freigeber (Bericht 2, A7).
    pub fn light_free(&mut self, idx: i64) -> Result<(), String> {
        if idx >= 0 && self.light_frei.get(idx as usize) == Some(&true) { return Ok(()); }
        let i = crate::handle::griff_merker("LIGHT_FREE", "LIGHT", "LIGHT_FREE", idx, &self.light_frei)?;
        if let Some(p) = self.licht_platz[i].take() { self.lights[p].enabled = false; }
        self.light_frei[i] = true;
        Ok(())
    }
    fn licht(&mut self, idx: i64, fn_: &str) -> Result<&mut LightData, String> {
        let i = crate::handle::griff_merker(fn_, "LIGHT", "LIGHT_FREE", idx, &self.light_frei)?;
        let p = self.licht_platz[i].ok_or_else(|| crate::handle::frei_meldung(fn_, "LIGHT", idx, "LIGHT_FREE"))?;
        Ok(&mut self.lights[p])
    }
    pub fn light_set_pos(&mut self, idx: i64, x: f32, y: f32, z: f32) -> Result<(), String> {
        let l = self.licht(idx, "LIGHT_SET_POS")?;
        if l.kind == 0 { l.target = [x, y, z]; } else { l.pos = [x, y, z]; }
        Ok(())
    }
    pub fn light_set_color(&mut self, idx: i64, col_: i64) -> Result<(), String> {
        let v = col_ as u32;
        let l = self.licht(idx, "LIGHT_SET_COLOR")?;
        l.color = [((v >> 16) & 0xFF) as f32 / 255.0, ((v >> 8) & 0xFF) as f32 / 255.0, (v & 0xFF) as f32 / 255.0, 1.0];
        Ok(())
    }
    pub fn light_set_enabled(&mut self, idx: i64, on: bool) -> Result<(), String> {
        let l = self.licht(idx, "LIGHT_SET_ENABLED")?;
        l.enabled = on;
        Ok(())
    }
    /// Haengt den Lighting-Shader an alle Materialien eines Modells.
    /// Tangenten werden NICHT hier erzeugt -- raylibs `GenMeshTangents` setzt ein
    /// nicht-indiziertes Mesh voraus und warnt sonst ("vertexCount expected to be
    /// a multiple of 3"). Tangenten braucht nur Normal-Mapping, daher erzeugt sie
    /// `MODEL_TEXTURE_NORMAL` (model_set_normal) erst bei Bedarf.
    pub fn model_lit(&mut self, model_idx: i64) -> Result<(), String> {
        if self.light_shader.is_none() {
            return Err("MODEL_LIT: zuerst LIGHT_ENABLE() / ein Licht hinzufuegen".into());
        }
        let mi = self.check_model(model_idx, "MODEL_LIT")?;
        let sh_ffi = *self.light_shader.as_ref().unwrap().as_ref();   // ffi::Shader (Copy)
        for mat in self.models[mi].materials_mut() {
            mat.as_mut().shader = sh_ffi;
        }
        Ok(())
    }
    /// Legt eine via LOADIMAGE geladene Textur als Normal-Map (MATERIAL_MAP_NORMAL).
    /// Aktiviert useNormalMap fuer dieses Modell.
    pub fn model_set_normal(&mut self, model_idx: i64, tex_idx: i64) -> Result<(), String> {
        let mi = self.check_model(model_idx, "MODEL_TEXTURE_NORMAL")?;
        let ti = tex_idx as usize;
        if !self.tex_ok(tex_idx) { return Err(self.tex_fehler(tex_idx, "MODEL_TEXTURE_NORMAL")); }
        // Tangenten erzeugen (TBN-Basis fuer Normal-Mapping). Nur hier noetig --
        // nicht pauschal in MODEL_LIT, das spart die raylib-"vertexCount"-Warnung
        // fuer indizierte Meshes (Plane/Cube/...) ohne Normal-Map.
        for m in self.models[mi].meshes_mut() {
            m.gen_mesh_tangents(&self.thread);
        }
        for mat in self.models[mi].materials_mut() {
            mat.set_material_texture(raylib::consts::MaterialMapIndex::MATERIAL_MAP_NORMAL, &self.textures[ti].tex);
        }
        self.normal_mapped.insert(mi);
        Ok(())
    }
    /// Setzt die PBR-Materialparameter eines Modells (metalness/roughness 0..1).
    pub fn model_pbr(&mut self, model_idx: i64, metalness: f64, roughness: f64) -> Result<(), String> {
        let mi = self.check_model(model_idx, "MODEL_PBR")?;
        self.pbr_params.insert(mi, (metalness.clamp(0.0, 1.0) as f32, roughness.clamp(0.0, 1.0) as f32));
        Ok(())
    }
    /// Setzt Eigenleuchten eines Modells (Farbe 0xRRGGBB + Staerke; 0 = aus).
    /// Wirkt auf MODEL_LIT-Modelle; mit Bloom-POSTFX entsteht echter Glow.
    pub fn model_emissive(&mut self, model_idx: i64, color: i64, strength: f64) -> Result<(), String> {
        let mi = self.check_model(model_idx, "MODEL_EMISSIVE")?;
        let r = ((color >> 16) & 0xFF) as f32 / 255.0;
        let g = ((color >> 8) & 0xFF) as f32 / 255.0;
        let b = (color & 0xFF) as f32 / 255.0;
        self.emissive.insert(mi, (r, g, b, strength.max(0.0) as f32));
        Ok(())
    }
    /// Setzt pro Frame viewPos + ambient + alle Licht-Uniforms. Wird in flip()
    /// vor dem 3D-Pass gerufen, solange Beleuchtung aktiv ist.
    fn update_light_uniforms(&mut self) {
        if self.light_shader.is_none() { return; }
        let view = [self.cam3d.position.x, self.cam3d.position.y, self.cam3d.position.z];
        let ambient = self.light_ambient;
        let loc_view = self.loc_view;
        let loc_ambient = self.loc_ambient;
        let (fog_color, fog_density) = (self.light_fog, self.light_fog_density);
        let (loc_fog_color, loc_fog_density) = (self.loc_fog_color, self.loc_fog_density);
        let (env_sky, env_ground, env_int) = (self.env_sky, self.env_ground, self.env_intensity);
        let (loc_esky, loc_eground, loc_eint) = (self.loc_env_sky, self.loc_env_ground, self.loc_env_intensity);
        // HDR-Cubemap-IBL: useIBLMaps-Gate + Sampler-Unit-Locs (Binden in render_scene).
        let use_ibl = self.use_ibl_maps;
        let (loc_use_ibl, loc_irr, loc_pre, loc_brdf) =
            (self.loc_use_ibl, self.loc_irradiance, self.loc_prefilter, self.loc_brdf);
        // Licht-Daten lokal kopieren (Borrow-Trennung zum Shader).
        let lights: Vec<(i32,i32,i32,i32,i32, i32, i32, [f32;3], [f32;3], [f32;4])> =
            self.lights.iter().map(|l| (
                l.loc_enabled, l.loc_type, l.loc_pos, l.loc_target, l.loc_color,
                if l.enabled {1} else {0}, l.kind, l.pos, l.target, l.color)).collect();
        let sh = self.light_shader.as_mut().unwrap();
        if loc_view >= 0 { sh.set_shader_value(loc_view, view); }
        if loc_ambient >= 0 { sh.set_shader_value(loc_ambient, ambient); }
        if loc_fog_color >= 0 { sh.set_shader_value(loc_fog_color, fog_color); }
        if loc_fog_density >= 0 { sh.set_shader_value(loc_fog_density, fog_density); }
        if loc_esky >= 0 { sh.set_shader_value(loc_esky, env_sky); }
        if loc_eground >= 0 { sh.set_shader_value(loc_eground, env_ground); }
        if loc_eint >= 0 { sh.set_shader_value(loc_eint, env_int); }
        // HDR-Cubemap-IBL: useIBLMaps-Gate + Sampler-Units setzen. Das eigentliche
        // Binden der Maps (Slots 11/12/13) passiert in render_scene im Draw-Kontext
        // (rlFramebufferAttach/begin_drawing wuerden eine fruehere Bindung loesen).
        if loc_use_ibl >= 0 { sh.set_shader_value(loc_use_ibl, if use_ibl { 1i32 } else { 0i32 }); }
        // Die Einheiten IMMER setzen, nicht nur mit IBL. Ohne das blieben die
        // beiden Cubemap-Sampler auf ihrer Vorgabe 0 stehen -- auf derselben
        // Einheit wie `texture0` (sampler2D). Zwei VERSCHIEDENE Sampler-Arten
        // auf einer Einheit sind in WebGL 2 ein INVALID_OPERATION: der
        // Zeichenaufruf wird verworfen, ohne dass Shader-Uebersetzung oder
        // Verlinkung etwas melden. Genau daran blieb jedes MODEL_LIT-Modell im
        // Browser unsichtbar. Desktop-Treiber sind an der Stelle nachsichtig --
        // die Zuweisung schadet dort nichts (11-13 nutzt sonst niemand).
        if loc_irr >= 0 { sh.set_shader_value(loc_irr, 11i32); }
        if loc_pre >= 0 { sh.set_shader_value(loc_pre, 12i32); }
        if loc_brdf >= 0 { sh.set_shader_value(loc_brdf, 13i32); }
        for (le, lt, lp, ltg, lc, en, kind, pos, target, color) in lights {
            if le >= 0 { sh.set_shader_value(le, en); }
            if lt >= 0 { sh.set_shader_value(lt, kind); }
            if lp >= 0 { sh.set_shader_value(lp, pos); }
            if ltg >= 0 { sh.set_shader_value(ltg, target); }
            if lc >= 0 { sh.set_shader_value(lc, color); }
        }
    }

    /// Wie update_light_uniforms, aber fuer den Instancing-Shader (INST_VS/FS).
    /// Laedt viewPos/ambient/lightCount + alle Licht-Uniforms. Die pro-Licht-
    /// Locations werden lazy (re)aufgeloest, wenn sich die Lichter-Anzahl aendert
    /// (Lichter koennen nach dem Shader-Load via LIGHT_* hinzukommen).
    fn update_inst_light_uniforms(&mut self) {
        if self.inst_shader.is_none() { return; }
        // Licht-Locations bei Bedarf (neu) aufloesen.
        if self.inst_light_locs.len() != self.lights.len() {
            let sh = self.inst_shader.as_mut().unwrap();
            self.inst_light_locs = (0..self.lights.len()).map(|i| [
                sh.get_shader_location(&format!("lights[{}].enabled", i)),
                sh.get_shader_location(&format!("lights[{}].type", i)),
                sh.get_shader_location(&format!("lights[{}].position", i)),
                sh.get_shader_location(&format!("lights[{}].target", i)),
                sh.get_shader_location(&format!("lights[{}].color", i)),
            ]).collect();
        }
        let view = [self.cam3d.position.x, self.cam3d.position.y, self.cam3d.position.z];
        let ambient = self.light_ambient;
        let (loc_view, loc_ambient, loc_count) =
            (self.inst_loc_view, self.inst_loc_ambient, self.inst_loc_count);
        let (fog_color, fog_density) = (self.light_fog, self.light_fog_density);
        let (loc_fog_color, loc_fog_density) = (self.inst_loc_fog_color, self.inst_loc_fog_density);
        let active = self.lights.iter().filter(|l| l.enabled).count() as i32;
        // Licht-Daten + ihre Instancing-Locations lokal kopieren (Borrow-Trennung).
        let lights: Vec<([i32; 5], i32, i32, [f32; 3], [f32; 3], [f32; 4])> =
            self.lights.iter().zip(self.inst_light_locs.iter()).map(|(l, locs)| (
                *locs, if l.enabled {1} else {0}, l.kind, l.pos, l.target, l.color)).collect();
        let sh = self.inst_shader.as_mut().unwrap();
        if loc_view >= 0 { sh.set_shader_value(loc_view, view); }
        if loc_ambient >= 0 { sh.set_shader_value(loc_ambient, ambient); }
        if loc_count >= 0 { sh.set_shader_value(loc_count, active); }
        if loc_fog_color >= 0 { sh.set_shader_value(loc_fog_color, fog_color); }
        if loc_fog_density >= 0 { sh.set_shader_value(loc_fog_density, fog_density); }
        for (locs, en, kind, pos, target, color) in lights {
            if locs[0] >= 0 { sh.set_shader_value(locs[0], en); }
            if locs[1] >= 0 { sh.set_shader_value(locs[1], kind); }
            if locs[2] >= 0 { sh.set_shader_value(locs[2], pos); }
            if locs[3] >= 0 { sh.set_shader_value(locs[3], target); }
            if locs[4] >= 0 { sh.set_shader_value(locs[4], color); }
        }
    }

    pub fn cls(&mut self, color: i64) {
        // Innerhalb eines Render-Targets: Clear-Cmd in dessen Buffer (der Buffer
        // wird beim FLIP ohnehin transparent vorgecleart -> Clear setzt die Farbe).
        if let Some(rt) = self.active_rt {
            self.render_targets[rt].cmds.push(Cmd::Clear(col(color)));
            return;
        }
        // CLS setzt die Hintergrundfarbe (beim FLIP gecleart) und leert den
        // aktiven Layer (Wipe). Die Layer werden ohnehin pro FLIP geleert.
        let bg = if self.transparent {
            // Transparentes Fenster (SCREEN_TRANSPARENT): Alpha-Byte WOERTLICH nehmen
            // -- `CLS()`/`CLS(0)` -> voll durchsichtig (Desktop scheint durch),
            // `CLS(&Haarrggbb)` mit a<255 -> getoenter, durchscheinender Hintergrund.
            let v = color as u32;
            Color::new(((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8, ((v >> 24) & 0xFF) as u8)
        } else {
            // Normaler Szenen-Hintergrund ist IMMER deckend -- ein Alpha-Anteil
            // wuerde sonst beim PostFX/RenderTexture-Compositing die Szene durchscheinen lassen.
            let mut b = col(color);
            b.a = 255;
            b
        };
        // Review-Fund: `clear_color` ist die GLOBALE Frame-Hintergrundfarbe
        // (FLIP macht `d.clear_background(clear_color)`), nicht pro Layer --
        // CLS() innerhalb einer NICHT-Haupt-Layer (`LAYER("ui") :
        // CLS(RGB(0,0,0))`, gedacht als reines Wipe dieser einen Layer)
        // ueberschrieb bisher trotzdem die globale Hintergrundfarbe und damit
        // effektiv den `bg`-Layer, unabhaengig von dessen z-Reihenfolge. Nur
        // auf der Haupt-Layer (active==0, kein LAYER(...) aktiv) darf CLS
        // die globale Hintergrundfarbe setzen; jede benannte Layer wird nur
        // per Cmds-Clear gewischt (das war schon vorher korrekt).
        if self.active == 0 {
            self.clear_color = bg;
        }
        let a = self.active;
        self.layers[a].cmds.clear();
    }

    // --- Z-Layer ---
    pub fn layer_define(&mut self, name: &str, z: i32) {
        if let Some(&i) = self.layer_names.get(name) {
            self.layers[i].z = z;
        } else {
            self.layers.push(Layer { z, cmds: Vec::new() });
            self.layer_names.insert(name.to_string(), self.layers.len() - 1);
        }
    }
    pub fn layer(&mut self, name: &str) {
        if let Some(&i) = self.layer_names.get(name) {
            self.active = i;
        } else {
            // Auto-Define mit Auto-Z (hoechstes + 10).
            let z = self.layers.iter().map(|l| l.z).max().unwrap_or(0) + 10;
            self.layers.push(Layer { z, cmds: Vec::new() });
            let idx = self.layers.len() - 1;
            self.layer_names.insert(name.to_string(), idx);
            self.active = idx;
        }
    }
    pub fn layer_end(&mut self) { self.active = 0; }
    pub fn layer_clear(&mut self, name: &str) {
        if let Some(&i) = self.layer_names.get(name) { self.layers[i].cmds.clear(); }
    }

    pub fn plot(&mut self, x: i32, y: i32, c: i64) { let (x, y) = self.w2s(x, y); self.emit(Cmd::Pixel(x, y, col(c))); }
    pub fn line(&mut self, a: i32, b: i32, cc: i32, d: i32, c: i64) { let (a, b) = self.w2s(a, b); let (cc, d) = self.w2s(cc, d); self.emit(Cmd::Line(a, b, cc, d, col(c))); }
    pub fn box_fill(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, c: i64) { let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2); self.emit(Cmd::BoxFill(x1, y1, x2, y2, col(c))); }
    pub fn rect(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, c: i64) { let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2); self.emit(Cmd::RectLines(x1, y1, x2, y2, col(c))); }
    pub fn circle(&mut self, x: i32, y: i32, r: i32, c: i64) { let (x, y) = self.w2s(x, y); let r = self.ssize(r); self.emit(Cmd::Circle(x, y, r as f32, col(c))); }
    /// Kreis-Kontur (Gegenstueck zum gefuellten CIRCLE). Nutzt die Ellipsen-
    /// Kontur mit gleichen Radien -> kein eigener Cmd noetig.
    pub fn circle_outline(&mut self, x: i32, y: i32, r: i32, c: i64) { let (x, y) = self.w2s(x, y); let r = self.ssize(r); self.emit(Cmd::Ellipse(x, y, r, r, col(c), false)); }
    // --- 2D-Extras (Batch 1) ---
    #[allow(clippy::too_many_arguments)]
    pub fn line_thick(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, w: f64, c: i64) {
        let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2);
        self.emit(Cmd::LineEx(x1, y1, x2, y2, (w * self.cam_zoom).max(1.0) as f32, col(c)));
    }
    #[allow(clippy::too_many_arguments)]
    pub fn round_rect(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, radius: i32, c: i64, filled: bool) {
        let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2);
        self.emit(Cmd::RoundRect(x1, y1, x2, y2, self.ssize(radius), col(c), filled));
    }
    #[allow(clippy::too_many_arguments)]
    pub fn gradient_rect(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, c1: i64, c2: i64, vertical: bool) {
        let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2);
        self.emit(Cmd::GradientRect(x1, y1, x2, y2, col(c1), col(c2), vertical));
    }
    pub fn spline(&mut self, xs: &[i32], ys: &[i32], w: f64, c: i64) {
        let pts: Vec<(i32, i32)> = xs.iter().zip(ys).map(|(&x, &y)| self.w2s(x, y)).collect();
        self.emit(Cmd::Spline(pts, (w * self.cam_zoom).max(1.0) as f32, col(c)));
    }
    /// Rundes Rechteck mit senkrechtem Verlauf (siehe `Cmd::RoundGradient`).
    #[allow(clippy::too_many_arguments)]
    pub fn round_gradient(&mut self, x1: i32, y1: i32, x2: i32, y2: i32,
                          radius: i32, oben: i64, unten: i64) {
        let (x1, y1) = self.w2s(x1, y1);
        let (x2, y2) = self.w2s(x2, y2);
        self.emit(Cmd::RoundGradient(x1, y1, x2, y2, self.ssize(radius), col(oben), col(unten)));
    }

    /// Farbverlauf ueber `farben` (mindestens zwei) in einem runden Rechteck
    /// (siehe `Cmd::Farbbahn`). `zyklisch`: die Farben laufen im Kreis, `phase`
    /// (0..1) schiebt sie in Richtung des Winkels weiter.
    #[allow(clippy::too_many_arguments)]
    pub fn farbbahn(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, radius: i32,
                    farben: &[i64], winkel: f32, phase: f32, zyklisch: bool) {
        if farben.len() < 2 { return; }
        let (x1, y1) = self.w2s(x1, y1);
        let (x2, y2) = self.w2s(x2, y2);
        let f: Vec<Color> = farben.iter().map(|&c| col(c)).collect();
        self.emit(Cmd::Farbbahn(x1, y1, x2, y2, self.ssize(radius), f, winkel, phase, zyklisch));
    }

    /// Nebel ueber einem runden Rechteck (siehe `Cmd::Nebel`); `staerke`
    /// 0..1, `zeit` die Nebeluhr in Sekunden. Laedt den Shader beim ersten Mal;
    /// laesst er sich nicht uebersetzen, bleibt die Flaeche ohne Nebel.
    #[allow(clippy::too_many_arguments)]
    pub fn nebel(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, radius: i32, farbe: i64, staerke: f64, zeit: f64) {
        if staerke <= 0.0 { return; }
        if self.nebel_sh == 0 {
            let h = self.load_shader(NEBEL_GLSL).unwrap_or(-1);
            self.nebel_sh = if h >= 0 { h + 1 } else { -1 };
            if let Some(sh) = usize::try_from(h).ok().and_then(|i| self.shaders.get_mut(i)) {
                let lagen = [sh.get_shader_location("uZeit"), sh.get_shader_location("uMass"),
                             sh.get_shader_location("uFarbe"), sh.get_shader_location("uStaerke")];
                let roh: raylib::ffi::Shader = **sh;
                NEBEL_SH.with(|c| c.set(Some((roh, lagen))));
            }
        }
        if self.nebel_sh < 0 { return; }
        let (x1, y1) = self.w2s(x1, y1);
        let (x2, y2) = self.w2s(x2, y2);
        self.emit(Cmd::Nebel(x1, y1, x2, y2, self.ssize(radius), col(farbe), staerke.clamp(0.0, 1.0) as f32, zeit as f32));
    }

    /// Kreisring-Ausschnitt (Kuchenstueck bei `r_in` = 0, Donut/Tacho-Bogen
    /// sonst). Winkel in Grad, 0 = rechts, wachsend im Uhrzeigersinn.
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&mut self, cx: i32, cy: i32, r_in: i32, r_out: i32,
                von: f64, bis: f64, c: i64, filled: bool) {
        let (cx, cy) = self.w2s(cx, cy);
        let (ri, ro) = (self.ssize(r_in), self.ssize(r_out));
        self.emit(Cmd::Ring(cx, cy, ri as f32, ro as f32, von as f32, bis as f32, col(c), filled));
    }

    /// BEZIER / BEZIER3 / SPLINE_BASIS / SPLINE_BEZIER: Kurve aus Punkten.
    /// Art 0 B-Spline (weich, laeuft NICHT durch die Punkte), 1 Bezier
    /// quadratisch (Anfang, Kontrolle, Ende, ...), 2 kubisch (Anfang, zwei
    /// Kontrollpunkte, Ende, ...). Die Zahl der Punkte prueft der Aufrufer.
    pub fn kurve(&mut self, art: u8, xs: &[i32], ys: &[i32], w: f64, c: i64) {
        let pts: Vec<(i32, i32)> = xs.iter().zip(ys).map(|(&x, &y)| self.w2s(x, y)).collect();
        self.emit(Cmd::Kurve(art, pts, (w * self.cam_zoom).max(1.0) as f32, col(c)));
    }

    /// CIRCLE_GRADIENT: Kreis mit Verlauf von der Mitte zum Rand.
    pub fn circle_gradient(&mut self, x: i32, y: i32, r: i32, innen: i64, aussen: i64) {
        let (x, y) = self.w2s(x, y);
        let r = self.ssize(r);
        self.emit(Cmd::CircleGradient(x, y, r as f32, col(innen), col(aussen)));
    }
    /// BOXROT: gefuelltes Rechteck, um seine Mitte gedreht (Grad, im
    /// Uhrzeigersinn wie DRAWIMAGEROT).
    #[allow(clippy::too_many_arguments)]
    pub fn box_rot(&mut self, cx: i32, cy: i32, w: i32, h: i32, winkel: f64, c: i64) {
        let (cx, cy) = self.w2s(cx, cy);
        let (w, h) = (self.ssize(w), self.ssize(h));
        self.emit(Cmd::RectPro(cx, cy, w, h, winkel as f32, col(c)));
    }
    /// GRADIENT4: Rechteck mit je einer Farbe in jeder Ecke, im Uhrzeigersinn
    /// ab oben links.
    pub fn gradient4(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, f: [i64; 4]) {
        let (x1, y1) = self.w2s(x1, y1);
        let (x2, y2) = self.w2s(x2, y2);
        self.emit(Cmd::Gradient4(x1, y1, x2, y2, [col(f[0]), col(f[1]), col(f[2]), col(f[3])]));
    }
    /// NGON / NGONOUTLINE: regelmaessiges Vieleck um (x, y). `breite` None =
    /// gefuellt; als Umriss wie LINEW mit dem Kamera-Zoom.
    #[allow(clippy::too_many_arguments)]
    pub fn ngon(&mut self, x: i32, y: i32, ecken: i32, r: i32, winkel: f64, c: i64, breite: Option<f64>) {
        let (x, y) = self.w2s(x, y);
        let r = self.ssize(r);
        let dicke = match breite { Some(b) => (b * self.cam_zoom).max(1.0) as f32, None => 0.0 };
        self.emit(Cmd::Ngon(x, y, ecken, r as f32, winkel as f32, col(c), dicke));
    }
    /// LINEDASHED: gestrichelte Linie; Strich und Luecke folgen dem Zoom.
    #[allow(clippy::too_many_arguments)]
    pub fn line_dashed(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, strich: i32, luecke: i32, c: i64) {
        let (x1, y1) = self.w2s(x1, y1);
        let (x2, y2) = self.w2s(x2, y2);
        let (st, lu) = (self.ssize(strich).max(1), self.ssize(luecke).max(1));
        self.emit(Cmd::LineDashed(x1, y1, x2, y2, st, lu, col(c)));
    }
    /// DRAWIMAGE9: 9-Slice -- das Bild in (x, y, b, h) gestreckt, die Ecken
    /// in ihrer Groesse, die Raender nur in einer Richtung, die Mitte in
    /// beiden. Raender in Pixeln des Bildes. Passen die Ecken nicht ins Ziel,
    /// werden sie im Verhaeltnis kleiner (wie raylibs NPatch).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_image_9(&mut self, idx: i64, x: i32, y: i32, w: i32, h: i32,
                        rand: [i32; 4], tint: Option<i64>) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "DRAWIMAGE9")); }
        let (tw, th) = (self.textures[i].tex.width, self.textures[i].tex.height);
        let [l, o, r, u] = rand;
        if l < 0 || o < 0 || r < 0 || u < 0 {
            return Err("DRAWIMAGE9: die Raender duerfen nicht negativ sein".into());
        }
        if l + r > tw || o + u > th {
            return Err(format!(
                "DRAWIMAGE9: Raender {} + {} bzw. {} + {} sind groesser als das Bild ({}x{})",
                l, r, o, u, tw, th));
        }
        let (x, y) = self.w2s(x, y);
        let (w, h) = (self.ssize(w), self.ssize(h));
        let mut ziel = [self.ssize(l), self.ssize(o), self.ssize(r), self.ssize(u)];
        // Ecken im Verhaeltnis verkleinern, wenn das Ziel zu klein ist.
        if ziel[0] + ziel[2] > w && ziel[0] + ziel[2] > 0 {
            let f = w as f64 / (ziel[0] + ziel[2]) as f64;
            ziel[0] = (ziel[0] as f64 * f) as i32;
            ziel[2] = w - ziel[0];
        }
        if ziel[1] + ziel[3] > h && ziel[1] + ziel[3] > 0 {
            let f = h as f64 / (ziel[1] + ziel[3]) as f64;
            ziel[1] = (ziel[1] as f64 * f) as i32;
            ziel[3] = h - ziel[1];
        }
        let c = tint.map(col).unwrap_or(Color::WHITE);
        self.emit(Cmd::NinePatch(i, [x, y, w, h], rand, ziel, c));
        Ok(())
    }

    /// IMAGE_FROM_BUFFER: ein Bild aus den Bytes einer Bilddatei (PNG, JPG,
    /// BMP, GIF -- das erste Bild --, QOI, DDS). Das Format steht in den
    /// ersten Bytes; raylib braucht es als Endung, sonst laedt es nichts.
    pub fn image_from_buffer(&mut self, bytes: &[u8]) -> Result<i64, String> {
        let img = bild_dekodieren(bytes, "IMAGE_FROM_BUFFER", None)?;
        let h = self.push_tex_from_image(img)?;
        if crate::svg::ist_svg(bytes, None) { self.svg_anmelden(h as usize, bytes.to_vec(), None); }
        Ok(h)
    }

    /// IMAGE `h` kommt aus einem SVG: gezeichnet in einer anderen Groesse,
    /// rastert bildschaerfe.rs es dort neu.
    fn svg_anmelden(&self, h: usize, daten: Vec<u8>, ordner: Option<std::path::PathBuf>) {
        if let Some(t) = self.textures.get(h) {
            crate::bildschaerfe::anmelden(h, t.tex.id, std::rc::Rc::new(daten), ordner);
        }
    }

    /// IMAGE_LOAD_SVG / IMAGE_FROM_SVG: ein SVG in `breite` x `hoehe`
    /// rastern (<= 0 = aus dem SVG, eine Seite = Seitenverhaeltnis).
    pub fn image_svg(&mut self, daten: Vec<u8>, ordner: Option<std::path::PathBuf>, breite: i64, hoehe: i64, fn_: &str) -> Result<i64, String> {
        let (px, w, h) = crate::svg::rastern(&daten, ordner.as_deref(), breite, hoehe, fn_)?;
        let h_ = self.push_tex_from_image(rgba_bild(&px, w, h))?;
        self.svg_anmelden(h_ as usize, daten, ordner);
        Ok(h_)
    }

    /// IMAGE_IS_SVG: kommt das Bild (noch) unveraendert aus einem SVG?
    pub fn image_is_svg(&self, idx: i64, fn_: &str) -> Result<bool, String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, fn_)); }
        Ok(crate::bildschaerfe::ist_svg(idx as usize))
    }

    /// IMAGE_TO_BUFFER: das Bild als PNG-Bytes (raylib schreibt in den
    /// Speicher nur PNG). `ohne_alpha` wie bei IMAGE_SAVE.
    pub fn image_to_buffer(&mut self, idx: i64, ohne_alpha: bool) -> Result<Vec<u8>, String> {
        let img = self.src_image(idx, "IMAGE_TO_BUFFER")?;
        bild_als_png(img, ohne_alpha)
    }

    // --- Blend-Modes (Batch 2) ---
    pub fn blend_mode(&mut self, mode: i32) { self.emit(Cmd::BlendMode(mode)); }
    /// Ein weicher Lichtfleck (siehe `Cmd::Lichtfleck`); `c` mit Alpha wie
    /// ueberall (0 = deckend).
    pub fn lichtfleck(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: i64) {
        let (cx, cy) = self.w2s(cx, cy);
        let (rx, ry) = (self.ssize(rx), self.ssize(ry));
        self.emit(Cmd::Lichtfleck(cx, cy, rx as f32, ry as f32, col(c)));
    }

    // --- Prozedurale Texturen (Batch 3): liefern ein IMAGE-Handle ---

    /// Obergrenze fuer GENTEX_*(w, h, ...) -- ohne Cap loest ein versehentlich
    /// riesiges w/h (Tippfehler, vertauschte Parameter, z.B. GENTEX_COLOR mit
    /// vertauschten Skalierungs-/Pixel-Einheiten) eine Multi-GB/TB-Allokation
    /// in raylibs Image-Generatoren aus, die bei Fehlschlag den Prozess
    /// abbricht statt einen fangbaren Fehler zu liefern.
    const MAX_GENTEX_CELLS: i64 = 64_000_000; // z.B. 8000x8000

    /// Ein Text als Bild ist hoechstens so breit wie Zeichen x Groesse und so
    /// hoch wie Zeilen x Groesse -- das darf die Grenze von IMAGE_NEW nicht
    /// sprengen.
    fn text_flaeche_pruefen(fn_: &str, text: &str, size: i32) -> Result<(), String> {
        let zeilen = text.split('\n').count() as i64;
        let breit = text.split('\n').map(|z| z.chars().count()).max().unwrap_or(0) as i64;
        let s = size.max(1) as i64;
        let eng = |v: i64| v.clamp(1, i32::MAX as i64) as i32;
        Self::check_gentex_dims(fn_, eng(breit * s), eng(zeilen * s)).map(|_| ())
    }

    pub(crate) fn check_gentex_dims(fn_: &str, w: i32, h: i32) -> Result<(i32, i32), String> {
        let w = w.max(1);
        let h = h.max(1);
        match (w as i64).checked_mul(h as i64) {
            Some(cells) if cells <= Self::MAX_GENTEX_CELLS => Ok((w, h)),
            _ => Err(format!(
                "{}: Breite*Hoehe ueberschreitet das Limit von {} Pixeln (erhalten {}x{})",
                fn_, Self::MAX_GENTEX_CELLS, w, h
            )),
        }
    }

    pub fn gen_tex_perlin(&mut self, w: i32, h: i32, scale: f64) -> Result<i64, String> {
        let (w, h) = Self::check_gentex_dims("GENTEX_PERLIN", w, h)?;
        // sola-raylib 6.4 nimmt hier versehentlich `&self` (ein Bild, das es
        // nicht braucht) -- darum raylib direkt.
        // SAFETY: raylib liefert ein eigenes Bild, das nur dieser Wert besitzt.
        let img = unsafe { Image::from_raw(raylib::ffi::GenImagePerlinNoise(w, h, 0, 0, scale.max(0.1) as f32)) };
        self.push_tex_from_image(img)
    }
    /// GENTEX_CELLULAR(w, h, kachel): Voronoi-/Zellrauschen -- Steinboden,
    /// Rissmuster, organische Strukturen. Kleinere Kachel = feiner.
    pub fn gen_tex_cellular(&mut self, w: i32, h: i32, tile: i64) -> Result<i64, String> {
        let (w, h) = Self::check_gentex_dims("GENTEX_CELLULAR", w, h)?;
        let img = Image::gen_image_cellular(w, h, tile.clamp(1, 4096) as i32);
        self.push_tex_from_image(img)
    }
    /// GENTEX_NOISE(w, h, anteil): Weissrauschen, `anteil` 0..1 = Anteil
    /// weisser Pixel. Grundlage fuer Sternenfelder, Korn, Dither-Masken.
    pub fn gen_tex_noise(&mut self, w: i32, h: i32, factor: f64) -> Result<i64, String> {
        let (w, h) = Self::check_gentex_dims("GENTEX_NOISE", w, h)?;
        let f = if factor.is_finite() { factor.clamp(0.0, 1.0) } else { 0.5 };
        let img = Image::gen_image_white_noise(w, h, f as f32);
        self.push_tex_from_image(img)
    }
    /// GENTEX_GRADIENT_BOX(w, h, dichte, c1, c2): rechteckiger Verlauf von der
    /// Mitte nach aussen -- Vignetten, Rahmen-Schatten (das eckige Gegenstueck
    /// zu GENTEX_RADIAL).
    pub fn gen_tex_gradient_square(&mut self, w: i32, h: i32, density: f64,
                                   c1: i64, c2: i64) -> Result<i64, String> {
        let (w, h) = Self::check_gentex_dims("GENTEX_GRADIENT_BOX", w, h)?;
        let d = if density.is_finite() { density.clamp(0.0, 1.0) } else { 0.5 };
        let img = Image::gen_image_gradient_square(w, h, d as f32, col(c1), col(c2));
        self.push_tex_from_image(img)
    }
    pub fn gen_tex_gradient(&mut self, w: i32, h: i32, c1: i64, c2: i64, vertical: bool) -> Result<i64, String> {
        // direction in Grad: 0 = vertikal (oben->unten), 90 = horizontal.
        let (w, h) = Self::check_gentex_dims("GENTEX_GRADIENT", w, h)?;
        let dir = if vertical { 0 } else { 90 };
        let img = Image::gen_image_gradient_linear(w, h, dir, col(c1), col(c2));
        self.push_tex_from_image(img)
    }
    pub fn gen_tex_checked(&mut self, w: i32, h: i32, cx: i32, cy: i32, c1: i64, c2: i64) -> Result<i64, String> {
        let (w, h) = Self::check_gentex_dims("GENTEX_CHECKED", w, h)?;
        let img = Image::gen_image_checked(w, h, cx.max(1), cy.max(1), col(c1), col(c2));
        self.push_tex_from_image(img)
    }
    pub fn gen_tex_color(&mut self, w: i32, h: i32, c: i64) -> Result<i64, String> {
        let (w, h) = Self::check_gentex_dims("GENTEX_COLOR", w, h)?;
        let img = Image::gen_image_color(w, h, col(c));
        self.push_tex_from_image(img)
    }
    /// Radialer Farbverlauf (Mitte `inner` -> Rand `outer`). `density` 0..1
    /// steuert die Groesse des hellen Kerns (0 = nur im Zentrum). Perfekt fuer
    /// weiche Glows/Lichter/Vignetten -- additiv gezeichnet ein sauberer Schein
    /// ohne die harten Kanten gestapelter Kreise.
    pub fn gen_tex_radial(&mut self, w: i32, h: i32, inner: i64, outer: i64, density: f64) -> Result<i64, String> {
        let (w, h) = Self::check_gentex_dims("GENTEX_RADIAL", w, h)?;
        let img = Image::gen_image_gradient_radial(
            w, h, density.clamp(0.0, 1.0) as f32, col(inner), col(outer));
        self.push_tex_from_image(img)
    }

    // --- Clipboard + Drag&Drop (Batch 5) ---

    /// Die Zwischenablage auslesen, OHNE abzustuerzen -- leer, wenn sie gerade
    /// nicht zu haben ist.
    ///
    /// **Der Grund:** raylib-rs' `get_clipboard_text` macht `CStr::from_ptr`
    /// auf den Rueckgabewert, und GLFW liefert NULL, sobald `OpenClipboard`
    /// scheitert (ein anderer Prozess haelt sie -- unter Windows gehoert sie
    /// jeweils nur EINEM). Wer in dem Moment `CLIPBOARD_GET` rief, starb an
    /// einer Speicherzugriffsverletzung: gemessen am 2026-09-20 mit einem
    /// Blocker, der sie per OpenClipboard festhaelt -- Rueckgabe 139 (SIGSEGV),
    /// davor die GLFW-Warnung "Failed to open clipboard: Zugriff verweigert".
    /// Das traf JEDES Programm mit Strg+C/V, nicht nur die Tests.
    fn clipboard_text_roh() -> Option<String> {
        let p = unsafe { raylib::ffi::GetClipboardText() };
        if p.is_null() { return None; }
        unsafe { std::ffi::CStr::from_ptr(p as *const std::ffi::c_char) }
            .to_str().ok().map(|s| s.to_owned())
    }

    pub fn clipboard_get(&self) -> String {
        if let Some(p) = private_ablage() { return p.lock().map(|t| t.clone()).unwrap_or_default(); }
        Self::clipboard_text_roh().unwrap_or_default()
    }

    /// Text in die Systemzwischenablage legen -- mit Zuruecklesen und
    /// Wiederholen; liefert FALSE, wenn er danach nicht darin steht.
    ///
    /// **Der Grund:** unter Windows scheitert `OpenClipboard`, solange ein
    /// anderer Prozess sie offen haelt, und davon erfaehrt der Aufrufer
    /// NICHTS -- `glfwSetClipboardString` gibt void zurueck, und raylib-rs'
    /// `Result` sagt nur, ob der Text ein Nullbyte enthielt. Das Setzen schlug
    /// damit STILL fehl, und ein folgendes Einfuegen brachte den ALTEN Inhalt.
    ///
    /// Gemessen am 2026-09-20 in zwei vollen Laeufen von `dhrt test`: Faelle
    /// fuegten den Text FREMDER Faelle ein ('pdf' statt 'X', 'zwei' statt
    /// 'a/b/c/d') -- und zwar ueber Datei- und sogar Prozessgrenzen hinweg,
    /// weil die Zwischenablage systemweit ist und ihren Inhalt behaelt. Eine
    /// Markierung als seriell reicht dagegen nicht: getroffen wurde auch eine
    /// Sammlung, die bereits `--- seriell` trug.
    pub fn clipboard_set(&mut self, s: &str) -> bool {
        if let Some(p) = private_ablage() {
            if s.contains('\0') { return false; }
            if let Ok(mut t) = p.lock() { *t = s.to_string(); }
            return true;
        }
        for versuch in 0..CLIP_VERSUCHE {
            // Ein Nullbyte im Text ist kein Wettlauf, sondern ein Inhalt, den
            // die Zwischenablage nie annehmen wird -- da hilft Wiederholen
            // nicht.
            if self.rl.set_clipboard_text(s).is_err() { return false; }
            if Self::clipboard_text_roh().map(|t| t == s).unwrap_or(false) { return true; }
            if versuch + 1 < CLIP_VERSUCHE {
                std::thread::sleep(std::time::Duration::from_millis(CLIP_WARTE_MS));
            }
        }
        false
    }
    pub fn dropped_files(&self) -> &[String] {
        &self.abgelegt
    }
    pub fn triangle(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, x3: i32, y3: i32, c: i64) {
        let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2); let (x3, y3) = self.w2s(x3, y3);
        self.emit(Cmd::Triangle(x1, y1, x2, y2, x3, y3, col(c)));
    }
    /// `width`: `None` = der 1px-Strich wie bisher; `Some(w)` ein geschlossener
    /// Linienzug dieser Dicke (mit `cam_zoom` wie `arc`). Bis 2026-11-18
    /// nannte die Signatur ein `width`, das niemand las.
    #[allow(clippy::too_many_arguments)]
    pub fn triangle_outline(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, x3: i32, y3: i32, c: i64, width: Option<f64>) {
        let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2); let (x3, y3) = self.w2s(x3, y3);
        match width {
            None => self.emit(Cmd::TriLines(x1, y1, x2, y2, x3, y3, col(c))),
            Some(w) => {
                let thick = (w * self.cam_zoom).max(1.0) as f32;
                self.emit(Cmd::Poly(vec![(x1, y1), (x2, y2), (x3, y3)], thick, col(c), true));
            }
        }
    }
    fn ellipse_box(x1: i32, y1: i32, x2: i32, y2: i32) -> (i32, i32, i32, i32) {
        let x = x1.min(x2); let y = y1.min(y2);
        let w = (x2 - x1).abs() + 1; let h = (y2 - y1).abs() + 1;
        (x + w / 2, y + h / 2, w / 2, h / 2) // cx, cy, rh, rv
    }
    pub fn ellipse(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, c: i64) {
        let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2);
        let (cx, cy, rh, rv) = Self::ellipse_box(x1, y1, x2, y2);
        self.emit(Cmd::Ellipse(cx, cy, rh, rv, col(c), true));
    }
    /// `width` wie bei `triangle_outline`: mit Dicke als geschlossener
    /// Linienzug aus 64 Punkten (derselbe Weg wie `arc`).
    pub fn ellipse_outline(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, c: i64, width: Option<f64>) {
        let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2);
        let (cx, cy, rh, rv) = Self::ellipse_box(x1, y1, x2, y2);
        match width {
            None => self.emit(Cmd::Ellipse(cx, cy, rh, rv, col(c), false)),
            Some(w) => {
                let n = 64;
                let pts: Vec<(i32, i32)> = (0..n).map(|i| {
                    let t = std::f64::consts::TAU * (i as f64) / (n as f64);
                    ((cx as f64 + rh as f64 * t.cos()).round() as i32,
                     (cy as f64 - rv as f64 * t.sin()).round() as i32)
                }).collect();
                let thick = (w * self.cam_zoom).max(1.0) as f32;
                self.emit(Cmd::Poly(pts, thick, col(c), true));
            }
        }
    }
    /// `width`: `None` = klassischer 1px-Strich (zoom-unabhaengig, wie vor
    /// Einfuehrung des Width-Parameters). `Some(w)` skaliert wie bei
    /// `line_thick`/`spline` mit `cam_zoom`.
    pub fn arc(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, start: f64, end: f64, width: Option<f64>, c: i64) {
        let (x1, y1) = self.w2s(x1, y1); let (x2, y2) = self.w2s(x2, y2);
        let (cx, cy, rh, rv) = Self::ellipse_box(x1, y1, x2, y2);
        let n = 48;
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = start + (end - start) * (i as f64) / (n as f64);
            let px = cx as f64 + rh as f64 * t.cos();
            let py = cy as f64 - rv as f64 * t.sin(); // y nach unten -> CCW = minus sin
            pts.push((px.round() as i32, py.round() as i32));
        }
        let thick = match width { Some(w) => (w * self.cam_zoom).max(1.0) as f32, None => 1.0 };
        self.emit(Cmd::Poly(pts, thick, col(c), false));
    }
    pub fn polygon(&mut self, flat: &[i32], c: i64, filled: bool) -> Result<(), String> {
        if flat.len() < 6 || flat.len() % 2 != 0 {
            return Err("POLYGON: braucht mindestens 3 Punkte (6 Werte)".into());
        }
        let pts: Vec<(i32, i32)> = flat.chunks(2).map(|p| { let (x, y) = self.w2s(p[0], p[1]); (x, y) }).collect();
        if filled { self.emit(Cmd::FillPoly(pts, col(c))); }
        else { self.emit(Cmd::Poly(pts, 1.0, col(c), true)); }
        Ok(())
    }
    /// POLYGON_OUTLINE mit Dicke (`width`, mit `cam_zoom` wie `arc`).
    pub fn polygon_outline(&mut self, flat: &[i32], c: i64, width: Option<f64>) -> Result<(), String> {
        let Some(w) = width else { return self.polygon(flat, c, false) };
        if flat.len() < 6 || flat.len() % 2 != 0 {
            return Err("POLYGON: braucht mindestens 3 Punkte (6 Werte)".into());
        }
        let pts: Vec<(i32, i32)> = flat.chunks(2).map(|p| { let (x, y) = self.w2s(p[0], p[1]); (x, y) }).collect();
        let thick = (w * self.cam_zoom).max(1.0) as f32;
        self.emit(Cmd::Poly(pts, thick, col(c), true));
        Ok(())
    }
    pub fn text(&mut self, x: i32, y: i32, s: String, c: i64) {
        // Position via w2s (inkl. Zoom), aber Font-Groesse bleibt -- wie Python.
        let (x, y) = self.w2s(x, y);
        let sz = self.text_size;
        let font = self.font_fuer(&s);
        let spacing = self.text_spacing;
        let stil = self.text_stil;
        self.text_emit(x, y, s, sz, c, font, spacing, stil);
    }
    pub fn set_text_size(&mut self, sz: i32) { self.text_size = sz.max(1); }

    /// DRAWFPS: die Bildrate als "60 FPS" in der eingebauten Schrift, 20
    /// Punkte gross, in Bildschirmkoordinaten (die Kamera gilt nicht -- es
    /// ist eine Anzeige ueber dem Spiel). Ohne Farbe wie bei raylib gruen,
    /// unter 30 orange, unter 15 rot.
    pub fn draw_fps(&mut self, x: i32, y: i32, farbe: Option<i64>) {
        let fps = self.fps();
        let c = farbe.unwrap_or(if fps < 15 { 0xE62937 } else if fps < 30 { 0xFFA100 } else { 0x009E2F });
        self.emit(Cmd::Text(x, y, format!("{} FPS", fps), 20, col(c), -1, 2.0));
    }

    /// TEXT_STYLE(stil$): Stil fuer die folgenden TEXT-Aufrufe.
    pub fn set_text_stil(&mut self, bits: u8) { self.text_stil = bits; }
    pub fn text_stil(&self) -> u8 { self.text_stil }

    /// EIN Weg fuer jeden Text mit Stil: echten Schnitt suchen, was dann
    /// noch fehlt nachbilden. Ohne Stil bleibt es der schlichte Befehl --
    /// so zeichnet jedes bestehende Programm wie zuvor.
    #[allow(clippy::too_many_arguments)]
    fn text_emit(&mut self, x: i32, y: i32, s: String, sz: i32, c: i64, font: i64, spacing: f32, stil: u8) {
        let s = self.visuell_string(s);
        let (h, emu) = self.schnitt(font, stil);
        let emu = emu | (stil & (crate::schnitt::UNTER | crate::schnitt::DURCH));
        self.glyphen_pruefen(h, &s);
        if emu == 0 { self.emit(Cmd::Text(x, y, s, sz, col(c), h, spacing)); }
        else { self.emit(Cmd::TextStil(x, y, s, sz, col(c), h, spacing, emu)); }
    }

    /// Den fetten/kursiven Schnitt zu Font `basis` laden (einmal, dann aus
    /// dem Vorrat) -> (Handle, Bits, die nachgebildet werden muessen).
    /// Fehlt fett+kursiv als Datei, wird der fette genommen und nur die
    /// Neigung nachgebildet -- ein echter fetter Schnitt schraeg gestellt
    /// sieht naeher am Ziel aus als ein doppelt gezeichneter.
    pub fn schnitt(&mut self, basis: i64, stil: u8) -> (i64, u8) {
        use crate::schnitt::{FETT, KURSIV, SCHNITT};
        let s = stil & SCHNITT;
        if s == 0 { return (basis, 0); }
        if let Some(&v) = self.schnitte.get(&(basis, s)) { return v; }
        let mut ergebnis = (basis, s);
        let herkunft = if basis >= 0 { self.font_herkunft.get(basis as usize).cloned() } else { None };
        if let Some((pfad, zeichen, groesse)) = herkunft {
            if !pfad.is_empty() {
                let versuche: Vec<u8> = if s == FETT | KURSIV { vec![FETT | KURSIV, FETT, KURSIV] } else { vec![s] };
                'suche: for v in versuche {
                    let kandidaten = match pfad.strip_prefix(EINGEBAUT_VORSATZ) {
                        // Eingebaut: die Familie hat alle vier Schnitte
                        Some(name) => {
                            let familie = name.split('-').next().unwrap_or(name);
                            let endung = match v { FETT => "-fett", KURSIV => "-kursiv", _ => "-fett-kursiv" };
                            vec![format!("{}{}{}", EINGEBAUT_VORSATZ, familie, endung)]
                        }
                        None => crate::schnitt::schnitt_kandidaten(&pfad, v),
                    };
                    for kand in kandidaten {
                        if !kand.starts_with(EINGEBAUT_VORSATZ) && !std::path::Path::new(&kand).exists() { continue; }
                        let rl = &mut self.rl;
                        let thread = &self.thread;
                        if let Ok(f) = schrift_laden(rl, thread, &kand, groesse, &zeichen) {
                            unsafe { raylib::ffi::SetTextureFilter(f.texture, 1 /*BILINEAR*/); }
                            self.font_glyphs.push(glyph_menge(&f));
                            self.fonts.push(f);
                            self.font_frei.push(false);
                            let fs = self.font_sizes.get(basis as usize).copied().unwrap_or(groesse);
                            self.font_sizes.push(fs);
                            self.font_herkunft.push((kand.clone(), zeichen.clone(), groesse));
                            crate::formung::schrift_merken((self.font_herkunft.len() - 1) as i64, &kand);
                            ergebnis = ((self.fonts.len() - 1) as i64, s & !v);
                            break 'suche;
                        }
                    }
                }
            }
        }
        self.schnitte.insert((basis, s), ergebnis);
        ergebnis
    }

    /// Wie `schnitt`, aber ohne zu laden -- fuer das Messen (`&self`). Ist
    /// der Schnitt noch nicht gesucht, misst es wie der Ersatz; das naechste
    /// Bild zeichnet dann ohnehin mit dem geladenen.
    /// Handle des geladenen Schnitts (oder `basis`) -- fuer die gui, die mit
    /// dem Handle misst.
    pub fn schnitt_von(&self, basis: i64, stil: u8) -> i64 { self.schnitt_da(basis, stil).0 }

    fn schnitt_da(&self, basis: i64, stil: u8) -> (i64, u8) {
        let s = stil & crate::schnitt::SCHNITT;
        if s == 0 { return (basis, 0); }
        self.schnitte.get(&(basis, s)).copied().unwrap_or((basis, s))
    }

    /// FONT_STYLE(font, stil$) -> Handle des echten Schnitts, oder `font`
    /// selbst, wenn es keinen gibt. Fuer SETFONT/GUI_SET_FONT.
    pub fn font_schnitt(&mut self, basis: i64, stil: u8) -> Result<(i64, bool), String> {
        self.font_handle_ok(basis, "FONT_STYLE")?;
        let (h, emu) = self.schnitt(basis, stil);
        Ok((h, emu == 0))
    }

    /// Breite mit Stil: der echte Schnitt, wenn geladen, sonst die Grundschrift
    /// plus der Versatz des Ersatz-Fetts. Kursiv und Linien aendern die
    /// Breite nicht.
    /// Wie oft schon Glyphen nachgeladen wurden -- aendert er sich, misst
    /// derselbe Text womoeglich anders (ein Emoji kam erst als `?`).
    pub fn schrift_stand(&self) -> u64 { self.schrift_stand }

    pub fn text_width_stil(&self, s: &str, size: i32, font: i64, stil: u8) -> i32 {
        let size = size.max(1);
        let (h, emu) = self.schnitt_da(font, stil);
        let mut b = self.breite_mit(h, s, size as f32);
        if emu & crate::schnitt::FETT != 0 && !s.is_empty() { b += crate::schnitt::fett_versatz(size as f32); }
        b.ceil() as i32
    }

    /// TEXTROT(x, y, s$, winkel[, skala[, farbe]]) -- Text ZENTRIERT auf
    /// (x, y), um das Zentrum gedreht (Grad, Konvention wie DRAWIMAGEROT)
    /// und skaliert. Nutzt aktiven Font/Groesse/Spacing; Position laeuft
    /// durch die Camera (w2s) wie TEXT.
    pub fn text_rot(&mut self, x: i32, y: i32, s: String, angle_deg: f32, scale: f32, c: i64) {
        let (x, y) = self.w2s(x, y);
        let s = self.visuell_string(s);
        let font = self.font_fuer_gedreht(&s);
        self.emit(Cmd::TextRot(x, y, s, self.text_size, col(c), font,
                               self.text_spacing, angle_deg, scale.max(0.0001)));
    }

    /// Gedrehter Text mit EXPLIZITEM Font-Handle + Groesse.
    ///
    /// Gegenstueck zu `text_styled`: `text_rot` nimmt `active_font`/`text_size`,
    /// womit ein Aufrufer mit eigener Schrift (Modul `chart`) seinen gedrehten
    /// Text in einer ANDEREN Schrift bekaeme als den waagerechten.
    #[allow(clippy::too_many_arguments)]
    pub fn text_rot_styled(&mut self, x: i32, y: i32, s: String, angle_deg: f32,
                           c: i64, font: i64, size: i32) {
        let (x, y) = self.w2s(x, y);
        let s = self.visuell_string(s);
        let font = if font < 0 { self.font_fuer_gedreht(&s) } else { font };
        self.emit(Cmd::TextRot(x, y, s, size.max(1), col(c), font,
                               self.text_spacing, angle_deg, 1.0));
    }

    /// Text mit explizitem Font-Handle + Groesse (umgeht active_font/text_size).
    /// `font` = -1 -> Default-Font. Fuer per-Widget-Styling (Modul `gui`).
    pub fn text_styled(&mut self, x: i32, y: i32, s: String, c: i64, font: i64, size: i32) {
        let (x, y) = self.w2s(x, y);
        // Auch hier ausweichen: ein Widget ohne eigene Schrift (font = -1)
        // zeigt sonst "K?ln" in der Tabelle.
        let s = self.visuell_string(s);
        self.glyphen_pruefen(font, &s);
        self.emit(Cmd::Text(x, y, s, size.max(1), col(c), font, self.text_spacing));
    }

    /// `text_styled` mit Stil (Bits aus `schnitt`) -- fuer die gui.
    #[allow(clippy::too_many_arguments)]
    pub fn text_styled_stil(&mut self, x: i32, y: i32, s: String, c: i64, font: i64, size: i32, stil: u8) {
        if stil == 0 { return self.text_styled(x, y, s, c, font, size); }
        let (x, y) = self.w2s(x, y);
        let sp = self.text_spacing;
        self.text_emit(x, y, s, size.max(1), c, font, sp, stil);
    }

    /// Text mit NACHGEBILDETEM Stil, ohne einen echten Schnitt zu suchen --
    /// fuer den formatierten Textbereich: dort misst die Schreibmarke am
    /// ungeformten Text, und ein fetter Schnitt waere breiter.
    #[allow(clippy::too_many_arguments)]
    pub fn text_nachgebildet(&mut self, x: i32, y: i32, s: String, c: i64, font: i64, size: i32, stil: u8) {
        if stil == 0 { return self.text_styled(x, y, s, c, font, size); }
        let (x, y) = self.w2s(x, y);
        let s = self.visuell_string(s);
        self.glyphen_pruefen(font, &s);
        let sp = self.text_spacing;
        self.emit(Cmd::TextStil(x, y, s, size.max(1), col(c), font, sp, stil));
    }

    /// Laedt einen TTF/OTF-Font in der gegebenen Basis-Groesse -> FONT-Handle.
    ///
    /// Mit erweitertem Zeichensatz: raylib backt sonst nur die 95 ASCII-
    /// Glyphen, und jedes deutsche Wort mit Umlaut kaeme als "K?ln" heraus.
    pub fn load_font(&mut self, path: &str, size: i32) -> Result<i64, String> {
        let eingebaut = eingebauter_pfad(path, "LOADFONT")?;
        let resolved = match &eingebaut { Some(e) => e.clone(), None => crate::builtins::resolve_asset_path(path) };
        let path = resolved.as_str();
        let chars = zeichensatz();
        let rl = &mut self.rl;
        let thread = &self.thread;
        if eingebaut.is_none() { crate::builtins::datei_da(path, "LOADFONT")?; }
        let f = schrift_laden(rl, thread, path, size, &chars)
            .map_err(|e| format!("LOADFONT: Font nicht ladbar: {}", e))?;
        Self::keine_ersatzschrift(&f, path)?;
        // Bilinear filtern -> skalierter Text bleibt glatt statt pixelig/jaggy
        // (Default ist Nearest; sichtbar v.a. bei kleiner UI-Schrift).
        unsafe { raylib::ffi::SetTextureFilter(f.texture, 1 /*BILINEAR*/); }
        self.font_glyphs.push(glyph_menge(&f));
        self.fonts.push(f);
        self.font_frei.push(false);
        self.font_sizes.push(size.max(4));   // SETFONT uebernimmt diese Groesse
        self.font_herkunft.push((path.to_string(), chars, size.max(4)));
        crate::formung::schrift_merken((self.font_herkunft.len() - 1) as i64, path);
        Ok((self.fonts.len() - 1) as i64)
    }

    /// LOADFONT(pfad$, groesse, zeichen$): wie `load_font`, aber mit eigener
    /// Zeichenwahl -- Blocknamen ("kyrillisch", "japanisch, emoji") oder die
    /// Zeichen selbst. Ein Spiel mit festen Texten backt so genau das, was
    /// es braucht; ein Programm fuer Japan die Kana und alle Kanji.
    pub fn load_font_mit(&mut self, path: &str, size: i32, zeichen: &str) -> Result<i64, String> {
        let chars = zeichen_aus_namen(zeichen)?;
        let eingebaut = eingebauter_pfad(path, "LOADFONT")?;
        let resolved = match &eingebaut { Some(e) => e.clone(), None => crate::builtins::resolve_asset_path(path) };
        let path = resolved.as_str();
        let rl = &mut self.rl;
        let thread = &self.thread;
        if eingebaut.is_none() { crate::builtins::datei_da(path, "LOADFONT")?; }
        let f = schrift_laden(rl, thread, path, size, &chars)
            .map_err(|e| format!("LOADFONT: Font nicht ladbar: {}", e))?;
        Self::keine_ersatzschrift(&f, path)?;
        unsafe { raylib::ffi::SetTextureFilter(f.texture, 1 /*BILINEAR*/); }
        self.font_glyphs.push(glyph_menge(&f));
        self.fonts.push(f);
        self.font_frei.push(false);
        self.font_sizes.push(size.max(4));
        self.font_herkunft.push((path.to_string(), chars, size.max(4)));
        crate::formung::schrift_merken((self.font_herkunft.len() - 1) as i64, path);
        Ok((self.fonts.len() - 1) as i64)
    }

    /// raylib tauscht eine Schrift, die es nicht lesen kann (eine
    /// Schriftsammlung .ttc, eine kaputte Datei), STILL gegen seine
    /// eingebaute Bitmapschrift -- LOADFONT gab dann ein Handle zurueck, und
    /// der Text erschien in der falschen Schrift ohne jede Meldung.
    fn keine_ersatzschrift(f: &Font, path: &str) -> Result<(), String> {
        let standard = unsafe { raylib::ffi::GetFontDefault() };
        if f.texture.id == standard.texture.id {
            return Err(format!("LOADFONT: Font '{}' nicht ladbar (keine TrueType-/OpenType-Schrift, die raylib lesen kann)", path));
        }
        Ok(())
    }

    /// Eingabemethoden: hat ein gui-Textfeld den Fokus? Dann nimmt dhrt die
    /// Umwandlung selbst (Vorschau im Feld), sonst laeuft sie wie bisher.
    pub fn ime_feld_aktiv(&mut self, an: bool) { crate::ime::feld_aktiv(an); }
    /// Fertige IME-Ergebnisse und die laufende Vorschau (Text, Marke).
    pub fn ime_abholen(&mut self) -> (Vec<String>, Option<(String, i32)>) { crate::ime::abholen() }

    /// Lage des IME-Umwandlungsfensters: an die Schreibmarke des Textfelds
    /// mit Fokus (docs/intern/entwurf-eingabemethoden.md, Weg B). Ohne diesen Ruf
    /// stellt Windows sein Fenster, wohin es will -- meist links oben.
    /// `x`, `y`, `h` in Bildschirm-Pixeln des Programms (vor dem Massstab).
    pub fn ime_position(&mut self, x: i32, y: i32, h: i32) {
        // Gemerkt samt der Flaeche mit Fokus: dieselbe Stelle in einem
        // anderen Fenster ist eine andere Stelle.
        let f = self.fokus_flaeche() as i32;
        if self.ime_zuletzt == Some((x, y, h)) && self.ime_flaeche == f { return; }
        self.ime_zuletzt = Some((x, y, h));
        self.ime_flaeche = f;
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::{HWND, POINT, RECT};
            use windows::Win32::UI::Input::Ime::{
                ImmGetContext, ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionWindow,
                CANDIDATEFORM, CFS_CANDIDATEPOS, CFS_POINT, COMPOSITIONFORM,
            };
            // Hat ein natives Fenster (Weg E) den Fokus, gehoert ihm die
            // Umwandlung -- seine Koordinaten sind die der gui, mal dem
            // Massstab seines Schirms.
            let nativ = self.nativ.iter().find(|p| p.e.fokus).map(|p| (p.f.os_handle(), p.k));
            let handle = match nativ {
                Some((h, _)) => h as *mut std::ffi::c_void,
                None => unsafe { self.rl.get_window_handle() },
            };
            if handle.is_null() { return; }
            let hwnd = HWND(handle);
            let k = match nativ { Some((_, k)) => k, None => self.scale.max(1) as f32 };
            let px = |v: i32| crate::nativfenster::pixel(v, k);
            let punkt = POINT { x: px(x), y: px(y + h) };
            unsafe {
                let ctx = ImmGetContext(hwnd);
                if ctx.is_invalid() { return; }
                let comp = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: px(x), y: px(y) },
                                             rcArea: RECT::default() };
                let _ = ImmSetCompositionWindow(ctx, &comp);
                let kand = CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_CANDIDATEPOS, ptCurrentPos: punkt,
                                           rcArea: RECT::default() };
                let _ = ImmSetCandidateWindow(ctx, &kand);
                let _ = ImmReleaseContext(hwnd, ctx);
            }
        }
    }

    /// Wie `load_font`, aber ohne den Umweg ueber `resolve_asset_path` und mit
    /// Sentinel-Groesse: fuer den per `DHRT_FONT` gesetzten Default-Font.
    fn load_font_ext(&mut self, path: &str, size: i32) -> Result<i64, String> {
        let chars = zeichensatz();
        let rl = &mut self.rl;
        let thread = &self.thread;
        let f = schrift_laden(rl, thread, path, size, &chars)
            .map_err(|e| format!("DHRT_FONT nicht ladbar: {}", e))?;
        unsafe { raylib::ffi::SetTextureFilter(f.texture, 1 /*BILINEAR*/); }
        self.font_glyphs.push(glyph_menge(&f));
        self.fonts.push(f);
        self.font_frei.push(false);
        self.font_sizes.push(0);   // Sentinel: Default-Font wendet seine Groesse NICHT an
        self.font_herkunft.push((path.to_string(), chars, size.max(4)));
        crate::formung::schrift_merken((self.font_herkunft.len() - 1) as i64, path);
        Ok((self.fonts.len() - 1) as i64)
    }
    /// Aktiven Font setzen (-1 = Default). Ungueltige Handles -> Fehler.
    /// Ein per LOADFONT geladener Font setzt zugleich text_size auf seine
    /// Lade-Groesse (so "wirkt" die LOADFONT-Groesse direkt); TEXT_SIZE
    /// danach uebersteuert weiterhin.
    pub fn set_font(&mut self, h: i64) -> Result<(), String> {
        self.font_handle_ok(h, "SETFONT")?;
        self.active_font = h;
        if h >= 0 {
            if let Some(&sz) = self.font_sizes.get(h as usize) {
                if sz > 0 { self.text_size = sz; }
            }
        }
        Ok(())
    }
    pub fn set_text_spacing(&mut self, px: i32) { self.text_spacing = px as f32; }

    pub fn text_width(&self, s: &str) -> i32 {
        // font_fuer: dieselbe Wahl wie beim Zeichnen, sonst misst ein Layout
        // die Standardschrift und bekommt am Ende den Ausweich-Font zu sehen.
        if self.text_stil & crate::schnitt::SCHNITT != 0 {
            return self.text_width_stil(s, self.text_size, self.active_font, self.text_stil);
        }
        self.breite_mit(self.font_fuer(s), s, self.text_size as f32) as i32
    }
    pub fn text_height(&self) -> i32 { self.text_size }

    /// Textbreite bei EXPLIZITER Groesse (statt `text_size`) -- Gegenstueck zu
    /// `text_styled`, das ebenfalls an `text_size` vorbeischreibt. Ohne das
    /// koennte ein Aufrufer mit eigener Schriftgroesse (Modul `chart`) seinen
    /// Text nicht mittig setzen.
    /// Textbreite bei expliziter Groesse UND explizitem Font-Handle.
    ///
    /// Gegenstueck zu `text_styled`, das ebenfalls ein Handle nimmt:
    /// `font` >= 0 ist ein geladener Font, -1 die Standardschrift. Wichtig,
    /// weil `text_width_at` mit dem AKTIVEN Font misst -- wer einem einzelnen
    /// Element eine eigene Schrift gegeben hat (Modul `gui`: GUI_SET_FONT),
    /// bekaeme sonst die Breite einer ANDEREN Schrift, und alles was darauf
    /// zentriert oder beschnitten wird saesse schief.
    /// Gerade aktive Schrift (-1 = Standardschrift). Wer mit explizitem
    /// Handle zeichnet, aber "wie global eingestellt" meint, braucht sie.
    pub fn active_font(&self) -> i64 { self.active_font }

    pub fn text_width_in(&self, s: &str, size: i32, font: i64) -> i32 {
        let size = size.max(1);
        self.breite_mit(font, s, size as f32) as i32
    }

    /// Breite als Kommazahl mit einem FESTEN, geladenen Font. So gemessen ist
    /// sie additiv -- Breite(a + b) = Breite(a) + Abstand + Breite(b), wie
    /// raylib misst (Summe der Zeichen, Abstand zwischen ihnen) --, und eine
    /// lange Zeile laesst sich Stueck fuer Stueck vermessen statt je Stueck
    /// ihren ganzen Vorspann. `None`, wenn der Font vom Text abhinge
    /// (eingebaute Schrift: Ausweich bei Umlauten) oder ein Stil anders misst.
    pub fn text_breite_fest(&self, s: &str, size: i32, font: i64) -> Option<f32> {
        if font < 0 || self.text_stil & crate::schnitt::SCHNITT != 0 { return None; }
        Some(self.breite_mit(font, s, size.max(1) as f32))
    }
    pub fn zeichenabstand(&self) -> f32 { self.text_spacing }

    pub fn text_width_at(&self, s: &str, size: i32) -> i32 {
        let size = size.max(1);
        self.breite_mit(self.font_fuer(s), s, size as f32) as i32
    }

    // Bewusst NICHT uebernommen: animierte GIFs (`LoadImageAnim`). raylib haengt
    // die weiteren Bilder an `image.data` an, laesst `width`/`height` aber bei
    // EINEM Bild -- eine Textur daraus zeigt nur Bild 0. Korrigieren liesse sich
    // das nur, indem man `height` im Bild-Struct ueberschreibt; raylib-rs macht
    // `Image` dafuer aber ausdruecklich `readonly` (kein DerefMut, innerer Wert
    // `pub(crate)`, kein Konstruktor aus einer rohen ffi::Image). Der einzige Weg
    // waere rohes FFI am Wrapper vorbei -- genau das Muster, das hier schon
    // einmal einen Use-after-free verursacht hat (siehe MODEL_ANIMATE). Fuer
    // Animationen gibt es den Sprite-Blatt-Weg (ATLAS_*, `sprite`-Modul, der
    // Sprite-Editor exportiert Blaetter) -- der ist ohnehin der schnellere.

    // Bewusst NICHT uebernommen: raylibs `GetClipboardImage` ist ausdruecklich
    // Windows-only ("Do not use if you plan to compile to other platforms").
    // Ein Builtin, das nur auf einem der drei unterstuetzten Systeme etwas tut,
    // waere ein Rueckschritt gegenueber der Cross-Platform-Arbeit -- und CLIPBOARD_GET
    // (Text) funktioniert ueberall.

    /// LOADFONT_IMAGE(bild, trennfarbe, erstes_zeichen) -> FONT: Bitmap-Font
    /// aus einem PNG. Die Zeichen stehen nebeneinander, durch `trennfarbe`
    /// getrennt -- das klassische Verfahren fuer Pixel-Schriften, die
    /// LOADFONT (TTF) nicht scharf hinbekommt.
    pub fn load_font_image(&mut self, img: i64, key: i64, first: i64) -> Result<i64, String> {
        let src = self.src_image(img, "LOADFONT_IMAGE")?;
        let f = self.rl.load_font_from_image(&self.thread, &src, col(key), first as i32)
            .map_err(|e| format!("LOADFONT_IMAGE: {}", e))?;
        // Nearest lassen: Pixel-Schrift soll pixelig bleiben (anders als bei
        // LOADFONT, wo bilinear die skalierte TTF-Schrift glaettet).
        let size = f.baseSize.max(4);
        // Die Zeichenliste laeuft parallel zu `fonts` -- fehlte sie hier,
        // zeigte jede spaeter geladene Schrift auf die Liste ihres Vorgaengers.
        self.font_glyphs.push(glyph_menge(&f));
        self.fonts.push(f);
        self.font_frei.push(false);
        self.font_herkunft.push((String::new(), String::new(), 0));
        self.font_sizes.push(size);
        Ok((self.fonts.len() - 1) as i64)
    }
    /// LOADFONT_SDF: die Schrift als Abstandsfeld backen. Gezeichnet wird sie
    /// mit einem Shader, der die Kante bei jeder Groesse scharf haelt --
    /// eine gewoehnliche Schrift verschwimmt, sobald sie groesser gezeichnet
    /// wird, als sie gebacken wurde (Titel, Kamera-Zoom).
    /// Ohne `zeichen` ASCII und Latin-1 samt Euro: das Backen kostet je
    /// Zeichen deutlich mehr als bei LOADFONT; was fehlt, kommt wie immer
    /// aus der Ausweich-Schrift (dann ohne Abstandsfeld).
    pub fn load_font_sdf(&mut self, path: &str, size: i32, zeichen: Option<&str>) -> Result<i64, String> {
        let chars = match zeichen {
            Some(z) => zeichen_aus_namen(z)?,
            None => (32u32..127).chain(0xA0..=0xFF).filter_map(char::from_u32)
                .chain("€–—„“”‘’…•".chars()).collect(),
        };
        let eingebaut = eingebauter_pfad(path, "LOADFONT_SDF")?;
        let resolved = match &eingebaut { Some(e) => e.clone(), None => crate::builtins::resolve_asset_path(path) };
        let path = resolved.as_str();
        if eingebaut.is_none() { crate::builtins::datei_da(path, "LOADFONT_SDF")?; }
        let (daten, _) = schrift_daten(path).map_err(|e| format!("LOADFONT_SDF: Font nicht ladbar: {}", e))?;
        let size = size.clamp(8, 256);
        crate::schriftpruefung::backbar(&daten, size, &chars)
            .map_err(|e| format!("LOADFONT_SDF: Font nicht ladbar: '{}': {}", path, e))?;
        let cps: Vec<i32> = chars.chars().map(|c| c as i32).collect();
        let roh = unsafe {
            use raylib::ffi;
            let mut n = 0i32;
            let glyphen = ohne_warnungen(|| ffi::LoadFontData(daten.as_ptr(), daten.len() as i32, size,
                cps.as_ptr(), cps.len() as i32, 2 /*FONT_SDF*/, &mut n));
            if glyphen.is_null() || n <= 0 {
                return Err(format!("LOADFONT_SDF: Font '{}' nicht ladbar (keine TrueType-/OpenType-Schrift, die raylib lesen kann)", path));
            }
            let mut recs: *mut ffi::Rectangle = std::ptr::null_mut();
            // Kein Rand im Atlas: die Glyphen tragen ihn schon (FONT_SDF_CHAR_PADDING).
            let atlas = ffi::GenImageFontAtlas(glyphen, &mut recs, n, size, 0, 1);
            let tex = ffi::LoadTextureFromImage(atlas);
            ffi::UnloadImage(atlas);
            ffi::SetTextureFilter(tex, 1 /*BILINEAR*/);
            ffi::Font { baseSize: size, glyphCount: n, glyphPadding: 0, texture: tex, recs, glyphs: glyphen }
        };
        let f = unsafe { Font::from_raw(roh) };
        if self.sdf_shader.is_none() {
            let fs = fuer_ziel_uebersetzen(SDF_FS);
            let sh = shader_aus_quelltext(None, Some(&fs));
            if !sh.is_shader_valid() || sh.id == unsafe { raylib::ffi::rlGetShaderIdDefault() } {
                return Err("LOADFONT_SDF: der Schrift-Shader liess sich nicht uebersetzen".into());
            }
            self.sdf_shader = Some(sh);
        }
        let nr = self.fonts.len();
        if let Some(sh) = &self.sdf_shader { sdf::anmelden(*sh.as_ref(), nr); }
        self.font_glyphs.push(glyph_menge(&f));
        self.fonts.push(f);
        self.font_frei.push(false);
        self.font_sizes.push(size);
        // Kein Pfad: ein fetter Schnitt waere eine gewoehnliche Schrift und
        // saehe gross gezeichnet verschwommen aus; nachgebildet wird er ueber
        // denselben Shader.
        self.font_herkunft.push((String::new(), String::new(), 0));
        Ok(nr as i64)
    }

    /// Handle pruefen: -1 = eingebaute Schrift, sonst eine geladene.
    fn font_handle_ok(&self, h: i64, fn_: &str) -> Result<(), String> {
        if h == -1 { return Ok(()); }
        griff(fn_, "FONT", "FONT_FREE", h, &self.font_frei).map(|_| ())
    }

    /// FONT_HAS_GLYPH: hat die Schrift selbst ein Zeichen dafuer? Dieselbe
    /// Frage, mit der das Zeichnen entscheidet, ob es die Ausweich-Schrift
    /// nimmt.
    pub fn font_has_glyph(&self, h: i64, c: char) -> Result<bool, String> {
        self.font_handle_ok(h, "FONT_HAS_GLYPH")?;
        Ok(self.font_hat(h, c as u32))
    }

    /// FONT_GLYPH_WIDTH: Vorschub eines Zeichens bei `size` Punkten -- so weit
    /// rueckt TEXT nach diesem Zeichen weiter (ohne den Abstand zum naechsten).
    /// Gemessen wie TEXT_WIDTH, also auch ueber die Ausweich-Schrift.
    pub fn font_glyph_width(&self, h: i64, c: char, size: f32) -> Result<f64, String> {
        self.font_handle_ok(h, "FONT_GLYPH_WIDTH")?;
        let w = self.breite_mit(h, &c.to_string(), size);
        Ok(((w as f64) * 1000.0).round() / 1000.0)
    }

    /// FONT_TO_IMAGE: die Zeichen `erstes`..`letztes` als Bild im Format von
    /// LOADFONT_IMAGE -- jedes in seinem Feld (Breite = Vorschub, Hoehe =
    /// Grundgroesse) auf durchsichtigem Grund, getrennt und umrandet von
    /// Magenta (&HFF00FF). So wird aus einer Vektorschrift eine Pixelschrift,
    /// die man nachbearbeiten und mit LOADFONT_IMAGE(bild, &HFF00FF, erstes)
    /// wieder laden kann.
    pub fn font_to_image(&mut self, h: i64, erstes: u32, letztes: u32) -> Result<i64, String> {
        use raylib::ffi;
        self.font_handle_ok(h, "FONT_TO_IMAGE")?;
        if erstes > letztes || letztes - erstes >= 256 || char::from_u32(erstes).is_none() {
            return Err(format!("FONT_TO_IMAGE: die Zeichen {}..{} gehen nicht -- hoechstens 256, das erste nicht nach dem letzten (so viele liest LOADFONT_IMAGE)", erstes, letztes));
        }
        let f: ffi::Font = match self.font_von(h) {
            Some(f) => *f.as_ref(),
            None => unsafe { ffi::GetFontDefault() },
        };
        let ist_sdf = sdf::ist(h);
        let hoehe = f.baseSize.max(1);
        // Die Punkte kommen aus den Zeichenbildern, die raylib zu jeder
        // Schrift im Speicher haelt (GlyphInfo.image) -- NICHT aus dem Atlas
        // in der Grafikkarte: den zurueckzulesen ging unter OpenGL ES (GLES-
        // Bau, Raspberry Pi) nicht, ein Grauwert-Atlas laesst sich dort nicht
        // als Farbziel lesen, und das Bild blieb leer.
        let zeichen_punkte = |g: &ffi::GlyphInfo| -> (Vec<ffi::Color>, i32, i32) {
            let bild = g.image;
            if bild.data.is_null() || bild.width <= 0 || bild.height <= 0 { return (Vec::new(), 0, 0); }
            unsafe {
                let p = ffi::LoadImageColors(bild);
                let v = std::slice::from_raw_parts(p, (bild.width * bild.height) as usize).to_vec();
                ffi::UnloadImageColors(p);
                (v, bild.width, bild.height)
            }
        };
        // Je Zeichen: Feldbreite und seine Punkte.
        let mut felder = Vec::new();
        for cp in erstes..=letztes {
            let i = unsafe { ffi::GetGlyphIndex(f, cp as i32) }.max(0) as usize;
            let (g, r) = unsafe { (*f.glyphs.add(i), *f.recs.add(i)) };
            let vorschub = if g.advanceX > 0 { g.advanceX } else { r.width as i32 };
            felder.push((vorschub.max(1), g, zeichen_punkte(&g)));
        }
        // Zeilen bis etwa 1024 Punkte breit, 1 Punkt Magenta dazwischen.
        let mut zeilen: Vec<Vec<usize>> = vec![Vec::new()];
        let mut x = 1;
        for (k, (w, _, _)) in felder.iter().enumerate() {
            if x + w + 1 > 1024 && !zeilen.last().unwrap().is_empty() { zeilen.push(Vec::new()); x = 1; }
            zeilen.last_mut().unwrap().push(k);
            x += w + 1;
        }
        let breite = zeilen.iter().map(|z| 1 + z.iter().map(|&k| felder[k].0 + 1).sum::<i32>()).max().unwrap_or(2);
        let gesamt_h = 1 + zeilen.len() as i32 * (hoehe + 1);
        let mut px = vec![[255u8, 0, 255, 255]; (breite * gesamt_h) as usize];
        for (zi, zeile) in zeilen.iter().enumerate() {
            let y0 = 1 + zi as i32 * (hoehe + 1);
            let mut x0 = 1;
            for &k in zeile {
                let (w, g, (quelle, qw, qh)) = &felder[k];
                let (w, g, qw, qh) = (*w, *g, *qw, *qh);
                for yy in 0..hoehe { for xx in 0..w { px[((y0 + yy) * breite + x0 + xx) as usize] = [0, 0, 0, 0]; } }
                for sy in 0..qh {
                    for sx in 0..qw {
                        let (dx, dy) = (g.offsetX + sx, g.offsetY + sy);
                        if dx < 0 || dy < 0 || dx >= w || dy >= hoehe { continue; }   // im eigenen Feld bleiben
                        let q = quelle[(sy * qw + sx) as usize];
                        let a = if ist_sdf { ((q.a as i32 - 128) * 4 + 128).clamp(0, 255) as u8 } else { q.a };
                        if a == 0 { continue; }
                        let (rr, gg, bb) = if ist_sdf { (255, 255, 255) } else { (q.r, q.g, q.b) };
                        px[((y0 + dy) * breite + x0 + dx) as usize] = [rr, gg, bb, a];
                    }
                }
                x0 += w + 1;
            }
        }
        let img = Image::gen_image_color(breite, gesamt_h, Color::new(0, 0, 0, 0));
        let bytes: Vec<u8> = px.into_iter().flatten().collect();
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), img.data as *mut u8, bytes.len()); }
        self.push_tex_from_image(img)
    }

    /// TEXT_LINE_SPACING(px): Zeilenabstand fuer mehrzeiligen Text.
    pub fn text_line_spacing(&mut self, px: i64) {
        self.rl.set_text_line_spacing(px.clamp(0, 4096) as i32);
    }

    /// LOADIMAGE: ein Bild fuer das Programm (der Cache gibt fuer denselben
    /// Pfad dasselbe Handle -- IMAGE_FREE gibt es dann fuer alle frei).
    pub fn load_texture(&mut self, path: &str) -> Result<i64, String> {
        let h = self.load_texture_intern(path)?;
        self.bild_vom_programm.insert(h);
        Ok(h)
    }

    /// Ein Bild laden oder aus dem Cache nehmen, ohne es dem Programm
    /// zuzuschreiben (ein Atlas laedt sein Blatt so).
    fn load_texture_intern(&mut self, path: &str) -> Result<i64, String> {
        let resolved = crate::builtins::resolve_asset_path(path);
        let path = resolved.as_str();
        // Der Cache gilt, solange die Datei dieselbe ist. Wer sie neu
        // schreibt und wieder laedt, bekam sonst still das alte Bild
        // (Buch "Kleine Wunder", Kapitel 23: ein Ordner, der beobachtet
        // wird). Das alte Handle bleibt gueltig fuer den, der es hat.
        let stand = std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()));
        // Ohne Ausrichtung geladen ist ein anderes Bild (IMAGE_SET_AUTO_ORIENT
        // dazwischen gab sonst das alte zurueck).
        let roh = !crate::exif::ausrichten_an();
        let schluessel = |p: &str| if roh { format!("{}|roh", p) } else { p.to_string() };
        if let Some(&h) = self.image_cache.get(&schluessel(path)) {
            match (self.bild_stand.get(&h), stand) {
                (Some(alt), Some(jetzt)) if *alt != jetzt => {}
                _ => return Ok(h),
            }
        }
        // CPU-Image laden (fuer imgfx) + GPU-Textur daraus.
        let (img, bytes) = bild_datei_laden(path)?;
        let tex = self.rl.load_texture_from_image(&self.thread, &img).map_err(|e| format!("LOADIMAGE: {}", e))?;
        self.textures.push(Tex { tex, img });
        self.tex_frei.push(false);
        let h = (self.textures.len() - 1) as i64;
        if crate::svg::ist_svg(&bytes, Some(path)) {
            let ordner = std::path::Path::new(path).parent().map(|o| o.to_path_buf());
            self.svg_anmelden(h as usize, bytes, ordner);
        }
        if let Some(st) = stand { self.bild_stand.insert(h, st); }
        self.image_cache.insert(schluessel(path), h);
        if let Ok(abs) = std::fs::canonicalize(path) {
            self.image_cache.insert(schluessel(&abs.to_string_lossy()), h);
        }
        Ok(h)
    }

    fn push_tex_from_image(&mut self, img: Image) -> Result<i64, String> {
        let tex = self.rl.load_texture_from_image(&self.thread, &img).map_err(|e| format!("IMAGE: {}", e))?;
        self.textures.push(Tex { tex, img });
        self.tex_frei.push(false);
        Ok((self.textures.len() - 1) as i64)
    }

    /// Ein IMAGE-Handle fuer einen Befehl, der es nur merkt (GUI_SET_IMAGE):
    /// lebt es, oder die passende Meldung.
    pub fn bild_pruefen(&self, idx: i64, fn_: &str) -> Result<(), String> {
        if self.tex_ok(idx) { Ok(()) } else { Err(self.tex_fehler(idx, fn_)) }
    }

    /// Lebt dieses IMAGE-Handle noch?
    fn tex_ok(&self, idx: i64) -> bool {
        idx >= 0 && (idx as usize) < self.textures.len() && !self.tex_frei[idx as usize]
    }

    /// Die passende Meldung zu einem nicht benutzbaren Handle. "Freigegeben"
    /// und "gab es nie" sind verschiedene Fehler, und wer den einen fuer den
    /// anderen haelt, sucht an der falschen Stelle.
    fn tex_fehler(&self, idx: i64, fn_: &str) -> String {
        if idx >= 0 && (idx as usize) < self.textures.len() && self.tex_frei[idx as usize] {
            crate::handle::frei_meldung(fn_, "IMAGE", idx, self.bild_frei_durch.get(&idx).copied().unwrap_or("IMAGE_FREE"))
        } else {
            crate::handle::ungueltig(fn_, "IMAGE", idx)
        }
    }

    /// Ein Bild freigeben (IMAGE_FREE).
    ///
    /// Der Platz wird nicht neu vergeben: ein stehengebliebenes Handle soll
    /// sich melden statt still auf ein fremdes Bild zu zeigen. Zurueck bleibt
    /// ein 1x1-Platzhalter -- das eigentliche Bild und seine GPU-Textur sind
    /// weg, sobald das alte `Tex` fallengelassen wird.
    ///
    /// Eine Textur, die per MODEL_TEXTURE/MODEL_TEXTURE_NORMAL in einem
    /// Modell steckt, haelt das Modell nur als GL-ID (raylibs Texture2D ist
    /// ein Struct ohne Zaehlung). Beim Abraeumen loest `textur_abraeumen`
    /// diese Verbindung: das Modell zeigt dann die weisse Standardtextur.
    /// Bis 2026.54 zeigte es auf die freigegebene ID -- und damit auf das
    /// naechste Bild, das sie bekam (Bericht 3, D1).
    pub fn image_free(&mut self, idx: i64) -> Result<(), String> {
        if idx >= 0 { crate::bildschaerfe::abmelden(idx as usize); }
        if let Some(frei) = self.bild_besitzer.get(&idx) {
            if !(idx >= 0 && self.tex_frei.get(idx as usize) == Some(&true)) {
                return Err(format!("IMAGE_FREE: das Bild {} gehoert einem anderen Handle -- es geht mit {} weg", idx, frei));
            }
        }
        self.bild_freigeben(idx)
    }

    /// Ein Bild gehoert ab jetzt einem anderen Handle (VIDEO, WEBCAM).
    pub fn bild_besitzer_setzen(&mut self, idx: i64, frei: &'static str) {
        self.bild_besitzer.insert(idx, frei);
    }

    /// Ein Bild, das einem anderen Handle gehoert, mit ihm freigeben.
    pub fn bild_freigeben_durch(&mut self, idx: i64, frei: &'static str) -> Result<(), String> {
        self.bild_besitzer.remove(&idx);
        self.bild_frei_durch.insert(idx, frei);
        self.bild_freigeben(idx)
    }

    fn bild_freigeben(&mut self, idx: i64) -> Result<(), String> {
        // Freigeben ist still, auch doppelt (die Handle-Regel, CLAUDE.md);
        // bis 2026.53 war das zweite IMAGE_FREE ein Fehler.
        if idx >= 0 && (idx as usize) < self.textures.len() && self.tex_frei[idx as usize] { return Ok(()); }
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_FREE")); }
        let i = idx as usize;
        // Aus dem Pfad-Cache werfen: sonst gibt LOADIMAGE fuer denselben Pfad
        // weiter dieses Handle heraus, und der naechste Aufruf haette ein
        // freigegebenes Bild in der Hand.
        self.image_cache.retain(|_, h| *h != idx);
        self.tex_frei[i] = true;
        // Steht in diesem Bild schon etwas zum Zeichnen an, kann es dieses
        // Bild brauchen: dann erst nach dem FLIP abraeumen (`tex_abraeumen`).
        let ansteht = self.layers.iter().any(|l| !l.cmds.is_empty())
            || self.render_targets.iter().any(|r| !r.cmds.is_empty())
            || !self.cmds3d.is_empty();
        if ansteht {
            self.tex_abraeumen.push(i);
            return Ok(());
        }
        self.textur_abraeumen(i)
    }

    /// Die Textur eines freigegebenen Platzes durch einen 1x1-Platzhalter
    /// ersetzen -- erst damit sind Bild und GPU-Textur wirklich weg.
    fn textur_abraeumen(&mut self, i: usize) -> Result<(), String> {
        self.textur_aus_modellen(self.textures[i].tex.id);
        let leer = Image::gen_image_color(1, 1, Color::new(0, 0, 0, 0));
        let tex = self.rl.load_texture_from_image(&self.thread, &leer)
            .map_err(|e| format!("IMAGE_FREE: {}", e))?;
        self.textures[i] = Tex { tex, img: leer };
        Ok(())
    }

    /// Jede Materialkarte eines Modells, die diese GL-Textur zeigt, bekommt
    /// raylibs weisse Standardtextur -- die ID wird gleich frei und dann an
    /// ein anderes Bild vergeben.
    fn textur_aus_modellen(&mut self, gl_id: u32) {
        if gl_id == 0 { return; }
        let standard = unsafe { raylib::ffi::rlGetTextureIdDefault() };
        for m in self.models.iter_mut() {
            unsafe {
                let mdl: &mut raylib::ffi::Model = m.as_mut();
                if mdl.materials.is_null() { continue; }
                for k in 0..mdl.materialCount as isize {
                    let mat = &mut *mdl.materials.offset(k);
                    if mat.maps.is_null() { continue; }
                    // raylib legt MAX_MATERIAL_MAPS (12) Karten je Material an.
                    for j in 0..12isize {
                        let karte = &mut *mat.maps.offset(j);
                        if karte.texture.id == gl_id {
                            karte.texture.id = standard;
                            karte.texture.width = 1;
                            karte.texture.height = 1;
                            karte.texture.mipmaps = 1;
                        }
                    }
                }
            }
        }
    }

    /// Die Punkte eines Bildes als RGBA (Zeile fuer Zeile) -- fuer PDF_IMAGE.
    pub fn image_rgba(&self, idx: i64, fn_: &str) -> Result<(Vec<u8>, u32, u32), String> {
        bild_rgba(self.src_image(idx, fn_)?, fn_)
    }

    fn src_image(&self, idx: i64, fn_: &str) -> Result<Image, String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, fn_)); }
        Ok(self.textures[idx as usize].img.clone())
    }

    // --- imgfx (immutable: liefern neues IMAGE-Handle) ---
    pub fn image_scale(&mut self, idx: i64, w: i32, h: i32) -> Result<i64, String> {
        skalier_mass_pruefen(w, h)?;
        let img = bild_skaliert(self.src_image(idx, "IMAGE_SCALE")?, w, h, None)?;
        self.push_tex_from_image(img)
    }
    /// IMAGE_SCALE mit Filter (`lanczos`, `bikubisch`, `box`, `hamming`,
    /// `linear`): gerechnet wie Pillows `Image.resize` (resample.rs), nicht
    /// mit raylibs stb_image_resize -- ein Muster aus einem Foto haengt an
    /// diesen Zahlen. Ohne Filter bleibt es bei raylibs Glaetten.
    pub fn image_scale_filter(&mut self, idx: i64, w: i32, h: i32, filter: crate::resample::Filter) -> Result<i64, String> {
        skalier_mass_pruefen(w, h)?;
        let img = bild_skaliert(self.src_image(idx, "IMAGE_SCALE")?, w, h, Some(filter))?;
        self.push_tex_from_image(img)
    }
    /// IMAGE_ENHANCE: Helligkeit, Kontrast, Saettigung wie Pillows
    /// `ImageEnhance` (1.0 = unveraendert, 0.0 = schwarz / grau / Graustufen).
    pub fn image_enhance(&mut self, idx: i64, art: crate::resample::Anpassung, faktor: f64) -> Result<i64, String> {
        let (px, b, hh) = self.image_rgba(idx, "IMAGE_ENHANCE")?;
        let neu = crate::resample::anpassen(&px, art, faktor);
        self.bild_aus_rgba(&neu, b as i32, hh as i32, "IMAGE_ENHANCE")
    }
    /// Ein neues IMAGE aus RGBA-Bytes (Zeile fuer Zeile).
    fn bild_aus_rgba(&mut self, px: &[u8], w: i32, h: i32, fn_: &str) -> Result<i64, String> {
        let img = Image::gen_image_color(w, h, Color::new(0, 0, 0, 0));
        let n = (w.max(0) as usize) * (h.max(0) as usize) * 4;
        if px.len() != n { return Err(format!("{}: {} Bytes statt {}", fn_, px.len(), n)); }
        unsafe { std::slice::from_raw_parts_mut(img.data as *mut u8, n) }.copy_from_slice(px);
        self.push_tex_from_image(img)
    }
    /// IMAGE_SCALE_NN: Skalieren OHNE Interpolation (Nearest-Neighbour).
    /// `IMAGE_SCALE` glaettet bilinear -- fuer Pixelgrafik ist das falsch: aus
    /// harten Kanten werden Farbverlaeufe, ein 8x8-Sprite auf 32x32 ist danach
    /// matschig statt gross. Diese Variante behaelt die Bloecke.
    pub fn image_scale_nn(&mut self, idx: i64, w: i32, h: i32) -> Result<i64, String> {
        if w <= 0 || h <= 0 { return Err("IMAGE_SCALE_NN: w und h muessen > 0 sein".into()); }
        Self::check_gentex_dims("IMAGE_SCALE_NN", w, h)?;
        let mut img = self.src_image(idx, "IMAGE_SCALE_NN")?;
        img.resize_nn(w, h);
        self.push_tex_from_image(img)
    }
    pub fn image_rotate(&mut self, idx: i64, degrees: f32) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_ROTATE")?;
        // Vielfache von 90 Grad drehen exakt wie IMAGE_ROTATE_CW/_CCW -- das
        // Neuabtasten verlor dort einen Streifen und verschob das Bild
        // (Bericht 3, F1). Nur andere Winkel tasten neu ab.
        let d = (degrees as f64).rem_euclid(360.0);
        let viertel = (d / 90.0).round();
        if (d - viertel * 90.0).abs() < 1e-6 {
            match viertel as i64 % 4 {
                1 => img.rotate_cw(),
                2 => { img.rotate_cw(); img.rotate_cw(); }
                3 => img.rotate_ccw(),
                _ => {}
            }
        } else {
            img.rotate(degrees as i32);
        }
        self.push_tex_from_image(img)
    }
    /// IMAGE_ROTATE_CW / IMAGE_ROTATE_CCW: EXAKTE Vierteldrehung.
    ///
    /// `IMAGE_ROTATE` rechnet trigonometrisch und tastet dabei neu ab -- fuer
    /// Pixelgrafik ist das falsch, und zwar auch bei 90 Grad: gemessen an
    /// einem 16x16-Bild mit vier Eckpunkten verschwinden nach
    /// `IMAGE_ROTATE(b, 90.0)` ALLE vier, und selbst die einfarbige Flaeche
    /// kommt verwaschen zurueck (0x141414 -> 0x131413). Dieselbe Falle wie
    /// `IMAGE_SCALE` gegen `IMAGE_SCALE_NN`, nur faellt sie hier noch mehr
    /// auf, weil eine Vierteldrehung eigentlich verlustfrei ist.
    ///
    /// raylib hat dafuer eigene Funktionen (`ImageRotateCW`/`CCW`), die die
    /// Punkte nur UMSORTIEREN. Breite und Hoehe tauschen dabei.
    pub fn image_rotate_cw(&mut self, idx: i64) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_ROTATE_CW")?;
        img.rotate_cw();
        self.push_tex_from_image(img)
    }
    pub fn image_rotate_ccw(&mut self, idx: i64) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_ROTATE_CCW")?;
        img.rotate_ccw();
        self.push_tex_from_image(img)
    }
    pub fn image_flip(&mut self, idx: i64, fx: bool, fy: bool) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_FLIP")?;
        if fx { img.flip_horizontal(); }
        if fy { img.flip_vertical(); }
        self.push_tex_from_image(img)
    }
    pub fn image_tint(&mut self, idx: i64, color: i64) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_TINT")?;
        img.color_tint(col(color));
        self.push_tex_from_image(img)
    }
    pub fn image_copy(&mut self, idx: i64) -> Result<i64, String> {
        let img = self.src_image(idx, "IMAGE_COPY")?;
        self.push_tex_from_image(img)
    }
    pub fn image_crop(&mut self, idx: i64, x: i32, y: i32, w: i32, h: i32) -> Result<i64, String> {
        if w <= 0 || h <= 0 { return Err("IMAGE_CROP: w und h muessen > 0 sein".into()); }
        let img = bild_zugeschnitten(self.src_image(idx, "IMAGE_CROP")?, x, y, w, h)?;
        self.push_tex_from_image(img)
    }
    pub fn image_resize_canvas(&mut self, idx: i64, w: i32, h: i32, offx: i32, offy: i32, fill: i64) -> Result<i64, String> {
        if w <= 0 || h <= 0 { return Err("IMAGE_RESIZE_CANVAS: w und h muessen > 0 sein".into()); }
        Self::check_gentex_dims("IMAGE_RESIZE_CANVAS", w, h)?;
        let mut img = self.src_image(idx, "IMAGE_RESIZE_CANVAS")?;
        // raylibs ImageResizeCanvas rechnet den kopierten Ausschnitt so aus;
        // liegt das Bild ganz neben der neuen Flaeche, wird er leer oder
        // negativ, und memcpy bekam eine negative Laenge (0xC0000005 bei
        // IMAGE_RESIZE_CANVAS(b, 8, 8, 100, 0)). Dann bleibt nur die Fuellfarbe.
        let ausschnitt = |alt: i32, neu: i32, off: i32| {
            let mut n = alt;
            if off < 0 { n += off } else if off + alt > neu { n = neu - off }
            n.min(neu)
        };
        let anders = w != img.width || h != img.height;
        if anders && (ausschnitt(img.width, w, offx) <= 0 || ausschnitt(img.height, h, offy) <= 0) {
            img.resize_canvas(w, h, 0, 0, col(fill));
            img.draw_rectangle(0, 0, w, h, col(fill));
        } else {
            img.resize_canvas(w, h, offx, offy, col(fill));
        }
        self.push_tex_from_image(img)
    }
    pub fn image_blur(&mut self, idx: i64, radius: i32) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_BLUR")?;
        // raylib liest bei einem Radius ueber Breite oder Hoehe hinter das
        // Bild (undefiniert; ab etwa 10000 ein Absturz). Bis dahin ist alles
        // gleich, darueber gibt es nichts Sinnvolles mehr zu verwischen.
        img.blur_gaussian(radius.max(0).min(img.width.min(img.height)));
        self.push_tex_from_image(img)
    }
    /// IMAGE_CONVOLVE(bild, kern): freie Faltung mit einem quadratischen Kern
    /// (3x3, 5x5, ...). Damit sind Schaerfen, Kantenerkennung, Praegen und
    /// eigene Weichzeichner moeglich -- `IMAGE_BLUR` kann nur Gauss.
    /// Der Kern kommt als flaches ARRAY OF FLOAT in Zeilenfolge.
    pub fn image_convolve(&mut self, idx: i64, kernel: &[f64]) -> Result<i64, String> {
        let n = kernel.len();
        let side = (n as f64).sqrt().round() as usize;
        if n == 0 || side * side != n {
            return Err(format!(
                "IMAGE_CONVOLVE: Kern muss quadratisch sein (9 = 3x3, 25 = 5x5, ...), \
hat aber {} Werte", n));
        }
        if side % 2 == 0 {
            return Err(format!(
                "IMAGE_CONVOLVE: Kern-Seitenlaenge muss ungerade sein (3, 5, 7, ...), ist {}",
                side));
        }
        let k: Vec<f32> = kernel.iter().map(|v| if v.is_finite() { *v as f32 } else { 0.0 }).collect();
        let mut img = self.src_image(idx, "IMAGE_CONVOLVE")?;
        img.kernel_convolution(&k)
            .map_err(|e| format!("IMAGE_CONVOLVE: {}", e))?;
        self.push_tex_from_image(img)
    }
    /// IMAGE_ALPHA_MASK(bild, maske): Graustufen der Maske werden zum
    /// Alphakanal -- der uebliche Weg fuer weiche Raender und Uebergaenge.
    pub fn image_alpha_mask(&mut self, idx: i64, mask: i64) -> Result<i64, String> {
        let m = self.src_image(mask, "IMAGE_ALPHA_MASK")?;
        let mut img = self.src_image(idx, "IMAGE_ALPHA_MASK")?;
        img.alpha_mask(&m);
        self.push_tex_from_image(img)
    }
    /// IMAGE_ALPHA_CROP(bild, schwelle): voellig durchsichtigen Rand abschneiden
    /// (Sprites aus einem zu grossen Blatt eng zuschneiden).
    pub fn image_alpha_crop(&mut self, idx: i64, threshold: f64) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_ALPHA_CROP")?;
        img.alpha_crop(if threshold.is_finite() { threshold.clamp(0.0, 1.0) as f32 } else { 0.0 });
        self.push_tex_from_image(img)
    }
    /// IMAGE_ALPHA_PREMULTIPLY(bild): Farbe mit Alpha vormultiplizieren --
    /// beseitigt die dunklen Saeume an weichen Raendern beim Skalieren.
    pub fn image_alpha_premultiply(&mut self, idx: i64) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_ALPHA_PREMULTIPLY")?;
        img.alpha_premultiply();
        self.push_tex_from_image(img)
    }
    /// IMAGE_DITHER(bild, r, g, b, a): Farbtiefe pro Kanal in Bit reduzieren,
    /// mit Floyd-Steinberg-Fehlerverteilung -- der Retro-Look.
    ///
    /// raylib setzt NUR die drei echten 16-Bit-Formate um; bei jeder anderen
    /// Kombination warnt es bloss und laesst das Bild mit ungueltigem Format
    /// zurueck (die Textur wird dann schwarz). Deshalb hier hart abgelehnt --
    /// Validierung gehoert in den Wrapper, nicht ins Backend.
    pub fn image_dither(&mut self, idx: i64, r: i64, g: i64, b: i64, al: i64) -> Result<i64, String> {
        if !matches!((r, g, b, al), (5, 6, 5, 0) | (5, 5, 5, 1) | (4, 4, 4, 4)) {
            return Err(format!(
                "IMAGE_DITHER: nur 5,6,5,0 (RGB565) / 5,5,5,1 (RGB5551) / 4,4,4,4 (RGBA4444) \
moeglich -- bekam {},{},{},{}", r, g, b, al));
        }
        let mut img = self.src_image(idx, "IMAGE_DITHER")?;
        // raylib dithert nur aus R8G8B8(A8) heraus; GENTEX_*-Bilder koennen ein
        // anderes Format haben -> vorher angleichen, sonst passiert nichts.
        img.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        img.dither(r as i32, g as i32, b as i32, al as i32);
        self.push_tex_from_image(img)
    }
    /// IMAGE_PALETTE(bild, max): die haeufigsten Farben als ARRAY OF INTEGER
    /// (0xRRGGBB) -- fuer automatische Paletten, Farbschema-Ableitung, Retro-
    /// Umfaerbung.
    pub fn image_palette(&mut self, idx: i64, max: i64) -> Result<Vec<i64>, String> {
        let img = self.src_image(idx, "IMAGE_PALETTE")?;
        let pal = img.extract_palette(max.clamp(1, 4096) as u32);
        Ok(pal.iter()
            .filter(|c| c.a > 0)                  // voll durchsichtige Fuellwerte weglassen
            .map(|c| ((c.r as i64) << 16) | ((c.g as i64) << 8) | c.b as i64)
            .collect())
    }
    pub fn image_brightness(&mut self, idx: i64, n: i32) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_BRIGHTNESS")?;
        img.color_brightness(n.clamp(-255, 255));
        self.push_tex_from_image(img)
    }
    pub fn image_contrast(&mut self, idx: i64, n: f32) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_CONTRAST")?;
        // raylib 6.2 nimmt den Kontrast als ganze Zahl (-100..100).
        img.color_contrast(n.clamp(-100.0, 100.0).round() as i32);
        self.push_tex_from_image(img)
    }
    pub fn image_grayscale(&mut self, idx: i64) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_GRAYSCALE")?;
        img.color_grayscale();
        self.push_tex_from_image(img)
    }
    pub fn image_invert(&mut self, idx: i64) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_INVERT")?;
        img.color_invert();
        self.push_tex_from_image(img)
    }
    /// IMAGE_COLOR_TO_ALPHA(bild, farbe [, schwelle]) -> neues Bild (siehe
    /// `leinwand::farbe_zu_alpha`).
    pub fn image_color_to_alpha(&mut self, idx: i64, farbe: i64, schwelle: f32) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_COLOR_TO_ALPHA")?;
        img.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        let n = (img.width.max(0) as usize) * (img.height.max(0) as usize) * 4;
        let px: &mut [u8] = unsafe { std::slice::from_raw_parts_mut(img.data as *mut u8, n) };
        let v = farbe as u32;
        crate::leinwand::farbe_zu_alpha(px, [((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8], schwelle);
        self.push_tex_from_image(img)
    }
    pub fn image_replace_color(&mut self, idx: i64, from: i64, to: i64) -> Result<i64, String> {
        let mut img = self.src_image(idx, "IMAGE_REPLACE_COLOR")?;
        img.color_replace(col(from), col(to));
        self.push_tex_from_image(img)
    }

    // --- imgfx In-Image-Zeichnen (MUTIEREND: veraendert das uebergebene Image
    // direkt, anders als die immutablen Filter oben). Nach jeder Mutation wird
    // die GPU-Textur neu hochgeladen, damit DRAWIMAGE das Ergebnis zeigt. Daher:
    // zum Aufbauen eines Bildes (LOADIMAGE-Zeit), nicht pro Frame. ---
    fn reupload_tex(&mut self, i: usize) -> Result<(), String> {
        // Review-Fund: baute hier bisher IMMER eine komplett NEUE GPU-Textur
        // (neue GL-Textur-ID) und ersetzte `self.textures[i].tex` -- das
        // droppt die ALTE Texture2D (UnloadTexture). raylibs Texture2D ist
        // nur ein {id, width, height, ...}-Struct OHNE Refcounting: jedes
        // Model/Material, das vorher per MODEL_TEXTURE/MODEL_TEXTURE_NORMAL
        // auf diese Textur-ID zeigte, haelt eine reine Kopie der ALTEN ID und
        // zeigt danach auf eine freigegebene/von der GPU wiederverwendete
        // Textur (Model rendert falsch/leer/garbage). IMAGE_DRAW_* aendert
        // Bild-Dimensionen/-Format nie (nur einzelne Pixel werden mutiert) --
        // ein In-Place-Update der BESTEHENDEN Textur via UpdateTexture (GL-ID
        // bleibt unveraendert bestehen) ist daher moeglich und vermeidet den
        // Unload+Reload-Zyklus komplett.
        // Bemalt zeigt es nicht mehr nur das SVG (bildschaerfe.rs).
        crate::bildschaerfe::abmelden(i);
        let mip = self.tex_mipmaps.contains(&i);
        let t = &mut self.textures[i];
        let size = t.img.get_pixel_data_size();
        let bytes: &[u8] = unsafe { std::slice::from_raw_parts(t.img.data as *const u8, size) };
        t.tex.update_texture(bytes)
            .map_err(|e| format!("IMAGE_DRAW: Textur-Update fehlgeschlagen: {:?}", e))?;
        if mip {
            use raylib::core::texture::RaylibTexture2D;
            t.tex.gen_texture_mipmaps();
        }
        Ok(())
    }
    pub fn image_draw_line(&mut self, idx: i64, x1: i32, y1: i32, x2: i32, y2: i32, color: i64) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_DRAW_LINE")); }
        let t = &mut self.textures[i];
        bild_linie(&mut t.img, x1, y1, x2, y2, col(color));
        self.reupload_tex(i)
    }
    pub fn image_draw_circle(&mut self, idx: i64, cx: i32, cy: i32, r: i32, color: i64) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_DRAW_CIRCLE")); }
        let t = &mut self.textures[i];
        if r <= 8192 && cx.unsigned_abs() < 1 << 24 && cy.unsigned_abs() < 1 << 24 {
            t.img.draw_circle(cx, cy, r.max(0), col(color));
        } else {
            riesenkreis(&mut t.img, cx as i64, cy as i64, r.max(0) as i64, col(color));
        }
        self.reupload_tex(i)
    }
    pub fn image_draw_rect(&mut self, idx: i64, x: i32, y: i32, w: i32, h: i32, color: i64) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_DRAW_RECT")); }
        let t = &mut self.textures[i];
        t.img.draw_rectangle(x, y, w.max(0), h.max(0), col(color));
        self.reupload_tex(i)
    }
    /// Text als eigenes Bild, so gross wie der Text (Grundlage fuer
    /// IMAGE_TEXT und IMAGE_DRAW_TEXT mit Schrift). Eine SDF-Schrift geht
    /// nicht: im Bild stuende ihr Abstandsfeld statt der Zeichen.
    fn text_bild(&self, font: i64, text: &str, size: i32, color: i64, fn_: &str) -> Result<Image, String> {
        use raylib::ffi;
        self.font_handle_ok(font, fn_)?;
        if sdf::ist(font) {
            return Err(format!("{}: eine SDF-Schrift (LOADFONT_SDF) laesst sich nicht in ein Bild schreiben -- dort waere ihr Abstandsfeld zu sehen; dieselbe Datei mit LOADFONT laden", fn_));
        }
        if text.is_empty() { return Err(format!("{}: der Text ist leer", fn_)); }
        Self::text_flaeche_pruefen(fn_, text, size.max(10))?;
        let (f, groesse, abstand) = match self.font_von(font) {
            Some(f) => (*f.as_ref(), size.max(1) as f32, self.text_spacing),
            // Wie raylibs ImageText: die eingebaute Schrift mindestens 10
            // Punkte, Abstand Groesse/10 (ganzzahlig).
            None => { let g = size.max(10); (unsafe { ffi::GetFontDefault() }, g as f32, (g / 10) as f32) }
        };
        let c = std::ffi::CString::new(text).map_err(|_| format!("{}: der Text enthaelt ein Nullzeichen", fn_))?;
        let roh = unsafe { ffi::ImageTextEx(f, c.as_ptr(), groesse, abstand, col(color).into()) };
        if roh.data.is_null() || roh.width <= 0 || roh.height <= 0 {
            if !roh.data.is_null() { unsafe { ffi::UnloadImage(roh) }; }
            return Err(format!("{}: der Text ergibt kein Bild", fn_));
        }
        let mut img = unsafe { Image::from_raw(roh) };
        img.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        Ok(img)
    }

    /// IMAGE_TEXT: ein neues Bild, genau so gross wie der Text -- fuer
    /// Schilder, Beschriftungen auf Texturen, Billboards mit Text.
    pub fn image_text(&mut self, text: &str, size: i32, color: i64, font: i64) -> Result<i64, String> {
        let img = self.text_bild(font, text, size, color, "IMAGE_TEXT")?;
        self.push_tex_from_image(img)
    }

    /// IMAGE_DRAW_TEXT mit Schrift: der Text wird als eigenes Bild gesetzt
    /// und dann selbst eingemischt (wie IMAGE_DRAW_IMAGE) -- raylibs
    /// ImageDraw mischt ueber halbdurchsichtigem Grund falsch.
    #[allow(clippy::too_many_arguments)]
    pub fn image_draw_text_font(&mut self, idx: i64, x: i32, y: i32, text: &str, size: i32, color: i64, font: i64) -> Result<(), String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_DRAW_TEXT")); }
        if text.is_empty() { return Ok(()); }
        let img = self.text_bild(font, text, size, color, "IMAGE_DRAW_TEXT")?;
        let (sw, sh) = (img.width, img.height);
        let n = (sw as usize) * (sh as usize) * 4;
        let bytes: Vec<u8> = unsafe { std::slice::from_raw_parts(img.data as *const u8, n) }.to_vec();
        self.image_leinwand(idx, "IMAGE_DRAW_TEXT", |l| {
            l.bild_ueber(&bytes, sw, sh, (0, 0, sw, sh), x, y, [255, 255, 255, 255]);
        })
    }

    /// Eine Textur aus RGBA-Pixeln (Bildfolgen der gui, gui_aussehen.rs).
    pub fn textur_aus_rgba(&mut self, px: &[u8], w: u32, h: u32) -> Result<i64, String> {
        if w == 0 || h == 0 || px.len() < (w as usize) * (h as usize) * 4 { return Err("Textur: falsche Groesse".into()); }
        let img = Image::gen_image_color(w as i32, h as i32, Color::new(0, 0, 0, 0));
        unsafe { std::ptr::copy_nonoverlapping(px.as_ptr(), img.data as *mut u8, (w as usize) * (h as usize) * 4); }
        self.push_tex_from_image(img)
    }

    /// IMAGE_LOAD_GIF: alle Einzelbilder eines GIFs als eigene Bilder (raylib
    /// setzt sie schon zusammen, auch wenn ein Bild nur einen Teil erneuert).
    /// Eine Datei, die kein GIF ist, ergibt ein einziges Bild.
    pub fn image_load_gif(&mut self, pfad: &str) -> Result<Vec<i64>, String> {
        use raylib::ffi;
        let resolved = crate::builtins::resolve_asset_path(pfad);
        let pfad = resolved.as_str();
        crate::builtins::datei_da(pfad, "IMAGE_LOAD_GIF")?;
        // Aus dem Speicher wie LOADIMAGE: raylibs `fopen` kennt unter Windows
        // keine Umlaute im Pfad. Die Art steht in den ersten Bytes.
        let bytes = std::fs::read(pfad).map_err(|e| crate::builtins::datei_fehler("IMAGE_LOAD_GIF", pfad, &e))?;
        let art = std::ffi::CString::new(bildformat(&bytes).unwrap_or(".gif")).unwrap();
        let laenge = i32::try_from(bytes.len()).map_err(|_| format!("IMAGE_LOAD_GIF: '{}' ist zu gross", pfad))?;
        let mut n = 0i32;
        let roh = ohne_warnungen(|| unsafe { ffi::LoadImageAnimFromMemory(art.as_ptr(), bytes.as_ptr(), laenge, &mut n) });
        if roh.data.is_null() || roh.width <= 0 || roh.height <= 0 || n < 1 {
            if !roh.data.is_null() { unsafe { ffi::UnloadImage(roh) }; }
            return Err(format!("IMAGE_LOAD_GIF: '{}' liess sich nicht als Bild lesen", pfad));
        }
        if n == 1 {
            let mut img = unsafe { Image::from_raw(roh) };
            img.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
            return Ok(vec![self.push_tex_from_image(img)?]);
        }
        // Mehrere Bilder liegen in RGBA8 hintereinander in EINEM Speicher.
        let (w, h) = (roh.width, roh.height);
        let groesse = (w as usize) * (h as usize) * 4;
        let alles: Vec<u8> = unsafe { std::slice::from_raw_parts(roh.data as *const u8, groesse * n as usize) }.to_vec();
        unsafe { ffi::UnloadImage(roh) };
        let mut handles = Vec::with_capacity(n as usize);
        for k in 0..n as usize {
            let img = Image::gen_image_color(w, h, Color::new(0, 0, 0, 0));
            unsafe { std::ptr::copy_nonoverlapping(alles[k * groesse..].as_ptr(), img.data as *mut u8, groesse); }
            handles.push(self.push_tex_from_image(img)?);
        }
        Ok(handles)
    }

    /// IMAGE_CHANNEL: ein Kanal (0 rot, 1 gruen, 2 blau, 3 Deckkraft) als
    /// Graustufenbild -- etwa die Deckkraft als Maske sehen und bearbeiten.
    pub fn image_channel(&mut self, idx: i64, kanal: i64) -> Result<i64, String> {
        if !(0..=3).contains(&kanal) {
            return Err(format!("IMAGE_CHANNEL: der Kanal ist 0 (rot), 1 (gruen), 2 (blau) oder 3 (Deckkraft), nicht {}", kanal));
        }
        let mut src = self.src_image(idx, "IMAGE_CHANNEL")?;
        src.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        let roh = unsafe { raylib::ffi::ImageFromChannel(*src.as_ref(), kanal as i32) };
        if roh.data.is_null() { return Err("IMAGE_CHANNEL: raylib hat kein Bild geliefert".into()); }
        let mut img = unsafe { Image::from_raw(roh) };
        img.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        self.push_tex_from_image(img)
    }

    pub fn image_draw_text(&mut self, idx: i64, x: i32, y: i32, text: &str, size: i32, color: i64) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_DRAW_TEXT")); }
        // Unter 2 Punkten werden raylibs Glyphen 0 Pixel breit, und es teilt
        // durch null (0xC0000094 bei Groesse 0 oder 1); riesig wird das
        // Zwischenbild zu gross (999999: 0xC0000005).
        let size = size.max(2);
        if text.contains('\0') { return Err("IMAGE_DRAW_TEXT: der Text enthaelt ein Nullzeichen".into()); }
        Self::text_flaeche_pruefen("IMAGE_DRAW_TEXT", text, size)?;
        let t = &mut self.textures[i];
        t.img.draw_text(text, x, y, size, col(color));
        self.reupload_tex(i)
    }

    /// Zeichnet mit `leinwand.rs` direkt in die Punkte eines Bildes
    /// (IMAGE_FILL_RECT, IMAGE_POLYLINE ...). Anders als IMAGE_DRAW_* wird die
    /// Textur NICHT je Aufruf hochgeladen, sondern beim naechsten FLIP.
    ///
    /// Ein Bild in einem anderen Format als RGBA8 (etwa ein PNG ohne Alpha)
    /// wird vorher umgewandelt; seine Textur wird dabei neu angelegt, weil sich
    /// die Groesse der Daten aendert -- ein Modell, das per MODEL_TEXTURE auf
    /// die alte zeigte, sieht die Aenderung dann nicht (siehe `reupload_tex`).
    pub fn image_leinwand(&mut self, idx: i64, fn_: &str,
                          f: impl FnOnce(&mut crate::leinwand::Leinwand<'_>)) -> Result<(), String> {
        let mut f = Some(f);
        self.image_punkte_zugriff(idx, fn_, true, &mut |px, w, h| {
            if let (Some(f), Some(mut l)) = (f.take(), crate::leinwand::Leinwand::neu(px, w, h)) { f(&mut l); }
        })
    }

    /// Die Punkte eines Bildes als RGBA, Zeile fuer Zeile (`f(punkte, breite,
    /// hoehe)`) -- die Leinwand oben und eigene Module (nachgeladen.rs,
    /// Schnittstelle 2e) gehen hier durch. `schreiben`: danach wird die Textur
    /// beim naechsten FLIP neu hochgeladen.
    pub fn image_punkte_zugriff(&mut self, idx: i64, fn_: &str, schreiben: bool,
                      f: &mut dyn FnMut(&mut [u8], i32, i32)) -> Result<(), String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, fn_)); }
        let i = idx as usize;
        let rgba = raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8;
        if self.textures[i].img.format != rgba as i32 {
            self.textures[i].img.set_format(rgba);
            let tex = self.rl.load_texture_from_image(&self.thread, &self.textures[i].img)
                .map_err(|e| format!("{}: {}", fn_, e))?;
            self.textures[i].tex = tex;
            // Die neue Textur kennt weder Mipmaps noch Filter der alten (bis
            // 2026.59 gingen beide hier verloren, wenn ein Modul in ein Bild
            // schrieb, das nicht RGBA war).
            if self.tex_mipmaps.contains(&i) {
                use raylib::core::texture::RaylibTexture2D;
                self.textures[i].tex.gen_texture_mipmaps();
            }
            self.filter_anwenden(i);
        }
        let t = &mut self.textures[i];
        let (w, h) = (t.img.width, t.img.height);
        let n = (w.max(0) as usize) * (h.max(0) as usize) * 4;
        let px: &mut [u8] = unsafe { std::slice::from_raw_parts_mut(t.img.data as *mut u8, n) };
        f(px, w, h);
        if schreiben && !self.tex_veraltet.contains(&i) {
            self.tex_veraltet.push(i);
        }
        Ok(())
    }

    /// Die Punkte eines Bildes ganz ersetzen (RGBA, Zeile fuer Zeile) -- fuer
    /// das Video-Modul, das je Bild ein neues liefert. Hochgeladen wird wie
    /// bei der Leinwand erst beim naechsten FLIP, also hoechstens einmal je
    /// Bild, auch wenn mehrmals geschrieben wurde.
    pub fn image_punkte_setzen(&mut self, idx: i64, px: &[u8]) -> Result<(), String> {
        self.image_leinwand(idx, "VIDEO", |l| l.punkte_kopieren(px))
    }

    /// Wie viele Bilder schon gezeigt wurden (je FLIP eins mehr).
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    pub fn bild_zaehler(&self) -> u64 { self.frame_count }

    /// Alle Texturen hochladen, deren Bild die Leinwand-Befehle seit dem
    /// letzten FLIP geaendert haben. Freigegebene Plaetze werden uebergangen.
    fn texturen_nachladen(&mut self) {
        for i in std::mem::take(&mut self.tex_veraltet) {
            if i < self.textures.len() && !self.tex_frei[i] {
                let _ = self.reupload_tex(i);
            }
        }
    }
    /// Eine Schrift des pdf-Moduls fuer die Vorschau, in der Pixelgroesse, in
    /// der das Geviert `geviert_px` hoch ist -- mit allen Zeichen von
    /// `zeichen`. Gemerkt je (Schrift, Groesse); fehlt ein Zeichen, wird mit
    /// der Vereinigung neu geladen. Liefert (raylib-Groesse, Abstand der
    /// Oberkante ueber der Grundlinie) in Pixeln.
    ///
    /// Ohne `self`: das Bildlager ohne OpenGL (bildlager.rs) rechnet die
    /// Vorschau mit seinem eigenen Vorrat an Schriften.
    #[cfg(feature = "pdf")]
    fn vorschau_schrift(vorrat: &mut VorschauSchriften, name: &str, daten: &[u8], geviert_px: f64, zeichen: &str) -> Option<(i32, f64)> {
        let face = ttf_parser::Face::parse(daten, 0).ok()?;
        let hhea = face.tables().hhea;
        let hoehe = (hhea.ascender as f64 - hhea.descender as f64).max(1.0);
        let em = face.units_per_em().max(1) as f64;
        let groesse = ((geviert_px * hoehe / em).round() as i32).max(4);
        let oben = hhea.ascender as f64 * geviert_px / em;
        let schluessel = (name.to_string(), groesse);
        let fehlt = match vorrat.get(&schluessel) {
            Some((_, da)) => zeichen.chars().any(|c| !da.contains(c)),
            None => true,
        };
        if fehlt {
            let mut alle: String = vorrat.get(&schluessel).map(|(_, d)| d.clone()).unwrap_or_else(|| {
                (32u8..127).map(|b| b as char).collect::<String>() + "äöüÄÖÜß€§°²³µ½–—„“”‚‘’…·×÷"
            });
            for c in zeichen.chars() { if !alle.contains(c) { alle.push(c); } }
            let font = schrift_aus_speicher(daten, groesse, &alle)?;
            vorrat.insert(schluessel, (font, alle));
        }
        Some((groesse, oben))
    }

    /// PDF_PREVIEW: eine aufgezeichnete Seite als Bild -- weisses Papier,
    /// `breite_px` breit, Hoehe nach Seitenverhaeltnis. Text in DERSELBEN
    /// Schrift wie im PDF (eingebaut oder mit PDF_FONT_LOAD geladen), die
    /// Grundlinie wie dort bei y + Schriftgroesse -- bis 2026.41 in raylibs
    /// Pixelschrift, und ein rechtsbuendiger Betrag stand in der Vorschau
    /// anders als auf dem Papier. Ohne Schriftdaten bleibt es die Pixelschrift.
    #[cfg(feature = "pdf")]
    pub fn pdf_vorschau(&mut self, ops: &[crate::pdf::Op], breite_mm: f64, hoehe_mm: f64, breite_px: i32, schriften: &[Option<(String, crate::pdf::SchriftDaten)>]) -> Result<i64, String> {
        let img = Self::pdf_vorschau_bild(ops, breite_mm, hoehe_mm, breite_px, schriften, &mut self.vorschau_schriften);
        self.push_tex_from_image(img)
    }

    /// Die Vorschau als Bild, ohne Fenster und ohne GL: alles hier rechnet
    /// raylib auf der CPU (die Schriften ueber ihre Zeichenbilder).
    #[cfg(feature = "pdf")]
    pub(crate) fn pdf_vorschau_bild(ops: &[crate::pdf::Op], breite_mm: f64, hoehe_mm: f64, breite_px: i32, schriften: &[Option<(String, crate::pdf::SchriftDaten)>], vorrat: &mut VorschauSchriften) -> Image {
        use crate::pdf::Op;
        let breite_px = breite_px.clamp(32, 4096);
        let f = breite_px as f64 / breite_mm.max(1.0);
        // Erst die Schriften laden (das braucht den Vorrat veraenderlich), dann zeichnen.
        let mut je_op: Vec<Option<(String, i32, f64)>> = Vec::with_capacity(ops.len());
        for op in ops {
            let mut e = None;
            if let Op::Text { text, schrift, groesse_pt, winkel, .. } = op {
                if *winkel == 0.0 {
                    if let Some(Some((name, daten))) = schriften.get(*schrift) {
                        let geviert = groesse_pt * 25.4 / 72.0 * f;
                        if let Some((g, oben)) = Self::vorschau_schrift(vorrat, name, daten.bytes(), geviert, text) {
                            e = Some((name.clone(), g, geviert - oben));
                        }
                    }
                }
            }
            je_op.push(e);
        }
        let hoehe_px = ((hoehe_mm * f).round() as i32).max(1);
        let mut img = Image::gen_image_color(breite_px, hoehe_px, Color::WHITE);
        // Durchsicht kennt die Vorschau nicht -- die Farbe wird gegen das
        // weisse Papier gemischt (dasselbe Bild, solange darunter nichts liegt).
        let farbe = |c: (f64, f64, f64), d: f64| {
            let c = crate::pdf::gegen_weiss(c, d);
            Color::new((c.0 * 255.0).round() as u8, (c.1 * 255.0).round() as u8, (c.2 * 255.0).round() as u8, 255)
        };
        let px = |mm: f64| (mm * f).round() as i32;
        let (bw, bh) = (img.width, img.height);
        for (oi, op) in ops.iter().enumerate() {
            match op {
                Op::Text { x, y, text, groesse_pt, farbe: c, winkel, deck, .. } => {
                    let groesse = (((groesse_pt * 25.4 / 72.0) * f).round() as i32).max(4);
                    if let Some((name, g, versatz)) = &je_op[oi] {
                        // Oberkante = Grundlinie (y + Groesse) minus Oberlaenge.
                        // Gesetzt wird Zeichen fuer Zeichen an der Stelle, die
                        // rustybuzz formt -- wie PDF_TEXT_WIDTH und das PDF.
                        // raylib selbst rundet jeden Vorschub auf ganze Pixel
                        // ab; ein rechtsbuendiger Betrag endete so 12 Punkte
                        // zu frueh.
                        let daten = match op { Op::Text { schrift, .. } => schriften.get(*schrift).and_then(|s| s.as_ref()), _ => None };
                        if let (Some((font, _)), Some((_, d))) = (vorrat.get(&(name.clone(), *g)), daten) {
                            let ytop = (*y * f + *versatz) as f32;
                            let col = farbe(*c, *deck);
                            match rustybuzz::Face::from_slice(d.bytes(), 0) {
                                Some(face) => {
                                    let mass = groesse_pt * 25.4 / 72.0 * f / face.units_per_em().max(1) as f64;
                                    let mut puffer = rustybuzz::UnicodeBuffer::new();
                                    puffer.push_str(text);
                                    let geformt = rustybuzz::shape(&face, &[], puffer);
                                    // Je Cluster der GANZE Teiltext bis zum
                                    // naechsten Cluster: eine Ligatur ("ff",
                                    // "ffl" in Serif) ist EINE Glyphe fuer
                                    // mehrere Zeichen. Bis 2026.62 stand hier
                                    // nur das erste Zeichen -- "Hoffmann" kam
                                    // als "Hof mann". Mehrere Glyphen eines
                                    // Clusters (Grundzeichen + Akzent) setzen
                                    // den Teiltext nur an der ersten.
                                    let infos = geformt.glyph_infos();
                                    let mut grenzen: Vec<usize> = infos.iter().map(|i| i.cluster as usize).collect();
                                    grenzen.sort_unstable();
                                    grenzen.dedup();
                                    let mut stift = 0.0f64;
                                    for (k, (info, lage)) in infos.iter().zip(geformt.glyph_positions()).enumerate() {
                                        let anfang = info.cluster as usize;
                                        let erste = k == 0 || infos[k - 1].cluster != info.cluster;
                                        let ende = grenzen.iter().copied().find(|&c| c > anfang).unwrap_or(text.len());
                                        if let Some(teil) = text.get(anfang..ende) {
                                            if erste && !teil.chars().all(char::is_whitespace) {
                                                let gx = *x * f + (stift + lage.x_offset as f64) * mass;
                                                img.draw_text_ex(font, teil, Vector2::new(gx as f32, ytop - (lage.y_offset as f64 * mass) as f32), *g as f32, 0.0, col);
                                            }
                                        }
                                        stift += lage.x_advance as f64;
                                    }
                                }
                                None => img.draw_text_ex(font, text, Vector2::new((*x * f) as f32, ytop), *g as f32, 0.0, col),
                            }
                            continue;
                        }
                    }
                    if *winkel == 0.0 {
                        bild_text_standard(&mut img, text, px(*x), px(*y), groesse, farbe(*c, *deck));
                        continue;
                    }
                    // gedreht: den Text als Bild setzen und Punkt fuer Punkt
                    // um (x, y) gedreht hineinmischen (gegen den Uhrzeigersinn;
                    // y zeigt nach unten)
                    let mut t = text_bild_standard(text, groesse, farbe(*c, *deck));
                    t.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
                    let (tw, th) = (t.width, t.height);
                    let quelle = unsafe { std::slice::from_raw_parts(t.data as *const u8, (tw * th * 4).max(0) as usize) };
                    let ziel = unsafe { std::slice::from_raw_parts_mut(img.data as *mut u8, (bw * bh * 4).max(0) as usize) };
                    let (sn, cs) = (winkel.to_radians().sin(), winkel.to_radians().cos());
                    let (ax, ay) = (*x * f, *y * f);
                    let ecken = [(0.0, 0.0), (tw as f64, 0.0), (0.0, th as f64), (tw as f64, th as f64)];
                    let lage: Vec<(f64, f64)> = ecken.iter().map(|(u, v)| (ax + u * cs + v * sn, ay - u * sn + v * cs)).collect();
                    let x0 = lage.iter().map(|q| q.0).fold(f64::INFINITY, f64::min).floor().max(0.0) as i32;
                    let x1 = lage.iter().map(|q| q.0).fold(f64::NEG_INFINITY, f64::max).ceil().min(bw as f64 - 1.0) as i32;
                    let y0 = lage.iter().map(|q| q.1).fold(f64::INFINITY, f64::min).floor().max(0.0) as i32;
                    let y1 = lage.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max).ceil().min(bh as f64 - 1.0) as i32;
                    for yy in y0..=y1 {
                        for xx in x0..=x1 {
                            let (dx, dy) = (xx as f64 + 0.5 - ax, yy as f64 + 0.5 - ay);
                            let u = (dx * cs - dy * sn).floor() as i32;
                            let v = (dx * sn + dy * cs).floor() as i32;
                            if u < 0 || v < 0 || u >= tw || v >= th { continue; }
                            let q = ((v * tw + u) * 4) as usize;
                            let al = quelle[q + 3] as u32;
                            if al == 0 { continue; }
                            let z = ((yy * bw + xx) * 4) as usize;
                            for k in 0..3 {
                                ziel[z + k] = ((quelle[q + k] as u32 * al + ziel[z + k] as u32 * (255 - al)) / 255) as u8;
                            }
                        }
                    }
                }
                Op::Linie { x1, y1, x2, y2, farbe: c, deck, strichel, .. } if strichel.0 > 0.0 => {
                    vorschau_strichzug(&mut img, &[(*x1 * f, *y1 * f), (*x2 * f, *y2 * f)], (strichel.0 * f, strichel.1 * f), farbe(*c, *deck));
                }
                Op::Linie { x1, y1, x2, y2, farbe: c, deck, .. } => {
                    bild_linie(&mut img, px(*x1), px(*y1), px(*x2), px(*y2), farbe(*c, *deck));
                }
                // gestrichelte Umrisse: als Zug, die Strichfolge laeuft ueber
                // die Ecken weiter
                Op::Rechteck { x, y, b, h, fuellen: false, farbe: c, deck, strichel, .. } if strichel.0 > 0.0 => {
                    let z = [(*x, *y), (*x + *b, *y), (*x + *b, *y + *h), (*x, *y + *h), (*x, *y)];
                    let z: Vec<(f64, f64)> = z.iter().map(|q| (q.0 * f, q.1 * f)).collect();
                    vorschau_strichzug(&mut img, &z, (strichel.0 * f, strichel.1 * f), farbe(*c, *deck));
                }
                Op::Kreis { x, y, r, fuellen: false, farbe: c, deck, strichel, .. } if strichel.0 > 0.0 => {
                    let z: Vec<(f64, f64)> = (0..=72).map(|k| {
                        let w = k as f64 / 72.0 * std::f64::consts::TAU;
                        ((*x + *r * w.cos()) * f, (*y + *r * w.sin()) * f)
                    }).collect();
                    vorschau_strichzug(&mut img, &z, (strichel.0 * f, strichel.1 * f), farbe(*c, *deck));
                }
                Op::Vieleck { punkte, fuellen: false, farbe: c, deck, strichel, .. } if strichel.0 > 0.0 => {
                    let mut z: Vec<(f64, f64)> = punkte.iter().map(|q| (q.0 * f, q.1 * f)).collect();
                    z.push(z[0]);
                    vorschau_strichzug(&mut img, &z, (strichel.0 * f, strichel.1 * f), farbe(*c, *deck));
                }
                Op::Rechteck { x, y, b, h, fuellen, farbe: c, deck, .. } => {
                    if *fuellen {
                        img.draw_rectangle(px(*x), px(*y), px(*b).max(1), px(*h).max(1), farbe(*c, *deck));
                    } else {
                        img.draw_rectangle_lines_ex(Rectangle::new(px(*x) as f32, px(*y) as f32, px(*b) as f32, px(*h) as f32), 1, farbe(*c, *deck));
                    }
                }
                Op::Kreis { x, y, r, fuellen, farbe: c, deck, .. } => {
                    let k = farbe(*c, *deck);
                    let ziel = unsafe { std::slice::from_raw_parts_mut(img.data as *mut u8, (bw * bh * 4).max(0) as usize) };
                    if let Some(mut l) = crate::leinwand::Leinwand::neu(ziel, bw, bh) {
                        // die Leinwand zaehlt an Punktmitten, das Blatt an Kanten
                        let (cx, cy, rr) = ((*x * f - 0.5) as f32, (*y * f - 0.5) as f32, (*r * f) as f32);
                        if *fuellen { l.ellipse(cx, cy, rr, rr, [k.r, k.g, k.b, 255]); }
                        else { l.ring(cx, cy, rr, 1.0, [k.r, k.g, k.b, 255]); }
                    }
                }
                Op::Vieleck { punkte, fuellen, farbe: c, deck, .. } => {
                    let k = farbe(*c, *deck);
                    let ziel = unsafe { std::slice::from_raw_parts_mut(img.data as *mut u8, (bw * bh * 4).max(0) as usize) };
                    if let Some(mut l) = crate::leinwand::Leinwand::neu(ziel, bw, bh) {
                        let mut pkt: Vec<(f32, f32)> = punkte.iter().map(|q| ((q.0 * f - 0.5) as f32, (q.1 * f - 0.5) as f32)).collect();
                        if *fuellen { l.vieleck(&pkt, [k.r, k.g, k.b, 255]); }
                        else { pkt.push(pkt[0]); l.linie(&pkt, 1.0, [k.r, k.g, k.b, 255]); }
                    }
                }
                Op::Bild { x, y, b, h, rgba, pw, ph, deck } => {
                    let mut quelle = Image::gen_image_color(*pw as i32, *ph as i32, Color::BLANK);
                    quelle.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
                    let n = rgba.len();
                    let ziel = unsafe { std::slice::from_raw_parts_mut(quelle.data as *mut u8, n) };
                    ziel.copy_from_slice(rgba);
                    let a = (deck.clamp(0.0, 1.0) * 255.0).round() as u8;
                    img.draw(&quelle,
                        Rectangle::new(0.0, 0.0, *pw as f32, *ph as f32),
                        Rectangle::new(px(*x) as f32, px(*y) as f32, px(*b) as f32, px(*h) as f32),
                        Color::new(255, 255, 255, a));
                }
            }
        }
        img
    }

    /// Ein neues Bild anlegen (IMAGE_NEW). Ohne Farbe: vollstaendig DURCHSICHTIG.
    ///
    /// `GENTEX_COLOR` kann das nicht, und zwar aus einem Grund, der sich nicht
    /// umgehen laesst: die Farbkonvention deutet Alpha 0 als DECKEND (damit
    /// `&Hrrggbb` und `RGB(r,g,b)` deckend bleiben, siehe `col`). Ein wirklich
    /// durchsichtiges Bild ist ueber eine FARBE also gar nicht auszudruecken --
    /// es braucht einen eigenen Weg. Fuer eine leere Ebene ist genau das der
    /// Normalfall.
    pub fn image_new(&mut self, w: i32, h: i32, farbe: Option<i64>) -> Result<i64, String> {
        let img = bild_leer(w, h, farbe)?;
        self.push_tex_from_image(img)
    }

    /// Einen Bereich vollstaendig durchsichtig machen (IMAGE_CLEAR) -- der
    /// Radierer. Ohne Rechteck das ganze Bild.
    ///
    /// Geht ueber `draw_rectangle`, weil raylibs `ImageDrawRectangle` die Farbe
    /// SCHREIBT statt sie einzumischen. Wuerde es mischen, waere ein
    /// durchsichtiges Rechteck ein Nichts-Tun -- und Radieren unmoeglich.
    pub fn image_clear(&mut self, idx: i64, r: Option<(i32, i32, i32, i32)>) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_CLEAR")); }
        let t = &mut self.textures[i];
        let (x, y, w, h) = r.unwrap_or((0, 0, t.img.width, t.img.height));
        t.img.draw_rectangle(x, y, w.max(0), h.max(0), Color::new(0, 0, 0, 0));
        self.reupload_tex(i)
    }

    /// Ein Bild in ein anderes zeichnen (IMAGE_DRAW_IMAGE), mit Alpha gemischt.
    ///
    /// Damit lassen sich Ebenen zu einem Bild verrechnen und ein kopierter
    /// Ausschnitt einsetzen -- beides ging vorher gar nicht, weil die
    /// `IMAGE_DRAW_*`-Familie nur Formen und Text kennt.
    ///
    /// Die Quelle wird KOPIERT geholt, bevor das Ziel veraenderlich geliehen
    /// wird. Nebenbei ist damit `ziel = quelle` erlaubt (ein Bild auf sich
    /// selbst versetzt zeichnen) statt ein Ausleih-Fehler.
    pub fn image_draw_image(&mut self, dst: i64, src: i64, x: i32, y: i32,
                            quelle: Option<(i32, i32, i32, i32)>, tint: i64)
                            -> Result<(), String> {
        let mut s = self.src_image(src, "IMAGE_DRAW_IMAGE")?;
        // qb/qh = -1: bis zum Rand -- die Vorgabe, mit der ein benanntes
        // `tint:` die Luecke davor fuellt.
        let q = quelle.map(|(qx, qy, qb, qh)| (qx, qy,
            if qb == -1 { s.width - qx } else { qb },
            if qh == -1 { s.height - qy } else { qh }))
            .unwrap_or((0, 0, s.width, s.height));
        if q.2 <= 0 || q.3 <= 0 {
            return Err("IMAGE_DRAW_IMAGE: Quellbreite und -hoehe muessen > 0 sein".into());
        }
        if !self.tex_ok(dst) { return Err(self.tex_fehler(dst, "IMAGE_DRAW_IMAGE")); }
        // Selbst gemischt statt raylibs ImageDraw: das mischt falsch, sobald
        // das ZIEL halbdurchsichtig ist (siehe Leinwand::bild_ueber).
        s.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        let (sw, sh) = (s.width, s.height);
        let n = (sw.max(0) as usize) * (sh.max(0) as usize) * 4;
        let bytes: Vec<u8> = unsafe { std::slice::from_raw_parts(s.data as *const u8, n) }.to_vec();
        let c = col(tint);
        self.image_leinwand(dst, "IMAGE_DRAW_IMAGE", |l| {
            l.bild_ueber(&bytes, sw, sh, q, x, y, [c.r, c.g, c.b, c.a]);
        })
    }

    /// Deckkraft eines Bildpunkts (GETALPHA), 0..255; -1 ausserhalb.
    ///
    /// `GETPIXEL` liefert nur die drei Farbkanaele -- und kann es auch nicht
    /// anders: der Rueckgabewert ist wieder eine FARBE, und dort bedeutet ein
    /// oberstes Byte 0 "deckend". Ein durchsichtiger Punkt kaeme als deckendes
    /// Schwarz zurueck. Deshalb ein eigener Getter statt eines vierten Bytes.
    pub fn get_alpha(&mut self, idx: i64, x: i32, y: i32) -> i64 {
        if !self.tex_ok(idx) { return -1; }
        bild_punkt(&mut self.textures[idx as usize].img, x, y, true)
    }

    /// Mehrere Bilder als animiertes GIF schreiben (IMAGE_SAVE_GIF).
    ///
    /// `verzoegerung` in Hundertstelsekunden. Die Bilder werden HIER in
    /// RGBA umgewandelt -- der Schreiber selbst kennt raylib nicht und ist
    /// damit fuer sich testbar (siehe gifschreiber.rs).
    pub fn image_save_gif(&mut self, handles: &[i64], pfad: &str,
                          verzoegerungen: &[u16], wiederholen: bool) -> Result<(), String> {
        let mut bilder = Vec::with_capacity(handles.len());
        for &idx in handles {
            if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_SAVE_GIF")); }
            let img = &mut self.textures[idx as usize].img;
            let (w, h) = (img.width, img.height);
            if w <= 0 || h <= 0 || w > u16::MAX as i32 || h > u16::MAX as i32 {
                return Err(std::format!("IMAGE_SAVE_GIF: Bildgroesse {}x{} geht nicht", w, h));
            }
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let c = img.get_color(x, y);
                    rgba.extend_from_slice(&[c.r, c.g, c.b, c.a]);
                }
            }
            bilder.push(crate::gifschreiber::Bild {
                breite: w as u16, hoehe: h as u16, rgba,
            });
        }
        crate::gifschreiber::schreiben(pfad, &bilder, verzoegerungen, wiederholen)
    }

    /// Ein Bild in eine Datei schreiben (IMAGE_SAVE).
    ///
    /// Das Format bestimmt die Endung. Ton konnte sich seit dem SFX-Editor
    /// sichern (`AUDIO_SAVE_WAV`), Bild bis hierher gar nicht -- `SAVESCREENSHOT`
    /// sichert den BILDSCHIRM, nicht ein Bild.
    pub fn image_save(&mut self, idx: i64, pfad: &str, ohne_alpha: bool) -> Result<(), String> {
        let img = self.src_image(idx, "IMAGE_SAVE")?;
        bild_speichern(&img, pfad, ohne_alpha)
    }

    fn cache_image_alias(&mut self, alias: &str, handle: i64) {
        self.image_cache.insert(alias.to_string(), handle);
    }
    pub fn draw_image(&mut self, idx: i64, x: i32, y: i32) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "DRAWIMAGE")); }
        let (dw, dh) = (self.textures[i].tex.width, self.textures[i].tex.height);
        let (dw, dh) = (self.ssize(dw), self.ssize(dh));
        let (x, y) = self.w2s(x, y);
        self.emit(Cmd::Texture(i, x, y, dw, dh));
        Ok(())
    }
    /// Textur skaliert in ein Ziel-Rechteck (Modul `gui` Image-Widget).
    /// Bounds-safe (ungueltiges Handle / idx<0 -> No-Op beim Rendern).
    pub fn draw_image_rect(&mut self, idx: i64, x: i32, y: i32, w: i32, h: i32) {
        if idx < 0 { return; }
        let (x, y) = self.w2s(x, y);
        let (w, h) = (self.ssize(w), self.ssize(h));
        self.emit(Cmd::TextureRect(idx as usize, x, y, w, h));
    }
    /// Wie draw_image_rect, aber mit Deckkraft 0..255 (0 = unsichtbar) --
    /// fuer ein Bild, das nur schwach im Hintergrund stehen soll.
    pub fn draw_image_rect_alpha(&mut self, idx: i64, x: i32, y: i32, w: i32, h: i32, alpha: u8) {
        if idx < 0 || alpha == 0 { return; }
        let (x, y) = self.w2s(x, y);
        let (w, h) = (self.ssize(w), self.ssize(h));
        self.emit(Cmd::TextureRectTint(idx as usize, x, y, w, h, Color::new(255, 255, 255, alpha)));
    }
    pub fn draw_image_part(&mut self, idx: i64, sx: i32, sy: i32, sw: i32, sh: i32, dx: i32, dy: i32) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "DRAWIMAGEPART")); }
        let (dw, dh) = (self.ssize(sw), self.ssize(sh));
        let (dx, dy) = self.w2s(dx, dy);
        self.emit(Cmd::TexturePart(i, sx, sy, sw, sh, dx, dy, dw, dh));
        Ok(())
    }
    /// Wie draw_image_part, aber mit Ziel-Groesse (dw,dh) -> skaliertes Blitten
    /// eines Sub-Rechtecks (z. B. Sprite-Sheet-Kachel gross zeichnen).
    pub fn draw_image_part_ex(&mut self, idx: i64, sx: i32, sy: i32, sw: i32, sh: i32,
                              dx: i32, dy: i32, dw: i32, dh: i32, tint: Option<i64>) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "DRAWIMAGEPARTEX")); }
        let (dw, dh) = (self.ssize(dw), self.ssize(dh));
        let (dx, dy) = self.w2s(dx, dy);
        // Ohne Toenung der alte Befehl -- jedes bestehende Programm zeichnet
        // genau wie vorher.
        match tint {
            None => self.emit(Cmd::TexturePartEx(i, sx, sy, sw, sh, dx, dy, dw, dh)),
            Some(c) => self.emit(Cmd::TexturePartExTint(i, sx, sy, sw, sh, dx, dy, dw, dh, col(c))),
        }
        Ok(())
    }
    /// 9-Slice: ein Bild auf eine beliebige Groesse ziehen, ohne dass die
    /// Raender mitverzerren.
    ///
    /// Das Bild wird in neun Stuecke geteilt (`rand` breit): die vier Ecken
    /// bleiben unveraendert, die Kanten dehnen sich nur ENTLANG ihrer Achse,
    /// die Mitte in beide. Genau das braucht eine Knopf-Grafik, die fuer
    /// jede Beschriftungslaenge passen soll -- ein schlicht skaliertes Bild
    /// wuerde seine runden Ecken zu Ellipsen ziehen.
    #[allow(clippy::too_many_arguments)]
    pub fn nine_slice(&mut self, idx: i64, x: i32, y: i32, w: i32, h: i32,
                      rand: i32) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "9-Slice")); }
        let (bw, bh) = (self.textures[i].tex.width, self.textures[i].tex.height);
        let r = neun_rand(bw, bh, w, h, rand);
        if r <= 0 {
            return self.draw_image_part_ex(idx, 0, 0, bw, bh, x, y, w, h, None);
        }
        let (sx, sw) = neun_spannen(0, bw, r);
        let (sy, sh) = neun_spannen(0, bh, r);
        let (dx, dw) = neun_spannen(x, w, r);
        let (dy, dh) = neun_spannen(y, h, r);
        for c in 0..3 {
            for z in 0..3 {
                if sw[c] <= 0 || sh[z] <= 0 || dw[c] <= 0 || dh[z] <= 0 {
                    continue;
                }
                self.draw_image_part_ex(idx, sx[c], sy[z], sw[c], sh[z],
                                        dx[c], dy[z], dw[c], dh[z], None)?;
            }
        }
        Ok(())
    }

    pub fn draw_image_flipped(&mut self, idx: i64, x: i32, y: i32, fh: bool, fv: bool) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "DRAWIMAGEFLIPPED")); }
        let (dw, dh) = (self.textures[i].tex.width, self.textures[i].tex.height);
        let (dw, dh) = (self.ssize(dw), self.ssize(dh));
        let (x, y) = self.w2s(x, y);
        self.emit(Cmd::TextureFlipped(i, x, y, dw, dh, fh, fv));
        Ok(())
    }
    /// DRAW_IMAGE mit benannten Zusaetzen: Ausschnitt (`sx, sy, sw, sh`; -1 =
    /// bis zum Rand), Zielgroesse (`w, h`; -1 = Groesse des Ausschnitts),
    /// Drehung in Grad um die Mitte des Ziels, Spiegeln und Toenung. (x, y)
    /// bleibt die linke obere Ecke des ungedrehten Ziels -- wie bei
    /// `DRAW_IMAGE(bild, x, y)`, damit ein Zusatz das Bild nicht verschiebt.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_image_voll(&mut self, idx: i64, x: i32, y: i32, w: i32, h: i32, angle_deg: f32,
                           tint: i64, fx: bool, fy: bool,
                           sx: i32, sy: i32, sw: i32, sh: i32) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "DRAW_IMAGE")); }
        let (tw, th) = (self.textures[i].tex.width, self.textures[i].tex.height);
        let sw = if sw < 0 { tw - sx } else { sw };
        let sh = if sh < 0 { th - sy } else { sh };
        let w = if w < 0 { sw } else { w };
        let h = if h < 0 { sh } else { h };
        let (dw, dh) = (self.ssize(w), self.ssize(h));
        let (dx, dy) = self.w2s(x, y);
        self.emit(Cmd::TextureVoll(i, sx, sy, sw, sh, dx, dy, dw, dh, angle_deg, fx, fy, col(tint)));
        Ok(())
    }
    /// Rotierter Sprite-Blit: zeichnet das Bild **zentriert** auf (x,y), gedreht
    /// um `angle_deg` Grad (um das Zentrum), skaliert mit `scale`, getoent mit
    /// `tint` (None = unveraendert). Ideal fuer physics2d (`x,y = BODY_X/Y`,
    /// `angle = DEG(PHYS2D_BODY_ANGLE(...))`).
    pub fn draw_image_rot(&mut self, idx: i64, x: i32, y: i32, angle_deg: f32,
                          scale: f32, tint: Option<i64>) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "DRAWIMAGEROT")); }
        let (x, y) = self.w2s(x, y);
        let c = tint.map(col).unwrap_or(Color::WHITE);
        // `scale` ist der User-Skalierungsfaktor -- cam_zoom hier mit
        // hineinmultiplizieren (wie ssize() es fuer Integer-Groessen tut),
        // sonst ignoriert DRAWIMAGEROT die Kamera-Zoomstufe komplett.
        let scl = (scale.max(0.0001) as f64 * self.cam_zoom).max(0.0001) as f32;
        self.emit(Cmd::TextureRot(i, x, y, angle_deg, scl, c));
        Ok(())
    }
    /// Zeichnet eine 2D-Tilemap (flache row-major `values`; Tile < 0 =
    /// transparent). Tileset wird als gerasterter Strip interpretiert
    /// (tiles_per_row = tileset_breite / tw). Jedes Tile geht durch
    /// `draw_image_part`, d.h. Camera (Translation + Zoom) wirkt korrekt.
    pub fn draw_tilemap(&mut self, idx: i64, values: &[i64], rows: i32, cols: i32,
                        tw: i32, th: i32, sx: i32, sy: i32) -> Result<(), String> {
        let i = idx as usize;
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "DRAWTILEMAP")); }
        let tex_w = self.textures[i].tex.width as i32;
        let tiles_per_row = (tex_w / tw.max(1)).max(1);
        for r in 0..rows {
            let base = (r * cols) as usize;
            for c in 0..cols {
                let tile = values[base + c as usize];
                if tile < 0 { continue; }
                let tile = tile as i32;
                let sc = tile % tiles_per_row;
                let sr = tile / tiles_per_row;
                self.draw_image_part(idx, sc * tw, sr * th, tw, th, sx + c * tw, sy + r * th)?;
            }
        }
        Ok(())
    }

    pub fn image_width(&self, idx: i64) -> Result<i64, String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGE_WIDTH")); }
        Ok(self.textures[idx as usize].tex.width as i64)
    }
    pub fn image_height(&self, idx: i64) -> Result<i64, String> {
        if !self.tex_ok(idx) { return Err(self.tex_fehler(idx, "IMAGEHEIGHT")); }
        Ok(self.textures[idx as usize].tex.height as i64)
    }

    // --- LOAD_ASSETS: Bilder aus JSON-Manifest vorladen (Alias/Pfad-Cache) ---
    pub fn load_assets(&mut self, manifest_path: &str) -> Result<i64, String> {
        let resolved = crate::builtins::resolve_asset_path(manifest_path);
        let text = crate::builtins::text_lesen(manifest_path, None, "LOAD_ASSETS")?;
        let manifest_path = resolved.as_str();
        let json: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("LOAD_ASSETS: '{}': {}", manifest_path, crate::builtins::json_fehler_text(&e)))?;
        let dir = std::path::Path::new(manifest_path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let mut count = 0i64;
        if let Some(images) = json.get("images") {
            if let Some(obj) = images.as_object() {
                for (alias, rel) in obj {
                    let rel = rel.as_str().ok_or("LOAD_ASSETS: Pfad muss STRING sein")?;
                    let full = dir.join(rel);
                    let h = self.load_texture(&full.to_string_lossy())?;
                    self.cache_image_alias(alias, h);
                    count += 1;
                }
            } else if let Some(arr) = images.as_array() {
                for rel in arr {
                    let rel = rel.as_str().ok_or("LOAD_ASSETS: Pfad muss STRING sein")?;
                    let full = dir.join(rel);
                    self.load_texture(&full.to_string_lossy())?;
                    count += 1;
                }
            }
        }
        // "sounds" laedt die VM (der Ton gehoert nicht der Grafik,
        // `Vm::try_graphics`, "load_assets").
        Ok(count)
    }

    // --- Sprite-Atlas ---
    pub fn atlas_load(&mut self, manifest_path: &str) -> Result<i64, String> {
        let resolved = crate::builtins::resolve_asset_path(manifest_path);
        let text = crate::builtins::text_lesen(manifest_path, None, "ATLAS_LOAD")?;
        let manifest_path = resolved.as_str();
        let json: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("ATLAS_LOAD: '{}': {}", manifest_path, crate::builtins::json_fehler_text(&e)))?;
        let dir = std::path::Path::new(manifest_path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let image = json.get("image").and_then(|v| v.as_str())
            .ok_or("ATLAS_LOAD: 'image' fehlt im Manifest")?;
        let full = dir.join(image);
        let tex_idx = self.load_texture_intern(&full.to_string_lossy())? as usize;
        let mut frames = HashMap::new();
        if let Some(sprites) = json.get("sprites").and_then(|v| v.as_object()) {
            for (name, rect) in sprites {
                let arr = rect.as_array().ok_or("ATLAS_LOAD: rect muss [x,y,w,h] sein")?;
                if arr.len() != 4 { return Err(format!("ATLAS_LOAD: rect '{}' braucht 4 Werte", name)); }
                let g = |i: usize| arr[i].as_i64().unwrap_or(0) as i32;
                frames.insert(name.clone(), (g(0), g(1), g(2), g(3)));
            }
        }
        self.atlases.push(Atlas { tex_idx, frames });
        self.atlas_frei.push(false);
        Ok((self.atlases.len() - 1) as i64)
    }

    /// ATLAS_FREE: den Atlas und sein Bild freigeben -- das Bild nur, wenn
    /// kein anderer Atlas es noch braucht und das Programm es nicht selbst
    /// geladen hat (bis 2026.54 gab ATLAS_FREE auch ein Bild frei, das das
    /// Programm per LOADIMAGE in der Hand hatte, Bericht 3, D2). Still,
    /// auch doppelt.
    pub fn atlas_free(&mut self, idx: i64) -> Result<(), String> {
        if idx >= 0 && (idx as usize) < self.atlas_frei.len() && self.atlas_frei[idx as usize] { return Ok(()); }
        let i = griff("ATLAS_FREE", "SPRITE_ATLAS", "ATLAS_FREE", idx, &self.atlas_frei)?;
        self.atlas_frei[i] = true;
        self.atlases[i].frames.clear();
        let tex = self.atlases[i].tex_idx;
        let geteilt = self.atlases.iter().enumerate().any(|(k, a)| k != i && !self.atlas_frei[k] && a.tex_idx == tex)
            || self.bild_vom_programm.contains(&(tex as i64));
        if !geteilt { self.bild_freigeben_durch(tex as i64, "ATLAS_FREE")?; }
        Ok(())
    }
    pub fn atlas_draw(&mut self, atlas: i64, name: &str, x: i32, y: i32, flip_h: bool,
                      flip_v: bool, tint: Option<i64>) -> Result<(), String> {
        let (tex, sx, sy, sw, sh) = {
            let k = griff("ATLAS_DRAW", "SPRITE_ATLAS", "ATLAS_FREE", atlas, &self.atlas_frei)?;
            let a = &self.atlases[k];
            let &(sx, sy, sw, sh) = a.frames.get(name)
                .ok_or_else(|| format!("ATLAS_DRAW: Sprite '{}' nicht im Atlas", name))?;
            (a.tex_idx, sx, sy, sw, sh)
        };
        let (dw, dh) = (self.ssize(sw), self.ssize(sh));
        let (x, y) = self.w2s(x, y);
        let tcol = match tint { Some(c) => col(c), None => Color::WHITE };
        self.emit(Cmd::AtlasDraw(tex, sx, sy, sw, sh, x, y, dw, dh, flip_h, flip_v, tcol));
        Ok(())
    }

    /// SPRITE_DRAW: aktuelles Frame als Sheet-Sub-Rect, Camera-aware.
    pub fn draw_sprite(&mut self, tex_idx: i64, frame: i32, fw: i32, fh: i32,
                       x: i32, y: i32, flip_x: bool, flip_y: bool,
                       scale_x: f64, scale_y: f64, tint: Option<i64>) -> Result<(), String> {
        let i = tex_idx as usize;
        if !self.tex_ok(i as i64) { return Err(self.tex_fehler(i as i64, "SPRITE_DRAW")); }
        let tex_w = self.textures[i].tex.width;
        let cols = (tex_w / fw).max(1);
        let (gcol, grow) = (frame % cols, frame / cols);
        let (sx, sy) = (gcol * fw, grow * fh);
        let (dx, dy) = self.w2s(x, y);
        // Zielgroesse: Frame * Sprite-Scale * Camera-Zoom (Screen-Scale `s` im Replay).
        let dw = (fw as f64 * scale_x * self.cam_zoom).max(1.0) as i32;
        let dh = (fh as f64 * scale_y * self.cam_zoom).max(1.0) as i32;
        let tint_col = match tint {
            Some(c) => col(c),
            None => Color::WHITE,
        };
        self.emit(Cmd::SpriteDraw(i, sx, sy, fw, fh, dx, dy, dw, dh, flip_x, flip_y, tint_col));
        Ok(())
    }

    pub fn key_down(&self, code: i64) -> bool {
        use raylib::consts::KeyboardKey::*;
        // Negative Codes = Gamepad-Buttons/DPad (siehe DEFAULT_KEYS joy_*).
        if code < 0 { return self.joy_button_down(code); }
        // "+"/"-" (ASCII 43/45): pygame liefert layout-aware Keysyms, raylib aber
        // PHYSISCHE US-Positionen. Daher pro Code mehrere moegliche Tasten
        // pruefen: US-Haupttaste, Ziffernblock und die dt.-Layout-Position
        // (auf DE liegt "+" an US "]", "-" an US "/").
        match code {
            43 => return self.t_unten(KEY_EQUAL)
                       || self.t_unten(KEY_KP_ADD)
                       || self.t_unten(KEY_RIGHT_BRACKET),
            45 => return self.t_unten(KEY_MINUS)
                       || self.t_unten(KEY_KP_SUBTRACT)
                       || self.t_unten(KEY_SLASH),
            _ => {}
        }
        match map_key(code) { Some(k) => self.t_unten(k), None => false }
    }

    /// Flankengetriggert: ist die Taste in DIESEM Frame neu gedrueckt worden?
    /// (raylib is_key_pressed). Fuer Caret-Bewegung u.ae., damit ein Tastendruck
    /// nicht jeden Frame ausloest.
    ///
    /// Buchstaben gelten nach der BELEGUNG (siehe `belegung`): die gui fragt
    /// hierueber ihre Kuerzel ab (Strg+Z, Strg+S, Menue-Kuerzel), und ein
    /// Kuerzel meint die Taste, auf der der Buchstabe steht. KEYHIT und
    /// KEYPRESSED fuer Programme bleiben bei der Lage -- ein Spiel will WASD
    /// dort, wo die Finger liegen.
    pub fn key_pressed(&self, code: i64) -> bool {
        let code = if (97..=122).contains(&code) { self.belegung[(code - 97) as usize] } else { code };
        match map_key(code) { Some(k) => self.t_neu(k), None => false }
    }

    /// Die Taste, auf der ein Zeichen STEHT -- `KEYHIT("z")`. Ein Tastencode
    /// meint die Lage (KEY_Z ist auf einer deutschen Tastatur die Taste mit
    /// dem Y), ein Buchstabe als Text die Beschriftung, wie bei den
    /// gui-Kuerzeln: Strg+Z soll dort sein, wo Z draufsteht.
    pub fn taste_fuer_zeichen(&self, c: char) -> Option<i64> {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() { return Some(self.belegung[(c as u8 - b'a') as usize]); }
        if c.is_ascii_digit() || c == ' ' { return Some(c as i64); }
        None
    }

    /// Die Belegung neu lesen: je Buchstabentaste (nach Lage) der Buchstabe,
    /// den sie schreibt. Waehrend eine Aufnahme laeuft, gilt die Lage -- eine
    /// Aufnahme speichert Tasten nach Lage, und die Pruefsammlungen spielen
    /// Strg+Z als die Taste an der US-Lage des Z ein.
    fn belegung_auffrischen(&mut self) {
        if self.auto_playing { self.belegung = std::array::from_fn(|i| 97 + i as i64); return; }
        // Im Browser kennt raylib GetKeyName nicht und warnt bei JEDEM Aufruf
        // -- 26 Zeilen je Bild in der Ausgabe, die den Playground ausbremsten
        // (Web-Runde 2026-10-13). Dort gilt die Lage.
        #[cfg(target_os = "emscripten")]
        { self.belegung = std::array::from_fn(|i| 97 + i as i64); return; }
        let namen: [Option<String>; 26] = std::array::from_fn(|i| {
            map_key(97 + i as i64).and_then(|k| self.tastenname_roh(k))
        });
        self.belegung = belegung_aus(&namen);
    }
    /// Ist eine Shift-Taste gedrueckt? (fuer Text-Selektion via Shift+Pfeil)
    pub fn key_shift(&self) -> bool {
        use raylib::consts::KeyboardKey::*;
        self.t_unten(KEY_LEFT_SHIFT) || self.t_unten(KEY_RIGHT_SHIFT)
    }
    /// Ist eine Strg/Ctrl-Taste gedrueckt? (fuer Strg+A/C/V/X im Textfeld)
    pub fn key_ctrl(&self) -> bool {
        use raylib::consts::KeyboardKey::*;
        self.t_unten(KEY_LEFT_CONTROL) || self.t_unten(KEY_RIGHT_CONTROL)
    }
    /// Ist eine Alt-Taste gedrueckt? (fuer Menue-Kuerzel wie Alt+Enter)
    pub fn key_alt(&self) -> bool {
        use raylib::consts::KeyboardKey::*;
        self.t_unten(KEY_LEFT_ALT) || self.t_unten(KEY_RIGHT_ALT)
    }

    // --- Gamepad (Modul input: INPUT_JOY_*) ---
    /// Anzahl zusammenhaengend verfuegbarer Pads ab Slot 0.
    pub fn joy_count(&self) -> i64 {
        let mut n = 0;
        while pad_da(n) { n += 1; }
        n as i64
    }
    pub fn joy_name(&self, idx: i64) -> String {
        if idx < 0 || !pad_da(idx as i32) { return String::new(); }
        self.rl.get_gamepad_name(idx as i32).unwrap_or_default()
    }
    /// Rohe Achsen-Bewegung (-1..+1) fuer Achs-Index 0..5 (Deadzone macht der Aufrufer).
    pub fn joy_axis(&self, pad: i64, axis_idx: i32) -> f64 {
        use raylib::consts::GamepadAxis::*;
        if pad < 0 || !pad_da(pad as i32) { return 0.0; }
        let ax = match axis_idx {
            0 => GAMEPAD_AXIS_LEFT_X, 1 => GAMEPAD_AXIS_LEFT_Y,
            2 => GAMEPAD_AXIS_RIGHT_X, 3 => GAMEPAD_AXIS_RIGHT_Y,
            4 => GAMEPAD_AXIS_LEFT_TRIGGER, 5 => GAMEPAD_AXIS_RIGHT_TRIGGER,
            _ => return 0.0,
        };
        self.rl.get_gamepad_axis_movement(pad as i32, ax) as f64
    }
    /// Ist der durch den negativen Bind-Code bezeichnete Button/DPad an
    /// IRGENDEINEM verbundenen Pad gedrueckt? (wie Pythons _poll_joysticks_into)
    pub fn joy_button_down(&self, code: i64) -> bool {
        let Some(btn) = Self::joy_code_knopf(code) else { return false };
        let mut i = 0;
        while pad_da(i) {
            if self.rl.is_gamepad_button_down(i, btn) { return true; }
            i += 1;
        }
        false
    }
    /// Flanke eines negativen Bind-Codes an IRGENDEINEM Pad: `los` = gerade
    /// losgelassen, sonst gerade gedrueckt. Fuer KEYHIT/KEYRELEASED/KEYREPEAT
    /// mit JOY_BUTTON_* -- bis 2026.53 lieferten die dort still FALSE
    /// (Bericht A17), nur KEYPRESSED kannte sie.
    fn joy_flanke(&self, code: i64, los: bool) -> bool {
        let Some(btn) = Self::joy_code_knopf(code) else { return false };
        let mut i = 0;
        while pad_da(i) {
            let ja = if los { self.rl.is_gamepad_button_released(i, btn) } else { self.rl.is_gamepad_button_pressed(i, btn) };
            if ja { return true; }
            i += 1;
        }
        false
    }
    /// JOY_BUTTON_*-Code (negativ, DEFAULT_KEYS joy_*) -> raylib-Knopf. EINE
    /// Tafel fuer KEYPRESSED, die Flanken und JOYSTICK_BUTTON.
    fn joy_code_knopf(code: i64) -> Option<raylib::consts::GamepadButton> {
        use raylib::consts::GamepadButton::*;
        Some(match code {
            -100 => GAMEPAD_BUTTON_RIGHT_FACE_DOWN,
            -101 => GAMEPAD_BUTTON_RIGHT_FACE_RIGHT,
            -102 => GAMEPAD_BUTTON_RIGHT_FACE_LEFT,
            -103 => GAMEPAD_BUTTON_RIGHT_FACE_UP,
            -104 => GAMEPAD_BUTTON_LEFT_TRIGGER_1,
            -105 => GAMEPAD_BUTTON_RIGHT_TRIGGER_1,
            -106 => GAMEPAD_BUTTON_MIDDLE_LEFT,
            -107 => GAMEPAD_BUTTON_MIDDLE_RIGHT,
            -108 => GAMEPAD_BUTTON_LEFT_THUMB,
            -109 => GAMEPAD_BUTTON_RIGHT_THUMB,
            -200 => GAMEPAD_BUTTON_LEFT_FACE_UP,
            -201 => GAMEPAD_BUTTON_LEFT_FACE_DOWN,
            -202 => GAMEPAD_BUTTON_LEFT_FACE_LEFT,
            -203 => GAMEPAD_BUTTON_LEFT_FACE_RIGHT,
            _ => return None,
        })
    }
    // --- Core-Tastatur: INKEY$ / WAITKEY ---
    /// INKEY$: naechstes getipptes (druckbares) Zeichen oder leerer String.
    /// Non-blocking; liest aus raylibs Tipp-Queue (gefuellt beim letzten FLIP).
    pub fn inkey(&mut self) -> String {
        match self.rl.get_char_pressed() {
            Some(c) => c.to_string(),
            None => String::new(),
        }
    }
    /// WAITKEY: blockiert bis eine Taste gedrueckt wird, liefert den raylib-
    /// Keycode (INTEGER). -1 wenn das Fenster geschlossen wird. Sondertasten
    /// als DH-Code (KEY_LEFT ...), Buchstaben und Ziffern als ASCII-Gross-
    /// buchstabe.
    pub fn waitkey(&mut self) -> i64 {
        loop {
            // Die Fensternachrichten selbst abholen: seit raylib 6 tut es
            // window_should_close() nicht mehr (nur EndDrawing) -- WAITKEY
            // wartete bis 2026.53 ohne FLIP fuer immer (gefunden mit dem Fall
            // in fenster/taste_nach_buchstabe.dhtest).
            unsafe { raylib::ffi::PollInputEvents(); }
            if self.rl.window_should_close() { return -1; }
            // Sondertasten als DH-Code wie KEY_LEFT & Co. (bis 2026.53 der
            // rohe raylib-Code -- `WAITKEY() = KEY_LEFT` war nie wahr);
            // Buchstaben und Ziffern wie bisher als ASCII-Grossbuchstabe.
            if let Some(k) = self.rl.get_key_pressed() {
                let v = k as u32 as i64;
                if (65..=90).contains(&v) || (48..=57).contains(&v) { return v; }
                return dh_key_code(k).unwrap_or(v);
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }

    // --- Core-Joystick (JOYSTICK_*): direkte raylib-Gamepad-Abfrage ---
    // Ein ungueltiger Joystick-INDEX wirft, ein ungueltiger Achsen-/Button-/
    // Hat-Unterindex liefert dagegen 0/false (kein Fehler).
    pub fn joystick_count(&self) -> i64 { self.joy_count() }
    fn joystick_check(&self, idx: i64, fn_: &str) -> Result<(), String> {
        if idx < 0 || !pad_da(idx as i32) {
            let n = self.joy_count();
            return Err(if n > 0 {
                crate::argument::index_ausserhalb(fn_, "Joystick", idx, n.max(0) as usize)
            } else {
                format!("{}: Joystick-Index {} - kein Gamepad angeschlossen", fn_, idx)
            });
        }
        Ok(())
    }
    pub fn joystick_name(&self, idx: i64) -> Result<String, String> {
        self.joystick_check(idx, "JOYSTICK_NAME")?;
        Ok(self.joy_name(idx))
    }
    /// JOYSTICK_AXIS(idx, axis): rohe Achse (-1..+1), Achs-Index 0..5.
    pub fn joystick_axis(&self, idx: i64, axis: i64) -> Result<f64, String> {
        self.joystick_check(idx, "JOYSTICK_AXIS")?;
        Ok(self.joy_axis(idx, axis as i32))
    }
    /// JOYSTICK_BUTTON(idx, btn): btn folgt raylibs GamepadButton-Reihenfolge
    /// (0..17). Best-effort -- die Roh-Index-Zuordnung weicht von pygame ab;
    /// fuer praezise Bindings IMPORT "input" (JOY_BUTTON_*) nutzen.
    pub fn joystick_button(&self, idx: i64, btn: i64) -> Result<bool, String> {
        self.joystick_check(idx, "JOYSTICK_BUTTON")?;
        Ok(match Self::joy_btn_enum(btn) {
            Some(b) => self.rl.is_gamepad_button_down(idx as i32, b),
            None => false,
        })
    }
    /// Roh-Index (0..17) -> raylib-GamepadButton. Von JOYSTICK_BUTTON und den
    /// Flanken-Varianten JOYSTICK_HIT/RELEASED geteilt.
    fn joy_btn_enum(btn: i64) -> Option<raylib::consts::GamepadButton> {
        use raylib::consts::GamepadButton::*;
        // Die Konstanten JOY_BUTTON_* (negativ) gelten hier wie in KEYPRESSED
        // (docs/builtins-grafik.md bot sie fuer JOYSTICK_BUTTON an, bis
        // 2026.53 lieferten sie FALSE).
        if btn < 0 { return Self::joy_code_knopf(btn); }
        Some(match btn {
            0 => GAMEPAD_BUTTON_UNKNOWN,
            1 => GAMEPAD_BUTTON_LEFT_FACE_UP,
            2 => GAMEPAD_BUTTON_LEFT_FACE_RIGHT,
            3 => GAMEPAD_BUTTON_LEFT_FACE_DOWN,
            4 => GAMEPAD_BUTTON_LEFT_FACE_LEFT,
            5 => GAMEPAD_BUTTON_RIGHT_FACE_UP,
            6 => GAMEPAD_BUTTON_RIGHT_FACE_RIGHT,
            7 => GAMEPAD_BUTTON_RIGHT_FACE_DOWN,
            8 => GAMEPAD_BUTTON_RIGHT_FACE_LEFT,
            9 => GAMEPAD_BUTTON_LEFT_TRIGGER_1,
            10 => GAMEPAD_BUTTON_LEFT_TRIGGER_2,
            11 => GAMEPAD_BUTTON_RIGHT_TRIGGER_1,
            12 => GAMEPAD_BUTTON_RIGHT_TRIGGER_2,
            13 => GAMEPAD_BUTTON_MIDDLE_LEFT,
            14 => GAMEPAD_BUTTON_MIDDLE,
            15 => GAMEPAD_BUTTON_MIDDLE_RIGHT,
            16 => GAMEPAD_BUTTON_LEFT_THUMB,
            17 => GAMEPAD_BUTTON_RIGHT_THUMB,
            _ => return None,
        })
    }
    /// JOYSTICK_HAT_X(idx, hat): nur hat 0 -- aus dem D-Pad abgeleitet
    /// (raylib hat keine Hats). +1 rechts, -1 links, 0 sonst.
    pub fn joystick_hat_x(&self, idx: i64, hat: i64) -> Result<i64, String> {
        use raylib::consts::GamepadButton::*;
        self.joystick_check(idx, "JOYSTICK_HAT_X")?;
        if hat != 0 { return Ok(0); }
        let r = self.rl.is_gamepad_button_down(idx as i32, GAMEPAD_BUTTON_LEFT_FACE_RIGHT);
        let l = self.rl.is_gamepad_button_down(idx as i32, GAMEPAD_BUTTON_LEFT_FACE_LEFT);
        Ok((r as i64) - (l as i64))
    }
    /// JOYSTICK_HAT_Y(idx, hat): +1 oben, -1 unten (D-Pad, hat 0).
    pub fn joystick_hat_y(&self, idx: i64, hat: i64) -> Result<i64, String> {
        use raylib::consts::GamepadButton::*;
        self.joystick_check(idx, "JOYSTICK_HAT_Y")?;
        if hat != 0 { return Ok(0); }
        let u = self.rl.is_gamepad_button_down(idx as i32, GAMEPAD_BUTTON_LEFT_FACE_UP);
        let d = self.rl.is_gamepad_button_down(idx as i32, GAMEPAD_BUTTON_LEFT_FACE_DOWN);
        Ok((u as i64) - (d as i64))
    }
    /// JOYSTICK_RUMBLE(idx, links, rechts, dauer_s): Vibrationsmotoren ansteuern
    /// (0.0..1.0 je Motor). NaN/Infinity/negative Werte werden wie bei
    /// SERIAL_SET_TIMEOUT geklemmt statt den zugrunde liegenden C-Aufruf mit
    /// Unsinn zu fuettern.
    pub fn joystick_rumble(&mut self, idx: i64, left: f64, right: f64, duration: f64) -> Result<(), String> {
        self.joystick_check(idx, "JOYSTICK_RUMBLE")?;
        let clamp01 = |v: f64| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let dur = if duration.is_finite() { duration.clamp(0.0, 60.0) } else { 0.0 };
        self.rl.set_gamepad_vibration(idx as i32, clamp01(left) as f32, clamp01(right) as f32, dur as f32);
        Ok(())
    }

    /// Leert raylibs Tipp-Zeichen-Queue dieses Frames und liefert die getippten
    /// Zeichen als String (für UI_TEXTFIELD). Wie pygames Text-Input-Puffer.
    pub fn pop_text_input(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.rl.get_char_pressed() {
            s.push(c);
        }
        // Getippt in einem nativen Fenster (es hat dann den Fokus, das
        // Hauptfenster bekommt nichts) -- nur fuer die gui.
        if self.sicht.is_some() {
            for p in self.nativ.iter_mut() { if p.e.fokus { s.extend(p.zeichen.drain(..)); } }
        }
        s
    }
    pub fn mouse_x(&self) -> i64 {
        match self.nativ_maus() { Some((x, _)) => x, None => (self.rl.get_mouse_x() / self.scale) as i64 }
    }
    pub fn mouse_y(&self) -> i64 {
        match self.nativ_maus() { Some((_, y)) => y, None => (self.rl.get_mouse_y() / self.scale) as i64 }
    }
    pub fn mouse_button(&self, b: i64) -> bool {
        if let Some(n) = self.nativ_knopf(b) { return n.0; }
        match Self::mouse_btn(b) { Some(x) => self.rl.is_mouse_button_down(x) || self.halt(b).unten, None => false }
    }
    fn halt(&self, b: i64) -> crate::flanken::Halt {
        self.maus_halt.get(b as usize).copied().unwrap_or_default()
    }
    // Tastenabfragen samt Verlaengerung (flanken.rs): ein Druck, der ganz
    // zwischen zwei Bildern lag, gilt ein Bild lang als gedrueckt. ALLE
    // Tastenabfragen dieser Datei gehen hierueber, nicht an raylib vorbei.
    fn t_halt(&self, k: raylib::consts::KeyboardKey) -> crate::flanken::Halt {
        self.tasten_halt.get(k as usize).copied().unwrap_or_default()
    }
    fn t_unten(&self, k: raylib::consts::KeyboardKey) -> bool { self.rl.is_key_down(k) || self.t_halt(k).unten || self.nativ_taste(k as usize).0 }
    fn t_neu(&self, k: raylib::consts::KeyboardKey) -> bool { self.rl.is_key_pressed(k) || self.t_halt(k).neu || self.nativ_taste(k as usize).1 }
    fn t_los(&self, k: raylib::consts::KeyboardKey) -> bool { self.rl.is_key_released(k) || self.t_halt(k).los || self.nativ_taste(k as usize).2 }

    // --- Eingabe-FLANKEN -----------------------------------------------------
    // `MOUSEBUTTON` und `KEYPRESSED` liefern beide "wird gehalten". Damit fehlte
    // im Kern ausgerechnet der haeufigste Fall: "genau in DIESEM Frame
    // gedrueckt". Dafuer musste man bisher das `input`-Modul mit Bindings +
    // INPUT_UPDATE bemuehen, obwohl raylib die Flanken direkt kennt.
    fn mouse_btn(b: i64) -> Option<MouseButton> {
        Some(match b {
            0 => MouseButton::MOUSE_BUTTON_LEFT,
            1 => MouseButton::MOUSE_BUTTON_RIGHT,
            2 => MouseButton::MOUSE_BUTTON_MIDDLE,
            3 => MouseButton::MOUSE_BUTTON_SIDE,
            4 => MouseButton::MOUSE_BUTTON_EXTRA,
            _ => return None,
        })
    }
    /// MOUSE_HIT(b): in DIESEM Frame gedrueckt worden?
    pub fn mouse_hit(&self, b: i64) -> bool {
        if let Some(n) = self.nativ_knopf(b) { return n.1; }
        match Self::mouse_btn(b) { Some(x) => self.rl.is_mouse_button_pressed(x) || self.halt(b).neu, None => false }
    }
    /// MOUSE_RELEASED(b): in DIESEM Frame losgelassen worden?
    pub fn mouse_released(&self, b: i64) -> bool {
        if let Some(n) = self.nativ_knopf(b) { return n.2; }
        match Self::mouse_btn(b) { Some(x) => self.rl.is_mouse_button_released(x) || self.halt(b).los, None => false }
    }

    /// Wie `key_down`, aber mit frei waehlbarem raylib-Test -- inklusive der
    /// "+"/"-"-Sonderbehandlung (siehe key_down: pygame-Keysym vs. physische
    /// US-Position), damit die Flanken-Varianten dieselben Tasten treffen.
    fn key_test(&self, code: i64, f: impl Fn(raylib::consts::KeyboardKey) -> bool) -> bool {
        use raylib::consts::KeyboardKey::*;
        if code < 0 { return false; }              // Gamepad-Codes: siehe JOYSTICK_HIT
        match code {
            43 => return f(KEY_EQUAL) || f(KEY_KP_ADD) || f(KEY_RIGHT_BRACKET),
            45 => return f(KEY_MINUS) || f(KEY_KP_SUBTRACT) || f(KEY_SLASH),
            _ => {}
        }
        match map_key(code) { Some(k) => f(k), None => false }
    }
    /// KEYHIT(code): in DIESEM Frame gedrueckt (Blitz-BASIC-Sprech). `KEYPRESSED`
    /// bleibt "gehalten" -- der Name ist historisch, ihn umzudeuten wuerde
    /// bestehende Programme still kaputtmachen.
    pub fn key_hit(&self, code: i64) -> bool {
        if code < 0 { return self.joy_flanke(code, false); }
        self.key_test(code, |k| self.t_neu(k))
    }
    /// Wurde in DIESEM Bild irgendeine Taste ausser Alt gedrueckt? Fuer
    /// "Alt allein oeffnet das Menue" (gui.rs) -- ein Alt+X darf es nicht.
    /// Fragt die Tasten einzeln ab statt raylibs Warteschlange zu leeren
    /// (die braucht KEY_ANY_HIT).
    pub fn key_any_pressed_except_alt(&self) -> bool {
        use raylib::consts::KeyboardKey::*;
        for code in 32..=348 {
            if let Some(k) = raylib::core::input::key_from_i32(code) {
                if k == KEY_LEFT_ALT || k == KEY_RIGHT_ALT { continue; }
                if self.t_neu(k) { return true; }
            }
        }
        false
    }
    /// KEYRELEASED(code): in DIESEM Frame losgelassen.
    pub fn key_released_edge(&self, code: i64) -> bool {
        if code < 0 { return self.joy_flanke(code, true); }
        self.key_test(code, |k| self.t_los(k))
    }
    /// KEYREPEAT(code): erster Druck ODER System-Auto-Repeat (Textcursor,
    /// Mengen-Eingabe) -- haelt man die Taste, feuert es wiederholt.
    pub fn key_repeat(&self, code: i64) -> bool {
        if code < 0 { return self.joy_flanke(code, false); }
        self.key_test(code, |k| self.t_neu(k) || self.rl.is_key_pressed_repeat(k) || self.nativ_wiederholt(k as usize))
    }

    /// Relative Mausbewegung seit dem letzten Frame -- Grundlage fuer
    /// Maus-Blick-Steuerung. Ohne sie war `MOUSE_LOCK` kaum zu gebrauchen: bei
    /// gefangenem Cursor stehen MOUSEX/MOUSEY still. Durch `scale` geteilt,
    /// damit die Einheit zu MOUSEX/MOUSEY passt.
    pub fn mouse_delta_x(&self) -> f64 { self.rl.get_mouse_delta().x as f64 / self.scale.max(1) as f64 }
    pub fn mouse_delta_y(&self) -> f64 { self.rl.get_mouse_delta().y as f64 / self.scale.max(1) as f64 }
    /// MOUSE_SET_POS(x, y): Zeiger setzen (z.B. Recentern bei Maus-Blick).
    ///
    /// MOUSEX liefert (roh + Versatz) * Massstab / scale; hier wird also
    /// zurueckgerechnet, damit MOUSEX danach den gesetzten Wert liefert. Bis
    /// 2026.53 ging der Wert roh an raylib: mit MOUSE_OFFSET(-40, 0) und
    /// MOUSE_SCALE(0.5, 0.5) stand der Zeiger nach MOUSE_SET_POS(80, 50) bei
    /// MOUSEX 20, MOUSEY 25.
    pub fn mouse_set_pos(&mut self, x: i64, y: i64) {
        let s = self.scale.max(1) as f32;
        let (vx, vy) = self.maus_versatz;
        let (mx, my) = self.maus_massstab;
        self.rl.set_mouse_position(Vector2::new(x as f32 * s / mx - vx, y as f32 * s / my - vy));
    }
    /// MOUSE_ON_SCREEN(): liegt der Zeiger ueber dem Fenster?
    pub fn mouse_on_screen(&self) -> bool { self.rl.is_cursor_on_screen() }
    /// MOUSEWHEEL_X/Y(): Rad-Bewegung als KOMMAZAHL und in beiden Achsen.
    /// `MOUSEWHEEL` liefert nur die vertikale Achse als ganze Zahl -- ein
    /// horizontales Rad (viele Maeuse, jedes Touchpad) war damit unerreichbar,
    /// und feine Touchpad-Schritte (0.25) fielen auf 0 herunter.
    pub fn mouse_wheel_x(&self) -> f64 {
        if let Some(r) = self.nativ_rad() { return r.0; }
        self.rl.get_mouse_wheel_move_v().x as f64
    }
    pub fn mouse_wheel_y(&self) -> f64 {
        if let Some(r) = self.nativ_rad() { return r.1; }
        self.rl.get_mouse_wheel_move_v().y as f64
    }

    /// KEY_NAME$(code): Anzeigename einer Taste fuer Belegungsdialoge.
    /// raylib/GLFW kennt nur die Namen der DRUCKBAREN Tasten (und die
    /// layout-abhaengig: auf einer deutschen Tastatur heisst KEY_Y "z") --
    /// fuer Sondertasten liefert es nichts. Genau die will ein
    /// Belegungsdialog aber anzeigen, daher die eigene Ersatztabelle.
    ///
    /// Gemerkt wird das Ergebnis je Tastencode: ein Belegungsdialog fragt den
    /// Namen pro Bild ab, und die Antwort aendert sich nicht. Auf Plattformen
    /// ohne `GetKeyName` (Web) warnt raylib bei JEDEM Aufruf -- ungemerkt
    /// flutete das die Ausgabe und verdeckte alles andere.
    /// Was eine Taste nach der Belegung schreibt (klein), oder None.
    ///
    /// **Unter Windows nicht ueber GLFW:** `glfwGetKeyName` liest die Namen
    /// mit `ToUnicode`, und das veraendert den Tottasten-Zustand -- und der
    /// gilt nicht je Prozess. Starteten mehrere Programme zugleich, kam der
    /// Akzent der deutschen ´-Taste (in GLFWs Reihenfolge vor A) bei einem
    /// ANDEREN an: aus A wurde "Á", aus Q "^" (gemessen: 8 Fenster zugleich,
    /// 6 von 48 falsch; nacheinander 24 von 24 richtig). Das traf KEY_NAME$
    /// und die Belegung fuer KEYHIT("z") und die Menue-Kuerzel.
    /// `MapVirtualKeyW` liest die Belegung ohne Zustand; eine Tottaste
    /// erkennt es am hoechsten Bit und liefert ihr eigenes Zeichen.
    #[cfg(windows)]
    fn tastenname_roh(&self, k: raylib::consts::KeyboardKey) -> Option<String> {
        // ueber das windows-Crate, nicht #[link(name = "user32")]: das stellte
        // user32.lib vor raylib, und dessen CloseWindow/ShowCursor heissen
        // wie user32-Exporte (LNK2005, siehe a11y)
        use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_CHAR, MAPVK_VSC_TO_VK_EX};
        unsafe extern "C" {
            fn glfwGetKeyScancode(taste: i32) -> i32;
        }
        // Ziffernblock wie GLFW: feste Tasten statt des Scancodes -- der
        // meint ohne NumLock Pos1/Bild/Entf, und KEY_KP5 hiesse dann nichts.
        const ZIFFERNBLOCK: [u32; 15] = [0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
                                         0x6E, 0x6F, 0x6A, 0x6D, 0x6B]; // 0..9 . / * - +
        let kc = k as i32;
        let vk = if (320..=334).contains(&kc) {
            ZIFFERNBLOCK[(kc - 320) as usize]
        } else {
            let scan = unsafe { glfwGetKeyScancode(kc) };
            if scan <= 0 { return None; }
            // GLFW zaehlt erweiterte Tasten als 0x100 + Scancode, Windows als 0xE0xx
            let scan = if scan & 0x100 != 0 { 0xE000 | (scan as u32 & 0xFF) } else { scan as u32 };
            unsafe { MapVirtualKeyW(scan, MAPVK_VSC_TO_VK_EX) }
        };
        if vk == 0 { return None; }
        let z = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) } & 0xFFFF;
        let c = char::from_u32(z)?;
        if c == '\0' || c.is_control() { return None; }
        Some(c.to_lowercase().collect())
    }
    #[cfg(not(windows))]
    fn tastenname_roh(&self, k: raylib::consts::KeyboardKey) -> Option<String> {
        // X11 (XkbKeycodeToKeysym) und macOS (UCKeyTranslate mit eigenem
        // Tottasten-Zustand) lesen ohne geteilten Zustand.
        self.rl.get_key_name(k)
    }

    pub fn key_name(&mut self, code: i64) -> String {
        if let Some(n) = self.key_names.get(&code) { return n.clone(); }
        let Some(k) = map_key(code) else { return String::new(); };
        let name = match self.tastenname_roh(k) {
            Some(n) if !n.trim().is_empty() => n.to_uppercase(),
            _ => key_label(k).to_string(),
        };
        self.key_names.insert(code, name.clone());
        name
    }
    // --- Eingabe aufzeichnen / abspielen (AUTOMATION_*) ---------------------
    // raylib zeichnet in `EndDrawing` den kompletten Eingabe-Zustand des Frames
    // auf (Tasten, Maus, Rad, Gamepad, Touch) und kann ihn spaeter wieder in
    // seinen Eingabe-Zustand einspeisen. Damit sind Demo-Modus ("Attract"),
    // Bug-Berichte zum Nachspielen und automatische Spieltests moeglich --
    // vorher hatte Drachenhauch dafuer gar nichts.
    //
    // WICHTIG: raylib gibt die Wiedergabe NICHT selbst getaktet, das muss der
    // Aufrufer tun (`PlayAutomationEvent` je faelligem Ereignis). Genau das
    // macht `automation_tick()` am Ende jedes FLIP -- direkt NACH dem
    // Einlesen der echten Eingabe, damit die eingespeisten Werte den Frame
    // gewinnen, den das DH-Programm als naechstes liest.

    /// AUTOMATION_RECORD(datei$): Aufnahme starten. Eine laufende Wiedergabe
    /// wird beendet (raylib spielt waehrend einer Aufnahme ohnehin nichts ab).
    pub fn automation_record(&mut self, path: &str) -> Result<(), String> {
        if path.trim().is_empty() {
            return Err("AUTOMATION_RECORD: Dateiname fehlt".into());
        }
        self.auto_playing = false;
        let mut list = Box::new(self.rl.load_automation_event_list(None));
        self.rl.set_automation_event_list(&mut list);
        self.rl.start_automation_event_recording();
        self.auto_list = Some(list);
        self.auto_path = Some(path.to_string());
        self.auto_recording = true;
        self.auto_rec_nativ.clear();
        self.auto_rec_bild = 0;
        self.auto_rec_versatz = None;
        Ok(())
    }
    /// AUTOMATION_STOP(): beendet, was gerade laeuft. Eine Aufnahme wird dabei
    /// in ihre Datei geschrieben; Rueckgabe = Anzahl der Ereignisse (bei
    /// gestoppter Wiedergabe 0).
    pub fn automation_stop(&mut self) -> Result<i64, String> {
        self.auto_playing = false;
        if !self.auto_recording { return Ok(0); }
        self.rl.stop_automation_event_recording();
        self.auto_recording = false;
        let path = self.auto_path.take().unwrap_or_default();
        let Some(list) = self.auto_list.as_ref() else { return Ok(0); };
        let count = list.count() as i64;
        if !list.export(&path) {
            return Err(format!("AUTOMATION_STOP: '{}' nicht schreibbar", path));
        }
        // Weg E, Stufe 4: die Ereignisse der nativen Fenster anhaengen --
        // raylibs Leser uebergeht Zeilen, die nicht mit `c` oder `e` beginnen.
        if !self.auto_rec_nativ.is_empty() {
            use std::io::Write;
            let versatz = self.auto_rec_versatz.unwrap_or(0);
            let mut f = std::fs::OpenOptions::new().append(true).open(&path)
                .map_err(|e| format!("AUTOMATION_STOP: '{}' nicht schreibbar: {}", path, e))?;
            for (bild, rest) in std::mem::take(&mut self.auto_rec_nativ) {
                let _ = writeln!(f, "n {} {}", (bild as i64 + versatz).max(0), rest);
            }
        }
        Ok(count)
    }
    /// AUTOMATION_PLAY(datei$): Aufnahme laden und ab dem naechsten Frame
    /// abspielen. Rueckgabe = Anzahl geladener Ereignisse.
    pub fn automation_play(&mut self, path: &str) -> Result<i64, String> {
        if self.auto_recording {
            return Err("AUTOMATION_PLAY: laeuft noch eine Aufnahme (erst AUTOMATION_STOP)".into());
        }
        crate::builtins::datei_da(path, "AUTOMATION_PLAY")?;
        // Hinweis: die alte Liste wird beim Zuweisen unten freigegeben. raylib
        // haelt zwar noch seinen internen Zeiger darauf, liest ihn aber NUR
        // waehrend einer laufenden Aufnahme -- und eine solche schliesst der
        // Wachtposten oben aus. Jede neue Aufnahme setzt den Zeiger neu.
        let list = Box::new(self.rl.load_automation_event_list(Some(path.into())));
        let ereignisse = list.events();
        // Erst alle pruefen, dann uebernehmen: eine abgelehnte Datei laesst
        // eine laufende Wiedergabe in Ruhe.
        for (i, e) in ereignisse.iter().enumerate() {
            ereignis_pruefen(e.get_type(), e.params())
                .map_err(|m| format!("AUTOMATION_PLAY: '{}', Ereignis {}: {}", path, i + 1, m))?;
        }
        self.auto_events = ereignisse;
        // Aufsteigend nach Frame -- die Wiedergabe laeuft strikt vorwaerts.
        self.auto_events.sort_by_key(|e| e.frame());
        // Weg E, Stufe 4: Zeilen `n Bild Flaeche Art a b` fuer native Fenster.
        self.auto_nativ = std::fs::read_to_string(path).unwrap_or_default().lines()
            .filter_map(|z| {
                let t: Vec<&str> = z.split_whitespace().collect();
                if t.len() < 5 || t[0] != "n" { return None; }
                Some((t[1].parse().ok()?, t[2].parse().ok()?, t[3].parse().ok()?, t[4].parse().ok()?,
                      t.get(5).and_then(|b| b.parse().ok()).unwrap_or(0.0)))
            }).collect();
        self.auto_nativ.sort_by_key(|n| n.0);
        self.auto_nativ_idx = 0;
        let erstes_e = self.auto_events.first().map(|e| e.frame());
        let erstes_n = self.auto_nativ.first().map(|n| n.0);
        self.auto_play_base = match (erstes_e, erstes_n) { (Some(a), Some(b)) => a.min(b), (a, b) => a.or(b).unwrap_or(0) };
        self.auto_play_idx = 0;
        self.auto_play_frame = 0;
        self.auto_maus = None;
        self.auto_playing = !self.auto_events.is_empty() || !self.auto_nativ.is_empty();
        self.auto_list = Some(list);
        Ok((self.auto_events.len() + self.auto_nativ.len()) as i64)
    }
    pub fn automation_recording(&self) -> bool { self.auto_recording }
    pub fn automation_playing(&self) -> bool { self.auto_playing }
    /// AUTOMATION_FRAME(): Frame-Nummer innerhalb der Wiedergabe (0 = erster).
    pub fn automation_frame(&self) -> i64 { self.auto_play_frame as i64 }
    /// AUTOMATION_COUNT(): Ereignisse in der zuletzt geladenen/aufgenommenen Liste.
    pub fn automation_count(&self) -> i64 {
        if self.auto_recording {
            return self.auto_list.as_ref().map(|l| l.count() as i64).unwrap_or(0);
        }
        self.auto_events.len() as i64
    }
    /// Am Ende jedes FLIP: die fuer diesen Frame aufgezeichneten Ereignisse in
    /// raylibs Eingabe-Zustand einspeisen. Ereignisse, deren Frame uebersprungen
    /// wurde (Aufnahme mit anderer Bildrate), werden nachgeholt statt verworfen.
    fn automation_tick(&mut self) {
        self.auto_injected_keys.clear();
        if !self.auto_playing { return; }
        let mut maus_neu = false;
        while self.auto_play_idx < self.auto_events.len() {
            let e = &self.auto_events[self.auto_play_idx];
            if e.frame().saturating_sub(self.auto_play_base) > self.auto_play_frame { break; }
            // Merken, welche TASTEN wir gleich einspeisen -- KEY_ANY_HIT soll nur
            // echte Eingabe melden (raylibs AutomationEventType-Nummern aus
            // rcore.c: 2 = INPUT_KEY_DOWN, 3 = INPUT_KEY_PRESSED). Gamepad-Knoepfe
            // brauchen das NICHT: deren Wiedergabe setzt nur `currentButtonState`,
            // nicht raylibs "zuletzt gedrueckter Knopf" -- JOYSTICK_ANY_BUTTON
            // sieht die Demo also ohnehin nicht.
            let typ = e.get_type();
            if matches!(typ, 2 | 3) {
                self.auto_injected_keys.push(e.params()[0]);
            }
            e.play();
            // Maustasten gehen an GLFW vorbei -- fuer flanken.rs mitzaehlen,
            // sonst waere ein Klick im selben Bild der Aufnahme ein anderer
            // als einer von aussen.
            if typ == 6 { crate::flanken::zaehlen(e.params()[0], 1); }
            if typ == 5 { crate::flanken::zaehlen(e.params()[0], 0); }
            if typ == 2 { crate::flanken::taste_zaehlen(e.params()[0], 1); }
            if typ == 1 { crate::flanken::taste_zaehlen(e.params()[0], 0); }
            // 7 = INPUT_MOUSE_POSITION (rcore.c). Merken, welches Ereignis die
            // Lage zuletzt gesetzt hat -- unten wird sie damit gehalten.
            if typ == 7 { self.auto_maus = Some(self.auto_play_idx); maus_neu = true; }
            self.auto_play_idx += 1;
        }
        // Kein neues Positions-Ereignis in diesem Bild: die zuletzt
        // aufgezeichnete Lage noch einmal setzen. Die Aufnahme haelt eine
        // stehende Maus gar nicht fest (siehe `auto_maus`), und was die
        // Wiedergabe nicht selbst setzt, gehoert dem Rechner, auf dem sie
        // laeuft. Dasselbe Ereignis noch einmal abzuspielen ist die
        // guenstigste Art, sie zu halten: `PlayAutomationEvent` schreibt fuer
        // diesen Typ nur raylibs `currentPosition` -- es bewegt KEINEN echten
        // Zeiger (anders als `MOUSE_SET_POS` -> `SetMousePosition`).
        if !maus_neu {
            if let Some(i) = self.auto_maus { self.auto_events[i].play(); }
        }
        // Weg E, Stufe 4: Ereignisse an native Fenster -- in ihren Eingang,
        // wie von GLFW; ein Fenster, das es (noch) nicht gibt, verpasst sie.
        while self.auto_nativ_idx < self.auto_nativ.len() {
            let (bild, flaeche, art, a, b) = self.auto_nativ[self.auto_nativ_idx];
            if bild.saturating_sub(self.auto_play_base) > self.auto_play_frame { break; }
            if let Some(p) = self.nativ.iter().find(|p| p.id == flaeche) { p.f.einspeisen(art, a, b); }
            self.auto_nativ_idx += 1;
        }
        self.auto_play_frame += 1;
        if self.auto_play_idx >= self.auto_events.len() && self.auto_nativ_idx >= self.auto_nativ.len() { self.auto_playing = false; }
    }

    /// KEY_ANY_HIT(): DH-Code der zuletzt gedrueckten Taste, -1 wenn keine.
    /// Das Gegenstueck zu JOYSTICK_ANY_BUTTON -- zusammen mit `KEY_NAME$` ist
    /// ein Belegungsdialog ("Druecke eine Taste ...") damit in drei Zeilen
    /// gebaut, statt alle Konstanten einzeln mit KEYHIT abzuklappern.
    pub fn key_any_hit(&mut self) -> i64 {
        // raylib fuehrt eine Warteschlange. Wir nehmen die erste Taste dieses
        // Frames, die Drachenhauch ueberhaupt kennt, und leeren den Rest -- ein Dialog
        // will genau eine Belegung, keine Sammlung.
        let mut found = -1;
        while let Some(k) = self.rl.get_key_pressed() {
            // Von der laufenden Wiedergabe eingespeiste Tasten sind KEINE
            // Nutzereingabe -- sonst braeche ein Attract-Modus, der "bei
            // Tastendruck abbrechen" prueft, an seiner eigenen Demo ab.
            if self.auto_injected_keys.contains(&(k as i32)) { continue; }
            if found < 0 {
                if let Some(code) = dh_key_code(k) { found = code; }
            }
        }
        found
    }
    /// JOYSTICK_MAPPINGS(text$): SDL-GameControllerDB-Zeilen nachladen, damit
    /// auch exotische Pads die richtige Knopf-Belegung bekommen. Liefert
    /// raylibs Rueckgabe (Anzahl erkannter Zuordnungen, -1 bei Fehler).
    pub fn joystick_mappings(&self, text: &str) -> i64 {
        // Ein NUL im Text: -1 wie bisher (sola-raylib lieferte dafuer 0).
        if text.contains(char::from(0)) { return -1; }
        self.rl.set_gamepad_mappings(text) as i64
    }
    /// WINDOW_DPI_X/Y(): Skalierungsfaktor des Bildschirms (1.0 = normal,
    /// 2.0 = HiDPI/Retina). Ohne den weiss ein Programm nicht, ob seine
    /// Pixelgroessen auf dem Zielgeraet winzig herauskommen.
    pub fn window_dpi_x(&self) -> f64 { self.rl.get_window_scale_dpi().x as f64 }
    pub fn window_dpi_y(&self) -> f64 { self.rl.get_window_scale_dpi().y as f64 }

    /// MOUSE_CURSOR(form$): Systemcursor umschalten -- Hand ueber Knoepfen,
    /// Textmarke ueber Eingabefeldern, Groesse-Pfeile an Kanten.
    /// MOUSE_CURSOR(form$): die Form des PROGRAMMS. Sie bleibt stehen, bis das
    /// Programm eine andere nennt, und hat Vorrang vor der gui; "auto" (oder
    /// "") gibt den Zeiger an die gui zurueck. Gesetzt wird erst beim FLIP
    /// (`zeiger_anwenden`) -- vorher setzten gui und Programm raylib direkt, wer
    /// zuletzt kam, gewann, und die gui setzte nur beim Wechsel; ein Programm,
    /// das seine Hand wieder loswerden wollte, musste raten, was die gui dort
    /// gezeigt haette (M4 Schritt 22).
    pub fn mouse_cursor(&mut self, name: &str) -> Result<(), String> {
        if matches!(name.trim().to_ascii_lowercase().as_str(), "" | "auto") {
            self.zeiger_prog = None;
            return Ok(());
        }
        match zeiger_form(name) {
            Some(f) => { self.zeiger_prog = Some(f); Ok(()) }
            None => Err(format!(
                "MOUSE_CURSOR: unbekannte Form '{}' -- erwartet {} oder auto", name, ZEIGER_LISTE)),
        }
    }
    /// Die Form, die die gui fuer dieses Bild wuenscht (None = Pfeil).
    pub fn zeiger_gui(&mut self, form: Option<&'static str>) { self.zeiger_gui = form; }
    /// Die Form, die gilt: die des Programms, sonst die der gui, sonst der Pfeil.
    pub fn zeiger_jetzt(&self) -> &'static str { self.zeiger_prog.or(self.zeiger_gui).unwrap_or("default") }
    /// Beim FLIP, EINE Stelle: nur bei Wechsel an raylib -- raylib legt bei
    /// jedem SetMouseCursor einen neuen Systemzeiger an und gibt ihn nie frei.
    fn zeiger_anwenden(&mut self) {
        use raylib::consts::MouseCursor::*;
        let f = self.zeiger_jetzt();
        if self.zeiger_gesetzt == Some(f) { return; }
        self.zeiger_gesetzt = Some(f);
        // Echter Systemzeiger (Windows: warten/arbeitet/hilfe) -- sonst gibt
        // der Subclass WM_SETCURSOR wieder an GLFW.
        if crate::systemzeiger::hat(f) {
            crate::systemzeiger::setzen(Some(f));
            return;
        }
        crate::systemzeiger::setzen(None);
        // Zeiger aus einem Bild: eingebaut oder vom Programm.
        let bild = crate::zeigerbilder::bild(f).or_else(|| self.zeiger_eigene.get(f).cloned());
        if let Some((px, w, h, (bx, by))) = bild {
            if !self.zeiger_glfw.contains_key(f) {
                if let Some(c) = glfw_zeiger_anlegen(&px, w, h, bx, by) { self.zeiger_glfw.insert(f, c); }
            }
            if let Some(&c) = self.zeiger_glfw.get(f) { glfw_zeiger_setzen(c); return; }
            // GLFW hat keinen angelegt (Web): dann der Pfeil.
        }
        let c = match f {
            "ibeam" => MOUSE_CURSOR_IBEAM,
            "crosshair" => MOUSE_CURSOR_CROSSHAIR,
            "hand" => MOUSE_CURSOR_POINTING_HAND,
            "resize_ew" => MOUSE_CURSOR_RESIZE_EW,
            "resize_ns" => MOUSE_CURSOR_RESIZE_NS,
            "resize_nwse" => MOUSE_CURSOR_RESIZE_NWSE,
            "resize_nesw" => MOUSE_CURSOR_RESIZE_NESW,
            "resize_all" => MOUSE_CURSOR_RESIZE_ALL,
            "not_allowed" => MOUSE_CURSOR_NOT_ALLOWED,
            _ => MOUSE_CURSOR_DEFAULT,
        };
        self.rl.set_mouse_cursor(c);
    }

    /// MOUSE_CURSOR_NEW(bild, bx, by): ein Zeiger aus einem Bild, Brennpunkt
    /// (bx, by) in Bildpunkten. Liefert den Namen ("eigen1", ...), der dann
    /// fuer MOUSE_CURSOR und GUI_SET_CURSOR gilt wie ein eingebauter. Das
    /// Bild wird KOPIERT -- es spaeter zu aendern, aendert den Zeiger nicht.
    pub fn zeiger_neu(&mut self, bild: i64, bx: i64, by: i64) -> Result<&'static str, String> {
        const F: &str = "MOUSE_CURSOR_NEW";
        if !self.tex_ok(bild) { return Err(self.tex_fehler(bild, F)); }
        let mut kopie = self.textures[bild as usize].img.clone();
        kopie.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        let (w, h) = (kopie.width, kopie.height);
        if w < 1 || h < 1 || w > 256 || h > 256 {
            return Err(format!("{}: das Bild ist {}x{} gross -- ein Zeiger darf hoechstens 256x256 sein (ueblich sind 32x32)", F, w, h));
        }
        if bx < 0 || by < 0 || bx >= w as i64 || by >= h as i64 {
            return Err(format!("{}: der Brennpunkt {},{} liegt nicht im Bild ({}x{})", F, bx, by, w, h));
        }
        let n = (w * h * 4) as usize;
        let px = unsafe { std::slice::from_raw_parts(kopie.data as *const u8, n) }.to_vec();
        let name: &'static str = Box::leak(format!("eigen{}", self.zeiger_eigene.len() + 1).into_boxed_str());
        self.zeiger_eigene.insert(name, (px, w, h, (bx as i32, by as i32)));
        if let Ok(mut l) = EIGENE_ZEIGER.lock() { l.push(name); }
        Ok(name)
    }

    /// JOYSTICK_HIT / JOYSTICK_RELEASED: Flanken analog zu JOYSTICK_BUTTON.
    pub fn joystick_hit(&self, idx: i64, btn: i64) -> Result<bool, String> {
        self.joystick_check(idx, "JOYSTICK_HIT")?;
        Ok(match Self::joy_btn_enum(btn) {
            Some(b) => self.rl.is_gamepad_button_pressed(idx as i32, b), None => false })
    }
    pub fn joystick_released(&self, idx: i64, btn: i64) -> Result<bool, String> {
        self.joystick_check(idx, "JOYSTICK_RELEASED")?;
        Ok(match Self::joy_btn_enum(btn) {
            Some(b) => self.rl.is_gamepad_button_released(idx as i32, b), None => false })
    }
    /// JOYSTICK_ANY_BUTTON(): zuletzt gedrueckter Gamepad-Knopf, -1 = keiner.
    /// Fuer "Druecke einen Knopf"-Belegungsdialoge.
    pub fn joystick_any_button(&self) -> i64 {
        // raylib-rs liefert bereits `None`, wenn nichts anliegt (es filtert
        // GAMEPAD_BUTTON_UNKNOWN heraus) -> -1 durchreichen.
        self.rl.get_gamepad_button_pressed().map(|b| b as i64).unwrap_or(-1)
    }
    /// JOYSTICK_AXIS_COUNT(idx): wie viele Achsen hat das Pad wirklich?
    pub fn joystick_axis_count(&self, idx: i64) -> Result<i64, String> {
        self.joystick_check(idx, "JOYSTICK_AXIS_COUNT")?;
        Ok(self.rl.get_gamepad_axis_count(idx as i32) as i64)
    }

    // --- Touch + Gesten ------------------------------------------------------
    // Bisher komplett ungenutzt (0 von 12 raylib-Funktionen). Auf einem
    // Touchscreen meldet raylib den ersten Finger zwar zusaetzlich als Maus,
    // aber Multitouch, Wisch und Pinch waren gar nicht erreichbar.
    pub fn touch_count(&self) -> i64 { self.rl.get_touch_point_count() as i64 }
    pub fn touch_x(&self, i: i64) -> f64 {
        self.rl.get_touch_position(finger_nr(i)).x as f64 / self.scale.max(1) as f64
    }
    pub fn touch_y(&self, i: i64) -> f64 {
        self.rl.get_touch_position(finger_nr(i)).y as f64 / self.scale.max(1) as f64
    }
    /// TOUCH_ID(i): stabile Finger-Kennung -- damit laesst sich ein Finger ueber
    /// Frames hinweg verfolgen, auch wenn ein anderer dazwischen losgelassen wird.
    pub fn touch_id(&self, i: i64) -> i64 { self.rl.get_touch_point_id(finger_nr(i)) as i64 }

    /// GESTURE$(): erkannte Geste dieses Frames als Name ("" = keine).
    /// Namen statt Zahlen, damit BASIC-Code lesbar bleibt.
    pub fn gesture(&self) -> String {
        use raylib::consts::Gesture::*;
        let g = self.rl.get_gesture_detected();
        match g {
            GESTURE_TAP => "tap", GESTURE_DOUBLETAP => "doubletap", GESTURE_HOLD => "hold",
            GESTURE_DRAG => "drag", GESTURE_SWIPE_RIGHT => "swipe_right",
            GESTURE_SWIPE_LEFT => "swipe_left", GESTURE_SWIPE_UP => "swipe_up",
            GESTURE_SWIPE_DOWN => "swipe_down", GESTURE_PINCH_IN => "pinch_in",
            GESTURE_PINCH_OUT => "pinch_out", _ => "",
        }.to_string()
    }
    pub fn gesture_drag_x(&self) -> f64 { self.rl.get_gesture_drag_vector().x as f64 }
    pub fn gesture_drag_y(&self) -> f64 { self.rl.get_gesture_drag_vector().y as f64 }
    /// Winkel in Grad, im Uhrzeigersinn auf dem Schirm wie PIE und ARC
    /// (Regel 10); raylib zaehlt gegen den Uhrzeigersinn -- bis 2026.54 kam
    /// ein Zug nach unten als 270 an (Bericht 3, F3).
    pub fn gesture_drag_angle(&self) -> f64 { crate::argument::uhrzeigersinn(self.rl.get_gesture_drag_angle() as f64) }
    pub fn gesture_pinch_x(&self) -> f64 { self.rl.get_gesture_pinch_vector().x as f64 }
    pub fn gesture_pinch_y(&self) -> f64 { self.rl.get_gesture_pinch_vector().y as f64 }
    pub fn gesture_pinch_angle(&self) -> f64 { crate::argument::uhrzeigersinn(self.rl.get_gesture_pinch_angle() as f64) }
    /// GESTURE_HOLD_TIME(): wie lange wird schon gehalten (Sekunden)?
    pub fn gesture_hold_time(&self) -> f64 { self.rl.get_gesture_hold_duration() as f64 }

    /// Mausrad-Delta dieses Frames (raylib liefert es pro Frame; "pop" =
    /// einmal lesen). Positiv = nach oben/vorn.
    pub fn pop_mouse_wheel(&self) -> i64 {
        if let Some(r) = self.nativ_rad() { return r.1 as i64; }
        self.rl.get_mouse_wheel_move() as i64
    }

    /// Logische Fenster-Breite/Hoehe (wie an SCREEN uebergeben).
    // Live-Fenstergroesse (logisch, d.h. ohne Scale) -- spiegelt eine evtl. vom
    // Nutzer geaenderte Groesse bei resizeable Fenstern wider. Bei nicht-
    // resizeable Fenstern == konfigurierte Groesse (kein Verhaltensbruch).
    pub fn screen_width(&self) -> i64 { (self.rl.get_screen_width() / self.scale.max(1)) as i64 }
    pub fn screen_height(&self) -> i64 { (self.rl.get_screen_height() / self.scale.max(1)) as i64 }

    // --- Game-Loop-Grundlagen ---
    // Headless (DHRT_FRAMES gesetzt): fester Schritt 1/60 s -> zeitbasierte
    // Spiele laufen deterministisch und sind per Screenshot/Frame testbar
    // (echtes get_frame_time ist ohne Vsync ~0). Sonst echte Frame-Zeit.
    pub fn delta(&self) -> f64 {
        if self.max_frames.is_some() { 1.0 / 60.0 } else { self.rl.get_frame_time() as f64 }
    }
    /// Sekunden seit dem Start fuer Uhren, die nicht von Bild zu Bild
    /// rechnen (Schreibmarke, Hilfetext der gui): die Wanduhr -- `delta`
    /// ist die Dauer des VORIGEN Bildes und hinkt nach einem Schlaf im
    /// Leerlauf um eben diesen hinterher. Mit fester Bildzahl 1/60 s je Bild.
    pub fn uhr_jetzt(&self) -> f64 {
        if self.max_frames.is_some() { (self.flips + 1) as f64 / 60.0 } else { self.rl.get_time() }
    }
    pub fn fps(&self) -> i64 { self.rl.get_fps() as i64 }
    pub fn set_target_fps(&mut self, n: i64) {
        // Browser: gewartet wird am Bildende auf den Bildschirm
        // (dhrt_bild_abwarten), nicht in raylib -- das drehte sich dort im Kreis.
        #[cfg(target_os = "emscripten")]
        { self.web_bildabstand = if n > 0 { 1000.0 / n as f64 } else { 0.0 }; }
        #[cfg(not(target_os = "emscripten"))]
        self.rl.set_target_fps(n.max(0) as u32);
    }
    pub fn set_window_title(&mut self, title: &str) {
        // Wie nativfenster.rs: ein Nullzeichen wird ein Leerzeichen.
        self.titel = title.replace('\0', " ");
        self.rl.set_window_title(&self.thread, &self.titel);
    }
    pub fn save_screenshot(&mut self, path: &str) -> Result<(), String> { self.write_screenshot(path, "SAVESCREENSHOT") }

    /// Schreibt einen Screenshot robust unter `path` (relativ = zum cwd).
    /// raylibs `take_screenshot` stellt intern `CORE.Storage.basePath` voran und
    /// kann daher weder absolute Pfade noch (nach canonicalize) `\\?\`-cwd-Pfade
    /// korrekt schreiben. Stattdessen lesen wir die Screen-Pixel selbst und
    /// exportieren sie via `ExportImage` (das KEINEN Prefix voranstellt) unter
    /// einem absoluten, vom `\\?\`-Prefix bereinigten Pfad.
    /// Ein Bild fuer den Kontaktbogen aufnehmen (verkleinert, damit das
    /// Raster nicht ins Uferlose waechst).
    fn contact_capture(&mut self) {
        if self.contact_shots.len() >= self.contact_max { return; }
        let mut img = self.rl.load_image_from_screen(&self.thread);
        // Auf hoechstens 480 Pixel Breite herunterrechnen -- lesbar genug, um
        // Bewegung und Ablauf zu beurteilen, und ein Raster aus zwoelf solchen
        // Bildern bleibt eine handliche Datei.
        let bw = 480i32.min(img.width);
        if img.width > bw {
            let bh = (img.height as f32 * bw as f32 / img.width as f32).round() as i32;
            img.resize(bw, bh.max(1));
        }
        let nr = self.frame_count;
        self.contact_shots.push((nr, img));
    }

    /// Die gesammelten Bilder als beschriftetes Raster in EINE PNG schreiben.
    fn contact_write(&mut self) {
        if self.contact_written || self.contact_shots.is_empty() { return; }
        self.contact_written = true;
        let Some(path) = self.contact_path.clone() else { return };

        const RAND: i32 = 8;          // Abstand zwischen den Kacheln
        const BESCHRIFTUNG: i32 = 18; // Platz fuer die Bildnummer
        let (tw, th) = {
            let f = &self.contact_shots[0].1;
            (f.width, f.height)
        };
        let spalten = self.contact_cols.min(self.contact_shots.len()).max(1) as i32;
        let zeilen = ((self.contact_shots.len() as i32) + spalten - 1) / spalten;
        let breite = spalten * tw + (spalten + 1) * RAND;
        let hoehe = zeilen * (th + BESCHRIFTUNG) + (zeilen + 1) * RAND;

        let mut blatt = Image::gen_image_color(breite, hoehe, Color::new(18, 20, 26, 255));
        for (i, (nr, bild)) in self.contact_shots.iter().enumerate() {
            let sp = (i as i32) % spalten;
            let ze = (i as i32) / spalten;
            let x = RAND + sp * (tw + RAND);
            let y = RAND + ze * (th + BESCHRIFTUNG + RAND);
            blatt.draw(bild,
                       Rectangle::new(0.0, 0.0, bild.width as f32, bild.height as f32),
                       Rectangle::new(x as f32, y as f32, tw as f32, th as f32),
                       Color::WHITE);
            blatt.draw_text(&format!("Bild {}", nr), x + 2, y + th + 3, 14,
                            Color::new(150, 170, 200, 255));
        }

        let p = std::path::Path::new(&path);
        let abs = if p.is_absolute() { p.to_path_buf() }
                  else { std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf()) };
        let abs = crate::strip_extended_prefix(abs);
        if let Err(e) = bild_schreiben(&blatt, &abs.to_string_lossy(), "DHRT_CONTACT") {
            eprintln!("{}", crate::meldung::t(&e));
        }
    }

    // --- GFX_PUSH / GFX_POP ------------------------------------------------
    /// Zeichenzustand auf den Stapel legen. Was genau dazugehoert, steht bei
    /// `GfxState`.
    /// `false` ab 64 Ebenen: eine PUSH-Schleife ohne POP soll auffallen statt
    /// den Speicher aufzufressen -- der Befehl meldet es (bis 2026.53 wurde es
    /// still verschluckt).
    pub fn gfx_push(&mut self) -> bool {
        if self.gfx_stack.len() >= 64 { return false; }
        let st = GfxState {
            cam: (self.cam_x, self.cam_y, self.cam_zoom, self.cam_rotation),
            shake: (self.shake_amp, self.shake_dur_ms, self.shake_start, self.shake_x, self.shake_y),
            active_layer: self.active,
            clear_color: self.clear_color,
            light_ambient: self.light_ambient,
            light_fog: self.light_fog,
            light_fog_density: self.light_fog_density,
            lights: self.lights.iter()
                .map(|l| (l.enabled, l.kind, l.pos, l.target, l.color)).collect(),
            env: (self.env_sky, self.env_ground, self.env_intensity),
            use_ibl_maps: self.use_ibl_maps,
            skybox_enabled: self.skybox_enabled,
            shadow: (self.shadow_enabled, self.shadow_area, self.shadow_dist, self.shadow_target),
            cam3d: self.cam3d,
            cam3d_view: self.cam3d_view,
            cam3d_proj: self.cam3d_proj,
            text: (self.text_size, self.active_font, self.text_spacing, self.text_stil),
            post_shader_idx: self.post_shader_idx,
            post_massstab: self.post_massstab,
        };
        self.gfx_stack.push(st);
        true
    }

    /// Zustand vom Stapel zurueckholen. Liefert `false`, wenn der Stapel leer
    /// ist -- daraus macht die VM eine klare Meldung statt eines stillen No-Ops.
    pub fn gfx_pop(&mut self) -> bool {
        let Some(st) = self.gfx_stack.pop() else { return false };
        let (cx, cy, cz, cr) = st.cam;
        self.cam_x = cx; self.cam_y = cy; self.cam_zoom = cz; self.cam_rotation = cr;
        let (sa, sd, ss, sx, sy) = st.shake;
        self.shake_amp = sa; self.shake_dur_ms = sd; self.shake_start = ss;
        self.shake_x = sx; self.shake_y = sy;
        // Layer-Index nur uebernehmen, wenn es ihn noch gibt (eine Szene darf
        // waehrenddessen neue Layer angelegt haben, entfernt werden sie nie).
        if st.active_layer < self.layers.len() { self.active = st.active_layer; }
        self.clear_color = st.clear_color;
        self.light_ambient = st.light_ambient;
        self.light_fog = st.light_fog;
        self.light_fog_density = st.light_fog_density;
        // Lichter: gespeicherte Werte zurueckschreiben, spaeter hinzugekommene
        // ABSCHALTEN -- sonst leuchtet ein Licht aus der Szene weiter.
        for (i, l) in self.lights.iter_mut().enumerate() {
            match st.lights.get(i) {
                Some(&(en, kind, pos, target, color)) => {
                    l.enabled = en; l.kind = kind; l.pos = pos; l.target = target; l.color = color;
                }
                None => l.enabled = false,
            }
        }
        let (sky, ground, int) = st.env;
        self.env_sky = sky; self.env_ground = ground; self.env_intensity = int;
        self.use_ibl_maps = st.use_ibl_maps;
        self.skybox_enabled = st.skybox_enabled;
        let (sh_on, sh_area, sh_dist, sh_target) = st.shadow;
        self.shadow_enabled = sh_on; self.shadow_area = sh_area;
        self.shadow_dist = sh_dist; self.shadow_target = sh_target;
        self.cam3d = st.cam3d;
        self.cam3d_view = st.cam3d_view;
        self.cam3d_proj = st.cam3d_proj;
        let (ts, af, tsp, tst) = st.text;
        self.text_size = ts; self.text_spacing = tsp; self.text_stil = tst;
        // Schrift nur setzen, wenn sie noch existiert (Fonts werden nie
        // entladen, aber ein Handle aus einem anderen Lauf waere ungueltig).
        if af < 0 || ((af as usize) < self.fonts.len() && !self.font_frei[af as usize]) { self.active_font = af; }
        // Post-Effekt zurueck. Ohne diese Zeile bliebe der Shader der
        // verlassenen Szene ueber allem Folgenden liegen -- genau der Fehler,
        // gegen den PUSH/POP gebaut ist.
        self.post_shader_idx = match st.post_shader_idx {
            Some(i) if i < self.shaders.len() && !self.shader_frei[i] => Some(i),
            Some(_) => None,   // Shader gibt es nicht mehr -> lieber ohne
            None => None,
        };
        self.post_massstab = st.post_massstab;
        true
    }

    /// Wie tief ist der Stapel? (Zum Pruefen im Test und fuer Fehlersuche.)
    pub fn gfx_depth(&self) -> i64 { self.gfx_stack.len() as i64 }

    fn write_screenshot(&mut self, path: &str, befehl: &str) -> Result<(), String> {
        let p = std::path::Path::new(path);
        let abs = if p.is_absolute() {
            p.to_path_buf()
        } else {
            std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf())
        };
        let abs = crate::strip_extended_prefix(abs);
        let img = self.rl.load_image_from_screen(&self.thread);
        // Die Meldung nennt den Pfad, wie das Programm ihn schrieb.
        bild_schreiben(&img, &abs.to_string_lossy(), befehl)
            .map_err(|e| e.replace(&*abs.to_string_lossy(), path))
    }
    /// SET_FULLSCREEN(an) -- Vollbild an/aus, OHNE raylibs `toggle_fullscreen()`
    /// (exklusiver Video-Mode-Wechsel): der ist auf manchen Setups unzuverlaessig
    /// (siehe screen_native()-Kommentar -- GLFW "failed to query video mode") und
    /// aendert dabei NICHT die tatsaechliche Fenstergroesse auf die native
    /// Monitor-Aufloesung. Ergebnis war: das logische SCREEN(w,h)-Bild blieb in
    /// Fenstergroesse in der Bildschirmecke stehen, der Rest des Monitors blieb
    /// schwarz/leer statt das Bild auszufuellen.
    ///
    /// Stattdessen: groesstmoegliche GANZZAHLIGE Pixel-Skalierung waehlen, die
    /// noch in den Monitor passt (scharf, kein Weichzeichnen) -- randlos machen
    /// via `toggle_borderless_windowed` (erwiesenermassen zuverlaessig, anders
    /// als toggle_fullscreen). ACHTUNG: toggle_borderless_windowed zwingt das
    /// Fenster auf die VOLLE Monitor-Groesse, unabhaengig von einer vorher per
    /// `set_window_size` gesetzten kleineren Groesse -- bei einem Seitenverhaeltnis-
    /// Mismatch (Monitor 16:9, SCREEN(...) z.B. 4:3) bleibt darum auf einer Achse
    /// mehr Platz als `width*k`. Um SCREENWIDTH()/HEIGHT() (== live Fenstergroesse
    /// / scale) dabei NICHT zu verfaelschen, wird die tatsaechliche Fenstergroesse
    /// NACH dem Toggle abgefragt und `width`/`height` darauf angepasst -- der
    /// zusaetzliche Platz wird so zu benutzbarer logischer Zeichenflaeche statt
    /// eines falschen SCREENWIDTH()-Werts. Bei exakt passendem Seitenverhaeltnis
    /// (wie in der Praxis meist: 1920x1080/2560x1440-Monitor + 16:9-SCREEN) aendert
    /// sich dadurch nichts.
    pub fn set_fullscreen(&mut self, fs: bool) {
        if fs == self.fullscreen { return; }
        if fs {
            self.pre_fullscreen = Some((self.width, self.height, self.scale));
            let m = get_current_monitor();
            let mw = get_monitor_width(m).max(1);
            let mh = get_monitor_height(m).max(1);
            let k = (mw / self.width.max(1)).min(mh / self.height.max(1)).max(1);
            self.resize_keep_title(self.width, self.height, k);
            self.rl.toggle_borderless_windowed();
            let aw = self.rl.get_screen_width().max(k);
            let ah = self.rl.get_screen_height().max(k);
            self.width = aw / k;
            self.height = ah / k;
            self.scene_rt = render_ziel(&mut self.rl, &self.thread, aw as u32, ah as u32).ok();
        } else {
            self.rl.toggle_borderless_windowed();
            if let Some((w, h, sc)) = self.pre_fullscreen.take() {
                self.resize_keep_title(w, h, sc);
            }
        }
        self.fullscreen = fs;
    }

    /// Fenster + Szene-Render-Target auf `width*scale x height*scale` bringen,
    /// ohne (anders als reconfigure_raw) den Fenstertitel anzufassen -- fuer
    /// SET_FULLSCREEN-Toggles, die den vom User gesetzten Titel nicht
    /// ueberschreiben duerfen.
    fn resize_keep_title(&mut self, width: i32, height: i32, scale: i32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        let win_w = width * scale;
        let win_h = height * scale;
        self.rl.set_window_size(win_w, win_h);
        self.scene_rt = render_ziel(&mut self.rl, &self.thread, win_w as u32, win_h as u32).ok();
    }

    /// WINDOW_ESC_QUIT(an) -- ESC als Fenster-Schliessen-Taste an/aus.
    /// raylib-Default: ESC schliesst das Fenster (QUITREQUESTED wird true).
    /// Mit `an=false` ist ESC eine GANZ NORMALE Taste -> nur noch das Fenster-X
    /// bzw. Alt+F4 beenden. Fuer Spiele, die ESC fuers Pause-/Hauptmenue nutzen.
    pub fn set_esc_quit(&mut self, on: bool) {
        use raylib::consts::KeyboardKey::*;
        self.rl.set_exit_key(if on { Some(KEY_ESCAPE) } else { None });
        self.esc_ausdruecklich = true;
    }

    /// Die gui nimmt ESC fuer sich (Dialog abbrechen, Klappliste schliessen,
    /// Zellbearbeitung zuruecknehmen). Bliebe ESC dabei raylibs
    /// Schliessen-Taste, beendete derselbe Druck, der einen Dialog abbricht,
    /// auch das PROGRAMM -- ohne Rueckfrage, samt ungesicherter Arbeit. Das
    /// stand so in jedem gui-Programm, IDE und Werkzeuge eingeschlossen, und
    /// kein Test sah es: eine eingespielte Taste (AUTOMATION_PLAY) geht an
    /// raylibs Tasten-Rueckruf vorbei, und NUR dort wird die Schliessen-Taste
    /// geprueft. Darum schaltet der erste GUI_UPDATE sie ab -- es sei denn,
    /// das Programm hat `WINDOW_ESC_QUIT` selbst gesetzt, dann gilt seins.
    pub fn esc_der_gui(&mut self) {
        if !self.esc_ausdruecklich {
            self.rl.set_exit_key(None);
            self.esc_ausdruecklich = true;
        }
    }

    /// WINDOW_CLOSE_REQUESTED() -- jemand will das FENSTER schliessen (Kreuz,
    /// Alt+F4, die ESC-Taste, falls sie noch dafuer gilt), genau in diesem
    /// Bild. Anders als QUITREQUESTED ohne die Bildgrenze (DHRT_FRAMES,
    /// `--bilder`): ein Programm, das beim Kreuz nachfragt, darf das bei der
    /// Bildgrenze gerade NICHT -- sonst bliebe jeder Testlauf mit
    /// ungesicherter Arbeit in der Rueckfrage haengen. Das Fenster schliesst
    /// sich nicht von selbst; raylib setzt die Anfrage je Bild zurueck
    /// (PollInputEvents), wer weitermacht, macht einfach weiter.
    pub fn close_requested(&self) -> bool {
        fenster_soll_zu(&self.rl)
    }

    /// MOUSE_VISIBLE(an) -- OS-Maus-Cursor zeigen/verstecken (Spiele mit
    /// eigenem Fadenkreuz-/Cursor-Sprite verstecken ihn und zeichnen selbst).
    pub fn mouse_visible(&mut self, v: bool) {
        if v { self.rl.show_cursor(); } else { self.rl.hide_cursor(); }
    }
    /// MOUSE_LOCK(an) -- Cursor fangen: verstecken + im Fenster einsperren
    /// (raylib DisableCursor, relative Bewegung). Fuer First-Person-/
    /// Kamera-Maussteuerung; MOUSEX/Y laufen weiter mit. MOUSE_LOCK(FALSE)
    /// gibt den Cursor frei und zeigt ihn wieder.
    pub fn mouse_lock(&mut self, locked: bool) {
        if locked { self.rl.disable_cursor(); } else { self.rl.enable_cursor(); }
    }
    /// MOUSE_HIDDEN() -- ist der Cursor gerade versteckt/gefangen?
    pub fn mouse_hidden(&self) -> bool { self.rl.is_cursor_hidden() }

    // --- Natives OS-Fenster (das SCREEN-Fenster selbst) ---
    /// Das Programmfenster vom OS aus groessenveraenderbar machen (Default: aus).
    pub fn window_resizable(&mut self, f: bool) {
        let ws = WindowState::default().set_window_resizable(true);
        if f { self.rl.set_window_state(ws); } else { self.rl.clear_window_state(ws); }
    }
    /// Fensterrahmen/Titelleiste aus- oder einblenden (randloses Overlay).
    pub fn window_undecorated(&mut self, f: bool) {
        let ws = WindowState::default().set_window_undecorated(true);
        if f { self.rl.set_window_state(ws); } else { self.rl.clear_window_state(ws); }
    }
    /// Fenster immer im Vordergrund halten (Topmost) -- fuer Desktop-Overlays.
    pub fn window_topmost(&mut self, f: bool) {
        let ws = WindowState::default().set_window_topmost(true);
        if f { self.rl.set_window_state(ws); } else { self.rl.clear_window_state(ws); }
    }
    /// Maus-Klicks durch das Fenster zum Desktop DURCHREICHEN
    /// (FLAG_WINDOW_MOUSE_PASSTHROUGH) -- fuer klick-durchlaessige Overlays/Widgets.
    /// Braucht ein randloses Fenster (WINDOW_UNDECORATED). raylib-rs bietet dafuer
    /// keinen WindowState-Setter, darum direkt per FFI. Hinweis: die Tastatur (ESC)
    /// erreicht das Fenster nur, solange es den Fokus hat -- nach einem Desktop-Klick
    /// zum Beenden Alt+F4.
    pub fn window_passthrough(&mut self, f: bool) {
        let flag = raylib::ffi::ConfigFlags::FLAG_WINDOW_MOUSE_PASSTHROUGH as u32;
        unsafe {
            if f { raylib::ffi::SetWindowState(flag); } else { raylib::ffi::ClearWindowState(flag); }
        }
    }
    pub fn window_min_size(&mut self, w: i32, h: i32) {
        self.rl.set_window_min_size(w * self.scale.max(1), h * self.scale.max(1));
    }
    pub fn window_max_size(&mut self, w: i32, h: i32) {
        self.rl.set_window_max_size(w * self.scale.max(1), h * self.scale.max(1));
    }
    pub fn window_maximize(&mut self) { self.rl.maximize_window(); }
    pub fn window_minimize(&mut self) { self.rl.minimize_window(); }
    pub fn window_restore(&mut self) { self.rl.restore_window(); }
    /// Wurde das Fenster seit dem letzten FLIP vom Nutzer/OS in der Groesse geaendert?
    pub fn window_resized(&self) -> bool { self.rl.is_window_resized() }

    // --- Fenster-Zustand + Politur ------------------------------------------
    /// WINDOW_FOCUSED(): hat das Fenster den Tastaturfokus? Damit laesst sich
    /// ein Spiel pausieren, sobald der Nutzer wegklickt.
    /// Unter `dhrt test` (stillfenster.rs) gilt ein Fenster fuer das Programm
    /// als vorn, obwohl es keine echte Eingabe annimmt -- sonst stuende ein
    /// Spiel, das ohne Fokus pausiert, im Test still, und was am Fokus
    /// haengt, hinge davon ab, wohin der Nutzer gerade geklickt hat.
    pub fn window_focused(&self) -> bool { crate::stillfenster::an() || self.rl.is_window_focused() }
    pub fn window_minimized(&self) -> bool { self.rl.is_window_minimized() }
    pub fn window_maximized(&self) -> bool { self.rl.is_window_maximized() }
    pub fn window_hidden(&self) -> bool { self.rl.is_window_hidden() }
    pub fn window_fullscreen_state(&self) -> bool { self.rl.is_window_fullscreen() }
    /// WINDOW_FOCUS(): Fenster nach vorne holen.
    pub fn window_focus(&mut self) { self.rl.set_window_focused(); }
    /// WINDOW_OPACITY(0..1): ganzes Fenster durchscheinend (Overlays, Fade-ins).
    pub fn window_opacity(&mut self, v: f64) {
        let o = if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 };
        self.rl.set_window_opacity(o as f32);
    }
    /// WINDOW_ICON(bild): Fenster-/Taskleisten-Symbol setzen. Ohne das trug
    /// JEDES exportierte Spiel das raylib-Standardsymbol.
    /// TRAY_SHOW: das Symbol im Infobereich zeigen. Ohne Bild das Bild aus
    /// WINDOW_ICON, sonst das Standardsymbol von Windows. Das Bild wird auf
    /// 32x32 gebracht -- so gross zeichnet Windows es hoechstens.
    pub fn tray_show(&mut self, img: Option<i64>, tipp: Option<&str>) -> Result<(), String> {
        let quelle = img.or(self.fenster_symbol);
        let punkte = match quelle {
            Some(i) => {
                let mut b = self.src_image(i, "TRAY_SHOW")?;
                b.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
                b.resize(32, 32);
                let n = 32 * 32 * 4;
                Some(unsafe { std::slice::from_raw_parts(b.data as *const u8, n) }.to_vec())
            }
            None => None,
        };
        let titel = self.titel.clone();
        let tipp = tipp.map(|t| t.to_string()).or_else(|| if crate::tray::sichtbar() { None } else { Some(titel) });
        crate::tray::zeigen(punkte.as_deref().map(|p| (p, 32, 32)), tipp.as_deref())
            .map_err(|e| format!("TRAY_SHOW: {}", e))
    }
    /// WINDOW_HIDE/WINDOW_SHOW: das Fenster verschwinden lassen (auch aus der
    /// Taskleiste) und zurueckholen -- fuer Werkzeuge, die im Tray leben.
    pub fn window_hide(&mut self, an: bool) {
        unsafe {
            if an { raylib::ffi::SetWindowState(raylib::consts::ConfigFlags::FLAG_WINDOW_HIDDEN as u32); }
            else { raylib::ffi::ClearWindowState(raylib::consts::ConfigFlags::FLAG_WINDOW_HIDDEN as u32); }
        }
    }
    /// NOTIFY: Mitteilung des Systems; unter Windows am Tray-Symbol (ohne
    /// Symbol legt sie eins an, mit dem Fenstertitel als Hinweis).
    pub fn notify(&mut self, titel: &str, text: &str) -> Result<(), String> {
        if !crate::tray::sichtbar() && self.fenster_symbol.is_some() {
            self.tray_show(None, None)?;
        }
        let tipp = self.titel.clone();
        crate::tray::mitteilen(titel, text, &tipp).map_err(|e| format!("NOTIFY: {}", e))
    }

    pub fn window_icon(&mut self, img: i64) -> Result<(), String> {
        let t = self.textures.get(img.max(0) as usize)
            .ok_or_else(|| self.tex_fehler(img, "WINDOW_ICON"))?;
        // raylib verlangt RGBA8 fuers Icon und ignoriert andere Formate still
        // -> auf einer Kopie konvertieren, das Original bleibt unangetastet.
        let mut copy = t.img.clone();
        copy.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        self.rl.set_window_icon(&copy);
        self.fenster_symbol = Some(img);
        Ok(())
    }
    /// GET_TIME / WINDOW_GET_TIME: Sekunden seit dem Fenster. Mit fester
    /// Bildzahl (`DHRT_FRAMES`) 1/60 s je Bild wie DELTA, TWEEN und die gui
    /// (`uhr_jetzt`) -- bis 2026.54 nach der Wanduhr, und ein Ablauf, den die IDE nach
    /// GET_TIME plante, lag auf einem belasteten Laeufer in einem anderen
    /// Bild als die Klicks der Aufnahme (Bericht 3, A12). MILLIS/TIMER
    /// bleiben die Wanduhr (Messen, Fristen).
    pub fn get_time(&self) -> f64 {
        self.uhr_jetzt()
    }

    // --- Monitore / Display-Infos (raylib GetMonitor*) ---
    // Alle Monitor-Masse sind ECHTE OS-Pixel (kein Screen-Scale), denn sie
    // beschreiben die Hardware, nicht das logische SCREEN-Raster. Monitor-Index
    // 0..MONITOR_COUNT()-1; raylibs Get-Funktionen klemmen ungueltige Indizes
    // intern selbst ab und liefern dann 0 bzw. "".
    /// Anzahl angeschlossener Monitore.
    pub fn monitor_count(&self) -> i64 { get_monitor_count() as i64 }
    /// Index des Monitors, auf dem das Fenster gerade ueberwiegend liegt.
    pub fn current_monitor(&self) -> i64 { get_current_monitor() as i64 }
    /// Native Breite des Monitors `i` in Pixeln.
    pub fn monitor_width(&self, i: i64) -> i64 { get_monitor_width(i as i32) as i64 }
    /// Native Hoehe des Monitors `i` in Pixeln.
    pub fn monitor_height(&self, i: i64) -> i64 { get_monitor_height(i as i32) as i64 }
    /// Breite und Hoehe des Monitors `i` in Millimetern, wie er sie meldet
    /// (0, wenn er es nicht tut).
    pub fn monitor_mm(&self, i: i64) -> (i64, i64) {
        unsafe { (raylib::ffi::GetMonitorPhysicalWidth(i as i32) as i64, raylib::ffi::GetMonitorPhysicalHeight(i as i32) as i64) }
    }
    /// Bildwiederholrate (Hz) des Monitors `i`.
    pub fn monitor_refresh(&self, i: i64) -> i64 { get_monitor_refresh_rate(i as i32) as i64 }
    /// Anzeigename des Monitors `i` (leer, wenn nicht ermittelbar).
    /// NICHT raylib-rs' `get_monitor_name` benutzen: das ruft `CString::from_raw`
    /// auf den von `GetMonitorName` gelieferten Zeiger und GIBT IHN BEIM DROP FREI
    /// -- der Speicher gehoert aber GLFW, nicht Rust -> Heap-Korruption (0xC0000374).
    /// Wir leihen den Zeiger nur aus (CStr, kein free) und kopieren in einen String.
    pub fn monitor_name(&self, i: i64) -> String {
        unsafe {
            let p = raylib::ffi::GetMonitorName(i as i32);
            if p.is_null() { return String::new(); }
            std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
    /// X-Position des Monitors `i` im virtuellen Desktop (OS-Pixel).
    pub fn monitor_x(&self, i: i64) -> i64 { get_monitor_position(i as i32).x as i64 }
    /// Y-Position des Monitors `i` im virtuellen Desktop (OS-Pixel).
    pub fn monitor_y(&self, i: i64) -> i64 { get_monitor_position(i as i32).y as i64 }
    /// Fenster auf Monitor `i` schieben (raylibs Vollbild-Zielmonitor). Out-of-range
    /// wird ignoriert -- raylibs set_window_monitor hat ein debug_assert, das in
    /// Debug-Builds sonst paniken wuerde.
    pub fn set_window_monitor(&mut self, i: i64) {
        if i >= 0 && i < get_monitor_count() as i64 { self.rl.set_window_monitor(i as i32); }
    }
    /// X-Position der linken oberen Fensterecke (OS-Pixel).
    pub fn window_x(&self) -> i64 { self.rl.get_window_position().x as i64 }
    /// Y-Position der linken oberen Fensterecke (OS-Pixel).
    pub fn window_y(&self) -> i64 { self.rl.get_window_position().y as i64 }
    /// Fenster an OS-Pixelposition (x, y) setzen.
    pub fn set_window_pos(&mut self, x: i64, y: i64) { self.rl.set_window_position(x as i32, y as i32); }

    /// Clip-Rechteck auf den Stack legen (Scissor). Koordinaten werden wie bei
    /// allen Draws kamera-transformiert; der Screen-Scale kommt beim Replay.
    pub fn push_clip(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (x, y) = self.w2s(x, y);
        let (w, h) = (self.ssize(w), self.ssize(h));
        self.clip_tiefe += 1;
        self.emit(Cmd::ScissorPush(x, y, w, h));
    }
    /// `false`, wenn gar kein Clip offen ist -- der Aufrufer meldet das.
    /// Ohne diese Pruefung naehme ein zu viel gesetztes SCISSOR_END dem
    /// umgebenden Code (z.B. einem `gui`-Fenster) seinen Clip weg, und der
    /// Fehler zeigte sich erst als Zeichnen ueber den Rand hinaus.
    pub fn pop_clip(&mut self) -> bool {
        if self.clip_tiefe == 0 { return false; }
        self.clip_tiefe -= 1;
        self.emit(Cmd::ScissorPop);
        true
    }
    /// Wie viele Clips gerade offen sind (fuer SCISSOR_DEPTH).
    pub fn clip_depth(&self) -> i64 { self.clip_tiefe as i64 }

    // --- Shader / Post-Processing ---
    /// Laedt einen Fragment-Shader (GLSL-Quelltext) -> Handle (Index). Laesst
    /// er sich nicht uebersetzen, ist das ein Fehler (bis 2026.53 -1, und der
    /// naechste SHADER_SET/POSTFX lief still ins Leere).
    pub fn load_shader(&mut self, code: &str) -> Result<i64, String> {
        let sh = shader_aus_quelltext(None,
                                        Some(&fuer_ziel_uebersetzen(code)));
        if !sh.is_shader_valid() {
            return Err("SHADER_LOAD: der Shader laesst sich nicht uebersetzen -- die Meldung des Grafiktreibers steht davor".into());
        }
        self.shaders.push(sh);
        self.shader_frei.push(false);
        let idx = self.shaders.len() - 1;
        self.shader_uniforme.insert(idx, crate::glsl::uniforme(code));
        Ok(idx as i64)
    }

    /// Ein Shader-Handle des Programms (nicht der eigene Nebel-Shader).
    fn check_shader(&self, h: i64, fn_: &str) -> Result<usize, String> {
        if self.nebel_sh > 0 && h == self.nebel_sh - 1 {
            return Err(crate::handle::ungueltig(fn_, "SHADER", h));
        }
        griff(fn_, "SHADER", "SHADER_FREE", h, &self.shader_frei)
    }

    /// SHADER_FREE: still, auch doppelt. Laeuft er als POSTFX, ist der aus.
    pub fn shader_free(&mut self, h: i64) -> Result<(), String> {
        if h >= 0 && (h as usize) < self.shader_frei.len() && self.shader_frei[h as usize] { return Ok(()); }
        let i = self.check_shader(h, "SHADER_FREE")?;
        self.shader_frei[i] = true;
        if self.post_shader_idx == Some(i) { self.post_shader_idx = None; }
        self.shader_uniforme.remove(&i);
        self.shader_textures.remove(&i);
        self.shader_abraeumen.push(i);
        Ok(())
    }

    /// Den Platz auf raylibs Standard-Shader setzen -- dessen Freigabe
    /// ueberspringt raylib, und gezeichnet wird mit ihm wie ohne Shader.
    fn shader_abraeumen_jetzt(&mut self, i: usize) {
        let std_sh = raylib::ffi::Shader {
            id: unsafe { raylib::ffi::rlGetShaderIdDefault() },
            locs: unsafe { raylib::ffi::rlGetShaderLocsDefault() },
        };
        let alt = std::mem::replace(&mut self.shaders[i], unsafe { Shader::from_raw(std_sh) });
        drop(alt);
    }
    /// Der Ort eines Uniforms, oder -1. Deklariert der Quelltext den Namen gar
    /// nicht, gibt es einmal je Shader und Name eine Warnung -- mit dem
    /// aehnlichsten Namen, denn im Shader zaehlt Gross/klein, im Programm nicht.
    /// Ein deklariertes, aber unbenutztes Uniform (vom Treiber wegoptimiert)
    /// bleibt still: das ist harmlos und haeufig.
    fn uniform_ort(&mut self, h: usize, name: &str, befehl: &str) -> i32 {
        let Some(sh) = self.shaders.get(h) else { return -1 };
        let loc = sh.get_shader_location(name);
        if loc >= 0 { return loc; }
        let Some(namen) = self.shader_uniforme.get(&h) else { return loc };
        if namen.iter().any(|n| n == name) { return loc; }
        if self.shader_gewarnt.insert((h, name.to_string())) {
            let gleich = namen.iter().find(|n| n.eq_ignore_ascii_case(name));
            let hinweis = match gleich {
                Some(n) => format!(" Meintest du {}? Im Shader zaehlt Gross/klein.", n),
                None => crate::aehnlich::hinweis_klein(name, namen.iter().map(|s| s.as_str())),
            };
            self.shader_warnung = Some(format!(
                "{}: der Shader hat kein uniform '{}' -- der Wert kommt nicht an.{}",
                befehl, name, hinweis));
        }
        loc
    }
    // Ein Shader, den es nicht gibt, ist ein Fehler (bis 2026.53 lief
    // SHADER_SET(99, ...) still ins Leere).
    pub fn shader_set_float(&mut self, h: i64, name: &str, v: f64) -> Result<(), String> {
        let i = self.check_shader(h, "SHADER_SET")?;
        let loc = self.uniform_ort(i, name, "SHADER_SET");
        if loc >= 0 { self.shaders[i].set_shader_value(loc, v as f32); }
        Ok(())
    }
    pub fn shader_set_vec2(&mut self, h: i64, name: &str, x: f64, y: f64) -> Result<(), String> {
        let i = self.check_shader(h, "SHADER_SET2")?;
        let loc = self.uniform_ort(i, name, "SHADER_SET2");
        if loc >= 0 { self.shaders[i].set_shader_value(loc, [x as f32, y as f32]); }
        Ok(())
    }
    pub fn shader_set_vec3(&mut self, h: i64, name: &str, x: f64, y: f64, z: f64) -> Result<(), String> {
        let i = self.check_shader(h, "SHADER_SET3")?;
        let loc = self.uniform_ort(i, name, "SHADER_SET3");
        if loc >= 0 { self.shaders[i].set_shader_value(loc, [x as f32, y as f32, z as f32]); }
        Ok(())
    }
    /// SHADER_SET_ARRAY(shader, name$, werte): `uniform float[]` fuellen.
    /// Bisher liess sich pro Aufruf nur EIN Wert setzen -- damit waren
    /// Effekte, die eine Liste brauchen (Lichtpositionen, Farbverlaufs-Stufen,
    /// Wellen-Parameter), gar nicht anzusteuern.
    pub fn shader_set_array(&mut self, h: i64, name: &str, vals: &[f64]) -> Result<(), String> {
        if vals.is_empty() {
            return Err("SHADER_SET_ARRAY: Werte-Array ist leer".into());
        }
        self.check_shader(h, "SHADER_SET_ARRAY")?;
        let loc = self.uniform_ort(h as usize, name, "SHADER_SET_ARRAY");
        let sh = &mut self.shaders[h as usize];
        if loc < 0 {
            // Kein Fehler: ein Uniform, das der Shader wegoptimiert hat, ist
            // ein haeufiger und harmloser Fall (wie bei SHADER_SET).
            return Ok(());
        }
        let v: Vec<f32> = vals.iter().map(|x| if x.is_finite() { *x as f32 } else { 0.0 }).collect();
        sh.set_shader_value_v(loc, &v);
        Ok(())
    }
    /// SHADER_SET_TEXTURE(shader, name$, bild): zweiten Sampler belegen.
    /// Ohne das war jeder Shader auf die EINE Textur beschraenkt, die raylib
    /// selbst bindet -- Masken, Paletten-Nachschlagetabellen, Normal-Maps in
    /// 2D und Ueberblendungen zwischen zwei Bildern waren unmoeglich.
    pub fn shader_set_texture(&mut self, h: i64, name: &str, img: i64) -> Result<(), String> {
        // ffi::Texture2D ist Copy -- vorher herauskopieren, damit `self.textures`
        // nicht ausgeliehen bleibt, waehrend `self.shaders` veraendert wird.
        let tex: raylib::ffi::Texture2D = *self.textures.get(img.max(0) as usize)
            .ok_or_else(|| self.tex_fehler(img, "SHADER_SET_TEXTURE"))?
            .tex;
        let idx = self.check_shader(h, "SHADER_SET_TEXTURE")?;
        let loc = self.uniform_ort(idx, name, "SHADER_SET_TEXTURE");
        if loc < 0 { return Ok(()); }            // Uniform wegoptimiert: harmlos
        // Nur vormerken -- gesetzt wird beim Zeichnen (siehe Feld-Kommentar).
        let slots = self.shader_textures.entry(idx).or_default();
        match slots.iter_mut().find(|(l, _)| *l == loc) {
            Some(slot) => slot.1 = tex,
            None => slots.push((loc, tex)),
        }
        Ok(())
    }
    /// SHADER_SET_MATRIX(shader, name$, mat): MAT4 aus dem `m3d`-Modul als
    /// `uniform mat4` -- eigene Projektionen/Bone-Transformationen im Shader.
    pub fn shader_set_matrix(&mut self, h: i64, name: &str, m: &[f32; 16]) -> Result<(), String> {
        self.check_shader(h, "SHADER_SET_MATRIX")?;
        let loc = self.uniform_ort(h as usize, name, "SHADER_SET_MATRIX");
        let sh = &mut self.shaders[h as usize];
        if loc >= 0 {
            // m3d liefert column-major (wie OpenGL), raylibs Matrix ist
            // row-major -> beim Umfuellen transponieren.
            sh.set_shader_value_matrix(loc, raylib::math::Matrix {
                m0: m[0], m1: m[1], m2: m[2], m3: m[3],
                m4: m[4], m5: m[5], m6: m[6], m7: m[7],
                m8: m[8], m9: m[9], m10: m[10], m11: m[11],
                m12: m[12], m13: m[13], m14: m[14], m15: m[15],
            });
        }
        Ok(())
    }

    /// Aktiven Post-Processing-Shader setzen (-1 = aus).
    pub fn set_postfx(&mut self, h: i64, massstab: Option<f64>) -> Result<(), String> {
        if let Some(m) = massstab {
            if !(0.25..=1.0).contains(&m) {
                return Err(format!("POSTFX: der Massstab muss zwischen 0.25 und 1 liegen, nicht {}", m));
            }
            self.post_massstab = m as f32;
        } else {
            self.post_massstab = 1.0;
        }
        // -1 (oder jede negative Zahl) schaltet aus; ein Shader, den es nicht
        // gibt, ist ein Fehler (bis 2026.53 schaltete POSTFX(99) still aus).
        self.post_shader_idx = if h < 0 { None } else { Some(self.check_shader(h, "POSTFX")?) };
        Ok(())
    }

    pub fn quit_requested(&self) -> bool {
        if let Some(mx) = self.max_frames {
            if self.frame_count >= mx { return true; }
        }
        fenster_soll_zu(&self.rl)
    }

    // --- Shadow-Mapping ---
    /// Aktiviert Shadow-Mapping: legt ein sampleable Depth-FBO an und cached die
    /// Shader-Locations. Braucht Beleuchtung (LIGHT_ENABLE wird ggf. nachgeholt).
    pub fn shadow_enable(&mut self, res: i32) -> Result<(), String> {
        if self.light_shader.is_none() { self.light_enable(); }
        let res = res.clamp(256, 4096);
        if self.shadow_fbo == 0 {
            unsafe {
                let fbo = raylib::ffi::rlLoadFramebuffer();
                if fbo == 0 { return Err("SHADOW_ENABLE: Framebuffer fehlgeschlagen".into()); }
                raylib::ffi::rlEnableFramebuffer(fbo);
                let depth = raylib::ffi::rlLoadTextureDepth(res, res, false);
                // RL_ATTACHMENT_DEPTH=100, RL_ATTACHMENT_TEXTURE2D=100.
                raylib::ffi::rlFramebufferAttach(fbo, depth, 100, 100, 0);
                raylib::ffi::rlDisableFramebuffer();
                self.shadow_fbo = fbo;
                self.shadow_depth = depth;
            }
        } else if res != self.shadow_res {
            // Review-Fund: ein ZWEITER SHADOW_ENABLE-Aufruf mit anderer
            // Aufloesung aktualisierte bisher nur `self.shadow_res` (das
            // Viewport/Shader-Uniform in render_shadow_map lesen) -- die
            // tatsaechliche Depth-Textur blieb in ihrer URSPRUENGLICHEN
            // Groesse angelegt. Viewport/Shader gingen danach von einer
            // Aufloesung aus, die nicht zur echten Textur passte (falsch
            // skalierte/abgeschnittene/aliasing Schatten). Depth-Attachment
            // am bestehenden FBO neu anlegen statt nur die Zahl zu aendern.
            unsafe {
                raylib::ffi::rlEnableFramebuffer(self.shadow_fbo);
                raylib::ffi::rlUnloadTexture(self.shadow_depth);
                let depth = raylib::ffi::rlLoadTextureDepth(res, res, false);
                raylib::ffi::rlFramebufferAttach(self.shadow_fbo, depth, 100, 100, 0);
                raylib::ffi::rlDisableFramebuffer();
                self.shadow_depth = depth;
            }
        }
        self.shadow_res = res;
        let (vp, map, r, on) = {
            let sh = self.light_shader.as_ref().unwrap();
            (sh.get_shader_location("lightVP"), sh.get_shader_location("shadowMap"),
             sh.get_shader_location("shadowMapResolution"), sh.get_shader_location("shadowsEnabled"))
        };
        self.loc_light_vp = vp; self.loc_shadow_map = map;
        self.loc_shadow_res = r; self.loc_shadows_on = on;
        self.shadow_enabled = true;
        Ok(())
    }
    pub fn shadow_area(&mut self, size: f64, dist: f64) {
        self.shadow_area = (size as f32).max(1.0);
        self.shadow_dist = (dist as f32).max(1.0);
    }
    pub fn shadow_target(&mut self, x: f32, y: f32, z: f32) { self.shadow_target = [x, y, z]; }

    /// Rendert die beleuchteten Modelle aus Sicht des (ersten) directional
    /// Lights in die Depth-Map und setzt lightVP + bindet die Map an Slot 10.
    fn render_shadow_map(&mut self) {
        if !self.shadow_enabled || self.light_shader.is_none() { return; }
        // Schattenwerfendes Licht = erstes AKTIVES directional (kind 0). Sonst
        // aus. Review-Fund: ohne den enabled-Check waehlte diese Suche ein per
        // LIGHT_SET_ENABLED(false) deaktiviertes directional Light an Index 0
        // weiter aus, obwohl update_light_uniforms() die Szene bereits korrekt
        // nur aus den AKTIVEN Lichtern beleuchtet -- der Schatten zeigte dann
        // in eine Richtung, die nicht zum sichtbaren Licht passte.
        let dir = match self.lights.iter().find(|l| l.kind == 0 && l.enabled) {
            Some(l) => {
                let d = [l.target[0] - l.pos[0], l.target[1] - l.pos[1], l.target[2] - l.pos[2]];
                let len = (d[0]*d[0] + d[1]*d[1] + d[2]*d[2]).sqrt().max(1e-6);
                [d[0]/len, d[1]/len, d[2]/len]
            }
            None => {
                if self.loc_shadows_on >= 0 {
                    let loc = self.loc_shadows_on;
                    self.light_shader.as_mut().unwrap().set_shader_value(loc, 0i32);
                }
                return;
            }
        };
        let t = self.shadow_target;
        let cam_pos = Vector3::new(t[0] - dir[0]*self.shadow_dist,
                                   t[1] - dir[1]*self.shadow_dist,
                                   t[2] - dir[2]*self.shadow_dist);
        let light_cam = Camera3D::orthographic(
            cam_pos, Vector3::new(t[0], t[1], t[2]), Vector3::new(0.0, 1.0, 0.0), self.shadow_area*2.0);
        let ffi_cam: raylib::ffi::Camera3D = light_cam.into();
        let res = self.shadow_res;
        let (win_w, win_h) = (self.width*self.scale, self.height*self.scale);
        let white = raylib::ffi::Color { r: 255, g: 255, b: 255, a: 255 };
        let (lv, lp);
        unsafe {
            raylib::ffi::rlEnableFramebuffer(self.shadow_fbo);
            raylib::ffi::rlViewport(0, 0, res, res);
            raylib::ffi::rlClearScreenBuffers();
            raylib::ffi::BeginMode3D(ffi_cam);
            lv = raylib::ffi::rlGetMatrixModelview();
            lp = raylib::ffi::rlGetMatrixProjection();
            for cmd in &self.cmds3d {
                match cmd {
                    Cmd3D::Model(i, x, y, z, sc, _) | Cmd3D::ModelWires(i, x, y, z, sc, _) => {
                        if let Some(m) = self.models.get(*i) {
                            raylib::ffi::DrawModel(*m.as_ref(),
                                raylib::ffi::Vector3 { x: *x, y: *y, z: *z }, *sc, white);
                        }
                    }
                    Cmd3D::ModelEx(i, x, y, z, ax, ay, az, ang, sc, _) => {
                        if let Some(m) = self.models.get(*i) {
                            raylib::ffi::DrawModelEx(*m.as_ref(),
                                raylib::ffi::Vector3 { x: *x, y: *y, z: *z },
                                raylib::ffi::Vector3 { x: *ax, y: *ay, z: *az }, *ang,
                                raylib::ffi::Vector3 { x: *sc, y: *sc, z: *sc }, white);
                        }
                    }
                    // MODEL_MATRIX wirft denselben Schatten wie MODEL -- bis
                    // 2026.27 fehlte es hier, und alles, was sich dreht
                    // (Physik, Bones), stand ohne Schatten auf dem Boden.
                    Cmd3D::ModelMatrix(i, mat, _) => {
                        if let Some(m) = self.models.get(*i) {
                            raylib::ffi::rlPushMatrix();
                            raylib::ffi::rlMultMatrixf(mat.as_ptr());
                            raylib::ffi::DrawModel(*m.as_ref(),
                                raylib::ffi::Vector3 { x: 0.0, y: 0.0, z: 0.0 }, 1.0, white);
                            raylib::ffi::rlPopMatrix();
                        }
                    }
                    _ => {}
                }
            }
            raylib::ffi::EndMode3D();
            raylib::ffi::rlDisableFramebuffer();
            raylib::ffi::rlViewport(0, 0, win_w, win_h);
        }
        // lightVP = lightView * lightProj (== raylibs MatrixMultiply(view, proj)).
        let lvp = Matrix::from(lv) * Matrix::from(lp);
        let (loc_vp, loc_res, loc_on, loc_map, depth) =
            (self.loc_light_vp, self.loc_shadow_res, self.loc_shadows_on, self.loc_shadow_map, self.shadow_depth);
        let sh = self.light_shader.as_mut().unwrap();
        if loc_vp >= 0 { sh.set_shader_value_matrix(loc_vp, lvp); }
        if loc_res >= 0 { sh.set_shader_value(loc_res, res); }
        if loc_on >= 0 { sh.set_shader_value(loc_on, 1i32); }
        if loc_map >= 0 { sh.set_shader_value(loc_map, 10i32); }   // Sampler -> Texture-Unit 10
        // Depth-Textur an Unit 10 binden (Material-Maps nutzen 0..2 -> kein Clash).
        unsafe {
            raylib::ffi::rlActiveTextureSlot(10);
            raylib::ffi::rlEnableTexture(depth);
        }
    }

    // --- Barrierefreiheit ---------------------------------------------------
    /// Hat ein Hilfsprogramm (Bildschirmleser, Lupe, Sprachsteuerung) nach dem
    /// Baum gefragt? Erst dann lohnt es, einen zu bauen.
    pub fn a11y_aktiv(&self) -> bool { self.a11y.as_ref().map_or(false, |a| a.aktiv()) }
    /// Aktionen des Hilfsprogramms seit dem letzten Abruf.
    pub fn a11y_aktionen(&mut self) -> Vec<accesskit::ActionRequest> {
        self.a11y.as_mut().map(|a| a.aktionen()).unwrap_or_default()
    }
    /// Stufe 4: hat ein Hilfsprogramm nach dem Baum eines nativen Fensters
    /// gefragt? Die Flaechen, fuer die es gilt.
    pub fn a11y_nativ_aktiv(&self) -> Vec<u32> {
        self.nativ.iter().filter(|p| p.a11y.as_ref().map_or(false, |a| a.aktiv())).map(|p| p.id).collect()
    }
    /// Aktionen an native Fenster, je mit ihrer Flaeche.
    pub fn a11y_nativ_aktionen(&mut self) -> Vec<(u32, accesskit::ActionRequest)> {
        let mut v = Vec::new();
        for p in self.nativ.iter_mut() {
            if let Some(a) = p.a11y.as_mut() { for r in a.aktionen() { v.push((p.id, r)); } }
        }
        v
    }
    /// Den Baum eines nativen Fensters uebergeben.
    pub fn a11y_nativ_senden(&mut self, id: u32, baum: accesskit::TreeUpdate) {
        if let Some(a) = self.nativ_platz_mut(id).and_then(|p| p.a11y.as_mut()) { a.senden(|| baum); }
    }
    /// Einen vollstaendigen Baum uebergeben (aus GUI_UPDATE).
    pub fn a11y_senden(&mut self, baum: accesskit::TreeUpdate) {
        if let Some(a) = self.a11y.as_mut() { a.senden(|| baum); self.a11y_versorgt = true; }
    }
    /// Fenstertitel (SCREEN/SETWINDOWTITLE) -- Name des Wurzelknotens.
    pub fn fenster_titel(&self) -> &str { &self.titel }
    /// Ansage fuer den Bildschirmleser aus einem Programm OHNE gui (SPEAK):
    /// landet im Fenster-Baum von `a11y_bild_ende`. Der Zaehler macht aus
    /// derselben Ansage zweimal eine Aenderung (wechselndes Leerzeichen).
    pub fn a11y_ansagen(&mut self, text: String, dringend: bool) {
        self.ansage = text;
        self.ansage_dringend = dringend;
        self.ansage_nr = self.ansage_nr.wrapping_add(1);
    }
    /// Am Ende jedes Bildes: hat kein GUI_UPDATE einen Baum geschickt, bekommt
    /// das Hilfsprogramm wenigstens das Fenster mit seinem Titel -- sonst
    /// bliebe ein Programm ohne gui fuer immer bei "noch kein Baum".
    fn a11y_bild_ende(&mut self) {
        // Lage und Fokus des Fensters nachmelden (Linux braucht beides von
        // uns, macOS den Fokus; unter Windows sind es No-Ops). Nur bei
        // Aenderung -- die Adapter merken sich den letzten Stand selbst.
        if let Some(a) = self.a11y.as_mut() {
            let pos = self.rl.get_window_position();
            a.fenster_lage(pos.x as i32, pos.y as i32, self.width * self.scale, self.height * self.scale);
            a.fenster_fokus(self.rl.is_window_focused());
        }
        // Dasselbe je nativem Fenster (Stufe 4).
        for p in self.nativ.iter_mut() {
            let (x, y) = p.f.lage();
            let (pb, ph, fokus) = (p.pb, p.ph, p.e.fokus);
            if let Some(a) = p.a11y.as_mut() { a.fenster_lage(x, y, pb, ph); a.fenster_fokus(fokus); }
        }
        if self.a11y_aktiv() && !self.a11y_versorgt {
            use accesskit::{Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
            let mut root = Node::new(Role::Window);
            root.set_label(self.titel.clone());
            let mut nodes = Vec::new();
            if !self.ansage.is_empty() {
                use accesskit::Live;
                let mut an = Node::new(Role::Label);
                an.set_live(if self.ansage_dringend { Live::Assertive } else { Live::Polite });
                let mut t = self.ansage.clone();
                if self.ansage_nr % 2 == 1 { t.push(' '); }
                an.set_value(t.clone());
                an.set_label(t);
                nodes.push((NodeId(crate::a11y::ids::ANSAGE), an));
                root.set_children(vec![NodeId(crate::a11y::ids::ANSAGE)]);
            }
            nodes.push((NodeId(crate::a11y::ids::ROOT), root));
            let baum = TreeUpdate {
                nodes,
                tree: Some(TreeInfo::new(NodeId(crate::a11y::ids::ROOT))),
                tree_id: TreeId::ROOT,
                focus: NodeId(crate::a11y::ids::ROOT),
            };
            if let Some(a) = self.a11y.as_mut() { a.senden(|| baum); }
        }
        self.a11y_versorgt = false;
    }

    /// Darf ein Schirmbefehl laufen? Ein sichtbares Fenster (SCREEN) -- oder
    /// ein aktives Render-Ziel, in das absichtlich neben den Schirm gezeichnet
    /// wird.
    pub fn schirm_bereit(&self) -> bool { self.sichtbar || self.active_rt.is_some() }

    /// Wurde gezeichnet, aber nie gezeigt? dhrt ZEICHNET nicht sofort, es
    /// sammelt die Befehle und spielt sie beim FLIP ab (Layer in z-Reihen-
    /// folge). Ein Programm mit SCREEN und Zeichenbefehlen, aber ohne FLIP,
    /// zeigt darum ein leeres Fenster -- in QBasic oder Blitz waere dasselbe
    /// Programm richtig. Am Programmende einen Satz wert.
    pub fn nie_gezeigt(&self) -> bool {
        self.sichtbar && self.flips == 0 && self.layers.iter().any(|l| !l.cmds.is_empty())
    }

    /// Die Fonts mit ihrer Quelle an schriftschaerfe.rs melden: geladene
    /// (nicht freigegeben, keine SDF-Schrift, mit Datei) und die
    /// Ausweich-Schriften. Ein Bitmap-Font (LOADFONT_IMAGE) hat keinen Pfad
    /// und bleibt, wie er ist.
    fn schaerfe_anmelden(&self) {
        let ausweich_zeichen: Vec<String> = self.ausweich.iter()
            .map(|a| a.zeichen.iter().filter_map(|&c| char::from_u32(c)).collect()).collect();
        let eigene = self.fonts.iter().enumerate().filter_map(|(i, f)| {
            if self.font_frei.get(i).copied().unwrap_or(true) || sdf::ist(i as i64) { return None; }
            let (p, z, _) = self.font_herkunft.get(i)?;
            Some((f.texture.id, p.as_str(), z.as_str()))
        });
        let ausweich = self.ausweich.iter().zip(ausweich_zeichen.iter())
            .map(|(a, z)| (a.font.texture.id, a.datei.as_str(), z.as_str()));
        crate::schriftschaerfe::bild_beginnen(eigene.chain(ausweich));
    }

    pub fn flip(&mut self) {
        self.leerlauf_frist();
        self.zeiger_anwenden();
        crate::stillfenster::zurueckgeben(fenster_handle(&mut self.rl));
        self.flips += 1;
        // Mit fester Bildzahl laeuft die Spieluhr (TWEEN, SHAKE, timer) mit
        // den Bildern -- wie DELTA (spieluhr.rs).
        if self.max_frames.is_some() { crate::spieluhr::bild(self.uhr_jetzt()); }
        // Glyphen auf Zuruf: was dieses Bild ohne Glyphe aufzeichnete, wird
        // VOR dem Rendern gebacken -- das erste Bild ist dann schon richtig.
        self.ausweich_nachladen();
        // Was die Leinwand-Befehle gezeichnet haben, jetzt einmal hochladen.
        self.texturen_nachladen();
        self.a11y_bild_ende();
        // Licht-Uniforms (viewPos/ambient/Lichter) vor dem 3D-Pass aktualisieren.
        self.update_light_uniforms();
        self.update_inst_light_uniforms();
        self.render_shadow_map();
        // Schrift in jeder Groesse scharf: welche Fonts es jetzt gibt und
        // woraus sie gebacken sind (schriftschaerfe.rs).
        self.schaerfe_anmelden();
        crate::bildschaerfe::bild_beginnen();
        let s = self.scale;
        let clear_color = self.clear_color;
        let mut order: Vec<usize> = (0..self.layers.len()).collect();
        order.sort_by_key(|&i| self.layers[i].z);
        // RT-Groesse = Fenstergroesse (bekannt, ohne mehrdeutigen Textur-Query).
        let (tw, th) = ((self.width * self.scale) as f32, (self.height * self.scale) as f32);
        // HDR-IBL-Maps: im Draw-Kontext (binnen begin_drawing) an Slots 11/12/13
        // binden, damit die Bindung sicher bis zum Modell-Draw steht.
        let ibl = (self.use_ibl_maps, self.ibl_irradiance, self.ibl_prefilter, self.ibl_brdf);
        // Skybox-Info (Shader-ID + Locs + env-Cubemap), falls aktiv + HDR geladen.
        let sky_env = match &self.skybox_bild { Some(t) => (t.id, 1), None => (self.ibl_env, 0) };
        let skybox = if self.skybox_enabled && sky_env.0 != 0 {
            self.skybox_shader.as_ref().map(|s| (s.id, self.skybox_loc_proj, self.skybox_loc_view, sky_env.0,
                                                 self.skybox_loc_ldr, sky_env.1))
        } else { None };
        // m3d-Kamera-Overrides vor dem (borrowenden) Destructure kopieren (Copy).
        let cam_view = self.cam3d_view;
        let cam_proj = self.cam3d_proj;
        // Instancing-Shader (ffi::Shader = Copy) fuer den DrawMeshInstanced-Pfad.
        let inst_ffi = self.inst_shader.as_ref().map(|s| *s.as_ref());
        // Kleines Ziel fuer den Post-Shader (POSTFX mit Massstab < 1): einmal je
        // Groesse anlegen, weich vergroessert.
        let klein_mass = if self.post_shader_idx.is_some() && self.post_massstab < 1.0 {
            Some(((tw * self.post_massstab).round().max(1.0) as u32, (th * self.post_massstab).round().max(1.0) as u32))
        } else { None };
        if let Some((kw, kh)) = klein_mass {
            let neu = !matches!(self.post_klein, Some((_, w, h)) if w == kw && h == kh);
            if neu {
                self.post_klein = render_ziel(&mut self.rl, &self.thread, kw, kh).ok().map(|rt| {
                    unsafe { raylib::ffi::SetTextureFilter(rt.texture, 1 /*BILINEAR*/); }
                    (rt, kw, kh)
                });
            }
        }
        let Graphics { rl, thread, layers, textures, fonts, ausweich, font_glyphs, cmds3d, cam3d, models,
            light_shader, normal_mapped, loc_use_normal, pbr_params, loc_metalness, loc_roughness,
            emissive, loc_emissive,
            scene_rt, shaders, shader_textures, post_shader_idx, render_targets, post_klein, .. } = self;
        let mat_locs = (*loc_use_normal, *loc_metalness, *loc_roughness, *loc_emissive);
        let ausweich: &[Ausweich] = ausweich.as_slice();
        let font_glyphs: &[std::collections::HashSet<u32>] = font_glyphs.as_slice();
        let nmap_set: &std::collections::HashSet<usize> = normal_mapped;
        let pbr_ref: &std::collections::HashMap<usize, (f32, f32)> = pbr_params;
        let emis_ref: &std::collections::HashMap<usize, (f32, f32, f32, f32)> = emissive;
        let cam = *cam3d;
        // Render-Targets zuerst auf ihre Texturen rendern (nur die, in die dieser
        // Frame gezeichnet wurde -- leere behalten ihren Inhalt), und jedes nach
        // denen, die es selbst zeigt. Bis 2026.62 gab es fuer RENDERTARGET_DRAW
        // in einem Ziel gar keine anderen Ziele: es zeichnete still nichts.
        {
            let mut wurzeln: Vec<usize> = (0..render_targets.len()).filter(|&i| !render_targets[i].cmds.is_empty()).collect();
            // Das zuletzt begonnene zuerst: zeichnen sich zwei gegenseitig, geht
            // es so in der Reihenfolge des Programms, und das erste sieht vom
            // zweiten das vorige Bild.
            wurzeln.sort_by_key(|&i| std::cmp::Reverse(render_targets[i].begonnen));
            let v = ZielVorrat { textures, fonts, ausweich, font_glyphs, cam };
            for i in ziel_folge(&wurzeln, |i| render_targets[i].braucht()) {
                ziel_abspielen(rl, thread, render_targets, i, &v, false);
            }
        }
        let rts: &[RenderTarget] = render_targets;
        // Post-FX aktiv? -> (Shader-Index, Render-Target). Sonst direkt zeichnen.
        let postfx = match *post_shader_idx {
            Some(i) if i < shaders.len() => scene_rt.as_mut().map(|rt| (i, rt)),
            _ => None,
        };
        if let Some((idx, rt)) = postfx {
            // 1) Szene in die RenderTexture rendern.
            {
                let roh: raylib::ffi::RenderTexture2D = **rt;
                let mut tx = rl.begin_texture_mode(thread, rt);
                UNSCHAERFE_ZIEL.with(|z| z.set(Some((tw as i32, th as i32))));
                SCHICHT_ZIEL.with(|z| z.set(Some((tw as i32, th as i32, Some(roh)))));
                render_scene(&mut tx, s, Some(clear_color), layers, &order, textures, fonts, ausweich, font_glyphs, cmds3d, cam, models, light_shader.as_mut(), mat_locs, nmap_set, pbr_ref, emis_ref, ibl, rts, skybox, cam_view, cam_proj, inst_ffi);
                schicht_abschliessen();
                UNSCHAERFE_ZIEL.with(|z| z.set(None));
                SCHICHT_ZIEL.with(|z| z.set(None));
            }
            // 2) RT per Fragment-Shader auf den Screen praesentieren (Y-flip).
            let src = Rectangle::new(0.0, 0.0, tw, -th);
            let dst = Rectangle::new(0.0, 0.0, tw, th);
            // Mit Massstab < 1: der Shader rechnet in das kleine Ziel, das dann
            // weich auf den Schirm vergroessert wird (beide Male mit Y-flip).
            let klein = if klein_mass.is_some() { post_klein.as_mut() } else { None };
            // Verkleinert liest der Shader die Szene (Text im Bild) zwischen den
            // Punkten -- weich statt naechster Punkt, sonst fallen Striche weg.
            unsafe { raylib::ffi::SetTextureFilter(rt.texture, if klein.is_some() { 1 } else { 0 }); }
            if let Some((krt, kw, kh)) = klein {
                let (kw, kh) = (*kw as f32, *kh as f32);
                {
                    let mut tx = rl.begin_texture_mode(thread, krt);
                    tx.clear_background(Color::BLACK);
                    let sh_ffi = *shaders[idx].as_ref();
                    let mut sm = tx.begin_shader_mode(&mut shaders[idx]);
                    if let Some(slots) = shader_textures.get(&idx) {
                        for (loc, tex) in slots {
                            unsafe { raylib::ffi::SetShaderValueTexture(sh_ffi, *loc, *tex); }
                        }
                    }
                    sm.draw_texture_pro(&*rt, src, Rectangle::new(0.0, 0.0, kw, kh), Vector2::zero(), 0.0, Color::WHITE);
                }
                let mut d = rl.begin_drawing(thread);
                d.clear_background(Color::BLACK);
                d.draw_texture_pro(&*krt, Rectangle::new(0.0, 0.0, kw, -kh), dst, Vector2::zero(), 0.0, Color::WHITE);
            } else {
            let mut d = rl.begin_drawing(thread);
            d.clear_background(Color::BLACK);
            {
                // ffi::Shader ist Copy -- vor dem mutablen Ausleihen kopieren.
                let sh_ffi = *shaders[idx].as_ref();
                let mut sm = d.begin_shader_mode(&mut shaders[idx]);
                // Zusaetzliche Sampler JETZT setzen -- `SetShaderValueTexture`
                // ruft glUniform1i auf dem gerade aktiven Programm, vorher waere
                // es am falschen gelandet (Sampler bliebe schwarz).
                if let Some(slots) = shader_textures.get(&idx) {
                    for (loc, tex) in slots {
                        unsafe { raylib::ffi::SetShaderValueTexture(sh_ffi, *loc, *tex); }
                    }
                }
                sm.draw_texture_pro(&*rt, src, dst, Vector2::zero(), 0.0, Color::WHITE);
            }
            }
        } else {
            let mut d = rl.begin_drawing(thread);
            UNSCHAERFE_ZIEL.with(|z| z.set(Some((tw as i32, th as i32))));
            SCHICHT_ZIEL.with(|z| z.set(Some((tw as i32, th as i32, None))));
            render_scene(&mut d, s, Some(clear_color), layers, &order, textures, fonts, ausweich, font_glyphs, cmds3d, cam, models, light_shader.as_mut(), mat_locs, nmap_set, pbr_ref, emis_ref, ibl, rts, skybox, cam_view, cam_proj, inst_ffi);
            schicht_abschliessen();
            UNSCHAERFE_ZIEL.with(|z| z.set(None));
            SCHICHT_ZIEL.with(|z| z.set(None));
        }
        // Web (emscripten): nach dem Praesentieren (EndDrawing oben beim Drop des
        // Draw-Handles) ans Browser-Event-Loop yielden -- sonst blockiert der
        // DH-Render-Loop den Main-Thread und der Tab haengt. ASYNCIFY wickelt den
        // Stack ab; beim naechsten Frame geht es hier weiter.
        #[cfg(target_os = "emscripten")]
        {
            unsafe { dhrt_bild_abwarten(self.web_bildabstand); }
            web_abgegeben();
            crate::web_speicher::takt();
        }

        // Aufgezeichnete Eingabe einspeisen. Muss HIER stehen: das Draw-Handle
        // ist gerade gedroppt worden (= EndDrawing), raylib hat die echte
        // Eingabe fuer den naechsten Frame schon eingelesen -- die eingespeisten
        // Werte ueberschreiben sie also und gelten fuer genau diesen Frame.
        self.automation_tick();

        // Weg E: die nativen Fenster zeigen (ihre Render-Ziele sind oben
        // schon abgespielt, EndDrawing hat geflusht) und ihre Eingabe
        // dieses Bildes abholen (die Rueckrufe liefen in glfwPollEvents).
        self.nativ_bild();

        // Was am Tray-Symbol geschah, gilt jetzt ein Bild lang (tray.rs).
        crate::tray::abholen();

        // Klicks, die ganz in der Luecke seit dem letzten Bild lagen:
        // raylib sieht sie nicht (flanken.rs), also gelten sie jetzt ein Bild
        // lang als gedrueckt.
        let (druck, los) = crate::flanken::abholen();
        for t in 0..crate::flanken::TASTEN {
            let (unten, flanke) = match Self::mouse_btn(t as i64) {
                Some(x) => (self.rl.is_mouse_button_down(x), self.rl.is_mouse_button_pressed(x)),
                None => (false, false),
            };
            self.maus_halt[t] = crate::flanken::weiter(self.maus_halt[t], druck[t], los[t], unten, flanke);
        }
        // Dasselbe fuer Tasten: weitergeschaltet werden die beruehrten und
        // die, deren Verlaengerung gerade laeuft oder endet.
        let mut beruehrt: Vec<(usize, u32, u32)> = crate::flanken::tasten_abholen();
        for (t, h) in self.tasten_halt.iter().enumerate() {
            if (h.unten || h.los) && !beruehrt.iter().any(|b| b.0 == t) { beruehrt.push((t, 0, 0)); }
        }
        for (t, d, l) in beruehrt {
            let (unten, flanke) = match raylib::core::input::key_from_i32(t as i32) {
                Some(k) => (self.rl.is_key_down(k), self.rl.is_key_pressed(k)),
                None => (false, false),
            };
            self.tasten_halt[t] = crate::flanken::weiter(self.tasten_halt[t], d, l, unten, flanke);
        }

        self.belegung_auffrischen();

        // Abgelegte Dateien fuer das naechste Bild: raylib (Hineinziehen) und
        // der Finder (finder.rs). `load_dropped_files` gibt die Liste bei
        // raylib wieder frei -- darum genau EINMAL je Bild.
        self.abgelegt.clear();
        if self.rl.is_file_dropped() {
            let liste = self.rl.load_dropped_files();
            self.abgelegt.extend(liste.paths().iter().map(|s| s.to_string()));
        }
        self.abgelegt.extend(crate::finder::abholen());

        // Layer + 3D-Befehle fuer den naechsten Frame leeren (Immediate-Mode).
        for l in self.layers.iter_mut() { l.cmds.clear(); }
        self.cmds3d.clear();
        // Was IMAGE_FREE/MODEL_FREE in diesem Bild freigab, ist jetzt gezeichnet.
        for i in std::mem::take(&mut self.tex_abraeumen) {
            let _ = self.textur_abraeumen(i);
        }
        for i in std::mem::take(&mut self.model_abraeumen) {
            self.modell_abraeumen(i);
        }
        for i in std::mem::take(&mut self.shader_abraeumen) {
            self.shader_abraeumen_jetzt(i);
        }
        for i in std::mem::take(&mut self.font_abraeumen) {
            self.font_abraeumen_jetzt(i);
        }
        for i in std::mem::take(&mut self.rt_abraeumen) {
            self.rt_abraeumen_jetzt(i);
        }
        // Der Abspieler schliesst offen gebliebene Clips am Bildende; der
        // Zaehler muss ihm folgen, sonst schleppte ein vergessenes SCISSOR
        // seine Tiefe ins naechste Bild und SCISSOR_END traefe dort ins Leere.
        self.clip_tiefe = 0;
        // Review-Fund: CLAUDE.md/docs dokumentieren "LAYER_END() -- zurueck
        // zum Main-Buffer (optional, FLIP macht's auch)" -- das stimmte
        // bisher nicht: weder `active` (aktive Layer) noch `active_rt`
        // (aktives Render-Target) wurden hier zurueckgesetzt. Ein Frame, der
        // mit `LAYER("ui") : TEXT(...) : FLIP()` endet (ohne explizites
        // LAYER_END()), liess ALLE Draws des naechsten Frames -- inklusive
        // CLS() -- weiter in die "ui"-Layer laufen, die Haupt-/Hintergrund-
        // Zeichnungen verschwanden dadurch effektiv hinter der UI-Layer.
        // Ein vergessenes RENDERTARGET_END() verschluckte auf dieselbe Art
        // alle folgenden Frames komplett (sie liefen weiter ins Render-
        // Target statt auf den Screen).
        self.active = 0;
        self.active_rt = None;
        self.frame_count += 1;
        // Web: raylib setzt die Leinwand nach dem Anlegen noch einmal selbst --
        // die ersten Bilder lang nachziehen, danach steht sie.
        #[cfg(target_os = "emscripten")]
        if self.frame_count <= 8 {
            web_leinwand_groesse(self.width * self.scale, self.height * self.scale);
        }
        // CAMERA_SHAKE: Offset fuer den naechsten Frame wuerfeln/abklingen.
        self.update_shake();
        // Headless-Screenshot beim Erreichen der Frame-Grenze.
        if let (Some(mx), Some(path), false) = (self.max_frames, self.screenshot.clone(), self.shot_taken) {
            if self.frame_count >= mx {
                if let Err(e) = self.write_screenshot(&path, "DHRT_SCREENSHOT") {
                    eprintln!("{}", crate::meldung::t(&e));
                }
                self.shot_taken = true;
                // `dhrt bild`: das Bild ist gesichert, mehr war nicht verlangt.
                // Ohne das liefe ein Programm, das nicht nach QUITREQUESTED
                // fragt (`WHILE TRUE`), ueber das Bildlimit hinaus endlos weiter.
                if crate::umgebung::var("DHRT_FRAME_END").is_ok() {
                    std::process::exit(0);
                }
            }
        }
        // Kontaktbogen: in festen Abstaenden aufnehmen, am Ende zusammensetzen.
        if self.contact_path.is_some() && !self.contact_written {
            if self.frame_count % self.contact_every == 0 { self.contact_capture(); }
            let voll = self.contact_shots.len() >= self.contact_max;
            let ende = self.max_frames.map(|mx| self.frame_count >= mx).unwrap_or(false);
            if voll || ende { self.contact_write(); }
        }
    }
}

/// m3d-MAT4 ([f32;16] column-major / OpenGL-Float-Order) -> raylib::ffi::Matrix.
/// Feld m{k} = arr[k] (arr ist die MatrixToFloatV-Reihenfolge m0..m15).
fn m3d_arr_to_ffi(a: &[f32; 16]) -> raylib::ffi::Matrix {
    raylib::ffi::Matrix {
        m0: a[0], m1: a[1], m2: a[2], m3: a[3],
        m4: a[4], m5: a[5], m6: a[6], m7: a[7],
        m8: a[8], m9: a[9], m10: a[10], m11: a[11],
        m12: a[12], m13: a[13], m14: a[14], m15: a[15],
    }
}

/// Spielt 3D-Befehle (begin_mode3D) + 2D-Layer (mit Scissor-Clip-Stack) auf ein
/// beliebiges Draw-Ziel ab -- den Screen ODER eine RenderTexture (beide impl
/// `RaylibDraw`). So laeuft derselbe Replay-Code mit und ohne Post-Shader.
/// `clear = None` laesst den Zielinhalt stehen (behaltene Render-Targets --
/// Voraussetzung fuer Rueckkopplungs-/Nachzieheffekte).
/// Font-Handle eines Zeichen-Befehls aufloesen. `None` = eingebaute Schrift.
/// FONT_AUSWEICH steht fuer den Umlaut-Ausweichfont, der nicht in `fonts` liegt.
/// Typografische Zeichen, die die eingebaute Pixelschrift nicht hat, als ihre
/// einfachen Gegenstuecke -- NUR fuer die Anzeige, der Text bleibt, wie er ist.
/// Bis 2026.27 setzte ein einziges `„` oder `–` die ganze Zeile in die
/// Ausweichschrift (gefunden beim Feed-Leser: jede dritte Tabellenzeile sprang
/// in eine andere Schrift). Entscheidung des Nutzers: ersetzen, und was dann
/// noch fehlt, Zeichen fuer Zeichen aus der Ausweichschrift.
fn ersatz_fuer(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' | '\u{2033}' => "\"",
        '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' | '\u{2032}' => "'",
        '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}' | '\u{2212}' => "-",
        '\u{2026}' => "...",
        '\u{2022}' => "\u{B7}",
        '\u{2009}' | '\u{200A}' | '\u{202F}' => " ",
        _ => return None,
    })
}

fn pixel_ersatz(s: &str) -> std::borrow::Cow<'_, str> {
    if s.is_ascii() || !s.chars().any(|c| ersatz_fuer(c).is_some()) {
        return std::borrow::Cow::Borrowed(s);
    }
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match ersatz_fuer(c) { Some(e) => o.push_str(e), None => o.push(c) }
    }
    std::borrow::Cow::Owned(o)
}

/// Hat raylibs eingebaute Bitmapschrift das Zeichen? (32..126, 160..255)
fn std_hat(c: u32) -> bool { c < 0x7F || (0xA0..=0xFF).contains(&c) }

/// Die eingebaute Schrift als Font-Objekt, mit Groesse und Abstand wie raylibs
/// `DrawText`/`MeasureText` (mindestens 10, Abstand Groesse/10 ganzzahlig) --
/// so laesst sie sich in Laeufe zerlegen wie eine geladene Schrift.
fn std_schrift(size: f32) -> (raylib::core::text::WeakFont, f32, f32) {
    let s = (size as i32).max(10);
    (unsafe { raylib::core::text::WeakFont::from_raw(raylib::ffi::GetFontDefault()) },
     s as f32, (s / 10) as f32)
}

/// Wo die Grossbuchstaben der eingebauten Pixelschrift stehen, als Anteil der
/// Schriftgroesse: von 0,1 bis 0,8 (gemessen an "H" bei 30 Punkten: Zeilen
/// 13 bis 33 ab y = 10).
const STD_KAPPE_OBEN: f32 = 0.1;
const STD_KAPPE_UNTEN: f32 = 0.8;

/// Groesse und senkrechter Versatz fuer einen Lauf der Ausweich-Schrift NEBEN
/// der eingebauten Pixelschrift. Dieselbe Punktgroesse sieht dort ganz anders
/// aus: die Pixelschrift fuellt sieben Zehntel ihrer Groesse mit
/// Grossbuchstaben, eine TrueType-Schrift gut die Haelfte -- ein "€" in einem
/// Betrag kam nur halb so hoch wie die Ziffern daneben (Vereinsverwaltung,
/// 2026-10-12). Darum wird die Ausweich-Schrift an ihrem "H" auf dieselbe
/// Grossbuchstabenhoehe gebracht und auf dieselbe Grundlinie gesetzt.
/// EINE Rechnung fuer Zeichnen und Messen.
fn an_pixelschrift(f: &raylib::ffi::Font, size: f32) -> (f32, f32) {
    if f.baseSize <= 0 || f.glyphs.is_null() || f.recs.is_null() { return (size, 0.0); }
    let i = unsafe { raylib::ffi::GetGlyphIndex(*f, 'H' as i32) }.max(0) as usize;
    let (g, rec) = unsafe { (*f.glyphs.add(i), *f.recs.add(i)) };
    if g.value != 'H' as i32 || rec.height <= 0.0 { return (size, 0.0); }
    let b = f.baseSize as f32;
    let kappe = rec.height / b;
    let unten = (g.offsetY as f32 + rec.height) / b;
    let sz = size * (STD_KAPPE_UNTEN - STD_KAPPE_OBEN) / kappe;
    (sz, size * STD_KAPPE_UNTEN - sz * unten)
}

/// Breite eines Textes in der eingebauten Schrift samt Ausweich-Laeufen --
/// EINE Rechnung fuer `breite_mit` und `miss_text`.
fn std_breite(txt: &str, size: f32, ausweich: &[Ausweich]) -> f32 {
    let txt = pixel_ersatz(txt);
    if ausweich.is_empty() || txt.chars().all(|c| std_hat(c as u32)) {
        let c = std::ffi::CString::new(txt.as_ref()).unwrap_or_default();
        return unsafe { raylib::ffi::MeasureText(c.as_ptr(), size as i32) as f32 };
    }
    let (std, sz, sp) = std_schrift(size);
    let mut b = 0.0f32;
    let mut erster = true;
    for (fi, lauf) in text_laeufe(-1, &txt, std_hat, ausweich) {
        if !erster { b += sp; }
        erster = false;
        b += if fi == 0 { std.measure_text(&lauf, sz, sp).x } else {
            let f = &ausweich[fi - 1].font;
            let (fsz, _) = an_pixelschrift(f, sz);
            let geformt = if formen_noetig(-1, fi, &lauf) { lauf_pfad(-1, fi, ausweich).and_then(|p| breite_geformt(&p, &lauf, fsz)) } else { None };
            geformt.unwrap_or_else(|| f.measure_text(&lauf, fsz, sp).x)
        };
    }
    b
}

/// Muss dieser Lauf geformt werden? Zeichen einer komplexen Schrift, oder
/// die Ligaturen seiner Schrift sind an (formung.rs).
fn formen_noetig(h: i64, fi: usize, lauf: &str) -> bool {
    crate::formung::braucht(lauf) || (fi == 0 && h >= 0 && crate::formung::ligaturen(h))
        // Emoji aus einer Ausweich-Schrift: die Formung setzt Folgen (ZWJ,
        // Hautton, Flaggen) zusammen, und `glyph_textur` malt sie in Farbe.
        || (fi > 0 && lauf.chars().any(|c| ist_emoji(c as u32)))
}

/// Die Datei der Schrift eines Laufs: 0 = die gewaehlte (Handle `h`),
/// k > 0 = Ausweich-Schrift k-1. None fuer die eingebaute Pixelschrift.
fn lauf_pfad(h: i64, fi: usize, ausweich: &[Ausweich]) -> Option<String> {
    if fi > 0 { return ausweich.get(fi - 1).map(|a| a.datei.clone()); }
    if h == FONT_AUSWEICH { return ausweich.first().map(|a| a.datei.clone()); }
    if h < 0 { return None; }
    crate::formung::pfad_von(h)
}

thread_local! {
    /// Geformte Glyphen als Texturen: (Datei, Glyphe, Groesse*16) ->
    /// (Textur, links, oben). None merkt sich eine leere Glyphe.
    static GLYPH_TEX: std::cell::RefCell<std::collections::HashMap<(String, u16, u32), Option<(raylib::ffi::Texture2D, f32, f32, bool)>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Eine Farbglyphe (farbglyphe.rs) als RGBA-Textur: (Textur, links, oben).
fn farbglyph_textur(pfad: &str, gid: u16, px: f32) -> Option<(raylib::ffi::Texture2D, f32, f32)> {
    use raylib::ffi;
    match crate::farbglyphe::rastern(pfad, gid, px)? {
        crate::farbglyphe::Farbglyphe::Bild(mut b) => {
            let img = ffi::Image {
                data: b.rgba.as_mut_ptr() as *mut std::ffi::c_void, width: b.b as i32, height: b.h as i32, mipmaps: 1,
                format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
            };
            let tex = unsafe { ffi::LoadTextureFromImage(img) };
            if tex.id == 0 { return None; }
            unsafe { ffi::SetTextureFilter(tex, 1 /*BILINEAR*/); }
            Some((tex, b.links, b.oben))
        }
        crate::farbglyphe::Farbglyphe::Png { daten, x, y, skala } => {
            let endung = std::ffi::CString::new(".png").ok()?;
            let mut img = unsafe { ffi::LoadImageFromMemory(endung.as_ptr(), daten.as_ptr(), daten.len() as i32) };
            if img.data.is_null() || img.width <= 0 { return None; }
            let (b, h) = ((img.width as f32 * skala).round().max(1.0) as i32, (img.height as f32 * skala).round().max(1.0) as i32);
            unsafe { ffi::ImageResize(&mut img, b, h); }
            let tex = unsafe { ffi::LoadTextureFromImage(img) };
            unsafe { ffi::UnloadImage(img); }
            if tex.id == 0 { return None; }
            unsafe { ffi::SetTextureFilter(tex, 1 /*BILINEAR*/); }
            // Der Versatz der Strike: x ab Stift, y = Unterkante ueber der Grundlinie.
            Some((tex, x * skala, y * skala + h as f32))
        }
    }
}

fn glyph_textur(pfad: &str, gid: u16, px: f32) -> Option<(raylib::ffi::Texture2D, f32, f32, bool)> {
    let k = (pfad.to_string(), gid, (px * 16.0).round() as u32);
    if let Some(t) = GLYPH_TEX.with(|m| m.borrow().get(&k).copied()) { return t; }
    // Eine Farbglyphe (Emoji) kommt als RGBA und wird beim Zeichnen nicht
    // getoent; misslingt sie, bleibt die einfarbige Silhouette.
    if crate::farbglyphe::farbig(pfad, gid) {
        if let Some((tex, l, o)) = farbglyph_textur(pfad, gid, px) {
            let t = Some((tex, l, o, true));
            GLYPH_TEX.with(|m| { m.borrow_mut().insert(k, t); });
            return t;
        }
    }
    let t = crate::formung::rastern(pfad, gid, px).and_then(|b| {
        // Weiss mit Deckkraft: die Farbe kommt beim Zeichnen als Toenung.
        let mut daten: Vec<u8> = Vec::with_capacity(b.b * b.h * 2);
        for &a in &b.deckung { daten.push(255); daten.push(a); }
        let img = raylib::ffi::Image {
            data: daten.as_mut_ptr() as *mut std::ffi::c_void, width: b.b as i32, height: b.h as i32, mipmaps: 1,
            format: raylib::ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_GRAY_ALPHA as i32,
        };
        let tex = unsafe { raylib::ffi::LoadTextureFromImage(img) };
        drop(daten);
        (tex.id != 0).then_some((tex, b.links, b.oben, false))
    });
    GLYPH_TEX.with(|m| { m.borrow_mut().insert(k, t); });
    t
}

/// Einen Lauf geformt zeichnen (formung.rs); liefert seine Breite. None,
/// wenn die Schrift sich nicht formen laesst -- dann zeichnet raylib.
fn zeichne_geformt(pfad: &str, txt: &str, x: f32, y: f32, size: f32, col: Color) -> Option<f32> {
    zeichne_geformt_mit(pfad, txt, x, y, size, col, None)
}

/// Wie `zeichne_geformt`; mit `schraeg` = Some(Grundlinie) GENEIGT wie
/// `zeichne_schraeg` (nachgebildetes Kursiv): jede Glyphe als Viereck, die
/// oberen Ecken weiter rechts als die unteren.
fn zeichne_geformt_mit(pfad: &str, txt: &str, x: f32, y: f32, size: f32, col: Color, schraeg: Option<f32>) -> Option<f32> {
    use raylib::ffi;
    let g = crate::formung::formen(pfad, txt, size)?;
    let grund = y + g.grundlinie;
    for &(gid, gx, gy) in &g.glyphen {
        let Some((tex, links, oben, farbig)) = glyph_textur(pfad, gid, size) else { continue };
        // Eine Farbglyphe behaelt ihre Farben; nur die Deckkraft gilt.
        let col = if farbig { Color::new(255, 255, 255, col.a) } else { col };
        let (dx, dy) = ((x + gx + links).round(), (grund + gy - oben).round());
        match schraeg {
            None => unsafe { ffi::DrawTexture(tex, dx as i32, dy as i32, col.into()); },
            Some(grundlinie) => {
                let (dw, dh) = (tex.width as f32, tex.height as f32);
                let v = |yy: f32| (grundlinie - yy) * crate::schnitt::NEIGUNG;
                unsafe {
                    ffi::rlCheckRenderBatchLimit(4);
                    ffi::rlSetTexture(tex.id);
                    ffi::rlBegin(ffi::RL_QUADS as i32);
                    ffi::rlColor4ub(col.r, col.g, col.b, col.a);
                    ffi::rlNormal3f(0.0, 0.0, 1.0);
                    ffi::rlTexCoord2f(0.0, 0.0);
                    ffi::rlVertex2f(dx + v(dy), dy);
                    ffi::rlTexCoord2f(0.0, 1.0);
                    ffi::rlVertex2f(dx + v(dy + dh), dy + dh);
                    ffi::rlTexCoord2f(1.0, 1.0);
                    ffi::rlVertex2f(dx + dw + v(dy + dh), dy + dh);
                    ffi::rlTexCoord2f(1.0, 0.0);
                    ffi::rlVertex2f(dx + dw + v(dy), dy);
                    ffi::rlEnd();
                    ffi::rlSetTexture(0);
                }
            }
        }
    }
    Some(g.breite)
}

/// Breite eines geformten Laufs (dieselbe Formung wie beim Zeichnen).
fn breite_geformt(pfad: &str, txt: &str, size: f32) -> Option<f32> {
    crate::formung::formen(pfad, txt, size).map(|g| g.breite)
}

fn font_zu_handle<'a>(h: i64, fonts: &'a [Font], ausweich: &'a [Ausweich]) -> Option<&'a Font> {
    if h == FONT_AUSWEICH { return ausweich.first().map(|a| &a.font); }
    if h < 0 { return None; }
    fonts.get(h as usize)
}

/// Einen Text in Laeufe zerlegen: (Font-Nummer, Stueck), 0 = der gewaehlte
/// Font, k > 0 = Ausweich-Schrift k-1. Zeichen, die keiner hat, bleiben im
/// gewaehlten Font (raylib malt dort ein `?`). EINE Quelle fuer Messen und
/// Zeichnen.
fn text_laeufe(h: i64, s: &str, basis_hat: impl Fn(u32) -> bool, ausweich: &[Ausweich]) -> Vec<(usize, String)> {
    let mut laeufe: Vec<(usize, String)> = Vec::new();
    for ch in s.chars() {
        let c = ch as u32;
        let fi = if c < 0x80 || basis_hat(c) { 0 } else {
            // Die Grundschrift (Index 0) zaehlt hier nicht doppelt, wenn sie
            // schon der gewaehlte Font ist.
            ausweich.iter().enumerate()
                .find(|(k, a)| !(h == FONT_AUSWEICH && *k == 0) && a.hat.contains(&c))
                .map(|(k, _)| k + 1).unwrap_or(0)
        };
        match laeufe.last_mut() {
            Some((f, t)) if *f == fi => t.push(ch),
            _ => laeufe.push((fi, ch.to_string())),
        }
    }
    laeufe
}

/// Ein Bild zeichnen wie `draw_texture_pro`. Kommt es aus einem SVG und
/// erscheint in einer anderen Pixelgroesse, als es gerastert ist, aus einer
/// Fassung in genau dieser Groesse (bildschaerfe.rs) statt gestreckt. In
/// einem Renderziel mit Massstab vergroessert die Matrix noch um `RT_MASS`.
#[allow(clippy::too_many_arguments)]
fn bild_pro<D: RaylibDraw>(d: &mut D, i: usize, t: &Texture2D, src: Rectangle, dst: Rectangle,
                           origin: Vector2, ang: f32, tint: Color) {
    let m = RT_MASS.with(|c| c.get());
    if let Some((tex, src2)) = crate::bildschaerfe::fuer(i, t.as_ref(), src.into(), dst.width * m, dst.height * m) {
        unsafe { raylib::ffi::DrawTexturePro(tex, src2, dst.into(), origin.into(), ang, tint.into()); }
        return;
    }
    d.draw_texture_pro(t, src, dst, origin, ang, tint);
}

/// Ein Lauf in einer geladenen Schrift. Hat sie eine andere Groesse
/// gebacken, als hier erscheint, kommen die Glyphen aus derselben Schrift in
/// genau dieser Groesse (schriftschaerfe.rs) -- sonst waere sie skaliert,
/// verschwommen oder ungleichmaessig duenn. Lage und Vorschub bleiben die von `f`.
#[allow(clippy::too_many_arguments)]
fn lauf_ex<D: RaylibDraw>(d: &mut D, h: i64, f: &Font, txt: &str, x: f32, y: f32, size: f32,
                          spacing: f32, col: Color) {
    if !sdf::ist(h) && !txt.contains('\n') {
        if let Some(scharf) = crate::schriftschaerfe::fuer(f.as_ref(), size) {
            crate::schriftschaerfe::lauf_zeichnen(f.as_ref(), &scharf, txt, x, y, size, spacing, col.into(), true);
            return;
        }
    }
    sdf::mit(h, || d.draw_text_ex(f, txt, Vector2::new(x, y), size, spacing, col));
}

/// Text zeichnen, Zeichen ohne Glyphe im gewaehlten Font laufen ueber die
/// Ausweich-Schriften (dieselbe Aufteilung wie `Graphics::breite_mit`).
#[allow(clippy::too_many_arguments)]
fn zeichne_text<D: RaylibDraw>(d: &mut D, h: i64, txt: &str, x: f32, y: f32, size: f32, spacing: f32,
                               col: Color, fonts: &[Font], font_glyphs: &[std::collections::HashSet<u32>],
                               ausweich: &[Ausweich]) {
    let basis = font_zu_handle(h, fonts, ausweich);
    let basis = match basis {
        Some(f) => f,
        None => {
            let txt = pixel_ersatz(txt);
            if ausweich.is_empty() || txt.chars().all(|c| std_hat(c as u32)) {
                d.draw_text(&txt, x as i32, y as i32, size as i32, col);
                return;
            }
            let (std, sz, sp) = std_schrift(size);
            let mut cx = x;
            let mut erster = true;
            for (fi, lauf) in text_laeufe(-1, &txt, std_hat, ausweich) {
                if !erster { cx += sp; }
                erster = false;
                if fi > 0 && formen_noetig(-1, fi, &lauf) {
                    let (fsz, dy) = an_pixelschrift(&ausweich[fi - 1].font, sz);
                    if let Some(b) = lauf_pfad(-1, fi, ausweich).and_then(|p| zeichne_geformt(&p, &lauf, cx, y + dy, fsz, col)) {
                        cx += b;
                        continue;
                    }
                }
                if fi == 0 {
                    d.draw_text_ex(&std, &lauf, Vector2::new(cx, y), sz, sp, col);
                    cx += std.measure_text(&lauf, sz, sp).x;
                } else {
                    let f = &ausweich[fi - 1].font;
                    let (fsz, dy) = an_pixelschrift(f, sz);
                    lauf_ex(d, -1, f, &lauf, cx, y + dy, fsz, sp, col);
                    cx += f.measure_text(&lauf, fsz, sp).x;
                }
            }
            return;
        }
    };
    if (txt.is_ascii() || ausweich.is_empty()) && !formen_noetig(h, 0, txt) {
        lauf_ex(d, h, basis, txt, x, y, size, spacing, col);
        return;
    }
    let basis_hat = |c: u32| -> bool {
        if h == FONT_AUSWEICH { ausweich.first().map_or(false, |a| a.hat.contains(&c)) }
        else if h < 0 { c < 0x7F }
        else { font_glyphs.get(h as usize).map_or(false, |m| m.contains(&c)) }
    };
    let mut cx = x;
    let mut erster = true;
    for (fi, lauf) in text_laeufe(h, txt, basis_hat, ausweich) {
        let f = if fi == 0 { basis } else { &ausweich[fi - 1].font };
        if !erster { cx += spacing; }
        erster = false;
        if formen_noetig(h, fi, &lauf) {
            if let Some(b) = lauf_pfad(h, fi, ausweich).and_then(|p| zeichne_geformt(&p, &lauf, cx, y, size, col)) {
                cx += b;
                continue;
            }
        }
        lauf_ex(d, if fi == 0 { h } else { -1 }, f, &lauf, cx, y, size, spacing, col);
        cx += f.measure_text(&lauf, size, spacing).x;
    }
}

/// Glyphen eines Laufs GENEIGT zeichnen -- raylibs `DrawTextCodepoint`
/// nachgebaut, nur dass die Ecken jedes Glyphenvierecks gegeneinander
/// versetzt werden (oben weiter rechts als unten). raylib kann Text drehen,
/// aber nicht scheren; dafuer geht es hier ueber rlgl direkt.
/// Liefert die Vorschubbreite wie `MeasureTextEx`.
fn zeichne_schraeg(f: &raylib::ffi::Font, txt: &str, x: f32, y: f32, size: f32, spacing: f32,
                   col: Color, grundlinie: f32) -> f32 {
    use raylib::ffi;
    if f.baseSize <= 0 || f.glyphs.is_null() || f.recs.is_null() { return 0.0; }
    let skala = size / f.baseSize as f32;
    let pad = f.glyphPadding as f32;
    let (tw, th) = (f.texture.width.max(1) as f32, f.texture.height.max(1) as f32);
    let mut cx = x;
    let mut erster = true;
    for ch in txt.chars() {
        if !erster { cx += spacing; }
        erster = false;
        let idx = unsafe { ffi::GetGlyphIndex(*f, ch as i32) }.max(0) as usize;
        let (g, rec) = unsafe { (&*f.glyphs.add(idx), &*f.recs.add(idx)) };
        if ch != ' ' && ch != '\t' {
            let dx = cx + g.offsetX as f32 * skala - pad * skala;
            let dy = y + g.offsetY as f32 * skala - pad * skala;
            let dw = (rec.width + 2.0 * pad) * skala;
            let dh = (rec.height + 2.0 * pad) * skala;
            let (sx, sy, sw, sh) = (rec.x - pad, rec.y - pad, rec.width + 2.0 * pad, rec.height + 2.0 * pad);
            // Versatz je Hoehe: an der Grundlinie null, darueber nach rechts.
            let v = |yy: f32| (grundlinie - yy) * crate::schnitt::NEIGUNG;
            unsafe {
                ffi::rlCheckRenderBatchLimit(4);
                ffi::rlSetTexture(f.texture.id);
                ffi::rlBegin(ffi::RL_QUADS as i32);
                ffi::rlColor4ub(col.r, col.g, col.b, col.a);
                ffi::rlNormal3f(0.0, 0.0, 1.0);
                ffi::rlTexCoord2f(sx / tw, sy / th);
                ffi::rlVertex2f(dx + v(dy), dy);
                ffi::rlTexCoord2f(sx / tw, (sy + sh) / th);
                ffi::rlVertex2f(dx + v(dy + dh), dy + dh);
                ffi::rlTexCoord2f((sx + sw) / tw, (sy + sh) / th);
                ffi::rlVertex2f(dx + dw + v(dy + dh), dy + dh);
                ffi::rlTexCoord2f((sx + sw) / tw, sy / th);
                ffi::rlVertex2f(dx + dw + v(dy), dy);
                ffi::rlEnd();
                ffi::rlSetTexture(0);
            }
        }
        cx += if g.advanceX == 0 { rec.width * skala } else { g.advanceX as f32 * skala };
    }
    cx - x
}

/// Deckkraft eines Lichtflecks bei Abstand `d` (0 = Mitte, 1 = Rand): wie
/// der Kegel einer Lampe eine fast gleichmaessige helle Flaeche, die nach
/// aussen weich (Kosinus) auf genau null auslaeuft -- nur ein leichter
/// Abfall zur Mitte hin, sonst saehe er aus wie eine Leuchtkugel.
pub fn lichtfleck_anteil(d: f32) -> f32 {
    if d >= 1.0 { return 0.0; }
    const INNEN: f32 = 0.35;
    let flach = 1.0 - 0.15 * (d / INNEN).min(1.0);
    if d <= INNEN { return flach; }
    let t = (d - INNEN) / (1.0 - INNEN);
    (flach * 0.5 * (1.0 + (std::f32::consts::PI * t).cos())).clamp(0.0, 1.0)
}

/// Den Lichtfleck als Ringe aus Dreiecken zeichnen, Farbe je Ecke.
fn lichtfleck_zeichnen(cx: f32, cy: f32, rx: f32, ry: f32, col: Color) {
    use raylib::ffi;
    if rx < 1.0 || ry < 1.0 { return; }
    const RINGE: usize = 14;
    const SEG: usize = 72;
    let a0 = col.a as f32;
    let a_bei = |k: usize| -> u8 { (a0 * lichtfleck_anteil(k as f32 / RINGE as f32)).round().clamp(0.0, 255.0) as u8 };
    let (sn, cs): (Vec<f32>, Vec<f32>) = (0..=SEG).map(|j| {
        let w = j as f32 / SEG as f32 * std::f32::consts::TAU;
        (w.sin(), w.cos())
    }).unzip();
    unsafe {
        // Die Drehrichtung der Dreiecke soll nicht entscheiden, ob sie
        // gezeichnet werden: Rueckseiten-Verwerfen fuer diesen Fleck aus. Der
        // Stapel davor und der eigene muessen dafuer gezeichnet sein, sonst
        // gilt die Einstellung fuer die falschen Dreiecke.
        ffi::rlDrawRenderBatchActive();
        ffi::rlDisableBackfaceCulling();
        for k in 0..RINGE {
            let (r0, r1) = (k as f32 / RINGE as f32, (k + 1) as f32 / RINGE as f32);
            let (a_in, a_out) = (a_bei(k), a_bei(k + 1));
            if a_in == 0 && a_out == 0 { continue; }
            ffi::rlCheckRenderBatchLimit((SEG * 6) as i32);
            ffi::rlBegin(ffi::RL_TRIANGLES as i32);
            for j in 0..SEG {
                let p = |r: f32, i: usize| (cx + cs[i] * rx * r, cy + sn[i] * ry * r);
                let (i0, i1) = (p(r0, j), p(r0, j + 1));
                let (o0, o1) = (p(r1, j), p(r1, j + 1));
                // Gegen den Uhrzeigersinn, wie raylib es will.
                ffi::rlColor4ub(col.r, col.g, col.b, a_in); ffi::rlVertex2f(i0.0, i0.1);
                ffi::rlColor4ub(col.r, col.g, col.b, a_out); ffi::rlVertex2f(o1.0, o1.1);
                ffi::rlColor4ub(col.r, col.g, col.b, a_out); ffi::rlVertex2f(o0.0, o0.1);
                ffi::rlColor4ub(col.r, col.g, col.b, a_in); ffi::rlVertex2f(i0.0, i0.1);
                ffi::rlColor4ub(col.r, col.g, col.b, a_in); ffi::rlVertex2f(i1.0, i1.1);
                ffi::rlColor4ub(col.r, col.g, col.b, a_out); ffi::rlVertex2f(o1.0, o1.1);
            }
            ffi::rlEnd();
        }
        ffi::rlDrawRenderBatchActive();
        ffi::rlEnableBackfaceCulling();
    }
}

/// Breite eines Textes so, wie `zeichne_text` ihn setzt -- fuer die Linien
/// unter bzw. durch den Text, die im Abspielen gemessen werden muessen.
#[allow(clippy::too_many_arguments)]
fn miss_text(h: i64, txt: &str, size: f32, spacing: f32, fonts: &[Font],
             font_glyphs: &[std::collections::HashSet<u32>], ausweich: &[Ausweich]) -> f32 {
    let basis = match font_zu_handle(h, fonts, ausweich) {
        Some(f) => f,
        None => return std_breite(txt, size, ausweich),
    };
    if (txt.is_ascii() || ausweich.is_empty()) && !formen_noetig(h, 0, txt) { return basis.measure_text(txt, size, spacing).x; }
    let basis_hat = |c: u32| -> bool {
        if h == FONT_AUSWEICH { ausweich.first().map_or(false, |a| a.hat.contains(&c)) }
        else { font_glyphs.get(h as usize).map_or(false, |m| m.contains(&c)) }
    };
    let mut b = 0.0f32;
    let mut erster = true;
    for (fi, lauf) in text_laeufe(h, txt, basis_hat, ausweich) {
        let f = if fi == 0 { basis } else { &ausweich[fi - 1].font };
        if !erster { b += spacing; }
        erster = false;
        let geformt = if formen_noetig(h, fi, &lauf) { lauf_pfad(h, fi, ausweich).and_then(|p| breite_geformt(&p, &lauf, size)) } else { None };
        b += geformt.unwrap_or_else(|| f.measure_text(&lauf, size, spacing).x);
    }
    b
}

/// Text mit nachgebildetem Stil: geneigt, doppelt gezogen, mit Linien.
/// Dieselbe Aufteilung in Laeufe wie `zeichne_text`.
#[allow(clippy::too_many_arguments)]
fn zeichne_text_stil<D: RaylibDraw>(d: &mut D, h: i64, txt: &str, x: f32, y: f32, size: f32, spacing: f32,
                                    col: Color, emu: u8, fonts: &[Font],
                                    font_glyphs: &[std::collections::HashSet<u32>], ausweich: &[Ausweich]) {
    use crate::schnitt::{DURCH, FETT, KURSIV, UNTER};
    let versatz = if emu & FETT != 0 { crate::schnitt::fett_versatz(size) } else { 0.0 };
    let zuege: &[f32] = if versatz > 0.0 { &[0.0, 1.0] } else { &[0.0] };
    if emu & KURSIV != 0 {
        // Grundlinie: dort, wo raylib die Unterkante der Grossbuchstaben
        // hinsetzt -- gut vier Fuenftel der Zeilenhoehe.
        let grund = y + size * 0.8;
        let std_font = unsafe { raylib::ffi::GetFontDefault() };
        for &z in zuege {
            let x0 = x + z * versatz;
            match font_zu_handle(h, fonts, ausweich) {
                None => {
                    // Die eingebaute Schrift zeichnet raylib mit Abstand size/10.
                    let sz = size.max(10.0);
                    zeichne_schraeg(&std_font, txt, x0, y, sz, sz / 10.0, col, grund);
                }
                Some(basis) => {
                    if (txt.is_ascii() || ausweich.is_empty()) && !formen_noetig(h, 0, txt) {
                        sdf::mit(h, || zeichne_schraeg(basis, txt, x0, y, size, spacing, col, grund));
                    } else {
                        let basis_hat = |c: u32| -> bool {
                            if h == FONT_AUSWEICH { ausweich.first().map_or(false, |a| a.hat.contains(&c)) }
                            else { font_glyphs.get(h as usize).map_or(false, |m| m.contains(&c)) }
                        };
                        let mut cx = x0;
                        let mut erster = true;
                        for (fi, lauf) in text_laeufe(h, txt, basis_hat, ausweich) {
                            let f = if fi == 0 { basis } else { &ausweich[fi - 1].font };
                            if !erster { cx += spacing; }
                            erster = false;
                            // Geformt (formung.rs), geneigt wie die anderen Laeufe.
                            if formen_noetig(h, fi, &lauf) {
                                if let Some(b) = lauf_pfad(h, fi, ausweich).and_then(|p| zeichne_geformt_mit(&p, &lauf, cx, y, size, col, Some(grund))) {
                                    cx += b;
                                    continue;
                                }
                            }
                            cx += sdf::mit(if fi == 0 { h } else { -1 },
                                           || zeichne_schraeg(f, &lauf, cx, y, size, spacing, col, grund));
                        }
                    }
                }
            }
        }
    } else {
        for &z in zuege {
            zeichne_text(d, h, txt, x + z * versatz, y, size, spacing, col, fonts, font_glyphs, ausweich);
        }
    }
    if emu & (UNTER | DURCH) != 0 {
        let b = miss_text(h, txt, size, spacing, fonts, font_glyphs, ausweich) + versatz;
        if emu & UNTER != 0 {
            let (dy, dicke) = crate::schnitt::linie_unter(size);
            d.draw_rectangle_rec(raylib::math::Rectangle::new(x, y + dy, b, dicke), col);
        }
        if emu & DURCH != 0 {
            let (dy, dicke) = crate::schnitt::linie_durch(size);
            d.draw_rectangle_rec(raylib::math::Rectangle::new(x, y + dy, b, dicke), col);
        }
    }
}

/// Kastenfilter, waagerecht und senkrecht (RGB, Deckkraft bleibt) -- zweimal
/// angewandt ist das schon nah an einer Gaussglocke.
pub(crate) fn kasten_unschaerfe(px: &mut [u8], b: usize, h: usize, r: usize) {
    if r == 0 || b == 0 || h == 0 { return; }
    let mut tmp = vec![0u8; px.len()];
    // waagerecht: px -> tmp
    for y in 0..h {
        for k in 0..3 {
            let mut summe: i64 = 0;
            let at = |x: i64| -> i64 { let x = x.clamp(0, b as i64 - 1) as usize; px[(y * b + x) * 4 + k] as i64 };
            for x in -(r as i64)..=(r as i64) { summe += at(x); }
            for x in 0..b {
                tmp[(y * b + x) * 4 + k] = (summe / (2 * r as i64 + 1)) as u8;
                summe += at(x as i64 + r as i64 + 1) - at(x as i64 - r as i64);
            }
        }
    }
    // senkrecht: tmp -> px
    for x in 0..b {
        for k in 0..3 {
            let mut summe: i64 = 0;
            let at = |y: i64| -> i64 { let y = y.clamp(0, h as i64 - 1) as usize; tmp[(y * b + x) * 4 + k] as i64 };
            for y in -(r as i64)..=(r as i64) { summe += at(y); }
            for y in 0..h {
                px[(y * b + x) * 4 + k] = (summe / (2 * r as i64 + 1)) as u8;
                summe += at(y as i64 + r as i64 + 1) - at(y as i64 - r as i64);
            }
        }
    }
}

/// `Cmd::Unschaerfe` abspielen: den Bereich aus dem Ziel zuruecklesen,
/// unscharf machen, mit runden Ecken wieder hinlegen.
#[allow(clippy::too_many_arguments)]
unsafe fn unschaerfe_zeichnen(x: i32, y: i32, w: i32, h: i32, r: i32, ecke: i32, tw: i32, th: i32, m: f32, (vx, vy): (f32, f32)) {
    use raylib::ffi;
    // In einem Ziel mit eigenem Massstab (echtes Fenster auf dichterem
    // Schirm, Popup-Fenster mit Versatz) liegen die Pixel unter einer Matrix:
    // gelesen wird in Pixeln des Ziels, gezeichnet zurueck in seinen Punkten.
    let px = |v: i32, o: f32| ((v as f32 - o) * m).round() as i32;
    let (x, y, w, h) = (px(x, vx), px(y, vy), (w as f32 * m).round() as i32, (h as f32 * m).round() as i32);
    let (r, ecke) = ((r as f32 * m).round() as i32, (ecke as f32 * m).round() as i32);
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + w).min(tw), (y + h).min(th));
    if x1 <= x0 || y1 <= y0 || r <= 0 { return; }
    ffi::rlDrawRenderBatchActive();
    let roh = ffi::rlReadScreenPixels(tw, th);
    if roh.is_null() { return; }
    let alles = std::slice::from_raw_parts(roh, (tw as usize) * (th as usize) * 4);
    let (bw, bh) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut px = vec![0u8; bw * bh * 4];
    for z in 0..bh {
        let q = ((y0 as usize + z) * tw as usize + x0 as usize) * 4;
        px[z * bw * 4..(z + 1) * bw * 4].copy_from_slice(&alles[q..q + bw * 4]);
    }
    ffi::MemFree(roh as *mut _);
    // Zwei Kastenfilter mit 2/3 des Radius: etwa die Glocke von CSS blur().
    let rr = (r as usize * 2 / 3).max(1);
    kasten_unschaerfe(&mut px, bw, bh, rr);
    kasten_unschaerfe(&mut px, bw, bh, rr);
    // Deckend, ausser ausserhalb der runden Ecken.
    let e = ecke.max(0) as f64;
    for zy in 0..bh {
        for zx in 0..bw {
            let (gx, gy) = ((x0 - x) as f64 + zx as f64 + 0.5, (y0 - y) as f64 + zy as f64 + 0.5);
            let dx = (e - gx).max(gx - (w as f64 - e)).max(0.0);
            let dy = (e - gy).max(gy - (h as f64 - e)).max(0.0);
            let drin = e <= 0.0 || dx * dx + dy * dy <= e * e;
            px[(zy * bw + zx) * 4 + 3] = if drin { 255 } else { 0 };
        }
    }
    let bild = ffi::Image { data: px.as_mut_ptr() as *mut _, width: bw as i32, height: bh as i32, mipmaps: 1,
        format: raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32 };
    let tex = ffi::LoadTextureFromImage(bild);
    let ziel = ffi::Rectangle { x: x0 as f32 / m + vx, y: y0 as f32 / m + vy, width: bw as f32 / m, height: bh as f32 / m };
    ffi::DrawTexturePro(tex, ffi::Rectangle { x: 0.0, y: 0.0, width: bw as f32, height: bh as f32 }, ziel,
        ffi::Vector2 { x: 0.0, y: 0.0 }, 0.0, ffi::Color { r: 255, g: 255, b: 255, a: 255 });
    ffi::rlDrawRenderBatchActive();
    ffi::UnloadTexture(tex);
}

fn render_scene<D: RaylibDraw>(
    d: &mut D, s: i32, clear: Option<Color>,
    layers: &[Layer], order: &[usize], textures: &[Tex], fonts: &[Font],
    ausweich: &[Ausweich], font_glyphs: &[std::collections::HashSet<u32>],
    cmds3d: &[Cmd3D], cam3d: Camera3D, models: &[Model],
    mut light_shader: Option<&mut Shader>, mat_locs: (i32, i32, i32, i32),
    normal_mapped: &std::collections::HashSet<usize>,
    pbr_params: &std::collections::HashMap<usize, (f32, f32)>,
    emissive_params: &std::collections::HashMap<usize, (f32, f32, f32, f32)>,
    ibl: (bool, u32, u32, u32),
    render_targets: &[RenderTarget],
    skybox: Option<(u32, i32, i32, u32, i32, i32)>,   // (shader_id, loc_proj, loc_view, env_cubemap, loc_ldr, ldr)
    cam_view: Option<[f32; 16]>,            // m3d CAMERA3D_VIEW-Override (column-major)
    cam_proj: Option<[f32; 16]>,            // m3d CAMERA3D_PROJECTION-Override
    inst_shader: Option<raylib::ffi::Shader>,   // m3d MODEL_INSTANCED (DrawMeshInstanced)
) {
    let (loc_use_normal, loc_metalness, loc_roughness, loc_emissive) = mat_locs;
    // Per-Modell-Material-Uniforms (useNormalMap + metalness/roughness + emissive) vor dem Draw.
    let set_material = |ls: &mut Option<&mut Shader>, idx: usize| {
        if let Some(sh) = ls.as_mut() {
            if loc_use_normal >= 0 {
                sh.set_shader_value(loc_use_normal, if normal_mapped.contains(&idx) { 1i32 } else { 0i32 });
            }
            let (m, r) = pbr_params.get(&idx).copied().unwrap_or((0.0, 0.6));
            if loc_metalness >= 0 { sh.set_shader_value(loc_metalness, m); }
            if loc_roughness >= 0 { sh.set_shader_value(loc_roughness, r); }
            if loc_emissive >= 0 {
                let (er, eg, eb, es) = emissive_params.get(&idx).copied().unwrap_or((0.0, 0.0, 0.0, 0.0));
                sh.set_shader_value(loc_emissive, [er, eg, eb, es]);
            }
        }
    };
    let mut clip_stack: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut cur_blend = 0i32;   // aktiver Blend-Mode (0 = Default/alpha)
    if let Some(c) = clear { d.clear_background(c); }
            // HDR-IBL-Maps im Draw-Kontext an Slots 11/12/13 binden (Cubemaps via
            // rlEnableTextureCubemap, BRDF-LUT 2D). Hier statt update_light_uniforms,
            // damit die Bindung garantiert bis zum Modell-Draw steht.
            if ibl.0 {
                unsafe {
                    raylib::ffi::rlActiveTextureSlot(11);
                    raylib::ffi::rlEnableTextureCubemap(ibl.1);
                    raylib::ffi::rlActiveTextureSlot(12);
                    raylib::ffi::rlEnableTextureCubemap(ibl.2);
                    raylib::ffi::rlActiveTextureSlot(13);
                    raylib::ffi::rlEnableTexture(ibl.3);
                    raylib::ffi::rlActiveTextureSlot(0);
                }
            }
            // 3D-Pass zuerst (in einem begin_mode3D-Block), 2D-HUD danach obenauf.
            if !cmds3d.is_empty() || skybox.is_some() {
                let mut d3 = d.begin_mode3D(cam3d);
                // m3d-Overrides: begin_mode3D hat View/Projektion aus cam3d gesetzt;
                // hier ggf. durch die benutzerdefinierten Matrizen ersetzen (Ortho,
                // Custom-Frustum, Shadow-Tricks). Gilt fuer Skybox + alle 3D-Draws.
                unsafe {
                    if let Some(p) = &cam_proj { raylib::ffi::rlSetMatrixProjection(m3d_arr_to_ffi(p)); }
                    if let Some(v) = &cam_view { raylib::ffi::rlSetMatrixModelview(m3d_arr_to_ffi(v)); }
                }
                // Skybox ganz zuerst (Hintergrund): env-Cubemap in Blickrichtung,
                // ohne Depth-Write (Modelle zeichnen darueber), Cube von innen.
                if let Some((sid, lproj, lview, env, lldr, ldr)) = skybox {
                    unsafe {
                        let view = raylib::ffi::rlGetMatrixModelview();
                        let proj = raylib::ffi::rlGetMatrixProjection();
                        raylib::ffi::rlDisableBackfaceCulling();
                        raylib::ffi::rlDisableDepthMask();
                        raylib::ffi::rlEnableShader(sid);
                        if lldr >= 0 {
                            let v: i32 = ldr;
                            raylib::ffi::rlSetUniform(lldr, &v as *const i32 as *const std::ffi::c_void,
                                raylib::ffi::rlShaderUniformDataType::RL_SHADER_UNIFORM_INT as i32, 1);
                        }
                        raylib::ffi::rlSetUniformMatrix(lproj, proj);
                        raylib::ffi::rlSetUniformMatrix(lview, view);
                        raylib::ffi::rlActiveTextureSlot(0);
                        raylib::ffi::rlEnableTextureCubemap(env);
                        raylib::ffi::rlLoadDrawCube();
                        raylib::ffi::rlDisableTextureCubemap();
                        raylib::ffi::rlDisableShader();
                        raylib::ffi::rlEnableDepthMask();
                        raylib::ffi::rlEnableBackfaceCulling();
                    }
                }
                for c in cmds3d.iter() {
                    match c {
                        Cmd3D::Cube(x, y, z, w, h, dd, col) =>
                            d3.draw_cube(Vector3::new(*x, *y, *z), *w, *h, *dd, *col),
                        Cmd3D::CubeMatrixWires(mat, col) => {
                            unsafe {
                                raylib::ffi::rlPushMatrix();
                                raylib::ffi::rlMultMatrixf(mat.as_ptr());
                            }
                            d3.draw_cube_wires(Vector3::new(0.0, 0.0, 0.0), 1.0, 1.0, 1.0, *col);
                            unsafe { raylib::ffi::rlPopMatrix(); }
                        }
                        Cmd3D::CubeWires(x, y, z, w, h, dd, col) =>
                            d3.draw_cube_wires(Vector3::new(*x, *y, *z), *w, *h, *dd, *col),
                        Cmd3D::Sphere(x, y, z, r, col) =>
                            // raylib 6.2 zaehlt `rings` als Baender, 6.0 zeichnete
                            // rings + 1 (DrawSphere = 16/16 ergab 17 Baender) -- so
                            // bleibt die Kugel, wie sie war.
                            d3.draw_sphere_ex(Vector3::new(*x, *y, *z), *r, 17, 16, *col),
                        Cmd3D::SphereWires(x, y, z, r, col) =>
                            // Ebenso die Drahtkugel: 12 Ringe in 6.0 = 13 Baender in 6.2.
                            d3.draw_sphere_wires(Vector3::new(*x, *y, *z), *r, 13, 12, *col),
                        Cmd3D::Cylinder(x, y, z, rt, rb, h, col) =>
                            d3.draw_cylinder(Vector3::new(*x, *y, *z), *rt, *rb, *h, 16, *col),
                        Cmd3D::Plane(x, y, z, sx, sz, col) =>
                            d3.draw_plane(Vector3::new(*x, *y, *z), Vector2::new(*sx, *sz), *col),
                        Cmd3D::Line(x1, y1, z1, x2, y2, z2, col) =>
                            d3.draw_line_3D(Vector3::new(*x1, *y1, *z1), Vector3::new(*x2, *y2, *z2), *col),
                        Cmd3D::Point(x, y, z, col) =>
                            d3.draw_point3D(Vector3::new(*x, *y, *z), *col),
                        Cmd3D::Grid(slices, spacing) =>
                            d3.draw_grid(*slices, *spacing),
                        Cmd3D::Model(i, x, y, z, sc, col) => {
                            if let Some(m) = models.get(*i) {
                                set_material(&mut light_shader, *i);
                                d3.draw_model(m, Vector3::new(*x, *y, *z), *sc, *col);
                            }
                        }
                        Cmd3D::ModelEx(i, x, y, z, ax, ay, az, ang, sc, col) => {
                            if let Some(m) = models.get(*i) {
                                set_material(&mut light_shader, *i);
                                d3.draw_model_ex(m, Vector3::new(*x, *y, *z),
                                    Vector3::new(*ax, *ay, *az), *ang,
                                    Vector3::new(*sc, *sc, *sc), *col);
                            }
                        }
                        Cmd3D::ModelWires(i, x, y, z, sc, col) => {
                            if let Some(m) = models.get(*i) {
                                set_material(&mut light_shader, *i);
                                d3.draw_model_wires(m, Vector3::new(*x, *y, *z), *sc, *col);
                            }
                        }
                        Cmd3D::ModelMatrix(i, mat, col) => {
                            if let Some(m) = models.get(*i) {
                                set_material(&mut light_shader, *i);
                                // Welt-Matrix auf den rl-Transform-Stack; DrawModel mit
                                // pos=0/scale=1 -> nur unsere Matrix wirkt (DrawMesh liest
                                // rlGetMatrixTransform()). matModel-Uniform = unsere Matrix.
                                unsafe {
                                    raylib::ffi::rlPushMatrix();
                                    raylib::ffi::rlMultMatrixf(mat.as_ptr());
                                }
                                d3.draw_model(m, Vector3::new(0.0, 0.0, 0.0), 1.0, *col);
                                unsafe { raylib::ffi::rlPopMatrix(); }
                            }
                        }
                        Cmd3D::ModelMatrixWires(i, mat, col) => {
                            if let Some(m) = models.get(*i) {
                                set_material(&mut light_shader, *i);
                                unsafe {
                                    raylib::ffi::rlPushMatrix();
                                    raylib::ffi::rlMultMatrixf(mat.as_ptr());
                                }
                                d3.draw_model_wires(m, Vector3::new(0.0, 0.0, 0.0), 1.0, *col);
                                unsafe { raylib::ffi::rlPopMatrix(); }
                            }
                        }
                        Cmd3D::ModelInstanced(i, mats, col) => {
                            // GPU-Instancing: dasselbe Mesh mit N Welt-Matrizen in
                            // EINEM Draw-Call pro Mesh (raylib DrawMeshInstanced).
                            // Material temporaer auf den Instancing-Shader + tint
                            // umstellen, danach wiederherstellen (sonst broeche der
                            // non-instanced Pfad mit demselben Modell).
                            if let (Some(m), Some(sh)) = (models.get(*i), inst_shader) {
                                let tr: Vec<raylib::ffi::Matrix> =
                                    mats.iter().map(|a| m3d_arr_to_ffi(a)).collect();
                                let fc = raylib::ffi::Color { r: col.r, g: col.g, b: col.b, a: col.a };
                                unsafe {
                                    let mdl: &raylib::ffi::Model = m.as_ref();
                                    for mi in 0..mdl.meshCount as isize {
                                        let mesh = *mdl.meshes.offset(mi);
                                        let mat_idx = if mdl.meshMaterial.is_null() { 0 }
                                            else { *mdl.meshMaterial.offset(mi) as isize };
                                        let mat_ptr = mdl.materials.offset(mat_idx);
                                        let map_ptr = (*mat_ptr).maps; // [0] = ALBEDO/DIFFUSE
                                        let saved_shader = (*mat_ptr).shader;
                                        let saved_col = (*map_ptr).color;
                                        (*mat_ptr).shader = sh;
                                        (*map_ptr).color = fc;
                                        raylib::ffi::DrawMeshInstanced(
                                            mesh, *mat_ptr, tr.as_ptr(), tr.len() as i32);
                                        (*mat_ptr).shader = saved_shader;
                                        (*map_ptr).color = saved_col;
                                    }
                                }
                            }
                        }
                        Cmd3D::Billboard(i, x, y, z, size, col) => {
                            if let Some(t) = textures.get(*i) {
                                d3.draw_billboard(cam3d, &t.tex, Vector3::new(*x, *y, *z), *size, *col);
                            }
                        }
                        Cmd3D::Capsule(p, r, col, wires) => {
                            let (a, b) = (Vector3::new(p[0], p[1], p[2]), Vector3::new(p[3], p[4], p[5]));
                            // raylib 6.2: (rings, slices) wie DrawSphere -- vorher
                            // (slices, rings). Weiter 8 Ringe, 16 Segmente.
                            if *wires { d3.draw_capsule_wires(a, b, *r, 8, 16, *col); }
                            else { d3.draw_capsule(a, b, *r, 8, 16, *col); }
                        }
                        Cmd3D::CylinderEx(p, r1, r2, col) =>
                            d3.draw_cylinder_ex(Vector3::new(p[0], p[1], p[2]), Vector3::new(p[3], p[4], p[5]),
                                                *r1, *r2, 16, *col),
                        Cmd3D::CylinderWires(x, y, z, rt, rb, h, col) =>
                            d3.draw_cylinder_wires(Vector3::new(*x, *y, *z), *rt, *rb, *h, 16, *col),
                        Cmd3D::Triangle3D(p, col) => {
                            let (a, b, c) = (Vector3::new(p[0], p[1], p[2]), Vector3::new(p[3], p[4], p[5]),
                                             Vector3::new(p[6], p[7], p[8]));
                            // Beide Umlaufrichtungen: raylib verwirft Rueckseiten, ein
                            // Dreieck waere sonst nur von einer Seite zu sehen.
                            d3.draw_triangle3D(a, b, c, *col);
                            d3.draw_triangle3D(a, c, b, *col);
                        }
                        Cmd3D::Circle3D(x, y, z, r, col) =>
                            // raylibs Kreis liegt in der x-y-Ebene; um x gedreht liegt er flach.
                            d3.draw_circle_3D(Vector3::new(*x, *y, *z), *r, Vector3::new(1.0, 0.0, 0.0), 90.0, *col),
                        Cmd3D::BBox(p, col) =>
                            d3.draw_bounding_box(raylib::ffi::BoundingBox {
                                min: Vector3::new(p[0], p[1], p[2]).into(),
                                max: Vector3::new(p[3], p[4], p[5]).into(),
                            }, *col),
                        Cmd3D::BillboardPart(i, q, x, y, z, groesse, col) => {
                            if let Some(t) = textures.get(*i) {
                                let w = groesse * q[2] / q[3];
                                d3.draw_billboard_rec(cam3d, &t.tex, Rectangle::new(q[0], q[1], q[2], q[3]),
                                                      Vector3::new(*x, *y, *z), Vector2::new(w, *groesse), *col);
                            }
                        }
                        Cmd3D::BillboardEx(i, x, y, z, w, h, winkel, col) => {
                            if let Some(t) = textures.get(*i) {
                                let src = Rectangle::new(0.0, 0.0, t.tex.width as f32, t.tex.height as f32);
                                d3.draw_billboard_pro(cam3d, *t.tex.as_ref(), src, Vector3::new(*x, *y, *z),
                                                      Vector3::new(0.0, 1.0, 0.0), Vector2::new(*w, *h),
                                                      Vector2::new(w / 2.0, h / 2.0), *winkel, *col);
                            }
                        }
                    }
                }
            }
            for &li in order {
              // Review-Fund: Blend-Mode/Scissor-Clip wurden bisher nur EINMAL
              // vor der gesamten Layer-Schleife deklariert und nie zwischen
              // Layern zurueckgesetzt -- ein BLEND_MODE("add")/PUSH_CLIP auf
              // Layer A ohne passenden Reset lief in Layer B (und jede
              // weitere, spaeter im z-Order gezeichnete Layer) hinein, weil
              // alle Layer-Cmds hier in EINEM flachen Replay ablaufen. Vor
              // jeder neuen Layer auf Default zurueckstellen, statt erst am
              // Ende der kompletten Schleife (das schuetzte bisher nur den
              // naechsten FRAME, nicht die naechste Layer im selben Frame).
              if cur_blend != 0 { unsafe { raylib::ffi::EndBlendMode(); } cur_blend = 0; }
              if !clip_stack.is_empty() { unsafe { raylib::ffi::EndScissorMode(); } clip_stack.clear(); }
              for c in layers[li].cmds.iter() {
                match c {
                    Cmd::Clear(col) => d.clear_background(*col),
                    Cmd::Pixel(x, y, col) => {
                        if s == 1 { d.draw_pixel(*x, *y, *col); }
                        else { d.draw_rectangle(x * s, y * s, s, s, *col); }
                    }
                    Cmd::Line(a, b, cc, dd, col) => d.draw_line(a * s, b * s, cc * s, dd * s, *col),
                    Cmd::BoxFill(x1, y1, x2, y2, col) => {
                        let x = (*x1).min(*x2) * s; let y = (*y1).min(*y2) * s;
                        let w = ((x2 - x1).abs() + 1) * s; let h = ((y2 - y1).abs() + 1) * s;
                        d.draw_rectangle(x, y, w, h, *col);
                    }
                    Cmd::RectLines(x1, y1, x2, y2, col) => {
                        let x = (*x1).min(*x2) * s; let y = (*y1).min(*y2) * s;
                        let w = ((x2 - x1).abs() + 1) * s; let h = ((y2 - y1).abs() + 1) * s;
                        d.draw_rectangle_lines(x, y, w, h, *col);
                    }
                    Cmd::Circle(x, y, r, col) => d.draw_circle(x * s, y * s, r * s as f32, *col),
                    Cmd::Triangle(x1, y1, x2, y2, x3, y3, col) => {
                        // raylib `DrawTriangle` cullt nach Wicklung (erwartet CCW
                        // im y-down-Screen-Space). Damit TRIANGLE wicklungs-
                        // unabhaengig ist: signed area pruefen, bei CW (>0) die
                        // letzten beiden Vertices intern tauschen statt nichts
                        // zu zeichnen.
                        let (x1, y1, mut x2, mut y2, mut x3, mut y3) = (*x1, *y1, *x2, *y2, *x3, *y3);
                        let area2 = (x2 - x1) as i64 * (y3 - y1) as i64
                                  - (x3 - x1) as i64 * (y2 - y1) as i64;
                        if area2 > 0 {
                            std::mem::swap(&mut x2, &mut x3);
                            std::mem::swap(&mut y2, &mut y3);
                        }
                        d.draw_triangle(
                            Vector2::new((x1 * s) as f32, (y1 * s) as f32),
                            Vector2::new((x2 * s) as f32, (y2 * s) as f32),
                            Vector2::new((x3 * s) as f32, (y3 * s) as f32),
                            *col,
                        );
                    }
                    Cmd::TriLines(x1, y1, x2, y2, x3, y3, col) => {
                        d.draw_triangle_lines(
                            Vector2::new((x1 * s) as f32, (y1 * s) as f32),
                            Vector2::new((x2 * s) as f32, (y2 * s) as f32),
                            Vector2::new((x3 * s) as f32, (y3 * s) as f32),
                            *col,
                        );
                    }
                    Cmd::Ellipse(cx, cy, rh, rv, col, filled) => {
                        if *filled { d.draw_ellipse(cx * s, cy * s, (*rh * s) as f32, (*rv * s) as f32, *col); }
                        else { d.draw_ellipse_lines(cx * s, cy * s, (*rh * s) as f32, (*rv * s) as f32, *col); }
                    }
                    Cmd::Poly(pts, thick, col, closed) => {
                        let n = pts.len();
                        if n >= 2 {
                            if *thick > 1.0 {
                                // `DrawSplineLinear` zeichnet jedes Segment als eigenes,
                                // ungemitertes Quad (raylib ohne SUPPORT_SPLINE_MITERS) --
                                // an den Gelenken zwischen den vielen kurzen Arc-Segmenten
                                // reisst die Innenseite der Kurve dadurch sichtbar auf
                                // (Loecher). Stattdessen jedes Segment per `draw_line_ex`
                                // zeichnen und an jedem Gelenk einen gefuellten Kreis
                                // (Radius = halbe Dicke) draufsetzen -- klassisches
                                // Round-Join-Pattern, luecken-frei unabhaengig vom Winkel.
                                let thick_s = *thick * s as f32;
                                let v: Vec<Vector2> = pts.iter()
                                    .map(|p| Vector2::new((p.0 * s) as f32, (p.1 * s) as f32)).collect();
                                for i in 0..n - 1 {
                                    d.draw_line_ex(v[i], v[i + 1], thick_s, *col);
                                }
                                if *closed {
                                    d.draw_line_ex(v[n - 1], v[0], thick_s, *col);
                                }
                                let r = thick_s * 0.5;
                                // Offene Linie: nur die inneren Gelenke runden (Enden
                                // bleiben flach, wie bei einem einzelnen draw_line_ex).
                                // Geschlossen: JEDER Punkt ist ein Gelenk, inkl. v[0].
                                let joints: &[Vector2] = if *closed { &v[..] } else { &v[1..n - 1] };
                                for p in joints {
                                    d.draw_circle_v(*p, r, *col);
                                }
                            } else {
                                for i in 0..n - 1 {
                                    d.draw_line(pts[i].0 * s, pts[i].1 * s, pts[i + 1].0 * s, pts[i + 1].1 * s, *col);
                                }
                                if *closed {
                                    d.draw_line(pts[n - 1].0 * s, pts[n - 1].1 * s, pts[0].0 * s, pts[0].1 * s, *col);
                                }
                            }
                        }
                    }
                    Cmd::FillPoly(pts, col) => {
                        // Triangle-Fan (korrekt fuer konvexe Polygone).
                        // `DrawTriangleFan` cullt wie `DrawTriangle` nach Wicklung
                        // -> bei CW-Eingabe (signed area >0) die Punkt-Reihenfolge
                        // umdrehen, damit POLYGON wicklungsunabhaengig fuellt.
                        if pts.len() >= 3 {
                            let n = pts.len();
                            let mut area2: i64 = 0;
                            for i in 0..n {
                                let (ax, ay) = pts[i];
                                let (bx, by) = pts[(i + 1) % n];
                                area2 += ax as i64 * by as i64 - bx as i64 * ay as i64;
                            }
                            let mut v: Vec<Vector2> = pts.iter()
                                .map(|p| Vector2::new((p.0 * s) as f32, (p.1 * s) as f32)).collect();
                            if area2 > 0 { v.reverse(); }
                            d.draw_triangle_fan(&v, *col);
                        }
                    }
                    Cmd::Text(x, y, txt, sz, col, font, spacing) => ohne_rt_matrix(|m| {
                        zeichne_text(d, *font, txt, (x * s) as f32 * m, (y * s) as f32 * m,
                                     (sz * s) as f32 * m, spacing * s as f32 * m, *col, fonts, font_glyphs, ausweich);
                    }),
                    Cmd::TextStil(x, y, txt, sz, col, font, spacing, emu) => ohne_rt_matrix(|m| {
                        zeichne_text_stil(d, *font, txt, (x * s) as f32 * m, (y * s) as f32 * m,
                                          (sz * s) as f32 * m, spacing * s as f32 * m, *col, *emu,
                                          fonts, font_glyphs, ausweich);
                    }),
                    Cmd::TextRot(cx, cy, txt, sz, col, font, spacing, ang, scl) => ohne_rt_matrix(|m| {
                        // Zentriert auf (cx,cy), Rotation um das Text-Zentrum
                        // (DrawTextPro: origin = halbe Textbox).
                        let scl = &(scl * m);
                        let fsize = (sz * s) as f32 * scl;
                        let pos = Vector2::new((cx * s) as f32 * m, (cy * s) as f32 * m);
                        match font_zu_handle(*font, fonts, ausweich) {
                            Some(f) => {
                                let fspacing = spacing * s as f32 * scl;
                                let m = f.measure_text(txt, fsize, fspacing);
                                // In der Groesse gebacken, in der er erscheint
                                // (schriftschaerfe.rs) -- gedreht wie DrawTextPro.
                                let scharf = if sdf::ist(*font) || txt.contains('\n') { None }
                                    else { crate::schriftschaerfe::fuer(f.as_ref(), fsize) };
                                if let Some(sch) = scharf {
                                    unsafe {
                                        raylib::ffi::rlPushMatrix();
                                        raylib::ffi::rlTranslatef(pos.x, pos.y, 0.0);
                                        raylib::ffi::rlRotatef(*ang, 0.0, 0.0, 1.0);
                                    }
                                    crate::schriftschaerfe::lauf_zeichnen(f.as_ref(), &sch, txt, -m.x / 2.0, -m.y / 2.0,
                                                                          fsize, fspacing, (*col).into(), *ang == 0.0);
                                    unsafe { raylib::ffi::rlPopMatrix(); }
                                } else {
                                    sdf::mit(*font, || d.draw_text_pro(f, txt, pos, Vector2::new(m.x / 2.0, m.y / 2.0),
                                                                       *ang, fsize, fspacing, *col));
                                }
                            }
                            _ => {
                                // Default-Font: raylib-Spacing-Konvention = Groesse/10 (wie
                                // DrawText). Via ffi, weil der generische Draw-Kontext kein
                                // get_font_default hat.
                                let fspacing = fsize / 10.0;
                                let c_txt = std::ffi::CString::new(pixel_ersatz(txt).as_ref()).unwrap_or_default();
                                unsafe {
                                    let df = raylib::ffi::GetFontDefault();
                                    let m = raylib::ffi::MeasureTextEx(df, c_txt.as_ptr(), fsize, fspacing);
                                    raylib::ffi::DrawTextPro(
                                        df, c_txt.as_ptr(),
                                        raylib::ffi::Vector2 { x: pos.x, y: pos.y },
                                        raylib::ffi::Vector2 { x: m.x / 2.0, y: m.y / 2.0 },
                                        *ang, fsize, fspacing, (*col).into());
                                }
                            }
                        }
                    }),
                    Cmd::Texture(i, x, y, dw, dh) => {
                        // Review-Fund: `dw`/`dh` sind bereits beim Emit ueber
                        // ssize() mit cam_zoom skaliert -- hier nur noch der
                        // SCREEN()-Skalierungsfaktor `s`, analog zu TextureRect.
                        let t = &textures[*i].tex;
                        let src = Rectangle::new(0.0, 0.0, t.width as f32, t.height as f32);
                        let dst = Rectangle::new((x * s) as f32, (y * s) as f32, (dw * s) as f32, (dh * s) as f32);
                        bild_pro(d, *i, t, src, dst, Vector2::zero(), 0.0, Color::WHITE);
                    }
                    Cmd::TexturePart(i, sx, sy, sw, sh, dx, dy, dw, dh) => {
                        let src = Rectangle::new(*sx as f32, *sy as f32, *sw as f32, *sh as f32);
                        let dst = Rectangle::new((dx * s) as f32, (dy * s) as f32, (dw * s) as f32, (dh * s) as f32);
                        bild_pro(d, *i, &textures[*i].tex, src, dst, Vector2::zero(), 0.0, Color::WHITE);
                    }
                    Cmd::TexturePartEx(i, sx, sy, sw, sh, dx, dy, dw, dh) => {
                        let src = Rectangle::new(*sx as f32, *sy as f32, *sw as f32, *sh as f32);
                        let dst = Rectangle::new((dx * s) as f32, (dy * s) as f32, (dw * s) as f32, (dh * s) as f32);
                        bild_pro(d, *i, &textures[*i].tex, src, dst, Vector2::zero(), 0.0, Color::WHITE);
                    }
                    Cmd::TexturePartExTint(i, sx, sy, sw, sh, dx, dy, dw, dh, tint) => {
                        let src = Rectangle::new(*sx as f32, *sy as f32, *sw as f32, *sh as f32);
                        let dst = Rectangle::new((dx * s) as f32, (dy * s) as f32, (dw * s) as f32, (dh * s) as f32);
                        bild_pro(d, *i, &textures[*i].tex, src, dst, Vector2::zero(), 0.0, *tint);
                    }
                    Cmd::TextureRectTint(i, dx, dy, dw, dh, tint) => {
                        if let Some(t) = textures.get(*i) {
                            let src = Rectangle::new(0.0, 0.0, t.tex.width as f32, t.tex.height as f32);
                            let dst = Rectangle::new((dx * s) as f32, (dy * s) as f32, (dw * s) as f32, (dh * s) as f32);
                            bild_pro(d, *i, &t.tex, src, dst, Vector2::zero(), 0.0, *tint);
                        }
                    }
                    Cmd::TextureRect(i, dx, dy, dw, dh) => {
                        if let Some(t) = textures.get(*i) {
                            let src = Rectangle::new(0.0, 0.0, t.tex.width as f32, t.tex.height as f32);
                            let dst = Rectangle::new((dx * s) as f32, (dy * s) as f32, (dw * s) as f32, (dh * s) as f32);
                            bild_pro(d, *i, &t.tex, src, dst, Vector2::zero(), 0.0, Color::WHITE);
                        }
                    }
                    Cmd::TextureFlipped(i, x, y, dw, dh, fh, fv) => {
                        let t = &textures[*i].tex;
                        let sw = if *fh { -(t.width as f32) } else { t.width as f32 };
                        let sh = if *fv { -(t.height as f32) } else { t.height as f32 };
                        let src = Rectangle::new(0.0, 0.0, sw, sh);
                        let dst = Rectangle::new((x * s) as f32, (y * s) as f32, (dw * s) as f32, (dh * s) as f32);
                        bild_pro(d, *i, t, src, dst, Vector2::zero(), 0.0, Color::WHITE);
                    }
                    Cmd::TextureRot(i, cx, cy, ang, scl, tint) => {
                        let t = &textures[*i].tex;
                        let w = t.width as f32 * scl * s as f32;
                        let h = t.height as f32 * scl * s as f32;
                        let src = Rectangle::new(0.0, 0.0, t.width as f32, t.height as f32);
                        // dst-Position = Zentrum; origin = halbe Groesse -> Drehung um die Mitte.
                        let dst = Rectangle::new((cx * s) as f32, (cy * s) as f32, w, h);
                        bild_pro(d, *i, t, src, dst, Vector2::new(w / 2.0, h / 2.0), *ang, *tint);
                    }
                    Cmd::TextureVoll(i, sx, sy, sw, sh, dx, dy, dw, dh, ang, fx, fy, tint) => {
                        let src = Rectangle::new(*sx as f32, *sy as f32,
                            if *fx { -(*sw as f32) } else { *sw as f32 },
                            if *fy { -(*sh as f32) } else { *sh as f32 });
                        let (w, h) = ((dw * s) as f32, (dh * s) as f32);
                        // Um die Mitte drehen: Position = Mitte, Ursprung = halbe Groesse.
                        let dst = Rectangle::new((dx * s) as f32 + w / 2.0, (dy * s) as f32 + h / 2.0, w, h);
                        bild_pro(d, *i, &textures[*i].tex, src, dst, Vector2::new(w / 2.0, h / 2.0), *ang, *tint);
                    }
                    Cmd::AtlasDraw(i, sx, sy, sw, sh, dx, dy, dw, dh, fh, fv, tint) => {
                        let src = Rectangle::new(*sx as f32, *sy as f32,
                            if *fh { -(*sw as f32) } else { *sw as f32 },
                            if *fv { -(*sh as f32) } else { *sh as f32 });
                        let dst = Rectangle::new((dx * s) as f32, (dy * s) as f32, (dw * s) as f32, (dh * s) as f32);
                        bild_pro(d, *i, &textures[*i].tex, src, dst, Vector2::zero(), 0.0, *tint);
                    }
                    Cmd::SpriteDraw(i, sx, sy, sw, sh, dx, dy, dw, dh, fx, fy, tint) => {
                        let src = Rectangle::new(*sx as f32, *sy as f32,
                            if *fx { -(*sw as f32) } else { *sw as f32 },
                            if *fy { -(*sh as f32) } else { *sh as f32 });
                        let dst = Rectangle::new((dx * s) as f32, (dy * s) as f32, (dw * s) as f32, (dh * s) as f32);
                        d.draw_texture_pro(&textures[*i].tex, src, dst, Vector2::zero(), 0.0,*tint);
                    }
                    Cmd::LineEx(x1, y1, x2, y2, thick, col) => {
                        d.draw_line_ex(Vector2::new((x1 * s) as f32, (y1 * s) as f32),
                            Vector2::new((x2 * s) as f32, (y2 * s) as f32), thick * s as f32, *col);
                    }
                    Cmd::RoundRect(x1, y1, x2, y2, radius, col, filled) => {
                        let x = (*x1).min(*x2) * s; let y = (*y1).min(*y2) * s;
                        let w = ((x2 - x1).abs() + 1) * s; let h = ((y2 - y1).abs() + 1) * s;
                        // raylib-roundness = Bruchteil der halben kuerzeren Seite (0..1).
                        let half = (w.min(h) as f32) * 0.5;
                        let roundness = if half > 0.0 { ((*radius * s) as f32 / half).clamp(0.0, 1.0) } else { 0.0 };
                        let rec = Rectangle::new(x as f32, y as f32, w as f32, h as f32);
                        if *filled { d.draw_rectangle_rounded(rec, roundness, 12, *col); }
                        else {
                            // Der Umriss liegt wie bis raylib 6.0 einen Punkt
                            // AUSSERHALB des Rechtecks (Radius + 1). raylib 6.2
                            // zeichnet ihn innen; mit dem um 1 vergroesserten
                            // Rechteck und Radius ergeben sich genau die alten
                            // Eckpunkte und Boegen (Auswahl im Fliesslayout).
                            let aussen = Rectangle::new(x as f32 - 1.0, y as f32 - 1.0, w as f32 + 2.0, h as f32 + 2.0);
                            let r = half * roundness;
                            if roundness <= 0.0 { d.draw_rectangle_lines_ex(aussen, 1.0, *col); }
                            else if r > 0.0 {
                                let rund = (2.0 * (r + 1.0) / aussen.width.min(aussen.height)).min(1.0);
                                d.draw_rectangle_rounded_lines(aussen, rund, 12, *col);
                            }
                        }
                    }
                    Cmd::RoundGradient(x1, y1, x2, y2, radius, c1, c2) => {
                        let x = (*x1).min(*x2) * s;
                        let y = (*y1).min(*y2) * s;
                        let w = ((x2 - x1).abs() + 1) * s;
                        let h = ((y2 - y1).abs() + 1) * s;
                        let r = (*radius * s).clamp(0, w / 2).min(h / 2);
                        for zeile in 0..h {
                            let einzug = ecken_einzug(r, h, zeile);
                            let breite = w - 2 * einzug;
                            if breite <= 0 {
                                continue;
                            }
                            let t = if h > 1 { zeile as f32 / (h - 1) as f32 } else { 0.0 };
                            let c = verlauf_farbe(*c1, *c2, t, y + zeile);
                            d.draw_rectangle(x + einzug, y + zeile, breite, 1, c);
                        }
                    }
                    Cmd::Nebel(x1, y1, x2, y2, radius, farbe, staerke, zeit) => {
                        if let Some((sh, lagen)) = NEBEL_SH.with(|c| c.get()) {
                            let x = (*x1).min(*x2) * s;
                            let y = (*y1).min(*y2) * s;
                            let w = ((x2 - x1).abs() + 1) * s;
                            let h = ((y2 - y1).abs() + 1) * s;
                            let half = (w.min(h) as f32) * 0.5;
                            let rund = if half > 0.0 { ((*radius * s) as f32 / half).clamp(0.0, 1.0) } else { 0.0 };
                            let mass = s as f32 * RT_MASS.with(|c| c.get());
                            let f = [farbe.r as f32 / 255.0, farbe.g as f32 / 255.0, farbe.b as f32 / 255.0];
                            unsafe {
                                use raylib::ffi;
                                ffi::BeginShaderMode(sh);
                                let setze = |lage: i32, wert: *const f32, art: i32| {
                                    if lage >= 0 { ffi::SetShaderValue(sh, lage, wert as *const std::ffi::c_void, art); }
                                };
                                setze(lagen[0], zeit as *const f32, ffi::ShaderUniformDataType::SHADER_UNIFORM_FLOAT as i32);
                                setze(lagen[1], &mass as *const f32, ffi::ShaderUniformDataType::SHADER_UNIFORM_FLOAT as i32);
                                setze(lagen[2], f.as_ptr(), ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC3 as i32);
                                setze(lagen[3], staerke as *const f32, ffi::ShaderUniformDataType::SHADER_UNIFORM_FLOAT as i32);
                                ffi::BeginBlendMode(ffi::BlendMode::BLEND_ADDITIVE as i32);
                                let weiss = ffi::Color { r: 255, g: 255, b: 255, a: 255 };
                                if rund > 0.0 {
                                    ffi::DrawRectangleRounded(ffi::Rectangle { x: x as f32, y: y as f32, width: w as f32, height: h as f32 }, rund, 12, weiss);
                                } else { ffi::DrawRectangle(x, y, w, h, weiss); }
                                ffi::EndBlendMode();
                                if cur_blend != 0 { blend_an(cur_blend); }
                                ffi::EndShaderMode();
                            }
                        }
                    }
                    Cmd::Farbbahn(x1, y1, x2, y2, radius, farben, winkel, phase, zyklisch) => {
                        let x = (*x1).min(*x2) * s;
                        let y = (*y1).min(*y2) * s;
                        let w = ((x2 - x1).abs() + 1) * s;
                        let h = ((y2 - y1).abs() + 1) * s;
                        let r = (*radius * s).clamp(0, w / 2).min(h / 2);
                        let bahn = Bahn::neu(w, h, *winkel, *phase);
                        for zeile in 0..h {
                            let einzug = ecken_einzug(r, h, zeile);
                            if w - 2 * einzug <= 0 { continue; }
                            for (a, b, cl, cr) in bahn.zeile(farben, *zyklisch, einzug, w - einzug, zeile, y + zeile) {
                                if cl == cr { d.draw_rectangle(x + a, y + zeile, b - a, 1, cl); }
                                else { d.draw_rectangle_gradient_h(x + a, y + zeile, b - a, 1, cl, cr); }
                            }
                        }
                    }
                    Cmd::Ring(cx, cy, ri, ro, von, bis, col, filled) => {
                        let mitte = Vector2::new((cx * s) as f32, (cy * s) as f32);
                        let (ri, ro) = (ri * s as f32, ro * s as f32);
                        // Ein Segment je 4 Grad haelt auch grosse Kreise rund,
                        // ohne bei schmalen Kuchenstuecken Dreiecke zu verschwenden.
                        let seg = (((bis - von).abs() / 4.0).ceil() as i32).clamp(6, 180);
                        if *filled { d.draw_ring(mitte, ri, ro, *von, *bis, seg, *col); }
                        else { d.draw_ring_lines(mitte, ri, ro, *von, *bis, seg, *col); }
                    }
                    Cmd::Kurve(art, pts, thick, col) => {
                        let v: Vec<Vector2> = pts.iter()
                            .map(|p| Vector2::new((p.0 * s) as f32, (p.1 * s) as f32)).collect();
                        let dicke = thick * s as f32;
                        match art {
                            0 => d.draw_spline_basis(&v, dicke, *col),
                            1 => d.draw_spline_bezier_quadratic(&v, dicke, *col),
                            _ => d.draw_spline_bezier_cubic(&v, dicke, *col),
                        }
                    }
                    Cmd::CircleGradient(cx, cy, r, innen, aussen) => {
                        d.draw_circle_gradient(cx * s, cy * s, r * s as f32, *innen, *aussen);
                    }
                    Cmd::RectPro(cx, cy, w, h, winkel, col) => {
                        let (w, h) = ((w * s) as f32, (h * s) as f32);
                        let rec = Rectangle::new((cx * s) as f32, (cy * s) as f32, w, h);
                        d.draw_rectangle_pro(rec, Vector2::new(w / 2.0, h / 2.0), *winkel, *col);
                    }
                    Cmd::Gradient4(x1, y1, x2, y2, f) => {
                        let x = (*x1).min(*x2) * s;
                        let y = (*y1).min(*y2) * s;
                        let w = ((x2 - x1).abs() + 1) * s;
                        let h = ((y2 - y1).abs() + 1) * s;
                        let rec = Rectangle::new(x as f32, y as f32, w as f32, h as f32);
                        // raylib: oben links, unten links, unten rechts, oben rechts.
                        d.draw_rectangle_gradient_ex(rec, f[0], f[3], f[2], f[1]);
                    }
                    Cmd::Ngon(cx, cy, ecken, r, winkel, col, dicke) => {
                        let m = Vector2::new((cx * s) as f32, (cy * s) as f32);
                        if *dicke <= 0.0 { d.draw_poly(m, *ecken, r * s as f32, *winkel, *col); }
                        else { d.draw_poly_lines_ex(m, *ecken, r * s as f32, *winkel, dicke * s as f32, *col); }
                    }
                    Cmd::LineDashed(x1, y1, x2, y2, st, lu, col) => {
                        d.draw_line_dashed(Vector2::new((x1 * s) as f32, (y1 * s) as f32),
                            Vector2::new((x2 * s) as f32, (y2 * s) as f32), st * s, lu * s, *col);
                    }
                    Cmd::NinePatch(i, z, q, zr, tint) => {
                        let t = &textures[*i].tex;
                        let (tw, th) = (t.width, t.height);
                        // Spalten und Zeilen in Quelle und Ziel: links, Mitte, rechts.
                        let qx = [0, q[0], tw - q[2], tw];
                        let qy = [0, q[1], th - q[3], th];
                        let zx = [z[0], z[0] + zr[0], z[0] + z[2] - zr[2], z[0] + z[2]];
                        let zy = [z[1], z[1] + zr[1], z[1] + z[3] - zr[3], z[1] + z[3]];
                        for zi in 0..3 {
                            for si in 0..3 {
                                let (qw, qh) = (qx[si + 1] - qx[si], qy[zi + 1] - qy[zi]);
                                let (zw, zh) = (zx[si + 1] - zx[si], zy[zi + 1] - zy[zi]);
                                if qw <= 0 || qh <= 0 || zw <= 0 || zh <= 0 { continue; }
                                let src = Rectangle::new(qx[si] as f32, qy[zi] as f32, qw as f32, qh as f32);
                                let dst = Rectangle::new((zx[si] * s) as f32, (zy[zi] * s) as f32,
                                                         (zw * s) as f32, (zh * s) as f32);
                                d.draw_texture_pro(t, src, dst, Vector2::zero(), 0.0, *tint);
                            }
                        }
                    }
                    Cmd::Lichtfleck(cx, cy, rx, ry, col) => {
                        lichtfleck_zeichnen((cx * s) as f32, (cy * s) as f32, rx * s as f32, ry * s as f32, *col);
                    }
                    Cmd::GradientRect(x1, y1, x2, y2, c1, c2, vertical) => {
                        let x = (*x1).min(*x2) * s; let y = (*y1).min(*y2) * s;
                        let w = ((x2 - x1).abs() + 1) * s; let h = ((y2 - y1).abs() + 1) * s;
                        // Zeile fuer Zeile (bzw. Spalte fuer Spalte) mit
                        // Zitterung statt raylibs Verlauf: der rundet jeden
                        // Punkt auf die naechste 8-Bit-Stufe, und auf einer
                        // grossen Flaeche stehen dann Baender mit harten
                        // Kanten da (siehe `verlauf_farbe`).
                        if c1 == c2 {
                            d.draw_rectangle(x, y, w, h, *c1);
                        } else if *vertical {
                            for k in 0..h {
                                let t = if h > 1 { k as f32 / (h - 1) as f32 } else { 0.0 };
                                d.draw_rectangle(x, y + k, w, 1, verlauf_farbe(*c1, *c2, t, y + k));
                            }
                        } else {
                            for k in 0..w {
                                let t = if w > 1 { k as f32 / (w - 1) as f32 } else { 0.0 };
                                d.draw_rectangle(x + k, y, 1, h, verlauf_farbe(*c1, *c2, t, x + k));
                            }
                        }
                    }
                    Cmd::Spline(pts, thick, col) => {
                        if pts.len() >= 2 {
                            let v: Vec<Vector2> = pts.iter()
                                .map(|p| Vector2::new((p.0 * s) as f32, (p.1 * s) as f32)).collect();
                            // Catmull-Rom braucht >= 4 Punkte; sonst dicke Linie.
                            // Review-Fund: raylibs DrawSplineCatmullRom behandelt
                            // den ERSTEN und LETZTEN Punkt nur als Tangenten-
                            // Kontrollpunkte (startet bei points[1], endet vor
                            // points[n-1]) -- die Kurve lief bisher NICHT durch
                            // die tatsaechlich uebergebenen Start-/Endpunkte,
                            // obwohl SPLINE laut Doku "Catmull-Rom DURCH Punkte"
                            // verspricht (sichtbar im shipped-Demo
                            // examples/100_2d_extras.dh: die Kurve endete
                            // sichtbar vor den letzten Stuetzpunkt-Markern).
                            // Phantom-Duplikat von erstem/letztem Punkt ist der
                            // uebliche Catmull-Rom-Trick dagegen.
                            if v.len() >= 4 {
                                let mut vv = Vec::with_capacity(v.len() + 2);
                                vv.push(v[0]);
                                vv.extend_from_slice(&v);
                                vv.push(*v.last().unwrap());
                                d.draw_spline_catmull_rom(&vv, thick * s as f32, *col);
                            }
                            else {
                                for i in 0..v.len() - 1 {
                                    d.draw_line_ex(v[i], v[i + 1], thick * s as f32, *col);
                                }
                            }
                        }
                    }
                    Cmd::BlendMode(m) => {
                        // Folgende Draws bis zum naechsten BlendMode/Frame-Ende.
                        // m == 0 (alpha) => zurueck auf Default (EndBlendMode).
                        unsafe {
                            if *m == 0 { raylib::ffi::EndBlendMode(); }
                            else { blend_an(*m); }
                        }
                        cur_blend = *m;
                    }
                    Cmd::RtDraw(i, x, y, scale, tint, flip_v) => {
                        if let Some(rtgt) = render_targets.get(*i) {
                            let tex = rtgt.rt.texture();   // &WeakTexture2D
                            let tw = tex.width as f32; let th = tex.height as f32;
                            // RenderTexture ist y-gespiegelt -> normalerweise negative
                            // Quell-Hoehe (aufrecht). flip_v=true laesst die Spiegelung
                            // stehen -> vertikal gespiegelte Ausgabe (Boden-Reflexion).
                            let src_h = if *flip_v { th } else { -th };
                            let src = Rectangle::new(0.0, 0.0, tw, src_h);
                            let dst = Rectangle::new((x * s) as f32, (y * s) as f32,
                                tw * scale * s as f32, th * scale * s as f32);
                            d.draw_texture_pro(tex, src, dst, Vector2::zero(), 0.0, *tint);
                        }
                    }
                    Cmd::RtDrawTeil(i, q, z) => {
                        if let Some(rtgt) = render_targets.get(*i) {
                            let tex = rtgt.rt.texture();
                            let th = tex.height as f32;
                            // Die Textur steht auf dem Kopf: Zeile r liegt bei th-1-r.
                            let src = Rectangle::new(q[0], th - q[1] - q[3], q[2], -q[3]);
                            let sf = s as f32;
                            let dst = Rectangle::new(z[0] * sf, z[1] * sf, z[2] * sf, z[3] * sf);
                            d.draw_texture_pro(tex, src, dst, Vector2::zero(), 0.0, Color::WHITE);
                        }
                    }
                    Cmd::ScissorPush(x, y, w, h) => {
                        // Logische -> Screen-Pixel, dann mit aktuellem Clip schneiden.
                        // Der Scissor sieht die Matrix nicht -- ein Ziel mit
                        // eigenem Massstab (natives Fenster) rechnet ihn hier.
                        let m = RT_MASS.with(|c| c.get());
                        let (vx, vy) = RT_VERSATZ.with(|c| c.get());
                        let px = |v: i32, o: f32| if m == 1.0 && o == 0.0 { v } else { ((v as f32 - o) * m).round() as i32 };
                        let mut rx = px(x * s, vx); let mut ry = px(y * s, vy);
                        let mut rw = px((x + w) * s, vx) - rx; let mut rh = px((y + h) * s, vy) - ry;
                        if let Some(&(cx, cy, cw, ch)) = clip_stack.last() {
                            let nx = rx.max(cx); let ny = ry.max(cy);
                            let nx2 = (rx + rw).min(cx + cw); let ny2 = (ry + rh).min(cy + ch);
                            rx = nx; ry = ny; rw = (nx2 - nx).max(0); rh = (ny2 - ny).max(0);
                        }
                        clip_stack.push((rx, ry, rw, rh));
                        unsafe { raylib::ffi::BeginScissorMode(rx, ry, rw, rh); }
                    }
                    Cmd::Verformung(cx, cy, dx, dy, ang, sx, sy) => unsafe {
                        let sf = s as f32;
                        let (mx, my) = ((*cx * s) as f32, (*cy * s) as f32);
                        raylib::ffi::rlDrawRenderBatchActive();
                        raylib::ffi::rlPushMatrix();
                        raylib::ffi::rlTranslatef(mx + dx * sf, my + dy * sf, 0.0);
                        raylib::ffi::rlRotatef(*ang, 0.0, 0.0, 1.0);
                        raylib::ffi::rlScalef(*sx, *sy, 1.0);
                        raylib::ffi::rlTranslatef(-mx, -my, 0.0);
                    },
                    Cmd::SchichtAnfang(farbe) => {
                        if let (Some((tw, th, _)), None) = (SCHICHT_ZIEL.with(|z| z.get()), SCHICHT_LAEUFT.with(|z| z.get())) {
                            unsafe {
                                raylib::ffi::rlDrawRenderBatchActive();
                                let rt = schicht_rt(tw, th);
                                // BeginTextureMode setzt die Matrix zurueck --
                                // das Abbild eines Fensters (RT_MASS,
                                // RT_VERSATZ) gilt in der Schicht weiter.
                                raylib::ffi::BeginTextureMode(rt);
                                raylib::ffi::ClearBackground(raylib::ffi::Color { r: 0, g: 0, b: 0, a: 0 });
                                rt_abbild_setzen();
                            }
                            SCHICHT_LAEUFT.with(|z| z.set(Some((farbe.a, *farbe))));
                        }
                    }
                    Cmd::SchichtEnde => schicht_abschliessen(),
                    Cmd::Unschaerfe(x1, y1, x2, y2, r, ecke) => {
                        if let Some((tw, th)) = UNSCHAERFE_ZIEL.with(|z| z.get()) {
                            let x = (*x1).min(*x2) * s; let y = (*y1).min(*y2) * s;
                            let w = ((x2 - x1).abs() + 1) * s; let h = ((y2 - y1).abs() + 1) * s;
                            let m = RT_MASS.with(|c| c.get());
                            let v = RT_VERSATZ.with(|c| c.get());
                            unsafe { unschaerfe_zeichnen(x, y, w, h, *r * s, *ecke * s, tw, th, m, v); }
                        }
                    }
                    Cmd::VerformungEnde => unsafe {
                        raylib::ffi::rlDrawRenderBatchActive();
                        raylib::ffi::rlPopMatrix();
                    },
                    Cmd::ScissorPop => {
                        clip_stack.pop();
                        match clip_stack.last() {
                            Some(&(rx, ry, rw, rh)) => unsafe { raylib::ffi::BeginScissorMode(rx, ry, rw, rh); },
                            None => unsafe { raylib::ffi::EndScissorMode(); },
                        }
                    }
                }
              }
            }
            // Sicherheit: unbalancierte Clips/Blend nicht in den naechsten Frame lecken.
            if !clip_stack.is_empty() { unsafe { raylib::ffi::EndScissorMode(); } }
            if cur_blend != 0 { unsafe { raylib::ffi::EndBlendMode(); } }
}


/// Das Renderziel einer Schicht in dieser Groesse (angelegt beim ersten Mal).
unsafe fn schicht_rt(tw: i32, th: i32) -> raylib::ffi::RenderTexture2D {
    SCHICHT_RT.with(|v| {
        let mut v = v.borrow_mut();
        if let Some(&(rt, _, _)) = v.iter().find(|(_, w, h)| *w == tw && *h == th) { return rt; }
        // Mehr Groessen als Fenster gibt es kaum; die aelteste geht.
        if v.len() >= 8 { let (alt, _, _) = v.remove(0); raylib::ffi::UnloadRenderTexture(alt); }
        let rt = raylib::ffi::LoadRenderTexture(tw, th);
        v.push((rt, tw, th));
        rt
    })
}

/// Die Matrix fuer das Abbild des Ziels, das gerade abgespielt wird (Massstab
/// und Versatz eines echten Fensters), nach einem BeginTextureMode erneut.
unsafe fn rt_abbild_setzen() {
    let m = RT_MASS.with(|c| c.get());
    let (vx, vy) = RT_VERSATZ.with(|c| c.get());
    if m != 1.0 || vx != 0.0 || vy != 0.0 {
        raylib::ffi::rlScalef(m, m, 1.0);
        raylib::ffi::rlTranslatef(-vx, -vy, 0.0);
    }
}

/// Die laufende Schicht beenden: zurueck ins aeussere Ziel (oder auf den
/// Schirm) und dort mit Deckkraft und Farbton auflegen. Ohne laufende
/// Schicht nichts -- auch der Abschluss eines Ziels ruft es, damit eine
/// Schicht ohne Ende nicht offen bleibt.
fn schicht_abschliessen() {
    let Some((_, farbe)) = SCHICHT_LAEUFT.with(|z| z.take()) else { return };
    let Some((w, h, aussen)) = SCHICHT_ZIEL.with(|z| z.get()) else { return };
    let rt = unsafe { schicht_rt(w, h) };
    unsafe {
        raylib::ffi::rlDrawRenderBatchActive();
        raylib::ffi::EndTextureMode();
        // EndTextureMode fuehrt auf den Schirm -- aus einem Renderziel
        // (Fenster, POSTFX-Szene) wieder hinein.
        if let Some(a) = aussen { raylib::ffi::BeginTextureMode(a); }
        let quelle = raylib::ffi::Rectangle { x: 0.0, y: 0.0, width: w as f32, height: -(h as f32) };
        let f = raylib::ffi::Color { r: farbe.r, g: farbe.g, b: farbe.b, a: farbe.a };
        raylib::ffi::DrawTextureRec(rt.texture, quelle, raylib::ffi::Vector2 { x: 0.0, y: 0.0 }, f);
        raylib::ffi::rlDrawRenderBatchActive();
        if aussen.is_some() { rt_abbild_setzen(); }
    }
}

// === Radiance-`.hdr`-(RGBE)-Loader ===
// raylib-sys 5.5.1 ist ohne SUPPORT_FILEFORMAT_HDR gebaut, daher dekodieren wir
// das equirectangulare HDR-Panorama selbst zu RGBA32F (row-major, A=1) fuer
// LIGHT_ENV_HDR. Unterstuetzt die neue (2,2,..) und alte/flache RLE-Form.

fn rgbe_to_float(r: u8, g: u8, b: u8, e: u8) -> (f32, f32, f32) {
    if e == 0 { return (0.0, 0.0, 0.0); }
    let f = (2.0f32).powi(e as i32 - (128 + 8));
    (r as f32 * f, g as f32 * f, b as f32 * f)
}

/// Dekodiert eine Scanline (W Pixel RGBE) -> `scan` (W*4 Bytes).
fn hdr_decode_scanline(b: &[u8], pos: &mut usize, w: usize, scan: &mut [u8]) -> Result<(), String> {
    if *pos + 4 > b.len() { return Err("Scanline-Ende".into()); }
    let (h0, h1, h2, h3) = (b[*pos], b[*pos + 1], b[*pos + 2], b[*pos + 3]);
    let new_rle = h0 == 2 && h1 == 2 && (((h2 as usize) << 8) | h3 as usize) == w
        && (8..=0x7fff).contains(&w);
    if !new_rle {
        // Flache RGBE-Pixel (mit optionaler alter RLE: (1,1,1,n) wiederholt vorigen).
        let mut x = 0usize;
        let mut prev = [0u8; 4];
        let mut shift = 0u32;
        while x < w {
            if *pos + 4 > b.len() { return Err("vorzeitiges Ende (flat)".into()); }
            let px = [b[*pos], b[*pos + 1], b[*pos + 2], b[*pos + 3]];
            *pos += 4;
            if px[0] == 1 && px[1] == 1 && px[2] == 1 {
                let count = (px[3] as usize) << shift;
                for _ in 0..count {
                    if x >= w { break; }
                    scan[x * 4..x * 4 + 4].copy_from_slice(&prev);
                    x += 1;
                }
                shift += 8;
            } else {
                scan[x * 4..x * 4 + 4].copy_from_slice(&px);
                prev = px;
                x += 1;
                shift = 0;
            }
        }
        return Ok(());
    }
    *pos += 4; // RLE-Header ueberspringen
    // Neue RLE: 4 Kanaele getrennt, je W Bytes (Run wenn count > 128).
    for ch in 0..4 {
        let mut x = 0usize;
        while x < w {
            if *pos >= b.len() { return Err("RLE-Ende".into()); }
            let count = b[*pos];
            *pos += 1;
            if count > 128 {
                let n = (count - 128) as usize;
                if *pos >= b.len() { return Err("RLE-Run-Ende".into()); }
                let val = b[*pos];
                *pos += 1;
                for _ in 0..n {
                    if x >= w { return Err("RLE-Ueberlauf".into()); }
                    scan[x * 4 + ch] = val;
                    x += 1;
                }
            } else {
                for _ in 0..count as usize {
                    if x >= w || *pos >= b.len() { return Err("RLE-Literal-Ende".into()); }
                    scan[x * 4 + ch] = b[*pos];
                    *pos += 1;
                    x += 1;
                }
            }
        }
    }
    Ok(())
}

/// Laedt ein Radiance-`.hdr` -> (RGBA32F-Pixel, Breite, Hoehe).
fn load_hdr_rgbe(path: &str) -> Result<(Vec<f32>, i32, i32), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("nicht lesbar: {}", e))?;
    let mut pos = 0usize;
    let read_line = |b: &[u8], p: &mut usize| -> String {
        let start = *p;
        while *p < b.len() && b[*p] != b'\n' { *p += 1; }
        let s = String::from_utf8_lossy(&b[start..*p]).to_string();
        if *p < b.len() { *p += 1; }
        s
    };
    let magic = read_line(&bytes, &mut pos);
    if !magic.starts_with("#?") { return Err("kein Radiance-Header (#?RADIANCE)".into()); }
    // Header-Zeilen bis Leerzeile.
    loop {
        if pos >= bytes.len() { return Err("unerwartetes Ende im Header".into()); }
        let line = read_line(&bytes, &mut pos);
        if line.is_empty() { break; }
    }
    // Aufloesungszeile, ueblich "-Y H +X W".
    let res = read_line(&bytes, &mut pos);
    let parts: Vec<&str> = res.split_whitespace().collect();
    if parts.len() != 4 { return Err(format!("unerwartete Aufloesungszeile '{}'", res)); }
    let height: i32 = parts[1].parse().map_err(|_| "Hoehe ungueltig".to_string())?;
    let width: i32 = parts[3].parse().map_err(|_| "Breite ungueltig".to_string())?;
    if width <= 0 || height <= 0 { return Err("ungueltige Dimension".into()); }
    let top_down = parts[0] == "-Y"; // Standard: erste Scanline = oben
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0f32; w * h * 4];
    let mut scan = vec![0u8; w * 4];
    for y in 0..h {
        hdr_decode_scanline(&bytes, &mut pos, w, &mut scan)?;
        // GL-Texturen erwarten Zeile 0 = unten; raylib-Bilder Zeile 0 = oben.
        // top_down (-Y): erste Scanline ist oben -> nach unten gespiegelt ablegen.
        let row = if top_down { h - 1 - y } else { y };
        for x in 0..w {
            let (fr, fg, fb) = rgbe_to_float(scan[x*4], scan[x*4+1], scan[x*4+2], scan[x*4+3]);
            let o = (row * w + x) * 4;
            out[o] = fr; out[o+1] = fg; out[o+2] = fb; out[o+3] = 1.0;
        }
    }
    Ok((out, width, height))
}

/// SDL/pygame-Keycode (Wert der DH-KEY_*-Konstanten) -> raylib KeyboardKey.
/// Randbreite fuer 9-Slice, auf ein sinnvolles Mass gestutzt.
///
/// Der Rand darf nie mehr als die halbe Bild- ODER Zielseite belegen: sonst
/// ueberlappten sich gegenueberliegende Ecken und die Mittelstuecke haetten
/// negative Groesse. Das trifft genau dann zu, wenn ein Widget kleiner wird
/// als seine Skin-Raender -- und dort soll es zusammenschrumpfen, nicht
/// kaputtgehen.
fn neun_rand(bw: i32, bh: i32, w: i32, h: i32, rand: i32) -> i32 {
    rand.max(0).min(bw / 2).min(bh / 2).min(w / 2).min(h / 2)
}

/// Die drei Abschnitte einer Achse: Anfang fest, Mitte gedehnt, Ende fest.
/// Liefert (Positionen, Laengen).
fn neun_spannen(start: i32, laenge: i32, r: i32) -> ([i32; 3], [i32; 3]) {
    ([start, start + r, start + laenge - r], [r, laenge - 2 * r, r])
}

/// Seitlicher Einzug einer Zeile in einem runden Rechteck.
///
/// Fuer `Cmd::RoundGradient`: die Flaeche wird zeilenweise gefuellt, und in
/// den obersten/untersten `r` Zeilen muss der Streifen um den Eckenbogen
/// eingerueckt werden. `dy` ist der senkrechte Abstand zur Mitte des
/// Eckenkreises (Zeilenmitte, daher die 0.5), der Einzug folgt daraus per
/// Kreisgleichung.
/// Die Lage eines Farbverlaufs (`Cmd::Farbbahn`) in einem Rechteck der
/// Groesse `w` x `h`: `t` ist die Stelle im Verlauf, entlang der Richtung des
/// Winkels von 0 (Anfang) bis 1 (Ende), verschoben um die Phase.
pub(crate) struct Bahn { cos: f32, sin: f32, laenge: f32, w: f32, h: f32, phase: f32 }

impl Bahn {
    pub(crate) fn neu(w: i32, h: i32, winkel: f32, phase: f32) -> Bahn {
        let (sin, cos) = winkel.to_radians().sin_cos();
        // So lang ist das Rechteck in Richtung des Winkels: die Ecken liegen
        // genau bei 0 und 1.
        let laenge = ((w as f32) * cos.abs() + (h as f32) * sin.abs()).max(1.0);
        Bahn { cos, sin, laenge, w: w as f32, h: h as f32, phase }
    }
    /// Die Stelle im Verlauf am Punkt (x, y), relativ zum Rechteck.
    fn t(&self, x: f32, y: f32) -> f32 {
        ((x - self.w / 2.0) * self.cos + (y - self.h / 2.0) * self.sin) / self.laenge + 0.5 - self.phase
    }
    /// Die Stuecke einer Zeile von `xl` bis `xr` (ausschliesslich): je
    /// (von, bis, Farbe links, Farbe rechts), dazwischen gerade gemischt.
    /// Ein Stueck endet dort, wo der Verlauf eine seiner Farben erreicht --
    /// so bleibt der Knick genau, auch bei sechs Farben und schraeg.
    /// Laeuft der Verlauf in der Zeile nicht weiter (senkrecht), ist es ein
    /// Stueck in einer Farbe, gezittert wie `verlauf_farbe` (sonst Stufen).
    pub(crate) fn zeile(&self, farben: &[Color], zyklisch: bool, xl: i32, xr: i32, zeile: i32, pos: i32) -> Vec<(i32, i32, Color, Color)> {
        let mut aus = Vec::new();
        let n = farben.len();
        if n < 2 || xr <= xl { return aus; }
        let m = if zyklisch { n } else { n - 1 } as f32;
        let y = zeile as f32 + 0.5;
        let schritt = self.cos / self.laenge;
        // t an der linken Kante eines Bildpunkts x
        let kante = |x: i32| self.t(x as f32, y);
        if (schritt * (xr - xl) as f32).abs() < 1.0 / 1024.0 {
            let t = self.t((xl + xr) as f32 / 2.0, y);
            let (i, j, lokal) = bahn_abschnitt(n, zyklisch, m, t);
            let c = verlauf_farbe(farben[i], farben[j], lokal, pos);
            aus.push((xl, xr, c, c));
            return aus;
        }
        let mut x = xl;
        while x < xr {
            let t0 = kante(x);
            // Die naechste Farbe in Laufrichtung (Grenze zwischen zwei
            // Abschnitten). Liegt t0 durch Rundung knapp vor einer Grenze, gilt
            // es als auf ihr -- sonst bliebe ein Splitter von einem Punkt.
            let u = t0 * m;
            let grenze = if schritt > 0.0 { ((u + 1e-3).floor() + 1.0) / m } else { ((u - 1e-3).ceil() - 1.0) / m };
            let ende = if !zyklisch && ((schritt > 0.0 && t0 >= 1.0) || (schritt < 0.0 && t0 <= 0.0)) {
                xr
            } else {
                let xg = x as f32 + (grenze - t0) / schritt;
                (xg.round() as i32).clamp(x + 1, xr)
            };
            let t1 = kante(ende);
            let (i, j, _) = bahn_abschnitt(n, zyklisch, m, (t0 + t1) / 2.0);
            let abschnitt = ((t0 + t1) / 2.0 * m).floor();
            let mischen = |t: f32| -> Color {
                let lokal = if !zyklisch && (t <= 0.0 || t >= 1.0) { if t <= 0.0 { 0.0 } else { 1.0 } }
                            else { (t * m - abschnitt).clamp(0.0, 1.0) };
                farbe_mischen(farben[i], farben[j], lokal)
            };
            aus.push((x, ende, mischen(t0), mischen(t1)));
            x = ende;
        }
        aus
    }
}

/// Welche zwei Farben an der Stelle `t` gemischt werden und wie weit (0..1).
fn bahn_abschnitt(n: usize, zyklisch: bool, m: f32, t: f32) -> (usize, usize, f32) {
    if zyklisch {
        let u = (t * m).rem_euclid(m);
        let i = (u.floor() as usize).min(n - 1);
        (i, (i + 1) % n, u - i as f32)
    } else {
        let u = (t.clamp(0.0, 1.0)) * m;
        let i = (u.floor() as usize).min(n - 2);
        (i, i + 1, (u - i as f32).clamp(0.0, 1.0))
    }
}

fn farbe_mischen(a: Color, b: Color, t: f32) -> Color {
    let k = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color::new(k(a.r, b.r), k(a.g, b.g), k(a.b, b.b), k(a.a, b.a))
}

#[cfg(test)]
mod farbbahn_tests {
    use super::*;
    const ROT: Color = Color { r: 255, g: 0, b: 0, a: 255 };
    const BLAU: Color = Color { r: 0, g: 0, b: 255, a: 255 };
    const GRUEN: Color = Color { r: 0, g: 255, b: 0, a: 255 };
    /// Die Farbe am Bildpunkt x einer Zeile (aus den Stuecken gemischt, wie
    /// der Zeichner es tut).
    fn bei(st: &[(i32, i32, Color, Color)], x: i32) -> Color {
        let &(a, b, l, r) = st.iter().find(|s| s.0 <= x && x < s.1).expect("Stueck");
        farbe_mischen(l, r, (x as f32 + 0.5 - a as f32) / (b - a) as f32)
    }
    #[test]
    fn waagerecht_von_links_nach_rechts() {
        let b = Bahn::neu(100, 10, 0.0, 0.0);
        let st = b.zeile(&[ROT, BLAU], false, 0, 100, 5, 5);
        assert_eq!(st.first().unwrap().0, 0);
        assert_eq!(st.last().unwrap().1, 100);
        assert!(bei(&st, 0).r > 250 && bei(&st, 99).b > 250, "{:?}", st);
        let mitte = bei(&st, 50);
        assert!((mitte.r as i32 - 127).abs() < 6 && (mitte.b as i32 - 127).abs() < 6, "{:?}", mitte);
    }
    #[test]
    fn drei_farben_knicken_genau_in_der_mitte() {
        let b = Bahn::neu(200, 10, 0.0, 0.0);
        let st = b.zeile(&[ROT, GRUEN, BLAU], false, 0, 200, 5, 5);
        assert_eq!(st.len(), 2, "{:?}", st);
        assert_eq!(st[0].1, 100);
        assert!(bei(&st, 100).g > 250);
    }
    #[test]
    fn senkrecht_ist_eine_zeile_einfarbig() {
        let b = Bahn::neu(100, 50, 90.0, 0.0);
        let oben = b.zeile(&[ROT, BLAU], false, 0, 100, 0, 0);
        let unten = b.zeile(&[ROT, BLAU], false, 0, 100, 49, 49);
        assert_eq!(oben.len(), 1);
        assert!(oben[0].2.r > 240 && unten[0].2.b > 240, "{:?} {:?}", oben, unten);
    }
    #[test]
    fn im_kreis_kommt_die_erste_farbe_wieder_und_die_phase_schiebt() {
        let b = Bahn::neu(300, 10, 0.0, 0.0);
        let st = b.zeile(&[ROT, GRUEN, BLAU], true, 0, 300, 5, 5);
        // Drei Abschnitte: rot->gruen, gruen->blau, blau->rot.
        assert_eq!(st.len(), 3, "{:?}", st);
        assert!(bei(&st, 299).r > 240);
        // Ein Drittel weiter steht gruen, wo vorher rot war.
        let c = Bahn::neu(300, 10, 0.0, -1.0 / 3.0);
        let st2 = c.zeile(&[ROT, GRUEN, BLAU], true, 0, 300, 5, 5);
        assert!(bei(&st2, 0).g > 240, "{:?}", st2);
        // Die Phase laeuft nahtlos: 1 ist wie 0.
        let d = Bahn::neu(300, 10, 0.0, 1.0);
        assert_eq!(d.zeile(&[ROT, GRUEN, BLAU], true, 0, 300, 5, 5), st);
    }
    #[test]
    fn schraeg_und_rueckwaerts_deckt_die_zeile_lueckenlos() {
        for winkel in [0.0f32, 30.0, 135.0, 180.0, 225.0, 300.0] {
            for phase in [0.0f32, 0.37, 0.91] {
                let b = Bahn::neu(160, 90, winkel, phase);
                for zeile in [0, 45, 89] {
                    let st = b.zeile(&[ROT, GRUEN, BLAU, ROT], phase > 0.0, 7, 151, zeile, zeile);
                    assert_eq!(st.first().unwrap().0, 7);
                    assert_eq!(st.last().unwrap().1, 151);
                    for w in st.windows(2) { assert_eq!(w[0].1, w[1].0, "Luecke bei {} Grad", winkel); }
                    for s in &st { assert!(s.1 > s.0); }
                }
            }
        }
    }
}

/// Schwellen einer geordneten Zitterung ueber 16 Zeilen (eindimensionale
/// Bayer-Folge): aufeinander folgende Werte liegen weit auseinander, darum
/// verteilen sich die aufgerundeten Zeilen gleichmaessig statt in Klumpen.
const ZITTER16: [u8; 16] = [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];

/// Die Farbe einer Zeile (oder Spalte) in einem Verlauf von `c1` nach `c2`,
/// `t` in 0..1, `pos` = ihre Lage auf dem Schirm.
///
/// **Warum nicht einfach runden:** ein Verlauf ueber 200 Punkte, der nur 20
/// Stufen weit geht, bleibt ~10 Zeilen auf einer Stufe und springt dann um
/// eine -- in allen drei Kanaelen im selben Augenblick. Jede Stufe fuer sich
/// ist kaum zu sehen, aber das Auge verstaerkt die geraden Kanten zwischen
/// ihnen (Mach-Baender), und die Flaeche sieht gestreift aus wie ein Bild
/// mit 256 Farben. Hier wird je Zeile gegen eine eigene Schwelle gerundet:
/// steht der Wert zu 30 % ueber einer Stufe, sind es auch 30 % der Zeilen,
/// gleichmaessig verteilt -- eine Kante gibt es nicht mehr. Die drei Kanaele
/// haben gegeneinander versetzte Schwellen, so geht die Helligkeit in
/// Dritteln einer Stufe weiter statt in ganzen. Gleiche Farben an beiden
/// Enden bleiben unveraendert, die Enden selbst sind genau `c1` und `c2`.
pub(crate) fn verlauf_farbe(c1: Color, c2: Color, t: f32, pos: i32) -> Color {
    let kanal = |a: u8, b: u8, versatz: i32| -> u8 {
        if a == b { return a; }
        let v = a as f32 + (b as f32 - a as f32) * t;
        let schwelle = (ZITTER16[((pos + versatz) & 15) as usize] as f32 + 0.5) / 16.0;
        (v + schwelle).floor().clamp(0.0, 255.0) as u8
    };
    Color::new(kanal(c1.r, c2.r, 0), kanal(c1.g, c2.g, 5), kanal(c1.b, c2.b, 10),
               kanal(c1.a, c2.a, 3))
}

#[cfg(test)]
mod verlauf_tests {
    use super::*;
    fn spalte(c1: Color, c2: Color, h: i32) -> Vec<Color> {
        (0..h).map(|k| verlauf_farbe(c1, c2, k as f32 / (h - 1) as f32, k)).collect()
    }
    #[test]
    fn enden_sind_genau_und_flaeche_bleibt_flach() {
        let a = Color::new(70, 90, 117, 255);
        let b = Color::new(53, 73, 102, 255);
        let s = spalte(a, b, 180);
        assert_eq!(s[0], a);
        assert_eq!(s[179], b);
        for c in spalte(a, a, 50) { assert_eq!(c, a); }
    }
    #[test]
    fn mittel_folgt_dem_verlauf() {
        // Je 16 Zeilen gemittelt liegt der Wert hoechstens eine halbe Stufe
        // neben dem genauen -- abgeschnitten lag er im Mittel eine halbe
        // Stufe darunter.
        let a = Color::new(10, 10, 10, 255);
        let b = Color::new(40, 40, 40, 255);
        let h = 320;
        let s = spalte(a, b, h);
        for start in (0..h - 16).step_by(16) {
            let mittel: f32 = s[start as usize..(start + 16) as usize].iter()
                .map(|c| c.r as f32).sum::<f32>() / 16.0;
            let genau = 10.0 + 30.0 * (start as f32 + 7.5) / (h - 1) as f32;
            assert!((mittel - genau).abs() <= 0.5, "bei {start}: {mittel} gegen {genau}");
        }
    }
    #[test]
    fn keine_harte_kante() {
        // Eine harte Kante: acht gleiche Zeilen, dann acht andere gleiche.
        // Abgeschnittene Verlaeufe haben bei flachem Anstieg viele davon.
        let a = Color::new(56, 76, 105, 255);
        let b = Color::new(40, 60, 89, 255);
        let s = spalte(a, b, 400);
        for y in 8..392 {
            let oben = &s[y - 8..y];
            let unten = &s[y..y + 8];
            let gleich = |z: &[Color]| z.iter().all(|c| *c == z[0]);
            assert!(!(gleich(oben) && gleich(unten) && oben[0] != unten[0]), "Kante bei {y}");
        }
    }
}

fn ecken_einzug(r: i32, h: i32, zeile: i32) -> i32 {
    if r <= 0 {
        return 0;
    }
    let dy = if zeile < r {
        (r - zeile) as f32 - 0.5
    } else if zeile >= h - r {
        (zeile - (h - r)) as f32 + 0.5
    } else {
        return 0;
    };
    if dy <= 0.0 {
        return 0;
    }
    let k = ((r * r) as f32 - dy * dy).max(0.0).sqrt();
    ((r as f32 - k).round() as i32).clamp(0, r)
}

/// Aus den Namen der 26 Buchstabentasten (nach Lage, Index 0 = die Taste an
/// der US-Lage des A) die Zuordnung Buchstabe -> Taste. Ein Buchstabe, den
/// keine Taste schreibt (kyrillische Belegung, unbekannter Name), bleibt bei
/// seiner Lage.
fn belegung_aus(namen: &[Option<String>; 26]) -> [i64; 26] {
    let mut b: [i64; 26] = std::array::from_fn(|i| 97 + i as i64);
    let mut gesetzt = [false; 26];
    for (lage, name) in namen.iter().enumerate() {
        let Some(n) = name else { continue };
        let mut zeichen = n.chars();
        let (Some(c), None) = (zeichen.next(), zeichen.next()) else { continue };
        let c = c.to_ascii_lowercase();
        if !c.is_ascii_lowercase() { continue; }
        let i = (c as u8 - b'a') as usize;
        if !gesetzt[i] { b[i] = 97 + lage as i64; gesetzt[i] = true; }
    }
    b
}

#[cfg(test)]
mod belegung_tests {
    use super::belegung_aus;
    fn namen(s: &str) -> [Option<String>; 26] {
        // s = was die Tasten an den US-Lagen a..z schreiben
        let v: Vec<char> = s.chars().collect();
        std::array::from_fn(|i| Some(v[i].to_string()))
    }
    #[test]
    fn us_bleibt_wie_es_ist() {
        let b = belegung_aus(&namen("abcdefghijklmnopqrstuvwxyz"));
        assert_eq!(b[(b'z' - b'a') as usize], 122);
        assert_eq!(b[(b'y' - b'a') as usize], 121);
    }
    #[test]
    fn deutsch_tauscht_z_und_y() {
        // QWERTZ: an der US-Lage des Y steht Z, an der des Z steht Y.
        let mut n = namen("abcdefghijklmnopqrstuvwxyz");
        n[(b'y' - b'a') as usize] = Some("z".into());
        n[(b'z' - b'a') as usize] = Some("y".into());
        let b2 = belegung_aus(&n);
        assert_eq!(b2[(b'z' - b'a') as usize], 121, "Z liegt auf der US-Lage des Y");
        assert_eq!(b2[(b'y' - b'a') as usize], 122);
        assert_eq!(b2[(b's' - b'a') as usize], 115, "S bleibt");
    }
    #[test]
    fn franzoesisch_und_fremde_namen() {
        // AZERTY: A/Q und Z/W getauscht, M auf der US-Lage des Semikolons
        // (keine Buchstabentaste) -- die US-Lage des M schreibt ",".
        let mut n = namen("abcdefghijklmnopqrstuvwxyz");
        n[0] = Some("q".into()); n[(b'q' - b'a') as usize] = Some("a".into());
        n[(b'w' - b'a') as usize] = Some("z".into()); n[(b'z' - b'a') as usize] = Some("w".into());
        n[(b'm' - b'a') as usize] = Some(",".into());
        let b = belegung_aus(&n);
        assert_eq!(b[0], 97 + (b'q' - b'a') as i64, "A liegt auf der US-Lage des Q");
        assert_eq!(b[(b'z' - b'a') as usize], 97 + (b'w' - b'a') as i64);
        assert_eq!(b[(b'm' - b'a') as usize], 109, "M ohne Buchstabentaste bleibt bei der Lage");
        // kyrillisch: kein Name passt -> alles bei der Lage
        let k: [Option<String>; 26] = std::array::from_fn(|_| Some("ж".into()));
        assert_eq!(belegung_aus(&k)[25], 122);
        let leer: [Option<String>; 26] = std::array::from_fn(|_| None);
        assert_eq!(belegung_aus(&leer)[0], 97);
    }
}

/// Passt ein Ereignis einer Aufnahmedatei in raylibs Eingabe-Zustand?
/// `PlayAutomationEvent` nimmt die Nummern aus der Datei ungeprueft als
/// Feldindex -- eine falsche schrieb in fremden Speicher (Absturz ohne
/// Meldung). Art und Grenzen aus rcore.c (`AutomationEventType`, `MAX_*`).
fn ereignis_pruefen(art: u32, p: [i32; 4]) -> Result<(), String> {
    let nummer = |was: &str, n: i32, anzahl: i32| {
        if (0..anzahl).contains(&n) { return Ok(()); }
        Err(format!("{} {} gibt es nicht (erlaubt 0 bis {})", was, n, anzahl - 1))
    };
    match art {
        1..=4 => {
            // KEY_* aus Drachenhauch ist hier die haeufigste Verwechslung.
            if !(0..512).contains(&p[0]) {
                if let Some(k) = map_key(p[0] as i64) {
                    return Err(format!("Taste {} gibt es nicht -- eine Aufnahme zaehlt wie raylib, dort ist es die {}", p[0], k as i32));
                }
            }
            nummer("Taste", p[0], 512)
        }
        5 | 6 => nummer("Maustaste", p[0], 8),
        9 | 10 => nummer("Gamepad", p[0], 4),
        11 | 12 => nummer("Gamepad", p[0], 4).and_then(|_| nummer("Gamepad-Knopf", p[1], 32)),
        13 => nummer("Gamepad", p[0], 4).and_then(|_| nummer("Gamepad-Achse", p[1], 8)),
        14..=16 => nummer("Beruehrung", p[0], 8),
        _ => Ok(()),
    }
}

fn map_key(code: i64) -> Option<KeyboardKey> {
    use KeyboardKey::*;
    Some(match code {
        27 => KEY_ESCAPE,
        13 => KEY_ENTER,
        32 => KEY_SPACE,
        9 => KEY_TAB,
        8 => KEY_BACKSPACE,
        127 => KEY_DELETE,
        1073741904 => KEY_LEFT,
        1073741903 => KEY_RIGHT,
        1073741906 => KEY_UP,
        1073741905 => KEY_DOWN,
        1073741898 => KEY_HOME,
        1073741901 => KEY_END,
        1073741897 => KEY_INSERT,
        // Num, Rollen, Druck, Pause: bis 2026.53 ohne Code, ihre Beschriftungen
        // in `key_label` waren unerreichbar (Bericht C4.2).
        1073741907 => KEY_NUM_LOCK,
        1073741895 => KEY_SCROLL_LOCK,
        1073741894 => KEY_PRINT_SCREEN,
        1073741896 => KEY_PAUSE,
        1073741899 => KEY_PAGE_UP,
        1073741902 => KEY_PAGE_DOWN,
        1073741881 => KEY_CAPS_LOCK,
        // Umschalt-/Steuertasten (SDL-Keycodes 224..230 | Scancode-Maske)
        1073742048 => KEY_LEFT_CONTROL,
        1073742049 => KEY_LEFT_SHIFT,
        1073742050 => KEY_LEFT_ALT,
        1073742051 => KEY_LEFT_SUPER,
        1073742052 => KEY_RIGHT_CONTROL,
        1073742053 => KEY_RIGHT_SHIFT,
        1073742054 => KEY_RIGHT_ALT,
        1073742055 => KEY_RIGHT_SUPER,
        // Ziffernblock: SDL zaehlt KP_1..KP_9 aufsteigend, KP_0 kommt DANACH.
        1073741908 => KEY_KP_DIVIDE,
        1073741909 => KEY_KP_MULTIPLY,
        1073741910 => KEY_KP_SUBTRACT,
        1073741911 => KEY_KP_ADD,
        1073741912 => KEY_KP_ENTER,
        1073741913 => KEY_KP_1, 1073741914 => KEY_KP_2, 1073741915 => KEY_KP_3,
        1073741916 => KEY_KP_4, 1073741917 => KEY_KP_5, 1073741918 => KEY_KP_6,
        1073741919 => KEY_KP_7, 1073741920 => KEY_KP_8, 1073741921 => KEY_KP_9,
        1073741922 => KEY_KP_0,
        1073741923 => KEY_KP_DECIMAL,
        // Buchstaben. pygame zaehlt sie als KLEINbuchstaben (97..122), raylib
        // als GROSSE (65..90) -- beide Schreibweisen werden angenommen.
        //
        // Frueher galten nur die kleinen, und `KEYHIT(ASC("S"))` traf still
        // GAR NICHTS: kein Fehler, keine Warnung, die Taste existierte fuer
        // das Programm einfach nicht. Genau darueber ist der Tilemap-Editor
        // gestolpert -- jedes seiner Tastenkuerzel war tot, und weil ein
        // nicht reagierendes Kuerzel wie ein vergessener Aufruf aussieht,
        // sucht man den Fehler im eigenen Programm. Ein Bereich, der ohnehin
        // auf `None` lief, kann durch Annehmen niemand brechen.
        97..=122 => return raylib::core::input::key_from_i32((code - 32) as i32),
        65..=90 => return raylib::core::input::key_from_i32(code as i32),
        // Satzzeichen (SDL-Keycodes). Ohne sie lief `KEYHIT(ASC("-"))` ins
        // Leere: die Taste existierte fuer Drachenhauch schlicht nicht, ohne
        // Fehlermeldung. raylib benennt die Tasten nach ihrer PHYSISCHEN Lage
        // im US-Layout -- auf anderen Belegungen sitzt das Zeichen also
        // moeglicherweise woanders (deshalb sind Ziffern und Buchstaben die
        // verlaesslichere Wahl fuer Steuertasten).
        39 => KEY_APOSTROPHE,
        44 => KEY_COMMA,
        45 => KEY_MINUS,
        46 => KEY_PERIOD,
        47 => KEY_SLASH,
        59 => KEY_SEMICOLON,
        // SDLK_PLUS (43) hat in raylib keine eigene Taste -- auf US-Layout
        // entsteht "+" als Umschalt+"=", darum dieselbe Taste wie 61.
        43 | 61 => KEY_EQUAL,
        91 => KEY_LEFT_BRACKET,
        92 => KEY_BACKSLASH,
        93 => KEY_RIGHT_BRACKET,
        96 => KEY_GRAVE,
        // Ziffern: pygame 48..57 == raylib KEY_ZERO..KEY_NINE.
        48..=57 => return raylib::core::input::key_from_i32(code as i32),
        // F1..F12: pygame 1073741882.. -> raylib KEY_F1=290..
        1073741882..=1073741893 => return raylib::core::input::key_from_i32((290 + (code - 1073741882)) as i32),
        _ => return None,
    })
}


/// Umkehrung von `map_key`: raylib-Taste -> DH-Tastencode (SDL-Konvention).
/// Buchstaben/Ziffern/F-Tasten rechnet die Nummerierung selbst um, alles
/// andere kommt aus der Tabelle -- so muss hier KEIN roher raylib-Zahlenwert
/// geraten werden (die Enum-Variante ist die Quelle).
fn dh_key_code(k: KeyboardKey) -> Option<i64> {
    use KeyboardKey::*;
    let v = k as u32 as i64;
    match v {
        65..=90 => return Some(v + 32),        // A..Z -> 97..122 (SDL: klein)
        48..=57 => return Some(v),             // 0..9 identisch
        290..=301 => return Some(1073741882 + (v - 290)),   // F1..F12
        _ => {}
    }
    Some(match k {
        KEY_ESCAPE => 27, KEY_ENTER => 13, KEY_SPACE => 32, KEY_TAB => 9,
        KEY_BACKSPACE => 8, KEY_DELETE => 127, KEY_INSERT => 1073741897,
        KEY_LEFT => 1073741904, KEY_RIGHT => 1073741903,
        KEY_UP => 1073741906, KEY_DOWN => 1073741905,
        KEY_HOME => 1073741898, KEY_END => 1073741901,
        KEY_PAGE_UP => 1073741899, KEY_PAGE_DOWN => 1073741902,
        KEY_CAPS_LOCK => 1073741881,
        KEY_NUM_LOCK => 1073741907, KEY_SCROLL_LOCK => 1073741895,
        KEY_PRINT_SCREEN => 1073741894, KEY_PAUSE => 1073741896,
        KEY_LEFT_CONTROL => 1073742048, KEY_LEFT_SHIFT => 1073742049,
        KEY_LEFT_ALT => 1073742050, KEY_LEFT_SUPER => 1073742051,
        KEY_RIGHT_CONTROL => 1073742052, KEY_RIGHT_SHIFT => 1073742053,
        KEY_RIGHT_ALT => 1073742054, KEY_RIGHT_SUPER => 1073742055,
        KEY_KP_DIVIDE => 1073741908, KEY_KP_MULTIPLY => 1073741909,
        KEY_KP_SUBTRACT => 1073741910, KEY_KP_ADD => 1073741911,
        KEY_KP_ENTER => 1073741912, KEY_KP_DECIMAL => 1073741923,
        KEY_KP_1 => 1073741913, KEY_KP_2 => 1073741914, KEY_KP_3 => 1073741915,
        KEY_KP_4 => 1073741916, KEY_KP_5 => 1073741917, KEY_KP_6 => 1073741918,
        KEY_KP_7 => 1073741919, KEY_KP_8 => 1073741920, KEY_KP_9 => 1073741921,
        KEY_KP_0 => 1073741922,
        _ => return None,
    })
}

/// Anzeigename der Tasten, fuer die GLFW keinen liefert (alles Nicht-
/// Druckbare). Bewusst kurze, in Spielen uebliche Beschriftungen; leer, wenn
/// auch hier nichts Sinnvolles steht (dann zeigt der Aufrufer den Code).
fn key_label(k: KeyboardKey) -> &'static str {
    use KeyboardKey::*;
    // In der Sprache der Laufzeit (bis 2026.53 auch mit DHRT_LANG=en deutsch).
    if crate::meldung::englisch() {
        return match k {
            KEY_SPACE => "SPACE", KEY_ENTER | KEY_KP_ENTER => "ENTER", KEY_ESCAPE => "ESC",
            KEY_TAB => "TAB", KEY_BACKSPACE => "BACKSPACE", KEY_DELETE => "DEL",
            KEY_INSERT => "INS", KEY_HOME => "HOME", KEY_END => "END",
            KEY_PAGE_UP => "PAGE UP", KEY_PAGE_DOWN => "PAGE DOWN",
            KEY_LEFT => "LEFT", KEY_RIGHT => "RIGHT", KEY_UP => "UP", KEY_DOWN => "DOWN",
            KEY_LEFT_SHIFT | KEY_RIGHT_SHIFT => "SHIFT",
            KEY_LEFT_CONTROL | KEY_RIGHT_CONTROL => "CTRL",
            KEY_LEFT_ALT | KEY_RIGHT_ALT => "ALT",
            KEY_LEFT_SUPER | KEY_RIGHT_SUPER => "SUPER",
            KEY_CAPS_LOCK => "CAPS LOCK", KEY_NUM_LOCK => "NUM", KEY_SCROLL_LOCK => "SCROLL",
            KEY_PRINT_SCREEN => "PRINT", KEY_PAUSE => "PAUSE",
            _ => key_label_de(k),
        };
    }
    key_label_de(k)
}

fn key_label_de(k: KeyboardKey) -> &'static str {
    use KeyboardKey::*;
    match k {
        KEY_SPACE => "LEER", KEY_ENTER | KEY_KP_ENTER => "ENTER", KEY_ESCAPE => "ESC",
        KEY_TAB => "TAB", KEY_BACKSPACE => "RUECK", KEY_DELETE => "ENTF",
        KEY_INSERT => "EINFG", KEY_HOME => "POS1", KEY_END => "ENDE",
        KEY_PAGE_UP => "BILD-AUF", KEY_PAGE_DOWN => "BILD-AB",
        KEY_LEFT => "LINKS", KEY_RIGHT => "RECHTS", KEY_UP => "HOCH", KEY_DOWN => "RUNTER",
        KEY_LEFT_SHIFT | KEY_RIGHT_SHIFT => "UMSCHALT",
        KEY_LEFT_CONTROL | KEY_RIGHT_CONTROL => "STRG",
        KEY_LEFT_ALT | KEY_RIGHT_ALT => "ALT",
        KEY_LEFT_SUPER | KEY_RIGHT_SUPER => "SUPER",
        KEY_CAPS_LOCK => "FESTSTELL", KEY_NUM_LOCK => "NUM", KEY_SCROLL_LOCK => "ROLLEN",
        KEY_PRINT_SCREEN => "DRUCK", KEY_PAUSE => "PAUSE",
        KEY_F1 => "F1", KEY_F2 => "F2", KEY_F3 => "F3", KEY_F4 => "F4",
        KEY_F5 => "F5", KEY_F6 => "F6", KEY_F7 => "F7", KEY_F8 => "F8",
        KEY_F9 => "F9", KEY_F10 => "F10", KEY_F11 => "F11", KEY_F12 => "F12",
        _ => "",
    }
}

/// Restanteil eines CAMERA_SHAKE 1..0 (pure, fuer #[test]): linearer Abfall
/// ueber die Dauer, danach 0.
fn shake_remaining(elapsed_ms: f64, dur_ms: f64) -> f64 {
    if dur_ms <= 0.0 { return 0.0; }
    (1.0 - elapsed_ms / dur_ms).clamp(0.0, 1.0)
}

/// Dreht (px,py) um den Pivot (cx,cy) um `deg` Grad gegen den Uhrzeigersinn
/// (Standard-Mathe-Konvention; Screen-Y-nach-unten wird bewusst NICHT extra
/// gespiegelt -- w2s/s2w_*_rot sind sich beide konsistent in dieser
/// Konvention, siehe Kommentar an cam_rotation). Pure Funktion (fuer #[test]
/// ohne echte Graphics/raylib-Instanz).
fn rotate_point_around(px: f64, py: f64, cx: f64, cy: f64, deg: f64) -> (f64, f64) {
    let (s, c) = deg.to_radians().sin_cos();
    let dx = px - cx;
    let dy = py - cy;
    (cx + dx * c - dy * s, cy + dx * s + dy * c)
}

#[cfg(test)]
mod schrift_tests {
    use super::ttc_erste_schrift;

    /// Eine kleine Sammlung von Hand: zwei Schriften, die sich eine Tabelle
    /// teilen. Die erste hat zwei Tabellen; herausgeloest muessen Versaetze
    /// und Inhalte stimmen.
    #[test]
    fn sammlung_erste_schrift_herausloesen() {
        let mut d: Vec<u8> = Vec::new();
        d.extend_from_slice(b"ttcf"); d.extend_from_slice(&[0, 1, 0, 0]);
        d.extend_from_slice(&2u32.to_be_bytes());          // zwei Schriften
        d.extend_from_slice(&20u32.to_be_bytes());          // Kopf 1 bei 20
        d.extend_from_slice(&64u32.to_be_bytes());          // Kopf 2 bei 64
        // Kopf 1 (bei 20): Version, 2 Tabellen, Suchfelder
        d.extend_from_slice(&[0, 1, 0, 0]); d.extend_from_slice(&2u16.to_be_bytes()); d.extend_from_slice(&[0; 6]);
        // Tabelle "aaaa" bei 100, Laenge 5; Tabelle "bbbb" bei 108, Laenge 3
        d.extend_from_slice(b"aaaa"); d.extend_from_slice(&[0; 4]); d.extend_from_slice(&100u32.to_be_bytes()); d.extend_from_slice(&5u32.to_be_bytes());
        d.extend_from_slice(b"bbbb"); d.extend_from_slice(&[0; 4]); d.extend_from_slice(&108u32.to_be_bytes()); d.extend_from_slice(&3u32.to_be_bytes());
        while d.len() < 64 { d.push(0); }
        // Kopf 2 (bei 64): eine Tabelle, teilt "bbbb"
        d.extend_from_slice(&[0, 1, 0, 0]); d.extend_from_slice(&1u16.to_be_bytes()); d.extend_from_slice(&[0; 6]);
        d.extend_from_slice(b"bbbb"); d.extend_from_slice(&[0; 4]); d.extend_from_slice(&108u32.to_be_bytes()); d.extend_from_slice(&3u32.to_be_bytes());
        while d.len() < 100 { d.push(0); }
        d.extend_from_slice(b"HALLO"); d.extend_from_slice(&[0, 0, 0]);   // "aaaa" bei 100 (+Polster)
        d.extend_from_slice(b"XYZ");                                       // "bbbb" bei 108
        let e = ttc_erste_schrift(&d).expect("Sammlung erkannt");
        assert_eq!(&e[0..4], &[0, 1, 0, 0]);
        assert_eq!(u16::from_be_bytes([e[4], e[5]]), 2);
        // Verzeichnis: "aaaa" jetzt bei 12 + 32 = 44, "bbbb" bei 44 + 8 = 52
        assert_eq!(&e[12..16], b"aaaa");
        assert_eq!(u32::from_be_bytes([e[20], e[21], e[22], e[23]]), 44);
        assert_eq!(&e[28..32], b"bbbb");
        assert_eq!(u32::from_be_bytes([e[36], e[37], e[38], e[39]]), 52);
        assert_eq!(&e[44..49], b"HALLO");
        assert_eq!(&e[52..55], b"XYZ");
        assert_eq!(e.len() % 4, 0);
    }

    #[test]
    fn keine_sammlung_bleibt_unangetastet() {
        assert!(ttc_erste_schrift(b"\x00\x01\x00\x00 irgendwas").is_none());
        assert!(ttc_erste_schrift(b"ttcf").is_none());   // abgeschnitten
    }
}

#[cfg(test)]
mod shake_tests {
    use super::shake_remaining;

    #[test]
    fn shake_decays_linearly_and_clamps() {
        assert_eq!(shake_remaining(0.0, 400.0), 1.0);
        assert!((shake_remaining(200.0, 400.0) - 0.5).abs() < 1e-9);
        assert_eq!(shake_remaining(400.0, 400.0), 0.0);
        assert_eq!(shake_remaining(999.0, 400.0), 0.0);   // ueber Ende
        assert_eq!(shake_remaining(10.0, 0.0), 0.0);      // dur=0 -> aus
    }
}

#[cfg(test)]
mod camera_rotation_tests {
    use super::rotate_point_around;

    #[test]
    fn zero_degrees_is_identity() {
        let (x, y) = rotate_point_around(37.0, -12.5, 100.0, 100.0, 0.0);
        assert!((x - 37.0).abs() < 1e-9);
        assert!((y - (-12.5)).abs() < 1e-9);
    }

    #[test]
    fn center_point_is_fixed_under_any_rotation() {
        // Der Pivot selbst bleibt immer an Ort und Stelle -- Grundlage dafuer,
        // dass CAMERA_FOLLOW's "target landet auf Bildschirm-Mitte" bei
        // aktiver Rotation weiterhin stimmt.
        for deg in [15.0, 90.0, 180.0, 271.0, -40.0] {
            let (x, y) = rotate_point_around(100.0, 100.0, 100.0, 100.0, deg);
            assert!((x - 100.0).abs() < 1e-9, "deg={deg}");
            assert!((y - 100.0).abs() < 1e-9, "deg={deg}");
        }
    }

    #[test]
    fn ninety_degrees_matches_hand_calculation() {
        // Weltpunkt liegt vor der Rotation (nach Translate+Zoom) bei
        // Screen-(50,0) auf einem 200x200-Screen (Pivot (100,100)).
        // -90 Grad ist die w2s-Konvention fuer CAMERA_SET_ROTATION(90).
        let (x, y) = rotate_point_around(50.0, 0.0, 100.0, 100.0, -90.0);
        assert!((x - 0.0).abs() < 1e-6, "x={x}");
        assert!((y - 150.0).abs() < 1e-6, "y={y}");
    }

    #[test]
    fn hundred_eighty_degrees_is_point_reflection() {
        let (x, y) = rotate_point_around(0.0, 0.0, 100.0, 100.0, 180.0);
        assert!((x - 200.0).abs() < 1e-6, "x={x}");
        assert!((y - 200.0).abs() < 1e-6, "y={y}");
    }

    #[test]
    fn forward_and_inverse_round_trip() {
        // w2s dreht um -cam_rotation, s2w_*_rot um +cam_rotation -- muss sich
        // exakt aufheben (Grundvoraussetzung fuer korrektes Maus-Picking).
        let (cx, cy) = (100.0, 100.0);
        let (px, py) = (17.0, 233.0);
        for deg in [0.0, 30.0, 90.0, 145.0, 260.0] {
            let (sx, sy) = rotate_point_around(px, py, cx, cy, -deg);
            let (ux, uy) = rotate_point_around(sx, sy, cx, cy, deg);
            assert!((ux - px).abs() < 1e-6, "deg={deg} ux={ux}");
            assert!((uy - py).abs() < 1e-6, "deg={deg} uy={uy}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ecken_einzug, neun_rand, neun_spannen};

    #[test]
    fn neun_spannen_deckt_die_achse_luecken_und_ueberlappungsfrei_ab() {
        let (pos, len) = neun_spannen(10, 100, 12);
        // Jeder Abschnitt beginnt, wo der vorige endet ...
        assert_eq!(pos[0] + len[0], pos[1]);
        assert_eq!(pos[1] + len[1], pos[2]);
        // ... und zusammen ergeben sie genau die Gesamtlaenge.
        assert_eq!(len.iter().sum::<i32>(), 100);
        assert_eq!(pos[2] + len[2], 110);
        // Aussen fest, innen der Rest.
        assert_eq!(len[0], 12);
        assert_eq!(len[2], 12);
        assert_eq!(len[1], 76);
    }

    #[test]
    fn neun_rand_verhindert_ueberlappende_ecken() {
        // Passt bequem -> unveraendert.
        assert_eq!(neun_rand(48, 48, 200, 60, 12), 12);
        // Ziel schmaler als zwei Raender -> auf die halbe Zielbreite gestutzt.
        assert_eq!(neun_rand(48, 48, 20, 60, 12), 10);
        // Auch das Quellbild deckelt.
        assert_eq!(neun_rand(16, 48, 200, 60, 12), 8);
        // Kein negativer Rand.
        assert_eq!(neun_rand(48, 48, 200, 60, -5), 0);
    }

    #[test]
    fn neun_teile_bleiben_bei_gestutztem_rand_gueltig() {
        // Der Fall, in dem es frueher kaputtging: Widget kleiner als die
        // Skin-Raender. Mit dem gestutzten Rand darf KEIN Stueck eine
        // negative Groesse bekommen.
        let r = neun_rand(48, 48, 20, 14, 12);
        for (start, laenge) in [(0, 20), (0, 14)] {
            let (_, len) = neun_spannen(start, laenge, r);
            for l in len {
                assert!(l >= 0, "negatives Teilstueck bei Rand {}: {:?}", r, len);
            }
            assert_eq!(len.iter().sum::<i32>(), laenge);
        }
    }

    #[test]
    fn ecken_einzug_rundet_oben_und_unten_gleich() {
        let (r, h) = (8, 40);
        // Die oberste und die unterste Zeile muessen gleich stark eingezogen
        // sein -- sonst sitzt der Verlauf sichtbar schief in der Form.
        for k in 0..r {
            assert_eq!(
                ecken_einzug(r, h, k),
                ecken_einzug(r, h, h - 1 - k),
                "Zeile {} oben != unten", k
            );
        }
    }

    #[test]
    fn ecken_einzug_ist_in_der_mitte_null() {
        let (r, h) = (8, 40);
        for zeile in r..(h - r) {
            assert_eq!(ecken_einzug(r, h, zeile), 0, "Zeile {} unnoetig eingerueckt", zeile);
        }
    }

    #[test]
    fn ecken_einzug_waechst_zur_kante_hin_monoton() {
        let (r, h) = (10, 60);
        let mut vorher = i32::MAX;
        for zeile in 0..r {
            let e = ecken_einzug(r, h, zeile);
            assert!(e <= vorher, "Zeile {}: Einzug waechst wieder ({} > {})", zeile, e, vorher);
            assert!(e <= r, "Einzug groesser als der Radius");
            vorher = e;
        }
        // In der obersten Zeile ist der Einzug r - sqrt(r - 1/4) -- NICHT der
        // volle Radius: die Zeilenmitte liegt bei 0.5, dort ist der Kreis
        // schon ein Stueck breit. Fuer r = 10 sind das 7.
        let erwartet = (r as f32 - (r as f32 - 0.25).sqrt()).round() as i32;
        assert_eq!(ecken_einzug(r, h, 0), erwartet, "oberste Zeile folgt nicht dem Kreisbogen");
        // Am Ende der Rundung ist er praktisch null.
        assert!(ecken_einzug(r, h, r - 1) <= 1, "Rundung endet zu spaet");
    }

    #[test]
    fn ecken_einzug_ohne_radius_ist_immer_null() {
        for zeile in 0..10 {
            assert_eq!(ecken_einzug(0, 10, zeile), 0);
        }
    }
}

/// Die Formen fuer Fehlermeldungen.
pub const ZEIGER_LISTE: &str = "default/ibeam/crosshair/hand/resize_ew/resize_ns/resize_nwse/\
resize_nesw/resize_all/not_allowed/warten/arbeitet/hilfe/kopieren/stift/pipette, ein Name aus MOUSE_CURSOR_NEW";

/// Die Namen der Zeiger aus MOUSE_CURSOR_NEW -- hier, weil `zeiger_form`
/// auch ohne Graphics gefragt wird (GUI_SET_CURSOR).
static EIGENE_ZEIGER: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());

/// Einen GLFW-Zeiger aus RGBA-Punkten anlegen. raylib kennt nur die zehn
/// Standardformen; GLFW, das in raylib steckt, kann Bilder.
#[cfg(not(target_os = "emscripten"))]
fn glfw_zeiger_anlegen(px: &[u8], w: i32, h: i32, bx: i32, by: i32) -> Option<usize> {
    #[repr(C)]
    struct GlfwBild { breite: i32, hoehe: i32, punkte: *const u8 }
    unsafe extern "C" { fn glfwCreateCursor(bild: *const GlfwBild, x: i32, y: i32) -> *mut std::ffi::c_void; }
    let b = GlfwBild { breite: w, hoehe: h, punkte: px.as_ptr() };
    let c = unsafe { glfwCreateCursor(&b, bx, by) };
    if c.is_null() { None } else { Some(c as usize) }
}
#[cfg(not(target_os = "emscripten"))]
fn glfw_zeiger_setzen(c: usize) {
    unsafe extern "C" {
        fn glfwGetCurrentContext() -> *mut std::ffi::c_void;
        fn glfwSetCursor(fenster: *mut std::ffi::c_void, zeiger: *mut std::ffi::c_void);
    }
    unsafe {
        let f = glfwGetCurrentContext();
        if !f.is_null() { glfwSetCursor(f, c as *mut std::ffi::c_void); }
    }
}
#[cfg(target_os = "emscripten")]
fn glfw_zeiger_anlegen(_px: &[u8], _w: i32, _h: i32, _bx: i32, _by: i32) -> Option<usize> { None }
#[cfg(target_os = "emscripten")]
fn glfw_zeiger_setzen(_c: usize) {}

/// Name einer Zeigerform in ihrer Grundform (die Kurznamen und Gross/klein
/// eingeschlossen), None = unbekannt. EINE Liste fuer MOUSE_CURSOR und
/// GUI_SET_CURSOR.
pub fn zeiger_form(name: &str) -> Option<&'static str> {
    let klein = name.trim().to_ascii_lowercase();
    if let Some(&n) = EIGENE_ZEIGER.lock().ok().and_then(|l| l.iter().find(|n| **n == klein).copied()).as_ref() {
        return Some(n);
    }
    Some(match klein.as_str() {
        "warten" | "wait" => "warten",
        "arbeitet" | "progress" => "arbeitet",
        "hilfe" | "help" => "hilfe",
        "kopieren" | "copy" => "kopieren",
        "stift" | "pencil" => "stift",
        "pipette" | "picker" => "pipette",
        "default" | "arrow" => "default",
        "ibeam" | "text" => "ibeam",
        "crosshair" | "cross" => "crosshair",
        "hand" | "pointer" => "hand",
        "resize_ew" => "resize_ew",
        "resize_ns" => "resize_ns",
        "resize_nwse" => "resize_nwse",
        "resize_nesw" => "resize_nesw",
        "resize_all" | "move" => "resize_all",
        "not_allowed" | "no" => "not_allowed",
        _ => return None,
    })
}

/// Die Zeigerform englisch fuer die Getter (Regel 14): intern heissen die
/// selbst gezeichneten deutsch ("warten", "stift"), MOUSE_CURSOR_GET$ und
/// GUI_GET_CURSOR$ lieferten bis 2026.54 beides gemischt.
pub fn zeiger_englisch(n: &str) -> &str {
    match n {
        "warten" => "wait", "arbeitet" => "progress", "hilfe" => "help",
        "kopieren" => "copy", "stift" => "pencil", "pipette" => "picker",
        _ => n,
    }
}

/// Ein gestrichelter Zug fuer die PDF-Vorschau: Punkte, Strich und Luecke in
/// Bildpunkten; die Folge laeuft ueber die Ecken weiter wie im PDF.
#[cfg(feature = "pdf")]
fn vorschau_strichzug(img: &mut Image, punkte: &[(f64, f64)], strichel: (f64, f64), farbe: Color) {
    let (an, aus) = (strichel.0.max(1.0), strichel.1.max(1.0));
    // Der Rest des laufenden Stuecks wird mitgefuehrt, nicht aus einer Summe
    // zurueckgerechnet: deren Rundung liess Reste stehen, die `s` nicht mehr
    // bewegten, und die Schleife endete nie. Jetzt ist jede Runde die letzte
    // der Strecke oder beginnt ein neues Stueck von mindestens einem Punkt.
    let mut strich = true;
    let mut rest = an;
    for w in punkte.windows(2) {
        let (a, b) = (w[0], w[1]);
        let laenge = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        if laenge <= 0.0 { continue; }
        let mut s = 0.0;
        while s < laenge {
            let e = (s + rest).min(laenge);
            if strich {
                let p = |t: f64| (a.0 + (b.0 - a.0) * t / laenge, a.1 + (b.1 - a.1) * t / laenge);
                let (p1, p2) = (p(s), p(e));
                bild_linie(img, p1.0.round() as i32, p1.1.round() as i32, p2.0.round() as i32, p2.1.round() as i32, farbe);
            }
            if s + rest <= laenge {
                strich = !strich;
                rest = if strich { an } else { aus };
            } else {
                rest -= laenge - s;
            }
            s = e;
        }
    }
}

#[cfg(test)]
mod unschaerfe_tests {
    use super::kasten_unschaerfe;

    #[test]
    fn eine_kante_wird_weich_und_flaechen_bleiben() {
        // 20x1: links schwarz, rechts weiss.
        let mut px: Vec<u8> = (0..20).flat_map(|x| { let v = if x < 10 { 0 } else { 255 }; [v, v, v, 255] }).collect();
        kasten_unschaerfe(&mut px, 20, 1, 3);
        assert_eq!(px[0], 0, "weit links bleibt schwarz");
        assert_eq!(px[19 * 4], 255, "weit rechts bleibt weiss");
        assert!(px[9 * 4] > 60 && px[9 * 4] < 200, "an der Kante grau: {}", px[9 * 4]);
        assert_eq!(px[9 * 4 + 3], 255, "Deckkraft bleibt");
    }
}

/// Radius und Dicke eines Rings in raylibs (verhaeltnis, groesse).
pub fn torus_fuer_raylib(radius: f32, dicke: f32) -> (f32, f32) {
    let groesse = 2.0 * radius;
    ((dicke / 2.0 / radius).clamp(0.1, 1.0), groesse)
}

/// Reichweite und Dicke eines Kleeblattknotens in raylibs (verhaeltnis, groesse).
pub fn knoten_fuer_raylib(radius: f32, dicke: f32) -> (f32, f32) {
    let groesse = radius / 0.85;
    ((dicke / (0.2 * groesse)).clamp(0.5, 1.0), groesse)
}

/// Ein Bild in eine Datei schreiben -- EIN Weg fuer IMAGE_SAVE,
/// SAVESCREENSHOT, `DHRT_SCREENSHOT` und den Kontaktbogen. Die Endung
/// entscheidet ueber das Format; ob es geklappt hat, sagt nur die Datei
/// selbst (die Bindung wirft raylibs Erfolgs-Flag weg, `export_image` liefert
/// `()`), darum wird VOR dem Schreiben festgehalten, was vorher da war -- eine
/// stehengebliebene alte Datei gilt sonst als Erfolg. Bis 2026.54 schwieg
/// SAVESCREENSHOT bei fehlendem Ordner und bei `.gif` (Bericht 2, C6).
/// Die Bilder einer .ico aus einem IMAGE: 256 (oder kleiner, wenn das Bild
/// kleiner ist), 48, 32 und 16 Punkte, jedes quadratisch (ein nicht
/// quadratisches Bild mittig auf durchsichtigem Grund) und als PNG.
pub(crate) fn ico_bilder(img: &Image) -> Result<Vec<crate::programmsymbol::IcoBild>, String> {
    let (w, h) = (img.width.max(1), img.height.max(1));
    let groesste = w.max(h).min(256);
    let mut seiten = vec![groesste];
    seiten.extend([48, 32, 16].into_iter().filter(|s| *s < groesste));
    let mut bilder = Vec::new();
    for s in seiten {
        let mut k = img.clone();
        k.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        let (nw, nh) = if w >= h { (s, (h * s / w).max(1)) } else { ((w * s / h).max(1), s) };
        if (nw, nh) != (w, h) { k.resize(nw, nh); }
        if (nw, nh) != (s, s) { k.resize_canvas(s, s, (s - nw) / 2, (s - nh) / 2, Color::new(0, 0, 0, 0)); }
        let png = k.export_image_to_memory(".png").map_err(|e| std::format!("{}", e))?;
        bilder.push(crate::programmsymbol::IcoBild::aus_png(png).ok_or_else(|| "PNG fuer das Symbol ging nicht".to_string())?);
    }
    Ok(bilder)
}

/// Fuer `dhrt --export --symbol bild.png`: ein PNG (oder anderes Bild) in
/// die Groessen einer .ico.
pub(crate) fn symbol_aus_bild(bytes: &[u8], wo: &str) -> Result<Vec<crate::programmsymbol::IcoBild>, String> {
    let img = bild_dekodieren(bytes, "--symbol", Some(wo))?;
    ico_bilder(&img)
}

fn bild_schreiben(img: &Image, pfad: &str, befehl: &str) -> Result<(), String> {
    const ENDUNGEN: [&str; 5] = ["png", "bmp", "jpg", "tga", "ico"];
    let endung = std::path::Path::new(pfad).extension()
        .and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !ENDUNGEN.contains(&endung.as_str()) {
        return Err(std::format!(
            "{}: '{}' -- die Endung entscheidet ueber das Format, moeglich sind {}",
            befehl, pfad, ENDUNGEN.join(", ")));
    }
    let fehler = || std::format!(
        "{}: '{}' liess sich nicht schreiben (Verzeichnis vorhanden? schreibbar?)", befehl, pfad);
    // ICO: PNG-Bilder in den ueblichen Groessen (Bildzwilling, Befund 17:
    // das Programm baute die Datei selbst per BUFFER_*).
    if endung == "ico" {
        let ico = crate::programmsymbol::ico_bauen(&ico_bilder(img).map_err(|_| fehler())?);
        return std::fs::write(pfad, &ico).map_err(|_| fehler());
    }
    // PNG baut raylib im Speicher, geschrieben wird mit Rust: raylibs
    // `fopen` scheiterte unter Windows an Umlauten im Pfad (Bildzwilling,
    // Befund 6) -- und so meldet das Schreiben selbst, ob es ging.
    if endung == "png" {
        let mut kopie = img.clone();
        // ExportImageToMemory kennt nur die unkomprimierten 8-Bit-Formate
        // (ExportImage wandelte alles andere selbst in RGBA).
        use raylib::consts::PixelFormat as F;
        if !matches!(kopie.format(), F::PIXELFORMAT_UNCOMPRESSED_R8G8B8 | F::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8
                                    | F::PIXELFORMAT_UNCOMPRESSED_GRAYSCALE | F::PIXELFORMAT_UNCOMPRESSED_GRAY_ALPHA) {
            kopie.set_format(raylib::consts::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8);
        }
        let daten = kopie.export_image_to_memory(".png").map_err(|_| fehler())?;
        if daten.is_empty() { return Err(fehler()); }
        return std::fs::write(pfad, &daten).map_err(|_| fehler());
    }
    // BMP, JPG, TGA schreibt stb mit `fopen` -- ein Pfad mit Zeichen
    // ausserhalb von ASCII geht dort unter Windows nicht. Dann unter einem
    // ASCII-Namen im Zielordner schreiben (dorthin vorher wechseln) und
    // umbenennen.
    if !pfad.is_ascii() && cfg!(windows) {
        let ziel = std::path::absolute(pfad).map_err(|_| fehler())?;
        let ordner = ziel.parent().map(|p| p.to_path_buf()).ok_or_else(fehler)?;
        let zwischen = std::format!("dhrt_bild_{}.{}", std::process::id(), endung);
        let alt = std::env::current_dir().map_err(|_| fehler())?;
        std::env::set_current_dir(&ordner).map_err(|_| fehler())?;
        let _ = std::fs::remove_file(&zwischen);
        img.export_image(&zwischen);
        let geschrieben = std::fs::metadata(&zwischen).map(|m| m.len() > 0).unwrap_or(false);
        let umbenannt = geschrieben && std::fs::rename(&zwischen, &ziel).is_ok();
        if !umbenannt { let _ = std::fs::remove_file(&zwischen); }
        let _ = std::env::set_current_dir(&alt);
        return if umbenannt { Ok(()) } else { Err(fehler()) };
    }
    let vorher = std::fs::metadata(pfad).ok().map(|m| (m.len(), m.modified().ok()));
    img.export_image(pfad);
    match std::fs::metadata(pfad) {
        Ok(m) if m.len() > 0
            && Some((m.len(), m.modified().ok())) != vorher => Ok(()),
        _ => Err(std::format!(
            "{}: '{}' liess sich nicht schreiben (Verzeichnis vorhanden? schreibbar?)",
            befehl, pfad)),
    }
}
