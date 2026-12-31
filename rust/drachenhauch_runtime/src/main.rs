//! `dhrt` -- die native Drachenhauch-Runtime (und seit Stufe B die EINZIGE).
//!
//! Fuehrt `.dh`-Quelltext end-to-end aus (preprocess -> lex -> parse ->
//! compile -> VM, alles in Rust) oder eine fertige `.dhc`-Datei (JSON-
//! Bytecode, vom eigenen Compiler bzw. via `--export` erzeugt). Korrektheit
//! sichern die Pruefsammlungen (tests/pruef/) -- die fruehere Python-Referenz
//! (Tree-Walker) ist geloescht.
//!
//! Verwendung: dhrt <datei.dhc> [quell-label]
//!
//! Das optionale `quell-label` (z.B. `spiel.dh`) wird nur fuer Laufzeitfehler-
//! Meldungen genutzt (`Laufzeitfehler in spiel.dh:Zeile: ...`). `dhrun.py
//! --native` reicht den Namen der `.dh`-Quelldatei durch.

mod argument;
mod absturz;
mod aehnlich;
mod animfsm;
// dhrt als Hauptprogramm eines .app-Bundles (Notarisierung braucht ein echtes
// Programm statt eines Shell-Starters).
mod appstart;
mod ast;
mod namen;
mod bau;
mod namensraum;
mod schreibweise;
mod astar;
// Audio-Backend (Kira/cpal, src/audio.rs) -- mit `graphics` eingebunden
// (raylib bleibt fuer Fenster/Input).
#[cfg(feature = "graphics")]
mod audio;
// FLAC-Musik mit eigenem Dekoder (Symphonia springt sonst nicht zurueck).
#[cfg(all(feature = "graphics", not(target_arch = "wasm32")))]
mod flac_strom;
#[cfg(feature = "graphics")]
mod sprache;
#[cfg(feature = "graphics")]
mod mikrofon;
#[cfg(feature = "webcam")]
mod webcam;
// Im Browser gibt es weder cpal-Host noch Audio-Thread -- die Ausgabe laeuft
// ueber emscriptens OpenAL (das intern WebAudio bedient).
#[cfg(all(feature = "graphics", target_os = "emscripten"))]
mod web_audio;
// Auf dem Desktop: das Geraet (cpal) oder stumm (DHRT_OHNE_AUDIO).
#[cfg(all(feature = "graphics", not(target_os = "emscripten")))]
mod audio_backend;
// Im Browser: das Arbeitsverzeichnis ist ein IndexedDB-Ordner (web_speicher.rs).
#[cfg(target_os = "emscripten")]
mod web_speicher;
mod chart;
mod csv;
mod kodierung;
mod krypto;
mod ini;
mod xml;
#[cfg(feature = "pdf")]
mod pdf;
#[cfg(feature = "schriften")]
mod schriften;
mod xlsx;
mod gifschreiber;
#[cfg(feature = "graphics")]
mod bildlesen;
mod heic;
mod bekannte_ordner;
mod exif;
mod programmsymbol;
mod papierkorb;
mod platte;
mod prozessliste;
// Windows: Programme mit Fenster ohne Konsolenfenster (Export, dhrtw.exe).
mod konsole;
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
mod leinwand;
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
mod resample;
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
mod objschreiber;
mod schnitt;
mod rechtschreibung;
mod schreibrichtung;
#[cfg(any(feature = "graphics", feature = "pdf"))]
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
mod formung;
// Farbige Glyphen (Emoji): COLR-Maler und Bitmaps aus sbix/CBDT.
#[cfg(feature = "graphics")]
mod farbglyphe;
mod geld;
// Lesehilfen fuer Shader-Quelltext (SHADER_LOAD, SHADER_SET).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
mod glsl;
mod httpd;
#[cfg(feature = "smtp")]
mod smtp;
#[cfg(any(feature = "net", feature = "smtp", feature = "pg", feature = "http"))]
mod tls;
mod zipdatei;
// Siehe Cargo.toml: mimalloc statt des System-Verwalters (nicht im Web).
#[cfg(not(target_os = "emscripten"))]
#[global_allocator]
static SPEICHER: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod builtins;
mod textindex;
mod compiler;
mod typen;
mod parser;
mod controller;
#[cfg(feature = "http")]
mod cloud;
#[cfg(feature = "db")]
mod db;
mod ecs;
// Hintergrund-Auftraege (WP H) -- ungated: SHELL_START braucht kein http.
mod hintergrund;
mod handle;
mod typtafel;
// Fenster als Prozess (docs/intern/entwurf-native-fenster.md, Weg B) -- ungated wie hintergrund.
mod fenster;
// Drucken + OPENDOC (docs/intern/entwurf-drucken.md, Wege A und C) -- ungated.
mod drucken;
#[cfg(feature = "http")]
mod html;
#[cfg(feature = "net")]
mod net;
mod verbinden;
mod spieluhr;
#[cfg(feature = "net")]
mod mqtt;
#[cfg(feature = "net")]
mod websocket;
mod osc;
mod mdns;
mod modbus;
mod midifile;
mod hotplug;
mod sortierung;
mod farbraum;
#[cfg_attr(not(feature = "graphics"), allow(dead_code))] // nur Ton und Mikrofon
mod wav;
mod systemaussehen;
#[cfg(feature = "graphics")]
mod nativfenster;
mod kalender;
mod syntax;
mod symbole;
mod dap;
mod ki;
mod mcp;
mod lsp;
mod paket;
mod nachgeladen;
mod modulvorlage;
mod aufnahme;
mod meldung;
mod doku;
mod pruef;
mod pruefsammlung;
mod prozess;
mod umgebung;
mod text_stream;
#[cfg(test)]
mod zufallsprobe;
#[cfg(feature = "bt")]
mod bt;
// midi.rs ist NICHT gegatet: die beiden Umrechner darin (Notenname,
// Frequenz) brauchen kein Geraet und sollen in jedem Bau stehen. Nur der
// Geraeteteil in der Datei haengt am Feature.
mod midi;
#[cfg(feature = "video")]
mod video;
#[cfg(feature = "jit")]
mod jit;
#[cfg_attr(not(feature = "ffi"), allow(dead_code))]
mod ffi;
mod cstruct;
#[cfg(feature = "serial")]
mod serial;
// Firmata gibt es in jedem Bau: ueber das Netz (tcp:host:port) braucht es
// kein Feature, nur die serielle Leitung haengt an `serial`.
mod firmata;
mod pins;
#[cfg(feature = "usb")]
mod usb;
#[cfg(feature = "wifi")]
mod wifi;
#[cfg(feature = "dialogs")]
mod filedialog;
mod ablage;
#[cfg(feature = "graphics")]
mod graphics;
#[cfg(feature = "graphics")]
mod schriftschaerfe;
#[cfg(feature = "graphics")]
mod schriftpruefung;
#[cfg(feature = "graphics")]
mod bildschaerfe;
#[cfg(feature = "graphics")]
mod bildlager;
#[cfg(feature = "svg")]
mod svg;
#[cfg(feature = "graphics")]
mod gui;
// Barrierefreiheit: eigenes Feature (vom graphics-Feature eingeschaltet), damit
// die macOS-/Linux-Adapter mit `cargo check --features a11y --target ...`
// ohne raylib-Bau pruefbar sind. Ohne Grafik wird das Modul nicht benutzt.
#[cfg(feature = "a11y")]
#[cfg_attr(not(feature = "graphics"), allow(dead_code, unused_imports))]
mod a11y;
#[cfg(feature = "graphics")]
mod ime;
// Echte Systemzeiger (Windows: warten/arbeitet/hilfe) ueber einen Subclass.
#[cfg(feature = "graphics")]
mod systemzeiger;
// Fenster unter `dhrt test` nehmen keine echte Tastatur/Maus an.
#[cfg(feature = "graphics")]
mod stillfenster;
#[cfg(any(feature = "graphics", feature = "tray"))]
mod tray;
// Klicks, die ganz zwischen zwei Bildern liegen (Zaehler + Regel, mit Tests).
#[cfg(any(test, feature = "graphics"))]
mod flanken;
// Schlafen, solange nichts passiert: Frist je Bild, Eingaben zaehlen.
#[cfg(any(test, feature = "graphics"))]
mod leerlauf;
// Eingebaute Zeigerbilder (kopieren, stift, pipette ...): rein, mit Tests.
#[cfg(any(test, feature = "graphics"))]
mod zeigerbilder;
// Dateien vom Finder (macOS): nur die Objective-C-Laufzeit, darum ungegatet --
// so uebersetzt es jeder macOS-Lauf der CI mit.
mod finder;
mod lexer;
mod model;
mod physics;
#[cfg(feature = "physik")]
mod physics2d;
#[cfg(feature = "physik")]
mod physics3d;
mod preprocess;
mod debugger;
mod tiled;
mod timer;
mod value;
mod vm;
mod zeit;
mod umstieg;

use std::io::Write;
use std::process::ExitCode;

/// Magic am Ende einer gebundelten `.exe`. Layout der letzten 16 Bytes:
/// `[u64 Laenge der .dhc-Bytes, little-endian][8 Byte Magic]`. Die `.dhc`-Bytes
/// liegen direkt vor diesem Footer. So wird `dhrt` selbst zur Spiel-Exe:
/// `export.py` haengt `<gbc><laenge><magic>` an eine Kopie von `dhrt.exe`.
const PAYLOAD_MAGIC: &[u8; 8] = b"DHRTPAY1";

/// Liest eine eingebettete `.dhc` aus der eigenen Exe (Bundle-Modus) -- oder
/// None, wenn kein Payload angehaengt ist (normaler Dev-Modus).
///
/// Sucht die Kennung RUECKWAERTS, statt sie in den letzten 16 Bytes zu
/// erwarten. Der Grund ist das Signieren: `signtool` (und `codesign` auf
/// macOS) haengt den Zertifikatsblock ans Dateiende -- danach sind die letzten
/// 16 Bytes nicht mehr unsere, und ein exportiertes Spiel fand sich selbst
/// nicht mehr (es verhielt sich wieder wie ein blankes `dhrt`). Andersherum
/// geht es nicht: erst signieren, dann anhaengen zerstoert jede Signatur --
/// empirisch geprueft, aus `Valid` wird `NotSigned`. Also muss die Reihenfolge
/// „exportieren, dann signieren" moeglich sein, und dafuer darf der Footer
/// nicht am Dateiende kleben.
/// Quelltext oder Bytecode? Entschieden wird das allein an der Endung.
///
/// Die alte Endung bleibt neben `.dh` gueltig: sie stammt aus der
/// GameBasic-Zeit, und wer noch ein altes Programm herumliegen hat, soll es
/// starten koennen, ohne es vorher umzubenennen. Geschrieben wird nur `.dh`.
///
/// Die alte Endung steht hier bewusst zusammengesetzt und nicht als Literal:
/// eine Massenersetzung ".gb" -> ".dh" hat diese Funktion beim Umbenennen
/// schon einmal zu `.dh || .dh` verstuemmelt.
fn ist_quelldatei(pfad: &str) -> bool {
    let p = pfad.to_lowercase();
    p.ends_with(".dh") || p.ends_with(ALTE_QUELL_ENDUNG)
}

/// `.gb` -- getrennt gehalten, siehe `ist_quelldatei`.
const ALTE_QUELL_ENDUNG: &str = ".gb";

fn eingebettetes_dhc() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let data = std::fs::read(&exe).ok()?;
    eingebettetes_dhc_in(&data)
}

/// Der reine Teil davon -- ohne Dateizugriff, damit er testbar ist.
fn eingebettetes_dhc_in(data: &[u8]) -> Option<String> {
    if data.len() < 16 { return None; }
    // Von hinten nach vorne. Der letzte Treffer ist der echte Footer: die
    // .dhc-Nutzlast liegt DAVOR, ein zufaelliges Vorkommen der acht Bytes im
    // JSON waere also weiter vorne. Trifft ein Kandidat nicht zu (etwa weil
    // die Bytes zufaellig im Signaturblock stehen), wird weiter vorne
    // gesucht, statt aufzugeben.
    let mut ende = data.len();
    while ende >= 16 {
        let pos = data[..ende].windows(8).rposition(|w| w == PAYLOAD_MAGIC)?;
        if pos >= 8 {
            let laengenfeld = pos - 8;
            let len = u64::from_le_bytes(
                data[laengenfeld..pos].try_into().ok()?) as usize;
            if len > 0 && len <= laengenfeld {
                if let Ok(s) = String::from_utf8(
                    data[laengenfeld - len..laengenfeld].to_vec()) {
                    return Some(s);
                }
            }
        }
        ende = pos;                     // strikt weiter vorne weitersuchen
    }
    None
}

/// WP A: die Argumente, die dem DH-PROGRAMM gehoeren (`ARGC`/`ARG$`), aus der
/// Runtime-Kommandozeile herausloesen -- alles hinter einem alleinstehenden
/// `--`.
///
/// Ohne `--` bekommt das Programm KEINE Argumente. Das ist Absicht: `dhrt run
/// spiel.dh --stoppable` soll `--stoppable` an die Runtime richten, nicht ans
/// Programm, und dhrt darf sich spaeter weitere Schalter zulegen, ohne dass ein
/// bestehendes Programm sie ploetzlich als seine liest.
///
/// **Nicht** fuer den Bundle-Modus (exportierte Exe) -- dort gibt es keine
/// Runtime-Argumente, also gehoeren alle dem Programm (siehe `main`).
fn setze_programm_args(raw: &[String]) {
    builtins::set_programm_args(match raw.iter().position(|s| s == "--") {
        Some(i) => raw[i + 1..].to_vec(),
        None => Vec::new(),
    });
}

/// Woerter hinter der Datei, aber vor einem `--`, erreichen das Programm
/// nicht (siehe oben) -- still verschluckt suchte man den Fehler im Programm
/// (gefunden mit der Kuehlschrank-App: ein Testserver bekam seinen Ordner
/// nie und schrieb neben sich). Schalter (`-x`, `--x`) bleiben still, sie
/// gehoeren der Runtime.
fn ohne_trenner_hinweis(rest: &[String], datei: &str) {
    let woerter: Vec<&String> = rest.iter().take_while(|s| s.as_str() != "--").filter(|s| !s.starts_with('-')).collect();
    if woerter.is_empty() {
        return;
    }
    let liste = woerter.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
    eprintln!("{}", meldung::t(&format!(
        "run: {} erreicht das Programm nicht -- seine Argumente stehen hinter einem `--`: dhrt run {} -- {}",
        liste, datei, liste)));
}

/// Die Fassung, wie ein Mensch sie nennt: "2026.8" statt "2026.8.0".
///
/// Cargo verlangt drei Stellen; die dritte ist hier immer 0 und wuerde nur
/// verwirren. `tests/test_version.py` haelt Cargo.toml, pyproject.toml und
/// `drachenhauch/__init__.py` auf demselben Stand.
fn fassung() -> String {
    let v = env!("CARGO_PKG_VERSION");
    v.strip_suffix(".0").unwrap_or(v).to_string()
}

/// Welche Cargo-Features stecken in DIESEM Binary?
///
/// Der Grund fuer diese Zeile: ein Bau ohne `--hardware` laesst `serial`,
/// `usb`, `bt` und `wifi` weg, ohne dass man es dem Programm ansieht -- und
/// die Meldung kommt dann erst beim ersten Aufruf, tief im Programm. Wer
/// `dhrt --version` tippt, soll das in einer Zeile sehen koennen.
fn eingebaut() -> String {
    bau::version_zeilen()
}

/// Eine Quelle (oder .dhc) lesen; die Meldung nennt den Pfad, wie er
/// geschrieben war, und spricht die Sprache der Laufzeit (`meldung::t`).
/// Bis 2026.53 standen dreizehn gleiche Bloecke hier, nur einer uebersetzt
/// (Bericht E5).
fn quelle_lesen(pfad: impl AsRef<std::path::Path>, anzeige: &str) -> Result<String, String> {
    std::fs::read_to_string(pfad).map_err(|e| meldung::t(&format!("Kann '{}' nicht lesen: {}", anzeige, e)))
}

