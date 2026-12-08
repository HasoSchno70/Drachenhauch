//! `dhrt dap` -- der Debugger fuer Editoren, die das Debug Adapter Protocol
//! sprechen (VS Code, Neovim mit nvim-dap, Zed, JetBrains, Emacs dape).
//!
//! Ein Uebersetzer, kein zweiter Debugger: `dhrt dap` spricht DAP auf
//! stdin/stdout (Content-Length-Rahmen wie `dhrt lsp`) und startet das
//! Programm als Kind mit `dhrt debug` (JSON-Zeilen, docs/ide.md). Was die
//! IDE kann -- Haltepunkte mit Bedingung, Trefferzahl und Protokolltext,
//! Schritte, Pause, Variablen samt Kindern, Ausdruecke, Werte setzen,
//! Halt an einem Laufzeitfehler, INPUT --, kann so jeder DAP-Editor. Das
//! Kind behaelt seinen stdout fuer die Ereignisse; die Ausgabe des Programms
//! kommt dort als `output` an, nie roh auf den DAP-Kanal.
//!
//! Die Uebersetzung (`Adapter`) ist rein: sie bekommt eine DAP-Nachricht
//! oder ein Ereignis des Kindes und liefert, was zu tun ist (`Tun`). Den
//! Prozess, die Faeden und die Rahmung macht `main`. So prueft
//! `cargo test` die Regeln ohne Kind und ohne Editor; den echten Weg prueft
//! `tests/pruef/werkzeugkette/dhrt_dap.dhtest`.
//!
//! Zwei Stellen, an denen DAP und `dhrt debug` verschieden denken:
//! * `dhrt debug` haelt immer vor der ersten Zeile. Erst dort schickt der
//!   Adapter die Haltepunkte und wartet auf die Antwort -- steht einer genau
//!   hier (oder `stopOnEntry`), bleibt das Programm stehen, sonst laeuft es
//!   weiter. Der Editor sieht diesen Halt sonst nie.
//! * Die Locals kennt `dhrt debug` nur fuer die innerste Funktion; aeussere
//!   Rahmen zeigen darum nur die Globalen.

use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Was der Adapter nach einer Nachricht tun will.
#[derive(Debug, PartialEq)]
pub enum Tun {
    /// Eine DAP-Nachricht an den Editor (`seq` setzt `main`).
    Dap(Value),
    /// Ein Kommando an `dhrt debug`.
    Kind(Value),
    /// `dhrt debug <programm> -- <args>` starten.
    Starten { programm: String, args: Vec<String> },
    /// Das Kind beenden (nach `stop`, falls es nicht selbst geht) und dann
    /// selbst aufhoeren.
    Ende,
}

#[derive(Clone, Debug)]
struct Haltepunkt {
    id: i64,
    zeile: u64,
    bedingung: Option<String>,
    treffer: Option<String>,
    log: Option<String>,
}

#[derive(Default)]
pub struct Adapter {
    /// Haltepunkte je Datei, wie der Editor sie schickt (Pfad -> Liste).
    haltepunkte: BTreeMap<String, Vec<Haltepunkt>>,
    naechste_id: i64,
    /// Die ids in der Reihenfolge des letzten `set-breakpoints` -- die
    /// Antwort `breakpoints` des Kindes kommt in derselben Reihenfolge.
    gesendet: Vec<(i64, String)>,
    /// Wo jeder Haltepunkt wirklich haelt: id -> (Datei, Zeile).
    echt: HashMap<i64, (String, u64)>,
    programm_ordner: PathBuf,
    gestartet: bool,
    konfiguriert: bool,
    stop_on_entry: bool,
    ohne_debug: bool,
    /// Der Halt vor der ersten Zeile, solange er noch nicht entschieden ist.
    erster_halt: Option<Value>,
    erster_erledigt: bool,
    warte_auf_antwort: bool,
    /// Der letzte Halt (`paused`): Stapel, Locals, Globale.
    halt: Option<Value>,
    angehalten: bool,
    /// Grund des naechsten Halts, wenn ihn ein Schritt oder `pause` ausloest.
    grund: Option<&'static str>,
    /// Kinder-Listen der Variablen: Verweis -> Liste von {name, value, type, children}.
    verweise: HashMap<i64, Vec<Value>>,
    naechster_verweis: i64,
    /// Offene `evaluate`/`setVariable`: id des Kommandos -> Anfrage.
    offen: VecDeque<(i64, Value)>,
    eingabe_wartet: bool,
    beendet: bool,
}

fn englisch() -> bool { crate::meldung::englisch() }

fn antwort(req: &Value, ok: bool, body: Value) -> Tun {
    Tun::Dap(json!({
        "type": "response", "request_seq": req.get("seq").cloned().unwrap_or(json!(0)),
        "success": ok, "command": req.get("command").cloned().unwrap_or(json!("")), "body": body,
    }))
}

fn fehler(req: &Value, text: &str) -> Tun {
    Tun::Dap(json!({
        "type": "response", "request_seq": req.get("seq").cloned().unwrap_or(json!(0)),
        "success": false, "command": req.get("command").cloned().unwrap_or(json!("")),
        "message": text, "body": {"error": {"id": 1, "format": text}},
    }))
}

