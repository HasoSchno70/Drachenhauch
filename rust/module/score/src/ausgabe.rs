//! Ein Stück für andere Programme: als MIDI-Datei (`.mid`) zum Hören und als
//! Bild (`.svg`) für Textverarbeitung und Web.

use crate::modell::{Schluessel, Stueck, GANZE, MAX_STIMMEN, PPQ};
use crate::musicxml::xml_text;
use crate::satz::Satz;
use std::collections::BTreeSet;

/// Ticks je Viertel in der Datei.
const TEILUNG: i64 = 480;

/// Eine Spur: Ereignisse (Tick, Rang, Bytes); gleichzeitig geht der kleinere
/// Rang vor -- ein Ton endet, bevor der nächste beginnt.
#[derive(Default)]
struct Spur(Vec<(i64, u8, Vec<u8>)>);

impl Spur {
    fn dazu(&mut self, tick: i64, rang: u8, bytes: &[u8]) { self.0.push((tick, rang, bytes.to_vec())); }
    fn meta(&mut self, tick: i64, art: u8, inhalt: &[u8]) {
        let mut b = vec![0xFF, art];
        zahl_variabel(&mut b, inhalt.len() as u32);
        b.extend(inhalt);
        self.dazu(tick, 0, &b);
    }
    fn schreiben(mut self, aus: &mut Vec<u8>) {
        self.0.sort_by_key(|e| (e.0, e.1));
        let mut b = Vec::new();
        let mut vorher = 0;
        for (tick, _, bytes) in self.0 {
            zahl_variabel(&mut b, (tick - vorher) as u32);
            b.extend(bytes);
            vorher = tick;
        }
        b.extend([0, 0xFF, 0x2F, 0]);
        aus.extend(b"MTrk");
        aus.extend((b.len() as u32).to_be_bytes());
        aus.extend(b);
    }
}

/// MIDIs Zahlen zu 7 Bit.
fn zahl_variabel(aus: &mut Vec<u8>, n: u32) {
    for k in (1..5).rev() { if n >> (7 * k) > 0 { aus.push((n >> (7 * k)) as u8 | 0x80); } }
    aus.push(n as u8 & 0x7F);
}

