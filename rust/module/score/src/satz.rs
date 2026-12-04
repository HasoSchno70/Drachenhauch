//! Der Satz: aus dem Stück ein Notenbild. Alles in Linienabständen, y nach
//! unten, y = 0 an der Oberkante des höchsten Zeichens.
//!
//! Der Weg: (1) jede Stimme in geschriebene Teile zerlegen (am Taktstrich
//! und in schreibbare Werte, übergebunden), bis zum Ende des Stücks füllen,
//! alle Stimmen nach der Zeit mischen; (2) Vorzeichen nach Tonart und Takt,
//! je System; (3) Balkengruppen je Stimme und Halsrichtung (mehrstimmig:
//! erste Stimme oben, zweite unten); (4) Spalten über alle Stimmen und
//! Systeme, Breiten nach der Dauer bis zur nächsten Spalte, Zeilenumbruch
//! nach Takten, strecken; (5) je Zeile jedes System zeichnen, die Systeme
//! untereinander legen (Taktstriche, Klammer, Wiederholungen über alle) und
//! die Zeilen untereinander.

use crate::glyphen::{self as gl, Glyphe, GROESSE, OBERLAENGE, S};
use crate::taktart::{balken_gruppe, Taktart, Taktbild};
use crate::trommel::{self, Form};
use crate::griffbild;
use crate::zeichen::{Art, Marke};
use crate::modell::{Strich, durchgaenge, ohne_striche, zerlegen, Element, GabelSpanne, Schluessel, Sprung, Stueck, Ton, Tuole, Zeigen, AKZENT, FERMATE, GANZE, MARCATO, MAX_STIMMEN, PPQ,
    ABSTRICH, AM_ENDE, AN_ALLEN, BALKEN_NEU, BALKEN_ZU, HALS_HOCH, HALS_RUNTER, FLAGEOLETT, STICHNOTE, KREUZKOPF, SCHRAEG, ARPEGGIO, ATEM, AUFSTRICH, DOPPELSCHLAG, DOPPELSCHLAG_UM, GLISSANDO, AUFSCHLAG, ABZUG, VIBRATO, ZIEHEN, ZUR_NAECHSTEN, KEIL, MORDENT, PRALLER, STACCATO, TENUTO, TREMOLO,
    TRILLERT, TRILLERZUG, WIE_DAVOR, ZAESUR};

const LINIE: f64 = 0.13;
const HALS: f64 = 0.12;
const TAKTSTRICH: f64 = 0.16;
const SCHLUSSSTRICH: f64 = 0.5;
const HILFSLINIE: f64 = 0.16;
const BALKEN: f64 = 0.5;
const BALKEN_ABSTAND: f64 = 0.75;
const HALS_LAENGE: f64 = 3.5;
const KLAMMER: f64 = 0.11;
/// Die Klammer über Takten einer Wiederholung (1., 2.).
const VOLTA: f64 = 0.1;
/// So eng werden Noten, damit die verlangten Takte in eine Zeile passen.
const ENGER: f64 = 0.7;
/// Um so viel rücken Zeilen höchstens auseinander, um eine Seite zu füllen.
const ZEILEN_MEHR: f64 = 8.0;
/// Die Schriftgröße der Notennamen.
const NAMEN: f64 = 1.4;
/// Platz nach dem Taktstrich bzw. dem Kopf der Zeile.
const RAND: f64 = 1.0;
/// Breite eines Takts mit Ganztaktpause.
const GANZTAKT: f64 = 6.0;
/// So breit ist eine Mehrtaktpause mindestens.
const MEHRTAKT: f64 = 11.0;
/// Mindestabstand der obersten Linien zweier Zeilen (bei einem System).
const ZEILEN_ABSTAND: f64 = 10.0;
/// Mindestabstand der obersten Linien zweier Systeme einer Zeile.
const SYSTEM_ABSTAND: f64 = 8.0;
/// Platz für die Klammer vor mehreren Systemen.
const KLAMMER_BREITE: f64 = 1.6;
/// Dasselbe für die eckige um mehrere Instrumente.
const VERBUND_BREITE: f64 = 1.1;
/// Breite des Zeichens `|:` (dick, dünn, Punkte) und der Punkte vor `:|`.
const AUF_BREITE: f64 = 1.3;
const ZU_BREITE: f64 = 0.8;
/// Schriftgröße der Wörter (D.C. al Fine …) in Linienabständen.
const WORT: f64 = 1.5;
/// Schriftgröße des Liedtexts, Abstand seiner Zeilen (Strophen).
const LIED: f64 = 1.6;
const LIED_ZEILE: f64 = 2.1;
/// So breit nimmt der Satz eine Silbe an (je Zeichen, mal Schriftgröße) --
/// die wahre Breite kennt nur das Programm.
const LIED_ZEICHEN: f64 = 0.58;

/// Die angenommene Breite einer Silbe.
fn silben_breite(t: &str) -> f64 { LIED * LIED_ZEICHEN * t.chars().count() as f64 }
/// Die angenommene Breite eines Akkordsymbols.
fn akkord_breite(t: &str) -> f64 {
    AKKORD * t.chars().map(|c| match c {
        'm' | 'M' => 0.94,
        '#' | 'A'..='Z' => 0.71,
        'i' | 'j' | '/' | '.' => 0.33,
        _ => 0.6,
    }).sum::<f64>()
}
/// Ein Griffbild: Abstand der Saiten und der Bünde.
const SAITE: f64 = 0.75;
const BUND: f64 = 1.0;
/// Das Akkordsymbol mit seinem Griffbild.
fn akkord_breite_mit(t: &str, b: Option<&griffbild::Bild>) -> f64 {
    let bild = b.map(|b| SAITE * (b.len() - 1) as f64 + if griffbild::erster_bund(b) > 1 { 1.6 } else { 0.3 }).unwrap_or(0.0);
    akkord_breite(t).max(bild)
}

/// So viel kleiner als in der Schrift stehen die Pedalzeichen.
const PEDAL: f64 = 0.8;
/// Halbe Öffnung einer Crescendo-Gabel.
const GABEL: f64 = 0.6;
/// Schriftgröße der Texte über und unter dem System, der Übungszeichen und
/// der Taktzahlen.
const TEXT: f64 = 1.7;
const PROBE: f64 = 2.0;
const ZAHL: f64 = 1.3;
/// Schriftgröße der Akkordsymbole über dem System.
const AKKORD: f64 = 1.9;

/// Schriftgrößen von Titel, Untertitel und Namen (Komponist, Dichter).
const TITEL: f64 = 3.0;
const UNTERTITEL: f64 = 2.0;
const NAME: f64 = 1.5;
/// Platz für die Fußzeile einer Seite.
const FUSS: f64 = 2.8;
/// Der Name eines Instruments vor seinen Systemen.
const INSTRUMENT: f64 = 1.6;
/// Ein Schlüsselwechsel ist so viel kleiner als der Schlüssel am Zeilenanfang.
const KLEIN: f64 = 0.75;

/// Was der Satz liefert -- die Felder gehen so, wie sie sind, ans Programm.
#[derive(Default)]
pub struct Satz {
    /// Zeichen, Code, x, y, Größe, Schrift (0 Noten, 1 Text, 2 bis 5 ein
    /// Wort aus `woerter`: Code = seine Nummer, (x, y) auf seiner
    /// Grundlinie das rechte Ende (2), die Mitte (3) oder der Anfang (4);
    /// 5 eine Silbe des Liedtexts, mittig, 6 eine Zeile in derselben Schrift
    /// ab ihrem Anfang; Größe = Schriftgröße).
    pub glyphen: Vec<[f64; 5]>,
    /// Die Wörter (D.C. al Fine, To Coda …), auf die Schrift 2 zeigt.
    pub woerter: Vec<String>,
    /// x1, y1, x2, y2, Dicke.
    pub linien: Vec<[f64; 5]>,
    /// Dreiecke.
    pub dreiecke: Vec<[f64; 6]>,
    /// Zu welchem Element gehört jedes Zeichen, jede Linie, jedes Dreieck
    /// (-1: zu keinem).
    pub von: [Vec<i64>; 3],
    pub hoehe: f64,
    /// Zahl der Seiten (1 ohne Seitenhöhe).
    pub seiten: usize,
    /// Je Spalte: Schlag von, bis, x von, bis, oben, unten.
    pub spalten: Vec<[f64; 6]>,
    /// Je System in einer Zeile: Zeile, System, y der obersten Linie, Höhe.
    pub systeme: Vec<[f64; 4]>,
    /// Je gezeichnetem Teil: Nummer des Elements, x0, y0, x1, y1.
    pub treffer: Vec<(usize, [f64; 4])>,
    /// Was keine Note ist (Stärke, Akkordsymbol, Titel …), ebenso; was über
    /// eine Zeile hinausreicht, je Zeile einmal.
    pub zeichen: Vec<(Marke, [f64; 4])>,
}

impl Satz {
    /// x, oben, unten des Spielkopfs bei Schlag `beat` (geschrieben).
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

    /// Das Element unter (x, y), das nächste, wenn mehrere passen; -1: keins.
    pub fn treffer_bei(&self, x: f64, y: f64) -> i64 {
        let mut best: Option<(f64, usize)> = None;
        for (e, r) in &self.treffer {
            if x < r[0] || x > r[2] || y < r[1] || y > r[3] { continue; }
            let d = (x - (r[0] + r[2]) / 2.0).powi(2) + (y - (r[1] + r[3]) / 2.0).powi(2);
            if best.is_none_or(|b| d < b.0) { best = Some((d, *e)); }
        }
        best.map(|b| b.1 as i64).unwrap_or(-1)
    }

    /// Das Zeichen unter (x, y), das kleinste, wenn mehrere passen (-1: keins).
    /// Ein dünnes ist etwas leichter zu treffen, als es dasteht.
    pub fn zeichen_bei(&self, x: f64, y: f64) -> i64 {
        let flaeche = |r: &[f64; 4]| (r[2] - r[0]) * (r[3] - r[1]);
        let in_ = |r: &[f64; 4]| x > r[0] - 0.3 && x < r[2] + 0.3 && y > r[1] - 0.3 && y < r[3] + 0.3;
        self.zeichen.iter().enumerate().filter(|(_, z)| in_(&z.1)).min_by(|a, b| flaeche(&a.1 .1).total_cmp(&flaeche(&b.1 .1))).map_or(-1, |z| z.0 as i64)
    }

    /// Das Rechteck eines Elements (x, y, Breite, Höhe): sein erster Teil
    /// samt den weiteren in derselben Zeile.
    pub fn rechteck(&self, element: usize) -> Option<[f64; 4]> {
        let mut r: Option<[f64; 4]> = None;
        for (e, q) in &self.treffer {
            if *e != element { continue; }
            match r.as_mut() {
                None => r = Some(*q),
                Some(r) => {
                    // nur was in derselben Zeile liegt (überlappt in y)
                    if q[1] > r[3] || q[3] < r[1] { continue; }
                    r[0] = r[0].min(q[0]);
                    r[1] = r[1].min(q[1]);
                    r[2] = r[2].max(q[2]);
                    r[3] = r[3].max(q[3]);
                }
            }
        }
        r.map(|r| [r[0], r[1], r[2] - r[0], r[3] - r[1]])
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
    /// In einer Tabulatur: Saite und Bund (`Some(None)`: geht nicht).
    pub griff: Option<crate::tab::Griff>,
}

/// Eine Vorschlagsnote im Satz.
#[derive(Clone, Debug)]
pub(crate) struct TVorschlag {
    pub koepfe: Vec<TKopf>,
    /// Grundwert und Punkte, geschrieben.
    pub wert: i64,
    pub punkte: u8,
    pub schraeg: bool,
    pub nach: bool,
}

impl TVorschlag {
    fn kopf(&self) -> Glyphe { if self.wert >= GANZE / 2 { gl::KOPF_HOHL } else { gl::KOPF_SCHWARZ } }
    fn balken(&self) -> i32 {
        let mut n = 0;
        let mut w = self.wert;
        while w <= PPQ / 2 { n += 1; w *= 2; }
        n
    }
    /// Platz für das breiteste Vorzeichen davor.
    fn vz_breite(&self) -> f64 {
        self.koepfe.iter().filter(|k| k.vorzeichen.is_some()).map(|k| k.vz_breite() * VK + 0.1).fold(0.0, f64::max)
    }
}

impl TKopf {
    /// Breite des Vorzeichens mit seinen Klammern (0: keins).
    fn vz_breite(&self) -> f64 {
        self.vorzeichen.map_or(0.0, |v| vz_glyphe(v).0.b() + if self.ton.zeigen == Zeigen::Klammer { 2.0 * VZ_KLAMMER } else { 0.0 })
    }
}

/// So breit ist eine Klammer um ein Vorzeichen.
const VZ_KLAMMER: f64 = 0.5;

/// Vorschlagsnoten sind so viel kleiner als Noten.
const VK: f64 = 0.6;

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
    /// Stelle der Stimme im Stück (System * 4 + Stimme).
    pub stimme: usize,
    /// Das System (Notenzeile eines Instruments, ab 0).
    pub system: usize,
    /// Der Takt (ab 0) und die Stelle im Takt.
    pub takt: usize,
    pub im_takt: i64,
    pub tuole: Option<Tuole>,
    pub unsichtbar: bool,
    /// Der nächste Teil derselben Stimme (Stelle im gemischten Feld).
    pub naechster: Option<usize>,
    /// Die Nummer des Elements, aus dem der Teil stammt (keins: Füllung).
    pub element: Option<usize>,
    /// Artikulation (am ersten Teil eines Elements).
    pub artikel: u64,
    /// Was hier ankommt (`ZUR_NAECHSTEN`).
    pub zu: u64,
    /// Ein Trillerzug von hier bis zu diesem Teil; `zug_zu`: einer endet hier.
    pub zug: Option<usize>,
    pub zug_zu: bool,
    pub finger: Vec<u8>,
    pub saiten: Vec<u8>,
    /// Steht in einer Tabulatur mit so vielen Saiten.
    pub tab: Option<usize>,
    /// Die Linien seines Systems.
    pub linien: i32,
    pub legato_auf: u8,
    pub legato_zu: u8,
    /// Vorschlagsnoten davor (am ersten Teil eines Elements).
    pub vorschlaege: Vec<TVorschlag>,
    /// Silben des Liedtexts (nur am ersten Teil eines Elements).
    pub silben: Vec<(u8, crate::modell::Silbe)>,
    // ---- vom Satz
    /// Im Takt erklingen mehrere Stimmen: Hälse nach der Stimme.
    mehr: bool,
    /// Die obere Stimme eines Paars (`mehrstimmig`).
    oben: bool,
    hals_oben: bool,
    gruppe: Option<usize>,
    /// In einer Balkengruppe über zwei Systeme (Hals und Balken zeichnet
    /// erst die Zeile, wenn die Systeme liegen).
    kreuz: bool,
    /// Linke Kante der Köpfe auf der gewohnten Seite des Halses.
    x: f64,
    /// Nach rechts gerückt, weil eine andere Stimme zu nah ist.
    verschub: f64,
    /// Eine Pause, die einer anderen Stimme ausweicht (ganze Linienabstände).
    pause_dy: f64,
    /// Die Zeile (ab 0), in der der Teil steht.
    zeile: usize,
    hals_ende: f64,
    /// Breiten der Spalten der Vorzeichen, die erste am Akkord.
    vz_breiten: Vec<f64>,
}

fn y_von(p: i32) -> f64 { 4.0 - p as f64 / 2.0 }

impl Teil {
    fn neu(start: i64, dauer: i64, wert: i64, punkte: u8, koepfe: Vec<TKopf>, e: &Element, stimme: usize, ganztakt: bool) -> Teil {
        Teil { start, dauer, wert, punkte, koepfe, staerke: None, ganztakt, stimme, system: stimme / MAX_STIMMEN, takt: 0,
               im_takt: 0, tuole: e.tuole, unsichtbar: e.unsichtbar, naechster: None, element: None, artikel: 0, zu: 0, zug: None, zug_zu: false, finger: vec![], saiten: vec![], tab: None, linien: 5,
               legato_auf: 0, legato_zu: 0, vorschlaege: vec![], silben: vec![], mehr: false, oben: stimme % 2 == 0, hals_oben: false, gruppe: None, x: 0.0, verschub: 0.0,
               pause_dy: 0.0, zeile: 0, hals_ende: 0.0, vz_breiten: vec![], kreuz: false }
    }
    pub fn pause(&self) -> bool { self.koepfe.is_empty() }
    fn sichtbar(&self) -> bool { !self.unsichtbar }
    /// Obere Stimme eines Paars (1 und 3 eines Systems; neben Noten aus
    /// einem anderen System die, die von oben kommt).
    fn oben_stimme(&self) -> bool { self.oben }
    fn kopf(&self) -> Glyphe {
        let g = self.grosser_kopf();
        Glyphe { breite: g.breite * self.groesse(), ..g }
    }
    /// Stichnoten sind kleiner.
    fn groesse(&self) -> f64 { if self.artikel & STICHNOTE != 0 { 0.7 } else { 1.0 } }
    fn grosser_kopf(&self) -> Glyphe {
        if self.wert >= GANZE { gl::KOPF_GANZ } else if self.wert >= GANZE / 2 { gl::KOPF_HOHL } else { gl::KOPF_SCHWARZ }
    }
    /// Zahl der Balken bzw. Fähnchen: Achtel 1, Sechzehntel 2 …
    fn balken(&self) -> i32 {
        let mut n = 0;
        let mut w = self.wert;
        while w <= PPQ / 2 { n += 1; w *= 2; }
        n
    }
    /// Die Richtung des Halses, wenn sie von Hand gesetzt ist.
    fn hals_hand(&self) -> Option<bool> {
        if self.artikel & HALS_HOCH != 0 { Some(true) } else if self.artikel & HALS_RUNTER != 0 { Some(false) } else { None }
    }
    fn hat_hals(&self) -> bool { !self.pause() && self.wert < GANZE }
    fn hals_x(&self) -> f64 {
        if self.tab.is_some() { self.x + self.kopf().b() / 2.0 } else if self.hals_oben { self.x + self.kopf().b() - HALS / 2.0 } else { self.x + HALS / 2.0 }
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
    // (in einer Tabulatur bleibt alles außerhalb der Linien)
    fn p_unten(&self) -> i32 { if let Some(n) = self.tab { return 8 - 3 * (n as i32 - 1); } self.koepfe.first().map(|k| k.p).unwrap_or(4) }
    fn p_oben(&self) -> i32 { if self.tab.is_some() { return 8; } self.koepfe.last().map(|k| k.p).unwrap_or(4) }
    /// Die Höhe des Kopfs, der dem Ende des Halses am nächsten liegt.
    fn y_nah(&self) -> f64 { if self.hals_oben { y_von(self.p_oben()) } else { y_von(self.p_unten()) } }
    fn y_fern(&self) -> f64 { if self.hals_oben { y_von(self.p_unten()) } else { y_von(self.p_oben()) } }
    /// Platz links der gewohnten Kopfspalte: versetzte Köpfe und Vorzeichen.
    fn vor(&self) -> f64 {
        let versetzt = if !self.hals_oben && self.koepfe.iter().any(|k| k.versetzt) { self.kopf().b() - HALS } else { 0.0 };
        let vz: f64 = if self.vz_breiten.is_empty() { 0.0 } else {
            0.2 + self.vz_breiten.iter().sum::<f64>() + 0.12 * (self.vz_breiten.len() - 1) as f64 + 0.05
        };
        versetzt + vz + self.arpeggio_breite() + self.vorschlag_breite()
    }
    fn arpeggio_breite(&self) -> f64 { if self.artikel & ARPEGGIO != 0 { 0.9 } else { 0.0 } }
    /// Platz für die Vorschlagsnoten vor allem anderen.
    fn vorschlag_breite(&self) -> f64 {
        self.kleine_breite(false)
    }
    fn kleine_breite(&self, nach: bool) -> f64 {
        if !self.vorschlaege.iter().any(|g| g.nach == nach) { return 0.0; }
        0.35 + self.vorschlaege.iter().filter(|g| g.nach == nach).map(|g| g.vz_breite() + g.kopf().b() * VK + 0.45).sum::<f64>()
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
        let dy = if self.oben_stimme() { -schub } else { schub };
        // in einer Tabulatur um ihre Mitte, ganze und halbe an einer Saite
        let mitte = self.tab.map(|n| if self.wert >= GANZE / 2 { crate::tab::ABSTAND * ((n - 1) / 2) as f64 - y }
            else { (crate::tab::ABSTAND * (n - 1) as f64 - 4.0) / 2.0 }).unwrap_or(0.0);
        // die ganze hängt an einer Linie, die halbe sitzt auf einer
        let mitte = mitte + match (self.linien, self.wert) {
            (1, w) if w >= GANZE => 1.0,
            (2 | 4, w) if w >= GANZE / 2 => 0.5,
            _ => 0.0,
        };
        (g, y + dy + self.pause_dy + mitte, b)
    }
    /// Oben und unten der Tinte (ohne Hals) im System.
    fn senkrecht(&self) -> (f64, f64) {
        if self.pause() {
            let (g, y, b) = self.pausen_glyphe();
            (y - (g.oben - b) / S, y + (b - g.unten) / S)
        } else {
            (y_von(self.p_oben()) - 0.5, y_von(self.p_unten()) + 0.5)
        }
    }
}

/// Eine Pause, die kein einzelner Wert mit höchstens einem Punkt ist, auf die
/// Zählzeiten verteilt: erst bis zur nächsten, dann so groß wie möglich.
/// `von` ist ihre Lage im Takt.
fn pause_zerlegen(von: i64, dauer: i64, (z, n): (i64, i64)) -> Vec<(i64, u8, i64)> {
    let einfach = zerlegen(dauer);
    if einfach.len() == 1 && einfach[0].1 < 2 { return einfach; }
    let schlag = if n == 8 && z % 3 == 0 { 3 * GANZE / 8 } else { GANZE };
    let (mut p, mut rest, mut aus) = (von, dauer, Vec::new());
    while rest > 0 {
        let im = p % schlag;
        let passt = |w: i64| w <= rest && im % w == 0 && im + w <= schlag;
        let (wert, punkte, lang) = if schlag < GANZE && im == 0 && rest >= schlag { (GANZE / 4, 1, schlag) } else {
            let Some(w) = (0..7).map(|k| GANZE >> k).find(|&w| passt(w)) else { aus.extend(zerlegen(rest)); break };
            (w, 0, w)
        };
        aus.push((wert, punkte, lang));
        (p, rest) = (p + lang, rest - lang);
    }
    aus
}

/// (1) Die Teile einer Stimme: am Taktstrich geteilt, in schreibbare Werte
/// zerlegt, bis `ende` gefüllt (der angebrochene Takt mit Pausen, weitere
/// Takte der ersten Stimme eines Systems mit Ganztaktpausen, anderer
/// Stimmen unsichtbar), Haltebögen nur zwischen gleichen Tönen.
fn teile_einer_stimme(st: &Stueck, v: usize, ende: i64) -> Vec<Teil> {
    let mut v_teile: Vec<Teil> = Vec::new();
    let mut pos = 0i64;
    let eigene: &[Element] = st.stimmen.get(v).map(|s| s.as_slice()).unwrap_or(&[]);
    let mut elemente: Vec<Element> = eigene.to_vec();
    let laenge = st.laenge_von(v);
    if laenge < ende {
        let pause = |d: i64, unsichtbar: bool| { let mut e = Element::neu(vec![], d); e.unsichtbar = unsichtbar; e };
        let mut rest = ende - laenge;
        let t = st.takt_an(laenge);
        if laenge != t.start {
            let d = (t.ende() - laenge).min(rest);
            elemente.push(pause(d, false));
            rest -= d;
        }
        if rest > 0 { elemente.push(pause(rest, v % MAX_STIMMEN > 0)); }
    }
    let basis = if v < st.stimmen.len() { st.erste_nr(v) } else { 0 };
    for (ei, e) in elemente.iter().enumerate() {
        let element = (ei < eigene.len()).then_some(basis + ei);
        // Das System, in dem das Element steht (`cross=`: ein anderes).
        let sys = e.kreuz.unwrap_or(v / MAX_STIMMEN);
        let mut rest = e.dauer;
        let mut erstes = true;
        while rest > 0 {
            let takt = st.takt_an(pos);
            let seg = rest.min(takt.ende() - pos);
            rest -= seg;
            let markieren = |t: &mut Teil, erstes: bool, letztes: bool| {
                t.takt = takt.nr as usize;
                t.im_takt = t.start - takt.start + takt.versatz;
                t.element = element;
                t.system = sys;
                t.saiten = e.saiten.clone();
                // (Vorschläge stehen am ersten Teil, Nachschläge am letzten)
                let unten = st.schluessel_an(sys, t.start).unten() + 7 * st.oktave_an(sys, t.start);
                t.vorschlaege = e.vorschlaege.iter().filter(|g| if g.nach { letztes } else { erstes }).map(|g| {
                    let (wert, punkte, _) = zerlegen(g.wert)[0];
                    let koepfe = g.koepfe.iter().map(|kp| TKopf {
                        ton: kp.ton, bogen: false, fortsetzung: false, vorzeichen: None,
                        p: kp.ton.diatonisch() - unten, versetzt: false, vz_spalte: 0, griff: None,
                    }).collect();
                    TVorschlag { koepfe, wert, punkte, schraeg: g.schraeg, nach: g.nach }
                }).collect();
                if erstes {
                    t.staerke = e.staerke;
                    t.silben = e.silben.clone();
                    t.artikel |= e.artikel & !AM_ENDE;
                    t.finger = e.finger.clone();
                    t.legato_auf = e.legato_auf;
                }
                t.artikel |= e.artikel & AN_ALLEN;
                if letztes {
                    t.legato_zu = e.legato_zu;
                    t.artikel |= e.artikel & AM_ENDE;
                }
            };
            let sim = st.wie_davor(pos, e);
            if e.koepfe.is_empty() && pos == takt.start && seg == takt.laenge && (sim || !st.kurz_an(pos)) {
                let mut t = Teil::neu(pos, seg, GANZE, 0, vec![], e, v, true);
                markieren(&mut t, erstes, rest == 0);
                if !sim { t.artikel &= !WIE_DAVOR; }
                v_teile.push(t);
                pos += seg;
                erstes = false;
                continue;
            }
            // In einer Triole steht die geschriebene Dauer (ein Wert).
            let werte = match e.tuole {
                Some(tu) => zerlegen(seg * tu.ist / tu.soll).into_iter().map(|(w, p, d)| (w, p, d * tu.soll / tu.ist)).collect(),
                None if e.koepfe.is_empty() => pause_zerlegen(pos - takt.start + takt.versatz, seg, st.taktart_an(pos)),
                None => zerlegen(seg),
            };
            let n = werte.len();
            for (k, (w, punkte, d)) in werte.into_iter().enumerate() {
                let letztes = rest == 0 && k + 1 == n;
                // Die Lage nach dem Schlüssel (und 8va), der zu Beginn des Teils gilt.
                let unten = st.schluessel_an(sys, pos).unten() + 7 * st.oktave_an(sys, pos);
                let tk = e.koepfe.iter().map(|kp| TKopf {
                    ton: kp.ton, bogen: !letztes || kp.bogen, fortsetzung: false, vorzeichen: None,
                    p: kp.ton.diatonisch() - unten, versetzt: false, vz_spalte: 0, griff: None,
                }).collect();
                let mut t = Teil::neu(pos, d, w, punkte, tk, e, v, false);
                markieren(&mut t, erstes, letztes);
                v_teile.push(t);
                erstes = false;
                pos += d;
            }
        }
    }
    for i in 0..v_teile.len() {
        let naechste: Vec<i32> = v_teile.get(i + 1).map(|n| n.koepfe.iter().map(|k| k.ton.klang()).collect()).unwrap_or_default();
        for k in v_teile[i].koepfe.iter_mut() {
            if !naechste.contains(&k.ton.klang()) { k.bogen = false; }
        }
        let gebunden: Vec<i32> = v_teile[i].koepfe.iter().filter(|k| k.bogen).map(|k| k.ton.klang()).collect();
        if i + 1 < v_teile.len() {
            for k in v_teile[i + 1].koepfe.iter_mut() { k.fortsetzung = gebunden.contains(&k.ton.klang()); }
        }
    }
    v_teile
}

/// (1) Die Teile aller Stimmen, nach (Beginn, Stimme) gemischt; `naechster`
/// zeigt auf den Teil danach in derselben Stimme. Die erste Stimme jedes
/// Systems ist immer da (sonst Ganztaktpausen), weitere nur mit Noten.
pub(crate) fn teile(st: &Stueck) -> Vec<Teil> {
    let ende = st.takte_bis(st.laenge()).last().unwrap().ende();
    let mut alle: Vec<Teil> = Vec::new();
    let mut stimmen_folge: Vec<Vec<usize>> = Vec::new();
    let n = st.stimmen.len().max(st.systeme() * MAX_STIMMEN);
    for v in 0..n {
        let leer = st.stimmen.get(v).is_none_or(|s| s.is_empty());
        if v / MAX_STIMMEN >= st.systeme() || (v % MAX_STIMMEN > 0 && leer) { stimmen_folge.push(vec![]); continue; }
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
    let mut aus: Vec<Teil> = ordnung.iter().map(|&i| gemischt[i].take().unwrap()).collect();
    for k in 0..aus.len() {
        if aus[k].artikel & TRILLERZUG == 0 { continue; }
        let mut bis = k;
        while let Some(n) = aus[bis].naechster.filter(|_| aus[bis].koepfe.last().is_some_and(|h| h.bogen)) { bis = n; }
        aus[k].zug = Some(bis);
        aus[bis].zug_zu = true;
    }
    for k in 0..aus.len() {
        let hin = aus[k].artikel & ZUR_NAECHSTEN;
        if hin == 0 { continue; }
        match aus[k].naechster {
            Some(n) if !aus[n].pause() => aus[n].zu |= hin,
            _ => aus[k].artikel &= !ZUR_NAECHSTEN,
        }
    }
    for t in aus.iter_mut() { t.linien = st.linien_von(t.system) as i32; }
    aus
}

/// Das Vorzeichen eines Kopfes, rechtsbündig bis `rechts`.
fn vorzeichen_zeichnen(a: &mut Ausgabe, k: &TKopf, rechts: f64, y: f64, gr: f64) {
    let Some(v) = k.vorzeichen else { return };
    let (g, b) = vz_glyphe(v);
    let rand = if k.ton.zeigen == Zeigen::Klammer { VZ_KLAMMER * gr } else { 0.0 };
    let x = rechts - rand - g.b() * gr;
    a.glyphe_k(g, x, y, b, gr);
    if v >= 8 {
        // ein Pfeil am Stiel (die der Schrift gehen in den Notenlinien unter)
        let (xs, s) = (x + gr * match v { 11.. => 0.66 * g.b(), _ => 0.05 }, if v == 8 { 1.0 } else { -1.0 });
        let ab = y - (if v == 8 { g.unten } else { g.oben } - b) / S * gr;
        a.linie(xs, ab - 0.1 * s * gr, xs, ab + 0.35 * s * gr, 0.1 * gr);
        a.dreieck((xs - 0.28 * gr, ab + 0.3 * s * gr), (xs + 0.28 * gr, ab + 0.3 * s * gr), (xs, ab + 0.85 * s * gr));
    }
    if rand > 0.0 {
        for (x, s) in [(x - 0.12 * gr, -1.0), (rechts - rand + 0.12 * gr, 1.0)] {
            let p = |dx: f64, dy: f64| (x + s * dx * gr, y + dy * gr);
            let aussen = bezier([p(0.0, -1.1), p(0.5, -0.5), p(0.5, 0.5), p(0.0, 1.1)], 12);
            let innen = bezier([p(0.0, -1.1), p(0.25, -0.45), p(0.25, 0.45), p(0.0, 1.1)], 12);
            a.streifen(&aussen, &innen);
        }
    }
}

/// (2) Sichtbare Vorzeichen: die Tonart gilt, ein Zeichen gilt bis zum
/// Taktende in seiner Oktave (für alle Stimmen eines Systems); eine
/// übergebundene Fortsetzung zeigt keins. Im Akkord stehen sie in Spalten,
/// von oben gefüllt: zwei teilen sich eine Spalte erst ab einer Sexte Abstand.
pub(crate) fn vorzeichen(st: &Stueck, teile: &mut [Teil]) {
    for sys in (0..st.systeme()).filter(|&s| !st.tab(s)) {
        let mut takt = usize::MAX;
        let mut tonart = st.tonart;
        let mut stand: std::collections::HashMap<i32, i32> = Default::default();
        for t in teile.iter_mut().filter(|t| t.system == sys) {
            if t.takt != takt {
                takt = t.takt;
                tonart = st.tonart_in(sys, t.start);
                stand.clear();
            }
            // Es zählt, wo die Note steht (unter 8va eine Oktave tiefer).
            let oktave = 7 * st.oktave_an(sys, t.start);
            // Vorschläge zuerst: sie erklingen vor der Note und zählen im Takt mit.
            let mut setzen = |k: &mut TKopf| {
                if k.ton.trommel != 0 || k.fortsetzung { return; }
                let d = k.ton.diatonisch() - oktave;
                let gilt = *stand.get(&d).unwrap_or(&crate::modell::tonart_alter(tonart, k.ton.stufe));
                let z = k.ton.zeichen();
                if z != gilt || k.ton.zeigen != Zeigen::Regel { k.vorzeichen = Some(z); }
                stand.insert(d, z);
            };
            t.vorschlaege.iter_mut().filter(|g| !g.nach).flat_map(|g| g.koepfe.iter_mut()).for_each(&mut setzen);
            t.koepfe.iter_mut().for_each(&mut setzen);
            t.vorschlaege.iter_mut().filter(|g| g.nach).flat_map(|g| g.koepfe.iter_mut()).for_each(&mut setzen);
            let mut spalten: Vec<Vec<i32>> = Vec::new();
            let mut breiten: Vec<f64> = Vec::new();
            for k in t.koepfe.iter_mut().rev() {
                if k.vorzeichen.is_none() { continue; }
                let c = spalten.iter().position(|sp| sp.iter().all(|&q| (q - k.p).abs() >= 6)).unwrap_or(spalten.len());
                if c == spalten.len() { spalten.push(vec![]); breiten.push(0.0); }
                spalten[c].push(k.p);
                breiten[c] = breiten[c].max(k.vz_breite());
                k.vz_spalte = c;
            }
            t.vz_breiten = breiten;
        }
    }
}

/// Hals nach oben, wenn die tiefste Note weiter unter der Mittellinie liegt
/// als die höchste darüber.
fn nach_oben(hoechste: i32, tiefste: i32) -> bool { 4 - tiefste > hoechste - 4 }

/// In welchen Takten eines Systems mehrere Stimmen sichtbar sind, und
/// welche davon oben liegt: Noten aus dem System darüber (`cross=`) sind die
/// obere Stimme, die eigene einzige dann die untere -- und umgekehrt.
pub(crate) fn mehrstimmig(teile: &mut [Teil]) {
    let mut stimmen: std::collections::HashMap<(usize, usize), std::collections::HashSet<usize>> = Default::default();
    for t in teile.iter() {
        if t.sichtbar() { stimmen.entry((t.system, t.takt)).or_default().insert(t.stimme); }
    }
    for t in teile.iter_mut() {
        let Some(da) = stimmen.get(&(t.system, t.takt)) else { continue };
        t.mehr = da.len() > 1;
        let heimat = t.stimme / MAX_STIMMEN;
        if heimat != t.system { t.oben = heimat < t.system; continue; }
        let eigene = da.iter().filter(|&&v| v / MAX_STIMMEN == t.system).count();
        let von_oben = da.iter().any(|&v| v / MAX_STIMMEN < t.system);
        let von_unten = da.iter().any(|&v| v / MAX_STIMMEN > t.system);
        if eigene == 1 && von_oben != von_unten { t.oben = von_unten; }
    }
}

/// (3) Balkengruppen je Stimme: aufeinanderfolgende Achtel und kürzere im
/// selben Schlag; in 4/4 werden zwei volle Achtel-Schläge einer Takthälfte
/// eins. Danach die Halsrichtung (mehrstimmig nach der Stimme, sonst nach
/// der weitesten Note) und die Sekunden im Akkord.
pub(crate) fn balken_gruppen(st: &Stueck, teile: &mut [Teil]) -> Vec<Vec<usize>> {
    let art: Vec<(i64, i64)> = teile.iter().map(|t| st.taktart_an(t.start)).collect();
    let schlag = |i: usize, t: &[Teil]| (t[i].takt, balken_gruppe(t[i].im_takt, art[i], st.taktbild_an(t[i].start)));
    let mut gruppen: Vec<Vec<usize>> = Vec::new();
    let stimmen = teile.iter().map(|t| t.stimme).max().unwrap_or(0) + 1;
    for v in 0..stimmen {
        let folge: Vec<usize> = (0..teile.len()).filter(|&i| teile[i].stimme == v).collect();
        let mut jetzt: Vec<usize> = Vec::new();
        let mut eigene: Vec<Vec<usize>> = Vec::new();
        for &i in &folge {
            // Die Hälse eines Tremolos zwischen zwei Noten gehören zusammen,
            // auch wenn keine Balken an ihnen sind.
            let tremolo = teile[i].tuole.is_some_and(|t| t.tremolo > 0) && teile[i].hat_hals();
            let kandidat = !teile[i].pause() && teile[i].sichtbar() && (teile[i].balken() >= 1 || tremolo);
            let zu = teile[i].artikel & BALKEN_ZU != 0;
            // In einer Triole trennt ein Schlag nur, wenn eine Note auf ihm beginnt.
            let mitten = |l: usize| teile[i].tuole.is_some() && teile[l].takt == teile[i].takt && teile[i].im_takt > 0 && {
                let g = |p: i64| balken_gruppe(p, art[i], st.taktbild_an(teile[i].start));
                g(teile[i].im_takt - 1) == g(teile[i].im_takt)
            };
            let passt = kandidat && teile[i].artikel & BALKEN_NEU == 0 && jetzt.last().is_some_and(|&l| if zu { teile[l].takt == teile[i].takt } else {
                (tremolo || schlag(l, teile) == schlag(i, teile) || mitten(l)) && teile[l].tuole.map(|t| t.ganze()) == teile[i].tuole.map(|t| t.ganze())
            });
            if !passt {
                if jetzt.len() >= 2 { eigene.push(std::mem::take(&mut jetzt)); }
                jetzt.clear();
            }
            if kandidat { jetzt.push(i); }
        }
        if jetzt.len() >= 2 { eigene.push(jetzt); }
        // 4/4: Achtel-Paare einer Takthälfte zusammen (zwei Gruppen, je ein
        // voller Schlag aus genau zwei Achteln, keine Triolen).
        let achtelpaar = |g: &Vec<usize>, t: &[Teil]| g.len() == 2
            && art[g[0]] == (4, 4)
            && g.iter().all(|&i| t[i].wert == PPQ / 2 && t[i].punkte == 0 && t[i].tuole.is_none())
            && t[g[0]].im_takt % PPQ == 0;
        let mut neu: Vec<Vec<usize>> = Vec::new();
        for g in eigene {
            if let Some(l) = neu.last_mut() {
                let a = l[0];
                if teile[g[0]].artikel & BALKEN_NEU == 0 && achtelpaar(l, teile) && achtelpaar(&g, teile) && teile[a].im_takt % (2 * PPQ) == 0
                    && teile[g[0]].takt == teile[a].takt && teile[g[0]].im_takt == teile[a].im_takt + PPQ {
                    l.extend(g);
                    continue;
                }
            }
            neu.push(g);
        }
        gruppen.extend(neu);
    }
    for t in teile.iter_mut() {
        let trommel = t.koepfe.iter().any(|k| k.ton.trommel > 0);
        t.hals_oben = if let Some(h) = t.hals_hand() { h } else if t.mehr { t.oben_stimme() } else if t.tab.is_some() { false } else { trommel || nach_oben(t.p_oben(), t.p_unten()) };
    }
    for (k, g) in gruppen.iter().enumerate() {
        let hand = g.iter().find_map(|&i| teile[i].hals_hand());
        let oben = if let Some(h) = hand { h } else if teile[g[0]].mehr { teile[g[0]].oben_stimme() } else {
            let hoch = g.iter().map(|&i| teile[i].p_oben()).max().unwrap();
            let tief = g.iter().map(|&i| teile[i].p_unten()).min().unwrap();
            teile[g[0]].tab.is_none() && nach_oben(hoch, tief)
        };
        for &i in g {
            teile[i].gruppe = Some(k);
            teile[i].hals_oben = oben || (hand.is_none() && !teile[i].mehr && teile[i].koepfe.iter().any(|k| k.ton.trommel > 0));
        }
    }
    // Eine Gruppe über zwei Systeme: oben die Hälse nach unten, unten nach
    // oben, der Balken dazwischen.
    for g in &gruppen {
        let oberstes = g.iter().map(|&i| teile[i].system).min().unwrap();
        if g.iter().all(|&i| teile[i].system == oberstes) { continue; }
        for &i in g {
            teile[i].hals_oben = teile[i].system != oberstes;
            teile[i].kreuz = true;
        }
    }
    for t in teile.iter_mut() { versetzen(t); }
    gruppen
}

/// Hälse und Balken aus einer Datei: von Hand ist nur, was der Satz anders
/// machte. `datei`: Nummer des Elements, Hals hoch, Balken zur Note davor.
pub(crate) fn von_hand(st: &mut Stueck, datei: &[(usize, Option<bool>, bool)]) {
    let balken = datei.iter().any(|d| d.2);
    // Erst die Balken, dann die Hälse. Ein Balkenzeichen ändert, was nach ihm
    // von selbst gilt: je Takt nur das erste, dann wieder vergleichen.
    let mut haelse = !balken;
    loop {
        let mut gesetzt: Vec<(usize, usize)> = Vec::new();
        let mut teile = teile(st);
        mehrstimmig(&mut teile);
        let gruppen = balken_gruppen(st, &mut teile);
        let mut erste = vec![None; st.stimmen.iter().map(|s| s.len()).sum()];
        for (i, t) in teile.iter().enumerate().rev() { if let Some(e) = t.element { erste[e] = Some(i); } }
        let mut zu = vec![false; teile.len()];
        for w in gruppen.iter().flat_map(|g| g.windows(2)) { zu[w[1]] = teile[w[0]].balken() > 0 && teile[w[1]].balken() > 0; }
        for &(e, hoch, da) in datei {
            let Some(i) = erste[e] else { continue };
            let t = &teile[i];
            if !t.hat_hals() || t.tab.is_some() || t.kreuz { continue; }
            let bit = if !haelse {
                if gesetzt.contains(&(t.stimme, t.takt)) || t.artikel & (BALKEN_ZU | BALKEN_NEU) != 0 { continue; }
                let davor = (0..i).rev().find(|&j| teile[j].stimme == t.stimme).is_some_and(|j| !teile[j].pause() && teile[j].takt == t.takt && teile[j].balken() > 0);
                if da == zu[i] || t.balken() == 0 || !davor { continue; }
                gesetzt.push((t.stimme, t.takt));
                if da { BALKEN_ZU } else { BALKEN_NEU }
            } else {
                // (der Balken hat die Richtung seiner ersten Note)
                let erste = t.gruppe.is_none_or(|g| gruppen[g][0] == i);
                match hoch.filter(|&h| erste && h != t.hals_oben) { Some(true) => HALS_HOCH, Some(false) => HALS_RUNTER, None => continue }
            };
            let Some((v, k, _)) = st.element_nr(e) else { continue };
            st.stimmen[v][k].artikel |= bit;
        }
        if haelse { break; }
        haelse = gesetzt.is_empty();
    }
}

/// Der Balken über einem Teil als `<beam>`, wie `balken_zeichnen` ihn legt.
pub(crate) fn balken_xml(teile: &[Teil], gruppen: &[Vec<usize>], i: usize) -> String {
    let Some(g) = teile[i].gruppe.map(|g| &gruppen[g]) else { return String::new() };
    let j = g.iter().position(|&k| k == i).unwrap();
    (1..=teile[i].balken()).map(|n| {
        let hat = |k: Option<usize>| k.and_then(|k| g.get(k)).is_some_and(|&k| teile[k].balken() >= n);
        let art = match (hat(j.checked_sub(1)), hat(Some(j + 1))) {
            (true, true) => "continue", (true, false) => "end", (false, true) => "begin",
            _ => if j == 0 { "forward hook" } else { "backward hook" },
        };
        format!("        <beam number=\"{}\">{}</beam>\n", n, art)
    }).collect()
}

/// Die zweite Note eines Tremolos, dessen erste `i` ist.
fn tremolo_partner(teile: &[Teil], i: usize) -> Option<usize> {
    let tu = teile[i].tuole.filter(|t| t.tremolo > 0)?;
    teile[i].naechster.filter(|&n| teile[n].tuole.is_some_and(|t| t.gruppe == tu.gruppe))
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
        // einen Viertelton höher (Ton::zeichen)
        8 | 9 => (gl::BE, 134.0),
        11.. => (gl::KREUZ, gl::KREUZ.mitte()),
        _ => (gl::AUFLOESUNG, gl::AUFLOESUNG.mitte()),
    }
}

/// Die Ausgabe eines Systems oder einer Zeile, mit ihrer Ausdehnung nach
/// oben und unten.
#[derive(Default)]
struct Ausgabe {
    g: Vec<[f64; 5]>,
    /// Wörter (Schrift 2 in `g` zeigt mit ihrer Nummer hierher).
    w: Vec<String>,
    l: Vec<[f64; 5]>,
    d: Vec<[f64; 6]>,
    /// Zu welchem Element `g`, `l` und `d` gehören; was gerade gezeichnet
    /// wird, gehört zu `wer`.
    von: [Vec<i64>; 3],
    wer: Option<usize>,
    treffer: Vec<(usize, [f64; 4])>,
    zeichen: Vec<(Marke, [f64; 4])>,
    /// Was gezeichnet ist, als Rechtecke (x0, y0, x1, y1): Zeichen über und
    /// unter dem System weichen ihnen aus (`oberkante`, `unterkante`).
    kaesten: Vec<[f64; 4]>,
    oben: f64,
    unten: f64,
    /// Die unterste Linie des Systems.
    boden: f64,
}

impl Ausgabe {
    /// Ein Zeichen (0), eine Linie (1) oder ein Dreieck (2) gehört zu `wer`.
    fn gehoert(&mut self, art: usize) { self.von[art].push(self.wer.map_or(-1, |e| e as i64)); }
    fn kasten(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.kaesten.push([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]);
        self.y(y0);
        self.y(y1);
    }
    /// Was seit dem Kasten `ab` gezeichnet ist, ist dieses Zeichen.
    fn zeichen(&mut self, ab: usize, art: Art, system: usize, pos: i64) {
        let Some(r) = self.kaesten[ab..].iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) else { return };
        self.zeichen.push((Marke { art, system, pos }, r));
    }
    /// Die Oberkante dessen, was zwischen x0 und x1 steht (höchstens die
    /// oberste Linie).
    fn oberkante(&self, x0: f64, x1: f64) -> f64 {
        self.kaesten.iter().filter(|k| k[0] < x1 && k[2] > x0).map(|k| k[1]).fold(0.0, f64::min)
    }
    /// Ebenso die Unterkante (mindestens die unterste Linie).
    fn unterkante(&self, x0: f64, x1: f64) -> f64 {
        self.kaesten.iter().filter(|k| k[0] < x1 && k[2] > x0).map(|k| k[3]).fold(self.boden, f64::max)
    }
    fn neu() -> Ausgabe { Ausgabe::hoch(4.0) }
    /// Für ein System, dessen Linien so hoch sind.
    fn hoch(h: f64) -> Ausgabe { Ausgabe { oben: 0.0, unten: h, boden: h, ..Default::default() } }
    fn y(&mut self, y: f64) { self.oben = self.oben.min(y); self.unten = self.unten.max(y); }

