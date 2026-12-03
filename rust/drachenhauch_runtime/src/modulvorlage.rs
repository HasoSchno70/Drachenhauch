//! `dhrt modul neu <name> [ordner]` -- ein eigenes Modul anfangen
//! (docs/eigene-module.md): legt ein Cargo-Projekt aus der Vorlage
//! `rust/drachenhauch_modul/vorlage/` an, samt `paket.json` und dem
//! Workflow, der es fuer alle Systeme baut und an ein Release haengt.
//!
//! Die Vorlage ist eingebettet -- wer nur die Laufzeit hat, braucht das
//! Repository nicht. Die Schnittstelle kommt als git-Abhaengigkeit mit dem
//! Tag DIESER Fassung (`tag = "v2026.56"`); `DHRT_MODUL_CRATE=<ordner>`
//! nimmt stattdessen eine Kopie auf der Platte (Tests, ohne Netz).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const DATEIEN: &[(&str, &str)] = &[
    ("Cargo.toml", include_str!("../../drachenhauch_modul/vorlage/Cargo.toml.vorlage")),
    ("src/lib.rs", include_str!("../../drachenhauch_modul/vorlage/lib.rs.vorlage")),
    ("paket.json", include_str!("../../drachenhauch_modul/vorlage/paket.json.vorlage")),
    ("README.md", include_str!("../../drachenhauch_modul/vorlage/README.md.vorlage")),
    (".gitignore", include_str!("../../drachenhauch_modul/vorlage/gitignore.vorlage")),
    (".github/workflows/bauen.yml", include_str!("../../drachenhauch_modul/vorlage/bauen.yml.vorlage")),
];

pub const HILFE: &str = "\
dhrt modul neu <name> [ordner]   ein eigenes Modul anfangen (Cargo-Projekt, paket.json, Bau-Workflow)
dhrt modul plattform             der Unterordner fuer dieses System in einem Paket (windows-x86_64 ...)
dhrt modul liste [ordner] [--json]   die Module, die IMPORT von dort aus findet
dhrt modul ordner                der Ordner fuer Module, die jedes Programm findet

<name>: klein, Buchstaben, Ziffern und _, nicht der Name eines eingebauten
Moduls. Ohne Ordner entsteht ./<name>. Danach: cargo build --release, die
Bibliothek neben das Programm legen, IMPORT \"<name>\". Handbuch:
docs/eigene-module.md.";

pub const HILFE_EN: &str = "\
dhrt module neu <name> [folder]   start a module of your own (Cargo project, paket.json, build workflow)
dhrt module plattform             the subfolder for this system in a package (windows-x86_64 ...)
dhrt module liste [folder] [--json]   the modules IMPORT finds from there
dhrt module ordner                the folder for modules every program finds

<name>: lower case, letters, digits and _, not the name of a built-in
module. Without a folder ./<name> is created. Then: cargo build --release,
put the library next to the program, IMPORT \"<name>\". Manual:
docs/en/eigene-module.md.";

pub fn hilfe() -> &'static str { crate::meldung::wort(HILFE, HILFE_EN) }

pub fn main(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("neu") => match neu(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => { eprintln!("dhrt modul: {}", crate::meldung::t(&e)); ExitCode::from(1) }
        },
        // Der Unterordner, in dem ein Paket die Bibliothek fuer DIESES
        // System haben muss (nachgeladen::suchorte).
        Some("plattform") => { println!("{}", crate::nachgeladen::plattform()); ExitCode::SUCCESS }
        Some("liste") | Some("list") => { liste(&args[1..]); ExitCode::SUCCESS }
        Some("ordner") | Some("folder") => {
            if let Some(d) = crate::preprocess::eigene_bibliothek() { println!("{}", d.display()); }
            ExitCode::SUCCESS
        }
        Some("--help") | Some("-h") | None => { println!("{}", hilfe()); ExitCode::SUCCESS }
        Some(x) => {
            eprintln!("dhrt modul: {}", crate::meldung::t(&format!("unbekannt: {}", x)));
            eprintln!("{}", hilfe());
            ExitCode::from(2)
        }
    }
}

/// Was ein Modul tut, in einem Satz: die Ueberschrift seiner README
/// (`# qr -- QR codes for Drachenhauch / QR-Codes für Drachenhauch`), in der
/// Sprache von dhrt. Ohne ` / ` gilt sie fuer beide, ohne ` -- ` steht dort
/// nur der Name.
pub fn beschreibung(readme: &str, sprache: &str) -> String {
    let kopf = readme.lines().find(|z| z.starts_with("# ")).unwrap_or("");
    let Some((_, satz)) = kopf.split_once(" -- ") else { return String::new() };
    match satz.split_once(" / ") {
        Some((en, de)) => if sprache == "en" { en } else { de },
        None => satz,
    }.trim().to_string()
}

