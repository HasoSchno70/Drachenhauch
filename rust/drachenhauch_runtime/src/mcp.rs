//! `dhrt mcp` -- ein MCP-Server (Model Context Protocol) fuer KI-Assistenten.
//!
//! Claude, Copilot, Cursor & Co. starten ihn als Kind und sprechen JSON-RPC
//! 2.0 ueber stdin/stdout, eine Nachricht je Zeile (MCP-Transport "stdio").
//! Statt Drachenhauch zu raten, fragt der Assistent die Laufzeit:
//!
//!   guide      der Leitfaden (`dhrt ki`, docs/ki.md)
//!   commands   Befehle nachschlagen (`dhrt ki befehle`), ein genauer Name
//!              mit der ganzen Beschreibung
//!   check      ein Programm uebersetzen ohne es auszufuehren (`dhrt --check`)
//!   run        ein Programm laufen lassen, mit Zeitgrenze; oeffnet es ein
//!              Fenster, endet es nach einer Bildzahl und liefert das
//!              Bildschirmfoto als Bild
//!
//! Die Beschreibungen der Werkzeuge sind englisch (sie sind Schnittstelle
//! fuer das Modell, wie Parameternamen); was die Werkzeuge liefern, spricht
//! die Sprache des Systems wie jedes Werkzeug von dhrt.

use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::meldung::{englisch, wort};

pub const HILFE: &str = "\
dhrt mcp        MCP-Server fuer KI-Assistenten (Model Context Protocol, stdin/stdout):
                Werkzeuge guide, commands, check, run. Eintrag im Assistenten:
                Befehl dhrt, Argument mcp.";
pub const HILFE_EN: &str = "\
dhrt mcp        MCP server for AI assistants (Model Context Protocol, stdin/stdout):
                tools guide, commands, check, run. Entry in the assistant:
                command dhrt, argument mcp.";

/// Die Fassungen des Protokolls, die dieser Server kennt (die neueste zuletzt).
const FASSUNGEN: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];

/// Hoechstens so viele Zeichen je Ausgabestrom im Ergebnis von `run`.
const AUSGABE_MAX: usize = 20_000;

const ANLEITUNG: &str = "Drachenhauch is a BASIC dialect with strict types and classes, for games \
and desktop apps. It differs from QBasic and other BASICs in many places (MID$ and INSTR count from 0, \
INSTR returns -1, `/` always gives FLOAT, commands have new names like IMAGE_LOAD). Read the tool \
`guide` once before writing code, look up commands with `commands` instead of guessing, and run \
`check` on every program you write. `run` executes a program and shows its window as an image.";

fn werkzeuge() -> Value {
    json!([
        {
            "name": "guide",
            "title": "Drachenhauch guide",
            "description": "The guide for writing Drachenhauch code: the language on one page, the rules \
that differ from other BASICs, the three kinds of program (console, game, gui), the modules. \
It belongs to the installed version of the runtime. Read it once before writing code.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "commands",
            "title": "Look up Drachenhauch commands",
            "description": "Look up built-in commands: signature and short description, grouped by module \
with the IMPORT they need. A word is a module name (gui, json, sprite) or part of a command name \
(image_load, key). A word that is exactly a command name also returns its full description.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "words": {"type": "array", "items": {"type": "string"}, "minItems": 1,
                              "description": "Module names or parts of command names."}
                },
                "required": ["words"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "check",
            "title": "Check a Drachenhauch program",
            "description": "Compile a program without running it (dhrt --check): syntax errors, unknown \
names (with a suggestion), type errors and warnings, each with file and line. Give either `code` \
(the source text) or `path` (a .dh file). For `code`, IMPORTs of files are resolved against `dir` \
(default: the working directory of the server).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "code": {"type": "string", "description": "The source text of the program."},
                    "path": {"type": "string", "description": "Path to a .dh file."},
                    "dir": {"type": "string", "description": "Folder for relative IMPORTs of `code`."}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "run",
            "title": "Run a Drachenhauch program",
            "description": "Run a program with dhrt run and return its exit code, output and errors. \
Give either `code` (run in an empty temporary folder) or `path` (a .dh file; it runs in its own \
folder, so relative IMPORTs and assets work). A program that opens a window ends after `frames` \
frames (default 60) and the last frame comes back as an image. The program cannot read the \
keyboard or the mouse; INPUT reads from `input`. It is stopped after `timeout` seconds.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "code": {"type": "string", "description": "The source text of the program."},
                    "path": {"type": "string", "description": "Path to a .dh file."},
                    "args": {"type": "array", "items": {"type": "string"},
                             "description": "Arguments for the program (ARG$(n))."},
                    "input": {"type": "string", "description": "Text for INPUT, one answer per line."},
                    "frames": {"type": "integer", "minimum": 1, "maximum": 3600,
                               "description": "Frames before a window program ends (default 60)."},
                    "timeout": {"type": "number", "minimum": 1, "maximum": 300,
                                "description": "Seconds before the program is stopped (default 20)."}
                }
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        }
    ])
}

