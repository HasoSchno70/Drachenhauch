//! Griffbilder über Akkordsymbolen (`frames=on`): wie man einen Akkord auf
//! den Saiten des Systems greift. Was der Notentext selbst angibt
//! (`frame="Am7 x02010"`), geht vor; sonst wird ein Griff gesucht.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::modell::{Ergebnis, Stueck};

/// Je Saite von unten: gedämpft (`None`), leer (0) oder der Bund.
pub type Bild = Vec<Option<i32>>;

/// So viele Bünde zeigt ein Griffbild mindestens.
pub const FELDER: i32 = 4;

/// `x02010`, mit zweistelligen Bünden `x-12-14-14-13-12`.
pub fn lesen(t: &str) -> Option<Bild> {
    let teile: Vec<String> = if t.contains('-') { t.split('-').map(str::to_string).collect() } else { t.chars().map(|c| c.to_string()).collect() };
    let b: Bild = teile.iter().map(|w| match w.as_str() {
        "x" | "X" => Some(None),
        w => w.parse::<i32>().ok().filter(|b| (0..=24).contains(b)).map(Some),
    }).collect::<Option<_>>()?;
    ((3..=10).contains(&b.len()) && b.iter().any(|b| b.is_some())).then_some(b)
}

pub fn text(b: &Bild) -> String {
    let t: Vec<String> = b.iter().map(|b| b.map(|b| b.to_string()).unwrap_or("x".into())).collect();
    t.join(if t.iter().any(|w| w.len() > 1) { "-" } else { "" })
}

/// `frame="Am7 x02010"`: Akkord und Griff.
pub fn angabe_lesen(v: &str) -> Ergebnis<(String, Bild)> {
    v.trim().rsplit_once(' ').and_then(|(a, g)| Some((a.trim().to_string(), lesen(g)?)))
        .ok_or_else(|| format!("frame=\"{}\" -- erwartet Akkord und Griff von der tiefsten Saite: frame=\"Am7 x02010\" (ab Bund 10 mit -: x-12-14-14-13-12)", v))
}

/// Der erste Bund, den ein Griffbild zeigt: 1, solange alles hineinpasst.
pub fn erster_bund(b: &Bild) -> i32 {
    let gegriffen = || b.iter().flatten().filter(|&&b| b > 0);
    if gegriffen().all(|&b| b <= FELDER) { 1 } else { gegriffen().min().copied().unwrap_or(1) }
}

/// Wie viele Bünde es zeigt.
pub fn felder(b: &Bild) -> i32 { (b.iter().flatten().max().copied().unwrap_or(0) - erster_bund(b) + 1).max(FELDER) }

/// Der Finger, der quer liegt: (Bund, erste und letzte Saite) -- nur, wenn
/// die Hand sonst nicht reicht.
pub fn quer(b: &Bild) -> Option<(i32, usize, usize)> {
    let m = b.iter().flatten().filter(|&&b| b > 0).min().copied()?;
    let von = b.iter().position(|&q| q == Some(m))?;
    let bis = b.iter().rposition(|&q| q == Some(m))?;
    let gegriffen = b.iter().flatten().filter(|&&b| b > 0).count();
    (bis > von && gegriffen > 4 && b[von..=bis].iter().all(|q| q.is_some_and(|q| q >= m))).then_some((m, von, bis))
}

/// Wie viele Finger ein Griff braucht.
fn finger(b: &Bild) -> usize {
    let gegriffen = b.iter().flatten().filter(|&&b| b > 0).count();
    quer(b).map(|(m, ..)| 1 + b.iter().flatten().filter(|&&b| b > m).count()).unwrap_or(gegriffen)
}

/// Was man auf der Gitarre lernt: je Art die offenen Griffe und die Formen,
/// die den Hals hinaufwandern (hier im ersten Bund).
const GITARRE: [(&str, &[&str], &[&str]); 9] = [
    ("major", &["x32010", "xx0232", "022100", "320003", "x02220"], &["133211", "x13331"]),
    ("minor", &["xx0231", "022000", "x02210"], &["133111", "x13321"]),
    ("dominant", &["x32310", "xx0212", "020100", "320001", "x02020", "x21202"], &["131211", "x13131"]),
    ("minor-seventh", &["xx0211", "020000", "x02010"], &["131111", "x13121"]),
    ("major-seventh", &["x32000", "xx0222", "021100", "xx3210", "320002", "x02120"], &["x13231"]),
    ("suspended-fourth", &["x33011", "xx0233", "022200", "x02230"], &["133311", "x13341"]),
    ("suspended-second", &["xx0230", "x02200"], &["x13311"]),
    ("half-diminished", &[], &["x1212x", "1x110x"]),
    ("power", &["022xxx", "x022xx", "xx023x"], &["133xxx", "x133xx"]),
];

