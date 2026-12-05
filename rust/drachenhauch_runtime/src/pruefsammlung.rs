//! Pruefsammlungen fuer `dhrt test`: viele Faelle in EINER Datei (`*.dhtest`).
//!
//! Ein Pruefprogramm (`*_pruefung.dh`) ist ein Programm, das mit `ASSERT` selbst
//! prueft. Die meisten Tests der Sprache sind aber Ausgabevergleiche: ein
//! kurzes Programm, eine erwartete Ausgabe -- 1084 der pytest-Tests sahen 2026-09
//! genau so aus (`assert run_gb(src) == "1\n2\n"`). Fuer die braucht es kein
//! Programm je Datei, sondern eine Sammlung:
//!
//! ```text
//! ' Kopfkommentar bis zum ersten Fall
//! === zaehler liefert drei Werte
//! FUNCTION z() AS INTEGER
//!     YIELD 1
//!     YIELD 2
//! END FUNCTION
//! DIM c AS COROUTINE : c = z()
//! PRINT CORO_RESUME(c)
//! PRINT CORO_RESUME(c)
//! --- erwartet
//! 1
//! 2
//! === Division durch Null bricht ab
//! PRINT 1 \ 0
//! --- fehler
//! Division durch Null
//! ```
//!
//! Abschnitte je Fall: der Quelltext (alles bis zum ersten `---`), `--- erwartet`
//! (die Ausgabe, Zeile fuer Zeile), `--- enthaelt` (jede Zeile muss in der
//! Ausgabe vorkommen), `--- fehler` (Rueckgabewert ungleich 0, und jede Zeile
//! des Blocks steht in der Fehlermeldung), `--- datei <name>` (eine Datei, die
//! vor dem Lauf neben dem Programm liegt -- fuer JSON, Karten, Bilder als Text;
//! `--- datei <name> base64` fuer Bytes, die kein Text sind: cp1252-Dateien,
//! ZIP-Archive, Bilder), `--- umgebung` (`NAME=WERT` je Zeile, z. B. `DHRT_FRAMES=1`). Ohne Erwartung
//! zaehlt ein Fall als bestanden, wenn er mit 0 endet -- wie ein Pruefprogramm.
//!
//! Jeder Fall laeuft als eigener `dhrt run`-Prozess in einem eigenen
//! Verzeichnis (die Prozessgrenze ist die Zusage, wie bei `TASK_START`); die
//! Faelle einer Datei laufen parallel. Der Vergleich ist zeilenweise; EIN
//! Zeilenumbruch am Ende wird beiderseits nicht gezaehlt, weil `PRINT x;` und
//! `PRINT x` sich in einer Sammlung sonst nicht unterscheiden liessen.
//!
//! Reine Logik ohne Prozess und ohne Dateisystem -- damit sie sich hier pruefen
//! laesst; der Laeufer steht in `main.rs::test_main`.

/// Ein Fall einer Sammlung.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fall {
    pub name: String,
    /// Zeile des `===` in der Datei (1-basiert), fuer die Meldung.
    pub zeile: usize,
    pub quelle: String,
    pub erwartet: Option<String>,
    /// `--- erwartet ungefaehr`: Zahlen in der Ausgabe duerfen um 1e-6 (relativ
    /// oder absolut) abweichen -- fuer SIN, SQR und alles, was auf drei
    /// Betriebssystemen in der letzten Stelle anders rundet.
    pub ungefaehr: bool,
    pub enthaelt: Vec<String>,
    pub fehler: Option<Vec<String>>,
    /// Beilagen als Bytes -- Text landet unveraendert (UTF-8), ein
    /// `base64`-Block dekodiert. Bytes, nicht String, weil eine cp1252-Datei
    /// oder ein ZIP-Archiv sich als String gar nicht halten liesse.
    pub dateien: Vec<(String, Vec<u8>)>,
    /// `--- verzeichnis name`: ein (leeres) Verzeichnis neben dem Programm --
    /// fuer DIRLIST, RMDIR und alles, was Ordner sehen will.
    pub verzeichnisse: Vec<String>,
    pub umgebung: Vec<(String, String)>,
    /// `--- bild [datei]`: Punktproben an einem Bild -- ohne Namen am
    /// Bildschirmfoto nach dem Lauf (der Laeufer setzt DHRT_SCREENSHOT und,
    /// falls die Umgebung keins nennt, DHRT_FRAMES=2), mit Namen an einer
    /// Datei, die das Programm selbst geschrieben hat.
    pub bild: Option<BildPruefung>,
    /// `--- ton datei.wav`: Proben an einer WAV-Datei, die das Programm
    /// geschrieben hat (`AUDIO_SAVE_WAV`) -- Kanaele, Bittiefe, Abtastrate,
    /// Dauer, Spitze und der Pegel in einem Zeitfenster.
    pub ton: Option<TonPruefung>,
    /// `--- system windows` (auch `posix`, `macos`, `linux`, mehrere durch
    /// Leerzeichen): der Fall gilt nur dort, anderswo ist er uebersprungen --
    /// fuer `SHELL("cmd", "/c", ...)` und alles, was ein Betriebssystem braucht.
    pub system: Option<Vec<String>>,
    /// `--- eingabe` (auch `--- eingabe base64`): was das Programm auf der
    /// Standardeingabe liest -- fuer INPUT und STDIN(). Ohne den Block ist
    /// stdin leer (nicht offen), wie bisher.
    pub eingabe: Option<Vec<u8>>,
    /// `--- argumente`: eine Zeile je Argument, landen hinter `--` (ARGC/ARG$).
    pub argumente: Vec<String>,
    /// `--- rueckgabe N`: der Rueckgabewert, den das Programm liefern muss
    /// (EXIT(N)); ohne Angabe 0, bei `--- fehler` ungleich 0.
    pub rueckgabe: Option<i32>,
    /// `--- stderr`: jede Zeile des Blocks steht in der Fehlerausgabe -- fuer
    /// EPRINT, ohne dass das Programm abbrechen muss (das verlangt `fehler`).
    pub stderr_enthaelt: Vec<String>,
    /// `--- programm pfad [nach MARKE]`: der Fall laeuft ein VORHANDENES
    /// Programm (Pfad relativ zur Sammlung) -- die IDE, ein Editor. Der
    /// Quelltext des Falls wird hinter der ersten Zeile MARKE eingeschoben
    /// (ohne Marke davor); so kommt `AUTOMATION_PLAY` hinein, oder ein Aufruf
    /// der Unterprogramme, die geprueft werden sollen.
    pub programm: Option<String>,
    pub nach: Option<String>,
    /// `--- inhalt datei` / `--- ohne datei`: nach dem Lauf stehen diese Zeilen
    /// in der Datei (bzw. keine davon) -- fuer Protokolle und gesicherte Dateien.
    pub inhalte: Vec<(String, Vec<String>, bool)>,
    /// `--- streichen ZEILE`: diese Zeile fehlt in der Kopie des Programms
    /// (etwa `WINDOW_MAXIMIZE()`, damit Klicklagen fest sind).
    pub streichen: Vec<String>,
    /// `--- nachher`: ein zweites Programm, das NACH dem ersten im Fallordner
    /// laeuft und liest, was es geschrieben hat -- `erwartet`/`enthaelt`
    /// gelten dann fuer SEINE Ausgabe. So prueft die Laufzeit selbst
    /// (ANIM_FSM_LOAD, JSON_*) statt eines fremden Lesers in Python.
    pub nachher: Option<String>,
    /// `--- vorher`: ein Hilfsprogramm VOR dem Hauptlauf, im Fallordner --
    /// etwa ein git-Repository anlegen (`PROCESS_START("git", ...)`).
    pub vorher: Option<String>,
    /// `--- zwischen` und `--- nochmal`, in der Reihenfolge der Datei: nach dem
    /// Hauptlauf und vor `--- nachher`. So laesst sich pruefen, was ein Werkzeug
    /// ueber einen Neustart hinweg behaelt, oder aus dem Bild eines ersten
    /// Laufs die Klicklage fuer den zweiten ausrechnen.
    pub schritte: Vec<Schritt>,
    /// `--- einschub nach MARKE`: ein WEITERER Einschub hinter einer anderen
    /// Zeile des Programms (mehrere erlaubt). Der Quelltext des Falls steht
    /// meist oben (Hilfsfunktionen, DIM); ein Einschub in der Bildschleife
    /// misst dann je Bild und kann erst dort, mit fertiger Fenstergeometrie,
    /// die Aufnahme schreiben und abspielen.
    pub einschuebe: Vec<(String, String)>,
    /// `--- ersetzen ALT`: ALT muss GENAU EINMAL im Programm stehen und wird
    /// durch den Block ersetzt (Platzhalter `{sammlung}`/`{fall}` gelten).
    /// Fuer einen Dateidialog, den keine Aufnahme erreicht, oder das Ablesen
    /// eines Eingabefeldes -- ersetzt wird genau dieser Aufruf, alles dahinter
    /// bleibt der echte Code.
    pub ersetzungen: Vec<(String, String)>,
    /// `--- zeitgrenze N`: hoechstens N Sekunden fuer den ganzen Fall (alle
    /// Laeufe zusammen). Ohne Angabe gilt die der Sammlung bzw. die Vorgabe
    /// des Laeufers; ein Fall darueber wird samt Kindprozessen beendet und
    /// ist FEHL -- vorher hielt ein haengender Fall den ganzen Lauf an.
    pub zeitgrenze: Option<u64>,
}

/// Ein Schritt zwischen Hauptlauf und `--- nachher`.
#[derive(Debug, Clone, PartialEq)]
pub enum Schritt {
    /// `--- zwischen`: ein Hilfsprogramm in Drachenhauch im Fallordner.
    Zwischen(String),
    /// `--- nochmal [in ORDNER]`: das Programm noch einmal, mit der Umgebung
    /// des Falls; die Zeilen des Blocks sind seine Argumente. Ohne `in` im
    /// Fallordner, sonst in diesem Unterordner (er wird angelegt).
    Nochmal { ordner: Option<String>, argumente: Vec<String> },
}

/// Die erste Zeile, die (ohne Leerraum am Rand) `zeile` ist, entfernen.
pub fn streichen_zeile(programm: &str, zeile: &str) -> Result<String, String> {
    let ziel = zeile.trim();
    let mut aus = String::with_capacity(programm.len());
    let mut gefunden = false;
    for z in programm.split_inclusive('\n') {
        if !gefunden && z.trim() == ziel { gefunden = true; continue; }
        aus.push_str(z);
    }
    if !gefunden { return Err(format!("die zu streichende Zeile '{}' steht nicht im Programm", ziel)); }
    Ok(aus)
}

/// `alt` durch `neu` ersetzen -- nur, wenn `alt` GENAU EINMAL vorkommt. Zweimal
/// waere eine Vermutung darueber, welche Stelle gemeint ist; keinmal hiesse,
/// der Fall prueft ein Programm, das es so nicht mehr gibt.
pub fn ersetzen_einmal(programm: &str, alt: &str, neu: &str) -> Result<String, String> {
    match programm.matches(alt).count() {
        1 => Ok(programm.replacen(alt, neu, 1)),
        0 => Err(format!("der zu ersetzende Text '{}' steht nicht im Programm", alt)),
        n => Err(format!("der zu ersetzende Text '{}' steht {}-mal im Programm -- nicht eindeutig", alt, n)),
    }
}

/// Den Quelltext eines Falls in ein vorhandenes Programm einschieben: hinter
/// der ersten Zeile, die (ohne Leerraum am Rand) MARKE ist, ohne Marke an den
/// Anfang. Eine Marke, die es nicht gibt, ist ein Fehler -- sonst liefe das
/// Programm ohne den Einschub und der Fall pruefte etwas anderes als gedacht.
pub fn einschieben(programm: &str, nach: Option<&str>, einschub: &str) -> Result<String, String> {
    if einschub.trim().is_empty() { return Ok(programm.to_string()); }
    let marke = match nach {
        None => return Ok(format!("{}\n{}", einschub, programm)),
        Some(m) => m.trim(),
    };
    let mut aus = String::with_capacity(programm.len() + einschub.len() + 2);
    let mut gefunden = false;
    for z in programm.split_inclusive('\n') {
        aus.push_str(z);
        if !gefunden && z.trim() == marke {
            gefunden = true;
            if !z.ends_with('\n') { aus.push('\n'); }
            aus.push_str(einschub);
            aus.push('\n');
        }
    }
    if !gefunden { return Err(format!("die Marke '{}' steht nicht im Programm", marke)); }
    Ok(aus)
}

