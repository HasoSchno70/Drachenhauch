//! HEIC/HEIF (Fotos von iPhone und manchen Android-Geraeten) ueber das, was
//! das System mitbringt -- dhrt bringt keinen eigenen Decoder mit: libheif/
//! libde265 sind C-Code unter LGPL, und HEVC ist patentbelastet.
//!
//! * Windows: WIC (mit den Store-Erweiterungen "HEIF-Bilderweiterungen" und
//!   "HEVC-Videoerweiterungen", auf vielen Rechnern vorinstalliert).
//! * macOS: ImageIO, immer dabei.
//! * Linux: libheif aus dem System, zur Laufzeit geladen (`libheif.so.1`,
//!   fuer HEVC mit `libheif-plugin-libde265`). Gelinkt wird nichts: ohne die
//!   Bibliothek startet dhrt wie immer, nur HEIC sagt, was fehlt.
//!
//! Alle drei liefern das Bild AUFRECHT: bei HEIF gilt die Drehung im
//! Container (`irot`/`imir`), die EXIF-Ausrichtung ist dort nur Auskunft
//! (graphics.rs dreht HEIC darum nicht noch einmal nach EXIF). Gemessen fuer
//! WIC am 2026-12-10, libheif tut es per Vorgabe, ImageIO ueber
//! `kCGImageSourceCreateThumbnailWithTransform`.
//!
//! Ohne Fenster: liefert RGBA-Punkte, aus denen graphics.rs ein IMAGE macht
//! -- und laesst sich darum auch in der CI ohne Grafik pruefen.
#![cfg_attr(not(feature = "graphics"), allow(dead_code))]

/// Ein Bild als RGBA: Punkte Zeile fuer Zeile, Breite, Hoehe.
pub(crate) type Rgba = (Vec<u8>, u32, u32);

/// Bilder ueber dieser Punktzahl lehnen die Leser ab (ein kaputter Kopf
/// verspricht sonst Gigabytes).
pub(crate) const MAX_PUNKTE: u64 = 1 << 28;

fn groesse_pruefen(w: u64, h: u64, fn_: &str) -> Result<(), String> {
    if w == 0 || h == 0 || w * h > MAX_PUNKTE {
        return Err(format!("{}: HEIC mit {}x{} Punkten geht nicht", fn_, w, h));
    }
    Ok(())
}

/// HEIC ueber WIC. Der Decoder gehoert zur Store-Erweiterung "HEIF-
/// Bilderweiterungen", das Bild darin dekodiert die "HEVC-
/// Videoerweiterungen"; fehlt eine, scheitert ein anderer Schritt.
#[cfg(windows)]
pub(crate) fn lesen(b: &[u8], fn_: &str) -> Result<Rgba, String> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    let fehlt = |e: windows::core::Error| format!(
        "{}: HEIC/HEIF liest Windows erst mit den Erweiterungen 'HEIF-Bilderweiterungen' und 'HEVC-Videoerweiterungen' aus dem Microsoft Store ({}) -- oder das Bild vorher als JPG speichern (Kamera-Einstellung 'Maximal kompatibel'); IMAGE_EXIF$ liest das Aufnahmedatum trotzdem",
        fn_, format!("0x{:08X}", e.code().0 as u32));
    unsafe {
        // Wie rechtschreibung.rs: STA, damit OLE (Ablage, Ziehen) danach
        // noch geht; war COM schon an, ist die Antwort egal.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(fehlt)?;
        let s = f.CreateStream().map_err(fehlt)?;
        s.InitializeFromMemory(b).map_err(fehlt)?;
        let dec = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).map_err(fehlt)?;
        let bild = dec.GetFrame(0).map_err(fehlt)?;
        let (mut w, mut h) = (0u32, 0u32);
        bild.GetSize(&mut w, &mut h).map_err(fehlt)?;
        groesse_pruefen(w as u64, h as u64, fn_)?;
        let conv = f.CreateFormatConverter().map_err(fehlt)?;
        conv.Initialize(&bild, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).map_err(fehlt)?;
        let mut px = vec![0u8; (w as usize) * (h as usize) * 4];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px).map_err(fehlt)?;
        Ok((px, w, h))
    }
}

