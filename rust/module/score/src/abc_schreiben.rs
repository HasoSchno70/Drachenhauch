//! Ein Stück als ABC (Standard 2.1): das Gegenstück zu `abc.rs`. Was ABC
//! nicht kennt (Griffbilder, Generalbass, Notenköpfe), bleibt weg.

use crate::modell::*;
use crate::taktart::{self, Taktbild};
use crate::trommel::{self, Form};
use std::collections::BTreeMap;

/// Verzierungen: ABC setzt sie vor die Note.
const ZEICHEN: [(u64, &str); 19] = [
    (STACCATO, "."), (TENUTO, "!tenuto!"), (AKZENT, "!>!"), (MARCATO, "!marcato!"), (FERMATE, "!fermata!"), (TRILLER, "!trill!"), (TRILLERZUG, "!trill!"),
    (TREMOLO[0], "!/!"), (TREMOLO[1], "!//!"), (TREMOLO[2], "!///!"), (ARPEGGIO, "!arpeggio!"), (KEIL, "!wedge!"), (MORDENT, "!lowermordent!"),
    (PRALLER, "!uppermordent!"), (DOPPELSCHLAG, "!turn!"), (DOPPELSCHLAG_UM, "!invertedturn!"), (ABSTRICH, "!downbow!"), (AUFSTRICH, "!upbow!"), (ATEM, "!breath!"),
];

/// Ein Text in Anführungszeichen hat selbst keine.
fn wort(t: &str) -> String { t.replace('"', "'").replace('%', "\\%") }

/// Eine Dauer in Achteln (`2`, `/2`, `3/2`).
fn laenge(d: i64) -> String {
    let (mut a, mut b) = (d, GANZE / 8);
    while b != 0 { (a, b) = (b, a % b); }
    let (oben, unten) = (d / a, GANZE / 8 / a);
    format!("{}{}", if oben == 1 { String::new() } else { oben.to_string() }, if unten == 1 { String::new() } else { format!("/{}", unten) })
}

/// Der Schlüssel und um wie viele Oktaven höher die Noten dann dastehen.
fn schluessel(k: Schluessel) -> (&'static str, i32) {
    match k {
        Schluessel::Violin8 => ("treble-8", 1), Schluessel::ViolinHoch => ("treble+8", -1),
        Schluessel::Bass8 => ("bass-8", 1), Schluessel::BassHoch => ("bass+8", -1),
        Schluessel::Schlagzeug => ("perc", 0),
        Schluessel::Bass | Schluessel::BaritonF | Schluessel::Subbass => ("bass", 0),
        Schluessel::Alt | Schluessel::Tenor | Schluessel::Sopran | Schluessel::Mezzo | Schluessel::Bariton => (k.name(), 0),
        _ => ("treble", 0),
    }
}

fn zeit(t: (i64, i64), bild: &Option<Taktbild>) -> String {
    match taktart::text(t, bild).as_str() { "common" => "C".into(), "cut" => "C|".into(), "free" => "none".into(), t => t.into() }
}

fn tempo(t: Tempo) -> String {
    let (mut a, mut b) = (t.schlag(), GANZE);
    while b != 0 { (a, b) = (b, a % b); }
    format!("{}/{}={}", t.schlag() / a, GANZE / a, zahl(t.zahl))
}

/// Vorzeichen, wie sie im Takt gelten: je Stufe (so liest der Standard) und
/// je Ton. Was beide gleich sehen, steht nicht noch einmal da.
#[derive(Default)]
struct Vorzeichen { stufe: BTreeMap<i32, i32>, ton: BTreeMap<(i32, i32), i32> }

