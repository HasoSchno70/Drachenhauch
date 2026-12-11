//! `dhrt paket` -- Bibliotheken holen und teilen (docs/intern/entwurf-pakete.md).
//!
//!   dhrt paket hole                       alles aus paket.json holen
//!   dhrt paket hole <quelle> [--als name] eines dazunehmen
//!   dhrt paket entferne <name>
//!   dhrt paket liste
//!   dhrt paket neu [name]
//!
//! **Kein eigener Server**: eine Quelle ist `github:nutzer/repo@stand`, eine
//! https-Adresse (ZIP oder einzelne `.dh`) oder ein lokaler Ordner/ZIP. Ein
//! Stand ist immer genau angegeben -- "der neueste" waere morgen ein anderer.
//! `#ordner` hinter einer Quelle nimmt nur diesen Unterordner -- so koennen
//! mehrere Pakete in einem Repository liegen (`bibliotheken/` in diesem).
//!
//! **Pakete gehoeren zum Projekt**: sie landen in `pakete/<name>/` neben der
//! `paket.json`, und `IMPORT` sucht von der importierenden Datei aus nach
//! oben in jedem `pakete/` (preprocess::paketpfade). `paket.lock.json`
//! haelt fest, was tatsaechlich geholt wurde, samt SHA-256 -- kommt beim
//! naechsten Holen etwas anderes an, ist das ein Fehler statt eines stillen
//! Unterschieds.
//!
//! Beim Holen wird **nichts ausgefuehrt**; entpackt wird mit den Schutzregeln
//! des zip-Moduls (kein `..`, keine absoluten Pfade).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{json, Value};
use sha2::Digest;

pub const PAKET_JSON: &str = "paket.json";
const SPERRE_JSON: &str = "paket.lock.json";
const ORDNER: &str = "pakete";
/// Tiefe der Abhaengigkeiten -- ein Kreis ist schon vorher ein Fehler, das
/// hier faengt nur Unsinn ab.
const MAX_TIEFE: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub enum Art {
    GitHub { nutzer: String, repo: String, stand: String },
    Url(String),
    Lokal(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Quelle {
    pub roh: String,
    pub art: Art,
    pub name: String,
    /// `#bibliotheken/bestenliste`: nur dieser Ordner der Quelle ist das Paket.
    pub unterordner: Option<String>,
}

/// Eine Quelle lesen. `basis` ist der Ordner, zu dem ein lokaler Pfad
/// relativ ist (der Projektordner -- nicht der Arbeitsordner, sonst
/// hinge `dhrt paket hole` davon ab, wo man es aufruft).
pub fn quelle_lesen(roh: &str, basis: &Path) -> Result<Quelle, String> {
    let roh = roh.trim();
    if roh.is_empty() { return Err("leere Quelle".into()); }
    if let Some((vorn, sub)) = roh.rsplit_once('#') {
        let sub = sub.trim();
        let vorn_schraeg = sub.starts_with('/');
        let sub = sub.trim_end_matches('/');
        if sub.is_empty() || vorn_schraeg || sub.contains('\\')
            || sub.split('/').any(|t| t.is_empty() || t == "." || t == "..") {
            return Err(format!("'{}': hinter # steht ein Ordner der Quelle (ohne .. und ohne / vorn)", roh));
        }
        let mut q = quelle_lesen(vorn, basis)?;
        q.roh = roh.to_string();
        q.name = sub.rsplit('/').next().unwrap_or(sub).to_string();
        q.unterordner = Some(sub.to_string());
        return Ok(q);
    }
    if let Some(rest) = roh.strip_prefix("github:") {
        let (pfad, stand) = rest.split_once('@').ok_or_else(|| format!(
            "'{}': der Stand fehlt -- github:nutzer/repo@stand (ein Tag, Zweig oder Commit). \
             Ohne Stand holte jeder Rechner etwas anderes.", roh))?;
        let (nutzer, repo) = pfad.split_once('/').ok_or_else(||
            format!("'{}': erwartet github:nutzer/repo@stand", roh))?;
        if nutzer.is_empty() || repo.is_empty() || stand.is_empty() || repo.contains('/') {
            return Err(format!("'{}': erwartet github:nutzer/repo@stand", roh));
        }
        return Ok(Quelle { roh: roh.into(), name: repo.to_string(), unterordner: None,
            art: Art::GitHub { nutzer: nutzer.into(), repo: repo.into(), stand: stand.into() } });
    }
    if roh.starts_with("https://") || roh.starts_with("http://") {
        let ohne = roh.split(['?', '#']).next().unwrap_or(roh);
        let letzt = ohne.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        let name = letzt.strip_suffix(".zip").or_else(|| letzt.strip_suffix(".dh")).unwrap_or(letzt);
        return Ok(Quelle { roh: roh.into(), name: name.to_string(), unterordner: None, art: Art::Url(roh.into()) });
    }
    let pfad = basis.join(roh);
    let stamm = pfad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = stamm.strip_suffix(".zip").or_else(|| stamm.strip_suffix(".dh")).unwrap_or(&stamm).to_string();
    Ok(Quelle { roh: roh.into(), name, unterordner: None, art: Art::Lokal(pfad) })
}

/// Ein Paketname wird ein Ordnername und der erste Teil jedes IMPORTs.
pub fn name_pruefen(name: &str) -> Result<(), String> {
    if name.is_empty() || name.starts_with('.') || name == ORDNER
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
        return Err(format!("'{}' taugt nicht als Paketname (Buchstaben, Ziffern, _ - .) -- mit --als name einen anderen waehlen", name));
    }
    Ok(())
}

fn hex(b: &[u8]) -> String { crate::kodierung::hex_klein(b) }

// --- Welche Fassung ein Paket braucht (Plan 2026-11-28, Stufe 2) ----------

/// Eine Fassung `Jahr.Nummer[.Flick]` als vergleichbares Tripel.
pub fn fassung_lesen(t: &str) -> Option<(u32, u32, u32)> {
    let t = t.trim().trim_start_matches('v');
    let mut teile = t.split('.');
    let jahr = teile.next()?.parse().ok()?;
    let nummer = teile.next()?.parse().ok()?;
    let flick = match teile.next() { Some(f) => f.parse().ok()?, None => 0 };
    if teile.next().is_some() { return None; }
    Some((jahr, nummer, flick))
}

/// Die Fassung dieser Laufzeit, wie ein Mensch sie nennt (`2026.55`).
pub fn diese_fassung() -> String {
    let v = env!("CARGO_PKG_VERSION");
    v.strip_suffix(".0").unwrap_or(v).to_string()
}

/// Ist dieser Bau eine Vorschau, steht hier `<datum>.<commit>`
/// (`20261215.a1b2c3d`): `.github/workflows/vorschau.yml` setzt
/// `DHRT_VORSCHAU` beim Bauen. Eine Vorschau traegt die Nummer der letzten
/// stabilen Fassung und enthaelt alles von ihr und mehr -- fuer
/// Mindestfassungen zaehlt darum die Nummer allein.
pub fn vorschau() -> Option<&'static str> {
    option_env!("DHRT_VORSCHAU").filter(|v| !v.trim().is_empty())
}

