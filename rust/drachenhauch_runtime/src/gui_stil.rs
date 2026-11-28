//! Stildatei (GUI_STYLESHEET, docs/intern/entwurf-gui-wie-gtk.md Paket 4, erste
//! Stufe): das Aussehen der Widgets per Regel statt per Befehl je Widget --
//! wie GTK-CSS, aber nur die Teilmenge, die zur gui passt.
//!
//! ```text
//! button              { radius: 6 }
//! button.gefahr:hover { bg: #E74C3C }
//! textinput:focus     { border: accent }
//! #speichern          { groesse: 16; stil: fett }
//! ```
//!
//! Ein Selektor ist eine Art (die Namen aus der `.dhform`, `*` = jede),
//! Klassen (`.name`, live ueber GUI_ADD_CLASS; die Knopfart zaehlt als
//! Klasse), ein Name (`#name`, GUI_SET_NAME) und Zustaende. Vorrang wie in
//! CSS: Name 100, Klasse und Zustand je 10, Art 1, bei Gleichstand gewinnt
//! die spaetere Regel; GUI_SET_COLOR am Widget schlaegt alles.
//!
//! Aufgeloest wird je Widget EINMAL, wenn sich Stildatei, Klassen, Name,
//! Knopfart, `:checked` oder `:disabled` aendern (`stil_pass` in
//! GUI_UPDATE) -- das Zeichnen vergleicht keine Selektoren. Die
//! fluechtigen Zustaende (`:hover`, `:focus`, `:active`) und `:disabled`
//! liegen als eigene Schichten daneben; gemischt wird beim Zeichnen ueber
//! die Uebergaenge des Widgets (`ueber_t`, `fokus_t`, `druck_t`), so blendet
//! eine Hover-Farbe ein, statt zu springen.
//!
//! Zweite Stufe: Form je Widget -- `abstand` (Innenabstand), `randbreite`,
//! `schatten`, `verlauf`, `glanz`, `fase`, `uebergang`. Sie gelten nur in
//! Regeln ohne fluechtigen Zustand (eine Form, die beim Ueberfahren springt,
//! waere ein Wackeln) und gehen beim Zeichnen ueber `form_jetzt` in
//! `flaeche`, so wie die Rundung ueber `rad_jetzt`.
//!
//! Dritte Stufe: Nachfahren (`panel.leiste button`, `layout > button`,
//! `window#name button`). Die Kette eines Widgets (`ketten`) kommt aus
//! Layout, Reiterwerk/Akkordeon/Assistent, rollendem Panel und zuletzt dem
//! Fenster; gebaut wird sie nur, wenn eine Regel nach Vorfahren fragt, und
//! ihr Hash steht im Schluessel -- eine Klasse weiter oben oder ein Umzug
//! loest neu auf, ohne dass jede Stelle daran denken muss. Dazu `uebergang`
//! je Farbrolle (`Widget::rollen_t`, nur wenn eine Regel es verlangt).
use super::*;

/// Schichten der Aufloesung.
pub(super) const BASIS: usize = 0;
pub(super) const HOVER: usize = 1;
pub(super) const FOKUS: usize = 2;
pub(super) const AKTIV: usize = 3;
pub(super) const AUS: usize = 4;

const EIGENSCHAFTEN: &str = "bg, fg, border, accent, radius, groesse, stil, abstand, randbreite, schatten, verlauf, farbverlauf, nebel, glanz, fase, uebergang (auch je Farbe: uebergang: 120, bg 400), form, bild, bildrand, animation, klang, effekt, gleiten, unschaerfe, griff";
const ZUSTAENDE: &str = ":hover, :focus, :active, :disabled, :checked";

/// Eine Farbe aus der Stildatei: fest oder ein Name des Themas (dann folgt
/// sie einem Themenwechsel).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum StilFarbe { Fest(i64), Thema(String) }

/// Was eine Regel (oder die Aufloesung einer Schicht) setzt.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct StilWerte {
    farben: Vec<(String, StilFarbe)>,
    radius: Option<i32>,
    groesse: Option<i32>,
    stil: Option<u8>,
    /// Innenabstand (senkrecht, waagerecht) in logischen Punkten.
    abstand: Option<(i32, i32)>,
    randbreite: Option<i32>,
    schatten: Option<Schatten>,
    verlauf: Option<i32>,
    /// Farbverlauf der Flaeche (`farbverlauf: #A #B 45 wandert 6s`).
    pub(super) farbverlauf: Option<Farbverlauf>,
    /// Drachenhauch-Nebel: Staerke in % (0 = aus) und Farbe (sonst die des Themas).
    pub(super) nebel: Option<(i32, Option<StilFarbe>)>,
    glanz: Option<i32>,
    fase: Option<i32>,
    uebergang: Option<i32>,
    /// Dauer je Farbrolle (`uebergang: bg 400, border 0`) -- die Rollen ohne
    /// eigene Dauer nehmen `uebergang` bzw. die Metrik.
    uebergang_je: Vec<(usize, i32)>,
    /// Form eines Knopfs (gui_aussehen.rs: FORMEN).
    pub(super) form: Option<u8>,
    /// Bildhaut (Pfad) und ihr 9-Slice-Rand in Pixeln des Bildes.
    pub(super) bild: Option<String>,
    pub(super) bildrand: Option<i32>,
    /// Animation (auch je Zustand).
    pub(super) animation: Option<super::aussehen::AnimStil>,
    /// Klang (Name oder Pfad, Lautstaerke %) und Effekt zum Anlass der
    /// Schicht (gui_effekte.rs).
    pub(super) klang: Option<(String, i32)>,
    pub(super) effekt: Option<u8>,
    /// Gleiten bei Lageaenderung, Dauer in ms (gui_aussehen.rs).
    pub(super) gleiten: Option<i32>,
    /// Glas: was hinter dem Widget liegt, unscharf (Radius in Punkten).
    pub(super) unschaerfe: Option<i32>,
    /// Bildhaut des Griffs eines Reglers (Rinne: `bild`).
    pub(super) griff: Option<String>,
}

/// Die Farbrollen, die eine eigene Dauer haben koennen -- ihre Stelle ist
/// der Platz in `Widget::rollen_t`.
pub(super) const ROLLEN: [&str; 4] = ["bg", "fg", "border", "accent"];

fn rolle_von(s: &str) -> Option<usize> {
    match s.to_lowercase().as_str() {
        "bg" | "hintergrund" | "background" => Some(0),
        "fg" | "farbe" | "text" | "color" => Some(1),
        "border" | "rand" => Some(2),
        "accent" | "akzent" => Some(3),
        _ => None,
    }
}

/// `uebergang: 200` (alles) oder eine Liste `uebergang: 120, bg 400, border 0`:
/// eine nackte Zahl gilt fuer alles, eine Rolle mit Zahl nur fuer diese
/// Farbe. `ms` hinter der Zahl darf stehen.
fn uebergang_lesen(wert: &str, zeile: usize) -> Result<(Option<i32>, Vec<(usize, i32)>), String> {
    let mut alle = None;
    let mut je = Vec::new();
    for stueck in wert.split(',') {
        let teile: Vec<&str> = stueck.split_whitespace().collect();
        let zahl = |s: &str| dauer_stil(s, zeile, "uebergang", 0, 2000);
        match teile.as_slice() {
            [n] => alle = Some(zahl(n)?),
            [r, n] => match rolle_von(r) {
                Some(k) => { je.retain(|(x, _): &(usize, i32)| *x != k); je.push((k, zahl(n)?)); }
                None => return Err(format!("Zeile {}: uebergang fuer '{}' -- eine eigene Dauer haben bg, fg, border und accent", zeile, r)),
            },
            _ => return Err(format!("Zeile {}: uebergang erwartet eine Zahl oder eine Liste wie '120, bg 400, border 0', erhalten '{}'", zeile, wert.trim())),
        }
    }
    Ok((alle, je))
}

/// Schlagschatten eines Widgets: Versatz, Weichheit, Farbe (ohne Farbe ein
/// halbdurchsichtiges Schwarz). `weich` 0 und Versatz 0 = kein Schatten.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Schatten { dx: i32, dy: i32, weich: i32, farbe: Option<StilFarbe> }

/// Ein Farbverlauf statt der einen Grundfarbe: Farben (2..6), Winkel in
/// Grad (0 = nach rechts, 90 = nach unten) und wie lange er braucht, um
/// einmal durchzuwandern (ms, 0 = er steht). Keine Farben = `aus`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Farbverlauf { pub farben: Vec<StilFarbe>, pub winkel: i32, pub wandert: i32 }

/// Was `flaeche` beim Zeichnen eines Widgets statt der Metriken nimmt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct FormStil {
    pub verlauf: Option<i32>,
    pub glanz: Option<i32>,
    pub fase: Option<i32>,
    pub rand: Option<i32>,
}

/// Die Namen der Schichten, wie der Inspektor sie zeigt.
pub(super) const SCHICHT_NAMEN: [&str; 5] = ["basis", "hover", "focus", "active", "disabled"];

fn farbe_text(f: &StilFarbe) -> String {
    match f {
        StilFarbe::Fest(v) => format!("#{:06X}", v & 0xFFFFFF),
        StilFarbe::Thema(n) => format!("thema {}", n),
    }
}

impl StilWerte {
    /// Was diese Schicht setzt, als eine Zeile (`bg #2E6E9E, form pille`);
    /// leer, wenn nichts.
    pub(super) fn beschreiben(&self) -> String {
        let mut t: Vec<String> = Vec::new();
        for (r, f) in &self.farben { t.push(format!("{} {}", r, farbe_text(f))); }
        if let Some(v) = self.radius { t.push(format!("radius {}", v)); }
        if let Some(v) = self.groesse { t.push(format!("groesse {}", v)); }
        if let Some(v) = self.stil { t.push(format!("stil {}", crate::schnitt::stil_text(v))); }
        if let Some((a, b)) = self.abstand { t.push(format!("abstand {} {}", a, b)); }
        if let Some(v) = self.randbreite { t.push(format!("randbreite {}", v)); }
        if let Some(sch) = &self.schatten {
            let f = sch.farbe.as_ref().map(|f| format!(" {}", farbe_text(f))).unwrap_or_default();
            t.push(format!("schatten {} {} {}{}", sch.dx, sch.dy, sch.weich, f));
        }
        if let Some(v) = self.verlauf { t.push(format!("verlauf {}", v)); }
        if let Some((n, f)) = &self.nebel {
            if *n == 0 { t.push("nebel aus".into()); }
            else { t.push(format!("nebel {}%{}", n, f.as_ref().map(|f| format!(" {}", farbe_text(f))).unwrap_or_default())); }
        }
        if let Some(fv) = &self.farbverlauf {
            if fv.farben.is_empty() { t.push("farbverlauf aus".into()); } else {
                let f: Vec<String> = fv.farben.iter().map(farbe_text).collect();
                let w = if fv.wandert > 0 { format!(" wandert {}ms", fv.wandert) } else { String::new() };
                t.push(format!("farbverlauf {} {}{}", f.join(" "), fv.winkel, w));
            }
        }
        if let Some(v) = self.glanz { t.push(format!("glanz {}", v)); }
        if let Some(v) = self.fase { t.push(format!("fase {}", v)); }
        if let Some(v) = self.uebergang { t.push(format!("uebergang {}", v)); }
        for (k, d) in &self.uebergang_je { t.push(format!("uebergang {} {}", ROLLEN.get(*k).unwrap_or(&"?"), d)); }
        if let Some(v) = self.form { t.push(format!("form {}", super::aussehen::FORMEN.get(v as usize).unwrap_or(&"?"))); }
        if let Some(v) = &self.bild { if !v.contains('|') { t.push(format!("bild {}", v)); } }
        if let Some(v) = self.bildrand { t.push(format!("bildrand {}", v)); }
        if let Some(a) = self.animation { t.push(format!("animation {}", super::aussehen::anim_text(a))); }
        if let Some(b) = &self.bild { if b.contains('|') { t.retain(|x| !x.starts_with("bild ")); t.push(format!("bild {}", b.replacen('|', " ", 1).replacen('|', " ", 1) + "fps")); } }
        if let Some((k, l)) = &self.klang { t.push(if *l == 100 { format!("klang {}", k) } else { format!("klang {} {}%", k, l) }); }
        if let Some(e) = self.effekt { t.push(format!("effekt {}", super::effekte::EFFEKTE.get(e as usize).unwrap_or(&"?"))); }
        if let Some(v) = self.gleiten { t.push(format!("gleiten {}ms", v)); }
        if let Some(v) = self.unschaerfe { t.push(format!("unschaerfe {}", v)); }
        if let Some(v) = &self.griff { t.push(format!("griff {}", v.replacen('|', " ", 1).replacen('|', " ", 1))); }
        t.join(", ")
    }

