//! Argumente der Befehle pruefen -- EINE Regel und EIN Wortlaut fuer alle
//! Familien.
//!
//! Bis 2026.53 hatte jede `try_*`-Familie ihre eigenen Helfer (`need_*` in
//! `builtins.rs`, `bi_*` in `vm.rs`, `gi`/`gs`/`gb` in `vm_grafik.rs`, zwei
//! `gi` in `vm_gui.rs`, `z_int` in `vm_system.rs` ...), und dieselbe Frage
//! hatte je Modul eine andere Antwort: `HTTP_TIMEOUT(10 / 2)` war ein Fehler,
//! `MID$(s, 4 / 2, 2)` nicht; `TEXT_BOLD(1)` galt still als FALSE,
//! `GPIO_WRITE(chip, pin, 1)` als TRUE; die Meldungen hatten fuenf Formen
//! (`docs/intern/inkonsistenzen-runtime.md`, A1/A2). Die Helfer der Familien
//! rufen jetzt diese Funktionen.
//!
//! Die Regeln:
//! - **INTEGER** (`int`): INTEGER oder eine Kommazahl ohne Nachkommastellen
//!   -- dieselbe Regel wie eine Zuweisung an eine INTEGER-Variable. Sonst ein
//!   Fehler, der den Weg nennt (`INT`, `ROUND`, `\`).
//! - **Koordinate** (`koord`): jede Zahl; Nachkommastellen fallen weg (zur
//!   Null hin). So zeichnet die Grafik seit jeher (`BOX(w / 2, ...)`), und ein
//!   Bild darf sich nicht um einen Punkt verschieben.
//! - **gerundet** (`int_gerundet`): jede endliche Zahl, gerundet -- fuer
//!   Werte, die typisch ausgerechnet werden (RGB-Anteile, Dauern).
//! - **Zahl** (`num`), **Text** (`text`).
//! - **Schalter** (`schalter`): an/aus-Optionen nehmen BOOLEAN oder eine Zahl
//!   (0 = aus, alles andere = an), wie man es von Arduino und BASIC kennt.
//!   Etwas anderes ist ein Fehler -- frueher galt es still als FALSE.
//!   Ein WahrheitsWERT, der gespeichert wird (`JSON_SET_BOOL`,
//!   `SAVE_SET_BOOL`, `ECS_ADD_BOOL`), bleibt streng BOOLEAN (`boolean`).
//!
//! Der Wortlaut ist immer `NAME: erwartet X (Arg n), erhalten Y` -- ohne
//! `(Arg n)`, wo die Stelle nicht bekannt ist; ein fehlendes Argument heisst
//! `NAME: fehlendes Argument n`. Mit dem Doppelpunkt findet
//! `vm_helfer::mit_signatur` den Befehl und haengt seine Form an.

use crate::value::Value;

type R<T> = Result<T, String>;

/// Was ein Wert ist, fuer "erhalten ...": bei einer Kommazahl samt Wert
/// (`FLOAT 2.5`), sonst der Typname.
fn erhalten(v: &Value) -> String {
    match v {
        Value::Float(f) => format!("FLOAT {}", crate::value::fmt_float(*f)),
        andere => andere.type_name().to_string(),
    }
}

/// `NAME: erwartet WAS (Arg n), erhalten TYP` -- die eine Form.
pub(crate) fn erwartet(fn_: &str, was: &str, nr: Option<usize>, v: &Value) -> String {
    match nr {
        Some(n) => format!("{}: erwartet {} (Arg {}), erhalten {}", fn_, was, n, erhalten(v)),
        None => format!("{}: erwartet {}, erhalten {}", fn_, was, erhalten(v)),
    }
}

/// `NAME: fehlendes Argument n`.
pub(crate) fn fehlt(fn_: &str, nr: usize) -> String {
    format!("{}: fehlendes Argument {}", fn_, nr)
}

/// Ein Text, wo eine Zahl stehen muss: der Hinweis aus `umstieg.rs` (Farbe
/// als Hex-Text, Tastenname, Themenname) haengt hinten an.
fn text_statt_zahl(fn_: &str, was: &str, nr: Option<usize>, v: &Value) -> String {
    let mut m = erwartet(fn_, was, nr, v);
    if let Value::Str(s) = v { m.push_str(&crate::umstieg::text_statt_zahl(fn_, s)); }
    m
}

/// INTEGER: ganze Zahl oder Kommazahl ohne Nachkommastellen.
pub(crate) fn int(v: &Value, fn_: &str, nr: Option<usize>) -> R<i64> {
    match v {
        Value::Int(i) | Value::Handle(_, i) => Ok(*i),
        Value::Float(f) => crate::builtins::glatt_int(*f).ok_or_else(||
            format!("{}{}", erwartet(fn_, "INTEGER", nr, v), crate::builtins::KEIN_GANZ_HINWEIS)),
        _ => Err(text_statt_zahl(fn_, "INTEGER", nr, v)),
    }
}

