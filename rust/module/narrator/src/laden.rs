//! Das Modell aus dem Netz holen: im Hintergrund, mit Fortschritt, und nach
//! einem Abbruch geht es dort weiter, wo es aufhoerte. Jede Datei heisst bis
//! zur geprueften Pruefsumme `name.part` -- was richtig heisst, ist ganz.

use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Mutex;
use std::time::Duration;

struct Datei { name: String, groesse: u64, sha: String }

/// Qwen3-TTS 1.7B "Base" in Q8, umgewandelt fuer qwentts.cpp (Apache-2.0),
/// auf einen Stand festgenagelt.
const QUELLE: &str = "https://huggingface.co/Serveurperso/Qwen3-TTS-GGUF/resolve/b7ee2e8c7459c3bea99da23e3d178125a7d1713c/";
const DATEIEN: [(&str, u64, &str); 2] = [
    ("qwen-tokenizer-12hz-Q8_0.gguf", 291_150_624, "1883beeed99348fc35e23dd225e9082f93f6f8c109330a33d935baa8acdbfd94"),
    ("qwen-talker-1.7b-base-Q8_0.gguf", 2_079_448_256, "4b9a33a236908dd9435a42f7a396e38038329d053b704342a6413c08544c4fda"),
];
/// So heisst die Liste auf einem eigenen Server: je Zeile Name, Bytes, SHA-256.
const LISTE: &str = "narrator.txt";

/// So lange darf kein Byte kommen, bis es die Leitung neu aufbaut.
const STILLE: Duration = Duration::from_secs(30);
const VERSUCHE: u32 = 6;

pub fn groesse() -> u64 { DATEIEN.iter().map(|d| d.1).sum() }

/// Liegt in dem Ordner ein ganzes Modell?
pub fn liegt(ordner: &Path) -> bool {
    let namen: Vec<String> = std::fs::read_dir(ordner).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().to_lowercase()).filter(|n| n.ends_with(".gguf")).collect();
    ["talker", "tokenizer"].iter().all(|w| namen.iter().any(|n| n.contains(w)))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zustand { Nichts, Laeuft, Fertig, Misslungen }

pub struct Stand { pub zustand: Zustand, pub da: u64, pub alles: u64, pub fehler: String, lauf: u64 }

static STAND: Mutex<Stand> = Mutex::new(Stand { zustand: Zustand::Nichts, da: 0, alles: 0, fehler: String::new(), lauf: 0 });

pub fn stand<T>(f: impl FnOnce(&Stand) -> T) -> T { f(&STAND.lock().unwrap()) }

pub fn abbrechen() {
    let mut s = STAND.lock().unwrap();
    s.lauf += 1;
    if s.zustand == Zustand::Laeuft { s.zustand = Zustand::Nichts; }
}

pub fn starten(ordner: &Path, quelle: &str, fertig: impl Fn(bool) + Send + 'static) -> Result<(), String> {
    std::fs::create_dir_all(ordner).map_err(|e| format!("'{}' laesst sich nicht anlegen ({})", ordner.display(), e))?;
    let lauf = {
        let mut s = STAND.lock().unwrap();
        if s.zustand == Zustand::Laeuft { return Err("es laedt schon ein Modell".into()); }
        *s = Stand { zustand: Zustand::Laeuft, da: 0, alles: groesse(), fehler: String::new(), lauf: s.lauf + 1 };
        s.lauf
    };
    let (ordner, quelle) = (ordner.to_path_buf(), quelle.to_string());
    std::thread::spawn(move || {
        let erg = alles(&ordner, &quelle, lauf);
        let gut = erg.is_ok();
        {
            let mut s = STAND.lock().unwrap();
            if s.lauf != lauf { return; }
            s.zustand = if gut { Zustand::Fertig } else { Zustand::Misslungen };
            s.fehler = erg.err().map(|e| e.text()).unwrap_or_default();
        }
        fertig(gut);
    });
    Ok(())
}

