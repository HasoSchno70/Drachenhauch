//! Was leicht verwechselt wird, weil es gleich klingt, und doppelte Woerter.
use crate::formen::*;
use crate::regeln::*;

/// Danach folgt "dass", nicht "das"
const SAGEN: &[&str] = &["glaub", "denk", "dacht", "weiß", "wusst", "sag", "mein", "hoff", "find", "fand", "merk", "spür", "ahn", "behaupt", "erklär", "versprach", "versprech", "versprich", "fürcht", "befürcht", "wünsch", "gewusst", "gesagt", "gedacht", "geglaubt", "gehofft", "versicher", "bericht", "erzähl", "beweis", "bewies", "erfuhr", "erfahr", "beton", "gestand", "gesteh", "schrieb", "schreib", "träum", "bestätig", "zeig", "stellte", "vergaß", "vergiss", "bemerk", "schwor", "schwör", "gemerkt"];
const DOPPELT: &[&str] = &["und", "oder", "in", "im", "an", "am", "auf", "mit", "von", "vom", "für", "ein", "eine", "einen", "einem", "einer", "ist", "war", "hat", "hatte", "ich", "er", "wir", "nicht", "dass", "wenn", "weil", "als", "wie", "es", "aus", "bei", "um", "zum", "zur", "des", "über", "unter", "sich", "noch", "auch", "ihm", "ihn", "mir", "mich", "habe", "haben", "hatten", "sind", "bin", "wird", "wurde", "wurden", "kann", "waren", "will", "dann", "doch", "nur"];
const ZEITWORT: &[&str] = &["Tagen", "Jahren", "Wochen", "Monaten", "Stunden", "Minuten", "Jahrhunderten", "Generationen", "Kindertagen", "Anfang", "Beginn", "Ostern", "Weihnachten"];

