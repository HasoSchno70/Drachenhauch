//! HTTP- + HTML-Modul (HTTP_*/URL_*/HTML_*). HTTP via `ureq` ueber EINEN
//! Weg (`http_request`), HTML-Parsing als handgeschriebener Scanner, der
//! kaputtes HTML hinnimmt statt abzubrechen. Feature `http`.
#![cfg(feature = "http")]

use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Wie sich dhrt bei einem Server meldet: Name, Fassung und wo es zu Hause
/// ist (bis 2026.53 "Drachenhauch/0.1" mit einer fremden Adresse, Bericht C6).
pub(crate) const USER_AGENT: &str = concat!("Drachenhauch/", env!("CARGO_PKG_VERSION"),
    " (+https://github.com/HasoSchno70/Drachenhauch)");
const TIMEOUT_SECS: u64 = 10;
// Review-Fund: `read_to_end` hatte KEINE Groessenbegrenzung -- jedes andere
// Read-Builtin in diesem Projekt (NET_RECV/SERIAL_READ/USB_READ) deckelt bei
// genau diesem Wert, mit exakt derselben Begruendung: HTTP_GET/HTTP_POST
// gegen eine URL, die einen mehrere-GB-Stream liefert (oder versehentlich
// eine Video-Datei/einen chunked Endpunkt trifft), allozierte sonst bis der
// Allocator abstuerzt.
const MAX_READ_BYTES: usize = 64 * 1024 * 1024;

pub struct HttpResult {
    pub status: i64,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// Ein Download: wo die Datei liegt (`body` ist dann leer).
    pub datei: Option<String>,
}

pub struct HttpErr {
    pub msg: String,
    pub status: i64, // 0 = Status nicht aktualisieren (Transport-Fehler)
    pub headers: Vec<(String, String)>,
}

/// Eine Antwort von ureq (seit ureq 3 die des Crates `http`).
type Antwort = ureq::http::Response<ureq::Body>;

