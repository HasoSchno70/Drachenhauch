//! Feste Wendungen und gleich klingende Woerter, die ein Blick auf die
//! Nachbarwoerter klaert: "in keinster Weise", "nichts keinen", "so das er",
//! "er viel hin", "Wem sein Schirm".
use crate::formen::*;
use crate::regeln::*;

/// Muster | Ersatz | Grund. Im Muster trennt "/" gleichwertige Woerter, "*"
/// am Ende nimmt jede Endung. Im Ersatz steht "$2" fuer das zweite Wort.
const WENDUNGEN: &[(&str, &str, &str)] = &[
    ("in keinster weise", "in keiner Weise", "Von „kein“ gibt es keine Steigerung"),
    ("meines/unseres wissens nach", "$1 $2", "„$1 $2“ genügt: „nach“ steckt schon darin"),
    ("meines erachtens nach", "$1 $2", "„$1 $2“ genügt: „nach“ steckt schon darin"),
    ("im bezug auf", "in Bezug auf", "Es heißt „in Bezug auf“"),
    ("mehr den je", "mehr denn je", "Im Vergleich steht hier „denn“"),
    ("nichts kein*", "$2", "Die doppelte Verneinung hebt sich auf"),
    ("niemals/nie nicht", "$1", "Die doppelte Verneinung hebt sich auf"),
    ("niemand nicht", "$1", "Die doppelte Verneinung hebt sich auf"),
    ("nach den essen", "nach dem Essen", "Nach „nach“ steht der Dativ (wem?)"),
    ("vor den essen", "vor dem Essen", "Nach „vor“ steht bei der Zeit der Dativ (wem?)"),
    ("der meinung das", "der Meinung, dass", "Hier beginnt ein Nebensatz mit „dass“"),
    ("seit den tag", "seit dem Tag", "Nach „seit“ steht der Dativ (wem?)"),
    ("größtmöglichst*", "größtmöglich", "„größtmöglich“ lässt sich nicht mehr steigern"),
    ("zu mindestens", "mindestens", "Es heißt „mindestens“ oder „zumindest“"),
    ("diesen/jeden eine", "$1 einen", "„$1“ und „einen“ stehen im selben Fall"),
    ("schüttelte/schüttelten/schüttelt/schüttelst/schüttle nur kopf", "$1 nur den Kopf", "Hier fehlt der Artikel"),
    ("schüttelte/schüttelten/schüttelt/schüttelst/schüttle kopf", "$1 den Kopf", "Hier fehlt der Artikel"),
    ("wie als ob", "als ob", "„als ob“ genügt"),
    ("als wie wenn", "als wenn", "„als wenn“ genügt"),
];
const TUN: &[&str] = &["du", "ich", "er", "wir", "man", "es", "sie", "ihr"];
/// Orte, die man nicht ohne Artikel nennt
const ORTE: &[&str] = &["Tisch", "Küche", "Schule", "Stadt", "Garten", "Haus", "Zimmer", "Kino", "Wald", "Stuhl", "Keller", "Auto", "Dach", "Park", "Schrank", "Wohnzimmer", "Schlafzimmer", "Büro", "Krankenhaus", "Theater", "Restaurant", "Baum", "Brücke", "Kirche", "Straßenbahn", "Bus", "Zug", "Badezimmer", "Koffer", "Tasche", "Bahnhof", "Flur", "Turm", "Dorf", "Bank", "Bett", "Zoo", "Supermarkt", "Hotel", "Museum", "Stall", "Hof", "Saal", "Laden", "Fluss", "Teich", "Hafen", "Gasthaus", "Schwimmbad", "Klassenzimmer", "Wohnung", "Höhle", "Hütte", "Scheune", "Wand", "Tür", "Fenster", "Boden", "Straße", "Decke", "Brücke", "Ufer", "Strand", "Bahnhof"];
/// Dazu gibt es einen Satz mit "dass": "Das Gefuehl, dass ..."
const DASS_DING: &[&str] = &["gefühl", "glück", "wissen", "argument", "problem", "versprechen", "zeichen", "ziel", "ergebnis", "urteil", "gerücht", "bewusstsein", "eingeständnis", "geständnis", "schlimme", "gute", "schöne", "verständnis", "risiko", "pech", "wunder", "indiz", "vertrauen", "verdienst", "missverständnis", "interesse", "verlangen", "bedürfnis", "märchen", "signal", "dogma", "axiom", "faktum", "vorurteil", "argument", "komische", "besondere", "erste", "einzige", "schlimmste", "beste", "schönste"];

