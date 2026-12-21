//! Eine Stimme zum Vorlesen fuer Drachenhauch, die fast wie ein Mensch
//! klingt: Qwen3-TTS ahmt eine kurze Aufnahme nach und spricht damit lange
//! Texte, auf diesem Rechner, ohne Python. Ein eigenes Modul
//! (docs/eigene-module.md): `IMPORT "narrator"` laedt es.
//!
//! Gerechnet wird nicht hier, sondern im Sprechprogramm `narrator_engine`
//! (engine/, qwentts.cpp mit Vulkan oder Metal), das neben der Bibliothek
//! liegt; maschine.rs startet und beaufsichtigt es.

mod laden;
mod maschine;
mod protokoll;
#[path = "../../audioenc/src/umrechnen.rs"]
mod umrechnen;
#[allow(dead_code)]
#[path = "../../audioenc/src/wav.rs"]
mod wav;

use drachenhauch_modul::{art, befehl, doku, modul, Fehler, Ruf};
use maschine::{Erzaehler, Stimme, Zustand};
use std::path::{Path, PathBuf};

const NARRATOR: u32 = 0;
const HOECHSTENS: i64 = 8;

/// Der Ordner, in dem diese Bibliothek liegt.
#[cfg(windows)]
fn eigener_ordner() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };
    let mut h = std::ptr::null_mut();
    let mut b = vec![0u16; 32768];
    let n = unsafe {
        let wie = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        if GetModuleHandleExW(wie, eigener_ordner as *const () as *const u16, &mut h) == 0 { return None; }
        GetModuleFileNameW(h, b.as_mut_ptr(), b.len() as u32) as usize
    };
    PathBuf::from(std::ffi::OsString::from_wide(&b[..n])).parent().map(Path::to_path_buf)
}

#[cfg(unix)]
fn eigener_ordner() -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let mut i: libc::Dl_info = unsafe { std::mem::zeroed() };
    if unsafe { libc::dladdr(eigener_ordner as *const () as *const _, &mut i) } == 0 || i.dli_fname.is_null() { return None; }
    let name = unsafe { std::ffi::CStr::from_ptr(i.dli_fname) };
    Path::new(std::ffi::OsStr::from_bytes(name.to_bytes())).parent().map(Path::to_path_buf)
}

/// Das Sprechprogramm: im Ordner `narrator` neben der Bibliothek (im Paket
/// und nach `--export`), unmittelbar daneben, oder wo `NARRATOR_ENGINE` sagt.
fn sprechprogramm() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("NARRATOR_ENGINE") { return Ok(p.into()); }
    let datei = if cfg!(windows) { "narrator_engine.exe" } else { "narrator_engine" };
    let neben = eigener_ordner().unwrap_or_default();
    [neben.join("narrator").join(datei), neben.join(datei)].into_iter().find(|p| p.is_file())
        .ok_or_else(|| format!("{} fehlt neben dem Modul (in '{}')", datei, neben.join("narrator").display()))
}

/// Eine Aufnahme als 24 kHz mono, wie das Modell sie hoert.
fn aufnahme(pfad: &str) -> Result<Vec<f32>, String> {
    let b = std::fs::read(pfad).map_err(|e| format!("'{}' laesst sich nicht lesen ({})", pfad, e))?;
    let w = wav::lesen(&b).map_err(|e| format!("'{}': {}", pfad, e))?;
    let k = w.kanaele as usize;
    let mono: Vec<f32> = w.werte.chunks_exact(k).map(|c| c.iter().map(|&v| v as f32 / 32768.0).sum::<f32>() / k as f32).collect();
    let sekunden = mono.len() as f64 / w.rate as f64;
    if !(1.0..=60.0).contains(&sekunden) { return Err(format!("'{}' dauert {:.1} Sekunden -- erwartet 1 bis 60, gut sind 5 bis 15", pfad, sekunden)); }
    if w.rate == protokoll::RATE { return Ok(mono); }
    let mut u = umrechnen::Umrechner::neu(w.rate, protokoll::RATE);
    let mut aus = Vec::new();
    u.rein(&mono, &mut aus);
    u.ende(&mut aus);
    Ok(aus)
}

