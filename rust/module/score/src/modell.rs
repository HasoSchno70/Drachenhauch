//! Das Stück, wie der Mensch es eingibt: Kopf (Takt, Tonart, Schlüssel,
//! Tempo), Systeme mit ihren Stimmen, jede eine Folge von Noten, Akkorden und
//! Pausen, dazu was an den Taktgrenzen steht (Takt- und Tonartwechsel,
//! Wiederholungen). Takte, geteilte Noten, sichtbare Vorzeichen und Balken
//! rechnet erst der Satz (`satz.rs`).

use crate::taktart::{Taktart, Taktbild};
use std::collections::{BTreeMap, VecDeque};

use crate::partitur::Name;
use crate::trommel;

/// Ticks je Viertel: teilbar bis zur Vierundsechzigstel samt zwei Punkten
/// (64), und deren Gruppen: Triolen, auch ineinander (9), und solche aus 5, 7,
/// 11, 13, 17 oder 19 Noten. In f64 bleibt das bis über eine Million Takte genau.
pub const PPQ: i64 = 931_170_240;
pub const GANZE: i64 = 4 * PPQ;
/// Die kürzeste schreibbare Dauer.
pub const KUERZESTE: i64 = GANZE / 64;

/// Ein Notenschlüssel. `Violin8`, `ViolinHoch` und `Bass8` klingen eine Oktave
/// tiefer bzw. höher, als sie stehen (die kleine 8 am Schlüssel); notiert ist
/// immer der klingende Ton.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Schluessel {
    Violin, Bass, Alt, Tenor, Violin8, ViolinHoch, Bass8, Schlagzeug, Tab,
    // seltener: zwei Oktaven, Bass eine höher, die alten C-, F- und G-Schlüssel
    Violin15, ViolinTief, BassHoch, Sopran, Mezzo, Bariton, BaritonF, Subbass, Franzoesisch,
}

const SCHLUESSEL: [(Schluessel, &str); 18] = [
    (Schluessel::Violin15, "treble15ma"), (Schluessel::ViolinTief, "treble15mb"), (Schluessel::BassHoch, "bass8va"),
    (Schluessel::Sopran, "soprano"), (Schluessel::Mezzo, "mezzosoprano"), (Schluessel::Bariton, "baritone"),
    (Schluessel::BaritonF, "baritonef"), (Schluessel::Subbass, "subbass"), (Schluessel::Franzoesisch, "french"),
    (Schluessel::Violin, "treble"), (Schluessel::Bass, "bass"), (Schluessel::Alt, "alto"), (Schluessel::Tenor, "tenor"),
    (Schluessel::Violin8, "treble8vb"), (Schluessel::ViolinHoch, "treble8va"), (Schluessel::Bass8, "bass8vb"),
    (Schluessel::Schlagzeug, "percussion"), (Schluessel::Tab, "tab"),
];

impl Schluessel {
    pub fn name(self) -> &'static str { SCHLUESSEL.iter().find(|s| s.0 == self).unwrap().1 }
    /// Der Schlüssel ohne die 8 und die Oktave, die sie bedeutet.
    pub fn grund(self) -> (Schluessel, i32) {
        match self {
            Schluessel::Violin8 => (Schluessel::Violin, -1),
            Schluessel::ViolinHoch => (Schluessel::Violin, 1),
            Schluessel::Bass8 => (Schluessel::Bass, -1),
            Schluessel::Violin15 => (Schluessel::Violin, 2),
            Schluessel::ViolinTief => (Schluessel::Violin, -2),
            Schluessel::BassHoch => (Schluessel::Bass, 1),
            s => (s, 0),
        }
    }
    /// Das Zeichen und die Linie, auf der es sitzt (1 ist die unterste).
    pub fn auf_linie(self) -> (char, i32) {
        match self.grund().0 {
            Schluessel::Bass => ('F', 4), Schluessel::BaritonF => ('F', 3), Schluessel::Subbass => ('F', 5),
            Schluessel::Sopran => ('C', 1), Schluessel::Mezzo => ('C', 2), Schluessel::Alt => ('C', 3), Schluessel::Tenor => ('C', 4), Schluessel::Bariton => ('C', 5),
            Schluessel::Franzoesisch => ('G', 1),
            _ => ('G', 2),
        }
    }
    /// Der Schlüssel zu Zeichen, Linie und Oktave; was es nicht gibt, steht auf
    /// der gewohnten Linie.
    pub fn suchen(zeichen: char, linie: i32, oktave: i32) -> Schluessel {
        let passt = |l: i32, o: i32| SCHLUESSEL.iter().map(|s| s.0).find(|s| !matches!(s, Schluessel::Schlagzeug | Schluessel::Tab) && s.auf_linie() == (zeichen, l) && s.grund().1 == o);
        let gewohnt = match zeichen { 'F' => 4, 'C' => 3, _ => 2 };
        passt(linie, oktave).or(passt(gewohnt, oktave)).or(passt(linie, 0)).or(passt(gewohnt, 0)).unwrap_or(Schluessel::Violin)
    }
    /// Der Ton auf der untersten Linie als diatonische Zahl (Oktave * 7 + Stufe).
    pub fn unten(self) -> i32 {
        let (zeichen, linie) = self.auf_linie();
        let ton = match zeichen { 'F' => 3 * 7 + 3, 'C' => 4 * 7, _ => 4 * 7 + 4 };
        7 * self.grund().1 + ton - 2 * (linie - 1)
    }
    pub fn lesen(v: &str) -> Ergebnis<Schluessel> {
        let v = match v { "violin" | "g" => "treble", "f" => "bass", "c" => "alto", v => v };
        SCHLUESSEL.iter().find(|s| s.1 == v).map(|s| s.0)
            .ok_or_else(|| format!("clef={} -- erwartet treble, bass, alto, tenor, soprano, mezzosoprano, baritone, treble8vb, treble8va, bass8vb, percussion, tab und wenige andere", v))
    }
}

/// Halbtöne der Stammtöne C D E F G A H über C.
pub const STAMM: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
pub const NAMEN: [char; 7] = ['c', 'd', 'e', 'f', 'g', 'a', 'b'];

/// Ein geschriebener Ton: Stufe (0 = C … 6 = H), Vorzeichen (-2 … 2),
/// Oktave wie MIDI (C4 = 60).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ton {
    pub stufe: i32,
    pub alter: i32,
    pub oktave: i32,
    pub zeigen: Zeigen,
    /// Schlagzeug: die Nummer in General MIDI, die klingt (sonst 0);
    /// Stufe und Oktave sagen dann nur, wo es steht (trommel.rs).
    pub trommel: u8,
    /// Einen Viertelton höher als geschrieben (`c#+` ist drei Viertel über c).
    pub hoeher: bool,
}

/// Wann das Vorzeichen dasteht: wenn es nötig ist, immer (`f#!`), oder wo es
/// nicht nötig ist in Klammern (`f#?`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Zeigen { #[default] Regel, Immer, Klammer }

impl Ton {
    pub fn midi(&self) -> i32 {
        if self.trommel > 0 { return self.trommel as i32; }
        (self.oktave + 1) * 12 + STAMM[self.stufe as usize] + self.alter
    }
    /// Die Höhe in Vierteltönen.
    pub fn klang(&self) -> i32 { 2 * self.midi() + self.hoeher as i32 }
    /// Das Vorzeichen, ein Viertelton höher als +10.
    pub fn zeichen(&self) -> i32 { self.alter + 10 * self.hoeher as i32 }
    pub fn diatonisch(&self) -> i32 { self.oktave * 7 + self.stufe }
    /// Wie der Notentext ihn schreibt: `f#4`.
    pub fn text(&self) -> String {
        if self.trommel > 0 { return trommel::name(self.trommel); }
        let mut s = String::new();
        s.push(NAMEN[self.stufe as usize]);
        match self.alter { -2 => s.push_str("bb"), -1 => s.push('b'), 1 => s.push('#'), 2 => s.push_str("##"), _ => {} }
        if self.zeigen == Zeigen::Immer && self.alter == 0 { s.push('n'); }
        if self.hoeher { s.push('+'); }
        s.push_str(&self.oktave.to_string());
        match self.zeigen { Zeigen::Immer if self.alter != 0 => s.push('!'), Zeigen::Klammer => s.push('?'), _ => {} }
        s
    }
}

/// Ein Kopf einer Note oder eines Akkords, mit seinem Haltebogen zur
/// nächsten Note (zum Kopf gleicher Höhe).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Kopf {
    pub ton: Ton,
    pub bogen: bool,
}

/// Eine Triole (allgemein: N-tole): `ist` Noten in der Zeit von `soll`;
/// `gruppe` hält zusammen, was eine Klammer bekommt. Ein Tremolo zwischen
/// zwei Noten ist auch eine: beide stehen mit der ganzen Dauer da und klingen
/// zusammen so lang (2:1), `tremolo` sind die Striche dazwischen (sonst 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuole {
    pub ist: i64,
    pub soll: i64,
    pub gruppe: u32,
    pub tremolo: u8,
    /// Liegt sie in einer anderen, steht hier deren Verhältnis und Gruppe;
    /// `ist:soll` oben rechnet beide schon zusammen.
    pub aussen: Option<(i64, i64, u32)>,
}

impl Tuole {
    pub fn neu(ist: i64, soll: i64, gruppe: u32) -> Tuole { Tuole { ist, soll, gruppe, tremolo: 0, aussen: None } }
    /// Die Gruppe ganz außen.
    pub fn ganze(&self) -> u32 { self.aussen.map_or(self.gruppe, |a| a.2) }
    /// Das Verhältnis, wie es an der inneren Gruppe steht.
    pub fn eigenes(&self) -> (i64, i64) { self.aussen.map_or((self.ist, self.soll), |a| (self.ist / a.0, self.soll / a.1)) }
    /// In `aussen` hineingelegt.
    pub fn in_(self, a: Tuole) -> Tuole { Tuole { ist: self.ist * a.ist, soll: self.soll * a.soll, aussen: Some((a.ist, a.soll, a.gruppe)), ..self } }
    /// Die Nummern der Gruppen ändern.
    pub fn umnummern(&mut self, mut um: impl FnMut(u32) -> u32) {
        self.gruppe = um(self.gruppe);
        if let Some(a) = self.aussen.as_mut() { a.2 = um(a.2); }
    }
}

/// Eine Stelle in Vierteln, wie ein Mensch sie schreibt: 0.6667 ist zwei Drittel.
pub fn stelle(b: f64) -> i64 {
    let s = (b * 240.0).round();
    if (b - s / 240.0).abs() < 1e-4 { s as i64 * (PPQ / 240) } else { (b * PPQ as f64).round() as i64 }
}

/// Artikulation und Verzierungen als Bits eines `u64`.
pub const STACCATO: u64 = 1;
pub const TENUTO: u64 = 2;
pub const AKZENT: u64 = 4;
pub const MARCATO: u64 = 8;
pub const FERMATE: u64 = 16;
pub const TRILLER: u64 = 32;
pub const ARPEGGIO: u64 = 64;
/// Staccatissimo.
pub const KEIL: u64 = 1 << 7;
/// Mordent (Nebennote unten), Pralltriller (oben), Doppelschlag (beide).
pub const MORDENT: u64 = 1 << 8;
pub const PRALLER: u64 = 1 << 9;
pub const DOPPELSCHLAG: u64 = 1 << 10;
pub const DOPPELSCHLAG_UM: u64 = 1 << 11;
/// Tremolo mit einem, zwei oder drei Strichen.
pub const TREMOLO: [u64; 3] = [1 << 12, 1 << 13, 1 << 14];
pub const TREMOLI: u64 = TREMOLO[0] | TREMOLO[1] | TREMOLO[2];
pub const ABSTRICH: u64 = 1 << 15;
pub const AUFSTRICH: u64 = 1 << 16;
/// Hinter der Note: Atemzeichen, Zäsur, Glissando zur nächsten.
pub const ATEM: u64 = 1 << 17;
pub const ZAESUR: u64 = 1 << 18;
pub const GLISSANDO: u64 = 1 << 19;
/// Gitarre: die nächste Note durch Aufschlagen (hammer-on) oder Abziehen
/// (pull-off), die Saite um 1 bis 4 Halbtöne ziehen, Vibrato.
pub const AUFSCHLAG: u64 = 1 << 30;
pub const ABZUG: u64 = 1 << 31;
pub const ZIEHEN: [u64; 4] = [1 << 32, 1 << 33, 1 << 34, 1 << 35];
pub const VIBRATO: u64 = 1 << 36;
/// Was am letzten Teil einer übergebundenen Note steht.
pub const AM_ENDE: u64 = ATEM | ZAESUR | GLISSANDO | AUFSCHLAG | ABZUG;
/// Was zur nächsten Note führt.
pub const ZUR_NAECHSTEN: u64 = GLISSANDO | AUFSCHLAG | ABZUG;
/// Von Hand: die Richtung des Halses; mit der Note davor unter einem Balken,
/// oder eben nicht.
pub const HALS_HOCH: u64 = 1 << 20;
pub const HALS_RUNTER: u64 = 1 << 21;
pub const BALKEN_ZU: u64 = 1 << 22;
pub const BALKEN_NEU: u64 = 1 << 23;
/// Der Kopf: Flageolett (Raute, im Akkord die oberste), Kreuz (gesprochen,
/// abgedämpft), Schrägstrich (Begleitung nach den Akkordsymbolen).
pub const FLAGEOLETT: u64 = 1 << 24;
pub const KREUZKOPF: u64 = 1 << 25;
pub const SCHRAEG: u64 = 1 << 26;
/// Eine Stichnote: klein.
pub const STICHNOTE: u64 = 1 << 27;
/// Was nur dasteht und nicht klingt.
pub const STUMM: u64 = SCHRAEG | STICHNOTE;
/// Was an jedem Teil einer übergebundenen Note steht.
pub const AN_ALLEN: u64 = TREMOLI | HALS_HOCH | HALS_RUNTER | FLAGEOLETT | KREUZKOPF | SCHRAEG | STICHNOTE;
/// Wie sie im Notentext heißen (`c4/4-.`), in der Reihenfolge der Ausgabe;
/// beim Lesen gilt der erste, mit dem es weitergeht (`trem3` vor `tr`).
pub const ARTIKEL: [(&str, u64); 36] = [(".", STACCATO), ("-", TENUTO), (">", AKZENT), ("^", MARCATO), ("fermata", FERMATE),
    ("trem1", TREMOLO[0]), ("trem2", TREMOLO[1]), ("trem3", TREMOLO[2]), ("trline", TRILLERZUG), ("tr", TRILLER), ("arp", ARPEGGIO), ("wedge", KEIL),
    ("mordent", MORDENT), ("prall", PRALLER), ("turn", DOPPELSCHLAG), ("iturn", DOPPELSCHLAG_UM), ("down", ABSTRICH), ("up", AUFSTRICH),
    ("breath", ATEM), ("caesura", ZAESUR), ("gliss", GLISSANDO),
    ("stemup", HALS_HOCH), ("stemdown", HALS_RUNTER), ("beam", BALKEN_ZU), ("nobeam", BALKEN_NEU),
    ("harm", FLAGEOLETT), ("x", KREUZKOPF), ("slash", SCHRAEG), ("small", STICHNOTE),
    ("ho", AUFSCHLAG), ("po", ABZUG), ("bend1", ZIEHEN[0]), ("bend2", ZIEHEN[1]), ("bend3", ZIEHEN[2]), ("bend4", ZIEHEN[3]), ("vib", VIBRATO)];

/// Ein Triller mit Schlangenlinie, so lang wie die Note (samt Haltebogen).
pub const TRILLERZUG: u64 = 1 << 29;
pub const TRILLERT: u64 = TRILLER | TRILLERZUG;
/// Kein Artikel: dieses Element (ohne Köpfe, einen Takt lang) wiederholt den
/// Takt davor (`sim`).
pub const WIE_DAVOR: u64 = 1 << 28;

/// Die Durchgänge einer Klammer als Bereiche: `1,2` und `1-3`.
pub fn durchgaenge(volta: u16) -> Vec<(u8, u8)> {
    let mut aus: Vec<(u8, u8)> = Vec::new();
    for n in (1..=9).filter(|n| volta & 1 << n != 0) {
        match aus.last_mut() { Some(b) if b.1 + 1 == n => b.1 = n, _ => aus.push((n, n)) }
    }
    aus.into_iter().flat_map(|(a, b)| if b == a + 1 { vec![(a, a), (b, b)] } else { vec![(a, b)] }).collect()
}

/// Das Gegenstück: `1`, `1,2`, `1-3`, `1, 2.` (aus MusicXML).
pub fn durchgaenge_lesen(t: &str) -> Option<u16> {
    let nr = |s: &str| s.trim().trim_end_matches('.').parse::<u8>().ok().filter(|n| (1..=9).contains(n));
    let mut aus = 0;
    for s in t.split(',') {
        let (a, b) = match s.split_once('-') { Some((a, b)) => (nr(a)?, nr(b)?), None => (nr(s)?, nr(s)?) };
        if a > b { return None; }
        for n in a..=b { aus |= 1 << n; }
    }
    Some(aus)
}

/// Eine Vorschlagsnote (oder ein Akkord) vor einer Note: geschriebener
/// Wert (mit Punkten), durchgestrichen (kurz) oder nicht (lang); `nach`: ein
/// Nachschlag hinter ihr.
#[derive(Clone, Debug, PartialEq)]
pub struct Vorschlag {
    pub koepfe: Vec<Kopf>,
    pub wert: i64,
    pub schraeg: bool,
    pub nach: bool,
}

/// Eine Silbe des Liedtexts. Leerer Text: die Note gehört noch zur Silbe
/// davor (Melisma, `_` im Notentext).
#[derive(Clone, Debug, PartialEq)]
pub struct Silbe {
    pub text: String,
    /// Das Wort geht mit der nächsten Silbe weiter (`Al-le`).
    pub trenn: bool,
}

impl Silbe {
    pub fn melisma(&self) -> bool { self.text.is_empty() }
}

/// So viele Strophen hat der Liedtext höchstens (`lyrics=` … `lyrics4=`).
pub const MAX_STROPHEN: u8 = 4;

/// Liedtext lesen: Wörter durch Leerzeichen getrennt, Silben eines Worts
/// durch `-` (`Al-le`, auch `Al- le` oder `Al -- le`), `_` allein ist ein
/// weiterer Ton der Silbe davor.
pub fn silben_lesen(text: &str) -> Vec<Silbe> {
    let mut aus: Vec<Silbe> = Vec::new();
    for wort in text.split_whitespace() {
        if wort == "_" { aus.push(Silbe { text: String::new(), trenn: false }); continue; }
        if wort == "--" {
            if let Some(s) = aus.iter_mut().rev().find(|s| !s.melisma()) { s.trenn = true; }
            continue;
        }
        // Jedes `-` verbindet die Silbe davor mit der nächsten (auch über
        // ein Leerzeichen: `Al- le`, `Al -le`).
        let teile: Vec<&str> = wort.split('-').collect();
        for (i, t) in teile.iter().enumerate() {
            if !t.is_empty() { aus.push(Silbe { text: t.to_string(), trenn: false }); }
            if i + 1 < teile.len() {
                if let Some(s) = aus.iter_mut().rev().find(|s| !s.melisma()) { s.trenn = true; }
            }
        }
    }
    aus
}

/// Silben als Liedtext (Rundweg zu `silben_lesen`).
pub fn silben_text(silben: &[Silbe]) -> String {
    let mut t = String::new();
    let mut verbunden = false;
    for s in silben {
        if !t.is_empty() && !(verbunden && !s.melisma()) { t.push(' '); }
        if s.melisma() { t.push('_'); } else { t.push_str(&s.text); }
        verbunden = s.trenn && !s.melisma();
        if verbunden { t.push('-'); }
    }
    t
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// Leer = Pause; einer = Note; mehrere = Akkord (aufsteigend).
    pub koepfe: Vec<Kopf>,
    /// Klingende Dauer (in einer Triole kürzer als geschrieben).
    pub dauer: i64,
    /// Stärke ab hier (MIDI-Anschlag).
    pub staerke: Option<u8>,
    pub tuole: Option<Tuole>,
    /// Eine Pause, die nur Zeit füllt (`s`, fehlende Stimme in MusicXML).
    pub unsichtbar: bool,
    /// Artikulation (Bits `STACCATO` …).
    pub artikel: u64,
    /// Fingersatz (0 bis 5), der unterste Ton zuerst; höchstens je Ton einer.
    pub finger: Vec<u8>,
    /// Auf welcher Saite ein Ton liegt (1 die höchste, 0 egal), der unterste
    /// Ton zuerst -- für die Tabulatur.
    pub saiten: Vec<u8>,
    /// So viele Legatobögen enden hier bzw. beginnen hier (ineinander:
    /// erst schließen, dann öffnen; der zuletzt geöffnete schließt zuerst).
    pub legato_auf: u8,
    pub legato_zu: u8,
    /// Vorschlagsnoten davor (nur an Noten und Akkorden).
    pub vorschlaege: Vec<Vorschlag>,
    /// Steht im anderen System (ab 0), nicht im eigenen der Stimme
    /// (`cross=2`) -- für Balken über zwei Systeme.
    pub kreuz: Option<usize>,
    /// Silben des Liedtexts je Strophe (ab 0), nach der Strophe geordnet.
    pub silben: Vec<(u8, Silbe)>,
}

impl Element {
    pub fn neu(koepfe: Vec<Kopf>, dauer: i64) -> Element {
        Element { koepfe, dauer, staerke: None, tuole: None, unsichtbar: false, artikel: 0, finger: Vec::new(), saiten: Vec::new(), legato_auf: 0, legato_zu: 0,
                  vorschlaege: Vec::new(), kreuz: None, silben: Vec::new() }
    }
    /// Die Silbe der Strophe `n` (ab 0).
    pub fn silbe(&self, n: u8) -> Option<&Silbe> { self.silben.iter().find(|s| s.0 == n).map(|s| &s.1) }
    /// Setzt einen Haltebogen von `vorher` fort (jeder Ton ist dort gebunden).
    pub fn fortsetzung_von(&self, vorher: Option<&Element>) -> bool {
        let Some(v) = vorher else { return false };
        !self.koepfe.is_empty() && !v.koepfe.is_empty()
            && self.koepfe.iter().all(|k| v.koepfe.iter().any(|p| p.bogen && p.ton.klang() == k.ton.klang()))
    }
    /// Die geschriebene Dauer (Notenwert): in einer Triole länger als die
    /// klingende.
    pub fn geschrieben(&self) -> i64 {
        match self.tuole { Some(t) => self.dauer * t.ist / t.soll, None => self.dauer }
    }
}

impl Anweisung {
    /// Als Notentext, hinter jedem Wort `an` (`@2`).
    pub fn text(&self, an: &str) -> String {
        let mut t = String::new();
        if let Some(k) = &self.akkord { t.push_str(&format!(" {}{}", text_schreiben(k), an)); }
        if let Some((n, _)) = GABELN.iter().find(|g| Some(g.1) == self.gabel) { t.push_str(&format!(" {}{}", n, an)); }
        let text = |x: &String| if x == STRICHE { "end".to_string() } else { text_schreiben(x) };
        if let Some(n) = self.oktave { t.push_str(&format!(" {}{}", OKTAVEN.iter().find(|o| o.1 == n).map(|o| o.0).unwrap_or("loco"), an)); }
        if let Some(p) = self.pedal { t.push_str(&format!(" {}{}", if p { "ped" } else { "pedoff" }, an)); }
        if let Some(x) = self.tempo { t.push_str(&format!(" tempo={}{}", x.text(), an)); }
        if let Some(x) = &self.ueber { t.push_str(&format!(" above={}{}", text(x), an)); }
        if let Some(x) = &self.figuren { t.push_str(&format!(" fig=\"{}\"{}", crate::generalbass::text(x), an)); }
        if let Some(x) = &self.unter { t.push_str(&format!(" below={}{}", text(x), an)); }
        t
    }
}

/// Wie ein Taktstrich aussieht (ohne Wiederholung). Der letzte ist von sich
/// aus ein Schlussstrich.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Strich { #[default] Einfach, Doppelt, Schluss, Gestrichelt, Gepunktet, Unsichtbar }

const TAKTSTRICHE: [(Strich, &str); 6] = [(Strich::Einfach, "|"), (Strich::Doppelt, "||"), (Strich::Schluss, "|final"),
    (Strich::Gestrichelt, "|dashed"), (Strich::Gepunktet, "|dotted"), (Strich::Unsichtbar, "|hidden")];

impl Strich {
    pub fn zeichen(self) -> &'static str { TAKTSTRICHE.iter().find(|s| s.0 == self).unwrap().1 }
}

/// Was an einer Taktgrenze steht (Schlüssel: der Tick der Grenze). Takt
/// und Tonart gelten ab hier; `auf`/`zu` sind Wiederholungszeichen (`zu`
/// schließt den Takt davor, `mal` sagt, wie oft die Stelle im Ganzen
/// erklingt, 0: zweimal), `volta` beginnt eine Klammer (je Durchgang ein Bit),
/// `volta_zu` schließt sie, `strich` ist der Taktstrich. `segno` und
/// `coda` stehen über dem Takt danach (Ziel eines D.S., Anfang der Coda),
/// `zur_coda`, `fine` und `sprung` am Ende des Takts davor.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Grenze {
    pub takt: Option<(i64, i64)>,
    pub taktbild: Option<Taktbild>,
    pub tonart: Option<i32>,
    pub auf: bool,
    pub zu: bool,
    pub mal: u8,
    pub volta: Option<u16>,
    pub volta_zu: bool,
    pub strich: Strich,
    pub segno: bool,
    pub coda: bool,
    pub zur_coda: bool,
    pub fine: bool,
    pub sprung: Option<Sprung>,
    /// Vor dem Takt ab hier beginnt eine neue Zeile (1) oder Seite (2).
    pub umbruch: u8,
    /// Der Takt ab hier dauert nur so lang (Auftakt, geteilter Takt).
    pub kurz: Option<i64>,
    /// Ein Übungszeichen über dem Taktanfang (A, B …).
    pub probe: Option<String>,
}

/// Ein Tempo, wie es dasteht: `zahl` Schläge in der Minute. Ohne `wert` sind es
/// Viertel, und am Anfang des Stücks steht es nur da, wenn es später wechselt.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tempo { pub zahl: f64, pub wert: Option<i64> }

impl From<f64> for Tempo {
    fn from(zahl: f64) -> Tempo { Tempo { zahl, wert: None } }
}

impl Tempo {
    pub fn schlag(self) -> i64 { self.wert.unwrap_or(PPQ) }
    pub fn viertel(self) -> f64 { self.zahl * self.schlag() as f64 / PPQ as f64 }
    /// Ob beide gleich aussehen.
    pub fn gleich(self, t: Tempo) -> bool { self.zahl == t.zahl && self.schlag() == t.schlag() }

    /// `90` oder `4.=60` (der Schlag wie bei einer Dauer).
    pub fn lesen(w: &str) -> Ergebnis<Tempo> {
        let (wert, z) = match w.split_once('=') {
            None => (None, w),
            Some((v, z)) => {
                let n = v.strip_suffix('.').unwrap_or(v);
                let g = match n { "1" | "2" | "4" | "8" | "16" => GANZE / n.parse::<i64>().unwrap_or(4),
                    _ => return Err(format!("tempo={} -- vor dem = steht ein Notenwert: 1, 2, 4, 8 oder 16, auch mit Punkt (4.=60)", w)) };
                (Some(if n == v { g } else { g * 3 / 2 }), z)
            }
        };
        Ok(Tempo { zahl: z.parse().map_err(|_| format!("tempo={} -- erwartet eine Zahl", w))?, wert })
    }

    pub fn text(self) -> String {
        let Some(w) = self.wert else { return zahl(self.zahl) };
        let (g, punkte, _) = zerlegen(w)[0];
        format!("{}{}={}", GANZE / g, if punkte > 0 { "." } else { "" }, zahl(self.zahl))
    }
}

/// Was an einer Stelle über oder unter einem System steht (Schlüssel:
/// System und Tick -- auch mitten in einer Note, `"G7"@2`).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Anweisung {
    /// Ein Akkordsymbol, wie getippt (`Am7/G`).
    pub akkord: Option<String>,
    pub gabel: Option<Gabel>,
    /// Ab hier so viele Oktaven höher, als es dasteht (8va: 1, 8vb: -1,
    /// 15ma: 2, 15mb: -2; 0: wieder wie geschrieben).
    pub oktave: Option<i32>,
    /// Das Pedal treten (auch wieder, wenn es schon unten ist) oder loslassen.
    pub pedal: Option<bool>,
    /// Ein neues Tempo (steht immer im ersten System, gilt für alle).
    pub tempo: Option<Tempo>,
    /// Text über (`rit.`) und unter dem System (`dolce`).
    pub ueber: Option<String>,
    pub unter: Option<String>,
    /// Ziffern des Generalbasses.
    pub figuren: Option<Vec<crate::generalbass::Figur>>,
}

/// Oktavierungen im Notentext.
pub const OKTAVEN: [(&str, i32); 5] = [("8va", 1), ("8vb", -1), ("15ma", 2), ("15mb", -2), ("loco", 0)];

/// Eine Crescendo- oder Diminuendo-Gabel beginnt, oder die offene endet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gabel { Cresc, Dim, CrescWort, DimWort, Ende }

/// Wie sie im Notentext heißen; mit Punkt als Wort mit gestrichelter Linie.
pub const GABELN: [(&str, Gabel); 5] = [("!cresc", Gabel::Cresc), ("!dim", Gabel::Dim), ("!cresc.", Gabel::CrescWort), ("!dim.", Gabel::DimWort), ("!end", Gabel::Ende)];

/// Das Ende einer gestrichelten Linie hinter einem Text.
pub const STRICHE: &str = "---";

/// Ein Text ohne die Striche am Ende (`rit. ---`), und ob welche da waren.
pub fn ohne_striche(t: &str) -> (&str, bool) {
    let k = t.trim_end_matches('-');
    if t.len() - k.len() > 1 { (k.trim_end(), true) } else { (t, false) }
}

/// Eine Gabel von bis (Ticks), als Zeichen oder als Wort. `ziel`: die Stärke,
/// die an ihrem Ende steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GabelSpanne {
    pub von: i64,
    pub bis: i64,
    pub lauter: bool,
    pub wort: bool,
    pub ziel: Option<u8>,
}

impl GabelSpanne {
    /// Die Stärke, auf die sie aus `von` zuläuft: das Ziel, wenn es in ihrer
    /// Richtung liegt, sonst eine Stufe weiter.
    fn hin(&self, von: u8) -> u8 {
        match self.ziel {
            Some(z) if (z > von) == self.lauter && z != von => z,
            _ if self.lauter => von.saturating_add(16).min(127),
            _ => von.saturating_sub(16).max(1),
        }
    }
    /// Die Stärke an der Stelle `pos` in ihr, `von` war die davor.
    fn bei(&self, von: u8, pos: i64) -> u8 {
        let u = (pos - self.von) as f64 / (self.bis - self.von).max(1) as f64;
        (von as f64 + (self.hin(von) as f64 - von as f64) * u).round() as u8
    }
}

/// Ein Sprung zurück: D.C. an den Anfang, D.S. zum Segno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sprung { DaCapo, DalSegno }

/// Höchstens so viele Stimmen auf einem System und so viele Systeme.
pub const MAX_STIMMEN: usize = 4;

/// Die Angaben über dem Stück, wie der Notentext sie nennt.
pub const ANGABEN: [&str; 6] = ["title", "subtitle", "composer", "lyricist", "copyright", "text"];

/// In welcher Sprache Notennamen stehen (`names=`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Namen { Englisch, Deutsch, Silben }

