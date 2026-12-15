//! Verbformen, die es nicht gibt: "schreibte", "geschreibt", "aufgemachen",
//! "Nehm bitte", "zu abschliessen". Eine Rechtschreibpruefung kennt sie auch
//! nicht, weiss aber nicht, was gemeint ist.
use crate::formen::*;
use crate::regeln::*;

/// Was sich nicht durch einen Selbstlautwechsel finden laesst
const EIGEN: &[(&str, &str, &str)] = &[
    ("bringen", "brachte", "gebracht"),
    ("denken", "dachte", "gedacht"),
    ("gehen", "ging", "gegangen"),
    ("stehen", "stand", "gestanden"),
    ("ziehen", "zog", "gezogen"),
    ("sitzen", "saß", "gesessen"),
    ("kommen", "kam", "gekommen"),
    ("essen", "aß", "gegessen"),
    ("wissen", "wusste", "gewusst"),
    ("kennen", "kannte", "gekannt"),
    ("nennen", "nannte", "genannt"),
    ("rennen", "rannte", "gerannt"),
    ("brennen", "brannte", "gebrannt"),
    ("nehmen", "nahm", "genommen"),
    ("treffen", "traf", "getroffen"),
    ("fallen", "fiel", "gefallen"),
    ("lassen", "ließ", "gelassen"),
    ("schaffen", "schuf", "geschaffen"),
    ("treten", "trat", "getreten"),
    ("bitten", "bat", "gebeten"),
    ("tun", "tat", "getan"),
    ("haben", "hatte", "gehabt"),
    ("sein", "war", "gewesen"),
    ("werden", "wurde", "geworden"),
    ("können", "konnte", "gekonnt"),
    ("müssen", "musste", "gemusst"),
    ("dürfen", "durfte", "gedurft"),
    ("mögen", "mochte", "gemocht"),
    ("schließen", "schloss", "geschlossen"),
    ("beißen", "biss", "gebissen"),
    ("reißen", "riss", "gerissen"),
    ("gießen", "goss", "gegossen"),
    ("lügen", "log", "gelogen"),
    ("schwimmen", "schwamm", "geschwommen"),
];
/// Trennbare Vorsilben; "ueber", "unter", "durch", "um" koennen beides sein
const VORSILBEN: &[&str] = &["zurück", "zusammen", "hinaus", "hinein", "heraus", "herein", "weiter", "nach", "fest", "los", "weg", "vor", "her", "hin", "mit", "auf", "aus", "ein", "bei", "ab", "an", "zu"];
/// Zusaetze, die am Ende eines Teilsatzes mit dem Verb ein Wort sind
/// ("wie er den Stuhl zurechtrueckte"). Nicht "zusammen", "wieder", "fest",
/// "hoch": "zusammen kommen" und "zusammenkommen" meinen Verschiedenes.
/// Davon die, die vor einem Verb nie allein stehen: auch wo das
/// Woerterbuch die Zusammensetzung nicht kennt ("zurechtrueckte")
const ZUSAETZE_SICHER: &[&str] = &["zurecht", "zurück", "heim", "hinzu", "herbei", "empor", "vorbei", "nieder", "hinab", "hinauf", "hinein", "hinaus", "heraus", "herein", "herunter", "hinunter", "herüber", "hinüber"];
const ZUSAETZE: &[&str] = &["zurecht", "zurück", "heim", "hinzu", "herbei", "herab", "herauf", "heraus", "herein", "herüber", "herum", "herunter", "hinab", "hinauf", "hinaus", "hinein", "hinüber", "hinunter", "empor", "fort", "vorbei", "voraus", "weg", "los", "nieder"];

/// "Nehm" - "Nimm"
const BEFEHL: &[(&str, &str)] = &[("nehm", "nimm"), ("nehme", "nimm"), ("les", "lies"), ("lese", "lies"), ("geb", "gib"), ("gebe", "gib"), ("helf", "hilf"), ("helfe", "hilf"), ("ess", "iss"), ("esse", "iss"), ("sprech", "sprich"), ("spreche", "sprich"), ("werf", "wirf"), ("werfe", "wirf"), ("seh", "sieh"), ("vergess", "vergiss"), ("vergesse", "vergiss"), ("tret", "tritt"), ("trete", "tritt"), ("treff", "triff"), ("treffe", "triff"), ("brech", "brich"), ("versprech", "versprich"), ("verspreche", "versprich")];

