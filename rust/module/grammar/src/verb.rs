//! Das Verb: passt es zu dem, der es tut, steht es in der richtigen Form, und
//! welchen Fall verlangt es.
use crate::formen::*;
use crate::regeln::*;
use crate::valenz::Glied;

const ICH: u8 = 1;
const DU: u8 = 2;
const ER: u8 = 4;
const WIR: u8 = 8;
const IHR: u8 = 16;
const SIE: u8 = 32;
const MEHRERE: u8 = WIR | IHR | SIE;

/// Wem? -- diese Verben haben nie einen vierten Fall bei sich
pub const WEM: &[&str] = &["helf", "hilf", "half", "geholfen", "folg", "gefolgt", "dank", "gedankt", "begegn", "gehorch", "gratulier", "gehör", "vertrau", "misstrau", "ähnel", "geähnelt", "widersprach", "widersprech", "widersprich", "gefällt", "gefiel", "missfiel", "schmeckt", "geschmeckt", "genügt", "zugehört", "zugestimmt"];
/// Wem was? -- "Sie gab den Mann das Brot"
const WEM_WAS: &[&str] = &["gab", "gib", "geb", "schenk", "reich", "zeig", "erzähl", "erklär", "überreich", "verkauf", "schick"];
const WEM_GESAGT: &[&str] = &["gesagt", "sagte", "erzählt", "erzählte", "erklärt", "erklärte", "mitgeteilt", "versprochen", "versprach", "gegeben", "geschenkt", "geliehen", "gezeigt", "geschickt", "gebracht"];
/// Mit "sein" im Perfekt, nie mit "haben"
const MIT_SEIN: &[&str] = &["gegangen", "gekommen", "geblieben", "gewesen", "gestorben", "geschehen", "passiert", "verschwunden", "erschienen", "eingeschlafen", "aufgewacht", "angekommen", "gewachsen", "entstanden", "weggegangen", "hineingegangen", "hinausgegangen", "zurückgekommen", "zurückgekehrt", "aufgestanden", "gerannt", "gereist", "gewandert", "geflohen", "gestürzt", "heimgekommen", "mitgegangen", "umgefallen", "hingefallen", "abgestorben", "ausgestorben", "verstorben", "eingestürzt", "verblüht", "verwelkt", "untergegangen", "abgereist", "eingetroffen", "aufgetaucht", "ausgerutscht", "abgestürzt", "heimgekehrt", "zurückgeblieben"];
const ZEITEN: &[&str] = &["tag", "tage", "morgen", "abend", "nacht", "weg", "moment", "augenblick", "monat", "sommer", "winter", "herbst", "frühling", "woche", "jahr", "mal", "stunde", "minute", "sekunde", "zeit", "nachmittag", "vormittag", "mittag", "schritt", "sonntag", "montag", "dienstag", "mittwoch", "donnerstag", "freitag", "samstag", "sonnabend", "meter", "kilometer", "leben", "strecke", "fluss", "straße", "pfad", "spur", "weile"];
/// Nur mit einem Ziel: "Er ist zum Bahnhof gefahren", aber "Er hat den Wagen gefahren"
const MIT_ZIEL: &[&str] = &["gefallen", "gefahren", "geflogen", "gelaufen", "geschwommen", "gesprungen", "geklettert", "geritten", "gezogen"];
/// Damit beginnt ein Nebensatz, dessen Verb am Ende steht
const BINDEWORT: &[&str] = &["dass", "weil", "wenn", "ob", "als", "nachdem", "bevor", "obwohl", "während", "damit", "sobald", "falls", "ehe", "solange", "sodass", "bis", "indem", "seit", "wie", "wo", "warum", "weshalb", "wann"];
/// Verben, die eine Nennform bei sich haben koennen ("ging einkaufen")
const MIT_NENNFORM: &[&str] = &["lass", "läss", "ließ", "geh", "ging", "komm", "kam", "hör", "sah", "sieh", "spür", "fühl", "half", "hilf", "helf", "lern", "lehr", "bleib", "blieb", "schick", "heiß", "hieß", "brauch", "lieb", "hass", "hatt", "hast", "wird", "würd", "fahr", "fuhr", "fähr", "fand", "find", "mach", "bedeut"];

/// Das tut jemand, es stoesst ihm nicht zu
const SELBST: &[&str] = &["kauf", "trug", "trag", "aß", "isst", "ess", "trank", "trink", "schrieb", "schreib", "koch", "brauch", "hatte", "hat", "wollte", "will", "öffne", "nahm", "nimm", "such", "les", "las", "liest", "bau"];
const LEUTE: &[&str] = &["mutter", "vater", "bruder", "schwester", "freund", "freundin", "frau", "mann", "kind", "kindern", "tochter", "sohn", "oma", "opa", "eltern", "freunden", "brüdern", "schwestern", "bus", "zug", "brief", "anruf", "taxi", "arzt", "antwort", "nachricht", "regen", "straßenbahn", "onkel", "tante", "chef", "chefin", "kollegen", "kollegin", "nachbarn", "nachbarin"];
/// Verb, Verhaeltniswort: danach immer wen?, nicht wem?
const WEN: &[(&[&str], &str)] = &[
    (&["wart", "gewart", "freu", "gefreut", "hoff", "gehofft", "verlass", "verließ", "verläss"], "auf"),
    (&["denk", "dacht", "gedacht", "erinner", "glaub", "geglaubt"], "an"),
    (&["lach", "gelacht", "ärger", "geärgert", "sprach", "sprech", "spricht", "gesprochen", "red", "geredet", "freu"], "über"),
    (&["verlieb"], "in"),
];
/// Verb, Verhaeltniswort: danach immer wem?
const WO: &[(&[&str], &[&str])] = &[
    (&["bestand", "besteh", "beharr"], &["auf"]),
    (&["saß", "sitz", "lag", "lieg", "wohn", "schlief", "schläf"], &["in", "auf", "unter", "neben", "hinter", "vor", "zwischen"]),
];

fn beginnt(k: &str, l: &[&str]) -> bool {
    l.iter().any(|x| k.starts_with(x))
}

