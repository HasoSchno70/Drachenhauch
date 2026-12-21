//! IMPORT-Preprocessor -- Stufe 4 der Front-End-Portierung.
//!
//! Port von `drachenhauch/preprocess.py`. Expandiert `IMPORT "<name>"`-Zeilen
//! rekursiv VOR dem Lexen:
//!   - Quellcode-IMPORT (`IMPORT "helper.dh"` / relativer Pfad): Datei lesen,
//!     rekursiv preprocessen, mit `' === IMPORT ... ===`-Markern inlinen.
//!   - Built-in-Modul (`IMPORT "json"`): die Zeile wird zu einem Kommentar
//!     `' === IMPORT MODULE json ===` -- dhrt hat die Modul-Builtins nativ,
//!     es ist also kein echtes Inlining noetig.
//!
//! Wie in Python ist das KEIN Modulsystem mit Namespaces -- inkludierter Code
//! teilt den globalen Namensraum. Verifikation: Merge-Ergebnis-Gleichheit
//! gegen `preprocess.process()` (tests/test_rust_preprocess_parity.py).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

/// Built-in-Modul-Namen -- die EINZIGE Liste (bis 2026-09-21 gab es daneben
/// `KNOWN_MODULES` im Python-Paket). dhrt implementiert diese Module nativ;
/// ein `IMPORT "<modul>"` wird hier nur zu einem Kommentar.
pub(crate) const MODULES: &[&str] = &[
    "animfsm", "astar", "audio", "bt", "camera", "chart", "cloud", "controller", "curves", "db", "ecs",
    "firmata", "g3d", "gpio", "gui", "hotplug", "html", "httpd", "i2c", "imgfx", "ini", "input", "json", "m3d", "mdns", "midi", "modbus", "mqtt", "net", "osc", "particles",
    "geld", "pdf", "smtp", "xlsx", "xml",
    "physics", "physics2d", "physics3d", "regex", "save", "scene", "serial", "sprite",
    "spi", "tile_collide", "tiled", "timer", "tween", "ui", "usb", "vec2", "video", "webcam", "websocket", "wifi", "zeit",
];


/// Alle Typnamen der Module (klein, wie der Lexer IDENTs liefert) -- fuer
/// die Vervollstaendigung hinter `AS` (lsp.rs). Die Typen selbst stehen in
/// EINER Tafel, `typtafel::TYPEN`.
pub(crate) fn modul_typen() -> impl Iterator<Item = &'static str> {
    static K: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    K.get_or_init(|| crate::typtafel::TYPEN.iter().filter(|t| !t.module.is_empty())
        .map(|t| t.name.to_lowercase()).collect()).iter().map(String::as_str)
}

/// Die Typen, die `IMPORT "modul"` bringt (klein).
fn typen_des_moduls(modul: &str) -> Vec<String> {
    let eigen = crate::nachgeladen::typen(modul);
    if !eigen.is_empty() { return eigen; }
    crate::typtafel::TYPEN.iter().filter(|t| t.module.contains(&modul))
        .map(|t| t.name.to_lowercase()).collect()
}

/// Alle Built-in-Module, die den externen Typ `t` (lowercase, kanonisch)
/// bereitstellen. Fuer hilfreiche „IMPORT fehlt?"-Compiler-Fehlermeldungen,
/// wenn ein `DIM x AS <Modul-Typ>` ohne das passende IMPORT auftaucht.
pub fn modules_for_type(t: &str) -> Vec<&'static str> {
    crate::typtafel::typ(t).map(|t| t.module.to_vec()).unwrap_or_default()
}

/// Remap eines Namens unter einem Modul-Alias -- gleiche Konvention wie
/// `modules._apply_alias_by_convention`: `<modul>` -> `<alias>`,
/// `<modul>_rest` -> `<alias>_rest`. None, wenn der Name nicht aliasable ist.
fn remap_name(name: &str, module: &str, alias: &str) -> Option<String> {
    if name == module {
        Some(alias.to_string())
    } else {
        name.strip_prefix(&format!("{}_", module))
            .map(|rest| format!("{}_{}", alias, rest))
    }
}