fn open(r: &mut Ruf) -> Result<(), Fehler> {
    let modell = r.text(0)?;
    let stapel = r.ganz_oder(1, HOECHSTENS)?;
    if !(1..=HOECHSTENS).contains(&stapel) { return Err(r.fehler(&format!("batch muss zwischen 1 und {} liegen, nicht {}", HOECHSTENS, stapel))); }
    if modell != "test" && !laden::liegt(Path::new(modell)) {
        return Err(r.fehler(&format!("in '{}' liegt kein Modell -- NARRATOR_DOWNLOAD_START holt eins", modell)));
    }
    let programm = sprechprogramm().map_err(|e| r.fehler(&e))?;
    let melder = r.melder("narrator")?;
    let melden = Box::new(move |art: &str, daten: &str| { melder.melden(art, daten); });
    r.gib_handle(NARRATOR, Box::new(Erzaehler::neu(programm, modell.to_string(), stapel as u32, melden)));
    Ok(())
}

fn erzaehler<'a>(r: &Ruf<'a>) -> Result<&'a mut Erzaehler, Fehler> { r.handle(0, NARRATOR) }

fn set_voice(r: &mut Ruf) -> Result<(), Fehler> {
    let (pfad, wortlaut) = (r.text(1)?, r.text(2)?);
    let sprache = if r.anzahl() > 3 { r.text(3)?.to_lowercase() } else { "german".to_string() };
    let e = erzaehler(r)?;
    let ton = aufnahme(pfad).map_err(|f| r.fehler(&f))?;
    e.stimme(Stimme { sprache, wortlaut: wortlaut.trim().replace('\0', " "), ton });
    Ok(())
}

fn speak(r: &mut Ruf) -> Result<(), Fehler> {
    let text = r.text(1)?.trim();
    if text.is_empty() { return Err(r.fehler("text ist leer")); }
    let nr = erzaehler(r)?.sprechen(text).map_err(|e| r.fehler(&e))?;
    r.gib_ganz(nr as i64);
    Ok(())
}

fn done(r: &mut Ruf) -> Result<(), Fehler> {
    let nr = r.ganz(1)?;
    r.gib_bool(erzaehler(r)?.fertig(nr).map_err(|e| r.fehler(&e))?);
    Ok(())
}

fn take(r: &mut Ruf) -> Result<(), Fehler> {
    let nr = r.ganz(1)?;
    let ton = erzaehler(r)?.nehmen(nr).map_err(|e| r.fehler(&e))?;
    r.gib_bytes(&ton)
}

fn pending(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_ganz(erzaehler(r)?.lesen(|t| t.offen()) as i64);
    Ok(())
}

fn cancel(r: &mut Ruf) -> Result<(), Fehler> {
    erzaehler(r)?.abbrechen();
    Ok(())
}

fn state(r: &mut Ruf) -> Result<(), Fehler> {
    let z = erzaehler(r)?.lesen(|t| t.zustand.clone());
    r.gib_text(match z { Zustand::Laedt => "loading", Zustand::Bereit => "ready", Zustand::Kaputt(_) => "failed" });
    Ok(())
}

fn error(r: &mut Ruf) -> Result<(), Fehler> {
    let z = erzaehler(r)?.lesen(|t| t.zustand.clone());
    r.gib_text(if let Zustand::Kaputt(e) = &z { e } else { "" });
    Ok(())
}

fn device(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_text(&erzaehler(r)?.lesen(|t| t.geraet.clone()));
    Ok(())
}

fn restart_count(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_ganz(erzaehler(r)?.lesen(|t| t.neustarts));
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, NARRATOR)?;
    Ok(())
}

fn sample_rate(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_ganz(protokoll::RATE as i64);
    Ok(())
}

fn model_exists(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_bool(laden::liegt(Path::new(r.text(0)?)));
    Ok(())
}

fn model_size(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_ganz(laden::groesse() as i64);
    Ok(())
}

fn download_start(r: &mut Ruf) -> Result<(), Fehler> {
    let ordner = r.text(0)?;
    let quelle = if r.anzahl() > 1 { r.text(1)? } else { "" };
    if ordner.is_empty() { return Err(r.fehler("folder ist leer")); }
    let melder = r.melder("narrator")?;
    laden::starten(Path::new(ordner), quelle, move |gut| { melder.melden("download", if gut { "done" } else { "failed" }); }).map_err(|e| r.fehler(&e))
}