/// Ein Index oder eine Groesse eines Feldes: nur INTEGER, auch 2.0 nicht --
/// wie `a[4 / 2]`, das schon immer ein Fehler war. Bis 2026.54 nahmen
/// ARRAY_REMOVE_AT, ARRAY_INSERT, REDIM und DIMSIZE eine glatte Kommazahl
/// (Bericht 3, C6: eine Regel je Rolle; Stellen und Anzahlen in Text-
/// befehlen nehmen weiter eine glatte Kommazahl, Pixel gehen ueber `koord`).
pub(crate) fn index(v: &Value, fn_: &str, nr: Option<usize>) -> R<i64> {
    match v {
        Value::Int(i) => Ok(*i),
        Value::Float(_) => Err(format!("{}{}", erwartet(fn_, "INTEGER", nr, v), INDEX_GANZ_HINWEIS)),
        _ => Err(text_statt_zahl(fn_, "INTEGER", nr, v)),
    }
}

/// Der Hinweis zu einem Index aus `/`.
pub(crate) const INDEX_GANZ_HINWEIS: &str = " -- ein Index oder eine Feldgroesse ist immer eine ganze Zahl; \\ teilt ganzzahlig, INT(x) schneidet ab";

/// Eine Grafik-Zahl (Koordinate, Groesse, Handle): Nachkommastellen fallen
/// zur Null hin weg -- die Regel der Zeichenbefehle seit GameBasic, seit
/// 2026.55 auch in gui und chart (Bericht 3, C6).
pub(crate) fn koord(v: &Value, fn_: &str, nr: Option<usize>) -> R<i64> {
    match v {
        Value::Int(i) | Value::Handle(_, i) => Ok(*i),
        Value::Float(f) => Ok(*f as i64),
        _ => Err(text_statt_zahl(fn_, "Zahl", nr, v)),
    }
}

/// Jede endliche Zahl, gerundet.
pub(crate) fn int_gerundet(v: &Value, fn_: &str, nr: Option<usize>) -> R<i64> {
    match v {
        Value::Int(i) => Ok(*i),
        Value::Float(f) if f.is_finite() => Ok(f.round() as i64),
        _ => Err(text_statt_zahl(fn_, "eine endliche Zahl", nr, v)),
    }
}

/// Eine Zahl (INTEGER oder FLOAT) als Kommazahl.
pub(crate) fn num(v: &Value, fn_: &str, nr: Option<usize>) -> R<f64> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Float(f) => Ok(*f),
        _ => Err(text_statt_zahl(fn_, "Zahl", nr, v)),
    }
}

/// Eine Dauer in Millisekunden: eine endliche Zahl >= 0, auch mit Komma
/// (`DELTA() * 1000`). EIN Leser fuer jeden `…_ms`-Parameter (Regel 9) --
/// bis 2026.54 las jede Familie eine Kommazahl anders: Fehler (TWEEN_NEW,
/// TIMER_AFTER), abgeschnitten (CAMERA_SHAKE, die Fades), gerundet (Sprite)
/// oder behalten (SLEEP), Bericht 2, B3.
pub(crate) fn ms(v: &Value, fn_: &str, nr: Option<usize>) -> R<f64> {
    let x = match v {
        Value::Int(i) => *i as f64,
        Value::Float(f) => *f,
        _ => return Err(text_statt_zahl(fn_, "Zahl (Millisekunden)", nr, v)),
    };
    if !x.is_finite() || x < 0.0 {
        let stelle = nr.map(|n| format!(" (Arg {})", n)).unwrap_or_default();
        return Err(format!("{}: eine Dauer in ms ist eine Zahl >= 0{}, erhalten {}", fn_, stelle, v.fmt()));
    }
    Ok(x)
}

/// Eine Deckkraft: 0 (durchsichtig) bis 1 (deckend), wie die Lautstaerke.
/// EINE Skala -- bis 2026.54 nahmen IMAGE_FILL_* und GUI_TEXTAREA_BACKGROUND
/// 0..255, PDF_OPACITY und WINDOW_OPACITY 0..1, und ein Wert ausserhalb war
/// mal ein Fehler, mal still geklemmt; `IMAGE_FILL_RECT(…, 0.5)` stanzte still
/// ein Loch (Bericht 2, B6).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub(crate) fn deckkraft(v: &Value, fn_: &str, nr: Option<usize>) -> R<f64> {
    let d = num(v, fn_, nr)?;
    if !(d.is_finite() && (0.0..=1.0).contains(&d)) {
        let stelle = nr.map(|n| format!(" (Arg {})", n)).unwrap_or_default();
        let hinweis = if d > 1.0 && d <= 255.0 { " -- ein Wert 0..255 geteilt durch 255" } else { "" };
        return Err(format!("{}: die Deckkraft ist 0..1{}, erhalten {}{}", fn_, stelle, v.fmt(), hinweis));
    }
    Ok(d)
}
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub(crate) fn a_deckkraft(a: &[Value], i: usize, fn_: &str) -> R<f64> { deckkraft(an(a, i, fn_)?, fn_, Some(i + 1)) }

/// "Ohne Frist" als Zahl fuer die Backends, die eine Dauer brauchen: gut 49
/// Tage, so lang, wie jedes System eine Socket-Frist noch annimmt.
pub(crate) const OHNE_FRIST_MS: u64 = u32::MAX as u64 - 1;

