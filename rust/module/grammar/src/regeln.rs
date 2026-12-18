//! Die Pruefungen. Jede sagt nur etwas, wenn KEINE Lesart der Woerter passt:
//! ein Wort, das es nicht kennt, ein Fuerwort, das auch Artikel ist, ein
//! Name -- im Zweifel ist es still.
//!
//! Hier steht, was alle brauchen, dazu Artikel/Eigenschaftswort/Hauptwort und
//! der Fall nach einem Verhaeltniswort. `verb.rs`: Person, Zahl und Form des
//! Verbs, der Fall, den es verlangt. `satzbau.rs`: wo das Verb steht, die
//! Zeiten, "zu", der Fall der Fuerwoerter. `teilsatz.rs`: was in jedem
//! Teilsatz stehen muss. `valenz.rs`: was ein Verb bei sich verlangt.
//! `umbau.rs`: halb umgeschriebene Saetze. `wendung.rs`: feste Wendungen.
//! `wechsel.rs`: leicht Verwechseltes.
//! `stark.rs`: Verbformen, die es nicht gibt. `vorschlag.rs`: wie es heissen
//! koennte.
use crate::formen::*;
use crate::satz::Stueck;

/// Die Namen der Regeln, wie das Programm sie sieht.
pub const REGELN: &[(&str, &str)] = &[
    ("agreement", "Artikel, Eigenschaftswort und Hauptwort passen zusammen"),
    ("case", "der Fall nach einem Verhältniswort"),
    ("object", "der Fall, den ein Verb verlangt"),
    ("person", "Person und Zahl des Verbs passen zu dem, der es tut"),
    ("subject", "wer es tut, steht im ersten Fall und nur einmal da"),
    ("relative", "der, die, das im Nebensatz passen zum Wort davor"),
    ("verb_form", "Nennform, Mittelwort und haben/sein im Perfekt"),
    ("word_order", "wo das Verb steht"),
    ("tense", "die Zeiten von Haupt- und Nebensatz"),
    ("mixup", "das/dass, seid/seit, als/wie, den/denn, wen/wenn"),
    ("repeat", "dasselbe Wort zweimal hintereinander"),
];

#[derive(Debug, Clone)]
pub struct Fund {
    pub von: usize,
    pub bis: usize,
    pub regel: &'static str,
    pub grund: String,
    /// was an der Stelle stehen koennte, das Beste zuerst
    pub neu: Vec<String>,
}

/// Artikel, Eigenschaftswoerter, Hauptwort ab einer Stelle
#[derive(Debug, Clone)]
pub struct Gruppe {
    pub ab: usize,
    /// das Hauptwort
    pub bis: usize,
    /// was Artikel, Eigenschaftswoerter und Hauptwort gemeinsam sein koennen
    pub lage: Lage,
    /// ohne Artikel gelesen
    pub blank: bool,
    /// steht etwas zwischen Artikel und Hauptwort?
    pub mit_eig: bool,
}

pub const VIELLEICHT_ALLEIN: &[&str] = &["der", "die", "das", "den", "dem", "des", "dessen", "deren", "denen", "welche", "welcher", "welches", "welchen", "welchem"];
pub const NICHT_DAZWISCHEN: &[&str] = &["wenig", "bisschen", "paar", "viel", "etwas", "genug", "mehr", "weniger", "nichts", "allerlei", "lauter", "voll", "voller"];
pub const SEIN: &[&str] = &["ist", "sind", "war", "waren", "sei", "seien", "wäre", "wären", "bin", "bist", "seid", "warst", "wart", "gewesen"];
pub const GLEICHSETZT: &[&str] = &["sein", "werden", "wird", "wurde", "wurden", "würde", "würden", "ward", "werde", "wirst", "wurdest", "geworden", "worden", "bleiben", "bleibt", "blieb", "blieben", "bleibe", "geblieben", "heißen", "heißt", "hieß", "hießen", "heiße", "scheinen", "scheint", "schien", "schienen", "nennt", "nannte", "nennen", "nannten", "genannt", "dünkt", "dünkte", "gilt", "galt", "galten", "gelten"];
pub const MENGEN: &[&str] = &["reihe", "menge", "anzahl", "hälfte", "dutzend", "drittel", "viertel", "teil", "mehrheit", "minderheit", "paar", "schar", "gruppe", "masse", "vielzahl", "handvoll", "haufen", "prozent", "rest", "großteil", "mehrzahl", "unzahl", "fülle", "art", "sorte", "million", "milliarde", "hundert", "tausend", "unmenge", "heer", "herde"];

/// Nach einer Zahl Teil einer Massangabe: "das neun Meter hohe Tor"
pub const MASSE: &[&str] = &["meter", "kilometer", "zentimeter", "millimeter", "jahr", "jahre", "jahren", "monat", "monate", "monaten", "woche", "wochen", "tag", "tage", "tagen", "stunde", "stunden", "minute", "minuten", "sekunden", "prozent", "grad", "euro", "cent", "mark", "gramm", "kilo", "kilogramm", "tonnen", "liter", "fuß", "schritt", "schritte", "mann", "mal", "uhr", "pfund", "zoll", "meilen", "stockwerke", "etagen", "stufen", "seiten", "zeilen"];

