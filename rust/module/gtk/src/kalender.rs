//! Der Kalender (`GTK_CALENDAR`): ein Tag als "JJJJ-MM-TT", hervorgehobene
//! Tage. GTK zaehlt die Monate ab 0 -- nach aussen zaehlen sie ab 1, wie in
//! jedem Datum.

use super::*;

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

/// Den Tag setzen. Wechselt der Monat, erst keinen Tag waehlen (wie GTK
/// selbst beim Blaettern): sonst stuende der alte Tag (der 31.) einen
/// Augenblick in einem Monat, der ihn nicht hat. Dieser Zwischenschritt
/// meldet kein "day-selected" -- gemeldet wird nur der neue Tag.
pub(crate) fn setzen(r: &Ruf, g: &Gtk, p: P, t: &str) -> Result<(), Fehler> {
    let Some((j, m, d)) = datum_lesen(t) else { return Err(r.fehler(&format!("'{}' ist kein Datum (JJJJ-MM-TT)", t))) };
    unsafe {
        let (mut aj, mut am, mut ad) = (0 as c_uint, 0 as c_uint, 0 as c_uint);
        (g.gtk_calendar_get_date)(p, &mut aj, &mut am, &mut ad);
        if aj != j || am + 1 != m {
            let tag = (g.g_signal_lookup)(c"day-selected".as_ptr(), typen().kalender);
            let null = std::ptr::null_mut();
            (g.g_signal_handlers_block_matched)(p, 1 /* G_SIGNAL_MATCH_ID */, tag, 0, null, null, null);
            (g.gtk_calendar_select_day)(p, 0);
            (g.g_signal_handlers_unblock_matched)(p, 1, tag, 0, null, null, null);
            (g.gtk_calendar_select_month)(p, m - 1, j);
        }
        (g.gtk_calendar_select_day)(p, d);
    }
    Ok(())
}

pub(crate) fn lesen(g: &Gtk, p: P) -> String {
    let (mut j, mut m, mut d) = (0 as c_uint, 0 as c_uint, 0 as c_uint);
    unsafe { (g.gtk_calendar_get_date)(p, &mut j, &mut m, &mut d) };
    // Kein Tag gewaehlt (nur waehrend des Blaetterns): der Monat allein.
    if d == 0 { format!("{:04}-{:02}", j, m + 1) } else { format!("{:04}-{:02}-{:02}", j, m + 1, d) }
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
    let tag = r.ganz(1)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Kalender { return Err(falsche_art(r, art, "ist kein Kalender (GTK_CALENDAR)")); }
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