impl Satz<'_> {
    pub fn verwechselt(&mut self) {
        for i in 0..self.s.len() {
            if !self.s[i].wort {
                continue;
            }
            let komma = i > 1 && self.z(i - 1) == ",";
            match self.k(i) {
                "seid" => self.seid(i),
                "seit" => self.seit(i),
                "das" if komma => self.das(i),
                "dass" if komma => self.dass(i),
                "wen" => self.wen_wenn(i),
                "weder" => self.weder(i),
                "den" if komma => self.den(i),
                "wie" => self.wie_als(i),
                _ => {}
            }
            let k = self.k(i);
            // "den den Schlüssel", aber "der Mann, den den ganzen Tag niemand sah"
            if i > 1 && matches!(k, "den" | "dem") && k == self.k(i - 1) && self.s[i - 2].wort {
                self.fund(i - 1, i, "repeat", format!("„{k}“ steht zweimal da"), vec![self.z(i - 1).to_string()]);
            }
            // "genauso groß als"
            if k == "als" && i > 1 && matches!(self.k(i - 2), "genauso" | "ebenso") && self.w(i - 1).ist(art::PRD | art::ADV) {
                self.fund(i, i, "mixup", format!("Nach „{}“ steht „wie“", self.z(i - 2)), vec!["wie".into()]);
            }
            if i > 0 && k == self.k(i - 1) && DOPPELT.contains(&k) && !self.s[i].gross() && (i < 2 || !matches!(self.z(i - 2), "-" | "/")) {
                self.fund(i - 1, i, "repeat", format!("„{k}“ steht zweimal da"), vec![self.z(i - 1).to_string()]);
            }
        }
    }

    fn zeitangabe(&self, i: usize) -> bool {
        matches!(self.k(i), "gestern" | "heute" | "wann" | "langem" | "kurzem" | "damals" | "jeher" | "ewigkeiten" | "vorgestern" | "neuestem" | "neustem") || ZEITWORT.contains(&self.z(i)) || self.w(i).ist(art::ZAL) && (ZEITWORT.contains(&self.z(i + 1)) || self.k(i + 1) == "uhr")
    }

    /// "Seid drei Tagen", "Seid Tagen war", "seid gestern"
    fn seid(&mut self, i: usize) {
        if self.s.iter().any(|x| matches!(x.klein.as_str(), "ihr" | "euch" | "alle")) {
            return;
        }
        let gruppe = self.gruppe(i + 1, None, false).is_some_and(|g| g.lage & DAT != 0 && g.lage & NOM == 0);
        if self.zeitangabe(i + 1) || gruppe {
            let n = if self.s[i].gross() { "Seit" } else { "seit" };
            self.fund(i, i, "mixup", "Für die Zeit steht „seit“, „seid“ gehört zu „ihr“".into(), vec![n.into()]);
        }
    }

    /// "Ihr seit müde", nicht "mit ihr seit Jahren"
    fn seit(&mut self, i: usize) {
        // "Bitte seit doch endlich still!"
        if self.s.iter().any(|x| x.t == "!") && matches!(self.k(i + 1), "doch" | "bitte" | "nicht" | "mal" | "still" | "ruhig" | "leise" | "vorsichtig" | "brav" | "nett" | "lieb" | "so") && !(0..self.s.len()).any(|j| self.verb(j) && self.k(j) != "bitte") {
            let n = if self.s[i].gross() { "Seid" } else { "seid" };
            self.fund(i, i, "mixup", "Als Aufforderung steht „seid“, „seit“ meint die Zeit".into(), vec![n.into()]);
            return;
        }
        if i == 0 || self.k(i - 1) != "ihr" || !self.s[i - 1].anfang && !(i > 1 && (self.z(i - 2) == "," || matches!(self.k(i - 2), "dass" | "weil" | "wenn"))) {
            return;
        }
        let zeit = self.zeitangabe(i + 1) || self.gruppe(i + 1, None, false).is_some_and(|g| g.lage & DAT != 0) || self.gruppe(i + 1, None, true).is_some() || self.w(i + 1).ist(art::ZAL) || self.hauptwort(i + 1) & DAT != 0 || self.grenze(i + 1);
        let mut e = i + 1;
        while !self.grenze(e) {
            e += 1;
        }
        // "Ihr seit gestern viel zu spät gekommen": ohne ein Verb fehlt "seid"
        if !zeit || e > i + 2 && self.w(e - 1).ist(art::PA2) && !self.w(e - 1).eigenschaft() && !(i + 1..e).any(|j| self.verb(j)) {
            self.fund(i, i, "mixup", "Zu „ihr“ gehört „seid“, „seit“ meint die Zeit".into(), vec!["seid".into()]);
        }
    }

    /// "Ich glaube, das er kommt", "Alles, das er sagte"
    fn das(&mut self, i: usize) {
        if matches!(self.k(i - 2), "alles" | "vieles" | "manches") && !self.nur_verb(i + 1) && !SEIN.contains(&self.k(i + 1)) {
            self.fund(i, i, "mixup", format!("Nach „{}“ steht „was“", self.z(i - 2)), vec!["was".into()]);
            return;
        }
        let wer = matches!(self.k(i + 1), "er" | "ich" | "wir" | "du" | "man" | "sie" | "es" | "ihr");
        // "versicherte, das die Operation gut verlaufen sei"
        let ende = (i + 1..self.s.len()).find(|&j| self.grenze(j)).unwrap_or(self.s.len());
        if !wer && !self.gruppe(i + 1, None, false).is_some_and(|g| g.lage & NOM != 0 && g.bis + 1 < ende && !self.verb(g.bis + 1) && (self.verb(ende - 1) || self.w(ende - 1).ist(art::PA2))) {
            return;
        }
        let mut ab = i - 1;
        while ab > 0 && self.z(ab - 1) != "," {
            ab -= 1;
        }
        let davor = &self.s[ab..i - 1];
        // "das Haus, das er ...", "alles, das", "etwas, das"
        let gemeint = |x: &crate::satz::Stueck| x.wort && x.gross() && !(x.anfang && x.w.ist(art::PER)) && (x.w.haupt & 0x0444 != 0 || x.w.haupt == 0 && !x.anfang) || matches!(x.klein.as_str(), "alles" | "etwas" | "nichts" | "das" | "eines" | "eins" | "keines" | "jenes" | "dieses" | "es" | "was");
        let sagt = |x: &crate::satz::Stueck| (x.w.pers != 0 || x.w.ist(art::PA2)) && SAGEN.iter().any(|s| x.klein.starts_with(s));
        // "Er war so muede, das er einschlief", "Schade, das ihr geht": nichts
        // davor, worauf sich "das" beziehen kann
        let ihr = self.k(i + 1) == "ihr";
        let klar = if ihr { self.w(ende - 1).pers & 16 != 0 && self.hauptwort(i + 2) == 0 } else { matches!(self.k(i + 1), "er" | "ich" | "wir" | "du" | "man") };
        let folgt = self.w(i - 2).ist(art::PRD) || matches!(self.k(i - 2), "schade" | "heraus" | "klar" | "gut" | "schön" | "fest" | "so" | "sicher");
        // "Es stellte sich heraus, das der Gaertner ..."
        let heraus = self.k(i - 2) == "heraus" && self.verb(ende - 1) && self.s[..i - 1].iter().any(|x| x.klein == "sich") && !self.s[..i - 1].iter().any(|x| x.gross() && !x.anfang);
        let allein = klar && folgt && !self.verb(i + 2) && self.verb(ende - 1) && !self.s[..i - 1].iter().any(gemeint);
        if !heraus && (davor.iter().any(gemeint) || !allein && !davor.iter().any(sagt)) {
            return;
        }
        self.fund(i, i, "mixup", "Hier beginnt ein Nebensatz mit „dass“".into(), vec!["dass".into()]);
    }

    /// "Wen du Hilfe brauchst"
    fn wen_wenn(&mut self, i: usize) {
        if !self.s[i].anfang && self.z(i.wrapping_sub(1)) != "," || !matches!(self.k(i + 1), "du" | "ich" | "er" | "wir" | "man" | "es" | "ihr") {
            return;
        }
        let mut e = i + 2;
        while !self.grenze(e) {
            e += 1;
        }
        // "Wen du siehst": ohne einen weiteren vierten Fall ist "wen" richtig
        let noch = self.hauptwort(i + 2) & AKK != 0 || self.gruppe(i + 2, None, false).is_some_and(|g| g.lage & AKK != 0 && !self.zeitwort(g.bis));
        if noch && self.verb(e - 1) && e > i + 3 {
            let n = if self.s[i].gross() { "Wenn" } else { "wenn" };
            self.fund(i, i, "mixup", "Als Bedingung steht hier „wenn“".into(), vec![n.into()]);
        }
    }

    /// "weder Fisch und Fleisch"
    fn weder(&mut self, i: usize) {
        if self.s[i..].iter().any(|x| x.klein == "noch") {
            return;
        }
        if let Some(u) = (i + 1..(i + 6).min(self.s.len())).find(|&j| matches!(self.k(j), "und" | "oder")) {
            self.fund(u, u, "mixup", "Zu „weder“ gehört „noch“".into(), vec!["noch".into()]);
        }
    }

    /// "Das Haus, dass brannte", "Das Auto, dass vor der Tür stand"
    fn dass(&mut self, i: usize) {
        let mut e = i + 1;
        while !self.grenze(e) {
            e += 1;
        }
        let weg = (i.saturating_sub(7)..i).any(|j| SAGEN.iter().any(|s| self.k(j).starts_with(s)) || matches!(self.k(j), "so" | "gefühl" | "glück" | "pech" | "dafür" | "daran" | "davon" | "darauf"));
        if self.hauptwort(i - 2) & 0x0004 != 0 && e > i + 1 && !weg && self.verb(e - 1) && self.w(e - 1).pers & 4 != 0 && !self.anderer_taeter(i + 1, e, (e - 1, e - 1), self.w(e - 1).pers) {
            self.fund(i, i, "mixup", format!("Zu „{}“ gehört „das“", self.z(i - 2)), vec!["das".into()]);
        }
    }

    /// "größer wie", "mehr Mut wie"
    fn wie_als(&mut self, i: usize) {
        if i == 0 || self.grenze(i + 1) {
            return;
        }
        let d = i - 1;
        let direkt = self.w(d).ist(art::KOM) && !self.s[d].gross() && !matches!(self.k(d), "eher" | "weiter" | "später" | "früher" | "länger" | "näher" | "öfter" | "lieber" | "ferner" | "mehr") || self.k(d) == "anders" && self.gruppe(i + 1, None, false).is_some();
        let mehr = d > 0 && matches!(self.k(d - 1), "mehr" | "weniger") && self.hauptwort(d) != 0;
        if !direkt && !mehr || d > 0 && !mehr && matches!(self.k(d - 1), "immer" | "nicht" | "umso" | "desto" | "noch") || (0..d).any(|j| matches!(self.k(j), "so" | "ebenso" | "genauso" | "je")) {
            return;
        }
        // "wurde kleiner wie in einem Traum", "wusste besser, wie man ..."
        let ende = (i + 1..self.s.len()).take_while(|&j| !self.grenze(j)).last();
        if matches!(self.k(i + 1), "in" | "im" | "bei" | "beim" | "auf" | "an" | "am" | "wenn" | "man" | "immer" | "es" | "durch" | "von" | "vor") || ende.is_some_and(|j| self.nur_verb(j)) {
            return;
        }
        self.fund(i, i, "mixup", "Nach der Steigerung („größer“, „mehr“) steht „als“".into(), vec!["als".into()]);
    }

    /// "Er blieb, den er war müde"
    fn den(&mut self, i: usize) {
        if !matches!(self.k(i + 1), "er" | "ich" | "wir" | "du" | "es") || !self.verb(i + 2) && !self.w(i + 2).ist(art::AUX | art::MOD) || self.grenze(i + 3) {
            return;
        }
        // "der Mann, den ich sah," endet am Verb
        let mut e = i + 3;
        while !self.grenze(e) {
            e += 1;
        }
        let h = self.hauptwort(i - 2);
        if self.verb(e - 1) || h & 0x1111 != 0 || h == 0 && self.s[i - 2].gross() {
            return;
        }
        self.fund(i, i, "mixup", "Als Begründung steht hier „denn“".into(), vec!["denn".into()]);
    }
}
