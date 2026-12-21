//! Der Bau des Satzes: wo das Verb steht, welche Zeit zu welcher passt, ob
//! ein "zu" fehlt, und der Fall der Fuerwoerter.
use crate::formen::*;
use crate::regeln::*;

/// Steht eins davon vorn, folgt das Verb: "Gestern habe ich"
const VORN: &[&str] = &["gestern", "heute", "morgen", "dann", "jetzt", "plötzlich", "dort", "hier", "danach", "später", "manchmal", "oft", "damals", "deshalb", "deswegen", "darum", "trotzdem", "endlich", "schließlich", "zuerst", "vorgestern", "inzwischen", "bald", "leider", "natürlich", "nun", "daher", "dennoch", "abends", "morgens", "nachts"];
/// Danach folgt eine Nennform mit "zu"
const MIT_ZU: &[&str] = &["lust", "zeit", "angst", "mut", "versuch", "wunsch", "absicht", "gelegenheit", "möglichkeit", "plan", "idee", "recht", "kraft", "versucht", "versuchte", "versuchten", "versuche", "beschloss", "beschlossen", "begann", "begannen", "beginnt", "hoffte", "hofft", "bat", "vergaß", "vergessen", "wagte", "weigerte", "entschied", "entschieden", "vor", "anfing", "fing", "schaffte", "geschafft", "gelang", "gelungen"];
const BEFINDEN: &[&str] = &["kalt", "warm", "heiß", "schlecht", "übel", "langweilig", "schwindlig", "schwindelig", "egal", "klar", "bang", "recht", "peinlich", "unheimlich", "unwohl", "wichtig"];
/// Wen? -- mit "wem" gibt es diese Mittelwoerter nicht
const WEN_PA2: &[&str] = &["gefragt", "gesehen", "getroffen", "besucht", "geliebt", "gekannt", "erkannt", "verlassen", "angerufen", "umarmt", "geküsst", "vermisst", "gehasst", "gesucht", "eingeladen", "geweckt", "beobachtet", "begrüßt"];
/// Wen was? -- hier sind zwei vierte Faelle richtig, oder eine Nennform haengt daran
const WEN_WAS: &[&str] = &["schelt", "schilt", "schalt", "gescholten", "tauf", "getauft", "titulier", "lehr", "gelehr", "kost", "gekost", "frag", "gefrag", "nenn", "nannt", "genannt", "heiß", "hieß", "schimpf", "ließ", "lass", "läss", "hör", "gehör", "sah", "seh", "sieh", "gesehen", "spür", "fühl", "führ", "geführ", "trag", "trug", "träg", "getragen", "begleit", "bring", "brach", "zwing", "zwang", "geht", "ging", "jag", "gejag", "schick", "zerr", "zieh", "zog", "gezogen", "schieb", "schob", "stieß", "stoß"];

/// Wem - wen
fn wem(k: &str) -> Option<&'static str> {
    Some(match k {
        "mich" => "mir",
        "dich" => "dir",
        "ihn" => "ihm",
        _ => return None,
    })
}
fn wen(k: &str) -> Option<&'static str> {
    Some(match k {
        "mir" => "mich",
        "dir" => "dich",
        "ihm" => "ihn",
        "ihr" | "ihnen" => "sie",
        _ => return None,
    })
}