/// Die Kennung dieses Baus: die Fassung aus Cargo.toml (`2026.62.0`), bei
/// einer Vorschau mit Datum und Commit (`2026.62.0-vorschau.20261215.a1b2c3d`).
/// Sie stempelt die .dhc -- zwei Vorschauen derselben Nummer koennen
/// verschiedenen Bytecode haben.
pub fn bau_kennung() -> String {
    kennung_aus(env!("CARGO_PKG_VERSION"), vorschau())
}

fn kennung_aus(fassung: &str, vorschau: Option<&str>) -> String {
    match vorschau {
        Some(v) => format!("{}-vorschau.{}", fassung, v.trim()),
        None => fassung.to_string(),
    }
}

/// Eine Kennung, wie ein Mensch sie liest: ohne die `.0`, die Cargo verlangt
/// (`2026.62-vorschau.20261215.a1b2c3d`).
pub fn kennung_anzeigen(k: &str) -> String {
    match k.split_once("-vorschau.") {
        Some((f, v)) => format!("{}-vorschau.{}", f.strip_suffix(".0").unwrap_or(f), v),
        None => k.strip_suffix(".0").unwrap_or(k).to_string(),
    }
}

/// `"dhrt": ">= 2026.60"` lesen. Erlaubt ist nur die kleinste Fassung
/// (`>=` oder die blosse Nummer) -- Bereiche gibt es ohne Verzeichnis der
/// Fassungen nicht (docs/intern/entwurf-pakete.md).
pub fn mindestfassung_lesen(t: &str) -> Result<(u32, u32, u32), String> {
    let roh = t.trim();
    let nummer = roh.strip_prefix(">=").unwrap_or(roh).trim();
    fassung_lesen(nummer).ok_or_else(|| format!(
        "\"dhrt\": \"{}\" -- erwartet die kleinste Fassung, mit der das Paket laeuft (\">= 2026.60\")", roh))
}

/// Nennt die paket.json in `dir` eine Fassung, die neuer ist als diese
/// Laufzeit, ist das ein Fehler mit beiden Nummern -- statt dass das Paket
/// spaeter an einem Befehl scheitert, den es hier noch nicht gibt.
pub fn mindestfassung_pruefen(dir: &Path, name: &str) -> Result<(), String> {
    let pj = dir.join(PAKET_JSON);
    if !pj.is_file() { return Ok(()); }
    let v = json_lesen(&pj)?;
    let Some(wunsch) = v.get("dhrt") else { return Ok(()) };
    let Some(t) = wunsch.as_str() else {
        return Err(format!("{}: \"dhrt\" ist ein Text wie \">= 2026.60\"", pj.display()));
    };
    let braucht = mindestfassung_lesen(t).map_err(|e| format!("{}: {}", pj.display(), e))?;
    let hier = fassung_lesen(env!("CARGO_PKG_VERSION")).unwrap_or((0, 0, 0));
    if hier < braucht {
        return Err(format!(
            "das Paket '{}' braucht dhrt {}, diese Laufzeit ist {} -- eine neuere Fassung gibt es unter {}",
            name, t.trim(), diese_fassung(), "https://github.com/HasoSchno70/Drachenhauch/releases"));
    }
    Ok(())
}

/// Das Paket, zu dem eine Datei gehoert: der Ordner direkt unter dem
/// naechsten `pakete/` ueber ihr (`.../pakete/spielkiste/lib/a.dh` ->
/// `.../pakete/spielkiste`).
pub fn paket_der_datei(datei: &Path) -> Option<PathBuf> {
    let mut kind: Option<&Path> = None;
    for d in datei.ancestors().skip(1) {
        if d.file_name().map(|n| n == ORDNER).unwrap_or(false) {
            return kind.map(Path::to_path_buf);
        }
        kind = Some(d);
    }
    None
}

// --- Das Verzeichnis der Pakete (Plan 2026-11-28, Stufe 1) -----------------

/// Woher `dhrt paket suche` das Verzeichnis liest, wenn weder
/// `--verzeichnis` noch `DHRT_PAKETVERZEICHNIS` etwas anderes sagt. Die
/// Datei liegt im Repository und wird per PR ergaenzt -- kein eigener Server.
pub const VERZEICHNIS_URL: &str =
    "https://raw.githubusercontent.com/HasoSchno70/Drachenhauch/main/bibliotheken/verzeichnis.json";

/// Ein Eintrag im Verzeichnis.
#[derive(Debug, Clone)]
pub struct Eintrag {
    pub name: String,
    pub quelle: String,
    pub beschreibung: String,
    pub description: String,
    pub stichworte: Vec<String>,
    pub dhrt: Option<String>,
}

