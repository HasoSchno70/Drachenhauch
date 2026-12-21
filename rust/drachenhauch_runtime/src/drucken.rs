//! Drucken und Oeffnen -- Wege A und C aus `docs/intern/entwurf-drucken.md`.
//!
//! **Weg A:** `OPENDOC(pfad$)` oeffnet eine lokale Datei (oder einen Ordner) mit ihrem
//! Standardprogramm -- das Gegenstueck zu `OPENURL`, das absichtlich nur
//! http/https darf. Begrenzt auf Dokument-Endungen, damit aus dem Befehl kein
//! Programmstarter wird (`OPENDOC("boese.exe")` ist ein Fehler, kein Start).
//!
//! **Weg C:** Das pdf-Modul zeichnet seine Seiten selbst (Text, Linien,
//! Rechtecke in Millimetern) und zeichnet sie seit dem Entwurf AUF
//! (`pdf::Op`). Dieselbe Seite geht damit auf drei Ziele: die PDF-Datei
//! (`PDF_SAVE`, wie immer), den Drucker (`PDF_PRINT`) und eine Vorschau als
//! Bild (`PDF_PREVIEW`, in graphics.rs). Es gibt kein raylib fuers Papier --
//! der Renderer ist das Betriebssystem:
//!
//! - **Windows:** GDI ueber das `windows`-Crate (das ohnehin im Baum liegt):
//!   `CreateDC` auf den Drucker, `StartDoc`/`StartPage`, Text, Linien und
//!   Rechtecke; der Treiber rastert. Text steht in DERSELBEN Schrift und an
//!   denselben Stellen wie im PDF (`Druckschrift`): ist genau diese Schrift
//!   in Windows installiert, geht er als Text an den Treiber, sonst als
//!   gefuellte Umrisse. Bis 2026.62 druckte GDI stattdessen Arial, Times New
//!   Roman oder Courier New -- eine geladene Georgia kam als Arial heraus.
//!   Millimeter werden ueber `GetDeviceCaps` in
//!   Geraeteeinheiten gerechnet, der nicht druckbare Rand (`PHYSICALOFFSET`)
//!   abgezogen -- unsere Masse gelten ab Papierkante, GDIs ab dem druckbaren
//!   Bereich. Eine `zieldatei` geht als `DOCINFO.lpszOutput` mit: "Microsoft
//!   Print to PDF" fragt dann NICHT nach, und genau so schickt der Test eine
//!   Rechnung durch einen echten Treiber und liest sie mit PyMuPDF zurueck.
//! - **macOS/Linux:** die PDF geht an CUPS (`lp`), das PDF versteht. Eine
//!   `zieldatei` ist dort die PDF selbst -- so laeuft derselbe Aufruf ueberall.
//!
//! Was hier NICHT ist: ein Renderer fuer fremde PDFs und ein nachgebauter
//! Druckdialog. Beides waere der Anfang von Weg D.

#[cfg(feature = "pdf")]
use crate::pdf::Dokument;
// Die Zeichenbefehle setzt nur der GDI-Weg einzeln um; CUPS bekommt die PDF.
#[cfg(all(feature = "pdf", windows))]
use crate::pdf::Op;

/// Endungen, die `OPENDOC` oeffnet -- Dokumente und Bilder, nichts, was laeuft.
const OEFFENBAR: &[&str] = &[
    "pdf", "png", "jpg", "jpeg", "gif", "bmp", "webp", "svg",
    "txt", "md", "csv", "json", "xml", "ini", "log", "html", "htm",
    "xlsx", "docx", "odt", "ods", "rtf", "wav", "mp3", "ogg", "mp4", "zip", "dh",
];

/// OPENDOC: eine lokale Datei mit dem Standardprogramm oeffnen, einen Ordner
/// in der Dateiverwaltung.
pub fn oeffnen(pfad: &str) -> Result<(), String> {
    let voll = pruefen(pfad)?;
    // `dhrt test` soll dem, der daneben arbeitet, keine Fenster aufmachen.
    if crate::umgebung::schalter("DHRT_NO_INPUT") { return Ok(()); }
    plattform::oeffnen("OPENDOC", voll.as_os_str())
}