    fn farbe(&self, rolle: &str) -> Option<&StilFarbe> {
        self.farben.iter().find(|(r, _)| r == rolle).map(|(_, f)| f)
    }
    fn uebernehmen(&mut self, o: &StilWerte) {
        for (r, f) in &o.farben {
            match self.farben.iter_mut().find(|(x, _)| x == r) {
                Some(e) => e.1 = f.clone(),
                None => self.farben.push((r.clone(), f.clone())),
            }
        }
        if o.radius.is_some() { self.radius = o.radius; }
        if o.groesse.is_some() { self.groesse = o.groesse; }
        if o.stil.is_some() { self.stil = o.stil; }
        if o.abstand.is_some() { self.abstand = o.abstand; }
        if o.randbreite.is_some() { self.randbreite = o.randbreite; }
        if o.schatten.is_some() { self.schatten = o.schatten.clone(); }
        if o.verlauf.is_some() { self.verlauf = o.verlauf; }
        if o.farbverlauf.is_some() { self.farbverlauf = o.farbverlauf.clone(); }
        if o.nebel.is_some() { self.nebel = o.nebel.clone(); }
        if o.glanz.is_some() { self.glanz = o.glanz; }
        if o.fase.is_some() { self.fase = o.fase; }
        if o.uebergang.is_some() { self.uebergang = o.uebergang; }
        for &(k, d) in &o.uebergang_je {
            self.uebergang_je.retain(|(x, _)| *x != k);
            self.uebergang_je.push((k, d));
        }
        if o.form.is_some() { self.form = o.form; }
        if o.bild.is_some() { self.bild = o.bild.clone(); }
        if o.bildrand.is_some() { self.bildrand = o.bildrand; }
        if o.animation.is_some() { self.animation = o.animation; }
        if o.klang.is_some() { self.klang = o.klang.clone(); }
        if o.effekt.is_some() { self.effekt = o.effekt; }
        if o.gleiten.is_some() { self.gleiten = o.gleiten; }
        if o.unschaerfe.is_some() { self.unschaerfe = o.unschaerfe; }
        if o.griff.is_some() { self.griff = o.griff.clone(); }
    }
}

#[derive(Clone, Debug)]
struct Selektor {
    art: Option<String>,
    klassen: Vec<String>,
    name: Option<String>,
    an: bool,
    schicht: usize,
    gewicht: u32,
    /// Die Teile davor (`panel.leiste button`), das naechste zuerst; `true`
    /// = direkt darueber (`>`), sonst irgendwo darueber.
    vorfahren: Vec<(Teil, bool)>,
}

/// Ein Teil eines Selektors ohne Zustand: so wird ein Vorfahre beschrieben.
#[derive(Clone, Debug, Default)]
struct Teil { art: Option<String>, klassen: Vec<String>, name: Option<String> }

/// Ein Glied der Kette ueber einem Widget: seine Behaelter (Layout,
/// rollendes Panel, Reiterwerk, Akkordeon, Assistent), zuletzt das Fenster.
#[derive(Clone, Debug, Default, Hash)]
pub(super) struct Glied { pub art: String, pub klassen: Vec<String>, pub name: String }

impl Teil {
    fn passt(&self, g: &Glied) -> bool {
        self.art.as_ref().map(|a| *a == g.art).unwrap_or(true)
            && self.klassen.iter().all(|k| g.klassen.iter().any(|x| x == k))
            && self.name.as_ref().map(|n| *n == g.name).unwrap_or(true)
    }
}

/// Passen die Vorfahren auf die Kette (das naechste Glied zuerst)? Ein Teil
/// ohne `>` darf ueber beliebig viele Glieder hinweg passen -- dann wird
/// jede Lage probiert, wie in CSS.
fn vorfahren_passen(vf: &[(Teil, bool)], kette: &[Glied]) -> bool {
    let Some(((t, direkt), rest)) = vf.split_first() else { return true };
    if *direkt {
        return kette.first().map(|g| t.passt(g)).unwrap_or(false) && vorfahren_passen(rest, &kette[1..]);
    }
    (0..kette.len()).any(|k| t.passt(&kette[k]) && vorfahren_passen(rest, &kette[k + 1..]))
}

#[derive(Clone, Debug)]
struct Regel { sel: Selektor, werte: StilWerte, zeile: usize, kopf: String, bed: Option<Bedingung> }

/// `@zeit 20:00-06:00` und `@datum 12-01..12-26` vor einer Regel: sie gilt
/// nur dann. Zeit in Minuten ab Mitternacht (bis ausschliesslich), Datum als
/// Monat*100+Tag (bis einschliesslich); beide duerfen ueber Mitternacht bzw.
/// den Jahreswechsel reichen.
///
/// Dazu die Lage des Fensters (`Lage`): `@breite < 600`, `@hoehe >= 500`
/// (logische Groesse des Fensters, in dem das Widget steht), `@dunkel` /
/// `@hell` (das Thema der gui), `@hochkontrast` (das System will hohen
/// Kontrast, GUI_SET_CONTRAST ueberstimmt), `@rtl` / `@ltr`
/// (GUI_WINDOW_RTL). Mehrere vor einer Regel muessen alle gelten.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct Bedingung {
    zeit: Option<(u16, u16)>,
    datum: Option<(u16, u16)>,
    breite: Option<(Vergleich, i32)>,
    hoehe: Option<(Vergleich, i32)>,
    dunkel: Option<bool>,
    kontrast: bool,
    rtl: Option<bool>,
}

/// `<`, `<=`, `>`, `>=` vor einer Zahl.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Vergleich { Kleiner, KleinerGleich, Groesser, GroesserGleich }

impl Vergleich {
    fn trifft(self, a: i32, b: i32) -> bool {
        match self { Vergleich::Kleiner => a < b, Vergleich::KleinerGleich => a <= b, Vergleich::Groesser => a > b, Vergleich::GroesserGleich => a >= b }
    }
}

/// Wogegen die Bedingungen ausser Zeit und Datum gelten: das Fenster des
/// Widgets und die gui (von `stil_pass` je Fenster gesetzt).
#[derive(Clone, Copy, Debug, PartialEq, Default, Hash)]
pub(super) struct Lage { pub breite: i32, pub hoehe: i32, pub dunkel: bool, pub kontrast: bool, pub rtl: bool }

impl Bedingung {
    /// Gilt sie zu (Monat*100+Tag, Minute des Tages) in dieser Lage?
    pub(super) fn gilt(&self, md: u16, minute: u16, lage: &Lage) -> bool {
        let zeit = self.zeit.map(|(a, b)| if a <= b { minute >= a && minute < b } else { minute >= a || minute < b }).unwrap_or(true);
        let datum = self.datum.map(|(a, b)| if a <= b { md >= a && md <= b } else { md >= a || md <= b }).unwrap_or(true);
        zeit && datum
            && self.breite.map(|(v, n)| v.trifft(lage.breite, n)).unwrap_or(true)
            && self.hoehe.map(|(v, n)| v.trifft(lage.hoehe, n)).unwrap_or(true)
            && self.dunkel.map(|d| d == lage.dunkel).unwrap_or(true)
            && (!self.kontrast || lage.kontrast)
            && self.rtl.map(|r| r == lage.rtl).unwrap_or(true)
    }
    /// Haengt sie an der Uhr? (Dann weckt die gui zur vollen Minute.)
    fn nach_uhr(&self) -> bool { self.zeit.is_some() || self.datum.is_some() }
}

/// `<600`, `>=900` (der Vergleich darf auch vom Wert getrennt stehen).
fn vergleich_lesen(t: &str) -> Option<(Vergleich, i32)> {
    let t = t.trim();
    let (v, rest) = if let Some(r) = t.strip_prefix("<=") { (Vergleich::KleinerGleich, r) }
        else if let Some(r) = t.strip_prefix(">=") { (Vergleich::GroesserGleich, r) }
        else if let Some(r) = t.strip_prefix('<') { (Vergleich::Kleiner, r) }
        else if let Some(r) = t.strip_prefix('>') { (Vergleich::Groesser, r) }
        else { return None };
    let n: i32 = rest.trim().trim_end_matches("px").parse().ok()?;
    if n < 0 { return None; }
    Some((v, n))
}

fn uhrzeit_lesen(t: &str) -> Option<u16> {
    let (h, m) = t.trim().split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    if h > 24 || m > 59 || (h == 24 && m > 0) { return None; }
    Some(h * 60 + m)
}
fn tag_lesen(t: &str) -> Option<u16> {
    let (mo, d) = t.trim().split_once('-')?;
    let (mo, d): (u16, u16) = (mo.parse().ok()?, d.parse().ok()?);
    let max = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&mo) || d < 1 || d > max[(mo - 1) as usize] { return None; }
    Some(mo * 100 + d)
}

/// Bedingungen vorn im Kopf einer Regel lesen: (Bedingung, Rest des Kopfs,
/// ihr Text fuer den Inspektor).
fn bedingung_lesen(kopf: &str, zeile: usize) -> Result<(Option<Bedingung>, String, String), String> {
    let mut b = Bedingung::default();
    let mut texte: Vec<String> = Vec::new();
    let mut rest = kopf.trim_start();
    // Ein Wort bis zum naechsten Leerraum nehmen; `nach` steht danach.
    fn nimm<'a>(nach: &mut &'a str) -> &'a str {
        let e = nach.find(char::is_whitespace).unwrap_or(nach.len());
        let a = &nach[..e];
        *nach = nach[e..].trim_start();
        a
    }
    while rest.starts_with('@') {
        // Das Wort endet am Leerraum oder an einem Vergleich (`@breite<600`).
        let ende = rest[1..].find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '=')).map(|p| p + 1).unwrap_or(rest.len());
        let wort = rest[..ende].to_lowercase();
        let mut nach = rest[ende..].trim_start();
        // Bedingungen ohne Wert
        let ohne: Option<fn(&mut Bedingung)> = match wort.as_str() {
            "@dunkel" | "@dark" => Some(|b| b.dunkel = Some(true)),
            "@hell" | "@light" => Some(|b| b.dunkel = Some(false)),
            "@hochkontrast" | "@high-contrast" => Some(|b| b.kontrast = true),
            "@rtl" => Some(|b| b.rtl = Some(true)),
            "@ltr" => Some(|b| b.rtl = Some(false)),
            _ => None,
        };
        if let Some(setzen) = ohne {
            setzen(&mut b);
            texte.push(wort);
            rest = nach;
            continue;
        }
        if matches!(wort.as_str(), "@breite" | "@width" | "@hoehe" | "@height") {
            let mut arg = nimm(&mut nach).to_string();
            if matches!(arg.as_str(), "<" | "<=" | ">" | ">=") { arg.push_str(nimm(&mut nach)); }
            let v = vergleich_lesen(&arg)
                .ok_or_else(|| format!("Zeile {}: {} erwartet einen Vergleich wie < 600 oder >= 900, erhalten '{}'", zeile, wort, arg))?;
            if matches!(wort.as_str(), "@breite" | "@width") { b.breite = Some(v); } else { b.hoehe = Some(v); }
            texte.push(format!("{} {}", wort, arg));
            rest = nach;
            continue;
        }
        let arg = nimm(&mut nach);
        let weiter = nach;
        match wort.as_str() {
            "@zeit" | "@time" => {
                let (a, z) = arg.split_once('-').and_then(|(a, z)| Some((uhrzeit_lesen(a)?, uhrzeit_lesen(z)?)))
                    .ok_or_else(|| format!("Zeile {}: @zeit erwartet von-bis wie 20:00-06:00, erhalten '{}'", zeile, arg))?;
                b.zeit = Some((a, z));
            }
            "@datum" | "@date" => {
                let (a, z) = match arg.split_once("..") {
                    Some((a, z)) => (tag_lesen(a), tag_lesen(z)),
                    None => (tag_lesen(arg), tag_lesen(arg)),
                };
                let (a, z) = a.zip(z).ok_or_else(|| format!("Zeile {}: @datum erwartet Monat-Tag wie 12-24 oder 12-01..12-26, erhalten '{}'", zeile, arg))?;
                b.datum = Some((a, z));
            }
            _ => return Err(format!("Zeile {}: '{}' unbekannt -- vor einer Regel stehen @zeit, @datum, @breite, @hoehe, @dunkel, @hell, @hochkontrast, @rtl oder @ltr", zeile, wort)),
        }
        texte.push(format!("{} {}", wort, arg));
        rest = weiter;
    }
    let bed = if texte.is_empty() { None } else { Some(b) };
    Ok((bed, rest.to_string(), texte.join(" ")))
}