/// Das Verzeichnis lesen und pruefen: jeder Name taugt als Paketname und
/// kommt einmal vor, jede Quelle ist eine aus dem Netz mit festem Stand,
/// jede Beschreibung gibt es deutsch und englisch.
pub fn verzeichnis_lesen(text: &str) -> Result<Vec<Eintrag>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Paketverzeichnis: kein gueltiges JSON ({})", e))?;
    if v.get("format").and_then(Value::as_i64) != Some(1) {
        return Err("Paketverzeichnis: erwartet \"format\": 1".into());
    }
    let liste = v.get("pakete").and_then(Value::as_array).ok_or("Paketverzeichnis: erwartet eine Liste \"pakete\"")?;
    let mut aus: Vec<Eintrag> = Vec::new();
    for (i, e) in liste.iter().enumerate() {
        let feld = |k: &str| e.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let name = feld("name").ok_or_else(|| format!("Paketverzeichnis: Eintrag {} hat keinen Namen", i + 1))?;
        name_pruefen(&name)?;
        if aus.iter().any(|a| a.name.eq_ignore_ascii_case(&name)) {
            return Err(format!("Paketverzeichnis: '{}' steht zweimal darin", name));
        }
        let quelle = feld("quelle").ok_or_else(|| format!("Paketverzeichnis: '{}' hat keine Quelle", name))?;
        let q = quelle_lesen(&quelle, Path::new("."))?;
        if matches!(q.art, Art::Lokal(_)) {
            return Err(format!("Paketverzeichnis: '{}' -- die Quelle muss aus dem Netz kommen, nicht '{}'", name, quelle));
        }
        let beschreibung = feld("beschreibung").ok_or_else(|| format!("Paketverzeichnis: '{}' hat keine Beschreibung", name))?;
        let description = feld("description").ok_or_else(|| format!("Paketverzeichnis: '{}' hat keine englische Beschreibung (description)", name))?;
        let stichworte = e.get("stichworte").and_then(Value::as_array).map(|a| a.iter()
            .filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let dhrt = feld("dhrt");
        if let Some(d) = &dhrt { mindestfassung_lesen(d).map_err(|x| format!("Paketverzeichnis: '{}': {}", name, x))?; }
        aus.push(Eintrag { name, quelle, beschreibung, description, stichworte, dhrt });
    }
    Ok(aus)
}

/// Passt ein Eintrag zu allen Suchwoertern (Name, Beschreibungen,
/// Stichworte; ohne Gross/klein)?
pub fn eintrag_passt(e: &Eintrag, woerter: &[String]) -> bool {
    let heu = format!("{} {} {} {}", e.name, e.beschreibung, e.description, e.stichworte.join(" ")).to_lowercase();
    woerter.iter().all(|w| heu.contains(&w.to_lowercase()))
}

/// Das Verzeichnis holen: eine Adresse aus dem Netz oder eine Datei.
fn verzeichnis_laden(ort: &str) -> Result<String, String> {
    if ort.starts_with("https://") || ort.starts_with("http://") {
        let tmp = std::env::temp_dir().join(format!("dhrt_paketverzeichnis_{}.json", std::process::id()));
        let r = laden(ort, &tmp).and_then(|_| std::fs::read_to_string(&tmp).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&tmp);
        r
    } else {
        std::fs::read_to_string(ort).map_err(|e| format!("{}: {}", ort, e))
    }
}

/// Pruefsumme eines Ordners: die Dateien sortiert nach ihrem Weg, je Weg
/// und Inhalt -- so haengt sie nicht an der Reihenfolge, in der das
/// Dateisystem sie liefert.
fn ordner_summe(dir: &Path) -> Result<String, String> {
    let mut dateien = Vec::new();
    dateien_sammeln(dir, dir, &mut dateien)?;
    dateien.sort();
    let mut h = sha2::Sha256::new();
    for rel in dateien {
        h.update(rel.as_bytes());
        h.update([0u8]);
        h.update(std::fs::read(dir.join(&rel)).map_err(|e| format!("{}: {}", rel, e))?);
        h.update([0u8]);
    }
    Ok(hex(&h.finalize()))
}

/// Alle Dateien unter `dir` (Wege mit `/`, relativ zu `wurzel`) -- ohne
/// `.git` und ohne das eigene `pakete/` (die Abhaengigkeiten eines Pakets
/// holt `holen` selbst, sie gehoeren nicht zu seinem Inhalt).
fn dateien_sammeln(wurzel: &Path, dir: &Path, aus: &mut Vec<String>) -> Result<(), String> {
    let eintraege = std::fs::read_dir(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    for e in eintraege.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if name == ".git" || (dir == wurzel && name == ORDNER) { continue; }
            dateien_sammeln(wurzel, &p, aus)?;
        } else {
            let rel = p.strip_prefix(wurzel).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            aus.push(rel);
        }
    }
    Ok(())
}

fn ordner_kopieren(von: &Path, nach: &Path) -> Result<(), String> {
    let mut dateien = Vec::new();
    dateien_sammeln(von, von, &mut dateien)?;
    for rel in dateien {
        let ziel = nach.join(&rel);
        if let Some(e) = ziel.parent() { std::fs::create_dir_all(e).map_err(|x| format!("{}: {}", e.display(), x))?; }
        std::fs::copy(von.join(&rel), &ziel).map_err(|x| format!("{}: {}", rel, x))?;
    }
    Ok(())
}

/// Liegt nach dem Entpacken alles in EINEM Oberordner (so liefert GitHub,
/// `spielkiste-1.2/`), wird dieser Ordner weggelassen.
fn oberordner_weg(dir: &Path) -> Result<(), String> {
    let eintraege: Vec<_> = std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().collect();
    if eintraege.len() != 1 || !eintraege[0].path().is_dir() { return Ok(()); }
    let ober = eintraege[0].path();
    let zwischen = dir.with_extension("ober");
    let _ = std::fs::remove_dir_all(&zwischen);
    std::fs::rename(&ober, &zwischen).map_err(|e| e.to_string())?;
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::rename(&zwischen, dir).map_err(|e| e.to_string())?;
    Ok(())
}