/// Verben, bei denen neben "das" noch ein zweites "wen?" oder "wer?" steht
const ZWEIMAL_WEN: &[&str] = &["nenn", "nannt", "genannt", "find", "fand", "gefunden", "heiß", "hieß", "geheiß", "schimpf", "geschimpf", "tauf", "getauf", "kost", "gekost", "lehr", "gelehr", "frag", "gefrag", "abfrag", "abgefrag"];
/// Mit einer Nennform dahinter tut es ein anderer: "Er ließ das gute Freunde machen"
const MIT_NENNFORM: &[&str] = &["lass", "ließ", "läss", "seh", "sieh", "sah", "hör", "fühl", "spür", "hilf", "half", "helf"];
/// So lange oder so oft: "das lange Zeit", "das viele Male"
const ZEIT_WIE_LANGE: &[&str] = &["zeit", "zeiten", "jahr", "jahre", "monat", "monate", "woche", "wochen", "tag", "tage", "nacht", "nächte", "stunde", "stunden", "minute", "minuten", "sekunde", "sekunden", "weile", "mal", "male", "abende", "sommer", "winter", "strecke", "strecken"];

/// Damit faengt ein Nebensatz an, auch wenn das Komma fehlt
pub const NEBENSATZ: &[&str] = &["dass", "weil", "wenn", "ob", "nachdem", "bevor", "obwohl", "während", "damit", "sobald", "falls", "ehe", "bis", "da", "denn", "aber", "wo", "warum", "was", "wer", "indem", "sodass", "solange"];

pub fn verhaelt(p: &str) -> Lage {
    match p {
        "aus" | "bei" | "mit" | "nach" | "von" | "zu" | "seit" => DAT,
        "für" | "durch" | "gegen" | "ohne" | "um" | "wider" => AKK,
        "wegen" | "trotz" | "dank" => DAT | GEN,
        "aufgrund" | "innerhalb" | "außerhalb" | "anhand" | "infolge" | "jenseits" | "oberhalb" | "unterhalb" | "anlässlich" | "hinsichtlich" | "bezüglich" | "mithilfe" => GEN,
        "samt" | "nebst" => DAT | GEN,
        "gegenüber" => DAT,
        "in" | "an" | "auf" | "über" | "unter" | "vor" | "hinter" | "neben" | "zwischen" => DAT | AKK,
        _ => 0,
    }
}

/// "im" ist "in dem": Fall und Geschlecht des Artikels darin
pub fn verschmolzen(p: &str) -> Lage {
    match p {
        "im" | "am" | "zum" | "beim" | "vom" | "hinterm" | "unterm" | "überm" | "vorm" => 0x0500,
        "zur" => 0x0200,
        "ins" | "ans" | "aufs" | "durchs" | "fürs" | "ums" | "übers" | "hinters" | "unters" | "vors" => 0x0040,
        _ => 0,
    }
}

/// Welche Beugung nach diesem Artikel stehen darf: (stark, gemischt, schwach)
fn beugung(a: &str) -> [bool; 3] {
    let f = |s: &[&str]| s.iter().any(|x| a.starts_with(x));
    if VIELLEICHT_ALLEIN.contains(&a) || f(&["dies", "jed", "jen"]) {
        [false, false, true]
    } else if f(&["ein", "kein", "mein", "dein", "sein", "ihr", "unser", "unsr", "euer", "eur"]) && !a.starts_with("einig") {
        [false, true, false]
    } else {
        [true, true, true]
    }
}

pub struct Satz<'a> {
    pub text: &'a str,
    pub lex: &'a Lexikon,
    pub s: &'a [Stueck],
    pub funde: Vec<Fund>,
}

/// Prueft einen Satz; die Stellen sind Bytes in `text`.
pub fn pruefen(text: &str, s: &[Stueck], lex: &Lexikon) -> Vec<Fund> {
    let mut x = Satz { text, lex, s, funde: vec![] };
    x.gruppen();
    x.verben();
    x.satzbau();
    x.verbformen();
    x.verwechselt();
    x.teilsaetze();
    x.valenz();
    x.wendungen();
    // an derselben Stelle gilt der genauere Fund
    x.funde.sort_by_key(|f| (f.von, f.bis - f.von));
    let mut aus: Vec<Fund> = vec![];
    for f in x.funde {
        match aus.last() {
            Some(l) if l.bis > f.von => {
                if l.regel == "person" && f.regel != "person" && f.bis <= l.bis {
                    *aus.last_mut().unwrap() = f;
                }
            }
            _ => aus.push(f),
        }
    }
    aus
}