/// Eine gelesene Stildatei.
#[derive(Clone, Debug, Default)]
pub(super) struct Stildatei {
    regeln: Vec<Regel>,
    /// Hat irgendeine Regel Vorfahren? Nur dann muss `stil_pass` die Kette
    /// ueber jedem Widget bauen.
    pub(super) mit_vorfahren: bool,
    /// Haengt eine Regel an einer Bedingung? Dann fragt `stil_pass` Uhr
    /// und Lage.
    pub(super) mit_bedingung: bool,
    /// ... an Zeit oder Datum (dann weckt die gui zur vollen Minute)?
    pub(super) mit_uhr: bool,
    /// ... am hohen Kontrast (dann fragt die gui das System)?
    pub(super) mit_kontrast: bool,
    /// Die Lage, gegen die `aufloesen` gerade gilt (je Fenster gesetzt).
    pub(super) lage: Lage,
    /// Eigene Ablaeufe (`@ablauf name { 0%: x 0; 50%: y -8 }`), ihre Namen
    /// und Schluesselbilder (gui_aussehen.rs).
    pub(super) ablaeufe: Vec<(String, Vec<super::aussehen::Schluessel>)>,
    /// Die Uhr, gegen die Bedingungen gelten (Monat*100+Tag, Minute) --
    /// von `stil_pass` gesetzt.
    pub(super) uhr: (u16, u16),
}

/// Die Aufloesung eines Widgets: je Schicht, was gilt.
pub(super) type StilAufgeloest = [StilWerte; 5];

fn zeile_von(text: &str, pos: usize) -> usize { text[..pos.min(text.len())].matches('\n').count() + 1 }

/// Kommentare (`/* */` und `//` bis zum Zeilenende) durch Leerzeichen
/// ersetzen -- die Zeilen bleiben, damit eine Meldung die richtige nennt.
fn ohne_kommentare(text: &str) -> Result<String, String> {
    let z: Vec<char> = text.chars().collect();
    let mut o = String::with_capacity(text.len());
    let mut i = 0;
    let mut zeile = 1;
    while i < z.len() {
        if z[i] == '/' && z.get(i + 1) == Some(&'*') {
            let start = zeile;
            i += 2;
            o.push_str("  ");
            loop {
                if i >= z.len() { return Err(format!("Zeile {}: Kommentar ohne */", start)); }
                if z[i] == '*' && z.get(i + 1) == Some(&'/') { o.push_str("  "); i += 2; break; }
                if z[i] == '\n' { zeile += 1; o.push('\n'); } else { o.push(' '); }
                i += 1;
            }
        } else if z[i] == '/' && z.get(i + 1) == Some(&'/') {
            while i < z.len() && z[i] != '\n' { o.push(' '); i += 1; }
        } else {
            if z[i] == '\n' { zeile += 1; }
            o.push(z[i]);
            i += 1;
        }
    }
    Ok(o)
}

fn ist_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Ein Selektor: Teile, getrennt durch Leerraum (irgendwo darunter) oder
/// `>` (direkt darunter). Nur der letzte Teil -- das Widget selbst -- darf
/// Zustaende tragen; die Vorfahren beschreiben Behaelter und Fenster.
fn selektor_lesen(s: &str, zeile: usize) -> Result<Selektor, String> {
    let s = s.trim();
    if s.is_empty() { return Err(format!("Zeile {}: leerer Selektor", zeile)); }
    let gesp = s.replace('>', " > ");
    let mut teile: Vec<&str> = Vec::new();
    let mut direkt: Vec<bool> = Vec::new();   // direkt[i]: zwischen teile[i] und teile[i + 1]
    let mut offen = false;
    for t in gesp.split_whitespace() {
        if t == ">" {
            if teile.is_empty() || offen { return Err(format!("Zeile {}: '{}' -- vor '>' fehlt ein Teil", zeile, s)); }
            offen = true;
            continue;
        }
        if !teile.is_empty() { direkt.push(offen); }
        teile.push(t);
        offen = false;
    }
    if offen { return Err(format!("Zeile {}: '{}' -- hinter '>' fehlt ein Teil", zeile, s)); }
    let mut sel = teil_lesen(teile[teile.len() - 1], zeile, true)?;
    for i in (0..teile.len() - 1).rev() {
        let v = teil_lesen(teile[i], zeile, false)?;
        sel.gewicht += v.gewicht;
        sel.vorfahren.push((Teil { art: v.art, klassen: v.klassen, name: v.name }, direkt[i]));
    }
    Ok(sel)
}

/// Ein Teil ohne Leerraum: vorn die Art, dann `.klasse`, `#name`, `:zustand`.
/// `ziel` = der letzte Teil (das Widget); ein Vorfahre darf `window` sein,
/// aber keinen Zustand tragen.
fn teil_lesen(s: &str, zeile: usize, ziel: bool) -> Result<Selektor, String> {
    // In Teile zerlegen: vorn die Art, dann je ein Teil ab . # :
    let mut teile: Vec<(char, String)> = Vec::new();
    let mut akt = (' ', String::new());
    for c in s.chars() {
        if c == '.' || c == '#' || c == ':' {
            teile.push(std::mem::replace(&mut akt, (c, String::new())));
        } else {
            akt.1.push(c);
        }
    }
    teile.push(akt);
    let mut sel = Selektor { art: None, klassen: Vec::new(), name: None, an: false, schicht: BASIS, gewicht: 0,
                             vorfahren: Vec::new() };
    let mut fluechtig = 0;
    for (art, wort) in teile {
        let w = wort.to_lowercase();
        if art == ':' && !ziel {
            return Err(format!("Zeile {}: '{}' -- einen Zustand traegt nur der letzte Teil des Selektors, nicht ein Behaelter darueber", zeile, s));
        }
        match art {
            ' ' => {
                if w.is_empty() || w == "*" { continue; }
                if w == "window" || w == "fenster" {
                    if ziel {
                        return Err(format!("Zeile {}: 'window' gibt es nur als Vorfahre (window#name button) -- das Fenster selbst ist kein Widget", zeile));
                    }
                    sel.art = Some("window".into()); sel.gewicht += 1;
                    continue;
                }
                if Kind::from_str(&w).is_none() {
                    return Err(format!("Zeile {}: eine Widget-Art '{}' gibt es nicht -- die Namen sind die aus der .dhform (button, label, textinput, listbox, ...)", zeile, wort));
                }
                sel.art = Some(w); sel.gewicht += 1;
            }
            '.' => {
                if !ist_name(&wort) { return Err(format!("Zeile {}: Klasse '{}' -- erlaubt sind Buchstaben, Ziffern, _ und -", zeile, wort)); }
                sel.klassen.push(w); sel.gewicht += 10;
            }
            '#' => {
                if !ist_name(&wort) { return Err(format!("Zeile {}: Name '{}' -- erlaubt sind Buchstaben, Ziffern, _ und -", zeile, wort)); }
                if sel.name.is_some() { return Err(format!("Zeile {}: zwei Namen in einem Selektor", zeile)); }
                sel.name = Some(w); sel.gewicht += 100;
            }
            _ => {
                let s2 = match w.as_str() {
                    "hover" | "ueber" => HOVER,
                    "focus" | "fokus" => FOKUS,
                    "active" | "gedrueckt" => AKTIV,
                    "disabled" | "gesperrt" => AUS,
                    "checked" | "an" => { sel.an = true; sel.gewicht += 10; continue; }
                    _ => return Err(format!("Zeile {}: Zustand ':{}' gibt es nicht -- bekannt sind {}", zeile, wort, ZUSTAENDE)),
                };
                fluechtig += 1;
                if fluechtig > 1 {
                    return Err(format!("Zeile {}: hoechstens einer von :hover, :focus, :active, :disabled je Selektor", zeile));
                }
                sel.schicht = s2; sel.gewicht += 10;
            }
        }
    }
    Ok(sel)
}

fn farbe_lesen(wert: &str, zeile: usize, thema: &dyn Fn(&str) -> bool) -> Result<StilFarbe, String> {
    let w = wert.trim();
    if let Some(h) = w.strip_prefix('#') {
        return crate::farbraum::hex_lesen(h).map(StilFarbe::Fest).ok_or_else(|| format!(
            "Zeile {}: '{}' ist keine Farbe -- erwartet #RGB, #RRGGBB, #AARRGGBB oder ein Name des Themas", zeile, w));
    }
    let name = match w.to_lowercase().as_str() { "akzent" => "accent".to_string(), x => x.to_string() };
    if thema(&name) { return Ok(StilFarbe::Thema(name)); }
    Err(format!("Zeile {}: '{}' ist keine Farbe -- erwartet #RGB, #RRGGBB, #AARRGGBB oder ein Name des Themas (accent, text_fg, widget_bg, ...)", zeile, w))
}

/// Ein Anteil wie die Deckkraft: 0..1, oder in Prozent (`30%`) -- intern
/// Prozent. Bis 2026.54 nahm `glanz` eine nackte Zahl 0..100, die Deckkraft
/// der Stildatei 0..1 (Bericht 2, B6).
fn anteil_lesen_stil(wert: &str, zeile: usize, was: &str) -> Result<i32, String> {
    let w = wert.trim();
    if let Some(p) = w.strip_suffix('%') {
        if let Ok(n) = p.trim().parse::<f64>() { if (0.0..=100.0).contains(&n) { return Ok(n.round() as i32); } }
    } else if let Ok(x) = w.parse::<f64>() {
        if (0.0..=1.0).contains(&x) { return Ok((x * 100.0).round() as i32); }
    }
    Err(format!("Zeile {}: {} ist ein Anteil 0..1 oder in Prozent (30%), erhalten '{}'", zeile, was, w))
}

fn zahl_lesen_stil(wert: &str, zeile: usize, was: &str, von: i32, bis: i32) -> Result<i32, String> {
    match wert.trim().parse::<i32>() {
        Ok(n) if (von..=bis).contains(&n) => Ok(n),
        _ => Err(format!("Zeile {}: {} erwartet eine ganze Zahl {}..{}, erhalten '{}'", zeile, was, von, bis, wert.trim())),
    }
}

