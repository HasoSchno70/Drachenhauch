//! Generalbass: Ziffern unter der Bassstimme, von oben nach unten (`fig="6 4"`).

use crate::modell::Ergebnis;

/// Eine Ziffer: Vorzeichen davor (auch allein), Zahl, dahinter durchgestrichen
/// (`/`) oder mit Kreuz (`+`); `weiter`: ein Strich führt die Ziffer davor fort.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Figur {
    pub vorzeichen: Option<i32>,
    pub zahl: String,
    pub zusatz: Option<char>,
    pub weiter: bool,
}

const VORZEICHEN: [(&str, i32, &str); 5] = [("##", 2, "double-sharp"), ("bb", -2, "flat-flat"), ("#", 1, "sharp"), ("b", -1, "flat"), ("n", 0, "natural")];

pub fn lesen(text: &str) -> Ergebnis<Vec<Figur>> {
    let fehler = || format!("fig=\"{}\" -- erwartet Ziffern von oben nach unten: \"6 4\", \"#6\", \"7/\", \"#\" oder \"_\" fuer einen Strich", text);
    let figur = |w: &str| -> Option<Figur> {
        if w == "_" { return Some(Figur { weiter: true, ..Figur::default() }); }
        let v = VORZEICHEN.iter().find(|v| w.starts_with(v.0));
        let rest = &w[v.map(|v| v.0.len()).unwrap_or(0)..];
        let zahl: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        let zusatz = match &rest[zahl.len()..] { "" => None, "/" => Some('/'), "+" => Some('+'), _ => return None };
        let gut = if zahl.is_empty() { v.is_some() && zusatz.is_none() } else { (1..=19).contains(&zahl.parse::<u32>().ok()?) };
        gut.then(|| Figur { vorzeichen: v.map(|v| v.1), zahl, zusatz, weiter: false })
    };
    let aus: Vec<Figur> = text.split_whitespace().map(figur).collect::<Option<_>>().ok_or_else(fehler)?;
    if aus.is_empty() || aus.len() > 5 { return Err(fehler()); }
    Ok(aus)
}

pub fn text(f: &[Figur]) -> String {
    let teil = |f: &Figur| {
        if f.weiter { return "_".to_string(); }
        let v = f.vorzeichen.and_then(|v| VORZEICHEN.iter().find(|w| w.1 == v)).map(|v| v.0).unwrap_or("");
        format!("{}{}{}", v, f.zahl, f.zusatz.map(String::from).unwrap_or_default())
    };
    f.iter().map(teil).collect::<Vec<_>>().join(" ")
}

/// Die Ziffern als `<figured-bass>`; `dauer`: so lange bis zu den nächsten unter
/// derselben Note. Ohne Ziffern nur die Zeit.
pub fn xml(f: &[Figur], dauer: Option<i64>) -> String {
    let mut x = if f.is_empty() { "      <figured-bass print-object=\"no\">\n        <figure/>\n".to_string() } else { "      <figured-bass>\n".to_string() };
    for f in f {
        x.push_str("        <figure>\n");
        if let Some(v) = f.vorzeichen.and_then(|v| VORZEICHEN.iter().find(|w| w.1 == v)) { x.push_str(&format!("          <prefix>{}</prefix>\n", v.2)); }
        if !f.zahl.is_empty() { x.push_str(&format!("          <figure-number>{}</figure-number>\n", f.zahl)); }
        match f.zusatz { Some('/') => x.push_str("          <suffix>slash</suffix>\n"), Some(_) => x.push_str("          <suffix>plus</suffix>\n"), None => {} }
        if f.weiter { x.push_str("          <extend type=\"continue\"/>\n"); }
        x.push_str("        </figure>\n");
    }
    if let Some(d) = dauer { x.push_str(&format!("        <duration>{}</duration>\n", d)); }
    x.push_str("      </figured-bass>\n");
    x
}

