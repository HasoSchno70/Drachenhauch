//! Was im Level lebt: Gegner, Schuesse, Tueren, Bloecke, Kisten -- und der Kampf.
//! Ein Gegner hat den Koerper der Figur; hier steht nur, was er will.

use crate::figur::{Eingabe, Figur};
use crate::kriechen;
use crate::spiel::{ding_bauen, Spiel};
use crate::sprache::Schalt;
use crate::welt::{Art, Ding, Sorte, DT};

/// So viele Dinge hat ein Level hoechstens.
pub const MAX_DINGE: usize = 100_000;
/// Nach so vielen Schritten (zehn Sekunden) darf die Nummer eines
/// hinzugefuegten Dings, das weg ist, ein neues bekommen.
const RUHE: u64 = 1200;
/// Von so hoch ueber seinem Kopf gilt es noch als Tritt (Pixel).
const TRITT: i32 = 8;
/// So faellt eine Kiste: Schwerkraft, hoechstens, und im Wasser.
pub const FALL: (f64, f64, f64) = (900.0, 420.0, 40.0);
/// Nach so vielen Schritten (einer Sekunde) liegt eine verlorene wieder da.
const KISTE_ZURUECK: u64 = 120;

type Rechteck = (i32, i32, i32, i32);

impl Spiel {
    // ------------------------------------------------------------ kommen, gehen

    /// Ein Ding dazu (Ecke und Groesse). `None` = kein Platz mehr im Level.
    pub fn dazu(&mut self, bau: usize, r: Rechteck) -> Option<usize> {
        let mut d = ding_bauen(&self.k, bau, r);
        d.frisch = true;
        let frei = |d: &Ding| d.frisch && !d.da && !d.getragen && self.w.zeit > d.weg + RUHE;
        let i = match self.w.dinge.iter().position(frei) {
            Some(i) => i,
            None if self.w.dinge.len() >= MAX_DINGE => return None,
            None => self.w.dinge.len(),
        };
        self.w.platten.retain(|j| *j != i);
        self.w.wesen.retain(|j| *j != i);
        self.w.kisten.retain(|j| *j != i);
        if d.sorte == Sorte::Kiste { self.w.kisten.push(i); }
        if d.sorte.fest() { self.w.platten.push(i); }
        if d.leib.is_some() { self.w.wesen.push(i); }
        if i < self.w.dinge.len() { self.w.dinge[i] = d; } else { self.w.dinge.push(d); }
        self.ding_lage(i);
        self.w.dinge[i].alt = self.w.dinge[i].neu;
        Some(i)
    }

    /// Ein Ding mit den Fuessen an dieser Stelle. `Ok(None)` = dort ist etwas im
    /// Weg. Ein Schuss fliegt, wohin Spieler `p` schaut.
    pub fn hinzu(&mut self, p: usize, bau: usize, x: i32, fuss: i32) -> Result<Option<usize>, String> {
        let b = &self.k.bauten[bau];
        let (w, h) = b.gross;
        let r = (x - w / 2, fuss - h, w, h);
        let zu = match b.sorte {
            Sorte::Gegner => !b.fliegt && self.w.fest(r.0, r.1, w, h),
            Sorte::Kiste => self.w.fest(r.0, r.1, w, h) || self.jemand_in(r, None),
            s => s.fest() && self.jemand_in(r, None),
        };
        if zu { return Ok(None); }
        let i = self.dazu(bau, r).ok_or_else(|| format!("das Level hat schon {} Dinge", MAX_DINGE))?;
        if self.w.dinge[i].sorte == Sorte::Schuss { self.abfeuern(i, self.f[p].blick); }
        Ok(Some(i))
    }

    pub fn entfernen(&mut self, i: usize) {
        let d = &mut self.w.dinge[i];
        if d.da { (d.da, d.weg) = (false, self.w.zeit); }
        d.getragen = false;
        self.urform(i);
        for f in &mut self.f {
            if f.last.is_some_and(|l| l.0 == i) { f.abladen(); }
            if f.seil.is_some_and(|s| s.0 == i) { f.seil_lassen((0.0, 0.0)); }
        }
    }

    /// Wohin ein Ding zurueckkommt: eine Plattform dorthin, wo sie jetzt faehrt.
    fn platz(&self, i: usize) -> (i32, i32) {
        let d = &self.w.dinge[i];
        if d.sorte == Sorte::Plattform { self.w.ziel_der_platte(i) } else { (d.x0, d.y0) }
    }