/// Ein Ergebnis aus Text (und Bildern).
fn ergebnis(inhalt: Vec<Value>, fehler: bool) -> Value {
    json!({"content": inhalt, "isError": fehler})
}

fn text(t: impl Into<String>) -> Value {
    json!({"type": "text", "text": t.into()})
}

fn arg_text(args: &Value, k: &str) -> Option<String> {
    args.get(k).and_then(|v| v.as_str()).map(String::from)
}

// ------------------------------------------------------------------ guide

fn guide() -> Value {
    ergebnis(vec![text(crate::ki::leitfaden())], false)
}

// --------------------------------------------------------------- commands

fn commands(args: &Value) -> Value {
    let woerter: Vec<String> = args.get("words").and_then(|w| w.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    if woerter.is_empty() {
        return ergebnis(vec![text(wort("commands: mindestens ein Wort angeben (Modul oder Teil eines Namens)",
                                       "commands: give at least one word (a module or part of a name)"))], true);
    }
    // Ein genauer Name bringt seine ganze Beschreibung; die uebrigen Woerter
    // suchen wie `dhrt ki befehle` (Modul oder Teil des Namens) -- `mid$`
    // soll nicht alle MIDI-Befehle mitbringen.
    let mut teile = Vec::new();
    let mut suche = Vec::new();
    for w in &woerter {
        let modul = crate::preprocess::ist_eingebautes_modul(&w.to_lowercase());
        match crate::ki::genau(w) {
            Some((name, sig)) if !modul => {
                let doku = crate::lsp::builtin_doku(name.trim_end_matches('$')).map(|(_, d)| d).unwrap_or_default();
                teile.push(format!("## {}\n\n{}\n\n{}", name, sig, doku.trim()).trim_end().to_string());
            }
            _ => suche.push(w.clone()),
        }
    }
    if !suche.is_empty() {
        let (liste, zahl) = crate::ki::liste(&suche, true);
        if zahl == 0 && teile.is_empty() {
            let m = crate::meldung::t(&format!("dhrt ki: kein Befehl passt zu {}", suche.join(" ")));
            return ergebnis(vec![text(m)], true);
        }
        if zahl > 0 { teile.insert(0, liste.trim_end().to_string()); }
    }
    ergebnis(vec![text(teile.join("\n\n"))], false)
}

// ------------------------------------------------------------------ check

/// Die Befunde von `--check` als Zeilen "datei:zeile: art: meldung".
fn befunde_text(diags: &[Value], label: &str) -> String {
    let mut t = String::new();
    for d in diags {
        let datei = d.get("file").and_then(|f| f.as_str())
            .map(|f| Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| f.to_string()))
            .unwrap_or_else(|| label.to_string());
        let zeile = d.get("line").and_then(|l| l.as_u64()).unwrap_or(0);
        let art = d.get("severity").and_then(|s| s.as_str()).unwrap_or("error");
        let art = match art {
            "error" => wort("Fehler", "error"),
            "warning" => wort("Warnung", "warning"),
            _ => wort("Hinweis", "hint"),
        };
        let m = d.get("message").and_then(|m| m.as_str()).unwrap_or("");
        t.push_str(&format!("{}:{}: {}: {}\n", datei, zeile, art, m));
    }
    t
}

