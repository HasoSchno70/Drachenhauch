//! MusicXML lesen und schreiben (auch gepackt als `.mxl`).
//!
//! Gelesen wird der gewählte `<part>` (oder alle untereinander) mit bis zu
//! 16 Systemen (`<staff>`)
//! zu je bis zu vier Stimmen (`<voice>`, in der Reihenfolge ihres
//! Auftretens) -- mit Akkorden, Haltebögen, Legatobögen, Artikulation,
//! Pausen, Triolen, Dynamik, Tempo, Takt- und Tonartwechseln,
//! Wiederholungen samt Klammern, Schlüsseln und Schlüsselwechseln, Gabeln,
//! Akkordsymbolen, Oktavierung, Pedal und Fingersatz. Was sich
//! nicht lesen lässt, ist ein Fehler mit Taktnummer, kein stilles Weglassen. Geschrieben wird MusicXML 4.0.
//!
//! Der XML-Leser ist klein und eigen: MusicXML braucht nur Elemente,
//! Attribute, Text und die fünf Entitäten -- keine Namensräume, kein Schema.

use crate::modell::{Strich, AUFSCHLAG, ABZUG, VIBRATO, ZIEHEN, zerlegen, Tempo, Zeigen, ohne_striche, STRICHE, TRILLERT, TRILLERZUG, staerke_klang, staerke_lesen, staerke_name, zahl, STAMM, FLAGEOLETT, STICHNOTE, KREUZKOPF, SCHRAEG, HALS_HOCH, HALS_RUNTER, ABSTRICH, ATEM, AUFSTRICH, DOPPELSCHLAG, DOPPELSCHLAG_UM, GLISSANDO, KEIL, MORDENT, PRALLER, TREMOLO, ZAESUR, ARPEGGIO, TRILLER, Gabel, Ergebnis, Kopf, Schluessel, Silbe, MAX_STROPHEN, Sprung, Stueck, Ton, Tuole, Vorschlag, AKZENT, FERMATE, GANZE, KUERZESTE, MARCATO, MAX_LEGATO, MAX_STIMMEN,
    MAX_SYSTEME, PPQ, STACCATO, TENUTO};
use crate::griffbild::{self, Bild};
use crate::partitur::Name;
use crate::satz;
use crate::trommel::{self, Form};

// ---------------------------------------------------------------- XML

/// Ein Element mit Attributen, Kindern und seinem Text (zusammengefügt).
#[derive(Debug, Default)]
pub struct Knoten {
    pub name: String,
    pub attr: Vec<(String, String)>,
    pub kinder: Vec<Knoten>,
    pub text: String,
}

impl Knoten {
    pub fn kind(&self, n: &str) -> Option<&Knoten> { self.kinder.iter().find(|k| k.name == n) }
    pub fn alle<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a Knoten> + 'a {
        self.kinder.iter().filter(move |k| k.name == n)
    }
    pub fn text_von(&self, n: &str) -> Option<&str> { self.kind(n).map(|k| k.text.trim()) }
    pub fn attr(&self, n: &str) -> Option<&str> {
        self.attr.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str())
    }
    /// Alle Nachfahren dieses Namens, in Reihenfolge.
    fn suche<'a>(&'a self, n: &str, aus: &mut Vec<&'a Knoten>) {
        for k in &self.kinder {
            if k.name == n { aus.push(k); }
            k.suche(n, aus);
        }
    }
}

fn entitaeten(t: &str) -> Ergebnis<String> {
    if !t.contains('&') { return Ok(t.to_string()); }
    let mut aus = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find('&') {
        aus.push_str(&rest[..i]);
        let ende = rest[i..].find(';').ok_or("XML: '&' ohne ';'")?;
        let name = &rest[i + 1..i + ende];
        let c = match name {
            "lt" => '<', "gt" => '>', "amp" => '&', "quot" => '"', "apos" => '\'',
            _ if name.starts_with("#x") => u32::from_str_radix(&name[2..], 16).ok().and_then(char::from_u32)
                .ok_or_else(|| format!("XML: unbekannte Entitaet '&{};'", name))?,
            _ if name.starts_with('#') => name[1..].parse::<u32>().ok().and_then(char::from_u32)
                .ok_or_else(|| format!("XML: unbekannte Entitaet '&{};'", name))?,
            _ => return Err(format!("XML: unbekannte Entitaet '&{};'", name)),
        };
        aus.push(c);
        rest = &rest[i + ende + 1..];
    }
    aus.push_str(rest);
    Ok(aus)
}

/// Die Zeile einer Stelle, für Meldungen.
fn zeile(text: &str, pos: usize) -> usize { text[..pos.min(text.len())].matches('\n').count() + 1 }

/// Ein XML-Dokument als Baum (das Wurzelelement).
pub fn parsen(text: &str) -> Ergebnis<Knoten> {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut stapel: Vec<Knoten> = Vec::new();
    let mut wurzel: Option<Knoten> = None;
    let mut i = 0;
    let b = t.as_bytes();
    let bis = |i: usize, s: &str| -> Ergebnis<usize> {
        t[i..].find(s).map(|k| i + k).ok_or_else(|| format!("XML Zeile {}: '{}' fehlt", zeile(t, i), s))
    };
    while i < b.len() {
        if b[i] != b'<' {
            let j = t[i..].find('<').map(|k| i + k).unwrap_or(b.len());
            let stueck = entitaeten(&t[i..j])?;
            match stapel.last_mut() {
                Some(k) => k.text.push_str(&stueck),
                None if stueck.trim().is_empty() => {}
                None => return Err(format!("XML Zeile {}: Text ausserhalb des Wurzelelements", zeile(t, i))),
            }
            i = j;
            continue;
        }
        if t[i..].starts_with("<?") { i = bis(i, "?>")? + 2; continue; }
        if t[i..].starts_with("<!--") { i = bis(i, "-->")? + 3; continue; }
        if t[i..].starts_with("<![CDATA[") {
            let e = bis(i, "]]>")?;
            if let Some(k) = stapel.last_mut() { k.text.push_str(&t[i + 9..e]); }
            i = e + 3;
            continue;
        }
        if t[i..].starts_with("<!") {
            // DOCTYPE, vielleicht mit eigenem Teil in [ ].
            let gt = bis(i, ">")?;
            let klammer = t[i..gt].find('[');
            i = if klammer.is_some() { bis(i, "]>")? + 2 } else { gt + 1 };
            continue;
        }
        if t[i..].starts_with("</") {
            let e = bis(i, ">")?;
            let name = t[i + 2..e].trim();
            let k = stapel.pop().ok_or_else(|| format!("XML Zeile {}: '</{}>' ohne Anfang", zeile(t, i), name))?;
            if k.name != name {
                return Err(format!("XML Zeile {}: '</{}>' schliesst '<{}>'", zeile(t, i), name, k.name));
            }
            match stapel.last_mut() {
                Some(v) => v.kinder.push(k),
                None => wurzel = Some(k),
            }
            i = e + 1;
            continue;
        }
        // Ein Anfang: Name, Attribute, vielleicht gleich zu.
        let mut j = i + 1;
        while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' && b[j] != b'/' { j += 1; }
        let mut k = Knoten { name: t[i + 1..j].to_string(), ..Default::default() };
        if k.name.is_empty() { return Err(format!("XML Zeile {}: '<' ohne Namen", zeile(t, i))); }
        let zu;
        loop {
            while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
            if j >= b.len() { return Err(format!("XML Zeile {}: '<{}' endet nicht", zeile(t, i), k.name)); }
            if b[j] == b'>' { zu = false; j += 1; break; }
            if t[j..].starts_with("/>") { zu = true; j += 2; break; }
            let a = j;
            while j < b.len() && b[j] != b'=' && !b[j].is_ascii_whitespace() { j += 1; }
            let name = t[a..j].to_string();
            while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
            if j >= b.len() || b[j] != b'=' { return Err(format!("XML Zeile {}: Attribut '{}' ohne Wert", zeile(t, i), name)); }
            j += 1;
            while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
            let q = *b.get(j).ok_or_else(|| format!("XML Zeile {}: Attribut '{}' ohne Wert", zeile(t, i), name))?;
            if q != b'"' && q != b'\'' { return Err(format!("XML Zeile {}: Wert von '{}' ohne Anfuehrungszeichen", zeile(t, i), name)); }
            let e = t[j + 1..].find(q as char).map(|x| j + 1 + x)
                .ok_or_else(|| format!("XML Zeile {}: Wert von '{}' endet nicht", zeile(t, i), name))?;
            k.attr.push((name, entitaeten(&t[j + 1..e])?));
            j = e + 1;
        }
        i = j;
        if zu {
            match stapel.last_mut() {
                Some(v) => v.kinder.push(k),
                None => wurzel = Some(k),
            }
        } else {
            stapel.push(k);
        }
    }
    if let Some(k) = stapel.last() {
        return Err(format!("XML: '<{}>' wird nicht geschlossen", k.name));
    }
    wurzel.ok_or_else(|| "XML: kein Element".to_string())
}

// ---------------------------------------------------------------- lesen

/// Sieht der Text nach MusicXML aus (statt nach Notentext)?
pub fn ist_musicxml(text: &str) -> bool {
    let anfang: String = text.chars().take(4000).collect();
    let a = anfang.trim_start_matches('\u{feff}').trim_start();
    a.starts_with('<') && (anfang.contains("<score-partwise") || anfang.contains("<score-timewise"))
}

fn zahl_lesen(k: &Knoten, n: &str, takt: &str) -> Ergebnis<f64> {
    let t = k.text_von(n).ok_or_else(|| format!("MusicXML Takt {}: <{}> fehlt in <{}>", takt, n, k.name))?;
    t.parse::<f64>().map_err(|_| format!("MusicXML Takt {}: <{}> ist keine Zahl ('{}')", takt, n, t))
}

/// Die Teile eines Stücks: wie viele `<part>` es hat, mit Namen.
pub fn stimmen(text: &str) -> Ergebnis<Vec<String>> {
    Ok(namen_der_teile(&wurzel(text)?).into_iter().map(|n| n.name).collect())
}

/// Kennung eines Schlaginstruments -> seine Nummer in General MIDI.
type Trommeln = std::collections::HashMap<String, u8>;

fn trommeln_lesen(w: &Knoten) -> Trommeln {
    let mut aus = Trommeln::new();
    let Some(liste) = w.kind("part-list") else { return aus };
    for m in liste.alle("score-part").flat_map(|p| p.alle("midi-instrument")) {
        let nr = m.text_von("midi-unpitched").and_then(|n| n.parse::<u8>().ok()).filter(|n| (2..=128).contains(n));
        if let (Some(id), Some(n)) = (m.attr("id"), nr) { aus.insert(id.to_string(), n - 1); }
    }
    aus
}

/// Wie jeder `<part>` heißt; ohne Namen seine Kennung.
fn namen_der_teile(w: &Knoten) -> Vec<Name> {
    let liste: Vec<&Knoten> = w.kind("part-list").map(|l| l.alle("score-part").collect()).unwrap_or_default();
    w.alle("part").map(|p| {
        let id = p.attr("id").unwrap_or("");
        let eintrag = liste.iter().find(|k| k.attr("id") == Some(id));
        let text = |was: &str| eintrag.and_then(|k| k.text_von(was)).unwrap_or("").trim().to_string();
        let name = Some(text("part-name")).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string());
        Name { name, kurz: text("part-abbreviation") }
    }).collect()
}

/// Die eckigen und geschweiften Klammern der Teileliste: je Klammer die
/// Teile, ineinander nur die äußere.
fn verbunde_lesen(w: &Knoten) -> Vec<std::ops::Range<usize>> {
    let mut aus: Vec<std::ops::Range<usize>> = Vec::new();
    let mut offen: Vec<(&str, usize)> = Vec::new();
    let mut i = 0;
    for k in w.kind("part-list").map(|l| l.kinder.as_slice()).unwrap_or(&[]) {
        let nr = k.attr("number").unwrap_or("1");
        match (k.name.as_str(), k.attr("type")) {
            ("score-part", _) => i += 1,
            ("part-group", Some("start")) if matches!(k.text_von("group-symbol"), Some("bracket" | "square" | "brace")) => offen.push((nr, i)),
            ("part-group", Some("stop")) => if let Some(j) = offen.iter().rposition(|o| o.0 == nr) {
                let von = offen.remove(j).1;
                if i > von + 1 { aus.push(von..i); }
            },
            _ => {}
        }
    }
    aus.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    let mut bis = 0;
    aus.retain(|r| { let gut = r.start >= bis; if gut { bis = r.end; } gut });
    aus
}

