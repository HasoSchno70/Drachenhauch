//! Das Sprechprogramm starten, fuettern und beaufsichtigen. Es rechnet in
//! einem eigenen Prozess: ein Grafiktreiber, der haengen bleibt oder
//! abstuerzt, nimmt sonst das Programm des Nutzers mit. Bleibt es stumm oder
//! faellt um, startet die Aufsicht es neu, mit halb so vielen Texten
//! zugleich, und schickt ihm, was noch offen ist. Beim zweiten Mal bekommt
//! es einen Text nach dem anderen: so zeigt sich der, an dem es liegt.

use crate::protokoll::{self, Rahmen};
use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// So oft hintereinander darf es umfallen, ohne dass ein Text gelingt. Je
/// zwei davon kostet ein Text, der es selbst umwirft.
const ANLAEUFE: u32 = 5;
/// So oft darf ein Text allein das Sprechprogramm umwerfen.
const ALLEIN: u32 = 2;
/// So lange darf es laden (eine langsame Platte, eine neue Karte).
const LADEZEIT: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq)]
pub enum Zustand { Laedt, Bereit, Kaputt(String) }

pub struct Stimme { pub sprache: String, pub wortlaut: String, pub ton: Vec<f32> }

#[derive(Debug, PartialEq)]
enum Stand { Offen, Fertig(Vec<u8>), Misslungen(String) }

struct Auftrag { text: String, stimme: Arc<Stimme>, geschickt: bool, umgeworfen: u32, stand: Stand }

pub struct Innen {
    pub zustand: Zustand,
    pub geraet: String,
    pub neustarts: i64,
    stimme: Option<Arc<Stimme>>,
    auftraege: BTreeMap<u32, Auftrag>,
    naechste: u32,
}

impl Innen {
    pub fn offen(&self) -> usize { self.auftraege.values().filter(|a| a.stand == Stand::Offen).count() }
}

enum Post {
    Anstoss,
    Abbruch,
    Ende,
    Rahmen(u32, Rahmen),
    /// Das Sprechprogramm dieser Nummer ist weg.
    Zu(u32),
}

/// Was nach aussen geht, wenn etwas geschah: Art und Daten (Ereignisse).
pub type Melden = Box<dyn Fn(&str, &str) + Send>;

pub struct Erzaehler {
    teil: Arc<Mutex<Innen>>,
    post: Sender<Post>,
}

impl Drop for Erzaehler {
    fn drop(&mut self) { let _ = self.post.send(Post::Ende); }
}

impl Erzaehler {
    pub fn neu(programm: PathBuf, modell: String, stapel: u32, melden: Melden) -> Erzaehler {
        let teil = Arc::new(Mutex::new(Innen {
            zustand: Zustand::Laedt, geraet: String::new(), neustarts: 0, stimme: None, auftraege: BTreeMap::new(), naechste: 1,
        }));
        let (post, eingang) = channel();
        let aufsicht = Aufsicht { teil: teil.clone(), post: post.clone(), eingang, programm, modell, stapel, melden };
        std::thread::spawn(move || aufsicht.fuehren());
        Erzaehler { teil, post }
    }

    pub fn lesen<T>(&self, f: impl FnOnce(&Innen) -> T) -> T { f(&self.teil.lock().unwrap()) }

    pub fn stimme(&self, s: Stimme) { self.teil.lock().unwrap().stimme = Some(Arc::new(s)); }

    pub fn sprechen(&self, text: &str) -> Result<u32, String> {
        let nr = {
            let mut t = self.teil.lock().unwrap();
            let stimme = t.stimme.clone().ok_or("noch keine Stimme -- erst NARRATOR_SET_VOICE")?;
            let nr = t.naechste;
            t.naechste += 1;
            let stand = match &t.zustand { Zustand::Kaputt(e) => Stand::Misslungen(e.clone()), _ => Stand::Offen };
            t.auftraege.insert(nr, Auftrag { text: text.to_string(), stimme, geschickt: false, umgeworfen: 0, stand });
            nr
        };
        let _ = self.post.send(Post::Anstoss);
        Ok(nr)
    }