fn ereignis(name: &str, body: Value) -> Tun {
    Tun::Dap(json!({"type": "event", "event": name, "body": body}))
}

fn ausgabe(kategorie: &str, text: &str) -> Tun {
    ereignis("output", json!({"category": kategorie, "output": text}))
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

/// Trefferbedingung von DAP nach `dhrt debug`: `>5` heisst dort `>=6`
/// (`debugger::treffer_lesen` kennt `>=`, `=`, `%` und die blosse Zahl).
fn treffer_wandeln(s: &str) -> String {
    let t = s.trim();
    if let Some(r) = t.strip_prefix('>') {
        if !r.starts_with('=') {
            if let Ok(n) = r.trim().parse::<u64>() { return format!(">={}", n + 1); }
        }
    }
    t.to_string()
}

impl Adapter {
    pub fn neu() -> Adapter { Adapter { naechste_id: 1, naechster_verweis: 1, ..Default::default() } }

    /// Eine Datei des Kindes als Pfad fuer den Editor: relativ heisst
    /// "neben dem Programm" (dorthin wechselt `dhrt debug`).
    fn pfad(&self, datei: &str) -> String {
        let p = Path::new(datei);
        let voll = if p.is_absolute() || self.programm_ordner.as_os_str().is_empty() { p.to_path_buf() } else { self.programm_ordner.join(p) };
        crate::strip_extended_prefix(std::fs::canonicalize(&voll).unwrap_or(voll)).display().to_string()
    }

    fn gleiche_datei(&self, a: &str, b: &str) -> bool {
        crate::debugger::vergleichbar(&self.pfad(a)) == crate::debugger::vergleichbar(&self.pfad(b))
    }

    fn haltepunkte_kommando(&mut self) -> Tun {
        self.gesendet.clear();
        let mut liste = Vec::new();
        if !self.ohne_debug {
            for (datei, hps) in &self.haltepunkte {
                for h in hps {
                    let mut b = json!({"file": datei, "line": h.zeile});
                    if let Some(c) = &h.bedingung { b["condition"] = json!(c); }
                    if let Some(t) = &h.treffer { b["hits"] = json!(treffer_wandeln(t)); }
                    if let Some(l) = &h.log { b["log"] = json!(l); }
                    liste.push(b);
                    self.gesendet.push((h.id, datei.clone()));
                }
            }
        }
        Tun::Kind(json!({"cmd": "set-breakpoints", "now": true, "breakpoints": liste}))
    }

    /// Der Halt vor der ersten Zeile: jetzt die Haltepunkte schicken und auf
    /// die Antwort warten (`breakpoints`), dann entscheiden.
    fn ersten_halt_angehen(&mut self) -> Vec<Tun> {
        if self.erster_erledigt || !self.konfiguriert || self.erster_halt.is_none() { return vec![]; }
        self.erster_erledigt = true;
        self.warte_auf_antwort = true;
        vec![self.haltepunkte_kommando()]
    }

    fn halt_melden(&mut self, ev: &Value, grund: &str) -> Vec<Tun> {
        self.halt = Some(ev.clone());
        self.angehalten = true;
        self.verweise.clear();
        self.naechster_verweis = 1;
        let mut body = json!({"reason": grund, "threadId": 1, "allThreadsStopped": true});
        if grund == "exception" {
            let m = text(ev, "message");
            body["text"] = json!(m);
            body["description"] = json!(m);
        }
        vec![ereignis("stopped", body)]
    }

    fn weiter(&mut self, cmd: &str, grund: Option<&'static str>) -> Tun {
        self.angehalten = false;
        self.grund = grund;
        Tun::Kind(json!({"cmd": cmd}))
    }

    fn verweis(&mut self, kinder: Vec<Value>) -> i64 {
        let r = self.naechster_verweis;
        self.naechster_verweis += 1;
        self.verweise.insert(r, kinder);
        r
    }

    fn variablen(&mut self, liste: &[Value]) -> Vec<Value> {
        let mut aus = Vec::new();
        for v in liste {
            let kinder = v.get("children").and_then(|c| c.as_array()).cloned().unwrap_or_default();
            let r = if kinder.is_empty() { 0 } else { self.verweis(kinder) };
            aus.push(json!({"name": text(v, "name"), "value": text(v, "value"), "type": text(v, "type"),
                            "variablesReference": r}));
        }
        aus
    }

    /// Eine Nachricht des Editors.
    pub fn dap(&mut self, req: &Value) -> Vec<Tun> {
        if req.get("type").and_then(|t| t.as_str()) != Some("request") { return vec![]; }
        let args = req.get("arguments").cloned().unwrap_or(json!({}));
        match req.get("command").and_then(|c| c.as_str()).unwrap_or("") {
            "initialize" => vec![
                antwort(req, true, json!({
                    "supportsConfigurationDoneRequest": true,
                    "supportsConditionalBreakpoints": true,
                    "supportsHitConditionalBreakpoints": true,
                    "supportsLogPoints": true,
                    "supportsEvaluateForHovers": true,
                    "supportsSetVariable": true,
                    "supportsTerminateRequest": true,
                    "exceptionBreakpointFilters": [],
                })),
                ereignis("initialized", json!({})),
            ],
            "launch" => {
                let programm = text(&args, "program");
                if programm.is_empty() {
                    return vec![fehler(req, if englisch() { "launch: \"program\" is missing (the .dh file to debug)" }
                                            else { "launch: \"program\" fehlt (die .dh-Datei, die laufen soll)" })];
                }
                let voll = crate::strip_extended_prefix(std::fs::canonicalize(&programm).unwrap_or_else(|_| PathBuf::from(&programm)));
                if !voll.is_file() {
                    let m = if englisch() { format!("launch: {} does not exist", programm) } else { format!("launch: {} gibt es nicht", programm) };
                    return vec![fehler(req, &m)];
                }
                self.programm_ordner = voll.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                self.stop_on_entry = args.get("stopOnEntry").and_then(|v| v.as_bool()).unwrap_or(false);
                self.ohne_debug = args.get("noDebug").and_then(|v| v.as_bool()).unwrap_or(false);
                let prog_args: Vec<String> = args.get("args").and_then(|a| a.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                self.gestartet = true;
                vec![Tun::Starten { programm: voll.display().to_string(), args: prog_args }, antwort(req, true, json!({}))]
            }
            "setBreakpoints" => {
                let datei = args.get("source").map(|s| text(s, "path")).unwrap_or_default();
                let mut neu = Vec::new();
                let mut body = Vec::new();
                for b in args.get("breakpoints").and_then(|b| b.as_array()).cloned().unwrap_or_default() {
                    let zeile = b.get("line").and_then(|l| l.as_u64()).unwrap_or(0);
                    let opt = |k: &str| b.get(k).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()).map(String::from);
                    let id = self.naechste_id;
                    self.naechste_id += 1;
                    neu.push(Haltepunkt { id, zeile, bedingung: opt("condition"), treffer: opt("hitCondition"), log: opt("logMessage") });
                    body.push(json!({"id": id, "verified": true, "line": zeile}));
                }
                if neu.is_empty() { self.haltepunkte.remove(&datei); } else { self.haltepunkte.insert(datei, neu); }
                let mut aus = vec![antwort(req, true, json!({"breakpoints": body}))];
                if self.erster_erledigt && !self.beendet { aus.push(self.haltepunkte_kommando()); }
                aus
            }
            "setExceptionBreakpoints" => vec![antwort(req, true, json!({}))],
            "configurationDone" => {
                self.konfiguriert = true;
                let mut aus = vec![antwort(req, true, json!({}))];
                aus.extend(self.ersten_halt_angehen());
                aus
            }
            "threads" => vec![antwort(req, true, json!({"threads": [{"id": 1, "name": "Drachenhauch"}]}))],
            "stackTrace" => {
                let stapel = self.halt.as_ref().and_then(|h| h.get("stack")).and_then(|s| s.as_array()).cloned().unwrap_or_default();
                let rahmen: Vec<Value> = stapel.iter().enumerate().map(|(i, r)| {
                    let pfad = self.pfad(&text(r, "file"));
                    let name = Path::new(&pfad).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let n = text(r, "name");
                    // Das Hauptprogramm heisst im Stapel `__main__`.
                    json!({"id": i, "name": if n.is_empty() || n == "__main__" {(if englisch() { "(main program)" } else { "(Hauptprogramm)" }).to_string() } else { n },
                           "line": r.get("line").cloned().unwrap_or(json!(0)), "column": 1,
                           "source": {"name": name, "path": pfad}})
                }).collect();
                vec![antwort(req, true, json!({"stackFrames": rahmen, "totalFrames": stapel.len()}))]
            }
            "scopes" => {
                let rahmen = args.get("frameId").and_then(|f| f.as_i64()).unwrap_or(0);
                let halt = self.halt.clone().unwrap_or(json!({}));
                let liste = |k: &str| halt.get(k).and_then(|l| l.as_array()).cloned().unwrap_or_default();
                let mut scopes = Vec::new();
                if rahmen == 0 {
                    let r = self.verweis(liste("locals"));
                    scopes.push(json!({"name": if englisch() { "Locals" } else { "Lokal" }, "presentationHint": "locals",
                                       "variablesReference": r, "expensive": false}));
                }
                let r = self.verweis(liste("globals"));
                scopes.push(json!({"name": if englisch() { "Globals" } else { "Global" }, "variablesReference": r, "expensive": false}));
                vec![antwort(req, true, json!({"scopes": scopes}))]
            }
            "variables" => {
                let r = args.get("variablesReference").and_then(|v| v.as_i64()).unwrap_or(0);
                let liste = self.verweise.get(&r).cloned().unwrap_or_default();
                let vars = self.variablen(&liste);
                vec![antwort(req, true, json!({"variables": vars}))]
            }
            "continue" => {
                if !self.angehalten { return vec![antwort(req, true, json!({"allThreadsContinued": true}))]; }
                vec![self.weiter("continue", None), antwort(req, true, json!({"allThreadsContinued": true}))]
            }
            "next" | "stepIn" | "stepOut" => {
                if !self.angehalten { return vec![antwort(req, true, json!({}))]; }
                let cmd = match req["command"].as_str().unwrap_or("") { "next" => "step-over", "stepIn" => "step-into", _ => "step-out" };
                vec![self.weiter(cmd, Some("step")), antwort(req, true, json!({}))]
            }
            "pause" => {
                self.grund = Some("pause");
                vec![Tun::Kind(json!({"cmd": "pause"})), antwort(req, true, json!({}))]
            }
            "evaluate" => {
                let ausdruck = text(&args, "expression");
                let kontext = text(&args, "context");
                if self.eingabe_wartet && kontext == "repl" {
                    self.eingabe_wartet = false;
                    return vec![Tun::Kind(json!({"cmd": "input", "text": ausdruck})),
                                antwort(req, true, json!({"result": "", "variablesReference": 0}))];
                }
                if !self.angehalten {
                    return vec![fehler(req, if englisch() { "Expressions are evaluated only while the program is paused." }
                                            else { "Ausdruecke gibt es nur, solange das Programm steht." })];
                }
                let id = req.get("seq").and_then(|s| s.as_i64()).unwrap_or(0);
                self.offen.push_back((id, req.clone()));
                vec![Tun::Kind(json!({"cmd": "eval", "expr": ausdruck, "id": id}))]
            }
            "setVariable" => {
                let r = args.get("variablesReference").and_then(|v| v.as_i64()).unwrap_or(0);
                // Nur die obersten Listen (Lokal, Global): `set` kennt keine
                // Felder von Objekten.
                let halt = self.halt.clone().unwrap_or(json!({}));
                let oben = ["locals", "globals"].iter().any(|k| {
                    halt.get(*k).and_then(|l| l.as_array()).map(|l| Some(l) == self.verweise.get(&r)).unwrap_or(false)
                });
                if !self.angehalten || !oben {
                    return vec![fehler(req, if englisch() { "Only a local or global variable can be set while paused." }
                                            else { "Setzen geht nur fuer eine lokale oder globale Variable im Halt." })];
                }
                let id = req.get("seq").and_then(|s| s.as_i64()).unwrap_or(0);
                self.offen.push_back((id, req.clone()));
                vec![Tun::Kind(json!({"cmd": "set", "name": text(&args, "name"), "value": text(&args, "value")}))]
            }
            "disconnect" | "terminate" => {
                let mut aus = Vec::new();
                if self.gestartet && !self.beendet { aus.push(Tun::Kind(json!({"cmd": "stop"}))); }
                aus.push(antwort(req, true, json!({})));
                if req["command"] == "disconnect" || !self.gestartet || self.beendet {
                    if !self.beendet { aus.push(ereignis("terminated", json!({}))); }
                    self.beendet = true;
                    aus.push(Tun::Ende);
                }
                aus
            }
            andere => {
                let m = if englisch() { format!("dhrt dap: unknown request {}", andere) } else { format!("dhrt dap: unbekannte Anfrage {}", andere) };
                vec![fehler(req, &m)]
            }
        }
    }

    /// Ein Ereignis von `dhrt debug`.
    pub fn kind(&mut self, ev: &Value) -> Vec<Tun> {
        match ev.get("event").and_then(|e| e.as_str()).unwrap_or("") {
            "paused" => {
                if !self.erster_erledigt && self.erster_halt.is_none() && text(ev, "reason") != "error" {
                    self.erster_halt = Some(ev.clone());
                    return self.ersten_halt_angehen();
                }
                if text(ev, "reason") == "error" { return self.halt_melden(ev, "exception"); }
                let grund = self.grund.take().unwrap_or("breakpoint");
                self.halt_melden(ev, grund)
            }
            "breakpoints" => {
                let liste = ev.get("breakpoints").and_then(|b| b.as_array()).cloned().unwrap_or_default();
                let mut aus = Vec::new();
                self.echt.clear();
                for (i, b) in liste.iter().enumerate() {
                    let (id, datei) = match self.gesendet.get(i) { Some(x) => x.clone(), None => continue };
                    let ok = b.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
                    let zeile = b.get("actual").and_then(|v| v.as_u64()).filter(|z| *z > 0)
                        .or_else(|| b.get("line").and_then(|v| v.as_u64())).unwrap_or(0);
                    if ok { self.echt.insert(id, (datei.clone(), zeile)); }
                    let mut bp = json!({"id": id, "verified": ok, "line": zeile, "source": {"path": datei}});
                    if !ok {
                        bp["message"] = json!(if englisch() { "No code of the program at or below this line" }
                                              else { "In und unter dieser Zeile steht kein Code des Programms" });
                    }
                    aus.push(ereignis("breakpoint", json!({"reason": "changed", "breakpoint": bp})));
                }
                if self.warte_auf_antwort {
                    self.warte_auf_antwort = false;
                    let halt = self.erster_halt.take().unwrap_or(json!({}));
                    let (hd, hz) = (text(&halt, "file"), halt.get("line").and_then(|l| l.as_u64()).unwrap_or(0));
                    let hier = self.echt.values().any(|(d, z)| *z == hz && self.gleiche_datei(d, &hd));
                    if self.stop_on_entry && !self.ohne_debug {
                        aus.extend(self.halt_melden(&halt, "entry"));
                    } else if hier {
                        aus.extend(self.halt_melden(&halt, "breakpoint"));
                    } else {
                        aus.push(self.weiter("continue", None));
                    }
                }
                aus
            }
            "output" => vec![ausgabe("stdout", &text(ev, "text"))],
            "log" => vec![ausgabe("console", &format!("{}\n", text(ev, "text")))],
            "input" => {
                self.eingabe_wartet = true;
                vec![ausgabe("console", if englisch() { "The program waits in INPUT -- type the answer in the debug console.\n" }
                                        else { "Das Programm wartet in INPUT -- die Antwort in die Debugkonsole tippen.\n" })]
            }
            "eval-result" | "eval-error" | "set-result" | "set-error" => {
                let req = match self.offen.pop_front() { Some((_, r)) => r, None => return vec![] };
                let ok = ev["event"].as_str().map(|e| e.ends_with("result")).unwrap_or(false);
                if !ok { return vec![fehler(&req, &text(ev, "message"))]; }
                if req["command"] == "setVariable" {
                    // Die Antwort bringt die neuen Listen mit.
                    if let Some(h) = self.halt.as_mut() {
                        for k in ["locals", "globals"] { if let Some(l) = ev.get(k) { h[k] = l.clone(); } }
                    }
                    return vec![antwort(&req, true, json!({"value": text(ev, "value"), "type": text(ev, "type")}))];
                }
                vec![antwort(&req, true, json!({"result": text(ev, "value"), "type": text(ev, "type"), "variablesReference": 0}))]
            }
            "run-to-error" => vec![ausgabe("console", &format!("{}\n", text(ev, "message")))],
            "error" => {
                let d = Path::new(&text(ev, "file")).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                vec![ausgabe("stderr", &format!("{}:{}: {}\n", d, ev.get("line").cloned().unwrap_or(json!(0)), text(ev, "message")))]
            }
            "finished" => self.zu_ende(0),
            _ => vec![],
        }
    }

    /// Das Kind ist weg (nach `finished` oder ohne, etwa bei einem
    /// Uebersetzungsfehler -- dann steht die Meldung schon auf stderr).
    pub fn zu_ende(&mut self, code: i32) -> Vec<Tun> {
        if self.beendet { return vec![]; }
        self.beendet = true;
        self.angehalten = false;
        // Offene Fragen bekommen eine Antwort, sonst wartet der Editor ewig.
        let mut aus: Vec<Tun> = self.offen.drain(..).map(|(_, r)| fehler(&r, if englisch() { "the program has ended" } else { "das Programm ist beendet" })).collect();
        aus.push(ereignis("exited", json!({"exitCode": code})));
        aus.push(ereignis("terminated", json!({})));
        aus
    }
}

pub const HILFE: &str = "\
dhrt dap        Debugger fuer Editoren mit Debug Adapter Protocol (VS Code, Neovim,
                Zed, JetBrains): spricht DAP auf stdin/stdout und startet das Programm
                mit dhrt debug. launch nimmt program, args, stopOnEntry, noDebug.";
