//! Der Satz: aus dem Stück ein Notenbild. Alles in Linienabständen, y nach
//! unten, y = 0 an der Oberkante des höchsten Zeichens.
//!
//! Der Weg: (1) jede Stimme in geschriebene Teile zerlegen (am Taktstrich
//! und in schreibbare Werte, übergebunden), bis zum Ende des Stücks füllen,
//! alle Stimmen nach der Zeit mischen; (2) Vorzeichen nach Tonart und Takt;
//! (3) Balkengruppen je Stimme und Halsrichtung (mehrstimmig: erste Stimme
//! oben, zweite unten); (4) Spalten über alle Stimmen, Breiten nach der
//! Dauer bis zur nächsten Spalte, Zeilenumbruch nach Takten, strecken;
//! (5) je System ausgeben und die Systeme untereinander legen.

use crate::glyphen::{self as gl, Glyphe, GROESSE, OBERLAENGE, S};
use crate::modell::{zerlegen, Element, Stueck, Ton, Tuole, GANZE, PPQ};

const LINIE: f64 = 0.13;
const HALS: f64 = 0.12;
const TAKTSTRICH: f64 = 0.16;
const SCHLUSSSTRICH: f64 = 0.5;
const HILFSLINIE: f64 = 0.16;
const BALKEN: f64 = 0.5;
const BALKEN_ABSTAND: f64 = 0.75;
const HALS_LAENGE: f64 = 3.5;
const KLAMMER: f64 = 0.11;
/// Platz nach dem Taktstrich bzw. dem Kopf der Zeile.
const RAND: f64 = 1.0;
/// Breite eines Takts mit Ganztaktpause.
const GANZTAKT: f64 = 6.0;
/// Mindestabstand der obersten Linien zweier Systeme.
const SYSTEM_ABSTAND: f64 = 10.0;

/// Was der Satz liefert -- die Felder gehen so, wie sie sind, ans Programm.
#[derive(Default)]
pub struct Satz {
    /// Zeichen, Code, x, y, Größe, Schrift (0 Noten, 1 Text).
    pub glyphen: Vec<[f64; 5]>,
    /// x1, y1, x2, y2, Dicke.
    pub linien: Vec<[f64; 5]>,
    /// Dreiecke.
    pub dreiecke: Vec<[f64; 6]>,
    pub hoehe: f64,
    /// Je Spalte: Schlag von, bis, x von, bis, oben, unten.
    pub spalten: Vec<[f64; 6]>,
}

impl Satz {
    /// x, oben, unten des Spielkopfs bei Schlag `beat`.
    pub fn cursor(&self, beat: f64) -> [f64; 3] {
        let Some(erste) = self.spalten.first() else { return [0.0, 0.0, self.hoehe] };
        if beat <= erste[0] { return [erste[2], erste[4], erste[5]]; }
        for s in &self.spalten {
            if beat >= s[0] && beat < s[1] {
                let anteil = (beat - s[0]) / (s[1] - s[0]);
                return [s[2] + anteil * (s[3] - s[2]), s[4], s[5]];
            }
        }
        let l = self.spalten.last().unwrap();
        [l[3], l[4], l[5]]
    }
}

/// Ein Kopf eines geschriebenen Teils.
#[derive(Clone, Debug)]
pub(crate) struct TKopf {
    pub ton: Ton,
    /// Haltebogen zum Kopf gleicher Höhe im nächsten Teil der Stimme.
    pub bogen: bool,
    /// Fortsetzung eines Haltebogens.
    pub fortsetzung: bool,
    /// Das sichtbare Vorzeichen.
    pub vorzeichen: Option<i32>,
    /// Lage: Stufen über der untersten Linie.
    pub p: i32,
    /// Auf der anderen Seite des Halses (Sekunde im Akkord).
    versetzt: bool,
    /// Spalte des Vorzeichens, 0 am Kopf.
    vz_spalte: usize,
}

/// Ein geschriebenes Zeichen: Note, Akkord oder Pause einer Stimme.
#[derive(Clone, Debug)]
pub(crate) struct Teil {
    pub start: i64,
    /// Klingende Dauer.
    pub dauer: i64,
    /// Grundwert (ohne Punkte) in Ticks, geschrieben.
    pub wert: i64,
    pub punkte: u8,
    /// Aufsteigend; leer = Pause.
    pub koepfe: Vec<TKopf>,
    pub staerke: Option<u8>,
    pub ganztakt: bool,
    pub stimme: usize,
    pub tuole: Option<Tuole>,
    pub unsichtbar: bool,
    /// Der nächste Teil derselben Stimme (Stelle im gemischten Feld).
    pub naechster: Option<usize>,
    // ---- vom Satz
    /// Im Takt erklingen mehrere Stimmen: Hälse nach der Stimme.
    mehr: bool,
    hals_oben: bool,
    gruppe: Option<usize>,
    /// Linke Kante der Köpfe auf der gewohnten Seite des Halses.
    x: f64,
    /// Nach rechts gerückt, weil eine andere Stimme zu nah ist.
    verschub: f64,
    /// Eine Pause, die einer anderen Stimme ausweicht (ganze Linienabstände).
    pause_dy: f64,
    system: usize,
    hals_ende: f64,
    /// Breiten der Spalten der Vorzeichen, die erste am Akkord.
    vz_breiten: Vec<f64>,
}

fn y_von(p: i32) -> f64 { 4.0 - p as f64 / 2.0 }

impl Teil {
    fn neu(start: i64, dauer: i64, wert: i64, punkte: u8, koepfe: Vec<TKopf>, e: &Element, stimme: usize, ganztakt: bool) -> Teil {
        Teil { start, dauer, wert, punkte, koepfe, staerke: None, ganztakt, stimme, tuole: e.tuole, unsichtbar: e.unsichtbar,
               naechster: None, mehr: false, hals_oben: false, gruppe: None, x: 0.0, verschub: 0.0, pause_dy: 0.0, system: 0,
               hals_ende: 0.0, vz_breiten: vec![] }
    }
    pub fn pause(&self) -> bool { self.koepfe.is_empty() }
    fn sichtbar(&self) -> bool { !self.unsichtbar }
    fn kopf(&self) -> Glyphe {
        if self.wert >= GANZE { gl::KOPF_GANZ } else if self.wert >= GANZE / 2 { gl::KOPF_HOHL } else { gl::KOPF_SCHWARZ }
    }
    /// Zahl der Balken bzw. Fähnchen: Achtel 1, Sechzehntel 2 …
    fn balken(&self) -> i32 {
        let mut n = 0;
        let mut w = self.wert;
        while w <= PPQ / 2 { n += 1; w *= 2; }
        n
    }
    fn hat_hals(&self) -> bool { !self.pause() && self.wert < GANZE }
    fn hals_x(&self) -> f64 {
        if self.hals_oben { self.x + self.kopf().b() - HALS / 2.0 } else { self.x + HALS / 2.0 }
    }
    fn kopf_x(&self, k: &TKopf) -> f64 {
        let kb = self.kopf().b();
        if !k.versetzt { self.x } else if self.hals_oben { self.x + kb - HALS } else { self.x - kb + HALS }
    }
    fn links(&self) -> f64 { self.koepfe.iter().map(|k| self.kopf_x(k)).fold(self.x, f64::min) }
    fn rechts(&self) -> f64 {
        if self.pause() { return self.x + self.pausen_glyphe().0.b(); }
        self.koepfe.iter().map(|k| self.kopf_x(k)).fold(self.x, f64::max) + self.kopf().b()
    }
    fn p_unten(&self) -> i32 { self.koepfe.first().map(|k| k.p).unwrap_or(4) }
    fn p_oben(&self) -> i32 { self.koepfe.last().map(|k| k.p).unwrap_or(4) }
    /// Die Höhe des Kopfs, der dem Ende des Halses am nächsten liegt.
    fn y_nah(&self) -> f64 { if self.hals_oben { y_von(self.p_oben()) } else { y_von(self.p_unten()) } }
    fn y_fern(&self) -> f64 { if self.hals_oben { y_von(self.p_unten()) } else { y_von(self.p_oben()) } }
    /// Platz links der gewohnten Kopfspalte: versetzte Köpfe und Vorzeichen.
    fn vor(&self) -> f64 {
        let versetzt = if !self.hals_oben && self.koepfe.iter().any(|k| k.versetzt) { self.kopf().b() - HALS } else { 0.0 };
        let vz: f64 = if self.vz_breiten.is_empty() { 0.0 } else {
            0.2 + self.vz_breiten.iter().sum::<f64>() + 0.12 * (self.vz_breiten.len() - 1) as f64 + 0.05
        };
        versetzt + vz
    }
    /// Die Pause: Zeichen, Lage, Bezugspunkt. Mehrstimmig rückt die obere
    /// Stimme hinauf, die untere hinunter.
    fn pausen_glyphe(&self) -> (Glyphe, f64, f64) {
        let (g, y, b) = match self.wert {
            w if w >= GANZE => (gl::PAUSE_1, 1.0, gl::PAUSE_1.oben),
            w if w >= GANZE / 2 => (gl::PAUSE_2, 2.0, gl::PAUSE_2.unten),
            w if w >= GANZE / 4 => (gl::PAUSE_4, 2.0, 500.0),
            w if w >= GANZE / 8 => (gl::PAUSE_8, 2.0, 500.0),
            w if w >= GANZE / 16 => (gl::PAUSE_16, 2.0, 500.0),
            w if w >= GANZE / 32 => (gl::PAUSE_32, 2.0, 500.0),
            _ => (gl::PAUSE_64, 2.0, 500.0),
        };
        let schub = if !self.mehr { 0.0 } else if self.wert >= GANZE / 2 { 1.0 } else { 2.0 };
        let dy = if self.stimme % 2 == 0 { -schub } else { schub };
        (g, y + dy + self.pause_dy, b)
    }
}