const HILFE: &str = "\
dhrt -- die Drachenhauch-Runtime

  dhrt <datei.dh>              Programm ausfuehren (wie `run`)
  dhrt run <datei.dh> [-- ...] ausfuehren; alles hinter `--` gehoert dem Programm
  dhrt run --bilder N <datei.dh>  nach N Bildern von selbst beenden (headless pruefen)
  dhrt test [pfad ...]         Pruefprogramme suchen und laufen lassen
                               (--schnell ohne langsame Sammlungen, --filter TEXT)
  dhrt aufnehmen <programm.dh> <sammlung.dhtest> [\"Fall\"] [--bilder N]
                               Bedienung aufnehmen und als Pruefall anhaengen
  dhrt fmt <datei ...>         Schluesselwoerter gross schreiben
                               (--einruecken richtet auch die Einrueckung,
                                --pruefen schreibt nicht, meldet nur)
  dhrt --check <datei.dh> ...  nur uebersetzen und Probleme als JSON melden
  dhrt --export <datei.dh> [ziel]  zu einer eigenstaendigen .exe buendeln, mit der
                               kleinsten Laufzeit, der nichts fehlt (--voll: die ganze,
                               --mit-daten: auch SQLite-Datenbanken mitnehmen,
                               --symbol bild.ico|png: Symbol der .exe)
  dhrt debug <datei.dh>        Debug-Sitzung (JSON-Protokoll, fuer den Editor)
  dhrt profile <datei.dh>      Laufzeit je Zeile messen
  dhrt lsp                     Sprachserver (LSP ueber stdin/stdout, fuer VS Code)
  dhrt dap                     Debugger fuer Editoren (Debug Adapter Protocol, stdin/stdout)
  dhrt mcp                     Server fuer KI-Assistenten (Model Context Protocol, stdin/stdout)
  dhrt ki [befehle [wort ...]|voll] [-o datei]
                               Leitfaden und Befehlsliste fuer KI-Assistenten
  dhrt doku <prosa|grammatik|aenderungen|referenz>  Doku-Werkzeuge (dhrt doku fuer die Uebersicht)
  dhrt pruef [bloecke|namen|parameter|zaehlungen|konstanten|pfade|uebersetzung|
              beispiele|meldungen [--offen]|tray]  Doku gegen die Wirklichkeit
  dhrt paket <hole|entferne|liste|neu|suche>  Bibliotheken holen und teilen (dhrt paket fuer die Uebersicht)
  dhrt modul <neu <name> [ordner]|plattform>  ein eigenes Modul in Rust anfangen
  dhrt bild <datei> <ziel.png> [bilder]
                               ein Bild vom laufenden Programm sichern
  dhrt --version               Fassung und eingebaute Bestandteile
  dhrt --help                  diese Uebersicht

  dhrt call <datei.dh> <funktion> [argument]
                               eine Funktion rufen, Ergebnis als JSON (TASK_START)

Entwickler-Einstiege: --tokens, --ast, --dumpbc, --preprocess, --typen, --jit,
--verschmolzen, --fehlende

Englische Zweitnamen: record, image, lint, docs, package, ai; Schalter --frames,
--quick, --timeout, --case, --check, --indent, --spelling, --full, --with-data.

Handbuch: docs/README.md";

/// Die Uebersicht auf Englisch (Bericht 2, D7: bis 2026.54 waren die
/// Werkzeuge nur deutsch). `hilfe()` waehlt nach der Sprache der Laufzeit.
const HILFE_EN: &str = "\
dhrt -- the Drachenhauch runtime

  dhrt <file.dh>               run a program (like `run`)
  dhrt run <file.dh> [-- ...]  run; everything after `--` belongs to the program
  dhrt run --frames N <file.dh>  end by itself after N frames (headless checks)
  dhrt test [path ...]         find and run check programs
                               (--quick without slow collections, --filter TEXT)
  dhrt record <program.dh> <collection.dhtest> [\"case\"] [--frames N]
                               record operation and append it as a check case
  dhrt fmt <file ...>          write keywords in capitals
                               (--indent also fixes the indentation,
                                --check does not write, only reports)
  dhrt --check <file.dh> ...   only compile and report problems as JSON
  dhrt --export <file.dh> [target]  bundle into a stand-alone .exe, with the
                               smallest runtime that lacks nothing (--full: the whole one,
                               --with-data: take SQLite databases along too)
  dhrt debug <file.dh>         debug session (JSON protocol, for the editor)
  dhrt profile <file.dh>       measure the run time per line
  dhrt lsp                     language server (LSP over stdin/stdout, for VS Code)
  dhrt dap                     debugger for editors (Debug Adapter Protocol, stdin/stdout)
  dhrt mcp                     server for AI assistants (Model Context Protocol, stdin/stdout)
  dhrt ai [commands [word ...]|full] [-o file]
                               guide and command list for AI assistants
  dhrt docs <prosa|grammatik|aenderungen|referenz>  documentation tools (dhrt docs for the overview)
  dhrt lint [bloecke|namen|parameter|zaehlungen|konstanten|pfade|uebersetzung|
              beispiele|meldungen [--offen]|tray]  documentation against reality
  dhrt package <hole|entferne|liste|neu|suche>  fetch and share libraries (dhrt package for the overview)
  dhrt module <neu <name> [folder]|plattform>  start a module of your own in Rust
  dhrt image <file> <target.png> [frames]
                               save a picture of the running program
  dhrt --version               version and built-in parts
  dhrt --help                  this overview

  dhrt call <file.dh> <function> [argument]
                               call a function, result as JSON (TASK_START)

Developer entries: --tokens, --ast, --dumpbc, --preprocess, --typen, --jit,
--verschmolzen, --fehlende

The German names (aufnehmen, bild, pruef, doku, paket, ki; --bilder, --schnell ...)
still work.

Manual: docs/en/README.md";

fn hilfe() -> &'static str { meldung::wort(HILFE, HILFE_EN) }

/// Unterbefehle und Schalter, die ein Argument brauchen -- ohne es meldet
/// `main` die passende Zeile der Hilfe.
const UNTERBEFEHLE: &[&str] = &["run", "debug", "profile", "bild", "call", "--check", "--export",
    "--tokens", "--ast", "--dumpbc", "--preprocess", "--typen", "--jit", "--verschmolzen"];

fn main() -> ExitCode {
    // Ein Fensterprogramm ohne Konsole (exportiert mit Fenster, dhrtw.exe):
    // Fehler auf stderr gingen ins Leere -- am Ende als Meldungsfenster
    // zeigen (konsole.rs).
    let fang = konsole::fangen();
    // Ein Absturz in einer Bibliothek soll nicht stumm enden (absturz.rs).
    absturz::einrichten(fang.aktiv());
    let code = main_innen();
    fang.ende(code != ExitCode::SUCCESS);
    code
}

fn main_innen() -> ExitCode {
    // MILLIS/TIMER zaehlen ab hier: "seit Programmstart" soll auch dann
    // stimmen, wenn das Programm erst nach dem Laden von Bildern misst.
    builtins::uhr_starten();
    // Die Testvariablen, mit denen wir gestartet wurden -- nur sie gehen
    // nicht an Kinder weiter (prozess::test_variablen_entfernen).
    prozess::start_merken();
    // Front-End-Debug: `dhrt --tokens <datei.dh>` gibt den Token-Strom als
    // kanonisches JSON aus (Parity-Vergleich mit dem Python-Lexer).
    {
        // Review-Fund: `std::env::args()` paniked bei nicht-UTF8-Argumenten
        // (auf Unix moeglich, z.B. ein Dateiname in Latin-1) -- `args_os()` +
        // verlustbehaftete Konvertierung crasht dort nie, sondern ersetzt nur
        // ungueltige Bytes.
        let mut raw: Vec<String> = std::env::args_os().map(|s| s.to_string_lossy().into_owned()).collect();
        // Englische Zweitnamen der Unterbefehle (`dhrt lint` = `dhrt pruef`).
        // Eine Datei, die wirklich so heisst, laeuft weiter wie bisher.
        if raw.len() >= 2 && !std::path::Path::new(&raw[1]).exists() {
            if let Some(de) = crate::argument::unterbefehl_de(&raw[1]) { raw[1] = de.to_string(); }
        }
        // Bewusst in DIESEM Block (nur wenn keine Exe mit eingebettetem
        // Programm vorliegt): eine exportierte .exe IST das Programm, ihr
        // gehoeren alle Argumente -- `meinspiel.exe --version` soll das
        // Spiel starten und nicht die Runtime ausfragen.
        if raw.len() >= 2 && matches!(raw[1].as_str(), "--version" | "-V") {
            // Eine Vorschau sagt Datum und Commit dazu -- hinter der Nummer,
            // die zweite Spalte bleibt die Fassung (release.yml liest sie).
            match crate::paket::vorschau() {
                Some(v) => println!("dhrt {} (Vorschau {})", fassung(), v),
                None => println!("dhrt {}", fassung()),
            }
            println!("{}", eingebaut());
            return ExitCode::SUCCESS;
        }
        if raw.len() >= 2 && matches!(raw[1].as_str(), "--help" | "-h" | "/?") {
            println!("{}", hilfe());
            return ExitCode::SUCCESS;
        }
        if raw.len() >= 3 && raw[1] == "--tokens" {
            return tokens_main(&raw[2]);
        }
        // M1: welchen Typ der Compiler jedem Ausdruck zuschreibt
        // (`? ` = unbekannt). Uebersetzt nur, laeuft nicht.
        if raw.len() >= 3 && raw[1] == "--typen" {
            let src = match quelle_lesen(&raw[2], &raw[2]) {
                Ok(t) => t,
                Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
            };
            let base = std::path::Path::new(&raw[2]).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
            std::env::set_var("DHRT_TYPES_LIST", "1");
            return match compile_source(&src, &base, &raw[2]) {
                Ok(_) => ExitCode::SUCCESS,
                Err(code) => code,
            };
        }
        // M2: welche Folgen beim Laden zu Superinstruktionen markiert werden
        // (`model::verschmelzen`) -- je Funktion "Stelle Art". Uebersetzt nur.
        // M3: welche Funktionen Maschinencode bekaemen und warum die anderen
        // nicht. Uebersetzt nur (das Programm laeuft nicht).
        #[cfg(feature = "jit")]
        if raw.len() >= 3 && raw[1] == "--jit" {
            let src = match quelle_lesen(&raw[2], &raw[2]) {
                Ok(t) => t,
                Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
            };
            let base = std::path::Path::new(&raw[2]).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
            let prog = match compile_source_programm(&src, &base, &raw[2]) { Ok(p) => p, Err(c) => return c };
            for (name, was) in jit::bericht(&prog) { println!("{}: {}", name, was); }
            if let Err(e) = jit::Jit::neu(&prog) { println!("{}", meldung::t(&format!("FEHLER beim Erzeugen: {}", e))); return ExitCode::from(1); }
            return ExitCode::SUCCESS;
        }
        if raw.len() >= 3 && raw[1] == "--verschmolzen" {
            let src = match quelle_lesen(&raw[2], &raw[2]) {
                Ok(t) => t,
                Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
            };
            let base = std::path::Path::new(&raw[2]).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
            let prog = match compile_source_programm(&src, &base, &raw[2]) { Ok(p) => p, Err(c) => return c };
            let arten = ["", "wert", "lokal", "global", "sprung-falsch", "sprung-wahr"];
            let mut fns: Vec<&model::Func> = vec![&prog.main];
            fns.extend(prog.functions.iter());
            let mut klassen: Vec<_> = prog.classes.values().collect();
            klassen.sort_by(|a, b| a.name.cmp(&b.name));
            for k in klassen {
                let mut ms: Vec<_> = k.methods.values().collect();
                ms.sort_by(|a, b| a.name.cmp(&b.name));
                fns.extend(ms);
            }
            for f in fns {
                for (i, ins) in f.code.iter().enumerate() {
                    if ins.schnell != 0 {
                        println!("{} {} {}", if f.name.is_empty() { "(haupt)" } else { &f.name }, i,
                                 arten.get(ins.schnell as usize).copied().unwrap_or("?"));
                    }
                }
            }
            return ExitCode::SUCCESS;
        }
        if raw.len() >= 3 && raw[1] == "--ast" {
            return ast_main(&raw[2]);
        }
        // Debug: kompiliert die Quelle und gibt das .dhc-JSON aus (Bytecode-Dump).
        if raw.len() >= 3 && raw[1] == "--dumpbc" {
            let src = match quelle_lesen(&raw[2], &raw[2]) {
                Ok(t) => t,
                Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
            };
            let base = std::path::Path::new(&raw[2]).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
            return match compile_source(&src, &base, &raw[2]) {
                Ok(j) => { println!("{}", serde_json::to_string_pretty(&j).unwrap_or_default()); ExitCode::SUCCESS }
                Err(code) => code,
            };
        }
        // Editor/LSP-Diagnostik: kompiliert die Quelle und gibt gefundene
        // Probleme als JSON-Array auf stdout aus (leer = sauber). Exit 0 auch
        // bei Diagnosen -- so unterscheidet der Editor "Probleme gefunden" von
        // "Tool-Fehler" (I/O -> Exit 1).
        if raw.len() >= 3 && raw[1] == "--check" {
            return check_main(&raw[2..]);
        }
        // Entwickler-Einstieg: die Quelle nach dem IMPORT-Preprocessor, so wie
        // der Lexer sie sieht (`--tokens`, `--ast` und `--dumpbc` zeigen die
        // Stufen danach; docs/werkzeuge.md). `--runsrc` gibt es seit 2026.54
        // nicht mehr -- `dhrt run` tut dasselbe (Bericht C5).
        if raw.len() >= 3 && raw[1] == "--preprocess" {
            return preprocess_main(&raw[2]);
        }
        // `dhrt fmt [--pruefen] <datei ...>` -- Einrueckung richten.
        if raw.len() >= 2 && raw[1] == "fmt" {
            let nur_pruefen = raw[2..].iter().any(|a| crate::argument::schalter_ist(a, "--pruefen"));
            let einruecken = raw[2..].iter().any(|a| crate::argument::schalter_ist(a, "--einruecken"));
            let schreibweise = raw[2..].iter().any(|a| crate::argument::schalter_ist(a, "--schreibweise"));
            let dateien: Vec<String> = raw[2..].iter()
                .filter(|a| !a.starts_with("--")).cloned().collect();
            return fmt_main(&dateien, nur_pruefen, einruecken, schreibweise);
        }
        // `dhrt test [pfad ...]` -- Pruefprogramme suchen und laufen lassen.
        // Ohne Pfad das aktuelle Verzeichnis.
        if raw.len() >= 2 && raw[1] == "test" {
            return test_main(&raw[2..]);
        }
        // `dhrt lsp` -- der Sprachserver fuer VS Code und jede andere IDE.
        if raw.len() >= 2 && raw[1] == "lsp" {
            return lsp::serve();
        }
        // `dhrt dap` -- der Debugger fuer Editoren mit Debug Adapter Protocol.
        if raw.len() >= 2 && raw[1] == "dap" {
            return dap::main(&raw[2..]);
        }
        // `dhrt mcp` -- Server fuer KI-Assistenten (Model Context Protocol).
        if raw.len() >= 2 && raw[1] == "mcp" {
            return mcp::main(&raw[2..]);
        }
        // `dhrt ki` -- Leitfaden und Befehlsliste fuer KI-Assistenten.
        if raw.len() >= 2 && raw[1] == "ki" {
            return ki::main(&raw[2..]);
        }
        // `dhrt doku prosa|grammatik|referenz` -- die Doku-Werkzeuge.
        if raw.len() >= 2 && raw[1] == "doku" {
            return doku::main(&raw[2..]);
        }
        // `dhrt pruef tray` -- das Tray-Symbol des Systems einmal echt
        // durchlaufen lassen (braucht kein Repo, laeuft auch ohne Grafik).
        if raw.len() >= 3 && raw[1] == "pruef" && raw[2] == "tray" {
            #[cfg(any(feature = "graphics", feature = "tray"))]
            return tray::selbsttest_main();
            #[cfg(not(any(feature = "graphics", feature = "tray")))]
            {
                println!("UEBERSPRINGEN: dieser Bau hat kein Tray-Symbol (Feature tray)");
                return ExitCode::SUCCESS;
            }
        }
        // `dhrt pruef ...` -- die Doku-Pruefer.
        if raw.len() >= 2 && raw[1] == "pruef" {
            return pruef::main(&raw[2..]);
        }
        // `dhrt aufnehmen programm.dh ziel.dhtest [name] [--bilder N]` -- die
        // Bedienung aufnehmen und als Fall einer Pruefsammlung anhaengen.
        if raw.len() >= 2 && raw[1] == "aufnehmen" {
            return aufnahme::main(&raw[2..]);
        }
        // `dhrt paket ...` -- Bibliotheken holen und teilen.
        if raw.len() >= 2 && raw[1] == "paket" {
            return paket::main(&raw[2..]);
        }
        // `dhrt modul neu <name>` -- ein eigenes Modul anfangen.
        if raw.len() >= 2 && raw[1] == "modul" {
            return modulvorlage::main(&raw[2..]);
        }
        if raw.len() >= 3 && raw[1] == "run" {
            // `--bilder N`: nach N Bildern hoert das Programm von selbst auf --
            // dasselbe Kennzeichen, das DHRT_FRAMES setzt und QUITREQUESTED
            // liest. Aus einem PROGRAMM heraus kam man an die Umgebungsvariable
            // nicht: PROCESS_START nimmt sie dem Kind ab, damit ein gestartetes
            // Spiel nicht nach N Bildern stirbt. Wer die Grenze WILL, sagt sie
            // hier. Ein Programm, das QUITREQUESTED gar nicht fragt, laeuft
            // weiter -- genau daran erkennt man es.
            let mut i = 2;
            while i < raw.len() && crate::argument::schalter_ist(&raw[i], "--bilder") {
                match raw.get(i + 1).and_then(|s| s.parse::<u32>().ok()) {
                    Some(n) => std::env::set_var("DHRT_FRAMES", n.to_string()),
                    None => {
                        eprintln!("{}", crate::meldung::t("dhrt run: --bilder erwartet eine Zahl"));
                        return ExitCode::from(2);
                    }
                }
                i += 2;
            }
            let Some(datei) = raw.get(i) else {
                eprintln!("run: keine Datei angegeben");
                return ExitCode::from(2);
            };
            ohne_trenner_hinweis(&raw[i + 1..], datei);
            setze_programm_args(&raw);
            return run_main(datei);
        }
        // `dhrt bild <quelle.dh> <ziel.png> [bilder]` -- ein Programm N Bilder
        // lang laufen lassen und das letzte als PNG sichern.
        //
        // Das konnte die Laufzeit schon ueber die Umgebungsvariablen
        // DHRT_FRAMES/DHRT_SCREENSHOT; nur kam man dort aus einem PROGRAMM
        // heraus nicht hin -- PROCESS_START nimmt sie dem Kind ab, damit ein
        // gestartetes Spiel nicht nach N Bildern stirbt. Als eigener Befehl
        // ist es auch die ehrlichere Form: wer ein Bild will, sagt das.
        if raw.len() >= 4 && raw[1] == "bild" {
            // Eine Bildzahl, die keine ist, meldet sich wie bei `run --bilder`
            // -- bis 2026.54 nahm `dhrt bild x y abc` still 90 (Bericht 3, G1).
            let bilder = match raw.get(4) {
                None => 90,
                Some(s) => match s.parse::<u32>() {
                    Ok(n) => n,
                    Err(_) => {
                        eprintln!("{}", crate::meldung::t(&format!("dhrt bild: die Bildzahl ist eine ganze Zahl, nicht '{}'", s)));
                        return ExitCode::from(2);
                    }
                },
            };
            std::env::set_var("DHRT_FRAMES", bilder.to_string());
            // Ein relatives Ziel liegt neben der Quelle (dhrt bild wechselt
            // dorthin); DHRT_SCREENSHOT selbst gilt vom Startort aus.
            let ziel = std::path::Path::new(&raw[3]);
            let ziel = if ziel.is_absolute() { ziel.to_path_buf() } else {
                std::path::Path::new(&raw[2]).parent().map(|d| d.join(ziel)).unwrap_or_else(|| ziel.to_path_buf())
            };
            std::env::set_var("DHRT_SCREENSHOT", &ziel);
            // Aus dem Blick: ein Bild zu machen soll nicht die Arbeit stoeren.
            std::env::set_var("DHRT_OFFSCREEN", "1");
            // Nach dem Bild ENDEN: das Bildlimit wirkt sonst nur ueber
            // QUITREQUESTED, und ein Programm mit `WHILE TRUE` liefe nach dem
            // gesicherten Bild endlos weiter -- der Aufrufer wartet dann ewig.
            std::env::set_var("DHRT_FRAME_END", "1");
            setze_programm_args(&raw);
            return run_main(&raw[2]);
        }
        // `dhrt call <datei.dh> <funktion> [argument]` -- EINE Funktion
        // ausfuehren, ohne das Hauptprogramm zu fahren. Grundlage fuer
        // TASK_START (Auftrag als eigener Prozess statt als Thread, weil
        // `Program` weder Send noch Sync ist). Ausgabe ist EINE JSON-Zeile,
        // wie bei --check/profile/debug -- der Aufrufer ist eine Maschine.
        if raw.len() >= 4 && raw[1] == "call" {
            setze_programm_args(&raw);
            // `--args-stdin`: die Argumente kommen als JSON-Feld ueber die
            // Standardeingabe (so ruft TASK_START -- die Befehlszeile ist unter
            // Windows auf ~32 000 Zeichen begrenzt).
            if raw.len() == 5 && raw[4] == "--args-stdin" {
                let mut text = String::new();
                if let Err(e) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut text) {
                    return call_fehler(&format!("Argumente nicht lesbar: {}", e));
                }
                return match serde_json::from_str::<Vec<String>>(&text) {
                    Ok(args) => call_main(&raw[2], &raw[3], args),
                    Err(e) => call_fehler(&format!("Argumente sind kein JSON-Feld aus Texten: {}", e)),
                };
            }
            return call_main(&raw[2], &raw[3], raw[4..].to_vec());
        }
        // Stufe B (Phase 3): `dhrt profile datei.dh` -- instrumentierter Lauf,
        // gibt pro-Zeile Count+Zeit als JSON-Blob aus (Editor aggregiert pro
        // Scope via symbols.scan_scopes). Ersetzt den Tree-Walker-Profiler.
        if raw.len() >= 3 && raw[1] == "profile" {
            // `--stoppable`: Editor-Stop-Button via stdin-Zeile/EOF (haelt stdin
            // belegt -> nur wenn der Aufrufer das will; ein direkter Terminal-Lauf
            // ohne Flag laesst stdin fuer INPUT frei).
            let stoppable = raw[2..].iter().any(|a| a == "--stoppable");
            setze_programm_args(&raw);
            match raw[2..].iter().find(|a| !a.starts_with("--")) {
                Some(p) => return profile_main(p, stoppable),
                None => { eprintln!("{}", crate::meldung::t("dhrt profile: keine Datei angegeben")); return ExitCode::from(2); }
            }
        }
        // Stufe B (Phase 3c): `dhrt debug datei.dh` -- interaktiver Debugger ueber
        // ein newline-JSON-Protokoll (stdin: Kommandos, stdout: Events). Ersetzt
        // den Tree-Walker-Debugger.
        if raw.len() >= 3 && raw[1] == "debug" {
            setze_programm_args(&raw);
            return debug_main(&raw[2]);
        }
        // Selbst-Export: `dhrt --export datei.dh [out_dir]` buendelt das
        // Programm aus Quelltext zu einer eigenstaendigen Exe (ohne Python).
        if raw.len() >= 3 && raw[1] == "--export" {
            // `--mit-daten` darf an beliebiger Stelle stehen und ist KEIN
            // Ausgabeverzeichnis -- sonst landete das Bundle in einem Ordner
            // namens "--mit-daten".
            let mit_daten = raw.iter().any(|a| crate::argument::schalter_ist(a, "--mit-daten"));
            // Seit 2026.52 schlank von selbst: die kleinste Laufzeit, der
            // nichts fehlt ("Hallo Welt" brachte sonst 45 MB mit). `--voll`
            // nimmt die ganze, `--schlank` bleibt erlaubt.
            let schlank = !raw.iter().any(|a| crate::argument::schalter_ist(a, "--voll"));
            // `--symbol bild.ico|png`: das Programmsymbol der Exe (Windows;
            // Bildzwilling, Befund 17). Sein Wert ist kein Ausgabeort.
            let symbol_an = raw.iter().position(|a| crate::argument::schalter_ist(a, "--symbol"));
            let symbol = match symbol_an {
                Some(i) => match raw.get(i + 1).filter(|a| !a.starts_with("--")) {
                    Some(s) => Some(s.as_str()),
                    None => { eprintln!("{}", meldung::t("dhrt --export: --symbol braucht eine Datei (.ico oder ein Bild, etwa .png)")); return ExitCode::from(2); }
                },
                None => None,
            };
            let out = raw.iter().enumerate().skip(3)
                .find(|(i, a)| !a.starts_with("--") && symbol_an.map(|s| *i != s + 1).unwrap_or(true))
                .map(|(_, s)| s.as_str());
            // `--fenster` / `--konsole`: welches Subsystem die Exe unter Windows
            // bekommt; ohne entscheidet der Export am Programm (konsole.rs).
            let fenster = if raw.iter().any(|a| crate::argument::schalter_ist(a, "--fenster")) { Some(true) }
                else if raw.iter().any(|a| crate::argument::schalter_ist(a, "--konsole")) { Some(false) } else { None };
            return export_main(&raw[2], out, mit_daten, schlank, symbol, fenster);
        }
        // `dhrt --fehlende name ...`: welche dieser Befehle hat DIESER Bau
        // nicht? So fragt `--export --schlank` die kleinen Laufzeiten.
        if raw.len() >= 2 && raw[1] == "--fehlende" {
            return fehlende_main(&raw[2..]);
        }
    }

    // Bundle-Modus: eingebettete .dhc am Ende der eigenen Exe?
    if let Some(text) = eingebettetes_dhc() {
        // WP A: die exportierte Exe IST das Programm -- es gibt keine
        // Runtime-Argumente, von denen zu trennen waere. Also gehoeren alle
        // hinter dem Programmnamen ihm, ohne `--`-Konvention (`meins.exe datei.csv`
        // soll einfach funktionieren). Deshalb steht der Aufruf hier und nicht
        // gemeinsam mit den `dhrt`-Unterbefehlen weiter oben.
        builtins::set_programm_args(std::env::args_os().skip(1)
            .map(|s| s.to_string_lossy().into_owned()).collect());
        // Ins Exe-Verzeichnis wechseln, damit relative Asset-Pfade
        // (LOADIMAGE("assets/...")) auch beim Doppelklick von ueberall stimmen.
        // Den Ort des Aufrufs vorher hinterlegen wie `dhrt run` -- sonst haette
        // ein exportiertes Werkzeug keinen Weg, `meins.exe daten/x.csv` zu
        // finden (STARTDIR$/ARGPATH$; bis 2026.28 fehlte das hier).
        ins_quellverzeichnis_exe();
        let label = std::env::current_exe().ok()
            .and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "spiel".into());
        return run_dhc_text(&text, &label);
    }

    // WASM/Web (emscripten): Programm aus einem festen Pfad im virtuellen FS
    // (vom Build via --embed-file eingebettet bzw. vom JS-Harness per
    // FS.writeFile reingeschrieben). Seit dem Front-End-Port (Stufe 1-5) kann
    // dhrt die `.dh`-QUELLE selbst kompilieren -> der Playground braucht KEIN
    // vorab-kompiliertes .dhc (und kein Pyodide) mehr. `/program.dh` (Quelle)
    // hat Vorrang; `/program.dhc` (vorkompiliert) bleibt als Fallback. Hier
    // steht bewusst KEINE Duldung der alten Namen: das virtuelle Dateisystem
    // wird bei jedem Bau frisch befuellt, ein altes `/program.gb` kann es
    // also gar nicht geben. Siehe web/ + docs/web-playground.md.
    #[cfg(target_os = "emscripten")]
    {
        // Was das Programm schreibt, ueberlebt das Neuladen (web_speicher.rs).
        web_speicher::einrichten();
        if let Ok(src) = std::fs::read_to_string("/program.dh") {
            let code = compile_and_run_source(&src, std::path::Path::new("/"), "playground");
            web_speicher::sichern();
            return code;
        }
        if let Ok(text) = std::fs::read_to_string("/program.dhc") {
            let code = run_dhc_text(&text, "playground");
            web_speicher::sichern();
            return code;
        }
    }

    let args: Vec<String> = std::env::args_os().map(|s| s.to_string_lossy().into_owned()).collect();
    // Hauptprogramm eines .app-Bundles, ohne Argumente gestartet (Finder,
    // Dock): die IDE aus Contents/Resources starten (appstart.rs).
    if appstart::ohne_argumente(&args) {
        if let Some(res) = std::env::current_exe().ok().map(strip_extended_prefix)
            .and_then(|exe| appstart::bundle_resources(&exe))
        {
            let ide = appstart::vorbereiten(&res);
            return run_main(&ide.to_string_lossy());
        }
    }
    if args.len() < 2 {
        // Review-Fund: `args[0]` indexierte unbedingt, aber `args.len() < 2`
        // schliesst auch `len == 0` (leeres argv, z.B. via execve) ein --
        // ein zweiter Panic direkt im Fehlerpfad. `argv[0]` als Programmname
        // ist per Konvention ohnehin praesent, `.get(0)` mit Fallback ist der
        // billige, sichere Weg.
        eprintln!("{} {} <{}>", meldung::wort("Aufruf:", "Usage:"), args.first().map(String::as_str).unwrap_or("dhrt"), meldung::wort("datei.dh|datei.dhc", "file.dh|file.dhc"));
        return ExitCode::from(2);   // falscher Aufruf (Bericht 3, G1)
    }
    let path = &args[1];
    // Ein Unterbefehl, dem sein Argument fehlt (`dhrt run`): seine Zeile aus
    // der Hilfe statt "Kann 'run' nicht lesen" (Bericht E5). Eine Datei, die
    // wirklich so heisst, laeuft weiter wie bisher.
    if UNTERBEFEHLE.contains(&path.as_str()) && !std::path::Path::new(path).exists() {
        eprintln!("{}", meldung::t(&format!("dhrt {}: es fehlt, was der Befehl braucht", path)));
        let namen: Vec<&str> = std::iter::once(path.as_str()).chain(crate::argument::unterbefehl_en(path)).collect();
        for z in hilfe().lines().filter(|z| namen.iter().any(|n| z.trim_start().starts_with(&format!("dhrt {} ", n))
                                         || z.trim_start() == format!("dhrt {}", n))) {
            eprintln!("{}", z);
        }
        return ExitCode::from(2);
    }
    // Hier ist klar: keine eingebettete Exe (Bundle-Zweig oben hat nicht
    // gegriffen), also ein Runtime-Aufruf -- `--`-Konvention.
    setze_programm_args(&args);
    // Komfort: `dhrt datei.dh` (ohne `run`) wird wie `dhrt run datei.dh`
    // behandelt -- aus Quelltext, mit chdir. `.dhc` laeuft den VM-Pfad.
    if ist_quelldatei(path) {
        return run_main(path);
    }
    // Optionales Quell-Label fuer Fehlermeldungen; sonst der .dhc-Pfad.
    let source_label = args.get(2).cloned().unwrap_or_else(|| path.clone());
    let text = match quelle_lesen(path, path) {
        Ok(t) => t,
        Err(m) => {
            eprintln!("{}", m);
            return ExitCode::from(1);
        }
    };
    run_dhc_text(&text, &source_label)
}