/// Die MIDI-Datei: vorn eine Spur mit Titel, Taktarten, Tonarten und Tempi,
/// dann je Instrument eine mit seinem Klang; Schlagzeug auf Kanal 10.
pub fn midi(st: &Stueck) -> Vec<u8> {
    let tick = |t: i64| t * TEILUNG / PPQ;
    let mut vorn = Spur::default();
    if !st.angaben[0].is_empty() { vorn.meta(0, 3, st.angaben[0].as_bytes()); }
    let takte = st.takte_bis(st.laenge());
    let (mut taktart, mut tonart) = (None, None);
    for (von, bis, ab) in st.ablauf() {
        for t in takte.iter().filter(|t| t.start >= von && t.start < bis.max(von + 1)) {
            let wo = tick(ab + t.start - von);
            // Ein Takt mit eigener Länge (Auftakt, Kadenz) nennt sie als Taktart.
            let (z, n) = st.taktart_an(t.start);
            let eigene = [4, 8, 16, 32, 64].into_iter().filter(|n| t.laenge * n % GANZE == 0).map(|n| (t.laenge * n / GANZE, n)).find(|q| q.0 < 256);
            let (z, n) = if t.laenge == GANZE * z / n { (z, n) } else { eigene.unwrap_or((z, n)) };
            if taktart.replace((z, n)) != Some((z, n)) { vorn.meta(wo, 0x58, &[z as u8, n.ilog2() as u8, 24, 8]); }
            let k = st.tonart_klingend(t.start);
            if tonart.replace(k) != Some(k) { vorn.meta(wo, 0x59, &[k as i8 as u8, 0]); }
        }
    }
    for (ab, tempo) in st.tempi() {
        vorn.meta(tick(ab), 0x51, &((60_000_000.0 / tempo).round() as u32).to_be_bytes()[1..]);
    }
    let instrumente = st.instrumente();
    let mut spuren = vec![vorn];
    // (mischt eins, bekommen alle den Regler -- ohne nähme ein Leser die Vorgabe von General MIDI, 100 von 127)
    let gemischt = instrumente.iter().any(|i| st.lautstaerke_von(i) != 100);
    for (i, ins) in instrumente.iter().enumerate() {
        let mut s = Spur::default();
        if !ins.name.name.is_empty() { s.meta(0, 3, ins.name.name.as_bytes()); }
        let kanal = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15][i % 15];
        s.dazu(0, 1, &[0xC0 | kanal, st.programm_von(ins).clamp(1, 128) as u8 - 1]);
        // Lautstärke (Regler 7, 100 Prozent = 127) und Platz (Regler 10, Mitte 64), auch für die Trommeln
        let (laut, platz) = (st.lautstaerke_von(ins) as i64, st.panorama_von(ins) as i64);
        let trommeln = ins.systeme.clone().any(|y| st.schluessel.get(y) == Some(&Schluessel::Schlagzeug));
        for k in std::iter::once(kanal).chain(trommeln.then_some(9)) {
            if gemischt { s.dazu(0, 1, &[0xB0 | k, 7, ((laut * 127 + 50) / 100) as u8]); }
            if platz != 0 { s.dazu(0, 1, &[0xB0 | k, 10, (64.0 + (platz * if platz < 0 { 64 } else { 63 }) as f64 / 100.0).round().clamp(0.0, 127.0) as u8]); }
        }
        spuren.push(s);
    }
    for [beat, dauer, ton, staerke, stimme] in st.ereignisse() {
        let system = stimme as usize / MAX_STIMMEN;
        let Some(i) = instrumente.iter().position(|i| i.systeme.contains(&system)) else { continue };
        let trommel = st.schluessel.get(system) == Some(&Schluessel::Schlagzeug);
        let kanal = if trommel { 9 } else { [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15][i % 15] };
        let (an, aus) = ((beat * TEILUNG as f64).round() as i64, ((beat + dauer) * TEILUNG as f64).round() as i64);
        let ton = ton as u8 & 0x7F;
        spuren[i + 1].dazu(an, 3, &[0x90 | kanal, ton, (staerke as u8).clamp(1, 127)]);
        spuren[i + 1].dazu(aus.max(an + 1), 2, &[0x80 | kanal, ton, 64]);
    }
    let mut aus = b"MThd\0\0\0\x06\0\x01".to_vec();
    aus.extend((spuren.len() as u16).to_be_bytes());
    aus.extend((TEILUNG as u16).to_be_bytes());
    for s in spuren { s.schreiben(&mut aus); }
    aus
}