/// OPENURL: eine Adresse im Standardbrowser oeffnen (Anleitung, Seite des
/// Spiels). EIN Weg fuer jeden Bau, mit und ohne Grafik: bis 2026.62 ging er
/// im vollen Bau ueber raylib und oeffnete auch unter DHRT_NO_INPUT, ohne
/// Grafik ueber `oeffnen` -- und scheiterte dort an jeder Adresse ("gibt es
/// nicht"), weil `pruefen` eine Datei sucht.
pub fn adresse_oeffnen(adresse: &str) -> Result<(), String> {
    let ziel = adresse_pruefen(adresse)?;
    if crate::umgebung::schalter("DHRT_NO_INPUT") { return Ok(()); }
    // Im Browser gibt es kein Programm zu starten, dort macht raylib den Tab auf.
    #[cfg(all(target_os = "emscripten", feature = "graphics"))]
    { raylib::misc::open_url(ziel); Ok(()) }
    #[cfg(not(all(target_os = "emscripten", feature = "graphics")))]
    plattform::oeffnen("OPENURL", std::ffi::OsStr::new(ziel))
}

/// Darf OPENURL das oeffnen? Absichtlich nur http/https: das System startet
/// zu jedem Schema, was dafuer angemeldet ist -- ein `file:`- oder gar
/// Programm-Schema waere ein Weg, aus einem harmlos wirkenden DH-Programm
/// heraus Beliebiges zu starten.
fn adresse_pruefen(adresse: &str) -> Result<&str, String> {
    let ziel = adresse.trim();
    let low = ziel.to_ascii_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) {
        return Err(format!("OPENURL: nur http:// und https:// erlaubt (bekam '{}')", adresse));
    }
    Ok(ziel)
}

/// Darf OPENDOC das oeffnen? Der volle Pfad, wie ihn das System bekommt.
fn pruefen(pfad: &str) -> Result<std::path::PathBuf, String> {
    let p = std::path::Path::new(pfad);
    if p.is_dir() {
        // Ein macOS-Programm ist ein Ordner -- `open` startete es.
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) || p.join("Contents/Info.plist").exists() {
            return Err(format!("OPENDOC: '{}' ist ein Programm. Fuer Programme gibt es SHELL, mit Absicht getrennt.", pfad));
        }
        let voll = std::fs::canonicalize(p).map_err(|e| format!("OPENDOC: {}: {}", pfad, e))?;
        // Mit Trenner am Ende meint der Pfad unter Windows sicher den Ordner,
        // nie ein gleichnamiges `name.exe` daneben.
        return Ok(crate::strip_extended_prefix(voll).join(""));
    }
    if !p.is_file() {
        return Err(format!("OPENDOC: '{}' gibt es nicht", pfad));
    }
    let endung = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !OEFFENBAR.contains(&endung.as_str()) {
        return Err(format!(
            "OPENDOC: '.{}' wird nicht geoeffnet -- erlaubt sind Dokumente und Bilder ({}). \
             Fuer Programme gibt es SHELL, mit Absicht getrennt.", endung, OEFFENBAR.join(", ")));
    }
    std::fs::canonicalize(p).map_err(|e| format!("OPENDOC: {}: {}", pfad, e))
}

/// PRINTERS(): die Namen der Drucker, wie das System sie kennt.
pub fn drucker_liste() -> Result<Vec<String>, String> { plattform::drucker_liste() }

/// PRINTER_DEFAULT$(): der Standarddrucker, "" wenn es keinen gibt.
pub fn standard_drucker() -> Result<String, String> { plattform::standard_drucker() }

/// PDF_PRINT: das Dokument drucken. `drucker` leer = Standarddrucker;
/// `zieldatei` fuer Drucker, die in eine Datei schreiben.
#[cfg(feature = "pdf")]
pub fn drucken(doc: &Dokument, drucker: &str, kopien: i64, zieldatei: &str) -> Result<(), String> {
    if !(1..=99).contains(&kopien) {
        return Err(format!("PDF_PRINT: Kopien 1..99, nicht {}", kopien));
    }
    let drucker = if drucker.trim().is_empty() { standard_drucker()? } else { drucker.to_string() };
    if drucker.is_empty() {
        return Err("PDF_PRINT: kein Drucker -- es gibt keinen Standarddrucker, und keiner wurde genannt (PRINTERS() zeigt, was da ist)".into());
    }
    plattform::drucken(doc, &drucker, kopien as u32, zieldatei)
}

// ================================================================ Windows: GDI + winspool
#[cfg(windows)]
#[cfg_attr(not(feature = "pdf"), allow(unused_imports))]
mod plattform {
    use super::*;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{COLORREF, POINT, RECT};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Graphics::Printing::*;
    use windows::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