/// Aus den importierten Modulen (jeweils mit optionalem Alias) die Compile-
/// Umgebung ableiten:
///   - `external_types`: gueltige skalare DIM-Typen (kanonisch + aliasiert),
///   - `builtin_aliases`: `(alias, modul)`-Paare, mit denen der Compiler
///     aliasierte Builtin-Namen (`j_parse` -> `json_parse`) zurueckabbildet.
/// Alles lowercase (wie der Lexer IDENTs liefert).
///
/// Der dritte Rueckgabewert ist die Menge der importierten Modulnamen. Der
/// Compiler braucht sie, um zu merken, wenn ein Modul-Builtin ohne sein
/// `IMPORT` benutzt wird -- dhrt kennt die Module nativ, die Zeile ist zur
/// Laufzeit also folgenlos und faellt darum sonst nie auf.
pub fn compile_env(imports: &[(String, Option<String>)])
    -> (HashSet<String>, Vec<(String, String)>, HashSet<String>) {
    let mut types = HashSet::new();
    let mut aliases: Vec<(String, String)> = Vec::new();
    let mut module: HashSet<String> = HashSet::new();
    for (modul, _) in imports {
        module.insert(modul.to_lowercase());
    }
    for (module, alias) in imports {
        let mod_types = typen_des_moduls(module);
        for t in &mod_types {
            types.insert(t.clone());
        }
        if let Some(a) = alias {
            if !aliases.iter().any(|(x, y)| x == a && y == module) {
                aliases.push((a.clone(), module.clone()));
            }
            for t in &mod_types {
                if let Some(at) = remap_name(t, module, a) {
                    types.insert(at);
                }
            }
        }
    }
    (types, aliases, module)
}

#[derive(Debug)]
pub struct PreprocessError {
    pub line: usize,
    pub msg: String,
}

fn import_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        // 1:1 zu preprocess._IMPORT_RE (case-insensitive).
        Regex::new(
            r#"(?i)^\s*IMPORT\s+"([^"]+)"\s*(?:AS\s+([A-Za-z_][A-Za-z0-9_]*)\s*)?(OPTIONAL\s*)?(?:'.*)?$"#,
        )
        .unwrap()
    })
}

/// `^[a-zA-Z][a-zA-Z0-9_]*$` -- wie modules._MODULE_NAME_RE.
fn is_valid_module_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Heuristik wie preprocess._looks_like_module_name: kein Slash/Backslash,
/// keine `.dh`-Endung, gueltiger Modul-Name.
fn looks_like_module_name(rel: &str) -> bool {
    if rel.contains('/') || rel.contains('\\') {
        return false;
    }
    if rel.to_lowercase().ends_with(".dh") {
        return false;
    }
    is_valid_module_name(rel)
}

// `IMPORT "serial" OPTIONAL`: ein Programm, das ein Hardware-Modul nur
// benutzt, wenn es da ist (und vorher MODULE_AVAILABLE fragt), soll in einem
// Bau ohne das Modul nicht bei jedem Start gewarnt werden. Gemerkt je
// Vorverarbeitung: was nur optional importiert wurde -- ein zweites IMPORT
// ohne OPTIONAL warnt wieder.
thread_local! {
    static NUR_OPTIONAL: std::cell::RefCell<(HashSet<String>, HashSet<String>)> =
        std::cell::RefCell::new((HashSet::new(), HashSet::new()));
}

fn optional_merken(modul: &str, optional: bool) {
    NUR_OPTIONAL.with(|o| {
        let mut o = o.borrow_mut();
        if optional { o.0.insert(modul.to_string()); } else { o.1.insert(modul.to_string()); }
    });
}

fn nur_optional(modul: &str) -> bool {
    NUR_OPTIONAL.with(|o| { let o = o.borrow(); o.0.contains(modul) && !o.1.contains(modul) })
}

// Eigene Module, die ein `IMPORT ... OPTIONAL` fand, aber nicht laden konnte:
// MODULE_AVAILABLE sagt dann FALSE, obwohl die Datei da ist. Fuer den ganzen
// Prozess -- gefragt wird zur Laufzeit, womoeglich aus einem anderen Faden.
static NICHT_LADBAR: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// TRUE beim ersten Mal (dann wird gewarnt).
fn nicht_ladbar_merken(name: &str) -> bool {
    let mut n = NICHT_LADBAR.lock().unwrap_or_else(|e| e.into_inner());
    let low = name.to_lowercase();
    if n.contains(&low) { return false; }
    n.push(low);
    true
}

/// Ist das Modul in diesem Bau benutzbar? Fuer MODULE_AVAILABLE: ein
/// eingebautes Modul, dessen Feature (bei den Hardware-Modulen) einkompiliert
/// ist. Dazu ein eigenes Modul: geladen, oder eines, das `IMPORT` vom
/// Arbeitsordner aus fände -- so fragt ein Programm, das ein anderes mit dem
/// Modul startet (199 sein Fenster „gesetzt“), ohne es selbst zu laden.
/// Unbekannte Namen: FALSE.
pub fn modul_verfuegbar(name: &str) -> bool {
    if crate::nachgeladen::ist_modul(name) { return true; }
    let low = name.to_lowercase();
    if is_known_module(&low) { return hardware_module_compiled(&low); }
    if NICHT_LADBAR.lock().unwrap_or_else(|e| e.into_inner()).contains(&low) { return false; }
    cfg!(feature = "ffi")
        && !low.is_empty()
        && low.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && std::env::current_dir().is_ok_and(|d| crate::nachgeladen::suchorte(&low, &d).iter().any(|p| p.is_file()))
}