/// Eine Frist (`…_SET_TIMEOUT`) nach EINER Regel: `-1` = ohne Frist, `0` =
/// nicht warten (nur, wo das Sinn hat: beim Lesen eines Stroms), sonst ms.
/// Bis 2026.54 hiess 0 bei NET und USB "nicht blockieren", bei SMTP, HTTP und
/// Modbus war es ein Fehler, SERIAL klemmte still auf 0..3600 s, und jede
/// Familie hatte eine eigene Obergrenze (Bericht 2, B4). Liefert ms;
/// `OHNE_FRIST_MS` fuer -1.
pub(crate) fn frist(v: &Value, fn_: &str, nr: Option<usize>, nicht_warten: bool) -> R<u64> {
    let x = num(v, fn_, nr)?;
    if x == -1.0 { return Ok(OHNE_FRIST_MS); }
    if x == 0.0 {
        if nicht_warten { return Ok(0); }
        return Err(format!("{}: eine Frist von 0 ms laesst einer Anfrage keine Zeit -- ohne Frist ist -1", fn_));
    }
    if !x.is_finite() || x < 0.0 {
        return Err(format!("{}: eine Frist ist -1 (ohne), {}oder eine Zahl von ms > 0, erhalten {}",
                           fn_, if nicht_warten { "0 (nicht warten) " } else { "" }, v.fmt()));
    }
    Ok((x.round() as u64).clamp(1, OHNE_FRIST_MS))
}

/// Ein Text.
pub(crate) fn text<'a>(v: &'a Value, fn_: &str, nr: Option<usize>) -> R<&'a str> {
    match v {
        Value::Str(s) => Ok(s),
        _ => Err(erwartet(fn_, "STRING", nr, v)),
    }
}

/// Ein Schalter (an/aus-Option): BOOLEAN oder Zahl, 0 = aus.
pub(crate) fn schalter(v: &Value, fn_: &str, nr: Option<usize>) -> R<bool> {
    match v {
        Value::Bool(b) => Ok(*b),
        Value::Int(i) => Ok(*i != 0),
        Value::Float(f) => Ok(*f != 0.0),
        _ => Err(erwartet(fn_, "BOOLEAN oder Zahl", nr, v)),
    }
}

/// Ein Wahrheitswert, der als solcher gespeichert wird: nur BOOLEAN.
pub(crate) fn boolean(v: &Value, fn_: &str, nr: Option<usize>) -> R<bool> {
    match v {
        Value::Bool(b) => Ok(*b),
        _ => Err(erwartet(fn_, "BOOLEAN", nr, v)),
    }
}

/// Ein Index ausserhalb: EIN Wortlaut ("NAME: Index 5 ausserhalb [0..1]",
/// leer: "... -- leer"). Bis 2026.54 sieben Formen ("(0..1)" mit der Laenge
/// statt des letzten Index, "liegt ausserhalb (Laenge 2)", "ausserhalb des
/// Bereichs" ...; Bericht 2, D7).
pub(crate) fn index_ausserhalb(fn_: &str, was: &str, i: i64, n: usize) -> String {
    index_ausserhalb_ab(fn_, was, i, 0, n)
}

/// Dasselbe mit eigener Untergrenze (`DIM f[1 TO 5]`, ARRAY_INSERT): die
/// Grenzen sind die Indizes des Feldes. Jede Indexmeldung geht hier durch
/// -- bis 2026.54 rechneten 20 Stellen selbst und meldeten ein leeres Feld
/// als „[0..-1]“ (Bericht 3, E5; `index_meldungen_nur_hier` haelt es fest).
pub(crate) fn index_ausserhalb_ab(fn_: &str, was: &str, i: i64, unten: i64, n: usize) -> String {
    if n == 0 { return format!("{}: {} {} gibt es nicht (leer)", fn_, was, i); }
    format!("{}: {} {} ausserhalb [{}..{}]", fn_, was, i, unten, unten + n as i64 - 1)
}

/// Sperrklinken fuer die gemeinsamen Leser (Bericht 3, Abschnitt J): Wie oft
/// geht der Quelltext an `erwartet` und `optionswort` vorbei? Die Zahl darf
/// nur sinken -- wer eine Stelle umstellt, setzt die Grenze herunter; wer eine
/// neue Umgehung schreibt, sieht hier rot. Nach Runde 2 gab es die Helfer,
/// aber keine Pruefung, und Runde 3 fand die Umgehungen wieder.
#[cfg(test)]
mod winkel_tests {
    #[test]
    fn gestenwinkel_im_uhrzeigersinn() {
        // raylib: nach rechts 0, nach oben 90, nach unten 270.
        assert_eq!(super::uhrzeigersinn(0.0), 0.0);
        assert_eq!(super::uhrzeigersinn(270.0), 90.0);   // nach unten
        assert_eq!(super::uhrzeigersinn(90.0), 270.0);   // nach oben
    }
}