    /// Ein Zeichen mit der linken Kante der Tinte bei `x` und dem Punkt
    /// `bezug` (Einheiten über der Grundlinie) bei `y`.
    fn glyphe(&mut self, z: Glyphe, x: f64, y: f64, bezug: f64) { self.glyphe_k(z, x, y, bezug, 1.0); }
    /// Dasselbe, um `k` verkleinert (Schlüsselwechsel, Vorschlagsnoten).
    fn glyphe_k(&mut self, z: Glyphe, x: f64, y: f64, bezug: f64, k: f64) {
        self.gehoert(0);
        self.g.push([z.code as f64, x - z.links / S * k, y + (bezug - OBERLAENGE) / S * k, GROESSE * k, 0.0]);
        self.kasten(x, y - (z.oben - bezug) / S * k, x + z.b() * k, y + (bezug - z.unten) / S * k);
    }
    /// Ein Textzeichen, mittig bei (x, y), `hoehe` hoch.
    fn text(&mut self, c: char, x: f64, y: f64, hoehe: f64) {
        self.gehoert(0);
        self.g.push([c as u32 as f64, x, y, hoehe, 1.0]);
        self.kasten(x - hoehe * 0.3, y - hoehe / 2.0, x + hoehe * 0.3, y + hoehe / 2.0);
    }
    /// Ein Wort, rechtsbündig bis `x`, Grundlinie bei `y`, Schriftgröße
    /// `groesse` (seine Breite kennt nur das Programm).
    fn wort(&mut self, text: &str, x: f64, y: f64, groesse: f64) { self.wort_an(text, x, y, groesse, 2.0); }
    /// Ein Wort, `x` ist sein rechtes Ende (2), seine Mitte (3) oder sein
    /// Anfang (4, aufrecht 6).
    fn wort_an(&mut self, text: &str, x: f64, y: f64, groesse: f64, schrift: f64) {
        self.gehoert(0);
        self.g.push([self.w.len() as f64, x, y, groesse, schrift]);
        self.w.push(text.to_string());
        let b = groesse * LIED_ZEICHEN * text.chars().count() as f64;
        let x0 = x - match schrift as i32 { 2 => b, 4 | 6 => 0.0, _ => b / 2.0 };
        self.kasten(x0, y - 0.75 * groesse, x0 + b, y + 0.25 * groesse);
    }
    fn linie(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, dicke: f64) {
        self.gehoert(1);
        self.l.push([x1, y1, x2, y2, dicke]);
        let h = dicke / 2.0;
        self.kaesten.push([x1.min(x2) - h, y1.min(y2), x1.max(x2) + h, y1.max(y2)]);
        self.y(y1);
        self.y(y2);
    }
    fn dreieck(&mut self, a: (f64, f64), b: (f64, f64), c: (f64, f64)) {
        self.gehoert(2);
        self.d.push([a.0, a.1, b.0, b.1, c.0, c.1]);
        self.kasten(a.0.min(b.0).min(c.0), a.1.min(b.1).min(c.1), a.0.max(b.0).max(c.0), a.1.max(b.1).max(c.1));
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
    /// Eine andere Ausgabe um (dx, dy) verschoben hinzunehmen.
    fn dazu(&mut self, a: &Ausgabe, dx: f64, dy: f64) {
        let n = self.w.len() as f64;
        for g in &a.g { self.g.push([if g[4] >= 2.0 { g[0] + n } else { g[0] }, g[1] + dx, g[2] + dy, g[3], g[4]]); }
        self.w.extend(a.w.iter().cloned());
        for l in &a.l { self.l.push([l[0] + dx, l[1] + dy, l[2] + dx, l[3] + dy, l[4]]); }
        for d in &a.d { self.d.push([d[0] + dx, d[1] + dy, d[2] + dx, d[3] + dy, d[4] + dx, d[5] + dy]); }
        for (v, w) in self.von.iter_mut().zip(&a.von) { v.extend(w); }
        for (e, r) in &a.treffer { self.treffer.push((*e, [r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy])); }
        for (m, r) in &a.zeichen { self.zeichen.push((*m, [r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy])); }
        self.y(a.oben + dy);
        self.y(a.unten + dy);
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

/// Ein Bogen von (x1, y1) bis (x2, y2), `s` = +1 nach unten gewölbt, `h`
/// hoch; in der Mitte 0.16 dick.
fn bogen(a: &mut Ausgabe, (x1, y1): (f64, f64), (x2, y2): (f64, f64), s: f64, h: f64) {
    let l = (x2 - x1).max(0.5);
    let kurve = |h: f64| bezier([(x1, y1), (x1 + l / 4.0, y1 + s * h * 4.0 / 3.0), (x2 - l / 4.0, y2 + s * h * 4.0 / 3.0), (x2, y2)], 16);
    let aussen = kurve(h);
    let innen = kurve(h - 0.16);
    a.streifen(&aussen, &innen);
}

/// Ein Bogen zwischen zwei Systemen, steil: gewölbt und dick quer zur
/// Sehne (nicht senkrecht wie `bogen`), `s` = +1 zur Seite nach unten.
fn bogen_quer(a: &mut Ausgabe, (x1, y1): (f64, f64), (x2, y2): (f64, f64), s: f64, h: f64) {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let l = (dx * dx + dy * dy).sqrt().max(0.5);
    let (nx, ny) = (-dy / l * s, dx / l * s);
    let kurve = |h: f64| {
        let k = h * 4.0 / 3.0;
        bezier([(x1, y1), (x1 + dx / 4.0 + nx * k, y1 + dy / 4.0 + ny * k),
                (x2 - dx / 4.0 + nx * k, y2 - dy / 4.0 + ny * k), (x2, y2)], 16)
    };
    let aussen = kurve(h);
    let innen = kurve(h - 0.16);
    a.streifen(&aussen, &innen);
}

/// Ein Haltebogen von x1 bis x2 auf Höhe y, `s` = +1 nach unten gewölbt.
fn haltebogen(a: &mut Ausgabe, x1: f64, x2: f64, y: f64, s: f64) {
    let l = (x2 - x1).max(0.5);
    let h = (0.12 * l + 0.25).clamp(0.35, 0.9);
    bogen(a, (x1, y), (x2, y), s, h);
}

/// Fähnchen am Hals bei x (Mitte), Ende `ey`; `oben`: Hals nach oben, die
/// Fähnchen hängen nach unten.
fn faehnchen(a: &mut Ausgabe, x: f64, ey: f64, oben: bool, anzahl: i32) { faehnchen_k(a, x, ey, oben, anzahl, 1.0); }

/// Dasselbe, um `g` verkleinert (Vorschlagsnoten).
fn faehnchen_k(a: &mut Ausgabe, x: f64, ey: f64, oben: bool, anzahl: i32, g: f64) {
    let s = if oben { 1.0 } else { -1.0 };
    let x0 = x - HALS * g / 2.0;
    for k in 0..anzahl {
        let y0 = ey + s * k as f64 * 0.75 * g;
        let p = |dx: f64, dy: f64| (x0 + dx * g, y0 + s * dy * g);
        let aussen = bezier([p(0.0, 0.0), p(0.15, 0.9), p(1.25, 1.2), p(0.95, 2.8)], 12);
        let innen = bezier([p(0.0, 0.8), p(0.3, 1.5), p(1.15, 1.8), p(0.95, 2.8)], 12);
        a.streifen(&aussen, &innen);
    }
}

/// Wo die Vorzeichen der Tonart stehen (Lage über der untersten Linie im
/// Violinschlüssel); andere Schlüssel verschieben die Reihe.
const KREUZ_LAGEN: [i32; 7] = [8, 5, 9, 6, 3, 7, 4];
const BE_LAGEN: [i32; 7] = [4, 7, 3, 6, 2, 5, 1];

/// Das Zeichen eines Schlüssels (keins: Schlagzeug, Tabulatur), seine Lage, sein Bezug.
fn schluessel_glyphe(s: Schluessel) -> Option<(Glyphe, f64, f64)> {
    if matches!(s, Schluessel::Schlagzeug | Schluessel::Tab) { return None; }
    let (zeichen, linie) = s.auf_linie();
    let (g, bezug) = match zeichen {
        'F' => (gl::BASSSCHLUESSEL, gl::BEZUG_BASS),
        'C' => (gl::ALTSCHLUESSEL, gl::ALTSCHLUESSEL.mitte()),
        _ => (gl::VIOLINSCHLUESSEL, gl::BEZUG_VIOLIN),
    };
    Some((g, 5.0 - linie as f64, bezug))
}

/// Breite eines Schlüssels.
fn schluessel_breite(s: Schluessel) -> f64 { schluessel_glyphe(s).map(|g| g.0.b()).unwrap_or(2.2) }

/// Ein Schlüssel ab `x`, um `k` verkleinert: das Zeichen, für Schlagzeug zwei
/// Balken, dazu die kleine 8; für eine Tabulatur das Wort untereinander.
fn schluessel_zeichnen(a: &mut Ausgabe, s: Schluessel, x: f64, k: f64) {
    if s == Schluessel::Tab {
        let h = (a.boden / 3.0).min(2.0);
        for (i, c) in "TAB".chars().enumerate() { a.text(c, x + 1.0, a.boden / 2.0 + h * (i as f64 - 1.0), 0.8 * h); }
        return;
    }
    let Some((g, y, bezug)) = schluessel_glyphe(s) else {
        for b in [0.7, 1.5] { a.linie(x + b * k, 2.0 - k, x + b * k, 2.0 + k, 0.45 * k); }
        return;
    };
    a.glyphe_k(g, x, y, bezug, k);
    let o = s.grund().1;
    let (xm, y) = if o < 0 { (x + g.b() * k / 2.0, y + (bezug - g.unten) / S * k + 0.7 * k) } else { (x + g.b() * k * 0.6, y - (g.oben - bezug) / S * k - 0.5 * k) };
    let zahl = match o.abs() { 0 => "", 1 => "8", _ => "15" };
    for (i, c) in zahl.chars().enumerate() { a.text(c, xm + 0.7 * k * (i as f64 - (zahl.len() - 1) as f64 / 2.0), y, 1.3 * k); }
}

/// Eine Tonart ab `x` (ohne Ausgabe: nur messen); mit `alt` vorher die
/// Auflösungszeichen, die der Wechsel verlangt. Liefert die Breite.
fn tonart_zeichnen(a: Option<&mut Ausgabe>, x: f64, s: Schluessel, tonart: i32, alt: Option<i32>) -> f64 {
    let s = s.grund().0;
    if matches!(s, Schluessel::Schlagzeug | Schluessel::Tab) { return 0.0; }
    let verschub = (Schluessel::Violin.unten() - s.unten() + 3).rem_euclid(7) - 3;
    let lage = |alter: i32, k: usize| {
        let l = if alter > 0 { KREUZ_LAGEN[k] } else { BE_LAGEN[k] };
        // im Tenorschlüssel lägen zwei Kreuze über dem System
        if s == Schluessel::Tenor && l > 7 && alter > 0 { return l - 7; }
        match l + verschub { p if p > 9 => l - 7, p if p < -1 => l + 7, _ => l }
    };
    // (Lage, Vorzeichen) in der Reihenfolge des Zeichnens
    let mut zeichen: Vec<(i32, i32)> = Vec::new();
    if let Some(alt) = alt {
        // aufgelöst wird, was die neue Tonart nicht mehr hat
        let bleibt = if alt.signum() == tonart.signum() { tonart.unsigned_abs().min(alt.unsigned_abs()) as usize } else { 0 };
        for k in bleibt..alt.unsigned_abs() as usize { zeichen.push((lage(alt, k), 0)); }
    }
    for k in 0..tonart.unsigned_abs() as usize { zeichen.push((lage(tonart, k), tonart.signum())); }
    let mut aus = a;
    let mut w = 0.0;
    for (i, &(l, alter)) in zeichen.iter().enumerate() {
        let (g, b) = vz_glyphe(alter);
        if let Some(a) = aus.as_deref_mut() { a.glyphe(g, x + w, 4.0 - (l + verschub) as f64 / 2.0, b); }
        w += 0.9;
        // zwischen Auflösung und neuer Tonart ein wenig Luft
        if alter == 0 && zeichen.get(i + 1).is_some_and(|z| z.1 != 0) { w += 0.3; }
    }
    if !zeichen.is_empty() { w += 0.5; }
    w
}

/// Die Glyphen einer Stärke, Buchstabe für Buchstabe.
fn staerke_glyphen(v: u8) -> impl Iterator<Item = Glyphe> {
    crate::modell::staerke_name(v).chars().map(|c| match c { 'p' => gl::DYN_P, 'm' => gl::DYN_M, 's' => gl::DYN_S, 'z' => gl::DYN_Z, _ => gl::DYN_F })
}
fn staerke_breite(v: u8) -> f64 { staerke_glyphen(v).map(|g| g.v()).sum() }

/// Eine Taktart ab `x`; liefert die Breite.
fn taktart_zeichnen(a: Option<&mut Ausgabe>, x: f64, ((z, n), bild): Taktart) -> f64 {
    if bild == Some(Taktbild::Frei) { return 0.0; }
    if bild == Some(Taktbild::Zeichen) {
        let g = if n == 4 { gl::TAKT_C } else { gl::TAKT_HALB };
        if let Some(a) = a { let y = a.boden / 2.0; a.glyphe(g, x, y, g.mitte()); }
        return g.b() + 0.6;
    }
    let oben = crate::taktart::zaehler((z, n), &bild);
    let unten = n.to_string();
    let b = 1.4 * oben.len().max(unten.len()) as f64;
    if let Some(a) = a {
        let m = a.boden / 2.0;
        for (zahl, y) in [(&oben, m - 1.0), (&unten, m + 1.0)] {
            let w = 1.4 * zahl.len() as f64;
            for (k, c) in zahl.chars().enumerate() {
                a.text(c, x + (b - w) / 2.0 + 0.7 + 1.4 * k as f64, y, if c == '+' { 1.2 } else { 2.0 });
            }
        }
    }
    b + 0.6
}

/// Der Kopf einer Zeile in einem System: Schlüssel (in einer Spalte der
/// Breite `schl_b`, damit die Systeme gleich weit kommen), Tonart (dasselbe
/// mit `ton_b`), wenn verlangt die Taktart. Liefert seine Breite (ohne Ausgabe: nur messen).
fn zeilenkopf(a: Option<&mut Ausgabe>, s: Schluessel, schl_b: f64, (tonart, ton_b): (i32, f64), takt: Option<Taktart>) -> f64 {
    let mut aus = a;
    if let Some(a) = aus.as_deref_mut() { schluessel_zeichnen(a, s, 0.5, 1.0); }
    let mut x = 0.5 + schl_b + 0.8;
    x += tonart_zeichnen(aus.as_deref_mut(), x, s, tonart, None).max(ton_b);
    if let Some(t) = takt { x += taktart_zeichnen(aus, x, t); }
    x
}

/// Eine Spalte: alles, was zur selben Zeit beginnt.
struct Spalte {
    start: i64,
    teile: Vec<usize>,
    vor: f64,
    dehnbar: f64,
    mindest: f64,
    /// Platz für einen Schlüsselwechsel vor der Spalte, und wo er beginnt.
    schl: f64,
    x_schl: f64,
}

/// Ein Takt: seine Spalten und Breiten.
struct Takt {
    start: i64,
    ende: i64,
    spalten: Vec<Spalte>,
    /// Ganztaktpausen, mittig im Takt.
    mitte: Vec<usize>,
    fest: f64,
    dehnbar: f64,
    /// Breite der Wechsel (Tonart, Taktart) an seinem Anfang, mitten in einer Zeile.
    wechsel: f64,
    auf: bool,
    zu: bool,
    strich: Strich,
    // ---- Lage in der Zeile
    x0: f64,
    x_auf: f64,
    x_ende: f64,
    /// Platz für einen Schlüsselwechsel vor dem Taktstrich am Ende.
    schl_ende: f64,
    x_schl: f64,
}

/// Von der Spalte `j` bis `bis` (ohne: bis zum Taktende) mindestens `w`
/// Platz, gleichmäßig auf die Spalten dazwischen verteilt.
fn platz_machen(t: &mut Takt, j: usize, bis: Option<usize>, w: f64) {
    let w = if bis.is_some() { w } else { w - RAND - 0.3 };
    let bis = bis.unwrap_or(t.spalten.len());
    if bis <= j { return; }
    let da: f64 = t.spalten[j..bis].iter().map(|s| s.dehnbar).sum();
    let da_mindest: f64 = t.spalten[j..bis].iter().map(|s| s.mindest).sum();
    let n = (bis - j) as f64;
    for s in t.spalten[j..bis].iter_mut() {
        if w > da { s.dehnbar += (w - da) / n; t.dehnbar += (w - da) / n; }
        if w > da_mindest { s.mindest += (w - da_mindest) / n; }
    }
}

/// Wie weit ein Teil nach rechts mindestens reicht (Köpfe, Punkte).
fn mindestbreite(t: &Teil) -> f64 {
    if t.pause() { return t.pausen_glyphe().0.b() + 0.5 * t.punkte as f64 + 0.3; }
    let rechts = if t.hals_oben && t.koepfe.iter().any(|k| k.versetzt) { 2.0 * t.kopf().b() - HALS } else { t.kopf().b() };
    t.verschub + rechts + 0.5 * t.punkte as f64 + if t.artikel & ZUR_NAECHSTEN != 0 { 1.8 } else if ZIEHEN.iter().any(|b| t.artikel & b != 0) { 1.4 } else if t.tuole.is_some_and(|t| t.tremolo > 0) { 2.6 } else { 0.3 } + t.kleine_breite(true)
}

/// Zwei Stimmen eines Systems in einer Spalte, die sich zu nahe kommen
/// (Sekunde, Einklang verschiedener Werte, gekreuzt): die obere rückt nach
/// rechts.
fn ausweichen(teile: &mut [Teil], spalte: &[usize]) {
    let noten = |oben: bool| spalte.iter().copied()
        .filter(|&i| !teile[i].pause() && teile[i].sichtbar() && teile[i].oben_stimme() == oben).collect::<Vec<usize>>();
    let (oben, unten) = (noten(true), noten(false));
    for &o in &oben {
        for &u in &unten {
            let (a, b) = (&teile[o], &teile[u]);
            if a.system != b.system { continue; }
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
        let unten = !t.oben_stimme();
        let andere: Vec<usize> = spalte.iter().copied()
            .filter(|&i| i != k && teile[i].system == t.system && !teile[i].pause() && teile[i].sichtbar()
                && !teile[i].oben_stimme() != unten).collect();
        if andere.is_empty() { continue; }
        let (oben_kante, unten_kante) = t.senkrecht();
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
        !t.oben_stimme()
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

/// Die Läufe von Takten, die zusammen eine Mehrtaktpause sind (nur wenn das
/// Stück es will): alle Stimmen schweigen, und dazwischen steht nichts -- kein
/// Wechsel, kein Strich, kein Text.
pub(crate) fn mehrtaktpausen(st: &Stueck, teile: &[Teil], takte: &[crate::modell::Takt]) -> Vec<std::ops::Range<usize>> {
    let mut aus: Vec<std::ops::Range<usize>> = Vec::new();
    if !st.mehrtaktpausen { return aus; }
    let mut laut = vec![false; takte.len()];
    for t in teile {
        if !t.pause() || t.artikel != 0 { laut[t.takt] = true; }
    }
    let stellen: std::collections::BTreeSet<i64> = st.anweisungen.keys().chain(st.schluessel_wechsel.keys()).map(|k| k.1)
        .chain(st.grenzen.iter().filter(|(_, g)| **g != Default::default()).map(|(&p, _)| p)).collect();
    for (m, t) in takte.iter().enumerate() {
        let (z, n) = st.taktart_an(t.start);
        if laut[m] || t.laenge != GANZE * z / n || stellen.range(t.start + 1..t.ende()).next().is_some() { continue; }
        match aus.last_mut() {
            Some(r) if r.end == m && !stellen.contains(&t.start) => r.end = m + 1,
            _ => aus.push(m..m + 1),
        }
    }
    aus.retain(|r| r.len() > 1);
    aus
}

/// (4)+(5) Das ganze Stück auf Zeilen der Breite `breite`.
#[cfg(test)]
pub fn setzen(st: &Stueck, breite: f64) -> Satz { setzen_seiten(st, breite, 0.0) }

/// Der Satz auf Seiten der Höhe `seite` (0: eine endlose Seite): Seite p
/// reicht von y = p · seite bis (p + 1) · seite, keine Zeile über die Grenze.
pub fn setzen_seiten(st: &Stueck, breite: f64, seite: f64) -> Satz {
    let verteilt = st.auf_linien(None);
    let st = verteilt.as_ref().unwrap_or(st);
    let mut teile = teile(st);
    crate::tab::auf_saiten(st, &mut teile);
    vorzeichen(st, &mut teile);
    mehrstimmig(&mut teile);
    let gruppen = balken_gruppen(st, &mut teile);
    let systeme = st.systeme();
    // Ein Tab-System, das die Noten darüber zeigt: ihre Griffe, selbst ist es leer.
    let spiegel: Vec<Option<std::collections::BTreeMap<usize, Vec<crate::tab::Griff>>>> =
        (0..systeme).map(|s| st.tab_von(s).map(|von| st.griffe(&teile, von, s))).collect();
    for t in teile.iter_mut() { if spiegel[t.system].is_some() { t.unsichtbar = true; } }
    let hoehe: Vec<f64> = (0..systeme).map(|s| st.hoehe(s)).collect();
    let mut mtakte = st.takte_bis(st.laenge());
    // Eine Mehrtaktpause ist ab hier ein Takt; seine Pausen zeichnet der
    // Balken mit der Zahl, anklicken lassen sie sich weiter.
    let laeufe = mehrtaktpausen(st, &teile, &mtakte);
    let mut mehrtakt: std::collections::BTreeMap<usize, (usize, Vec<usize>)> = Default::default();
    if !laeufe.is_empty() {
        let mut neu = Vec::new();
        let mut stelle = vec![0usize; mtakte.len()];
        for (m, t) in mtakte.into_iter().enumerate() {
            match laeufe.iter().find(|r| r.contains(&m)) {
                Some(r) if m > r.start => { let l: &mut crate::modell::Takt = neu.last_mut().unwrap(); l.laenge += t.laenge; }
                Some(r) => { mehrtakt.insert(neu.len(), (r.len(), Vec::new())); neu.push(t); }
                None => neu.push(t),
            }
            stelle[m] = neu.len() - 1;
        }
        mtakte = neu;
        for (k, t) in teile.iter_mut().enumerate() {
            t.takt = stelle[t.takt];
            let Some(p) = mehrtakt.get_mut(&t.takt) else { continue };
            if t.sichtbar() { p.1.push(k); }
            t.unsichtbar = true;
        }
    }
    let grenze = |p: i64| st.grenzen.get(&p).cloned().unwrap_or_default();
    // Links von den Systemen: die Klammer, davor die Namen der Instrumente
    // (die erste Zeile hat die vollen, die anderen die Abkürzungen).
    let instrumente = st.instrumente();
    let verbunde = st.verbunde();
    let klammer = if instrumente.iter().any(|i| i.systeme.len() > 1) { KLAMMER_BREITE } else { 0.0 }
        + if verbunde.is_empty() { 0.0 } else { VERBUND_BREITE };
    let name = |i: usize, z: usize| -> &str {
        let n = &instrumente[i].name;
        if z == 0 { &n.name } else { &n.kurz }
    };
    let raender = [0, 1].map(|z| {
        let b = (0..instrumente.len()).map(|i| INSTRUMENT * LIED_ZEICHEN * name(i, z).chars().count() as f64).fold(0.0, f64::max);
        klammer + if b > 0.0 { b + 0.6 } else { 0.0 }
    });
    let dx = |z: usize| raender[z.min(1)];
    let gesamt = breite;
    let breite = |z: usize| gesamt - dx(z);

    // Takte und Spalten.
    // Der Platz der Vorzeichen an einer Stelle, in allen Systemen gleich: in
    // einer geschriebenen Partitur hat jedes andere.
    let ton_breite = |pos: i64, alt: bool| -> f64 {
        (0..systeme).map(|s| tonart_zeichnen(None, 0.0, st.schluessel_an(s, pos), st.tonart_in(s, pos), alt.then(|| st.tonart_in(s, pos - 1)))).fold(0.0, f64::max)
    };
    let mut takte: Vec<Takt> = Vec::new();
    let mut i = 0;
    for (m, mt) in mtakte.iter().enumerate() {
        let a = i;
        while i < teile.len() && teile[i].takt == m { i += 1; }
        let sichtbar: Vec<usize> = (a..i).filter(|&k| teile[k].sichtbar()).collect();
        let mitte: Vec<usize> = sichtbar.iter().copied().filter(|&k| teile[k].ganztakt).collect();
        let mut spalten: Vec<Spalte> = Vec::new();
        for &k in sichtbar.iter().filter(|&&k| !teile[k].ganztakt) {
            match spalten.iter_mut().find(|s| s.start == teile[k].start) {
                Some(s) => s.teile.push(k),
                None => spalten.push(Spalte { start: teile[k].start, teile: vec![k], vor: 0.0, dehnbar: 0.0, mindest: 0.0, schl: 0.0, x_schl: 0.0 }),
            }
        }
        // Ein Akkordsymbol und eine Ziffer bekommen ihre Spalte, auch mitten in einer Note.
        for (&(s, pos), a) in &st.anweisungen {
            if (a.akkord.is_none() && a.figuren.is_none()) || s >= systeme || !(mt.start..mt.ende()).contains(&pos) || spalten.iter().any(|s| s.start == pos) { continue; }
            spalten.push(Spalte { start: pos, teile: vec![], vor: 0.0, dehnbar: 0.0, mindest: 0.0, schl: 0.0, x_schl: 0.0 });
        }
        spalten.sort_by_key(|s| s.start);
        let ga = grenze(mt.start);
        let ge = grenze(mt.ende());
        let mut fest = RAND;
        if ga.auf { fest += AUF_BREITE; }
        if ge.zu { fest += ZU_BREITE; }
        let mut dehnbar = 0.0;
        if spalten.is_empty() {
            dehnbar = if mehrtakt.contains_key(&m) { MEHRTAKT } else { GANZTAKT } - RAND;
        } else {
            for j in 0..spalten.len() {
                ausweichen(&mut teile, &spalten[j].teile);
                pausen_ausweichen(&mut teile, &spalten[j].teile);
                let naechste = spalten.get(j + 1).map(|s| s.start).unwrap_or(mt.ende());
                let s = &mut spalten[j];
                s.dehnbar = abstand(naechste - s.start);
                s.vor = s.teile.iter().map(|&k| teile[k].vor()).fold(0.0, f64::max);
                s.mindest = s.teile.iter().map(|&k| mindestbreite(&teile[k])).fold(0.0, f64::max);
                // zwei Stärken dicht nacheinander stehen nebeneinander
                for &k in &s.teile {
                    let Some(v) = teile[k].staerke else { continue };
                    if teile[k].naechster.is_some_and(|n| teile[n].staerke.is_some() && teile[n].start == naechste) {
                        s.mindest = s.mindest.max(staerke_breite(v) + 0.3);
                        s.dehnbar = s.dehnbar.max(s.mindest);
                    }
                }
                fest += s.vor;
                dehnbar += s.dehnbar;
            }
        }
        let mut wechsel = 0.0;
        if m > 0 {
            if ga.tonart.is_some() {
                wechsel += ton_breite(mt.start, true);
            }
            if let Some(t) = ga.takt { wechsel += taktart_zeichnen(None, 0.0, (t, ga.taktbild.clone())); }
            if wechsel > 0.0 { wechsel += 0.4; }
        }
        takte.push(Takt { start: mt.start, ende: mt.ende(), spalten, mitte, fest, dehnbar, wechsel, auf: ga.auf, zu: ge.zu,
                          strich: ge.strich, x0: 0.0, x_auf: 0.0, x_ende: 0.0, schl_ende: 0.0, x_schl: 0.0 });
    }

    // Liedtext: eine Spalte macht Platz für die Hälfte ihrer Silben rechts
    // und die Hälfte der Silben der nächsten Spalte links (je Zeile des
    // Texts, eine getrennte Silbe noch für den Strich); über den Taktstrich
    // zählt, was zwischen den Spalten schon liegt.
    let platz = |k: usize| -> Vec<((usize, u8), f64, f64)> {
        let name = namen_von(st, &teile[k]).iter().map(|n| silben_breite(&n.1) * NAMEN / LIED / 2.0 + 0.15).reduce(f64::max).map(|h| ((usize::MAX, 0), h, h));
        teile[k].silben.iter().filter(|(_, s)| !s.melisma()).map(|(n, s)| {
            let h = silben_breite(&s.text) / 2.0 + 0.25;
            ((teile[k].stimme, *n), h, h + if s.trenn { 0.9 } else { 0.0 })
        }).chain(name).collect()
    };
    let spalten_platz: Vec<Vec<Vec<((usize, u8), f64, f64)>>> = takte.iter()
        .map(|t| t.spalten.iter().map(|s| s.teile.iter().flat_map(|&k| platz(k)).collect()).collect()).collect();
    for m in 0..takte.len() {
        for j in 0..takte[m].spalten.len() {
            let (naechste, abzug) = if j + 1 < takte[m].spalten.len() { (spalten_platz[m].get(j + 1), 0.0) }
                else { (spalten_platz.get(m + 1).and_then(|t| t.first()), RAND + 0.3) };
            let mut braucht: f64 = 0.0;
            for &(reihe, _, rechts) in &spalten_platz[m][j] {
                let links = naechste.and_then(|n| n.iter().filter(|p| p.0 == reihe).map(|p| p.1).reduce(f64::max)).unwrap_or(0.0);
                braucht = braucht.max(rechts + links - abzug);
            }
            for &(reihe, links, _) in naechste.map(|n| n.as_slice()).unwrap_or(&[]) {
                if !spalten_platz[m][j].iter().any(|p| p.0 == reihe) { braucht = braucht.max(links - abzug); }
            }
            let t = &mut takte[m];
            let s = &mut t.spalten[j];
            if braucht > s.dehnbar {
                t.dehnbar += braucht - s.dehnbar;
                s.dehnbar = braucht;
            }
            s.mindest = s.mindest.max(braucht);
        }
    }

    // Akkordsymbole: zwischen zweien eines Systems ist Platz für das erste,
    // gleichmäßig auf die Spalten dazwischen verteilt (über einen Taktstrich
    // liegt der Platz um ihn schon da).
    for s in 0..systeme {
        let folge: Vec<(usize, usize, f64)> = st.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)).filter_map(|(&(_, pos), a)| {
            let t = a.akkord.as_ref()?;
            let w = akkord_breite_mit(t, st.griffbild(s, t).as_ref()) + 0.8;
            let m = takte.iter().position(|t| t.start <= pos && pos < t.ende)?;
            Some((m, takte[m].spalten.iter().position(|sp| sp.start == pos)?, w))
        }).collect();
        for (i, &(m, j, w)) in folge.iter().enumerate() {
            // bis zum nächsten Symbol im selben oder im nächsten Takt, sonst bis zum Taktende
            platz_machen(&mut takte[m], j, folge.get(i + 1).filter(|f| f.0 == m).map(|f| f.1), w);
        }
        // Ebenso zwischen „Ped." und dem Zeichen, das es aufhebt.
        for (von, bis) in st.pedale(s) {
            let Some(m) = takte.iter().position(|t| t.start <= von && von < t.ende) else { continue };
            if bis > takte[m].ende { continue; }
            let Some(j) = takte[m].spalten.iter().position(|sp| sp.start == von) else { continue };
            let nach = takte[m].spalten.iter().position(|sp| sp.start >= bis);
            platz_machen(&mut takte[m], j, nach, (gl::PEDAL.b() + gl::PEDAL_AUF.b()) * PEDAL + 0.8);
        }
    }

    // Schlüsselwechsel, verkleinert: an einer Taktgrenze vor dem Taktstrich
    // (am Zeilenende zeigt er an, was die nächste Zeile bringt), mitten im
    // Takt vor der Spalte, in der er gilt. (System, Takt, Spalte, Schlüssel)
    let mut schl_wechsel: Vec<(usize, usize, Option<usize>, Schluessel, i64)> = Vec::new();
    for (&(s, pos), &k) in &st.schluessel_wechsel {
        if s >= systeme { continue; }
        let ort = if let Some(m) = takte.iter().position(|t| t.ende == pos) { (m, None) }
            else if let Some(m) = takte.iter().position(|t| t.start < pos && pos < t.ende) {
                (m, takte[m].spalten.iter().position(|sp| sp.start >= pos))
            } else { continue };
        let w = schluessel_breite(k) * KLEIN + 0.5;
        let t = &mut takte[ort.0];
        match ort.1 {
            Some(j) => { if w > t.spalten[j].schl { t.fest += w - t.spalten[j].schl; t.spalten[j].schl = w; } }
            None => { if w > t.schl_ende { t.fest += w - t.schl_ende; t.schl_ende = w; } }
        }
        schl_wechsel.push((s, ort.0, ort.1, k, pos));
    }

    // Zeilen: so viele Takte, wie passen (mindestens einer). Der Kopf zeigt
    // die Tonart des ersten Takts und die Taktart, wenn sie dort beginnt.
    let schl_b = st.schluessel.iter().chain(st.schluessel_wechsel.values()).map(|&s| schluessel_breite(s)).fold(0.0, f64::max);
    let kopf_takt = |m: usize| -> Option<Taktart> {
        if m == 0 { return Some(((st.zaehler, st.nenner), st.taktbild.clone())); }
        let g = grenze(mtakte[m].start);
        g.takt.map(|t| (t, g.taktbild))
    };
    let kopf_breite = |m: usize| -> f64 {
        zeilenkopf(None, Schluessel::Violin, schl_b, (0, ton_breite(mtakte[m].start, false)), kopf_takt(m))
    };
    // Endet eine Zeile vor einem Wechsel von Tonart oder Taktart, kündigt
    // ihr Ende ihn hinter dem Taktstrich an (so breit wie der Wechsel
    // mitten in einer Zeile).
    let wechsel_breiten: Vec<f64> = takte.iter().map(|t| t.wechsel).collect();
    let warnung = |m: usize| wechsel_breiten.get(m).copied().unwrap_or(0.0);
    let mut zeilen: Vec<std::ops::Range<usize>> = Vec::new();
    let mut a = 0;
    while a < takte.len() {
        let mut w = kopf_breite(a);
        let mut b = a;
        // (Auftakt und zweite Hälfte eines geteilten Takts zählen nicht)
        let mut volle = 0;
        while b < takte.len() {
            if b > a && grenze(takte[b].start).umbruch > 0 { break; }
            let voll = st.takte_je_zeile > 0 && st.takt_an(takte[b].start).versatz == 0;
            if voll && volle == st.takte_je_zeile { break; }
            volle += voll as usize;
            // verlangte Takte dürfen enger stehen
            let eng = if st.takte_je_zeile > 0 { ENGER } else { 1.0 };
            let tw = takte[b].fest + takte[b].dehnbar * eng + if b > a { takte[b].wechsel } else { 0.0 };
            if b > a && w + tw + warnung(b + 1) > breite(zeilen.len()) { break; }
            w += tw;
            b += 1;
        }
        zeilen.push(a..b);
        a = b;
    }

    // x je Spalte und Teil, gestreckt auf die Breite; dazu die Spalten für
    // den Spielkopf (Beginn, x) je Zeile.
    let mut zeilen_breite: Vec<f64> = Vec::new();
    // der letzte Taktstrich der Zeile (dahinter die Ankündigung)
    let mut zeilen_strich: Vec<f64> = Vec::new();
    let mut kopf_x: Vec<f64> = Vec::new();
    let mut kopf_spalten: Vec<(i64, f64, usize)> = Vec::new();
    let mut zeile_von_takt = vec![0usize; takte.len()];
    for (z, r) in zeilen.iter().enumerate() {
        let kopf = kopf_breite(r.start);
        kopf_x.push(kopf);
        let ankuendigung = warnung(r.end);
        let fest: f64 = takte[r.clone()].iter().map(|t| t.fest).sum::<f64>()
            + takte[r.clone()].iter().skip(1).map(|t| t.wechsel).sum::<f64>() + ankuendigung;
        let dehnbar: f64 = takte[r.clone()].iter().map(|t| t.dehnbar).sum();
        let natuerlich = kopf + fest + dehnbar;
        let letzte = z + 1 == zeilen.len();
        let mut f = ((breite(z) - kopf - fest) / dehnbar).max(0.3);
        if letzte && f > 1.0 && natuerlich < 0.8 * breite(z) { f = 1.0; }
        let mut x = kopf;
        for m in r.clone() {
            zeile_von_takt[m] = z;
            let erster = m == r.start;
            let takt = &mut takte[m];
            takt.x0 = x;
            if !erster { x += takt.wechsel; }
            takt.x_auf = x;
            if takt.auf { x += AUF_BREITE; }
            let x_inhalt = x;
            x += RAND;
            if takt.spalten.is_empty() {
                kopf_spalten.push((takt.start, x_inhalt, z));
                x += takt.dehnbar * f;
            }
            for s in takt.spalten.iter_mut() {
                s.x_schl = x;
                x += s.schl;
                x += s.vor;
                kopf_spalten.push((s.start, x, z));
                for &k in &s.teile {
                    teile[k].x = x + teile[k].verschub;
                    teile[k].zeile = z;
                }
                x += (s.dehnbar * f).max(s.mindest);
            }
            for &k in &takt.mitte {
                teile[k].x = (x_inhalt + x) / 2.0 - gl::PAUSE_1.b() / 2.0;
                teile[k].zeile = z;
                // Die Mitte des Takts steht erst jetzt fest: was dort steht, weicht sie aus.
                let (l, r) = (teile[k].x - 0.3, teile[k].rechts() + 0.3);
                let mut dort: Vec<usize> = takt.spalten.iter().flat_map(|s| s.teile.iter().copied())
                    .filter(|&i| !teile[i].pause() && teile[i].x - teile[i].vor() < r && teile[i].rechts() > l).collect();
                dort.push(k);
                pausen_ausweichen(&mut teile, &dort);
            }
            takt.x_schl = x;
            x += takt.schl_ende;
            if takt.zu { x += ZU_BREITE; }
            takt.x_ende = x;
        }
        zeilen_strich.push(x);
        zeilen_breite.push(x + ankuendigung);
    }
    // Unsichtbare Teile: Zeile wie ihr Takt (für Bögen und Klammern).
    for t in teile.iter_mut() {
        if t.unsichtbar { t.zeile = zeile_von_takt[t.takt]; }
    }

    // Balken: Hals-Enden der Gruppen (die Lage der Balken braucht die x).
    // Gemessen wird am Kopf, der dem Balken am nächsten liegt.
    let mut balken_linien: Vec<(f64, f64, f64)> = Vec::new(); // (x0, y0, Steigung)
    for t in teile.iter_mut() { if t.hat_hals() { t.hals_ende = hals_ende(t); } }
    for g in &gruppen {
        if teile[g[0]].kreuz { balken_linien.push((0.0, 0.0, 0.0)); continue; }
        let oben = teile[g[0]].hals_oben;
        let mehr = teile[g[0]].mehr;
        let xs: Vec<f64> = g.iter().map(|&i| teile[i].hals_x()).collect();
        let ys: Vec<f64> = g.iter().map(|&i| teile[i].y_nah()).collect();
        let stufen = g.iter().map(|&i| teile[i].balken() + teile[i].tuole.map(|t| t.tremolo as i32).unwrap_or(0)).max().unwrap();
        let l = HALS_LAENGE + 0.5 * (stufen - 1) as f64;
        let n = xs.len();
        let dxs = xs[n - 1] - xs[0];
        let mut hub = ((ys[n - 1] - ys[0]) / 2.0).clamp(-0.5, 0.5);
        // Liegt eine innere Note weiter aussen als beide Enden: waagerecht.
        let aussen = |y: f64| if oben { y < ys[0].min(ys[n - 1]) } else { y > ys[0].max(ys[n - 1]) };
        if ys[1..n - 1].iter().any(|&y| aussen(y)) { hub = 0.0; }
        let k = if dxs > 0.0 { hub / dxs } else { 0.0 };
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

    // Triolen: je (Stimme, Gruppe, Zeile) die sichtbaren Teile; eine, in der
    // andere liegen, trägt an `aussen` ihre eigene Nummer.
    let mut tuolen: Vec<(Tuole, Vec<usize>)> = Vec::new();
    for (k, t) in teile.iter().enumerate() {
        let Some(tu) = t.tuole.filter(|t| t.tremolo == 0) else { continue };
        if !t.sichtbar() { continue; }
        let ganze = tu.aussen.map(|(ist, soll, g)| Tuole { aussen: Some((ist, soll, g)), ..Tuole::neu(ist, soll, g) });
        for tu in [Some(tu), ganze].into_iter().flatten() {
            match tuolen.iter_mut().find(|(g, v)| g.gruppe == tu.gruppe && teile[v[0]].stimme == t.stimme && teile[v[0]].zeile == t.zeile) {
                Some((g, v)) => { v.push(k); g.aussen = g.aussen.or(tu.aussen); }
                None => tuolen.push((tu, vec![k])),
            }
        }
    }
    // über zwei Systeme oder an einem Kreuzbalken (wie die Legatobögen)
    let tuole_quer: Vec<bool> = tuolen.iter()
        .map(|(_, v)| v.iter().any(|&i| teile[i].kreuz || teile[i].system != teile[v[0]].system)).collect();

    // Legatobögen: je Bogen die Teile vom Anfang bis zum Ende (oder bis zum
    // letzten Teil der Stimme, wenn er offen bleibt) und wie viele Bögen
    // in ihm liegen (so viel höher steht er). Ineinander wie ein Stapel:
    // an einem Teil schließen erst die inneren, dann öffnen neue.
    let mut legati: Vec<(Vec<usize>, usize)> = Vec::new();
    for (k, t) in teile.iter().enumerate() {
        if t.pause() { continue; }
        for j in 0..t.legato_auf {
            // über diesem Bogen offen: die danach auf derselben Note geöffneten
            let mut tiefe = (t.legato_auf - 1 - j) as usize;
            let mut innen = tiefe;
            let mut kette = vec![k];
            let mut i = k;
            while let Some(n) = teile[i].naechster {
                if teile[n].unsichtbar { break; }
                kette.push(n);
                i = n;
                let zu = teile[n].legato_zu as usize;
                if zu > tiefe { break; }
                tiefe = tiefe - zu + teile[n].legato_auf as usize;
                innen = innen.max(tiefe);
            }
            while kette.len() > 1 && teile[*kette.last().unwrap()].pause() { kette.pop(); }
            if kette.len() > 1 { legati.push((kette, innen)); }
        }
    }
    // Aufschlagen und Abziehen binden zwei Noten, wo kein Bogen darüber steht.
    for (k, t) in teile.iter().enumerate().filter(|(_, t)| t.artikel & (AUFSCHLAG | ABZUG) != 0) {
        let Some(n) = t.naechster.filter(|&n| !t.unsichtbar && !teile[n].unsichtbar) else { continue };
        if !legati.iter().any(|(kette, _)| kette.windows(2).any(|w| w == [k, n])) { legati.push((vec![k, n], 0)); }
    }
    // Über zwei Systeme (oder an einem Kreuzbalken, dessen Hälse erst die
    // Zeile kennt): gezeichnet, wenn die Systeme liegen.
    let legato_quer: Vec<bool> = legati.iter()
        .map(|(k, _)| k.iter().any(|&i| teile[i].kreuz || teile[i].system != teile[k[0]].system)).collect();

    let klammern = st.klammern(&mtakte);
    // Wohin D.C./D.S. führt: bis Fine oder zur Coda.
    let al = if st.grenzen.values().any(|g| g.fine) { " al Fine" }
        else if st.grenzen.values().any(|g| g.zur_coda) { " al Coda" } else { "" };
    let letzter_takt = takte.len() - 1;

    // Die Zeilen des Liedtexts je System: (Stimme, Strophe), wo Silben stehen.
    let mut lied_reihen: Vec<Vec<(usize, u8)>> = vec![Vec::new(); systeme];
    for (v, elemente) in st.stimmen.iter().enumerate() {
        for n in 0..crate::modell::MAX_STROPHEN {
            if elemente.iter().any(|e| e.silbe(n).is_some_and(|s| !s.melisma())) && v / MAX_STIMMEN < systeme {
                lied_reihen[v / MAX_STIMMEN].push((v, n));
            }
        }
    }
    lied_reihen.iter_mut().for_each(|r| r.sort_by_key(|&(v, n)| (n, v)));

    // Was nach der Zeit liegt (Gabeln, Pedal …): wo ein Tick in einer Zeile ist.
    let lage = Lage {
        spalten: &kopf_spalten,
        zeilen: zeilen.iter().map(|r| (takte[r.start].start, takte[r.end - 1].ende)).collect(),
        kopf: &kopf_x,
        strich: &zeilen_strich,
        takte: takte.iter().map(|t| (t.ende, t.x_ende)).collect(),
    };
    let oktaven: Vec<Vec<(i64, i64, i32)>> = (0..systeme).map(|s| st.oktaven(s)).collect();
    let pedale: Vec<Vec<(i64, i64)>> = (0..systeme).map(|s| st.pedale(s)).collect();
    let gabeln: Vec<Vec<GabelSpanne>> = (0..systeme).map(|s| st.gabeln(s)).collect();

    // Ausgabe je Zeile: jedes System für sich, dann untereinander.
    let mut sys_lagen: Vec<[f64; 4]> = Vec::new();
    let mut zeilen_aus: Vec<(Ausgabe, f64)> = Vec::new(); // (Zeile, Unterkante der letzten Linie)
    for (z, r) in zeilen.iter().enumerate() {
        let ende = zeilen_breite[z];
        let strich_x = zeilen_strich[z];
        let mut sys_aus: Vec<Ausgabe> = Vec::new();
        // Welche Instrumente in dieser Zeile stehen.
        let mut da: Vec<bool> = instrumente.iter().map(|ins| {
            let (von, bis) = lage.zeilen[z];
            z == 0 || !st.leere_weg
                || ins.systeme.clone().any(|s| {
                    let quelle = st.tab_von(s).unwrap_or(s);
                    teile.iter().any(|t| t.zeile == z && (t.system == s || t.system == quelle) && (!t.pause() || t.artikel & WIE_DAVOR != 0))
                        || st.anweisungen.range((s, von)..(s, bis)).any(|(_, a)| crate::modell::Anweisung { tempo: None, ..a.clone() } != Default::default())
                })
        }).collect();
        if !da.contains(&true) { da.fill(true); }
        let steht: Vec<usize> = instrumente.iter().zip(&da).filter(|d| *d.1).flat_map(|d| d.0.systeme.clone()).collect();
        for s in 0..systeme {
            if !steht.contains(&s) { sys_aus.push(Ausgabe::default()); continue; }
            let mut a = Ausgabe::hoch(hoehe[s]);
            if st.tab(s) { tab_zeichnen(&mut a, &teile, s, spiegel[s].as_ref(), z, ende, st.stimmung(s).len()); }
            else {
                let n = st.linien_von(s);
                for k in 0..n { let y = 2.0 + k as f64 - (n - 1) as f64 / 2.0; a.linie(0.0, y, ende, y, LINIE); }
            }
            let m0 = r.start;
            zeilenkopf(Some(&mut a), st.schluessel_an(s, takte[m0].start), schl_b, (st.tonart_in(s, takte[m0].start), ton_breite(takte[m0].start, false)), kopf_takt(m0).filter(|_| spiegel[s].is_none()));
            for &(s2, m, j, k, pos) in &schl_wechsel {
                if s2 != s || zeile_von_takt[m] != z { continue; }
                let x = match j { Some(j) => takte[m].spalten[j].x_schl, None => takte[m].x_schl } + 0.2;
                let ab = a.kaesten.len();
                schluessel_zeichnen(&mut a, k, x, KLEIN);
                a.zeichen(ab, Art::Schluessel, s, pos);
            }
            // Wechsel mitten in der Zeile, und hinter ihrem letzten
            // Taktstrich angekündigt der am Anfang der nächsten
            let mut orte: Vec<(usize, f64)> = r.clone().skip(1).map(|m| (m, takte[m].x0)).collect();
            if r.end < takte.len() { orte.push((r.end, strich_x)); }
            for (m, x0) in orte {
                let g = grenze(takte[m].start);
                let mut x = x0 + 0.4;
                let ab = a.kaesten.len();
                if g.tonart.is_some() {
                    tonart_zeichnen(Some(&mut a), x, st.schluessel_an(s, takte[m].start), st.tonart_in(s, takte[m].start), Some(st.tonart_in(s, takte[m].start - 1)));
                    x += ton_breite(takte[m].start, true);
                    a.zeichen(ab, Art::Tonart, 0, takte[m].start);
                }
                let ab = a.kaesten.len();
                if let Some(t) = g.takt.filter(|_| spiegel[s].is_none()) { taktart_zeichnen(Some(&mut a), x, (t, g.taktbild)); }
                a.zeichen(ab, Art::Takt, 0, takte[m].start);
            }
            let im_system: Vec<usize> = (0..teile.len())
                .filter(|&k| teile[k].zeile == z && teile[k].system == s && teile[k].sichtbar()).collect();
            for &k in &im_system {
                a.wer = teile[k].element;
                teil_zeichnen(&mut a, &teile[k]);
                let t = &teile[k];
                vorschlaege_zeichnen(&mut a, t, false, t.x - t.vor() + 0.15);
                if t.vorschlaege.iter().any(|g| g.nach) {
                    // dicht vor dem, was danach kommt
                    let danach = im_system.iter().map(|&k| &teile[k]).filter(|n| n.start == t.start + t.dauer).map(|n| n.vor()).fold(0.0, f64::max);
                    let bis = lage.ende(t.start, t.start + t.dauer, z).unwrap_or(t.x) - danach;
                    vorschlaege_zeichnen(&mut a, t, true, (bis - t.kleine_breite(true) + 0.6).max(t.rechts() + 0.5 * t.punkte as f64 + 0.3));
                }
                artikulation_zeichnen(&mut a, &teile[k]);
                if let Some(e) = teile[k].element {
                    let t = &teile[k];
                    let (o, u) = t.senkrecht();
                    let (x0, x1) = if t.pause() { (t.x, t.rechts()) } else { (t.links(), t.rechts()) };
                    a.treffer.push((e, [x0 - 0.15, o - 0.1, x1 + 0.15, u + 0.1]));
                }
            }
            a.wer = None;
            for (&m, (n, pausen)) in mehrtakt.range(r.clone()).filter(|_| spiegel[s].is_none()) {
                let t = &takte[m];
                let (x0, x1) = (t.x_auf + if t.auf { AUF_BREITE } else { 0.0 } + 1.0, t.x_schl - 1.0);
                let mitte = a.boden / 2.0;
                a.linie(x0, mitte, x1, mitte, 0.6);
                for x in [x0, x1] { a.linie(x, mitte - 1.0, x, mitte + 1.0, 0.2); }
                let zahl = n.to_string();
                for (k, c) in zahl.chars().enumerate() {
                    a.text(c, (x0 + x1) / 2.0 + 1.4 * (k as f64 - (zahl.len() - 1) as f64 / 2.0), -1.6, 2.0);
                }
                for &k in pausen.iter().filter(|&&k| teile[k].system == s) {
                    if let Some(e) = teile[k].element { a.treffer.push((e, [x0, 1.0, x1, 3.0])); }
                }
            }
            for (gi, g) in gruppen.iter().enumerate() {
                if teile[g[0]].zeile == z && teile[g[0]].system == s && !teile[g[0]].kreuz {
                    let r = if teile[g[0]].hals_oben { 1.0 } else { -1.0 };
                    balken_zeichnen(&mut a, &teile, g, balken_linien[gi], r);
                }
            }
            for &k in &im_system {
                let t = &teile[k];
                a.wer = t.element;
                tremolo_zeichnen(&mut a, t);
                if let Some(n) = tremolo_partner(&teile, k) { tremolo_paar_zeichnen(&mut a, t, &teile[n]); }
                if t.artikel & GLISSANDO == 0 { continue; }
                let Some(n) = t.naechster.map(|n| &teile[n]) else { continue };
                if n.zeile != z {
                    // über das Zeilenende: bis zum Strich, auf das Ziel zu
                    for (i, k) in t.koepfe.iter().enumerate() {
                        let Some(q) = n.koepfe.get(i).or(n.koepfe.last()) else { continue };
                        let x1 = t.kopf_x(k) + t.kopf().b() + 0.3 + 0.5 * t.punkte as f64;
                        a.linie(x1, y_von(k.p), strich_x - 0.3, (y_von(k.p) + y_von(q.p)) / 2.0, HALS);
                    }
                } else if n.system == s { gliss_zeichnen(&mut a, t, n, &|_| 0.0); }
            }
            // Haltebögen je Kopf, auch über das Zeilenende.
            for &k in &im_system {
                let t = &teile[k];
                let Some(nk) = t.naechster else { continue };
                let n = &teile[nk];
                a.wer = t.element;
                for (i, kp) in t.koepfe.iter().enumerate() {
                    if !kp.bogen { continue; }
                    let Some(ziel) = n.koepfe.iter().find(|q| q.ton.klang() == kp.ton.klang()) else { continue };
                    // in ein anderes System derselben Zeile: erst, wenn die Systeme liegen
                    if n.zeile == z && n.system != t.system { continue; }
                    let s = bogen_richtung(t, i);
                    let y = y_von(kp.p) + s * bogen_abstand(t);
                    let x1 = bogen_x(t, kp);
                    if n.zeile == z {
                        haltebogen(&mut a, x1, n.kopf_x(ziel) - 0.12, y, s);
                    } else {
                        haltebogen(&mut a, x1, strich_x - 0.3, y, s);
                    }
                }
            }
            // Die zweiten Hälften der Bögen aus der Zeile davor -- im System
            // der Note, an der sie enden.
            for t in teile.iter().filter(|t| z > 0 && t.zeile == z - 1) {
                let Some(nk) = t.naechster else { continue };
                let n = &teile[nk];
                if n.zeile != z || n.system != s { continue; }
                a.wer = t.element;
                for (i, kp) in t.koepfe.iter().enumerate() {
                    if !kp.bogen { continue; }
                    let Some(ziel) = n.koepfe.iter().find(|q| q.ton.klang() == kp.ton.klang()) else { continue };
                    let s = bogen_richtung(t, i);
                    let xz = n.kopf_x(ziel);
                    haltebogen(&mut a, (xz - 2.0).max(kopf_x[z] - 0.5), xz - 0.12, y_von(ziel.p) + s * bogen_abstand(t), s);
                }
            }
            a.wer = None;
            // (Bögen über zwei Systeme oder an einem Kreuzbalken zeichnet die
            // Zeile, wenn die Systeme liegen.)
            for (j, (kette, innen)) in legati.iter().enumerate() {
                if legato_quer[j] || teile[kette[0]].system != s { continue; }
                legato_zeichnen(&mut a, &teile, kette, *innen, z, kopf_x[z], strich_x, &|_| 0.0, false);
            }
            if let Some(m) = &spiegel[s] { tab_technik(&mut a, &teile, m, z, st.stimmung(s).len(), kopf_x[z], strich_x); }
            // Triolen: Klammer mit Zahl; ist die Gruppe genau ein Balken, nur
            // die Zahl am Balken.
            for (j, (tu, v)) in tuolen.iter().enumerate() {
                if teile[v[0]].zeile != z || tuole_quer[j] || teile[v[0]].system != s { continue; }
                tuole_zeichnen(&mut a, &teile, tu, v, &gruppen, &|_| 0.0, false);
            }
            // Triller und Fingersatz, wo über bzw. unter der Note Platz ist.
            for &k in &im_system {
                let t = &teile[k];
                a.wer = t.element;
                let zug = t.zug.map(|b| (t.start, teile[b].start + teile[b].dauer));
                verzierungen_zeichnen(&mut a, t, zug.and_then(|(von, bis)| lage.ende(von, bis, z)));
                // was die Tabulatur darunter sagt, steht nur dort
                if !spiegel.get(s + 1).is_some_and(|m| m.is_some()) {
                    if let Some(n) = t.naechster.map(|n| &teile[n]).filter(|n| n.zeile == z && n.system == s) { buchstabe_zeichnen(&mut a, t, n); }
                    ziehen_zeichnen(&mut a, t);
                }
                if t.artikel & VIBRATO != 0 && !t.pause() {
                    let x0 = t.x + 0.1;
                    let x1 = lage.ende(t.start, t.start + t.dauer, z).unwrap_or(0.0).max(x0 + 1.8);
                    let y = a.oberkante(x0, x1).min(-0.2) - 0.6;
                    schlange(&mut a, x0, x1, y);
                }
            }
            a.wer = None;
            // Trillerschlangen, die in einer Zeile davor beginnen.
            for t in teile.iter().filter(|t| t.zug.is_some() && t.zeile < z && t.system == s) {
                let b = &teile[t.zug.unwrap()];
                let (von, bis) = (t.start, b.start + b.dauer);
                if let (Some(x0), Some(x1)) = (lage.anfang(von, bis, z), lage.ende(von, bis, z)) {
                    let (x0, x1) = (x0 - 0.4, x1.max(x0 + 0.8));
                    let y = (a.oberkante(x0, x1) - 0.6).min(-0.6);
                    schlange(&mut a, x0, x1, y - 0.4);
                }
            }
            for &k in &im_system {
                a.wer = teile[k].element;
                finger_zeichnen(&mut a, &teile[k], systeme == 2 && s == 1);
            }
            a.wer = None;
            for &(von, bis, n) in &oktaven[s] {
                if let Some(x0) = lage.anfang(von, bis, z) {
                    // bis zum letzten Kopf (am Zeilenende bis zum Strich)
                    let weiter = bis > lage.zeilen[z].1;
                    let x1 = if weiter { strich_x - 0.3 } else {
                        im_system.iter().map(|&k| &teile[k]).filter(|t| t.start >= von && t.start < bis).map(|t| t.rechts()).fold(x0, f64::max) + 0.5
                    };
                    let ab = a.kaesten.len();
                    oktave_zeichnen(&mut a, n, x0 - 0.2, x1, !weiter);
                    a.zeichen(ab, Art::Oktave, s, von);
                }
            }
            ziffern_zeichnen(&mut a, st, s, &kopf_spalten, z);
            if st.notennamen.is_some() && !st.tab(s) { namen_zeichnen(&mut a, st, &im_system.iter().map(|&k| &teile[k]).collect::<Vec<_>>()); }
            // Dynamik unter dem System, unter allem anderen (das f reicht
            // 1.6 über seine Grundlinie).
            let y_dyn = (a.unten + 1.9).max(7.0);
            let mut dyn_breiten: Vec<(i64, f64, f64)> = Vec::new();
            for &k in &im_system {
                let Some(v) = teile[k].staerke else { continue };
                let ab = a.kaesten.len();
                let mut x = teile[k].links() - 0.2;
                let x0 = x;
                let mut x1 = x;
                for g in staerke_glyphen(v) {
                    x1 = x + g.links / S + g.b();
                    // Die Buchstaben stehen auf ihrer Grundlinie, Vorschub wie gesetzt.
                    a.glyphe(g, x + g.links / S, y_dyn, gl::BEZUG_DYNAMIK);
                    x += g.v();
                }
                dyn_breiten.push((teile[k].start, x0 - 0.5, x1));
                a.zeichen(ab, Art::Staerke((teile[k].stimme % MAX_STIMMEN) as u8), s, teile[k].start);
            }
            // Gabeln auf derselben Höhe, zwischen den Buchstaben; über das
            // Zeilenende geht sie in der nächsten weiter auf oder zu.
            for g in &gabeln[s] {
                let (Some(x0), Some(x1)) = (lage.anfang(g.von, g.bis, z), lage.ende(g.von, g.bis, z)) else { continue };
                let x0 = dyn_breiten.iter().find(|d| d.0 == g.von).map(|d| d.2 + 0.3).unwrap_or(x0);
                let x1 = dyn_breiten.iter().find(|d| d.0 == g.bis).map(|d| x1.min(d.1 - 0.2)).unwrap_or(x1).max(x0 + 1.0);
                let ab = a.kaesten.len();
                if g.wort {
                    let t = if g.lauter { "cresc." } else { "dim." };
                    let mut x = x0;
                    if g.von >= lage.zeilen[z].0 {
                        a.wort_an(t, x, y_dyn, TEXT, 4.0);
                        x += TEXT * LIED_ZEICHEN * t.len() as f64 + 0.2;
                    }
                    gestrichelt(&mut a, x, x1, y_dyn - 0.4);
                    a.zeichen(ab, Art::Gabel, s, g.von);
                    continue;
                }
                let anteil = |t: i64| (t - g.von) as f64 / (g.bis - g.von) as f64;
                let (zs, ze) = lage.zeilen[z];
                let (a0, a1) = (anteil(g.von.max(zs)), anteil(g.bis.min(ze)));
                let (h0, h1) = if g.lauter { (a0, a1) } else { (1.0 - a0, 1.0 - a1) };
                for r in [-GABEL, GABEL] { a.linie(x0, y_dyn - 0.6 + r * h0, x1, y_dyn - 0.6 + r * h1, HALS); }
                a.zeichen(ab, Art::Gabel, s, g.von);
            }
            // Liedtext unter allem anderen, je Stimme und Strophe eine Zeile.
            let y_lied = (a.unten + 0.5 + 0.75 * LIED).max(4.0 + 1.2 + 0.75 * LIED);
            for (ri, &(v, n)) in lied_reihen[s].iter().enumerate() {
                let mut folge: Vec<usize> = (0..teile.len())
                    .filter(|&k| teile[k].stimme == v && teile[k].zeile == z && teile[k].sichtbar()).collect();
                folge.sort_by_key(|&k| teile[k].start);
                lied_zeichnen(&mut a, &teile, &folge, n, y_lied + ri as f64 * LIED_ZEILE, strich_x);
            }
            unten_texte(&mut a, st, s, &lage, z);
            // Das Pedal zuunterst, alle Zeichen auf einer Höhe.
            let y_ped = (a.unten + 0.5 + gl::PEDAL.h() * PEDAL).max(6.5);
            for &(von, bis) in &pedale[s] {
                let (zs, ze) = lage.zeilen[z];
                let p = |a: &mut Ausgabe, g: Glyphe, x: f64| {
                    let ab = a.kaesten.len();
                    a.glyphe_k(g, x, y_ped, g.unten, PEDAL);
                    a.zeichen(ab, Art::Pedal, s, von);
                };
                if von >= zs && von < ze { p(&mut a, gl::PEDAL, lage.x(von, z) - 0.2); }
                if bis > zs && bis <= ze {
                    let x = lage.ende(von, bis, z).unwrap_or(strich_x);
                    p(&mut a, gl::PEDAL_AUF, x - gl::PEDAL_AUF.b() * PEDAL);
                }
            }
            akkorde_zeichnen(&mut a, st, s, &kopf_spalten, z);
            texte_zeichnen(&mut a, st, s, &lage, z, s == steht[0]);
            if s == steht[0] {
                let zahl = mtakte[r.start].zahl;
                if st.taktzahlen && zahl > 1 {
                    let y = a.oberkante(-0.5, 2.5) - 0.4;
                    a.wort_an(&zahl.to_string(), 0.0, y - 0.25 * ZAHL, ZAHL, 4.0);
                }
                for m in r.clone() {
                    if let Some(t) = grenze(takte[m].start).probe {
                        let ab = a.kaesten.len();
                        probe_zeichnen(&mut a, &t, takte[m].x_auf);
                        a.zeichen(ab, Art::Probe, 0, takte[m].start);
                    }
                }
            }
            sys_aus.push(a);
        }

        // Die Systeme untereinander.
        let mut lagen = vec![0.0; systeme];
        for p in steht.windows(2) {
            let (v, s) = (p[0], p[1]);
            lagen[s] = lagen[v] + (sys_aus[v].unten - sys_aus[s].oben + 1.0).max(SYSTEM_ABSTAND + hoehe[v] - 4.0);
        }
        let unten_linie = steht.last().map(|&s| lagen[s] + hoehe[s]).unwrap_or(0.0);
        let mut a = Ausgabe::neu();
        a.unten = unten_linie;
        for &s in &steht { a.dazu(&sys_aus[s], 0.0, lagen[s]); }

        // Taktstriche und Wiederholungen über alle Systeme eines Instruments.
        // (auf weniger als drei Linien ragen sie um eine über die Mitte hinaus)
        let rand = |s: usize| if st.tab(s) { 0.0 } else { 2.0 - ((st.linien_von(s) - 1) as f64 / 2.0).max(1.0) };
        let spannen: Vec<(f64, f64)> = instrumente.iter().map(|i| {
            let letztes = i.systeme.end - 1;
            (lagen[i.systeme.start] + rand(i.systeme.start), lagen[letztes] + hoehe[letztes] - rand(letztes))
        }).collect();
        // In einer eckigen Klammer gehen sie durch, außer durch Liedtext.
        let mut striche: Vec<(f64, f64)> = Vec::new();
        for i in (0..instrumente.len()).filter(|&i| da[i]) {
            let davor = (0..i).rev().find(|&k| da[k]);
            let durch = davor.is_some_and(|d| verbunde.iter().any(|v| v.contains(&d) && v.contains(&i))
                && instrumente[d].systeme.clone().all(|s| lied_reihen[s].is_empty()));
            match striche.last_mut().filter(|_| durch) {
                Some(s) => s.1 = spannen[i].1,
                None => striche.push(spannen[i]),
            }
        }
        let strich = |a: &mut Ausgabe, x: f64, d: f64| for &(o, u) in &striche { a.linie(x, o, x, u, d); };
        let punkte = |a: &mut Ausgabe, x: f64| for &s in &steht {
            let l = lagen[s];
            // in die Zwischenräume neben der Mitte
            let d = if !st.tab(s) { if st.linien_von(s) % 2 == 0 { 1.0 } else { 0.5 } } else if st.stimmung(s).len() % 2 == 0 { crate::tab::ABSTAND } else { crate::tab::ABSTAND / 2.0 };
            for y in [-d, d] { a.punkt(x, l + hoehe[s] / 2.0 + y, 0.2); }
        };
        // (der vor der Zeile hält alle zusammen)
        if steht.len() > 1 { a.linie(TAKTSTRICH / 2.0, rand(steht[0]), TAKTSTRICH / 2.0, unten_linie - rand(steht[steht.len() - 1]), TAKTSTRICH); }
        for m in r.clone() {
            let t = &takte[m];
            let ab = a.kaesten.len();
            if t.auf {
                // dick, dünn, Punkte -- das dicke teilt sich ein `:|` davor
                let x = t.x_auf + 0.25;
                let geteilt = m > r.start && takte[m - 1].zu;
                if !geteilt { strich(&mut a, x, SCHLUSSSTRICH); }
                strich(&mut a, x + 0.6, TAKTSTRICH);
                punkte(&mut a, x + 1.0);
                a.zeichen(ab, Art::Auf, 0, t.start);
            }
            let ab = a.kaesten.len();
            let x = t.x_ende;
            if t.zu {
                strich(&mut a, x - SCHLUSSSTRICH / 2.0, SCHLUSSSTRICH);
                strich(&mut a, x - SCHLUSSSTRICH - 0.35 - TAKTSTRICH / 2.0, TAKTSTRICH);
                punkte(&mut a, x - SCHLUSSSTRICH - 0.35 - TAKTSTRICH - 0.45);
                a.zeichen(ab, Art::Zu, 0, t.ende);
                continue;
            }
            let art = if m == letzter_takt && t.strich == Strich::Einfach { Strich::Schluss } else { t.strich };
            if art == Strich::Schluss {
                strich(&mut a, x - SCHLUSSSTRICH / 2.0, SCHLUSSSTRICH);
                strich(&mut a, x - SCHLUSSSTRICH - 0.4 - TAKTSTRICH / 2.0, TAKTSTRICH);
            } else if matches!(art, Strich::Gestrichelt | Strich::Gepunktet) {
                for &(o, u) in &striche {
                    for k in 0..(u - o).round() as usize {
                        let y = o + k as f64 + 0.5;
                        if art == Strich::Gepunktet { a.punkt(x - 0.15, y, 0.15); } else { a.linie(x - TAKTSTRICH / 2.0, y - 0.3, x - TAKTSTRICH / 2.0, y + 0.3, TAKTSTRICH); }
                    }
                }
            } else if art != Strich::Unsichtbar {
                strich(&mut a, x - TAKTSTRICH / 2.0, TAKTSTRICH);
                if art == Strich::Doppelt { strich(&mut a, x - TAKTSTRICH / 2.0 - 0.5, TAKTSTRICH); }
            }
            if t.strich != Strich::Einfach { a.zeichen(ab, Art::Strich, 0, t.ende); }
        }
        // Balken über zwei Systeme: jetzt, wo die Systeme liegen.
        let kreuz_gruppen: Vec<usize> = (0..gruppen.len()).filter(|&gi| teile[gruppen[gi][0]].kreuz && teile[gruppen[gi][0]].zeile == z).collect();
        for gi in kreuz_gruppen {
            let enden = kreuz_balken(&mut a, &teile, &gruppen[gi], &lagen);
            // die Hälse enden am Balken (für Bögen und Klammern)
            for (&i, e) in gruppen[gi].iter().zip(enden) { teile[i].hals_ende = e - lagen[teile[i].system]; }
        }
        for (j, (kette, innen)) in legati.iter().enumerate() {
            if !legato_quer[j] { continue; }
            legato_zeichnen(&mut a, &teile, kette, *innen, z, kopf_x[z], strich_x, &|t: &Teil| lagen[t.system], true);
        }
        for (j, (tu, v)) in tuolen.iter().enumerate() {
            if teile[v[0]].zeile != z || !tuole_quer[j] { continue; }
            tuole_zeichnen(&mut a, &teile, tu, v, &gruppen, &|t: &Teil| lagen[t.system], true);
        }
        // Haltebögen in ein anderes System derselben Zeile: schräg von Kopf
        // zu Kopf, gewölbt wie am ersten.
        for t in teile.iter().filter(|t| t.zeile == z) {
            let Some(nk) = t.naechster else { continue };
            let n = &teile[nk];
            if n.zeile != z || n.system == t.system { continue; }
            if t.artikel & GLISSANDO != 0 { gliss_zeichnen(&mut a, t, n, &|t: &Teil| lagen[t.system]); }
            for (i, kp) in t.koepfe.iter().enumerate() {
                if !kp.bogen { continue; }
                let Some(ziel) = n.koepfe.iter().find(|q| q.ton.klang() == kp.ton.klang()) else { continue };
                let s = bogen_richtung(t, i);
                let p1 = (bogen_x(t, kp), lagen[t.system] + y_von(kp.p) + s * bogen_abstand(t));
                let p2 = (n.kopf_x(ziel) - 0.12, lagen[n.system] + y_von(ziel.p) + s * bogen_abstand(n));
                let h = (0.12 * (p2.0 - p1.0).hypot(p2.1 - p1.1) + 0.25).clamp(0.35, 0.9);
                bogen_quer(&mut a, p1, p2, s, h);
            }
        }
        // Vor jedem Instrument sein Name und die Klammer um seine Systeme:
        // zwei geschweift, mehr gerade.
        for v in &verbunde {
            let hier: Vec<usize> = v.clone().filter(|&i| da[i]).collect();
            if hier.len() < 2 { continue; }
            let x = if hier.iter().any(|&i| instrumente[i].systeme.len() > 1) { -KLAMMER_BREITE } else { 0.0 } - 0.65;
            eckige_klammer(&mut a, x, spannen[hier[0]].0, spannen[hier[hier.len() - 1]].1);
        }
        for (i, ins) in instrumente.iter().enumerate().filter(|i| da[i.0]) {
            let (oben, unten) = spannen[i];
            match ins.systeme.len() {
                1 => {}
                2 => geschweifte_klammer(&mut a, -0.35, oben, unten),
                _ => a.linie(-0.6, oben - 0.3, -0.6, unten + 0.3, SCHLUSSSTRICH),
            }
            let n = name(i, z);
            if !n.is_empty() { a.wort_an(n, -klammer - 0.3, (oben + unten) / 2.0 + 0.25 * INSTRUMENT, INSTRUMENT, 2.0); }
        }
        // Die Klammern der Wiederholung über dem ersten System, alle auf einer Höhe.
        let mut y_volta = (sys_aus[steht[0]].oben - 1.0).min(-2.0);
        let mut voltas = Vec::new();
        let mut m = r.start;
        while m < r.end {
            let Some(nr) = klammern[m].0 else { m += 1; continue };
            let anfang = m;
            // bis zum Ende der Klammer oder der Zeile
            while m + 1 < r.end && klammern[m + 1].0 == Some(nr) && !klammern[m].1
                && grenze(takte[m + 1].start).volta.is_none() { m += 1; }
            // Ohne `[n` am Anfang ist es die Fortsetzung aus der Zeile davor.
            let neu = grenze(takte[anfang].start).volta.is_some();
            let nr = durchgaenge(nr);
            let x0 = if neu { takte[anfang].x_auf + 0.2 } else { kopf_x[z] };
            let x1 = takte[m].x_ende - 0.3;
            // Die Ziffern und die Haken ragen nach unten: über ein Akkordsymbol.
            let breit = if neu { 0.4 + nr.iter().map(|n| if n.0 == n.1 { 1.45 } else { 3.6 }).sum::<f64>() } else { 0.0 };
            for (von, bis) in [(x0, x0 + breit), (x1 - 0.2, x1 + 0.2)] {
                y_volta = y_volta.min(sys_aus[steht[0]].oberkante(von, bis) - 1.9);
            }
            voltas.push((x0, x1, neu.then_some(takte[anfang].start), nr, klammern[m].1));
            m += 1;
        }
        for (x0, x1, neu, nr, zu) in voltas {
            let ab = a.kaesten.len();
            a.linie(x0, y_volta, x1, y_volta, VOLTA);
            if neu.is_some() {
                a.linie(x0, y_volta - VOLTA / 2.0, x0, y_volta + 1.5, VOLTA);
                // Ziffer als Text, der Punkt als Punkt (eine Textschrift
                // bliese ihn auf die Höhe der Ziffer auf).
                let mut x = x0 + 0.55;
                for (von, bis) in nr {
                    for n in [von, bis] {
                        a.text(char::from(b'0' + n), x, y_volta + 0.95, 1.3);
                        a.punkt(x + 0.62, y_volta + 1.5, 0.13);
                        x += 1.45;
                        if von == bis { break; }
                        if n == von { a.linie(x - 0.45, y_volta + 1.0, x + 0.1, y_volta + 1.0, 0.13); x += 0.7; }
                    }
                }
            }
            if zu { a.linie(x1, y_volta - VOLTA / 2.0, x1, y_volta + 1.5, VOLTA); }
            if let Some(pos) = neu { a.zeichen(ab, Art::Klammer, 0, pos); }
        }
        // Segno und Coda über dem Anfang des Takts, Zur Coda, Fine und
        // D.C./D.S. über seinem Ende (mehrere übereinander) -- über einer
        // Klammer der Wiederholung noch höher.
        for m in r.clone() {
            let y = if klammern[m].0.is_some() { y_volta - 0.6 } else { (sys_aus[steht[0]].oben - 0.8).min(-1.2) };
            let ga = grenze(takte[m].start);
            let mut x = takte[m].x_auf + 0.3;
            for (an, z, art) in [(ga.segno, gl::SEGNO, Art::Segno), (ga.coda, gl::CODA, Art::Coda)] {
                if !an { continue; }
                let ab = a.kaesten.len();
                a.glyphe(z, x, y, z.unten);
                a.zeichen(ab, art, 0, takte[m].start);
                x += z.b() + 0.4;
            }
            let pos = takte[m].ende;
            let ge = grenze(pos);
            let x = takte[m].x_ende - 0.3;
            let mut y = y;
            if ge.zu && ge.mal > 0 {
                let ab = a.kaesten.len();
                a.wort(&format!("{}x", ge.mal), x, y, WORT);
                a.zeichen(ab, Art::Zu, 0, pos);
                y -= WORT * 1.1;
            }
            if ge.zur_coda {
                let ab = a.kaesten.len();
                a.glyphe(gl::CODA, x - gl::CODA.b(), y, gl::CODA.unten);
                a.wort("To Coda", x - gl::CODA.b() - 0.4, y, WORT);
                a.zeichen(ab, Art::ZurCoda, 0, pos);
                y -= WORT * 1.1;
            }
            if ge.fine {
                let ab = a.kaesten.len();
                a.wort("Fine", x, y, WORT);
                a.zeichen(ab, Art::Fine, 0, pos);
                y -= WORT * 1.1;
            }
            if let Some(sp) = ge.sprung {
                let wort = if sp == Sprung::DaCapo { "D.C." } else { "D.S." };
                let ab = a.kaesten.len();
                a.wort(&format!("{}{}", wort, al), x, y, WORT);
                a.zeichen(ab, Art::Sprung, 0, pos);
            }
        }
        zeilen_aus.push((a, unten_linie));
        sys_lagen.extend(steht.iter().map(|&s| [z as f64, s as f64, lagen[s], hoehe[s]]));
    }

    // Zeilen untereinander, alles um die Klammer nach rechts; darüber der
    // Kopf mit Titel und Namen.
    let mut satz = Satz::default();
    let mut versatz: Vec<f64> = Vec::new();
    let mut kopf_unten = None;
    if let Some(k) = titel_zeichnen(st, gesamt) {
        let mut alles = Ausgabe::default();
        alles.dazu(&k, 0.0, -k.oben);
        satz.woerter = alles.w;
        satz.glyphen.extend(alles.g);
        satz.von = alles.von;
        satz.zeichen = alles.zeichen;
        kopf_unten = Some(k.unten - k.oben);
        satz.hoehe = k.unten - k.oben;
    }
    // Unten auf der ersten Seite die Rechte, auf den anderen die Seitenzahl.
    let rechte = &st.angaben[4];
    let fuss = if !rechte.is_empty() || st.seitenzahlen { FUSS } else { 0.0 };
    let mut seite_nr = 0usize;
    let mut erste = 0;
    for (z, (a, _)) in zeilen_aus.iter().enumerate() {
        let mut y = if z == 0 { kopf_unten.map(|k| k + 2.0).unwrap_or(0.0) - a.oben } else {
            let (v, v_linie) = &zeilen_aus[z - 1];
            versatz[z - 1] + (v.unten - a.oben + 1.5).max(v_linie + ZEILEN_ABSTAND - 4.0)
        };
        // Passt die Zeile nicht mehr auf die Seite (oder verlangt der Text
        // eine neue), beginnt sie die nächste -- außer sie ist schon die
        // erste ihrer Seite (dann ragt eine zu hohe Zeile eben hinaus).
        if seite > 0.0 && z > 0 {
            let neu = grenze(takte[zeilen[z].start].start).umbruch == 2;
            if neu || (z > erste && y + a.unten > (seite_nr + 1) as f64 * seite - fuss) {
                // Die volle Seite wird ganz gefüllt, der Rest zwischen ihren
                // Zeilen verteilt (nicht, wenn sie weit auseinander gerieten).
                let frei = (seite_nr + 1) as f64 * seite - fuss - versatz[z - 1] - zeilen_aus[z - 1].0.unten;
                let mehr = frei / (z - 1 - erste).max(1) as f64;
                if (0.0..=ZEILEN_MEHR).contains(&mehr) {
                    for (i, v) in versatz[erste..].iter_mut().enumerate() { *v += mehr * i as f64; }
                }
                seite_nr += 1;
                erste = z;
                y = seite_nr as f64 * seite - a.oben;
            }
        }
        versatz.push(y);
    }
    for (z, (a, _)) in zeilen_aus.iter().enumerate() {
        let y = versatz[z];
        let mut alles = Ausgabe { w: std::mem::take(&mut satz.woerter), ..Default::default() };
        alles.dazu(a, dx(z), y);
        satz.woerter = alles.w;
        satz.glyphen.extend(alles.g);
        satz.linien.extend(alles.l);
        satz.dreiecke.extend(alles.d);
        for (v, w) in satz.von.iter_mut().zip(alles.von) { v.extend(w); }
        satz.treffer.extend(alles.treffer);
        satz.zeichen.extend(alles.zeichen);
        satz.hoehe = y + a.unten;
    }
    for a in strophen_zeichnen(&st.angaben[5], gesamt) {
        let mut y = satz.hoehe + 2.5;
        if seite > 0.0 && y + a.unten > (seite_nr + 1) as f64 * seite - fuss {
            seite_nr += 1;
            y = seite_nr as f64 * seite;
        }
        let mut alles = Ausgabe { w: std::mem::take(&mut satz.woerter), ..Default::default() };
        alles.dazu(&a, 0.0, y);
        satz.woerter = alles.w;
        satz.glyphen.extend(alles.g);
        satz.von[0].extend(&alles.von[0]);
        satz.hoehe = y + a.unten;
    }
    for p in 0..=seite_nr {
        let t = if p == 0 { rechte.clone() } else if st.seitenzahlen { (p + 1).to_string() } else { String::new() };
        if t.is_empty() { continue; }
        let y = if seite > 0.0 { (p + 1) as f64 * seite } else { satz.hoehe + FUSS } - 0.25 * NAME;
        let mut alles = Ausgabe { w: std::mem::take(&mut satz.woerter), ..Default::default() };
        alles.wort_an(&t, gesamt / 2.0, y, NAME, 3.0);
        if p == 0 { alles.zeichen(0, Art::Angabe(4), 0, 0); }
        satz.zeichen.extend(alles.zeichen);
        satz.woerter = alles.w;
        satz.glyphen.extend(alles.g);
        satz.von[0].extend(&alles.von[0]);
        satz.hoehe = satz.hoehe.max(y + 0.25 * NAME);
    }
    // Spalten für den Spielkopf: von einer Spalte bis zur nächsten in
    // derselben Zeile, die letzte einer Zeile bis zu deren Ende.
    let b = PPQ as f64;
    let ende_gesamt = takte.last().map(|t| t.ende).unwrap_or(0);
    for (j, &(start, x, z)) in kopf_spalten.iter().enumerate() {
        let (bis, x_bis) = match kopf_spalten.get(j + 1) {
            Some(&(s2, x2, z2)) if z2 == z => (s2, x2),
            Some(&(s2, _, _)) => (s2, zeilen_strich[z]),
            None => (ende_gesamt, zeilen_strich[z]),
        };
        satz.spalten.push([start as f64 / b, bis as f64 / b, x + dx(z), x_bis + dx(z), versatz[z] - 1.0, versatz[z] + zeilen_aus[z].1 + 1.0]);
    }
    satz.seiten = seite_nr + 1;
    satz.systeme = sys_lagen.into_iter().map(|[z, s, y, h]| [z, s, y + versatz[z as usize], h]).collect();
    satz
}

/// Eine Zeile Liedtext (Strophe `n`) unter den Teilen `folge` einer Stimme
/// in einer Zeile: jede Silbe mittig unter ihrem Kopf, Trennstriche
/// zwischen den Silben eines Worts (am Zeilenende hinter der Silbe), eine
/// Linie unter weiteren Tönen der letzten Silbe eines Worts (Melisma).
fn lied_zeichnen(a: &mut Ausgabe, teile: &[Teil], folge: &[usize], n: u8, y: f64, zeilen_ende: f64) {
    let silbe = |k: usize| teile[k].silben.iter().find(|s| s.0 == n).map(|s| &s.1);
    let mitte = |k: usize| teile[k].x + teile[k].kopf().b() / 2.0;
    let strich = |a: &mut Ausgabe, x0: f64, x1: f64| {
        if x1 - x0 < 0.3 { return; }
        let l = ((x1 - x0) * 0.6).min(0.7);
        let m = (x0 + x1) / 2.0;
        a.linie(m - l / 2.0, y - 0.4, m + l / 2.0, y - 0.4, 0.12);
    };
    for (i, &k) in folge.iter().enumerate() {
        let Some(s) = silbe(k).filter(|s| !s.melisma()) else { continue };
        let cx = mitte(k);
        let rechts = cx + silben_breite(&s.text) / 2.0;
        a.wer = teile[k].element;
        a.wort_an(&s.text, cx, y, LIED, 5.0);
        a.wer = None;
        if s.trenn {
            let naechste = folge[i + 1..].iter().find_map(|&j| silbe(j).filter(|t| !t.melisma()).map(|t| mitte(j) - silben_breite(&t.text) / 2.0));
            match naechste {
                Some(x) => strich(a, rechts, x),
                None => strich(a, rechts, (rechts + 1.4).min(zeilen_ende)),
            }
            continue;
        }
        // Melisma: weitere Töne mit `_`, gebundene Fortsetzungen dazwischen
        let mut ende = None;
        for &j in &folge[i + 1..] {
            let t = &teile[j];
            if t.pause() { break; }
            if silbe(j).is_some_and(|t| t.melisma()) { ende = Some(t.rechts()); continue; }
            if t.silben.iter().all(|s| s.0 != n) && t.koepfe.iter().all(|k| k.fortsetzung) { continue; }
            break;
        }
        if let Some(e) = ende {
            if e > rechts + 0.4 { a.linie(rechts + 0.15, y + 0.1, e, y + 0.1, 0.1); }
        }
    }
}

/// Wo ein Tick in einer Zeile liegt: die Spalten (Beginn, x, Zeile), je
/// Zeile ihre Ticks, wo ihr Kopf endet und wo ihr letzter Taktstrich steht.
struct Lage<'a> {
    spalten: &'a [(i64, f64, usize)],
    zeilen: Vec<(i64, i64)>,
    kopf: &'a [f64],
    strich: &'a [f64],
    /// Je Takt sein Ende und der Taktstrich dort.
    takte: Vec<(i64, f64)>,
}

impl Lage<'_> {
    /// x einer Stelle in der Zeile `z` (zwischen zwei Spalten anteilig).
    fn x(&self, t: i64, z: usize) -> f64 {
        let mut vor = (self.zeilen[z].0, self.kopf[z]);
        for &(s, x, q) in self.spalten.iter().filter(|k| k.2 == z) {
            debug_assert_eq!(q, z);
            if s >= t { return if s == t { x } else { vor.1 + (x - vor.1) * (t - vor.0) as f64 / (s - vor.0).max(1) as f64 }; }
            vor = (s, x);
        }
        let ende = self.zeilen[z].1;
        vor.1 + (self.strich[z] - vor.1) * ((t - vor.0) as f64 / (ende - vor.0).max(1) as f64).min(1.0)
    }
    /// Wo etwas von `von` bis `bis` in der Zeile beginnt; `None`: nicht in ihr.
    fn anfang(&self, von: i64, bis: i64, z: usize) -> Option<f64> {
        let (a, e) = self.zeilen[z];
        if von >= e || bis <= a { return None; }
        Some(if von < a { self.kopf[z] } else { self.x(von, z) })
    }
    /// Ebenso, wo es endet (vor dem, was dort beginnt, und vor dem Taktstrich).
    fn ende(&self, von: i64, bis: i64, z: usize) -> Option<f64> {
        let (a, e) = self.zeilen[z];
        if von >= e || bis <= a { return None; }
        if bis >= e { return Some(self.strich[z] - 0.5); }
        Some(self.takte.iter().find(|t| t.0 == bis).map(|t| t.1 - 0.5).unwrap_or_else(|| self.x(bis, z) - 0.4))
    }
}

/// Die Akkordsymbole eines Systems in einer Zeile: linksbündig über ihrer
/// Spalte, alle auf einer Grundlinie über allem, was darunter steht.
fn akkorde_zeichnen(a: &mut Ausgabe, st: &Stueck, s: usize, spalten: &[(i64, f64, usize)], z: usize) {
    let mut dort: Vec<(f64, &str, Option<griffbild::Bild>, i64)> = Vec::new();
    for (&(_, pos), an) in st.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)) {
        let Some(t) = &an.akkord else { continue };
        if let Some(&(_, x, _)) = spalten.iter().find(|k| k.0 == pos && k.2 == z) { dort.push((x, t, st.griffbild(s, t), pos)); }
    }
    let kante = dort.iter().map(|(x, t, b, _)| a.oberkante(x - 0.2, x + akkord_breite_mit(t, b.as_ref()))).fold(0.0, f64::min);
    // die Griffbilder auf einer Höhe, darüber die Namen
    let hoch = dort.iter().filter_map(|d| d.2.as_ref()).map(|b| griffbild::felder(b) as f64 * BUND + 0.9).fold(0.0, f64::max);
    let unten = (kante - 0.5).min(-1.0);
    let y = if hoch > 0.0 { unten - hoch - 0.2 - 0.25 * AKKORD } else { (kante - 0.5 - 0.25 * AKKORD).min(-1.4) };
    for (x, t, b, pos) in dort {
        let ab = a.kaesten.len();
        if let Some(b) = b { griffbild_zeichnen(a, &b, x, unten - hoch + 0.9); }
        a.wort_an(t, x, y, AKKORD, 4.0);
        a.zeichen(ab, Art::Akkord, s, pos);
    }
}

/// Ein Griffbild, linke obere Ecke (x, y): Saiten und Bünde, Punkte, wo die
/// Finger liegen, darüber x (gedämpft) und o (leer).
fn griffbild_zeichnen(a: &mut Ausgabe, b: &griffbild::Bild, x: f64, y: f64) {
    let (erster, felder) = (griffbild::erster_bund(b), griffbild::felder(b));
    let (w, h) = (SAITE * (b.len() - 1) as f64, BUND * felder as f64);
    let sx = |s: usize| x + SAITE * s as f64;
    for s in 0..b.len() { a.linie(sx(s), y, sx(s), y + h, 0.07); }
    for f in 0..=felder { a.linie(x - 0.035, y + BUND * f as f64, x + w + 0.035, y + BUND * f as f64, 0.07); }
    // oben der Sattel, weiter hinten die Zahl des Bunds
    if erster == 1 { a.linie(x - 0.035, y - 0.08, x + w + 0.035, y - 0.08, 0.24); }
    else { a.wort_an(&erster.to_string(), x + w + 0.45, y + BUND / 2.0 + 0.3, 1.1, 4.0); }
    let fy = |q: i32| y + BUND * ((q - erster) as f64 + 0.5);
    if let Some((m, von, bis)) = griffbild::quer(b) { a.linie(sx(von), fy(m), sx(bis), fy(m), 0.3); }
    for (s, q) in b.iter().enumerate() {
        let (px, py) = (sx(s), y - 0.5);
        match q {
            None => for r in [-0.2, 0.2] { a.linie(px - 0.2, py - r, px + 0.2, py + r, 0.08); },
            Some(0) => {
                let ring = |r: f64| (0..=12).map(|k| { let w = k as f64 / 12.0 * std::f64::consts::TAU; (px + r * w.cos(), py + r * w.sin()) }).collect::<Vec<_>>();
                a.streifen(&ring(0.25), &ring(0.16));
            }
            Some(q) => a.punkt(px, fy(*q), 0.3),
        }
    }
}

/// Die Ziffern des Generalbasses in einer Zeile: untereinander unter ihrer
/// Spalte, die obersten auf einer Höhe unter allem, was dort steht.
fn ziffern_zeichnen(a: &mut Ausgabe, st: &Stueck, s: usize, spalten: &[(i64, f64, usize)], z: usize) {
    const H: f64 = 1.3;
    let dort: Vec<(f64, &Vec<crate::generalbass::Figur>, i64)> = st.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)).filter_map(|(&(_, pos), an)| {
        let x = spalten.iter().find(|k| k.0 == pos && k.2 == z)?.1;
        Some((x + gl::KOPF_SCHWARZ.b() / 2.0, an.figuren.as_ref()?, pos))
    }).collect();
    if dort.is_empty() { return; }
    let y0 = dort.iter().map(|d| a.unterkante(d.0 - 0.9, d.0 + 0.9)).fold(a.boden + 1.0, f64::max) + 0.5 + H / 2.0;
    // je Reihe das rechte Ende der Ziffer davor, für den Strich
    let mut ende: Vec<f64> = Vec::new();
    for (x, figuren, pos) in dort {
        let ab = a.kaesten.len();
        for (i, f) in figuren.iter().enumerate() {
            let y = y0 + (H + 0.3) * i as f64;
            if ende.len() <= i { ende.resize(i + 1, x - 1.5); }
            if f.weiter {
                a.linie(ende[i] + 0.2, y, x + 0.6, y, HALS);
                ende[i] = x + 0.4;
                continue;
            }
            let b = 0.9 * f.zahl.len() as f64;
            for (j, c) in f.zahl.chars().enumerate() { a.text(c, x - b / 2.0 + 0.45 + 0.9 * j as f64, y, H); }
            if let Some(v) = f.vorzeichen {
                // allein steht es mittig, sonst vor der Zahl
                let (g, bezug) = vz_glyphe(v);
                let w = g.b() * VK;
                a.glyphe_k(g, if f.zahl.is_empty() { x - w / 2.0 } else { x - b / 2.0 - w - 0.2 }, y, bezug, VK);
            }
            let r = x + b / 2.0;
            match f.zusatz {
                Some('/') => a.linie(r - 1.1, y + 0.45, r + 0.35, y - 0.55, HALS),
                Some(_) => { a.linie(r + 0.1, y, r + 0.8, y, HALS); a.linie(r + 0.45, y - 0.35, r + 0.45, y + 0.35, HALS); }
                None => {}
            }
            ende[i] = r + if f.zusatz.is_some() { 0.8 } else { 0.1 };
        }
        a.zeichen(ab, Art::Figuren, s, pos);
        // wo nichts steht, ist auch nichts weiterzuführen
        for e in ende.iter_mut().skip(figuren.len()) { *e = x; }
    }
}