impl Namen {
    pub const WERTE: [(&'static str, Namen); 3] = [("on", Namen::Englisch), ("german", Namen::Deutsch), ("solfege", Namen::Silben)];
    /// Wie ein Ton in ihr heißt: `F#`, `Fis`, `Fa#`.
    pub fn von(self, t: &Ton) -> String {
        let (i, a) = (t.stufe as usize, t.alter);
        if self == Namen::Deutsch {
            let n = ["C", "D", "E", "F", "G", "A", "H"][i];
            return match (i, a) {
                (6, -1) => "B".into(),
                (2 | 5, -2 | -1) => if a == -1 { format!("{}s", n) } else { format!("{0}s{1}s", n, n.to_lowercase()) },
                _ => n.to_string() + &if a > 0 { "is" } else { "es" }.repeat(a.unsigned_abs() as usize),
            };
        }
        let n = if self == Namen::Silben { ["Do", "Re", "Mi", "Fa", "Sol", "La", "Si"] } else { ["C", "D", "E", "F", "G", "A", "B"] };
        n[i].to_string() + &if a > 0 { "#" } else { "b" }.repeat(a.unsigned_abs() as usize)
    }
}
/// Die Wörter für Sprünge: Segno, Coda, Zur Coda, Fine, D.C., D.S.
pub const MARKEN: [&str; 6] = ["segno", "coda", "tocoda", "fine", "dc", "ds"];
/// So viele Legatobögen dürfen in einer Stimme ineinander offen sein.
pub const MAX_LEGATO: u8 = 4;
pub const MAX_SYSTEME: usize = 16;

pub const STAERKEN: [(&str, u8); 8] = [("ppp", 17), ("pp", 33), ("p", 49), ("mp", 64), ("mf", 80), ("f", 96), ("ff", 112), ("fff", 126)];
/// Stärken für eine Note allein: Name, Zeichen in `Element::staerke`, ihre
/// eigene Stärke, die danach (`None`: wie davor).
pub const STOESSE: [(&str, u8, u8, Option<u8>); 4] = [("sf", 201, 112, None), ("sfz", 202, 120, None), ("fp", 203, 96, Some(49)), ("sfp", 204, 112, Some(49))];

/// `!mf` oder `!sfz` als Wert, wie ihn ein Element trägt, und zurück.
pub fn staerke_lesen(name: &str) -> Option<u8> {
    STAERKEN.iter().find(|s| s.0 == name).map(|s| s.1).or(STOESSE.iter().find(|s| s.0 == name).map(|s| s.1))
}
pub fn staerke_name(v: u8) -> &'static str {
    STAERKEN.iter().find(|s| s.1 == v).map(|s| s.0).or(STOESSE.iter().find(|s| s.1 == v).map(|s| s.0)).unwrap_or("mf")
}
/// Wie laut eine Note damit ist, und die folgenden.
pub fn staerke_klang(v: u8, davor: u8) -> (u8, u8) {
    STOESSE.iter().find(|s| s.1 == v).map(|s| (s.2, s.3.unwrap_or(davor))).unwrap_or((v, v))
}
pub const STAERKE_VORGABE: u8 = 80;

/// Ein Takt: Nummer (ab 0), Beginn und Länge in Ticks. `versatz`: so viel des
/// vollen Takts fehlt vorn (ein Auftakt endet mit dem Takt); `zahl`: die
/// Nummer, wie man zählt -- ein Auftakt ist 0, die zweite Hälfte eines
/// geteilten Takts zählt nicht noch einmal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Takt {
    pub nr: i64,
    pub start: i64,
    pub laenge: i64,
    pub versatz: i64,
    pub zahl: i64,
}

impl Takt {
    pub fn ende(&self) -> i64 { self.start + self.laenge }
}

#[derive(Clone, Debug)]
pub struct Stueck {
    /// Taktart und Tonart am Anfang; Wechsel stehen in `grenzen`.
    pub zaehler: i64,
    pub nenner: i64,
    pub taktbild: Option<Taktbild>,
    /// Vorzeichen der Tonart: > 0 Kreuze, < 0 Be.
    pub tonart: i32,
    /// Der Schlüssel je System am Anfang; so viele Systeme hat das Stück.
    pub schluessel: Vec<Schluessel>,
    /// Schlüsselwechsel: (System, Tick) -> der Schlüssel ab hier.
    pub schluessel_wechsel: BTreeMap<(usize, i64), Schluessel>,
    /// Akkordsymbole und andere Zeichen: (System, Tick) -> was dort steht.
    pub anweisungen: BTreeMap<(usize, i64), Anweisung>,
    pub tempo: Tempo,
    /// Taktzahlen an den Zeilenanfängen.
    pub taktzahlen: bool,
    /// Seitenzahlen unten, ab der zweiten Seite.
    pub seitenzahlen: bool,
    /// Transponierende Instrumente: je erstem System, um wie viele Halbtöne
    /// es anders klingt, als der Spieler liest (Klarinette in B: -2).
    pub versatz: BTreeMap<usize, i32>,
    /// Der Klang eines Instruments je erstem System, nach General MIDI ab 1
    /// (sonst 1, ein Klavier).
    pub programme: BTreeMap<usize, u8>,
    /// Die Lautstärke eines Instruments je erstem System, 0 bis 100 Prozent
    /// (sonst 100). Das Programm mischt damit, die Stärken bleiben.
    pub lautstaerken: BTreeMap<usize, u8>,
    /// Wo ein Instrument steht, -100 (links) bis 100 (rechts), sonst 0.
    pub panorama: BTreeMap<usize, i8>,
    /// Der klingende Umfang eines Instruments (tiefster, höchster MIDI-Ton),
    /// sonst nach seinem Klang (`pruefen::gm_umfang`).
    pub umfaenge: BTreeMap<usize, (u8, u8)>,
    /// So viel länger klingt, was unter einer Fermate steht (1: nicht, sonst 2).
    pub fermate: f64,
    /// Achtelpaare klingen lang-kurz.
    pub swing: bool,
    /// Die leeren Saiten der Tab-Systeme, von unten (sonst Gitarre).
    pub stimmungen: BTreeMap<usize, Vec<i32>>,
    /// Schlagzeugsysteme mit weniger als fünf Linien (`lines=1`).
    pub linien: BTreeMap<usize, u8>,
    /// Die Noten stehen, wie der Spieler sie liest, nicht wie sie klingen.
    pub geschrieben: bool,
    /// Mehrere leere Takte hintereinander als eine Mehrtaktpause setzen.
    pub mehrtaktpausen: bool,
    /// Griffbilder über den Akkordsymbolen, und welche der Notentext vorgibt.
    pub griffbilder: bool,
    pub griffe_hand: BTreeMap<String, crate::griffbild::Bild>,
    /// Eine eckige Klammer: ab dem Instrument dieses Systems so viele.
    pub verbund: BTreeMap<usize, usize>,
    /// Wer eine Zeile lang schweigt, fehlt in ihr (nicht in der ersten).
    pub leere_weg: bool,
    /// So viele volle Takte je Zeile (0: was hineinpasst).
    pub takte_je_zeile: usize,
    /// Papier, Rand und Notengröße (das Programm druckt danach).
    pub blatt: crate::blatt::Blatt,
    /// Unter jeder Note ihr Name.
    pub notennamen: Option<Namen>,
    /// Die Stimmen, Stelle = System * 4 + Stimme; jede beginnt bei 0.
    pub stimmen: Vec<Vec<Element>>,
    /// In diese Stimme schreibt der Notentext gerade (Stelle wie oben).
    pub stimme: usize,
    /// Was an den Taktgrenzen steht, nach dem Tick.
    pub grenzen: BTreeMap<i64, Grenze>,
    /// Titel, Untertitel, Komponist, Dichter, Fußzeile, weitere Strophen in
    /// Zeilen (Reihenfolge wie `ANGABEN`).
    pub angaben: [String; 6],
    /// Das System, mit dem ein Instrument beginnt, und wie es heißt
    /// (`instrumente` in partitur.rs).
    pub namen: BTreeMap<usize, Name>,
    // Was im Notentext von Note zu Note weiter gilt.
    oktave: i32,
    dauer: i64,
    pub staerke: Option<u8>,
    /// Ein Akkord, dessen `>` noch aussteht.
    akkord: Option<Vec<Kopf>>,
    /// Offene Triolen (höchstens zwei ineinander) und wo sie beginnen.
    tuole: Vec<(Tuole, i64)>,
    pub gruppen: u32,
    /// Je Stimme: ein Legatobogen ist offen.
    pub(crate) legato: Vec<u8>,
    /// Eine offene Gruppe `{grace`: durchgestrichen, die Noten, die Dauer davor.
    vorschlag: Option<(&'static str, Vec<Vorschlag>, i64)>,
    /// Silben, die auf ihre Noten warten, je (Stimme, Strophe).
    pub lied: BTreeMap<(usize, u8), VecDeque<Silbe>>,
    /// Je Stimme: in welches andere System sie gerade schreibt (`cross=`).
    pub(crate) kreuz: Vec<Option<usize>>,
    /// Eine geschlossene Gruppe, die auf ihre Note wartet: Stimme, Noten.
    wartend: Option<(usize, Vec<Vorschlag>)>,
    /// Ein Taktstrich am Schluss nach einem Auftakt: Stimme, Stelle und der
    /// Fehler, falls es dort doch weitergeht.
    kurzer_strich: Option<(usize, i64, String)>,
}

/// Ein Fehler im Notentext oder bei einer Angabe -- in Worten für den Nutzer.
pub type Ergebnis<T> = Result<T, String>;

/// Die Tonart als Zahl der Vorzeichen: `G` = 1, `Bb` = -2, `F#m` = 3, `-3`.
pub fn tonart_lesen(t: &str) -> Ergebnis<i32> {
    if let Ok(n) = t.parse::<i32>() {
        return if (-7..=7).contains(&n) { Ok(n) } else { Err(format!("Tonart {} -- erwartet -7 bis 7 Vorzeichen", n)) };
    }
    let mut z = t.chars();
    let stamm = match z.next().map(|c| c.to_ascii_lowercase()) {
        Some('c') => 0, Some('d') => 2, Some('e') => 4, Some('f') => -1, Some('g') => 1, Some('a') => 3,
        Some('b') | Some('h') => 5,
        _ => return Err(format!("unbekannte Tonart '{}' -- erwartet etwa C, G, Bb, F#m oder -2", t)),
    };
    let mut n = stamm;
    let rest: String = z.collect();
    let mut r = rest.as_str();
    while let Some(c) = r.chars().next() {
        match c {
            '#' => n += 7,
            'b' => n -= 7,
            _ => break,
        }
        r = &r[1..];
    }
    match r {
        "" => {}
        "m" => n -= 3,
        _ => return Err(format!("unbekannte Tonart '{}' -- erwartet etwa C, G, Bb, F#m oder -2", t)),
    }
    if !(-7..=7).contains(&n) {
        return Err(format!("Tonart '{}' hat mehr als sieben Vorzeichen", t));
    }
    Ok(n)
}

/// Der Name einer Dur-Tonart zur Zahl der Vorzeichen.
pub fn tonart_name(n: i32) -> &'static str {
    ["Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#"][(n + 7) as usize]
}

/// Das Vorzeichen, das die Tonart der Stufe gibt.
pub fn tonart_alter(tonart: i32, stufe: i32) -> i32 {
    // Reihenfolge der Kreuze F C G D A E H, der Be umgekehrt.
    const KREUZE: [i32; 7] = [3, 0, 4, 1, 5, 2, 6];
    if tonart > 0 {
        if KREUZE[..tonart as usize].contains(&stufe) { 1 } else { 0 }
    } else if tonart < 0 {
        if KREUZE[7 - (-tonart) as usize..].contains(&stufe) { -1 } else { 0 }
    } else {
        0
    }
}

/// Eine Dauer in schreibbare Werte zerlegt, groß zuerst: (Grundwert,
/// Punkte, Dauer). Was nicht in Vierundsechzigsteln aufgeht, bleibt übrig
/// (der Aufrufer hat das vorher ausgeschlossen).
pub fn zerlegen(mut d: i64) -> Vec<(i64, u8, i64)> {
    let mut aus = Vec::new();
    while d >= KUERZESTE {
        let mut best = (KUERZESTE, 0u8, KUERZESTE);
        let mut w = GANZE;
        while w >= KUERZESTE {
            for (punkte, dauer) in [(2u8, w + w / 2 + w / 4), (1, w + w / 2), (0, w)] {
                // Punkte nur, wenn die Hälfte (und das Viertel) noch schreibbar ist.
                let geht = match punkte { 2 => w / 4 >= KUERZESTE, 1 => w / 2 >= KUERZESTE, _ => true };
                if geht && dauer <= d && dauer > best.2 {
                    best = (w, punkte, dauer);
                }
            }
            w /= 2;
        }
        aus.push(best);
        d -= best.2;
    }
    aus
}

/// Ob eine Dauer EIN Wert ist (mit höchstens zwei Punkten).
#[cfg(test)]
pub fn schreibbar(d: i64) -> bool { zerlegen(d).len() == 1 }