#[cfg(test)]
mod sperrklinken {
    fn zaehlen(pruefe: impl Fn(&str, &str) -> usize) -> usize {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut n = 0;
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            let p = e.path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".rs") { continue; }
            let text = std::fs::read_to_string(&p).unwrap();
            for z in text.lines() {
                if z.trim_start().starts_with("//") { continue; }
                n += pruefe(&name, z);
            }
        }
        n
    }

    /// „NAME: param muss INTEGER sein“ statt `erwartet(...)` (ohne Stelle und
    /// ohne was kam) und „NAME: erwartet X“ ohne „erhalten“.
    #[test]
    fn typfehler_an_erwartet_vorbei() {
        const WOERTER: &[&str] = &["muss INTEGER", "muss STRING", "muss BOOLEAN", "muss FLOAT", "muss Zahl", "muss FUNCREF", "muss ein", "muss eine"];
        let muss = zaehlen(|n, z| if n == "argument.rs" { 0 } else if z.contains(" sein") && WOERTER.iter().any(|w| z.contains(w)) { 1 } else { 0 });
        let ohne = zaehlen(|n, z| {
            if n == "argument.rs" { return 0; }
            z.match_indices("\"{}: erwartet ").filter(|(i, _)| {
                let rest = &z[i + 1..];
                let ende = rest.find('"').unwrap_or(rest.len());
                !rest[..ende].contains("erhalten")
            }).count()
        });
        assert!(muss <= 48, "{} Typfehler der Form 'muss X sein' -- hoechstens 48 (argument::erwartet nehmen)", muss);
        assert!(ohne <= 32, "{} Meldungen 'erwartet X' ohne 'erhalten' -- hoechstens 32 (argument::erwartet nehmen)", ohne);
    }

    /// Der Name, den ein Argumentleser (`a_text(a, 1, "NAME")` ...) in seine
    /// Meldung schreibt, ist ein Befehl des Index -- bis 2026.54 meldeten die
    /// ECS-Befehle sich als „Q:“, „I:“, „C:“, „F:“ und „R:“, INPUT_HELD als
    /// „INPUT:“ (Bericht 3, E7).
    #[test]
    fn argumentleser_nennen_einen_befehl() {
        let muster = regex::Regex::new(r#"\b(?:a_\w+|gs|need_\w+)\(\s*&?a(?:rgs)?\s*,\s*\d+\s*,\s*"([^"]+)""#).unwrap();
        let fremd = std::cell::RefCell::new(Vec::new());
        zaehlen(|n, z| {
            for c in muster.captures_iter(z) {
                let name = c[1].to_lowercase();
                let ohne = name.trim_end_matches('$');
                if ![name.as_str(), ohne, &format!("{}$", ohne)].iter().any(|k| crate::compiler::is_known_builtin(k)) {
                    fremd.borrow_mut().push(format!("{}: {}", n, &c[1]));
                }
            }
            0
        });
        let fremd = fremd.into_inner();
        assert!(fremd.is_empty(), "Argumentleser mit einem Namen, den es nicht gibt:\n{}", fremd.join("\n"));
    }

    /// Ein Optionswort, das mit `to_lowercase().as_str()` selbst gelesen wird,
    /// statt `optionswort` mit einer `Woerter`-Tafel (Regel 14).
    #[test]
    fn optionswoerter_an_optionswort_vorbei() {
        let n = zaehlen(|n, z| if n == "argument.rs" { 0 } else { z.matches("to_lowercase().as_str() {").count() });
        assert!(n <= 32, "{} eigene Wortleser -- hoechstens 32 (argument::optionswort nehmen)", n);
    }
}

#[cfg(test)]
mod index_meldung_tests {
    #[test]
    fn leer_und_untergrenze() {
        assert_eq!(super::index_ausserhalb("X", "Index", 5, 0), "X: Index 5 gibt es nicht (leer)");
        assert_eq!(super::index_ausserhalb("X", "Index", 5, 3), "X: Index 5 ausserhalb [0..2]");
        assert_eq!(super::index_ausserhalb_ab("X", "Index", 9, 1, 3), "X: Index 9 ausserhalb [1..3]");
    }

    /// Keine Stelle baut den Satz „… ausserhalb [lo..hi]“ selbst: die Grenzen
    /// rechnet sonst jede anders, und ein leeres Feld wird „[0..-1]“.
    #[test]
    fn index_meldungen_nur_hier() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut funde = Vec::new();
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            let p = e.path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            // argument.rs ist der Helfer, value.rs der Feldzugriff (eigener
            // Satz mit Dimension), compiler.rs warnt vor dem Lauf.
            if !name.ends_with(".rs") || matches!(name.as_str(), "argument.rs" | "value.rs" | "compiler.rs" | "jit.rs") { continue; }
            let text = std::fs::read_to_string(&p).unwrap();
            for (nr, z) in text.lines().enumerate() {
                if z.trim_start().starts_with("//") { continue; }
                if z.contains("ausserhalb [0..{}]") || z.contains("ausserhalb [{}..{}]") {
                    funde.push(format!("{}:{}", name, nr + 1));
                }
            }
        }
        assert!(funde.is_empty(), "eigene Indexmeldungen statt argument::index_ausserhalb: {:?}", funde);
    }
}

/// Richtungen -- EINE Tafel: der Fensterglanz nahm down/up, GUI_POPOVER
/// bottom/top, keiner das Wort des anderen (Bericht 3, E3).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur Grafik/Ton
pub(crate) const RICHTUNGEN: &Woerter = &[
    ("right", &["rechts"]),
    ("left", &["links"]),
    ("bottom", &["unten", "down"]),
    ("top", &["oben", "up"]),
];
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur Grafik/Ton
pub(crate) fn richtung(fn_: &str, was: &str, wort: &str) -> R<&'static str> { optionswort(fn_, was, wort, RICHTUNGEN) }

