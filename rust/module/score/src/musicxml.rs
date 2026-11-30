//! MusicXML lesen und schreiben (`score-partwise`, auch gepackt als `.mxl`).
//!
//! Gelesen wird EINE Stimme: der gewählte `<part>`, darin das erste
//! System (`<staff>` 1) und die erste Stimme (`<voice>`), die vorkommt --
//! mit Akkorden, Haltebögen, Pausen, Dynamik, Tempo, Takt, Tonart und
//! Schlüssel. Was das Modell noch nicht kennt (Triolen, Wechsel von Takt
//! oder Tonart mitten im Stück), ist ein Fehler mit Taktnummer, kein stilles
//! Weglassen. Geschrieben wird MusicXML 4.0 mit einer Stimme.
//!
//! Der XML-Leser ist klein und eigen: MusicXML braucht nur Elemente,
//! Attribute, Text und die fünf Entitäten -- keine Namensräume, kein Schema.

use crate::modell::{zahl, Ergebnis, Kopf, Schluessel, Stueck, Ton, GANZE, KUERZESTE, PPQ, STAERKEN};
use crate::satz;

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
    let w = parsen(text)?;
    let namen: Vec<(String, String)> = w.kind("part-list").map(|l| l.alle("score-part")
        .map(|p| (p.attr("id").unwrap_or("").to_string(), p.text_von("part-name").unwrap_or("").to_string())).collect())
        .unwrap_or_default();
    Ok(w.alle("part").map(|p| {
        let id = p.attr("id").unwrap_or("");
        namen.iter().find(|(i, _)| i == id).map(|(_, n)| n.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string())
    }).collect())
}

/// Ein Stück aus MusicXML: der Teil `teil` (ab 0).
pub fn lesen(text: &str, teil: usize) -> Ergebnis<Stueck> {
    let w = parsen(text)?;
    match w.name.as_str() {
        "score-partwise" => {}
        "score-timewise" => return Err("MusicXML: nur score-partwise, nicht score-timewise".into()),
        n => return Err(format!("kein MusicXML (das Wurzelelement heisst <{}>)", n)),
    }
    let teile: Vec<&Knoten> = w.alle("part").collect();
    if teile.is_empty() { return Err("MusicXML ohne <part>".into()); }
    let part = teile.get(teil).ok_or_else(|| format!("MusicXML hat {} Teile (part), keinen mit der Nummer {}", teile.len(), teil))?;
    let mut st = Stueck::neu();
    let mut teilung = 1.0f64;
    let mut stimme: Option<String> = None;
    let takte: Vec<&Knoten> = part.alle("measure").collect();
    for (mi, m) in takte.iter().enumerate() {
        let nr = m.attr("number").map(str::to_string).unwrap_or_else(|| (mi + 1).to_string());
        let nr = nr.as_str();
        let mut im_takt = 0i64;
        // Ein <note> mit <chord/> gehört zur Note davor -- aber nur, wenn
        // die gelesen wurde (nicht übergangen als andere Stimme).
        let mut letzte_gelesen = false;
        for el in &m.kinder {
            match el.name.as_str() {
                "attributes" => attribute(&mut st, el, nr, &mut teilung)?,
                "direction" => richtung(&mut st, el, nr)?,
                "sound" => tempo_aus(&mut st, el, nr)?,
                "forward" => {
                    if el.text_von("voice").is_some_and(|v| Some(v) != stimme.as_deref()) { continue; }
                    if el.text_von("staff").is_some_and(|s| s != "1") { continue; }
                    let d = ticks(zahl_lesen(el, "duration", nr)?, teilung, nr)?;
                    st.hinzu(vec![], d);
                    im_takt += d;
                }
                "note" => {
                    let akkord = el.kind("chord").is_some();
                    if el.kind("grace").is_some() || el.kind("cue").is_some() {
                        if !akkord { letzte_gelesen = false; }
                        continue;
                    }
                    let v = el.text_von("voice").unwrap_or("1").to_string();
                    if stimme.is_none() { stimme = Some(v.clone()); }
                    let andere = Some(v.as_str()) != stimme.as_deref() || el.text_von("staff").is_some_and(|s| s != "1");
                    if andere {
                        if !akkord { letzte_gelesen = false; }
                        continue;
                    }
                    if akkord {
                        if !letzte_gelesen { continue; }
                        let k = kopf_lesen(el, nr)?.ok_or_else(|| format!("MusicXML Takt {}: eine Pause im Akkord", nr))?;
                        if !st.zum_letzten(k) {
                            return Err(format!("MusicXML Takt {}: <chord/> ohne Note davor", nr));
                        }
                        continue;
                    }
                    let d = ticks(zahl_lesen(el, "duration", nr)?, teilung, nr)?;
                    match kopf_lesen(el, nr)? {
                        Some(k) => st.hinzu(vec![k], d),
                        None => st.hinzu(vec![], d),
                    }
                    im_takt += d;
                    letzte_gelesen = true;
                }
                _ => {}
            }
        }
        let soll = st.takt_laenge();
        if im_takt > soll {
            return Err(format!("MusicXML Takt {}: {} Viertel in einem Takt von {} (mehrere Stimmen ohne <voice>?)",
                nr, crate::modell::viertel(im_takt), crate::modell::viertel(soll)));
        }
        // Ein kürzerer Takt (Auftakt, leere Stimme) wird aufgefüllt -- nur
        // der letzte darf kurz bleiben.
        if im_takt < soll && (mi + 1 < takte.len() || im_takt == 0) {
            st.hinzu(vec![], soll - im_takt);
        }
    }
    Ok(st)
}

