//! Der Spielstand als Text (JSON). Er haelt fest, was geschafft ist, nicht den
//! Augenblick: geladen faengt die Figur am letzten Speicherpunkt an. Dinge
//! stehen darin mit Name und Ort, damit ein Stand eine geaenderte Karte
//! ueberlebt.

use serde_json::{json, Map, Value as J};

use crate::figur::Werte;
use crate::spiel::Spiel;
use crate::sprache::{gleich, karte_bauen, W};
use crate::welt::{Art, Kachel, Sorte};

const KEINER: &str = "das ist kein Stand von HOP_SAVE$";

fn zu_json(w: &W) -> J {
    match w { W::Bool(b) => json!(b), W::Ganz(n) => json!(n), W::Zahl(x) => json!(x), W::Text(t) => json!(t) }
}

fn aus_json(v: &J) -> Option<W> {
    Some(match v {
        J::Bool(b) => W::Bool(*b),
        J::String(t) => W::Text(t.clone()),
        J::Number(n) => match n.as_i64() { Some(i) => W::Ganz(i), None => W::Zahl(n.as_f64()?) },
        _ => return None,
    })
}

impl Spiel {
    pub fn sichern(&self) -> String {
        let mut dinge = vec![];
        for d in &self.w.dinge {
            let b = &self.k.bauten[d.eigentlich()];
            if d.sorte == Sorte::Schuss || d.gerufen || d.streut > 0 || d.geworfen || (d.frisch && !d.da && !d.getragen) { continue; }
            let mut m = Map::new();
            // Was von selbst wiederkommt, ist nach dem Laden wieder da.
            if !d.da && !d.getragen && b.zurueck == 0 && !(d.sorte == Sorte::Kiste && d.an) { m.insert("gone".into(), json!(true)); }
            if d.an && d.sorte == Sorte::Marke { m.insert("on".into(), json!(true)); }
            if d.sorte == Sorte::Tuer && d.soll != b.offen { m.insert("open".into(), json!(d.soll)); }
            if d.frisch { m.insert("new".into(), json!(true)); }
            if !d.werte.is_empty() {
                m.insert("values".into(), J::Object(d.werte.iter().map(|(n, w)| (n.clone(), zu_json(w))).collect()));
            }
            if m.is_empty() { continue; }
            m.insert("kind".into(), json!(b.name));
            m.insert("at".into(), json!([d.x0 + d.w / 2, d.y0 + d.h]));
            dinge.push(J::Object(m));
        }
        let kacheln: Vec<J> = self.w.kacheln.iter().zip(&self.karte.kacheln).enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (k, _))| json!([i as i32 % self.w.breite, i as i32 / self.w.breite, k.art.name(), k.bild, k.glatt]))
            .collect();
        let mut werte = (0..self.f.len()).map(|p| J::Object(Werte::NAMEN.iter()
            .filter(|n| self.grundwert(p, n) != self.k.werte.lesen(n))
            .map(|n| (n.to_string(), json!(self.grundwert(p, n))))
            .collect())).collect::<Vec<_>>();
        let erster = werte.remove(0);
        json!({"hop": 1, "level": self.karte.name, "start": [self.start.0, self.start.1], "counts": self.zaehler, "time": self.dauer,
               "set": erster, "others": werte, "things": dinge, "tiles": kacheln, "secrets": self.geheim_stand(), "done": self.geschafft}).to_string()
    }

    pub fn laden(&mut self, text: &str) -> Result<(), String> {
        let kein = || KEINER.to_string();
        let v: J = serde_json::from_str(text).map_err(|_| kein())?;
        if v["hop"] != json!(1) { return Err(kein()); }
        let name = v["level"].as_str().ok_or_else(kein)?;
        let punkt = |p: &J| Some((i32::try_from(p[0].as_i64()?).ok()?, i32::try_from(p[1].as_i64()?).ok()?));
        let liste = |n: &str| v[n].as_array().cloned().unwrap_or_default();
        let start = punkt(&v["start"]).ok_or_else(kein)?;
        let karte = match self.k.level(name) {
            Ok(i) => karte_bauen(&self.k, i)?,
            Err(_) if self.laeuft && self.karte.name == name => self.karte.clone(),
            Err(_) => return Err(format!("der Stand gehoert zum Level {} -- erst das anfangen", name)),
        };
        self.kraefte_aus();
        let alte: Vec<Werte> = self.f.iter().map(|f| f.k.clone()).collect();
        for (p, f) in self.f.iter_mut().enumerate() {
            // Wer damals nicht mitspielte, kann, was der erste konnte.
            let set = if p == 0 { &v["set"] } else { v["others"].get(p - 1).unwrap_or(&v["set"]) };
            f.k = self.k.werte.clone();
            for (n, x) in set.as_object().into_iter().flatten() {
                if let Some(x) = x.as_f64() { f.k.setzen(n, x); }
            }
        }
        self.starten(karte).inspect_err(|_| for (f, k) in self.f.iter_mut().zip(alte) { f.k = k })?;
        self.zaehler = v["counts"].as_object().into_iter().flatten().filter_map(|(n, x)| Some((n.clone(), x.as_i64()?))).collect();
        for k in liste("secrets") { if let Some(ecke) = punkt(&k) { self.geheim_laden(ecke); } }
        for k in liste("tiles") {
            let (Some((x, y)), Some(art)) = (punkt(&k), k[2].as_str().and_then(Art::aus)) else { continue };
            if x >= 0 && y >= 0 && x < self.w.breite && y < self.w.hoehe {
                let neu = Kachel::neu(art, k[3].as_i64().unwrap_or(0));
                let glatt = k[4].as_u64().map_or(neu.glatt, |g| g.min(100) as u8);
                self.w.kacheln[(y * self.w.breite + x) as usize] = Kachel { glatt, ..neu };
            }
        }
        for m in liste("things") {
            let (Some(kind), Some((x, y))) = (m["kind"].as_str(), punkt(&m["at"])) else { continue };
            let Some(bau) = self.k.bauten.iter().position(|b| gleich(&b.name, kind)) else { continue };
            let i = if m["new"] == json!(true) { self.hinzu(0, bau, x, y)? } else {
                self.w.dinge.iter().position(|d| d.bau == bau && !d.frisch && (d.x0 + d.w / 2, d.y0 + d.h) == (x, y))
            };
            let Some(i) = i else { continue };
            if m["gone"] == json!(true) { self.entfernen(i); }
            let d = &mut self.w.dinge[i];
            if m["on"] == json!(true) { d.an = true; }
            if let Some(o) = m["open"].as_bool() { (d.soll, d.offen) = (o, o); }
            d.werte = m["values"].as_object().into_iter().flatten().filter_map(|(n, x)| Some((n.clone(), aus_json(x)?))).collect();
        }
        self.start = start;
        if let Some(l) = v["done"].as_array() { self.geschafft = l.iter().filter_map(|n| Some(n.as_str()?.to_lowercase())).collect(); }
        self.dauer = v["time"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        self.zeit = self.dauer;
        if self.zeit > 0 { self.spur = None; }
        self.wieder()
    }
}