/// `{sammlung}` und `{fall}` in Umgebung und Argumenten ersetzen.
/// Die Quelldateien, die ein Programm per `IMPORT "x.dh"` einbindet (relative
/// Pfade, wie sie dastehen). `--- programm` kopiert sie mit nach
/// `_programm/`, samt dem, was diese wiederum einbinden -- sonst liesse sich
/// ein Programm aus mehreren Dateien (die IDE) nicht pruefen. Eingebaute
/// Module (`IMPORT "json"`) und absolute Pfade zaehlen nicht.
pub fn importierte_dateien(text: &str) -> Vec<String> {
    let mut aus = Vec::new();
    for zeile in text.lines() {
        let t = zeile.trim_start();
        if t.len() < 7 || !t.get(..6).is_some_and(|k| k.eq_ignore_ascii_case("IMPORT")) { continue; }
        let rest = t[6..].trim_start();
        let Some(rest) = rest.strip_prefix('"') else { continue };
        let Some(ende) = rest.find('"') else { continue };
        let pfad = &rest[..ende];
        let p = std::path::Path::new(pfad);
        if !pfad.to_ascii_lowercase().ends_with(".dh") || p.is_absolute() || pfad.contains('{') { continue; }
        aus.push(pfad.to_string());
    }
    aus
}

pub fn platzhalter(text: &str, sammlung: &str, fall: &str) -> String {
    text.replace("{sammlung}", sammlung).replace("{fall}", fall)
}

/// Die Proben aus `--- inhalt`/`--- ohne` an einem Dateitext.
pub fn inhalt_pruefen(datei: &str, text: &str, zeilen: &[String], ohne: bool) -> Result<(), String> {
    for z in zeilen {
        let da = text.contains(z.as_str());
        if ohne && da { return Err(format!("'{}' sollte NICHT in {} stehen", z, datei)); }
        if !ohne && !da { return Err(format!("'{}' sollte in {} stehen", z, datei)); }
    }
    Ok(())
}

/// Passt die Liste aus `--- system` zu dieser Maschine? `posix` heisst
/// alles ausser Windows.
pub fn system_passt(systeme: &[String]) -> bool {
    system_passt_auf(systeme, std::env::consts::OS)
}

fn system_passt_auf(systeme: &[String], os: &str) -> bool {
    systeme.iter().any(|s| match s.as_str() {
        "posix" => os != "windows",
        andere => andere == os,
    })
}

/// Was `--- ton` an einer WAV-Datei pruefen soll.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TonPruefung {
    pub datei: String,
    pub proben: Vec<TonProbe>,
}