/// Was auf dem Block-Stapel des Formatierers liegt.
///
/// `Case` braucht eine eigene Marke, weil `END SELECT` ZWEI Ebenen schliesst:
/// den Rumpf des letzten CASE und das SELECT selbst. Genau dieser Fall hat
/// die erste, stapellose Fassung verraten -- sie schrieb die CASE-Zeilen eine
/// Ebene zu weit links und war damit in 26 Beispieldateien anderer Meinung
/// als der Hausstil.
#[derive(PartialEq, Clone, Copy)]
enum Block { Select, Case, Andere, Schnittstelle }

/// Ist dieses Token ein Schluesselwort (und nicht Name, Zahl, Text, Zeichen)?
fn ist_schluesselwort(t: lexer::Tt) -> bool {
    use lexer::Tt::*;
    !matches!(t,
        Number | Str | Ident | Newline | Eof
        | Plus | Minus | StarT | Slash | Intdiv | Caret | Eq | Neq | Lt | Gt
        | Leq | Geq | Lparen | Rparen | Lbracket | Rbracket | Lbrace | Rbrace
        | Comma | Dot | Semicolon | Colon | PlusEq | MinusEq | StarEq | SlashEq
        | Ellipsis)
}

/// Schluesselwoerter gross schreiben -- und sonst NICHTS anfassen.
///
/// Das ist der Teil eines Formatierers, der **verlustfrei** ist: Drachenhauch
/// ignoriert Gross-/Kleinschreibung, also schreibt jeder anders (`If x Then`,
/// `if x then`, `IF x THEN`). Die Ersetzung geschieht an den Token-Positionen
/// des Lexers, nie am Text -- ein `end` in einer Zeichenkette oder einem
/// Kommentar bleibt damit unberuehrt.
///
/// Gross geschrieben wird das Wort, das DASTEHT (`elif` -> `ELIF`), nicht
/// sein kanonischer Name (`ELSEIF`): der Formatierer soll die Schreibweise
/// vereinheitlichen, nicht den Wortschatz.
fn schluesselwoerter_gross(quelle: &str, toks: &[lexer::Token]) -> Vec<String> {
    let mut zeilen: Vec<Vec<char>> = quelle.lines().map(|z| z.chars().collect()).collect();
    let declare = declare_woerter(toks);
    for (i, t) in toks.iter().enumerate() {
        let kontext = declare.contains(&i);
        if !ist_schluesselwort(t.tt) && !kontext { continue; }
        // Ein Schluesselwort als Name eines benannten Arguments
        // (`REPLACE$(s, old: "-", new: "+")`) ist ein Name, kein Befehl.
        if !kontext && i > 0 && toks.get(i + 1).map(|n| n.tt) == Some(lexer::Tt::Colon)
            && matches!(toks[i - 1].tt, lexer::Tt::Lparen | lexer::Tt::Comma) { continue; }
        let Some(zeile) = zeilen.get_mut(t.line.saturating_sub(1)) else { continue };
        let start = t.col.saturating_sub(1);        // col ist 1-basiert
        // Das Wort an dieser Stelle abgreifen (Buchstaben/Ziffern/Unterstrich)
        // und in Grossbuchstaben zurueckschreiben. Gleiche Laenge, also
        // verschiebt sich nichts -- die uebrigen Token behalten ihre Spalte.
        let mut ende = start;
        while ende < zeile.len()
            && (zeile[ende].is_alphanumeric() || zeile[ende] == '_') { ende += 1; }
        if ende == start { continue; }
        let wort: String = zeile[start..ende].iter().collect();
        // GEGENPROBE: steht an dieser Stelle wirklich dieses Schluesselwort?
        //
        // Nicht jedes Token sitzt dort, wo sein Text steht: der Lexer loest
        // einen f-String noch waehrend des Lesens in eine ganze
        // Token-Folge auf (`("a" + STR$(x))`), und die geerbt alle die
        // Position des `f`. Ohne diese Probe wurde daraus `F"..."` -- in
        // 108_skeletal_anim.dh beim ersten Lauf ueber den Bestand
        // tatsaechlich passiert.
        let passt = if kontext {
            matches!(&t.val, lexer::Val::Str(v) if *v == wort.to_lowercase())
        } else {
            lexer::keyword(&wort.to_lowercase()) == Some(t.tt)
        };
        if !passt { continue; }
        let gross: Vec<char> = wort.to_uppercase().chars().collect();
        // Nur ersetzen, wenn die Laenge stimmt: bei Sonderzeichen kann
        // to_uppercase laenger werden (das deutsche Eszett), und dann waere
        // jede folgende Spalte in dieser Zeile verschoben. Schluesselwoerter
        // sind reines ASCII, der Fall kann also nur bei einem Irrtum
        // auftreten -- dann lieber nichts tun.
        if gross.len() != ende - start { continue; }
        zeile[start..ende].copy_from_slice(&gross);
    }
    zeilen.into_iter().map(|z| z.into_iter().collect()).collect()
}

/// Die Woerter einer `DECLARE ... LIB`-Zeile, die gross gehoeren, obwohl sie
/// keine Schluesselwoerter sind (Indizes in `toks`): DECLARE, LIB, ALIAS,
/// BYVAL und die Typwoerter hinter AS (`LONG`, `ZEIGER`, `TEXT` ...).
/// Beginnt bei `i` der Kopf einer Schnittstelle (`INTERFACE Name`,
/// `INTERFACE Name EXTENDS ...`)? Wie `Parser::ist_interface_kopf`.
fn ist_interface_kopf(toks: &[lexer::Token], i: usize) -> bool {
    use lexer::Tt;
    toks[i].tt == Tt::Ident && matches!(&toks[i].val, lexer::Val::Str(v) if v == "interface")
        && toks.get(i + 1).is_some_and(|t| t.tt == Tt::Ident)
        && toks.get(i + 2).is_none_or(|t| matches!(t.tt, Tt::Newline | Tt::Colon | Tt::Eof | Tt::Extends))
}

fn declare_woerter(toks: &[lexer::Token]) -> std::collections::HashSet<usize> {
    use lexer::Tt;
    let wert = |t: &lexer::Token| match &t.val { lexer::Val::Str(v) => v.clone(), _ => String::new() };
    let mut aus = std::collections::HashSet::new();
    let mut i = 0;
    while i < toks.len() {
        let zeilenanfang = i == 0 || matches!(toks[i - 1].tt, Tt::Newline | Tt::Colon);
        // INTERFACE und IMPLEMENTS sind Woerter im Zusammenhang wie DECLARE:
        // `INTERFACE Name` am Anfang, `END INTERFACE`, `IMPLEMENTS` im Kopf
        // einer Klasse. Eine Variable `interface` bleibt, wie sie ist.
        if zeilenanfang && ist_interface_kopf(toks, i) { aus.insert(i); }
        if toks[i].tt == Tt::End && toks.get(i + 1).is_some_and(|t| t.tt == Tt::Ident && wert(t) == "interface")
            && toks.get(i + 2).is_none_or(|t| matches!(t.tt, Tt::Newline | Tt::Colon | Tt::Eof)) {
            aus.insert(i + 1);
        }
        if zeilenanfang && toks[i].tt == Tt::Class {
            let mut j = i + 1;
            while j < toks.len() && !matches!(toks[j].tt, Tt::Newline | Tt::Colon | Tt::Eof) {
                if toks[j].tt == Tt::Ident && wert(&toks[j]) == "implements" && toks[j - 1].tt == Tt::Ident {
                    aus.insert(j);
                }
                j += 1;
            }
        }
        if zeilenanfang && toks[i].tt == Tt::Ident && wert(&toks[i]) == "declare"
            && toks.get(i + 1).is_some_and(|t| matches!(t.tt, Tt::Sub | Tt::Function)) {
            aus.insert(i);
            let mut j = i + 2;
            // In den Klammern eines Rueckrufs (`AS FUNCTION(ZEIGER, LONG)`)
            // darf ein Typwort auch ohne Namen und AS stehen.
            let mut im_rueckruf = false;
            while j < toks.len() && !matches!(toks[j].tt, Tt::Newline | Tt::Eof) {
                match toks[j].tt {
                    Tt::Lparen if j >= 2 && matches!(toks[j - 1].tt, Tt::Function | Tt::Sub)
                        && toks[j - 2].tt == Tt::As => im_rueckruf = true,
                    Tt::Rparen => im_rueckruf = false,
                    _ => {}
                }
                if toks[j].tt == Tt::Ident {
                    let w = wert(&toks[j]);
                    let nach_as = toks[j - 1].tt == Tt::As
                        || (im_rueckruf && matches!(toks[j - 1].tt, Tt::Lparen | Tt::Comma)
                            && toks.get(j + 1).map(|t| t.tt) != Some(Tt::As));
                    // LIB/ALIAS nur vor ihrem Text, BYVAL nur vor einem Namen --
                    // ein Parameter darf `lib` heissen.
                    let folgt = toks.get(j + 1).map(|t| t.tt);
                    if (matches!(w.as_str(), "lib" | "alias") && folgt == Some(Tt::Str))
                        || (w == "lib" && j == i + 3 && folgt == Some(Tt::Ident))
                        || (w == "byval" && folgt == Some(Tt::Ident))
                        || (nach_as && ffi::typ_zeichen(&w).is_some()) {
                        aus.insert(j);
                    }
                }
                j += 1;
            }
            i = j;
        }
        // `STRUCT name LAYOUT C [PACK n]` bis `END STRUCT`: LAYOUT, C, PACK
        // und die Typwoerter hinter AS (auch TEXT/WTEXT vor `* n`).
        if zeilenanfang && i < toks.len() && toks[i].tt == Tt::Struct
            && toks.get(i + 2).is_some_and(|t| t.tt == Tt::Ident && wert(t) == "layout") {
            aus.insert(i + 2);
            let mut j = i + 3;
            if toks.get(j).is_some_and(|t| t.tt == Tt::Ident && wert(t) == "c") { aus.insert(j); j += 1; }
            if toks.get(j).is_some_and(|t| t.tt == Tt::Ident && wert(t) == "pack") { aus.insert(j); }
            while j < toks.len() && !(toks[j].tt == Tt::End && toks.get(j + 1).is_some_and(|t| t.tt == Tt::Struct)) {
                if toks[j].tt == Tt::Ident && toks[j - 1].tt == Tt::As && ffi::typ_zeichen(&wert(&toks[j])).is_some() {
                    aus.insert(j);
                }
                j += 1;
            }
            i = j;
        }
        i += 1;
    }
    aus
}

/// Neu einruecken -- nur auf ausdrueckliche Anforderung (`--einruecken`).
///
/// **Warum nicht von Haus aus:** der Formatierer kennt nur die Bloecke der
/// SPRACHE. Eine von Hand eingerueckte Gruppe, die die Sprache nicht kennt --
/// der Inhalt zwischen `RENDERTARGET_BEGIN` und `RENDERTARGET_END`, ein unter
/// seinem Vorgaenger ausgerichteter Kommentar -- wird dabei flachgezogen.
/// Beides ist in `examples/` echt vorgekommen. Ein Werkzeug, das die
/// Gliederungsabsicht seines Nutzers ueberschreibt, darf das nicht
/// nebenbei tun.
fn neu_einruecken(zeilen: &[String], toks: &[lexer::Token], einheit: &str) -> Vec<String> {
    use lexer::Tt::*;
    // LOGISCHE Zeilen aus dem Token-Strom bauen: eine Zeile, die per `_`
    // weitergeht, hat kein NEWLINE dazwischen -- ihre Fortsetzung liegt also
    // im selben Buendel.
    //
    // Bewusst NICHT am Text entschieden ("endet auf `_`"): ein Bezeichner
    // darf auf `_` enden (`DIM my_var`), und dann waere die naechste Zeile
    // faelschlich eine Fortsetzung. Der Lexer kennt den Unterschied, weil er
    // `_` nur direkt vor dem Zeilenende als Fortsetzung liest.
    struct LZeile { erste: usize, letzte: usize, toks: Vec<lexer::Tt>, schnittstelle: bool }
    let mut logisch: Vec<LZeile> = Vec::new();
    let mut offen: Option<LZeile> = None;
    for (k, t) in toks.iter().enumerate() {
        match t.tt {
            Newline => {
                if let Some(mut z) = offen.take() { z.letzte = t.line.max(z.letzte); logisch.push(z); }
            }
            Eof => {}
            tt => match &mut offen {
                Some(z) => { z.letzte = t.line.max(z.letzte); z.toks.push(tt); }
                None => offen = Some(LZeile { erste: t.line, letzte: t.line, toks: vec![tt],
                                              schnittstelle: ist_interface_kopf(toks, k) }),
            },
        }
    }
    if let Some(z) = offen.take() { logisch.push(z); }
    let mut beginnt: std::collections::HashMap<usize, usize> = Default::default();
    for (i, z) in logisch.iter().enumerate() { beginnt.insert(z.erste, i); }

    let mut stapel: Vec<Block> = Vec::new();
    let mut raus: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < zeilen.len() {
        let nr = i + 1;                      // Zeilennummern sind 1-basiert
        let inhalt = zeilen[i].trim_end();
        let Some(&li) = beginnt.get(&nr) else {
            // Keine Anweisung hier: Leerzeile oder reiner Kommentar. Beide
            // bleiben, wie sie sind -- ein Kommentar steht oft mit Absicht,
            // wo er steht.
            raus.push(inhalt.to_string());
            i += 1;
            continue;
        };
        let z = &logisch[li];
        let erstes = z.toks.first().copied();

        // 1. Was schliesst diese Zeile, BEVOR sie selbst gesetzt wird?
        match erstes {
            Some(End) if z.toks.len() > 1 => {
                // Ein alleinstehendes END (Programmende) schliesst nichts.
                if z.toks.get(1) == Some(&Select) && stapel.last() == Some(&Block::Case) {
                    stapel.pop();
                }
                stapel.pop();
            }
            Some(Next) | Some(Wend) | Some(Until) => { stapel.pop(); }
            Some(Case) => { if stapel.last() == Some(&Block::Case) { stapel.pop(); } }
            _ => {}
        }

        // 2. ELSE/ELSEIF/CATCH/FINALLY gehoeren optisch zu ihrem Kopf, stehen
        //    also eine Ebene weiter links als der Rumpf.
        let ausruecken = matches!(erstes, Some(Else) | Some(Elseif) | Some(Catch) | Some(Finally));
        let tiefe = stapel.len().saturating_sub(if ausruecken { 1 } else { 0 });
        raus.push(format!("{}{}", einheit.repeat(tiefe), inhalt.trim()));

        // Fortsetzungszeilen unveraendert uebernehmen: wer seine Parameter
        // untereinander ausrichtet, hat sich etwas dabei gedacht.
        for k in (nr + 1)..=z.letzte.min(zeilen.len()) {
            raus.push(zeilen[k - 1].trim_end().to_string());
        }

        // 3. Was oeffnet diese Zeile? In einer Schnittstelle stehen nur
        //    Koepfe ohne END -- die oeffnen nichts.
        if z.schnittstelle { stapel.push(Block::Schnittstelle); }
        let in_schnittstelle = stapel.last() == Some(&Block::Schnittstelle);
        match erstes {
            Some(Sub) | Some(Function) | Some(Property) if in_schnittstelle => {}
            Some(Select) => stapel.push(Block::Select),
            Some(Case) => stapel.push(Block::Case),
            Some(For) | Some(While) | Some(Sub) | Some(Function) | Some(Class)
            | Some(Struct) | Some(Try) | Some(With) | Some(Repeat)
            | Some(Property) | Some(Operator) => stapel.push(Block::Andere),
            // ENUM gibt es in zwei Formen: als Block (mit END ENUM) und
            // einzeilig (`ENUM State = MENU, PLAYING`). Nur die erste oeffnet
            // etwas -- das `=` unterscheidet sie.
            Some(Enum) => {
                if !z.toks.contains(&Eq) { stapel.push(Block::Andere); }
            }
            Some(If) => {
                // Ein einzeiliges IF (`IF x THEN y = 1`) oeffnet nichts --
                // erkennbar daran, dass hinter dem THEN noch etwas steht.
                if let Some(p) = z.toks.iter().position(|t| *t == Then) {
                    if p + 1 >= z.toks.len() { stapel.push(Block::Andere); }
                }
            }
            _ => {}
        }
        i = z.letzte.max(nr);
    }
    raus
}

/// Eine Quelle formatieren.
///
/// `None` heisst: die Datei liess sich nicht lexen (Syntaxfehler). Dann wird
/// nichts geschrieben -- an kaputtem Code herumzuruecken hilft niemandem.
fn formatiere(quelle: &str, einruecken: bool, einheit: &str) -> Option<String> {
    let toks = lexer::Lexer::new(quelle).tokenize().ok()?;
    let mut zeilen = schluesselwoerter_gross(quelle, &toks);
    if einruecken {
        zeilen = neu_einruecken(&zeilen, &toks, einheit);
    }
    // Leerraum am Zeilenende faellt immer weg -- er ist unsichtbar und
    // taucht in jedem Diff auf.
    Some(zeilen.iter().map(|z| z.trim_end()).collect::<Vec<_>>().join("\n"))
}

/// `dhrt fmt [--pruefen] [--einruecken] [--schreibweise] <datei ...>`
///
/// `--schreibweise`: eigene Namen so schreiben, wie sie angelegt sind
/// (`schreibweise.rs`) -- nur, was in der Datei selbst angelegt ist.
fn fmt_main(dateien: &[String], nur_pruefen: bool, einruecken: bool, schreibweise: bool) -> ExitCode {
    if dateien.is_empty() {
        eprintln!("{} dhrt fmt {} <{}>", meldung::wort("Aufruf:", "Usage:"), meldung::wort("[--pruefen] [--einruecken] [--schreibweise]", "[--check] [--indent] [--spelling]"), meldung::wort("datei.dh ...", "file.dh ..."));
        return ExitCode::from(2);
    }
    let mut geaendert = 0usize;
    let mut fehler = 0usize;
    for d in dateien {
        let roh = match std::fs::read_to_string(d) {
            Ok(t) => t,
            Err(e) => { eprintln!("dhrt fmt: {}: {}", d, e); fehler += 1; continue; }
        };
        // Zeilenenden der Datei beibehalten: eine CRLF-Datei soll nicht
        // allein durch das Formatieren im Diff komplett neu erscheinen.
        let crlf = roh.contains("\r\n");
        let endet_mit_umbruch = roh.ends_with('\n');
        let Some(neu) = formatiere(&roh, einruecken, "    ") else {
            eprintln!("{}", meldung::t(&format!("dhrt fmt: {}: laesst sich nicht lesen (Syntaxfehler?) -- unveraendert gelassen", d)));
            fehler += 1;
            continue;
        };
        let mut neu = if schreibweise { schreibweise::angleichen(&neu) } else { neu };
        if endet_mit_umbruch { neu.push('\n'); }
        let neu = if crlf { neu.replace('\n', "\r\n") } else { neu };
        if neu == roh { continue; }
        geaendert += 1;
        if nur_pruefen {
            println!("wuerde sich aendern: {}", d);
        } else if let Err(e) = std::fs::write(d, &neu) {
            eprintln!("dhrt fmt: {}: {}", d, e);
            fehler += 1;
        } else {
            println!("gerichtet: {}", d);
        }
    }
    if fehler > 0 { return ExitCode::from(1); }   // Fehler bei der Arbeit (Bericht 3, G1)
    // `--pruefen` ist fuer eine Kette gedacht: "es gibt noch etwas zu tun"
    // muss sich am Rueckgabewert ablesen lassen.
    if nur_pruefen && geaendert > 0 { return ExitCode::from(1); }
    ExitCode::SUCCESS
}

/// Endung, an der ein Pruefprogramm erkannt wird.
///
/// Die Regel ist am Bestand abgelesen, nicht erfunden: `buecher/tippspiel/code/`
/// nennt seine vier Pruefprogramme seit jeher `*_pruefung.dh`. Eine zweite,
/// englische Schreibweise daneben waere nur eine Quelle fuer "warum laeuft
/// meine Datei nicht mit".
const PRUEF_ENDUNG: &str = "_pruefung.dh";

/// Verzeichnisse, in denen nicht gesucht wird.
///
/// `target` und `.venv` enthalten fremden Code in Mengen; ohne diese Liste
/// laeuft ein `dhrt test` im Projektwurzel-Verzeichnis minutenlang durch
/// Abhaengigkeiten.
const NICHT_SUCHEN: &[&str] = &["target", ".git", ".venv", "node_modules", "__pycache__"];

/// Pruefprogramme unterhalb von `wurzel` einsammeln (rekursiv, sortiert).
fn pruefdateien(wurzel: &std::path::Path, raus: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(wurzel) else { return };
    let mut eintraege: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    eintraege.sort();
    for p in eintraege {
        let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if p.is_dir() {
            if !NICHT_SUCHEN.contains(&name.as_str()) && !name.starts_with('.') {
                pruefdateien(&p, raus);
            }
        } else if name.ends_with(PRUEF_ENDUNG) || name.ends_with(SAMMLUNG_ENDUNG) {
            raus.push(p);
        }
    }
}

/// Endung einer Pruefsammlung: viele Faelle mit erwarteter Ausgabe in EINER
/// Datei (siehe `pruefsammlung.rs`).
const SAMMLUNG_ENDUNG: &str = ".dhtest";

/// Warum ein Bild fuer `--- bild` nicht zu lesen war: kein raylib im Bau
/// (dann ist der Fall uebersprungen, nicht falsch) oder die Datei selbst.
enum BildFehler {
    #[cfg_attr(feature = "graphics", allow(dead_code))]
    KeinGrafikBau,
    #[cfg_attr(not(feature = "graphics"), allow(dead_code))]
    Lesen(String),
}

/// Das Bild einer `--- bild`-Probe lesen -- ueber raylib, das PNG/BMP/TGA
/// ohne Fenster dekodiert. Ohne Grafik-Feature gibt es keinen Decoder, und
/// dort liefe ein SCREEN-Programm ohnehin nicht.
#[cfg(feature = "graphics")]
fn bild_laden(pfad: &std::path::Path) -> Result<pruefsammlung::Bild, BildFehler> {
    use raylib::prelude::*;
    if !pfad.exists() {
        return Err(BildFehler::Lesen("nicht geschrieben (kein Bildschirmfoto? IMAGE_SAVE nicht aufgerufen?)".into()));
    }
    // raylib meldet jedes geladene Bild als INFO auf stdout -- in der Bilanz
    // eines Testlaufs ist das Rauschen; ab WARNING wie das Fenster selbst.
    unsafe { raylib::ffi::SetTraceLogLevel(raylib::consts::TraceLogLevel::LOG_WARNING as i32); }
    let mut img = Image::load_image(&pfad.to_string_lossy()).map_err(|e| BildFehler::Lesen(format!("nicht lesbar: {}", e)))?;
    let (breite, hoehe) = (img.width.max(0) as u32, img.height.max(0) as u32);
    let mut pixel = Vec::with_capacity((breite * hoehe) as usize);
    for y in 0..hoehe as i32 {
        for x in 0..breite as i32 {
            let c = img.get_color(x, y);
            pixel.push([c.r, c.g, c.b]);
        }
    }
    Ok(pruefsammlung::Bild { breite, hoehe, pixel })
}

#[cfg(not(feature = "graphics"))]
fn bild_laden(_pfad: &std::path::Path) -> Result<pruefsammlung::Bild, BildFehler> {
    Err(BildFehler::KeinGrafikBau)
}