/// (1) Die Teile einer Stimme: am Taktstrich geteilt, in schreibbare Werte
/// zerlegt, bis `ende` gefüllt (der angebrochene Takt mit Pausen, weitere
/// Takte der ersten Stimme mit Ganztaktpausen, anderer Stimmen unsichtbar),
/// Haltebögen nur zwischen gleichen Tönen.
fn teile_einer_stimme(st: &Stueck, v: usize, ende: i64) -> Vec<Teil> {
    let tl = st.takt_laenge();
    let unten = st.schluessel.unten();
    let mut v_teile: Vec<Teil> = Vec::new();
    let mut pos = 0i64;
    let mut elemente: Vec<Element> = st.stimmen[v].clone();
    let laenge = st.laenge_von(v);
    if laenge < ende {
        let pause = |d: i64, unsichtbar: bool| Element { koepfe: vec![], dauer: d, staerke: None, tuole: None, unsichtbar };
        let mut rest = ende - laenge;
        if laenge % tl != 0 {
            let d = (tl - laenge % tl).min(rest);
            elemente.push(pause(d, false));
            rest -= d;
        }
        if rest > 0 { elemente.push(pause(rest, v > 0)); }
    }
    for e in &elemente {
        let mut rest = e.dauer;
        let mut erstes = true;
        while rest > 0 {
            let tende = (pos / tl + 1) * tl;
            let seg = rest.min(tende - pos);
            rest -= seg;
            let st_hier = if erstes { e.staerke } else { None };
            if e.koepfe.is_empty() && pos % tl == 0 && seg == tl {
                let mut t = Teil::neu(pos, tl, GANZE, 0, vec![], e, v, true);
                t.staerke = st_hier;
                v_teile.push(t);
                pos += seg;
                erstes = false;
                continue;
            }
            // In einer Triole steht die geschriebene Dauer (ein Wert).
            let werte = match e.tuole {
                Some(tu) => zerlegen(seg * tu.ist / tu.soll).into_iter().map(|(w, p, d)| (w, p, d * tu.soll / tu.ist)).collect(),
                None => zerlegen(seg),
            };
            let n = werte.len();
            for (k, (w, punkte, d)) in werte.into_iter().enumerate() {
                let letztes = rest == 0 && k + 1 == n;
                let tk = e.koepfe.iter().map(|kp| TKopf {
                    ton: kp.ton, bogen: !letztes || kp.bogen, fortsetzung: false, vorzeichen: None,
                    p: kp.ton.diatonisch() - unten, versetzt: false, vz_spalte: 0,
                }).collect();
                let mut t = Teil::neu(pos, d, w, punkte, tk, e, v, false);
                t.staerke = if erstes { st_hier } else { None };
                v_teile.push(t);
                erstes = false;
                pos += d;
            }
        }
    }
    for i in 0..v_teile.len() {
        let naechste: Vec<i32> = v_teile.get(i + 1).map(|n| n.koepfe.iter().map(|k| k.ton.midi()).collect()).unwrap_or_default();
        for k in v_teile[i].koepfe.iter_mut() {
            if !naechste.contains(&k.ton.midi()) { k.bogen = false; }
        }
        let gebunden: Vec<i32> = v_teile[i].koepfe.iter().filter(|k| k.bogen).map(|k| k.ton.midi()).collect();
        if i + 1 < v_teile.len() {
            for k in v_teile[i + 1].koepfe.iter_mut() { k.fortsetzung = gebunden.contains(&k.ton.midi()); }
        }
    }
    v_teile
}

/// (1) Die Teile aller Stimmen, nach (Beginn, Stimme) gemischt; `naechster`
/// zeigt auf den Teil danach in derselben Stimme.
pub(crate) fn teile(st: &Stueck) -> Vec<Teil> {
    let tl = st.takt_laenge();
    let ende = st.takte() * tl;
    let mut alle: Vec<Teil> = Vec::new();
    let mut stimmen_folge: Vec<Vec<usize>> = Vec::new();
    for v in 0..st.stimmen.len() {
        if v > 0 && st.stimmen[v].is_empty() { stimmen_folge.push(vec![]); continue; }
        let tv = teile_einer_stimme(st, v, ende);
        let a = alle.len();
        stimmen_folge.push((a..a + tv.len()).collect());
        alle.extend(tv);
    }
    let mut ordnung: Vec<usize> = (0..alle.len()).collect();
    ordnung.sort_by_key(|&i| (alle[i].start, alle[i].stimme, i));
    let mut neu_stelle = vec![0usize; alle.len()];
    for (neu, &alt) in ordnung.iter().enumerate() { neu_stelle[alt] = neu; }
    for folge in &stimmen_folge {
        for w in folge.windows(2) { alle[w[0]].naechster = Some(neu_stelle[w[1]]); }
    }
    let mut gemischt: Vec<Option<Teil>> = alle.into_iter().map(Some).collect();
    ordnung.iter().map(|&i| gemischt[i].take().unwrap()).collect()
}

/// (2) Sichtbare Vorzeichen: die Tonart gilt, ein Zeichen gilt bis zum
/// Taktende in seiner Oktave (für alle Stimmen); eine übergebundene
/// Fortsetzung zeigt keins. Im Akkord stehen sie in Spalten, von oben
/// gefüllt: zwei teilen sich eine Spalte erst ab einer Sexte Abstand.
pub(crate) fn vorzeichen(st: &Stueck, teile: &mut [Teil]) {
    let tl = st.takt_laenge();
    let mut takt = -1;
    let mut stand: std::collections::HashMap<i32, i32> = Default::default();
    for t in teile.iter_mut() {
        if t.start / tl != takt {
            takt = t.start / tl;
            stand.clear();
        }
        for k in t.koepfe.iter_mut() {
            let d = k.ton.diatonisch();
            let gilt = *stand.get(&d).unwrap_or(&crate::modell::tonart_alter(st.tonart, k.ton.stufe));
            if k.fortsetzung { continue; }
            if k.ton.alter != gilt || k.ton.aufloesung { k.vorzeichen = Some(k.ton.alter); }
            stand.insert(d, k.ton.alter);
        }
        let mut spalten: Vec<Vec<i32>> = Vec::new();
        let mut breiten: Vec<f64> = Vec::new();
        for k in t.koepfe.iter_mut().rev() {
            let Some(v) = k.vorzeichen else { continue };
            let c = spalten.iter().position(|sp| sp.iter().all(|&q| (q - k.p).abs() >= 6)).unwrap_or(spalten.len());
            if c == spalten.len() { spalten.push(vec![]); breiten.push(0.0); }
            spalten[c].push(k.p);
            breiten[c] = breiten[c].max(vz_glyphe(v).0.b());
            k.vz_spalte = c;
        }
        t.vz_breiten = breiten;
    }
}

/// Die Länge einer Balkengruppe: ein Schlag, in zusammengesetzten Takten
/// eine punktierte Viertel, im Alla breve eine Halbe.
fn balken_einheit(st: &Stueck) -> i64 {
    if st.nenner == 8 && st.zaehler % 3 == 0 { 3 * GANZE / 8 }
    else if st.nenner == 2 { GANZE / 2 }
    else { GANZE / st.nenner }
}

/// Hals nach oben, wenn die tiefste Note weiter unter der Mittellinie liegt
/// als die höchste darüber.
fn nach_oben(hoechste: i32, tiefste: i32) -> bool { 4 - tiefste > hoechste - 4 }

/// In welchen Takten mehrere Stimmen sichtbar sind.
fn mehrstimmig(st: &Stueck, teile: &mut [Teil]) {
    let tl = st.takt_laenge();
    let mut stimmen: std::collections::HashMap<i64, std::collections::HashSet<usize>> = Default::default();
    for t in teile.iter() {
        if t.sichtbar() { stimmen.entry(t.start / tl).or_default().insert(t.stimme); }
    }
    for t in teile.iter_mut() { t.mehr = stimmen.get(&(t.start / tl)).is_some_and(|s| s.len() > 1); }
}