impl Vorzeichen {
    fn text(&mut self, t: &Ton, tonart: i32, oktave: i32, gebunden: bool) -> String {
        let grund = tonart_alter(tonart, t.stufe);
        let ist = t.zeichen();
        let gilt = self.stufe.get(&t.stufe).copied().unwrap_or(grund) == ist && self.ton.get(&(t.stufe, t.oktave)).copied().unwrap_or(grund) == ist;
        let mut s = String::new();
        if !gebunden && (!gilt || t.zeigen != Zeigen::Regel) {
            s.push_str(match ist { -2 => "__", -1 => "_", 1 => "^", 2 => "^^", 8 => "_3/2", 9 => "_/", 10 => "^/", 11 => "^3/2", _ => "=" });
            self.stufe.insert(t.stufe, ist);
            self.ton.insert((t.stufe, t.oktave), ist);
        }
        let (c, o) = (NAMEN[t.stufe as usize], t.oktave + oktave);
        s.push(if o > 4 { c } else { c.to_ascii_uppercase() });
        for _ in 5..o { s.push('\''); }
        for _ in o..4 { s.push(','); }
        s
    }
}

/// Was im System `s` an einer Stelle steht und vor einer Note Platz hat.
fn anweisung(a: &Anweisung) -> String {
    let mut t = String::new();
    if let Some(x) = a.tempo { t.push_str(&format!("[Q:{}]", tempo(x))); }
    if let Some(x) = &a.akkord { t.push_str(&format!("\"{}\"", wort(x))); }
    for (x, vor) in [(&a.ueber, '^'), (&a.unter, '_')] {
        if let Some(x) = x.as_deref().map(|x| ohne_striche(x).0).filter(|x| !x.is_empty()) { t.push_str(&format!("\"{}{}\"", vor, wort(x))); }
    }
    match a.pedal { Some(true) => t.push_str("!ped!"), Some(false) => t.push_str("!ped-up!"), None => {} }
    t
}

/// Ein Teil einer Note im Takt: Beginn, Dauer, das Element und ob es das
/// erste und das letzte Teil von ihm ist.
struct Teil<'a> { start: i64, dauer: i64, e: &'a Element, erstes: bool, letztes: bool }

/// Das Stück als ABC, ein Lied mit `X:1`.
pub fn schreiben(st: &Stueck) -> String {
    let mut klingend = st.clone();
    if klingend.umschreiben(false).is_err() { klingend = st.clone(); }
    let st = &klingend;
    let mut t = String::from("X:1\n");
    for (feld, i) in [("T", 0), ("T", 1), ("C", 2)] {
        if !st.angaben[i].is_empty() { t.push_str(&format!("{}:{}\n", feld, st.angaben[i].replace('%', "\\%"))); }
    }
    t.push_str(&format!("M:{}\nL:1/8\n", zeit((st.zaehler, st.nenner), &st.taktbild)));
    if !st.tempo_zeigen() { t.push_str("%%printtempo 0\n"); }
    t.push_str(&format!("Q:{}\n", tempo(st.tempo)));
    // Die Stimmen: je System die, in denen etwas steht (sonst die erste).
    let systeme: Vec<Vec<usize>> = (0..st.systeme()).map(|s| {
        let v: Vec<usize> = st.stimmen_von(s).filter(|&v| st.laenge_von(v) > 0).collect();
        if v.is_empty() { vec![s * MAX_STIMMEN] } else { v }
    }).collect();
    let stimmen: Vec<usize> = systeme.iter().flatten().copied().collect();
    let nr = |v: usize| stimmen.iter().position(|&w| w == v).unwrap() + 1;
    let instrumente = st.instrumente();
    if stimmen.len() > 1 {
        t.push_str("%%score");
        for i in &instrumente {
            let teile: Vec<String> = systeme[i.systeme.clone()].iter().map(|v| {
                let n: Vec<String> = v.iter().map(|&v| nr(v).to_string()).collect();
                if n.len() > 1 { format!("({})", n.join(" ")) } else { n.join(" ") }
            }).collect();
            t.push_str(&if teile.len() > 1 { format!(" {{{}}}", teile.join(" ")) } else { format!(" {}", teile.join(" ")) });
        }
        t.push('\n');
    }
    for (s, v) in systeme.iter().enumerate() {
        for &v in v {
            t.push_str(&format!("V:{} clef={}", nr(v), schluessel(st.schluessel[s]).0));
            if let Some(i) = instrumente.iter().find(|i| i.systeme.start == s && v == systeme[s][0] && !i.name.name.is_empty()) {
                t.push_str(&format!(" name=\"{}\"", wort(&i.name.name)));
                if !i.name.kurz.is_empty() { t.push_str(&format!(" snm=\"{}\"", wort(&i.name.kurz))); }
            }
            t.push('\n');
        }
    }
    t.push_str(&format!("K:{}\n", tonart_name(st.tonart)));
    let takte = st.takte_bis(st.laenge());
    for (s, alle) in systeme.iter().enumerate() {
        for &v in alle { stimme(&mut t, st, s, v, alle[0] == v, stimmen.len() > 1, nr(v), &takte); }
    }
    for z in st.angaben[5].lines() { t.push_str(&format!("W:{}\n", z.replace('%', "\\%"))); }
    t
}