enum Aus {
    Abgebrochen,
    /// Noch ein Versuch lohnt nicht.
    Nein(String),
    Vielleicht(String),
}

impl Aus {
    fn text(self) -> String { match self { Aus::Abgebrochen => String::new(), Aus::Nein(t) | Aus::Vielleicht(t) => t } }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(STILLE)).timeout_recv_response(Some(STILLE)).build().into()
}

fn netzfehler(e: ureq::Error) -> Aus {
    match e {
        ureq::Error::StatusCode(n) if (400..500).contains(&n) && n != 408 && n != 429 => Aus::Nein(format!("der Server antwortet mit {}", n)),
        e => Aus::Vielleicht(format!("keine Verbindung ({})", e)),
    }
}

/// Die Liste eines eigenen Servers; ein Name darf aus dem Ordner nicht hinaus.
fn liste_lesen(text: &str) -> Result<Vec<Datei>, String> {
    let mut aus = Vec::new();
    for z in text.lines().map(str::trim).filter(|z| !z.is_empty() && !z.starts_with('#')) {
        let w: Vec<&str> = z.split_whitespace().collect();
        let (3, Some(Ok(groesse))) = (w.len(), w.get(1).map(|g| g.parse::<u64>())) else {
            return Err(format!("{}: '{}' ist nicht Name, Bytes, SHA-256", LISTE, z));
        };
        if !w[0].ends_with(".gguf") || w[0].contains(['/', '\\', ':']) { return Err(format!("{}: '{}' ist kein Dateiname mit .gguf", LISTE, w[0])); }
        aus.push(Datei { name: w[0].into(), groesse, sha: w[2].to_lowercase() });
    }
    if aus.is_empty() { return Err(format!("{} ist leer", LISTE)); }
    Ok(aus)
}

