//! Hintergrund-Auftraege (WP H).
//!
//! Ein Muster fuer alles, was laenger dauert als ein Bild: starten, pro Frame
//! nachsehen, abholen. Auch die HTTP-Abrufe (`HTTP_*_START`) laufen hierueber;
//! bis 2026.53 hatte `html.rs` eine eigene Kopie (`Abrufe`, Bericht A15).
//!
//! **Was hier NICHT laeuft: DH-Code.** Ein Auftrag ist eine Rust-Funktion, die
//! ohne VM auskommt (eine SQL-Abfrage, ein Kindprozess). Der Grund steht in
//! `docs/intern/allzweck-roadmap.md` unter WP H: `Value` haelt seine Zeichenketten,
//! Felder und Objekte in `Rc`, und ein `Rc` darf den Thread nicht wechseln.
//! Eine DH-Funktion im Hintergrund auszufuehren hiesse also, `Value` (und
//! damit auch `Func`/`Program`) auf `Arc` umzustellen -- was JEDEM
//! einthreadigen Programm Kosten aufbuerdet, um einem seltenen Fall zu
//! helfen. Diese Entscheidung gehoert nicht nebenbei getroffen.

use std::sync::mpsc::{channel, Receiver, TryRecvError};

struct Auftrag<T> {
    empfang: Receiver<T>,
    /// Fertiges Ergebnis, bis es abgeholt wird. Der Kanal liefert nur EINMAL --
    /// ohne diesen Zwischenspeicher waere `fertig()` ein Verbrauch, und ein
    /// zweiter Aufruf im selben Bild verloere das Ergebnis.
    ergebnis: Option<T>,
    /// Kurzbeschreibung fuer Fehlermeldungen ("SELECT ...", "git status").
    was: String,
}

/// Tombstone-Vec: eine einmal vergebene Nummer bleibt gueltig, auch wenn
/// davorstehende Auftraege schon abgeholt wurden.
pub struct Auftraege<T> {
    eintraege: Vec<Option<Auftrag<T>>>,
    /// Die Handle-Art der Nummern (TASK_JOB, SHELL_JOB, DB_JOB, HTTP_JOB) --
    /// fuer die Meldungen nach der Handle-Regel.
    art: &'static str,
}

impl<T> Auftraege<T> {
    pub fn neu(art: &'static str) -> Self { Auftraege { eintraege: Vec::new(), art } }
}

impl<T: Send + 'static> Auftraege<T> {
    /// Startet `arbeit` auf einem eigenen Thread und liefert die Auftragsnummer.
    pub fn start(&mut self, was: &str, arbeit: impl FnOnce() -> T + Send + 'static) -> i64 {
        let (sender, empfang) = channel();
        std::thread::spawn(move || {
            // Scheitert still, wenn der Empfaenger weg ist (Auftrag
            // abgebrochen) -- das Ergebnis interessiert dann niemanden mehr.
            let _ = sender.send(arbeit());
            // Ein Fenster im Leerlauf (WINDOW_WAIT_EVENTS) saehe das Ergebnis
            // sonst erst am Ende seiner Frist.
            #[cfg(feature = "graphics")]
            crate::leerlauf::wecken();
        });
        self.eintraege.push(Some(Auftrag { empfang, ergebnis: None, was: was.to_string() }));
        (self.eintraege.len() - 1) as i64
    }

    fn eintrag(&mut self, id: i64) -> Option<&mut Auftrag<T>> {
        if id < 0 { return None; }
        self.eintraege.get_mut(id as usize)?.as_mut()
    }