/// Eine Adresse nach `datei` laden.
fn laden(url: &str, datei: &Path) -> Result<(), String> {
    #[cfg(feature = "http")]
    {
        crate::html::http_download(&crate::html::Anfrage::neu("GET", url), &datei.to_string_lossy())
            .map(|_| ()).map_err(|e| format!("{}: {}", url, e.msg))
    }
    #[cfg(not(feature = "http"))]
    {
        let _ = datei;
        Err(format!("{}: Pakete aus dem Netz gibt es in dieser Laufzeit nicht (ohne http gebaut)", url))
    }
}

/// Woran ein Paket in der Kette erkannt wird: der aufgeloeste Ordner bzw.
/// die Adresse.
fn schluessel(q: &Quelle) -> String {
    let ort = match &q.art {
        Art::Lokal(p) => p.canonicalize().unwrap_or_else(|_| p.clone()).display().to_string(),
        Art::GitHub { nutzer, repo, stand } => format!("github:{}/{}@{}", nutzer, repo, stand),
        Art::Url(u) => u.clone(),
    };
    // Zwei Ordner desselben Repositorys sind zwei Pakete -- sonst hielte die
    // Kette "bestenliste braucht spielmenue" aus einem Repo fuer einen Kreis.
    match &q.unterordner { Some(s) => format!("{}#{}", ort, s), None => ort }
}

/// Nur den Unterordner `sub` von `neu` behalten (er wird zum Paket).
fn nur_unterordner(neu: &Path, sub: &str, roh: &str) -> Result<(), String> {
    let quelle = neu.join(sub);
    if !quelle.is_dir() {
        return Err(format!("{}: die Quelle hat keinen Ordner '{}'", roh, sub));
    }
    let zwischen = neu.with_extension("unter");
    let _ = std::fs::remove_dir_all(&zwischen);
    std::fs::rename(&quelle, &zwischen).map_err(|e| e.to_string())?;
    std::fs::remove_dir_all(neu).map_err(|e| e.to_string())?;
    std::fs::rename(&zwischen, neu).map_err(|e| e.to_string())
}

/// Was nach dem Holen festgehalten wird.
pub struct Geholt { pub adresse: String, pub sha256: String }

/// Ein Paket nach `ziel` (= `pakete/<name>`) holen. Erst in einen
/// Nebenordner, dann die Pruefsumme, dann umbenennen -- ein abgebrochener
/// oder falscher Download laesst das alte Paket stehen. `erwartet` ist die
/// Pruefsumme aus der Sperrdatei; `kette` die Quellen auf dem Weg hierher
/// (ein Kreis ist ein Fehler).
pub fn holen(q: &Quelle, ziel: &Path, erwartet: Option<&str>, kette: &mut Vec<String>,
             melden: &mut dyn FnMut(&str)) -> Result<Geholt, String> {
    // Verglichen wird der aufgeloeste Ort, nicht der Text der Quelle --
    // `../libs/a` und `../a` koennen derselbe Ordner sein.
    let schluessel = schluessel(q);
    if kette.contains(&schluessel) {
        return Err(format!("Kreis in den Abhaengigkeiten: {} kommt auf dem Weg zu sich selbst noch einmal vor", q.roh));
    }
    if kette.len() >= MAX_TIEFE { return Err(format!("zu tief verschachtelt bei {}", q.roh)); }
    name_pruefen(&q.name)?;
    let eltern = ziel.parent().ok_or("kein Zielordner")?;
    std::fs::create_dir_all(eltern).map_err(|e| format!("{}: {}", eltern.display(), e))?;
    let neu = eltern.join(format!(".neu-{}", q.name));
    let _ = std::fs::remove_dir_all(&neu);
    std::fs::create_dir_all(&neu).map_err(|e| format!("{}: {}", neu.display(), e))?;
    let ergebnis = (|| -> Result<Geholt, String> {
        let adresse = match &q.art {
            Art::Lokal(p) if p.is_dir() => {
                // Mit #ordner nur diesen kopieren -- nicht erst das ganze
                // Repository (samt target/) und dann wegwerfen.
                match &q.unterordner {
                    Some(sub) => {
                        let von = p.join(sub);
                        if !von.is_dir() { return Err(format!("{}: die Quelle hat keinen Ordner '{}'", q.roh, sub)); }
                        ordner_kopieren(&von, &neu)?;
                    }
                    None => ordner_kopieren(p, &neu)?,
                }
                q.roh.clone()
            }
            Art::Lokal(p) => {
                let daten = std::fs::read(p).map_err(|e| format!("{}: {}", p.display(), e))?;
                einsetzen(&daten, p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), &neu)?;
                q.roh.clone()
            }
            Art::GitHub { nutzer, repo, stand } => {
                let url = format!("https://github.com/{}/{}/archive/{}.zip", nutzer, repo, stand);
                let daten = laden_daten(&url, &neu)?;
                einsetzen(&daten, format!("{}.zip", repo), &neu)?;
                url
            }
            Art::Url(url) => {
                let daten = laden_daten(url, &neu)?;
                let datei = url.split(['?', '#']).next().unwrap_or(url).rsplit('/').next().unwrap_or("paket").to_string();
                einsetzen(&daten, datei, &neu)?;
                url.clone()
            }
        };
        let schon_kopiert = matches!(&q.art, Art::Lokal(p) if p.is_dir());
        if let (Some(sub), false) = (&q.unterordner, schon_kopiert) { nur_unterordner(&neu, sub, &q.roh)?; }
        // Die Pruefsumme geht ueber den INHALT, nicht ueber die geladenen
        // Bytes: ein Server darf dasselbe ZIP neu packen (GitHub hat das 2023
        // getan), ohne dass sich etwas geaendert hat.
        // Eine zu alte Laufzeit merkt man hier, nicht erst beim Laufen --
        // und das alte Paket bleibt stehen.
        mindestfassung_pruefen(&neu, &q.name)?;
        let sha256 = ordner_summe(&neu)?;
        if let Some(e) = erwartet {
            if e != sha256 {
                return Err(format!(
                    "{}: angekommen ist etwas anderes als beim letzten Mal (SHA-256 {} statt {}). \
                     Wurde der Stand verschoben? Wer den neuen Inhalt will: dhrt paket hole --erneuern",
                    q.roh, &sha256[..12], &e[..e.len().min(12)]));
            }
        }
        Ok(Geholt { adresse, sha256 })
    })();
    let g = match ergebnis {
        Ok(g) => g,
        Err(e) => { let _ = std::fs::remove_dir_all(&neu); return Err(e); }
    };
    let _ = std::fs::remove_dir_all(ziel);
    std::fs::rename(&neu, ziel).map_err(|e| format!("{}: {}", ziel.display(), e))?;
    melden(&format!("{} {}  ({})", "geholt", q.name, q.roh));
    // Die Abhaengigkeiten des Pakets in SEIN pakete/. Ein lokaler Pfad in
    // seiner paket.json gilt ab dem Ordner, aus dem das Paket KAM -- nicht
    // ab der Kopie in pakete/.
    let herkunft: Option<PathBuf> = match &q.art {
        Art::Lokal(p) if p.is_dir() => Some(match &q.unterordner { Some(s) => p.join(s), None => p.clone() }),
        Art::Lokal(p) => p.parent().map(Path::to_path_buf),
        _ => None,
    };
    kette.push(schluessel);
    let r = abhaengigkeiten_holen(ziel, herkunft.as_deref(), kette, melden);
    kette.pop();
    r?;
    Ok(g)
}