/// Eine Zahl Viertel lesbar: 2, 1.5, 0.25.
pub fn viertel(t: i64) -> String {
    let v = t as f64 / PPQ as f64;
    let s = format!("{:.4}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Der Notentext in Wörter zerlegt: `<`, `}` und `]` stehen allein,
/// Taktstriche (`|`, `||`, `|:`, `:|`, `:|:`) ebenso; ein `>` beginnt ein
/// Wort (`>/4.~`), außer hinter `-` (der Akzent `->`). Ein Wort, das mit `"`
/// beginnt (ein Akkordsymbol), endet am `"` -- oder hinter seinem `@2`.
fn woerter(zeile: &str) -> Vec<String> {
    let z: Vec<char> = zeile.chars().collect();
    let mut aus = Vec::new();
    let mut jetzt = String::new();
    let mut i = 0;
    while i < z.len() {
        let c = z[i];
        if c == '"' {
            // ein Text in Anführungszeichen bleibt ein Wort (samt Leerzeichen)
            jetzt.push(c);
            i += 1;
            while i < z.len() && z[i] != '"' {
                if z[i] == '\\' && i + 1 < z.len() { jetzt.push(z[i]); i += 1; }
                jetzt.push(z[i]);
                i += 1;
            }
            if i < z.len() { jetzt.push('"'); i += 1; }
            if jetzt.starts_with('"') && z.get(i) != Some(&'@') { aus.push(std::mem::take(&mut jetzt)); }
            continue;
        }
        if c.is_whitespace() {
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
        } else if c == '<' || c == '}' || c == ']' {
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
            aus.push(c.to_string());
        } else if c == '|' || (c == ':' && z.get(i + 1) == Some(&'|')) {
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
            let mut strich = String::new();
            while i < z.len() && (z[i] == '|' || z[i] == ':') {
                strich.push(z[i]);
                i += 1;
            }
            // `|dashed` -- aber `|d` ist ein Strich und eine Note
            if strich == "|" {
                let wort: String = z[i..].iter().take_while(|c| c.is_ascii_alphabetic()).collect();
                if let Some(s) = TAKTSTRICHE.iter().find(|s| s.1[1..] == *wort && wort.len() > 1) { strich = s.1.into(); i += wort.len(); }
            }
            aus.push(strich);
            continue;
        } else if c == '{' {
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
            jetzt.push(c);
        } else if c == '>' && !jetzt.ends_with('-') {
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
            jetzt.push(c);
        } else {
            jetzt.push(c);
        }
        i += 1;
    }
    if !jetzt.is_empty() { aus.push(jetzt); }
    aus
}

/// Die Zeile bis zum Kommentar (`%`), aber nicht in Anführungszeichen.
fn ohne_kommentar(zeile: &str) -> &str {
    let mut in_text = false;
    let mut vorige = ' ';
    for (i, c) in zeile.char_indices() {
        if c == '"' && vorige != '\\' { in_text = !in_text; }
        if c == '%' && !in_text { return &zeile[..i]; }
        vorige = if vorige == '\\' && c == '\\' { ' ' } else { c };
    }
    zeile
}

/// Ein Text in Anführungszeichen (`"..."`, darin `\"` und `\`).
pub fn text_lesen(k: &str, v: &str) -> Ergebnis<String> {
    let z: Vec<char> = v.chars().collect();
    if z.len() < 2 || z[0] != '"' || z[z.len() - 1] != '"' {
        return Err(format!("{}={} -- erwartet einen Text in Anfuehrungszeichen, etwa {}=\"...\"", k, v, k));
    }
    let mut aus = String::new();
    let mut i = 1;
    while i < z.len() - 1 {
        if z[i] == '\\' && i + 2 < z.len() { i += 1; }
        aus.push(z[i]);
        i += 1;
    }
    Ok(aus)
}

/// Ein Text für den Notentext: in Anführungszeichen, `"` und `\` maskiert.
pub fn text_schreiben(t: &str) -> String {
    format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Was hinter der Dauer einer Note steht: Haltebogen, Artikulation,
/// Legatobogen.
#[derive(Default)]
struct Zusatz {
    dauer: i64,
    bogen: bool,
    artikel: u64,
    finger: Vec<u8>,
    saiten: Vec<u8>,
    auf: u8,
    zu: u8,
}

/// Was hinter der Dauer steht, ab der Stelle `i` bis zum Ende des Worts.
fn zusatz_lesen(w: &str, z: &[char], mut i: usize, zs: &mut Zusatz) -> Ergebnis<()> {
    while i < z.len() {
        match z[i] {
            '~' => { zs.bogen = true; i += 1; }
            '(' => { zs.auf += 1; i += 1; }
            ')' => { zs.zu += 1; i += 1; }
            '-' => {
                if let Some(f) = z.get(i + 1).and_then(|c| c.to_digit(10)) {
                    if f > 5 { return Err(format!("'{}': Finger {} -- erwartet 0 bis 5", w, f)); }
                    zs.finger.push(f as u8);
                    i += 2;
                    continue;
                }
                if z.get(i + 1) == Some(&'s') && z.get(i + 2).is_some_and(|c| c.is_ascii_digit()) {
                    let n: String = z[i + 2..].iter().take_while(|c| c.is_ascii_digit()).collect();
                    let s = n.parse::<u8>().ok().filter(|s| *s <= 10).ok_or_else(|| format!("'{}': Saite {} -- erwartet 1 (die hoechste) bis 10", w, n))?;
                    zs.saiten.push(s);
                    i += 2 + n.len();
                    continue;
                }
                let rest: String = z[i + 1..].iter().collect();
                let Some((name, bit)) = ARTIKEL.iter().find(|(n, _)| rest.starts_with(n)) else {
                    return Err(format!("'{}': unbekannte Artikulation '-{}' -- erwartet -. -- -> -^ -fermata -tr -trem3 -mordent -prall -turn -gliss -breath (alle im Handbuch), einen Finger (-1) oder eine Saite (-s2)",
                        w, rest.chars().next().map(String::from).unwrap_or_default()));
                };
                zs.artikel |= bit;
                i += 1 + name.chars().count();
            }
            _ => {
                if (z[0].to_ascii_lowercase() == 'r' || z[0] == 's') && i == 1 && z[i].is_ascii_digit() {
                    return Err(format!("'{}': eine Pause hat keine Oktave", w));
                }
                return Err(format!("'{}': unerwartet '{}'", w, z[i..].iter().collect::<String>()));
            }
        }
    }
    Ok(())
}

/// Artikulation, Fingersatz und Saiten, wie sie im Notentext hinter der
/// Dauer stehen (`-.-1-s2`).
pub fn marken_lesen(text: &str) -> Ergebnis<(u64, Vec<u8>, Vec<u8>)> {
    let z: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut zs = Zusatz::default();
    zusatz_lesen(text, &z, 0, &mut zs)?;
    if zs.bogen || zs.auf > 0 || zs.zu > 0 {
        return Err(format!("'{}': hier stehen nur Artikulation und Fingersatz", text));
    }
    Ok((zs.artikel, zs.finger, zs.saiten))
}

/// Dasselbe als Text.
pub fn marken_text(e: &Element) -> String { marken_teil(e, true, true) }

/// Was davon am ersten bzw. letzten Teil einer Note steht.
fn marken_teil(e: &Element, erstes: bool, letztes: bool) -> String {
    let hier = e.artikel & (AN_ALLEN | if erstes { !AM_ENDE } else { 0 } | if letztes { AM_ENDE } else { 0 });
    let mut t = String::new();
    for (name, bit) in ARTIKEL { if hier & bit != 0 { t.push('-'); t.push_str(name); } }
    if erstes {
        for f in &e.finger { t.push_str(&format!("-{}", f)); }
        for s in &e.saiten { t.push_str(&format!("-s{}", s)); }
    }
    t
}

impl Stueck {
    pub fn neu() -> Stueck {
        Stueck {
            zaehler: 4, nenner: 4, taktbild: None, tonart: 0, schluessel: vec![Schluessel::Violin], linien: BTreeMap::new(), schluessel_wechsel: BTreeMap::new(), anweisungen: BTreeMap::new(), tempo: Tempo { zahl: 120.0, wert: None }, taktzahlen: false, seitenzahlen: false, versatz: BTreeMap::new(), programme: BTreeMap::new(), lautstaerken: BTreeMap::new(), panorama: BTreeMap::new(), umfaenge: BTreeMap::new(), fermate: 2.0, swing: false, stimmungen: BTreeMap::new(), geschrieben: false, mehrtaktpausen: false, griffbilder: false, griffe_hand: BTreeMap::new(), verbund: BTreeMap::new(), takte_je_zeile: 0, blatt: Default::default(), notennamen: None, leere_weg: false,
            stimmen: vec![Vec::new()], stimme: 0, grenzen: BTreeMap::new(), oktave: 4, dauer: PPQ, staerke: None,
            akkord: None, tuole: vec![], gruppen: 0, legato: vec![], vorschlag: None, wartend: None, kreuz: vec![],
            angaben: Default::default(), namen: BTreeMap::new(), lied: BTreeMap::new(), kurzer_strich: None,
        }
    }

    // ------------------------------------------------------------ Takte

    /// Der Takt, in dem `pos` liegt (eine Grenze gehört zum Takt danach).
    pub fn takt_an(&self, pos: i64) -> Takt {
        let (mut nr, mut zahl, mut start) = (0, 1, 0);
        let mut tl = GANZE * self.zaehler / self.nenner;
        let mut frei = self.taktbild == Some(Taktbild::Frei);
        // Die erste Hälfte eines geteilten Takts steht direkt davor.
        let mut haelfte = 0;
        for (&p, g) in self.grenzen.iter() {
            if g.takt.is_none() && g.kurz.is_none() { continue; }
            if p > pos || p < start { break; }
            let n = (p - start) / tl;
            nr += n;
            zahl += n;
            if n > 0 { haelfte = 0; }
            start = p;
            if let Some((z, n)) = g.takt { (tl, frei) = (GANZE * z / n, g.taktbild == Some(Taktbild::Frei)); }
            let Some(k) = g.kurz else { haelfte = 0; continue };
            // Ein Auftakt und eine zweite Hälfte enden mit dem vollen Takt.
            let hinten = !frei && (p == 0 && k < tl || haelfte + k == tl);
            if pos < p + k {
                return Takt { nr, start: p, laenge: k, versatz: if hinten { tl - k } else { 0 }, zahl: if hinten { zahl - 1 } else { zahl } };
            }
            nr += 1;
            if !hinten { zahl += 1; }
            haelfte = if hinten { 0 } else { k };
            start = p + k;
        }
        // Ein freier Takt ohne Strich geht bis ans Ende.
        if frei { tl = Some(self.laenge() - start).filter(|&l| l > 0).unwrap_or(tl); }
        let k = (pos - start).max(0) / tl;
        Takt { nr: nr + k, start: start + k * tl, laenge: tl, versatz: 0, zahl: zahl + k }
    }

    /// Ob an `pos` ein Takt beginnt.
    pub fn grenze(&self, pos: i64) -> bool { self.takt_an(pos).start == pos }

    /// Ob ein Takt so lang sein kann (der Notentext schreibt ihn als Bruch).
    pub fn kurz_moeglich(&self, k: i64) -> bool { (1..=1000).any(|n| k * n % GANZE == 0) }
    /// Ein Takt bei `pos`, der so lang ist, muss es sagen.
    pub fn eigene_laenge(&self, pos: i64, k: i64) -> bool { let (z, n) = self.taktart_an(pos); self.frei_an(pos) || k != GANZE * z / n }
    /// Ob an `pos` ein Takt beginnt, der kürzer ist als seine Taktart.
    pub fn kurz_an(&self, pos: i64) -> bool {
        let (z, n) = self.taktart_an(pos);
        !self.frei_an(pos) && self.grenzen.get(&pos).and_then(|g| g.kurz).is_some_and(|k| k < GANZE * z / n)
    }
    /// Die Länge des Auftakts (0: keiner).
    pub fn auftakt(&self) -> i64 { self.grenzen.get(&0).and_then(|g| g.kurz).filter(|_| self.kurz_an(0)).unwrap_or(0) }

    /// Alle Takte bis `ende` (mindestens einer). Nach einem Auftakt darf der
    /// letzte um dessen Länge kürzer sein.
    pub fn takte_bis(&self, ende: i64) -> Vec<Takt> {
        let mut aus = vec![self.takt_an(0)];
        while aus.last().unwrap().ende() < ende {
            let e = aus.last().unwrap().ende();
            aus.push(self.takt_an(e));
        }
        let auftakt = self.auftakt();
        if let Some(t) = aus.last_mut().filter(|t| auftakt > 0 && t.start > 0 && t.ende() - auftakt == ende) { t.laenge -= auftakt; }
        aus
    }

    /// Die Taktart, die bei `pos` gilt.
    pub fn taktart_an(&self, pos: i64) -> (i64, i64) {
        self.grenzen.range(..=pos).rev().find_map(|(_, g)| g.takt).unwrap_or((self.zaehler, self.nenner))
    }
    /// Der Schlüssel, der im System `s` bei `pos` gilt.
    pub fn schluessel_an(&self, s: usize, pos: i64) -> Schluessel {
        self.schluessel_wechsel.range((s, i64::MIN)..=(s, pos)).next_back().map(|(_, &k)| k)
            .unwrap_or_else(|| self.schluessel.get(s).copied().unwrap_or(Schluessel::Violin))
    }

    /// Den Schlüssel im System `s` ab `pos` setzen: am Anfang (oder in
    /// einem System ohne Noten) der erste, sonst ein Wechsel; einer, der
    /// nichts ändert, entfällt.
    pub fn schluessel_setzen(&mut self, s: usize, pos: i64, neu: Schluessel) {
        while self.schluessel.len() <= s { self.schluessel.push(Schluessel::Violin); }
        if pos == 0 || self.system_leer(s) {
            self.schluessel[s] = neu;
            return;
        }
        self.schluessel_wechsel.remove(&(s, pos));
        if self.schluessel_an(s, pos) != neu { self.schluessel_wechsel.insert((s, pos), neu); }
    }

    /// Die Tonart, die bei `pos` gilt.
    pub fn tonart_an(&self, pos: i64) -> i32 {
        self.grenzen.range(..=pos).rev().find_map(|(_, g)| g.tonart).unwrap_or(self.tonart)
    }

    /// Länge einer Stimme.
    pub fn laenge_von(&self, v: usize) -> i64 { self.stimmen.get(v).map(|s| s.iter().map(|e| e.dauer).sum()).unwrap_or(0) }
    /// Länge des Stücks: die längste Stimme.
    pub fn laenge(&self) -> i64 { (0..self.stimmen.len()).map(|v| self.laenge_von(v)).max().unwrap_or(0) }
    /// Noch keine Note in keiner Stimme.
    pub fn leer(&self) -> bool { self.stimmen.iter().all(|s| s.is_empty()) }
    /// Elemente aller Stimmen.
    pub fn anzahl(&self) -> usize { self.stimmen.iter().map(|s| s.len()).sum() }
    pub fn takte(&self) -> i64 { self.takte_bis(self.laenge()).len() as i64 }

    // ------------------------------------------------------------ Systeme

    /// Das System, in das gerade geschrieben wird (ab 0).
    pub fn system(&self) -> usize { self.stimme / MAX_STIMMEN }
    pub fn systeme(&self) -> usize { self.schluessel.len() }
    /// Die Stimmen eines Systems (Stellen in `stimmen`).
    pub fn stimmen_von(&self, s: usize) -> std::ops::Range<usize> { s * MAX_STIMMEN..(s + 1) * MAX_STIMMEN }
    fn system_leer(&self, s: usize) -> bool { self.stimmen_von(s).all(|v| self.stimmen.get(v).is_none_or(|e| e.is_empty())) }

    /// Die Stimme im aktuellen System wählen (ab 1).
    pub fn stimme_waehlen(&mut self, n: i64) -> Ergebnis<()> {
        if !(1..=MAX_STIMMEN as i64).contains(&n) {
            return Err(format!("Stimme {} -- erwartet 1 bis {}", n, MAX_STIMMEN));
        }
        if !self.tuole.is_empty() { return Err("voice= in einer offenen Triole -- erst '}'".into()); }
        self.vorschlag_pruefen("voice=")?;
        let v = self.system() * MAX_STIMMEN + n as usize - 1;
        while self.stimmen.len() <= v { self.stimmen.push(Vec::new()); }
        self.stimme = v;
        Ok(())
    }

    /// Das System wählen (ab 1), darin die erste Stimme; ein neues System
    /// bekommt den Violinschlüssel.
    pub fn system_waehlen(&mut self, n: i64) -> Ergebnis<()> {
        if !(1..=MAX_SYSTEME as i64).contains(&n) {
            return Err(format!("System {} -- erwartet 1 bis {}", n, MAX_SYSTEME));
        }
        if !self.tuole.is_empty() { return Err("staff= in einer offenen Triole -- erst '}'".into()); }
        self.vorschlag_pruefen("staff=")?;
        while self.schluessel.len() < n as usize { self.schluessel.push(Schluessel::Violin); }
        let v = (n as usize - 1) * MAX_STIMMEN;
        while self.stimmen.len() <= v { self.stimmen.push(Vec::new()); }
        self.stimme = v;
        Ok(())
    }

    /// Die nächsten Noten der Stimme stehen im System `n` (ab 1); das eigene
    /// System kehrt zurück. Ein neues System bekommt den Violinschlüssel.
    pub fn kreuz_waehlen(&mut self, n: i64) -> Ergebnis<()> {
        if !(1..=MAX_SYSTEME as i64).contains(&n) {
            return Err(format!("cross={} -- erwartet 1 bis {}", n, MAX_SYSTEME));
        }
        if self.vorschlag.is_some() { return Err("cross= in einem Vorschlag -- erst '}'".into()); }
        let s = n as usize - 1;
        while self.schluessel.len() <= s { self.schluessel.push(Schluessel::Violin); }
        let v = self.stimme;
        while self.kreuz.len() <= v { self.kreuz.push(None); }
        self.kreuz[v] = if s == self.system() { None } else { Some(s) };
        Ok(())
    }

    // ------------------------------------------------------------ Schreibweise

    /// Ein MIDI-Ton als geschriebener: die Stufen der Tonart (am Ende der
    /// aktuellen Stimme) zuerst, sonst Kreuze in Kreuz-Tonarten und Be in
    /// Be-Tonarten.
    pub fn schreibweise(&self, midi: i32) -> Ton {
        self.schreibweise_an(midi, self.system(), self.laenge_von(self.stimme))
    }

    /// Dasselbe in einem System an einer Stelle: unter dem Schlagzeugschlüssel
    /// ist die Zahl ein Instrument.
    pub fn schreibweise_an(&self, midi: i32, system: usize, pos: i64) -> Ton {
        if midi > 0 && self.schluessel_an(system, pos) == Schluessel::Schlagzeug { return trommel::ton(midi as u8); }
        self.schreibweise_in(midi, self.tonart_in(system, pos))
    }

    pub fn schreibweise_in(&self, midi: i32, tonart: i32) -> Ton {
        let pc = midi.rem_euclid(12);
        let mut wahl = None;
        for stufe in 0..7 {
            let a = tonart_alter(tonart, stufe);
            if (STAMM[stufe as usize] + a).rem_euclid(12) == pc { wahl = Some((stufe, a)); }
        }
        let (stufe, alter) = wahl.unwrap_or_else(|| {
            let kreuz = [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (5, 1), (6, 0)];
            let be = [(0, 0), (1, -1), (1, 0), (2, -1), (2, 0), (3, 0), (4, -1), (4, 0), (5, -1), (5, 0), (6, -1), (6, 0)];
            if tonart < 0 { be[pc as usize] } else { kreuz[pc as usize] }
        });
        let oktave = (midi - alter - STAMM[stufe as usize]).div_euclid(12) - 1;
        Ton { stufe, alter, oktave, zeigen: Zeigen::Regel, trommel: 0, hoeher: false }
    }

    // ------------------------------------------------------------ anhängen

    /// Ein Element anhängen; die Köpfe werden aufsteigend geordnet, ein Ton
    /// zweimal im selben Akkord zählt einmal.
    pub fn hinzu(&mut self, mut koepfe: Vec<Kopf>, dauer: i64) {
        koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen()));
        koepfe.dedup_by_key(|k| k.ton.klang());
        let mut e = Element::neu(koepfe, dauer);
        e.staerke = self.staerke.take();
        e.kreuz = self.kreuz.get(self.stimme).copied().flatten();
        // Jede Note (nicht die Fortsetzung eines Haltebogens) nimmt die
        // nächste wartende Silbe jeder Strophe ihrer Stimme.
        let v = self.stimme;
        if !e.koepfe.is_empty() && !e.fortsetzung_von(self.stimmen[v].last()) {
            for n in 0..MAX_STROPHEN {
                if let Some(s) = self.lied.get_mut(&(v, n)).and_then(|q| q.pop_front()) { e.silben.push((n, s)); }
            }
        }
        self.stimmen[v].push(e);
    }

    /// Liedtext für die nächsten Noten der aktuellen Stimme (Strophe ab 0).
    pub fn lied_hinzu(&mut self, strophe: u8, text: &str) {
        self.lied.entry((self.stimme, strophe)).or_default().extend(silben_lesen(text));
    }

    /// Eine Pause, die nur Zeit füllt.
    pub fn unsichtbar_hinzu(&mut self, dauer: i64) {
        let mut e = Element::neu(vec![], dauer);
        e.unsichtbar = true;
        self.stimmen[self.stimme].push(e);
    }

    /// Ein Element mit GESCHRIEBENER Dauer: in einer offenen Triole klingt
    /// es kürzer.
    fn notiert(&mut self, mut koepfe: Vec<Kopf>, z: &Zusatz, unsichtbar: bool, w: &str) -> Ergebnis<()> {
        if let Some((art, liste, _)) = self.vorschlag.as_mut() {
            if koepfe.is_empty() { return Err(format!("'{}' im Vorschlag -- dort stehen nur Noten und Akkorde", w)); }
            if z.auf > 0 || z.zu > 0 || z.artikel != 0 || z.bogen || !z.finger.is_empty() || !z.saiten.is_empty() {
                return Err(format!("'{}': eine Vorschlagsnote hat keine Boegen, keine Artikulation und keinen Fingersatz", w));
            }
            koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen()));
            koepfe.dedup_by_key(|k| k.ton.klang());
            liste.push(Vorschlag { koepfe, wert: z.dauer, schraeg: *art == "{grace/", nach: *art == "{after" });
            return Ok(());
        }
        let vorschlaege = match self.wartend.take() {
            Some((_, v)) if koepfe.is_empty() => {
                let _ = v;
                return Err(format!("'{}': ein Vorschlag steht vor einer Note, nicht vor einer Pause", w));
            }
            Some((_, v)) => v,
            None => Vec::new(),
        };
        let d = z.dauer;
        let (dauer, tuole) = match self.tuole.last() {
            Some(&(t, _)) => {
                if (d * t.soll) % t.ist != 0 {
                    return Err(format!("'{}': diese Dauer geht in einer {}:{}-Gruppe nicht auf", w, t.ist, t.soll));
                }
                (d * t.soll / t.ist, Some(t))
            }
            None => (d, None),
        };
        let v = self.stimme;
        while self.legato.len() <= v { self.legato.push(0); }
        let mut offen = self.legato[v];
        // Erst schließen, dann öffnen: `)(` und `()` auf einer Note führen
        // einen Bogen weiter, `(` und `)` um dieselbe Note gibt es nicht.
        if z.zu > offen {
            return Err(if z.auf > 0 && offen == 0 {
                format!("'{}': ein Legatobogen auf einer Note", w)
            } else {
                format!("'{}': ')' ohne '(' davor", w)
            });
        }
        offen -= z.zu;
        if offen + z.auf > MAX_LEGATO {
            return Err(format!("'{}': mehr als {} Legatoboegen ineinander", w, MAX_LEGATO));
        }
        offen += z.auf;
        let toene: std::collections::HashSet<i32> = koepfe.iter().map(|k| k.ton.klang()).collect();
        if z.saiten.len() > toene.len() { return Err(format!("'{}': mehr Saiten als Toene", w)); }
        if z.finger.len() > toene.len() {
            return Err(if toene.len() == 1 { format!("'{}': {} Finger fuer einen Ton", w, z.finger.len()) }
                       else { format!("'{}': {} Finger fuer {} Toene", w, z.finger.len(), toene.len()) });
        }
        if unsichtbar { self.unsichtbar_hinzu(dauer); } else { self.hinzu(koepfe, dauer); }
        self.legato[v] = offen;
        if let Some(e) = self.stimmen[v].last_mut() {
            e.tuole = tuole;
            e.artikel = z.artikel;
            e.finger = z.finger.clone();
            e.saiten = z.saiten.clone();
            e.legato_auf = z.auf;
            e.legato_zu = z.zu;
            e.vorschlaege = vorschlaege;
        }
        Ok(())
    }

    /// Eine Gruppe Vorschlagsnoten öffnen (`{grace`, durchgestrichen `{grace/`)
    /// oder Nachschläge zur Note davor (`{after`).
    fn vorschlag_auf(&mut self, w: &str) -> Ergebnis<()> {
        let art = VORSCHLAEGE.iter().find(|a| **a == w).unwrap_or(&VORSCHLAEGE[0]);
        if self.vorschlag.is_some() { return Err(format!("'{}': ein Vorschlag ist schon offen -- erst '}}'", w)); }
        if self.wartend.is_some() { return Err(format!("'{}': der Vorschlag davor hat noch keine Note", w)); }
        if w == "{after" && !self.stimmen.get(self.stimme).and_then(|s| s.last()).is_some_and(|e| !e.koepfe.is_empty()) {
            return Err("'{after': ein Nachschlag steht hinter einer Note".into());
        }
        self.vorschlag = Some((art, Vec::new(), self.dauer));
        Ok(())
    }

    /// Die Gruppe schließen: sie wartet auf die nächste Note der Stimme. Die
    /// Dauer gilt wieder wie vor der Gruppe.
    fn vorschlag_zu(&mut self) -> Ergebnis<()> {
        let (art, liste, dauer) = self.vorschlag.take().unwrap();
        if liste.is_empty() { return Err(format!("ein leerer Vorschlag '{} }}'", art)); }
        self.dauer = dauer;
        if art == "{after" {
            if let Some(e) = self.stimmen[self.stimme].last_mut() { e.vorschlaege.extend(liste); }
            return Ok(());
        }
        self.wartend = Some((self.stimme, liste));
        Ok(())
    }

    /// Kein Wechsel der Stimme, solange ein Vorschlag offen ist oder wartet.
    fn vorschlag_pruefen(&self, w: &str) -> Ergebnis<()> {
        if self.vorschlag.is_some() { return Err(format!("{} in einem Vorschlag -- erst '}}'", w)); }
        if self.wartend.is_some() { return Err(format!("{} nach einem Vorschlag -- erst die Note, zu der er gehoert", w)); }
        Ok(())
    }

    /// Eine Triole öffnen (`{3`, `{5:4`) oder ein Tremolo zwischen zwei Noten
    /// (`{trem3`).
    fn tuole_auf(&mut self, w: &str) -> Ergebnis<()> {
        let aussen = self.tuole.last().map(|t| t.0);
        if self.tuole.len() > 1 || aussen.is_some_and(|t| t.tremolo > 0) { return Err(format!("'{}': mehr als zwei Gruppen ineinander", w)); }
        let fehler = || format!("'{}' -- erwartet etwa {{3 oder {{5:4", w);
        let innen = &w[1..];
        let start = self.laenge_von(self.stimme);
        if let Some(n) = innen.strip_prefix("trem") {
            let tremolo = n.parse::<u8>().ok().filter(|n| (1..=3).contains(n))
                .ok_or_else(|| format!("'{}' -- ein Tremolo zwischen zwei Noten hat einen bis drei Striche: {{trem3 c4/2 e }}", w))?;
            if aussen.is_some() { return Err(format!("'{}' in einer Triole", w)); }
            self.gruppen += 1;
            self.tuole.push((Tuole { tremolo, ..Tuole::neu(2, 1, self.gruppen) }, start));
            return Ok(());
        }
        let (ist, soll) = match innen.split_once(':') {
            Some((a, b)) => (a.parse::<i64>().map_err(|_| fehler())?, b.parse::<i64>().map_err(|_| fehler())?),
            None => {
                let a = innen.parse::<i64>().map_err(|_| fehler())?;
                // in die nächst kleinere Zweierpotenz: 3 -> 2, 5..7 -> 4; 2 -> 3
                let soll = if a == 2 { 3 } else { let mut s = 1; while s * 2 < a { s *= 2; } s };
                (a, soll)
            }
        };
        if !(2..=64).contains(&ist) || !(1..=64).contains(&soll) || ist == soll {
            return Err(format!("'{}': {} in der Zeit von {} geht nicht", w, ist, soll));
        }
        self.gruppen += 1;
        let t = Tuole::neu(ist, soll, self.gruppen);
        self.tuole.push((aussen.map_or(t, |a| t.in_(a)), start));
        Ok(())
    }

    /// Eine Triole schließen.
    fn tuole_zu(&mut self) -> Ergebnis<()> {
        let Some((Tuole { tremolo, gruppe, .. }, start)) = self.tuole.pop() else { return Err("'}' ohne '{' davor".into()) };
        let ende = self.laenge_von(self.stimme);
        if tremolo > 0 {
            let e: Vec<&Element> = self.stimmen[self.stimme].iter().filter(|e| e.tuole.is_some_and(|t| t.gruppe == gruppe)).collect();
            if e.len() != 2 || e.iter().any(|x| x.koepfe.is_empty() || x.dauer != e[0].dauer || x.kreuz != e[0].kreuz) {
                return Err("ein Tremolo '{trem' hat zwei gleich lange Noten oder Akkorde in einem System".into());
            }
        }
        if ende == start { return Err("eine leere Triole '{}'".into()); }
        Ok(())
    }

    /// Ein Kopf mehr am letzten Element (`<chord/>` in MusicXML); `false`,
    /// wenn davor keine Note steht.
    pub fn zum_letzten(&mut self, k: Kopf) -> bool {
        let Some(e) = self.stimmen[self.stimme].last_mut() else { return false };
        if e.koepfe.is_empty() { return false; }
        e.koepfe.push(k);
        e.koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen()));
        e.koepfe.dedup_by_key(|k| k.ton.klang());
        true
    }

    /// Eine neue Nummer für eine Triolen-Gruppe (MusicXML).
    pub fn neue_gruppe(&mut self) -> u32 {
        self.gruppen += 1;
        self.gruppen
    }

    /// Die Stärke für das nächste Element (MusicXML).
    pub fn staerke_setzen(&mut self, s: u8) { self.staerke = Some(s); }

    /// Ticks aus Vierteln, mit der Prüfung, dass es sich schreiben lässt.
    pub fn ticks(beats: f64) -> Ergebnis<i64> {
        if !beats.is_finite() || beats <= 0.0 || beats > 100_000.0 {
            return Err(format!("Dauer {} -- erwartet mehr als 0 Viertel", beats));
        }
        let t = (beats * PPQ as f64).round() as i64;
        if (t as f64 - beats * PPQ as f64).abs() > 1e-6 || t % KUERZESTE != 0 {
            return Err(format!("Dauer {} Viertel laesst sich nicht in Vierundsechzigsteln schreiben", beats));
        }
        Ok(t)
    }

    // ------------------------------------------------------------ Anweisungen

    /// Ein Wort wie `"Am7"` mit `@2` dahinter: das Wort und der Tick, an dem
    /// es steht (die Stelle der aktuellen Stimme, dazu die Schläge hinter `@`).
    fn wort_stelle<'a>(&self, w: &'a str) -> Ergebnis<(&'a str, i64)> {
        let pos = self.laenge_von(self.stimme);
        let Some(i) = w.rfind('@').filter(|&i| !w.ends_with('"') && i > 0) else { return Ok((w, pos)) };
        let b: f64 = w[i + 1..].parse().ok().filter(|b: &f64| b.is_finite() && (0.0..=100_000.0).contains(b))
            .ok_or_else(|| format!("'{}' -- hinter @ stehen Schlaege (Viertel), etwa @2", w))?;
        Ok((&w[..i], pos + stelle(b)))
    }

    /// Was an der Stelle `pos` des Systems `s` steht, zum Ändern.
    pub fn anweisung(&mut self, s: usize, pos: i64) -> &mut Anweisung { self.anweisungen.entry((s, pos)).or_default() }

    /// Eine Gabel beginnen oder beenden; eine neue beendet die davor selbst.
    pub fn gabel_setzen(&mut self, s: usize, pos: i64, g: Gabel) {
        let a = self.anweisung(s, pos);
        if g != Gabel::Ende || a.gabel.is_none() { a.gabel = Some(g); }
    }

    /// Eine Oktavierung oder das Pedal setzen; was endet, weicht dem, was an
    /// derselben Stelle beginnt.
    pub fn oktave_setzen(&mut self, s: usize, pos: i64, n: i32) {
        let a = self.anweisung(s, pos);
        if n != 0 || a.oktave.is_none() { a.oktave = Some(n); }
    }
    pub fn pedal_setzen(&mut self, s: usize, pos: i64, unten: bool) {
        let a = self.anweisung(s, pos);
        if unten || a.pedal.is_none() { a.pedal = Some(unten); }
    }

    /// Um wie viele Oktaven das System `s` bei `pos` höher klingt, als es
    /// dasteht.
    pub fn oktave_an(&self, s: usize, pos: i64) -> i32 {
        self.anweisungen.range((s, i64::MIN)..=(s, pos)).rev().find_map(|(_, a)| a.oktave).unwrap_or(0)
    }

    /// Die Oktavierungen eines Systems (von, bis, Oktaven), jede bis zur
    /// nächsten Angabe oder zum Schluss.
    pub fn oktaven(&self, s: usize) -> Vec<(i64, i64, i32)> {
        self.spannen(s, |a| a.oktave).into_iter().filter(|o| o.2 != 0).collect()
    }
    /// Wann das Pedal in einem System getreten ist (von, bis).
    pub fn pedale(&self, s: usize) -> Vec<(i64, i64)> {
        self.spannen(s, |a| a.pedal).into_iter().filter(|p| p.2).map(|p| (p.0, p.1)).collect()
    }
    fn spannen<T: Copy>(&self, s: usize, was: impl Fn(&Anweisung) -> Option<T>) -> Vec<(i64, i64, T)> {
        let z: Vec<(i64, T)> = self.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)).filter_map(|(&(_, p), a)| was(a).map(|x| (p, x))).collect();
        (0..z.len()).map(|i| (z[i].0, z.get(i + 1).map(|n| n.0).unwrap_or(i64::MAX).min(self.laenge()), z[i].1)).filter(|q| q.1 > q.0).collect()
    }

    /// Enden weglassen, die sich von selbst ergeben (eine Gabel an einer
    /// Stärke, alles am Schluss) -- MusicXML nennt jedes.
    pub fn enden_kuerzen(&mut self) {
        let laenge = self.laenge();
        let tempi: Vec<i64> = self.anweisungen.iter().filter(|a| a.1.tempo.is_some()).map(|a| a.0 .1).collect();
        for s in 0..self.systeme() {
            let dyn_ = self.staerken_von(s);
            for (&(_, p), a) in self.anweisungen.range_mut((s, i64::MIN)..=(s, i64::MAX)) {
                if a.gabel == Some(Gabel::Ende) && (p >= laenge || dyn_.contains_key(&p)) { a.gabel = None; }
                if (p >= laenge || tempi.contains(&p)) && a.ueber.as_deref() == Some(STRICHE) { a.ueber = None; }
                if p >= laenge && a.unter.as_deref() == Some(STRICHE) { a.unter = None; }
                if p >= laenge && a.oktave == Some(0) { a.oktave = None; }
                if p >= laenge && a.pedal == Some(false) { a.pedal = None; }
            }
        }
        self.anweisungen.retain(|_, a| *a != Anweisung::default());
        if !tempi.is_empty() { self.tempo.wert = self.tempo.wert.filter(|w| *w != PPQ); }
    }

    /// Die Gabeln eines Systems: jede reicht bis zum nächsten Zeichen dafür
    /// (`!end`, eine neue Gabel), zur nächsten Stärke oder bis zum Schluss.
    pub fn gabeln(&self, s: usize) -> Vec<GabelSpanne> {
        let dyn_ = self.staerken_von(s);
        let zeichen: Vec<(i64, Gabel)> = self.anweisungen.range((s, i64::MIN)..=(s, i64::MAX))
            .filter_map(|(&(_, p), a)| a.gabel.map(|g| (p, g))).collect();
        let mut aus = Vec::new();
        for (i, &(von, g)) in zeichen.iter().enumerate() {
            if g == Gabel::Ende { continue; }
            let naechstes = zeichen.get(i + 1).map(|z| z.0).unwrap_or(i64::MAX);
            let d = dyn_.range(von + 1..).next().map(|(&p, _)| p).unwrap_or(i64::MAX);
            let bis = naechstes.min(d).min(self.laenge());
            if bis > von { aus.push(GabelSpanne { von, bis, lauter: matches!(g, Gabel::Cresc | Gabel::CrescWort), wort: matches!(g, Gabel::CrescWort | Gabel::DimWort), ziel: dyn_.get(&bis).copied() }); }
        }
        aus
    }

    /// Wo in einem System eine Stärke steht (irgendeine seiner Stimmen).
    pub fn staerken_von(&self, s: usize) -> BTreeMap<i64, u8> {
        let mut aus = BTreeMap::new();
        for v in self.stimmen_von(s) {
            let mut p = 0;
            for e in self.stimmen.get(v).map(|s| s.as_slice()).unwrap_or(&[]) {
                if let Some(st) = e.staerke { aus.insert(p, staerke_klang(st, 0).0); }
                p += e.dauer;
            }
        }
        aus
    }

    /// Die Anweisungen eines Systems als Notentext: je Stimme der Tick, an dem
    /// sie stehen, und der Text. Getragen von der ersten Stimme mit einer
    /// Grenze zwischen Elementen an der Stelle, sonst von der ersten mit `@`.
    fn anweisungen_text(&self, s: usize, volle: &[usize]) -> Vec<(usize, i64, String)> {
        let mut aus = Vec::new();
        for (&(_, pos), a) in self.anweisungen.range((s, i64::MIN)..=(s, i64::MAX)) {
            let grenze_vor = |v: usize| {
                let mut p = 0;
                for e in &self.stimmen[v] { if p + e.dauer > pos { break; } p += e.dauer; }
                p
            };
            let v = volle.iter().copied().find(|&v| grenze_vor(v) == pos).or(volle.first().copied());
            let p = v.map(grenze_vor).unwrap_or(0);
            let genau = |d: i64| { let v = viertel(d); if stelle(v.parse().unwrap_or(0.0)) == d { v } else { zahl(d as f64 / PPQ as f64) } };
            let an = if pos > p { format!("@{}", genau(pos - p)) } else { String::new() };
            aus.push((v.unwrap_or(s * MAX_STIMMEN), p, a.text(&an)));
        }
        aus
    }

    // ------------------------------------------------------------ Grenzen

    /// Die Stelle der aktuellen Stimme muss ein Taktanfang sein.
    fn an_grenze(&mut self, w: &str) -> Ergebnis<i64> {
        let pos = self.laenge_von(self.stimme);
        let t = self.takt_an(pos);
        if pos > 0 && self.laenge() == pos && self.frei_an(pos - 1) {
            // (wer zuerst schreibt, sagt, wo ein freier Takt endet)
            let start = self.takt_an(pos - 1).start;
            self.grenzen.entry(start).or_default().kurz = Some(pos - start);
        }
        if t.start != pos {
            let fehler = format!("{} in Takt {}: der Takt hat erst {} von {} Vierteln",
                if w == "|" { "Taktstrich".to_string() } else { format!("'{}'", w) },
                t.zahl, viertel(pos - t.start), viertel(t.laenge));
            // Nach einem Auftakt ist der Takt am Schluss (oder am Ende einer
            // Wiederholung) um ihn kürzer. Ein einfacher Strich prüft nur --
            // geht es danach weiter, war es doch ein Fehler.
            let auftakt = self.auftakt();
            if auftakt == 0 || t.start == 0 || t.ende() - pos != auftakt || t.versatz > 0 || self.laenge() > pos { return Err(fehler); }
            if w == "|" { self.kurzer_strich = Some((self.stimme, pos, fehler)); }
            else { self.grenzen.entry(t.start).or_default().kurz = Some(pos - t.start); self.kurzer_strich = None; }
        }
        Ok(pos)
    }

    /// Ein Taktstrich: `|`, `||`, `|:`, `:|`, `:|:`, `|dashed` ...
    fn taktstrich(&mut self, w: &str) -> Ergebnis<()> {
        let pos = self.an_grenze(w)?;
        match w {
            "|" => {}
            w if TAKTSTRICHE.iter().any(|s| s.1 == w) => self.grenzen.entry(pos).or_default().strich = TAKTSTRICHE.iter().find(|s| s.1 == w).unwrap().0,
            "|:" => self.grenzen.entry(pos).or_default().auf = true,
            ":|" | ":|:" => {
                if pos == 0 { return Err(format!("'{}' am Anfang des Stuecks", w)); }
                let g = self.grenzen.entry(pos).or_default();
                g.zu = true;
                if w == ":|:" { g.auf = true; }
            }
            _ => return Err(format!("'{}' -- erwartet |, ||, |:, :|, :|:, |final, |dashed, |dotted oder |hidden", w)),
        }
        Ok(())
    }

    /// Segno, Coda, Zur Coda, Fine, D.C., D.S. an der Grenze der aktuellen
    /// Stimme.
    fn marke(&mut self, w: &str) -> Ergebnis<()> {
        let pos = self.an_grenze(w)?;
        if pos == 0 && !matches!(w, "segno" | "coda") {
            return Err(format!("'{}' am Anfang des Stuecks -- es gehoert ans Ende eines Takts", w));
        }
        if matches!(w, "dc" | "ds") {
            if let Some((&p, _)) = self.grenzen.iter().find(|(&p, g)| g.sprung.is_some() && p != pos) {
                return Err(format!("'{}': das Stueck springt schon bei Schlag {} zurueck -- nur ein D.C. oder D.S.", w, viertel(p)));
            }
            if w == "ds" && !self.grenzen.range(..pos).any(|(_, g)| g.segno) {
                return Err("'ds' ohne 'segno' davor -- D.S. springt zum Segno".into());
            }
        }
        let g = self.grenzen.entry(pos).or_default();
        match w {
            "segno" => g.segno = true,
            "coda" => g.coda = true,
            "tocoda" => g.zur_coda = true,
            "fine" => g.fine = true,
            "dc" => g.sprung = Some(Sprung::DaCapo),
            _ => g.sprung = Some(Sprung::DalSegno),
        }
        Ok(())
    }

    /// Takt- oder Tonartwechsel an der Stelle der aktuellen Stimme.
    fn wechsel(&mut self, k: &str, takt: Option<Taktart>, tonart: Option<i32>) -> Ergebnis<()> {
        let (takt, bild) = match takt { Some((t, b)) => (Some(t), b), None => (None, None) };
        if self.leer() {
            if let Some((a, b)) = takt { (self.zaehler, self.nenner, self.taktbild) = (a, b, bild); }
            if let Some(t) = tonart { self.tonart = t; }
            return Ok(());
        }
        let pos = self.an_grenze(&format!("{}=", k))?;
        let gleich = takt.is_none_or(|t| t == self.taktart_an(pos)) && tonart.is_none_or(|t| t == self.tonart_an(pos));
        if gleich { return Ok(()); }
        if pos == 0 {
            return Err(format!("{}= steht am Anfang nur vor der ersten Note", k));
        }
        if takt.is_some() && self.laenge() > pos {
            return Err(format!("{}= an Schlag {}: eine andere Stimme reicht schon weiter -- den Taktwechsel in der Stimme schreiben, die zuerst kommt",
                k, viertel(pos)));
        }
        let g = self.grenzen.entry(pos).or_default();
        if takt.is_some() { (g.takt, g.taktbild) = (takt, bild); }
        if tonart.is_some() { g.tonart = tonart; }
        Ok(())
    }

    /// Der Takt an der Stelle der aktuellen Stimme dauert `k` Ticks.
    fn kurz_setzen(&mut self, k: i64) -> Ergebnis<()> {
        let pos = self.an_grenze("partial=")?;
        if self.grenzen.get(&pos).and_then(|g| g.kurz) == Some(k) { return Ok(()); }
        let voll = self.takt_an(pos).laenge;
        if k == voll { return Ok(()); }
        if self.laenge() > pos {
            return Err(format!("partial= an Schlag {}: eine andere Stimme reicht schon weiter -- es steht in der Stimme, die zuerst kommt", viertel(pos)));
        }
        self.grenzen.entry(pos).or_default().kurz = Some(k);
        Ok(())
    }

    // ------------------------------------------------------------ lesen

    /// Notentext lesen und anhängen (Form in docs/intern/entwurf-modul-notensatz.md).
    pub fn lesen(&mut self, text: &str) -> Ergebnis<()> {
        for zeile in text.lines() {
            for wort in woerter(ohne_kommentar(zeile)) {
                self.wort(&wort)?;
                if self.kurzer_strich.as_ref().is_some_and(|k| self.laenge_von(k.0) > k.1) { return Err(self.kurzer_strich.take().unwrap().2); }
            }
        }
        if self.akkord.take().is_some() {
            return Err("ein Akkord ist nicht geschlossen -- es fehlt '>'".into());
        }
        if !std::mem::take(&mut self.tuole).is_empty() {
            return Err("eine Triole ist nicht geschlossen -- es fehlt '}'".into());
        }
        if self.vorschlag.take().is_some() {
            return Err("ein Vorschlag ist nicht geschlossen -- es fehlt '}'".into());
        }
        if self.wartend.take().is_some() {
            return Err("ein Vorschlag ohne Note danach".into());
        }
        Ok(())
    }

    fn wort(&mut self, w: &str) -> Ergebnis<()> {
        if self.akkord.is_some() {
            return self.im_akkord(w);
        }
        if w == "<" {
            self.akkord = Some(Vec::new());
            return Ok(());
        }
        if w.starts_with('>') {
            return Err(format!("'{}' ohne '<' davor", w));
        }
        if VORSCHLAEGE.contains(&w) { return self.vorschlag_auf(w); }
        if w == "}" && self.vorschlag.is_some() { return self.vorschlag_zu(); }
        if self.vorschlag.is_some() && (w.starts_with('{') || w.starts_with('|') || w.starts_with(":|") || w == "R"
            || w.contains('=') || w.starts_with('[') || w == "]" || w.starts_with('!') || w.starts_with('"')) {
            return Err(format!("'{}' in einem Vorschlag -- dort stehen nur Noten und Akkorde, dann '}}'", w));
        }
        if w.starts_with('{') { return self.tuole_auf(w); }
        if w == "}" { return self.tuole_zu(); }
        if w.starts_with('|') || w.starts_with(":|") { return self.taktstrich(w); }
        if let Some(n) = w.strip_prefix('[') {
            let n = durchgaenge_lesen(n)
                .ok_or_else(|| format!("'{}' -- erwartet [1 bis [9, auch [1,2 oder [1-3 (Klammer fuer die Wiederholung)", w))?;
            let pos = self.an_grenze(w)?;
            self.grenzen.entry(pos).or_default().volta = Some(n);
            return Ok(());
        }
        if let Some(n) = w.strip_prefix('x').filter(|n| n.len() == 1).and_then(|n| n.parse::<u8>().ok()) {
            let pos = self.laenge_von(self.stimme);
            if !(2..=9).contains(&n) { return Err(format!("'{}' -- erwartet x2 bis x9 (so oft erklingt die Stelle)", w)); }
            return match self.grenzen.get_mut(&pos).filter(|g| g.zu) {
                Some(g) => { g.mal = if n == 2 { 0 } else { n }; Ok(()) }
                None => Err(format!("'{}' ohne ':|' davor", w)),
            };
        }
        if w == "]" {
            let pos = self.an_grenze(w)?;
            self.grenzen.entry(pos).or_default().volta_zu = true;
            return Ok(());
        }
        if MARKEN.contains(&w) { return self.marke(w); }
        if w == "break" || w == "pagebreak" {
            let pos = self.an_grenze(w)?;
            if pos == 0 { return Err(format!("'{}' am Anfang des Stuecks -- es steht zwischen zwei Takten", w)); }
            self.grenzen.entry(pos).or_default().umbruch = if w == "break" { 1 } else { 2 };
            return Ok(());
        }
        if let Some(v) = w.strip_prefix("voice=") {
            let n: i64 = v.parse().map_err(|_| format!("voice={} -- erwartet 1 bis {}", v, MAX_STIMMEN))?;
            return self.stimme_waehlen(n);
        }
        if let Some(v) = w.strip_prefix("cross=") {
            let n: i64 = v.parse().map_err(|_| format!("cross={} -- erwartet 1 bis {}", v, MAX_SYSTEME))?;
            return self.kreuz_waehlen(n);
        }
        if let Some(v) = w.strip_prefix("staff=") {
            let n: i64 = v.parse().map_err(|_| format!("staff={} -- erwartet 1 bis {}", v, MAX_SYSTEME))?;
            return self.system_waehlen(n);
        }
        if w.starts_with('"') {
            let (wort, pos) = self.wort_stelle(w)?;
            let t = text_lesen("chord", wort).ok().filter(|t| !t.trim().is_empty())
                .ok_or_else(|| format!("'{}' -- erwartet ein Akkordsymbol, etwa \"Am7\"", w))?;
            let s = self.system();
            self.anweisung(s, pos).akkord = Some(t);
            return Ok(());
        }
        if let Some((k, v)) = w.split_once('=') {
            return self.kopf(k, v);
        }
        let vorn = w.split('@').next().unwrap_or("");
        if vorn == "ped" || vorn == "pedoff" || OKTAVEN.iter().any(|o| o.0 == vorn) {
            if self.vorschlag.is_some() { return Err(format!("'{}' in einem Vorschlag -- dort stehen nur Noten und Akkorde, dann '}}'", w)); }
            let (_, pos) = self.wort_stelle(w)?;
            let s = self.system();
            match OKTAVEN.iter().find(|o| o.0 == vorn) {
                Some(o) => self.oktave_setzen(s, pos, o.1),
                None => self.pedal_setzen(s, pos, vorn == "ped"),
            }
            return Ok(());
        }
        if let Some(s) = w.strip_prefix('!') {
            let (wort, pos) = self.wort_stelle(w)?;
            if let Some(g) = GABELN.iter().find(|g| g.0 == wort).map(|g| g.1) {
                let sys = self.system();
                self.gabel_setzen(sys, pos, g);
                return Ok(());
            }
            let st = staerke_lesen(s)
                .ok_or_else(|| format!("unbekannte Staerke '{}' -- erwartet !ppp !pp !p !mp !mf !f !ff !fff, !sf !sfz !fp !sfp, !cresc, !dim oder !end", w))?;
            self.staerke = Some(st);
            return Ok(());
        }
        if w == "R" {
            if !self.tuole.is_empty() { return Err("R in einer Triole -- erst '}'".into()); }
            if self.wartend.is_some() { return Err("R nach einem Vorschlag -- ein Vorschlag steht vor einer Note".into()); }
            let pos = self.laenge_von(self.stimme);
            let t = self.takt_an(pos);
            // (im letzten Takt nach einem Auftakt nur so weit wie die anderen)
            let kurz = t.ende() - self.auftakt();
            let ende = if self.auftakt() > 0 && t.start > 0 && kurz > pos && self.laenge() == kurz { kurz } else { t.ende() };
            self.hinzu(Vec::new(), ende - pos);
            return Ok(());
        }
        if w == "sim" {
            if !self.tuole.is_empty() { return Err("sim in einer Triole -- erst '}'".into()); }
            if self.wartend.is_some() { return Err("sim nach einem Vorschlag -- ein Vorschlag steht vor einer Note".into()); }
            let pos = self.laenge_von(self.stimme);
            let t = self.takt_an(pos);
            if t.start != pos { return Err("sim mitten im Takt -- es steht fuer einen ganzen".into()); }
            if pos == 0 || self.takt_an(pos - 1).laenge != t.laenge { return Err("sim ohne einen gleich langen Takt davor".into()); }
            self.hinzu(Vec::new(), t.laenge);
            if let Some(e) = self.stimmen[self.stimme].last_mut() { e.artikel = WIE_DAVOR; }
            return Ok(());
        }
        let z: Vec<char> = w.chars().collect();
        let erstes = z[0].to_ascii_lowercase();
        if (erstes == 'r' || z[0] == 's') && trommel::lesen(&z).is_none() {
            let zs = self.dauer_lesen(w, &z, 1)?;
            if zs.bogen { return Err(format!("'{}': eine Pause hat keinen Haltebogen", w)); }
            if zs.auf > 0 || zs.zu > 0 { return Err(format!("'{}': eine Pause hat keinen Legatobogen", w)); }
            if zs.artikel & !FERMATE != 0 || !zs.finger.is_empty() || !zs.saiten.is_empty() || (z[0] == 's' && zs.artikel != 0) {
                return Err(format!("'{}': an einer Pause steht nur eine Fermate (-fermata)", w));
            }
            return self.notiert(Vec::new(), &zs, z[0] == 's', w);
        }
        let (ton, i) = self.ton_lesen(w, &z)?;
        let zs = self.dauer_lesen(w, &z, i)?;
        self.notiert(vec![Kopf { ton, bogen: zs.bogen }], &zs, false, w)
    }

    /// Ein Wort zwischen `<` und `>`: ein Ton (mit `~`), oder das Ende.
    fn im_akkord(&mut self, w: &str) -> Ergebnis<()> {
        let z: Vec<char> = w.chars().collect();
        if z[0] == '>' {
            let koepfe = self.akkord.take().unwrap();
            if koepfe.is_empty() { return Err("ein leerer Akkord '<>'".into()); }
            let zs = self.dauer_lesen(w, &z, 1)?;
            let koepfe = koepfe.into_iter().map(|k| Kopf { ton: k.ton, bogen: k.bogen || zs.bogen }).collect();
            return self.notiert(koepfe, &zs, false, w);
        }
        if w == "<" || w.starts_with('|') || w.starts_with(":|") || w == "}" || w == "]" || w.starts_with('{')
            || w.starts_with('[') || w.contains('=') || w.starts_with('!') || w.starts_with('"')
            || (z[0].to_ascii_lowercase() == 'r' || z[0] == 's') && trommel::lesen(&z).is_none() {
            return Err(format!("'{}' im Akkord -- dort stehen nur Toene, dann '>' mit der Dauer", w));
        }
        let (ton, mut i) = self.ton_lesen(w, &z)?;
        let mut bogen = false;
        if i < z.len() && z[i] == '~' { bogen = true; i += 1; }
        if i < z.len() {
            return Err(format!("'{}': unerwartet '{}' -- die Dauer steht hinter '>'", w, z[i..].iter().collect::<String>()));
        }
        self.akkord.as_mut().unwrap().push(Kopf { ton, bogen });
        Ok(())
    }

    /// Tonname, Vorzeichen, Oktave; liefert die Stelle dahinter.
    fn ton_lesen(&mut self, w: &str, z: &[char]) -> Ergebnis<(Ton, usize)> {
        if let Some((m, n)) = trommel::lesen(z) {
            if self.schluessel_an(self.system(), self.laenge_von(self.stimme)) != Schluessel::Schlagzeug {
                return Err(format!("'{}' ist Schlagzeug -- davor clef=percussion", w));
            }
            return Ok((trommel::ton(m), n));
        }
        let stufe = match z[0].to_ascii_lowercase() {
            'h' => 6,
            c => NAMEN.iter().position(|&n| n == c).map(|p| p as i32)
                .ok_or_else(|| format!("'{}' ist weder Note noch Pause -- erwartet etwa c4/4, r/8, <c4 e g>/2 oder |", w))?,
        };
        let mut i = 1;
        let mut alter = 0;
        let mut aufloesung = false;
        while i < z.len() && matches!(z[i], '#' | 'b' | 'n') {
            match z[i] { '#' => alter += 1, 'b' => alter -= 1, _ => aufloesung = true }
            i += 1;
        }
        if !(-2..=2).contains(&alter) {
            return Err(format!("'{}': hoechstens zwei Vorzeichen", w));
        }
        if aufloesung && alter != 0 {
            return Err(format!("'{}': n (Aufloesung) passt nicht zu # oder b", w));
        }
        let hoeher = z.get(i) == Some(&'+');
        i += hoeher as usize;
        let anfang = i;
        while i < z.len() && z[i].is_ascii_digit() { i += 1; }
        if i > anfang {
            let o: i32 = z[anfang..i].iter().collect::<String>().parse().unwrap_or(99);
            if o > 9 { return Err(format!("'{}': Oktave {} -- erwartet 0 bis 9", w, o)); }
            self.oktave = o;
        }
        let mut zeigen = if aufloesung { Zeigen::Immer } else { Zeigen::Regel };
        if let Some('!' | '?') = z.get(i) {
            zeigen = if z[i] == '!' { Zeigen::Immer } else { Zeigen::Klammer };
            i += 1;
        }
        let ton = Ton { stufe, alter, oktave: self.oktave, zeigen, trommel: 0, hoeher };
        if !(0..=127).contains(&ton.midi()) {
            return Err(format!("'{}' liegt ausserhalb von MIDI 0 bis 127", w));
        }
        Ok((ton, i))
    }

    /// `/n`, Punkte, dann in beliebiger Folge `~`, Artikulation (`-.` `--`
    /// `->` `-^` `-fermata` `-tr` `-arp`), Fingersatz (`-1`) und Legatobogen
    /// (`(` `)`) ab der Stelle `i`;
    /// danach muss das Wort zu Ende sein.
    fn dauer_lesen(&mut self, w: &str, z: &[char], mut i: usize) -> Ergebnis<Zusatz> {
        if i < z.len() && z[i] == '/' {
            i += 1;
            let a = i;
            while i < z.len() && z[i].is_ascii_digit() { i += 1; }
            let n: i64 = z[a..i].iter().collect::<String>().parse().unwrap_or(0);
            if ![1, 2, 4, 8, 16, 32, 64].contains(&n) {
                return Err(format!("'{}': Dauer /{} -- erwartet /1 /2 /4 /8 /16 /32 oder /64",
                    w, z[a..i].iter().collect::<String>()));
            }
            self.dauer = GANZE / n;
        }
        // Punkte gelten nur fuer diese Note; die naechste ohne Dauer nimmt
        // wieder den Grundwert.
        let mut grund = self.dauer;
        let mut d = grund;
        let mut punkte = 0;
        while i < z.len() && z[i] == '.' {
            grund /= 2;
            d += grund;
            punkte += 1;
            i += 1;
        }
        if punkte > 2 || grund < KUERZESTE {
            return Err(format!("'{}': so viele Punkte gehen nicht", w));
        }
        let mut zs = Zusatz { dauer: d, ..Default::default() };
        zusatz_lesen(w, z, i, &mut zs)?;
        Ok(zs)
    }

    pub(crate) fn kopf(&mut self, k: &str, v: &str) -> Ergebnis<()> {
        match k {
            "time" => {
                let t = crate::taktart::lesen(v)?;
                self.wechsel(k, Some(t), None)?;
            }
            "key" => {
                let t = tonart_lesen(v)?;
                self.wechsel(k, None, Some(t))?;
            }
            "partial" => {
                let k = v.split_once('/').and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)))
                    .filter(|&(a, b)| a > 0 && b > 0 && a <= 1000 && b <= 1000 && GANZE * a % b == 0).map(|(a, b)| GANZE * a / b)
                    .ok_or_else(|| format!("partial={} -- erwartet die Laenge des Takts, etwa partial=1/4", v))?;
                self.kurz_setzen(k)?;
            }
            "clef" => {
                // vor der ersten Note der Schlüssel des Systems, danach ein
                // Wechsel an der Stelle der Stimme (auch mitten im Takt)
                let neu = Schluessel::lesen(v)?;
                let pos = self.laenge_von(self.stimme);
                let s = self.system();
                if pos > 0 && (neu == Schluessel::Tab) != self.tab(s) {
                    return Err(format!("clef={} -- eine Tabulatur ist ein eigenes System: clef=tab steht vor der ersten Note", v));
                }
                self.schluessel_setzen(s, pos, neu);
            }
            "tempo" => {
                let (wort, pos) = self.wort_stelle(v)?;
                self.tempo_ab(pos, Tempo::lesen(wort)?)?;
            }
            "above" | "below" => {
                let (wort, pos) = self.wort_stelle(v)?;
                let t = if wort == "end" { STRICHE.to_string() } else { text_lesen(k, wort)? };
                let t = match ohne_striche(&t) { ("", true) => STRICHE.to_string(), (w, true) => format!("{} {}", w, STRICHE), _ => t };
                let s = self.system();
                let a = self.anweisung(s, pos);
                *(if k == "above" { &mut a.ueber } else { &mut a.unter }) = Some(t).filter(|t| !t.trim().is_empty());
            }
            "fig" => {
                let (wort, pos) = self.wort_stelle(v)?;
                let f = crate::generalbass::lesen(&text_lesen(k, wort)?)?;
                let s = self.system();
                self.anweisung(s, pos).figuren = Some(f);
            }
            "mark" => {
                let t = text_lesen(k, v)?;
                let pos = self.an_grenze("mark=")?;
                self.grenzen.entry(pos).or_default().probe = Some(t).filter(|t| !t.trim().is_empty());
            }
            // Mit diesem System beginnt ein Instrument.
            "part" => {
                let t = text_lesen(k, v)?.trim().to_string();
                let s = self.system();
                if t.is_empty() { self.namen.remove(&s); } else { self.namen.entry(s).or_default().name = t; }
            }
            "abbr" => {
                let t = text_lesen(k, v)?.trim().to_string();
                let s = self.system();
                self.namen.get_mut(&s).ok_or_else(|| format!("abbr={} ohne part= -- die Abkuerzung gehoert zu einem Instrument", v))?.kurz = t;
            }
            "group" => {
                let n = v.parse::<usize>().ok().filter(|n| (1..=MAX_SYSTEME).contains(n))
                    .ok_or_else(|| format!("group={} -- erwartet, wie viele Instrumente ab diesem eine Klammer haben", v))?;
                let s = self.system();
                if n == 1 { self.verbund.remove(&s); } else { self.verbund.insert(s, n); }
            }
            "frames" => self.griffbilder = match v {
                "on" => true,
                "off" => false,
                _ => return Err(format!("frames={} -- erwartet on oder off", v)),
            },
            "frame" => {
                let (a, g) = crate::griffbild::angabe_lesen(&text_lesen(k, v)?)?;
                self.griffe_hand.insert(a, g);
            }
            "bars" => self.takte_je_zeile = match v {
                "auto" => 0,
                _ => v.parse().ok().filter(|n| (1..=32).contains(n)).ok_or_else(|| format!("bars={} -- erwartet 1 bis 32 Takte je Zeile oder auto", v))?,
            },
            "names" => self.notennamen = match v {
                "off" => None,
                _ => Some(Namen::WERTE.iter().find(|n| n.0 == v).ok_or_else(|| format!("names={} -- erwartet on, german, solfege oder off", v))?.1),
            },
            "paper" | "margin" | "space" => self.blatt.setzen(k, v)?,
            "text" => {
                let t = text_lesen(k, v)?;
                let da = &mut self.angaben[5];
                if !da.is_empty() { da.push('\n'); }
                da.push_str(&t);
            }
            "hide" => self.leere_weg = match v {
                "on" => true,
                "off" => false,
                _ => return Err(format!("hide={} -- erwartet on oder off", v)),
            },
            "transpose" => {
                let n = v.parse::<i32>().ok().filter(|n| (-36..=36).contains(n))
                    .ok_or_else(|| format!("transpose={} -- erwartet -36 bis 36 Halbtoene, Klarinette in B: -2", v))?;
                let s = self.system();
                if n == 0 { self.versatz.remove(&s); } else { self.versatz.insert(s, n); }
            }
            "program" => {
                let n = v.parse::<u8>().ok().filter(|n| (1..=128).contains(n))
                    .ok_or_else(|| format!("program={} -- erwartet 1 bis 128 (General MIDI, Violine: 41)", v))?;
                let s = self.system();
                if n == 1 { self.programme.remove(&s); } else { self.programme.insert(s, n); }
            }
            "volume" => {
                let n = v.parse::<u8>().ok().filter(|n| *n <= 100)
                    .ok_or_else(|| format!("volume={} -- erwartet 0 bis 100 (Prozent)", v))?;
                let s = self.system();
                if n == 100 { self.lautstaerken.remove(&s); } else { self.lautstaerken.insert(s, n); }
            }
            "range" => {
                let u = crate::pruefen::umfang_lesen(v)?;
                self.umfaenge.insert(self.system(), u);
            }
            "pan" => {
                let n = v.parse::<i8>().ok().filter(|n| (-100..=100).contains(n))
                    .ok_or_else(|| format!("pan={} -- erwartet -100 (links) bis 100 (rechts)", v))?;
                let s = self.system();
                if n == 0 { self.panorama.remove(&s); } else { self.panorama.insert(s, n); }
            }
            "fermata" => {
                self.fermate = v.parse::<f64>().ok().filter(|f| (1.0..=4.0).contains(f)).map(|f| (f * 10.0).round() / 10.0)
                    .ok_or_else(|| format!("fermata={} -- erwartet 1 (nicht laenger) bis 4, Vorgabe 2", v))?;
            }
            "swing" => self.swing = match v {
                "on" => true,
                "off" => false,
                _ => return Err(format!("swing={} -- erwartet on oder off", v)),
            },
            "tuning" => {
                let t = crate::tab::stimmung_lesen(v)?;
                let s = self.system();
                self.stimmungen.insert(s, t);
            }
            "lines" => {
                let n = v.parse::<u8>().ok().filter(|n| (1..=5).contains(n)).ok_or_else(|| format!("lines={} -- erwartet 1 bis 5", v))?;
                let s = self.system();
                if self.schluessel.get(s) != Some(&Schluessel::Schlagzeug) { return Err(format!("lines={} gibt es nur fuer Schlagzeug -- davor clef=percussion", v)); }
                if n == 5 { self.linien.remove(&s); } else { self.linien.insert(s, n); }
            }
            "written" => self.geschrieben = match v {
                "on" => true,
                "off" => false,
                _ => return Err(format!("written={} -- erwartet on oder off", v)),
            },
            "multirest" => self.mehrtaktpausen = match v {
                "on" => true,
                "off" => false,
                _ => return Err(format!("multirest={} -- erwartet on oder off", v)),
            },
            "pages" => self.seitenzahlen = match v {
                "on" => true,
                "off" => false,
                _ => return Err(format!("pages={} -- erwartet on oder off", v)),
            },
            "numbers" => self.taktzahlen = match v {
                "on" => true,
                "off" => false,
                _ => return Err(format!("numbers={} -- erwartet on oder off", v)),
            },
            _ if k == "lyrics" || (k.len() == 7 && k.starts_with("lyrics") && ('1'..='4').contains(&k.chars().nth(6).unwrap())) => {
                let n = if k == "lyrics" { 0 } else { k.as_bytes()[6] - b'1' };
                let t = text_lesen(k, v)?;
                self.lied_hinzu(n, &t);
            }
            _ if ANGABEN.contains(&k) => {
                let i = ANGABEN.iter().position(|&a| a == k).unwrap();
                self.angaben[i] = text_lesen(k, v)?;
            }
            _ => return Err(format!("unbekannte Angabe '{}=' -- erwartet time, key, clef, tempo, partial, staff, voice, lyrics, part, abbr, group, bars, hide, program, volume, pan, range, swing, fermata, transpose, tuning, lines, frames, frame, above, below, fig, mark, numbers, names, pages, paper, margin, space, text, title, subtitle, composer, lyricist oder copyright", k)),
        }
        Ok(())
    }

    /// Ein Wechsel aus MusicXML an der Grenze `pos` (ohne die Prüfungen des
    /// Notentexts: dort ist jeder Takt eine Grenze).
    pub fn wechsel_an(&mut self, pos: i64, takt: Option<Taktart>, tonart: Option<i32>) -> Ergebnis<()> {
        let (takt, bild) = match takt { Some((t, b)) => (Some(t), b), None => (None, None) };
        if pos == 0 {
            if let Some((a, b)) = takt { (self.zaehler, self.nenner, self.taktbild) = (a, b, bild); }
            if let Some(t) = tonart { self.tonart = t; }
            return Ok(());
        }
        let takt = takt.filter(|&t| t != self.taktart_an(pos));
        let tonart = tonart.filter(|&t| t != self.tonart_an(pos));
        if takt.is_none() && tonart.is_none() { return Ok(()); }
        let g = self.grenzen.entry(pos).or_default();
        if takt.is_some() { (g.takt, g.taktbild) = (takt, bild); }
        if tonart.is_some() { g.tonart = tonart; }
        Ok(())
    }

    pub fn tempo_setzen(&mut self, t: Tempo) -> Ergebnis<()> {
        if !(10.0..=1000.0).contains(&t.viertel()) {
            return Err(format!("Tempo {} -- erwartet 10 bis 1000 Viertel je Minute", t.text()));
        }
        self.tempo = t;
        Ok(())
    }

    /// Ein Tempo ab der Stelle `pos`: vorn das des Stücks, sonst ein Wechsel.
    pub fn tempo_ab(&mut self, pos: i64, t: Tempo) -> Ergebnis<()> {
        if pos == 0 { return self.tempo_setzen(t); }
        let vorher = self.tempo;
        let gut = self.tempo_setzen(t);
        self.tempo = vorher;
        gut?;
        self.anweisung(0, pos).tempo = None;
        // (ein Wechsel steht immer da, Viertel brauchen dazu keinen Wert)
        let neu = (!self.tempo_an(pos).gleich(t)).then_some(Tempo { wert: t.wert.filter(|w| *w != PPQ), ..t });
        self.anweisung(0, pos).tempo = neu;
        self.anweisungen.retain(|_, a| *a != Anweisung::default());
        Ok(())
    }

    /// Ob das Tempo am Anfang über den Noten steht.
    pub fn tempo_zeigen(&self) -> bool { self.tempo.wert.is_some() || self.anweisungen.values().any(|a| a.tempo.is_some()) }

    /// Das Tempo, das an einer geschriebenen Stelle gilt.
    pub fn tempo_an(&self, pos: i64) -> Tempo {
        self.anweisungen.range((0, i64::MIN)..=(0, pos)).rev().find_map(|(_, a)| a.tempo).unwrap_or(self.tempo)
    }

    /// Die gestrichelten Linien hinter Texten über (oder unter) einem System:
    /// (von, bis, Text), jede bis zum nächsten Text dort; über dem System
    /// beendet sie auch ein Tempo.
    pub fn strichlinien(&self, s: usize, oben: bool) -> Vec<(i64, i64, &str)> {
        let texte: Vec<(i64, &str)> = self.anweisungen.range((s, i64::MIN)..=(s, i64::MAX))
            .filter_map(|(&(_, p), a)| Some((p, (if oben { &a.ueber } else { &a.unter }).as_deref()?))).collect();
        let mut aus = Vec::new();
        for (i, &(von, t)) in texte.iter().enumerate() {
            let (text, true) = ohne_striche(t) else { continue };
            let tempo = self.anweisungen.range((0, von + 1)..=(0, i64::MAX)).find(|a| oben && a.1.tempo.is_some()).map(|a| a.0 .1);
            let bis = texte.get(i + 1).map(|n| n.0).into_iter().chain(tempo).min().unwrap_or(i64::MAX).min(self.laenge());
            if !text.is_empty() && bis > von { aus.push((von, bis, text)); }
        }
        aus
    }

    /// Wo das Tempo nach und nach anders wird (`rit. ---`, `accel. ---` über
    /// dem obersten System): (von, bis, Tempo davor, Tempo am Ende). Es läuft
    /// auf das Tempo zu, das dort steht, sonst um ein Viertel daneben.
    pub fn tempo_linien(&self) -> Vec<(i64, i64, f64, f64)> {
        self.strichlinien(0, true).into_iter().filter_map(|(von, bis, t)| {
            let t = t.to_lowercase();
            let faengt = |w: &[&str]| w.iter().any(|w| t.contains(w));
            let schneller = faengt(&["accel", "string", "stretto"]);
            if !schneller && !faengt(&["rit", "rall", "allarg", "slow"]) { return None; }
            let davor = self.tempo_an(von).viertel();
            let ziel = self.anweisungen.get(&(0, bis)).and_then(|a| a.tempo).map(Tempo::viertel).filter(|z| (*z > davor) == schneller && *z != davor);
            Some((von, bis, davor, ziel.unwrap_or(davor * if schneller { 1.25 } else { 0.75 })))
        }).collect()
    }

    /// Wo die Zeit sich dehnt (geschriebene Ticks): unter einer Fermate um
    /// `fermate`, die stumme Hälfte einer Note mit Zäsur um 2. (von, bis, Faktor)
    pub fn dehnungen(&self) -> Vec<(i64, i64, f64)> {
        let mut aus = Vec::new();
        for v in 0..self.stimmen.len() {
            let mut pos = 0;
            for e in self.ausgeschrieben(v) {
                if e.artikel & FERMATE != 0 && self.fermate > 1.0 { aus.push((pos, pos + e.dauer, self.fermate)); }
                if e.artikel & ZAESUR != 0 && !e.koepfe.is_empty() { aus.push((pos + e.dauer / 2, pos + e.dauer, 2.0)); }
                pos += e.dauer;
            }
        }
        aus
    }

    /// Das Tempo über die gespielte Zeit: (ab Tick, Viertel je Minute); ein
    /// Ritardando in Stufen von einer Achtel, eine Fermate langsamer.
    pub fn tempi(&self) -> Vec<(i64, f64)> {
        const STUFE: i64 = PPQ / 2;
        let mut aus: Vec<(i64, f64)> = Vec::new();
        let linien = self.tempo_linien();
        let dehnungen = self.dehnungen();
        let mut stellen: std::collections::BTreeSet<i64> = self.anweisungen.iter().filter(|a| a.1.tempo.is_some()).map(|a| a.0 .1).collect();
        for l in &linien { stellen.extend((l.0..l.1).step_by(STUFE as usize).chain([l.1])); }
        for d in &dehnungen { stellen.extend([d.0, d.1]); }
        let grund = |p: i64| match linien.iter().find(|l| l.0 <= p && p < l.1) {
            Some(&(von, bis, a, b)) => {
                let mitte = (p - von) / STUFE * STUFE + STUFE / 2;
                ((a + (b - a) * (mitte as f64 / (bis - von) as f64).min(1.0)) * 100.0).round() / 100.0
            }
            None => self.tempo_an(p).viertel(),
        };
        // (stehen zwei Dehnungen übereinander, gilt die stärkere)
        let tempo = |p: i64| {
            let um = dehnungen.iter().filter(|d| d.0 <= p && p < d.1).map(|d| d.2).fold(1.0, f64::max);
            (grund(p) / um * 100.0).round() / 100.0
        };
        for (a, b, p) in self.ablauf() {
            let wechsel = stellen.range(a + 1..b.max(a + 1)).map(|&q| (p + q - a, tempo(q)));
            for (ab, t) in std::iter::once((p, tempo(a))).chain(wechsel) {
                if aus.last().is_none_or(|l| l.1 != t) { aus.push((ab, t)); }
            }
        }
        aus
    }

    /// Wann ein gespielter Schlag erklingt, in Sekunden.
    pub fn sekunden(&self, schlag: f64) -> f64 {
        let t = self.tempi();
        let mut aus = 0.0;
        for (i, &(ab, tempo)) in t.iter().enumerate() {
            let ab = ab as f64 / PPQ as f64;
            let bis = t.get(i + 1).map(|n| n.0 as f64 / PPQ as f64).unwrap_or(f64::INFINITY).min(schlag);
            if bis <= ab && i > 0 { break; }
            aus += (bis - ab) * 60.0 / tempo;
        }
        aus
    }

    /// Welcher gespielte Schlag nach so vielen Sekunden erklingt.
    pub fn schlag_bei(&self, sekunden: f64) -> f64 {
        let (mut rest, t) = (sekunden, self.tempi());
        for (i, &(ab, tempo)) in t.iter().enumerate() {
            let ab = ab as f64 / PPQ as f64;
            let dauer = t.get(i + 1).map(|n| (n.0 as f64 / PPQ as f64 - ab) * 60.0 / tempo).unwrap_or(f64::INFINITY);
            if rest < dauer { return ab + rest * tempo / 60.0; }
            rest -= dauer;
        }
        0.0
    }

    // ------------------------------------------------------------ Text

    /// Das Stück als Notentext: jede Note mit Oktave und Dauer, Taktstriche,
    /// nicht schreibbare Dauern als übergebundene Teile; weitere Systeme
    /// hinter `staff=2` usw., weitere Stimmen hinter `voice=2`. Wechsel und
    /// Wiederholungen stehen in der längsten Stimme.
    pub fn text(&self) -> String {
        let mut t = format!("time={} key={} clef={} tempo={}", crate::taktart::text((self.zaehler, self.nenner), &self.taktbild),
            tonart_name(self.tonart), self.schluessel[0].name(), self.tempo.text());
        for (k, v) in crate::blatt::WAHLEN {
            let w = self.wahl(k);
            if w != v { t.push_str(&format!(" {}={}", k, w)); }
        }
        for (a, g) in &self.griffe_hand { t.push_str(&format!(" frame={}", text_schreiben(&format!("{} {}", a, crate::griffbild::text(g))))); }
        for (k, a) in ANGABEN.iter().zip(&self.angaben[..5]) {
            if !a.is_empty() { t.push_str(&format!(" {}={}", k, text_schreiben(a))); }
        }
        let name = |s: usize| self.namen.get(&s).map(|n| {
            let kurz = if n.kurz.is_empty() { String::new() } else { format!(" abbr={}", text_schreiben(&n.kurz)) };
            format!(" part={}{}", text_schreiben(&n.name), kurz)
        }).unwrap_or_default() + &self.verbund.get(&s).map(|n| format!(" group={}", n)).unwrap_or_default() + &self.versatz.get(&s).map(|n| format!(" transpose={}", n)).unwrap_or_default() + &self.programme.get(&s).map(|n| format!(" program={}", n)).unwrap_or_default()
            + &self.lautstaerken.get(&s).map(|n| format!(" volume={}", n)).unwrap_or_default() + &self.panorama.get(&s).map(|n| format!(" pan={}", n)).unwrap_or_default()
            + &self.umfaenge.get(&s).map(|&u| format!(" range={}", crate::pruefen::umfang_text(u))).unwrap_or_default() + &self.stimmung_als_text(s)
            + &self.linien.get(&s).filter(|_| self.linien_von(s) < 5).map(|n| format!(" lines={}", n)).unwrap_or_default();
        t.push_str(&name(0));
        let laengste = (0..self.stimmen.len()).find(|&v| self.laenge_von(v) == self.laenge()).unwrap_or(0);
        for s in 0..self.systeme() {
            if s > 0 { t.push_str(&format!("\nstaff={} clef={}{}", s + 1, self.schluessel[s].name(), name(s))); }
            let volle: Vec<usize> = self.stimmen_von(s).filter(|&v| self.stimmen.get(v).is_some_and(|e| !e.is_empty())).collect();
            let mehrere = volle.len() > 1 || volle.first().is_some_and(|&v| v % MAX_STIMMEN != 0);
            let wechsel = self.wechsel_traeger(s, &volle);
            let anweisungen = self.anweisungen_text(s, &volle);
            if volle.is_empty() { for a in &anweisungen { t.push_str(&a.2); } }
            for v in volle {
                if mehrere { t.push_str(&format!("\nvoice={}", v % MAX_STIMMEN + 1)); }
                let w: Vec<(i64, Schluessel)> = wechsel.iter().filter(|w| w.0 == v).map(|w| (w.1, w.2)).collect();
                let an: Vec<(i64, &str)> = anweisungen.iter().filter(|a| a.0 == v).map(|a| (a.1, a.2.as_str())).collect();
                t.push_str(&self.stimme_text(v, v == laengste, &w, &an));
            }
        }
        for z in self.angaben[5].lines() { t.push_str(&format!("\ntext={}", text_schreiben(z))); }
        t.push('\n');
        t
    }

    /// Was an der Grenze `pos` steht: was den Takt davor schließt (`]`, der
    /// Strich) und was den nächsten öffnet (Wechsel, Klammer).
    pub fn grenze_text(&self, pos: i64, marken: bool) -> String {
        let g = if marken { self.grenzen.get(&pos).cloned().unwrap_or_default() } else { Grenze::default() };
        let mut s = String::new();
        if g.volta_zu { s.push_str(" ]"); }
        if pos > 0 {
            let strich = format!(" {}", g.strich.zeichen());
            s.push_str(match (g.zu, g.auf) { (true, true) => " :|:", (true, false) => " :|", (false, true) => " |:", _ => &strich });
            if g.zu && g.mal > 0 { s.push_str(&format!(" x{}", g.mal)); }
        } else if g.auf {
            s.push_str(" |:");
        }
        if g.zur_coda { s.push_str(" tocoda"); }
        if g.fine { s.push_str(" fine"); }
        match g.sprung { Some(Sprung::DaCapo) => s.push_str(" dc"), Some(Sprung::DalSegno) => s.push_str(" ds"), None => {} }
        match g.umbruch { 1 => s.push_str(" break"), 2 => s.push_str(" pagebreak"), _ => {} }
        if let Some(t) = g.takt { s.push_str(&format!(" time={}", crate::taktart::text(t, &g.taktbild))); }
        if let Some(k) = g.tonart { s.push_str(&format!(" key={}", tonart_name(k))); }
        if let Some(k) = g.kurz.filter(|_| !self.frei_an(pos)) {
            let t = (1..).find(|t| k * t % GANZE == 0).unwrap_or(1);
            s.push_str(&format!(" partial={}/{}", k * t / GANZE, t));
        }
        if let Some(t) = &g.probe { s.push_str(&format!(" mark={}", text_schreiben(t))); }
        if g.segno { s.push_str(" segno"); }
        if g.coda { s.push_str(" coda"); }
        if let Some(n) = g.volta {
            let t: Vec<String> = durchgaenge(n).iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{}-{}", a, b) }).collect();
            s.push_str(&format!(" [{}", t.join(",")));
        }
        s
    }

    /// Welche Stimme eines Systems einen Schlüsselwechsel im Text trägt: die
    /// erste mit einer Grenze zwischen Elementen an der Stelle, sonst die
    /// erste an der nächsten Grenze danach. (Stimme, Tick, Schlüssel).
    fn wechsel_traeger(&self, s: usize, volle: &[usize]) -> Vec<(usize, i64, Schluessel)> {
        let mut aus = Vec::new();
        let grenzen = |v: usize| -> Vec<i64> {
            let mut g = vec![0];
            for e in &self.stimmen[v] { let l = *g.last().unwrap(); g.push(l + e.dauer); }
            g
        };
        for (&(sys, pos), &k) in self.schluessel_wechsel.range((s, i64::MIN)..=(s, i64::MAX)) {
            let _ = sys;
            let wahl = volle.iter().find(|&&v| grenzen(v).contains(&pos)).map(|&v| (v, pos))
                .or_else(|| volle.first().and_then(|&v| grenzen(v).into_iter().find(|&g| g >= pos).map(|g| (v, g))));
            if let Some((v, p)) = wahl { aus.push((v, p, k)); }
        }
        aus
    }

    fn stimme_text(&self, v: usize, marken: bool, schluessel: &[(i64, Schluessel)], anweisungen: &[(i64, &str)]) -> String {
        let elemente: &[Element] = &self.stimmen[v];
        let mut kreuz: Option<usize> = None;
        let mut t = String::new();
        let mut pos = 0;
        let mut zeile = String::new();
        let schl = |pos: i64, zeile: &mut String| {
            for (p, k) in schluessel { if *p == pos { zeile.push_str(&format!(" clef={}", k.name())); } }
        };
        let anw = |pos: i64, zeile: &mut String| {
            for (p, t) in anweisungen { if *p == pos { zeile.push_str(t); } }
        };
        if marken { zeile.push_str(&self.grenze_text(0, true)); }
        // Liedtext: vor der ersten Note einer Folge von Noten mit Silben
        // (je Strophe) alle Silben der Folge -- Noten, die eine Silbe nehmen
        // würden, aber keine haben, beenden sie.
        let nimmt: Vec<bool> = elemente.iter().enumerate()
            .map(|(i, e)| !e.koepfe.is_empty() && !e.unsichtbar && !e.fortsetzung_von(i.checked_sub(1).map(|j| &elemente[j])))
            .collect();
        let mut lied_vor: Vec<String> = vec![String::new(); elemente.len()];
        for n in 0..MAX_STROPHEN {
            let mut i = 0;
            while i < elemente.len() {
                if !nimmt[i] || elemente[i].silbe(n).is_none() { i += 1; continue; }
                let anfang = i;
                let mut folge = Vec::new();
                while i < elemente.len() {
                    if nimmt[i] {
                        match elemente[i].silbe(n) { Some(s) => folge.push(s.clone()), None => break }
                    }
                    i += 1;
                }
                let k = if n == 0 { "lyrics".to_string() } else { format!("lyrics{}", n + 1) };
                lied_vor[anfang].push_str(&format!(" {}={}", k, text_schreiben(&silben_text(&folge))));
            }
        }
        for (i, e) in elemente.iter().enumerate() {
            let gruppe = |e: &Element| e.tuole.map(|t| t.gruppe);
            let ganze = |e: &Element| e.tuole.map(|t| t.ganze());
            if pos > 0 { schl(pos, &mut zeile); }
            anw(pos, &mut zeile);
            zeile.push_str(&lied_vor[i]);
            if !e.unsichtbar && e.kreuz != kreuz {
                kreuz = e.kreuz;
                zeile.push_str(&format!(" cross={}", kreuz.unwrap_or(v / MAX_STIMMEN) + 1));
            }
            if let Some(s) = e.staerke {
                let n = staerke_name(s);
                zeile.push_str(&format!(" !{}", n));
            }
            if let Some(tu) = e.tuole {
                let vor = i.checked_sub(1).map(|j| &elemente[j]);
                if vor.and_then(ganze) != Some(tu.ganze()) {
                    let (ist, soll, _) = tu.aussen.unwrap_or((tu.ist, tu.soll, 0));
                    zeile.push_str(&if tu.tremolo > 0 { format!(" {{trem{}", tu.tremolo) } else { format!(" {{{}:{}", ist, soll) });
                }
                if tu.aussen.is_some() && vor.and_then(gruppe) != Some(tu.gruppe) {
                    let (ist, soll) = tu.eigenes();
                    zeile.push_str(&format!(" {{{}:{}", ist, soll));
                }
            }
            zeile.push_str(&vorschlaege_text(e, false));
            let sim = self.wie_davor(pos, e);
            if sim { zeile.push_str(" sim"); }
            let teile = if sim { Vec::new() } else { zerlegen(e.geschrieben()) };
            for (k, (w, punkte, _)) in teile.iter().enumerate() {
                let letztes = k + 1 == teile.len();
                let mut dauer = format!("/{}", GANZE / w);
                for _ in 0..*punkte { dauer.push('.'); }
                zeile.push(' ');
                match e.koepfe.len() {
                    0 => { zeile.push(if e.unsichtbar { 's' } else { 'r' }); zeile.push_str(&dauer); }
                    1 => {
                        zeile.push_str(&e.koepfe[0].ton.text());
                        zeile.push_str(&dauer);
                        if !letztes || e.koepfe[0].bogen { zeile.push('~'); }
                    }
                    _ => {
                        // Alle gebunden: ein `~` hinter dem Akkord, sonst je Ton.
                        let alle = !letztes || e.koepfe.iter().all(|k| k.bogen);
                        let toene: Vec<String> = e.koepfe.iter().map(|k| {
                            let mut s = k.ton.text();
                            if !alle && k.bogen { s.push('~'); }
                            s
                        }).collect();
                        zeile.push_str(&format!("<{}>{}", toene.join(" "), dauer));
                        if alle { zeile.push('~'); }
                    }
                }
                // Artikulation und Legato-Anfang am ersten Teil, das Ende am letzten.
                zeile.push_str(&marken_teil(e, k == 0, letztes));
                if letztes { for _ in 0..e.legato_zu { zeile.push(')'); } }
                if k == 0 { for _ in 0..e.legato_auf { zeile.push('('); } }
            }
            zeile.push_str(&vorschlaege_text(e, true));
            if let Some(tu) = e.tuole {
                let nach = elemente.get(i + 1);
                if tu.aussen.is_some() && nach.and_then(gruppe) != Some(tu.gruppe) { zeile.push_str(" }"); }
                if nach.and_then(ganze) != Some(tu.ganze()) { zeile.push_str(" }"); }
            }
            pos += e.dauer;
            if self.grenze(pos) {
                zeile.push_str(&self.grenze_text(pos, marken));
                if (self.takt_an(pos).nr) % 4 == 0 {
                    t.push('\n');
                    t.push_str(zeile.trim_start());
                    zeile.clear();
                }
            }
        }
        if !elemente.is_empty() { schl(pos, &mut zeile); }
        anw(pos, &mut zeile);
        if !zeile.trim().is_empty() {
            t.push('\n');
            t.push_str(zeile.trim_start());
        }
        t
    }

    /// Steht dieses Element (an der Stelle `pos`) für den Takt davor? Wer
    /// davor etwas einfügt, verschiebt es; dann ist es eine Pause.
    pub fn wie_davor(&self, pos: i64, e: &Element) -> bool {
        if e.artikel & WIE_DAVOR == 0 || !e.koepfe.is_empty() || pos == 0 { return false; }
        let t = self.takt_an(pos);
        t.start == pos && e.dauer == t.laenge && self.takt_an(pos - 1).laenge == t.laenge
    }

    /// Die Stimme `v` mit den wiederholten Takten ausgeschrieben.
    pub fn ausgeschrieben(&self, v: usize) -> Vec<Element> {
        let mut aus: Vec<Element> = Vec::new();
        let (mut pos, mut nr) = (0, 0);
        for e in &self.stimmen[v] {
            if self.wie_davor(pos, e) {
                nr += 1;
                let mut d = 0;
                let ab = (0..aus.len()).rev().find(|&i| { d += aus[i].dauer; d >= e.dauer }).filter(|_| d == e.dauer);
                let mut takt: Vec<Element> = ab.map(|i| aus[i..].to_vec()).unwrap_or_else(|| vec![Element::neu(vec![], e.dauer)]);
                for x in takt.iter_mut() {
                    x.silben.clear();
                    // (sonst griffe ein Tremolo über den Taktstrich)
                    if let Some(t) = x.tuole.as_mut() { t.umnummern(|g| g + (self.gruppen + 1) * nr); }
                }
                if e.staerke.is_some() { takt[0].staerke = e.staerke; }
                aus.extend(takt);
            } else {
                aus.push(e.clone());
            }
            pos += e.dauer;
        }
        aus
    }

    /// Das Gegenstück (MusicXML): der Takt ab `start` der Stimme `v` wird
    /// `sim`, wenn er schweigt oder klingt wie der davor.
    pub fn wie_davor_falten(&mut self, v: usize, start: i64) {
        let t = self.takt_an(start);
        let bereich = |ab: i64| -> Option<std::ops::Range<usize>> {
            let (mut pos, mut von) = (0, None);
            for (i, e) in self.stimmen.get(v)?.iter().enumerate() {
                if pos == ab { von = Some(i); }
                pos += e.dauer;
                if pos == ab + t.laenge { return von.map(|a| a..i + 1); }
            }
            None
        };
        let Some(hier) = bereich(start) else { return };
        let mut sim = Element::neu(vec![], t.laenge);
        sim.artikel = WIE_DAVOR;
        if !self.wie_davor(start, &sim) { return; }
        let voll = self.ausgeschrieben(v);
        let s = &voll[..];
        // (`voll` zählt anders, sobald davor schon ein `sim` steht)
        let ab = |p: i64| { let mut q = 0; s.iter().take_while(|e| { q += e.dauer; q <= p }).count() };
        let gleich = |a: &Element, b: &Element| (&a.koepfe, a.dauer, a.artikel, &a.vorschlaege) == (&b.koepfe, b.dauer, b.artikel, &b.vorschlaege);
        let (a, b, c) = (ab(start - t.laenge), ab(start), ab(start + t.laenge));
        let wie = b - a == c - b && (a..b).zip(b..c).all(|(i, j)| gleich(&s[i], &s[j]));
        if !wie && !s[b..c].iter().all(|e| e.koepfe.is_empty() && !e.unsichtbar) { return; }
        sim.staerke = self.stimmen[v][hier.start].staerke.filter(|x| Some(*x) != s[a].staerke);
        self.stimmen[v].splice(hier, [sim]);
    }

    // ------------------------------------------------------------ Abspielen

    /// Die Wiederholungen ausgeschrieben: Läufe (geschrieben von, bis,
    /// gespielt ab) in Ticks. Ohne Wiederholungen ein einziger Lauf.
    /// Wie oft eine Stelle erklingt, sagen ihre Klammern, sonst `x3` am `:|`.
    /// Nach einem D.C./D.S. gelten die Wiederholungen nicht mehr (nur die
    /// letzte Klammer erklingt), Fine beendet, Zur Coda springt zur Coda.
    pub fn ablauf(&self) -> Vec<(i64, i64, i64)> {
        if self.leer() { return vec![(0, 0, 0)]; }
        let takte = self.takte_bis(self.laenge());
        let n = takte.len();
        let g = |p: i64| self.grenzen.get(&p).cloned().unwrap_or_default();
        let volta: Vec<Option<u16>> = self.klammern(&takte).into_iter().map(|k| k.0).collect();
        // Der letzte Durchgang einer Stelle mit Klammern: der höchste, den eine
        // nennt; steht nur eine da, kommt nach ihr noch einer ohne sie.
        let letzter = |i: usize| -> u8 {
            let mut a = i;
            while a > 0 && volta[a - 1].is_some() && !g(takte[a].start).auf { a -= 1; }
            let mut b = i;
            while b + 1 < n && volta[b + 1].is_some() && !g(takte[b + 1].start).auf { b += 1; }
            let hoch = (a..=b).filter_map(|j| volta[j]).fold(0, |x, y| x | y).checked_ilog2().unwrap_or(1) as u8;
            if hoch < 9 && (a..=b).all(|j| volta[j] == volta[a]) && g(takte[b].ende()).zu { hoch + 1 } else { hoch }
        };
        let segno = takte.iter().position(|t| g(t.start).segno).unwrap_or(0);
        let coda = takte.iter().position(|t| g(t.start).coda);
        let mut folge: Vec<usize> = Vec::new();
        let (mut i, mut anfang, mut durchgang) = (0usize, 0usize, 1u8);
        let mut gesprungen = false;
        let mut schritte = 0;
        while i < n && schritte < 32 * n {
            schritte += 1;
            if !gesprungen && g(takte[i].start).auf && i != anfang { anfang = i; durchgang = 1; }
            // hinter der letzten Klammer beginnt etwas Neues
            if !gesprungen && durchgang > 1 && volta[i].is_none() && i > 0 && i != anfang && volta[i - 1].is_some_and(|k| k & 1 << durchgang != 0 || g(takte[i].start).zu) {
                anfang = i;
                durchgang = 1;
            }
            let jetzt = if gesprungen && volta[i].is_some() { letzter(i) } else { durchgang };
            if volta[i].is_some_and(|k| k & 1 << jetzt == 0) { i += 1; continue; }
            folge.push(i);
            let e = g(takte[i].ende());
            if gesprungen {
                if e.fine { break; }
                if e.zur_coda {
                    if let Some(c) = coda.filter(|&c| c > i) { i = c; continue; }
                }
                i += 1;
                continue;
            }
            if e.zu {
                let mal = match volta[i] { Some(_) => letzter(i), None if e.mal > 0 => e.mal, None => 2 };
                if durchgang < mal { durchgang += 1; i = anfang; continue; }
                if volta[i].is_none() { durchgang = 1; anfang = i + 1; }
            }
            if let Some(sp) = e.sprung {
                gesprungen = true;
                i = if sp == Sprung::DaCapo { 0 } else { segno };
                continue;
            }
            i += 1;
        }
        let mut laeufe: Vec<(i64, i64, i64)> = Vec::new();
        let mut gespielt = 0;
        for &k in &folge {
            let t = takte[k];
            match laeufe.last_mut() {
                Some(l) if l.1 == t.start => l.1 = t.ende(),
                _ => laeufe.push((t.start, t.ende(), gespielt)),
            }
            gespielt += t.laenge;
        }
        // Der letzte Takt darf kürzer sein als sein Maß (das Stück endet).
        if let Some(l) = laeufe.last_mut() {
            if l.1 > self.laenge() && l.0 < self.laenge() { l.1 = self.laenge(); }
        }
        laeufe
    }

    /// Die Klammer (1., 2. …) jedes Takts und ob sie an seinem Ende mit
    /// einem Haken schließt: sie reicht ab `[n` bis `]` oder `:|` (mit
    /// Haken) bzw. bis zur nächsten Klammer oder zum nächsten `|:` (offen).
    pub fn klammern(&self, takte: &[Takt]) -> Vec<(Option<u16>, bool)> {
        let g = |p: i64| self.grenzen.get(&p).cloned().unwrap_or_default();
        let mut aus = Vec::with_capacity(takte.len());
        let mut jetzt: Option<u16> = None;
        for (i, t) in takte.iter().enumerate() {
            let a = g(t.start);
            if a.auf { jetzt = None; }
            if a.volta.is_some() { jetzt = a.volta; }
            let e = g(t.ende());
            let haken = jetzt.is_some() && (e.volta_zu || e.zu);
            aus.push((jetzt, haken));
            if e.volta_zu || e.zu { jetzt = None; }
            let _ = i;
        }
        aus
    }

    /// Die gespielte Länge (mit Wiederholungen).
    pub fn spiel_laenge(&self) -> i64 { self.ablauf().iter().map(|l| l.1 - l.0).sum() }

    /// Eine gespielte Stelle als geschriebene.
    pub fn geschrieben_an(&self, gespielt: i64) -> i64 {
        let laeufe = self.ablauf();
        for l in &laeufe {
            if gespielt < l.2 + (l.1 - l.0) { return l.0 + (gespielt - l.2).max(0); }
        }
        laeufe.last().map(|l| l.1).unwrap_or(0)
    }

    /// Wann eine geschriebene Stelle zum ersten Mal erklingt.
    pub fn gespielt_ab(&self, pos: i64) -> Option<i64> {
        self.ablauf().iter().find(|l| l.0 <= pos && pos < l.1).map(|l| l.2 + pos - l.0)
    }

    /// Was erklingt: (Schlag, Dauer in Vierteln, MIDI-Ton, Stärke, Stimme),
    /// in gespielter Zeit (Wiederholungen ausgeschrieben); übergebundene
    /// Töne gleicher Höhe sind einer, ein Akkord gibt je Ton ein Ereignis.
    /// Staccato klingt halb so lang, Akzent und Marcato lauter; eine Gabel
    /// führt von einer Stärke zur nächsten. Ein Triller wechselt mit der
    /// Stufe darüber, ein Arpeggio setzt die Töne nacheinander ein; das Pedal
    /// hält, was endet, bis es hochgeht (oder der Ton wieder erklingt).
    pub fn ereignisse(&self) -> Vec<[f64; 5]> {
        // Geschrieben: (Beginn, Dauer) in Ticks, Ton, Stärke, Stimme.
        let mut roh: Vec<(i64, i64, i32, u8, usize)> = Vec::new();
        let mut gebunden: Vec<(i32, usize)> = Vec::new();
        for v in 0..self.stimmen.len() {
            let stimme = self.ausgeschrieben(v);
            // Jede Stimme beginnt vorn, mit der Vorgabe-Stärke.
            let mut pos = 0i64;
            let mut stufe = STAERKE_VORGABE;
            gebunden.clear();
            let gabeln = self.gabeln(v / MAX_STIMMEN);
            let mut gabel = 0;
            for (ei, e) in stimme.iter().enumerate() {
                while gabeln.get(gabel).is_some_and(|g| g.bis <= pos) {
                    let g = gabeln[gabel];
                    stufe = g.ziel.unwrap_or_else(|| g.hin(stufe));
                    gabel += 1;
                }
                let stoss = e.staerke.map(|s| staerke_klang(s, stufe));
                if let Some(s) = stoss { stufe = s.1; }
                let staerke = gabeln.get(gabel).filter(|g| g.von <= pos).map(|g| g.bei(stufe, pos)).unwrap_or(stufe).max(stoss.map(|s| s.0).unwrap_or(0));
                if e.artikel & STUMM != 0 {
                    gebunden.clear();
                    pos += e.dauer;
                    continue;
                }
                let laut = if e.artikel & MARCATO != 0 { 24 } else if e.artikel & AKZENT != 0 { 16 } else { 0 };
                // Vorschläge nehmen der Note die Zeit vorn weg, Nachschläge hinten.
                let (vor, zeiten) = vorschlag_zeiten(e, false);
                let (nach, zeiten_nach) = vorschlag_zeiten(e, true);
                let zeiten_nach = zeiten_nach.into_iter().map(|(ab, d)| (e.dauer - nach + ab, d));
                for (g, (ab, d)) in e.vorschlaege.iter().filter(|g| !g.nach).zip(zeiten).chain(e.vorschlaege.iter().filter(|g| g.nach).zip(zeiten_nach)) {
                    for k in &g.koepfe { roh.push((pos + ab, d, k.ton.klang(), staerke, v)); }
                }
                let dauer = e.dauer - vor - nach;
                let mut neu_gebunden = Vec::new();
                let laut = staerke.saturating_add(laut).min(127);
                // Ein Tremolo zwischen zwei Noten spielt die erste für beide.
                if let Some(tu) = e.tuole.filter(|t| t.tremolo > 0) {
                    let gleich = |x: &&Element| x.tuole.is_some_and(|t| t.gruppe == tu.gruppe);
                    if let Some(n) = stimme.get(ei + 1).filter(gleich) {
                        let gesamt = dauer + n.dauer;
                        let schlag = PPQ.min(zerlegen(e.geschrieben())[0].0) >> tu.tremolo;
                        let mal = (gesamt / schlag).clamp(2, (gesamt / 8).max(2));
                        for j in 0..mal {
                            let (a, b) = (gesamt * j / mal, gesamt * (j + 1) / mal);
                            for k in &(if j % 2 == 0 { e } else { n }).koepfe { roh.push((pos + vor + a, b - a, k.ton.klang(), laut, v)); }
                        }
                    }
                    gebunden.clear();
                    pos += e.dauer;
                    continue;
                }
                // Ein Arpeggio: je Ton eine Vierundsechzigstel später, zusammen
                // höchstens ein Viertel der Note.
                let schritt = if e.artikel & ARPEGGIO != 0 { (PPQ / 16).min(dauer / 4 / e.koepfe.len().max(1) as i64) } else { 0 };
                // Ein künstliches Flageolett: gegriffen unten, berührt darüber.
                let hoch = match e.koepfe.as_slice() {
                    [u, o] if e.artikel & FLAGEOLETT != 0 =>
                        [(3, 31), (4, 28), (5, 24), (7, 19), (12, 12)].iter().find(|f| f.0 == o.ton.midi() - u.ton.midi()).map(|f| f.1),
                    _ => None,
                };
                for (nr, k) in e.koepfe.iter().enumerate().take(if hoch.is_some() { 1 } else { usize::MAX }) {
                    let m = k.ton.klang();
                    let d = match e.artikel {
                        _ if k.bogen => dauer,
                        a if a & KEIL != 0 => dauer / 4,
                        a if a & (STACCATO | ZAESUR) != 0 => dauer / 2,
                        a if a & ATEM != 0 => dauer - (dauer / 4).min(PPQ / 4),
                        _ => dauer,
                    };
                    let spaeter = schritt * nr as i64;
                    // Ein Triller geht durch den Haltebogen weiter.
                    let mut d = d;
                    let trillert = e.artikel & TRILLERT != 0 && nr + 1 == e.koepfe.len();
                    for n in stimme[ei + 1..].iter().take_while({
                        let mut offen = k.bogen && trillert;
                        move |n| { let da = offen && n.koepfe.iter().any(|q| q.ton.klang() == m); offen = da && n.koepfe.iter().any(|q| q.ton.klang() == m && q.bogen); da }
                    }) { d += n.dauer; }
                    let i = match gebunden.iter().find(|(t, _)| *t == m) {
                        Some(&(_, usize::MAX)) => usize::MAX,
                        Some(&(_, i)) => { roh[i].1 += d; i }
                        None => {
                            let ab = pos + vor + spaeter;
                            for (a, b, ton) in self.spielweise(e, nr, (v / MAX_STIMMEN, pos), d - spaeter, stimme.get(ei + 1)) {
                                // (ein Nebenton liegt in der Tonart, nicht daneben)
                                let viertel = k.ton.hoeher && ton == k.ton.midi();
                                roh.push((ab + a, b - a, 2 * (ton + hoch.unwrap_or(0)) + viertel as i32, laut, v));
                            }
                            if trillert { usize::MAX } else { roh.len() - 1 }
                        }
                    };
                    if k.bogen { neu_gebunden.push((m, i)); }
                }
                gebunden = neu_gebunden;
                pos += e.dauer;
            }
        }
        // Das Pedal hält die Töne seines Instruments, nicht die der anderen.
        for ins in self.instrumente() {
            let pedale: Vec<(i64, i64)> = ins.systeme.clone().flat_map(|s| self.pedale(s)).collect();
            if pedale.is_empty() { continue; }
            let eigen = |v: usize| ins.systeme.contains(&(v / MAX_STIMMEN));
            let mut beginn: BTreeMap<i32, std::collections::BTreeSet<i64>> = BTreeMap::new();
            for r in roh.iter().filter(|r| eigen(r.4)) { beginn.entry(r.2).or_default().insert(r.0); }
            for r in roh.iter_mut().filter(|r| eigen(r.4)) {
                let ende = r.0 + r.1;
                let Some(bis) = pedale.iter().filter(|p| p.0 < ende && ende < p.1).map(|p| p.1).max() else { continue };
                let wieder = beginn[&r.2].range(r.0 + 1..).next().copied().unwrap_or(i64::MAX);
                r.1 = r.1.max(bis.min(wieder) - r.0);
            }
        }
        if self.swing {
            for v in 0..self.stimmen.len() {
                let paare = self.achtelpaare(v);
                // Im Schlag vor und nach der zweiten Achtel läuft die Zeit anders.
                let h = PPQ / 2;
                let um = |t: i64| match paare.range(t - h + 1..=t + h).next() {
                    Some(&s) if t <= s => s - h + (t - s + h) * 4 / 3,
                    Some(&s) => s + h / 3 + (t - s) * 2 / 3,
                    None => t,
                };
                for r in roh.iter_mut().filter(|r| r.4 == v) { (r.0, r.1) = (um(r.0), um(r.0 + r.1) - um(r.0)); }
            }
        }
        let klingt: Vec<i32> = self.instrumente().iter().flat_map(|i| vec![self.klingt(i); i.systeme.len()]).collect();
        for r in roh.iter_mut() { r.2 = (r.2 + 2 * klingt.get(r.4 / MAX_STIMMEN).copied().unwrap_or(0)).clamp(0, 254); }
        let beats = |t: i64| t as f64 / PPQ as f64;
        let mut aus: Vec<[f64; 5]> = Vec::new();
        for (ws, we, ps) in self.ablauf() {
            for &(start, dauer, m, st, v) in &roh {
                if start < ws || start >= we { continue; }
                let d = dauer.min(we - start);
                aus.push([beats(ps + start - ws), beats(d), m as f64 / 2.0, st as f64, v as f64]);
            }
        }
        aus.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap().then(a[4].partial_cmp(&b[4]).unwrap()).then(a[2].partial_cmp(&b[2]).unwrap()));
        aus
    }

    /// Wo in einer Stimme die zweite Achtel eines Paars beginnt: ein Schlag
    /// aus zwei Hälften, keine Triole und nichts Kürzeres darin.
    fn achtelpaare(&self, v: usize) -> std::collections::BTreeSet<i64> {
        let mut aus = std::collections::BTreeSet::new();
        let mut pos = 0;
        let halb = |e: &Element| e.tuole.is_none() && e.dauer >= PPQ / 2;
        let stimme = self.ausgeschrieben(v);
        for (i, e) in stimme.iter().enumerate() {
            let t = self.takt_an(pos);
            if self.taktart_an(pos).1 <= 4 && (pos - t.start + t.versatz) % PPQ == PPQ / 2 && halb(e) && i > 0 && halb(&stimme[i - 1]) { aus.insert(pos); }
            pos += e.dauer;
        }
        aus
    }

    /// Wie der Kopf `nr` eines Elements in der Zeit `d` klingt: (von, bis,
    /// Ton), der letzte reicht bis zum Ende. Verzierungen trägt der oberste.
    fn spielweise(&self, e: &Element, nr: usize, (system, pos): (usize, i64), d: i64, nach: Option<&Element>) -> Vec<(i64, i64, i32)> {
        let t = &e.koepfe[nr].ton;
        let m = t.midi();
        let gleich = |n: i64, von: i64, ton: &dyn Fn(i64) -> i32| -> Vec<(i64, i64, i32)> {
            (0..n).map(|j| (von + (d - von) * j / n, von + (d - von) * (j + 1) / n, ton(j))).collect()
        };
        if let Some(striche) = TREMOLO.iter().position(|b| e.artikel & b != 0) {
            // so viele Schläge wie Striche und Fähnchen sagen
            let schlag = PPQ.min(zerlegen(e.geschrieben())[0].0) >> (striche + 1);
            let n = (e.geschrieben() as f64 / schlag as f64).round() as i64;
            return gleich(n.clamp(1, (d / 8).max(1)), 0, &|_| m);
        }
        if e.artikel & GLISSANDO != 0 && t.trommel == 0 {
            // in der zweiten Hälfte chromatisch zum nächsten Ton
            let ziel = nach.and_then(|n| n.koepfe.get(nr).or(n.koepfe.last())).map(|k| k.ton.midi()).unwrap_or(m);
            let n = ((ziel - m).abs() as i64).min((d / 16).max(1));
            if n > 1 {
                let mut aus = vec![(0, d / 2, m)];
                aus.extend(gleich(n - 1, d / 2, &|j| m + ((ziel - m) as i64 * (j + 1) / n) as i32));
                return aus;
            }
        }
        if let Some(n) = ZIEHEN.iter().position(|b| e.artikel & b != 0).filter(|_| t.trommel == 0) {
            // angeschlagen, dann in Halbtönen hinauf; oben bleibt er
            let (n, kurz) = (n as i64 + 1, (PPQ / 4).min(d / 4));
            return (0..=n).map(|j| (if j > 0 { kurz + kurz * (j - 1) / n } else { 0 }, if j < n { kurz + kurz * j / n } else { d }, m + j as i32)).collect();
        }
        if nr + 1 < e.koepfe.len() { return vec![(0, d, m)]; }
        if e.artikel & TRILLERT != 0 {
            let hoch = self.nebenton(t, system, pos, 1);
            // ungerade viele Zweiunddreißigstel: Anfang und Ende auf dem Ton
            let n = (d / (PPQ / 8)).max(3);
            return gleich(if n % 2 == 0 { n - 1 } else { n }, 0, &|j| if j % 2 == 0 { m } else { hoch });
        }
        let folge: &[i32] = match e.artikel {
            a if a & MORDENT != 0 => &[0, -1, 0],
            a if a & PRALLER != 0 => &[0, 1, 0],
            a if a & DOPPELSCHLAG != 0 => &[1, 0, -1, 0],
            a if a & DOPPELSCHLAG_UM != 0 => &[-1, 0, 1, 0],
            _ => &[0],
        };
        // kurz gespielt, der letzte Ton hält
        let kurz = (PPQ / 8).min(d / folge.len() as i64);
        folge.iter().enumerate().map(|(j, &r)| {
            let j = j as i64;
            (kurz * j, if j as usize + 1 == folge.len() { d } else { kurz * (j + 1) }, if r == 0 { m } else { self.nebenton(t, system, pos, r) })
        }).collect()
    }

    /// Der Ton eine Stufe über (1) oder unter (-1) `t` in der Tonart bei `pos`.
    fn nebenton(&self, t: &Ton, system: usize, pos: i64, richtung: i32) -> i32 {
        if t.trommel > 0 { return t.midi(); } // ein Wirbel
        let d = t.stufe + richtung;
        let (stufe, oktave) = (d.rem_euclid(7), t.oktave + d.div_euclid(7));
        let neben = Ton { stufe, alter: tonart_alter(self.tonart_in(system, pos), stufe), oktave, zeigen: Zeigen::Regel, trommel: 0, hoeher: false }.midi();
        // ein hochalteriertes E oder H läge sonst gleich hoch
        if (neben - t.midi()) * richtung > 0 { neben.clamp(0, 127) } else { (t.midi() + richtung).clamp(0, 127) }
    }

    // ------------------------------------------------------------ Transponieren

    /// Alles um `n` Halbtöne höher: Töne, Tonarten und Akkordsymbole. Ein
    /// Intervall behält seine Schreibweise (in Quinten gerechnet: um `f`
    /// Quinten weiter wird aus c in C-Dur die Stufe 1 der neuen Tonart).
    pub fn transponieren(&mut self, n: i64) -> Ergebnis<()> {
        if !(-127..=127).contains(&n) { return Err(format!("{} Halbtoene -- erwartet -127 bis 127", n)); }
        self.versetzen(&|_| n as i32, self.geschrieben)
    }

    /// Die ganze Partitur so umschreiben, wie ihre Spieler sie lesen, oder
    /// wieder klingend; es klingt gleich.
    pub fn umschreiben(&mut self, geschrieben: bool) -> Ergebnis<()> {
        if self.geschrieben == geschrieben { return Ok(()); }
        let um: Vec<i32> = (0..self.systeme()).map(|s| self.versatz_in(s)).map(|n| if n % 12 == 0 { 0 } else if geschrieben { -n } else { n }).collect();
        self.versetzen(&|s| um.get(s).copied().unwrap_or(0), geschrieben)
    }

    /// Jedes System um so viele Halbtöne.
    fn versetzen(&mut self, um: &dyn Fn(usize) -> i32, geschrieben: bool) -> Ergebnis<()> {
        let toene = self.stimmen.iter().enumerate().flat_map(|(v, s)| s.iter().map(move |e| (v / MAX_STIMMEN, e)))
            .flat_map(|(s, e)| e.koepfe.iter().chain(e.vorschlaege.iter().flat_map(|v| v.koepfe.iter())).map(move |k| (s, k)))
            .filter(|(_, k)| k.ton.trommel == 0);
        if let Some(k) = toene.map(|(s, k)| k.ton.midi() + um(s)).find(|m| !(0..=127).contains(m)) {
            return Err(format!("ein Ton laege bei {} -- erwartet 0 bis 127", k));
        }
        let alt = self.clone();
        // Erst die Tonarten; jedes System geht danach um so viele Quinten weiter
        // wie die seine (in einer geschriebenen Partitur hat jedes eine eigene).
        self.geschrieben = geschrieben;
        self.tonart += quinten(self.tonart, um(0));
        for g in self.grenzen.values_mut() {
            if let Some(t) = &mut g.tonart { *t += quinten(*t, um(0)); }
        }
        let neu = Stueck { stimmen: Vec::new(), ..self.clone() };
        for (v, s) in self.stimmen.iter_mut().enumerate() {
            let mut pos = 0;
            let (sys, n) = (v / MAX_STIMMEN, um(v / MAX_STIMMEN));
            for e in s.iter_mut() {
                let tonart = alt.tonart_in(sys, pos);
                let f = neu.tonart_in(sys, pos) - tonart;
                for k in e.koepfe.iter_mut().chain(e.vorschlaege.iter_mut().flat_map(|v| v.koepfe.iter_mut())) {
                    if k.ton.trommel > 0 { continue; }
                    k.ton = versetzt(&k.ton, n, f).unwrap_or_else(|| Ton { hoeher: k.ton.hoeher, ..alt.schreibweise_in(k.ton.midi() + n, tonart + f) });
                }
                for v in e.vorschlaege.iter_mut() { v.koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen())); }
                e.koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen()));
                pos += e.dauer;
            }
        }
        for (&(s, pos), a) in self.anweisungen.iter_mut() {
            let f = neu.tonart_in(s, pos) - alt.tonart_in(s, pos);
            if (um(s), f) == (0, 0) { continue; }
            if let Some(t) = &mut a.akkord { *t = akkord_versetzt(t, um(s), f); }
            // Das Vorzeichen einer Ziffer gehört zu dem Ton, den sie über dem Bass meint.
            let Some(bass) = a.figuren.as_ref().and_then(|_| alt.tiefster(s, pos)) else { continue };
            for x in a.figuren.iter_mut().flatten() {
                let Some(v) = x.vorzeichen else { continue };
                let stufe = (bass.stufe + x.zahl.parse().unwrap_or(3) - 1).rem_euclid(7);
                let ton = Ton { stufe, alter: v, oktave: 4, zeigen: Zeigen::Regel, trommel: 0, hoeher: false };
                if let Some(t) = versetzt(&ton, um(s), f) { x.vorzeichen = Some(t.alter); }
            }
        }
        Ok(())
    }

    /// Der tiefste Ton, der in einem System bei `pos` klingt.
    fn tiefster(&self, system: usize, pos: i64) -> Option<Ton> {
        self.stimmen.iter().skip(system * MAX_STIMMEN).take(MAX_STIMMEN).filter_map(|s| {
            let mut p = 0;
            s.iter().find(|e| { p += e.dauer; p > pos })?.koepfe.iter().map(|k| k.ton).min_by_key(|t| t.midi())
        }).min_by_key(|t| t.midi())
    }

    // ------------------------------------------------------------ Editoren

    /// Ein Element nach seiner Nummer (über alle Stimmen gezählt, Stimme
    /// für Stimme): Stimme, Stelle in ihr, Beginn in Ticks.
    pub fn element_nr(&self, nr: usize) -> Option<(usize, usize, i64)> {
        let mut n = nr;
        for (v, s) in self.stimmen.iter().enumerate() {
            if n < s.len() {
                let start = s[..n].iter().map(|e| e.dauer).sum();
                return Some((v, n, start));
            }
            n -= s.len();
        }
        None
    }

    /// Alle Elemente auf einmal: Beginn und Dauer in Vierteln, System, Stimme.
    /// (Einzeln gefragt, zählt jede Frage die Stimme von vorn durch.)
    pub fn elemente(&self) -> Vec<[f64; 4]> {
        let mut aus = Vec::with_capacity(self.anzahl());
        for (v, s) in self.stimmen.iter().enumerate() {
            let mut t = 0;
            for e in s {
                let system = e.kreuz.unwrap_or(v / MAX_STIMMEN) + 1;
                aus.push([t as f64 / PPQ as f64, e.dauer as f64 / PPQ as f64, system as f64, (v % MAX_STIMMEN + 1) as f64]);
                t += e.dauer;
            }
        }
        aus
    }

    /// Die Noten (ihre Nummern), die am geschriebenen Tick `t` klingen.
    pub fn klingend(&self, t: i64) -> Vec<usize> {
        let mut aus = Vec::new();
        let mut nr = 0;
        for s in &self.stimmen {
            let mut p = 0;
            for e in s {
                if p <= t && t < p + e.dauer && !e.koepfe.is_empty() && !e.unsichtbar && e.artikel & STUMM == 0 { aus.push(nr); }
                p += e.dauer;
                nr += 1;
            }
        }
        aus
    }

    /// Ein Legatobogen vom Element `von` bis `bis` einer Stimme (Stellen in
    /// ihr); ein überkreuzter wird in den anderen gelegt.
    pub fn bogen_hinzu(&mut self, v: usize, von: usize, bis: usize) -> Ergebnis<()> {
        let s = &mut self.stimmen[v];
        if von >= bis { return Err("ein Bogen fuehrt von einer Note zu einer spaeteren".into()); }
        if s[von].koepfe.is_empty() || s[bis].koepfe.is_empty() { return Err("ein Bogen beginnt und endet an einer Note, nicht an einer Pause".into()); }
        let mut offen = 0u8;
        for (i, e) in s.iter().enumerate() {
            offen = offen.saturating_sub(e.legato_zu) + e.legato_auf;
            if i >= von && i < bis && offen >= MAX_LEGATO { return Err(format!("mehr als {} Legatoboegen ineinander", MAX_LEGATO)); }
        }
        s[von].legato_auf += 1;
        s[bis].legato_zu += 1;
        Ok(())
    }

    /// Die Legatobögen einer Stimme (von, bis); einer, der noch offen ist,
    /// endet bei `usize::MAX`.
    pub fn boegen(&self, v: usize) -> Vec<(usize, usize)> {
        let mut aus: Vec<(usize, usize)> = Vec::new();
        let mut offen: Vec<usize> = Vec::new();
        for (i, e) in self.stimmen[v].iter().enumerate() {
            for _ in 0..e.legato_zu { if let Some(b) = offen.pop() { aus[b].1 = i; } }
            for _ in 0..e.legato_auf { offen.push(aus.len()); aus.push((i, usize::MAX)); }
        }
        aus
    }

    /// Eine Stimme umbauen: `um` bekommt ihre Elemente und sagt, wo jedes alte
    /// danach steht (`None`: es ist weg). Die Bögen ziehen mit; wer seine
    /// Note verliert, beginnt an der nächsten und endet an der vorigen.
    pub fn umbauen(&mut self, v: usize, um: impl FnOnce(&mut Vec<Element>) -> Vec<Option<usize>>) {
        let boegen = self.boegen(v);
        let neu = um(&mut self.stimmen[v]);
        let s = &self.stimmen[v];
        let mut bleiben = Vec::new();
        for (a, b) in boegen {
            let a = neu[a..].iter().flatten().copied().find(|&i| !s[i].koepfe.is_empty());
            let b = if b == usize::MAX { Some(b) } else { neu[..=b].iter().rev().flatten().copied().find(|&i| !s[i].koepfe.is_empty()) };
            let (Some(a), Some(b)) = (a, b) else { continue };
            if a < b { bleiben.push((a, b)); }
        }
        self.boegen_setzen(v, &bleiben);
    }

    /// Die Legatobögen einer Stimme, statt derer, die sie hat.
    pub fn boegen_setzen(&mut self, v: usize, boegen: &[(usize, usize)]) {
        let s = &mut self.stimmen[v];
        for e in s.iter_mut() { e.legato_auf = 0; e.legato_zu = 0; }
        let mut offen = 0;
        for &(a, b) in boegen {
            s[a].legato_auf += 1;
            if b < usize::MAX { s[b].legato_zu += 1; } else { offen += 1; }
        }
        if let Some(l) = self.legato.get_mut(v) { *l = offen; }
    }

    /// Ein Element löschen; was danach kommt, rückt auf.
    pub fn loeschen(&mut self, v: usize, k: usize) -> Ergebnis<()> {
        if self.stimmen[v][k].tuole.is_some() { return Err("die Note gehoert zu einer Triole -- dort geht nur eine Pause (SCORE_NOTE_SET_PITCHES mit [])".into()); }
        self.umbauen(v, |s| {
            let n = s.len();
            let weg = s.remove(k);
            // Eine Stärke an ihm gilt für die nächste Note weiter.
            if let Some(e) = s.get_mut(k) { e.staerke = e.staerke.or(weg.staerke); }
            (0..n).map(|i| match i.cmp(&k) { std::cmp::Ordering::Less => Some(i), std::cmp::Ordering::Equal => None, _ => Some(i - 1) }).collect()
        });
        Ok(())
    }

    /// Ein Element vor `k` einfügen; was danach kommt, rückt weiter.
    pub fn einfuegen(&mut self, v: usize, k: usize, neu: Element) -> Ergebnis<()> {
        let s = &self.stimmen[v];
        let gruppe = |i: usize| s.get(i).and_then(|e| e.tuole).map(|t| t.ganze());
        if k > 0 && gruppe(k).is_some() && gruppe(k) == gruppe(k - 1) { return Err("mitten in einer Triole laesst sich nichts einfuegen".into()); }
        self.umbauen(v, |s| {
            let n = s.len();
            s.insert(k, neu);
            (0..n).map(|i| Some(if i < k { i } else { i + 1 })).collect()
        });
        Ok(())
    }

    /// Ein Element länger oder kürzer machen, ohne dass sich danach etwas
    /// verschiebt: kürzer lässt eine Pause, länger nimmt dem Folgenden Zeit.
    pub fn dauer_aendern(&mut self, v: usize, k: usize, neu: i64) -> Ergebnis<()> {
        let s = &self.stimmen[v];
        let alt = s[k].dauer;
        if neu == alt { return Ok(()); }
        // Wie weit reicht es: die nächsten `weg` Elemente ganz, vom danach `rest` Ticks.
        let (mut weg, mut rest) = (0, (neu - alt).max(0));
        while let Some(e) = s.get(k + 1 + weg).filter(|e| rest > 0 && e.dauer <= rest) { rest -= e.dauer; weg += 1; }
        let bis = k + weg + (rest > 0 && k + 1 + weg < s.len()) as usize;
        if s[k..=bis].iter().any(|e| e.tuole.is_some()) { return Err("die Dauer reicht in eine Triole -- dort bleibt jede Note, wie sie ist".into()); }
        self.umbauen(v, |s| {
            let n = s.len();
            s[k].dauer = neu;
            if neu < alt && k + 1 < n {
                for h in s[k].koepfe.iter_mut() { h.bogen = false; }
                s.insert(k + 1, Element::neu(vec![], alt - neu));
                return (0..n).map(|i| Some(if i <= k { i } else { i + 1 })).collect();
            }
            s.drain(k + 1..k + 1 + weg);
            if let Some(e) = s.get_mut(k + 1) { e.dauer -= rest; }
            (0..n).map(|i| if i <= k { Some(i) } else if i <= k + weg { None } else { Some(i - weg) }).collect()
        });
        Ok(())
    }

    /// Die Nummer des ersten Elements einer Stimme.
    pub fn erste_nr(&self, v: usize) -> usize { self.stimmen[..v].iter().map(|s| s.len()).sum() }
}