/// `farbverlauf: #A #B [#C ...] [winkel] [wandert [dauer]]` oder `aus`.
/// Zwei bis sechs Farben (auch Namen des Themas), der Winkel in Grad
/// (0 = nach rechts, 90 = nach unten, `grad` darf dahinter stehen), die
/// Dauer einer Runde in ms oder s (Vorgabe 6 s).
fn farbverlauf_lesen(wert: &str, zeile: usize, thema: &dyn Fn(&str) -> bool) -> Result<Farbverlauf, String> {
    let teile: Vec<&str> = wert.split_whitespace().collect();
    if matches!(teile.as_slice(), [w] if matches!(w.to_lowercase().as_str(), "aus" | "keiner" | "none")) {
        return Ok(Farbverlauf { farben: Vec::new(), winkel: 0, wandert: 0 });
    }
    let fehler = || format!("Zeile {}: farbverlauf erwartet 2 bis 6 Farben, dann wahlweise einen Winkel und 'wandert [dauer]' -- etwa '#FF6B6B #845EC2 45 wandert 6s', erhalten '{}'", zeile, wert.trim());
    let mut farben = Vec::new();
    let mut winkel: Option<i32> = None;
    let mut wandert = 0;
    let mut k = 0;
    while k < teile.len() {
        let t = teile[k].to_lowercase();
        if t == "wandert" || t == "wandern" || t == "moving" {
            wandert = 6000;
            if let Some(d) = teile.get(k + 1) {
                if let Some(ms) = dauer_lesen(d) {
                    if !(500..=60000).contains(&ms) {
                        return Err(format!("Zeile {}: farbverlauf: eine Runde dauert 500 ms bis 60 s, erhalten '{}'", zeile, d));
                    }
                    wandert = ms;
                    k += 1;
                }
            }
        } else if let Some(n) = t.trim_end_matches("grad").trim_end_matches("deg").parse::<i32>().ok().filter(|_| winkel.is_none() && !farben.is_empty()) {
            winkel = Some(n.rem_euclid(360));
        } else if wandert == 0 && winkel.is_none() {
            farben.push(farbe_lesen(teile[k], zeile, thema).map_err(|_| fehler())?);
        } else {
            return Err(fehler());
        }
        k += 1;
    }
    if !(2..=6).contains(&farben.len()) { return Err(fehler()); }
    Ok(Farbverlauf { farben, winkel: winkel.unwrap_or(0), wandert })
}

/// `nebel: 12%` oder `nebel: 12% #73F2D9` (Staerke 0..40 %, Farbe sonst die
/// des Themas `nebel`), `nebel: aus`.
fn nebel_lesen(wert: &str, zeile: usize, thema: &dyn Fn(&str) -> bool) -> Result<(i32, Option<StilFarbe>), String> {
    let teile: Vec<&str> = wert.split_whitespace().collect();
    let fehler = || format!("Zeile {}: nebel erwartet eine Staerke 0..40 % und wahlweise eine Farbe -- etwa '12%' oder '12% #73F2D9', oder 'aus'; erhalten '{}'", zeile, wert.trim());
    match teile.as_slice() {
        [w] if matches!(w.to_lowercase().as_str(), "aus" | "keiner" | "none") => Ok((0, None)),
        [n] | [n, _] => {
            let staerke: i32 = n.trim_end_matches('%').parse().map_err(|_| fehler())?;
            if !(0..=40).contains(&staerke) { return Err(fehler()); }
            let farbe = match teile.get(1) { Some(f) => Some(farbe_lesen(f, zeile, thema).map_err(|_| fehler())?), None => None };
            Ok((staerke, farbe))
        }
        _ => Err(fehler()),
    }
}

/// `6000`, `6000ms` oder `6s` in Millisekunden.
/// Eine Dauer der Stildatei: `200`, `200ms`, `0.2s` (auch `0,2s`) -> ms.
/// EIN Leser fuer uebergang, gleiten, farbverlauf ... wandert und
/// animation; bis 2026.54 nahmen nur farbverlauf und animation Sekunden
/// an, `uebergang: 0.2s` war ein Fehler (Bericht 2, B3).
pub(super) fn dauer_lesen(s: &str) -> Option<i32> {
    let s = s.trim().to_lowercase().replace(',', ".");
    let (zahl, faktor) = if let Some(v) = s.strip_suffix("ms") { (v.to_string(), 1.0) }
        else if let Some(v) = s.strip_suffix('s') { (v.to_string(), 1000.0) }
        else { (s.clone(), 1.0) };
    let x = zahl.trim().parse::<f64>().ok().filter(|x| x.is_finite())?;
    let ms = (x * faktor).round();
    if ms.abs() > i32::MAX as f64 { return None; }
    Some(ms as i32)
}

/// `dauer_lesen` mit Grenzen und der gewohnten Meldung.
fn dauer_stil(s: &str, zeile: usize, was: &str, von: i32, bis: i32) -> Result<i32, String> {
    match dauer_lesen(s) {
        Some(ms) if (von..=bis).contains(&ms) => Ok(ms),
        Some(_) => Err(format!("Zeile {}: {} muss zwischen {} und {} ms liegen, erhalten '{}'", zeile, was, von, bis, s.trim())),
        None => Err(format!("Zeile {}: {} erwartet eine Dauer (200, 200ms oder 0.2s), erhalten '{}'", zeile, was, s.trim())),
    }
}

/// `schatten: weich` oder `schatten: dx dy weich [farbe]`.
fn schatten_lesen(wert: &str, zeile: usize, thema: &dyn Fn(&str) -> bool) -> Result<Schatten, String> {
    let teile: Vec<&str> = wert.split_whitespace().collect();
    let zahl = |s: &str, was: &str, von: i32, bis: i32| zahl_lesen_stil(s, zeile, was, von, bis);
    match teile.len() {
        1 => {
            let w = zahl(teile[0], "schatten", 0, 32)?;
            Ok(Schatten { dx: 0, dy: if w > 0 { (w / 3).max(1) } else { 0 }, weich: w, farbe: None })
        }
        3 | 4 => Ok(Schatten {
            dx: zahl(teile[0], "schatten (dx)", -32, 32)?,
            dy: zahl(teile[1], "schatten (dy)", -32, 32)?,
            weich: zahl(teile[2], "schatten (weich)", 0, 32)?,
            farbe: match teile.get(3) { Some(f) => Some(farbe_lesen(f, zeile, thema)?), None => None },
        }),
        _ => Err(format!("Zeile {}: schatten erwartet 'weich' oder 'dx dy weich [farbe]', erhalten '{}'", zeile, wert)),
    }
}

/// Eine Stildatei lesen. `thema` sagt, ob ein Name eine Farbe des Themas ist.
pub(super) fn lesen(text: &str, thema: &dyn Fn(&str) -> bool) -> Result<Stildatei, String> {
    let t = ohne_kommentare(text)?;
    let mut regeln = Vec::new();
    let mut pos = 0;
    // Erst die Namen eigener Ablaeufe -- eine Regel darf einen nennen, der
    // weiter unten steht.
    let ablauf_namen: Vec<String> = t.match_indices("@ablauf").filter_map(|(p, _)| {
        t[p + 7..].split(|c: char| c.is_whitespace() || c == '{').find(|x| !x.is_empty()).map(|n| n.to_lowercase())
    }).collect();
    let mut ablaeufe: Vec<(String, Vec<super::aussehen::Schluessel>)> = Vec::new();
    while let Some(rel) = t[pos..].find('{') {
        let auf = pos + rel;
        let kopf = &t[pos..auf];
        if kopf.contains('}') { return Err(format!("Zeile {}: '}}' ohne '{{'", zeile_von(&t, pos + kopf.find('}').unwrap()))); }
        let zu = match t[auf + 1..].find('}') {
            Some(r) => auf + 1 + r,
            None => return Err(format!("Zeile {}: '{{' ohne '}}'", zeile_von(&t, auf))),
        };
        let rumpf = &t[auf + 1..zu];
        if rumpf.contains('{') { return Err(format!("Zeile {}: '{{' im Rumpf -- Regeln lassen sich nicht schachteln", zeile_von(&t, auf + 1 + rumpf.find('{').unwrap()))); }
        // Kopfzeile: die erste nicht leere Zeile vor der Klammer.
        let kopf_zeile = zeile_von(&t, pos + kopf.len() - kopf.trim_start().len());
        if let Some(name) = kopf.trim().strip_prefix("@ablauf") {
            let name = name.trim().to_lowercase();
            if name.is_empty() || !ist_name(&name) { return Err(format!("Zeile {}: @ablauf braucht einen Namen (Buchstaben, Ziffern, _ und -)", kopf_zeile)); }
            if super::aussehen::ARTEN.contains(&name.as_str()) { return Err(format!("Zeile {}: @ablauf '{}' -- den Namen hat schon eine eingebaute Animation", kopf_zeile, name)); }
            let schluessel = super::aussehen::ablauf_lesen(rumpf, kopf_zeile, |o| zeile_von(&t, auf + 1 + o))?;
            ablaeufe.push((name, schluessel));
            pos = zu + 1;
            continue;
        }
        let (bed, kopf, bed_text) = bedingung_lesen(kopf, kopf_zeile)?;
        let kopf = kopf.as_str();
        let selektoren: Vec<(Selektor, String)> = kopf.split(',')
            .map(|s| selektor_lesen(s, kopf_zeile).map(|sel| (sel, s.split_whitespace().collect::<Vec<_>>().join(" "))))
            .collect::<Result<_, _>>()?;
        let mit_zustand = selektoren.iter().any(|(s, _)| s.schicht != BASIS);
        let mut werte = StilWerte::default();
        let mut off = auf + 1;
        for decl in rumpf.split(|c| c == ';' || c == '\n') {
            let zeile = zeile_von(&t, off);
            off += decl.len() + 1;
            let d = decl.trim();
            if d.is_empty() { continue; }
            let (name, wert) = d.split_once(':').ok_or_else(|| format!("Zeile {}: '{}' -- erwartet eigenschaft: wert", zeile, d))?;
            let name = name.trim().to_lowercase();
            let wert = wert.trim();
            let form = matches!(name.as_str(), "abstand" | "padding" | "innenabstand" | "randbreite" | "border-width"
                | "border_width" | "schatten" | "shadow" | "verlauf" | "gradient" | "farbverlauf" | "fill-gradient" | "nebel" | "mist" | "glanz" | "gloss" | "fase" | "bevel"
                | "uebergang" | "transition" | "form" | "shape" | "gleiten" | "layout-transition" | "unschaerfe" | "blur");
            if form && mit_zustand {
                return Err(format!("Zeile {}: '{}' gilt nur in Regeln ohne :hover, :focus, :active, :disabled -- eine Form, die mit dem Zustand springt, waere ein Wackeln", zeile, name));
            }
            match name.as_str() {
                "bg" | "hintergrund" | "background" => werte.farben.push(("bg".into(), farbe_lesen(wert, zeile, thema)?)),
                "fg" | "farbe" | "text" | "color" => werte.farben.push(("fg".into(), farbe_lesen(wert, zeile, thema)?)),
                "border" | "rand" => werte.farben.push(("border".into(), farbe_lesen(wert, zeile, thema)?)),
                "accent" | "akzent" => werte.farben.push(("accent".into(), farbe_lesen(wert, zeile, thema)?)),
                "radius" | "rundung" => werte.radius = Some(zahl_lesen_stil(wert, zeile, "radius", 0, 64)?),
                "groesse" | "size" | "schriftgroesse" => werte.groesse = Some(zahl_lesen_stil(wert, zeile, "groesse", 4, 200)?),
                "stil" | "style" | "schriftstil" => werte.stil = Some(crate::schnitt::stil_parsen(wert)
                    .map_err(|e| format!("Zeile {}: {}", zeile, e))?),
                "abstand" | "padding" | "innenabstand" => {
                    let teile: Vec<&str> = wert.split_whitespace().collect();
                    let v = match teile.as_slice() {
                        [a] => { let n = zahl_lesen_stil(a, zeile, "abstand", 0, 40)?; (n, n) }
                        [a, b] => (zahl_lesen_stil(a, zeile, "abstand", 0, 40)?, zahl_lesen_stil(b, zeile, "abstand", 0, 40)?),
                        _ => return Err(format!("Zeile {}: abstand erwartet eine oder zwei Zahlen (senkrecht waagerecht), erhalten '{}'", zeile, wert)),
                    };
                    werte.abstand = Some(v);
                }
                "randbreite" | "border-width" | "border_width" => werte.randbreite = Some(zahl_lesen_stil(wert, zeile, "randbreite", 0, 8)?),
                "schatten" | "shadow" => werte.schatten = Some(schatten_lesen(wert, zeile, thema)?),
                "verlauf" | "gradient" => werte.verlauf = Some(zahl_lesen_stil(wert, zeile, "verlauf", 0, 64)?),
                "farbverlauf" | "fill-gradient" => werte.farbverlauf = Some(farbverlauf_lesen(wert, zeile, thema)?),
                "nebel" | "mist" => werte.nebel = Some(nebel_lesen(wert, zeile, thema)?),
                "glanz" | "gloss" => werte.glanz = Some(anteil_lesen_stil(wert, zeile, "glanz")?),
                "fase" | "bevel" => werte.fase = Some(zahl_lesen_stil(wert, zeile, "fase", 0, 1)?),
                "uebergang" | "transition" => {
                    let (alle, je) = uebergang_lesen(wert, zeile)?;
                    if alle.is_some() { werte.uebergang = alle; }
                    for (k, d) in je { werte.uebergang_je.retain(|(x, _)| *x != k); werte.uebergang_je.push((k, d)); }
                }
                "form" | "shape" => {
                    let f = super::gui_wort(wert.trim().trim_matches('"'));
                    let n = super::aussehen::FORMEN.iter().position(|x| !x.is_empty() && *x == f)
                        .ok_or_else(|| format!("Zeile {}: form '{}' unbekannt -- rechteck, pille, kreis, raute, bild", zeile, wert))?;
                    werte.form = Some(n as u8);
                }
                "bild" | "image" => werte.bild = super::aussehen::bild_lesen(wert, zeile)?,
                "griff" | "handle-image" => werte.griff = super::aussehen::bild_lesen(wert, zeile)?,
                "bildrand" | "image-border" => werte.bildrand = Some(zahl_lesen_stil(wert, zeile, "bildrand", 0, 200)?),
                "animation" => werte.animation = Some(super::aussehen::anim_lesen(wert, zeile, &ablauf_namen)?),
                "unschaerfe" | "blur" => werte.unschaerfe = Some(zahl_lesen_stil(wert, zeile, "unschaerfe", 0, 40)?),
                "gleiten" | "layout-transition" => {
                    werte.gleiten = Some(dauer_stil(wert, zeile, "gleiten", 0, 2000)?);
                }
                "klang" | "sound" => werte.klang = Some(super::effekte::klang_lesen(wert, zeile)?),
                "effekt" | "effect" => werte.effekt = Some(super::effekte::effekt_lesen(wert, zeile)?),
                _ => return Err(format!("Zeile {}: Eigenschaft '{}' gibt es nicht -- bekannt sind {}", zeile, name, EIGENSCHAFTEN)),
            }
        }
        for (sel, k) in selektoren {
            let kopf = if bed_text.is_empty() { k } else { format!("{} {}", bed_text, k) };
            regeln.push(Regel { sel, werte: werte.clone(), zeile: kopf_zeile, kopf, bed });
        }
        pos = zu + 1;
    }
    if !t[pos..].trim().is_empty() {
        let rest = t[pos..].trim_start();
        return Err(format!("Zeile {}: '{}' -- eine Regel braucht einen Rumpf in {{ }}", zeile_von(&t, t.len() - rest.len()), rest.lines().next().unwrap_or("").trim()));
    }
    let mit_vorfahren = regeln.iter().any(|r: &Regel| !r.sel.vorfahren.is_empty());
    let mit_bedingung = regeln.iter().any(|r: &Regel| r.bed.is_some());
    let mit_uhr = regeln.iter().any(|r: &Regel| r.bed.map(|b| b.nach_uhr()).unwrap_or(false));
    let mit_kontrast = regeln.iter().any(|r: &Regel| r.bed.map(|b| b.kontrast).unwrap_or(false));
    Ok(Stildatei { regeln, mit_vorfahren, mit_bedingung, mit_uhr, mit_kontrast, lage: Lage::default(), uhr: (0, 0), ablaeufe })
}

