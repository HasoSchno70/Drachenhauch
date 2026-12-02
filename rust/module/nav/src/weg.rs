//! Wege ueber das Netz: A* ueber die Dreiecke (Eintritt an den
//! Kantenmitten), dann der Trichter (Simple Stupid Funnel nach Mikko
//! Mononen), der den Korridor zur kuerzesten Linie straff zieht.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::geo::{self, P};
use crate::netz::Netz;

#[derive(PartialEq)]
struct Offen { f: f64, t: usize }
impl Eq for Offen {}
impl Ord for Offen {
    fn cmp(&self, o: &Self) -> Ordering {
        // kleinstes f zuerst, bei Gleichstand das kleinere Dreieck
        o.f.total_cmp(&self.f).then_with(|| o.t.cmp(&self.t))
    }
}
impl PartialOrd for Offen { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }

/// Der naechste Punkt eines Dreiecks zu q.
fn naechster_im_dreieck(n: &Netz, t: usize, q: P) -> P {
    let (a, b, c) = (n.eck(t, 0), n.eck(t, 1), n.eck(t, 2));
    if geo::orient(a, b, q) >= 0.0 && geo::orient(b, c, q) >= 0.0 && geo::orient(c, a, q) >= 0.0 { return q; }
    let mut beste = geo::naechster_auf_strecke(q, a, b);
    for (u, v) in [(b, c), (c, a)] {
        let s = geo::naechster_auf_strecke(q, u, v);
        if s.dist2(q) < beste.dist2(q) { beste = s; }
    }
    beste
}

/// Der Weg von a nach b. `naechst`: ist b nicht erreichbar, so nah heran
/// wie moeglich; sonst None.
pub fn suchen(n: &Netz, a: P, b: P, naechst: bool) -> Option<Vec<P>> {
    let sa = n.naechster(a)?;
    let ta = n.finden(sa)?;
    let mut sb = n.naechster(b)?;
    let mut tb = n.finden(sb)?;
    if ta == tb { return Some(aufraeumen(vec![sa, sb])); }

    let anz = n.dreiecke.len();
    let mut g = vec![f64::INFINITY; anz];
    let mut punkt = vec![P::default(); anz];
    let mut von: Vec<Option<usize>> = vec![None; anz];
    let mut zu = vec![false; anz];
    let mut heap = BinaryHeap::new();
    g[ta] = 0.0;
    punkt[ta] = sa;
    heap.push(Offen { f: sa.dist(sb), t: ta });
    let mut gefunden = false;
    while let Some(Offen { t, .. }) = heap.pop() {
        if zu[t] { continue; }
        zu[t] = true;
        if t == tb { gefunden = true; break; }
        for k in 0..3 {
            let Some(u) = n.nachbarn[t][k] else { continue };
            if zu[u] { continue; }
            let m = (n.eck(t, k) + n.eck(t, k + 1)) * 0.5;
            let neu = g[t] + punkt[t].dist(m);
            if neu < g[u] {
                g[u] = neu;
                punkt[u] = m;
                von[u] = Some(t);
                heap.push(Offen { f: neu + m.dist(sb), t: u });
            }
        }
    }
    if !gefunden {
        if !naechst { return None; }
        // Das erreichte Dreieck, das dem Ziel am naechsten kommt.
        let mut beste: Option<(f64, usize, P)> = None;
        for t in 0..anz {
            if !zu[t] { continue; }
            let q = naechster_im_dreieck(n, t, sb);
            let d = q.dist2(sb);
            if beste.map_or(true, |(bd, bt, _)| d < bd || (d == bd && t < bt)) { beste = Some((d, t, q)); }
        }
        let (_, t, q) = beste?;
        tb = t;
        sb = q;
        if tb == ta { return Some(aufraeumen(vec![sa, sb])); }
    }

    // Die Folge der Dreiecke und ihre Pforten (links, rechts in Gehrichtung).
    let mut folge = vec![tb];
    while let Some(v) = von[*folge.last().unwrap()] { folge.push(v); }
    folge.reverse();
    let mut pforten: Vec<(P, P)> = vec![(sa, sa)];
    for w in folge.windows(2) {
        let (t, u) = (w[0], w[1]);
        let k = (0..3).find(|&k| n.nachbarn[t][k] == Some(u)).unwrap_or(0);
        // Kante k laeuft gegen den Uhrzeigersinn: beim Verlassen liegt ihr
        // Ende links, ihr Anfang rechts.
        pforten.push((n.eck(t, k + 1), n.eck(t, k)));
    }
    pforten.push((sb, sb));
    Some(aufraeumen(trichter(&pforten)))
}

/// Doppelte Flaeche nach Mononen: > 0, wenn c rechts von a->b liegt.
fn triarea2(a: P, b: P, c: P) -> f64 { -geo::orient(a, b, c) }

