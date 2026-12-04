//! ABC-Notation (Standard 2.1) lesen: ein Lied wird zu Notentext, den das
//! Modell liest. Was es schon prüft und kann, steht hier nicht noch einmal.

use crate::trommel;
use crate::modell::{Strich, tonart_alter, tonart_name, text_schreiben, zerlegen, Ergebnis, Stueck, Tempo, GANZE, KUERZESTE, MAX_STIMMEN, NAMEN};

/// Ob ein Text ABC ist: eine Zeile `X:`, danach eine mit `K:`.
pub fn ist_abc(text: &str) -> bool {
    let mut x = false;
    text.lines().take(2000).any(|z| {
        let z = z.trim_start_matches('\u{feff}');
        x |= z.starts_with("X:");
        x && z.starts_with("K:")
    })
}

/// Die Lieder einer Datei: jedes beginnt mit `X:` und endet mit einer
/// Leerzeile. Ein Dateikopf (vor der ersten Leerzeile und dem ersten `X:`)
/// gilt für alle, soweit ein Lied nicht selbst sagt, was dort steht.
fn lieder(text: &str) -> Vec<Vec<(usize, &str)>> {
    let mut aus: Vec<Vec<(usize, &str)>> = Vec::new();
    let mut kopf: Vec<(usize, &str)> = Vec::new();
    let (mut drin, mut im_kopf) = (false, true);
    for (nr, z) in text.lines().enumerate() {
        let z = z.trim_start_matches('\u{feff}').trim_end();
        im_kopf &= !z.trim().is_empty() && !z.starts_with("X:");
        if im_kopf && ["M:", "L:", "C:", "U:", "m:", "%%"].iter().any(|f| z.starts_with(f)) { kopf.push((nr + 1, z)); }
        if z.starts_with("X:") { aus.push(Vec::new()); drin = true; }
        if z.trim().is_empty() { drin = false; }
        if drin { aus.last_mut().unwrap().push((nr + 1, z)); }
    }
    for l in aus.iter_mut().filter(|_| !kopf.is_empty()) {
        let eigene: Vec<&str> = l.iter().take_while(|z| !z.1.starts_with("K:")).map(|z| z.1).collect();
        let neu: Vec<_> = kopf.iter().filter(|k| !"MLC".contains(&k.1[..1]) || !eigene.iter().any(|z| z.starts_with(&k.1[..2]))).copied().collect();
        l.splice(1..1, neu);
    }
    aus
}

/// Was in einem Lied für etwas anderes steht: `m:~n2 = (3o/n/m/ n` (ein `n`
/// ist jede Note, die Buchstaben darum liegen höher und tiefer) und
/// `U:T = !trill!` (ein Zeichen für eine Verzierung).
#[derive(Default)]
struct Makros { makros: Vec<[Vec<char>; 2]>, zeichen: Vec<[Vec<char>; 2]> }

impl Makros {
    fn merken(&mut self, art: char, wert: &str) -> Ergebnis<()> {
        let (a, b) = wert.split_once('=').map(|(a, b)| (a.trim(), b.trim())).filter(|a| !a.0.is_empty())
            .ok_or_else(|| format!("{}:{} -- erwartet {}", art, wert, if art == 'm' { "etwa m:~g2 = {a}g{f}g" } else { "etwa U:T = !trill!" }))?;
        let b = if matches!(b, "!nil!" | "!none!" | "+nil+" | "+none+") { "" } else { b };
        let liste = if art == 'm' { &mut self.makros } else { &mut self.zeichen };
        let neu = [a.chars().collect::<Vec<_>>(), b.chars().collect()];
        liste.retain(|m| m[0] != neu[0]);
        liste.push(neu);
        // das längere zuerst
        liste.sort_by_key(|m| std::cmp::Reverse(m[0].len()));
        Ok(())
    }

    fn ersetzen(&self, z: Vec<char>) -> Vec<char> { ersetzen(&self.zeichen, ersetzen(&self.makros, z, true), false) }
}

/// Eine Notenzeile mit dem, wofür ihre Makros stehen -- nicht in Texten,
/// Verzierungen (`!…!`) und Feldern (`[K:G]`).
fn ersetzen(makros: &[[Vec<char>; 2]], z: Vec<char>, noten: bool) -> Vec<char> {
    if makros.is_empty() { return z; }
    let mut aus = Vec::with_capacity(z.len());
    let mut i = 0;
    while i < z.len() {
        let zu = match z[i] {
            c @ ('"' | '!') => Some(c),
            '[' if z.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) && z.get(i + 2) == Some(&':') => Some(']'),
            _ => None,
        };
        if let Some(n) = zu.and_then(|c| z[i + 1..].iter().position(|q| *q == c)) {
            aus.extend(&z[i..i + n + 2]);
            i += n + 2;
            continue;
        }
        match makros.iter().find_map(|m| Some((&m[1], passt(&m[0], &z[i..], noten)?))) {
            Some((neu, (n, note))) => {
                i += n;
                match note { None => aus.extend(neu), Some(stufe) => versetzen(neu, stufe, &mut aus) }
            }
            None => { aus.push(z[i]); i += 1; }
        }
    }
    aus
}

/// Ob hier `muster` steht: wie lang es ist und, wo es ein `n` hat, welche Note
/// (ab C, sieben je Oktave).
fn passt(muster: &[char], z: &[char], noten: bool) -> Option<(usize, Option<i32>)> {
    let (mut i, mut stufe) = (0, None);
    for &m in muster {
        let c = *z.get(i)?;
        i += 1;
        if !(noten && m == 'n') { if c != m { return None; } continue; }
        let s = "CDEFGABcdefgab".find(c)? as i32;
        let mut o = 0;
        while let Some(d) = z.get(i).and_then(|c| match c { '\'' => Some(7), ',' => Some(-7), _ => None }) { o += d; i += 1; }
        stufe = Some(s + o);
    }
    // `~G2` ist kein `~G2/` und kein `~G24`
    let weiter = muster.last()?.is_ascii_digit() && z.get(i).is_some_and(|c| c.is_ascii_digit() || *c == '/');
    (!weiter).then_some((i, stufe))
}

/// Die Buchstaben h bis z um `n` herum als Noten um `stufe`.
fn versetzen(neu: &[char], stufe: i32, aus: &mut Vec<char>) {
    let mut drin = false;
    for &c in neu {
        drin ^= c == '!';
        if drin || !('h'..='z').contains(&c) { aus.push(c); continue; }
        let s = stufe + c as i32 - 'n' as i32;
        let oktave = s.div_euclid(7);
        aus.push(b"CDEFGABcdefgab"[(s.rem_euclid(7) + if oktave > 0 { 7 } else { 0 }) as usize] as char);
        for _ in 1..oktave { aus.push('\''); }
        for _ in oktave..0 { aus.push(','); }
    }
}

/// Die Titel der Lieder einer Datei.
pub fn titel(text: &str) -> Vec<String> {
    lieder(text).iter().map(|l| l.iter().find_map(|(_, z)| z.strip_prefix("T:")).unwrap_or("").trim().to_string()).collect()
}

/// Das Lied `nr` (ab 0) einer Datei.
pub fn lesen(text: &str, nr: usize) -> Ergebnis<Stueck> {
    let alle = lieder(text);
    let lied = alle.get(nr).ok_or_else(|| format!("ABC hat {} Lieder, keins mit der Nummer {}", alle.len(), nr))?;
    let mut s = Stueck::neu();
    s.lesen(&notentext(lied)?).map_err(|e| format!("ABC: {}", e))?;
    s.enden_kuerzen();
    Ok(s)
}

#[derive(Clone, Default)]
struct Note {
    /// Vor ihr: Akkordsymbol, Stärke, Vorschlag.
    vor: String,
    /// Nachschläge hinter ihr.
    nach: String,
    /// Mit ihr beginnt eine Triole.
    tuole: Option<(i64, i64)>,
    toene: Vec<(String, bool)>,
    /// Geschriebene Ticks; leere `toene`: eine Pause (`unsichtbar`: nur Zeit).
    dauer: i64,
    unsichtbar: bool,
    /// Eine Taktpause (`Z`): so lang wie der Takt.
    ganz: bool,
    marken: String,
    auf: usize,
    zu: usize,
    /// Ist die Fortsetzung eines Haltebogens.
    weiter: bool,
    silben: Vec<String>,
    /// Mit ihr endet die Triole.
    tuole_zu: bool,
    /// Das Verhältnis der Triole, in der sie steht.
    mal: Option<(i64, i64)>,
}

#[derive(Clone, Default)]
struct Takt {
    noten: Vec<Note>,
    /// Was im selben Takt noch einmal von vorn beginnt (`&`).
    neben: Vec<Vec<Note>>,
    /// Klingende Ticks und die Länge nach der Taktart.
    laenge: i64,
    voll: i64,
    /// Ein Taktwechsel am Anfang, was sonst dort steht (`key=G`, `segno`) und
    /// was am Ende (`fine`).
    zeit: String,
    vor: String,
    ende: String,
    auf: bool,
    zu: bool,
    strich: Strich,
    volta: String,
}