/// Eine Pruefsammlung laufen lassen: jeder Fall als eigener `dhrt run` in einem
/// eigenen Verzeichnis, die Faelle parallel. Liefert (ok, fehl, uebersprungen,
/// Meldungen der Fehlschlaege und Uebersprungenen).
/// Vorgabe fuer `dhrt test`: so viele Sekunden darf ein Fall hoechstens
/// brauchen (alle seine Laeufe zusammen). Gemessen (2026-10-11, voller Lauf
/// mit `--zeitgrenze 60`, acht Faeden): kein Fall des Repos braucht ueber
/// 60 s. Die Vorgabe laesst das Fuenffache fuer langsamere Rechner und faengt
/// trotzdem jeden Haenger.
const TEST_ZEITGRENZE: u64 = 300;

/// Ergebnis eines Laufs mit Zeitgrenze.
struct TestLauf { code: i32, out: String, err: String, abgelaufen: bool }

/// Einen Prozess laufen lassen, hoechstens bis `frist`. Laeuft er laenger,
/// wird er samt seinen Kindprozessen beendet (`abgelaufen`), und was er bis
/// dahin ausgegeben hat, kommt mit -- daran sieht man, wo er hing.
fn test_lauf(mut cmd: std::process::Command, eingabe: Option<&[u8]>, frist: Option<std::time::Instant>)
    -> Result<TestLauf, String>
{
    use std::io::{Read, Write};
    use std::sync::mpsc;
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    if eingabe.is_some() { cmd.stdin(std::process::Stdio::piped()); }
    let mut kind = cmd.spawn().map_err(|e| format!("Start fehlgeschlagen: {}", e))?;
    let pid = kind.id();
    // Beide Kanaele in eigenen Faeden leeren -- eine volle Leitung hielte
    // das Kind sonst an, und es liefe in die Zeitgrenze, ohne zu haengen.
    let leser = |quelle: Option<Box<dyn Read + Send>>| {
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        if let Some(mut q) = quelle {
            std::thread::spawn(move || { let mut v = Vec::new(); let _ = q.read_to_end(&mut v); let _ = tx.send(v); });
        } else { let _ = tx.send(Vec::new()); }
        rx
    };
    let rx_out = leser(kind.stdout.take().map(|o| Box::new(o) as Box<dyn Read + Send>));
    let rx_err = leser(kind.stderr.take().map(|e| Box::new(e) as Box<dyn Read + Send>));
    if let (Some(bytes), Some(mut stdin)) = (eingabe, kind.stdin.take()) {
        // Ganz hineinschreiben und schliessen -- ein Programm, das bis EOF
        // liest, wartete sonst ewig. Ein Kind, das frueher aufhoert zu lesen,
        // schliesst die Leitung (BrokenPipe); das ist kein Fehler des Falls.
        let bytes = bytes.to_vec();
        std::thread::spawn(move || { let _ = stdin.write_all(&bytes); });
    }
    let (tx_ende, rx_ende) = mpsc::channel();
    std::thread::spawn(move || { let _ = tx_ende.send(kind.wait()); });
    let status = match frist {
        None => rx_ende.recv().ok(),
        Some(f) => rx_ende.recv_timeout(f.saturating_duration_since(std::time::Instant::now())).ok(),
    };
    let abgelaufen = status.is_none();
    let code = match status {
        Some(Ok(s)) => s.code().unwrap_or(-1),
        Some(Err(e)) => return Err(format!("Lauf fehlgeschlagen: {}", e)),
        None => { prozessbaum_beenden(pid); let _ = rx_ende.recv_timeout(std::time::Duration::from_secs(10)); -1 }
    };
    // Haelt ein Enkel die Leitung noch offen, nicht ewig warten.
    let warten = std::time::Duration::from_secs(if abgelaufen { 5 } else { 60 });
    let out = String::from_utf8_lossy(&rx_out.recv_timeout(warten).unwrap_or_default()).into_owned();
    let err = String::from_utf8_lossy(&rx_err.recv_timeout(warten).unwrap_or_default()).into_owned();
    Ok(TestLauf { code, out, err, abgelaufen })
}

/// Ein Prozess und alle seine Nachkommen -- ein haengender Fall startet oft
/// selbst Programme (die IDE ihr Programm, ein Werkzeug einen Server).
fn prozessbaum_beenden(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
            .creation_flags(0x0800_0000)
            .status();
    }
    #[cfg(not(windows))]
    {
        // Ohne eigene Prozessgruppe (Strg+C auf `dhrt test` soll die Faelle
        // weiter treffen): erst die Kinder, dann der Prozess selbst.
        let _ = std::process::Command::new("pkill").args(["-KILL", "-P", &pid.to_string()])
            .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
            .status();
        let _ = std::process::Command::new("kill").args(["-KILL", &pid.to_string()])
            .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
            .status();
    }
}

/// Die Meldung fuer einen Fall, der seine Zeitgrenze ueberschritten hat --
/// mit den letzten Zeilen, die er ausgegeben hat.
fn zeitgrenze_meldung(sek: u64, was: &str, lauf: &TestLauf) -> String {
    let mut m = format!("Zeitgrenze von {} s ueberschritten ({}) -- abgebrochen", sek, was);
    let zeilen: Vec<&str> = lauf.out.lines().chain(lauf.err.lines()).map(str::trim).filter(|z| !z.is_empty()).collect();
    if !zeilen.is_empty() {
        let ab = zeilen.len().saturating_sub(3);
        m.push_str("; zuletzt: ");
        m.push_str(&zeilen[ab..].join(" | "));
    }
    m
}

/// Wie viele Faelle zugleich laufen, ueber alle Sammlungen zusammen.
fn test_plaetze() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8)
}

/// Der gemeinsame Vorrat an Plaetzen (`platz_nehmen`). Seit 2026.35 laufen
/// die Sammlungen ohne `--- seriell` nebeneinander; jede startet weiter bis zu
/// acht Faelle, aber erst ein freier Platz laesst einen Fall wirklich laufen.
struct Plaetze { frei: std::sync::Mutex<usize>, cv: std::sync::Condvar }

struct Platz;

impl Drop for Platz {
    fn drop(&mut self) {
        let p = plaetze();
        *p.frei.lock().unwrap() += 1;
        p.cv.notify_one();
    }
}

fn plaetze() -> &'static Plaetze {
    static P: std::sync::OnceLock<Plaetze> = std::sync::OnceLock::new();
    P.get_or_init(|| Plaetze { frei: std::sync::Mutex::new(test_plaetze()), cv: std::sync::Condvar::new() })
}

fn platz_nehmen() -> Platz {
    let p = plaetze();
    let mut frei = p.frei.lock().unwrap();
    while *frei == 0 { frei = p.cv.wait(frei).unwrap(); }
    *frei -= 1;
    Platz
}

/// Bilanz einer Sammlung: die Zeilen fuer die Ausgabe und (ok, fehl, ueber,
/// Fehler-Datei?). Als ein Block, damit Sammlungen, die nebeneinander laufen,
/// ihre Zeilen nicht ineinander schieben.
fn sammlung_bericht(name: &str, r: Result<(usize, usize, usize, Vec<String>), String>, dauer: f64)
    -> (String, usize, usize, usize, bool)
{
    match r {
        Ok((ok, fehl, ueber, meldungen)) => {
            // Der Rahmen in der Sprache der Laufzeit (Bericht 2, D7).
            let en = meldung::englisch();
            let zusatz = if ueber > 0 { format!(", {} {}", ueber, if en { "skipped" } else { "uebersprungen" }) } else { String::new() };
            let mut s = if fehl > 0 {
                if en { format!("  FAILED  {}  ({} of {} cases{}, {:.2}s)\n", name, fehl, ok + fehl + ueber, zusatz, dauer) }
                else { format!("  FEHLER  {}  ({} von {} Faellen{}, {:.2}s)\n", name, fehl, ok + fehl + ueber, zusatz, dauer) }
            } else if en {
                format!("  ok      {}  ({} cases{}, {:.2}s)\n", name, ok + ueber, zusatz, dauer)
            } else {
                format!("  ok      {}  ({} Faelle{}, {:.2}s)\n", name, ok + ueber, zusatz, dauer)
            };
            for m in meldungen { s.push_str(&format!("          {}\n", m)); }
            (s, ok, fehl, ueber, fehl > 0)
        }
        Err(e) => (format!("  {}  {}  ({})\n", meldung::wort("FEHLER", "FAILED"), name, meldung::t(&e)), 0, 0, 0, true),
    }
}

fn sammlung_laufen(exe: &std::path::Path, pfad: &std::path::Path, filter: Option<&str>, genau: bool,
                   grenze_vorgabe: Option<u64>)
    -> Result<(usize, usize, usize, Vec<String>), String>
{
    use std::sync::{Arc, Mutex};
    let text = std::fs::read_to_string(pfad).map_err(|e| format!("nicht lesbar: {}", e))?;
    let sammlung = pruefsammlung::sammlung_parsen(&text)?;
    let seriell = sammlung.seriell;
    let grenze_sammlung = sammlung.zeitgrenze;
    let faelle: Vec<pruefsammlung::Fall> = sammlung.faelle
        .into_iter()
        .filter(|f| filter.map_or(true, |t| if genau { f.name == t } else { f.name.contains(t) }))
        .collect();
    if faelle.is_empty() { return Ok((0, 0, 0, Vec::new())); }
    let ohne_grafik = crate::umgebung::schalter("DHRT_NO_GRAPHICS");
    let stamm = pfad.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "sammlung".into());
    // Ordner der Sammlung, absolut: `--- programm` ist relativ dazu, und
    // `{sammlung}` meint ihn -- der Fall laeuft in einem ANDEREN Ordner.
    let sammlung_dir = {
        let eltern = pfad.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        if eltern.is_absolute() { eltern } else {
            std::env::current_dir().map(|c| c.join(&eltern)).unwrap_or(eltern)
        }
    };
    // Die laufende Nummer trennt die Sammlungen eines Laufs: zwei gleichen
    // Namens in verschiedenen Ordnern (`handles.dhtest` gibt es hier zweimal)
    // laufen nebeneinander und teilten sich sonst fall_0, fall_1 ... Der Name
    // ist nur noch fuers Auge -- gekuerzt, damit der Pfad unter Windows kurz
    // bleibt (MAX_PATH).
    static SAMMLUNG_NR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nr = SAMMLUNG_NR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stamm: String = stamm.chars().take(24).collect();
    let wurzel = std::env::temp_dir().join(format!("dhrt_test_{}_{}_{}", std::process::id(), nr, stamm));
    let _ = std::fs::create_dir_all(&wurzel);
    let faelle = Arc::new(faelle);
    let naechster = Arc::new(Mutex::new(0usize));
    let ergebnisse: Arc<Mutex<Vec<Option<pruefsammlung::Ergebnis>>>> =
        Arc::new(Mutex::new(vec![None; faelle.len()]));
    // `--- seriell` im Kopf: die Faelle teilen sich etwas, das es nur einmal
    // gibt (Zwischenablage, fester Port, Soundkarte) -- dann einer nach dem anderen.
    let faeden = if seriell { 1 } else { test_plaetze().min(faelle.len()) };
    let mut griffe = Vec::new();
    for _ in 0..faeden {
        let (faelle, naechster, ergebnisse) = (faelle.clone(), naechster.clone(), ergebnisse.clone());
        let (exe, wurzel, sammlung_dir) = (exe.to_path_buf(), wurzel.clone(), sammlung_dir.clone());
        griffe.push(std::thread::spawn(move || loop {
            let i = { let mut n = naechster.lock().unwrap(); let i = *n; *n += 1; i };
            if i >= faelle.len() { break; }
            let f = &faelle[i];
            let dir = wurzel.join(format!("fall_{}", i));
            let _ = std::fs::create_dir_all(&dir);
            // Ein Platz aus dem gemeinsamen Vorrat (`test_plaetze`): Sammlungen
            // laufen nebeneinander, zusammen aber nie mehr Faelle als Plaetze.
            let _platz = platz_nehmen();
            // Die Zeitgrenze gilt dem ganzen Fall, ab jetzt: Fall > Sammlung >
            // Vorgabe des Laeufers (`--zeitgrenze 0` schaltet sie ab). Erst
            // HINTER dem Platz: das Warten zaehlte sonst mit, und in einem
            // vollen Lauf fiel ab und zu ein gesunder Fall kurz nach dem Start.
            let grenze = f.zeitgrenze.or(grenze_sammlung).or(grenze_vorgabe);
            let frist = grenze.map(|s| std::time::Instant::now() + std::time::Duration::from_secs(s));
            let erg = (|| {
                if let Some(systeme) = &f.system {
                    if !pruefsammlung::system_passt(systeme) {
                        return Ok(pruefsammlung::Ergebnis::Uebersprungen(format!("nur unter {}", systeme.join("/"))));
                    }
                }
                // Ein vorhandenes Programm (`--- programm`) wird mit dem
                // Einschub nach `_programm/` kopiert -- ein Ordner mit `_`
                // vorn, den die Werkzeuge beim Durchsuchen des Projekts
                // uebergehen; der Fallordner selbst ist dann das "Projekt".
                // Mit Schraegstrichen: Windows versteht sie, und in einer
                // JSON-Beilage waere `C:\Programme` eine kaputte Escape-Folge.
                let (s_text, f_text) = (sammlung_dir.to_string_lossy().replace('\\', "/"), dir.to_string_lossy().replace('\\', "/"));
                let quelle_pfad = match &f.programm {
                    Some(p) => {
                        let orig = sammlung_dir.join(p);
                        let mut text = std::fs::read_to_string(&orig)
                            .map_err(|e| format!("--- programm {}: nicht lesbar ({})", p, e))?;
                        for s in &f.streichen { text = pruefsammlung::streichen_zeile(&text, s)?; }
                        for (alt, neu) in &f.ersetzungen {
                            text = pruefsammlung::ersetzen_einmal(&text, alt, &pruefsammlung::platzhalter(neu, &s_text, &f_text))?;
                        }
                        let mut neu = pruefsammlung::einschieben(&text, f.nach.as_deref(), &f.quelle)?;
                        for (marke, einschub) in &f.einschuebe {
                            neu = pruefsammlung::einschieben(&neu, Some(marke), einschub)?;
                        }
                        let pdir = dir.join("_programm");
                        let _ = std::fs::create_dir_all(&pdir);
                        let name = orig.file_name().map(|n| n.to_os_string()).unwrap_or_else(|| "programm.dh".into());
                        let ziel = pdir.join(name);
                        // Was das Programm per IMPORT einbindet, kommt mit, am
                        // selben Platz relativ zur Kopie -- auch das, was diese
                        // Dateien einbinden. Nur innerhalb des Fallordners;
                        // eine Beilage gleichen Namens wird danach geschrieben
                        // und gewinnt.
                        let mut offen: Vec<(std::path::PathBuf, std::path::PathBuf, String)> =
                            vec![(orig.parent().map(|p| p.to_path_buf()).unwrap_or_default(), pdir.clone(), neu.clone())];
                        let mut gesehen: std::collections::HashSet<std::path::PathBuf> = Default::default();
                        while let Some((von_dir, nach_dir, inhalt)) = offen.pop() {
                            for rel in pruefsammlung::importierte_dateien(&inhalt) {
                                let q = von_dir.join(&rel);
                                let z = nach_dir.join(&rel);
                                let Ok(qk) = std::fs::canonicalize(&q) else { continue };
                                if !gesehen.insert(qk) { continue; }
                                let Ok(t) = std::fs::read_to_string(&q) else { continue };
                                // ".." von Hand aufloesen: nichts ausserhalb des
                                // Fallordners anlegen, auch keinen Ordner.
                                let mut norm = std::path::PathBuf::new();
                                for k in z.components() {
                                    match k { std::path::Component::ParentDir => { norm.pop(); }
                                              std::path::Component::CurDir => {}
                                              k => norm.push(k) }
                                }
                                if !norm.starts_with(&dir) { continue; }
                                let z = norm;
                                if let Some(e) = z.parent() { let _ = std::fs::create_dir_all(e); }
                                std::fs::write(&z, &t).map_err(|e| e.to_string())?;
                                offen.push((q.parent().map(|p| p.to_path_buf()).unwrap_or_default(),
                                            z.parent().map(|p| p.to_path_buf()).unwrap_or_default(), t));
                            }
                        }
                        std::fs::write(&ziel, neu).map_err(|e| e.to_string())?;
                        ziel
                    }
                    None => {
                        std::fs::write(dir.join("fall.dh"), &f.quelle).map_err(|e| e.to_string())?;
                        dir.join("fall.dh")
                    }
                };
                for name in &f.verzeichnisse { let _ = std::fs::create_dir_all(dir.join(name)); }
                for (name, inhalt) in &f.dateien {
                    let ziel = dir.join(name);
                    if let Some(eltern) = ziel.parent() { let _ = std::fs::create_dir_all(eltern); }
                    // Platzhalter auch in Text-Beilagen -- eine Datei, die auf
                    // ein Bild im Projekt zeigt, braucht einen absoluten Pfad.
                    let inhalt: std::borrow::Cow<[u8]> = match std::str::from_utf8(inhalt) {
                        Ok(t) if t.contains("{sammlung}") || t.contains("{fall}") =>
                            std::borrow::Cow::Owned(pruefsammlung::platzhalter(t, &s_text, &f_text).into_bytes()),
                        _ => std::borrow::Cow::Borrowed(inhalt),
                    };
                    std::fs::write(&ziel, &inhalt).map_err(|e| e.to_string())?;
                }
                // `--- bild` ohne Namen: das Bildschirmfoto nach dem Lauf. Der
                // Laeufer nennt die Datei selbst; die Bildzahl darf die Umgebung
                // des Falls ueberschreiben (unten), sonst zwei Bilder -- das
                // erste liegt bei doppelter Pufferung noch nicht im Bild.
                let bild_pfad = f.bild.as_ref().map(|b| match &b.datei {
                    Some(name) => dir.join(name),
                    None => dir.join("bild.png"),
                });
                // Ein Lauf des Programms im Ordner `cwd` mit diesen Argumenten und
                // der Umgebung des Falls. Der Hauptlauf und jedes `--- nochmal`
                // gehen hierueber -- sie unterscheiden sich NUR in Ordner und
                // Argumenten, sonst liefe der zweite Lauf mit anderer Bildzahl.
                let befehl = |cwd: &std::path::Path, argumente: &[String]| {
                    let mut cmd = std::process::Command::new(&exe);
                    cmd.arg("run").arg(&quelle_pfad);
                    // Der Fallordner ist der Ort des Aufrufers (DHRT_START_DIR) --
                    // ein Werkzeug, das ein Projekt oeffnet, sieht dann ihn.
                    cmd.current_dir(cwd);
                    if !argumente.is_empty() {
                        cmd.arg("--").args(argumente.iter().map(|a| pruefsammlung::platzhalter(a, &s_text, &f_text)));
                    }
                    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
                        // Ein Fall ist ein Programm fuer sich: was die Umgebung des
                        // Laeufers an Bildzahl oder Foto vorgibt, gilt nicht fuer ihn.
                        .env_remove("DHRT_FRAMES").env_remove("DHRT_SCREENSHOT")
                        .env_remove("DHRT_CONTACT").env_remove("DHRT_CONTACT_MAX")
                        .env_remove("DHRT_CONTACT_COLS").env_remove("DHRT_CONTACT_EVERY")
                        // Die Erwartungen stehen deutsch da -- weder eine
                        // englische IDE, aus der die Pruefung startet, noch ein
                        // englisches System (CI-Laeufer) darf sie kippen: ohne
                        // DHRT_LANG spricht die Laufzeit die Systemsprache, also
                        // wird ein deutsches System gespielt. DHRT_LANG selbst
                        // bleibt frei, damit eine Englisch eingestellte IDE im
                        // Fall es setzen kann. Ein Fall, der Englisch will, sagt
                        // es in `--- umgebung`.
                        .env_remove("DHRT_LANG").env("DHRT_SYSTEM_LANG", "de").envs(crate::preprocess::bibliothek_ausblenden())
                        // Fenster ohne echte Tastatur/Maus (stillfenster.rs): wer
                        // waehrend des Laufs tippt, schreibt sonst in einen Fall.
                        .env("DHRT_NO_INPUT", "1")
                        // Eine Zwischenablage je Prozess (graphics.rs
                        // private_ablage): Faelle, die ueber Strg+V tippen,
                        // laufen sonst nur nacheinander.
                        .env("DHRT_CLIPBOARD", "privat");
                    if let Some(b) = &f.bild {
                        if b.datei.is_none() {
                            cmd.env("DHRT_SCREENSHOT", dir.join("bild.png"));
                            cmd.env("DHRT_FRAMES", "2");
                        }
                    }
                    for (k, v) in &f.umgebung { cmd.env(k, pruefsammlung::platzhalter(v, &s_text, &f_text)); }
                    cmd
                };
                // Ein Hilfsprogramm in Drachenhauch (`--- vorher`, `--- zwischen`,
                // `--- nachher`): im Fallordner, OHNE die Umgebung des Falls.
                // Laeuft er in die Zeitgrenze, ist das Err mit der fertigen Meldung.
                let hilfslauf = |name: &str, quelle: &str| -> Result<(i32, String, String), String> {
                    std::fs::write(dir.join(name), quelle).map_err(|e| e.to_string())?;
                    let mut cmd = std::process::Command::new(&exe);
                    cmd.arg("run").arg(dir.join(name))
                        .current_dir(&dir)
                        .stdin(std::process::Stdio::null())
                        .env_remove("DHRT_FRAMES").env_remove("DHRT_SCREENSHOT")
                        .env_remove("DHRT_LANG").env("DHRT_SYSTEM_LANG", "de").envs(crate::preprocess::bibliothek_ausblenden()).env("DHRT_NO_INPUT", "1")
                        .env("DHRT_CLIPBOARD", "privat");
                    let l = test_lauf(cmd, None, frist).map_err(|e| format!("{}: {}", name, e))?;
                    if l.abgelaufen {
                        return Err(zeitgrenze_meldung(grenze.unwrap_or(0), &format!("--- {}", name.trim_end_matches(".dh")), &l));
                    }
                    Ok((l.code, l.out, l.err))
                };
                // Ein Zwischenlauf muss nur sauber enden; ein fehlendes Fenster
                // heisst weiter "uebersprungen", nicht "falsch".
                let nur_lauf = pruefsammlung::Fall { name: f.name.clone(), ..Default::default() };
                if let Some(vq) = &f.vorher {
                    let (c, o, e) = hilfslauf("vorher.dh", vq)?;
                    match pruefsammlung::bewerten(&nur_lauf, c, &o, &e, ohne_grafik) {
                        pruefsammlung::Ergebnis::Ok => {}
                        pruefsammlung::Ergebnis::Fehl(m) => return Ok(pruefsammlung::Ergebnis::Fehl(format!("--- vorher: {}", m))),
                        andere => return Ok(andere),
                    }
                }
                let mut cmd = befehl(&dir, &f.argumente);
                if f.eingabe.is_none() { cmd.stdin(std::process::Stdio::null()); }
                let l = test_lauf(cmd, f.eingabe.as_deref(), frist)?;
                if l.abgelaufen {
                    return Ok(pruefsammlung::Ergebnis::Fehl(zeitgrenze_meldung(grenze.unwrap_or(0), "Hauptlauf", &l)));
                }
                let (mut code, mut out, mut err) = (l.code, l.out, l.err);
                // Mit Schritten oder `--- nachher` muss der Hauptlauf nur sauber
                // enden (fehlendes Fenster = uebersprungen); die Erwartungen
                // gelten dem letzten Lauf bzw. dem Leseprogramm.
                if f.nachher.is_some() || !f.schritte.is_empty() {
                    match pruefsammlung::bewerten(&nur_lauf, code, &out, &err, ohne_grafik) {
                        pruefsammlung::Ergebnis::Ok => {}
                        andere => return Ok(andere),
                    }
                    for (k, schritt) in f.schritte.iter().enumerate() {
                        let (c, o, e, was) = match schritt {
                            pruefsammlung::Schritt::Zwischen(q) => {
                                let (c, o, e) = hilfslauf(&format!("zwischen_{}.dh", k + 1), q)?;
                                (c, o, e, "zwischen")
                            }
                            pruefsammlung::Schritt::Nochmal { ordner, argumente } => {
                                let cwd = match ordner { Some(o) => dir.join(o), None => dir.clone() };
                                let _ = std::fs::create_dir_all(&cwd);
                                let mut cmd = befehl(&cwd, argumente);
                                cmd.stdin(std::process::Stdio::null());
                                let l = test_lauf(cmd, None, frist).map_err(|e| format!("--- nochmal: {}", e))?;
                                if l.abgelaufen {
                                    return Ok(pruefsammlung::Ergebnis::Fehl(zeitgrenze_meldung(
                                        grenze.unwrap_or(0), &format!("--- nochmal, {}. Schritt", k + 1), &l)));
                                }
                                (l.code, l.out, l.err, "nochmal")
                            }
                        };
                        match pruefsammlung::bewerten(&nur_lauf, c, &o, &e, ohne_grafik) {
                            pruefsammlung::Ergebnis::Ok => {}
                            pruefsammlung::Ergebnis::Fehl(m) => return Ok(pruefsammlung::Ergebnis::Fehl(
                                format!("--- {} ({}. Schritt): {}", was, k + 1, m))),
                            andere => return Ok(andere),
                        }
                        if was == "nochmal" { code = c; out = o; err = e; }
                    }
                }
                let erg = match &f.nachher {
                    None => pruefsammlung::bewerten(f, code, &out, &err, ohne_grafik),
                    Some(nq) => {
                        let (c, o, e) = hilfslauf("nachher.dh", nq)?;
                        pruefsammlung::bewerten(f, c, &o, &e, ohne_grafik)
                    }
                };
                let erg = match (&erg, &f.bild, &bild_pfad) {
                    (pruefsammlung::Ergebnis::Ok, Some(bp), Some(pfad)) => match bild_laden(pfad) {
                        Ok(bild) => match pruefsammlung::bild_pruefen(bp, &bild) {
                            Ok(()) => pruefsammlung::Ergebnis::Ok,
                            Err(m) => pruefsammlung::Ergebnis::Fehl(m),
                        },
                        Err(BildFehler::KeinGrafikBau) => pruefsammlung::Ergebnis::Uebersprungen("Bildpruefung braucht den Grafik-Bau".into()),
                        Err(BildFehler::Lesen(m)) => pruefsammlung::Ergebnis::Fehl(format!("Bild '{}': {}", pfad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), m)),
                    },
                    _ => erg,
                };
                // `--- inhalt`/`--- ohne`: Dateien, die das Programm geschrieben hat.
                let erg = match erg {
                    pruefsammlung::Ergebnis::Ok => {
                        let mut e = pruefsammlung::Ergebnis::Ok;
                        for (name, zeilen, ohne) in &f.inhalte {
                            let r = match std::fs::read(dir.join(name)) {
                                Err(_) if *ohne => Ok(()),
                                Err(_) => Err(format!("Datei '{}' wurde nicht geschrieben", name)),
                                Ok(b) => pruefsammlung::inhalt_pruefen(name, &String::from_utf8_lossy(&b), zeilen, *ohne),
                            };
                            if let Err(m) = r { e = pruefsammlung::Ergebnis::Fehl(m); break; }
                        }
                        e
                    }
                    andere => andere,
                };
                // `--- ton datei.wav`: die WAV liest der Laeufer selbst (kein raylib noetig).
                Ok::<_, String>(match (&erg, &f.ton) {
                    (pruefsammlung::Ergebnis::Ok, Some(tp)) => match std::fs::read(dir.join(&tp.datei)) {
                        Err(_) => pruefsammlung::Ergebnis::Fehl(format!("Ton '{}': nicht geschrieben (AUDIO_SAVE_WAV nicht aufgerufen?)", tp.datei)),
                        Ok(bytes) => match pruefsammlung::wav_lesen(&bytes) {
                            Err(m) => pruefsammlung::Ergebnis::Fehl(format!("Ton '{}': {}", tp.datei, m)),
                            Ok(wav) => match pruefsammlung::ton_pruefen(tp, &wav) {
                                Ok(()) => pruefsammlung::Ergebnis::Ok,
                                Err(m) => pruefsammlung::Ergebnis::Fehl(format!("Ton '{}': {}", tp.datei, m)),
                            },
                        },
                    },
                    _ => erg,
                })
            })();
            let erg = erg.unwrap_or_else(pruefsammlung::Ergebnis::Fehl);
            let _ = std::fs::remove_dir_all(&dir);
            ergebnisse.lock().unwrap()[i] = Some(erg);
        }));
    }
    for g in griffe { let _ = g.join(); }
    let _ = std::fs::remove_dir_all(&wurzel);
    let (mut ok, mut fehl, mut ueber) = (0, 0, 0);
    let mut meldungen = Vec::new();
    let ergebnisse = ergebnisse.lock().unwrap();
    for (f, e) in faelle.iter().zip(ergebnisse.iter()) {
        match e {
            Some(pruefsammlung::Ergebnis::Ok) => ok += 1,
            Some(pruefsammlung::Ergebnis::Fehl(m)) => { fehl += 1; meldungen.push(format!("FEHL  Zeile {}: {}: {}", f.zeile, f.name, m)); }
            Some(pruefsammlung::Ergebnis::Uebersprungen(m)) => { ueber += 1; meldungen.push(format!("uebersprungen  Zeile {}: {}: {}", f.zeile, f.name, m)); }
            None => { fehl += 1; meldungen.push(format!("FEHL  Zeile {}: {}: nicht gelaufen", f.zeile, f.name)); }
        }
    }
    Ok((ok, fehl, ueber, meldungen))
}

