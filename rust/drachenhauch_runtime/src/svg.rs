//! SVG lesen und rastern (resvg, reines Rust).
//!
//! Ein SVG ist eine Zeichnung, kein Punktebild: es laesst sich in jeder
//! Groesse scharf rastern. graphics.rs macht daraus ein IMAGE
//! (`LOADIMAGE("logo.svg")`, `IMAGE_LOAD_SVG`, `IMAGE_FROM_SVG`), und
//! bildschaerfe.rs rastert es neu, wenn es in einer anderen Groesse
//! gezeichnet wird -- ein Sinnbild in der Werkzeugleiste bleibt so bei jedem
//! Massstab scharf (2026-12-08, Wunsch: "beim Verkleinern wird die Schrift
//! unscharf ... ein Support von SVG waere schoen").
//!
//! Schriften fuer `<text>` laedt usvg erst, wenn ein SVG wirklich Text hat:
//! die des Systems, dazu die eingebauten DejaVu-Schriften -- so steht Text
//! auch dort, wo es Arial und Times nicht gibt (Linux, Browser).
//!
//! Ohne Fenster pruefbar; die Tests stehen unten.

use std::path::Path;
use std::sync::OnceLock;

use resvg::{tiny_skia, usvg};

/// Ein Bild als RGBA (nicht vormultipliziert), Zeile fuer Zeile.
pub(crate) type Rgba = (Vec<u8>, u32, u32);

/// Mehr Punkte rastert dhrt nicht (8192 x 8192) -- ein Tippfehler in der
/// Breite waere sonst ein Gigabyte.
const MAX_PUNKTE: u64 = 1 << 26;

/// Ist das ein SVG? Text, der mit `<?xml`, `<svg`, einem Kommentar oder
/// `<!DOCTYPE` beginnt und in den ersten 4 KB ein `<svg` hat. Ein gzip-
/// gepacktes SVG (.svgz) erkennt erst die Endung -- gzip allein kann alles sein.
pub(crate) fn ist_svg(b: &[u8], pfad: Option<&str>) -> bool {
    if b.starts_with(&[0x1F, 0x8B]) {
        return pfad.is_some_and(|p| p.to_ascii_lowercase().ends_with(".svgz"));
    }
    let kopf = String::from_utf8_lossy(&b[..b.len().min(4096)]);
    let t = kopf.trim_start_matches('\u{FEFF}').trim_start();
    (t.starts_with("<?xml") || t.starts_with("<svg") || t.starts_with("<!--") || t.starts_with("<!DOCTYPE"))
        && t.contains("<svg")
}

/// Die Schriften fuer `<text>`, einmal je Lauf und erst beim ersten Text.
fn schriften() -> &'static usvg::FontdbResolver {
    static S: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    S.get_or_init(|| usvg::FontdbResolver::new(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        eingebaute_laden(&mut db);
        // Die allgemeinen Familien zeigen auf Arial/Times/Courier -- wo es
        // die nicht gibt, auf DejaVu.
        let hat = |db: &usvg::fontdb::Database, name: &str| db.faces().any(|f| f.families.iter().any(|(n, _)| n == name));
        if !hat(&db, "Arial") && hat(&db, "DejaVu Sans") { db.set_sans_serif_family("DejaVu Sans"); }
        if !hat(&db, "Times New Roman") && hat(&db, "DejaVu Serif") { db.set_serif_family("DejaVu Serif"); }
        if !hat(&db, "Courier New") && hat(&db, "DejaVu Sans Mono") { db.set_monospace_family("DejaVu Sans Mono"); }
        db
    }))
}

#[cfg(feature = "schriften")]
fn eingebaute_laden(db: &mut usvg::fontdb::Database) {
    for name in ["sans", "sans-fett", "sans-kursiv", "sans-fett-kursiv", "serif", "serif-fett", "mono", "mono-fett"] {
        if let Some(d) = crate::schriften::eingebaute_schrift(name) { db.load_font_data(d.to_vec()); }
    }
}
#[cfg(not(feature = "schriften"))]
fn eingebaute_laden(_db: &mut usvg::fontdb::Database) {}