/// Fehlt dieses importierte Modul hier ganz oder zum Teil, so dass der
/// IMPORT warnen soll? (`bau.rs` fuer die Features, dazu die Pins nur unter
/// Linux.)
fn modul_fehlt_hier(m: &str) -> bool {
    match m {
        "gpio" | "i2c" | "spi" => !cfg!(target_os = "linux"),
        _ => crate::bau::import_fehlt(m).is_some(),
    }
}

/// Existiert das Built-in-Modul? (entspricht `load_module(rel) == True`).
/// Modul-Aufloesung ist case-insensitiv (Python importiert `name.lower()`).
/// Ist `name` ein eingebautes Modul (auch unter seinem englischen Namen)?
pub(crate) fn ist_eingebautes_modul(name: &str) -> bool { is_known_module(name) }

fn is_known_module(rel: &str) -> bool {
    let low = rel.to_lowercase();
    MODULES.contains(&crate::namen::modul(&low))
}

/// Ist das Hardware-Modul `m` in DIESEM dhrt-Build einkompiliert? Fuer
/// Nicht-Hardware-Module immer `true`. Spiegelt die Cargo-Features, die
/// `vm.rs` zum Dispatch der `serial_`/`usb_`/`bt_`/`wifi_`-Builtins braucht.
fn hardware_module_compiled(m: &str) -> bool {
    match m {
        "midi" => cfg!(feature = "midi"),
        // Firmata geht in jedem Bau ueber tcp:host:port; nur die serielle
        // Leitung braucht --hardware, das sagt FIRMATA_OPEN selbst.
        "firmata" => true,
        // Die Pins des Kernels (/dev/gpiochip*, /dev/i2c-*, /dev/spidev*)
        // gibt es nur unter Linux -- dort in jedem Bau, ohne Feature.
        "gpio" | "i2c" | "spi" => cfg!(target_os = "linux"),
        // Alles andere sagt die eine Tabelle (bau.rs) -- bis 2026.53 kannte
        // diese Stelle nur die Hardware-Module, und MODULE_AVAILABLE sagte
        // in der Mini-Laufzeit TRUE zu db, net, pdf, websocket ...
        _ => crate::bau::modul_fehlt(m).is_none(),
    }
}

/// Einheitliche „Hardware-Modul fehlt im Build"-Meldung -- gleiche
/// Handlungsanweisung wie der spaetere Laufzeitfehler in
/// `vm.rs::unknown_builtin_msg`, damit die fruehe IMPORT-Warnung denselben
/// Wortlaut hat wie der Fehler beim ersten Aufruf.
pub fn hardware_missing_msg(module: &str) -> String {
    if matches!(module, "gpio" | "i2c" | "spi") {
        return format!(
            "Modul '{}' gibt es nur unter Linux (etwa auf dem Raspberry Pi) -- Funktionsaufrufe melden hier einen Fehler",
            module);
    }
    match crate::bau::import_fehlt(module) {
        Some(f) => crate::bau::import_warnung(module, f),
        None => format!("Modul '{}' gibt es in dieser Laufzeit nicht", module),
    }
}

/// Wo nach einer importierten Quelldatei gesucht wird, wenn sie nicht neben
/// der importierenden liegt.
///
/// **Reihenfolge und Begruendung:**
/// 1. neben der importierenden Datei (steht nicht hier, sondern beim
///    Aufrufer) -- die eigene Kopie eines Projekts gewinnt IMMER. Wer eine
///    Datei danebenlegt, will genau die, und keine, die irgendwo auf dem
///    Rechner liegt und sich unbemerkt aendert.
/// 1b. `pakete/` von dort nach oben (`paketpfade`, die Pakete des Projekts).
/// 2. `DHRT_PATH` -- wie `PYTHONPATH`, mehrere Ordner mit dem Trenner des
///    Betriebssystems (`;` unter Windows, sonst `:`). Getrennt wird mit
///    `std::env::split_paths`, nicht von Hand: unter Windows ist der
///    Doppelpunkt in `C:\lib` sonst ein Trenner.
/// 3. `<Benutzerordner>/.drachenhauch/bibliothek` -- der Ort, an dem eine
///    Paketverwaltung spaeter ablegen wuerde. Er existiert nicht von selbst;
///    wer ihn anlegt, hat ihn gemeint.
///
/// Eine Datei NEBEN der Runtime waere der naheliegende vierte Ort und fehlt
/// mit Absicht: der Editor loest dieselben IMPORTs in Python noch einmal auf
/// (fuer die Zeilen-Herkunft), und der weiss nicht, wo die Exe liegt. Zwei
/// Antworten auf "wo liegt die Bibliothek" waeren schlimmer als eine, die
/// einen Ort weniger kennt.
/// Die `pakete/`-Ordner von der importierenden Datei aus nach oben -- der
/// Schritt zwischen "neben der Datei" und `DHRT_PATH` (`dhrt paket`, siehe
/// docs/intern/entwurf-pakete.md). Von innen nach aussen wie bei `node_modules`:
/// braucht ein Paket selbst ein Paket, liegt es in seinem eigenen `pakete/`
/// und wird dort zuerst gefunden, auch wenn das Projekt eine andere Fassung
/// desselben Pakets hat.
pub fn paketpfade(base: &std::path::Path) -> Vec<std::path::PathBuf> {
    base.ancestors().map(|d| d.join("pakete")).filter(|d| d.is_dir()).collect()
}

