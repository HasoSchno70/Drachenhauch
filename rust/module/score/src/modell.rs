//! Das Stück, wie der Mensch es eingibt: Kopf (Takt, Tonart, Schlüssel,
//! Tempo) und eine Folge von Noten, Akkorden und Pausen. Takte, geteilte
//! Noten, sichtbare Vorzeichen und Balken rechnet erst der Satz (`satz.rs`).

/// Ticks je Viertel: teilbar bis zur Vierundsechzigstel samt zwei Punkten,
/// und deren Triolen, Quintolen und Septolen (960 * 7).
pub const PPQ: i64 = 6720;
pub const GANZE: i64 = 4 * PPQ;
/// Die kürzeste schreibbare Dauer.
pub const KUERZESTE: i64 = GANZE / 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Schluessel { Violin, Bass, Alt }

impl Schluessel {
    pub fn name(self) -> &'static str {
        match self { Schluessel::Violin => "treble", Schluessel::Bass => "bass", Schluessel::Alt => "alto" }
    }
    /// Der Ton auf der untersten Linie als diatonische Zahl (Oktave * 7 + Stufe).
    pub fn unten(self) -> i32 {
        match self { Schluessel::Violin => 4 * 7 + 2, Schluessel::Bass => 2 * 7 + 4, Schluessel::Alt => 3 * 7 + 3 }
    }
}

/// Halbtöne der Stammtöne C D E F G A H über C.
pub const STAMM: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
pub const NAMEN: [char; 7] = ['c', 'd', 'e', 'f', 'g', 'a', 'b'];

/// Ein geschriebener Ton: Stufe (0 = C … 6 = H), Vorzeichen (-2 … 2),
/// Oktave wie MIDI (C4 = 60). `aufloesung`: das Auflösungszeichen steht auch,
/// wenn die Regeln es nicht verlangen (nur bei `alter` 0).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ton {
    pub stufe: i32,
    pub alter: i32,
    pub oktave: i32,
    pub aufloesung: bool,
}

impl Ton {
    pub fn midi(&self) -> i32 { (self.oktave + 1) * 12 + STAMM[self.stufe as usize] + self.alter }
    pub fn diatonisch(&self) -> i32 { self.oktave * 7 + self.stufe }
}

/// Ein Kopf einer Note oder eines Akkords, mit seinem Haltebogen zur
/// nächsten Note (zum Kopf gleicher Höhe).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Kopf {
    pub ton: Ton,
    pub bogen: bool,
}

/// Eine Triole (allgemein: N-tole): `ist` Noten in der Zeit von `soll`;
/// `gruppe` hält zusammen, was eine Klammer bekommt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuole {
    pub ist: i64,
    pub soll: i64,
    pub gruppe: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// Leer = Pause; einer = Note; mehrere = Akkord (aufsteigend).
    pub koepfe: Vec<Kopf>,
    /// Klingende Dauer (in einer Triole kürzer als geschrieben).
    pub dauer: i64,
    /// Stärke ab hier (MIDI-Anschlag).
    pub staerke: Option<u8>,
    pub tuole: Option<Tuole>,
    /// Eine Pause, die nur Zeit füllt (`s`, fehlende Stimme in MusicXML).
    pub unsichtbar: bool,
}

impl Element {
    /// Die geschriebene Dauer (Notenwert): in einer Triole länger als die
    /// klingende.
    pub fn geschrieben(&self) -> i64 {
        match self.tuole { Some(t) => self.dauer * t.ist / t.soll, None => self.dauer }
    }
}

/// Höchstens so viele Stimmen auf einem System.
pub const MAX_STIMMEN: usize = 4;

pub const STAERKEN: [(&str, u8); 6] = [("pp", 33), ("p", 49), ("mp", 64), ("mf", 80), ("f", 96), ("ff", 112)];
pub const STAERKE_VORGABE: u8 = 80;

#[derive(Debug)]
pub struct Stueck {
    pub zaehler: i64,
    pub nenner: i64,
    /// Vorzeichen der Tonart: > 0 Kreuze, < 0 Be.
    pub tonart: i32,
    pub schluessel: Schluessel,
    pub tempo: f64,
    /// Die Stimmen, mindestens eine; jede beginnt bei 0.
    pub stimmen: Vec<Vec<Element>>,
    /// In diese Stimme schreibt der Notentext gerade (ab 0).
    pub stimme: usize,
    // Was im Notentext von Note zu Note weiter gilt.
    oktave: i32,
    dauer: i64,
    staerke: Option<u8>,
    /// Ein Akkord, dessen `>` noch aussteht.
    akkord: Option<Vec<Kopf>>,
    /// Eine offene Triole: ist, soll, Gruppe, Beginn.
    tuole: Option<(i64, i64, u32, i64)>,
    gruppen: u32,
}

/// Ein Fehler im Notentext oder bei einer Angabe -- in Worten für den Nutzer.
pub type Ergebnis<T> = Result<T, String>;

/// Die Tonart als Zahl der Vorzeichen: `G` = 1, `Bb` = -2, `F#m` = 3, `-3`.
pub fn tonart_lesen(t: &str) -> Ergebnis<i32> {
    if let Ok(n) = t.parse::<i32>() {
        return if (-7..=7).contains(&n) { Ok(n) } else { Err(format!("Tonart {} -- erwartet -7 bis 7 Vorzeichen", n)) };
    }
    let mut z = t.chars();
    let stamm = match z.next().map(|c| c.to_ascii_lowercase()) {
        Some('c') => 0, Some('d') => 2, Some('e') => 4, Some('f') => -1, Some('g') => 1, Some('a') => 3,
        Some('b') | Some('h') => 5,
        _ => return Err(format!("unbekannte Tonart '{}' -- erwartet etwa C, G, Bb, F#m oder -2", t)),
    };
    let mut n = stamm;
    let rest: String = z.collect();
    let mut r = rest.as_str();
    while let Some(c) = r.chars().next() {
        match c {
            '#' => n += 7,
            'b' => n -= 7,
            _ => break,
        }
        r = &r[1..];
    }
    match r {
        "" => {}
        "m" => n -= 3,
        _ => return Err(format!("unbekannte Tonart '{}' -- erwartet etwa C, G, Bb, F#m oder -2", t)),
    }
    if !(-7..=7).contains(&n) {
        return Err(format!("Tonart '{}' hat mehr als sieben Vorzeichen", t));
    }
    Ok(n)
}