/// Ein Winkel gegen den Uhrzeigersinn (raylib, Mathematik) als Winkel im
/// Uhrzeigersinn auf dem Schirm, 0..360 (Regel 10; Gesten, Bericht 3, F3).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur Grafik
pub(crate) fn uhrzeigersinn(grad: f64) -> f64 { (360.0 - grad).rem_euclid(360.0) }

/// Die Schalter der Kommandozeile: der deutsche Name und sein englischer
/// Zweitname (Bericht 3, G1). Die deutschen bleiben (docs/stabilitaet.md),
/// `--help` nennt die englischen.
pub(crate) const SCHALTER: &[(&str, &str)] = &[
    ("--bilder", "--frames"), ("--symbol", "--icon"), ("--voll", "--full"), ("--mit-daten", "--with-data"),
    ("--schnell", "--quick"), ("--zeitgrenze", "--timeout"), ("--fall", "--case"),
    ("--pruefen", "--check"), ("--einruecken", "--indent"), ("--schreibweise", "--spelling"),
    ("--fenster", "--window"), ("--konsole", "--console"),
];

/// Die deutschen Unterbefehle und ihr englischer Zweitname (Bericht 3, G1,
/// entschieden 2026-11-29). Die deutschen bleiben (docs/stabilitaet.md).
pub(crate) const UNTERBEFEHLE_EN: &[(&str, &str)] = &[
    ("aufnehmen", "record"), ("bild", "image"), ("pruef", "lint"), ("doku", "docs"), ("paket", "package"),
    ("modul", "module"), ("ki", "ai"),
];

/// Der deutsche Unterbefehl zu einem englischen Zweitnamen (sonst None).
pub(crate) fn unterbefehl_de(arg: &str) -> Option<&'static str> {
    UNTERBEFEHLE_EN.iter().find(|(_, e)| *e == arg).map(|(d, _)| *d)
}

/// Der englische Zweitname eines deutschen Unterbefehls (sonst None).
pub(crate) fn unterbefehl_en(arg: &str) -> Option<&'static str> {
    UNTERBEFEHLE_EN.iter().find(|(d, _)| *d == arg).map(|(_, e)| *e)
}

/// Ist `arg` der Schalter `deutsch` (oder sein englischer Zweitname)?
pub(crate) fn schalter_ist(arg: &str, deutsch: &str) -> bool {
    arg == deutsch || SCHALTER.iter().any(|(d, e)| *d == deutsch && arg == *e)
}

/// Hoch- oder Querformat einer Seite.
#[cfg_attr(not(feature = "pdf"), allow(dead_code))] // nur pdf
pub(crate) const FORMATE: &Woerter = &[
    ("portrait", &["hoch", "hochformat", ""]),
    ("landscape", &["quer", "querformat"]),
];

/// Die Busse des Tons (Regel 14: beide Sprachen, ein Leser). Bis 2026.54
/// vier Kopien der Liste mit zwei Meldungen, nur englisch, Leerraum zaehlte
/// (Bericht 3, E3/C14).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur Grafik/Ton
pub(crate) const BUSSE: &Woerter = &[
    ("sfx", &["effekte", "klaenge"]),
    ("music", &["musik"]),
    ("master", &["gesamt"]),
    ("speech", &["sprache"]),
];
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur Grafik/Ton
pub(crate) fn bus(fn_: &str, wort: &str) -> R<&'static str> { optionswort(fn_, "Bus", wort, BUSSE) }

/// Die Busse mit Effektkette (Filter, Hall, Modulation): alle ausser speech.
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur Grafik/Ton
pub(crate) fn bus_mit_effekten(fn_: &str, wort: &str) -> R<&'static str> {
    match bus(fn_, wort)? {
        "speech" => Err(format!("{}: der Bus speech hat keine Effektkette -- Effekte gehen auf sfx, music und master", fn_)),
        b => Ok(b),
    }
}

/// Die Kurven eines Uebergangs -- EINE Tafel fuer TWEEN und die Ton-Fades.
/// Die kurzen Namen des Tons (`in`, `out`, `inout`) sind Zweitnamen der
/// quadratischen Kurven; bis 2026.54 kannte TWEEN nur die langen, der Ton
/// nur die kurzen (Bericht 3, E3/C3).
pub(crate) const KURVEN: &Woerter = &[
    ("linear", &[""]),
    ("in_quad", &["in"]), ("out_quad", &["out"]), ("inout_quad", &["inout", "in_out"]),
    ("in_cubic", &[]), ("out_cubic", &[]), ("inout_cubic", &[]),
    ("in_sine", &[]), ("out_sine", &[]), ("inout_sine", &[]),
    ("in_bounce", &[]), ("out_bounce", &[]), ("inout_bounce", &[]),
    ("in_elastic", &[]), ("out_elastic", &[]), ("inout_elastic", &[]),
    ("in_back", &[]), ("out_back", &[]), ("inout_back", &[]),
];
pub(crate) fn kurve(fn_: &str, wort: &str) -> R<&'static str> { optionswort(fn_, "Easing", wort, KURVEN) }