/// Das SVG lesen. `ordner`: wo relative Verweise (`<image href="...">`)
/// gesucht werden -- der Ordner der Datei.
fn baum(b: &[u8], ordner: Option<&Path>, fn_: &str) -> Result<usvg::Tree, String> {
    let opt = usvg::Options {
        resources_dir: ordner.map(|o| o.to_path_buf()),
        // Ohne font-family nimmt ein Browser seine Serifenschrift.
        font_family: "serif".to_string(),
        ..usvg::Options::default()
    };
    let res = usvg::Resolvers { font: schriften(), ..usvg::Resolvers::default() };
    usvg::Tree::from_data(b, &opt, &res).map_err(|e| format!("{}: SVG nicht lesbar: {}", fn_, e))
}

/// Die natuerliche Groesse (width/height, sonst die viewBox) in Punkten.
#[cfg(test)]
pub(crate) fn groesse(b: &[u8], ordner: Option<&Path>, fn_: &str) -> Result<(f64, f64), String> {
    let t = baum(b, ordner, fn_)?;
    Ok((t.size().width() as f64, t.size().height() as f64))
}

/// Die Zielgroesse: <= 0 heisst "aus dem SVG"; ist nur eine Seite gegeben,
/// folgt die andere dem Seitenverhaeltnis.
pub(crate) fn zielgroesse(natuerlich: (f64, f64), breite: i64, hoehe: i64) -> (i64, i64) {
    let (nw, nh) = (natuerlich.0.max(1e-3), natuerlich.1.max(1e-3));
    match (breite > 0, hoehe > 0) {
        (true, true) => (breite, hoehe),
        (true, false) => (breite, ((breite as f64) * nh / nw).round().max(1.0) as i64),
        (false, true) => (((hoehe as f64) * nw / nh).round().max(1.0) as i64, hoehe),
        (false, false) => (nw.ceil().max(1.0) as i64, nh.ceil().max(1.0) as i64),
    }
}

/// Das SVG in `breite` x `hoehe` Punkten rastern (siehe `zielgroesse`).
/// Mit beiden Seiten gegeben wird es auf genau diese Groesse gezogen.
pub(crate) fn rastern(b: &[u8], ordner: Option<&Path>, breite: i64, hoehe: i64, fn_: &str) -> Result<Rgba, String> {
    let t = baum(b, ordner, fn_)?;
    let n = (t.size().width() as f64, t.size().height() as f64);
    let (w, h) = zielgroesse(n, breite, hoehe);
    if w <= 0 || h <= 0 || (w as u64) * (h as u64) > MAX_PUNKTE {
        return Err(format!("{}: {}x{} Punkte sind zu viel fuer ein Bild (hoechstens 8192x8192)", fn_, w, h));
    }
    let (w, h) = (w as u32, h as u32);
    let mut pm = tiny_skia::Pixmap::new(w, h).ok_or_else(|| format!("{}: kein Bild mit {}x{} Punkten moeglich", fn_, w, h))?;
    let ts = tiny_skia::Transform::from_scale(w as f32 / n.0.max(1e-3) as f32, h as f32 / n.1.max(1e-3) as f32);
    resvg::render(&t, ts, &mut pm.as_mut());
    Ok((entmultiplizieren(pm.take()), w, h))
}