/// Was für eine Stimme gerade gilt.
#[derive(Clone)]
struct Stimme {
    id: String,
    lage: Lage,
    kopf: String,
    /// Oktaven, um die ihre Noten klingend versetzt sind.
    oktave: i32,
    takte: Vec<Takt>,
    takt: Takt,
    /// Vorzeichen im Takt je Stufe, und was die letzte Note band.
    vorzeichen: [Option<i32>; 7],
    gebunden: Vec<(i32, i32, i32)>,
    letzte: Vec<(i32, i32, i32)>,
    /// Dasselbe je Schicht eines Takts (`&`) und die, in der sie gerade ist.
    schichten: Vec<[Vec<(i32, i32, i32)>; 2]>,
    schicht: usize,
    /// Ist selbst nur eine Schicht: schweigt unsichtbar.
    neben: bool,
    /// Was auf die nächste Note wartet.
    vor: String,
    marken: String,
    auf: usize,
    faktor: (i64, i64),
    /// Eine offene Triole: noch so viele Noten, Verhältnis.
    tuole: Option<(usize, i64, i64)>,
    tuole_auf: Option<(i64, i64)>,
    /// Schlagzeug: welches Instrument ein Ton ist (`%%MIDI drummap`).
    trommeln: Vec<((i32, i32, i32), u8)>,
    /// Wo die letzte Notenzeile beginnt (Takt, Note) -- für `w:`.
    zeile: (usize, usize),
    strophe: usize,
}

/// Notenlänge, Takt und Tonart, bis ein Feld sie in der Stimme ändert.
#[derive(Clone)]
struct Lage {
    einheit: i64,
    voll: i64,
    dreier: bool,
    tonart: i32,
    eigene: [Option<i32>; 7],
}

/// `K:`: Vorzeichen (ohne Tonart `None`), abweichende Stufen und der Rest
/// (`clef=bass`).
fn tonart(t: &str) -> Ergebnis<(Option<i32>, [Option<i32>; 7], String)> {
    let mut eigene = [None; 7];
    let mut rest = Vec::new();
    let mut worte = t.split_whitespace().peekable();
    let erstes = worte.peek().copied().unwrap_or("");
    let z: Vec<char> = erstes.chars().collect();
    let mut n = 0;
    let mut da = true;
    if erstes == "HP" || erstes == "Hp" {
        n = if erstes == "Hp" { 2 } else { 0 };
        worte.next();
    } else if let Some(g) = z.first().and_then(|c| "FCGDAEB".find(*c)) {
        worte.next();
        n = g as i32 - 1;
        let mut i = 1;
        while let Some(c) = z.get(i).filter(|c| **c == '#' || **c == 'b') { n += if *c == '#' { 7 } else { -7 }; i += 1; }
        let mut art: String = z[i..].iter().collect::<String>().to_lowercase();
        let modus = |a: &str| -> Option<i32> {
            if a == "m" { return Some(-3); }
            [("maj", 0), ("ion", 0), ("mix", -1), ("dor", -2), ("min", -3), ("aeo", -3), ("phr", -4), ("loc", -5), ("lyd", 1)].iter().find(|m| a.starts_with(m.0)).map(|m| m.1)
        };
        if art.is_empty() {
            if let Some(w) = worte.peek().filter(|w| modus(&w.to_lowercase()).is_some()) { art = w.to_lowercase(); worte.next(); }
        }
        if !art.is_empty() { n += modus(&art).ok_or_else(|| format!("K:{} -- die Tonart kennt das Modul nicht", t))?; }
    } else if erstes == "none" {
        worte.next();
    } else { da = !erstes.contains('=') && alter(&z).0.is_some() || t.is_empty(); }
    if !(-7..=7).contains(&n) { return Err(format!("K:{} -- mehr als sieben Vorzeichen", t)); }
    for w in worte {
        let c: Vec<char> = w.chars().collect();
        if let (Some(a), Some(s)) = (alter(&c).0, c.last().and_then(|c| NAMEN.iter().position(|n| *n == c.to_ascii_lowercase()))) {
            if c.len() <= 3 { eigene[s] = Some(a); continue; }
        }
        if w == "exp" { n = 0; } else { rest.push(w); }
    }
    Ok((da.then_some(n), eigene, rest.join(" ")))
}

/// Ein Vorzeichen vor einem Tonnamen (`^` `_` `=`) und wie viele Zeichen es hat.
fn alter(z: &[char]) -> (Option<i32>, usize) {
    match z {
        // Vierteltöne (Ton::zeichen): einen halben oder anderthalb Schritte
        ['^', '3', '/', '2', ..] => (Some(11), 4),
        ['_', '3', '/', '2', ..] => (Some(8), 4),
        ['^', '/', '2', ..] => (Some(10), 3),
        ['_', '/', '2', ..] => (Some(9), 3),
        ['^', '/', ..] => (Some(10), 2),
        ['_', '/', ..] => (Some(9), 2),
        ['^', '^', ..] => (Some(2), 2),
        ['_', '_', ..] => (Some(-2), 2),
        ['^', ..] => (Some(1), 1),
        ['_', ..] => (Some(-1), 1),
        ['=', ..] => (Some(0), 1),
        _ => (None, 0),
    }
}

/// Eine Länge hinter einer Note (`2`, `/`, `3/2`, `//`) als Bruch.
fn laenge(z: &[char], i: &mut usize) -> (i64, i64) {
    let zahl = |i: &mut usize| {
        let a = *i;
        while z.get(*i).is_some_and(|c| c.is_ascii_digit()) { *i += 1; }
        z[a..*i].iter().collect::<String>().parse::<i64>().ok().filter(|n| *n > 0 && *n < 1000)
    };
    let oben = zahl(i).unwrap_or(1);
    let mut unten = 1;
    while z.get(*i) == Some(&'/') {
        *i += 1;
        unten *= zahl(i).unwrap_or(2);
    }
    (oben, unten)
}

/// Schlüssel und Namen einer Stimme (`clef=bass name="Cello" snm="Vc."`) als
/// Notentext, dazu die Oktaven, um die sie anders klingt.
fn stimmkopf(t: &str) -> (String, i32) {
    let mut aus = String::new();
    let (mut name, mut kurz) = ("", "");
    let mut oktave = 0;
    let mut rest = t.trim();
    while !rest.is_empty() {
        let ende = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let (k, r) = rest.split_at(ende);
        let (wert, r) = match r.strip_prefix('=') {
            Some(r) if r.starts_with('"') => r[1..].split_once('"').unwrap_or((&r[1..], "")),
            Some(r) => r.split_at(r.find(char::is_whitespace).unwrap_or(r.len())),
            None => ("", r),
        };
        rest = r.trim_start();
        let schluessel = if k == "clef" { wert } else if wert.is_empty() { k } else { "" };
        let grund = schluessel.trim_end_matches(['-', '+', '8', '1', '2', '3', '4']);
        let acht = if schluessel.contains("-8") { -1 } else if schluessel.contains("+8") { 1 } else { 0 };
        let clef = match (grund, acht) {
            ("treble" | "G", -1) => "treble8vb", ("treble" | "G", 1) => "treble8va", ("treble" | "G", _) => "treble",
            ("bass" | "F", -1) => "bass8vb", ("bass" | "F", _) => "bass",
            ("perc" | "percussion", _) => "percussion", ("alto" | "C", _) => "alto", ("tenor", _) => "tenor",
            ("soprano", _) => "soprano", ("mezzosoprano", _) => "mezzosoprano", ("baritone", _) => "baritone", _ => "",
        };
        if !clef.is_empty() { aus.push_str(&format!(" clef={}", clef)); oktave += acht; }
        match k {
            "name" | "nm" => name = wert,
            "snm" | "subname" | "sname" => kurz = wert,
            "octave" => oktave += wert.parse::<i32>().unwrap_or(0),
            _ => {}
        }
    }
    if !name.is_empty() {
        aus.push_str(&format!(" part={}", text_schreiben(name)));
        if !kurz.is_empty() { aus.push_str(&format!(" abbr={}", text_schreiben(kurz))); }
    }
    (aus, oktave)
}

/// `M:` als `time=` und die Länge eines Takts.
fn taktart(t: &str) -> Ergebnis<(String, i64, bool)> {
    let t = t.trim().replace(['(', ')', ' '], "");
    let text = match t.as_str() { "none" | "" => "free".to_string(), "C" => "common".to_string(), "C|" => "cut".to_string(), _ => t.clone() };
    let ((z, n), _) = crate::taktart::lesen(&text).map_err(|_| format!("M:{} -- diese Taktart kann das Modul nicht", t))?;
    Ok((format!(" time={}", text), GANZE * z / n, n == 8 && z % 3 == 0))
}