fn trichter(pforten: &[(P, P)]) -> Vec<P> {
    let mut weg = Vec::new();
    let (mut apex, mut links, mut rechts) = (pforten[0].0, pforten[0].0, pforten[0].1);
    let (mut links_i, mut rechts_i) = (0usize, 0usize);
    let mut apex_i: usize;
    weg.push(apex);
    let mut i = 1;
    while i < pforten.len() {
        let (l, r) = pforten[i];
        // rechte Seite
        if triarea2(apex, rechts, r) <= 0.0 {
            if apex == rechts || triarea2(apex, links, r) > 0.0 {
                rechts = r;
                rechts_i = i;
            } else {
                apex = links;
                apex_i = links_i;
                weg.push(apex);
                links = apex;
                rechts = apex;
                links_i = apex_i;
                rechts_i = apex_i;
                i = apex_i + 1;
                continue;
            }
        }
        // linke Seite
        if triarea2(apex, links, l) >= 0.0 {
            if apex == links || triarea2(apex, rechts, l) < 0.0 {
                links = l;
                links_i = i;
            } else {
                apex = rechts;
                apex_i = rechts_i;
                weg.push(apex);
                links = apex;
                rechts = apex;
                links_i = apex_i;
                rechts_i = apex_i;
                i = apex_i + 1;
                continue;
            }
        }
        i += 1;
    }
    weg.push(pforten[pforten.len() - 1].0);
    weg
}

fn aufraeumen(v: Vec<P>) -> Vec<P> {
    let mut aus: Vec<P> = Vec::with_capacity(v.len());
    for q in v {
        if aus.last().map_or(true, |l: &P| l.dist2(q) > 1e-18) { aus.push(q); }
    }
    if aus.len() == 1 { aus.push(aus[0]); }
    aus
}