/// Eine kleine Note im Text (Tempo): ihr Maßstab.
const NOTENBILD: f64 = 0.65;

fn notenbild_kopf(wert: i64) -> Glyphe {
    if wert >= GANZE { gl::KOPF_GANZ } else if wert >= GANZE / 2 { gl::KOPF_HOHL } else { gl::KOPF_SCHWARZ }
}

fn notenbild_breite(wert: i64, punkte: u8) -> f64 {
    let fahne: f64 = if wert < GANZE / 4 { 0.75 } else { 0.0 };
    notenbild_kopf(wert).b() * NOTENBILD + fahne.max(0.5 * punkte as f64)
}

/// Die Note von x nach rechts, ihr Kopf auf der Grundlinie y.
fn notenbild(a: &mut Ausgabe, x: f64, y: f64, wert: i64, punkte: u8) {
    let g = notenbild_kopf(wert);
    let my = y - g.h() * NOTENBILD / 2.0;
    a.glyphe_k(g, x, my, g.mitte(), NOTENBILD);
    let r = x + g.b() * NOTENBILD;
    if wert < GANZE {
        let hx = r - HALS / 2.0;
        a.linie(hx, my, hx, y - 2.3, HALS);
        let balken = (GANZE / 4 / wert).max(1).ilog2() as i32;
        faehnchen_k(a, hx, y - 2.3, true, balken, NOTENBILD);
    }
    for i in 0..punkte { a.punkt(r + 0.35 + 0.5 * i as f64, my, 0.18); }
}