/// Um wie viele Quinten eine Tonart bei `n` Halbtönen weitergeht: die neue
/// hat die wenigsten Vorzeichen.
pub fn quinten(tonart: i32, n: i32) -> i32 {
    let f = (7 * n).rem_euclid(12);
    if f == 0 { return 0; }
    [f - 12, f].into_iter().min_by_key(|f| ((tonart + f).abs(), (tonart + f).signum() != tonart.signum())).unwrap()
}

/// Ein Ton um `n` Halbtöne und `f` Quinten versetzt; `None`, wenn er mehr als
/// zwei Vorzeichen bräuchte.
fn versetzt(t: &Ton, n: i32, f: i32) -> Option<Ton> {
    let stufe = (t.stufe + 4 * f).rem_euclid(7);
    let ziel = t.midi() + n;
    // die Oktave, in der die Stufe dem Ziel am nächsten liegt
    let oktave = (ziel - STAMM[stufe as usize] + 6).div_euclid(12) - 1;
    let alter = ziel - (oktave + 1) * 12 - STAMM[stufe as usize];
    ((-2..=2).contains(&alter)).then_some(Ton { stufe, alter, oktave, zeigen: t.zeigen, trommel: 0, hoeher: t.hoeher })
}

/// Ein Akkordsymbol versetzt: Grundton und Basston (`Am7/G`).
fn akkord_versetzt(text: &str, n: i32, f: i32) -> String {
    let teil = |t: &str| -> String {
        let mut z = t.chars();
        let Some(stufe) = z.next().and_then(|c| "CDEFGAB".find(if c == 'H' { 'B' } else { c })) else { return t.to_string() };
        let rest: String = z.collect();
        let b = rest.chars().take_while(|&c| c == '#' || c == 'b').collect::<String>();
        let alter = b.chars().map(|c| if c == '#' { 1 } else { -1 }).sum();
        let alt = Ton { stufe: stufe as i32, alter, oktave: 5, zeigen: Zeigen::Regel, trommel: 0, hoeher: false };
        let Some(neu) = versetzt(&alt, n, f) else { return t.to_string() };
        let vz = if neu.alter > 0 { "#" } else { "b" }.repeat(neu.alter.unsigned_abs() as usize);
        format!("{}{}{}", NAMEN[neu.stufe as usize].to_ascii_uppercase(), vz, &rest[b.len()..])
    };
    match text.split_once('/') {
        Some((a, b)) if b.starts_with(|c: char| ('A'..='H').contains(&c)) => format!("{}/{}", teil(a), teil(b)),
        _ => teil(text),
    }
}