fn check(args: &Value) -> Value {
    let (quelle, basis, label) = match (arg_text(args, "code"), arg_text(args, "path")) {
        (Some(code), None) => {
            let basis = arg_text(args, "dir").map(PathBuf::from)
                .or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
            (code, basis, "code.dh".to_string())
        }
        (None, Some(pfad)) => match std::fs::read_to_string(&pfad) {
            Ok(q) => {
                let p = Path::new(&pfad);
                let basis = p.parent().map(|d| d.to_path_buf()).filter(|d| !d.as_os_str().is_empty())
                    .unwrap_or_else(|| PathBuf::from("."));
                let label = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(pfad.clone());
                (q, basis, label)
            }
            Err(e) => {
                let m = crate::meldung::t(&format!("Kann '{}' nicht lesen: {}", pfad, e));
                return ergebnis(vec![text(m)], true);
            }
        },
        _ => return ergebnis(vec![text(wort("check: entweder code oder path angeben",
                                            "check: give either code or path"))], true),
    };
    let diags = crate::check_text(&quelle, &basis, &label);
    if diags.is_empty() {
        return ergebnis(vec![text(wort("Keine Befunde: das Programm uebersetzt.", "No problems: the program compiles."))], false);
    }
    let fehler = diags.iter().any(|d| d.get("severity").and_then(|s| s.as_str()).unwrap_or("error") == "error");
    ergebnis(vec![text(befunde_text(&diags, &label))], fehler)
}

// -------------------------------------------------------------------- run

/// Ein Ordner nur fuer einen Lauf mit `code`; weg, wenn der Wert faellt.
struct Lauf {
    ordner: PathBuf,
    weg: bool,
}

impl Drop for Lauf {
    fn drop(&mut self) {
        if self.weg { let _ = std::fs::remove_dir_all(&self.ordner); }
    }
}

fn kuerzen(s: &str) -> String {
    if s.chars().count() <= AUSGABE_MAX { return s.to_string(); }
    let mut t: String = s.chars().take(AUSGABE_MAX).collect();
    t.push_str(&wort("\n... (gekuerzt)", "\n... (cut)"));
    t
}

fn lesen_im_faden<R: Read + Send + 'static>(r: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut v = Vec::new();
        if let Some(mut r) = r { let _ = r.read_to_end(&mut v); }
        v
    })
}