/// `Q:` als Tempo und Text.
fn tempo(t: &str, einheit: i64) -> String {
    let mut aus = String::new();
    let mut ohne = String::new();
    let mut drin = false;
    let mut text = String::new();
    for c in t.chars() { if c == '"' { drin = !drin; } else if drin { text.push(c); } else { ohne.push(c); } }
    let (schlag, zahl) = ohne.split_once('=').unwrap_or(("", &ohne));
    let schlag: i64 = schlag.split_whitespace().filter_map(|b| { let (a, b) = b.split_once('/')?; Some(GANZE * a.trim().parse::<i64>().ok()?.clamp(0, 64) / b.trim().parse::<i64>().ok().filter(|b| *b > 0)?) }).sum();
    let schlag = if schlag > 0 { schlag } else { einheit };
    if let Ok(zahl) = zahl.trim().parse::<f64>() {
        // ein Schlag, für den es keine einzelne Note gibt, wird zu Vierteln
        let tempo = Tempo { zahl, wert: Some(schlag) };
        let einfach = matches!(zerlegen(schlag)[..], [(w, 0 | 1, _)] if w >= GANZE / 16);
        let tempo = if einfach { tempo } else { Tempo { zahl: (tempo.viertel() * 100.0).round() / 100.0, wert: Some(GANZE / 4) } };
        aus.push_str(&format!(" tempo={}", tempo.text()));
    }
    if !text.trim().is_empty() { aus.push_str(&format!(" above={}", text_schreiben(text.trim()))); }
    aus
}

/// Eine Verzierung (`!trill!`, `T`): Marke an der Note, Wort davor, Wort am
/// Anfang oder am Ende des Takts.
fn verzierung(n: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    let marke = match n {
        "." | "staccato" => "-.", "T" | "trill" => "-tr", "H" | "fermata" => "-fermata", "L" | ">" | "accent" | "emphasis" => "->",
        "M" | "lowermordent" | "mordent" => "-mordent", "P" | "uppermordent" | "pralltriller" => "-prall",
        "~" | "roll" | "turn" => "-turn", "invertedturn" => "-iturn", "u" | "upbow" => "-up", "v" | "downbow" => "-down",
        "tenuto" => "--", "wedge" => "-wedge", "^" | "marcato" => "-^", "arpeggio" => "-arp", "breath" => "-breath",
        "/" => "-trem1", "//" => "-trem2", "///" => "-trem3",
        "0" => "-0", "1" => "-1", "2" => "-2", "3" => "-3", "4" => "-4", "5" => "-5", _ => "",
    };
    let vor = match n {
        "ppp" | "pppp" => " !ppp", "pp" => " !pp", "p" => " !p", "mp" => " !mp", "mf" => " !mf", "f" => " !f", "ff" => " !ff", "fff" | "ffff" => " !fff", "sfz" => " !sfz",
        "crescendo(" | "<(" => " !cresc", "diminuendo(" | ">(" => " !dim", "crescendo)" | "<)" | "diminuendo)" | ">)" => " !end",
        "ped" => " ped", "ped-up" => " pedoff", _ => "",
    };
    let anfang = match n { "S" | "segno" => " segno", "O" | "coda" => " coda", _ => "" };
    let ende = match n { "fine" => " fine", "dacapo" | "D.C." => " dc", "D.S." => " ds", "dacoda" => " tocoda", _ => "" };
    (marke, vor, anfang, ende)
}

impl Stimme {
    fn neu(id: &str, lage: &Lage) -> Stimme {
        Stimme { id: id.to_string(), lage: lage.clone(), kopf: String::new(), oktave: 0, takte: vec![], takt: Takt::default(), vorzeichen: [None; 7], gebunden: vec![], letzte: vec![], schichten: vec![], schicht: 0, neben: false, vor: String::new(),
                 marken: String::new(), auf: 0, faktor: (1, 1), tuole: None, tuole_auf: None, trommeln: vec![], zeile: (0, 0), strophe: 0 }
    }

    /// Ein Ton bei `i`: der Notentext und (Stufe, Vorzeichen, Oktave).
    fn ton(&mut self, z: &[char], i: &mut usize) -> Option<(String, (i32, i32, i32))> {
        let (zeichen, n) = alter(&z[*i..]);
        let c = *z.get(*i + n)?;
        let stufe = NAMEN.iter().position(|q| *q == c.to_ascii_lowercase())?;
        *i += n + 1;
        let mut oktave = 4 + c.is_ascii_lowercase() as i32 + self.oktave;
        while let Some(c) = z.get(*i).filter(|c| matches!(c, '\'' | ',')) { oktave += if *c == ',' { -1 } else { 1 }; *i += 1; }
        // (ein Vorzeichen gilt im Takt für alle Oktaven, ein gebundener Ton behält seins)
        let vorher = self.gebunden.iter().find(|g| (g.0, g.2) == (stufe as i32, oktave)).map(|g| g.1);
        if let Some(a) = zeichen { self.vorzeichen[stufe] = Some(a); }
        let a = zeichen.or(vorher).or(self.vorzeichen[stufe]).or(self.lage.eigene[stufe]).unwrap_or_else(|| tonart_alter(self.lage.tonart, stufe as i32));
        if self.kopf.contains(" clef=percussion") {
            let form = if a == 0 { trommel::Form::Normal } else { trommel::Form::Kreuz };
            let m = self.trommeln.iter().find(|t| t.0 == (stufe as i32, a, oktave)).map(|t| t.1).unwrap_or_else(|| trommel::an_der_lage(stufe as i32, oktave, form));
            return Some((trommel::name(m), (stufe as i32, a, oktave)));
        }
        let vz = match a { -2 => "bb", -1 => "b", 1 => "#", 2 => "##", 8 => "bb+", 9 => "b+", 10 => "+", 11 => "#+", _ => "" };
        Some((format!("{}{}{}", NAMEN[stufe], vz, oktave), (stufe as i32, a, oktave)))
    }

    fn note_hinzu(&mut self, mut n: Note, nr: usize) -> Ergebnis<()> {
        n.dauer = n.dauer * self.faktor.0 / self.faktor.1;
        self.faktor = (1, 1);
        n.vor = std::mem::take(&mut self.vor) + &n.vor;
        if !n.toene.is_empty() {
            n.marken = std::mem::take(&mut self.marken);
            n.auf = std::mem::take(&mut self.auf);
        } else if std::mem::take(&mut self.marken).contains("-fermata") { n.marken = "-fermata".into(); }
        if n.dauer < KUERZESTE || n.dauer % KUERZESTE != 0 { return Err(format!("ABC Zeile {}: eine Note kuerzer als eine Vierundsechzigstel", nr)); }
        n.tuole = self.tuole_auf.take();
        n.mal = self.tuole.map(|t| (t.1, t.2));
        if let Some((rest, _, _)) = self.tuole.as_mut() {
            *rest -= 1;
            if *rest == 0 { n.tuole_zu = true; self.tuole = None; }
        }
        self.takt.noten.push(n);
        Ok(())
    }

    /// Zur Schicht `n` des Takts (`&`, 0 nach dem Taktstrich).
    fn zur_schicht(&mut self, n: usize) {
        if n == self.schicht { return; }
        self.schichten.resize_with(self.schichten.len().max(n.max(self.schicht) + 1), Default::default);
        self.schichten[self.schicht] = [std::mem::take(&mut self.gebunden), std::mem::take(&mut self.letzte)];
        [self.gebunden, self.letzte] = std::mem::take(&mut self.schichten[n]);
        self.schicht = n;
        if n > 0 { self.takt.neben.push(std::mem::take(&mut self.takt.noten)); }
        else {
            let letzte = std::mem::take(&mut self.takt.noten);
            self.takt.neben.push(letzte);
            self.takt.noten = self.takt.neben.remove(0);
        }
        self.vorzeichen = [None; 7];
    }

    /// Ein Taktstrich: schließt den Takt, oder trifft (am Zeilenanfang) den davor.
    fn strich(&mut self, s: &str) {
        let (zu, auf) = (s.starts_with(':'), s.ends_with(':'));
        let art = match s {
            _ if zu || auf => Strich::Einfach,
            "[|]" => Strich::Unsichtbar,
            ".|" => Strich::Gepunktet,
            _ if s.contains("|]") => Strich::Schluss,
            _ if s.contains("||") || s.contains("[|") => Strich::Doppelt,
            _ => Strich::Einfach,
        };
        self.vorzeichen = [None; 7];
        // (kleine Noten vor dem Taktstrich gehören zur Note davor)
        while let Some(i) = self.vor.find(" {grace") {
            let bis = self.vor[i..].find('}').map_or(self.vor.len(), |n| i + n + 1);
            let nach: String = self.vor.drain(i..bis).collect();
            if let Some(n) = self.letzte_note() { n.nach.push_str(&nach.replace("{grace/", "{after").replace("{grace", "{after")); }
        }
        self.zur_schicht(0);
        if !self.takt.noten.is_empty() {
            let mut t = std::mem::take(&mut self.takt);
            t.voll = self.lage.voll;
            self.takte.push(t);
        }
        if let Some(t) = self.takte.last_mut().filter(|_| self.takt.volta.is_empty()) { t.zu |= zu; if art != Strich::Einfach { t.strich = art; } }
        self.takt.auf |= auf;
    }