/// Text für XML: `&`, `<`, `>` und `"` maskiert.
pub fn xml_text(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Papier, Rand und Linienabstand: `<defaults>` zählt in Zehnteln eines
/// Linienabstands. Was nicht aufgeht, bleibt, wie es ist.
fn blatt_lesen(st: &mut Stueck, w: &Knoten) {
    let Some(d) = w.kind("defaults") else { return };
    let zahl = |k: &Knoten, n: &str| k.text_von(n).and_then(|t| t.parse::<f64>().ok()).filter(|z| *z > 0.0);
    let Some(s) = d.kind("scaling") else { return };
    let (Some(mm), Some(zehntel)) = (zahl(s, "millimeters"), zahl(s, "tenths")) else { return };
    let mm = mm / zehntel;
    let _ = st.blatt.setzen("space", &format!("{:.2}", mm * 10.0));
    let Some(p) = d.kind("page-layout") else { return };
    if let (Some(b), Some(h)) = (zahl(p, "page-width"), zahl(p, "page-height")) {
        let _ = st.blatt.papier_setzen(b * mm, h * mm);
    }
    if let Some(r) = p.kind("page-margins").and_then(|m| zahl(m, "left-margin")) {
        let _ = st.blatt.setzen("margin", &format!("{:.1}", r * mm));
    }
}

/// Titel (`<work-title>`, sonst `<movement-title>`), Untertitel (ein
/// `<credit>` der Art `subtitle`), Komponist und Dichter (`<creator>`).
fn angaben_lesen(st: &mut Stueck, w: &Knoten) {
    let titel = w.kind("work").and_then(|k| k.text_von("work-title")).filter(|t| !t.is_empty())
        .or_else(|| w.text_von("movement-title"));
    if let Some(t) = titel { st.angaben[0] = t.to_string(); }
    for c in w.alle("credit") {
        if c.text_von("credit-type") == Some("subtitle") {
            if let Some(t) = c.text_von("credit-words") { st.angaben[1] = t.to_string(); }
        }
    }
    if let Some(id) = w.kind("identification") {
        for c in id.alle("creator") {
            let i = match c.attr("type") { Some("composer") => 2, Some("lyricist") | Some("poet") => 3, _ => continue };
            if st.angaben[i].is_empty() { st.angaben[i] = c.text.trim().to_string(); }
        }
        if let Some(m) = id.kind("miscellaneous") {
            let z: Vec<&str> = m.alle("miscellaneous-field").filter(|f| f.attr("name") == Some("text")).map(|f| f.text.trim()).collect();
            st.angaben[5] = z.join("\n");
            // (wie lange eine Fermate hält, kennt MusicXML nicht)
            if let Some(f) = m.alle("miscellaneous-field").find(|f| f.attr("name") == Some("fermata")).and_then(|f| f.text.trim().parse::<f64>().ok()) {
                if (1.0..=4.0).contains(&f) { st.fermate = (f * 10.0).round() / 10.0; }
            }
        }
        if let Some(t) = id.text_von("rights") { st.angaben[4] = t.split_whitespace().collect::<Vec<_>>().join(" "); }
    }
}

/// Ein Stück aus MusicXML: der Teil `teil` (ab 0).
pub fn lesen(text: &str, teil: usize) -> Ergebnis<Stueck> {
    let w = wurzel(text)?;
    Ok(teil_lesen(&w, teil, &[])?.0)
}

/// So heißt ein Teil ohne Namen in der Datei.
const OHNE_NAMEN: &str = "Musik";

/// Alle Teile untereinander. Transponierende Instrumente (Klarinette in B)
/// stehen danach klingend da, damit die Tonart für alle gilt; ein einziger
/// Teil bleibt, wie er geschrieben ist.
pub fn alle_lesen(text: &str) -> Ergebnis<Stueck> {
    let w = wurzel(text)?;
    let n = w.alle("part").count();
    // Ein Takt ist nur kurz, wenn er es in jedem Teil ist.
    let mut laengen: Vec<i64> = Vec::new();
    for i in 0..n.max(1) {
        for (m, l) in teil_lesen(&w, i, &[])?.1.into_iter().enumerate() {
            if m < laengen.len() { laengen[m] = laengen[m].max(l); } else { laengen.push(l); }
        }
    }
    let namen = namen_der_teile(&w);
    let mut aus: Option<Stueck> = None;
    for i in 0..n {
        let mut st = teil_lesen(&w, i, &laengen)?.0;
        if n > 1 { st.umschreiben(false).map_err(|e| format!("MusicXML '{}': {}", namen[i].name, e))?; }
        let name = namen[i].clone();
        match &mut aus {
            None => { if n > 1 || name.name != OHNE_NAMEN { st.namen.insert(0, name); } aus = Some(st); }
            Some(a) => {
                // (gezählt wird im ersten Teil)
                if a.takte_bis(a.laenge().max(st.laenge())).iter().zip(st.takte_bis(st.laenge())).any(|(x, y)| x.laenge != y.laenge) {
                    return Err(format!("MusicXML '{}': andere Taktarten als im ersten Teil -- kann das Modul nur einzeln", name.name));
                }
                a.darunter(st, name).map_err(|e| format!("MusicXML '{}': {}", namen[i].name, e))?;
            }
        }
    }
    let mut aus = aus.ok_or("MusicXML ohne <part>")?;
    let anfaenge: Vec<usize> = aus.instrumente().iter().map(|i| i.systeme.start).collect();
    for r in verbunde_lesen(&w) {
        if let Some(&s) = anfaenge.get(r.start) { aus.verbund.insert(s, r.len()); }
    }
    aus.enden_kuerzen();
    Ok(aus)
}

fn wurzel(text: &str) -> Ergebnis<Knoten> {
    let mut w = parsen(text)?;
    match w.name.as_str() {
        "score-partwise" => {}
        "score-timewise" => teile_zuerst(&mut w),
        n => return Err(format!("kein MusicXML (das Wurzelelement heisst <{}>)", n)),
    }
    Ok(w)
}

/// Aus Takten mit Teilen darin Teile mit Takten darin.
fn teile_zuerst(w: &mut Knoten) {
    let (takte, mut rest): (Vec<Knoten>, Vec<Knoten>) = std::mem::take(&mut w.kinder).into_iter().partition(|k| k.name == "measure");
    let mut teile: Vec<Knoten> = Vec::new();
    for takt in takte {
        for teil in takt.kinder.into_iter().filter(|k| k.name == "part") {
            let i = teile.iter().position(|t| t.attr("id") == teil.attr("id")).unwrap_or_else(|| {
                teile.push(Knoten { name: "part".into(), attr: teil.attr.clone(), kinder: vec![], text: String::new() });
                teile.len() - 1
            });
            teile[i].kinder.push(Knoten { name: "measure".into(), attr: takt.attr.clone(), kinder: teil.kinder, text: String::new() });
        }
    }
    rest.append(&mut teile);
    w.kinder = rest;
}

/// Ein Teil und wie viel in jedem seiner Takte steht. `laengen`: so lang
/// sind die Takte in den anderen Teilen.
fn teil_lesen(w: &Knoten, teil: usize, laengen: &[i64]) -> Ergebnis<(Stueck, Vec<i64>)> {
    let mut gelesen = Vec::new();
    let teile: Vec<&Knoten> = w.alle("part").collect();
    if teile.is_empty() { return Err("MusicXML ohne <part>".into()); }
    let part = teile.get(teil).ok_or_else(|| format!("MusicXML hat {} Teile (part), keinen mit der Nummer {}", teile.len(), teil))?;
    let mut st = Stueck::neu();
    angaben_lesen(&mut st, w);
    blatt_lesen(&mut st, w);
    let trommeln = trommeln_lesen(w);
    let eintrag = w.kind("part-list").and_then(|l| l.alle("score-part").find(|p| p.attr("id") == part.attr("id")));
    if let Some(n) = eintrag.and_then(|p| p.alle("midi-instrument").find(|m| m.kind("midi-unpitched").is_none()))
        .and_then(|m| m.text_von("midi-program")).and_then(|n| n.parse::<u8>().ok()).filter(|n| (2..=128).contains(n)) { st.programme.insert(0, n); }
    // Lautstärke in Prozent, der Platz in Grad (-90 links, 90 rechts; dahinter zählt wie daneben)
    let misch = |name: &str| eintrag.and_then(|p| p.alle("midi-instrument").find_map(|m| m.text_von(name)).and_then(|n| n.trim().parse::<f64>().ok())).filter(|n| n.is_finite());
    if let Some(l) = misch("volume").map(|l| l.round().clamp(0.0, 100.0) as u8).filter(|&l| l != 100) { st.lautstaerken.insert(0, l); }
    if let Some(p) = misch("pan").map(|g| (g.clamp(-90.0, 90.0) * 10.0 / 9.0).round() as i8).filter(|&p| p != 0) { st.panorama.insert(0, p); }
    let mut schwung = Vec::new();
    part.suche("swing", &mut schwung);
    st.swing = schwung.first().is_some_and(|s| s.kind("straight").is_none());
    let mut teilung = 1.0f64;
    let alle_stimmen = MAX_STIMMEN * MAX_SYSTEME;
    // Je System die Namen der Stimmen in der Reihenfolge ihres Auftretens.
    let mut namen: Vec<Vec<String>> = vec![Vec::new(); MAX_SYSTEME];
    // Je Stimme die offene Triole: ist, soll, Gruppe, geschriebene Summe,
    // geschriebener Wert der ersten Note, mit <tuplet type="start"> begonnen.
    let mut offen: Vec<Option<Offen>> = vec![None; alle_stimmen];
    // Je Stimme die Nummer des offenen Legatobogens.
    // Je Stimme die offenen Legatobögen (ihre Nummern, der innerste zuletzt).
    let mut legato: Vec<Vec<String>> = vec![Vec::new(); alle_stimmen];
    // Je Stimme und Strophe: ein Melisma ist offen (<extend> an der Silbe).
    let mut melisma = vec![[false; MAX_STROPHEN as usize]; alle_stimmen];
    // Je Stimme die Vorschlagsnoten, die auf ihre Note warten.
    let mut gnaden: Vec<Vec<Vorschlag>> = vec![Vec::new(); alle_stimmen];
    // Je Note (Stimme, Stelle in ihr), wie ihr Hals steht und ob ein Balken
    // sie mit der davor verbindet.
    let mut haende: Vec<(usize, usize, Option<bool>, bool)> = Vec::new();
    let mut striche: Vec<(usize, String, u8)> = Vec::new();
    // Takte, die den davor wiederholen (System, Beginn), und wo das gerade gilt.
    let mut sim: Vec<(usize, i64)> = Vec::new();
    let mut sim_an = [false; MAX_SYSTEME];
    let mut takt_anfang = 0i64;
    let takte: Vec<&Knoten> = part.alle("measure").collect();
    for (mi, m) in takte.iter().enumerate() {
        let nr = m.attr("number").map(str::to_string).unwrap_or_else(|| (mi + 1).to_string());
        let nr = nr.as_str();
        let mut im_takt = vec![0i64; alle_stimmen];
        // Ein <note> mit <chord/> gehört zur Note davor -- aber nur, wenn
        // die gelesen wurde (nicht übergangen als Stichnote).
        let mut letzte: Option<usize> = None;
        let mut ende_marken: Vec<&Knoten> = Vec::new();
        // Segno, Coda (am Anfang des Takts), Zur Coda, Fine, D.C./D.S. (am Ende).
        let (mut am_anfang, mut am_ende): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
        // Wo im Takt das Lesen steht (<backup> geht zurück, <forward> vor).
        let mut cursor = 0i64;
        // Ziffern des Generalbasses (Beginn, Ziffern): ihr System sagt die Note danach.
        let mut ziffern: Vec<(i64, Vec<crate::generalbass::Figur>)> = Vec::new();
        let mut ziffern_ab = 0i64;
        let roh = |el: &Knoten, teilung: f64| -> Ergebnis<i64> {
            Ok((zahl_lesen(el, "duration", nr)? * PPQ as f64 / teilung).round() as i64)
        };
        for el in &m.kinder {
            if el.name == "note" {
                if let Some(s) = system_von(el) {
                    for (p, f) in ziffern.drain(..) { if !f.is_empty() { st.anweisung(s, p).figuren = Some(f); } }
                }
                ziffern_ab = 0;
            }
            match el.name.as_str() {
                "figured-bass" => {
                    ziffern.push((takt_anfang + cursor + ziffern_ab, crate::generalbass::aus_xml(el)));
                    if el.kind("duration").is_some() { ziffern_ab += roh(el, teilung)?; }
                }
                "attributes" => {
                    attribute(&mut st, el, nr, &mut teilung, takt_anfang, takt_anfang + cursor)?;
                    for m in el.alle("measure-style") {
                        let Some(w) = m.kind("measure-repeat") else { continue };
                        // (mehrere Takte auf einmal bleiben Noten)
                        let an = w.attr("type") == Some("start") && matches!(w.text.trim(), "" | "1");
                        let nur = m.attr("number").and_then(|n| n.parse::<usize>().ok());
                        for (s, x) in sim_an.iter_mut().enumerate() { if nur.is_none_or(|n| n == s + 1) { *x = an; } }
                    }
                }
                "backup" => cursor = (cursor - roh(el, teilung)?).max(0),
                "print" => {
                    if let Some(n) = el.text_von("measure-numbering") { st.taktzahlen = n != "none"; }
                    if takt_anfang == 0 { continue; }
                    let ja = |a: &str| el.attr(a) == Some("yes");
                    let u = if ja("new-page") { 2 } else if ja("new-system") { 1 } else { 0 };
                    if u > 0 { st.grenzen.entry(takt_anfang).or_default().umbruch = u; }
                }
                "direction" => {
                    richtung(&mut st, el, nr, takt_anfang + cursor + versatz(el, teilung))?;
                    if let Some(s) = system_von(el) { text_lesen(&mut st, el, s, takt_anfang, takt_anfang + cursor + versatz(el, teilung)); }
                    if let Some(s) = system_von(el) { striche_lesen(&mut st, el, s, takt_anfang + cursor + versatz(el, teilung), &mut striche); }
                    if let Some(s) = system_von(el) { spanner_lesen(&mut st, el, s, takt_anfang + cursor + versatz(el, teilung)); }
                    marken_aus(el, &mut am_anfang, &mut am_ende);
                }
                "harmony" => {
                    if let (Some(t), Some(s)) = (harmonie_lesen(el), system_von(el)) {
                        if let Some(b) = griffbild_lesen(el) {
                            st.griffbilder = true;
                            if griffbild::suchen(&t, st.stimmung(s)).as_ref() != Some(&b) { st.griffe_hand.insert(t.clone(), b); }
                        }
                        st.anweisung(s, takt_anfang + cursor + versatz(el, teilung)).akkord = Some(t);
                    }
                }
                "sound" => {
                    tempo_aus(&mut st, el, nr, takt_anfang + cursor + versatz(el, teilung))?;
                    marken_aus(el, &mut am_anfang, &mut am_ende);
                }
                "barline" => {
                    if el.attr("location") == Some("left") {
                        taktstrich_lesen(&mut st, el, takt_anfang, true);
                    } else {
                        ende_marken.push(el);
                    }
                }
                "forward" => {
                    cursor += roh(el, teilung)?;
                    let Some((v, _)) = stimme_aus(&mut st, &mut namen, el, cursor - roh(el, teilung)?, &im_takt) else { continue };
                    let d = ticks(zahl_lesen(el, "duration", nr)?, teilung, nr, None, None)?;
                    aufholen(&mut st, v, takt_anfang + im_takt[v]);
                    st.stimme = v;
                    st.unsichtbar_hinzu(d);
                    im_takt[v] += d;
                }
                "note" => {
                    let akkord = el.kind("chord").is_some();
                    if let (Some(g), None) = (el.kind("grace"), el.kind("cue")) {
                        // Eine Vorschlagsnote: wartet auf die nächste Note der Stimme.
                        if !akkord { letzte = None; }
                        let Some((v, _)) = stimme_aus(&mut st, &mut namen, el, cursor, &im_takt) else { continue };
                        let Some(k) = kopf_lesen(el, nr, &trommeln)? else { continue };
                        let k = Kopf { ton: k.ton, bogen: false };
                        match gnaden[v].last_mut() {
                            Some(letzter) if akkord => {
                                letzter.koepfe.push(k);
                                letzter.koepfe.sort_by_key(|k| (k.ton.diatonisch(), k.ton.zeichen()));
                                letzter.koepfe.dedup_by_key(|k| k.ton.klang());
                            }
                            _ => gnaden[v].push(Vorschlag { koepfe: vec![k], wert: typ_wert(el), schraeg: g.attr("slash") == Some("yes"), nach: g.attr("steal-time-previous").is_some() }),
                        }
                        continue;
                    }
                    // (bei <chord/> stehen das Lesen und die Stimme schon hinter der Note davor)
                    let v = if el.kind("grace").is_some() { None } else { stimme_aus(&mut st, &mut namen, el, cursor, &im_takt) };
                    let Some((v, kreuz)) = v else {
                        if !akkord { letzte = None; }
                        // eine Note ohne Stimme braucht Zeit, eine Gnadennote nicht
                        if !akkord && el.kind("grace").is_none() { cursor += roh(el, teilung).unwrap_or(0); }
                        continue;
                    };
                    if akkord {
                        if letzte != Some(v) { continue; }
                        let k = kopf_lesen(el, nr, &trommeln)?.ok_or_else(|| format!("MusicXML Takt {}: eine Pause im Akkord", nr))?;
                        st.stimme = v;
                        if !st.zum_letzten(k) {
                            return Err(format!("MusicXML Takt {}: <chord/> ohne Note davor", nr));
                        }
                        notationen_lesen(&mut st, el, v, &mut legato, &trommeln);
                        continue;
                    }
                    let verhaeltnis = el.kind("time-modification").map(|tm| -> Ergebnis<(i64, i64)> {
                        let ist = zahl_lesen(tm, "actual-notes", nr)? as i64;
                        let soll = zahl_lesen(tm, "normal-notes", nr)? as i64;
                        if ist < 1 || soll < 1 { return Err(format!("MusicXML Takt {}: <time-modification> {}:{}", nr, ist, soll)); }
                        Ok((ist, soll))
                    }).transpose()?.filter(|(a, b)| a != b);
                    let d = ticks(zahl_lesen(el, "duration", nr)?, teilung, nr, verhaeltnis, el.kind("type").map(|_| typ_wert(el)))?;
                    aufholen(&mut st, v, takt_anfang + im_takt[v]);
                    st.stimme = v;
                    nachschlaege_ablegen(&mut st, v, &mut gnaden[v], el.kind("rest").is_some());
                    match kopf_lesen(el, nr, &trommeln)? {
                        Some(k) => {
                            st.hinzu(vec![k], d);
                            let g = std::mem::take(&mut gnaden[v]);
                            if let Some(e) = st.stimmen[v].last_mut() { e.vorschlaege = g; }
                            let hals = match el.text_von("stem") { Some("up") => Some(true), Some("down") => Some(false), _ => None };
                            let balken = el.alle("beam").find(|b| b.attr("number").unwrap_or("1") == "1").is_some_and(|b| b.text.trim() != "begin");
                            haende.push((v, st.stimmen[v].len() - 1, hals, balken));
                            lyric_lesen(&mut st, el, v, &mut melisma[v]);
                        }
                        None => { st.hinzu(vec![], d); melisma[v] = [false; MAX_STROPHEN as usize]; }
                    }
                    if let Some(e) = st.stimmen[v].last_mut() { e.kreuz = kreuz; }
                    notationen_lesen(&mut st, el, v, &mut legato, &trommeln);
                    // Triolen: eine Gruppe beginnt mit <tuplet type="start">
                    // oder mit der ersten Note eines anderen Verhältnisses;
                    // sie endet mit <tuplet type="stop"> oder, ohne Marken,
                    // wenn `ist` Noten des ersten Werts beisammen sind.
                    let mut tuplets = Vec::new();
                    el.suche("tuplet", &mut tuplets);
                    let mut starts: Vec<&&Knoten> = tuplets.iter().filter(|t| t.attr("type") == Some("start")).collect();
                    starts.sort_by_key(|t| t.attr("number").unwrap_or("1"));
                    let stops = tuplets.iter().filter(|t| t.attr("type") == Some("stop")).count();
                    match verhaeltnis {
                        Some((ist, soll)) => {
                            let geschrieben = d * ist / soll;
                            let neu = |st: &mut Stueck, (a, b): (i64, i64)| Offen {
                                t: Tuole::neu(a, b, st.neue_gruppe()), innen: None, summe: 0, erster: geschrieben, markiert: !starts.is_empty() };
                            // Ineinander: zwei Anfänge an einer Note, oder einer
                            // mit anderem Verhältnis in einer offenen Gruppe.
                            let aussen = if starts.len() > 1 { tuplet_zahlen(starts[0]).filter(|a| *a != (ist, soll)) } else { None };
                            if let Some(a) = aussen { offen[v] = Some(neu(&mut st, a)); }
                            let o = match offen[v].take() {
                                Some(o) if o.markiert && o.innen.is_none() && (o.t.ist, o.t.soll) != (ist, soll) && !starts.is_empty() && ist * soll > 0 => {
                                    let (a, b) = kuerzen(ist * o.t.soll, soll * o.t.ist);
                                    let i = tuplet_zahlen(starts[starts.len() - 1]).filter(|i| i.0 * b == i.1 * a).unwrap_or((a, b));
                                    Offen { innen: Some(Tuole::neu(i.0, i.1, st.neue_gruppe()).in_(o.t)), ..o }
                                }
                                Some(o) if starts.is_empty() && o.innen.is_some_and(|i| i.ist * soll == i.soll * ist) => o,
                                Some(o) if starts.is_empty() && (o.t.ist, o.t.soll) == (ist, soll) => Offen { innen: None, ..o },
                                _ => neu(&mut st, (ist, soll)),
                            };
                            let summe = o.summe + geschrieben;
                            let tremolo = if (ist, soll) == (2, 1) { tremolo_paar(el) } else { 0 };
                            if let Some(e) = st.stimmen[v].last_mut() { e.tuole = Some(Tuole { tremolo, ..o.innen.unwrap_or(o.t) }); }
                            let voll = tuplets.is_empty() && !o.markiert && summe >= ist * o.erster;
                            let zu = stops > o.innen.is_some() as usize || voll;
                            offen[v] = if zu { None } else { Some(Offen { innen: o.innen.filter(|_| stops == 0), summe, ..o }) };
                        }
                        None => offen[v] = None,
                    }
                    im_takt[v] += d;
                    cursor += d;
                    letzte = Some(v);
                }
                _ => {}
            }
        }
        // Ein Takt, der in jeder Stimme kürzer ist (Auftakt, vor einer
        // Wiederholung geteilt), ist ein kurzer Takt -- der letzte bleibt es so.
        // Länger darf er auch sein (eine Kadenz).
        let laengste = im_takt.iter().copied().max().unwrap_or(0).max(cursor);
        gelesen.push(laengste);
        let laengste = laengste.max(laengen.get(mi).copied().unwrap_or(0));
        let (z, n) = st.taktart_an(takt_anfang);
        if laengste > 0 && st.eigene_laenge(takt_anfang, laengste) && (mi + 1 < takte.len() || laengste > GANZE * z / n) && st.kurz_moeglich(laengste) {
            st.grenzen.entry(takt_anfang).or_default().kurz = Some(laengste);
        }
        let soll = st.takt_an(takt_anfang).laenge;
        for v in 0..alle_stimmen {
            nachschlaege_ablegen(&mut st, v, &mut gnaden[v], true);
            let sys = v / MAX_STIMMEN;
            let benutzt = namen[sys].len() > v % MAX_STIMMEN || (v % MAX_STIMMEN == 0 && sys < st.systeme());
            if !benutzt { continue; }
            if im_takt[v] > soll {
                return Err(format!("MusicXML Takt {}: {} Viertel in einem Takt von {} (Stimme {})",
                    nr, crate::modell::viertel(im_takt[v]), crate::modell::viertel(soll), v % MAX_STIMMEN + 1));
            }
            // Eine Gruppe mit Anfangsmarke, die nicht endet, läuft über den
            // Taktstrich; eine ohne Marken ist hier einfach unvollständig.
            offen[v] = offen[v].take().filter(|o| o.markiert);
            // Eine Stimme mit Lücke wird aufgefüllt
            // -- nur der letzte darf kurz bleiben; die erste Stimme eines
            // Systems bekommt auch für einen leeren Takt eine Pause, die
            // anderen nicht.
            let letzter = mi + 1 == takte.len();
            if im_takt[v] < soll && (im_takt[v] > 0 && !letzter || v % MAX_STIMMEN == 0 && im_takt[v] == 0) {
                aufholen(&mut st, v, takt_anfang + im_takt[v]);
                st.stimme = v;
                st.hinzu(vec![], soll - im_takt[v]);
            }
        }
        for w in am_anfang { marke_setzen(&mut st, takt_anfang, w); }
        sim.extend((0..MAX_SYSTEME).filter(|&s| sim_an[s]).map(|s| (s, takt_anfang)));
        takt_anfang += soll;
        for el in ende_marken { taktstrich_lesen(&mut st, el, takt_anfang, false); }
        for w in am_ende { marke_setzen(&mut st, takt_anfang, w); }
    }
    st.stimme = 0;
    let haende: Vec<_> = haende.into_iter().map(|(v, k, hals, balken)| (st.erste_nr(v) + k, hals, balken)).collect();
    satz::von_hand(&mut st, &haende);
    for (s, ab) in sim {
        for v in s * MAX_STIMMEN..(s + 1) * MAX_STIMMEN { st.wie_davor_falten(v, ab); }
    }
    st.enden_kuerzen();
    st.tab_falten();
    // (der letzte Strich ist von sich aus ein Schlussstrich)
    let ende = st.laenge();
    if let Some(g) = st.grenzen.get_mut(&ende).filter(|g| g.strich == Strich::Schluss) {
        g.strich = Strich::Einfach;
        if *g == Default::default() { st.grenzen.remove(&ende); }
    }
    Ok((st, gelesen))
}

/// Text (`<words>`) und Übungszeichen (`<rehearsal>`) aus einem `<direction>`;
/// die Wörter zu einem Sprung (D.C. al Fine) stehen schon im Satz.
fn text_lesen(st: &mut Stueck, el: &Knoten, s: usize, takt: i64, pos: i64) {
    let sprung = el.alle("sound").any(|s| ["tocoda", "coda", "segno", "fine", "dacapo", "dalsegno"].iter().any(|a| s.attr(a).is_some()));
    let mut worte = Vec::new();
    for k in el.alle("direction-type").flat_map(|t| t.kinder.iter()) {
        let t = k.text.trim();
        match k.name.as_str() {
            "rehearsal" if !t.is_empty() => st.grenzen.entry(takt).or_default().probe = Some(t.to_string()),
            "words" if !t.is_empty() && !sprung => worte.push(t),
            _ => {}
        }
    }
    if worte.is_empty() { return; }
    let t = worte.join(" ");
    let a = st.anweisung(s, pos);
    let ziel = if el.attr("placement") == Some("below") { &mut a.unter } else { &mut a.ueber };
    *ziel = Some(match ziel.take().filter(|v| v != STRICHE) { Some(v) => format!("{} {}", v, t), None => t });
}

/// Gestrichelte Linien (`<dashes>`) hinter dem Text an der Stelle `pos`:
/// `cresc.` und `dim.` sind Gabeln, alles andere bleibt Text. `offen`: System,
/// Nummer, und was sie beendet (0: über, 1: unter dem System, 2: eine Gabel).
fn striche_lesen(st: &mut Stueck, el: &Knoten, s: usize, pos: i64, offen: &mut Vec<(usize, String, u8)>) {
    for k in el.alle("direction-type").flat_map(|t| t.alle("dashes")) {
        let nr = k.attr("number").unwrap_or("1").to_string();
        if k.attr("type") == Some("stop") {
            let Some(i) = offen.iter().position(|o| (o.0, &o.1) == (s, &nr)) else { continue };
            let art = offen.remove(i).2;
            if art == 2 { st.gabel_setzen(s, pos, Gabel::Ende); continue; }
            let a = st.anweisung(s, pos);
            (if art == 0 { &mut a.ueber } else { &mut a.unter }).get_or_insert(STRICHE.into());
        } else if k.attr("type") == Some("start") {
            let a = st.anweisung(s, pos);
            let unten = a.ueber.is_none() || (a.unter.is_some() && el.attr("placement") == Some("below"));
            let ziel = if unten { &mut a.unter } else { &mut a.ueber };
            let Some(t) = ziel.take() else { continue };
            let w = t.trim_end_matches('.').to_lowercase();
            let gabel = match w.as_str() {
                "cresc" | "crescendo" => Some(Gabel::CrescWort),
                "dim" | "diminuendo" | "decresc" | "decrescendo" => Some(Gabel::DimWort),
                _ => None,
            };
            if let Some(g) = gabel {
                st.gabel_setzen(s, pos, g);
            } else {
                *ziel = Some(format!("{} {}", t, STRICHE));
            }
            offen.push((s, nr, if gabel.is_some() { 2 } else { unten as u8 }));
        }
    }
}

/// Gabeln, Oktavierung und Pedal aus einem `<direction>` an der Stelle `pos`.
fn spanner_lesen(st: &mut Stueck, el: &Knoten, s: usize, pos: i64) {
    for k in el.alle("direction-type").flat_map(|t| t.kinder.iter()) {
        let art = k.attr("type").unwrap_or("");
        match (k.name.as_str(), art) {
            ("wedge", "crescendo") => st.gabel_setzen(s, pos, Gabel::Cresc),
            ("wedge", "diminuendo") => st.gabel_setzen(s, pos, Gabel::Dim),
            ("wedge", "stop") => st.gabel_setzen(s, pos, Gabel::Ende),
            // "down": die Noten stehen tiefer, als sie klingen
            ("octave-shift", "down" | "up") => {
                let n = if k.attr("size") == Some("15") { 2 } else { 1 };
                st.oktave_setzen(s, pos, if art == "down" { n } else { -n });
            }
            ("octave-shift", "stop") => st.oktave_setzen(s, pos, 0),
            ("pedal", "start" | "change") => st.pedal_setzen(s, pos, true),
            ("pedal", "stop") => st.pedal_setzen(s, pos, false),
            _ => {}
        }
    }
}

/// Die Stimme eines `<note>`/`<forward>`: das System aus `<staff>`, die
/// Stimme darin nach ihrem Namen (in der Reihenfolge des Auftretens);
/// mehr als vier Systeme oder Stimmen: keine. Eine Stimme gleichen Namens
/// in einem anderen System, die gerade bis `cursor` reicht (und die eigene
/// nicht), schreibt hier ins andere System (`Some(System)` -- ein Balken
/// über zwei Systeme).
fn stimme_aus(st: &mut Stueck, namen: &mut [Vec<String>], el: &Knoten, cursor: i64, im_takt: &[i64]) -> Option<(usize, Option<usize>)> {
    let sys = el.text_von("staff").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
    if !(1..=MAX_SYSTEME).contains(&sys) { return None; }
    let name = el.text_von("voice").unwrap_or("1");
    let reicht = |s: usize, i: usize| im_takt[s * MAX_STIMMEN + i] == cursor;
    let heim = namen[sys - 1].iter().position(|x| x == name);
    if !heim.is_some_and(|i| reicht(sys - 1, i)) {
        for s2 in (0..MAX_SYSTEME).filter(|&s2| s2 != sys - 1) {
            if let Some(i) = namen[s2].iter().position(|x| x == name) {
                if reicht(s2, i) {
                    while st.schluessel.len() < sys { st.schluessel.push(Schluessel::Violin); }
                    return Some((s2 * MAX_STIMMEN + i, Some(sys - 1)));
                }
            }
        }
    }
    let n = &mut namen[sys - 1];
    let i = match n.iter().position(|x| x == name) {
        Some(i) => i,
        None => {
            if n.len() >= MAX_STIMMEN { return None; }
            n.push(name.to_string());
            n.len() - 1
        }
    };
    while st.schluessel.len() < sys { st.schluessel.push(Schluessel::Violin); }
    Some(((sys - 1) * MAX_STIMMEN + i, None))
}

/// Eine Stimme, die bis `bis` noch nichts hat, mit unsichtbaren Pausen
/// auffüllen (sie setzt erst später ein).
fn aufholen(st: &mut Stueck, v: usize, bis: i64) {
    while st.stimmen.len() <= v { st.stimmen.push(Vec::new()); }
    let l = st.laenge_von(v);
    if l < bis {
        st.stimme = v;
        st.unsichtbar_hinzu(bis - l);
    }
}

/// Artikulation, Fermate und Legatobogen an das letzte Element der Stimme.
/// Die Silben einer Note (`<lyric>`, Strophe nach `number`, sonst nach der
/// Reihenfolge). Eine Note ohne Silbe in einem offenen Melisma (die Silbe
/// davor hatte `<extend>`) gehört dazu; eine Fortsetzung eines Haltebogens
/// nimmt keine Silbe.
fn lyric_lesen(st: &mut Stueck, el: &Knoten, v: usize, melisma: &mut [bool; MAX_STROPHEN as usize]) {
    let n = st.stimmen[v].len();
    let fortsetzung = n >= 2 && st.stimmen[v][n - 1].fortsetzung_von(Some(&st.stimmen[v][n - 2]));
    if fortsetzung { return; }
    let e = st.stimmen[v].last_mut().unwrap();
    let mut gesehen = [false; MAX_STROPHEN as usize];
    for (i, l) in el.alle("lyric").enumerate() {
        let nr = l.attr("number").and_then(|z| z.parse::<usize>().ok()).filter(|z| (1..=MAX_STROPHEN as usize).contains(z)).map(|z| z - 1).unwrap_or(i);
        if nr >= MAX_STROPHEN as usize || gesehen[nr] { continue; }
        gesehen[nr] = true;
        let text: Vec<&str> = l.alle("text").map(|t| t.text.trim()).filter(|t| !t.is_empty()).collect();
        let weiter = l.alle("extend").any(|x| x.attr("type") != Some("stop"));
        if text.is_empty() {
            if weiter || melisma[nr] { e.silben.push((nr as u8, Silbe { text: String::new(), trenn: false })); }
            continue;
        }
        let trenn = matches!(l.text_von("syllabic"), Some("begin") | Some("middle"));
        e.silben.push((nr as u8, Silbe { text: text.join(" "), trenn }));
        melisma[nr] = weiter && !trenn;
    }
    for nr in 0..MAX_STROPHEN as usize {
        if !gesehen[nr] && melisma[nr] { e.silben.push((nr as u8, Silbe { text: String::new(), trenn: false })); }
    }
    e.silben.sort_by_key(|s| s.0);
}

/// Artikulation und Verzierungen: Bit, Gruppe und Name in `<notations>`.
const ZEICHEN: [(u64, &str, &str); 14] = [(STACCATO, "articulations", "staccato"), (TENUTO, "articulations", "tenuto"), (AKZENT, "articulations", "accent"),
    (MARCATO, "articulations", "strong-accent"), (KEIL, "articulations", "staccatissimo"), (ATEM, "articulations", "breath-mark"),
    (ZAESUR, "articulations", "caesura"), (TRILLERT, "ornaments", "trill-mark"), (MORDENT, "ornaments", "mordent"), (PRALLER, "ornaments", "inverted-mordent"),
    (DOPPELSCHLAG, "ornaments", "turn"), (DOPPELSCHLAG_UM, "ornaments", "inverted-turn"), (ABSTRICH, "technical", "down-bow"), (AUFSTRICH, "technical", "up-bow")];

/// Die Striche eines Tremolos zwischen zwei Noten (0: keins).
fn tremolo_paar(el: &Knoten) -> u8 {
    let mut t = Vec::new();
    el.suche("tremolo", &mut t);
    t.iter().find(|t| matches!(t.attr("type"), Some("start" | "stop"))).and_then(|t| t.text.trim().parse::<u8>().ok()).map(|n| n.clamp(1, 3)).unwrap_or(0)
}

fn notationen_lesen(st: &mut Stueck, el: &Knoten, v: usize, legato: &mut [Vec<String>], trommeln: &Trommeln) {
    let Some(e) = st.stimmen[v].last_mut() else { return };
    if el.kind("cue").is_some() { e.artikel |= STICHNOTE; }
    if el.kind("pitch").is_some() {
        e.artikel |= match el.text_von("notehead") {
            Some("diamond") => FLAGEOLETT,
            Some("x" | "cross") => KREUZKOPF,
            Some("slash") => SCHRAEG,
            _ => 0,
        };
    }
    for n in el.alle("notations") {
        for k in ["articulations", "ornaments", "technical"].iter().flat_map(|a| n.alle(a)).flat_map(|a| &a.kinder) {
            e.artikel |= match k.name.as_str() {
                "tremolo" if k.attr("type").unwrap_or("single") == "single" =>
                    k.text.trim().parse::<usize>().ok().and_then(|n| TREMOLO.get(n.wrapping_sub(1))).copied().unwrap_or(0),
                "trill-mark" => TRILLER,
                "hammer-on" if k.attr("type") == Some("start") => AUFSCHLAG,
                "pull-off" if k.attr("type") == Some("start") => ABZUG,
                "bend" => match k.text_von("bend-alter").and_then(|a| a.parse::<f64>().ok()) {
                    Some(a) if a > 0.0 => ZIEHEN[(a.round() as usize).clamp(1, 4) - 1],
                    _ => 0,
                },
                name => ZEICHEN.iter().find(|z| z.2 == name).map(|z| z.0).unwrap_or(0),
            };
        }
        if n.alle("glissando").chain(n.alle("slide")).any(|g| g.attr("type") == Some("start")) { e.artikel |= GLISSANDO; }
        if n.alle("ornaments").flat_map(|o| o.alle("wavy-line")).any(|w| w.attr("type") == Some("start")) {
            // eine Schlange ohne tr, die an derselben Note endet, ist ein Vibrato
            let allein = n.alle("ornaments").flat_map(|o| o.alle("wavy-line")).any(|w| w.attr("type") == Some("stop")) && e.artikel & TRILLER == 0;
            e.artikel |= if allein { VIBRATO } else { TRILLERT };
        }
        if e.artikel & TRILLERZUG != 0 { e.artikel &= !TRILLER; }
        if n.kind("fermata").is_some() { e.artikel |= FERMATE; }
        if n.kind("arpeggiate").is_some() { e.artikel |= ARPEGGIO; }
        // der Finger steht am Ton: einreihen, wo sein Kopf im Akkord liegt
        let finger = n.alle("technical").find_map(|t| t.text_von("fingering")).and_then(|f| f.parse::<u8>().ok()).filter(|f| *f <= 5);
        if let (Some(f), Ok(Some(k))) = (finger, kopf_lesen(el, "", trommeln)) {
            let i = e.koepfe.iter().position(|q| q.ton.klang() == k.ton.klang()).unwrap_or(e.finger.len());
            e.finger.insert(i.min(e.finger.len()), f);
            e.finger.truncate(e.koepfe.len());
        }
        let saite = n.alle("technical").find_map(|t| t.text_von("string")).and_then(|s| s.parse::<u8>().ok()).filter(|s| (1..=10).contains(s));
        if let (Some(s), Ok(Some(k))) = (saite, kopf_lesen(el, "", trommeln)) {
            // (die Töne des Akkords kommen nach und nach: die Saite sitzt an ihrem)
            let i = e.koepfe.iter().position(|q| q.ton.klang() == k.ton.klang()).unwrap_or(0);
            while e.saiten.len() + 1 < e.koepfe.len() { e.saiten.push(0); }
            e.saiten.insert(i.min(e.saiten.len()), s);
            e.saiten.truncate(e.koepfe.len());
        }
        // Erst die Enden, dann die Anfänge (so liest es auch der Notentext).
        // Überkreuzte Bögen werden ineinander gelegte.
        for s in n.alle("slur").filter(|s| s.attr("type") == Some("stop")) {
            let nr = s.attr("number").unwrap_or("1");
            if let Some(i) = legato[v].iter().rposition(|x| x == nr) {
                legato[v].remove(i);
                e.legato_zu += 1;
            }
        }
    }
    for n in el.alle("notations") {
        for s in n.alle("slur").filter(|s| s.attr("type") == Some("start")) {
            let nr = s.attr("number").unwrap_or("1").to_string();
            if e.koepfe.is_empty() || legato[v].len() >= MAX_LEGATO as usize || legato[v].contains(&nr) { continue; }
            legato[v].push(nr);
            e.legato_auf += 1;
        }
    }
    // An einer Pause steht höchstens die Fermate.
    if e.koepfe.is_empty() { e.artikel &= FERMATE; }
}

/// Segno, Coda, Zur Coda, Fine, D.C./D.S. aus einem `<direction>` oder
/// `<sound>` (das Zeichen oder `<sound>` sagt es, die Worte allein nicht):
/// die Wörter des Notentexts für den Anfang und das Ende des Takts.
fn marken_aus(el: &Knoten, am_anfang: &mut Vec<&'static str>, am_ende: &mut Vec<&'static str>) {
    let sounds: Vec<&Knoten> = if el.name == "sound" { vec![el] } else { el.alle("sound").collect() };
    let typen: Vec<&Knoten> = el.alle("direction-type").collect();
    let zeichen = |n: &str| typen.iter().any(|t| t.kind(n).is_some());
    let attr = |a: &str| sounds.iter().find_map(|s| s.attr(a));
    if attr("tocoda").is_some() {
        am_ende.push("tocoda");
    } else if zeichen("coda") || attr("coda").is_some() {
        am_anfang.push("coda");
    }
    if zeichen("segno") || attr("segno").is_some() { am_anfang.push("segno"); }
    if attr("fine").is_some() { am_ende.push("fine"); }
    if attr("dacapo") == Some("yes") { am_ende.push("dc"); }
    if attr("dalsegno").is_some() { am_ende.push("ds"); }
}

/// Eine Marke an der Grenze `pos`, nachsichtiger als der Notentext: was
/// es dort nicht geben kann (Fine am Anfang, ein zweiter Sprung), fällt weg.
fn marke_setzen(st: &mut Stueck, pos: i64, w: &str) {
    if pos == 0 && !matches!(w, "segno" | "coda") { return; }
    if matches!(w, "dc" | "ds") && st.grenzen.values().any(|g| g.sprung.is_some()) { return; }
    let g = st.grenzen.entry(pos).or_default();
    match w {
        "segno" => g.segno = true,
        "coda" => g.coda = true,
        "tocoda" => g.zur_coda = true,
        "fine" => g.fine = true,
        "dc" => g.sprung = Some(Sprung::DaCapo),
        _ => g.sprung = Some(Sprung::DalSegno),
    }
}

const STILE: [(Strich, &str); 5] = [(Strich::Doppelt, "light-light"), (Strich::Schluss, "light-heavy"),
    (Strich::Gestrichelt, "dashed"), (Strich::Gepunktet, "dotted"), (Strich::Unsichtbar, "none")];

/// Wiederholungen, Klammern und besondere Striche aus `<barline>` an der
/// Grenze `pos` (links: Anfang des Takts, rechts: sein Ende).
fn taktstrich_lesen(st: &mut Stueck, el: &Knoten, pos: i64, links: bool) {
    let g = st.grenzen.entry(pos).or_default();
    if let Some(r) = el.kind("repeat") {
        match r.attr("direction") {
            Some("forward") => g.auf = true,
            Some("backward") if pos > 0 => {
                g.zu = true;
                g.mal = r.attr("times").and_then(|n| n.parse().ok()).filter(|n| (3..=9).contains(n)).unwrap_or(0);
            }
            _ => {}
        }
    }
    let zu = g.zu;
    if let Some(e) = el.kind("ending") {
        let nr = crate::modell::durchgaenge_lesen(e.attr("number").unwrap_or("1"));
        match e.attr("type") {
            Some("start") if links => g.volta = nr,
            Some("stop") if !links && !zu => g.volta_zu = true,
            _ => {}
        }
    }
    if let Some(s) = STILE.iter().find(|s| Some(s.1) == el.text_von("bar-style")).filter(|_| pos > 0 && el.kind("repeat").is_none()) { g.strich = s.0; }
    if *g == Default::default() { st.grenzen.remove(&pos); }
}

/// Dauer in Teilungen -> klingende Ticks; geschrieben (in einer Triole
/// länger) muss sie ein Notenwert sein.
fn ticks(dauer: f64, teilung: f64, takt: &str, verhaeltnis: Option<(i64, i64)>, wert: Option<i64>) -> Ergebnis<i64> {
    let t = dauer * PPQ as f64 / teilung;
    // Eine Septole geht in den Teilungen vieler Dateien nicht auf und steht
    // gerundet da: genau ist, was der Notenwert sagt.
    let (ist, soll) = verhaeltnis.unwrap_or((1, 1));
    if let Some(g) = wert.filter(|w| w * soll % ist == 0).map(|w| w * soll / ist) {
        let daneben = (t - g as f64).abs();
        if daneben <= 0.02 * g as f64 || (ist != soll && daneben <= 0.501 * PPQ as f64 / teilung) { return Ok(g); }
    }
    let r = t.round();
    let geschrieben = match verhaeltnis { Some((ist, soll)) => r * ist as f64 / soll as f64, None => r };
    if dauer <= 0.0 || (t - r).abs() > 1e-3 || geschrieben.fract() != 0.0 || (geschrieben as i64) % KUERZESTE != 0 {
        return Err(format!("MusicXML Takt {}: eine Dauer von {}/{} Viertel laesst sich nicht schreiben",
            takt, zahl(dauer), zahl(teilung)));
    }
    Ok(r as i64)
}

/// Eine offene Triole beim Lesen und die in ihr.
#[derive(Clone, Copy)]
struct Offen {
    t: Tuole,
    innen: Option<Tuole>,
    /// So viel steht schon darin, und wie lang die erste Note geschrieben ist
    /// (ohne `<tuplet>` endet die Gruppe, wenn sie voll ist).
    summe: i64,
    erster: i64,
    markiert: bool,
}

fn kuerzen(a: i64, b: i64) -> (i64, i64) {
    let (mut x, mut y) = (a, b);
    while y != 0 { (x, y) = (y, x % y); }
    (a / x.max(1), b / x.max(1))
}

/// Das Verhältnis, das an einem `<tuplet>` steht.
fn tuplet_zahlen(t: &Knoten) -> Option<(i64, i64)> {
    let n = |k: &str| t.kind(k)?.text_von("tuplet-number")?.parse::<i64>().ok().filter(|n| (1..=64).contains(n));
    Some((n("tuplet-actual")?, n("tuplet-normal")?))
}

/// Der geschriebene Wert aus `<type>` und `<dot/>` (Vorschlagsnoten haben
/// keine Dauer); ohne `<type>` eine Achtel.
fn typ_wert(el: &Knoten) -> i64 {
    let w = match el.text_von("type").unwrap_or("eighth") {
        "whole" => GANZE, "half" => GANZE / 2, "quarter" => GANZE / 4, "16th" => GANZE / 16,
        "32nd" => GANZE / 32, "64th" => GANZE / 64, _ => GANZE / 8,
    };
    let mut d = w;
    let mut h = w;
    for _ in 0..el.alle("dot").count().min(2) {
        h /= 2;
        if h >= KUERZESTE { d += h; }
    }
    d
}

fn kopf_lesen(el: &Knoten, takt: &str, trommeln: &Trommeln) -> Ergebnis<Option<Kopf>> {
    if el.kind("rest").is_some() { return Ok(None); }
    // (eine Stichnote klingt nicht und hat darum nur <tied>)
    let mut boegen = Vec::new();
    el.suche(if el.kind("cue").is_some() { "tied" } else { "tie" }, &mut boegen);
    let bogen = boegen.iter().any(|t| t.attr("type") == Some("start"));
    if let Some(u) = el.kind("unpitched") {
        // Schlagzeug: das Instrument sagt, was klingt, sonst Lage und Kopf.
        let stufe = "CDEFGAB".find(u.text_von("display-step").unwrap_or("C")).unwrap_or(0) as i32;
        let oktave = u.text_von("display-octave").and_then(|o| o.parse().ok()).unwrap_or(5);
        let form = match el.text_von("notehead") {
            Some("x") | Some("cross") => Form::Kreuz,
            Some("circle-x") => Form::Kreis,
            Some("diamond") => Form::Raute,
            _ => Form::Normal,
        };
        let midi = el.kind("instrument").and_then(|i| i.attr("id")).and_then(|i| trommeln.get(i)).copied()
            .unwrap_or_else(|| trommel::an_der_lage(stufe, oktave, form));
        return Ok(Some(Kopf { ton: trommel::ton(midi), bogen }));
    }
    let p = el.kind("pitch").ok_or_else(|| format!("MusicXML Takt {}: <note> ohne <pitch> und <rest>", takt))?;
    let schritt = p.text_von("step").unwrap_or("");
    let stufe = match schritt {
        "C" => 0, "D" => 1, "E" => 2, "F" => 3, "G" => 4, "A" => 5, "B" => 6,
        _ => return Err(format!("MusicXML Takt {}: unbekannter Ton '{}'", takt, schritt)),
    };
    let alter = match p.text_von("alter") {
        None => 0.0,
        Some(a) => a.parse::<f64>().map_err(|_| format!("MusicXML Takt {}: <alter> '{}'", takt, a))?,
    };
    if (2.0 * alter).fract() != 0.0 || !(-2.0..=2.0).contains(&alter) {
        return Err(format!("MusicXML Takt {}: Vorzeichen {} (das Modul kennt Halb- und Vierteltoene)", takt, zahl(alter)));
    }
    let oktave = zahl_lesen(p, "octave", takt)? as i32;
    // Was die Regeln nicht verlangen, steht in MusicXML als Vorsichtszeichen.
    let zeigen = el.kind("accidental").map_or(Zeigen::Regel, |a| {
        if a.attr("parentheses") == Some("yes") { Zeigen::Klammer } else if a.attr("cautionary") == Some("yes") { Zeigen::Immer } else { Zeigen::Regel }
    });
    let ton = Ton { stufe, alter: alter.floor() as i32, oktave, zeigen, trommel: 0, hoeher: alter.fract() != 0.0 };
    if !(0..=127).contains(&ton.midi()) {
        return Err(format!("MusicXML Takt {}: Ton ausserhalb von MIDI 0 bis 127", takt));
    }
    Ok(Some(Kopf { ton, bogen }))
}

/// `<attributes>` am Takt, der bei `pos` beginnt; ein Schlüssel gilt ab
/// `hier` (wo im Takt das Element steht).
fn attribute(st: &mut Stueck, el: &Knoten, nr: &str, teilung: &mut f64, pos: i64, hier: i64) -> Ergebnis<()> {
    let anfang = st.leer();
    if let Some(d) = el.text_von("divisions") {
        *teilung = d.parse::<f64>().ok().filter(|x| *x > 0.0)
            .ok_or_else(|| format!("MusicXML Takt {}: <divisions> '{}'", nr, d))?;
    }
    if let Some(n) = el.text_von("staves").and_then(|n| n.parse::<usize>().ok()) {
        if n > MAX_SYSTEME { return Err(format!("MusicXML Takt {}: {} Systeme -- das Modul kann hoechstens {}", nr, n, MAX_SYSTEME)); }
        while st.schluessel.len() < n { st.schluessel.push(Schluessel::Violin); }
    }
    let mut tonart = None;
    if let Some(k) = el.kind("key") {
        if let Some(f) = k.text_von("fifths") {
            let f: i32 = f.parse().map_err(|_| format!("MusicXML Takt {}: <fifths> '{}'", nr, f))?;
            if !(-7..=7).contains(&f) { return Err(format!("MusicXML Takt {}: Tonart mit {} Vorzeichen", nr, f)); }
            tonart = Some(f);
        }
    }
    if el.alle("measure-style").any(|s| s.kind("multiple-rest").is_some()) { st.mehrtaktpausen = true; }
    let mut takt = None;
    if let Some(t) = el.kind("time") {
        // (3/8 und 2/8 nebeneinander sind 3+2/8)
        let texte = |n: &str| t.alle(n).map(|k| k.text.trim().to_string()).collect::<Vec<_>>();
        let (z, mut n) = (texte("beats").join("+"), texte("beat-type"));
        n.dedup();
        let frei = t.kind("senza-misura").map(|_| "free");
        let zeichen = t.attr("symbol").filter(|s| matches!((*s, z.as_str(), n.join("").as_str()), ("common", "4", "4") | ("cut", "2", "2")));
        let text = frei.or(zeichen).map(String::from).unwrap_or_else(|| format!("{}/{}", z, n.join("+")));
        takt = Some(crate::taktart::lesen(&text).map_err(|_| format!("MusicXML Takt {}: Taktart '{}' kann das Modul nicht", nr, text))?);
    }
    st.wechsel_an(if anfang { 0 } else { pos }, takt, tonart).map_err(|e| format!("MusicXML Takt {}: {}", nr, e))?;
    for c in el.alle("clef") {
        let n = c.attr("number").and_then(|n| n.parse::<usize>().ok()).unwrap_or(1);
        if !(1..=MAX_SYSTEME).contains(&n) { continue; }
        let s = (c.text_von("sign").unwrap_or(""), c.text_von("line").unwrap_or(""));
        let oktave = c.text_von("clef-octave-change").and_then(|o| o.parse::<i32>().ok()).unwrap_or(0);
        let neu = match s {
            ("percussion", _) => Schluessel::Schlagzeug,
            ("TAB", _) => Schluessel::Tab,
            (a, b) => Schluessel::suchen(a.chars().next().unwrap_or('G'), b.parse().unwrap_or(0), oktave),
        };
        st.schluessel_setzen(n - 1, if anfang { 0 } else { hier }, neu);
    }
    for d in el.alle("staff-details") {
        let s = d.attr("number").and_then(|n| n.parse::<usize>().ok()).unwrap_or(1).clamp(1, MAX_SYSTEME) - 1;
        let saiten: Vec<i32> = d.alle("staff-tuning").filter_map(|t| {
            let stufe = "CDEFGAB".find(t.text_von("tuning-step")?)?;
            let alter = t.text_von("tuning-alter").and_then(|a| a.parse::<f64>().ok()).unwrap_or(0.0) as i32;
            Some((t.text_von("tuning-octave")?.parse::<i32>().ok()? + 1) * 12 + STAMM[stufe] + alter)
        }).collect();
        if let Some(n @ 1..=4) = d.text_von("staff-lines").and_then(|n| n.parse::<u8>().ok()).filter(|_| st.schluessel.get(s) == Some(&Schluessel::Schlagzeug)) { st.linien.insert(s, n); }
        if st.tab(s) && (3..=10).contains(&saiten.len()) && saiten != crate::tab::GITARRE { st.stimmungen.insert(s, saiten); }
    }
    if let Some(t) = el.kind("transpose").filter(|_| st.versatz.is_empty()) {
        let z = |n: &str| t.text_von(n).and_then(|c| c.parse::<f64>().ok()).unwrap_or(0.0) as i32;
        let n = z("chromatic") + 12 * z("octave-change");
        if n != 0 && (-36..=36).contains(&n) { st.versatz.insert(0, n); st.geschrieben = true; }
    }
    Ok(())
}

/// Das System (ab 0) aus `<staff>`, ohne: das erste.
fn system_von(el: &Knoten) -> Option<usize> {
    let s = el.text_von("staff").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
    (1..=MAX_SYSTEME).contains(&s).then(|| s - 1)
}

/// `<offset>` in Ticks: so viel später als das Lesen gerade steht.
fn versatz(el: &Knoten, teilung: f64) -> i64 {
    el.text_von("offset").and_then(|o| o.parse::<f64>().ok()).map(|o| (o * PPQ as f64 / teilung).round() as i64).unwrap_or(0).max(0)
}

/// Die Arten der Akkorde in MusicXML und wie sie hier heißen (die erste
/// Schreibweise gilt, wenn die Datei keinen Text nennt).
pub const AKKORD_ARTEN: [(&str, &[&str]); 25] = [
    ("major", &["", "maj", "M"]), ("minor", &["m", "min", "-"]), ("augmented", &["aug", "+"]), ("diminished", &["dim", "o", "°"]),
    ("dominant", &["7"]), ("major-seventh", &["maj7", "M7", "j7"]), ("minor-seventh", &["m7", "min7", "-7"]),
    ("diminished-seventh", &["dim7", "o7", "°7"]), ("augmented-seventh", &["aug7", "+7"]), ("half-diminished", &["m7b5", "ø"]),
    ("major-minor", &["mmaj7", "mM7"]), ("major-sixth", &["6"]), ("minor-sixth", &["m6"]), ("dominant-ninth", &["9"]),
    ("major-ninth", &["maj9"]), ("minor-ninth", &["m9"]), ("dominant-11th", &["11"]), ("major-11th", &["maj11"]), ("minor-11th", &["m11"]),
    ("dominant-13th", &["13"]), ("major-13th", &["maj13"]), ("minor-13th", &["m13"]), ("suspended-second", &["sus2"]),
    ("suspended-fourth", &["sus4", "sus"]), ("power", &["5"]),
];

/// Ein Tonname am Anfang eines Akkordsymbols: wie getippt, Stufe, Halbtöne
/// und der Rest dahinter.
pub fn grundton(t: &str) -> Option<(char, char, i32, &str)> {
    let c = t.chars().next()?;
    let stufe = match c { 'A'..='G' => c, 'H' => 'B', _ => return None };
    let rest = &t[1..];
    let n = rest.chars().take_while(|&z| z == '#').count() as i32;
    let b = rest.chars().take_while(|&z| z == 'b').count() as i32;
    let alter = if n > 0 { n } else { -b };
    (alter.abs() <= 2).then(|| (c, stufe, alter, &rest[alter.unsigned_abs() as usize..]))
}

/// Ein Akkordsymbol als `<harmony>`; was kein Akkord ist (`N.C.`), steht
/// als Text an der Art `none`.
fn harmonie_xml(t: &str, griff: Option<&Bild>, offset: i64, staff: &str) -> String {
    let ton = |art: &str, (c, stufe, alter, _): (char, char, i32, &str)| {
        let text = if c != stufe { format!(" text=\"{}\"", c) } else { String::new() };
        let vz = if alter != 0 { format!("          <{0}-alter>{1}</{0}-alter>\n", art, alter) } else { String::new() };
        format!("        <{0}>\n          <{0}-step{1}>{2}</{0}-step>\n{3}        </{0}>\n", art, text, stufe, vz)
    };
    let (kopf, bass) = match t.rsplit_once('/').and_then(|(k, b)| Some((k, grundton(b).filter(|g| g.3.is_empty())?))) {
        Some((k, b)) => (k, Some(b)),
        None => (t, None),
    };
    let mut x = "      <harmony>\n".to_string();
    match grundton(kopf) {
        Some(g) => {
            x.push_str(&ton("root", g));
            let art = AKKORD_ARTEN.iter().find(|(_, n)| n.contains(&g.3)).map(|a| a.0).unwrap_or("other");
            x.push_str(&format!("        <kind text=\"{}\">{}</kind>\n", xml_text(g.3), art));
            if let Some(b) = bass { x.push_str(&ton("bass", b)); }
        }
        None => x.push_str(&format!("        <root>\n          <root-step text=\"\">C</root-step>\n        </root>\n        <kind text=\"{}\">none</kind>\n", xml_text(t))),
    }
    if let Some(b) = griff {
        x.push_str(&format!("        <frame>\n          <frame-strings>{}</frame-strings>\n          <frame-frets>{}</frame-frets>\n", b.len(), griffbild::felder(b)));
        if griffbild::erster_bund(b) > 1 { x.push_str(&format!("          <first-fret>{}</first-fret>\n", griffbild::erster_bund(b))); }
        for (s, q) in b.iter().enumerate() {
            let Some(q) = q else { continue };
            x.push_str(&format!("          <frame-note>\n            <string>{}</string>\n            <fret>{}</fret>\n          </frame-note>\n", b.len() - s, q));
        }
        x.push_str("        </frame>\n");
    }
    if offset > 0 { x.push_str(&format!("        <offset>{}</offset>\n", offset)); }
    x.push_str(staff);
    x.push_str("      </harmony>\n");
    x
}

/// Das Griffbild eines `<harmony>`; die Saiten zählen von der höchsten.
fn griffbild_lesen(el: &Knoten) -> Option<Bild> {
    let f = el.kind("frame")?;
    let n: usize = f.text_von("frame-strings")?.parse().ok().filter(|n| (3..=10).contains(n))?;
    let mut b: Bild = vec![None; n];
    for k in f.alle("frame-note") {
        let s: usize = k.text_von("string")?.parse().ok().filter(|s| (1..=n).contains(s))?;
        b[n - s] = Some(k.text_von("fret")?.parse().ok().filter(|q| (0..=24).contains(q))?);
    }
    b.iter().any(|q| q.is_some()).then_some(b)
}

/// Das Akkordsymbol eines `<harmony>` (Stufen ohne Grundton: keins).
fn harmonie_lesen(el: &Knoten) -> Option<String> {
    let ton = |art: &str| -> Option<String> {
        let r = el.kind(art)?;
        let s = r.kind(&format!("{}-step", art))?;
        let name = s.attr("text").unwrap_or(s.text.trim());
        let alter = r.text_von(&format!("{}-alter", art)).and_then(|a| a.parse::<f64>().ok()).unwrap_or(0.0) as i32;
        Some(format!("{}{}", name, if alter > 0 { "#" } else { "b" }.repeat(alter.unsigned_abs().min(2) as usize)))
    };
    let k = el.kind("kind")?;
    let art = k.text.trim();
    if art == "none" { return Some(k.attr("text").filter(|t| !t.is_empty()).unwrap_or("N.C.").to_string()); }
    let mut t = ton("root")?;
    t.push_str(k.attr("text").unwrap_or_else(|| AKKORD_ARTEN.iter().find(|a| a.0 == art).map(|a| a.1[0]).unwrap_or("")));
    for d in el.alle("degree") {
        if d.attr("print-object") == Some("no") { continue; }
        let vz = d.text_von("degree-alter").and_then(|a| a.parse::<f64>().ok()).unwrap_or(0.0) as i32;
        let art = match d.text_von("degree-type") { Some("subtract") => "no", Some("add") if vz == 0 => "add", _ => "" };
        t.push_str(&format!("{}{}{}", art, match vz { 0 => "", v if v > 0 => "#", _ => "b" }, d.text_von("degree-value").unwrap_or("")));
    }
    if let Some(b) = ton("bass") { t.push('/'); t.push_str(&b); }
    (!t.trim().is_empty()).then_some(t)
}

/// Dynamik und Tempo aus `<direction>`.
fn richtung(st: &mut Stueck, el: &Knoten, nr: &str, pos: i64) -> Ergebnis<()> {
    let mut dyn_ = Vec::new();
    el.suche("dynamics", &mut dyn_);
    for d in dyn_ {
        for k in &d.kinder {
            let name = match k.name.as_str() {
                "pppp" | "ppppp" | "pppppp" => "ppp", "ffff" | "fffff" | "ffffff" => "fff",
                "fz" | "sffz" | "rf" | "rfz" | "sfzp" => "sfz", "sfpp" => "sfp", "pf" => "f", n => n,
            };
            if let Some(v) = staerke_lesen(name) { st.staerke_setzen(v); }
        }
    }
    let mut met = Vec::new();
    el.suche("metronome", &mut met);
    if let Some(m) = met.first() {
        if let Some(pm) = m.text_von("per-minute").and_then(|x| x.parse::<f64>().ok()) {
            let wert = match m.text_von("beat-unit").unwrap_or("quarter") {
                "whole" => GANZE, "half" => GANZE / 2, "eighth" => GANZE / 8, "16th" => GANZE / 16, _ => GANZE / 4,
            };
            let wert = if m.kind("beat-unit-dot").is_some() { wert * 3 / 2 } else { wert };
            // (unsichtbar: gespielt wird es trotzdem)
            let wert = Some(wert).filter(|w| *w != PPQ || m.attr("print-object") != Some("no"));
            st.tempo_ab(pos, Tempo { zahl: pm, wert }).map_err(|e| format!("MusicXML Takt {}: {}", nr, e))?;
        }
    }
    if let Some(s) = el.kind("sound") { tempo_aus(st, s, nr, pos)?; }
    Ok(())
}

/// Nachschläge an die Note davor: die so bezeichneten, vor einer Pause oder
/// dem Taktstrich alle.
fn nachschlaege_ablegen(st: &mut Stueck, v: usize, gnaden: &mut Vec<Vorschlag>, alle: bool) {
    let (nach, vor): (Vec<_>, Vec<_>) = std::mem::take(gnaden).into_iter().partition(|g| alle || g.nach);
    *gnaden = vor;
    if let Some(e) = st.stimmen.get_mut(v).and_then(|s| s.last_mut()).filter(|e| !e.koepfe.is_empty()) {
        e.vorschlaege.extend(nach.into_iter().map(|g| Vorschlag { nach: true, schraeg: false, ..g }));
    }
}

/// `<sound tempo="96"/>`, wenn nicht schon die Angabe darüber dasselbe sagt.
fn tempo_aus(st: &mut Stueck, el: &Knoten, nr: &str, pos: i64) -> Ergebnis<()> {
    if let Some(t) = el.attr("tempo").and_then(|x| x.parse::<f64>().ok()) {
        if (st.tempo_an(pos).viertel() - t).abs() < 0.01 { return Ok(()); }
        st.tempo_ab(pos, t.into()).map_err(|e| format!("MusicXML Takt {}: {}", nr, e))?;
    }
    Ok(())
}

/// Der Inhalt einer `.mxl`: die Datei, die META-INF/container.xml nennt.
pub fn mxl_lesen(bytes: &[u8]) -> Ergebnis<String> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("keine .mxl-Datei ({})", e))?;
    let mut lies = |name: &str| -> Option<String> {
        let mut f = z.by_name(name).ok()?;
        let mut s = String::new();
        f.read_to_string(&mut s).ok()?;
        Some(s)
    };
    let haupt = lies("META-INF/container.xml").and_then(|c| {
        let w = parsen(&c).ok()?;
        let mut r = Vec::new();
        w.suche("rootfile", &mut r);
        r.first().and_then(|k| k.attr("full-path")).map(|s| s.to_string())
    });
    if let Some(h) = haupt {
        return lies(&h).ok_or_else(|| format!(".mxl: '{}' fehlt im Archiv", h));
    }
    let namen: Vec<String> = z.file_names().filter_map(|s| s.ok().map(|s| s.to_string())).collect();
    let n = namen.iter().find(|n| !n.starts_with("META-INF") && (n.ends_with(".musicxml") || n.ends_with(".xml")))
        .ok_or(".mxl: keine MusicXML-Datei im Archiv")?;
    let mut f = z.by_name(n).map_err(|e| e.to_string())?;
    let mut s = String::new();
    f.read_to_string(&mut s).map_err(|e| format!(".mxl: {}", e))?;
    Ok(s)
}

