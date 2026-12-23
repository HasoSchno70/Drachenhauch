//! Bluetooth Low Energy (BT_*) -- nativer Port von `drachenhauch/modules/bt.py`
//! via `btleplug` (async). Feature `bt`. BT_HANDLE = INTEGER-Index in einer
//! VM-Vec. Async wird ueber eine globale tokio-Runtime synchron getrieben
//! (jeder Aufruf blockiert bis zur Antwort). Bytes <-> STRING via latin-1.
#![cfg(feature = "bt")]

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use btleplug::api::{Central, CharPropFlags, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Manager, Peripheral};
use tokio::runtime::Runtime;

struct BtGlobal {
    rt: Runtime,
    adapter: Adapter,
}

fn bt() -> Result<&'static BtGlobal, String> {
    static G: OnceLock<BtGlobal> = OnceLock::new();
    if let Some(g) = G.get() {
        return Ok(g);
    }
    let rt = Runtime::new().map_err(|e| format!("BT: Runtime: {}", e))?;
    let adapter = rt.block_on(async {
        let mgr = Manager::new().await.map_err(|e| format!("BT: Manager: {}", e))?;
        let mut adapters = mgr.adapters().await.map_err(|e| format!("BT: adapters: {}", e))?;
        if adapters.is_empty() {
            return Err("BT: kein Bluetooth-Adapter gefunden".to_string());
        }
        Ok::<Adapter, String>(adapters.remove(0))
    })?;
    let _ = G.set(BtGlobal { rt, adapter });
    G.get().ok_or_else(|| "BT: Init".into())
}

// Letzte Scan-Ergebnisse (Adresse -> Peripheral) fuer BT_CONNECT.
fn seen() -> &'static Mutex<HashMap<String, Peripheral>> {
    static S: OnceLock<Mutex<HashMap<String, Peripheral>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

fn char_props(f: CharPropFlags) -> String {
    let mut v = Vec::new();
    if f.contains(CharPropFlags::BROADCAST) { v.push("broadcast"); }
    if f.contains(CharPropFlags::READ) { v.push("read"); }
    if f.contains(CharPropFlags::WRITE_WITHOUT_RESPONSE) { v.push("write-without-response"); }
    if f.contains(CharPropFlags::WRITE) { v.push("write"); }
    if f.contains(CharPropFlags::NOTIFY) { v.push("notify"); }
    if f.contains(CharPropFlags::INDICATE) { v.push("indicate"); }
    if f.contains(CharPropFlags::AUTHENTICATED_SIGNED_WRITES) { v.push("authenticated-signed-writes"); }
    if f.contains(CharPropFlags::EXTENDED_PROPERTIES) { v.push("extended-properties"); }
    v.join(",")
}

/// Zeitlimit fuer alle BLE-Calls ausser BT_SCAN (das hat sein eigenes,
/// User-gesteuertes Timeout). Ohne das blockiert z.B. BT_CONNECT/BT_READ auf
/// ein Geraet, das ausser Reichweite ist oder nicht antwortet, den kompletten
/// Game-Loop-Thread unbegrenzt -- kein Fenster-Close, kein Recovery.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// Treibt `fut` mit `CALL_TIMEOUT` an und flacht `Result<Result<T, E>, Elapsed>`
/// zu `Result<T, String>` ab -- Timeout wird zu einer normalen, fangbaren
/// DHRuntimeError statt eines unbegrenzten Hangs.
async fn with_timeout<T, E: std::fmt::Display>(
    fut: impl std::future::Future<Output = Result<T, E>>,
    fn_: &str,
) -> Result<T, String> {
    match tokio::time::timeout(CALL_TIMEOUT, fut).await {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => Err(format!("{}: {}", fn_, e)),
        Err(_) => Err(format!("{}: Zeitueberschreitung nach {}s (Geraet nicht erreichbar?)", fn_, CALL_TIMEOUT.as_secs())),
    }
}

async fn find_char(p: &Peripheral, uuid: &str) -> Option<Characteristic> {
    let _ = with_timeout(p.discover_services(), "BT").await;
    p.characteristics().into_iter().find(|c| c.uuid.to_string().eq_ignore_ascii_case(uuid))
}

/// Obergrenze fuer BT_SCAN(timeout_s) -- verhindert absurde/versehentliche
/// Werte (z.B. aus einer Rechenkette wie POW(10,1000)) von vornherein.
const MAX_SCAN_SECS: f64 = 300.0;