/// `dhrt modul liste [ordner] [--json]`
fn liste(args: &[String]) {
    let als_json = args.iter().any(|a| a == "--json");
    let base = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let base = std::path::absolute(&base).unwrap_or(base);
    let mut aus = Vec::new();
    for m in crate::nachgeladen::installierte(&base) {
        let readme = m.ordner.join("README.md");
        let text = std::fs::read_to_string(&readme).unwrap_or_default();
        let satz = beschreibung(&text, crate::meldung::sprache());
        // Warum IMPORT daran scheiterte -- sonst "".
        let fehler = match &m.datei {
            None => format!("keine Bibliothek fuer dieses System ({})", crate::nachgeladen::plattform()),
            Some(_) => crate::paket::mindestfassung_pruefen(&m.ordner, &m.name).err().unwrap_or_default(),
        };
        let fehler = crate::meldung::t(&fehler).to_string();
        let datei = m.datei.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        if als_json {
            aus.push(serde_json::json!({
                "name": m.name, "beschreibung": satz, "ordner": m.ordner.display().to_string(),
                "datei": datei, "fehler": fehler,
                "readme": if text.is_empty() { String::new() } else { readme.display().to_string() },
            }));
        } else {
            println!("{}  {}{}", m.name, if satz.is_empty() { datei } else { satz },
                     if fehler.is_empty() { String::new() } else { format!("  -- {}", fehler) });
        }
    }
    if als_json { println!("{}", serde_json::Value::Array(aus)); }
}

/// Taugt `name` als Modulname?
pub fn name_pruefen(name: &str) -> Result<(), String> {
    let gut = name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !gut {
        return Err(format!("'{}' taugt nicht als Modulname -- klein, Buchstaben, Ziffern und _, vorn ein Buchstabe", name));
    }
    if crate::preprocess::ist_eingebautes_modul(name) {
        return Err(format!("'{}' ist ein eingebautes Modul -- IMPORT \"{}\" naehme immer das", name, name));
    }
    Ok(())
}

/// Die Abhaengigkeit auf die Schnittstelle: git mit dem Tag dieser Fassung,
/// oder ein Ordner aus `DHRT_MODUL_CRATE`.
fn abhaengigkeit() -> String {
    match crate::umgebung::var("DHRT_MODUL_CRATE").ok().filter(|s| !s.is_empty()) {
        Some(p) => format!("drachenhauch_modul = {{ path = \"{}\" }}", p.replace('\\', "/")),
        None => format!("drachenhauch_modul = {{ git = \"https://github.com/HasoSchno70/Drachenhauch\", tag = \"v{}\" }}",
                        crate::paket::diese_fassung()),
    }
}

/// Die Vorlage mit Namen und Fassung.
pub fn fuellen(text: &str, name: &str) -> String {
    text.replace("{{name}}", name)
        .replace("{{NAME}}", &name.to_ascii_uppercase())
        .replace("{{fassung}}", &crate::paket::diese_fassung())
        .replace("{{abhaengigkeit}}", &abhaengigkeit())
}

fn neu(args: &[String]) -> Result<(), String> {
    let name = args.first().ok_or("welcher Name? dhrt modul neu <name> [ordner]")?;
    name_pruefen(name)?;
    let ziel: PathBuf = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(name));
    if ziel.join("Cargo.toml").exists() {
        return Err(format!("{}: hier gibt es schon ein Cargo.toml", ziel.display()));
    }
    for (rel, inhalt) in DATEIEN {
        let p = ziel.join(rel);
        if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?; }
        std::fs::write(&p, fuellen(inhalt, name)).map_err(|e| format!("{}: {}", p.display(), e))?;
    }
    println!("{}", crate::meldung::t(&format!("angelegt: {} (Modul {})", ziel.display(), name)));
    println!("  cargo build --release --manifest-path {}", Path::new(&ziel).join("Cargo.toml").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen() {
        assert!(name_pruefen("qr").is_ok() && name_pruefen("mein_modul2").is_ok());
        for n in ["", "QR", "2x", "a-b", "json", "time"] { assert!(name_pruefen(n).is_err(), "{}", n); }
    }

    #[test]
    fn beschreibung_aus_der_readme() {
        let t = "# qr -- QR codes for Drachenhauch / QR-Codes für Drachenhauch\n\nText -- mit / Strich\n";
        assert_eq!(beschreibung(t, "de"), "QR-Codes für Drachenhauch");
        assert_eq!(beschreibung(t, "en"), "QR codes for Drachenhauch");
        assert_eq!(beschreibung("# qr -- QR", "de"), "QR");
        assert_eq!(beschreibung("# qr\n", "de"), "");
    }

    /// Nach dem Fuellen steht kein Platzhalter mehr in der Vorlage, und
    /// `${{ github.token }}` des Workflows bleibt, wie es ist.
    #[test]
    fn vorlage_ohne_reste() {
        for (rel, inhalt) in DATEIEN {
            let t = fuellen(inhalt, "demo");
            for p in ["{{name}}", "{{NAME}}", "{{fassung}}", "{{abhaengigkeit}}"] {
                assert!(!t.contains(p), "{}: {}", rel, p);
            }
        }
        let wf = fuellen(DATEIEN.iter().find(|d| d.0.ends_with("bauen.yml")).unwrap().1, "demo");
        assert!(wf.contains("${{ github.token }}") && wf.contains("name: demo"));
        let lib = fuellen(DATEIEN[1].1, "demo");
        assert!(lib.contains("DEMO_ADD(a: INTEGER, b: INTEGER)") && lib.contains("modul!(\"demo\""));
    }
}
