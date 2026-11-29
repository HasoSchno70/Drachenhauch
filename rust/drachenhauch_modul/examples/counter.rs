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
//! COUNTER_FREE(c)
//! ```

use drachenhauch_modul::{art, befehl, modul, Fehler, Ruf};

/// Was hinter einem COUNTER-Handle steht.
struct Zaehler {
    wert: i64,
}

/// Die Stelle der Art in `arten: [...]` unten.
const COUNTER: u32 = 0;

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let start = r.ganz_oder(0, 0)?;
    r.gib_handle(COUNTER, Box::new(Zaehler { wert: start }));
    Ok(())
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let schritt = r.ganz_oder(1, 1)?;
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    // Ein eigener Fehler: die Laufzeit setzt "COUNTER_ADD: " davor.
    z.wert = z.wert.checked_add(schritt).ok_or_else(|| r.fehler("der Zaehler laeuft ueber"))?;
    r.gib_ganz(z.wert);
    Ok(())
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

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, COUNTER)?;
    Ok(())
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
    ],
    arten: [art!("COUNTER", "COUNTER_FREE", Zaehler)]);