/// Dauer in Teilungen -> Ticks, nur was sich schreiben lässt.
fn ticks(dauer: f64, teilung: f64, takt: &str) -> Ergebnis<i64> {
    let t = dauer * PPQ as f64 / teilung;
    let r = t.round();
    if dauer <= 0.0 || (t - r).abs() > 1e-6 || (r as i64) % KUERZESTE != 0 {
        return Err(format!("MusicXML Takt {}: eine Dauer von {}/{} Viertel laesst sich nicht schreiben (Triolen kann das Modul noch nicht)",
            takt, zahl(dauer), zahl(teilung)));
    }
    Ok(r as i64)
}

fn kopf_lesen(el: &Knoten, takt: &str) -> Ergebnis<Option<Kopf>> {
    if el.kind("rest").is_some() { return Ok(None); }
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
    if alter.fract() != 0.0 || !(-2.0..=2.0).contains(&alter) {
        return Err(format!("MusicXML Takt {}: Vorzeichen {} (Vierteltoene kann das Modul nicht)", takt, zahl(alter)));
    }
    let oktave = zahl_lesen(p, "octave", takt)? as i32;
    // Ein Auflösungszeichen, das die Regeln nicht verlangen, steht in
    // MusicXML als Vorsichtszeichen.
    let vorsicht = el.kind("accidental").is_some_and(|a| a.attr("cautionary") == Some("yes") || a.attr("parentheses") == Some("yes"));
    let ton = Ton { stufe, alter: alter as i32, oktave, aufloesung: vorsicht && alter == 0.0 };
    if !(0..=127).contains(&ton.midi()) {
        return Err(format!("MusicXML Takt {}: Ton ausserhalb von MIDI 0 bis 127", takt));
    }
    let bogen = el.alle("tie").any(|t| t.attr("type") == Some("start"));
    Ok(Some(Kopf { ton, bogen }))
}

