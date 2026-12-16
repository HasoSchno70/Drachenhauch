//! Abtastrate umrechnen, fuer Opus (es nimmt nur 8, 12, 16, 24 und 48 kHz):
//! gefensterter Sinc, Stueck fuer Stueck, ein Kanal je `Umrechner`.

const HALB: usize = 16;

pub struct Umrechner {
    schritt: f64, // Eingangsabtastwerte je Ausgangsabtastwert
    fc: f64,      // Grenzfrequenz, Anteil der Nyquist-Frequenz des Eingangs
    pos: f64,     // Stelle des naechsten Ausgangswerts in `x`
    x: Vec<f32>,
    rein_n: u64,
    raus_n: u64,
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) }
}

/// Blackman-Fenster ueber -1..1.
fn fenster(u: f64) -> f64 {
    if u.abs() >= 1.0 { return 0.0; }
    let p = std::f64::consts::PI * u;
    0.42 + 0.5 * p.cos() + 0.08 * (2.0 * p).cos()
}

impl Umrechner {
    pub fn neu(von: u32, nach: u32) -> Self {
        Umrechner {
            schritt: von as f64 / nach as f64,
            fc: (nach as f64 / von as f64).min(1.0) * 0.95,
            // vorn Stille, damit der erste Wert auf dem ersten Abtastwert liegt
            pos: HALB as f64,
            x: vec![0.0; HALB],
            rein_n: 0,
            raus_n: 0,
        }
    }

    fn wert(&self, t: f64) -> f32 {
        let m = t.floor() as isize;
        let mut s = 0.0;
        for k in (m - HALB as isize + 1)..=(m + HALB as isize) {
            if k < 0 || k as usize >= self.x.len() { continue; }
            let d = t - k as f64;
            s += self.x[k as usize] as f64 * self.fc * sinc(self.fc * d) * fenster(d / HALB as f64);
        }
        s as f32
    }

    fn laufen(&mut self, aus: &mut Vec<f32>, bis: u64) {
        while self.raus_n < bis && self.pos + (HALB as f64) < self.x.len() as f64 {
            aus.push(self.wert(self.pos));
            self.pos += self.schritt;
            self.raus_n += 1;
        }
        let weg = (self.pos as usize).saturating_sub(HALB);
        if weg > 0 {
            self.x.drain(..weg);
            self.pos -= weg as f64;
        }
    }

    /// So viele Ausgangswerte gehoeren zu allen Eingangswerten bisher.
    fn soll(&self) -> u64 { (self.rein_n as f64 / self.schritt).round() as u64 }

    pub fn rein(&mut self, ein: &[f32], aus: &mut Vec<f32>) {
        self.x.extend_from_slice(ein);
        self.rein_n += ein.len() as u64;
        self.laufen(aus, u64::MAX);
    }

    /// Den Rest heraus: hinten Stille, bis jeder Eingangswert drin ist.
    pub fn ende(&mut self, aus: &mut Vec<f32>) {
        let soll = self.soll();
        while self.raus_n < soll {
            self.x.extend(std::iter::repeat(0.0).take(2 * HALB));
            self.laufen(aus, soll);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn umrechnen(von: u32, nach: u32, ein: &[f32], stueck: usize) -> Vec<f32> {
        let mut u = Umrechner::neu(von, nach);
        let mut aus = Vec::new();
        for teil in ein.chunks(stueck) { u.rein(teil, &mut aus); }
        u.ende(&mut aus);
        aus
    }

    #[test]
    fn laenge_und_gleichanteil() {
        let ein = vec![0.5f32; 44100];
        let aus = umrechnen(44100, 48000, &ein, 1000);
        assert_eq!(aus.len(), 48000);
        // in der Mitte bleibt der Gleichanteil
        for &v in &aus[100..47900] { assert!((v - 0.5).abs() < 0.01, "{v}"); }
        // in Stuecken oder am Stueck: dasselbe
        assert_eq!(aus, umrechnen(44100, 48000, &ein, 44100));
        assert_eq!(umrechnen(22050, 48000, &vec![0.0; 22050], 333).len(), 48000);
        assert_eq!(umrechnen(11025, 48000, &vec![0.0; 7], 3).len(), 30);
        assert_eq!(umrechnen(96000, 48000, &vec![0.0; 1001], 100).len(), 501);
        assert!(umrechnen(44100, 48000, &[], 10).is_empty());
    }

    #[test]
    fn ein_ton_bleibt_ein_ton() {
        // 1 kHz bei 44,1 kHz: nach 48 kHz dieselbe Hoehe und Lautstaerke
        let ein: Vec<f32> = (0..44100).map(|i| (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 44100.0).sin() * 0.8).collect();
        let aus = umrechnen(44100, 48000, &ein, 512);
        let mitte = &aus[4800..43200];
        let durchgaenge = mitte.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((799..=801).contains(&durchgaenge), "{durchgaenge}");
        let spitze = mitte.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!((0.78..0.82).contains(&spitze), "{spitze}");
    }

    #[test]
    fn hoehe_ueber_der_grenze_faellt_weg() {
        // 20 kHz bei 48 kHz nach 16 kHz: liegt ueber 8 kHz und muss weg
        let ein: Vec<f32> = (0..48000).map(|i| (2.0 * std::f32::consts::PI * 20000.0 * i as f32 / 48000.0).sin()).collect();
        let aus = umrechnen(48000, 16000, &ein, 4800);
        assert_eq!(aus.len(), 16000);
        let spitze = aus[1000..15000].iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(spitze < 0.01, "{spitze}");
    }
}