pub fn scan(timeout_s: f64) -> Result<String, String> {
    // `timeout_s < 0.0` allein reicht NICHT: NaN- und Infinity-Vergleiche
    // sind nie `true`, wuerden also durchrutschen und
    // `Duration::from_secs_f64` (unten) zum Panic bringen -- ein Panic in
    // einem Builtin-Call ist NICHT durch TRY/CATCH fangbar (kein
    // catch_unwind auf diesem Aufrufpfad) und reisst den ganzen Prozess mit.
    if !timeout_s.is_finite() || timeout_s < 0.0 || timeout_s > MAX_SCAN_SECS {
        return Err(format!("BT_SCAN: Timeout muss eine endliche Zahl zwischen 0 und {} sein", MAX_SCAN_SECS));
    }
    let g = bt()?;
    g.rt.block_on(async {
        g.adapter.start_scan(ScanFilter::default()).await.map_err(|e| format!("BT_SCAN: {}", e))?;
        tokio::time::sleep(Duration::from_secs_f64(timeout_s)).await;
        // Review-Fund: kein Pfad rief je stop_scan() -- der Adapter blieb nach
        // JEDEM BT_SCAN dauerhaft in aktiver Discovery (Batterie-/Funk-
        // Verbrauch, und auf Windows/BlueZ kann eine laufende Discovery
        // nachfolgende GATT-Connects messbar verlangsamen/blockieren --
        // gerade BT_CONNECT direkt nach BT_SCAN ist die dokumentierte
        // Nutzung). peripherals() zuerst abfragen (nutzt die bisherigen
        // Scan-Ergebnisse), dann Scan sauber stoppen, unabhaengig vom
        // Ausgang.
        let peris_res = g.adapter.peripherals().await.map_err(|e| format!("BT_SCAN: {}", e));
        let _ = g.adapter.stop_scan().await;
        let peris = peris_res?;
        let mut rows = Vec::new();
        // Review-Fund: `.unwrap()` auf einem vergifteten Mutex (nach einem
        // Panic waehrend ein anderer Thread den Lock hielt) haette JEDEN
        // weiteren BT_SCAN/BT_CONNECT-Aufruf fuer den Rest des Prozesses
        // panicen lassen statt eines fangbaren Fehlers.
        let mut map = seen().lock().map_err(|_| "BT_SCAN: seen()-Lock vergiftet".to_string())?;
        for p in peris {
            let addr = p.address().to_string();
            let props = p.properties().await.ok().flatten();
            let (name, rssi) = match props {
                Some(pr) => (pr.local_name.unwrap_or_default(), pr.rssi.unwrap_or(0)),
                None => (String::new(), 0),
            };
            map.insert(addr.clone(), p.clone());
            rows.push(format!("{}|{}|{}", addr, if name.is_empty() { "?".to_string() } else { name }, rssi));
        }
        Ok(rows.join("\n"))
    })
}

/// Eine Meldung (notify oder indicate): welches Merkmal, welcher Wert.
#[derive(Clone, Debug, PartialEq)]
pub struct Meldung {
    pub uuid: String,
    pub daten: Vec<u8>,
}

/// Wie viele ungelesene Meldungen hoechstens warten; dann faellt die aelteste.
/// Ein Sensor meldet auch, waehrend das Programm gerade etwas anderes tut.
const MAX_MELDUNGEN: usize = 1024;

/// Die wartenden Meldungen einer Verbindung und die, die BT_NEXT zuletzt
/// geholt hat.
#[derive(Default)]
pub struct Eingang {
    wartend: VecDeque<Meldung>,
    aktuell: Option<Meldung>,
}

impl Eingang {
    fn dazu(&mut self, m: Meldung) {
        if self.wartend.len() >= MAX_MELDUNGEN { self.wartend.pop_front(); }
        self.wartend.push_back(m);
    }
    pub fn naechste(&mut self) -> bool {
        self.aktuell = self.wartend.pop_front();
        self.aktuell.is_some()
    }
    pub fn anzahl(&self) -> usize { self.wartend.len() }
    pub fn uuid(&self) -> String { self.aktuell.as_ref().map(|m| m.uuid.clone()).unwrap_or_default() }
    pub fn daten(&self) -> Vec<u8> { self.aktuell.as_ref().map(|m| m.daten.clone()).unwrap_or_default() }
}

/// Was hinter einem BT_HANDLE steht: das Geraet, seine Meldungen und die
/// Aufgabe, die sie einsammelt (ab dem ersten BT_SUBSCRIBE).
pub struct Verbindung {
    pub geraet: Peripheral,
    eingang: Arc<Mutex<Eingang>>,
    sammler: Option<tokio::task::JoinHandle<()>>,
}

