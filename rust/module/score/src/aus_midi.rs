//! Notation aus MIDI (Stufe 3): aus gespielten Tönen -- Beginn und Dauer in
//! Vierteln, Ton, Anschlag, Spur, wie `MIDI_FILE_NOTE` sie liefert (nach
//! dem Umrechnen der Sekunden über das Tempo) oder `SCORE_EVENTS` -- ein
//! Stück: quantisiert (je Viertel gerade oder als Triole), auf Systeme und
//! Stimmen verteilt, Tonart erkannt, jeder Ton nach Tonart und Melodie
//! geschrieben.

use crate::modell::{tonart_alter, tonart_lesen, Ergebnis, Kopf, Schluessel, Stueck, Ton, Tuole, Zeigen, MAX_STIMMEN, MAX_SYSTEME,
                    PPQ, STAERKEN, STAMM};
use std::collections::BTreeMap;

/// Wie notiert wird (die Wörter von `options`).
#[derive(Clone, Debug)]
pub struct Wahl {
    pub takt: (i64, i64),
    /// None: erkennen.
    pub tonart: Option<i32>,
    pub tempo: f64,
    /// Raster in Ticks (`grid=16`: eine Sechzehntel).
    pub raster: i64,
    pub tuolen: bool,
    pub systeme: Systeme,
    /// Unter diesem Ton ins untere System (bei zwei Systemen).
    pub teilung: i32,
    /// Höchstens so viele Stimmen je System.
    pub stimmen: usize,
    pub dynamik: bool,
    /// Die Schluessel der Systeme von oben (`clefs=treble,bass`); fehlt
    /// einer, nach der Lage.
    pub schluessel: Vec<Schluessel>,
    /// Hier ist das Stück zu Ende (aus einer Datei).
    pub ende: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Systeme { Auto, Eins, Zwei, Spuren }

impl Default for Wahl {
    fn default() -> Wahl {
        Wahl { takt: (4, 4), tonart: None, tempo: 120.0, raster: PPQ / 4, tuolen: true, systeme: Systeme::Auto, teilung: 60,
               stimmen: 2, dynamik: true, schluessel: Vec::new(), ende: i64::MAX }
    }
}

fn ein_aus(k: &str, v: &str) -> Ergebnis<bool> {
    match v { "on" | "yes" | "1" => Ok(true), "off" | "no" | "0" => Ok(false), _ => Err(format!("{}={} -- erwartet on oder off", k, v)) }
}

/// Die Wörter von `options`, etwa `time=3/4 key=auto grid=16 staves=2 split=60`.
pub fn wahl_lesen(text: &str) -> Ergebnis<Wahl> {
    let mut w = Wahl::default();
    for wort in text.split_whitespace() {
        let (k, v) = wort.split_once('=').ok_or_else(|| format!("'{}' -- erwartet Angaben wie time=3/4 key=auto grid=16 staves=2", wort))?;
        match k {
            "time" => {
                let (a, b) = v.split_once('/').ok_or_else(|| format!("time={} -- erwartet etwa time=3/4", v))?;
                let a: i64 = a.parse().map_err(|_| format!("time={} -- erwartet etwa time=3/4", v))?;
                let b: i64 = b.parse().map_err(|_| format!("time={} -- erwartet etwa time=3/4", v))?;
                crate::modell::taktart_pruefen(a, b)?;
                w.takt = (a, b);
            }
            "key" => w.tonart = if v == "auto" { None } else { Some(tonart_lesen(v)?) },
            "tempo" => {
                let t: f64 = v.parse().map_err(|_| format!("tempo={} -- erwartet eine Zahl", v))?;
                if !(10.0..=1000.0).contains(&t) { return Err(format!("tempo={} -- erwartet 10 bis 1000", v)); }
                w.tempo = t;
            }
            "grid" => {
                let n: i64 = v.parse().unwrap_or(0);
                if ![4, 8, 16, 32].contains(&n) { return Err(format!("grid={} -- erwartet 4, 8, 16 oder 32", v)); }
                w.raster = 4 * PPQ / n;
            }
            "triplets" => w.tuolen = ein_aus(k, v)?,
            "clefs" => {
                w.schluessel = v.split(',').map(Schluessel::lesen).collect::<Ergebnis<Vec<_>>>()?;
                if w.schluessel.len() > MAX_SYSTEME { return Err(format!("clefs={} -- erwartet hoechstens {} Schluessel", v, MAX_SYSTEME)); }
            }
            "dynamics" => w.dynamik = ein_aus(k, v)?,
            "staves" => w.systeme = match v {
                "auto" => Systeme::Auto, "1" => Systeme::Eins, "2" => Systeme::Zwei, "tracks" => Systeme::Spuren,
                _ => return Err(format!("staves={} -- erwartet auto, 1, 2 oder tracks", v)),
            },
            "split" => {
                let n: i32 = v.parse().map_err(|_| format!("split={} -- erwartet einen MIDI-Ton (60 = c4)", v))?;
                if !(0..=127).contains(&n) { return Err(format!("split={} -- erwartet einen MIDI-Ton (60 = c4)", v)); }
                w.teilung = n;
            }
            "voices" => {
                let n: usize = v.parse().unwrap_or(0);
                if !(1..=MAX_STIMMEN).contains(&n) { return Err(format!("voices={} -- erwartet 1 bis {}", v, MAX_STIMMEN)); }
                w.stimmen = n;
            }
            _ => return Err(format!("unbekannte Angabe '{}=' -- erwartet time, key, tempo, grid, triplets, staves, split, voices, clefs oder dynamics", k)),
        }
    }
    Ok(w)
}

/// Ein gespielter Ton (Zeiten in Ticks, noch nicht quantisiert).
#[derive(Clone, Copy, Debug)]
pub struct Gespielt {
    pub start: f64,
    pub ende: f64,
    pub ton: i32,
    pub staerke: u8,
    pub spur: i64,
}

/// Aus dem Feld von `SCORE_FROM_NOTES`: je Note Beginn, Dauer (Viertel),
/// Ton, Anschlag, Spur.
pub fn noten_lesen(feld: &[f64]) -> Ergebnis<Vec<Gespielt>> {
    if feld.len() % 5 != 0 {
        return Err(format!("notes hat {} Zahlen -- erwartet je Note 5: Beginn, Dauer (in Vierteln), Ton, Anschlag, Spur", feld.len()));
    }
    let mut aus = Vec::new();
    for (i, n) in feld.chunks(5).enumerate() {
        let ton = n[2].round();
        if !(0.0..=127.0).contains(&ton) { return Err(format!("Note {}: Ton {} -- erwartet MIDI 0 bis 127", i, n[2])); }
        if !n[0].is_finite() || n[0] < 0.0 || !n[1].is_finite() || n[1] <= 0.0 {
            return Err(format!("Note {}: Beginn {} und Dauer {} -- erwartet Beginn ab 0 und Dauer ueber 0", i, n[0], n[1]));
        }
        aus.push(Gespielt { start: n[0] * PPQ as f64, ende: (n[0] + n[1]) * PPQ as f64, ton: ton as i32,
                            staerke: n[3].round().clamp(1.0, 127.0) as u8, spur: n[4].round() as i64 });
    }
    Ok(aus)
}

/// Ein quantisierter Akkord (oder Ton) einer Stimme.
#[derive(Clone, Debug)]
struct Klang {
    start: i64,
    ende: i64,
    toene: Vec<i32>,
    staerke: u8,
}

impl Klang {
    fn mitte(&self) -> f64 { self.toene.iter().sum::<i32>() as f64 / self.toene.len() as f64 }
}

const TRIOLE: i64 = PPQ / 3;
const SECHSTEL: i64 = PPQ / 6;

/// Je Viertel: gerade oder als Triole (Achteltriolen)? Eine Triole, wenn
/// mindestens zwei Einsätze im Viertel liegen, einer davon auf einem
/// Drittel, und die Triolen-Lagen weniger als halb so weit danebenliegen.
/// Liefert die kleinste Dauer darin: ein Triolenachtel, ein Triolensechzehntel
/// (ab vier Einsätzen) oder 0, also gerade.
fn triolen_viertel(noten: &[Gespielt], raster: i64, viertel: usize) -> Vec<i64> {
    let mut einsaetze: Vec<Vec<f64>> = vec![Vec::new(); viertel];
    for n in noten {
        let b = ((n.start + raster as f64 / 2.0) / PPQ as f64).floor().max(0.0) as usize;
        if b < viertel { einsaetze[b].push(n.start - (b as i64 * PPQ) as f64); }
    }
    einsaetze.iter().map(|e| {
        if e.len() < 2 { return 0; }
        let fehler = |r: i64| e.iter().map(|&x| (x - (x / r as f64).round() * r as f64).abs()).sum::<f64>();
        let lagen = |r: i64| -> std::collections::BTreeSet<i64> {
            e.iter().map(|&x| (x, (x / r as f64).round() as i64)).filter(|&(x, k)| (x - (k * r) as f64).abs() < r as f64 / 4.0).map(|x| x.1).collect()
        };
        let drittel = lagen(TRIOLE).iter().any(|&k| k == 1 || k == 2);
        if drittel && fehler(TRIOLE) < 0.5 * fehler(raster) { return TRIOLE; }
        let s = lagen(SECHSTEL);
        if s.len() >= 4 && s.iter().any(|&k| k % 3 != 0) && fehler(SECHSTEL) < 0.5 * fehler(raster) { return SECHSTEL; }
        0
    }).collect()
}

/// Einen Zeitpunkt auf das Raster seines Viertels ziehen.
fn quantisiert(t: f64, raster: i64, triolen: &[i64]) -> i64 {
    let b = ((t + raster as f64 / 2.0) / PPQ as f64).floor().max(0.0) as usize;
    match triolen.get(b) {
        Some(&r) if r > 0 => {
            let basis = b as i64 * PPQ;
            basis + ((t - basis as f64) / r as f64).round() as i64 * r
        }
        _ => ((t / raster as f64).round() as i64 * raster).max(0),
    }
}

/// Die kleinste Dauer an einer Stelle: eine Triolennote oder das Raster.
fn einheit(t: i64, raster: i64, triolen: &[i64]) -> i64 {
    triolen.get((t / PPQ) as usize).copied().filter(|&r| r > 0).unwrap_or(raster)
}

/// Die Tonart nach Krumhansl und Kessler: die Tonklassen nach der Dauer
/// gewichtet, mit den 24 Profilen verglichen. Liefert die Vorzeichen und
/// ob es Moll ist (dann der Grundton für den Leitton).
pub fn tonart_erkennen(noten: &[Gespielt]) -> (i32, Option<i32>) {
    const DUR: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
    const MOLL: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
    let mut h = [0.0f64; 12];
    for n in noten { h[n.ton.rem_euclid(12) as usize] += (n.ende - n.start).max(1.0); }
    let korrelation = |profil: &[f64; 12], grund: usize| -> f64 {
        let p: Vec<f64> = (0..12).map(|i| profil[(i + 12 - grund) % 12]).collect();
        let (mh, mp) = (h.iter().sum::<f64>() / 12.0, p.iter().sum::<f64>() / 12.0);
        let z: f64 = (0..12).map(|i| (h[i] - mh) * (p[i] - mp)).sum();
        let n = (h.iter().map(|x| (x - mh).powi(2)).sum::<f64>() * p.iter().map(|x| (x - mp).powi(2)).sum::<f64>()).sqrt();
        if n > 0.0 { z / n } else { 0.0 }
    };
    let mut beste = (f64::MIN, 0usize, false);
    for g in 0..12 {
        for (moll, profil) in [(false, &DUR), (true, &MOLL)] {
            let k = korrelation(profil, g);
            // bei Gleichstand gewinnt die Tonart mit weniger Vorzeichen
            let vz = vorzeichen_von(if moll { (g + 3) % 12 } else { g });
            if k > beste.0 + 1e-9 || ((k - beste.0).abs() <= 1e-9 && vz.abs() < vorzeichen_von(if beste.2 { (beste.1 + 3) % 12 } else { beste.1 }).abs()) {
                beste = (k, g, moll);
            }
        }
    }
    let (_, g, moll) = beste;
    if moll { (vorzeichen_von((g + 3) % 12), Some(g as i32)) } else { (vorzeichen_von(g), None) }
}

/// Die Vorzeichen der Durtonart mit diesem Grundton (-5 Des bis 6 Fis).
fn vorzeichen_von(grund: usize) -> i32 {
    let q = (grund as i32 * 7).rem_euclid(12);
    if q > 6 { q - 12 } else { q }
}

/// Ein Ton auf einer bestimmten Stufe (die Oktave folgt aus dem MIDI-Ton).
fn ton_auf(midi: i32, stufe: i32) -> Ton {
    let s = stufe.rem_euclid(7);
    let alter = {
        let a = (midi - STAMM[s as usize]).rem_euclid(12);
        if a > 6 { a - 12 } else { a }
    };
    let oktave = (midi - alter - STAMM[s as usize]).div_euclid(12) - 1;
    Ton { stufe: s, alter, oktave, zeigen: Zeigen::Regel, trommel: 0, hoeher: false }
}

/// Die Schreibweise eines Tons: leitereigen nach der Tonart; der Leitton in
/// Moll erhöht; sonst ein Ton außerhalb der Leiter nach der Richtung der
/// Melodie (aufwärts mit Kreuz, abwärts mit B), ohne Richtung wie die Tonart.
fn schreibweise(st: &Stueck, midi: i32, tonart: i32, moll: Option<i32>, richtung: i32) -> Ton {
    let pc = midi.rem_euclid(12);
    if (0..7).any(|s| (STAMM[s as usize] + tonart_alter(tonart, s)).rem_euclid(12) == pc) {
        return st.schreibweise_in(midi, tonart);
    }
    let stufe_von = |pc_ziel: i32| -> i32 {
        (0..7).find(|&s| (STAMM[s as usize] + tonart_alter(tonart, s)).rem_euclid(12) == pc_ziel.rem_euclid(12)).unwrap_or(0)
    };
    if let Some(g) = moll {
        if pc == (g + 11).rem_euclid(12) {
            // die siebte Stufe (ein Ganzton unter dem Grundton) erhöht
            return ton_auf(midi, stufe_von(g) + 6);
        }
    }
    match richtung.signum() {
        1 => ton_auf(midi, stufe_von(pc - 1)),
        -1 => ton_auf(midi, stufe_von(pc + 1)),
        _ => st.schreibweise_in(midi, tonart),
    }
}

/// Die Stärke als Name der Dynamik (der nächste von pp bis ff).
fn staerke_stufe(v: f64) -> u8 {
    STAERKEN.iter().min_by(|a, b| (a.1 as f64 - v).abs().partial_cmp(&(b.1 as f64 - v).abs()).unwrap()).unwrap().1
}

/// Das Stück aus gespielten Tönen.
pub fn notieren(noten: &[Gespielt], w: &Wahl) -> Ergebnis<Stueck> {
    let mut st = Stueck::neu();
    st.zaehler = w.takt.0;
    st.nenner = w.takt.1;
    st.tempo_setzen(w.tempo.into())?;
    if noten.is_empty() { return Ok(st); }
    let (tonart, moll) = match w.tonart { Some(t) => (t, None), None => tonart_erkennen(noten) };
    st.tonart = tonart;
    notieren_in(st, noten, w, &[(0, moll)])
}

/// Dasselbe in ein leeres Stück, das seine Takte und Tonarten schon kennt;
/// `moll`: ab wo der Grundton einer Molltonart gilt (None: Dur).
pub fn notieren_in(mut st: Stueck, noten: &[Gespielt], w: &Wahl, moll: &[(i64, Option<i32>)]) -> Ergebnis<Stueck> {
    if noten.is_empty() { return Ok(st); }

    // Quantisieren
    let ende = noten.iter().map(|n| n.ende).fold(0.0, f64::max);
    let viertel = (ende / PPQ as f64).ceil() as usize + 2;
    let triolen = if w.tuolen { triolen_viertel(noten, w.raster, viertel) } else { vec![0; viertel] };
    let q: Vec<(i64, i64, &Gespielt)> = noten.iter().map(|n| {
        let s = quantisiert(n.start, w.raster, &triolen);
        let mut e = quantisiert(n.ende, w.raster, &triolen);
        if e <= s { e = s + einheit(s, w.raster, &triolen); }
        (s, e, n)
    }).collect();

    // Systeme: (Nummer je Ton, Zahl)
    let spuren: Vec<i64> = { let mut s: Vec<i64> = noten.iter().map(|n| n.spur).collect(); s.sort(); s.dedup(); s };
    let systeme_art = match w.systeme {
        Systeme::Auto => {
            let tief = noten.iter().map(|n| n.ton).min().unwrap();
            let hoch = noten.iter().map(|n| n.ton).max().unwrap();
            if tief < w.teilung - 7 && hoch > w.teilung + 7 { Systeme::Zwei } else { Systeme::Eins }
        }
        s => s,
    };
    let system_von = |n: &Gespielt| -> usize {
        match systeme_art {
            Systeme::Zwei => if n.ton < w.teilung { 1 } else { 0 },
            Systeme::Spuren => spuren.iter().position(|&s| s == n.spur).unwrap_or(0).min(MAX_SYSTEME - 1),
            _ => 0,
        }
    };
    let systeme = match systeme_art { Systeme::Zwei => 2, Systeme::Spuren => spuren.len().min(MAX_SYSTEME), _ => 1 };

    let grenzen: Vec<i64> = st.takte_bis((viertel as i64 + 1) * PPQ).iter().map(|t| t.start).collect();
    let takt_nr = |t: i64| grenzen.partition_point(|&g| g <= t).max(1) as i64 - 1;
    let takt_ende = |t: i64| grenzen.get(takt_nr(t) as usize + 1).copied().unwrap_or(i64::MAX);
    let mut gruppen: BTreeMap<(usize, i64), u32> = BTreeMap::new();
    for s in 0..systeme {
        let im_system: Vec<&(i64, i64, &Gespielt)> = q.iter().filter(|(_, _, n)| system_von(n) == s).collect();
        // Schlüssel nach der mittleren Lage
        let mitte = if im_system.is_empty() { 60.0 } else { im_system.iter().map(|x| x.2.ton as f64).sum::<f64>() / im_system.len() as f64 };
        let schluessel = if let Some(&g) = w.schluessel.get(s) { g }
            else if systeme_art == Systeme::Zwei { if s == 0 { Schluessel::Violin } else { Schluessel::Bass } }
            else if mitte < 55.0 { Schluessel::Bass } else { Schluessel::Violin };
        if s > 0 { st.system_waehlen(s as i64 + 1)?; }
        st.schluessel[s] = schluessel;

        // Akkorde: gleicher Beginn, fast gleiches Ende (ein Raster oder ein
        // Viertel der Dauer auseinander) -- dann bis zum längsten
        let mut klaenge: Vec<Klang> = Vec::new();
        let mut sortiert = im_system.clone();
        sortiert.sort_by_key(|x| (x.0, x.1, x.2.ton));
        for &&(a, e, n) in &sortiert {
            let nah = |k: &Klang| (e - k.ende).abs() <= einheit(a, w.raster, &triolen).max((k.ende - k.start) / 4);
            match klaenge.last_mut() {
                Some(k) if k.start == a && nah(k) => {
                    if !k.toene.contains(&n.ton) { k.toene.push(n.ton); }
                    k.staerke = k.staerke.max(n.staerke);
                    k.ende = k.ende.max(e);
                }
                _ => klaenge.push(Klang { start: a, ende: e, toene: vec![n.ton], staerke: n.staerke }),
            }
        }
        // Zu lang gehalten: reicht ein Klang nur wenig (ein Raster oder ein
        // Viertel seiner Dauer) in einen späteren Einsatz, endet er dort.
        let einsaetze: Vec<i64> = { let mut e: Vec<i64> = klaenge.iter().map(|k| k.start).collect(); e.dedup(); e };
        for k in klaenge.iter_mut() {
            let tol = einheit(k.start, w.raster, &triolen).max((k.ende - k.start) / 4);
            if let Some(&n) = einsaetze.iter().find(|&&n| n > k.start && n < k.ende && k.ende - n <= tol) { k.ende = n; }
        }
        // Stimmen: ein Klang geht in eine freie Stimme (die nächste in der
        // Lage); ist keine frei und keine mehr erlaubt, endet der Klang davor
        // in der nächsten Stimme, wo dieser beginnt.
        klaenge.sort_by(|a, b| a.start.cmp(&b.start).then(b.mitte().partial_cmp(&a.mitte()).unwrap()));
        let mut stimmen: Vec<Vec<Klang>> = Vec::new();
        for k in klaenge {
            let lage = |v: &Vec<Klang>| (v.last().unwrap().mitte() - k.mitte()).abs();
            let frei: Vec<usize> = (0..stimmen.len()).filter(|&v| stimmen[v].last().unwrap().ende <= k.start).collect();
            if let Some(&v) = frei.iter().min_by(|&&a, &&b| lage(&stimmen[a]).partial_cmp(&lage(&stimmen[b])).unwrap()) {
                stimmen[v].push(k);
            } else if stimmen.len() < w.stimmen {
                stimmen.push(vec![k]);
            } else {
                let v = (0..stimmen.len()).min_by(|&a, &b| lage(&stimmen[a]).partial_cmp(&lage(&stimmen[b])).unwrap()).unwrap();
                let letzter = stimmen[v].last_mut().unwrap();
                if letzter.start == k.start {
                    // gleicher Beginn: ein Akkord bis zum früheren Ende
                    letzter.ende = letzter.ende.min(k.ende);
                    for t in k.toene { if !letzter.toene.contains(&t) { letzter.toene.push(t); } }
                } else {
                    letzter.ende = k.start;
                    stimmen[v].push(k);
                }
            }
        }
        // Legato: eine kleine Lücke vor dem nächsten Klang der Stimme (ein
        // Raster oder ein Viertel der Zeit bis dahin) schließt sich, ebenso
        // vor dem Ende des Takts nach dem letzten
        for v in stimmen.iter_mut() {
            for i in 0..v.len() {
                let bis = match v.get(i + 1) { Some(n) => n.start, None => takt_ende(v[i].start).min(w.ende) };
                let k = &mut v[i];
                if k.ende < bis && bis - k.ende <= einheit(k.ende, w.raster, &triolen).max((bis - k.start) / 4) { k.ende = bis; }
            }
        }
        // die höchste Stimme zuerst
        let mittel = |v: &Vec<Klang>| v.iter().map(|k| k.mitte()).sum::<f64>() / v.len() as f64;
        stimmen.sort_by(|a, b| mittel(b).partial_cmp(&mittel(a)).unwrap());
        if stimmen.is_empty() { stimmen.push(Vec::new()); }

        // Dynamik je Takt aus dem mittleren Anschlag des Systems
        let mut takt_staerke: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
        for v in &stimmen { for k in v { let e = takt_staerke.entry(takt_nr(k.start)).or_default(); e.0 += k.staerke as f64; e.1 += 1.0; } }
        let mut zuletzt: Option<u8> = None;
        let mut dynamik: BTreeMap<i64, u8> = BTreeMap::new();
        for (t, (summe, n)) in takt_staerke {
            let s = staerke_stufe(summe / n);
            if zuletzt != Some(s) { dynamik.insert(t, s); zuletzt = Some(s); }
        }

        for (vi, klaenge) in stimmen.iter().enumerate() {
            st.stimme_waehlen(vi as i64 + 1)?;
            let v = st.stimme;
            let mut pos = 0i64;
            let mut dyn_gesetzt: Vec<i64> = Vec::new();
            let takte_mit_noten: Vec<i64> = { let mut t: Vec<i64> = klaenge.iter().map(|k| takt_nr(k.start)).collect(); t.dedup(); t };
            for (ki, k) in klaenge.iter().enumerate() {
                if k.start > pos { luecke(&mut st, v, pos, k.start, vi > 0, &takte_mit_noten, &grenzen, &triolen, &mut gruppen); }
                // Schreibweise nach der Tonart, einzelne Töne nach der Melodie
                let richtung = if k.toene.len() == 1 {
                    let nach = klaenge.get(ki + 1).filter(|n| n.toene.len() == 1).map(|n| n.toene[0] - k.toene[0]).unwrap_or(0);
                    let vor = ki.checked_sub(1).and_then(|i| klaenge.get(i)).filter(|n| n.toene.len() == 1).map(|n| k.toene[0] - n.toene[0]).unwrap_or(0);
                    if nach != 0 { nach } else { vor }
                } else { 0 };
                let tonart = st.tonart_an(k.start);
                let moll = moll.iter().rev().find(|m| m.0 <= k.start).and_then(|m| m.1);
                let toene: Vec<Ton> = k.toene.iter().map(|&m| {
                    if st.schluessel_an(v / MAX_STIMMEN, 0) == Schluessel::Schlagzeug { st.schreibweise_an(m, v / MAX_STIMMEN, 0) }
                    else { schreibweise(&st, m, tonart, moll, richtung) }
                }).collect();
                let staerke = if w.dynamik && vi == 0 {
                    let t = takt_nr(k.start);
                    dynamik.range(..=t).next_back().filter(|(&t0, _)| !dyn_gesetzt.contains(&t0)).map(|(&t0, &s)| { dyn_gesetzt.push(t0); s })
                } else { None };
                stueck_ton(&mut st, v, k.start, k.ende, Some(&toene), staerke, &triolen, &mut gruppen);
                pos = k.ende;
            }
            // Wer früher aufhört als die Datei, schweigt bis zu ihrem Schluss.
            if vi == 0 && w.ende < i64::MAX { luecke(&mut st, v, pos, w.ende, false, &[], &grenzen, &triolen, &mut gruppen); }
        }
    }
    st.stimme_waehlen(1)?;
    if st.systeme() > 1 { st.system_waehlen(1)?; }
    Ok(st)
}

/// Eine Lücke einer Stimme als Pause; in einer weiteren Stimme sind ganze
/// Takte ohne ihre Noten nur Luft (unsichtbar).
#[allow(clippy::too_many_arguments)]
fn luecke(st: &mut Stueck, v: usize, von: i64, bis: i64, weitere: bool, takte_mit_noten: &[i64], grenzen: &[i64],
          triolen: &[i64], gruppen: &mut BTreeMap<(usize, i64), u32>) {
    let mut a = von;
    while a < bis {
        let n = grenzen.partition_point(|&g| g <= a);
        let t = n as i64 - 1;
        let b = bis.min(grenzen.get(n).copied().unwrap_or(i64::MAX));
        if weitere && !takte_mit_noten.contains(&t) && grenzen[t as usize] == a {
            st.stimme = v;
            st.unsichtbar_hinzu(b - a);
        } else {
            stueck_ton(st, v, a, b, None, None, triolen, gruppen);
        }
        a = b;
    }
}

/// Ein Ton, Akkord (`toene`) oder eine Pause (None) von `von` bis `bis`:
/// an den Grenzen jeder Triole geteilt und gebunden, darin als Triole (eine
/// Gruppe je Stimme und Viertel, bei Sechzehnteln je Achtel).
#[allow(clippy::too_many_arguments)]
fn stueck_ton(st: &mut Stueck, v: usize, von: i64, bis: i64, toene: Option<&[Ton]>, staerke: Option<u8>,
              triolen: &[i64], gruppen: &mut BTreeMap<(usize, i64), u32>) {
    let triole_an = |t: i64| triolen.get((t / PPQ) as usize).filter(|&&r| r > 0).map(|r| { let l = 3 * r; (t / l * l, t / l * l + l) });
    // Teilstücke: in einem Triolen-Viertel bis zu dessen Ende, sonst bis zum
    // nächsten Triolen-Viertel
    let mut stuecke: Vec<(i64, i64, bool)> = Vec::new();
    let mut a = von;
    while a < bis {
        let b = if let Some((_, ende)) = triole_an(a) { bis.min(ende) } else {
            let mut b = (a / PPQ + 1) * PPQ;
            while b < bis && triole_an(b).is_none() { b += PPQ; }
            bis.min(b)
        };
        // was sie ganz füllt, braucht keine Triole (und geht mit den Stücken
        // daneben ohne Triole zusammen)
        let triole = triole_an(a).is_some_and(|t| t != (a, b));
        match stuecke.last_mut() {
            Some(l) if !l.2 && !triole => l.1 = b,
            _ => stuecke.push((a, b, triole)),
        }
        a = b;
    }
    let n = stuecke.len();
    for (i, &(a, b, triole)) in stuecke.iter().enumerate() {
        st.stimme = v;
        let koepfe: Vec<Kopf> = toene.map(|t| t.iter().map(|&ton| Kopf { ton, bogen: i + 1 < n }).collect()).unwrap_or_default();
        if i == 0 { if let Some(s) = staerke { st.staerke_setzen(s); } }
        st.hinzu(koepfe, b - a);
        if triole {
            let g = *gruppen.entry((v, triole_an(a).unwrap().0)).or_insert_with(|| st.neue_gruppe());
            st.stimmen[v].last_mut().unwrap().tuole = Some(Tuole::neu(3, 2, g));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ton(start: f64, dauer: f64, ton: i32) -> [f64; 5] { [start, dauer, ton as f64, 80.0, 0.0] }
    fn aus(noten: &[[f64; 5]], wahl: &str) -> Stueck {
        let feld: Vec<f64> = noten.iter().flatten().copied().collect();
        notieren(&noten_lesen(&feld).unwrap(), &wahl_lesen(wahl).unwrap()).unwrap()
    }

    #[test]
    fn gespielt_ungenau_wird_gerade() {
        // leicht daneben gespielt: c d e f als Viertel, g als Halbe
        let s = aus(&[ton(0.02, 0.9, 60), ton(0.97, 1.05, 62), ton(2.04, 0.93, 64), ton(2.98, 1.0, 65), ton(4.01, 1.9, 67)], "");
        assert_eq!(s.text(), "time=4/4 key=C clef=treble tempo=120\n!mf c4/4 d4/4 e4/4 f4/4 | g4/2\n");
    }

    #[test]
    fn ungenau_gehalten() {
        // zu kurz (keine Pausen dazwischen), zu lang (keine zweite Stimme),
        // ein Akkord mit ungleich langen Toenen (einer, keine zwei Stimmen)
        let s = aus(&[ton(0.0, 0.72, 60), ton(1.0, 0.8, 62), ton(2.0, 1.2, 64), ton(3.0, 0.9, 65),
                      ton(4.0, 1.7, 67), ton(4.0, 2.0, 71), ton(4.0, 1.9, 74)], "key=C");
        assert_eq!(s.text(), "time=4/4 key=C clef=treble tempo=120\n!mf c4/4 d4/4 e4/4 f4/4 | <g4 b4 d5>/2\n");
    }

    #[test]
    fn triolen_und_tonart() {
        // G-Dur mit einer Achteltriole: d e f# als Triole, dann g a b c d
        let n = [ton(0.0, 0.33, 62), ton(0.34, 0.33, 64), ton(0.66, 0.33, 66), ton(1.0, 1.0, 67), ton(2.0, 0.5, 69), ton(2.5, 0.5, 71),
                 ton(3.0, 0.5, 72), ton(3.5, 0.5, 74), ton(4.0, 4.0, 67)];
        let s = aus(&n, "");
        assert_eq!(s.tonart, 1);
        assert!(s.text().contains("!mf {3:2 d4/8 e4/8 f#4/8 } g4/4 a4/8 b4/8 c5/8 d5/8 | g4/1"), "{}", s.text());
        // ohne Triolen: auf Sechzehntel gezogen
        let g = aus(&n, "triplets=off");
        assert!(!g.text().contains('{'), "{}", g.text());
        // die Tonart von Hand
        assert_eq!(aus(&n, "key=F").tonart, -1);
        // ein Bass unter der Triole bleibt eine Halbe (nicht am Triolen-Viertel geteilt)
        let mut mit_bass = n.to_vec();
        mit_bass.push(ton(0.0, 2.0, 43));
        let b = aus(&mit_bass, "staves=2");
        assert!(b.text().ends_with("clef=bass\n!mf g2/2\n"), "{}", b.text());
    }

    #[test]
    fn schreibweise_nach_melodie_und_leitton() {
        // C-Dur chromatisch aufwärts mit Kreuzen, abwärts mit Be
        let auf = aus(&[ton(0.0, 1.0, 60), ton(1.0, 1.0, 61), ton(2.0, 1.0, 62), ton(3.0, 1.0, 64), ton(4.0, 1.0, 62), ton(5.0, 1.0, 61), ton(6.0, 2.0, 60)], "key=C");
        assert!(auf.text().contains("c4/4 c#4/4 d4/4 e4/4 | d4/4 db4/4 c4/2"), "{}", auf.text());
        // d-Moll: der Leitton cis, auch abwärts
        let moll = [ton(0.0, 1.0, 62), ton(1.0, 1.0, 65), ton(2.0, 1.0, 69), ton(3.0, 1.0, 62), ton(4.0, 1.0, 70), ton(5.0, 1.0, 61), ton(6.0, 2.0, 62),
                    ton(8.0, 1.0, 69), ton(9.0, 1.0, 65), ton(10.0, 2.0, 62)];
        let m = aus(&moll, "");
        assert_eq!(m.tonart, -1);
        assert!(m.text().contains("c#4/4 d4/2"), "{}", m.text());
        // abwärts bliebe es nach der Melodie ein des -- als Leitton cis
        let ab = [ton(0.0, 1.0, 62), ton(1.0, 1.0, 65), ton(2.0, 1.0, 69), ton(3.0, 1.0, 74), ton(4.0, 1.0, 76), ton(5.0, 1.0, 73), ton(6.0, 2.0, 69),
                  ton(8.0, 1.0, 70), ton(9.0, 1.0, 65), ton(10.0, 2.0, 62)];
        let a = aus(&ab, "");
        assert_eq!(a.tonart, -1);
        assert!(a.text().contains("e5/4 c#5/4 a4/2"), "{}", a.text());
    }

    #[test]
    fn zwei_systeme_und_stimmen() {
        // Melodie oben, Bass unten, dazu oben eine liegende zweite Stimme
        let n = [ton(0.0, 2.0, 72), ton(2.0, 2.0, 74), ton(0.0, 4.0, 64), ton(0.0, 4.0, 48), ton(0.0, 4.0, 55)];
        let s = aus(&n, "");
        assert_eq!(s.systeme(), 2);
        assert_eq!(s.schluessel, vec![Schluessel::Violin, Schluessel::Bass]);
        let t = s.text();
        assert!(t.contains("voice=1\n!mf c5/2 d5/2"), "{}", t);
        assert!(t.contains("voice=2\ne4/1"), "{}", t);
        assert!(t.contains("staff=2 clef=bass\n!mf <c3 g3>/1"), "{}", t);
        // eine Stimme erlaubt: die liegende endet, wo die Melodie weitergeht
        let e = aus(&n, "voices=1 staves=1");
        assert_eq!(e.systeme(), 1);
        assert!(!e.text().contains("voice=2"), "{}", e.text());
        // die hoehere Stimme ist Stimme 1, auch wenn die tiefere frueher einsetzt
        let spaeter = aus(&[ton(0.0, 4.0, 64), ton(1.0, 1.0, 72), ton(2.0, 2.0, 74)], "staves=1");
        assert!(spaeter.text().contains("voice=2\ne4/1"), "{}", spaeter.text());
        // je Spur ein System
        let mut spuren = n;
        spuren[3][4] = 1.0;
        spuren[4][4] = 1.0;
        assert_eq!(aus(&spuren, "staves=tracks").systeme(), 2);
        // Schluessel vorgegeben, der fehlende nach der Lage
        assert_eq!(aus(&spuren, "staves=tracks clefs=alto").schluessel, vec![Schluessel::Alt, Schluessel::Bass]);
    }

    #[test]
    fn rundweg_ueber_die_ereignisse() {
        // Was SCORE_EVENTS liefert, wird wieder dasselbe Stueck
        let mut s = Stueck::neu();
        s.lesen("time=3/4 key=D !f d4/4 f#/8 a {3 b/8 c#5 d} | <a4 d5>/2. | !p e5/8 d c# b4 a/4 | d4/2. |").unwrap();
        let feld: Vec<f64> = s.ereignisse().iter().flatten().copied().collect();
        let z = notieren(&noten_lesen(&feld).unwrap(), &wahl_lesen("time=3/4").unwrap()).unwrap();
        assert_eq!(z.text(), s.text());
    }

    #[test]
    fn stimme_endet_in_der_triole() {
        // die untere Stimme reicht in den naechsten Takt und endet dort in einer Triole
        let s = aus(&[ton(0.0, 4.0, 72), ton(4.0, 0.33, 72), ton(4.33, 0.33, 74), ton(4.67, 0.33, 76), ton(5.0, 3.0, 72),
                      ton(3.0, 1.67, 60), ton(8.0, 4.0, 72), ton(9.0, 3.0, 60)], "staves=1 key=C");
        let mut z = Stueck::neu();
        z.lesen(&s.text()).unwrap();
        assert_eq!(z.ereignisse(), s.ereignisse());
    }

    #[test]
    fn fehler_in_den_angaben() {
        assert!(noten_lesen(&[0.0, 1.0, 60.0]).unwrap_err().contains("5"));
        assert!(noten_lesen(&[0.0, 1.0, 200.0, 80.0, 0.0]).unwrap_err().contains("Ton"));
        assert!(wahl_lesen("grid=12").unwrap_err().contains("grid"));
        assert!(wahl_lesen("staves=3").unwrap_err().contains("staves"));
        assert!(wahl_lesen("farbe=rot").unwrap_err().contains("unbekannt"));
        assert!(wahl_lesen("clefs=treble,mezzo").unwrap_err().contains("clef"));
    }
}