    /// Ein Ding faengt an seinem Platz von vorn an, wenn der frei ist.
    fn heim(&mut self, i: usize) {
        let d = &self.w.dinge[i];
        let (w, h) = d.urmass();
        let (x, y) = (d.x0 + d.w / 2 - w / 2, d.y0 + d.h - h);
        if d.leib.is_some() && !self.k.bauten[d.eigentlich()].fliegt && self.w.fest(x, y, w, h) { return; }
        self.urform(i);
        let (x, y) = self.platz(i);
        let d = &mut self.w.dinge[i];
        (d.x, d.y, d.da, d.uhr, d.lade, d.drin) = (x, y, true, 0, 0, 0);
        (d.v, d.r, d.panzer, d.haftet) = ((0.0, 0.0), (0.0, 0.0), None, (0, 0));
        if d.sorte != Sorte::Marke { d.an = false; }
        if let Some(l) = &mut d.leib {
            l.aufstellen(d.x0 + d.w / 2, d.y0 + d.h);
            l.blick = -1;
        }
        self.ding_lage(i);
        self.w.dinge[i].alt = self.w.dinge[i].neu;
    }

    /// Wenn die Figur neu anfaengt: Gegner und Kisten stehen wieder auf ihrem
    /// Platz, Seile haengen still.
    pub fn alle_heim(&mut self) {
        self.lasten();
        self.gerufene_weg();
        // Erst alle weg, sonst steht eine auf dem Platz der anderen.
        for n in 0..self.w.kisten.len() {
            let i = self.w.kisten[n];
            if self.w.dinge[i].da && !self.w.dinge[i].frisch { self.verlieren(i); }
        }
        for n in 0..self.w.kisten.len() {
            let i = self.w.kisten[n];
            if self.w.dinge[i].an && self.kiste_passt(i) { self.heim(i); }
        }
        for i in 0..self.w.dinge.len() {
            match self.w.dinge[i].sorte {
                Sorte::Seil if self.w.dinge[i].geworfen => self.entfernen(i),
                Sorte::Gegner | Sorte::Seil if self.w.dinge[i].da => self.heim(i),
                Sorte::Schuss => self.entfernen(i),
                Sorte::Plattform if self.gefallen(i) => {
                    let ((x, y), d) = (self.platz(i), &self.w.dinge[i]);
                    if !self.jemand_in((x, y, d.w, d.h), None) { self.heim(i); }
                }
                _ => {}
            }
        }
    }

    /// Steht die Figur, ein Gegner oder eine Kiste (ausser `ohne`) in diesem Rechteck?
    pub fn jemand_in(&self, (x, y, w, h): Rechteck, ohne: Option<usize>) -> bool {
        self.f.iter().any(|f| f.in_rechteck((x, y, w, h)))
            || self.w.wesen.iter().any(|&j| {
                let d = &self.w.dinge[j];
                d.da && Some(j) != ohne && !self.k.bauten[d.bau].fliegt && d.trifft(x, y, w, h)
            })
            || self.w.kisten.iter().any(|&j| { let d = &self.w.dinge[j]; d.da && Some(j) != ohne && d.trifft(x, y, w, h) })
    }

    fn wiederkommen(&mut self, i: usize) {
        let d = &self.w.dinge[i];
        // Wer getragen wird, ist nicht weg.
        if d.getragen { return; }
        if d.sorte == Sorte::Kiste {
            if d.an && !d.frisch && self.w.zeit >= d.weg + KISTE_ZURUECK && self.kiste_passt(i) { self.heim(i); }
            return;
        }
        let nach = self.k.bauten[d.bau].zurueck as u64;
        if nach == 0 || d.frisch || self.w.zeit < d.weg + nach { return; }
        let (x, y) = self.platz(i);
        if !self.jemand_in((x, y, d.w, d.h), Some(i)) { self.heim(i); }
    }

    /// Ist eine Plattform gefallen oder faellt sie gerade?
    fn gefallen(&self, i: usize) -> bool {
        let d = &self.w.dinge[i];
        self.k.bauten[d.bau].faellt.is_some() && !d.frisch && (!d.da || d.an)
    }