    /// Ist das Ergebnis da? Fragt nach, ohne zu warten.
    ///
    /// `Err` heisst: der Thread ist weg, ohne zu senden -- das kann nur ein
    /// Absturz im Auftrag sein. Als Fehler melden statt ewig "noch nicht".
    /// Ebenso eine Nummer, die es nicht (mehr) gibt: bis 2026.53 hiess sie
    /// FALSE, und `WHILE NOT TASK_READY(j)` mit einer falschen Nummer lief
    /// ewig. `fn_` ist der Befehl fuer die Meldung.
    pub fn fertig(&mut self, id: i64, fn_: &str) -> Result<bool, String> {
        let art = self.art;
        if id < 0 || id as usize >= self.eintraege.len() {
            return Err(crate::handle::ungueltig(fn_, art, id));
        }
        let Some(e) = self.eintrag(id) else {
            return Err(format!("{}: das {}-Handle {} ist schon abgeholt oder abgebrochen", fn_, art, id)); // Arten hier enden nie auf _HANDLE
        };
        if e.ergebnis.is_some() { return Ok(true); }
        match e.empfang.try_recv() {
            Ok(r) => { e.ergebnis = Some(r); Ok(true) }
            Err(TryRecvError::Empty) => Ok(false),
            Err(TryRecvError::Disconnected) =>
                Err(format!("Hintergrund-Auftrag abgebrochen: {}", e.was)),
        }
    }

    /// Holt das Ergebnis ab und gibt den Platz frei. `None` = noch nicht
    /// fertig; der Aufrufer soll dann weiter `fertig` fragen statt zu
    /// blockieren. Eine unbekannte Nummer ist ein Fehler (`fertig`).
    pub fn abholen(&mut self, id: i64, fn_: &str) -> Result<Option<T>, String> {
        if !self.fertig(id, fn_)? { return Ok(None); }
        let Some(platz) = self.eintraege.get_mut(id as usize) else { return Ok(None) };
        Ok(platz.take().and_then(|e| e.ergebnis))
    }

    /// Abbrechen: der Thread laeuft zu Ende, sein Ergebnis wird verworfen.
    /// Nach der Handle-Regel: still bei schon abgeholten oder abgebrochenen
    /// Nummern, ein Fehler bei einer, die es nie gab (bis 2026.54 still).
    pub fn abbrechen(&mut self, id: i64, fn_: &str) -> Result<(), String> {
        crate::handle::freigeben(&mut self.eintraege, id, fn_, self.art).map(|_| ())
    }

    /// Wie viele Auftraege noch offen sind (fuer Anzeigen wie "lade ...").
    ///
    /// ACHTUNG, das ist NICHT "wie viele rechnen noch": gezaehlt wird,
    /// was noch nicht ABGEHOLT ist. Ein fertiger, aber nicht abgeholter
    /// Auftrag zaehlt mit. Wer `WHILE PENDING() > 0` schreibt und erst
    /// danach abholen will, wartet ewig -- gefragt wird pro Auftrag mit
    /// `fertig`.
    pub fn offen(&self) -> i64 {
        self.eintraege.iter().filter(|e| e.is_some()).count() as i64
    }

    /// Die Kurzbeschreibung eines Auftrags (`HTTP_URL$`); leer, wenn er schon
    /// abgeholt ist, ein Fehler bei einer Nummer, die es nie gab (bis 2026.54
    /// auch dann leer, Bericht 3, D9).
    #[cfg_attr(not(feature = "http"), allow(dead_code))]
    pub fn was(&self, id: i64, fn_: &str) -> Result<String, String> {
        Ok(crate::handle::zustand(&self.eintraege, id, fn_, self.art)?
            .map(|e| e.was.clone()).unwrap_or_default())
    }
}

/// Was ein Kindprozess im Hintergrund zurueckbringt.
pub struct ShellErgebnis {
    pub code: i64,
    pub stdout: String,
    pub stderr: String,
}