pub const HILFE_EN: &str = "\
dhrt dap        debugger for editors with the Debug Adapter Protocol (VS Code, Neovim,
                Zed, JetBrains): speaks DAP on stdin/stdout and runs the program
                with dhrt debug. launch takes program, args, stopOnEntry, noDebug.";

enum Nachricht {
    Editor(Option<Value>),
    Kind(Value),
    KindFehler(String),
    /// Ein Lesefaden des Kindes ist am Ende (stdout oder stderr).
    KindZu,
}

pub fn main(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", crate::meldung::wort(HILFE, HILFE_EN));
        return ExitCode::SUCCESS;
    }
    let (tx, rx) = std::sync::mpsc::channel::<Nachricht>();
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let stdin = std::io::stdin();
            let mut r = stdin.lock();
            loop {
                match crate::lsp::nachricht_lesen(&mut r) {
                    Ok(Some(v)) => { if tx.send(Nachricht::Editor(Some(v))).is_err() { return; } }
                    Ok(None) => { let _ = tx.send(Nachricht::Editor(None)); return; }
                    Err(_) => continue,
                }
            }
        });
    }
    let mut adapter = Adapter::neu();
    let mut seq: i64 = 0;
    let mut kind: Option<std::process::Child> = None;
    let mut kind_ein: Option<std::process::ChildStdin> = None;
    let mut zu = 0;
    let stdout = std::io::stdout();

    let schreiben = |mut v: Value, seq: &mut i64| {
        *seq += 1;
        v["seq"] = json!(*seq);
        let mut o = stdout.lock();
        let _ = crate::lsp::nachricht_schreiben(&mut o, &v);
    };

    'schleife: while let Ok(n) = rx.recv() {
        let tun = match n {
            Nachricht::Editor(Some(v)) => adapter.dap(&v),
            Nachricht::Editor(None) => break,
            Nachricht::Kind(v) => adapter.kind(&v),
            Nachricht::KindFehler(z) => vec![ausgabe("stderr", &format!("{}\n", z))],
            Nachricht::KindZu => {
                // Erst wenn stdout UND stderr zu sind, ist alles angekommen.
                zu += 1;
                if zu < 2 { continue; }
                kind_ein = None;
                let code = kind.as_mut().and_then(|c| c.wait().ok()).and_then(|s| s.code()).unwrap_or(1);
                kind = None;
                adapter.zu_ende(code)
            }
        };
        for t in tun {
            match t {
                Tun::Dap(v) => schreiben(v, &mut seq),
                Tun::Kind(v) => {
                    if let Some(w) = kind_ein.as_mut() {
                        let _ = writeln!(w, "{}", v);
                        let _ = w.flush();
                    }
                }
                Tun::Starten { programm, args } => {
                    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("dhrt"));
                    let mut c = std::process::Command::new(exe);
                    c.arg("debug").arg(&programm);
                    if !args.is_empty() { c.arg("--").args(&args); }
                    c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
                    match c.spawn() {
                        Ok(mut ch) => {
                            kind_ein = ch.stdin.take();
                            let aus = ch.stdout.take();
                            let err = ch.stderr.take();
                            if let Some(aus) = aus {
                                let tx = tx.clone();
                                std::thread::spawn(move || {
                                    for z in std::io::BufReader::new(aus).lines() {
                                        let z = match z { Ok(z) => z, Err(_) => break };
                                        if let Ok(v) = serde_json::from_str::<Value>(z.trim()) {
                                            if tx.send(Nachricht::Kind(v)).is_err() { return; }
                                        }
                                    }
                                    let _ = tx.send(Nachricht::KindZu);
                                });
                            }
                            if let Some(err) = err {
                                let tx = tx.clone();
                                std::thread::spawn(move || {
                                    for z in std::io::BufReader::new(err).lines().map_while(Result::ok) {
                                        if tx.send(Nachricht::KindFehler(z)).is_err() { return; }
                                    }
                                    let _ = tx.send(Nachricht::KindZu);
                                });
                            }
                            kind = Some(ch);
                        }
                        Err(e) => {
                            schreiben(json!({"type": "event", "event": "output",
                                "body": {"category": "stderr", "output": format!("dhrt dap: {}\n", e)}}), &mut seq);
                            for t in adapter.zu_ende(1) { if let Tun::Dap(v) = t { schreiben(v, &mut seq); } }
                        }
                    }
                }
                Tun::Ende => break 'schleife,
            }
        }
    }
    // Das Kind nicht stehen lassen: es hat `stop` bekommen; was dann noch
    // lebt, wird beendet.
    if let Some(mut ch) = kind {
        drop(kind_ein);
        for _ in 0..20 {
            if let Ok(Some(_)) = ch.try_wait() { return ExitCode::SUCCESS; }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = ch.kill();
        let _ = ch.wait();
    }
    ExitCode::SUCCESS
}