    pub fn fertig(&self, nr: i64) -> Result<bool, String> {
        self.lesen(|t| u32::try_from(nr).ok().and_then(|n| t.auftraege.get(&n)).map(|a| a.stand != Stand::Offen)).ok_or_else(|| unbekannt(nr))
    }

    /// Den Ton holen; danach ist der Auftrag vergessen.
    pub fn nehmen(&self, nr: i64) -> Result<Vec<u8>, String> {
        if !self.fertig(nr)? { return Err(format!("der Auftrag {} ist noch nicht fertig", nr)); }
        match self.teil.lock().unwrap().auftraege.remove(&(nr as u32)).map(|a| a.stand) {
            Some(Stand::Fertig(b)) => Ok(b),
            Some(Stand::Misslungen(e)) => Err(format!("der Auftrag {} misslang: {}", nr, e)),
            _ => Err(unbekannt(nr)),
        }
    }

    pub fn abbrechen(&self) {
        self.teil.lock().unwrap().auftraege.clear();
        let _ = self.post.send(Post::Abbruch);
    }
}

fn unbekannt(nr: i64) -> String { format!("den Auftrag {} gibt es nicht (mehr)", nr) }

// ------------------------------------------------------------ der Prozess

struct Motor {
    kind: Child,
    rein: Sender<(u8, u32, Vec<u8>)>,
    letzte_worte: Arc<Mutex<VecDeque<String>>>,
}

impl Motor {
    fn starten(programm: &Path, nr: u32, post: Sender<Post>) -> Result<Motor, String> {
        ausfuehrbar(programm);
        let mut c = Command::new(programm);
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const OHNE_KONSOLE: u32 = 0x0800_0000;
            c.creation_flags(OHNE_KONSOLE);
        }
        let mut kind = c.spawn().map_err(|e| format!("'{}' laesst sich nicht starten ({})", programm.display(), e))?;
        let (mut hinein, mut heraus, fehler) = (kind.stdin.take().unwrap(), kind.stdout.take().unwrap(), kind.stderr.take().unwrap());
        // Schreiben in einem eigenen Faden: liest das Programm nicht, staut
        // es sich hier und nicht in der Aufsicht.
        let (rein, schlange) = channel::<(u8, u32, Vec<u8>)>();
        std::thread::spawn(move || {
            for (art, nr, daten) in schlange {
                if protokoll::schreiben(&mut hinein, art, nr, &daten).is_err() { break; }
            }
        });
        std::thread::spawn(move || {
            while let Ok(Some(r)) = protokoll::lesen(&mut heraus) {
                if post.send(Post::Rahmen(nr, r)).is_err() { return; }
            }
            let _ = post.send(Post::Zu(nr));
        });
        let letzte_worte = Arc::new(Mutex::new(VecDeque::new()));
        let l = letzte_worte.clone();
        std::thread::spawn(move || {
            let laut = std::env::var_os("NARRATOR_LOG").is_some();
            let mut r = BufReader::new(fehler);
            let mut z = Vec::new();
            while r.read_until(b'\n', &mut z).is_ok_and(|n| n > 0) {
                let text = String::from_utf8_lossy(&z).trim().to_string();
                z.clear();
                if laut { eprintln!("narrator: {}", text); }
                if text.is_empty() { continue; }
                let mut l = l.lock().unwrap();
                l.push_back(text);
                if l.len() > 20 { l.pop_front(); }
            }
        });
        Ok(Motor { kind, rein, letzte_worte })
    }

    fn sagen(&self, art: u8, nr: u32, daten: Vec<u8>) { let _ = self.rein.send((art, nr, daten)); }

    /// Beenden, ohne darauf zu wetten: in einem haengenden Treiber dauert es.
    /// Liefert, was es zuletzt auf stderr sagte.
    fn toeten(mut self) -> String {
        let _ = self.kind.kill();
        for _ in 0..100 {
            if !matches!(self.kind.try_wait(), Ok(None)) { break; }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.letzte_worte.lock().unwrap().back().cloned().unwrap_or_default()
    }
}

