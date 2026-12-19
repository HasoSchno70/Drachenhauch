//! Wie viel Speicher der Grafikkarte alle Programme zusammen belegen. Was
//! Vulkan unter Windows als frei meldet, ist die Zusage an das eigene
//! Programm: laeuft nebenher ein Spiel, sagt es trotzdem "fast alles frei",
//! Windows lagert aus, und das Sprechen kriecht. Der Leistungszaehler (der
//! auch im Task-Manager steht) kennt die Wahrheit.

#[cfg(windows)]
pub fn belegt() -> Option<f64> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Wert { name: *const u16, stand: u32, _luft: u32, zahl: f64 }
    #[link(name = "pdh")]
    extern "system" {
        fn PdhOpenQueryW(quelle: *const u16, daten: usize, aus: *mut *mut c_void) -> u32;
        fn PdhAddEnglishCounterW(q: *mut c_void, weg: *const u16, daten: usize, aus: *mut *mut c_void) -> u32;
        fn PdhCollectQueryData(q: *mut c_void) -> u32;
        fn PdhGetFormattedCounterArrayW(z: *mut c_void, form: u32, bytes: *mut u32, n: *mut u32, aus: *mut Wert) -> u32;
        fn PdhCloseQuery(q: *mut c_void) -> u32;
    }
    const ALS_ZAHL: u32 = 0x200;
    const MEHR: u32 = 0x800007D2;
    let weg: Vec<u16> = r"\GPU Adapter Memory(*)\Dedicated Usage".encode_utf16().chain([0]).collect();
    unsafe {
        let (mut q, mut z) = (std::ptr::null_mut(), std::ptr::null_mut());
        if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 { return None; }
        let mut lesen = || {
            if PdhAddEnglishCounterW(q, weg.as_ptr(), 0, &mut z) != 0 || PdhCollectQueryData(q) != 0 { return None; }
            let (mut bytes, mut n) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(z, ALS_ZAHL, &mut bytes, &mut n, std::ptr::null_mut()) != MEHR { return None; }
            // die Namen stehen hinter den Werten im selben Speicher
            let mut b = vec![0u64; bytes as usize / 8 + 1];
            if PdhGetFormattedCounterArrayW(z, ALS_ZAHL, &mut bytes, &mut n, b.as_mut_ptr() as *mut Wert) != 0 { return None; }
            let werte = std::slice::from_raw_parts(b.as_ptr() as *const Wert, n as usize);
            // Welche Zeile zu welcher Karte gehoert, sagt ggml nicht: die
            // vollste ist die, um die es geht.
            werte.iter().filter(|w| w.stand <= 1).map(|w| w.zahl).reduce(f64::max)
        };
        let aus = lesen();
        PdhCloseQuery(q);
        aus
    }
}

/// Anderswo zaehlt der Treiber die anderen mit.
#[cfg(not(windows))]
pub fn belegt() -> Option<f64> { None }