fn attribute(st: &mut Stueck, el: &Knoten, nr: &str, teilung: &mut f64) -> Ergebnis<()> {
    let anfang = st.elemente.is_empty();
    if let Some(d) = el.text_von("divisions") {
        *teilung = d.parse::<f64>().ok().filter(|x| *x > 0.0)
            .ok_or_else(|| format!("MusicXML Takt {}: <divisions> '{}'", nr, d))?;
    }
    if let Some(k) = el.kind("key") {
        if let Some(f) = k.text_von("fifths") {
            let f: i32 = f.parse().map_err(|_| format!("MusicXML Takt {}: <fifths> '{}'", nr, f))?;
            if !(-7..=7).contains(&f) { return Err(format!("MusicXML Takt {}: Tonart mit {} Vorzeichen", nr, f)); }
            if anfang { st.tonart = f; } else if f != st.tonart {
                return Err(format!("MusicXML Takt {}: Tonartwechsel -- kann das Modul noch nicht", nr));
            }
        }
    }
    if let Some(t) = el.kind("time") {
        let z = t.text_von("beats").unwrap_or("");
        let n = t.text_von("beat-type").unwrap_or("");
        let (z, n) = match (z.parse::<i64>(), n.parse::<i64>()) {
            (Ok(z), Ok(n)) => (z, n),
            _ => return Err(format!("MusicXML Takt {}: Taktart '{}/{}' kann das Modul nicht", nr, z, n)),
        };
        if anfang { st.takt_setzen(z, n).map_err(|e| format!("MusicXML Takt {}: {}", nr, e))?; }
        else if (z, n) != (st.zaehler, st.nenner) {
            return Err(format!("MusicXML Takt {}: Taktwechsel -- kann das Modul noch nicht", nr));
        }
    }
    if let Some(c) = el.alle("clef").find(|c| c.attr("number").is_none_or(|n| n == "1")) {
        let s = (c.text_von("sign").unwrap_or(""), c.text_von("line").unwrap_or(""));
        let neu = match s {
            ("G", "2") | ("G", "") => Schluessel::Violin,
            ("F", "4") | ("F", "") => Schluessel::Bass,
            ("C", "3") => Schluessel::Alt,
            (a, b) => return Err(format!("MusicXML Takt {}: Schluessel {}{} kann das Modul noch nicht", nr, a, b)),
        };
        if anfang { st.schluessel = neu; } else if neu != st.schluessel {
            return Err(format!("MusicXML Takt {}: Schluesselwechsel -- kann das Modul noch nicht", nr));
        }
    }
    Ok(())
}

/// Dynamik und Tempo aus `<direction>`.
fn richtung(st: &mut Stueck, el: &Knoten, nr: &str) -> Ergebnis<()> {
    let mut dyn_ = Vec::new();
    el.suche("dynamics", &mut dyn_);
    for d in dyn_ {
        for k in &d.kinder {
            if let Some((_, v)) = STAERKEN.iter().find(|(n, _)| *n == k.name) { st.staerke_setzen(*v); }
        }
    }
    let mut met = Vec::new();
    el.suche("metronome", &mut met);
    if let (Some(m), true) = (met.first(), st.elemente.is_empty()) {
        if let Some(pm) = m.text_von("per-minute").and_then(|x| x.parse::<f64>().ok()) {
            let faktor = match m.text_von("beat-unit").unwrap_or("quarter") {
                "whole" => 4.0, "half" => 2.0, "quarter" => 1.0, "eighth" => 0.5, "16th" => 0.25, _ => 1.0,
            } * if m.kind("beat-unit-dot").is_some() { 1.5 } else { 1.0 };
            st.tempo_setzen(pm * faktor).map_err(|e| format!("MusicXML Takt {}: {}", nr, e))?;
        }
    }
    if let Some(s) = el.kind("sound") { tempo_aus(st, s, nr)?; }
    Ok(())
}