    /// Silben einer Zeile `w:` auf die Noten der Notenzeile davor.
    fn lied(&mut self, t: &str) {
        let mut worte: Vec<String> = Vec::new();
        let mut neu = true;
        for c in t.chars() {
            match c {
                ' ' | '\t' => neu = true,
                '_' | '*' | '|' => { worte.push(c.to_string()); neu = true; }
                '-' => match worte.last_mut() {
                    // ein zweites `-` hält die Silbe über eine Note mehr
                    Some(w) if !neu && !w.ends_with('-') => { w.push('-'); neu = true; }
                    _ => { worte.push("_".into()); neu = true; }
                },
                _ => {
                    let c = if c == '~' { '\u{203f}' } else { c };
                    if neu { worte.push(String::new()); neu = false; }
                    worte.last_mut().unwrap().push(c);
                }
            }
        }
        let mut worte = worte.into_iter().peekable();
        let n = self.strophe;
        self.strophe += 1;
        if n >= 4 { return; }
        let (ab_takt, ab_note) = self.zeile;
        let offen = self.takte.len();
        for (m, takt) in self.takte.iter_mut().chain(std::iter::once(&mut self.takt)).enumerate().skip(ab_takt) {
            for (i, note) in takt.noten.iter_mut().enumerate() {
                if (m == ab_takt && i < ab_note) || note.toene.is_empty() { continue; }
                if note.weiter { worte.next_if(|w| w == "_"); continue; }
                if worte.peek().is_some_and(|w| w == "|") { break; }
                let Some(w) = worte.next() else { return };
                if w == "*" { continue; }
                note.silben.resize(n.max(note.silben.len()), String::new());
                note.silben.push(w);
            }
            if m < offen { worte.next_if(|w| w == "|"); }
        }
    }
}

/// Ein Lied als Notentext.
fn notentext(lied: &[(usize, &str)]) -> Ergebnis<String> {
    let mut lage = Lage { einheit: 0, voll: GANZE, dreier: false, tonart: 0, eigene: [None; 7] };
    let mut kopf = String::new();
    let mut tempi = Vec::new();
    let mut stimmen: Vec<Stimme> = Vec::new();
    let mut jetzt = 0usize;
    // Stimmen, die in einem System stehen (`%%score (1 2) 3`).
    let mut gruppen: Vec<Vec<String>> = Vec::new();
    let (mut titel, mut komponist) = (0, false);
    let mut musik = false;
    let mut tempo_steht = true;
    let mut makros = Makros::default();
    for &(nr, zeile) in lied {
        let fehler = |t: String| if t.starts_with("ABC") { t } else { format!("ABC Zeile {}: {}", nr, t) };
        if let Some(g) = zeile.strip_prefix("%%score").or_else(|| zeile.strip_prefix("%%staves")) {
            let mut offen = false;
            for w in g.replace('(', " ( ").replace(')', " ) ").replace(['[', ']', '{', '}', '|'], " ").split_whitespace() {
                match w {
                    "(" => { offen = true; gruppen.push(vec![]); }
                    ")" => offen = false,
                    _ if offen => gruppen.last_mut().unwrap().push(w.to_string()),
                    _ => gruppen.push(vec![w.to_string()]),
                }
            }
            continue;
        }
        if let Some(p) = zeile.strip_prefix("%%MIDI program").and_then(|p| p.split_whitespace().last()?.parse::<i32>().ok()).filter(|p| (0..128).contains(p)) {
            if let Some(s) = stimmen.get_mut(jetzt).filter(|s| s.takte.is_empty() && !s.kopf.contains(" program=")) { s.kopf.push_str(&format!(" program={}", p + 1)); }
        }
        if let Some((ton, m)) = zeile.strip_prefix("%%MIDI drummap").and_then(|t| t.trim().split_once(char::is_whitespace)) {
            let grund = Lage { tonart: 0, eigene: [None; 7], ..lage.clone() };
            let ton = Stimme::neu("", &grund).ton(&ton.chars().collect::<Vec<_>>(), &mut 0);
            if let (Some((_, t)), Some(m), Some(s)) = (ton, m.trim().parse().ok().filter(|m| (1..128).contains(m)), stimmen.get_mut(jetzt)) { s.trommeln.push((t, m)); }
        }
        if zeile.strip_prefix("%%printtempo").is_some_and(|t| matches!(t.trim(), "0" | "false")) { tempo_steht = false; }
        let zeile = ohne_kommentar(zeile);
        if zeile.trim().is_empty() { continue; }
        let z: Vec<char> = zeile.chars().collect();
        // (`c:|` ist Musik)
        if z.len() > 1 && z[1] == ':' && z[0].is_ascii_alphabetic() && !matches!(z.get(2), Some('|' | ':')) {
            let wert = zeile[2..].trim();
            let klar = || text_schreiben(&wert.replace("\\%", "%"));
            match z[0] {
                'T' if titel < 2 && !musik => { kopf.push_str(&format!(" {}={}", ["title", "subtitle"][titel], klar())); titel += 1; }
                'C' if !komponist => { komponist = true; kopf.push_str(&format!(" composer={}", klar())); }
                'W' => kopf.push_str(&format!(" text={}", klar())),
                'm' | 'U' => makros.merken(z[0], wert).map_err(fehler)?,
                'w' => if let Some(s) = stimmen.get_mut(jetzt) { s.lied(wert); },
                'P' | 'M' | 'L' | 'Q' | 'K' | 'V' if musik => feld(&lage, &mut stimmen, &mut jetzt, z[0], wert).map_err(fehler)?,
                'M' => {
                    let (t, voll, dreier) = taktart(wert).map_err(fehler)?;
                    kopf.push_str(&t);
                    (lage.voll, lage.dreier) = (voll, dreier);
                }
                'L' => lage.einheit = einheit(wert).map_err(fehler)?,
                'Q' => tempi.push(wert),
                'V' => { feld(&lage, &mut stimmen, &mut jetzt, 'V', wert).map_err(fehler)?; jetzt = 0; }
                'K' => {
                    let (n, eigene, rest) = tonart(wert).map_err(fehler)?;
                    (lage.tonart, lage.eigene) = (n.unwrap_or(0), eigene);
                    kopf.push_str(&format!(" key={}", tonart_name(lage.tonart)));
                    if lage.einheit == 0 { lage.einheit = if lage.voll * 4 < GANZE * 3 { GANZE / 16 } else { GANZE / 8 }; }
                    if stimmen.is_empty() { stimmen.push(Stimme::neu("", &lage)); }
                    for s in stimmen.iter_mut() { s.lage = lage.clone(); }
                    let (t, o) = stimmkopf(&rest);
                    for s in stimmen.iter_mut().filter(|s| !s.kopf.contains("clef=")) { s.kopf.push_str(&t); s.oktave += o; }
                    musik = true;
                }
                _ => {}
            }
            continue;
        }
        if !musik { continue; }
        for s in stimmen.iter_mut() { s.zeile = (s.takte.len(), s.takt.noten.len()); s.strophe = 0; }
        noten(&makros.ersetzen(z), nr, &lage, &mut stimmen, &mut jetzt).map_err(fehler)?;
    }
    if !musik { return Err("ABC: ein Lied ohne K:".into()); }
    // Das Tempo braucht die Notenlänge, die erst nach ihm stehen kann.
    let mut aus = kopf;
    let mut tempo_text = String::new();
    for t in tempi {
        let t = tempo(t, lage.einheit);
        let (a, b) = t.split_at(t.find(" above=").unwrap_or(t.len()));
        let viertel = a.strip_prefix(" tempo=").and_then(|a| Tempo::lesen(a).ok()).map(|a| format!(" tempo={}", crate::modell::zahl((a.viertel() * 100.0).round() / 100.0)));
        aus.push_str(viertel.as_deref().filter(|_| !tempo_steht).unwrap_or(a));
        tempo_text.push_str(b);
    }
    for s in stimmen.iter_mut() {
        if s.tuole.is_some() { if let Some(n) = s.letzte_note() { n.tuole_zu = true; } }
        if !s.takt.noten.is_empty() { s.strich("|"); }
    }
    stimmen.retain(|s| !s.takte.is_empty());
    if stimmen.is_empty() { return Ok(aus); }
    // Eine Schicht aus lauter unsichtbaren Pausen trägt nur, was mitten in
    // einer Note steht.
    for t in stimmen.iter_mut().flat_map(|s| s.takte.iter_mut()) {
        let zeit = |n: &Note| { let (p, q) = n.mal.unwrap_or((1, 1)); n.dauer * q / p };
        let mut noten = std::mem::take(&mut t.noten);
        t.neben.retain(|neben| {
            if neben.iter().any(|n| !n.unsichtbar || n.vor.contains('{') || n.vor.contains(" !") || n.vor.contains(" clef=")) { return true; }
            let mut p = 0;
            for n in neben {
                let mut a = 0;
                if let Some(h) = noten.iter_mut().find(|h| { let da = a + zeit(h) > p; if !da { a += zeit(h); } da }) {
                    for w in worte(&n.vor) { h.vor.push_str(&if p > a { format!(" {}@{}", w, crate::modell::viertel(p - a)) } else { format!(" {}", w) }); }
                }
                p += zeit(n);
            }
            false
        });
        t.noten = noten;
    }
    // Schichten eines Takts (`&`) werden Stimmen im selben System.
    let ganze = stimmen.len();
    let mut herkunft: Vec<usize> = Vec::new();
    for i in 0..ganze {
        let mehr = stimmen[i].takte.iter().map(|t| t.neben.len()).max().unwrap_or(0);
        for k in 0..mehr {
            let mut s = Stimme { neben: true, ..Stimme::neu("", &lage) };
            s.takte = stimmen[i].takte.iter_mut().map(|t| {
                let noten = t.neben.get_mut(k).map(std::mem::take).unwrap_or_default();
                Takt { noten, auf: t.auf, zu: t.zu, strich: t.strich, volta: t.volta.clone(), voll: t.voll, ..Default::default() }
            }).collect();
            stimmen.push(s);
            herkunft.push(i);
        }
    }
    // Jeder Takt ist so lang wie in der längsten Stimme; ein Taktwechsel gilt
    // für alle, auch wenn ihn nur eine nennt.
    let n = stimmen.iter().map(|s| s.takte.len()).max().unwrap();
    let mut raster: Vec<Takt> = Vec::new();
    let mut voll = lage.voll;
    for m in 0..n {
        let mut r = Takt::default();
        for s in stimmen.iter_mut() {
            let Some(t) = s.takte.get_mut(m) else { continue };
            t.laenge = takt_laenge(t);
            r.laenge = r.laenge.max(t.laenge);
            if !t.zeit.is_empty() { (r.zeit, voll) = (std::mem::take(&mut t.zeit), t.voll); }
        }
        r.voll = voll;
        if r.laenge == 0 { r.laenge = voll; }
        for t in stimmen.iter_mut().filter_map(|s| s.takte.get_mut(m)) {
            for n in t.noten.iter_mut().filter(|n| n.ganz) { (n.dauer, t.laenge) = (r.laenge, r.laenge); }
        }
        raster.push(r);
    }
    let mut systeme: Vec<Vec<usize>> = if gruppen.is_empty() { (0..ganze).map(|i| vec![i]).collect() } else {
        let mut g: Vec<Vec<usize>> = gruppen.iter().map(|g| g.iter().filter_map(|id| stimmen.iter().position(|s| s.id == *id)).take(MAX_STIMMEN).collect()).collect();
        g.retain(|g| !g.is_empty());
        for i in 0..ganze { if !g.iter().flatten().any(|j| *j == i) { g.push(vec![i]); } }
        g
    };
    for (k, i) in herkunft.into_iter().enumerate() {
        if let Some(g) = systeme.iter_mut().find(|g| g.contains(&i)) { g.push(ganze + k); }
    }
    for (s, g) in systeme.iter().enumerate() {
        for (k, &i) in g.iter().enumerate() {
            if k == 0 {
                if s > 0 { aus.push_str(&format!("\nstaff={}", s + 1)); }
                aus.push_str(&stimmen[i].kopf);
            }
            if g.len() > 1 { aus.push_str(&format!("\nvoice={}", k + 1)); }
            stimme_schreiben(&mut aus, &stimmen[i], &raster, if s + k == 0 { &tempo_text } else { "" });
        }
    }
    Ok(aus)
}