impl Stildatei {
    /// Aufloesen fuer ein Widget dieser Art mit diesen Klassen; `kette` sind
    /// seine Behaelter und das Fenster, das naechste zuerst.
    pub(super) fn aufloesen(&self, art: &str, klassen: &[String], name: &str, an: bool, kette: &[Glied]) -> StilAufgeloest {
        let mut o: StilAufgeloest = Default::default();
        for r in self.passend(art, klassen, name, an, kette, &self.lage) { o[r.sel.schicht].uebernehmen(&r.werte); }
        o
    }
    /// Die Regeln, die auf ein Widget passen, in der Reihenfolge, in der sie
    /// wirken (Gewicht, dann Stelle) -- die EINE Pruefung fuer Aufloesen
    /// und Inspektor.
    fn passend(&self, art: &str, klassen: &[String], name: &str, an: bool, kette: &[Glied], lage: &Lage) -> Vec<&Regel> {
        let mut passend: Vec<(u32, usize, &Regel)> = self.regeln.iter().enumerate().filter(|(_, r)| {
            let s = &r.sel;
            s.art.as_ref().map(|a| a == art).unwrap_or(true)
                && s.klassen.iter().all(|k| klassen.iter().any(|x| x == k))
                && s.name.as_ref().map(|n| n == name).unwrap_or(true)
                && (!s.an || an)
                && vorfahren_passen(&s.vorfahren, kette)
                && r.bed.map(|b| b.gilt(self.uhr.0, self.uhr.1, lage)).unwrap_or(true)
        }).map(|(i, r)| (r.sel.gewicht, i, r)).collect();
        passend.sort_by_key(|(g, i, _)| (*g, *i));
        passend.into_iter().map(|(_, _, r)| r).collect()
    }
    /// Welche Bedingungen gelten gerade (je Regel mit Bedingung, in der
    /// Reihenfolge der Datei)? Aendert sich das, loest `stil_pass` neu auf.
    pub(super) fn bedingungen_jetzt(&self, md: u16, minute: u16, lage: &Lage) -> Vec<bool> {
        self.regeln.iter().filter_map(|r| r.bed.map(|b| b.gilt(md, minute, lage))).collect()
    }
    /// Fuer den Inspektor: (Zeile, Selektor, Schicht) je passender Regel.
    pub(super) fn passend_kurz(&self, art: &str, klassen: &[String], name: &str, an: bool, kette: &[Glied], lage: &Lage) -> Vec<(usize, String, usize)> {
        self.passend(art, klassen, name, an, kette, lage).into_iter().map(|r| (r.zeile, r.kopf.clone(), r.sel.schicht)).collect()
    }
}

impl Gui {
    // ================================================================ Befehle
    /// GUI_STYLESHEET(text$): eine Stildatei setzen ("" = keine).
    pub fn stylesheet(&mut self, text: &str) -> Result<(), String> {
        self.stil_beob = None;
        self.stil_fehler.clear();
        self.stil_quelle = "GUI_STYLESHEET".into();
        self.stylesheet_aus(text, "GUI_STYLESHEET")
    }
    /// GUI_STYLESHEET_LOAD(pfad$ [, beobachten]): mit beobachten liest die
    /// gui die Datei jede halbe Sekunde (Uhr der gui) und uebernimmt sie,
    /// sobald sie sich geaendert hat -- ein Fehler darin laesst die alte
    /// gelten und steht in GUI_STYLESHEET_ERROR$ (und als Toast).
    pub fn stylesheet_load(&mut self, pfad: &str, beobachten: bool) -> Result<(), String> {
        let text = crate::builtins::text_lesen(pfad, None, "GUI_STYLESHEET_LOAD")?;
        let pfad = &crate::builtins::resolve_asset_path(pfad);
        self.stylesheet_aus(&text, &format!("GUI_STYLESHEET_LOAD ({})", pfad))?;
        self.stil_fehler.clear();
        self.stil_quelle = pfad.to_string();
        self.stil_beob = if beobachten { Some((pfad.to_string(), text, self.uhr)) } else { None };
        Ok(())
    }
    /// GUI_STYLESHEET_CLOCK(zeit$): die Uhr fuer `@zeit`/`@datum` festhalten
    /// -- "12-24", "21:30", "12-24 21:30" oder "2026-12-24 21:30"; ein
    /// fehlender Teil kommt von der echten Uhr. "" = wieder die echte Uhr.
    /// Neu aufgeloest wird im naechsten GUI_UPDATE, wenn eine Bedingung
    /// umschlaegt -- derselbe Weg wie bei der echten Uhr.
    pub fn stylesheet_clock(&mut self, text: &str) -> Result<(), String> {
        let t = text.trim();
        if t.is_empty() { self.stil_uhr_fest = None; return Ok(()); }
        let mut md = None;
        let mut minute = None;
        for teil in t.split_whitespace() {
            if teil.contains(':') {
                minute = Some(uhrzeit_lesen(teil).filter(|&m| m < 24 * 60).ok_or_else(|| format!("GUI_STYLESHEET_CLOCK: Uhrzeit '{}' -- erwartet HH:MM", teil))?);
            } else {
                // "2026-12-24" oder "12-24"
                let ohne_jahr = if teil.matches('-').count() == 2 { teil.splitn(2, '-').nth(1).unwrap_or("") } else { teil };
                md = Some(tag_lesen(ohne_jahr).ok_or_else(|| format!("GUI_STYLESHEET_CLOCK: Datum '{}' -- erwartet MM-TT oder JJJJ-MM-TT", teil))?);
            }
        }
        self.stil_uhr_fest = Some((md, minute));
        Ok(())
    }
    /// Die Uhr der Stildatei: (Monat*100+Tag, Minute des Tages).
    pub(super) fn stil_uhr_jetzt(&self) -> (u16, u16) {
        let (_, mo, d, h, mi, _) = crate::builtins::local_datetime();
        let echt = ((mo * 100 + d) as u16, (h * 60 + mi) as u16);
        match self.stil_uhr_fest {
            Some((md, minute)) => (md.unwrap_or(echt.0), minute.unwrap_or(echt.1)),
            None => echt,
        }
    }

    /// GUI_STYLESHEET_ERROR$(): der Fehler beim letzten Neuladen ("" = gut).
    pub fn stylesheet_error(&self) -> String { self.stil_fehler.clone() }

