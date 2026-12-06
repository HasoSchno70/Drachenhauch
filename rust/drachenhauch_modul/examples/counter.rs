//! Ein ganzes nachladbares Modul: Zaehler als Handles.
//!
//!     cargo build --release --example counter
//!
//! legt `counter.dll` (Windows), `libcounter.so` (Linux) oder
//! `libcounter.dylib` (macOS) nach `target/release/examples/`. Neben ein
//! Programm gelegt (oder in `pakete/counter/`), geht dann:
//!
//! ```basic
//! IMPORT "counter"
//! DIM c AS COUNTER = COUNTER_NEW(10)
//! COUNTER_ADD(c, 5)
//! PRINT COUNTER_GET(c)            ' 15
//! PRINT COUNTER_LABEL$(c, "Stand: ")
//! COUNTER_WATCH(c, zeigen)        ' zeigen(c, stand) nach jedem COUNTER_ADD
//! COUNTER_FREE(c)
//! ```

use std::sync::atomic::{AtomicI64, Ordering};

use drachenhauch_modul::{art, befehl, doku, modul, ruft_code, typ, Bild, Fehler, Funktion, Ruf, Wert};

/// Was hinter einem COUNTER-Handle steht.
struct Zaehler {
    wert: i64,
    /// Schnittstelle 3: eine gehaltene Funktion, die jedes COUNTER_ADD ruft.
    beobachter: Option<Funktion>,
}

// Wer freigegeben wird, laesst seinen Beobachter los -- `frei` der Art
// laeuft im Faden des Programms, aber auch ein anderer Faden duerfte es.
impl Drop for Zaehler {
    fn drop(&mut self) {
        if let Some(f) = self.beobachter.take() { f.loslassen(); }
    }
}

/// Die Stelle der Art in `arten: [...]` unten.
const COUNTER: u32 = 0;

/// Die Nummer des zuletzt angelegten Zaehlers (COUNTER_LAST), -1 = keiner.
static LETZTER: AtomicI64 = AtomicI64::new(-1);

/// Schnittstelle 3: anlegen, die Nummer merken, dasselbe Handle zurueck.
fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let start = r.ganz_oder(0, 0)?;
    let nr = r.handle_anlegen(COUNTER, Box::new(Zaehler { wert: start, beobachter: None }))?;
    LETZTER.store(nr, Ordering::Relaxed);
    r.gib_handle_nr(COUNTER, nr)
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let schritt = r.ganz_oder(1, 1)?;
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    // Ein eigener Fehler: die Laufzeit setzt "COUNTER_ADD: " davor.
    z.wert = z.wert.checked_add(schritt).ok_or_else(|| r.fehler("der Zaehler laeuft ueber"))?;
    let (wert, beobachter, zeiger) = (z.wert, z.beobachter, z as *const Zaehler);
    // Den Beobachter rufen (Schnittstelle 3, COUNTER_ADD steht darum in
    // ruft_code! unten). Vorher `z` loslassen: der Rueckruf darf denselben
    // Zaehler wieder anfassen (COUNTER_GET, sogar COUNTER_FREE).
    if let Some(f) = beobachter {
        let nr = r.handle_suchen(COUNTER, zeiger).unwrap_or(-1);
        r.rufe_gehalten(f, &[Wert::Handle(COUNTER, nr), Wert::Ganz(wert)])?;
    }
    r.gib_ganz(wert);
    Ok(())
}

/// COUNTER_WATCH(counter, fn): fn(counter, stand) nach jedem COUNTER_ADD --
/// die Funktion wird gehalten, ueber das Ende des Befehls hinaus.
fn watch(r: &mut Ruf) -> Result<(), Fehler> {
    let f = r.halte(1)?;
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    if let Some(alt) = z.beobachter.replace(f) { alt.loslassen(); }
    Ok(())
}

/// COUNTER_UNWATCH(counter): den Beobachter loslassen.
fn unwatch(r: &mut Ruf) -> Result<(), Fehler> {
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    if let Some(f) = z.beobachter.take() { f.loslassen(); }
    Ok(())
}