/// Schlagzeug: jedes Instrument bekommt einen Ton auf seiner Linie -- teilen
/// sich mehrere eine, sagt das Vorzeichen, welches es ist.
fn trommeln(t: &mut String, elemente: &mut [Element]) {
    let mut da: Vec<u8> = elemente.iter().flat_map(|e| &e.koepfe).map(|k| k.ton.trommel).filter(|m| *m > 0).collect();
    da.sort_by_key(|m| (trommel::form(*m) != Form::Normal, *m));
    da.dedup();
    if da.is_empty() { return; }
    t.push_str("%%MIDI channel 10\n");
    let mut tafel: BTreeMap<u8, Ton> = BTreeMap::new();
    for &m in &da {
        let t0 = trommel::ton(m);
        // (ist eine Linie voll, auf der nächsten darüber)
        let frei = (t0.diatonisch()..).flat_map(|d| [0, 1, -1].map(|alter| Ton { stufe: d.rem_euclid(7), oktave: d.div_euclid(7), alter, ..t0 }))
            .find(|n| !tafel.values().any(|b| (b.diatonisch(), b.alter) == (n.diatonisch(), n.alter))).unwrap_or(t0);
        tafel.insert(m, frei);
        t.push_str(&format!("%%MIDI drummap {} {}\n", Vorzeichen::default().text(&frei, 0, 0, false), m));
    }
    for k in elemente.iter_mut().flat_map(|e| e.koepfe.iter_mut()) { if let Some(&a) = tafel.get(&k.ton.trommel) { k.ton = a; } }
}

