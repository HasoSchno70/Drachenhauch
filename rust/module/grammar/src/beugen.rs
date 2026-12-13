//! Grundform und gebeugte Form: "ging" ist "gehen", und "laufen" in der Form
//! von "ging" ist "lief".
//!
//! `daten/beugung.fst` fuehrt jede Grundform auf ein Muster (`daten/muster.txt`),
//! gebaut von `examples/beugung.rs` aus derselben Quelle wie das
//! Formenlexikon. Ein Muster sagt je Platz (Einzahl Werfall, 1. Person
//! Gegenwart ...), wie aus der Grundform die Form wird: "2ten" = zwei Zeichen
//! weg, "ten" an, "@2ge:2t" = dabei nach zwei Zeichen "ge" einfuegen, "~" davor
//! = gibt es, schlaegt man aber nicht vor ("dem Hause").
//!
//! Den Rueckweg braucht es nicht zu speichern: die Endungen aller Muster
//! sagen, woraus eine Form entstanden sein kann; nachgerechnet wird es immer.
use crate::formen::{oben, unten, Lage, Lexikon, ALLES};
use std::collections::{BTreeSet, HashMap};

/// Schluessel in der fst: Grundform, ein Tab, die Art
pub const VERB: u8 = b'v';
pub const EIG: u8 = b'a';
pub const ALTE: u8 = b'k'; // "der Alte, ein Alter": gebeugt wie ein Eigenschaftswort
pub const HAUPT: [u8; 4] = [b'm', b'f', b'n', b'p'];

// Plaetze eines Verbs
#[allow(dead_code)] // nur examples/beugung.rs
pub const INF: usize = 0;
pub const MIT_ZU: usize = 1;
pub const PA1: usize = 2;
pub const PA2: usize = 3;
/// je sechs: 1. bis 3. Person Einzahl, 1. bis 3. Person Mehrzahl
pub const GEGENWART: usize = 4;
pub const KONJUNKTIV: usize = 16;
pub const BEFEHL: usize = 28;
// Plaetze eines Eigenschaftsworts: ohne Endung, dann die Staemme der drei Stufen
pub const OHNE: usize = 0;
pub const IMMER_GLEICH: usize = 4; // "lila"
// Plaetze eines Hauptworts: Wer-, Wen-, Wem-, Wesfall, erst Einzahl, dann Mehrzahl

const ENDUNGEN: [&str; 5] = ["e", "en", "er", "es", "em"];
/// Welche Faelle eine Endung von "der Alte" haben kann, nach den Plaetzen oben
const ALTE_FAELLE: [&[usize]; 5] = [&[0, 1, 4, 5], &[1, 2, 3, 4, 5, 6, 7], &[0, 2, 3, 7], &[0, 1], &[2]];

struct Muster {
    /// was die Grundform hinten hat, so weit es das Muster aendert
    schluss: &'static str,
    plaetze: Vec<Vec<Regel>>,
}

#[derive(Clone, Copy)]
struct Regel {
    /// gibt es, schlaegt man aber nicht vor
    selten: bool,
    /// nach so vielen Zeichen das einfuegen
    mitten: Option<(usize, &'static str)>,
    weg: usize,
    dazu: &'static str,
}

impl Regel {
    fn lesen(t: &'static str) -> Regel {
        let (selten, t) = t.strip_prefix('~').map_or((false, t), |r| (true, r));
        let (mitten, t) = match t.strip_prefix('@') {
            Some(r) => {
                let (m, rest) = r.split_once(':').unwrap();
                let z = m.find(|c: char| !c.is_ascii_digit()).unwrap();
                (Some((m[..z].parse().unwrap(), &m[z..])), rest)
            }
            None => (None, t),
        };
        let z = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
        Regel { selten, mitten, weg: t[..z].parse().unwrap(), dazu: &t[z..] }
    }