/// COUNTER_PAIR(start): zwei neue Zaehler in einem Befehl, ihre Nummern als
/// Feld (Schnittstelle 3, `handle_anlegen`).
fn pair(r: &mut Ruf) -> Result<(), Fehler> {
    let start = r.ganz(0)?;
    let a = r.handle_anlegen(COUNTER, Box::new(Zaehler { wert: start, beobachter: None }))?;
    let b = r.handle_anlegen(COUNTER, Box::new(Zaehler { wert: start + 1, beobachter: None }))?;
    LETZTER.store(b, Ordering::Relaxed);
    r.gib_feld(typ::INTEGER, &[Wert::Ganz(a), Wert::Ganz(b)])
}

/// COUNTER_LAST(): der zuletzt angelegte Zaehler, als Handle (Schnittstelle 3,
/// `gib_handle_nr`) -- freigegeben ist es der Fehler jedes Handles.
fn last(r: &mut Ruf) -> Result<(), Fehler> {
    match LETZTER.load(Ordering::Relaxed) {
        -1 => Err(r.fehler("es gibt noch keinen Zaehler")),
        nr => r.gib_handle_nr(COUNTER, nr),
    }
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    r.gib_ganz(z.wert);
    Ok(())
}

fn scale(r: &mut Ruf) -> Result<(), Fehler> {
    let faktor = r.zahl(1)?;
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    r.gib_zahl(z.wert as f64 * faktor);
    Ok(())
}

fn label(r: &mut Ruf) -> Result<(), Fehler> {
    let vorn = if r.anzahl() > 1 { r.text(1)? } else { "" };
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    r.gib_text(&format!("{}{}", vorn, z.wert));
    Ok(())
}

fn is_zero(r: &mut Ruf) -> Result<(), Fehler> {
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    r.gib_bool(z.wert == 0);
    Ok(())
}

/// COUNTER_TICKER(count, ms): ein eigener Faden meldet `count` Ereignisse
/// "tick" (Daten 1, 2, ...) im Abstand von `ms` und zuletzt "fertig" --
/// Schnittstelle 2, das Programm holt sie mit MODULE_EVENT_NEXT("counter").
fn ticker(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz(0)?;
    let ms = r.ganz_oder(1, 10)?;
    if n < 0 || ms < 0 { return Err(r.fehler("count und ms duerfen nicht negativ sein")); }
    let melder = r.melder("counter")?;
    std::thread::spawn(move || {
        for i in 1..=n {
            if ms > 0 { std::thread::sleep(std::time::Duration::from_millis(ms as u64)); }
            melder.melden("tick", &i.to_string());
        }
        melder.melden("fertig", &n.to_string());
    });
    Ok(())
}

/// COUNTER_SUM(values): die Summe eines Felds von Zahlen (Schnittstelle 2).
fn sum(r: &mut Ruf) -> Result<(), Fehler> {
    let mut summe = 0.0;
    for w in r.feld(0)? {
        summe += match w {
            Wert::Ganz(n) => n as f64,
            Wert::Zahl(x) => x,
            andere => return Err(r.fehler(&format!("im Feld steht {:?}, erwartet Zahlen", andere))),
        };
    }
    r.gib_zahl(summe);
    Ok(())
}

/// COUNTER_STEPS(counter, count): die naechsten `count` Staende als Feld,
/// ohne den Zaehler zu veraendern.
fn steps(r: &mut Ruf) -> Result<(), Fehler> {
    let n = r.ganz(1)?;
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    let start = z.wert;
    let werte: Vec<Wert> = (1..=n.max(0)).map(|i| Wert::Ganz(start + i)).collect();
    r.gib_feld(typ::INTEGER, &werte)
}

/// COUNTER_INFO(counter): eine MAP mit Stand und Text.
fn info(r: &mut Ruf) -> Result<(), Fehler> {
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    let w = z.wert;
    r.gib_map(typ::STRING, &[
        ("value".into(), Wert::Text(w.to_string())),
        ("even".into(), Wert::Text(if w % 2 == 0 { "yes" } else { "no" }.into())),
    ])
}