    /// `ziel` ist ein Pfad oder eine Adresse, `befehl` steht in der Meldung.
    pub fn oeffnen(befehl: &str, ziel: &std::ffi::OsStr) -> Result<(), String> {
        let p = wide(&ziel.to_string_lossy());
        let verb = wide("open");
        let h = unsafe { ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(p.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
        // Rueckgaben <= 32 sind Fehlercodes -- so steht es in der Win32-Doku.
        if (h.0 as isize) <= 32 {
            return Err(format!("{}: Windows konnte '{}' nicht oeffnen (Code {})", befehl, ziel.to_string_lossy(), h.0 as isize));
        }
        Ok(())
    }

    pub fn standard_drucker() -> Result<String, String> {
        let mut len: u32 = 0;
        unsafe { let _ = GetDefaultPrinterW(None, &mut len); }
        if len == 0 { return Ok(String::new()); }
        let mut puffer = vec![0u16; len as usize];
        let ok = unsafe { GetDefaultPrinterW(Some(windows::core::PWSTR(puffer.as_mut_ptr())), &mut len) };
        if !ok.as_bool() { return Ok(String::new()); }
        Ok(String::from_utf16_lossy(&puffer[..(len as usize).saturating_sub(1)]))
    }

    pub fn drucker_liste() -> Result<Vec<String>, String> {
        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let (mut noetig, mut anzahl) = (0u32, 0u32);
        unsafe { let _ = EnumPrintersW(flags, PCWSTR::null(), 4, None, &mut noetig, &mut anzahl); }
        if noetig == 0 { return Ok(Vec::new()); }
        let mut puffer = vec![0u8; noetig as usize];
        let ok = unsafe { EnumPrintersW(flags, PCWSTR::null(), 4, Some(&mut puffer), &mut noetig, &mut anzahl) };
        if ok.is_err() { return Err("PRINTERS: Windows liefert die Druckerliste nicht".into()); }
        let infos = puffer.as_ptr() as *const PRINTER_INFO_4W;
        let mut namen = Vec::new();
        for i in 0..anzahl as usize {
            let info = unsafe { &*infos.add(i) };
            if info.pPrinterName.is_null() { continue; }
            namen.push(unsafe { info.pPrinterName.to_string() }.unwrap_or_default());
        }
        Ok(namen)
    }

    #[cfg(feature = "pdf")]
    /// Ein Stift: durchgezogen oder (PDF_DASH) gestrichelt -- dann ein
    /// geometrischer Stift mit eigener Strichfolge in Geraetepunkten.
    unsafe fn stift_neu(dick: i32, c: COLORREF, strichel: (u32, u32)) -> HPEN {
        if strichel.0 == 0 { return CreatePen(PS_SOLID, dick, c); }
        let pinsel = LOGBRUSH { lbStyle: BS_SOLID, lbColor: c, lbHatch: 0 };
        let folge = [strichel.0, strichel.1];
        ExtCreatePen(PEN_STYLE(PS_GEOMETRIC.0 | PS_USERSTYLE.0 | PS_ENDCAP_FLAT.0), dick as u32, &pinsel, Some(&folge))
    }

    #[cfg(feature = "pdf")]
    /// Eine Form als Flaeche (Pinsel, kein Stift) oder als Umriss (Stift,
    /// leerer Pinsel) -- Kreis und Vieleck teilen sich das.
    unsafe fn form_zeichnen(hdc: HDC, fuellen: bool, dick: i32, c: COLORREF, leer: HGDIOBJ, strichel: (u32, u32), f: impl FnOnce(HDC)) {
        if fuellen {
            let pinsel = CreateSolidBrush(c);
            let stift = GetStockObject(NULL_PEN);
            let alt_b = SelectObject(hdc, pinsel.into());
            let alt_s = SelectObject(hdc, stift);
            f(hdc);
            SelectObject(hdc, alt_s);
            SelectObject(hdc, alt_b);
            let _ = DeleteObject(pinsel.into());
        } else {
            let stift = stift_neu(dick, c, strichel);
            let alt_s = SelectObject(hdc, stift.into());
            let alt_b = SelectObject(hdc, leer);
            f(hdc);
            SelectObject(hdc, alt_b);
            SelectObject(hdc, alt_s);
            let _ = DeleteObject(stift.into());
        }
    }

    #[cfg_attr(not(feature = "pdf"), allow(dead_code))]
    fn farbe(f: (f64, f64, f64)) -> COLORREF {
        let k = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
        COLORREF(k(f.0) | (k(f.1) << 8) | (k(f.2) << 16))
    }

    #[cfg(feature = "pdf")]
    pub fn drucken(doc: &Dokument, drucker: &str, kopien: u32, zieldatei: &str) -> Result<(), String> {
        let name = wide(drucker);
        let hdc = unsafe { CreateDCW(PCWSTR::null(), PCWSTR(name.as_ptr()), PCWSTR::null(), None) };
        if hdc.is_invalid() {
            return Err(format!("PDF_PRINT: Drucker '{}' laesst sich nicht oeffnen (PRINTERS() zeigt die Namen)", drucker));
        }
        let ergebnis = unsafe { seiten_drucken(hdc, doc, kopien, zieldatei) };
        unsafe { let _ = DeleteDC(hdc); }
        ergebnis
    }

    /// Eine Schrift des Dokuments auf dem Drucker.
    #[cfg(feature = "pdf")]
    struct Druckschrift<'a> {
        face: rustybuzz::Face<'a>,
        /// (Familie, Staerke, kursiv), wenn Windows genau diese Datei kennt.
        /// Sonst wird gezeichnet: eine Schrift nur fuer diesen Prozess
        /// (`AddFontMemResourceEx`) kennt der Dienst nicht, der den Auftrag
        /// spaeter an den Treiber gibt -- er naehme still eine andere.
        installiert: Option<(Vec<u16>, i32, bool)>,
    }

    /// Kennt Windows genau diese Schrift? Gefragt wird mit ihrem eigenen Namen,
    /// verglichen die Tabelle `head` -- darin steht eine Pruefsumme der ganzen
    /// Datei. Gleicher Name genuegt nicht: GDI antwortet auf jeden Namen, im
    /// Zweifel mit Arial.
    #[cfg(feature = "pdf")]
    unsafe fn installiert(hdc: HDC, face: &rustybuzz::Face) -> Option<(Vec<u16>, i32, bool)> {
        use rustybuzz::ttf_parser::{name_id, Tag};
        let kopf = face.raw_face().table(Tag::from_bytes(b"head"))?;
        let (staerke, kursiv) = (face.weight().to_number() as i32, face.is_italic());
        for n in face.names().into_iter().filter(|n| n.name_id == name_id::FAMILY && n.is_unicode()) {
            let Some(familie) = n.to_string() else { continue };
            let familie = wide(&familie);
            let font = gdi_schrift(-100, 0, &familie, staerke, kursiv);
            let alt = SelectObject(hdc, font.into());
            let mut da = vec![0u8; kopf.len()];
            let n = GetFontData(hdc, u32::from_le_bytes(*b"head"), 0, Some(da.as_mut_ptr() as *mut _), da.len() as u32);
            SelectObject(hdc, alt);
            let _ = DeleteObject(font.into());
            if n as usize == kopf.len() && da == kopf { return Some((familie, staerke, kursiv)); }
        }
        None
    }

    #[cfg(feature = "pdf")]
    unsafe fn gdi_schrift(hoehe: i32, esc: i32, familie: &[u16], staerke: i32, kursiv: bool) -> HFONT {
        CreateFontW(hoehe, 0, esc, esc, staerke, kursiv as u32, 0, 0, DEFAULT_CHARSET, OUT_TT_ONLY_PRECIS,
                    CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH.0 as u32, PCWSTR(familie.as_ptr()))
    }

    /// Feiner als ein Druckpunkt: bei 7 Punkt Schrift und 600 dpi waere ein
    /// Buchstabe sonst auf ein Raster von 30 Punkten gerundet.
    #[cfg(feature = "pdf")]
    const FEIN: i32 = 16;

    /// Die Umrisse der Glyphen als GDI-Pfad.
    #[cfg(feature = "pdf")]
    struct Pfad<F: Fn(f64, f64) -> POINT> { hdc: HDC, lage: F, stift: (f64, f64), leer: bool }

    #[cfg(feature = "pdf")]
    impl<F: Fn(f64, f64) -> POINT> rustybuzz::ttf_parser::OutlineBuilder for Pfad<F> {
        fn move_to(&mut self, x: f32, y: f32) {
            self.stift = (x as f64, y as f64);
            let p = (self.lage)(x as f64, y as f64);
            unsafe { let _ = MoveToEx(self.hdc, p.x, p.y, None); }
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.stift = (x as f64, y as f64);
            self.leer = false;
            let p = (self.lage)(x as f64, y as f64);
            unsafe { let _ = LineTo(self.hdc, p.x, p.y); }
        }
        // GDI kennt nur kubische Kurven: dieselbe Kurve, anders geschrieben
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            let (a, k, z) = (self.stift, (x1 as f64, y1 as f64), (x as f64, y as f64));
            let d = |p: (f64, f64)| ((p.0 + 2.0 * k.0) / 3.0, (p.1 + 2.0 * k.1) / 3.0);
            let (b, c) = (d(a), d(z));
            self.curve_to(b.0 as f32, b.1 as f32, c.0 as f32, c.1 as f32, x, y);
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            self.stift = (x as f64, y as f64);
            self.leer = false;
            let p = [(x1, y1), (x2, y2), (x, y)].map(|q| (self.lage)(q.0 as f64, q.1 as f64));
            unsafe { let _ = PolyBezierTo(self.hdc, &p); }
        }
        fn close(&mut self) { unsafe { let _ = CloseFigure(self.hdc); } }
    }