/// Die Kopfzeilen in der Reihenfolge der Antwort, Namen klein (das liefert
/// `http` schon so). Ein Wert, der kein UTF-8 ist, kommt verlustbehaftet
/// mit, statt die ganze Zeile zu verlieren.
fn collect_headers(resp: &Antwort) -> Vec<(String, String)> {
    resp.headers()
        .iter()
        .map(|(n, v)| (n.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
        .collect()
}

fn finish(resp: Antwort, lauf: Option<&Arc<Lauf>>) -> Result<HttpResult, HttpErr> {
    let status = resp.status().as_u16() as i64;
    let headers = collect_headers(&resp);
    let mut body = Vec::new();
    // `.ok()` hier wuerde einen abgebrochenen Transfer (Verbindung weg
    // mitten im Body) verschlucken -- Status bliebe z.B. 200 und der Aufrufer
    // haette einen still abgeschnittenen Body, ohne jeden Hinweis darauf.
    // `into_reader` hat keine eigene Grenze (anders als `read_to_vec` mit
    // 10 MB); die Grenze ist diese hier.
    let mut limited = rumpf(resp, lauf).take(MAX_READ_BYTES as u64 + 1);
    match limited.read_to_end(&mut body) {
        Ok(_) if body.len() > MAX_READ_BYTES => Err(HttpErr {
            msg: format!("HTTP-Antwort ueberschreitet das Limit von {} Byte", MAX_READ_BYTES),
            status,
            headers,
        }),
        Ok(_) => Ok(HttpResult { status, headers, body, datei: None }),
        Err(e) => Err(HttpErr {
            msg: format!("der Rumpf der Antwort liess sich nicht lesen: {}", e),
            status,
            headers,
        }),
    }
}

/// Die Meldung eines Abrufs mit dem gerufenen Befehl vorn -- wie NET, WS und
/// MQTT (`NET_TCP_CONNECT: keine Verbindung ...`). Bis 2026.54 begann sie mit
/// "HTTP-Fehler:" bzw. "HTTP 404 ..." ohne Befehl (Bericht 2, C3). Eine
/// Meldung, die schon einen Befehl nennt (`HTTP_REQUEST: unbekannte
/// Methode`), bleibt.
pub fn meldung(fn_: &str, msg: String) -> String {
    let hat_befehl = msg.split_once(": ").is_some_and(|(k, _)| !k.is_empty()
        && k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '$'));
    if hat_befehl { msg } else { format!("{}: {}", fn_, msg) }
}

/// Eine Antwort mit Fehlerstatus (4xx/5xx) als Fehler. Seit ureq 3 meldet
/// ureq den Status nicht selbst (`http_status_as_error(false)`), damit die
/// Kopfzeilen der Antwort erhalten bleiben.
fn status_fehler(resp: &Antwort, url: &str) -> HttpErr {
    let s = resp.status();
    HttpErr {
        msg: format!("HTTP {} {} - {}", s.as_u16(), s.canonical_reason().unwrap_or(""), url),
        status: s.as_u16() as i64,
        headers: collect_headers(resp),
    }
}

fn map_err(e: ureq::Error, url: &str) -> HttpErr {
    use std::io::ErrorKind as K;
    // Ohne Verbindung (kein Netz, falscher Rechner, niemand am Port)
    // ein Wort, was das heisst -- die Meldung von ureq ist englisch.
    let io_art = match &e {
        ureq::Error::Io(io) => Some(io.kind()),
        _ => None,
    };
    let hinweis = match (&e, io_art) {
        (ureq::Error::ConnectionFailed | ureq::Error::HostNotFound, _)
        | (_, Some(K::ConnectionRefused | K::ConnectionReset | K::ConnectionAborted
            | K::NotConnected | K::AddrNotAvailable | K::HostUnreachable | K::NetworkUnreachable)) =>
            " -- keine Verbindung: kein Netz, oder der Server ist nicht erreichbar",
        (ureq::Error::Timeout(_), _) | (_, Some(K::TimedOut | K::WouldBlock)) =>
            " -- keine Antwort in der Zeitgrenze (HTTP_TIMEOUT)",
        _ => "",
    };
    if matches!(e, ureq::Error::BadUri(_) | ureq::Error::Http(_)) {
        return url_fehler(url);
    }
    // Die Meldung von ureq 3 nennt die URL nicht; sie steht hier genau einmal
    // und vorn, wie bei ureq 2 (Buch "Fenster, Formulare, Daten", Kapitel 16:
    // "Keine Antwort: HTTP_RESULT:", die Adresse, was das System sagt, dann
    // der Hinweis).
    HttpErr { msg: format!("{}: {}{}", url, e, hinweis), status: 0, headers: vec![] }
}

/// Eine URL, mit der sich keine Anfrage bauen laesst (kein Schema, kaputte
/// Zeichen). ureq 2 sagte es englisch ("Bad URL: failed to parse URL ..."),
/// ureq 3 anders englisch -- jetzt mit einem Wort, was fehlt.
fn url_fehler(url: &str) -> HttpErr {
    HttpErr {
        msg: format!("ungueltige URL '{}' -- erwartet eine Adresse mit http:// oder https://", url),
        status: 0,
        headers: vec![],
    }
}

/// Die HTTP-Methoden, die `HTTP_REQUEST` annimmt (WP C).
///
/// Bewusst eine feste Liste statt "alles durchreichen": ein Tippfehler
/// (`"GTE"`) kaeme sonst als merkwuerdige Server-Antwort zurueck statt als
/// Fehler an der Stelle, an der er steht.
pub const METHODEN: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// Eine vollstaendig beschriebene HTTP-Anfrage (WP C). `http_get`/`http_post`
/// sind seitdem nur noch Kurzformen davon -- es gibt genau EINEN Weg, wie eine
/// Anfrage zusammengebaut und abgeschickt wird.
pub struct Anfrage {
    pub methode: String,
    pub url: String,
    pub body: Vec<u8>,
    /// Zusaetzliche Kopfzeilen in Reihenfolge. `User-Agent` bzw.
    /// `Content-Type` hier zu setzen ueberschreibt die Vorgabe.
    pub header: Vec<(String, String)>,
    /// Frist in ms.
    pub timeout: u64,
    /// Eine Antwort mit Fehlerstatus (4xx/5xx) als `Ok` liefern, samt Rumpf
    /// -- fuer Aufrufer, die den Fehlertext des Servers zeigen wollen
    /// (`cloud`). Vorgabe: ein Fehlerstatus ist ein `HttpErr`.
    pub fehlerstatus_als_antwort: bool,
    /// Eigene CA (PEM-Datei) statt der oeffentlichen Wurzeln --
    /// NET_SET_TLS_CA, wie bei MQTT und WS (Bericht 2, G5).
    pub ca: Option<String>,
    /// Die Frist gilt fuer jedes Warten auf Daten statt fuer die ganze
    /// Anfrage: ein grosser Download darf Stunden dauern, eine stumme
    /// Leitung nicht.
    pub frist_je_lesen: bool,
    /// Fortschritt und Abbruch eines Abrufs im Hintergrund.
    pub lauf: Option<Arc<Lauf>>,
}

impl Anfrage {
    pub fn neu(methode: &str, url: &str) -> Anfrage {
        Anfrage {
            methode: methode.to_string(),
            url: url.to_string(),
            body: Vec::new(),
            header: Vec::new(),
            timeout: TIMEOUT_SECS * 1000,
            fehlerstatus_als_antwort: false,
            ca: None,
            frist_je_lesen: false,
            lauf: None,
        }
    }
}

/// Der Client einer Anfrage, mit ihrer Zeitgrenze; mit eigener CA einer,
/// der NUR ihr glaubt.
///
/// Was ureq 3 anders vorgibt als ureq 2, ist hier auf den alten Stand
/// gesetzt: kein Proxy aus der Umgebung (ureq 3 liest `HTTP_PROXY` & Co.),
/// hoechstens 5 Weiterleitungen (ureq 3: 10), ein Fehlerstatus ist eine
/// Antwort (entschieden wird in `http_request`). Die Zeitgrenze gilt fuer
/// die ganze Anfrage samt Rumpf wie `timeout` in ureq 2 -- ausser mit
/// `je_lesen`: dann fuer Namen, Verbindung und jedes einzelne Lesen.
fn agent(ca: Option<&str>, timeout_ms: u64, je_lesen: bool) -> Result<ureq::Agent, HttpErr> {
    let konfig = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(5)
        .http_status_as_error(false)
        .user_agent(USER_AGENT);
    let frist = Some(Duration::from_millis(timeout_ms));
    let konfig = if je_lesen {
        konfig.timeout_resolve(frist).timeout_connect(frist).timeout_per_read(frist).timeout_per_write(frist)
    } else {
        konfig.timeout_global(frist)
    };
    // Der Anbieter ausdruecklich (ring, wie alle TLS-Verbindungen): ureq ist
    // ohne eigenen eingebunden (Cargo.toml).
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(crate::tls::anbieter()));
    let Some(pfad) = ca else { return Ok(konfig.tls_config(tls.build()).build().new_agent()) };
    #[cfg(feature = "net")]
    {
        let fehler = |msg: String| HttpErr { msg, status: 0, headers: vec![] };
        let wurzeln: Vec<ureq::tls::Certificate<'static>> =
            crate::tls::ca_zertifikate(pfad, "NET_SET_TLS_CA").map_err(fehler)?
                .iter().map(|z| ureq::tls::Certificate::from_der(z.as_ref()).to_owned()).collect();
        let tls = tls
            .root_certs(ureq::tls::RootCerts::Specific(std::sync::Arc::new(wurzeln)))
            .build();
        Ok(konfig.tls_config(tls).build().new_agent())
    }
    #[cfg(not(feature = "net"))]
    {
        Err(HttpErr { msg: format!("NET_SET_TLS_CA: {} -- eine eigene CA braucht den Bau mit net", pfad), status: 0, headers: vec![] })
    }
}

