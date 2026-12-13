//! Was ein Wort bei sich verlangt: "stolz auf", "warten auf" mit dem vierten
//! Fall, "sich beeilen" nie ohne "sich", "fragen" nie mit "wem".
//!
//! Die Tafel sagt auch, welche falschen Verhaeltniswoerter ueblich sind, und
//! wann eins davon nichts als das Gemeinte sein kann: "aergerte sich auf ihren
//! Bruder" ist falsch, "aergerte sich auf dem Heimweg" nicht.
use crate::formen::*;
use crate::regeln::*;

/// Ein Wort und sein Verhaeltniswort
struct Fest {
    /// womit seine Formen anfangen
    wort: &'static [&'static str],
    /// wie es heisst, fuer die Meldung
    name: &'static str,
    /// nur mit "sich" ist es dieses Wort
    sich: bool,
    /// das erste ist der Vorschlag
    recht: &'static [&'static str],
    /// der Fall danach, 0 = sagt das Verhaeltniswort
    fall: Lage,
    /// danach kann auch ein Ort stehen: dann sagt nur ein Mensch den Fall
    ort: bool,
    /// "mit:p" = falsch, wenn ein Mensch folgt; ":a" = auch, wenn es nur der
    /// vierte Fall sein kann; ":b" = nur vor dem blossen Hauptwort; ":d" = wenn kein Mensch folgt; ":*" = immer
    falsch: &'static [&'static str],
}