/// Die Wörter eines Notentexts; Anführungszeichen halten zusammen.
fn worte(t: &str) -> Vec<String> {
    let mut aus = vec![String::new()];
    let (mut drin, mut vor) = (false, ' ');
    for c in t.chars() {
        if c == '"' && vor != '\\' { drin = !drin; }
        if c == ' ' && !drin { aus.push(String::new()); } else { aus.last_mut().unwrap().push(c); }
        vor = c;
    }
    aus.retain(|w| !w.is_empty());
    aus
}

/// Die klingende Länge eines Takts (in einer Triole kürzer als geschrieben).
fn takt_laenge(t: &Takt) -> i64 {
    t.noten.iter().filter(|n| !n.ganz).map(|n| { let (p, q) = n.mal.unwrap_or((1, 1)); n.dauer * q / p }).sum()
}

fn stimme_schreiben(aus: &mut String, s: &Stimme, raster: &[Takt], tempo: &str) {
    let mut vor: Option<&Takt> = None;
    let mut in_volta = false;
    // Legatobögen: was offen ist, und keiner auf einer einzigen Note.
    let mut offen = 0usize;
    for (m, t) in s.takte.iter().enumerate() {
        if let Some(v) = vor {
            if in_volta && (v.zu || v.strich != Strich::Einfach || t.auf) { if !v.zu { aus.push_str(" ]"); } in_volta = false; }
            let strich = format!(" {}", v.strich.zeichen());
            aus.push_str(match (v.zu, t.auf) { (true, true) => " :|:", (true, false) => " :|", (false, true) => " |:", _ => &strich });
            aus.push_str(&v.ende);
        } else if t.auf { aus.push_str(" |:"); }
        let (laenge, voll) = (raster[m].laenge, raster[m].voll);
        aus.push_str(&raster[m].zeit);
        aus.push_str(&t.vor);
        let auftakt = if raster[0].laenge < raster[0].voll { raster[0].laenge } else { 0 };
        let schluss = m > 0 && m + 1 == raster.len() && laenge + auftakt == voll;
        if laenge != voll && !schluss {
            let n = (1..).find(|n| laenge * n % GANZE == 0).unwrap_or(1);
            aus.push_str(&format!(" partial={}/{}", laenge * n / GANZE, n));
        }
        if !t.volta.is_empty() { aus.push_str(&format!(" [{}", t.volta)); in_volta = true; }
        if m == 0 { aus.push_str(tempo); }
        for n in &t.noten {
            if let Some((p, q)) = n.tuole { aus.push_str(&format!(" {{{}:{}", p, q)); }
            aus.push_str(&n.vor);
            for (k, w) in n.silben.iter().enumerate().filter(|w| !w.1.is_empty()) {
                let k = if k == 0 { String::new() } else { (k + 1).to_string() };
                aus.push_str(&format!(" lyrics{}={}", k, text_schreiben(w)));
            }
            let teile = zerlegen(n.dauer);
            let bindet = !n.toene.is_empty() && n.toene.iter().all(|t| t.1);
            for (k, (w, punkte, _)) in teile.iter().enumerate() {
                let letztes = k + 1 == teile.len();
                let dauer = format!("/{}{}", GANZE / w, ".".repeat(*punkte as usize));
                let bogen = if !n.toene.is_empty() && (!letztes || bindet) { "~" } else { "" };
                match n.toene.as_slice() {
                    [] => aus.push_str(&format!(" {}{}", if n.unsichtbar { "s" } else { "r" }, dauer)),
                    [t] => aus.push_str(&format!(" {}{}{}", t.0, dauer, bogen)),
                    v => {
                        let toene: Vec<String> = v.iter().map(|t| format!("{}{}", t.0, if t.1 && bogen.is_empty() { "~" } else { "" })).collect();
                        aus.push_str(&format!(" <{}>{}{}", toene.join(" "), dauer, bogen));
                    }
                }
                if k == 0 && !n.unsichtbar { aus.push_str(&n.marken); }
                let (mut auf, mut zu) = (n.auf, n.zu);
                // ein Bogen von einer Note zu sich selbst ist keiner
                if auf > 0 && zu > offen { zu -= 1; auf -= 1; }
                if letztes { for _ in 0..zu.min(offen) { aus.push(')'); offen -= 1; } }
                if k == 0 { for _ in 0..auf.min(4 - offen.min(4)) { aus.push('('); offen += 1; } }
            }
            aus.push_str(&n.nach);
            if n.tuole_zu { aus.push_str(" }"); }
        }
        // Wer früher aufhört als die anderen, schweigt.
        let fehlt = laenge - t.laenge;
        if fehlt > 0 { for (w, p, _) in zerlegen(fehlt) { aus.push_str(&format!(" {}/{}{}", if s.neben { "s" } else { "r" }, GANZE / w, ".".repeat(p as usize))); } }
        vor = Some(t);
    }
    if let Some(v) = vor {
        if in_volta && !v.zu { aus.push_str(" ]"); }
        // (der letzte ist von sich aus ein Schlussstrich)
        let strich = if v.strich == Strich::Schluss { Strich::Einfach } else { v.strich };
        if v.zu { aus.push_str(" :|"); } else { aus.push_str(&format!(" {}", strich.zeichen())); }
        aus.push_str(&v.ende);
    }
}

