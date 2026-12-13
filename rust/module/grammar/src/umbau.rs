//! Was stehen bleibt, wenn man einen Satz nur halb umschreibt: ein Verb zu
//! viel, eine Wortfolge doppelt, der Taeter vergessen, "und" am falschen Platz.
use crate::formen::*;
use crate::regeln::*;

/// Danach geht es nach dem Komma mit "zu" weiter
const MIT_ZU: &[&str] = &["versuch", "vergess", "vergaß", "beschloss", "beschließ", "bat", "bitte", "verboten", "verbot", "erlaub", "hoff", "plan", "wag", "weiger", "entschied", "entschloss", "schaffte", "geschafft", "gelang", "gelung", "begann", "befahl", "befohlen", "empfahl", "empfehl", "empfohlen", "versprach", "versproch", "versprich", "riet", "geraten", "leicht", "schwer", "wichtig", "nötig", "möglich", "unmöglich", "lust", "angst", "mut", "recht", "chance", "gelegenheit", "wunsch", "idee", "absicht", "aufgabe", "bereit", "aufgehört", "gezwungen"];
/// Das tut jemand; ein Ding tut es nicht
const MAN_TUT: &[&str] = &["reparieren", "renovieren", "verkaufen", "abreißen", "eröffnen", "bauen", "streichen", "überprüfen", "ersetzen", "austauschen", "veröffentlichen", "versteigern", "erneuern"];
/// "Tag fuer Tag fuer", "immer und immer"
const BINDET: &[&str] = &["für", "um", "und", "zu", "an", "nach", "auf", "oder", "in", "von"];