/// Eine Zeile im `--- ton`-Block. Pegel sind Spitzenwerte je 10-ms-Fenster
/// des ersten Kanals (die Huellkurve, grob abgetastet -- so massen die
/// pytest-Tests mit `_huelle`), Amplituden liegen in -1..1.
#[derive(Debug, Clone, PartialEq)]
pub enum TonProbe {
    /// `kanaele N`
    Kanaele(u16),
    /// `bits N`
    Bits(u16),
    /// `abtastrate N`
    Abtastrate(u32),
    /// `dauer S +-T` in Sekunden
    Dauer(f64, f64),
    /// `spitze X +-T` -- groesster Betrag ueber alle Kanaele
    Spitze(f64, f64),
    /// `pegel VON BIS < X` (jedes Fenster darunter), `pegel VON BIS > X`
    /// (jedes Fenster darueber), `pegel VON BIS X +-T` (jedes Fenster im Band);
    /// VON/BIS in Millisekunden, BIS ausschliesslich
    Pegel { von: u32, bis: u32, art: PegelArt },
    /// `kanaele gleich` / `kanaele verschieden` -- linker gegen rechten Kanal
    KanaeleGleich(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PegelArt { Unter(f64), Ueber(f64), Band(f64, f64) }

/// Eine gelesene WAV-Datei: Abtastwerte je Kanal in -1..1.
#[derive(Debug, Clone, PartialEq)]
pub struct Wav {
    pub abtastrate: u32,
    pub bits: u16,
    pub kanaele: Vec<Vec<f64>>,
}

/// RIFF/WAVE lesen: PCM 8 (vorzeichenlos), 16/24/32 (vorzeichenbehaftet) und
/// 32-Bit-Float. Eigener Leser, weil die Pruefung keine raylib braucht und
/// die Kanaele GETRENNT sehen muss (`sprache::wav_lesen` mittelt sie).
pub fn wav_lesen(daten: &[u8]) -> Result<Wav, String> {
    if daten.len() < 12 || &daten[0..4] != b"RIFF" || &daten[8..12] != b"WAVE" {
        return Err("kein RIFF/WAVE-Kopf".into());
    }
    let u16le = |p: usize| u16::from_le_bytes([daten[p], daten[p + 1]]);
    let u32le = |p: usize| u32::from_le_bytes([daten[p], daten[p + 1], daten[p + 2], daten[p + 3]]);
    let (mut format, mut kanaele, mut rate, mut bits) = (0u16, 0u16, 0u32, 0u16);
    let mut nutz: Option<&[u8]> = None;
    let mut p = 12;
    while p + 8 <= daten.len() {
        let kennung = &daten[p..p + 4];
        let laenge = u32le(p + 4) as usize;
        let anfang = p + 8;
        let ende = (anfang + laenge).min(daten.len());
        match kennung {
            b"fmt " => {
                if ende - anfang < 16 { return Err("fmt-Block zu kurz".into()); }
                format = u16le(anfang);
                kanaele = u16le(anfang + 2);
                rate = u32le(anfang + 4);
                bits = u16le(anfang + 14);
                // WAVE_FORMAT_EXTENSIBLE traegt das eigentliche Format im Unterblock
                if format == 0xFFFE && ende - anfang >= 26 { format = u16le(anfang + 24); }
            }
            b"data" => { nutz = Some(&daten[anfang..ende]); }
            _ => {}
        }
        p = anfang + laenge + (laenge & 1);
    }
    let nutz = nutz.ok_or("kein data-Block")?;
    if kanaele == 0 || rate == 0 { return Err("fmt-Block fehlt oder ist leer".into()); }
    let breite = (bits / 8) as usize;
    if breite == 0 { return Err(format!("Bittiefe {} nicht lesbar", bits)); }
    let mut spuren: Vec<Vec<f64>> = vec![Vec::new(); kanaele as usize];
    let rahmen = nutz.len() / (breite * kanaele as usize);
    for i in 0..rahmen {
        for k in 0..kanaele as usize {
            let o = (i * kanaele as usize + k) * breite;
            let s = &nutz[o..o + breite];
            let wert = match (format, bits) {
                (1, 8) => (s[0] as f64 - 128.0) / 127.0,
                (1, 16) => i16::from_le_bytes([s[0], s[1]]) as f64 / 32767.0,
                (1, 24) => (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f64 / 8_388_607.0,
                (1, 32) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64 / 2_147_483_647.0,
                (3, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
                _ => return Err(format!("Format {} mit {} Bit nicht lesbar", format, bits)),
            };
            spuren[k].push(wert);
        }
    }
    Ok(Wav { abtastrate: rate, bits, kanaele: spuren })
}

fn kommazahl(wort: &str, was: &str) -> Result<f64, String> {
    wort.parse::<f64>().map_err(|_| format!("{} '{}' ist keine Zahl", was, wort))
}

fn toleranz(wort: &str) -> Result<f64, String> {
    let t = wort.strip_prefix("+-").ok_or_else(|| format!("Toleranz '{}' schreibt man +-T", wort))?;
    kommazahl(t, "Toleranz")
}

/// Eine Zeile des `--- ton`-Blocks lesen.
pub fn ton_probe_parsen(zeile: &str) -> Result<TonProbe, String> {
    let w: Vec<&str> = zeile.split_whitespace().collect();
    match w.as_slice() {
        ["kanaele", "gleich"] => Ok(TonProbe::KanaeleGleich(true)),
        ["kanaele", "verschieden"] => Ok(TonProbe::KanaeleGleich(false)),
        ["kanaele", n] => Ok(TonProbe::Kanaele(zahl(n, "Kanaele")? as u16)),
        ["bits", n] => Ok(TonProbe::Bits(zahl(n, "Bits")? as u16)),
        ["abtastrate", n] => Ok(TonProbe::Abtastrate(zahl(n, "Abtastrate")?)),
        ["dauer", s, t] => Ok(TonProbe::Dauer(kommazahl(s, "Dauer")?, toleranz(t)?)),
        ["spitze", x, t] => Ok(TonProbe::Spitze(kommazahl(x, "Spitze")?, toleranz(t)?)),
        ["pegel", von, bis, "<", x] => Ok(TonProbe::Pegel { von: zahl(von, "von")?, bis: zahl(bis, "bis")?, art: PegelArt::Unter(kommazahl(x, "Pegel")?) }),
        ["pegel", von, bis, ">", x] => Ok(TonProbe::Pegel { von: zahl(von, "von")?, bis: zahl(bis, "bis")?, art: PegelArt::Ueber(kommazahl(x, "Pegel")?) }),
        ["pegel", von, bis, x, t] => Ok(TonProbe::Pegel { von: zahl(von, "von")?, bis: zahl(bis, "bis")?, art: PegelArt::Band(kommazahl(x, "Pegel")?, toleranz(t)?) }),
        _ => Err(format!("Probe '{}' nicht verstanden (kanaele N|gleich|verschieden, bits N, abtastrate N, dauer S +-T, spitze X +-T, pegel VON BIS <X | >X | X +-T)", zeile.trim())),
    }
}

/// Spitzenpegel je 10-ms-Fenster des ersten Kanals im Bereich [von, bis) ms.
fn huelle(w: &Wav, von: u32, bis: u32) -> Vec<f64> {
    let spur = &w.kanaele[0];
    let fenster = (w.abtastrate as usize / 100).max(1);
    let (a, b) = (von as usize / 10, bis as usize / 10);
    (a..b).filter_map(|i| {
        let s = &spur[(i * fenster).min(spur.len())..((i + 1) * fenster).min(spur.len())];
        if s.is_empty() { None } else { Some(s.iter().fold(0.0f64, |m, v| m.max(v.abs()))) }
    }).collect()
}

/// Alle Proben gegen die WAV; die erste, die nicht passt, ist die Meldung.
pub fn ton_pruefen(p: &TonPruefung, w: &Wav) -> Result<(), String> {
    let rahmen = w.kanaele.first().map_or(0, |k| k.len());
    for probe in &p.proben {
        match probe {
            TonProbe::Kanaele(n) => if w.kanaele.len() != *n as usize {
                return Err(format!("{} Kanaele, erwartet {}", w.kanaele.len(), n));
            },
            TonProbe::Bits(n) => if w.bits != *n {
                return Err(format!("{} Bit, erwartet {}", w.bits, n));
            },
            TonProbe::Abtastrate(n) => if w.abtastrate != *n {
                return Err(format!("Abtastrate {}, erwartet {}", w.abtastrate, n));
            },
            TonProbe::Dauer(s, t) => {
                let ist = rahmen as f64 / w.abtastrate as f64;
                if (ist - s).abs() > *t {
                    return Err(format!("Dauer {:.4} s, erwartet {} +-{}", ist, s, t));
                }
            }
            TonProbe::Spitze(x, t) => {
                let ist = w.kanaele.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
                if (ist - x).abs() > *t {
                    return Err(format!("Spitze {:.4}, erwartet {} +-{}", ist, x, t));
                }
            }
            TonProbe::Pegel { von, bis, art } => {
                let h = huelle(w, *von, *bis);
                if h.is_empty() {
                    return Err(format!("Pegel {}..{} ms: kein Fenster (Datei ist {:.3} s lang)", von, bis, rahmen as f64 / w.abtastrate as f64));
                }
                let (min, max) = h.iter().fold((f64::MAX, 0.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
                let fehl = match art {
                    PegelArt::Unter(x) => (max >= *x).then(|| format!("Pegel {}..{} ms: Spitze {:.4}, sollte unter {} liegen", von, bis, max, x)),
                    PegelArt::Ueber(x) => (min <= *x).then(|| format!("Pegel {}..{} ms: leisestes Fenster {:.4}, sollte ueber {} liegen", von, bis, min, x)),
                    PegelArt::Band(x, t) => ((min - x).abs() > *t || (max - x).abs() > *t)
                        .then(|| format!("Pegel {}..{} ms: Fenster {:.4}..{:.4}, erwartet {} +-{}", von, bis, min, max, x, t)),
                };
                if let Some(m) = fehl { return Err(m); }
            }
            TonProbe::KanaeleGleich(gleich) => {
                if w.kanaele.len() < 2 { return Err(format!("nur {} Kanal -- Vergleich braucht zwei", w.kanaele.len())); }
                let ist_gleich = w.kanaele[0] == w.kanaele[1];
                if ist_gleich != *gleich {
                    return Err(if *gleich { "linker und rechter Kanal sind verschieden, erwartet gleich".into() }
                               else { "linker und rechter Kanal sind gleich, erwartet verschieden".into() });
                }
            }
        }
    }
    Ok(())
}

/// Was `--- bild` an einem Bild pruefen soll.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BildPruefung {
    pub datei: Option<String>,
    pub proben: Vec<Probe>,
}

/// Eine Zeile im `--- bild`-Block.
#[derive(Debug, Clone, PartialEq)]
pub enum Probe {
    /// `groesse B H`
    Groesse(u32, u32),
    /// `X Y #RRGGBB [+-N]` bzw. `X Y nicht #RRGGBB [+-N]` -- jeder Kanal darf
    /// um N abweichen (Kantenglaettung und Treiber runden verschieden).
    Farbe { x: u32, y: u32, rgb: [u8; 3], toleranz: u8, nicht: bool },
    /// `X Y = X2 Y2` bzw. `X Y <> X2 Y2` -- zwei Punkte gegeneinander, wenn
    /// die absolute Farbe egal ist (eine Kante ist da oder nicht).
    Vergleich { x: u32, y: u32, x2: u32, y2: u32, gleich: bool },
}

/// Ein dekodiertes Bild, zeilenweise RGB -- wie es der Laeufer aus der
/// PNG liest. Ohne raylib gibt es hier nichts zu dekodieren, deshalb ist die
/// Struktur schlicht und der Leser steht in main.rs hinter dem Grafik-Feature.
#[derive(Debug, Clone, PartialEq)]
pub struct Bild {
    pub breite: u32,
    pub hoehe: u32,
    pub pixel: Vec<[u8; 3]>,
}

impl Bild {
    fn punkt(&self, x: u32, y: u32) -> Result<[u8; 3], String> {
        if x >= self.breite || y >= self.hoehe {
            return Err(format!("Punkt ({}, {}) liegt ausserhalb des Bildes ({}x{})", x, y, self.breite, self.hoehe));
        }
        Ok(self.pixel[(y * self.breite + x) as usize])
    }
}

fn hex_farbe(wort: &str) -> Result<[u8; 3], String> {
    // Der Leser der Laufzeit (farbraum::hex_lesen); hier nur #RRGGBB/#RGB.
    let h = wort.strip_prefix('#').ok_or_else(|| format!("Farbe '{}' muss mit # beginnen (#RRGGBB oder #RGB)", wort))?;
    if h.len() != 6 && h.len() != 3 { return Err(format!("Farbe '{}' muss #RRGGBB oder #RGB sein", wort)); }
    let n = crate::farbraum::hex_lesen(wort).ok_or_else(|| format!("Farbe '{}' ist kein Hexwert", wort))? as u32;
    Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn zahl(wort: &str, was: &str) -> Result<u32, String> {
    wort.parse::<u32>().map_err(|_| format!("{} '{}' ist keine ganze Zahl", was, wort))
}

/// Eine Zeile des `--- bild`-Blocks lesen.
pub fn probe_parsen(zeile: &str) -> Result<Probe, String> {
    let w: Vec<&str> = zeile.split_whitespace().collect();
    match w.as_slice() {
        ["groesse", b, h] => Ok(Probe::Groesse(zahl(b, "Breite")?, zahl(h, "Hoehe")?)),
        [x, y, "=", x2, y2] | [x, y, "<>", x2, y2] => Ok(Probe::Vergleich {
            x: zahl(x, "x")?, y: zahl(y, "y")?, x2: zahl(x2, "x2")?, y2: zahl(y2, "y2")?, gleich: w[2] == "=",
        }),
        [x, y, rest @ ..] if !rest.is_empty() => {
            let (nicht, rest) = match rest {
                ["nicht", r @ ..] => (true, r),
                r => (false, r),
            };
            let (farbe, toleranz) = match rest {
                [f] => (hex_farbe(f)?, 0),
                [f, t] => {
                    let t = t.strip_prefix("+-").ok_or_else(|| format!("Toleranz '{}' schreibt man +-N", t))?;
                    (hex_farbe(f)?, zahl(t, "Toleranz")?.min(255) as u8)
                }
                _ => return Err(format!("Probe '{}' nicht verstanden", zeile.trim())),
            };
            Ok(Probe::Farbe { x: zahl(x, "x")?, y: zahl(y, "y")?, rgb: farbe, toleranz, nicht })
        }
        _ => Err(format!("Probe '{}' nicht verstanden (groesse B H | X Y [nicht] #RRGGBB [+-N] | X Y = X2 Y2 | X Y <> X2 Y2)", zeile.trim())),
    }
}

fn farbe_text(c: [u8; 3]) -> String { format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }

fn nah(a: [u8; 3], b: [u8; 3], toleranz: u8) -> bool {
    (0..3).all(|i| (a[i] as i32 - b[i] as i32).abs() <= toleranz as i32)
}

/// raylib schreibt seine eigenen Meldungen auf stdout -- etwa `WARNING:
/// AUTOMATION: ...` beim Abspielen einer Aufnahmedatei, und der Wortlaut
/// haengt an der Datei und an der raylib-Fassung. Sie sind nicht die Ausgabe
/// des Programms und zaehlen fuer `--- erwartet`/`--- enthaelt` nicht (die
/// pytest-Tests filterten dieselben Praefixe).
pub fn ohne_logzeilen(stdout: &str) -> String {
    const PRAEFIXE: [&str; 4] = ["INFO: ", "WARNING: ", "TRACE: ", "DEBUG: "];
    stdout.lines()
        .filter(|z| !PRAEFIXE.iter().any(|p| z.starts_with(p)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Alle Proben gegen das Bild; die erste, die nicht passt, ist die Meldung.
pub fn bild_pruefen(p: &BildPruefung, b: &Bild) -> Result<(), String> {
    for probe in &p.proben {
        match probe {
            Probe::Groesse(bw, bh) => {
                if (b.breite, b.hoehe) != (*bw, *bh) {
                    return Err(format!("Bild ist {}x{}, erwartet {}x{}", b.breite, b.hoehe, bw, bh));
                }
            }
            Probe::Farbe { x, y, rgb, toleranz, nicht } => {
                let ist = b.punkt(*x, *y)?;
                let trifft = nah(ist, *rgb, *toleranz);
                if trifft == *nicht {
                    let tol = if *toleranz > 0 { format!(" +-{}", toleranz) } else { String::new() };
                    return Err(if *nicht {
                        format!("Punkt ({}, {}) ist {} -- sollte nicht {}{} sein", x, y, farbe_text(ist), farbe_text(*rgb), tol)
                    } else {
                        format!("Punkt ({}, {}) ist {}, erwartet {}{}", x, y, farbe_text(ist), farbe_text(*rgb), tol)
                    });
                }
            }
            Probe::Vergleich { x, y, x2, y2, gleich } => {
                let (a, c) = (b.punkt(*x, *y)?, b.punkt(*x2, *y2)?);
                if (a == c) != *gleich {
                    return Err(format!("Punkt ({}, {}) ist {}, Punkt ({}, {}) ist {} -- erwartet {}", x, y, farbe_text(a), x2, y2, farbe_text(c), if *gleich { "gleich" } else { "verschieden" }));
                }
            }
        }
    }
    Ok(())
}

/// Was ein Lauf ergeben hat.
#[derive(Debug, Clone, PartialEq)]
pub enum Ergebnis {
    Ok,
    Fehl(String),
    Uebersprungen(String),
}

/// Meldungen, an denen man eine Maschine ohne Bildschirm oder Soundkarte
/// erkennt -- dieselben wie in `tests/conftest.py`: ein Fall, der daran
/// scheitert, ist nicht falsch, er ist hier nicht pruefbar.
pub const KEIN_FENSTER: &[&str] = &[
    "Kein Fenster moeglich",              // dhrt seit 2026-09-19 (statt Panic)
    // Der Schlusssatz derselben Meldung: wer sie in eine Tabellenspalte
    // schneidet, verliert den ANFANG -- so kam sie aus `shoot.dh` als
    // "FEHLER mini  t). Ein Fenster brauchen SCREEN und ..." zurueck.
    "Ein Fenster brauchen SCREEN",
    // Dieselben auf Englisch: ein Programm, das DHRT_LANG=en setzt (das
    // englische Studio tut es fuer seine Meldungen), bekommt sie so.
    "No window possible",
    "need a window; PRINT, files",
    "Attempting to create window failed",
    "does not appear to support OpenGL",
    "Failed to initialize Window",
    "Failed to initialize platform",
];

/// Meldungen einer Maschine ohne Tonausgabe -- dieselbe Regel wie
/// [`KEIN_FENSTER`], aber mit eigenem Grund in der Bilanz (bis 2026.54 hiess
/// auch das "kein Fenster moeglich", Bericht 3, A4).
pub const KEIN_TON: &[&str] = &[
    "NoDefaultOutputDevice",
    // Kira/cpal ohne Tonausgabe unter Linux (GitHubs Laeufer, 2026-11-06):
    // ALSA meldet dort kein Standardgeraet, sondern ein nicht verfuegbares.
    "Audio-Geraet konnte nicht initialisiert werden",
];

/// Die Features, die einem Lauf mit `DHRT_NO_GRAPHICS=1` fehlen duerfen --
/// so heissen sie in der Meldung „(ohne grafik gebaut)“ (`bau::FEATURES`).
/// Ein Fall, dem ein ANDERES Feature fehlt (seriell, netz ...), ist auch
/// dort falsch: die Featureliste der CI soll nicht still schrumpfen koennen.
const OHNE_GRAFIK_FEHLT: &[&str] = &["grafik", "grafik (OpenGL ES)", "dialoge", "video",
                                    "graphics", "dialogs"];

/// Ist die Zeile die Warnung beim IMPORT eines Moduls, das hier fehlt
/// („Modul 'x' gibt es in dieser Laufzeit nicht …“, `bau::import_warnung`)?
fn ist_import_warnung(z: &str) -> bool {
    z.contains("Modul '") || z.contains("Module '")
}

/// Das Feature einer Laufzeitmeldung „NAME: gibt es in dieser Laufzeit nicht
/// (ohne X gebaut)“ (auch englisch, auch die Formen von ffi und Paketen).
/// Die Warnung beim IMPORT zaehlt hier NICHT (siehe `fehlt_erlaubt`).
pub fn fehlendes_feature(zeile: &str) -> Option<&str> {
    let z = zeile.trim();
    if ist_import_warnung(z) { return None; }
    feature_in(z)
}

fn feature_in(z: &str) -> Option<&str> {
    for (vor, nach) in [("in dieser Laufzeit nicht (ohne ", " gebaut)"),
                        ("in this runtime (built without ", ")")] {
        if let Some(i) = z.find(vor) {
            let rest = &z[i + vor.len()..];
            if let Some(j) = rest.find(nach) { return Some(&rest[..j]); }
        }
    }
    None
}

/// Steht in der Ausgabe ein fehlender Befehl, dessen Feature diesem Lauf
/// fehlen darf? Nur mit `DHRT_NO_GRAPHICS` -- sonst ist nichts erlaubt.
/// `warnung`: auch die Warnung beim IMPORT eines Grafik-Moduls zaehlt. Das
/// gilt nur am ERGEBNIS (ein sonst falscher Fall): ein Kind, das `gui` oder
/// `imgfx` importiert, gibt die Warnung mit aus, und der Vergleich seiner
/// Ausgabe stimmt dann nicht. Ein Fall, der nur importiert und sonst stimmt,
/// laeuft -- bis 2026.54 wurde jeder Fall mit irgendeiner Warnung
/// uebersprungen, auch ein falscher, auch fuer seriell oder netz (Bericht 3,
/// A1).
fn fehlt_erlaubt(ohne_grafik: bool, stdout: &str, stderr: &str, warnung: bool) -> Option<String> {
    if !ohne_grafik { return None; }
    stderr.lines().chain(stdout.lines())
        .filter_map(|z| if warnung && ist_import_warnung(z) { feature_in(z.trim()) } else { fehlendes_feature(z) })
        .map(|f| f.to_lowercase())
        .find(|f| OHNE_GRAFIK_FEHLT.contains(&f.as_str()))
        .map(|f| format!("ohne {} gebaut", f))
}

/// Warum der Lauf hier nicht pruefbar ist -- an Meldungen erkannt, die es
/// nur auf einer Maschine ohne Bildschirm, ohne Tonausgabe oder in einem Bau
/// ohne Grafik gibt. EINE Regel fuer alle drei Arten (Bericht 3, A4).
fn nicht_pruefbar(stdout: &str, stderr: &str, ohne_grafik: bool, warnung: bool) -> Option<String> {
    if let Some(m) = KEIN_FENSTER.iter().find(|m| stderr.contains(*m) || stdout.contains(*m)) {
        return Some(format!("kein Fenster moeglich ({})", m));
    }
    if let Some(m) = KEIN_TON.iter().find(|m| stderr.contains(*m) || stdout.contains(*m)) {
        return Some(format!("keine Tonausgabe ({})", m));
    }
    fehlt_erlaubt(ohne_grafik, stdout, stderr, warnung)
}

#[derive(PartialEq, Clone, Copy)]
enum Abschnitt { Quelle, Erwartet, Enthaelt, Fehler, Datei, Verzeichnis, Umgebung, Bild, Ton, Eingabe, Argumente, Stderr, Inhalt, Nachher, Vorher, Zwischen, Nochmal, Einschub, Ersetzen }

/// Eine gelesene Sammlung: ihre Faelle und ob sie NACHEINANDER laufen muessen
/// (`--- seriell` im Kopf, vor dem ersten Fall) -- fuer Faelle, die sich ein
/// Betriebsmittel teilen, das es nur einmal gibt: die Zwischenablage, einen
/// festen Port, die Soundkarte.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sammlung {
    pub seriell: bool,
    /// `--- langsam` im Kopf: die Sammlung braucht lange (Fenster in Echtzeit,
    /// Durchlaeufe ueber das ganze Repo). `dhrt test --schnell` laesst sie aus.
    pub langsam: bool,
    /// `--- zeitgrenze N` im Kopf: gilt fuer jeden Fall ohne eigene.
    pub zeitgrenze: Option<u64>,
    pub faelle: Vec<Fall>,
}

/// Die Sekunden hinter `--- zeitgrenze`: eine ganze Zahl ab 1.
fn sekunden_lesen(arg: &str, nr: usize) -> Result<u64, String> {
    match arg.trim().parse::<u64>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(format!("Zeile {}: '--- zeitgrenze' braucht eine ganze Zahl Sekunden ab 1, nicht '{}'", nr + 1, arg.trim())),
    }
}

/// Die Faelle einer Sammlung lesen (ohne den Kopf; siehe `sammlung_parsen`).
#[cfg(test)]
pub fn parsen(text: &str) -> Result<Vec<Fall>, String> {
    sammlung_parsen(text).map(|s| s.faelle)
}

/// Eine Sammlung aus ihrem Text lesen.
pub fn sammlung_parsen(text: &str) -> Result<Sammlung, String> {
    let mut faelle: Vec<Fall> = Vec::new();
    let mut seriell = false;
    let mut langsam = false;
    let mut zeitgrenze: Option<u64> = None;
    let mut abschnitt = Abschnitt::Quelle;
    let mut puffer: Vec<String> = Vec::new();
    let mut datei_name = String::new();
    let mut datei_b64 = false;

    fn abschliessen(f: &mut Fall, a: Abschnitt, puffer: &mut Vec<String>, datei_name: &str, datei_b64: bool) -> Result<(), String> {
        let text = puffer.join("\n");
        match a {
            Abschnitt::Quelle => f.quelle = text,
            // Leerzeilen am Ende des Blocks sind der Abstand zum naechsten Fall,
            // keine erwartete Ausgabe.
            Abschnitt::Erwartet => {
                let mut z: Vec<&String> = puffer.iter().collect();
                while z.last().is_some_and(|s| s.trim().is_empty()) { z.pop(); }
                f.erwartet = Some(z.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"));
            }
            Abschnitt::Enthaelt => f.enthaelt.extend(puffer.iter().filter(|z| !z.trim().is_empty()).cloned()),
            Abschnitt::Fehler => {
                let zeilen: Vec<String> = puffer.iter().filter(|z| !z.trim().is_empty()).cloned().collect();
                f.fehler = Some(zeilen);
            }
            Abschnitt::Datei => {
                // Base64 darf umbrochen sein (76 Zeichen je Zeile ist ueblich):
                // aller Leerraum faellt vor dem Dekodieren weg.
                let bytes = if datei_b64 {
                    let dicht: String = text.split_whitespace().collect();
                    crate::builtins::b64_decode(&dicht)
                        .map_err(|e| format!("Fall '{}', Beilage '{}': kein gueltiges Base64 ({})", f.name, datei_name, e))?
                } else {
                    text.into_bytes()
                };
                f.dateien.push((datei_name.to_string(), bytes));
            }
            Abschnitt::Eingabe => {
                // wie bei datei: Base64 optional, eine Leerzeile am Ende ist der Endumbruch
                let bytes = if datei_b64 {
                    let dicht: String = text.split_whitespace().collect();
                    crate::builtins::b64_decode(&dicht)
                        .map_err(|e| format!("Fall '{}', --- eingabe: kein gueltiges Base64 ({})", f.name, e))?
                } else {
                    text.into_bytes()
                };
                f.eingabe = Some(bytes);
            }
            Abschnitt::Argumente => f.argumente.extend(puffer.iter().filter(|z| !z.trim().is_empty()).map(|z| z.trim().to_string())),
            Abschnitt::Stderr => f.stderr_enthaelt.extend(puffer.iter().filter(|z| !z.trim().is_empty()).cloned()),
            // `datei_b64` traegt hier "ohne" -- derselbe Merker fuer die Art des Blocks.
            Abschnitt::Nachher => f.nachher = Some(text),
            Abschnitt::Vorher => f.vorher = Some(text),
            // `datei_name` traegt hier die Marke aus `--- einschub nach MARKE`.
            Abschnitt::Einschub => f.einschuebe.push((datei_name.to_string(), text.trim_end().to_string())),
            // `datei_name` traegt hier den alten Text aus `--- ersetzen ALT`.
            Abschnitt::Ersetzen => f.ersetzungen.push((datei_name.to_string(), text.trim_end().to_string())),
            Abschnitt::Zwischen => f.schritte.push(Schritt::Zwischen(text)),
            // `datei_name` traegt hier den Ordner aus `--- nochmal in ORDNER`.
            Abschnitt::Nochmal => f.schritte.push(Schritt::Nochmal {
                ordner: if datei_name.is_empty() { None } else { Some(datei_name.to_string()) },
                argumente: puffer.iter().filter(|z| !z.trim().is_empty()).map(|z| z.trim().to_string()).collect(),
            }),
            Abschnitt::Inhalt => f.inhalte.push((datei_name.to_string(),
                puffer.iter().filter(|z| !z.trim().is_empty()).cloned().collect(), datei_b64)),
            Abschnitt::Verzeichnis => {}      // der Name stand in der Kopfzeile, Inhalt gibt es keinen
            Abschnitt::Bild => {
                let bp = f.bild.get_or_insert_with(BildPruefung::default);
                for z in puffer.iter().map(|z| z.trim()).filter(|z| !z.is_empty() && !z.starts_with('\'')) {
                    bp.proben.push(probe_parsen(z).map_err(|e| format!("Fall '{}', --- bild: {}", f.name, e))?);
                }
            }
            Abschnitt::Ton => {
                let tp = f.ton.get_or_insert_with(TonPruefung::default);
                for z in puffer.iter().map(|z| z.trim()).filter(|z| !z.is_empty() && !z.starts_with('\'')) {
                    tp.proben.push(ton_probe_parsen(z).map_err(|e| format!("Fall '{}', --- ton: {}", f.name, e))?);
                }
            }
            Abschnitt::Umgebung => {
                for z in puffer.iter().filter(|z| !z.trim().is_empty()) {
                    if let Some((k, v)) = z.split_once('=') {
                        f.umgebung.push((k.trim().to_string(), v.trim().to_string()));
                    }
                }
            }
        }
        puffer.clear();
        Ok(())
    }

    for (nr, roh) in text.lines().enumerate() {
        let zeile = roh.trim_end_matches('\r');
        if let Some(rest) = zeile.strip_prefix("=== ") {
            if let Some(f) = faelle.last_mut() { abschliessen(f, abschnitt, &mut puffer, &datei_name, datei_b64)?; }
            let name = rest.trim().to_string();
            if name.is_empty() { return Err(format!("Zeile {}: ein Fall braucht einen Namen hinter '==='", nr + 1)); }
            if faelle.iter().any(|f| f.name == name) {
                return Err(format!("Zeile {}: den Fall '{}' gibt es schon", nr + 1, name));
            }
            faelle.push(Fall { name, zeile: nr + 1, ..Default::default() });
            abschnitt = Abschnitt::Quelle;
            continue;
        }
        if faelle.is_empty() {                       // Kopfkommentar vor dem ersten Fall
            if zeile.trim() == "--- seriell" { seriell = true; }
            else if zeile.trim() == "--- langsam" { langsam = true; }
            else if let Some(arg) = zeile.trim().strip_prefix("--- zeitgrenze") {
                zeitgrenze = Some(sekunden_lesen(arg, nr)?);
            }
            else if zeile.starts_with("--- ") { return Err(format!("Zeile {}: vor dem ersten Fall ist nur '--- seriell', '--- langsam' oder '--- zeitgrenze N' erlaubt", nr + 1)); }
            // Als Kommentar geschrieben gilt der Schalter nicht -- zwei
            // Sammlungen liefen so stillschweigend parallel.
            else if let Some(w) = zeile.trim().strip_prefix('\'').map(str::trim) {
                if w == "--- seriell" || w == "--- langsam" || w.starts_with("--- zeitgrenze") {
                    return Err(format!("Zeile {}: '{}' steht als Kommentar da und gilt so nicht -- ohne das ' davor schreiben", nr + 1, w));
                }
            }
            continue;
        }
        if let Some(rest) = zeile.strip_prefix("--- ") {
            let f = faelle.last_mut().unwrap();
            abschliessen(f, abschnitt, &mut puffer, &datei_name, datei_b64)?;
            let (wort, arg) = match rest.trim().split_once(char::is_whitespace) {
                Some((w, a)) => (w, a.trim()),
                None => (rest.trim(), ""),
            };
            abschnitt = match wort {
                "erwartet" => {
                    if arg == "ungefaehr" { f.ungefaehr = true; }
                    else if !arg.is_empty() { return Err(format!("Zeile {}: '--- erwartet {}' kenne ich nicht (nur 'ungefaehr')", nr + 1, arg)); }
                    Abschnitt::Erwartet
                }
                "enthaelt" => Abschnitt::Enthaelt,
                "fehler" => Abschnitt::Fehler,
                "umgebung" => Abschnitt::Umgebung,
                "datei" => {
                    if arg.is_empty() { return Err(format!("Zeile {}: '--- datei' braucht einen Namen", nr + 1)); }
                    let (name, art) = match arg.split_once(char::is_whitespace) {
                        Some((n, a)) => (n, a.trim()),
                        None => (arg, ""),
                    };
                    datei_b64 = match art {
                        "" => false,
                        "base64" => true,
                        other => return Err(format!("Zeile {}: '--- datei {} {}' kenne ich nicht (nur 'base64')", nr + 1, name, other)),
                    };
                    datei_name = name.to_string();
                    Abschnitt::Datei
                }
                "verzeichnis" => {
                    if arg.is_empty() { return Err(format!("Zeile {}: '--- verzeichnis' braucht einen Namen", nr + 1)); }
                    f.verzeichnisse.push(arg.to_string());
                    Abschnitt::Verzeichnis
                }
                "bild" => {
                    if f.bild.is_some() { return Err(format!("Zeile {}: '--- bild' gibt es in diesem Fall schon", nr + 1)); }
                    f.bild = Some(BildPruefung { datei: if arg.is_empty() { None } else { Some(arg.to_string()) }, proben: Vec::new() });
                    Abschnitt::Bild
                }
                "eingabe" => {
                    datei_b64 = match arg {
                        "" => false,
                        "base64" => true,
                        other => return Err(format!("Zeile {}: '--- eingabe {}' kenne ich nicht (nur 'base64')", nr + 1, other)),
                    };
                    Abschnitt::Eingabe
                }
                "argumente" => Abschnitt::Argumente,
                "stderr" => Abschnitt::Stderr,
                "programm" => {
                    if arg.is_empty() { return Err(format!("Zeile {}: '--- programm' braucht einen Pfad", nr + 1)); }
                    // `arg` ist schon beschnitten -- ein "nach" ohne Marke steht dann am Ende.
                    if arg.ends_with(" nach") { return Err(format!("Zeile {}: hinter 'nach' fehlt die Marke", nr + 1)); }
                    let (pfad, marke) = match arg.split_once(" nach ") {
                        Some((p, m)) => (p.trim(), Some(m.trim().to_string())),
                        None => (arg, None),
                    };
                    if marke.as_deref() == Some("") { return Err(format!("Zeile {}: hinter 'nach' fehlt die Marke", nr + 1)); }
                    f.programm = Some(pfad.to_string());
                    f.nach = marke;
                    Abschnitt::Verzeichnis        // kein Inhalt
                }
                "zeitgrenze" => {
                    if f.zeitgrenze.is_some() { return Err(format!("Zeile {}: '--- zeitgrenze' gibt es in diesem Fall schon", nr + 1)); }
                    f.zeitgrenze = Some(sekunden_lesen(arg, nr)?);
                    Abschnitt::Verzeichnis        // kein Inhalt
                }
                "streichen" => {
                    if arg.is_empty() { return Err(format!("Zeile {}: '--- streichen' braucht die Zeile, die fehlen soll", nr + 1)); }
                    f.streichen.push(arg.to_string());
                    Abschnitt::Verzeichnis        // kein Inhalt
                }
                "nachher" => {
                    if f.nachher.is_some() { return Err(format!("Zeile {}: '--- nachher' gibt es in diesem Fall schon", nr + 1)); }
                    Abschnitt::Nachher
                }
                "vorher" => {
                    if f.vorher.is_some() { return Err(format!("Zeile {}: '--- vorher' gibt es in diesem Fall schon", nr + 1)); }
                    Abschnitt::Vorher
                }
                "zwischen" => Abschnitt::Zwischen,
                "ersetzen" => {
                    if arg.is_empty() { return Err(format!("Zeile {}: '--- ersetzen' braucht den Text, der ersetzt werden soll", nr + 1)); }
                    datei_name = arg.to_string();
                    Abschnitt::Ersetzen
                }
                "einschub" => {
                    match arg.strip_prefix("nach ") {
                        Some(m) if !m.trim().is_empty() => datei_name = m.trim().to_string(),
                        _ => return Err(format!("Zeile {}: '--- einschub' braucht 'nach MARKE'", nr + 1)),
                    }
                    Abschnitt::Einschub
                }
                "nochmal" => {
                    datei_name = if arg.is_empty() { String::new() } else {
                        match arg.strip_prefix("in ") {
                            Some(o) if !o.trim().is_empty() => o.trim().to_string(),
                            _ => return Err(format!("Zeile {}: '--- nochmal {}' kenne ich nicht (nur 'nochmal' oder 'nochmal in ORDNER')", nr + 1, arg)),
                        }
                    };
                    Abschnitt::Nochmal
                }
                "inhalt" | "ohne" => {
                    if arg.is_empty() { return Err(format!("Zeile {}: '--- {}' braucht einen Dateinamen", nr + 1, wort)); }
                    datei_name = arg.to_string();
                    datei_b64 = wort == "ohne";
                    Abschnitt::Inhalt
                }
                "rueckgabe" => {
                    f.rueckgabe = Some(arg.parse::<i32>().map_err(|_| format!("Zeile {}: '--- rueckgabe' braucht eine ganze Zahl, nicht '{}'", nr + 1, arg))?);
                    Abschnitt::Verzeichnis        // kein Inhalt
                }
                "system" => {
                    let liste: Vec<String> = arg.split_whitespace().map(|s| s.to_lowercase()).collect();
                    if liste.is_empty() { return Err(format!("Zeile {}: '--- system' braucht windows, posix, macos oder linux", nr + 1)); }
                    if let Some(u) = liste.iter().find(|s| !["windows", "posix", "macos", "linux"].contains(&s.as_str())) {
                        return Err(format!("Zeile {}: '--- system {}' kenne ich nicht (windows, posix, macos, linux)", nr + 1, u));
                    }
                    f.system = Some(liste);
                    Abschnitt::Verzeichnis        // kein Inhalt -- wie bei verzeichnis
                }
                "ton" => {
                    if arg.is_empty() { return Err(format!("Zeile {}: '--- ton' braucht den Namen der WAV-Datei", nr + 1)); }
                    if f.ton.is_some() { return Err(format!("Zeile {}: '--- ton' gibt es in diesem Fall schon", nr + 1)); }
                    f.ton = Some(TonPruefung { datei: arg.to_string(), proben: Vec::new() });
                    Abschnitt::Ton
                }
                other => return Err(format!("Zeile {}: unbekannter Abschnitt '--- {}' (erwartet, enthaelt, fehler, stderr, rueckgabe, datei, verzeichnis, umgebung, eingabe, argumente, bild, ton, system, programm, einschub, ersetzen, streichen, vorher, zwischen, nochmal, nachher, inhalt, ohne)", nr + 1, other)),
            };
            continue;
        }
        // Hinter einem Kopf ohne Inhalt (`--- programm`, `--- verzeichnis`,
        // `--- streichen` ...) wurde Text bisher stillschweigend uebergangen --
        // der Quelltext eines Falls hinter `--- programm` lief so nie.
        if matches!(abschnitt, Abschnitt::Verzeichnis) && !zeile.trim().is_empty() && !zeile.trim_start().starts_with('\'') {
            return Err(format!("Zeile {}: hier gilt kein Inhalt, die Zeile wuerde uebergangen -- der Quelltext eines Falls steht VOR '--- programm'", nr + 1));
        }
        puffer.push(zeile.to_string());
    }
    if let Some(f) = faelle.last_mut() { abschliessen(f, abschnitt, &mut puffer, &datei_name, datei_b64)?; }
    for f in &faelle {
        // Ein Fall mit `--- programm` darf ohne eigenen Quelltext sein.
        if f.quelle.trim().is_empty() && f.programm.is_none() {
            return Err(format!("Zeile {}: der Fall '{}' hat keinen Quelltext", f.zeile, f.name));
        }
    }
    Ok(Sammlung { seriell, langsam, zeitgrenze, faelle })
}

/// Leerzeilen am Ende zaehlen nicht, Windows-Umbrueche auch nicht -- in einer
/// Sammlung ist die Leerzeile am Blockende der Abstand zum naechsten Fall, und
/// dieselbe Regel muss fuer die Ausgabe gelten, sonst waere ein `PRINT ""` als
/// letzte Zeile nie zu treffen.
fn glatt(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
    let mut zeilen: Vec<&str> = s.split('\n').collect();
    while zeilen.last().is_some_and(|z| z.trim().is_empty()) { zeilen.pop(); }
    zeilen.join("\n")
}

/// Zeilenweise gleich, wobei Zahlen um 1e-6 abweichen duerfen. Verglichen
/// wird je Zeile Wort fuer Wort (getrennt an Leerraum und Komma); ein Wort,
/// das auf beiden Seiten als Zahl lesbar ist, zaehlt numerisch, alles andere
/// wortgleich.
fn gleich_ungefaehr(erwartet: &str, ist: &str) -> bool {
    let e: Vec<&str> = erwartet.lines().collect();
    let i: Vec<&str> = ist.lines().collect();
    if e.len() != i.len() { return false; }
    let teile = |z: &str| -> Vec<String> {
        z.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')' || c == '[' || c == ']')
            .filter(|s| !s.is_empty()).map(|s| s.to_string()).collect()
    };
    for (a, b) in e.iter().zip(i.iter()) {
        let (ta, tb) = (teile(a), teile(b));
        if ta.len() != tb.len() { return false; }
        for (x, y) in ta.iter().zip(tb.iter()) {
            if x == y { continue; }
            match (x.parse::<f64>(), y.parse::<f64>()) {
                (Ok(p), Ok(q)) => {
                    let tol = 1e-6_f64.max(p.abs().max(q.abs()) * 1e-6);
                    if (p - q).abs() > tol { return false; }
                }
                _ => return false,
            }
        }
    }
    true
}

/// Erste abweichende Zeile als lesbare Meldung.
fn unterschied(erwartet: &str, ist: &str) -> String {
    let e: Vec<&str> = erwartet.lines().collect();
    let i: Vec<&str> = ist.lines().collect();
    for n in 0..e.len().max(i.len()) {
        let a = e.get(n).copied();
        let b = i.get(n).copied();
        if a != b {
            return format!("Ausgabezeile {}: erwartet {}, erhalten {}", n + 1,
                           a.map(|s| format!("'{}'", sichtbar(s))).unwrap_or_else(|| "(nichts mehr)".into()),
                           b.map(|s| format!("'{}'", sichtbar(s))).unwrap_or_else(|| "(nichts mehr)".into()));
        }
    }
    "Ausgabe weicht ab".into()
}

/// Steuerzeichen in einer Meldung sichtbar: ein `\r` mitten in der Zeile
/// ueberschrieb sich im Terminal selbst, und „erwartet 'wert', erhalten
/// 'wert'“ sah gleich aus (bis 2026.54, Bericht 3, A7).
fn sichtbar(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\r' => r.push_str("\\r"),
            '\t' => r.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => r.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => r.push(c),
        }
    }
    r
}

/// Einen abgeschlossenen Lauf bewerten. `ohne_grafik`: ist `DHRT_NO_GRAPHICS`
/// gesetzt, ist ein fehlender Grafik-Builtin kein Fehlschlag (Build ohne raylib).
/// Darunter dasselbe Netz: **was an einer fehlenden Anzeige scheitert, ist
/// nicht falsch, sondern hier nicht pruefbar.**
///
/// Die Pruefung lag bis 2026-09-20 nur im Zweig `code != 0` und traf damit
/// genau die Faelle nicht, die ein KIND starten: die fangen dessen Scheitern
/// ab, geben es als Text aus und enden selbst mit 0. Auf dem Windows-Runner
/// (kein OpenGL-Treiber) waren das 24 Faelle in sieben Sammlungen -- sie
/// meldeten "erwartet '23 von 23 laufen', erhalten '... Kein Fenster
/// moeglich ...'", also einen Fehler, der nichts ueber den Code aussagt.
///
/// Geprueft wird deshalb ERST das Ergebnis: nur was sonst FEHL waere, wird
/// uebersprungen. Ein Fall, der die Meldung erwartet und trotzdem stimmt
/// (`kein_fenster.dhtest`), bleibt gruen -- sonst waere er stillschweigend
/// nie geprueft worden.
pub fn bewerten(fall: &Fall, code: i32, stdout: &str, stderr: &str, ohne_grafik: bool) -> Ergebnis {
    let e = bewerten_roh(fall, code, stdout, stderr, ohne_grafik);
    if matches!(e, Ergebnis::Fehl(_)) {
        if let Some(grund) = nicht_pruefbar(stdout, stderr, ohne_grafik, true) {
            return Ergebnis::Uebersprungen(grund);
        }
    }
    e
}

fn bewerten_roh(fall: &Fall, code: i32, stdout: &str, stderr: &str, ohne_grafik: bool) -> Ergebnis {
    // Ein Fall darf sich SELBST ueberspringen, wenn ihm ein fremdes Werkzeug
    // fehlt (node, git, cargo ...): die Zeile `UEBERSPRINGEN: <grund>` auf
    // stdout oder stderr. Die Alternative waere, im Fehlen des Werkzeugs die
    // erwarteten Zeilen zu ERFINDEN -- gruen und wertlos.
    for strom in [stdout, stderr] {
        if let Some(grund) = strom.lines().find_map(|z| z.trim().strip_prefix("UEBERSPRINGEN: ")) {
            return Ergebnis::Uebersprungen(grund.trim().to_string());
        }
    }
    // Bricht der Fall SELBST ab, wird hier schon entschieden -- vor der
    // Fehler-Erwartung: sonst koennte ein `--- fehler`-Fall gruen werden,
    // weil sein Suchwort zufaellig in der Kein-Fenster-Meldung steht. Den
    // umgekehrten Fall (Fall laeuft durch, das KIND bekam kein Fenster) faengt
    // `bewerten` am Ergebnis ab, siehe dort.
    if code != 0 {
        if let Some(grund) = nicht_pruefbar(stdout, stderr, ohne_grafik, false) {
            return Ergebnis::Uebersprungen(grund);
        }
    }
    // Ein Bau ohne Grafik meldet den fehlenden Befehl im Klartext -- auch
    // dann, wenn das Programm die Meldung selbst faengt und AUSGIBT (`TRY ...
    // CATCH e : PRINT e`) und mit 0 endet. Das faengt `bewerten` am Ergebnis
    // ab, wie ein fehlendes Fenster: nur was sonst FEHL waere, wird
    // uebersprungen. Bis 2026.54 stand die Pruefung hier, VOR den
    // Erwartungen, und galt fuer jedes Feature -- auf Linux und macOS lief
    // so jeder Fall mit einer IMPORT-Warnung nie, auch ein falscher
    // (Bericht 3, A1).
    let out = glatt(&ohne_logzeilen(stdout));
    if let Some(muster) = &fall.fehler {
        if code == 0 {
            return Ergebnis::Fehl("ein Fehler war erwartet, das Programm lief durch".into());
        }
        let meldung = glatt(stderr);
        for m in muster {
            if !meldung.contains(m.as_str()) {
                return Ergebnis::Fehl(format!("Fehlermeldung sollte '{}' enthalten, war: {}", m, meldung.lines().last().unwrap_or("")));
            }
        }
    } else if let Some(soll) = fall.rueckgabe {
        if code != soll {
            let letzte = glatt(stderr);
            return Ergebnis::Fehl(format!("Rueckgabewert {}, erwartet {}: {}", code, soll, letzte.lines().last().unwrap_or("(keine Meldung)")));
        }
    } else if code != 0 {
        let letzte = glatt(stderr);
        return Ergebnis::Fehl(format!("Rueckgabewert {}: {}", code, letzte.lines().last().unwrap_or("(keine Meldung)")));
    }
    for z in &fall.stderr_enthaelt {
        if !stderr.contains(z.as_str()) {
            return Ergebnis::Fehl(format!("Fehlerausgabe sollte '{}' enthalten, war: {}", z, glatt(stderr).lines().last().unwrap_or("(leer)")));
        }
    }
    if let Some(e) = &fall.erwartet {
        let e = glatt(e);
        let gleich = if fall.ungefaehr { gleich_ungefaehr(&e, &out) } else { e == out };
        if !gleich { return Ergebnis::Fehl(unterschied(&e, &out)); }
    }
    for z in &fall.enthaelt {
        if !out.contains(z.as_str()) {
            return Ergebnis::Fehl(format!("Ausgabe sollte '{}' enthalten", z));
        }
    }
    Ergebnis::Ok
}

#[cfg(test)]
mod tests {
    #[test]
    fn importierte_dateien_nur_relative_dh() {
        let t = "IMPORT \"gui\"
  import \"teile/a.dh\" AS a
IMPORT \"../b.dh\" ' x
IMPORT \"{sammlung}/c.dh\"
PRINT 1";
        assert_eq!(super::importierte_dateien(t), vec!["teile/a.dh".to_string(), "../b.dh".to_string()]);
    }

    #[test]
    fn importierte_dateien_zeile_mit_umlaut_vorn() {
        // Die sechs Bytes fuer "IMPORT" enden hier mitten im ue (2026-12-05: Absturz).
        let t = "en(\"Rückgängig\", \"Undo\")\nIMPORT \"a.dh\"";
        assert_eq!(super::importierte_dateien(t), vec!["a.dh".to_string()]);
    }

    use super::*;

    const BEISPIEL: &str = "' Kopf\n=== eins\nPRINT 1\n--- erwartet\n1\n=== zwei\nPRINT 1 \\ 0\n--- fehler\nDivision\n=== drei\nPRINT \"a\"\nPRINT \"b\"\n--- enthaelt\nb\n--- datei karte.json\n{\"x\": 1}\n--- umgebung\nDHRT_FRAMES=1\n";

    #[test]
    fn schalter_als_kommentar_ist_ein_fehler() {
        let e = sammlung_parsen("' Kopf
' --- seriell
=== a
PRINT 1
--- erwartet
1
").err().unwrap();
        assert!(e.contains("als Kommentar"), "{}", e);
        assert!(sammlung_parsen("' Kopf
--- seriell
=== a
PRINT 1
--- erwartet
1
").unwrap().seriell);
    }

    #[test]
    fn vorher_zwischen_nochmal_in_ihrer_reihenfolge() {
        let s = parsen(concat!(
            "=== zwei laeufe\n",
            "PRINT 1\n",
            "--- vorher\n",
            "PRINT \"vor\"\n",
            "--- nochmal in b\n",
            "zwei.dh\n",
            "--- zwischen\n",
            "PRINT \"mitte\"\n",
            "--- nochmal\n",
            "--- nachher\n",
            "PRINT \"danach\"\n",
            "--- erwartet\n",
            "danach\n",
        )).unwrap();
        let f = &s[0];
        assert_eq!(f.vorher.as_deref(), Some("PRINT \"vor\""));
        assert_eq!(f.schritte, vec![
            Schritt::Nochmal { ordner: Some("b".into()), argumente: vec!["zwei.dh".into()] },
            Schritt::Zwischen("PRINT \"mitte\"".into()),
            Schritt::Nochmal { ordner: None, argumente: vec![] },
        ]);
        assert_eq!(f.nachher.as_deref(), Some("PRINT \"danach\""));
        assert!(parsen("=== x\nPRINT 1\n--- nochmal b\n").unwrap_err().contains("nochmal in ORDNER"));
        assert!(parsen("=== x\nPRINT 1\n--- vorher\nPRINT 1\n--- vorher\nPRINT 2\n").unwrap_err().contains("schon"));
    }

    #[test]
    fn ersetzen_genau_einmal() {
        let f = parsen("=== ed\n--- programm x.dh\n--- ersetzen FILE_OPEN_DIALOG(\"Karte\", \"json\")\n\"{fall}/k.json\"\n\n--- erwartet\n1\n").unwrap();
        assert_eq!(f[0].ersetzungen, vec![("FILE_OPEN_DIALOG(\"Karte\", \"json\")".to_string(), "\"{fall}/k.json\"".to_string())]);
        assert!(parsen("=== a\nPRINT 1\n--- ersetzen\nX\n").is_err());
        assert_eq!(ersetzen_einmal("a = D()\nb = 1\n", "D()", "\"x\"").unwrap(), "a = \"x\"\nb = 1\n");
        assert!(ersetzen_einmal("D() D()", "D()", "1").unwrap_err().contains("2-mal"));
        assert!(ersetzen_einmal("x", "D()", "1").unwrap_err().contains("nicht im Programm"));
    }

    #[test]
    fn weitere_einschuebe() {
        let f = parsen("=== ed\nDIM n AS INTEGER\n--- programm x.dh nach SETFPS(60)\n--- einschub nach FLIP()\nn = n + 1\nPRINT n\n\n--- einschub nach WEND\nPRINT 0\n--- erwartet\n1\n").unwrap();
        assert_eq!(f[0].einschuebe, vec![("FLIP()".to_string(), "n = n + 1\nPRINT n".to_string()),
                                         ("WEND".to_string(), "PRINT 0".to_string())]);
        assert!(parsen("=== a\nPRINT 1\n--- einschub\nX\n").is_err());
        assert!(parsen("=== a\nPRINT 1\n--- einschub nach \nX\n").is_err());
    }

    #[test]
    fn streichen_und_nachher() {
        let f = parsen("=== ed\nAUTOMATION_PLAY(\"ev.txt\")\n--- programm ../../examples/198.dh nach SETFPS(60)\n--- streichen WINDOW_MAXIMIZE()\n--- nachher\nPRINT 1\nPRINT 2\n\n--- erwartet\n1\n2\n").unwrap();
        assert_eq!(f[0].streichen, vec!["WINDOW_MAXIMIZE()".to_string()]);
        assert_eq!(f[0].nachher.as_deref().map(str::trim_end), Some("PRINT 1\nPRINT 2"));
        assert_eq!(f[0].erwartet.as_deref(), Some("1\n2"));
        assert!(parsen("=== a\nPRINT 1\n--- streichen\n").is_err());
        assert!(parsen("=== a\nPRINT 1\n--- nachher\nPRINT 1\n--- nachher\nPRINT 2\n").is_err());
        let p = "SETFPS(60)\r\nWINDOW_MAXIMIZE()\r\nPRINT 1\r\n";
        assert_eq!(streichen_zeile(p, "WINDOW_MAXIMIZE()").unwrap(), "SETFPS(60)\r\nPRINT 1\r\n");
        assert!(streichen_zeile(p, "GIBTS()").unwrap_err().contains("GIBTS()"));
    }

    #[test]
    fn text_hinter_programm_ist_ein_fehler() {
        // Der Quelltext gehoert VOR `--- programm`; dahinter lief er nie.
        let e = parsen("=== f\n--- programm werkzeug.dh nach X()\nPRINT 1\n").unwrap_err();
        assert!(e.contains("Zeile 3") && e.contains("VOR '--- programm'"), "{}", e);
        // Leerzeilen und Kommentare sind dort harmlos.
        assert!(parsen("=== f\nPRINT 1\n--- programm werkzeug.dh\n' nur das Werkzeug\n\n").is_ok());
        assert!(parsen("=== f\nPRINT 1\n--- zeitgrenze 5\nPRINT 2\n").is_err());
    }

    #[test]
    fn programm_einschub_und_dateiproben() {
        let f = parsen("=== ide\nAUTOMATION_PLAY(\"ev.txt\")\n--- programm ../../ide/ide.dh nach SETFPS(60)\n--- umgebung\nDH_IDE_WURZEL={sammlung}/../..\n--- inhalt _programm/ide.log\nbereit\n\n--- ohne _programm/ide.log\nfehler\n=== leer\n--- programm werkzeug.dh\n").unwrap();
        assert_eq!(f[0].programm.as_deref(), Some("../../ide/ide.dh"));
        assert_eq!(f[0].nach.as_deref(), Some("SETFPS(60)"));
        assert_eq!(f[0].quelle, "AUTOMATION_PLAY(\"ev.txt\")");
        assert_eq!(f[0].inhalte, vec![
            ("_programm/ide.log".to_string(), vec!["bereit".to_string()], false),
            ("_programm/ide.log".to_string(), vec!["fehler".to_string()], true)]);
        assert_eq!(f[1].programm.as_deref(), Some("werkzeug.dh"));
        assert!(f[1].nach.is_none());
        // Ohne --- programm bleibt ein leerer Fall ein Fehler.
        assert!(parsen("=== a\n--- erwartet\n1\n").is_err());
        assert!(parsen("=== a\n--- programm x.dh nach \n").is_err());

        let p = "IMPORT \"gui\"\r\nSETFPS(60)\r\nPRINT 1\r\n";
        assert_eq!(einschieben(p, Some("SETFPS(60)"), "X").unwrap(), "IMPORT \"gui\"\r\nSETFPS(60)\r\nX\nPRINT 1\r\n");
        assert_eq!(einschieben(p, None, "X").unwrap(), format!("X\n{}", p));
        assert_eq!(einschieben(p, Some("GIBTS(0)"), "").unwrap(), p);
        assert!(einschieben(p, Some("GIBTS(0)"), "X").unwrap_err().contains("GIBTS(0)"));
        // nur die ERSTE Marke
        assert_eq!(einschieben("A\nA\n", Some("A"), "X").unwrap(), "A\nX\nA\n");

        assert_eq!(platzhalter("{sammlung}/x {fall}", "S", "F"), "S/x F");
        assert!(inhalt_pruefen("d", "bereit\nende", &["bereit".into()], false).is_ok());
        assert!(inhalt_pruefen("d", "bereit", &["ende".into()], false).unwrap_err().contains("sollte in d"));
        assert!(inhalt_pruefen("d", "bereit", &["bereit".into()], true).unwrap_err().contains("NICHT"));
    }

    #[test]
    fn liest_faelle_und_abschnitte() {
        let f = parsen(BEISPIEL).unwrap();
        assert_eq!(f.len(), 3);
        assert_eq!(f[0].name, "eins");
        assert_eq!(f[0].zeile, 2);
        assert_eq!(f[0].quelle, "PRINT 1");
        assert_eq!(f[0].erwartet.as_deref(), Some("1"));
        assert_eq!(parsen("=== a\nPRINT 1\n--- erwartet\n1\n\n\n").unwrap()[0].erwartet.as_deref(), Some("1"));
        assert_eq!(f[1].fehler.as_ref().unwrap(), &vec!["Division".to_string()]);
        assert_eq!(f[2].enthaelt, vec!["b".to_string()]);
        assert_eq!(f[2].dateien, vec![("karte.json".to_string(), "{\"x\": 1}".to_string().into_bytes())]);
        assert_eq!(f[2].umgebung, vec![("DHRT_FRAMES".to_string(), "1".to_string())]);
        let v = parsen("=== a\nPRINT 1\n--- verzeichnis leer/tief\n--- erwartet\n1\n").unwrap();
        assert_eq!(v[0].verzeichnisse, vec!["leer/tief".to_string()]);
        assert_eq!(v[0].erwartet.as_deref(), Some("1"));
    }

    /// Eine WAV von Hand: 16 Bit, `kanaele` Kanaele, `rate` Hz, `werte` je
    /// Rahmen (ein Wert je Kanal, -1..1).
    fn wav_bauen(kanaele: u16, rate: u32, werte: &[f64]) -> Vec<u8> {
        let mut d = Vec::new();
        let n = werte.len() as u32 * 2;
        d.extend_from_slice(b"RIFF"); d.extend_from_slice(&(36 + n).to_le_bytes()); d.extend_from_slice(b"WAVE");
        d.extend_from_slice(b"fmt "); d.extend_from_slice(&16u32.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes()); d.extend_from_slice(&kanaele.to_le_bytes());
        d.extend_from_slice(&rate.to_le_bytes()); d.extend_from_slice(&(rate * kanaele as u32 * 2).to_le_bytes());
        d.extend_from_slice(&(kanaele * 2).to_le_bytes()); d.extend_from_slice(&16u16.to_le_bytes());
        d.extend_from_slice(b"data"); d.extend_from_slice(&n.to_le_bytes());
        for v in werte { d.extend_from_slice(&((v * 32767.0).round() as i16).to_le_bytes()); }
        d
    }

    #[test]
    fn tonproben_lesen_und_pruefen() {
        // 1000 Hz, mono, 100 ms: erste 50 ms still, dann 0.5 -- Fenster sind 10 ms (10 Rahmen)
        let mut werte = vec![0.0; 50];
        werte.extend(std::iter::repeat(0.5).take(50));
        let w = wav_lesen(&wav_bauen(1, 1000, &werte)).unwrap();
        assert_eq!((w.abtastrate, w.bits, w.kanaele.len(), w.kanaele[0].len()), (1000, 16, 1, 100));
        let f = parsen("=== a\nPRINT 1\n--- ton t.wav\nkanaele 1\nbits 16\nabtastrate 1000\ndauer 0.1 +-0.001\nspitze 0.5 +-0.01\npegel 0 50 < 0.01\npegel 50 100 > 0.4\npegel 50 100 0.5 +-0.01\n' Kommentar\n").unwrap();
        let tp = f[0].ton.as_ref().unwrap();
        assert_eq!(tp.datei, "t.wav");
        assert_eq!(tp.proben.len(), 8);
        assert_eq!(ton_pruefen(tp, &w), Ok(()));
        let falsch = |z: &str| ton_pruefen(&TonPruefung { datei: "t".into(), proben: vec![ton_probe_parsen(z).unwrap()] }, &w).unwrap_err();
        assert!(falsch("kanaele 2").contains("1 Kanaele, erwartet 2"));
        assert!(falsch("pegel 0 100 < 0.01").contains("sollte unter"));
        assert!(falsch("pegel 0 100 > 0.4").contains("leisestes Fenster"));
        assert!(falsch("dauer 0.2 +-0.01").contains("Dauer 0.1000 s"));
        assert!(falsch("kanaele gleich").contains("braucht zwei"));
        // Stereo: verschieden / gleich
        let st = wav_lesen(&wav_bauen(2, 1000, &[0.1, 0.2, 0.1, 0.2])).unwrap();
        assert_eq!(st.kanaele.len(), 2);
        assert_eq!(ton_pruefen(&TonPruefung { datei: "s".into(), proben: vec![TonProbe::KanaeleGleich(false)] }, &st), Ok(()));
        let gl = wav_lesen(&wav_bauen(2, 1000, &[0.1, 0.1, 0.2, 0.2])).unwrap();
        assert_eq!(ton_pruefen(&TonPruefung { datei: "s".into(), proben: vec![TonProbe::KanaeleGleich(true)] }, &gl), Ok(()));
        // 8 Bit ist vorzeichenlos
        let mut acht = wav_bauen(1, 1000, &[]);
        acht[34] = 8; acht[32] = 1;          // bits = 8, blockalign = 1
        let dl = acht.len(); acht.truncate(dl - 4); acht.extend_from_slice(&2u32.to_le_bytes()); acht.extend_from_slice(&[128u8, 255u8]);
        let w8 = wav_lesen(&acht).unwrap();
        assert_eq!(w8.bits, 8);
        assert!((w8.kanaele[0][0]).abs() < 1e-9 && (w8.kanaele[0][1] - 1.0).abs() < 1e-9);
        assert!(wav_lesen(b"nix").unwrap_err().contains("RIFF"));
        assert!(parsen("=== a\nPRINT 1\n--- ton\nkanaele 1\n").unwrap_err().contains("Namen der WAV"));
        assert!(parsen("=== a\nPRINT 1\n--- ton t.wav\nlaut 3\n").unwrap_err().contains("nicht verstanden"));
    }

    #[test]
    fn eingabe_argumente_rueckgabe_und_stderr() {
        let f = parsen("=== a\nPRINT ARG$(0)\n--- argumente\neins\n zwei drei \n--- eingabe\nAnna\nBerta\n\n--- rueckgabe 3\n--- stderr\nmeldung\n--- erwartet\neins\n").unwrap();
        assert_eq!(f[0].argumente, vec!["eins".to_string(), "zwei drei".to_string()]);
        assert_eq!(f[0].eingabe.as_deref(), Some(&b"Anna\nBerta\n"[..]));
        assert_eq!(f[0].rueckgabe, Some(3));
        assert_eq!(f[0].stderr_enthaelt, vec!["meldung".to_string()]);
        // Rueckgabewert muss stimmen, stderr muss die Zeile tragen
        assert_eq!(bewerten(&f[0], 3, "eins\n", "x meldung y\n", false), Ergebnis::Ok);
        assert!(matches!(bewerten(&f[0], 0, "eins\n", "meldung\n", false), Ergebnis::Fehl(m) if m.contains("erwartet 3")));
        assert!(matches!(bewerten(&f[0], 3, "eins\n", "", false), Ergebnis::Fehl(m) if m.contains("Fehlerausgabe sollte")));
        // ohne rueckgabe gilt 0 wie bisher; eingabe base64
        let g = parsen("=== b\nPRINT 1\n--- eingabe base64\nR3L8/mUK\n").unwrap();
        assert_eq!(g[0].eingabe.as_deref(), Some(&[0x47u8, 0x72, 0xFC, 0xFE, 0x65, 0x0A][..]));
        assert!(parsen("=== c\nPRINT 1\n--- rueckgabe drei\n").unwrap_err().contains("ganze Zahl"));
    }

    #[test]
    fn system_grenzt_einen_fall_ein() {
        let f = parsen("=== a\nPRINT SHELL(\"cmd\", \"/c\", \"exit 7\")\n--- system windows\n--- erwartet\n7\n").unwrap();
        assert_eq!(f[0].system.as_deref(), Some(&["windows".to_string()][..]));
        assert_eq!(f[0].erwartet.as_deref(), Some("7"));
        let w = vec!["windows".to_string()];
        assert!(system_passt_auf(&w, "windows") && !system_passt_auf(&w, "linux"));
        let p = vec!["posix".to_string()];
        assert!(system_passt_auf(&p, "macos") && system_passt_auf(&p, "linux") && !system_passt_auf(&p, "windows"));
        assert!(parsen("=== a\nPRINT 1\n--- system amiga\n").unwrap_err().contains("kenne ich nicht"));
        // Ein Fall ohne --- system gilt ueberall, und die Meldung beim Ueberspringen nennt das System
        assert_eq!(bewerten(&f[0], 0, "7\n", "", false), Ergebnis::Ok);
    }

    #[test]
    fn seriell_steht_im_kopf() {
        let s = sammlung_parsen("' Kopf\n--- seriell\n=== a\nPRINT 1\n").unwrap();
        assert!(s.seriell);
        assert_eq!(s.faelle.len(), 1);
        assert!(!sammlung_parsen("=== a\nPRINT 1\n").unwrap().seriell);
        assert!(sammlung_parsen("--- erwartet\n1\n=== a\nPRINT 1\n").unwrap_err().contains("nur '--- seriell'"));
    }

    #[test]
    fn langsam_steht_im_kopf() {
        let s = sammlung_parsen("' Kopf\n--- langsam\n--- seriell\n=== a\nPRINT 1\n").unwrap();
        assert!(s.langsam && s.seriell);
        assert!(!sammlung_parsen("=== a\nPRINT 1\n").unwrap().langsam);
    }

    #[test]
    fn zeitgrenze_im_kopf_und_je_fall() {
        let s = sammlung_parsen("--- zeitgrenze 120\n=== a\nPRINT 1\n=== b\nPRINT 2\n--- zeitgrenze 5\n").unwrap();
        assert_eq!(s.zeitgrenze, Some(120));
        assert_eq!(s.faelle[0].zeitgrenze, None);
        assert_eq!(s.faelle[1].zeitgrenze, Some(5));
        // der Block hat keinen Inhalt: die Quelle bleibt, wie sie war
        assert_eq!(s.faelle[1].quelle, "PRINT 2");
        assert!(sammlung_parsen("=== a\nPRINT 1\n--- zeitgrenze 0\n").unwrap_err().contains("ab 1"));
        assert!(sammlung_parsen("=== a\nPRINT 1\n--- zeitgrenze zwei\n").unwrap_err().contains("ganze Zahl"));
        assert!(sammlung_parsen("--- zeitgrenze\n=== a\nPRINT 1\n").is_err());
        assert!(sammlung_parsen("' --- zeitgrenze 9\n=== a\nPRINT 1\n").unwrap_err().contains("Kommentar"));
        assert!(sammlung_parsen("=== a\nPRINT 1\n--- zeitgrenze 3\n--- zeitgrenze 4\n").unwrap_err().contains("schon"));
    }

    #[test]
    fn raylib_meldungen_zaehlen_nicht_als_ausgabe() {
        let f = parsen("=== a\nPRINT 1\n--- erwartet\n1\n2\n").unwrap();
        let out = "WARNING: AUTOMATION: [ev.txt] Issue reading line to buffer\n1\nINFO: IMAGE: Data loaded successfully\n2\n";
        assert_eq!(bewerten(&f[0], 0, out, "", false), Ergebnis::Ok);
        assert_eq!(ohne_logzeilen("a\nTRACE: x\nb"), "a\nb");
        // Eine Leerzeile am Ende eines datei-Blocks ist der Endumbruch der Datei.
        let f = parsen("=== a\nPRINT 1\n--- datei ev.txt\nc 1\n\n--- erwartet\n1\n").unwrap();
        assert_eq!(f[0].dateien[0].1, b"c 1\n".to_vec());
        let f = parsen("=== a\nPRINT 1\n--- datei ev.txt\nc 1\n--- erwartet\n1\n").unwrap();
        assert_eq!(f[0].dateien[0].1, b"c 1".to_vec());
    }

    #[test]
    fn bildproben_lesen_und_pruefen() {
        let f = parsen("=== a\nSCREEN(4, 4)\n--- bild\ngroesse 4 4\n1 1 #FF0000\n2 2 nicht #F00\n0 0 #102030 +-16\n1 1 <> 0 0\n' Kommentar\n1 1 = 1 1\n").unwrap();
        let bp = f[0].bild.as_ref().unwrap();
        assert_eq!(bp.datei, None);
        assert_eq!(bp.proben.len(), 6);
        assert_eq!(bp.proben[1], Probe::Farbe { x: 1, y: 1, rgb: [255, 0, 0], toleranz: 0, nicht: false });
        assert_eq!(bp.proben[2], Probe::Farbe { x: 2, y: 2, rgb: [255, 0, 0], toleranz: 0, nicht: true });
        assert_eq!(bp.proben[3], Probe::Farbe { x: 0, y: 0, rgb: [16, 32, 48], toleranz: 16, nicht: false });
        // 4x4: (1,1) rot, sonst (20,40,60)
        let mut px = vec![[20u8, 40, 60]; 16];
        px[5] = [255, 0, 0];
        let b = Bild { breite: 4, hoehe: 4, pixel: px };
        assert_eq!(bild_pruefen(bp, &b), Ok(()));
        // Toleranz ueberschritten: (0,0) ist (20,40,60), erwartet (16,32,48) +-8 -> Blau weicht um 12 ab
        let eng = BildPruefung { datei: None, proben: vec![probe_parsen("0 0 #102030 +-8").unwrap()] };
        assert!(bild_pruefen(&eng, &b).unwrap_err().contains("erwartet #102030 +-8"));
        let nicht = BildPruefung { datei: None, proben: vec![probe_parsen("1 1 nicht #FF0000").unwrap()] };
        assert!(bild_pruefen(&nicht, &b).unwrap_err().contains("sollte nicht"));
        let raus = BildPruefung { datei: None, proben: vec![probe_parsen("9 0 #000000").unwrap()] };
        assert!(bild_pruefen(&raus, &b).unwrap_err().contains("ausserhalb"));
        let gr = BildPruefung { datei: None, proben: vec![Probe::Groesse(5, 4)] };
        assert!(bild_pruefen(&gr, &b).unwrap_err().contains("erwartet 5x4"));
        // Datei statt Bildschirmfoto, und Fehler im Block sind Dateifehler
        assert_eq!(parsen("=== a\nPRINT 1\n--- bild out.png\n0 0 #000\n").unwrap()[0].bild.as_ref().unwrap().datei.as_deref(), Some("out.png"));
        assert!(parsen("=== a\nPRINT 1\n--- bild\n0 0 rot\n").unwrap_err().contains("muss mit #"));
        assert!(parsen("=== a\nPRINT 1\n--- bild\nirgendwas\n").unwrap_err().contains("nicht verstanden"));
    }

    #[test]
    fn beilage_als_base64_wird_zu_bytes() {
        // "Köln" in cp1252: 4B F6 6C 6E -- als UTF-8-Text nicht darstellbar,
        // genau der Fall, fuer den es den Block gibt. Umbruch im Block ist erlaubt.
        let f = parsen("=== a\nPRINT 1\n--- datei alt.txt base64\nS/Zs\nbg==\n--- erwartet\n1\n").unwrap();
        assert_eq!(f[0].dateien, vec![("alt.txt".to_string(), vec![0x4B, 0xF6, 0x6C, 0x6E])]);
        assert_eq!(f[0].erwartet.as_deref(), Some("1"));
        assert!(parsen("=== a\nPRINT 1\n--- datei x.bin base64\n!!!\n").unwrap_err().contains("kein gueltiges Base64"));
        assert!(parsen("=== a\nPRINT 1\n--- datei x.bin hex\nff\n").unwrap_err().contains("nur 'base64'"));
    }

    #[test]
    fn doppelter_name_und_fehlender_quelltext_sind_fehler() {
        assert!(parsen("=== a\nPRINT 1\n=== a\nPRINT 2\n").unwrap_err().contains("gibt es schon"));
        assert!(parsen("=== a\n--- erwartet\n1\n").unwrap_err().contains("keinen Quelltext"));
        assert!(parsen("=== a\nPRINT 1\n--- sonstwas\n").unwrap_err().contains("unbekannter Abschnitt"));
        assert!(parsen("=== \nPRINT 1\n").unwrap_err().contains("Namen"));
    }

    /// Ein Fall, der ein KIND startet, faengt dessen Scheitern ab und endet
    /// selbst mit 0 -- ohne diese Pruefung meldete er auf einer Maschine ohne
    /// Anzeige einen Fehler, der nichts ueber den Code aussagt.
    #[test]
    fn kein_fenster_im_kind_ueberspringt_auch_bei_rueckgabe_null() {
        let f = &parsen(BEISPIEL).unwrap()[0];   // erwartet "1"
        let kind = "29_camera: Rueckgabe 2 -- CAMERA_X: Kein Fenster moeglich -- ...\n";
        assert!(matches!(bewerten(f, 0, kind, "", false), Ergebnis::Uebersprungen(_)));
        // Erfuellt der Fall seine Erwartung TROTZ der Meldung, bleibt er gruen:
        // sonst waere `kein_fenster.dhtest` stillschweigend nie geprueft.
        let erwartet_die_meldung = "=== meldung\nPRINT 1\n--- erwartet\nKein Fenster moeglich\n";
        let g = &parsen(erwartet_die_meldung).unwrap()[0];
        assert_eq!(bewerten(g, 0, "Kein Fenster moeglich\n", "", false), Ergebnis::Ok);
        // Und ohne die Meldung bleibt ein Fehler ein Fehler.
        assert!(matches!(bewerten(f, 0, "2\n", "", false), Ergebnis::Fehl(_)));
    }

    #[test]
    fn bewerten_vergleicht_zeilenweise_und_ohne_letzten_umbruch() {
        let f = &parsen(BEISPIEL).unwrap()[0];
        assert_eq!(bewerten(f, 0, "1\n", "", false), Ergebnis::Ok);
        assert_eq!(bewerten(f, 0, "1\r\n", "", false), Ergebnis::Ok);
        assert_eq!(bewerten(f, 0, "1", "", false), Ergebnis::Ok);
        assert_eq!(bewerten(f, 0, "1\n\n\n", "", false), Ergebnis::Ok);   // PRINT "" am Ende
        match bewerten(f, 0, "2\n", "", false) {
            Ergebnis::Fehl(m) => assert!(m.contains("Ausgabezeile 1") && m.contains("'1'") && m.contains("'2'"), "{}", m),
            r => panic!("{:?}", r),
        }
        match bewerten(f, 0, "1\n1\n", "", false) {
            Ergebnis::Fehl(m) => assert!(m.contains("(nichts mehr)"), "{}", m),
            r => panic!("{:?}", r),
        }
    }

    #[test]
    fn fehlerfall_braucht_rueckgabewert_und_meldung() {
        let f = &parsen(BEISPIEL).unwrap()[1];
        assert_eq!(bewerten(f, 1, "", "x.dh:1: Laufzeitfehler: Division durch Null\n", false), Ergebnis::Ok);
        assert!(matches!(bewerten(f, 0, "", "", false), Ergebnis::Fehl(_)));
        assert!(matches!(bewerten(f, 1, "", "etwas anderes", false), Ergebnis::Fehl(_)));
    }

    #[test]
    fn ungefaehr_laesst_zahlen_in_der_letzten_stelle_durch() {
        let f = &parsen("=== a\nPRINT SIN(1.0)\n--- erwartet ungefaehr\n0.8414709848078965 x (1, 2.5)\n").unwrap()[0];
        assert!(f.ungefaehr);
        assert_eq!(bewerten(f, 0, "0.8414709848078966 x (1, 2.5000000001)\n", "", false), Ergebnis::Ok);
        assert!(matches!(bewerten(f, 0, "0.8414 x (1, 2.5)\n", "", false), Ergebnis::Fehl(_)));
        assert!(matches!(bewerten(f, 0, "0.8414709848078965 y (1, 2.5)\n", "", false), Ergebnis::Fehl(_)));
        assert!(matches!(bewerten(f, 0, "0.8414709848078965 x (1, 2.5)\nmehr\n", "", false), Ergebnis::Fehl(_)));
        assert!(parsen("=== a\nPRINT 1\n--- erwartet genau\n1\n").unwrap_err().contains("kenne ich nicht"));
    }

    #[test]
    fn ohne_erwartung_zaehlt_der_rueckgabewert() {
        let f = &parsen("=== a\nPRINT 1\n").unwrap()[0];
        assert_eq!(bewerten(f, 0, "irgendwas\n", "", false), Ergebnis::Ok);
        assert!(matches!(bewerten(f, 3, "", "Fehler", false), Ergebnis::Fehl(_)));
    }

    #[test]
    fn selbst_uebersprungen_mit_grund() {
        let f = &Fall { name: "x".into(), quelle: String::new(), ..Default::default() };
        let e = bewerten(f, 0, "UEBERSPRINGEN: node fehlt
", "", false);
        match e {
            Ergebnis::Uebersprungen(g) => assert_eq!(g, "node fehlt"),
            andere => panic!("erwartet uebersprungen, war {:?}", andere),
        }
    }

    #[test]
    fn kein_fenster_und_ohne_grafik_werden_uebersprungen() {
        let f = &parsen("=== a\nSCREEN(1,1,\"t\",1)\n").unwrap()[0];
        assert!(matches!(bewerten(f, 1, "", "Attempting to create window failed", false), Ergebnis::Uebersprungen(_)));
        assert!(matches!(bewerten(f, 1, "", "SCREEN: gibt es in dieser Laufzeit nicht (ohne Grafik gebaut)", true), Ergebnis::Uebersprungen(_)));
        assert!(matches!(bewerten(f, 1, "", "SCREEN: gibt es in dieser Laufzeit nicht (ohne Grafik gebaut)", false), Ergebnis::Fehl(_)));
        // dieselben Meldungen auf Englisch (DHRT_LANG=en), auch auf stdout
        assert!(matches!(bewerten(f, 1, "", "SCREEN: No window possible -- there is no display", false), Ergebnis::Uebersprungen(_)));
        // der Satz seit 2026.54 (bau.rs), deutsch und englisch
        assert!(matches!(bewerten(f, 1, "", "SCREEN: gibt es in dieser Laufzeit nicht (ohne grafik gebaut)", true), Ergebnis::Uebersprungen(_)));
        let mit = &parsen("=== b
PRINT 1
--- erwartet
fertig
").unwrap()[0];
        assert!(matches!(bewerten(mit, 0, "VIDEO_LOAD: does not exist in this runtime (built without video)", "", true), Ergebnis::Uebersprungen(_)));
        assert!(matches!(bewerten(f, 1, "", "SCREEN: gibt es in dieser Laufzeit nicht (ohne grafik gebaut)", false), Ergebnis::Fehl(_)));
    }

    /// Bericht 3, A1: uebersprungen wird nur, was sonst FEHL waere, nur fuer
    /// die Features, die dem Lauf fehlen duerfen, und nie an der Warnung
    /// beim IMPORT.
    #[test]
    fn steuerzeichen_in_der_meldung_sichtbar() {
        let f = &parsen("=== a\nPRINT 1\n--- erwartet\nwert\n").unwrap()[0];
        match bewerten(f, 0, "we\rrt\n", "", false) {
            Ergebnis::Fehl(m) => assert!(m.contains("erhalten 'we\\rrt'"), "{}", m),
            andere => panic!("{:?}", andere),
        }
    }

    #[test]
    fn ohne_grafik_ueberspringt_nur_fehlendes_grafik_feature_am_ergebnis() {
        let f = &parsen("=== a
PRINT 2
--- erwartet
2
").unwrap()[0];
        let warnung = "Warnung: Modul 'serial' gibt es in dieser Laufzeit nicht (ohne seriell gebaut) -- jeder Aufruf meldet einen Fehler";
        let gui_warnung = "x.dh:1: Warnung: Modul 'gui' gibt es in dieser Laufzeit nicht (ohne grafik gebaut)";
        // richtige Ausgabe trotz Warnung: gruen
        assert_eq!(bewerten(f, 0, "2", warnung, true), Ergebnis::Ok);
        assert_eq!(bewerten(f, 0, "2", gui_warnung, true), Ergebnis::Ok);
        // falsche Ausgabe mit der Warnung eines Moduls, das nicht an der
        // Grafik haengt: FEHL; mit der eines Grafik-Moduls: uebersprungen
        // (die Warnung steht oft in der verglichenen Ausgabe eines Kindes)
        assert!(matches!(bewerten(f, 0, "3", warnung, true), Ergebnis::Fehl(_)));
        assert_eq!(bewerten(f, 0, "3", gui_warnung, true), Ergebnis::Uebersprungen("ohne grafik gebaut".into()));
        assert!(matches!(bewerten(f, 0, "3", gui_warnung, false), Ergebnis::Fehl(_)));
        // ein anderes Feature als Grafik fehlt: FEHL auch ohne Grafik
        assert!(matches!(bewerten(f, 1, "", "USB_LIST: gibt es in dieser Laufzeit nicht (ohne usb gebaut)", true), Ergebnis::Fehl(_)));
        assert!(matches!(bewerten(f, 0, "SERIAL_LIST: gibt es in dieser Laufzeit nicht (ohne seriell gebaut)", "", true), Ergebnis::Fehl(_)));
        // ein Grafik-Befehl fehlt und die Ausgabe stimmt deshalb nicht: uebersprungen
        assert_eq!(bewerten(f, 0, "GUI_WINDOW: gibt es in dieser Laufzeit nicht (ohne grafik gebaut)", "", true),
                   Ergebnis::Uebersprungen("ohne grafik gebaut".into()));
        // ... und stimmt sie trotzdem, bleibt er gruen
        assert_eq!(bewerten(f, 0, "2", "SCREEN: gibt es in dieser Laufzeit nicht (ohne grafik gebaut)", true), Ergebnis::Ok);
        // ffi und Pakete (eigene Satzform), englisch
        assert_eq!(fehlendes_feature("X: foreign libraries (DECLARE ... LIB) do not exist in this runtime (built without ffi)"), Some("ffi"));
        assert_eq!(fehlendes_feature("Module 'gui' does not exist in this runtime (built without graphics)"), None);
        // keine Tonausgabe hat ihren eigenen Grund
        assert_eq!(bewerten(f, 1, "", "AUDIO_INIT: NoDefaultOutputDevice", false), Ergebnis::Uebersprungen("keine Tonausgabe (NoDefaultOutputDevice)".into()));
    }
}