fn laden_daten(url: &str, neu: &Path) -> Result<Vec<u8>, String> {
    let tmp = neu.join(".download");
    laden(url, &tmp)?;
    let daten = std::fs::read(&tmp).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&tmp);
    Ok(daten)
}

/// Geladene Bytes in `neu` ablegen: ein ZIP wird entpackt (und ein einzelner
/// Oberordner weggelassen), alles andere ist eine einzelne Datei.
fn einsetzen(daten: &[u8], dateiname: String, neu: &Path) -> Result<(), String> {
    if daten.starts_with(b"PK\x03\x04") || daten.starts_with(b"PK\x05\x06") {
        let zip = neu.with_extension("zip");
        std::fs::write(&zip, daten).map_err(|e| e.to_string())?;
        let r = crate::zipdatei::entpacke(&zip, neu);
        let _ = std::fs::remove_file(&zip);
        r?;
        oberordner_weg(neu)
    } else {
        if !dateiname.to_lowercase().ends_with(".dh") {
            return Err(format!("'{}' ist weder ein ZIP noch eine .dh-Datei", dateiname));
        }
        std::fs::write(neu.join(&dateiname), daten).map_err(|e| e.to_string())
    }
}

/// Hat ein Paket selbst eine paket.json, kommen deren Pakete in sein
/// eigenes `pakete/` -- mit seiner Sperrdatei, wenn es eine hat.
fn abhaengigkeiten_holen(dir: &Path, herkunft: Option<&Path>, kette: &mut Vec<String>,
                         melden: &mut dyn FnMut(&str)) -> Result<(), String> {
    let pj = dir.join(PAKET_JSON);
    if !pj.is_file() { return Ok(()); }
    let wunsch = json_lesen(&pj)?;
    let sperre = json_lesen(&dir.join(SPERRE_JSON)).unwrap_or(json!({}));
    for (name, q) in pakete_von(&wunsch) {
        let mut quelle = quelle_lesen(&q, herkunft.unwrap_or(dir))?;
        if matches!(quelle.art, Art::Lokal(_)) && herkunft.is_none() {
            return Err(format!(
                "ein heruntergeladenes Paket kann nicht auf einen lokalen Pfad verweisen ('{}' in {})",
                q, dir.join(PAKET_JSON).display()));
        }
        quelle.name = name.clone();
        let erwartet = sperre["pakete"][&name]["sha256"].as_str().map(str::to_string);
        holen(&quelle, &dir.join(ORDNER).join(&name), erwartet.as_deref(), kette, melden)?;
    }
    Ok(())
}

fn json_lesen(p: &Path) -> Result<Value, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: kein gueltiges JSON ({})", p.display(), e))
}

fn json_schreiben(p: &Path, v: &Value) -> Result<(), String> {
    let mut t = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    t.push('\n');
    std::fs::write(p, t).map_err(|e| format!("{}: {}", p.display(), e))
}

/// (Name, Quelle) aus einer paket.json, in ihrer Reihenfolge.
fn pakete_von(wunsch: &Value) -> Vec<(String, String)> {
    wunsch.get("pakete").and_then(|p| p.as_object()).map(|m| m.iter()
        .filter_map(|(k, v)| v.as_str().map(|q| (k.clone(), q.to_string()))).collect()).unwrap_or_default()
}

/// Der Projektordner: der naechste Ordner mit paket.json vom Arbeitsordner
/// aus nach oben, sonst der Arbeitsordner selbst.
fn projekt() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    cwd.ancestors().find(|d| d.join(PAKET_JSON).is_file()).map(Path::to_path_buf).unwrap_or(cwd)
}

pub const HILFE: &str = "\
dhrt paket hole [--erneuern]           alles aus paket.json holen (--erneuern: neuen Inhalt annehmen)
dhrt paket hole <quelle> [--als name]  ein Paket dazunehmen
dhrt paket entferne <name>             ein Paket wieder herausnehmen
dhrt paket liste                       was das Projekt hat
dhrt paket neu [name]                  eine paket.json anlegen
dhrt paket suche [wort ...]            im Verzeichnis der Pakete suchen
dhrt paket -C <ordner> ...             wie oben, als stuende man in <ordner>