    fn bilden(&self, grund: &str) -> String {
        let z: Vec<char> = grund.chars().collect();
        let bis = z.len().saturating_sub(self.weg);
        let mut s: String = match self.mitten {
            Some((p, m)) if p <= bis => z[..p].iter().collect::<String>() + m + &z[p..bis].iter().collect::<String>(),
            _ => z[..bis].iter().collect(),
        };
        s.push_str(self.dazu);
        s
    }
}

pub struct Beugung {
    grund: fst::Map<&'static [u8]>,
    muster: Vec<Muster>,
    /// Endung einer Form -> womit die Grundform statt dessen aufhoert
    zurueck: HashMap<&'static str, BTreeSet<&'static str>>,
}

/// Was eine Form sein kann: ihre Grundform und die Plaetze, auf denen sie steht
#[derive(Debug, PartialEq)]
struct Lesart {
    grund: String,
    art: u8,
    plaetze: Vec<usize>,
    /// bei einem Eigenschaftswort die Endung hinter dem Stamm
    endung: &'static str,
}

impl Beugung {
    pub fn neu() -> Beugung {
        let muster: Vec<Muster> = include_str!("../daten/muster.txt")
            .lines()
            .map(|z| {
                let (schluss, rest) = z.split_once('\t').unwrap();
                let mut plaetze: Vec<Vec<Regel>> = vec![];
                for p in rest.split(';') {
                    // "=" wie der Platz davor
                    let r = if p == "=" { plaetze.last().unwrap().clone() } else { p.split(',').filter(|x| !x.is_empty()).map(Regel::lesen).collect() };
                    plaetze.push(r);
                }
                Muster { schluss, plaetze }
            })
            .collect();
        let mut zurueck: HashMap<&str, BTreeSet<&str>> = HashMap::new();
        for m in &muster {
            for r in m.plaetze.iter().flatten() {
                let ab = m.schluss.char_indices().rev().take(r.weg).last().map_or(m.schluss.len(), |x| x.0);
                zurueck.entry(r.dazu).or_default().insert(&m.schluss[ab..]);
            }
        }
        Beugung { grund: fst::Map::new(include_bytes!("../daten/beugung.fst").as_slice()).expect("beugung.fst"), muster, zurueck }
    }

    fn muster(&self, grund: &str, art: u8) -> Option<&Muster> {
        let mut k = grund.as_bytes().to_vec();
        k.extend([b'\t', art]);
        self.grund.get(k).map(|n| &self.muster[n as usize])
    }

    /// Die Formen einer Grundform auf einem Platz; `alle` auch die seltenen
    fn formen(&self, grund: &str, art: u8, platz: usize, alle: bool) -> Vec<String> {
        let Some(m) = self.muster(grund, art) else { return vec![] };
        m.plaetze.get(platz).into_iter().flatten().filter(|r| alle || !r.selten).map(|r| r.bilden(grund)).collect()
    }

    /// Grundformen, aus denen diese Form entstanden sein koennte
    fn woher(&self, form: &str) -> BTreeSet<String> {
        let mut aus = BTreeSet::new();
        let mut los = |f: &str| {
            for (i, _) in f.char_indices().chain([(f.len(), ' ')]) {
                for s in self.zurueck.get(&f[i..]).into_iter().flatten() {
                    aus.insert(format!("{}{}", &f[..i], s));
                }
            }
        };
        los(form);
        // "ge-gangen", "auf-zu-brechen": das Eingefuegte wieder heraus
        for (i, _) in form.char_indices() {
            if form[i..].starts_with("ge") || form[i..].starts_with("zu") {
                los(&format!("{}{}", &form[..i], &form[i + 2..]));
            }
        }
        aus
    }

    /// Als Verb
    fn verben(&self, form: &str) -> Vec<Lesart> {
        self.auf_plaetzen(form, VERB)
    }

    fn auf_plaetzen(&self, form: &str, art: u8) -> Vec<Lesart> {
        let mut aus = vec![];
        for g in self.woher(form) {
            let Some(m) = self.muster(&g, art) else { continue };
            let plaetze: Vec<usize> = (0..m.plaetze.len()).filter(|p| m.plaetze[*p].iter().any(|r| r.bilden(&g) == form)).collect();
            if !plaetze.is_empty() {
                aus.push(Lesart { grund: g, art, plaetze, endung: "" });
            }
        }
        aus
    }