/// Texte über dem System (`rit.`) und im obersten die Tempowechsel, jeder über
/// dem, was an seiner Stelle schon steht.
fn texte_zeichnen(a: &mut Ausgabe, st: &Stueck, s: usize, lage: &Lage, z: usize, oberstes: bool) {
    let (zs, ze) = lage.zeilen[z];
    // Mit einem Wechsel steht auch das erste Tempo da.
    let mut dort: std::collections::BTreeMap<i64, (Option<crate::modell::Tempo>, Option<&str>)> = Default::default();
    if oberstes && zs == 0 && st.tempo_zeigen() { dort.insert(0, (Some(st.tempo), None)); }
    // (die Tempi gehören dem ersten System, auch wenn es hier fehlt)
    for (&(_, p), an) in st.anweisungen.range((0, zs)..(0, ze)).filter(|_| oberstes) {
        if an.tempo.is_some() { dort.entry(p).or_default().0 = an.tempo; }
    }
    for (&(_, p), an) in st.anweisungen.range((s, zs)..(s, ze)) {
        if an.ueber.is_some() { dort.entry(p).or_default().1 = an.ueber.as_deref(); }
    }
    let linien = st.strichlinien(s, true);
    linien_weiter(a, st, s, lage, z, true);
    for (p, (tempo, text)) in dort {
        let t = ohne_striche(text.unwrap_or("")).0;
        if t.is_empty() && tempo.is_none() { continue; }
        let mut b = TEXT * LIED_ZEICHEN * t.chars().count() as f64;
        let zahl = tempo.map(|t| format!("= {}", crate::modell::zahl((t.zahl * 10.0).round() / 10.0)));
        let note = tempo.map(|t| zerlegen(t.schlag())[0]);
        let nb = note.map_or(0.0, |(w, p, _)| notenbild_breite(w, p) + 0.35);
        let abstand = if t.is_empty() { 0.0 } else { 0.8 };
        if let Some(q) = &zahl { b += abstand + nb + TEXT * LIED_ZEICHEN * q.chars().count() as f64; }
        let mut x = lage.x(p, z).min(lage.strich[z] - b).max(0.0);
        let linie = linien.iter().find(|l| l.0 == p).and_then(|l| lage.ende(l.0, l.1, z));
        let y = (a.oberkante(x - 0.3, linie.unwrap_or(0.0).max(x + b + 0.3)) - 0.5 - 0.25 * TEXT).min(-1.4);
        let ab = a.kaesten.len();
        if let Some(x1) = linie { gestrichelt(a, x + b + 0.2, x1, y - 0.4); }
        if !t.is_empty() {
            a.wort_an(t, x, y, TEXT, 4.0);
            a.zeichen(ab, Art::Ueber, s, p);
            x += TEXT * LIED_ZEICHEN * t.chars().count() as f64 + abstand;
        }
        let ab = a.kaesten.len();
        if let Some(q) = zahl {
            if let Some((w, p, _)) = note { notenbild(a, x, y, w, p); }
            a.wort_an(&q, x + nb, y, TEXT, 4.0);
            a.zeichen(ab, Art::Tempo, 0, p);
        }
    }
}