/// `dhrt test [pfad ...]` -- die Pruefprogramme laufen lassen und Bilanz ziehen.
///
/// Die Bausteine dafuer gibt es seit WP E (`ASSERT`, `ASSERT_COLLECT`,
/// `ASSERT_REPORT`, Rueckgabewert). Was fehlte, war das Dach: ohne es schreibt
/// sich jedes Projekt seinen eigenen Laeufer -- so wie `buecher/tippspiel` sich
/// vor WP E sein eigenes `ASSERT` geschrieben hatte.
///
/// **Jede Datei laeuft als eigener Prozess.** Derselbe Grund wie bei
/// `TASK_START`: die Prozessgrenze ist die Zusage. Ein Pruefprogramm, das
/// abstuerzt, ein Fenster oeffnet oder Globals hinterlaesst, kann dem
/// naechsten nichts antun. ~12 ms je Start faellt bei einer Pruefung nicht
/// ins Gewicht.
///
/// **Die Standardeingabe des Kindes ist leer.** Ein Pruefprogramm mit einem
/// vergessenen `INPUT` wuerde sonst auf eine Eingabe warten, die nie kommt,
/// und der ganze Lauf haengt -- mit leerem stdin bekommt es sofort das Ende.
fn test_main(args: &[String]) -> ExitCode {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => { eprintln!("dhrt test: eigenen Pfad nicht gefunden: {}", e); return ExitCode::from(1); }
    };
    // `--filter text`: nur die Faelle einer Sammlung, deren Name den Text
    // enthaelt -- zum Nachstellen eines einzelnen Fehlschlags.
    let mut filter: Option<String> = None;
    // `--fall name`: genau der Fall dieses Namens (die IDE: "diesen Fall
    // ausfuehren" -- mit --filter liefe bei "geht" auch "geht nicht").
    let mut genau = false;
    // `--schnell`: Sammlungen mit `--- langsam` im Kopf auslassen (Fenster in
    // Echtzeit, Durchlaeufe ueber das ganze Repo) -- fuer die Rueckmeldung
    // waehrend der Arbeit. Die volle Pruefung laeuft in der CI.
    let mut schnell = false;
    // `--zeitgrenze N`: Sekunden je Fall, wo die Sammlung oder der Fall
    // nichts sagt (Vorgabe TEST_ZEITGRENZE); 0 schaltet die Vorgabe ab.
    let mut grenze: Option<u64> = Some(TEST_ZEITGRENZE);
    let mut pfade: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--filter" && i + 1 < args.len() { filter = Some(args[i + 1].clone()); i += 2; continue; }
        if crate::argument::schalter_ist(&args[i], "--fall") && i + 1 < args.len() { filter = Some(args[i + 1].clone()); genau = true; i += 2; continue; }
        if crate::argument::schalter_ist(&args[i], "--schnell") { schnell = true; i += 1; continue; }
        if crate::argument::schalter_ist(&args[i], "--zeitgrenze") && i + 1 < args.len() {
            match args[i + 1].parse::<u64>() {
                Ok(0) => grenze = None,
                Ok(n) => grenze = Some(n),
                Err(_) => { eprintln!("{}", crate::meldung::t(&format!("dhrt test: --zeitgrenze braucht ganze Sekunden (0 = ohne), nicht '{}'", args[i + 1]))); return ExitCode::from(2); }
            }
            i += 2; continue;
        }
        pfade.push(args[i].clone());
        i += 1;
    }
    let ziele: Vec<String> = if pfade.is_empty() { vec![".".to_string()] }
                             else { pfade.clone() };
    let mut dateien: Vec<std::path::PathBuf> = Vec::new();
    for z in &ziele {
        let p = std::path::Path::new(z);
        if p.is_dir() {
            pruefdateien(p, &mut dateien);
        } else if p.is_file() {
            // Eine ausdruecklich genannte Datei laeuft, auch wenn sie nicht
            // so heisst -- wer sie hinschreibt, meint sie.
            dateien.push(p.to_path_buf());
        } else {
            eprintln!("{}", crate::meldung::t(&format!("dhrt test: '{}' gibt es nicht", z)));
            // Eine Datei, die fehlt, ist ein Fehler bei der Arbeit wie bei
            // `dhrt run` (1); 2 heisst falscher Aufruf (Bericht 3, G1).
            return ExitCode::from(1);
        }
    }
    if dateien.is_empty() {
        eprintln!("dhrt test: keine Pruefprogramme gefunden (gesucht wird nach *{} und *{})",
                  PRUEF_ENDUNG, SAMMLUNG_ENDUNG);
        // Kein Fehler-Rueckgabewert: "nichts zu tun" ist kein Fehlschlag,
        // sonst faellt eine Kette ueber ein noch leeres Projekt.
        return ExitCode::SUCCESS;
    }
    let start = std::time::Instant::now();
    let mut fehler = 0usize;
    let mut ausgelassen: Vec<String> = Vec::new();
    let (mut faelle_ok, mut faelle_fehl, mut faelle_ueber) = (0usize, 0usize, 0usize);
    // Sammlungen ohne `--- seriell` laufen nebeneinander und teilen sich die
    // Plaetze (`platz_nehmen`); wer seriell ist, teilt sich etwas, das es nur
    // einmal gibt (Port, Fenster im Vordergrund, echte Zwischenablage), und
    // laeuft danach allein. Bis 2026.34 lief eine Sammlung nach der anderen --
    // die 100 seriellen hielten den vollen Lauf auf ueber 38 Minuten.
    let mut parallel: Vec<std::path::PathBuf> = Vec::new();
    let mut danach: Vec<std::path::PathBuf> = Vec::new();
    for d in &dateien {
        let name = d.display().to_string();
        if !name.ends_with(SAMMLUNG_ENDUNG) { danach.push(d.clone()); continue; }
        let kopf = std::fs::read_to_string(d).ok().and_then(|t| pruefsammlung::sammlung_parsen(&t).ok());
        if schnell && kopf.as_ref().map_or(false, |s| s.langsam) {
            ausgelassen.push(name);
            continue;
        }
        if kopf.as_ref().map_or(false, |s| s.seriell) { danach.push(d.clone()); } else { parallel.push(d.clone()); }
    }
    {
        use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};
        let naechste = AtomicUsize::new(0);
        let stand = Mutex::new((0usize, 0usize, 0usize, 0usize));
        let (exe, filter, parallel) = (&exe, &filter, &parallel);
        std::thread::scope(|s| {
            for _ in 0..test_plaetze().min(parallel.len()) {
                s.spawn(|| loop {
                    let i = naechste.fetch_add(1, Ordering::SeqCst);
                    let Some(d) = parallel.get(i) else { break };
                    let t0 = std::time::Instant::now();
                    let r = sammlung_laufen(exe, d, filter.as_deref(), genau, grenze);
                    let (text, ok, fehl, ueber, f) = sammlung_bericht(&d.display().to_string(), r, t0.elapsed().as_secs_f64());
                    let mut st = stand.lock().unwrap();
                    print!("{}", text);
                    let _ = std::io::stdout().flush();
                    st.0 += ok; st.1 += fehl; st.2 += ueber; if f { st.3 += 1; }
                });
            }
        });
        let st = stand.into_inner().unwrap();
        faelle_ok += st.0; faelle_fehl += st.1; faelle_ueber += st.2; fehler += st.3;
    }
    for d in &danach {
        let t0 = std::time::Instant::now();
        let name = d.display().to_string();
        if name.ends_with(SAMMLUNG_ENDUNG) {
            let r = sammlung_laufen(&exe, d, filter.as_deref(), genau, grenze);
            let (text, ok, fehl, ueber, f) = sammlung_bericht(&name, r, t0.elapsed().as_secs_f64());
            print!("{}", text);
            let _ = std::io::stdout().flush();
            faelle_ok += ok; faelle_fehl += fehl; faelle_ueber += ueber;
            if f { fehler += 1; }
            continue;
        }
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg("run").arg(d)
            .stdin(std::process::Stdio::null())
            .env_remove("DHRT_LANG").env("DHRT_SYSTEM_LANG", "de").envs(crate::preprocess::bibliothek_ausblenden()).env("DHRT_NO_INPUT", "1")
            .env("DHRT_CLIPBOARD", "privat");
        let r = test_lauf(cmd, None, grenze.map(|s| t0 + std::time::Duration::from_secs(s)));
        let dauer = t0.elapsed().as_secs_f64();
        let name = d.display().to_string();
        match r {
            Ok(l) if l.abgelaufen => {
                fehler += 1;
                println!("  {}  {}  ({}, {:.2}s)", meldung::wort("FEHLER", "FAILED"), name, meldung::t(&zeitgrenze_meldung(grenze.unwrap_or(0), "Pruefprogramm", &l)), dauer);
            }
            Ok(l) if l.code == 0 => {
                println!("  ok      {}  ({:.2}s)", name, dauer);
            }
            Ok(l) => {
                fehler += 1;
                println!("  {}  {}  ({} {}, {:.2}s)", meldung::wort("FEHLER", "FAILED"), name, meldung::wort("Rueckgabewert", "return value"), l.code, dauer);
                // Beide Kanaele zeigen: die Bilanz einer Pruefung geht nach
                // stdout, die einzelnen Fehlschlaege nach stderr (WP E).
                for text in [&l.out, &l.err] {
                    for zeile in text.lines() {
                        println!("          {}", zeile);
                    }
                }
            }
            Err(e) => {
                fehler += 1;
                println!("  {}  {}  ({})", meldung::wort("FEHLER", "FAILED"), name, meldung::t(&e));
            }
        }
    }
    let faelle = faelle_ok + faelle_fehl + faelle_ueber;
    // Ausgelassenes nennen, statt es still verschwinden zu lassen -- wer die
    // Bilanz liest, soll sehen, dass nicht alles gelaufen ist.
    let gelaufen = dateien.len() - ausgelassen.len();
    if !ausgelassen.is_empty() {
        println!("\n--schnell: {} {}:", ausgelassen.len(),
                 meldung::wort("langsame Sammlung(en) ausgelassen (die volle Pruefung laeuft in der CI)",
                               "slow collection(s) left out (the full check runs in the CI)"));
        for a in &ausgelassen { println!("  {} {}", meldung::wort("langsam", "slow"), a); }
    }
    if faelle > 0 {
        // Die Bilanz in der Sprache der Laufzeit (Bericht 2, D7); die
        // Einzelheiten eines Fehlschlags bleiben woertlich -- sie zeigen
        // erwartete und erhaltene Ausgaben.
        if meldung::englisch() {
            println!("\n{} file(s), {} ok, {} failed; {} cases, {} ok, {} failed, {} skipped  ({:.2}s)",
                     gelaufen, gelaufen - fehler, fehler,
                     faelle, faelle_ok, faelle_fehl, faelle_ueber, start.elapsed().as_secs_f64());
        } else {
            println!("\n{} Datei(en), {} ok, {} mit Fehlern; {} Faelle, {} ok, {} fehl, {} uebersprungen  ({:.2}s)",
                     gelaufen, gelaufen - fehler, fehler,
                     faelle, faelle_ok, faelle_fehl, faelle_ueber, start.elapsed().as_secs_f64());
        }
    } else if meldung::englisch() {
        println!("\n{} file(s), {} ok, {} failed  ({:.2}s)",
                 gelaufen, gelaufen - fehler, fehler, start.elapsed().as_secs_f64());
    } else {
        println!("\n{} Datei(en), {} ok, {} mit Fehlern  ({:.2}s)",
                 gelaufen, gelaufen - fehler, fehler, start.elapsed().as_secs_f64());
    }
    if fehler > 0 { ExitCode::from(1) } else { ExitCode::SUCCESS }
}

/// `dhrt --tokens <datei.dh>` -- lext die Quelldatei und gibt pro Token eine
/// JSON-Zeile `[TYP, wert, zeile]` aus (fuer Lexer-Parity gegen Python).
fn tokens_main(path: &str) -> ExitCode {
    let source = match quelle_lesen(path, path) {
        Ok(t) => t,
        Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
    };
    match lexer::dump_tokens_json(&source) {
        Ok(dump) => {
            let stdout = std::io::stdout();
            let mut h = stdout.lock();
            let _ = h.write_all(dump.as_bytes());
            let _ = h.flush();
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{} {}:{}: {}", meldung::wort("Lexer-Fehler", "Lexer error"), e.line, e.col, meldung::t(&e.msg));
            ExitCode::from(2)
        }
    }
}

/// `dhrt --ast <datei.dh>` -- lext + parst und gibt den AST als JSON aus
/// (Parser-Parity gegen Python).
fn ast_main(path: &str) -> ExitCode {
    let source = match quelle_lesen(path, path) {
        Ok(t) => t,
        Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
    };
    match parser::dump_ast_json(&source) {
        Ok(json) => {
            let stdout = std::io::stdout();
            let mut h = stdout.lock();
            let _ = h.write_all(json.as_bytes());
            let _ = h.write_all(b"\n");
            let _ = h.flush();
            ExitCode::SUCCESS
        }
        Err(e) => { eprintln!("{}", e); ExitCode::from(2) }
    }
}

/// `dhrt --preprocess <datei.dh>` -- expandiert IMPORTs und gibt die gemergte
/// Quelle auf stdout aus (Merge-Parity gegen preprocess.process(), Stufe 4).
fn preprocess_main(path: &str) -> ExitCode {
    let source = match quelle_lesen(path, path) {
        Ok(t) => t,
        Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
    };
    let base = std::path::Path::new(path).parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    match preprocess::process(&source, &base) {
        Ok((merged, _mods, _herkunft, _ns)) => {
            let stdout = std::io::stdout();
            let mut h = stdout.lock();
            let _ = h.write_all(merged.as_bytes());
            let _ = h.flush();
            ExitCode::SUCCESS
        }
        Err(e) => { eprintln!("Preprocess {}: {}", e.line, e.msg); ExitCode::from(2) }
    }
}

/// Volle Front-End-Kette in Rust: Preprocess (IMPORT) -> Lexer -> Parser ->
/// Compiler. `base` = Verzeichnis fuer relative IMPORT-Pfade. Liefert das
/// `.dhc`-JSON oder einen Exit-Code (Fehler bereits auf stderr gemeldet).
/// Geteilt von `run` und `--export`.
fn compile_source(raw_source: &str, base: &std::path::Path, label: &str) -> Result<serde_json::Value, ExitCode> {
    compile_source_mit(raw_source, base, label, compiler::compile_to_dhc)
}

/// Wie `compile_source`, aber gleich das Programm fuer die VM (ohne JSON-Umweg).
fn compile_source_programm(raw_source: &str, base: &std::path::Path, label: &str) -> Result<model::Program, ExitCode> {
    let mut prog = compile_source_mit(raw_source, base, label, compiler::compile_to_program)?;
    // Die Schreibweisen fuer die Meldungen eigener Funktionen (D3).
    prog.schreibweisen = crate::debugger::variablen_namen(raw_source);
    Ok(prog)
}

/// Der letzte Schritt einer Uebersetzung: ins .dhc-JSON oder direkt ins Programm.
type Uebersetzer<T> = fn(&ast::Node, &std::collections::HashSet<String>, &[(String, String)],
                         &std::collections::HashSet<String>, &[preprocess::Herkunft], &str)
                         -> Result<(T, Vec<(u32, String)>), (u32, String)>;

fn compile_source_mit<T>(raw_source: &str, base: &std::path::Path, label: &str,
                         uebersetze: Uebersetzer<T>) -> Result<T, ExitCode> {
    // Fehler-Format `<label>:<zeile>: <msg>` -- so erkennt der Editor (Pattern
    // `(\S+\.dh):(\d+)`) die Zeile und macht sie klickbar (wie bei Laufzeitfehlern).
    let (source, imports, herkunft, namensraeume) = match preprocess::process(raw_source, base) {
        Ok(r) => r,
        Err(e) => { eprintln!("{}:{}: {}: {}", label, e.line, meldung::wort("Preprocess-Fehler", "Preprocess error"), meldung::t(&e.msg)); return Err(ExitCode::from(2)); }
    };
    // WP I.4: alle Meldungen der Uebersetzungs-Phasen zeigen auf die Datei und
    // Zeile, die der Nutzer VOR SICH HAT -- nicht auf die gemergte Quelle.
    // Ohne IMPORT ist beides dasselbe, mit IMPORT war es bisher irrefuehrend.
    let wo = |zeile: u32| preprocess::stelle(&herkunft, zeile, label);
    preprocess::lauf_merken(&herkunft, label);
    let (ext_types, aliases, module) = preprocess::compile_env(&imports);
    // E1: Hardware-Module (serial/usb/bt/wifi) sind zwar importierbar, fehlen aber
    // im Default-Build. Frueh (beim IMPORT) warnen statt erst beim ersten Aufruf --
    // die Meldung ist nicht fatal, der Lauf geht weiter (der eigentliche Aufruf
    // wirft dann wie gehabt, falls das Modul wirklich genutzt wird).
    for m in preprocess::missing_hardware_modules(&imports) {
        eprintln!("{}: {}: {}", label, meldung::wort("Warnung", "Warning"), meldung::t(&preprocess::hardware_missing_msg(m)));
    }
    let toks = match lexer::Lexer::new(&source).tokenize() {
        Ok(t) => t,
        Err(e) => { eprintln!("{}: {} ({}): {}", wo(e.line as u32), meldung::wort("Lexer-Fehler", "Lexer error"), e.col, meldung::t(&e.msg)); return Err(ExitCode::from(2)); }
    };
    let mut p = parser::Parser::new(toks);
    let mut ast = match p.parse() {
        Ok(a) => a,
        Err(e) => { eprintln!("{}: {} ({}): {}", wo(e.line as u32), meldung::wort("Parse-Fehler", "Parse error"), e.col, meldung::t(&e.msg)); return Err(ExitCode::from(2)); }
    };
    // WP I.1: `IMPORT "x.dh" AS x` -- Top-Level-Namen der Datei bekommen ein
    // Praefix, `x.Name` an der Aufrufstelle wird darauf abgebildet. Ohne ein
    // solches IMPORT kehrt der Durchgang sofort zurueck.
    if let Err((zeile, msg)) = namensraum::anwenden(&mut ast, &herkunft, &namensraeume, p.private_namen()) {
        eprintln!("{}: {}: {}", wo(zeile), meldung::wort("Namensraum-Fehler", "Namespace error"), meldung::t(&msg));
        return Err(ExitCode::from(3));
    }
    match uebersetze(&ast, &ext_types, &aliases, &module, &herkunft, label) {
        Ok((j, mut warns)) => {
            // Dazu die des Parsers (Vorrang von BAND & Co.), hinter denen des
            // Compilers -- deren Reihenfolge bleibt, wie sie ist.
            warns.extend(p.warnungen().iter().cloned());
            let warns = lsp::verdeckung_filtern_in_raeumen(warns, &source,
                &preprocess::raeume_je_zeile(&herkunft, &namensraeume));
            // Nicht-fatale Compile-Warnungen (z.B. unbekanntes Builtin) vor dem
            // Lauf auf stderr -- der Lauf geht weiter, schlaegt aber spaeter ggf.
            // beim Aufruf fehl.
            for (line, msg) in warns {
                eprintln!("{}: {}: {}", wo(line), meldung::wort("Warnung", "Warning"), meldung::t(&namensraum::lesbar_text(&msg)));
            }
            Ok(j)
        }
        Err((line, msg)) => {
            let namen = crate::debugger::variablen_namen(&source);
            let msg = meldung::t(&crate::vm::namen_einsetzen(&namensraum::lesbar_text(&msg), &namen));
            let art = meldung::wort("Compile-Fehler", "Compile error");
            if line > 0 { eprintln!("{}: {}: {}", wo(line), art, msg); }
            else { eprintln!("{}: {}: {}", label, art, msg); }
            Err(ExitCode::from(3))
        }
    }
}