/// (3) Balkengruppen je Stimme: aufeinanderfolgende Achtel und kürzere im
/// selben Schlag; in 4/4 werden zwei volle Achtel-Schläge einer Takthälfte
/// eins. Danach die Halsrichtung (mehrstimmig nach der Stimme, sonst nach
/// der weitesten Note) und die Sekunden im Akkord.
fn balken_gruppen(st: &Stueck, teile: &mut [Teil]) -> Vec<Vec<usize>> {
    let tl = st.takt_laenge();
    let einheit = balken_einheit(st);
    let mut gruppen: Vec<Vec<usize>> = Vec::new();
    let schlag = |t: &Teil| (t.start / tl, (t.start % tl) / einheit);
    let stimmen = teile.iter().map(|t| t.stimme).max().unwrap_or(0) + 1;
    for v in 0..stimmen {
        let folge: Vec<usize> = (0..teile.len()).filter(|&i| teile[i].stimme == v).collect();
        let mut jetzt: Vec<usize> = Vec::new();
        let mut eigene: Vec<Vec<usize>> = Vec::new();
        for &i in &folge {
            let kandidat = !teile[i].pause() && teile[i].sichtbar() && teile[i].balken() >= 1;
            let passt = kandidat && jetzt.last().is_some_and(|&l| schlag(&teile[l]) == schlag(&teile[i])
                && teile[l].tuole.map(|t| t.gruppe) == teile[i].tuole.map(|t| t.gruppe));
            if !passt {
                if jetzt.len() >= 2 { eigene.push(std::mem::take(&mut jetzt)); }
                jetzt.clear();
            }
            if kandidat { jetzt.push(i); }
        }
        if jetzt.len() >= 2 { eigene.push(jetzt); }
        // 4/4: Achtel-Paare einer Takthälfte zusammen (zwei Gruppen, je ein
        // voller Schlag aus genau zwei Achteln, keine Triolen).
        if st.zaehler == 4 && st.nenner == 4 {
            let achtelpaar = |g: &Vec<usize>, t: &[Teil]| g.len() == 2
                && g.iter().all(|&i| t[i].wert == PPQ / 2 && t[i].punkte == 0 && t[i].tuole.is_none())
                && t[g[0]].start % PPQ == 0;
            let mut neu: Vec<Vec<usize>> = Vec::new();
            for g in eigene {
                if let Some(l) = neu.last_mut() {
                    let a = l[0];
                    if achtelpaar(l, teile) && achtelpaar(&g, teile) && teile[a].start % (2 * PPQ) == 0
                        && teile[g[0]].start == teile[a].start + PPQ {
                        l.extend(g);
                        continue;
                    }
                }
                neu.push(g);
            }
            eigene = neu;
        }
        gruppen.extend(eigene);
    }
    for t in teile.iter_mut() {
        t.hals_oben = if t.mehr { t.stimme % 2 == 0 } else { nach_oben(t.p_oben(), t.p_unten()) };
    }
    for (k, g) in gruppen.iter().enumerate() {
        let oben = if teile[g[0]].mehr { teile[g[0]].stimme % 2 == 0 } else {
            let hoch = g.iter().map(|&i| teile[i].p_oben()).max().unwrap();
            let tief = g.iter().map(|&i| teile[i].p_unten()).min().unwrap();
            nach_oben(hoch, tief)
        };
        for &i in g {
            teile[i].gruppe = Some(k);
            teile[i].hals_oben = oben;
        }
    }
    for t in teile.iter_mut() { versetzen(t); }
    gruppen
}

/// Sekunden im Akkord: von der Seite des Kopfs her (Hals oben: von unten)
/// kommt jeder Kopf, der eine Stufe über bzw. unter einem nicht versetzten
/// liegt, auf die andere Seite des Halses.
fn versetzen(t: &mut Teil) {
    let n = t.koepfe.len();
    for k in t.koepfe.iter_mut() { k.versetzt = false; }
    if n < 2 { return; }
    if t.hals_oben {
        for i in 1..n {
            if t.koepfe[i].p - t.koepfe[i - 1].p == 1 && !t.koepfe[i - 1].versetzt { t.koepfe[i].versetzt = true; }
        }
    } else {
        for i in (0..n - 1).rev() {
            if t.koepfe[i + 1].p - t.koepfe[i].p == 1 && !t.koepfe[i + 1].versetzt { t.koepfe[i].versetzt = true; }
        }
    }
}

/// Grundabstand nach der Dauer: wächst langsamer als die Dauer.
fn abstand(d: i64) -> f64 { 1.2 + 2.0 * (d as f64 / PPQ as f64).powf(0.6) }

/// Das Zeichen und sein Bezugspunkt (Einheiten über der Grundlinie) für ein
/// Vorzeichen.
fn vz_glyphe(alter: i32) -> (Glyphe, f64) {
    match alter {
        -2 => (gl::DOPPEL_BE, 134.0),
        -1 => (gl::BE, 134.0),
        1 => (gl::KREUZ, gl::KREUZ.mitte()),
        2 => (gl::DOPPELKREUZ, gl::DOPPELKREUZ.mitte()),
        _ => (gl::AUFLOESUNG, gl::AUFLOESUNG.mitte()),
    }
}

/// Die Ausgabe eines Systems, mit seiner Ausdehnung nach oben und unten.
struct Ausgabe {
    g: Vec<[f64; 5]>,
    l: Vec<[f64; 5]>,
    d: Vec<[f64; 6]>,
    oben: f64,
    unten: f64,
}

impl Ausgabe {
    fn neu() -> Ausgabe { Ausgabe { g: vec![], l: vec![], d: vec![], oben: 0.0, unten: 4.0 } }
    fn y(&mut self, y: f64) { self.oben = self.oben.min(y); self.unten = self.unten.max(y); }

    /// Ein Zeichen mit der linken Kante der Tinte bei `x` und dem Punkt
    /// `bezug` (Einheiten über der Grundlinie) bei `y`.
    fn glyphe(&mut self, z: Glyphe, x: f64, y: f64, bezug: f64) {
        self.g.push([z.code as f64, x - z.links / S, y + (bezug - OBERLAENGE) / S, GROESSE, 0.0]);
        self.y(y - (z.oben - bezug) / S);
        self.y(y + (bezug - z.unten) / S);
    }
    /// Ein Textzeichen, mittig bei (x, y), `hoehe` hoch.
    fn text(&mut self, c: char, x: f64, y: f64, hoehe: f64) {
        self.g.push([c as u32 as f64, x, y, hoehe, 1.0]);
        self.y(y - hoehe / 2.0);
        self.y(y + hoehe / 2.0);
    }
    fn linie(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, dicke: f64) {
        self.l.push([x1, y1, x2, y2, dicke]);
        self.y(y1);
        self.y(y2);
    }
    fn dreieck(&mut self, a: (f64, f64), b: (f64, f64), c: (f64, f64)) {
        self.d.push([a.0, a.1, b.0, b.1, c.0, c.1]);
        self.y(a.1);
        self.y(b.1);
        self.y(c.1);
    }
    fn viereck(&mut self, a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) {
        self.dreieck(a, b, c);
        self.dreieck(a, c, d);
    }
    /// Die Fläche zwischen zwei Kurven gleicher Teilung (Bögen, Fähnchen).
    fn streifen(&mut self, a: &[(f64, f64)], b: &[(f64, f64)]) {
        for k in 0..a.len() - 1 {
            self.viereck(a[k], a[k + 1], b[k + 1], b[k]);
        }
    }
    fn punkt(&mut self, x: f64, y: f64, r: f64) {
        let n = 12;
        for k in 0..n {
            let w0 = k as f64 / n as f64 * std::f64::consts::TAU;
            let w1 = (k + 1) as f64 / n as f64 * std::f64::consts::TAU;
            self.dreieck((x, y), (x + r * w0.cos(), y + r * w0.sin()), (x + r * w1.cos(), y + r * w1.sin()));
        }
    }
}

/// Punkte einer kubischen Bezierkurve.
fn bezier(p: [(f64, f64); 4], n: usize) -> Vec<(f64, f64)> {
    (0..=n).map(|k| {
        let t = k as f64 / n as f64;
        let u = 1.0 - t;
        let a = u * u * u;
        let b = 3.0 * u * u * t;
        let c = 3.0 * u * t * t;
        let d = t * t * t;
        (a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0, a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1)
    }).collect()
}

/// Ein Haltebogen von x1 bis x2 auf Höhe y, `s` = +1 nach unten gewölbt.
fn haltebogen(a: &mut Ausgabe, x1: f64, x2: f64, y: f64, s: f64) {
    let l = (x2 - x1).max(0.5);
    let h = (0.12 * l + 0.25).clamp(0.35, 0.9);
    let aussen = bezier([(x1, y), (x1 + l / 4.0, y + s * h * 4.0 / 3.0), (x2 - l / 4.0, y + s * h * 4.0 / 3.0), (x2, y)], 16);
    let hi = h - 0.16;
    let innen = bezier([(x1, y), (x1 + l / 4.0, y + s * hi * 4.0 / 3.0), (x2 - l / 4.0, y + s * hi * 4.0 / 3.0), (x2, y)], 16);
    a.streifen(&aussen, &innen);
}

/// Fähnchen am Hals bei x (Mitte), Ende `ey`; `oben`: Hals nach oben, die
/// Fähnchen hängen nach unten.
fn faehnchen(a: &mut Ausgabe, x: f64, ey: f64, oben: bool, anzahl: i32) {
    let s = if oben { 1.0 } else { -1.0 };
    let x0 = x - HALS / 2.0;
    for k in 0..anzahl {
        let y0 = ey + s * k as f64 * 0.75;
        let p = |dx: f64, dy: f64| (x0 + dx, y0 + s * dy);
        let aussen = bezier([p(0.0, 0.0), p(0.15, 0.9), p(1.25, 1.2), p(0.95, 2.8)], 12);
        let innen = bezier([p(0.0, 0.8), p(0.3, 1.5), p(1.15, 1.8), p(0.95, 2.8)], 12);
        a.streifen(&aussen, &innen);
    }
}