/// Der Name einer Dur-Tonart zur Zahl der Vorzeichen.
pub fn tonart_name(n: i32) -> &'static str {
    ["Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#"][(n + 7) as usize]
}

/// Das Vorzeichen, das die Tonart der Stufe gibt.
pub fn tonart_alter(tonart: i32, stufe: i32) -> i32 {
    // Reihenfolge der Kreuze F C G D A E H, der Be umgekehrt.
    const KREUZE: [i32; 7] = [3, 0, 4, 1, 5, 2, 6];
    if tonart > 0 {
        if KREUZE[..tonart as usize].contains(&stufe) { 1 } else { 0 }
    } else if tonart < 0 {
        if KREUZE[7 - (-tonart) as usize..].contains(&stufe) { -1 } else { 0 }
    } else {
        0
    }
}

/// Eine Dauer in schreibbare Werte zerlegt, groß zuerst: (Grundwert,
/// Punkte, Dauer). Was nicht in Vierundsechzigsteln aufgeht, bleibt übrig
/// (der Aufrufer hat das vorher ausgeschlossen).
pub fn zerlegen(mut d: i64) -> Vec<(i64, u8, i64)> {
    let mut aus = Vec::new();
    while d >= KUERZESTE {
        let mut best = (KUERZESTE, 0u8, KUERZESTE);
        let mut w = GANZE;
        while w >= KUERZESTE {
            for (punkte, dauer) in [(2u8, w + w / 2 + w / 4), (1, w + w / 2), (0, w)] {
                // Punkte nur, wenn die Hälfte (und das Viertel) noch schreibbar ist.
                let geht = match punkte { 2 => w / 4 >= KUERZESTE, 1 => w / 2 >= KUERZESTE, _ => true };
                if geht && dauer <= d && dauer > best.2 {
                    best = (w, punkte, dauer);
                }
            }
            w /= 2;
        }
        aus.push(best);
        d -= best.2;
    }
    aus
}

/// Ob eine Dauer EIN Wert ist (mit höchstens zwei Punkten).
#[cfg(test)]
pub fn schreibbar(d: i64) -> bool { zerlegen(d).len() == 1 }