/// Baut die Anfrage fuer ureq. Kopfzeilen ERSETZEN eine gleichnamige (wie
/// `set` in ureq 2; `http::request::Builder::header` haengte sie an), so
/// gewinnt die eigene `User-Agent`-Zeile ueber die Vorgabe.
fn anfrage_bauen<B>(methode: &str, url: &str, header: &[(String, String)], body: B)
    -> Result<ureq::http::Request<B>, HttpErr>
{
    use ureq::http::header::{HeaderName, HeaderValue};
    let fehler = |msg: String| HttpErr { msg, status: 0, headers: vec![] };
    let mut r = ureq::http::Request::builder().method(methode).uri(url).body(body)
        .map_err(|_| url_fehler(url))?;
    for (k, v) in header {
        let name = HeaderName::from_bytes(k.as_bytes())
            .map_err(|e| fehler(format!("HTTP_SET_HEADER: Kopfzeile '{}': {}", k, e)))?;
        let wert = HeaderValue::from_bytes(v.as_bytes())
            .map_err(|e| fehler(format!("HTTP_SET_HEADER: Kopfzeile '{}': {}", k, e)))?;
        r.headers_mut().insert(name, wert);
    }
    Ok(r)
}

/// Prueft eine Kopfzeile, bevor sie ins Protokoll geht.
///
/// Der wichtige Teil ist das Verbot von CR/LF im WERT: eine Zeilenschaltung
/// dort haengt der Anfrage beliebige weitere Kopfzeilen an
/// (Header-Injection). Kommt der Wert aus einer Benutzereingabe -- und das
/// tut er bei einem Token oder einem Dateinamen schnell -- ist das eine
/// Luecke und keine Kosmetik.
pub fn pruefe_header(name: &str, wert: &str) -> Result<(), String> {
    crate::kodierung::kopfzeile_pruefen("HTTP_SET_HEADER", name, wert)
}

/// Baut die Anfrage und schickt sie ab -- der EINE Weg, `http_request` und
/// `http_download` lesen nur noch die Antwort.
fn abschicken(anfrage: &Anfrage) -> Result<Antwort, HttpErr> {
    let m = anfrage.methode.to_ascii_uppercase();
    if !METHODEN.contains(&m.as_str()) {
        return Err(HttpErr {
            msg: format!("HTTP_REQUEST: unbekannte Methode '{}' (erlaubt: {})",
                         anfrage.methode, METHODEN.join(", ")),
            status: 0,
            headers: vec![],
        });
    }
    for (k, v) in &anfrage.header {
        if let Err(msg) = pruefe_header(k, v) {
            return Err(HttpErr { msg, status: 0, headers: vec![] });
        }
    }
    let a = agent(anfrage.ca.as_deref(), anfrage.timeout, anfrage.frist_je_lesen)?;
    if let Some(l) = &anfrage.lauf { l.agent_merken(&a)?; }
    // Die Vorgabe `User-Agent` setzt der Agent; eine eigene Kopfzeile
    // gleichen Namens gewinnt (ureq setzt seine nur, wo keine steht).
    // KEIN geratener Content-Type: welchen Typ ein Rumpf hat, weiss nur der
    // Aufrufer. Ein falsch geratenes "application/json" waere schlimmer als
    // gar keines -- es setzte eine Behauptung in die Welt, die der Aufrufer
    // nicht mehr zurueckziehen kann, ohne sie zu kennen.
    // Ohne Rumpf `()`: ein leerer `&[u8]` schickte bei GET ein
    // `Content-Length: 0` mit, das ureq 2 nicht schickte.
    let antwort = if anfrage.body.is_empty() {
        a.run(anfrage_bauen(&m, &anfrage.url, &anfrage.header, ())?)
    } else {
        a.run(anfrage_bauen(&m, &anfrage.url, &anfrage.header, anfrage.body.as_slice())?)
    };
    antwort.map_err(|e| map_err(e, &anfrage.url))
}

/// Schickt eine beliebige HTTP-Anfrage ab und liest die Antwort in den
/// Speicher.
pub fn http_request(anfrage: &Anfrage) -> Result<HttpResult, HttpErr> {
    let resp = abschicken(anfrage)?;
    if resp.status().as_u16() >= 400 && !anfrage.fehlerstatus_als_antwort {
        return Err(status_fehler(&resp, &anfrage.url));
    }
    finish(resp, anfrage.lauf.as_ref())
}