impl Satz<'_> {
    pub fn wendungen(&mut self) {
        for (ab, bis) in self.teile() {
            if self.schon(ab, bis) {
                continue;
            }
            for i in ab..bis {
                if !self.schon(ab, bis) {
                    self.wendung(i, bis);
                }
                if !self.schon(ab, bis) {
                    self.einzeln(i, ab, bis);
                }
            }
            if !self.schon(ab, bis) && bis > ab {
                self.ohne_verb(ab, bis);
                self.bezugswort(ab, bis);
            }
        }
    }

    /// Die Muster der Tafel
    fn wendung(&mut self, i: usize, bis: usize) {
        for (muster, ersatz, grund) in WENDUNGEN {
            let m: Vec<&str> = muster.split(' ').collect();
            let passt = |w: &str, j: usize| w.split('/').any(|a| a.strip_suffix('*').map_or(a == self.k(j), |a| self.k(j).starts_with(a)));
            if i + m.len() > bis || !m.iter().enumerate().all(|(n, w)| passt(w, i + n)) {
                continue;
            }
            let fuellen = |t: &str| (0..m.len()).fold(t.to_string(), |t, n| t.replace(&format!("${}", n + 1), self.z(i + n)));
            let neu = fuellen(ersatz);
            let neu = if self.s[i].gross() { oben(&neu) } else { neu };
            let grund = fuellen(grund);
            self.fund(i, i + m.len() - 1, "mixup", grund, vec![neu]);
            return;
        }
    }

    fn einzeln(&mut self, i: usize, ab: usize, bis: usize) {
        let k = self.k(i);
        let gross = self.s[i].gross();
        let wie = |n: &str| if gross { oben(n) } else { n.to_string() };
        match k {
            // "Dass ist schoen", "Er lachte, dass war neu"
            "dass" if i == ab && matches!(self.k(i + 1), "ist" | "war" | "sind" | "waren" | "wird" | "wäre") && i + 2 < bis && !self.verb(bis - 1) => {
                self.fund(i, i, "mixup", "Als Fürwort steht hier „das“".into(), vec![wie("das")]);
            }
            // "Das er kommt, freut mich"
            "das" if i == ab && self.s[i].anfang && matches!(self.k(i + 1), "du" | "ich" | "er" | "wir" | "man") && i + 3 < bis && !self.verb(i + 2) && self.verb(bis - 1) && self.z(bis) == "," && self.verb(bis + 1) => {
                self.fund(i, i, "mixup", "Hier beginnt ein Nebensatz mit „dass“".into(), vec![wie("dass")]);
            }
            // "so das er", "ohne das er" -- aber "das Geld, ohne das er"
            "das" if i > ab && TUN.contains(&self.k(i + 1)) && matches!(self.k(i - 1), "so" | "ohne" | "bis" | "anstatt" | "statt" | "außer" | "als") && i + 2 < bis && self.verb(bis - 1) => {
                let gemeint = i > 2 && self.z(i - 2) == "," && self.hauptwort(i - 3) & 0x4444 != 0;
                if !gemeint && (self.k(i - 1) != "als" || (0..i).any(|j| matches!(self.k(j), "zu" | "anders"))) {
                    self.fund(i, i, "mixup", format!("Nach „{}“ steht hier „dass“", self.z(i - 1)), vec!["dass".into()]);
                }
            }
            "währe" | "währst" if bis > ab + 2 => {
                self.fund(i, i, "mixup", "„währen“ heißt „dauern“, gemeint ist „wäre“".into(), vec![wie(&k.replace('h', ""))]);
            }
            // "es sei den, er kommt"
            "den" if i > ab + 1 && self.k(i - 1) == "sei" && self.k(i - 2) == "es" && i + 1 == bis => {
                self.fund(i, i, "mixup", "Es heißt „es sei denn“".into(), vec!["denn".into()]);
            }
            // "Wem sein Schirm ist das?"
            "wem" if i == ab && matches!(self.k(i + 1), "sein" | "seine" | "ihr" | "ihre") && self.hauptwort(i + 2) != 0 && self.gebeugt_nah(i + 3) => {
                self.fund(i, i + 1, "mixup", "Wem etwas gehört, fragt „wessen“".into(), vec![wie("wessen")]);
            }
            // "Ihm Keller stand das Wasser"
            "ihm" if i == ab && self.s[i].anfang && ORTE.contains(&self.z(i + 1)) && self.hauptwort(i + 1) & 0x0500 != 0 && self.verb(i + 2) => {
                self.fund(i, i, "mixup", "Gemeint ist „im“ (in dem)".into(), vec![wie("im")]);
            }
            // "trockener war wie unten"
            "wie" if i > ab + 2 && SEIN.contains(&self.k(i - 1)) && self.w(i - 2).ist(art::KOM) && !self.s[i - 2].gross() && !matches!(self.k(i - 2), "früher" | "später" | "mehr" | "weiter" | "länger") && !(ab..i).any(|j| matches!(self.k(j), "so" | "je" | "immer" | "nicht")) && !self.verb(bis - 1) && i + 1 < bis => {
                self.fund(i, i, "mixup", "Nach der Steigerung („größer“, „mehr“) steht „als“".into(), vec!["als".into()]);
            }
            // "Nach dem wir den ganzen Tag unterwegs waren"
            "nach" if i == ab && self.s[i].anfang && self.k(i + 1) == "dem" && (self.taeter(i + 2) || matches!(self.k(i + 2), "es" | "sie")) && self.gebeugt(bis - 1) && self.z(bis) == "," => {
                self.fund(i, i + 1, "mixup", "Als Bindewort schreibt man „nachdem“ zusammen".into(), vec![wie("nachdem")]);
            }
            // ", viel ihm erst zu Hause auf"
            "viel" if i == ab && matches!(self.k(i + 1), "ihm" | "mir" | "uns" | "dir" | "ihnen" | "ihr") && matches!(self.k(bis - 1), "auf" | "ein" | "schwer" | "leicht" | "um" | "herunter" | "hin") => {
                self.fund(i, i, "mixup", "Als Verb schreibt man „fiel“".into(), vec![wie("fiel")]);
            }
            // "wies daraufhin, dass"
            "daraufhin" if i + 1 == bis && i > ab && self.z(bis) == "," && self.k(bis + 1) == "dass" && (ab..i).any(|j| ["wies", "weis", "hinw", "gewies", "deut"].iter().any(|x| self.k(j).starts_with(x))) => {
                self.fund(i, i, "mixup", "Auseinander: „darauf hin“ („daraufhin“ heißt „danach“)".into(), vec!["darauf hin".into()]);
            }
            "dar" if SEIN.contains(&self.k(i + 1)) && i + 1 < bis || i + 1 == bis && (ab..i).any(|j| SEIN.contains(&self.k(j))) => {
                self.fund(i, i, "mixup", "„dar“ gibt es nur als Vorsilbe, gemeint ist „da“".into(), vec!["da".into()]);
            }
            // "Wen es morgen regnet"
            "wen" if i == ab && self.k(i + 1) == "es" && i + 2 < bis && matches!(self.k(bis - 1), "regnet" | "schneit" | "klappt" | "geht" | "ist" | "wird" | "dunkelt" | "stimmt" | "passt" | "brennt" | "gibt") => {
                self.fund(i, i, "mixup", "Als Bedingung steht hier „wenn“".into(), vec![wie("wenn")]);
            }
            // "viel schwerer, wie ich gedacht hatte"
            "wie" if i == ab && i > 1 && self.z(i - 1) == "," && self.w(i - 2).ist(art::KOM) && !self.s[i - 2].gross() && TUN.contains(&self.k(i + 1)) && (i + 2..bis).any(|j| ["dacht", "gedacht", "denk", "erwart", "glaub", "geglaub", "fürcht", "befürcht", "hoff", "gehoff", "vermut", "angenommen", "annahm", "meint"].iter().any(|x| self.k(j).starts_with(x))) => {
                self.fund(i, i, "mixup", "Nach der Steigerung („größer“, „mehr“) steht „als“".into(), vec!["als".into()]);
            }
            // "den im Haus war ihnen langweilig": das Verb steht vorn, nicht am Ende
            "den" if i == ab && i > 2 && self.z(i - 1) == "," && self.hauptwort(i - 2) == 0 && !self.s[i - 2].gross() && !self.verb(bis - 1) && self.verhaeltnis(i + 1).is_some_and(|e| e + 1 < bis && self.verb(e + 1)) => {
                self.fund(i, i, "mixup", "Als Begründung steht hier „denn“".into(), vec!["denn".into()]);
            }
            // "Er sah in lange an"
            "in" if i > ab && matches!(self.k(i + 1), "lange" | "nicht" | "noch" | "nie" | "immer" | "gern" | "gerne" | "oft" | "wieder" | "auch" | "schon" | "kaum" | "sofort" | "an" | "manchmal" | "trotzdem" | "dann") && !self.s.get(i + 2).is_some_and(|x| x.wort && (x.gross() || x.w.eigenschaft())) && (ab..i).any(|j| self.verb(j)) => {
                self.fund(i, i, "mixup", "Gemeint ist das Fürwort „ihn“".into(), vec!["ihn".into()]);
            }
            // "Dem Nachbarn sein Hund bellt"
            "sein" | "seine" | "ihr" | "ihre" if i == ab + 2 && self.s[ab].anfang && self.verb(i + 2) && i + 2 < bis => {
                let g = self.gruppe(ab, None, false).filter(|g| g.bis + 1 == i && g.lage & DAT != 0 && g.lage & (NOM | AKK) == 0);
                let h = self.gruppe(i, None, false).filter(|h| h.lage & NOM != 0 && h.bis == i + 1);
                if g.is_some() && h.is_some() && (SEIN.contains(&self.k(i + 2)) || self.w(i + 2).ist(art::AUX)) {
                    let neu = self.gruppe_richtig(ab, ab, ab + 1, GEN).into_iter().next();
                    let (h, t) = (h.unwrap(), self.z(i + 1));
                    let a = if h.lage & NOM & 0b1010 != 0 { "Die" } else if h.lage & NOM & 1 != 0 { "Der" } else { "Das" };
                    let neu = neu.map(|n| format!("{a} {t} {}", unten(&n))).into_iter().collect();
                    self.fund(ab, i + 1, "mixup", "Wem etwas gehört, sagt der Genitiv („des Nachbarn“)".into(), neu);
                }
            }
            // "doppelt so gross als"
            "als" if i > ab + 1 && self.k(i - 2) == "so" && self.w(i - 1).ist(art::PRD | art::ADV) && !matches!(self.k(i + 1), "möglich" | "wenn" | "ob" | "nur" | "irgend") && i + 1 < bis && (i > ab + 2 && matches!(self.k(i - 3), "doppelt" | "halb" | "dreimal" | "zweimal" | "fast" | "nicht" | "genau" | "nie" | "ebenso" | "viermal" | "zehnmal")) && !matches!(self.k(i - 1), "sehr" | "viel") => {
                self.fund(i, i, "mixup", format!("Nach „so {}“ steht „wie“", self.z(i - 1)), vec!["wie".into()]);
            }
            // "groesser als wie", "anders als wie"
            "wie" if i > ab + 1 && self.k(i - 1) == "als" && (self.w(i - 2).ist(art::KOM) || self.k(i - 2) == "anders") => {
                self.fund(i - 1, i, "mixup", "„als“ genügt".into(), vec!["als".into()]);
            }
            // "Entweder du gehst und ich"
            "entweder" => {
                let rest = i + 1..self.s.len();
                if !rest.clone().any(|j| self.k(j) == "oder") {
                    let unds: Vec<usize> = rest.filter(|&j| self.k(j) == "und").collect();
                    if let [u] = unds[..] {
                        self.fund(u, u, "mixup", "Zu „entweder“ gehört „oder“".into(), vec!["oder".into()]);
                    }
                }
            }
            "sowohl" => {
                let rest = i + 1..self.s.len();
                if !rest.clone().any(|j| matches!(self.k(j), "als" | "wie")) {
                    if let Some(u) = rest.clone().find(|&j| matches!(self.k(j), "und" | "oder")) {
                        let b = if self.k(u + 1) == "auch" { u + 1 } else { u };
                        self.fund(u, b, "mixup", "Zu „sowohl“ gehört „als auch“".into(), vec!["als auch".into()]);
                    }
                }
            }
            // "Alle andere Gaeste", "Keine andere Leute"
            "andere" if i > ab && matches!(self.k(i - 1), "alle" | "keine" | "beide" | "diese" | "jene" | "die" | "meine" | "seine" | "ihre" | "unsere" | "deine") && self.hauptwort(i + 1) & NOM & PLU != 0 && self.hauptwort(i + 1) & 0x00f0 & !PLU == 0 && i + 1 < bis => {
                self.fund(i, i, "agreement", format!("Nach „{}“ steht in der Mehrzahl „anderen“", self.z(i - 1)), vec!["anderen".into()]);
            }
            // "Ich habe nicht Hunger"
            "nicht" if matches!(self.z(i + 1), "Hunger" | "Durst" | "Zeit" | "Geld" | "Lust" | "Angst" | "Ahnung" | "Glück" | "Mut" | "Kraft" | "Interesse" | "Fieber" | "Platz") && i + 2 == bis && (ab..i).any(|j| self.k(j).starts_with("hab") || self.k(j).starts_with("hat") || self.k(j) == "hast") => {
                let n = self.z(i + 1);
                let kein = if self.hauptwort(i + 1) & 0x0020 != 0 { "keine" } else if self.hauptwort(i + 1) & 0x0010 != 0 { "keinen" } else { "kein" };
                self.fund(i, i + 1, "mixup", format!("Vor „{n}“ steht „{kein}“"), vec![format!("{kein} {n}")]);
            }
            // "Er ging frueh zu Hause", "Ich bin nach Hause"
            "hause" if i + 1 == bis && i > ab + 1 => {
                let verben: Vec<usize> = (ab..i).filter(|&j| self.klein(j) && (self.verb(j) || self.w(j).ist(art::PA2 | art::INF) && self.w(j).begl == 0)).collect();
                let [v] = verben[..] else { return };
                let geht = ["geh", "ging", "fahr", "fuhr", "fähr", "lief", "lauf", "renn", "rannte"].iter().any(|x| self.k(v).starts_with(x));
                if self.k(i - 1) == "zu" && geht && !(ab..i).any(|j| matches!(self.k(j), "es" | "bei" | "von" | "gut" | "schlecht" | "los" | "drunter")) {
                    self.fund(i - 1, i, "mixup", "Wohin? Es heißt „nach Hause“".into(), vec!["nach Hause".into()]);
                } else if self.k(i - 1) == "nach" && matches!(self.k(v), "bleibe" | "bleibt" | "blieb" | "blieben" | "bleiben") {
                    self.fund(i - 1, i, "mixup", "Wo? Es heißt „zu Hause“".into(), vec!["zu Hause".into()]);
                }
            }
            // "Ich habe in gesehen", "Er hat im geholfen"
            "in" | "im" if i + 2 == bis && i > ab && self.w(i + 1).ist(art::PA2) && !self.s[i + 1].gross() && !self.w(i + 1).eigenschaft() && (ab..i).any(|j| self.w(j).ist(art::AUX) && self.w(j).pers != 0) => {
                let n = if k == "in" { "ihn" } else { "ihm" };
                self.fund(i, i, "mixup", format!("Gemeint ist das Fürwort „{n}“"), vec![n.into()]);
            }
            // "Sie sitzt in Kueche"
            "in" | "auf" | "unter" | "hinter" | "neben" | "aus" | "an" if ORTE.contains(&self.z(i + 1)) && i + 1 < bis && (i > ab || self.s[i].anfang && self.verb(i + 2)) && !(matches!(k, "an" | "aus") && matches!(self.z(i + 1), "Haus" | "Schule" | "Tisch" | "Stadt")) && (self.grenze(i + 2) && !matches!(self.k(i + 2), "und" | "oder") || self.klein(i + 2) && self.w(i + 2).begl == 0 && verhaelt(self.k(i + 2)) == 0) && ((ab..i).any(|j| self.verb(j)) || i == ab) && !self.s[i + 2..bis].iter().any(|x| x.klein == "von" || x.klein == "an") => {
                let h = self.hauptwort(i + 1) & !PLU & verhaelt(k);
                let p = self.z(i);
                let neu = [(0x0500, "dem"), (0x0200, "der"), (0x0010, "den"), (0x0020, "die"), (0x0040, "das")].iter().filter(|(b, _)| h & b != 0).map(|(_, a)| format!("{} {}", match (p, *a) { ("in", "dem") => "im".into(), ("in", "das") => "ins".into(), _ => format!("{p} {a}") }, self.z(i + 1))).collect();
                self.fund(i, i + 1, "agreement", format!("Vor „{}“ fehlt der Artikel", self.z(i + 1)), neu);
            }
            // "etwas schoenes"
            "etwas" | "nichts" | "viel" | "wenig" if self.k(i + 1).ends_with("es") && !self.s.get(i + 1).is_none_or(|x| x.gross()) && self.grenze(i + 2) && self.w(i + 1).eigenschaft() && self.w(i + 1).begl == 0 && !self.k(i + 1).starts_with("ander") && !matches!(self.k(i + 2), "und" | "oder") => {
                self.fund(i + 1, i + 1, "mixup", format!("Nach „{}“ ist das ein Hauptwort und wird großgeschrieben", self.z(i)), vec![oben(self.z(i + 1))]);
            }
            _ => {
                // "der einzigste"
                if k.starts_with("einzigst") && !gross {
                    self.fund(i, i, "mixup", "„einzig“ lässt sich nicht steigern".into(), vec![format!("einzig{}", &k[8..])]);
                }
                // "die Bilder meiner Grossmutters": der Artikel sagt den zweiten Fall schon
                if gross && i > ab && k.ends_with('s') && self.w(i).haupt == 0 && matches!(self.k(i - 1), "meiner" | "deiner" | "seiner" | "ihrer" | "unserer" | "eurer" | "einer") {
                    let n = &self.z(i)[..self.z(i).len() - 1];
                    if self.lex.genau(n).is_some_and(|w| w.haupt & GEN & 0x2000 != 0 && w.haupt & 0x5555 == 0) {
                        let neu = vec![n.to_string()];
                        self.fund(i, i, "agreement", format!("Nach „{}“ bekommt „{n}“ keine Endung", self.z(i - 1)), neu);
                    }
                }
            }
        }
    }

    fn gebeugt_nah(&self, i: usize) -> bool {
        self.verb(i) || self.verb(i + 1)
    }

    /// Ein Satz ohne Verb, aber mit einem Wort, das fast so klingt:
    /// "Er viel vom Baum", "Es wahr kalt"
    fn ohne_verb(&mut self, ab: usize, bis: usize) {
        if bis < ab + 3 || !self.s[ab].anfang || (ab..bis).any(|j| self.w(j).pers != 0 && (!self.s[j].gross() || j == ab) && !matches!(self.k(j), "sein" | "seine") || self.w(j).ist(art::PA2 | art::INF) && !self.s[j].gross()) || !matches!(self.z(bis), "." | "!" | "," | "und") {
            return;
        }
        if !matches!(self.k(ab), "er" | "sie" | "es" | "ich" | "das") && self.gruppe(ab, None, false).is_none_or(|g| g.lage & NOM == 0) {
            return;
        }
        let Some(i) = (ab + 1..bis - 1).find(|&j| matches!(self.k(j), "viel" | "wahr" | "lies" | "hielt")) else { return };
        let n = match self.k(i) {
            "viel" if verhaelt(self.k(i + 1)) != 0 || verschmolzen(self.k(i + 1)) != 0 => "fiel",
            "wahr" => "war",
            _ => return,
        };
        self.fund(i, i, "mixup", format!("Als Verb schreibt man „{n}“"), vec![n.into()]);
    }

    /// "Das Auto, dass vor der Tuer stand, ...", "Das ist das Haus, indem wir
    /// wohnten", "der Mann, wo dort steht", "das schoenste, was"
    fn bezugswort(&mut self, ab: usize, bis: usize) {
        if ab < 2 || self.z(ab - 1) != "," || bis < ab + 2 {
            return;
        }
        let n = ab - 2;
        let k = self.k(ab);
        // "das schoenste, was ich je sah"
        if k == "was" && self.k(n).ends_with("ste") && !self.s[n].gross() && n > 0 && self.k(n - 1) == "das" && self.w(n).eigenschaft() && n == 3 && SEIN.contains(&self.k(1)) && matches!(self.k(0), "das" | "es") {
            let neu = vec![oben(self.z(n))];
            self.fund(n, n, "mixup", "Nach „das“ ist das hier ein Hauptwort und wird großgeschrieben".into(), neu);
            return;
        }
        let Some(g) = (0..=n).rev().take(6).find_map(|a| self.gruppe(a, None, false).filter(|g| g.bis == n)) else { return };
        let art = crate::teilsatz::arten(g.lage);
        if art == 0 || !self.verb(bis - 1) {
            return;
        }
        // nur "Das Auto" steht davor: der Hauptsatz kommt noch
        let offen = g.ab == 0 && self.z(bis) == ",";
        let ist = g.ab > 0 && SEIN.contains(&self.k(g.ab - 1)) && g.ab <= 3;
        let mut neu = None;
        match k {
            "dass" if offen && art & !4 == 0 && !DASS_DING.contains(&self.k(n)) => neu = Some("das"),
            "was" if offen && art & !4 == 0 && !self.lex.genau(self.k(n)).is_some_and(|w| w.eigenschaft()) && !DASS_DING.contains(&self.k(n)) => neu = Some("das"),
            "indem" if (offen || ist) && art & !5 == 0 => neu = Some("in dem"),
            "wo" if crate::valenz::MENSCHEN.contains(&self.k(n)) && (offen || ist) => {
                let wer = (ab + 1..bis).any(|j| matches!(self.k(j), "ich" | "du" | "er" | "wir" | "man" | "sie"));
                neu = Some(match (art, wer) { (1, false) => "der", (1, true) => "den", (4, _) => "das", _ => "die" });
            }
            _ => {}
        }
        if let Some(n) = neu {
            let grund = if k == "indem" { "Auf das Wort davor bezieht sich „in dem“".to_string() } else { format!("Zu „{}“ gehört „{n}“", self.wortlaut(g.ab, g.bis)) };
            self.fund(ab, ab, if k == "wo" { "relative" } else { "mixup" }, grund, vec![n.into()]);
        }
    }
}
