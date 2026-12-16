//! Ton als MP3 und Opus speichern -- ein eigenes Modul (docs/eigene-module.md),
//! gebaut gegen die Schnittstelle `drachenhauch_modul`, nicht in die Laufzeit.
//!
//! ```basic
//! IMPORT "audioenc"
//! DIM e AS AUDIOENC = AUDIOENC_OPEN("kapitel.mp3", 16000)
//! AUDIOENC_SET_TAG(e, "title", "Das Hafenamt")
//! AUDIOENC_WRITE(e, pcm)          ' BUFFER: 16 Bit, Kanaele verschraenkt
//! AUDIOENC_CLOSE(e)
//! AUDIOENC_CONVERT("kapitel.wav", "kapitel.opus")
//! ```
//!
//! MP3: LAME (`mp3lame-encoder`, LGPL), Opus: libopus (`opusic-sys`, BSD) in
//! Ogg (`ogg`). Angaben: `tags.rs`, Raten fuer Opus: `umrechnen.rs`.

mod opus;
mod tags;
mod umrechnen;
mod wav;

use drachenhauch_modul::{art, befehl, doku, modul, Fehler, Ruf};
use mp3lame_encoder::{Bitrate, Builder, DualPcm, FlushGap, Mode, MonoPcm, Quality};
use std::fs::File;
use std::io::{BufWriter, Write};

const AUDIOENC: u32 = 0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Format { Mp3, Opus }

type Aus = BufWriter<File>;

enum Zustand {
    /// Noch nichts geschrieben: Angaben lassen sich noch setzen.
    Wartet(Aus),
    Mp3 { lame: mp3lame_encoder::Encoder, aus: Aus, werte: u64 },
    Opus(opus::Opus<Aus>),
    Zu,
}

struct Datei {
    format: Format,
    rate: u32,
    kanaele: usize,
    kbps: u32,
    serial: u32,
    angaben: Vec<(usize, String)>,
    z: Zustand,
}

fn format_von(pfad: &str) -> Option<Format> {
    let p = pfad.to_ascii_lowercase();
    if p.ends_with(".mp3") { Some(Format::Mp3) }
    else if p.ends_with(".opus") || p.ends_with(".ogg") { Some(Format::Opus) }
    else { None }
}

fn mp3_rate(kbps: u32) -> Option<Bitrate> {
    Some(match kbps {
        8 => Bitrate::Kbps8, 16 => Bitrate::Kbps16, 24 => Bitrate::Kbps24, 32 => Bitrate::Kbps32,
        40 => Bitrate::Kbps40, 48 => Bitrate::Kbps48, 64 => Bitrate::Kbps64, 80 => Bitrate::Kbps80,
        96 => Bitrate::Kbps96, 112 => Bitrate::Kbps112, 128 => Bitrate::Kbps128, 160 => Bitrate::Kbps160,
        192 => Bitrate::Kbps192, 224 => Bitrate::Kbps224, 256 => Bitrate::Kbps256, 320 => Bitrate::Kbps320,
        _ => return None,
    })
}

/// Vorgabe: fuer Sprache reicht das (MP3 64, Opus 32 je Kanal).
fn vorgabe_kbps(f: Format, kanaele: usize) -> u32 {
    match f { Format::Mp3 => 64 * kanaele as u32, Format::Opus => 32 * kanaele as u32 }
}

/// Eine feste Nummer fuer den Ogg-Strom: dieselbe Datei wird dieselbe.
fn serial_von(pfad: &str) -> u32 {
    let mut h: u32 = 0x811C9DC5;
    for b in pfad.bytes() { h = (h ^ b as u32).wrapping_mul(0x01000193); }
    h
}