    /// Ist das die Grundform eines Eigenschaftsworts oder ein Mittelwort,
    /// das so gebeugt wird ("verloren", "laechelnd")?
    fn eigenschaft(&self, grund: &str) -> bool {
        self.muster(grund, EIG).is_some() || self.mittelwort(grund)
    }
    fn mittelwort(&self, form: &str) -> bool {
        self.verben(form).iter().any(|l| l.plaetze.iter().any(|p| [PA1, PA2].contains(p)))
    }

    /// Als Eigenschaftswort: Grundform, Stufe (0 = ohne Endung, 1 bis 3), Endung
    fn eigenschaften(&self, form: &str) -> Vec<Lesart> {
        let mut aus: Vec<Lesart> = vec![];
        let mut dazu = |grund: String, platz: usize, endung: &'static str| {
            let neu = Lesart { grund, art: EIG, plaetze: vec![platz], endung };
            if !aus.contains(&neu) {
                aus.push(neu);
            }
        };
        for l in self.auf_plaetzen(form, EIG) {
            for p in l.plaetze {
                // "dunkl" allein ist kein Wort
                if p != 1 && p != 3 {
                    dazu(l.grund.clone(), if p == IMMER_GLEICH { OHNE } else { p }, "");
                }
            }
        }
        if self.mittelwort(form) {
            dazu(form.to_string(), OHNE, "");
        }
        for e in ENDUNGEN {
            let Some(stamm) = form.strip_suffix(e).filter(|s| s.chars().count() > 1) else { continue };
            for l in self.auf_plaetzen(stamm, EIG) {
                for p in l.plaetze {
                    if (1..=3).contains(&p) {
                        dazu(l.grund.clone(), p, e);
                    }
                }
            }
            if self.mittelwort(stamm) && self.muster(stamm, EIG).is_none() {
                dazu(stamm.to_string(), 1, e);
            }
        }
        aus
    }

    /// Als Hauptwort; ein zusammengesetztes wie sein letzter Teil
    fn haupt(&self, form: &str, lex: &Lexikon) -> Vec<Lesart> {
        let mut aus: Vec<Lesart> = HAUPT.iter().flat_map(|a| self.auf_plaetzen(form, *a)).collect();
        for (i, e) in ENDUNGEN.iter().enumerate() {
            let Some(stamm) = form.strip_suffix(e).filter(|s| s.chars().count() > 2) else { continue };
            let grund = format!("{stamm}e");
            if self.muster(&grund, ALTE).is_some() || self.eigenschaft(&unten(stamm)) && lex.genau(form).is_some_and(|w| w.haupt != 0) {
                aus.push(Lesart { grund, art: ALTE, plaetze: ALTE_FAELLE[i].to_vec(), endung: e });
            }
        }
        if aus.is_empty() {
            if let Some((vorn, hinten)) = self.teilen(form, lex) {
                aus = self.haupt(&hinten, lex).into_iter().map(|l| Lesart { grund: format!("{vorn}{}", unten(&l.grund)), ..l }).collect();
            }
        }
        aus
    }

    /// "Glockentuerme" -> "Glocken", "Tuerme": der laengste bekannte letzte
    /// Teil, vor dem ein bekanntes Wort steht
    fn teilen(&self, form: &str, lex: &Lexikon) -> Option<(String, String)> {
        let z: Vec<usize> = form.char_indices().map(|x| x.0).collect();
        if z.len() < 7 || form.contains(['-', ' ']) {
            return None;
        }
        (3..z.len() - 2).find_map(|k| {
            let (vorn, hinten) = form.split_at(z[k]);
            let hinten = oben(hinten);
            if !HAUPT.iter().any(|a| !self.auf_plaetzen(&hinten, *a).is_empty()) {
                return None;
            }
            let kennt = |v: &str| v.chars().count() > 2 && (lex.genau(v).is_some() || lex.genau(&unten(v)).is_some());
            (kennt(vorn) || ["s", "es", "n", "en", "e", "er"].iter().any(|f| vorn.strip_suffix(f).is_some_and(kennt))).then(|| (vorn.to_string(), hinten))
        })
    }