// Fruehere `http_get`/`http_post`-Kurzformen gibt es hier nicht mehr: seit
// WP C baut die VM ihre Anfrage selbst, weil sie die dauerhaften Kopfzeilen
// (HTTP_SET_HEADER) und die Zeitgrenze (HTTP_TIMEOUT) einsetzen muss. Zwei
// Wege, eine Anfrage zu bauen, waeren genau der Ort, an dem eines von beidem
// irgendwann fehlt.

pub struct HttpDownloadResult {
    pub status: i64,
    pub headers: Vec<(String, String)>,
    pub bytes: i64,
}

/// Laedt eine Datei, ohne sie im Speicher zu halten.
///
/// Geschrieben wird in eine Datei daneben (`ziel.<nummer>.part`), die erst am
/// Ende den Namen des Ziels bekommt: ein Programm sieht nie eine halbe Datei,
/// und bricht die Uebertragung ab, bleibt eine vorhandene die alte.
///
/// Die Anfrage baut die VM wie fuer HTTP_GET (`Anfrage`): mit den Kopfzeilen
/// aus HTTP_SET_HEADER und der Zeitgrenze aus HTTP_TIMEOUT. Bis 2026.53 baute
/// HTTP_DOWNLOAD seine eigene und liess beides weg -- eine Datei hinter
/// `Authorization: Bearer ...` liess sich so nicht laden.
pub fn http_download(anfrage: &Anfrage, path: &str) -> Result<HttpDownloadResult, HttpErr> {
    let resp = abschicken(anfrage)?;
    let url = anfrage.url.as_str();
    if resp.status().as_u16() >= 400 {
        return Err(status_fehler(&resp, url));
    }
    let status = resp.status().as_u16() as i64;
    let headers = collect_headers(&resp);
    let fehler = |msg: String| HttpErr { msg, status, headers: headers.clone() };
    let schreiben = |e: std::io::Error| fehler(format!("Datei '{}' nicht schreibbar: {}", path, e));
    let ziel = std::path::Path::new(path);
    // Ein Geraet (/dev/null) oder ein Verweis bleibt, was es ist: dort hinein
    // wird direkt geschrieben, ein Umbenennen ersetzte es.
    let direkt = std::fs::symlink_metadata(ziel).is_ok_and(|m| !m.is_file());
    let neben = if direkt { ziel.to_path_buf() } else { teil_pfad(ziel) };
    let weg = || if !direkt { let _ = std::fs::remove_file(&neben); };
    let datei = match &anfrage.lauf {
        Some(l) => l.datei_anlegen(&neben, direkt),
        None => std::fs::File::create(&neben),
    }.map_err(schreiben)?;
    let mut writer = std::io::BufWriter::new(datei);
    let mut reader = rumpf(resp, anfrage.lauf.as_ref());
    // Lesen und Schreiben getrennt melden: eine volle Platte ist kein
    // Verbindungsfehler (bis 2026.62 hiess sie so).
    let mut puffer = vec![0u8; 64 * 1024];
    let mut bytes = 0i64;
    loop {
        let n = match reader.read(&mut puffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(writer);
                weg();
                return Err(fehler(format!("Verbindung beim Lesen abgebrochen: {}{}", e, still_hinweis(&e))));
            }
        };
        if let Err(e) = writer.write_all(&puffer[..n]) {
            drop(writer);
            weg();
            return Err(schreiben(e));
        }
        bytes += n as i64;
    }
    let zu = writer.into_inner().map_err(|e| e.into_error()).map(drop);
    // Ein Abbruch kann bei einer Antwort ohne Laenge wie ihr Ende aussehen.
    if anfrage.lauf.as_ref().is_some_and(|l| l.abgebrochen()) {
        weg();
        return Err(fehler("abgebrochen".to_string()));
    }
    let fertig = zu.and_then(|_| if direkt { Ok(()) } else { std::fs::rename(&neben, ziel) });
    if let Err(e) = fertig {
        weg();
        return Err(schreiben(e));
    }
    Ok(HttpDownloadResult { status, headers, bytes })
}

/// Der Name, unter dem eine Datei waehrend des Ladens liegt. Mit Nummer: zwei
/// Downloads auf dasselbe Ziel (Abbrechen und gleich neu starten) schreiben
/// nie in dieselbe Datei.
fn teil_pfad(ziel: &std::path::Path) -> std::path::PathBuf {
    static NUMMER: AtomicU64 = AtomicU64::new(1);
    let mut name = ziel.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{}.part", std::process::id(), NUMMER.fetch_add(1, Ordering::Relaxed)));
    ziel.with_file_name(name)
}

fn still_hinweis(e: &std::io::Error) -> &'static str {
    use std::io::ErrorKind as K;
    let zeit = matches!(e.kind(), K::TimedOut | K::WouldBlock)
        || matches!(e.get_ref().and_then(|i| i.downcast_ref::<ureq::Error>()), Some(ureq::Error::Timeout(_)));
    if zeit { " -- keine Antwort in der Zeitgrenze (HTTP_TIMEOUT)" } else { "" }
}

/// Was das Programm von einem Abruf im Hintergrund sieht und womit es ihn
/// anhaelt: geteilt zwischen der VM und dem Faden, der laedt.
#[derive(Default)]
pub struct Lauf {
    geladen: AtomicU64,
    /// Laenge laut Server + 1; 0 = unbekannt.
    gesamt: AtomicU64,
    griff: Mutex<Griff>,
}

