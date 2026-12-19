//! Spricht fuer das Modul narrator. Es laeuft als eigener Prozess, weil ein
//! Grafiktreiber haengen bleiben oder abstuerzen kann: dann startet das Modul
//! dieses Programm neu, und das Programm des Nutzers merkt nichts davon.
//!
//! Auftraege kommen ueber stdin, Antworten gehen nach stdout
//! (../src/protokoll.rs); stderr ist zum Lesen. Endet die Eingabe, endet es.

#[path = "../../src/protokoll.rs"]
mod protokoll;
#[cfg(feature = "qwen")]
mod belegt;
mod probe;
#[cfg(feature = "qwen")]
mod qwen;
mod sprecher;
#[path = "../../src/ton.rs"]
mod ton;
#[cfg(all(feature = "qwen", not(target_os = "macos")))]
mod vulkan;

use sprecher::{Misslungen, Sprecher, Stimme};
use std::collections::VecDeque;
use std::fs::File;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const VERSUCHE: i64 = 3;

/// stdout fuer die Antworten allein: was C-Bibliotheken dorthin schreiben,
/// landet auf stderr, sonst stuende es mitten in einem Rahmen.
fn antwortleitung() -> File {
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::FromRawHandle;
        extern "C" {
            fn _dup(fd: i32) -> i32;
            fn _dup2(von: i32, nach: i32) -> i32;
            fn _get_osfhandle(fd: i32) -> isize;
        }
        let eigen = _dup(1);
        _dup2(2, 1);
        File::from_raw_handle(_get_osfhandle(eigen) as _)
    }
    #[cfg(unix)]
    unsafe {
        use std::os::fd::FromRawFd;
        extern "C" {
            fn dup(fd: i32) -> i32;
            fn dup2(von: i32, nach: i32) -> i32;
        }
        let eigen = dup(1);
        dup2(2, 1);
        File::from_raw_fd(eigen)
    }
}

#[derive(Clone)]
struct Antwort(Arc<Mutex<File>>);

impl Antwort {
    fn sagen(&self, art: u8, nr: u32, daten: &[u8]) {
        let mut f = self.0.lock().unwrap();
        // Hoert niemand mehr zu, ist das Programm zu Ende.
        if protokoll::schreiben(&mut *f, art, nr, daten).is_err() { std::process::exit(0); }
    }
}

type Gewaehlt = Arc<Result<Box<dyn Stimme>, String>>;

struct Auftrag { nr: u32, text: String, stimme: Gewaehlt, runde: u64 }

struct Werk {
    sprecher: Box<dyn Sprecher>,
    offen: Mutex<VecDeque<Auftrag>>,
    neues: Condvar,
    /// Zaehlt Abbrueche: ein Auftrag aus einer frueheren Runde ist hinfaellig.
    runde: AtomicU64,
    zuletzt: Mutex<Instant>,
    antwort: Antwort,
}

impl Werk {
    /// Hoechstens zweimal je Sekunde ein Lebenszeichen.
    fn lebt(&self) {
        let mut z = self.zuletzt.lock().unwrap();
        if z.elapsed() < Duration::from_millis(500) { return; }
        *z = Instant::now();
        drop(z);
        self.antwort.sagen(protokoll::LEBT, 0, &[]);
    }

    /// Was zu lang oder zu kurz geriet, hat sich verhaspelt: noch einmal, mit
    /// einem anderen Samen. Nach drei Versuchen gilt der am wenigsten falsche.
    fn sprechen(&self, a: &Auftrag) -> Result<Vec<f32>, Misslungen> {
        let stimme = match &*a.stimme { Ok(s) => s, Err(e) => return Err(Misslungen::Grund(e.clone())) };
        // nur Zeichen ("* * *"): das Modell erfaende etwas
        if !a.text.chars().any(char::is_alphanumeric) { return Ok(Vec::new()); }
        let weiter = || {
            self.lebt();
            self.runde.load(Ordering::Relaxed) == a.runde
        };
        let mut bestes: Option<(f32, Vec<f32>)> = None;
        for lauf in 0..VERSUCHE {
            let samen = 100 + a.nr as i64 % 900 + 1000 * lauf;
            let roh = self.sprecher.sprechen(&a.text, stimme.as_ref(), samen, ton::hoechstens(&a.text), &weiter)?;
            self.lebt();
            // gemessen wird ohne die Stille am Rand
            let stueck = ton::beschnitten(&roh, protokoll::RATE);
            let sekunden = stueck.len() as f32 / protokoll::RATE as f32;
            if ton::gelungen(&a.text, sekunden) { return Ok(stueck); }
            eprintln!("again ({sekunden:.1} s): {}", a.text);
            let d = ton::daneben(&a.text, sekunden);
            if bestes.as_ref().is_none_or(|(b, _)| d < *b) { bestes = Some((d, stueck)); }
        }
        Ok(bestes.map(|b| b.1).unwrap_or_default())
    }