impl Satz<'_> {
    pub fn zeitwort(&self, i: usize) -> bool {
        ZEITEN.iter().any(|z| self.k(i).ends_with(z))
    }

    pub fn verben(&mut self) {
        let mut ab = 0;
        while ab < self.s.len() {
            let mut bis = ab;
            while !self.grenze(bis) {
                bis += 1;
            }
            if bis > ab {
                let davor = self.funde.len();
                self.verbform(ab, bis);
                self.fuerwort(ab, bis);
                self.nebensatz(ab, bis);
                self.hauptwort_und_verb(ab, bis);
                self.einer_ist(ab, bis);
                self.zwei_taeter(ab, bis);
                self.wem(ab, bis);
                self.wohin(ab, bis);
                self.bezug(ab, bis);
                // ein Fehler je Teilsatz: der zweite ist meist die Folge des ersten
                self.funde.truncate(davor + 1);
            }
            ab = bis + 1;
        }
        self.und_nennform();
        self.und_verb();
    }

    /// Ein Wort, das hier nur ein Verb sein kann
    pub fn nur_verb(&self, i: usize) -> bool {
        let Some(x) = self.s.get(i) else { return false };
        let w = x.w;
        // "zu helfen"
        if w.ist(art::INF) && i > 0 && self.k(i - 1) == "zu" {
            return false;
        }
        x.wort && w.pers != 0 && (!x.gross() || x.anfang && w.haupt == 0) && !w.eigenschaft() && w.begl == 0 && !w.ist(art::ADV | art::PRP | art::KON | art::PRD | art::PER | art::STV | art::ZAL | art::NEG) && (!w.ist(art::ZUS) || w.ist(art::PRS | art::PRT))
    }

    /// Wie `nur_verb`, dazu die Formen von sein, haben und werden, die
    /// nebenher ein seltenes anderes Wort sind
    pub fn verb(&self, i: usize) -> bool {
        self.nur_verb(i)
            || self.s.get(i).is_some_and(|x| {
                let k = x.klein.as_str();
                x.wort && x.w.pers != 0 && (!x.gross() || x.anfang) && (SEIN.contains(&k) || matches!(k, "hat" | "habe" | "haben" | "hatte" | "hatten" | "wird" | "werden" | "wurde" | "wurden"))
            })
    }

    /// Passt ein anderes Verb des Teilsatzes?
    fn anderes_verb(&self, mut ab: usize, mut bis: usize, ohne: usize, soll: u8) -> bool {
        // "ob er lachen oder weinen sollte"
        if self.w(ohne).ist(art::INF) {
            let bindet = |j: usize| matches!(self.k(j), "und" | "oder" | "sowie");
            while bis < self.s.len() && (!self.grenze(bis) || bindet(bis)) {
                bis += 1;
            }
            while ab > 0 && (!self.grenze(ab - 1) || bindet(ab - 1)) {
                ab -= 1;
            }
        }
        // "haben sich verdoppelt": das Mittelwort ist kein zweites
        let hilfs = self.w(ohne).ist(art::AUX);
        (ab..bis).any(|j| j != ohne && self.w(j).pers & soll != 0 && self.w(j).begl == 0 && !(hilfs && self.w(j).ist(art::PA2)) && (!self.s[j].gross() || self.s[j].anfang) && !matches!(self.k(j), "sein" | "seine"))
    }

    /// Das Ende der Gruppe nach dem Verhaeltniswort `j`, wenn dort eins steht
    pub fn verhaeltnis(&self, j: usize) -> Option<usize> {
        let f = verschmolzen(self.k(j));
        if f == 0 && verhaelt(self.k(j)) == 0 || self.s.get(j).is_some_and(|x| x.gross() && !x.anfang) {
            return None;
        }
        let g = if f != 0 { self.gruppe(j + 1, Some(f), false) } else { self.gruppe(j + 1, None, false).or_else(|| self.gruppe(j + 1, None, true)) };
        if let Some(g) = g {
            return Some(g.bis);
        }
        if self.k(j + 1) == "voller" && self.hauptwort(j + 2) != 0 {
            return Some(j + 2);
        }
        // "nach Hause", "vor ihr", "mit Anna"
        (j + 1 < self.s.len() && self.s[j + 1].wort && !self.nur_verb(j + 1)).then_some(j + 1)
    }

    /// Kann hier noch jemand stehen, der es tut?
    pub fn anderer_taeter(&self, ab: usize, bis: usize, ohne: (usize, usize), verb: u8) -> bool {
        let passt = |l: Lage| (l & NOM & PLU != 0 && verb & MEHRERE != 0) || (l & NOM & !PLU != 0 && verb & 0b111 != 0);
        let mut j = ab;
        while j < bis {
            if j >= ohne.0 && j <= ohne.1 {
                j += 1;
                continue;
            }
            let x = &self.s[j];
            if !x.wort {
                return true;
            }
            let k = x.klein.as_str();
            if let Some(e) = self.verhaeltnis(j) {
                j = e + 1;
                continue;
            }
            if let Some(g) = self.gruppe(j, None, false) {
                if g.lage == 0 || passt(g.lage) {
                    return true;
                }
                j = g.bis + 1;
                continue;
            }
            if matches!(k, "ihr" | "ihre" | "ihren") {
                return true;
            }
            if x.w.ist(art::ZAL) && x.w.begl == 0 && !x.w.ist(art::PER) {
                if verb & MEHRERE != 0 || k.starts_with("ein") {
                    return true;
                }
                j += 1;
                continue;
            }
            if x.w.ist(art::PER | art::STV | art::ZAL) && !matches!(k, "mich" | "dich" | "sich" | "ihn" | "ihm" | "ihnen" | "mir" | "dir") {
                return true;
            }
            if x.w.begl & NOM != 0 {
                return true;
            }
            if x.anfang && x.w.begl == 0 && (x.w.haupt != 0 && passt(x.w.haupt) || x.w.name != 0) && !x.w.ist(art::ADV | art::PRP | art::KON) {
                return true;
            }
            if x.gross() && !x.anfang && (x.w.haupt == 0 || x.w.name != 0 || passt(x.w.haupt)) {
                return true;
            }
            // "raschelte leise im Wind": so, nicht wer
            let umstand = x.w.ist(art::PRD | art::ADV) && !self.s.get(j + 1).is_some_and(|y| y.wort && (y.gross() || y.w.eigenschaft()));
            if x.w.eigenschaft() && !umstand && x.w.eig.iter().any(|l| passt(*l)) {
                return true;
            }
            if !x.bekannt && !k.starts_with("hin") && !k.starts_with("her") {
                return true;
            }
            j += 1;
        }
        false
    }

    /// Wer (`wer`) und Verb (`v`) passen nicht. Stehen sie weit auseinander,
    /// gehoert nur das Verb zur Stelle.
    fn unpassend(&mut self, wer: (usize, usize), v: usize, soll: u8) {
        let grund = format!("„{}“ und „{}“ passen nicht zusammen", self.wortlaut(wer.0, wer.1), self.z(v));
        let formen = self.verb_zu(self.z(v), soll);
        let nah = v == wer.1 + 1 || v + 1 == wer.0;
        let (a, b) = if nah { (wer.0.min(v), wer.1.max(v)) } else { (v, v) };
        let vorn = &self.text[self.s[a].von..self.s[v].von];
        let hinten = &self.text[self.s[v].bis..self.s[b].bis];
        let neu = formen.into_iter().map(|f| format!("{vorn}{f}{hinten}")).collect();
        self.fund(a, b, "person", grund, neu);
    }

    /// Das Fuerwort bei `i`, das nur der Taeter sein kann, und was zu ihm passt
    fn person(&self, i: usize) -> Option<u8> {
        let x = self.s.get(i)?;
        if x.gross() && !x.anfang {
            return None;
        }
        Some(match x.klein.as_str() {
            "ich" => ICH,
            "du" => DU,
            "er" | "man" => ER,
            "wir" => WIR,
            _ => return None,
        })
    }

    /// "Wir hat", "Gestern habe wir", "Das hast mir gutgetan"
    fn fuerwort(&mut self, ab: usize, bis: usize) {
        for i in ab..bis {
            // "er und ich gehen", "mehr als ich haben"
            let d = self.vor(i);
            if matches!(d, "und" | "oder" | "als" | "wie" | "noch" | "sowie") || matches!(self.k(i + 1), "und" | "oder") {
                continue;
            }
            if matches!(self.z(i + 1), "/" | "'" | "’") || matches!(self.z(i + 2), "'" | "’") || i > 0 && (self.z(i - 1) == "/" || self.w(i - 1).ist(art::PER) && i > ab) {
                continue;
            }
            let Some(soll) = self.person(i) else {
                if self.loses_fuerwort(ab, bis, i) {
                    return;
                }
                continue;
            };
            for v in [i + 1, i.wrapping_sub(1)] {
                if v < ab || v >= bis || !self.verb(v) || self.w(v).pers & soll != 0 {
                    continue;
                }
                if v < i && soll == DU && self.w(v).ist(art::IMP) {
                    continue;
                }
                if !self.anderes_verb(ab, bis, v, soll) {
                    self.unpassend((i, i), v, soll);
                    return;
                }
            }
        }
    }

    /// "es", "das" und "sie" koennen vieles sein; "bin", "bist" und "seid"
    /// passen aber nur zu ich, du und ihr.
    fn loses_fuerwort(&mut self, ab: usize, bis: usize, i: usize) -> bool {
        if !matches!(self.k(i), "es" | "das" | "sie" | "jemand" | "niemand" | "dies") || self.s[i].gross() && !self.s[i].anfang {
            return false;
        }
        let gemeint = |p: &[&str]| self.s.iter().any(|x| p.contains(&x.klein.as_str()));
        for v in [i + 1, i.wrapping_sub(1)] {
            if v < ab || v >= bis || !self.verb(v) || self.w(v).pers & (ER | SIE) != 0 || self.w(v).ist(art::IMP) {
                continue;
            }
            let p = self.w(v).pers;
            let da = p & DU != 0 && gemeint(&["du", "dein", "deine"]) || p & ICH != 0 && gemeint(&["ich"]) || p & IHR != 0 && gemeint(&["ihr", "euch"]) || p & WIR != 0 && gemeint(&["wir"]);
            // "Was hast das?", "Hast das gesehen?"
            if da || v < i && self.s[v].anfang || (ab..bis).any(|j| matches!(self.k(j), "was" | "wer" | "wen" | "wem")) || self.anderes_verb(ab, bis, v, ER | SIE) {
                continue;
            }
            let soll = if self.k(i) == "sie" && p & IHR != 0 { SIE } else { ER };
            self.unpassend((i, i), v, soll);
            return true;
        }
        false
    }

    /// "weil ich morgen nicht kommt", "dass die Kinder im Garten spielt"
    fn nebensatz(&mut self, ab: usize, bis: usize) {
        if !self.s[ab].anfang && !matches!(self.vor(ab), "," | "und" | "oder") && self.z(ab.wrapping_sub(1)) != "," || !BINDEWORT.contains(&self.k(ab)) || bis < ab + 3 {
            return;
        }
        let (v, i) = (bis - 1, ab + 1);
        // das Verb steht am Ende
        if !self.verb(v) || matches!(self.k(bis), "und" | "oder" | "sowie") && self.w(v).ist(art::INF) {
            return;
        }
        if let Some(soll) = self.person(i) {
            if v > i + 1 && self.w(v).pers & soll == 0 && !matches!(self.k(i + 1), "und" | "oder") && !self.anderes_verb(ab, bis, v, soll) {
                self.unpassend((i, i), v, soll);
            }
        } else if let Some(g) = self.gruppe(i + 1, None, false).filter(|g| matches!(self.k(i), "ihm" | "mir" | "dir" | "uns" | "euch" | "ihnen") && g.bis < v && SEIN.contains(&self.k(v)) && g.lage & NOM & !PLU == 0) {
            self.vergleichen(i + 1, bis, &g, v);
        } else if let Some(g) = self.gruppe(i, None, false) {
            if g.bis < v && (g.bis + 1 < v || !matches!(self.k(ab), "als" | "wie" | "seit" | "bis")) {
                self.vergleichen(i, bis, &g, v);
            }
        }
    }

    /// "Die Kinder spielt", "Am Abend kam die Maenner"
    fn hauptwort_und_verb(&mut self, ab: usize, bis: usize) {
        // nur, wo der Satz wirklich anfaengt: nach einem Komma koennte "die"
        // ein Fuerwort sein
        if !self.s[ab].anfang {
            return;
        }
        if let Some(g) = self.gruppe(ab, None, false) {
            if g.lage & NOM == 0 {
                // "Der Mädchen lächelte": ein zweiter Fall vor dem Verb
                let v = g.bis + 1;
                if g.lage != 0 && g.lage & !(GEN & PLU) == 0 && self.k(ab) == "der" && v < bis && self.nur_verb(v) && self.w(v).pers & ER != 0 && self.w(v).pers & SIE == 0 && !beginnt(self.k(v), &["bedarf", "bedurf", "gedachte", "gedenk", "erbarm", "entledig"]) && !self.anderer_taeter(v, bis, (v, v), ER) {
                    let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, NOM & !PLU);
                    let grund = format!("„{}“ passt nicht zu „{}“", self.wortlaut(g.ab, g.bis), self.z(v));
                    self.fund(g.ab, g.bis, "agreement", grund, neu);
                }
                return;
            }
            // "Die Kinder des Dorfes am Fluss"
            let mut v = g.bis + 1;
            loop {
                if let Some(h) = self.gruppe(v, None, false) {
                    if h.lage & GEN != 0 && (h.lage & NOM == 0 || self.k(v) == "der") {
                        v = h.bis + 1;
                        continue;
                    }
                }
                match self.verhaeltnis(v) {
                    Some(e) if e < bis => v = e + 1,
                    _ => break,
                }
            }
            // "das Fuerchten lehren"
            let nennform = self.w(v).ist(art::INF) && v + 1 == bis && g.lage & !NOM != 0;
            if v == bis && self.z(v) == "," && v + 3 < self.s.len() && (matches!(self.k(v + 1), "der" | "die" | "das" | "den" | "dem" | "dessen" | "deren") || verhaelt(self.k(v + 1)) != 0 && matches!(self.k(v + 2), "der" | "die" | "das" | "den" | "dem" | "denen")) {
                // "Der Mann, der dort wohnt, gehen": nach dem Einschub weiter
                let mut c = v + 1;
                while c < self.s.len() && !matches!(self.z(c), "," | "." | "!" | "?" | ":" | ";" | "–") {
                    c += 1;
                }
                if self.z(c) == "," && !(self.k(c + 2) == "und" && self.w(c + 3).pers != 0) && self.verb(c - 1) && self.verb(c + 1) && !(c + 1..self.s.len()).any(|j| matches!(self.k(j), "nur" | "sowohl" | "weder")) {
                    let mut ende = c + 1;
                    while !self.grenze(ende) {
                        ende += 1;
                    }
                    self.vergleichen(c + 1, ende, &g, c + 1);
                }
                return;
            }
            if v < bis && self.verb(v) && !nennform {
                self.vergleichen(ab, bis, &g, v);
            } else if self.k(bis) == "und" && bis == v {
                self.mehrere(ab, bis, &g);
            }
            return;
        }
        // erst etwas anderes, dann das Verb, dann der Taeter
        for v in ab + 1..bis {
            if !self.verb(v) {
                continue;
            }
            if let Some(g) = self.gruppe(v + 1, None, false) {
                if g.bis < bis && !self.w(v).ist(art::IMP) && !(g.bis + 1 == bis && matches!(self.z(bis), "und" | "sowie" | "," | "oder") && !self.nur_verb(bis + 1)) && !self.aufzaehlung(g.bis + 1) && !(ab..v).any(|j| matches!(self.k(j), "sowohl" | "auch")) {
                    self.vergleichen(ab, bis, &g, v);
                }
            } else if self.w(v + 1).ist(art::ZAL) && self.w(v + 1).begl == 0 && v + 2 < bis && !self.k(v + 1).starts_with("ein") && self.w(v).pers & SIE == 0 && self.w(v).pers & ER != 0 {
                // "In der Schublade lag zwei Briefe"
                let n = if self.w(v + 2).eigenschaft() && !self.s[v + 2].gross() { v + 3 } else { v + 2 };
                let h = self.hauptwort(n);
                let mass = self.zeitwort(n) || MASSE.contains(&self.k(n)) || self.k(n).ends_with("en") && h & NOM == 0;
                if n < bis && h & NOM & PLU != 0 && !mass && !self.fremd_nach(n) && !self.anderer_taeter(ab, bis, (v + 1, n), self.w(v).pers) {
                    self.unpassend((v + 1, n), v, SIE);
                }
            }
            return;
        }
    }

    /// "zwei Meter Schnee": das Hauptwort dahinter ist gemeint
    fn fremd_nach(&self, i: usize) -> bool {
        self.s.get(i + 1).is_some_and(|x| x.wort && x.gross())
    }

    /// "Er ist keine Lehrer", "Jeder von uns haben"
    fn einer_ist(&mut self, ab: usize, bis: usize) {
        if self.person(ab).is_some_and(|p| p & 7 != 0) && matches!(self.k(ab + 1), "ist" | "bin" | "bist" | "war" | "warst") {
            if let Some(g) = self.gruppe(ab + 2, None, false).filter(|g| g.bis + 1 == bis && g.lage & NOM != 0 && g.lage & NOM & !PLU == 0 && !beginnt(self.k(g.ab), &["all", "viel", "der"])) {
                let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, NOM & !PLU);
                self.fund(g.ab, g.bis, "agreement", format!("„{}“ passt nicht zu „{}“", self.wortlaut(g.ab, g.bis), self.z(ab)), neu);
            }
            return;
        }
        if matches!(self.k(ab), "jeder" | "jede" | "jedes" | "keiner" | "keine" | "einer" | "eine" | "niemand") && (self.k(ab + 1) == "von" || self.s[ab].anfang && self.gruppe(ab + 1, None, false).is_some_and(|g| g.lage & GEN & PLU != 0 && g.lage & !GEN == 0)) {
            let v = match self.k(ab + 2) {
                "uns" | "euch" | "ihnen" => ab + 3,
                _ if self.k(ab + 1) != "von" => self.gruppe(ab + 1, None, false).map_or(0, |g| g.bis + 1),
                _ => self.verhaeltnis(ab + 1).map_or(0, |e| e + 1),
            };
            if v > 0 && v < bis && self.verb(v) && self.w(v).pers & ER == 0 && !self.anderes_verb(ab, bis, v, ER) && !self.anderer_taeter(v, bis, (v, v), self.w(v).pers) {
                self.unpassend((ab, ab), v, ER);
            }
        }
    }

    /// "Der Mann und die Frau geht", "Meine Eltern und ich war"
    fn mehrere(&mut self, ab: usize, und: usize, g: &Gruppe) {
        // "Jede Taste und jeder Klick beendet es"
        if beginnt(self.k(g.ab), &["jed", "kein"]) {
            return;
        }
        let (ende, soll) = if let Some(p) = self.person(und + 1) {
            (und + 1, if p == ER { SIE } else if p == DU { IHR } else { WIR })
        } else if let Some(h) = self.gruppe(und + 1, None, false).filter(|h| h.lage & NOM != 0) {
            (h.bis, SIE)
        } else {
            return;
        };
        let v = ende + 1;
        if !self.verb(v) || self.w(v).pers & (SIE | soll) != 0 || g.lage & NOM == 0 {
            return;
        }
        let mut bis = v;
        while !self.grenze(bis) {
            bis += 1;
        }
        // "Den Hund und die Katze jagte der Fuchs"
        if (v + 1..bis).any(|j| self.w(j).pers & SIE != 0 && self.w(j).begl == 0 && !self.s[j].gross() && !self.w(j).ist(art::INF)) || self.anderer_taeter(v, bis, (v, v), self.w(v).pers) {
            return;
        }
        self.unpassend((ab, ende), v, soll);
    }

    /// "Dazu zählen ein Umgang mit X, ein Gespür für Y sowie die Fähigkeit"
    fn aufzaehlung(&self, ab: usize) -> bool {
        let mut j = ab;
        while let Some(e) = self.verhaeltnis(j) {
            j = e + 1;
        }
        // ein zweiter Fall dazwischen
        if let Some(g) = self.gruppe(j, None, false).filter(|g| g.lage & GEN != 0) {
            j = g.bis + 1;
        }
        matches!(self.z(j), "," | "und" | "sowie") && self.gruppe(j + 1, None, false).is_some_and(|g| g.lage & NOM != 0)
    }

    fn vergleichen(&mut self, ab: usize, bis: usize, g: &Gruppe, v: usize) {
        let n = g.lage & NOM;
        let a = self.k(g.ab);
        // "Ihr Maedchen seid", "viele Abgeordnete haben"
        if a == "ihr" && self.hauptwort(g.bis) & NOM & PLU != 0 || beginnt(a, &["viel", "all", "beid", "manch", "wenig", "mehrer"]) && self.w(v).pers & SIE != 0 || self.fremd(g) {
            return;
        }
        if MENGEN.iter().any(|m| self.k(g.bis).ends_with(m)) {
            return;
        }
        let soll = match (n & PLU != 0, n & !PLU != 0) {
            (true, false) => SIE,
            (false, true) => ER,
            _ => return,
        };
        let ist = self.w(v).pers;
        if ist & soll != 0 || self.anderes_verb(ab, bis, v, soll) {
            return;
        }
        // "Ein Problem sind die Kosten": beides geht
        if SEIN.contains(&self.k(v)) && ist & (ER | SIE) != 0 && self.anderer_taeter(ab, bis, (g.ab, g.bis), ist) {
            return;
        }
        // kann die Gruppe nur der Taeter sein, braucht es keine Suche
        let sicher = g.lage & !NOM == 0 && g.ab == ab;
        if sicher || !self.anderer_taeter(ab, bis, (g.ab, g.bis), ist) {
            self.unpassend((g.ab, g.bis), v, soll);
        }
    }

    /// "Er sah ein grosser Vogel": wer es tut, steht schon da
    fn zwei_taeter(&mut self, ab: usize, bis: usize) {
        if (ab..bis).any(|j| SEIN.contains(&self.k(j)) || GLEICHSETZT.contains(&self.k(j)) || matches!(self.k(j), "als" | "wie") || j > ab && NEBENSATZ.contains(&self.k(j))) {
            return;
        }
        let mut erster = None;
        let mut verb = false;
        let mut j = ab;
        while j < bis {
            if verhaelt(self.k(j)) != 0 || verschmolzen(self.k(j)) != 0 {
                let f = verschmolzen(self.k(j));
                let g = if f != 0 { self.gruppe(j + 1, Some(f), false) } else { self.gruppe(j + 1, None, false) };
                j = g.map_or(j + 1, |g| g.bis + 1);
                continue;
            }
            // "Sie kaufte ein neuer Hut", aber "Sie traf ein Schlag"
            let sie = j == ab && self.k(j) == "sie" && beginnt(self.k(j + 1), SELBST);
            if self.person(j).is_some() || sie {
                if erster.is_none() {
                    erster = Some(j);
                }
            } else if let Some(g) = self.gruppe(j, None, false) {
                // "Ich habe der Schluessel verloren": der zweite Fall haette etwas vor sich
                let frei = self.w(j.wrapping_sub(1)).pers != 0 && !(ab..j).any(|x| beginnt(self.k(x), &["gedacht", "gedenk", "bedarf", "bedurf", "bedürf"]));
                let nur = NOM | if frei { GEN & PLU } else { 0 };
                if g.lage & NOM != 0 && g.lage & !nur == 0 && self.k(g.ab) != "ihr" && self.k(g.bis) != "zeitlang" && !self.fremd(&g) {
                    if erster.is_some() && verb {
                        let fall = if (ab..bis).any(|j| self.w(j).pers != 0 && beginnt(self.k(j), WEM) && self.k(j) != "dank") { DAT } else { AKK };
                        let was = if fall == DAT { "Dativ stehen (wem?)" } else { "Akkusativ stehen (wen?)" };
                        let grund = format!("„{}“ muss hier im {was}", self.wortlaut(g.ab, g.bis));
                        let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, fall);
                        self.fund(g.ab, g.bis, "subject", grund, neu);
                        return;
                    }
                    if erster.is_none() && j == ab {
                        erster = Some(j);
                    }
                }
                j = g.bis + 1;
                continue;
            } else if self.verb(j) {
                verb = true;
            }
            j += 1;
        }
    }

    /// "Sie half den alten Mann", "Er folgte das Maedchen", "Sie gab den Mann
    /// das Brot", "Ich half ihn"
    fn wem(&mut self, ab: usize, bis: usize) {
        // "Der Mann, den ich gestern geholfen habe"
        let letzte = |l: &[&str]| (bis.saturating_sub(2).max(ab + 2)..bis).any(|j| l.contains(&self.k(j)));
        if ab > 1 && self.z(ab - 1) == "," && matches!(self.k(ab), "den" | "die") && self.person(ab + 1).is_some() && letzte(&["geholfen", "half", "helfe", "folgte", "gedankt", "dankte", "vertraut", "vertraue", "vertraute", "gefiel", "gefällt", "gehorcht", "gehorchte", "begegnet", "begegnete", "gratuliert", "zugehört", "misstraut", "misstraute"]) && !(ab + 2..bis).any(|j| self.k(j) == "zu" || self.w(j).ist(art::INF | art::EIZ)) {
            self.fund(ab, ab, "object", format!("„{}“ verlangt den Dativ (wem?)", self.z(if self.w(bis - 1).ist(art::AUX) { bis - 2 } else { bis - 1 })), if self.k(ab) == "den" {
                vec!["dem".into()]
            } else {
                match self.gemeint_sein(ab - 1) {
                    Some(a) if a & 8 == 0 => vec!["der".into()],
                    Some(a) if a & 2 == 0 => vec!["denen".into()],
                    _ => vec!["der".into(), "denen".into()],
                }
            });
            return;
        }
        let hilfs = |j: usize| self.w(j).ist(art::AUX | art::MOD) || matches!(self.k(j), "würde" | "würden" | "wollte" | "wollten" | "konnte" | "konnten");
        let mut voll = (ab..bis).filter(|&j| {
            let x = &self.s[j];
            x.wort && x.klein != "bitte" && x.w.begl == 0 && (!x.gross() || x.anfang && x.w.haupt == 0) && (x.w.pers != 0 || x.w.ist(art::INF | art::PA2 | art::IMP)) && !hilfs(j)
        });
        let (Some(v), None) = (voll.next(), voll.next()) else { return };
        let k = self.k(v);
        // "Die Koenigin befahl den Diener, ... die Tore zu schliessen"
        if matches!(k, "befahl" | "befahlen" | "befiehlt" | "befohlen" | "erlaubte" | "erlaubten" | "erlaubt" | "verbot" | "verboten" | "verbietet" | "empfahl" | "empfahlen" | "empfohlen" | "gestattete" | "riet" | "rieten" | "drohte" | "drohten") && self.z(bis) == "," && (bis..self.s.len()).any(|j| self.k(j) == "zu" && self.w(j + 1).ist(art::INF) || self.w(j).ist(art::EIZ)) {
            let wen: Vec<Glied> = self.glieder(ab, bis).into_iter().filter(|g| g.vor.is_none() && g.lage & AKK != 0 && g.lage & NOM == 0 && !self.zeitwort(g.bis)).collect();
            if let [g] = &wen[..] {
                if g.ab != g.bis && !(ab..bis).any(|j| matches!(self.k(j), "mir" | "dir" | "ihm" | "ihnen" | "uns" | "euch" | "es")) {
                    let (x, y) = (g.ab, g.bis);
                    let neu = self.gruppe_richtig(x, x, y, DAT);
                    self.fund(x, y, "object", format!("„{}“ verlangt hier den Dativ (wem?)", self.z(v)), neu);
                }
            }
            return;
        }
        // "Niemand hatte die Kollegin gesagt, wo ..."
        if WEM_GESAGT.contains(&k) && self.z(bis) == "," && matches!(self.k(bis + 1), "dass" | "wo" | "wie" | "wann" | "warum" | "ob" | "was" | "wer") && !(ab..bis).any(|j| matches!(self.k(j), "mir" | "dir" | "ihm" | "ihr" | "ihnen" | "uns" | "euch" | "als" | "und" | "wie" | "über")) {
            let wer = self.person(ab).is_some() || matches!(self.k(ab), "niemand" | "jemand" | "keiner");
            let h = if self.verb(ab + 1) { ab + 2 } else { bis };
            if let Some(g) = self.gruppe(h, None, false).filter(|g| wer && g.bis < bis && g.lage & AKK != 0 && g.lage & DAT == 0 && crate::valenz::MENSCHEN.contains(&self.k(g.bis))) {
                let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, DAT);
                self.fund(g.ab, g.bis, "object", format!("„{}“ verlangt hier den Dativ (wem?)", self.z(v)), neu);
            }
            return;
        }
        // "Mein Bruder, der nie etwas verleiht, hat seine Nachbarin sein Rad gegeben"
        if ab > 2 && self.z(ab - 1) == "," && WEM_GESAGT.contains(&k) && v + 1 == bis && self.k(ab).starts_with("ha") && self.gruppe(0, None, false).is_some_and(|g| g.lage & NOM != 0 && self.z(g.bis + 1) == "," && matches!(self.k(g.bis + 2), "der" | "die" | "das")) {
            if let Some(a) = self.gruppe(ab + 1, None, false).filter(|a| a.lage & AKK != 0 && a.lage & DAT == 0 && crate::valenz::MENSCHEN.contains(&self.k(a.bis)) && self.gruppe(a.bis + 1, None, false).is_some_and(|b| b.bis < bis && b.lage & AKK != 0)) {
                let neu = self.gruppe_richtig(a.ab, a.ab, a.bis, DAT);
                self.fund(a.ab, a.bis, "object", format!("„{}“ verlangt hier den Dativ (wem?)", self.z(v)), neu);
                return;
            }
        }
        let nur_wem = beginnt(k, WEM) && !beginnt(k, &["folgend", "dankbar"]) && (k != "gehört" || v + 1 < bis && !(ab..bis).any(|j| self.w(j).ist(art::AUX | art::MOD) && self.w(j).begl == 0 || matches!(self.k(j), "wird" | "zu"))) && k != "dank";
        let wem_was = beginnt(k, WEM_WAS) && self.w(v).pers != 0;
        if !nur_wem && !wem_was || nur_wem && (ab..bis).any(|j| matches!(self.k(j), "als" | "wie" | "es") || self.k(j) == "zu" && (self.w(j + 1).ist(art::INF) || j + 1 >= bis)) {
            return;
        }
        let wer = (ab..bis).any(|j| self.person(j).is_some());
        // die Gruppen ohne Verhaeltniswort
        let mut gruppen: Vec<Gruppe> = vec![];
        let mut j = ab;
        while j < bis {
            if let Some(e) = self.verhaeltnis(j) {
                j = e + 1;
            } else if let Some(g) = self.gruppe(j, None, false) {
                j = g.bis + 1;
                gruppen.push(g);
            } else {
                if nur_wem && matches!(self.k(j), "ihn" | "mich" | "dich") && !self.s[j].gross() {
                    let neu = match self.k(j) {
                        "ihn" => "ihm",
                        "mich" => "mir",
                        _ => "dir",
                    };
                    self.fund(j, j, "object", format!("„{}“ verlangt den Dativ (wem?)", self.z(v)), vec![neu.to_string()]);
                    return;
                }
                j += 1;
            }
        }
        gruppen.retain(|g| !ZEITEN.iter().any(|z| self.k(g.bis).ends_with(z)) && !self.fremd(g));
        // "Sie schenkten ihrer Oma einem Korb": zweimal wem?
        if wem_was && gruppen.len() > 1 {
            let (a, b) = (&gruppen[gruppen.len() - 2], &gruppen[gruppen.len() - 1]);
            if a.bis + 1 == b.ab && a.lage & DAT != 0 && a.lage & AKK == 0 && b.lage != 0 && b.lage & !DAT == 0 && !gruppen.iter().any(|g| g.lage & AKK != 0 && g.lage & NOM == 0) {
                let (x, y) = (b.ab, b.bis);
                let neu = self.gruppe_richtig(x, x, y, AKK);
                self.fund(x, y, "object", format!("Wem? steht schon da, hier sagt „{}“, was (wen?)", self.z(v)), neu);
                return;
            }
        }
        if gruppen.iter().any(|g| g.lage & DAT != 0) || (ab..bis).any(|j| !gruppen.iter().any(|g| g.ab == j) && matches!(self.k(j), "mir" | "dir" | "ihm" | "ihr" | "ihnen" | "uns" | "euch" | "sich")) {
            return;
        }
        gruppen.retain(|g| self.k(g.bis) != "zeitlang");
        let falsch = if nur_wem {
            // sicher ist es nur, wenn der Taeter feststeht
            gruppen.iter().find(|g| g.lage & AKK != 0 && (g.lage & NOM == 0 || wer)).or_else(|| match gruppen.as_slice() {
                // "Das Kleid gefaellt ihr Mann"
                [a, b] if a.bis + 1 == v && b.ab == v + 1 && a.lage & NOM != 0 && b.lage != 0 && b.bis + 1 == bis => Some(b),
                _ => None,
            })
        } else if wer || self.s[ab].anfang && self.k(ab) == "sie" {
            match gruppen.as_slice() {
                [a, b] if a.bis + 1 == b.ab && a.lage & NOM == 0 && a.lage & AKK != 0 && b.lage & AKK != 0 => Some(a),
                _ => None,
            }
        } else {
            None
        };
        if let Some(g) = falsch.cloned() {
            let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, DAT);
            self.fund(g.ab, g.bis, "object", format!("„{}“ verlangt hier den Dativ (wem?)", self.z(v)), neu);
        }
    }

    /// "Sie wartete auf ihrem Bruder", "Er stellte die Lampe auf dem Tisch",
    /// "Sie hat es ihn gesagt"
    fn wohin(&mut self, ab: usize, bis: usize) {
        let verb = |x: &Self, l: &[&str]| (ab..bis).any(|j| (x.w(j).pers != 0 || x.w(j).ist(art::PA2 | art::INF)) && (!x.s[j].gross() || x.s[j].anfang) && beginnt(x.k(j), l));
        for j in ab..bis {
            let k = self.k(j);
            if k == "es" && self.k(j + 1) == "ihn" && j + 1 < bis && verb(self, &["sag", "gesagt", "zeig", "gezeigt", "erzähl", "geschenk", "schenk", "erklär", "versprach", "versproch", "erlaub", "verbot", "verziehen"]) {
                self.fund(j + 1, j + 1, "object", "Hier steht der Dativ (wem?)".into(), vec!["ihm".into()]);
                return;
            }
            // "Ich denke oft an dir"
            if let Some(n) = match self.k(j + 1) {
                "mir" => Some("mich"),
                "dir" => Some("dich"),
                "ihm" => Some("ihn"),
                _ => None,
            } {
                if j + 1 < bis && WEN.iter().any(|(v, p)| *p == k && verb(self, v)) && !(j + 2 < bis && self.w(j + 2).eigenschaft()) {
                    self.fund(j + 1, j + 1, "object", format!("Hier steht nach „{k}“ der Akkusativ (wen?)"), vec![n.into()]);
                    return;
                }
            }
            // "Die Katze saß unter den Tisch"
            if WO.iter().any(|(v, p)| p.contains(&k) && verb(self, v)) {
                let eins = (ab..bis).filter(|&x| self.verb(x)).count() == 1 && (ab..j).any(|x| self.verb(x));
                // "saß in eine Decke gehüllt", "bis in die Nacht"
                let frei = eins && !(ab..bis).any(|x| self.w(x).ist(art::PA2) || x < j && matches!(self.k(x), "bis" | "weit" | "sich" | "ihn" | "es" | "sie") && x > ab || matches!(self.k(x), "hinein" | "hinaus" | "hinauf" | "hin"));
                if let Some(g) = self.gruppe(j + 1, None, false).filter(|g| frei && g.bis < bis && g.lage & AKK != 0 && g.lage & DAT == 0 && !self.zeitwort(g.bis) && !self.fremd(g)) {
                    let neu = self.gruppe_richtig(j, j + 1, g.bis, DAT);
                    self.fund(j, g.bis, "object", format!("Hier steht nach „{k}“ der Dativ (wem? wo?)"), neu);
                    return;
                }
            }
            let Some(g) = (if verhaelt(k) == DAT | AKK { self.gruppe(j + 1, None, false) } else { None }) else { continue };
            if g.bis >= bis || g.lage & DAT == 0 || g.lage & AKK != 0 || self.fremd(&g) {
                continue;
            }
            let leute = LEUTE.contains(&self.k(g.bis)) && WEN.iter().any(|(v, p)| *p == k && verb(self, v));
            // "legte das Buch auf dem Tisch": wohin?
            let ende = g.bis + 1 == bis || g.bis + 2 == bis && self.w(bis - 1).ist(art::PA2);
            let davor = (ab..j).any(|a| self.gruppe(a, None, false).is_some_and(|o| o.bis + 1 == j && o.lage & AKK != 0 && !beginnt(self.k(o.bis), &["frage", "antrag", "weiche", "bein"])));
            let wohin = ende && davor && matches!(k, "auf" | "neben" | "unter" | "hinter") && !ZEITEN.iter().any(|z| self.k(g.bis).ends_with(z)) && verb(self, &["legt", "lege", "gelegt", "stellt", "stelle", "gestellt", "setzt", "setze", "gesetzt"]);
            if leute || wohin {
                let neu = self.gruppe_richtig(j, j + 1, g.bis, AKK);
                let frage = if leute { "wen?" } else { "wohin?" };
                self.fund(j, g.bis, "object", format!("Hier steht nach „{k}“ der Akkusativ ({frage})"), neu);
                return;
            }
        }
    }

    /// "Ich muss jetzt gehe", "Er hat das gestern macht", "ich habe gegangen",
    /// "er versuchte zu schlaeft"
    fn verbform(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        let k = self.k(e);
        // nur gebeugt: weder Nennform noch Mittelwort
        let gebeugt = self.nur_verb(e) && !self.s[e].gross() && !self.w(e).ist(art::INF | art::PA2 | art::EIZ);
        let gebeugt = gebeugt && !SEIN.contains(&k) && !self.w(e).ist(art::AUX | art::MOD);
        if gebeugt && e > ab && self.k(e - 1) == "zu" && !matches!(self.vor(e - 1), "ab" | "und") && !(ab..e).any(|j| matches!(self.k(j), "auf" | "darauf")) {
            let n = self.verb_als(k, art::INF);
            if !n.is_empty() {
                let zu = self.z(e - 1);
                self.fund(e - 1, e, "verb_form", "Nach „zu“ steht die Nennform".into(), n.into_iter().map(|x| format!("{zu} {x}")).collect());
                return;
            }
        }
        // das gebeugte Verb des Hauptsatzes, direkt beim Taeter
        let Some(m) = (ab..e).find(|&j| self.s[j].wort && self.w(j).pers != 0 && (!self.s[j].gross() || self.s[j].anfang) && !matches!(self.k(j), "sein" | "seine")) else { return };
        let neben = |i: usize| i >= ab && i < bis && (self.person(i).is_some() || matches!(self.k(i), "sie" | "es" | "das" | "ihr"));
        let links = self.gruppe(ab, None, false).is_some_and(|g| g.bis + 1 == m && g.lage & NOM != 0);
        let rechts = self.gruppe(m + 1, None, false).is_some_and(|g| g.lage & NOM != 0);
        if !neben(m + 1) && !neben(m.wrapping_sub(1)) && !links && !rechts {
            return;
        }
        if (ab..bis).any(|j| NEBENSATZ.contains(&self.k(j)) || BINDEWORT.contains(&self.k(j)) || self.k(j).starts_with("welch")) {
            return;
        }
        let z = self.k(m);
        let haben = matches!(z, "habe" | "hast" | "hat" | "haben" | "habt" | "hatte" | "hattest" | "hatten" | "hattet" | "hätte" | "hätten" | "hättest");
        let will = self.w(m).ist(art::MOD) && !beginnt(z, &["lass", "läss", "ließ", "brauch"]) || matches!(z, "werde" | "wirst" | "wird" | "werden" | "werdet" | "würde" | "würdest" | "würden" | "würdet");
        // "Das will ich meint er": zwei Saetze ohne Komma
        if (haben || will) && gebeugt && e > m + 1 && !neben(e - 1) {
            let n = self.verb_als(k, if haben { art::PA2 } else { art::INF });
            if !n.is_empty() && !k.starts_with("ein") {
                let grund = format!("Nach „{}“ steht hier {}", self.z(m), if haben { "das Mittelwort („gemacht“)" } else { "die Nennform („machen“)" });
                self.fund(e, e, "verb_form", grund, n);
                return;
            }
        }
        // "Noch vor dem Fruehstueck ist sie durch den See schwamm"
        if matches!(z, "bin" | "bist" | "ist" | "sind" | "war" | "waren") && gebeugt && e > m + 1 && !neben(e - 1) && self.w(e).ist(art::PRT) && !self.w(e).ist(art::PA2) && self.nur_verb(e) {
            let mut n = self.aus_vergangenheit(k);
            if n.is_empty() {
                n = self.verb_als(k, art::PA2);
            }
            if !n.is_empty() {
                self.fund(e, e, "verb_form", format!("Nach „{}“ steht hier das Mittelwort („gemacht“)", self.z(m)), n);
                return;
            }
        }
        // "Das Haus wurde letztes Jahr bauen"
        let beides = self.w(e).ist(art::INF) && !self.w(e).eigenschaft() || gebeugt && e > m + 2 && !neben(e - 1) && self.w(e).ist(art::PRT);
        if matches!(z, "wurde" | "wurden") && beides && !self.w(e).ist(art::PA2) && !self.s[e].gross() && !(ab..e).any(|j| self.k(j) == "zu") {
            let mut n = self.mittelwort(k);
            if n.is_empty() {
                n = self.verb_als(k, art::PA2);
            }
            if n.is_empty() {
                n = self.aus_vergangenheit(k);
            }
            if !n.is_empty() {
                self.fund(e, e, "verb_form", format!("Nach „{}“ steht hier das Mittelwort („gemacht“)", self.z(m)), n);
                return;
            }
        }
        if !haben || (ab..bis).any(|j| SEIN.contains(&self.k(j))) || !MIT_SEIN.contains(&k) && !MIT_ZIEL.contains(&k) || MIT_ZIEL.contains(&k) && !(m + 1..e).any(|j| matches!(self.k(j), "vom" | "zum" | "zur" | "nach" | "ins" | "aus") || matches!(self.k(j), "auf" | "in" | "über" | "an" | "unter" | "hinter") && self.gruppe(j + 1, None, false).is_some_and(|g| g.bis < e && g.lage & AKK != 0 && g.lage & DAT == 0)) {
            return;
        }
        // "Er hat es kommen sehen", "hat ihn gestürzt": mit einem vierten Fall geht "haben"
        if k == "gestürzt" || (m + 1..e).any(|j| matches!(self.k(j), "es" | "ihn" | "sie" | "was" | "etwas" | "sich") || MIT_ZIEL.contains(&k) && self.gruppe(j, None, false).is_some_and(|g| g.lage & AKK != 0 && !self.zeitwort(g.bis) && self.verhaeltnis(j.wrapping_sub(1)).is_none())) {
            return;
        }
        let p = self.person(m + 1).or_else(|| if m > 0 { self.person(m - 1) } else { None }).unwrap_or(self.w(m).pers);
        let i = [2, 0, 1, 3, 5, 4].into_iter().find(|b| p & 1 << b != 0).unwrap_or(2);
        let reihe = if z.starts_with("hät") {
            ["wäre", "wärst", "wäre", "wären", "wärt", "wären"]
        } else if z.starts_with("hatt") {
            ["war", "warst", "war", "waren", "wart", "waren"]
        } else {
            ["bin", "bist", "ist", "sind", "seid", "sind"]
        };
        let n = if self.s[m].gross() { oben(reihe[i]) } else { reihe[i].to_string() };
        self.fund(m, m, "verb_form", format!("„{k}“ bildet das Perfekt mit „sein“"), vec![n]);
    }

    /// "sie antwortete nicht und starrten", "am Tisch saßen und lachte"
    fn und_verb(&mut self) {
        for u in 2..self.s.len() {
            let x = u + 1;
            if self.k(u) != "und" || !self.nur_verb(x) || self.w(x).ist(art::INF | art::PA2) || self.w(x).ist(art::IMP) && self.w(x).pers & (DU | IHR) == 0 {
                continue;
            }
            let mut ab = u;
            while ab > 0 && !self.grenze(ab - 1) {
                ab -= 1;
            }
            let mut bis = x + 1;
            while !self.grenze(bis) {
                bis += 1;
            }
            let mut verben = (ab..u).filter(|&j| self.w(j).pers != 0 && self.w(j).begl == 0 && (!self.s[j].gross() || self.s[j].anfang && self.w(j).haupt == 0) && !matches!(self.k(j), "sein" | "seine"));
            let (Some(v), None) = (verben.next(), verben.next()) else { continue };
            let (mut a, b) = (self.w(v).pers, self.w(x).pers);
            // wer es tut, sagt, welche Person das erste Verb ist
            let wer = self.gruppe(ab, None, false).filter(|g| self.s[ab].anfang && g.bis + 1 == v).map_or(0, |g| g.lage & NOM);
            if wer & !PLU != 0 && wer & PLU == 0 || matches!(self.k(ab), "er" | "es") && ab + 1 == v {
                a &= ER;
            }
            let ich = match self.k(ab) { "ich" => 1, "du" => 2, "wir" => 8, _ => 0 };
            if ich != 0 && ab + 1 == v && self.nur_verb(v) && a & ich != 0 && b & ich == 0 && !self.w(x).ist(art::MOD | art::AUX) && !(x + 1..bis).any(|j| matches!(self.k(j), "er" | "ihr" | "man" | "sie" | "es")) {
                let neu = self.verb_zu(self.z(x), ich);
                self.fund(x, x, "person", format!("„{}“ passt nicht zu „{}“", self.z(x), self.z(ab)), neu);
                continue;
            }
            if !self.nur_verb(v) || a & b != 0 || self.w(v).ist(art::IMP) && a != ER || a & (ER | SIE) == 0 || b & (ER | SIE) == 0 && a != ER || (if b & (ER | SIE) == 0 { (x + 1..bis).any(|j| matches!(self.k(j), "ihr" | "du")) } else { self.anderer_taeter(x + 1, bis, (x, x), b) }) {
                continue;
            }
            let neu = self.verb_zu(self.z(x), if a & ER != 0 { ER } else { SIE });
            self.fund(x, x, "person", format!("„{}“ passt nicht zu „{}“ davor", self.z(x), self.z(v)), neu);
        }
    }

    /// "Ein alter Mann sass auf der Bank und lesen."
    fn und_nennform(&mut self) {
        for u in 1..self.s.len() {
            if self.k(u) != "und" {
                continue;
            }
            let mut ab = u;
            while ab > 0 && !self.grenze(ab - 1) {
                ab -= 1;
            }
            let mut bis = u + 1;
            while !self.grenze(bis) {
                bis += 1;
            }
            if ab == u || !self.s[ab].anfang || !matches!(self.z(bis), "." | "!" | "," | "" | ";") {
                continue;
            }
            let mut verben = (ab..u).filter(|&j| self.w(j).pers != 0 && self.w(j).begl == 0 && (!self.s[j].gross() || self.s[j].anfang && self.w(j).haupt == 0) && !matches!(self.k(j), "sein" | "seine"));
            let (Some(v), None) = (verben.next(), verben.next()) else { continue };
            let w = self.w(v);
            if !self.nur_verb(v) || w.pers & SIE != 0 || w.ist(art::MOD | art::INF | art::AUX | art::IMP) || beginnt(self.k(v), MIT_NENNFORM) {
                continue;
            }
            if (ab..u).any(|j| self.k(j) == "zu" || self.w(j).ist(art::INF | art::EIZ) || NEBENSATZ.contains(&self.k(j))) {
                continue;
            }
            let x = u + 1;
            if !self.nur_verb(x) || !self.w(x).ist(art::INF) || (x + 1..bis).any(|j| self.w(j).pers != 0 || self.w(j).ist(art::INF | art::PA2) || matches!(self.k(j), "sie" | "wir")) {
                continue;
            }
            let soll = if w.pers & ER != 0 { ER } else { w.pers & 3 };
            let mut n = self.verb_zu(self.z(x), soll);
            if w.ist(art::PRT) && !w.ist(art::PRS) {
                let p = self.vergangen(self.k(x));
                if !p.is_empty() {
                    n = p;
                }
            }
            self.fund(x, x, "person", format!("„{}“ passt nicht zu „{}“ davor", self.z(x), self.z(v)), n);
        }
    }

    /// "lesen" -> "las", "warten" -> "wartete" (ich, er)
    pub fn vergangen(&self, inf: &str) -> Vec<String> {
        let Some(st) = inf.strip_suffix("en").or_else(|| inf.strip_suffix('n')) else { return vec![] };
        let gut = |n: &String| self.lex.genau(n).is_some_and(|w| w.ist(art::PRT) && w.pers & ER != 0);
        if matches!(inf, "haben" | "sein" | "werden" | "wissen") {
            return self.stark(inf).into_iter().collect();
        }
        let schwach: Vec<String> = [format!("{st}te"), format!("{st}ete")].into_iter().filter(gut).collect();
        if !schwach.is_empty() {
            return schwach;
        }
        self.stark(inf).into_iter().collect()
    }

    /// "Die Frau, der gestern kam": das Fuerwort passt nicht zum Wort davor
    fn bezug(&mut self, ab: usize, bis: usize) {
        // "Das Kind, die weinte, schlaeft"
        if ab > 1 && bis == ab + 2 && self.z(ab - 1) == "," && self.z(bis) == "," && matches!(self.k(ab), "der" | "die") && self.verb(ab + 1) && !self.familienname(ab - 2) && !self.w(ab + 1).ist(art::AUX | art::INF) && self.gruppe(0, None, false).is_some_and(|g| g.bis + 2 == ab) {
            let als = if self.k(ab) == "der" { 1 } else if self.w(ab + 1).pers & ER != 0 { 2 } else { 8 };
            if let Some(da) = self.gemeint_sein(ab - 1).filter(|da| da & als == 0) {
                let neu: Vec<String> = [(1, "der"), (2, "die"), (4, "das"), (8, "die")].iter().filter(|(b, _)| da & b != 0 && (*b == 8) == (als == 8)).map(|x| x.1.to_string()).collect();
                if !neu.is_empty() {
                    self.fund(ab, ab, "relative", format!("„{}“ passt nicht zu „{}“", self.z(ab), self.z(ab - 2)), neu);
                }
            }
            return;
        }
        if ab < 2 || self.z(ab - 1) != "," || bis < ab + 3 || !self.verb(bis - 1) || self.verb(ab + 1) {
            return;
        }
        let rel = self.k(ab);
        let als: Lage = match rel {
            "der" => 1,
            "die" => 2 | 8,
            "das" => 4,
            "dessen" => 1 | 4,
            "deren" => 2 | 8,
            _ => return,
        };
        let wessen = matches!(rel, "dessen" | "deren");
        let n = ab - 2;
        let h = self.hauptwort(n) & NOM;
        let v = self.w(bis - 1).pers;
        let v = if wessen { ER | SIE } else { v };
        if h == 0 || self.familienname(n) || !self.s[n].bekannt || v & (ER | SIE) == 0 {
            return;
        }
        // Gemeint sein koennte auch etwas weiter vorn
        let Some(moeglich) = self.gemeint_sein(ab - 1) else { return };
        let alle = als;
        let als = if v & SIE == 0 { als & 7 } else if v & ER == 0 { als & 8 } else { als };
        // das Fuerwort muss der Taeter sein: sonst ist "der" auch "wem"
        if moeglich & 15 & als != 0 || !wessen && (self.gruppe(ab, None, false).is_some() || self.anderer_taeter(ab + 1, bis, (bis - 1, bis - 1), v)) {
            return;
        }
        if wessen {
            let n2 = if rel == "dessen" { "deren" } else { "dessen" };
            self.fund(ab, ab, "relative", format!("„{rel}“ passt nicht zu „{}“", self.z(n)), vec![n2.into()]);
            return;
        }
        let h = if h & 7 == 0 && moeglich & 8 == 0 && (self.w(n - 1).begl != 0 || self.w(n - 1).eigenschaft()) { moeglich } else { h };
        let neu: Vec<String> = [(1, "der"), (2, "die"), (4, "das"), (8, "die")].iter().filter(|(b, _)| h & b != 0 && (*b == 8) == (v & ER == 0)).map(|x| x.1.to_string()).collect();
        if !neu.is_empty() {
            self.fund(ab, ab, "relative", format!("„{rel}“ passt nicht zu „{}“", self.z(n)), neu);
        } else if moeglich & alle != 0 && (moeglich & 8 == 0) != (moeglich & 7 == 0) {
            // "Die Frau, die in dem Haus wohnten": die Zahl des Verbs
            let soll = if moeglich & 8 != 0 { SIE } else { ER };
            let neu = self.verb_zu(self.z(bis - 1), soll);
            self.fund(bis - 1, bis - 1, "person", format!("„{}“ passt nicht zu „{}“", self.z(bis - 1), self.z(n)), neu);
        }
    }
}