#[derive(Default)]
struct Griff {
    abbruch: bool,
    agent: Option<ureq::Agent>,
    /// Die Datei, die beim Abbrechen verschwindet.
    teil: Option<std::path::PathBuf>,
}

impl Lauf {
    pub fn geladen(&self) -> i64 { self.geladen.load(Ordering::Relaxed) as i64 }
    /// -1, solange der Server keine Laenge genannt hat.
    pub fn gesamt(&self) -> i64 { self.gesamt.load(Ordering::Relaxed) as i64 - 1 }
    fn griff(&self) -> std::sync::MutexGuard<'_, Griff> { self.griff.lock().unwrap_or_else(|e| e.into_inner()) }
    fn abgebrochen(&self) -> bool { self.griff().abbruch }

    /// Die Uebertragung anhalten: Verbindung zu, halbe Datei weg. Der Faden
    /// endet am naechsten Lesen von selbst.
    pub fn abbrechen(&self) {
        let mut g = self.griff();
        g.abbruch = true;
        if let Some(a) = g.agent.take() { a.shutdown(); }
        if let Some(t) = g.teil.take() { let _ = std::fs::remove_file(t); }
    }

    fn agent_merken(&self, a: &ureq::Agent) -> Result<(), HttpErr> {
        let mut g = self.griff();
        if g.abbruch { return Err(HttpErr { msg: "abgebrochen".into(), status: 0, headers: vec![] }); }
        g.agent = Some(a.clone());
        Ok(())
    }

    /// Unter derselben Sperre wie `abbrechen`: nach einem Abbruch entsteht
    /// keine Datei mehr, die niemand wegraeumt.
    fn datei_anlegen(&self, p: &std::path::Path, direkt: bool) -> std::io::Result<std::fs::File> {
        let mut g = self.griff();
        if g.abbruch { return Err(std::io::Error::other("abgebrochen")); }
        let f = std::fs::File::create(p)?;
        if !direkt { g.teil = Some(p.to_path_buf()); }
        Ok(f)
    }
}

/// Zaehlt mit, was ankommt, und weckt ein Fenster im Leerlauf
/// (WINDOW_WAIT_EVENTS) hoechstens zehnmal je Sekunde -- sonst stuende der
/// Fortschrittsbalken dort still.
struct Zaehler<L: Read> { innen: L, lauf: Option<Arc<Lauf>>, geweckt: std::time::Instant }

impl<L: Read> Read for Zaehler<L> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.innen.read(buf)?;
        if let Some(l) = &self.lauf {
            l.geladen.fetch_add(n as u64, Ordering::Relaxed);
            if self.geweckt.elapsed() >= Duration::from_millis(100) {
                self.geweckt = std::time::Instant::now();
                #[cfg(feature = "graphics")]
                crate::leerlauf::wecken();
            }
        }
        Ok(n)
    }
}

/// Der Rumpf einer Antwort zum Lesen, mitgezaehlt fuer HTTP_RECEIVED.
fn rumpf(resp: Antwort, lauf: Option<&Arc<Lauf>>) -> Zaehler<impl Read> {
    let body = resp.into_body();
    if let (Some(l), Some(n)) = (lauf, body.content_length()) { l.gesamt.store(n.saturating_add(1), Ordering::Relaxed); }
    // Der erste Stand gleich: `geweckt` liegt in der Vergangenheit.
    let jetzt = std::time::Instant::now();
    Zaehler { innen: body.into_reader(), lauf: lauf.cloned(),
              geweckt: jetzt.checked_sub(Duration::from_secs(1)).unwrap_or(jetzt) }
}

/// Die laufenden Abrufe der VM (HTTP_*_START), je Nummer mit ihrem `Lauf`.
/// Endet das Programm, brechen die offenen ab und lassen keine halbe Datei
/// liegen.
#[derive(Default)]
pub struct Laeufe(std::collections::HashMap<i64, Arc<Lauf>>);

impl Laeufe {
    pub fn merken(&mut self, id: i64, l: Arc<Lauf>) { self.0.insert(id, l); }
    pub fn holen(&self, id: i64) -> Option<&Arc<Lauf>> { self.0.get(&id) }
    pub fn vergessen(&mut self, id: i64) { self.0.remove(&id); }
    pub fn abbrechen(&mut self, id: i64) { if let Some(l) = self.0.remove(&id) { l.abbrechen(); } }
}

impl Drop for Laeufe {
    fn drop(&mut self) { for l in self.0.values() { l.abbrechen(); } }
}

// --- URL-Encoding -----------------------------------------------------------

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{:02X}", b));
        }
    }
    out
}

// URL_DECODE dekodiert streng (`kodierung::prozent_streng`, Regel 13):
// `%XX` zurueck, `+` bleibt (anders als ein Formular).

// --- HTML-Entities ----------------------------------------------------------

fn named_entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'",
        "nbsp" => "\u{a0}", "copy" => "©", "reg" => "®", "trade" => "™",
        "mdash" => "—", "ndash" => "–", "hellip" => "…", "deg" => "°",
        "euro" => "€", "pound" => "£", "cent" => "¢", "sect" => "§",
        "laquo" => "«", "raquo" => "»", "middot" => "·", "bull" => "•",
        "ldquo" => "\u{201c}", "rdquo" => "\u{201d}", "lsquo" => "\u{2018}", "rsquo" => "\u{2019}",
        "auml" => "ä", "ouml" => "ö", "uuml" => "ü", "Auml" => "Ä", "Ouml" => "Ö", "Uuml" => "Ü",
        "szlig" => "ß", "eacute" => "é", "egrave" => "è", "agrave" => "à",
        _ => return None,
    })
}