/// Eine `.mxl`: das Stück und der Verweis darauf.
pub fn mxl_schreiben(xml: &str) -> Ergebnis<Vec<u8>> {
    use std::io::Write;
    let mut puffer = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut puffer);
        let gespeichert = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let gepackt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let fehler = |e: &dyn std::fmt::Display| format!(".mxl: {}", e);
        z.start_file("mimetype", gespeichert).map_err(|e| fehler(&e))?;
        z.write_all(b"application/vnd.recordare.musicxml").map_err(|e| fehler(&e))?;
        z.start_file("META-INF/container.xml", gepackt).map_err(|e| fehler(&e))?;
        z.write_all(concat!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container>\n  <rootfiles>\n",
            "    <rootfile full-path=\"score.musicxml\" media-type=\"application/vnd.recordare.musicxml+xml\"/>\n",
            "  </rootfiles>\n</container>\n").as_bytes()).map_err(|e| fehler(&e))?;
        z.start_file("score.musicxml", gepackt).map_err(|e| fehler(&e))?;
        z.write_all(xml.as_bytes()).map_err(|e| fehler(&e))?;
        z.finish().map_err(|e| fehler(&e))?;
    }
    Ok(puffer.into_inner())
}

// ---------------------------------------------------------------- schreiben

fn typ_name(wert: i64) -> &'static str {
    match wert {
        w if w >= GANZE => "whole",
        w if w >= GANZE / 2 => "half",
        w if w >= GANZE / 4 => "quarter",
        w if w >= GANZE / 8 => "eighth",
        w if w >= GANZE / 16 => "16th",
        w if w >= GANZE / 32 => "32nd",
        _ => "64th",
    }
}