    /// Die Grundformen eines Worts, die wahrscheinlichste zuerst
    pub fn grundformen(&self, wort: &str, lex: &Lexikon) -> Vec<String> {
        let mut aus: Vec<String> = vec![];
        let mut dazu = |l: Vec<Lesart>| {
            for x in l {
                if !aus.contains(&x.grund) {
                    aus.push(x.grund);
                }
            }
        };
        if wort.starts_with(char::is_uppercase) {
            dazu(self.haupt(wort, lex));
        }
        let klein = unten(wort);
        let (e, v) = (self.eigenschaften(&klein), self.verben(&klein));
        // "schoene" und "liebe" beschreiben meist, "gegangen" und "arbeite" tun
        // etwas: ein eigener Eintrag geht vor, ein blosses Mittelwort nach
        let (eigene, mittel): (Vec<_>, Vec<_>) = e.into_iter().partition(|l| self.muster(&l.grund, EIG).is_some());
        dazu(eigene);
        dazu(v);
        dazu(mittel);
        aus
    }

    /// `grund` in der Form, die `wie` hat; leer, wenn das nicht geht. `lage`:
    /// in welchen Faellen ein Hauptwort hier stehen kann ("die Maedchen" sind
    /// mehrere)
    pub fn beugen(&self, grund: &str, wie: &str, lage: Lage, lex: &Lexikon) -> Vec<String> {
        if grund.starts_with(char::is_uppercase) {
            return self.haupt_beugen(grund, wie, lage, lex);
        }
        let gross = wie.starts_with(char::is_uppercase);
        let klein = unten(wie);
        let mut aus: Vec<String> = vec![];
        let mut dazu = |l: Vec<String>| {
            for f in l {
                let f = if gross { oben(&f) } else { f };
                if !aus.contains(&f) {
                    aus.push(f);
                }
            }
        };
        let (mut eig, mut verb) = (self.eigenschaften(&klein), self.verben(&klein));
        // "ein schoener Tag" vor "sie ist schoener"
        eig.sort_by_key(|l| l.plaetze[0]);
        // "Haus" ist kein Befehl zu hausen
        if gross && !self.haupt(wie, lex).is_empty() {
            verb.retain(|l| l.plaetze.iter().any(|p| *p < KONJUNKTIV));
        }
        if self.muster(grund, VERB).is_some() {
            let alle: BTreeSet<usize> = verb.iter().flat_map(|l| l.plaetze.iter().copied()).collect();
            // dieselbe Form ist oft auch Moeglichkeits- oder Befehlsform:
            // gemeint ist fast immer die Wirklichkeit
            let wirklich = alle.iter().any(|p| *p < KONJUNKTIV);
            // "er geht" vor "ihr geht"
            let mut folge: Vec<usize> = alle.into_iter().filter(|p| !wirklich || *p < KONJUNKTIV).collect();
            folge.sort_by_key(|p| if *p >= GEGENWART && *p < BEFEHL && (*p - GEGENWART) % 6 == 4 { 100 } else { *p });
            for p in folge {
                dazu(self.formen(grund, VERB, p, false).into_iter().flat_map(|f| self.getrennt(grund, p, f)).collect());
            }
        }
        if self.eigenschaft(grund) {
            for l in &eig {
                dazu(self.steigern(grund, l.plaetze[0], l.endung));
            }
        }
        // "sehr" wie "aeusserst", "schnell" wie "flugs": beide beugen sich nicht
        // ("gesehen" wie "detektieren" nicht: das ist ein Verb)
        let verbform = verb.iter().any(|l| l.plaetze.iter().any(|p| *p < KONJUNKTIV));
        let ohne_endung = !verbform && (eig.is_empty() && verb.is_empty() || eig.iter().any(|l| l.plaetze[0] == OHNE));
        if ohne_endung && self.muster(grund, VERB).is_none() {
            dazu(vec![grund.to_string()]);
        }
        aus
    }