pub fn bibliothekspfade() -> Vec<std::path::PathBuf> {
    let mut raus: Vec<std::path::PathBuf> = Vec::new();
    if let Some(p) = crate::umgebung::var_os("DHRT_PATH") {
        raus.extend(std::env::split_paths(&p).filter(|p| !p.as_os_str().is_empty()));
    }
    raus.extend(eigene_bibliothek());
    raus
}

/// Der Ordner im Benutzerordner, dessen Pakete und Module jedes Programm
/// findet (`~/.drachenhauch/bibliothek`).
pub fn eigene_bibliothek() -> Option<std::path::PathBuf> {
    let heim = heim()?;
    // `dhrt test` blendet die Bibliothek des echten Nutzers aus: ein global
    // installiertes Modul kippte sonst Faelle, die das FEHLEN eines Moduls
    // pruefen (bis 2026.59). Ein Fall mit eigenem Benutzerordner
    // (USERPROFILE/HOME umgesetzt) sieht seine Bibliothek weiter.
    if let Some(aus) = crate::umgebung::var_os("DHRT_HEIM_OHNE_BIBLIOTHEK") {
        if std::path::Path::new(&aus) == std::path::Path::new(&heim) { return None; }
    }
    Some(std::path::Path::new(&heim).join(".drachenhauch").join("bibliothek"))
}

fn heim() -> Option<std::ffi::OsString> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
}

/// Fuer die Kinder von `dhrt test`: die Bibliothek unter dem Benutzerordner
/// dieses Laufs ausblenden (`eigene_bibliothek`).
pub fn bibliothek_ausblenden() -> Vec<(&'static str, std::ffi::OsString)> {
    heim().map(|h| vec![("DHRT_HEIM_OHNE_BIBLIOTHEK", h)]).unwrap_or_default()
}

/// Aus den importierten Modulen die Hardware-Module heraussuchen, die in diesem
/// Build fehlen (importierbar, aber jeder Aufruf wuerde zur Laufzeit scheitern).
/// Basis fuer eine Warnung schon beim IMPORT statt erst beim ersten Aufruf.
pub fn missing_hardware_modules(imports: &[(String, Option<String>)]) -> Vec<&'static str> {
    MODULES.iter()
        .filter(|&&m| modul_fehlt_hier(m) && !nur_optional(m)
            && imports.iter().any(|(name, _)| crate::namen::modul(name) == m))
        .copied()
        .collect()
}

/// IMPORT-Zeilen fehlender Hardware-Module direkt in `source` (nur diese Quelle,
/// keine inkludierten Dateien). Liefert `(zeile, modul)` -- so kann die Editor-
/// Diagnostik die Warnung exakt auf die IMPORT-Zeile setzen.
pub fn missing_hardware_imports_with_lines(source: &str) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    for (idx0, raw_line) in source.split('\n').enumerate() {
        let raw = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if let Some(caps) = import_re().captures(raw) {
            let rel = caps.get(1).unwrap().as_str().to_lowercase();
            if let Some(&m) = MODULES.iter().find(|&&h| h == crate::namen::modul(&rel)) {
                if modul_fehlt_hier(m) && caps.get(3).is_none() {
                    out.push((idx0 + 1, m));
                }
            }
        }
    }
    out
}

/// Expandiert alle IMPORTs rekursiv. Liefert `(gemergte_quelle, imports)`,
/// wobei `imports` die Built-in-Modul-IMPORTs als `(modul_lc, alias_lc?)`
/// enthaelt -- Basis fuer `compile_env` (externe Typen + Builtin-Aliase).
/// `base` ist das Verzeichnis fuer relative IMPORT-Pfade.
/// Woher eine Zeile der gemergten Quelle stammt (WP I.4).
///
/// `IMPORT` fuegt Text ein -- danach zeigt jede Zeilennummer in die GEMERGTE
/// Quelle, nicht in die Datei, die der Nutzer vor sich hat. Eine Datei mit
/// zwei Zeilen bekam so eine Meldung "datei.dh:6". Diese Tabelle rechnet
/// zurueck: ein Eintrag je Zeile der gemergten Quelle.
///
/// Der Editor baute sich dasselbe bisher selbst zusammen
/// (`editor_qt/error_check.py::_origins_for`); hier entsteht es an der Stelle,
/// die es ohnehin weiss.
#[derive(Clone)]
pub struct Herkunft {
    /// Wie im IMPORT geschrieben (`"mathe.dh"`); leer = die Hauptdatei selbst.
    pub datei: String,
    /// Zeile INNERHALB dieser Datei, 1-basiert.
    pub zeile: u32,
    /// Kanonischer Pfad der Datei ("" = die Hauptdatei). `datei` ist, wie es
    /// im IMPORT stand -- bei einem IMPORT aus einer importierten Datei oder
    /// aus einem Bibliothekspfad sagt das nicht, WELCHE Datei gemeint ist;
    /// der Debugger braucht es, um einen Haltepunkt der Datei zuzuordnen.
    pub pfad: String,
}