    /// In GUI_UPDATE: eine beobachtete Stildatei neu lesen, wenn sie sich
    /// geaendert hat.
    pub(super) fn stil_beobachten(&mut self) {
        let Some((pfad, alt, zuletzt)) = self.stil_beob.as_ref() else { return };
        if self.uhr - zuletzt < 0.5 { return; }
        let pfad = pfad.clone();
        let neu = std::fs::read_to_string(&pfad);
        let gleich = neu.as_ref().map(|t| t == alt).unwrap_or(true);
        if let Some(b) = self.stil_beob.as_mut() { b.2 = self.uhr; }
        if gleich { return; }
        let text = neu.unwrap_or_default();
        if let Some(b) = self.stil_beob.as_mut() { b.1 = text.clone(); }
        match self.stylesheet_aus(&text, &format!("GUI_STYLESHEET_LOAD ({})", pfad)) {
            Ok(()) => self.stil_fehler.clear(),
            Err(e) => {
                eprintln!("{}", e);
                // Sichtbar, wo man gerade hinschaut: als Toast im obersten Fenster.
                if let Some(&wi) = self.z_order.iter().rev().find(|&&wi| self.windows[wi].alive && self.windows[wi].visible) {
                    let _ = self.toast(wi as i64, e.clone(), "fehler", 6000.0);
                }
                self.stil_fehler = e;
            }
        }
    }
    fn stylesheet_aus(&mut self, text: &str, f: &str) -> Result<(), String> {
        let thema = |n: &str| self.theme.contains_key(n);
        let datei = lesen(text, &thema).map_err(|e| format!("{}: {}", f, e))?;
        self.stil = if datei.regeln.is_empty() { None } else { Some(Box::new(datei)) };
        self.stil_stand += 1;
        Ok(())
    }
    pub fn set_name(&mut self, h: i64, name: &str) -> Result<(), String> {
        if !name.is_empty() && !ist_name(name) {
            return Err(format!("GUI_SET_NAME: Name '{}' -- erlaubt sind Buchstaben, Ziffern, _ und -", name));
        }
        let w = self.wdg_mut(h, "GUI_SET_NAME")?;
        w.name = name.to_lowercase();
        w.stil_key = None;
        Ok(())
    }
    pub fn get_name(&self, h: i64) -> Result<String, String> {
        Ok(self.wdg(h, "GUI_GET_NAME$")?.name.clone())
    }
    pub fn add_class(&mut self, h: i64, k: &str) -> Result<(), String> {
        if !ist_name(k) { return Err(format!("GUI_ADD_CLASS: Klasse '{}' -- erlaubt sind Buchstaben, Ziffern, _ und -", k)); }
        let w = self.wdg_mut(h, "GUI_ADD_CLASS")?;
        let k = k.to_lowercase();
        if !w.klassen.contains(&k) { w.klassen.push(k); w.stil_key = None; }
        Ok(())
    }
    pub fn remove_class(&mut self, h: i64, k: &str) -> Result<(), String> {
        let w = self.wdg_mut(h, "GUI_REMOVE_CLASS")?;
        let k = k.to_lowercase();
        let n = w.klassen.len();
        w.klassen.retain(|x| *x != k);
        if w.klassen.len() != n { w.stil_key = None; }
        Ok(())
    }
    pub fn has_class(&self, h: i64, k: &str) -> Result<bool, String> {
        let w = self.wdg(h, "GUI_HAS_CLASS")?;
        let k = k.to_lowercase();
        Ok(w.klassen.contains(&k) || (w.kind == Kind::Button && KNOPF_ARTEN.get(w.variante as usize) == Some(&k.as_str())))
    }

    // ================================================================ je Bild
    /// Am Ende von GUI_UPDATE: jedes Widget, bei dem sich etwas geaendert
    /// hat, neu aufloesen.
    pub(super) fn stil_pass(&mut self) {
        // Regeln nach Zeit und Datum: die Uhr stellen; schlaegt eine
        // Bedingung um, gilt die Stildatei als neu (stil_stand).
        let mit_bedingung = self.stil.as_ref().map(|d| d.mit_bedingung).unwrap_or(false);
        if mit_bedingung {
            // Zur naechsten vollen Minute kann eine Bedingung umschlagen.
            if self.stil_uhr_fest.is_none() && self.stil.as_ref().map(|d| d.mit_uhr).unwrap_or(false) {
                let s = crate::builtins::local_datetime().5 as f64;
                self.bild_in((60.0 - s).max(0.5));
            }
            if self.stil.as_ref().map(|d| d.mit_kontrast).unwrap_or(false) { self.kontrast_pass(); }
            let (md, minute) = self.stil_uhr_jetzt();
            let datei = self.stil.as_mut().unwrap();
            datei.uhr = (md, minute);
        }
        // Was fuer alle Fenster gleich ist: Thema und Kontrast.
        let dunkel = self.thema_dunkel();
        let kontrast = self.hoch_kontrast;
        let Some(datei) = self.stil.as_mut() else {
            for win in self.windows.iter_mut() { for w in win.widgets.iter_mut() { w.stil_auf = None; w.stil_key = None; } }
            return;
        };
        let stand = self.stil_stand;
        let mit_vorfahren = datei.mit_vorfahren;
        for win in self.windows.iter_mut() {
            // Die Ketten ueber den Widgets -- nur, wenn eine Regel danach
            // fragt. Ein Hash der Kette steht im Schluessel: aendert sich
            // eine Klasse weiter oben oder zieht ein Widget in einen anderen
            // Behaelter, wird neu aufgeloest, ohne dass jede Stelle, die das
            // tut, daran denken muss.
            let ketten: Vec<Vec<Glied>> = if mit_vorfahren { Self::ketten(win) } else { Vec::new() };
            // Die Lage dieses Fensters; welche Bedingungen hier gelten, steht
            // als Hash im Schluessel -- schlaegt eine um (das Fenster wird
            // schmal, das Thema dunkel), loest es neu auf.
            datei.lage = Lage { breite: win.w, hoehe: win.h, dunkel, kontrast, rtl: win.rtl };
            let bhash = if mit_bedingung {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                datei.bedingungen_jetzt(datei.uhr.0, datei.uhr.1, &datei.lage).hash(&mut h);
                h.finish()
            } else { 0 };
            for (i, w) in win.widgets.iter_mut().enumerate() {
                if !w.alive { continue; }
                let kette: &[Glied] = ketten.get(i).map(|k| k.as_slice()).unwrap_or(&[]);
                let khash = if kette.is_empty() { 0 } else {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    kette.hash(&mut h);
                    h.finish()
                } ^ bhash.rotate_left(29);
                let key = (stand, w.checked, w.enabled, w.variante, khash);
                if w.stil_key == Some(key) { continue; }
                let mut kl = w.klassen.clone();
                if w.kind == Kind::Button {
                    if let Some(a) = KNOPF_ARTEN.get(w.variante as usize) { kl.push(a.to_string()); }
                }
                let auf = datei.aufloesen(w.kind.as_str(), &kl, &w.name, w.checked, kette);
                w.stil_auf = if auf.iter().all(|s| *s == StilWerte::default()) { None } else { Some(Box::new(auf)) };
                w.stil_key = Some(key);
            }
        }
    }
    /// Ist das Thema der gui dunkel? (Leuchtdichte des Fenstergrunds)
    pub(super) fn thema_dunkel(&self) -> bool { super::leuchtdichte(self.th("win_bg")) < 0.2 }

    /// Die Lage eines Fensters fuer die Bedingungen der Stildatei.
    pub(super) fn stil_lage(&self, wi: usize) -> Lage {
        let win = &self.windows[wi];
        Lage { breite: win.w, hoehe: win.h, dunkel: self.thema_dunkel(), kontrast: self.hoch_kontrast, rtl: win.rtl }
    }

    /// Hoher Kontrast: eingestellt oder vom System (GUI_SET_CONTRAST).
    pub(super) fn kontrast_pass(&mut self) {
        self.hoch_kontrast = match self.kontrast_modus {
            1 => true,
            2 => false,
            _ => crate::systemaussehen::hoher_kontrast(),
        };
    }
    /// GUI_SET_CONTRAST(modus$): "system" (Vorgabe), "hoch", "normal".
    pub fn set_contrast(&mut self, modus: &str) -> Result<(), String> {
        self.kontrast_modus = match modus.trim().to_lowercase().as_str() {
            "system" | "" => 0,
            "hoch" | "high" | "an" | "on" => 1,
            "normal" | "aus" | "off" => 2,
            _ => return Err(format!("GUI_SET_CONTRAST: '{}' -- erwartet \"system\", \"hoch\" oder \"normal\"", modus)),
        };
        self.kontrast_pass();
        Ok(())
    }
    /// GUI_HIGH_CONTRAST(): gilt gerade hoher Kontrast?
    pub fn high_contrast(&mut self) -> bool { self.kontrast_pass(); self.hoch_kontrast }

    /// Je Widget die Kette seiner Behaelter bis zum Fenster, das naechste
    /// zuerst. Behaelter ist, wer Kinder fuehrt: ein Layout (seine Kinder-
    /// liste), sonst Reiterwerk/Akkordeon/Assistent (`tc_von`) und das
    /// rollende Panel (`panel_von`) -- beide je Bild nachgefuehrt.
    pub(super) fn ketten(win: &Window) -> Vec<Vec<Glied>> {
        let n = win.widgets.len();
        let mut eltern = vec![-1i32; n];
        for (j, w) in win.widgets.iter().enumerate() {
            if !w.alive { continue; }
            if let Some(l) = w.layout.as_ref() {
                for &(k, _) in &l.kinder { if k >= 0 && (k as usize) < n && k as usize != j { eltern[k as usize] = j as i32; } }
            }
        }
        for (i, w) in win.widgets.iter().enumerate() {
            if eltern[i] >= 0 { continue; }
            if w.tc_von >= 0 && w.tc_von as usize != i { eltern[i] = w.tc_von; }
            else if w.panel_von >= 0 && w.panel_von as usize != i { eltern[i] = w.panel_von; }
        }
        let glied = |w: &Widget| Glied { art: w.kind.as_str().to_string(), klassen: w.klassen.clone(), name: w.name.clone() };
        let fenster = Glied { art: "window".into(), klassen: Vec::new(), name: win.name.clone() };
        (0..n).map(|i| {
            let mut k = Vec::new();
            let mut p = eltern[i];
            // Hoechstens 32 Stufen -- ein Kreis waere ein Fehler anderswo,
            // darf hier aber nicht haengen.
            while p >= 0 && k.len() < 32 {
                k.push(glied(&win.widgets[p as usize]));
                p = eltern[p as usize];
            }
            k.push(fenster.clone());
            k
        }).collect()
    }
    /// GUI_WINDOW_RTL(win, an): rechts nach links -- die Widgets gespiegelt,
    /// die Menueleiste von rechts.
    pub fn window_rtl(&mut self, h: i64, an: bool) -> Result<(), String> {
        self.win_mut(h, "GUI_WINDOW_RTL")?.rtl = an;
        Ok(())
    }
    /// GUI_WINDOW_BACKGROUND(win, an): das Fenster bleibt hinter allen
    /// anderen, auch wenn man hineinklickt oder GUI_WINDOW_FRONT ruft.
    pub fn window_background(&mut self, h: i64, an: bool) -> Result<(), String> {
        self.win_mut(h, "GUI_WINDOW_BACKGROUND")?.hinten = an;
        self.hinten_ordnen();
        Ok(())
    }
    pub fn window_is_background(&self, h: i64) -> Result<bool, String> {
        self.windows.get(h as usize).filter(|_| h >= 0).map(|w| w.hinten)
            .ok_or_else(|| crate::handle::ungueltig("GUI_WINDOW_IS_BACKGROUND", "GUI_WINDOW", h))
    }
    pub fn window_is_rtl(&self, h: i64) -> Result<bool, String> {
        self.windows.get(h as usize).map(|w| w.rtl).ok_or_else(|| crate::handle::ungueltig("GUI_WINDOW_IS_RTL", "GUI_WINDOW", h))
    }
    /// GUI_WINDOW_SET_NAME(win, name$): ein Name fuer `window#name` in der
    /// Stildatei.
    pub fn window_set_name(&mut self, h: i64, name: &str) -> Result<(), String> {
        if !name.is_empty() && !ist_name(name) {
            return Err(format!("GUI_WINDOW_SET_NAME: Name '{}' -- erlaubt sind Buchstaben, Ziffern, _ und -", name));
        }
        self.win_mut(h, "GUI_WINDOW_SET_NAME")?.name = name.to_lowercase();
        self.stil_stand += 1;
        Ok(())
    }
    pub fn window_get_name(&self, h: i64) -> Result<String, String> {
        self.windows.get(h as usize).map(|w| w.name.clone())
            .ok_or_else(|| crate::handle::ungueltig("GUI_WINDOW_GET_NAME$", "GUI_WINDOW", h))
    }