/// `<sound tempo="96"/>` -- nur vor der ersten Note (ein Tempo je Stück).
fn tempo_aus(st: &mut Stueck, el: &Knoten, nr: &str) -> Ergebnis<()> {
    if !st.elemente.is_empty() { return Ok(()); }
    if let Some(t) = el.attr("tempo").and_then(|x| x.parse::<f64>().ok()) {
        st.tempo_setzen(t).map_err(|e| format!("MusicXML Takt {}: {}", nr, e))?;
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
    match alter { -2 => "flat-flat", -1 => "flat", 1 => "sharp", 2 => "double-sharp", _ => "natural" }
}

/// Das Stück als MusicXML 4.0 (`score-partwise`, eine Stimme). Noten über
/// den Taktstrich und nicht schreibbare Dauern stehen als übergebundene
/// Teile darin, wie im Satz.
pub fn schreiben(st: &Stueck) -> String {
    let mut teile = satz::teile(st);
    satz::vorzeichen(st, &mut teile);
    let tl = st.takt_laenge();
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n");
    x.push_str("<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n");
    x.push_str("<score-partwise version=\"4.0\">\n");
    x.push_str("  <identification>\n    <encoding>\n      <software>Drachenhauch score</software>\n    </encoding>\n  </identification>\n");
    x.push_str("  <part-list>\n    <score-part id=\"P1\">\n      <part-name>Musik</part-name>\n    </score-part>\n  </part-list>\n");
    x.push_str("  <part id=\"P1\">\n");
    let takte = teile.last().map(|t| (t.start / tl + 1) as usize).unwrap_or(1);
    for m in 0..takte {
        x.push_str(&format!("    <measure number=\"{}\">\n", m + 1));
        if m == 0 {
            let (zeichen, linie) = match st.schluessel { Schluessel::Violin => ("G", 2), Schluessel::Bass => ("F", 4), Schluessel::Alt => ("C", 3) };
            x.push_str(&format!(concat!(
                "      <attributes>\n        <divisions>{}</divisions>\n        <key>\n          <fifths>{}</fifths>\n        </key>\n",
                "        <time>\n          <beats>{}</beats>\n          <beat-type>{}</beat-type>\n        </time>\n",
                "        <clef>\n          <sign>{}</sign>\n          <line>{}</line>\n        </clef>\n      </attributes>\n"),
                PPQ, st.tonart, st.zaehler, st.nenner, zeichen, linie));
            x.push_str(&format!(concat!(
                "      <direction placement=\"above\">\n        <direction-type>\n          <metronome>\n",
                "            <beat-unit>quarter</beat-unit>\n            <per-minute>{0}</per-minute>\n          </metronome>\n",
                "        </direction-type>\n        <sound tempo=\"{0}\"/>\n      </direction>\n"), zahl(st.tempo)));
        }
        for t in teile.iter().filter(|t| (t.start / tl) as usize == m) {
            if let Some(v) = t.staerke {
                let name = STAERKEN.iter().find(|(_, s)| *s == v).map(|(n, _)| *n).unwrap_or("mf");
                x.push_str(&format!(concat!(
                    "      <direction placement=\"below\">\n        <direction-type>\n          <dynamics>\n            <{}/>\n",
                    "          </dynamics>\n        </direction-type>\n        <sound dynamics=\"{}\"/>\n      </direction>\n"),
                    name, zahl((v as f64 * 100.0 / 90.0 * 100.0).round() / 100.0)));
            }
            let punkte = "        <dot/>\n".repeat(t.punkte as usize);
            if t.pause() {
                if t.ganztakt {
                    x.push_str(&format!("      <note>\n        <rest measure=\"yes\"/>\n        <duration>{}</duration>\n        <voice>1</voice>\n      </note>\n", t.dauer));
                } else {
                    x.push_str(&format!("      <note>\n        <rest/>\n        <duration>{}</duration>\n        <voice>1</voice>\n        <type>{}</type>\n{}      </note>\n",
                        t.dauer, typ_name(t.wert), punkte));
                }
                continue;
            }
            for (i, k) in t.koepfe.iter().enumerate() {
                x.push_str("      <note>\n");
                if i > 0 { x.push_str("        <chord/>\n"); }
                x.push_str(&format!("        <pitch>\n          <step>{}</step>\n", ["C", "D", "E", "F", "G", "A", "B"][k.ton.stufe as usize]));
                if k.ton.alter != 0 { x.push_str(&format!("          <alter>{}</alter>\n", k.ton.alter)); }
                x.push_str(&format!("          <octave>{}</octave>\n        </pitch>\n        <duration>{}</duration>\n", k.ton.oktave, t.dauer));
                if k.fortsetzung { x.push_str("        <tie type=\"stop\"/>\n"); }
                if k.bogen { x.push_str("        <tie type=\"start\"/>\n"); }
                x.push_str(&format!("        <voice>1</voice>\n        <type>{}</type>\n{}", typ_name(t.wert), punkte));
                if let Some(v) = k.vorzeichen {
                    let vorsicht = if k.ton.aufloesung && k.ton.alter == 0 { " cautionary=\"yes\"" } else { "" };
                    x.push_str(&format!("        <accidental{}>{}</accidental>\n", vorsicht, vz_name(v)));
                }
                if k.fortsetzung || k.bogen {
                    x.push_str("        <notations>\n");
                    if k.fortsetzung { x.push_str("          <tied type=\"stop\"/>\n"); }
                    if k.bogen { x.push_str("          <tied type=\"start\"/>\n"); }
                    x.push_str("        </notations>\n");
                }
                x.push_str("      </note>\n");
            }
        }
        if m + 1 == takte {
            x.push_str("      <barline location=\"right\">\n        <bar-style>light-heavy</bar-style>\n      </barline>\n");
        }
        x.push_str("    </measure>\n");
    }
    x.push_str("  </part>\n</score-partwise>\n");
    x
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
    fn ueber_den_taktstrich_bleibt_was_erklingt() {
        let s = stueck("c4/2. <d4 f>/2 e4/4 g4/16 a/4.. b/2");
        let z = lesen(&schreiben(&s), 0).unwrap();
        assert_eq!(z.ereignisse(), s.ereignisse());
        // geteilt und gebunden statt einer Note
        assert!(z.elemente.len() > s.elemente.len());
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
        assert_eq!((s.zaehler, s.nenner, s.tonart, s.tempo), (3, 4, 1, 80.0));
        // Der Auftakt (ein Viertel) wird zum vollen Takt aufgefuellt.
        assert_eq!(s.text(), "time=3/4 key=G clef=treble tempo=80\nd4/4 r/2 | !f <g4~ b4>/4. g4/8 f4/4 | r/2. |\n");
        // Das fn ohne cautionary ist kein erzwungenes Zeichen: die Regeln
        // setzen es ohnehin (G-Dur hat fis).
        assert!(!s.elemente[4].koepfe[0].ton.aufloesung);
        let ev = s.ereignisse();
        assert_eq!(ev.iter().map(|e| e[2] as i32).collect::<Vec<_>>(), vec![62, 67, 71, 65]);
        assert_eq!(ev[1][1], 2.0); // g4 gebunden: 1.5 + 0.5
        assert_eq!(ev[1][3], 96.0); // forte
        let f = lesen(FREMD, 1).unwrap();
        assert_eq!(f.elemente.len(), 1);
        assert!(lesen(FREMD, 2).unwrap_err().contains("2 Teile"));
    }

    #[test]
    fn was_das_modul_noch_nicht_kann() {
        let triole = FREMD.replace("<divisions>2</divisions>", "<divisions>3</divisions>");
        assert!(lesen(&triole, 0).unwrap_err().contains("Triolen"));
        let wechsel = FREMD.replace("<measure number=\"2\">", "<measure number=\"2\"><attributes><key><fifths>2</fifths></key></attributes>");
        assert!(lesen(&wechsel, 0).unwrap_err().contains("Takt 2: Tonartwechsel"));
        assert!(lesen("<score-timewise/>", 0).unwrap_err().contains("score-timewise"));
        assert!(lesen("<html/>", 0).unwrap_err().contains("kein MusicXML"));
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
}