Quellen: github:nutzer/repo@stand, https://.../paket.zip, https://.../datei.dh,
         ein lokaler Ordner oder ein lokales ZIP; #ordner dahinter nimmt nur
         diesen Ordner (github:HasoSchno70/Drachenhauch@main#bibliotheken/bestenliste).
Die Pakete landen in pakete/<name>/ neben der paket.json; danach findet
IMPORT \"name/datei.dh\" sie. paket.lock.json haelt fest, was geholt wurde
(SHA-256). Beim Holen wird nichts ausgefuehrt -- aber ein Paket ist fremder
Code, der beim Laufen alles darf, was ein Programm darf.
Nennt die paket.json eines Pakets \"dhrt\": \">= 2026.60\", holt eine aeltere
Laufzeit es nicht. Das Verzeichnis (--verzeichnis ort, sonst
DHRT_PAKETVERZEICHNIS, sonst bibliotheken/verzeichnis.json im Repository)
waechst per Pull Request.";

/// Dieselbe Hilfe auf Englisch (Bericht 2, D7).
pub const HILFE_EN: &str = "\
dhrt package hole [--erneuern]           fetch everything from paket.json (--erneuern: accept new content)
dhrt package hole <source> [--als name]  add a package
dhrt package entferne <name>             take a package out again
dhrt package liste                       what the project has
dhrt package neu [name]                  create a paket.json
dhrt package suche [word ...]            search the package directory
dhrt package -C <folder> ...             as above, as if standing in <folder>

Sources: github:user/repo@ref, https://.../paket.zip, https://.../file.dh,
         a local folder or a local ZIP; #folder after it takes only
         that folder (github:HasoSchno70/Drachenhauch@main#bibliotheken/bestenliste).
The packages land in pakete/<name>/ next to paket.json; after that
IMPORT \"name/file.dh\" finds them. paket.lock.json records what was fetched
(SHA-256). Nothing is run while fetching -- but a package is foreign
code that may do everything a program may do when it runs.
If a package's paket.json says \"dhrt\": \">= 2026.60\", an older runtime
does not fetch it. The directory (--verzeichnis place, else
DHRT_PAKETVERZEICHNIS, else bibliotheken/verzeichnis.json in the repository)
grows by pull request.";

/// Die Hilfe in der Sprache der Laufzeit.
pub fn hilfe() -> &'static str { crate::meldung::wort(HILFE, HILFE_EN) }

pub fn main(args: &[String]) -> ExitCode {
    let mut melden = |t: &str| println!("{}", t);
    // `-C ordner` wie bei git: so arbeitet ein Aufrufer (die IDE) in einem
    // Projekt, ohne seinen eigenen Arbeitsordner umzustellen.
    let mut args = args;
    if args.first().map(String::as_str) == Some("-C") {
        let Some(ordner) = args.get(1) else {
            eprintln!("{}", crate::meldung::t("dhrt paket: -C braucht einen Ordner"));
            return ExitCode::from(2);   // falscher Aufruf (Bericht 3, G1)
        };
        if let Err(e) = std::env::set_current_dir(ordner) {
            eprintln!("dhrt paket: {}: {}", ordner, e);
            return ExitCode::from(1);
        }
        args = &args[2..];
    }
    let r = match args.first().map(String::as_str) {
        Some("hole") => hole(&args[1..], &mut melden),
        Some("entferne") => entferne(&args[1..], &mut melden),
        Some("liste") => liste(&mut melden),
        Some("neu") => neu(&args[1..], &mut melden),
        Some("suche") => suche(&args[1..], &mut melden),
        Some("--help") | Some("-h") | None => { println!("{}", hilfe()); Ok(()) }
        Some(x) => Err(format!("unbekannt: {}\n{}", x, hilfe())),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("dhrt paket: {}", e); ExitCode::from(1) }
    }
}

fn neu(args: &[String], melden: &mut dyn FnMut(&str)) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let pj = cwd.join(PAKET_JSON);
    if pj.exists() { return Err(format!("{} gibt es schon", pj.display())); }
    let name = args.first().cloned().unwrap_or_else(||
        cwd.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "projekt".into()));
    json_schreiben(&pj, &json!({"name": name, "pakete": {}}))?;
    melden(&format!("angelegt: {}", pj.display()));
    Ok(())
}

fn hole(args: &[String], melden: &mut dyn FnMut(&str)) -> Result<(), String> {
    let wurzel = projekt();
    let pj = wurzel.join(PAKET_JSON);
    let sj = wurzel.join(SPERRE_JSON);
    let mut wunsch = if pj.is_file() { json_lesen(&pj)? } else {
        json!({"name": wurzel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), "pakete": {}})
    };
    let mut sperre = if sj.is_file() { json_lesen(&sj)? } else { json!({"pakete": {}}) };
    // Was zu holen ist: eine neue Quelle, oder alles aus der paket.json.
    let mut auftraege: Vec<(String, String)> = Vec::new();
    let mut als: Option<String> = None;
    // `--erneuern`: den Inhalt nehmen, der jetzt ankommt, und die Sperrdatei
    // nachziehen -- fuer den, der den neuen Stand bewusst will.
    let mut erneuern = false;
    let mut quelle: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--erneuern" {
            erneuern = true;
            i += 1;
        } else if args[i] == "--als" {
            als = Some(args.get(i + 1).cloned().ok_or("--als braucht einen Namen")?);
            i += 2;
        } else { quelle = Some(args[i].clone()); i += 1; }
    }
    let neu_dazu = quelle.is_some();
    if !neu_dazu && !pj.is_file() {
        return Err("hier gibt es keine paket.json -- dhrt paket hole <quelle> legt eine an, dhrt paket neu eine leere".into());
    }
    if let Some(q) = quelle {
        let mut qq = quelle_lesen(&q, &wurzel)?;
        if let Some(a) = als { qq.name = a; }
        name_pruefen(&qq.name)?;
        auftraege.push((qq.name.clone(), q));
    } else {
        auftraege = pakete_von(&wunsch);
        if auftraege.is_empty() { melden("paket.json nennt keine Pakete"); }
    }
    for (name, q) in auftraege {
        let mut qq = quelle_lesen(&q, &wurzel)?;
        qq.name = name.clone();
        // Die Pruefsumme gilt nur, solange die Quelle dieselbe ist.
        let erwartet = sperre["pakete"][&name].as_object()
            .filter(|e| e.get("quelle").and_then(|x| x.as_str()) == Some(q.as_str()))
            .and_then(|e| e.get("sha256")).and_then(|x| x.as_str()).map(str::to_string)
            .filter(|_| !erneuern);
        let g = holen(&qq, &wurzel.join(ORDNER).join(&name), erwartet.as_deref(), &mut Vec::new(), melden)?;
        if !wunsch["pakete"].is_object() { wunsch["pakete"] = json!({}); }
        wunsch["pakete"][&name] = json!(q);
        if !sperre["pakete"].is_object() { sperre["pakete"] = json!({}); }
        sperre["pakete"][&name] = json!({"quelle": q, "adresse": g.adresse, "sha256": g.sha256});
    }
    if neu_dazu || pj.is_file() { json_schreiben(&pj, &wunsch)?; }
    json_schreiben(&sj, &sperre)?;
    Ok(())
}