/// Eine Zeile ohne den Kommentar (`%`, nicht `\%`).
fn ohne_kommentar(z: &str) -> &str {
    let mut vor = ' ';
    for (i, c) in z.char_indices() {
        if c == '%' && vor != '\\' { return &z[..i]; }
        vor = c;
    }
    z
}

fn einheit(t: &str) -> Ergebnis<i64> {
    t.split_once('/').and_then(|(a, b)| Some((a.trim().parse::<i64>().ok()?, b.trim().parse::<i64>().ok()?)))
        .filter(|&(a, b)| a > 0 && b > 0 && b <= 64 && GANZE * a % b == 0).map(|(a, b)| GANZE * a / b)
        .ok_or_else(|| format!("L:{} -- erwartet eine Notenlaenge, etwa L:1/8", t))
}

/// Ein Feld mitten im Lied (`K:D`, `[M:3/4]`).
fn feld(grund: &Lage, stimmen: &mut Vec<Stimme>, jetzt: &mut usize, k: char, wert: &str) -> Ergebnis<()> {
    match k {
        'V' => {
            let (id, rest) = wert.split_at(wert.find(char::is_whitespace).unwrap_or(wert.len()));
            // was ohne V: begann, ist die erste Stimme
            if let Some(s) = stimmen.iter_mut().find(|s| s.id.is_empty() && s.takte.is_empty() && s.takt.noten.is_empty()) { s.id = id.to_string(); }
            *jetzt = stimmen.iter().position(|s| s.id == id).unwrap_or_else(|| { stimmen.push(Stimme::neu(id, grund)); stimmen.len() - 1 });
            let (t, o) = stimmkopf(rest);
            let s = &mut stimmen[*jetzt];
            if s.takte.is_empty() { s.kopf.push_str(&t); s.oktave += o; }
        }
        'L' => stimmen[*jetzt].lage.einheit = einheit(wert)?,
        'Q' => { let s = &mut stimmen[*jetzt]; s.vor.push_str(&tempo(wert, s.lage.einheit)); }
        'M' => {
            let s = &mut stimmen[*jetzt];
            (s.takt.zeit, s.lage.voll, s.lage.dreier) = taktart(wert)?;
        }
        'K' => {
            let (n, eigene, rest) = tonart(wert)?;
            let s = &mut stimmen[*jetzt];
            if let Some(n) = n {
                if n != s.lage.tonart { s.takt.vor.push_str(&format!(" key={}", tonart_name(n))); }
                (s.lage.tonart, s.lage.eigene) = (n, eigene);
            }
            let (t, o) = stimmkopf(&rest);
            if !t.is_empty() { s.vor.push_str(&t); s.oktave = o; }
        }
        'P' => stimmen[*jetzt].takt.vor.push_str(&format!(" mark={}", text_schreiben(wert))),
        _ => {}
    }
    Ok(())
}

/// Eine Notenzeile.
fn noten(z: &[char], nr: usize, grund: &Lage, stimmen: &mut Vec<Stimme>, jetzt: &mut usize) -> Ergebnis<()> {
    let bis = |i: usize, c: char| z[i..].iter().position(|q| *q == c).map(|n| i + n);
    let mut i = 0;
    while i < z.len() {
        let c = z[i];
        let s = &mut stimmen[*jetzt];
        match c {
            ' ' | '\t' | '`' | '\\' | '$' | '*' | ';' | '?' | '@' | '#' => i += 1,
            'y' => { i += 1; laenge(z, &mut i); }
            '"' => {
                let ende = bis(i + 1, '"').ok_or("ein Text ohne Ende (\")")?;
                let t: String = z[i + 1..ende].iter().collect();
                i = ende + 1;
                let (erstes, rest) = t.split_at(t.chars().next().map(char::len_utf8).unwrap_or(0));
                match erstes {
                    "" => {}
                    "_" => s.vor.push_str(&format!(" below={}", text_schreiben(rest))),
                    "^" | "<" | ">" => s.vor.push_str(&format!(" above={}", text_schreiben(rest))),
                    "@" => s.vor.push_str(&format!(" above={}", text_schreiben(rest.trim_start_matches(|c: char| c.is_ascii_digit() || ",.- ".contains(c))))),
                    _ => s.vor.push_str(&format!(" {}", text_schreiben(&t))),
                }
            }
            '!' | '+' => {
                let Some(ende) = bis(i + 1, c) else { i += 1; continue };
                let n: String = z[i + 1..ende].iter().collect();
                i = ende + 1;
                s.verziert(&n);
            }
            '[' if z.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) && z.get(i + 2) == Some(&':') => {
                let ende = bis(i, ']').ok_or("ein Feld ohne ']'")?;
                let wert: String = z[i + 3..ende].iter().collect();
                feld(grund, stimmen, jetzt, z[i + 1], wert.trim())?;
                i = ende + 1;
            }
            '[' if z.get(i + 1).is_some_and(|c| c.is_ascii_digit()) => { i += 1; s.klammer(z, &mut i); }
            '|' | ':' | ']' | '[' if c == '|' || c == ':' || c == ']' || z.get(i + 1) == Some(&'|') => {
                let a = i;
                while z.get(i).is_some_and(|q| "|:]".contains(*q) || (*q == '[' && z.get(i + 1) == Some(&'|'))) { i += 1; }
                let t: String = z[a..i].iter().collect();
                s.strich(&t);
                if z.get(i).is_some_and(|c| c.is_ascii_digit()) { s.klammer(z, &mut i); }
            }
            '(' if z.get(i + 1).is_some_and(|c| c.is_ascii_digit()) => {
                let mut zahlen = [0i64; 3];
                i += 1;
                for (k, n) in zahlen.iter_mut().enumerate() {
                    if k > 0 { if z.get(i) != Some(&':') { break; } i += 1; }
                    while let Some(d) = z.get(i).and_then(|c| c.to_digit(10)) { *n = *n * 10 + d as i64; i += 1; }
                }
                let [p, q, r] = zahlen;
                let q = if q > 0 { q } else { match p { 3 | 6 => 2, 2 | 4 | 8 => 3, _ if s.lage.dreier => 3, _ => 2 } };
                let r = if r > 0 { r } else { p };
                if s.tuole.is_some() || p < 2 { return Err(format!("eine Gruppe ({} kann das Modul nicht", p)); }
                s.tuole_auf = Some((p, q));
                s.tuole = Some((r as usize, p, q));
            }
            '(' => { s.auf += 1; i += 1; }
            ')' => {
                // an der letzten Note, auch wenn danach eine Pause kam
                if let Some(n) = s.letzte_note() { n.zu += 1; }
                i += 1;
            }
            '{' => {
                let ende = bis(i, '}').ok_or("ein Vorschlag ohne '}'")?;
                i += 1;
                let schraeg = z.get(i) == Some(&'/');
                let mut toene = Vec::new();
                while i < ende {
                    match s.ton(z, &mut i) { Some(t) => toene.push(t.0), None => i += 1 }
                }
                i = ende + 1;
                if toene.is_empty() { continue; }
                let wert = if toene.len() == 1 { 8 } else { 16 };
                s.vor.push_str(if schraeg { " {grace/" } else { " {grace" });
                for t in toene { s.vor.push_str(&format!(" {}/{}", t, wert)); }
                s.vor.push_str(" }");
            }
            '>' | '<' => {
                let mut n = 0;
                while z.get(i) == Some(&c) { n += 1; i += 1; }
                let (lang, kurz) = ((2 << n) - 1, 1);
                let (a, b) = if c == '>' { (lang, kurz) } else { (kurz, lang) };
                if let Some(v) = s.takt.noten.last_mut() { v.dauer = v.dauer * a / (1 << n); }
                s.faktor = (b, 1 << n);
            }
            'z' | 'x' | 'Z' | 'X' => {
                i += 1;
                let (a, b) = laenge(z, &mut i);
                let unsichtbar = matches!(c, 'x' | 'X');
                if matches!(c, 'z' | 'x') {
                    s.note_hinzu(Note { dauer: s.lage.einheit * a / b, unsichtbar, ..Default::default() }, nr)?;
                } else {
                    for k in 0..a {
                        s.note_hinzu(Note { dauer: s.lage.voll, unsichtbar, ganz: true, ..Default::default() }, nr)?;
                        if k + 1 < a { s.strich("|"); }
                    }
                }
                s.gebunden.clear();
                s.letzte.clear();
            }
            '[' => {
                let ende = bis(i, ']').ok_or("ein Akkord ohne ']'")?;
                i += 1;
                let mut n = Note::default();
                let mut gebunden = Vec::new();
                let mut innen = (1, 1);
                s.letzte.clear();
                while i < ende {
                    let Some((t, x)) = s.ton(z, &mut i) else { i += 1; continue };
                    let l = laenge(z, &mut i);
                    if n.toene.is_empty() { innen = l; }
                    let bogen = z.get(i) == Some(&'-');
                    if bogen { i += 1; gebunden.push(x); }
                    s.letzte.push(x);
                    n.weiter = s.gebunden.contains(&x);
                    n.toene.push((t, bogen));
                }
                i = ende + 1;
                let (a, b) = laenge(z, &mut i);
                if n.toene.is_empty() { continue; }
                n.dauer = s.lage.einheit * a * innen.0 / (b * innen.1);
                s.gebunden = gebunden;
                s.note_hinzu(n, nr)?;
            }
            _ if alter(&z[i..]).1 > 0 || NAMEN.contains(&c.to_ascii_lowercase()) => {
                let (t, x) = s.ton(z, &mut i).ok_or_else(|| format!("'{}' ohne Note dahinter", c))?;
                let (a, b) = laenge(z, &mut i);
                let weiter = std::mem::take(&mut s.gebunden).contains(&x);
                s.letzte = vec![x];
                s.note_hinzu(Note { toene: vec![(t, false)], dauer: s.lage.einheit * a / b, weiter, ..Default::default() }, nr)?;
            }
            '-' => {
                // (auch nach `)` oder einem Leerzeichen)
                i += 1;
                if let Some(n) = s.letzte_note() { for t in n.toene.iter_mut() { t.1 = true; } }
                s.gebunden = s.letzte.clone();
            }
            '&' => { let n = s.schicht + 1; s.zur_schicht(n); i += 1; }
            '.' if z.get(i + 1) == Some(&'|') => { s.strich(".|"); i += 2; }
            '.' | '~' | 'H'..='W' | 'h'..='w' => { s.verziert(&c.to_string()); i += 1; }
            _ => return Err(format!("unerwartet '{}'", c)),
        }
    }
    Ok(())
}