/// Texte unter dem System (`dolce`), unter dem, was dort schon steht.
fn unten_texte(a: &mut Ausgabe, st: &Stueck, s: usize, lage: &Lage, z: usize) {
    let (zs, ze) = lage.zeilen[z];
    let linien = st.strichlinien(s, false);
    linien_weiter(a, st, s, lage, z, false);
    for (&(_, p), an) in st.anweisungen.range((s, zs)..(s, ze)) {
        let Some(t) = an.unter.as_deref().map(|t| ohne_striche(t).0).filter(|t| !t.is_empty()) else { continue };
        let b = TEXT * LIED_ZEICHEN * t.chars().count() as f64;
        let x = lage.x(p, z).min(lage.strich[z] - b).max(0.0);
        let linie = linien.iter().find(|l| l.0 == p).and_then(|l| lage.ende(l.0, l.1, z));
        let y = (a.unterkante(x - 0.3, linie.unwrap_or(0.0).max(x + b + 0.3)) + 0.5 + 0.75 * TEXT).max(6.5);
        let ab = a.kaesten.len();
        if let Some(x1) = linie { gestrichelt(a, x + b + 0.2, x1, y - 0.4); }
        a.wort_an(t, x, y, TEXT, 4.0);
        a.zeichen(ab, Art::Unter, s, p);
    }
}

/// Ein Übungszeichen im Kasten über dem Taktanfang.
fn probe_zeichnen(a: &mut Ausgabe, t: &str, x: f64) {
    let b = (PROBE * LIED_ZEICHEN * t.chars().count() as f64 + 0.8).max(PROBE);
    let y = (a.oberkante(x - 0.2, x + b + 0.2) - 0.6).min(-1.2);
    a.wort_an(t, x + b / 2.0, y - 0.55, PROBE, 3.0);
    let o = y - PROBE - 0.1;
    for (x0, y0, x1, y1) in [(x, y, x + b, y), (x, o, x + b, o), (x, o, x, y), (x + b, o, x + b, y)] { a.linie(x0, y0, x1, y1, HALS); }
}

/// Titel und Untertitel mittig, darunter links der Dichter und rechts der
/// Komponist; `None` ohne Angaben.
fn titel_zeichnen(st: &Stueck, breite: f64) -> Option<Ausgabe> {
    let [titel, unter, komponist, dichter, ..] = &st.angaben;
    if st.angaben[..4].iter().all(|a| a.is_empty()) { return None; }
    let mut a = Ausgabe::default();
    let mut y = 0.0;
    for (i, t, g) in [(0, titel, TITEL), (1, unter, UNTERTITEL)] {
        if t.is_empty() { continue; }
        if y > 0.0 { y += 0.5; }
        y += 0.75 * g;
        let ab = a.kaesten.len();
        a.wort_an(t, breite / 2.0, y, g, 3.0);
        a.zeichen(ab, Art::Angabe(i), 0, 0);
        y += 0.25 * g;
    }
    if !komponist.is_empty() || !dichter.is_empty() {
        if y > 0.0 { y += 0.8; }
        y += 0.75 * NAME;
        for (i, t, x, wo) in [(3, dichter, 0.0, 4.0), (2, komponist, breite, 2.0)] {
            if t.is_empty() { continue; }
            let ab = a.kaesten.len();
            a.wort_an(t, x, y, NAME, wo);
            a.zeichen(ab, Art::Angabe(i), 0, 0);
        }
    }
    Some(a)
}

/// Die geschweifte Klammer vor zwei Systemen, rechte Kante bei `x`, von
/// `oben` bis `unten`: zwei geschwungene Striche, in der Mitte die Spitze.
fn geschweifte_klammer(a: &mut Ausgabe, x: f64, oben: f64, unten: f64) {
    let h = unten - oben;
    let m = oben + h / 2.0;
    for s in [1.0, -1.0] {
        let y0 = if s > 0.0 { oben } else { unten };
        let p = |dx: f64, anteil: f64| (x + dx, y0 + s * anteil * h / 2.0);
        let aussen = bezier([p(0.0, 0.0), p(-1.5, 0.1), p(0.0, 0.9), p(-0.95, 1.0)], 16);
        let innen = bezier([p(0.0, 0.0), p(-0.4, 0.25), p(0.75, 0.75), p(-0.95, 1.0)], 16);
        a.streifen(&aussen, &innen);
    }
    let _ = m;
}

/// Die eckige Klammer vor mehreren Instrumenten: ein dicker Strich mit
/// Haken nach rechts, die spitz auslaufen.
fn eckige_klammer(a: &mut Ausgabe, x: f64, oben: f64, unten: f64) {
    let d = SCHLUSSSTRICH / 2.0;
    a.linie(x, oben - 0.4, x, unten + 0.4, SCHLUSSSTRICH);
    for (y, s) in [(oben - 0.4, -1.0), (unten + 0.4, 1.0)] {
        let spitze = (x + 1.3, y + s * 0.75);
        let aussen = bezier([(x - d, y), (x + 0.3, y + s * 0.1), (x + 0.9, y + s * 0.35), spitze], 8);
        let innen = bezier([(x - d, y - s * 0.35), (x + 0.4, y - s * 0.3), (x + 0.95, y + s * 0.1), spitze], 8);
        a.streifen(&aussen, &innen);
    }
}

/// So weit rückt ein Legatobogen je Bogen in ihm nach außen.
const LEGATO_STUFE: f64 = 0.7;

/// Ein Legatobogen über die Teile `kette` (Anfang bis Ende einer Stimme),
/// soweit er in Zeile `z` liegt. Über den Köpfen, wenn nicht alle Hälse
/// nach oben zeigen; mehrstimmig von der anderen Stimme weg. Liegen
/// `innen` Bögen in ihm, rückt er je um `LEGATO_STUFE` nach außen. `dy`
/// verschiebt jeden Teil in die Lage seines Systems (über zwei Systeme;
/// der Bogen ist dann quer zur Sehne gewölbt).
fn legato_zeichnen(a: &mut Ausgabe, teile: &[Teil], kette: &[usize], innen: usize, z: usize, kopf: f64, ende: f64,
                   dy: &dyn Fn(&Teil) -> f64, quer: bool) {
    let erste = &teile[kette[0]];
    let letzte = &teile[*kette.last().unwrap()];
    if erste.zeile > z || letzte.zeile < z { return; }
    let noten: Vec<&Teil> = kette.iter().map(|&k| &teile[k]).filter(|t| !t.pause()).collect();
    let unten = if erste.mehr { !erste.oben_stimme() } else { noten.iter().all(|t| t.hat_hals() && t.hals_oben) };
    let s = if unten { 1.0 } else { -1.0 };
    // Ende an einer Note: am Kopf, oder am Hals, wenn er zum Bogen zeigt.
    let punkt = |t: &Teil| -> (f64, f64) {
        let hals_hier = t.hat_hals() && t.hals_oben != unten;
        let (x, y) = if hals_hier {
            (t.hals_x(), t.hals_ende + s * 0.4)
        } else if unten {
            (t.x + t.kopf().b() / 2.0, y_von(t.p_unten()) + 0.8)
        } else {
            (t.x + t.kopf().b() / 2.0, y_von(t.p_oben()) - 0.8)
        };
        (x, y + dy(t))
    };
    let weg = s * LEGATO_STUFE * innen as f64;
    let p_anfang = { let (x, y) = punkt(erste); (x, y + weg) };
    let p_ende = { let (x, y) = punkt(letzte); (x, y + weg) };
    let p1 = if erste.zeile == z { p_anfang } else { (kopf - 0.5, p_ende.1) };
    let p2 = if letzte.zeile == z { p_ende } else { (ende - 0.3, p1.1) };
    // So hoch, dass die Noten dazwischen frei bleiben.
    let l = (p2.0 - p1.0).max(0.5);
    let mut h: f64 = (0.1 * l + 0.4).clamp(0.6, 1.5);
    for t in noten.iter().filter(|t| t.zeile == z) {
        let xm = t.x + t.kopf().b() / 2.0;
        let u = (xm - p1.0) / l;
        if u <= 0.05 || u >= 0.95 { continue; }
        let gerade = p1.1 + (p2.1 - p1.1) * u;
        let kante = if unten {
            let mut e = y_von(t.p_unten()) + 0.5;
            if t.hat_hals() && !t.hals_oben { e = e.max(t.hals_ende); }
            e + 0.4
        } else {
            let mut e = y_von(t.p_oben()) - 0.5;
            if t.hat_hals() && t.hals_oben { e = e.min(t.hals_ende); }
            e - 0.4
        };
        let kante = kante + weg + dy(t);
        let noetig = (kante - gerade) * s / (3.0 * u * (1.0 - u) * 4.0 / 3.0);
        h = h.max(noetig);
    }
    if quer { bogen_quer(a, p1, p2, s, h.min(4.0)); } else { bogen(a, p1, p2, s, h.min(4.0)); }
}

/// Artikulation an einem Teil: Staccato und Tenuto am Kopf (in einem
/// Zwischenraum), Akzent und Marcato außerhalb des Systems, die Fermate
/// zuoberst. Gegenüber dem Hals; mehrstimmig von der anderen Stimme weg.
fn artikulation_zeichnen(a: &mut Ausgabe, t: &Teil) {
    if t.artikel & ARPEGGIO != 0 && !t.pause() { arpeggio_zeichnen(a, t); }
    if t.artikel == 0 { return; }
    let oben = if t.mehr { t.oben_stimme() } else if t.pause() || !t.hat_hals() { true } else { !t.hals_oben };
    let s = if oben { -1.0 } else { 1.0 };
    let (o, u) = t.senkrecht();
    let mut kante = if oben { o } else { u };
    // ein Hals auf dieser Seite (mehrstimmig)
    if t.hat_hals() && t.hals_oben == oben { kante = if oben { kante.min(t.hals_ende) } else { kante.max(t.hals_ende) }; }
    let xm = if t.pause() { t.x + t.pausen_glyphe().0.b() / 2.0 } else { t.x + t.kopf().b() / 2.0 };
    for (bit, g) in [(STACCATO, gl::STACCATO), (KEIL, gl::KEIL), (TENUTO, gl::TENUTO), (AKZENT, gl::AKZENT), (MARCATO, gl::MARCATO)] {
        if t.artikel & bit == 0 { continue; }
        let h = g.h();
        let mut mitte = kante + s * (0.35 + h / 2.0);
        if bit == STACCATO || bit == TENUTO {
            // im System in die Mitte eines Zwischenraums
            if (-0.1..=4.1).contains(&mitte) {
                let raum = (mitte - 0.5).round() + 0.5;
                mitte = if (raum - mitte) * s >= -1e-9 { raum } else { raum + s };
            }
        } else {
            // außerhalb des Systems
            mitte = if oben { mitte.min(-0.4 - h / 2.0) } else { mitte.max(4.4 + h / 2.0) };
        }
        if bit == KEIL {
            // die Spitze zeigt auf den Kopf
            let (b, f) = (g.b() / 2.0 + 0.05, mitte + s * h / 2.0);
            a.dreieck((xm - b, f), (xm + b, f), (xm, mitte - s * h / 2.0));
        } else if bit == MARCATO {
            // ein Keil, die Spitze vom Kopf weg
            let (b, d) = (g.b() / 2.0, 0.24);
            let spitze = mitte + s * h / 2.0;
            let fuss = mitte - s * h / 2.0;
            a.viereck((xm - b, fuss), (xm - b + d, fuss), (xm + d / 2.0, spitze), (xm - d / 2.0, spitze));
            a.viereck((xm + b - d, fuss), (xm + b, fuss), (xm + d / 2.0, spitze), (xm - d / 2.0, spitze));
        } else {
            a.glyphe(g, xm - g.b() / 2.0, mitte, g.mitte());
        }
        kante = mitte + s * h / 2.0;
    }
    // Die Fermate zuoberst -- über dem System, nur eine untere Stimme
    // bekommt sie darunter.
    if t.artikel & FERMATE != 0 {
        let f_oben = !t.mehr || t.oben_stimme();
        if f_oben != oben {
            kante = if f_oben { o } else { u };
            if t.hat_hals() && t.hals_oben == f_oben { kante = if f_oben { kante.min(t.hals_ende) } else { kante.max(t.hals_ende) }; }
        }
        let g = if f_oben { gl::FERMATE_OBEN } else { gl::FERMATE_UNTEN };
        let s = if f_oben { -1.0 } else { 1.0 };
        let h = g.h();
        let mut mitte = kante + s * (0.4 + h / 2.0);
        mitte = if f_oben { mitte.min(-0.6 - h / 2.0) } else { mitte.max(4.6 + h / 2.0) };
        a.glyphe(g, xm - g.b() / 2.0, mitte, g.mitte());
    }
}

/// Eine Oktavierung von x0 bis x1: das Zeichen, dann gestrichelt, am Ende
/// (`haken`) ein Haken zum System hin. Über dem System (8va), darunter (8vb).
fn oktave_zeichnen(a: &mut Ausgabe, n: i32, x0: f64, x1: f64, haken: bool) {
    let g = match n { 1 => gl::OKTAVE_8VA, 2 => gl::OKTAVE_15MA, -1 => gl::OKTAVE_8VB, _ => gl::OKTAVE_15MB };
    let x1 = x1.max(x0 + g.b() + 0.9);
    // Zeichen und Linie an der Kante, die vom System weg zeigt.
    let (y_glyphe, y_linie, s) = if n > 0 {
        let y = (a.oberkante(x0, x1) - 0.5).min(-0.8);
        (y, y - g.h() + 0.1, 1.0)
    } else {
        let y = (a.unterkante(x0, x1) + 0.5).max(4.8) + g.h();
        (y, y - 0.1, -1.0)
    };
    a.glyphe(g, x0, y_glyphe, g.unten);
    let mut x = x0 + g.b() + 0.25;
    while x < x1 {
        a.linie(x, y_linie, (x + 0.6).min(x1), y_linie, KLAMMER);
        x += 1.0;
    }
    if haken { a.linie(x1, y_linie - s * KLAMMER / 2.0, x1, y_linie + s * 0.9, KLAMMER); }
}

/// Eine waagerechte Schlangenlinie (Triller): ganze Wellen.
fn schlange(a: &mut Ausgabe, x0: f64, x1: f64, y: f64) {
    let wellen = ((x1 - x0) / 0.9).round().max(1.0);
    let n = (wellen * 12.0) as usize;
    let kante = |d: f64| -> Vec<(f64, f64)> {
        (0..=n).map(|k| { let u = k as f64 / n as f64; (x0 + u * (x1 - x0), y - 0.2 * (u * wellen * std::f64::consts::TAU).sin() + d) }).collect()
    };
    a.streifen(&kante(-0.12), &kante(0.12));
}

/// Die gestrichelte Linie hinter einem Wort (`rit.`, `cresc.`).
fn gestrichelt(a: &mut Ausgabe, x0: f64, x1: f64, y: f64) {
    let mut x = x0;
    while x + 0.3 < x1 {
        a.linie(x, y, (x + 0.9).min(x1), y, KLAMMER);
        x += 1.7;
    }
}

/// Die gestrichelten Linien über oder unter einem System, die in einer Zeile
/// davor beginnen.
fn linien_weiter(a: &mut Ausgabe, st: &Stueck, s: usize, lage: &Lage, z: usize, oben: bool) {
    for (von, bis, _) in st.strichlinien(s, oben).into_iter().filter(|l| l.0 < lage.zeilen[z].0) {
        let (Some(x0), Some(x1)) = (lage.anfang(von, bis, z), lage.ende(von, bis, z)) else { continue };
        let y = if oben { (a.oberkante(x0, x1) - 1.0).min(-1.9) } else { (a.unterkante(x0, x1) + 1.2).max(6.0) };
        let ab = a.kaesten.len();
        gestrichelt(a, x0, x1, y);
        a.zeichen(ab, if oben { Art::Ueber } else { Art::Unter }, s, von);
    }
}

/// Triller und andere Verzierungen über der Note (übereinander), für die
/// untere Stimme eines Paars darunter; dahinter Atemzeichen und Zäsur.
fn verzierungen_zeichnen(a: &mut Ausgabe, t: &Teil, zug: Option<f64>) {
    let zeichen: [(u64, &[Glyphe]); 7] = [(TRILLERT, &[gl::TRILLER]), (MORDENT, &[gl::PRALLER_1, gl::PRALLER_2]), (PRALLER, &[gl::PRALLER_1, gl::PRALLER_2]),
        (DOPPELSCHLAG, &[gl::DOPPELSCHLAG]), (DOPPELSCHLAG_UM, &[gl::DOPPELSCHLAG_UM]), (ABSTRICH, &[gl::ABSTRICH]), (AUFSTRICH, &[gl::AUFSTRICH])];
    for (bit, stuecke) in zeichen {
        if t.artikel & bit == 0 { continue; }
        // (der Doppelschlag ist in der Schrift recht groß)
        let k = if bit & (DOPPELSCHLAG | DOPPELSCHLAG_UM) != 0 { 0.8 } else { 1.0 };
        let g = stuecke[0];
        let b = (stuecke[1..].iter().map(|_| g.v()).sum::<f64>() + stuecke.last().unwrap().b()) * k;
        let x = t.x + t.kopf().b() / 2.0 - b / 2.0;
        let h = g.h() * k;
        let zug = zug.filter(|x1| bit == TRILLERT && *x1 > x + b + 0.8);
        let rechts = zug.unwrap_or(x + b);
        let y = if t.mehr && !t.oben_stimme() { (a.unterkante(x, rechts) + 0.4 + h).max(5.0 + h) }
            else { (a.oberkante(x, rechts) - 0.4).min(-0.6) };
        if let Some(x1) = zug { schlange(a, x + b + 0.25, x1, y - 0.4); }
        for (i, s) in stuecke.iter().enumerate() { a.glyphe_k(*s, x + i as f64 * g.v(), y, g.unten, k); }
        if bit == MORDENT { a.linie(x + b / 2.0, y - h - 0.35, x + b / 2.0, y + 0.35, 0.16); }
    }
    let x = t.rechts() + 0.5 + 0.5 * t.punkte as f64;
    if t.artikel & ATEM != 0 {
        let g = gl::ATEM;
        let y = a.oberkante(x, x + g.b()).min(0.2) - 0.2;
        a.glyphe(g, x, y, g.unten);
    }
    if t.artikel & ZAESUR != 0 {
        let y = a.oberkante(x, x + 1.2).min(0.5) + 0.3;
        for d in [0.0, 0.5] { a.linie(x + d, y, x + d + 0.7, y - 1.8, HALS * 1.3); }
    }
}

/// Die Striche eines Tremolos: durch den Hals, ohne Hals über dem Kopf.
fn tremolo_zeichnen(a: &mut Ausgabe, t: &Teil) {
    let Some(n) = TREMOLO.iter().position(|b| t.artikel & b != 0) else { return };
    let s = if t.hals_oben { 1.0 } else { -1.0 }; // vom Ende des Halses zum Kopf
    let (x, y0) = if t.hat_hals() { (t.hals_x(), t.hals_ende + s * (0.8 + 0.6 * t.balken() as f64)) }
        else { (t.x + t.kopf().b() / 2.0, if t.mehr && !t.oben_stimme() { t.senkrecht().1 + 0.9 } else { t.senkrecht().0 - 0.9 - 0.65 * n as f64 }) };
    let s = if t.hat_hals() { s } else { 1.0 };
    for k in 0..=n {
        let y = y0 + s * 0.65 * k as f64;
        a.viereck((x - 0.6, y + 0.1), (x + 0.6, y - 0.3), (x + 0.6, y + 0.05), (x - 0.6, y + 0.45));
    }
}

/// Die Striche eines Tremolos zwischen zwei Noten: wie Balken, aber frei
/// zwischen den Hälsen, ohne Hälse (Ganze) zwischen den Köpfen.
fn tremolo_paar_zeichnen(a: &mut Ausgabe, t: &Teil, n: &Teil) {
    let striche = t.tuole.map(|t| t.tremolo).unwrap_or(0) as f64;
    let s = if t.hals_oben { 1.0 } else { -1.0 };
    let (x1, x2, y1, y2) = if t.hat_hals() {
        let ab = s * BALKEN_ABSTAND * t.balken() as f64;
        (t.hals_x() + 0.4, n.hals_x() - 0.4, t.hals_ende + ab, n.hals_ende + ab)
    } else {
        let m = |t: &Teil| (y_von(t.p_oben()) + y_von(t.p_unten())) / 2.0 - s * BALKEN_ABSTAND * (striche - 1.0) / 2.0;
        (t.rechts() + 0.4, n.x - n.vor() - 0.4, m(t), m(n))
    };
    // zwischen Köpfen flach, damit die Striche nicht ineinander laufen
    let (mitte, hub) = ((y1 + y2) / 2.0, if t.hat_hals() { (y2 - y1) / 2.0 } else { ((y2 - y1) / 2.0).clamp(-0.25, 0.25) });
    for k in 0..striche as usize {
        let y = mitte + s * (BALKEN_ABSTAND * k as f64 + if t.hat_hals() { BALKEN / 2.0 } else { 0.0 });
        a.viereck((x1, y - hub - BALKEN / 2.0), (x2, y + hub - BALKEN / 2.0), (x2, y + hub + BALKEN / 2.0), (x1, y - hub + BALKEN / 2.0));
    }
}

/// Glissando von `t` zu `n`: je Kopf eine Linie; `dy` verschiebt in die Lage
/// der Systeme.
fn gliss_zeichnen(a: &mut Ausgabe, t: &Teil, n: &Teil, dy: &dyn Fn(&Teil) -> f64) {
    for (i, k) in t.koepfe.iter().enumerate() {
        let Some(q) = n.koepfe.get(i).or(n.koepfe.last()) else { continue };
        let x1 = t.kopf_x(k) + t.kopf().b() + 0.3 + 0.5 * t.punkte as f64;
        let x2 = (n.x - n.vor() - 0.1).max(x1 + 0.5);
        let (mut y1, mut y2) = (y_von(k.p) + dy(t), y_von(q.p) + dy(n));
        if t.tab.is_some() && y1 == y2 {
            // auf einer Saite: ein schräger Strich, hinauf oder hinab
            let r = 0.45 * (q.ton.midi() - k.ton.midi()).signum() as f64;
            (y1, y2) = (y1 + 2.0 * r, y2 - 2.0 * r);
        }
        // an Kopf und Ziel ein wenig vorbei, der Steigung nach
        let r = 0.25 * (y2 - y1).signum();
        a.linie(x1, if y1 == y2 { y1 } else { y1 + r }, x2, if y1 == y2 { y2 } else { y2 - r }, HALS);
    }
}

/// Das H oder P am Bogen zur nächsten Note, auf seiner Seite.
fn buchstabe_zeichnen(a: &mut Ausgabe, t: &Teil, n: &Teil) {
    let wort = if t.artikel & AUFSCHLAG != 0 { "H" } else if t.artikel & ABZUG != 0 { "P" } else { return };
    let x = (t.x + t.kopf().b() + n.x) / 2.0;
    let unten = if t.mehr { !t.oben_stimme() } else { [t, n].iter().all(|t| t.hat_hals() && t.hals_oben) };
    let y = if unten { a.unterkante(x - 0.5, x + 0.5) + 1.2 } else { a.oberkante(x - 0.5, x + 0.5) - 0.4 };
    a.wort_an(wort, x, y, 1.2, 3.0);
}

/// Eine gezogene Saite: ein Pfeil vom obersten Kopf hinauf, darüber wie weit.
fn ziehen_zeichnen(a: &mut Ausgabe, t: &Teil) {
    let (Some(n), Some(k)) = (ZIEHEN.iter().position(|b| t.artikel & b != 0), t.koepfe.last()) else { return };
    let (x0, y0) = (t.x + t.kopf().b() + 0.3 + 0.5 * t.punkte as f64, y_von(k.p));
    let x = x0 + 1.1;
    let oben = a.oberkante(x0, x + 0.4).min(-0.3) - 1.2;
    let kurve = |d: f64| bezier([(x0, y0 + d), (x0 + 0.8, y0 + d), (x + d, y0 - 0.4), (x + d, oben + 0.5)], 12);
    a.streifen(&kurve(-0.1), &kurve(0.1));
    a.dreieck((x - 0.3, oben + 0.6), (x + 0.3, oben + 0.6), (x, oben));
    a.wort_an(["½", "full", "1½", "2"][n], x, oben - 0.3, 1.3, 3.0);
}

/// Aufschlagen, Abziehen, Rutschen und Ziehen in einer Tabulatur, die die
/// Noten darüber zeigt: dieselben Zeichen, an den Bünden statt an den Köpfen.
fn tab_technik(a: &mut Ausgabe, teile: &[Teil], griffe: &std::collections::BTreeMap<usize, Vec<crate::tab::Griff>>, z: usize, saiten: usize, kopf: f64, ende: f64) {
    for (&k, g) in griffe {
        // am letzten Teil einer übergebundenen Note steht, wohin es geht
        let mut letzter = k;
        while let Some(n) = teile[letzter].naechster.filter(|_| teile[letzter].koepfe.last().is_some_and(|h| h.bogen)) { letzter = n; }
        let hin = teile[letzter].artikel & ZUR_NAECHSTEN;
        let ziehen = teile[k].artikel & ZIEHEN.iter().sum::<u64>();
        if hin | ziehen == 0 || !teile[k].sichtbar() { continue; }
        let am_bund = |k: usize, g: &[crate::tab::Griff]| -> Teil {
            let mut t = Teil { wert: GANZE, mehr: false, punkte: 0, tab: Some(saiten), artikel: hin | ziehen, ..teile[k].clone() };
            t.x += (teile[k].kopf().b() - t.kopf().b()) / 2.0;
            for (kopf, g) in t.koepfe.iter_mut().zip(g) {
                kopf.versetzt = false;
                kopf.p = 8 - 3 * (saiten - 1 - g.map(|g| g.0).unwrap_or(0)) as i32;
            }
            t
        };
        let t = am_bund(k, g);
        a.wer = t.element;
        if t.zeile == z { ziehen_zeichnen(a, &t); }
        let Some((n, gn)) = teile[letzter].naechster.filter(|_| hin != 0).and_then(|n| griffe.get(&n).map(|g| (n, g))) else { continue };
        let paar = [t, am_bund(n, gn)];
        if hin & (AUFSCHLAG | ABZUG) != 0 { legato_zeichnen(a, &paar, &[0, 1], 0, z, kopf, ende, &|_| 0.0, false); }
        if paar[0].zeile != z || paar[1].zeile != z { continue; }
        buchstabe_zeichnen(a, &paar[0], &paar[1]);
        if hin & GLISSANDO != 0 { gliss_zeichnen(a, &paar[0], &paar[1], &|_| 0.0); }
    }
    a.wer = None;
}

/// Der Fingersatz übereinander über der Note (der oberste Ton zuoberst),
/// `unten` (linke Hand) und für die untere Stimme darunter.
fn finger_zeichnen(a: &mut Ausgabe, t: &Teil, unten: bool) {
    const H: f64 = 1.1;
    if t.finger.is_empty() { return; }
    let x = t.x + t.kopf().b() / 2.0;
    let unten = if t.mehr { !t.oben_stimme() } else { unten };
    // (so breit, dass ein Hals auf dieser Seite mitzählt)
    let (x0, x1) = (x - 0.6, x + 0.6);
    if unten {
        let mut y = a.unterkante(x0, x1).max(4.2) + 0.3 + H / 2.0;
        for f in t.finger.iter().rev() { a.text(char::from(b'0' + f), x, y, H); y += H + 0.2; }
    } else {
        let mut y = a.oberkante(x0, x1).min(-0.2) - 0.3 - H / 2.0;
        for f in &t.finger { a.text(char::from(b'0' + f), x, y, H); y -= H + 0.2; }
    }
}

/// Die Töne eines Teils, die einen Namen bekommen (`names=`): Lage und Name.
fn namen_von(st: &Stueck, t: &Teil) -> Vec<(i32, String)> {
    let Some(n) = st.notennamen else { return vec![] };
    if t.unsichtbar || t.tab.is_some() { return vec![]; }
    t.koepfe.iter().filter(|k| !k.fortsetzung && k.ton.trommel == 0).map(|k| (k.ton.klang(), n.von(&k.ton))).collect()
}

/// Die Namen der Noten in Reihen unter dem System, die tiefste zuunterst.
fn namen_zeichnen(a: &mut Ausgabe, st: &Stueck, teile: &[&Teil]) {
    let mut spalten: std::collections::BTreeMap<i64, (f64, Vec<(i32, String, Option<usize>)>)> = Default::default();
    for t in teile {
        let n = namen_von(st, t);
        if n.is_empty() { continue; }
        let s = spalten.entry(t.start).or_insert((t.x + t.kopf().b() / 2.0, vec![]));
        for (p, n) in n { if !s.1.iter().any(|q| q.0 == p) { s.1.push((p, n, t.element)); } }
    }
    let y0 = (a.unten + 0.4).max(4.6) + 0.75 * NAMEN;
    for (x, mut n) in spalten.into_values() {
        n.sort_by_key(|n| -n.0);
        for (i, (_, n, e)) in n.iter().enumerate() {
            a.wer = *e;
            a.wort_an(n, x, y0 + i as f64 * NAMEN * 1.05, NAMEN, 5.0);
        }
    }
    a.wer = None;
}

/// Weitere Strophen (`text=`), durch leere Zeilen getrennt: je zwei
/// nebeneinander, wenn es passt. Liefert die Reihen.
fn strophen_zeichnen(text: &str, breite: f64) -> Vec<Ausgabe> {
    let mut strophen: Vec<Vec<&str>> = vec![vec![]];
    for z in text.lines() {
        if !z.trim().is_empty() { strophen.last_mut().unwrap().push(z); } else if !strophen.last().unwrap().is_empty() { strophen.push(vec![]); }
    }
    strophen.retain(|s| !s.is_empty());
    let weit = strophen.iter().flatten().map(|z| silben_breite(z)).fold(0.0, f64::max);
    let n = if strophen.len() > 1 && 2.0 * weit + 4.0 <= breite { 2 } else { 1 };
    let x0 = ((breite - n as f64 * weit - (n - 1) as f64 * 4.0) / 2.0).max(0.0);
    strophen.chunks(n).map(|reihe| {
        let mut a = Ausgabe::default();
        for (i, s) in reihe.iter().enumerate() {
            for (k, z) in s.iter().enumerate() { a.wort_an(z.trim(), x0 + i as f64 * (weit + 4.0), 0.75 * LIED + k as f64 * LIED_ZEILE, LIED, 6.0); }
        }
        a
    }).collect()
}

/// Ein Arpeggio: eine Wellenlinie links vor dem Akkord samt Vorzeichen.
fn arpeggio_zeichnen(a: &mut Ausgabe, t: &Teil) {
    let x = t.x - t.vor() + t.vorschlag_breite() + t.arpeggio_breite() / 2.0;
    let (oben, unten) = t.senkrecht();
    let (oben, unten) = (oben - 0.2, unten + 0.2);
    // ganze Wellen, je gut einen Linienabstand hoch; der Strich ist quer dicker
    let wellen = (unten - oben).round().max(2.0);
    let n = (wellen * 12.0) as usize;
    let punkt = |k: usize, d: f64| {
        let u = k as f64 / n as f64;
        (x + 0.2 * (u * wellen * std::f64::consts::TAU).sin() + d, oben + u * (unten - oben))
    };
    let links: Vec<(f64, f64)> = (0..=n).map(|k| punkt(k, -0.12)).collect();
    let rechts: Vec<(f64, f64)> = (0..=n).map(|k| punkt(k, 0.12)).collect();
    a.streifen(&links, &rechts);
}