/// Eine Kurve fuer einen Ton-Fade: Kira kann linear und die quadratischen.
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur Grafik/Ton
pub(crate) fn ton_kurve(fn_: &str, wort: &str) -> R<&'static str> {
    match kurve(fn_, wort)? {
        k @ ("linear" | "in_quad" | "out_quad" | "inout_quad") => Ok(k),
        k => Err(format!("{}: die Kurve {} gibt es fuer Ton nicht -- moeglich sind linear, in_quad (in), out_quad (out), inout_quad (inout)", fn_, k)),
    }
}

/// Ein Wahrheitswert als TEXT -- EINE zweisprachige Liste fuer jeden Leser
/// (Schalter einer gui-Einstellung, INPUT in BOOLEAN, Formularbindung,
/// Hakenzelle, DHRT_*-Schalter). Bis 2026.54 hatte jede Stelle ihre Liste:
/// `GUI_LABEL_SET(l, "selectable", "aus")` schaltete EIN, INPUT las "on"
/// als FALSE, das Formular "yes" als FALSE (Bericht 3, E2). None: kein
/// Schalterwort -- der Leser meldet es oder entscheidet selbst.
pub(crate) fn schalter_wort(s: &str) -> Option<bool> {
    match s.trim().to_lowercase().as_str() {
        "an" | "on" | "ja" | "yes" | "true" | "wahr" | "1" | "x" => Some(true),
        "aus" | "off" | "nein" | "no" | "false" | "falsch" | "0" | "" => Some(false),
        _ => None,
    }
}

/// Eine Tafel von Optionswoertern: (englisches Wort, Zweitnamen). Das
/// englische Wort ist die Grundform -- Getter liefern es (Regel 14).
pub(crate) type Woerter = [(&'static str, &'static [&'static str])];

/// Ein Optionswort lesen (Regel 14): Leerraum und Gross/klein zaehlen nicht,
/// beide Sprachen gelten, ein unbekanntes Wort ist ein Fehler mit der Liste.
/// Bis 2026.54 hatte jedes Modul eine eigene Tafel, manche nur deutsch
/// (`CHART_THEME`, `PDF_FONT`, `GUI_SOUND`), andere nur englisch
/// (`GUI_THEME_PRESET`, `BLEND_MODE`), einige fielen still zurueck (Bericht 2, E2).
pub(crate) fn optionswort(fn_: &str, was: &str, wort: &str, tafel: &Woerter) -> R<&'static str> {
    let w = wort.trim().to_lowercase();
    if let Some((k, _)) = tafel.iter().find(|(k, n)| *k == w || n.contains(&w.as_str())) { return Ok(k); }
    Err(format!("{}: {} '{}' gibt es nicht -- moeglich sind {}", fn_, was, wort.trim(), woerter_liste(tafel)))
}

/// Die Tafel fuer eine Meldung: `left (links), center (mitte/zentriert)`.
pub(crate) fn woerter_liste(tafel: &Woerter) -> String {
    tafel.iter().map(|(k, n)| {
        let z: Vec<&str> = n.iter().copied().filter(|x| !x.is_empty()).collect();
        if z.is_empty() { k.to_string() } else { format!("{} ({})", k, z.join("/")) }
    }).collect::<Vec<_>>().join(", ")
}

/// Ein Port: 1..65535 beim Verbinden, 0..65535 beim Lauschen (0 = das
/// System waehlt einen freien). EINE Pruefung fuer alle Module -- bis 2026.54
/// neun mit drei Bereichen und fuenf Wortlauten; HTTPD_START(70000) meldete
/// englisch "invalid port value" (Bericht 2, D7).
pub(crate) fn port(p: i64, fn_: &str, lauschen: bool) -> R<u16> {
    let von = if lauschen { 0 } else { 1 };
    if (von..=65535).contains(&p) { return Ok(p as u16); }
    let hinweis = if p == 0 { " -- 0 (das System waehlt) geht nur beim Lauschen" } else { "" };
    Err(format!("{}: Port {} liegt ausserhalb {}..65535{}", fn_, p, von, hinweis))
}

/// Eine Zahl so, wie sie in einer Meldung steht: ganz ohne `.0`.
fn zahl_text(x: f64) -> String {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 1e15 { format!("{}", x as i64) } else { format!("{}", x) }
}

/// Eine Zahl in `von..=bis`; ausserhalb ein Fehler, nie still geklemmt
/// (Regel 13). Bis 2026.54 klemmten HSV, FBM, NUMFMT$, CHAR_SET_* und
/// einige gui-Werte still, andere meldeten (Bericht 2, C5).
pub(crate) fn bereich(x: f64, von: f64, bis: f64, fn_: &str, was: &str) -> R<f64> {
    if x.is_finite() && x >= von && x <= bis { return Ok(x); }
    Err(format!("{}: {} liegt ausserhalb {}..{}, erhalten {}", fn_, was, zahl_text(von), zahl_text(bis), zahl_text(x)))
}

/// Nachkommastellen (ROUND, ROUND_HALF_UP, NUMFMT$, ZAHL$, GELD_RUNDEN):
/// 0 bis `max`, EIN Satz -- bis 2026.54 hatte jeder Befehl seinen eigenen
/// (Bericht 3, E8), mit den Saetzen von `nicht_negativ` und `bereich`.
/// `max` = i64::MAX: keine Obergrenze; `was` ist der Parametername des Index.
pub(crate) fn stellen(n: i64, max: i64, fn_: &str, was: &str) -> R<i64> {
    nicht_negativ(n as f64, fn_, was)?;
    if n > max { bereich(n as f64, 0.0, max as f64, fn_, was)?; }
    Ok(n)
}

/// Ein Schluessel, den es in einem Speicher (MAP, SAVE, SCENE) nicht gibt
/// -- EIN Satz fuer alle: womit man vorher fragt, und welcher Befehl eine
/// Vorgabe nimmt. Bis 2026.54 gab es fuenf Saetze (Bericht 3, E9).
pub(crate) fn schluessel_fehlt(fn_: &str, k: &str, frage: &str, oder: &str) -> String {
    format!("{}: Schluessel '{}' gibt es nicht -- vorher mit {} fragen oder {} nehmen", fn_, k, frage, oder)
}

/// Dasselbe fuer einen Pfad in JSON.
pub(crate) fn pfad_fehlt(fn_: &str, pfad: &str, frage: &str) -> String {
    format!("{}: Pfad '{}' gibt es nicht -- vorher mit {} fragen", fn_, pfad, frage)
}

/// Ein Schluessel mit einem Wert anderen Typs.
pub(crate) fn schluessel_typ(fn_: &str, k: &str, ist: &str, soll: &str) -> String {
    format!("{}: '{}' ist {}, nicht {}", fn_, k, ist, soll)
}

/// Eine Zahl >= 0; negativ ein Fehler (Regel 13).
pub(crate) fn nicht_negativ(x: f64, fn_: &str, was: &str) -> R<f64> {
    if x.is_finite() && x >= 0.0 { return Ok(x); }
    Err(format!("{}: {} muss >= 0 sein, erhalten {}", fn_, was, zahl_text(x)))
}

// ---- dieselben Regeln fuer "Argument i aus der Liste a" (i ab 0) ----------

fn an<'a>(a: &'a [Value], i: usize, fn_: &str) -> R<&'a Value> {
    a.get(i).ok_or_else(|| fehlt(fn_, i + 1))
}