/// Wo die Vorzeichen der Tonart stehen (Lage über der untersten Linie im
/// Violinschlüssel); andere Schlüssel verschieben die Reihe.
const KREUZ_LAGEN: [i32; 7] = [8, 5, 9, 6, 3, 7, 4];
const BE_LAGEN: [i32; 7] = [4, 7, 3, 6, 2, 5, 1];

/// Der Kopf einer Zeile: Schlüssel, Tonart, beim ersten System die Taktart.
/// Liefert seine Breite (ohne Ausgabe: nur messen).
fn zeilenkopf(st: &Stueck, a: Option<&mut Ausgabe>, mit_takt: bool) -> f64 {
    use crate::modell::Schluessel::*;
    let (z, y, bezug) = match st.schluessel {
        Violin => (gl::VIOLINSCHLUESSEL, 3.0, gl::BEZUG_VIOLIN),
        Bass => (gl::BASSSCHLUESSEL, 1.0, gl::BEZUG_BASS),
        Alt => (gl::ALTSCHLUESSEL, 2.0, gl::ALTSCHLUESSEL.mitte()),
    };
    let mut aus = a;
    if let Some(a) = aus.as_deref_mut() { a.glyphe(z, 0.5, y, bezug); }
    let mut x = 0.5 + z.b() + 0.8;
    let verschub = match st.schluessel { Violin => 0, Bass => -2, Alt => -1 };
    let n = st.tonart.unsigned_abs() as usize;
    for k in 0..n {
        let (lage, alter) = if st.tonart > 0 { (KREUZ_LAGEN[k], 1) } else { (BE_LAGEN[k], -1) };
        let (g, b) = vz_glyphe(alter);
        if let Some(a) = aus.as_deref_mut() { a.glyphe(g, x, 4.0 - (lage + verschub) as f64 / 2.0, b); }
        x += 0.9;
    }
    if n > 0 { x += 0.5; }
    if mit_takt {
        let oben = st.zaehler.to_string();
        let unten = st.nenner.to_string();
        let ziffern = oben.len().max(unten.len()) as f64;
        let b = 1.4 * ziffern;
        if let Some(a) = aus.as_deref_mut() {
            for (zahl, y) in [(&oben, 1.0), (&unten, 3.0)] {
                let w = 1.4 * zahl.len() as f64;
                for (k, c) in zahl.chars().enumerate() {
                    a.text(c, x + (b - w) / 2.0 + 0.7 + 1.4 * k as f64, y, 2.0);
                }
            }
        }
        x += b + 0.6;
    }
    x
}

/// Eine Spalte: alles, was zur selben Zeit beginnt.
struct Spalte {
    start: i64,
    teile: Vec<usize>,
    vor: f64,
    dehnbar: f64,
    mindest: f64,
}

/// Ein Takt: seine Spalten und Breiten; `ganz` -- nur Ganztaktpausen (oder
/// nichts Sichtbares).
struct Takt {
    start: i64,
    spalten: Vec<Spalte>,
    /// Ganztaktpausen, mittig im Takt.
    mitte: Vec<usize>,
    fest: f64,
    dehnbar: f64,
}

/// Wie weit ein Teil nach rechts mindestens reicht (Köpfe, Punkte).
fn mindestbreite(t: &Teil) -> f64 {
    if t.pause() { return t.pausen_glyphe().0.b() + 0.5 * t.punkte as f64 + 0.3; }
    let rechts = if t.hals_oben && t.koepfe.iter().any(|k| k.versetzt) { 2.0 * t.kopf().b() - HALS } else { t.kopf().b() };
    t.verschub + rechts + 0.5 * t.punkte as f64 + 0.3
}

/// Zwei Stimmen in einer Spalte, die sich zu nahe kommen (Sekunde, Einklang
/// verschiedener Werte, gekreuzt): die obere rückt nach rechts.
fn ausweichen(teile: &mut [Teil], spalte: &[usize]) {
    let oben: Vec<usize> = spalte.iter().copied().filter(|&i| !teile[i].pause() && teile[i].sichtbar() && teile[i].stimme % 2 == 0).collect();
    let unten: Vec<usize> = spalte.iter().copied().filter(|&i| !teile[i].pause() && teile[i].sichtbar() && teile[i].stimme % 2 == 1).collect();
    for &o in &oben {
        for &u in &unten {
            let (a, b) = (&teile[o], &teile[u]);
            let abstand = a.p_unten() - b.p_oben();
            // Einklang mit gleichem Kopf und ohne Punkte teilt sich den Kopf.
            let teilen = abstand == 0 && a.koepfe.len() == 1 && b.koepfe.len() == 1
                && a.kopf().code == b.kopf().code && a.punkte == 0 && b.punkte == 0;
            if abstand <= 1 && !teilen {
                teile[o].verschub = teile[o].verschub.max(teile[u].kopf().b() + 0.05);
            }
        }
    }
}

/// Eine Pause in einer Spalte mit Noten der anderen Stimme: die untere
/// Stimme rückt hinunter, die obere hinauf, in ganzen Linienabständen, bis
/// ein halber Abstand Luft ist.
fn pausen_ausweichen(teile: &mut [Teil], spalte: &[usize]) {
    for &k in spalte {
        let t = &teile[k];
        if !t.pause() || !t.mehr || !t.sichtbar() { continue; }
        let unten = t.stimme % 2 == 1;
        let andere: Vec<usize> = spalte.iter().copied()
            .filter(|&i| i != k && !teile[i].pause() && teile[i].sichtbar() && (teile[i].stimme % 2 == 1) != unten).collect();
        if andere.is_empty() { continue; }
        let (g, y, b) = t.pausen_glyphe();
        let oben_kante = y - (g.oben - b) / S;
        let unten_kante = y + (b - g.unten) / S;
        let mut dy = 0.0;
        if unten {
            // die tiefste Note der oberen Stimme, ihr Kopf reicht 0.5 hinab
            let grenze = andere.iter().map(|&i| y_von(teile[i].p_unten()) + 0.5).fold(f64::MIN, f64::max) + 0.5;
            while oben_kante + dy < grenze { dy += 1.0; }
        } else {
            let grenze = andere.iter().map(|&i| y_von(teile[i].p_oben()) - 0.5).fold(f64::MAX, f64::min) - 0.5;
            while unten_kante + dy > grenze { dy -= 1.0; }
        }
        teile[k].pause_dy = dy;
    }
}

/// Der Bogen eines Kopfs: nach unten gewölbt (+1) oder nach oben (-1). Eine
/// einzelne Note gegen den Hals, im Akkord die untere Hälfte nach unten;
/// mehrstimmig immer vom anderen Stimmenpaar weg.
fn bogen_richtung(t: &Teil, i: usize) -> f64 {
    let n = t.koepfe.len();
    let unter = if t.mehr {
        t.stimme % 2 == 1
    } else if n == 1 || 2 * i + 1 == n {
        if t.wert >= GANZE { t.koepfe[i].p < 4 } else { t.hals_oben }
    } else {
        2 * i + 1 < n
    };
    if unter { 1.0 } else { -1.0 }
}

/// Der Abstand des Bogens vom Kopf: an der einzelnen Note unter bzw. über
/// ihr, im Akkord daneben.
fn bogen_abstand(t: &Teil) -> f64 { if t.koepfe.len() == 1 { 0.6 } else { 0.3 } }

/// Wo der Bogen beginnt: punktiert hinter den Punkten.
fn bogen_x(t: &Teil, k: &TKopf) -> f64 {
    if t.punkte > 0 { t.rechts() + 0.45 + 0.5 * (t.punkte - 1) as f64 + 0.35 } else { t.kopf_x(k) + t.kopf().b() + 0.12 }
}

/// Das Ende des Halses einer Note ohne Balken.
fn hals_ende(t: &Teil) -> f64 {
    let l = HALS_LAENGE + 0.75 * (t.balken() - 2).max(0) as f64;
    let y = t.y_nah();
    // Mehrstimmig muss der Hals nicht bis zur Mittellinie.
    if t.hals_oben { if t.mehr { y - l } else { (y - l).min(2.0) } } else if t.mehr { y + l } else { (y + l).max(2.0) }
}