    /// Steht ein Spieler darauf?
    fn steht_wer(&self, i: usize) -> bool {
        let d = &self.w.dinge[i];
        self.f.iter().any(|f| !f.tot() && f.boden && f.fuss() == d.y && f.x < d.x + d.w && d.x < f.x + f.w)
    }

    /// Eine Plattform mit `falls`: liefert, ob sie gerade faellt. Sie nimmt mit, wer
    /// daraufsteht, und zerbricht am Boden.
    pub fn fallen(&mut self, i: usize) -> bool {
        let Some(nach) = self.k.bauten[self.w.dinge[i].bau].faellt else { return false };
        let an = self.steht_wer(i);
        let d = &mut self.w.dinge[i];
        d.an |= an;
        if d.an && d.uhr < nach { d.uhr += 1; }
        if d.uhr < nach { return false; }
        d.v.1 = (d.v.1 + FALL.0 * DT).min(FALL.1);
        let weg = d.r.1 + d.v.1 * DT;
        d.r.1 = weg - weg.round();
        for _ in 0..weg.round() as i32 {
            let d = &self.w.dinge[i];
            if self.w.kacheln_fest(d.x, d.y + d.h, d.w, 1) {
                self.brechen(i);
                return true;
            }
            self.schieben(i, 0, 1, &mut vec![]);
        }
        if self.w.dinge[i].y > self.w.hoehe * self.w.t { self.entfernen(i); }
        true
    }

    /// Hinterlaesst, was unter `drops` steht; von einem Gegner liegt es am Boden.
    fn lassen(&mut self, i: usize) {
        let d = &self.w.dinge[i];
        let Some(b) = self.k.bauten[d.bau].laesst else { return };
        let (w, h) = self.k.bauten[b].gross;
        let (x, mut y) = (d.x + d.w / 2 - w / 2, d.y + d.h - h);
        if d.sorte == Sorte::Gegner {
            let liegt = |n: &i32| self.w.fest(x, y + n + 1, w, h) || self.w.steg_auf(x, w, y + n + h);
            y += (0..20 * self.w.t).find(liegt).unwrap_or(0);
        }
        self.dazu(b, (x, y, w, h));
    }

    // ------------------------------------------------------------------ Schritt

    pub fn leben(&mut self) {
        for i in 0..self.w.dinge.len() {
            let d = &self.w.dinge[i];
            match d.sorte {
                _ if !d.da => self.wiederkommen(i),
                Sorte::Gegner => self.gegner(i),
                Sorte::Schuss => self.schuss(i),
                Sorte::Block => self.block(i),
                Sorte::Tuer => self.tuer(i),
                Sorte::Kiste => self.kiste(i),
                Sorte::Gegenstand if d.streut > 0 => self.verstreut(i),
                Sorte::Seil => self.seil_frei(i),
                Sorte::Marke if d.an && self.k.bauten[d.bau].frist > 0 => self.ablaufen(i),
                _ => {}
            }
        }
    }

    /// Eine Kiste ist hinausgefallen oder zerdrueckt und kommt an ihren Platz zurueck.
    pub fn verlieren(&mut self, i: usize) {
        self.entfernen(i);
        self.w.dinge[i].an = true;
    }

    fn kiste_passt(&self, i: usize) -> bool {
        let d = &self.w.dinge[i];
        !self.w.fest(d.x0, d.y0, d.w, d.h) && !self.jemand_in((d.x0, d.y0, d.w, d.h), Some(i))
    }

    /// Hat eine Kiste Boden unter sich?
    pub fn liegt(&self, i: usize) -> bool {
        let d = &self.w.dinge[i];
        self.w.fest(d.x, d.y + d.h, d.w, 1) || self.w.steg_auf(d.x, d.w, d.y + d.h)
    }