impl Satz<'_> {
    pub fn satzbau(&mut self) {
        let mut ab = 0;
        while ab < self.s.len() {
            let mut bis = ab;
            while !self.grenze(bis) {
                bis += 1;
            }
            if bis > ab + 1 {
                let davor = self.funde.len();
                self.verb_zu_spaet(ab, bis);
                self.zu_fehlt(ab, bis);
                self.fuerwort_fall(ab, bis);
                self.zeitfolge(ab, bis);
                self.am_ende(ab, bis);
                self.funde.truncate(davor + 1);
            }
            ab = bis + 1;
        }
    }

    /// Woerter `a` und `b` (nebeneinander) vertauscht
    fn getauscht(&self, a: usize, b: usize) -> Vec<String> {
        let t = |i: usize, gross: bool| if gross { oben(self.z(i)) } else if self.s[i].anfang { unten(self.z(i)) } else { self.z(i).to_string() };
        vec![format!("{} {}", t(b, self.s[a].gross() && self.s[a].anfang), t(a, false))]
    }

    /// Ein Fuerwort im ersten Fall, klein oder am Satzanfang
    fn wer(&self, i: usize) -> bool {
        matches!(self.k(i), "ich" | "du" | "er" | "wir" | "man") && !self.s[i].gross()
    }

    /// "Gestern ich habe", "Obwohl es regnete, wir gingen", "Ich weiß nicht,
    /// wo ist der Schlüssel", "Ich habe gekauft ein Fahrrad"
    fn verb_zu_spaet(&mut self, ab: usize, bis: usize) {
        let v = ab + 2;
        // "Gestern ich habe ..."
        let folge = ab > 1 && self.z(ab - 1) == "," && matches!(self.k(ab), "deshalb" | "deswegen" | "darum" | "trotzdem" | "daher" | "dennoch");
        let sie = |j: usize| self.k(j) == "sie" && !self.s[j].gross() && self.w(j + 1).pers & 36 != 0;
        if (self.s[ab].anfang || folge) && VORN.contains(&self.k(ab)) && (self.wer(ab + 1) || sie(ab + 1)) && v < bis && self.verb(v) {
            let neu = self.getauscht(ab + 1, v);
            self.fund(ab + 1, v, "word_order", format!("Nach „{}“ steht zuerst das Verb", self.z(ab)), neu);
            return;
        }
        // der Hauptsatz nach einem Nebensatz vorn
        if ab > 2 && self.z(ab - 1) == "," && (self.wer(ab) || sie(ab)) && self.verb(ab + 1) && ab + 1 < bis {
            let erst = if matches!(self.k(0), "nur" | "auch" | "erst" | "gerade") { 1 } else { 0 };
            let b = self.k(erst);
            let passt = matches!(b, "obwohl" | "weil" | "nachdem" | "während" | "bevor" | "sobald" | "da" | "als") || b == "wenn" && (erst == 1 || matches!(self.k(ab + 1), "kannst" | "kann" | "musst" | "muss" | "sollst" | "darfst" | "würde" | "würden" | "wäre" | "wären" | "hätte" | "hätten" | "könnte" | "könnten"));
            let eins = (erst..ab - 1).all(|j| self.s[j].wort);
            if passt && eins && self.s[0].anfang && (self.w(ab - 2).pers != 0 || !self.s[ab - 2].bekannt && self.k(ab - 2).ends_with("te") | self.k(ab - 2).ends_with("ten")) {
                let neu = self.getauscht(ab, ab + 1);
                self.fund(ab, ab + 1, "word_order", "Nach einem Nebensatz steht zuerst das Verb".into(), neu);
                return;
            }
        }
        // "weil ich habe eine Erkältung"
        if (matches!(self.k(ab), "weil" | "dass" | "obwohl" | "wenn" | "ob" | "nachdem" | "bevor") || self.s[ab].anfang && self.z(bis) == "," && matches!(self.k(ab), "als" | "da" | "während")) && self.wer(ab + 1) && v < bis && self.verb(v) && !matches!(self.k(v + 1), "wie" | "als") {
            if let Some(g) = self.gruppe(v + 1, None, false).filter(|g| g.bis + 1 == bis && g.lage & (NOM | AKK) != 0) {
                let neu = format!("{} {}", self.wortlaut(v + 1, g.bis), self.z(v));
                self.fund(v, g.bis, "word_order", format!("Nach „{}“ steht das Verb am Ende", self.z(ab)), vec![neu]);
                return;
            }
        }
        // die Frage im Nebensatz: das Verb gehoert ans Ende
        if ab > 1 && self.z(ab - 1) == "," && matches!(self.k(ab), "wo" | "warum" | "wann" | "wie" | "wohin" | "woher" | "weshalb") && self.verb(ab + 1) && self.z(bis) == "." {
            let sagt = (0..ab - 1).any(|j| matches!(self.k(j), "weiß" | "wusste" | "weißt" | "wissen" | "wussten" | "frage" | "fragte" | "fragten" | "verstehe" | "verstand"));
            if let Some(g) = self.gruppe(ab + 2, None, false).filter(|g| sagt && g.bis + 1 == bis && g.lage & NOM != 0) {
                let neu = format!("{} {}", self.wortlaut(ab + 2, g.bis), self.z(ab + 1));
                self.fund(ab + 1, g.bis, "word_order", "Im Nebensatz steht das Verb am Ende".into(), vec![neu]);
                return;
            }
        }
        // "Ich habe gestern gekauft ein neues Fahrrad"
        for p in ab + 2..bis {
            if self.w(p).ist(art::PA2) && !self.s[p].gross() && self.k(p + 1).starts_with("ein") && (ab..p).any(|j| self.w(j).ist(art::AUX) && self.k(j).starts_with("ha")) {
                if let Some(g) = self.gruppe(p + 1, None, false).filter(|g| g.bis + 1 == bis && g.lage & AKK != 0) {
                    let neu = format!("{} {}", self.wortlaut(p + 1, g.bis), self.z(p));
                    self.fund(p, g.bis, "word_order", format!("„{}“ steht am Ende", self.z(p)), vec![neu]);
                    return;
                }
            }
        }
    }

    /// "keine Lust, mit uns gehen", "um Brot kaufen", "Er scheint müde sein"
    fn zu_fehlt(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        let w = self.w(e);
        let nennform = !self.s[e].gross() && (w.ist(art::INF) && !w.eigenschaft() && !w.ist(art::PA2) || self.z(e) == "sein");
        if !nennform || (ab..bis).any(|j| self.k(j) == "zu" || self.w(j).ist(art::EIZ)) {
            return;
        }
        let melden = |x: &mut Self| {
            let neu = vec![x.mit_zu(x.k(e)).unwrap_or(format!("zu {}", x.z(e)))];
            x.fund(e, e, "verb_form", "Vor der Nennform fehlt „zu“".into(), neu);
        };
        // gibt es hier ein gebeugtes Verb oder jemanden, der es tut?
        let jemand = (ab..e).any(|j| self.w(j).pers != 0 && self.w(j).begl == 0 && !self.w(j).eigenschaft() && !self.s[j].gross() && self.k(j) != "sein" || self.w(j).ist(art::PER) && !matches!(self.k(j), "der" | "die" | "das" | "den" | "dem" | "des" | "denen" | "uns" | "mir" | "dir" | "ihm" | "ihnen" | "mich" | "dich" | "ihn" | "euch") || self.w(j).ist(art::INF) && !self.s[j].gross());
        if self.s[ab].anfang && matches!(self.k(ab), "um" | "statt" | "anstatt" | "ohne") && self.z(bis) == "," && !jemand && self.nur_verb(bis + 1) {
            melden(self);
            return;
        }
        if ab > 1 && self.z(ab - 1) == "," && !jemand {
            let lose = self.w(ab).ist(art::ADV | art::PRD) && bis > ab + 1 && !NEBENSATZ.contains(&self.k(ab)) && !(ab..e).any(|j| matches!(self.k(j), "alle" | "jeder" | "niemand" | "jemand")) || self.gruppe(ab, None, false).is_some_and(|g| g.bis < e && g.lage & AKK != 0 && g.lage & !(AKK | NOM) == 0);
            if matches!(self.k(ab), "um" | "ohne" | "anstatt" | "statt") || MIT_ZU.contains(&self.k(ab - 2)) && (self.verhaeltnis(ab).is_some() && !BINDET.contains(&self.k(ab)) || lose) {
                melden(self);
                return;
            }
        }
        if let Some(m) = (ab..e).find(|&j| matches!(self.k(j), "scheint" | "schien" | "schienen" | "scheinen" | "scheine")) {
            if !(ab..e).any(|j| j != m && (self.w(j).ist(art::INF) && !self.s[j].gross() || self.w(j).ist(art::MOD))) && m + 1 < e {
                melden(self);
            }
        }
    }

    /// "Mich ist kalt", "Wen hast du das Geld gegeben", "Niemand hat ihr
    /// gesehen", "Ich muss mich die Haare waschen", "Er gehört ich"
    fn fuerwort_fall(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        let klein_verb = |x: &Self, j: usize| !x.s[j].gross() || x.s[j].anfang;
        let hat = |x: &Self, l: &[&str]| (ab..bis).any(|j| klein_verb(x, j) && (x.w(j).pers != 0 || x.w(j).ist(art::PA2 | art::INF)) && l.iter().any(|v| x.k(j).starts_with(v)));
        for i in ab..bis {
            if self.s[i].gross() && !self.s[i].anfang {
                continue;
            }
            let k = self.k(i);
            let schreib = |n: &str| if self.s[i].gross() { oben(n) } else { n.to_string() };
            let nach_verhaeltnis = i > 0 && (verhaelt(self.k(i - 1)) != 0 || self.w(i - 1).ist(art::PRP));
            if let Some(n) = wem(k).filter(|_| !nach_verhaeltnis) {
                // "Mich ist kalt"
                let sein = matches!(self.k(i + 1), "ist" | "war" | "wird" | "wurde") || i > ab && matches!(self.k(i - 1), "ist" | "war" | "wird" | "wurde");
                if sein && BEFINDEN.contains(&self.k(e)) && !(ab..bis).any(|j| matches!(self.k(j), "für" | "er" | "sie")) {
                    let neu = vec![schreib(n)];
                    self.fund(i, i, "object", "Hier steht der Dativ (wem?)".into(), neu);
                    return;
                }
                // "Ich muss mich die Haare waschen"
                let wer = (ab..bis).any(|j| j != i && matches!(self.k(j), "ich" | "du" | "er" | "wir" | "man"));
                let richtung = (i + 1..bis).any(|j| ["hin", "her", "entlang", "hoch", "runter", "rauf", "lang"].iter().any(|r| self.k(j).starts_with(r)));
                if wer && !richtung && !hat(self, WEN_WAS) && !(ab..bis).any(|j| matches!(self.k(j), "als" | "wie" | "zu" | "nicht")) {
                    let mut j = i + 1;
                    while j < bis && self.gruppe(j, None, false).is_none() && self.verhaeltnis(j).is_none() {
                        j += 1;
                    }
                    if let Some(g) = self.gruppe(j, None, false).filter(|g| g.bis < bis && g.lage & AKK != 0 && g.lage & (DAT | GEN) == 0 && !self.zeitwort(g.bis) && (self.k(j) != "das" || matches!(self.k(e), "reichen" | "geben" | "bringen" | "zeigen" | "leihen" | "schicken" | "erklären" | "holen" | "verraten" | "erzählen" | "kaufen" | "gegeben" | "gebracht" | "gezeigt" | "geliehen" | "geschickt" | "erklärt" | "erzählt")) && !self.fremd(g)) {
                        // ein Verb muss folgen oder davor stehen, sonst ist der Satz unvollstaendig
                        if g.bis + 1 == bis || self.w(e).ist(art::INF | art::PA2) || self.w(e).pers != 0 {
                            let neu = vec![schreib(n)];
                            self.fund(i, i, "object", format!("Neben „{}“ steht hier der Dativ (wem?)", self.wortlaut(g.ab, g.bis)), neu);
                            return;
                        }
                    }
                }
            }
            // "Wen hast du das Geld gegeben?"
            if k == "wen" && i == ab && WEM_WAS_PA2.contains(&self.k(e)) && (ab + 1..bis).any(|j| self.gruppe(j, None, false).is_some_and(|g| g.lage & AKK != 0 && g.lage & DAT == 0)) {
                let neu = vec![schreib("wem")];
                self.fund(i, i, "object", format!("„{}“ verlangt hier den Dativ (wem?)", self.z(e)), neu);
                return;
            }
            // "Niemand hat ihr gesehen"
            if let Some(n) = wen(k).filter(|_| !nach_verhaeltnis && i < e) {
                let allein = self.gruppe(i, None, false).is_none() && !(ab..bis).any(|j| matches!(self.k(j), "es" | "das" | "was" | "nichts" | "alles" | "etwas" | "viel" | "wieder" | "zu" | "dabei" | "wie" | "nie" | "ähnlich"));
                let andere = (ab..bis).any(|j| j != i && self.gruppe(j, None, false).is_some_and(|g| g.lage & AKK != 0 && g.lage & NOM == 0 && !self.zeitwort(g.bis)));
                let hilfs = (ab..i).any(|j| self.w(j).ist(art::AUX) && self.k(j).starts_with("ha"));
                if allein && !andere && hilfs && WEN_PA2.contains(&self.k(e)) && !(i + 1..e).any(|j| self.hauptwort(j) != 0 && !nach(self, j)) {
                    let neu = vec![schreib(n)];
                    self.fund(i, i, "object", format!("„{}“ verlangt den Akkusativ (wen?)", self.z(e)), neu);
                    return;
                }
            }
            // "Er gehört ich"
            if i > ab + 1 && i == e && matches!(k, "ich" | "er" | "du") && self.k(i - 1).starts_with("gehör") && self.wer_davor(i - 2) {
                let n = match k {
                    "ich" => "mir",
                    "er" => "ihm",
                    _ => "dir",
                };
                self.fund(i, i, "object", format!("„{}“ verlangt den Dativ (wem?)", self.z(i - 1)), vec![n.into()]);
                return;
            }
        }
    }

    fn wer_davor(&self, i: usize) -> bool {
        matches!(self.k(i), "er" | "sie" | "es" | "das" | "dies" | "alles") || self.hauptwort(i) != 0
    }

    /// "der den Berg bestiegt hat", "wurde entworfen worden", "waren sehr zufriedene"
    fn am_ende(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        if e < ab + 2 || self.s[e].gross() {
            return;
        }
        let k = self.k(e);
        let d = self.w(e - 1);
        if matches!(k, "hat" | "habe" | "haben" | "hatte" | "hatten" | "hast" | "hätte" | "hätten") && self.nur_verb(e - 1) && !self.s[e - 1].gross() && !d.ist(art::INF | art::PA2 | art::EIZ) {
            let neu = self.verb_als(self.k(e - 1), art::PA2);
            if !neu.is_empty() {
                self.fund(e - 1, e - 1, "verb_form", format!("Vor „{k}“ steht hier das Mittelwort („gemacht“)"), neu);
            }
        } else if k == "worden" && d.ist(art::PA2) && (ab..e).any(|j| matches!(self.k(j), "wurde" | "wurden")) && !(ab..e).any(|j| SEIN.contains(&self.k(j))) {
            let neu = vec![self.z(e - 1).to_string()];
            self.fund(e - 1, e, "verb_form", "„wurde“ und „worden“ schließen sich aus".into(), neu);
        } else if self.k(e - 1) == "sehr" && self.z(bis) == "." && SEIN.contains(&self.k(e - 2)) {
            let w = self.w(e);
            let kurz = k.strip_suffix('e').filter(|n| self.lex.genau(n).is_some_and(|x| x.ist(art::PRD)));
            if let Some(n) = kurz.filter(|_| w.eigenschaft() && !w.ist(art::PRD) && (ab..e - 2).any(|j| self.hauptwort(j) != 0)) {
                let neu = vec![n.to_string()];
                self.fund(e, e, "agreement", format!("Nach „{}“ steht die Grundform", self.z(e - 2)), neu);
            }
        }
    }

    /// "Nachdem sie gelesen hat, weinte sie", "Wenn ich das gewusst habe, wäre"
    fn zeitfolge(&mut self, ab: usize, bis: usize) {
        if bis < ab + 4 || !self.s[ab].anfang || self.z(bis) != "," {
            return;
        }
        let e = bis - 1;
        let hilfs = self.k(e);
        let w = self.w(bis + 1);
        // "Nachdem er gegessen hatte, geht er"
        if self.k(ab) == "nachdem" && self.w(e - 1).ist(art::PA2) && matches!(hilfs, "hatte" | "hatten" | "war" | "waren") && w.ist(art::PRS) && !w.ist(art::PRT) && self.verb(bis + 1) && (self.wer(bis + 2) || self.k(bis + 2) == "sie") {
            let mut neu: Vec<String> = self.verb_als(self.k(bis + 1), art::INF).iter().filter_map(|i| self.vergangen(i).pop()).take(1).collect();
            if w.pers & 4 == 0 {
                neu.clear();
            }
            self.fund(bis + 1, bis + 1, "tense", format!("Nach „{hilfs}“ geht es in der Vergangenheit weiter"), neu);
            return;
        }
        if !self.w(e - 1).ist(art::PA2) || !matches!(hilfs, "habe" | "hast" | "hat" | "haben" | "habt" | "bin" | "bist" | "ist" | "sind" | "seid") {
            return;
        }
        let i = ["bin", "bist", "ist", "sind", "seid"].iter().position(|x| *x == hilfs);
        let j = ["habe", "hast", "hat", "haben", "habt"].iter().position(|x| *x == hilfs);
        if self.k(ab) == "nachdem" && w.ist(art::PRT) && !w.ist(art::PRS) && !self.s[bis + 1].gross() {
            let n = i.map(|i| ["war", "warst", "war", "waren", "wart"][i]).or(j.map(|j| ["hatte", "hattest", "hatte", "hatten", "hattet"][j])).unwrap();
            self.fund(e, e, "tense", format!("Vor „{}“ steht nach „nachdem“ die Vorvergangenheit", self.z(bis + 1)), vec![n.into()]);
        } else if self.k(ab) == "wenn" && matches!(self.k(bis + 1), "wäre" | "wären" | "wärst" | "hätte" | "hätten" | "hättest" | "würde" | "würden" | "würdest") {
            let n = i.map(|i| ["wäre", "wärst", "wäre", "wären", "wärt"][i]).or(j.map(|j| ["hätte", "hättest", "hätte", "hätten", "hättet"][j])).unwrap();
            self.fund(e, e, "tense", format!("Zu „{}“ gehört „{n}“", self.z(bis + 1)), vec![n.into()]);
        }
    }
}

const BINDET: &[&str] = &["dass", "ob", "wenn", "weil", "wo", "wie", "was", "wer", "der", "die", "das", "den", "dem", "denn", "aber", "sondern", "und", "oder"];
const WEM_WAS_PA2: &[&str] = &["gegeben", "gesagt", "geschenkt", "gezeigt", "erzählt", "geschickt", "geglaubt", "geliehen", "versprochen", "geschrieben", "verkauft", "gehört", "geholfen", "gedankt"];

/// Steht das Hauptwort bei `j` nach einem Verhaeltniswort?
fn nach(s: &Satz, j: usize) -> bool {
    (j.saturating_sub(3)..j).any(|x| verhaelt(s.k(x)) != 0 || verschmolzen(s.k(x)) != 0)
}