/// Eine Triolenklammer mit Zahl über (oder unter) den Teilen `v`. `dy`
/// verschiebt jeden Teil in die Lage seines Systems; über zwei Systeme
/// (`quer`) steht sie mit Klammer über allem.
fn tuole_zeichnen(a: &mut Ausgabe, teile: &[Teil], tu: &Tuole, v: &[usize], gruppen: &[Vec<usize>],
                  dy: &dyn Fn(&Teil) -> f64, quer: bool) {
    let erste = &teile[v[0]];
    let noten: Vec<&Teil> = v.iter().map(|&k| &teile[k]).filter(|t| !t.pause()).collect();
    let oben = quer || noten.first().map(|t| t.hals_oben).unwrap_or(erste.oben_stimme());
    // Um eine andere herum steht sie mit Klammer und weiter außen.
    let um_andere = tu.aussen.is_some_and(|a| a.2 == tu.gruppe);
    let zahl = if um_andere { tu.ist } else { tu.eigenes().0 }.to_string();
    let x0 = teile[v[0]].links() - 0.2;
    let x1 = teile[*v.last().unwrap()].rechts() + 0.2;
    // Genau ein Balken über allen Noten: nur die Zahl, am Balken.
    let ein_balken = !quer && !um_andere && noten.len() == v.len() && v.iter().all(|&k| teile[k].gruppe.is_some())
        && v.iter().all(|&k| teile[k].gruppe == teile[v[0]].gruppe)
        && teile[v[0]].gruppe.is_some_and(|g| gruppen[g].len() == v.len());
    let mut kante: f64 = if oben { v.iter().map(|&k| dy(&teile[k])).fold(f64::MAX, f64::min) }
        else { v.iter().map(|&k| dy(&teile[k])).fold(f64::MIN, f64::max) + 4.0 };
    for t in &noten {
        let d = dy(t);
        if oben {
            kante = kante.min(y_von(t.p_oben()) - 0.6 + d);
            if t.hat_hals() && t.hals_oben { kante = kante.min(t.hals_ende + d); }
        } else {
            kante = kante.max(y_von(t.p_unten()) + 0.6 + d);
            if t.hat_hals() && !t.hals_oben { kante = kante.max(t.hals_ende + d); }
        }
    }
    let weit = if um_andere { 2.5 } else { 1.0 };
    let y = if oben { kante - weit } else { kante + weit };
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

/// Die Linien einer Tabulatur in der Zeile `z`, darauf die Bünde: die der
/// eigenen Noten oder (`spiegel`) der Noten im System darüber. Hinter einer
/// Zahl ist die Linie unterbrochen.
fn tab_zeichnen(a: &mut Ausgabe, teile: &[Teil], s: usize, spiegel: Option<&std::collections::BTreeMap<usize, Vec<crate::tab::Griff>>>,
                z: usize, ende: f64, saiten: usize) {
    const H: f64 = 1.35;
    let mut luecken: Vec<Vec<(f64, f64)>> = vec![Vec::new(); saiten];
    for (k, t) in teile.iter().enumerate().filter(|(_, t)| t.zeile == z && t.sichtbar() && !t.pause()) {
        let eigene: Vec<crate::tab::Griff>;
        let griffe = match spiegel {
            Some(m) => match m.get(&k) { Some(g) => g, None => continue },
            None if t.system != s => continue,
            None => { eigene = t.koepfe.iter().filter_map(|k| k.griff).collect(); &eigene }
        };
        let x = t.x + t.kopf().b() / 2.0;
        let mut rand = (f64::MAX, f64::MIN);
        a.wer = t.element;
        for (g, kopf) in griffe.iter().zip(&t.koepfe) {
            if kopf.fortsetzung { continue; }
            // was sich nicht greifen lässt, steht als Fragezeichen auf der untersten Linie
            let (linie, text) = match g { Some((s, _)) if t.artikel & KREUZKOPF != 0 => (saiten - 1 - s, "x".into()),
                Some((s, b)) if t.artikel & FLAGEOLETT != 0 => (saiten - 1 - s, format!("<{}>", b)),
                Some((s, b)) => (saiten - 1 - s, b.to_string()), None => (saiten - 1, "?".into()) };
            let (y, b) = (crate::tab::ABSTAND * linie as f64, 0.75 * text.len() as f64);
            for (i, c) in text.chars().enumerate() { a.text(c, x - b / 2.0 + 0.375 + 0.75 * i as f64, y, H); }
            luecken[linie].push((x - b / 2.0 - 0.2, x + b / 2.0 + 0.2));
            rand = (rand.0.min(y), rand.1.max(y));
        }
        if let (Some(e), true) = (t.element, rand.0 <= rand.1) { a.treffer.push((e, [x - 0.8, rand.0 - 0.75, x + 0.8, rand.1 + 0.75])); }
    }
    a.wer = None;
    for (i, l) in luecken.iter_mut().enumerate() {
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        let y = crate::tab::ABSTAND * i as f64;
        let mut x = 0.0;
        for &(a0, a1) in l.iter() {
            if a0 > x { a.linie(x, y, a0, y, LINIE); }
            x = a1.max(x);
        }
        a.linie(x, y, ende, y, LINIE);
    }
}

/// Der Kopf eines Schlaginstruments statt des gewöhnlichen.
fn kopf_form(kopf: Glyphe, midi: u8, linien: i32) -> Glyphe {
    match trommel::form_auf(midi, linien) { Form::Normal => kopf, Form::Kreuz => gl::KOPF_KREUZ, Form::Kreis => gl::KOPF_KREIS, Form::Raute => gl::KOPF_RAUTE }
}

fn teil_zeichnen(a: &mut Ausgabe, t: &Teil) {
    if t.pause() && t.artikel & WIE_DAVOR != 0 {
        // wie der Takt davor: ein Schrägstrich zwischen zwei Punkten
        let (x, y) = (t.x + gl::PAUSE_1.b() / 2.0, a.boden / 2.0);
        a.viereck((x - 1.15, y + 1.0), (x - 0.5, y + 1.0), (x + 1.15, y - 1.0), (x + 0.5, y - 1.0));
        a.punkt(x - 0.8, y - 0.5, 0.22);
        a.punkt(x + 0.8, y + 0.5, 0.22);
        return;
    }
    if t.pause() {
        // Pausen: die ganze hängt an der zweiten Linie von oben, die halbe
        // sitzt auf der Mittellinie, die übrigen stehen um sie herum.
        let (g, y, b) = t.pausen_glyphe();
        a.glyphe(g, t.x, y, b);
        // Ausserhalb des Systems hat die ganze und die halbe ihre eigene Linie.
        if t.wert >= GANZE / 2 && !(0.0..=4.0).contains(&y) { a.linie(t.x - 0.35, y, t.x + g.b() + 0.35, y, HILFSLINIE); }
        for k in 0..t.punkte {
            a.punkt(t.x + g.b() + 0.45 + 0.5 * k as f64, y - 0.5, 0.2);
        }
        return;
    }
    let kopf = t.grosser_kopf();
    let gr = t.groesse();
    if let Some(n) = t.tab {
        // Die Bünde stehen schon auf den Linien; der Rhythmus daneben. Eine Halbe
        // hat einen kurzen Hals.
        if t.hat_hals() && !t.kreuz {
            let (rand, s) = if t.hals_oben { (-0.7, -1.0) } else { (crate::tab::ABSTAND * (n - 1) as f64 + 0.7, 1.0) };
            let hx = t.hals_x();
            let ab = if t.wert >= GANZE / 2 { t.hals_ende - s * 1.3 } else { rand };
            a.linie(hx, ab, hx, t.hals_ende, HALS);
            for k in 0..t.punkte { a.punkt(hx + 0.5 + 0.5 * k as f64, rand + s * 0.4, 0.2); }
            if t.gruppe.is_none() && t.balken() > 0 { faehnchen(a, hx, t.hals_ende, t.hals_oben, t.balken()); }
        }
        return;
    }
    // Hilfslinien über die ganze Breite des Akkords.
    let (hl0, hl1) = (t.links() - 0.35, t.rechts() + 0.35);
    let mut q = 3 - t.linien;
    while q >= t.p_unten() { a.linie(hl0, y_von(q), hl1, y_von(q), HILFSLINIE); q -= 2; }
    let mut q = 5 + t.linien;
    while q <= t.p_oben() { a.linie(hl0, y_von(q), hl1, y_von(q), HILFSLINIE); q += 2; }
    let links = t.links();
    for (i, k) in t.koepfe.iter().enumerate() {
        let y = y_von(k.p);
        let g = if t.artikel & FLAGEOLETT != 0 && i + 1 == t.koepfe.len() { gl::KOPF_RAUTE_HOHL }
            else if t.artikel & KREUZKOPF != 0 { gl::KOPF_KREUZ } else { kopf_form(kopf, k.ton.trommel, t.linien) };
        if t.artikel & SCHRAEG != 0 {
            let x = t.kopf_x(k);
            // schräg von (links unten) nach (rechts oben), ab der Halben hohl
            let (u, o, b) = (x - 0.1, x + kopf.b() - 0.45, if t.wert >= GANZE / 2 { 0.75 } else { 0.55 });
            let mut streifen = |von: f64, bis: f64, ab: f64, zu: f64| {
                let px = |q: f64, h: f64| u + (o - u) * h + q;
                a.viereck((px(von, ab), y + 0.9 - 1.8 * ab), (px(bis, ab), y + 0.9 - 1.8 * ab), (px(bis, zu), y + 0.9 - 1.8 * zu), (px(von, zu), y + 0.9 - 1.8 * zu));
            };
            if t.wert >= GANZE / 2 {
                streifen(0.0, 0.17, 0.0, 1.0);
                streifen(b - 0.17, b, 0.0, 1.0);
                streifen(0.0, b, 0.0, 0.08);
                streifen(0.0, b, 0.92, 1.0);
            } else {
                streifen(0.0, b, 0.0, 1.0);
            }
        } else {
            a.glyphe_k(g, t.kopf_x(k), y, g.mitte(), gr);
        }
        if k.vorzeichen.is_some() {
            // Die Spalten von rechts nach links, die erste am Akkord.
            let rechts: f64 = links - 0.2 - t.vz_breiten[..k.vz_spalte].iter().map(|w| w + 0.12).sum::<f64>();
            vorzeichen_zeichnen(a, k, rechts, y, gr);
        }
    }
    // Punkte: auf einer Linie in den Zwischenraum darüber (mehrstimmig die
    // untere Stimme darunter); ist der schon besetzt (Sekunde), daneben.
    if t.punkte > 0 {
        let mut besetzt: Vec<f64> = Vec::new();
        let runter = t.mehr && !t.oben_stimme();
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
    if !t.hat_hals() || t.kreuz { return; }
    let hx = t.hals_x();
    let ende = t.hals_ende;
    // (ein Kreuz berührt den Hals an seiner Ecke, nicht in der Mitte)
    let fern = if t.hals_oben { t.koepfe.first() } else { t.koepfe.last() };
    let ecke = if fern.is_some_and(|k| trommel::form_auf(k.ton.trommel, t.linien) != Form::Normal || t.artikel & (KREUZKOPF | FLAGEOLETT) != 0) { if t.hals_oben { -0.45 } else { 0.45 } } else { 0.0 };
    a.linie(hx, t.y_fern() + ecke, hx, ende, HALS);
    if t.gruppe.is_none() && t.balken() > 0 {
        faehnchen_k(a, hx, ende, t.hals_oben, t.balken(), gr);
    }
}

/// Die Vorschlagsnoten (oder Nachschläge) eines Teils, klein ab x: Hälse nach
/// oben, mehrere Achtel und kürzere unter einem Balken, eine einzelne mit
/// Fähnchen; ein durchgestrichener Vorschlag bekommt den Strich am ersten Hals.
fn vorschlaege_zeichnen(a: &mut Ausgabe, t: &Teil, nach: bool, mut x: f64) {
    let vorschlaege: Vec<&TVorschlag> = t.vorschlaege.iter().filter(|g| g.nach == nach).collect();
    let n = vorschlaege.len();
    if n == 0 { return; }
    let hals = HALS * 0.8;
    let mut xs = Vec::new();
    for g in &vorschlaege {
        x += g.vz_breite();
        xs.push(x);
        x += g.kopf().b() * VK + 0.45;
    }
    let p_oben = |g: &TVorschlag| g.koepfe.last().unwrap().p;
    let p_unten = |g: &TVorschlag| g.koepfe.first().unwrap().p;
    let balken = n > 1 && vorschlaege.iter().all(|g| g.balken() >= 1);
    let oben_gemeinsam = vorschlaege.iter().map(|g| y_von(p_oben(g)) - 2.5).fold(f64::MAX, f64::min);
    let mut hx_erster = 0.0;
    let mut top_erster = 0.0;
    for (i, g) in vorschlaege.iter().enumerate() {
        let kopf = g.kopf();
        let kb = kopf.b() * VK;
        let xg = xs[i];
        // Hilfslinien
        let mut q = 3 - t.linien;
        while q >= p_unten(g) { a.linie(xg - 0.25, y_von(q), xg + kb + 0.25, y_von(q), HILFSLINIE * 0.8); q -= 2; }
        let mut q = 5 + t.linien;
        while q <= p_oben(g) { a.linie(xg - 0.25, y_von(q), xg + kb + 0.25, y_von(q), HILFSLINIE * 0.8); q += 2; }
        for k in &g.koepfe {
            let y = y_von(k.p);
            let z = kopf_form(kopf, k.ton.trommel, t.linien);
            a.glyphe_k(z, xg, y, z.mitte(), VK);
            vorzeichen_zeichnen(a, k, xg - 0.1, y, VK);
        }
        if g.wert >= GANZE { continue; }
        let hx = xg + kb - hals / 2.0;
        let top = if balken { oben_gemeinsam } else { y_von(p_oben(g)) - 2.5 };
        a.linie(hx, y_von(p_unten(g)), hx, top, hals);
        if !balken && g.balken() > 0 { faehnchen_k(a, hx, top, true, g.balken(), VK); }
        if i == 0 { hx_erster = hx; top_erster = top; }
    }
    if balken {
        let stufen = vorschlaege.iter().map(|g| g.balken()).min().unwrap();
        let x0 = xs[0] + vorschlaege[0].kopf().b() * VK - hals;
        let x1 = xs[n - 1] + vorschlaege[n - 1].kopf().b() * VK;
        for st in 0..stufen {
            let y = oben_gemeinsam + st as f64 * BALKEN_ABSTAND * VK;
            a.viereck((x0, y), (x1, y), (x1, y + BALKEN * VK), (x0, y + BALKEN * VK));
        }
    }
    if vorschlaege[0].schraeg {
        a.linie(hx_erster - 0.5, top_erster + 1.4, hx_erster + 0.6, top_erster + 0.5, hals);
    }
}

/// Eine Balkengruppe über zwei Systeme in der Zeile (`lagen`: die Oberkante
/// jedes Systems): der Balken waagerecht in der Mitte zwischen den Köpfen
/// oben und unten, die Hälse bis zu ihm.
fn kreuz_balken(a: &mut Ausgabe, teile: &[Teil], g: &[usize], lagen: &[f64]) -> Vec<f64> {
    let y = |t: &Teil, p: i32| lagen[t.system] + y_von(p);
    let oben = g.iter().filter(|&&i| !teile[i].hals_oben).map(|&i| y(&teile[i], teile[i].p_unten()) + 0.5).fold(f64::MIN, f64::max);
    let unten = g.iter().filter(|&&i| teile[i].hals_oben).map(|&i| y(&teile[i], teile[i].p_oben()) - 0.5).fold(f64::MAX, f64::min);
    let stufen = g.iter().map(|&i| teile[i].balken()).max().unwrap();
    let dicke = BALKEN + (stufen - 1) as f64 * BALKEN_ABSTAND;
    let c = (oben + unten) / 2.0 - dicke / 2.0;
    let mut enden = Vec::new();
    for &i in g {
        let t = &teile[i];
        let fern = if t.hals_oben { y(t, t.p_unten()) } else { y(t, t.p_oben()) };
        let ende = if t.hals_oben { c } else { c + dicke };
        a.linie(t.hals_x(), fern, t.hals_x(), ende, HALS);
        enden.push(ende);
    }
    balken_zeichnen(a, teile, g, (teile[g[0]].hals_x(), c, 0.0), 1.0);
    enden
}

/// Die Balken einer Gruppe: die erste Lage auf der Linie `c + k (x - x0)`,
/// weitere zur Seite `s` hin (+1 nach unten).
fn balken_zeichnen(a: &mut Ausgabe, teile: &[Teil], g: &[usize], (x0, c, k): (f64, f64, f64), s: f64) {
    let bei = |x: f64| c + k * (x - x0);
    let band = |a: &mut Ausgabe, xa: f64, xb: f64, stufe: i32| {
        let o1 = s * (stufe - 1) as f64 * BALKEN_ABSTAND;
        let o2 = o1 + s * BALKEN;
        a.viereck((xa, bei(xa) + o1), (xb, bei(xb) + o1), (xb, bei(xb) + o2), (xa, bei(xa) + o2));
    };
    let xs: Vec<f64> = g.iter().map(|&i| teile[i].hals_x()).collect();
    let stufen: Vec<i32> = g.iter().map(|&i| teile[i].balken()).collect();
    let n = g.len();
    for stufe in 1..=*stufen.iter().max().unwrap() {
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

    #[test]
    fn liedtext_unter_den_koepfen() {
        let st = stueck("lyrics=\"Kurz Lang-ge-zo-gen-heit Ah _ _\" c4/8 d e f g/4 a | b4/4 c5 d5/2 |");
        let s = setzen(&st, 80.0);
        let silben: Vec<[f64; 5]> = s.glyphen.iter().filter(|g| g[4] == 5.0).copied().collect();
        let texte: Vec<&str> = silben.iter().map(|g| s.woerter[g[0] as usize].as_str()).collect();
        assert_eq!(texte, vec!["Kurz", "Lang", "ge", "zo", "gen", "heit", "Ah"]);
        // mittig unter den Koepfen (Kopf von x bis x + Breite), alle auf einer Grundlinie unter dem System
        let koepfe: Vec<f64> = s.treffer.iter().map(|t| (t.1[0] + t.1[2]) / 2.0).collect();
        for (i, g) in silben.iter().enumerate() {
            assert!((g[1] - koepfe[i]).abs() < 0.3, "Silbe {} bei {} statt {}", texte[i], g[1], koepfe[i]);
            assert_eq!(g[2], silben[0][2]);
            assert!(g[2] > 6.0);
        }
        // die Silben stossen nicht aneinander
        for w in silben.windows(2) {
            let breite = |g: &[f64; 5]| silben_breite(&s.woerter[g[0] as usize]);
            assert!(w[1][1] - w[0][1] >= (breite(&w[0]) + breite(&w[1])) / 2.0, "{:?}", w);
        }
        // vier Trennstriche (Lang-ge-zo-gen-heit) und eine Linie unter dem Melisma bis zur ganzen Note
        let y = silben[0][2];
        let striche = s.linien.iter().filter(|l| (l[1] - (y - 0.4)).abs() < 1e-9).count();
        assert_eq!(striche, 4);
        let melisma: Vec<&[f64; 5]> = s.linien.iter().filter(|l| (l[1] - (y + 0.1)).abs() < 1e-9).collect();
        assert_eq!(melisma.len(), 1);
        assert!(melisma[0][2] > koepfe[7]);
        // ohne Text ist der Takt schmaler
        let ohne = setzen(&stueck("c4/8 d e f g/4 a | b4/4 c5 d5/2 |"), 80.0);
        let x_takt2 = |s: &Satz| s.treffer[6].1[0];
        assert!(x_takt2(&s) > x_takt2(&ohne) + 2.0);
    }

    /// Die y der obersten Linie je Zeile (ein System: je fünf Linien).
    fn zeilen_oben(s: &Satz, _breite: f64) -> Vec<f64> {
        let mut y: Vec<f64> = s.linien.iter().filter(|l| l[1] == l[3] && l[2] - l[0] > 8.0).map(|l| l[1]).collect();
        y.sort_by(|a, b| a.partial_cmp(b).unwrap());
        y.dedup_by(|a, b| (*a - *b).abs() < 5.0);
        y
    }

    #[test]
    fn seiten_ohne_zeile_ueber_die_grenze() {
        let text = "title=\"Lang\" ".to_string() + &"c4/4 d e f | g a b c5 | ".repeat(12);
        let st = stueck(&text);
        let eine = setzen(&st, 40.0);
        assert_eq!(eine.seiten, 1);
        let z = zeilen_oben(&eine, 40.0).len();
        assert!(z >= 6, "{} Zeilen", z);
        let seite = 40.0;
        let s = setzen_seiten(&st, 40.0, seite);
        assert!(s.seiten >= 2);
        assert_eq!(zeilen_oben(&s, 40.0).len(), z);
        // jede Zeile ganz auf einer Seite: kein Strich und keine Zeile aus
        // fünf Linien über die Grenze
        let seite_von = |y: f64| (y / seite).floor() as i64;
        let oben = zeilen_oben(&s, 40.0);
        for l in &s.linien { assert_eq!(seite_von(l[1]), seite_von(l[3]), "Linie {:?}", l); }
        for &o in &oben { assert_eq!(seite_von(o), seite_von(o + 4.0)); }
        // die letzte Seite ist die der letzten Zeile
        assert_eq!(seite_von(*oben.last().unwrap()) + 1, s.seiten as i64);
        // ohne Seitenhoehe dieselben Zeilen dichter
        assert!(s.hoehe > eine.hoehe);
    }

    #[test]
    fn volle_seiten_bis_unten() {
        let st = stueck(&"c4/4 d e f | g a b c5 | ".repeat(12));
        let (seite, n) = (44.0, 40.0);
        let s = setzen_seiten(&st, n, seite);
        let oben = zeilen_oben(&s, n);
        let auf = |p: usize| -> Vec<f64> { oben.iter().copied().filter(|y| (y / seite) as usize == p).map(|y| y - seite * p as f64).collect() };
        assert!(s.seiten >= 3 && auf(0).len() >= 3, "{:?}", oben);
        // alle Abstände gleich, die letzte Zeile reicht bis unten
        let abstand = |p: usize| -> Vec<f64> { auf(p).windows(2).map(|w| w[1] - w[0]).collect() };
        let unten = |p: usize| s.linien.iter().map(|l| l[1].max(l[3])).filter(|y| (y / seite) as usize == p).fold(0.0, f64::max) - seite * p as f64;
        assert!(unten(0) > seite - 2.5 && unten(0) <= seite, "{}", unten(0));
        assert!((abstand(0)[0] - abstand(0)[1]).abs() < 1.5);
        // die letzte Seite bleibt, wie sie ist -- ebenso eine fast leere
        assert!(unten(s.seiten - 1) < seite - 5.0);
        let wenig = setzen_seiten(&stueck("c4/1 | break d/1 | pagebreak e/1 |"), n, 60.0);
        let endlos = setzen(&stueck("c4/1 | break d/1 | pagebreak e/1 |"), n);
        assert_eq!(zeilen_oben(&wenig, n)[..2], zeilen_oben(&endlos, n)[..2]);
    }

    #[test]
    fn takte_je_zeile() {
        let zeilen = |t: &str, b: f64| -> Vec<usize> {
            let s = setzen(&stueck(t), b);
            let oben = zeilen_oben(&s, b);
            let mut n = vec![0; oben.len()];
            // Takte je Zeile an den Spalten gezählt, mit denen einer beginnt
            for c in &s.spalten { if c[0] % 4.0 == 0.0 { n[oben.iter().rposition(|&o| o <= c[4] + 3.0).unwrap_or(0)] += 1; } }
            n
        };
        let t = "c4/4 d e f | ".repeat(10);
        assert_eq!(zeilen(&format!("bars=4 {}", t), 300.0), [4, 4, 2]);
        assert_eq!(zeilen(&t, 300.0), [10]);
        // passen sie nicht, werden es weniger; von Hand geht immer
        assert!(zeilen(&format!("bars=8 {}", t), 40.0)[0] < 8);
        assert_eq!(zeilen("bars=4 c4/1 | d | break e | f | g | a | b |", 300.0), [2, 4, 1]);
        // sie stehen dafür enger
        let eng = |b: &str| zeilen(&format!("{}{}", b, t), 62.0)[0];
        assert!(eng("bars=8 ") > eng(""), "{} {}", eng("bars=8 "), eng(""));
        // der Auftakt zählt nicht mit
        let s = setzen(&stueck("bars=2 partial=1/4 c4/4 | d/1 | e | f | g |"), 300.0);
        assert_eq!(zeilen_oben(&s, 300.0).len(), 2);
        let st = stueck("bars=3 c4/1 |");
        assert!(st.text().contains(" bars=3") && !stueck("bars=3 bars=auto c4/1 |").text().contains("bars"));
        assert!(crate::modell::Stueck::neu().lesen("bars=0 c4/1").unwrap_err().contains("1 bis 32"));
    }

    #[test]
    fn pausen_auf_den_zaehlzeiten() {
        let p = |von: i64, d: i64, art| pause_zerlegen(von * GANZE / 16, d * GANZE / 16, art).iter()
            .map(|(w, p, _)| format!("{}{}", GANZE / w, ".".repeat(*p as usize))).collect::<Vec<_>>().join(" ");
        assert_eq!(p(0, 15, (4, 4)), "2 4 8 16");
        assert_eq!(p(1, 15, (4, 4)), "16 8 4 2");
        assert_eq!(p(2, 5, (4, 4)), "8 8 16");
        // was ein Wert ist, bleibt einer
        assert_eq!((p(4, 12, (4, 4)).as_str(), p(0, 12, (3, 4)).as_str()), ("2.", "2."));
        assert_eq!(p(2, 10, (6, 8)), "8 8 4.");
        assert_eq!(p(0, 9, (6, 8)), "4. 8 16");
        // im Satz: vier Pausen, nicht eine doppelt punktierte
        let teile = |t: &str| teile_einer_stimme(&{ let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }, 0, GANZE).len();
        assert_eq!((teile("r/2.. r/16 c/16 |"), teile("r/2. c/4 |")), (5, 2));
    }

    #[test]
    fn namen_der_noten() {
        let namen = |t: &str| -> String {
            let s = setzen(&stueck(t), 100.0);
            s.glyphen.iter().filter(|g| g[4] == 5.0).map(|g| s.woerter[g[0] as usize].clone()).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(namen("names=on c4/4 f# bb~ bb | r/1 | <c4 e g>/1 |"), "C F# Bb G E C");
        assert_eq!(namen("names=german cb4/4 eb ab bb | f#/4 b g## ebb |"), "Ces Es As B Fis H Gisis Eses");
        assert_eq!(namen("names=solfege c4/4 g a b |"), "Do Sol La Si");
        assert_eq!(namen("names=off c4/1"), "");
        assert_eq!(namen("names=on clef=percussion bd/1"), "");
        // zwei Stimmen: ein Name je Ton, unter dem System, gehört zur Note
        assert_eq!(namen("names=on e5/1 | voice=2 c4/1 |"), "E C");
        assert_eq!(namen("names=on e5/1 | voice=2 e5/1 |"), "E");
        let s = setzen(&stueck("names=on c3/4 d5 e f | below=\"x\" r/1"), 100.0);
        let y: Vec<f64> = s.glyphen.iter().filter(|g| g[4] == 5.0).map(|g| g[2]).collect();
        assert!(y.iter().all(|&q| q == y[0] && q > s.systeme[0][2] + 8.0), "{:?}", y);
        let wem: Vec<i64> = s.glyphen.iter().zip(&s.von[0]).filter(|g| g.0[4] == 5.0).map(|g| *g.1).collect();
        assert_eq!(wem, [0, 1, 2, 3]);
        // lange Namen brauchen Platz
        let breit = |t: &str| setzen(&stueck(t), 300.0).spalten.last().unwrap()[3];
        assert!(breit("names=solfege g4/32 g g g g g g g") > breit("g4/32 g g g g g g g") + 4.0);
        assert!(stueck("names=german c4").text().contains(" names=german") && Stueck::neu().lesen("names=x c4").unwrap_err().contains("solfege"));
    }

    #[test]
    fn strophen_unter_dem_lied() {
        let t = "c4/1 | text=\"2. Der Mond\" text=\"ist rund\" text=\"\" text=\"3. Die Nacht\" text=\"ist still\" text=\"\" text=\"4. Ende\"";
        let st = stueck(t);
        assert_eq!(stueck(&st.text()).angaben, st.angaben);
        assert_eq!(st.angaben[5].lines().count(), 7);
        let zeilen = |b: f64, seite: f64| -> Vec<(String, f64, f64)> {
            let s = setzen_seiten(&st, b, seite);
            assert!(s.hoehe >= s.glyphen.iter().filter(|g| g[4] == 6.0).map(|g| g[2]).fold(0.0, f64::max));
            s.glyphen.iter().filter(|g| g[4] == 6.0).map(|g| (s.woerter[g[0] as usize].clone(), g[1], g[2])).collect()
        };
        // zwei nebeneinander, die vierte darunter; schmal alle untereinander
        let z = zeilen(60.0, 0.0);
        assert_eq!(z.len(), 5);
        assert!(z[0].2 == z[2].2 && z[2].1 > z[0].1 + 10.0 && z[4].1 == z[0].1 && z[4].2 > z[1].2 + 2.0, "{:?}", z);
        assert!(z[0].2 > setzen(&stueck("c4/1 |"), 60.0).hoehe);
        let z = zeilen(22.0, 0.0);
        assert!(z.windows(2).all(|w| w[0].2 < w[1].2 && w[0].1 == w[1].1), "{:?}", z);
        // eine Strophe steht ganz auf einer Seite
        for h in 12..24 {
            let z = zeilen(22.0, h as f64);
            let s: Vec<usize> = z.iter().map(|z| (z.2 / h as f64) as usize).collect();
            assert!(s[0] == s[1] && s[2] == s[3], "{} {:?}", h, z);
        }
    }

    #[test]
    fn umbruch_von_hand() {
        let st = stueck("c4/4 d e f | g a b c5 | c5 b4 a g break | f e d c | c d e f pagebreak | g a b c5 |");
        let s = setzen(&st, 200.0);
        // breit genug fuer alles, aber zwei Umbrueche: drei Zeilen
        assert_eq!(zeilen_oben(&s, 200.0).len(), 3);
        assert_eq!(s.seiten, 1);
        let p = setzen_seiten(&st, 200.0, 100.0);
        let oben = zeilen_oben(&p, 200.0);
        assert_eq!(p.seiten, 2);
        assert!(oben[1] < 100.0 && oben[2] >= 100.0, "{:?}", oben);
    }

    #[test]
    fn fusszeile_und_seitenzahlen() {
        let wort = |s: &Satz| -> Vec<(String, f64, f64)> { s.glyphen.iter().filter(|g| g[4] == 3.0).map(|g| (s.woerter[g[0] as usize].clone(), g[1], g[2])).collect() };
        let noten = "c4/4 d e f | g a b c5 | d e f g | a g f e |".repeat(8);
        let ohne = setzen_seiten(&stueck(&noten), 40.0, 48.0);
        assert!(wort(&ohne).is_empty());
        let mit = setzen_seiten(&stueck(&format!("pages=on copyright=\"frei\" {}", noten)), 40.0, 48.0);
        let w = wort(&mit);
        let namen: Vec<&str> = w.iter().map(|w| w.0.as_str()).collect();
        assert_eq!(namen[..3], ["frei", "2", "3"]);
        assert_eq!(namen.len(), mit.seiten);
        for (p, (_, x, y)) in w.iter().enumerate() {
            assert!((x - 20.0).abs() < 0.01 && *y < 48.0 * (p + 1) as f64 && *y > 48.0 * (p + 1) as f64 - 1.0, "{:?}", w);
            // über ihr steht nichts mehr in ihrer Höhe
            let rand = 48.0 * (p + 1) as f64 - FUSS;
            assert!(!mit.linien.iter().any(|l| l[3] > rand && l[1] < rand + FUSS), "Seite {}", p);
        }
        assert!(mit.seiten >= ohne.seiten);
        assert_eq!(mit.linien[0], ohne.linien[0]);
        // auf einer endlosen Seite darunter, ohne Seitenzahlen
        let z = setzen(&stueck(&format!("pages=on copyright=\"frei\" {}", noten)), 40.0);
        let w = wort(&z);
        assert_eq!(w.len(), 1);
        assert!(z.linien.iter().all(|l| l[3] + 1.0 < w[0].2) && w[0].2 < z.hoehe);
        assert_eq!(stueck("pages=on c4/1 |").text(), "time=4/4 key=C clef=treble tempo=120 pages=on\nc4/1 |\n");
    }

    #[test]
    fn titel_ueber_dem_stueck() {
        let ohne = setzen(&stueck("c4/1"), 40.0);
        let mit = setzen(&stueck("title=\"Lied\" subtitle=\"fuer zwei\" composer=\"K. Ponist\" lyricist=\"D. Ichter\" c4/1"), 40.0);
        let wort = |s: &Satz, t: &str| -> [f64; 5] {
            let i = s.woerter.iter().position(|w| w == t).unwrap();
            *s.glyphen.iter().find(|g| g[4] >= 2.0 && g[0] as usize == i).unwrap()
        };
        // mittig, mittig, rechts, links -- untereinander
        let (l, u, k, d) = (wort(&mit, "Lied"), wort(&mit, "fuer zwei"), wort(&mit, "K. Ponist"), wort(&mit, "D. Ichter"));
        assert_eq!((l[1], l[4]), (20.0, 3.0));
        assert_eq!((u[1], u[4]), (20.0, 3.0));
        assert_eq!((k[1], k[4]), (40.0, 2.0));
        assert_eq!((d[1], d[4]), (0.0, 4.0));
        assert!(l[2] < u[2] && u[2] < k[2] && k[2] == d[2]);
        // die erste Zeile rueckt darunter
        let oberste = |s: &Satz| s.linien.iter().map(|l| l[1]).fold(f64::MAX, f64::min);
        assert!(oberste(&mit) > k[2] + 1.5);
        assert!((mit.hoehe - ohne.hoehe - (oberste(&mit) - oberste(&ohne))).abs() < 1e-9);
    }

    fn gesetzt(t: &str) -> Vec<Teil> {
        let s = stueck(t);
        let mut v = teile(&s);
        vorzeichen(&s, &mut v);
        mehrstimmig(&mut v);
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
    fn vorzeichen_zur_vorsicht() {
        let s = stueck("key=G f#5/4 f#5! f5? <a4 f#5?> | {grace f#5?/8 } g#4?/1~ | g#/1 |");
        assert_eq!(s.text(), "time=4/4 key=G clef=treble tempo=120\nf#5/4 f#5!/4 f5?/4 <a4 f#5?>/4 | {grace f#5?/8 } g#4?/1~ | g#4/1 |\n");
        assert_eq!(stueck(&s.text()).text(), s.text());
        let mut t = teile(&s);
        vorzeichen(&s, &mut t);
        let v: Vec<Option<i32>> = t.iter().map(|t| t.koepfe.last().and_then(|k| k.vorzeichen)).collect();
        assert_eq!(v, [None, Some(1), Some(0), Some(1), Some(1), None]);
        assert_eq!(t[4].vorschlaege[0].koepfe[0].vorzeichen, Some(1));
        // In Klammern ist es breiter und hat zwei Striche mehr.
        let z = |t: &str| { let z = setzen(&stueck(t), 60.0); (z.glyphen.len(), z.dreiecke.len()) };
        let (ohne, mit) = (z("c5/4 f#5! g g"), z("c5/4 f#5? g g"));
        assert_eq!(ohne.0, mit.0);
        assert!(mit.1 > ohne.1 + 40);
        assert!(t[3].koepfe[1].vz_breite() > t[1].koepfe[0].vz_breite() + 0.9);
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
    fn gruppen_ineinander() {
        let balken = |t: &str| { let s = stueck(t); let mut t = teile(&s); balken_gruppen(&s, &mut t).iter().map(|g| g.len()).collect::<Vec<_>>() };
        assert_eq!(balken("time=2/4 {5:4 a4/8 b a g f } | {3 c5/4 {3 d/8 e f } g/4 } |"), [5, 3]);
        assert_eq!(balken("time=2/4 {6:4 a4/8 b a g f e } | c/8 d e f |"), [3, 3, 2, 2]);
        // Zwei Klammern, die äußere weiter weg; am Zeilenende geteilt
        let z = |t: &str, b: f64| { let s = setzen(&stueck(t), b); let mut v: Vec<f64> = s.glyphen.iter().filter(|g| g[4] == 1.0 && g[0] == '3' as u32 as f64).map(|g| g[2]).collect(); v.sort_by(f64::total_cmp); v };
        let y = z("time=2/4 {3 c4/4 {3 d/8 e f } g/4 } |", 60.0);
        assert!(y.len() == 2 && y[1] - y[0] > 1.2, "{:?}", y);
        assert_eq!(z("time=2/4 c5/4 {3 d/4 e/8~ | break e/8 f/4 } g/4 |", 60.0).len(), 2);
    }

    #[test]
    fn balken_nach_der_taktart() {
        let g = |takt: &str| -> Vec<usize> {
            let t = gesetzt(&format!("time={} {}", takt, "c5/8 ".repeat(crate::taktart::lesen(takt).unwrap().0 .0 as usize)));
            let mut aus = vec![0; t.iter().filter_map(|t| t.gruppe).max().unwrap() + 1];
            for t in &t { aus[t.gruppe.unwrap()] += 1; }
            aus
        };
        assert_eq!((g("5/8"), g("2+3/8"), g("7/8"), g("8/8")), (vec![3, 2], vec![2, 3], vec![2, 2, 3], vec![3, 3, 2]));
        assert_eq!((g("2+2+2+2/8"), g("6/8")), (vec![2; 4], vec![3, 3]));
    }

    #[test]
    fn haelse_und_balken_von_hand() {
        // ueber den Schlag hinweg, getrennt, ueber eine Triole hinweg
        let text = "c5/16 d c5/8 c5/8-beam d5/8-nobeam c5/4-stemup d5/8-stemdown e5/8 | {3 c5/8 d e } f5/8-beam g5/8 f4/2 | c4/8-stemdown d4/8 e4/4 f4/2 |";
        let st = stueck(text);
        let t = gesetzt(text);
        let g: Vec<Option<usize>> = t.iter().map(|t| t.gruppe).collect();
        assert!(g[0] == g[1] && g[1] == g[2] && g[2] == g[3] && g[3] != g[4], "{:?}", g);
        assert!(g[8] == g[11] && g[11] == g[12] && g[8].is_some(), "{:?}", g);
        assert!(t[5].hals_oben && !t[6].hals_oben && !t[14].hals_oben && !t[15].hals_oben);
        // zwei Achtelpaare einer Takthaelfte, von Hand getrennt
        let paare = gesetzt("c5/8 d e-nobeam f r/2 |");
        assert!(paare[1].gruppe != paare[2].gruppe && paare[2].gruppe == paare[3].gruppe);
        assert_eq!(stueck(&st.text()).text(), st.text());
        let x = crate::musicxml::schreiben(&st);
        assert!(x.contains("<beam number=\"2\">end</beam>") && x.contains("<stem>up</stem>"), "{}", x);
        // (der Hals nach unten am d war ohnehin so)
        assert_eq!(crate::musicxml::lesen(&x, 0).unwrap().text(), st.text().replace("d5/8-stemdown", "d5/8"));
        // eine fremde Datei mit Haelsen und Balken, wie der Satz sie auch setzt, bleibt ohne Zeichen
        let glatt = "c4/8 d e f g/16 a b c5 d5/4 | c5/4. d5/8 e5/2 |";
        let x = crate::musicxml::schreiben(&stueck(glatt));
        assert_eq!(crate::musicxml::lesen(&x, 0).unwrap().text(), stueck(glatt).text());
        let nie = x.replace("<beam number=\"1\">continue</beam>", "<beam number=\"1\">begin</beam>");
        assert!(crate::musicxml::lesen(&nie, 0).unwrap().text().contains("-nobeam"));
        // ganz ohne Balken und Haelse: der Satz entscheidet
        let ohne: String = x.lines().filter(|l| !l.contains("<beam")).map(|l| format!("{}\n", l)).collect();
        assert_eq!(crate::musicxml::lesen(&ohne, 0).unwrap().text(), stueck(glatt).text());
    }

    #[test]
    fn koepfe_und_stichnoten() {
        let text = "c5/4-harm <e4 a4>/4-harm g4/4-x b4/4-slash | c4/8-small d4/8-small f#4/4-small~ f#4/2-small |";
        let st = stueck(text);
        let z = setzen(&st, 80.0);
        assert_eq!((codes(&z, gl::KOPF_RAUTE_HOHL.code), codes(&z, gl::KOPF_KREUZ.code)), (2, 1));
        // der Schraegstrich ist eine Flaeche, kein Zeichen
        let ohne = setzen(&stueck(&text.replace("-slash", "")), 80.0);
        assert_eq!((codes(&z, gl::KOPF_SCHWARZ.code) + 1, z.dreiecke.len()), (codes(&ohne, gl::KOPF_SCHWARZ.code), ohne.dreiecke.len() + 2));
        // ab der Halben hohl: vier schmale Streifen
        assert_eq!(setzen(&stueck("b4/2-slash b4/2"), 80.0).dreiecke.len(), setzen(&stueck("b4/2 b4/2"), 80.0).dreiecke.len() + 8);
        // klein: Koepfe und das Kreuz davor
        let klein = |c: u32| z.glyphen.iter().filter(|g| g[0] as u32 == c && (g[3] - GROESSE * 0.7).abs() < 1e-9).count();
        assert_eq!((klein(gl::KOPF_SCHWARZ.code), klein(gl::KOPF_HOHL.code), klein(gl::KREUZ.code)), (3, 1, 1));
        // gespielt: die Quarte darueber ergibt zwei Oktaven, Strich und Stichnoten schweigen
        assert_eq!(st.ereignisse().iter().map(|e| e[2] as i32).collect::<Vec<_>>(), vec![72, 88, 67]);
        // ein anderer Abstand klingt, wie er dasteht
        assert_eq!(stueck("<e4 bb4>/4-harm").ereignisse().len(), 2);
        assert_eq!(stueck(&st.text()).text(), st.text());
        let x = crate::musicxml::schreiben(&st);
        assert_eq!(crate::musicxml::lesen(&x, 0).unwrap().text(), st.text());
    }

    #[test]
    fn griffbilder_im_satz() {
        let t = "frames=on frame=\"E7 x-7-9-7-9-7\" \"Am7\" c5/4 \"F\" d5 \"E7\" e5 \"N.C.\" f5 |";
        let s = stueck(t);
        let (z, ohne) = (setzen(&s, 80.0), setzen(&stueck(&t.replace("frames=on", "")), 80.0));
        // je Bild 6 Saiten und 5 Buende, dazu Saettel, Barres und die Kreuze
        assert_eq!(z.linien.len() - ohne.linien.len(), 3 * 11 + 2 + 2 + 2 * 2);
        // drei leere Saiten als Ring (24), dort und sonst Punkte (12)
        assert_eq!(z.dreiecke.len() - ohne.dreiecke.len(), 3 * 24 + (2 + 6 + 5) * 12);
        assert!(z.woerter.contains(&"7".to_string()) && z.hoehe > ohne.hoehe + 4.0);
        // die Bilder stehen nebeneinander
        let eng = setzen(&stueck("frames=on \"C\" c5/16 \"D\" d \"E\" e \"F\" f r/4 r/2 |"), 20.0);
        let mut x: Vec<f64> = eng.linien.iter().filter(|l| l[0] == l[2] && (l[3] - l[1] - 4.0 * BUND).abs() < 1e-9 && l[4] < 0.08).map(|l| l[0]).collect();
        x.sort_by(f64::total_cmp);
        assert!(x.len() == 24 && x.chunks(6).collect::<Vec<_>>().windows(2).all(|w| w[1][0] - w[0][5] > 0.5), "{:?}", x);
        assert_eq!(stueck(&s.text()).text(), s.text());
        let m = crate::musicxml::lesen(&crate::musicxml::schreiben(&s), 0).unwrap();
        // (was die Suche selbst faende, steht nicht noch einmal da)
        assert_eq!((m.griffbilder, m.griffe_hand), (true, s.griffe_hand));
        // Ukulele: vier Saiten
        assert_eq!(stueck("frames=on tuning=ukulele \"C\" c").griffbild(0, "C").unwrap().len(), 4);
    }

    #[test]
    fn balken_von_hand_nur_wo_noetig() {
        for t in ["c5/8 d-nobeam e f g/2", "c5/8 d-nobeam e-beam f g/2", "c5/8 d e-nobeam f g-beam a b c6"] {
            let s = stueck(&format!("{} | {} |", t, t));
            assert_eq!(crate::musicxml::lesen(&crate::musicxml::schreiben(&s), 0).unwrap().text(), s.text());
        }
    }

    #[test]
    fn linien_im_satz() {
        // Striche: kurz, waagerecht, in der Dicke der Klammern
        let striche = |t: &str| -> Vec<[f64; 5]> {
            setzen(&stueck(t), 80.0).linien.iter().copied().filter(|l| l[4] == KLAMMER && l[1] == l[3] && l[2] - l[0] < 0.91).collect()
        };
        let l = striche("above=\"rit. ---\" c5/4 d above=end e f |");
        let ganz = striche("above=\"rit. ---\" c5/4 d e f |");
        assert!(!l.is_empty() && l.iter().all(|s| s[1] == l[0][1]) && ganz.len() > l.len() + 2);
        // unter dem System, und in der naechsten Zeile weiter
        let y = |l: &[[f64; 5]]| l.iter().map(|s| (s[1] * 10.0) as i64).collect::<std::collections::BTreeSet<_>>().len();
        for t in ["above=\"rit. ---\" c5/1 | break d | above=end e |", "below=\"dolce ---\" c5/1 | break d | below=end e |", "!cresc. c5/1 | break d | !end e |"] {
            assert_eq!(y(&striche(t)), 2, "{}", t);
        }
        let woerter = |t: &str| setzen(&stueck(t), 80.0).woerter;
        assert_eq!(woerter("!cresc. c5/4 d above=\"rit. ---\" e above=end f | !dim. g/1 |"), ["cresc.", "dim.", "rit."]);
        // die Trillerschlange: so lang wie die Note samt Haltebogen, auch ueber die Zeile
        let ecken = |t: &str| { let z = setzen(&stueck(t), 80.0); z.dreiecke.len() as i64 };
        let (kurz, lang) = (ecken("c5/2-trline c/2 | c/1 |") - ecken("c5/2-tr c/2 | c/1 |"), ecken("c5/2 c/2~-trline | c/1 |") - ecken("c5/2 c/2~-tr | c/1 |"));
        assert!(kurz > 24 && lang as f64 > 1.5 * kurz as f64, "{} {}", kurz, lang);
        let quer = ecken("c5/1~-trline | break c |") - ecken("c5/1~-tr | break c |");
        assert!(quer > ecken("c5/1-trline | break c |") - ecken("c5/1-tr | break c |"), "{}", quer);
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
        assert!(tops.windows(2).all(|w| w[1] - w[0] >= ZEILEN_ABSTAND));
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
    fn ganztaktpause_weicht_noten_in_der_mitte_aus() {
        let pause = |z: &Satz| z.glyphen.iter().filter(|g| g[0] as u32 == gl::PAUSE_1.code).map(|g| g[2]).fold(f64::MIN, f64::max);
        let im_system = |z: &Satz, n: usize| pause(z) - system_lagen(z)[n];
        // Das zweite System hat eine Ganztaktpause, die Noten kommen von oben:
        // tiefe ruecken sie unter das System, hohe nicht weiter als sonst.
        let tief = setzen(&stueck("time=3/4 c5/4 cross=2 e2/4 cross=1 c5/4 | staff=2 clef=bass R |"), 60.0);
        let hoch = setzen(&stueck("time=3/4 c5/4 cross=2 a3/4 cross=1 c5/4 | staff=2 clef=bass R |"), 60.0);
        let frei = setzen(&stueck("time=3/4 c5/4 d5 c5 | staff=2 clef=bass R |"), 60.0);
        assert!((im_system(&hoch, 1) - im_system(&frei, 1) - 1.0).abs() < 1e-9, "{} {}", im_system(&hoch, 1), im_system(&frei, 1));
        // e2 liegt unter der untersten Linie (y = 4.5): die Pause mit ihrer eigenen Linie darunter
        assert!((im_system(&tief, 1) - im_system(&frei, 1) - 5.0).abs() < 1e-9, "{} {}", im_system(&tief, 1), im_system(&frei, 1));
        let eigene = |z: &Satz| z.linien.iter().filter(|l| l[4] == HILFSLINIE && l[1] == system_lagen(z)[1] + 6.0).count();
        assert_eq!((eigene(&tief), eigene(&hoch)), (1, 0));
        // Eine tiefe Note am Rand des Takts stoert nicht.
        let rand = setzen(&stueck("time=3/4 cross=2 e2/4 cross=1 c5/4 c5/4 | staff=2 clef=bass R |"), 60.0);
        assert!((im_system(&rand, 1) - im_system(&hoch, 1)).abs() < 1e-9);
    }

    #[test]
    fn noten_aus_dem_anderen_system_sind_die_andere_stimme() {
        // Von oben gekommen: Hals nach oben, die eigene Stimme nach unten --
        // und umgekehrt.
        let t = gesetzt("time=2/4 cross=2 g3/4 cross=1 c5/4 | staff=2 clef=bass c3/4 d3 |");
        let haelse = |t: &[Teil], sys: usize| t.iter().filter(|t| t.system == sys).map(|t| (t.stimme, t.hals_oben)).collect::<Vec<_>>();
        assert_eq!(haelse(&t, 1), vec![(0, true), (4, false), (4, false)]);
        let t = gesetzt("time=2/4 g5/4 a5 | staff=2 clef=bass cross=1 c4/4 cross=2 d3 |");
        assert_eq!(haelse(&t, 0), vec![(0, true), (4, false), (0, true)]);
        // Auch eine Viertelpause der eigenen Stimme weicht nach unten.
        let z = setzen(&stueck("time=2/4 cross=2 c3/4 cross=1 c5/4 | staff=2 clef=bass r/4 d3/4 |"), 60.0);
        let y = z.glyphen.iter().find(|g| g[0] as u32 == gl::PAUSE_4.code).unwrap()[2];
        let frei = setzen(&stueck("time=2/4 c5/4 c5/4 | staff=2 clef=bass r/4 d3/4 |"), 60.0);
        let y0 = frei.glyphen.iter().find(|g| g[0] as u32 == gl::PAUSE_4.code).unwrap()[2];
        assert!(y - system_lagen(&z)[1] >= y0 - system_lagen(&frei)[1] + 2.0 - 1e-9);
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

    /// Die Glyphen eines Codes: (x, y der Mitte).
    fn lagen(z: &Satz, g: crate::glyphen::Glyphe) -> Vec<(f64, f64)> {
        z.glyphen.iter().filter(|q| q[0] as u32 == g.code && q[4] == 0.0)
            .map(|q| (q[1], q[2] + (OBERLAENGE - g.mitte()) / S)).collect()
    }

    #[test]
    fn artikulation_im_satz() {
        let z = setzen(&stueck("c4/4-. d5-> e4-fermata r-fermata"), 60.0);
        let st = lagen(&z, gl::STACCATO);
        let ak = lagen(&z, gl::AKZENT);
        assert_eq!((st.len(), ak.len(), lagen(&z, gl::FERMATE_OBEN).len()), (1, 1, 2));
        let oben = z.linien.iter().filter(|l| l[4] == LINIE).map(|l| l[1]).fold(f64::MAX, f64::min);
        // c4 (Hals oben): Staccato darunter, unter der Hilfslinie (y = 5 + oben)
        assert!(st[0].1 - oben > 5.0, "{:?}", st);
        // d5 (Hals unten): Akzent darüber, ausserhalb des Systems
        assert!(ak[0].1 < oben, "{:?}", ak);
        // Staccato im System: in einem Zwischenraum, nicht auf einer Linie
        let z = setzen(&stueck("b4/4-. g4-."), 60.0);
        let oben = z.linien.iter().filter(|l| l[4] == LINIE).map(|l| l[1]).fold(f64::MAX, f64::min);
        for (_, y) in lagen(&z, gl::STACCATO) {
            let r = y - oben;
            assert!(((r - r.floor()) - 0.5).abs() < 1e-6 || r < -0.1 || r > 4.1, "{}", r);
        }
    }

    #[test]
    fn legatobogen_im_satz() {
        // Vier Viertel mit Hals oben: ein Bogen darunter, 16 Vierecke.
        let z = setzen(&stueck("c4/4( d e f)"), 60.0);
        assert_eq!(z.dreiecke.len(), 32);
        let oben = z.linien.iter().filter(|l| l[4] == LINIE).map(|l| l[1]).fold(f64::MAX, f64::min);
        let mitte = z.dreiecke.iter().map(|d| d[1]).sum::<f64>() / z.dreiecke.len() as f64 - oben;
        assert!(mitte > 5.0, "{}", mitte);
        // Hals unten: darüber
        let z = setzen(&stueck("c5/4( d e f)"), 60.0);
        let mitte = z.dreiecke.iter().map(|d| d[1]).sum::<f64>() / z.dreiecke.len() as f64 - oben;
        assert!(mitte < 1.0, "{}", mitte);
        // Ueber den Zeilenumbruch: zwei Haelften.
        let z = setzen(&stueck("c4/1( | d/1)"), 12.0);
        assert_eq!(z.dreiecke.len(), 64);
        // Die Noten dazwischen bleiben frei: der Bogen ueber e5 liegt hoeher
        // als einer ueber g4 g4.
        let hoch = |t: &str| { let z = setzen(&stueck(t), 60.0); z.dreiecke.iter().map(|d| d[1].min(d[3]).min(d[5])).fold(f64::MAX, f64::min) };
        assert!(hoch("time=3/4 c5/4( g5 c5)") < hoch("time=3/4 c5/4( c5 c5)") - 0.5);
    }

    #[test]
    fn verschachtelte_boegen_im_satz() {
        // Hals unten: Boegen oben; der aeussere steht hoeher als der innere.
        let z = setzen(&stueck("time=3/4 c5/4(( d) e)"), 60.0);
        assert_eq!(z.dreiecke.len(), 64);
        let (innen, aussen) = z.dreiecke.split_at(32);
        let top = |d: &[[f64; 6]]| d.iter().map(|d| d[1].min(d[3]).min(d[5])).fold(f64::MAX, f64::min);
        let links = |d: &[[f64; 6]]| d.iter().map(|d| d[0].min(d[2]).min(d[4])).fold(f64::MAX, f64::min);
        let rechts = |d: &[[f64; 6]]| d.iter().map(|d| d[0].max(d[2]).max(d[4])).fold(f64::MIN, f64::max);
        // welche Haelfte welcher Bogen ist, sagt die Breite
        let (innen, aussen) = if rechts(innen) - links(innen) < rechts(aussen) - links(aussen) { (innen, aussen) } else { (aussen, innen) };
        assert!(top(aussen) < top(innen) - 0.5, "{} {}", top(aussen), top(innen));
        // beide beginnen an derselben Note: der aeussere Anfang liegt hoeher
        let anfang = |d: &[[f64; 6]]| { let x = links(d); d.iter().flat_map(|d| [(d[0], d[1]), (d[2], d[3]), (d[4], d[5])]).filter(|p| (p.0 - x).abs() < 1e-9).map(|p| p.1).fold(f64::MAX, f64::min) };
        assert!(anfang(aussen) < anfang(innen) - 0.5);
        // ein Bogen, der weitergeht, und einer, der danach beginnt: zwei Boegen, nicht drei
        assert_eq!(setzen(&stueck("time=3/4 c5/4( d)( e)"), 60.0).dreiecke.len(), 64);
    }

    #[test]
    fn segno_coda_und_spruenge_im_satz() {
        let z = setzen(&stueck("time=1/4 c4/4 | segno d | e tocoda | f ds | coda g |"), 80.0);
        assert_eq!(codes(&z, gl::SEGNO.code), 1);
        assert_eq!(codes(&z, gl::CODA.code), 2); // Zur Coda + Coda
        assert_eq!(z.woerter, vec!["To Coda", "D.S. al Coda"]);
        let w: Vec<&[f64; 5]> = z.glyphen.iter().filter(|g| g[4] == 2.0).collect();
        assert_eq!(w.iter().map(|g| (g[0], g[3])).collect::<Vec<_>>(), vec![(0.0, WORT), (1.0, WORT)]);
        // ueber dem System, rechtsbuendig vor dem Taktstrich ihres Takts
        let striche: Vec<f64> = z.linien.iter().filter(|l| l[4] == TAKTSTRICH && l[0] == l[2]).map(|l| l[0]).collect();
        let oben = z.linien.iter().filter(|l| l[4] == LINIE).map(|l| l[1]).fold(f64::MAX, f64::min);
        for (g, platz) in w.iter().zip([0.7 + gl::CODA.b(), 0.0]) {
            assert!(g[2] < oben - 0.5, "{:?}", g);
            assert!(striche.iter().any(|&x| (-0.2..0.6).contains(&(x - platz - g[1]))), "{:?} {:?}", g, striche);
        }
        // das Segno ueber dem Anfang des zweiten Takts
        let segno = z.glyphen.iter().find(|g| g[0] as u32 == gl::SEGNO.code).unwrap();
        assert!(segno[1] > striche[0] && segno[1] < striche[1], "{:?} {:?}", segno, striche);
        // D.C. al Fine; ueber einer Klammer hoeher als ohne
        let z = setzen(&stueck("time=1/4 c4/4 | d fine | e | f dc |"), 80.0);
        assert_eq!(z.woerter, vec!["Fine", "D.C. al Fine"]);
        let y = |t: &str| {
            let z = setzen(&stueck(t), 80.0);
            let oben = z.linien.iter().filter(|l| l[4] == LINIE).map(|l| l[1]).fold(f64::MAX, f64::min);
            z.glyphen.iter().find(|g| g[4] == 2.0).unwrap()[2] - oben
        };
        assert!(y("time=1/4 |: c4/4 | [1 d :| [2 e dc |") < y("time=1/4 |: c4/4 | d :| e dc |") - 0.5);
        // Woerter mehrerer Zeilen zaehlen durch
        let z = setzen(&stueck("time=1/4 c4/4 | d fine | e | f | g | a dc |"), 14.0);
        assert_eq!(z.woerter.len(), 2);
        assert_eq!(z.glyphen.iter().filter(|g| g[4] == 2.0).map(|g| g[0]).collect::<Vec<_>>(), vec![0.0, 1.0]);
    }

    #[test]
    fn takt_und_tonartwechsel_im_satz() {
        let z = setzen(&stueck("key=D d4/1 | time=3/4 key=C e4/2. |"), 80.0);
        let text: Vec<char> = z.glyphen.iter().filter(|g| g[4] == 1.0).map(|g| char::from_u32(g[0] as u32).unwrap()).collect();
        assert_eq!(text, vec!['4', '4', '3', '4']);
        assert_eq!(codes(&z, gl::KREUZ.code), 2);       // D-Dur am Anfang
        assert_eq!(codes(&z, gl::AUFLOESUNG.code), 2);  // aufgeloest zu C-Dur
        // Die Taktart steht im zweiten Takt, hinter seinem Taktstrich.
        let x3 = z.glyphen.iter().find(|g| g[4] == 1.0 && g[0] as u32 == '3' as u32).unwrap()[1];
        let striche: Vec<f64> = z.linien.iter().filter(|l| l[4] == TAKTSTRICH && l[0] == l[2]).map(|l| l[0]).collect();
        assert!(striche.iter().any(|&x| x < x3), "{:?} {}", striche, x3);
        // Am Anfang einer neuen Zeile steht die geltende Tonart im Kopf.
        let z = setzen(&stueck("key=D d4/1 | key=Eb e4/1 | f/1"), 14.0);
        assert_eq!(codes(&z, gl::VIOLINSCHLUESSEL.code), 3);
        // angekündigt am Ende der ersten Zeile + Kopf der zweiten und dritten
        assert_eq!(codes(&z, gl::BE.code), 3 + 3 + 3);
    }

    #[test]
    fn wechsel_am_zeilenende_angekuendigt() {
        let z = setzen(&stueck("key=D d4/1 | time=3/4 key=Bb f4/2. |"), 14.0);
        assert_eq!(codes(&z, gl::VIOLINSCHLUESSEL.code), 2);
        let text: Vec<char> = z.glyphen.iter().filter(|g| g[4] == 1.0).map(|g| char::from_u32(g[0] as u32).unwrap()).collect();
        assert_eq!(text, vec!['4', '4', '3', '4', '3', '4']);
        // am Ende der ersten Zeile: Fis und Cis aufgelöst, B und Es; im Kopf der zweiten B und Es
        assert_eq!(codes(&z, gl::AUFLOESUNG.code), 2);
        assert_eq!(codes(&z, gl::BE.code), 2 + 2);
        // hinter dem letzten Taktstrich der ersten Zeile, die Linien laufen bis dahin weiter
        let y_zeile2 = z.glyphen.iter().filter(|g| g[0] as u32 == gl::VIOLINSCHLUESSEL.code).map(|g| g[2]).fold(f64::MIN, f64::max);
        let strich = z.linien.iter().filter(|l| l[4] == TAKTSTRICH && l[0] == l[2] && l[1] < y_zeile2 - 3.0)
            .map(|l| l[0]).fold(f64::MIN, f64::max);
        let aufl: Vec<f64> = z.glyphen.iter().filter(|g| g[0] as u32 == gl::AUFLOESUNG.code).map(|g| g[1]).collect();
        assert!(aufl.iter().all(|&x| x > strich), "{:?} {}", aufl, strich);
        let drei = z.glyphen.iter().find(|g| g[4] == 1.0 && g[0] as u32 == '3' as u32).unwrap()[1];
        assert!(drei > strich);
        let linie = z.linien.iter().filter(|l| l[4] == LINIE && l[1] == l[3] && l[1] < y_zeile2 - 3.0).map(|l| l[2]).fold(f64::MIN, f64::max);
        assert!(linie > drei + 1.0, "{} {}", linie, drei);
        // ohne Wechsel keine Ankündigung: die Linien enden am Schlussstrich
        let z = setzen(&stueck("key=D d4/1 | e4/1 | f/1"), 14.0);
        assert_eq!(codes(&z, gl::KREUZ.code), 2 * 3);
    }

    #[test]
    fn wiederholungen_im_satz() {
        let z = setzen(&stueck("time=1/4 |: c4/4 | [1 d :| [2 e ] |"), 80.0);
        let dick = z.linien.iter().filter(|l| l[4] == SCHLUSSSTRICH).count();
        assert_eq!(dick, 3); // |: , :| , Schluss
        // vier Punkte der Wiederholung zu je 12 Dreiecken (und zwei hinter 1. und 2.)
        // zwei Klammern mit je zwei Haken
        assert_eq!(z.linien.iter().filter(|l| l[4] == VOLTA).count(), 6);
        let text: String = z.glyphen.iter().filter(|g| g[4] == 1.0).map(|g| char::from_u32(g[0] as u32).unwrap()).collect();
        assert_eq!(text, "1412");
        // dazu zwei Punkte hinter den Ziffern
        assert_eq!(z.dreiecke.len(), 6 * 12);
        // Die Klammern liegen ueber dem System.
        let oben = z.linien.iter().filter(|l| l[4] == LINIE).map(|l| l[1]).fold(f64::MAX, f64::min);
        assert!(z.linien.iter().filter(|l| l[4] == VOLTA).all(|l| l[1].max(l[3]) < oben));
        // Ohne Haken: eine Klammer, die bis zum Ende laeuft.
        let z = setzen(&stueck("time=1/4 c4/4 :| [2 e |"), 80.0);
        assert_eq!(z.linien.iter().filter(|l| l[4] == VOLTA).count(), 2);
    }

    #[test]
    fn klammer_ueber_den_akkordsymbolen() {
        let z = setzen(&stueck("time=2/4 \"F#m\" a4/4 \"G\" b |: c5/2 | [1 \"Am\" c5/2 :| [2 \"C\" e5/2 |"), 80.0);
        let worte: Vec<_> = z.glyphen.iter().filter(|g| g[4] == 4.0).collect();
        assert_eq!(worte.len(), 4);
        let haken = z.linien.iter().filter(|l| l[4] == VOLTA).map(|l| l[1].max(l[3])).fold(f64::MIN, f64::max);
        assert!(worte.iter().all(|w| haken < w[2] - 0.75 * AKKORD), "{} {:?}", haken, worte);
        // F#m ist 4.2 breit (DejaVu Serif fett kursiv)
        assert!(worte[1][1] - worte[0][1] > 4.7);
    }

    #[test]
    fn zwei_systeme_mit_klammer() {
        let z = setzen(&stueck("time=2/4 c5/2 | d5/2 | staff=2 clef=bass c3/2 | d3/4 e |"), 60.0);
        assert_eq!(z.linien.iter().filter(|l| l[4] == LINIE).count(), 10);
        assert_eq!(codes(&z, gl::BASSSCHLUESSEL.code), 1);
        assert_eq!(codes(&z, gl::VIOLINSCHLUESSEL.code), 1);
        // die Klammer: zwei Haelften zu 16 Vierecken, links vor den Systemen
        assert_eq!(z.dreiecke.len(), 64);
        let xs = z.dreiecke.iter().flat_map(|d| [d[0], d[2], d[4]]);
        assert!(xs.clone().all(|x| (0.0..KLAMMER_BREITE).contains(&x)), "{:?}", xs.collect::<Vec<_>>());
        let ys: Vec<f64> = z.dreiecke.iter().flat_map(|d| [d[1], d[3], d[5]]).collect();
        let (y0, y1) = (ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max));
        assert!(y1 - y0 >= 4.0 + SYSTEM_ABSTAND - 1e-9, "{} {}", y0, y1);
        // Taktstriche durch beide Systeme
        let striche: Vec<f64> = z.linien.iter().filter(|l| l[4] == TAKTSTRICH && l[0] == l[2]).map(|l| l[3] - l[1]).collect();
        assert!(striche.iter().all(|&h| h >= 4.0 + SYSTEM_ABSTAND - 1e-9), "{:?}", striche);
        // c5 und c3 stehen in einer Spalte
        let mut koepfe: Vec<f64> = z.glyphen.iter().filter(|g| g[0] as u32 == gl::KOPF_HOHL.code).map(|g| g[1]).collect();
        koepfe.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!((koepfe[0] - koepfe[1]).abs() < 1e-9, "{:?}", koepfe);
        // Die zweite Zeile liegt unter beiden Systemen der ersten.
        let z = setzen(&stueck("time=2/4 c5/2 | d5/2 | staff=2 clef=bass c3/2 | d3/2 |"), 14.0);
        let tops: Vec<f64> = z.linien.iter().filter(|l| l[4] == LINIE).step_by(5).map(|l| l[1]).collect();
        assert_eq!(tops.len(), 4);
        assert!(tops[2] > tops[1] + 4.0 + 5.0, "{:?}", tops);
    }

    #[test]
    fn schluesselwechsel_im_satz() {
        let groesse = |z: &Satz, g: Glyphe| z.glyphen.iter().filter(|q| q[0] as u32 == g.code).map(|q| q[3]).collect::<Vec<f64>>();
        // An der Taktgrenze: klein vor dem Taktstrich; c3 im Bass ohne Hilfslinie.
        let z = setzen(&stueck("c4/1 | clef=bass c3/1 |"), 80.0);
        assert_eq!(groesse(&z, gl::BASSSCHLUESSEL), vec![GROESSE * KLEIN]);
        let hilfs = z.linien.iter().filter(|l| l[4] == HILFSLINIE && l[1] == l[3]).count();
        assert_eq!(hilfs, 1); // nur das c4 im Violinschluessel
        let x_schl = z.glyphen.iter().find(|q| q[0] as u32 == gl::BASSSCHLUESSEL.code).unwrap()[1];
        let striche: Vec<f64> = z.linien.iter().filter(|l| l[4] == TAKTSTRICH && l[0] == l[2]).map(|l| l[0]).collect();
        assert!(x_schl < striche[0], "{} {:?}", x_schl, striche);
        let koepfe: Vec<f64> = z.glyphen.iter().filter(|q| q[0] as u32 == gl::KOPF_GANZ.code).map(|q| q[1]).collect();
        assert!(koepfe[0] < x_schl, "{:?} {}", koepfe, x_schl);
        // Ein Takt je Zeile: am Ende der ersten klein, im Kopf der zweiten gross.
        let z = setzen(&stueck("c4/1 | clef=bass c3/1 |"), 14.0);
        let mut g = groesse(&z, gl::BASSSCHLUESSEL);
        g.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(g, vec![GROESSE * KLEIN, GROESSE]);
        assert_eq!(groesse(&z, gl::VIOLINSCHLUESSEL), vec![GROESSE]);
        // Mitten im Takt: zwischen den beiden Noten.
        let z = setzen(&stueck("c4/2 clef=bass c3/2 |"), 80.0);
        let x_schl = z.glyphen.iter().find(|q| q[0] as u32 == gl::BASSSCHLUESSEL.code).unwrap()[1];
        let koepfe: Vec<f64> = z.glyphen.iter().filter(|q| q[0] as u32 == gl::KOPF_HOHL.code).map(|q| q[1]).collect();
        assert!(koepfe[0] < x_schl && x_schl < koepfe[1], "{:?} {}", koepfe, x_schl);
        assert_eq!(z.linien.iter().filter(|l| l[4] == HILFSLINIE && l[1] == l[3]).count(), 1);
    }

    #[test]
    fn nachschlaege_im_satz() {
        // Klein, hinter der Note und vor der nächsten samt ihrem Vorzeichen.
        let z = setzen(&stueck("c5/4 {after d#/16 e } f#/4 g/2~ | g/1 {after a/8 } | c/1 |"), 60.0);
        let koepfe: Vec<[f64; 5]> = z.glyphen.iter().filter(|g| g[4] == 0.0 && [gl::KOPF_SCHWARZ.code, gl::KOPF_HOHL.code, gl::KOPF_GANZ.code].contains(&(g[0] as u32))).copied().collect();
        let klein: Vec<bool> = koepfe.iter().map(|g| g[3] < GROESSE * 0.9).collect();
        assert_eq!(klein, [false, true, true, false, false, false, true, false], "{:?}", koepfe);
        assert!(koepfe[..4].windows(2).all(|w| w[0][1] + 0.5 < w[1][1]), "{:?}", koepfe);
        let kreuze: Vec<f64> = z.glyphen.iter().filter(|g| g[4] == 0.0 && g[0] as u32 == gl::KREUZ.code).map(|g| g[1]).collect();
        assert!(kreuze.len() == 2 && koepfe[2][1] + 0.6 < kreuze[1] && kreuze[0] < koepfe[1][1], "{:?} {:?}", kreuze, koepfe);
        // dicht vor dem Taktstrich, nicht dahinter
        let strich = z.linien.iter().filter(|l| l[0] == l[2] && (l[3] - l[1] - 4.0).abs() < 0.2 && l[0] > koepfe[5][1]).map(|l| l[0]).fold(f64::MAX, f64::min);
        assert!(koepfe[6][1] + 0.7 < strich && strich < koepfe[6][1] + 3.0, "{} {:?}", strich, koepfe[6]);
        // am letzten Teil einer Note über den Taktstrich
        let t = gesetzt("{grace d5/8 } c5/2 {grace d5/8 } d5/1 {after e/8 } c/2");
        assert_eq!(t.iter().map(|t| t.vorschlaege.iter().map(|g| g.nach).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec![false], vec![false], vec![true], vec![]]);
        // Platz braucht er auch, wenn es eng ist
        let eng = |t: &str| setzen(&stueck(t), 20.0).hoehe;
        assert!(eng("c5/4 {after d/16 e f g } c {after d/16 e f g } c {after d/16 e f g } c {after d/16 e f g } | c/4 c c c |") > eng("c5/4 c c c | c/4 c c c |"));
    }

    #[test]
    fn vorschlaege_im_satz() {
        let klein = |z: &Satz| z.glyphen.iter().filter(|q| q[0] as u32 == gl::KOPF_SCHWARZ.code && (q[3] - GROESSE * VK).abs() < 1e-9).count();
        let gross = |z: &Satz| z.glyphen.iter().filter(|q| q[0] as u32 == gl::KOPF_SCHWARZ.code && (q[3] - GROESSE).abs() < 1e-9).count();
        // Zwei Sechzehntel unter einem Balken vor dem f, klein und links davon.
        let z = setzen(&stueck("c5/4 {grace d5/16 e} f5/4 r/2"), 80.0);
        assert_eq!((klein(&z), gross(&z)), (2, 2));
        let mut xs: Vec<f64> = z.glyphen.iter().filter(|q| q[0] as u32 == gl::KOPF_SCHWARZ.code).map(|q| q[1]).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let gross_x: Vec<f64> = z.glyphen.iter().filter(|q| q[0] as u32 == gl::KOPF_SCHWARZ.code && q[3] == GROESSE).map(|q| q[1]).collect();
        assert_eq!(gross_x, vec![xs[0], xs[3]]);
        // der Balken: ein Viereck (2 Dreiecke) je Stufe, zwei Stufen
        assert_eq!(z.dreiecke.len(), 4);
        // Platz: der Abstand c5 -> f5 wird groesser als ohne Vorschlag.
        let ohne = setzen(&stueck("c5/4 f5/4 r/2"), 80.0);
        let x_ohne: Vec<f64> = ohne.glyphen.iter().filter(|q| q[0] as u32 == gl::KOPF_SCHWARZ.code).map(|q| q[1]).collect();
        assert!(xs[3] - xs[0] > x_ohne[1] - x_ohne[0] + 1.5, "{:?} {:?}", xs, x_ohne);
        // Ein einzelner durchgestrichener: Faehnchen und Strich.
        let z = setzen(&stueck("{grace/ d5/8} c5/4 r/4 r/2"), 80.0);
        assert_eq!(klein(&z), 1);
        assert_eq!(z.dreiecke.len(), 12 * 2);
        let schraeg = z.linien.iter().filter(|l| l[0] != l[2] && l[1] != l[3]).count();
        assert_eq!(schraeg, 1);
        // Vorzeichen am Vorschlag zaehlen im Takt: f#-Vorschlag, dann f# ohne Zeichen.
        let z = setzen(&stueck("{grace f#5/16} f#5/4 r/4 r/2"), 80.0);
        let kreuze: Vec<f64> = z.glyphen.iter().filter(|q| q[0] as u32 == gl::KREUZ.code).map(|q| q[3]).collect();
        assert_eq!(kreuze, vec![GROESSE * VK]);
    }

    #[test]
    fn balken_ueber_zwei_systeme() {
        let s = stueck("time=2/4 c5/8 cross=2 c3 e3 cross=1 g4 | c5/2 | staff=2 clef=bass R | c3/2 |");
        let t = gesetzt(&s.text());
        let gruppe: Vec<&Teil> = t.iter().filter(|t| t.stimme == 0 && t.takt == 0).collect();
        assert_eq!(gruppe.iter().map(|t| t.system).collect::<Vec<_>>(), vec![0, 1, 1, 0]);
        // je Schlag eine Gruppe, beide ueber zwei Systeme
        assert!(gruppe.iter().all(|t| t.kreuz));
        assert!(gruppe[0].gruppe == gruppe[1].gruppe && gruppe[2].gruppe == gruppe[3].gruppe && gruppe[0].gruppe != gruppe[2].gruppe);
        assert_eq!(gruppe.iter().map(|t| t.hals_oben).collect::<Vec<_>>(), vec![false, true, true, false]);
        let z = setzen(&s, 60.0);
        let linien: Vec<f64> = z.linien.iter().filter(|l| l[4] == LINIE).step_by(5).map(|l| l[1]).collect();
        let (unten1, oben2) = (linien[0] + 4.0, linien[1]);
        // die Balken (je ein Viereck) liegen zwischen den Systemen
        assert_eq!(z.dreiecke.len(), 4 + 64); // + die geschweifte Klammer
        let balken: Vec<f64> = z.dreiecke.iter().filter(|d| d[0] > KLAMMER_BREITE).flat_map(|d| [d[1], d[3], d[5]]).collect();
        assert!(balken.iter().all(|&y| y > unten1 && y < oben2), "{:?} {} {}", balken, unten1, oben2);
        // vier Haelse, die bis an den Balken reichen
        let ym = balken.iter().sum::<f64>() / balken.len() as f64;
        let haelse = z.linien.iter().filter(|l| l[4] == HALS && l[0] == l[2] && (l[1] - ym).abs().min((l[3] - ym).abs()) < 0.6).count();
        assert_eq!(haelse, 4);
        // c3 steht im Bassschluessel im zweiten System: ohne Hilfslinie
        assert_eq!(z.linien.iter().filter(|l| l[4] == HILFSLINIE && l[1] == l[3]).count(), 0);
    }

    /// Die Oberkanten der Systeme (je fünf Linien eine).
    fn system_lagen(z: &Satz) -> Vec<f64> {
        z.linien.iter().filter(|l| l[4] == LINIE).step_by(5).map(|l| l[1]).collect()
    }

    #[test]
    fn legatobogen_ueber_zwei_systeme() {
        // e5 oben bis c3 unten (Hals nach oben, zum Bogen hin)
        let z = setzen(&stueck("time=2/4 e5/4( cross=2 c3) | g4/2 | staff=2 clef=bass R | R |"), 60.0);
        let lagen = system_lagen(&z);
        assert_eq!(z.dreiecke.len(), 64 + 32);
        let ys: Vec<f64> = z.dreiecke.iter().filter(|d| d[0] > KLAMMER_BREITE).flat_map(|d| [d[1], d[3], d[5]]).collect();
        let (y0, y1) = ys.iter().fold((f64::MAX, f64::MIN), |(a, b), &y| (a.min(y), b.max(y)));
        assert!(y0 < lagen[0] + 1.0, "{} {:?}", y0, lagen);
        assert!(y1 > lagen[1] - 2.0 && y1 < lagen[1] + 1.0, "{} {:?}", y1, lagen);
        // an einem Kreuzbalken endet der Bogen am Hals, der bis zum Balken reicht
        let z = setzen(&stueck("time=2/4 c5/8( cross=2 c3) cross=1 r/4 | g4/2 | staff=2 clef=bass R | R |"), 60.0);
        let lagen = system_lagen(&z);
        let balken = z.dreiecke.iter().filter(|d| d[0] > KLAMMER_BREITE).take(2)
            .flat_map(|d| [d[1], d[3], d[5]]).fold(f64::MAX, f64::min);
        let bogen_unten = z.dreiecke.iter().filter(|d| d[0] > KLAMMER_BREITE).skip(2)
            .flat_map(|d| [d[1], d[3], d[5]]).fold(f64::MIN, f64::max);
        assert!(bogen_unten < balken && bogen_unten > lagen[0] + 4.0, "{} {} {:?}", bogen_unten, balken, lagen);
    }

    #[test]
    fn triole_ueber_zwei_systeme() {
        let z = setzen(&stueck("time=2/4 {3:2 c5/8 cross=2 e3 g3} cross=1 r/4 | g4/2 | staff=2 clef=bass R | R |"), 60.0);
        let lagen = system_lagen(&z);
        let drei: Vec<&[f64; 5]> = z.glyphen.iter().filter(|g| g[4] == 1.0 && g[0] as u32 == '3' as u32).collect();
        assert_eq!(drei.len(), 1);
        // mit Klammer über dem oberen System, nicht am Balken zwischen den Systemen
        assert!(drei[0][2] < lagen[0], "{} {:?}", drei[0][2], lagen);
        assert_eq!(z.linien.iter().filter(|l| l[4] == KLAMMER).count(), 4);
    }

    #[test]
    fn haltebogen_ueber_zwei_systeme() {
        // c4 oben an c4 unten (im Bassschluessel über dem System)
        let z = setzen(&stueck("time=2/4 c4/4~ cross=2 c4/4 | g4/2 | staff=2 clef=bass R | R |"), 60.0);
        let lagen = system_lagen(&z);
        assert_eq!(z.dreiecke.len(), 64 + 32); // Klammer + ein Bogen
        let bogen: Vec<&[f64; 6]> = z.dreiecke.iter().filter(|d| d[0] > KLAMMER_BREITE).collect();
        let (y0, y1) = bogen.iter().flat_map(|d| [d[1], d[3], d[5]]).fold((f64::MAX, f64::MIN), |(a, b), y| (a.min(y), b.max(y)));
        // beginnt am Kopf im ersten System, endet am Kopf im zweiten
        assert!(y0 > lagen[0] + 4.0 && y0 < lagen[0] + 7.0, "{} {:?}", y0, lagen);
        assert!(y1 > lagen[1] - 3.0 && y1 < lagen[1], "{} {:?}", y1, lagen);
        // über den Zeilenumbruch: die zweite Hälfte im System, in dem der Bogen endet
        let z = setzen(&stueck("time=2/4 g4/2~ | cross=2 g4/2 | staff=2 clef=bass R | R |"), 12.0);
        let lagen = system_lagen(&z);
        assert_eq!(lagen.len(), 4);
        assert_eq!(z.dreiecke.len(), 2 * 64 + 2 * 32);
        let haelften: Vec<f64> = z.dreiecke.iter().filter(|d| d[0] > KLAMMER_BREITE).map(|d| d[1]).collect();
        assert!(haelften.iter().any(|&y| y > lagen[0] && y < lagen[0] + 6.0));
        assert!(haelften.iter().any(|&y| y > lagen[3] - 3.0 && y < lagen[3] + 4.0), "{:?} {:?}", haelften, lagen);
        assert!(haelften.iter().all(|&y| !(y > lagen[2] - 1.0 && y < lagen[2] + 6.0)), "{:?} {:?}", haelften, lagen);
    }

    #[test]
    fn treffer_und_rechteck() {
        let s = stueck("c4/4 d e f | g/1 |");
        let z = setzen(&s, 60.0);
        for i in 0..5 {
            let r = z.rechteck(i).unwrap();
            assert!(r[2] > 0.5 && r[3] > 0.5, "{:?}", r);
            assert_eq!(z.treffer_bei(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), i as i64);
        }
        assert_eq!(z.treffer_bei(-50.0, -50.0), -1);
        assert!(z.rechteck(9).is_none());
        // Zwei Stimmen: die Nummern zaehlen Stimme fuer Stimme.
        let z = setzen(&stueck("c5/1 | voice=2 c4/1 |"), 60.0);
        let r = z.rechteck(1).unwrap();
        assert_eq!(z.treffer_bei(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), 1);
        assert!(z.rechteck(0).unwrap()[1] < r[1]);
    }

    #[test]
    fn akkordsymbole_ueber_dem_system() {
        let worte = |z: &Satz| -> Vec<(String, f64, f64)> {
            z.glyphen.iter().filter(|g| g[4] == 4.0).map(|g| (z.woerter[g[0] as usize].clone(), g[1], g[2])).collect()
        };
        let mit = |t: &str| { let z = setzen(&stueck(t), 60.0); let w = worte(&z); (z, w) };
        // linksbuendig ueber der Note, alle auf einer Grundlinie ueber der hoechsten
        let (z, w) = mit("\"C\" c5/4 d \"F\" e f | \"G7\" c7/4 r r/2 |");
        assert_eq!(w.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["C", "F", "G7"]);
        assert!(w.iter().all(|q| (q.2 - w[0].2).abs() < 1e-9));
        assert!((w[0].1 - (z.rechteck(0).unwrap()[0] + 0.15)).abs() < 1e-6);
        assert!(w[0].2 < z.rechteck(4).unwrap()[1], "{:?}", w);
        // ohne etwas Hohes darunter steht es dicht ueber dem System
        let (z, w) = mit("\"C\" c5/1 | c7 |");
        let (_, hoch) = mit("\"C\" c7/1 |");
        let erste = |z: &Satz, w: &(String, f64, f64)| z.spalten[0][4] - w.2;
        let (zh, _) = mit("\"C\" c7/1 |");
        assert!(erste(&z, &w[0]) + 1.0 < erste(&zh, &hoch[0]), "{} {}", erste(&z, &w[0]), erste(&zh, &hoch[0]));
        // dicht beieinander machen sie Platz, auch mitten in einer Note
        for t in ["\"Cmaj7\" c5/16 \"F#dim7\" d e f \"Cmaj7\" g/4 r/2 |", "\"Cmaj7\" \"F#dim7\"@1 \"Cmaj7\"@2 c5/1 |"] {
            // (auch in einer Zeile, die fuer den Takt zu schmal ist)
            for breite in [60.0, 15.0] {
                let w = worte(&setzen(&stueck(t), breite));
                assert_eq!(w.len(), 3);
                for p in w.windows(2) { assert!(p[1].1 - p[0].1 > akkord_breite(&p[0].0) + 0.5, "{} {:?}", t, w); }
            }
        }
    }

    #[test]
    fn gabeln_unter_dem_system() {
        // Zwei Linien: zusammen am Anfang, 2 * GABEL auseinander am Ende
        // (schraeg, also keine Notenlinien).
        let schraeg = |z: &Satz| -> Vec<[f64; 5]> { z.linien.iter().copied().filter(|l| l[4] == HALS && l[1] != l[3] && l[0] != l[2]).collect() };
        let z = setzen(&stueck("!p !cresc c5/4 d e f | !f g/1 |"), 60.0);
        let l = schraeg(&z);
        assert_eq!(l.len(), 2, "{:?}", l);
        assert!((l[0][1] - l[1][1]).abs() < 1e-9 && ((l[0][3] - l[1][3]).abs() - 2.0 * GABEL).abs() < 1e-9, "{:?}", l);
        // zwischen den Buchstaben p und f, vor dem Taktstrich
        let dyn_: Vec<f64> = z.glyphen.iter().filter(|g| g[0] == gl::DYN_P.code as f64 || g[0] == gl::DYN_F.code as f64).map(|g| g[1]).collect();
        let strich = z.linien.iter().filter(|l| l[4] == TAKTSTRICH).map(|l| l[0]).fold(f64::MAX, f64::min);
        assert!(l[0][0] > dyn_[0] + 1.0 && l[0][2] < dyn_[1] + 0.2 && l[0][2] < strich, "{:?} {:?} {}", l, dyn_, strich);
        // Diminuendo umgekehrt
        let l = schraeg(&setzen(&stueck("!dim c5/4 d e !end f"), 60.0));
        assert!((l[0][3] - l[1][3]).abs() < 1e-9 && ((l[0][1] - l[1][1]).abs() - 2.0 * GABEL).abs() < 1e-9, "{:?}", l);
        // ueber zwei Zeilen: die zweite geht so weit auf, wie die erste aufhoert
        let l = schraeg(&setzen(&stueck("!cresc c5/4 d e f | g a b c6 | break d5 e f g | a b c6 d |"), 60.0));
        assert_eq!(l.len(), 4);
        let auf = |i: usize, k: usize| (l[i][k] - l[i + 1][k]).abs();
        assert!((auf(0, 3) - GABEL).abs() < 1e-9 && (auf(2, 1) - GABEL).abs() < 1e-9 && (auf(2, 3) - 2.0 * GABEL).abs() < 1e-9, "{:?}", l);
        // im zweiten System unter dem zweiten
        let z = setzen(&stueck("c5/1 | staff=2 !cresc c3/2 d |"), 60.0);
        assert!(schraeg(&z)[0][1] > 12.0);
    }

    #[test]
    fn fingersatz_und_triller_weichen_aus() {
        // (Ziffern in Textschrift, ohne die Taktart)
        let finger = |t: &str| -> (Satz, Vec<[f64; 5]>) {
            let z = setzen(&stueck(t), 60.0);
            let f = z.glyphen.iter().copied().filter(|g| g[4] == 1.0 && g[3] < 1.5).collect();
            (z, f)
        };
        // ueber dem Akkord, der unterste Ton zuunterst
        let (z, f) = finger("<c5 e g>/4-1-3-5 r r/2");
        assert_eq!(f.iter().map(|g| g[0] as u8 as char).collect::<String>(), "135");
        assert!(f[0][2] > f[1][2] && f[1][2] > f[2][2] && f[0][2] < z.rechteck(0).unwrap()[1], "{:?}", f);
        // ueber dem Hals, nicht neben ihm; ueber dem Triller
        let (z, f) = finger("a4/4-1 r r/2");
        let hals = z.linien.iter().filter(|l| l[4] == HALS).map(|l| l[3]).fold(f64::MAX, f64::min);
        assert!(f[0][2] + 0.5 < hals, "{:?} {}", f, hals);
        let (z, f) = finger("c4/4-1-tr r r/2");
        let hals = z.linien.iter().filter(|l| l[4] == HALS).map(|l| l[3]).fold(f64::MAX, f64::min);
        let tr = z.glyphen.iter().find(|g| g[0] == gl::TRILLER.code as f64).unwrap();
        let tr_y = tr[2] + (OBERLAENGE - gl::TRILLER.oben) / S;
        assert!(f[0][2] + 0.5 < tr_y && tr_y < hals, "{:?} {} {}", f, tr_y, hals);
        // linke Hand darunter, zwei Stimmen nach aussen
        let (z, f) = finger("c5/1 | staff=2 clef=bass <c3 g>/4-5-1 r r/2 |");
        let r = z.rechteck(1).unwrap();
        assert!(f.len() == 2 && f.iter().all(|g| g[2] > r[1] + r[3]) && f[0][0] as u8 == b'1' && f[0][2] < f[1][2], "{:?} {:?}", f, r);
        let (z, f) = finger("c5/4-3 r r/2 | voice=2 e4/4-1 r r/2 |");
        assert!(f[0][2] < z.rechteck(0).unwrap()[1] && f[1][2] > z.rechteck(3).unwrap()[1] + 1.0, "{:?}", f);
        // ein Arpeggio braucht links Platz
        let x = |t: &str| setzen(&stueck(t), 60.0).rechteck(0).unwrap()[0];
        assert!(x("<c5 e g>/4-arp r r/2") > x("<c5 e g>/4 r r/2") + 0.5);
    }

    #[test]
    fn oktavierung_und_pedal_im_satz() {
        let zeichen = |z: &Satz, g: Glyphe| -> Vec<(f64, f64)> { z.glyphen.iter().filter(|q| q[0] == g.code as f64).map(|q| (q[1], q[2])).collect() };
        // 8va: dieselbe Stelle wie eine Oktave tiefer, das Zeichen darueber
        let t = teile(&stueck("8va c6/4 d loco e5 15ma c7 | 8vb f3/1 | staff=2 c4/1 |"));
        let p: Vec<i32> = t.iter().filter(|t| t.system == 0).map(|t| t.koepfe[0].p).collect();
        let q: Vec<i32> = teile(&stueck("c5/4 d e5 c | f4/1 | staff=2 c4/1 |")).iter().filter(|t| t.system == 0).map(|t| t.koepfe[0].p).collect();
        assert_eq!(p, q);
        // Vorzeichen zaehlen, wo die Note steht
        let mut t = teile(&stueck("f#5/4 8va f6 loco r/2"));
        vorzeichen(&stueck("f#5/4 8va f6 loco r/2"), &mut t);
        assert_eq!((t[0].koepfe[0].vorzeichen, t[1].koepfe[0].vorzeichen), (Some(1), Some(0)));
        let z = setzen(&stueck("8va a6/4 b c7 d | e/1 break | f/1 | loco c5/1 |"), 60.0);
        let va = zeichen(&z, gl::OKTAVE_8VA);
        assert_eq!(va.len(), 2, "je Zeile eins");
        assert!(va[0].1 + (OBERLAENGE - gl::OKTAVE_8VA.unten) / S < z.rechteck(3).unwrap()[1], "{:?}", va);
        let z = setzen(&stueck("8vb c3/1 |"), 60.0);
        assert!(zeichen(&z, gl::OKTAVE_8VB)[0].1 + (OBERLAENGE - gl::OKTAVE_8VB.oben) / S > z.rechteck(0).unwrap()[1] + 1.0);
        // Pedal: je Treten und Loslassen ein Zeichen, alle auf einer Hoehe,
        // nebeneinander auch ueber kurzen Noten
        let z = setzen(&stueck("ped c5/16 pedoff d ped e f ped g/4 a b4 | c/1 |"), 60.0);
        let (an, auf) = (zeichen(&z, gl::PEDAL), zeichen(&z, gl::PEDAL_AUF));
        assert_eq!((an.len(), auf.len()), (3, 3));
        assert!(an.iter().all(|p| (p.1 - an[0].1).abs() < 1e-9));
        let links = |g: Glyphe, x: f64| x + g.links / S * PEDAL;
        for i in 0..3 {
            assert!(links(gl::PEDAL, an[i].0) + gl::PEDAL.b() * PEDAL < links(gl::PEDAL_AUF, auf[i].0), "{:?} {:?}", an, auf);
            if i < 2 { assert!(links(gl::PEDAL_AUF, auf[i].0) + gl::PEDAL_AUF.b() * PEDAL < links(gl::PEDAL, an[i + 1].0), "{:?} {:?}", an, auf); }
        }
    }

    #[test]
    fn auftakt_im_satz() {
        // Zwei Achtel Auftakt im 6/8: die Balken zaehlen vom Ende des Takts;
        // das zweite System zeigt dort eine Pause in der Laenge des Auftakts.
        let s = stueck("time=6/8 partial=3/16 c5/16 d e | R | staff=2 R | R |");
        let mut t = teile(&s);
        assert!(t.iter().filter(|t| t.start == 0).all(|t| !t.ganztakt));
        assert_eq!(t.iter().filter(|t| t.stimme == 4).map(|t| t.dauer).collect::<Vec<_>>(), vec![3 * PPQ / 4, 3 * PPQ]);
        // Auftakt 5/8 im 6/8: erst zwei Achtel, dann drei
        let s = stueck("time=6/8 partial=5/8 c5/8 d e f g | R |");
        t = teile(&s);
        vorzeichen(&s, &mut t);
        let g = balken_gruppen(&s, &mut t);
        assert_eq!(g.iter().map(|g| g.len()).collect::<Vec<_>>(), vec![2, 3]);
        // Der kurze letzte Takt wird nicht aufgefuellt.
        let s = stueck("time=3/4 partial=1/4 g4/4 | c5/2. | c5/2 | staff=2 R | R | R |");
        let t = teile(&s);
        assert_eq!(t.iter().map(|t| t.start + t.dauer).max(), Some(6 * PPQ));
        assert!(!t.iter().any(|t| t.pause() && t.stimme == 0));
    }

    #[test]
    fn texte_und_taktzahlen_im_satz() {
        let wort = |z: &Satz, w: &str| -> Vec<(f64, f64, f64)> {
            z.glyphen.iter().filter(|g| g[4] >= 2.0 && z.woerter[g[0] as usize] == w).map(|g| (g[1], g[2], g[3])).collect()
        };
        // Ohne Wechsel steht kein Tempo da, mit einem auch das erste.
        assert!(setzen(&stueck("tempo=100 c5/1 | c/1 |"), 60.0).woerter.is_empty());
        // Mit einem Notenwert davor steht es auch allein da: Kopf, Hals, Punkt, Fahne.
        let teile = |t: &str| { let z = setzen(&stueck(t), 60.0); (z.glyphen.len(), z.linien.len(), z.dreiecke.len()) };
        let ohne = teile("tempo=90 c5/1 |");
        let mit = ["1=40", "2=40", "4=90", "4.=60", "8=90", "8.=90"].map(|t| { let m = teile(&format!("tempo={} c5/1 |", t)); (m.0 - ohne.0, m.1 - ohne.1, m.2 - ohne.2) });
        assert_eq!((mit[0], mit[1], mit[2]), ((2, 0, 0), (2, 1, 0), (2, 1, 0)));
        let (punkt, fahne) = (mit[3].2, mit[4].2);
        assert!(punkt > 0 && fahne > 0 && mit[5].2 == punkt + fahne, "{:?}", mit);
        let z = setzen(&stueck("tempo=100 c5/1 | tempo=72.5 above=\"lento\" below=\"dolce\" c6/1 |"), 60.0);
        assert_eq!((wort(&z, "= 100").len(), wort(&z, "= 72.5").len()), (1, 1));
        let (lento, dolce) = (wort(&z, "lento")[0], wort(&z, "dolce")[0]);
        assert!(lento.1 + 3.0 < dolce.1, "{:?} {:?}", lento, dolce);
        // Der Text weicht dem hohen Ton (c6) und dem Akkordsymbol aus.
        let mit = setzen(&stueck("c5/1 | above=\"lento\" \"C\" c6/1 |"), 60.0);
        assert!(wort(&mit, "lento")[0].1 + 1.5 < wort(&mit, "C")[0].1);
        // Am Zeilenende bleibt er im Blatt.
        let z = setzen(&stueck("c5/1 | c/2. above=\"ein langer Text am Ende\" c/4 |"), 40.0);
        let x = wort(&z, "ein langer Text am Ende")[0].0;
        assert!(x + 23.0 * TEXT * LIED_ZEICHEN <= 40.0, "{}", x);
        // Taktzahlen: nur an den Zeilen ab der zweiten; der Auftakt zaehlt nicht.
        let t = "partial=1/4 c5/4 | c/1 | break d/1 | break e/1 |";
        assert!(setzen(&stueck(t), 60.0).woerter.is_empty());
        let z = setzen(&stueck(&format!("numbers=on {}", t)), 60.0);
        assert_eq!(z.woerter, vec!["2", "3"]);
        // Uebungszeichen im Kasten ueber dem Takt
        let ohne = setzen(&stueck("c5/1 | c/1 |"), 60.0);
        let z = setzen(&stueck("c5/1 | mark=\"A\" c/1 |"), 60.0);
        assert_eq!(z.linien.len(), ohne.linien.len() + 4);
        assert_eq!(z.woerter, vec!["A"]);
    }

    #[test]
    fn schluessel_und_schlagzeug_im_satz() {
        let code = |z: &Satz, g: Glyphe| z.glyphen.iter().filter(|e| e[0] == g.code as f64 && e[4] < 2.0).map(|e| e[2]).collect::<Vec<_>>();
        // Derselbe Ton steht im oktavierten Schlüssel eine Oktave höher.
        assert_eq!(Schluessel::Violin8.unten() + 7, Schluessel::Violin.unten());
        assert_eq!(Schluessel::Tenor.unten(), Schluessel::Alt.unten() - 2);
        // Tenorschlüssel: die Kreuze bleiben im System.
        let mut a = Ausgabe::default();
        tonart_zeichnen(Some(&mut a), 0.0, Schluessel::Tenor, 7, None);
        let tief = Schluessel::Tenor.unten();
        let soll: Vec<i32> = vec![2, 6, 3, 7, 4, 8, 5];
        assert_eq!(soll.iter().map(|l| (l + tief).rem_euclid(7)).collect::<Vec<_>>(), vec![3, 0, 4, 1, 5, 2, 6]);
        assert_eq!(a.g.len(), 7);
        let null = a.g[0][2] + soll[0] as f64 / 2.0;
        for (g, l) in a.g.iter().zip(&soll) { assert!((g[2] + *l as f64 / 2.0 - null).abs() < 1e-9, "{:?}", a.g); }
        // Schlagzeug: Köpfe nach dem Instrument, keine Vorzeichen, keine Tonart
        let z = setzen(&stueck("key=3 clef=percussion <bd hh>/4 hho sn rdb |"), 60.0);
        assert_eq!((code(&z, gl::KOPF_KREUZ).len(), code(&z, gl::KOPF_KREIS).len(), code(&z, gl::KOPF_RAUTE).len()), (1, 1, 1));
        assert!(code(&z, gl::KREUZ).is_empty());
        // Die Hi-Hat über dem System, die große Trommel im untersten Zwischenraum
        assert!(code(&z, gl::KOPF_KREUZ)[0] < code(&z, gl::KOPF_KREIS)[0] + 1.0);
        // Eine einzelne Schlagzeugstimme hat die Hälse oben, auch am Balken.
        let mut t = teile(&stueck("clef=percussion hh/4 hh/8 <bd hh> hh/2 |"));
        balken_gruppen(&stueck("clef=percussion hh/4 hh/8 <bd hh> hh/2 |"), &mut t);
        assert!(t.iter().all(|t| t.hals_oben));
        // Der Hals eines Kreuzes beginnt an seiner Ecke.
        let hals = |t: &str| {
            let z = setzen(&stueck(t), 60.0);
            z.linien.iter().filter(|l| l[0] == l[2] && (l[4] - HALS).abs() < 1e-9).map(|l| (l[1] - l[3]).abs()).fold(0.0, f64::max)
        };
        assert!(hals("clef=percussion ss/4 ss ss ss |") < hals("clef=percussion sn/4 sn sn sn |") - 0.3);
    }

    #[test]
    fn mehrtaktpausen_im_satz() {
        let laeufe = |t: &str| {
            let s = stueck(t);
            mehrtaktpausen(&s, &teile(&s), &s.takte_bis(s.laenge()))
        };
        let t = "c5/1 | R | R | R | R | d/1 |";
        assert!(laeufe(t).is_empty());
        assert_eq!(laeufe(&format!("multirest=on {}", t)), vec![1..5]);
        // Eine andere Stimme, ein Wechsel, ein Text, eine Fermate trennen.
        assert_eq!(laeufe(&format!("multirest=on {} staff=2 R | R | R | c3/1 | R | R |", t)), vec![1..3]);
        assert_eq!(laeufe("multirest=on R | R | key=D R | R | above=\"solo\" R | R | R |"), vec![0..2, 2..4, 4..7]);
        assert_eq!(laeufe("multirest=on R | R | r/1-fermata | R | r/2 above=\"a\" r | R | R |"), vec![0..2, 5..7]);
        // Auftakt: der kurze Takt gehört nicht dazu.
        assert_eq!(laeufe("multirest=on partial=1/4 r/4 | R | R | c5/1 |"), vec![1..3]);
        // Gesetzt: schmaler, eine Zahl über dem Balken, der Spielkopf geht mit.
        let s = stueck(&format!("multirest=on numbers=on {} break e/1 |", t));
        let z = setzen(&s, 80.0);
        let ohne = setzen(&stueck(&format!("{} break e/1 |", t)), 80.0);
        let vier = |z: &Satz| z.glyphen.iter().filter(|g| g[0] == '4' as u32 as f64 && g[4] == 1.0).count();
        assert_eq!(vier(&z), vier(&ohne) + 1);
        assert!(!z.glyphen.iter().any(|g| g[0] == gl::PAUSE_1.code as f64));
        assert_eq!(z.woerter, vec!["7"]);
        let x = |b: f64| z.cursor(b)[0];
        assert!(x(4.0) + 5.0 < x(12.0) && x(12.0) + 3.0 < x(19.0) && x(19.0) < x(20.0), "{} {} {} {}", x(4.0), x(12.0), x(19.0), x(20.0));
        // Der Strich hinter der letzten Pause ist der des Balkens.
        let striche = |t: &str| setzen(&stueck(t), 80.0).linien.len();
        assert_eq!(striche("multirest=on c5/1 | R | R || d/1 |"), striche("multirest=on c5/1 | R | R | d/1 |") + 1);
        // Jede Pause lässt sich noch wählen.
        for e in 0..7 { assert!(z.treffer.iter().any(|t| t.0 == e), "{}", e); }
    }

    #[test]
    fn verzierungen_im_satz() {
        let code = |z: &Satz, g: Glyphe| z.glyphen.iter().filter(|e| e[0] == g.code as f64 && e[4] < 2.0).count();
        let z = setzen(&stueck("c5/4-mordent d-prall e-turn f-iturn | g4/4-up a-down b-breath c5-tr |"), 80.0);
        assert_eq!([gl::PRALLER_1, gl::PRALLER_2, gl::DOPPELSCHLAG, gl::DOPPELSCHLAG_UM, gl::AUFSTRICH, gl::ABSTRICH, gl::ATEM, gl::TRILLER].map(|g| code(&z, g)),
            [2, 2, 1, 1, 1, 1, 1, 1]);
        // Nur der Mordent hat den senkrechten Strich.
        let striche = |t: &str| setzen(&stueck(t), 60.0).linien.len();
        let ohne = striche("c5/4 d e f |");
        assert_eq!((striche("c5/4-mordent d e f |"), striche("c5/4-prall d e f |"), striche("c5/4-caesura d e f |")), (ohne + 1, ohne, ohne + 2));
        // Ein Tremolo: je Strich zwei Dreiecke, am Hals zwischen Kopf und Ende
        let d = |t: &str| setzen(&stueck(t), 60.0).dreiecke.clone();
        assert_eq!(["trem1", "trem2", "trem3"].map(|n| d(&format!("c5/4-{} d e f |", n)).len()), [2, 4, 6]);
        let s = stueck("g4/4-trem3 a b c5 |");
        let q = setzen(&s, 60.0);
        let r = q.rechteck(0).unwrap();
        assert!(q.dreiecke.iter().all(|t| [1, 3, 5].iter().all(|&i| t[i] < r[1] && t[i] > r[1] - 2.9)), "{:?} {:?}", q.dreiecke, r);
        // Glissando: eine Linie je Kopf, schräg nach oben, mit Platz
        let l = setzen(&stueck("<c4 e>/2-gliss <g4 c5>/2 |"), 30.0).linien.clone();
        let schraeg: Vec<_> = l.iter().filter(|l| l[0] != l[2] && l[1] != l[3]).collect();
        assert_eq!(schraeg.len(), 2);
        assert!(schraeg.iter().all(|l| l[3] < l[1] && l[2] - l[0] > 1.0), "{:?}", schraeg);
        let x = |t: &str| { let z = setzen(&stueck(t), 18.0); z.rechteck(1).unwrap()[0] - z.rechteck(0).unwrap()[0] };
        let rest = "e f g a b c5 d e f g a b |";
        assert!(x(&format!("c4/16-gliss d e f {}", rest)) > x(&format!("c4/16 d e f {}", rest)) + 0.5);
        // über das Zeilenende und in ein anderes System: auch eine
        let n = |t: &str| setzen(&stueck(t), 40.0).linien.iter().filter(|l| l[0] != l[2] && l[1] != l[3]).count();
        assert_eq!((n("c4/1-gliss | break c5/1 |"), n("c4/2-gliss cross=2 c3/2 | staff=2 R |"), n("c4/2-gliss r |")), (1, 1, 0));
        // Der Keil zeigt auf den Kopf: über ihm ist die Spitze unten.
        let k = d("f5/4-wedge r/2. |")[0];
        assert!(k[5] > k[1] && k[1] == k[3], "{:?}", k);
    }

    #[test]
    fn tremolo_zwischen_zwei_noten_im_satz() {
        let t = gesetzt("{trem3 c4/2 b5 } {trem2 c5/8 a4 } r/4. |");
        // die Hälse gehören zusammen, auch ohne Balken, in einer Richtung
        assert!(t[0].gruppe.is_some() && t[0].gruppe == t[1].gruppe && t[0].gruppe != t[2].gruppe);
        assert_eq!(t[0].hals_oben, t[1].hals_oben);
        // drei freie Striche, keiner berührt einen Hals; keine Klammer mit Zahl
        let z = setzen(&stueck("{trem3 c4/2 e } r/2 |"), 40.0);
        assert_eq!(z.dreiecke.len(), 2 * 3);
        assert!(!z.glyphen.iter().any(|g| g[0] as u32 == '2' as u32));
        let haelse: Vec<f64> = z.linien.iter().filter(|l| l[0] == l[2] && l[4] == HALS).map(|l| l[0]).collect();
        assert_eq!(haelse.len(), 2);
        assert!(z.dreiecke.iter().all(|d| [d[0], d[2], d[4]].iter().all(|&x| x > haelse[0] + 0.2 && x < haelse[1] - 0.2)));
        // an Achteln liegen sie unter ihrem Balken, Ganze haben sie zwischen den Köpfen
        assert_eq!(setzen(&stueck("{trem2 c5/8 a4 } r/8 r/4 r/2 |"), 40.0).dreiecke.len(), 2 * 3);
        assert_eq!(setzen(&stueck("{trem2 c5/1 a4 } |"), 40.0).dreiecke.len(), 2 * 2);
    }

    #[test]
    fn zu_welcher_note() {
        let s = stueck("title=\"Titel\" copyright=\"frei\" lyrics=\"la la\" c5/4-. {grace d/8} e-tr f#/8 g a/4~ | a/1 | staff=2 tuning=guitar clef=tab");
        let z = setzen(&s, 40.0);
        assert_eq!([z.glyphen.len(), z.linien.len(), z.dreiecke.len()], [0, 1, 2].map(|i| z.von[i].len()));
        // die Silbe, der Triller und das Kreuz gehören zu ihrer Note
        let von = |c: u32| { let i = z.glyphen.iter().position(|g| g[0] as u32 == c && g[4] == 0.0).unwrap(); z.von[0][i] };
        assert_eq!((von(gl::TRILLER.code), von(gl::KREUZ.code), von(gl::VIOLINSCHLUESSEL.code)), (1, 2, -1));
        assert_eq!(z.glyphen.iter().zip(&z.von[0]).filter(|g| g.0[4] == 5.0).map(|g| *g.1).collect::<Vec<_>>(), [0, 1]);
        // jede Note hat Zeichen, auch in der Tabulatur; die Notenlinien keine
        for n in 0..6 { assert!(z.von[0].contains(&n), "{}", n); }
        assert!(z.glyphen.iter().zip(&z.von[0]).any(|(g, n)| g[4] == 1.0 && *n == 0));
        assert_eq!(z.von[1][0], -1);
        assert_eq!(z.von[1].iter().filter(|n| **n >= 0 && **n < 6).count() > 4, true);
        // was klingt: in jeder Stimme eine, keine Pause, keine stumme
        let s = stueck("c5/4 d r e-small | voice=2 c4/1 |");
        let bei = |b: i64| s.klingend(b * PPQ);
        assert_eq!((bei(0), bei(1), bei(2), bei(3), bei(4)), (vec![0, 4], vec![1, 4], vec![4], vec![4], vec![]));
    }
}