impl Datei {
    /// Prueft alles und legt die Datei an.
    fn neu(pfad: &str, rate: i64, kanaele: i64, kbps: i64) -> Result<Datei, String> {
        let format = format_von(pfad).ok_or_else(|| format!("'{}': die Endung muss .mp3, .opus oder .ogg sein", pfad))?;
        if !(1..=2).contains(&kanaele) { return Err(format!("channels muss 1 oder 2 sein, nicht {}", kanaele)); }
        let kanaele = kanaele as usize;
        let hoechste = if format == Format::Mp3 { 48000 } else { 192000 };
        if !(8000..=hoechste).contains(&rate) {
            return Err(format!("rate muss zwischen 8000 und {} liegen, nicht {}", hoechste, rate));
        }
        let kbps = if kbps == 0 { vorgabe_kbps(format, kanaele) as i64 } else { kbps };
        match format {
            Format::Mp3 if kbps < 0 || mp3_rate(kbps as u32).is_none() =>
                return Err(format!("kbps {} gibt es bei MP3 nicht -- 8, 16, 24, 32, 40, 48, 64, 80, 96, 112, 128, 160, 192, 224, 256 oder 320", kbps)),
            Format::Opus if !(6..=510).contains(&kbps) =>
                return Err(format!("kbps muss bei Opus zwischen 6 und 510 liegen, nicht {}", kbps)),
            _ => {}
        }
        let f = File::create(pfad).map_err(|e| format!("'{}' laesst sich nicht anlegen ({})", pfad, e))?;
        Ok(Datei {
            format, rate: rate as u32, kanaele, kbps: kbps as u32,
            serial: serial_von(pfad),
            angaben: Vec::new(),
            z: Zustand::Wartet(BufWriter::new(f)),
        })
    }

    fn beginnen(&mut self) -> Result<(), String> {
        let z = std::mem::replace(&mut self.z, Zustand::Zu);
        self.z = match z {
            Zustand::Wartet(mut aus) => match self.format {
                Format::Mp3 => {
                    aus.write_all(&tags::id3(&self.angaben)).map_err(|e| e.to_string())?;
                    let mut b = Builder::new().ok_or("LAME startet nicht")?;
                    let bauen = |b: &mut Builder| -> Result<(), mp3lame_encoder::BuildError> {
                        b.set_num_channels(self.kanaele as u8)?;
                        b.set_sample_rate(self.rate)?;
                        b.set_brate(mp3_rate(self.kbps).unwrap())?;
                        b.set_mode(if self.kanaele == 1 { Mode::Mono } else { Mode::JointStereo })?;
                        b.set_quality(Quality::NearBest)?;
                        b.set_to_write_vbr_tag(false)?;
                        Ok(())
                    };
                    bauen(&mut b).map_err(|e| format!("LAME nimmt die Einstellung nicht ({:?})", e))?;
                    let lame = b.build().map_err(|e| format!("LAME nimmt {} kbps bei {} Hz nicht ({:?})", self.kbps, self.rate, e))?;
                    Zustand::Mp3 { lame, aus, werte: 0 }
                }
                Format::Opus => Zustand::Opus(opus::Opus::neu(aus, self.rate, self.kanaele, self.kbps, self.serial, &self.angaben)?),
            },
            anders => anders,
        };
        Ok(())
    }

    fn schreiben(&mut self, werte: &[i16]) -> Result<(), String> {
        if matches!(self.z, Zustand::Zu) { return Err("die Datei ist schon geschlossen".into()); }
        self.beginnen()?;
        match &mut self.z {
            Zustand::Mp3 { lame, aus, werte: n } => {
                let mut b = Vec::new();
                for teil in werte.chunks(8192 * self.kanaele) {
                    b.clear();
                    b.reserve(mp3lame_encoder::max_required_buffer_size(teil.len()));
                    let r = if self.kanaele == 1 {
                        lame.encode_to_vec(MonoPcm(teil), &mut b)
                    } else {
                        let links: Vec<i16> = teil.iter().step_by(2).copied().collect();
                        let rechts: Vec<i16> = teil.iter().skip(1).step_by(2).copied().collect();
                        lame.encode_to_vec(DualPcm { left: &links, right: &rechts }, &mut b)
                    };
                    r.map_err(|e| format!("LAME kodiert nicht ({:?})", e))?;
                    aus.write_all(&b).map_err(|e| e.to_string())?;
                }
                *n += (werte.len() / self.kanaele) as u64;
                Ok(())
            }
            Zustand::Opus(o) => o.schreiben(werte),
            _ => unreachable!(),
        }
    }