/// `dhrt profile <datei.dh>` -- fuehrt das Programm instrumentiert aus und gibt
/// einen JSON-Blob `{total_time, output, lines:[{line,count,time}], stopped}` auf
/// stdout aus. Programm-Output landet im `output`-Feld (kein stdout-Konflikt);
/// Laufzeitfehler kommen als `error`/`error_line` mit ins JSON. Exit 0 (der Editor
/// parst das JSON). chdir ins Datei-Verzeichnis wie `run`.
///
/// `stoppable`: ein Hintergrund-Thread liest stdin; sobald eine Zeile kommt (der
/// Editor schreibt `"stop"`) oder die Pipe EOF erreicht, wird das Programm beim
/// naechsten Zeilenwechsel sauber abgebrochen und die bis dahin gesammelten
/// Profile-Daten trotzdem ausgegeben (`stopped:true`). Damit lassen sich
/// Endlos-Loops (Grafik-Render-Loop, `WHILE TRUE`) profilieren, ohne dass ein
/// harter Prozess-Kill die Auswertung verschluckt.
/// Ins Verzeichnis der Quelle wechseln (relative Asset- und IMPORT-Pfade)
/// -- und vorher das Verzeichnis des AUFRUFERS als `DHRT_START_DIR`
/// hinterlegen: nach dem Wechsel kann kein Programm es mehr erfragen, und
/// ein Werkzeug wie die IDE (`ide/ide.dh -- spiel.dh`) meint mit einem
/// relativen Namen den Ort, an dem der Nutzer steht, nicht den der IDE.
fn ins_quellverzeichnis_exe() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() { ins_quellverzeichnis(dir); }
    }
}

fn ins_quellverzeichnis(base: &std::path::Path) {
    if let Ok(hier) = std::env::current_dir() {
        std::env::set_var("DHRT_START_DIR", hier);
    }
    let _ = std::env::set_current_dir(base);
}

fn profile_main(path: &str, stoppable: bool) -> ExitCode {
    let abs = std::fs::canonicalize(path).map(strip_extended_prefix).unwrap_or_else(|_| std::path::PathBuf::from(path));
    let base = abs.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let label = abs.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    let raw_source = match quelle_lesen(&abs, path) {
        Ok(t) => t,
        Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
    };
    ins_quellverzeichnis(&base);
    let json = match compile_source(&raw_source, &base, &label) {
        Ok(j) => j,
        Err(code) => return code,
    };
    let prog = match model::load_program(&json) {
        Ok(p) => p,
        Err(e) => { eprintln!("Lade-Fehler: {}", e); return ExitCode::from(1); }
    };
    let mut machine = vm::Vm::new(&prog);
    machine.enable_profiler();
    if stoppable {
        // Stop-Signal: Hintergrund-Thread blockiert auf stdin; die erste Zeile
        // (Editor schreibt "stop") oder EOF setzt das Flag -> sauberer Abbruch.
        // Detached -- bei Programm-Ende beendet der Prozess-Exit den Thread.
        use std::io::BufRead;
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = flag.clone();
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = std::io::stdin().lock().read_line(&mut line);
            reader.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        machine.set_stop_flag(flag);
    }
    let run_res = machine.run();
    let stopped = matches!(&run_res, Err(e) if machine.was_stopped(e));
    // WP A: `EXIT(code)` ist kein Fehler -- sonst zeigte das Profiler-Panel bei
    // jedem Programm, das sich selbst beendet, eine rote Meldung. Vor den
    // take_*-Aufrufen lesen.
    let selbst_beendet = machine.exit_code().is_some();
    let (total, lines) = machine.take_profile();
    let err_line = machine.error_line();
    let output = machine.take_output();
    // Wie der Debugger: Zeilen der DATEI samt `file` -- bis 2026-09-27 zaehlte
    // der Profiler die gemergte Quelle, nach einem IMPORT stand jede Zeile
    // der Hauptdatei um die Laenge der importierten verschoben.
    let karte = zeilenkarte(&raw_source, &base, path, &abs, &prog);
    let stelle = |g: u32| match &karte { Some(k) => k.stelle(g), None => (path.to_string(), g) };
    let lines_json: Vec<serde_json::Value> = lines.iter()
        .map(|&(ln, c, t)| {
            let (datei, zeile) = stelle(ln);
            serde_json::json!({"line": zeile, "file": datei, "count": c, "time": t})
        })
        .collect();
    let mut blob = serde_json::json!({
        "total_time": total, "output": output, "lines": lines_json, "stopped": stopped
    });
    // Echte Laufzeitfehler ins JSON -- der Stop-Sentinel ist KEIN Fehler.
    // `stopped` (oben, VOR dem `take_output`-Move von `machine`) ist bereits
    // die richtige Antwort -- kein zweiter `was_stopped`-Aufruf noetig.
    if let Err(e) = &run_res {
        if !stopped && !selbst_beendet {
            let (datei, zeile) = stelle(err_line);
            blob["error"] = serde_json::json!(e);
            blob["error_line"] = serde_json::json!(zeile);
            blob["error_file"] = serde_json::json!(datei);
        }
    }
    println!("{}", serde_json::to_string(&blob).unwrap_or_else(|_| "{}".into()));
    ExitCode::SUCCESS
}

/// Zeilenkarte fuer Debugger und Profiler: nach aussen (Datei, Zeile), nicht
/// die Zeilen der gemergten Quelle (debugger.rs). Die Herkunft kommt aus
/// einem zweiten Preprocess -- derselbe Text, dasselbe Ergebnis, und es spart
/// einen Umbau der ganzen Uebersetzungskette fuer diese zwei Aufrufer.
fn zeilenkarte(raw_source: &str, base: &std::path::Path, path: &str, abs: &std::path::Path,
               prog: &model::Program) -> Option<debugger::Karte> {
    preprocess::process(raw_source, base).ok().map(|(_, _, herkunft, _)| {
        let h: Vec<(String, u32)> = herkunft.iter().map(|x| (x.pfad.clone(), x.zeile)).collect();
        let mut aus = std::collections::BTreeSet::new();
        let mut sammle = |f: &model::Func| for &l in &f.lines { if l != 0 { aus.insert(l); } };
        sammle(&prog.main);
        for f in &prog.functions { sammle(f); }
        for c in prog.classes.values() { for m in c.methods.values() { sammle(m); } }
        debugger::Karte::neu(path, &abs.display().to_string(), &h, aus)
    })
}

/// `dhrt debug <datei.dh>` -- interaktiver Debugger. Spricht ein
/// newline-delimited JSON-Protokoll: stdin = Kommandos ({"cmd":"continue"|
/// "step-over"|"step-into"|"step-out"|"stop"|"set-breakpoints"|"eval", ...}),
/// stdout = Events ({"event":"paused|output|eval-result|eval-error|finished|
/// error", ...}). Haelt initial an der ersten Zeile. chdir wie `run`.
fn debug_main(path: &str) -> ExitCode {
    let abs = std::fs::canonicalize(path).map(strip_extended_prefix).unwrap_or_else(|_| std::path::PathBuf::from(path));
    let base = abs.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let label = abs.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    let raw_source = match quelle_lesen(&abs, path) {
        Ok(t) => t,
        Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
    };
    ins_quellverzeichnis(&base);
    let json = match compile_source(&raw_source, &base, &label) {
        Ok(j) => j,
        Err(code) => return code,
    };
    let prog = match model::load_program(&json) {
        Ok(p) => p,
        Err(e) => { eprintln!("Lade-Fehler: {}", e); return ExitCode::from(1); }
    };
    let karte = zeilenkarte(&raw_source, &base, path, &abs, &prog);
    let gemergt = preprocess::process(&raw_source, &base).ok().map(|(quelle, _, _, _)| quelle);
    let klassen = gemergt.as_deref().map(debugger::klassen_namen).unwrap_or_default();
    let namen = gemergt.as_deref().map(debugger::variablen_namen).unwrap_or_default();
    let mut machine = vm::Vm::new(&prog);
    machine.enable_debug(karte, klassen, namen);
    let res = machine.run();
    machine.debug_flush_output();
    // Review-Fund: verglich frueher den Fehlertext gegen "__DEBUG_STOP__" --
    // ein DH-Programm mit `THROW "__DEBUG_STOP__"` haette einen echten Fehler
    // so faelschlich als "sauber gestoppt" gemeldet. `was_debug_stopped()`
    // liest stattdessen das interne Flag, das THROW nie setzt.
    let ev = match &res {
        Ok(()) => serde_json::json!({"event": "finished", "reason": "done"}),
        Err(_) if machine.was_debug_stopped() =>
            serde_json::json!({"event": "finished", "reason": "stopped"}),
        // WP A: `EXIT(code)` ist ein regulaeres Ende, kein Fehler -- der Editor
        // soll dafuer keinen roten Fehlerbalken zeigen.
        Err(_) if machine.exit_code().is_some() =>
            serde_json::json!({"event": "finished", "reason": "done"}),
        Err(e) => {
            // Erst an der Fehlerstelle anhalten (Variablen ansehen), dann melden.
            machine.debug_fehler_halt(e);
            let (datei, zeile) = machine.debug_stelle(machine.error_line());
            serde_json::json!({"event": "error", "line": zeile, "file": datei, "message": meldung::t(&e) })
        }
    };
    println!("{}", serde_json::to_string(&ev).unwrap_or_default());
    ExitCode::SUCCESS
}

/// `dhrt --check <datei.dh>` -- Front-End-Diagnostik fuer Editor-Live-Error-Check
/// und LSP. Gibt ein JSON-Array `[{line,col,severity,phase,message}]` auf stdout
/// aus (leer = fehlerfrei). Exit 0 auch bei gefundenen Problemen; nur ein
/// I/O-Fehler liefert Exit 1. Zeilen beziehen sich auf die GEMERGTE Quelle
/// (nach IMPORT-Expansion) -- der Editor mappt via origins zurueck.
/// `dhrt --check <datei> [datei ...]`
///
/// EINE Datei: die Antwort ist das Diagnose-Array wie eh und je -- der Editor
/// (`error_check.py`) haengt daran, und das bleibt so.
///
/// MEHRERE Dateien: eine JSON-Zeile je Datei, `{"datei": ..., "probleme": [...]}`.
/// Der Grund ist gemessen: die Tests riefen `--check` einzeln fuer jede der
/// 185 Beispieldateien auf, dreimal ueber verschiedene Tests -- 555
/// Prozessstarts, und auf CI der teuerste Testblock ueberhaupt (32 s von
/// 232 s). Ein Aufruf statt 185 spart die Startzeit, nicht die Arbeit.
///
/// Nuetzlich ist es auch ausserhalb der Tests: der Editor koennte ein ganzes
/// Projekt in einem Rutsch pruefen, statt Datei fuer Datei einen Prozess zu
/// starten.
fn check_main(pfade: &[String]) -> ExitCode {
    let einzeln = pfade.len() == 1;
    for pfad in pfade {
        let raw_source = match quelle_lesen(pfad, pfad) {
            Ok(t) => t,
            Err(m) => {
                eprintln!("{}", m);
                if einzeln { return ExitCode::from(1); }
                // Bei mehreren nicht abbrechen: eine unlesbare Datei soll die
                // 184 anderen nicht um ihre Diagnose bringen.
                println!("{}", serde_json::json!({
                    "datei": pfad,
                    "probleme": [{"line": 1, "col": 1, "severity": "error",
                                  "phase": "datei",
                                  "message": m}]}));
                continue;
            }
        };
        let base = std::path::Path::new(pfad).parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        // Der Dateiname als Label -- sonst rendert ein Verweis auf die
        // Hauptdatei im Meldungstext als nacktes ":5".
        let label = std::path::Path::new(pfad).file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| pfad.to_string());
        let diags = check_text(&raw_source, &base, &label);
        if einzeln {
            println!("{}", serde_json::to_string(&diags).unwrap_or_else(|_| "[]".into()));
        } else {
            println!("{}", serde_json::json!({"datei": pfad, "probleme": diags}));
        }
    }
    ExitCode::SUCCESS
}

/// Was `dhrt --check` fuer einen Quelltext meldet: Zeilen in ihrer eigenen
/// Datei, Meldungen in der Sprache des Systems. Auch fuer `dhrt mcp`.
pub(crate) fn check_text(raw_source: &str, base: &std::path::Path, label: &str) -> Vec<serde_json::Value> {
    let mut diags = check_source(raw_source, base, label);
    auf_dateien_umrechnen(&mut diags, raw_source, base);
    // Erst hier uebersetzen: check_source liefert auch dem Sprachserver
    // zu, und dessen Schnellkorrekturen lesen den deutschen Satz.
    if meldung::englisch() {
        for d in diags.iter_mut() {
            if let Some(m) = d.get("message").and_then(|m| m.as_str()) {
                d["message"] = serde_json::Value::String(meldung::uebersetzen(m));
            }
        }
    }
    diags
}

/// `--check` meldete Zeilen des ZUSAMMENGEFUEGTEN Quelltexts (IMPORTs
/// eingesetzt) -- bei einem Programm aus mehreren Dateien also eine Zeile, die
/// es in keiner Datei gibt, und keine Datei (Glutfaden, 2026-10-15). Jetzt die
/// Zeile in ihrer eigenen Datei, bei einer importierten dazu `file`. Der
/// Sprachserver und CODE_CHECK$ rechnen selbst zurueck und bekommen
/// check_source unveraendert. Die Hardware-Warnungen der Vorverarbeitung
/// zaehlen schon nach der Hauptdatei.
fn auf_dateien_umrechnen(diags: &mut [serde_json::Value], raw_source: &str, base: &std::path::Path) {
    let herkunft = match preprocess::process(raw_source, base) { Ok(r) => r.2, Err(_) => return };
    for d in diags.iter_mut() {
        if d.get("phase").and_then(|p| p.as_str()) == Some("preprocess") { continue; }
        let z = d.get("line").and_then(|l| l.as_u64()).unwrap_or(0) as usize;
        if z == 0 { continue; }
        if let Some(h) = herkunft.get(z - 1) {
            d["line"] = serde_json::json!(h.zeile);
            if !h.datei.is_empty() {
                let datei = if h.pfad.is_empty() { h.datei.clone() } else { h.pfad.clone() };
                d["file"] = serde_json::json!(datei);
            }
        }
    }
}

/// Front-End-Kette (preprocess -> lex -> parse -> compile) als Diagnostik.
/// MVP: bricht bei der ersten Fehlerstelle ab und liefert genau eine Diagnose
/// (wie error_check.py einen ParseProblem liefert). Leeres Array = fehlerfrei.
/// Compiler-Fehler tragen heute keine Zeile -> `line: 0` (spaetere Verfeinerung).
fn check_source(raw_source: &str, base: &std::path::Path, label: &str) -> Vec<serde_json::Value> {
    // Interne Namen (`kern@eintrag`) lesbar machen wie beim Lauf auf stderr
    // (2026-10-17: --check, der Sprachserver und CODE_CHECK$ zeigten
    // "KERN@BIBLIOTHEKSEINTRAG" in einer Typ-Warnung).
    let mut diags = check_source_roh(raw_source, base, label);
    for d in diags.iter_mut() {
        if let Some(m) = d.get("message").and_then(|m| m.as_str()) {
            let lesbar = namensraum::lesbar_text(m);
            d["message"] = serde_json::Value::String(lesbar);
        }
    }
    diags
}

fn check_source_roh(raw_source: &str, base: &std::path::Path, label: &str) -> Vec<serde_json::Value> {
    let (source, imports, herkunft, namensraeume) = match preprocess::process(raw_source, base) {
        Ok(r) => r,
        Err(e) => return vec![serde_json::json!({
            "line": e.line, "col": 0, "severity": "error",
            "phase": "preprocess", "message": e.msg })],
    };
    let (ext_types, aliases, module) = preprocess::compile_env(&imports);
    let toks = match lexer::Lexer::new(&source).tokenize() {
        Ok(t) => t,
        Err(e) => return vec![serde_json::json!({
            "line": e.line, "col": e.col, "severity": "error",
            "phase": "lex", "message": e.msg })],
    };
    let mut p = parser::Parser::new(toks);
    let mut ast = match p.parse() {
        Ok(a) => a,
        Err(e) => return vec![serde_json::json!({
            "line": e.line, "col": e.col, "severity": "error",
            "phase": "parse", "message": e.msg })],
    };
    // WP I.1: derselbe Durchgang wie im Run-Pfad -- sonst zeigt der Editor
    // gruen, und erst der Lauf meldet den Namensraum-Fehler.
    if let Err((zeile, msg)) = namensraum::anwenden(&mut ast, &herkunft, &namensraeume, p.private_namen()) {
        return vec![serde_json::json!({
            "line": zeile, "col": 1, "severity": "error",
            "phase": "namensraum", "message": msg })];
    }
    match compiler::compile_to_dhc(&ast, &ext_types, &aliases, &module, &herkunft, label) {
        // E1: Bei fehlerfreiem Compile noch Warnungen fuer IMPORTs von
        // Hardware-Modulen ergaenzen, die in diesem dhrt-Build fehlen -- damit
        // der Editor das schon auf der IMPORT-Zeile markiert (nicht erst beim
        // Lauf). Leer, wenn kein solches Modul importiert wird.
        Ok((_, mut warns)) => {
            warns.extend(p.warnungen().iter().cloned());
            let warns = lsp::verdeckung_filtern_in_raeumen(warns, &source,
                &preprocess::raeume_je_zeile(&herkunft, &namensraeume));
            let mut diags: Vec<serde_json::Value> =
                preprocess::missing_hardware_imports_with_lines(raw_source).into_iter()
                    .map(|(line, m)| serde_json::json!({
                        "line": line, "col": 0, "severity": "warning",
                        "phase": "preprocess", "message": preprocess::hardware_missing_msg(m) }))
                    .collect();
            // G1 (systemisch): Aufrufe von Builtins, die dhrt nicht kennt, schon
            // im Editor als Warnung zeigen -- statt erst zur Laufzeit zu crashen.
            for (line, msg) in warns {
                diags.push(serde_json::json!({
                    "line": line, "col": 0, "severity": "warning",
                    "phase": "compile", "message": msg }));
            }
            diags
        }
        Err((line, msg)) => {
            // Der erste Fehler und die, nach denen der Compiler weiterlief
            // (falsche Argumentzahl) -- der Editor zeigt alle.
            let mut v = vec![serde_json::json!({
                "line": line, "col": 0, "severity": "error",
                "phase": "compile", "message": msg })];
            for (l, m) in compiler::weitere_fehler() {
                v.push(serde_json::json!({
                    "line": l, "col": 0, "severity": "error",
                    "phase": "compile", "message": m }));
            }
            v
        }
    }
}

/// Front-End-Kette + Ausfuehrung. `label` = Quell-Label fuer Laufzeitfehler.
fn compile_and_run_source(raw_source: &str, base: &std::path::Path, label: &str) -> ExitCode {
    match compile_source_programm(raw_source, base, label) {
        Ok(prog) => run_program(prog, label),
        Err(code) => code,
    }
}


/// `dhrt run <datei.dh>` (Stufe 5) -- eigenstaendiger End-to-End-Lauf aus
/// Quelltext, ohne Python. Wechselt wie `dhrun.py` ins Verzeichnis der Datei,
/// damit relative Asset-Pfade (`LOADIMAGE("assets/...")`) stimmen; Label fuer
/// Laufzeitfehler ist der Dateiname.
fn run_main(path: &str) -> ExitCode {
    let abs = std::fs::canonicalize(path).map(strip_extended_prefix)
        .unwrap_or_else(|_| std::path::PathBuf::from(path));
    let base = abs.parent().map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let label = abs.file_name().map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    let raw_source = match quelle_lesen(&abs, path) {
        Ok(t) => t,
        Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
    };
    // Ins Datei-Verzeichnis wechseln (wie dhrun.py os.chdir(file.parent)).
    ins_quellverzeichnis(&base);
    // TASK_START braucht den eigenen Dateinamen, um `dhrt call` darauf zu
    // starten. Nach dem chdir genuegt der blosse Name.
    builtins::set_quelldatei(label.clone());
    compile_and_run_source(&raw_source, &base, &label)
}

/// `dhrt call <datei> <funktion> [arg]`.
fn call_main(path: &str, fn_name: &str, args: Vec<String>) -> ExitCode {
    let abs = std::fs::canonicalize(path).map(strip_extended_prefix)
        .unwrap_or_else(|_| std::path::PathBuf::from(path));
    let base = abs.parent().map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let label = abs.file_name().map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    let raw_source = match quelle_lesen(&abs, path) {
        Ok(t) => t,
        Err(m) => { return call_fehler(&m); }
    };
    ins_quellverzeichnis(&base);
    builtins::set_quelldatei(label.clone());
    match compile_source_programm(&raw_source, &base, &label) {
        Ok(prog) => call_program(prog, fn_name, args),
        Err(code) => code,
    }
}

/// Fehler als JSON-Zeile -- der Aufrufer soll nicht stderr parsen muessen.
fn call_fehler(msg: &str) -> ExitCode {
    println!("{}", serde_json::json!({"ok": false, "fehler": msg}));
    ExitCode::from(1)
}

fn call_program(prog: model::Program, fn_name: &str, args: Vec<String>) -> ExitCode {
    // Ein String-Argument, das wie eine Zahl aussieht, wird zur Zahl -- sonst
    // muesste jede Auftragsfunktion ihr Argument selbst umwandeln, und der
    // haeufigste Fall (eine Kennung, ein Zaehler) waere der unbequemste.
    let args: Vec<value::Value> = args.iter().map(|a| {
        match a.parse::<i64>() {
            Ok(i) => value::Value::Int(i),
            Err(_) => match a.parse::<f64>() {
                // Nur mit Punkt: "1e5" oder "inf" waeren als Zahl gemeint
                // ueberraschend, und ein Text bleibt lieber ein Text.
                Ok(f) if a.contains('.') => value::Value::Float(f),
                _ => value::Value::str_rc(a),
            },
        }
    }).collect();
    let mut machine = vm::Vm::new(&prog);
    // stdout gehoert hier der JSON-Zeile; was die Funktion druckt, kommt
    // gesammelt als Feld `ausgabe` mit.
    machine.sammle_ausgabe();
    match machine.call_named(fn_name, args) {
        Ok(wert) => {
            let ergebnis = match &wert {
                value::Value::Int(i) => serde_json::json!(i),
                value::Value::Float(f) => serde_json::json!(f),
                value::Value::Bool(b) => serde_json::json!(b),
                value::Value::Nil => serde_json::Value::Null,
                andere => serde_json::json!(builtins::str_of(andere)),
            };
            let out = machine.take_output();
            println!("{}", serde_json::json!({
                "ok": true, "ergebnis": ergebnis, "ausgabe": out}));
            ExitCode::SUCCESS
        }
        Err(e) => call_fehler(&e),
    }
}