    fn kiste(&mut self, i: usize) {
        let d = &self.w.dinge[i];
        let nass = self.w.art_bei(d.x + d.w / 2, d.y + d.h / 2) == Art::Wasser;
        let v = (d.v.1 + FALL.0 * DT).min(if nass { FALL.2 } else { FALL.1 });
        let weg = d.r.1 + v * DT;
        let mut n = weg.round() as i32;
        while n > 0 && !self.liegt(i) {
            self.schieben(i, 0, 1, &mut vec![]);
            n -= 1;
        }
        let mut v = v;
        while n < 0 && v < 0.0 {
            let d = &self.w.dinge[i];
            let r = (d.x, d.y - 1, d.w, d.h);
            self.w.ohne = [Some(i), None];
            let zu = self.w.fest(r.0, r.1, r.2, r.3);
            self.w.ohne = [None; 2];
            if zu || self.jemand_in(r, Some(i)) { v = 0.0; } else { self.schieben(i, 0, -1, &mut vec![]); }
            n += 1;
        }
        let ruht = self.liegt(i);
        let d = &mut self.w.dinge[i];
        (d.v.1, d.r.1) = if ruht { (0.0, 0.0) } else { (v, weg - weg.round()) };
        if ruht { self.kiste_gleitet(i); }
        if self.w.dinge[i].v.0 != 0.0 { self.kiste_fliegt(i, ruht); }
        let d = &self.w.dinge[i];
        if d.y > self.w.hoehe * self.w.t { self.verlieren(i); }
    }

    /// Wie weit es von hier zum naechsten Spieler ist, der lebt.
    fn naechster(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        self.f.iter().filter(|f| !f.tot()).map(|f| (f.mitte() - x, f.y + f.h / 2 - y)).min_by_key(|w| w.0.abs().max(w.1.abs()))
    }

    fn gegner(&mut self, i: usize) {
        self.phase(i);
        let Some(mut l) = self.w.dinge[i].leib.take() else { return };
        let b = &self.k.bauten[self.w.dinge[i].bau];
        let held = self.naechster(l.mitte(), l.y + l.h / 2);
        let weg = held.unwrap_or_default();
        let fern = held.map_or(i32::MAX, |w| w.0.abs().max(w.1.abs()));
        let jagt = fern <= b.jagt;
        if b.fliegt {
            let (zx, mut zy) = self.w.ziel_der_platte(i);
            if b.welle.0 != 0.0 {
                // zwei Boegen aus Parabeln: ueberall bitgleich, anders als ein Sinus
                let u = 2.0 * (self.w.zeit as f64 % b.welle.1) / b.welle.1;
                let v = u.fract();
                zy += (b.welle.0 * 4.0 * v * (1.0 - v) * if u < 1.0 { -1.0 } else { 1.0 }).round() as i32;
            }
            let tempo = l.k.speed;
            let wohin = if b.frei { Err((l.ein.x * tempo, l.ein.y * tempo)) }
                else if b.jagt == 0 && !self.w.dinge[i].an { Ok((zx, zy)) }
                else {
                    let (dx, dy) = if jagt { weg } else { (zx - l.x, zy - l.y) };
                    let lang = ((dx * dx + dy * dy) as f64).sqrt();
                    if lang < 2.0 && !jagt { self.w.dinge[i].an = false; }
                    Err(if lang < 2.0 { (0.0, 0.0) } else { (dx as f64 / lang * tempo, dy as f64 / lang * tempo) })
                };
            l.fliegen(&self.w, wohin);
        } else if let Some(r) = self.w.dinge[i].panzer {
            // Im Panzer haelt ihn keine Wand.
            let d = &mut self.w.dinge[i];
            if b.kriecht { (d.haftet, d.an, l.griff) = ((0, 0), true, None); }
            self.rutschen(i, &mut l, r);
        } else if b.kriecht && !b.frei {
            self.kriechen(i, &mut l, held.filter(|_| jagt));
        } else {
            if !b.frei {
                let e = self.lenken(i, &mut l, if jagt { weg.0 } else { 0 }, jagt);
                l.eingeben(e);
            }
            l.schritt(&self.w, &mut vec![]);
        }
        let unten = l.y > self.w.hoehe * self.w.t;
        let (x, y, blick) = (l.mitte(), l.y + l.h / 2, kriechen::blick(&l, self.w.dinge[i].haftet));
        let d = &mut self.w.dinge[i];
        (d.x, d.y, d.w, d.h) = (l.x, l.y, l.w, l.h);
        d.leib = Some(l);
        if unten {
            self.entfernen(i);
            self.melden_ding("kill", i);
            return;
        }
        if fern > 20 * self.w.t || d.panzer.is_some() { return; }
        let fuss = (x, d.y + d.h);
        self.feuern(i, (x, y), blick);
        self.rufen(i, fuss, weg.0);
    }