fn entferne(args: &[String], melden: &mut dyn FnMut(&str)) -> Result<(), String> {
    let name = args.first().ok_or("welches Paket? dhrt paket entferne <name>")?;
    name_pruefen(name)?;
    let wurzel = projekt();
    let pj = wurzel.join(PAKET_JSON);
    let sj = wurzel.join(SPERRE_JSON);
    let mut gefunden = false;
    for p in [&pj, &sj] {
        if !p.is_file() { continue; }
        let mut v = json_lesen(p)?;
        if let Some(m) = v.get_mut("pakete").and_then(|m| m.as_object_mut()) {
            if m.shift_remove(name.as_str()).is_some() { gefunden = true; }
        }
        json_schreiben(p, &v)?;
    }
    let dir = wurzel.join(ORDNER).join(name);
    if dir.is_dir() { std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?; gefunden = true; }
    if !gefunden { return Err(format!("'{}' gibt es in diesem Projekt nicht", name)); }
    melden(&format!("entfernt {}", name));
    Ok(())
}

/// `dhrt paket suche [--verzeichnis ort] [wort ...]`: die Pakete des
/// Verzeichnisses, die zu allen Woertern passen (ohne Wort: alle).
fn suche(args: &[String], melden: &mut dyn FnMut(&str)) -> Result<(), String> {
    let mut ort: Option<String> = None;
    let mut woerter: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--verzeichnis" {
            ort = Some(args.get(i + 1).cloned().ok_or("--verzeichnis braucht eine Datei oder Adresse")?);
            i += 2;
        } else { woerter.push(args[i].clone()); i += 1; }
    }
    let ort = ort.or_else(|| crate::umgebung::var("DHRT_PAKETVERZEICHNIS").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| VERZEICHNIS_URL.to_string());
    let eintraege = verzeichnis_lesen(&verzeichnis_laden(&ort)?)?;
    let englisch = crate::meldung::englisch();
    let hier = fassung_lesen(env!("CARGO_PKG_VERSION")).unwrap_or((0, 0, 0));
    let mut gefunden = 0;
    for e in eintraege.iter().filter(|e| eintrag_passt(e, &woerter)) {
        gefunden += 1;
        melden(&format!("{}  -- {}", e.name, if englisch { &e.description } else { &e.beschreibung }));
        // Heisst das Paket anders als der letzte Teil seiner Quelle (ein
        // ZIP `drachenhauch-modul-qr.zip`), nennt der Befehl den Namen --
        // sonst laege es in pakete/drachenhauch-modul-qr, und IMPORT "qr"
        // faende es nicht.
        let als = match quelle_lesen(&e.quelle, Path::new(".")) {
            Ok(q) if q.name != e.name => format!(" --als {}", e.name),
            _ => String::new(),
        };
        melden(&format!("    dhrt paket hole {}{}", e.quelle, als));
        if let Some(d) = &e.dhrt {
            if mindestfassung_lesen(d).map(|b| hier < b).unwrap_or(false) {
                melden(&crate::meldung::t(&format!("    braucht dhrt {}, diese Laufzeit ist {}", d, diese_fassung())));
            }
        }
    }
    if gefunden == 0 {
        melden(&crate::meldung::t(&format!("nichts gefunden zu '{}' (das Verzeichnis kennt {} Pakete)",
                                           woerter.join(" "), eintraege.len())));
    }
    Ok(())
}