/// Der Griff aus der Tafel: offen, sonst die tiefere der Formen.
fn gelernt(art: &str, grund: i32, stimmung: &[i32]) -> Option<Bild> {
    let (_, offen, formen) = GITARRE.iter().find(|g| g.0 == art)?;
    let tiefster = |b: &Bild| b.iter().zip(stimmung).find_map(|(q, s)| Some((q.as_ref()? + s) % 12));
    if let Some(b) = offen.iter().filter_map(|t| lesen(t)).find(|b| tiefster(b) == Some(grund)) { return Some(b); }
    formen.iter().filter_map(|t| lesen(t)).map(|b| {
        let hoch = (grund - tiefster(&b).unwrap_or(0)).rem_euclid(12);
        (hoch, b.iter().map(|q| q.map(|q| q + hoch)).collect())
    }).min_by_key(|f| f.0).map(|f| f.1)
}

/// Die Töne eines Akkordsymbols (0 = C), der, der fehlen darf (die Quinte,
/// wenn es genug andere gibt), der tiefste und die Art, wenn nichts dazukommt.
pub fn toene(akkord: &str) -> Option<(Vec<i32>, Option<i32>, i32, Option<&'static str>)> {
    let hoehe = |t: &str| crate::musicxml::grundton(t).map(|(_, stufe, alter, rest)| {
        let h = [9, 11, 0, 2, 4, 5, 7][(stufe as u8 - b'A') as usize] + alter;
        (h.rem_euclid(12), rest.to_string())
    });
    let (kopf, bass) = match akkord.rsplit_once('/').and_then(|(k, b)| Some((k, hoehe(b).filter(|b| b.1.is_empty())?.0))) {
        Some((k, b)) => (k, Some(b)),
        None => (akkord, None),
    };
    let (grund, rest) = hoehe(kopf)?;
    // die längste bekannte Art, dahinter Zusätze: add9, b9, sus4, no3
    let (art, name) = crate::musicxml::AKKORD_ARTEN.iter().flat_map(|a| a.1.iter().map(move |n| (a.0, *n)))
        .filter(|a| rest.starts_with(a.1)).max_by_key(|a| a.1.len())?;
    let mut t: Vec<i32> = match art {
        "major" => vec![0, 4, 7], "minor" => vec![0, 3, 7], "augmented" => vec![0, 4, 8], "diminished" => vec![0, 3, 6],
        "dominant" => vec![0, 4, 7, 10], "major-seventh" => vec![0, 4, 7, 11], "minor-seventh" => vec![0, 3, 7, 10],
        "diminished-seventh" => vec![0, 3, 6, 9], "augmented-seventh" => vec![0, 4, 8, 10], "half-diminished" => vec![0, 3, 6, 10],
        "major-minor" => vec![0, 3, 7, 11], "major-sixth" => vec![0, 4, 7, 9], "minor-sixth" => vec![0, 3, 7, 9],
        "dominant-ninth" => vec![0, 4, 7, 10, 2], "major-ninth" => vec![0, 4, 7, 11, 2], "minor-ninth" => vec![0, 3, 7, 10, 2],
        "dominant-11th" => vec![0, 7, 10, 5], "major-11th" => vec![0, 7, 11, 5], "minor-11th" => vec![0, 3, 7, 10, 5],
        "dominant-13th" => vec![0, 4, 7, 10, 9], "major-13th" => vec![0, 4, 7, 11, 9], "minor-13th" => vec![0, 3, 7, 10, 9],
        "suspended-second" => vec![0, 2, 7], "suspended-fourth" => vec![0, 5, 7], "power" => vec![0, 7],
        _ => return None,
    };
    let mut z = rest[name.len()..].replace(['(', ')', ' ', ','], "");
    let schlicht = (z.is_empty() && bass.is_none()).then_some(art);
    while !z.is_empty() {
        let wort = ["add", "no", "sus", "b", "#"].into_iter().find(|w| z.starts_with(w)).unwrap_or("");
        let mut r = &z[wort.len()..];
        let vz = match (wort, r.chars().next()) { ("b", _) => -1, ("#", _) => 1, (_, Some('b')) => { r = &r[1..]; -1 } (_, Some('#')) => { r = &r[1..]; 1 } _ => 0 };
        let ziffern = r.chars().take_while(|c| c.is_ascii_digit()).count();
        let n: usize = r[..ziffern].parse().ok()?;
        let h = (*[0, 0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21].get(n)? + vz) % 12;
        match wort {
            "no" => t.retain(|&q| q != h && !(n == 3 && q == 3)),
            "sus" => { t.retain(|q| ![3, 4].contains(q)); t.push(h); }
            // eine veränderte Quinte tritt an die Stelle der reinen
            _ => { if n == 5 { t.retain(|&q| q != 7); } if !t.contains(&h) { t.push(h); } }
        }
        z = r[ziffern..].to_string();
    }
    let ton = |q: i32| (q + grund) % 12;
    // ab vier Tönen darf die reine Quinte fehlen
    let quinte = (t.len() > 3 && t.contains(&7)).then(|| ton(7));
    let mut t: Vec<i32> = t.into_iter().map(ton).collect();
    let bass = bass.unwrap_or(grund);
    if !t.contains(&bass) { t.push(bass); }
    Some((t, quinte, bass, schlicht))
}