#[cfg(test)]
mod tests {
    use super::*;

    fn anfrage(seq: i64, cmd: &str, args: Value) -> Value {
        json!({"type": "request", "seq": seq, "command": cmd, "arguments": args})
    }

    fn dap_nachrichten(t: &[Tun]) -> Vec<Value> {
        t.iter().filter_map(|x| if let Tun::Dap(v) = x { Some(v.clone()) } else { None }).collect()
    }

    fn kind_kommandos(t: &[Tun]) -> Vec<Value> {
        t.iter().filter_map(|x| if let Tun::Kind(v) = x { Some(v.clone()) } else { None }).collect()
    }

    fn ereignisse(t: &[Tun], name: &str) -> Vec<Value> {
        dap_nachrichten(t).into_iter().filter(|v| v["type"] == "event" && v["event"] == name).collect()
    }

    /// Eine Datei, die es gibt (launch prueft das).
    fn programm(name: &str) -> String {
        let p = std::env::temp_dir().join(format!("dhrt_dap_{}_{}.dh", name, std::process::id()));
        std::fs::write(&p, "PRINT 1\nPRINT 2\nPRINT 3\n").unwrap();
        crate::strip_extended_prefix(std::fs::canonicalize(&p).unwrap()).display().to_string()
    }

    fn halt(datei: &str, zeile: u64) -> Value {
        json!({"event": "paused", "file": datei, "line": zeile, "depth": 1,
               "stack": [{"name": "", "line": zeile, "file": datei}],
               "locals": [], "globals": [{"name": "x", "type": "INTEGER", "value": "5"},
                                         {"name": "p", "type": "Punkt", "value": "<Punkt>",
                                          "children": [{"name": "x", "type": "FLOAT", "value": "1.5"}]}]})
    }