/// HEIC ueber libheif aus dem System, zur Laufzeit geladen.
#[cfg(target_os = "linux")]
pub(crate) fn lesen(b: &[u8], fn_: &str) -> Result<Rgba, String> {
    linux::lesen(b, fn_)
}

#[cfg(target_os = "linux")]
mod linux {
    use super::Rgba;
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::sync::OnceLock;

    /// `struct heif_error` -- kommt als Wert zurueck.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct HeifError { code: c_int, subcode: c_int, message: *const c_char }

    // Aus heif.h (libheif 1.x, unveraendert seit 1.0).
    const COLORSPACE_RGB: c_int = 1;
    const CHROMA_INTERLEAVED_RGBA: c_int = 11;
    const CHANNEL_INTERLEAVED: c_int = 10;
    // heif_error_Unsupported_feature, _Decoder_plugin_error, _Plugin_loading_error
    const OHNE_DECODER: [c_int; 3] = [4, 7, 11];

    type Ptr = *mut c_void;
    struct Lib {
        init: Option<unsafe extern "C" fn(Ptr) -> HeifError>,
        ctx_alloc: unsafe extern "C" fn() -> Ptr,
        ctx_free: unsafe extern "C" fn(Ptr),
        ctx_lesen: unsafe extern "C" fn(Ptr, *const c_void, usize, *const c_void) -> HeifError,
        primaer: unsafe extern "C" fn(Ptr, *mut Ptr) -> HeifError,
        handle_frei: unsafe extern "C" fn(Ptr),
        dekodieren: unsafe extern "C" fn(Ptr, *mut Ptr, c_int, c_int, *const c_void) -> HeifError,
        breite: unsafe extern "C" fn(Ptr, c_int) -> c_int,
        hoehe: unsafe extern "C" fn(Ptr, c_int) -> c_int,
        ebene: unsafe extern "C" fn(Ptr, c_int, *mut c_int) -> *const u8,
        bild_frei: unsafe extern "C" fn(Ptr),
    }

    unsafe fn symbol<T: Copy>(h: Ptr, name: &CStr) -> Option<T> {
        let p = libc::dlsym(h, name.as_ptr());
        if p.is_null() { None } else { Some(std::mem::transmute_copy::<Ptr, T>(&p)) }
    }

    fn laden() -> Result<Lib, String> {
        unsafe {
            let mut h: Ptr = std::ptr::null_mut();
            for name in [c"libheif.so.1", c"libheif.so"] {
                h = libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
                if !h.is_null() { break; }
            }
            if h.is_null() { return Err("libheif.so.1 nicht gefunden".into()); }
            macro_rules! s { ($n:expr) => { symbol(h, $n).ok_or_else(|| format!("libheif ohne {}", $n.to_string_lossy()))? } }
            let lib = Lib {
                init: symbol(h, c"heif_init"),
                ctx_alloc: s!(c"heif_context_alloc"),
                ctx_free: s!(c"heif_context_free"),
                ctx_lesen: s!(c"heif_context_read_from_memory_without_copy"),
                primaer: s!(c"heif_context_get_primary_image_handle"),
                handle_frei: s!(c"heif_image_handle_release"),
                dekodieren: s!(c"heif_decode_image"),
                breite: s!(c"heif_image_get_width"),
                hoehe: s!(c"heif_image_get_height"),
                ebene: s!(c"heif_image_get_plane_readonly"),
                bild_frei: s!(c"heif_image_release"),
            };
            // Seit 1.14 laedt heif_init die Decoder-Plugins (libde265).
            if let Some(init) = lib.init { let _ = init(std::ptr::null_mut()); }
            Ok(lib)
        }
    }

    static LIB: OnceLock<Result<Lib, String>> = OnceLock::new();