    fn arbeiten(&self) {
        loop {
            let a = {
                let mut o = self.offen.lock().unwrap();
                loop {
                    if let Some(a) = o.pop_front() { break a; }
                    o = self.neues.wait(o).unwrap();
                }
            };
            match self.sprechen(&a) {
                Ok(t) => self.antwort.sagen(protokoll::FERTIG, a.nr, &ton::als_16_bit(&t)),
                Err(Misslungen::Grund(g)) => self.antwort.sagen(protokoll::MISSLUNGEN, a.nr, g.as_bytes()),
                Err(Misslungen::Gestoert(g)) => self.antwort.sagen(protokoll::GESTOERT, a.nr, g.as_bytes()),
                Err(Misslungen::Abgebrochen) => {}
            }
        }
    }
}

fn laden(modell: &str, stapel: usize) -> Result<Box<dyn Sprecher>, String> {
    if modell == "test" { return Ok(Box::new(probe::Pruefstimme { stapel })); }
    #[cfg(feature = "qwen")]
    return Ok(Box::new(qwen::Qwen::laden(std::path::Path::new(modell), stapel)?));
    #[cfg(not(feature = "qwen"))]
    Err("dieses narrator_engine kennt nur das Modell 'test' (ohne qwentts.cpp gebaut)".into())
}

fn main() {
    let antwort = Antwort(Arc::new(Mutex::new(antwortleitung())));
    let mut rein = std::io::stdin().lock();
    let mut werk: Option<Arc<Werk>> = None;
    let mut stimme: Gewaehlt = Arc::new(Err("keine Stimme".into()));
    while let Ok(Some(r)) = protokoll::lesen(&mut rein) {
        if r.art == protokoll::LADEN {
            match laden(&String::from_utf8_lossy(&r.daten), r.nr.max(1) as usize) {
                Ok(s) => {
                    let w = Arc::new(Werk {
                        sprecher: s, offen: Default::default(), neues: Condvar::new(), runde: AtomicU64::new(0),
                        zuletzt: Mutex::new(Instant::now()), antwort: antwort.clone(),
                    });
                    for _ in 0..w.sprecher.stapel() {
                        let w = w.clone();
                        std::thread::spawn(move || w.arbeiten());
                    }
                    antwort.sagen(protokoll::BEREIT, w.sprecher.stapel() as u32, w.sprecher.geraet().as_bytes());
                    werk = Some(w);
                }
                Err(e) => antwort.sagen(protokoll::UNLADBAR, 0, e.as_bytes()),
            }
            continue;
        }
        let Some(w) = &werk else { continue };
        match r.art {
            protokoll::STIMME => {
                stimme = Arc::new(match protokoll::stimme_auspacken(&r.daten) {
                    Some((sprache, wortlaut, t)) => w.sprecher.stimme(&sprache, &wortlaut, &t),
                    None => Err("keine Stimme".into()),
                });
                w.lebt();
            }
            protokoll::TEXT => {
                let runde = w.runde.load(Ordering::Relaxed);
                w.offen.lock().unwrap().push_back(Auftrag { nr: r.nr, text: String::from_utf8_lossy(&r.daten).into_owned(), stimme: stimme.clone(), runde });
                w.neues.notify_one();
            }
            protokoll::ABBRUCH => {
                let mut o = w.offen.lock().unwrap();
                w.runde.fetch_add(1, Ordering::Relaxed);
                o.clear();
            }
            _ => {}
        }
    }
    // ohne Aufraeumen: ein haengender Treiber hielte es hier fest
    std::process::exit(0);
}