    /// Ein trennbares Verb steht im Hauptsatz in zwei Teilen: zu "aufbrach"
    /// kommt "brach auf"
    fn getrennt(&self, grund: &str, platz: usize, form: String) -> Vec<String> {
        let Some((p, _)) = self.muster(grund, VERB).and_then(|m| m.plaetze[MIT_ZU].first()).and_then(|r| r.mitten) else { return vec![form] };
        // "zuzugreifen": welches "zu" das eingefuegte ist, sieht man nicht
        let p = if p == 0 { 2 } else { p };
        if platz < GEGENWART || platz >= BEFEHL {
            return vec![form];
        }
        let ab = form.char_indices().nth(p).map_or(form.len(), |x| x.0);
        let zwei = format!("{} {}", &form[ab..], &form[..ab]);
        vec![form, zwei]
    }

    fn steigern(&self, grund: &str, stufe: usize, endung: &str) -> Vec<String> {
        if self.muster(grund, EIG).is_none() {
            // ein Mittelwort: "verloren", "verlorene"
            return if stufe < 2 { vec![format!("{grund}{endung}")] } else { vec![] };
        }
        if stufe == OHNE || !self.formen(grund, EIG, IMMER_GLEICH, true).is_empty() && stufe == 1 {
            return vec![grund.to_string()];
        }
        self.formen(grund, EIG, stufe, false).into_iter().map(|s| s + endung).collect()
    }

    fn haupt_beugen(&self, grund: &str, wie: &str, lage: Lage, lex: &Lexikon) -> Vec<String> {
        let mut aus: Vec<String> = vec![];
        let mut lesarten = self.haupt(wie, lex);
        let passt = |l: &Lesart, p: usize| {
            let wer = match l.art {
                _ if p > 3 => 8,
                b'm' => 1,
                b'f' => 2,
                b'n' => 4,
                _ => 7,
            };
            lage & wer << ((p % 4) * 4) != 0
        };
        if lage != ALLES && lesarten.iter().any(|l| l.plaetze.iter().any(|p| passt(l, *p))) {
            for i in 0..lesarten.len() {
                let gut: Vec<usize> = lesarten[i].plaetze.iter().copied().filter(|p| passt(&lesarten[i], *p)).collect();
                lesarten[i].plaetze = gut;
            }
            lesarten.retain(|l| !l.plaetze.is_empty());
        }
        let plaetze: BTreeSet<usize> = lesarten.iter().flat_map(|l| l.plaetze.iter().copied()).collect();
        let mut dazu = |f: String| {
            if !aus.contains(&f) {
                aus.push(f);
            }
        };
        // "der Alte" wie "der Fremde": dieselbe Endung
        let stamm = grund.strip_suffix('e').unwrap_or(grund);
        let eigen = HAUPT.iter().any(|a| self.muster(grund, *a).is_some());
        // "die Fremde" ist auch ein Land
        let wie_eig = grund.ends_with('e') && (self.muster(grund, ALTE).is_some() || (!eigen || lesarten.iter().any(|l| l.art == ALTE)) && self.eigenschaft(&unten(stamm)));
        if wie_eig {
            let gleich: Vec<&str> = lesarten.iter().filter(|l| l.art == ALTE).map(|l| l.endung).collect();
            for (i, e) in ENDUNGEN.iter().enumerate() {
                if if gleich.is_empty() { ALTE_FAELLE[i].iter().any(|p| plaetze.contains(p)) } else { gleich.contains(e) } {
                    dazu(format!("{stamm}{e}"));
                }
            }
            if !eigen {
                return aus;
            }
        }
        let (vorn, kern) = if eigen { (String::new(), grund.to_string()) } else { self.teilen(grund, lex).unwrap_or((String::new(), grund.to_string())) };
        let setzen = |f: String| if vorn.is_empty() { f } else { format!("{vorn}{}", unten(&f)) };
        let mut kennt = false;
        for p in &plaetze {
            for a in HAUPT {
                if self.muster(&kern, a).is_some() {
                    kennt = true;
                    self.formen(&kern, a, *p, false).into_iter().for_each(|f| dazu(setzen(f)));
                }
            }
        }
        // ein fremdes Wort: in der Einzahl steht es meist unveraendert
        if !kennt && plaetze.contains(&0) {
            dazu(grund.to_string());
        }
        aus
    }
}