/// COUNTER_KEYS$(m): die Schluessel einer MAP mit ihren Werten, "k=v;...".
fn keys(r: &mut Ruf) -> Result<(), Fehler> {
    let t: Vec<String> = r.map(0)?.into_iter().map(|(k, w)| match w {
        Wert::Text(t) => format!("{}={}", k, t),
        Wert::Ganz(n) => format!("{}={}", k, n),
        andere => format!("{}={:?}", k, andere),
    }).collect();
    r.gib_text(&t.join(";"));
    Ok(())
}

/// COUNTER_REVERSE(bytes): die Bytes eines BUFFER rueckwaerts.
fn reverse(r: &mut Ruf) -> Result<(), Fehler> {
    let mut b = r.bytes(0)?.to_vec();
    b.reverse();
    r.gib_bytes(&b)
}

/// COUNTER_APPLY(counter, fn): der Stand wird fn(Stand) -- ein Rueckruf in
/// das Programm (Schnittstelle 2), waehrend der Befehl laeuft.
fn apply(r: &mut Ruf) -> Result<(), Fehler> {
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    let alt = z.wert;
    let neu = match r.rufe(1, &[Wert::Ganz(alt)])? {
        Wert::Ganz(n) => n,
        andere => return Err(r.fehler(&format!("die Funktion liefert {:?}, erwartet INTEGER", andere))),
    };
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    z.wert = neu;
    r.gib_ganz(neu);
    Ok(())
}

/// COUNTER_CALL(fn, x): fn(x) -- ein Rueckruf ohne Handle, nur mit Zahlen.
fn call(r: &mut Ruf) -> Result<(), Fehler> {
    let x = r.ganz(1)?;
    match r.rufe(0, &[Wert::Ganz(x)])? {
        Wert::Ganz(n) => { r.gib_ganz(n); Ok(()) }
        andere => Err(r.fehler(&format!("die Funktion liefert {:?}, erwartet INTEGER", andere))),
    }
}

/// COUNTER_INVERT(image): die Farben eines Bildes umkehren, an Ort und
/// Stelle (Schnittstelle 2e).
fn invert(r: &mut Ruf) -> Result<(), Fehler> {
    let mut b = r.bild(0)?;
    for p in b.rgba.chunks_exact_mut(4) {
        p[0] = 255 - p[0];
        p[1] = 255 - p[1];
        p[2] = 255 - p[2];
    }
    r.bild_setzen(0, &b.rgba)
}

/// COUNTER_GRADIENT(width, height): ein neues Bild, Rot von links nach
/// rechts, Blau von oben nach unten.
fn gradient(r: &mut Ruf) -> Result<(), Fehler> {
    let (w, h) = (r.ganz(0)?, r.ganz(1)?);
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
        return Err(r.fehler(&format!("width und height muessen zwischen 1 und 4096 liegen, nicht {}x{}", w, h)));
    }
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let rot = if w > 1 { (x * 255 / (w - 1)) as u8 } else { 0 };
            let blau = if h > 1 { (y * 255 / (h - 1)) as u8 } else { 0 };
            rgba.extend_from_slice(&[rot, 0, blau, 255]);
        }
    }
    r.gib_bild(&Bild { breite: w as u32, hoehe: h as u32, rgba })
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, COUNTER)?;
    Ok(())
}

// ---- Schnittstelle 4: Befehle der Laufzeit, Werte jeder Art ----

/// COUNTER_RUN(name, args): den eingebauten Befehl `name` mit den Elementen
/// von `args` rufen und sein Ergebnis zurueckgeben -- was ein Programm kann,
/// kann das Modul auch.
fn run(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(0)?.to_string();
    let feld = r.wert(1)?;
    let args = r.elemente(&feld)?;
    let w = r.laufzeit(&name, &args)?;
    r.gib(&w)
}