    fn schliessen(&mut self) -> Result<(), String> {
        if matches!(self.z, Zustand::Zu) { return Ok(()); }
        self.beginnen()?;
        let mut aus = match std::mem::replace(&mut self.z, Zustand::Zu) {
            Zustand::Mp3 { mut lame, mut aus, .. } => {
                let mut b = Vec::with_capacity(7200);
                lame.flush_to_vec::<FlushGap>(&mut b).map_err(|e| format!("LAME schliesst nicht ab ({:?})", e))?;
                aus.write_all(&b).map_err(|e| e.to_string())?;
                aus
            }
            Zustand::Opus(o) => o.ende()?,
            _ => unreachable!(),
        };
        aus.flush().map_err(|e| e.to_string())
    }

    fn sekunden(&self) -> f64 {
        match &self.z {
            Zustand::Mp3 { werte, .. } => *werte as f64 / self.rate as f64,
            Zustand::Opus(o) => o.sekunden(),
            _ => 0.0,
        }
    }
}

impl Drop for Datei {
    fn drop(&mut self) { let _ = self.schliessen(); }
}

fn werte_aus(b: &[u8], kanaele: usize) -> Result<Vec<i16>, String> {
    if b.len() % (2 * kanaele) != 0 {
        return Err(format!("pcm hat {} Bytes -- erwartet ein Vielfaches von {}: 16 Bit je Wert und Kanal", b.len(), 2 * kanaele));
    }
    Ok(b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect())
}

fn open(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?;
    let rate = r.ganz(1)?;
    let kanaele = r.ganz_oder(2, 1)?;
    let kbps = r.ganz_oder(3, 0)?;
    let d = Datei::neu(pfad, rate, kanaele, kbps).map_err(|e| r.fehler(&e))?;
    r.gib_handle(AUDIOENC, Box::new(d));
    Ok(())
}

fn set_tag(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?;
    let wert = r.text(2)?;
    let nr = tags::schluessel_nr(name)
        .ok_or_else(|| r.fehler(&format!("Angabe '{}' gibt es nicht -- erwartet {}", name, tags::schluessel_liste())))?;
    let d: &mut Datei = r.handle(0, AUDIOENC)?;
    if !matches!(d.z, Zustand::Wartet(_)) {
        return Err(r.fehler("Angaben gehen nur vor dem ersten AUDIOENC_WRITE"));
    }
    tags::setzen(&mut d.angaben, nr, wert);
    Ok(())
}

fn write(r: &mut Ruf) -> Result<(), Fehler> {
    let b = r.bytes(1)?;
    let d: &mut Datei = r.handle(0, AUDIOENC)?;
    let w = werte_aus(b, d.kanaele).map_err(|e| r.fehler(&e))?;
    d.schreiben(&w).map_err(|e| r.fehler(&e))
}

fn close(r: &mut Ruf) -> Result<(), Fehler> {
    let d: &mut Datei = r.handle(0, AUDIOENC)?;
    d.schliessen().map_err(|e| r.fehler(&e))
}

fn seconds(r: &mut Ruf) -> Result<(), Fehler> {
    let d: &mut Datei = r.handle(0, AUDIOENC)?;
    r.gib_zahl(d.sekunden());
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, AUDIOENC)?;
    Ok(())
}

fn umwandeln(quelle: &str, ziel: &str, kbps: i64) -> Result<(), String> {
    let b = std::fs::read(quelle).map_err(|e| format!("'{}' laesst sich nicht lesen ({})", quelle, e))?;
    let w = wav::lesen(&b).map_err(|e| format!("'{}': {}", quelle, e))?;
    let mut d = Datei::neu(ziel, w.rate as i64, w.kanaele as i64, kbps)?;
    d.schreiben(&w.werte)?;
    d.schliessen()
}

fn convert(r: &mut Ruf) -> Result<(), Fehler> {
    let quelle = r.text(0)?;
    let ziel = r.text(1)?;
    let kbps = r.ganz_oder(2, 0)?;
    umwandeln(quelle, ziel, kbps).map_err(|e| r.fehler(&e))
}