/// (4)+(5) Das ganze Stück auf Zeilen der Breite `breite`.
pub fn setzen(st: &Stueck, breite: f64) -> Satz {
    let tl = st.takt_laenge();
    let mut teile = teile(st);
    vorzeichen(st, &mut teile);
    mehrstimmig(st, &mut teile);
    let gruppen = balken_gruppen(st, &mut teile);

    // Takte und Spalten.
    let mut takte: Vec<Takt> = Vec::new();
    let mut i = 0;
    while i < teile.len() {
        let nr = teile[i].start / tl;
        let a = i;
        while i < teile.len() && teile[i].start / tl == nr { i += 1; }
        let sichtbar: Vec<usize> = (a..i).filter(|&k| teile[k].sichtbar()).collect();
        let mitte: Vec<usize> = sichtbar.iter().copied().filter(|&k| teile[k].ganztakt).collect();
        let mut spalten: Vec<Spalte> = Vec::new();
        for &k in sichtbar.iter().filter(|&&k| !teile[k].ganztakt) {
            match spalten.iter_mut().find(|s| s.start == teile[k].start) {
                Some(s) => s.teile.push(k),
                None => spalten.push(Spalte { start: teile[k].start, teile: vec![k], vor: 0.0, dehnbar: 0.0, mindest: 0.0 }),
            }
        }
        spalten.sort_by_key(|s| s.start);
        let takt_start = nr * tl;
        let mut fest = RAND;
        let mut dehnbar = 0.0;
        if spalten.is_empty() {
            dehnbar = GANZTAKT - RAND;
        } else {
            for j in 0..spalten.len() {
                ausweichen(&mut teile, &spalten[j].teile);
                pausen_ausweichen(&mut teile, &spalten[j].teile);
                let naechste = spalten.get(j + 1).map(|s| s.start).unwrap_or(takt_start + tl);
                let s = &mut spalten[j];
                s.dehnbar = abstand(naechste - s.start);
                s.vor = s.teile.iter().map(|&k| teile[k].vor()).fold(0.0, f64::max);
                s.mindest = s.teile.iter().map(|&k| mindestbreite(&teile[k])).fold(0.0, f64::max);
                fest += s.vor;
                dehnbar += s.dehnbar;
            }
        }
        takte.push(Takt { start: takt_start, spalten, mitte, fest, dehnbar });
    }

    // Zeilen: so viele Takte, wie passen (mindestens einer).
    let kopf_erst = zeilenkopf(st, None, true);
    let kopf_sonst = zeilenkopf(st, None, false);
    let mut zeilen: Vec<std::ops::Range<usize>> = Vec::new();
    let mut a = 0;
    while a < takte.len() {
        let kopf = if zeilen.is_empty() { kopf_erst } else { kopf_sonst };
        let mut w = kopf;
        let mut b = a;
        while b < takte.len() {
            let tw = takte[b].fest + takte[b].dehnbar;
            if b > a && w + tw > breite { break; }
            w += tw;
            b += 1;
        }
        zeilen.push(a..b);
        a = b;
    }

    // x je Spalte und Teil, gestreckt auf die Breite; dazu die Spalten für
    // den Spielkopf (Beginn, x) je System.
    let mut taktstriche: Vec<Vec<f64>> = Vec::new();
    let mut zeilen_breite: Vec<f64> = Vec::new();
    let mut kopf_spalten: Vec<(i64, f64, usize)> = Vec::new();
    for (z, r) in zeilen.iter().enumerate() {
        let kopf = if z == 0 { kopf_erst } else { kopf_sonst };
        let fest: f64 = takte[r.clone()].iter().map(|t| t.fest).sum();
        let dehnbar: f64 = takte[r.clone()].iter().map(|t| t.dehnbar).sum();
        let natuerlich = kopf + fest + dehnbar;
        let letzte = z + 1 == zeilen.len();
        let mut f = ((breite - kopf - fest) / dehnbar).max(0.3);
        if letzte && f > 1.0 && natuerlich < 0.8 * breite { f = 1.0; }
        let mut x = kopf;
        let mut striche = Vec::new();
        for takt in &takte[r.clone()] {
            let x0 = x;
            x += RAND;
            if takt.spalten.is_empty() {
                kopf_spalten.push((takt.start, x0, z));
                x += takt.dehnbar * f;
            }
            for s in &takt.spalten {
                x += s.vor;
                kopf_spalten.push((s.start, x, z));
                for &k in &s.teile {
                    teile[k].x = x + teile[k].verschub;
                    teile[k].system = z;
                }
                x += (s.dehnbar * f).max(s.mindest);
            }
            for &k in &takt.mitte {
                teile[k].x = (x0 + x) / 2.0 - gl::PAUSE_1.b() / 2.0;
                teile[k].system = z;
            }
            striche.push(x);
        }
        // Unsichtbare Teile: System wie ihr Takt (für Bögen und Klammern).
        zeilen_breite.push(x);
        taktstriche.push(striche);
    }
    for t in teile.iter_mut() {
        if t.unsichtbar {
            let nr = (t.start / tl) as usize;
            t.system = zeilen.iter().position(|r| r.contains(&nr)).unwrap_or(0);
        }
    }

    // Balken: Hals-Enden der Gruppen (die Lage der Balken braucht die x).
    // Gemessen wird am Kopf, der dem Balken am nächsten liegt.
    let mut balken_linien: Vec<(f64, f64, f64)> = Vec::new(); // (x0, y0, Steigung)
    for t in teile.iter_mut() { if t.hat_hals() { t.hals_ende = hals_ende(t); } }
    for g in &gruppen {
        let oben = teile[g[0]].hals_oben;
        let mehr = teile[g[0]].mehr;
        let xs: Vec<f64> = g.iter().map(|&i| teile[i].hals_x()).collect();
        let ys: Vec<f64> = g.iter().map(|&i| teile[i].y_nah()).collect();
        let stufen = g.iter().map(|&i| teile[i].balken()).max().unwrap();
        let l = HALS_LAENGE + 0.5 * (stufen - 1) as f64;
        let n = xs.len();
        let dx = xs[n - 1] - xs[0];
        let mut hub = ((ys[n - 1] - ys[0]) / 2.0).clamp(-0.5, 0.5);
        // Liegt eine innere Note weiter aussen als beide Enden: waagerecht.
        let aussen = |y: f64| if oben { y < ys[0].min(ys[n - 1]) } else { y > ys[0].max(ys[n - 1]) };
        if ys[1..n - 1].iter().any(|&y| aussen(y)) { hub = 0.0; }
        let k = if dx > 0.0 { hub / dx } else { 0.0 };
        let mut c = if oben {
            (0..n).map(|j| ys[j] - l - k * (xs[j] - xs[0])).fold(f64::MAX, f64::min)
        } else {
            (0..n).map(|j| ys[j] + l - k * (xs[j] - xs[0])).fold(f64::MIN, f64::max)
        };
        // Die Hälse reichen mindestens bis zur Mittellinie (einstimmig).
        let enden: Vec<f64> = (0..n).map(|j| c + k * (xs[j] - xs[0])).collect();
        if oben && !mehr {
            let m = enden.iter().cloned().fold(f64::MIN, f64::max);
            if m > 2.0 { c -= m - 2.0; }
        } else if !mehr {
            let m = enden.iter().cloned().fold(f64::MAX, f64::min);
            if m < 2.0 { c += 2.0 - m; }
        }
        for (j, &i) in g.iter().enumerate() { teile[i].hals_ende = c + k * (xs[j] - xs[0]); }
        balken_linien.push((xs[0], c, k));
    }

    // Triolen: je (Stimme, Gruppe) die sichtbaren Teile.
    let mut tuolen: Vec<(Tuole, Vec<usize>)> = Vec::new();
    for (k, t) in teile.iter().enumerate() {
        let Some(tu) = t.tuole else { continue };
        if !t.sichtbar() { continue; }
        match tuolen.iter_mut().find(|(g, v)| g.gruppe == tu.gruppe && teile[v[0]].stimme == t.stimme) {
            Some((_, v)) => v.push(k),
            None => tuolen.push((tu, vec![k])),
        }
    }

    // Ausgabe je System.
    let mut systeme: Vec<Ausgabe> = Vec::new();
    for (z, r) in zeilen.iter().enumerate() {
        let mut a = Ausgabe::neu();
        let ende = zeilen_breite[z];
        for k in 0..5 { a.linie(0.0, k as f64, ende, k as f64, LINIE); }
        zeilenkopf(st, Some(&mut a), z == 0);
        let letzte_zeile = z + 1 == zeilen.len();
        for (j, &x) in taktstriche[z].iter().enumerate() {
            if letzte_zeile && j + 1 == taktstriche[z].len() {
                a.linie(x - SCHLUSSSTRICH / 2.0, 0.0, x - SCHLUSSSTRICH / 2.0, 4.0, SCHLUSSSTRICH);
                a.linie(x - SCHLUSSSTRICH - 0.4 - TAKTSTRICH / 2.0, 0.0, x - SCHLUSSSTRICH - 0.4 - TAKTSTRICH / 2.0, 4.0, TAKTSTRICH);
            } else {
                a.linie(x - TAKTSTRICH / 2.0, 0.0, x - TAKTSTRICH / 2.0, 4.0, TAKTSTRICH);
            }
        }
        let im_system: Vec<usize> = (0..teile.len()).filter(|&k| teile[k].system == z && teile[k].sichtbar()).collect();
        let _ = r;
        for &k in &im_system { teil_zeichnen(&mut a, &teile[k]); }
        for (gi, g) in gruppen.iter().enumerate() {
            if teile[g[0]].system == z { balken_zeichnen(&mut a, &teile, g, balken_linien[gi]); }
        }
        // Haltebögen je Kopf, auch über das Zeilenende.
        for &k in &im_system {
            let t = &teile[k];
            let Some(nk) = t.naechster else { continue };
            let n = &teile[nk];
            for (i, kp) in t.koepfe.iter().enumerate() {
                if !kp.bogen { continue; }
                let Some(ziel) = n.koepfe.iter().find(|q| q.ton.midi() == kp.ton.midi()) else { continue };
                let s = bogen_richtung(t, i);
                let y = y_von(kp.p) + s * bogen_abstand(t);
                let x1 = bogen_x(t, kp);
                if n.system == z {
                    haltebogen(&mut a, x1, n.kopf_x(ziel) - 0.12, y, s);
                } else {
                    haltebogen(&mut a, x1, ende - 0.3, y, s);
                }
            }
        }
        // Die zweiten Hälften der Bögen aus der Zeile davor.
        for t in teile.iter().filter(|t| z > 0 && t.system == z - 1) {
            let Some(nk) = t.naechster else { continue };
            let n = &teile[nk];
            if n.system != z { continue; }
            for (i, kp) in t.koepfe.iter().enumerate() {
                if !kp.bogen { continue; }
                let Some(ziel) = n.koepfe.iter().find(|q| q.ton.midi() == kp.ton.midi()) else { continue };
                let s = bogen_richtung(t, i);
                let xz = n.kopf_x(ziel);
                haltebogen(&mut a, (xz - 2.0).max(kopf_sonst - 0.5), xz - 0.12, y_von(ziel.p) + s * bogen_abstand(t), s);
            }
        }
        // Triolen: Klammer mit Zahl; ist die Gruppe genau ein Balken, nur
        // die Zahl am Balken.
        for (tu, v) in &tuolen {
            if teile[v[0]].system != z { continue; }
            tuole_zeichnen(&mut a, &teile, tu, v, &gruppen);
        }
        // Dynamik unter dem System, unter allem anderen.
        let y_dyn = (a.unten + 1.4).max(7.0);
        for &k in &im_system {
            let Some(v) = teile[k].staerke else { continue };
            let name = crate::modell::STAERKEN.iter().find(|(_, s)| *s == v).map(|(n, _)| *n).unwrap_or("mf");
            let mut x = teile[k].links() - 0.2;
            for c in name.chars() {
                let g = match c { 'p' => gl::DYN_P, 'm' => gl::DYN_M, _ => gl::DYN_F };
                // Die Buchstaben stehen auf ihrer Grundlinie, Vorschub wie gesetzt.
                a.glyphe(g, x + g.links / S, y_dyn, gl::BEZUG_DYNAMIK);
                x += g.v();
            }
        }
        systeme.push(a);
    }

    // Systeme untereinander.
    let mut satz = Satz::default();
    let mut versatz = Vec::new();
    let mut y = 0.0;
    for (z, a) in systeme.iter().enumerate() {
        y = if z == 0 { -a.oben } else {
            let v = &systeme[z - 1];
            y + (v.unten - a.oben + 1.5).max(SYSTEM_ABSTAND)
        };
        versatz.push(y);
        for g in &a.g { satz.glyphen.push([g[0], g[1], g[2] + y, g[3], g[4]]); }
        for l in &a.l { satz.linien.push([l[0], l[1] + y, l[2], l[3] + y, l[4]]); }
        for d in &a.d { satz.dreiecke.push([d[0], d[1] + y, d[2], d[3] + y, d[4], d[5] + y]); }
        satz.hoehe = y + a.unten;
    }
    // Spalten für den Spielkopf: von einer Spalte bis zur nächsten im
    // selben System, die letzte eines Systems bis zu dessen Ende.
    let b = PPQ as f64;
    let ende_gesamt = (takte.len() as i64) * tl;
    for (j, &(start, x, z)) in kopf_spalten.iter().enumerate() {
        let (bis, x_bis) = match kopf_spalten.get(j + 1) {
            Some(&(s2, x2, z2)) if z2 == z => (s2, x2),
            Some(&(s2, _, _)) => (s2, zeilen_breite[z]),
            None => (ende_gesamt, zeilen_breite[z]),
        };
        satz.spalten.push([start as f64 / b, bis as f64 / b, x, x_bis, versatz[z] - 1.0, versatz[z] + 5.0]);
    }
    satz
}