const fn f(wort: &'static [&'static str], name: &'static str, sich: bool, recht: &'static [&'static str], fall: Lage, ort: bool, falsch: &'static [&'static str]) -> Fest {
    Fest { wort, name, sich, recht, fall, ort, falsch }
}

const FEST: &[Fest] = &[
    f(&["ärger", "geärger"], "sich ärgern", true, &["über"], AKK, false, &["auf:a", "von:p", "für:p", "an:a"]),
    f(&["stolz"], "stolz", false, &["auf"], AKK, false, &["über:*", "für:*", "von:p", "an:a", "um:*"]),
    f(&["neidisch", "eifersüchtig"], "neidisch", false, &["auf"], AKK, false, &["über:*", "für:*", "von:p", "an:a"]),
    f(&["zufrieden", "unzufrieden"], "zufrieden", false, &["mit"], DAT, false, &["über:*", "auf:a"]),
    f(&["entschuldig"], "sich entschuldigen", true, &["bei"], DAT, false, &["mit:p", "zu:p", "an:a"]),
    f(&["interessier"], "sich interessieren", true, &["für"], AKK, false, &["über:*", "an:*", "auf:a", "um:*"]),
    f(&["wart", "gewart"], "warten", false, &["auf"], AKK, true, &["für:p", "an:p", "nach:p"]),
    f(&["erinner"], "sich erinnern", true, &["an"], AKK, false, &["auf:a", "von:*", "über:*"]),
    f(&["kümmer", "gekümmer"], "sich kümmern", true, &["um"], AKK, false, &["für:*", "über:*", "auf:a", "an:a", "von:p"]),
    f(&["abhäng", "abhing", "abgehangen", "häng+ab", "hing+ab"], "abhängen", false, &["von"], DAT, false, &["an:*", "auf:a", "mit:*"]),
    f(&["abhängig", "unabhängig"], "abhängig", false, &["von"], DAT, false, &["an:*", "auf:a", "mit:*"]),
    f(&["fürcht", "gefürcht"], "sich fürchten", true, &["vor"], DAT, false, &["von:*", "über:*", "an:a", "gegen:*"]),
    f(&["verlieb"], "sich verlieben", true, &["in"], AKK, false, &["mit:p", "an:a", "auf:a"]),
    f(&["beschwer"], "sich beschweren", true, &["über", "bei"], 0, false, &["auf:a", "von:*", "für:*", "an:a"]),
    f(&["gewöhn"], "sich gewöhnen", true, &["an"], AKK, false, &["auf:a", "in:a", "zu:*", "über:*"]),
    f(&["träum", "geträum"], "träumen", false, &["von"], DAT, false, &["über:*", "für:*"]),
    f(&["überzeug"], "überzeugt", false, &["von"], DAT, false, &["über:*", "auf:a", "an:a"]),
    f(&["verzicht"], "verzichten", false, &["auf"], AKK, false, &["von:*", "an:a", "über:*"]),
    f(&["bat", "bitte", "gebeten"], "bitten", false, &["um"], AKK, false, &["für:d", "nach:d"]),
    f(&["einverstanden"], "einverstanden", false, &["mit"], DAT, false, &["für:*", "von:*", "über:*"]),
    f(&["beschäftig"], "sich beschäftigen", true, &["mit"], DAT, false, &["an:a", "über:*", "um:*"]),
    f(&["begeister"], "begeistert", false, &["von", "für"], 0, false, &["über:*", "auf:a", "an:a"]),
    f(&["bedank"], "sich bedanken", true, &["bei", "für"], 0, false, &["zu:p", "an:a", "über:*"]),
    f(&["entschied", "entscheid"], "sich entscheiden", true, &["für", "gegen"], AKK, false, &["auf:a", "an:a", "über:p"]),
    f(&["hoff", "gehoff"], "hoffen", false, &["auf"], AKK, false, &["für:d", "über:*", "an:a", "nach:*"]),
    f(&["freu", "gefreut"], "sich freuen", true, &["auf", "über", "an", "für", "mit"], 0, false, &["um:*"]),
    f(&["konzentrier"], "sich konzentrieren", true, &["auf"], AKK, false, &["an:a", "über:*", "um:*"]),
    f(&["vorbereit", "vorzubereit", "bereit+vor"], "sich vorbereiten", true, &["auf"], AKK, false, &["über:*", "an:a"]),
    f(&["achte", "geachtet"], "achten", false, &["auf"], AKK, false, &["über:*", "nach:*"]),
    f(&["erkundig"], "sich erkundigen", true, &["nach"], DAT, false, &["über:p", "für:*", "um:*", "von:*"]),
    f(&["sehn", "gesehnt"], "sich sehnen", true, &["nach"], DAT, false, &["für:*", "an:a", "um:*", "auf:a"]),
    f(&["wunder", "gewundert"], "sich wundern", true, &["über"], AKK, false, &["von:*", "auf:a", "an:a", "für:*"]),
    f(&["schäm", "geschämt"], "sich schämen", true, &["für", "vor"], 0, false, &["über:*", "um:*"]),
    f(&["verabschied"], "sich verabschieden", true, &["von"], DAT, false, &["an:a", "bei:p", "zu:p"]),
    f(&["glaub", "geglaub"], "glauben", false, &["an"], AKK, false, &["auf:a"]),
    f(&["denk", "dacht", "gedacht"], "denken", false, &["an"], AKK, false, &["auf:p", "nach:p"]),
    f(&["verlass", "verließ", "verläss"], "sich verlassen", true, &["auf"], AKK, false, &["an:a", "über:*"]),
    f(&["abriet", "abgeraten", "abrät", "abzuraten", "riet+ab", "rät+ab", "rate+ab"], "abraten", false, &["von"], DAT, false, &["zu:*", "auf:a", "gegen:*"]),
    f(&["nachdenk", "nachgedacht", "nachdacht", "nachzudenk", "denk+nach", "dacht+nach"], "nachdenken", false, &["über"], AKK, false, &["auf:a", "von:*", "an:a", "um:*"]),
    f(&["reagier"], "reagieren", false, &["auf"], AKK, false, &["über:*", "für:*", "an:a"]),
    f(&["zweifel", "gezweifel"], "zweifeln", false, &["an"], DAT, false, &["auf:a", "von:*", "über:*", "um:*"]),
    f(&["teilnehm", "teilnahm", "teilgenommen", "teilnimm", "teilzunehm", "nahm+teil", "nimm+teil", "nehm+teil"], "teilnehmen", false, &["an"], DAT, false, &["in:a", "auf:a", "für:*"]),
    f(&["gratulier"], "gratulieren", false, &["zu"], DAT, false, &["über:*", "auf:a"]),
    f(&["beteilig"], "sich beteiligen", true, &["an"], DAT, false, &["in:a", "auf:a", "über:*"]),
    f(&["wehr", "gewehrt"], "sich wehren", true, &["gegen"], AKK, false, &["von:*", "an:a"]),
    f(&["gehindert", "hindert", "hindern"], "hindern", false, &["an"], DAT, false, &["auf:a", "über:*"]),
    f(&["lach", "gelacht"], "lachen", false, &["über"], AKK, true, &["auf:p", "von:p"]),
    f(&["verwandt"], "verwandt", false, &["mit"], DAT, false, &["zu:p", "an:a"]),
    f(&["schuld"], "schuld", false, &["an"], DAT, false, &["für:*", "über:*"]),
    f(&["warn", "gewarnt"], "warnen", false, &["vor"], DAT, false, &["von:*", "gegen:p", "über:*"]),
    f(&["spezialisier"], "sich spezialisieren", true, &["auf"], AKK, false, &["über:*", "an:a"]),
    f(&["riech", "roch", "gerochen", "duftet", "stinkt", "stank"], "riechen", false, &["nach"], DAT, false, &["auf:b"]),
    f(&["beneid"], "beneiden", false, &["um"], AKK, false, &["auf:*", "für:*", "über:*"]),
    f(&["angewiesen"], "angewiesen", false, &["auf"], AKK, false, &["an:a", "von:*", "über:*"]),
];
/// Ein Hauptwort und sein Verhaeltniswort: "Angst vor"
const DING: &[(&str, &str, Lage, &[&str])] = &[
    ("Angst", "vor", DAT, &["von", "über", "gegen"]),
    ("Interesse", "an", DAT, &["über", "auf"]),
    ("Lust", "auf", AKK, &["für", "an", "nach"]),
    ("Sehnsucht", "nach", DAT, &["für", "an", "auf", "zu"]),
    ("Hoffnung", "auf", AKK, &["nach", "für", "von"]),
    ("Respekt", "vor", DAT, &["von", "über", "auf"]),
    ("Ekel", "vor", DAT, &["von", "über"]),
    ("Beweis", "für", AKK, &["über", "auf"]),
    ("Zweifel", "an", DAT, &["auf", "für"]),
];
/// Nie ohne "sich" (oder mich, dich, uns, euch)
const SICH: &[(&[&str], &str)] = &[
    (&["beeil"], "sich beeilen"),
    (&["weiger", "geweigert"], "sich weigern"),
    (&["erkält"], "sich erkälten"),
    (&["bedank"], "sich bedanken"),
    (&["verbeug"], "sich verbeugen"),
    (&["verirr"], "sich verirren"),
    (&["schäm", "geschämt"], "sich schämen"),
    (&["befinde", "befand"], "sich befinden"),
    (&["kümmer", "gekümmert"], "sich kümmern"),
    (&["erhol"], "sich erholen"),
    (&["ereign"], "sich ereignen"),
    (&["erkundig"], "sich erkundigen"),
    (&["freu", "gefreut"], "sich freuen"),
    (&["räusper", "geräuspert"], "sich räuspern"),
    (&["bemüh"], "sich bemühen"),
    (&["benahm", "benimm"], "sich benehmen"),
    (&["sehnte", "sehnen", "sehnt", "gesehnt"], "sich sehnen"),
    (&["verspäte"], "sich verspäten"),
    (&["verlieb"], "sich verlieben"),
    (&["begnüg"], "sich begnügen"),
    (&["verhielt"], "sich verhalten"),
    (&["entschloss"], "sich entschließen"),
];
/// Wen? -- nie wem?
const NUR_WEN: &[&str] = &["besuch", "frag", "gefrag", "liebt", "geliebt", "kenn", "kannt", "gekannt", "hass", "gehasst", "vermiss", "begrüß", "umarm", "weckt", "geweckt", "beobacht", "heirat", "geheirat", "unterstütz", "überrasch", "verfolg", "gerettet", "rettet", "bewunder", "betracht", "begleit", "eingeladen", "angerufen", "bemerk", "verließ", "traf", "getroffen", "gestört", "belog", "belogen", "beleidig", "betrog", "betrogen", "verhaft", "gegrüßt", "grüßt", "entdeck", "gelobt", "lobte"];
/// Verlangt das Verb immer wen?, nie wem?
pub fn nur_wen(k: &str) -> bool {
    NUR_WEN.iter().any(|x| k.starts_with(x))
}
const KOERPER: &[&str] = &["gestoßen", "stieß", "gebrochen", "brach", "gewaschen", "wusch", "geputzt", "putzte", "verletzt", "verletzte", "verbrannt", "verbrannte", "verstaucht", "verstauchte", "gekämmt", "kämmte", "gerieben", "rieb"];
const BEFINDLICH: &[&str] = &["gut", "wohl", "schlecht", "krank", "müde", "einsam", "allein", "unwohl", "besser", "elend", "sicher", "fremd", "alt", "jung", "leer", "schuldig", "gesund", "großartig", "wunderbar", "schwach", "stark", "frei", "glücklich", "unsicher", "verloren", "schlechter", "bedroht", "verpflichtet"];
/// Hier ist man, dorthin geht man nicht: danach "wo?"
const LAGE_VERB: &[&str] = &["häng", "hing", "steh", "stand", "bleib", "blieb", "wohn", "leb", "arbeite", "sitz", "saß", "lieg", "lag", "schlief", "schläf", "lern", "spiel", "parkt"];
const LAGE_PA2: &[&str] = &["gelernt", "gearbeitet", "gewohnt", "gelebt", "gesessen", "gelegen", "gestanden", "geschlafen", "geblieben", "gespielt", "übernachtet", "gewartet", "geparkt", "gehangen", "gekocht", "gegessen", "getroffen", "kennengelernt", "verbracht"];
/// Wem? im Passiv: "Ihm wurde der Schluessel abgenommen"
const WEM_PASSIV: &[&str] = &["abgenommen", "gestohlen", "gegeben", "geschenkt", "gezeigt", "erklärt", "verboten", "gesagt", "mitgeteilt", "weggenommen", "versprochen", "erlaubt", "überreicht", "angeboten", "geraubt", "entzogen", "verkauft", "geliehen", "empfohlen", "zugeschickt", "geschickt"];
pub const MENSCHEN: &[&str] = &["mutter", "vater", "bruder", "schwester", "freund", "freunde", "freunden", "freundin", "freundinnen", "frau", "frauen", "mann", "männer", "männern", "kind", "kinder", "kindern", "tochter", "töchter", "töchtern", "sohn", "söhne", "söhnen", "oma", "opa", "eltern", "brüder", "brüdern", "schwestern", "onkel", "tante", "chef", "chefin", "kollege", "kollegen", "kollegin", "nachbar", "nachbarn", "nachbarin", "junge", "jungen", "mädchen", "lehrer", "lehrern", "lehrerin", "arzt", "ärztin", "großmutter", "großvater", "großeltern", "gast", "gäste", "gästen", "leute", "leuten", "herr", "herrn", "könig", "königin", "polizist", "polizistin", "kunde", "kunden", "kundin", "schüler", "schülern", "schülerin", "cousin", "cousine", "enkel", "enkelin", "wirt", "wirtin", "bauer", "bäcker", "verkäufer", "verkäuferin", "menschen", "mensch", "partner", "partnerin", "familie", "baby", "hund", "katze"];

/// "im" - "in"
pub fn grundwort(p: &str) -> &str {
    match p {
        "im" | "ins" => "in",
        "am" | "ans" => "an",
        "zum" | "zur" => "zu",
        "vom" => "von",
        "beim" => "bei",
        "aufs" => "auf",
        "übers" | "überm" => "über",
        "fürs" => "für",
        "ums" => "um",
        "durchs" => "durch",
        "vorm" => "vor",
        _ => p,
    }
}

const REFLEXIV: &[&str] = &["mich", "dich", "sich", "uns", "euch", "mir", "dir", "einander"];

/// Ein Fuerwort in einem anderen Fall
pub fn im_fall(k: &str, fall: Lage) -> Option<&'static str> {
    const R: &[(&str, &str)] = &[("mich", "mir"), ("dich", "dir"), ("ihn", "ihm"), ("uns", "uns"), ("euch", "euch"), ("sich", "sich")];
    if matches!(k, "sie" | "ihr" | "ihnen") {
        return Some(match (k, fall) {
            ("ihnen", DAT) => "ihnen",
            (_, DAT) => "ihr",
            _ => "sie",
        });
    }
    let (a, d) = R.iter().find(|(a, d)| *a == k || *d == k)?;
    Some(if fall == DAT { d } else { a })
}

