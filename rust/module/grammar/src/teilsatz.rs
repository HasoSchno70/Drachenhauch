//! Was sich erst zeigt, wenn man den Satz in Teilsaetze zerlegt: der Nebensatz
//! hat sein Verb am Ende, der Einschub steht im Fall des Wortes davor, das
//! bezuegliche Fuerwort richtet sich nach dem Wort vor dem Komma.
use crate::formen::*;
use crate::regeln::*;
use crate::valenz::nur_wen;

const NEBEN: &[&str] = &["dass", "weil", "obwohl", "ob", "wenn", "nachdem", "bevor", "damit", "sobald", "falls", "sodass", "solange", "ehe"];
/// Danach folgt eine Frage als Nebensatz
const FRAGEN: &[&str] = &["weiß", "wusste", "weißt", "wissen", "wussten", "frag", "gefragt", "versteh", "verstand", "sag", "erklär", "erzähl", "zeig", "ahn", "vergess", "vergaß", "überleg", "wundert", "erinner"];
/// Mittelwoerter, die mit "sein" gehen, auch wenn ein vierter Fall dabei steht
const GEHT_MIT_SEIN: &[&str] = &["gangen", "fahren", "laufen", "kommen", "worden", "rannt", "blieben", "stiegen", "sprungen", "klettert", "flogen", "folgt", "ritten", "wandert", "gegnet", "zogen", "schritten", "treten", "wichen", "schwommen", "schlichen", "gewesen", "reist", "stürzt", "storben", "stoßen", "gefallen", "gleitet", "glitten", "stürmt", "eilt", "marschiert", "passiert", "durchquert", "entlang", "wachsen", "sunken", "krochen", "gerast", "gewöhnt", "gewohnt", "los", "wert", "satt", "leid"];
/// "haben", nie "sein", wenn jemand es tut
/// -- die ersten vierzehn auch bei "er", sonst koennte es ein Zustand sein
const MIT_HABEN: &[&str] = &["kennengelernt", "geschlafen", "gelacht", "geweint", "geantwortet", "gearbeitet", "getanzt", "geträumt", "geschwiegen", "gezögert", "gewartet", "gehofft", "geglaubt", "telefoniert", "gesungen", "gedacht", "gewusst", "gewollt", "gesucht", "gesagt", "gefragt", "gegessen", "getrunken", "gelernt", "gespielt", "gekauft", "gelesen", "geschrieben", "gehört", "gesehen"];
/// Wird im Perfekt mit "sein" gebildet und steht nie als "ist + Nennform" da
const IST_GE: &[&str] = &["gefrieren", "gefroren", "gekommen", "geblieben", "gestorben", "gewachsen", "geworden", "verschwunden", "erschienen", "eingeschlafen", "angekommen", "zugefroren", "erfroren", "zerbrochen", "geschmolzen", "gesunken", "vergangen", "entstanden", "gestiegen", "gefallen", "verblüht", "ertrunken", "aufgewacht"];
const VERSUCHT: &[&str] = &["versuchte", "versucht", "versuchten", "versuche", "begann", "begannen", "beginnt", "hoffte", "hofft", "hofften", "beschloss", "beschlossen", "vergaß", "vergaßen", "drohte", "drohten", "droht", "wagte", "wagten", "wagt", "weigerte", "weigerten", "weigert"];
/// Wo? -- da bewegt sich nichts irgendwohin
/// Verben, die kein Objekt nehmen: ein "das" davor ist kein Relativwort,
/// sondern "dass" ("winkte mit der Hand, das Hanne kommen sollte")
const OHNE_WEN: &[&str] = &["komm", "kam", "käm", "gekommen", "geh", "ging", "gegangen", "lauf", "lief", "gelaufen", "renn", "rannt", "gerannt", "fahr", "fuhr", "gefahren", "flieg", "flog", "geflogen", "schlaf", "schlief", "geschlafen", "bleib", "blieb", "geblieben", "sterb", "starb", "gestorben", "wart", "gewartet", "sei", "war", "wär", "gewesen", "ist", "sind", "werd", "wird", "wurd", "würd", "geworden", "verschwind", "verschwand", "verschwunden", "eil", "geeilt", "folg", "gefolgt", "aufsteh", "aufstand", "aufgestanden", "heimkomm", "heimkam", "zurückkomm", "zurückkam", "aufhör", "aufgehört", "einschlaf", "einschlief", "eingeschlafen"];
const LAGE: &[&str] = &["stand", "standen", "steht", "stehen", "lag", "lagen", "liegt", "liegen", "saß", "saßen", "sitzt", "sitzen", "wohnte", "wohnten", "wohnt", "wohnen", "lebte", "lebten", "lebt", "leben", "spielte", "spielten", "spielt", "arbeitete", "arbeiteten", "arbeitet", "schlief", "schliefen", "gewohnt", "gelebt", "gespielt", "gearbeitet"];
const ABGELEHNT: &[&str] = &["einzig", "gleich", "best", "erst", "letzt", "nächst", "eigen", "ander", "meist", "viel", "wenig", "beid", "all", "solch", "rosa"];

/// Alle Faelle uebereinandergelegt: nur noch Geschlecht und Zahl
pub fn arten(l: Lage) -> Lage {
    (l | l >> 4 | l >> 8 | l >> 12) & 15
}
/// Nur noch die Faelle: Bit 0 bis 3
fn faelle(l: Lage) -> u8 {
    [NOM, AKK, DAT, GEN].iter().enumerate().map(|(i, f)| ((l & f != 0) as u8) << i).sum()
}