    /// Gibt die Objekte von libheif frei, wie der Weg auch endet.
    struct Aufraeumen<'a> { lib: &'a Lib, ctx: Ptr, handle: Ptr, bild: Ptr }
    impl Drop for Aufraeumen<'_> {
        fn drop(&mut self) {
            unsafe {
                if !self.bild.is_null() { (self.lib.bild_frei)(self.bild); }
                if !self.handle.is_null() { (self.lib.handle_frei)(self.handle); }
                if !self.ctx.is_null() { (self.lib.ctx_free)(self.ctx); }
            }
        }
    }

    pub(super) fn lesen(b: &[u8], fn_: &str) -> Result<Rgba, String> {
        let lib = LIB.get_or_init(laden).as_ref().map_err(|e| format!(
            "{}: HEIC/HEIF liest Drachenhauch unter Linux mit libheif aus dem System ({}) -- installieren mit 'sudo apt install libheif1 libheif-plugin-libde265' (Fedora: libheif) oder das Bild vorher als JPG speichern; IMAGE_EXIF$ liest das Aufnahmedatum trotzdem",
            fn_, e))?;
        let pruefen = |e: HeifError| -> Result<(), String> {
            if e.code == 0 { return Ok(()); }
            let text = if e.message.is_null() { String::new() } else { unsafe { CStr::from_ptr(e.message) }.to_string_lossy().into_owned() };
            let hinweis = if OHNE_DECODER.contains(&e.code) {
                " -- fuer HEVC braucht libheif das Plugin libde265 ('sudo apt install libheif-plugin-libde265')"
            } else { "" };
            Err(format!("{}: HEIC liess sich nicht lesen ({}){}", fn_, text, hinweis))
        };
        unsafe {
            let mut a = Aufraeumen { lib, ctx: (lib.ctx_alloc)(), handle: std::ptr::null_mut(), bild: std::ptr::null_mut() };
            if a.ctx.is_null() { return Err(format!("{}: libheif hat keinen Speicher", fn_)); }
            pruefen((lib.ctx_lesen)(a.ctx, b.as_ptr() as *const c_void, b.len(), std::ptr::null()))?;
            pruefen((lib.primaer)(a.ctx, &mut a.handle))?;
            // Ohne Optionen wendet libheif irot/imir/clap an -- das Bild
            // kommt aufrecht.
            pruefen((lib.dekodieren)(a.handle, &mut a.bild, COLORSPACE_RGB, CHROMA_INTERLEAVED_RGBA, std::ptr::null()))?;
            let w = (lib.breite)(a.bild, CHANNEL_INTERLEAVED);
            let h = (lib.hoehe)(a.bild, CHANNEL_INTERLEAVED);
            if w <= 0 || h <= 0 { return Err(format!("{}: HEIC ohne Punkte", fn_)); }
            super::groesse_pruefen(w as u64, h as u64, fn_)?;
            let mut stride: c_int = 0;
            let p = (lib.ebene)(a.bild, CHANNEL_INTERLEAVED, &mut stride);
            let zeile = w as usize * 4;
            if p.is_null() || (stride as usize) < zeile { return Err(format!("{}: HEIC ohne lesbare Punkte", fn_)); }
            let mut px = Vec::with_capacity(zeile * h as usize);
            for y in 0..h as usize {
                px.extend_from_slice(std::slice::from_raw_parts(p.add(y * stride as usize), zeile));
            }
            Ok((px, w as u32, h as u32))
        }
    }
}

