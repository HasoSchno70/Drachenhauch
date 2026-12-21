//! Opus in Ogg (RFC 7845): libopus kodiert 20-ms-Rahmen, `ogg` packt sie in
//! Seiten. Andere Raten als 8, 12, 16, 24 und 48 kHz rechnet `umrechnen`
//! auf 48 kHz um.

use crate::tags;
use crate::umrechnen::Umrechner;
use ogg::writing::{PacketWriteEndInfo, PacketWriter};
use opusic_sys as ffi;
use std::ffi::c_int;
use std::io::Write;

pub const RATEN: [u32; 5] = [8000, 12000, 16000, 24000, 48000];

pub struct Opus<W: Write> {
    st: *mut ffi::OpusEncoder,
    kan: usize,
    faktor: u64,          // 48000 / Rate des Kodierers
    rahmen: usize,        // Abtastwerte je Kanal in 20 ms
    um: Vec<Umrechner>,   // je Kanal, leer ohne Umrechnen
    wartend: Vec<i16>,    // verschraenkt, noch kein ganzer Rahmen
    w: Option<PacketWriter<'static, W>>,
    serial: u32,
    vorlauf: u64,         // pre-skip, bei 48 kHz
    echte: u64,           // Abtastwerte je Kanal, beim Kodierer angekommen
    kodiert: u64,         // Abtastwerte je Kanal in Paketen
    zurueck: Option<(Vec<u8>, u64)>,
}

fn kodierer_rate(rate: u32) -> u32 { if RATEN.contains(&rate) { rate } else { 48000 } }

impl<W: Write> Opus<W> {
    pub fn neu(aus: W, rate: u32, kan: usize, kbps: u32, serial: u32, angaben: &[(usize, String)]) -> Result<Self, String> {
        let kr = kodierer_rate(rate);
        let mut fehler: c_int = 0;
        let st = unsafe { ffi::opus_encoder_create(kr as i32, kan as c_int, ffi::OPUS_APPLICATION_AUDIO, &mut fehler) };
        if st.is_null() || fehler != ffi::OPUS_OK {
            return Err(format!("Opus startet nicht (Fehler {})", fehler));
        }
        let mut vorlauf: c_int = 0;
        unsafe {
            ffi::opus_encoder_ctl(st, ffi::OPUS_SET_BITRATE_REQUEST, (kbps * 1000) as c_int);
            ffi::opus_encoder_ctl(st, ffi::OPUS_SET_SIGNAL_REQUEST, ffi::OPUS_SIGNAL_VOICE);
            ffi::opus_encoder_ctl(st, ffi::OPUS_GET_LOOKAHEAD_REQUEST, &mut vorlauf as *mut c_int);
        }
        let faktor = (48000 / kr) as u64;
        let mut o = Opus {
            st, kan, faktor,
            rahmen: (kr / 50) as usize,
            um: if kr == rate { Vec::new() } else { (0..kan).map(|_| Umrechner::neu(rate, kr)).collect() },
            wartend: Vec::new(),
            w: Some(PacketWriter::new(aus)),
            serial,
            vorlauf: vorlauf.max(0) as u64 * faktor,
            echte: 0,
            kodiert: 0,
            zurueck: None,
        };
        let mut kopf = b"OpusHead\x01".to_vec();
        kopf.push(kan as u8);
        kopf.extend_from_slice(&(o.vorlauf as u16).to_le_bytes());
        kopf.extend_from_slice(&rate.to_le_bytes());
        kopf.extend_from_slice(&[0, 0, 0]); // Verstaerkung 0, Zuordnung 0
        let hersteller = unsafe { std::ffi::CStr::from_ptr(ffi::opus_get_version_string()) }.to_string_lossy().into_owned();
        o.paket(kopf, PacketWriteEndInfo::EndPage, 0)?;
        o.paket(tags::opus_tags(&hersteller, angaben), PacketWriteEndInfo::EndPage, 0)?;
        Ok(o)
    }