    /// Ein Schritt im Panzer. Er liegt still oder rutscht nach `r`, trifft, wer im
    /// Weg ist, und kehrt an Waenden um.
    fn rutschen(&mut self, i: usize, l: &mut Figur, r: i32) {
        let Some((tempo, bleibt, prallt)) = self.k.bauten[self.w.dinge[i].bau].panzer else { return };
        // Er liegt fest, auch auf einer glatten Schraege.
        let sonst = (l.k.speed, l.k.grip);
        (l.k.speed, l.k.grip) = (tempo, 1.0);
        l.vx = r as f64 * tempo;
        l.eingeben(Eingabe { x: r as f64, ..Default::default() });
        l.schritt(&self.w, &mut vec![]);
        (l.k.speed, l.k.grip) = sonst;
        if r == 0 {
            let d = &mut self.w.dinge[i];
            d.lade += 1;
            if d.lade >= bleibt { (d.panzer, d.lade) = (None, 0); }
            return;
        }
        if l.wand_bei(&self.w, r) {
            let brach = self.hauen((l.x + r, l.y, l.w, l.h)) > 0;
            let d = &mut self.w.dinge[i];
            if !brach { d.lade += 1; }
            (d.panzer, d.lade) = if d.lade > prallt { (Some(0), 0) } else { (Some(-r), d.lade) };
        }
        for n in 0..self.w.wesen.len() {
            let j = self.w.wesen[n];
            let d = &self.w.dinge[j];
            if j != i && d.da && d.trifft(l.x, l.y, l.w, l.h) { self.treffen(j, 1, r, Some("hit")); }
        }
    }

    /// Spieler `p` beruehrt einen Panzer.
    fn treten(&mut self, p: usize, i: usize, r: i32, neu: bool) {
        let f = &mut self.f[p];
        let d = &mut self.w.dinge[i];
        let weg = if d.x + d.w / 2 < f.mitte() { -1 } else { 1 };
        let oben = f.vy > 0.0 && !f.boden && f.fuss() - d.y <= TRITT;
        if oben { f.abprallen(); }
        if r == 0 {
            if !oben && !neu { return; }
            (d.panzer, d.lade) = (Some(weg), 0);
            self.melden_von("kick", i, p as i64);
        } else if oben {
            (d.panzer, d.lade) = (Some(0), 0);
            self.tritt_melden(p, i);
        } else if neu && r != weg {
            let n = self.k.bauten[d.bau].schaden;
            self.verletzen_nach(p, n, r);
        }
    }

    /// Was ein Gegner am Boden gerade will; `dx` zur Figur, wenn er jagt.
    fn lenken(&mut self, i: usize, l: &mut Figur, dx: i32, jagt: bool) -> Eingabe {
        let b = &self.k.bauten[self.w.dinge[i].bau];
        let w = &self.w;
        let tief = (l.w / 2 + 2).min(w.t - 1);
        let abgrund = |r: i32| b.kante && l.boden && !w.grund(l.mitte() + r, l.fuss(), tief);
        // Mit `bump` steht ihm ein anderer Gegner am Boden im Weg, der auf dieser Seite liegt.
        // Wer schon in ihm steckt, kommt so nur von ihm weg.
        let andere = |r: i32| b.stoesst && w.wesen.iter().any(|&j| {
            let d = &w.dinge[j];
            j != i && d.da && d.leib.is_some() && !self.k.bauten[d.bau].fliegt
                && (d.x + d.w / 2 - l.mitte()).signum() == r && d.trifft(l.x + r * 2, l.y, l.w, l.h)
        });
        let zu = |r: i32| l.wand_bei(w, r) || abgrund(r) || andere(r);
        let mut r = 0;
        if jagt {
            if dx.abs() > 2 && !abgrund(dx.signum()) && !andere(dx.signum()) { r = dx.signum(); }
        } else if b.geht || b.huepft > 0 {
            r = if !zu(l.blick) { l.blick } else if !zu(-l.blick) { -l.blick } else { 0 };
        }
        let mut sprung = false;
        if b.huepft > 0 {
            // Wohin ihn der Sprung traegt: dort soll (mit edge) auch Boden sein.
            let weite = (l.k.speed * l.k.jump_time * 0.0018) as i32;
            let landet = |r: i32| !b.kante || w.grund(l.mitte() + r * weite, l.fuss(), w.t);
            let d = &self.w.dinge[i];
            let (mut uhr, mut an) = (d.uhr, d.an);
            if l.boden {
                (uhr, an) = (uhr + 1, false);
                if uhr >= b.huepft {
                    if !landet(r) && !jagt { r = -r; }
                    uhr = 0;
                    an = landet(r);
                }
            }
            sprung = an;
            if !b.geht && l.boden && !an {
                if r != 0 { l.blick = r; }
                r = 0;
            }
            let d = &mut self.w.dinge[i];
            (d.uhr, d.an) = (uhr, an);
        }
        Eingabe { x: r as f64, sprung, ..Default::default() }
    }