fn download_state(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_text(match laden::stand(|s| s.zustand) {
        laden::Zustand::Nichts => "",
        laden::Zustand::Laeuft => "running",
        laden::Zustand::Fertig => "done",
        laden::Zustand::Misslungen => "failed",
    });
    Ok(())
}

fn download_progress(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_zahl(laden::stand(|s| if s.alles == 0 { 0.0 } else { s.da as f64 / s.alles as f64 }));
    Ok(())
}

fn download_error(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_text(&laden::stand(|s| s.fehler.clone()));
    Ok(())
}

fn download_cancel(_: &mut Ruf) -> Result<(), Fehler> {
    laden::abbrechen();
    Ok(())
}

modul!("narrator",
    befehle: [
        befehl!("NARRATOR_OPEN", "NARRATOR_OPEN(model: STRING, batch: INTEGER = 8) AS NARRATOR", open),
        befehl!("NARRATOR_SET_VOICE", "NARRATOR_SET_VOICE(narrator: NARRATOR, wav: STRING, transcript: STRING, language: STRING = \"german\")", set_voice),
        befehl!("NARRATOR_SPEAK", "NARRATOR_SPEAK(narrator: NARRATOR, text: STRING) AS INTEGER", speak),
        befehl!("NARRATOR_DONE", "NARRATOR_DONE(narrator: NARRATOR, job: INTEGER) AS BOOLEAN", done),
        befehl!("NARRATOR_TAKE", "NARRATOR_TAKE(narrator: NARRATOR, job: INTEGER) AS BUFFER", take),
        befehl!("NARRATOR_PENDING_COUNT", "NARRATOR_PENDING_COUNT(narrator: NARRATOR) AS INTEGER", pending),
        befehl!("NARRATOR_CANCEL", "NARRATOR_CANCEL(narrator: NARRATOR)", cancel),
        befehl!("NARRATOR_STATE$", "NARRATOR_STATE$(narrator: NARRATOR) AS STRING", state),
        befehl!("NARRATOR_ERROR$", "NARRATOR_ERROR$(narrator: NARRATOR) AS STRING", error),
        befehl!("NARRATOR_DEVICE$", "NARRATOR_DEVICE$(narrator: NARRATOR) AS STRING", device),
        befehl!("NARRATOR_RESTART_COUNT", "NARRATOR_RESTART_COUNT(narrator: NARRATOR) AS INTEGER", restart_count),
        befehl!("NARRATOR_FREE", "NARRATOR_FREE(narrator: NARRATOR)", free),
        befehl!("NARRATOR_SAMPLE_RATE", "NARRATOR_SAMPLE_RATE() AS INTEGER", sample_rate),
        befehl!("NARRATOR_MODEL_EXISTS", "NARRATOR_MODEL_EXISTS(folder: STRING) AS BOOLEAN", model_exists),
        befehl!("NARRATOR_MODEL_SIZE", "NARRATOR_MODEL_SIZE() AS INTEGER", model_size),
        befehl!("NARRATOR_DOWNLOAD_START", "NARRATOR_DOWNLOAD_START(folder: STRING, source: STRING = \"\")", download_start),
        befehl!("NARRATOR_DOWNLOAD_STATE$", "NARRATOR_DOWNLOAD_STATE$() AS STRING", download_state),
        befehl!("NARRATOR_DOWNLOAD_PROGRESS", "NARRATOR_DOWNLOAD_PROGRESS() AS FLOAT", download_progress),
        befehl!("NARRATOR_DOWNLOAD_ERROR$", "NARRATOR_DOWNLOAD_ERROR$() AS STRING", download_error),
        befehl!("NARRATOR_DOWNLOAD_CANCEL", "NARRATOR_DOWNLOAD_CANCEL()", download_cancel),
    ],
    arten: [art!("NARRATOR", "NARRATOR_FREE", Erzaehler)]);