/// Eine Gruppe im Teilsatz, mit ihrem Verhaeltniswort
pub struct Glied {
    pub vor: Option<usize>,
    pub ab: usize,
    pub bis: usize,
    pub lage: Lage,
}

impl Satz<'_> {
    /// Zwischen zwei Zeichen; "und" trennt hier nicht
    pub fn teile(&self) -> Vec<(usize, usize)> {
        let ende = |i: usize| self.s.get(i).is_none_or(|x| !x.wort && !x.t.starts_with(|c: char| c.is_ascii_digit()));
        let mut aus = vec![];
        let mut ab = 0;
        while ab < self.s.len() {
            let mut bis = ab;
            while !ende(bis) {
                bis += 1;
            }
            if bis > ab {
                aus.push((ab, bis));
            }
            ab = bis + 1;
        }
        aus
    }

    /// Ist in diesem Stueck schon etwas gemeldet?
    pub fn schon(&self, ab: usize, bis: usize) -> bool {
        let (a, b) = (self.s[ab].von, self.s[bis.min(self.s.len()) - 1].bis);
        self.funde.iter().any(|f| f.von < b && f.bis > a)
    }

    pub fn klein(&self, i: usize) -> bool {
        self.s.get(i).is_some_and(|x| x.wort && (!x.gross() || x.anfang))
    }

    /// Das erste Wort in `ab..bis`, das so anfaengt und kein Hauptwort ist
    pub fn mit_stamm(&self, ab: usize, bis: usize, l: &[&str]) -> Option<usize> {
        (ab..bis).find(|&j| {
            self.klein(j)
                && (!self.s[j].gross() || self.s[j].w.haupt == 0)
                && self.s[j].w.begl == 0
                && l.iter().any(|x| match x.split_once('+') {
                    // "haengt ... ab"
                    Some((x, zu)) => self.k(j).starts_with(x) && bis > j + 1 && self.k(bis - 1) == zu,
                    None => self.k(j).starts_with(x),
                })
        })
    }

    /// Alle Gruppen und blossen Hauptwoerter des Teilsatzes
    pub fn glieder(&self, ab: usize, bis: usize) -> Vec<Glied> {
        let mut l = vec![];
        let mut j = ab;
        while j < bis {
            let f = verschmolzen(self.k(j));
            let vor = self.klein(j) && (f != 0 || verhaelt(self.k(j)) != 0 || self.w(j).ist(art::PRP) && self.w(j).pers == 0);
            let a = if vor { j + 1 } else { j };
            let g = if f != 0 && vor {
                self.gruppe(a, Some(f), false)
            } else {
                self.gruppe(a, None, false).or_else(|| if vor || self.w(a).eigenschaft() { self.gruppe(a, None, true) } else { None })
            };
            if let Some(g) = g.filter(|g| g.bis < bis) {
                l.push(Glied { vor: vor.then_some(j), ab: a, bis: g.bis, lage: g.lage });
                j = g.bis + 1;
            } else if a < bis && self.hauptwort(a) != 0 {
                l.push(Glied { vor: vor.then_some(j), ab: a, bis: a, lage: self.hauptwort(a) });
                j = a + 1;
            } else {
                j = a.max(j + 1);
            }
        }
        l
    }

    /// Ein Mensch: ein Fuerwort, ein Name, "ihren Bruder"
    pub fn mensch(&self, i: usize) -> bool {
        let Some(x) = self.s.get(i) else { return false };
        matches!(x.klein.as_str(), "mir" | "mich" | "dir" | "dich" | "ihm" | "ihn" | "uns" | "euch" | "ihnen" | "sie") && !x.gross()
            || x.wort && x.gross() && !x.anfang && x.w.name != 0 && x.w.haupt == 0
            || self.gruppe(i, None, false).is_some_and(|g| MENSCHEN.contains(&self.k(g.bis)))
    }

    /// Welches Fuerwort "sich" hier ist, wenn eins den Taeter nennt
    fn rueckwaerts(&self, ab: usize, bis: usize) -> &'static str {
        for j in ab..bis {
            match self.k(j) {
                "ich" => return "mich",
                "du" => return "dich",
                "wir" => return "uns",
                "ihr" if self.w(j + 1).pers & 16 != 0 || j > ab && self.w(j - 1).pers & 16 != 0 => return "euch",
                _ => {}
            }
        }
        "sich"
    }

    pub fn valenz(&mut self) {
        for (ab, bis) in self.teile() {
            if bis < ab + 2 || self.schon(ab, bis) {
                continue;
            }
            self.verhaeltniswort(ab, bis);
            if self.schon(ab, bis) {
                continue;
            }
            self.ohne_sich(ab, bis);
            // "entschied sich gegen den Bau und bat die Buerger fuer Verstaendnis":
            // hat jede Haelfte ihr Verb, gilt jede fuer sich
            let verb = |x: &Self, a: usize, b: usize| (a..b).any(|j| x.verb(j) && x.klein(j) && !x.w(j).ist(art::PA2) && x.w(j).begl == 0);
            if let Some(u) = (ab + 2..bis.saturating_sub(2)).find(|&j| matches!(self.k(j), "und" | "aber" | "oder")).filter(|&u| !self.schon(ab, bis) && verb(self, ab, u) && verb(self, u + 1, bis)) {
                self.verhaeltniswort(ab, u);
                if !self.schon(ab, bis) {
                    self.verhaeltniswort(u + 1, bis);
                }
                if !self.schon(ab, bis) {
                    self.ohne_sich(ab, u);
                }
            }
            self.falsches_sich(ab, bis);
            self.wo_nicht_wohin(ab, bis);
            self.passiv_wem(ab, bis);
            self.wessen(ab, bis);
            // "noch angerufen und ihm gefragt": hier trennt auch "und"
            let mut a = ab;
            while a < bis {
                let mut b = a;
                while b < bis && !self.grenze(b) {
                    b += 1;
                }
                let passiv = (ab..a).any(|j| matches!(self.k(j), "wird" | "werden" | "wurde" | "wurden" | "ist" | "sind"));
                if b > a + 1 && !passiv && !self.schon(ab, bis) {
                    self.nur_wen(a, b);
                }
                a = b + 1;
            }
        }
    }

    /// Was nach dem Verhaeltniswort `j` steht, im richtigen Fall
    fn ergaenzung(&self, j: usize, bis: usize, fall: Lage) -> Option<(usize, String)> {
        if verschmolzen(self.k(j)) != 0 || j + 1 >= bis {
            return None;
        }
        if let Some(g) = self.gruppe(j + 1, None, false).or_else(|| self.gruppe(j + 1, None, true)).filter(|g| g.bis < bis) {
            let t = if fall == 0 || g.lage & fall != 0 { self.wortlaut(g.ab, g.bis).to_string() } else { self.gruppe_richtig(g.ab, g.ab, g.bis, fall).into_iter().next()? };
            return Some((g.bis, t));
        }
        if !self.s[j + 1].gross() {
            return im_fall(self.k(j + 1), if fall == 0 { AKK } else { fall }).map(|t| (j + 1, t.to_string()));
        }
        Some((j + 1, self.z(j + 1).to_string()))
    }

    /// "stolz ueber", "aergerte sich auf", "Angst von", "dachte an dem Bruder"
    fn verhaeltniswort(&mut self, ab: usize, bis: usize) {
        for e in FEST {
            let Some(v) = self.mit_stamm(ab, bis, e.wort) else { continue };
            // "der stolze Vater": nur das Wort, das den Satz traegt
            let w = self.w(v);
            if w.eigenschaft() && !w.ist(art::PRD | art::PA2) && w.pers == 0 {
                continue;
            }
            if e.sich && !(ab..bis).any(|j| matches!(self.k(j), "mich" | "dich" | "sich" | "uns" | "euch")) {
                continue;
            }
            // zwei Verben: dann ist nicht klar, wozu es gehoert
            let anderes = |j: usize| j != v && self.klein(j) && !self.w(j).ist(art::AUX | art::MOD) && (self.nur_verb(j) || self.w(j).ist(art::PA2 | art::INF | art::EIZ) && self.w(j).begl == 0 && !self.w(j).eigenschaft());
            if (ab..bis).any(anderes) {
                continue;
            }
            let da = (ab..bis).any(|j| {
                let k = self.k(j);
                e.recht.iter().any(|r| grundwort(k) == *r || k.strip_prefix("da").or(k.strip_prefix("wo")).is_some_and(|x| x == *r || x.strip_prefix('r') == Some(*r)))
            });
            if da {
                self.fall_danach(e, v, ab, bis);
                return;
            }
            for j in ab..bis.saturating_sub(1) {
                let Some((p, wann)) = e.falsch.iter().filter_map(|x| x.split_once(':')).find(|(p, _)| *p == self.k(j)) else { continue };
                if !self.klein(j) {
                    continue;
                }
                let g = self.gruppe(j + 1, None, false).or_else(|| self.gruppe(j + 1, None, true)).filter(|g| g.bis < bis);
                let bloss = self.hauptwort(j + 1) != 0 && j + 1 < bis && !self.zeitwort(j + 1);
                let passt = match wann {
                    "*" => g.is_some() || bloss || self.mensch(j + 1),
                    "b" => bloss && self.grenze(j + 2),
                    "d" => (g.is_some() || bloss) && !self.mensch(j + 1),
                    "a" => self.mensch(j + 1) || g.as_ref().is_some_and(|g| g.lage & AKK != 0 && g.lage & DAT == 0),
                    _ => self.mensch(j + 1),
                };
                if !passt || g.as_ref().is_some_and(|g| self.zeitwort(g.bis) || self.fremd(g)) {
                    continue;
                }
                let grund = format!("Es heißt „{} {}“, nicht „{}“", e.name, e.recht[0], p);
                if let Some((b, t)) = self.ergaenzung(j, bis, e.fall) {
                    let n = if self.s[j].gross() { oben(e.recht[0]) } else { e.recht[0].to_string() };
                    self.fund(j, b, "object", grund, vec![format!("{n} {t}")]);
                    return;
                }
            }
        }
        for (d, recht, fall, falsch) in DING {
            let Some(i) = (ab..bis).find(|&i| self.z(i) == *d) else { continue };
            if i + 2 < bis && falsch.contains(&self.k(i + 1)) && !matches!(self.k(i.wrapping_sub(1)), "im" | "in") && (self.hauptwort(i + 2) & PLU != 0 || self.gruppe(i + 2, None, false).is_some_and(|g| g.bis < bis && !self.zeitwort(g.bis)) || self.mensch(i + 2)) {
                if let Some((b, t)) = self.ergaenzung(i + 1, bis, *fall) {
                    self.fund(i + 1, b, "object", format!("Es heißt „{d} {recht}“"), vec![format!("{recht} {t}")]);
                    return;
                }
            }
        }
    }

    /// Das richtige Verhaeltniswort, aber der falsche Fall danach
    fn fall_danach(&mut self, e: &Fest, v: usize, ab: usize, bis: usize) {
        let r = e.recht[0];
        if e.fall == 0 || verhaelt(r) != DAT | AKK || (ab..bis).filter(|&j| grundwort(self.k(j)) == r).count() != 1 {
            return;
        }
        let Some(j) = (ab..bis).find(|&j| self.k(j) == r) else { return };
        let grund = format!("Nach „{} {r}“ steht der {}", e.name, if e.fall == DAT { "Dativ (wem?)" } else { "Akkusativ (wen?)" });
        if let Some(g) = self.gruppe(j + 1, None, false).filter(|g| g.bis < bis) {
            let mensch = MENSCHEN.contains(&self.k(g.bis));
            if g.lage == 0 || g.lage & e.fall != 0 || g.lage & (DAT | AKK) == 0 || self.zeitwort(g.bis) || self.fremd(&g) || e.ort && !mensch {
                return;
            }
            // "stolz auf dem Podest": ein Ort, kein Grund
            if e.fall == AKK && !mensch && !e.sich && self.w(v).ist(art::PRD) {
                return;
            }
            let neu = self.gruppe_richtig(j, j + 1, g.bis, e.fall);
            self.fund(j, g.bis, "object", grund, neu);
        } else if j + 1 < bis && !self.s[j + 1].gross() && !self.w(j + 2).eigenschaft() {
            let k = self.k(j + 1);
            let falsch = if e.fall == AKK { matches!(k, "mir" | "dir" | "ihm" | "ihnen") } else { matches!(k, "mich" | "dich" | "ihn") };
            if let Some(n) = im_fall(k, e.fall).filter(|_| falsch) {
                self.fund(j, j + 1, "object", grund, vec![format!("{} {n}", self.z(j))]);
            }
        }
    }

    /// "Wir treffen heute mit Anna", "Sie fuehlt nicht gut", "Ich beeile"
    fn ohne_sich(&mut self, ab: usize, bis: usize) {
        if (ab..bis).any(|j| REFLEXIV.contains(&self.k(j))) {
            return;
        }
        let einer = (ab..bis).any(|j| matches!(self.k(j), "ich" | "du" | "er" | "wir" | "man") || j == ab && self.k(j) == "sie") || self.s[ab].anfang && self.gruppe(ab, None, false).is_some_and(|g| g.lage & NOM != 0 && self.nur_verb(g.bis + 1) && MENSCHEN.contains(&self.k(g.bis)));
        if !einer {
            return;
        }
        // "Das kuemmert niemanden"
        let glieder = self.glieder(ab, bis);
        let wen = (ab + 1..bis).any(|j| matches!(self.k(j), "ihn" | "es" | "sie" | "niemanden" | "jemanden" | "keinen" | "alle" | "was" | "wen" | "den" | "die" | "nichts" | "das") && verhaelt(self.k(j - 1)) == 0) || glieder.iter().any(|g| g.vor.is_none() && g.lage & AKK != 0 && g.lage & NOM == 0);
        let finit = (ab..bis).find(|&j| self.verb(j) && !self.w(j).ist(art::PA2));
        let mut was = None;
        for (w, name) in SICH {
            let Some(v) = self.mit_stamm(ab, bis, w) else { continue };
            let x = self.w(v);
            let hat = (ab..bis).any(|j| matches!(self.k(j), "habe" | "hast" | "hat" | "haben" | "hatte" | "hatten" | "hattest"));
            let traegt = self.nur_verb(v) && !x.ist(art::PA2 | art::INF) || x.ist(art::PA2) && hat && v + 2 >= bis;
            if traegt && !wen {
                was = Some((v, *name));
            }
        }
        if let Some(v) = self.mit_stamm(ab, bis, &["fühl"]).filter(|&v| was.is_none() && self.nur_verb(v)) {
            let mut j = v + 1;
            while matches!(self.k(j), "nicht" | "sehr" | "so" | "ganz" | "gar" | "heute" | "wirklich" | "ich" | "er" | "wir" | "du" | "ziemlich" | "schon" | "gerade") {
                j += 1;
            }
            if j < bis && BEFINDLICH.contains(&self.k(j)) && self.grenze(j + 1) {
                was = Some((v, "sich fühlen"));
            }
        }
        if let Some(v) = self.mit_stamm(ab, bis, &["treffe", "triffst", "trifft", "trefft"]).filter(|&v| was.is_none() && self.nur_verb(v)) {
            let mit = (v + 1..bis.saturating_sub(1)).any(|j| self.k(j) == "mit" && (self.mensch(j + 1) || self.s[j + 1].gross()));
            let anderes = glieder.iter().any(|g| g.vor.is_none() && g.lage & AKK != 0 && !self.zeitwort(g.bis) && g.bis > v);
            if mit && !anderes && !wen && !(ab..bis).any(|j| matches!(self.k(j), "ein" | "zusammen")) {
                was = Some((v, "sich treffen"));
            }
        }
        // "Ich erinnere sein Gesicht noch genau"
        if let Some(v) = self.mit_stamm(ab, bis, &["erinner"]).filter(|&v| was.is_none() && self.nur_verb(v) && !(ab..bis).any(|j| matches!(self.k(j), "an" | "ans" | "am" | "daran" | "woran"))) {
            if let Some(g) = glieder.iter().find(|g| g.ab == v + 1 && g.vor.is_none() && g.lage & AKK != 0 && !MENSCHEN.contains(&self.k(g.bis)) && g.ab != g.bis) {
                let neu = format!("{} {} an {}", self.z(v), self.rueckwaerts(ab, bis), self.wortlaut(g.ab, g.bis));
                self.fund(v, g.bis, "object", "Es heißt „sich an etwas erinnern“".into(), vec![neu]);
                return;
            }
        }
        // "Er setzte an den Tisch"
        if let Some(v) = self.mit_stamm(ab, bis, &["setzte", "setzt", "legte", "stellte", "lehnte"]).filter(|&v| was.is_none() && self.nur_verb(v) && v == ab + 1 && !(v + 1..bis).any(|j| matches!(self.k(j), "ihn" | "es" | "sie" | "alles" | "nichts" | "was" | "das" | "alle"))) {
            let wohin = matches!(self.k(v + 1), "an" | "neben" | "in" | "ins" | "ans" | "unter" | "hinter") || self.k(v + 1) == "auf" && !self.k(v).starts_with("setz");
            let ziel = glieder.iter().any(|g| g.vor == Some(v + 1) && g.lage & AKK != 0 && g.lage & DAT == 0);
            if wohin && ziel && !glieder.iter().any(|g| g.vor.is_none() && g.lage & AKK != 0) {
                was = Some((v, if self.k(v).starts_with("setz") { "sich setzen" } else if self.k(v).starts_with("leg") { "sich legen" } else if self.k(v).starts_with("lehn") { "sich lehnen" } else { "sich stellen" }));
            }
        }
        let Some((v, name)) = was else { return };
        let r = self.rueckwaerts(ab, bis);
        // wohin damit: hinter das gebeugte Verb oder das Fuerwort danach, im
        // Nebensatz hinter den, der es tut
        let p = finit.filter(|&f| f == v || self.w(f).ist(art::AUX | art::MOD)).unwrap_or(v);
        let wer = |j: usize| matches!(self.k(j), "ich" | "du" | "er" | "wir" | "man" | "sie");
        let (a, b) = if p + 1 < bis && wer(p + 1) {
            (p, p + 1)
        } else if let Some(j) = (ab..p).find(|&j| wer(j)).filter(|_| p > ab + 1 && self.grenze(p + 1)) {
            (j, j)
        } else {
            (p, p)
        };
        let neu = format!("{} {r}", self.wortlaut(a, b));
        self.fund(a, b, "object", format!("Hier fehlt „{r}“: es heißt „{name}“"), vec![neu]);
    }

    /// "Ich freue sich", "Wir haben sich getroffen"
    fn falsches_sich(&mut self, ab: usize, bis: usize) {
        let Some(i) = (ab..bis).find(|&j| self.k(j) == "sich") else { return };
        let andere = |j: usize| matches!(self.k(j), "er" | "sie" | "es" | "man" | "das" | "wer" | "was" | "die" | "der" | "jeder" | "niemand" | "jemand" | "alle" | "und" | "als" | "wie" | "zu" | "an" | "für" | "von" | "dies") || self.w(j).ist(art::EIZ);
        if self.schon(ab, bis) || (ab..bis).any(andere) {
            return;
        }
        let wer: Vec<usize> = (ab..bis).filter(|&j| matches!(self.k(j), "ich" | "du" | "wir")).collect();
        let [w] = wer[..] else { return };
        let person = match self.k(w) {
            "ich" => 1,
            "du" => 2,
            _ => 8,
        };
        let verb = |j: usize| self.verb(j) && self.w(j).pers & person != 0;
        if !(w > ab && verb(w - 1) || w + 1 < bis && verb(w + 1) || verb(bis - 1)) {
            return;
        }
        // "Ich sah den Mann sich umdrehen"
        let glieder = self.glieder(ab, bis);
        if glieder.iter().any(|g| g.vor.is_none() && g.lage & AKK != 0 && g.bis < i) {
            return;
        }
        let dativ = glieder.iter().any(|g| g.vor.is_none() && g.lage & AKK != 0 && !self.zeitwort(g.bis) && g.ab > i);
        let n = match (self.k(w), dativ) {
            ("ich", true) => "mir",
            ("ich", _) => "mich",
            ("du", true) => "dir",
            ("du", _) => "dich",
            _ => "uns",
        };
        self.fund(i, i, "object", format!("Zu „{}“ gehört „{n}“, nicht „sich“", self.z(w)), vec![n.into()]);
    }

    /// "Das Bild haengt an die Wand", "Er hat in die Schule viel gelernt"
    fn wo_nicht_wohin(&mut self, ab: usize, bis: usize) {
        if self.schon(ab, bis) {
            return;
        }
        if self.s[ab].anfang && matches!(self.k(ab), "in" | "an" | "auf" | "zwischen" | "unter" | "über" | "hinter" | "neben" | "vor") && !(ab..bis).any(|j| self.w(j).ist(art::PA2 | art::INF) && !self.s[j].gross() && self.w(j).begl == 0 || matches!(self.k(j), "hinein" | "hinaus")) {
            if let Some(g) = self.gruppe(ab + 1, None, false).filter(|g| g.lage & AKK != 0 && g.lage & (DAT | GEN) == 0 && !self.zeitwort(g.bis) && (matches!(self.k(g.bis + 1), "gibt" | "gab") && self.k(g.bis + 2) == "es" || matches!(self.k(g.bis + 1), "ist" | "war" | "sind" | "waren" | "wohnt" | "wohnte" | "wohnen" | "lebt" | "lebte" | "herrscht" | "herrschte" | "liegt" | "lag" | "liegen" | "lagen" | "steht" | "stand" | "stehen" | "standen" | "hing" | "hingen" | "sitzt" | "saß" | "saßen" | "brannte" | "brannten") && self.k(g.bis + 2) != "es" && g.bis + 2 < bis)) {
                let neu = self.gruppe_richtig(ab, g.ab, g.bis, DAT);
                self.fund(ab, g.bis, "object", format!("Wo? Hier steht nach „{}“ der Dativ", self.z(ab)), neu);
                return;
            }
        }
        let voll = |j: &usize| self.klein(*j) && !self.w(*j).eigenschaft() && (self.nur_verb(*j) || self.w(*j).ist(art::PA2 | art::INF | art::EIZ) && self.w(*j).begl == 0) && !(self.w(*j).ist(art::AUX) && self.w(*j).pers != 0);
        let verben: Vec<usize> = (ab..bis).filter(voll).collect();
        let [v] = verben[..] else { return };
        let k = self.k(v);
        let finit = self.nur_verb(v) && LAGE_VERB.iter().any(|x| k.starts_with(x));
        let bewegt = |j: usize| matches!(self.k(j), "bis" | "weit" | "sich" | "hinein" | "hinaus" | "hinauf" | "hin" | "auf" | "über" | "ihn" | "es" | "voll" | "zurück" | "mich" | "dich");
        if !finit && !LAGE_PA2.contains(&k) || (ab..bis).any(bewegt) {
            return;
        }
        let glieder = self.glieder(ab, bis);
        // "haengte das Bild an die Wand", "spielte den Ball in das Tor"
        let wen = |g: &&Glied| g.vor.is_none() && g.lage & AKK != 0 && !self.zeitwort(g.bis);
        if finit && glieder.iter().filter(wen).any(|g| g.lage & NOM == 0) || (k.starts_with("häng") || k.starts_with("spiel")) && (ab..bis).filter(|&j| self.s[j].gross() && (!self.s[j].anfang || self.hauptwort(j) != 0) && !glieder.iter().any(|g| g.vor.is_some() && g.bis == j)).count() != !(ab..bis).any(|j| matches!(self.k(j), "er" | "ich" | "wir" | "du" | "man")) as usize {
            return;
        }
        let hier = |g: &&Glied| g.vor.is_some_and(|p| matches!(self.k(p), "in" | "an" | "unter" | "neben" | "hinter")) && g.lage & AKK != 0 && g.lage & (DAT | GEN) == 0 && !self.zeitwort(g.bis) && g.ab != g.bis;
        let Some(g) = glieder.iter().find(hier) else { return };
        let (p, a, b) = (g.vor.unwrap(), g.ab, g.bis);
        // "stand an die Wand gelehnt"
        if self.w(b + 1).ist(art::PA2) && b + 1 != v || finit && !self.grenze(b + 1) && self.w(b + 1).eigenschaft() {
            return;
        }
        let neu = self.gruppe_richtig(p, a, b, DAT);
        self.fund(p, b, "object", format!("Wo? Hier steht nach „{}“ der Dativ", self.z(p)), neu);
    }

    /// "Er wurde der Schluessel abgenommen"
    fn passiv_wem(&mut self, ab: usize, bis: usize) {
        if self.schon(ab, bis) || !matches!(self.k(ab + 1), "wurde" | "wurden" | "wird" | "werden" | "wurdest" | "wirst" | "werde") || !WEM_PASSIV.contains(&self.k(bis - 1)) {
            return;
        }
        let n = match self.k(ab) {
            "er" => "ihm",
            "ich" => "mir",
            "du" => "dir",
            "wir" => "uns",
            _ => return,
        };
        if self.glieder(ab + 2, bis).iter().any(|g| g.vor.is_none() && g.ab != g.bis && g.lage & NOM != 0 && !self.zeitwort(g.bis)) {
            let n = if self.s[ab].gross() { oben(n) } else { n.to_string() };
            self.fund(ab, ab, "object", format!("„{}“ verlangt hier den Dativ (wem?)", self.z(bis - 1)), vec![n]);
        }
    }

    /// "Wir beduerfen einen Rat", "Sie gedachten den Opfern"
    fn wessen(&mut self, ab: usize, bis: usize) {
        if self.schon(ab, bis) || (ab..bis).any(|j| self.k(j) == "zu" || self.w(j).ist(art::EIZ)) {
            return;
        }
        let v = bis - 1;
        if matches!(self.k(v), "beschuldigt" | "angeklagt" | "bezichtigt" | "verdächtigt" | "beraubt" | "überführt") && (ab..v).any(|j| matches!(self.k(j), "wird" | "wurde" | "wurden" | "werden" | "worden")) {
            let hit = self.glieder(ab, v).into_iter().last().filter(|g| g.vor.is_none() && g.bis + 1 == v && g.ab != g.bis && g.ab > ab && g.lage != 0 && g.lage & (GEN | NOM) == 0 && !self.zeitwort(g.bis));
            if let Some(g) = hit {
                let neu = self.gruppe_richtig(g.ab, g.ab, g.bis, GEN);
                self.fund(g.ab, g.bis, "object", format!("„{}“ verlangt den Genitiv (wessen?)", self.z(v)), neu);
            }
            return;
        }
        let (v, falsch, name) = if let Some(v) = self.mit_stamm(ab, bis, &["bedürf", "bedurf"]).filter(|&v| self.nur_verb(v)) {
            (v, AKK, "bedürfen")
        } else if let Some(v) = self.mit_stamm(ab, bis, &["gedenk", "gedachte"]).filter(|&v| self.nur_verb(v)) {
            (v, DAT, "gedenken")
        } else {
            return;
        };
        let glieder = self.glieder(v + 1, bis);
        // nur das erste dahinter: "den Opfern des Krieges"
        if let Some((a, b)) = glieder.iter().find(|g| g.vor.is_none()).filter(|g| g.ab != g.bis && g.lage != 0 && g.lage & !falsch == 0 && !self.zeitwort(g.bis)).map(|g| (g.ab, g.bis)) {
            let neu = self.gruppe_richtig(a, a, b, GEN);
            self.fund(a, b, "object", format!("„{name}“ verlangt den Genitiv (wessen?)"), neu);
        }
    }

    /// "ihm gefragt", "Sie besuchte dem Freund", "hat sich dem Kopf gestossen"
    fn nur_wen(&mut self, ab: usize, bis: usize) {
        let verben: Vec<usize> = (ab..bis).filter(|&j| self.klein(j) && (self.nur_verb(j) || self.w(j).ist(art::PA2 | art::INF) && self.w(j).begl == 0) && !self.w(j).ist(art::AUX)).collect();
        let [v] = verben[..] else { return };
        let k = self.k(v);
        let wen = nur_wen(k);
        let koerper = KOERPER.contains(&k) && (ab..bis).any(|j| matches!(self.k(j), "sich" | "mir" | "dir"));
        let schon_wen = |j: usize| matches!(self.k(j), "es" | "das" | "was" | "nichts" | "etwas" | "alles" | "viel" | "einen" | "eins" | "zu" | "nach" | "wie" | "als" | "ihn" | "sie" | "wen" | "die" | "den" | "dass") && (j != ab || self.k(j) == "den");
        if !wen && !koerper || (ab..bis).any(schon_wen) {
            return;
        }
        let glieder = self.glieder(ab, bis);
        let vierter = |g: &Glied| g.vor.is_none() && g.lage & AKK != 0 && !self.zeitwort(g.bis);
        if glieder.iter().any(|g| vierter(g) && g.lage & NOM == 0) {
            return;
        }
        let passiv = |j: usize| matches!(self.k(j), "wurde" | "wurden" | "wird" | "werden" | "worden" | "ist" | "war" | "waren" | "sind");
        if !koerper && (ab..bis).any(passiv) {
            return;
        }
        if let Some((a, b)) = glieder.iter().find(|g| g.vor.is_none() && g.ab != g.bis && g.lage != 0 && g.lage & !DAT == 0).map(|g| (g.ab, g.bis)) {
            let neu = self.gruppe_richtig(a, a, b, AKK);
            self.fund(a, b, "object", format!("„{}“ verlangt hier den Akkusativ (wen?)", self.z(v)), neu);
            return;
        }
        if !wen || glieder.iter().any(|g| vierter(g) && g.ab > ab) {
            return;
        }
        for j in ab..bis {
            let frei = j == 0 || verhaelt(self.k(j - 1)) == 0 && !self.w(j - 1).ist(art::PRP);
            if frei && matches!(self.k(j), "ihm" | "mir" | "dir" | "ihnen") && self.klein(j) && (v == j + 1 || j == v + 1) && self.hauptwort(j + 1) == 0 {
                let n = im_fall(self.k(j), AKK).unwrap();
                let n = if self.s[j].gross() { oben(n) } else { n.to_string() };
                self.fund(j, j, "object", format!("„{}“ verlangt den Akkusativ (wen?)", self.z(v)), vec![n]);
                return;
            }
        }
    }
}