    /// launch + setBreakpoints + configurationDone + der erste Halt.
    fn bis_zum_ersten_halt(a: &mut Adapter, datei: &str, zeilen: &[u64], stop_on_entry: bool) -> Vec<Tun> {
        a.dap(&anfrage(1, "initialize", json!({})));
        let t = a.dap(&anfrage(2, "launch", json!({"program": datei, "stopOnEntry": stop_on_entry})));
        assert!(matches!(t[0], Tun::Starten { .. }), "launch startet das Kind");
        let bps: Vec<Value> = zeilen.iter().map(|z| json!({"line": z})).collect();
        a.dap(&anfrage(3, "setBreakpoints", json!({"source": {"path": datei}, "breakpoints": bps})));
        a.dap(&anfrage(4, "configurationDone", json!({})));
        a.kind(&halt(datei, 1))
    }

    #[test]
    fn initialize_antwortet_und_meldet_initialized() {
        let mut a = Adapter::neu();
        let t = a.dap(&anfrage(1, "initialize", json!({})));
        let n = dap_nachrichten(&t);
        assert_eq!(n[0]["success"], true);
        assert_eq!(n[0]["body"]["supportsConditionalBreakpoints"], true);
        assert_eq!(n[1]["event"], "initialized");
    }

    #[test]
    fn launch_ohne_programm_ist_ein_fehler() {
        let mut a = Adapter::neu();
        let t = a.dap(&anfrage(1, "launch", json!({})));
        assert_eq!(dap_nachrichten(&t)[0]["success"], false);
        assert!(!t.iter().any(|x| matches!(x, Tun::Starten { .. })));
    }