/// Eine Zahl Viertel lesbar: 2, 1.5, 0.25.
pub fn viertel(t: i64) -> String {
    let v = t as f64 / PPQ as f64;
    let s = format!("{:.4}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Der Notentext in Wörter zerlegt: `|` und `<` stehen allein, ein `>`
/// nimmt mit, was ohne Leerraum dahinter steht (`>/4.~`).
fn woerter(zeile: &str) -> Vec<String> {
    let mut aus = Vec::new();
    let mut jetzt = String::new();
    let mut nach_zu = false;
    for c in zeile.chars() {
        if c.is_whitespace() {
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
            nach_zu = false;
        } else if (c == '|' || c == '<' || c == '}') && !nach_zu {
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
            aus.push(c.to_string());
        } else if c == '{' {
            // `{3` / `{5:4` ist ein Wort für sich
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
            nach_zu = false;
            jetzt.push(c);
        } else if c == '>' {
            if !jetzt.is_empty() { aus.push(std::mem::take(&mut jetzt)); }
            jetzt.push(c);
            nach_zu = true;
        } else {
            if nach_zu && (c == '|' || c == '<' || c == '}') {
                aus.push(std::mem::take(&mut jetzt));
                aus.push(c.to_string());
                nach_zu = false;
                continue;
            }
            jetzt.push(c);
        }
    }
    if !jetzt.is_empty() { aus.push(jetzt); }
    aus
}

impl Stueck {
    pub fn neu() -> Stueck {
        Stueck {
            zaehler: 4, nenner: 4, tonart: 0, schluessel: Schluessel::Violin, tempo: 120.0,
            stimmen: vec![Vec::new()], stimme: 0, oktave: 4, dauer: PPQ, staerke: None, akkord: None,
            tuole: None, gruppen: 0,
        }
    }

    pub fn takt_laenge(&self) -> i64 { GANZE * self.zaehler / self.nenner }
    /// Länge einer Stimme.
    pub fn laenge_von(&self, v: usize) -> i64 { self.stimmen.get(v).map(|s| s.iter().map(|e| e.dauer).sum()).unwrap_or(0) }
    /// Länge des Stücks: die längste Stimme.
    pub fn laenge(&self) -> i64 { (0..self.stimmen.len()).map(|v| self.laenge_von(v)).max().unwrap_or(0) }
    /// Noch keine Note in keiner Stimme.
    pub fn leer(&self) -> bool { self.stimmen.iter().all(|s| s.is_empty()) }
    /// Elemente aller Stimmen.
    pub fn anzahl(&self) -> usize { self.stimmen.iter().map(|s| s.len()).sum() }

    /// Die Stimme wählen, in die Notentext und `hinzu` schreiben (ab 1).
    pub fn stimme_waehlen(&mut self, n: i64) -> Ergebnis<()> {
        if !(1..=MAX_STIMMEN as i64).contains(&n) {
            return Err(format!("Stimme {} -- erwartet 1 bis {}", n, MAX_STIMMEN));
        }
        if self.tuole.is_some() { return Err("voice= in einer offenen Triole -- erst '}'".into()); }
        while self.stimmen.len() < n as usize { self.stimmen.push(Vec::new()); }
        self.stimme = n as usize - 1;
        Ok(())
    }
    pub fn takte(&self) -> i64 {
        let l = self.laenge();
        ((l + self.takt_laenge() - 1) / self.takt_laenge()).max(1)
    }

    /// Ein MIDI-Ton als geschriebener: die Stufen der Tonart zuerst, sonst
    /// Kreuze in Kreuz-Tonarten und Be in Be-Tonarten.
    pub fn schreibweise(&self, midi: i32) -> Ton {
        let pc = midi.rem_euclid(12);
        let mut wahl = None;
        for stufe in 0..7 {
            let a = tonart_alter(self.tonart, stufe);
            if (STAMM[stufe as usize] + a).rem_euclid(12) == pc { wahl = Some((stufe, a)); }
        }
        let (stufe, alter) = wahl.unwrap_or_else(|| {
            let kreuz = [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (5, 1), (6, 0)];
            let be = [(0, 0), (1, -1), (1, 0), (2, -1), (2, 0), (3, 0), (4, -1), (4, 0), (5, -1), (5, 0), (6, -1), (6, 0)];
            if self.tonart < 0 { be[pc as usize] } else { kreuz[pc as usize] }
        });
        let oktave = (midi - alter - STAMM[stufe as usize]).div_euclid(12) - 1;
        Ton { stufe, alter, oktave, aufloesung: false }
    }

    /// Ein Element anhängen; die Köpfe werden aufsteigend geordnet, ein Ton
    /// zweimal im selben Akkord zählt einmal.
    pub fn hinzu(&mut self, mut koepfe: Vec<Kopf>, dauer: i64) {
        koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.alter));
        koepfe.dedup_by_key(|k| k.ton.midi());
        let staerke = self.staerke.take();
        self.stimmen[self.stimme].push(Element { koepfe, dauer, staerke, tuole: None, unsichtbar: false });
    }

    /// Eine Pause, die nur Zeit füllt.
    pub fn unsichtbar_hinzu(&mut self, dauer: i64) {
        self.stimmen[self.stimme].push(Element { koepfe: vec![], dauer, staerke: None, tuole: None, unsichtbar: true });
    }

    /// Ein Element mit GESCHRIEBENER Dauer: in einer offenen Triole klingt
    /// es kürzer.
    fn notiert(&mut self, koepfe: Vec<Kopf>, d: i64, unsichtbar: bool, w: &str) -> Ergebnis<()> {
        let (dauer, tuole) = match self.tuole {
            Some((ist, soll, gruppe, _)) => {
                if (d * soll) % ist != 0 {
                    return Err(format!("'{}': diese Dauer geht in einer {}:{}-Gruppe nicht auf", w, ist, soll));
                }
                (d * soll / ist, Some(Tuole { ist, soll, gruppe }))
            }
            None => (d, None),
        };
        if unsichtbar { self.unsichtbar_hinzu(dauer); } else { self.hinzu(koepfe, dauer); }
        if let Some(e) = self.stimmen[self.stimme].last_mut() { e.tuole = tuole; }
        Ok(())
    }

    /// Eine Triole öffnen (`{3`, `{5:4`).
    fn tuole_auf(&mut self, w: &str) -> Ergebnis<()> {
        if self.tuole.is_some() { return Err(format!("'{}': Triolen ineinander kann das Modul nicht", w)); }
        let fehler = || format!("'{}' -- erwartet etwa {{3 oder {{5:4", w);
        let innen = &w[1..];
        let (ist, soll) = match innen.split_once(':') {
            Some((a, b)) => (a.parse::<i64>().map_err(|_| fehler())?, b.parse::<i64>().map_err(|_| fehler())?),
            None => {
                let a = innen.parse::<i64>().map_err(|_| fehler())?;
                // in die nächst kleinere Zweierpotenz: 3 -> 2, 5..7 -> 4; 2 -> 3
                let soll = if a == 2 { 3 } else { let mut s = 1; while s * 2 < a { s *= 2; } s };
                (a, soll)
            }
        };
        if !(2..=16).contains(&ist) || !(1..=16).contains(&soll) || ist == soll {
            return Err(format!("'{}': {} in der Zeit von {} geht nicht", w, ist, soll));
        }
        self.gruppen += 1;
        let start = self.laenge_von(self.stimme);
        self.tuole = Some((ist, soll, self.gruppen, start));
        Ok(())
    }

    /// Eine Triole schließen: sie muss in einem Takt liegen.
    fn tuole_zu(&mut self) -> Ergebnis<()> {
        let Some((ist, soll, _, start)) = self.tuole.take() else { return Err("'}' ohne '{' davor".into()) };
        let ende = self.laenge_von(self.stimme);
        if ende == start { return Err("eine leere Triole '{}'".into()); }
        let tl = self.takt_laenge();
        if start / tl != (ende - 1) / tl {
            return Err(format!("eine {}:{}-Gruppe ueber den Taktstrich (Takt {}) -- kann das Modul nicht", ist, soll, start / tl + 1));
        }
        Ok(())
    }

    /// Ein Kopf mehr am letzten Element (`<chord/>` in MusicXML); `false`,
    /// wenn davor keine Note steht.
    pub fn zum_letzten(&mut self, k: Kopf) -> bool {
        let Some(e) = self.stimmen[self.stimme].last_mut() else { return false };
        if e.koepfe.is_empty() { return false; }
        e.koepfe.push(k);
        e.koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.alter));
        e.koepfe.dedup_by_key(|k| k.ton.midi());
        true
    }

    /// Eine neue Nummer für eine Triolen-Gruppe (MusicXML).
    pub fn neue_gruppe(&mut self) -> u32 {
        self.gruppen += 1;
        self.gruppen
    }

    /// Die Stärke für das nächste Element (MusicXML).
    pub fn staerke_setzen(&mut self, s: u8) { self.staerke = Some(s); }

    /// Ticks aus Vierteln, mit der Prüfung, dass es sich schreiben lässt.
    pub fn ticks(beats: f64) -> Ergebnis<i64> {
        if !beats.is_finite() || beats <= 0.0 || beats > 100_000.0 {
            return Err(format!("Dauer {} -- erwartet mehr als 0 Viertel", beats));
        }
        let t = (beats * PPQ as f64).round() as i64;
        if (t as f64 - beats * PPQ as f64).abs() > 1e-6 || t % KUERZESTE != 0 {
            return Err(format!("Dauer {} Viertel laesst sich nicht in Vierundsechzigsteln schreiben", beats));
        }
        Ok(t)
    }

    /// Notentext lesen und anhängen (Form in docs/intern/entwurf-modul-notensatz.md).
    pub fn lesen(&mut self, text: &str) -> Ergebnis<()> {
        for zeile in text.lines() {
            let zeile = zeile.split('%').next().unwrap_or("");
            for wort in woerter(zeile) {
                self.wort(&wort)?;
            }
        }
        if self.akkord.take().is_some() {
            return Err("ein Akkord ist nicht geschlossen -- es fehlt '>'".into());
        }
        if self.tuole.take().is_some() {
            return Err("eine Triole ist nicht geschlossen -- es fehlt '}'".into());
        }
        Ok(())
    }

    fn wort(&mut self, w: &str) -> Ergebnis<()> {
        if self.akkord.is_some() {
            return self.im_akkord(w);
        }
        if w == "<" {
            self.akkord = Some(Vec::new());
            return Ok(());
        }
        if w.starts_with('>') {
            return Err(format!("'{}' ohne '<' davor", w));
        }
        if w.starts_with('{') { return self.tuole_auf(w); }
        if w == "}" { return self.tuole_zu(); }
        if let Some(v) = w.strip_prefix("voice=") {
            let n: i64 = v.parse().map_err(|_| format!("voice={} -- erwartet 1 bis {}", v, MAX_STIMMEN))?;
            return self.stimme_waehlen(n);
        }
        if let Some((k, v)) = w.split_once('=') {
            return self.kopf(k, v);
        }
        if w == "|" {
            let tl = self.takt_laenge();
            let pos = self.laenge_von(self.stimme);
            if pos % tl != 0 {
                return Err(format!("Taktstrich in Takt {}: der Takt hat erst {} von {} Vierteln",
                    pos / tl + 1, viertel(pos % tl), viertel(tl)));
            }
            return Ok(());
        }
        if let Some(s) = w.strip_prefix('!') {
            let st = STAERKEN.iter().find(|(n, _)| *n == s)
                .ok_or_else(|| format!("unbekannte Staerke '{}' -- erwartet !pp !p !mp !mf !f !ff", w))?;
            self.staerke = Some(st.1);
            return Ok(());
        }
        if w == "R" {
            if self.tuole.is_some() { return Err("R in einer Triole -- erst '}'".into()); }
            let tl = self.takt_laenge();
            let rest = tl - self.laenge_von(self.stimme) % tl;
            self.hinzu(Vec::new(), rest);
            return Ok(());
        }
        let z: Vec<char> = w.chars().collect();
        let erstes = z[0].to_ascii_lowercase();
        if erstes == 'r' || z[0] == 's' {
            let (d, bogen) = self.dauer_lesen(w, &z, 1)?;
            if bogen { return Err(format!("'{}': eine Pause hat keinen Haltebogen", w)); }
            return self.notiert(Vec::new(), d, z[0] == 's', w);
        }
        let (ton, i) = self.ton_lesen(w, &z)?;
        let (d, bogen) = self.dauer_lesen(w, &z, i)?;
        self.notiert(vec![Kopf { ton, bogen }], d, false, w)
    }

    /// Ein Wort zwischen `<` und `>`: ein Ton (mit `~`), oder das Ende.
    fn im_akkord(&mut self, w: &str) -> Ergebnis<()> {
        let z: Vec<char> = w.chars().collect();
        if z[0] == '>' {
            let koepfe = self.akkord.take().unwrap();
            if koepfe.is_empty() { return Err("ein leerer Akkord '<>'".into()); }
            let (d, bogen) = self.dauer_lesen(w, &z, 1)?;
            let koepfe = koepfe.into_iter().map(|k| Kopf { ton: k.ton, bogen: k.bogen || bogen }).collect();
            return self.notiert(koepfe, d, false, w);
        }
        if w == "<" || w == "|" || w == "}" || w.starts_with('{') || w.contains('=') || w.starts_with('!')
            || z[0].to_ascii_lowercase() == 'r' || z[0] == 's' {
            return Err(format!("'{}' im Akkord -- dort stehen nur Toene, dann '>' mit der Dauer", w));
        }
        let (ton, mut i) = self.ton_lesen(w, &z)?;
        let mut bogen = false;
        if i < z.len() && z[i] == '~' { bogen = true; i += 1; }
        if i < z.len() {
            return Err(format!("'{}': unerwartet '{}' -- die Dauer steht hinter '>'", w, z[i..].iter().collect::<String>()));
        }
        self.akkord.as_mut().unwrap().push(Kopf { ton, bogen });
        Ok(())
    }

    /// Tonname, Vorzeichen, Oktave; liefert die Stelle dahinter.
    fn ton_lesen(&mut self, w: &str, z: &[char]) -> Ergebnis<(Ton, usize)> {
        let stufe = match z[0].to_ascii_lowercase() {
            'h' => 6,
            c => NAMEN.iter().position(|&n| n == c).map(|p| p as i32)
                .ok_or_else(|| format!("'{}' ist weder Note noch Pause -- erwartet etwa c4/4, r/8, <c4 e g>/2 oder |", w))?,
        };
        let mut i = 1;
        let mut alter = 0;
        let mut aufloesung = false;
        while i < z.len() && matches!(z[i], '#' | 'b' | 'n') {
            match z[i] { '#' => alter += 1, 'b' => alter -= 1, _ => aufloesung = true }
            i += 1;
        }
        if !(-2..=2).contains(&alter) {
            return Err(format!("'{}': hoechstens zwei Vorzeichen", w));
        }
        if aufloesung && alter != 0 {
            return Err(format!("'{}': n (Aufloesung) passt nicht zu # oder b", w));
        }
        let anfang = i;
        while i < z.len() && z[i].is_ascii_digit() { i += 1; }
        if i > anfang {
            let o: i32 = z[anfang..i].iter().collect::<String>().parse().unwrap_or(99);
            if o > 9 { return Err(format!("'{}': Oktave {} -- erwartet 0 bis 9", w, o)); }
            self.oktave = o;
        }
        let ton = Ton { stufe, alter, oktave: self.oktave, aufloesung };
        if !(0..=127).contains(&ton.midi()) {
            return Err(format!("'{}' liegt ausserhalb von MIDI 0 bis 127", w));
        }
        Ok((ton, i))
    }

    /// `/n`, Punkte, `~` ab der Stelle `i`; danach muss das Wort zu Ende sein.
    fn dauer_lesen(&mut self, w: &str, z: &[char], mut i: usize) -> Ergebnis<(i64, bool)> {
        if i < z.len() && z[i] == '/' {
            i += 1;
            let a = i;
            while i < z.len() && z[i].is_ascii_digit() { i += 1; }
            let n: i64 = z[a..i].iter().collect::<String>().parse().unwrap_or(0);
            if ![1, 2, 4, 8, 16, 32, 64].contains(&n) {
                return Err(format!("'{}': Dauer /{} -- erwartet /1 /2 /4 /8 /16 /32 oder /64",
                    w, z[a..i].iter().collect::<String>()));
            }
            self.dauer = GANZE / n;
        }
        // Punkte gelten nur fuer diese Note; die naechste ohne Dauer nimmt
        // wieder den Grundwert.
        let mut grund = self.dauer;
        let mut d = grund;
        let mut punkte = 0;
        while i < z.len() && z[i] == '.' {
            grund /= 2;
            d += grund;
            punkte += 1;
            i += 1;
        }
        if punkte > 2 || grund < KUERZESTE {
            return Err(format!("'{}': so viele Punkte gehen nicht", w));
        }
        let mut bogen = false;
        if i < z.len() && z[i] == '~' {
            bogen = true;
            i += 1;
        }
        if i < z.len() {
            if (z[0].to_ascii_lowercase() == 'r' || z[0] == 's') && i == 1 && z[i].is_ascii_digit() {
                return Err(format!("'{}': eine Pause hat keine Oktave", w));
            }
            return Err(format!("'{}': unerwartet '{}'", w, z[i..].iter().collect::<String>()));
        }
        Ok((d, bogen))
    }

    fn kopf(&mut self, k: &str, v: &str) -> Ergebnis<()> {
        if !self.leer() {
            return Err(format!("{}= steht nur vor der ersten Note", k));
        }
        match k {
            "time" => {
                let (a, b) = v.split_once('/').ok_or_else(|| format!("time={} -- erwartet etwa time=3/4", v))?;
                let a: i64 = a.parse().map_err(|_| format!("time={} -- erwartet etwa time=3/4", v))?;
                let b: i64 = b.parse().map_err(|_| format!("time={} -- erwartet etwa time=3/4", v))?;
                self.takt_setzen(a, b)?;
            }
            "key" => self.tonart = tonart_lesen(v)?,
            "clef" => {
                self.schluessel = match v {
                    "treble" | "violin" | "g" => Schluessel::Violin,
                    "bass" | "f" => Schluessel::Bass,
                    "alto" | "c" => Schluessel::Alt,
                    _ => return Err(format!("clef={} -- erwartet treble, bass oder alto", v)),
                }
            }
            "tempo" => {
                let t: f64 = v.parse().map_err(|_| format!("tempo={} -- erwartet eine Zahl", v))?;
                self.tempo_setzen(t)?;
            }
            _ => return Err(format!("unbekannte Angabe '{}=' -- erwartet time, key, clef oder tempo", k)),
        }
        Ok(())
    }

    pub fn takt_setzen(&mut self, a: i64, b: i64) -> Ergebnis<()> {
        if !(1..=32).contains(&a) || ![1, 2, 4, 8, 16, 32].contains(&b) {
            return Err(format!("Taktart {}/{} -- Zaehler 1 bis 32, Nenner 1, 2, 4, 8, 16 oder 32", a, b));
        }
        self.zaehler = a;
        self.nenner = b;
        Ok(())
    }

    pub fn tempo_setzen(&mut self, t: f64) -> Ergebnis<()> {
        if !(10.0..=1000.0).contains(&t) {
            return Err(format!("Tempo {} -- erwartet 10 bis 1000 Viertel je Minute", zahl(t)));
        }
        self.tempo = t;
        Ok(())
    }

    /// Das Stück als Notentext: jede Note mit Oktave und Dauer, Taktstriche,
    /// nicht schreibbare Dauern als übergebundene Teile; weitere Stimmen
    /// hinter `voice=2` usw.
    pub fn text(&self) -> String {
        let mut t = format!("time={}/{} key={} clef={} tempo={}", self.zaehler, self.nenner,
            tonart_name(self.tonart), self.schluessel.name(), zahl(self.tempo));
        let mehrere = self.stimmen.iter().skip(1).any(|s| !s.is_empty());
        for (v, stimme) in self.stimmen.iter().enumerate() {
            if v > 0 && stimme.is_empty() { continue; }
            if mehrere {
                t.push_str(&format!("\nvoice={}", v + 1));
            }
            t.push_str(&self.stimme_text(stimme));
        }
        t.push('\n');
        t
    }

    fn stimme_text(&self, elemente: &[Element]) -> String {
        let tl = self.takt_laenge();
        let mut t = String::new();
        let mut pos = 0;
        let mut zeile = String::new();
        let ton_text = |ton: &Ton| {
            let mut s = String::new();
            s.push(NAMEN[ton.stufe as usize]);
            match ton.alter { -2 => s.push_str("bb"), -1 => s.push('b'), 1 => s.push('#'), 2 => s.push_str("##"), _ => {} }
            if ton.aufloesung && ton.alter == 0 { s.push('n'); }
            s.push_str(&ton.oktave.to_string());
            s
        };
        for (i, e) in elemente.iter().enumerate() {
            let gruppe = |e: &Element| e.tuole.map(|t| t.gruppe);
            if let Some(s) = e.staerke {
                let n = STAERKEN.iter().find(|(_, v)| *v == s).map(|(n, _)| *n).unwrap_or("mf");
                zeile.push_str(&format!(" !{}", n));
            }
            if let Some(tu) = e.tuole {
                if i == 0 || gruppe(&elemente[i - 1]) != Some(tu.gruppe) {
                    zeile.push_str(&format!(" {{{}:{}", tu.ist, tu.soll));
                }
            }
            let teile = zerlegen(e.geschrieben());
            for (k, (w, punkte, _)) in teile.iter().enumerate() {
                let letztes = k + 1 == teile.len();
                let mut dauer = format!("/{}", GANZE / w);
                for _ in 0..*punkte { dauer.push('.'); }
                zeile.push(' ');
                match e.koepfe.len() {
                    0 => { zeile.push(if e.unsichtbar { 's' } else { 'r' }); zeile.push_str(&dauer); }
                    1 => {
                        zeile.push_str(&ton_text(&e.koepfe[0].ton));
                        zeile.push_str(&dauer);
                        if !letztes || e.koepfe[0].bogen { zeile.push('~'); }
                    }
                    _ => {
                        // Alle gebunden: ein `~` hinter dem Akkord, sonst je Ton.
                        let alle = !letztes || e.koepfe.iter().all(|k| k.bogen);
                        let toene: Vec<String> = e.koepfe.iter().map(|k| {
                            let mut s = ton_text(&k.ton);
                            if !alle && k.bogen { s.push('~'); }
                            s
                        }).collect();
                        zeile.push_str(&format!("<{}>{}", toene.join(" "), dauer));
                        if alle { zeile.push('~'); }
                    }
                }
            }
            if let Some(tu) = e.tuole {
                if elemente.get(i + 1).and_then(gruppe) != Some(tu.gruppe) { zeile.push_str(" }"); }
            }
            pos += e.dauer;
            if pos % tl == 0 {
                zeile.push_str(" |");
                if (pos / tl) % 4 == 0 {
                    t.push('\n');
                    t.push_str(zeile.trim_start());
                    zeile.clear();
                }
            }
        }
        if !zeile.is_empty() {
            t.push('\n');
            t.push_str(zeile.trim_start());
        }
        t
    }

    /// Was erklingt: (Schlag, Dauer in Vierteln, MIDI-Ton, Stärke, Stimme);
    /// übergebundene Töne gleicher Höhe sind einer, ein Akkord gibt je Ton
    /// ein Ereignis.
    pub fn ereignisse(&self) -> Vec<[f64; 5]> {
        let mut aus: Vec<[f64; 5]> = Vec::new();
        // Ton -> Ereignis, das ein Haltebogen fortsetzt.
        let mut gebunden: Vec<(i32, usize)> = Vec::new();
        let beats = |t: i64| t as f64 / PPQ as f64;
        for (v, stimme) in self.stimmen.iter().enumerate() {
            // Jede Stimme beginnt vorn, mit der Vorgabe-Stärke.
            let mut pos = 0i64;
            let mut staerke = STAERKE_VORGABE;
            gebunden.clear();
            for e in stimme {
                if let Some(s) = e.staerke { staerke = s; }
                let mut neu_gebunden = Vec::new();
                for k in &e.koepfe {
                    let m = k.ton.midi();
                    let i = match gebunden.iter().find(|(t, _)| *t == m) {
                        Some(&(_, i)) => { aus[i][1] += beats(e.dauer); i }
                        None => { aus.push([beats(pos), beats(e.dauer), m as f64, staerke as f64, v as f64]); aus.len() - 1 }
                    };
                    if k.bogen { neu_gebunden.push((m, i)); }
                }
                gebunden = neu_gebunden;
                pos += e.dauer;
            }
        }
        aus.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap().then(a[4].partial_cmp(&b[4]).unwrap()).then(a[2].partial_cmp(&b[2]).unwrap()));
        aus
    }
}