    fn paket(&mut self, p: Vec<u8>, art: PacketWriteEndInfo, gp: u64) -> Result<(), String> {
        let serial = self.serial;
        self.w.as_mut().ok_or("schon geschlossen")?.write_packet(p, serial, art, gp).map_err(|e| e.to_string())
    }

    /// 16 Bit, verschraenkt, in der Rate von `neu`.
    pub fn schreiben(&mut self, werte: &[i16]) -> Result<(), String> {
        if self.um.is_empty() {
            self.echte += (werte.len() / self.kan) as u64;
            self.wartend.extend_from_slice(werte);
        } else {
            let mut kanaele: Vec<Vec<f32>> = vec![Vec::new(); self.kan];
            for (k, u) in self.um.iter_mut().enumerate() {
                let ein: Vec<f32> = werte.iter().skip(k).step_by(self.kan).map(|&v| v as f32 / 32768.0).collect();
                u.rein(&ein, &mut kanaele[k]);
            }
            self.verschraenken(kanaele);
        }
        self.rahmen_kodieren()
    }

    fn verschraenken(&mut self, kanaele: Vec<Vec<f32>>) {
        let n = kanaele[0].len();
        self.echte += n as u64;
        for i in 0..n {
            for k in &kanaele {
                self.wartend.push((k[i] * 32768.0).round().clamp(-32768.0, 32767.0) as i16);
            }
        }
    }

    fn rahmen_kodieren(&mut self) -> Result<(), String> {
        let n = self.rahmen * self.kan;
        let mut paket = vec![0u8; 4000];
        let mut ab = 0;
        while self.wartend.len() - ab >= n {
            let l = unsafe {
                ffi::opus_encode(self.st, self.wartend[ab..].as_ptr(), self.rahmen as c_int, paket.as_mut_ptr(), paket.len() as i32)
            };
            if l < 0 { return Err(format!("Opus kodiert nicht (Fehler {})", l)); }
            ab += n;
            self.kodiert += self.rahmen as u64;
            let neu = (paket[..l as usize].to_vec(), self.kodiert * self.faktor);
            if let Some((p, gp)) = self.zurueck.replace(neu) {
                self.paket(p, PacketWriteEndInfo::NormalPacket, gp)?;
            }
        }
        self.wartend.drain(..ab);
        Ok(())
    }

    /// Den Rest kodieren, das letzte Paket schliesst den Strom; liefert den Schreiber.
    pub fn ende(mut self) -> Result<W, String> {
        if !self.um.is_empty() {
            let mut kanaele: Vec<Vec<f32>> = vec![Vec::new(); self.kan];
            for (k, u) in self.um.iter_mut().enumerate() { u.ende(&mut kanaele[k]); }
            self.verschraenken(kanaele);
        }
        // Stille hinterher, bis der Vorlauf heraus ist; die Endstelle schneidet sie ab
        let ende48 = self.vorlauf + self.echte * self.faktor;
        let je = self.rahmen as u64 * self.faktor;
        let rahmen_gesamt = ((ende48 + je - 1) / je).max(1);
        let fehlen = (rahmen_gesamt * self.rahmen as u64).saturating_sub(self.kodiert) as usize * self.kan;
        let schon = self.wartend.len();
        self.wartend.resize(fehlen.max(schon), 0);
        self.rahmen_kodieren()?;
        let (p, _) = self.zurueck.take().ok_or("kein Paket")?;
        self.paket(p, PacketWriteEndInfo::EndStream, ende48)?;
        Ok(self.w.take().ok_or("schon geschlossen")?.into_inner())
    }

    pub fn sekunden(&self) -> f64 { (self.echte * self.faktor) as f64 / 48000.0 }
}