fn run(args: &Value, nummer: u64) -> Value {
    let bilder = args.get("frames").and_then(|f| f.as_u64()).unwrap_or(60).clamp(1, 3600);
    let frist = args.get("timeout").and_then(|f| f.as_f64()).unwrap_or(20.0).clamp(1.0, 300.0);
    let prog_args: Vec<String> = args.get("args").and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();

    // Ein eigener Ordner je Lauf: dort liegt das Bildschirmfoto, bei `code`
    // auch das Programm.
    let ordner = std::env::temp_dir().join(format!("dhrt-mcp-{}-{}", std::process::id(), nummer));
    if let Err(e) = std::fs::create_dir_all(&ordner) {
        return ergebnis(vec![text(format!("run: {}: {}", ordner.display(), e))], true);
    }
    let lauf = Lauf { ordner: ordner.clone(), weg: true };
    let programm = match (arg_text(args, "code"), arg_text(args, "path")) {
        (Some(code), None) => {
            let p = ordner.join("main.dh");
            if let Err(e) = std::fs::write(&p, code) {
                return ergebnis(vec![text(format!("run: {}: {}", p.display(), e))], true);
            }
            p
        }
        (None, Some(pfad)) => {
            let p = PathBuf::from(&pfad);
            if !p.is_file() {
                let m = crate::meldung::t(&format!("Kann '{}' nicht lesen: {}", pfad,
                                                    wort("die Datei gibt es nicht", "the file does not exist")));
                return ergebnis(vec![text(m)], true);
            }
            p
        }
        _ => return ergebnis(vec![text(wort("run: entweder code oder path angeben",
                                            "run: give either code or path"))], true),
    };
    let foto = lauf.ordner.join("bild.png");

    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("dhrt"));
    let mut c = std::process::Command::new(exe);
    c.arg("run").arg(&programm);
    if !prog_args.is_empty() { c.arg("--").args(&prog_args); }
    c.current_dir(&lauf.ordner)
        .env("DHRT_FRAMES", bilder.to_string())
        .env("DHRT_SCREENSHOT", &foto)
        .env_remove("DHRT_CONTACT")
        // Kein Fenster nimmt dem Nutzer Tastatur, Maus oder Zwischenablage.
        .env("DHRT_NO_INPUT", "1")
        .env("DHRT_CLIPBOARD", "privat")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut kind = match c.spawn() {
        Ok(k) => k,
        Err(e) => return ergebnis(vec![text(format!("run: {}", e))], true),
    };
    if let Some(mut ein) = kind.stdin.take() {
        let eingabe = arg_text(args, "input").unwrap_or_default();
        // In einem eigenen Faden: ein Programm, das nicht liest, liesse ein
        // langes `input` sonst im vollen Rohr haengen.
        std::thread::spawn(move || { let _ = ein.write_all(eingabe.as_bytes()); });
    }
    let aus = lesen_im_faden(kind.stdout.take());
    let err = lesen_im_faden(kind.stderr.take());
    let start = Instant::now();
    let mut abgebrochen = false;
    let code = loop {
        match kind.try_wait() {
            Ok(Some(s)) => break s.code(),
            Ok(None) => {}
            Err(_) => break None,
        }
        if start.elapsed().as_secs_f64() > frist {
            let _ = kind.kill();
            let _ = kind.wait();
            abgebrochen = true;
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let stdout = String::from_utf8_lossy(&aus.join().unwrap_or_default()).replace("\r\n", "\n");
    let stderr = String::from_utf8_lossy(&err.join().unwrap_or_default()).replace("\r\n", "\n");

    let mut t = String::new();
    if abgebrochen {
        t.push_str(&if englisch() { format!("stopped after {} s (timeout)\n", frist) }
                    else { format!("nach {} s abgebrochen (Zeitgrenze)\n", frist) });
    } else {
        t.push_str(&format!("{} {}\n", wort("Rueckgabe", "exit code"), code.map(|c| c.to_string()).unwrap_or_else(|| "?".into())));
    }
    t.push_str(&format!("--- stdout ---\n{}", kuerzen(&stdout)));
    if !stdout.is_empty() && !stdout.ends_with('\n') { t.push('\n'); }
    if !stderr.trim().is_empty() {
        t.push_str(&format!("--- stderr ---\n{}", kuerzen(&stderr)));
        if !stderr.ends_with('\n') { t.push('\n'); }
    }
    let mut inhalt = vec![text(t)];
    if let Ok(png) = std::fs::read(&foto) {
        inhalt.push(json!({"type": "image", "data": crate::builtins::b64_encode(&png), "mimeType": "image/png"}));
    }
    let fehler = abgebrochen || code != Some(0);
    drop(lauf);
    ergebnis(inhalt, fehler)
}

// ---------------------------------------------------------------- Server

/// Der Server ohne Ein- und Ausgabe: eine Nachricht hinein, die Antwort
/// (oder keine, bei einer Mitteilung) heraus.
#[derive(Default)]
pub struct Server {
    laeufe: u64,
}

fn rpc_fehler(id: &Value, code: i64, m: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": m}})
}

impl Server {
    pub fn nachricht(&mut self, n: &Value) -> Option<Value> {
        if let Some(a) = n.as_array() {
            // Ein Stapel (2025-03-26): je Anfrage eine Antwort.
            let aus: Vec<Value> = a.iter().filter_map(|x| self.nachricht(x)).collect();
            return if aus.is_empty() { None } else { Some(Value::Array(aus)) };
        }
        let id = n.get("id").cloned();
        let methode = n.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = n.get("params").cloned().unwrap_or(json!({}));
        // Ohne id ist es eine Mitteilung (notifications/initialized ...)
        // oder eine Antwort -- beides will keine Antwort.
        let id = id?;
        let r = match methode {
            "initialize" => {
                let gewuenscht = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or("");
                let fassung = if FASSUNGEN.contains(&gewuenscht) { gewuenscht } else { FASSUNGEN[FASSUNGEN.len() - 1] };
                json!({
                    "protocolVersion": fassung,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "drachenhauch", "title": "Drachenhauch", "version": crate::paket::kennung_anzeigen(&crate::paket::bau_kennung())},
                    "instructions": ANLEITUNG,
                })
            }
            "ping" => json!({}),
            "tools/list" => json!({"tools": werkzeuge()}),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match name {
                    "guide" => guide(),
                    "commands" => commands(&args),
                    "check" => check(&args),
                    "run" => { self.laeufe += 1; run(&args, self.laeufe) }
                    _ => return Some(rpc_fehler(&id, -32602, &format!("unknown tool: {}", name))),
                }
            }
            _ => return Some(rpc_fehler(&id, -32601, &format!("method not found: {}", methode))),
        };
        Some(json!({"jsonrpc": "2.0", "id": id, "result": r}))
    }
}