pub(crate) fn a_int(a: &[Value], i: usize, fn_: &str) -> R<i64> { int(an(a, i, fn_)?, fn_, Some(i + 1)) }
pub(crate) fn a_int_gerundet(a: &[Value], i: usize, fn_: &str) -> R<i64> { int_gerundet(an(a, i, fn_)?, fn_, Some(i + 1)) }
pub(crate) fn a_boolean(a: &[Value], i: usize, fn_: &str) -> R<bool> { boolean(an(a, i, fn_)?, fn_, Some(i + 1)) }
/// Eine Dauer in ms (`ms`), auf ganze ms gerundet -- fuer die Befehle, die
/// intern in ganzen ms rechnen.
pub(crate) fn a_ms(a: &[Value], i: usize, fn_: &str) -> R<i64> { Ok(ms(an(a, i, fn_)?, fn_, Some(i + 1))?.round() as i64) }
/// Eine Frist (`frist`) aus der Argumentliste.
pub(crate) fn a_frist(a: &[Value], i: usize, fn_: &str, nicht_warten: bool) -> R<u64> { frist(an(a, i, fn_)?, fn_, Some(i + 1), nicht_warten) }
/// Eine Frist als ms fuer die Backends mit "-1 = ewig, 0 = nicht warten"
/// (NET, USB): dieselbe Regel, als i64.
#[cfg_attr(not(any(feature = "net", feature = "usb")), allow(dead_code))]
pub(crate) fn a_frist_i64(a: &[Value], i: usize, fn_: &str) -> R<i64> {
    let f = a_frist(a, i, fn_, true)?;
    Ok(if f == OHNE_FRIST_MS { -1 } else { f as i64 })
}
/// Eine Dauer in ms (`ms`), mit Komma.
pub(crate) fn a_ms_f(a: &[Value], i: usize, fn_: &str) -> R<f64> { ms(an(a, i, fn_)?, fn_, Some(i + 1)) }
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur die Grafik
pub(crate) fn a_index(a: &[Value], i: usize, fn_: &str) -> R<i64> { index(an(a, i, fn_)?, fn_, Some(i + 1)) }
pub(crate) fn a_koord(a: &[Value], i: usize, fn_: &str) -> R<i64> { koord(an(a, i, fn_)?, fn_, Some(i + 1)) }
pub(crate) fn a_num(a: &[Value], i: usize, fn_: &str) -> R<f64> { num(an(a, i, fn_)?, fn_, Some(i + 1)) }
pub(crate) fn a_text<'a>(a: &'a [Value], i: usize, fn_: &str) -> R<&'a str> { text(an(a, i, fn_)?, fn_, Some(i + 1)) }
pub(crate) fn a_schalter(a: &[Value], i: usize, fn_: &str) -> R<bool> { schalter(an(a, i, fn_)?, fn_, Some(i + 1)) }