fn vz_name(alter: i32) -> &'static str {
    match alter { -2 => "flat-flat", -1 => "flat", 1 => "sharp", 2 => "double-sharp",
        8 => "flat-down", 9 => "flat-up", 10 => "natural-up", 11 => "sharp-up", _ => "natural" }
}

/// Eine Anweisung über dem System: ein Zeichen oder Worte, dazu was sie
/// beim Abspielen bedeutet (`<sound>`).
fn richtung_xml(art: &str, klang: &str) -> String {
    format!("      <direction placement=\"above\">\n        <direction-type>\n          {}\n        </direction-type>\n        <sound {}/>\n      </direction>\n", art, klang)
}

/// Ein geschriebener Teil als `<note>` (ein Akkord: mehrere), eine
/// unsichtbare Pause als `<forward>`. `vorher`/`nachher`: die Nachbarn in
/// der Stimme, für Anfang und Ende einer Triole; `system`: die Nummer für
/// `<staff>`, wenn das Stück mehrere Systeme hat.
/// `legato`: wie viele Bögen der Stimme vor dem Teil offen sind (ihre Nummer
/// ist ihre Tiefe).
/// `lied`: je Strophe, ob die Silbe davor das Wort fortsetzt.
#[allow(clippy::too_many_arguments)]
/// Die Höhe einer Note, für Schlagzeug die Lage im System.
fn hoehe_xml(t: &Ton) -> String {
    let stufe = ["C", "D", "E", "F", "G", "A", "B"][t.stufe as usize];
    if t.trommel > 0 {
        return format!("        <unpitched>\n          <display-step>{}</display-step>\n          <display-octave>{}</display-octave>\n        </unpitched>\n", stufe, t.oktave);
    }
    let alter = if t.zeichen() != 0 { format!("          <alter>{}</alter>\n", zahl(t.alter as f64 + t.hoeher as i32 as f64 / 2.0)) } else { String::new() };
    format!("        <pitch>\n          <step>{}</step>\n{}          <octave>{}</octave>\n        </pitch>\n", stufe, alter, t.oktave)
}

/// Instrument und Notenkopf eines Schlagzeugtons.
fn trommel_xml(t: &Ton, teil: usize, linien: i32) -> (String, &'static str) {
    if t.trommel == 0 { return (String::new(), ""); }
    (format!("        <instrument id=\"P{}-I{}\"/>\n", teil, t.trommel), match trommel::form_auf(t.trommel, linien) {
        Form::Normal => "",
        Form::Kreuz => "        <notehead>x</notehead>\n",
        Form::Kreis => "        <notehead>circle-x</notehead>\n",
        Form::Raute => "        <notehead filled=\"yes\">diamond</notehead>\n",
    })
}