    #[test]
    fn erster_halt_schickt_haltepunkte_und_laeuft_weiter() {
        let d = programm("weiter");
        let mut a = Adapter::neu();
        let t = bis_zum_ersten_halt(&mut a, &d, &[3], false);
        let k = kind_kommandos(&t);
        assert_eq!(k[0]["cmd"], "set-breakpoints");
        assert_eq!(k[0]["breakpoints"][0]["line"], 3);
        assert!(ereignisse(&t, "stopped").is_empty(), "vor der Antwort haelt nichts");
        // Die Antwort: er haelt in Zeile 3, nicht hier -- also weiter.
        let t = a.kind(&json!({"event": "breakpoints", "breakpoints": [{"file": d, "line": 3, "actual": 3, "verified": true}]}));
        assert_eq!(ereignisse(&t, "breakpoint")[0]["body"]["breakpoint"]["line"], 3);
        assert_eq!(kind_kommandos(&t)[0]["cmd"], "continue");
        assert!(ereignisse(&t, "stopped").is_empty());
        // Dort angekommen: ein Halt am Haltepunkt.
        let t = a.kind(&halt(&d, 3));
        assert_eq!(ereignisse(&t, "stopped")[0]["body"]["reason"], "breakpoint");
    }

    #[test]
    fn haltepunkt_auf_der_ersten_zeile_haelt_dort() {
        let d = programm("erste");
        let mut a = Adapter::neu();
        bis_zum_ersten_halt(&mut a, &d, &[1], false);
        let t = a.kind(&json!({"event": "breakpoints", "breakpoints": [{"file": d, "line": 1, "actual": 1, "verified": true}]}));
        assert_eq!(ereignisse(&t, "stopped")[0]["body"]["reason"], "breakpoint");
        assert!(kind_kommandos(&t).is_empty());
    }