fn alles(ordner: &Path, quelle: &str, lauf: u64) -> Result<(), Aus> {
    let (basis, dateien) = if quelle.is_empty() {
        (QUELLE.to_string(), DATEIEN.iter().map(|d| Datei { name: d.0.into(), groesse: d.1, sha: d.2.into() }).collect())
    } else {
        let b = format!("{}/", quelle.trim_end_matches('/'));
        let t = agent().get(format!("{}{}", b, LISTE)).call().map_err(netzfehler)?
            .body_mut().read_to_string().map_err(netzfehler)?;
        (b, liste_lesen(&t).map_err(Aus::Nein)?)
    };
    STAND.lock().unwrap().alles = dateien.iter().map(|d| d.groesse).sum();
    let mut vorher = 0;
    for d in &dateien {
        let ziel = ordner.join(&d.name);
        if ziel.metadata().is_ok_and(|m| m.len() == d.groesse) {
            vorher += d.groesse;
            STAND.lock().unwrap().da = vorher;
            continue;
        }
        let mut versuch = 0;
        loop {
            let davor = teil_groesse(&ziel);
            match eine(&format!("{}{}", basis, d.name), d, &ziel, vorher, lauf) {
                Ok(()) => break,
                Err(Aus::Vielleicht(e)) => {
                    // wer vorankommt, faengt von vorn an zu zaehlen
                    versuch = if teil_groesse(&ziel) > davor { 1 } else { versuch + 1 };
                    if versuch >= VERSUCHE { return Err(Aus::Nein(e)); }
                    for _ in 0..20 * versuch {
                        if stand(|s| s.lauf != lauf) { return Err(Aus::Abgebrochen); }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
                Err(e) => return Err(e),
            }
        }
        vorher += d.groesse;
    }
    Ok(())
}

fn teil(ziel: &Path) -> PathBuf {
    let mut n = ziel.as_os_str().to_owned();
    n.push(".part");
    n.into()
}

fn teil_groesse(ziel: &Path) -> u64 { teil(ziel).metadata().map(|m| m.len()).unwrap_or(0) }

fn eine(adresse: &str, d: &Datei, ziel: &Path, vorher: u64, lauf: u64) -> Result<(), Aus> {
    let halb = teil(ziel);
    let platte = |e: std::io::Error| Aus::Nein(format!("'{}' laesst sich nicht schreiben ({})", halb.display(), e));
    let da = |n: u64| {
        let mut s = STAND.lock().unwrap();
        if s.lauf != lauf { return Err(Aus::Abgebrochen); }
        s.da = vorher + n;
        Ok(())
    };
    let mut summe = Sha256::new();
    let mut n = 0u64;
    // Was schon liegt, zaehlt mit -- die Pruefsumme geht ueber alles.
    if let Ok(mut f) = File::open(&halb) {
        let mut b = vec![0u8; 1 << 20];
        loop {
            let k = f.read(&mut b).map_err(platte)?;
            if k == 0 { break; }
            summe.update(&b[..k]);
            n += k as u64;
            da(n)?;
        }
    }
    if n > d.groesse {
        let _ = std::fs::remove_file(&halb);
        return Err(Aus::Vielleicht("der Rest eines frueheren Ladens passt nicht".into()));
    }
    if n < d.groesse {
        // unverpackt, sonst zaehlte der Server die gepackten Bytes
        let mut frage = agent().get(adresse).header("Accept-Encoding", "identity");
        if n > 0 { frage = frage.header("Range", format!("bytes={}-", n)); }
        let antwort = frage.call().map_err(netzfehler)?;
        let mut f = if antwort.status() == 206 && n > 0 {
            std::fs::OpenOptions::new().append(true).open(&halb).map_err(platte)?
        } else {
            summe = Sha256::new();
            n = 0;
            File::create(&halb).map_err(platte)?
        };
        // Lesen in einem eigenen Faden: eine stumme Leitung hielte es sonst
        // fuer immer fest.
        let (her, hin) = channel::<std::io::Result<Vec<u8>>>();
        let abgeholt = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
        let stau = abgeholt.clone();
        std::thread::spawn(move || {
            use std::sync::atomic::Ordering::Relaxed;
            let mut r = antwort.into_body().into_reader();
            loop {
                // schreibt die Platte langsamer, als das Netz liefert: warten
                while stau.load(Relaxed) > 64 { std::thread::sleep(Duration::from_millis(5)); }
                let mut b = vec![0u8; 256 << 10];
                let e = r.read(&mut b).map(|k| { b.truncate(k); b });
                let schluss = !matches!(&e, Ok(b) if !b.is_empty());
                stau.fetch_add(1, Relaxed);
                if her.send(e).is_err() || schluss { break; }
            }
        });
        while n < d.groesse {
            let e = hin.recv_timeout(STILLE);
            abgeholt.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            match e {
                Ok(Ok(b)) if b.is_empty() => return Err(Aus::Vielleicht("die Verbindung brach ab".into())),
                Ok(Ok(b)) => {
                    f.write_all(&b).map_err(platte)?;
                    summe.update(&b);
                    n += b.len() as u64;
                    da(n)?;
                }
                Ok(Err(e)) => return Err(Aus::Vielleicht(format!("die Verbindung brach ab ({})", e))),
                Err(RecvTimeoutError::Timeout) => return Err(Aus::Vielleicht("der Server schweigt".into())),
                Err(_) => return Err(Aus::Vielleicht("die Verbindung brach ab".into())),
            }
        }
        f.sync_all().map_err(platte)?;
    }
    let hex: String = summe.finalize().iter().map(|b| format!("{:02x}", b)).collect();
    if n != d.groesse || hex != d.sha {
        let _ = std::fs::remove_file(&halb);
        return Err(Aus::Nein(format!("{} kam falsch an (Pruefsumme)", d.name)));
    }
    std::fs::rename(&halb, ziel).map_err(platte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    /// Ein Server, der `daten` unter jedem Namen ausser der Liste gibt. Die
    /// erste Antwort bricht nach `bruch` Bytes ab; er sagt, ab wo gefragt wurde.
    fn server(liste: String, daten: Vec<u8>, bruch: usize) -> (String, std::sync::mpsc::Receiver<usize>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let ort = format!("http://{}", l.local_addr().unwrap());
        let (her, hin) = channel();
        std::thread::spawn(move || {
            let mut erste = true;
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s);
                let (mut zeile, mut ab) = (String::new(), 0usize);
                r.read_line(&mut zeile).unwrap();
                loop {
                    let mut k = String::new();
                    r.read_line(&mut k).unwrap();
                    if k.trim().is_empty() { break; }
                    if let Some(w) = k.to_lowercase().strip_prefix("range: bytes=") { ab = w.trim().trim_end_matches('-').parse().unwrap(); }
                }
                let mut s = r.into_inner();
                if zeile.contains("narrator.txt") {
                    write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", liste.len(), liste).unwrap();
                    continue;
                }
                her.send(ab).unwrap();
                let teil = &daten[ab..];
                write!(s, "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if ab > 0 { "206 Partial Content" } else { "200 OK" }, teil.len()).unwrap();
                let _ = s.write_all(if erste { &teil[..bruch.min(teil.len())] } else { teil });
                erste = false;
            }
        });
        (ort, hin)
    }

    fn warten() -> (Zustand, String) {
        for _ in 0..1200 {
            let (z, f) = stand(|s| (s.zustand, s.fehler.clone()));
            if z != Zustand::Laeuft { return (z, f); }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("laedt noch");
    }

    #[test]
    fn laden_abbruch_und_pruefsumme() {
        let ordner = std::env::temp_dir().join(format!("narrator-laden-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let daten: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let sha: String = Sha256::digest(&daten).iter().map(|b| format!("{:02x}", b)).collect();
        let zeile = |n: &str, s: &str| format!("{} {} {}\n", n, daten.len(), s);
        // bricht nach 100000 Bytes ab und geht dort weiter
        let (ort, ab) = server(format!("# Liste\n{}{}", zeile("x-talker.gguf", &sha), zeile("x-tokenizer.gguf", &sha)), daten.clone(), 100_000);
        assert!(!liegt(&ordner));
        starten(&ordner, &ort, |_| {}).unwrap();
        assert!(starten(&ordner, &ort, |_| {}).unwrap_err().contains("schon"));
        assert_eq!(warten(), (Zustand::Fertig, String::new()));
        assert_eq!(ab.try_iter().collect::<Vec<_>>(), [0, 100_000, 0]);
        assert_eq!(std::fs::read(ordner.join("x-talker.gguf")).unwrap(), daten);
        assert!(liegt(&ordner) && !ordner.join("x-talker.gguf.part").exists());
        assert_eq!(stand(|s| (s.da, s.alles)), (600_000, 600_000));
        // noch einmal: alles da, niemand fragt den Server danach
        starten(&ordner, &ort, |_| {}).unwrap();
        assert_eq!(warten().0, Zustand::Fertig);
        assert!(ab.try_iter().next().is_none());
        // falsche Pruefsumme: nichts bleibt liegen
        let (ort, _ab) = server(zeile("y-talker.gguf", &"0".repeat(64)), daten.clone(), usize::MAX);
        starten(&ordner, &ort, |_| {}).unwrap();
        let (z, f) = warten();
        assert!(z == Zustand::Misslungen && f.contains("Pruefsumme"), "{f}");
        assert!(!ordner.join("y-talker.gguf").exists() && !ordner.join("y-talker.gguf.part").exists());
        // ein halbes Modell ist keins
        std::fs::remove_file(ordner.join("x-tokenizer.gguf")).unwrap();
        assert!(!liegt(&ordner));
        // ein Name, der aus dem Ordner hinauswill
        assert!(liste_lesen("../x.gguf 1 ab").is_err() && liste_lesen("a.exe 1 ab").is_err() && liste_lesen("").is_err());
        assert!(liste_lesen("a.gguf viel ab").is_err());
        std::fs::remove_dir_all(&ordner).unwrap();
    }
}