/// Zu welchem Namensraum jede gemergte Zeile gehoert: der Alias ihrer Datei,
/// wenn sie mit `IMPORT "x.dh" AS x` kam, sonst leer.
pub fn raeume_je_zeile(herkunft: &[Herkunft], namensraeume: &[(String, String)]) -> Vec<String> {
    herkunft.iter().map(|h| namensraeume.iter().find(|(d, _)| *d == h.datei)
        .map(|(_, a)| a.clone()).unwrap_or_default()).collect()
}

/// Die Herkunft einer gemergten Zeile (1-basiert) als `datei:zeile`.
///
/// `haupt` ist der Name, unter dem die Hauptdatei gemeldet wird -- ueblicherweise
/// dasselbe Label, das ohnehin vor der Meldung steht.
pub fn stelle(tabelle: &[Herkunft], zeile: u32, haupt: &str) -> String {
    match tabelle.get(zeile.saturating_sub(1) as usize) {
        Some(h) if !h.datei.is_empty() => format!("{}:{}", h.datei, h.zeile),
        Some(h) => format!("{}:{}", haupt, h.zeile),
        // Ausserhalb der Tabelle (sollte nicht vorkommen): lieber die rohe
        // Zahl zeigen als gar nichts.
        None => format!("{}:{}", haupt, zeile),
    }
}

thread_local! {
    /// Herkunft der Zeilen des LAUFENDEN Programms samt Name der Hauptdatei.
    /// Gesetzt beim Uebersetzen; gelesen von allem, was waehrend des Laufs eine
    /// Zeile nennt (Laufzeitfehler, Fehler im Rueckruf einer Bibliothek) --
    /// sonst kaeme die Zeile der zusammengefuegten Quelle heraus ("Zeile 1804"
    /// statt "main.dh:220"; Glutfaden, 2026-10-14).
    static LAUF: std::cell::RefCell<(Vec<Herkunft>, String)> =
        const { std::cell::RefCell::new((Vec::new(), String::new())) };
}

/// Merkt die Herkunft der Zeilen fuer den folgenden Lauf.
pub fn lauf_merken(tabelle: &[Herkunft], haupt: &str) {
    LAUF.with(|l| *l.borrow_mut() = (tabelle.to_vec(), haupt.to_string()));
}

/// `datei:zeile` fuer eine Zeile der zusammengefuegten Quelle des laufenden
/// Programms; `None`, wenn keine Herkunft gemerkt ist (ein .dhc).
pub fn lauf_stelle(zeile: u32) -> Option<String> {
    LAUF.with(|l| {
        let l = l.borrow();
        if l.0.is_empty() { None } else { Some(stelle(&l.0, zeile, &l.1)) }
    })
}

/// Ein fuehrendes BOM abschneiden.
///
/// Windows-Editoren schreiben UTF-8 gern mit Byte-Reihenfolge-Markierung --
/// Notepad und PowerShells `Set-Content -Encoding utf8` tun es von sich aus.
/// Fuer den Lexer war das bisher ein Zeichen wie jedes andere, und er meldete
/// "Unbekanntes Zeichen: '\u{feff}'" in Zeile 1. Die schlimmste Sorte Fehler:
/// das Zeichen ist UNSICHTBAR, die Meldung sagt einem Menschen nichts, und die
/// Datei sieht im Editor vollkommen richtig aus.
///
/// Ein BOM ist keine Programmzeile, sondern eine Kodierungs-Notiz. Es wird
/// hier weggenommen -- bei der Hauptdatei wie bei jeder importierten.
fn ohne_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Vierter Rueckgabewert (WP I.1): `(datei, alias)` je `IMPORT "x.dh" AS x`.
/// Bis hierher wurde der Alias bei QUELLDATEIEN stillschweigend verworfen --
/// der Regex kannte `AS` laengst, aber nur die eingebauten Module werteten
/// ihn aus. Der Umbenennungs-Durchgang in `namensraum.rs` verbindet ihn
/// ueber die Herkunftstabelle mit den gemergten Zeilen.
pub fn process(source: &str, base: &Path)
    -> Result<(String, Vec<(String, Option<String>)>, Vec<Herkunft>,
               Vec<(String, String)>), PreprocessError> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    let mut imports: Vec<(String, Option<String>)> = Vec::new();
    let mut herkunft: Vec<Herkunft> = Vec::new();
    let mut namensraeume: Vec<(String, String)> = Vec::new();
    NUR_OPTIONAL.with(|o| { let mut o = o.borrow_mut(); o.0.clear(); o.1.clear(); });
    process_inner(ohne_bom(source), base, "", "", &mut seen, &mut out, &mut imports,
                  &mut herkunft, &mut namensraeume)?;
    Ok((out.join("\n"), imports, herkunft, namensraeume))
}