/// COUNTER_VEC(counter): ein VEC2 (Stand, doppelter Stand) -- gebaut mit dem
/// Befehl VEC2_NEW der Laufzeit.
fn vec(r: &mut Ruf) -> Result<(), Fehler> {
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    let w = z.wert as f64;
    let v = r.laufzeit("VEC2_NEW", &[Wert::Zahl(w), Wert::Zahl(w * 2.0)])?;
    r.gib(&v)
}

/// COUNTER_REPORT(counter): ein Tupel (Stand, gemischtes Feld, MAP mit VEC2).
fn report(r: &mut Ruf) -> Result<(), Fehler> {
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    let w = z.wert;
    let innen = r.feld_bauen(&[Wert::Ganz(w), Wert::Text("drin".into())])?;
    let feld = r.feld_bauen(&[Wert::Ganz(1), Wert::Zahl(2.5), Wert::Text("drei".into()), Wert::Bool(true), innen])?;
    let v = r.laufzeit("VEC2_NEW", &[Wert::Zahl(1.0), Wert::Zahl(2.0)])?;
    let map = r.map_bauen(&[("name".into(), Wert::Text("zaehler".into())), ("pos".into(), v),
                            ("zaehler".into(), Wert::Handle(COUNTER, r.ganz(0)?))])?;
    let t = r.tupel_bauen(&[Wert::Ganz(w), feld, map])?;
    r.gib(&t)
}

/// COUNTER_LEAVES(data): wie viele einfache Werte in einem verschachtelten
/// Feld, Tupel oder einer MAP stecken -- liest Verweise rekursiv.
fn leaves(r: &mut Ruf) -> Result<(), Fehler> {
    fn zaehlen(r: &Ruf, w: &Wert) -> Result<i64, Fehler> {
        match w {
            Wert::Verweis(v) if matches!(v.art(), "ARRAY" | "MAP") || v.art().eq_ignore_ascii_case("tuple") => {
                let mut n = 0;
                for e in r.elemente(w)? { n += zaehlen(r, &e)?; }
                Ok(n)
            }
            _ => Ok(1),
        }
    }
    let w = r.wert(0)?;
    let n = zaehlen(r, &w)?;
    r.gib_ganz(n);
    Ok(())
}

static GEHALTEN: std::sync::Mutex<Option<Funktion>> = std::sync::Mutex::new(None);

/// COUNTER_KEEP(value): einen Wert jeder Art ueber den Befehl hinaus halten.
fn keep(r: &mut Ruf) -> Result<(), Fehler> {
    let w = r.wert(0)?;
    let g = r.halte_wert(&w)?;
    if let Some(alt) = GEHALTEN.lock().unwrap().replace(g) { alt.loslassen(); }
    Ok(())
}

/// COUNTER_TAKE(): den gehaltenen Wert zurueckgeben (NIL, wenn keiner).
fn take(r: &mut Ruf) -> Result<(), Fehler> {
    let w = match GEHALTEN.lock().unwrap().as_ref() {
        Some(g) => r.hole(g)?,
        None => Wert::Nil,
    };
    r.gib(&w)
}