/// Aus einem ZIP kommt das Programm ohne das Recht, ausgefuehrt zu werden.
fn ausfuehrbar(_programm: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = _programm.metadata() {
            let r = m.permissions().mode();
            if r & 0o100 == 0 { let _ = std::fs::set_permissions(_programm, std::fs::Permissions::from_mode(r | 0o755)); }
        }
    }
}

// ------------------------------------------------------------ die Aufsicht

struct Aufsicht {
    teil: Arc<Mutex<Innen>>,
    post: Sender<Post>,
    eingang: Receiver<Post>,
    programm: PathBuf,
    modell: String,
    stapel: u32,
    melden: Melden,
}

/// Warum ein Lauf des Sprechprogramms zu Ende ging.
enum Ausgang {
    /// Das Handle ist frei.
    Ende,
    /// Es kann nicht laden.
    Unladbar(String),
    /// Es fiel um oder blieb stehen.
    Umgefallen(String),
    /// Der Speicher der Karte reichte nicht.
    ZuViel,
}

impl Aufsicht {
    fn fuehren(mut self) {
        let mut vergeblich = 0;
        for nr in 1.. {
            let motor = match Motor::starten(&self.programm, nr, self.post.clone()) {
                Ok(m) => m,
                Err(e) => return self.kaputt(e),
            };
            let (ausgang, gelungen) = self.lauf(&motor, nr);
            let worte = motor.toeten();
            if gelungen { vergeblich = 0; }
            let einzeln = self.stapel == 1;
            self.stapel = (self.stapel / 2).max(1);
            let mut schuld = None;
            match ausgang {
                Ausgang::Ende => return,
                Ausgang::Unladbar(e) if einzeln => return self.kaputt(e),
                Ausgang::Unladbar(_) | Ausgang::ZuViel => {}
                Ausgang::Umgefallen(e) => {
                    let grund = if worte.is_empty() { e } else { format!("{}: {}", e, worte) };
                    vergeblich += 1;
                    if vergeblich >= ANLAEUFE { return self.kaputt(format!("{}-mal gescheitert, zuletzt: {}", vergeblich, grund)); }
                    if vergeblich > 1 { self.stapel = 1; }
                    if einzeln { schuld = Some(grund); }
                }
            }
            let mut misslang = None;
            {
                let mut t = self.teil.lock().unwrap();
                t.zustand = Zustand::Laedt;
                t.neustarts += 1;
                for (n, a) in t.auftraege.iter_mut().filter(|(_, a)| a.geschickt && a.stand == Stand::Offen) {
                    a.geschickt = false;
                    let Some(grund) = &schuld else { continue };
                    a.umgeworfen += 1;
                    if a.umgeworfen < ALLEIN { continue; }
                    a.stand = Stand::Misslungen(grund.clone());
                    misslang = Some(*n);
                }
            }
            if let Some(n) = misslang { (self.melden)("done", &n.to_string()); }
        }
    }

    /// Es geht nicht: alles Offene misslingt mit diesem Grund.
    fn kaputt(self, grund: String) {
        {
            let mut t = self.teil.lock().unwrap();
            for a in t.auftraege.values_mut().filter(|a| a.stand == Stand::Offen) { a.stand = Stand::Misslungen(grund.clone()); }
            t.zustand = Zustand::Kaputt(grund.clone());
        }
        (self.melden)("failed", &grund);
    }

