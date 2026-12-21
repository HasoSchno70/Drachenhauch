//! Wie es heissen koennte. Nichts davon steht in einer Liste: es probiert
//! Formen durch und nimmt, was das Woerterbuch kennt und die Pruefung
//! gelten laesst.
use crate::formen::*;
use crate::regeln::*;
use crate::satz::Stueck;

const ARTIKEL: &[&[&str]] = &[&["der", "die", "das", "den", "dem", "des"], &["dieser", "diese", "dieses", "diesen", "diesem"], &["jener", "jene", "jenes", "jenen", "jenem"], &["jeder", "jede", "jedes", "jeden", "jedem"], &["welcher", "welche", "welches", "welchen", "welchem"], &["solcher", "solche", "solches", "solchen", "solchem"], &["mancher", "manche", "manches", "manchen", "manchem"], &["im", "in der", "in den", "ins", "in die"], &["am", "an der", "an den", "ans", "an die"], &["zum", "zur", "zu den"], &["beim", "bei der", "bei den"], &["vom", "von der", "von den"]];
const EIN: &[&str] = &["kein", "mein", "dein", "sein", "ihr", "unser", "euer", "ein"];

/// Unregelmaessige Gegenwart: ich, du, er, wir, ihr, sie
const EIGENSINNIG: &[[&str; 6]] = &[
    ["bin", "bist", "ist", "sind", "seid", "sind"],
    ["habe", "hast", "hat", "haben", "habt", "haben"],
    ["werde", "wirst", "wird", "werden", "werdet", "werden"],
    ["kann", "kannst", "kann", "können", "könnt", "können"],
    ["muss", "musst", "muss", "müssen", "müsst", "müssen"],
    ["will", "willst", "will", "wollen", "wollt", "wollen"],
    ["darf", "darfst", "darf", "dürfen", "dürft", "dürfen"],
    ["mag", "magst", "mag", "mögen", "mögt", "mögen"],
    ["soll", "sollst", "soll", "sollen", "sollt", "sollen"],
    ["weiß", "weißt", "weiß", "wissen", "wisst", "wissen"],
    ["nehme", "nimmst", "nimmt", "nehmen", "nehmt", "nehmen"],
    ["trete", "trittst", "tritt", "treten", "tretet", "treten"],
    ["halte", "hältst", "hält", "halten", "haltet", "halten"],
    ["sei", "seist", "sei", "seien", "seiet", "seien"],
    ["könnte", "könntest", "könnte", "könnten", "könntet", "könnten"],
    ["müsste", "müsstest", "müsste", "müssten", "müsstet", "müssten"],
    ["dürfte", "dürftest", "dürfte", "dürften", "dürftet", "dürften"],
    ["möchte", "möchtest", "möchte", "möchten", "möchtet", "möchten"],
    ["wäre", "wärst", "wäre", "wären", "wärt", "wären"],
    ["hätte", "hättest", "hätte", "hätten", "hättet", "hätten"],
    ["würde", "würdest", "würde", "würden", "würdet", "würden"],
    ["war", "warst", "war", "waren", "wart", "waren"],
    ["hatte", "hattest", "hatte", "hatten", "hattet", "hatten"],
    ["tue", "tust", "tut", "tun", "tut", "tun"],
];

fn wie(da: &str, neu: &str) -> String {
    if da.starts_with(char::is_uppercase) { oben(neu) } else { neu.to_string() }
}

/// Die anderen Formen eines Artikels
fn artikel(k: &str) -> Vec<String> {
    if let Some(l) = ARTIKEL.iter().find(|l| l.contains(&k)) {
        return l.iter().map(|x| x.to_string()).collect();
    }
    for e in EIN {
        for (vorn, stamm) in [("", *e), ("irgend", "ein")] {
            let Some(r) = k.strip_prefix(vorn).and_then(|x| x.strip_prefix(stamm)) else { continue };
            if matches!(r, "" | "e" | "en" | "em" | "er" | "es") {
                return ["", "e", "en", "em", "er", "es"].iter().map(|x| format!("{vorn}{stamm}{x}")).collect();
            }
        }
    }
    vec![]
}