/// tiny-skia rechnet vormultipliziert (Farbe mal Deckkraft), ein IMAGE nicht.
fn entmultiplizieren(mut px: Vec<u8>) -> Vec<u8> {
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a == 0 || a == 255 { continue; }
        for c in &mut p[..3] { *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8; }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect x="0" y="0" width="10" height="10" fill="#ff0000"/></svg>"##;

    fn punkt(b: &Rgba, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * b.1 + x) * 4) as usize;
        [b.0[i], b.0[i + 1], b.0[i + 2], b.0[i + 3]]
    }

    #[test]
    fn erkennt_svg_an_den_ersten_bytes() {
        assert!(ist_svg(ROT.as_bytes(), None));
        assert!(ist_svg(b"\xEF\xBB\xBF  <?xml version=\"1.0\"?>\n<svg/>", None));
        assert!(ist_svg(b"<!-- Sinnbild -->\n<svg viewBox=\"0 0 1 1\"/>", None));
        assert!(!ist_svg(b"<html><body>kein svg</body></html>", None));
        assert!(!ist_svg(b"<?xml version=\"1.0\"?><rechnung/>", None));
        assert!(!ist_svg(&[0x89, b'P', b'N', b'G'], None));
        assert!(!ist_svg(&[0x1F, 0x8B, 8, 0], Some("daten.gz")));
        assert!(ist_svg(&[0x1F, 0x8B, 8, 0], Some("bild.SVGZ")));
    }

    #[test]
    fn natuerliche_groesse_und_raster() {
        let b = rastern(ROT.as_bytes(), None, -1, -1, "T").unwrap();
        assert_eq!((b.1, b.2), (20, 10));
        assert_eq!(punkt(&b, 2, 5), [255, 0, 0, 255]);
        assert_eq!(punkt(&b, 15, 5)[3], 0);
    }

    #[test]
    fn groesser_gerastert_bleibt_die_kante_scharf() {
        // 20x10 auf 200x100: die Kante des Rechtecks liegt bei x = 100,
        // ohne Zwischenton daneben -- ein hochgezogenes Punktebild haette
        // dort zehn Punkte Verlauf.
        let b = rastern(ROT.as_bytes(), None, 200, 100, "T").unwrap();
        assert_eq!((b.1, b.2), (200, 100));
        assert_eq!(punkt(&b, 99, 50), [255, 0, 0, 255]);
        assert_eq!(punkt(&b, 100, 50)[3], 0);
    }

    #[test]
    fn eine_seite_gegeben_haelt_das_seitenverhaeltnis() {
        assert_eq!(zielgroesse((20.0, 10.0), 50, -1), (50, 25));
        assert_eq!(zielgroesse((20.0, 10.0), 0, 30), (60, 30));
        assert_eq!(zielgroesse((20.5, 9.2), -1, -1), (21, 10));
        assert_eq!(zielgroesse((20.0, 10.0), 7, 7), (7, 7));
    }

    #[test]
    fn nur_viewbox_gibt_die_groesse() {
        let s = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24"><circle cx="12" cy="12" r="10" fill="#00f"/></svg>"##;
        assert_eq!(groesse(s.as_bytes(), None, "T").unwrap(), (48.0, 24.0));
    }

    #[test]
    fn halbdurchsichtig_kommt_nicht_vormultipliziert() {
        let s = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="#ff8000" fill-opacity="0.5"/></svg>"##;
        let b = rastern(s.as_bytes(), None, -1, -1, "T").unwrap();
        let p = punkt(&b, 1, 1);
        assert!((p[3] as i32 - 128).abs() <= 1, "{:?}", p);
        assert!(p[0] >= 254 && (p[1] as i32 - 128).abs() <= 2 && p[2] == 0, "{:?}", p);
    }

    #[test]
    fn kaputtes_svg_meldet_sich() {
        let e = rastern(b"<svg><rect", None, -1, -1, "LOADIMAGE").unwrap_err();
        assert!(e.starts_with("LOADIMAGE: SVG nicht lesbar"), "{}", e);
        let e = rastern(ROT.as_bytes(), None, 100000, 100000, "IMAGE_LOAD_SVG").unwrap_err();
        assert!(e.contains("zu viel"), "{}", e);
    }
}