impl<W: Write> Drop for Opus<W> {
    fn drop(&mut self) {
        if !self.st.is_null() { unsafe { ffi::opus_encoder_destroy(self.st) }; }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Die Pakete einer Ogg-Datei, mit der Endstelle ihrer Seite.
    pub fn pakete(b: &[u8]) -> Vec<(Vec<u8>, u64)> {
        let mut r = ogg::reading::PacketReader::new(std::io::Cursor::new(b.to_vec()));
        let mut aus = Vec::new();
        while let Some(p) = r.read_packet().unwrap() {
            aus.push((p.data.clone(), p.absgp_page()));
        }
        aus
    }

    /// Dekodieren mit libopus, ohne Vorlauf und bis zur Endstelle.
    pub fn dekodieren(b: &[u8]) -> (u32, usize, Vec<i16>) {
        let p = pakete(b);
        let kopf = &p[0].0;
        assert_eq!(&kopf[..8], b"OpusHead");
        let kan = kopf[9] as usize;
        let vorlauf = u16::from_le_bytes([kopf[10], kopf[11]]) as usize;
        let rate = u32::from_le_bytes([kopf[12], kopf[13], kopf[14], kopf[15]]);
        let mut f = 0;
        let d = unsafe { ffi::opus_decoder_create(48000, kan as c_int, &mut f) };
        let mut alle = Vec::new();
        let mut puffer = vec![0i16; 5760 * kan];
        for (daten, _) in &p[2..] {
            let n = unsafe { ffi::opus_decode(d, daten.as_ptr(), daten.len() as i32, puffer.as_mut_ptr(), 5760, 0) };
            assert!(n > 0);
            alle.extend_from_slice(&puffer[..n as usize * kan]);
        }
        unsafe { ffi::opus_decoder_destroy(d) };
        let ende = p.last().unwrap().1 as usize;
        assert!(ende <= alle.len() / kan, "{} {}", ende, alle.len() / kan);
        (rate, kan, alle[vorlauf * kan..ende * kan].to_vec())
    }

    fn ton(rate: u32, sekunden: f64, hz: f64, kan: usize) -> Vec<i16> {
        let n = (rate as f64 * sekunden) as usize;
        (0..n).flat_map(|i| {
            let v = ((2.0 * std::f64::consts::PI * hz * i as f64 / rate as f64).sin() * 16000.0) as i16;
            std::iter::repeat(v).take(kan)
        }).collect()
    }

    fn kodieren(rate: u32, kan: usize, werte: &[i16], stueck: usize) -> Vec<u8> {
        let mut o = Opus::neu(Vec::new(), rate, kan, 32, 7, &[(0, "Ä".into())]).unwrap();
        for t in werte.chunks(stueck * kan) { o.schreiben(t).unwrap(); }
        o.ende().unwrap()
    }

    fn durchgaenge(w: &[i16], kan: usize) -> usize {
        let k: Vec<i16> = w.iter().step_by(kan).copied().collect();
        k.windows(2).filter(|p| p[0] < 0 && p[1] >= 0).count()
    }

    #[test]
    fn eine_sekunde_16k() {
        let b = kodieren(16000, 1, &ton(16000, 1.0, 440.0, 1), 1234);
        let p = pakete(&b);
        assert!(String::from_utf8_lossy(&p[1].0).contains("TITLE=Ä"));
        let (rate, kan, w) = dekodieren(&b);
        assert_eq!((rate, kan, w.len()), (16000, 1, 48000));
        // derselbe Ton: 440 Durchgaenge je Sekunde, nicht leise
        assert!((436..=441).contains(&durchgaenge(&w, 1)), "{}", durchgaenge(&w, 1));
        let spitze = w[4800..43200].iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(spitze > 12000, "{spitze}");
    }

    #[test]
    fn umgerechnet_und_stereo() {
        let b = kodieren(44100, 2, &ton(44100, 0.5, 1000.0, 2), 4410);
        let (rate, kan, w) = dekodieren(&b);
        assert_eq!((rate, kan, w.len()), (44100, 2, 2 * 24000));
        assert!((496..=501).contains(&durchgaenge(&w, 2)), "{}", durchgaenge(&w, 2));
    }

    #[test]
    fn kurz_und_leer() {
        for n in [0usize, 1, 319, 320, 321, 641] {
            let (_, _, w) = dekodieren(&kodieren(16000, 1, &vec![0i16; n], 100));
            assert_eq!(w.len(), n * 3, "{n}");
        }
        let (_, _, w) = dekodieren(&kodieren(22050, 1, &vec![0i16; 2205], 1000));
        assert_eq!(w.len(), 4800);
    }
}