    pub fn abfeuern(&mut self, i: usize, blick: i32) {
        let d = &self.w.dinge[i];
        let b = &self.k.bauten[d.bau];
        let mut v = (blick as f64, 0.0);
        if let Some((dx, dy)) = self.naechster(d.x + d.w / 2, d.y + d.h / 2).filter(|_| b.zielt && !b.freund) {
            let lang = ((dx * dx + dy * dy) as f64).sqrt();
            if lang > 0.0 { v = (dx as f64 / lang, dy as f64 / lang); }
        }
        self.w.dinge[i].v = (v.0 * b.tempo, v.1 * b.tempo);
    }

    fn schuss(&mut self, i: usize) {
        let w = &self.w;
        let d = &w.dinge[i];
        let b = &self.k.bauten[d.bau];
        let (schaden, freund, alt) = (b.schaden, b.freund, d.uhr >= b.dauer);
        let v = (d.v.0, d.v.1 + b.schwere * DT);
        let weg = (d.r.0 + v.0 * DT, d.r.1 + v.1 * DT);
        let n = (weg.0.round(), weg.1.round());
        let (mut x, mut y, mut an) = (d.x, d.y, false);
        for (dx, dy, n) in [(n.0.signum() as i32, 0, n.0.abs() as i32), (0, n.1.signum() as i32, n.1.abs() as i32)] {
            for _ in 0..n {
                an |= w.fest(x + dx, y + dy, d.w, d.h);
                if an { break; }
                (x, y) = (x + dx, y + dy);
            }
        }
        // Was er auf dem Weg ueberstreicht.
        let bahn = (x.min(d.x), y.min(d.y), (x - d.x).abs() + d.w, (y - d.y).abs() + d.h);
        let d = &mut self.w.dinge[i];
        (d.x, d.y, d.v, d.r) = (x, y, v, (weg.0 - n.0, weg.1 - n.1));
        d.uhr += 1;
        let richtung = if v.0 > 0.0 { 1 } else if v.0 < 0.0 { -1 } else { 0 };
        let trifft = |d: &Ding| d.da && d.trifft(bahn.0, bahn.1, bahn.2, bahn.3);
        if freund {
            if let Some(j) = self.w.wesen.iter().copied().find(|&j| trifft(&self.w.dinge[j])) {
                self.treffen(j, schaden, richtung, Some("hit"));
                an = true;
            } else if an {
                let d = &self.w.dinge[i];
                self.hauen((d.x - 1, d.y - 1, d.w + 2, d.h + 2));
            }
        } else {
            for p in 0..self.f.len() {
                an |= self.f[p].trifft(bahn) && self.verletzen_nach(p, schaden, richtung);
            }
        }
        if an { self.melden_ding("burst", i); }
        if an || alt { self.entfernen(i); }
    }

    fn block(&mut self, i: usize) {
        let bricht = self.k.bauten[self.w.dinge[i].bau].bricht;
        if bricht == 0 { return; }
        let an = self.steht_wer(i);
        let d = &mut self.w.dinge[i];
        d.an |= an;
        if d.an { d.uhr += 1; }
        if d.uhr >= bricht { self.brechen(i); }
    }

    fn brechen(&mut self, i: usize) {
        self.entfernen(i);
        self.melden_ding("break", i);
        self.lassen(i);
    }

    /// Alle Bloecke mit `hit` in diesem Rechteck brechen; liefert, wie viele.
    pub fn hauen(&mut self, (x, y, w, h): Rechteck) -> i64 {
        let mut n = 0;
        for i in 0..self.w.dinge.len() {
            let d = &self.w.dinge[i];
            if d.da && d.sorte == Sorte::Block && self.k.bauten[d.bau].hieb && d.trifft(x, y, w, h) {
                self.brechen(i);
                n += 1;
            }
        }
        n
    }