/// Programm starten, auf sein Ende warten, Ausgabe einsammeln -- ohne VM,
/// laeuft also auf einem Auftrags-Thread.
pub fn shell_arbeit(prog: String, args: Vec<String>) -> Result<ShellErgebnis, String> {
    let out = crate::prozess::befehl(&prog, &args, "SHELL_START")?.output()
        .map_err(|e| format!("SHELL_START: '{}' laesst sich nicht starten: {}", prog, e))?;
    Ok(ShellErgebnis {
        // Kein Rueckgabewert (Unix: durch ein Signal beendet) -> -1, wie bei
        // SHELL. Eindeutig, weil ein echter Wert immer 0..255 ist.
        code: out.status.code().map(|c| c as i64).unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Eine DH-Funktion in einem EIGENEN dhrt-Prozess ausfuehren.
///
/// Warum ein Prozess und kein Thread: `Value` haelt ueberall `Rc`, `Program`
/// ist damit weder `Send` noch `Sync` und laesst sich nicht ueber eine
/// Thread-Grenze reichen. Ein Prozess teilt keinen Speicher -- damit
/// verschwindet das Problem, ohne eine Zeile an `Value` zu aendern. Der Preis
/// sind gemessene ~12 ms Prozessstart. Siehe docs/intern/entwurf-task-start.md.
///
/// Laeuft ohne VM, also auf einem Auftrags-Thread wie `shell_arbeit`.
pub fn task_arbeit(exe: std::path::PathBuf, datei: String, funktion: String,
                   args: Vec<String>) -> Result<String, String> {
    // Die Argumente gehen ueber die STANDARDEINGABE, nicht ueber die
    // Befehlszeile: die ist unter Windows auf ~32 000 Zeichen begrenzt, und ein
    // Feed oder ein JSON-Dokument als Argument scheiterte mit "Der Dateiname
    // oder die Erweiterung ist zu lang" (bis 2026.27, gefunden beim
    // Feed-Leser). Geschrieben wird in einem eigenen Faden -- gibt der Auftrag
    // schon aus, bevor alles gelesen ist, haengt sonst keiner fest.
    use std::io::Write;
    use std::process::Stdio;
    let mut cmd = std::process::Command::new(&exe);
    crate::prozess::test_variablen_entfernen(&mut cmd);
    cmd.arg("call").arg(&datei).arg(&funktion).arg("--args-stdin")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut kind = cmd.spawn().map_err(|e| format!(
        "TASK_START: '{}' laesst sich nicht starten: {}", exe.display(), e))?;
    let daten = serde_json::to_string(&args).unwrap_or_else(|_| "[]".into());
    let mut eingabe = kind.stdin.take();
    let schreiber = std::thread::spawn(move || {
        if let Some(mut e) = eingabe.take() { let _ = e.write_all(daten.as_bytes()); }
    });
    let out = kind.wait_with_output().map_err(|e| format!(
        "TASK_START: Auftrag nicht abzuwarten: {}", e))?;
    let _ = schreiber.join();

    let roh = String::from_utf8_lossy(&out.stdout);
    // `dhrt call` antwortet mit genau einer JSON-Zeile -- auch im Fehlerfall.
    // Die letzte nehmen, falls doch etwas davor landet.
    let zeile = roh.lines().rev().find(|z| !z.trim().is_empty()).unwrap_or("");
    // Ohne jede Antwort und mit einem Rueckgabewert, den `dhrt call` nie
    // setzt: der Prozess ist abgestuerzt -- etwa in einer fremden Bibliothek
    // (DECLARE ... LIB). Genau dafuer laesst man so etwas als Auftrag laufen.
    if zeile.is_empty() && !out.status.success() {
        #[cfg(unix)]
        let signal = std::os::unix::process::ExitStatusExt::signal(&out.status);
        #[cfg(not(unix))]
        let signal: Option<i32> = None;
        let code = match (out.status.code(), signal) {
            (Some(c), _) => format!(" (Rueckgabe {})", c),
            (None, Some(s)) => format!(" (Signal {})", s),
            _ => String::new(),
        };
        return Err(format!(
            "TASK: der Auftrag ist abgestuerzt{} -- er hat keine Antwort mehr geschickt; das Hauptprogramm laeuft weiter",
            code));
    }
    let v: serde_json::Value = serde_json::from_str(zeile).map_err(|_| {
        let err = String::from_utf8_lossy(&out.stderr);
        format!("TASK_START: unverstaendliche Antwort des Auftrags: {}",
                if err.trim().is_empty() { zeile.to_string() } else { err.into_owned() })
    })?;
    if v.get("ok").and_then(|b| b.as_bool()) != Some(true) {
        return Err(format!("TASK: {}", v.get("fehler")
            .and_then(|f| f.as_str()).unwrap_or("unbekannter Fehler")));
    }
    let ergebnis = match v.get("ergebnis") {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(andere) => andere.to_string(),
    };
    // Was die Funktion gedruckt hat (`ausgabe`), bleibt liegen: ein Auftrag
    // rechnet, er redet nicht (TASK_RESULT$ im Handbuch).
    Ok(ergebnis)
}