modul!("audioenc",
    befehle: [
        befehl!("AUDIOENC_OPEN", "AUDIOENC_OPEN(path: STRING, rate: INTEGER, channels: INTEGER = 1, kbps: INTEGER = 0) AS AUDIOENC", open),
        befehl!("AUDIOENC_SET_TAG", "AUDIOENC_SET_TAG(enc: AUDIOENC, key: STRING, value: STRING)", set_tag),
        befehl!("AUDIOENC_WRITE", "AUDIOENC_WRITE(enc: AUDIOENC, pcm: BUFFER)", write),
        befehl!("AUDIOENC_SECONDS", "AUDIOENC_SECONDS(enc: AUDIOENC) AS FLOAT", seconds),
        befehl!("AUDIOENC_CLOSE", "AUDIOENC_CLOSE(enc: AUDIOENC)", close),
        befehl!("AUDIOENC_FREE", "AUDIOENC_FREE(enc: AUDIOENC)", free),
        befehl!("AUDIOENC_CONVERT", "AUDIOENC_CONVERT(source: STRING, target: STRING, kbps: INTEGER = 0)", convert),
    ],
    arten: [art!("AUDIOENC", "AUDIOENC_FREE", Datei)]);

doku!(
    befehle: [
        ("AUDIOENC_OPEN", "legt eine MP3- oder Opus-Datei an (nach der Endung), für Ton mit dieser Rate und so vielen Kanälen", "creates an MP3 or Opus file (by its extension) for sound at this rate with this many channels"),
        ("AUDIOENC_SET_TAG", "eine Angabe: title, artist, album, albumartist, track, year, genre, comment -- vor dem ersten Schreiben", "a tag: title, artist, album, albumartist, track, year, genre, comment -- before the first write"),
        ("AUDIOENC_WRITE", "hängt Ton an: ein BUFFER mit 16-Bit-Werten, bei zwei Kanälen abwechselnd", "appends sound: a BUFFER of 16-bit samples, interleaved for two channels"),
        ("AUDIOENC_SECONDS", "wie viele Sekunden schon geschrieben sind", "how many seconds have been written"),
        ("AUDIOENC_CLOSE", "schreibt den Rest und schließt die Datei", "writes the rest and closes the file"),
        ("AUDIOENC_FREE", "gibt den Kodierer frei; eine offene Datei wird vorher geschlossen", "frees the encoder; an open file is closed first"),
        ("AUDIOENC_CONVERT", "wandelt eine WAV-Datei in MP3 oder Opus", "converts a WAV file to MP3 or Opus"),
    ],
    meldungen: [
        ("die Datei ist schon geschlossen", "the file is already closed"),
        ("Angaben gehen nur vor dem ersten AUDIOENC_WRITE", "tags can only be set before the first AUDIOENC_WRITE"),
        ("'{}': die Endung muss .mp3, .opus oder .ogg sein", "'{}': the extension must be .mp3, .opus or .ogg"),
        ("channels muss 1 oder 2 sein, nicht {}", "channels must be 1 or 2, not {}"),
        ("rate muss zwischen 8000 und {} liegen, nicht {}", "rate must be between 8000 and {}, not {}"),
        ("kbps {} gibt es bei MP3 nicht -- {}", "there is no kbps {} for MP3 -- {}"),
        ("kbps muss bei Opus zwischen 6 und 510 liegen, nicht {}", "kbps must be between 6 and 510 for Opus, not {}"),
        ("'{}' laesst sich nicht anlegen ({})", "cannot create '{}' ({})"),
        ("'{}' laesst sich nicht lesen ({})", "cannot read '{}' ({})"),
        ("Angabe '{}' gibt es nicht -- erwartet {}", "there is no tag '{}' -- expected {}"),
        ("pcm hat {} Bytes -- erwartet ein Vielfaches von {}: 16 Bit je Wert und Kanal", "pcm has {} bytes -- expected a multiple of {}: 16 bits per sample and channel"),
        ("'{}': keine WAV-Datei", "'{}': not a WAV file"),
        ("'{}': ohne Daten", "'{}': no data"),
        ("'{}': die Form steht hinter den Daten", "'{}': the format comes after the data"),
        ("'{}': Art {} mit {} Bit kann es nicht lesen (nur PCM mit 8, 16, 24, 32 Bit oder 32-Bit-Gleitkomma)", "'{}': cannot read format {} with {} bits (only PCM with 8, 16, 24, 32 bits or 32-bit float)"),
        ("LAME nimmt {} kbps bei {} Hz nicht ({})", "LAME does not take {} kbps at {} Hz ({})"),
    ]);