/// Wann die Vorschläge eines Elements erklingen: (Zeit, die sie der Note
/// nehmen, je Vorschlag Beginn und Dauer). Ein durchgestrichener ist eine
/// Zweiunddreißigstel kurz, ein langer so lang wie geschrieben; zusammen
/// höchstens die halbe Note, die Nachschläge ein Viertel von ihr.
pub fn vorschlag_zeiten(e: &Element, nach: bool) -> (i64, Vec<(i64, i64)>) {
    let roh: Vec<i64> = e.vorschlaege.iter().filter(|g| g.nach == nach).map(|g| if g.schraeg { PPQ / 8 } else { g.wert }).collect();
    let summe: i64 = roh.iter().sum();
    let grenze = e.dauer / if nach { 4 } else { 2 };
    let mut ab = 0;
    let mut aus = Vec::new();
    for d in roh {
        let d = if summe > grenze { d * grenze / summe } else { d };
        aus.push((ab, d));
        ab += d;
    }
    (ab, aus)
}

/// Vorschläge (`nach`: Nachschläge) eines Elements im Notentext, mit einem
/// Leerzeichen davor; leer: keine.
pub fn vorschlaege_text(e: &Element, nach: bool) -> String {
    let da: Vec<&Vorschlag> = e.vorschlaege.iter().filter(|g| g.nach == nach).collect();
    let Some(erster) = da.first() else { return String::new() };
    let mut zeile = String::from(if nach { " {after" } else if erster.schraeg { " {grace/" } else { " {grace" });
    for g in da {
        let (w, punkte, _) = zerlegen(g.wert)[0];
        let toene = g.koepfe.iter().map(|k| k.ton.text()).collect::<Vec<_>>().join(" ");
        let toene = if g.koepfe.len() == 1 { toene } else { format!("<{}>", toene) };
        zeile.push_str(&format!(" {}/{}{}", toene, GANZE / w, ".".repeat(punkte as usize)));
    }
    zeile + " }"
}