impl Satz<'_> {
    /// Die Stelle `ab..=bis` so geaendert, dass die Gruppe ab `g_ab` stimmt und
    /// in einem der Faelle steht. Erst eine Aenderung, dann zwei.
    pub fn gruppe_richtig(&self, ab: usize, g_ab: usize, bis: usize, faelle: Lage) -> Vec<String> {
        // je Wort, was dort stehen koennte
        let mut formen: Vec<(usize, Vec<String>)> = vec![];
        for j in g_ab..=bis {
            let k = self.k(j);
            let mut l: Vec<String> = vec![];
            if j == bis {
                let t = self.z(j);
                let kurz = |e: &str| t.strip_suffix(e).filter(|x| x.len() > 2).map(|x| x.to_string());
                for e in ["s", "es", "n", "en", "e", "er"] {
                    l.push(format!("{t}{e}"));
                    l.extend(kurz(e));
                }
                l.retain(|n| self.lex.genau(n).is_some_and(|w| w.haupt != 0));
            } else if j == g_ab {
                l = artikel(k);
            }
            if j == g_ab && l.is_empty() {
                if let Some(st) = ["mehrer", "viel", "einig", "all", "manch", "wenig"].iter().find(|s| k.strip_prefix(**s).is_some_and(|r| matches!(r, "e" | "en" | "er" | "em" | "es"))) {
                    l = ["e", "en", "er"].iter().map(|e| format!("{st}{e}")).collect();
                }
            }
            if j < bis && l.is_empty() && self.w(j).eigenschaft() {
                let stamm = ["en", "em", "er", "es", "e"].iter().find_map(|e| k.strip_suffix(e)).unwrap_or(k);
                l = ["e", "en", "er", "es", "em"].iter().map(|e| format!("{stamm}{e}")).collect();
            }
            l.retain(|n| n != k);
            if !l.is_empty() {
                formen.push((j, l));
            }
        }
        let mut gut: Vec<(u32, String)> = vec![];
        let mut probe = |wechsel: &[(usize, &str)]| {
            if let Some(rang) = self.waere(g_ab, bis, faelle, wechsel) {
                gut.push((rang, self.eingesetzt(ab, bis, wechsel)));
            }
        };
        for (j, l) in &formen {
            for n in l {
                probe(&[(*j, n)]);
            }
        }
        if gut.is_empty() {
            for (a, (j, l)) in formen.iter().enumerate() {
                for (j2, l2) in &formen[a + 1..] {
                    for n in l {
                        for n2 in l2 {
                            if let Some(rang) = self.waere(g_ab, bis, faelle, &[(*j, n), (*j2, n2)]) {
                                let t = format!("{}{}{}{}{}", &self.text[self.s[ab].von..self.s[*j].von], wie(self.z(*j), n), &self.text[self.s[*j].bis..self.s[*j2].von], if *j2 == bis { n2.clone() } else { wie(self.z(*j2), n2) }, &self.text[self.s[*j2].bis..self.s[bis].bis]);
                                gut.push((rang, t));
                            }
                        }
                    }
                }
            }
        }
        gut.sort_by_key(|x| x.0);
        // Mit einem Eigenschaftswort dazwischen ist das Hauptwort selten das
        // Falsche: "ein silbernes Ringen"
        if bis > g_ab + 1 && gut.first().is_some_and(|x| x.0 < 30) {
            gut.retain(|x| x.0 < 30);
        }
        gut.into_iter().map(|x| x.1).collect()
    }

    /// Der Text `ab..=bis` mit diesen Woertern darin
    fn eingesetzt(&self, ab: usize, bis: usize, wechsel: &[(usize, &str)]) -> String {
        let mut t = String::new();
        let mut stelle = self.s[ab].von;
        for (j, n) in wechsel {
            t.push_str(&self.text[stelle..self.s[*j].von]);
            t.push_str(&if *j == bis { n.to_string() } else { wie(self.z(*j), n) });
            stelle = self.s[*j].bis;
        }
        t.push_str(&self.text[stelle..self.s[bis].bis]);
        t
    }

    /// Wie `gruppe_richtig` bei mehreren Eigenschaftswoertern, die alle gleich
    /// enden: "ein langer, leerer Bahn" -> "eine lange, leere Bahn"
    pub fn gruppe_gebeugt(&self, ab: usize, bis: usize, faelle: Lage) -> Vec<String> {
        let mut gut: Vec<(u32, String)> = vec![];
        for a in artikel(self.k(ab)) {
            for e in ["e", "en", "er", "es", "em"] {
                let mut neu = vec![(ab, a.clone())];
                for j in (ab + 1..bis).filter(|&j| self.s[j].wort && self.w(j).eigenschaft()) {
                    let k = self.k(j);
                    let stamm = ["en", "em", "er", "es", "e"].iter().find_map(|x| k.strip_suffix(x)).unwrap_or(k);
                    neu.push((j, format!("{stamm}{e}")));
                }
                let wechsel: Vec<(usize, &str)> = neu.iter().map(|(j, n)| (*j, n.as_str())).collect();
                if let Some(rang) = self.waere(ab, bis, faelle, &wechsel) {
                    gut.push((rang, self.eingesetzt(ab, bis, &wechsel)));
                }
            }
        }
        gut.sort_by_key(|x| x.0);
        gut.into_iter().map(|x| x.1).collect()
    }

    /// Die Gruppe, die mit dem letzten Wort endet: wo sie anfaengt und in
    /// welchen Faellen sie steht, jeder mit allen Geschlechtern
    pub fn gruppe_am_ende(&self) -> Option<(usize, Lage)> {
        let bis = self.s.len().checked_sub(1)?;
        let endet = |g: &Gruppe| g.bis == bis;
        let ohne = || (0..bis).find_map(|j| Some((j, self.gruppe(j, None, true).filter(endet)?)));
        let (ab, g) = (0..bis).rev().find_map(|j| Some((j, self.gruppe_ab(j).filter(endet)?))).or_else(ohne)?;
        let davor = if ab == 0 { 0 } else { verhaelt(self.k(ab - 1)) };
        let lage = if g.lage & davor != 0 { g.lage & davor } else { g.lage };
        let mut faelle = 0;
        for f in [NOM, AKK, DAT, GEN] {
            for zahl in [PLU, !PLU] {
                if lage & f & zahl != 0 {
                    faelle |= f & zahl;
                }
            }
        }
        (faelle != 0).then_some((ab, faelle))
    }

    /// Die Gruppe, die hier anfaengt, auch mit "im" und "zur" oder ohne
    /// Artikel ("dunkler Wald")
    pub fn gruppe_ab(&self, i: usize) -> Option<Gruppe> {
        match verschmolzen(self.k(i)) {
            0 => self.gruppe(i, None, false),
            fest => self.gruppe(i + 1, Some(fest), false),
        }
    }

    /// Stimmt die Gruppe mit diesen Woertern? Dann, wie nah das liegt.
    fn waere(&self, g_ab: usize, bis: usize, faelle: Lage, wechsel: &[(usize, &str)]) -> Option<u32> {
        let mut s: Vec<Stueck> = self.s[g_ab..=bis].iter().map(|x| Stueck { dativ_e: false, ..x.clone() }).collect();
        let mut fest = verschmolzen(&s[0].klein);
        for (j, n) in wechsel {
            let x = &mut s[j - g_ab];
            // "in der" statt "im": der Artikel darin zaehlt
            let wort = n.rsplit(' ').next().unwrap();
            if *j == g_ab {
                fest = if wort == *n { verschmolzen(n) } else { 0 };
            }
            x.w = self.lex.genau(wort)?;
            // als Familienname ginge auch "die Fuchs"
            if x.w.haupt != 0 {
                x.w.name = 0;
            }
            x.klein = unten(wort);
            x.t = if *j == bis { wort.to_string() } else { wie(&x.t, wort) };
        }
        let artikel = fest == 0 && s[0].w.begl != 0;
        let y = Satz { text: "", lex: self.lex, s: &s, funde: vec![] };
        let g = if fest != 0 {
            y.gruppe(1, Some(fest), false)?
        } else if artikel {
            y.gruppe(0, None, false)?
        } else {
            y.gruppe(0, None, true)?
        };
        let l = g.lage & faelle;
        if l == 0 || g.bis != s.len() - 1 {
            return None;
        }
        // "das Schulen" statt "das Schule": ein Verb ist hier nicht gemeint
        let (alt, neu) = (&self.s[bis], s.last().unwrap());
        if l & !SAECHLICH == 0 && alt.w.haupt & SAECHLICH == 0 && alt.klein != neu.klein && self.lex.genau(&neu.klein).is_some_and(|w| w.ist(art::INF)) {
            return None;
        }
        // Gibt es einen Artikel, ist er selten das Falsche, wenn das
        // Eigenschaftswort auch passend wird; ein anderes Hauptwort zuletzt.
        let wo: u32 = wechsel.iter().map(|(j, _)| if *j == bis { 30 } else if *j == g_ab && g_ab + 1 < bis { 10 } else { 0 }).sum();
        // "des Nachbar": der Artikel sagt den Fall schon
        let sagt = self.s[g_ab].w.begl;
        let eindeutig = [DAT, GEN].iter().any(|f| sagt != 0 && sagt & !f == 0 && l & f != 0);
        // am Satzanfang steht eher, wer es tut, auch hinter "und": "Er lief, und der Wald ..."
        let nach_und = g_ab > 0 && matches!(self.k(g_ab - 1), "und" | "oder" | "aber" | "denn" | "doch") && (self.s[g_ab - 1].anfang || g_ab > 1 && self.s[g_ab - 2].t == ",");
        let vorn = self.s[g_ab].anfang || nach_und;
        let folge = if vorn { [NOM, AKK, DAT, GEN] } else { [AKK, DAT, NOM, GEN] };
        let fall = folge.iter().position(|f| l & f != 0).unwrap() as u32;
        // "dem Mädchen" liegt naeher als "den Mädchen"
        let viele = if l & !PLU == 0 && self.s[bis].w.haupt & !PLU != 0 { if vorn && l & NOM != 0 { 1 } else { 5 } } else { 0 };
        // "wegen des schlechten Wetter": "des" sagt es
        if eindeutig && (faelle & !NOM & ALLES == !NOM & ALLES || sagt & !GEN == 0 && faelle & GEN != 0) {
            return Some(viele);
        }
        // "ein neuer Hut": der Hut, nicht die Hut
        let arten = |l: Lage| (l | l >> 4 | l >> 8 | l >> 12) & 15;
        let vorher = self.gruppe(g_ab, None, false).map_or(0, |g| arten(g.lage));
        let fremd = if vorher != 0 && vorher & arten(l) == 0 { 4 } else { 0 };
        Some(wo + fall + viele + fremd)
    }

    /// Verbformen zu `t`, die zu dieser Person passen (Bits wie `Wort::pers`),
    /// moeglichst in derselben Zeit.
    pub fn verb_zu(&self, t: &str, soll: u8) -> Vec<String> {
        let k = unten(t);
        let nr = (0..6).find(|b| soll & 1 << b != 0).unwrap_or(2);
        for z in EIGENSINNIG {
            if z.contains(&k.as_str()) {
                return vec![wie(t, z[nr])];
            }
        }
        let alt = self.lex.genau(&k).unwrap_or_default();
        let zeit = alt.art & (art::PRS | art::PRT);
        let passt = |n: &str, soll: u8| self.lex.genau(n).filter(|w| w.pers & soll != 0);
        let mut gut: Vec<(u32, String)> = vec![];
        // "ich könnt": es fehlt nur das e
        if soll & 5 != 0 && passt(&format!("{k}e"), soll).is_some() && alt.pers & 4 == 0 && !k.ends_with("st") {
            gut.push((0, wie(t, &format!("{k}e"))));
        }
        for stamm in staemme(&k) {
            for (weit, st) in umlaute(&stamm) {
                for e in ["", "e", "st", "est", "t", "et", "en", "n", "te", "test", "ten", "tet"] {
                    let n = format!("{st}{e}");
                    let Some(w) = passt(&n, soll) else { continue };
                    if !w.ist(art::PRS | art::PRT) || n == k {
                        continue;
                    }
                    // "er belle" gibt es, gemeint ist "er bellt"
                    if soll == 4 && e == "e" && !w.ist(art::PRT) || soll == 1 && e.is_empty() && !w.ist(art::PRT) {
                        continue;
                    }
                    let anders = if zeit == 0 || w.art & zeit != 0 { 0 } else { 10 };
                    // "fällt" - "fallen": ein gewechselter Selbstlaut gilt nur,
                    // wenn es "er fallt" nicht gibt ("liebt" kommt nicht von "leben")
                    let wechselt = ["t", "et"].iter().all(|x| passt(&format!("{st}{x}"), 4).is_none());
                    if weit > 0 && (anders > 0 || w.ist(art::PRS) && !w.ist(art::PRT) && soll != 4 && soll != 2 && !wechselt) {
                        continue;
                    }
                    let rang = if weit > 0 && wechselt && soll & 0b111000 != 0 { 0 } else { weit + 1 };
                    gut.push((anders + rang, wie(t, &n)));
                }
            }
        }
        gut.sort_by_key(|x| x.0);
        gut.dedup_by(|a, b| a.1 == b.1);
        let erster = gut.first().map_or(0, |x| x.0);
        gut.into_iter().filter(|x| x.0 <= erster + (erster == 0) as u32).map(|x| x.1).take(2).collect()
    }

    /// Die Nennform oder das Mittelwort ("gemacht") zu einer Form
    pub fn verb_als(&self, t: &str, was: u32) -> Vec<String> {
        let k = unten(t);
        if was == art::INF {
            if let Some(z) = EIGENSINNIG.iter().find(|z| z.contains(&k.as_str())) {
                return vec![match z[0] { "bin" | "war" | "wäre" => "sein".into(), "hatte" | "hätte" => "haben".into(), "würde" => "werden".into(), _ => z[3].into() }];
            }
        }
        let mut aus = vec![];
        for stamm in staemme(&k) {
            for (_, st) in umlaute(&stamm) {
                let l = if was == art::INF { vec![format!("{st}en"), format!("{st}n")] } else { vec![format!("ge{st}t"), format!("ge{st}et"), format!("ge{st}en"), format!("{st}t"), format!("{st}en")] };
                aus.extend(l.into_iter().filter(|n| self.lex.genau(n).is_some_and(|w| w.ist(was))));
            }
            if !aus.is_empty() {
                break;
            }
        }
        aus.truncate(2);
        aus
    }
}

/// Was von einem Verb ohne Endung uebrig bleiben kann, das Wahrscheinlichste zuerst
fn staemme(k: &str) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    for e in ["test", "ten", "tet", "te", "est", "et", "en", "st", "t", "e", "n", ""] {
        if let Some(s) = k.strip_suffix(e) {
            if s.chars().count() >= 2 && !l.iter().any(|x| x == s) {
                l.push(s.to_string());
            }
        }
    }
    l
}

/// Der Stamm selbst, dann mit gewechseltem Selbstlaut ("fahr" - "fähr")
fn umlaute(s: &str) -> Vec<(u32, String)> {
    let mut l = vec![(0, s.to_string())];
    for (a, b) in [("au", "äu"), ("äu", "au"), ("a", "ä"), ("ä", "a"), ("o", "ö"), ("ö", "o"), ("e", "i"), ("e", "ie"), ("ie", "e"), ("i", "e")] {
        if let Some(p) = s.rfind(a) {
            l.push((1, format!("{}{b}{}", &s[..p], &s[p + a.len()..])));
        }
    }
    l
}