#[cfg(test)]
mod tests {
    use super::*;

    fn ton(rate: u32, sekunden: f64, kan: usize) -> Vec<i16> {
        let n = (rate as f64 * sekunden) as usize;
        (0..n).flat_map(|i| {
            let v = ((2.0 * std::f64::consts::PI * 440.0 * i as f64 / rate as f64).sin() * 12000.0) as i16;
            std::iter::repeat(v).take(kan)
        }).collect()
    }

    fn ordner() -> std::path::PathBuf {
        let o = std::env::temp_dir().join(format!("audioenc-test-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        o
    }

    /// Die MP3-Rahmen hinter dem ID3-Kopf: (Bitrate kbps, Rate, Abtastwerte je Rahmen).
    fn rahmen(b: &[u8]) -> Vec<(u32, u32, u32)> {
        let mut pos = if &b[..3] == b"ID3" {
            10 + ((b[6] as usize) << 21 | (b[7] as usize) << 14 | (b[8] as usize) << 7 | b[9] as usize)
        } else { 0 };
        let mut aus = Vec::new();
        while pos + 4 <= b.len() {
            let h = u32::from_be_bytes([b[pos], b[pos + 1], b[pos + 2], b[pos + 3]]);
            assert_eq!(h >> 21, 0x7FF, "kein Rahmen bei {pos}");
            let ver = (h >> 19) & 3; // 3 = MPEG-1, 2 = MPEG-2, 0 = MPEG-2.5
            let bi = ((h >> 12) & 15) as usize;
            let ri = ((h >> 10) & 3) as usize;
            let polster = ((h >> 9) & 1) as usize;
            let (kbps, rate, je) = if ver == 3 {
                ([0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320][bi], [44100, 48000, 32000][ri], 1152)
            } else {
                let r = [22050, 24000, 16000][ri];
                ([0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160][bi], if ver == 0 { r / 2 } else { r }, 576)
            };
            let laenge = if ver == 3 { 144 * kbps * 1000 / rate } else { 72 * kbps * 1000 / rate } as usize + polster;
            aus.push((kbps, rate, je));
            pos += laenge;
        }
        assert_eq!(pos, b.len());
        aus
    }

    #[test]
    fn mp3_mit_angaben() {
        let p = ordner().join("a.mp3");
        let pfad = p.to_str().unwrap();
        let mut d = Datei::neu(pfad, 16000, 1, 0).unwrap();
        tags::setzen(&mut d.angaben, 0, "Über den Nebel");
        tags::setzen(&mut d.angaben, 4, "3");
        d.schreiben(&ton(16000, 1.0, 1)).unwrap();
        assert_eq!(d.sekunden(), 1.0);
        d.schliessen().unwrap();
        d.schliessen().unwrap();
        assert!(d.schreiben(&[0]).is_err());
        let b = std::fs::read(&p).unwrap();
        assert_eq!(&b[..3], b"ID3");
        let r = rahmen(&b);
        assert!(r.iter().all(|f| *f == (64, 16000, 576)), "{:?}", &r[..3]);
        let n: u32 = r.iter().map(|f| f.2).sum();
        assert!((16000..=16000 + 3 * 576).contains(&n), "{n}");
    }

    #[test]
    fn mp3_stereo_ohne_angaben() {
        let p = ordner().join("b.mp3");
        let mut d = Datei::neu(p.to_str().unwrap(), 44100, 2, 128).unwrap();
        let t = ton(44100, 0.5, 2);
        for teil in t.chunks(1000) { d.schreiben(teil).unwrap(); }
        drop(d);
        let b = std::fs::read(&p).unwrap();
        assert_eq!(b[0], 0xFF);
        let r = rahmen(&b);
        assert!(r.iter().all(|f| *f == (128, 44100, 1152)));
        let n: u32 = r.iter().map(|f| f.2).sum();
        assert!((22050..=22050 + 3 * 1152).contains(&n), "{n}");
    }

    #[test]
    fn opus_datei() {
        let p = ordner().join("c.opus");
        let mut d = Datei::neu(p.to_str().unwrap(), 16000, 1, 0).unwrap();
        tags::setzen(&mut d.angaben, 2, "Nebel");
        d.schreiben(&ton(16000, 2.0, 1)).unwrap();
        assert_eq!(d.sekunden(), 2.0);
        d.schliessen().unwrap();
        let b = std::fs::read(&p).unwrap();
        let (rate, kan, w) = opus::tests::dekodieren(&b);
        assert_eq!((rate, kan, w.len()), (16000, 1, 96000));
        assert!(String::from_utf8_lossy(&opus::tests::pakete(&b)[1].0).contains("ALBUM=Nebel"));
        // dieselbe Datei noch einmal: dieselben Bytes
        let mut d = Datei::neu(p.to_str().unwrap(), 16000, 1, 0).unwrap();
        tags::setzen(&mut d.angaben, 2, "Nebel");
        d.schreiben(&ton(16000, 2.0, 1)).unwrap();
        drop(d);
        assert_eq!(std::fs::read(&p).unwrap(), b);
    }

    #[test]
    fn umwandeln_aus_wav() {
        let o = ordner();
        let daten: Vec<u8> = ton(22050, 1.0, 1).iter().flat_map(|v| v.to_le_bytes()).collect();
        let q = o.join("q.wav");
        std::fs::write(&q, wav::schreiben(22050, 1, 1, 16, &daten)).unwrap();
        let ziel = o.join("q.opus");
        umwandeln(q.to_str().unwrap(), ziel.to_str().unwrap(), 24).unwrap();
        let (rate, _, w) = opus::tests::dekodieren(&std::fs::read(&ziel).unwrap());
        assert_eq!((rate, w.len()), (22050, 48000));
        let ziel = o.join("q.mp3");
        umwandeln(q.to_str().unwrap(), ziel.to_str().unwrap(), 0).unwrap();
        assert!(rahmen(&std::fs::read(&ziel).unwrap()).iter().all(|f| f.0 == 64));
        assert!(umwandeln(o.join("fehlt.wav").to_str().unwrap(), ziel.to_str().unwrap(), 0).unwrap_err().contains("nicht lesen"));
    }

    #[test]
    fn falsche_angaben() {
        let o = ordner();
        let p = |n: &str| o.join(n).to_str().unwrap().to_string();
        assert!(Datei::neu(&p("x.wav"), 16000, 1, 0).err().unwrap().contains("Endung"));
        assert!(Datei::neu(&p("x.mp3"), 16000, 3, 0).err().unwrap().contains("channels"));
        assert!(Datei::neu(&p("x.mp3"), 96000, 1, 0).err().unwrap().contains("48000"));
        assert!(Datei::neu(&p("x.opus"), 96000, 1, 0).is_ok());
        assert!(Datei::neu(&p("x.mp3"), 16000, 1, 50).err().unwrap().contains("kbps 50"));
        assert!(Datei::neu(&p("x.opus"), 16000, 1, 600).err().unwrap().contains("510"));
        assert!(Datei::neu(&p("gibt/es/nicht.mp3"), 16000, 1, 0).err().unwrap().contains("anlegen"));
        assert!(werte_aus(&[1, 2, 3], 1).is_err());
        assert!(werte_aus(&[1, 2], 2).is_err());
        assert_eq!(werte_aus(&[1, 0, 0xFF, 0xFF], 2).unwrap(), [1, -1]);
    }
}
