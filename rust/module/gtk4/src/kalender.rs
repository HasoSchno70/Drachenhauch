//! Der Kalender (`GTK4_CALENDAR`), wie im Modul gtk: ein Tag als
//! "JJJJ-MM-TT", hervorgehobene Tage. GTK 4 haelt den Tag als `GDateTime`
//! und setzt ihn in einem Zug -- einen Zwischenschritt ohne Tag (Modul gtk:
//! "2024-02" beim Monatswechsel) gibt es hier nicht.
//!
//! Ein Signal "month-changed" hat GTK 4 nicht mehr: das Modul meldet es,
//! wenn sich Monat oder Jahr aendern ("notify::month", "notify::year"),
//! einmal je Wechsel.

use super::*;
use std::rc::Rc;

/// Ein Datum "JJJJ-MM-TT", das es gibt: (Jahr, Monat 1..12, Tag).
pub(crate) fn datum_lesen(t: &str) -> Option<(u32, u32, u32)> {
    let teile: Vec<&str> = t.trim().split('-').collect();
    if teile.len() != 3 || teile[0].len() != 4 || teile[1].len() != 2 || teile[2].len() != 2 { return None; }
    if !teile.iter().all(|x| x.bytes().all(|b| b.is_ascii_digit())) { return None; }
    let (j, m, d) = (teile[0].parse().ok()?, teile[1].parse().ok()?, teile[2].parse().ok()?);
    (j >= 1 && (1..=12).contains(&m) && d >= 1 && d <= tage_im_monat(j, m)).then_some((j, m, d))
}

pub(crate) fn tage_im_monat(j: u32, m: u32) -> u32 {
    match m {
        2 if (j % 4 == 0 && j % 100 != 0) || j % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub(crate) unsafe fn ist_kalender(g: &Gtk, p: P) -> bool { ist(g, p, (g.gtk_calendar_get_type)()) }

pub(crate) fn setzen(r: &Ruf, g: &Gtk, p: P, t: &str) -> Result<(), Fehler> {
    let Some((j, m, d)) = datum_lesen(t) else { return Err(r.fehler(&format!("'{}' ist kein Datum (JJJJ-MM-TT)", t))) };
    unsafe {
        let tag = (g.g_date_time_new_local)(j as c_int, m as c_int, d as c_int, 0, 0, 0.0);
        if tag.is_null() { return Err(r.fehler(&format!("'{}' ist kein Datum (JJJJ-MM-TT)", t))); }
        let vorher = self::tag(g, p).2;
        (g.gtk_calendar_select_day)(p, tag);
        (g.g_date_time_unref)(tag);
        // GTK 4 meldet "day-selected" nur, wenn sich die Zahl des Tages
        // aendert; GTK 3 (und das Modul gtk) bei jedem gesetzten Tag.
        if vorher == d as c_int { (g.g_signal_emit_by_name)(p, c"day-selected".as_ptr()); }
    }
    Ok(())
}

/// (Jahr, Monat 1..12, Tag)
unsafe fn tag(g: &Gtk, p: P) -> (c_int, c_int, c_int) {
    let t = (g.gtk_calendar_get_date)(p);
    if t.is_null() { return (0, 0, 0); }
    let d = ((g.g_date_time_get_year)(t), (g.g_date_time_get_month)(t), (g.g_date_time_get_day_of_month)(t));
    (g.g_date_time_unref)(t);
    d
}

pub(crate) fn lesen(g: &Gtk, p: P) -> String {
    let (j, m, d) = unsafe { tag(g, p) };
    format!("{:04}-{:02}-{:02}", j, m, d)
}

pub(crate) fn calendar(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let datum = if r.anzahl() > 0 { r.text(0)? } else { "" };
    if !datum.is_empty() && datum_lesen(datum).is_none() {
        return Err(r.fehler(&format!("'{}' ist kein Datum (JJJJ-MM-TT)", datum)));
    }
    let p = unsafe { (g.gtk_calendar_new)() };
    if !p.is_null() && !datum.is_empty() { setzen(r, g, p, datum)?; }
    neues(r, g, p)
}

fn kalender_mit_tag(r: &Ruf) -> Result<(P, c_uint), Fehler> {
    let g = gtk(r)?;
    let tag = r.ganz(1)?;
    let (p, art) = widget(r, 0)?;
    if !unsafe { ist_kalender(g, p) } { return Err(falsche_art(r, art, "ist kein Kalender (GTK4_CALENDAR)")); }
    if !(0..=31).contains(&tag) { return Err(r.fehler(&format!("day muss zwischen 0 und 31 liegen, nicht {}", tag))); }
    Ok((p, tag as c_uint))
}

pub(crate) fn mark(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let an = if r.anzahl() > 2 { r.schalter(2)? } else { true };
    let (p, tag) = kalender_mit_tag(r)?;
    unsafe {
        match (tag, an) {
            (0, false) => (g.gtk_calendar_clear_marks)(p),
            (0, true) => for d in 1..=31 { (g.gtk_calendar_mark_day)(p, d) },
            (d, true) => (g.gtk_calendar_mark_day)(p, d),
            (d, false) => (g.gtk_calendar_unmark_day)(p, d),
        }
    }
    Ok(())
}

pub(crate) fn is_marked(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, tag) = kalender_mit_tag(r)?;
    r.gib_bool(tag > 0 && unsafe { (g.gtk_calendar_get_day_is_marked)(p, tag) } != 0);
    Ok(())
}

// ------------------------------------------------------------ "month-changed"

/// Eine Verbindung an "month-changed": sie haengt an zwei Signalen und
/// merkt sich den zuletzt gemeldeten Monat.
struct Monat { v: Verbindung, zuletzt: Cell<(c_int, c_int)> }

unsafe extern "C" fn monat_frei(d: P, _c: P) {
    if !d.is_null() { drop(Box::from_raw(d as *mut Rc<Monat>)) }
}

unsafe extern "C" fn monat_kam(kal: P, _spez: P, d: P) {
    let Some(g) = GTK.get() else { return };
    let m = &*(d as *const Rc<Monat>);
    let (j, mo, _) = tag(g, kal);
    if m.zuletzt.replace((j, mo)) == (j, mo) { return; }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(&m.v)));
}

/// `GTK4_CONNECT(kalender, "month-changed", ziel)`
pub(crate) unsafe fn monat_verbinden(g: &Gtk, p: P, ziel: Ziel) {
    let (j, mo, _) = tag(g, p);
    let m = Rc::new(Monat { v: Verbindung { signal: "month-changed".into(), ziel, objekt: p }, zuletzt: Cell::new((j, mo)) });
    for s in [c"notify::month", c"notify::year"] {
        let d = Box::into_raw(Box::new(m.clone()));
        (g.g_signal_connect_data)(p, s.as_ptr(), monat_kam as *const () as P, d as P, monat_frei as *const () as P, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daten() {
        assert_eq!(datum_lesen("2026-12-16"), Some((2026, 12, 16)));
        assert_eq!(datum_lesen(" 2024-02-29 "), Some((2024, 2, 29)));
        assert_eq!(datum_lesen("2023-02-29"), None);
        assert_eq!(datum_lesen("1900-02-29"), None);
        assert_eq!(datum_lesen("2000-02-29"), Some((2000, 2, 29)));
        assert_eq!(datum_lesen("2026-4-01"), None);
        assert_eq!(datum_lesen("2026-04-31"), None);
        assert_eq!(datum_lesen("16.12.2026"), None);
        assert_eq!(datum_lesen("+026-01-01"), None);
    }
}