/// Ein Griff für den Akkord auf diesen Saiten (von unten), der bequemste.
pub fn suchen(akkord: &str, stimmung: &[i32]) -> Option<Bild> {
    thread_local! { static BEKANNT: RefCell<HashMap<(String, Vec<i32>), Option<Bild>>> = RefCell::default(); }
    let k = (akkord.to_string(), stimmung.to_vec());
    if let Some(b) = BEKANNT.with(|m| m.borrow().get(&k).cloned()) { return b; }
    let b = suchen_neu(akkord, stimmung);
    BEKANNT.with(|m| m.borrow_mut().insert(k, b.clone()));
    b
}

fn suchen_neu(akkord: &str, stimmung: &[i32]) -> Option<Bild> {
    let (toene, quinte, bass, art) = toene(akkord)?;
    if stimmung == crate::tab::GITARRE {
        if let Some(b) = art.and_then(|a| gelernt(a, bass, stimmung)) { return Some(b); }
    }
    // Auf der Ukulele klingt die unterste Saite nicht am tiefsten.
    let steigend = stimmung.windows(2).all(|w| w[0] <= w[1]);
    let mut best: Option<(i32, Bild)> = None;
    for lage in 1..=9 {
        // je Saite: gedämpft, leer oder ein Bund in der Hand
        let wahl: Vec<Vec<Option<i32>>> = stimmung.iter().map(|&s| {
            std::iter::once(None).chain(std::iter::once(0).chain(lage..lage + FELDER).filter(|b| toene.contains(&((s + b) % 12))).map(Some)).collect()
        }).collect();
        let mut stelle = vec![0usize; wahl.len()];
        'alle: loop {
            let b: Bild = stelle.iter().zip(&wahl).map(|(&i, w)| w[i]).collect();
            if let Some(k) = kosten(&b, stimmung, &toene, quinte, steigend.then_some(bass)) {
                if best.as_ref().is_none_or(|q| k < q.0) { best = Some((k, b)); }
            }
            for (s, w) in stelle.iter_mut().zip(&wahl) {
                *s += 1;
                if *s < w.len() { continue 'alle; }
                *s = 0;
            }
            break;
        }
    }
    best.map(|b| b.1)
}

fn kosten(b: &Bild, stimmung: &[i32], toene: &[i32], quinte: Option<i32>, bass: Option<i32>) -> Option<i32> {
    let von = b.iter().position(|q| q.is_some())?;
    let bis = b.iter().rposition(|q| q.is_some())?;
    // dazwischen klingt jede Saite
    if b[von..=bis].contains(&None) { return None; }
    let klang: Vec<i32> = b.iter().zip(stimmung).filter_map(|(q, s)| Some((q.as_ref()? + s) % 12)).collect();
    if bass.is_some_and(|t| klang[0] != t) { return None; }
    if toene.iter().any(|t| !klang.contains(t) && Some(*t) != quinte) { return None; }
    let f = finger(b) as i32;
    if f > 4 { return None; }
    let hoch = b.iter().flatten().max().copied().unwrap_or(0);
    let tief = b.iter().flatten().filter(|&&q| q > 0).min().copied().unwrap_or(0);
    let spreizung = (hoch - tief).max(0);
    let fehlt = quinte.is_some_and(|q| !klang.contains(&q)) as i32;
    Some(5 * von as i32 + 14 * (b.len() - 1 - bis) as i32 + 2 * f + 3 * (tief - 1).max(0) + 4 * spreizung + 6 * quer(b).is_some() as i32 + 4 * fehlt
        + b.iter().flatten().sum::<i32>() / 2)
}