fn tuole_zeichnen(a: &mut Ausgabe, teile: &[Teil], tu: &Tuole, v: &[usize], gruppen: &[Vec<usize>]) {
    let erste = &teile[v[0]];
    let noten: Vec<&Teil> = v.iter().map(|&k| &teile[k]).filter(|t| !t.pause()).collect();
    let oben = noten.first().map(|t| t.hals_oben).unwrap_or(erste.stimme % 2 == 0);
    let zahl = tu.ist.to_string();
    let x0 = teile[v[0]].links() - 0.2;
    let x1 = teile[*v.last().unwrap()].rechts() + 0.2;
    // Genau ein Balken über allen Noten: nur die Zahl, am Balken.
    let ein_balken = noten.len() == v.len() && v.iter().all(|&k| teile[k].gruppe.is_some())
        && v.iter().all(|&k| teile[k].gruppe == teile[v[0]].gruppe)
        && teile[v[0]].gruppe.is_some_and(|g| gruppen[g].len() == v.len());
    let mut kante: f64 = if oben { 0.0 } else { 4.0 };
    for t in &noten {
        if oben {
            kante = kante.min(y_von(t.p_oben()) - 0.6);
            if t.hat_hals() && t.hals_oben { kante = kante.min(t.hals_ende); }
        } else {
            kante = kante.max(y_von(t.p_unten()) + 0.6);
            if t.hat_hals() && !t.hals_oben { kante = kante.max(t.hals_ende); }
        }
    }
    let y = if oben { kante - 1.0 } else { kante + 1.0 };
    let xm = if ein_balken { (teile[v[0]].hals_x() + teile[*v.last().unwrap()].hals_x()) / 2.0 } else { (x0 + x1) / 2.0 };
    let breite_zahl = 0.8 * zahl.len() as f64;
    for (k, c) in zahl.chars().enumerate() {
        a.text(c, xm - breite_zahl / 2.0 + 0.4 + 0.8 * k as f64, y, 1.3);
    }
    if ein_balken { return; }
    let haken: f64 = if oben { 0.6 } else { -0.6 };
    let luecke = breite_zahl / 2.0 + 0.25;
    a.linie(x0, y, xm - luecke, y, KLAMMER);
    a.linie(xm + luecke, y, x1, y, KLAMMER);
    a.linie(x0, y - KLAMMER / 2.0 * haken.signum(), x0, y + haken, KLAMMER);
    a.linie(x1, y - KLAMMER / 2.0 * haken.signum(), x1, y + haken, KLAMMER);
}

fn teil_zeichnen(a: &mut Ausgabe, t: &Teil) {
    if t.pause() {
        // Pausen: die ganze hängt an der zweiten Linie von oben, die halbe
        // sitzt auf der Mittellinie, die übrigen stehen um sie herum.
        let (g, y, b) = t.pausen_glyphe();
        a.glyphe(g, t.x, y, b);
        for k in 0..t.punkte {
            a.punkt(t.x + g.b() + 0.45 + 0.5 * k as f64, y - 0.5, 0.2);
        }
        return;
    }
    let kopf = t.kopf();
    // Hilfslinien über die ganze Breite des Akkords.
    let (hl0, hl1) = (t.links() - 0.35, t.rechts() + 0.35);
    let mut q = -2;
    while q >= t.p_unten() { a.linie(hl0, y_von(q), hl1, y_von(q), HILFSLINIE); q -= 2; }
    let mut q = 10;
    while q <= t.p_oben() { a.linie(hl0, y_von(q), hl1, y_von(q), HILFSLINIE); q += 2; }
    let links = t.links();
    for k in &t.koepfe {
        let y = y_von(k.p);
        a.glyphe(kopf, t.kopf_x(k), y, kopf.mitte());
        if let Some(v) = k.vorzeichen {
            let (g, b) = vz_glyphe(v);
            // Die Spalten von rechts nach links, die erste am Akkord.
            let rechts: f64 = links - 0.2 - t.vz_breiten[..k.vz_spalte].iter().map(|w| w + 0.12).sum::<f64>();
            a.glyphe(g, rechts - g.b(), y, b);
        }
    }
    // Punkte: auf einer Linie in den Zwischenraum darüber (mehrstimmig die
    // untere Stimme darunter); ist der schon besetzt (Sekunde), daneben.
    if t.punkte > 0 {
        let mut besetzt: Vec<f64> = Vec::new();
        let runter = t.mehr && t.stimme % 2 == 1;
        for k in t.koepfe.iter().rev() {
            let y = y_von(k.p);
            let wahl = if k.p % 2 == 0 {
                if runter { [y + 0.5, y - 0.5] } else { [y - 0.5, y + 0.5] }
            } else { [y, y + 1.0] };
            let py = if besetzt.iter().any(|&b| (b - wahl[0]).abs() < 1e-9) { wahl[1] } else { wahl[0] };
            besetzt.push(py);
            for j in 0..t.punkte {
                a.punkt(t.rechts() + 0.45 + 0.5 * j as f64, py, 0.2);
            }
        }
    }
    if !t.hat_hals() { return; }
    let hx = t.hals_x();
    let ende = t.hals_ende;
    a.linie(hx, t.y_fern(), hx, ende, HALS);
    if t.gruppe.is_none() && t.balken() > 0 {
        faehnchen(a, hx, ende, t.hals_oben, t.balken());
    }
}