    /// Ein Leben des Sprechprogramms; dazu, ob darin ein Text gelang.
    fn lauf(&mut self, motor: &Motor, nr: u32) -> (Ausgang, bool) {
        motor.sagen(protokoll::LADEN, self.stapel, self.modell.clone().into_bytes());
        let mut geduld = Duration::ZERO;
        let mut bereit = false;
        let mut gelungen = false;
        let mut stimme: Option<Arc<Stimme>> = None;
        let mut zuletzt = Instant::now();
        loop {
            match self.eingang.recv_timeout(Duration::from_millis(200)) {
                Ok(Post::Ende) | Err(RecvTimeoutError::Disconnected) => return (Ausgang::Ende, gelungen),
                Ok(Post::Abbruch) => motor.sagen(protokoll::ABBRUCH, 0, Vec::new()),
                Ok(Post::Zu(n)) if n == nr => return (Ausgang::Umgefallen("das Sprechprogramm ist abgestuerzt".into()), gelungen),
                Ok(Post::Rahmen(n, r)) if n == nr => {
                    zuletzt = Instant::now();
                    let text = String::from_utf8_lossy(if r.art == protokoll::FERTIG { &[] } else { &r.daten }).into_owned();
                    match r.art {
                        protokoll::BEREIT => {
                            bereit = true;
                            geduld = geduld_fuer(&text);
                            // so viele, wie wirklich in den Speicher passten
                            self.stapel = r.nr.max(1);
                            {
                                let mut t = self.teil.lock().unwrap();
                                t.zustand = Zustand::Bereit;
                                t.geraet = text.clone();
                            }
                            (self.melden)("ready", &text);
                        }
                        protokoll::UNLADBAR => return (Ausgang::Unladbar(text), gelungen),
                        protokoll::GESTOERT if self.stapel > 1 => return (Ausgang::ZuViel, gelungen),
                        protokoll::FERTIG | protokoll::MISSLUNGEN | protokoll::GESTOERT => {
                            gelungen = true;
                            let neu = if r.art == protokoll::FERTIG { Stand::Fertig(r.daten) } else { Stand::Misslungen(text) };
                            let da = self.teil.lock().unwrap().auftraege.get_mut(&r.nr).map(|a| a.stand = neu).is_some();
                            if da { (self.melden)("done", &r.nr.to_string()); }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            let mut t = self.teil.lock().unwrap();
            if !bereit {
                if zuletzt.elapsed() > LADEZEIT { return (Ausgang::Umgefallen("das Modell laedt seit zehn Minuten".into()), gelungen); }
                continue;
            }
            // Der Stapel 1 bekommt auch nur einen: faellt er um, war es der.
            let platz = if self.stapel > 1 { usize::MAX } else { usize::from(!t.auftraege.values().any(|a| a.geschickt && a.stand == Stand::Offen)) };
            for (n, a) in t.auftraege.iter_mut().filter(|(_, a)| !a.geschickt && a.stand == Stand::Offen).take(platz) {
                if !stimme.as_ref().is_some_and(|s| Arc::ptr_eq(s, &a.stimme)) {
                    motor.sagen(protokoll::STIMME, 0, protokoll::stimme_packen(&a.stimme.sprache, &a.stimme.wortlaut, &a.stimme.ton));
                    stimme = Some(a.stimme.clone());
                }
                motor.sagen(protokoll::TEXT, *n, a.text.clone().into_bytes());
                a.geschickt = true;
            }
            // Nur wer etwas zu tun hat, kann haengen.
            if t.offen() == 0 { zuletzt = Instant::now(); }
            if zuletzt.elapsed() > geduld {
                return (Ausgang::Umgefallen("die Grafikkarte antwortet nicht mehr".into()), gelungen);
            }
        }
    }
}

/// So lange darf es beim Rechnen schweigen. Ein Schritt dauert Hundertstel;
/// beim ersten uebersetzt der Treiber noch, und ein Prozessor rechnet am Ton
/// eines Stuecks Minuten.
fn geduld_fuer(geraet: &str) -> Duration {
    match std::env::var("NARRATOR_TIMEOUT_MS").ok().and_then(|t| t.parse().ok()) {
        Some(ms) => Duration::from_millis(ms),
        None => Duration::from_secs(if geraet == "CPU" { 900 } else { 60 }),
    }
}
