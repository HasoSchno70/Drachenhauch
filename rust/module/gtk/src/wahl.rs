//! Farbwahl und Schriftwahl: als Knopf (`GTK_COLOR_BUTTON`,
//! `GTK_FONT_BUTTON`, Wert ueber GTK_GET_TEXT$/GTK_SET_TEXT) und als Dialog
//! (`GTK_COLOR_CHOOSE$`, `GTK_FONT_CHOOSE$`).
//!
//! Eine Farbe geht als "#rrggbb" hinaus, mit Deckkraft als "#rrggbbaa";
//! herein nimmt sie alles, was CSS versteht ("red", "rgb(1,2,3)"). Eine
//! Schrift ist ein Pango-Text wie "Sans Bold 12".

use super::*;

/// GdkRGBA: vier double von 0 bis 1.
#[repr(C)]
#[derive(Default)]
struct Rgba { r: f64, g: f64, b: f64, a: f64 }

fn byte(x: f64) -> u8 { (x.clamp(0.0, 1.0) * 255.0).round() as u8 }

fn hex(f: &Rgba) -> String {
    let s = format!("#{:02x}{:02x}{:02x}", byte(f.r), byte(f.g), byte(f.b));
    if f.a < 1.0 { format!("{}{:02x}", s, byte(f.a)) } else { s }
}

fn farbe_lesen(r: &Ruf, g: &Gtk, text: &str) -> Result<Rgba, Fehler> {
    let c = c_text(r, text)?;
    let mut f = Rgba::default();
    if unsafe { (g.gdk_rgba_parse)(&mut f as *mut Rgba as P, c.as_ptr()) } == 0 {
        return Err(r.fehler(&format!("'{}' ist keine Farbe (etwa \"#b3541e\" oder \"red\")", text)));
    }
    Ok(f)
}

pub(crate) unsafe fn ist_farbwahl(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_color_chooser_get_type)()) }
pub(crate) unsafe fn ist_schriftwahl(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_font_chooser_get_type)()) }

/// GTK_SET_TEXT an einer Farb- oder Schriftwahl; false = keine.
pub(crate) fn setzen(r: &Ruf, g: &Gtk, p: P, text: &str) -> Result<bool, Fehler> {
    unsafe {
        if ist_farbwahl(g, p) {
            let f = farbe_lesen(r, g, text)?;
            if f.a < 1.0 { (g.gtk_color_chooser_set_use_alpha)(p, 1) }
            (g.gtk_color_chooser_set_rgba)(p, &f as *const Rgba as P);
            return Ok(true);
        }
        if ist_schriftwahl(g, p) {
            let c = c_text(r, text)?;
            (g.gtk_font_chooser_set_font)(p, c.as_ptr());
            return Ok(true);
        }
    }
    Ok(false)
}

/// GTK_GET_TEXT$ an einer Farb- oder Schriftwahl.
pub(crate) unsafe fn lesen(g: &Gtk, p: P) -> Option<String> {
    if ist_farbwahl(g, p) {
        let mut f = Rgba::default();
        (g.gtk_color_chooser_get_rgba)(p, &mut f as *mut Rgba as P);
        return Some(hex(&f));
    }
    if ist_schriftwahl(g, p) {
        let s = (g.gtk_font_chooser_get_font)(p);
        return Some(if s.is_null() { String::new() } else { aus_c_frei(g, s) });
    }
    None
}

pub(crate) fn color_button(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let farbe = if r.anzahl() > 0 { r.text(0)? } else { "#000000" };
    let f = farbe_lesen(r, g, farbe)?;
    let p = unsafe {
        let p = (g.gtk_color_button_new)();
        if !p.is_null() {
            if f.a < 1.0 { (g.gtk_color_chooser_set_use_alpha)(p, 1) }
            (g.gtk_color_chooser_set_rgba)(p, &f as *const Rgba as P);
        }
        p
    };
    neues(r, g, p)
}

pub(crate) fn font_button(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let schrift = c_text(r, if r.anzahl() > 0 { r.text(0)? } else { "Sans 12" })?;
    let p = unsafe { (g.gtk_font_button_new_with_font)(schrift.as_ptr()) };
    neues(r, g, p)
}

/// Ein Wahldialog: ueber dem Fenster, modal, laeuft wie GTK_DIALOG_RUN
/// (GTK_DIALOG_RUNNING findet ihn, GTK_DIALOG_RESPOND mit 1 = OK).
fn waehlen(r: &mut Ruf, schrift: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let vorgabe = if r.anzahl() > 1 { r.text(1)?.to_string() } else { String::new() };
    let titel = if r.anzahl() > 2 { r.text(2)?.to_string() } else { String::new() };
    let (eltern, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK_WINDOW)")); }
    let farbe = if schrift || vorgabe.is_empty() { None } else { Some(farbe_lesen(r, g, &vorgabe)?) };
    let titel = c_text(r, if !titel.is_empty() { &titel } else if schrift { "Schrift wählen" } else { "Farbe wählen" })?;
    let antwort = unsafe {
        let d = if schrift { (g.gtk_font_chooser_dialog_new)(titel.as_ptr(), eltern) }
                else { (g.gtk_color_chooser_dialog_new)(titel.as_ptr(), eltern) };
        if d.is_null() { return Err(r.fehler("GTK hat den Dialog nicht angelegt")); }
        (g.g_object_ref_sink)(d);
        if schrift {
            if !vorgabe.is_empty() { let c = c_text(r, &vorgabe)?; (g.gtk_font_chooser_set_font)(d, c.as_ptr()) }
        } else if let Some(f) = &farbe {
            // gleich das Feld zum Anpassen, damit die Vorgabe zu sehen ist
            (g.gtk_color_chooser_set_use_alpha)(d, (f.a < 1.0) as GBool);
            (g.gtk_color_chooser_set_rgba)(d, f as *const Rgba as P);
        }
        dialog::antworten_festlegen(g, d, &dialog::WAHL);
        let a = dialog::laufen(g, d);
        let t = if a == 1 { lesen(g, d).unwrap_or_default() } else { String::new() };
        (g.gtk_widget_destroy)(d);
        (g.g_object_unref)(d);
        t
    };
    r.gib_text(&antwort);
    Ok(())
}

pub(crate) fn color_choose(r: &mut Ruf) -> Result<(), Fehler> { waehlen(r, false) }
pub(crate) fn font_choose(r: &mut Ruf) -> Result<(), Fehler> { waehlen(r, true) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_mit_und_ohne_deckkraft() {
        assert_eq!(hex(&Rgba { r: 1.0, g: 0.5, b: 0.0, a: 1.0 }), "#ff8000");
        assert_eq!(hex(&Rgba { r: 0.0, g: 0.0, b: 1.0, a: 0.5 }), "#0000ff80");
    }
}