#[allow(clippy::too_many_arguments)]
fn stimme(t: &mut String, st: &Stueck, s: usize, v: usize, erste: bool, mehrere: bool, nr: usize, takte: &[Takt]) {
    if mehrere { t.push_str(&format!("V:{}\n", nr)); }
    if let Some(p) = st.programme.get(&s).filter(|_| erste) { t.push_str(&format!("%%MIDI program {}\n", p - 1)); }
    let mut elemente = if v < st.stimmen.len() { st.ausgeschrieben(v) } else { Vec::new() };
    trommeln(t, &mut elemente);
    let gabeln: Vec<GabelSpanne> = if erste { st.gabeln(s) } else { Vec::new() };
    // Was vor welcher Note steht; wer erst mitten in ihr käme, steht im Takt
    // noch einmal hinter `&`.
    let mut teile: Vec<Teil> = Vec::new();
    let (mut pos, mut m) = (0, 0);
    for e in &elemente {
        let (ist, soll) = e.tuole.map_or((1, 1), |t| (t.ist, t.soll));
        let mut stuecke = Vec::new();
        let ende = pos + e.dauer;
        let mut a = pos;
        while a < ende {
            while m + 1 < takte.len() && takte[m].ende() <= a { m += 1; }
            let b = if takte[m].ende() > a { ende.min(takte[m].ende()) } else { ende };
            // Eine Pause bleibt ganz, eine Note teilt sich in schreibbare Werte.
            for (_, _, d) in zerlegen((b - a) * ist / soll) { stuecke.push((a, d * soll / ist)); a += d * soll / ist; }
            a = b;
        }
        let n = stuecke.len();
        for (k, (start, dauer)) in stuecke.into_iter().enumerate() { teile.push(Teil { start, dauer, e, erstes: k == 0, letztes: k + 1 == n }); }
        pos = ende;
    }
    let ganze = |i: usize| teile.get(i).and_then(|t| t.e.tuole).map(|t| t.gruppe);
    let mut oktave = schluessel(st.schluessel[s]).1;
    let mut offen_gabel: Option<bool> = None;
    let (mut i, mut zeile) = (0, String::new());
    let mut silben: Vec<Vec<String>> = vec![Vec::new(); MAX_STROPHEN as usize];
    for (m, takt) in takte.iter().enumerate() {
        let tonart = st.tonart_an(takt.start);
        let g = st.grenzen.get(&takt.start).cloned().unwrap_or_default();
        if m == 0 && g.auf { zeile.push_str("|:"); }
        if let Some(x) = g.volta { zeile.push_str(&format!("[{}", durchgaenge(x).iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{}-{}", a, b) }).collect::<Vec<_>>().join(","))); zeile.push(' '); }
        if let Some(x) = g.takt { zeile.push_str(&format!("[M:{}]", zeit(x, &g.taktbild))); }
        if let Some(k) = g.tonart { zeile.push_str(&format!("[K:{}]", tonart_name(k))); }
        if let Some(p) = g.probe.as_ref().filter(|_| erste && s == 0) { zeile.push_str(&format!("[P:{}]", p.replace(']', ")"))); }
        if erste && s == 0 {
            if g.segno { zeile.push_str("!segno!"); }
            if g.coda { zeile.push_str("!coda!"); }
        }
        let mut vz = Vorzeichen::default();
        let schlag = { let (z, n) = st.taktart_an(takt.start); if n >= 8 && z % 3 == 0 { 3 * GANZE / n } else { GANZE / n.min(4) } };
        let anfang = i;
        while let Some(x) = teile.get(i).filter(|x| x.start < takt.ende()) {
            let e = x.e;
            if i > anfang && ((x.start - takt.start) % schlag == 0 || x.dauer >= PPQ || teile[i - 1].dauer >= PPQ) { zeile.push(' '); }
            if erste && !zeile.ends_with(' ') && x.start > takt.start && st.schluessel_wechsel.range((s, x.start)..=(s, x.start)).next().is_some() { zeile.push(' '); }
            if erste {
                let bis = x.start + x.dauer;
                for (_, &k) in st.schluessel_wechsel.range((s, x.start)..(s, bis)) {
                    let (name, o) = schluessel(k);
                    oktave = o;
                    zeile.push_str(&format!("[K:clef={}]", name));
                }
                if let Some(a) = st.anweisungen.get(&(s, x.start)) { zeile.push_str(&anweisung(a)); }
                for q in &gabeln {
                    if offen_gabel.is_some() && q.bis > x.start - takt.laenge && q.bis <= x.start { if let Some(l) = offen_gabel.take() { zeile.push_str(if l { "!<)!" } else { "!>)!" }); } }
                    if q.von >= x.start && q.von < bis { zeile.push_str(if q.lauter { "!<(!" } else { "!>(!" }); offen_gabel = Some(q.lauter); }
                }
            }
            if let Some(w) = e.staerke.filter(|_| x.erstes) { zeile.push_str(&format!("!{}!", staerke_name(w))); }
            if let Some(tu) = e.tuole.filter(|_| i.checked_sub(1).and_then(ganze) != ganze(i)) {
                let r = (i..teile.len()).take_while(|&j| ganze(j) == ganze(i)).count();
                zeile.push_str(&format!("({}:{}:{}", tu.ist, tu.soll, r));
            }
            let vorschlaege = |nach: bool, zeile: &mut String, vz: &mut Vorzeichen| {
                let mut da = e.vorschlaege.iter().filter(|g| g.nach == nach).peekable();
                let Some(v) = da.peek() else { return };
                zeile.push_str(if v.schraeg { "{/" } else { "{" });
                for k in da.flat_map(|g| &g.koepfe) { zeile.push_str(&vz.text(&k.ton, tonart, oktave, false)); }
                zeile.push('}');
            };
            if x.erstes { vorschlaege(false, &mut zeile, &mut vz); }
            for (bit, name) in ZEICHEN {
                if e.artikel & bit != 0 && (if bit & AM_ENDE != 0 { x.letztes } else { x.erstes || bit & AN_ALLEN != 0 }) { zeile.push_str(name); }
            }
            if x.erstes {
                for f in e.finger.iter().filter(|f| **f <= 5) { zeile.push_str(&format!("!{}!", f)); }
                for _ in 0..e.legato_auf { zeile.push('('); }
            }
            let geschrieben = e.tuole.map_or(x.dauer, |t| x.dauer * t.ist / t.soll);
            let l = laenge(geschrieben);
            let vor = i.checked_sub(1).map(|j| &teile[j]);
            // (ein gebundener Ton behält sein Vorzeichen; stehen zwei auf einer Linie, braucht es jeder)
            let allein = |k: &Kopf| e.koepfe.iter().filter(|p| p.ton.diatonisch() == k.ton.diatonisch()).count() == 1;
            let gebunden = |k: &Kopf| allein(k) && (!x.erstes || vor.is_some_and(|v| v.e.koepfe.iter().any(|p| p.bogen && p.ton.klang() == k.ton.klang() && p.ton.diatonisch() == k.ton.diatonisch())));
            let weiter = !x.erstes || e.fortsetzung_von(vor.map(|v| v.e));
            let bogen = |k: &Kopf| if k.bogen || !x.letztes { "-" } else { "" };
            match e.koepfe.as_slice() {
                [] if !e.unsichtbar && x.start == takt.start && x.dauer == takt.laenge && !st.eigene_laenge(takt.start, takt.laenge) => zeile.push('Z'),
                [] => { zeile.push(if e.unsichtbar { 'x' } else { 'z' }); zeile.push_str(&l); }
                [k] => { zeile.push_str(&vz.text(&k.ton, tonart, oktave, gebunden(k))); zeile.push_str(&l); zeile.push_str(bogen(k)); }
                alle => {
                    zeile.push('[');
                    for k in alle { zeile.push_str(&vz.text(&k.ton, tonart, oktave, gebunden(k))); zeile.push_str(bogen(k)); }
                    zeile.push(']');
                    zeile.push_str(&l);
                }
            }
            if x.letztes {
                for _ in 0..e.legato_zu { zeile.push(')'); }
                vorschlaege(true, &mut zeile, &mut vz);
            }
            if !e.koepfe.is_empty() {
                for (n, w) in silben.iter_mut().enumerate() {
                    w.push(match e.silbe(n as u8) {
                        _ if weiter => "_".into(),
                        Some(s) if s.melisma() => "_".into(),
                        Some(s) => s.text.replace('-', "\u{2011}").replace(['\u{203f}', ' '], "~").replace('%', "\\%") + if s.trenn { "-" } else { "" },
                        None => "*".into(),
                    });
                }
            }
            i += 1;
        }
        if i == anfang { zeile.push_str(if erste { if st.eigene_laenge(takt.start, takt.laenge) { "z" } else { "Z" } } else { "x" }); if zeile.ends_with(['x', 'z']) { zeile.push_str(&laenge(takt.laenge)); } }
        // Was mitten in einer Note steht: noch einmal durch den Takt, unsichtbar.
        if erste {
            let mut p = takt.start;
            let mut neben = String::new();
            for (&(_, q), a) in st.anweisungen.range((s, takt.start)..(s, takt.ende())) {
                let (a, q) = (anweisung(a), takt.start + (q - takt.start) / KUERZESTE * KUERZESTE);
                if a.is_empty() || teile[anfang..i].iter().any(|x| x.start == q) || i == anfang && q == takt.start { continue; }
                if q > p { neben.push_str(&format!("x{} ", laenge(q - p))); }
                neben.push_str(&a);
                p = q;
            }
            if !neben.is_empty() { zeile.push_str(&format!(" & {}x{}", neben, laenge(takt.ende() - p))); }
        }
        let n = st.grenzen.get(&takt.ende()).cloned().unwrap_or_default();
        let schluss = m + 1 == takte.len();
        if erste && s == 0 {
            for (da, w) in [(n.zur_coda, "!dacoda!"), (n.fine, "!fine!"), (n.sprung == Some(Sprung::DaCapo), "!D.C.!"), (n.sprung == Some(Sprung::DalSegno), "!D.S.!")] { if da { zeile.push_str(w); } }
        }
        zeile.push_str(match (n.zu, n.auf && !schluss, n.strich) {
            (true, true, _) => " :: ", (true, false, _) => " :| ", (false, true, _) => " |: ",
            (_, _, Strich::Einfach) if n.volta_zu && !schluss => " || ",
            (_, _, Strich::Einfach) => if schluss { " |] " } else { " | " },
            (_, _, Strich::Doppelt) => " || ", (_, _, Strich::Schluss) => " |] ",
            (_, _, Strich::Unsichtbar) => " [|] ",
            _ => " .| ",
        });
        if (m + 1) % 4 == 0 || schluss {
            t.push_str(zeile.trim_end());
            t.push('\n');
            zeile.clear();
            for w in silben.iter_mut() {
                if w.iter().any(|w| !matches!(w.as_str(), "*" | "_")) || w.contains(&"_".to_string()) && w.iter().any(|w| w != "_" && w != "*") {
                    while w.last().is_some_and(|l| l == "*") { w.pop(); }
                    t.push_str(&format!("w: {}\n", w.join(" ").replace("- ", "-")));
                }
                w.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abc;

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap_or_else(|e| panic!("{}: {}", t, e)); s }

    #[test]
    fn rundweg() {
        let mut fehler = String::new();
        for t in [
            "time=3/4 key=D tempo=96 title=\"Lied\" composer=\"Ich\" c#4/4 d5/8 f# e/16 c c# c | c4/2. | r/2. | <c4 e g>/4 r/8 d#4/4. |",
            "time=6/8 key=Bb bb4/8 a g f4/4. | {3 c5/8 d e} {3:2 f/4 e/8} f/4 |",
            "c5/4-. d-> e-fermata f-tr | c/8( d e f) {grace/ d} g/4 {grace b4/16 c5} a/4 | !p c/4 d !f e f ||",
            "title=\"Mond 5%\" c5/1 | text=\"2. Der Mond 100% rund\" text=\"\" text=\"3. Ende\"",
            "|: c5/1 | [1 d/1 :| [2 e/1 ] || mark=\"B\" f/1 | segno g/1 | fine a/1 | ds",
            "lyrics=\"Al-le mei-ne _ Ent-chen\" lyrics2=\"zwei\" c5/4 d e f | g a/2.~ | a/1 | b/4 b b b |",
            "\"Am\" c5/2 above=\"dolce\" below=\"leise\" e | \"C\" \"G7\"@2 c/1 | tempo=60 d/1 |",
            "part=\"Floete\" abbr=\"Fl.\" program=74 c5/1 | d | staff=2 part=\"Klavier\" voice=1 e5/1 | f | voice=2 c5/2 d | e/1 | staff=3 clef=bass c3/1 | c |",
            "key=D clef=percussion <bd hh>/4 <sn hh> ss/8 hho x75 bd | rd/4 rdb cl th | <bd x60 x61 x62 x63>/1 |",
            "clef=treble8vb c4/4 e3 c d | clef=bass c3/1 |",
            "time=4/4 partial=1/4 c5/4 | d/1 | e/2. |",
            "time=common c+5/4 c#+ cb+ c | time=3/4 key=G f/4 f f# |",
            "c5/4~ c/8 d~ d/2 | <c4 c#>/8~ <c c#>/2.. | <c4 e~>/2 <c e> | c5/1~ | c/1 |",
        ] {
            let a = schreiben(&stueck(t));
            let soll = stueck(&stueck(t).text()).text();
            match abc::lesen(&a, 0) {
                Ok(z) if z.text() == soll => {}
                Ok(z) => fehler.push_str(&format!("\n{}\n{}--- ist\n{}--- soll\n{}", t, a, z.text(), soll)),
                Err(e) => fehler.push_str(&format!("\n{}\n{}--- {}\n", t, a, e)),
            }
        }
        assert!(fehler.is_empty(), "{}", fehler);
        let a = schreiben(&stueck("clef=percussion sn/2 ss"));
        assert!(a.ends_with("drummap c 38\n%%MIDI drummap ^c 37\nc4 ^c4 |]\n"), "{}", a);
    }
}