    #[test]
    fn stop_on_entry_haelt_am_anfang() {
        let d = programm("eintritt");
        let mut a = Adapter::neu();
        bis_zum_ersten_halt(&mut a, &d, &[], true);
        let t = a.kind(&json!({"event": "breakpoints", "breakpoints": []}));
        assert_eq!(ereignisse(&t, "stopped")[0]["body"]["reason"], "entry");
    }

    #[test]
    fn halt_vor_configuration_done_wartet() {
        let d = programm("warten");
        let mut a = Adapter::neu();
        a.dap(&anfrage(1, "initialize", json!({})));
        a.dap(&anfrage(2, "launch", json!({"program": d})));
        assert!(a.kind(&halt(&d, 1)).is_empty(), "ohne configurationDone noch nichts schicken");
        let t = a.dap(&anfrage(3, "configurationDone", json!({})));
        assert_eq!(kind_kommandos(&t)[0]["cmd"], "set-breakpoints");
    }

    #[test]
    fn schritte_und_ihr_grund() {
        let d = programm("schritt");
        let mut a = Adapter::neu();
        bis_zum_ersten_halt(&mut a, &d, &[], true);
        a.kind(&json!({"event": "breakpoints", "breakpoints": []}));
        let t = a.dap(&anfrage(5, "next", json!({"threadId": 1})));
        assert_eq!(kind_kommandos(&t)[0]["cmd"], "step-over");
        let t = a.kind(&halt(&d, 2));
        assert_eq!(ereignisse(&t, "stopped")[0]["body"]["reason"], "step");
        let t = a.dap(&anfrage(6, "stepOut", json!({"threadId": 1})));
        assert_eq!(kind_kommandos(&t)[0]["cmd"], "step-out");
    }