    // ================================================================ Zeichnen
    fn stil_wert(&self, f: &StilFarbe) -> i64 {
        match f { StilFarbe::Fest(c) => *c, StilFarbe::Thema(n) => self.th(n) }
    }
    /// Die Farbe einer Rolle aus der Schicht `s` der Stildatei.
    pub(super) fn stil_farbe(&self, w: &Widget, rolle: &str, s: usize) -> Option<i64> {
        w.stil_auf.as_ref()?.get(s)?.farbe(rolle).map(|f| self.stil_wert(f))
    }
    /// Die eigene Farbe einer Rolle OHNE Zustaende: GUI_SET_COLOR, sonst die
    /// Grundschicht der Stildatei.
    pub(super) fn eigen(&self, w: &Widget, rolle: &str) -> Option<i64> {
        w.ov.get(rolle).copied().or_else(|| self.stil_farbe(w, rolle, BASIS))
    }
    /// Eine Farbe samt Zustaenden: `basis` ist, was ohne die Stildatei gaelte;
    /// Hover, Fokus und Druck blenden ueber die Uebergaenge des Widgets ein,
    /// ein gesperrtes Widget nimmt seine eigene Farbe.
    pub(super) fn stil_misch(&self, w: &Widget, rolle: &str, basis: i64) -> i64 {
        if w.ov.contains_key(rolle) || w.stil_auf.is_none() { return basis; }
        if !w.enabled {
            if let Some(c) = self.stil_farbe(w, rolle, AUS) { return c; }
            return basis;
        }
        let mut c = basis;
        if let Some(h) = self.stil_farbe(w, rolle, HOVER) { c = mischen(c, h, Self::rolle_t(w, rolle, 0)); }
        if let Some(f) = self.stil_farbe(w, rolle, FOKUS) { c = mischen(c, f, Self::rolle_t(w, rolle, 1)); }
        if let Some(a) = self.stil_farbe(w, rolle, AKTIV) { c = mischen(c, a, Self::rolle_t(w, rolle, 2)); }
        c
    }
    /// GUI_GET_COLOR(wdg, rolle$): die Farbe, die GUI_SET_COLOR oder die
    /// Stildatei im JETZIGEN Zustand vorgeben (ohne Ueberblenden), -1 = das
    /// Thema entscheidet.
    pub fn get_color(&self, h: i64, rolle: &str) -> Result<i64, String> {
        let rolle = rolle.to_lowercase();
        if !matches!(rolle.as_str(), "bg" | "fg" | "border" | "accent" | "hover" | "pressed") {
            return Err(format!("GUI_GET_COLOR: Rolle '{}' gibt es nicht -- bg, fg, border, accent, hover oder pressed", rolle));
        }
        let (wi, i) = Self::dec_widget(h);
        let w = self.wdg(h, "GUI_GET_COLOR")?;
        if let Some(c) = w.ov.get(&rolle) { return Ok(*c); }
        // hover/pressed: der Grund eines Knopfs unter der Maus bzw. gedrueckt
        // -- dieselbe Quelle wie beim Zeichnen (knopf_hover_druck), ohne
        // eigene Rolle und ohne Stildatei -1 (die Laufzeit hellt selbst auf).
        // Bis 2026.53 kannte GUI_SET_COLOR die beiden, GUI_GET_COLOR nicht.
        if rolle == "hover" { return Ok(self.stil_farbe(w, "bg", HOVER).unwrap_or(-1)); }
        if rolle == "pressed" { return Ok(self.stil_farbe(w, "bg", AKTIV).unwrap_or(-1)); }
        let mut folge = Vec::new();
        if !w.enabled { folge.push(AUS); }
        else {
            if self.press_origin == Some((wi, i)) { folge.push(AKTIV); }
            if self.focus_widget == Some((wi, i)) { folge.push(FOKUS); }
            if w.hovered { folge.push(HOVER); }
        }
        folge.push(BASIS);
        Ok(folge.into_iter().find_map(|s| self.stil_farbe(w, &rolle, s)).unwrap_or(-1))
    }
    /// Grund eines Knopfs unter der Maus und gedrueckt: eigene Rolle
    /// (GUI_SET_COLOR "hover"/"pressed"), sonst die Schicht der Stildatei,
    /// sonst heller/dunkler. EINE Quelle fuer Zeichnen und Abmessen.
    pub(super) fn knopf_hover_druck(&self, wdg: &Widget, bg: i64, eigener_grund: bool) -> (i64, i64) {
        let h = wdg.ov.get("hover").copied().or_else(|| self.stil_farbe(wdg, "bg", HOVER))
            .unwrap_or(shade(bg, if eigener_grund { 18 } else { 30 }));
        let d = wdg.ov.get("pressed").copied().or_else(|| self.stil_farbe(wdg, "bg", AKTIV))
            .unwrap_or(shade(bg, -30));
        (h, d)
    }
    /// Setzt die Stildatei fuer diese Rolle in dieser Schicht etwas?
    pub(super) fn stil_hat(&self, w: &Widget, rolle: &str, s: usize) -> bool {
        self.stil_farbe(w, rolle, s).is_some()
    }
    /// Schriftgroesse: die eigene (GUI_SET_FONT_SIZE), sonst die der
    /// Stildatei, 0 = keine.
    pub(super) fn w_groesse(&self, w: &Widget) -> i32 {
        if w.font_size > 0 { return w.font_size; }
        w.stil_auf.as_ref().and_then(|s| s[BASIS].groesse).unwrap_or(0)
    }
    /// Schriftstil: der eigene (GUI_SET_FONT_STYLE), sonst der der Stildatei.
    pub(super) fn w_stil(&self, w: &Widget) -> u8 {
        if w.stil != 0 { return w.stil; }
        w.stil_auf.as_ref().and_then(|s| s[BASIS].stil).unwrap_or(0)
    }
    /// Verlauf, Glanz, Fase und Randbreite aus der Stildatei (nichts gesetzt
    /// = die Metriken).
    pub(super) fn w_form(&self, w: &Widget) -> FormStil {
        match w.stil_auf.as_ref() {
            Some(s) => FormStil { verlauf: s[BASIS].verlauf, glanz: s[BASIS].glanz, fase: s[BASIS].fase,
                                  rand: s[BASIS].randbreite.map(|r| if r > 0 { self.sk(r).max(1) } else { 0 }) },
            None => FormStil::default(),
        }
    }
    /// Der Farbverlauf der Flaeche: Farben (aufgeloest), Winkel und Phase
    /// (0..1) jetzt, und ob er im Kreis laeuft -- None = die eine Grundfarbe.
    /// Ein wandernder meldet, dass er das naechste Bild braucht; mit
    /// `GUI_SET_MOTION("aus")` steht er.
    /// Nur die Farben des Verlaufs (fuer Schrift und Pruefung), ohne ein
    /// Bild anzufordern.
    /// Der Nebel des Widgets: (Staerke 0..1, Farbe) -- None = keiner.
    pub(super) fn w_nebel(&self, w: &Widget) -> Option<(f64, i64)> {
        let (n, f) = w.stil_auf.as_ref()?[BASIS].nebel.as_ref()?;
        if *n <= 0 { return None; }
        let farbe = f.as_ref().map(|f| self.stil_wert(f)).unwrap_or_else(|| self.th("nebel"));
        Some((*n as f64 / 100.0, farbe))
    }
    pub(super) fn w_verlauf_farben(&self, w: &Widget) -> Option<Vec<i64>> {
        let fv = w.stil_auf.as_ref()?[BASIS].farbverlauf.as_ref()?;
        if fv.farben.len() < 2 { return None; }
        Some(fv.farben.iter().map(|f| self.stil_wert(f)).collect())
    }
    pub(super) fn w_farbverlauf(&self, w: &Widget) -> Option<(Vec<i64>, f32, f32, bool)> {
        let fv = w.stil_auf.as_ref()?[BASIS].farbverlauf.as_ref()?;
        if fv.farben.len() < 2 { return None; }
        let farben: Vec<i64> = fv.farben.iter().map(|f| self.stil_wert(f)).collect();
        let wandert = fv.wandert > 0;
        let phase = if wandert && !self.ruhig {
            self.bild_in(0.0);
            ((self.uhr * 1000.0 / fv.wandert as f64).fract()) as f32
        } else { 0.0 };
        Some((farben, fv.winkel as f32, phase, wandert))
    }
    /// Innenabstand (senkrecht, waagerecht) in Bildpunkten, None = wie bisher.
    pub(super) fn w_abstand(&self, w: &Widget) -> Option<(i32, i32)> {
        w.stil_auf.as_ref().and_then(|s| s[BASIS].abstand).map(|(v, h)| (self.sk(v), self.sk(h)))
    }
    /// Schlagschatten (dx, dy, weich, farbe) in Bildpunkten.
    pub(super) fn w_schatten(&self, w: &Widget) -> Option<(i32, i32, i32, i64)> {
        let s = w.stil_auf.as_ref()?[BASIS].schatten.as_ref()?;
        if s.weich == 0 && s.dx == 0 && s.dy == 0 { return None; }
        let farbe = s.farbe.as_ref().map(|f| self.stil_wert(f)).unwrap_or(0x50000000);
        Some((self.sk(s.dx), self.sk(s.dy), self.sk(s.weich), farbe))
    }
    /// Dauer der Uebergaenge dieses Widgets in ms, None = die Metrik.
    pub(super) fn w_uebergang(w: &Widget) -> Option<i32> {
        w.stil_auf.as_ref().and_then(|s| s[BASIS].uebergang)
    }
    /// Eigene Dauern je Farbrolle, None = keine (dann gilt `w_uebergang`
    /// fuer alle Farben, und `rollen_t` wird nicht gefuehrt).
    pub(super) fn w_uebergang_je(w: &Widget) -> Option<[Option<i32>; 4]> {
        let je = &w.stil_auf.as_ref()?[BASIS].uebergang_je;
        if je.is_empty() { return None; }
        let mut d = [None; 4];
        for &(k, v) in je { d[k] = Some(v); }
        Some(d)
    }
    /// Wie weit eine Farbrolle eines Zustands eingeblendet ist (0..1, schon
    /// weich): `zustand` 0 Ueberfahren, 1 Fokus, 2 Druck. Mit eigenen
    /// Dauern je Rolle kommt der Wert aus `rollen_t`, sonst aus den drei
    /// Uebergaengen des Widgets.
    pub(super) fn rolle_t(w: &Widget, rolle: &str, zustand: usize) -> f64 {
        let k = ROLLEN.iter().position(|r| *r == rolle);
        if let (Some(k), Some(rt)) = (k, w.rollen_t.as_ref()) { return weich(rt[k][zustand]); }
        weich(match zustand { 0 => w.ueber_t, 1 => w.fokus_t, _ => w.druck_t })
    }
    /// Der Innenabstand waagerecht in Bildpunkten: aus der Stildatei, sonst
    /// die Metrik `pad` -- eine Stelle fuer Zeichnen und Treffer.
    pub(super) fn w_pad(&self, w: &Widget) -> i32 {
        self.w_abstand(w).map(|a| a.1).unwrap_or_else(|| self.m("pad"))
    }
    /// Der Schlagschatten unter einem Widget: gestaffelte, nach aussen
    /// blasser werdende Lagen -- raylib hat keinen Weichzeichner fuer Formen.
    pub(super) fn schatten_zeichnen(&self, g: &mut Graphics, w: &Widget, x: i32, y: i32, b: i32, h: i32) {
        let Some((dx, dy, weich, farbe)) = self.w_schatten(w) else { return };
        let rad = self.w_radius(w).unwrap_or_else(|| self.m("corner_radius"));
        // Deckkraft 0 heisst in dhrt DECKEND.
        let a = match (farbe >> 24) & 0xFF { 0 => 255, a => a };
        let rgb = farbe & 0xFF_FFFF;
        let n = weich.clamp(1, 8);
        for k in (0..n).rev() {
            let e = if n == 1 { 0 } else { weich * k / (n - 1) };
            let la = ((a as f64) * 1.6 / (n as f64 + 0.6)).round().clamp(1.0, 255.0) as i64;
            g.round_rect(x + dx - e, y + dy - e, x + b - 1 + dx + e, y + h - 1 + dy + e, (rad + e).max(0),
                         (la << 24) | rgb, true);
        }
    }
    pub(super) fn w_radius(&self, w: &Widget) -> Option<i32> {
        w.stil_auf.as_ref().and_then(|s| s[BASIS].radius).map(|r| self.sk(r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn th(n: &str) -> bool { matches!(n, "accent" | "text_fg" | "widget_bg") }

    #[test]
    fn regeln_mit_vorrang_und_schichten() {
        let d = lesen("button { bg: #102030; radius: 6 }\n\
                       button.gefahr { bg: #C0392B }\n\
                       button.gefahr:hover { bg: #E74C3C }\n\
                       #ok { fg: akzent; stil: fett }\n\
                       * { border: #333 }", &th).unwrap();
        let a = d.aufloesen("button", &["gefahr".into()], "ok", false, &[]);
        assert_eq!(a[BASIS].farbe("bg"), Some(&StilFarbe::Fest(0xC0392B)));
        assert_eq!(a[BASIS].farbe("fg"), Some(&StilFarbe::Thema("accent".into())));
        assert_eq!(a[BASIS].farbe("border"), Some(&StilFarbe::Fest(0x333333)));
        assert_eq!(a[BASIS].radius, Some(6));
        assert_eq!(a[BASIS].stil, Some(crate::schnitt::FETT));
        assert_eq!(a[HOVER].farbe("bg"), Some(&StilFarbe::Fest(0xE74C3C)));
        // Ohne die Klasse greift nur die Grundregel.
        let b = d.aufloesen("button", &[], "", false, &[]);
        assert_eq!(b[BASIS].farbe("bg"), Some(&StilFarbe::Fest(0x102030)));
        assert_eq!(b[HOVER], StilWerte::default());
        // Eine andere Art bekommt nur den Stern.
        let c = d.aufloesen("label", &[], "", false, &[]);
        assert_eq!(c[BASIS].farbe("bg"), None);
        assert_eq!(c[BASIS].farbe("border"), Some(&StilFarbe::Fest(0x333333)));
    }

    #[test]
    fn gleiches_gewicht_spaetere_gewinnt_und_checked() {
        let d = lesen("checkbox { fg: #111111 } checkbox { fg: #222222 } checkbox:checked { fg: #333333 }", &th).unwrap();
        assert_eq!(d.aufloesen("checkbox", &[], "", false, &[])[BASIS].farbe("fg"), Some(&StilFarbe::Fest(0x222222)));
        assert_eq!(d.aufloesen("checkbox", &[], "", true, &[])[BASIS].farbe("fg"), Some(&StilFarbe::Fest(0x333333)));
    }

    #[test]
    fn regeln_nach_zeit_und_datum() {
        let d = lesen("button { radius: 1 }\n@zeit 20:00-06:00 button { radius: 2 }\n@datum 12-20..01-06 @zeit 16:00-24:00 button { radius: 3 }", &th).unwrap();
        assert!(d.mit_bedingung);
        let r = |md: u16, min: u16| { let mut d = d.clone(); d.uhr = (md, min); d.aufloesen("button", &[], "", false, &[])[BASIS].radius };
        assert_eq!(r(615, 12 * 60), Some(1));       // Mittag im Juni
        assert_eq!(r(615, 23 * 60), Some(2));       // Nacht, ueber Mitternacht
        assert_eq!(r(615, 5 * 60 + 59), Some(2));
        assert_eq!(r(615, 6 * 60), Some(1));        // bis ausschliesslich
        assert_eq!(r(1224, 17 * 60), Some(3));      // Advent am Nachmittag
        assert_eq!(r(103, 22 * 60), Some(3));       // ueber den Jahreswechsel, spaeter in der Datei
        assert_eq!(r(1224, 10 * 60), Some(1));
        assert!(lesen("@zeit 25:00-06:00 button { radius: 1 }", &th).unwrap_err().contains("@zeit"));
        assert!(lesen("@datum 02-30 button { radius: 1 }", &th).unwrap_err().contains("@datum"));
        assert!(lesen("@wetter regen button { radius: 1 }", &th).unwrap_err().contains("'@wetter' unbekannt"));
        assert!(!lesen("button { radius: 1 }", &th).unwrap().mit_bedingung);
    }

    #[test]
    fn regeln_nach_der_lage_des_fensters() {
        let d = lesen("button { radius: 1 }
@breite < 600 button { radius: 2 }
@breite>=600 @dunkel button { radius: 3 }
@hochkontrast button { radius: 4 }
@rtl @hoehe <= 300 button { radius: 5 }", &th).unwrap();
        assert!(d.mit_bedingung && !d.mit_uhr && d.mit_kontrast);
        let r = |breite: i32, hoehe: i32, dunkel: bool, kontrast: bool, rtl: bool| {
            let mut d = d.clone();
            d.lage = Lage { breite, hoehe, dunkel, kontrast, rtl };
            d.aufloesen("button", &[], "", false, &[])[BASIS].radius
        };
        assert_eq!(r(800, 600, false, false, false), Some(1));
        assert_eq!(r(599, 600, false, false, false), Some(2));   // < ist streng
        assert_eq!(r(600, 600, false, false, false), Some(1));
        assert_eq!(r(600, 600, true, false, false), Some(3));    // beide muessen gelten
        assert_eq!(r(400, 600, false, true, false), Some(4));    // spaeter in der Datei gewinnt
        assert_eq!(r(800, 300, false, false, true), Some(5));
        assert_eq!(r(800, 301, false, false, true), Some(1));
        assert!(lesen("@breite 600 button { radius: 1 }", &th).unwrap_err().contains("@breite"));
        assert!(lesen("@hoehe < breit button { radius: 1 }", &th).unwrap_err().contains("@hoehe"));
        // Ohne Wert steht der Selektor gleich dahinter.
        let h = lesen("@hell label { radius: 7 }", &th).unwrap();
        assert_eq!(h.aufloesen("label", &[], "", false, &[])[BASIS].radius, Some(7));
    }

    #[test]
    fn kommentare_und_mehrere_selektoren() {
        let d = lesen("/* oben\n */ label, button { // dahinter\n fg: #ABC }\n", &th).unwrap();
        assert_eq!(d.aufloesen("button", &[], "", false, &[])[BASIS].farbe("fg"), Some(&StilFarbe::Fest(0xAABBCC)));
        assert_eq!(d.aufloesen("label", &[], "", false, &[])[BASIS].farbe("fg"), Some(&StilFarbe::Fest(0xAABBCC)));
    }

    #[test]
    fn fehler_nennen_die_zeile() {
        let f = |t: &str| lesen(t, &th).unwrap_err();
        assert!(f("button {\n  farb: #fff\n}").starts_with("Zeile 2: Eigenschaft 'farb' gibt es nicht"));
        assert!(f("\nknopf { fg: #fff }").starts_with("Zeile 2: eine Widget-Art 'knopf'"));
        assert!(f("button:wackeln { fg: #fff }").contains("Zustand ':wackeln'"));
        assert!(f("button { fg: #12 }").contains("ist keine Farbe"));
        assert!(f("button { fg: rot }").contains("Name des Themas"));
        assert!(f("button { radius: 99 }").contains("0..64"));
        assert!(f("panel:hover button { fg: #fff }").contains("nur der letzte Teil"));
        assert!(f("> button { fg: #fff }").contains("vor '>' fehlt"));
        assert!(f("panel > { fg: #fff }").contains("hinter '>' fehlt"));
        assert!(f("window { fg: #fff }").contains("nur als Vorfahre"));
        assert!(f("button { uebergang: knopf 30 }").contains("eigene Dauer haben bg"));
        assert!(f("button:hover:focus { fg: #fff }").contains("hoechstens einer"));
        assert!(f("button { fg: #fff").contains("'{' ohne '}'"));
        assert!(f("button fg: #fff").contains("braucht einen Rumpf"));
        assert!(f("/* offen").contains("Kommentar ohne */"));
    }

    fn glied(art: &str, kl: &[&str], name: &str) -> Glied {
        Glied { art: art.into(), klassen: kl.iter().map(|s| s.to_string()).collect(), name: name.into() }
    }

    #[test]
    fn nachfahren_irgendwo_und_direkt() {
        let d = lesen("panel.leiste button { bg: #111111 }
                       layout > button { fg: #222222 }
                       window#einst button:hover { bg: #333333 }", &th).unwrap();
        assert!(d.mit_vorfahren);
        // Knopf in einem Layout, das im Panel .leiste liegt, im Fenster "einst".
        let k = [glied("layout", &[], ""), glied("panel", &["leiste"], ""), glied("window", &[], "einst")];
        let a = d.aufloesen("button", &[], "", false, &k);
        assert_eq!(a[BASIS].farbe("bg"), Some(&StilFarbe::Fest(0x111111)));   // irgendwo darueber
        assert_eq!(a[BASIS].farbe("fg"), Some(&StilFarbe::Fest(0x222222)));   // direkt darueber
        assert_eq!(a[HOVER].farbe("bg"), Some(&StilFarbe::Fest(0x333333)));
        // Direkt im Panel: kein Layout direkt darueber.
        let k2 = [glied("panel", &["leiste"], ""), glied("window", &[], "einst")];
        let b = d.aufloesen("button", &[], "", false, &k2);
        assert_eq!(b[BASIS].farbe("fg"), None);
        assert_eq!(b[BASIS].farbe("bg"), Some(&StilFarbe::Fest(0x111111)));
        // Ein Layout zwischen Knopf und Layout: '>' traegt nicht weiter.
        let k3 = [glied("panel", &[], ""), glied("layout", &[], ""), glied("window", &[], "")];
        let c = d.aufloesen("button", &[], "", false, &k3);
        assert_eq!(c[BASIS].farbe("fg"), None);
        assert_eq!(c[BASIS].farbe("bg"), None);   // das Panel traegt die Klasse nicht
        // Ein anderes Fenster: die Hover-Regel greift nicht.
        assert_eq!(d.aufloesen("button", &[], "", false, &[glied("window", &[], "anders")])[HOVER], StilWerte::default());
        // Vorrang: Vorfahren zaehlen mit (panel.leiste button = 1 + 10 + 1).
        let e = lesen("button.x { bg: #AAAAAA }
 panel.leiste button { bg: #BBBBBB }", &th).unwrap();
        assert_eq!(e.aufloesen("button", &["x".into()], "", false, &k2)[BASIS].farbe("bg"), Some(&StilFarbe::Fest(0xBBBBBB)));
    }

    #[test]
    fn uebergang_je_rolle() {
        let d = lesen("button { uebergang: 120, bg 400ms, border 0 }", &th).unwrap();
        let a = d.aufloesen("button", &[], "", false, &[]);
        assert_eq!(a[BASIS].uebergang, Some(120));
        let mut je = a[BASIS].uebergang_je.clone();
        je.sort();
        assert_eq!(je, vec![(0, 400), (2, 0)]);
        // Eine spaetere Regel ersetzt nur die Rolle, die sie nennt.
        let d2 = lesen("button { uebergang: bg 400, fg 50 } #k { uebergang: bg 10 }", &th).unwrap();
        let mut je2 = d2.aufloesen("button", &[], "k", false, &[])[BASIS].uebergang_je.clone();
        je2.sort();
        assert_eq!(je2, vec![(0, 10), (1, 50)]);
    }
}