/// Ein optionaler Schalter: fehlt er, gilt `vorgabe`.
pub(crate) fn a_schalter_oder(a: &[Value], i: usize, vorgabe: bool, fn_: &str) -> R<bool> {
    match a.get(i) { None => Ok(vorgabe), Some(v) => schalter(v, fn_, Some(i + 1)) }
}

/// Zahlen aus einem Feld oder einem BUFFER (Pins, Firmata, I2C/SPI, die
/// Byte-Befehle der Geraete). EIN Leser -- bis 2026.53 standen zwei Kopien
/// in vm_geraete.rs (`bytes`, `bytes_arg`).
pub(crate) fn a_zahlenfeld(a: &[Value], i: usize, fn_: &str) -> R<Vec<i64>> {
    match a.get(i) {
        Some(Value::Buffer(b)) => Ok(b.borrow().iter().map(|&x| x as i64).collect()),
        Some(Value::Array(arr)) => {
            let arr = arr.borrow();
            let mut out = Vec::with_capacity(arr.cells.len());
            for k in 0..arr.cells.len() {
                match arr.cells.get(k) {
                    Value::Int(x) => out.push(x),
                    Value::Float(f) if f.fract() == 0.0 => out.push(f as i64),
                    v => return Err(format!("{}: im Feld steht an Stelle {} keine ganze Zahl ({})", fn_, k, v.type_name())),
                }
            }
            Ok(out)
        }
        Some(v) => Err(format!("{}: erwartet ein Feld aus Zahlen oder einen BUFFER, nicht {}", fn_, v.type_name())),
        None => Err(format!("{}: die Bytes fehlen", fn_)),
    }
}

/// Dasselbe als Bytes 0..255 (ein Wert ausserhalb ist ein Fehler).
pub(crate) fn a_bytes(a: &[Value], i: usize, fn_: &str) -> R<Vec<u8>> {
    let roh = a_zahlenfeld(a, i, fn_)?;
    let mut out = Vec::with_capacity(roh.len());
    for (k, &x) in roh.iter().enumerate() {
        if !(0..=255).contains(&x) { return Err(format!("{}: Byte {} an Stelle {} ausserhalb 0..255", fn_, x, k)); }
        out.push(x as u8);
    }
    Ok(out)
}

/// Ein BUFFER als Wert (die Byte-Befehle liefern ihn).
#[cfg_attr(not(any(feature = "net", feature = "serial", feature = "usb", feature = "bt")), allow(dead_code))]
pub(crate) fn buffer_wert(v: Vec<u8>) -> Value {
    Value::Buffer(std::rc::Rc::new(std::cell::RefCell::new(v)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_aus_feld_und_buffer() {
        let feld = Value::Array(std::rc::Rc::new(std::cell::RefCell::new({
            let mut a = crate::value::DhArray::new("integer".to_string(), vec![2], || Value::Int(0));
            a.cells.set(0, Value::Int(1)); a.cells.set(1, Value::Int(256)); a })));
        assert!(a_bytes(&[feld], 0, "I2C_WRITE").unwrap_err().contains("Stelle 1"));
        assert_eq!(a_bytes(&[buffer_wert(vec![7, 255])], 0, "X").unwrap(), vec![7, 255]);
    }

    #[test]
    fn int_nimmt_glatte_kommazahl() {
        assert_eq!(int(&Value::Float(5.0), "X", Some(1)), Ok(5));
        let e = int(&Value::Float(2.5), "X", Some(2)).unwrap_err();
        assert!(e.starts_with("X: erwartet INTEGER (Arg 2), erhalten FLOAT 2.5 -- keine ganze Zahl"), "{}", e);
        assert_eq!(int(&Value::Str(std::rc::Rc::new("a".to_string())), "X", None).unwrap_err(), "X: erwartet INTEGER, erhalten STRING");
    }

    #[test]
    fn koord_schneidet_ab() {
        assert_eq!(koord(&Value::Float(10.9), "X", Some(1)), Ok(10));
        assert_eq!(koord(&Value::Float(-0.9), "X", Some(1)), Ok(0));
    }

    #[test]
    fn schalter_nimmt_zahlen() {
        assert_eq!(schalter(&Value::Int(1), "X", None), Ok(true));
        assert_eq!(schalter(&Value::Int(0), "X", None), Ok(false));
        assert_eq!(schalter(&Value::Float(0.5), "X", None), Ok(true));
        assert_eq!(schalter(&Value::Bool(true), "X", None), Ok(true));
        assert_eq!(schalter(&Value::Str(std::rc::Rc::new("ja".to_string())), "X", Some(1)).unwrap_err(),
                   "X: erwartet BOOLEAN oder Zahl (Arg 1), erhalten STRING");
        assert_eq!(boolean(&Value::Int(1), "X", None).unwrap_err(), "X: erwartet BOOLEAN, erhalten INTEGER");
    }

    #[test]
    fn fehlendes_argument() {
        assert_eq!(a_int(&[], 0, "X").unwrap_err(), "X: fehlendes Argument 1");
        assert_eq!(a_schalter_oder(&[], 0, true, "X"), Ok(true));
    }
}