    /// Bloecke, die ein Hieb bricht, halten niemanden auf, der rollt.
    pub fn ueberrollen(&mut self, p: usize) {
        let f = &self.f[p];
        if !f.rollt || f.tot() { return; }
        let weit = (f.vx.abs() * DT).ceil() as i32 + 1;
        let r = (if f.vx > 0.0 { f.x + f.w } else { f.x - weit }, f.y, weit, f.h);
        self.hauen(r);
    }

    /// Die Figur stiess von unten an: der Block, der am meisten ueber ihr liegt.
    pub fn kopfstoss(&mut self, p: usize) {
        let f = &self.f[p];
        if !f.kopf { return; }
        let ueber = |d: &Ding| (d.x + d.w).min(f.x + f.w) - d.x.max(f.x);
        let i = self.w.platten.iter().copied()
            .filter(|&i| { let d = &self.w.dinge[i]; d.da && d.y + d.h == f.y && ueber(d) > 0 && self.k.bauten[d.bau].kopf })
            .max_by_key(|&i| ueber(&self.w.dinge[i]));
        if let Some(i) = i { self.brechen(i); }
    }

    fn tuer(&mut self, i: usize) {
        let d = &self.w.dinge[i];
        if let (Some((name, n)), false) = (&self.k.bauten[d.bau].schluessel, d.soll) {
            let wer = self.f.iter().position(|f| f.in_rechteck((d.x - 1, d.y - 1, d.w + 2, d.h + 2)));
            let da = wer.is_some();
            let neu = da && d.drin == 0;
            let hat = self.zaehler.get_mut(&name.to_lowercase()).filter(|z| **z >= *n);
            let d = &mut self.w.dinge[i];
            d.drin = da as u8;
            match hat {
                Some(z) if da => { *z -= n; d.soll = true; }
                _ if neu => self.melden_von("locked", i, wer.map_or(-1, |p| p as i64)),
                _ => {}
            }
        }
        let d = &self.w.dinge[i];
        if d.soll == d.offen || (!d.soll && self.jemand_in((d.x, d.y, d.w, d.h), None)) { return; }
        self.w.dinge[i].offen = d.soll;
        self.melden_ding("door", i);
    }

    /// Ein Schalter auf Zeit. Eine Druckplatte geht in `beruehren` aus.
    fn ablaufen(&mut self, i: usize) {
        let d = &mut self.w.dinge[i];
        d.uhr = d.uhr.saturating_sub(1);
        let Some((Schalt::Auf, tuer)) = self.k.bauten[d.bau].schaltet.filter(|_| d.uhr == 0) else { return };
        d.an = false;
        self.schalten(Schalt::Auf, tuer);
        self.melden_ding("switch", i);
    }

    /// Die Tueren einer Marke: `Um` kehrt sie um, sonst gilt, ob eine an ist.
    pub fn schalten(&mut self, wie: Schalt, tuer: usize) {
        let an = self.w.dinge.iter().any(|d| d.an && self.k.bauten[d.bau].schaltet.is_some_and(|(s, t)| s != Schalt::Um && t == tuer));
        let zu = self.k.bauten[tuer].offen;
        for d in self.w.dinge.iter_mut().filter(|d| d.bau == tuer) {
            d.soll = if wie == Schalt::Um { !d.soll } else { an != zu };
        }
    }

    /// Steht jemand auf der Druckplatte?
    pub fn gedrueckt(&self, i: usize) -> bool {
        let d = &self.w.dinge[i];
        self.jemand_in((d.x, d.y, d.w, d.h), None)
    }

    // -------------------------------------------------------------------- Kampf

    /// Ein Gegner wird getroffen und nach `weg` gestossen. Liefert, ob es zaehlte.
    pub fn treffen(&mut self, i: usize, n: i64, weg: i32, ereignis: Option<&'static str>) -> bool {
        let d = &mut self.w.dinge[i];
        let Some(l) = d.leib.as_mut().filter(|_| d.da && self.w.zeit >= d.gefeit) else { return false };
        if !l.verletzen(n, weg, &mut vec![]) { return false; }
        let tot = l.tot();
        if let Some(e) = ereignis { self.melden_ding(e, i); }
        if tot { self.toeten(i); }
        true
    }