impl Verbindung {
    pub fn eingang(&self) -> MutexGuard<'_, Eingang> {
        self.eingang.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Verbindung {
    fn drop(&mut self) {
        if let Some(s) = self.sammler.take() { s.abort(); }
    }
}

/// Die Meldungen eines Merkmals bestellen. Gesammelt wird im Hintergrund.
pub fn subscribe(v: &mut Verbindung, char_uuid: &str) -> Result<(), String> {
    let g = bt()?;
    let p = v.geraet.clone();
    let ch = g.rt.block_on(async {
        find_char(&p, char_uuid).await.ok_or_else(|| format!("BT_SUBSCRIBE: Characteristic '{}' nicht gefunden", char_uuid))
    })?;
    if !ch.properties.intersects(CharPropFlags::NOTIFY | CharPropFlags::INDICATE) {
        return Err(format!("BT_SUBSCRIBE: Characteristic '{}' meldet nichts von sich aus (weder notify noch indicate)", char_uuid));
    }
    // Der Sammler steht VOR der Bestellung -- sonst ginge die erste Meldung
    // verloren, die manches Geraet sofort schickt.
    if v.sammler.as_ref().is_none_or(|s| s.is_finished()) {
        use futures::StreamExt;
        let mut strom = g.rt.block_on(with_timeout(p.notifications(), "BT_SUBSCRIBE"))?;
        let eingang = v.eingang.clone();
        v.sammler = Some(g.rt.spawn(async move {
            while let Some(m) = strom.next().await {
                eingang.lock().unwrap_or_else(|e| e.into_inner()).dazu(Meldung { uuid: m.uuid.to_string(), daten: m.value });
                crate::leerlauf::wecken();
            }
        }));
    }
    g.rt.block_on(with_timeout(p.subscribe(&ch), "BT_SUBSCRIBE"))
}

/// Abbestellen. Was schon wartet, bleibt abholbar.
pub fn unsubscribe(p: &Peripheral, char_uuid: &str) -> Result<(), String> {
    let g = bt()?;
    g.rt.block_on(async {
        let ch = find_char(p, char_uuid).await
            .ok_or_else(|| format!("BT_UNSUBSCRIBE: Characteristic '{}' nicht gefunden", char_uuid))?;
        with_timeout(p.unsubscribe(&ch), "BT_UNSUBSCRIBE").await
    })
}

pub fn connect(addr: &str) -> Result<Verbindung, String> {
    let g = bt()?;
    let p = seen().lock().map_err(|_| "BT_CONNECT: seen()-Lock vergiftet".to_string())?
        .get(addr).cloned()
        .ok_or_else(|| format!("BT_CONNECT: '{}' nicht gefunden - erst BT_SCAN aufrufen", addr))?;
    g.rt.block_on(async {
        with_timeout(p.connect(), "BT_CONNECT").await?;
        let connected = tokio::time::timeout(CALL_TIMEOUT, p.is_connected()).await
            .ok().and_then(|r| r.ok()).unwrap_or(false);
        if !connected {
            // Review-Fund: der Connect-Versuch kann teilweise durchgekommen
            // sein (OS-Link steht, GATT-Handshake aber nicht abgeschlossen)
            // -- ohne diesen Disconnect blieb das dem DH-Programm verborgen,
            // weil bei einem Err niemals ein Handle zurueckgegeben wird und
            // es damit auch keine Moeglichkeit gibt, BT_DISCONNECT selbst
            // aufzurufen. Best-effort aufraeumen, bevor der Fehler propagiert.
            let _ = tokio::time::timeout(CALL_TIMEOUT, p.disconnect()).await;
            return Err(format!("BT_CONNECT: Konnte {} nicht verbinden", addr));
        }
        Ok::<(), String>(())
    })?;
    Ok(Verbindung { geraet: p, eingang: Arc::default(), sammler: None })
}

pub fn disconnect(p: &Peripheral) -> Result<(), String> {
    let g = bt()?;
    g.rt.block_on(async {
        let connected = tokio::time::timeout(CALL_TIMEOUT, p.is_connected()).await
            .ok().and_then(|r| r.ok()).unwrap_or(false);
        if connected {
            let _ = tokio::time::timeout(CALL_TIMEOUT, p.disconnect()).await;
        }
    });
    Ok(())
}

pub fn is_connected(p: &Peripheral) -> bool {
    match bt() {
        Ok(g) => g.rt.block_on(async {
            tokio::time::timeout(CALL_TIMEOUT, p.is_connected()).await.ok().and_then(|r| r.ok())
        }).unwrap_or(false),
        Err(_) => false,
    }
}

pub fn services(p: &Peripheral) -> Result<String, String> {
    let g = bt()?;
    g.rt.block_on(async {
        with_timeout(p.discover_services(), "BT_SERVICES").await?;
        Ok(p.services().iter().map(|s| s.uuid.to_string()).collect::<Vec<_>>().join("\n"))
    })
}

pub fn characteristics(p: &Peripheral, svc: &str) -> Result<String, String> {
    let g = bt()?;
    g.rt.block_on(async {
        with_timeout(p.discover_services(), "BT_CHARACTERISTICS").await?;
        let mut out = Vec::new();
        for s in p.services() {
            if !s.uuid.to_string().eq_ignore_ascii_case(svc) {
                continue;
            }
            for c in s.characteristics {
                out.push(format!("{}|{}", c.uuid, char_props(c.properties)));
            }
        }
        Ok(out.join("\n"))
    })
}

pub fn read(p: &Peripheral, char_uuid: &str) -> Result<String, String> {
    let g = bt()?;
    g.rt.block_on(async {
        let ch = find_char(p, char_uuid).await
            .ok_or_else(|| format!("BT_READ: Characteristic '{}' nicht gefunden", char_uuid))?;
        let data = with_timeout(p.read(&ch), "BT_READ").await?;
        crate::kodierung::utf8_oder_fehler(&data, "BT_READ", "BT_READ_BYTES")
    })
}

/// Bytes, wie sie sind (BT_READ_BYTES / BT_WRITE_BYTES, BUFFER).
pub fn read_bytes(p: &Peripheral, char_uuid: &str) -> Result<Vec<u8>, String> {
    let g = bt()?;
    g.rt.block_on(async {
        let ch = find_char(p, char_uuid).await
            .ok_or_else(|| format!("BT_READ_BYTES: Characteristic '{}' nicht gefunden", char_uuid))?;
        with_timeout(p.read(&ch), "BT_READ_BYTES").await
    })
}
pub fn write_bytes(p: &Peripheral, char_uuid: &str, bytes: &[u8]) -> Result<(), String> {
    schreiben(p, char_uuid, bytes, "BT_WRITE_BYTES")
}

pub fn write(p: &Peripheral, char_uuid: &str, payload: &str) -> Result<(), String> {
    // UTF-8 wie ueberall (Regel 13; bis 2026.54 latin-1).
    schreiben(p, char_uuid, payload.as_bytes(), "BT_WRITE")
}

fn schreiben(p: &Peripheral, char_uuid: &str, bytes: &[u8], fn_: &str) -> Result<(), String> {
    let g = bt()?;
    g.rt.block_on(async {
        let ch = find_char(p, char_uuid).await
            .ok_or_else(|| format!("{}: Characteristic '{}' nicht gefunden", fn_, char_uuid))?;
        let wt = if ch.properties.contains(CharPropFlags::WRITE) {
            WriteType::WithResponse
        } else {
            WriteType::WithoutResponse
        };
        with_timeout(p.write(&ch, bytes, wt), fn_).await
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(n: usize) -> Meldung { Meldung { uuid: "2a37".into(), daten: vec![n as u8, (n >> 8) as u8] } }

    #[test]
    fn meldungen_kommen_der_reihe_nach() {
        let mut e = Eingang::default();
        assert!(!e.naechste());
        assert_eq!((e.uuid(), e.daten()), (String::new(), vec![]));
        e.dazu(m(1));
        e.dazu(m(2));
        assert_eq!(e.anzahl(), 2);
        assert!(e.naechste());
        assert_eq!((e.uuid(), e.daten()), ("2a37".to_string(), vec![1, 0]));
        assert!(e.naechste());
        assert_eq!(e.daten(), vec![2, 0]);
        // leer: auch die alte Meldung ist weg, sonst laese ein Programm sie doppelt
        assert!(!e.naechste());
        assert_eq!(e.daten(), Vec::<u8>::new());
    }

    #[test]
    fn zu_viele_meldungen_verdraengen_die_aeltesten() {
        let mut e = Eingang::default();
        for i in 0..MAX_MELDUNGEN + 3 { e.dazu(m(i)); }
        assert_eq!(e.anzahl(), MAX_MELDUNGEN);
        assert!(e.naechste());
        assert_eq!(e.daten(), vec![3, 0]);
    }
}