/// Entfernt den Windows-Extended-Length-Prefix (`\\?\` bzw. `\\?\UNC\`) von
/// einem kanonisierten Pfad. `std::fs::canonicalize` liefert auf Windows immer
/// einen `\\?\`-Pfad. Als `cwd` gesetzt vergiftet dieser Prefix raylibs
/// `CORE.Storage.basePath` -> jede C-`fopen`/stb_image-FILEIO (Screenshots,
/// ExportImage, relative Asset-Pfade) schlaegt fehl, weil `\\?\`-Pfade dort
/// nicht geoeffnet werden koennen. Auf Nicht-Windows ein No-Op.
pub(crate) fn strip_extended_prefix(p: std::path::PathBuf) -> std::path::PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = p.to_str() {
            if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
                return std::path::PathBuf::from(format!(r"\\{}", rest));
            }
            if let Some(rest) = s.strip_prefix(r"\\?\") {
                return std::path::PathBuf::from(rest);
            }
        }
    }
    p
}

/// Verzeichnis rekursiv kopieren (std hat keine Funktion dafuer).
fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// `dhrt --export <datei.dh> [out_dir]` -- buendelt das Programm zu einer
/// eigenstaendigen Exe (Selbst-Export ohne Python): kompiliert Quelltext ->
/// .dhc und haengt den Payload (gbc + Footer `[u64 len][DHRTPAY1]`) an eine
/// Kopie der EIGENEN Runtime-Exe. `assets/` neben der Quelle wird mitkopiert.
/// Pendant zu drachenhauch/export.py.
/// Alle Befehle, die ein uebersetztes Programm aufruft (CALL_BUILTIN mit
/// dem Namen als Argument), ohne die internen (`__...`).
fn gerufene_befehle(json: &serde_json::Value) -> std::collections::BTreeSet<String> {
    let mut namen = std::collections::BTreeSet::new();
    fn gehen(v: &serde_json::Value, namen: &mut std::collections::BTreeSet<String>) {
        match v {
            serde_json::Value::Array(a) => {
                if a.len() == 2 && a[0].as_i64() == Some(model::op::CALL_BUILTIN as i64) {
                    if let Some(n) = a[1].as_array().and_then(|x| x.first()).and_then(|x| x.as_str()) {
                        // Befehle eigener Module kennt keine Laufzeit selbst.
                        if !n.starts_with("__") && !nachgeladen::kennt(n) { namen.insert(n.to_string()); }
                    }
                }
                for x in a { gehen(x, namen); }
            }
            serde_json::Value::Object(o) => for x in o.values() { gehen(x, namen); },
            _ => {}
        }
    }
    gehen(json, &mut namen);
    namen
}

/// Die Bibliotheken aller `DECLARE ... LIB`-Zeilen des uebersetzten
/// Programms (samt IMPORTs): jede steht als Signatur (`ffi::signatur_text`)
/// in den Konstanten. "c" und "m" sind immer die des Systems.
fn ffi_bibliotheken(json: &serde_json::Value) -> std::collections::BTreeSet<String> {
    let mut libs = std::collections::BTreeSet::new();
    fn gehen(v: &serde_json::Value, libs: &mut std::collections::BTreeSet<String>) {
        match v {
            serde_json::Value::String(t) if t.contains(ffi::TRENNER) => {
                if let Ok(sig) = ffi::signatur_lesen(t) {
                    if !matches!(sig.lib.to_lowercase().as_str(), "c" | "m") { libs.insert(sig.lib); }
                }
            }
            serde_json::Value::Array(a) => for x in a { gehen(x, libs); },
            serde_json::Value::Object(o) => for x in o.values() { gehen(x, libs); },
            _ => {}
        }
    }
    gehen(json, &mut libs);
    libs
}

/// Kopiert jede Bibliothek, die neben dem Programm liegt, an dieselbe
/// Stelle neben der exportierten Exe. Je Bibliothek: `Some(datei)` =
/// mitkopiert, `None` = liegt nicht daneben.
fn bibliotheken_mitnehmen(json: &serde_json::Value, base: &std::path::Path, out: &std::path::Path)
    -> Vec<(String, Result<Option<String>, String>)> {
    let mut ergebnis = Vec::new();
    for lib in ffi_bibliotheken(json) {
        let datei = ffi::dateinamen(&lib, ffi::system()).into_iter()
            .find(|n| std::path::Path::new(n).is_relative() && base.join(n).is_file());
        let r = match datei {
            None => Ok(None),
            Some(n) => {
                let ziel = out.join(&n);
                ziel.parent().map(std::fs::create_dir_all).transpose()
                    .and_then(|_| std::fs::copy(base.join(&n), &ziel))
                    .map(|_| Some(n.replace('\\', "/")))
                    .map_err(|e| e.to_string())
            }
        };
        ergebnis.push((lib, r));
    }
    ergebnis
}

/// `dhrt --fehlende name ...`: jeder Name wird mit absichtlich unsinnigen
/// Argumenten (40 x NIL) gerufen. Ein Befehl, den dieser Bau hat, scheitert
/// an den Argumenten; einer, den er nicht hat, meldet das (`fehlt_im_bau`).
/// Gedruckt werden die fehlenden, eine Zeile je Name. Zwei Befehle warten im
/// Grafik-Bau auf eine Taste und werden darum nicht gerufen, sondern nach
/// dem Bau entschieden.
fn fehlende_main(namen: &[String]) -> ExitCode {
    // Ein Grafik-Befehl legt ein verstecktes Fenster an; DHRT_OFFSCREEN haelt
    // es auch dann aus dem Blick, wenn einer davon es zeigen will.
    unsafe { std::env::set_var("DHRT_OFFSCREEN", "1"); }
    let prog = match compile_source_programm("", std::path::Path::new("."), "fehlende") {
        Ok(p) => p,
        Err(code) => return code,
    };
    let mut machine = vm::Vm::new(&prog);
    let unsinn = vec![value::Value::Nil; 40];
    let alter_haken = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for roh in namen {
        // Neue Namen auf den Befehl der Laufzeit abbilden wie der Compiler
        // (namen.rs) -- bis 2026.54 hielt --fehlende jeden neuen Namen fuer
        // fehlend, auch in jedem vollen Bau (Bericht 3, B4).
        let klein = roh.to_lowercase();
        let n = crate::namen::kanonisch(&klein).map(str::to_string).unwrap_or(klein);
        // WAITKEY wartet auf eine Taste -- ohne Grafik gibt es sie nicht,
        // und ein Aufruf hier wartete ewig. INKEY$ antwortet seit 2026.55
        // auch ohne Grafik (leer, Bericht 3, B1).
        let fehlt = if n == "waitkey" {
            !cfg!(feature = "graphics")
        } else {
            let merk = std::cell::Cell::new(0u8);
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| machine.builtin_rufen(&n, &unsinn, &merk, 0))) {
                Ok(Err(e)) => vm::fehlt_im_bau(&e),
                _ => false,
            }
        };
        if fehlt { println!("{}", roh.to_lowercase()); }
    }
    std::panic::set_hook(alter_haken);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    ExitCode::SUCCESS
}

/// Die kleinen Laufzeiten neben der eigenen (`laufzeiten/dhrt-*`), die
/// kleinste zuerst.
fn kleine_laufzeiten(exe: &std::path::Path) -> Vec<(std::path::PathBuf, u64)> {
    let mut v = Vec::new();
    let ordner = match exe.parent() { Some(p) => p.join("laufzeiten"), None => return v };
    if let Ok(eintraege) = std::fs::read_dir(&ordner) {
        for e in eintraege.flatten() {
            let p = e.path();
            let name = p.file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !name.starts_with("dhrt-") { continue; }
            if cfg!(windows) && !name.ends_with(".exe") { continue; }
            if let Ok(m) = p.metadata() { if m.is_file() { v.push((p, m.len())); } }
        }
    }
    v.sort_by_key(|(_, g)| *g);
    v
}

/// Fragt eine kleine Laufzeit, welche der Befehle ihr fehlen. None = sie
/// liess sich nicht fragen (startet nicht, haengt) -- dann gilt sie als
/// unpassend.
fn laufzeit_fehlende(laufzeit: &std::path::Path, namen: &[String]) -> Option<Vec<String>> {
    use std::io::Read;
    let mut kind = std::process::Command::new(laufzeit).arg("--fehlende").args(namen)
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
        .stdin(std::process::Stdio::null()).spawn().ok()?;
    let start = std::time::Instant::now();
    loop {
        match kind.try_wait() {
            Ok(Some(status)) => {
                if !status.success() { return None; }
                let mut s = String::new();
                kind.stdout.take()?.read_to_string(&mut s).ok()?;
                return Some(s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect());
            }
            Ok(None) if start.elapsed() < std::time::Duration::from_secs(30) => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            _ => { let _ = kind.kill(); return None; }
        }
    }
}

/// Die Fassung einer Laufzeit nach ihrem `--version` ("dhrt 2026.52").
fn laufzeit_fassung(laufzeit: &std::path::Path) -> Option<String> {
    let aus = std::process::Command::new(laufzeit).arg("--version")
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .output().ok()?;
    let text = String::from_utf8_lossy(&aus.stdout);
    text.lines().next()?.trim().strip_prefix("dhrt ").map(|s| s.trim().to_string())
}

/// Ein Pfad, wie ihn der Mensch sehen will: ohne `\\?\` (canonicalize unter
/// Windows) und, wenn er im Arbeitsordner liegt, relativ dazu --
/// `dhrt --export demo.dh` meldet `demo_dist\demo.exe`, nicht den ganzen Weg.
fn pfad_zum_zeigen(p: &std::path::Path) -> std::path::PathBuf {
    let p = strip_extended_prefix(p.to_path_buf());
    let hier = std::env::current_dir().ok()
        .map(|d| strip_extended_prefix(std::fs::canonicalize(&d).unwrap_or(d)));
    match hier.as_deref().and_then(|h| p.strip_prefix(h).ok()) {
        Some(r) if !r.as_os_str().is_empty() => r.to_path_buf(),
        _ => p,
    }
}

fn mb(bytes: u64) -> String {
    let z = format!("{:.1}", bytes as f64 / (1024.0 * 1024.0));
    if meldung::englisch() { z } else { z.replace('.', ",") }
}

/// Die Bilder fuer `--symbol`: eine .ico wie sie ist, ein anderes Bild in
/// den Groessen einer .ico (ohne Grafik nur ein PNG bis 256 Punkte).
fn symbol_bilder(datei: &str) -> Result<Vec<programmsymbol::IcoBild>, String> {
    let roh = std::fs::read(datei).map_err(|e| format!("--symbol: '{}': {}", datei, e))?;
    if datei.to_lowercase().ends_with(".ico") {
        return programmsymbol::ico_lesen(&roh, datei);
    }
    #[cfg(feature = "graphics")]
    { graphics::symbol_aus_bild(&roh, datei) }
    #[cfg(not(feature = "graphics"))]
    {
        match programmsymbol::IcoBild::aus_png(roh) {
            Some(b) if b.w <= 256 && b.h <= 256 => Ok(vec![b]),
            _ => Err(format!("--symbol: '{}' -- diese Laufzeit hat keine Grafik und nimmt nur eine .ico oder ein PNG bis 256 Punkte", datei)),
        }
    }
}

/// Das Symbol in eine Kopie der Laufzeit schreiben (vor dem Anhaengen des
/// Programms: UpdateResource schreibt die Datei neu).
#[cfg(windows)]
fn symbol_einsetzen(laufzeit: Vec<u8>, bilder: &[programmsymbol::IcoBild]) -> Result<Vec<u8>, String> {
    let tmp = std::env::temp_dir().join(format!("dhrt_symbol_{}.exe", std::process::id()));
    std::fs::write(&tmp, &laufzeit).map_err(|e| format!("--symbol: {}: {}", tmp.display(), e))?;
    let r = programmsymbol::in_exe_setzen(&tmp, bilder)
        .and_then(|_| std::fs::read(&tmp).map_err(|e| format!("--symbol: {}: {}", tmp.display(), e)));
    let _ = std::fs::remove_file(&tmp);
    r
}

fn export_main(path: &str, out_dir: Option<&str>, mit_daten: bool, schlank: bool, symbol: Option<&str>, fenster: Option<bool>) -> ExitCode {
    // Das Symbol zuerst: ein Tippfehler im Pfad soll nicht erst nach dem
    // Uebersetzen auffallen.
    let symbol = match symbol.map(symbol_bilder) {
        Some(Ok(b)) => Some(b),
        Some(Err(e)) => { eprintln!("{}", meldung::t(&e)); return ExitCode::from(1); }
        None => None,
    };
    let abs = std::fs::canonicalize(path)
        .unwrap_or_else(|_| std::path::PathBuf::from(path));
    let base = abs.parent().map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let stem = abs.file_stem().map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "programm".into());
    let raw_source = match quelle_lesen(&abs, path) {
        Ok(t) => t,
        Err(m) => { eprintln!("{}", m); return ExitCode::from(1); }
    };
    // 1) Quelltext -> .dhc-JSON (kompakt).
    let label = abs.file_name().map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    let json = match compile_source(&raw_source, &base, &label) {
        Ok(j) => j,
        Err(code) => return code,
    };
    // Review-Fund: `unwrap_or_default()` liess einen Serialisierungsfehler
    // lautlos zu einem LEEREN Payload werden -- das Bundle wurde trotzdem
    // geschrieben und "Exportiert: ..." gemeldet, obwohl `eingebettetes_dhc()`
    // `len == 0` ablehnt und die ausgelieferte Exe beim Start nur noch
    // "Verwendung: dhrt <datei.dhc>" ausgibt.
    let dhc_bytes = match serde_json::to_string(&json) {
        Ok(s) => s.into_bytes(),
        Err(e) => { eprintln!("{}", meldung::t(&format!("Kann .dhc nicht serialisieren: {}", e))); return ExitCode::from(1); }
    };
    // 2) Eigene Exe lesen + Payload anhaengen. Mit --schlank die kleinste
    // Laufzeit, der keiner der gerufenen Befehle fehlt.
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => { eprintln!("current_exe: {}", e); return ExitCode::from(1); }
    };
    let mut laufzeit = exe.clone();
    if schlank {
        let namen: Vec<String> = gerufene_befehle(&json).into_iter().collect();
        let eigene = exe.metadata().map(|m| m.len()).unwrap_or(0);
        let kandidaten = kleine_laufzeiten(&exe);
        // DHRT_PLAY_VERSION: nur fuer die Pruefung, dass eine kleine
        // Laufzeit einer anderen Fassung uebergangen wird (export_schlank).
        let eigene_fassung = crate::umgebung::var("DHRT_PLAY_VERSION").ok()
            .filter(|s| !s.is_empty()).unwrap_or_else(fassung);
        let mut gruende: Vec<String> = Vec::new();
        for (k, groesse) in &kandidaten {
            let name = k.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            // Eine kleine Laufzeit einer anderen Fassung bekaeme Bytecode, den
            // sie nicht kennt (nach einem halben Update, einem alten Bau
            // daneben) -- sie wird uebergangen, und die Ausgabe sagt warum.
            match laufzeit_fassung(k) {
                Some(f) if f == eigene_fassung => {}
                Some(f) => { gruende.push(meldung::t(&format!("{} ist Fassung {} statt {}", name, f, eigene_fassung))); continue; }
                None => { gruende.push(meldung::t(&format!("{} nennt keine Fassung", name))); continue; }
            }
            match laufzeit_fehlende(k, &namen) {
                Some(f) if f.is_empty() => {
                    println!("{}", meldung::t(&format!("Schlank: {} ({} MB statt {} MB)", name, mb(*groesse), mb(eigene))));
                    laufzeit = k.clone();
                    break;
                }
                Some(f) => {
                    let liste: Vec<String> = f.iter().take(4).map(|s| s.to_uppercase()).collect();
                    let liste = format!("{}{}", liste.join(", "), if f.len() > 4 { " ..." } else { "" });
                    gruende.push(meldung::t(&format!("{} fehlen die Befehle {}", name, liste)));
                }
                None => gruende.push(meldung::t(&format!("{} liess sich nicht fragen", name))),
            }
        }
        if laufzeit == exe {
            if kandidaten.is_empty() {
                println!("{}", meldung::t(&format!("Schlank: keine kleinen Laufzeiten gefunden (erwartet in {}) -- die volle wird genommen",
                         exe.parent().map(|p| p.join("laufzeiten").display().to_string()).unwrap_or_default())));
            } else {
                println!("{}", meldung::t(&format!("Schlank: keine kleine Laufzeit passt ({}) -- die volle wird genommen", gruende.join("; "))));
            }
        }
    }
    let mut bundle = match std::fs::read(&laufzeit) {
        Ok(b) => b,
        Err(e) => { eprintln!("{}", meldung::t(&format!("Kann Runtime '{}' nicht lesen: {}", laufzeit.display(), e))); return ExitCode::from(1); }
    };
    if let Some(bilder) = &symbol {
        #[cfg(windows)]
        {
            bundle = match symbol_einsetzen(bundle, bilder) {
                Ok(b) => b,
                Err(e) => { eprintln!("{}", meldung::t(&e)); return ExitCode::from(1); }
            };
        }
        #[cfg(not(windows))]
        {
            let _ = bilder;
            println!("{}", meldung::t("Hinweis: --symbol wirkt nur unter Windows (Symbol der .exe) -- unter macOS und Linux gibt die Datei selbst kein Symbol her"));
        }
    }
    // Windows: ein Programm mit Fenster bekommt das Subsystem "Fenster" --
    // sonst oeffnet Windows beim Doppelklick ein leeres Konsolenfenster
    // daneben (konsole.rs). Immer ausdruecklich gesetzt: die Laufzeit, von
    // der kopiert wird, kann auch dhrtw.exe sein.
    let mit_fenster = fenster.unwrap_or_else(|| konsole::braucht_fenster(&gerufene_befehle(&json)));
    if konsole::subsystem_setzen(&mut bundle, if mit_fenster { konsole::SUBSYSTEM_FENSTER } else { konsole::SUBSYSTEM_KONSOLE }) {
        println!("{}", meldung::t(if mit_fenster { "  Fensterprogramm: ohne Konsolenfenster (--konsole fuer eins)" }
                                  else { "  Konsolenprogramm: mit Konsolenfenster (--fenster fuer ohne)" }));
    }
    bundle.extend_from_slice(&dhc_bytes);
    bundle.extend_from_slice(&(dhc_bytes.len() as u64).to_le_bytes());
    bundle.extend_from_slice(PAYLOAD_MAGIC);
    // 3) Zielordner + Exe-Name. Endet das Ziel auf .exe (und ist kein
    // vorhandener Ordner), ist es der DATEINAME -- bis 2026.28 entstand ein
    // Ordner `meins.exe` mit `quelle.exe` darin (Konsolen-Runde).
    let mut exe_name: Option<String> = None;
    let ziel_ordner: Option<String>;
    let out_dir: Option<&str> = match out_dir {
        Some(d) if d.to_lowercase().ends_with(".exe") && !std::path::Path::new(d).is_dir() => {
            let p = std::path::Path::new(d);
            exe_name = p.file_name().map(|n| n.to_string_lossy().into_owned());
            ziel_ordner = Some(p.parent().filter(|x| !x.as_os_str().is_empty())
                .map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| ".".into()));
            ziel_ordner.as_deref()
        }
        andere => andere,
    };
    let out = match out_dir {
        Some(d) => std::path::PathBuf::from(d),
        None => base.join(format!("{}_dist", stem)),
    };
    let exe_suffix = if exe.extension().map(|e| e == "exe").unwrap_or(false) || cfg!(windows) {
        ".exe"
    } else { "" };
    // Den eigenen `_dist`-Ordner vor dem Schreiben raeumen. Sonst bleibt vom
    // vorigen Lauf alles liegen, was diesmal nicht mehr dazugehoert -- die
    // .exe wird ueberschrieben, eine Datenbank daneben nicht, und sie wandert
    // stillschweigend mit ausgeliefert.
    //
    // Nur der VOM EXPORT SELBST gewaehlte Ordner, und nur wenn eine Exe mit
    // unserem Payload darin liegt: das ist der Beweis, dass er von einem
    // frueheren Export stammt und niemandem sonst gehoert. Ein von Hand
    // angegebenes Verzeichnis bleibt unangetastet -- dort koennte alles
    // stehen.
    if out_dir.is_none() && out.is_dir() {
        let alte_exe = out.join(format!("{}{}", stem, exe_suffix));
        let ist_unser = std::fs::read(&alte_exe)
            .map(|d| d.len() > 8 && d[d.len() - 8..] == *PAYLOAD_MAGIC)
            .unwrap_or(false);
        if ist_unser {
            if let Err(e) = std::fs::remove_dir_all(&out) {
                eprintln!("{}", meldung::t(&format!("Warnung: '{}' nicht geraeumt: {}", out.display(), e)));
            }
        } else if alte_exe.exists() {
            eprintln!("{}", meldung::t(&format!("Warnung: '{}' enthaelt eine fremde Datei gleichen Namens und wurde nicht geraeumt.", out.display())));
        }
    } else if out_dir.is_some() && out.is_dir() {
        eprintln!("{}", meldung::t(&format!("Hinweis: '{}' wird nicht geraeumt (selbst angegeben), Dateien aus frueheren Laeufen bleiben liegen.", out.display())));
    }
    if let Err(e) = std::fs::create_dir_all(&out) {
        eprintln!("{}", meldung::t(&format!("Kann Ausgabeverzeichnis '{}' nicht anlegen: {}", out.display(), e)));
        return ExitCode::from(1);
    }
    let out_exe = out.join(exe_name.unwrap_or_else(|| format!("{}{}", stem, exe_suffix)));
    if let Err(e) = std::fs::write(&out_exe, &bundle) {
        eprintln!("{}", meldung::t(&format!("Kann '{}' nicht schreiben: {}", out_exe.display(), e)));
        return ExitCode::from(1);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&out_exe, std::fs::Permissions::from_mode(0o755));
    }
    // 4) assets/ neben der Quelle mitkopieren (Konvention).
    let assets = base.join("assets");
    if assets.is_dir() {
        if let Err(e) = copy_dir_recursive(&assets, &out.join("assets")) {
            eprintln!("{}", meldung::t(&format!("Warnung: assets/ nicht vollstaendig kopiert: {}", e)));
        }
    }
    // 4a) Fremde Bibliotheken (DECLARE ... LIB), die neben dem Programm
    // liegen. Gefunden wird zur Laufzeit dort zuerst (neben der Exe); was
    // nicht daneben liegt, muss das System des Zielrechners finden.
    for (lib, kopiert) in bibliotheken_mitnehmen(&json, &base, &out) {
        match kopiert {
            Ok(Some(datei)) => println!("{}", meldung::t(&format!("  Bibliothek \"{}\" mitkopiert: {}", lib, datei))),
            Ok(None) => println!("{}", meldung::t(&format!("  Hinweis: Bibliothek \"{}\" liegt nicht neben dem Programm -- der Zielrechner muss sie haben (eine Systembibliothek wie kernel32 hat er)", lib))),
            Err(e) => eprintln!("{}", meldung::t(&format!("Warnung: Bibliothek \"{}\" nicht kopiert: {}", lib, e))),
        }
    }
    // 4a') Eigene Module (IMPORT "name" einer Bibliothek): neben die Exe,
    // dort sucht `nachgeladen::fuer_lauf` zuerst.
    if let Some(m) = json.get("nachgeladen").and_then(|v| v.as_array()) {
        for n in m.iter().filter_map(|x| x.as_str()) {
            let Some(von) = nachgeladen::pfad(n) else { continue };
            let datei = nachgeladen::dateiname(n);
            match std::fs::copy(&von, out.join(&datei)) {
                Ok(_) => println!("{}", meldung::t(&format!("  Modul \"{}\" mitkopiert: {}", n, datei))),
                Err(e) => eprintln!("{}", meldung::t(&format!("Warnung: Modul \"{}\" nicht kopiert: {}", n, e))),
            }
            // Beilagen aus der paket.json des Moduls (die GTK-Laufzeit
            // neben gtk4.dll): unter demselben Namen neben die Exe, wo das
            // Modul sie neben sich sucht.
            match nachgeladen::beilagen(n) {
                Ok(liste) => for (b, fund) in liste {
                    let Some(von) = fund else {
                        println!("{}", meldung::t(&format!("  Hinweis: Beilage \"{}\" des Moduls \"{}\" liegt nicht beim Modul -- der Zielrechner muss sie selbst haben", b, n)));
                        continue;
                    };
                    let nach = out.join(&b);
                    let r = if von.is_dir() { copy_dir_recursive(&von, &nach) }
                        else {
                            nach.parent().map(std::fs::create_dir_all).unwrap_or(Ok(()))
                                .and_then(|_| std::fs::copy(&von, &nach).map(|_| ()))
                        };
                    match r {
                        Ok(()) => println!("{}", meldung::t(&format!("  Beilage \"{}\" des Moduls \"{}\" mitkopiert", b, n))),
                        Err(e) => eprintln!("{}", meldung::t(&format!("Warnung: Beilage \"{}\" des Moduls \"{}\" nicht kopiert: {}", b, n, e))),
                    }
                },
                Err(e) => eprintln!("{}", meldung::t(&format!("Warnung: Beilagen des Moduls \"{}\": {}", n, e))),
            }
        }
    }
    // 4b) Zusaetzlich alle im Quelltext referenzierten Dateien einsammeln --
    // auch ueber `../` (z.B. LOADIMAGE("../assets/sprites/x.png")). Sie werden
    // mit abgestreiftem `../` ins Bundle gelegt; zur Laufzeit findet die
    // Pfad-Aufloesung (resolve_asset_path) sie dort wieder.
    let bericht = bundle_referenced_assets(&raw_source, &base, &out, mit_daten);
    // Mit Namen, nicht als Zahl: "1 Datei mitkopiert" sagt nicht, WELCHE --
    // und genau daran ist eine fremde Datenbank im Bundle nicht aufgefallen.
    if !bericht.kopiert.is_empty() {
        println!("{}", meldung::t(&format!("  {} referenzierte Datei(en) mitkopiert:", bericht.kopiert.len())));
        for f in &bericht.kopiert { println!("    {}", f); }
    }
    if !bericht.uebersprungen.is_empty() {
        println!("{}", meldung::t(&format!("  {} Datenbank(en) NICHT mitkopiert -- das Programm legt sie selbst an:", bericht.uebersprungen.len())));
        for f in &bericht.uebersprungen { println!("    {}", f); }
        println!("  {}", meldung::t("(mit --mit-daten trotzdem mitnehmen)"));
    }
    println!("{}", meldung::t(&format!("Exportiert: {}", pfad_zum_zeigen(&out_exe).display())));
    ExitCode::SUCCESS
}