doku!(
    befehle: [
        ("NARRATOR_OPEN", "lädt das Modell aus diesem Ordner im Hintergrund; batch = so viele Texte rechnet die Karte zugleich; \"test\" = eine Prüfstimme ohne Modell", "loads the model from this folder in the background; batch = how many texts the card works on at once; \"test\" = a test voice without a model"),
        ("NARRATOR_SET_VOICE", "wen es nachahmt: eine Aufnahme (WAV, 5 bis 15 Sekunden) und was sie sagt; gilt für alles, was danach kommt", "whom it imitates: a recording (WAV, 5 to 15 seconds) and what it says; applies to everything after it"),
        ("NARRATOR_SPEAK", "stellt einen Text an und liefert die Nummer des Auftrags", "queues a text and returns the number of the job"),
        ("NARRATOR_DONE", "ob dieser Auftrag fertig ist (gelungen oder nicht)", "whether this job has finished (successfully or not)"),
        ("NARRATOR_TAKE", "holt den Ton eines fertigen Auftrags: 16 Bit, mono, 24000 Hz; ein misslungener ist ein Fehler", "takes the sound of a finished job: 16 bit, mono, 24000 Hz; a failed one is an error"),
        ("NARRATOR_PENDING_COUNT", "wie viele Aufträge noch offen sind", "how many jobs are still open"),
        ("NARRATOR_CANCEL", "vergisst alle Aufträge", "forgets all jobs"),
        ("NARRATOR_STATE$", "\"loading\", \"ready\" oder \"failed\"", "\"loading\", \"ready\" or \"failed\""),
        ("NARRATOR_ERROR$", "warum es nicht geht, solange der Zustand \"failed\" ist", "why it does not work while the state is \"failed\""),
        ("NARRATOR_DEVICE$", "die Grafikkarte, auf der es rechnet, oder \"CPU\"", "the graphics card it works on, or \"CPU\""),
        ("NARRATOR_RESTART_COUNT", "wie oft das Sprechprogramm neu starten musste", "how often the speaking program had to be restarted"),
        ("NARRATOR_FREE", "beendet das Sprechprogramm und gibt die Grafikkarte frei", "ends the speaking program and releases the graphics card"),
        ("NARRATOR_SAMPLE_RATE", "die Abtastrate des Tons, 24000", "the sample rate of the sound, 24000"),
        ("NARRATOR_MODEL_EXISTS", "ob in dem Ordner ein ganzes Modell liegt", "whether there is a complete model in the folder"),
        ("NARRATOR_MODEL_SIZE", "wie viele Bytes NARRATOR_DOWNLOAD_START holt", "how many bytes NARRATOR_DOWNLOAD_START fetches"),
        ("NARRATOR_DOWNLOAD_START", "holt das Modell im Hintergrund in diesen Ordner; ein abgebrochenes Laden geht dort weiter", "fetches the model into this folder in the background; an interrupted download continues where it stopped"),
        ("NARRATOR_DOWNLOAD_STATE$", "\"running\", \"done\", \"failed\" oder leer", "\"running\", \"done\", \"failed\" or empty"),
        ("NARRATOR_DOWNLOAD_PROGRESS", "wie weit das Laden ist, 0 bis 1", "how far the download is, 0 to 1"),
        ("NARRATOR_DOWNLOAD_ERROR$", "warum das Laden misslang", "why the download failed"),
        ("NARRATOR_DOWNLOAD_CANCEL", "hält das Laden an; was da ist, bleibt", "stops the download; what has arrived stays"),
    ],
    meldungen: [
        ("batch muss zwischen 1 und {} liegen, nicht {}", "batch must be between 1 and {}, not {}"),
        ("in '{}' liegt kein Modell -- NARRATOR_DOWNLOAD_START holt eins", "there is no model in '{}' -- NARRATOR_DOWNLOAD_START fetches one"),
        ("{} fehlt neben dem Modul (in '{}')", "{} is missing next to the module (in '{}')"),
        ("'{}' laesst sich nicht lesen ({})", "cannot read '{}' ({})"),
        ("'{}': keine WAV-Datei", "'{}': not a WAV file"),
        ("'{}': ohne Daten", "'{}': no data"),
        ("'{}': die Form steht hinter den Daten", "'{}': the format comes after the data"),
        ("'{}': Art {} mit {} Bit kann es nicht lesen (nur PCM mit 8, 16, 24, 32 Bit oder 32-Bit-Gleitkomma)", "'{}': cannot read format {} with {} bits (only PCM with 8, 16, 24, 32 bits or 32-bit float)"),
        ("'{}' dauert {} Sekunden -- erwartet 1 bis 60, gut sind 5 bis 15", "'{}' is {} seconds long -- expected 1 to 60, 5 to 15 work well"),
        ("text ist leer", "text is empty"),
        ("folder ist leer", "folder is empty"),
        ("noch keine Stimme -- erst NARRATOR_SET_VOICE", "no voice yet -- call NARRATOR_SET_VOICE first"),
        ("den Auftrag {} gibt es nicht (mehr)", "there is no job {} (any more)"),
        ("der Auftrag {} ist noch nicht fertig", "job {} has not finished yet"),
        ("der Auftrag {} misslang: {}", "job {} failed: {}"),
        ("'{}' laesst sich nicht starten ({})", "cannot start '{}' ({})"),
        ("das Sprechprogramm ist abgestuerzt: {}", "the speaking program crashed: {}"),
        ("auf {} sind nur {} GB Speicher frei, es braucht {} -- laeuft dort ein Spiel?", "{} has only {} GB of memory free, {} are needed -- is a game running there?"),
        ("der Prozessor ist zu alt (AVX2 fehlt)", "the processor is too old (no AVX2)"),
        ("das Modell ist '{}', nur 'base' ahmt eine Stimme nach", "the model is '{}', only 'base' imitates a voice"),
        ("die Sprache '{}' kennt das Modell nicht, nur {}", "the model does not know the language '{}', only {}"),
        ("{}-mal gescheitert, zuletzt: {}", "failed {} times, most recently: {}"),
        ("das Sprechprogramm ist abgestuerzt", "the speaking program crashed"),
        ("das Modell laedt seit zehn Minuten", "the model has been loading for ten minutes"),
        ("die Grafikkarte antwortet nicht mehr", "the graphics card no longer responds"),
        ("es laedt schon ein Modell", "a model is already being downloaded"),
        ("'{}' laesst sich nicht anlegen ({})", "cannot create '{}' ({})"),
        ("'{}' laesst sich nicht schreiben ({})", "cannot write '{}' ({})"),
        ("der Server antwortet mit {}", "the server answers {}"),
        ("keine Verbindung ({})", "no connection ({})"),
        ("die Verbindung brach ab", "the connection was lost"),
        ("die Verbindung brach ab ({})", "the connection was lost ({})"),
        ("der Server schweigt", "the server is silent"),
        ("{} kam falsch an (Pruefsumme)", "{} arrived damaged (checksum)"),
        ("der Rest eines frueheren Ladens passt nicht", "the rest of an earlier download does not fit"),
        ("narrator.txt ist leer", "narrator.txt is empty"),
        ("narrator.txt: '{}' ist nicht Name, Bytes, SHA-256", "narrator.txt: '{}' is not name, bytes, SHA-256"),
        ("narrator.txt: '{}' ist kein Dateiname mit .gguf", "narrator.txt: '{}' is not a file name with .gguf"),
    ]);

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_datei(name: &str, rate: u32, sekunden: f32, kanaele: u16) -> String {
        let p = std::env::temp_dir().join(format!("narrator-{}-{}", std::process::id(), name));
        let n = (rate as f32 * sekunden) as usize;
        let daten: Vec<u8> = (0..n).flat_map(|i| {
            let v = ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 16000.0) as i16;
            (0..kanaele).flat_map(move |k| (if k == 0 { v } else { 0 }).to_le_bytes())
        }).collect();
        std::fs::write(&p, wav::schreiben(rate, kanaele, 1, 16, &daten)).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn aufnahme_wird_24_khz_mono() {
        let a = aufnahme(&wav_datei("a.wav", 24000, 2.0, 1)).unwrap();
        assert_eq!(a.len(), 48000);
        // 44,1 kHz und Stereo mit einem stummen Kanal: so lang wie zuvor, halb so laut
        let b = aufnahme(&wav_datei("b.wav", 44100, 2.0, 2)).unwrap();
        assert_eq!(b.len(), 48000);
        let spitze = |t: &[f32]| t[1000..40000].iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!((spitze(&a) - 0.488).abs() < 0.01 && (spitze(&b) - 0.244).abs() < 0.01, "{} {}", spitze(&a), spitze(&b));
        assert!(aufnahme(&wav_datei("c.wav", 24000, 0.5, 1)).unwrap_err().contains("dauert 0.5 Sekunden"));
        assert!(aufnahme("gibt/es/nicht.wav").unwrap_err().contains("nicht lesen"));
    }
}