    /// Ein Text mit der Oberkante bei (x, y) mm, `winkel` Grad gegen den
    /// Uhrzeigersinn um diese Ecke gedreht. Geformt wie im PDF (pdf.rs,
    /// `breite_pt`), die Grundlinie wie dort eine Schriftgroesse tiefer; jedes
    /// Zeichen bekommt seine Stelle, GDIs eigene Vorschuebe gelten nicht.
    /// `geraet` rechnet mm in Druckpunkte. FALSE = der Treiber wollte nicht.
    #[cfg(feature = "pdf")]
    unsafe fn text_setzen(hdc: HDC, s: &Druckschrift, text: &str, (x, y): (f64, f64), groesse_pt: f64, winkel: f64,
                          dpi: (f64, f64), geraet: impl Fn(f64, f64) -> (f64, f64), c: COLORREF) -> bool {
        let mut puffer = rustybuzz::UnicodeBuffer::new();
        puffer.push_str(text);
        puffer.guess_segment_properties();
        let geformt = rustybuzz::shape(&s.face, &[], puffer);
        let (infos, lagen) = (geformt.glyph_infos(), geformt.glyph_positions());
        if infos.is_empty() { return true; }
        let groesse_mm = groesse_pt * 25.4 / 72.0;
        let mass = groesse_mm / s.face.units_per_em().max(1) as f64;
        let (sn, cs) = winkel.to_radians().sin_cos();
        // Schrifteinheiten ab der Grundlinie (y nach oben) -> Druckpunkte
        let (gx, gy) = (x + groesse_mm * sn, y + groesse_mm * cs);
        let punkt = |u: f64, v: f64| {
            let (u, v) = (u * mass, v * mass);
            geraet(gx + u * cs - v * sn, gy - u * sn - v * cs)
        };

        // Als Text: nur, was in einer Zeile ohne Versatz steht
        if let (Some((familie, staerke, kursiv)), true) = (&s.installiert, lagen.iter().all(|l| l.x_offset == 0 && l.y_offset == 0)) {
            let font = gdi_schrift(-((groesse_pt / 72.0 * dpi.1).round() as i32).max(1), (winkel * 10.0).round() as i32, familie, *staerke, *kursiv);
            let alt = SelectObject(hdc, font.into());
            let alt_c = SetTextColor(hdc, c);
            // Vorschuebe in ganzen Druckpunkten, gerundet an der Stelle statt
            // am Schritt -- sonst liefe eine lange Zeile davon
            let je_einheit = mass / 25.4 * (dpi.0 * cs * cs + dpi.1 * sn * sn);
            let (mut weit, mut vorher) = (0i64, 0i32);
            let dx: Vec<i32> = lagen.iter().map(|l| {
                weit += l.x_advance as i64;
                let hier = (weit as f64 * je_einheit).round() as i32;
                let d = hier - vorher;
                vorher = hier;
                d
            }).collect();
            let zeichen: Vec<char> = text.chars().collect();
            // ein Glyph je Zeichen: dann als Zeichen, damit ein "Druck" in eine
            // PDF-Datei durchsuchbar bleibt; Ligaturen gehen als Glyphen
            let einzeln = zeichen.len() == infos.len() && zeichen.iter().zip(infos)
                .all(|(z, i)| (*z as u32) < 0x1_0000 && s.face.glyph_index(*z).is_some_and(|g| g.0 as u32 == i.glyph_id));
            let folge: Vec<u16> = if einzeln { zeichen.iter().map(|z| *z as u32 as u16).collect() }
                                  else { infos.iter().map(|i| i.glyph_id as u16).collect() };
            let p = punkt(0.0, 0.0);
            let gut = ExtTextOutW(hdc, p.0.round() as i32, p.1.round() as i32, if einzeln { ETO_OPTIONS(0) } else { ETO_GLYPH_INDEX },
                                  None, PCWSTR(folge.as_ptr()), folge.len() as u32, Some(dx.as_ptr())).as_bool();
            SetTextColor(hdc, alt_c);
            SelectObject(hdc, alt);
            let _ = DeleteObject(font.into());
            return gut;
        }

        // Als Umrisse
        let stand = SaveDC(hdc);
        SetMapMode(hdc, MM_ANISOTROPIC);
        let _ = SetWindowExtEx(hdc, FEIN, FEIN, None);
        let _ = SetViewportExtEx(hdc, 1, 1, None);
        let _ = SetPolyFillMode(hdc, WINDING);
        let _ = BeginPath(hdc);
        let (mut weit, mut leer) = (0i64, true);
        for (i, l) in infos.iter().zip(lagen) {
            let (ab, hoch) = (weit as f64 + l.x_offset as f64, l.y_offset as f64);
            let mut pfad = Pfad { hdc, stift: (0.0, 0.0), leer: true, lage: |u, v| {
                let p = punkt(ab + u, hoch + v);
                POINT { x: (p.0 * FEIN as f64).round() as i32, y: (p.1 * FEIN as f64).round() as i32 }
            } };
            s.face.outline_glyph(rustybuzz::ttf_parser::GlyphId(i.glyph_id as u16), &mut pfad);
            leer &= pfad.leer;
            weit += l.x_advance as i64;
        }
        let _ = EndPath(hdc);
        let pinsel = CreateSolidBrush(c);
        SelectObject(hdc, pinsel.into());
        let gut = FillPath(hdc).as_bool() || leer; // leer: nur Leerzeichen
        let _ = RestoreDC(hdc, stand);
        let _ = DeleteObject(pinsel.into());
        gut
    }