fn balken_zeichnen(a: &mut Ausgabe, teile: &[Teil], g: &[usize], (x0, c, k): (f64, f64, f64)) {
    let oben = teile[g[0]].hals_oben;
    let s = if oben { 1.0 } else { -1.0 };
    let bei = |x: f64| c + k * (x - x0);
    let band = |a: &mut Ausgabe, xa: f64, xb: f64, stufe: i32| {
        let o1 = s * (stufe - 1) as f64 * BALKEN_ABSTAND;
        let o2 = o1 + s * BALKEN;
        a.viereck((xa, bei(xa) + o1), (xb, bei(xb) + o1), (xb, bei(xb) + o2), (xa, bei(xa) + o2));
    };
    let xs: Vec<f64> = g.iter().map(|&i| teile[i].hals_x()).collect();
    let stufen: Vec<i32> = g.iter().map(|&i| teile[i].balken()).collect();
    let n = g.len();
    band(a, xs[0] - HALS / 2.0, xs[n - 1] + HALS / 2.0, 1);
    for stufe in 2..=*stufen.iter().max().unwrap() {
        let mut j = 0;
        while j < n {
            if stufen[j] < stufe { j += 1; continue; }
            let anfang = j;
            while j + 1 < n && stufen[j + 1] >= stufe { j += 1; }
            if j > anfang {
                band(a, xs[anfang] - HALS / 2.0, xs[j] + HALS / 2.0, stufe);
            } else if anfang == 0 {
                band(a, xs[0] - HALS / 2.0, xs[0] - HALS / 2.0 + 1.0, stufe);
            } else {
                band(a, xs[anfang] + HALS / 2.0 - 1.0, xs[anfang] + HALS / 2.0, stufe);
            }
            j += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck {
        let mut s = Stueck::neu();
        s.lesen(t).unwrap();
        s
    }

    fn codes(s: &Satz, code: u32) -> usize {
        s.glyphen.iter().filter(|g| g[0] as u32 == code && g[4] == 0.0).count()
    }

    fn gesetzt(t: &str) -> Vec<Teil> {
        let s = stueck(t);
        let mut v = teile(&s);
        vorzeichen(&s, &mut v);
        mehrstimmig(&s, &mut v);
        balken_gruppen(&s, &mut v);
        v
    }

    #[test]
    fn noten_ueber_den_taktstrich_werden_geteilt() {
        let s = stueck("c4/2. d/2 e/4");
        let t = teile(&s);
        // d: ein Viertel in Takt 1, ein Viertel in Takt 2, gebunden.
        assert_eq!(t.len(), 5); // c d d e + Pause (Rest von Takt 2)
        assert_eq!((t[1].dauer, t[1].koepfe[0].bogen), (PPQ, true));
        assert_eq!((t[2].start, t[2].dauer, t[2].koepfe[0].fortsetzung), (4 * PPQ, PPQ, true));
        assert!(t[4].pause());
        assert_eq!(t[4].dauer, 2 * PPQ);
    }

    #[test]
    fn vorzeichen_nach_tonart_und_takt() {
        // G-Dur: f# braucht keins, f braucht ein Aufloesungszeichen, das
        // zweite f im Takt nicht mehr, im neuen Takt wieder; c#~c# ueber den
        // Taktstrich zeigt an der Fortsetzung keins.
        let s = stueck("key=G f#4/4 fn f c#5~ | c#5/4 f4 f# r");
        let mut t = teile(&s);
        vorzeichen(&s, &mut t);
        let v: Vec<Option<i32>> = t.iter().map(|t| t.koepfe.first().and_then(|k| k.vorzeichen)).collect();
        assert_eq!(v, vec![None, Some(0), None, Some(1), None, Some(0), Some(1), None]);
    }

    #[test]
    fn balken_je_schlag_und_achtelpaare_in_vier_vierteln() {
        let s = stueck("c4/8 d e f g/16 a b c5 d4/4");
        let mut t = teile(&s);
        vorzeichen(&s, &mut t);
        let g = balken_gruppen(&s, &mut t);
        assert_eq!(g, vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7]]);
        let s = stueck("time=6/8 c4/8 d e f g a");
        let mut t = teile(&s);
        vorzeichen(&s, &mut t);
        assert_eq!(balken_gruppen(&s, &mut t), vec![vec![0, 1, 2], vec![3, 4, 5]]);
        // Eine Pause unterbricht den Balken.
        let s = stueck("time=2/4 c4/8 r d e");
        let mut t = teile(&s);
        vorzeichen(&s, &mut t);
        assert_eq!(balken_gruppen(&s, &mut t), vec![vec![2, 3]]);
    }

    #[test]
    fn hals_richtung() {
        let t = gesetzt("c4/4 b4 c6/8 d6 e4/4");
        assert!(t[0].hals_oben);   // unter der Mittellinie
        assert!(!t[1].hals_oben);  // auf der Mittellinie: nach unten
        assert!(!t[2].hals_oben && !t[3].hals_oben);
        assert!(t[4].hals_oben);
        // Akkord: die weiteste Note entscheidet. c4 liegt 6 Stufen unter der
        // Mittellinie, d5 nur 2 darueber.
        let t = gesetzt("<c4 d5>/4 <g4 a5>/4");
        assert!(t[0].hals_oben);
        assert!(!t[1].hals_oben);
    }

    #[test]
    fn sekunden_im_akkord_auf_die_andere_seite() {
        let v = |t: &Teil| t.koepfe.iter().map(|k| k.versetzt).collect::<Vec<bool>>();
        // Hals oben: von unten her, der obere Ton der Sekunde nach rechts.
        let t = gesetzt("<f4 g4>/4 <c4 d e>/4 <c5 d5>/4 <e4 f g a>/4");
        assert!(t[0].hals_oben);
        assert_eq!(v(&t[0]), vec![false, true]);
        assert_eq!(v(&t[1]), vec![false, true, false]);
        // Hals unten: von oben her, der untere nach links.
        assert!(!t[2].hals_oben);
        assert_eq!(v(&t[2]), vec![true, false]);
        assert_eq!(v(&t[3]), vec![false, true, false, true]);
        // Der versetzte Kopf links braucht Platz vor dem Akkord.
        assert!(t[2].vor() > 0.9);
        assert_eq!(t[0].vor(), 0.0);
    }

    #[test]
    fn vorzeichen_im_akkord_in_spalten() {
        let spalten = |t: &Teil| t.koepfe.iter().map(|k| k.vz_spalte).collect::<Vec<usize>>();
        // Quinte c#-g#: zu nah fuer eine Spalte; c#-c# (Oktave) teilen sich eine.
        let t = gesetzt("time=1/4 <c#4 e#4 g#4>/4 | <c#4 c#5>/4 | <c#4 a#4>/4");
        assert_eq!(spalten(&t[0]), vec![2, 1, 0]);
        assert_eq!(t[0].vz_breiten.len(), 3);
        assert_eq!(spalten(&t[1]), vec![0, 0]);
        assert_eq!(spalten(&t[2]), vec![1, 0]);
    }

    #[test]
    fn akkord_im_satz() {
        // C-Dur-Akkord als Halbe, gebunden in den naechsten Takt; dazu ein
        // Akkord mit Sekunde und Vorzeichen.
        let s = stueck("<c4 e g>/1~ | <c4 e g>/2 <f#4 g a>/2");
        let z = setzen(&s, 60.0);
        assert_eq!(codes(&z, 0x1D15D), 3);  // drei Ganze
        assert_eq!(codes(&z, 0x1D157), 6);  // sechs hohle Koepfe
        assert_eq!(codes(&z, 0x266F), 1);   // das Kreuz am f#
        // Hilfslinie: c4 je Akkord eine (drei Akkorde mit c4: zwei)
        // (waagerecht: Taktstriche sind so dick wie Hilfslinien)
        let hilfs = z.linien.iter().filter(|l| l[4] == HILFSLINIE && l[1] == l[3]).count();
        assert_eq!(hilfs, 2);
        // drei Haltebogen-Paare: je 16 Vierecke
        let ereignisse = s.ereignisse();
        assert_eq!(ereignisse.len(), 6);
        assert_eq!(z.dreiecke.len(), 3 * 16 * 2);
    }

    #[test]
    fn satz_zeichnet_alles() {
        let s = stueck("key=D !mf d4/4 f#4/8 a b4/16 c#5 d e f#4/4 | g4/2. r/4 | g4/1");
        let z = setzen(&s, 80.0);
        assert_eq!(codes(&z, 0x1D11E), 1);          // Violinschluessel
        assert_eq!(codes(&z, 0x266F), 2);           // zwei Kreuze der Tonart, sonst keins
        assert_eq!(codes(&z, 0x1D15D), 1);          // Ganze
        assert_eq!(codes(&z, 0x1D13D), 1);          // Viertelpause
        assert_eq!(codes(&z, 0x1D190) + codes(&z, 0x1D191), 2); // m f
        let taktart: Vec<u32> = z.glyphen.iter().filter(|g| g[4] == 1.0).map(|g| g[0] as u32).collect();
        assert_eq!(taktart, vec!['4' as u32, '4' as u32]);
        // 5 Notenlinien, 2 Taktstriche + Schluss (2), keine Hilfslinie (d4
        // haengt unter der untersten Linie), Haelse 1 + 2 + 4 + 1 + 1 (die
        // Ganze hat keinen).
        assert_eq!(z.linien.len(), 5 + 4 + 9);
        // Balken: Achtelpaar 2 Dreiecke, Sechzehntel zwei Lagen 4, der Punkt
        // der Halben 12.
        assert_eq!(z.dreiecke.len(), 2 + 4 + 12);
        assert!(z.glyphen.iter().all(|g| g[1] >= -0.5 && g[1] <= 80.5));
        assert!(z.linien.iter().all(|l| l[1] >= 0.0 && l[3] <= z.hoehe));
        // Die Zeile ist nur halb voll: nicht gestreckt.
        assert!(z.linien[0][2] < 60.0, "{}", z.linien[0][2]);
    }

    #[test]
    fn zeilenumbruch_und_strecken() {
        let mut text = String::from("time=4/4 ");
        for _ in 0..12 { text.push_str("c4/8 d e f g a b c5 | "); }
        let s = stueck(&text);
        let z = setzen(&s, 50.0);
        // mehrere Systeme: Notenlinien je System 5
        let systeme = z.linien.iter().filter(|l| l[4] == LINIE).count() / 5;
        assert!(systeme >= 3, "{}", systeme);
        // Alle ausser dem letzten auf volle Breite.
        let enden: Vec<f64> = z.linien.iter().filter(|l| l[4] == LINIE).map(|l| l[2]).collect();
        assert!((enden[0] - 50.0).abs() < 1e-9, "{}", enden[0]);
        // Die Taktart nur im ersten System.
        assert_eq!(z.glyphen.iter().filter(|g| g[4] == 1.0).count(), 2);
        // Die Systeme liegen untereinander, nicht uebereinander.
        let tops: Vec<f64> = z.linien.iter().filter(|l| l[4] == LINIE).step_by(5).map(|l| l[1]).collect();
        assert!(tops.windows(2).all(|w| w[1] - w[0] >= SYSTEM_ABSTAND));
        assert!(z.hoehe > tops[tops.len() - 1] + 4.0);
    }

    #[test]
    fn spielkopf_wandert_mit() {
        let s = stueck("c4/4 d e f | g/2 a");
        let z = setzen(&s, 60.0);
        let a = z.cursor(0.0);
        let b = z.cursor(0.5);
        let c = z.cursor(1.0);
        assert!(a[0] < b[0] && b[0] < c[0]);
        assert!((z.cursor(1.0)[0] - z.spalten[1][2]).abs() < 1e-9);
        let ende = z.cursor(100.0);
        assert!(ende[0] > c[0]);
        assert!(a[1] < a[2]);
    }

    #[test]
    fn leeres_stueck_hat_einen_takt_pause() {
        let z = setzen(&Stueck::neu(), 40.0);
        assert_eq!(codes(&z, 0x1D13B), 1);
        assert!(z.hoehe > 4.0);
    }

    #[test]
    fn haltebogen_ueber_den_zeilenumbruch() {
        // So schmal, dass jeder Takt eine Zeile ist: der Bogen wird zwei
        // Haelften zu je 16 Vierecken; sonst gibt es keine Dreiecke.
        let s = stueck("e4/1~ | e/1");
        let z = setzen(&s, 12.0);
        assert_eq!(z.linien.iter().filter(|l| l[4] == LINIE).count(), 10);
        assert_eq!(z.dreiecke.len(), 2 * 16 * 2);
    }

    #[test]
    fn zwei_stimmen_haelse_nach_der_stimme() {
        let t = gesetzt("e5/4 d c b4 | voice=2 c4/2 e |");
        let v1: Vec<&Teil> = t.iter().filter(|t| t.stimme == 0).collect();
        let v2: Vec<&Teil> = t.iter().filter(|t| t.stimme == 1).collect();
        assert_eq!((v1.len(), v2.len()), (4, 2));
        // e5 haette einstimmig den Hals unten -- mehrstimmig oben.
        assert!(v1.iter().all(|t| t.mehr && t.hals_oben));
        assert!(v2.iter().all(|t| t.mehr && !t.hals_oben));
        // gemischt nach der Zeit: e5 (Stimme 1) vor c4 (Stimme 2) bei 0
        assert_eq!((t[0].stimme, t[1].stimme), (0, 1));
        assert_eq!(t[0].naechster, Some(2));
    }

    #[test]
    fn spalten_ueber_alle_stimmen() {
        let s = stueck("time=1/4 c5/4 | e5/4 | b4/8 c5 | voice=2 b4/4 | c4/4 | g4/16 a b c5 |");
        let z = setzen(&s, 80.0);
        // Spalten: je Takt die Einsaetze beider Stimmen, zusammen.
        let starts: Vec<f64> = z.spalten.iter().map(|s| s[0] * 4.0).collect();
        assert_eq!(starts, vec![0.0, 4.0, 8.0, 9.0, 10.0, 11.0]);
    }

    fn kopf_x(text: &str) -> Vec<f64> {
        let s = stueck(text);
        let z = setzen(&s, 80.0);
        let mut xs: Vec<f64> = z.glyphen.iter().filter(|g| g[4] == 0.0 && [0x1D158, 0x1D157, 0x1D15D].contains(&(g[0] as u32))).map(|g| g[1]).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        xs
    }

    #[test]
    fn stimmen_weichen_einander_aus() {
        // Sekunde zwischen den Stimmen: zwei x.
        let x = kopf_x("time=1/4 c5/4 | voice=2 b4/4 |");
        assert!(x[1] - x[0] > 0.9, "{:?}", x);
        // Weit auseinander: ein x.
        let x = kopf_x("time=1/4 c5/4 | voice=2 c4/4 |");
        assert!((x[1] - x[0]).abs() < 1e-9, "{:?}", x);
        // Einklang gleicher Koepfe: ein x (geteilt).
        let x = kopf_x("time=1/4 c5/4 | voice=2 c5/4 |");
        assert!((x[1] - x[0]).abs() < 1e-9, "{:?}", x);
    }

    #[test]
    fn pausen_mehrstimmig_und_unsichtbar() {
        let t = gesetzt("time=2/4 r/4 c5/4 | c5/2 | voice=2 c4/2 | s/2 |");
        // Takt 1 mehrstimmig: die Pause der oberen Stimme rueckt hinauf.
        assert!(t[0].mehr);
        assert_eq!(t[0].pausen_glyphe().1, 0.0);
        // Takt 2: Stimme 2 unsichtbar -- einstimmig, Hals frei (c5 nach unten).
        let c5 = t.iter().find(|t| t.start == PPQ * 2 && t.stimme == 0).unwrap();
        assert!(!c5.mehr && !c5.hals_oben);
        assert!(t.iter().any(|t| t.unsichtbar));
    }

    #[test]
    fn pause_weicht_der_anderen_stimme_aus() {
        // Die Viertelpause der unteren Stimme (sonst Mitte bei y = 4) neben
        // einem d4 der oberen (y = 4.5): sie rueckt weiter hinunter.
        let s = stueck("time=2/4 d4/4 c5/4 | voice=2 r/4 c4/4 |");
        let z = setzen(&s, 60.0);
        let frei = setzen(&stueck("time=2/4 c5/4 c5/4 | voice=2 r/4 c4/4 |"), 60.0);
        let pause_y = |z: &Satz| z.glyphen.iter().find(|g| g[0] as u32 == 0x1D13D).map(|g| g[2]).unwrap();
        let oben = |z: &Satz| z.linien.iter().filter(|l| l[4] == LINIE).map(|l| l[1]).fold(f64::MAX, f64::min);
        let ausgewichen = pause_y(&z) - oben(&z);
        let normal = pause_y(&frei) - oben(&frei);
        assert!(ausgewichen >= normal + 1.0 - 1e-9, "{} {}", ausgewichen, normal);
    }

    #[test]
    fn fehlende_stimme_wird_unsichtbar_gefuellt() {
        // Stimme 2 hat nur einen Takt: der zweite ist unsichtbar, nicht
        // eine Ganztaktpause.
        let s = stueck("c5/1 | d5/1 | voice=2 c4/1 |");
        let t = teile(&s);
        let v2: Vec<&Teil> = t.iter().filter(|t| t.stimme == 1).collect();
        assert_eq!(v2.len(), 2);
        assert!(!v2[0].unsichtbar && v2[1].unsichtbar);
        let z = setzen(&s, 80.0);
        assert_eq!(codes(&z, 0x1D13B), 0); // keine Ganztaktpause zu sehen
    }

    #[test]
    fn triolen_im_satz() {
        let t = gesetzt("{3 c4/8 d e} f/4 r/2");
        assert_eq!(t[0].dauer, PPQ / 3);
        assert_eq!(t[0].wert, PPQ / 2);
        assert!(t[0].tuole.is_some() && t[3].tuole.is_none());
        // drei Triolen-Achtel unter einem Balken
        assert!(t[0].gruppe.is_some() && t[0].gruppe == t[2].gruppe);
        let s = stueck("{3 c4/8 d e} f/4 r/2");
        let z = setzen(&s, 60.0);
        let zahlen: Vec<char> = z.glyphen.iter().filter(|g| g[4] == 1.0).map(|g| char::from_u32(g[0] as u32).unwrap()).collect();
        assert_eq!(zahlen, vec!['4', '4', '3']);
        // am Balken: keine Klammer
        assert_eq!(z.linien.iter().filter(|l| l[4] == KLAMMER).count(), 0);
        // Viertel-Triole: Klammer (zwei Striche, zwei Haken)
        let z = setzen(&stueck("{3 c4/4 d e} f/2"), 60.0);
        assert_eq!(z.linien.iter().filter(|l| l[4] == KLAMMER).count(), 4);
        // Quintole: die Zahl 5
        let z = setzen(&stueck("{5 c4/16 d e f g} r/4 r/2"), 60.0);
        assert!(z.glyphen.iter().any(|g| g[4] == 1.0 && g[0] as u32 == '5' as u32));
    }
}