modul!("counter",
    befehle: [
        befehl!("COUNTER_NEW", "COUNTER_NEW(start: INTEGER = 0) AS COUNTER", neu),
        befehl!("COUNTER_ADD", "COUNTER_ADD(counter: COUNTER, step: INTEGER = 1) AS INTEGER", add),
        befehl!("COUNTER_GET", "COUNTER_GET(counter: COUNTER) AS INTEGER", get),
        befehl!("COUNTER_SCALE", "COUNTER_SCALE(counter: COUNTER, factor: FLOAT) AS FLOAT", scale),
        befehl!("COUNTER_LABEL$", "COUNTER_LABEL$(counter: COUNTER, prefix: STRING = \"\") AS STRING", label),
        befehl!("COUNTER_IS_ZERO", "COUNTER_IS_ZERO(counter: COUNTER) AS BOOLEAN", is_zero),
        befehl!("COUNTER_FREE", "COUNTER_FREE(counter: COUNTER)", free),
        befehl!("COUNTER_TICKER", "COUNTER_TICKER(count: INTEGER, ms: INTEGER = 10)", ticker),
        befehl!("COUNTER_SUM", "COUNTER_SUM(values: ARRAY) AS FLOAT", sum),
        befehl!("COUNTER_STEPS", "COUNTER_STEPS(counter: COUNTER, count: INTEGER) AS ARRAY OF INTEGER", steps),
        befehl!("COUNTER_INFO", "COUNTER_INFO(counter: COUNTER) AS MAP", info),
        befehl!("COUNTER_KEYS$", "COUNTER_KEYS$(m: MAP) AS STRING", keys),
        befehl!("COUNTER_REVERSE", "COUNTER_REVERSE(bytes: BUFFER) AS BUFFER", reverse),
        befehl!("COUNTER_APPLY", "COUNTER_APPLY(counter: COUNTER, fn: FUNCREF) AS INTEGER", apply),
        befehl!("COUNTER_CALL", "COUNTER_CALL(fn: FUNCREF, x: INTEGER) AS INTEGER", call),
        befehl!("COUNTER_INVERT", "COUNTER_INVERT(image: IMAGE)", invert),
        befehl!("COUNTER_GRADIENT", "COUNTER_GRADIENT(width: INTEGER, height: INTEGER) AS IMAGE", gradient),
        befehl!("COUNTER_WATCH", "COUNTER_WATCH(counter: COUNTER, fn: FUNCREF)", watch),
        befehl!("COUNTER_UNWATCH", "COUNTER_UNWATCH(counter: COUNTER)", unwatch),
        befehl!("COUNTER_PAIR", "COUNTER_PAIR(start: INTEGER) AS ARRAY OF INTEGER", pair),
        befehl!("COUNTER_LAST", "COUNTER_LAST() AS COUNTER", last),
        befehl!("COUNTER_RUN", "COUNTER_RUN(name: STRING, args: ARRAY)", run),
        befehl!("COUNTER_VEC", "COUNTER_VEC(counter: COUNTER) AS VEC2", vec),
        befehl!("COUNTER_REPORT", "COUNTER_REPORT(counter: COUNTER)", report),
        befehl!("COUNTER_LEAVES", "COUNTER_LEAVES(data) AS INTEGER", leaves),
        befehl!("COUNTER_KEEP", "COUNTER_KEEP(value)", keep),
        befehl!("COUNTER_TAKE", "COUNTER_TAKE()", take),
    ],
    arten: [art!("COUNTER", "COUNTER_FREE", Zaehler)],
    abi: 4);

// Befehle, die eine gehaltene Funktion rufen, ohne einen Parameter AS
// FUNCREF zu haben (Schnittstelle 3) -- sie laufen nie als Maschinencode.
ruft_code!["COUNTER_ADD"];

// Hilfe im Editor (Hover, F1, Vervollstaendigung) und englische Meldungen --
// Schnittstelle 2, freiwillig.
doku!(
    befehle: [
        ("COUNTER_NEW", "ein neuer Zaehler, Startwert start", "a new counter, starting value start"),
        ("COUNTER_ADD", "zaehlt step dazu und liefert den neuen Stand", "adds step and returns the new value"),
        ("COUNTER_GET", "der Stand des Zaehlers", "the value of the counter"),
        ("COUNTER_APPLY", "der Stand wird fn(Stand), ein Rueckruf in das Programm", "the value becomes fn(value), a callback into the program"),
        ("COUNTER_TICKER", "ein Faden meldet count Ereignisse \"tick\" (MODULE_EVENT_NEXT)", "a thread reports count events \"tick\" (MODULE_EVENT_NEXT)"),
        ("COUNTER_WATCH", "ruft fn(counter, Stand) nach jedem COUNTER_ADD", "calls fn(counter, value) after every COUNTER_ADD"),
        ("COUNTER_LAST", "der zuletzt angelegte Zaehler", "the counter created last"),
    ],
    meldungen: [
        ("der Zaehler laeuft ueber", "the counter overflows"),
        ("im Feld steht {}, erwartet Zahlen", "the array holds {}, expected numbers"),
        ("die Funktion liefert {}, erwartet INTEGER", "the function returns {}, expected INTEGER"),
    ]);