fn process_inner(
    source: &str,
    base: &Path,
    datei: &str,
    pfad: &str,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<String>,
    imports: &mut Vec<(String, Option<String>)>,
    herkunft: &mut Vec<Herkunft>,
    namensraeume: &mut Vec<(String, String)>,
) -> Result<(), PreprocessError> {
    for (idx0, raw_line) in source.split('\n').enumerate() {
        let line_idx = idx0 + 1;
        // `\r` am Zeilenende (CRLF-Dateien) vor dem Regex-Match entfernen --
        // Python liest Textmodus (\r\n -> \n), der Regex matcht sonst nicht
        // gegen das `$`-Ende.
        let raw = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let caps = match import_re().captures(raw) {
            Some(c) => c,
            None => {
                out.push(raw.to_string());
                herkunft.push(Herkunft { datei: datei.to_string(), zeile: line_idx as u32, pfad: pfad.to_string() });
                continue;
            }
        };
        let rel = caps.get(1).unwrap().as_str().to_string();
        let alias = caps.get(2).map(|m| m.as_str().to_string());
        let optional = caps.get(3).is_some();
        // Erst neben der importierenden Datei, dann die Bibliothekspfade.
        //
        // AUSSER bei einem eingebauten Modul: `IMPORT "json"` nimmt IMMER das
        // eingebaute (so steht es in CLAUDE.md und der Sprachdoku). Ohne diese
        // Ausnahme wuerde eine Datei namens `json` irgendwo im Suchpfad es
        // verdecken -- und zwar in JEDEM Programm auf diesem Rechner, ohne
        // dass jemand danach gefragt hat.
        let ist_builtin = looks_like_module_name(&rel) && is_known_module(&rel);
        let mut joined = base.join(&rel);
        let mut gesucht: Vec<String> = vec![joined.display().to_string()];
        if !joined.is_file() && !ist_builtin {
            for lib in paketpfade(base).into_iter().chain(bibliothekspfade()) {
                let kandidat = lib.join(&rel);
                gesucht.push(kandidat.display().to_string());
                if kandidat.is_file() { joined = kandidat; break; }
            }
        }
        // Nur eine DATEI wird eingefuegt: ein Ordner gleichen Namens (das
        // Cargo-Projekt eines eigenen Moduls neben dem Programm, ein Ordner
        // `json`) brach bis 2026.55 mit "Zugriff verweigert" ab.
        let exists = joined.is_file();
        // Resolve (wie Python `.resolve()`) fuer den seen-Schluessel -- nur
        // sinnvoll, wenn die Datei existiert.
        let canon = if exists {
            joined.canonicalize().unwrap_or_else(|_| joined.clone())
        } else {
            joined.clone()
        };

        if exists && seen.contains(&canon) {
            out.push(format!("' [IMPORT bereits inkludiert: {}]", rel));
            herkunft.push(Herkunft { datei: datei.to_string(), zeile: line_idx as u32, pfad: pfad.to_string() });
            continue;
        }

        if !exists {
            // Fallback: Built-in-Modul (json/db/ui/...). dhrt hat sie nativ,
            // also nur einen Kommentar-Marker emittieren.
            if looks_like_module_name(&rel) && is_known_module(&rel) {
                let tag = match &alias {
                    Some(a) => format!(" AS {}", a),
                    None => String::new(),
                };
                out.push(format!("' === IMPORT MODULE {}{} ===", rel, tag));
                herkunft.push(Herkunft { datei: datei.to_string(), zeile: line_idx as u32, pfad: pfad.to_string() });
                // `IMPORT "time"` ist `IMPORT "zeit"` (englische Modulnamen, namen.rs).
                let low = crate::namen::modul(&rel.to_lowercase()).to_string();
                optional_merken(&low, optional);
                let alias_lc = alias.as_ref().map(|a| a.to_lowercase());
                let entry = (low, alias_lc);
                if !imports.contains(&entry) {
                    imports.push(entry);
                }
                continue;
            }
            // Ein eigenes Modul (docs/module-eigene.md): eine Bibliothek
            // name.dll / libname.so / libname.dylib neben der Datei, in
            // pakete/name/ oder in den Bibliothekspfaden. Geladen wird
            // JETZT, damit der Compiler ihre Befehle und Typen kennt.
            if looks_like_module_name(&rel) {
                match crate::nachgeladen::importieren(&rel.to_lowercase(), base) {
                    Ok(Some(name)) => {
                        if alias.is_some() {
                            return Err(PreprocessError { line: line_idx, msg: format!(
                                "IMPORT \"{}\" AS ...: ein eigenes Modul hat keinen Namensraum -- seine Befehle beginnen schon mit {}_",
                                rel, name.to_uppercase()) });
                        }
                        out.push(format!("' === IMPORT MODUL {} (eigenes) ===", rel));
                        herkunft.push(Herkunft { datei: datei.to_string(), zeile: line_idx as u32, pfad: pfad.to_string() });
                        let entry = (name, None);
                        if !imports.contains(&entry) { imports.push(entry); }
                        continue;
                    }
                    Ok(None) => {}
                    // Da, aber nicht zu laden (ein anderes glibc, eine fehlende
                    // DLL, zu alte Laufzeit): mit OPTIONAL geht es ohne weiter,
                    // aber gesagt wird es -- die Datei liegt ja da.
                    Err(msg) if optional => {
                        if nicht_ladbar_merken(&rel) {
                            eprintln!("{}", crate::meldung::t(&format!(
                                "Warnung: weiter ohne das Modul \"{}\" (OPTIONAL): {}", rel, msg)));
                        }
                        out.push(format!("' [IMPORT OPTIONAL nicht ladbar: {}]", rel));
                        herkunft.push(Herkunft { datei: datei.to_string(), zeile: line_idx as u32, pfad: pfad.to_string() });
                        continue;
                    }
                    Err(msg) => return Err(PreprocessError { line: line_idx, msg: format!("IMPORT {}: {}", rel, msg) }),
                }
            }
            // OPTIONAL an einer Datei: fehlt sie, faellt die Zeile weg (etwa
            // eine eigene Einstellungsdatei, die nicht jeder hat).
            if optional {
                out.push(format!("' [IMPORT OPTIONAL nicht gefunden: {}]", rel));
                herkunft.push(Herkunft { datei: datei.to_string(), zeile: line_idx as u32, pfad: pfad.to_string() });
                continue;
            }
            return Err(PreprocessError {
                line: line_idx,
                msg: format!(
                    "IMPORT: Datei nicht gefunden: {} (gesucht: {})",
                    rel,
                    gesucht.join(", ")
                ),
            });
        }

        let content = std::fs::read_to_string(&joined).map_err(|e| PreprocessError {
            line: line_idx,
            msg: format!("IMPORT: Lesefehler bei {}: {}", rel, e),
        })?;
        seen.insert(canon.clone());
        // Gehoert die Datei zu einem Paket, das eine neuere Laufzeit nennt
        // (`"dhrt": ">= 2026.60"` in seiner paket.json), ist das hier der
        // Fehler -- mit beiden Nummern, statt spaeter an einem Befehl, den
        // es in dieser Fassung noch nicht gibt.
        if let Some(paket) = crate::paket::paket_der_datei(&canon) {
            let name = paket.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            crate::paket::mindestfassung_pruefen(&paket, &name)
                .map_err(|msg| PreprocessError { line: line_idx, msg: format!("IMPORT {}: {}", rel, msg) })?;
        }
        // WP I.1: `AS` an einer QUELLDATEI eroeffnet einen Namensraum -- und
        // zwar nur fuer die genannte Datei selbst. Was SIE ihrerseits
        // importiert, behaelt seinen eigenen Dateinamen und bleibt flach.
        if let Some(a) = &alias {
            namensraeume.push((rel.clone(), a.to_lowercase()));
        }
        out.push(format!("' === IMPORT {} ===", rel));
        // Marker-Zeilen zeigen auf die IMPORT-Zeile selbst -- das ist die
        // einzige Koordinate, die der Nutzer in SEINER Datei anfassen kann.
        herkunft.push(Herkunft { datei: datei.to_string(), zeile: line_idx as u32, pfad: pfad.to_string() });
        let inner_base = canon.parent().unwrap_or(base).to_path_buf();
        // Ein IMPORT-Fehler TIEFER in der Kette trug bisher die Zeile der
        // INNEREN Datei unveraendert nach oben -- der Editor markierte damit
        // eine voellig unbeteiligte Zeile im Puffer des Nutzers. Die einzige
        // Koordinate, die der Nutzer anfassen kann, ist SEINE IMPORT-Zeile;
        // die innere Position gehoert in den Meldungstext (gleiche Behandlung
        // wie in drachenhauch/preprocess.py).
        let canon_text = canon.display().to_string();
        let canon_text = canon_text.strip_prefix(r"\\?\").unwrap_or(&canon_text).to_string();
        process_inner(ohne_bom(&content), &inner_base, &rel, &canon_text, seen, out, imports,
                      herkunft, namensraeume)
            .map_err(|e| PreprocessError {
                line: line_idx,
                msg: format!("in {}: (Zeile {}) {}", rel, e.line, e.msg),
            })?;
        out.push(format!("' === END IMPORT {} ===", rel));
        herkunft.push(Herkunft { datei: datei.to_string(), zeile: line_idx as u32, pfad: pfad.to_string() });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eigener Ordner im Temp-Verzeichnis je Fall (Prozess-Nummer + Name).
    fn ordner(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dh_preprocess_{}_{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn datei_wird_eingefuegt_mit_herkunft() {
        let d = ordner("datei");
        std::fs::write(d.join("helfer.dh"), "\u{feff}PRINT 1\r\nPRINT 2").unwrap();
        let (text, imports, herkunft, raeume) =
            process("PRINT 0\nIMPORT \"helfer.dh\"\nPRINT 3", &d).unwrap();
        let zeilen: Vec<&str> = text.split('\n').collect();
        assert_eq!(zeilen, vec!["PRINT 0", "' === IMPORT helfer.dh ===", "PRINT 1", "PRINT 2",
                                "' === END IMPORT helfer.dh ===", "PRINT 3"]);
        assert!(imports.is_empty());
        assert!(raeume.is_empty());
        // je gemergte Zeile ein Eintrag; die eingefuegten zeigen in die Datei
        assert_eq!(herkunft.len(), zeilen.len());
        assert_eq!((herkunft[3].datei.as_str(), herkunft[3].zeile), ("helfer.dh", 2));
        assert_eq!((herkunft[5].datei.as_str(), herkunft[5].zeile), ("", 3));
        assert_eq!(stelle(&herkunft, 4, "main.dh"), "helfer.dh:2");
        assert_eq!(stelle(&herkunft, 6, "main.dh"), "main.dh:3");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn eingebautes_modul_wird_kommentar() {
        let d = ordner("modul");
        let (text, imports, herkunft, raeume) =
            process("IMPORT \"JSON\" AS j\nIMPORT \"json\" AS j", &d).unwrap();
        assert_eq!(text, "' === IMPORT MODULE JSON AS j ===\n' === IMPORT MODULE json AS j ===");
        // doppelt importiert, aber nur einmal gemerkt; klein geschrieben
        assert_eq!(imports, vec![("json".to_string(), Some("j".to_string()))]);
        assert_eq!(herkunft.len(), 2);
        assert!(raeume.is_empty());
        let (typen, aliase, module) = compile_env(&imports);
        assert!(typen.contains("json_handle") && typen.contains("j_handle"));
        assert_eq!(aliase, vec![("j".to_string(), "json".to_string())]);
        assert!(module.contains("json"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Ein ORDNER gleichen Namens neben dem Programm ist keine Datei: das
    /// eingebaute Modul gilt weiter (bis 2026.55 "Zugriff verweigert" --
    /// `dhrt modul neu demo` legt genau so einen Ordner neben das Programm).
    #[test]
    fn ordner_gleichen_namens_ist_keine_datei() {
        let d = ordner("ordner");
        std::fs::create_dir_all(d.join("json")).unwrap();
        let (text, imports, _, _) = process("IMPORT \"json\"", &d).unwrap();
        assert_eq!(text, "' === IMPORT MODULE json ===");
        assert_eq!(imports, vec![("json".to_string(), None)]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn as_an_datei_und_doppelter_import() {
        let d = ordner("alias");
        std::fs::write(d.join("m.dh"), "CONST A = 1").unwrap();
        let (text, _, _, raeume) =
            process("IMPORT \"m.dh\" AS Mathe\nIMPORT \"m.dh\"", &d).unwrap();
        assert_eq!(raeume, vec![("m.dh".to_string(), "mathe".to_string())]);
        assert!(text.ends_with("' [IMPORT bereits inkludiert: m.dh]"), "{}", text);
        assert_eq!(text.matches("CONST A = 1").count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn fehlende_datei_ist_fehler_ausser_optional() {
        let d = ordner("fehlt");
        let e = process("PRINT 1\nIMPORT \"dh_gibt_es_nicht_42.dh\"", &d).err().unwrap();
        assert_eq!(e.line, 2);
        assert!(e.msg.contains("Datei nicht gefunden: dh_gibt_es_nicht_42.dh"), "{}", e.msg);
        let (text, _, _, _) = process("IMPORT \"dh_gibt_es_nicht_42.dh\" OPTIONAL", &d).unwrap();
        assert_eq!(text, "' [IMPORT OPTIONAL nicht gefunden: dh_gibt_es_nicht_42.dh]");
        // Fehler in einer eingebundenen Datei: Zeile der IMPORT-Zeile, innere im Text
        std::fs::write(d.join("a.dh"), "PRINT 1\nIMPORT \"dh_gibt_es_nicht_42.dh\"").unwrap();
        let e = process("\n\nIMPORT \"a.dh\"", &d).err().unwrap();
        assert_eq!(e.line, 3);
        assert!(e.msg.starts_with("in a.dh: (Zeile 2)"), "{}", e.msg);
        let _ = std::fs::remove_dir_all(&d);
    }
}