/// Eine Zahl ohne ".0", wenn sie ganz ist.
pub fn zahl(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{}", x) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck {
        let mut s = Stueck::neu();
        s.lesen(t).unwrap();
        s
    }

    fn midi(e: &Element) -> Vec<i32> { e.koepfe.iter().map(|k| k.ton.midi()).collect() }

    #[test]
    fn tonarten() {
        assert_eq!(tonart_lesen("C"), Ok(0));
        assert_eq!(tonart_lesen("G"), Ok(1));
        assert_eq!(tonart_lesen("Bb"), Ok(-2));
        assert_eq!(tonart_lesen("F#m"), Ok(3));
        assert_eq!(tonart_lesen("Am"), Ok(0));
        assert_eq!(tonart_lesen("Ebm"), Ok(-6));
        assert_eq!(tonart_lesen("-3"), Ok(-3));
        assert!(tonart_lesen("X").is_err());
        assert!(tonart_lesen("8").is_err());
        assert_eq!(tonart_alter(2, 3), 1); // D-Dur: Fis
        assert_eq!(tonart_alter(2, 0), 1); // Cis
        assert_eq!(tonart_alter(2, 4), 0);
        assert_eq!(tonart_alter(-1, 6), -1); // F-Dur: B
        assert_eq!(tonart_alter(-1, 2), 0);
    }

    #[test]
    fn noten_lesen() {
        let s = stueck("time=3/4 key=G c4/4 d e/8. f#5/16 | bb3/2~ b/4 r/4 g##4/16");
        assert_eq!((s.zaehler, s.nenner, s.tonart), (3, 4, 1));
        let e = &s.stimmen[0];
        assert_eq!(e.len(), 8);
        assert_eq!(midi(&e[0]), vec![60]);
        assert_eq!(e[1].dauer, PPQ);           // die Dauer gilt weiter
        assert_eq!(e[2].dauer, PPQ * 3 / 4);   // punktierte Achtel
        assert_eq!(midi(&e[3]), vec![78]);
        assert_eq!(e[3].dauer, PPQ / 4);
        assert_eq!(midi(&e[4]), vec![58]);
        assert!(e[4].koepfe[0].bogen);
        assert_eq!(midi(&e[5]), vec![59]); // Oktave gilt weiter
        assert!(e[6].koepfe.is_empty());
        assert_eq!(midi(&e[7]), vec![69]);
        assert_eq!(e[7].koepfe[0].ton.stufe, 4);
    }

    #[test]
    fn akkorde_lesen() {
        let s = stueck("<c4 e g>/2 <g3 b d4~ f>/4.~ <d4 g3 b f4>/8 |<c4 e>");
        let e = &s.stimmen[0];
        assert_eq!(e.len(), 4);
        assert_eq!(midi(&e[0]), vec![60, 64, 67]);
        assert_eq!(e[0].dauer, 2 * PPQ);
        // aufsteigend geordnet; ~ hinter > bindet alle, ~ am Ton nur ihn
        assert_eq!(midi(&e[1]), vec![55, 59, 62, 65]);
        assert!(e[1].koepfe.iter().all(|k| k.bogen));
        assert_eq!(midi(&e[2]), vec![55, 59, 62, 65]);
        assert!(e[2].koepfe.iter().all(|k| !k.bogen));
        // ohne Dauer: die letzte (Achtel), Taktstrich direkt am Akkord
        assert_eq!(e[3].dauer, PPQ / 2);
        let s = stueck("<c4 e~ g>/4");
        let b: Vec<bool> = s.stimmen[0][0].koepfe.iter().map(|k| k.bogen).collect();
        assert_eq!(b, vec![false, true, false]);
    }

    #[test]
    fn fehler_im_notentext() {
        let mut s = Stueck::neu();
        assert_eq!(s.lesen("c4/4 d |").unwrap_err(), "Taktstrich in Takt 1: der Takt hat erst 2 von 4 Vierteln");
        assert!(Stueck::neu().lesen("x4").unwrap_err().contains("weder Note noch Pause"));
        assert!(Stueck::neu().lesen("c4/3").unwrap_err().contains("Dauer /3"));
        assert!(Stueck::neu().lesen("c4 time=3/4").unwrap_err().contains("nur vor der ersten Note"));
        assert!(Stueck::neu().lesen("r~").unwrap_err().contains("keinen Haltebogen"));
        assert!(Stueck::neu().lesen("r4").unwrap_err().contains("keine Oktave"));
        assert!(Stueck::neu().lesen("!fff").unwrap_err().contains("Staerke"));
        assert!(Stueck::neu().lesen("c#n4").unwrap_err().contains("Aufloesung"));
        assert!(Stueck::neu().lesen("<c4 e").unwrap_err().contains("nicht geschlossen"));
        assert!(Stueck::neu().lesen("<c4/4 e>").unwrap_err().contains("hinter '>'"));
        assert!(Stueck::neu().lesen("<c4 r>").unwrap_err().contains("im Akkord"));
        assert!(Stueck::neu().lesen("<>").unwrap_err().contains("leerer Akkord"));
        assert!(Stueck::neu().lesen("c4 >/4").unwrap_err().contains("ohne '<'"));
    }

    #[test]
    fn ganztaktpause_fuellt_den_takt() {
        let s = stueck("time=3/4 c4/4 R | R");
        assert_eq!(s.stimmen[0][1].dauer, 2 * PPQ);
        assert_eq!(s.stimmen[0][2].dauer, 3 * PPQ);
    }

    #[test]
    fn zerlegen_in_schreibbare_werte() {
        assert_eq!(zerlegen(PPQ), vec![(PPQ, 0, PPQ)]);
        assert_eq!(zerlegen(PPQ * 3 / 2), vec![(PPQ, 1, PPQ * 3 / 2)]);
        assert_eq!(zerlegen(PPQ * 5 / 2), vec![(2 * PPQ, 0, 2 * PPQ), (PPQ / 2, 0, PPQ / 2)]);
        assert_eq!(zerlegen(PPQ * 7 / 4), vec![(PPQ, 2, PPQ * 7 / 4)]);
        assert!(schreibbar(GANZE / 64));
        assert!(!schreibbar(PPQ * 5 / 4));
    }

    #[test]
    fn schreibweise_nach_tonart() {
        let mut s = Stueck::neu();
        assert_eq!(s.schreibweise(61), Ton { stufe: 0, alter: 1, oktave: 4, aufloesung: false });
        s.tonart = -3;
        assert_eq!(s.schreibweise(61), Ton { stufe: 1, alter: -1, oktave: 4, aufloesung: false });
        assert_eq!(s.schreibweise(63).stufe, 2); // Es aus der Tonart
        s.tonart = 7; // Cis-Dur: H# statt C
        let t = s.schreibweise(60);
        assert_eq!((t.stufe, t.alter, t.oktave), (6, 1, 3));
        assert_eq!(t.midi(), 60);
        s.tonart = -7; // Ces-Dur: Ces statt H
        let t = s.schreibweise(71);
        assert_eq!((t.stufe, t.alter, t.oktave), (0, -1, 5));
        assert_eq!(t.midi(), 71);
    }

    #[test]
    fn rundweg_als_text() {
        let s = stueck("time=6/8 key=Eb clef=bass tempo=72.5 !p c3/8. d/16 e/8 f/4.~ | f/2. | eb3/4 R | <c3 e g~>/4. <g3 c4>/4. |");
        let t = s.text();
        assert!(t.starts_with("time=6/8 key=Eb clef=bass tempo=72.5\n"), "{}", t);
        assert!(t.contains("<c3 e3 g3~>/4. <g3 c4>/4. |"), "{}", t);
        let mut zurueck = Stueck::neu();
        zurueck.lesen(&t).unwrap();
        assert_eq!(zurueck.stimmen[0], s.stimmen[0]);
        assert_eq!(zurueck.text(), t);
    }

    #[test]
    fn ereignisse_ziehen_haltebogen_zusammen() {
        let s = stueck("tempo=60 c4/4~ c/8 d/8 !f r/4 e/4~ f/4");
        let e = s.ereignisse();
        assert_eq!(e, vec![
            [0.0, 1.5, 60.0, 80.0, 0.0],
            [1.5, 0.5, 62.0, 80.0, 0.0],
            [3.0, 1.0, 64.0, 96.0, 0.0],
            [4.0, 1.0, 65.0, 96.0, 0.0],
        ]);
    }

    #[test]
    fn ereignisse_von_akkorden() {
        // c und g gebunden in den naechsten Akkord, e nicht; e4 dort neu.
        let s = stueck("<c4~ e g~>/4 <c4 e g>/4");
        let e = s.ereignisse();
        assert_eq!(e, vec![
            [0.0, 2.0, 60.0, 80.0, 0.0],
            [0.0, 1.0, 64.0, 80.0, 0.0],
            [0.0, 2.0, 67.0, 80.0, 0.0],
            [1.0, 1.0, 64.0, 80.0, 0.0],
        ]);
    }

    #[test]
    fn stimmen_lesen() {
        let s = stueck("c5/2 d | voice=2 c4/1 | voice=1 e5/1 |");
        assert_eq!(s.stimmen.len(), 2);
        assert_eq!(s.stimmen[0].len(), 3);
        assert_eq!(s.stimmen[1].len(), 1);
        assert_eq!(s.laenge_von(0), 8 * PPQ);
        assert_eq!(s.laenge_von(1), 4 * PPQ);
        assert_eq!(s.laenge(), 8 * PPQ);
        assert_eq!(s.anzahl(), 4);
        // R und | rechnen in der eigenen Stimme
        let s = stueck("c5/1 | voice=2 c4/4 R |");
        assert_eq!(s.stimmen[1][1].dauer, 3 * PPQ);
        let s = stueck("voice=2 s/2 c4/2");
        assert!(s.stimmen[1][0].unsichtbar && s.stimmen[1][0].koepfe.is_empty());
        assert!(Stueck::neu().lesen("voice=5").unwrap_err().contains("1 bis 4"));
    }

    #[test]
    fn triolen_lesen() {
        let s = stueck("{3 c4/8 d e} {5:4 c/16 d e f g} {3 <c4 e>/4 r e} f/2");
        let e = &s.stimmen[0];
        assert_eq!(e.len(), 12);
        assert_eq!(e[0].dauer, PPQ / 3);
        assert_eq!(e[0].geschrieben(), PPQ / 2);
        assert_eq!(e[0].tuole, Some(Tuole { ist: 3, soll: 2, gruppe: 1 }));
        assert_eq!(e[3].dauer, PPQ / 5);
        assert_eq!(e[3].tuole.unwrap().gruppe, 2);
        assert_eq!(e[8].dauer, 2 * PPQ / 3);
        assert!(e[9].koepfe.is_empty() && e[9].tuole.is_some());
        assert_eq!(e[11].tuole, None);
        assert_eq!(s.laenge(), 1 * PPQ + PPQ + 2 * PPQ + 2 * PPQ);
        let f = |t: &str| Stueck::neu().lesen(t).unwrap_err();
        assert!(f("{3 c4/8 d").contains("nicht geschlossen"));
        assert!(f("c4/4 }").contains("ohne '{'"));
        assert!(f("{3 {3 c4/8}").contains("ineinander"));
        assert!(f("{3 }").contains("leere"));
        assert!(f("c4/2. r/8 {3 c/8 d e}").contains("ueber den Taktstrich"));
        assert!(f("{x c4/8}").contains("erwartet etwa"));
        assert!(f("{3 R}").contains("R in einer Triole"));
    }

    #[test]
    fn rundweg_mit_stimmen_und_triolen() {
        let s = stueck("time=2/4 !f {3 c5/8 d e} f5/4 | <e5 g>/2 | voice=2 c4/2 | s/4 {3 g3/8 a b} |");
        let t = s.text();
        assert!(t.contains("{3:2 c5/8 d5/8 e5/8 }"), "{}", t);
        assert!(t.contains("\nvoice=2\n"), "{}", t);
        assert!(t.contains("s/4"), "{}", t);
        let mut z = Stueck::neu();
        z.lesen(&t).unwrap();
        assert_eq!(z.stimmen, s.stimmen);
        assert_eq!(z.text(), t);
    }

    #[test]
    fn ereignisse_je_stimme() {
        let s = stueck("!f c5/2 d5 | voice=2 c4/1 |");
        let e = s.ereignisse();
        assert_eq!(e, vec![
            [0.0, 2.0, 72.0, 96.0, 0.0],
            [0.0, 4.0, 60.0, 80.0, 1.0],
            [2.0, 2.0, 74.0, 96.0, 0.0],
        ]);
        let s = stueck("{3 c4/8 d e} r/4 r/2");
        let e = s.ereignisse();
        assert!((e[1][0] - 1.0 / 3.0).abs() < 1e-12 && (e[1][1] - 1.0 / 3.0).abs() < 1e-12);
    }
}