fn note_schreiben(x: &mut String, t: &satz::Teil, balken: &str, teil: usize, stimme: usize, system: Option<usize>, vorher: Option<&satz::Teil>, nachher: Option<&satz::Teil>, legato: &mut u8,
                  lied: &mut [bool; MAX_STROPHEN as usize]) {
    let staff = system.map(|s| format!("        <staff>{}</staff>\n", s)).unwrap_or_default();
    if t.unsichtbar {
        x.push_str(&format!("      <forward>\n        <duration>{}</duration>\n        <voice>{}</voice>\n{}      </forward>\n", t.dauer, stimme, staff));
        return;
    }
    if let Some(v) = t.staerke {
        let name = staerke_name(v);
        let v = staerke_klang(v, 0).0;
        x.push_str(&format!(concat!(
            "      <direction placement=\"below\">\n        <direction-type>\n          <dynamics>\n            <{}/>\n",
            "          </dynamics>\n        </direction-type>\n{}        <sound dynamics=\"{}\"/>\n      </direction>\n"),
            name, staff, zahl((v as f64 * 100.0 / 90.0 * 100.0).round() / 100.0)));
    }
    let punkte = "        <dot/>\n".repeat(t.punkte as usize);
    let gruppe_von = |t: Option<&satz::Teil>| t.and_then(|t| t.tuole).map(|g| g.gruppe);
    let ganze_von = |t: Option<&satz::Teil>| t.and_then(|t| t.tuole).map(|g| g.ganze());
    let tuole = t.tuole.map(|tu| {
        let anfang = ganze_von(vorher) != Some(tu.ganze());
        let ende = ganze_von(nachher) != Some(tu.ganze());
        (format!("        <time-modification>\n          <actual-notes>{}</actual-notes>\n          <normal-notes>{}</normal-notes>\n        </time-modification>\n", tu.ist, tu.soll),
         anfang, ende)
    });
    let zeitmod = tuole.as_ref().map(|t| t.0.as_str()).unwrap_or("");
    // Was einmal je Teil unter <notations> steht (am ersten Kopf).
    let mut einmal = String::new();
    let tremolo = t.tuole.map(|t| t.tremolo).unwrap_or(0);
    if let Some((_, anfang, ende)) = tuole.as_ref().filter(|_| tremolo == 0) {
        // Die Zahlen stehen nur dabei, wo zwei Gruppen ineinander liegen.
        let zahlen = |(a, b): (i64, i64)| format!(concat!("            <tuplet-actual>\n              <tuplet-number>{}</tuplet-number>\n            </tuplet-actual>\n",
            "            <tuplet-normal>\n              <tuplet-number>{}</tuplet-number>\n            </tuplet-normal>\n"), a, b);
        let innen = t.tuole.filter(|t| t.aussen.is_some());
        if *anfang {
            match innen {
                Some(i) => einmal.push_str(&format!("          <tuplet type=\"start\" number=\"1\" bracket=\"yes\">\n{}          </tuplet>\n", zahlen(i.aussen.map(|a| (a.0, a.1)).unwrap_or((1, 1))))),
                None => einmal.push_str("          <tuplet type=\"start\" bracket=\"yes\"/>\n"),
            }
        }
        if let Some(i) = innen {
            if gruppe_von(vorher) != Some(i.gruppe) { einmal.push_str(&format!("          <tuplet type=\"start\" number=\"2\" bracket=\"yes\">\n{}          </tuplet>\n", zahlen(i.eigenes()))); }
            if gruppe_von(nachher) != Some(i.gruppe) { einmal.push_str("          <tuplet type=\"stop\" number=\"2\"/>\n"); }
        }
        if *ende { einmal.push_str("          <tuplet type=\"stop\"/>\n"); }
    }
    for _ in 0..t.legato_zu.min(*legato) {
        einmal.push_str(&format!("          <slur type=\"stop\" number=\"{}\"/>\n", legato));
        *legato -= 1;
    }
    for _ in 0..t.legato_auf {
        *legato += 1;
        einmal.push_str(&format!("          <slur type=\"start\" number=\"{}\"/>\n", legato));
    }
    for gruppe in ["articulations", "ornaments", "technical"] {
        let mut drin: String = ZEICHEN.iter().filter(|(b, g, _)| t.artikel & b != 0 && *g == gruppe).map(|(_, _, n)| format!("            <{}/>\n", n)).collect();
        if gruppe == "ornaments" {
            if t.artikel & VIBRATO != 0 { drin.push_str("            <wavy-line type=\"start\" number=\"2\"/>\n            <wavy-line type=\"stop\" number=\"2\"/>\n"); }
            if t.artikel & TRILLERZUG != 0 { drin.push_str("            <wavy-line type=\"start\" number=\"1\"/>\n"); }
            if t.zug_zu { drin.push_str("            <wavy-line type=\"stop\" number=\"1\"/>\n"); }
            if let Some(n) = TREMOLO.iter().position(|b| t.artikel & b != 0) { drin.push_str(&format!("            <tremolo type=\"single\">{}</tremolo>\n", n + 1)); }
            if tremolo > 0 {
                let art = if gruppe_von(vorher) == gruppe_von(Some(t)) { "stop" } else { "start" };
                drin.push_str(&format!("            <tremolo type=\"{}\">{}</tremolo>\n", art, tremolo));
            }
        }
        if gruppe == "technical" {
            for (bit, name, wort) in [(AUFSCHLAG, "hammer-on", "H"), (ABZUG, "pull-off", "P")] {
                if t.zu & bit != 0 { drin.push_str(&format!("            <{} type=\"stop\" number=\"1\"/>\n", name)); }
                if t.artikel & bit != 0 { drin.push_str(&format!("            <{0} type=\"start\" number=\"1\">{1}</{0}>\n", name, wort)); }
            }
            if let Some(n) = ZIEHEN.iter().position(|b| t.artikel & b != 0) { drin.push_str(&format!("            <bend><bend-alter>{}</bend-alter></bend>\n", n + 1)); }
        }
        if !drin.is_empty() { einmal.push_str(&format!("          <{0}>\n{1}          </{0}>\n", gruppe, drin)); }
    }
    if t.zu & GLISSANDO != 0 { einmal.push_str("          <slide type=\"stop\" number=\"1\"/>\n"); }
    if t.artikel & GLISSANDO != 0 { einmal.push_str("          <slide type=\"start\" number=\"1\"/>\n"); }
    if t.artikel & FERMATE != 0 { einmal.push_str("          <fermata type=\"upright\"/>\n"); }
    if t.pause() {
        if t.ganztakt {
            x.push_str(&format!("      <note>\n        <rest measure=\"yes\"/>\n        <duration>{}</duration>\n        <voice>{}</voice>\n{}", t.dauer, stimme, staff));
        } else {
            x.push_str(&format!("      <note>\n        <rest/>\n        <duration>{}</duration>\n        <voice>{}</voice>\n        <type>{}</type>\n{}{}{}",
                t.dauer, stimme, typ_name(t.wert), punkte, zeitmod, staff));
        }
        if !einmal.is_empty() {
            x.push_str("        <notations>\n");
            x.push_str(&einmal);
            x.push_str("        </notations>\n");
        }
        x.push_str("      </note>\n");
        return;
    }
    kleine_xml(x, t, false, stimme, teil, &staff);
    let stich = t.artikel & STICHNOTE != 0;
    for (i, k) in t.koepfe.iter().enumerate() {
        x.push_str("      <note>\n");
        if stich { x.push_str("        <cue/>\n"); }
        if i > 0 { x.push_str("        <chord/>\n"); }
        x.push_str(&hoehe_xml(&k.ton));
        x.push_str(&format!("        <duration>{}</duration>\n", t.dauer));
        if k.fortsetzung && !stich { x.push_str("        <tie type=\"stop\"/>\n"); }
        if k.bogen && !stich { x.push_str("        <tie type=\"start\"/>\n"); }
        let (instrument, mut kopf) = trommel_xml(&k.ton, teil, t.linien);
        if t.artikel & FLAGEOLETT != 0 && i + 1 == t.koepfe.len() { kopf = "        <notehead filled=\"no\">diamond</notehead>\n"; }
        if t.artikel & KREUZKOPF != 0 { kopf = "        <notehead>x</notehead>\n"; }
        if t.artikel & SCHRAEG != 0 { kopf = "        <notehead>slash</notehead>\n"; }
        x.push_str(&format!("{}        <voice>{}</voice>\n        <type>{}</type>\n{}", instrument, stimme, typ_name(t.wert), punkte));
        if let Some(v) = k.vorzeichen {
            x.push_str(&format!("        <accidental{}>{}</accidental>\n", vorsicht(k), vz_name(v)));
        }
        x.push_str(zeitmod);
        if t.artikel & HALS_HOCH != 0 { x.push_str("        <stem>up</stem>\n"); } else if t.artikel & HALS_RUNTER != 0 { x.push_str("        <stem>down</stem>\n"); }
        x.push_str(kopf);
        x.push_str(&staff);
        if i == 0 { x.push_str(balken); }
        let mut hier = if i == 0 { einmal.clone() } else { String::new() };
        if let Some(f) = t.finger.get(i) { hier.push_str(&format!("          <technical>\n            <fingering>{}</fingering>\n          </technical>\n", f)); }
        if let (Some(Some((s, b))), Some(n)) = (k.griff, t.tab) {
            hier.push_str(&format!("          <technical>\n            <string>{}</string>\n            <fret>{}</fret>\n          </technical>\n", n - s, b));
        } else if let Some(&s) = t.saiten.get(i).filter(|&&s| s > 0) {
            hier.push_str(&format!("          <technical>\n            <string>{}</string>\n          </technical>\n", s));
        }
        if t.artikel & ARPEGGIO != 0 { hier.push_str("          <arpeggiate/>\n"); }
        if k.fortsetzung || k.bogen || !hier.is_empty() {
            x.push_str("        <notations>\n");
            if k.fortsetzung { x.push_str("          <tied type=\"stop\"/>\n"); }
            if k.bogen { x.push_str("          <tied type=\"start\"/>\n"); }
            x.push_str(&hier);
            x.push_str("        </notations>\n");
        }
        if i == 0 { lyric_schreiben(x, t, nachher, lied); }
        x.push_str("      </note>\n");
    }
    kleine_xml(x, t, true, stimme, teil, &staff);
}

fn vorsicht(k: &satz::TKopf) -> &'static str {
    match k.ton.zeigen { Zeigen::Regel => "", Zeigen::Immer => " cautionary=\"yes\"", Zeigen::Klammer => " parentheses=\"yes\"" }
}

/// Die Vorschläge vor oder die Nachschläge hinter einer Note.
fn kleine_xml(x: &mut String, t: &satz::Teil, nach: bool, stimme: usize, teil: usize, staff: &str) {
    for g in t.vorschlaege.iter().filter(|g| g.nach == nach) {
        let art = if nach { " steal-time-previous=\"25\"" } else if g.schraeg { " slash=\"yes\"" } else { "" };
        for (i, k) in g.koepfe.iter().enumerate() {
            x.push_str(&format!("      <note>\n        <grace{}/>\n", art));
            if i > 0 { x.push_str("        <chord/>\n"); }
            x.push_str(&hoehe_xml(&k.ton));
            let (instrument, kopf) = trommel_xml(&k.ton, teil, t.linien);
            x.push_str(&format!("{}        <voice>{}</voice>\n        <type>{}</type>\n{}", instrument, stimme, typ_name(g.wert), "        <dot/>\n".repeat(g.punkte as usize)));
            if let Some(v) = k.vorzeichen { x.push_str(&format!("        <accidental{}>{}</accidental>\n", vorsicht(k), vz_name(v))); }
            x.push_str(kopf);
            x.push_str(staff);
            x.push_str("      </note>\n");
        }
    }
}

/// Die Silben eines Teils als `<lyric>`: Silbe mit `<syllabic>` (single,
/// begin, middle, end) und `<extend/>`, wenn ein Melisma folgt; ein Ton des
/// Melismas nur mit `<extend type="continue"/>`.
fn lyric_schreiben(x: &mut String, t: &satz::Teil, nachher: Option<&satz::Teil>, lied: &mut [bool; MAX_STROPHEN as usize]) {
    for (n, s) in &t.silben {
        let i = *n as usize;
        x.push_str(&format!("        <lyric number=\"{}\">\n", n + 1));
        if s.melisma() {
            x.push_str("          <extend type=\"continue\"/>\n");
        } else {
            let silbig = match (lied[i], s.trenn) { (false, false) => "single", (false, true) => "begin", (true, true) => "middle", (true, false) => "end" };
            lied[i] = s.trenn;
            x.push_str(&format!("          <syllabic>{}</syllabic>\n          <text>{}</text>\n", silbig, xml_text(&s.text)));
            let weiter = nachher.and_then(|t| t.silben.iter().find(|m| m.0 == *n)).is_some_and(|m| m.1.melisma());
            if weiter && !s.trenn { x.push_str("          <extend type=\"start\"/>\n"); }
        }
        x.push_str("        </lyric>\n");
    }
}

