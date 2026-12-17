//! Eine Dateiwahl abbrechen, ohne dass GTK abstuerzt.
//!
//! GtkFileDialog nimmt unter Linux das Desktop-Portal (ausser mit
//! `GDK_DEBUG=no-portals`), auch ohne Sandbox. Wird die Wahl abgebrochen,
//! bevor GTK ihr Elternfenster fuer das Portal exportiert hat, stuerzt GTK
//! ab: `gtk_file_chooser_native_portal_hide` leert `mode_data`, und
//! `window_handle_exported` liest es danach ohne Pruefung (4.14 bis heute).
//! Kommt der Abbruch, nachdem der Aufruf ans Portal hinaus ist, aber vor
//! dessen Antwort, meldet GTK zwei CRITICAL (die Verbindung ist schon
//! geleert).
//!
//! Darum hoert das Modul auf dem Session-Bus mit -- derselben Verbindung,
//! die GTK nimmt -- und bricht eine Wahl erst ab, wenn ihr Aufruf
//! beantwortet ist; bis dahin wartet der Abbruch. Ohne Portal (Windows,
//! macOS, `GDK_DEBUG=no-portals`, kein Bus, zu altes Portal) zeigt GTK
//! sofort einen eigenen Dialog, und der Abbruch gilt gleich.
use super::*;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Die Aufrufe an `org.freedesktop.portal.FileChooser` (Nummer der
/// Nachricht) in der Reihenfolge, in der sie hinausgingen (der Filter im
/// Faden von GDBus), und die, deren Antwort GTK verarbeitet hat: die
/// Antwort ist dann freigegeben. Dass sie da ist, genuegt nicht -- den
/// Rueckruf von GTK ruft erst der Hauptfaden.
static GESENDET: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static BEANTWORTET: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Ist der Aufruf hinaus, aber unbeantwortet, wird nach dieser Zeit
/// trotzdem abgebrochen (dann hoechstens CRITICAL, kein Absturz). Ist er
/// noch nicht einmal hinaus, wartet der Abbruch laenger.
const GESENDET_FRIST: Duration = Duration::from_secs(3);
const LETZTE_FRIST: Duration = Duration::from_secs(10);
/// Kann das Portal keine Dateiwahl (Antwort: Fehler), zeigt GTK seinen
/// eigenen Dialog; der liest beim Erscheinen seinen Ordner, und wird er
/// vorher verborgen, meldet GTK CRITICAL (gtk_box_remove). So lange wartet
/// der Abbruch dann noch.
const ERSATZ_FRIST: Duration = Duration::from_millis(300);

/// Eine Dateiwahl ueber das Portal: ihr Aufruf ist der `nr`-te, und seit
/// wann sie abgebrochen werden soll.
struct Portalwahl { nr: usize, abbruch: Option<Instant>, verarbeitet: Option<Instant> }

thread_local! {
    /// Lauscht das Modul auf dem Bus? `None` = noch nicht versucht.
    static BUS: Cell<Option<bool>> = const { Cell::new(None) };
    /// Die wievielte Dateiwahl ueber das Portal als naechste startet.
    static NAECHSTE: Cell<usize> = const { Cell::new(0) };
    /// Die Dateiwahlen ueber das Portal nach ihrem GCancellable.
    static WAHLEN: RefCell<HashMap<usize, Portalwahl>> = RefCell::new(HashMap::new());
    /// Laeuft der Zeitgeber, der wartende Abbrueche nachholt?
    static UHR: Cell<bool> = const { Cell::new(false) };
}

fn sperren<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Mithoeren: welcher Aufruf ans Portal ging hinaus, welcher ist beantwortet.
/// Laeuft im Faden von GDBus und gibt die Nachricht unveraendert weiter.
unsafe extern "C" fn filter(_verbindung: P, nachricht: P, eingehend: GBool, _d: P) -> P {
    let Some(g) = GTK.get() else { return nachricht };
    let (Some(art), Some(schnitt), Some(nummer), Some(antwort_auf)) = (g.g_dbus_message_get_message_type,
        g.g_dbus_message_get_interface, g.g_dbus_message_get_serial, g.g_dbus_message_get_reply_serial)
    else { return nachricht };
    match (art(nachricht), eingehend != 0) {
        // ein Methodenaufruf, der hinausgeht
        (1, false) => {
            let s = schnitt(nachricht);
            if !s.is_null() && std::ffi::CStr::from_ptr(s) == c"org.freedesktop.portal.FileChooser" {
                sperren(&GESENDET).push(nummer(nachricht));
            }
        }
        // eine Antwort oder ein Fehler, der hereinkommt
        (2 | 3, true) => {
            let r = antwort_auf(nachricht);
            if sperren(&GESENDET).contains(&r) {
                // Die Nachricht nimmt GTK; ist sie freigegeben, hat GTK sie verarbeitet.
                (g.g_object_weak_ref)(nachricht, verarbeitet as *const () as P, r as usize as P);
            }
        }
        _ => {}
    }
    nachricht
}

/// Die Antwort auf den Aufruf `nr` ist freigegeben (in welchem Faden auch immer).
unsafe extern "C" fn verarbeitet(nr: P, _war: P) {
    sperren(&BEANTWORTET).push(nr as usize as u32);
}

/// Den Filter auf den Session-Bus setzen (einmal). Nur unter Linux und den
/// anderen Unix-Systemen ausser macOS gibt es dort ein Portal; anderswo
/// koennte schon die Frage nach dem Bus einen Bus starten wollen.
unsafe fn bus_bereit(g: &Gtk) -> bool {
    if !cfg!(all(unix, not(target_os = "macos"))) { return false; }
    if let Some(b) = BUS.with(Cell::get) { return b; }
    let ok = (|| {
        let (Some(holen), Some(setzen)) = (g.g_bus_get_sync, g.g_dbus_connection_add_filter) else { return false };
        if g.g_dbus_message_get_reply_serial.is_none() { return false; }
        let mut fehler: P = std::ptr::null_mut();
        // G_BUS_TYPE_SESSION (2; 1 waere der Systembus); die Verbindung
        // bleibt (GTK bekommt dieselbe).
        let v = holen(2, std::ptr::null_mut(), &mut fehler);
        if !fehler.is_null() { (g.g_error_free)(fehler) }
        if v.is_null() { return false; }
        setzen(v, filter as *const () as P, std::ptr::null_mut(), std::ptr::null_mut());
        true
    })();
    BUS.with(|b| b.set(Some(ok)));
    ok
}

/// Wie viele Dateidialoge von GTK selbst zu sehen sind (der Weg ohne Portal).
unsafe fn eigene_dialoge(g: &Gtk) -> usize {
    let liste = (g.gtk_window_get_toplevels)();
    let mut n = 0;
    for i in 0..(g.g_list_model_get_n_items)(liste) {
        let w = (g.g_list_model_get_item)(liste, i);
        if w.is_null() { continue; }
        // GTK legt den Dialog auch auf dem Weg ueber das Portal an (als
        // Reserve), zeigt ihn dort aber nicht.
        if typname(g, typ_von(w)) == "GtkFileChooserDialog" && (g.gtk_widget_get_visible)(w) != 0 { n += 1; }
        (g.g_object_unref)(w);
    }
    n
}

/// Vor dem Start einer Dateiwahl: der Filter muss stehen, bevor ihr Aufruf
/// hinausgeht (er kann schon im Start selbst hinausgehen). Liefert, wie
/// viele eigene Dialoge GTK schon zeigt.
pub(crate) unsafe fn vor_start(g: &Gtk) -> Option<usize> {
    if !bus_bereit(g) { return None; }
    Some(eigene_dialoge(g))
}

/// Nach dem Start: zeigt GTK einen eigenen Dialog mehr, geht diese Wahl
/// nicht ueber das Portal. Sonst wird sie die naechste Wahl ueber das Portal.
pub(crate) unsafe fn nach_start(g: &Gtk, abbruch: P, vorher: Option<usize>) {
    let Some(vorher) = vorher else { return };
    if eigene_dialoge(g) > vorher { return; }
    let nr = NAECHSTE.with(|n| { let v = n.get(); n.set(v + 1); v });
    WAHLEN.with(|w| w.borrow_mut().insert(abbruch as usize, Portalwahl { nr, abbruch: None, verarbeitet: None }));
}

/// Die Wahl hat geantwortet (oder ist abgebrochen): vergessen.
pub(crate) fn fertig(abbruch: P) {
    WAHLEN.with(|w| w.borrow_mut().remove(&(abbruch as usize)));
}

/// Darf diese Wahl jetzt abgebrochen werden?
unsafe fn darf(g: &Gtk, w: &mut Portalwahl, jetzt: Instant) -> bool {
    let gesendet = sperren(&GESENDET).get(w.nr).copied();
    let seit = w.abbruch.map_or(Duration::ZERO, |a| jetzt.duration_since(a));
    let Some(s) = gesendet else { return seit >= LETZTE_FRIST };
    if !sperren(&BEANTWORTET).contains(&s) { return seit >= GESENDET_FRIST; }
    let v = *w.verarbeitet.get_or_insert(jetzt);
    eigene_dialoge(g) == 0 || jetzt.duration_since(v) >= ERSATZ_FRIST
}

/// Einen Dialog abbrechen (wie ESC). Eine Dateiwahl ueber das Portal, deren
/// Aufruf noch nicht beantwortet ist, wird erst dann abgebrochen.
pub(crate) unsafe fn abbrechen(g: &Gtk, abbruch: P) {
    let jetzt = Instant::now();
    let warten = WAHLEN.with(|w| {
        let mut w = w.borrow_mut();
        let Some(wahl) = w.get_mut(&(abbruch as usize)) else { return false };
        if wahl.abbruch.is_none() { wahl.abbruch = Some(jetzt); }
        !darf(g, wahl, jetzt)
    });
    if !warten {
        fertig(abbruch);
        (g.g_cancellable_cancel)(abbruch);
        return;
    }
    if !UHR.with(|u| u.replace(true)) {
        (g.g_timeout_add)(15, nachholen as *const () as P, std::ptr::null_mut());
    }
}

/// Die wartenden Abbrueche, die jetzt duerfen, nachholen.
unsafe extern "C" fn nachholen(_d: P) -> GBool {
    let Some(g) = GTK.get() else { return 0 };
    let jetzt = Instant::now();
    let (faellig, bleiben) = WAHLEN.with(|w| {
        let mut w = w.borrow_mut();
        let (mut faellig, mut bleiben) = (Vec::new(), false);
        for (c, x) in w.iter_mut().filter(|(_, x)| x.abbruch.is_some()) {
            if darf(g, x, jetzt) { faellig.push(*c) } else { bleiben = true }
        }
        (faellig, bleiben)
    });
    for c in faellig {
        fertig(c as P);
        (g.g_cancellable_cancel)(c as P);
    }
    if !bleiben { UHR.with(|u| u.set(false)); }
    bleiben as GBool
}