/// HEIC ueber ImageIO. `CreateThumbnailAtIndex` statt `CreateImageAtIndex`,
/// weil nur dort `WithTransform` die Ausrichtung anwendet; mit
/// `FromImageAlways` und der vollen Groesse ist es das ganze Bild, nicht das
/// eingebettete Vorschaubild.
#[cfg(target_os = "macos")]
pub(crate) fn lesen(b: &[u8], fn_: &str) -> Result<Rgba, String> {
    use std::ffi::c_void;
    type Cf = *const c_void;
    #[repr(C)] struct Punkt { x: f64, y: f64 }
    #[repr(C)] struct Groesse { w: f64, h: f64 }
    #[repr(C)] struct Rechteck { o: Punkt, s: Groesse }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFBooleanTrue: Cf;
        static kCFTypeDictionaryKeyCallBacks: [u8; 0];
        static kCFTypeDictionaryValueCallBacks: [u8; 0];
        fn CFDataCreate(alloc: Cf, bytes: *const u8, len: isize) -> Cf;
        fn CFDictionaryCreate(alloc: Cf, keys: *const Cf, values: *const Cf, n: isize, kcb: *const c_void, vcb: *const c_void) -> Cf;
        fn CFDictionaryGetValue(d: Cf, k: Cf) -> Cf;
        fn CFNumberCreate(alloc: Cf, typ: isize, wert: *const c_void) -> Cf;
        fn CFNumberGetValue(n: Cf, typ: isize, wert: *mut c_void) -> u8;
        fn CFRelease(o: Cf);
    }
    #[link(name = "ImageIO", kind = "framework")]
    extern "C" {
        static kCGImageSourceCreateThumbnailFromImageAlways: Cf;
        static kCGImageSourceCreateThumbnailWithTransform: Cf;
        static kCGImageSourceThumbnailMaxPixelSize: Cf;
        static kCGImagePropertyPixelWidth: Cf;
        static kCGImagePropertyPixelHeight: Cf;
        fn CGImageSourceCreateWithData(data: Cf, opts: Cf) -> Cf;
        fn CGImageSourceCopyPropertiesAtIndex(src: Cf, i: usize, opts: Cf) -> Cf;
        fn CGImageSourceCreateThumbnailAtIndex(src: Cf, i: usize, opts: Cf) -> Cf;
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        static kCGColorSpaceSRGB: Cf;
        fn CGColorSpaceCreateWithName(name: Cf) -> Cf;
        fn CGImageGetWidth(img: Cf) -> usize;
        fn CGImageGetHeight(img: Cf) -> usize;
        fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, cs: Cf, info: u32) -> Cf;
        fn CGContextDrawImage(ctx: Cf, r: Rechteck, img: Cf);
    }
    const SINT64: isize = 4;              // kCFNumberSInt64Type
    const RGBA_VORMULTIPLIZIERT: u32 = 1; // kCGImageAlphaPremultipliedLast
    const BYTES_GROSS: u32 = 4 << 12;     // kCGBitmapByteOrder32Big: R G B A im Speicher

    /// Gibt CF-Objekte frei, wie der Weg auch endet.
    struct Frei(Vec<Cf>);
    impl Drop for Frei {
        fn drop(&mut self) { for o in self.0.drain(..).rev() { if !o.is_null() { unsafe { CFRelease(o) } } } }
    }
    let kaputt = || format!("{}: HEIC liess sich nicht lesen (ImageIO kennt das Bild nicht)", fn_);
    unsafe {
        let mut frei = Frei(Vec::new());
        let daten = CFDataCreate(std::ptr::null(), b.as_ptr(), b.len() as isize);
        frei.0.push(daten);
        let quelle = CGImageSourceCreateWithData(daten, std::ptr::null());
        if quelle.is_null() { return Err(kaputt()); }
        frei.0.push(quelle);
        let eig = CGImageSourceCopyPropertiesAtIndex(quelle, 0, std::ptr::null());
        if eig.is_null() { return Err(kaputt()); }
        frei.0.push(eig);
        let zahl = |k: Cf| -> i64 {
            let n = CFDictionaryGetValue(eig, k);
            let mut v: i64 = 0;
            if !n.is_null() { CFNumberGetValue(n, SINT64, &mut v as *mut i64 as *mut c_void); }
            v
        };
        let (pw, ph) = (zahl(kCGImagePropertyPixelWidth), zahl(kCGImagePropertyPixelHeight));
        groesse_pruefen(pw.max(0) as u64, ph.max(0) as u64, fn_)?;
        let groesste: i64 = pw.max(ph);
        let n = CFNumberCreate(std::ptr::null(), SINT64, &groesste as *const i64 as *const c_void);
        frei.0.push(n);
        let schluessel = [kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize];
        let werte = [kCFBooleanTrue, kCFBooleanTrue, n];
        let opts = CFDictionaryCreate(std::ptr::null(), schluessel.as_ptr(), werte.as_ptr(), 3,
            std::ptr::addr_of!(kCFTypeDictionaryKeyCallBacks) as *const c_void,
            std::ptr::addr_of!(kCFTypeDictionaryValueCallBacks) as *const c_void);
        frei.0.push(opts);
        let bild = CGImageSourceCreateThumbnailAtIndex(quelle, 0, opts);
        if bild.is_null() { return Err(kaputt()); }
        frei.0.push(bild);
        let (w, h) = (CGImageGetWidth(bild), CGImageGetHeight(bild));
        groesse_pruefen(w as u64, h as u64, fn_)?;
        let raum = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        frei.0.push(raum);
        let mut px = vec![0u8; w * h * 4];
        let ctx = CGBitmapContextCreate(px.as_mut_ptr() as *mut c_void, w, h, 8, w * 4, raum, RGBA_VORMULTIPLIZIERT | BYTES_GROSS);
        if ctx.is_null() { return Err(kaputt()); }
        frei.0.push(ctx);
        CGContextDrawImage(ctx, Rechteck { o: Punkt { x: 0.0, y: 0.0 }, s: Groesse { w: w as f64, h: h as f64 } }, bild);
        drop(frei);
        // Zurueck von vormultipliziert (ein HEIC ist fast immer deckend).
        for p in px.chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut p[..3] { *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8; }
            }
        }
        Ok((px, w as u32, h as u32))
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub(crate) fn lesen(_b: &[u8], fn_: &str) -> Result<Rgba, String> {
    Err(format!(
        "{}: HEIC/HEIF liest Drachenhauch nur unter Windows, macOS und Linux -- das Bild vorher als JPG speichern (Kamera-Einstellung 'Maximal kompatibel'); IMAGE_EXIF$ liest das Aufnahmedatum trotzdem",
        fn_))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 64x32 quer gespeichert (links rot, rechts oben gruen, rechts unten
    /// blau), `irot` 270 Grad -- von WIC geschrieben -- und dazu ein
    /// `free`-Kasten mit EXIF-Ausrichtung 6 wie bei einem iPhone. Aufrecht
    /// ist es 32x64: oben rot, unten links blau, unten rechts gruen.
    const IROT: &[u8] = include_bytes!("../testdaten/irot.heic");

    fn farbe(px: &[u8], w: u32, x: u32, y: u32) -> char {
        let i = ((y * w + x) * 4) as usize;
        let (r, g, b) = (px[i], px[i + 1], px[i + 2]);
        if r > 150 && g < 100 && b < 100 { 'R' } else if g > 150 && r < 100 && b < 100 { 'G' }
        else if b > 150 && r < 100 && g < 100 { 'B' } else { '?' }
    }

    #[test]
    fn liest_ein_heic_aufrecht_nach_seinem_container() {
        match lesen(IROT, "LOADIMAGE") {
            Ok((px, w, h)) => {
                assert_eq!((w, h), (32, 64), "nicht nach irot gedreht");
                assert_eq!(px.len(), (w * h * 4) as usize);
                let ecken: String = [(3, 3), (w - 4, 3), (3, h - 4), (w - 4, h - 4)]
                    .iter().map(|&(x, y)| farbe(&px, w, x, y)).collect();
                assert_eq!(ecken, "RRBG");
            }
            // macOS hat ImageIO immer; die CI unter Linux setzt DH_TEST_HEIC,
            // nachdem sie libheif installiert hat. Windows ohne die
            // Store-Erweiterungen (CI) kann es nicht.
            Err(e) => {
                let pflicht = cfg!(target_os = "macos") || crate::umgebung::var_os("DH_TEST_HEIC").is_some();
                assert!(!pflicht, "{}", e);
                assert!(e.contains("HEIC"), "{}", e);
                eprintln!("HEIC uebersprungen: {}", e);
            }
        }
    }

    #[test]
    fn kaputtes_heic_ist_ein_fehler_mit_dem_befehl() {
        let mut b = IROT.to_vec();
        b.truncate(60);
        let e = lesen(&b, "LOADIMAGE").unwrap_err();
        assert!(e.starts_with("LOADIMAGE: HEIC"), "{}", e);
    }
}