    /// Spieler `p` trat auf Ding `i`: der wievielte Tritt in Folge, seit er am Boden war.
    fn tritt_melden(&mut self, p: usize, i: usize) {
        let f = &mut self.f[p];
        f.kette += 1;
        let n = f.kette;
        self.melden_mit("stomp", i, p as i64, n);
    }

    pub fn toeten(&mut self, i: usize) {
        self.entfernen(i);
        self.melden_ding("kill", i);
        self.lassen(i);
    }

    /// Spieler `p` und ein Gegner beruehren sich.
    pub fn begegnen(&mut self, p: usize, i: usize, neu: bool) {
        let d = &self.w.dinge[i];
        let b = &self.k.bauten[d.bau];
        if let Some(r) = d.panzer { return self.treten(p, i, r, neu); }
        let (tritt, schaden, panzer) = (b.tritt, b.schaden, b.panzer.is_some() && !b.fliegt);
        let gefeit = self.w.zeit < d.gefeit;
        let sicher = gefeit || d.leib.as_ref().is_some_and(|l| l.sicher > 0.0);
        let wer = p as i64;
        let f = &mut self.f[p];
        if tritt > 0 && f.vy > 0.0 && !f.boden && f.fuss() - d.y <= TRITT {
            f.abprallen();
            self.tritt_melden(p, i);
            if gefeit { return; }
            if panzer {
                let d = &mut self.w.dinge[i];
                (d.panzer, d.lade) = (Some(0), 0);
                return;
            }
            // Jeder Tritt zaehlt, und er drueckt nieder statt zu stossen.
            if let Some(l) = &mut self.w.dinge[i].leib { l.sicher = 0.0; }
            self.treffen(i, tritt, 0, None);
            if let Some(l) = &mut self.w.dinge[i].leib { l.stossen(0.0, 0.0); }
        } else if f.rollt && tritt > 0 {
            // Wen man nicht treten kann, den ueberrollt man auch nicht.
            let weg = f.vx.signum() as i32;
            self.treffen(i, 1, weg, Some("hit"));
        } else if schaden == 0 {
            if neu { self.melden_von("enter", i, wer); }
        } else if !sicher {
            let weg = if f.mitte() < d.x + d.w / 2 { -1 } else { 1 };
            self.verletzen_nach(p, schaden, weg);
        }
    }

    /// Wie oft die Figur noch schiessen kann, `None` = beliebig oft.
    pub fn schuesse(&self) -> Option<i64> {
        match &self.k.schuss {
            Some((_, _, Some(n))) => Some(self.zaehler.get(n).copied().unwrap_or(0).max(0)),
            Some(_) => None,
            None => Some(0),
        }
    }

    /// Spieler `p` schiesst nach vorn, wenn er gerade kann.
    pub fn schiessen(&mut self, p: usize) -> Option<usize> {
        let (b, pause, kostet) = self.k.schuss.clone()?;
        let f = &self.f[p];
        if f.tot() || f.laedt > 0.0 || f.last.is_some() || self.schuesse() == Some(0) { return None; }
        let (blick, (w, h)) = (f.blick, self.k.bauten[b].gross);
        let i = self.dazu(b, (f.mitte() - w / 2, f.y + f.h / 2 - h / 2, w, h))?;
        self.f[p].laedt = pause;
        if let Some(z) = kostet.and_then(|n| self.zaehler.get_mut(&n)) { *z -= 1; }
        self.abfeuern(i, blick);
        self.melden_von("shoot", i, p as i64);
        Some(i)
    }

    /// Ein Hieb nach vorn. Liefert, wie viele Gegner und Bloecke er traf.
    pub fn angriff(&mut self, p: usize, weite: i32, hoch: i32, n: i64) -> i64 {
        let f = &self.f[p];
        if f.tot() { return 0; }
        let h = if hoch > 0 { hoch } else { f.h };
        let x = if f.blick > 0 { f.mitte() } else { f.mitte() - f.w / 2 - weite };
        let r = (x, f.y + f.h / 2 - h / 2, f.w / 2 + weite, h);
        let blick = f.blick;
        let mut zahl = 0;
        for k in 0..self.w.wesen.len() {
            let i = self.w.wesen[k];
            if self.w.dinge[i].trifft(r.0, r.1, r.2, r.3) && self.treffen(i, n, blick, Some("hit")) { zahl += 1; }
        }
        zahl + self.hauen(r)
    }
}