impl Satz<'_> {
    pub fn umbau(&mut self, ab: usize, bis: usize) {
        for pruefe in [Self::folge, Self::zwei_verben, Self::und_verb_danach, Self::selbes_verb, Self::niemand_da, Self::falsche_person, Self::zu_nach_komma, Self::mittelwort_und, Self::wunsch_danach] {
            pruefe(self, ab, bis);
            if self.schon(ab, bis) {
                return;
            }
        }
    }

    /// "ein neues ein neues Wohnviertel"
    fn folge(&mut self, ab: usize, bis: usize) {
        for n in [3, 2] {
            for i in ab..bis.saturating_sub(2 * n - 1) {
                let gleich = (0..n).all(|j| self.k(i + j) == self.k(i + n + j));
                let redensart = (0..n).any(|j| BINDET.contains(&self.k(i + j)) || SEIN.contains(&self.k(i + j))) || i > ab && SEIN.contains(&self.k(i - 1));
                if gleich && !redensart && (0..n).any(|j| self.klein(i + j)) && self.k(i) != self.k(i + 1) {
                    let neu = vec![self.wortlaut(i, i + n - 1).to_string()];
                    self.fund(i, i + 2 * n - 1, "repeat", format!("„{}“ steht zweimal da", self.wortlaut(i + n, i + 2 * n - 1)), neu);
                    return;
                }
            }
        }
    }

    /// Ein gebeugtes Verb und sonst nichts
    fn festes_verb(&self, j: usize) -> bool {
        self.verb(j) && !self.s[j].gross() && self.w(j).begl == 0 && !self.w(j).ist(art::PA2 | art::INF) && !self.w(j).eigenschaft() && !matches!(self.k(j), "sei" | "seien")
    }

    /// "Wegen des Regens fiel wurde das Spiel", "und zog ging hinaus",
    /// "erreichten wir kamen wir"
    fn zwei_verben(&mut self, ab: usize, bis: usize) {
        for v in ab + 1..bis.saturating_sub(2) {
            let finit = |j: usize| self.klein(j) && self.w(j).pers != 0 && self.w(j).begl == 0;
            if !finit(v) {
                continue;
            }
            let neben = self.k(v) != "gäbe" && !(self.k(v + 1).ends_with('e') && self.s[v + 2].gross()) && self.festes_verb(v) && self.festes_verb(v + 1) && self.w(v).pers & self.w(v + 1).pers != 0;
            let nach_und = self.k(v - 1) == "und" && !(ab..v - 1).any(|j| NEBENSATZ.contains(&self.k(j)));
            let vorfeld = self.s[ab].anfang && verhaelt(self.k(ab)) != 0 && self.glieder(ab, bis).first().is_some_and(|g| g.vor == Some(ab) && g.bis + 1 == v) && self.gruppe(v + 2, None, false).is_some_and(|g| g.lage & NOM != 0);
            if neben && (nach_und || vorfeld) {
                let neu = vec![self.z(v + 1).to_string(), self.z(v).to_string()];
                self.fund(v, v + 1, "repeat", "Hier stehen zwei Verben, eins gehört weg".into(), neu);
                return;
            }
            let wer = matches!(self.k(v + 1), "ich" | "du" | "er" | "wir" | "man" | "sie" | "es");
            if self.s[ab].anfang && wer && v + 3 < bis && finit(v + 2) && !["glaub", "denk", "mein", "find", "sag"].iter().any(|x| self.k(v).starts_with(x)) && self.k(v + 3) == self.k(v + 1) {
                let neu = vec![self.wortlaut(v + 2, v + 3).to_string(), self.wortlaut(v, v + 1).to_string()];
                self.fund(v, v + 3, "repeat", "Verb und Fürwort stehen doppelt da".into(), neu);
                return;
            }
        }
    }

    /// "Der Fremde, der in der Ecke sass, und stand ploetzlich auf"
    fn und_verb_danach(&mut self, ab: usize, bis: usize) {
        if ab < 5 || self.z(ab - 1) != "," || self.k(ab) != "und" || ab + 2 >= bis || !self.festes_verb(ab + 1) {
            return;
        }
        let Some(g) = self.gruppe(0, None, false).filter(|g| g.lage & NOM != 0 && self.z(g.bis + 1) == ",") else { return };
        let rel = matches!(self.k(g.bis + 2), "der" | "die" | "das" | "den" | "dem" | "dessen" | "deren") && self.gebeugt(ab - 2) && !(g.bis + 2..ab - 1).any(|j| self.z(j) == ",");
        if rel {
            let neu = vec![self.z(ab + 1).to_string()];
            self.fund(ab, ab + 1, "repeat", format!("„{}“ hat hier noch kein Verb, „und“ gehört weg", self.wortlaut(g.ab, g.bis)), neu);
        }
    }

    /// "stehe ich Ihnen gern zur Verfuegung stehen"
    fn selbes_verb(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        if bis < ab + 4 || self.s[e].gross() || !self.w(e).ist(art::INF) || self.w(e).ist(art::AUX | art::MOD) || (ab..bis).any(|j| matches!(self.k(j), "und" | "oder" | "zu" | "als" | "wie") || NEBENSATZ.contains(&self.k(j))) {
            return;
        }
        let Some(v) = (ab..e).find(|&j| self.klein(j) && self.nur_verb(j)) else { return };
        let vorn = v <= ab + 1 || self.gruppe(ab, None, false).is_some_and(|g| g.bis + 1 == v);
        if vorn && e > v + 2 && self.verb_als(self.k(v), art::INF).first().is_some_and(|i| i == self.k(e)) && !(v + 1..e).any(|j| self.klein(j) && self.nur_verb(j)) {
            self.fund(e, e, "repeat", format!("„{}“ steht schon vorn im Satz", self.z(v)), vec![]);
        }
    }

    /// "Morgen fahren nach Berlin."
    fn niemand_da(&mut self, ab: usize, bis: usize) {
        if !self.s[ab].anfang || !matches!(self.k(ab), "morgen" | "heute" | "gestern" | "dann" | "danach" | "später" | "abends" | "trotzdem" | "deshalb") || !matches!(self.z(bis), "." | "!") || bis < ab + 4 {
            return;
        }
        let v = ab + 1;
        if !self.nur_verb(v) || self.s[v].gross() || self.w(v).ist(art::PA2 | art::AUX | art::MOD) || self.w(v).pers & 32 == 0 {
            return;
        }
        // nur Verhaeltniswoerter mit dem, was dazugehoert
        let mut j = v + 1;
        while let Some(e) = self.verhaeltnis(j).filter(|&e| e < bis) {
            j = e + 1;
        }
        if j == bis {
            let neu = vec![format!("{} wir", self.z(v)), format!("{} sie", self.z(v))];
            self.fund(v, v, "subject", "Hier fehlt, wer es tut".into(), neu);
        }
    }

    /// "Unser Nachbar, ein Rentner aus Bremen, lasst das Radio laufen",
    /// "Sie meinte, das seien nicht schlimm", "um ich die Pruefung bestehe"
    fn falsche_person(&mut self, ab: usize, bis: usize) {
        // "Ihr habe alles gewusst"
        if self.s[ab].anfang && self.k(ab) == "ihr" && matches!(self.k(ab + 1), "habe" | "haben" | "hat" | "bin" | "ist" | "wird" | "werde") && !self.person_da(ab + 1, bis) && self.w(bis - 1).ist(art::PA2) && bis > ab + 3 && !self.glieder(ab + 2, bis).iter().any(|g| g.vor.is_none() && g.lage & NOM != 0) && !(ab + 2..bis).any(|j| matches!(self.k(j), "das" | "nichts" | "niemand" | "keiner" | "was")) {
            let neu = self.verb_zu(self.z(ab + 1), 16);
            self.fund(ab, ab + 1, "person", format!("„Ihr“ und „{}“ passen nicht zusammen", self.z(ab + 1)), neu.into_iter().map(|n| format!("{} {n}", self.z(ab))).collect());
            return;
        }
        if ab < 2 || self.z(ab - 1) != "," {
            return;
        }
        if self.k(ab) == "um" && self.taeter(ab + 1) && self.gebeugt(bis - 1) {
            self.fund(ab, ab, "mixup", "Mit „ich“, „er“ … steht hier „damit“".into(), vec!["damit".into()]);
            return;
        }
        if matches!(self.k(ab), "das" | "es") && self.k(ab + 1) == "seien" && !(ab + 2..bis).any(|j| self.s[j].gross() || matches!(self.k(j), "alle" | "alles" | "die" | "beide" | "zwei" | "drei")) {
            let neu = vec![format!("{} sei", self.z(ab))];
            self.fund(ab, ab + 1, "person", format!("„{}“ und „seien“ passen nicht zusammen", self.z(ab)), neu);
            return;
        }
        if ab < 4 || !self.gebeugt(ab) || self.w(ab).pers != 16 || self.s.iter().any(|x| matches!(x.klein.as_str(), "ihr" | "euch")) {
            return;
        }
        let Some(g) = self.gruppe(0, None, false).filter(|g| g.lage & !(NOM & !PLU) == 0 && g.lage != 0 && self.z(g.bis + 1) == ",") else { return };
        if (g.bis + 2..ab - 1).any(|j| self.z(j) == ",") {
            return;
        }
        let neu = if self.k(ab) == "lasst" { vec!["lässt".into()] } else { self.verb_zu(self.z(ab), 4) };
        self.fund(ab, ab, "person", format!("„{}“ passt nicht zu „{}“", self.z(ab), self.wortlaut(g.ab, g.bis)), neu);
    }

    /// "Ich habe vergessen, dich anrufen", "Es ist verboten, hier Fussball
    /// spielen", "bittet alle, den Beitrag bis Ende Maerz ueberweisen"
    fn zu_nach_komma(&mut self, ab: usize, bis: usize) {
        let e = bis - 1;
        if ab < 3 || self.z(ab - 1) != "," || e <= ab || !matches!(self.z(bis), "." | "," | "!" | "?") || self.s[e].gross() {
            return;
        }
        let w = self.w(e);
        if !w.ist(art::INF) || w.ist(art::PA2 | art::AUX | art::MOD) || w.eigenschaft() || w.begl != 0 || NEBENSATZ.contains(&self.k(ab)) || matches!(self.k(ab), "und" | "oder" | "sondern" | "wie" | "als" | "wo" | "um" | "dann" | "sonst" | "so") {
            return;
        }
        let stoert = |j: usize| {
            let w = self.w(j);
            self.klein(j) && w.begl == 0 && !w.eigenschaft() && (w.pers != 0 || w.ist(art::INF | art::EIZ | art::PA2)) || matches!(self.k(j), "zu" | "und" | "oder" | "ich" | "du" | "er" | "wir" | "man" | "sie" | "alle" | "die" | "wer" | "was" | "wen" | "wem")
        };
        if (ab..e).any(stoert) || self.glieder(ab, e).iter().any(|g| g.vor.is_none() && g.lage & NOM & PLU != 0 && !self.zeitwort(g.bis)) {
            return;
        }
        let mut a = ab - 1;
        while a > 0 && self.s[a - 1].wort {
            a -= 1;
        }
        // "Er will essen, hier schlafen"
        let will = |j: usize| self.klein(j) && (self.w(j).ist(art::MOD) && self.w(j).pers != 0 || matches!(self.k(j), "wird" | "werden" | "wurde" | "würde" | "lassen" | "ließ" | "lässt" | "sehen" | "sah" | "hörte") || j + 2 == ab && (self.w(j).ist(art::INF) && !self.w(j).ist(art::PA2) || self.w(j).ist(art::EIZ)));
        let mit = (a..ab - 1).any(|j| MIT_ZU.iter().any(|x| self.k(j).starts_with(x)));
        if mit && !(a..ab - 1).any(will) {
            let neu = vec![self.mit_zu(self.k(e)).unwrap_or(format!("zu {}", self.z(e)))];
            self.fund(e, e, "verb_form", "Vor der Nennform fehlt „zu“".into(), neu);
        }
    }

    /// "muessen unterschreiben und verschickt werden", "Du haettest Bescheid
    /// sagst koennen", "Er liess sich nicht gestoert", "Das Dach wird morgen
    /// reparieren", "Sie laesst dich herzlich zu gruessen"
    fn mittelwort_und(&mut self, ab: usize, bis: usize) {
        let nur_inf = |j: usize| !self.s[j].gross() && self.w(j).ist(art::INF) && !self.w(j).ist(art::PA2 | art::AUX | art::MOD) && self.w(j).begl == 0 && !self.w(j).eigenschaft();
        let nur_pa2 = |j: usize| !self.s[j].gross() && self.w(j).ist(art::PA2) && !self.w(j).ist(art::INF);
        for u in ab + 2..bis.saturating_sub(2) {
            if self.k(u) == "und" && nur_inf(u - 1) && nur_pa2(u + 1) && self.k(u - 2) != "zu" && (self.k(u + 2) == "werden" && u + 3 == bis || self.k(u + 2) == "worden") {
                let neu = self.mittelwort(self.k(u - 1));
                if !neu.is_empty() {
                    self.fund(u - 1, u - 1, "verb_form", format!("Vor „und {} {}“ steht hier auch das Mittelwort", self.z(u + 1), self.z(u + 2)), neu);
                }
                return;
            }
        }
        // bis zum naechsten "und"
        let b = (ab + 2..bis).find(|&j| matches!(self.k(j), "und" | "aber" | "oder")).unwrap_or(bis);
        let e = b - 1;
        if b < ab + 3 {
            return;
        }
        if matches!(self.k(e), "können" | "müssen" | "sollen" | "dürfen" | "wollen") && self.nur_verb(e - 1) && !self.w(e - 1).ist(art::INF | art::PA2 | art::AUX | art::MOD) && (ab..e - 1).any(|j| self.w(j).ist(art::AUX) && self.w(j).pers != 0) {
            let neu = self.verb_als(self.k(e - 1), art::INF);
            self.fund(e - 1, e - 1, "verb_form", format!("Vor „{}“ steht die Nennform („machen“)", self.z(e)), neu);
            return;
        }
        if let Some(f) = (ab..e).find(|&j| matches!(self.k(j), "ließ" | "lässt" | "ließen" | "lasse")) {
            let dich = (f + 1..e).any(|j| matches!(self.k(j), "dich" | "mich" | "ihn" | "euch" | "uns"));
            // (auch bei "sehen")
            if self.k(e - 1) == "zu" && self.w(e).ist(art::INF) && dich && !matches!(self.k(e), "wünschen" | "sein" | "tun") && e > f + 2 {
                let neu = vec![self.z(e).to_string()];
                self.fund(e - 1, e, "verb_form", format!("Nach „{}“ steht die Nennform ohne „zu“", self.z(f)), neu);
                return;
            }
            if matches!(self.k(f + 1), "sich" | "mich" | "dich") && nur_pa2(e) && self.w(e).pers == 0 && !self.glieder(f + 1, e).iter().any(|g| g.vor.is_none()) {
                let neu = self.nennform_zu(self.k(e));
                if !neu.is_empty() {
                    self.fund(e, e, "verb_form", format!("Nach „{} {}“ steht die Nennform („machen“)", self.z(f), self.z(f + 1)), neu);
                }
                return;
            }
        }
        // "Wir sahen die Kinder auf dem Eis zu tanzen"
        if let Some(f) = (ab..e).find(|&j| matches!(self.k(j), "sah" | "sahen" | "sieht" | "sehe" | "sehen" | "hörte" | "hörten" | "höre" | "hört")) {
            let wen = self.glieder(f + 1, e).into_iter().find(|g| g.vor.is_none() && g.ab != g.bis && g.lage & AKK != 0);
            if self.k(e - 1) == "zu" && self.w(e).ist(art::INF) && b == bis && !matches!(self.k(e), "sein" | "haben" | "tun") && wen.is_some_and(|g| crate::valenz::MENSCHEN.contains(&self.k(g.bis))) && !(f..e).any(|j| matches!(self.k(j), "auf" | "ab" | "nicht" | "kein" | "keine") && self.gruppe(j + 1, None, false).is_none()) {
                let neu = vec![self.z(e).to_string()];
                self.fund(e - 1, e, "verb_form", format!("Nach „{}“ steht die Nennform ohne „zu“", self.z(f)), neu);
                return;
            }
        }
        // "Das Dach wird morgen reparieren"
        if MAN_TUT.contains(&self.k(e)) && self.s[ab].anfang && b == bis {
            let ding = self.gruppe(ab, None, false).filter(|g| g.lage & NOM != 0 && matches!(self.k(g.bis + 1), "wird" | "werden") && !crate::valenz::MENSCHEN.contains(&self.k(g.bis)) && !self.k(g.bis).ends_with("er") && !self.k(g.bis).ends_with("ma"));
            if let Some(g) = ding {
                let sonst = (g.bis + 2..e).any(|j| self.w(j).ist(art::PER | art::STV) || self.hauptwort(j) != 0 && !self.zeitwort(j));
                let neu = self.mittelwort(self.k(e));
                if !sonst && !neu.is_empty() {
                    self.fund(e, e, "verb_form", format!("Das tut jemand anders: nach „{}“ steht hier das Mittelwort", self.z(g.bis + 1)), neu);
                }
            }
            return;
        }
        // "Wir haben gegessen schon"
        if b == bis && e >= ab + 3 && matches!(self.k(e), "schon" | "bereits" | "nicht") && nur_pa2(e - 1) && self.s[ab].anfang && self.k(e - 2).starts_with("ha") && self.w(e - 2).ist(art::AUX) && self.taeter(e - 3) {
            let neu = vec![format!("{} {}", self.z(e), self.z(e - 1))];
            self.fund(e - 1, e, "word_order", format!("„{}“ steht am Ende", self.z(e - 1)), neu);
        }
    }

    /// "Er wuenschte, er hat mehr Zeit"
    fn wunsch_danach(&mut self, ab: usize, bis: usize) {
        if ab < 3 || self.z(ab - 1) != "," || !matches!(self.k(ab - 2), "wünschte" | "wünschten") || !(self.taeter(ab) || self.k(ab) == "es") || bis < ab + 3 {
            return;
        }
        let n = match self.k(ab + 1) {
            "habe" | "hat" => "hätte",
            "haben" => "hätten",
            "bin" | "ist" => "wäre",
            "sind" => "wären",
            "kann" => "könnte",
            "können" => "könnten",
            _ => return,
        };
        self.fund(ab + 1, ab + 1, "tense", format!("Der Wunsch ist nur gedacht, hier steht „{n}“"), vec![n.into()]);
    }
}