    #[cfg(feature = "pdf")]
    unsafe fn seiten_drucken(hdc: HDC, doc: &Dokument, kopien: u32, zieldatei: &str) -> Result<(), String> {
        let dpi_x = GetDeviceCaps(Some(hdc), LOGPIXELSX) as f64;
        let dpi_y = GetDeviceCaps(Some(hdc), LOGPIXELSY) as f64;
        let off_x = GetDeviceCaps(Some(hdc), PHYSICALOFFSETX) as f64;
        let off_y = GetDeviceCaps(Some(hdc), PHYSICALOFFSETY) as f64;
        let px = |mm: f64| (mm / 25.4 * dpi_x - off_x).round() as i32;
        let py = |mm: f64| (mm / 25.4 * dpi_y - off_y).round() as i32;
        // Die Schriften, die vorkommen, einmal fuer den ganzen Auftrag
        let mut daten: Vec<Option<crate::pdf::SchriftDaten>> = Vec::new();
        for op in doc.seiten.iter().flat_map(|s| &s.ops) {
            if let Op::Text { schrift, .. } = op {
                while daten.len() <= *schrift { daten.push(None); }
                if daten[*schrift].is_none() { daten[*schrift] = doc.schrift_quelle(*schrift).map(|q| q.1); }
            }
        }
        let schriften: Vec<Option<Druckschrift>> = daten.iter().map(|d| {
            let face = rustybuzz::Face::from_slice(d.as_ref()?.bytes(), 0)?;
            let installiert = installiert(hdc, &face);
            Some(Druckschrift { face, installiert })
        }).collect();
        // Strichelung in Geraetepunkten, mindestens einer
        let stp = |s: (f64, f64)| if s.0 > 0.0 {
            (((s.0 / 25.4 * dpi_x).round() as u32).max(1), ((s.1 / 25.4 * dpi_x).round() as u32).max(1))
        } else { (0, 0) };
        let titel = wide(if doc.titel.is_empty() { "Drachenhauch" } else { &doc.titel });
        let ziel = wide(zieldatei);
        let info = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(titel.as_ptr()),
            lpszOutput: if zieldatei.is_empty() { PCWSTR::null() } else { PCWSTR(ziel.as_ptr()) },
            lpszDatatype: PCWSTR::null(),
            fwType: 0,
        };
        if StartDocW(hdc, &info) <= 0 {
            return Err("PDF_PRINT: der Drucker nimmt den Auftrag nicht an (StartDoc) -- ist er eingeschaltet, und wenn er in eine Datei schreibt: ist der Pfad beschreibbar?".into());
        }
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextAlign(hdc, TEXT_ALIGN_OPTIONS(TA_BASELINE.0 | TA_LEFT.0));
        let leer: HGDIOBJ = GetStockObject(NULL_BRUSH);
        for _ in 0..kopien {
            for seite in &doc.seiten {
                if StartPage(hdc) <= 0 { let _ = EndDoc(hdc); return Err("PDF_PRINT: StartPage schlug fehl".into()); }
                for op in &seite.ops {
                    match op {
                        Op::Text { x, y, text, schrift, groesse_pt, farbe: f, winkel, deck } => {
                            // GDI kennt keine Durchsicht: auf weissem Papier
                            // gemischt ist es dasselbe Bild
                            let f = &crate::pdf::gegen_weiss(*f, *deck);
                            let gut = match schriften.get(*schrift) {
                                Some(Some(s)) => text_setzen(hdc, s, text, (*x, *y), *groesse_pt, *winkel, (dpi_x, dpi_y),
                                                             |a, b| (a / 25.4 * dpi_x - off_x, b / 25.4 * dpi_y - off_y), farbe(*f)),
                                _ => false,
                            };
                            if !gut {
                                let _ = AbortDoc(hdc);
                                return Err(format!("PDF_PRINT: der Text '{}' liess sich nicht drucken", text));
                            }
                        }
                        Op::Linie { x1, y1, x2, y2, breite_mm, farbe: f, deck, strichel } => {
                            let f = &crate::pdf::gegen_weiss(*f, *deck);
                            let dick = ((breite_mm / 25.4 * dpi_x).round() as i32).max(1);
                            let stift = stift_neu(dick, farbe(*f), stp(*strichel));
                            let alt = SelectObject(hdc, stift.into());
                            let _ = MoveToEx(hdc, px(*x1), py(*y1), None);
                            let _ = LineTo(hdc, px(*x2), py(*y2));
                            SelectObject(hdc, alt);
                            let _ = DeleteObject(stift.into());
                        }
                        Op::Rechteck { x, y, b, h, fuellen, breite_mm, farbe: f, deck, strichel } => {
                            let f = &crate::pdf::gegen_weiss(*f, *deck);
                            let r = RECT { left: px(*x), top: py(*y), right: px(*x + *b), bottom: py(*y + *h) };
                            if *fuellen {
                                let pinsel = CreateSolidBrush(farbe(*f));
                                let _ = FillRect(hdc, &r, pinsel);
                                let _ = DeleteObject(pinsel.into());
                            } else {
                                let dick = ((breite_mm / 25.4 * dpi_x).round() as i32).max(1);
                                let stift = stift_neu(dick, farbe(*f), stp(*strichel));
                                let alt_s = SelectObject(hdc, stift.into());
                                let alt_b = SelectObject(hdc, leer);
                                let _ = Rectangle(hdc, r.left, r.top, r.right, r.bottom);
                                SelectObject(hdc, alt_b);
                                SelectObject(hdc, alt_s);
                                let _ = DeleteObject(stift.into());
                            }
                        }
                        Op::Kreis { x, y, r, fuellen, breite_mm, farbe: f, deck, strichel } => {
                            let f = crate::pdf::gegen_weiss(*f, *deck);
                            let (l, t, rr, bb) = (px(*x - *r), py(*y - *r), px(*x + *r), py(*y + *r));
                            form_zeichnen(hdc, *fuellen, ((breite_mm / 25.4 * dpi_x).round() as i32).max(1), farbe(f), leer, stp(*strichel),
                                          |hdc| { let _ = Ellipse(hdc, l, t, rr, bb); });
                        }
                        Op::Vieleck { punkte, fuellen, breite_mm, farbe: f, deck, strichel } => {
                            let f = crate::pdf::gegen_weiss(*f, *deck);
                            let pkt: Vec<POINT> = punkte.iter().map(|q| POINT { x: px(q.0), y: py(q.1) }).collect();
                            form_zeichnen(hdc, *fuellen, ((breite_mm / 25.4 * dpi_x).round() as i32).max(1), farbe(f), leer, stp(*strichel),
                                          |hdc| { let _ = Polygon(hdc, &pkt); });
                        }
                        Op::Bild { x, y, b, h, rgba, pw, ph, deck } => {
                            // Durchsichtiges auf weisses Papier rechnen -- GDI
                            // druckt 32 Bit ohne Alpha.
                            let mut bgr = Vec::with_capacity(rgba.len());
                            for p in rgba.chunks_exact(4) {
                                let a = (p[3] as f64 * deck.clamp(0.0, 1.0)).round() as u32;
                                let misch = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
                                bgr.extend_from_slice(&[misch(p[2]), misch(p[1]), misch(p[0]), 0]);
                            }
                            let mut info = BITMAPINFO::default();
                            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                            info.bmiHeader.biWidth = *pw as i32;
                            info.bmiHeader.biHeight = -(*ph as i32); // von oben nach unten
                            info.bmiHeader.biPlanes = 1;
                            info.bmiHeader.biBitCount = 32;
                            info.bmiHeader.biCompression = BI_RGB.0;
                            let _ = SetStretchBltMode(hdc, HALFTONE);
                            let _ = StretchDIBits(hdc, px(*x), py(*y), px(*x + *b) - px(*x), py(*y + *h) - py(*y),
                                                  0, 0, *pw as i32, *ph as i32, Some(bgr.as_ptr() as *const _),
                                                  &info, DIB_RGB_COLORS, SRCCOPY);
                        }
                    }
                }
                if EndPage(hdc) <= 0 { let _ = EndDoc(hdc); return Err("PDF_PRINT: EndPage schlug fehl".into()); }
            }
        }
        if EndDoc(hdc) <= 0 { return Err("PDF_PRINT: EndDoc schlug fehl".into()); }
        Ok(())
    }
}