impl Stueck {
    /// Das Griffbild über einem Akkordsymbol des Systems `s`.
    pub fn griffbild(&self, s: usize, akkord: &str) -> Option<Bild> {
        if !self.griffbilder { return None; }
        self.griffe_hand.get(akkord).cloned().or_else(|| suchen(akkord, self.stimmung(s)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uebliche_griffe() {
        let g = [40, 45, 50, 55, 59, 64];
        let mut anders = Vec::new();
        for (a, soll) in [("C", "x32010"), ("D", "xx0232"), ("E", "022100"), ("F", "133211"), ("G", "320003"), ("A", "x02220"), ("B", "x24442"),
            ("Am", "x02210"), ("Bm", "x24432"), ("Dm", "xx0231"), ("Em", "022000"), ("Cm", "x35543"), ("Fm", "133111"), ("Gm", "355333"), ("F#m", "244222"),
            ("C7", "x32310"), ("D7", "xx0212"), ("E7", "020100"), ("G7", "320001"), ("A7", "x02020"), ("B7", "x21202"),
            ("Am7", "x02010"), ("Dm7", "xx0211"), ("Em7", "020000"), ("Cmaj7", "x32000"), ("Fmaj7", "xx3210"), ("Bb", "x13331"), ("Eb", "x68886"),
            ("Dsus4", "xx0233"), ("Asus4", "x02230"), ("G/B", "x20003"), ("D/F#", "200232"), ("Bm7b5", "x2323x"), ("F#m7b5", "2x221x")] {
            let ist = suchen(a, &g).map(|b| text(&b)).unwrap_or_default();
            if ist != soll { anders.push(format!("{} {} statt {}", a, ist, soll)); }
        }
        assert!(anders.is_empty(), "{}", anders.join("\n"));
        // was die Tafel kennt, klingt auch so
        for art in GITARRE {
            let name = crate::musicxml::AKKORD_ARTEN.iter().find(|a| a.0 == art.0).unwrap().1[0];
            for grund in ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"] {
                let akkord = format!("{}{}", grund, name);
                let (t, quinte, bass, _) = toene(&akkord).unwrap();
                let b = suchen(&akkord, &g).unwrap();
                let klang: Vec<i32> = b.iter().zip(g).filter_map(|(q, s)| Some((q.as_ref()? + s) % 12)).collect();
                assert!(klang[0] == bass && klang.iter().all(|k| t.contains(k)) && t.iter().all(|k| klang.contains(k) || Some(*k) == quinte), "{} {}", akkord, text(&b));
            }
        }
    }

    #[test]
    fn gesuchte_griffe_und_angaben() {
        // andere Saiten, Zusaetze, ein anderer Bass
        assert_eq!(suchen("C", &[67, 60, 64, 69]).map(|b| text(&b)).unwrap(), "0003");
        assert_eq!(suchen("G7", &[67, 60, 64, 69]).map(|b| text(&b)).unwrap(), "0212");
        for a in ["Cadd9", "E7#9", "G7sus4", "C9", "Am/G", "Dm6", "F13", "Cmaj9", "A7(b9)"] {
            let b = suchen(a, crate::tab::GITARRE).unwrap_or_else(|| panic!("{}", a));
            assert!(finger(&b) <= 4 && felder(&b) == FELDER, "{} {}", a, text(&b));
        }
        assert!(suchen("N.C.", crate::tab::GITARRE).is_none() && suchen("Cquatsch", crate::tab::GITARRE).is_none());
        let b = lesen("x-12-14-14-13-12").unwrap();
        assert_eq!((text(&b).as_str(), erster_bund(&b), felder(&b)), ("x-12-14-14-13-12", 12, 4));
        assert_eq!(quer(&lesen("133211").unwrap()), Some((1, 0, 5)));
        assert_eq!(quer(&lesen("x02220").unwrap()), None);
        assert!(lesen("xxxxxx").is_none() && lesen("12").is_none() && lesen("x0z010").is_none());
        assert!(angabe_lesen("Am7").unwrap_err().contains("x02010"));
    }
}