/// Dekodiert &amp;/&#NN;/&#xHH;/benannte Entities. Unbekannte bleiben literal.
fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            if let Some(semi) = chars[i + 1..].iter().position(|&c| c == ';').map(|p| i + 1 + p) {
                if semi - i <= 12 {
                    let ent: String = chars[i + 1..semi].iter().collect();
                    let decoded = if let Some(rest) = ent.strip_prefix('#') {
                        let code = if let Some(hex) = rest.strip_prefix(['x', 'X']) {
                            u32::from_str_radix(hex, 16).ok()
                        } else {
                            rest.parse::<u32>().ok()
                        };
                        code.and_then(char::from_u32).map(|c| c.to_string())
                    } else {
                        named_entity(&ent).map(|s| s.to_string())
                    };
                    if let Some(d) = decoded {
                        out.push_str(&d);
                        i = semi + 1;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

// --- HTML-Scanner -----------------------------------------------------------

const BLOCK_TAGS: &[&str] = &["p", "br", "div", "li", "tr", "h1", "h2", "h3", "h4", "h5", "h6"];
const SKIP_TAGS: &[&str] = &["script", "style", "noscript"];

struct Tag {
    name: String,  // lowercase Tag-Name
    closing: bool,
}

fn parse_tag(raw: &str) -> Tag {
    let closing = raw.starts_with('/');
    let body = raw.trim_start_matches('/');
    let name: String = body.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
    Tag { name, closing }
}

/// Erkennt einen HTML-Kommentar `<!-- ... -->` ab Position `i` (die auf `<`
/// zeigt) und liefert den Index direkt NACH dem schliessenden `-->`. Ohne das
/// wuerde der generische Tag-Scanner (der einfach bis zum naechsten `>`
/// laeuft) an einem `>` INNERHALB eines Kommentars vorzeitig abbrechen --
/// betrifft auch ganz normales, wohlgeformtes HTML (z.B. `<!-- if (x>1) -->`).
fn comment_end(chars: &[char], i: usize) -> Option<usize> {
    if !chars[i..].starts_with(&['<', '!', '-', '-']) {
        return None;
    }
    let mut j = i + 4;
    while j + 2 < chars.len() {
        if chars[j] == '-' && chars[j + 1] == '-' && chars[j + 2] == '>' {
            return Some(j + 3);
        }
        j += 1;
    }
    Some(chars.len()) // unabgeschlossener Kommentar -> Rest des Dokuments verschlucken
}

/// Beginnt bei `i` (dort steht `<`) ein Tag? Wie im HTML-Tokenizer nur, wenn
/// ein Buchstabe, `/` + Buchstabe, `!` oder `?` folgt -- sonst ist `<` Text.
/// Bis 2026.27 galt jedes `<` als Tag-Anfang: aus `a < b und c > d` wurde
/// `a d` (gefunden beim Feed-Leser, Ueberschriften mit Vergleichen).
fn tag_beginnt(chars: &[char], i: usize) -> bool {
    match chars.get(i + 1) {
        Some(c) if c.is_ascii_alphabetic() || *c == '!' || *c == '?' => true,
        Some('/') => chars.get(i + 2).is_some_and(|c| c.is_ascii_alphabetic()),
        _ => false,
    }
}

/// HTML_TEXT: Tags raus, Entities dekodiert, script/style geskippt,
/// Block-Tags -> Newline, Whitespace zusammengezogen.
pub fn html_text(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut skip = 0i32;
    while i < chars.len() {
        if chars[i] == '<' && tag_beginnt(&chars, i) {
            if let Some(end) = comment_end(&chars, i) {
                i = end;
                continue;
            }
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '>' {
                j += 1;
            }
            let raw: String = chars[i + 1..j.min(chars.len())].iter().collect();
            i = if j < chars.len() { j + 1 } else { j };
            let tag = parse_tag(&raw);
            if SKIP_TAGS.contains(&tag.name.as_str()) {
                if tag.closing {
                    if skip > 0 { skip -= 1; }
                } else if !raw.ends_with('/') {
                    skip += 1;
                }
            }
            if !tag.closing && BLOCK_TAGS.contains(&tag.name.as_str()) {
                out.push('\n');
            }
        } else {
            if skip == 0 {
                out.push(chars[i]);
            }
            i += 1;
        }
    }
    let decoded = decode_entities(&out);
    // [ \t]+ -> " ", \n{3,} -> "\n\n", trim.
    let sp = regex::Regex::new(r"[ \t]+").unwrap().replace_all(&decoded, " ");
    let nl = regex::Regex::new(r"\n{3,}").unwrap().replace_all(&sp, "\n\n");
    nl.trim().to_string()
}

/// HTML_FIND_ALL: Inner-HTML aller <tag>...</tag> (mit Tags drin, Entities roh,
/// korrektes Nesting fuer gleiche Tags).
pub fn html_find_all(s: &str, target: &str) -> Vec<String> {
    let target = target.to_lowercase();
    let chars: Vec<char> = s.chars().collect();
    let mut found: Vec<String> = Vec::new();
    let mut buf = String::new();
    let mut depth = 0i32;
    let mut i = 0;
    while i < chars.len() {
        // Wie in HTML_TEXT ist `<` nur dann ein Tag, wenn ein Buchstabe & Co.
        // folgt -- bis 2026.53 fehlte das hier: `<p>a < b</p><p>zwei</p>`
        // lieferte 0 statt 2 Treffer.
        if chars[i] == '<' && tag_beginnt(&chars, i) {
            if let Some(end) = comment_end(&chars, i) {
                if depth > 0 {
                    buf.extend(chars[i..end].iter());
                }
                i = end;
                continue;
            }
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '>' {
                j += 1;
            }
            let raw: String = chars[i + 1..j.min(chars.len())].iter().collect();
            i = if j < chars.len() { j + 1 } else { j };
            let tag = parse_tag(&raw);
            let self_closing = raw.ends_with('/');
            if tag.name == target && !tag.closing && !self_closing {
                if depth > 0 {
                    buf.push('<');
                    buf.push_str(&raw);
                    buf.push('>');
                }
                depth += 1;
            } else if tag.name == target && tag.closing {
                // Ein verwaistes Closing-Tag (kein passendes Opening zuvor)
                // darf depth NICHT unter 0 druecken -- sonst passt der
                // depth==0-Check fuer alle NACHFOLGENDEN, korrekt
                // verschachtelten Treffer nie wieder und sie fallen
                // stillschweigend aus dem Ergebnis.
                if depth > 0 {
                    if depth > 1 {
                        buf.push_str(&format!("</{}>", target));
                    }
                    depth -= 1;
                    if depth == 0 {
                        found.push(std::mem::take(&mut buf));
                    }
                }
            } else if depth > 0 {
                buf.push('<');
                buf.push_str(&raw);
                buf.push('>');
            }
        } else {
            if depth > 0 {
                buf.push(chars[i]);
            }
            i += 1;
        }
    }
    found
}

/// HTML_GET_ATTR: Attribut-Wert aus dem ersten passenden Tag (" / ' / bare).
pub fn html_get_attr(s: &str, attr: &str) -> String {
    if attr.is_empty() {
        return String::new();
    }
    let esc = regex::escape(attr);
    for pat in [
        format!(r#"(?i)\s{}\s*=\s*"([^"]*)""#, esc),
        format!(r#"(?i)\s{}\s*=\s*'([^']*)'"#, esc),
        format!(r#"(?i)\s{}\s*=\s*([^\s>]+)"#, esc),
    ] {
        if let Ok(re) = regex::Regex::new(&pat) {
            if let Some(c) = re.captures(s) {
                if let Some(m) = c.get(1) {
                    return decode_entities(m.as_str());
                }
            }
        }
    }
    String::new()
}

// ===================================================================
//  Abrufe im Hintergrund (HTTP_GET_START / HTTP_READY / HTTP_RESULT)
// ===================================================================
//
//  `HTTP_GET` haelt das Programm an, bis die Antwort da ist -- gemessen
//  rund 0,4 s fuer eine mittlere JSON-Antwort, bei schlechter Verbindung
//  bis zum Timeout von 10 s. In einer Schleife mit 60 Bildern je Sekunde
//  heisst das: das Fenster steht, keine Maus, keine Taste, kein Neuzeichnen.
//
//  Darum hier derselbe Abruf auf einem eigenen Thread. Das Programm startet
//  ihn, fragt pro Bild einmal nach (`HTTP_READY`) und holt das Ergebnis ab,
//  wenn es da ist -- dasselbe Muster wie `INPUT_UPDATE`/`TIMER_UPDATE`:
//  nachsehen statt warten.
//
//  Bewusst NUR GET: das deckt "Daten holen" ab, und jede weitere Form
//  verdoppelt die Zustaende, die ein Programm im Blick behalten muss.

//  Die Verwaltung (Nummern, Nachsehen, Abholen) ist `hintergrund::Auftraege`
//  -- dieselbe wie bei `TASK_*` und `SHELL_START`. Gestartet wird in
//  `vm_dienste.rs` mit `http_request` als Arbeit.

/// Die Auftraege der HTTP-Abrufe; `was` ist die URL (`HTTP_URL$`).
pub type Abrufe = crate::hintergrund::Auftraege<Result<HttpResult, HttpErr>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spitze_klammer_ohne_buchstaben_ist_text() {
        assert_eq!(html_text("a < b und c > d"), "a < b und c > d");
        assert_eq!(html_text("1 <2 und x</ y"), "1 <2 und x</ y");
        assert_eq!(html_text("<p>x</p><!-- k -->y<br/>z"), "xy\nz");
        assert_eq!(html_text("a<b>fett</b>"), "afett");
    }

    // Ein selbst ausgestelltes Zertifikat fuer 127.0.0.1 (EC P-256, gueltig
    // bis 2126, CA:FALSE) und sein Schluessel -- NUR fuer diese Tests, es
    // schuetzt nichts. Erzeugt 2026-12-06 mit
    // `openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes
    //  -days 36500` (subjectAltName IP:127.0.0.1, extendedKeyUsage serverAuth).
    #[cfg(feature = "net")]
    const TEST_ZERT: &str = "-----BEGIN CERTIFICATE-----
MIIBkjCCATegAwIBAgIUGnRurYyqGCYUhb+l1lGWc4DY2oowCgYIKoZIzj0EAwIw
FDESMBAGA1UEAwwJMTI3LjAuMC4xMCAXDTI2MTIwNjEzNTUxMVoYDzIxMjYxMTEy
MTM1NTExWjAUMRIwEAYDVQQDDAkxMjcuMC4wLjEwWTATBgcqhkjOPQIBBggqhkjO
PQMBBwNCAATuhbBWKs4Z8JZOz7lhyYiueyk1usmF3FVW7m+hiqONOgHT7gVGjgc0
4zLUjiWIeNF6CuXxv/nOxoInYz+S+F57o2UwYzAMBgNVHRMBAf8EAjAAMA4GA1Ud
DwEB/wQEAwIHgDATBgNVHSUEDDAKBggrBgEFBQcDATAPBgNVHREECDAGhwR/AAAB
MB0GA1UdDgQWBBTfgQLFtFcHJBRPaOQKhDGXvaLJBjAKBggqhkjOPQQDAgNJADBG
AiEAnbXBzQv9d0C6kwv3835hu8CXwWCNG0Fgb1fUt7MRFxsCIQD3RtF+EcBP7ImI
3VANMMjzMNyztUTEpyfZNuPZ04xJ8Q==
-----END CERTIFICATE-----
";
    #[cfg(feature = "net")]
    const TEST_SCHLUESSEL: &str = "-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgOxtnH5XecAzhmwSd
Wgd4KHsA7TZu+nSZ/udaTaihZaGhRANCAATuhbBWKs4Z8JZOz7lhyYiueyk1usmF
3FVW7m+hiqONOgHT7gVGjgc04zLUjiWIeNF6CuXxv/nOxoInYz+S+F57
-----END PRIVATE KEY-----
";

    /// Ein HTTPS-Server auf 127.0.0.1 fuer `n` Verbindungen; jede bekommt
    /// ihren eigenen Anfragekopf als Rumpf zurueck. Scheitert ein Handschlag
    /// (der Client glaubt dem Zertifikat nicht), geht es mit der naechsten
    /// Verbindung weiter.
    #[cfg(feature = "net")]
    fn tls_echo(n: usize) -> (u16, std::thread::JoinHandle<()>) {
        use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
        use std::io::Write;
        let zert = CertificateDer::from_pem_slice(TEST_ZERT.as_bytes()).unwrap();
        let schl = PrivateKeyDer::from_pem_slice(TEST_SCHLUESSEL.as_bytes()).unwrap();
        let konfig = std::sync::Arc::new(
            rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(crate::tls::anbieter()))
                .with_safe_default_protocol_versions().unwrap()
                .with_no_client_auth()
                .with_single_cert(vec![zert], schl).unwrap());
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            for _ in 0..n {
                let Ok((tcp, _)) = l.accept() else { return };
                tcp.set_read_timeout(Some(Duration::from_secs(5))).ok();
                let mut s = rustls::StreamOwned::new(rustls::ServerConnection::new(konfig.clone()).unwrap(), tcp);
                let mut kopf = Vec::new();
                let mut b = [0u8; 1];
                while !kopf.ends_with(b"\r\n\r\n") {
                    match s.read(&mut b) { Ok(1) => kopf.push(b[0]), _ => break }
                }
                if !kopf.ends_with(b"\r\n\r\n") { continue; }
                let antwort = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", kopf.len());
                let _ = s.write_all(antwort.as_bytes()).and_then(|_| s.write_all(&kopf)).and_then(|_| s.flush());
                s.conn.send_close_notify();
                let _ = s.flush();
            }
        });
        (port, h)
    }

    /// HTTPS mit eigener CA (NET_SET_TLS_CA): mit ihr gelingt der Abruf, die
    /// eigene Kopfzeile ersetzt die Vorgabe, und ein GET ohne Rumpf schickt
    /// keine Laenge mit. Ohne sie glaubt der Client dem Zertifikat nicht --
    /// er nimmt dann die oeffentlichen Wurzeln, nicht die Datei.
    #[cfg(feature = "net")]
    #[test]
    fn https_mit_eigener_ca() {
        let ca = std::env::temp_dir().join(format!("dhrt_html_ca_{}.pem", std::process::id()));
        std::fs::write(&ca, TEST_ZERT).unwrap();
        let (port, h) = tls_echo(3);
        let url = format!("https://127.0.0.1:{}/pfad", port);

        let mut a = Anfrage::neu("GET", &url);
        a.ca = Some(ca.to_string_lossy().into_owned());
        let r = http_request(&a).unwrap_or_else(|e| panic!("mit CA: {}", e.msg));
        let kopf = String::from_utf8_lossy(&r.body).to_lowercase();
        assert_eq!(r.status, 200);
        assert!(kopf.starts_with("get /pfad http/1.1\r\n"), "{}", kopf);
        assert!(kopf.contains("user-agent: drachenhauch/"), "{}", kopf);
        assert!(!kopf.contains("content-length"), "GET ohne Rumpf: {}", kopf);

        a.header = vec![("User-Agent".into(), "Mein/1".into())];
        let r = http_request(&a).unwrap_or_else(|e| panic!("eigener user-agent: {}", e.msg));
        let kopf = String::from_utf8_lossy(&r.body).to_lowercase();
        assert_eq!(kopf.matches("user-agent:").count(), 1, "{}", kopf);
        assert!(kopf.contains("user-agent: mein/1\r\n"), "{}", kopf);

        let e = http_request(&Anfrage::neu("GET", &url)).err().expect("ohne CA darf es nicht gelingen");
        assert!(e.msg.starts_with(&url), "{}", e.msg);
        let _ = h.join();
        let _ = std::fs::remove_file(&ca);
    }
}