/// Der Satz als SVG, ein Linienabstand 1.75 mm: alles untereinander oder eine
/// Seite (ab 0) von `seite` Linienabständen Höhe.
pub fn svg(satz: &Satz, breite: f64, seite: f64, nr: Option<usize>) -> String {
    const MM: f64 = 1.75;
    const RAND: f64 = 1.0;
    let (oben, hoehe) = match nr { Some(n) if seite > 0.0 => (n as f64 * seite, seite), _ => (0.0, satz.hoehe) };
    let da = |y: f64| nr.is_none() || seite <= 0.0 || (y / seite).floor() == nr.unwrap_or(0) as f64;
    let z = |x: f64| crate::modell::zahl((x * 1000.0).round() / 1000.0);
    let y = |y: f64| z(y - oben);
    let mut x = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"{} {} {} {}\">\n",
        z((breite + 2.0 * RAND) * MM), z((hoehe + 2.0 * RAND) * MM), z(-RAND), z(-RAND), z(breite + 2.0 * RAND), z(hoehe + 2.0 * RAND));
    // Musikzeichen als Umrisse, jedes einmal: das Bild braucht keine Notenschrift.
    let zeichen: Vec<&[f64; 5]> = satz.glyphen.iter().filter(|g| da(g[2] + if g[4] == 0.0 { 0.777 * g[3] } else { 0.0 })).collect();
    let arten: BTreeSet<u32> = zeichen.iter().filter(|g| g[4] == 0.0).map(|g| g[0] as u32).collect();
    x.push_str("<defs>\n");
    for c in arten {
        if let Some(p) = crate::umriss::pfad(c) { x.push_str(&format!("<path id=\"z{:x}\" d=\"{}\"/>\n", c, p)); }
    }
    x.push_str("</defs>\n<g stroke=\"#000\">\n");
    for l in satz.linien.iter().filter(|l| da(l[1])) {
        x.push_str(&format!("<path d=\"M{} {}L{} {}\" stroke-width=\"{}\"/>\n", z(l[0]), y(l[1]), z(l[2]), y(l[3]), z(l[4])));
    }
    // (der feine Rand schließt die Fugen zwischen den Dreiecken)
    x.push_str("</g>\n<g stroke=\"#000\" stroke-width=\"0.02\" stroke-linejoin=\"round\">\n");
    for d in satz.dreiecke.iter().filter(|d| da(d[1])) {
        x.push_str(&format!("<path d=\"M{} {}L{} {}L{} {}Z\"/>\n", z(d[0]), y(d[1]), z(d[2]), y(d[3]), z(d[4]), y(d[5])));
    }
    x.push_str("</g>\n");
    for g in zeichen {
        let (gx, gy, h) = (g[1], g[2], g[3]);
        if g[4] == 0.0 {
            x.push_str(&format!("<use href=\"#z{:x}\" transform=\"translate({} {}) scale({})\"/>\n", g[0] as u32, z(gx), y(gy), z(h)));
            continue;
        }
        // Ziffern mittig und h hoch, Wörter auf ihrer Grundlinie (Größe wie LOADFONT)
        let (text, gy, groesse, anker, art) = if g[4] == 1.0 {
            (char::from_u32(g[0] as u32).unwrap_or(' ').to_string(), gy + h / 2.0, h / 0.73, "middle", " font-weight=\"bold\"")
        } else {
            let anker = match g[4] as i64 { 2 => "end", 4 | 6 => "start", _ => "middle" };
            (satz.woerter[g[0] as usize].clone(), gy, h / 1.164, anker, if g[4] >= 5.0 { "" } else { " font-weight=\"bold\" font-style=\"italic\"" })
        };
        x.push_str(&format!("<text x=\"{}\" y=\"{}\" font-size=\"{}\" text-anchor=\"{}\" font-family=\"DejaVu Serif, Georgia, serif\"{}>{}</text>\n",
            z(gx), y(gy), z(groesse), anker, art, xml_text(&text)));
    }
    x.push_str("</svg>\n");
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

    /// Die Spuren einer Datei: je Ereignis (Tick, Bytes).
    fn spuren(b: &[u8]) -> Vec<Vec<(i64, Vec<u8>)>> {
        assert_eq!((&b[..4], b[9], &b[12..14]), (&b"MThd"[..], 1, &480u16.to_be_bytes()[..]));
        let mut aus = Vec::new();
        let mut i = 14;
        while i < b.len() {
            assert_eq!(&b[i..i + 4], b"MTrk");
            let ende = i + 8 + u32::from_be_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
            i += 8;
            let (mut spur, mut tick) = (Vec::new(), 0);
            while i < ende {
                let lesen = |i: &mut usize| { let mut n = 0i64; loop { let c = b[*i]; *i += 1; n = n << 7 | (c & 0x7F) as i64; if c < 0x80 { return n; } } };
                tick += lesen(&mut i);
                let von = i;
                match b[i] {
                    0xFF => { i += 2; let n = lesen(&mut i); i += n as usize; }
                    c if c >> 4 == 0xC => i += 2,
                    _ => i += 3,
                }
                spur.push((tick, b[von..i].to_vec()));
            }
            assert_eq!((i, spur.pop().unwrap().1), (ende, vec![0xFF, 0x2F, 0]));
            aus.push(spur);
        }
        assert_eq!(aus.len(), b[11] as usize);
        aus
    }

    #[test]
    fn midi_mit_tempo_taktart_und_klang() {
        let s = spuren(&midi(&stueck("title=\"Lied\" time=3/4 key=D tempo=4.=80 part=\"Geige\" program=41 |: !f d5/4 d d :| time=4/4 key=Eb tempo=60 g/1 | staff=2 clef=percussion part=\"Trommel\" bd/2. | bd/1 |")));
        assert_eq!(s.len(), 3);
        let m = |t: i64, b: &[u8]| (t, b.to_vec());
        assert_eq!(s[0], [
            m(0, b"\xFF\x03\x04Lied"), m(0, &[0xFF, 0x58, 4, 3, 2, 24, 8]), m(0, &[0xFF, 0x59, 2, 2, 0]), m(0, &[0xFF, 0x51, 3, 0x07, 0xA1, 0x20]),
            m(2880, &[0xFF, 0x58, 4, 4, 2, 24, 8]), m(2880, &[0xFF, 0x59, 2, 0xFD, 0]), m(2880, &[0xFF, 0x51, 3, 0x0F, 0x42, 0x40]),
        ]);
        // Derselbe Ton zweimal: der erste endet, bevor der zweite beginnt.
        assert_eq!(s[1][..5], [m(0, b"\xFF\x03\x05Geige"), m(0, &[0xC0, 40]), m(0, &[0x90, 74, 96]), m(480, &[0x80, 74, 64]), m(480, &[0x90, 74, 96])]);
        assert_eq!(s[1].len(), 2 + 2 * 7);
        assert_eq!(s[2][2], m(0, &[0x99, 36, 80]));
        // Ein langes Stück braucht lange Zahlen; leer geht auch.
        let lang = spuren(&midi(&stueck(&format!("{} c4/1 |", "r/1 | ".repeat(300)))));
        assert_eq!(lang[1][1].0, 300 * 4 * 480);
        assert_eq!(spuren(&midi(&Stueck::neu())).len(), 2);
    }

    #[test]
    fn midi_klingt_in_c() {
        // geschrieben für die Klarinette in B: klingt eine Sekunde tiefer
        let s = spuren(&midi(&stueck("written=on key=D part=\"Klar.\" transpose=-2 d5/1 |")));
        assert!(s[0].contains(&(0, vec![0xFF, 0x59, 2, 0, 0])), "{:?}", s[0]);
        assert_eq!(s[1][2].1[1], 72);
    }

    #[test]
    fn svg_mit_allem() {
        let st = stueck("title=\"A & B\" time=3/4 tempo=90 c5/8 d e f \"Am\" g/4~ | g/2. lyrics=\"la\" | break c4/2. |");
        let s = crate::satz::setzen_seiten(&st, 40.0, 20.0);
        let x = svg(&s, 40.0, 20.0, None);
        assert!(x.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"73.5mm\"") && x.ends_with("</svg>\n"), "{}", &x[..200]);
        assert_eq!(x.matches("<use ").count(), s.glyphen.iter().filter(|g| g[4] == 0.0).count());
        assert_eq!(x.matches("<text ").count(), s.glyphen.iter().filter(|g| g[4] != 0.0).count());
        assert_eq!(x.matches(" id=\"z").count(), s.glyphen.iter().filter(|g| g[4] == 0.0).map(|g| g[0] as u32).collect::<BTreeSet<_>>().len());
        assert_eq!(x.matches("L").count() - x[..x.find("</defs>").unwrap()].matches("L").count(), s.linien.len() + 2 * s.dreiecke.len());
        assert!(x.contains(">A &amp; B</text>"));
        // Die Seiten zusammen sind das Ganze, jede ab ihrem eigenen Rand.
        assert_eq!(s.seiten, 2);
        let seiten: Vec<String> = (0..2).map(|n| svg(&s, 40.0, 20.0, Some(n))).collect();
        for t in ["<use ", "<text ", "Z\"/>\n"] {
            let defs = |x: &str| x[x.find("</defs>").unwrap()..].matches(t).count();
            assert_eq!(defs(&seiten[0]) + defs(&seiten[1]), defs(&x), "{}", t);
            assert!(t == "<text " || t == "Z\"/>\n" || defs(&seiten[1]) > 0);
        }
        assert!(seiten[1].contains("height=\"38.5mm\" viewBox=\"-1 -1 42 22\""));
        assert!(!seiten[1].contains("A &amp; B"));
        // (ein Zeichen gehört zu der Seite, auf der seine Linien liegen)
        assert_eq!(seiten.iter().map(|x| x.matches("#z1d11e").count()).collect::<Vec<_>>(), [1, 1]);
        let erste = |x: &str| { let i = x.find("<path d=\"M0 ").unwrap() + 12; x[i..x[i..].find('L').unwrap() + i].parse::<f64>().unwrap() };
        assert!(erste(&seiten[1]) < 19.0);
    }
}