    #[test]
    fn variablen_mit_kindern() {
        let d = programm("variablen");
        let mut a = Adapter::neu();
        bis_zum_ersten_halt(&mut a, &d, &[], true);
        a.kind(&json!({"event": "breakpoints", "breakpoints": []}));
        let n = dap_nachrichten(&a.dap(&anfrage(7, "scopes", json!({"frameId": 0}))));
        let scopes = n[0]["body"]["scopes"].as_array().unwrap().clone();
        assert_eq!(scopes.len(), 2, "Lokal und Global");
        let global = scopes[1]["variablesReference"].as_i64().unwrap();
        let n = dap_nachrichten(&a.dap(&anfrage(8, "variables", json!({"variablesReference": global}))));
        let vars = n[0]["body"]["variables"].as_array().unwrap().clone();
        assert_eq!(vars[0]["name"], "x");
        assert_eq!(vars[0]["value"], "5");
        assert_eq!(vars[0]["variablesReference"], 0);
        let kinder = vars[1]["variablesReference"].as_i64().unwrap();
        assert!(kinder > 0, "ein Objekt hat Kinder");
        let n = dap_nachrichten(&a.dap(&anfrage(9, "variables", json!({"variablesReference": kinder}))));
        assert_eq!(n[0]["body"]["variables"][0]["value"], "1.5");
        // Aeussere Rahmen: nur Global.
        let n = dap_nachrichten(&a.dap(&anfrage(10, "scopes", json!({"frameId": 1}))));
        assert_eq!(n[0]["body"]["scopes"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn auswerten_nur_im_halt_mit_antwort_des_kindes() {
        let d = programm("auswerten");
        let mut a = Adapter::neu();
        a.dap(&anfrage(1, "initialize", json!({})));
        a.dap(&anfrage(2, "launch", json!({"program": d})));
        let n = dap_nachrichten(&a.dap(&anfrage(3, "evaluate", json!({"expression": "x", "context": "hover"}))));
        assert_eq!(n[0]["success"], false, "laeuft noch");
        a.dap(&anfrage(4, "configurationDone", json!({})));
        a.kind(&halt(&d, 1));
        a.kind(&json!({"event": "breakpoints", "breakpoints": []}));
        a.kind(&halt(&d, 2));
        let t = a.dap(&anfrage(5, "evaluate", json!({"expression": "x * 2", "context": "watch"})));
        let k = kind_kommandos(&t);
        assert_eq!(k[0]["cmd"], "eval");
        assert_eq!(k[0]["expr"], "x * 2");
        let n = dap_nachrichten(&a.kind(&json!({"event": "eval-result", "value": "10", "type": "INTEGER", "id": 5})));
        assert_eq!(n[0]["request_seq"], 5);
        assert_eq!(n[0]["body"]["result"], "10");
    }

    #[test]
    fn input_kommt_aus_der_debugkonsole() {
        let d = programm("eingabe");
        let mut a = Adapter::neu();
        bis_zum_ersten_halt(&mut a, &d, &[], false);
        a.kind(&json!({"event": "breakpoints", "breakpoints": []}));
        let t = a.kind(&json!({"event": "input", "line": 2}));
        assert_eq!(ereignisse(&t, "output").len(), 1);
        let t = a.dap(&anfrage(5, "evaluate", json!({"expression": "Anna", "context": "repl"})));
        let k = kind_kommandos(&t);
        assert_eq!(k[0]["cmd"], "input");
        assert_eq!(k[0]["text"], "Anna");
    }

    #[test]
    fn laufzeitfehler_ist_eine_ausnahme() {
        let d = programm("fehler");
        let mut a = Adapter::neu();
        bis_zum_ersten_halt(&mut a, &d, &[], false);
        a.kind(&json!({"event": "breakpoints", "breakpoints": []}));
        let mut ev = halt(&d, 2);
        ev["reason"] = json!("error");
        ev["message"] = json!("Division durch 0");
        let t = a.kind(&ev);
        let s = &ereignisse(&t, "stopped")[0]["body"];
        assert_eq!(s["reason"], "exception");
        assert_eq!(s["text"], "Division durch 0");
    }

    #[test]
    fn ende_beantwortet_offene_fragen() {
        let d = programm("ende");
        let mut a = Adapter::neu();
        bis_zum_ersten_halt(&mut a, &d, &[], true);
        a.kind(&json!({"event": "breakpoints", "breakpoints": []}));
        a.dap(&anfrage(5, "evaluate", json!({"expression": "x", "context": "watch"})));
        let t = a.kind(&json!({"event": "finished", "reason": "done"}));
        let n = dap_nachrichten(&t);
        assert_eq!(n[0]["success"], false);
        assert_eq!(ereignisse(&t, "terminated").len(), 1);
        assert!(a.zu_ende(0).is_empty(), "nur einmal");
    }

    #[test]
    fn trefferbedingung_wird_gewandelt() {
        assert_eq!(treffer_wandeln(">5"), ">=6");
        assert_eq!(treffer_wandeln(">=5"), ">=5");
        assert_eq!(treffer_wandeln("%3"), "%3");
        assert_eq!(treffer_wandeln("7"), "7");
    }
}