impl Satz<'_> {
    pub fn verbformen(&mut self) {
        for i in 0..self.s.len() {
            if !self.s[i].wort || self.s[i].gross() && !self.s[i].anfang {
                continue;
            }
            let k = self.k(i);
            if !self.s[i].bekannt {
                if let Some((inf, n)) = self.gemeint(k) {
                    let n = if self.s[i].gross() { oben(&n) } else { n };
                    self.fund(i, i, "verb_form", format!("Diese Form von „{inf}“ gibt es nicht"), vec![n]);
                    continue;
                }
            }
            // "Nehm bitte den Schirm": ohne "ich" davor oder danach
            if self.s[i].anfang && matches!(self.k(i + 1), "bitte" | "doch" | "mal" | "mir" | "dir" | "ihm" | "ihr" | "uns" | "euch" | "ihn" | "das" | "die" | "den" | "nicht" | "ruhig" | "dich" | "deine" | "deinen" | "dein") {
                if let Some(b) = BEFEHL.iter().find(|b| b.0 == k) {
                    let n = if self.s[i].gross() { oben(b.1) } else { b.1.into() };
                    self.fund(i, i, "verb_form", format!("Die Aufforderung heißt „{}“", b.1), vec![n]);
                    continue;
                }
            }
            // "die Tür zu abschließen"
            if k == "zu" && i > 0 && self.grenze(i + 2) {
                let verbunden = format!("{}zu{}", self.k(i - 1), self.k(i + 1));
                let mut ab = i;
                while ab > 0 && !self.grenze(ab - 1) {
                    ab -= 1;
                }
                // "ihn jeden Tag an zu rufen", aber "Es fing an zu regnen"
                if VORSILBEN.contains(&self.k(i - 1)) && self.lex.genau(&verbunden).is_some_and(|w| w.ist(art::EIZ)) && !(ab..i).any(|j| self.verb(j)) && ab + 1 < i {
                    self.fund(i - 1, i + 1, "verb_form", "Das wird zusammengeschrieben".into(), vec![verbunden]);
                } else if let Some(n) = self.mit_zu(self.k(i + 1)) {
                    self.fund(i, i + 1, "verb_form", "Das „zu“ steht mitten im Wort".into(), vec![n]);
                }
            }
            // "wie er den Stuhl zurecht rückte", "um zurück zu gehen" nicht
            if ZUSAETZE.contains(&k) && !self.s[i].gross() && self.grenze(i + 2) && self.s.get(i + 1).is_some_and(|x| x.wort && !x.gross()) && !self.klammer(i) {
                let verbunden = format!("{}{}", self.z(i), self.k(i + 1));
                let verb = self.lex.genau(self.k(i + 1)).unwrap_or_default();
                // "was weg soll", "bis er zurueck war": Hilfs- und Modalverben bleiben allein
                // "heraus aufrufen": ein Verb mit eigenem Zusatz nimmt keinen zweiten
                let eigener = VORSILBEN.iter().any(|v| self.k(i + 1).strip_prefix(v).is_some_and(|r| r.len() > 3));
                let gebeugt = !eigener && (verb.ist(art::PRT | art::INF) || verb.ist(art::PA2) && self.k(i + 1).starts_with("ge"));
                let bekannt = self.lex.genau(&verbunden).is_some_and(|w| w.ist(art::PRS | art::PRT | art::INF | art::PA2));
                if !verb.ist(art::AUX | art::MOD) && (bekannt || ZUSAETZE_SICHER.contains(&k) && gebeugt && self.lex.genau(&verbunden).is_none()) {
                    self.fund(i, i + 1, "verb_form", "Das wird zusammengeschrieben".into(), vec![verbunden]);
                }
            }
        }
    }

    /// Gehoert der Zusatz zu einer Klammer im Teilsatz? "ueber den Befehl
    /// hinaus halten", "aus dem Haus heraus rufen", "hin und zurueck messen"
    fn klammer(&self, i: usize) -> bool {
        let auf: &[&str] = match self.k(i) {
            "hinaus" | "heraus" => &["über", "aus", "darüber", "daraus"],
            "hinein" | "herein" => &["in", "ins", "darin"],
            "zurück" => return self.vor(i) == "und" && i > 1 && matches!(self.k(i - 2), "hin" | "vor"),
            _ => return false,
        };
        let mut j = i;
        while j > 0 && !(self.grenze(j - 1) && self.k(j - 1) != "und") {
            j -= 1;
            if auf.contains(&self.k(j)) {
                return true;
            }
        }
        false
    }

    /// "abschließen" -> "abzuschließen"
    pub fn mit_zu(&self, k: &str) -> Option<String> {
        if !self.lex.genau(k)?.ist(art::INF) {
            return None;
        }
        VORSILBEN.iter().find_map(|v| {
            let n = format!("{v}zu{}", k.strip_prefix(v)?);
            self.lex.genau(&n).filter(|w| w.ist(art::EIZ)).map(|_| n)
        })
    }

    /// Zu einer Form, die es nicht gibt: das Verb und die richtige Form
    fn gemeint(&self, k: &str) -> Option<(String, String)> {
        let nennform = |st: &str| {
            let mut l = vec![format!("{st}en"), format!("{st}n")];
            // "hilfte": helfen
            if let Some(p) = st.rfind('i') {
                l.push(format!("{}e{}en", &st[..p], &st[p + 1..]));
            }
            l.into_iter().find(|n| n.len() > 3 && self.lex.genau(n).is_some_and(|w| w.ist(art::INF)))
        };
        for (e, person) in [("ete", ""), ("eten", "en"), ("te", ""), ("ten", "en"), ("test", "st"), ("tet", "t")] {
            let Some(inf) = k.strip_suffix(e).filter(|s| s.len() > 2).and_then(nennform).filter(|n| !matches!(n.as_str(), "sein" | "tun" | "haben" | "werden")) else { continue };
            let Some(n) = self.stark(&inf) else { continue };
            let n = if person == "en" && n.ends_with('e') { format!("{n}n") } else { format!("{n}{person}") };
            if self.lex.genau(&n).is_some() {
                return Some((inf, n));
            }
        }
        // das Mittelwort, auch "aufgemachen"
        let v = VORSILBEN.iter().copied().filter(|v| k.starts_with(v) && k[v.len()..].starts_with("ge")).max_by_key(|v| v.len()).unwrap_or("");
        let st = k[v.len()..].strip_prefix("ge")?;
        let gut = |n: String| self.lex.genau(&n).filter(|w| w.ist(art::PA2)).map(|_| n);
        if let Some(st) = st.strip_suffix("en") {
            let inf = nennform(st)?;
            return gut(format!("{v}ge{st}t")).or_else(|| gut(format!("{v}ge{st}et"))).map(|n| (format!("{v}{inf}"), n));
        }
        let st = st.strip_suffix("et").or_else(|| st.strip_suffix('t'))?;
        // "mitgeführt", "gebleicht": fehlt nur im Woerterbuch
        if gut(format!("ge{st}t")).is_some() || self.lex.genau(&format!("{st}te")).is_some() || st == "bleich" {
            return None;
        }
        // "gegangt"
        if let Some(n) = gut(format!("{v}ge{st}en")) {
            return Some((nennform(st).map_or(n.clone(), |i| format!("{v}{i}")), n));
        }
        let inf = nennform(st)?;
        if let Some(e) = EIGEN.iter().find(|e| e.0 == inf) {
            return gut(format!("{v}{}", e.2)).map(|n| (format!("{v}{inf}"), n));
        }
        let (vorn, hinten) = selbstlaut(st)?;
        ["ie", "i", "o", "u", "a"].iter().find_map(|s| gut(format!("{v}ge{vorn}{s}{hinten}en")).or_else(|| gut(format!("{v}ge{vorn}{s}{hinten}{}en", hinten.chars().last()?)))).map(|n| (format!("{v}{inf}"), n))
    }

    /// "gesungen" - "singen", "mitgekommen" - "mitkommen"
    pub fn nennform_zu(&self, k: &str) -> Vec<String> {
        let mut l: Vec<String> = vec![];
        for (i, _, p) in EIGEN {
            if let Some(vor) = k.strip_suffix(p) {
                l.push(format!("{vor}{i}"));
            }
        }
        let (vor, rest) = k.split_once("ge").unwrap_or(("", k));
        let st = rest.strip_suffix("en").or_else(|| rest.strip_suffix("et")).or_else(|| rest.strip_suffix('t')).unwrap_or(rest);
        l.extend([format!("{vor}{st}en"), format!("{vor}{st}n")]);
        if let Some((vorn, hinten)) = selbstlaut(st) {
            for s in ["i", "e", "ei", "ie", "a", "ü", "ö", "o"] {
                l.push(format!("{vor}{vorn}{s}{hinten}en"));
            }
        }
        // "mitkommen" steht nicht im Woerterbuch
        if !vor.is_empty() && VORSILBEN.contains(&vor) {
            if let Some(i) = self.nennform_zu(&k[vor.len()..]).into_iter().next() {
                return vec![format!("{vor}{i}")];
            }
        }
        l.into_iter().filter(|i| self.lex.genau(i).is_some_and(|w| w.ist(art::INF)) && self.mittelwort(i).first().is_some_and(|m| m == k)).take(1).collect()
    }

    /// "zerbrach" - "zerbrochen"
    pub fn aus_vergangenheit(&self, k: &str) -> Vec<String> {
        if let Some(e) = EIGEN.iter().find(|e| e.1 == k) {
            return vec![e.2.to_string()];
        }
        let Some((vorn, hinten)) = selbstlaut(k) else { return vec![] };
        ["e", "i", "ie", "a", "ei"].iter().map(|s| format!("{vorn}{s}{hinten}en")).filter(|i| self.lex.genau(i).is_some_and(|w| w.ist(art::INF)) && self.stark(i).as_deref() == Some(k)).flat_map(|i| self.mittelwort(&i)).take(1).collect()
    }

    /// Das Mittelwort zu einer Nennform: "schliessen" - "geschlossen",
    /// "abholen" - "abgeholt", "verbinden" - "verbunden"
    pub fn mittelwort(&self, inf: &str) -> Vec<String> {
        let gut = |n: &String| self.lex.genau(n).is_some_and(|w| w.ist(art::PA2));
        for v in VORSILBEN.iter().chain(&["um", "durch", "unter", "nieder", "teil", "statt", "kennen", "da"]) {
            let Some(rest) = inf.strip_prefix(v).filter(|r| self.lex.genau(r).is_some_and(|w| w.ist(art::INF))) else { continue };
            if let Some(n) = self.mittelwort(rest).into_iter().map(|n| format!("{v}{n}")).find(gut) {
                return vec![n];
            }
        }
        for (i, _, p) in EIGEN {
            if let Some(vor) = inf.strip_suffix(i) {
                let n = if vor.is_empty() { p.to_string() } else { format!("{vor}{}", p.strip_prefix("ge").unwrap_or(p)) };
                if matches!(vor, "" | "be" | "ver" | "ge" | "er" | "ent" | "zer" | "miss") && gut(&n) {
                    return vec![n];
                }
            }
        }
        let Some(st) = inf.strip_suffix("en").or_else(|| inf.strip_suffix('n')) else { return vec![] };
        let mut l = vec![format!("ge{st}t"), format!("ge{st}et")];
        if let Some((vorn, hinten)) = selbstlaut(st) {
            let doppelt = hinten.chars().last().map_or(String::new(), |c| c.to_string());
            for s in ["o", "u", "i", "ie", "a", "e"] {
                for h in [hinten.to_string(), format!("{hinten}{doppelt}"), hinten.replace("ss", "ß"), hinten.replace('ß', "ss")] {
                    l.push(format!("ge{vorn}{s}{h}en"));
                    if ["be", "ver", "er", "ent", "zer", "ge", "miss", "über", "unter", "wider", "hinter"].iter().any(|p| vorn.starts_with(p)) {
                        l.push(format!("{vorn}{s}{h}en"));
                    }
                }
            }
        }
        l.push(format!("ge{st}en"));
        l.push(format!("{st}t"));
        l.push(format!("{st}et"));
        l.into_iter().filter(|n| gut(n) && n != inf).take(1).collect()
    }

    /// Die Vergangenheit eines starken Verbs (ich, er)
    pub fn stark(&self, inf: &str) -> Option<String> {
        for (i, v, _) in EIGEN {
            if let Some(vor) = inf.strip_suffix(i).filter(|x| matches!(*x, "" | "be" | "ver" | "ge" | "er" | "ent" | "zer")) {
                return Some(format!("{vor}{v}"));
            }
        }
        let st = inf.strip_suffix("en")?;
        let (vorn, hinten) = selbstlaut(st)?;
        let gut = |n: &String| self.lex.genau(n).is_some_and(|w| w.ist(art::PRT) && w.pers & 4 != 0);
        let mut l: Vec<String> = ["a", "ie", "i", "o", "u"].iter().map(|s| format!("{vorn}{s}{hinten}")).collect();
        l.push(format!("{vorn}i{hinten}{}", hinten.chars().last()?));
        l.into_iter().find(gut)
    }
}

/// Was vor und nach dem letzten Selbstlaut steht: "schreib" -> "schr", "b"
fn selbstlaut(st: &str) -> Option<(&str, &str)> {
    let p = st.rfind(['a', 'e', 'i', 'o', 'u', 'ü', 'ä', 'ö'])?;
    let c = st[p..].chars().next()?;
    Some((st[..p].trim_end_matches(['e', 'a', 'i']), &st[p + c.len_utf8()..]))
}