/// Was eine Gruppe kleiner Noten öffnet.
const VORSCHLAEGE: [&str; 3] = ["{grace", "{grace/", "{after"];

/// Eine Taktart, die der Satz schreiben kann.
pub fn taktart_pruefen(a: i64, b: i64) -> Ergebnis<()> {
    if !(1..=32).contains(&a) || ![1, 2, 4, 8, 16, 32].contains(&b) {
        return Err(format!("Taktart {}/{} -- Zaehler 1 bis 32, Nenner 1, 2, 4, 8, 16 oder 32", a, b));
    }
    Ok(())
}

/// Eine Zahl ohne ".0", wenn sie ganz ist.
pub fn zahl(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{}", x) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck {
        let mut s = Stueck::neu();
        s.lesen(t).unwrap();
        s
    }

    fn midi(e: &Element) -> Vec<i32> { e.koepfe.iter().map(|k| k.ton.midi()).collect() }

    #[test]
    fn tonarten() {
        assert_eq!(tonart_lesen("C"), Ok(0));
        assert_eq!(tonart_lesen("G"), Ok(1));
        assert_eq!(tonart_lesen("Bb"), Ok(-2));
        assert_eq!(tonart_lesen("F#m"), Ok(3));
        assert_eq!(tonart_lesen("Am"), Ok(0));
        assert_eq!(tonart_lesen("Ebm"), Ok(-6));
        assert_eq!(tonart_lesen("-3"), Ok(-3));
        assert!(tonart_lesen("X").is_err());
        assert!(tonart_lesen("8").is_err());
        assert_eq!(tonart_alter(2, 3), 1); // D-Dur: Fis
        assert_eq!(tonart_alter(2, 0), 1); // Cis
        assert_eq!(tonart_alter(2, 4), 0);
        assert_eq!(tonart_alter(-1, 6), -1); // F-Dur: B
        assert_eq!(tonart_alter(-1, 2), 0);
    }

    #[test]
    fn noten_lesen() {
        let s = stueck("time=3/4 key=G c4/4 d e/8. f#5/16 | bb3/2~ b/4 r/4 g##4/16");
        assert_eq!((s.zaehler, s.nenner, s.tonart), (3, 4, 1));
        let e = &s.stimmen[0];
        assert_eq!(e.len(), 8);
        assert_eq!(midi(&e[0]), vec![60]);
        assert_eq!(e[1].dauer, PPQ);           // die Dauer gilt weiter
        assert_eq!(e[2].dauer, PPQ * 3 / 4);   // punktierte Achtel
        assert_eq!(midi(&e[3]), vec![78]);
        assert_eq!(e[3].dauer, PPQ / 4);
        assert_eq!(midi(&e[4]), vec![58]);
        assert!(e[4].koepfe[0].bogen);
        assert_eq!(midi(&e[5]), vec![59]); // Oktave gilt weiter
        assert!(e[6].koepfe.is_empty());
        assert_eq!(midi(&e[7]), vec![69]);
        assert_eq!(e[7].koepfe[0].ton.stufe, 4);
    }

    #[test]
    fn akkorde_lesen() {
        let s = stueck("<c4 e g>/2 <g3 b d4~ f>/4.~ <d4 g3 b f4>/8 |<c4 e>");
        let e = &s.stimmen[0];
        assert_eq!(e.len(), 4);
        assert_eq!(midi(&e[0]), vec![60, 64, 67]);
        assert_eq!(e[0].dauer, 2 * PPQ);
        // aufsteigend geordnet; ~ hinter > bindet alle, ~ am Ton nur ihn
        assert_eq!(midi(&e[1]), vec![55, 59, 62, 65]);
        assert!(e[1].koepfe.iter().all(|k| k.bogen));
        assert_eq!(midi(&e[2]), vec![55, 59, 62, 65]);
        assert!(e[2].koepfe.iter().all(|k| !k.bogen));
        // ohne Dauer: die letzte (Achtel), Taktstrich direkt am Akkord
        assert_eq!(e[3].dauer, PPQ / 2);
        let s = stueck("<c4 e~ g>/4");
        let b: Vec<bool> = s.stimmen[0][0].koepfe.iter().map(|k| k.bogen).collect();
        assert_eq!(b, vec![false, true, false]);
    }

    #[test]
    fn fehler_im_notentext() {
        let mut s = Stueck::neu();
        assert_eq!(s.lesen("c4/4 d |").unwrap_err(), "Taktstrich in Takt 1: der Takt hat erst 2 von 4 Vierteln");
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("q4").contains("weder Note noch Pause"));
        assert!(f("c4/3").contains("Dauer /3"));
        assert!(f("c4 tempo=9").contains("erwartet 10 bis 1000"));
        assert!(f("c4 mark=\"A\"").contains("'mark=' in Takt 1"));
        assert!(f("c4 above=rit.").contains("Anfuehrungszeichen"));
        assert!(f("numbers=1").contains("on oder off"));
        assert!(f("c4 clef=x").contains("erwartet treble"));
        assert!(f("r~").contains("keinen Haltebogen"));
        assert!(f("r4").contains("keine Oktave"));
        assert!(f("!ffff").contains("Staerke"));
        assert!(f("c#n4").contains("Aufloesung"));
        assert!(f("<c4 e").contains("nicht geschlossen"));
        assert!(f("<c4/4 e>").contains("hinter '>'"));
        assert!(f("<c4 r>").contains("im Akkord"));
        assert!(f("<>").contains("leerer Akkord"));
        assert!(f("c4 >/4").contains("ohne '<'"));
    }

    #[test]
    fn ganztaktpause_fuellt_den_takt() {
        let s = stueck("time=3/4 c4/4 R | R");
        assert_eq!(s.stimmen[0][1].dauer, 2 * PPQ);
        assert_eq!(s.stimmen[0][2].dauer, 3 * PPQ);
    }

    #[test]
    fn zerlegen_in_schreibbare_werte() {
        assert_eq!(zerlegen(PPQ), vec![(PPQ, 0, PPQ)]);
        assert_eq!(zerlegen(PPQ * 3 / 2), vec![(PPQ, 1, PPQ * 3 / 2)]);
        assert_eq!(zerlegen(PPQ * 5 / 2), vec![(2 * PPQ, 0, 2 * PPQ), (PPQ / 2, 0, PPQ / 2)]);
        assert_eq!(zerlegen(PPQ * 7 / 4), vec![(PPQ, 2, PPQ * 7 / 4)]);
        assert!(schreibbar(GANZE / 64));
        assert!(!schreibbar(PPQ * 5 / 4));
    }

    #[test]
    fn schreibweise_nach_tonart() {
        let mut s = Stueck::neu();
        assert_eq!(s.schreibweise(61), Ton { stufe: 0, alter: 1, oktave: 4, zeigen: Zeigen::Regel, trommel: 0, hoeher: false });
        s.tonart = -3;
        assert_eq!(s.schreibweise(61), Ton { stufe: 1, alter: -1, oktave: 4, zeigen: Zeigen::Regel, trommel: 0, hoeher: false });
        assert_eq!(s.schreibweise(63).stufe, 2); // Es aus der Tonart
        s.tonart = 7; // Cis-Dur: H# statt C
        let t = s.schreibweise(60);
        assert_eq!((t.stufe, t.alter, t.oktave), (6, 1, 3));
        assert_eq!(t.midi(), 60);
        s.tonart = -7; // Ces-Dur: Ces statt H
        let t = s.schreibweise(71);
        assert_eq!((t.stufe, t.alter, t.oktave), (0, -1, 5));
        assert_eq!(t.midi(), 71);
    }

    #[test]
    fn rundweg_als_text() {
        // Liedtext: Silben, Trennung, Melisma; Pausen und Fortsetzungen
        // eines Haltebogens nehmen keine Silbe
        let s = silben_lesen("Al-le mei- ne -- Ent _ chen, Schwan-");
        let texte: Vec<(&str, bool)> = s.iter().map(|s| (s.text.as_str(), s.trenn)).collect();
        assert_eq!(texte, vec![("Al", true), ("le", false), ("mei", true), ("ne", true), ("Ent", false), ("", false), ("chen,", false), ("Schwan", true)]);
        assert_eq!(silben_text(&s), "Al-le mei-ne-Ent _ chen, Schwan-");
        assert_eq!(silben_lesen(&silben_text(&s)), s);
        let l = stueck("lyrics=\"A-B C\" lyrics2=\"x _ y\" c4/4 r d~ d | e lyrics=\"D\" f g a |");
        let silbe = |i: usize, n: u8| l.stimmen[0][i].silbe(n).map(|s| s.text.clone());
        assert_eq!((silbe(0, 0), silbe(1, 0), silbe(2, 0), silbe(3, 0), silbe(4, 0)), (Some("A".into()), None, Some("B".into()), None, Some("C".into())));
        assert_eq!((silbe(0, 1), silbe(2, 1), silbe(4, 1)), (Some("x".into()), Some("".into()), Some("y".into())));
        assert_eq!((silbe(5, 0), silbe(6, 0)), (Some("D".into()), None));
        assert_eq!(stueck(&l.text()).stimmen, l.stimmen);
        assert_eq!(stueck(&l.text()).text(), l.text());
        // eine Note ohne Silbe zwischen zwei Folgen bleibt ohne
        let g = stueck("lyrics=\"A\" c4/4 d lyrics=\"B\" e f");
        assert!(g.stimmen[0][1].silben.is_empty());
        assert_eq!(stueck(&g.text()).stimmen, g.stimmen);
        // SCORE_ADD_NOTE nimmt die wartenden Silben ebenso
        let mut h = stueck("lyrics=\"la li\"");
        h.hinzu(vec![Kopf { ton: h.schreibweise(60), bogen: false }], PPQ);
        assert_eq!(h.stimmen[0][0].silbe(0).unwrap().text, "la");

        // Umbrueche stehen zwischen zwei Takten und gehen mit
        let u = stueck("time=1/4 c4/4 | d break | e pagebreak | f |");
        assert_eq!(u.grenzen.get(&PPQ).map_or(0, |g| g.umbruch), 0);
        assert_eq!(u.grenzen[&(2 * PPQ)].umbruch, 1);
        assert_eq!(u.grenzen[&(3 * PPQ)].umbruch, 2);
        assert_eq!(stueck(&u.text()).text(), u.text());
        let mut f = Stueck::neu();
        assert!(f.lesen("break c4/4").unwrap_err().contains("Anfang"));
        let mut f = Stueck::neu();
        assert!(f.lesen("c4/8 break").unwrap_err().contains("Takt 1"));

        // Angaben in Anfuehrungszeichen: Leerzeichen, % und maskierte Zeichen
        let a = stueck("title=\"Alle % meine\" composer=\"Sag \\\"Hallo\\\" \\\\ du\" c4/4 % Kommentar\nsubtitle=\"Kinderlied\"");
        assert_eq!(a.angaben[0], "Alle % meine");
        assert_eq!(a.angaben[1], "Kinderlied");
        assert_eq!(a.angaben[2], "Sag \"Hallo\" \\ du");
        let b = stueck(&a.text());
        assert_eq!(b.angaben, a.angaben);
        assert_eq!(b.text(), a.text());
        let mut f = Stueck::neu();
        assert!(f.lesen("title=Alle").unwrap_err().contains("Anfuehrungszeichen"));

        let s = stueck("time=6/8 key=Eb clef=bass tempo=72.5 !p c3/8. d/16 e/8 f/4.~ | f/2. | eb3/4 R | <c3 e g~>/4. <g3 c4>/4. |");
        let t = s.text();
        assert!(t.starts_with("time=6/8 key=Eb clef=bass tempo=72.5\n"), "{}", t);
        assert!(t.contains("<c3 e3 g3~>/4. <g3 c4>/4. |"), "{}", t);
        let mut zurueck = Stueck::neu();
        zurueck.lesen(&t).unwrap();
        assert_eq!(zurueck.stimmen[0], s.stimmen[0]);
        assert_eq!(zurueck.text(), t);
    }

    #[test]
    fn ereignisse_ziehen_haltebogen_zusammen() {
        let s = stueck("tempo=60 c4/4~ c/8 d/8 !f r/4 e/4~ f/4");
        let e = s.ereignisse();
        assert_eq!(e, vec![
            [0.0, 1.5, 60.0, 80.0, 0.0],
            [1.5, 0.5, 62.0, 80.0, 0.0],
            [3.0, 1.0, 64.0, 96.0, 0.0],
            [4.0, 1.0, 65.0, 96.0, 0.0],
        ]);
    }

    #[test]
    fn ereignisse_von_akkorden() {
        // c und g gebunden in den naechsten Akkord, e nicht; e4 dort neu.
        let s = stueck("<c4~ e g~>/4 <c4 e g>/4");
        let e = s.ereignisse();
        assert_eq!(e, vec![
            [0.0, 2.0, 60.0, 80.0, 0.0],
            [0.0, 1.0, 64.0, 80.0, 0.0],
            [0.0, 2.0, 67.0, 80.0, 0.0],
            [1.0, 1.0, 64.0, 80.0, 0.0],
        ]);
    }

    #[test]
    fn stimmen_lesen() {
        let s = stueck("c5/2 d | voice=2 c4/1 | voice=1 e5/1 |");
        assert_eq!(s.stimmen.len(), 2);
        assert_eq!(s.stimmen[0].len(), 3);
        assert_eq!(s.stimmen[1].len(), 1);
        assert_eq!(s.laenge_von(0), 8 * PPQ);
        assert_eq!(s.laenge_von(1), 4 * PPQ);
        assert_eq!(s.laenge(), 8 * PPQ);
        assert_eq!(s.anzahl(), 4);
        // R und | rechnen in der eigenen Stimme
        let s = stueck("c5/1 | voice=2 c4/4 R |");
        assert_eq!(s.stimmen[1][1].dauer, 3 * PPQ);
        let s = stueck("voice=2 s/2 c4/2");
        assert!(s.stimmen[1][0].unsichtbar && s.stimmen[1][0].koepfe.is_empty());
        assert!(Stueck::neu().lesen("voice=5").unwrap_err().contains("1 bis 4"));
    }

    #[test]
    fn triolen_lesen() {
        let s = stueck("{3 c4/8 d e} {5:4 c/16 d e f g} {3 <c4 e>/4 r e} f/2");
        let e = &s.stimmen[0];
        assert_eq!(e.len(), 12);
        assert_eq!(e[0].dauer, PPQ / 3);
        assert_eq!(e[0].geschrieben(), PPQ / 2);
        assert_eq!(e[0].tuole, Some(Tuole::neu(3, 2, 1)));
        assert_eq!(e[3].dauer, PPQ / 5);
        assert_eq!(e[3].tuole.unwrap().gruppe, 2);
        assert_eq!(e[8].dauer, 2 * PPQ / 3);
        assert!(e[9].koepfe.is_empty() && e[9].tuole.is_some());
        assert_eq!(e[11].tuole, None);
        assert_eq!(s.laenge(), 1 * PPQ + PPQ + 2 * PPQ + 2 * PPQ);
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("{3 c4/8 d").contains("nicht geschlossen"));
        assert!(f("c4/4 }").contains("ohne '{'"));
        assert!(f("{3 {3 {3 c4/8}").contains("ineinander"));
        assert!(f("{trem2 {3 c4/8}").contains("ineinander"));
        assert!(f("{3 {trem2 c4/8 d }").contains("in einer Triole"));
        assert!(f("{3 }").contains("leere"));
        assert!(f("{x c4/8}").contains("erwartet etwa"));
        assert!(f("{3 R}").contains("R in einer Triole"));
    }

    #[test]
    fn triolen_ineinander_und_ueber_den_taktstrich() {
        let s = stueck("time=2/4 {3 c5/4 {3 d/8 e f } g/4 } | {5:4 a/8 {3:2 b/16 a g } f/8 e d } |");
        let e = &s.stimmen[0];
        assert_eq!(e.iter().take(5).map(|e| e.dauer * 9 / PPQ).collect::<Vec<_>>(), [6, 2, 2, 2, 6]);
        assert_eq!((e[1].geschrieben(), e[1].tuole.unwrap().eigenes(), e[0].tuole.unwrap().ganze()), (PPQ / 2, (3, 2), e[1].tuole.unwrap().ganze()));
        assert!(s.text().contains("{3:2 c5/4 {3:2 d5/8 e5/8 f5/8 } g5/4 }"), "{}", s.text());
        assert_eq!(stueck(&s.text()).stimmen, s.stimmen);
        // Eine innere am Ende und zwei innere nebeneinander
        for t in ["time=2/4 {3 c5/4 d {3 d/8 e f } } |", "time=1/4 {3 {3 d5/16 e f } {3 g/16 f e } {3 d/16 e f } } |"] {
            assert_eq!(stueck(&stueck(t).text()).stimmen, stueck(t).stimmen);
        }
        // Über den Taktstrich, auch mit einem Wechsel dort
        let s = stueck("time=2/4 c5/4 {3 d/4 e/8~ || key=G e/8 f/4 } g/4 |");
        assert_eq!((s.laenge(), s.takte(), s.tonart_an(2 * PPQ)), (4 * PPQ, 2, 1));
        assert!(s.text().contains("e5/8~ || key=G e5/8 f5/4 } g5/4"), "{}", s.text());
        assert_eq!(stueck(&s.text()).stimmen, s.stimmen);
        // Große Gruppen gehen auf
        for n in [11, 13, 17, 19, 22] { assert_eq!(stueck(&format!("{{{}:8 c5/8{} }}", n, " d".repeat(n - 1))).laenge(), 4 * PPQ, "{}", n); }
        // Eine Stelle mitten in einer Note
        let s = stueck("\"Am\"@0.6667 c4/1 | {11:8 c/8 d e \"C\" f g a b c5 d e f } |");
        assert_eq!(s.anweisungen.keys().map(|k| k.1).collect::<Vec<_>>(), [2 * PPQ / 3, 4 * PPQ + 12 * PPQ / 11]);
        assert_eq!(stueck(&s.text()).anweisungen, s.anweisungen);
        let mut s = stueck("c4/1 | d/1 |");
        s.anweisung(0, 12 * PPQ / 11).akkord = Some("C".into());
        assert_eq!(stueck(&s.text()).anweisungen, s.anweisungen);
    }

    #[test]
    fn rundweg_mit_stimmen_und_triolen() {
        let s = stueck("time=2/4 !f {3 c5/8 d e} f5/4 | <e5 g>/2 | voice=2 c4/2 | s/4 {3 g3/8 a b} |");
        let t = s.text();
        assert!(t.contains("{3:2 c5/8 d5/8 e5/8 }"), "{}", t);
        assert!(t.contains("\nvoice=2\n"), "{}", t);
        assert!(t.contains("s/4"), "{}", t);
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!(z.stimmen, s.stimmen);
        assert_eq!(z.text(), t);
    }

    #[test]
    fn ereignisse_je_stimme() {
        let s = stueck("!f c5/2 d5 | voice=2 c4/1 |");
        let e = s.ereignisse();
        assert_eq!(e, vec![
            [0.0, 2.0, 72.0, 96.0, 0.0],
            [0.0, 4.0, 60.0, 80.0, 1.0],
            [2.0, 2.0, 74.0, 96.0, 0.0],
        ]);
        let s = stueck("{3 c4/8 d e} r/4 r/2");
        let e = s.ereignisse();
        assert!((e[1][0] - 1.0 / 3.0).abs() < 1e-12 && (e[1][1] - 1.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn artikulation_und_legato_lesen() {
        let s = stueck("c4/4-.( d-> e--)-^ <c4 e g>/4-fermata | r/1-fermata");
        let e = &s.stimmen[0];
        assert_eq!(e[0].artikel, STACCATO);
        assert!(e[0].legato_auf == 1 && e[0].legato_zu == 0);
        assert_eq!(e[1].artikel, AKZENT);
        assert_eq!(e[2].artikel, TENUTO | MARCATO);
        assert_eq!(e[2].legato_zu, 1);
        assert_eq!(e[3].artikel, FERMATE);
        assert_eq!(e[4].artikel, FERMATE);
        // ein Bogen endet und der naechste beginnt auf derselben Note
        let s = stueck("c4/4( d)( e f)");
        assert!(s.stimmen[0][1].legato_zu == 1 && s.stimmen[0][1].legato_auf == 1);
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("c4/4)").contains("ohne '('"));
        assert!(f("c4/4()").contains("auf einer Note"));
        assert!(f("c4/4-y").contains("unbekannte Artikulation"));
        assert!(f("r/4-.").contains("nur eine Fermate"));
        assert!(f("r/4(").contains("keinen Legatobogen"));
        // ein offener Bogen darf ueber SCORE_ADD hinweg weiterlaufen
        let mut s = stueck("c4/4( d");
        s.lesen("e f)").unwrap();
        assert_eq!(s.stimmen[0][3].legato_zu, 1);
    }

    #[test]
    fn verschachtelte_boegen_lesen() {
        let s = stueck("c4/4(( d) e( f)) | g/4( a( b) c5) |");
        let e = &s.stimmen[0];
        let z: Vec<(u8, u8)> = e.iter().map(|e| (e.legato_auf, e.legato_zu)).collect();
        assert_eq!(z, vec![(2, 0), (0, 1), (1, 0), (0, 2), (1, 0), (1, 0), (0, 1), (0, 1)]);
        let t = s.text();
        assert!(t.contains("c4/4(( d4/4) e4/4( f4/4)) | g4/4( a4/4( b4/4) c5/4) |"), "{}", t);
        let mut w = Stueck::neu();
        w.lesen(&t).unwrap();
        assert_eq!(w.stimmen, s.stimmen);
        // ein Bogen weiter, und innen ein neuer auf derselben Note
        let s = stueck("c4/4(( d)( e))");
        assert_eq!((s.stimmen[0][1].legato_zu, s.stimmen[0][1].legato_auf), (1, 1));
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("c4/4( d))").contains("ohne '('"));
        assert!(f("c4/4((((( d").contains("mehr als 4"));
        assert!(f("c4/4)(").contains("auf einer Note"));
    }

    /// Die gespielten Takte (ab 0) eines Stücks im 1/4-Takt.
    fn gespielt(t: &str) -> String {
        stueck(&format!("time=1/4 {}", t)).ablauf().iter().flat_map(|l| (l.0..l.1).step_by(PPQ as usize)).map(|p| (p / PPQ).to_string()).collect()
    }

    #[test]
    fn mehr_als_zwei_durchgaenge() {
        assert_eq!(gespielt("|: c4/4 | d :|x3 e |"), "0101012");
        assert_eq!(gespielt("|: c4/4 | [1,2 d :| [3 e ] | f | g :|"), "010102343434".replace("343434", "3434"));
        assert_eq!(gespielt("|: c4/4 | [1-3 d :| [4 e |"), "01010102");
        assert_eq!(gespielt("|: c4/4 | [1 d :| [2 e :| [3 f ] | g |"), "0102034");
        // die einzige Klammer: danach geht es ohne sie weiter
        assert_eq!(gespielt("|: c4/4 | [1 d :| e | f :| g |"), "01023234");
        assert_eq!(gespielt("|: c4/4 | [1,2 d :| e |"), "010102");
        // zwei Wiederholungen hintereinander
        assert_eq!(gespielt("|: c4/4 | d :| e | f :| g |"), "010123234");
        // nach einem Sprung gilt die letzte Klammer, und nichts wiederholt sich
        assert_eq!(gespielt("|: c4/4 | [1,2 d :| [3 e ] | f dc |"), "0101023023");
        let t = stueck("time=1/4 |: c4/4 | [1,2 d :| [3-5 e :|x2 f :| x4").text();
        assert!(t.contains("[1,2 d4/4 :| [3-5 e4/4 :| f4/4 :| x4"), "{}", t);
        assert_eq!(stueck(&t).text(), t);
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("c4/1 | [1, d").contains("[1,2"));
        assert!(f("c4/1 | [3-1 d").contains("[1,2"));
        assert!(f("c4/1 | x3").contains("ohne ':|'"));
        assert!(f("c4/1 :| x1").contains("x2 bis x9"));
    }

    #[test]
    fn wie_der_takt_davor() {
        let toene = |t: &str| stueck(t).ereignisse().iter().map(|e| (e[0], e[2] as i32)).collect::<Vec<_>>();
        assert_eq!(toene("time=2/4 c4/4 d | sim | sim | e/2 |"), toene("time=2/4 c4/4 d | c d | c d | e/2 |"));
        // (ein Tremolo am Taktstrich greift nicht in den Takt danach)
        assert_eq!(toene("time=2/4 {trem3 c4/2 e } | sim |"), toene("time=2/4 {trem3 c4/2 e } | {trem3 c e } |"));
        // die Stimme darunter geht weiter
        assert_eq!(toene("time=1/4 {3 c4/8 d e } | sim | voice=2 g3/4 | a |"), toene("time=1/4 {3 c4/8 d e } | {3 c d e } | voice=2 g3/4 | a |"));
        let s = stueck("time=2/4 c4/4 d | !f sim | e/2 |");
        assert!(s.text().contains("| !f sim | e4/2 |"), "{}", s.text());
        assert_eq!(stueck(&s.text()).stimmen, s.stimmen);
        assert_eq!(s.ereignisse()[2][3], staerke_lesen("f").unwrap() as f64);
        // wer davor etwas einfuegt, verschiebt es: dann ist es eine Pause
        let mut s = stueck("time=2/4 c4/4 d | sim |");
        s.einfuegen(0, 0, Element::neu(vec![], PPQ)).unwrap();
        assert!(!s.text().contains("sim") && s.ereignisse().len() == 2, "{}", s.text());
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("sim").contains("Takt davor"));
        assert!(f("c4/1 | time=3/4 sim").contains("gleich langen"));
        assert!(f("c4/1 | d/4 sim").contains("mitten im Takt"));
    }

    #[test]
    fn dc_und_ds_lesen_und_spielen() {
        let takte = |t: &str| -> Vec<i64> {
            let s = stueck(t);
            s.ablauf().iter().flat_map(|l| (l.0..l.1).step_by(PPQ as usize)).map(|p| p / PPQ).collect()
        };
        // D.C. al Fine: A B C D, dann A B
        assert_eq!(takte("time=1/4 c4/4 | d fine | e | f dc |"), vec![0, 1, 2, 3, 0, 1]);
        // D.S. al Coda: A [B C] D, Segno vor B, dann B, zur Coda (E)
        let t = "time=1/4 c4/4 | segno d | e tocoda | f ds | coda g |";
        assert_eq!(takte(t), vec![0, 1, 2, 3, 1, 2, 4]);
        // Nach dem Sprung keine Wiederholung, nur die letzte Klammer
        assert_eq!(takte("time=1/4 |: c4/4 | [1 d :| [2 e ] | f dc |"), vec![0, 1, 0, 2, 3, 0, 2, 3]);
        // D.C. ohne Fine: bis zum Ende (ein zweites Mal ueber den Sprung hinweg)
        assert_eq!(takte("time=1/4 c4/4 | d dc |"), vec![0, 1, 0, 1]);
        // Text hin und zurueck
        let s = stueck(t);
        let txt = s.text();
        assert!(txt.contains("| segno d4/4 | e4/4 | tocoda f4/4 | ds coda\ng4/4 |"), "{}", txt);
        let mut w = Stueck::neu();
        w.lesen(&txt).unwrap();
        assert_eq!(w.grenzen, s.grenzen);
        assert_eq!(w.ablauf(), s.ablauf());
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("time=1/4 c4/4 | d ds |").contains("ohne 'segno'"));
        assert!(f("fine c4/4").contains("am Anfang"));
        assert!(f("time=1/4 c4/4 | dc d | dc").contains("nur ein D.C."));
        assert!(f("c4/4 dc").contains("Takt 1"));
    }

    #[test]
    fn artikulation_im_klang() {
        let s = stueck("c4/4-. d-> e-^ f");
        let e = s.ereignisse();
        assert_eq!(e[0][1], 0.5);
        assert_eq!(e[1][3], 96.0);
        assert_eq!(e[2][3], 104.0);
        assert_eq!(e[3][1], 1.0);
        // Staccato an einer gebundenen Note kuerzt erst das Ende.
        let s = stueck("c4/4~-. c4/4-.");
        assert_eq!(s.ereignisse()[0][1], 1.5);
    }

    #[test]
    fn takt_und_tonartwechsel() {
        let s = stueck("time=4/4 c4/1 | time=3/4 key=D d4/2. | e/2. | time=6/8 key=Bb f/4. g/4. |");
        assert_eq!(s.takt_an(0), Takt { nr: 0, start: 0, laenge: 4 * PPQ, versatz: 0, zahl: 1 });
        assert_eq!(s.takt_an(4 * PPQ), Takt { nr: 1, start: 4 * PPQ, laenge: 3 * PPQ, versatz: 0, zahl: 2 });
        assert_eq!(s.takt_an(8 * PPQ), Takt { nr: 2, start: 7 * PPQ, laenge: 3 * PPQ, versatz: 0, zahl: 3 });
        assert_eq!(s.takt_an(10 * PPQ), Takt { nr: 3, start: 10 * PPQ, laenge: 3 * PPQ, versatz: 0, zahl: 4 });
        assert_eq!(s.takte(), 4);
        assert_eq!(s.tonart_an(5 * PPQ), 2);
        assert_eq!(s.tonart_an(11 * PPQ), -2);
        assert_eq!(s.taktart_an(11 * PPQ), (6, 8));
        // R fuellt den Takt nach seinem Mass
        let s2 = stueck("c4/1 | time=3/4 R | c4/4 R |");
        assert_eq!(s2.stimmen[0][1].dauer, 3 * PPQ);
        assert_eq!(s2.stimmen[0][3].dauer, 2 * PPQ);
        // Rundweg
        let t = s.text();
        assert!(t.contains("| time=3/4 key=D d4/2."), "{}", t);
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!(z.grenzen, s.grenzen);
        assert_eq!(z.text(), t);
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("c4/4 time=3/4").contains("'time=' in Takt 1"));
        assert!(f("c4/1 | voice=2 c4/1 | c4/1 | voice=1 time=3/4").contains("reicht schon weiter"));
        // eine zweite Stimme schreibt denselben Wechsel ohne Fehler mit
        let s = stueck("c4/1 | time=3/4 d/2. | voice=2 c3/1 | time=3/4 d3/2. |");
        assert_eq!(s.grenzen.len(), 1);
        // die Schreibweise nach der Tonart an der Stelle
        let mut s = stueck("c4/1 | key=Eb");
        assert_eq!(s.schreibweise(63).stufe, 2);
        s.stimme_waehlen(1).unwrap();
    }

    #[test]
    fn wann_eine_stelle_zum_ersten_mal_klingt() {
        let ab = |t: &str, b: i64| { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s.gespielt_ab(b * PPQ).map(|t| t / PPQ) };
        let t = "|: c4/1 | [1 d :| [2 e | f |";
        assert_eq!([ab(t, 1), ab(t, 6), ab(t, 9), ab(t, 12)], [Some(1), Some(6), Some(13), Some(16)]);
        // die zweite Klammer ueberspringt die erste; hinter dem Schluss klingt nichts
        assert_eq!([ab("c4/1 | d |", 8), ab("c4/1 | d |", 4)], [None, Some(4)]);
    }

    #[test]
    fn wiederholungen_lesen_und_abspielen() {
        // A |: B C :| D -- gespielt A B C B C D
        let s = stueck("time=1/4 c4/4 |: d | e :| f |");
        assert!(s.grenzen[&PPQ].auf && s.grenzen[&(3 * PPQ)].zu);
        let ab = s.ablauf();
        assert_eq!(ab, vec![(0, 3 * PPQ, 0), (PPQ, 4 * PPQ, 3 * PPQ)]);
        let toene: Vec<i32> = s.ereignisse().iter().map(|e| e[2] as i32).collect();
        assert_eq!(toene, vec![60, 62, 64, 62, 64, 65]);
        assert_eq!(s.spiel_laenge(), 6 * PPQ);
        assert_eq!(s.geschrieben_an(3 * PPQ), PPQ);
        // Klammern: |: A [1 B :| [2 C | D -- gespielt A B A C D
        let s = stueck("time=1/4 |: c4/4 [1 d :| [2 e ] | f |");
        let toene: Vec<i32> = s.ereignisse().iter().map(|e| e[2] as i32).collect();
        assert_eq!(toene, vec![60, 62, 60, 64, 65]);
        // ohne |: von vorn; :|: zweimal
        let s = stueck("time=1/4 c4/4 :|: d :| e |");
        let toene: Vec<i32> = s.ereignisse().iter().map(|e| e[2] as i32).collect();
        assert_eq!(toene, vec![60, 60, 62, 62, 64]);
        // Rundweg
        let s = stueck("time=1/4 |: c4/4 [1 d :| [2 e ] || f |");
        let t = s.text();
        assert!(t.contains("|: c4/4 | [1 d4/4 :| [2 e4/4 ] || f4/4 |"), "{}", t);
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!(z.grenzen, s.grenzen);
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f(":| c4/1").contains("am Anfang"));
        assert!(f("c4/4 :|").contains("Takt 1"));
        assert!(f("c4/1 [0").contains("[1 bis [9"));
        assert!(f("c4/1 |||").contains("erwartet"));
    }

    #[test]
    fn systeme_lesen() {
        let s = stueck("time=2/4 c5/2 | voice=2 e4/2 | staff=2 clef=bass c3/2 | voice=2 c2/2 |");
        assert_eq!(s.systeme(), 2);
        assert_eq!(s.schluessel, vec![Schluessel::Violin, Schluessel::Bass]);
        assert_eq!(s.stimmen[4].len(), 1);
        assert_eq!(s.stimmen[5].len(), 1);
        let t = s.text();
        assert!(t.contains("\nstaff=2 clef=bass\nvoice=1\nc3/2 |\nvoice=2\nc2/2 |"), "{}", t);
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!(z.stimmen, s.stimmen);
        assert_eq!(z.schluessel, s.schluessel);
        let ev = s.ereignisse();
        assert_eq!(ev.iter().map(|e| e[4] as i32).collect::<Vec<_>>(), vec![0, 1, 4, 5]);
        assert!(Stueck::neu().lesen("staff=17").unwrap_err().contains("1 bis 16"));
        // ein System ohne Noten bleibt im Text
        let s = stueck("c4/1 | staff=2 clef=bass");
        assert!(s.text().ends_with("staff=2 clef=bass\n"), "{}", s.text());
    }

    #[test]
    fn schluesselwechsel_lesen() {
        let s = stueck("c4/1 | clef=bass c3/1 | d3/2 clef=treble e5/2 |");
        assert_eq!(s.schluessel_an(0, 0), Schluessel::Violin);
        assert_eq!(s.schluessel_an(0, 4 * PPQ), Schluessel::Bass);
        assert_eq!(s.schluessel_an(0, 9 * PPQ), Schluessel::Bass);
        assert_eq!(s.schluessel_an(0, 10 * PPQ), Schluessel::Violin);
        // An der Stelle 0 setzt clef= den ersten Schluessel, auch wenn eine
        // andere Stimme schon Noten hat.
        let s = stueck("c4/1 | voice=2 clef=alto c4/1 |");
        assert_eq!(s.schluessel[0], Schluessel::Alt);
        assert!(s.schluessel_wechsel.is_empty());
        let mut s = stueck("c4/1 | clef=bass c3/1 | d3/2 clef=treble e5/2 | clef=treble f5/1 |");
        assert_eq!(s.schluessel_wechsel.len(), 2); // der dritte aendert nichts
        let t = s.text();
        assert!(t.contains("| clef=bass c3/1 | d3/2 clef=treble e5/2 |"), "{}", t);
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!(z.schluessel_wechsel, s.schluessel_wechsel);
        assert_eq!(z.text(), t);
        // am Ende der Stimme, fuer die naechsten Noten
        s.lesen("clef=alto").unwrap();
        assert!(s.text().trim_end().ends_with("|\nclef=alto"), "{}", s.text());
        // im zweiten System, und in einer zweiten Stimme mitten in deren Takt
        let s = stueck("c5/1 | staff=2 clef=bass c3/1 | voice=2 c2/2 clef=treble g4/2 |");
        assert_eq!(s.schluessel_an(1, 2 * PPQ), Schluessel::Violin);
        assert_eq!(s.schluessel_an(0, 2 * PPQ), Schluessel::Violin);
        let mut z = Stueck::neu();
        z.lesen(&s.text()).unwrap();
        assert_eq!(z.schluessel_wechsel, s.schluessel_wechsel);
    }

    #[test]
    fn nachschlaege() {
        let t = "time=4/4 key=G clef=treble tempo=120\n{grace/ a5/8 } g5/2-tr {after f#5/16 g5/16 } {3:2 a5/4 b5/4 c6/4 {after <g4 d5>/8 } } | a5/1~ | a5/4 {after g#5/8. } r/2. |\n";
        let s = stueck(t);
        assert_eq!(s.text(), t);
        // die Dauer gilt wie vor der Gruppe weiter, der Ton davor klingt kürzer
        let s = stueck("c5/2 {after d/8 } e e/1 {after d/16 e f g } c4/4 {after d/4 }");
        assert_eq!(s.stimmen[0][1].dauer, 2 * PPQ);
        let e: Vec<(f64, f64, f64)> = s.ereignisse().iter().map(|e| (e[0], e[1], e[2])).collect();
        assert_eq!(e[..3], [(0.0, 1.5, 72.0), (1.5, 0.5, 74.0), (2.0, 2.0, 76.0)]);
        assert_eq!(e[3..6], [(4.0, 3.0, 76.0), (7.0, 0.25, 74.0), (7.25, 0.25, 76.0)]);
        assert_eq!(e[8..], [(8.0, 0.75, 60.0), (8.75, 0.25, 62.0)]);
        // mit einem Vorschlag bleibt von der Note noch etwas
        let s = stueck("{grace d5/2 } c5/4 {after d/2 }");
        assert_eq!(s.ereignisse().iter().map(|e| e[1]).collect::<Vec<_>>(), [0.5, 0.25, 0.25]);
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        for t in ["{after c/8 } d", "r/4 {after c/8 }", "staff=2 {after c/8 }"] { assert!(f(t).contains("hinter einer Note"), "{}", t); }
        assert!(f("c/4 {after }").contains("'{after }'"));
        assert!(f("c/4 {after d/8").contains("nicht geschlossen"));
    }

    #[test]
    fn vorschlaege_lesen() {
        let s = stueck("c5/4 {grace d5/16 e} f5/4 {grace/ <c5 e>/8} d5 e/2");
        let e = &s.stimmen[0];
        assert_eq!(e.len(), 4);
        assert_eq!(e[1].vorschlaege.len(), 2);
        assert_eq!(e[1].vorschlaege[0].wert, PPQ / 4);
        assert!(!e[1].vorschlaege[0].schraeg);
        assert_eq!(midi(&e[1]), vec![77]);
        // Die Dauer nach dem Vorschlag ist wieder die davor (Viertel).
        assert_eq!(e[1].dauer, PPQ);
        assert_eq!(e[2].dauer, PPQ);
        assert!(e[2].vorschlaege[0].schraeg);
        assert_eq!(e[2].vorschlaege[0].koepfe.len(), 2);
        assert_eq!(s.laenge(), 5 * PPQ);
        // Rundweg
        let t = s.text();
        assert!(t.contains("c5/4 {grace d5/16 e5/16 } f5/4 {grace/ <c5 e5>/8 } d5/4"), "{}", t);
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!(z.stimmen, s.stimmen);
        // Im Klang: zwei Sechzehntel vor f (je 1/4), f danach eine halbe
        // Viertel; der kurze Vorschlag eine Zweiunddreissigstel vor d.
        let ev = s.ereignisse();
        let f: Vec<[f64; 3]> = ev.iter().map(|e| [e[0], e[1], e[2]]).collect();
        assert_eq!(&f[1..4], &[[1.0, 0.25, 74.0], [1.25, 0.25, 76.0], [1.5, 0.5, 77.0]]);
        assert_eq!(&f[4..7], &[[2.0, 0.125, 72.0], [2.0, 0.125, 76.0], [2.125, 0.875, 74.0]]);
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("{grace d5/16}").contains("ohne Note danach"));
        assert!(f("{grace d5/16").contains("nicht geschlossen"));
        assert!(f("{grace }").contains("leerer Vorschlag"));
        assert!(f("{grace d5/16} r/4").contains("nicht vor einer Pause"));
        assert!(f("{grace r/16} c4").contains("nur Noten und Akkorde"));
        assert!(f("{grace d5/16 |} c4").contains("in einem Vorschlag"));
        assert!(f("{grace d5/16-.} c4").contains("keine Boegen"));
        assert!(f("{grace d5/16} voice=2 c4").contains("nach einem Vorschlag"));
        // in einer Triole
        let s = stueck("{3 c4/8 {grace d/16} e f} g/4 r/2");
        assert_eq!(s.stimmen[0][1].vorschlaege.len(), 1);
        assert_eq!(s.stimmen[0][1].dauer, PPQ / 3);
    }

    #[test]
    fn noten_im_anderen_system() {
        let s = stueck("time=2/4 c5/8 cross=2 c3 e3 cross=1 g4 | c5/2 | staff=2 clef=bass R | c3/2 |");
        let e = &s.stimmen[0];
        assert_eq!(e.iter().map(|e| e.kreuz).collect::<Vec<_>>(), vec![None, Some(1), Some(1), None, None]);
        assert_eq!(s.systeme(), 2);
        assert_eq!(s.schluessel[1], Schluessel::Bass);
        // im Klang bleibt es die Stimme 1
        assert!(s.ereignisse().iter().take(4).all(|e| e[4] == 0.0));
        let t = s.text();
        assert!(t.contains("c5/8 cross=2 c3/8 e3/8 cross=1 g4/8 |"), "{}", t);
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!(z.stimmen, s.stimmen);
        // cross= mit dem eigenen System kehrt zurueck; auch ueber SCORE_ADD hinweg
        let mut s = stueck("c5/4 cross=2 c3/4");
        s.lesen("d3/4 cross=1 e5/4").unwrap();
        assert_eq!(s.stimmen[0].iter().map(|e| e.kreuz).collect::<Vec<_>>(), vec![None, Some(1), Some(1), None]);
        assert!(Stueck::neu().lesen("cross=17").unwrap_err().contains("1 bis 16"));
    }

    #[test]
    fn worte_mit_strichen_und_akzent() {
        assert_eq!(woerter("c4/4->|: d:|e ||<c e>/2-^]"), vec!["c4/4->", "|:", "d", ":|", "e", "||", "<", "c", "e", ">/2-^", "]"]);
        assert_eq!(woerter("{5:4 c/16"), vec!["{5:4", "c/16"]);
    }

    #[test]
    fn akkordsymbole() {
        let symbole = |s: &Stueck| -> Vec<(usize, i64, String)> {
            s.anweisungen.iter().filter_map(|(&(sys, p), a)| a.akkord.clone().map(|t| (sys, p / PPQ, t))).collect()
        };
        // vor einer Note (auch ohne Leerzeichen), mitten in einer Note mit @,
        // am Ende, im zweiten System, in einer Triole
        let s = stueck("\"Am7\"c4/4 \"G7 /B\" d/4 \"C\" \"F#\"@1 e/2 | {3 \"D\" f/4 g a } g/2 | \"E\" staff=2 clef=bass \"Bb\" c3/1 |");
        let soll = vec![(0, 0, "Am7"), (0, 1, "G7 /B"), (0, 2, "C"), (0, 3, "F#"), (0, 4, "D"), (0, 8, "E"), (1, 0, "Bb")];
        assert_eq!(symbole(&s), soll.iter().map(|&(a, b, c)| (a, b, c.to_string())).collect::<Vec<_>>());
        assert!(s.text().contains("\"F#\"@1"), "{}", s.text());
        assert_eq!(stueck(&s.text()).anweisungen, s.anweisungen);
        assert_eq!(stueck(&s.text()).text(), s.text());
        // Ein System ohne Noten behaelt seine; eine andere Stimme traegt ohne @.
        let s = stueck("c4/1 | staff=2 \"C\" \"D\"@2");
        assert_eq!(stueck(&s.text()).anweisungen, s.anweisungen);
        let s = stueck("c4/1 | voice=2 s/2 \"D\" s/2 |");
        assert!(s.text().contains("s/2 \"D\" s/2"), "{}", s.text());
        for (t, fehler) in [("{grace \"C\" d4/8 } c/4", "Vorschlag"), ("<c4 \"C\" e>/4", "Akkord"), ("\"\" c4", "Akkordsymbol"),
                            ("\"C\"@x c4", "hinter @")] {
            let e = Stueck::neu().lesen(t).unwrap_err();
            assert!(e.contains(fehler), "{} -> {}", t, e);
        }
    }

    #[test]
    fn gabeln_und_ihr_ende() {
        let s = stueck("!p !cresc c4/4 d !f e f | !dim g/4 a !end b !cresc@0.5 c5 | !dim d/1 |");
        let g = |a: i64, b: i64, lauter: bool, ziel: Option<u8>| GabelSpanne { von: a * PPQ / 2, bis: b * PPQ / 2, lauter, wort: false, ziel };
        // bis zur Staerke, bis !end, bis zur naechsten Gabel, bis zum Schluss
        assert_eq!(s.gabeln(0), vec![g(0, 4, true, Some(96)), g(8, 12, false, None), g(15, 16, true, None), g(16, 24, false, None)]);
        assert_eq!(stueck(&s.text()).anweisungen, s.anweisungen);
        assert!(s.text().contains("!p c4/4") || s.text().contains("!cresc !p c4/4"), "{}", s.text());
        // gespielt: von p nach f, nach dem Dim eine Stufe leiser bis zur naechsten Staerke
        let staerken = |t: &str| stueck(t).ereignisse().iter().map(|e| e[3] as i32).collect::<Vec<_>>();
        assert_eq!(staerken("!p !cresc c4/4 d e f | !f g/1 |"), vec![49, 61, 73, 84, 96]);
        assert_eq!(staerken("!dim c4/2 d !end e/1 | f/1"), vec![80, 72, 64, 64]);
        // ein Ziel gegen die Richtung (subito p) zieht nicht
        assert_eq!(staerken("!cresc c4/2 d | !p e/1 |"), vec![80, 88, 49]);
        // die Gabel gilt fuer alle Stimmen des Systems
        let z = stueck("!p !cresc c5/2 d | !f e/1 | voice=2 !p c4/2 d | e/1 |").ereignisse();
        assert_eq!(z.iter().filter(|e| e[4] == 1.0).map(|e| e[3] as i32).collect::<Vec<_>>(), vec![49, 73, 96]);
        for (t, fehler) in [("!lauter c4", "!cresc"), ("!cresc@x c4", "hinter @"), ("{grace !dim c4/8 } d/4", "Vorschlag")] {
            assert!(Stueck::neu().lesen(t).unwrap_err().contains(fehler), "{}", t);
        }
    }

    #[test]
    fn gestrichelte_linien() {
        let s = stueck("!p !cresc. c4/4 d e f | !f g/1 | !dim. a/2 !end g |");
        assert_eq!(s.gabeln(0).iter().map(|g| (g.lauter, g.wort)).collect::<Vec<_>>(), [(true, true), (false, true)]);
        assert_eq!(s.ereignisse()[2][3], stueck("!p !cresc c4/4 d e f | !f g/1 |").ereignisse()[2][3]);
        assert_eq!(stueck(&s.text()).text(), s.text());
        // ein Text mit Strichen reicht bis zum naechsten, zum Tempo oder zu end
        let s = stueck("above=\"poco --\" c4/4 above=\"meno\" d above=\"x ---\" e above=end f | above=\"rit. ---\" g/2 tempo=80 a | below=\"y---\" b/1 |");
        let t = |oben| s.strichlinien(0, oben).iter().map(|l| (l.0 / PPQ, l.1 / PPQ, l.2.to_string())).collect::<Vec<_>>();
        assert_eq!(t(true), [(0, 1, "poco".to_string()), (2, 3, "x".to_string()), (4, 6, "rit.".to_string())]);
        assert_eq!(t(false), [(8, 12, "y".to_string())]);
        assert_eq!(stueck(&s.text()).text(), s.text());
        // rit. laeuft auf das Tempo zu, das dort steht
        let s = stueck("tempo=120 c4/2 above=\"rit. ---\" d | tempo=60 e/1 |");
        assert_eq!(s.tempi(), [(0, 120.0), (2 * PPQ, 112.5), (5 * PPQ / 2, 97.5), (3 * PPQ, 82.5), (7 * PPQ / 2, 67.5), (4 * PPQ, 60.0)]);
        // ohne eins geht es danach im alten weiter; accel. wird schneller
        let s = stueck("tempo=100 above=\"accel. ---\" c4/4 above=end d e f |");
        assert_eq!(s.tempi(), [(0, 106.25), (PPQ / 2, 118.75), (PPQ, 100.0)]);
        assert_eq!(stueck("tempo=100 above=\"dolce ---\" c4/1 |").tempi(), [(0, 100.0)]);
        // ein Triller geht durch den Haltebogen weiter
        let n = |t: &str| stueck(t).ereignisse().len();
        assert_eq!(n("c5/4~-trline c5/4~ c5/2 d/4"), n("c5/1-tr d/4"));
        assert_eq!(n("c5/4~-tr c5/4 c5/2"), n("c5/2-trline c5/2"));
    }

    #[test]
    fn swing_und_programm() {
        let z = |t: &str| stueck(t).ereignisse().iter().map(|e| ((e[0] * 12.0).round() as i64, (e[1] * 12.0).round() as i64)).collect::<Vec<_>>();
        // (in Zwoelfteln eines Viertels) lang-kurz, auch nach einer Pause und in eine Synkope
        assert_eq!(z("swing=on c4/8 d r e f/4 g/8 a |"), [(0, 8), (8, 4), (20, 4), (24, 12), (36, 8), (44, 4)]);
        assert_eq!(z("swing=on c4/8 d/4 e/8 f/2 |"), [(0, 8), (8, 12 + 0), (20, 4), (24, 24)]);
        assert_eq!(z("swing=on c4/8 d-. e/4"), [(0, 8), (8, 2), (12, 12)]);
        // Triolen, Sechzehntel, Punktierte und Dreiertakte bleiben
        for t in ["{3 c4/8 d e } f/16 g a b c5/8. d/16 e/8 f/16 g |", "time=6/8 c4/8 d e f g a |"] { assert_eq!(z(&format!("swing=on {}", t)), z(t), "{}", t); }
        let s = stueck("swing=on part=\"Violine\" program=41 c5/1 | staff=2 part=\"Klavier\" program=1 c4 | staff=3 part=\"X\" program=74 c4 |");
        assert_eq!(s.instrumente().iter().map(|i| s.programm_von(i)).collect::<Vec<_>>(), [41, 1, 74]);
        assert_eq!(stueck(&s.text()).text(), s.text());
        assert!(s.text().contains("program=41") && !s.text().contains("program=1 "));
        let m = crate::musicxml::alle_lesen(&crate::musicxml::schreiben(&s)).unwrap();
        assert_eq!(m.text(), s.text());
        assert!(!crate::musicxml::alle_lesen(&crate::musicxml::schreiben(&stueck("c4/1"))).unwrap().swing);
        assert!(Stueck::neu().lesen("program=129").unwrap_err().contains("1 bis 128"));
        assert!(Stueck::neu().lesen("swing=ja").unwrap_err().contains("on oder off"));
    }

    #[test]
    fn fermate_und_zaesur_halten_an() {
        // unter der Fermate halb so schnell, danach wieder im Tempo
        let s = stueck("tempo=120 c4/4 d e f-fermata | g/1 |");
        assert_eq!(s.tempi(), [(0, 120.0), (3 * PPQ, 60.0), (4 * PPQ, 120.0)]);
        assert_eq!(s.sekunden(4.0), 2.5);
        assert_eq!(s.schlag_bei(2.5), 4.0);
        assert_eq!(stueck("fermata=3 tempo=120 c4/4 d e f-fermata | g/1 |").tempi()[1], (3 * PPQ, 40.0));
        assert_eq!(stueck("fermata=1 tempo=120 c4/4 d e f-fermata | g/1 |").tempi(), [(0, 120.0)]);
        // auch über einer Pause; zwei Fermaten übereinander halten nicht doppelt
        assert_eq!(stueck("c4/2 r/2-fermata |").tempi(), [(0, 120.0), (2 * PPQ, 60.0)]);
        assert_eq!(stueck("c4/2 d/2-fermata | staff=2 c3/2 d/2-fermata |").tempi(), [(0, 120.0), (2 * PPQ, 60.0)]);
        // in einem Ritardando gilt beides
        assert_eq!(stueck("tempo=120 c4/2 above=\"rit. ---\" d/4 e-fermata | tempo=60 f/1 |").tempi(), [(0, 120.0), (2 * PPQ, 112.5), (5 * PPQ / 2, 97.5), (3 * PPQ, 41.25), (7 * PPQ / 2, 33.75), (4 * PPQ, 60.0)]);
        // die Zäsur: die stumme Hälfte doppelt so lang
        assert_eq!(stueck("c4/2-caesura d/2 |").tempi(), [(0, 120.0), (PPQ, 60.0), (2 * PPQ, 120.0)]);
        // nach einer Wiederholung hält sie wieder
        assert_eq!(stueck("|: c4/2 d-fermata :| e/1 |").tempi(), [(0, 120.0), (2 * PPQ, 60.0), (4 * PPQ, 120.0), (6 * PPQ, 60.0), (8 * PPQ, 120.0)]);
        let s = stueck("fermata=2.5 c4/1-fermata |");
        assert!(s.text().starts_with("fermata=2.5 ") || s.text().contains(" fermata=2.5"), "{}", s.text());
        assert_eq!(stueck(&s.text()).fermate, 2.5);
        let x = crate::musicxml::schreiben(&s);
        assert!(x.contains("<miscellaneous-field name=\"fermata\">2.5</miscellaneous-field>"), "{}", x);
        assert_eq!(crate::musicxml::alle_lesen(&x).unwrap().text(), s.text());
        assert!(!crate::musicxml::schreiben(&stueck("c4/1-fermata |")).contains("<miscellaneous>"));
        assert!(!stueck("c4/1-fermata |").text().contains("fermata="));
        assert!(Stueck::neu().lesen("fermata=5").unwrap_err().contains("1 (nicht laenger) bis 4"));
        assert!(Stueck::neu().lesen("fermata=x").unwrap_err().contains("Vorgabe 2"));
    }

    #[test]
    fn lautstaerke_und_panorama_je_instrument() {
        let s = stueck("part=\"A\" volume=80 pan=-30 c4/1 | staff=2 part=\"B\" volume=100 pan=0 c4/1 | staff=3 part=\"C\" pan=100 c4 |");
        let ins = s.instrumente();
        assert_eq!(ins.iter().map(|i| (s.lautstaerke_von(i), s.panorama_von(i))).collect::<Vec<_>>(), [(80, -30), (100, 0), (100, 100)]);
        assert_eq!(stueck(&s.text()).text(), s.text());
        assert!(s.text().contains("part=\"A\" volume=80 pan=-30") && !s.text().contains("volume=100") && !s.text().contains("pan=0"), "{}", s.text());
        assert!(Stueck::neu().lesen("volume=101").unwrap_err().contains("0 bis 100"));
        assert!(Stueck::neu().lesen("pan=-101").unwrap_err().contains("-100 (links) bis 100 (rechts)"));
        // MusicXML: in Prozent und Grad (-90 links), auch für die Trommeln
        let s = stueck(&(s.text() + " staff=4 clef=percussion part=\"D\" volume=60 pan=-50 bd/1 |"));
        let x = crate::musicxml::schreiben(&s);
        assert!(x.contains("<volume>80</volume>") && x.contains("<pan>-27</pan>") && x.contains("<pan>90</pan>") && x.contains("<pan>-45</pan>"), "{}", x);
        assert_eq!(crate::musicxml::alle_lesen(&x).unwrap().text(), s.text());
        // der Auszug nimmt sie mit
        let a = s.auszug(0).unwrap();
        assert_eq!((a.lautstaerke_von(&a.instrumente()[0]), a.panorama_von(&a.instrumente()[0])), (80, -30));
    }

    #[test]
    fn verzierungen_und_fingersatz() {
        let s = stueck("c5/4-1( d-2-.) <c4 e g>/2-arp-5-3-1 | c5/1-tr-fermata |");
        let e = &s.stimmen[0];
        assert_eq!((e[0].finger.clone(), e[1].finger.clone(), e[2].finger.clone()), (vec![1], vec![2], vec![5, 3, 1]));
        assert_eq!((e[1].artikel, e[2].artikel, e[3].artikel), (STACCATO, ARPEGGIO, TRILLER | FERMATE));
        assert_eq!(stueck(&s.text()).stimmen, s.stimmen);
        for (t, fehler) in [("c4/4-1-2", "Finger fuer einen Ton"), ("<c4 e>/4-1-2-3", "2 Toene"), ("c4/4-7", "0 bis 5"),
                            ("r/4-1", "Fermate"), ("r/4-tr", "Fermate"), ("{grace c4/8-1 } d/4", "Fingersatz")] {
            let f = Stueck::neu().lesen(t).unwrap_err();
            assert!(f.contains(fehler), "{} -> {}", t, f);
        }
        // Triller: mit der Stufe darueber in der Tonart, Anfang und Ende auf dem Ton
        let t = stueck("key=G e5/2-tr f/2").ereignisse();
        assert_eq!(t.iter().map(|e| e[2] as i32).collect::<Vec<_>>()[..4], [76, 78, 76, 78]);
        assert_eq!((t.len(), t[14][2], t[15][2]), (16, 76.0, 77.0));
        assert!((t[14][0] + t[14][1] - 2.0).abs() < 1e-9, "{:?}", t[14]);
        // uebergebunden klingt der letzte Ton weiter
        let t = stueck("b4/4-tr~ b/4").ereignisse();
        let l = t.last().unwrap();
        assert!(l[2] == 71.0 && (l[0] + l[1] - 2.0).abs() < 1e-9 && t[1][2] == 72.0, "{:?}", t);
        // Arpeggio: von unten nacheinander, alle enden zugleich
        let t = stueck("<c4 e g>/1-arp | r/1 |").ereignisse();
        assert!(t[0][0] < t[1][0] && t[1][0] < t[2][0] && t[2][2] == 67.0);
        assert!(t.iter().all(|e| (e[0] + e[1] - 4.0).abs() < 1e-9), "{:?}", t);
    }

    #[test]
    fn oktavierung_und_pedal() {
        let s = stueck("8va c6/4 d loco e 15mb@0.5 f3 | staff=2 ped c3/4 d ped e pedoff f | ped g/1 |");
        let v = |a: i64, b: i64| (a * PPQ / 2, b * PPQ / 2);
        let (o, p) = (s.oktaven(0), s.pedale(1));
        assert_eq!(o, vec![(0, 2 * PPQ, 1), (v(7, 0).0, 8 * PPQ, -2)]);
        assert_eq!(p, vec![v(0, 4), v(4, 6), v(8, 16)]);
        assert_eq!((s.oktave_an(0, PPQ), s.oktave_an(0, 2 * PPQ), s.oktave_an(1, 0)), (1, 0, 0));
        assert_eq!(midi(&s.stimmen[0][0]), vec![84]); // der Ton, der klingt
        // an einer Stelle gewinnt, was beginnt, in jeder Reihenfolge
        assert_eq!(stueck("8va c6/4 8vb loco d4 ped pedoff e").anweisungen, stueck("8va c6/4 loco 8vb d4 pedoff ped e").anweisungen);
        assert_eq!(stueck(&s.text()).anweisungen, s.anweisungen);
        assert!(Stueck::neu().lesen("{grace 8va c4/8 } d/4").unwrap_err().contains("Vorschlag"));
        assert!(Stueck::neu().lesen("ped@").unwrap_err().contains("hinter @"));
        // Das Pedal haelt bis zum Ende, alle Systeme -- bis derselbe Ton wieder klingt.
        let dauern = |t: &str| stueck(t).ereignisse().iter().map(|e| e[1]).collect::<Vec<_>>();
        assert_eq!(dauern("ped c4/4 d pedoff e f | r/1 |"), vec![2.0, 1.0, 1.0, 1.0]);
        assert_eq!(dauern("ped c4/4-. d c pedoff f | r/1 |"), vec![2.0, 2.0, 1.0, 1.0]);
        assert_eq!(dauern("c5/4 d r/2 | staff=2 ped r/2 pedoff r/2 |"), vec![2.0, 1.0]);
    }

    #[test]
    fn marken_und_boegen_nachtragen() {
        assert_eq!(marken_lesen("-.-1 -3-tr"), Ok((1 | TRILLER, vec![1, 3], vec![])));
        assert_eq!(marken_lesen("-s2-s0"), Ok((0, vec![], vec![2, 0])));
        for t in ["-.~", "-1(", "x", "-7"] { assert!(marken_lesen(t).is_err(), "{}", t); }
        // Zurueck als Text, wie ihn der Notentext schreibt
        let s = stueck("<c4 e>/4-.-tr-1-3 d r/2-fermata |");
        assert_eq!(marken_text(&s.stimmen[0][0]), "-.-tr-1-3");
        assert_eq!(marken_text(&s.stimmen[0][1]), "");

        let mut s = stueck("c4/4 d e r | f/4 g a b |");
        assert_eq!(s.bogen_hinzu(0, 0, 2), Ok(()));
        // ein zweiter darum herum und einer dahinter
        assert_eq!(s.bogen_hinzu(0, 0, 4), Ok(()));
        assert_eq!(s.bogen_hinzu(0, 4, 5), Ok(()));
        assert_eq!(s.text(), stueck("c4/4(( d e) r | f/4)( g) a b |").text());
        assert!(s.bogen_hinzu(0, 2, 2).is_err());
        assert!(s.bogen_hinzu(0, 2, 1).is_err());
        assert!(s.bogen_hinzu(0, 2, 3).unwrap_err().contains("Pause"));
        // nicht mehr als vier ineinander, auch wenn der neue frueher beginnt
        let mut s = stueck("c4/4 d(((( e)))) f |");
        assert!(s.bogen_hinzu(0, 0, 3).unwrap_err().contains("mehr als 4"));
        assert_eq!(s.bogen_hinzu(0, 2, 3), Ok(()));
    }

    #[test]
    fn freie_takte() {
        let laengen = |s: &Stueck| s.takte_bis(s.laenge()).iter().map(|t| (t.zahl, t.laenge as f64 / PPQ as f64)).collect::<Vec<_>>();
        // Bis zum Taktstrich; die zweite Stimme richtet sich danach.
        let s = stueck("time=free c4/4 d e f g a b | c5/8 d | time=3/4 e/2. | time=free f/1 g/4 | R | a/2 staff=2 clef=bass R | R | R | c3/1 d/4 | R | R |");
        assert_eq!(laengen(&s), [(1, 7.0), (2, 1.0), (3, 3.0), (4, 5.0), (5, 4.0), (6, 2.0)]);
        assert_eq!(s.stimmen[4].iter().map(|e| e.dauer / PPQ).collect::<Vec<_>>(), [7, 1, 3, 4, 1, 4, 2]);
        assert!(s.text().starts_with("time=free ") && s.text().contains("| time=free f5/1") && !s.text().contains("partial"), "{}", s.text());
        assert_eq!(stueck(&s.text()).text(), s.text());
        assert_eq!(laengen(&stueck(&s.text())), laengen(&s));
        assert!(Stueck::neu().lesen("time=free c4/4 d | staff=2 c/4 | d |").unwrap_err().contains("erst 1 von 2"));
        // Ein Takt, der länger ist als seine Taktart
        let s = stueck("time=2/4 partial=9/8 c4/1 d/8 | e/2 | partial=2/4 f/2 |");
        assert_eq!(laengen(&s), [(1, 4.5), (2, 2.0), (3, 2.0)]);
        assert_eq!((s.auftakt(), stueck(&s.text()).text()), (0, s.text()));
        // Wiederholung und Zeichen an seinem Ende
        assert_eq!(gespielt("time=free |: c4/4 d e f g :| a/4 fine"), gespielt("time=5/4 |: c4/4 d e f g :| partial=1/4 a/4 |"));
    }

    #[test]
    fn auftakt_und_geteilte_takte() {
        let zahlen = |s: &Stueck| s.takte_bis(s.laenge()).iter().map(|t| (t.zahl, t.laenge / PPQ)).collect::<Vec<_>>();
        // Der Auftakt zaehlt nicht, der letzte Takt ist um ihn kuerzer.
        let s = stueck("time=3/4 partial=1/4 g4/4 | c5/4 d e | c5/2 |");
        assert_eq!(zahlen(&s), vec![(0, 1), (1, 3), (2, 2)]);
        assert_eq!(stueck(&s.text()).text(), s.text());
        assert!(s.text().contains("partial=1/4 g4/4 |"), "{}", s.text());
        assert_eq!(s.spiel_laenge(), 6 * PPQ);
        // Eine Wiederholung mit Auftakt: der Takt am :| ist um ihn kuerzer,
        // der Auftakt danach ergaenzt ihn und zaehlt nicht noch einmal.
        let s = stueck("time=3/4 partial=1/4 |: g4/4 | c5/4 d e | c5/2 :| partial=1/4 a4/4 | b4/2. | c5/2 ||");
        assert_eq!(zahlen(&s), vec![(0, 1), (1, 3), (2, 2), (2, 1), (3, 3), (4, 2)]);
        assert_eq!(stueck(&s.text()).text(), s.text());
        assert_eq!(s.spiel_laenge(), (6 + 6 + 6) * PPQ);
        // Ein zweites System nennt ihn noch einmal oder auch nicht.
        assert!(Stueck::neu().lesen("partial=1/4 c4/4 | R | staff=2 partial=1/4 R | R |").is_ok());
        // Ein Strich zu frueh ist auch mit Auftakt einer, wenn es weitergeht.
        for (t, f) in [("time=3/4 partial=1/4 g4/4 | c5/4 d | e", "Takt 1: der Takt hat erst 2 von 3"),
                       ("time=3/4 partial=1/4 g4/4 | c5/4 |", "erst 1 von 3"),
                       ("time=3/4 c5/2 |", "erst 2 von 3"),
                       ("partial=1/4 g4/8 |", "Takt 0: der Takt hat erst 0.5 von 1"),
                       ("partial=0/4 c", "Laenge des Takts"), ("c4/2 partial=1/4", "erst 2 von 4"),
                       ("c4/1 | c/1 | staff=2 c/1 | partial=1/4", "reicht schon weiter")] {
            let e = Stueck::neu().lesen(t).unwrap_err();
            assert!(e.contains(f), "{} -> {}", t, e);
        }
    }

    #[test]
    fn tempo_mit_notenwert() {
        let s = stueck("time=6/8 tempo=4.=60 c4/2. | tempo=2=45 d/2. | tempo=90 e/2. | tempo=8.=100@1.5 f/2. |");
        assert_eq!(s.tempi(), [(0, 90.0), (10 * PPQ + PPQ / 2, 75.0)]);
        assert_eq!(s.text(), "time=6/8 key=C clef=treble tempo=4.=60\nc4/2. | tempo=2=45 d4/2. | tempo=90 e4/2. | tempo=8.=100@1.5 f4/2. |\n");
        assert_eq!(stueck(&s.text()).text(), s.text());
        // vorn steht nur da, was so dasteht; spaeter sind Viertel Viertel
        assert_eq!(stueck("tempo=4=90 c4/1 | tempo=4=60 d |").text(), "time=4/4 key=C clef=treble tempo=4=90\nc4/1 | tempo=60 d4/1 |\n");
        assert!(stueck("tempo=90 c4/1 | tempo=4=90 c/1").anweisungen.is_empty());
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("tempo=3=60 c4").contains("1, 2, 4, 8 oder 16"));
        assert!(f("tempo=4..=60 c4").contains("1, 2, 4, 8 oder 16"));
        assert!(f("tempo=4=x c4").contains("erwartet eine Zahl"));
        assert!(f("tempo=1=300 c4").contains("erwartet 10 bis 1000"));
    }

    #[test]
    fn tempowechsel_und_texte() {
        // Halbes Tempo im zweiten Takt, mitten im dritten wieder das alte.
        let s = stueck("tempo=120 numbers=on |: c4/1 | tempo=60 above=\"meno @1\" d/1 :| mark=\"B\" below=\"dolce\"@1.5 tempo=120@2 e/1 |");
        assert_eq!(s.tempi().iter().map(|t| (t.0 / PPQ, t.1)).collect::<Vec<_>>(),
            vec![(0, 120.0), (4, 60.0), (8, 120.0), (12, 60.0), (18, 120.0)]);
        // zweimal 2 s und 4 s, dann 2 s langsam und 1 s schnell
        assert_eq!([4.0, 6.0, 16.0, 20.0].map(|b| s.sekunden(b)), [2.0, 4.0, 12.0, 15.0]);
        assert_eq!([0.0, 2.0, 4.0, 12.0, 15.0].map(|b| s.schlag_bei(b)), [0.0, 4.0, 6.0, 16.0, 20.0]);
        let a = &s.anweisungen;
        assert_eq!(a[&(0, 4 * PPQ)].ueber.as_deref(), Some("meno @1"));
        assert_eq!(a[&(0, 8 * PPQ + 3 * PPQ / 2)].unter.as_deref(), Some("dolce"));
        let z = stueck(&s.text());
        assert_eq!((z.text(), &z.anweisungen, &z.grenzen, z.taktzahlen), (s.text(), a, &s.grenzen, true));
        // Dasselbe Tempo noch einmal ist kein Wechsel; aus jedem System gilt es fuer alle.
        assert!(stueck("tempo=90 c4/1 | tempo=90 c/1").anweisungen.is_empty());
        assert_eq!(stueck("c4/1 | c/1 | staff=2 c/1 | tempo=90 c/1").tempo_an(4 * PPQ).viertel(), 90.0);
    }

    #[test]
    fn stoesse_und_aeusserste_staerken() {
        let t = "!ppp c4/4 !fff d4/4 !p e4/4 !sfz f4/4 | g4/4 !fp a4/4 b4/4 !sfp c5/4 |";
        let s = stueck(t);
        assert!(s.text().ends_with(&format!("{}\n", t)), "{}", s.text());
        let laut = |s: &Stueck| s.ereignisse().iter().map(|e| e[3] as i32).collect::<Vec<_>>();
        // sfz gilt fuer die eine Note, fp laesst danach p gelten
        assert_eq!(laut(&s), vec![17, 126, 49, 120, 49, 96, 49, 112]);
        // im Fortissimo wird ein sf nicht leiser
        assert_eq!(laut(&stueck("!fff c4/4 !sf d e f")), vec![126; 4]);
        // eine Gabel fuehrt bis zum Stoss
        assert_eq!(s.gabeln(0).len(), 0);
        assert_eq!(stueck("!p !cresc c4/4 d e !fp f | g4/1").gabeln(0).iter().map(|g| (g.bis, g.ziel)).collect::<Vec<_>>(), vec![(3 * PPQ, Some(96))]);
        let z = crate::musicxml::lesen(&crate::musicxml::schreiben(&s), 0).unwrap();
        assert_eq!(z.text(), s.text());
        let fremd = crate::musicxml::schreiben(&s).replace("<sfz/>", "<sffz/>").replace("<ppp/>", "<pppp/>");
        assert_eq!(crate::musicxml::lesen(&fremd, 0).unwrap().text(), s.text());
        // ppp und fff dicht nacheinander stehen nebeneinander
        let eng = crate::satz::setzen(&stueck("!ppp c4/8 !fff d4/8 r/4 r/2 |"), 60.0).glyphen;
        let dyn_x = |c: u32| eng.iter().filter(|x| x[0] == c as f64).map(|x| x[1]).collect::<Vec<_>>();
        assert!(dyn_x(crate::glyphen::DYN_F.code)[0] > dyn_x(crate::glyphen::DYN_P.code)[2] + 1.3);
        // ... und die Zeile bleibt in ihrer Breite
        for b in 60..90 {
            let voll = crate::satz::setzen(&stueck(&"!ppp c4/8 !fff d4/8 ".repeat(16)), b as f64);
            assert!(voll.linien.iter().all(|l| l[2] < b as f64 + 0.01), "{}", b);
        }
        let g = crate::satz::setzen(&s, 60.0).glyphen;
        let n = |c: u32| g.iter().filter(|x| x[0] == c as f64).count();
        assert_eq!((n(crate::glyphen::DYN_S.code), n(crate::glyphen::DYN_Z.code), n(crate::glyphen::DYN_F.code)), (2, 1, 6));
    }

    #[test]
    fn transponieren() {
        let t = |text: &str, n: i64| { let mut s = stueck(text); s.transponieren(n).unwrap(); s.text() };
        // C-Dur nach D-Dur: f wird g, der Leitton h wird cis, gis wird ais
        assert_eq!(t("c4/4 f b g# | \"Am7/G\" {grace b3/8 } <c4 e g>/1", 2),
            stueck("key=D d4/4 g c#5 a#4 | \"Bm7/A\" {grace c#4/8 } <d4 f# a>/1").text());
        // nach unten, in eine B-Tonart; die Quinte bleibt eine Quinte
        assert_eq!(t("\"F#dim\" c4/2 g \"N.C.\"", -2), stueck("key=Bb \"Edim\" bb3/2 f4 \"N.C.\"").text());
        // Es-Dur um einen Halbton hoeher ist E-Dur, nicht Fes-Dur
        assert_eq!(t("key=Eb eb4/4 g bb d5", 1), stueck("key=E e4/4 g# b d#5").text());
        // ein Wechsel fuer sich: C nach Des, dahinter Des nach D; As nach A
        assert_eq!(t("c4/1 | key=Db f4/1 |", 1), stueck("key=Db db4/1 | key=D f#4/1 |").text());
        assert_eq!(t("key=Ab ab4/1 | key=Db f4/1 |", 1), stueck("key=A a4/1 | key=D f#4/1 |").text());
        // Oktaven, und zurueck
        assert_eq!(t("key=F#m f#4/4 cn d e#", 12), stueck("key=F#m f#5/4 cn5 d e#").text());
        for n in -11..=11 {
            let mut s = stueck("key=G g4/4 c#5 bb4 f# | eb5/2 b4 |");
            let m: Vec<i32> = s.stimmen[0].iter().map(|e| e.koepfe[0].ton.midi()).collect();
            s.transponieren(n).unwrap();
            assert_eq!(s.stimmen[0].iter().map(|e| e.koepfe[0].ton.midi() - n as i32).collect::<Vec<_>>(), m, "{}", n);
            assert!((-6..=6).contains(&s.tonart), "{} {}", n, s.tonart);
            s.transponieren(-n).unwrap();
            assert_eq!(s.text(), stueck("key=G g4/4 c#5 bb4 f# | eb5/2 b4 |").text(), "{}", n);
        }
        let mut s = stueck("c1/4 c8");
        assert!(s.transponieren(60).unwrap_err().contains("bei 168"));
        assert_eq!(s.text(), stueck("c1/4 c8").text());
    }

    #[test]
    fn noten_einfuegen_loeschen_und_laengen() {
        let t = |text: &str, was: &dyn Fn(&mut Stueck)| { let mut s = stueck(text); was(&mut s); s.text() };
        let gleich = |a: String, b: &str| assert_eq!(a, stueck(b).text());
        // Loeschen: der Bogen beginnt an der naechsten, die Staerke bleibt
        gleich(t("!p c4/4( d e) f |", &|s| s.loeschen(0, 0).unwrap()), "!p d4/4( e) f");
        gleich(t("c4/4( d e) f |", &|s| s.loeschen(0, 2).unwrap()), "c4/4( d) f");
        gleich(t("c4/4( d) e f |", &|s| s.loeschen(0, 1).unwrap()), "c4/4 e f");
        gleich(t("c4/4(( d) e) f |", &|s| s.loeschen(0, 1).unwrap()), "c4/4( e) f");
        // Einfuegen vor dem zweiten, in den Bogen hinein
        gleich(t("c4/4( d) e", &|s| s.einfuegen(0, 1, Element::neu(vec![], PPQ)).unwrap()), "c4/4( r d) e");
        // Kuerzer laesst eine Pause (am Ende nicht), laenger nimmt weg
        gleich(t("c4/2~ c/2 |", &|s| s.dauer_aendern(0, 0, PPQ).unwrap()), "c4/4 r c/2 |");
        gleich(t("c4/2 c/2 |", &|s| s.dauer_aendern(0, 1, PPQ).unwrap()), "c4/2 c/4");
        gleich(t("c4/4( d/8 e/4) f/4. g/4", &|s| s.dauer_aendern(0, 0, 2 * PPQ).unwrap()), "c4/2( e/8) f/4. g/4");
        gleich(t("c4/4( d e) f |", &|s| s.dauer_aendern(0, 0, 3 * PPQ).unwrap()), "c4/2. f/4 |");
        gleich(t("c4/4 d", &|s| s.dauer_aendern(0, 1, 2 * PPQ).unwrap()), "c4/4 d/2");
        // Triolen bleiben ganz
        let mut s = stueck("c4/4 {3 d/8 e f } g/4");
        assert!(s.loeschen(0, 2).is_err() && s.einfuegen(0, 2, Element::neu(vec![], PPQ)).is_err());
        assert!(s.dauer_aendern(0, 0, PPQ + PPQ / 4).is_err() && s.dauer_aendern(0, 0, PPQ + PPQ / 2).is_err() && s.dauer_aendern(0, 2, PPQ).is_err());
        assert!(s.einfuegen(0, 1, Element::neu(vec![], PPQ)).is_ok());
        assert_eq!(s.text(), stueck("c4/4 r {3 d/8 e f } g/4").text());
    }

    #[test]
    fn schluessel_und_schlagzeug() {
        for n in ["treble", "bass", "alto", "tenor", "treble8vb", "treble8va", "bass8vb", "percussion"] {
            assert_eq!(Schluessel::lesen(n).unwrap().name(), n);
        }
        let mut s = Stueck::neu();
        s.lesen("clef=percussion <bd hh>/4 sn-> r x75 | staff=2 c4/1 |").unwrap();
        assert_eq!(s.ereignisse().iter().map(|e| e[2] as i32).collect::<Vec<_>>(), vec![36, 42, 60, 38, 75]);
        let t = s.text();
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!((z.text(), z.stimmen.clone()), (t, s.stimmen.clone()));
        // Transponieren lässt das Schlagzeug stehen.
        s.transponieren(2).unwrap();
        assert_eq!(s.ereignisse().iter().map(|e| e[2] as i32).collect::<Vec<_>>(), vec![36, 42, 62, 38, 75]);
        // Ein eingesetzter Ton wird dort eine Trommel.
        assert_eq!((s.schreibweise_an(42, 0, 0).trommel, s.schreibweise_an(42, 1, 0).trommel), (42, 0));
        assert!(Stueck::neu().lesen("hh/4").unwrap_err().contains("clef=percussion"));
    }

    #[test]
    fn verzierungen_klingen() {
        let t = |text: &str| stueck(text).ereignisse().iter().map(|e| (e[0], e[1], e[2] as i32)).collect::<Vec<_>>();
        let toene = |text: &str| t(text).iter().map(|e| e.2).collect::<Vec<_>>();
        assert_eq!(t("c5/4-mordent"), vec![(0.0, 0.125, 72), (0.125, 0.125, 71), (0.25, 0.75, 72)]);
        assert_eq!(toene("key=D <e4 b4>/4-prall"), vec![64, 71, 73, 71]);
        assert_eq!(toene("c5/4-turn d-iturn"), vec![74, 72, 71, 72, 72, 74, 76, 74]);
        // Striche und Fähnchen: ein Achtel mit einem Strich sind zwei Sechzehntel
        assert_eq!(t("c4/8-trem1"), vec![(0.0, 0.25, 60), (0.25, 0.25, 60)]);
        assert_eq!((t("c4/2-trem3").len(), t("{3 c4/8-trem1 d e }").len(), t("c4/1-trem1").len()), (16, 4, 8));
        assert_eq!(t("clef=percussion sn/4-trem3").len(), 8);
        // Glissando: die zweite Hälfte chromatisch zum nächsten Ton
        assert_eq!(toene("c4/2-gliss f/4 r"), vec![60, 61, 62, 63, 64, 65]);
        assert_eq!(t("c4/2-gliss f/4 r")[1].0, 1.0);
        assert_eq!(toene("c4/2-gliss c/4 r"), vec![60, 60]);
        // Atemzeichen, Zäsur und Keil kürzen.
        assert_eq!(t("c4/2-breath d/4-caesura e/4-wedge").iter().map(|e| e.1).collect::<Vec<_>>(), vec![1.75, 0.5, 0.25]);
        // Ein Triller auf dem Schlagzeug ist ein Wirbel.
        assert!(toene("clef=percussion sn/4-tr").iter().all(|&m| m == 38));
    }

    #[test]
    fn verzierungen_im_notentext() {
        let alle = "c4/4-.---trem2 d-tr-up e-wedge-mordent f-prall-down | g/4-turn a-iturn b-arp c5-gliss | d/4-breath e-caesura f/2-trem1-trem3 |";
        let s = stueck(alle);
        assert_eq!(stueck(&s.text()).stimmen, s.stimmen);
        for (n, bit) in ARTIKEL { assert_eq!(marken_lesen(&format!("-{}", n)).unwrap().0, bit, "{}", n); }
        // Auf übergebundene Teile verteilt: das Tremolo überall, Glissando und Atem hinten.
        let t = stueck("time=5/4 c4/1~ c/4 |").text();
        assert!(t.contains("c4/1~ c4/4"), "{}", t);
        let mut s = stueck("time=5/4 c4/1 r/4 | d/1 r/4 |");
        s.stimmen[0] = vec![Element::neu(s.stimmen[0][0].koepfe.clone(), 5 * PPQ)];
        s.stimmen[0][0].artikel = TREMOLO[1] | GLISSANDO | AKZENT;
        assert!(s.text().contains("c4/1~->-trem2 c4/4-trem2-gliss"), "{}", s.text());
    }

    #[test]
    fn tremolo_zwischen_zwei_noten() {
        let s = stueck("{trem3 c4/2 <e g> } {trem1 c5/4 a4 } r/4 |");
        // beide stehen als Halbe da und klingen zusammen eine Halbe
        assert_eq!((s.stimmen[0][0].geschrieben(), s.laenge()), (2 * PPQ, 4 * PPQ));
        assert!(s.text().contains("{trem3 c4/2 <e4 g4>/2 } {trem1 c5/4 a4/4 }"), "{}", s.text());
        assert_eq!(stueck(&s.text()).text(), s.text());
        // abwechselnd, dreimal gestrichen Zweiunddreißigstel: 8 mal c, 8 mal <e g>
        let e = s.ereignisse();
        let toene: Vec<i32> = e.iter().take(6).map(|e| e[2] as i32).collect();
        assert_eq!(toene, vec![60, 64, 67, 60, 64, 67]);
        assert_eq!((e.iter().filter(|e| e[2] == 60.0).count(), e[1][0], e[0][1]), (8, 0.125, 0.125));
        assert_eq!(e.iter().filter(|e| e[0] >= 2.0).map(|e| (e[0], e[2] as i32)).collect::<Vec<_>>(), vec![(2.0, 72), (2.5, 69)]);
        for (t, f) in [("{trem4 c d }", "ein bis drei"), ("{trem3 c/2 }", "zwei gleich lange"), ("{trem3 c/2 r }", "zwei gleich lange"), ("{trem3 c/2 d/4 }", "zwei gleich lange")] {
            let m = Stueck::neu().lesen(t).unwrap_err();
            assert!(m.contains(f) || m.contains("einen bis drei"), "{}", m);
        }
    }
}