impl Stimme {
    fn verziert(&mut self, n: &str) {
        let (marke, vor, anfang, ende) = verzierung(n);
        self.marken.push_str(marke);
        self.vor.push_str(vor);
        self.takt.vor.push_str(anfang);
        self.takt.ende.push_str(ende);
    }

    /// Die letzte Note (keine Pause), auch vor einem Taktstrich.
    fn letzte_note(&mut self) -> Option<&mut Note> {
        self.takte.last_mut().into_iter().chain(std::iter::once(&mut self.takt)).flat_map(|t| t.noten.iter_mut()).rfind(|n| !n.toene.is_empty())
    }

    /// Eine Klammer (`1`, `1,3`, `1-2`) bei `i`.
    fn klammer(&mut self, z: &[char], i: &mut usize) {
        while let Some(c) = z.get(*i).filter(|c| c.is_ascii_digit() || (",-".contains(**c) && z.get(*i + 1).is_some_and(|d| d.is_ascii_digit()))) {
            self.takt.volta.push(*c);
            *i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein Lied liest sich wie dieser Notentext.
    fn gleich(abc: &str, noten: &str) {
        let text = notentext(&lieder(abc)[0]).unwrap_or_else(|e| panic!("{}\n{}", e, abc));
        let a = lesen(abc, 0).unwrap_or_else(|e| panic!("{}\n{}", e, text));
        let mut b = Stueck::neu();
        b.lesen(noten).unwrap();
        assert_eq!(a.text(), b.text(), "{}", text);
    }

    /// Nur die Noten, in C-Dur und Vierteln.
    fn noten(abc: &str, noten: &str) { gleich(&format!("X:1\nL:1/4\nK:C\n{}\n", abc), noten); }

    #[test]
    fn nachschlaege() {
        noten("Tc4{Bc}|{de}d4{/c}\"Am\"|z4|", "c5/1-tr {after b4/16 c5 } | {grace d5/16 e } d/1 {after c/8 } | \"Am\" r/1 |");
    }

    #[test]
    fn tempo_mit_notenwert() {
        for (q, t) in [("3/8=90", " tempo=4.=90"), ("80", " tempo=8=80"), ("1/4 3/8=40", " tempo=4=100"), ("\"Vivo\"", " above=\"Vivo\""), ("1/0=5", " tempo=8=5")] {
            assert_eq!(tempo(q, GANZE / 8), t);
        }
    }

    #[test]
    fn ein_reel() {
        gleich("X:1\nT:Reel % Name\nT:Zweiter\nR:reel\nM:4/4\nL:1/8\nQ:1/4=180\nK:D\nde|\"D\"f2fe fagf|\"G\"~e3d B2AB|1 d2 (3cBA d2:|2 d4-d2||\n|:a>b a<f {g}a3 f|[df]2 [A-d-]4 [Ad]2:|\n",
            "title=\"Reel\" subtitle=\"Zweiter\" key=D tempo=4=180 partial=1/4 d5/8 e | \"D\" f#5/4 f#/8 e f# a g f# | \"G\" e5/4.-turn d/8 b4/4 a/8 b |
             partial=3/4 [1 d5/4 {3 c#/8 b4 a } d5/4 :| partial=3/4 [2 d5/2~ d5/4 ] |: a5/8. b/16 a/16 f#/8. {grace g/8 } a/4. f#/8 | <d5 f#>/4 <a4 d5>/2~ <a4 d5>/4 :|");
    }

    #[test]
    fn stimmen_in_einem_takt() {
        noten("c4|e2f2&c4|g4&z2e2&c3|c'4-&c4-|c'4&c4|d4|\nw: a b c d e f",
            "lyrics=\"a b c d e f\" c5/1 | e/2 f | g/1 | c6~ | c | d5 | voice=2 s/1 | c5 | r/2 e | c/1~ | c | s | voice=3 s/1 | s | c5/2. s/4 | s/1 | s | s |");
        // Vorzeichen gelten in ihrer Schicht, die zweite Stimme bleibt die zweite
        gleich("X:1\n%%score (1 2) 3\nL:1/4\nK:C\nV:1\n^c4&c4|e4||\nV:2\nC4|D4|\nV:3\nA,4|B,4&G,4|\n",
            "c#5/1 | e || voice=2 c4/1 | d | voice=3 c5/1 | s | staff=2 a3/1 | b | voice=2 s/1 | g3 |");
    }

    #[test]
    fn vorzeichen_gelten_im_takt() {
        // in allen Oktaven, bis zum Strich; ein gebundener Ton behaelt seins
        noten("^FFf=f|F3^F-|F F2 z|", "f#4/4 f# f#5 f5 | f4/2. f#4/4~ | f#4 f4/2 r/4 |");
        noten("__B^^c_e' ^G,,|", "bbb4/4 c##5 eb6 g#2 |");
        gleich("X:1\nM:3/4\nL:1/4\nK:Em\nFGc|[K:Gm]B=EF|[K:C]BFE|\n", "time=3/4 key=G f#4/4 g c5 | key=Bb bb4 e f | key=C b f e |");
        for (k, n) in [("Dmix", 1), ("D dorian", 0), ("Am", 0), ("F#m", 3), ("Bb", -2), ("Cmin", -3), ("G major", 1), ("E phr", 0), ("Flyd", 0), ("Blocrian", 0), ("none", 0), ("Hp", 2), ("", 0)] {
            assert_eq!(tonart(k).unwrap().0, Some(n), "{}", k);
        }
        // einzelne Vorzeichen: an jeder Note, nicht am Anfang der Zeile
        gleich("X:1\nL:1/4\nK:D exp _b\nfcBb|\n", "f5/4 c bb4 bb5 |");
        assert!(tonart("G#lyd").unwrap_err().contains("sieben"));
        assert!(tonart("Dxyz").unwrap_err().contains("kennt das Modul nicht"));
    }

    #[test]
    fn laengen_und_gruppen() {
        noten("C/D/E//F3//G3/2A/|c4|", "c4/8 d e/16 f/8. g/4. a/8 | c5/1 |");
        noten("C5/2z3/2|C>>DE<<F|", "c4/2~ c/8 r/4. | c4/4.. d/16 e/16 f/4.. |");
        // eine Triole mit einer Pause, eine mit eigenem Verhaeltnis und Anzahl
        noten("(3C/z/E/ (3:2:2Gc/ (5:4c/d/e/f/g/|", "{3 c4/8 r e } {3 g/4 c5/8 } {5 c d e f g } |");
        gleich("X:1\nM:6/8\nK:C\n(2cd e3|(5cdefg z3|\n", "time=6/8 {2:3 c5/8 d } e/4. | {5:3 c/8 d e f g } r/4. |");
        gleich("X:1\nM:2/4\nK:C\ncdef gfed|\n", "time=2/4 c5/16 d e f g f e d |");
        gleich("X:1\nM:1/4\nL:1/4\nK:C\n(3c/d/\n", "time=1/4 partial=1/6 {3 c5/8 d } |");
        // über den Taktstrich
        gleich("X:1\nM:2/4\nL:1/4\nK:C\nc(3:2:4cd/|d/ec|\n", "time=2/4 c5/4 {3 c/4 d/8 | d/8 e/4 } c/4 |");
        // ein zu langer Takt ist einer, freie gehen bis zum Strich
        gleich("X:1\nK:C\nc8|c9|\n", "c5/1 | partial=9/8 c/1~ c/8 |");
        gleich("X:1\nM:none\nL:1/4\nK:C\ncdefg|c2|[M:2/4]cd|\n", "time=free c5/4 d e f g | c/2 | time=2/4 c/4 d |");
        assert!(lesen("X:1\nK:C\nc///////|\n", 0).unwrap_err().contains("Zeile 3"));
    }

    #[test]
    fn zeichen() {
        noten("(CD)(EF|(G)A)!trill!B.c|", "c4/4( d) e( f | g)( a) b-tr c5-. |");
        noten("!p!C!<(!DE!<)!F|!segno!GABc|HdTe!D.S.!f2|", "!p c4/4 !cresc d e !end f | segno g a b c5 | d-fermata e-tr f/2 | ds");
        noten("\"^Solo\"C\"_leise\"D\"Am7\"E {/F}G|", "above=\"Solo\" c4/4 below=\"leise\" d \"Am7\" e {grace/ f/8 } g/4 |");
        noten("|:CDEF|[1,3GABc:|[2 c4|]", "|: c4/4 d e f | [1,3 g a b c5 :| [2 c/1 ] |");
        // (eine Zeile `c:|` ist kein Feld, ein Bogen endet am Ende der Note)
        gleich("X:1\nL:1/1\nK:C\n|:e|\nc:|\n", "|: e5/1 | c :|");
        noten("(CD5/2)z/|", "c4/4( d/2~ d/8) r |");
        noten("CDEF::GABc:|", "c4/4 d e f :|: g a b c5 :|");
        gleich("X:1\nL:1/4\nK:C\nP:A\nCDEF|\nP:B\nQ:\"Presto\" 1/2=90\nx2z2|Z|\n", "mark=\"A\" c4/4 d e f | mark=\"B\" tempo=2=90 above=\"Presto\" s/2 r | r/1 |");
        assert!(lesen("X:1\nK:C\nc\"Am|\n", 0).unwrap_err().contains("ABC Zeile 3"));
    }

    #[test]
    fn liedtext_und_stimmen() {
        gleich("X:1\nT:Lied\nC:Volk\nM:3/4\nL:1/4\nK:F\nF|FGA|(B2 A)|G^F=F|\nw:Al-le Vö-gel__ sind* da\nw:zwei~te|x\nF3|]\nw:da\n",
            "title=\"Lied\" composer=\"Volk\" time=3/4 key=F partial=1/4 lyrics=\"Al-le Vö-gel _ _ sind\" lyrics2=\"zwei\u{203f}te x\" f4/4 | f g a | bb4/2( a/4) | g f# lyrics=\"da\" f | lyrics=\"da\" f/2. |");
        gleich("X:2\nM:C\nL:1/4\n%%score (S A) | B\nV:S snm=\"S.\" name=\"Sopran\"\nV:A\nV:B clef=bass name=Bass\nK:Gm\n[V:S] B2 A2|G4|\n[V:A] G2 ^F2|z4|\n[V:B] G,2 D,2|G,,4|\n[V:S] [M:3/4][K:D] f3|f3|]\n[V:A] [K:D] z3|Z|\n[V:B][K:D] D,3|D,,3|\n",
            "time=common key=Bb part=\"Sopran\" abbr=\"S.\" bb4/2 a | g/1 | time=3/4 key=D f#5/2. | f#/2. | voice=2 g4/2 f# | r/1 | r/2. | r/2. | staff=2 clef=bass part=\"Bass\" g3/2 d | g2/1 | d3/2. | d2/2. |");
        // ein gebundener Ton hat keine Silbe; nach einem Auftakt ist der Schluss kurz
        gleich("X:1\nM:3/4\nL:1/4\nK:C\nC|D-DE|F2|\nw:eins zwei _ drei vier\n", "time=3/4 partial=1/4 lyrics=\"eins zwei drei vier\" c4/4 | d~ d e | f/2 |");
        // eine Stimme hoert frueher auf; ein oktavierter Schluessel klingt tiefer
        gleich("X:1\nL:1/4\nK:C clef=treble-8\nV:1\nCDEF|G4|\nV:2 clef=bass\nC,2|\n", "clef=treble8vb c3/4 d e f | g/1 | staff=2 clef=bass c3/2 r/2 |");
    }

    /// Kaputter Text ist ein Fehler, kein Absturz.
    #[test]
    fn kaputtes() {
        let t = "X:1\nT:Reel\nM:6/8\nL:1/8\nQ:\"Vivo\" 3/8=90\n%%score (1 2)\nV:1 clef=treble-8 nm=\"A\"\nV:2\nK:Dm ^c\n[V:1] {/de}|:(3ABc d>e|1 [df]2-[df] !trill!f'3:|2 \"Am\"(a,b)c/2z//|\nw:la-le _ * |x\n[V:2] Z2|[M:3/4][K:G]x6|\n";
        let zeichen: Vec<char> = "|:[]()<>{}\"!/-^_=3 zZ,'~\n%&ä".chars().collect();
        let mut z = 99u64;
        let mut zufall = |n: usize| { z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (z >> 33) as usize % n };
        let mut gut = 0;
        for _ in 0..20000 {
            let mut c: Vec<char> = t.chars().collect();
            for _ in 0..1 + zufall(3) {
                let i = zufall(c.len());
                match zufall(3) { 0 => { c.remove(i); } 1 => c.insert(i, zeichen[zufall(zeichen.len())]), _ => c[i] = zeichen[zufall(zeichen.len())] }
            }
            gut += lesen(&c.iter().collect::<String>(), 0).is_ok() as u32;
        }
        assert!(gut > 0);
    }

    #[test]
    fn makros_und_zeichen() {
        let m = |felder: &str, z: &str| {
            let mut m = Makros::default();
            for f in felder.split(';') { m.merken(f.chars().next().unwrap(), &f[2..]).unwrap(); }
            m.ersetzen(z.chars().collect()).iter().collect::<String>()
        };
        assert_eq!(m("m:~G3 = G{A}G{F}G", "~G3 ~G2 ~G3/ \"~G3\" ~G3|"), "G{A}G{F}G ~G2 ~G3/ \"~G3\" G{A}G{F}G|");
        // jede Note, auch über die Oktaven
        assert_eq!(m("m:~n2 = (3o/n/m/ n", "~G2~B2 ~c'2 ~C2"), "(3A/G/F/ G(3c/B/A/ B (3d'/c'/b/ c' (3D/C/B,/ C");
        assert_eq!(m("m:Tn = !turn!n", "Te TC,"), "!turn!e !turn!C,");
        // das längere gilt, das letzte auch; Zeichen kommen danach
        assert_eq!(m("m:~g = g;m:~g2 = gf;m:~g = Mg;U:M = !trill!;U:T = !nil!", "~g2 ~g TA [K:T] !M!"), "gf !trill!g A [K:T] !M!");
        assert_eq!(m("m:~g = g;m:~g2 = gf", "~g2 ~g"), "gf g");
        assert!(lesen("X:1\nm:xyz\nK:C\nc\n", 0).unwrap_err().contains("Zeile 2: m:xyz"));
        gleich("X:1\nM:2/4\nL:1/8\nm: ~n2 = n{o}n\nU: u = !accent!\nK:C\n~c2 uG2|\n", "time=2/4 key=C c5/8 {grace d5/8 } c5 g4/4-> |");
    }

    #[test]
    fn ein_kopf_fuer_alle_lieder() {
        let t = "%abc-2.1\nM:3/4\nL:1/4\nC:trad.\nU:T=!accent!\n\nL:1/16\nX:1\nT:a\nK:C\nTc3|\n\nX:2\nM:2/4\nC:Bach\nU:M=!trill!\nK:C\nTc2|\n";
        assert_eq!(lesen(t, 0).unwrap().text(), { let mut s = Stueck::neu(); s.lesen("title=\"a\" composer=\"trad.\" time=3/4 key=C c5/2.-> |").unwrap(); s.text() });
        assert_eq!(lesen(t, 1).unwrap().text(), { let mut s = Stueck::neu(); s.lesen("composer=\"Bach\" time=2/4 key=C c5/2-> |").unwrap(); s.text() });
    }

    #[test]
    fn mehrere_lieder() {
        let t = "% Sammlung\nX:1\nT:Eins\nK:C\nC8|\n\nText & mehr\n\nX:2\nT:Zwei\nK:G\nG8|\n";
        assert!(ist_abc(t) && !ist_abc("c4/4 d e f") && !ist_abc("K:C"));
        assert_eq!(titel(t), ["Eins", "Zwei"]);
        assert!(lesen(t, 0).is_ok());
        assert!(lesen(t, 1).unwrap().text().contains("title=\"Zwei\""));
        assert!(lesen(t, 2).unwrap_err().contains("2 Lieder"));
    }
}