impl<'a> Satz<'a> {
    pub fn k(&self, i: usize) -> &'a str {
        self.s.get(i).map_or("", |x| x.klein.as_str())
    }
    pub fn z(&self, i: usize) -> &'a str {
        self.s.get(i).map_or("", |x| x.t.as_str())
    }
    pub fn vor(&self, i: usize) -> &'a str {
        if i == 0 { "" } else { self.k(i - 1) }
    }
    pub fn w(&self, i: usize) -> Wort {
        self.s.get(i).map_or(Wort::default(), |x| x.w)
    }
    /// Der Text von Stueck `ab` bis `bis`, wie er dasteht
    pub fn wortlaut(&self, ab: usize, bis: usize) -> &'a str {
        &self.text[self.s[ab].von..self.s[bis].bis]
    }

    pub fn fund(&mut self, ab: usize, bis: usize, regel: &'static str, grund: String, mut neu: Vec<String>) {
        let da = self.wortlaut(ab, bis);
        let mut schon: Vec<String> = vec![];
        neu.retain(|n| n != da && !schon.contains(n) && { schon.push(n.clone()); true });
        neu.truncate(4);
        self.funde.push(Fund { von: self.s[ab].von, bis: self.s[bis].bis, regel, grund, neu });
    }

    /// Ist das Wort hier ein Hauptwort? Was es dann sein kann
    pub fn hauptwort(&self, i: usize) -> Lage {
        let Some(x) = self.s.get(i) else { return 0 };
        if !x.wort || !x.gross() || x.t.ends_with('-') || x.t.chars().filter(|c| c.is_uppercase()).count() > 1 && !x.t.contains('-') {
            return 0;
        }
        if x.w.haupt == 0 {
            // "das leise Klicken"
            let nennform = !x.anfang && x.w.name == 0 && x.klein.len() > 5 && x.klein.ends_with('n') && !x.bekannt && self.lex.genau(&x.klein).is_some_and(|w| w.ist(art::INF));
            return if nennform { 0x0444 } else { 0 };
        }
        // "mit dem Dings"
        if x.klein == "dings" {
            return 0x5777;
        }
        // "das Meter" gibt es auch
        let dazu = if x.klein.ends_with("meter") || x.klein.ends_with("liter") { 0x0444 } else { 0 };
        let dazu = dazu | if x.klein.ends_with("viertel") || x.klein.ends_with("stel") { 0x4777 } else { 0 };
        // der oder das Vorderteil
        let dazu = dazu | if x.klein.ends_with("teil") { 0x5555 } else { 0 };
        let l = x.w.haupt | x.w.name | dazu;
        // "im Schweisse", "in aller Munde"
        l | if x.klein.ends_with('e') && x.dativ_e { 0x0500 } else { 0 }
    }

    /// Liest ab `i` eine Gruppe. `artikel` = was ein Artikel davor schon
    /// festlegt ("im"); `blank` = es gibt keinen, dann braucht es ein
    /// Eigenschaftswort.
    pub fn gruppe(&self, i: usize, artikel: Option<Lage>, blank: bool) -> Option<Gruppe> {
        let mut j = i;
        let (mut lage, darf) = if let Some(l) = artikel {
            (l, [false, false, true])
        } else if blank {
            (ALLES, [true, false, false])
        } else {
            let x = self.s.get(i)?;
            if !x.wort || x.w.begl == 0 || (x.gross() && !x.anfang) || matches!(x.klein.as_str(), "dessen" | "deren" | "wessen" | "alles") || x.klein.starts_with("ander") || x.klein.starts_with("jemand") || x.klein.starts_with("niemand") {
                return None;
            }
            j += 1;
            let l = if x.klein.starts_with("jed") {
                x.w.begl & !PLU
            } else if x.klein == "aller" {
                x.w.begl | 0x2700
            } else if x.klein == "allen" {
                x.w.begl | 0x0510
            } else {
                x.w.begl
            };
            (l, beugung(&x.klein))
        };
        let mut eig = [ALLES; 3];
        let mut mit_eig = false;
        let mut gebeugt = false;
        let mut lose = 0;
        let mut gezaehlt = false;
        loop {
            let x = self.s.get(j)?;
            if x.wort && x.gross() && !x.anfang {
                break;
            }
            if x.wort && NICHT_DAZWISCHEN.contains(&x.klein.as_str()) {
                return None;
            }
            // "die beiden Schwestern"
            if x.klein == "beiden" && j > i && x.wort {
                lage &= PLU;
                j += 1;
                continue;
            }
            if x.wort && x.w.eigenschaft() && x.w.pers & !0b101101 == 0 {
                // "der frueher verbreiteten": gebeugt oder Umstandswort
                if x.w.ist(art::ADV | art::PRD) && self.w(j + 1).eigenschaft() && !self.s[j + 1].gross() {
                    j += 1;
                    mit_eig = true;
                    continue;
                }
                for (a, b) in eig.iter_mut().zip(x.w.eig) {
                    *a &= b;
                }
                mit_eig = true;
                gebeugt = true;
                lose = 0;
            } else if x.t.chars().all(|c| c.is_ascii_digit()) || (x.w.ist(art::ZAL) && x.w.begl == 0) {
                if x.t != "1" {
                    lage &= PLU;
                }
                gezaehlt = x.wort && blank;
                gebeugt = true;
            } else if x.klein == "zu" && self.k(j + 1).contains("end") && self.w(j + 1).eigenschaft() {
                // "die zu erkennenden Felder"
            } else if gebeugt && mit_eig && (x.t == "," || x.klein == "und") && self.w(j + 1).eigenschaft() && !self.s[j + 1].gross() {
            } else if gebeugt && mit_eig && x.t == "," && matches!(self.k(j + 1), "aber" | "doch") && self.w(j + 2).eigenschaft() && !self.s[j + 2].gross() {
                // "einem kleinen, aber gemuetlichen Haus"
                j += 1;
            } else if x.wort && x.w.ist(art::ADV | art::PRD) && x.w.begl == 0 && !x.w.ist(art::PRP | art::KON | art::PER | art::STV) && x.w.pers == 0 && lose < 2 {
                lose += 1;
                gebeugt = false;
                mit_eig = true;
            } else {
                return None;
            }
            j += 1;
        }
        if mit_eig && !gebeugt || blank && !mit_eig && !gezaehlt {
            return None;
        }
        let n = self.hauptwort(j);
        if n == 0 {
            return None;
        }
        // "allen Aerger", aber "allen Helfern": wovon es mehrere gibt
        if artikel.is_none() && !blank && self.k(i) == "allen" && n & 0x0008 != 0 && n & 0x0001 != 0 {
            lage &= !0x0510;
        }
        let mut zusammen = 0;
        for b in 0..3 {
            if darf[b] {
                zusammen |= lage & n & eig[b];
            }
        }
        Some(Gruppe { ab: i, bis: j, lage: zusammen, blank, mit_eig })
    }

    fn gruppen(&mut self) {
        let mut i = 0;
        while i < self.s.len() {
            let x = &self.s[i];
            if !x.wort || (x.gross() && !x.anfang) {
                i += 1;
                continue;
            }
            let k = x.klein.clone();
            let fest = verschmolzen(&k);
            let faelle = if fest != 0 { fest } else { verhaelt(&k) };
            if faelle != 0 {
                if let Some(g) = self.nach_praeposition(i, fest, faelle) {
                    i = g + 1;
                    continue;
                }
                self.fuerwort_danach(i, faelle);
            } else if let Some(g) = self.gruppe(i, None, false) {
                if g.lage == 0 && !self.entschuldigt(&g) && !self.fremd(&g) {
                    self.passt_nicht(&g);
                }
                // "eines Morgen kam er": der Nebenform "das Morgen" zum Trotz
                if matches!(self.z(g.bis), "Morgen" | "Abend" | "Nachts") && self.k(g.ab) == "eines" && g.bis == g.ab + 1 {
                    let n = format!("{} {}s", self.z(g.ab), self.z(g.bis).trim_end_matches('s'));
                    self.fund(g.ab, g.bis, "agreement", format!("Es heißt „{n}“"), vec![n.clone()]);
                }
                i = g.bis + 1;
                continue;
            }
            i += 1;
        }
    }

    /// "mit ihn", "für mir", "am tiefstem"
    fn fuerwort_danach(&mut self, i: usize, faelle: Lage) {
        let p = self.k(i);
        let f = self.k(i + 1);
        if p == "am" && f.ends_with("stem") && self.grenze(i + 2) {
            self.fund(i, i + 1, "agreement", "Die Steigerung endet auf „-sten“".into(), vec![format!("{} {}en", self.z(i), &f[..f.len() - 2])]);
            return;
        }
        if self.s.get(i + 1).is_none_or(|x| x.gross()) || matches!(self.vor(i), "ab" | "und") {
            return;
        }
        let statt = |l: &[(&str, &'static str)]| l.iter().find(|x| x.0 == f).map(|x| x.1);
        let neu = match faelle {
            DAT if !matches!(p, "nach" | "zu" | "seit") || f != "ich" => statt(&[("ihn", "ihm"), ("mich", "mir"), ("dich", "dir")]),
            AKK if p != "um" && !(i + 2..self.s.len()).any(|j| self.k(j) == "zu" || self.w(j).ist(art::EIZ)) => statt(&[("ihm", "ihn"), ("mir", "mich"), ("dir", "dich"), ("ihnen", "sie")]),
            _ => None,
        };
        // "nach zu mich": "zu" schliesst auch Verben ab ("machte die Tuer zu, ihn ...")
        if let Some(n) = neu {
            if p == "zu" && self.grenze(i + 2) || p != "zu" {
                self.fund(i, i + 1, "case", nach_steht(p, faelle), vec![format!("{} {n}", self.z(i))]);
            }
        }
    }

    /// Hier hoert ein Teilsatz auf
    /// "meiner Ansicht nach", "des Geldes wegen"
    fn nachgestellt(&self, p: &str, i: usize) -> bool {
        match p {
            "nach" => i > 0 && self.hauptwort(i - 1) != 0,
            "wegen" => i > 0 && self.hauptwort(i - 1) != 0 && (self.gruppe(i + 1, None, false).is_none() || self.glieder(i.saturating_sub(5), i).last().is_none_or(|g| g.lage & GEN != 0)),
            _ => false,
        }
    }

    /// Steht das Wort in woertlicher Rede (zwischen Anfuehrungszeichen des Absatzes)?
    pub fn in_rede(&self, i: usize) -> bool {
        let bis = self.s.get(i).map_or(self.text.len(), |x| x.von);
        let mut offen = false;
        for c in self.text[..bis].chars() {
            match c {
                '„' => offen = true,
                '”' | '\n' => offen = false,
                '“' | '"' | '»' | '«' => offen = !offen,
                _ => {}
            }
        }
        offen
    }

    pub fn grenze(&self, i: usize) -> bool {
        let Some(x) = self.s.get(i) else { return true };
        (!x.wort && !x.t.starts_with(|c: char| c.is_ascii_digit())) || matches!(x.klein.as_str(), "und" | "oder" | "sowie")
    }

    fn passt_nicht(&mut self, g: &Gruppe) {
        // "gibt den beiden Halt", "vor allem Daten"
        if self.w(g.bis).haupt & !0x8888 != 0 && (g.ab..g.bis).any(|j| self.k(j) == "beiden") || self.k(g.ab) == "allem" && self.vor(g.ab) == "vor" {
            return;
        }
        let grund = format!("„{}“ passt nicht zusammen", self.wortlaut(g.ab, g.bis));
        // "Sie trug das rote Mantel": wer es tut, steht schon davor
        let faelle = if self.k(g.ab) == "das" && g.mit_eig && g.ab > 0 && self.w(g.ab - 1).pers != 0 && self.das_gehoert_dazu(g, 0) { AKK | DAT } else { ALLES };
        let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, faelle);
        self.fund(g.ab, g.bis, "agreement", grund, neu);
    }

    /// Gruende, warum das Hauptwort nicht das der Gruppe sein muss
    pub fn fremd(&self, g: &Gruppe) -> bool {
        // "die Livestream Formate", "eine Berliner Schule", "die Klasse A"
        if self.s.get(g.bis + 1).is_some_and(|x| x.wort && x.gross() || x.t == ":" && self.s.get(g.bis + 2).is_some_and(|y| y.von == x.bis) && x.von == self.s[g.bis].bis) {
            return true;
        }
        // "ein sieben Jahre alter Junge", "der zwei Kilometer lange Weg"
        if MASSE.iter().any(|m| self.k(g.bis) == *m || m.len() > 4 && self.k(g.bis).ends_with(m)) && (g.ab..g.bis).any(|j| self.w(j).ist(art::ZAL) || self.z(j).starts_with(|c: char| c.is_ascii_digit()) || matches!(self.k(j), "wenige" | "viele" | "einige" | "mehrere" | "halbe" | "ganze") || self.w(g.bis).haupt & 0x8888 == 0 && matches!(self.k(j), "wenigen" | "vielen" | "einigen" | "mehreren")) {
            return true;
        }
        // "fuenf Benzin- und Dieselmotoren" ohne Strich
        matches!(self.k(g.bis + 1), "und" | "oder" | "/" | "&" | "-") && (g.ab..g.bis).any(|j| self.w(j).ist(art::ZAL))
    }

    /// Gruende, warum Artikel und Hauptwort nicht zusammengehoeren muessen
    fn entschuldigt(&self, g: &Gruppe) -> bool {
        let a = self.k(g.ab);
        let davor = self.vor(g.ab);
        let i = g.ab;
        // ohne den Artikel stimmt es: dann kann er ein Fuerwort sein
        let rest = if g.mit_eig { self.w(g.bis - 1).eig[0] & self.hauptwort(g.bis) } else { self.hauptwort(g.bis) };
        if self.k(g.bis) == "zeitlang" || matches!(self.k(g.bis), "mal" | "male") {
            return true;
        }
        // ein Fuerwort: "der Mann, der Blumen mag", "mit dem Kinder spielen"
        if VIELLEICHT_ALLEIN.contains(&a) && rest != 0 {
            if davor == "" || i == 0 || matches!(self.z(i - 1), "," | "(") || (i > 1 && self.z(i - 2) == ",") {
                if i > 0 {
                    return true;
                }
            }
        }
        // "sagt, dass dies Erpressung sei", "Dabei hatte das schlimme Folgen"
        if a == "dies" || a == "das" && rest != 0 && i > 0 && g.mit_eig && self.w(i - 1).pers != 0 && !self.das_gehoert_dazu(g, rest) {
            return true;
        }
        // "auf ein Uhr"
        if self.k(g.bis) == "uhr" {
            return true;
        }
        // "die Frau, die bestellte zwei Broetchen"
        if VIELLEICHT_ALLEIN.contains(&a) && self.w(i + 1).pers != 0 && self.w(i + 2).ist(art::ZAL) {
            return true;
        }
        // "das eine bedeutet Gefahr und das andere Gelegenheit"
        if rest != 0 && VIELLEICHT_ALLEIN.contains(&a) && g.bis == g.ab + 2 && (self.k(g.bis - 1).starts_with("ander") || self.k(g.bis - 1).starts_with("ein")) {
            return true;
        }
        // "einige Zeit"
        if a.starts_with("einig") && self.w(g.bis).haupt & !PLU != 0 {
            return true;
        }
        // "weniger bunt als das anderer Voegel"
        if i > 0 && g.mit_eig && VIELLEICHT_ALLEIN.contains(&a) && (matches!(davor, "als" | "wie") || verhaelt(davor) != 0) && self.w(g.bis - 1).eig[0] & self.w(g.bis).haupt & GEN & PLU != 0 {
            return true;
        }
        // "ins eine Ohr", "die eine oder andere Art"
        if i > 0 && verschmolzen(davor) != 0 {
            return true;
        }
        // "Das sind Kinder", "ob das Kinder waren", "sind das Fische?"
        if matches!(a, "das" | "dies") && self.w(g.bis).haupt & PLU != 0 && !g.mit_eig {
            let nah = |j: usize| SEIN.contains(&self.k(j));
            if nah(g.bis + 1) || (i > 0 && nah(i - 1)) {
                return true;
            }
        }
        // "ihr Kinder", "gab ihr Wasser", "ihr Narren"
        if a == "ihr" && (!g.mit_eig || self.hauptwort(g.bis) & NOM & PLU != 0) {
            return true;
        }
        // "wenn das Krieg bedeutet", "Das waere Quatsch"
        if a == "das" && !g.mit_eig && i > 0 && (SEIN.contains(&davor) || NEBENSATZ.contains(&davor) && self.w(g.bis + 1).pers != 0) {
            return true;
        }
        // "von vielen sprachliche Hoheit zugesprochen"
        let gehoert = self.w(g.ab).begl & self.w(g.bis - 1).eig.iter().fold(0, |a, b| a | b) != 0;
        let nach = verhaelt(davor);
        let allein = nach == 0 || self.w(g.ab).begl & nach != 0;
        if g.mit_eig && rest != 0 && allein && !(a == "allen" && gehoert) && ["viel", "all", "beid", "einig", "manch", "jed"].iter().any(|x| a.starts_with(x)) && !(a == "alle" && self.hauptwort(g.bis) & NOM & PLU != 0) {
            return true;
        }
        // noch ein Artikel oder Eigenschaftswort davor: "der eine Mann"
        let einer = matches!(davor, "einer" | "eines" | "einem" | "einen" | "eine" | "eins" | "keiner" | "keines" | "keinem" | "keinen") && ["meiner", "deiner", "seiner", "ihrer", "unserer", "eurer", "dieser"].contains(&a);
        if i > 0 && !einer && (self.w(i - 1).begl != 0 || self.w(i - 1).eigenschaft()) && self.s[i - 1].wort {
            return true;
        }
        false
    }

    /// "Sie sah das alte Huette": wer es tut, steht schon vor dem Verb, und
    /// zweimal "wen?" vertraegt es nicht -- dann ist "das" der Artikel.
    /// `rest` = was Eigenschaftswort und Hauptwort ohne ihn sein koennen
    fn das_gehoert_dazu(&self, g: &Gruppe, rest: Lage) -> bool {
        // "Sie gab das armen Leuten", "Er las das erhobenen Hauptes"
        if rest & (DAT | GEN) != 0 || g.ab < 2 {
            return false;
        }
        let v = g.ab - 1;
        let beginnt = |j: usize| j == 0 || !self.s[j - 1].wort || matches!(self.k(j - 1), "und" | "oder" | "aber" | "denn" | "doch");
        // "Den Kindern machte das grosse Freude", "Diese Woche brachte das ..."
        let wer = matches!(self.k(v - 1), "ich" | "du" | "er" | "sie" | "wir" | "man") && beginnt(v - 1)
            || !self.zeitwort(v - 1) && (0..v - 1).any(|j| beginnt(j) && self.gruppe(j, None, false).is_some_and(|x| x.bis == v - 1 && x.lage & NOM != 0 && x.lage & DAT == 0));
        if !wer {
            return false;
        }
        // "Sie tat das letzte Woche", "Er machte das lange Jahre"
        let n = self.k(g.bis);
        if self.zeitwort(g.bis) || ZEIT_WIE_LANGE.iter().any(|z| n.ends_with(z)) || (g.ab + 1..g.bis).any(|j| ["letzt", "nächst", "vorig", "vergangen", "kommend", "ganz", "halb"].iter().any(|z| self.k(j).starts_with(z))) {
            return false;
        }
        // "Das machst du große Klasse"
        if matches!(n, "klasse" | "spitze" | "sahne") {
            return false;
        }
        // "das alte Männer verachtende Buch"
        if self.s.get(g.bis + 1).is_some_and(|x| x.wort && !x.gross()) && self.w(g.bis + 1).eigenschaft() {
            return false;
        }
        // "Sie sind das", "Er nannte das schlechte Arbeit", "Er hat das alte
        // Bekannte gefragt"
        let mut ende = g.bis + 1;
        while !self.grenze(ende) {
            ende += 1;
        }
        let allein = |j: usize| {
            let k = self.k(j);
            self.klein(j) && (SEIN.contains(&k) || GLEICHSETZT.contains(&k) && (j > v || !k.starts_with('w')) || ZWEIMAL_WEN.iter().any(|z| k.starts_with(z)))
        };
        let danach = g.bis + 1..ende;
        if GLEICHSETZT.contains(&self.k(v)) && danach.is_empty() || (v..ende).any(allein) {
            return false;
        }
        // "Er ließ das gute Freunde machen", "Er hat das gute Freunde tun lassen"
        let mut laesst = (v..ende).filter(|&j| self.klein(j) && MIT_NENNFORM.iter().any(|z| self.k(j).starts_with(z)));
        !laesst.any(|l| danach.clone().any(|j| j != l && self.w(j).ist(art::INF)))
    }

    /// `i` ist die Praeposition. Gibt das Ende der Gruppe zurueck.
    fn nach_praeposition(&mut self, i: usize, fest: Lage, faelle: Lage) -> Option<usize> {
        let g = if fest != 0 {
            self.gruppe(i + 1, Some(fest), false)
        } else {
            self.gruppe(i + 1, None, false).or_else(|| self.gruppe(i + 1, None, true))
        }?;
        let p = self.k(i).to_string();
        if p == "zu" && (g.blank || ["viel", "wenig"].iter().any(|x| self.k(i + 1).starts_with(x))) {
            // "zu viele Fragen", "zu klaerende Fragen"
            return Some(g.bis);
        }
        if fest != 0 {
            if g.lage == 0 && !self.fremd(&g) && !(p == "am" && self.k(i + 1).ends_with("sten")) {
                let neu = self.gruppe_richtig(i, i, g.bis, DAT | AKK);
                self.fund(i, g.bis, "agreement", format!("„{}“ passt nicht zusammen", self.wortlaut(i, g.bis)), neu);
            }
            return Some(g.bis);
        }
        // "seit drei Jahre", "vor zwei Tage", aber "mit zwei Meter Abstand"
        // "nach den langen Regen": die Mehrzahl gibt es, gemeint ist sie nicht
        if self.k(i + 1) == "den" && faelle == DAT && matches!(self.k(g.bis), "regen" | "essen" | "abendessen" | "mittagessen" | "frühstück" | "schnee" | "hunger") && g.lage != 0 {
            let n = format!("{} dem{}", self.z(i), &self.text[self.s[i + 1].bis..self.s[g.bis].bis]);
            self.fund(i, g.bis, "case", nach_steht(&p, DAT), vec![n]);
            return Some(g.bis);
        }
        // "kurz nach neun sieben Reisende": eine Uhrzeit
        if matches!(p.as_str(), "nach" | "vor" | "um" | "gegen" | "bis" | "ab" | "seit") && self.w(i + 1).ist(art::ZAL) && self.w(i + 2).ist(art::ZAL) && self.w(i + 1).begl == 0 && self.w(i + 2).begl == 0 {
            return Some(i + 1);
        }
        // "ihrer nach links geneigten Schrift", "einer seit langem verstummten Hand"
        if g.blank && g.mit_eig && matches!(self.k(i + 1), "langem" | "kurzem" | "links" | "rechts" | "oben" | "unten" | "hinten" | "vorn" | "innen" | "außen") {
            return Some(g.bis);
        }
        if g.blank && !g.mit_eig {
            let zeit = matches!(self.z(g.bis), "Jahre" | "Tage" | "Monate");
            let falsch = if zeit { matches!(p.as_str(), "seit" | "vor" | "nach" | "mit" | "von" | "bei") } else { faelle == DAT && g.lage & DAT == 0 && !MASSE.contains(&self.k(g.bis)) && !self.s.get(g.bis + 1).is_some_and(|x| x.gross()) };
            if falsch && g.lage != 0 && self.w(g.bis).name == 0 && !self.w(g.bis + 1).eigenschaft() && !self.k(g.bis + 1).starts_with("alt") {
                let n = format!("{}n", self.z(g.bis));
                let vorn = &self.text[self.s[i].von..self.s[g.bis].von];
                let neu = if self.lex.genau(&n).is_some_and(|w| w.haupt & DAT & PLU != 0) { vec![format!("{vorn}{n}")] } else { vec![] };
                self.fund(i, g.bis, "case", nach_steht(&p, DAT), neu);
            }
            return Some(g.bis);
        }
        if self.fremd(&g) {
            return Some(g.bis);
        }
        // "dem Bahnhof gegenüber die Post"
        if p == "gegenüber" && (i > 0 && (self.hauptwort(i - 1) != 0 || self.w(i - 1).ist(art::PER)) || g.lage & (NOM | GEN) != 0) {
            return Some(g.bis);
        }
        // "nach und nach", "ab und zu", "seiner Ansicht nach zwingende Gruende"
        if matches!(self.vor(i), "und" | "ab") || self.nachgestellt(&p, i) {
            return Some(g.bis);
        }
        // "bei ihr Rat suchen", aber nicht "mit ihr Freundin"
        if self.k(i + 1) == "ihr" && !g.mit_eig {
            let n = self.k(g.bis);
            if faelle == DAT && (n.ends_with("in") && self.hauptwort(g.bis) & 0x0222 != 0 || matches!(n, "mutter" | "schwester" | "tochter" | "tante")) {
                let neu = self.gruppe_richtig(i, i + 1, g.bis, faelle);
                self.fund(i, g.bis, "case", nach_steht(&p, faelle), neu);
            }
            return Some(g.bis);
        }
        if g.lage == 0 {
            if p == "vor" && self.k(i + 1) == "allem" {
                return Some(g.bis);
            }
            if g.blank {
                let neu = self.gruppe_richtig(i, i + 1, g.bis, faelle);
                self.fund(i, g.bis, "case", nach_steht(&p, faelle), neu);
            } else if !self.entschuldigt(&g) {
                let grund = format!("„{}“ passt nicht zusammen", self.wortlaut(g.ab, g.bis));
                let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, faelle);
                self.fund(g.ab, g.bis, "agreement", grund, neu);
            }
            return Some(g.bis);
        }
        // "wegen dem Nebel": in der Schriftsprache "wegen des Nebels"; in
        // woertlicher Rede darf es klingen, wie man spricht
        if p == "wegen" && g.lage & GEN == 0 && g.lage & DAT != 0 && !self.in_rede(i) {
            // die Zahl bleibt: "wegen dem Nebel" -> "des Nebels"
            let gen = if g.lage & DAT & PLU == 0 { GEN & !PLU } else { GEN & PLU };
            let neu = self.gruppe_richtig(i, i + 1, g.bis, gen);
            if !neu.is_empty() {
                self.fund(i, g.bis, "case", nach_steht(&p, GEN), neu);
            }
            return Some(g.bis);
        }
        if g.lage & faelle != 0 {
            return Some(g.bis);
        }
        // "mit des Koenigs Wagen"
        if g.lage & GEN != 0 && (self.hauptwort(g.bis + 1) != 0 || p == "um") {
            return Some(g.bis);
        }
        // ", mit der Kinder spielen": dann gehoert nur das Fuerwort dazu
        let kann_allein = VIELLEICHT_ALLEIN.contains(&self.k(i + 1)) && self.w(i + 1).begl & faelle != 0;
        if i > 0 && self.z(i - 1) == "," && kann_allein {
            return Some(g.bis);
        }
        // "seit der Mann fort ist"
        if p == "seit" && g.lage & NOM != 0 {
            return Some(g.bis);
        }
        let davor = self.vor(i);
        // "Was ist das fuer ein Laerm?"
        if p == "für" && (0..i).any(|j| matches!(self.k(j), "was" | "wat")) {
            return Some(g.bis);
        }
        // "mit die schoenste Zeit"
        if p == "mit" && (i + 1..=g.bis).any(|j| self.k(j).ends_with("ste") || self.k(j).ends_with("sten") || self.k(j).starts_with("größt")) {
            return Some(g.bis);
        }
        // "meiner Ansicht nach", "von Rechts wegen", "von hier aus"
        if self.nachgestellt(&p, i) || p == "aus" && (i.saturating_sub(4)..i).any(|j| matches!(self.k(j), "von" | "vom")) || matches!(davor, "von" | "vom") {
            return Some(g.bis);
        }
        // "ohne der Chefin etwas zu sagen", "durch der Natur innewohnende Kraefte"
        if matches!(p.as_str(), "ohne" | "um") && (g.bis + 1..self.s.len()).any(|j| self.k(j) == "zu" || self.w(j).ist(art::EIZ)) {
            return Some(g.bis);
        }
        if self.w(g.bis + 1).eigenschaft() && self.w(g.bis + 1).pers == 0 {
            return Some(g.bis);
        }
        // "innerhalb Berlins", "und auch ausserhalb die Bahn": nur, was sicher
        // ein dritter Fall ist
        if faelle == GEN && (g.blank || g.lage & DAT == 0) {
            return Some(g.bis);
        }
        // "das ganze Jahr ueber ein Fuchs"
        if p == "über" && i > 0 && matches!(self.vor(i), "jahr" | "tag" | "nacht" | "zeit" | "woche" | "sommer" | "winter" | "wochenende") {
            return Some(g.bis);
        }
        let neu = self.gruppe_richtig(i, i + 1, g.bis, faelle);
        self.fund(i, g.bis, "case", nach_steht(&p, faelle), neu);
        Some(g.bis)
    }
}

fn nach_steht(p: &str, faelle: Lage) -> String {
    let was = match faelle {
        DAT => "der Dativ (wem?)",
        AKK => "der Akkusativ (wen?)",
        GEN => "der Genitiv (wessen?)",
        _ if faelle & GEN != 0 => "der Genitiv oder der Dativ",
        _ => "der Dativ oder der Akkusativ",
    };
    format!("Nach „{p}“ steht {was}")
}