/// Aus `<figured-bass>`; was das Modul nicht kennt, fehlt.
pub fn aus_xml(el: &crate::musicxml::Knoten) -> Vec<Figur> {
    if el.attr("print-object") == Some("no") { return Vec::new(); }
    el.alle("figure").filter_map(|f| {
        let vz = |n: &str| f.text_von(n).and_then(|t| VORZEICHEN.iter().find(|v| v.2 == t)).map(|v| v.1);
        let zahl = f.text_von("figure-number").filter(|z| !z.is_empty() && z.chars().all(|c| c.is_ascii_digit())).unwrap_or("").to_string();
        let strich = |n: &str| match f.text_von(n) { Some("slash" | "backslash" | "cross" | "vertical") => Some('/'), Some("plus") => Some('+'), _ => None };
        let vorzeichen = vz("prefix").or(vz("suffix"));
        // (ein Strich hinter einer Ziffer steht hier an der nächsten Stelle)
        let weiter = zahl.is_empty() && vorzeichen.is_none() && f.kind("extend").is_some();
        let zusatz = if zahl.is_empty() { None } else { strich("suffix").or(strich("prefix")) };
        (weiter || !zahl.is_empty() || vorzeichen.is_some()).then_some(Figur { vorzeichen, zahl, zusatz, weiter })
    }).take(5).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::{Stueck, PPQ};
    use crate::{musicxml, satz};

    fn stueck(t: &str) -> Stueck { let mut s = Stueck::neu(); s.lesen(t).unwrap(); s }

    #[test]
    fn ziffern_lesen() {
        for t in ["6", "6 4", "#6 4/ 3", "#", "n", "bb7 5+", "_ 5", "11 9"] { assert_eq!(text(&lesen(t).unwrap()), t); }
        for t in ["", "x", "6/4", "/", "44", "0", "+", "1 2 3 4 5 6"] { assert!(lesen(t).is_err(), "{}", t); }
        let s = stueck("clef=bass fig=\"6 4\" fig=\"5  3\"@1 c3/2 fig=\"#\" g2/2 |");
        assert!(s.text().contains("fig=\"6 4\" fig=\"5 3\"@1 c3/2 fig=\"#\" g2/2"), "{}", s.text());
        assert_eq!(stueck(&s.text()).text(), s.text());
        assert!(Stueck::neu().lesen("fig=\"6x\"").unwrap_err().contains("6 4"));
    }

    #[test]
    fn ziffern_ueber_musicxml() {
        // unter der zweiten Stelle einer Note, im zweiten System, ohne Ziffern am Anfang
        let s = stueck("c5/1 | c5/2 d | staff=2 clef=bass fig=\"#6 4/\" fig=\"_ 3\"@1 c3/2 fig=\"7\"@1.5 g2/2 | fig=\"n\" c3/1 |");
        let x = musicxml::schreiben(&s);
        assert!(x.contains("<prefix>sharp</prefix>\n          <figure-number>6</figure-number>") && x.contains("<suffix>slash</suffix>"), "{}", x);
        assert_eq!(musicxml::lesen(&x, 0).unwrap().text(), s.text());
    }

    #[test]
    fn ziffern_transponieren() {
        // d-Moll: fis, cis; in c-Moll sind es e und h, die dort b-Vorzeichen hätten
        let mut s = stueck("key=Dm clef=bass fig=\"#\" d3/2 fig=\"#6 b5 4\" e3/2 |");
        s.transponieren(-2).unwrap();
        assert!(s.text().contains("fig=\"n\" c3/2 fig=\"n6 b5 4\" d3/2"), "{}", s.text());
    }

    #[test]
    fn ziffern_im_satz() {
        let s = stueck("clef=bass c2/4( fig=\"6 4\" d) fig=\"_ 3\" e/2 | fig=\"#6/\"@1 f/1 |");
        let z = satz::setzen(&s, 60.0);
        let ort = |c: char| z.glyphen.iter().find(|g| g[4] == 1.0 && g[0] as u32 == c as u32 && g[1] > 5.0 && g[2] > 4.5).map(|g| (g[1], g[2])).unwrap_or_else(|| panic!("{}", c));
        let (sechs, vier, drei) = (ort('6'), ort('4'), ort('3'));
        // untereinander, unter der tiefen Note, alle oberen auf einer Höhe
        assert!(sechs.0 == vier.0 && vier.1 - sechs.1 > 1.2 && sechs.1 > 6.0 && drei.1 == vier.1, "{:?} {:?} {:?}", sechs, vier, drei);
        // der Strich führt von der 6 bis unter das e
        let strich = z.linien.iter().find(|l| l[1] == l[3] && (l[1] - sechs.1).abs() < 0.01).unwrap();
        assert!(strich[0] > sechs.0 && strich[0] < drei.0 && strich[2] >= drei.0, "{:?}", strich);
        // die Ziffer mitten in der Ganzen hat ihren Platz, durchgestrichen und mit Kreuz
        let f = z.rechteck(3).unwrap();
        let spaet = z.glyphen.iter().filter(|g| g[4] == 1.0 && g[0] as u32 == '6' as u32 && g[2] > 4.5).map(|g| g[1]).fold(0.0, f64::max);
        assert!(spaet > f[0] + f[2] + 0.5, "{} {:?}", spaet, f);
        assert!(z.linien.iter().any(|l| l[0] != l[2] && l[1] != l[3] && (l[0] + l[2]) / 2.0 - spaet < 0.5));
        assert_eq!(s.anweisungen.range((0, 0)..).filter(|a| a.1.figuren.is_some()).map(|a| a.0 .1 / PPQ).collect::<Vec<_>>(), vec![1, 2, 5]);
    }
}