pub fn laenge(v: &[P]) -> f64 { v.windows(2).map(|w| w[0].dist(w[1])).sum() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::p;
    use crate::netz::Welt;

    fn rechteck(x: f64, y: f64, w: f64, h: f64) -> Vec<P> { vec![p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)] }

    /// Abstand eines Punktes zu einem achsenparallelen Rechteck (0 innen).
    fn abstand_rechteck(q: P, x: f64, y: f64, w: f64, h: f64) -> f64 {
        let dx = (x - q.x).max(0.0).max(q.x - (x + w));
        let dy = (y - q.y).max(0.0).max(q.y - (y + h));
        (dx * dx + dy * dy).sqrt()
    }

    #[test]
    fn ecke_eines_l_wird_genau_beruehrt() {
        let mut w = Welt::neu(0.0);
        w.umriss_setzen(vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 20.0), p(20.0, 20.0), p(20.0, 100.0), p(0.0, 100.0)]);
        let v = suchen(w.netz(), p(90.0, 10.0), p(10.0, 90.0), false).unwrap();
        assert_eq!(v.len(), 3, "{:?}", v);
        assert!(v[1].dist(p(20.0, 20.0)) < 1e-9, "{:?}", v);
        assert!((laenge(&v) - (p(90.0, 10.0).dist(p(20.0, 20.0)) + p(20.0, 20.0).dist(p(10.0, 90.0)))).abs() < 1e-9);
    }

    #[test]
    fn gerade_wenn_frei() {
        let mut w = Welt::neu(5.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 300.0, 200.0));
        w.hindernis(rechteck(140.0, 0.0, 20.0, 50.0), None, true);
        let v = suchen(w.netz(), p(20.0, 150.0), p(280.0, 150.0), false).unwrap();
        assert_eq!(v, vec![p(20.0, 150.0), p(280.0, 150.0)]);
    }

    #[test]
    fn weg_haelt_abstand_zu_jedem_hindernis() {
        let r = 8.0;
        let mut w = Welt::neu(r);
        w.umriss_setzen(rechteck(0.0, 0.0, 600.0, 400.0));
        let kisten: Vec<(f64, f64, f64, f64)> = (0..30).map(|i| {
            let i = i as f64;
            (40.0 + (i * 137.0) % 500.0, 30.0 + (i * 71.0) % 320.0, 20.0 + (i * 13.0) % 40.0, 15.0 + (i * 29.0) % 45.0)
        }).collect();
        for &(x, y, bw, bh) in &kisten { w.hindernis(rechteck(x, y, bw, bh), None, true); }
        let n = w.netz();
        let mut z = crate::figuren::Zufall(11);
        let mut wege = 0;
        for _ in 0..200 {
            let a = n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()).unwrap();
            let b = n.zufallspunkt(z.zahl(), z.zahl(), z.zahl()).unwrap();
            let Some(v) = suchen(n, a, b, false) else { continue };
            wege += 1;
            for s in v.windows(2) {
                for k in 0..=50 {
                    let q = s[0] + (s[1] - s[0]) * (k as f64 / 50.0);
                    for &(x, y, bw, bh) in &kisten {
                        assert!(abstand_rechteck(q, x, y, bw, bh) >= r - 1e-6, "{:?} zu nah an {:?}", q, (x, y, bw, bh));
                    }
                    assert!(q.x >= r - 1e-6 && q.y >= r - 1e-6 && q.x <= 600.0 - r + 1e-6 && q.y <= 400.0 - r + 1e-6);
                }
            }
        }
        assert!(wege > 150, "nur {} Wege", wege);
    }

    #[test]
    fn ueberlappende_und_konkave_hindernisse() {
        let mut w = Welt::neu(0.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 200.0, 200.0));
        w.hindernis(rechteck(20.0, 20.0, 40.0, 40.0), None, true);
        w.hindernis(rechteck(40.0, 40.0, 40.0, 40.0), None, true);
        // ein U mit der Oeffnung nach oben
        w.hindernis(vec![p(100.0, 100.0), p(110.0, 100.0), p(110.0, 170.0), p(170.0, 170.0), p(170.0, 100.0), p(180.0, 100.0), p(180.0, 180.0), p(100.0, 180.0)], None, true);
        let n = w.netz();
        assert!(!n.begehbar(p(50.0, 50.0)));   // im Ueberlapp
        assert!(!n.begehbar(p(30.0, 30.0)));
        assert!(!n.begehbar(p(70.0, 70.0)));
        assert!(n.begehbar(p(70.0, 30.0)));    // neben dem Ueberlapp
        assert!(n.begehbar(p(140.0, 140.0)));  // im U
        assert!(!n.begehbar(p(105.0, 140.0))); // im Arm
        assert!(!n.begehbar(p(140.0, 175.0))); // im Boden
        let v = suchen(n, p(140.0, 140.0), p(140.0, 190.0), false).unwrap();
        assert!(laenge(&v) > 100.0, "um das U herum: {:?}", v);
    }

    #[test]
    fn tuer_zu_kein_weg() {
        let mut w = Welt::neu(4.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 200.0, 100.0));
        w.hindernis(rechteck(95.0, 0.0, 10.0, 40.0), None, true);
        w.hindernis(rechteck(95.0, 60.0, 10.0, 40.0), None, true);
        let tuer = w.hindernis(rechteck(95.0, 40.0, 10.0, 20.0), None, true);
        assert!(suchen(w.netz(), p(20.0, 50.0), p(180.0, 50.0), false).is_none());
        let nah = suchen(w.netz(), p(20.0, 50.0), p(180.0, 50.0), true).unwrap();
        assert!(nah.last().unwrap().x < 95.0);
        w.hindernisse.get_mut(&tuer).unwrap().aktiv = false;
        w.veraltet();
        assert!(suchen(w.netz(), p(20.0, 50.0), p(180.0, 50.0), false).is_some());
    }

    #[test]
    fn neubau_gibt_dieselben_wege() {
        let bauen = || {
            let mut w = Welt::neu(6.0);
            w.umriss_setzen(rechteck(0.0, 0.0, 500.0, 300.0));
            for i in 0..12 { let i = i as f64; w.hindernis(rechteck(30.0 + i * 37.0, 40.0 + (i * 53.0) % 200.0, 18.0, 30.0), None, true); }
            w.hindernis(geo::kreis_umschrieben(p(250.0, 150.0), 30.0, 32), Some((p(250.0, 150.0), 30.0)), true);
            let v = suchen(w.netz(), p(10.0, 10.0), p(490.0, 290.0), false).unwrap();
            v.iter().map(|q| (q.x.to_bits(), q.y.to_bits())).collect::<Vec<_>>()
        };
        assert_eq!(bauen(), bauen());
    }

    #[test]
    fn dreihundert_hindernisse_bauen() {
        let mut w = Welt::neu(8.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 2000.0, 1500.0));
        for i in 0..300 {
            let i = i as f64;
            w.hindernis(rechteck(20.0 + (i * 397.0) % 1900.0, 20.0 + (i * 211.0) % 1400.0, 10.0 + (i * 7.0) % 50.0, 10.0 + (i * 11.0) % 40.0), None, true);
        }
        let start = std::time::Instant::now();
        let n = w.netz();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        eprintln!("300 Hindernisse: {} Dreiecke, {:.1} ms", n.frei_liste.len(), ms);
        assert!(suchen(n, p(10.0, 10.0), p(1990.0, 1490.0), false).is_some());
    }

    #[test]
    fn sicht_gegen_echte_umrisse() {
        let mut w = Welt::neu(10.0);
        w.umriss_setzen(rechteck(0.0, 0.0, 300.0, 100.0));
        w.hindernis(rechteck(100.0, 20.0, 20.0, 60.0), None, true);
        w.hindernis(rechteck(200.0, 20.0, 20.0, 60.0), None, false); // Zaun
        assert!(w.sicht(p(10.0, 50.0), p(90.0, 50.0)) >= 1.0);
        assert!(w.sicht(p(10.0, 50.0), p(150.0, 50.0)) < 1.0);
        assert!(w.sicht(p(150.0, 50.0), p(290.0, 50.0)) >= 1.0); // durch den Zaun
        // knapp am Hindernis vorbei: die Sicht ist frei, obwohl der Weg dort gesperrt ist
        assert!(w.sicht(p(10.0, 15.0), p(190.0, 15.0)) >= 1.0);
        assert!(!w.netz().begehbar(p(110.0, 15.0)));
    }
}