pub fn main(args: &[String]) -> std::process::ExitCode {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", wort(HILFE, HILFE_EN));
        return std::process::ExitCode::SUCCESS;
    }
    let mut server = Server::default();
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    for zeile in stdin.lock().lines() {
        let Ok(zeile) = zeile else { break };
        if zeile.trim().is_empty() { continue; }
        let antwort = match serde_json::from_str::<Value>(&zeile) {
            Ok(n) => server.nachricht(&n),
            Err(e) => Some(rpc_fehler(&Value::Null, -32700, &format!("parse error: {}", e))),
        };
        if let Some(a) = antwort {
            let mut o = stdout.lock();
            // Eine Nachricht je Zeile: serde schreibt ohne Umbruch.
            let _ = writeln!(o, "{}", a);
            let _ = o.flush();
        }
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frage(s: &mut Server, id: i64, methode: &str, params: Value) -> Value {
        s.nachricht(&json!({"jsonrpc": "2.0", "id": id, "method": methode, "params": params})).expect("Antwort")
    }

    #[test]
    fn initialize_nimmt_eine_bekannte_fassung_sonst_die_neueste() {
        let mut s = Server::default();
        let r = frage(&mut s, 1, "initialize", json!({"protocolVersion": "2024-11-05"}));
        assert_eq!(r["result"]["protocolVersion"], "2024-11-05");
        let r = frage(&mut s, 2, "initialize", json!({"protocolVersion": "1999-01-01"}));
        assert_eq!(r["result"]["protocolVersion"], FASSUNGEN[FASSUNGEN.len() - 1]);
        assert!(r["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn mitteilungen_bekommen_keine_antwort() {
        let mut s = Server::default();
        assert!(s.nachricht(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
    }

    #[test]
    fn werkzeuge_haben_ein_schema() {
        let mut s = Server::default();
        let r = frage(&mut s, 1, "tools/list", json!({}));
        let namen: Vec<&str> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(namen, ["guide", "commands", "check", "run"]);
        for t in r["result"]["tools"].as_array().unwrap() {
            assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
        }
    }

    #[test]
    fn unbekannte_methode_und_unbekanntes_werkzeug_sind_protokollfehler() {
        let mut s = Server::default();
        assert_eq!(frage(&mut s, 1, "gibtsnicht", json!({}))["error"]["code"], -32601);
        assert_eq!(frage(&mut s, 2, "tools/call", json!({"name": "gibtsnicht"}))["error"]["code"], -32602);
    }

    #[test]
    fn check_meldet_zeile_und_kennt_sauberes() {
        let mut s = Server::default();
        let r = frage(&mut s, 1, "tools/call", json!({"name": "check", "arguments": {"code": "PRINT 1\nPRNT 2\n"}}));
        assert_eq!(r["result"]["isError"], true);
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().starts_with("code.dh:2:"), "{}", r);
        let r = frage(&mut s, 2, "tools/call", json!({"name": "check", "arguments": {"code": "PRINT 1\n"}}));
        assert_eq!(r["result"]["isError"], false);
    }

    #[test]
    fn commands_mit_genauem_namen_bringt_die_beschreibung() {
        let mut s = Server::default();
        let r = frage(&mut s, 1, "tools/call", json!({"name": "commands", "arguments": {"words": ["mid$"]}}));
        let t = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(t.contains("## MID$"), "{}", t);
        let r = frage(&mut s, 2, "tools/call", json!({"name": "commands", "arguments": {"words": []}}));
        assert_eq!(r["result"]["isError"], true);
    }
}