impl Satz<'_> {
    pub fn teilsaetze(&mut self) {
        let teile = self.teile();
        for &(ab, bis) in &teile {
            if bis < ab + 2 || self.schon(ab, bis) {
                continue;
            }
            for pruefe in [Self::verb_fehlt, Self::einschub, Self::doppeltes_verb, Self::taeter_doppelt, Self::vor_hat, Self::nach_einschub, Self::wunsch, Self::er_sein, Self::nicht_verb, Self::umbau, Self::perfekt, Self::zu_und, Self::apposition, Self::vorfeld, Self::es_gibt, Self::zeit_davor] {
                pruefe(self, ab, bis);
                if self.schon(ab, bis) {
                    break;
                }
            }
        }
        let mut ab = 0;
        while ab < self.s.len() {
            let mut bis = ab;
            while !self.grenze(bis) {
                bis += 1;
            }
            if bis > ab + 1 {
                for pruefe in [Self::relativ, Self::verb_ans_ende, Self::desto, Self::nennform, Self::alle_hat, Self::gebeugt_nach_ist, Self::nach_nebensatz] {
                    if self.schon(ab, bis) {
                        break;
                    }
                    pruefe(self, ab, bis);
                }
            }
            ab = bis + 1;
        }
    }

    /// Ein Fuerwort, das nur der Taeter sein kann, oder "sie" vor ihrem Verb
    pub fn taeter(&self, i: usize) -> bool {
        matches!(self.k(i), "ich" | "du" | "er" | "wir" | "man") && self.klein(i) || self.k(i) == "sie" && self.klein(i) && self.w(i + 1).pers & 36 != 0
    }

    /// Ein Verb, gebeugt, auch wenn es nebenher die Nennform ist
    pub fn gebeugt(&self, i: usize) -> bool {
        self.verb(i) || self.klein(i) && self.w(i).pers != 0 && self.w(i).ist(art::AUX | art::MOD) && !matches!(self.k(i), "sein" | "seine")
    }

    /// Geschlecht und Zahl von allem, was vor dem Komma `bis` gemeint sein
    /// kann: das Wort davor und was ohne Luecke daran haengt ("der Hund der
    /// Nachbarin", "dem Mann das Buch"). None, wenn es niemand kennt.
    pub fn gemeint_sein(&self, bis: usize) -> Option<Lage> {
        let glieder = self.glieder(0, bis);
        let mut ab = bis;
        let mut art = 0;
        for g in glieder.iter().rev() {
            let und = g.bis + 2 == ab && matches!(self.k(g.bis + 1), "und" | "oder" | "sowie" | "noch");
            if g.bis + 1 != ab && !und {
                break;
            }
            ab = g.vor.unwrap_or(g.ab);
            art |= arten(if g.lage == 0 { self.hauptwort(g.bis) } else { g.lage });
        }
        for x in self.s[ab..bis].iter().filter(|x| x.wort) {
            let name = x.gross() && !x.anfang && (x.w.haupt == 0 || x.w.name != 0);
            let fuerwort = x.w.ist(art::PER | art::STV) && x.w.begl == 0 && !matches!(x.klein.as_str(), "es" | "ich" | "mir" | "mich" | "sich" | "wir" | "uns" | "du" | "dir" | "dich");
            if name || fuerwort || !x.bekannt || x.w.eigenschaft() && x.gross() && !x.anfang {
                return None;
            }
        }
        (art != 0).then_some(art)
    }

    /// "Die Frau, mit dem ich sprach", "Das Buch, den ich las"
    fn relativ(&mut self, ab: usize, bis: usize) {
        // "Die Frau, der ich traf"
        if ab > 1 && self.z(ab - 1) == "," && self.k(ab) == "der" && self.taeter(ab + 1) && bis > ab + 2 && self.hauptwort(ab - 2) != 0 {
            let v = if self.w(bis - 1).ist(art::AUX) && self.w(bis - 2).ist(art::PA2) { bis - 2 } else { bis - 1 };
            let wen = self.glieder(ab + 2, bis).iter().any(|g| g.vor.is_none() && g.lage & AKK != 0 && !self.zeitwort(g.bis));
            if let Some(da) = self.gemeint_sein(ab - 1).filter(|da| da & 3 != 0 && nur_wen(self.k(v)) && !wen) {
                let neu = if da & 2 != 0 { "die" } else { "den" };
                self.fund(ab, ab, "relative", format!("„{}“ verlangt den Akkusativ (wen?)", self.z(v)), vec![neu.into()]);
                return;
            }
        }
        if ab < 2 || self.z(ab - 1) != "," || self.hauptwort(ab - 2) == 0 || self.familienname(ab - 2) {
            return;
        }
        let p = verhaelt(self.k(ab));
        let r = if p != 0 { ab + 1 } else { ab };
        if bis < r + 3 || self.verb(r + 1) || !self.gebeugt(bis - 1) || self.gruppe(r, None, false).is_some() {
            return;
        }
        // was das Fuerwort je Fall sein kann: (AKK, DAT)
        let (a, d): (Lage, Lage) = match self.k(r) {
            "den" => (1, 0),
            "dem" => (0, 5),
            "denen" => (0, 8),
            "die" if p == 0 => (10, 0),
            "das" if p == 0 => (4, 0),
            "der" if p != 0 => (0, 2),
            "die" if p != 0 => (10, 0),
            "das" if p != 0 => (4, 0),
            _ => return,
        };
        let faelle = if p == 0 { AKK | DAT } else { p };
        let kann = if faelle & AKK != 0 { a } else { 0 } | if faelle & DAT != 0 { d } else { 0 };
        let Some(da) = self.gemeint_sein(ab - 1) else { return };
        // "etwas auf dem Bildschirm, das man sieht", "HTML, CSS und Bewegtbild,
        // die ich kann": "die" und "das" gehen auch auf etwas weiter vorn
        if p == 0 && d == 0 && a != 1 && da & a == 0 {
            let ander = |j: usize| arten(self.hauptwort(j)) & a != 0 || self.s[j].gross() && !self.s[j].anfang && self.hauptwort(j) == 0 || matches!(self.k(j), "etwas" | "nichts" | "alles" | "viel" | "eines" | "eins" | "keines" | "alle" | "viele")
                // "und" zwischen Dingen, nicht zwischen Verben: "lachte und winkte mit der Hand, das ..."
                || matches!(self.k(j), "und" | "oder" | "sowie") && !self.verb(j + 1);
            if (0..ab - 1).any(ander) {
                return;
            }
        }
        // "Sie ging, mit dem Wissen ...": es muss jemand da sein, der es tut
        let wer = self.person_da(r + 1, bis) || self.name_da(r + 1, bis) || self.glieder(r + 1, bis).iter().any(|g| g.vor.is_none() && g.lage & NOM != 0);
        // "der Zettel, auf den die Nummer stand"
        if kann != 0 && da & kann != 0 {
            let v = if self.w(bis - 1).ist(art::AUX) && self.w(bis - 2).ist(art::PA2) { bis - 2 } else { bis - 1 };
            let liegt = matches!(self.k(v), "stand" | "standen" | "steht" | "stehen" | "lag" | "lagen" | "liegt" | "liegen" | "saß" | "saßen" | "sitzt" | "sitzen" | "wohnte" | "wohnten" | "wohnt" | "wohnen" | "lebte" | "lebten" | "lebt" | "leben");
            let wen = |g: &crate::valenz::Glied| g.vor.is_none() && g.lage & AKK != 0 && g.lage & NOM == 0;
            if p == DAT | AKK && liegt && wer && matches!(self.k(r), "den" | "die" | "das") && !self.glieder(r + 1, bis).iter().any(wen) {
                let neu = if self.k(r) == "die" { if da & 8 != 0 && da & 2 == 0 { "denen" } else { "der" } } else { "dem" };
                self.fund(r, r, "relative", format!("Wo? Nach „{}“ steht hier „{neu}“", self.z(ab)), vec![neu.into()]);
            } else if p == 0 && self.k(r) == "den" && !wer && self.verb(bis - 1) && self.w(bis - 1).pers & 4 != 0 && da & 1 != 0 && !self.w(bis - 1).ist(art::INF) && matches!(self.k(r + 1), "uns" | "mir" | "mich" | "dir" | "dich" | "ihm" | "ihn" | "euch" | "ihnen" | "sich") && (r + 1..bis).all(|j| self.s[j].bekannt && !self.s[j].gross() && !self.k(j).starts_with("jemand")) {
                // "Der Mann, den uns half"
                self.fund(r, r, "relative", "Hier fehlt, wer es tut: „der“".into(), vec!["der".into()]);
            } else if p == 0 && self.k(r) == "dem" && wer && nur_wen(self.k(v)) && da & 7 != 0 && !self.glieder(r + 1, bis).iter().any(wen) {
                let neu = if da & 1 != 0 { "den" } else { "das" };
                self.fund(r, r, "object", format!("„{}“ verlangt den Akkusativ (wen?)", self.z(v)), vec![neu.into()]);
            }
            return;
        }
        if !wer || faelle & (AKK | DAT) == 0 {
            return;
        }
        let v = if self.w(bis - 1).ist(art::AUX) && self.w(bis - 2).ist(art::PA2) { bis - 2 } else { bis - 1 };
        let liegt = LAGE.contains(&self.k(v)) && p == DAT | AKK && !self.glieder(r + 1, bis).iter().any(|g| g.vor.is_none() && g.lage & AKK != 0 && g.lage & NOM == 0);
        let dritter = liegt || if faelle & (AKK | DAT) == AKK { false } else { faelle & (AKK | DAT) == DAT || d != 0 };
        let h = self.glieder(0, ab - 1).last().map_or(0, |g| if g.lage == 0 { arten(self.hauptwort(g.bis)) } else { arten(g.lage) });
        let neu: Vec<String> = [(1, "den", "dem"), (2, "die", "der"), (4, "das", "dem"), (8, "die", "denen")].iter().filter(|x| h & x.0 != 0).map(|x| if dritter { x.2 } else { x.1 }.to_string()).collect();
        if neu.is_empty() {
            return;
        }
        // "mit der Hand, das Hanne kommen sollte": wer es tut, ist da, und das
        // Verb nimmt kein Objekt -- gemeint ist "dass"
        if p == 0 && self.k(r) == "das" {
            let haupt = if bis > r + 2 && self.w(bis - 1).ist(art::AUX | art::MOD) && self.w(bis - 2).ist(art::INF | art::PA2) { bis - 2 } else { bis - 1 };
            if OHNE_WEN.iter().any(|x| self.k(haupt).starts_with(x)) {
                let mut alle = vec!["dass".to_string()];
                alle.extend(neu);
                self.fund(r, r, "mixup", "Hier beginnt ein Nebensatz mit „dass“".into(), alle);
                return;
            }
            let mut alle = neu;
            alle.push("dass".into());
            self.fund(r, r, "relative", format!("„{}“ passt nicht zu „{}“", self.z(r), self.z(ab - 2)), alle);
            return;
        }
        self.fund(r, r, "relative", format!("„{}“ passt nicht zu „{}“", self.z(r), self.z(ab - 2)), neu);
    }

    /// Ein Name, der im Teilsatz etwas tut: "das Hanne schnell kommen sollte"
    fn name_da(&self, ab: usize, bis: usize) -> bool {
        (ab..bis).any(|j| {
            let x = &self.s[j];
            x.wort && x.gross() && !x.anfang && (x.w.haupt == 0 || x.w.name != 0) && !(j > ab && self.s[j - 1].w.begl != 0)
        })
    }

    /// "Elfriede Kranz": kein Kranz
    pub fn familienname(&self, i: usize) -> bool {
        self.w(i).name != 0 || i > 0 && self.s[i - 1].wort && self.s[i - 1].gross() && self.w(i - 1).begl == 0 && !self.w(i - 1).eigenschaft() && (self.w(i - 1).name != 0 || self.w(i - 1).haupt == 0 && !self.s[i - 1].anfang)
    }

    pub fn person_da(&self, ab: usize, bis: usize) -> bool {
        (ab..bis).any(|j| matches!(self.k(j), "ich" | "du" | "er" | "wir" | "man" | "sie" | "es" | "ihr" | "alle" | "jeder" | "niemand"))
    }

    /// "Ich weiss nicht, wo ist der Schluessel", "weil ich habe gearbeitet"
    fn verb_ans_ende(&mut self, ab: usize, bis: usize) {
        let vorn = self.s[ab].anfang;
        let e = bis - 1;
        if ab > 1 && self.z(ab - 1) == "," && matches!(self.k(ab), "wo" | "warum" | "wann" | "wie" | "wohin" | "woher" | "weshalb") && self.verb(ab + 1) && matches!(self.z(bis), "." | "," | "") && e > ab + 1 {
            let mut a = ab - 1;
            while a > 0 && !matches!(self.z(a - 1), "," | ":" | "“" | "„" | "." | "!") {
                a -= 1;
            }
            let fragt = (a..ab - 1).any(|j| self.klein(j) && FRAGEN.iter().any(|f| self.k(j).starts_with(f)));
            let wer = self.taeter(ab + 2) || matches!(self.k(ab + 2), "sie" | "es") || self.gruppe(ab + 2, None, false).is_some_and(|g| g.bis < bis && g.lage & NOM != 0);
            if fragt && wer && !self.verb(e) && !self.s.iter().any(|x| x.t == "?") {
                // "wann kommt er zurück": die Vorsilbe gehoert ans Verb
                let zus = self.w(e).ist(art::ZUS) && self.lex.genau(&format!("{}{}", self.k(e), self.k(ab + 1))).is_some();
                let neu = if zus && e > ab + 2 { format!("{} {}{}", self.wortlaut(ab + 2, e - 1), self.z(e), self.z(ab + 1)) } else { format!("{} {}", self.wortlaut(ab + 2, e), self.z(ab + 1)) };
                self.fund(ab + 1, e, "word_order", "Im Nebensatz steht das Verb am Ende".into(), vec![neu]);
            }
            return;
        }
        let auch = matches!(self.k(ab), "als" | "da" | "während") && vorn && self.z(bis) == ",";
        if !NEBEN.contains(&self.k(ab)) && !auch || !vorn && self.z(ab.wrapping_sub(1)) != "," {
            return;
        }
        // "ob kommt sie heute"
        let modal = self.w(ab + 1).ist(art::MOD) && self.w(ab + 1).pers != 0 && self.w(e).ist(art::INF);
        let feiertag = SEIN.contains(&self.k(ab + 1)) && ab + 3 == bis && self.hauptwort(ab + 2) != 0;
        if matches!(self.k(ab), "ob" | "weil" | "obwohl") && (self.verb(ab + 1) || modal) && (self.taeter(ab + 2) || matches!(self.k(ab + 2), "es" | "sie") || feiertag) && (!self.verb(e) || modal) {
            let neu = format!("{} {}", self.wortlaut(ab + 2, e), self.z(ab + 1));
            self.fund(ab + 1, e, "word_order", format!("Nach „{}“ steht das Verb am Ende", self.z(ab)), vec![neu]);
            return;
        }
        let v = if self.taeter(ab + 1) || matches!(self.k(ab + 1), "es" | "sie") {
            ab + 2
        } else if let Some(g) = self.gruppe(ab + 1, None, false).filter(|g| g.lage & NOM != 0) {
            g.bis + 1
        } else {
            return;
        };
        // "da der Bus an diesem Morgen fiel aus", "bevor der Film war aus"
        let mut f = v;
        while let Some(x) = self.verhaeltnis(f).filter(|&x| x < e) {
            f = x + 1;
        }
        if f < e && self.verb(f) && self.w(e).ist(art::ZUS) && self.w(e).pers == 0 && !self.s[e].gross() && !self.w(e).eigenschaft() {
            let ein = format!("{}{}", self.k(e), self.k(f));
            let zusammen = self.lex.genau(&ein).is_some_and(|w| w.pers != 0);
            if zusammen || SEIN.contains(&self.k(f)) {
                let rest = if f + 1 < e { format!("{} ", self.wortlaut(f + 1, e - 1)) } else { String::new() };
                let neu = if zusammen { format!("{rest}{ein}") } else { format!("{rest}{} {}", self.z(e), self.z(f)) };
                self.fund(f, e, "word_order", format!("Nach „{}“ steht das Verb am Ende", self.z(ab)), vec![neu]);
                return;
            }
        }
        // "weil ich bin mit der Bearbeitung meines Antrags, ..."
        if matches!(self.k(ab), "weil" | "dass" | "obwohl" | "ob") && self.taeter(ab + 1) && v + 2 < bis && self.w(v).ist(art::AUX) && self.verb(v) && self.verhaeltnis(v + 1).is_some() && !self.gebeugt(e) && !self.w(e).ist(art::INF | art::PA2) {
            self.fund(v, v, "word_order", format!("Nach „{}“ steht das Verb am Ende", self.z(ab)), vec![]);
            return;
        }
        // "Obwohl er war müde", "weil es regnet noch"
        if v < e && self.verb(v) && !self.s[e].gross() && !self.gebeugt(e) && !self.w(e).ist(art::INF | art::PA2) {
            let muede = SEIN.contains(&self.k(v)) && self.w(e).ist(art::PRD) && (v + 1..e).all(|j| self.w(j).ist(art::ADV | art::NEG));
            let noch = (v + 1..bis).all(|j| matches!(self.k(j), "noch" | "nicht" | "schon" | "gerade" | "sehr" | "auch" | "immer" | "wieder" | "heute" | "hier" | "dort" | "gern" | "nie"));
            if muede || noch {
                let neu = format!("{} {}", self.wortlaut(v + 1, e), self.z(v));
                self.fund(v, e, "word_order", format!("Nach „{}“ steht das Verb am Ende", self.z(ab)), vec![neu]);
                return;
            }
        }
        if v >= e || !self.gebeugt(v) || !self.w(v).ist(art::AUX | art::MOD) || self.s[e].gross() {
            return;
        }
        let frei = |j: usize| self.klein(j) && self.w(j).ist(art::INF | art::PA2) && self.w(j).begl == 0 && !self.s[j].gross();
        if frei(e) && (v + 1..bis).filter(|&j| frei(j) || self.gebeugt(j)).count() == 1 {
            let neu = format!("{} {}", self.wortlaut(v + 1, e), self.z(v));
            self.fund(v, e, "word_order", format!("Nach „{}“ steht das Verb am Ende", self.z(ab)), vec![neu]);
        }
    }

    /// "Je aelter er wurde, desto er wurde ruhiger"
    fn desto(&mut self, ab: usize, bis: usize) {
        if !matches!(self.k(ab), "desto" | "umso") {
            return;
        }
        if self.k(ab) == "desto" && (self.taeter(ab + 1) || matches!(self.k(ab + 1), "sie" | "es")) {
            let steigerung = (ab + 2..bis).find(|&j| self.w(j).ist(art::KOM) && !self.s[j].gross());
            let neu = steigerung.filter(|_| self.verb(ab + 2)).map(|j| format!("desto {} {} {}", self.z(j), self.z(ab + 2), self.z(ab + 1)));
            let b = if steigerung == Some(ab + 3) { ab + 3 } else { ab + 1 };
            let neu = if b == ab + 3 { neu.into_iter().collect() } else { vec![] };
            self.fund(ab, b, "word_order", "Nach „desto“ steht zuerst die Steigerung („desto ruhiger“)".into(), neu);
        } else if self.s.iter().any(|x| x.klein == "je") && self.w(ab + 1).ist(art::KOM) && self.taeter(ab + 2) && self.verb(ab + 3) {
            let neu = format!("{} {}", self.z(ab + 3), self.z(ab + 2));
            self.fund(ab + 2, ab + 3, "word_order", format!("Nach „{} {}“ steht zuerst das Verb", self.z(ab), self.z(ab + 1)), vec![neu]);
        }
    }

    /// "Ich glaube, dass er davon gewusst und nichts gesagt."
    fn verb_fehlt(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        let anfang = self.s[ab].anfang || self.z(ab.wrapping_sub(1)) == ",";
        // "die Fotos, die wir im Urlaub gemacht, damit ..."
        let bezug = ab > 2 && (self.hauptwort(ab - 2) != 0 || self.w(ab - 2).ist(art::ZUS) && self.hauptwort(ab - 3) != 0) && matches!(self.k(ab), "die" | "das" | "den") && (NEBEN.contains(&self.k(bis + 1)) || !matches!(self.z(bis), ","));
        if !anfang || !bezug && !matches!(self.k(ab), "dass" | "weil" | "ob" | "obwohl") || !matches!(self.z(bis), "." | "!" | "?" | ";") && !bezug || self.s[e].gross() || bis < ab + 4 {
            return;
        }
        let w = self.w(e);
        if !w.ist(art::PA2) || w.pers != 0 || (ab + 1..bis).any(|j| self.w(j).pers != 0 && self.w(j).begl == 0 && !(self.w(j).ist(art::PA2) && j + 1 < bis && self.k(j + 1) == "und") && !self.s[j].gross() && !matches!(self.k(j), "sein" | "seine")) {
            return;
        }
        let soll = match self.k(ab + 1) {
            "ich" => 1,
            "du" => 2,
            "wir" => 8,
            "er" | "sie" | "es" | "man" => 4,
            _ => return,
        };
        let sein = GEHT_MIT_SEIN.iter().any(|x| self.k(e).ends_with(x));
        // steht der Satz davor in der Vergangenheit, liegt das hier noch davor
        let damals = (0..ab).any(|j| self.klein(j) && self.w(j).ist(art::PRT) && !self.w(j).ist(art::PRS));
        let hilf = self.verb_zu(match (sein, damals) { (true, true) => "war", (true, _) => "ist", (_, true) => "hatte", _ => "hat" }, soll);
        let hilf = match (hilf.first(), damals) {
            (Some(h), false) => h.clone(),
            _ => match (sein, soll) { (true, 8) => "waren", (true, 2) => "warst", (true, _) => "war", (_, 8) => "hatten", (_, 2) => "hattest", _ => "hatte" }.to_string(),
        };
        self.fund(e, e, "verb_form", format!("Nach „{}“ fehlt am Ende das Verb („{hilf}“)", self.z(ab)), vec![format!("{} {hilf}", self.z(e))]);
    }

    /// "Der Zug, der war verspaetet, fuhr"
    fn einschub(&mut self, ab: usize, bis: usize) {
        if ab < 2 || self.z(ab - 1) != "," || self.z(bis) != "," || !matches!(self.k(ab), "der" | "die" | "das") || !self.verb(ab + 1) || bis < ab + 3 {
            return;
        }
        // davor nur "Der Zug", danach geht es mit dem Verb weiter
        let davor = self.gruppe(0, None, false).is_some_and(|g| g.bis + 2 == ab && g.lage & NOM != 0);
        let e = bis - 1;
        if !davor || !self.verb(bis + 1) || self.verb(e) || (ab + 2..bis).any(|j| matches!(self.k(j), "und" | "oder") || self.gebeugt(j)) {
            return;
        }
        let neu = format!("{} {}", self.wortlaut(ab + 2, e), self.z(ab + 1));
        self.fund(ab + 1, e, "word_order", format!("Im Nebensatz mit „{}“ steht das Verb am Ende", self.z(ab)), vec![neu]);
    }

    /// "Sie ist ihren Schluessel verloren", "Er hat nicht kommen gekonnt",
    /// "Er hat gestern kochen", "Das Wasser ist gefrieren"
    fn perfekt(&mut self, ab: usize, bis: usize) {
        // "ist ihren Schluessel verloren und stand ratlos da"
        let mut b = ab;
        while b < bis && !matches!(self.k(b), "und" | "oder" | "aber") {
            b += 1;
        }
        if b < ab + 3 {
            return;
        }
        let e = b - 1;
        let k = self.k(e);
        // "hat einen, einen grossen", "ist im Kommen", "die erarbeitet werden"
        if k == "einen" || self.w(e - 1).ist(art::PRP) || verschmolzen(self.k(e - 1)) != 0 || k == "werden" && self.w(e - 1).ist(art::PA2) {
            return;
        }
        if self.s[e].gross() || (ab..b).any(|j| NEBENSATZ.contains(&self.k(j)) && j > ab) {
            return;
        }
        // "Morgen wird es geschneit"
        if let Some(i) = [("geregnet", "regnen"), ("geschneit", "schneien"), ("gehagelt", "hageln"), ("gedonnert", "donnern"), ("geblitzt", "blitzen"), ("gestürmt", "stürmen")].iter().find(|x| x.0 == k).filter(|_| (ab..e).any(|j| self.k(j) == "wird" && (self.k(j + 1) == "es" || j > ab && self.k(j - 1) == "es"))) {
            self.fund(e, e, "verb_form", "Nach „wird es“ steht hier die Nennform („machen“)".into(), vec![i.1.into()]);
            return;
        }
        let hilfs: Vec<usize> = (ab..e).filter(|&j| self.klein(j) && self.w(j).pers != 0 && self.w(j).ist(art::AUX) && !matches!(self.k(j), "sein" | "seine")).collect();
        let [h] = hilfs[..] else { return };
        let sein = SEIN.contains(&self.k(h));
        let haben = self.k(h).starts_with("ha") || self.k(h).starts_with("hä");
        let w = self.w(e);
        if matches!(k, "gekonnt" | "gemusst" | "gewollt" | "gesollt" | "gedurft") && haben && self.w(e - 1).ist(art::INF) && !self.s[e - 1].gross() {
            let inf = match k {
                "gekonnt" => "können",
                "gemusst" => "müssen",
                "gewollt" => "wollen",
                "gesollt" => "sollen",
                _ => "dürfen",
            };
            self.fund(e, e, "verb_form", format!("Nach „{}“ steht „{inf}“", self.z(e - 1)), vec![inf.into()]);
            return;
        }
        // "Der Zug ist eine Stunde Verspaetung gehabt"
        if sein && k == "gehabt" {
            let neu = self.verb_zu(if self.k(h).starts_with("war") { "hatte" } else { "hat" }, if self.w(h).pers & 32 != 0 { 32 } else { self.w(h).pers });
            self.fund(h, h, "verb_form", "„gehabt“ bildet das Perfekt mit „haben“".into(), neu);
            return;
        }
        let andere = (ab..e).any(|j| j != h && self.klein(j) && (self.nur_verb(j) || self.w(j).ist(art::INF | art::EIZ) && self.w(j).begl == 0 && !self.w(j).eigenschaft() || self.k(j) == "zu"));
        if andere {
            return;
        }
        let person = (ab..b).any(|j| matches!(self.k(j), "ich" | "du" | "er" | "wir" | "sie" | "man"));
        if sein && w.ist(art::PA2) && w.pers & !4 == 0 && self.k(h) != "gewesen" {
            let wen = self.glieder(h + 1, e).iter().any(|g| g.vor.is_none() && g.ab != g.bis && g.lage != 0 && g.lage & !AKK == 0 && !self.zeitwort(g.bis));
            let ich = (ab..b).any(|j| matches!(self.k(j), "ich" | "du" | "wir"));
            // "Er ist ein Buch gelesen"
            let was = self.glieder(h + 1, e).iter().any(|g| g.vor.is_none() && g.ab != g.bis && g.lage & AKK != 0 && !self.zeitwort(g.bis));
            let nie = MIT_HABEN.iter().position(|x| *x == k).is_some_and(|p| ich || p < 14 || was) && h + 1 < b && person && !(ab..b).any(|j| matches!(self.k(j), "es" | "das" | "alles" | "die" | "der"));
            let mit_sein = GEHT_MIT_SEIN.iter().any(|x| k.ends_with(x));
            if !mit_sein && (wen || nie && (self.taeter(h + 1) || h > ab && self.taeter(h - 1))) {
                let p = self.w(h).pers;
                let soll = (ab..b).find_map(|j| match self.k(j) { "ich" => Some(1), "du" => Some(2), "wir" => Some(8), _ => None }).unwrap_or(if p & 4 != 0 { 4 } else { 32 });
                let neu = if self.k(h).starts_with("war") { match soll { 2 => "hattest", 8 | 32 => "hatten", _ => "hatte" }.to_string() } else { self.verb_zu("hat", soll).into_iter().next().unwrap_or_default() };
                let neu = if self.s[h].gross() { oben(&neu) } else { neu };
                self.fund(h, h, "verb_form", format!("„{k}“ bildet das Perfekt mit „haben“"), vec![neu]);
            }
            return;
        }
        // eine Nennform, wo das Mittelwort stehen muss
        if !w.ist(art::INF) || w.ist(art::PA2) || w.eigenschaft() || self.s[ab].anfang && h == ab {
            return;
        }
        // "Ich haette anrufen, schreiben, durchfahren muessen"
        if haben && self.z(bis) == "," && (bis..self.s.len()).any(|j| matches!(self.k(j), "müssen" | "können" | "sollen" | "dürfen" | "wollen" | "lassen")) {
            return;
        }
        let neu = self.mittelwort(k);
        let wer = self.gruppe(ab, None, false).is_some_and(|g| g.bis + 1 == h && g.lage & NOM != 0 && self.s[ab].anfang);
        if sein {
            if let Some(n) = neu.iter().find(|n| IST_GE.contains(&n.as_str())).cloned().or(match k { "gefrieren" => Some("gefroren".to_string()), _ => None }) {
                self.fund(e, e, "verb_form", format!("Nach „{}“ steht hier das Mittelwort", self.z(h)), vec![n]);
            }
        } else if haben && !neu.is_empty() && !(h..e).any(|j| matches!(self.k(j), "gut" | "leicht" | "durch" | "im" | "beim")) && (wer || person && (self.taeter(h + 1) || h > ab && self.taeter(h - 1))) && !matches!(k, "reden" | "lachen" | "stehen" | "liegen" | "hängen" | "sitzen" | "wohnen" | "warten" | "können" | "müssen" | "wollen" | "sollen" | "dürfen" | "lassen" | "sein" | "haben" | "werden") {
            self.fund(e, e, "verb_form", format!("Nach „{}“ steht hier das Mittelwort („gemacht“)", self.z(h)), neu);
        }
    }

    /// "Ich war habe gewartet", "Am Nachmittag haben fuhren wir", "Bei dem
    /// Unfall wurden nach Angaben der Polizei wurden drei Menschen verletzt"
    fn doppeltes_verb(&mut self, ab: usize, bis: usize) {
        let fest = |j: usize| self.verb(j) && self.klein(j) && !self.w(j).ist(art::PA2) && self.w(j).begl == 0 && !matches!(self.k(j), "sei" | "seien");
        let neu_an = (ab..bis).find(|&j| matches!(self.k(j), "und" | "oder" | "wer" | "was" | "wie" | "als" | "wo" | "wenn" | "dass")).unwrap_or(bis);
        let bis = if neu_an < bis { neu_an + 1 } else { bis };
        if NEBENSATZ.contains(&self.k(ab)) {
            return;
        }
        let vorn = self.s[ab].anfang;
        let Some(v) = (ab..bis).find(|&j| fest(j)) else { return };
        // direkt nebeneinander
        let wer = v > ab && self.taeter(v - 1) && v == ab + 1 || self.taeter(v + 2) || self.gruppe(ab, None, false).is_some_and(|g| g.bis + 1 == v && g.lage & NOM != 0);
        if vorn && v > ab && v + 2 < bis && wer && fest(v + 1) && !(self.k(v + 1).ends_with('e') && self.s[v + 2].gross()) && self.k(v) != "gäbe" && !self.w(v + 1).ist(art::INF) && !self.w(v + 1).eigenschaft() && self.w(v).pers & self.w(v + 1).pers != 0 {
            let neu = vec![self.z(v + 1).to_string(), self.z(v).to_string()];
            self.fund(v, v + 1, "repeat", "Hier stehen zwei Verben, eins gehört weg".into(), neu);
            return;
        }
        // dasselbe Verb noch einmal
        let Some(w) = (v + 2..bis).find(|&j| self.k(j) == self.k(v) && fest(j)) else { return };
        if vorn && w + 1 < bis && self.w(v).ist(art::AUX | art::MOD) && !matches!(self.k(v), "ist" | "sind") {
            self.fund(w, w, "repeat", format!("„{}“ steht zweimal im Satz", self.z(w)), vec![]);
        }
    }

    /// "Die alte Frau, die dort sass, fuetterte sie die Tauben"
    fn taeter_doppelt(&mut self, ab: usize, bis: usize) {
        if ab < 4 || self.z(ab - 1) != "," || !self.verb(ab) || !self.klein(ab + 1) {
            return;
        }
        let Some(g) = self.gruppe(0, None, false).filter(|g| self.z(g.bis + 1) == "," && matches!(self.k(g.bis + 2), "der" | "die" | "das" | "den" | "dem" | "deren" | "dessen")) else { return };
        if (g.bis + 2..ab - 1).any(|j| self.z(j) == ",") || g.lage & NOM == 0 || !self.gebeugt(ab - 2) {
            return;
        }
        let passt = match self.k(ab + 1) {
            "er" => arten(g.lage & NOM) & 1,
            "sie" => arten(g.lage & NOM) & 10,
            _ => 0,
        };
        let wen = self.gruppe(ab + 2, None, false).is_some_and(|h| h.bis < bis && h.lage & AKK != 0 && !self.zeitwort(h.bis));
        if passt != 0 && wen && self.w(ab).pers & (if passt & 8 != 0 { 32 } else { 4 }) != 0 {
            let neu = vec![self.z(ab).to_string()];
            self.fund(ab, ab + 1, "subject", format!("Wer es tut, steht schon da: „{}“", self.wortlaut(g.ab, g.bis)), neu);
        }
    }

    /// "weil er den Brief schreiben hat", "die beschädigen worden war"
    fn vor_hat(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        if bis < ab + 4 {
            return;
        }
        let hat = |j: usize| matches!(self.k(j), "hat" | "habe" | "hast" | "hatte" | "hatten" | "hattest" | "hätte" | "hätten");
        let i = if hat(e) && (NEBEN.contains(&self.k(ab)) || matches!(self.k(ab), "der" | "die" | "das" | "den" | "als" | "was" | "wie")) { e - 1 } else if self.k(e) == "worden" { e - 1 } else if self.k(e - 1) == "worden" && self.w(e).ist(art::AUX) { e - 2 } else { return };
        let w = self.w(i);
        let frei = !self.s[i].gross() && w.ist(art::INF) && !w.ist(art::PA2 | art::MOD | art::AUX) && !w.eigenschaft() && !self.w(i - 1).ist(art::INF) && self.k(i - 1) != "zu";
        if !frei || hat(e) && matches!(self.k(i), "lassen" | "stehen" | "liegen" | "hängen" | "sitzen" | "wohnen" | "sehen" | "hören" | "kommen" | "gehen" | "helfen" | "einen") {
            return;
        }
        let neu = self.mittelwort(self.k(i));
        if !neu.is_empty() {
            self.fund(i, i, "verb_form", format!("Vor „{}“ steht hier das Mittelwort („gemacht“)", self.z(i + 1)), neu);
        }
    }

    /// "ob die Nachbarn, von denen du schriebst, schon ausgezogen ist"
    fn nach_einschub(&mut self, ab: usize, bis: usize) {
        if ab < 6 || self.z(ab - 1) != "," || !self.gebeugt(ab - 2) {
            return;
        }
        let Some(k1) = (0..ab - 1).rev().find(|&j| self.z(j) == ",") else { return };
        let mut a = k1;
        while a > 0 && self.s[a - 1].wort {
            a -= 1;
        }
        let rel = matches!(self.k(k1 + 1), "der" | "die" | "das" | "den" | "dem" | "deren" | "dessen") || verhaelt(self.k(k1 + 1)) != 0 && matches!(self.k(k1 + 2), "der" | "die" | "das" | "den" | "dem" | "denen");
        if !rel || !NEBEN.contains(&self.k(a)) {
            return;
        }
        let mut e = ab;
        while !self.grenze(e) {
            e += 1;
        }
        let Some(g) = self.gruppe(a + 1, None, false).filter(|g| g.bis + 1 == k1 && g.lage & NOM != 0) else { return };
        let v = e.min(bis) - 1;
        let soll = match (g.lage & NOM & PLU != 0, g.lage & NOM & !PLU != 0) {
            (true, false) => 32,
            (false, true) => 4,
            _ => return,
        };
        if v > ab && self.verb(v) && !self.w(v).ist(art::INF) && self.w(v).pers & soll == 0 && self.w(v).pers & 36 != 0 && !self.anderer_taeter(ab, v, (v, v), self.w(v).pers) && !MENGEN.iter().any(|m| self.k(g.bis).ends_with(m)) {
            let neu = self.verb_zu(self.z(v), soll);
            self.fund(v, v, "person", format!("„{}“ passt nicht zu „{}“", self.z(v), self.wortlaut(g.ab, g.bis)), neu);
        }
    }

    /// "Er sagte, er sein krank", "sie haben an jenem Abend ..."
    fn er_sein(&mut self, ab: usize, bis: usize) {
        if ab < 3 || self.z(ab - 1) != "," || !matches!(self.k(ab), "er" | "es" | "ich") || bis < ab + 3 {
            return;
        }
        let sagt = (0..ab - 1).any(|j| self.klein(j) && ["sagt", "erklär", "behaupt", "meint", "glaubt", "dacht", "bericht", "versicher", "schrieb", "schreib", "erzähl", "gab", "antwort", "fürcht", "hofft", "beton", "rief"].iter().any(|x| self.k(j).starts_with(x)));
        let n = match self.k(ab + 1) {
            "sein" if self.hauptwort(ab + 2) == 0 && !self.s[ab + 2].gross() && self.gruppe(ab + 1, None, false).is_none() => "sei",
            "haben" => "habe",
            "werden" => "werde",
            "können" => "könne",
            "müssen" => "müsse",
            _ => return,
        };
        if sagt {
            let neu = format!("{} {n}", self.z(ab));
            self.fund(ab, ab + 1, "person", format!("„{}“ und „{}“ passen nicht zusammen", self.z(ab), self.z(ab + 1)), vec![neu]);
        }
    }

    /// "Wenn du mich gefragt haettest, habe ich dir alles erzaehlt"
    fn wunsch(&mut self, ab: usize, bis: usize) {
        // "Waere ich reich, kaufe ich ein Schiff"
        let voll = ab > 2 && self.nur_verb(ab) && !self.w(ab).ist(art::AUX | art::MOD | art::PRT | art::PA2 | art::INF) && self.w(ab).ist(art::PRS) && self.k(ab).ends_with('e') && self.k(ab + 1) == "ich";
        if ab < 3 || self.z(ab - 1) != "," || !voll && !matches!(self.k(ab), "habe" | "hast" | "hat" | "haben" | "bin" | "bist" | "ist" | "sind" | "werde" | "wirst" | "wird" | "werden") || (1..ab - 1).any(|j| self.z(j) == ",") {
            return;
        }
        let wenn = |j: usize| matches!(self.k(j), "wäre" | "wären" | "wärst" | "hätte" | "hätten" | "hättest" | "könnte" | "könnten");
        let vorn = self.s[0].anfang && (self.k(0) == "wenn" && wenn(ab - 2) || wenn(0) && (self.taeter(1) || self.k(1) == "sie" || self.k(1) == "es" || self.gruppe(1, None, false).is_some()));
        // "Wäre er nur hier, hat sie gedacht"
        if !vorn || self.z(bis) == "?" || (0..ab).any(|j| matches!(self.k(j), "doch" | "bloß") || self.k(j) == "nur" && self.k(0) != "wenn") || matches!(self.k(bis - 1), "gedacht" | "gesagt" | "gefragt" | "gemeint") {
            return;
        }
        if voll {
            let n = format!("{}te", self.k(ab).trim_end_matches('e'));
            let neu = if self.lex.genau(&n).is_some_and(|w| w.ist(art::PRT)) { vec![n] } else { vec![] };
            self.fund(ab, ab, "tense", "Die Bedingung davor ist nur gedacht, hier steht „würde“ oder die Möglichkeitsform".into(), neu);
            return;
        }
        let n = match self.k(ab) {
            "habe" | "hat" => "hätte",
            "hast" => "hättest",
            "haben" => "hätten",
            "bin" | "ist" => "wäre",
            "bist" => "wärst",
            "sind" => "wären",
            "wirst" => "würdest",
            "werden" => "würden",
            _ => "würde",
        };
        self.fund(ab, ab, "tense", format!("Die Bedingung davor ist nur gedacht, hier steht „{n}“"), vec![n.into()]);
    }

    /// "Ich nicht verstehe diese Frage"
    fn nicht_verb(&mut self, ab: usize, bis: usize) {
        if self.s[ab].anfang && self.taeter(ab) && matches!(self.k(ab + 1), "nicht" | "auch" | "immer" | "oft" | "gern" | "gerne" | "schon" | "jetzt" | "heute" | "nie") && self.verb(ab + 2) && !self.w(ab + 2).ist(art::PA2) && ab + 3 < bis {
            let neu = format!("{} {}", self.z(ab + 2), self.z(ab + 1));
            self.fund(ab + 1, ab + 2, "word_order", format!("Nach „{}“ steht zuerst das Verb", self.z(ab)), vec![neu]);
        }
    }

    /// "mehr zu schlafen und weniger Kaffee trinkt"
    fn zu_und(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        let Some(u) = (ab + 2..e).find(|&j| self.k(j) == "und") else { return };
        let vorher = self.w(u - 1).ist(art::EIZ) || self.k(u - 2) == "zu" && self.w(u - 1).ist(art::INF);
        // "auf das Fest zu verzichten und gleich schlafen gehen"
        if vorher && e > u + 2 && self.w(e).ist(art::INF) && !self.s[e].gross() && !self.w(e).ist(art::MOD | art::AUX | art::PA2) && self.k(e - 1) != "zu" && !self.person_da(u + 1, bis) && !(ab..e).any(|j| self.klein(j) && self.gebeugt(j) && !self.w(j).ist(art::INF)) && !self.glieder(u + 1, e).iter().any(|g| g.vor.is_none() && g.lage & NOM & PLU != 0) {
            let neu = self.mit_zu(self.k(e)).unwrap_or(format!("zu {}", self.z(e)));
            self.fund(e, e, "verb_form", "Auch nach „und“ steht hier „zu“ vor der Nennform".into(), vec![neu]);
            return;
        }
        if !vorher || e < u + 2 || !self.nur_verb(e) || self.w(e).ist(art::INF) || (ab..e).any(|j| self.klein(j) && self.gebeugt(j)) || self.person_da(u + 1, bis) {
            return;
        }
        if self.glieder(u + 1, e).iter().any(|g| g.vor.is_none() && g.lage & NOM != 0 && g.lage & AKK == 0) {
            return;
        }
        let neu = self.verb_als(self.k(e), art::INF).into_iter().map(|i| self.mit_zu(&i).unwrap_or(format!("zu {i}"))).collect();
        self.fund(e, e, "verb_form", format!("Nach „{}“ geht es mit „zu“ weiter", self.wortlaut(if self.w(u - 1).ist(art::EIZ) { u - 1 } else { u - 2 }, u - 1)), neu);
    }

    /// "Er sprach mit seinem Chef, ein sehr strenger Mann, ueber"
    fn apposition(&mut self, ab: usize, bis: usize) {
        if ab < 2 || self.z(ab - 1) != "," || !matches!(self.z(bis), "," | ".") {
            return;
        }
        let schluss = self.z(bis) == ".";
        let weiter = matches!(self.k(bis + 1), "und" | "aber") && self.nur_verb(bis + 2) || self.verb(bis + 1) || verhaelt(self.k(bis + 1)) != 0 || verschmolzen(self.k(bis + 1)) != 0;
        let Some(g) = self.gruppe(ab, None, false) else { return };
        let mut j = g.bis + 1;
        while let Some(h) = self.gruppe(j, None, false).filter(|h| h.bis < bis && h.lage & GEN != 0) {
            j = h.bis + 1;
        }
        // "der beste Fahrer im ganzen Tal": nur beim ersten Fall, "den Hut auf
        // dem Kopf" ist richtig
        if g.lage & AKK == 0 {
            while let Some(e) = self.verhaeltnis(j).filter(|&e| e < bis) {
                j = e + 1;
            }
        }
        let mut a = ab - 1;
        while a > 0 && self.z(a - 1) != "," && self.s[a - 1].wort {
            a -= 1;
        }
        let glieder = self.glieder(a, ab - 1);
        // "mit Karl, mein Onkel", "Wir trafen Frau Lindner, unserer Lehrerin"
        let n = ab - 2;
        let name = self.s[n].gross() && !self.s[n].anfang && (self.s[n].w.name != 0 || self.s[n].w.haupt == 0 && !self.s[n].t.ends_with("wagen"));
        let person = crate::valenz::MENSCHEN.contains(&self.k(g.bis));
        let verb = (a..ab - 1).any(|j| self.klein(j) && self.gebeugt(j));
        if schluss && !verb {
            return;
        }
        if name && (weiter || schluss && person) && j == bis && g.lage != 0 {
            let titel = matches!(self.k(n.wrapping_sub(1)), "frau" | "herrn" | "herr" | "onkel" | "tante" | "doktor");
            let mut p = if titel { n.wrapping_sub(2) } else { n.wrapping_sub(1) };
            // "gegen Anton Weiss, der Meister"
            if !titel && p < n && self.s[p].wort && self.s[p].gross() && (self.s[p].w.name != 0 || self.s[p].w.haupt == 0) {
                p = p.wrapping_sub(1);
            }
            // "Sie heiratete Paul, der Sohn des Muellers"
            let direkt = p == a + 1 && self.taeter(a) && self.nur_verb(p);
            let fall = match verhaelt(self.k(p)) {
                f if f == DAT || f == AKK => f,
                0 if direkt && nur_wen(self.k(p)) => AKK,
                0 if direkt && crate::verb::WEM.iter().any(|x| self.k(p).starts_with(x)) => DAT,
                0 if weiter && (a..n).any(|j| nur_wen(self.k(j)) && self.klein(j)) && !(a..n).any(|j| self.w(j).ist(art::PRP)) && g.lage & (NOM | AKK) == 0 => AKK,
                _ => return,
            };
            if faelle(fall) & faelle(g.lage) == 0 {
                let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, fall);
                self.fund(g.ab, g.bis, "agreement", format!("Der Einschub steht im selben Fall wie „{}“", self.z(n)), neu);
            }
            return;
        }
        let Some(d) = glieder.last().filter(|d| d.bis + 2 == ab) else { return };
        let beide = person || crate::valenz::MENSCHEN.contains(&self.k(d.bis));
        if schluss && !(d.vor.is_some() && beide) {
            return;
        }
        // "Alle waren im Garten, der Vater, die Mutter"
        if !weiter && !schluss || j != bis || g.lage == 0 || d.lage == 0 || self.fremd(&g) || self.zeitwort(d.bis) || d.ab == d.bis && d.vor.is_none() {
            return;
        }
        let mut soll = d.lage;
        if let Some(p) = d.vor {
            soll &= if verschmolzen(self.k(p)) != 0 { ALLES } else { verhaelt(self.k(p)) };
        }
        // "bat den Mann, dem Kind, das weinte, zu helfen"
        let zu = (bis..self.s.len()).any(|j| self.k(j) == "zu" || self.w(j).ist(art::EIZ));
        if soll == 0 || zu || faelle(soll) & faelle(g.lage) != 0 || d.vor.is_none() && soll & NOM != 0 {
            return;
        }
        let fall = [AKK, DAT, GEN].into_iter().filter(|f| soll & f != 0).fold(0, |a, f| a | f);
        let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, fall);
        self.fund(g.ab, g.bis, "agreement", format!("Der Einschub steht im selben Fall wie „{}“", self.wortlaut(d.ab, d.bis)), neu);
    }

    /// "Am Abend ich ging", "Letzten Sommer wir fuhren"
    fn vorfeld(&mut self, ab: usize, bis: usize) {
        if !self.s[ab].anfang || ab > 0 && !matches!(self.z(ab - 1), "„" | "»" | "–" | "“" | "." | "!" | "?") {
            return;
        }
        let glieder = self.glieder(ab, bis);
        let Some(g) = glieder.first().filter(|g| g.ab <= ab + 1) else { return };
        let vorn = g.vor == Some(ab) || g.ab == ab && g.vor.is_none() && self.zeitwort(g.bis) && g.ab != g.bis && g.lage & (AKK | GEN) != 0 && g.lage & NOM == 0;
        let mut w = g.bis + 1;
        for h in &glieder[1..] {
            if h.vor.unwrap_or(h.ab) != w || h.vor.is_none() && h.lage & GEN == 0 {
                break;
            }
            w = h.bis + 1;
        }
        if vorn && self.taeter(w) && self.verb(w + 1) && w + 2 < bis && !self.gebeugt(bis - 1) {
            let neu = format!("{} {}", self.z(w + 1), self.z(w));
            self.fund(w, w + 1, "word_order", format!("Nach „{}“ steht zuerst das Verb", self.wortlaut(ab, w - 1)), vec![neu]);
        }
    }

    /// "Hier gibt es ein alter Brunnen"
    fn es_gibt(&mut self, ab: usize, bis: usize) {
        let Some(v) = (ab..bis).find(|&j| matches!(self.k(j), "gibt" | "gab" | "gäbe") && (self.k(j + 1) == "es" || j > ab && self.k(j - 1) == "es")) else { return };
        let hit = self.glieder(v + 1, bis).into_iter().find(|g| g.vor.is_none() && g.ab != g.bis && g.lage != 0 && g.lage & !(NOM & !PLU) == 0 && !self.s.get(g.bis + 1).is_some_and(|x| x.wort && x.gross()));
        if let Some(g) = hit {
            let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, AKK & !PLU);
            self.fund(g.ab, g.bis, "object", "Nach „es gibt“ steht der Akkusativ (wen?)".into(), neu);
        }
    }

    /// "vor einen Monat", "in zwei Tage"
    fn zeit_davor(&mut self, ab: usize, bis: usize) {
        for j in ab..bis.saturating_sub(2) {
            if !self.klein(j) {
                continue;
            }
            let p = self.k(j);
            if p == "vor" && matches!(self.k(j + 1), "einen" | "ein") && matches!(self.z(j + 2), "Monat" | "Jahr" | "Augenblick" | "Moment" | "Tag") {
                let t = format!("{} einem {}", self.z(j), self.z(j + 2));
                self.fund(j, j + 2, "case", "Nach „vor“ steht bei der Zeit der Dativ (wem?)".into(), vec![t]);
                return;
            }
            if p == "in" && self.w(j + 1).ist(art::ZAL) && self.w(j + 1).begl == 0 && matches!(self.z(j + 2), "Tage" | "Jahre" | "Monate") && self.grenze(j + 3) {
                let t = format!("{}n", self.wortlaut(j, j + 2));
                self.fund(j, j + 2, "case", "Nach „in“ steht bei der Zeit der Dativ (wem?)".into(), vec![t]);
                return;
            }
        }
    }

    /// "Du brauchst dich nicht entschuldigen", "Er muss zu arbeiten",
    /// "Er versuchte die Tuer oeffnen"
    fn nennform(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        let w = self.w(e);
        self.nach_kann(ab, bis);
        if self.schon(ab, bis) || self.s[e].gross() || !w.ist(art::INF) || w.ist(art::PA2) || w.eigenschaft() || bis < ab + 3 {
            return;
        }
        if self.k(e - 1) == "an" && (ab..e).any(|j| matches!(self.k(j), "fängt" | "fing" | "fingen" | "fangen" | "fange")) {
            let neu = vec![format!("zu {}", self.z(e))];
            self.fund(e, e, "verb_form", "Nach „anfangen“ steht „zu“ vor der Nennform".into(), neu);
            return;
        }
        let finit: Vec<usize> = (ab..e).filter(|&j| self.klein(j) && self.w(j).pers != 0 && !self.w(j).eigenschaft() && self.w(j).begl == 0 && !matches!(self.k(j), "sein" | "seine")).collect();
        let [f] = finit[..] else { return };
        let andere = (f + 1..e).any(|j| self.klein(j) && (self.w(j).ist(art::INF | art::EIZ | art::PA2) && self.w(j).begl == 0) || NEBENSATZ.contains(&self.k(j)));
        if andere {
            return;
        }
        let k = self.k(f);
        let zu = self.k(e - 1) == "zu";
        if zu && self.w(f).ist(art::MOD) && !k.starts_with("brauch") && !k.starts_with("lass") && !k.starts_with("lies") && !k.starts_with("ließ") && !k.starts_with("läss") && e > f + 2 && !matches!(self.k(e), "sein" | "bleiben" | "haben") && !self.w(e - 2).ist(art::ADV) {
            let neu = vec![self.z(e).to_string()];
            self.fund(e - 1, e, "verb_form", format!("Nach „{}“ steht die Nennform ohne „zu“", self.z(f)), neu);
            return;
        }
        if (ab..bis).any(|j| self.k(j) == "zu") {
            return;
        }
        let brauchen = k.starts_with("brauch") && (f..e).any(|j| matches!(self.k(j), "nicht" | "nur" | "bloß" | "kaum" | "nie" | "niemand" | "nichts") || self.k(j).starts_with("kein"));
        if brauchen || VERSUCHT.contains(&k) && (f > ab && (self.taeter(f - 1) || self.hauptwort(f - 1) != 0) || self.taeter(f + 1)) {
            let neu = vec![self.mit_zu(self.k(e)).unwrap_or(format!("zu {}", self.z(e)))];
            self.fund(e, e, "verb_form", format!("Nach „{}“ fehlt vor der Nennform „zu“", self.z(f)), neu);
        }
    }

    /// "musste ich bis spaet gearbeitet", "Ich moechte lernen Deutsch"
    fn nach_kann(&mut self, ab: usize, bis: usize) {
        // "Ich wuerde gern mitgekommen"
        let l = bis - 1;
        if let Some(m) = (ab..l).find(|&j| matches!(self.k(j), "würde" | "würdest" | "würden")).filter(|&m| (self.taeter(m + 1) || m > ab && self.taeter(m - 1)) && l > m + 1) {
            if (self.w(l).ist(art::PA2) || !self.s[l].bekannt) && !self.w(l).ist(art::INF) && !self.s[l].gross() && GEHT_MIT_SEIN.iter().any(|x| self.k(l).ends_with(x)) && self.k(l) != "worden" && self.k(l) != "gefolgt" {
                let neu = self.nennform_zu(self.k(l));
                if !neu.is_empty() {
                    self.fund(l, l, "verb_form", format!("Nach „{}“ steht hier die Nennform („machen“)", self.z(m)), neu);
                    return;
                }
            }
        }
        let modal = |j: usize| self.klein(j) && self.w(j).pers != 0 && self.w(j).begl == 0 && ["kann", "konnt", "könn", "muss", "müss", "soll", "will", "woll", "darf", "durft", "dürf", "möcht"].iter().any(|x| self.k(j).starts_with(x));
        let Some(m) = (ab..bis).find(|&j| modal(j)) else { return };
        let e = bis - 1;
        let wer = self.taeter(m + 1) || m > ab && self.taeter(m - 1) || self.gruppe(ab, None, false).is_some_and(|g| g.bis + 1 == m && g.lage & NOM != 0);
        let verben = (ab..bis).filter(|&j| j != m && self.klein(j) && self.w(j).begl == 0 && !self.w(j).eigenschaft() && (self.w(j).pers != 0 || self.w(j).ist(art::INF | art::PA2 | art::EIZ | art::AUX))).count();
        if !wer || verben != 1 || NEBENSATZ.contains(&self.k(ab)) && self.k(ab) != "aber" {
            return;
        }
        let w = self.w(e);
        if e > m + 1 && w.ist(art::PA2) && !w.ist(art::INF) && w.pers == 0 && !self.s[e].gross() && !w.eigenschaft() && self.k(e).contains("ge") {
            let (vorn, rest) = self.k(e).split_once("ge").unwrap();
            let st = rest.strip_suffix("et").or_else(|| rest.strip_suffix('t')).unwrap_or(rest);
            let neu = [format!("{vorn}{st}en"), format!("{vorn}{st}n"), format!("{vorn}{rest}")].into_iter().filter(|n| self.lex.genau(n).is_some_and(|w| w.ist(art::INF))).take(1).collect::<Vec<_>>();
            let neu = if neu.is_empty() { self.nennform_zu(self.k(e)) } else { neu };
            self.fund(e, e, "verb_form", format!("Nach „{}“ steht hier die Nennform („machen“)", self.z(m)), neu);
            return;
        }
        // "Ich moechte lernen Deutsch in einem Kurs"
        let i = if self.taeter(m + 1) { m + 2 } else { m + 1 };
        if i + 1 < bis && self.w(i).ist(art::INF) && self.w(i).begl == 0 && !self.s[i].gross() && !self.w(i).ist(art::AUX) && self.s[ab].anfang {
            let wen = self.hauptwort(i + 1) & AKK != 0 || self.gruppe(i + 1, None, false).is_some_and(|g| g.bis < bis && g.lage & AKK != 0 && g.lage & (DAT | GEN) == 0 && !self.zeitwort(g.bis));
            if wen {
                let neu = format!("{} {}", self.wortlaut(i + 1, e), self.z(i));
                self.fund(i, e, "word_order", format!("„{}“ steht am Ende", self.z(i)), vec![neu]);
            }
        }
    }

    /// "Alle hat gelacht", "Niemand haben es gesehen", "Viele glaubt das"
    fn alle_hat(&mut self, ab: usize, bis: usize) {
        if !self.s[ab].anfang || !self.verb(ab + 1) || self.w(ab + 1).ist(art::INF) && (!self.w(ab + 1).ist(art::AUX) || bis < ab + 4) {
            return;
        }
        let (a, v) = (self.k(ab), ab + 1);
        let p = self.w(v).pers;
        let soll = match a {
            "alle" | "viele" | "manche" | "einige" | "beide" | "wenige" | "mehrere" if p & 32 == 0 && p & 4 != 0 && !(a == "alle" && SEIN.contains(&self.k(v))) => 32,
            "jeder" | "niemand" | "jemand" | "keiner" | "wer" | "nichts" | "alles" | "etwas" | "man" if p & 4 == 0 && !(ab + 2..bis).any(|j| self.gebeugt(j) && !self.w(j).ist(art::PA2)) => 4,
            _ => return,
        };
        // "Alle Fragen", "Viele sah er": wer es tut, steht dahinter
        if self.anderer_taeter(v + 1, bis, (v, v), p) || self.w(v).ist(art::IMP) && soll == 4 && a == "alles" {
            return;
        }
        let neu = self.verb_zu(self.z(v), soll).into_iter().map(|n| format!("{} {n}", self.z(ab))).collect();
        self.fund(ab, v, "person", format!("„{}“ und „{}“ passen nicht zusammen", self.z(ab), self.z(v)), neu);
    }

    /// "Das Haus ist alte."
    fn gebeugt_nach_ist(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        if e < ab + 2 || self.s[e].gross() || !matches!(self.z(bis), "." | "," | "!" | "und") || self.w(e).pers != 0 || !self.w(e).eigenschaft() || self.w(e).ist(art::PRD | art::ADV | art::ZAL) || self.w(e).begl != 0 {
            return;
        }
        let v = if matches!(self.k(e - 1), "sehr" | "ganz" | "zu" | "so" | "schon" | "wieder" | "nicht" | "immer" | "noch") { e - 2 } else { e - 1 };
        if v <= ab || !SEIN.contains(&self.k(v)) || ABGELEHNT.iter().any(|x| self.k(e).starts_with(x)) {
            return;
        }
        // davor steht, wer es ist: "Das Haus", "Er"
        let wer = self.gruppe(ab, None, false).is_some_and(|g| g.bis + 1 == v && g.lage & NOM != 0) || v == ab + 1 && matches!(self.k(ab), "er" | "sie" | "es" | "ich" | "du" | "wir");
        let k = self.k(e);
        let kurz = ["es", "er", "en", "e"].iter().filter_map(|x| k.strip_suffix(x)).find(|n| n.len() > 2 && self.lex.genau(n).is_some_and(|x| x.ist(art::PRD)));
        // "Meine Schuhe sind schwarze, und ...": gemeint sind Schuhe
        if let Some(n) = kurz.filter(|_| wer && !k.ends_with("ste") && !k.ends_with("sten")) {
            let neu = vec![n.to_string()];
            self.fund(e, e, "agreement", format!("Nach „{}“ steht die Grundform", self.z(v)), neu);
        }
    }

    /// "Als es dunkel wurde, gingen der Mann nach Hause"
    fn nach_nebensatz(&mut self, ab: usize, bis: usize) {
        if ab < 3 || self.z(ab - 1) != "," || !self.s[0].anfang || !matches!(self.k(0), "als" | "nachdem" | "weil" | "wenn" | "während" | "bevor" | "sobald" | "obwohl" | "da" | "seit" | "bis" | "damit" | "falls") || !self.verb(ab) || (1..ab - 1).any(|j| self.z(j) == ",") || !self.gebeugt(ab - 2) {
            return;
        }
        let p = self.w(ab).pers;
        let Some(g) = self.gruppe(ab + 1, None, false).filter(|g| g.bis < bis && g.lage & NOM != 0) else { return };
        if self.fremd(&g) || matches!(self.z(bis), "und" | "sowie" | "oder") && g.bis + 1 == bis || MENGEN.iter().any(|m| self.k(g.bis).ends_with(m)) {
            return;
        }
        let n = g.lage & NOM;
        let soll = match (n & PLU != 0, n & !PLU != 0) {
            (true, false) => 32,
            (false, true) => 4,
            _ => return,
        };
        if p & soll == 0 && !self.w(ab).ist(art::IMP) && !self.anderer_taeter(g.bis + 1, bis, (ab, ab), p) && !(ab + 1..bis).any(|j| self.gebeugt(j)) && !self.aufzaehlt(g.bis + 1) {
            let grund = format!("„{}“ und „{}“ passen nicht zusammen", self.wortlaut(g.ab, g.bis), self.z(ab));
            let rest = self.wortlaut(g.ab, g.bis).to_string();
            let neu = self.verb_zu(self.z(ab), soll).into_iter().map(|f| format!("{f} {rest}")).collect();
            self.fund(ab, g.bis, "person", grund, neu);
        }
    }

    /// Folgt noch jemand: "kamen der Mann, die Frau und das Kind"
    fn aufzaehlt(&self, i: usize) -> bool {
        let ende = (i..self.s.len()).find(|&j| !self.s[j].wort || matches!(self.k(j), "und" | "oder")).unwrap_or(i);
        matches!(self.z(ende), "," | "und" | "oder") && self.gruppe(ende + 1, None, false).is_some()
    }
}