/// Was an einer Stelle eines Systems steht: ein Akkordsymbol oder eine
/// Anweisung (Lage, der Inhalt von `<direction-type>`).
enum Zeichen { Akkord(String, Option<Bild>), Richtung(&'static str, String), Tempo(Tempo) }

impl Zeichen {
    /// `offset`: so viele Ticks nach der Stelle im Text.
    fn xml(&self, offset: i64, staff: &str) -> String {
        match self {
            Zeichen::Akkord(t, b) => harmonie_xml(t, b.as_ref(), offset, staff),
            Zeichen::Tempo(t) => {
                let o = if offset > 0 { format!("        <offset>{}</offset>\n", offset) } else { String::new() };
                format!("      <direction placement=\"above\">\n        <direction-type>\n          {}\n        </direction-type>\n{}{}        <sound tempo=\"{}\"/>\n      </direction>\n",
                    metronom_xml(*t), o, staff, zahl(t.viertel()))
            }
            Zeichen::Richtung(lage, art) => {
                let o = if offset > 0 { format!("        <offset>{}</offset>\n", offset) } else { String::new() };
                format!("      <direction placement=\"{}\">\n        <direction-type>\n          {}\n        </direction-type>\n{}{}      </direction>\n", lage, art, o, staff)
            }
        }
    }
}

fn metronom_xml(t: Tempo) -> String {
    let (_, punkte, _) = zerlegen(t.schlag())[0];
    format!("<metronome><beat-unit>{}</beat-unit>{}<per-minute>{}</per-minute></metronome>",
        typ_name(t.schlag()), if punkte > 0 { "<beat-unit-dot/>" } else { "" }, zahl(t.zahl))
}

/// Ein Text für `<direction-type>`, mit einer gestrichelten Linie (`nr` > 0).
fn worte(t: &str, nr: u8) -> String {
    let linie = if nr > 0 { format!("\n        </direction-type>\n        <direction-type>\n          <dashes type=\"start\" number=\"{}\"/>", nr) } else { String::new() };
    format!("<words>{}</words>{}", xml_text(t), linie)
}

/// Alle Anweisungen des Stücks: (System, Tick, was), an einer Stelle erst,
/// was endet, dann was beginnt.
fn anweisungen_xml(st: &Stueck) -> Vec<(usize, i64, Zeichen)> {
    let mut aus = Vec::new();
    for s in 0..st.systeme() {
        for g in st.gabeln(s) { aus.push((s, g.bis, 0, Zeichen::Richtung("below", if g.wort { "<dashes type=\"stop\" number=\"3\"/>".into() } else { "<wedge type=\"stop\"/>".into() }))); }
        for g in st.gabeln(s) {
            if g.wort {
                aus.push((s, g.von, 1, Zeichen::Richtung("below", worte(if g.lauter { "cresc." } else { "dim." }, 3))));
                continue;
            }
            let art = if g.lauter { "crescendo" } else { "diminuendo" };
            aus.push((s, g.von, 1, Zeichen::Richtung("below", format!("<wedge type=\"{}\"/>", art))));
        }
    }
    for s in 0..st.systeme() {
        for (oben, lage, nr) in [(true, "above", 1), (false, "below", 2)] {
            for (_, bis, _) in st.strichlinien(s, oben) { aus.push((s, bis, 0, Zeichen::Richtung(lage, format!("<dashes type=\"stop\" number=\"{}\"/>", nr)))); }
        }
        for (von, bis, n) in st.oktaven(s) {
            let groesse = if n.abs() == 2 { 15 } else { 8 };
            let lage = if n > 0 { "above" } else { "below" };
            aus.push((s, von, 1, Zeichen::Richtung(lage, format!("<octave-shift type=\"{}\" size=\"{}\"/>", if n > 0 { "down" } else { "up" }, groesse))));
            aus.push((s, bis, 0, Zeichen::Richtung(lage, format!("<octave-shift type=\"stop\" size=\"{}\"/>", groesse))));
        }
        for (von, bis) in st.pedale(s) {
            aus.push((s, von, 1, Zeichen::Richtung("below", "<pedal type=\"start\" line=\"no\"/>".into())));
            aus.push((s, bis, 0, Zeichen::Richtung("below", "<pedal type=\"stop\" line=\"no\"/>".into())));
        }
    }
    for (&(s, p), a) in &st.anweisungen {
        if let Some(t) = &a.akkord { aus.push((s, p, 2, Zeichen::Akkord(t.clone(), st.griffbild(s, t)))); }
        if let Some(t) = a.tempo { aus.push((s, p, 1, Zeichen::Tempo(t))); }
        for (t, lage, nr) in [(&a.ueber, "above", 1), (&a.unter, "below", 2)] {
            let Some((t, linie)) = t.as_deref().map(ohne_striche).filter(|t| !t.0.is_empty()) else { continue };
            aus.push((s, p, 1, Zeichen::Richtung(lage, worte(t, if linie { nr } else { 0 }))));
        }
    }
    aus.sort_by_key(|a| (a.1, a.0, a.2));
    aus.into_iter().map(|(s, p, _, z)| (s, p, z)).collect()
}

fn schluessel_xml(s: Schluessel) -> (String, i32) {
    match s {
        Schluessel::Schlagzeug => ("percussion".into(), 2),
        Schluessel::Tab => ("TAB".into(), 5),
        _ => { let (z, l) = s.auf_linie(); (z.to_string(), l) }
    }
}

/// `<clef>` des Systems `s` (ab 0), mit Nummer, wenn es mehrere gibt.
fn clef_xml(s: usize, k: Schluessel, systeme: usize) -> String {
    let (zeichen, linie) = schluessel_xml(k);
    let nummer = if systeme > 1 { format!(" number=\"{}\"", s + 1) } else { String::new() };
    let oktave = match k.grund().1 { 0 => String::new(), o => format!("          <clef-octave-change>{}</clef-octave-change>\n", o) };
    format!("        <clef{}>\n          <sign>{}</sign>\n          <line>{}</line>\n{}        </clef>\n", nummer, zeichen, linie, oktave)
}

/// Das Stück als MusicXML 4.0 (`score-partwise`, ein Teil, alle Stimmen
/// über `<backup>`, mehrere Systeme über `<staves>`/`<staff>`). Noten über
/// den Taktstrich und nicht schreibbare Dauern stehen als übergebundene
/// Teile darin, wie im Satz.
pub fn schreiben(st: &Stueck) -> String {
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n");
    x.push_str("<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n");
    x.push_str("<score-partwise version=\"4.0\">\n");
    let [titel, unter, komponist, dichter, rechte, strophen] = &st.angaben;
    if !titel.is_empty() {
        x.push_str(&format!("  <work>\n    <work-title>{}</work-title>\n  </work>\n", xml_text(titel)));
    }
    x.push_str("  <identification>\n");
    for (art, wer) in [("composer", komponist), ("lyricist", dichter)] {
        if !wer.is_empty() { x.push_str(&format!("    <creator type=\"{}\">{}</creator>\n", art, xml_text(wer))); }
    }
    if !rechte.is_empty() { x.push_str(&format!("    <rights>{}</rights>\n", xml_text(rechte))); }
    x.push_str("    <encoding>\n      <software>Drachenhauch score</software>\n    </encoding>\n");
    // (eine Stelle für Strophen unter den Noten hat MusicXML nicht, auch keine
    // für die Länge einer Fermate)
    if !strophen.is_empty() || st.fermate != 2.0 {
        x.push_str("    <miscellaneous>\n");
        for z in strophen.lines() { x.push_str(&format!("      <miscellaneous-field name=\"text\">{}</miscellaneous-field>\n", xml_text(z))); }
        if st.fermate != 2.0 { x.push_str(&format!("      <miscellaneous-field name=\"fermata\">{}</miscellaneous-field>\n", zahl(st.fermate))); }
        x.push_str("    </miscellaneous>\n");
    }
    x.push_str("  </identification>\n");
    if st.blatt != Default::default() {
        let z = |h: i32| format!("{:.4}", h as f64 / st.blatt.raum as f64 * 10.0);
        x.push_str(&format!("  <defaults>\n    <scaling>\n      <millimeters>{}</millimeters>\n      <tenths>40</tenths>\n    </scaling>\n    <page-layout>\n      <page-height>{}</page-height>\n      <page-width>{}</page-width>\n      <page-margins type=\"both\">\n",
            st.blatt.raum as f64 / 25.0, z(st.blatt.papier.1), z(st.blatt.papier.0)));
        for s in ["left", "right", "top", "bottom"] { x.push_str(&format!("        <{}-margin>{}</{}-margin>\n", s, z(st.blatt.rand), s)); }
        x.push_str("      </page-margins>\n    </page-layout>\n  </defaults>\n");
    }
    if !unter.is_empty() {
        x.push_str(&format!("  <credit page=\"1\">\n    <credit-type>subtitle</credit-type>\n    <credit-words>{}</credit-words>\n  </credit>\n", xml_text(unter)));
    }
    // Je Instrument ein Teil.
    let instrumente = st.instrumente();
    x.push_str("  <part-list>\n");
    let verbunde = st.verbunde();
    for (i, ins) in instrumente.iter().enumerate() {
        if verbunde.iter().any(|v| v.start == i) {
            x.push_str("    <part-group type=\"start\" number=\"1\">\n      <group-symbol>bracket</group-symbol>\n      <group-barline>yes</group-barline>\n    </part-group>\n");
        }
        let name = if ins.name.name.is_empty() { OHNE_NAMEN } else { &ins.name.name };
        x.push_str(&format!("    <score-part id=\"P{}\">\n      <part-name>{}</part-name>\n", i + 1, xml_text(name)));
        if !ins.name.kurz.is_empty() { x.push_str(&format!("      <part-abbreviation>{}</part-abbreviation>\n", xml_text(&ins.name.kurz))); }
        let trommeln: std::collections::BTreeSet<u8> = st.stimmen.iter().take(ins.systeme.end * MAX_STIMMEN).skip(ins.systeme.start * MAX_STIMMEN).flatten()
            .flat_map(|e| e.koepfe.iter().chain(e.vorschlaege.iter().flat_map(|v| v.koepfe.iter()))).map(|k| k.ton.trommel).filter(|&t| t > 0).collect();
        let programm = st.programm_von(ins);
        let (laut, platz) = (st.lautstaerke_von(ins), st.panorama_von(ins));
        let misch = if laut != 100 { format!("        <volume>{}</volume>\n", laut) } else { String::new() }
            + &if platz != 0 { format!("        <pan>{}</pan>\n", zahl(platz as f64 * 9.0 / 10.0)) } else { String::new() };
        if trommeln.is_empty() && (programm != 1 || !misch.is_empty()) {
            x.push_str(&format!("      <score-instrument id=\"P{0}-I0\">\n        <instrument-name>{1}</instrument-name>\n      </score-instrument>\n      <midi-instrument id=\"P{0}-I0\">\n        <midi-program>{2}</midi-program>\n{3}      </midi-instrument>\n",
                i + 1, xml_text(name), programm, misch));
        }
        for t in &trommeln {
            x.push_str(&format!("      <score-instrument id=\"P{}-I{}\">\n        <instrument-name>{}</instrument-name>\n      </score-instrument>\n", i + 1, t, trommel::name(*t)));
        }
        for t in &trommeln {
            x.push_str(&format!("      <midi-instrument id=\"P{}-I{}\">\n        <midi-channel>10</midi-channel>\n        <midi-unpitched>{}</midi-unpitched>\n{}      </midi-instrument>\n", i + 1, t, *t as u32 + 1, misch));
        }
        x.push_str("    </score-part>\n");
        if verbunde.iter().any(|v| v.end == i + 1) { x.push_str("    <part-group type=\"stop\" number=\"1\"/>\n"); }
    }
    x.push_str("  </part-list>\n");
    for i in 0..instrumente.len() {
        x.push_str(&format!("  <part id=\"P{}\">\n", i + 1));
        if let Ok(teil) = st.einzelstimme(i).or_else(|_| st.auszug(i)) { teil_schreiben(&mut x, &teil, i + 1); }
        x.push_str("  </part>\n");
    }
    x.push_str("</score-partwise>\n");
    teilung_kuerzen(&x)
}

/// Die Dauern stehen in Ticks; andere Programme wollen kleine Teilungen.
fn teilung_kuerzen(x: &str) -> String {
    let zahl_in = |z: &str| -> Option<(usize, usize, i64)> {
        let n = ["<duration>", "<offset>", "<divisions>"].iter().find_map(|m| z.find(m).map(|i| i + m.len()))?;
        let bis = n + z[n..].find('<')?;
        Some((n, bis, z[n..bis].parse().ok()?))
    };
    let mut g = 0i64;
    for (_, _, mut n) in x.lines().filter_map(zahl_in) { while n != 0 { (g, n) = (n, g % n); } }
    x.lines().map(|z| match zahl_in(z) { Some((a, b, n)) => format!("{}{}{}\n", &z[..a], n / g.max(1), &z[b..]), None => format!("{}\n", z) }).collect()
}

/// Die Takte eines Instruments, des `nr`-ten Teils (ab 1).
fn teil_schreiben(x: &mut String, st: &Stueck, nr: usize) {
    let mut st = st.tab_ausschreiben();
    // in MusicXML liegt E4 auf der untersten Linie, so wenige es sind
    if let Some(s) = st.auf_linien(Some(0)) { st = s; }
    // Takte, die den davor wiederholen, stehen mit ihren Noten da.
    let mut sim: std::collections::BTreeSet<(usize, i64)> = Default::default();
    for v in 0..st.stimmen.len() {
        let mut pos = 0;
        for e in &st.stimmen[v] {
            if st.wie_davor(pos, e) { sim.insert((v / MAX_STIMMEN, pos)); }
            pos += e.dauer;
        }
        st.stimmen[v] = st.ausgeschrieben(v);
    }
    let st = &st;
    let mut teile = satz::teile(st);
    crate::tab::auf_saiten(st, &mut teile);
    satz::vorzeichen(st, &mut teile);
    satz::mehrstimmig(&mut teile);
    let gruppen = satz::balken_gruppen(st, &mut teile);
    let takte = st.takte_bis(st.laenge());
    let klammern = st.klammern(&takte);
    let mehrtakt = satz::mehrtaktpausen(st, &teile, &takte);
    let systeme = st.systeme();
    let grenze = |p: i64| st.grenzen.get(&p).cloned().unwrap_or_default();
    let schl_hier = |p: i64| st.schluessel_wechsel.iter().filter(move |(&(_, q), _)| q == p).map(|(&(s, _), &k)| (s, k));
    let stimmen = teile.iter().map(|t| t.stimme).max().unwrap_or(0) + 1;
    let mut legato = vec![0u8; stimmen];
    let mut lied = vec![[false; MAX_STROPHEN as usize]; stimmen];
    let anweisungen = anweisungen_xml(st);
    let al = if st.grenzen.values().any(|g| g.fine) { " al Fine" }
        else if st.grenzen.values().any(|g| g.zur_coda) { " al Coda" } else { "" };
    for (m, takt) in takte.iter().enumerate() {
        x.push_str(&format!("    <measure number=\"{}\"{}>\n", takt.zahl, if takt.versatz > 0 { " implicit=\"yes\"" } else { "" }));
        let ga = grenze(takt.start);
        match ga.umbruch {
            1 => x.push_str("      <print new-system=\"yes\"/>\n"),
            2 => x.push_str("      <print new-page=\"yes\"/>\n"),
            _ if m == 0 && st.taktzahlen => x.push_str("      <print>\n        <measure-numbering>system</measure-numbering>\n      </print>\n"),
            _ => {}
        }
        let nummer = |n: u16| (1..=9).filter(|i| n & 1 << i != 0).map(|i: u8| i.to_string()).collect::<Vec<_>>().join(", ");
        if ga.auf || ga.volta.is_some() {
            x.push_str("      <barline location=\"left\">\n");
            if let Some(n) = ga.volta { x.push_str(&format!("        <ending number=\"{}\" type=\"start\"/>\n", nummer(n))); }
            if ga.auf { x.push_str("        <bar-style>heavy-light</bar-style>\n        <repeat direction=\"forward\"/>\n"); }
            x.push_str("      </barline>\n");
        }
        if m == 0 {
            x.push_str(&format!(concat!(
                "      <attributes>\n        <divisions>{}</divisions>\n        <key>\n          <fifths>{}</fifths>\n        </key>\n",
                "{}"),
                PPQ, st.tonart, crate::taktart::xml((st.zaehler, st.nenner), &st.taktbild)));
            if systeme > 1 { x.push_str(&format!("        <staves>{}</staves>\n", systeme)); }
            for (s, &sl) in st.schluessel.iter().enumerate() { x.push_str(&clef_xml(s, sl, systeme)); }
            for s in (0..systeme).filter(|&s| st.tab(s) || st.linien_von(s) < 5) {
                let nummer = if systeme > 1 { format!(" number=\"{}\"", s + 1) } else { String::new() };
                if !st.tab(s) {
                    x.push_str(&format!("        <staff-details{}>\n          <staff-lines>{}</staff-lines>\n        </staff-details>\n", nummer, st.linien_von(s)));
                    continue;
                }
                x.push_str(&format!("        <staff-details{}>\n          <staff-lines>{}</staff-lines>\n", nummer, st.stimmung(s).len()));
                for (i, &m) in st.stimmung(s).iter().enumerate() {
                    let t = st.schreibweise_in(m, 0);
                    let alter = if t.alter != 0 { format!("            <tuning-alter>{}</tuning-alter>\n", t.alter) } else { String::new() };
                    x.push_str(&format!("          <staff-tuning line=\"{}\">\n            <tuning-step>{}</tuning-step>\n{}            <tuning-octave>{}</tuning-octave>\n          </staff-tuning>\n",
                        i + 1, "CDEFGAB".as_bytes()[t.stufe as usize] as char, alter, t.oktave));
                }
                x.push_str("        </staff-details>\n");
            }
            if let Some(&n) = st.versatz.get(&0).filter(|_| st.geschrieben) {
                // die Stufen zu den Halbtönen, Oktaven für sich
                let stufen = [0, 1, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6][(n.abs() % 12) as usize] * n.signum();
                let oktave = if n.abs() >= 12 { format!("          <octave-change>{}</octave-change>\n", n / 12) } else { String::new() };
                x.push_str(&format!("        <transpose>\n          <diatonic>{}</diatonic>\n          <chromatic>{}</chromatic>\n{}        </transpose>\n", stufen, n % 12, oktave));
            }
            x.push_str("      </attributes>\n");
            let mut metronom = metronom_xml(st.tempo);
            if !st.tempo_zeigen() { metronom = metronom.replacen("<metronome>", "<metronome print-object=\"no\">", 1); }
            x.push_str(&format!("      <direction placement=\"above\">\n        <direction-type>\n          {}\n        </direction-type>\n        <sound tempo=\"{}\"/>\n      </direction>\n",
                metronom, zahl(st.tempo.viertel())));
            if st.swing { x.push_str("      <sound>\n        <swing>\n          <first>2</first>\n          <second>1</second>\n          <swing-type>eighth</swing-type>\n        </swing>\n      </sound>\n"); }
        } else if ga.takt.is_some() || ga.tonart.is_some() || schl_hier(takt.start).next().is_some() {
            x.push_str("      <attributes>\n");
            if let Some(k) = ga.tonart { x.push_str(&format!("        <key>\n          <fifths>{}</fifths>\n        </key>\n", k)); }
            if let Some(t) = ga.takt { x.push_str(&crate::taktart::xml(t, &ga.taktbild)); }
            for (s, k) in schl_hier(takt.start) { x.push_str(&clef_xml(s, k, systeme)); }
            x.push_str("      </attributes>\n");
        }
        if let Some(p) = mehrtakt.iter().find(|p| p.start == m) {
            x.push_str(&format!("      <attributes>\n        <measure-style>\n          <multiple-rest>{}</multiple-rest>\n        </measure-style>\n      </attributes>\n", p.len()));
        }
        for s in 0..systeme {
            let da = |t: Option<&crate::modell::Takt>| t.is_some_and(|t| sim.contains(&(s, t.start)));
            let art = match (da(m.checked_sub(1).map(|i| &takte[i])), da(Some(takt))) { (false, true) => "start", (true, false) => "stop", _ => continue };
            let nummer = if systeme > 1 { format!(" number=\"{}\"", s + 1) } else { String::new() };
            x.push_str(&format!("      <attributes>\n        <measure-style{}>\n          <measure-repeat type=\"{}\">{}</measure-repeat>\n        </measure-style>\n      </attributes>\n",
                nummer, art, if art == "start" { "1" } else { "" }));
        }
        // Segno und Coda über dem Anfang des Takts.
        if let Some(t) = &ga.probe {
            x.push_str(&format!("      <direction placement=\"above\">\n        <direction-type>\n          <rehearsal>{}</rehearsal>\n        </direction-type>\n      </direction>\n", xml_text(t)));
        }
        if ga.segno { x.push_str(&richtung_xml("<segno/>", "segno=\"segno\"")); }
        if ga.coda { x.push_str(&richtung_xml("<coda/>", "coda=\"coda\"")); }
        // Wechsel mitten im Takt: vor der ersten Note, die dort beginnt
        // (im System des Wechsels, sonst irgendeiner).
        let mitten: Vec<(usize, i64, Schluessel)> = st.schluessel_wechsel.iter()
            .filter(|(&(_, p), _)| p > takt.start && p < takt.ende()).map(|(&(s, p), &k)| (s, p, k)).collect();
        let mut traeger: Vec<Option<usize>> = Vec::new();
        for &(s, p, _) in &mitten {
            let beginnt = |k: &usize| teile[*k].takt == m && teile[*k].start == p;
            traeger.push((0..teile.len()).find(|k| beginnt(k) && teile[*k].system == s).or_else(|| (0..teile.len()).find(beginnt)));
        }
        // Akkordsymbole und andere Zeichen: vor dem Teil, der dort beginnt (in
        // ihrem System, sonst irgendeinem), sonst am Anfang des Takts mit
        // <offset>; was am Ende des Stücks steht, hinter der letzten Note.
        let luft: Vec<bool> = (0..stimmen).map(|v| teile.iter().filter(|t| t.stimme == v && t.takt == m).all(|t| t.unsichtbar)).collect();
        let ende_stueck = m + 1 == takte.len();
        let mut zeichen: Vec<(Option<usize>, String)> = Vec::new();
        let mut am_ende = String::new();
        for (s, p, was) in &anweisungen {
            let (s, p) = (*s, *p);
            if s >= systeme || p < takt.start || (p >= takt.ende() && !ende_stueck) { continue; }
            let staff = if systeme > 1 { format!("        <staff>{}</staff>\n", s + 1) } else { String::new() };
            if p >= takt.ende() { am_ende.push_str(&was.xml(p - takt.ende(), &staff)); continue; }
            let beginnt = |k: &usize| teile[*k].takt == m && teile[*k].start == p && !luft[teile[*k].stimme];
            let k = (0..teile.len()).find(|k| beginnt(k) && teile[*k].system == s).or_else(|| (0..teile.len()).find(beginnt));
            zeichen.push((k, was.xml(if k.is_some() { 0 } else { p - takt.start }, &staff)));
        }
        for (_, z) in zeichen.iter().filter(|z| z.0.is_none()) { x.push_str(z); }
        // Generalbass: alle Ziffern unter einer Note vor ihr, mit der Zeit dazwischen.
        for s in 0..systeme {
            let hier: Vec<(i64, &Vec<crate::generalbass::Figur>)> = st.anweisungen.range((s, takt.start)..(s, takt.ende()))
                .filter_map(|(&(_, p), a)| Some((p, a.figuren.as_ref()?))).collect();
            let traeger = |p: i64| (0..teile.len()).filter(|&k| teile[k].system == s && teile[k].takt == m && teile[k].start <= p && !luft[teile[k].stimme])
                .max_by_key(|&k| (teile[k].start, std::cmp::Reverse(k)));
            for (i, &(p, f)) in hier.iter().enumerate() {
                let Some(k) = traeger(p) else { continue };
                let mut t = String::new();
                if p > teile[k].start && (i == 0 || traeger(hier[i - 1].0) != Some(k)) { t.push_str(&crate::generalbass::xml(&[], Some(p - teile[k].start))); }
                let naechste = hier.get(i + 1).filter(|n| traeger(n.0) == Some(k)).map(|n| n.0 - p);
                t.push_str(&crate::generalbass::xml(f, naechste));
                zeichen.push((Some(k), t));
            }
        }
        let mut erste = true;
        for v in 0..stimmen {
            let im_takt: Vec<usize> = (0..teile.len()).filter(|&k| teile[k].stimme == v && teile[k].takt == m).collect();
            // Eine Stimme, die in diesem Takt nur Luft ist, fehlt ganz.
            if luft[v] { continue; }
            if !erste {
                x.push_str(&format!("      <backup>\n        <duration>{}</duration>\n      </backup>\n", takt.laenge));
            }
            erste = false;
            for (j, &k) in im_takt.iter().enumerate() {
                let system = (systeme > 1).then_some(teile[k].system + 1);
                for (w, &(s, _, sl)) in mitten.iter().enumerate() {
                    if traeger[w] == Some(k) { x.push_str(&format!("      <attributes>\n{}      </attributes>\n", clef_xml(s, sl, systeme))); }
                }
                for (_, z) in zeichen.iter().filter(|z| z.0 == Some(k)) { x.push_str(z); }
                let t = &teile[k];
                // (auch über den Taktstrich: dort kann eine Triole weitergehen)
                let vorher = match j { 0 => (0..k).rev().find(|&i| teile[i].stimme == v), _ => Some(im_takt[j - 1]) }.map(|i| &teile[i]);
                let nachher = t.naechster.map(|i| &teile[i]);
                note_schreiben(x, t, &satz::balken_xml(&teile, &gruppen, k), nr, v + 1, system, vorher, nachher, &mut legato[v], &mut lied[v]);
            }
        }
        x.push_str(&am_ende);
        let ge = grenze(takt.ende());
        // Zur Coda, Fine, D.C./D.S. am Ende des Takts.
        if ge.zur_coda { x.push_str(&richtung_xml("<words>To Coda</words>", "tocoda=\"coda\"")); }
        if ge.fine { x.push_str(&richtung_xml("<words>Fine</words>", "fine=\"yes\"")); }
        match ge.sprung {
            Some(Sprung::DaCapo) => x.push_str(&richtung_xml(&format!("<words>D.C.{}</words>", al), "dacapo=\"yes\"")),
            Some(Sprung::DalSegno) => x.push_str(&richtung_xml(&format!("<words>D.S.{}</words>", al), "dalsegno=\"segno\"")),
            None => {}
        }
        let letzter = m + 1 == takte.len();
        let (volta, haken) = klammern[m];
        let volta_ende = volta.filter(|_| haken || klammern.get(m + 1).is_none_or(|k| k.0 != volta)
            || grenze(takt.ende()).volta.is_some());
        if ge.zu || letzter || ge.strich != Strich::Einfach || volta_ende.is_some() {
            x.push_str("      <barline location=\"right\">\n");
            let schluss = ge.zu || letzter && ge.strich == Strich::Einfach;
            let stil = if schluss { "light-heavy" } else { STILE.iter().find(|s| s.0 == ge.strich).map_or("regular", |s| s.1) };
            x.push_str(&format!("        <bar-style>{}</bar-style>\n", stil));
            if let Some(n) = volta_ende {
                x.push_str(&format!("        <ending number=\"{}\" type=\"{}\"/>\n", nummer(n), if haken { "stop" } else { "discontinue" }));
            }
            if ge.zu {
                let mal = if ge.mal > 0 { format!(" times=\"{}\"", ge.mal) } else { String::new() };
                x.push_str(&format!("        <repeat direction=\"backward\"{}/>\n", mal));
            }
            x.push_str("      </barline>\n");
        }
        x.push_str("    </measure>\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stueck(t: &str) -> Stueck {
        let mut s = Stueck::neu();
        s.lesen(t).unwrap();
        s
    }

    #[test]
    fn linien_rundweg() {
        for t in ["!p !cresc. c4/4 d e f | !f g/2 !dim. a | !end g/1 | a |",
                  "c4/4 above=\"rit. ---\" d e f | above=end g/1 | above=\"accel. ---\" below=\"poco a poco ---\" a/2 tempo=160 b | below=\"dolce\" c5/1 |",
                  "above=\"rit. ---\" c5/1~-trline | c5/2 d-trline | above=\"a tempo\" e/1-tr |"] {
            let s = stueck(t);
            let x = schreiben(&s);
            assert_eq!(lesen(&x, 0).unwrap().text(), s.text(), "{}", x);
        }
        let x = schreiben(&stueck("above=\"rit. ---\" c5/1~-trline | c5 | !cresc. d |"));
        assert_eq!((x.matches("<dashes type=\"start\"").count(), x.matches("<dashes type=\"stop\"").count(), x.matches("<wavy-line").count()), (2, 2, 2));
        let (a, b) = (x.find("<wavy-line type=\"start\"").unwrap(), x.find("<wavy-line type=\"stop\"").unwrap());
        assert!(x[a..b].contains("<measure number=\"2\">"));
        // Worte und Striche in getrennten <direction>, wie andere Programme
        let x = x.replace("\n        </direction-type>\n        <direction-type>\n          <dashes", "\n        </direction-type>\n      </direction>\n      <direction>\n        <direction-type>\n          <dashes");
        assert!(lesen(&x, 0).unwrap().text().contains("above=\"rit. ---\""));
    }

    #[test]
    fn wiederholungen_rundweg() {
        for t in ["time=1/4 |: c4/4 | [1,2 d :| [3-5 e ] | |: f :| x3 g |",
                  "time=2/4 c4/4 {3 d/8 e f } | sim | !f sim | g/2 | voice=2 c3/2 | d | sim | e |",
                  "time=2/4 c4/4 d | sim | r/2 | e/2 | staff=2 clef=bass c3/2 | d | e | sim |",
                  "time=2/4 c4/4 d | sim | staff=2 clef=bass c3/2 | c |"] {
            let s = stueck(t);
            let x = schreiben(&s);
            assert_eq!(lesen(&x, 0).unwrap().text(), s.text(), "{}", x);
        }
        let x = schreiben(&stueck("time=1/4 |: c4/4 | [1,2 d :|x3 e | sim |"));
        assert!(x.contains("<ending number=\"1, 2\" type=\"start\"/>") && x.contains("<repeat direction=\"backward\" times=\"3\"/>"));
        assert_eq!(schreiben(&stueck("time=1/4 {3 c4/8 d e } | sim |")).matches("<tuplet type=\"start\"").count(), 2);
        // die Noten stehen da, auch wer das Zeichen nicht kennt, spielt richtig
        assert!(x.contains("<measure-repeat type=\"start\">1</measure-repeat>") && x.matches("<step>E</step>").count() == 2);
    }

    #[test]
    fn xml_baum() {
        let w = parsen("\u{feff}<?xml version=\"1.0\"?>\n<!DOCTYPE a [ <!ENTITY x \"y\"> ]>\n<!-- k -->\n<a b='1' c=\"&lt;&amp;&#65;&#x42;\"><d>x &gt; y</d><e/><![CDATA[<roh>]]></a>").unwrap();
        assert_eq!(w.name, "a");
        assert_eq!(w.attr("b"), Some("1"));
        assert_eq!(w.attr("c"), Some("<&AB"));
        assert_eq!(w.text_von("d"), Some("x > y"));
        assert!(w.kind("e").is_some());
        assert_eq!(w.text, "<roh>");
        assert!(parsen("<a><b></a>").unwrap_err().contains("schliesst"));
        assert!(parsen("<a>").unwrap_err().contains("nicht geschlossen"));
        assert!(parsen("<a x=1/>").unwrap_err().contains("Anfuehrungszeichen"));
        assert!(parsen("<a>&foo;</a>").unwrap_err().contains("Entitaet"));
    }

    #[test]
    fn rundweg_ueber_musicxml() {
        // Liedtext: <lyric> mit Silbentrennung, Melisma und zwei Strophen
        let l = stueck("lyrics=\"Al-le Ent _ chen\" lyrics2=\"Täub-chen <&>\" c4/4 d e f | g/2 a |");
        let x = schreiben(&l);
        assert!(x.contains("<syllabic>begin</syllabic>\n          <text>Al</text>"), "{}", x);
        assert!(x.contains("<text>Ent</text>\n          <extend type=\"start\"/>"), "{}", x);
        assert!(x.contains("<text>&lt;&amp;&gt;</text>"), "{}", x);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.stimmen, l.stimmen);
        // wie andere Programme: <extend/> an der Silbe, die Toene danach ohne <lyric>
        let fremd = r#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><lyric number="1"><syllabic>single</syllabic><text>Ah</text><extend/></lyric></note>
<note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
<note><rest/><duration>1</duration><voice>1</voice></note>
<note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
</measure></part></score-partwise>"#;
        let f = lesen(fremd, 0).unwrap();
        let m: Vec<Option<String>> = f.stimmen[0].iter().map(|e| e.silbe(0).map(|s| s.text.clone())).collect();
        assert_eq!(m, vec![Some("Ah".into()), Some("".into()), None, None]);

        // Zeilen- und Seitenumbruch als <print>
        let u = stueck("time=1/4 c4/4 | d break | e pagebreak | f |");
        let x = schreiben(&u);
        assert!(x.contains("<print new-system=\"yes\"/>") && x.contains("<print new-page=\"yes\"/>"));
        assert_eq!(lesen(&x, 0).unwrap().text(), u.text());

        // Titel, Untertitel, Komponist und Dichter gehen mit
        let t = stueck("title=\"Alle <meine> & Entchen\" subtitle=\"Kinderlied\" composer=\"Volksweise\" lyricist=\"Unbekannt\" copyright=\"(c) K & D\" c4/1");
        let x = schreiben(&t);
        assert!(x.contains("<work-title>Alle &lt;meine&gt; &amp; Entchen</work-title>"));
        assert!(x.contains("<creator type=\"composer\">Volksweise</creator>"));
        assert_eq!(lesen(&x, 0).unwrap().angaben, t.angaben);

        // Ohne Noten ueber den Taktstrich: derselbe Notentext zurueck.
        let s = stueck("time=3/4 key=Bb clef=bass tempo=84 !p bb2/4 <d3 f3 bb3>/4. c3/8 | <c3~ e g>/2 c3/4 | R | en3/8 r/8 R |");
        let x = schreiben(&s);
        assert!(x.contains("<score-partwise version=\"4.0\">"));
        assert!(x.contains("<chord/>"));
        assert!(x.contains("<rest measure=\"yes\"/>"));
        assert!(x.contains("<accidental cautionary=\"yes\">natural</accidental>"));
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
        assert_eq!(z.ereignisse(), s.ereignisse());
    }

    #[test]
    fn weitere_strophen_hin_und_zurueck() {
        let s = stueck("c4/1 | text=\"2. Mond & Stern\" text=\"\" text=\"3. Ende\"");
        assert_eq!(lesen(&schreiben(&s), 0).unwrap().angaben[5], "2. Mond & Stern

3. Ende");
    }

    #[test]
    fn ueber_den_taktstrich_bleibt_was_erklingt() {
        let s = stueck("c4/2. <d4 f>/2 e4/4 g4/16 a/4.. b/2");
        let z = lesen(&schreiben(&s), 0).unwrap();
        assert_eq!(z.ereignisse(), s.ereignisse());
        // geteilt und gebunden statt einer Note
        assert!(z.stimmen[0].len() > s.stimmen[0].len());
    }

    /// Wie es andere Programme schreiben: zwei Teile, im ersten zwei
    /// Stimmen (backup), Auftakt, Gnadennote, Dynamik als Richtung, Tempo
    /// ueber das Metronom, Vorzeichen als <accidental>, Akkord.
    const FREMD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
  <part-list>
    <score-part id="P1"><part-name>Klavier</part-name></score-part>
    <score-part id="P2"><part-name>Floete</part-name></score-part>
  </part-list>
  <part id="P1">
    <measure number="0" implicit="yes">
      <attributes>
        <divisions>2</divisions>
        <key><fifths>1</fifths><mode>major</mode></key>
        <time><beats>3</beats><beat-type>4</beat-type></time>
        <clef><sign>G</sign><line>2</line></clef>
      </attributes>
      <direction><direction-type><metronome><beat-unit>half</beat-unit><per-minute>40</per-minute></metronome></direction-type></direction>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type></note>
    </measure>
    <measure number="1">
      <direction><direction-type><dynamics><f/></dynamics></direction-type></direction>
      <note><grace/><pitch><step>A</step><octave>4</octave></pitch><voice>1</voice><type>eighth</type></note>
      <note><pitch><step>G</step><octave>4</octave></pitch><duration>3</duration><tie type="start"/><voice>1</voice><type>quarter</type><dot/></note>
      <note><chord/><pitch><step>B</step><octave>4</octave></pitch><duration>3</duration><voice>1</voice><type>quarter</type><dot/></note>
      <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><tie type="stop"/><voice>1</voice><type>eighth</type></note>
      <note><pitch><step>F</step><alter>0</alter><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type><accidental>natural</accidental></note>
      <backup><duration>6</duration></backup>
      <note><pitch><step>C</step><octave>3</octave></pitch><duration>6</duration><voice>2</voice><type>half</type><dot/></note>
    </measure>
    <measure number="2">
      <note><rest/><duration>6</duration><voice>1</voice></note>
    </measure>
  </part>
  <part id="P2">
    <measure number="0"><note><rest/><duration>2</duration></note></measure>
  </part>
</score-partwise>"#;

    #[test]
    fn fremdes_musicxml_lesen() {
        assert!(ist_musicxml(FREMD));
        assert!(!ist_musicxml("<c4 e g>/4"));
        assert_eq!(stimmen(FREMD).unwrap(), vec!["Klavier", "Floete"]);
        let s = lesen(FREMD, 0).unwrap();
        assert_eq!((s.zaehler, s.nenner, s.tonart, s.tempo.viertel()), (3, 4, 1, 80.0));
        // Der Auftakt (ein Viertel) bleibt einer.
        // Die zweite Stimme (c3) setzt im zweiten Takt ein: davor Luft.
        assert_eq!(s.text(), "time=3/4 key=G clef=treble tempo=2=40\nvoice=1\npartial=1/4 d4/4 | !f {grace a4/8 } <g4~ b4>/4. g4/8 f4/4 | r/2. |\nvoice=2\ns/4 | c3/2. |\n");
        // Das fn ohne cautionary ist kein erzwungenes Zeichen: die Regeln
        // setzen es ohnehin (G-Dur hat fis).
        assert_eq!(s.stimmen[0][3].koepfe[0].ton.zeigen, Zeigen::Regel);
        let ev = s.ereignisse();
        // der Vorschlag a4 nimmt dem Akkord eine Achtel vorn weg
        assert_eq!(ev.iter().map(|e| e[2] as i32).collect::<Vec<_>>(), vec![62, 69, 48, 67, 71, 65]);
        assert_eq!((ev[1][0], ev[1][1], ev[1][3]), (1.0, 0.5, 96.0));
        assert_eq!(ev[2][4], 1.0);
        assert_eq!((ev[3][0], ev[3][1]), (1.5, 1.5)); // g4 gebunden: 1.0 + 0.5
        assert_eq!(ev[3][3], 96.0); // forte
        let f = lesen(FREMD, 1).unwrap();
        assert_eq!(f.stimmen[0].len(), 1);
        assert!(lesen(FREMD, 2).unwrap_err().contains("2 Teile"));
    }

    #[test]
    fn was_das_modul_noch_nicht_kann() {
        let krumm = FREMD.replace("<divisions>2</divisions>", "<divisions>3</divisions>");
        assert!(lesen(&krumm, 0).unwrap_err().contains("laesst sich nicht schreiben"));
        assert!(lesen("<score-timewise/>", 0).unwrap_err().contains("ohne <part>"));
        assert!(lesen("<html/>", 0).unwrap_err().contains("kein MusicXML"));
    }

    #[test]
    fn vierteltoene() {
        let s = stueck("c+4/4 cb+ c#+ cbb+ | c+~ c+ c c+ | <d d+>/2 g+/2-tr | {grace e+/8} f#+/1 |");
        assert_eq!(stueck(&s.text()).text(), s.text());
        let x = schreiben(&s);
        for (a, z) in [("0.5", "natural-up"), ("-0.5", "flat-up"), ("1.5", "sharp-up"), ("-1.5", "flat-down")] {
            assert!(x.contains(&format!("<alter>{}</alter>", a)) && x.contains(&format!(">{}</accidental>", z)), "{}", a);
        }
        assert_eq!(lesen(&x, 0).unwrap().text(), s.text());
        let toene: Vec<f64> = s.ereignisse().iter().map(|e| e[2]).collect();
        assert_eq!(toene[..9], [60.5, 59.5, 61.5, 58.5, 60.5, 60.0, 60.5, 62.0, 62.5]);
        assert!(toene.contains(&67.5) && toene.contains(&69.0) && !toene.contains(&69.5));
        // das Vorzeichen gilt im Takt; transponiert bleibt es ein Viertelton
        let mut t = satz::teile(&s);
        satz::vorzeichen(&s, &mut t);
        assert_eq!(t[4..8].iter().map(|t| t.koepfe[0].vorzeichen).collect::<Vec<_>>(), [Some(10), None, Some(0), Some(10)]);
        let mut h = stueck("c+4/4 r r/2");
        h.transponieren(2).unwrap();
        assert!(h.text().contains("d+4/4"), "{}", h.text());
        let abc = crate::abc::lesen("X:1\nL:1/4\nK:C\n^/c _/c ^3/2c _3/2c|", 0).unwrap().text();
        assert!(abc.contains("c+5/4 cb+5/4 c#+5/4 cbb+5/4"), "{}", abc);
    }

    #[test]
    fn taktstriche() {
        let t = "c5/1 |dashed d |dotted e |hidden f |final g || a |d |:e :|";
        let s = stueck(t);
        assert_eq!(s.grenzen.values().map(|g| g.strich).filter(|&s| s != Strich::Einfach).count(), 5);
        let x = schreiben(&s);
        for k in ["dashed", "dotted", "none", "light-light"] { assert_eq!(x.matches(&format!("<bar-style>{}<", k)).count(), 1, "{}", k); }
        assert_eq!(lesen(&x, 0).unwrap().text(), s.text());
        assert_eq!(stueck(&s.text()).text(), s.text());
        // am Schluss steht er nicht da, ein anderer schon
        let s = stueck("c5/1 | d |dashed");
        assert_eq!(lesen(&schreiben(&s), 0).unwrap().text(), s.text());
        assert!(!lesen(&schreiben(&stueck("c5/1 | d |")), 0).unwrap().text().contains("final"));
        let striche = |t: &str| satz::setzen(&stueck(t), 40.0).linien.len();
        let voll = striche("c5/1 | d | e |");
        assert_eq!((striche("c5/1 |hidden d | e |"), striche("c5/1 |dashed d | e |"), striche("c5/1 | d | e |hidden")), (voll - 1, voll + 3, voll - 2));
        let abc = crate::abc::lesen("X:1\nL:1/4\nK:C\nc4 .| d4 [|] e4 |] f4 || g4 |]", 0).unwrap().text();
        for k in [" |dotted ", " |hidden ", " |final ", " ||"] { assert!(abc.contains(k), "{}", abc); }
    }

    #[test]
    fn takte_zuerst_und_alte_schluessel() {
        let s = stueck("time=2/4 part=\"A\" c5/2 | d | staff=2 part=\"B\" clef=soprano c4/2 | clef=baritonef e3/2 |");
        // je Takt die Teile: aus der eigenen Datei umgestellt
        let x = schreiben(&s);
        let takt = |teil: usize, m: usize| { let t = x.split("<part id=").nth(teil + 1).unwrap(); let t = t.split("<measure").nth(m + 1).unwrap(); t[t.find('>').unwrap() + 1..t.find("</measure>").unwrap()].to_string() };
        let mut z = x[..x.find("<part id=").unwrap()].replace("score-partwise", "score-timewise");
        for m in 0..2 { z.push_str(&format!("<measure number=\"{}\"><part id=\"P1\">{}</part><part id=\"P2\">{}</part></measure>", m + 1, takt(0, m), takt(1, m))); }
        z.push_str("</score-timewise>");
        assert_eq!(alle_lesen(&z).unwrap().text(), s.text());
        assert_eq!(stimmen(&z).unwrap(), ["A", "B"]);
        for k in ["treble15ma", "treble15mb", "bass8va", "soprano", "mezzosoprano", "baritone", "baritonef", "subbass", "french"] {
            let s = stueck(&format!("clef={} c4/1 |", k));
            assert_eq!(lesen(&schreiben(&s), 0).unwrap().text(), s.text());
        }
        // unterste Linie: c4 ist 28
        let unten = |k: &str| Schluessel::lesen(k).unwrap().unten();
        assert_eq!(["soprano", "mezzosoprano", "alto", "tenor", "baritone", "baritonef", "bass", "subbass", "treble", "french", "treble15ma"].map(unten), [28, 26, 24, 22, 20, 20, 18, 16, 30, 32, 44]);
        // ein Schlüssel, den es nicht gibt, steht auf der gewohnten Linie
        let fremd = schreiben(&stueck("c4/1 |")).replace("<sign>G</sign>\n          <line>2</line>", "<sign>F</sign><line>2</line>");
        assert!(lesen(&fremd, 0).unwrap().text().contains("clef=bass "));
    }

    #[test]
    fn mxl_rundweg() {
        let s = stueck("time=2/4 <c4 e g>/4 d4/4 |");
        let b = mxl_schreiben(&schreiben(&s)).unwrap();
        assert_eq!(&b[..2], b"PK");
        let z = lesen(&mxl_lesen(&b).unwrap(), 0).unwrap();
        assert_eq!(z.text(), s.text());
        assert!(mxl_lesen(b"kein zip").is_err());
    }

    #[test]
    fn stimmen_und_triolen_ueber_musicxml() {
        let s = stueck("time=2/4 {3 c5/8 d e} f5/4 | <e5 g>/2 | voice=2 c4/2 | s/4 {3 g3/8 a b} |");
        let x = schreiben(&s);
        assert!(x.contains("<backup>"));
        assert!(x.contains("<forward>"));
        assert!(x.contains("<actual-notes>3</actual-notes>"));
        assert!(x.contains("<tuplet type=\"start\" bracket=\"yes\"/>"));
        assert!(x.contains("<voice>2</voice>"));
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
        assert_eq!(z.ereignisse(), s.ereignisse());
    }

    #[test]
    fn triolen_ineinander() {
        for t in ["time=2/4 {3 c5/4 {3 d/8 e f } g/4 } | {5:4 a/8 {3:2 b/16 a g } f/8 e d } |", "time=2/4 {3 c5/4 d {3 d/8 e f } } | {3 {6:4 c5/16 d e f g a } d/4 e } |",
                  "time=1/4 {3 {3 d5/16 e f } {3 g/16 f e } {3 d/16 e f } } |", "time=2/4 c5/4 {3 d/4 e/8~ | e/8 f/4 } g/4 |", "{11:8 c5/8 d e f g a b a g f e } | {7:4 c/4 d e f g a b } |"] {
            let s = stueck(t);
            let x = schreiben(&s);
            assert_eq!(lesen(&x, 0).unwrap().text(), s.text(), "{}", x);
            // ohne die Zahlen an <tuplet> folgt das innere aus dem Ganzen
            let ohne: String = x.lines().filter(|z| !["tuplet-actual", "tuplet-normal", "tuplet-number"].iter().any(|w| z.contains(w))).map(|z| format!("{}\n", z)).collect();
            if !t.contains("{3 {") { assert_eq!(lesen(&ohne, 0).unwrap().text(), s.text()); }
        }
        // Gerundete Dauern: 960 Teilungen, eine Septole aus Achteln
        let note = |st: &str, d: i64, marke: &str| format!("<note><pitch><step>{}</step><octave>4</octave></pitch><duration>{}</duration><voice>1</voice><type>eighth</type><time-modification><actual-notes>7</actual-notes><normal-notes>4</normal-notes></time-modification><notations>{}</notations></note>", st, d, marke);
        let x = format!("<score-partwise><part id=\"P1\"><measure number=\"1\"><attributes><divisions>960</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>{}{}{}</measure></part></score-partwise>",
            note("C", 274, "<tuplet type=\"start\"/>"), note("D", 274, "").repeat(5), note("E", 276, "<tuplet type=\"stop\"/>"));
        assert_eq!(lesen(&x, 0).unwrap().laenge(), 2 * PPQ);
        // Kleine Teilungen
        assert!(schreiben(&stueck("c4/4 d/8 e f/2 |")).contains("<divisions>2</divisions>"));
    }

    #[test]
    fn triolen_ohne_klammer_marken() {
        // Sechs Triolen-Achtel ohne <tuplet>: zwei Gruppen zu drei.
        let mut noten = String::new();
        for st in ["C", "D", "E", "F", "G", "A"] {
            noten.push_str(&format!("<note><pitch><step>{}</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification></note>", st));
        }
        let x = format!("<score-partwise><part id=\"P1\"><measure number=\"1\"><attributes><divisions>3</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>{}</measure></part></score-partwise>", noten);
        let s = lesen(&x, 0).unwrap();
        let g: Vec<u32> = s.stimmen[0].iter().map(|e| e.tuole.unwrap().gruppe).collect();
        assert_eq!(g, vec![1, 1, 1, 2, 2, 2]);
        assert_eq!(s.text(), "time=2/4 key=C clef=treble tempo=120\n{3:2 c4/8 d4/8 e4/8 } {3:2 f4/8 g4/8 a4/8 } |\n");
        // Ueber den Taktstrich: Anfangsmarke in Takt 1, Ende in Takt 2
        // (jede Triolen-Viertel ist hier ein Takt für sich).
        let tq = |st: &str, marke: &str| format!("<note><pitch><step>{}</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type><time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification><notations>{}</notations></note>", st, marke);
        let ueber = format!("<score-partwise><part id=\"P1\"><measure number=\"1\"><attributes><divisions>3</divisions><time><beats>1</beats><beat-type>4</beat-type></time></attributes>{}</measure><measure number=\"2\">{}{}</measure></part></score-partwise>",
            tq("C", "<tuplet type=\"start\"/>"), tq("D", ""), tq("E", "<tuplet type=\"stop\"/>"));
        assert!(lesen(&ueber, 0).unwrap().text().contains("{3:2 c4/4 | partial=1/3 d4/4 e4/4 }"), "{}", lesen(&ueber, 0).unwrap().text());
    }

    #[test]
    fn rundweg_mit_wechseln_wiederholungen_und_systemen() {
        let s = stueck("time=2/4 key=G |: c4/4-.( d-> | e/2) :| time=3/4 key=F |: f/2.-fermata | [1 g/2. :| [2 a/2. ] | staff=2 clef=bass c3/2 | c3/2 | c3/2.-- | c3/2. | c3/2.-^ |");
        let x = schreiben(&s);
        for teil in ["<staves>2</staves>", "<clef number=\"2\">", "<staff>2</staff>", "<repeat direction=\"forward\"/>",
                     "<repeat direction=\"backward\"/>", "<ending number=\"1\" type=\"start\"/>", "<ending number=\"2\" type=\"stop\"/>",
                     "<slur type=\"start\" number=\"1\"/>", "<staccato/>", "<accent/>", "<tenuto/>", "<strong-accent/>",
                     "<fermata type=\"upright\"/>", "<beats>3</beats>", "<fifths>-1</fifths>"] {
            assert!(x.contains(teil), "{} fehlt", teil);
        }
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
        assert_eq!(z.grenzen, s.grenzen);
        assert_eq!(z.ereignisse(), s.ereignisse());
    }

    #[test]
    fn schluesselwechsel_ueber_musicxml() {
        // Am Taktanfang und mitten im Takt; in zwei Systemen.
        let s = stueck("c4/1 | clef=bass c3/1 | d3/2 clef=treble e5/2 | staff=2 clef=bass c3/2 clef=alto c4/2 | c4/1 | c4/1 |");
        let x = schreiben(&s);
        assert!(x.contains("<clef number=\"1\">\n          <sign>F</sign>"), "{}", x);
        assert!(x.contains("<clef number=\"2\">\n          <sign>C</sign>"), "{}", x);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.schluessel_wechsel, s.schluessel_wechsel);
        assert_eq!(z.text(), s.text());
        // Von aussen: ein Wechsel nach einem <backup> mitten im Takt.
        let fremd = FREMD.replace("<backup><duration>6</duration></backup>",
            "<backup><duration>3</duration></backup><attributes><clef><sign>F</sign><line>4</line></clef></attributes><backup><duration>3</duration></backup>");
        let z = lesen(&fremd, 0).unwrap();
        // Takt 0 (Auftakt, ein Viertel) und in Takt 2 nach 3 von 6 Achteln
        assert_eq!(z.schluessel_wechsel.iter().map(|(&(s, p), &k)| (s, p, k)).collect::<Vec<_>>(),
            vec![(0, PPQ + 3 * PPQ / 2, Schluessel::Bass)]);
    }

    #[test]
    fn nachschlaege_ueber_musicxml() {
        let s = stueck("{grace/ a5/8 } g5/2-tr {after f#5/16 g5 } {grace a/8 } b/2 {after <a5 c6>/8 } | {3 c5/4 d {after e/8 } e } r/2 |");
        let x = schreiben(&s);
        assert_eq!(x.matches("<grace steal-time-previous=\"25\"/>").count(), 5);
        assert_eq!(lesen(&x, 0).unwrap().text(), s.text());
        // ohne die Angabe: vor einer Pause und vor dem Taktstrich
        let s = stueck("c5/2 {after d/8 } r | c/1 {after e/8 } | f/1 |");
        let z = lesen(&schreiben(&s).replace(" steal-time-previous=\"25\"", ""), 0).unwrap();
        assert_eq!(z.text(), s.text());
    }

    #[test]
    fn vorschlaege_ueber_musicxml() {
        let s = stueck("key=D c5/4 {grace d5/16 e} f5/4 {grace/ <c5 e>/8} d5 {grace g5/8.} e/4 |");
        let x = schreiben(&s);
        assert!(x.contains("<grace/>"), "{}", x);
        assert!(x.contains("<grace slash=\"yes\"/>\n        <chord/>"), "{}", x);
        assert!(x.contains("<type>eighth</type>\n        <dot/>"), "{}", x);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
        assert_eq!(z.ereignisse(), s.ereignisse());
    }

    #[test]
    fn balken_ueber_zwei_systeme_ueber_musicxml() {
        let s = stueck("time=2/4 c5/8 cross=2 c3 e3 cross=1 g4 | c5/2 | staff=2 clef=bass R | c3/2 |");
        let x = schreiben(&s);
        assert!(x.contains("<voice>1</voice>\n        <type>eighth</type>\n        <staff>2</staff>"), "{}", x);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.stimmen, s.stimmen);
        assert_eq!(z.text(), s.text());
        // wie MuseScore: Stimme 1 in System 2, eigene Stimme 5 dort nach <backup>
        let fremd = r#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>2</beats><beat-type>4</beat-type></time><staves>2</staves><clef number="1"><sign>G</sign><line>2</line></clef><clef number="2"><sign>F</sign><line>4</line></clef></attributes>
<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><staff>1</staff></note>
<note><pitch><step>C</step><octave>3</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><staff>2</staff></note>
<note><pitch><step>E</step><octave>3</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type><staff>2</staff></note>
<backup><duration>4</duration></backup>
<note><rest/><duration>4</duration><voice>5</voice><staff>2</staff></note>
</measure></part></score-partwise>"#;
        let z = lesen(fremd, 0).unwrap();
        assert_eq!(z.stimmen[0].iter().map(|e| e.kreuz).collect::<Vec<_>>(), vec![None, Some(1), Some(1)]);
        assert_eq!(z.stimmen[4].len(), 1);
    }

    #[test]
    fn verschachtelte_boegen_ueber_musicxml() {
        let s = stueck("c4/4(( d) e( f)) | g/4( a)( b) c5 |");
        let x = schreiben(&s);
        let boegen: Vec<&str> = x.lines().filter(|l| l.contains("<slur")).map(|l| l.trim()).collect();
        assert_eq!(boegen, vec![
            r#"<slur type="start" number="1"/>"#, r#"<slur type="start" number="2"/>"#,
            r#"<slur type="stop" number="2"/>"#,
            r#"<slur type="start" number="2"/>"#,
            r#"<slur type="stop" number="2"/>"#, r#"<slur type="stop" number="1"/>"#,
            r#"<slur type="start" number="1"/>"#,
            r#"<slur type="stop" number="1"/>"#, r#"<slur type="start" number="1"/>"#,
            r#"<slur type="stop" number="1"/>"#,
        ]);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
        // fremd: Bogen 1 aussen, 3 innen, ueberkreuzt geschlossen -- ineinander gelesen
        let fremd = r#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>3</beats><beat-type>4</beat-type></time></attributes>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><notations><slur type="start" number="1"/><slur type="start" number="3"/></notations></note>
<note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><notations><slur type="stop" number="1"/></notations></note>
<note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><notations><slur type="stop" number="3"/></notations></note>
</measure></part></score-partwise>"#;
        let z = lesen(fremd, 0).unwrap();
        assert_eq!(z.stimmen[0].iter().map(|e| (e.legato_auf, e.legato_zu)).collect::<Vec<_>>(), vec![(2, 0), (0, 1), (0, 1)]);
    }

    #[test]
    fn spruenge_ueber_musicxml() {
        for t in ["time=1/4 c4/4 | segno d | e tocoda | f ds | coda g |", "time=1/4 c4/4 | d fine | e | f dc |"] {
            let s = stueck(t);
            let x = schreiben(&s);
            let z = lesen(&x, 0).unwrap();
            assert_eq!(z.grenzen, s.grenzen, "{}", x);
            assert_eq!(z.ablauf(), s.ablauf());
        }
        let x = schreiben(&stueck("time=1/4 c4/4 | segno d | e tocoda | f ds | coda g |"));
        assert!(x.contains("<words>D.S. al Coda</words>\n        </direction-type>\n        <sound dalsegno=\"segno\"/>"), "{}", x);
        assert!(x.contains("<segno/>"), "{}", x);
        // fremd: D.C. als <sound> allein, Fine in einem <direction>
        let fremd = r#"<score-partwise><part id="P1">
<measure number="1"><attributes><divisions>1</divisions><time><beats>1</beats><beat-type>4</beat-type></time></attributes>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure>
<measure number="2"><note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
<direction><direction-type><words>Fine</words></direction-type><sound fine="yes"/></direction></measure>
<measure number="3"><note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note><sound dacapo="yes"/></measure>
</part></score-partwise>"#;
        let z = lesen(fremd, 0).unwrap();
        assert!(z.grenzen[&(2 * PPQ)].fine);
        assert_eq!(z.grenzen[&(3 * PPQ)].sprung, Some(Sprung::DaCapo));
        assert_eq!(z.ablauf().iter().map(|l| (l.1 - l.0) / PPQ).sum::<i64>(), 5);
    }

    #[test]
    fn klaviersatz_von_aussen() {
        // Zwei Systeme, Stimmen 1 und 5 wie MuseScore, Bogen mit Nummer 2.
        let x = r#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time><staves>2</staves><clef number="1"><sign>G</sign><line>2</line></clef><clef number="2"><sign>F</sign><line>4</line></clef></attributes>
<note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff><notations><slur type="start" number="2"/></notations></note>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff><notations><slur type="stop" number="2"/></notations></note>
<backup><duration>2</duration></backup>
<note><pitch><step>C</step><octave>3</octave></pitch><duration>2</duration><voice>5</voice><type>half</type><staff>2</staff></note>
</measure></part></score-partwise>"#;
        let s = lesen(x, 0).unwrap();
        assert_eq!(s.schluessel, vec![Schluessel::Violin, Schluessel::Bass]);
        assert!(s.stimmen[0][0].legato_auf == 1 && s.stimmen[0][1].legato_zu == 1);
        assert_eq!(s.stimmen[4].len(), 1);
        assert_eq!(s.text(), "time=2/4 key=C clef=treble tempo=120\ne5/4( d5/4) |\nstaff=2 clef=bass\nc3/2 |\n");
    }

    #[test]
    fn akkordsymbole_als_harmony() {
        let s = stueck("\"Am7/G\" c4/4 \"H7\" d \"C6/9\" e \"N.C.\" f | \"Bb\" \"F#dim7\"@2 c/1 | \"Ebm7b5\" R | \"<&>\" staff=2 \"D13sus\" c4/1 |");
        let x = schreiben(&s);
        assert!(x.contains("<root-step text=\"H\">B</root-step>"), "{}", x);
        assert!(x.contains("<kind text=\"m7\">minor-seventh</kind>\n        <bass>\n          <bass-step>G</bass-step>"), "{}", x);
        assert!(x.contains("<root-alter>-1</root-alter>\n        </root>\n        <kind text=\"\">major</kind>"), "{}", x);
        assert!(x.contains("<offset>2</offset>"), "{}", x);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.anweisungen, s.anweisungen);
        // eine Stimme nur aus Luft traegt ihre Symbole trotzdem
        let s = stueck("\"C\" s/2 \"G\" s/2 | c4/1 |");
        assert_eq!(lesen(&schreiben(&s), 0).unwrap().anweisungen, s.anweisungen);
        // fremde Datei: ohne Text an der Art, mit Stufen und <offset>
        let x = r#"<score-partwise><part-list/><part id="P1"><measure number="1"><attributes><divisions>2</divisions></attributes>
<harmony><root><root-step>C</root-step></root><kind>dominant</kind><degree><degree-value>9</degree-value><degree-alter>-1</degree-alter><degree-type>add</degree-type></degree></harmony>
<harmony><root><root-step>A</root-step></root><kind>minor</kind><bass><bass-step>E</bass-step></bass><offset>4</offset></harmony>
<harmony><function>V</function><kind>major</kind></harmony>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>8</duration></note></measure></part></score-partwise>"#;
        let s = lesen(x, 0).unwrap();
        assert!(s.text().contains("\"C7b9\" \"Am/E\"@2 c4/1"), "{}", s.text());
        assert_eq!(s.anweisungen.len(), 2);
    }