// ================================================================ macOS / Linux: CUPS
#[cfg(not(windows))]
mod plattform {
    #[cfg(feature = "pdf")]
    use super::Dokument;

    /// `ziel` ist ein Pfad oder eine Adresse, `befehl` steht in der Meldung.
    pub fn oeffnen(befehl: &str, ziel: &std::ffi::OsStr) -> Result<(), String> {
        let prog = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(prog).arg(ziel).spawn()
            .map(|_| ())
            .map_err(|e| format!("{}: '{}' laesst sich nicht starten: {}", befehl, prog, e))
    }

    fn lpstat(args: &[&str]) -> Option<String> {
        let out = std::process::Command::new("lpstat").args(args).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn drucker_liste() -> Result<Vec<String>, String> {
        // `lpstat -a`: je Zeile "name accepting requests since ...".
        Ok(lpstat(&["-a"]).unwrap_or_default().lines()
            .filter_map(|z| z.split_whitespace().next().map(str::to_string)).collect())
    }

    pub fn standard_drucker() -> Result<String, String> {
        // `lpstat -d`: "system default destination: name" -- oder ein Satz ohne Doppelpunkt-Namen.
        let s = lpstat(&["-d"]).unwrap_or_default();
        Ok(s.split(':').nth(1).map(|n| n.trim().to_string()).unwrap_or_default())
    }

    #[cfg(feature = "pdf")]
    pub fn drucken(doc: &Dokument, drucker: &str, kopien: u32, zieldatei: &str) -> Result<(), String> {
        let bytes = doc.bauen().map_err(|e| format!("PDF_PRINT: {}", e))?;
        if !zieldatei.is_empty() {
            // Ohne GDI ist die Zieldatei die PDF selbst -- so laeuft derselbe
            // Aufruf auf jedem System.
            return std::fs::write(zieldatei, &bytes).map_err(|e| format!("PDF_PRINT: {}: {}", zieldatei, e));
        }
        let pfad = std::env::temp_dir().join(format!("drachenhauch_druck_{}_{}.pdf", std::process::id(), doc.seiten.len()));
        std::fs::write(&pfad, &bytes).map_err(|e| format!("PDF_PRINT: {}: {}", pfad.display(), e))?;
        let out = std::process::Command::new("lp").arg("-d").arg(drucker).arg("-n").arg(kopien.to_string()).arg(&pfad).output()
            .map_err(|e| format!("PDF_PRINT: 'lp' (CUPS) laesst sich nicht starten: {} -- ohne CUPS gibt es hier keinen Drucker", e))?;
        if !out.status.success() {
            return Err(format!("PDF_PRINT: lp meldet: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opendoc_oeffnet_nur_dokumente() {
        let e = oeffnen("gibtsnicht.pdf").unwrap_err();
        assert!(e.contains("gibt es nicht"));
        let p = std::env::temp_dir().join("drachenhauch_opendoc_test.exe");
        std::fs::write(&p, b"MZ").unwrap();
        let e = oeffnen(p.to_str().unwrap()).unwrap_err();
        assert!(e.contains("nicht geoeffnet"), "{}", e);
        let _ = std::fs::remove_file(p);
    }

    /// Ein Ordner geht auf (die Plugins der IDE), ein Programm-Ordner nicht.
    #[test]
    fn opendoc_nimmt_ordner_aber_keine_programme() {
        let d = std::env::temp_dir().join(format!("drachenhauch_opendoc_{}", std::process::id()));
        let app = d.join("Boese.app");
        std::fs::create_dir_all(&app).unwrap();
        let voll = pruefen(d.to_str().unwrap()).unwrap();
        let s = voll.to_string_lossy();
        assert!(s.ends_with(std::path::MAIN_SEPARATOR) && !s.starts_with(r"\\?"), "{}", s);
        let e = pruefen(app.to_str().unwrap()).unwrap_err();
        assert!(e.contains("ist ein Programm"), "{}", e);
        let _ = std::fs::remove_dir_all(d);
    }
}