/// Streift fuehrende `../` / `./` (und `\`-Varianten) von einem relativen Pfad
/// ab -> die Position INNERHALB des Bundles.
fn strip_parent_prefix(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    loop {
        if let Some(t) = s.strip_prefix("../").map(str::to_string) { s = t; }
        else if let Some(t) = s.strip_prefix("./").map(str::to_string) { s = t; }
        else { break; }
    }
    s
}

/// Liefert alle String-Literale (Inhalt zwischen `"..."`, mit DH-Escape `""`).
fn string_literals(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = src.chars().peekable();
    let mut cur = String::new();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            if c == '"' {
                if chars.peek() == Some(&'"') { cur.push('"'); chars.next(); }
                else { out.push(std::mem::take(&mut cur)); in_str = false; }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_str = true;
            cur.clear();
        }
    }
    out
}

/// Kopiert alle im Quelltext als String-Literal referenzierten, relativ zu
/// `base` existierenden Dateien/Ordner ins Bundle (`out`), mit abgestreiftem
/// `../`. Liefert die Anzahl kopierter Dateien.
/// Ist das eine SQLite-Datenbank? Am Inhalt erkannt, nicht am Namen: die
/// ersten 16 Bytes einer SQLite-Datei sind immer `SQLite format 3\0`.
///
/// Warum ueberhaupt: `bundle_referenced_assets` kann nicht wissen, WOZU ein
/// Dateiname im Quelltext steht. Bei einem Bild ist Mitkopieren richtig, bei
/// einer Datenbank, die das Programm selbst anlegt, falsch -- sie enthaelt
/// die Daten des Entwicklers, und die gehen den Empfaenger nichts an. Der
/// Inhalt verraet den Unterschied dort, wo der Name es nicht tut.
fn ist_sqlite_datei(pfad: &std::path::Path) -> bool {
    use std::io::Read;
    let mut f = match std::fs::File::open(pfad) { Ok(f) => f, Err(_) => return false };
    let mut kopf = [0u8; 16];
    match f.read_exact(&mut kopf) {
        Ok(()) => &kopf == b"SQLite format 3\0",
        Err(_) => false,
    }
}

/// Was der Export mit den referenzierten Dateien gemacht hat.
struct AssetBericht {
    kopiert: Vec<String>,
    uebersprungen: Vec<String>,
}

fn bundle_referenced_assets(source: &str, base: &std::path::Path, out: &std::path::Path,
                            mit_daten: bool) -> AssetBericht {
    let mut seen = std::collections::HashSet::new();
    let mut bericht = AssetBericht { kopiert: Vec::new(), uebersprungen: Vec::new() };
    // Was eine IMPORT-Zeile nennt, ist Quelltext und steckt schon im
    // Bytecode -- mitkopiert lag der ganze Code des Projekts neben der Exe.
    let ohne_import: String = source.lines()
        .filter(|z| {
            let t = z.trim_start();
            let kopf = t.get(..6).map(|k| k.eq_ignore_ascii_case("import")).unwrap_or(false);
            !(kopf && t[6..].starts_with(|c: char| c == ' ' || c == '\t' || c == '"'))
        })
        .collect::<Vec<_>>().join("\n");
    for lit in string_literals(&ohne_import) {
        if lit.is_empty() || lit.len() > 400 { continue; }
        // Review-Fund: "." bzw. ".." sind gaengige String-Literale in GANZ
        // GEWOEHNLICHEM Code (`IF ch = "."`, `JOIN(parts, ".")`, ...), keine
        // Asset-Pfade. `strip_parent_prefix(".")` liess sie aber unveraendert
        // durch ("." hat kein "../"/"./"-Praefix), und `base.join(".")` /
        // `base.join("..")` zeigen auf `base` bzw. dessen Elternverzeichnis
        // -- beide EXISTIEREN immer. `copy_dir_recursive(base, out)` kopiert
        // dann `out` (das gerade erst angelegte `_dist`-Verzeichnis) in sich
        // selbst hinein und rekursiert bis zur Pfadlaengen-Grenze, wobei bei
        // jeder Ebene die frisch geschriebene Bundle-Exe erneut kopiert wird
        // -- ein reproduzierbarer Festplatten-Fuellstand-Bug aus voellig
        // gewoehnlichem DH-Code.
        if lit == "." || lit == ".." { continue; }
        // Absolute Pfade ueberspringen (nicht buendelbar): /... oder C:\...
        if lit.starts_with('/') || lit.starts_with('\\') { continue; }
        let b = lit.as_bytes();
        if b.len() >= 2 && b[1] == b':' { continue; }   // C:\ / D:/
        let src = base.join(&lit);
        if !src.exists() { continue; }
        // Verteidigung in der Tiefe: `src` darf nicht `out` selbst oder ein
        // Vorfahre von `out` sein (sonst kopiert copy_dir_recursive das
        // Zielverzeichnis in sich selbst hinein, egal ueber welches Literal
        // das passiert waere).
        if let (Ok(src_c), Ok(out_c)) = (src.canonicalize(), out.canonicalize()) {
            if out_c.starts_with(&src_c) { continue; }
        }
        let rel = strip_parent_prefix(&lit);
        if rel.is_empty() || !seen.insert(rel.clone()) { continue; }
        // Eine Datenbank ist kein Asset, sondern der Datenstand dessen, der
        // exportiert. Wer wirklich eine vorbereitete Datenbank ausliefern
        // will (ein Lexikon, eine Level-Sammlung), sagt --mit-daten.
        if !mit_daten && src.is_file() && ist_sqlite_datei(&src) {
            bericht.uebersprungen.push(rel.clone());
            continue;
        }
        let dst = out.join(&rel);
        if src.is_dir() {
            if copy_dir_recursive(&src, &dst).is_ok() { bericht.kopiert.push(rel.clone()); }
        } else {
            if let Some(p) = dst.parent() { let _ = std::fs::create_dir_all(p); }
            if std::fs::copy(&src, &dst).is_ok() { bericht.kopiert.push(rel.clone()); }
        }
    }
    bericht
}

/// Laedt eine `.dhc` (JSON-Text) und fuehrt sie aus. Geteilt zwischen Dev-Modus
/// (Datei aus Argumenten) und Bundle-Modus (eingebettet in die Exe).
fn run_dhc_text(text: &str, source_label: &str) -> ExitCode {
    let json: serde_json::Value = match serde_json::from_str(text) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("JSON-Fehler in '{}': {}", source_label, e);
            return ExitCode::from(1);
        }
    };
    run_program_value(json, source_label)
}

/// Laedt ein bereits geparstes `.dhc`-JSON-`Value` und fuehrt es aus.
fn run_program_value(json: serde_json::Value, source_label: &str) -> ExitCode {
    match model::load_program(&json) {
        Ok(p) => run_program(p, source_label),
        Err(e) => {
            eprintln!("Lade-Fehler: {}", e);
            ExitCode::from(1)
        }
    }
}

fn run_program(prog: model::Program, source_label: &str) -> ExitCode {
    let schreibweisen = prog.schreibweisen.clone();

    let mut machine = vm::Vm::new(&prog);
    match machine.run() {
        Ok(()) => {
            if let Some(h) = machine.hinweis_ohne_flip() { eprintln!("{}", meldung::t(&h)); }
            let out = machine.take_output();
            // stdout schreiben (Output wird gepuffert, damit es genau einmal
            // und ohne Zwischen-Flush-Artefakte erscheint).
            let stdout = std::io::stdout();
            let mut h = stdout.lock();
            let _ = h.write_all(out.as_bytes());
            let _ = h.flush();
            ExitCode::SUCCESS
        }
        Err(e) => {
            // Zeile VOR take_output() lesen (take_output konsumiert die VM).
            let line = machine.error_line();
            // WP A: `EXIT(code)` wickelt die VM ueber denselben Fehler-Kanal ab
            // wie die Stop-Signale, ist aber KEIN Fehler -- kein
            // "Laufzeitfehler" auf stderr, sondern nur der Rueckgabewert.
            // Ebenfalls vor take_output() lesen.
            let exit = machine.exit_code();
            let von_throw = machine.fehler_von_throw();
            // Bei Laufzeitfehler trotzdem bisherige Ausgabe zeigen.
            let out = machine.take_output();
            let stdout = std::io::stdout();
            let mut h = stdout.lock();
            let _ = h.write_all(out.as_bytes());
            let _ = h.flush();
            if let Some(code) = exit {
                return ExitCode::from(code as u8);
            }
            // Ein THROW-Text gehoert dem Programm: nicht uebersetzt (D6).
            let e = if von_throw { e } else { meldung::t(&crate::vm::namen_einsetzen(&crate::vm::mit_signatur(&e), &schreibweisen)) };
            // Der Ort vorn wie bei jeder anderen Meldung ("x.dh:3:
            // Compile-Fehler: ..."); bis 2026.54 "Laufzeitfehler in x.dh:3:"
            // (Bericht 2, D7).
            let art = meldung::wort("Laufzeitfehler", "Runtime error");
            if line != 0 {
                let wo = preprocess::lauf_stelle(line)
                    .unwrap_or_else(|| format!("{}:{}", source_label, line));
                eprintln!("{}: {}: {}", wo, art, e);
            } else {
                eprintln!("{}: {}: {}", source_label, art, e);
            }
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{eingebettetes_dhc_in, ist_quelldatei, PAYLOAD_MAGIC};

    // --- ziel = ziel + e: verschmolzene Befehle und BYREF-Leihe ------------

    /// Alle Befehle des Programms (Hauptprogramm, Funktionen, Methoden).
    fn befehle(quelle: &str) -> Vec<(String, u16)> {
        let prog = super::compile_source_programm(quelle, std::path::Path::new("."), "t.dh")
            .unwrap_or_else(|_| panic!("uebersetzt nicht"));
        let mut v: Vec<(String, u16)> = prog.main.code.iter().map(|i| ("main".to_string(), i.op)).collect();
        for f in &prog.functions { v.extend(f.code.iter().map(|i| (f.name.clone(), i.op))); }
        for c in prog.classes.values() {
            for (n, m) in &c.methods { v.extend(m.code.iter().map(|i| (n.clone(), i.op))); }
        }
        v
    }
    fn hat(b: &[(String, u16)], wo: &str, o: u16) -> bool { b.iter().any(|(n, x)| n.eq_ignore_ascii_case(wo) && *x == o) }

    #[test]
    fn anhaengen_an_feld_element_und_map_ist_ein_befehl() {
        use super::model::op;
        let b = befehle(r#"
CLASS K
    DIM text AS STRING
    DIM n AS INTEGER
    SUB m(z AS STRING)
        text = text + z
        n = n + 1
    END SUB
END CLASS
DIM k AS K
k = NEW K()
DIM a[2] AS STRING
DIM m AS MAP OF STRING
k.text = k.text + "x"
a[0] = a[0] + "x"
m["a"] = m["a"] + "x"
"#);
        assert!(hat(&b, "main", op::ADD_STORE_MEMBER));
        assert!(hat(&b, "main", op::ADD_STORE_INDEX));
        assert!(hat(&b, "m", op::ADD_STORE_FIELD));
        // Genau einmal: `n = n + 1` bleibt ADD + STORE_FIELD (der
        // Maschinencode rechnet Zahlenfelder selbst).
        assert_eq!(b.iter().filter(|(_, o)| *o == op::ADD_STORE_FIELD).count(), 1);
    }

    #[test]
    fn zahlen_und_ziele_mit_aufruf_bleiben_beim_alten_weg() {
        use super::model::op;
        let b = befehle(r#"
CLASS K
    DIM n AS INTEGER
END CLASS
DIM k AS K
k = NEW K()
DIM z[2] AS INTEGER
DIM a[2] AS STRING
FUNCTION i() AS INTEGER
    RETURN 0
END FUNCTION
k.n = k.n + 1
z[0] = z[0] + 1
a[i()] = a[i()] + "x"
"#);
        assert!(!hat(&b, "main", op::ADD_STORE_MEMBER));
        assert!(!hat(&b, "main", op::ADD_STORE_INDEX));
    }

    #[test]
    fn byref_leiht_nur_wo_es_niemand_sieht() {
        use super::model::op;
        let b = befehle(r#"
DIM g AS STRING
DIM h AS STRING
SUB anh(BYREF t AS STRING)
    t = t + "x" + STR$(LEN(t))
END SUB
SUB liest(BYREF t AS STRING)
    t = t + h
END SUB
SUB lokal()
    DIM s AS STRING
    anh(s)
    TRY
        anh(s)
    CATCH e
    END TRY
END SUB
SUB global_in_sub()
    anh(g)
END SUB
anh(g)
liest(h)
"#);
        assert!(hat(&b, "main", op::LEIHE_GLOBAL_SLOT));
        assert_eq!(b.iter().filter(|(n, o)| n.eq_ignore_ascii_case("main") && *o == op::LEIHE_GLOBAL_SLOT).count(), 1,
                   "liest(h) nennt h selbst -- keine Leihe");
        assert_eq!(b.iter().filter(|(n, o)| n.eq_ignore_ascii_case("lokal") && *o == op::LEIHE_LOCAL).count(), 1,
                   "im TRY keine Leihe");
        assert!(!hat(&b, "global_in_sub", op::LEIHE_GLOBAL_SLOT), "eine Globale nur im Hauptprogramm");
    }

    #[test]
    fn quelldatei_erkennt_beide_endungen_und_ignoriert_gross_klein() {
        let alt = super::ALTE_QUELL_ENDUNG;                     // ".gb"
        for gut in ["spiel.dh", "SPIEL.DH", "a/b/c.Dh",
                    &format!("alt{alt}"), &format!("ALT{}", alt.to_uppercase())] {
            assert!(ist_quelldatei(gut), "{gut} sollte Quelltext sein");
        }
        // Bytecode und Fremdes duerfen NICHT als Quelle durchgehen -- sonst
        // liefe eine .dhc durch den Compiler statt durch die VM.
        for schlecht in ["spiel.dhc", &format!("spiel{alt}c"), "spiel.dhx", "dh", "spiel.txt"] {
            assert!(!ist_quelldatei(schlecht), "{schlecht} ist keine Quelle");
        }
    }

    /// Baut, was `--export` schreibt: <exe><gbc><laenge><magic>.
    fn bundle(exe: &[u8], dhc: &str) -> Vec<u8> {
        let mut v = exe.to_vec();
        v.extend_from_slice(dhc.as_bytes());
        v.extend_from_slice(&(dhc.len() as u64).to_le_bytes());
        v.extend_from_slice(PAYLOAD_MAGIC);
        v
    }

    #[test]
    fn findet_die_nutzlast_am_dateiende() {
        let b = bundle(b"MZ....exe....", r#"{"main":1}"#);
        assert_eq!(eingebettetes_dhc_in(&b).as_deref(), Some(r#"{"main":1}"#));
    }

    #[test]
    fn findet_sie_auch_hinter_einer_signatur() {
        // Der eigentliche Zweck des Umbaus: signtool haengt den
        // Zertifikatsblock HINTER unseren Footer.
        let mut b = bundle(b"MZ....exe....", r#"{"main":2}"#);
        b.extend_from_slice(&[0u8; 4096]);
        assert_eq!(eingebettetes_dhc_in(&b).as_deref(), Some(r#"{"main":2}"#));
    }

    #[test]
    fn ohne_nutzlast_kein_treffer() {
        assert_eq!(eingebettetes_dhc_in(b"MZ....einfach nur eine exe...."), None);
        assert_eq!(eingebettetes_dhc_in(b"kurz"), None);          // < 16 Bytes
    }

    #[test]
    fn zufaelliges_vorkommen_im_json_verwirrt_nicht() {
        // Die acht Bytes stehen mitten in der Nutzlast -- der ECHTE Footer
        // liegt weiter hinten und muss gewinnen.
        let dhc = format!(r#"{{"s":"{}"}}"#, String::from_utf8_lossy(PAYLOAD_MAGIC));
        let b = bundle(b"MZ....exe....", &dhc);
        assert_eq!(eingebettetes_dhc_in(&b).as_deref(), Some(dhc.as_str()));
    }

    #[test]
    fn ueberspringt_einen_falschen_treffer_im_signaturblock() {
        // Kennung im angehaengten Block, aber mit unbrauchbarer Laenge davor:
        // die Suche darf nicht aufgeben, sondern muss weiter vorne fuendig
        // werden.
        let mut b = bundle(b"MZ....exe....", r#"{"main":3}"#);
        b.extend_from_slice(&u64::MAX.to_le_bytes());   // unmoegliche Laenge
        b.extend_from_slice(PAYLOAD_MAGIC);
        assert_eq!(eingebettetes_dhc_in(&b).as_deref(), Some(r#"{"main":3}"#));
    }
    // --- Export: Datenbanken sind keine Assets ---------------------------
    //
    // bundle_referenced_assets sammelt jede Datei ein, deren Name irgendwo im
    // Quelltext als Zeichenkette steht. Fuer ein Bild ist das richtig; fuer
    // eine Datenbank, die das Programm selbst anlegt, wanderte damit der
    // Datenstand des Entwicklers zum Empfaenger.

    fn temp_ordner(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dhrt_export_test_{name}"));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn sqlite_wird_am_inhalt_erkannt_nicht_am_namen() {
        let d = temp_ordner("erkennung");
        // Eine echte SQLite-Datei faengt mit diesen 16 Bytes an.
        let echt = d.join("daten.irgendwas");
        std::fs::write(&echt, b"SQLite format 3\0und noch mehr").unwrap();
        assert!(super::ist_sqlite_datei(&echt),
                "Endung egal -- der Inhalt entscheidet");

        // Umgekehrt: was .db heisst, muss keine Datenbank sein.
        let getarnt = d.join("keine.db");
        std::fs::write(&getarnt, b"nur Text, kein SQLite").unwrap();
        assert!(!super::ist_sqlite_datei(&getarnt),
                "der Name allein macht keine Datenbank");

        // Zu kurz zum Erkennen -> keine Datenbank (und kein Absturz).
        let kurz = d.join("kurz.db");
        std::fs::write(&kurz, b"SQL").unwrap();
        assert!(!super::ist_sqlite_datei(&kurz));

        // Was es nicht gibt, ist auch keine.
        assert!(!super::ist_sqlite_datei(&d.join("gibtsnicht.db")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn export_ueberspringt_datenbank_nimmt_bild_mit() {
        let d = temp_ordner("auswahl");
        let out = d.join("dist");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(d.join("bild.png"), b"\x89PNG so tun als ob").unwrap();
        std::fs::write(d.join("spiel.db"), b"SQLite format 3\0xxxx").unwrap();
        let quelle = "LOADIMAGE(\"bild.png\")\nDB_OPEN(\"spiel.db\")\n";

        let b = super::bundle_referenced_assets(quelle, &d, &out, false);
        assert_eq!(b.kopiert, vec!["bild.png".to_string()]);
        assert_eq!(b.uebersprungen, vec!["spiel.db".to_string()]);
        assert!(out.join("bild.png").exists());
        assert!(!out.join("spiel.db").exists(), "die Datenbank darf nicht im Bundle liegen");

        // Mit --mit-daten will es der Autor ausdruecklich -- dann kommt sie mit.
        let out2 = d.join("dist2");
        std::fs::create_dir_all(&out2).unwrap();
        let b2 = super::bundle_referenced_assets(quelle, &d, &out2, true);
        assert!(b2.uebersprungen.is_empty());
        assert_eq!(b2.kopiert.len(), 2);
        assert!(out2.join("spiel.db").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn export_kopiert_importierte_quellen_nicht() {
        let d = temp_ordner("importe");
        let out = d.join("dist");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(d.join("helfer.dh"), b"SUB h()\nEND SUB\n").unwrap();
        std::fs::write(d.join("text.txt"), b"hallo").unwrap();
        let quelle = "IMPORT \"helfer.dh\"\n  import \"helfer.dh\"\nPRINT READLINES(\"text.txt\")\n";
        let b = super::bundle_referenced_assets(quelle, &d, &out, false);
        assert_eq!(b.kopiert, vec!["text.txt".to_string()]);
        assert!(!out.join("helfer.dh").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