    #[test]
    fn gabeln_als_wedge() {
        let s = stueck("!p !cresc c4/4 d !f e f | !dim@1 g/2 a !end | !cresc b/2 !dim c5/2 | staff=2 !cresc c3/1 | d/2 !end e/2 | f/1 |");
        let x = schreiben(&s);
        assert_eq!(x.matches("<wedge type=\"stop\"/>").count(), 5, "{}", x);
        // an derselben Stelle erst das Ende, dann der Anfang
        let eins = schreiben(&stueck("!cresc b4/2 !dim c5/2 | d/1 |"));
        let arten: Vec<&str> = eins.split("<wedge type=\"").skip(1).map(|w| w.split('"').next().unwrap()).collect();
        assert_eq!(arten, ["crescendo", "stop", "diminuendo", "stop"]);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.anweisungen, s.anweisungen);
        assert_eq!(schreiben(&z), x);
    }

    #[test]
    fn verzierungen_in_musicxml() {
        let s = stueck("c5/4-1 <c4 e g>/4-arp-5-3-1 d5/2-tr-. | <c4 e>/1-2 |");
        let x = schreiben(&s);
        assert_eq!((x.matches("<arpeggiate/>").count(), x.matches("<trill-mark/>").count(), x.matches("<fingering>").count()), (3, 1, 5));
        assert_eq!(lesen(&x, 0).unwrap().stimmen, s.stimmen);
        // von oben geschrieben (fremde Datei): der Finger bleibt an seinem Ton
        let note = |c: &str, s: &str, f: i32| format!("<note>{}<pitch><step>{}</step><octave>4</octave></pitch><duration>4</duration><notations><technical><fingering>{}</fingering></technical></notations></note>", c, s, f);
        let x = format!("<score-partwise><part-list/><part id=\"P1\"><measure number=\"1\"><attributes><divisions>1</divisions></attributes>{}{}{}</measure></part></score-partwise>",
            note("", "G", 5), note("<chord/>", "C", 1), note("<chord/>", "E", 3));
        assert_eq!(lesen(&x, 0).unwrap().stimmen[0][0].finger, vec![1, 3, 5]);
    }

    #[test]
    fn oktavierung_und_pedal_in_musicxml() {
        let s = stueck("8va c6/4 d 15mb e3 f loco | 8vb g3/1 | staff=2 ped c3/4 d ped e pedoff f | ped g/1 |");
        let x = schreiben(&s);
        assert!(x.contains("<octave-shift type=\"down\" size=\"8\"/>") && x.contains("<octave-shift type=\"up\" size=\"15\"/>"), "{}", x);
        // die Toene stehen darin, wie sie klingen
        assert!(x.contains("<octave>6</octave>"));
        assert_eq!((x.matches("<pedal type=\"start\"").count(), x.matches("<pedal type=\"stop\"").count()), (3, 3));
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.oktaven(0), s.oktaven(0));
        assert_eq!(z.pedale(1), s.pedale(1));
        assert_eq!(schreiben(&z), x);
        assert!(!z.anweisungen.contains_key(&(0, 8 * PPQ)), "das Ende am Schluss ergibt sich");
    }

    #[test]
    fn auftakt_ueber_musicxml() {
        let s = stueck("time=3/4 partial=1/4 |: g4/4 | c5/4 d e | c5/2 :| partial=1/4 a4/4 | b4/2. | c5/2 |");
        let x = schreiben(&s);
        assert!(x.contains("<measure number=\"0\" implicit=\"yes\">"), "{}", x);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
    }

    #[test]
    fn tempo_und_texte_ueber_musicxml() {
        let s = stueck("tempo=120 c4/1 | mark=\"B\" tempo=60 above=\"rit. & <\" d/1 | below=\"dolce\"@1 tempo=90@2 e/1 |");
        let z = lesen(&schreiben(&s), 0).unwrap();
        assert_eq!(z.text(), s.text());
        // Der Schlag bleibt stehen, auch die Viertel am Anfang.
        for t in ["tempo=4.=60 c4/1 | tempo=8=90 d/1 |", "tempo=4=90 c4/1 |", "tempo=90 c4/1 |", "tempo=90 c4/1 | tempo=4.=60 d |"] {
            let s = stueck(t);
            assert_eq!(lesen(&schreiben(&s), 0).unwrap().text(), s.text());
        }
        // Vorzeichen zur Vorsicht
        let s = stueck("key=G f#5/4 f#5! f5? fn5 | {grace f#5?/8 } g/1 |");
        assert_eq!(lesen(&schreiben(&s), 0).unwrap().text(), s.text());
        // Die Woerter zu einem Sprung sind kein Text.
        let s = stueck("c4/1 | d/1 | fine e/1 | dc");
        let z = lesen(&schreiben(&s), 0).unwrap();
        assert!(z.anweisungen.is_empty(), "{:?}", z.anweisungen);
    }

    #[test]
    fn schluessel_und_schlagzeug_ueber_musicxml() {
        let s = stueck("clef=tenor c4/1 | clef=treble8vb c4/1 | clef=bass8vb c3/1 | clef=treble8va c5/1 |");
        let x = schreiben(&s);
        assert_eq!((x.matches("<line>4</line>").count(), x.matches("<clef-octave-change>-1<").count(), x.matches("<clef-octave-change>1<").count()), (2, 2, 1));
        assert_eq!(lesen(&x, 0).unwrap().text(), s.text());
        // Schlagzeug: Lage, Kopf und Instrument
        let s = stueck("clef=percussion <bd hh>/4 sn/8 hho x75/4 rdb/4~ | rdb/1 |");
        let x = schreiben(&s);
        assert!(!x.contains("<pitch>"));
        assert!(x.contains("<instrument id=\"P1-I42\"/>") && x.contains("<midi-unpitched>43</midi-unpitched>"), "{}", x);
        assert!(x.contains("<notehead>circle-x</notehead>"));
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
        assert_eq!(z.ereignisse(), s.ereignisse());
        // Ohne Instrument gilt, was an der Lage mit diesem Kopf steht.
        let ohne: String = x.lines().filter(|l| !l.contains("<instrument id")).collect::<Vec<_>>().join("\n");
        assert_eq!(lesen(&ohne, 0).unwrap().text(), s.text().replace("x75", "ss"));
    }

    #[test]
    fn mehrtaktpausen_ueber_musicxml() {
        let s = stueck("multirest=on c5/1 | R | R | R | d/1 |");
        let x = schreiben(&s);
        assert_eq!(x.matches("<multiple-rest>3</multiple-rest>").count(), 1);
        let z = lesen(&x, 0).unwrap();
        assert_eq!(z.text(), s.text());
        assert!(s.text().contains(" multirest=on"));
        assert!(z.mehrtaktpausen && !lesen(&schreiben(&stueck("R | R |")), 0).unwrap().mehrtaktpausen);
    }

    #[test]
    fn alle_verzierungen_ueber_musicxml() {
        let s = stueck("c4/4-trem2 d-tr-up e-wedge-mordent f-prall-down | g/4-turn a-iturn b-trem1 c5-gliss | d/4-breath e-caesura f/2-trem3 |");
        let x = schreiben(&s);
        assert!(x.contains("<tremolo type=\"single\">3</tremolo>") && x.contains("<slide type=\"stop\" number=\"1\"/>"), "{}", x);
        assert_eq!(lesen(&x, 0).unwrap().stimmen, s.stimmen);
        assert!(!schreiben(&stueck("c4/2-gliss r |")).contains("<slide"));
        // Das Wort „start" eines Tremolos zwischen zwei Noten ist keins an der Note.
        let z = lesen(&x.replace("type=\"single\">3", "type=\"start\">3"), 0).unwrap();
        assert_eq!(z.stimmen[0].last().unwrap().artikel, 0);
    }

    #[test]
    fn tremolo_zwischen_zwei_noten_ueber_musicxml() {
        let s = stueck("{trem3 c4/2 <e g> } {3 c4/4 d e } |");
        let x = schreiben(&s);
        assert!(x.contains("<tremolo type=\"start\">3</tremolo>") && x.contains("<tremolo type=\"stop\">3</tremolo>"), "{}", x);
        assert_eq!(x.matches("<tuplet type=\"start\"").count(), 1);
        assert_eq!(lesen(&x, 0).unwrap().text(), s.text());
    }
}