fn liste(melden: &mut dyn FnMut(&str)) -> Result<(), String> {
    let wurzel = projekt();
    let pj = wurzel.join(PAKET_JSON);
    if !pj.is_file() { melden("hier gibt es keine paket.json"); return Ok(()); }
    let wunsch = json_lesen(&pj)?;
    let sperre = json_lesen(&wurzel.join(SPERRE_JSON)).unwrap_or(json!({}));
    for (name, q) in pakete_von(&wunsch) {
        let sha = sperre["pakete"][&name]["sha256"].as_str().map(|s| s[..s.len().min(12)].to_string());
        let da = wurzel.join(ORDNER).join(&name).is_dir();
        melden(&format!("{}  {}  {}{}", name, q, sha.unwrap_or_else(|| "(nicht gesperrt)".into()),
                        if da { "" } else { "  -- fehlt, dhrt paket hole" }));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quellen_lesen() {
        let b = Path::new("/projekt");
        let q = quelle_lesen("github:hans/spielkiste@1.2", b).unwrap();
        assert_eq!(q.name, "spielkiste");
        assert_eq!(q.art, Art::GitHub { nutzer: "hans".into(), repo: "spielkiste".into(), stand: "1.2".into() });
        assert!(quelle_lesen("github:hans/spielkiste", b).unwrap_err().contains("Stand fehlt"));
        assert!(quelle_lesen("github:hans@1", b).is_err());
        assert_eq!(quelle_lesen("https://x.de/a/kiste.zip?x=1", b).unwrap().name, "kiste");
        assert_eq!(quelle_lesen("https://x.de/hilfe.dh", b).unwrap().name, "hilfe");
        assert_eq!(quelle_lesen("libs/werkzeug", b).unwrap().art, Art::Lokal(b.join("libs/werkzeug")));
    }

    #[test]
    fn unterordner_einer_quelle() {
        let b = Path::new("/projekt");
        let q = quelle_lesen("github:HasoSchno70/Drachenhauch@v2026.53#bibliotheken/bestenliste", b).unwrap();
        assert_eq!(q.name, "bestenliste");
        assert_eq!(q.unterordner.as_deref(), Some("bibliotheken/bestenliste"));
        assert_eq!(q.art, Art::GitHub { nutzer: "HasoSchno70".into(), repo: "Drachenhauch".into(), stand: "v2026.53".into() });
        let a = quelle_lesen("../repo#bibliotheken/a", b).unwrap();
        let z = quelle_lesen("../repo#bibliotheken/z", b).unwrap();
        assert_ne!(schluessel(&a), schluessel(&z));
        for schlecht in ["../repo#", "../repo#../x", "../repo#/x", "../repo#a//b"] {
            assert!(quelle_lesen(schlecht, b).is_err(), "{}", schlecht);
        }
    }

    #[test]
    fn fassungen() {
        assert_eq!(fassung_lesen("2026.55"), Some((2026, 55, 0)));
        assert_eq!(fassung_lesen("v2026.9.1"), Some((2026, 9, 1)));
        assert!(fassung_lesen("2026.9") < fassung_lesen("2026.10"), "numerisch, nicht als Text");
        assert_eq!(fassung_lesen("2026"), None);
        assert_eq!(mindestfassung_lesen(">= 2026.60"), Ok((2026, 60, 0)));
        assert_eq!(mindestfassung_lesen("2026.60"), Ok((2026, 60, 0)));
        for schlecht in ["^2026.60", "< 2026.60", ">= neu", "2026.60 - 2027.1"] {
            assert!(mindestfassung_lesen(schlecht).is_err(), "{}", schlecht);
        }
    }

    /// Ab 2027 zaehlt jedes Jahr neu (2027.1 .. 2027.4, docs/stabilitaet.md):
    /// die erste Fassung eines Jahres muss neuer sein als die letzte des alten.
    #[test]
    fn neues_jahr_ist_neuer() {
        assert!(fassung_lesen("2027.1") > fassung_lesen("2026.62"));
        assert!(mindestfassung_lesen(">= 2026.62").map(|b| fassung_lesen("2027.1.0").unwrap() >= b) == Ok(true));
    }

    #[test]
    fn vorschau_kennung() {
        assert_eq!(kennung_aus("2026.62.0", None), "2026.62.0");
        assert_eq!(kennung_aus("2026.62.0", Some("20261215.a1b2c3d")), "2026.62.0-vorschau.20261215.a1b2c3d");
        assert_eq!(kennung_anzeigen("2026.62.0-vorschau.20261215.a1b2c3d"), "2026.62-vorschau.20261215.a1b2c3d");
        assert_eq!(kennung_anzeigen("2026.62.0"), "2026.62");
        // Fuer Mindestfassungen zaehlt die Nummer: eine Vorschau auf 2026.62
        // erfuellt ">= 2026.62".
        assert_eq!(fassung_lesen("2026.62.0"), Some((2026, 62, 0)));
    }

    #[test]
    fn paket_einer_datei() {
        let p = Path::new("/projekt/pakete/kiste/lib/a.dh");
        assert_eq!(paket_der_datei(p), Some(PathBuf::from("/projekt/pakete/kiste")));
        let tief = Path::new("/projekt/pakete/kiste/pakete/innen/b.dh");
        assert_eq!(paket_der_datei(tief), Some(PathBuf::from("/projekt/pakete/kiste/pakete/innen")));
        assert_eq!(paket_der_datei(Path::new("/projekt/main.dh")), None);
    }

    #[test]
    fn verzeichnis() {
        let gut = r#"{"format": 1, "pakete": [
            {"name": "kiste", "quelle": "github:a/b@v1#kiste", "beschreibung": "eine Kiste",
             "description": "a box", "stichworte": ["Spiel"], "dhrt": ">= 2026.50"}]}"#;
        let e = verzeichnis_lesen(gut).unwrap();
        assert_eq!(e[0].name, "kiste");
        assert!(eintrag_passt(&e[0], &["KISTE".into()]));
        assert!(eintrag_passt(&e[0], &["box".into(), "spiel".into()]));
        assert!(!eintrag_passt(&e[0], &["box".into(), "netz".into()]));
        let fehler = |t: &str| verzeichnis_lesen(t).unwrap_err();
        assert!(fehler(r#"{"pakete": []}"#).contains("format"));
        assert!(fehler(r#"{"format": 1, "pakete": [{"name": "a", "quelle": "github:a/b", "beschreibung": "x", "description": "x"}]}"#).contains("Stand fehlt"));
        assert!(fehler(r#"{"format": 1, "pakete": [{"name": "a", "quelle": "../a", "beschreibung": "x", "description": "x"}]}"#).contains("aus dem Netz"));
        assert!(fehler(r#"{"format": 1, "pakete": [{"name": "a", "quelle": "github:a/b@1", "beschreibung": "x"}]}"#).contains("englische"));
        let doppelt = r#"{"format": 1, "pakete": [
            {"name": "a", "quelle": "github:a/b@1", "beschreibung": "x", "description": "x"},
            {"name": "A", "quelle": "github:a/c@1", "beschreibung": "x", "description": "x"}]}"#;
        assert!(fehler(doppelt).contains("zweimal"));
    }

    /// Das Verzeichnis im Repository liest sich -- sonst faende `dhrt paket
    /// suche` bei jedem Nutzer nichts.
    #[test]
    fn verzeichnis_des_repositorys() {
        let t = include_str!("../../../bibliotheken/verzeichnis.json");
        let e = verzeichnis_lesen(t).unwrap();
        assert!(e.len() >= 3);
        for x in &e {
            let ordner = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bibliotheken").join(&x.name);
            if x.quelle.contains("HasoSchno70/Drachenhauch@") {
                assert!(ordner.is_dir(), "{} steht im Verzeichnis, aber nicht in bibliotheken/", x.name);
            }
        }
    }

    #[test]
    fn namen() {
        assert!(name_pruefen("spiel-kiste_2.0").is_ok());
        for n in ["", ".x", "pakete", "a/b", "a b", ".."] { assert!(name_pruefen(n).is_err(), "{}", n); }
    }
}
